//! Explicit static world effects. Source activation, billboard and lifecycle
//! execution are separate work; these layers never provide collision ground.
//! Optional caller-selected animation (UV scroll, spin about world up) is a
//! pure function of absolute host ticks, so a cold restore is exact.
use crate::{
    mesh::MeshData,
    surface::{AlphaMode, MeshSurface},
};
use glam::{Mat3, Mat4, Vec3};

pub const MAX_LAYERS: usize = 256;
pub const MAX_VERTICES: usize = 262_144;
pub const MAX_INDICES: usize = MAX_VERTICES * 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EffectBlend {
    Alpha,
    Additive,
    /// Destination minus source colour times source alpha (`Cd - Cs*As`),
    /// clamped at zero. Opt-in (bundle V14); requires `fog == false`, since
    /// mixing toward the fog colour would subtract the fog itself.
    Subtractive,
}

/// Caller-selected spin of the whole layer about a vertical world axis.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spin {
    pub pivot: [f32; 3],
    /// Signed fraction of a full turn per host tick (60 Hz), about world +Y.
    pub turns_per_tick: f32,
}

/// Opt-in animation; the default (no scroll, no spin) is the legacy static
/// presentation and needs no newer bundle format.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct EffectAnimation {
    /// UV translation per host tick, wrapped exactly like water.
    pub uv_per_tick: [f32; 2],
    pub spin: Option<Spin>,
}

impl EffectAnimation {
    pub fn is_static(&self) -> bool {
        self.uv_per_tick == [0.; 2] && self.spin.is_none()
    }
    pub fn validate(&self) -> Result<(), String> {
        if self
            .uv_per_tick
            .iter()
            .any(|v| !v.is_finite() || v.abs() > 1.)
            || self.spin.is_some_and(|s| {
                s.pivot.iter().any(|v| !v.is_finite())
                    || !s.turns_per_tick.is_finite()
                    || s.turns_per_tick == 0.
                    || s.turns_per_tick.abs() > 0.5
            })
        {
            return Err("invalid world effect animation".into());
        }
        Ok(())
    }
    /// UV offset at absolute `ticks`; exact modular arithmetic, no accumulator.
    pub fn uv_offset(&self, ticks: u64) -> [f32; 2] {
        crate::water::uv_offset(self.uv_per_tick, ticks)
    }
    /// Model transform at absolute `ticks` (identity without spin).
    pub fn model(&self, ticks: u64) -> Mat4 {
        let Some(spin) = self.spin else {
            return Mat4::IDENTITY;
        };
        let turns = crate::water::uv_offset([spin.turns_per_tick, 0.], ticks)[0];
        let pivot = Vec3::from(spin.pivot);
        Mat4::from_translation(pivot)
            * Mat4::from_rotation_y(turns * std::f32::consts::TAU)
            * Mat4::from_translation(-pivot)
    }
}

/// Caller-selected presentation modes, not decoded retail flags.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BillboardMode {
    Vertical,
    Spherical,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Billboard {
    pub pivot: [f32; 3],
    /// Unit world-space normal of the original planar geometry.
    pub normal: [f32; 3],
    pub mode: BillboardMode,
}

fn unit_or(vector: Vec3, fallback: Vec3) -> Vec3 {
    let scale = vector.abs().max_element();
    if scale == 0. {
        fallback
    } else {
        (vector / scale).normalize()
    }
}

fn right(normal: Vec3, fallback: Vec3) -> Vec3 {
    let horizontal = Vec3::Y.cross(normal);
    if horizontal.length_squared() > 1e-10 {
        horizontal.normalize()
    } else {
        let projected = fallback - normal * fallback.dot(normal);
        unit_or(projected, Vec3::Z)
    }
}

impl Billboard {
    pub fn validate(&self) -> Result<(), String> {
        let normal = Vec3::from(self.normal);
        if self.pivot.iter().any(|v| !v.is_finite())
            || !normal.is_finite()
            || (normal.length_squared() - 1.).abs() > 1e-5
            || (self.mode == BillboardMode::Vertical && normal.y.abs() > 1e-5)
        {
            return Err("invalid billboard pivot/normal/mode".into());
        }
        Ok(())
    }

