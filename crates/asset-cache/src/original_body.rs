//! Original body-table/attachment evidence. Deliberately separate from the
//! authored gesture calibrations and from gameplay/cache admission.
use crate::{
    character,
    rig_probe::{self, Candidate, SourceFile},
};
use formats::{
    ftable::FileTables,
    joint_reference,
    pc_tables::{self, LookRace, ModelSlot, MotionCategory},
};
use glam::{Mat4, Vec3};
use std::{fmt::Write, path::Path};

/// The reference client binary (the install the engine was made against).
/// Reference tests compare with it; a bake reads whatever client the install
/// has through [`read_client`].
pub const CLIENT: SourceFile = SourceFile {
    path: "FFXiMain.dll",
    bytes: 2_869_840,
    sha256: "3da0a1e0dc897294880c0a4bf9ea0e9c580786b2d05698290e588c761a802835",
};

/// The install's client binary and its SHA-256: the reference one or any
/// later client. It is admitted by its own tables ([`admit_client`]), not by
/// its hash: a later client moves them and adds gear groups, and the readers
/// find them by their contents.
pub fn read_client(root: &Path) -> Result<(Vec<u8>, String), String> {
    let (bytes, hash) = rig_probe::observe_source(root, CLIENT.path)?;
    admit_client(&bytes)?;
    Ok((bytes, hash))
}

/// Whether `bytes` is a client binary whose race gear tables and movement
/// motion table the readers recognise.
pub fn admit_client(bytes: &[u8]) -> Result<(), String> {
    pc_tables::gear_tables(bytes).map_err(|e| format!("{}: {e}", CLIENT.path))?;
    pc_tables::motion_table(bytes, MotionCategory::Movement)
        .map_err(|e| format!("{}: {e}", CLIENT.path))?;
    Ok(())
}
pub const CANDIDATES: [(LookRace, Candidate); 4] = [
    (LookRace::TarutaruMale, Candidate::TaruRaw93),
    (LookRace::TarutaruFemale, Candidate::TaruAlternateHeadRaw93),
    (LookRace::Mithra, Candidate::MithraRaw108),
    (LookRace::Galka, Candidate::GalkaRaw107),
];

/// Source-coordinate frame. No inverse-bind rotation, grip rotation, unit
/// scale or axis heuristic is applied. Unknown source vector semantics cannot
/// be used for a gameplay attachment until resolved.
pub fn reference_frame(
    reference: &joint_reference::Reference,
    pose: &[Mat4],
) -> Result<Mat4, String> {
    if reference.unknown != [0.; 3] || reference.offset.iter().any(|v| !v.is_finite()) {
        return Err("Unresolved/nonfinite original attachment transform".into());
    }
    let bone = pose
        .get(usize::from(reference.bone))
        .ok_or("Attachment bone outside pose")?;
    let frame = *bone * Mat4::from_translation(Vec3::from_array(reference.offset));
    if !frame.is_finite() || frame.determinant().abs() < 1e-6 {
        return Err("Invalid original attachment frame".into());
    }
    Ok(frame)
}

pub struct Evidence {
    pub bodies: String,
    pub gear_ranges: String,
    pub motion_bases: String,
    pub references: String,
    pub samples: String,
    pub sources: String,
}

