//! Vertex layout for the fullscreen image quad.
//!
//! We draw a single quad (two triangles) that covers the entire NDC cube.
//! The vertex shader applies the pan/zoom matrix to implement camera movement.

use bytemuck::{Pod, Zeroable};

/// A single vertex: position in 2-D NDC space + texture UV coordinate.
#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct Vertex {
    /// Position in normalised device coordinates (x, y). Z is always 0.
    pub position: [f32; 2],
    /// UV texture coordinates. (0,0) = top-left, (1,1) = bottom-right.
    pub uv: [f32; 2],
}

impl Vertex {
    pub const LAYOUT: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<Vertex>() as wgpu::BufferAddress,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &wgpu::vertex_attr_array![
            0 => Float32x2,  // position
            1 => Float32x2,  // uv
        ],
    };
}

/// A fullscreen quad as two counter-clockwise triangles.
///
/// ```text
///  (-1, 1) ─────── (1, 1)
///     │         ╱     │
///     │       ╱       │
///     │     ╱         │
///  (-1,-1) ─────── (1,-1)
/// ```
pub const QUAD_VERTICES: &[Vertex] = &[
    Vertex {
        position: [-1.0, 1.0],
        uv: [0.0, 0.0],
    }, // top-left
    Vertex {
        position: [-1.0, -1.0],
        uv: [0.0, 1.0],
    }, // bottom-left
    Vertex {
        position: [1.0, -1.0],
        uv: [1.0, 1.0],
    }, // bottom-right
    Vertex {
        position: [1.0, 1.0],
        uv: [1.0, 0.0],
    }, // top-right
];

/// Index buffer: two triangles forming the quad (CCW winding).
pub const QUAD_INDICES: &[u16] = &[
    0, 1, 2, // bottom-left triangle
    0, 2, 3, // top-right triangle
];