    /// Stateless rotation of immutable world geometry about its selected pivot.
    /// Vertical facing keeps world up; spherical facing uses projected world up
    /// with the source right vector at a camera pole. Coincident eyes retain the
    /// source orientation. No previous camera/frame is needed for save restore.
    pub fn model(&self, eye: Vec3) -> Result<Mat4, String> {
        self.validate()?;
        let pivot = Vec3::from(self.pivot);
        let mut toward = eye - pivot;
        if !eye.is_finite() || !toward.is_finite() {
            return Err("invalid billboard camera".into());
        }
        if self.mode == BillboardMode::Vertical {
            toward.y = 0.;
        }
        if toward == Vec3::ZERO {
            return Ok(Mat4::IDENTITY);
        }
        let normal = Vec3::from(self.normal).normalize();
        let source_right = right(normal, Vec3::X);
        let source = Mat3::from_cols(source_right, normal.cross(source_right), normal);
        let facing = unit_or(toward, normal);
        let facing_right = right(facing, source_right);
        let target = Mat3::from_cols(facing_right, facing.cross(facing_right), facing);
        let rotation = target * source.transpose();
        let model = Mat4::from_translation(pivot)
            * Mat4::from_mat3(rotation)
            * Mat4::from_translation(-pivot);
        if !model.is_finite() {
            return Err("nonfinite billboard transform".into());
        }
        Ok(model)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct WorldEffectLayer {
    /// Already placed in upward-Y world coordinates.
    pub mesh: MeshData,
    pub surface: MeshSurface,
    pub opacity: Vec<f32>,
    pub tint: [f32; 4],
    pub blend: EffectBlend,
    pub unlit: bool,
    pub fog: bool,
    pub billboard: Option<Billboard>,
    /// Opt-in V14 animation; the default is static.
    pub animation: EffectAnimation,
}

impl WorldEffectLayer {
    /// Whether this layer needs the V14 bundle extension (subtractive blend
    /// or animation). Legacy layers keep their exact older encoding.
    pub fn needs_extension(&self) -> bool {
        self.blend == EffectBlend::Subtractive || !self.animation.is_static()
    }
    /// Cache and renderer additionally validate ordinary mesh/image integrity.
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
            || self
                .surface
                .vertices
                .iter()
                .any(|v| v.alpha_mode != AlphaMode::BLEND || v.alpha_cutoff != 0.)
            || self.tint.iter().any(|v| !v.is_finite() || *v < 0.)
            || self.tint[3] > 1.
        {
            return Err("invalid static world effect geometry/opacity/material/tint".into());
        }
        self.animation.validate()?;
        if self.blend == EffectBlend::Subtractive && self.fog {
            return Err("subtractive world effects draw without scene fog".into());
        }
        if self.billboard.is_some() && self.animation.spin.is_some() {
            return Err("billboard and spin are exclusive".into());
        }
        if let Some(billboard) = self.billboard {
            billboard.validate()?;
            let normal = Vec3::from(billboard.normal);
            let first = Vec3::from(self.mesh.vertices[0].position);
            let bounds = self.mesh.bounds().ok_or("empty billboard geometry")?;
            let tolerance = Vec3::from(bounds.size()).length().max(1.) * 1e-5;
            if !tolerance.is_finite()
                || self.mesh.vertices.iter().any(|v| {
                    let distance = (Vec3::from(v.position) - first).dot(normal);
                    let vertex_normal = Vec3::from(v.normal);
                    let alignment = vertex_normal.dot(normal);
                    !distance.is_finite()
                        || distance.abs() > tolerance
                        || !alignment.is_finite()
                        || (alignment.abs() - 1.).abs() > 1e-5
                        || vertex_normal.cross(normal).length_squared() > 1e-10
                })
            {
                return Err("billboard requires matching planar geometry".into());
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn facing_preserves_pivot_shape_up_and_exact_camera_restore_including_poles() {
        let pivot = Vec3::new(473., -21., 419.);
        let normal = Vec3::NEG_Z;
        for mode in [BillboardMode::Vertical, BillboardMode::Spherical] {
            let billboard = Billboard {
                pivot: pivot.to_array(),
                normal: normal.to_array(),
                mode,
            };
            for direction in [
                Vec3::X,
                Vec3::NEG_X,
                Vec3::Z,
                Vec3::NEG_Z,
                Vec3::Y,
                Vec3::NEG_Y,
                Vec3::new(1e-6, 1., 0.),
                Vec3::new(0.3, 0.7, 0.4),
            ] {
                let eye = pivot + direction * 2.;
                let model = billboard.model(eye).unwrap();
                assert!((model.transform_point3(pivot) - pivot).length() < 0.0001);
                let actual_direction = eye - pivot;
                let desired = if mode == BillboardMode::Vertical {
                    Vec3::new(actual_direction.x, 0., actual_direction.z)
                } else {
                    actual_direction
                };
                let expected = unit_or(desired, normal);
                assert!((model.transform_vector3(normal) - expected).length() < 1e-4);
                let basis = [Vec3::X, Vec3::Y, Vec3::Z].map(|v| model.transform_vector3(v));
                for v in basis {
                    assert!((v.length_squared() - 1.).abs() < 1e-5);
                }
                assert!(basis[0].dot(basis[1]).abs() < 1e-5);
                assert!(
                    (Mat3::from_cols(basis[0], basis[1], basis[2]).determinant() - 1.).abs() < 1e-5
                );
                if mode == BillboardMode::Vertical {
                    assert!((basis[1] - Vec3::Y).length() < 1e-5);
                }
                assert_eq!(billboard.model(eye).unwrap(), model);
                let _ = billboard.model(pivot - direction * 3.).unwrap();
                assert_eq!(
                    billboard.model(eye).unwrap(),
                    model,
                    "restore cannot depend on intervening cameras"
                );
            }
            assert_eq!(billboard.model(pivot).unwrap(), Mat4::IDENTITY);
        }
        let spherical = Billboard {
            pivot: [0.; 3],
            normal: normal.to_array(),
            mode: BillboardMode::Spherical,
        };
        for eye in [Vec3::splat(f32::MAX), Vec3::splat(f32::MIN_POSITIVE)] {
            let model = spherical.model(eye).unwrap();
            assert!(model.is_finite());
            assert!(
                (model.transform_vector3(normal) - Vec3::splat(1. / 3f32.sqrt())).length() < 1e-5
            );
        }
        for source in [
            Vec3::Y,
            Vec3::NEG_Y,
            Vec3::X,
            Vec3::new(0.3, 0.4, 0.5).normalize(),
        ] {
            let billboard = Billboard {
                normal: source.to_array(),
                ..spherical
            };
            assert!(
                (billboard.model(Vec3::Y).unwrap().transform_vector3(source) - Vec3::Y).length()
                    < 1e-5
            );
        }
    }

    fn quad(blend: EffectBlend, fog: bool) -> WorldEffectLayer {
        use crate::{
            mesh::MeshVertex,
            surface::{RgbaImage, SurfaceVertex},
        };
        WorldEffectLayer {
            mesh: MeshData {
                vertices: [[0., 0., 0.], [1., 0., 0.], [0., 0., 1.]]
                    .map(|p| MeshVertex::new(p, [0., 1., 0.], [1.; 3]))
                    .to_vec(),
                indices: vec![0, 1, 2],
            },
            surface: MeshSurface {
                repeat: true,
                vertices: vec![
                    SurfaceVertex {
                        uv: [0.; 2],
                        layer: 0,
                        alpha_cutoff: 0.,
                        alpha_mode: AlphaMode::BLEND,
                        opacity: 1.,
                    };
                    3
                ],
                images: vec![RgbaImage {
                    width: 1,
                    height: 1,
                    pixels: vec![255; 4],
                }],
            },
            opacity: vec![1.; 3],
            tint: [1.; 4],
            blend,
            unlit: true,
            fog,
            billboard: None,
            animation: EffectAnimation::default(),
        }
    }

    #[test]
    fn blend_modes_select_the_extension_only_when_used_and_subtractive_refuses_fog() {
        for (blend, fog, ok, extension) in [
            (EffectBlend::Alpha, true, true, false),
            (EffectBlend::Additive, true, true, false),
            (EffectBlend::Additive, false, true, false),
            (EffectBlend::Subtractive, false, true, true),
            (EffectBlend::Subtractive, true, false, true),
        ] {
            let layer = quad(blend, fog);
            assert_eq!(layer.validate().is_ok(), ok, "{blend:?} fog={fog}");
            assert_eq!(layer.needs_extension(), extension);
        }
        let mut scrolled = quad(EffectBlend::Alpha, true);
        scrolled.animation.uv_per_tick = [0., -0.0005];
        assert!(scrolled.validate().is_ok() && scrolled.needs_extension());
        scrolled.animation.uv_per_tick = [f32::NAN, 0.];
        assert!(scrolled.validate().is_err());
        scrolled.animation.uv_per_tick = [1.5, 0.];
        assert!(scrolled.validate().is_err());
        let mut spun = quad(EffectBlend::Additive, false);
        spun.animation.spin = Some(Spin {
            pivot: [0.5, 0., 0.5],
            turns_per_tick: 0.001,
        });
        assert!(spun.validate().is_ok() && spun.needs_extension());
        spun.billboard = Some(Billboard {
            pivot: [0.; 3],
            normal: [0., 1., 0.],
            mode: BillboardMode::Spherical,
        });
        assert!(spun.validate().is_err(), "billboard and spin are exclusive");
        for rate in [0., f32::INFINITY, 0.6] {
            spun.billboard = None;
            spun.animation.spin.as_mut().unwrap().turns_per_tick = rate;
            assert!(spun.validate().is_err());
        }
    }

    #[test]
    fn animation_is_a_pure_function_of_absolute_ticks_and_static_is_identity() {
        let still = EffectAnimation::default();
        assert!(still.is_static());
        for ticks in [0, 1, 69_120, u64::MAX] {
            assert_eq!(still.model(ticks), Mat4::IDENTITY);
            assert_eq!(still.uv_offset(ticks), [0.; 2]);
        }
        let pivot = Vec3::new(520., -1., 520.);
        let spin = EffectAnimation {
            uv_per_tick: [0., -0.00029],
            spin: Some(Spin {
                pivot: pivot.to_array(),
                turns_per_tick: -0.0004363199 / std::f32::consts::TAU,
            }),
        };
        // A quarter turn's worth of ticks, computed twice: identical.
        let ticks = 3600 * 60;
        let a = spin.model(ticks);
        assert_eq!(a, spin.model(ticks), "cold restore is exact");
        assert!((a.transform_point3(pivot) - pivot).length() < 1e-3);
        let up = a.transform_vector3(Vec3::Y);
        assert!((up - Vec3::Y).length() < 1e-5, "spin keeps world up");
        // The angle advances by the per-tick rate.
        let one = spin.model(1).transform_vector3(Vec3::X);
        assert!((one.z - 0.0004363199f32.sin()).abs() < 1e-5, "{one:?}");
        let uv = spin.uv_offset(1000);
        assert!((uv[1] - (1. - 0.29)).abs() < 1e-4, "{uv:?}");
        assert_eq!(uv, spin.uv_offset(1000));
        assert_eq!(spin.model(0), Mat4::IDENTITY);
    }

    #[test]
    fn facing_rejects_nonfinite_singular_and_incompatible_vertical_inputs() {
        let valid = Billboard {
            pivot: [0.; 3],
            normal: [0., 0., 1.],
            mode: BillboardMode::Vertical,
        };
        for normal in [[0.; 3], [0., 0., 2.], [0., 1., 0.], [f32::NAN, 0., 1.]] {
            assert!(Billboard { normal, ..valid }.model(Vec3::X).is_err());
        }
        assert!(Billboard {
            pivot: [f32::INFINITY, 0., 0.],
            ..valid
        }
        .validate()
        .is_err());
        assert!(valid.model(Vec3::splat(f32::NAN)).is_err());
        assert!(Billboard {
            pivot: [-f32::MAX; 3],
            ..valid
        }
        .model(Vec3::splat(f32::MAX))
        .is_err());
    }
}
