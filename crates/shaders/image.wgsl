// ============================================================================
// Harmony RAW — Image Processing Shader
// crates/shaders/image.wgsl
//
// This fragment shader implements a lightweight but physically-motivated tone
// pipeline inspired by ACES and Lightroom's develop module.
//
// Processing order (matches Lightroom/Capture One convention):
//   1. Sample texture (linear light assumed)
//   2. Apply temperature shift
//   3. Exposure (multiplicative, in EV stops)
//   4. Highlights / Shadows recovery
//   5. Contrast (S-curve in log space)
//   6. Whites / Blacks point adjustment
//   7. Saturation
//   8. Gamma-encode for sRGB display
// ============================================================================

// ── Uniforms ─────────────────────────────────────────────────────────────────
// Must match `GpuUniforms` in renderer/src/uniforms.rs exactly.

struct Uniforms {
    transform:   mat4x4<f32>,  // model matrix for pan/zoom
    exposure:    f32,
    highlights:  f32,
    shadows:     f32,
    whites:      f32,
    blacks:      f32,
    contrast:    f32,
    saturation:  f32,
    temperature: f32,
}

@group(0) @binding(0) var<uniform> u: Uniforms;
@group(0) @binding(1) var t_image: texture_2d<f32>;
@group(0) @binding(2) var s_image: sampler;

// ── Vertex stage ──────────────────────────────────────────────────────────────

struct VertexIn {
    @location(0) position: vec2<f32>,
    @location(1) uv:       vec2<f32>,
}

struct VertexOut {
    @builtin(position) clip_position: vec4<f32>,
    @location(0)       uv:            vec2<f32>,
}

@vertex
fn vs_main(in: VertexIn) -> VertexOut {
    var out: VertexOut;
    // Apply pan/zoom matrix then project to clip space.
    out.clip_position = u.transform * vec4<f32>(in.position, 0.0, 1.0);
    out.uv = in.uv;
    return out;
}

// ── Helper functions ──────────────────────────────────────────────────────────

// Convert linear light to perceptual luminance (BT.709 coefficients).
fn luminance(rgb: vec3<f32>) -> f32 {
    return dot(rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
}

// sRGB gamma encode: linear → display.
fn linear_to_srgb(x: f32) -> f32 {
    if x <= 0.0031308 {
        return x * 12.92;
    }
    return 1.055 * pow(x, 1.0 / 2.4) - 0.055;
}

fn linear_to_srgb_v3(c: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(
        linear_to_srgb(c.r),
        linear_to_srgb(c.g),
        linear_to_srgb(c.b),
    );
}

// sRGB decode: display → linear (for images stored as sRGB on disk).
fn srgb_to_linear(x: f32) -> f32 {
    if x <= 0.04045 {
        return x / 12.92;
    }
    return pow((x + 0.055) / 1.055, 2.4);
}

fn srgb_to_linear_v3(c: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(
        srgb_to_linear(c.r),
        srgb_to_linear(c.g),
        srgb_to_linear(c.b),
    );
}

// Photographic S-curve contrast applied in log2 space.
// `strength` ∈ [-1, 1]: 0 = no-op, 1 = strong S, -1 = reversed S.
fn apply_contrast(c: vec3<f32>, strength: f32) -> vec3<f32> {
    // Clamp to avoid log(0).
    let safe = max(c, vec3<f32>(1e-6));
    // Map to log2 centred around 0 (mid-grey ≈ 0.18 → log2(0.18) ≈ -2.47).
    let midgrey_log = log2(0.18);
    let log_c = log2(safe) - midgrey_log;
    // S-curve: use cubic to bend the shadows down and highlights up.
    let s = log_c - strength * (log_c * log_c * log_c) / 3.0;
    return max(exp2(s + midgrey_log), vec3<f32>(0.0));
}

// Highlight rolloff: softly compress values above `knee` toward 1.
// `strength` ∈ [-1, 0]: 0 = no recovery, -1 = maximum recovery.
fn recover_highlights(c: vec3<f32>, strength: f32) -> vec3<f32> {
    let knee: f32 = 0.75;
    let amount = -strength;   // make it positive for internal use
    let over = max(c - knee, vec3<f32>(0.0));
    // Soft knee via square-root compression.
    return c - over * amount;
}

// Shadow lift: raise dark areas.
// `strength` ∈ [0, 1]: 0 = no lift, 1 = maximum lift.
fn lift_shadows(c: vec3<f32>, strength: f32) -> vec3<f32> {
    let floor_val = strength * 0.15;  // max lift = 15% of white
    return c + floor_val * (1.0 - c) * (1.0 - c);
}

// Temperature shift: slide the white point along the blue-orange axis.
// `shift` ∈ [-1, 1]: negative = cooler (bluer), positive = warmer (more orange).
fn apply_temperature(c: vec3<f32>, shift: f32) -> vec3<f32> {
    // Warm = add red, remove blue; Cool = add blue, remove red.
    let warm = shift * 0.1;
    return vec3<f32>(
        c.r + warm,
        c.g,
        c.b - warm,
    );
}

// ── Fragment stage ────────────────────────────────────────────────────────────

@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    // 1. Sample the texture (stored as sRGB, must linearise first).
    let tex_color = textureSample(t_image, s_image, in.uv);
    var color = srgb_to_linear_v3(tex_color.rgb);

    // 2. Temperature shift (white balance).
    color = apply_temperature(color, u.temperature);
    color = max(color, vec3<f32>(0.0));

    // 3. Exposure in EV stops: multiply by 2^exposure.
    //    EV+1 = twice as bright, EV-1 = half as bright.
    color = color * pow(2.0, u.exposure);

    // 4. Highlights recovery (roll off values above 0.75).
    color = recover_highlights(color, u.highlights);

    // 5. Shadow lift.
    color = lift_shadows(color, u.shadows);

    // 6. Contrast S-curve in log space.
    color = apply_contrast(color, u.contrast);

    // 7. Whites / Blacks point (simple range remap).
    //    whites > 1.0 expands the white point; blacks shifts the black point.
    color = (color - u.blacks) / (u.whites - u.blacks);
    color = clamp(color, vec3<f32>(0.0), vec3<f32>(1.0));

    // 8. Saturation: lerp between greyscale luminance and full colour.
    let lum = luminance(color);
    color = mix(vec3<f32>(lum), color, u.saturation);

    // 9. Gamma-encode for sRGB display.
    let out_srgb = linear_to_srgb_v3(color);

    return vec4<f32>(out_srgb, tex_color.a);
}
