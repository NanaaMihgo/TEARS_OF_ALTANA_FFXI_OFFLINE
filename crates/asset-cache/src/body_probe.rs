//! Closed, proof-only owned rig candidate. No creation identity, race/sex label,
//! attachment calibration, or presentation capability is registered here.
//! Source SHA256 verification is an independent audit; decoded identity is FNV.
use crate::character::{
    bind_pose, pose_mesh, sample_pose, sample_pose_clamped, AnimatedCharacter, CharacterError,
    CharacterRigFiles, Locomotion,
};
use engine::mesh::{Bounds, MeshData};
use std::{collections::BTreeSet, path::Path};

/// Seven unique files; skeleton also supplies the first motion collection.
/// Sizes are independently measured owned extents, not cryptographic checks.
pub const FILES: [(&str, u64); 7] = [
    ("ROM/32/58.DAT", 1_678_320),
    ("ROM/32/59.DAT", 97_168),
    ("ROM/32/77.DAT", 33_296),
    ("ROM/32/111.DAT", 54_992),
    ("ROM/33/28.DAT", 17_040),
    ("ROM/33/60.DAT", 26_176),
    ("ROM/33/92.DAT", 16_384),
];
const REQUIRED: [[u8; 4]; 10] = [
    *b"idl0", *b"idl1", *b"wlk0", *b"wlk1", *b"run0", *b"run1", *b"si10", *b"si11", *b"ded0",
    *b"ded1",
];

/// Canonical root and ordinary-file/aggregate bounds are enforced by
/// load_rig. The files' sizes are the reference client's in [`FILES`]; a
/// client that revised them is read as it has them (the bake tool reports
/// the difference) and validated by [`audit_candidate`].
pub fn load_candidate(root: &Path) -> Result<AnimatedCharacter, Box<dyn std::error::Error>> {
    let canonical = root.canonicalize()?;
    for (relative, _) in FILES {
        let path = canonical.join(relative).canonicalize()?;
        let metadata = std::fs::metadata(&path)?;
        if !path.starts_with(&canonical) || !metadata.is_file() || metadata.len() == 0 {
            return Err(format!("candidate extent/path mismatch: {relative}").into());
        }
    }
    let character = AnimatedCharacter::load_rig(
        &canonical,
        CharacterRigFiles {
            skeleton: FILES[0].0,
            motions: &[FILES[0].0, FILES[1].0],
            parts: &[FILES[2].0, FILES[3].0, FILES[4].0, FILES[5].0, FILES[6].0],
        },
    )?;
    audit_candidate(&character)?;
    Ok(character)
}

pub fn candidate_bind_mesh(character: &AnimatedCharacter) -> Result<MeshData, CharacterError> {
    pose_mesh(&character.parts, &bind_pose(&character.skeleton)?)
}

#[derive(Debug)]
pub struct Sample {
    pub state: Locomotion,
    pub frame: f32,
    pub bounds: Bounds,
    /// Largest absolute departure of output normal length from one.
    pub normal_length_error: f32,
}

/// One nearest pair from at most64 evenly spaced expanded vertices per part.
/// This is a sparse point-distance diagnostic, NOT a boundary/seam topology
/// test. Overlaps and nonadjacent parts may be intentional. Distances use the
/// engine's existing presentation units; no retail physical scale is inferred.
#[derive(Debug)]
pub struct SeamSample {
    pub part_a: usize,
    pub part_b: usize,
    pub sampled_a: usize,
    pub sampled_b: usize,
    pub bind_distance: f32,
    /// Track the SAME bind-selected point pair through the audited frames.
    pub max_sampled_distance: f32,
    pub min_sampled_distance: f32,
    vertex_a: usize,
    vertex_b: usize,
}

#[derive(Debug)]
pub struct Report {
    /// Canonical decoded bundle FNV fingerprint; not cryptographic provenance.
    pub identity: u64,
    pub bone_count: usize,
    pub part_count: usize,
    pub clip_count: usize,
    pub image_count: usize,
    pub source_vertex_count: usize,
    pub vertex_count: usize,
    pub triangle_count: usize,
    pub bind_bounds: Bounds,
    /// Start, half-frame interpolation, middle and end for each state.
    pub samples: Vec<Sample>,
    pub downed_terminal_clamped: bool,
    pub seams: Vec<SeamSample>,
}

