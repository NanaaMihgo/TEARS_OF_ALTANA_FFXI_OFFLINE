//! Encoded/literal MMB scenery generators launched by event action programs
//! (the area routine `skai` of file 292). Behaviour from the clean-room spec
//! SPEC-event-area-mmb-scenery; this module holds the bake admission rule, the
//! prepared sort key (bit27, §2.1), the near-camera bias depth offset (§2.2,
//! completed by SPEC-event-mmb-light-intensity-depth-offset §2) and the bit16
//! fixed-function vertex lighting (§5).
use super::{Create, Generator, Op, Section};
use glam::{Mat3, Vec3};

/// Create bit12: depth writes on (§3).
pub const FLAG_DEPTH_WRITE: u32 = 1 << 12;
/// Create bit16: fixed-function lighting of the MMB vertices (§5).
pub const FLAG_LIT: u32 = 1 << 16;
/// Create bit22: the prepared key is the bias alone.
pub const FLAG_BIAS_ONLY: u32 = 1 << 22;
/// Create bit27: key `B − Q.z + 400`, overriding bit22 (§2.1).
pub const FLAG_RAISED: u32 = 1 << 27;
/// The float at 0x1031FEE4 (§2.1).
pub const RAISED_KEY: f32 = 400.;
/// The create flag words evidenced for these generators (§1.1): bits 12, 16
/// and 27 only. Any other word stays an explicit refusal.
pub const EVIDENCED_FLAGS: [u32; 3] = [0, 0x0801_0000, 0x0801_1000];

/// The authored sort bias of the init list (ops 0x30 / 0x72), 0 when absent.
/// Op 0x72 additionally scales by the actor size, which never produces a
/// non-zero value from a zero word.
fn authored_bias(init: &[Op]) -> f32 {
    init.iter()
        .rev()
        .find(|op| matches!(op.code, 0x30 | 0x72))
        .map_or(0., |op| op.f(0))
}

/// The native camera near and far planes (camera reset; SPEC-event-mmb-
/// light-intensity-depth-offset §2.1).
pub const NATIVE_NEAR: f32 = 0.1;
pub const NATIVE_FAR: f32 = 65535.;
/// The bias depth offset fades out at this view distance (§2.2).
pub const OFFSET_RANGE: f32 = 32.;
/// Δ = f³ × OFFSET_SCALE × B.
pub const OFFSET_SCALE: f32 = 0.03;

/// Whether the near-camera bias depth offset of §2.2 is switched on: bit27
/// clear, bit22 clear and a non-zero bias.
pub fn needs_bias_depth_offset(flags: u32, bias: f32) -> bool {
    flags & (FLAG_RAISED | FLAG_BIAS_ONLY) == 0 && bias != 0.
}

/// Whether a switched-on offset with bias `bias` can reach a non-positive
/// shifted near plane (f³ × 0.03 × B ≥ near, i.e. B ≥ 10/3), where the native
/// projection is degenerate and its behaviour is not specified.
fn offset_degenerate(bias: f32) -> bool {
    OFFSET_SCALE * bias >= NATIVE_NEAR
}

/// The depth-only shift of one switched-on item, from Δ: both native clip
/// planes move by −Δ, so the item is depth-tested as if each fragment at
/// native view depth d sat at `1/d_eff = alpha + beta / d` of the unshifted
/// projection (SPEC-event-mmb-light-intensity-depth-offset §2.2). x and y are
/// untouched.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DepthShift {
    pub delta: f32,
    pub alpha: f32,
    pub beta: f32,
}

/// The §2.2 shift of one draw: None when the switch is off or the origin's
/// view distance |Q.z| exceeds 32 (no offset). Refuses a degenerate shifted
/// near plane (never admitted at bake, see `admit`).
pub fn bias_depth_shift(flags: u32, bias: f32, q_z: f32) -> Result<Option<DepthShift>, String> {
    if !bias.is_finite() || !q_z.is_finite() {
        return Err("nonfinite event MMB depth offset input".into());
    }
    let z = q_z.abs();
    if !needs_bias_depth_offset(flags, bias) || z > OFFSET_RANGE {
        return Ok(None);
    }
    let f = 1. - z * (1. / OFFSET_RANGE);
    let delta = f * f * f * OFFSET_SCALE * bias;
    let (near, far) = (NATIVE_NEAR - delta, NATIVE_FAR - delta);
    if near <= 0. {
        return Err("event MMB bias depth offset reaches a non-positive near plane".into());
    }
    Ok(Some(DepthShift {
        delta,
        alpha: delta / (NATIVE_FAR * NATIVE_NEAR),
        beta: far * near / (NATIVE_FAR * NATIVE_NEAR),
    }))
}