/// Full validation before returning any report. No registry/profile writes.
pub fn audit(root: &Path) -> Result<Evidence, String> {
    let (dll, dll_hash) = read_client(root)?;
    let tables = pc_tables::gear_tables(&dll).map_err(|e| e.to_string())?;
    let files = FileTables::open(root).map_err(|e| e.to_string())?;
    let resolve = |fid: u32| {
        files
            .resolve(fid as usize)
            .map(|f| f.relative_path())
            .ok_or_else(|| format!("Unowned original file id {fid}"))
    };
    let mut evidence = Evidence {
        bodies: "body\tgear_table_offset\tcandidate\tassembly\tbone_frame\tface_models\tface_file\tbase_file\n".into(),
        gear_ranges: "body\tslot\tgroup\tfirst_model\tcount\tbase_file_id\tstate\n".into(),
        motion_bases: "category\ttable_offset\tbody\tbase_file_id\tbase_file\n".into(),
        references: "body\treference\tbone\tunknown_x\tunknown_y\tunknown_z\toffset_x\toffset_y\toffset_z\n".into(),
        samples: "body\tclip_pair\tframe\treference\tbone\tx\ty\tz\tdeterminant\n".into(),
        sources: "path\tbytes\tsha256\n".into(),
    };
    writeln!(
        evidence.sources,
        "{}\t{}\t{}",
        CLIENT.path,
        dll.len(),
        dll_hash
    )
    .unwrap();
    for category in MotionCategory::ALL {
        let motion = pc_tables::motion_table(&dll, category).map_err(|e| e.to_string())?;
        for (race, _) in CANDIDATES {
            let base = motion.bases[race as usize - 1];
            writeln!(
                evidence.motion_bases,
                "{category:?}\t{:x}\t{}\t{base}\t{}",
                motion.offset,
                race as u8,
                resolve(base.into())?
            )
            .unwrap();
        }
    }
    let movement =
        pc_tables::motion_table(&dll, MotionCategory::Movement).map_err(|e| e.to_string())?;
    let mut seen_sources = std::collections::BTreeSet::new();
    for (race, candidate) in CANDIDATES {
        let character = rig_probe::load_owned(root, candidate)?;
        let assembled = rig_probe::audit(candidate, &character)?;
        let appearance =
            world_core::appearance::AppearancePair::decode(race as u16, 1)?.appearance()?;
        if world_core::appearance::assembly_for(appearance) != Some(assembled.identity)
            || world_core::appearance::profile_motion_identity(appearance) != assembled.bone_frame
        {
            return Err(
                "Original source assembly/skeleton disagrees with immutable profile identity"
                    .into(),
            );
        }

        let sources = rig_probe::files(candidate);
        let table = &tables[race as usize - 1];
        let base = resolve(movement.bases[race as usize - 1].into())?;
        if base != sources[0].path {
            return Err("Original movement table disagrees with candidate".into());
        }
        let mut faces = Vec::new();
        for model in 0..32 {
            if let Some(file) = table.resolve(ModelSlot::Face, model) {
                if resolve(file)? == sources[2].path {
                    faces.push(model);
                }
            }
        }
        if faces.is_empty() {
            return Err("Candidate head is absent from its original race table".into());
        }
        for (slot, source) in [
            ModelSlot::Body,
            ModelSlot::Hands,
            ModelSlot::Legs,
            ModelSlot::Feet,
        ]
        .iter()
        .zip(&sources[3..])
        {
            let fid = table.resolve(*slot, 0).ok_or("Missing base-body model")?;
            if resolve(fid)? != source.path {
                return Err("Original base outfit disagrees with candidate".into());
            }
        }
        writeln!(
            evidence.bodies,
            "{}\t{:x}\t{}\t{:016x}\t{:016x}\t{}\t{}\t{}",
            race as u8,
            table.offset,
            candidate.key(),
            assembled.identity,
            assembled.bone_frame,
            faces
                .iter()
                .map(u16::to_string)
                .collect::<Vec<_>>()
                .join(","),
            sources[2].path,
            base
        )
        .unwrap();
        for slot in ModelSlot::ALL {
            let mut first = 0;
            for (group, range) in table.groups(slot).iter().enumerate() {
                writeln!(
                    evidence.gear_ranges,
                    "{}\t{slot:?}\t{group}\t{first}\t{}\t{}\t{}",
                    race as u8,
                    range.count,
                    range.base_file_id,
                    if range.count == 0 {
                        "empty"
                    } else if range.base_file_id == 0 {
                        "reserved"
                    } else {
                        "mapped"
                    }
                )
                .unwrap();
                first += range.count;
            }
        }
        for source in sources {
            if seen_sources.insert(source.path) {
                writeln!(
                    evidence.sources,
                    "{}\t{}\t{}",
                    source.path, source.bytes, source.sha256
                )
                .unwrap();
            }
        }
        let bytes = rig_probe::read_source(root, sources[0])?;
        let records = formats::rom::walk_chunks(&bytes).map_err(|e| e.to_string())?;
        let records: Vec<_> = records
            .iter()
            .filter(|r| r.declared & 127 == 0x29)
            .collect();
        if records.len() != 1 {
            return Err("Ambiguous original skeleton".into());
        }
        let refs = joint_reference::parse_record(&bytes, records[0]).map_err(|e| e.to_string())?;
        if refs.entries.len() != 128 {
            return Err("Unrecognised original reference table".into());
        }
        for (i, r) in refs.entries.iter().enumerate() {
            writeln!(
                evidence.references,
                "{}\t{i}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                race as u8,
                r.bone,
                r.unknown[0],
                r.unknown[1],
                r.unknown[2],
                r.offset[0],
                r.offset[1],
                r.offset[2]
            )
            .unwrap();
        }
        for tags in [
            [*b"idl0", *b"idl1"],
            [*b"wlk0", *b"wlk1"],
            [*b"run0", *b"run1"],
            [*b"si10", *b"si11"],
            [*b"ded0", *b"ded1"],
        ] {
            let clips = tags
                .iter()
                .map(|tag| {
                    character
                        .clips
                        .iter()
                        .find(|c| c.tag == *tag)
                        .ok_or("Missing original locomotion part")
                })
                .collect::<Result<Vec<_>, _>>()?;
            let end = clips.iter().map(|c| c.frame_count - 1).max().unwrap() as f32;
            for fraction in [0., 0.25, 0.5, 0.75, 1.] {
                let frame = fraction * end;
                let pose =
                    character::sample_original_pose_clamped(&character.skeleton, &clips, frame)
                        .map_err(|e| e.to_string())?;
                for index in [126, 127] {
                    let r = &refs.entries[index];
                    let matrix = reference_frame(r, &pose)?;
                    let p = matrix.transform_point3(Vec3::ZERO);
                    writeln!(
                        evidence.samples,
                        "{}\t{}+{}\t{frame}\t{index}\t{}\t{}\t{}\t{}\t{}",
                        race as u8,
                        std::str::from_utf8(&tags[0]).unwrap(),
                        std::str::from_utf8(&tags[1]).unwrap(),
                        r.bone,
                        p.x,
                        p.y,
                        p.z,
                        matrix.determinant()
                    )
                    .unwrap();
                }
            }
        }
    }
    Ok(evidence)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn source_attachment_keeps_rotation_and_rejects_unresolved_transforms() {
        let r = joint_reference::Reference {
            bone: 0,
            unknown: [0.; 3],
            offset: [1., 0., 0.],
        };
        let pose = [Mat4::from_rotation_z(std::f32::consts::FRAC_PI_2)];
        let frame = reference_frame(&r, &pose).unwrap();
        assert!(frame
            .transform_point3(Vec3::ZERO)
            .abs_diff_eq(Vec3::Y, 1e-6));
        assert!(frame.transform_vector3(Vec3::X).abs_diff_eq(Vec3::Y, 1e-6));
        assert!(reference_frame(&r, &[]).is_err());
        assert!(reference_frame(&r, &[Mat4::ZERO]).is_err());
        assert!(reference_frame(
            &joint_reference::Reference {
                unknown: [1., 0., 0.],
                ..r
            },
            &pose
        )
        .is_err());
    }
}
