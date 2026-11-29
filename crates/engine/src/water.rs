//! Own world-anchored water presentation. Tint, blending and UV displacement
//! per simulation tick are explicit bake policies, not retail water execution.
use crate::{
    mesh::MeshData,
    surface::{AlphaMode, MeshSurface},
};

pub const MAX_LAYERS: usize = 256;
pub const MAX_VERTICES: usize = 262_144;
pub const MAX_INDICES: usize = MAX_VERTICES * 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaterBlend {
    Alpha,
    Additive,
    /// re742: destination minus source times alpha (program letters
    /// 'A'/'B'/'C', SPEC-effects §7.2).
    Subtractive,
    /// re742: destination times one minus source alpha (letters 'F'/'G').
    Darken,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WaterLayer {
    /// Positions already use the world's upward-Y coordinates.
    pub mesh: MeshData,
    pub surface: MeshSurface,
    pub opacity: Vec<f32>,
    pub tint: [f32; 4],
    /// Repeated texture displacement per caller's saved simulation tick.
    pub uv_per_tick: [f32; 2],
    pub blend: WaterBlend,
}

impl WaterLayer {
    /// Ordinary mesh/image integrity is additionally checked by cache/renderer.
    pub fn validate(&self) -> Result<(), String> {
        if self.mesh.is_empty()
            || self.mesh.vertices.len() > MAX_VERTICES
            || self.mesh.indices.len() > MAX_INDICES
            || self.opacity.len() != self.mesh.vertices.len()
            || self
                .opacity
                .iter()
                .any(|v| !v.is_finite() || !(0. ..=1.).contains(v))
            || self
                .mesh
                .vertices
                .iter()
                .any(|v| v.color.iter().any(|c| !c.is_finite() || *c < 0.))
            || self.surface.vertices.len() != self.mesh.vertices.len()
            || !self.surface.repeat
            || self
                .surface
                .vertices
                .iter()
                .any(|v| v.alpha_mode != AlphaMode::BLEND || v.alpha_cutoff != 0.)
            || self.tint.iter().any(|v| !v.is_finite() || *v < 0.)
            || self.tint[3] > 1.
            || self
                .uv_per_tick
                .iter()
                .any(|v| !v.is_finite() || v.abs() > 1.)
        {
            return Err("invalid water geometry/opacity/material/parameters".into());
        }
        Ok(())
    }
}

/// For finite rates validated by WaterLayer. Bounded repeat offsets from
/// absolute saved ticks, without a mutable frame
/// accumulator or a lossy u64-to-f32 time conversion. Binary modular products
/// also retain slow motion beyond f64's exact integer range. Negative rates
/// wrap only after multiplication, preserving very small signed velocities.
pub fn uv_offset(uv_per_tick: [f32; 2], ticks: u64) -> [f32; 2] {
    uv_per_tick.map(|rate| {
        let mut multiplier = ticks;
        let mut step = f64::from(rate.abs()).rem_euclid(1.);
        let mut offset = 0.;
        while multiplier != 0 {
            if multiplier & 1 != 0 {
                offset = (offset + step).rem_euclid(1.);
            }
            step = (step * 2.).rem_euclid(1.);
            multiplier >>= 1;
        }
        if rate < 0. {
            offset = (-offset).rem_euclid(1.);
        }
        let offset = offset as f32;
        // Rounding a value just below one to one is texture-equivalent to zero.
        if offset >= 1. {
            0.
        } else {
            offset
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn saved_ticks_wrap_signed_rates_without_long_running_precision_loss() {
        let rate = 2f32.powi(-30);
        for ticks in [0, 1, 600, (1u64 << 54) + 12345, u64::MAX] {
            let expected = (ticks % (1 << 30)) as f64 / (1u64 << 30) as f64;
            let actual = uv_offset([rate, -rate], ticks);
            let positive = expected as f32;
            assert_eq!(actual[0], if positive >= 1. { 0. } else { positive });
            let negative = (-expected).rem_euclid(1.) as f32;
            assert_eq!(actual[1], if negative >= 1. { 0. } else { negative });
            assert_eq!(
                actual,
                uv_offset([rate, -rate], ticks),
                "restoring a saved clock is deterministic"
            );
        }
        assert_eq!(uv_offset([1., -1.], u64::MAX), [0.; 2]);
        let tiny = uv_offset([1e-20, -1e-20], u64::MAX);
        assert!((tiny[0] - 0.18446744).abs() < 1e-6);
        assert!((tiny[1] - 0.81553256).abs() < 1e-6);
        let start = uv_offset([rate, -rate], 1 << 54);
        let next = uv_offset([rate, -rate], (1 << 54) + 1);
        assert_ne!(start, next);
    }
}
