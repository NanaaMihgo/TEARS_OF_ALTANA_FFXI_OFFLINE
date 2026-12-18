//! Closed proof-only EM/EF authored upper-body calibration audit. Geometric
//! regions and prop frames do not establish actor-left/right or retail poses.
use crate::{
    character::{
        bind_pose, sample_pose, sample_pose_clamped, AnimatedCharacter, Gesture, LocalPose,
        Locomotion,
    },
    rig_probe::{self, Candidate},
};
use engine::mesh::MeshData;
use glam::{Mat3, Mat4, Vec3};
type Result<T> = std::result::Result<T, String>;
const FRACTIONS: [f32; 5] = [0., 0.18, 0.37, 0.82, 1.];
const PHASES: [f32; 5] = [0., 0.18, 0.5, 0.82, 1.];
const GESTURES: [Gesture; 3] = [Gesture::Wave, Gesture::Bow, Gesture::Strike];
struct Spec {
    identity: u64,
    calibration: u64,
    wrist: usize,
    chains: &'static [(usize, u8)],
    regions: &'static [(usize, [f32; 3])],
}
fn spec(candidate: Candidate) -> Result<Spec> {
    Ok(match candidate {
        Candidate::Em99 => Spec {
            identity: 0xd464b5d68fe4aa0a,
            calibration: 0xf80e7f9392567fa6,
            wrist: 61,
            chains: &[
                (61, 60),
                (58, 57),
                (60, 59),
                (26, 2),
                (59, 58),
                (27, 26),
                (28, 27),
                (57, 28),
                (14, 13),
                (15, 14),
                (8, 7),
                (9, 8),
            ],
            regions: &[
                (26, [0., 1.221661, 0.032]),
                (58, [-0.239404, 1.618933, -0.014008]),
                (60, [-0.339948, 1.243867, -0.033773]),
                (61, [-0.405392, 0.954448, -0.000947]),
                (47, [0.405392, 0.954448, -0.000947]),
                (14, [-0.160102, 0.106838, -0.036781]),
                (15, [-0.167038, 0.031589, 0.083880]),
                (8, [0.160101, 0.106838, -0.036781]),
            ],
        },
        Candidate::Ef99 => Spec {
            identity: 0x08d871b1760c4f94,
            calibration: 0x57155997c591ccb1,
            wrist: 88,
            chains: &[
                (88, 87),
                (85, 84),
                (87, 86),
                (53, 2),
                (86, 85),
                (54, 53),
                (55, 54),
                (84, 55),
                (8, 7),
                (9, 8),
                (14, 13),
                (15, 14),
            ],
            regions: &[
                (53, [0., 1.156859, 0.027954]),
                (85, [-0.2, 1.524775, -0.017904]),
                (87, [-0.305454, 1.235881, -0.033671]),
                (88, [-0.403472, 0.967359, 0.009681]),
                (74, [0.403483, 0.967363, 0.009686]),
                (8, [-0.149233, 0.147454, -0.021179]),
                (9, [-0.155621, 0.025560, 0.088059]),
                (14, [0.149233, 0.147454, -0.021179]),
            ],
        },
        Candidate::MithraRaw108
        | Candidate::GalkaRaw107
        | Candidate::TaruRaw93
        | Candidate::TaruAlternateHeadRaw93 => {
            return Err(format!(
                "No semantic calibration for proof-only candidate {}",
                candidate.key()
            ));
        }
    })
}
fn presentation() -> Mat4 {
    crate::character::actor_frame()
}
fn matrix_error(a: Mat4, b: Mat4) -> f32 {
    a.to_cols_array()
        .into_iter()
        .zip(b.to_cols_array())
        .map(|(a, b)| (a - b).abs())
        .fold(0., f32::max)
}
fn checked_hand(hand: Mat4) -> Result<()> {
    let determinant = Mat3::from_mat4(hand).determinant();
    if !hand.is_finite() || !(0.0001..=100.).contains(&determinant) || hand.w_axis.w != 1. {
        return Err("Semantic hand frame is nonfinite, reflected or degenerate".into());
    }
    Ok(())
}
fn checked_mesh(mesh: &MeshData, baseline: &MeshData) -> Result<f32> {
    if mesh.vertices.len() != baseline.vertices.len()
        || mesh.indices != baseline.indices
        || mesh.vertices.is_empty()
        || mesh.vertices.len() > 25_000
        || mesh.indices.len() > 30_000
        || !mesh.indices.len().is_multiple_of(3)
    {
        return Err("Semantic pose changed bounded topology".into());
    }
    if mesh
        .indices
        .iter()
        .any(|i| *i as usize >= mesh.vertices.len())
    {
        return Err("Semantic index outside mesh".into());
    }
    let mut error = 0.0f32;
    for vertex in &mesh.vertices {
        if !vertex
            .position
            .iter()
            .chain(&vertex.normal)
            .chain(&vertex.color)
            .all(|v| v.is_finite())
        {
            return Err("Nonfinite semantic vertex".into());
        }
        let length = Vec3::from_array(vertex.normal).length();
        if !(0.999..=1.001).contains(&length) {
            return Err("Semantic normal is not unit length".into());
        }
        error = error.max((length - 1.).abs());
    }
    let bounds = mesh.bounds().ok_or("Empty semantic bounds")?;
    let span = Vec3::from_array(bounds.max) - Vec3::from_array(bounds.min);
    if !span.is_finite()
        || span.min_element() < 0.
        || span.max_element() > 10.
        || span.max_element() < 0.01
    {
        return Err("Semantic bounds outside proof extent".into());
    }
    Ok(error)
}
fn regions(c: &AnimatedCharacter, bind: &[Mat4], definition: &Spec) -> Result<()> {
    if c.skeleton.bones.len() != 99 || bind.len() != 99 {
        return Err("Semantic region extent mismatch".into());
    }
    for &(child, parent) in definition.chains {
        if c.skeleton
            .bones
            .get(child)
            .is_none_or(|b| b.parent != parent)
        {
            return Err("Semantic region parent chain differs".into());
        }
    }
    for &(index, expected) in definition.regions {
        let actual = presentation().transform_point3(bind[index].transform_point3(Vec3::ZERO));
        // Independent f64 raw-bone audit rounded to six decimals; this tolerance
        // compares geometry, not the already exact raw-frame fingerprint.
        if !actual.is_finite() || actual.distance(Vec3::from_array(expected)) > 0.0002 {
            return Err("Semantic bind region differs from independent source geometry".into());
        }
    }
    Ok(())
}
#[derive(Clone, Copy)]
struct Anchor {
    index: usize,
    local: Vec3,
}
// Recover mesh-to-wrist correspondences independently from the public skinned
// output ordering. At most eight single-influence corners are needed. These
// catch stale hand frames even when the input is a blended private local pose.
fn wrist_anchors(c: &AnimatedCharacter, definition: &Spec, bind: &[Mat4]) -> Result<Vec<Anchor>> {
    let mut anchors = Vec::new();
    let mut expanded = 0usize;
    let rotation = Mat3::from_mat4(bind[definition.wrist]);
    for part in &c.parts {
        for mirrored in [false, true] {
            if mirrored && part.header_words[2] == 0 {
                continue;
            }
            for face in &part.faces {
                let mut ids = face.indices;
                ids.swap(0, 1);
                if mirrored {
                    ids.swap(0, 1);
                }
                for id in ids {
                    let v = &part.vertices[id as usize];
                    if v.influence_count == 1 && v.weights[0] == 1. {
                        let raw = v.bindings[0];
                        let index = if mirrored {
                            (raw >> 7) & 127
                        } else {
                            raw & 127
                        };
                        let bone = if part.header_words[1] & 0x80 != 0 {
                            *part
                                .bone_palette
                                .get(index as usize)
                                .ok_or("Semantic palette overflow")?
                                as usize
                        } else {
                            index as usize
                        };
                        if bone == definition.wrist && anchors.len() < 8 {
                            let mut point = Vec3::from_array(v.positions[0]);
                            if mirrored {
                                match raw >> 14 {
                                    1 => point.x = -point.x,
                                    3 => point.z = -point.z,
                                    _ => return Err("Unknown closed wrist mirror kind".into()),
                                }
                            }
                            let local = presentation().transform_vector3(rotation * point);
                            if anchors
                                .iter()
                                .all(|a: &Anchor| a.local.distance_squared(local) > 1e-10)
                            {
                                anchors.push(Anchor {
                                    index: expanded,
                                    local,
                                });
                            }
                        }
                    }
                    expanded = expanded
                        .checked_add(1)
                        .ok_or("Semantic expanded count overflow")?;
                }
            }
        }
    }
    if anchors.len() < 3 {
        return Err("Insufficient independent wrist skin anchors".into());
    }
    Ok(anchors)
}
fn pinned_hand(mesh: &MeshData, hand: Mat4, anchors: &[Anchor]) -> Result<()> {
    checked_hand(hand)?;
    for anchor in anchors {
        let actual = Vec3::from_array(
            mesh.vertices
                .get(anchor.index)
                .ok_or("Semantic skin anchor outside mesh")?
                .position,
        );
        if hand.transform_point3(anchor.local).distance(actual) > 0.0002 {
            return Err("Hand frame lags or differs from the same posed wrist mesh".into());
        }
    }
    Ok(())
}
#[derive(Debug)]
pub struct Report {
    pub identity: u64,
    pub calibration: u64,
    pub bone_count: usize,
    pub vertex_count: usize,
    pub triangle_count: usize,
    pub locomotion_samples: usize,
    pub gesture_samples: usize,
    pub crossfade_samples: usize,
    pub max_normal_error: f32,
    /// Largest sampled gesture hand-origin step; diagnostic, not retail speed.
    pub max_hand_step: f32,
    pub feet_unchanged: bool,
    pub endpoint_exact: bool,
}
fn gesture_samples(
    c: &AnimatedCharacter,
    local: &LocalPose,
    baseline: &MeshData,
    feet: usize,
    anchors: &[Anchor],
    report: &mut Report,
) -> Result<()> {
    let base_hand = c.hand_from_local(local, None).map_err(|e| e.to_string())?;
    pinned_hand(baseline, base_hand, anchors)?;
    for gesture in GESTURES {
        let mut previous = None;
        for phase in PHASES {
            let mesh = c
                .mesh_from_local(local, Some((gesture, phase)))
                .map_err(|e| e.to_string())?;
            let hand = c
                .hand_from_local(local, Some((gesture, phase)))
                .map_err(|e| e.to_string())?;
            report.max_normal_error = report.max_normal_error.max(checked_mesh(&mesh, baseline)?);
            pinned_hand(&mesh, hand, anchors)?;
            let tail = baseline
                .vertices
                .len()
                .checked_sub(feet)
                .ok_or("Semantic feet extent overflow")?;
            if mesh.vertices[tail..] != baseline.vertices[tail..] {
                return Err("Upper-body gesture moved feet part".into());
            }
            if (phase == 0. || phase == 1.) && (mesh != *baseline || hand != base_hand) {
                return Err("Gesture endpoint does not return exactly to baseline".into());
            }
            let nearby = (phase + 0.001).min(1.);
            let next = c
                .hand_from_local(local, Some((gesture, nearby)))
                .map_err(|e| e.to_string())?;
            checked_hand(next)?;
            if matrix_error(hand, next) > 0.2 {
                return Err("Discontinuous semantic hand phase".into());
            }
            let origin = hand.transform_point3(Vec3::ZERO);
            if let Some(before) = previous {
                let step = origin.distance(before);
                if step > 3. {
                    return Err("Semantic hand origin escaped body extent".into());
                }
                report.max_hand_step = report.max_hand_step.max(step);
            }
            previous = Some(origin);
            report.gesture_samples += 1;
        }
    }
    Ok(())
}
pub fn audit(candidate: Candidate, c: &AnimatedCharacter) -> Result<Report> {
    let definition = spec(candidate)?;
    let assembly = rig_probe::audit(candidate, c)?;
    if assembly.identity != definition.identity {
        return Err("Semantic candidate assembly identity changed".into());
    }
    let calibration = c.calibration_identity().map_err(|e| e.to_string())?;
    if calibration != definition.calibration {
        return Err("Closed semantic calibration identity differs".into());
    }
    let bind = bind_pose(&c.skeleton).map_err(|e| e.to_string())?;
    regions(c, &bind, &definition)?;
    let anchors = wrist_anchors(c, &definition, &bind)?;
    let feet_part = c.parts.last().ok_or("Missing semantic feet part")?;
    let feet = feet_part
        .faces
        .len()
        .checked_mul(3)
        .and_then(|n| n.checked_mul(if feet_part.header_words[2] == 0 { 1 } else { 2 }))
        .ok_or("Semantic feet extent overflow")?;
    let surface = c.surface().map_err(|e| e.to_string())?;
    if surface.vertices.len() != assembly.vertex_count {
        return Err("Semantic surface corner count differs".into());
    }
    let mut report = Report {
        identity: assembly.identity,
        calibration,
        bone_count: 99,
        vertex_count: assembly.vertex_count,
        triangle_count: assembly.triangle_count,
        locomotion_samples: 0,
        gesture_samples: 0,
        crossfade_samples: 0,
        max_normal_error: 0.,
        max_hand_step: 0.,
        feet_unchanged: true,
        endpoint_exact: true,
    };
    for state in [
        Locomotion::Idle,
        Locomotion::Walk,
        Locomotion::Run,
        Locomotion::Rest,
        Locomotion::Downed,
    ] {
        let period = c.period(state).map_err(|e| e.to_string())?;
        let tags = match state {
            Locomotion::Idle => [*b"idl0", *b"idl1"],
            Locomotion::Walk => [*b"wlk0", *b"wlk1"],
            Locomotion::Run => [*b"run0", *b"run1"],
            Locomotion::Rest => [*b"si10", *b"si11"],
            Locomotion::Downed => [*b"ded0", *b"ded1"],
            Locomotion::Back => [*b"mvb0", *b"mvb1"],
            Locomotion::Left => [*b"mvl0", *b"mvl1"],
            Locomotion::Right => [*b"mvr0", *b"mvr1"],
        };
        let clips = tags
            .iter()
            .map(|tag| {
                c.clips
                    .iter()
                    .find(|clip| clip.tag == *tag)
                    .ok_or_else(|| "Missing semantic motion".to_owned())
            })
            .collect::<Result<Vec<_>>>()?;
        for fraction in FRACTIONS {
            let frame = period * fraction;
            let local = c
                .sample_locomotion(state, frame)
                .map_err(|e| e.to_string())?;
            let mesh = c.mesh_from_local(&local, None).map_err(|e| e.to_string())?;
            if mesh != c.mesh(state, frame).map_err(|e| e.to_string())? {
                return Err("Semantic local mesh differs from current locomotion".into());
            }
            let pose = if state == Locomotion::Downed {
                sample_pose_clamped(&c.skeleton, &clips, frame)
            } else {
                sample_pose(&c.skeleton, &clips, frame)
            }
            .map_err(|e| e.to_string())?;
            let rotation = Mat3::from_mat4(bind[definition.wrist]);
            let expected = presentation()
                * pose[definition.wrist]
                * Mat4::from_mat3(rotation.inverse())
                * presentation().inverse();
            let actual = c.hand_from_local(&local, None).map_err(|e| e.to_string())?;
            if matrix_error(actual, expected) > 0.00002
                || actual.transform_point3(Vec3::ZERO).distance(
                    presentation()
                        .transform_point3(pose[definition.wrist].transform_point3(Vec3::ZERO)),
                ) > 0.00002
            {
                return Err("No-gesture hand differs from independent posed wrist/frame".into());
            }
            gesture_samples(c, &local, &mesh, feet, &anchors, &mut report)?;
            report.locomotion_samples += 1;
        }
    }
    let idle = c
        .sample_locomotion(
            Locomotion::Idle,
            c.period(Locomotion::Idle).map_err(|e| e.to_string())? * 0.37,
        )
        .map_err(|e| e.to_string())?;
    let run = c
        .sample_locomotion(
            Locomotion::Run,
            c.period(Locomotion::Run).map_err(|e| e.to_string())? * 0.82,
        )
        .map_err(|e| e.to_string())?;
    let start = c.mesh_from_local(&idle, None).map_err(|e| e.to_string())?;
    let end = c.mesh_from_local(&run, None).map_err(|e| e.to_string())?;
    if start == end {
        return Err("Crossfade source samples alias".into());
    }
    for amount in FRACTIONS {
        let local = idle.blend(&run, amount).map_err(|e| e.to_string())?;
        let mesh = c.mesh_from_local(&local, None).map_err(|e| e.to_string())?;
        if (amount == 0. && mesh != start) || (amount == 1. && mesh != end) {
            return Err("Crossfade endpoint changed".into());
        }
        gesture_samples(c, &local, &mesh, feet, &anchors, &mut report)?;
        report.crossfade_samples += 1;
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine::mesh::MeshVertex;
    fn triangle() -> MeshData {
        MeshData {
            vertices: vec![
                MeshVertex::new([0., 0., 0.], [0., 1., 0.], [1.; 3]),
                MeshVertex::new([1., 0., 0.], [0., 1., 0.], [1.; 3]),
                MeshVertex::new([0., 0., 1.], [0., 1., 0.], [1.; 3]),
            ],
            indices: vec![0, 1, 2],
        }
    }
    #[test]
    fn mg_a_semantics_refuses_raw_candidates_before_assembly_audit() {
        let invalid = AnimatedCharacter {
            binding: Default::default(),
            skeleton: formats::skeleton::Skeleton {
                tag: *b"FAIL",
                record_offset: 0,
                header_word: 0,
                opaque_tail_len: 0,
                bones: vec![],
            },
            parts: vec![],
            clips: vec![],
            images: vec![],
            alternate_surface: None,
            original: None,
        };
        for candidate in [
            Candidate::MithraRaw108,
            Candidate::GalkaRaw107,
            Candidate::TaruRaw93,
            Candidate::TaruAlternateHeadRaw93,
        ] {
            let expected = format!(
                "No semantic calibration for proof-only candidate {}",
                candidate.key()
            );
            assert_eq!(spec(candidate).err().unwrap(), expected);
            // An invalid assembly must still report the missing semantic proof first.
            assert_eq!(audit(candidate, &invalid).unwrap_err(), expected);
        }
    }

    #[test]
    fn mg_a_semantics_retains_exact_closed_elvaan_calibrations() {
        for (candidate, identity, calibration, wrist) in [
            (Candidate::Em99, 0xd464b5d68fe4aa0a, 0xf80e7f9392567fa6, 61),
            (Candidate::Ef99, 0x08d871b1760c4f94, 0x57155997c591ccb1, 88),
        ] {
            let definition = spec(candidate).unwrap();
            assert_eq!(definition.identity, identity);
            assert_eq!(definition.calibration, calibration);
            assert_eq!(definition.wrist, wrist);
            assert_eq!(definition.chains.len(), 12);
            assert_eq!(definition.regions.len(), 8);
        }
    }

    #[test]
    fn rig_semantics_synthetic_bounds_normals_and_same_pose_anchor() {
        let baseline = triangle();
        checked_mesh(&baseline, &baseline).unwrap();
        let mut bad = baseline.clone();
        bad.vertices[0].normal = [0.; 3];
        assert!(checked_mesh(&bad, &baseline).is_err());
        bad = baseline.clone();
        bad.vertices[0].position[0] = f32::NAN;
        assert!(checked_mesh(&bad, &baseline).is_err());
        bad = baseline.clone();
        bad.vertices[0].position[0] = 30.;
        assert!(checked_mesh(&bad, &baseline).is_err());
        let anchors = [Anchor {
            index: 0,
            local: Vec3::ZERO,
        }];
        pinned_hand(&baseline, Mat4::IDENTITY, &anchors).unwrap();
        assert!(pinned_hand(&baseline, Mat4::from_translation(Vec3::X), &anchors).is_err());
        assert!(checked_hand(Mat4::from_scale(Vec3::new(-1., 1., 1.))).is_err());
    }
    #[test]
    fn rig_semantics_independent_region_parent_and_position_rejections() {
        for candidate in [Candidate::Em99, Candidate::Ef99] {
            let definition = spec(candidate).unwrap();
            let mut c = AnimatedCharacter {
                binding: Default::default(),
                skeleton: formats::skeleton::Skeleton {
                    tag: *b"elv_",
                    record_offset: 0,
                    header_word: 0,
                    opaque_tail_len: 0,
                    bones: vec![
                        formats::skeleton::Bone {
                            parent: 0,
                            flags: 0,
                            rotation: [0., 0., 0., 1.],
                            translation: [0.; 3]
                        };
                        99
                    ],
                },
                parts: vec![],
                clips: vec![],
                images: vec![],
                alternate_surface: None,
                original: None,
            };
            for &(child, parent) in definition.chains {
                c.skeleton.bones[child].parent = parent;
            }
            let mut bind = vec![Mat4::IDENTITY; 99];
            for &(index, position) in definition.regions {
                bind[index] = Mat4::from_translation(
                    presentation()
                        .inverse()
                        .transform_point3(Vec3::from_array(position)),
                );
            }
            regions(&c, &bind, &definition).unwrap();
            c.skeleton.bones[definition.wrist].parent = 0;
            assert!(regions(&c, &bind, &definition).is_err());
            c.skeleton.bones[definition.wrist].parent = definition.chains[0].1;
            bind[definition.wrist].w_axis.x += 0.01;
            assert!(regions(&c, &bind, &definition).is_err());
        }
    }
    fn owned(candidate: Candidate) {
        let Ok(root) = owned_tests::reference_var() else {
            return;
        };
        let mut c = rig_probe::load_owned(std::path::Path::new(&root), candidate).unwrap();
        let report = audit(candidate, &c).unwrap();
        assert_eq!(report.identity, spec(candidate).unwrap().identity);
        assert_eq!(report.calibration, spec(candidate).unwrap().calibration);
        assert_eq!(report.locomotion_samples, 25);
        assert_eq!(report.crossfade_samples, 5);
        assert_eq!(report.gesture_samples, 450);
        assert!(report.feet_unchanged && report.endpoint_exact);
        let old = c.skeleton.bones[spec(candidate).unwrap().wrist].parent;
        c.skeleton.bones[spec(candidate).unwrap().wrist].parent = 0;
        assert!(audit(candidate, &c).is_err());
        c.skeleton.bones[spec(candidate).unwrap().wrist].parent = old;
        let required = c
            .clips
            .iter()
            .position(|clip| clip.tag == *b"idl0")
            .unwrap();
        let old = c.clips[required].tag;
        c.clips[required].tag = *b"FAIL";
        assert!(audit(candidate, &c).is_err());
        c.clips[required].tag = old;
        let old = c.parts[0].vertices[0].weights;
        c.parts[0].vertices[0].weights = [f32::NAN, 0.];
        assert!(audit(candidate, &c).is_err());
        c.parts[0].vertices[0].weights = old;
        let old = c.parts[0].vertices[0].positions;
        c.parts[0].vertices[0].positions[0][0] = f32::INFINITY;
        assert!(audit(candidate, &c).is_err());
        c.parts[0].vertices[0].positions = old;
        c.parts[0].faces[0].uv = Some([[f32::NAN; 2]; 3]);
        assert!(audit(candidate, &c).is_err());
    }
    #[test]
    fn rig_semantics_owned_em_current_mesh_hand_feet_and_corruption() {
        owned(Candidate::Em99);
    }
    #[test]
    fn rig_semantics_owned_ef_current_mesh_hand_feet_and_corruption() {
        owned(Candidate::Ef99);
    }
}
