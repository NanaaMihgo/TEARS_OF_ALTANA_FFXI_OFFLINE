//! Elemental timing evidence: owned client fields and a dated official revision.
//! Neither source alone establishes current live-server rules. These values are
//! deliberately separate from the prototype authority's spell definitions.
use crate::spell_catalog::SpellResource;

pub const JULY_2013_SOURCE: &str =
    "https://forum.square-enix.com/ffxi/threads/35228-July-9-2013-(JST)-Version-Update";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Timing {
    pub mp: u16,
    pub casting_ms: u32,
    pub recast_ms: u32,
}

/// Observed elemental I..V fields: +10 u16 MP, +12/+13 quarter seconds.
/// Units correlate with official pre-adjustment tables; unknown categories and
/// mismatched resource identities are not assigned this interpretation.
pub fn client_elemental(resource: &SpellResource) -> Option<Timing> {
    let index = resource.id.checked_sub(144)? as usize;
    if index >= 30 {
        return None;
    }
    let element = ["Fire", "Blizzard", "Aero", "Stone", "Thunder", "Water"][index / 5];
    let suffix = ["", " II", " III", " IV", " V"][index % 5];
    if u16::from_le_bytes(resource.numeric.prefix[..2].try_into().unwrap()) != resource.id
        || resource.name_bytes != format!("{element}{suffix}").as_bytes()
        || resource.numeric.prefix[2..4] != [2, 0]
        || resource.numeric.prefix[8..10] != [36, 0]
    {
        return None;
    }
    Some(Timing {
        mp: u16::from_le_bytes(resource.numeric.prefix[10..12].try_into().unwrap()),
        casting_ms: u32::from(resource.numeric.prefix[12]) * 250,
        recast_ms: u32::from(resource.numeric.prefix[13]) * 250,
    })
}

/// Dated July9,2013 post-adjustment tier-I timings from the official NOC update.
/// Explicit lookup only: not an automatic override or claim of today's rules.
pub fn july_2013_tier_one(id: u16) -> Option<Timing> {
    let mp = match id {
        159 => 4,
        169 => 10,
        154 => 16,
        144 => 22,
        149 => 28,
        164 => 34,
        _ => return None,
    };
    Some(Timing {
        mp,
        casting_ms: 500,
        recast_ms: 2000,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spell_records::RotationCandidate;
    fn resource() -> SpellResource {
        let mut prefix = [0; 42];
        prefix[..2].copy_from_slice(&159u16.to_le_bytes());
        prefix[2] = 2;
        prefix[8] = 36;
        prefix[10] = 9;
        prefix[12] = 6;
        prefix[13] = 26;
        SpellResource {
            id: 159,
            numeric: RotationCandidate {
                rotate_right: 2,
                prefix,
            },
            name_bytes: b"Stone".to_vec(),
            description_bytes: vec![],
        }
    }
    #[test]
    fn client_and_documented_revision_are_distinct_and_unknowns_rejected() {
        let mut entry = resource();
        assert_eq!(
            client_elemental(&entry),
            Some(Timing {
                mp: 9,
                casting_ms: 1500,
                recast_ms: 6500
            })
        );
        assert_eq!(
            july_2013_tier_one(entry.id),
            Some(Timing {
                mp: 4,
                casting_ms: 500,
                recast_ms: 2000
            })
        );
        entry.name_bytes = b"Other".to_vec();
        assert!(client_elemental(&entry).is_none());
        entry = resource();
        entry.numeric.prefix[8] = 33;
        assert!(client_elemental(&entry).is_none());
        for id in [0, 1, 143, 160, 174, u16::MAX] {
            assert!(july_2013_tier_one(id).is_none());
        }
        entry = resource();
        entry.numeric.prefix[0] = 0;
        assert!(client_elemental(&entry).is_none());
        entry = resource();
        entry.id = u16::MAX;
        assert!(client_elemental(&entry).is_none());
    }
    #[test]
    fn owned_elemental_fields_and_legacy_revision_difference_when_available() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let root = std::path::PathBuf::from(root);
        let tables = crate::ftable::FileTables::open(&root).unwrap();
        let load = |slot| {
            std::fs::read(crate::ftable::FileTables::path_for(
                &root,
                &tables.resolve(slot).unwrap(),
            ))
            .unwrap()
        };
        let catalog = crate::spell_catalog::decode(&load(11), &load(55702), &load(55734)).unwrap();
        assert_eq!(
            catalog
                .iter()
                .filter(|row| client_elemental(row).is_some())
                .count(),
            30
        );
        for (id, mp, cast, recast) in [
            (159, 9, 1500, 6500),
            (169, 13, 1750, 7750),
            (154, 18, 2000, 9000),
            (144, 24, 2250, 10250),
            (149, 30, 2500, 11500),
            (164, 37, 3000, 13000),
        ] {
            let client = client_elemental(&catalog[id]).unwrap();
            assert_eq!(
                client,
                Timing {
                    mp,
                    casting_ms: cast,
                    recast_ms: recast
                }
            );
            assert_ne!(Some(client), july_2013_tier_one(id as u16));
        }
    }
}
