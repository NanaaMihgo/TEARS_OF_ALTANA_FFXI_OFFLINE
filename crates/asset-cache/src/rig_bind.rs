//! Bounded bind/weighted-region observations for closed raw proofs only.
//! No joint names, semantic calibration, cache or gameplay admission is derived.
use crate::{
    character::{
        bind_pose, pose_mesh, sample_pose, sample_pose_clamped, AnimatedCharacter, Locomotion,
    },
    rig_probe::{self, Candidate},
};
use formats::{skeleton::Skeleton, skinned::CharacterMesh};
use glam::{Mat3, Mat4, Vec3};
use std::fmt::Write;

type Result<T> = std::result::Result<T, String>;
const MAX_BONES: usize = 108;
const MAX_PARTS: usize = 7;
const MAX_VERTICES: usize = 768;
const MAX_FACES: usize = 1060;
const MAX_EXPANDED: usize = 6360;
const MAX_BINDINGS: usize = MAX_VERTICES * 2 * 2;
const MAX_ANCHORS: usize = MAX_BONES * 8;
const NONCOLLINEAR: f32 = 1e-12;

#[derive(Clone, Debug)]
pub struct BoneObservation {
    pub index: usize,
    pub parent: usize,
    pub flags: u8,
    pub source_rotation: [f32; 4],
    pub source_translation: [f32; 3],
    /// Column-major P * source-global-bind, P(x,y,z)=(-z,-y,x).
    pub bind_engine: [f32; 16],
    pub determinant: f32,
}
#[derive(Clone, Debug)]
struct PartObservation {
    index: usize,
    tag: [u8; 4],
    header: [u16; 3],
    vertices: usize,
    faces: usize,
    palette: Vec<u16>,
    expanded_start: usize,
    expanded_count: usize,
}
#[derive(Clone, Debug)]
struct BindingObservation {
    part: usize,
    vertex: usize,
    side: u8,
    influence: usize,
    raw: u16,
    palette: bool,
    palette_index: usize,
    bone: usize,
    /// Reflected source axis of the mirrored copy; kind 0 reflects nothing.
    axis: Option<usize>,
    weight: f32,
    position: [f32; 3],
    normal: [f32; 3],
}
#[derive(Clone, Debug)]
struct FaceObservation {
    part: usize,
    ordinal: usize,
    vertices: [u16; 3],
}
#[derive(Clone, Debug)]
struct AnchorObservation {
    bone: usize,
    part: usize,
    vertex: usize,
    side: u8,
    expanded_index: usize,
    local_engine: [f32; 3],
    posed_engine: [f32; 3],
}
#[derive(Default)]
struct Geometry {
    parts: Vec<PartObservation>,
    bindings: Vec<BindingObservation>,
    faces: Vec<FaceObservation>,
    anchors: Vec<AnchorObservation>,
    noncollinear: Vec<bool>,
}
#[derive(Debug)]
pub struct Report {
    pub assembly: u64,
    pub bone_frame: u64,
    pub bones: Vec<BoneObservation>,
    candidate: Candidate,
    parts: Vec<PartObservation>,
    bindings: Vec<BindingObservation>,
    faces: Vec<FaceObservation>,
    anchors: Vec<AnchorObservation>,
    noncollinear: Vec<bool>,
}
impl Report {
    /// Round-trip f32 Display, no source files or unbounded debug payloads.
    pub fn to_tsv(&self) -> String {
        if self.bones.len() > MAX_BONES
            || self.parts.len() > MAX_PARTS
            || self.bindings.len() > MAX_BINDINGS
            || self.faces.len() > MAX_FACES
            || self.anchors.len() > MAX_ANCHORS
            || self.noncollinear.len() != self.bones.len()
        {
            return "metadata\tformat\tinvalid-rig-bind-report\n".into();
        }
        let mut out = String::new();
        writeln!(out, "metadata\tformat\trig-bind-v1").unwrap();
        writeln!(out, "metadata\tcandidate\t{}", self.candidate.key()).unwrap();
        writeln!(out, "metadata\tassembly\t{:016x}", self.assembly).unwrap();
        writeln!(out, "metadata\tbone_frame\t{:016x}", self.bone_frame).unwrap();
        writeln!(out, "metadata\tbones\t{}", self.bones.len()).unwrap();
        for (i, source) in rig_probe::files(self.candidate).iter().enumerate() {
            writeln!(
                out,
                "metadata\tsource\t{i}\t{}\t{}\t{}",
                source.path, source.bytes, source.sha256
            )
            .unwrap();
        }
        out.push_str("metadata\tcolumns\tbone\tindex\tparent\tflags\tqx\tqy\tqz\tqw\ttx\tty\ttz");
        for i in 0..16 {
            write!(out, "\tm{i}").unwrap();
        }
        out.push_str("\tdeterminant\n");
        out.push_str("metadata\tcolumns\tpart\tindex\ttag\th0\th1\th2\tvertices\tfaces\tpalette_csv\texpanded_start\texpanded_count\n");
        out.push_str("metadata\tcolumns\tbinding\tpart\tvertex\tside\tinfluence\traw\tmode\tpalette_index\tbone\taxis\tweight\tpx\tpy\tpz\tnx\tny\tnz\n");
        out.push_str("metadata\tcolumns\tface\tpart\tordinal\tv0\tv1\tv2\n");
        out.push_str("metadata\tcolumns\tanchor\tbone\tpart\tvertex\tside\texpanded_index\tlocal_x\tlocal_y\tlocal_z\tposed_x\tposed_y\tposed_z\n");
        for bone in &self.bones {
            write!(out, "bone\t{}\t{}\t{}", bone.index, bone.parent, bone.flags).unwrap();
            for value in bone
                .source_rotation
                .iter()
                .chain(&bone.source_translation)
                .chain(&bone.bind_engine)
            {
                write!(out, "\t{value}").unwrap();
            }
            writeln!(out, "\t{}", bone.determinant).unwrap();
        }
        for part in &self.parts {
            let palette = if part.palette.is_empty() {
                "-".into()
            } else {
                part.palette
                    .iter()
                    .map(u16::to_string)
                    .collect::<Vec<_>>()
                    .join(",")
            };
            writeln!(
                out,
                "part\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                part.index,
                String::from_utf8_lossy(&part.tag),
                part.header[0],
                part.header[1],
                part.header[2],
                part.vertices,
                part.faces,
                palette,
                part.expanded_start,
                part.expanded_count
            )
            .unwrap();
        }
        for b in &self.bindings {
            write!(
                out,
                "binding\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                b.part,
                b.vertex,
                b.side,
                b.influence,
                b.raw,
                if b.palette { "palette" } else { "direct" },
                b.palette_index,
                b.bone,
                b.axis.map_or("none".to_owned(), |a| a.to_string()),
                b.weight
            )
            .unwrap();
            for value in b.position.iter().chain(&b.normal) {
                write!(out, "\t{value}").unwrap();
            }
            out.push('\n');
        }
        for f in &self.faces {
            writeln!(
                out,
                "face\t{}\t{}\t{}\t{}\t{}",
                f.part, f.ordinal, f.vertices[0], f.vertices[1], f.vertices[2]
            )
            .unwrap();
        }
        for a in &self.anchors {
            write!(
                out,
                "anchor\t{}\t{}\t{}\t{}\t{}",
                a.bone, a.part, a.vertex, a.side, a.expanded_index
            )
            .unwrap();
            for value in a.local_engine.iter().chain(&a.posed_engine) {
                write!(out, "\t{value}").unwrap();
            }
            out.push('\n');
        }
        for (bone, available) in self.noncollinear.iter().enumerate() {
            writeln!(
                out,
                "metadata\tanchor_noncollinear\t{bone}\t{}",
                u8::from(*available)
            )
            .unwrap();
        }
        if out.len() > 2 * 1024 * 1024 {
            return "metadata\tformat\tinvalid-rig-bind-report\n".into();
        }
        out
    }
}
fn presentation() -> Mat4 {
    crate::character::actor_frame()
}
fn expected_assembly(candidate: Candidate) -> Result<u64> {
    match candidate {
        Candidate::MithraRaw108 => Ok(0x43d743773bdef01d),
        Candidate::GalkaRaw107 => Ok(0x5c69ed06946494df),
        Candidate::TaruRaw93 => Ok(0xbb40d615d4fa12b0),
        Candidate::TaruAlternateHeadRaw93 => Ok(0x708e55109ddfc157),
        _ => Err("Bind observations accept only the two closed raw candidates".into()),
    }
}
fn checked_bind(skeleton: &Skeleton) -> Result<Vec<Mat4>> {
    if skeleton.bones.is_empty() || skeleton.bones.len() > MAX_BONES {
        return Err("Bind graph count outside bound".into());
    }
    for (i, bone) in skeleton.bones.iter().enumerate() {
        let norm: f32 = bone.rotation.iter().map(|v| v * v).sum();
        if (i == 0 && bone.parent != 0)
            || (i > 0 && bone.parent as usize >= i)
            || bone
                .rotation
                .iter()
                .chain(&bone.translation)
                .any(|v| !v.is_finite())
            || (norm - 1.).abs() > 0.001
        {
            return Err("Invalid bind graph parent/transform".into());
        }
    }
    let bind = bind_pose(skeleton).map_err(|e| e.to_string())?;
    for matrix in &bind {
        let det = Mat3::from_mat4(*matrix).determinant();
        if !matrix.is_finite() || !det.is_finite() || !(0.0001..=100.).contains(&det) {
            return Err("Invalid bind matrix/basis".into());
        }
    }
    Ok(bind)
}
fn resolve(
    part: &CharacterMesh,
    raw: u16,
    mirrored: bool,
    bones: usize,
) -> Result<(usize, Option<usize>, usize)> {
    let index = usize::from(if mirrored {
        (raw >> 7) & 127
    } else {
        raw & 127
    });
    let bone = if part.header_words[1] & 0x80 != 0 {
        usize::from(
            *part
                .bone_palette
                .get(index)
                .ok_or("Bind palette index outside part")?,
        )
    } else {
        index
    };
    let axis = match raw >> 14 {
        0 => None,
        kind => Some(usize::from(kind) - 1),
    };
    if bone >= bones {
        return Err("Resolved bind outside skeleton".into());
    }
    Ok((bone, axis, index))
}
fn reflected(mut point: Vec3, axis: Option<usize>, mirrored: bool) -> Vec3 {
    if let (true, Some(axis)) = (mirrored, axis) {
        point[axis] = -point[axis];
    }
    point
}
fn noncollinear(points: &[AnchorObservation]) -> bool {
    for (i, a) in points.iter().enumerate() {
        for (j, b) in points.iter().enumerate().skip(i + 1) {
            for c in points.iter().skip(j + 1) {
                if (Vec3::from_array(b.local_engine) - Vec3::from_array(a.local_engine))
                    .cross(Vec3::from_array(c.local_engine) - Vec3::from_array(a.local_engine))
                    .length_squared()
                    > NONCOLLINEAR
                {
                    return true;
                }
            }
        }
    }
    false
}
fn spread(mut candidates: Vec<AnchorObservation>) -> Vec<AnchorObservation> {
    let mut unique: Vec<AnchorObservation> = Vec::new();
    for candidate in candidates.drain(..) {
        let p = Vec3::from_array(candidate.local_engine);
        if unique
            .iter()
            .all(|a| p.distance_squared(Vec3::from_array(a.local_engine)) > 1e-10)
        {
            unique.push(candidate);
        }
    }
    if unique.is_empty() {
        return unique;
    }
    let mut selected = vec![unique.remove(0)];
    while selected.len() < 8 && !unique.is_empty() {
        let score = |candidate: &AnchorObservation| {
            let p = Vec3::from_array(candidate.local_engine);
            if selected.len() == 2 {
                let a = Vec3::from_array(selected[0].local_engine);
                let b = Vec3::from_array(selected[1].local_engine);
                (b - a).cross(p - a).length_squared()
            } else {
                selected
                    .iter()
                    .map(|a| p.distance_squared(Vec3::from_array(a.local_engine)))
                    .fold(f32::INFINITY, f32::min)
            }
        };
        let mut best = 0;
        for i in 1..unique.len() {
            if score(&unique[i]) > score(&unique[best]) {
                best = i;
            }
        }
        selected.push(unique.remove(best));
    }
    selected
}
fn geometry(parts: &[CharacterMesh], bind: &[Mat4]) -> Result<Geometry> {
    if parts.is_empty()
        || parts.len() > MAX_PARTS
        || bind.is_empty()
        || bind.len() > MAX_BONES
        || parts.iter().map(|p| p.vertices.len()).sum::<usize>() > MAX_VERTICES
        || parts.iter().map(|p| p.faces.len()).sum::<usize>() > MAX_FACES
    {
        return Err("Bind geometry outside extent bound".into());
    }
    let mesh = crate::character::pose_mesh(parts, bind).map_err(|e| e.to_string())?;
    if mesh.vertices.len() > MAX_EXPANDED
        || mesh
            .vertices
            .iter()
            .any(|v| v.position.iter().any(|n| !n.is_finite()))
    {
        return Err("Expanded bind mesh outside bound".into());
    }
    let mut out = Geometry::default();
    let mut pools = vec![Vec::new(); bind.len()];
    let mut expanded = 0usize;
    for (part_index, part) in parts.iter().enumerate() {
        if part.vertices.is_empty()
            || part.faces.is_empty()
            || part.header_words[2] > 1
            || part.bone_palette.len() > MAX_BONES
            || part
                .bone_palette
                .iter()
                .any(|b| usize::from(*b) >= bind.len())
        {
            return Err("Invalid observed bind part".into());
        }
        let start = expanded;
        for (ordinal, face) in part.faces.iter().enumerate() {
            if face
                .indices
                .iter()
                .any(|i| usize::from(*i) >= part.vertices.len())
            {
                return Err("Bind face outside part vertices".into());
            }
            out.faces.push(FaceObservation {
                part: part_index,
                ordinal,
                vertices: face.indices,
            });
        }
        for mirrored in [false, true] {
            if mirrored && part.header_words[2] == 0 {
                continue;
            }
            for (vertex_index, vertex) in part.vertices.iter().enumerate() {
                if !(1..=2).contains(&vertex.influence_count)
                    || vertex
                        .positions
                        .iter()
                        .flatten()
                        .chain(vertex.normals.iter().flatten())
                        .chain(&vertex.weights)
                        .any(|v| !v.is_finite())
                    || vertex.weights.iter().any(|v| !(0. ..=1.).contains(v))
                    || (vertex.weights.iter().sum::<f32>() - 1.).abs() > 0.0001
                {
                    return Err("Invalid observed weighted bind vertex".into());
                }
                for influence in 0..usize::from(vertex.influence_count) {
                    let raw = vertex.bindings[influence];
                    let (bone, axis, index) = resolve(part, raw, mirrored, bind.len())?;
                    out.bindings.push(BindingObservation {
                        part: part_index,
                        vertex: vertex_index,
                        side: u8::from(mirrored),
                        influence,
                        raw,
                        palette: part.header_words[1] & 0x80 != 0,
                        palette_index: index,
                        bone,
                        axis,
                        weight: vertex.weights[influence],
                        position: vertex.positions[influence],
                        normal: vertex.normals[influence],
                    });
                }
            }
            for face in &part.faces {
                let mut ids = face.indices;
                ids.swap(0, 1);
                if mirrored {
                    ids.swap(0, 1);
                }
                for id in ids {
                    let vertex = &part.vertices[usize::from(id)];
                    if vertex.influence_count == 1 && vertex.weights[0] == 1. {
                        let (bone, axis, _) =
                            resolve(part, vertex.bindings[0], mirrored, bind.len())?;
                        let point =
                            reflected(Vec3::from_array(vertex.positions[0]), axis, mirrored);
                        let local =
                            presentation().transform_vector3(Mat3::from_mat4(bind[bone]) * point);
                        let expected = presentation().transform_point3(
                            bind[bone].transform_vector3(point) + bind[bone].w_axis.truncate(),
                        );
                        let actual = Vec3::from_array(
                            mesh.vertices
                                .get(expanded)
                                .ok_or("Bind expanded corner missing")?
                                .position,
                        );
                        if !local.is_finite() || actual.distance(expected) > 0.0002 {
                            return Err(
                                "Bind anchor differs from production expanded corner".into()
                            );
                        }
                        pools[bone].push(AnchorObservation {
                            bone,
                            part: part_index,
                            vertex: usize::from(id),
                            side: u8::from(mirrored),
                            expanded_index: expanded,
                            local_engine: local.to_array(),
                            posed_engine: actual.to_array(),
                        });
                    }
                    expanded += 1;
                }
            }
        }
        out.parts.push(PartObservation {
            index: part_index,
            tag: part.tag,
            header: part.header_words,
            vertices: part.vertices.len(),
            faces: part.faces.len(),
            palette: part.bone_palette.clone(),
            expanded_start: start,
            expanded_count: expanded - start,
        });
    }
    if expanded != mesh.vertices.len() || out.bindings.len() > MAX_BINDINGS {
        return Err("Bind expanded geometry mismatch".into());
    }
    for pool in pools {
        let selected = spread(pool);
        out.noncollinear.push(noncollinear(&selected));
        out.anchors.extend(selected);
    }
    Ok(out)
}
/// Observe only an exact fully audited source assembly; no source I/O occurs.
pub fn observe(candidate: Candidate, character: &AnimatedCharacter) -> Result<Report> {
    let proof = rig_probe::audit(candidate, character)?;
    if proof.identity != expected_assembly(candidate)? {
        return Err("Bind observation assembly identity changed".into());
    }
    let bind = checked_bind(&character.skeleton)?;
    let bones = character
        .skeleton
        .bones
        .iter()
        .zip(&bind)
        .enumerate()
        .map(|(index, (source, matrix))| {
            let engine = presentation() * *matrix;
            BoneObservation {
                index,
                parent: usize::from(source.parent),
                flags: source.flags,
                source_rotation: source.rotation,
                source_translation: source.translation,
                bind_engine: engine.to_cols_array(),
                determinant: Mat3::from_mat4(engine).determinant(),
            }
        })
        .collect();
    let g = geometry(&character.parts, &bind)?;
    Ok(Report {
        assembly: proof.identity,
        bone_frame: proof.bone_frame,
        bones,
        candidate,
        parts: g.parts,
        bindings: g.bindings,
        faces: g.faces,
        anchors: g.anchors,
        noncollinear: g.noncollinear,
    })
}
/// Actual uncalibrated joint origins in the engine's presentation axes.
pub fn joint_positions(
    candidate: Candidate,
    character: &AnimatedCharacter,
    sample: Option<(Locomotion, f32)>,
) -> Result<Vec<[f32; 3]>> {
    let proof = rig_probe::audit(candidate, character)?;
    if proof.identity != expected_assembly(candidate)? {
        return Err("Joint position assembly identity changed".into());
    }
    let pose = if let Some((state, frame)) = sample {
        if !frame.is_finite() {
            return Err("Nonfinite joint observation frame".into());
        }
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
                character
                    .clips
                    .iter()
                    .find(|clip| clip.tag == *tag)
                    .ok_or("Missing observed joint clip".to_owned())
            })
            .collect::<Result<Vec<_>>>()?;
        if state == Locomotion::Downed {
            sample_pose_clamped(&character.skeleton, &clips, frame)
        } else {
            sample_pose(&character.skeleton, &clips, frame)
        }
        .map_err(|e| e.to_string())?
    } else {
        checked_bind(&character.skeleton)?
    };
    if pose.len() != character.skeleton.bones.len() || pose.iter().any(|matrix| !matrix.is_finite())
    {
        return Err("Invalid sampled joint extent/pose".into());
    }
    Ok(pose
        .into_iter()
        .map(|matrix| {
            presentation()
                .transform_point3(matrix.transform_point3(Vec3::ZERO))
                .to_array()
        })
        .collect())
}

