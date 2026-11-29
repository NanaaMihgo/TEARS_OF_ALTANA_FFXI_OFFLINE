//! Core engine crate: entity component system, time, and scene plumbing.
//!
//! Clean-room notice: nothing here derives from LandSandBoat, DSP, or any
//! Square Enix code. See `docs/research/provenance.md` for the audit log.

pub mod ecs;
pub mod event;
pub mod face;
pub mod mesh;
pub mod sky;
pub mod spell_effect;
pub mod surface;
pub mod terrain_material;
pub mod time;
pub mod water;
pub mod world_effect;

pub use glam;
