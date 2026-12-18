//! Research: how each generator op the bake admits compares with the
//! client's handler for it. The `audit_particle_ops` example joins this
//! with a census of the install to rank the gaps. Nothing here changes
//! what a bake or a simulation does.
//!
//! "Checked" ops were compared with the client's handler (the group
//! modules `ops_a`..`ops_k` say what was found); "unchecked" ones are run
//! from the format's reading and have not been compared yet.
use super::Section;

/// How the engine runs one op.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Parity {
    /// Run as the client's handler does (compared with it).
    Checked,
    /// Run, but not yet compared with the client's handler.
    Unchecked,
    /// Run on some paths or for some particle classes only, or in part.
    Partial,
    /// Admitted by the bake and not run: what it changes is not drawn, or
    /// not modelled.
    Ignored,
    /// The client's interpreter skips it as well (outside its table or a
    /// table hole); other code may read its words.
    ClientSkips,
}

impl Parity {
    pub fn name(self) -> &'static str {
        match self {
            Self::Checked => "checked",
            Self::Unchecked => "unchecked",
            Self::Partial => "partial",
            Self::Ignored => "ignored",
            Self::ClientSkips => "client-skips",
        }
    }
}

/// The engine's parity for op `code` of `section` and a short reason
/// (empty for plain checked ops); `None` when the bake refuses the op.
pub fn parity(section: Section, code: u8) -> Option<(Parity, &'static str)> {
    use Parity::*;
    if !super::known(section, code) {
        return None;
    }
    Some(match section {
        Section::Emitter => match code {
            0x04..=0x09 | 0x12..=0x14 => (Checked, "ops_a"),
            0x0a => (Checked, "camera gate on any path with a view (ops_j)"),
            0x17 => (Checked, "day rate (ops_h)"),
            0x15 => (
                Partial,
                "box cull: only 'wholly behind the camera', no occlusion query",
            ),
            0x0b..=0x11 => (Unchecked, ""),
            0x16 | 0x5d => (ClientSkips, ""),
            _ => (Unchecked, ""),
        },
        Section::Init => match code {
            0x02
            | 0x03
            | 0x06
            | 0x08..=0x0c
            | 0x0f..=0x13
            | 0x16..=0x19
            | 0x1d
            | 0x27
            | 0x2d
            | 0x30
            | 0x3b
            | 0x3d..=0x41
            | 0x46..=0x48
            | 0x72 => (Checked, "ops_k"),
            0x1a
            | 0x39
            | 0x49
            | 0x4a
            | 0x4e
            | 0x4f
            | 0x50
            | 0x51
            | 0x57
            | 0x79
            | 0x7a
            | 0x87
            | 0x88
            | 0x95
            | 0x97
            | 0x98
            | 0x9b..=0x9d
            | 0x3c => (Checked, "ops_c"),
            0x7b => (ClientSkips, "read by the anchor as offsets (ops_c)"),
            0x54 | 0x59..=0x5f | 0x74 | 0x77 | 0x80 | 0x83 | 0x85 | 0x8c => (Checked, "ops_d"),
            0x58 | 0x6c..=0x70 | 0x7c | 0x7d => (Checked, "ops_b"),
            0x7e | 0x7f => (Checked, "ops_f"),
            0x4c | 0x6b | 0x8a | 0x92 | 0x9e => (Checked, "sound (ops_g)"),
            0x86 | 0x89 | 0x93 | 0x94 => (Checked, "ops_h"),
            0x55 => (Checked, "environment layer (ops_i)"),
            0x1e => (
                Partial,
                "the client stores 16 bits at the blend byte; the engine keeps the low byte",
            ),
            0x56 => (
                Partial,
                "cluster drawn for single-file sprites; null, line and point-list clusters are not",
            ),
            0x32 => (
                Ignored,
                "distortion strength; the renderer draws no distortion",
            ),
            0x43 => (
                Ignored,
                "a 16-bit field of the create-flag-bit-21 mesh and sprite classes, not modelled",
            ),
            0x4b => (
                Ignored,
                "flare parameters; the weather's flare draws without them",
            ),
            0x0d | 0x0e | 0x14 | 0x15 | 0x1b | 0x1c | 0x20 | 0x4d | 0x71 | 0x73 => {
                (ClientSkips, "")
            }
            _ => (Unchecked, ""),
        },
        Section::Update => match code {
            0x01 | 0x2a | 0x2f | 0x30 | 0x31 | 0x33 | 0x46 | 0x51 | 0x55 | 0x58 | 0x61 | 0x66
            | 0x6b | 0x6d | 0x6e => (Checked, "ops_e"),
            0x02
            | 0x03
            | 0x05
            | 0x06
            | 0x08
            | 0x09
            | 0x0d
            | 0x0e
            | 0x0f..=0x11
            | 0x15..=0x17
            | 0x18..=0x1b
            | 0x27
            | 0x28
            | 0x2c => (Checked, "ops_k"),
            0x0b | 0x0c => (Checked, "colour rates"),
            0x1e..=0x21 | 0x26 | 0x40..=0x42 | 0x56 | 0x67 | 0x68 | 0x6a | 0x6c => {
                (Checked, "ops_h")
            }
            0x34..=0x3b | 0x54 | 0x57 | 0x5d => (Checked, "ops_d"),
            0x3c..=0x3f | 0x45 | 0x48 | 0x4e | 0x4f | 0x60 => (
                Checked,
                "day, calendar and camera ops on any path with a view (ops_j)",
            ),
            0x43 => (Checked, "sound (ops_g)"),
            0x49..=0x4d | 0x59..=0x5c => (Checked, "ops_b, ops_i"),
            0x64 => (Checked, "ops_c"),
            0x22 | 0x24 => (Ignored, "act on particle classes the engine does not draw"),
            0x2e => (
                Partial,
                "distance fade with a view; refused on an unmodelled frame branch",
            ),
            0x44 => (
                Partial,
                "cross-generator command sharing keeps the authored value",
            ),
            0x50 => (
                Partial,
                "the weather owner's opacity: applied by the weather, refused on area effects",
            ),
            0x53 => (
                Partial,
                "occlusion query on the weather only; visible elsewhere",
            ),
            0x5f => (Partial, "haptic feedback request; zero depth bias only"),
            0x23 | 0x2d | 0x47 | 0x52 | 0x65 => (ClientSkips, ""),
            _ => (Unchecked, ""),
        },
        Section::Death => match code {
            0x01 | 0x05 | 0x06 => (Checked, ""),
            0x04 => (
                Ignored,
                "releases the path init 0x54 referenced; nothing visible",
            ),
            0x03 | 0x07 => (ClientSkips, ""),
            _ => (Unchecked, ""),
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECTIONS: [Section; 4] = [
        Section::Emitter,
        Section::Init,
        Section::Update,
        Section::Death,
    ];

    #[test]
    fn every_known_op_has_a_parity_and_unknown_ones_none() {
        for section in SECTIONS {
            for code in 0..=255u8 {
                assert_eq!(
                    parity(section, code).is_some(),
                    super::super::known(section, code),
                    "{section:?} {code:02x}"
                );
            }
        }
    }

    #[test]
    fn ops_fixed_in_group_k_are_checked() {
        for (section, code) in [
            (Section::Init, 0x06),
            (Section::Init, 0x08),
            (Section::Init, 0x3b),
            (Section::Init, 0x3d),
            (Section::Init, 0x41),
            (Section::Init, 0x46),
            (Section::Init, 0x47),
            (Section::Init, 0x48),
            (Section::Init, 0x17),
            (Section::Init, 0x18),
            (Section::Update, 0x0d),
            (Section::Update, 0x1b),
        ] {
            assert_eq!(parity(section, code).unwrap().0, Parity::Checked);
        }
        assert_eq!(parity(Section::Init, 0x56).unwrap().0, Parity::Partial);
    }

    /// Owned contract: every op the install's generators hold is either
    /// classified here or refused by the bake (init 0x8E, the one op the
    /// bake refuses, holds in a handful of generators), and every op this
    /// change claims to have fixed occurs in the data.
    #[test]
    fn owned_census_ops_are_classified_and_the_fixed_ops_occur() {
        let Some(root) = owned_tests::install() else {
            return;
        };
        let root = std::path::PathBuf::from(root);
        let tables = formats::ftable::FileTables::open(&root).expect("file tables");
        let mut seen = std::collections::BTreeMap::<(u8, u8), u64>::new();
        let mut paths = std::collections::HashSet::new();
        for (_, file) in tables.inventory() {
            let rel = file.relative_path();
            if !paths.insert(rel.clone()) {
                continue;
            }
            let Ok(bytes) = std::fs::read(root.join(&rel)) else {
                continue;
            };
            let Ok(records) = formats::rom::walk_chunks(&bytes)
                .or_else(|_| formats::rom::walk_chunks_raw_tags(&bytes))
            else {
                continue;
            };
            for r in records.iter().filter(|r| r.declared & 0x7f == 5) {
                let Some(payload) = bytes.get(r.payload_at()..r.offset + r.region()) else {
                    continue;
                };
                let Ok(ops) = super::super::research_program_ops(payload) else {
                    continue;
                };
                for (s, list) in ops.iter().enumerate() {
                    for &code in list {
                        *seen.entry((s as u8, code)).or_default() += 1;
                    }
                }
            }
        }
        assert!(seen.len() > 200, "{} ops seen", seen.len());
        let refused: Vec<_> = seen
            .iter()
            .filter(|((s, code), _)| parity(SECTIONS[usize::from(*s)], *code).is_none())
            .collect();
        assert!(
            refused
                .iter()
                .all(|((s, code), n)| (*s, *code) == (1, 0x8e) && **n < 100),
            "{refused:x?}"
        );
        for key in [
            (1, 0x06),
            (1, 0x08),
            (1, 0x3b),
            (1, 0x3d),
            (1, 0x41),
            (1, 0x46),
            (1, 0x47),
            (1, 0x48),
            (1, 0x56),
            (2, 0x0d),
        ] {
            assert!(
                seen.get(&key).is_some_and(|n| *n > 0),
                "{key:x?} not in data"
            );
        }
    }
}
