//! Closed phase-A observations of the 28 explicitly named automaton candidates.
//! Public names/slot fields are leads, not native role or motion admission.
//! This module never follows a table mismatch or a decoded dependency to a file.
use crate::rig_probe;
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write,
    path::{Component, Path, PathBuf},
};

pub const METADATA_COMMIT: &str = "1c47596c8bbf1650131299b0c33e9a17516c0bac";
pub const METADATA_SHA256: &str =
    "115cef2c565d3e73bcde5ffc5d177aeefae65a7a5becec99bd3fc3a86fec0034";
const MAX_REPORT: usize = 64 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cohort {
    Initial,
    Remaining,
}
impl Cohort {
    pub fn parse(value: &str) -> Result<Self, String> {
        match value {
            "initial" => Ok(Self::Initial),
            "remaining" => Ok(Self::Remaining),
            _ => Err("Cohort must be exactly initial or remaining".into()),
        }
    }
    pub fn key(self) -> &'static str {
        match self {
            Self::Initial => "initial",
            Self::Remaining => "remaining",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Candidate {
    pub path: &'static str,
    pub public_slot: usize,
    pub reference_frame: &'static str,
    /// None is the public shared base; Some is a named variant, not a proved part.
    pub reference_head: Option<&'static str>,
}
const fn base(path: &'static str, slot: usize, frame: &'static str) -> Candidate {
    Candidate {
        path,
        public_slot: slot,
        reference_frame: frame,
        reference_head: None,
    }
}
const fn variant(
    path: &'static str,
    slot: usize,
    frame: &'static str,
    head: &'static str,
) -> Candidate {
    Candidate {
        path,
        public_slot: slot,
        reference_frame: frame,
        reference_head: Some(head),
    }
}
const INITIAL: [Candidate; 8] = [
    base("ROM/162/110.DAT", 52271, "Harlequin"),
    base("ROM/162/115.DAT", 52276, "Valoredge"),
    base("ROM/162/120.DAT", 52281, "Sharpshot"),
    base("ROM/162/125.DAT", 52286, "Stormwaker"),
    variant("ROM/162/111.DAT", 52272, "Harlequin", "Harlequin"),
    variant("ROM/162/117.DAT", 52278, "Valoredge", "Valoredge"),
    variant("ROM/162/124.DAT", 52285, "Sharpshot", "Sharpshot"),
    variant("ROM/166/113.DAT", 52289, "Stormwaker", "Stormwaker"),
];
const REMAINING: [Candidate; 20] = [
    variant("ROM/162/112.DAT", 52273, "Harlequin", "Valoredge"),
    variant("ROM/162/114.DAT", 52275, "Harlequin", "Sharpshot"),
    variant("ROM/162/113.DAT", 52274, "Harlequin", "Stormwaker"),
    variant("ROM/174/7.DAT", 52298, "Harlequin", "Soulsoother"),
    variant("ROM/174/11.DAT", 52302, "Harlequin", "Spiritreaver"),
    variant("ROM/162/116.DAT", 52277, "Valoredge", "Harlequin"),
    variant("ROM/162/119.DAT", 52280, "Valoredge", "Sharpshot"),
    variant("ROM/162/118.DAT", 52279, "Valoredge", "Stormwaker"),
    variant("ROM/174/8.DAT", 52299, "Valoredge", "Soulsoother"),
    variant("ROM/174/12.DAT", 52303, "Valoredge", "Spiritreaver"),
    variant("ROM/162/121.DAT", 52282, "Sharpshot", "Harlequin"),
    variant("ROM/162/122.DAT", 52283, "Sharpshot", "Valoredge"),
    variant("ROM/162/123.DAT", 52284, "Sharpshot", "Stormwaker"),
    variant("ROM/174/9.DAT", 52300, "Sharpshot", "Soulsoother"),
    variant("ROM/174/13.DAT", 52304, "Sharpshot", "Spiritreaver"),
    variant("ROM/162/126.DAT", 52287, "Stormwaker", "Harlequin"),
    variant("ROM/166/112.DAT", 52288, "Stormwaker", "Valoredge"),
    variant("ROM/166/114.DAT", 52290, "Stormwaker", "Sharpshot"),
    variant("ROM/174/10.DAT", 52301, "Stormwaker", "Soulsoother"),
    variant("ROM/174/14.DAT", 52305, "Stormwaker", "Spiritreaver"),
];
pub fn candidates(cohort: Cohort) -> &'static [Candidate] {
    match cohort {
        Cohort::Initial => &INITIAL,
        Cohort::Remaining => &REMAINING,
    }
}
pub fn validate_whitelist() -> Result<(), String> {
    let rows = INITIAL.iter().chain(&REMAINING);
    let mut paths = BTreeSet::new();
    let mut slots = BTreeSet::new();
    let mut pairs = BTreeSet::new();
    let mut bases = BTreeSet::new();
    for row in rows {
        if !row.path.starts_with("ROM/")
            || !row.path.ends_with(".DAT")
            || Path::new(row.path).components().count() != 3
            || Path::new(row.path)
                .components()
                .any(|p| !matches!(p, Component::Normal(_)))
            || !paths.insert(row.path)
            || !slots.insert(row.public_slot)
        {
            return Err("Invalid or duplicate closed candidate path/slot".into());
        }
        if let Some(head) = row.reference_head {
            if !pairs.insert((row.reference_frame, head)) {
                return Err("Duplicate public frame/head pair".into());
            }
        } else if !bases.insert(row.reference_frame) {
            return Err("Duplicate public frame base".into());
        }
    }
    let frames = ["Harlequin", "Valoredge", "Sharpshot", "Stormwaker"];
    let heads = [
        "Harlequin",
        "Valoredge",
        "Sharpshot",
        "Stormwaker",
        "Soulsoother",
        "Spiritreaver",
    ];
    if paths.len() != 28
        || bases.len() != 4
        || pairs.len() != 24
        || frames.iter().any(|frame| {
            !bases.contains(frame) || heads.iter().any(|head| !pairs.contains(&(*frame, *head)))
        })
        || INITIAL
            .iter()
            .filter(|r| r.reference_head.is_none())
            .count()
            != 4
        || INITIAL
            .iter()
            .any(|r| r.reference_head.is_some_and(|h| h != r.reference_frame))
        || REMAINING.iter().any(|r| r.reference_head.is_none())
    {
        return Err("Closed automaton whitelist/cohort coverage differs".into());
    }
    Ok(())
}

pub fn parse_arguments(args: &[String]) -> Result<(Cohort, PathBuf), String> {
    let [cohort, root] = args else {
        return Err(
            "Usage: audit_puppetmaster_assemblies initial|remaining ABSOLUTE_OWNED_ROOT".into(),
        );
    };
    let cohort = Cohort::parse(cohort)?;
    if root.split('/').any(|part| matches!(part, "." | "..")) {
        return Err("Owned root must not contain dot components".into());
    }
    let root = PathBuf::from(root);
    if !root.is_absolute()
        || root
            .components()
            .any(|p| matches!(p, Component::ParentDir | Component::CurDir))
    {
        return Err("Owned root must be an explicit absolute path without dot components".into());
    }
    Ok((cohort, root))
}

#[derive(Debug)]
pub struct Report {
    text: String,
    files: usize,
    failures: usize,
}
impl Report {
    pub fn text(&self) -> &str {
        &self.text
    }
    pub fn files(&self) -> usize {
        self.files
    }
    pub fn failures(&self) -> usize {
        self.failures
    }
}
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
fn tag(bytes: &[u8]) -> String {
    format!(
        "{}({})",
        hex(bytes),
        String::from_utf8_lossy(bytes).escape_debug()
    )
}
fn numbers(values: impl IntoIterator<Item = u32>) -> String {
    values
        .into_iter()
        .map(|v| v.to_string())
        .collect::<Vec<_>>()
        .join(",")
}
fn error(out: &mut String, stage: &str, reason: impl std::fmt::Display) {
    writeln!(
        out,
        "ERROR\tstage={stage}\treason={}",
        reason.to_string().escape_debug()
    )
    .unwrap();
}

/// Pure comparison of the one authorized table pair. Non-base ownership and
/// mismatches are diagnostic only; no resolved path becomes an input to reads.
fn table_comparison(ft: &[u8], vt: &[u8], row: Candidate) -> Result<String, String> {
    if ft.len() != vt.len().checked_mul(2).ok_or("Table extent overflow")? || vt.is_empty() {
        return Err("Base FTABLE/VTABLE extents disagree".into());
    }
    let Some(&marker) = vt.get(row.public_slot) else {
        return Ok("out-of-range".into());
    };
    if marker != 1 {
        return Ok(format!("not-base-owned(marker={marker})"));
    }
    let offset = row.public_slot * 2;
    let id = u16::from_le_bytes(ft[offset..offset + 2].try_into().unwrap());
    let resolved = format!("ROM/{}/{}.DAT", id / 128, id % 128);
    Ok(format!(
        "{} resolved={resolved} physical_file_id={id}",
        if resolved == row.path {
            "match"
        } else {
            "MISMATCH(no-redirect)"
        }
    ))
}

fn inventory(bytes: &[u8], out: &mut String) -> bool {
    let mut failed = false;
    match formats::rom::walk_chunks(bytes) {
        Ok(records) => {
            let mut kinds = BTreeMap::<u8, usize>::new();
            for record in &records {
                *kinds.entry((record.declared & 127) as u8).or_default() += 1;
            }
            writeln!(
                out,
                "RECORDS\tcount={}\ttype_counts={kinds:?}\texternal-file-dependencies=not-inferred",
                records.len()
            )
            .unwrap();
        }
        Err(e) => {
            error(out, "records", e);
            failed = true;
        }
    }
    match formats::skeleton::collect(bytes) {
        Ok(skeletons) => {
            writeln!(out, "SKELETONS\tcount={}", skeletons.len()).unwrap();
            for skeleton in skeletons {
                writeln!(
                    out,
                    "SKELETON\toffset={}\ttag={}\tbones={}\tparents={}\tflags={}\topaque_tail={}",
                    skeleton.record_offset,
                    tag(&skeleton.tag),
                    skeleton.bones.len(),
                    numbers(skeleton.bones.iter().map(|b| u32::from(b.parent))),
                    hex(&skeleton.bones.iter().map(|b| b.flags).collect::<Vec<_>>()),
                    skeleton.opaque_tail_len
                )
                .unwrap();
            }
        }
        Err(e) => {
            error(out, "skeletons", e);
            failed = true;
        }
    }
    let mut texture_refs = BTreeSet::new();
    match formats::skinned::collect(bytes) {
        Ok(parts) => {
            writeln!(
                out,
                "MESHES\tparts={}\tvertices={}\tfaces={}",
                parts.len(),
                parts.iter().map(|p| p.vertices.len()).sum::<usize>(),
                parts.iter().map(|p| p.faces.len()).sum::<usize>()
            )
            .unwrap();
            for part in parts {
                let mut classes = [0usize; 4];
                for vertex in &part.vertices {
                    for raw in vertex
                        .bindings
                        .iter()
                        .take(usize::from(vertex.influence_count))
                    {
                        classes[usize::from(raw >> 14)] += 1;
                    }
                }
                for id in part.faces.iter().filter_map(|f| f.texture) {
                    texture_refs.insert(id);
                }
                writeln!(out, "PART\toffset={}\ttag={}\tvertices={}\tfaces={}\tbinding_classes={classes:?}\tbone_palette={}\theader={:?}\ttrailing={}", part.record_offset, tag(&part.tag), part.vertices.len(), part.faces.len(), numbers(part.bone_palette.into_iter().map(u32::from)), part.header_words, part.trailing_bytes).unwrap();
            }
        }
        Err(e) => {
            error(out, "meshes", e);
            failed = true;
        }
    }
    let texture_ids = match formats::texture::textures(bytes) {
        Ok(textures) => {
            writeln!(out, "TEXTURES\tcount={}", textures.len()).unwrap();
            for texture in &textures {
                writeln!(
                    out,
                    "TEXTURE\tid={}\twidth={}\theight={}\tcompression={:?}\tcompressed_bytes={}",
                    tag(&texture.name),
                    texture.width,
                    texture.height,
                    texture.compression,
                    texture.compressed_data().len()
                )
                .unwrap();
            }
            Some(
                textures
                    .iter()
                    .map(|texture| texture.name)
                    .collect::<BTreeSet<_>>(),
            )
        }
        Err(e) => {
            error(out, "textures", e);
            failed = true;
            None
        }
    };
    for reference in texture_refs {
        let presence = texture_ids.as_ref().map_or("unknown(parse-error)", |ids| {
            if ids.contains(&reference) {
                "true"
            } else {
                "false"
            }
        });
        writeln!(
            out,
            "DEPENDENCY\ttexture_id={}\tpresent_in_same_file={presence}\tno-file-follow",
            tag(&reference)
        )
        .unwrap();
    }
    match formats::motion::collect(bytes) {
        Ok(motions) => {
            writeln!(
                out,
                "MOTIONS\tcount={}\tsemantics=unassigned",
                motions.len()
            )
            .unwrap();
            for motion in motions {
                writeln!(out, "MOTION\toffset={}\ttag={}\tframes={}\ttiming_bits={:08x}\ttiming={}\tbones={}\tcoverage={}", motion.record_offset, tag(&motion.tag), motion.frame_count, motion.timing.to_bits(), motion.timing, motion.bones.len(), numbers(motion.bones.iter().map(|b| b.bone_index))).unwrap();
            }
        }
        Err(e) => {
            error(out, "motions", e);
            failed = true;
        }
    }
    failed
}

/// Observe only the selected literal cohort plus base FTABLE/VTABLE. Each file
/// is read/hash-checked once; all parsers use that same immutable byte buffer.
pub fn audit(root: &Path, cohort: Cohort) -> Result<Report, String> {
    validate_whitelist()?;
    let (ft, ft_sha) = rig_probe::observe_source(root, "FTABLE.DAT")?;
    let (vt, vt_sha) = rig_probe::observe_source(root, "VTABLE.DAT")?;
    // Validate pair structure before any candidate access, without loading the
    // expansion pairs that FileTables::open would otherwise enumerate.
    table_comparison(&ft, &vt, INITIAL[0])?;
    let mut out = format!("PUP_ASSET_OBSERVATIONS_V1\tcohort={}\tfiles={}\nREF_ONLY\tcommit={METADATA_COMMIT}\tnpcs_sha256={METADATA_SHA256}\nQUALIFICATION\tseparate physical files; no composition, role, motion semantics, model admission or Valkeng claim\nTABLE\tpath=FTABLE.DAT\tbytes={}\tsha256={ft_sha}\nTABLE\tpath=VTABLE.DAT\tbytes={}\tsha256={vt_sha}\n", cohort.key(), candidates(cohort).len(), ft.len(), vt.len());
    let mut failures = 0;
    for &row in candidates(cohort) {
        writeln!(
            out,
            "FILE\tpath={}\tpublic_slot={}\treference_frame={}\treference_head={}\ttable={}",
            row.path,
            row.public_slot,
            row.reference_frame,
            row.reference_head.unwrap_or("BASE"),
            table_comparison(&ft, &vt, row)?
        )
        .unwrap();
        match rig_probe::observe_source(root, row.path) {
            Ok((bytes, hash)) => {
                writeln!(out, "SOURCE\tbytes={}\tsha256={hash}", bytes.len()).unwrap();
                if inventory(&bytes, &mut out) {
                    failures += 1;
                }
            }
            Err(e) => {
                error(&mut out, "read", e);
                failures += 1;
            }
        }
        if out.len() > MAX_REPORT {
            return Err("Structural evidence exceeds bounded64MiB report".into());
        }
    }
    writeln!(
        out,
        "SUMMARY\tfiles={}\tfailed_files={failures}\tstatus=diagnostic-only",
        candidates(cohort).len()
    )
    .unwrap();
    Ok(Report {
        text: out,
        files: candidates(cohort).len(),
        failures,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn puppetmaster_asset_probe_exact_closed_cohorts_and_all_pairs() {
        validate_whitelist().unwrap();
        assert_eq!(
            (
                candidates(Cohort::Initial).len(),
                candidates(Cohort::Remaining).len()
            ),
            (8, 20)
        );
        assert!(INITIAL
            .iter()
            .chain(&REMAINING)
            .all(|r| r.path != "ROM/165/88.DAT"));
        assert_eq!(INITIAL[7].path, "ROM/166/113.DAT");
        assert_eq!(REMAINING[19].public_slot, 52305);
    }
    #[test]
    fn puppetmaster_asset_probe_arguments_cannot_supply_files_or_expand_cohort() {
        for args in [
            vec![],
            vec!["all"],
            vec!["all", "/owned"],
            vec!["initial", "relative"],
            vec!["initial", "/owned/./same"],
            vec!["initial", "/owned/../other"],
            vec!["initial", "/owned", "ROM/165/88.DAT"],
        ] {
            assert!(
                parse_arguments(&args.into_iter().map(String::from).collect::<Vec<_>>()).is_err()
            );
        }
        let root = if cfg!(windows) {
            "C:/owned/root"
        } else {
            "/owned/root"
        };
        assert_eq!(
            parse_arguments(&["remaining".into(), root.into()]).unwrap(),
            (Cohort::Remaining, PathBuf::from(root))
        );
    }
    #[test]
    fn puppetmaster_asset_probe_base_table_mismatch_never_replaces_literal() {
        let row = INITIAL[0];
        let mut vt = vec![0; row.public_slot + 1];
        let mut ft = vec![0; vt.len() * 2];
        vt[row.public_slot] = 1;
        ft[row.public_slot * 2..row.public_slot * 2 + 2]
            .copy_from_slice(&(162u16 * 128 + 110).to_le_bytes());
        assert!(table_comparison(&ft, &vt, row)
            .unwrap()
            .starts_with("match "));
        ft[row.public_slot * 2..row.public_slot * 2 + 2].copy_from_slice(&0u16.to_le_bytes());
        assert!(table_comparison(&ft, &vt, row)
            .unwrap()
            .contains("MISMATCH(no-redirect) resolved=ROM/0/0.DAT"));
        assert_eq!(row.path, "ROM/162/110.DAT");
        vt[row.public_slot] = 4;
        assert_eq!(
            table_comparison(&ft, &vt, row).unwrap(),
            "not-base-owned(marker=4)"
        );
        assert!(table_comparison(&ft[..1], &vt, row).is_err());
    }
    #[test]
    fn puppetmaster_asset_probe_malformed_buffer_reports_every_parser_without_payload() {
        let mut text = String::new();
        assert!(inventory(b"invalid", &mut text));
        for stage in ["records", "skeletons", "meshes", "textures", "motions"] {
            assert!(text.contains(&format!("stage={stage}")));
        }
        assert!(!text.contains("[105, 110, 118"));
        assert_eq!(tag(b"at\t\n"), "6174090a(at\\t\\n)");
    }
}
