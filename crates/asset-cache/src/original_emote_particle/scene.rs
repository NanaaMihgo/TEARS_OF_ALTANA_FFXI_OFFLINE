//! Scoped kind0B MMB distance preparation. Source bounds are not reconstructed
//! from visible vertices; retained Q/L are not reconstructed from a new camera.
use super::*;
#[cfg(test)]
mod tests;
const HK_SHA: &str = "6eec64526cf0f52bc56315fa8cfef53acd2da327ec610cd94d7120b2f09ebdda";

/// Owned model-header bounds and exact provider identity. Construction is a
/// bake/codec operation; the viewer consumes validated immutable cache data.
#[derive(Clone, Debug, PartialEq)]
pub struct SceneModelExtent {
    pub(crate) visual: u16,
    pub(crate) resource: crate::event_effects::Resource,
    pub(crate) bounds: [f32; 6],
}
impl SceneModelExtent {
    pub fn visual(&self) -> usize {
        usize::from(self.visual)
    }
    pub fn resource(&self) -> &crate::event_effects::Resource {
        &self.resource
    }
    pub fn bounds(&self) -> [f32; 6] {
        self.bounds
    }
    pub fn radius(&self) -> f32 {
        Vec3::new(
            self.bounds[1] - self.bounds[0],
            self.bounds[3] - self.bounds[2],
            self.bounds[5] - self.bounds[4],
        )
        .length()
            * 0.5
    }
    // slice::as_chunks requires1.88; preserve the declared1.87 baseline.
    #[allow(clippy::chunks_exact_to_as_chunks)]
    pub(crate) fn validate(&self, visuals: &[Visual]) -> Result<(), String> {
        if self.resource.provider != crate::event_effects::OUTER_SLOT
            || self.resource.kind != 0x2e
            || self.resource.name != *b"hk  "
            || self.resource.record != 358832
            || self.resource.folders != [*b"effe"]
            || self.resource.sha256 != crate::event_effects::sha(HK_SHA)?
            || visuals
                .get(self.visual())
                .is_none_or(|v| v.kind() != VisualKind::MmbTextured || v.name() != *b"hk  ")
            || self
                .bounds
                .iter()
                .any(|v| !v.is_finite() || v.abs() > 65536.)
            || self.bounds.chunks_exact(2).any(|v| v[0] > v[1])
            || !self.radius().is_finite()
            || self.radius() <= 0.
            || self.radius() > 65536.
        {
            return Err("Uncertified scene model-header extent/provider".into());
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SceneDistanceHistory {
    pub(crate) generator: usize,
    pub(crate) q: Vec3,
    pub(crate) local: Mat4,
    pub(crate) visibility: f32,
}
impl SceneDistanceHistory {
    pub fn generator(&self) -> usize {
        self.generator
    }
    pub fn view_point(&self) -> [f32; 3] {
        self.q.to_array()
    }
    pub fn local_matrix(&self) -> Mat4 {
        self.local
    }
    pub fn visibility(&self) -> f32 {
        self.visibility
    }
}
#[derive(Clone, Debug)]
pub(super) struct ViewContext {
    pub view: Mat4,
    pub models: Vec<SceneModelExtent>,
}
/// A parent's stored position and prepared cache, never its mesh/draw matrix.
#[derive(Clone, Debug)]
pub(super) struct Birth {
    pub position: Vec3,
    pub q: Vec3,
    pub visibility: f32,
    pub sort: f32,
}

pub(super) fn affine(view: Mat4) -> bool {
    view.is_finite()
        && view.x_axis.w == 0.
        && view.y_axis.w == 0.
        && view.z_axis.w == 0.
        && view.w_axis.w == 1.
}
pub(super) fn validate(
    set: &Particles,
    view: Mat4,
    camera: SceneEmissionCamera,
    models: &[SceneModelExtent],
) -> Result<(), String> {
    let determinant = view.determinant();
    if !affine(view)
        || !determinant.is_finite()
        || determinant.abs() < 1e-12
        || !view.inverse().is_finite()
        || view
            .inverse()
            .transform_point3(Vec3::ZERO)
            .distance(Vec3::from(camera.eye))
            > 0.01
        || models.len() > MAX_VISUALS
    {
        return Err("Scene VIEW and active camera do not form a finite current frame".into());
    }
    let mut identities = std::collections::BTreeSet::new();
    for model in models {
        model.validate(&set.visuals)?;
        if !identities.insert(model.visual) {
            return Err("Duplicate scene model extent identity".into());
        }
    }
    for g in &set.generators {
        if g.anchor != 0
            || g.create.flags & FLAG_BONE_COPY != 0
            || g.ops[0].iter().any(|op| op.code == 0x11)
            || g.ops[1]
                .iter()
                .any(|op| matches!(op.code, 0x46 | 0x47 | 0x44 | 0x53 | 0x6a))
        {
            return Err("Scene child graph needs an unsupported attachment/follow producer".into());
        }
        // The exact owned3C calls are a tail list. Collecting these calls at
        // creator completion preserves their captured pre-completion Q/V and
        // RNG order only while no later parent initialization intervenes.
        let mut burst_tail = false;
        for op in &g.ops[1] {
            if burst_tail && op.code != 0x3c {
                return Err("Scene3C requires immediate initialization interleaving not admitted by this closure".into());
            }
            burst_tail |= op.code == 0x3c;
        }
        for op in &g.ops[2] {
            // The day ops read the path view's day phase (ops_j); 50 is the
            // weather owner's opacity, which an area effect has not.
            if op.code == 0x50 {
                return Err("Scene graph requires the weather owner's opacity (update 50)".into());
            }
            if op.code != 0x2e {
                continue;
            }
            // Off the certified mesh, 2E fades by the particle's view point
            // like the other camera paths (ops_j); an MMB mesh needs its
            // model extent.
            if g.name != *b"jk06"
                && super::ops_j::distance_fade_supported(g.create.flags, op)
                && g.visual
                    .and_then(|v| set.visuals.get(usize::from(v)))
                    .is_none_or(|v| !v.kind().is_mmb())
            {
                continue;
            }
            if g.name != *b"jk06"
                || g.anchor != 0
                || g.flags != 0
                || g.create.kind != 0x0b
                || g.create.flags != 0x4000
                || g.create.life <= 0
                || op.reg != 0
                || op.args.len() != 3
                || op.word(2) != 0
                || !op.f(0).is_finite()
                || !op.f(1).is_finite()
                || op.f(0) < 0.
                || op.f(1) <= op.f(0)
                || g.visual
                    .is_none_or(|visual| !models.iter().any(|m| m.visual == visual))
            {
                return Err("Uncertified scene mesh2E subtype/program/extent context".into());
            }
        }
    }
    Ok(())
}
pub(super) fn local(p: &Particle) -> Mat4 {
    local_matrix(p.rotation, p.scale * p.particle_scale, p.flags)
}
pub(super) fn distance(history: &SceneDistanceHistory, radius: f32) -> f32 {
    history.q.length() + history.local.transform_vector3(Vec3::X * radius).length()
}
pub(super) fn factor(op: &Op, distance: f32) -> f32 {
    if !distance.is_finite() || distance <= 0. || distance > op.f(1) {
        0.
    } else if distance < op.f(0) {
        1.
    } else {
        1. - (distance - op.f(0)) / (op.f(1) - op.f(0))
    }
}

impl Simulation {
    /// Prepare the bounded scene's raw-source vertices in native world space.
    /// The caller applies the zone Y reflection once. Sampling a new published
    /// draw view changes only bit14's alternate basis, never retained Q/L,
    /// visibility, alpha, RNG or the effect clock.
    pub fn scene_draws(&self, set: &Particles, native_view: Mat4) -> Result<Vec<Draw>, String> {
        let determinant = native_view.determinant();
        if !affine(native_view) || !determinant.is_finite() || determinant.abs() < 1e-12 {
            return Err("Scene draw requires a finite invertible native camera".into());
        }
        // Invert the proved affine camera as [R^-1,-R^-1*t;0,1]. A
        // general cofactor4x4 inverse can round its homogeneous1 to1+ulp
        // even for an ordinary oblique camera. Constructing the affine row
        // algebraically preserves it; this neither clamps an unknown input
        // nor requires the legitimate alternate basis/zero-Z mesh L invert.
        let inverse_linear = glam::Mat3::from_mat4(native_view)
            .try_inverse()
            .ok_or("Scene draw camera linear inverse is singular")?;
        let inverse_view = Mat4::from_cols(
            inverse_linear.x_axis.extend(0.),
            inverse_linear.y_axis.extend(0.),
            inverse_linear.z_axis.extend(0.),
            (-(inverse_linear * native_view.w_axis.truncate())).extend(1.),
        );
        if !inverse_view.is_finite() {
            return Err("Scene draw camera inverse is nonfinite".into());
        }
        self.validate_scene_history(set)?;
        let alternate = Mat4::from_cols(
            glam::Vec4::X,
            native_view.y_axis,
            glam::Vec4::Z,
            glam::Vec4::W,
        );
        let mut draws = Vec::new();
        for p in &self.particles {
            let g = &set.generators[p.generator];
            let visual = g
                .visual()
                .map(|index| {
                    set.visuals
                        .get(index)
                        .ok_or("Scene draw references a missing visual")
                })
                .transpose()?;
            let alternate_selected = p.flags & ((1 << 13) | (1 << 14)) != 0;
            if alternate_selected
                && (p.flags != 0x4000
                    || g.create.flags != 0x4000
                    || g.create.kind != 0x0b
                    || g.anchor != 0
                    || g.flags != 0
                    || !matches!(
                        &g.name,
                        b"jk06" | b"hkf1" | b"hkf2" | b"hkf3" | b"hkf4" | b"hkf5" | b"asin"
                    )
                    || visual.is_none_or(|v| {
                        v.kind() != VisualKind::MmbTextured || v.name() != *b"hk  "
                    }))
            {
                return Err("Uncertified scene alternate-view flags/subtype/source".into());
            }
            let Some(mut draw) = self.draw_particle(set, p) else {
                continue;
            };
            // The update factor of the fade ops a path view ran (ops_j).
            if let Some(&factor) = self.weather_factors.get(&p.id) {
                draw.tint[3] *= factor;
                if draw.tint[3] <= 1e-3 {
                    continue;
                }
            }
            if alternate_selected {
                let history = &self.scene_history[&p.id];
                // D=[A14*ownL,Q]. Neither A14 nor ownL need be invertible;
                // actual hk has zero-Z scale and an extreme view can shear
                // or collapse the alternate basis without invalid geometry.
                let mut prepared = alternate * history.local;
                prepared.w_axis = history.q.extend(1.);
                draw.matrix = inverse_view * prepared;
                draw.facing = Facing::Fixed;
                if !affine(draw.matrix) {
                    return Err(format!(
                        "Scene alternate-view draw is not finite affine: particle{} generator{} flags{:08x} tick{:?}; camera{:?}; Q{:?}; L{:?}; draw{:?}",
                        p.id, String::from_utf8_lossy(&g.name), p.flags, self.tick,
                        native_view.to_cols_array(), history.q.to_array(),
                        history.local.to_cols_array(), draw.matrix.to_cols_array()
                    ));
                }
            }
            draws.push(draw);
        }
        Ok(draws)
    }
}