/// The native normalized depth of the left-handed projection with planes
/// `near`/`far` at view depth `d` (`far/(far − near) × (1 − near/d)`).
pub fn native_depth(near: f32, far: f32, d: f32) -> f32 {
    far / (far - near) * (1. - near / d)
}

/// Bake admission of one event-presented generator drawing a type-2E model
/// (SPEC-event-area-mmb-scenery §1, §2.2, §4). `ops` are the generator's
/// four resolved command lists.
pub(crate) fn admit(create: &Create, anchor: u32, ops: &[Vec<Op>; 4]) -> Result<(), String> {
    if create.kind != 0x0b {
        return Err(format!(
            "event MMB scenery admits only kind 0B meshes (kind {:02x})",
            create.kind
        ));
    }
    if !EVIDENCED_FLAGS.contains(&create.flags) {
        return Err(format!(
            "event MMB scenery create flags {:08x} are outside the evidenced set (bits 12/16/27)",
            create.flags
        ));
    }
    if anchor != 0 {
        return Err(format!(
            "event MMB scenery admits only anchor word 0 (identity world frame), not {anchor:08x}"
        ));
    }
    // Anchor 0 builds an identity frame and never refreshes it (§4); an
    // emitter list (follow op 0x11 and friends) is outside that evidence.
    if !ops[Section::Emitter as usize].is_empty() {
        return Err("event MMB scenery with an emitter list is not evidenced".into());
    }
    // Child or inherited frames (§4) would replace the identity frame.
    if ops
        .iter()
        .flatten()
        .any(|op| matches!(op.code, 0x44 | 0x45 | 0x53 | 0x6a))
    {
        return Err("event MMB scenery with a child or inherited frame is not evidenced".into());
    }
    let bias = authored_bias(&ops[Section::Init as usize]);
    if !bias.is_finite() {
        return Err("event MMB scenery sort bias is not finite".into());
    }
    if needs_bias_depth_offset(create.flags, bias) && offset_degenerate(bias) {
        return Err(format!(
            "event MMB scenery bias {bias} can shift the native near plane to or behind the camera (bias depth offset needs B < 10/3)"
        ));
    }
    Ok(())
}

/// The prepared sort key of §2.1 from the create flags, the authored bias B
/// and the prepared view-space z of the particle origin (negative in front).
/// An item with the §2.2 offset keys like any bit22/bit27-clear item; the
/// offset moves only its depth (`bias_depth_shift`).
pub fn sort_key(flags: u32, bias: f32, q_z: f32) -> Result<f32, String> {
    if !bias.is_finite() || !q_z.is_finite() {
        return Err("nonfinite event MMB sort input".into());
    }
    Ok(if flags & FLAG_RAISED != 0 {
        bias - q_z + RAISED_KEY
    } else if flags & FLAG_BIAS_ONLY != 0 {
        bias
    } else {
        bias - q_z
    })
}

/// Whether a generator is an admitted lit event MMB item (create bit16).
pub fn lit(generator: &Generator) -> bool {
    generator.create.flags & FLAG_LIT != 0
}

/// The world light inputs of one bit16 draw: the global ambient as
/// prepared device bytes /255 and one directional light (scene mode 1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Light {
    /// Ga = trunc(128 × set-0 ambient) / 255 per channel (§5.3).
    pub ambient: [f32; 3],
    /// Ld = light colour × s.
    pub diffuse: [f32; 3],
    /// d̂: the direction the light travels, unit length, in the same space
    /// as the transformed normals.
    pub direction: Vec3,
}
impl Light {
    /// From the environment set-0 colours (0..1): the ambient is packed into
    /// the AMBIENT render state as trunc(128 × a) bytes (§5.3), the light
    /// colour is scaled by the intensity factor `s`. `toward` points at the
    /// light; the stored direction is its opposite.
    pub fn from_environment(ambient: [f32; 3], colour: [f32; 3], s: f32, toward: Vec3) -> Self {
        Self {
            ambient: ambient.map(|a| (128. * a.clamp(0., 1.)).trunc() / 255.),
            diffuse: colour.map(|c| (c * s).max(0.)),
            direction: -toward.normalize_or_zero(),
        }
    }
}

