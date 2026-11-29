//! Own cached sky presentation. Camera-follow, normalized linear color tracks,
//! blend selection and always-active single-layer presentation are authored
//! policies, independent of any source effect/weather execution grammar.
use crate::{mesh::MeshData, surface::MeshSurface};

pub const MAX_VERTICES: usize = 262_144;
pub const MAX_INDICES: usize = MAX_VERTICES * 3;
pub const MAX_POINTS: usize = 4096;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CurveMode {
    Replace,
    Multiply,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkyBlend {
    Alpha,
    Additive,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SkyColor {
    pub constant: [f32; 4],
    /// Ordered [normalized coordinate, nonnegative linear RGB value] pairs.
    /// Duplicate coordinates retain their right-hand values. No clock unit is
    /// assigned; the caller selects the normalized coordinate.
    pub tracks: [Vec<[f32; 2]>; 3],
    pub mode: CurveMode,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SkyLayer {
    pub mesh: MeshData,
    pub surface: MeshSurface,
    pub opacity: Vec<f32>,
    pub color: SkyColor,
    pub blend: SkyBlend,
}

impl SkyColor {
    pub fn validate(&self) -> Result<(), String> {
        if self.constant.iter().any(|v| !v.is_finite() || *v < 0.) || self.constant[3] > 1. {
            return Err("invalid sky constant".into());
        }
        for (channel, track) in self.tracks.iter().enumerate() {
            if !(2..=MAX_POINTS).contains(&track.len())
                || track[0][0] != 0.
                || track.last().unwrap()[0] != 1.
                || track.iter().any(|p| {
                    !p[0].is_finite()
                        || !(0. ..=1.).contains(&p[0])
                        || !p[1].is_finite()
                        || p[1] < 0.
                        || (self.mode == CurveMode::Multiply
                            && !(p[1] * self.constant[channel]).is_finite())
                })
                || track.windows(2).any(|p| p[0][0] > p[1][0])
            {
                return Err("invalid sky color track".into());
            }
        }
        Ok(())
    }

    /// For a validated track. Validation occurs before cache publication/GPU
    /// upload; evaluating a frame does not rescan or allocate track data.
    pub fn tint(&self, coordinate: f32) -> Result<[f32; 4], String> {
        if !coordinate.is_finite() || !(0. ..=1.).contains(&coordinate) {
            return Err("invalid sky coordinate".into());
        }
        let mut tint = self.constant;
        for (i, track) in self.tracks.iter().enumerate() {
            let upper = track.partition_point(|p| p[0] <= coordinate);
            let value = if upper == track.len() {
                track[upper - 1][1]
            } else if upper == 0 {
                track[0][1]
            } else {
                let (a, b) = (track[upper - 1], track[upper]);
                // Wider arithmetic keeps interpolation between finite positive
                // endpoints finite even near f32's representable limit.
                let t =
                    (f64::from(coordinate) - f64::from(a[0])) / (f64::from(b[0]) - f64::from(a[0]));
                (f64::from(a[1]) + (f64::from(b[1]) - f64::from(a[1])) * t) as f32
            };
            tint[i] = match self.mode {
                CurveMode::Replace => value,
                CurveMode::Multiply => tint[i] * value,
            };
        }
        Ok(tint)
    }
}

impl SkyLayer {
    /// Additional sky constraints; mesh/image/material integrity is validated
    /// by the cache reader and renderer's ordinary surface binding.
    pub fn validate(&self) -> Result<(), String> {
        self.color.validate()?;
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
            || self
                .surface
                .vertices
                .iter()
                .any(|v| v.alpha_mode != crate::surface::AlphaMode::BLEND || v.alpha_cutoff != 0.)
        {
            return Err("invalid sky geometry/opacity/material".into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn color() -> SkyColor {
        SkyColor {
            constant: [1., 0.5, 2., 0.25],
            tracks: std::array::from_fn(|_| vec![[0., 0.1], [0.5, 0.3], [0.5, 0.7], [1., 2.]]),
            mode: CurveMode::Multiply,
        }
    }

    #[test]
    fn tracks_preserve_duplicate_sides_overbright_values_and_independent_alpha() {
        let mut color = color();
        color.validate().unwrap();
        assert_eq!(color.tint(0.5).unwrap(), [0.7, 0.35, 1.4, 0.25]);
        assert_eq!(color.tint(1.).unwrap(), [2., 1., 4., 0.25]);
        let middle = color.tint(0.25).unwrap();
        for (a, b) in middle.into_iter().zip([0.2, 0.1, 0.4, 0.25]) {
            assert!((a - b).abs() < 1e-6);
        }
        color.mode = CurveMode::Replace;
        assert_eq!(color.tint(0.5).unwrap(), [0.7, 0.7, 0.7, 0.25]);
        for coordinate in [f32::NAN, f32::INFINITY, -0.1, 1.1] {
            assert!(color.tint(coordinate).is_err());
        }
    }

    #[test]
    fn invalid_tracks_constants_and_products_reject_before_runtime() {
        for track in [
            vec![],
            vec![[0., 1.]],
            vec![[0.1, 1.], [1., 1.]],
            vec![[0., 1.], [0.9, 1.]],
            vec![[0., 1.], [0.7, 1.], [0.5, 1.], [1., 1.]],
            vec![[0., f32::NAN], [1., 1.]],
            vec![[0., -1.], [1., 1.]],
            vec![[0., 1.]; MAX_POINTS + 1],
        ] {
            let mut color = color();
            color.tracks[0] = track;
            assert!(color.validate().is_err());
        }
        for value in [f32::NAN, f32::INFINITY, -0.1] {
            let mut color = color();
            color.constant[0] = value;
            assert!(color.validate().is_err());
        }
        let mut color = color();
        color.constant[3] = 1.1;
        assert!(color.validate().is_err());
        color.constant[3] = 1.;
        color.tracks[2] = vec![[0., f32::MAX], [1., f32::MAX]];
        assert!(color.validate().is_err());
        color.mode = CurveMode::Replace;
        color.validate().unwrap();
        assert_eq!(color.tint(0.5).unwrap()[2], f32::MAX);
    }
}
