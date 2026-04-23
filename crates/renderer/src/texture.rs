//! GPU texture creation helpers.
//!
//! In a full RAW editor the `raw_engine` crate decodes an image into a
//! `Vec<u8>` of f16 or f32 pixels, and this module uploads them to the GPU.
//! For now we generate a synthetic test gradient so the pipeline can be
//! exercised without a real RAW file.

use anyhow::{Context as _, Result};

/// Create a GPU texture from raw RGBA8 bytes.
pub fn create_texture_from_rgba8(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    width: u32,
    height: u32,
    data: &[u8],
    label: &str,
) -> Result<(wgpu::Texture, wgpu::TextureView)> {
    assert_eq!(
        data.len() as u32,
        width * height * 4,
        "RGBA8 data must be width * height * 4 bytes"
    );

    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        // Use Rgba8Unorm so sRGB conversion happens in the shader (we control it).
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });

    queue.write_texture(
        wgpu::ImageCopyTexture {
            texture: &texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        data,
        wgpu::ImageDataLayout {
            offset: 0,
            bytes_per_row: Some(4 * width),
            rows_per_image: Some(height),
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );

    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    Ok((texture, view))
}

/// Generate a synthetic 512×512 colour gradient texture for testing.
///
/// The gradient spans red (top-left) → green (top-right) → blue (bottom)
/// so that exposure and colour adjustments are immediately visible.
pub fn generate_test_texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
) -> Result<(wgpu::Texture, wgpu::TextureView)> {
    const W: u32 = 512;
    const H: u32 = 512;

    let mut pixels = Vec::with_capacity((W * H * 4) as usize);

    for y in 0..H {
        for x in 0..W {
            let fx = x as f32 / (W - 1) as f32; // 0 → 1 left to right
            let fy = y as f32 / (H - 1) as f32; // 0 → 1 top to bottom

            // Smooth colour field: a combination of sine waves produces a
            // photograph-like distribution that exercises the tone curve.
            let r = ((fx * std::f32::consts::PI).sin().abs() * 0.8
                + 0.1
                + (fy * 0.5).cos().abs() * 0.1)
                .min(1.0);
            let g = ((fy * std::f32::consts::PI).sin().abs() * 0.7 + (fx * 0.7).sin().abs() * 0.2)
                .min(1.0);
            let b = ((1.0 - fx) * (1.0 - fy)).powf(0.5);

            pixels.push((r * 255.0) as u8);
            pixels.push((g * 255.0) as u8);
            pixels.push((b * 255.0) as u8);
            pixels.push(255u8); // alpha
        }
    }

    create_texture_from_rgba8(device, queue, W, H, &pixels, "test_gradient")
        .context("generate test texture")
}

/// Load a PNG/JPEG from disk and upload to the GPU.
pub fn load_image_file(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    path: &std::path::Path,
) -> Result<(wgpu::Texture, wgpu::TextureView)> {
    let img = image::open(path)
        .with_context(|| format!("open image {:?}", path))?
        .to_rgba8();

    let (width, height) = img.dimensions();
    create_texture_from_rgba8(device, queue, width, height, &img, "user_image")
        .context("upload image to GPU")
}
