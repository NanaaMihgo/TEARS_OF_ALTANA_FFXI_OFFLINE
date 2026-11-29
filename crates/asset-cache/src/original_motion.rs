//! Owned body/waist animation-bank evidence. Ordinals are not gameplay action
//! IDs. This research path cannot issue avatar capabilities or save profiles.
use crate::{original_body, rig_probe};
use formats::{
    ftable::FileTables,
    pc_tables::{self, MotionCategory},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write,
    path::Path,
};

#[derive(Clone)]
struct Clip {
    tag: [u8; 4],
    frames: u16,
    timing: u32,
    bones: Vec<u32>,
}
struct Resource {
    clips: Vec<Clip>,
    error: Option<String>,
}

pub struct Evidence {
    pub resources: String,
    pub clips: String,
    pub commands: String,
    pub compositions: String,
    pub sources: String,
}
fn tag(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
fn safe(value: impl std::fmt::Display) -> String {
    value.to_string().replace(['\n', '\r', '\t'], " ")
}

/// Audits every slot in all four observed body/waist banks. Empty, malformed,
/// incompatible and unresolved resources remain explicit; none are replaced.
pub fn audit(root: &Path) -> Result<Evidence, String> {
    let dll = rig_probe::read_source(root, original_body::CLIENT)?;
    let files = FileTables::open(root).map_err(|e| e.to_string())?;
    let mut out = Evidence {
        resources: "body\tcategory\tordinal\tpart\tfile_id\tpath\tstate\n".into(),
        clips: "path\toffset\ttag_hex\tframes\ttiming_bits\tbones\n".into(),
        commands:
            "path\troutine_offset\troutine_tag_hex\tsection\tcommand_offset\theader\tdata_hex\n"
                .into(),
        compositions: "body\tcategory\tordinal\twaist_variant\tfamily_hex\tstate\n".into(),
        sources: format!(
            "path\tbytes\tsha256\n{}\t{}\t{}\n",
            original_body::CLIENT.path,
            original_body::CLIENT.bytes,
            original_body::CLIENT.sha256
        ),
    };
    let mut decoded: BTreeMap<String, Resource> = BTreeMap::new();
    for category in [
        MotionCategory::Battle,
        MotionCategory::Action,
        MotionCategory::WeaponSkill,
        MotionCategory::WeaponSkillExtended,
    ] {
        let bank = pc_tables::motion_bank(&dll, category).map_err(|e| e.to_string())?;
        for (race, candidate) in original_body::CANDIDATES {
            let bones = rig_probe::load_owned(root, candidate)?.skeleton.bones.len();
            for ordinal in 0..bank.slots {
                let ids = bank.resources(race, ordinal).map_err(|e| e.to_string())?;
                let mut paths = Vec::new();
                for (part, id) in ids.into_iter().enumerate() {
                    let Some(file) = files.resolve(id as usize) else {
                        writeln!(
                            out.resources,
                            "{}\t{category:?}\t{ordinal}\t{part}\t{id}\t-\tunowned",
                            race as u8
                        )
                        .unwrap();
                        paths.push(None);
                        continue;
                    };
                    let path = file.relative_path();
                    if !decoded.contains_key(&path) {
                        let resource = inspect(root, &path, &mut out)?;
                        decoded.insert(path.clone(), resource);
                    }
                    let resource = &decoded[&path];
                    let state = resource
                        .error
                        .as_deref()
                        .unwrap_or(if resource.clips.is_empty() {
                            "no-clips"
                        } else {
                            "decoded"
                        });
                    writeln!(
                        out.resources,
                        "{}\t{category:?}\t{ordinal}\t{part}\t{id}\t{path}\t{state}",
                        race as u8
                    )
                    .unwrap();
                    paths.push(Some(path));
                }
                for variant in 0..3 {
                    let body = paths[0].as_ref().map(|p| &decoded[p]);
                    let waist = (variant != 0)
                        .then(|| paths[variant].as_ref().map(|p| &decoded[p]))
                        .flatten();
                    let prefix = format!("{}\t{category:?}\t{ordinal}\t{variant}", race as u8);
                    match body {
                        None => writeln!(out.compositions, "{prefix}\t-\tunowned-body").unwrap(),
                        Some(r) if r.error.is_some() || r.clips.is_empty() => {
                            writeln!(out.compositions, "{prefix}\t-\tinvalid-or-empty-body")
                                .unwrap()
                        }
                        Some(body) => {
                            let families: BTreeSet<_> = body
                                .clips
                                .iter()
                                .map(|c| [c.tag[0], c.tag[1], c.tag[2]])
                                .collect();
                            for family in families {
                                let state = composition(body, waist, family, variant as u8, bones);
                                writeln!(out.compositions, "{prefix}\t{}\t{state}", tag(&family))
                                    .unwrap();
                            }
                        }
                    }
                }
            }
        }
    }
    Ok(out)
}
fn composition(
    body: &Resource,
    waist: Option<&Resource>,
    family: [u8; 3],
    variant: u8,
    bones: usize,
) -> &'static str {
    let mut selected = Vec::new();
    for part in 0..if variant == 0 { 2 } else { 3 } {
        let resource = if part == 2 {
            match waist.filter(|w| w.error.is_none()) {
                Some(w) => w,
                None => return "invalid-or-unowned-waist",
            }
        } else {
            body
        };
        let tag = [family[0], family[1], family[2], b'0' + part];
        let matches: Vec<_> = resource.clips.iter().filter(|c| c.tag == tag).collect();
        if matches.len() != 1 {
            return "missing-or-duplicate-part";
        }
        selected.push(matches[0]);
    }
    compatible(&selected, bones)
}
fn compatible(clips: &[&Clip], bones: usize) -> &'static str {
    let Some(first) = clips.first() else {
        return "missing-parts";
    };
    let mut used = BTreeSet::new();
    for clip in clips {
        if clip.bones.iter().any(|&b| b as usize >= bones) {
            return "joint-outside-rig";
        }
        if first.frames != clip.frames || first.timing != clip.timing {
            return "timing-mismatch";
        }
        if clip.bones.iter().any(|b| !used.insert(*b)) {
            return "overlapping-joints";
        }
    }
    "structurally-compatible-semantics-unverified"
}
fn inspect(root: &Path, path: &str, out: &mut Evidence) -> Result<Resource, String> {
    let (bytes, hash) = rig_probe::observe_source(root, path)?;
    writeln!(out.sources, "{path}\t{}\t{hash}", bytes.len()).unwrap();
    let result = (|| -> Result<Vec<Clip>, String> {
        let records = formats::rom::walk_chunks(&bytes).map_err(|e| e.to_string())?;
        let programs =
            formats::effect::collect_type7_programs(&bytes, &records).map_err(|e| e.to_string())?;
        for (offset, routine, program) in programs {
            for (section, commands) in program.sections.iter().enumerate() {
                for command in &commands.commands {
                    // Preserve every command rather than silently assigning semantics
                    // to opcode 5, opaque flags, event frames, or named references.
                    writeln!(
                        out.commands,
                        "{path}\t{offset}\t{}\t{section}\t{}\t{:08x}\t{}",
                        tag(&routine),
                        command.offset,
                        command.header,
                        tag(command.data)
                    )
                    .unwrap();
                }
            }
        }
        let motions = formats::motion::collect(&bytes).map_err(|e| e.to_string())?;
        let mut result = Vec::new();
        for motion in motions {
            let bones: Vec<_> = motion.bones.iter().map(|b| b.bone_index).collect();
            writeln!(
                out.clips,
                "{path}\t{}\t{}\t{}\t{:08x}\t{}",
                motion.record_offset,
                tag(&motion.tag),
                motion.frame_count,
                motion.timing.to_bits(),
                bones
                    .iter()
                    .map(u32::to_string)
                    .collect::<Vec<_>>()
                    .join(",")
            )
            .unwrap();
            result.push(Clip {
                tag: motion.tag,
                frames: motion.frame_count,
                timing: motion.timing.to_bits(),
                bones,
            });
        }
        Ok(result)
    })();
    Ok(match result {
        Ok(clips) => Resource { clips, error: None },
        Err(e) => Resource {
            clips: Vec::new(),
            error: Some(format!("decode-error:{}", safe(e))),
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn original_motion_composition_rejects_missing_overlap_timing_and_joint_mismatch() {
        let first = Clip {
            tag: *b"at00",
            frames: 30,
            timing: 0.5f32.to_bits(),
            bones: vec![0],
        };
        let second = Clip {
            tag: *b"at01",
            bones: vec![2],
            ..first.clone()
        };
        let mut waist = Clip {
            tag: *b"at02",
            bones: vec![1],
            ..first.clone()
        };
        assert_eq!(
            compatible(&[&first, &second, &waist], 3),
            "structurally-compatible-semantics-unverified"
        );
        waist.bones = vec![2];
        assert_eq!(
            compatible(&[&first, &second, &waist], 3),
            "overlapping-joints"
        );
        waist.bones = vec![3];
        assert_eq!(
            compatible(&[&first, &second, &waist], 3),
            "joint-outside-rig"
        );
        waist.bones = vec![1];
        waist.frames += 1;
        assert_eq!(compatible(&[&first, &second, &waist], 3), "timing-mismatch");
        let body = Resource {
            clips: vec![first, second],
            error: None,
        };
        assert_eq!(
            composition(&body, None, *b"at0", 0, 3),
            "structurally-compatible-semantics-unverified"
        );
        assert_eq!(
            composition(&body, None, *b"at0", 1, 3),
            "invalid-or-unowned-waist"
        );
        assert_eq!(
            composition(&body, None, *b"at1", 0, 3),
            "missing-or-duplicate-part"
        );
    }
}
