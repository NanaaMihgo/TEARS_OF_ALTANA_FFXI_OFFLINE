//! The licence comments of the LandSandBoat-derived tables, as identities see
//! them.
//!
//! Some content tables' identities are fingerprints of their whole text, and
//! those identities are stored in saves and caches. After they were stored,
//! the tables' licence wording was unified to GPL-3.0-or-later (what
//! LandSandBoat's own source files state) and the derived tables outside
//! `content/lsb/` gained a LandSandBoat header at their top. Both changes are
//! comments only. [`as_identified`] undoes exactly them, so an identity keeps
//! the value it was stored with; a change to any row still moves it.
//!
//! Later still, the provenance comments stopped naming the private folder the
//! derivation scripts ran in: [`WORK_DIR`] stands where that folder's path
//! stood. [`with_work_dir_undone`] (part of [`as_identified`]) writes the old
//! path back, so the identities also agree between this repository and its
//! public export, which needs no rewrite of these tables.

/// The first line of the LandSandBoat header that a derived table outside
/// `content/lsb/` starts with; the header ends at the first `#` line.
pub const HEADER_START: &str = "# SOURCE: LandSandBoat server, ";

/// The unified wording, and the wording the stored identities were made from.
const UNIFIED: [(&str, &str); 2] = [
    (
        "# License: GPL-3.0-or-later (the LandSandBoat",
        "# License: GPL-3.0 (the LandSandBoat",
    ),
    ("GPL-3.0-or-later data", "GPL-3.0 data"),
];

/// What a provenance comment names instead of the private folder the
/// derivation scripts ran in (`<work-dir>/re799/py/gen_job_points.py`).
pub const WORK_DIR: &str = "<work-dir>/";

/// The private folder's path as the comments named it when the identities
/// were stored. Split so that no exported text names the folder.
const WORK_DIR_BEFORE: &str = concat!("claude", "-temp/re-continue/");

/// `source` with [`WORK_DIR`] written back as the folder path it replaced:
/// the text a table's identity was stored from. Every other byte is kept.
pub fn with_work_dir_undone(source: &str) -> String {
    source.replace(WORK_DIR, WORK_DIR_BEFORE)
}

/// `source` as its stored identity was made: without the added LandSandBoat
/// header, with the licence wording before the unification and with the
/// private folder's path in its provenance comments. Use it only for a table
/// whose identity predates those changes.
pub fn as_identified(source: &str) -> Vec<u8> {
    let mut text = source;
    if text.starts_with(HEADER_START) {
        if let Some(end) = text.find("\n#\n") {
            text = &text[end + 3..];
        }
    }
    let mut out = with_work_dir_undone(text);
    for (now, before) in UNIFIED {
        out = out.replace(now, before);
    }
    out.into_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_header_and_the_unified_wording_are_undone() {
        let s = "# SOURCE: LandSandBoat server, x\n# LICENSE: y\n#\n# table\n\
                 # License: GPL-3.0-or-later (the LandSandBoat project's\n\
                 # (GPL-3.0-or-later data, z)\nrow\n";
        assert_eq!(
            as_identified(s),
            b"# table\n# License: GPL-3.0 (the LandSandBoat project's\n\
              # (GPL-3.0 data, z)\nrow\n"
        );
        assert_eq!(as_identified("# other\n#\nrow\n"), b"# other\n#\nrow\n");
        assert_eq!(
            with_work_dir_undone("# by <work-dir>/re799/py/x.py\nrow <work\n"),
            format!("# by {WORK_DIR_BEFORE}re799/py/x.py\nrow <work\n")
        );
    }

    /// The identities stored before the licence and provenance comments
    /// changed (measured on the tables as they were): a comment change must
    /// never move them. The public export rewrites nothing in these tables,
    /// so the values hold there too.
    #[test]
    fn licence_comments_never_move_a_stored_identity() {
        let pinned: [(&str, u64, u64); 9] = [
            (
                crate::roster_jobs::SOURCE,
                crate::roster_jobs::identity(),
                0x6b31558d2c5901ff,
            ),
            (
                crate::roster_magic::SOURCE,
                crate::roster_magic::identity(),
                0x5a2a9e416f505b32,
            ),
            (
                crate::roster_ranks::SOURCE,
                crate::roster_ranks::identity(),
                0xa3aeb0effc7f8ab3,
            ),
            (
                crate::job_points::SOURCE,
                crate::job_points::identity(),
                0x5e7fc6a4aef21d49,
            ),
            (
                crate::retail_merits::SOURCE,
                crate::retail_merits::identity(),
                0x0cc29964c175ac3c,
            ),
            (
                crate::retail_weapon_skills::SOURCE,
                crate::retail_weapon_skills::identity(),
                0x10ae6d7dc62b46a4,
            ),
            (
                crate::npc_look::SOURCE,
                crate::npc_look::identity(),
                // Moved once on purpose: the evidence column no longer
                // quotes the install's lines (no cache or save stores this
                // identity; the npc_looks report prints it).
                0x3a70997e8b6a168f,
            ),
            (
                crate::trust::SOURCE,
                crate::trust::identity(),
                0x701d4dc7e38e893e,
            ),
            (
                crate::expansion_magic::SOURCE,
                crate::expansion_magic::identity(),
                // Moved once on purpose: the storms and their company joined;
                // the old table is in `predecessors`. And once more: Temper's
                // levels.
                0xa49cbb8627501ad0,
            ),
        ];
        for (source, identity, stored) in pinned {
            assert_eq!(identity, stored, "{}", source.lines().next().unwrap_or(""));
            assert!(!source.contains(WORK_DIR_BEFORE));
        }
    }
}
