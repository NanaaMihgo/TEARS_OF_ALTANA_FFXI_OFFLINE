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
pub use surface::{cached_image_groups, release_unused_images};
