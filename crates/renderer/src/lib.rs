//! The `renderer` crate owns everything GPU-side: device/surface lifecycle,
//! render pipelines, and frame recording. It consumes ECS worlds full of
//! transforms/meshes and knows nothing about zones, formats, or game rules.
//!
//! Clean-room: implemented from scratch against the public wgpu/WGSL APIs.

pub mod atmosphere;
pub mod context;
pub mod cube;
pub mod fire_distortion;
pub mod frame_profile;
pub mod graphics;
mod image_layers;
pub mod light_clusters;
pub mod lighting;
pub mod mesh;
pub mod offscreen;
pub mod overlay;
mod prepare;
pub mod screen_effects;
mod surface;
pub mod texture;

pub use atmosphere::{Atmosphere, CloudQuality, ModernSky, ModernWeather};
pub use context::GpuContext;
pub use graphics::{
    AntiAliasing, GraphicsOptions, ShadowQuality, BLOOM_STRENGTH, DEFAULT_BLOOM_INTENSITY,
    DEFAULT_LIGHT_RANGE, DEFAULT_LIGHT_STRENGTH, DEFAULT_SHADOW_STRENGTH, LIGHT_RANGE_RANGE,
    LIGHT_STRENGTH_RANGE, MAX_BLOOM_INTENSITY,
};
pub use offscreen::{Headless, OffscreenFrame};

pub use image_layers::SurfaceStats;

/// The presented projection: a right-handed perspective, mirrored left to
/// right.
///
/// The engine's coordinates are the client's with Y turned up (x, -y, z), a
/// reflection: east is +X and north +Z, so a right-handed view would show
/// every area and actor mirror-image. Every view on screen uses this
/// projection, which mirrors the picture back. Triangles that face the
/// viewer therefore wind clockwise on screen ([`FRONT_FACE`]).
pub fn perspective(fov_y: f32, aspect: f32, near: f32, far: f32) -> glam::Mat4 {
    glam::Mat4::from_scale(glam::Vec3::new(-1., 1., 1.))
        * glam::Mat4::perspective_rh(fov_y, aspect, near, far)
}

/// [`perspective`]'s orthographic counterpart (captures and tests),
/// mirrored the same way.
pub fn orthographic(
    left: f32,
    right: f32,
    bottom: f32,
    top: f32,
    near: f32,
    far: f32,
) -> glam::Mat4 {
    glam::Mat4::from_scale(glam::Vec3::new(-1., 1., 1.))
        * glam::Mat4::orthographic_rh(left, right, bottom, top, near, far)
}

/// The front face of world and actor geometry under [`perspective`].
pub const FRONT_FACE: wgpu::FrontFace = wgpu::FrontFace::Cw;
pub use surface::{cached_image_groups, release_unused_images};