/// Bounded, read-only motion evidence for the two exact Tarutaru source
/// assemblies. The reported indices are geometric candidates, not anatomical
/// names or an authorized attachment calibration.
pub fn tar_motion_observations(
    candidate: Candidate,
    character: &AnimatedCharacter,
) -> Result<String> {
    let proof = rig_probe::audit(candidate, character)?;
    let expected = expected_assembly(candidate)?;
    if proof.identity != expected
        || !matches!(
            candidate,
            Candidate::TaruRaw93 | Candidate::TaruAlternateHeadRaw93
        )
    {
        return Err("Tar motion observations require an exact Tar source assembly".into());
    }
    // The arm chain comes from the typed parent graph and hand-mesh bindings;
    // tracing these indices still does not give them retail semantic names.
    const PAIRS: [[u8; 8]; 9] = [
        *b"na00na01",
        *b"na10na11",
        *b"na20na21",
        *b"ma00ma01",
        *b"ma10ma11",
        *b"ma20ma21",
        *b"sf00sf01",
        *b"sh00sh01",
        *b"si00si01",
    ];
    const PHASES: [(&str, f32); 5] = [
        ("start", 0.),
        ("quarter", 0.25),
        ("middle", 0.5),
        ("three_quarter", 0.75),
        ("end", 1.),
    ];
    let hand_part = character.parts.get(2).ok_or("Tar hand mesh missing")?;
    if hand_part.tag != *b"hh_g" {
        return Err("Tar hand part order changed".into());
    }
    let mut out = String::from(
        "pair\tphase\tframe\tmirrored_side\tbone\tparent\tx\ty\tz\thand_centroid_x\thand_centroid_y\thand_centroid_z\twrist_to_hand_centroid\n",
    );
    for pair in PAIRS {
        let a_tag: [u8; 4] = pair[..4].try_into().unwrap();
        let b_tag: [u8; 4] = pair[4..].try_into().unwrap();
        let clips = [
            character
                .clips
                .iter()
                .find(|clip| clip.tag == a_tag)
                .ok_or("Tar motion half missing")?,
            character
                .clips
                .iter()
                .find(|clip| clip.tag == b_tag)
                .ok_or("Tar motion half missing")?,
        ];
        let frame_end = f32::from(clips[0].frame_count.saturating_sub(1));
        if clips[0].frame_count != clips[1].frame_count || frame_end <= 0. {
            return Err("Tar paired motion frame counts differ".into());
        }
        for (phase, fraction) in PHASES {
            let frame = frame_end * fraction;
            let pose = sample_pose_clamped(&character.skeleton, &clips, frame)
                .map_err(|e| e.to_string())?;
            let mesh = pose_mesh(&character.parts, &pose).map_err(|e| e.to_string())?;
            let hand_start: usize = character.parts[..2]
                .iter()
                .map(|part| part.faces.len() * 3 * if part.header_words[2] == 1 { 2 } else { 1 })
                .sum();
            let hand_count =
                hand_part.faces.len() * 3 * if hand_part.header_words[2] == 1 { 2 } else { 1 };
            if mesh.vertices.len() < hand_start + hand_count {
                return Err("Tar hand expansion outside posed mesh".into());
            }
            let per_side = hand_part.faces.len() * 3;
            for side in 0..=usize::from(hand_part.header_words[2] == 1) {
                let begin = hand_start + side * per_side;
                let hand = &mesh.vertices[begin..begin + per_side];
                if hand.is_empty() {
                    return Err("Tar hand mesh has no posed vertices".into());
                }
                let centroid = hand.iter().fold(Vec3::ZERO, |sum, vertex| {
                    sum + Vec3::from_array(vertex.position)
                }) / hand.len() as f32;
                for (bone, parent) in [
                    (18usize, 5usize),
                    (20, 19),
                    (21, 20),
                    (32, 5),
                    (34, 33),
                    (35, 34),
                ] {
                    if usize::from(character.skeleton.bones[bone].parent) != parent {
                        return Err("Tar arm candidate hierarchy changed".into());
                    }
                    let position = (presentation() * pose[bone]).w_axis.truncate();
                    let distance = position.distance(centroid);
                    if !position.is_finite() || !centroid.is_finite() || !distance.is_finite() {
                        return Err("Nonfinite Tar motion observation".into());
                    }
                    writeln!(
                        out,
                        "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                        String::from_utf8_lossy(&a_tag),
                        phase,
                        frame,
                        side,
                        bone,
                        parent,
                        position.x,
                        position.y,
                        position.z,
                        centroid.x,
                        centroid.y,
                        centroid.z,
                        distance
                    )
                    .unwrap();
                }
            }
        }
    }
    if out.len() > 64 * 1024 {
        return Err("Tar motion observation report exceeds bound".into());
    }
    Ok(out)
}