fn checked_mesh(mesh: &MeshData) -> Result<(Bounds, f32), String> {
    if mesh.vertices.is_empty() || mesh.indices.is_empty() || !mesh.indices.len().is_multiple_of(3)
    {
        return Err("candidate empty/nontriangle mesh".into());
    }
    if mesh
        .indices
        .iter()
        .any(|i| *i as usize >= mesh.vertices.len())
    {
        return Err("candidate mesh index outside vertices".into());
    }
    let mut bounds = Bounds::empty();
    let mut error = 0.0f32;
    for v in &mesh.vertices {
        if !v
            .position
            .iter()
            .chain(&v.normal)
            .chain(&v.color)
            .all(|v| v.is_finite())
        {
            return Err("candidate nonfinite posed mesh".into());
        }
        let length = glam::Vec3::from_array(v.normal).length();
        if !(0.999..=1.001).contains(&length) {
            return Err("candidate degenerate/unnormalized output normal".into());
        }
        error = error.max((length - 1.).abs());
        bounds.extend(v.position);
    }
    Ok((bounds, error))
}

fn distance(mesh: &MeshData, a: usize, b: usize) -> f32 {
    (glam::Vec3::from_array(mesh.vertices[a].position)
        - glam::Vec3::from_array(mesh.vertices[b].position))
    .length()
}

fn seam_candidates(mesh: &MeshData, ranges: &[std::ops::Range<usize>]) -> Vec<SeamSample> {
    let mut out = Vec::new();
    for (a, ra) in ranges.iter().enumerate() {
        let sa: Vec<_> = ra.clone().step_by(ra.len().div_ceil(64).max(1)).collect();
        for (b, rb) in ranges.iter().enumerate().skip(a + 1) {
            let sb: Vec<_> = rb.clone().step_by(rb.len().div_ceil(64).max(1)).collect();
            let mut best = (f32::INFINITY, 0, 0);
            for &i in &sa {
                for &j in &sb {
                    let d = distance(mesh, i, j);
                    if d < best.0 {
                        best = (d, i, j);
                    }
                }
            }
            if best.0.is_finite() {
                out.push(SeamSample {
                    part_a: a,
                    part_b: b,
                    sampled_a: sa.len(),
                    sampled_b: sb.len(),
                    bind_distance: best.0,
                    max_sampled_distance: best.0,
                    min_sampled_distance: best.0,
                    vertex_a: best.1,
                    vertex_b: best.2,
                });
            }
        }
    }
    out
}