/// The normal transform of the fixed-function pipeline: the inverse
/// transpose of the draw's linear part, with no renormalization
/// (NORMALIZENORMALS is off, §5.1/§5.4).
pub fn normal_matrix(linear: Mat3) -> Option<Mat3> {
    let inverse = linear.inverse();
    (linear.determinant() != 0. && inverse.is_finite()).then(|| inverse.transpose())
}

/// The lit vertex colour of §5.4: `clamp(V.rgb × Ga + V.rgb × Ld ×
/// max(0, −n·d̂), 0, 1)`. Alpha is never lit (La = V.a).
pub fn lit_rgb(vertex: [f32; 3], normal: Vec3, light: &Light) -> [f32; 3] {
    let facing = (-normal.dot(light.direction)).max(0.);
    std::array::from_fn(|c| {
        (vertex[c] * light.ambient[c] + vertex[c] * light.diffuse[c] * facing).clamp(0., 1.)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn event_mmb_sort_key_fixtures_follow_bit27_and_bit22() {
        // SPEC-event-area-mmb-scenery §2.1 fixtures, Q.z = −d.
        let raised = 0x0801_0000;
        let raised_depth = 0x0801_1000;
        assert_eq!(sort_key(raised, -1.5, -50.).unwrap(), 448.5);
        assert_eq!(sort_key(raised_depth, 0., -50.).unwrap(), 450.);
        assert_eq!(sort_key(0, 0., -50.).unwrap(), 50.);
        assert_eq!(sort_key(raised, -1.5, -120.).unwrap(), 518.5);
        // bit27 overrides bit22; bit22 alone keys by the bias only.
        assert_eq!(
            sort_key(raised | FLAG_BIAS_ONLY, -1.5, -50.).unwrap(),
            448.5
        );
        assert_eq!(sort_key(FLAG_BIAS_ONLY, -2., -50.).unwrap(), -2.);
        // §2.2 items key like any bit22/bit27-clear item.
        assert_eq!(sort_key(0, -1.5, -50.).unwrap(), 48.5);
        // The search key above 512 follows the existing over-range rule.
        let order = super::super::weather::particle_queue_order(&[50., 518.5, 448.5]).unwrap();
        assert_eq!(order, vec![1, 2, 0]);
    }

    #[test]
    fn event_mmb_bias_depth_shift_fixtures_follow_the_shifted_projection() {
        // SPEC-event-mmb-light-intensity-depth-offset §2.2 fixtures.
        let close = |a: f32, b: f32, e: f32| (a - b).abs() <= e;
        let s = bias_depth_shift(0, -1.5, 0.).unwrap().unwrap();
        assert!(close(s.delta, -0.045, 1e-7));
        assert!(close(s.beta, 1.45, 1e-5), "{s:?}");
        let s = bias_depth_shift(0, -1.5, -16.).unwrap().unwrap();
        assert!(close(s.delta, -0.005625, 1e-8));
        assert!(close(s.beta, 1.05625, 1e-5));
        let s = bias_depth_shift(0, -2., -8.).unwrap().unwrap();
        assert!(close(s.delta, -0.0253125, 1e-8));
        let s = bias_depth_shift(0, 2., 0.).unwrap().unwrap();
        assert!(close(s.beta, 0.4, 1e-5));
        // Off: beyond 32 units, bit22 or bit27 set, or no bias.
        assert_eq!(bias_depth_shift(0, -1.5, -32.5).unwrap(), None);
        assert!(bias_depth_shift(0, -1.5, -32.).unwrap().is_some());
        assert_eq!(bias_depth_shift(FLAG_BIAS_ONLY, -1.5, 0.).unwrap(), None);
        assert_eq!(bias_depth_shift(FLAG_RAISED, -1.5, 0.).unwrap(), None);
        assert_eq!(bias_depth_shift(0, 0., 0.).unwrap(), None);
        assert!(bias_depth_shift(0, 4., 0.).is_err());
        assert!(bias_depth_shift(0, f32::NAN, 0.).is_err());
        // The effective depth reproduces the shifted projection's depth.
        let s = bias_depth_shift(0, -1.5, -4.).unwrap().unwrap();
        for d in [0.5f64, 3., 4., 10., 31.] {
            let (n, f, delta) = (
                f64::from(NATIVE_NEAR),
                f64::from(NATIVE_FAR),
                f64::from(s.delta),
            );
            let shifted = (f - delta) / (f - n) * (1. - (n - delta) / d);
            let d_eff = 1. / (f64::from(s.alpha) + f64::from(s.beta) / d);
            let plain = f / (f - n) * (1. - n / d_eff);
            assert!((shifted - plain).abs() < 1e-6, "{d}: {shifted} {plain}");
            assert!(d_eff < d);
        }
        assert!(native_depth(NATIVE_NEAR, NATIVE_FAR, 4.) > 0.97);
    }

    #[test]
    fn event_mmb_lit_colour_fixture_matches_spec_5_4() {
        // mtp2, white texel, P = V = 128/255, ambient bytes 100, light 200,
        // s = 1, mode 1.
        let light = Light::from_environment(
            [100. / 255.; 3],
            [200. / 255.; 3],
            1.,
            Vec3::new(0., 1., 0.),
        );
        assert_eq!(light.ambient, [50. / 255.; 3]);
        let v = 128f32 / 255.;
        let p = 128f32 / 255.;
        let texel = 1f32;
        let stage = |l: f32| (4. * (texel * p).clamp(0., 1.) * l).clamp(0., 1.);
        let facing = lit_rgb([v; 3], Vec3::new(0., 1., 0.), &light);
        let away = lit_rgb([v; 3], Vec3::new(0., -1., 0.), &light);
        assert!((facing[0] - 0.492118).abs() < 1e-5, "{facing:?}");
        assert!((stage(facing[0]) - 0.988104).abs() < 1e-5);
        assert!((away[0] - 0.098424).abs() < 1e-5, "{away:?}");
        assert!((stage(away[0]) - 0.197625).abs() < 1e-5);
        // Unlit (bit16 clear) saturates; alpha is never lit and saturates.
        assert_eq!(stage(v), 1.);
        let alpha = (4. * (2. * texel * p).clamp(0., 1.) * v).clamp(0., 1.);
        assert_eq!(alpha, 1.);
    }

    #[test]
    fn event_mmb_normals_are_not_renormalized_under_scale() {
        // `red` (scale 1.03, 1, 1.03): x/z normals come out about 1/1.03 short.
        let m = normal_matrix(Mat3::from_diagonal(Vec3::new(1.03, 1., 1.03))).unwrap();
        let n = m * Vec3::X;
        assert!((n.length() - 1. / 1.03).abs() < 1e-6);
        assert!(normal_matrix(Mat3::ZERO).is_none());
    }

    #[test]
    fn event_mmb_admission_refuses_unevidenced_create_flags_and_anchors() {
        let create = |flags| Create {
            flags,
            position: [-280., 0., 40.],
            kind: 0x0b,
            life: 0,
            life_random: 0,
        };
        let ops: [Vec<Op>; 4] = Default::default();
        for flags in EVIDENCED_FLAGS {
            admit(&create(flags), 0, &ops).unwrap();
        }
        // bit28 (0x18011000), bit25 or bit22 words are not evidenced.
        for flags in [0x1801_1000, 0x0a01_0000, 0x0841_0000, 0x0001_0000, 1] {
            let error = admit(&create(flags), 0, &ops).unwrap_err();
            assert!(error.contains("evidenced set"), "{error}");
        }
        assert!(admit(&create(0), 1, &ops).is_err());
        let mut kind = create(0);
        kind.kind = 0x0c;
        assert!(admit(&kind, 0, &ops).is_err());
        // §2.2: an unraised, depth-keyed item with a bias is admitted (its
        // depth offset is drawn); only a bias that can reach a non-positive
        // shifted near plane is refused.
        let biased = |b: f32| {
            let mut ops = ops.clone();
            ops[1].push(Op {
                code: 0x30,
                reg: 0,
                args: vec![b.to_bits()],
            });
            ops
        };
        admit(&create(0), 0, &biased(-1.5)).unwrap();
        admit(&create(0), 0, &biased(3.3)).unwrap();
        assert!(admit(&create(0), 0, &biased(3.4))
            .unwrap_err()
            .contains("near plane"));
        admit(&create(0x0801_0000), 0, &biased(10.)).unwrap();
        let mut emitter = ops.clone();
        emitter[0].push(Op {
            code: 0x11,
            reg: 0,
            args: vec![],
        });
        assert!(admit(&create(0), 0, &emitter).is_err());
    }
}