/// Bounded posed-motion evidence for the two closed Mithra/Galka source
/// assemblies. Bone indices and mesh-part tags are reported verbatim; neither
/// is upgraded to an anatomical or action semantic by this diagnostic.
pub fn mg_motion_observations(
    candidate: Candidate,
    character: &AnimatedCharacter,
) -> Result<String> {
    if !matches!(candidate, Candidate::MithraRaw108 | Candidate::GalkaRaw107) {
        return Err("Mithra/Galka motion report accepts only MG-A proof candidates".into());
    }
    let proof = rig_probe::audit(candidate, character)?;
    let expected = expected_assembly(candidate)?;
    if proof.identity != expected {
        return Err("Mithra/Galka motion report requires an exact MG-A source assembly".into());
    }
    const PAIRS: [[u8; 8]; 10] = [
        *b"idl0idl1",
        *b"wlk0wlk1",
        *b"run0run1",
        *b"ded0ded1",
        *b"mi00mi01",
        *b"mi10mi11",
        *b"mw00mw01",
        *b"si10si11",
        *b"ma10ma11",
        *b"gh10gh11",
    ];
    const PHASES: [(&str, f32); 5] = [
        ("start", 0.),
        ("quarter", 0.25),
        ("middle", 0.5),
        ("three_quarter", 0.75),
        ("end", 1.),
    ];
    let mut out =
        String::from("pair\tphase\tframe\telement\tindex\tmesh_half\ttag\tparent\tx\ty\tz\n");
    for pair in PAIRS {
        let a_tag: [u8; 4] = pair[..4].try_into().unwrap();
        let b_tag: [u8; 4] = pair[4..].try_into().unwrap();
        let clips = [
            character
                .clips
                .iter()
                .find(|clip| clip.tag == a_tag)
                .ok_or("MG motion half missing")?,
            character
                .clips
                .iter()
                .find(|clip| clip.tag == b_tag)
                .ok_or("MG motion half missing")?,
        ];
        let frame_end = f32::from(clips[0].frame_count.saturating_sub(1));
        if clips[0].frame_count != clips[1].frame_count || frame_end <= 0. {
            return Err("MG paired motion frame counts differ".into());
        }
        for (phase, fraction) in PHASES {
            let frame = frame_end * fraction;
            let pose = sample_pose_clamped(&character.skeleton, &clips, frame)
                .map_err(|e| e.to_string())?;
            let mesh = pose_mesh(&character.parts, &pose).map_err(|e| e.to_string())?;
            for (index, matrix) in pose.iter().enumerate() {
                let position = (presentation() * matrix).w_axis.truncate();
                if !position.is_finite() {
                    return Err("Nonfinite MG joint observation".into());
                }
                let parent = character.skeleton.bones[index].parent;
                writeln!(
                    out,
                    "{}\t{}\t{}\tbone\t{}\t-\t-\t{}\t{}\t{}\t{}",
                    String::from_utf8_lossy(&a_tag),
                    phase,
                    frame,
                    index,
                    parent,
                    position.x,
                    position.y,
                    position.z
                )
                .unwrap();
            }
            let mut expanded_start = 0usize;
            for (index, part) in character.parts.iter().enumerate() {
                let per_half = part.faces.len() * 3;
                let halves = if part.header_words[2] == 1 { 2 } else { 1 };
                for half in 0..halves {
                    let begin = expanded_start + half * per_half;
                    let vertices = mesh
                        .vertices
                        .get(begin..begin + per_half)
                        .ok_or("MG posed part range outside expanded mesh")?;
                    if vertices.is_empty() {
                        return Err("MG source part has no posed vertices".into());
                    }
                    let centroid = vertices.iter().fold(Vec3::ZERO, |sum, vertex| {
                        sum + Vec3::from_array(vertex.position)
                    }) / vertices.len() as f32;
                    if !centroid.is_finite() {
                        return Err("Nonfinite MG part centroid".into());
                    }
                    writeln!(
                        out,
                        "{}\t{}\t{}\tpart\t{}\t{}\t{}\t-\t{}\t{}\t{}",
                        String::from_utf8_lossy(&a_tag),
                        phase,
                        frame,
                        index,
                        half,
                        String::from_utf8_lossy(&part.tag),
                        centroid.x,
                        centroid.y,
                        centroid.z
                    )
                    .unwrap();
                }
                expanded_start += per_half * halves;
            }
        }
    }
    if out.len() > 2 * 1024 * 1024 {
        return Err("MG motion observation report exceeds bound".into());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use formats::{
        skeleton::Bone,
        skinned::{Face, SkinVertex},
    };
    fn skeleton() -> Skeleton {
        let bone = |parent, translation| Bone {
            parent,
            flags: 0,
            rotation: [0., 0., 0., 1.],
            translation,
        };
        Skeleton {
            tag: *b"test",
            record_offset: 0,
            header_word: 0,
            opaque_tail_len: 0,
            bones: vec![
                bone(0, [0.12345679, -0., 4.4e-12]),
                bone(0, [1., 2., 3.]),
                bone(1, [0.2, 0., 0.]),
            ],
        }
    }
    fn part() -> CharacterMesh {
        let vertex = |position| SkinVertex {
            bindings: [0xc080, 0],
            positions: [position, [0.; 3]],
            normals: [[0., 0., 1.], [0.; 3]],
            weights: [1., 0.],
            influence_count: 1,
        };
        CharacterMesh {
            tag: *b"test",
            record_offset: 0,
            header_words: [1, 128, 1],
            bone_palette: vec![1, 2],
            vertices: vec![vertex([0.; 3]), vertex([1., 0., 0.]), vertex([0., 1., 0.])],
            faces: vec![Face {
                indices: [0, 1, 2],
                uv: None,
                texture: None,
                material: None,
                color: None,
            }],
            trailing_bytes: 0,
        }
    }
    #[test]
    fn mg_b0_parent_graph_and_finite_basis_require_real_hierarchy() {
        let s = skeleton();
        let bind = checked_bind(&s).unwrap();
        assert_eq!(bind.len(), 3);
        let mut bad = s.clone();
        bad.bones[1].parent = 1;
        assert!(checked_bind(&bad).is_err());
        let mut bad = s.clone();
        bad.bones[0].parent = 1;
        assert!(checked_bind(&bad).is_err());
        let mut bad = s.clone();
        bad.bones[2].translation[1] = f32::NAN;
        assert!(checked_bind(&bad).is_err());
        let mut bad = s;
        bad.bones[2].rotation = [0.; 4];
        assert!(checked_bind(&bad).is_err());
        assert!(expected_assembly(Candidate::Em99).is_err());
        assert!(expected_assembly(Candidate::Ef99).is_err());
        assert_eq!(
            expected_assembly(Candidate::TaruRaw93).unwrap(),
            0xbb40d615d4fa12b0
        );
        assert_eq!(
            expected_assembly(Candidate::TaruAlternateHeadRaw93).unwrap(),
            0x708e55109ddfc157
        );
        assert_eq!(
            expected_assembly(Candidate::MithraRaw108).unwrap(),
            0x43d743773bdef01d
        );
        assert_eq!(
            expected_assembly(Candidate::GalkaRaw107).unwrap(),
            0x5c69ed06946494df
        );
    }
    #[test]
    fn mg_b0_palette_mirror_and_expanded_face_anchors_match_production_geometry() {
        let bind = checked_bind(&skeleton()).unwrap();
        let p = part();
        let g = geometry(&[p], &bind).unwrap();
        assert_eq!(g.bindings.len(), 6);
        assert!(g.bindings[..3]
            .iter()
            .all(|b| b.bone == 1 && b.side == 0 && b.axis == Some(2) && b.palette_index == 0));
        assert!(g.bindings[3..]
            .iter()
            .all(|b| b.bone == 2 && b.side == 1 && b.axis == Some(2) && b.palette_index == 1));
        assert_eq!(g.parts[0].expanded_count, 6);
        assert_eq!(g.faces[0].vertices, [0, 1, 2]);
        assert_eq!(g.noncollinear, [false, true, true]);
        for a in &g.anchors {
            let expected = if a.side == 0 {
                [1, 0, 2][a.expanded_index]
            } else {
                [0, 1, 2][a.expanded_index - 3]
            };
            assert_eq!(a.vertex, expected);
            assert!(a.expanded_index < 6);
            assert!(a.posed_engine.iter().all(|v| v.is_finite()));
        }
    }
    #[test]
    fn mg_b0_direct_binding_refuses_corruption_and_reads_kind_zero_as_identity() {
        let bind = checked_bind(&skeleton()).unwrap();
        let mut direct = part();
        direct.header_words[1] = 0;
        direct.bone_palette.clear();
        for vertex in &mut direct.vertices {
            vertex.bindings[0] = 0x4101;
        }
        let g = geometry(&[direct.clone()], &bind).unwrap();
        assert!(g.bindings.iter().all(|b| !b.palette && b.axis == Some(0)));
        assert_eq!(g.bindings[0].bone, 1);
        assert_eq!(g.bindings[3].bone, 2);
        let mut bad = direct.clone();
        bad.vertices[0].weights = [0.7, 0.];
        assert!(geometry(&[bad], &bind).is_err());
        let mut bad = direct.clone();
        bad.vertices[0].normals[0][0] = f32::INFINITY;
        assert!(geometry(&[bad], &bind).is_err());
        // Reflection kind 0 is the identity (no reflection), not a refusal.
        let mut identity = direct.clone();
        identity.vertices[0].bindings[0] = 0x0101;
        let g = geometry(&[identity], &bind).unwrap();
        assert_eq!((g.bindings[0].bone, g.bindings[0].axis), (1, None));
        let mut bad = direct;
        bad.faces[0].indices[0] = 99;
        assert!(geometry(&[bad], &bind).is_err());
        let mut bad = part();
        bad.vertices[0].bindings[0] = 0xc07f;
        assert!(geometry(&[bad], &bind).is_err());
    }
    #[test]
    fn mg_b0_tsv_is_headed_bounded_and_source_floats_round_trip_exact_bits() {
        let s = skeleton();
        let bind = checked_bind(&s).unwrap();
        let g = geometry(&[part()], &bind).unwrap();
        let bones = s
            .bones
            .iter()
            .zip(&bind)
            .enumerate()
            .map(|(index, (b, m))| BoneObservation {
                index,
                parent: usize::from(b.parent),
                flags: b.flags,
                source_rotation: b.rotation,
                source_translation: b.translation,
                bind_engine: (presentation() * *m).to_cols_array(),
                determinant: Mat3::from_mat4(*m).determinant(),
            })
            .collect();
        let report = Report {
            assembly: 0x43d743773bdef01d,
            bone_frame: 0x52fb90575bb5b917,
            bones,
            candidate: Candidate::MithraRaw108,
            parts: g.parts,
            bindings: g.bindings,
            faces: g.faces,
            anchors: g.anchors,
            noncollinear: g.noncollinear,
        };
        let tsv = report.to_tsv();
        assert!(tsv.starts_with("metadata\tformat\trig-bind-v1\n"));
        assert!(tsv.contains("metadata\tcolumns\tface\tpart\tordinal\tv0\tv1\tv2\n"));
        assert_eq!(
            tsv.lines()
                .filter(|line| line.starts_with("metadata\tsource\t"))
                .count(),
            7
        );
        assert!(tsv.len() < 2 * 1024 * 1024);
        let row = tsv
            .lines()
            .find(|line| line.starts_with("bone\t0\t"))
            .unwrap()
            .split('\t')
            .collect::<Vec<_>>();
        assert_eq!(row.len(), 28);
        for i in 0..3 {
            assert_eq!(
                row[8 + i].parse::<f32>().unwrap().to_bits(),
                s.bones[0].translation[i].to_bits()
            );
        }
        assert_eq!(
            tsv.lines()
                .filter(|line| line.starts_with("anchor\t"))
                .count(),
            6
        );
    }
}