pub fn audit_candidate(character: &AnimatedCharacter) -> Result<Report, String> {
    // The reference client's body has 97 bones, 137 clips and 5 images; a
    // client that revised it may have others (the required clips, the
    // parts and every clip's bones are checked below).
    if character.skeleton.tag != *b"huf_"
        || character.skeleton.bones.is_empty()
        || character.parts.len() != 6
        || character.clips.is_empty()
        || character.images.is_empty()
        || character.alternate_surface.is_some()
    {
        return Err("unknown proof candidate layout".into());
    }
    let expected = [*b"hh_h", *b"hf_h", *b"hh_b", *b"hh_g", *b"hh_l", *b"hh_f"];
    if !character.parts.iter().map(|p| p.tag).eq(expected) {
        return Err("unknown proof candidate parts".into());
    }
    let mut tags = BTreeSet::new();
    for clip in &character.clips {
        if !tags.insert(clip.tag)
            || clip.frame_count == 0
            || !clip.timing.is_finite()
            || clip.timing <= 0.
        {
            return Err("duplicate/invalid candidate motion".into());
        }
        let mut bones = BTreeSet::new();
        for bone in &clip.bones {
            if bone.bone_index as usize >= character.skeleton.bones.len()
                || !bones.insert(bone.bone_index)
            {
                return Err("candidate motion bone outside rig/duplicated".into());
            }
            for track in bone
                .rotation
                .iter()
                .chain(&bone.translation)
                .chain(&bone.scale)
            {
                if !track.constant.is_finite()
                    || track.samples.iter().any(|v| !v.is_finite())
                    || (!track.samples.is_empty()
                        && track.samples.len() != usize::from(clip.frame_count))
                {
                    return Err("candidate invalid motion sample array".into());
                }
            }
        }
    }
    if REQUIRED.iter().any(|tag| !tags.contains(tag)) {
        return Err("candidate missing required clip".into());
    }
    for part in &character.parts {
        if part.vertices.is_empty() || part.faces.is_empty() {
            return Err("candidate empty part".into());
        }
        for vertex in &part.vertices {
            if !(1..=2).contains(&vertex.influence_count)
                || vertex
                    .positions
                    .iter()
                    .flatten()
                    .chain(vertex.normals.iter().flatten())
                    .chain(&vertex.weights)
                    .any(|v| !v.is_finite())
                || vertex.weights.iter().any(|w| !(0. ..=1.).contains(w))
                || (vertex.weights.iter().sum::<f32>() - 1.).abs() > 0.0001
            {
                return Err("candidate invalid raw skin vertex/weights".into());
            }
        }
    }
    let mut images = BTreeSet::new();
    for (name, image) in &character.images {
        let expected = u64::from(image.width) * u64::from(image.height) * 4;
        if !images.insert(*name)
            || image.width == 0
            || image.height == 0
            || image.pixels.len() as u64 != expected
        {
            return Err("candidate invalid/duplicate image".into());
        }
    }
    // Raw material blocks remain opaque bytes, not an invented float layout.
    // Validate all actual renderer material fields and texture references.
    let surface = character.surface().map_err(|e| e.to_string())?;
    for v in &surface.vertices {
        if !v.uv.iter().all(|v| v.is_finite())
            || !v.alpha_cutoff.is_finite()
            || !(0. ..=1.).contains(&v.alpha_cutoff)
            || !v.alpha_mode.valid()
            || v.layer as usize >= surface.images.len()
        {
            return Err("candidate invalid surface UV/material/layer".into());
        }
    }
    let bind = candidate_bind_mesh(character).map_err(|e| e.to_string())?;
    let (bind_bounds, _) = checked_mesh(&bind)?;
    if surface.vertices.len() != bind.vertices.len() {
        return Err("candidate mesh/surface mismatch".into());
    }
    let mut start = 0;
    let ranges: Vec<_> = character
        .parts
        .iter()
        .map(|part| {
            let count = part.faces.len() * 3 * if part.header_words[2] == 1 { 2 } else { 1 };
            let range = start..start + count;
            start += count;
            range
        })
        .collect();
    let mut seams = seam_candidates(&bind, &ranges);
    let mut samples = Vec::new();
    for state in [
        Locomotion::Idle,
        Locomotion::Walk,
        Locomotion::Run,
        Locomotion::Rest,
        Locomotion::Downed,
    ] {
        let end = character.period(state).map_err(|e| e.to_string())?;
        let required = match state {
            Locomotion::Idle => [*b"idl0", *b"idl1"],
            Locomotion::Walk => [*b"wlk0", *b"wlk1"],
            Locomotion::Run => [*b"run0", *b"run1"],
            Locomotion::Rest => [*b"si10", *b"si11"],
            Locomotion::Downed => [*b"ded0", *b"ded1"],
            Locomotion::Back => [*b"mvb0", *b"mvb1"],
            Locomotion::Left => [*b"mvl0", *b"mvl1"],
            Locomotion::Right => [*b"mvr0", *b"mvr1"],
        };
        let clips: Vec<_> = required
            .iter()
            .map(|tag| character.clips.iter().find(|c| c.tag == *tag).unwrap())
            .collect();
        for frame in [0., 0.5, end * 0.5, end] {
            let pose = if state == Locomotion::Downed {
                sample_pose_clamped(&character.skeleton, &clips, frame)
            } else {
                sample_pose(&character.skeleton, &clips, frame)
            }
            .map_err(|e| e.to_string())?;
            if pose.iter().any(|m| !m.is_finite()) {
                return Err("candidate nonfinite joint matrix".into());
            }
            let mesh = character.mesh(state, frame).map_err(|e| e.to_string())?;
            let (bounds, normal_length_error) = checked_mesh(&mesh)?;
            for seam in &mut seams {
                let d = distance(&mesh, seam.vertex_a, seam.vertex_b);
                seam.max_sampled_distance = seam.max_sampled_distance.max(d);
                seam.min_sampled_distance = seam.min_sampled_distance.min(d);
            }
            samples.push(Sample {
                state,
                frame,
                bounds,
                normal_length_error,
            });
        }
    }
    let end = character
        .period(Locomotion::Downed)
        .map_err(|e| e.to_string())?;
    let terminal = character
        .mesh(Locomotion::Downed, end)
        .map_err(|e| e.to_string())?;
    let held = character
        .mesh(Locomotion::Downed, end + 100.)
        .map_err(|e| e.to_string())?;
    if terminal != held {
        return Err("candidate downed terminal does not clamp".into());
    }
    Ok(Report {
        identity: character.identity()?,
        bone_count: character.skeleton.bones.len(),
        part_count: character.parts.len(),
        clip_count: character.clips.len(),
        image_count: character.images.len(),
        source_vertex_count: character.parts.iter().map(|p| p.vertices.len()).sum(),
        vertex_count: bind.vertices.len(),
        triangle_count: bind.triangle_count(),
        bind_bounds,
        samples,
        downed_terminal_clamped: true,
        seams,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine::mesh::MeshVertex;
    #[test]
    fn body_probe_mesh_rejects_nonfinite_normals_and_invalid_indices() {
        let mut mesh = MeshData {
            vertices: vec![MeshVertex::new([0.; 3], [0., 1., 0.], [1.; 3]); 3],
            indices: vec![0, 1, 2],
        };
        assert!(checked_mesh(&mesh).is_ok());
        mesh.vertices[0].normal = [0.; 3];
        assert!(checked_mesh(&mesh).is_err());
        mesh.vertices[0].normal = [0., 1., 0.];
        mesh.vertices[0].position[0] = f32::NAN;
        assert!(checked_mesh(&mesh).is_err());
        mesh.vertices[0].position[0] = 0.;
        mesh.indices[2] = 3;
        assert!(checked_mesh(&mesh).is_err());
    }
    #[test]
    fn body_probe_sparse_distance_uses_distinct_parts_and_fixed_points() {
        let mesh = MeshData {
            vertices: [0., 1., 3., 4.]
                .into_iter()
                .map(|x| MeshVertex::new([x, 0., 0.], [0., 1., 0.], [1.; 3]))
                .collect(),
            indices: vec![],
        };
        let seams = seam_candidates(&mesh, &[0..2, 2..4]);
        assert_eq!(seams.len(), 1);
        assert_eq!(seams[0].bind_distance, 2.);
        assert_eq!((seams[0].vertex_a, seams[0].vertex_b), (1, 2));
        assert_eq!((seams[0].sampled_a, seams[0].sampled_b), (2, 2));
    }
    #[test]
    fn body_probe_owned_candidate_and_corruption() {
        let Ok(root) = owned_tests::reference_var() else {
            return;
        };
        let mut character = load_candidate(Path::new(&root)).expect("owned proof candidate");
        let report = audit_candidate(&character).unwrap();
        assert_eq!(report.samples.len(), 20);
        assert_eq!(report.seams.len(), 15);
        assert!(report.downed_terminal_clamped);
        let saved = character.clips[1].clone();
        character.clips[1] = character.clips[0].clone();
        assert!(audit_candidate(&character)
            .unwrap_err()
            .contains("duplicate"));
        character.clips[1] = saved;
        let bone = character.clips[0].bones[0].bone_index;
        character.clips[0].bones[0].bone_index = 97;
        assert!(audit_candidate(&character)
            .unwrap_err()
            .contains("outside rig"));
        character.clips[0].bones[0].bone_index = bone;
        character.parts[0].vertices[0].weights[0] = f32::NAN;
        assert!(audit_candidate(&character).unwrap_err().contains("weights"));
    }
}
