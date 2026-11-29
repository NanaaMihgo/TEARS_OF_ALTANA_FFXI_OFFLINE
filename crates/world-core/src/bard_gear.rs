//! Exact printed Bard gear metadata; no acquisition, equip or combat authority.
//!
//! The bounded owned EN/JP report identifies seventeen NQ instruments and six
//! artifact pieces. A named song bonus is a family-specific input to the music
//! policy, not a uniform potency percentage. Empty help establishes no listed
//! modifier, not the absence of hidden effects. See the source text for scope.
pub use crate::bard_catalog::InstrumentKind;
use crate::{artifact_chains::Piece, bard_catalog::Family};
use std::collections::BTreeSet;

pub const SOURCE: &str = include_str!("../content/campaign/bard-gear.txt");
/// Exact native mask. Applying it to careers remains a parent loadout concern.
pub const JOB_MASK: u32 = 0x400;
pub const RANGE_MASK: u16 = 4;

/// Attributes: STR, DEX, VIT, AGI, INT, MND, CHR. Resistance follows the catalog's
/// Fire, Ice, Wind, Earth, Lightning, Water, Light, Dark order. Skills are whole
/// points; callers must explicitly convert BKN1's proficiency tenths.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    pub defense: u16,
    pub hp: u16,
    pub attributes: [i16; 7],
    pub resistance: [u16; 8],
    pub singing: u16,
    pub wind: u16,
    pub string: u16,
    pub evasion: u16,
    pub parry_skill: u16,
    pub enmity: i16,
}

const ZERO: Stats = Stats {
    defense: 0,
    hp: 0,
    attributes: [0; 7],
    resistance: [0; 8],
    singing: 0,
    wind: 0,
    string: 0,
    evasion: 0,
    parry_skill: 0,
    enmity: 0,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Instrument {
    pub native: u16,
    pub level: u8,
    pub name: &'static str,
    pub kind: InstrumentKind,
    pub slot_mask: u16,
    pub jobs: u32,
    pub damage: u16,
    pub delay: u16,
    pub stats: Stats,
    pub bonus: Option<(Family, u8)>,
}

const fn instrument_row(
    native: u16,
    level: u8,
    name: &'static str,
    kind: InstrumentKind,
    stats: Stats,
    bonus: Option<(Family, u8)>,
) -> Instrument {
    Instrument {
        native,
        level,
        name,
        kind,
        slot_mask: RANGE_MASK,
        jobs: JOB_MASK,
        damage: 0,
        delay: 240,
        stats,
        bonus,
    }
}

pub const INSTRUMENTS: [Instrument; 17] = [
    instrument_row(17345, 1, "Flute", InstrumentKind::Wind, ZERO, None),
    instrument_row(
        17344,
        4,
        "Cornette",
        InstrumentKind::Wind,
        ZERO,
        Some((Family::Minuet, 1)),
    ),
    instrument_row(
        17347,
        9,
        "Piccolo",
        InstrumentKind::Wind,
        ZERO,
        Some((Family::Threnody, 1)),
    ),
    instrument_row(
        17351,
        19,
        "Gemshorn",
        InstrumentKind::Wind,
        ZERO,
        Some((Family::Mambo, 1)),
    ),
    instrument_row(
        17346,
        23,
        "Siren Flute",
        InstrumentKind::Wind,
        ZERO,
        Some((Family::Requiem, 2)),
    ),
    instrument_row(
        17348,
        32,
        "Traversiere",
        InstrumentKind::Wind,
        ZERO,
        Some((Family::Madrigal, 1)),
    ),
    instrument_row(
        17352,
        40,
        "Horn",
        InstrumentKind::Wind,
        ZERO,
        Some((Family::Elegy, 1)),
    ),
    instrument_row(
        17350,
        48,
        "Angel's Flute",
        InstrumentKind::Wind,
        ZERO,
        Some((Family::Prelude, 1)),
    ),
    instrument_row(
        17361,
        56,
        "Crumhorn",
        InstrumentKind::Wind,
        ZERO,
        Some((Family::Carol, 1)),
    ),
    instrument_row(
        17362,
        68,
        "Shofar",
        InstrumentKind::Wind,
        Stats { hp: 15, ..ZERO },
        Some((Family::Requiem, 2)),
    ),
    instrument_row(17353, 1, "Maple Harp", InstrumentKind::String, ZERO, None),
    instrument_row(
        17354,
        14,
        "Harp",
        InstrumentKind::String,
        ZERO,
        Some((Family::Minne, 1)),
    ),
    instrument_row(
        17355,
        36,
        "Rose Harp",
        InstrumentKind::String,
        ZERO,
        Some((Family::Etude, 1)),
    ),
    instrument_row(17356, 44, "Lamia Harp", InstrumentKind::String, ZERO, None),
    instrument_row(
        17357,
        60,
        "Ebony Harp",
        InstrumentKind::String,
        ZERO,
        Some((Family::Paeon, 1)),
    ),
    instrument_row(
        17359,
        70,
        "Mythic Harp",
        InstrumentKind::String,
        Stats {
            resistance: [0, 0, 0, 0, 0, 0, 0, 15],
            ..ZERO
        },
        Some((Family::Etude, 1)),
    ),
    instrument_row(
        17364,
        75,
        "Cythara Anglica",
        InstrumentKind::String,
        Stats {
            attributes: [0, 0, 0, 0, 0, 0, 2],
            resistance: [0, 0, 0, 0, 0, 0, 5, 0],
            ..ZERO
        },
        Some((Family::Virelai, 1)),
    ),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Artifact {
    pub native: u16,
    pub level: u8,
    pub name: &'static str,
    pub piece: Piece,
    pub slot_mask: u16,
    pub jobs: u32,
    pub damage: u16,
    pub delay: u16,
    pub stats: Stats,
}

pub const ARTIFACTS: [Artifact; 6] = [
    Artifact {
        native: 16766,
        level: 40,
        name: "Paper Knife",
        piece: Piece::Weapon,
        slot_mask: 3,
        jobs: JOB_MASK,
        damage: 15,
        delay: 195,
        stats: Stats {
            attributes: [0, 0, 0, 2, 0, 0, 2],
            ..ZERO
        },
    },
    Artifact {
        native: 13857,
        level: 54,
        name: "Choral Roundlet",
        piece: Piece::Head,
        slot_mask: 16,
        jobs: JOB_MASK,
        damage: 0,
        delay: 0,
        stats: Stats {
            defense: 15,
            hp: 11,
            attributes: [0, 0, 0, 0, 0, 3, 0],
            parry_skill: 5,
            enmity: -1,
            ..ZERO
        },
    },
    Artifact {
        native: 12647,
        level: 58,
        name: "Choral Jstcorps",
        piece: Piece::Body,
        slot_mask: 32,
        jobs: JOB_MASK,
        damage: 0,
        delay: 0,
        stats: Stats {
            defense: 38,
            hp: 13,
            attributes: [0, 0, 3, 0, 0, 0, 0],
            string: 3,
            enmity: -1,
            ..ZERO
        },
    },
    Artifact {
        native: 13970,
        level: 60,
        name: "Choral Cuffs",
        piece: Piece::Hands,
        slot_mask: 64,
        jobs: JOB_MASK,
        damage: 0,
        delay: 0,
        stats: Stats {
            defense: 15,
            hp: 14,
            attributes: [0, 0, 0, 0, 0, 0, 4],
            singing: 5,
            enmity: -1,
            ..ZERO
        },
    },
    Artifact {
        native: 14223,
        level: 56,
        name: "Choral Cannions",
        piece: Piece::Legs,
        slot_mask: 128,
        jobs: JOB_MASK,
        damage: 0,
        delay: 0,
        stats: Stats {
            defense: 27,
            hp: 12,
            attributes: [5, 0, 0, 0, 0, 0, 0],
            wind: 3,
            enmity: -1,
            ..ZERO
        },
    },
    Artifact {
        native: 14098,
        level: 52,
        name: "Choral Slippers",
        piece: Piece::Feet,
        slot_mask: 256,
        jobs: JOB_MASK,
        damage: 0,
        delay: 0,
        stats: Stats {
            defense: 10,
            hp: 10,
            attributes: [0, 0, 0, 3, 0, 0, 0],
            resistance: [0, 0, 10, 0, 0, 0, 0, 0],
            evasion: 5,
            ..ZERO
        },
    },
];

pub fn instrument(native: u16) -> Option<&'static Instrument> {
    INSTRUMENTS.iter().find(|row| row.native == native)
}

pub fn artifact(native: u16) -> Option<&'static Artifact> {
    ARTIFACTS.iter().find(|row| row.native == native)
}

pub fn artifact_for(piece: Piece) -> Option<&'static Artifact> {
    ARTIFACTS.iter().find(|row| row.piece == piece)
}

/// Printed bonus points for this exact family only. This does not calculate a
/// song's potency, duration, accuracy or ability to acquire/cast that song.
pub fn bonus_points(native: u16, family: Family) -> u8 {
    instrument(native)
        .and_then(|row| row.bonus)
        .filter(|(named, _)| *named == family)
        .map_or(0, |(_, points)| points)
}

pub fn identity() -> u64 {
    crate::area::fingerprint(SOURCE.as_bytes())
}

const POLICIES: [&str; 4] = [
    "policy current-printed-fields-only no-era-hidden-formula-acquisition-model-proof",
    "policy main-bard-range nonprojectile no-ammo no-offhand-rule-change no-equip-hp-heal",
    "policy attributes-str-dex-vit-agi-int-mnd-chr elements-fire-ice-wind-earth-lightning-water-light-dark whole-skill-points",
    "policy family-points-only no-uniform-potency no-pre2017-virelai-accuracy carol-duration-policy-parent-owned",
];

fn stats_text(stats: Stats) -> String {
    let attributes = stats.attributes.map(|n| n.to_string()).join(",");
    let resistance = stats.resistance.map(|n| n.to_string()).join(",");
    format!(
        "{} {} {attributes} {resistance} {} {} {} {} {} {}",
        stats.defense,
        stats.hp,
        stats.singing,
        stats.wind,
        stats.string,
        stats.evasion,
        stats.parry_skill,
        stats.enmity,
    )
}

fn definition_lines() -> Vec<String> {
    let mut lines = vec!["FFXI_BARD_GEAR 1".to_string()];
    for row in INSTRUMENTS {
        let (kind, skill) = match row.kind {
            InstrumentKind::Wind => ("wind", 42),
            InstrumentKind::String => ("string", 41),
        };
        let bonus = row.bonus.map_or_else(
            || "none 0".to_string(),
            |(family, points)| format!("{family:?} {points}"),
        );
        lines.push(format!(
            "instrument {} {} {:04x} {:08x} {kind} {skill} {} {} {} {bonus} {}",
            row.native,
            row.level,
            row.slot_mask,
            row.jobs,
            row.damage,
            row.delay,
            row.name.replace(' ', "_"),
            stats_text(row.stats),
        ));
    }
    for row in ARTIFACTS {
        lines.push(format!(
            "artifact {} {} {} {:04x} {:08x} {} {} {} {}",
            row.native,
            row.level,
            row.piece.key(),
            row.slot_mask,
            row.jobs,
            row.damage,
            row.delay,
            row.name.replace(' ', "_"),
            stats_text(row.stats),
        ));
    }
    lines.extend(POLICIES.map(str::to_string));
    lines
}

fn validate_source(source: &str) -> Result<(), String> {
    let actual: Vec<_> = source
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .collect();
    if actual != definition_lines() {
        return Err("Bard gear metadata or qualification policy differs".into());
    }
    Ok(())
}

pub fn validate_definition() -> Result<(), String> {
    validate_source(SOURCE)?;
    let mut ids = BTreeSet::new();
    let mut names = BTreeSet::new();
    for row in INSTRUMENTS {
        if !ids.insert(row.native)
            || !names.insert(row.name)
            || !(1..=75).contains(&row.level)
            || !row.name.is_ascii()
            || row.name.is_empty()
            || row.slot_mask != RANGE_MASK
            || row.jobs != JOB_MASK
            || row.damage != 0
            || row.delay != 240
            || row
                .bonus
                .is_some_and(|(_, points)| !(1..=2).contains(&points))
        {
            return Err("Invalid Bard instrument metadata".into());
        }
    }
    let mut pieces = BTreeSet::new();
    for row in ARTIFACTS {
        let slots = match row.piece {
            Piece::Weapon => 3,
            Piece::Head => 16,
            Piece::Body => 32,
            Piece::Hands => 64,
            Piece::Legs => 128,
            Piece::Feet => 256,
        };
        if !ids.insert(row.native)
            || !names.insert(row.name)
            || !pieces.insert(row.piece)
            || row.slot_mask != slots
            || row.jobs != JOB_MASK
            || !(1..=75).contains(&row.level)
            || !row.name.is_ascii()
            || row.name.is_empty()
            || (row.piece.is_armor() && (row.damage != 0 || row.delay != 0))
        {
            return Err("Invalid Bard artifact metadata".into());
        }
    }
    if ids.len() != 23 || pieces.len() != Piece::EVERY.len() {
        return Err("Bard gear census differs".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bard_catalog::Element;

    #[test]
    fn exact_native_census_is_closed_and_artifact_pieces_are_unique() {
        validate_definition().unwrap();
        let instruments: BTreeSet<_> = INSTRUMENTS.iter().map(|row| row.native).collect();
        assert_eq!(
            instruments,
            BTreeSet::from([
                17344, 17345, 17346, 17347, 17348, 17350, 17351, 17352, 17353, 17354, 17355, 17356,
                17357, 17359, 17361, 17362, 17364,
            ])
        );
        let artifacts: BTreeSet<_> = ARTIFACTS.iter().map(|row| row.native).collect();
        assert_eq!(
            artifacts,
            BTreeSet::from([12647, 13857, 13970, 14098, 14223, 16766])
        );
        assert!(instruments.is_disjoint(&artifacts));
        for piece in Piece::EVERY {
            let row = artifact_for(piece).unwrap();
            assert_eq!(row.piece, piece);
            assert_eq!(artifact(row.native), Some(row));
        }
        // HQ, relic, testimony and unknown IDs are not accidental admissions.
        for native in [0, 1435, 17349, 17358, 17360, 17363, 18342, u16::MAX] {
            assert_eq!(instrument(native), None);
            assert_eq!(artifact(native), None);
            for song in crate::bard_catalog::SONGS {
                assert_eq!(bonus_points(native, song.family), 0);
            }
        }
    }

    #[test]
    fn instruments_are_zero_damage_range_items_and_bonuses_are_named() {
        assert_eq!(
            INSTRUMENTS
                .iter()
                .filter(|row| row.kind == InstrumentKind::Wind)
                .count(),
            10
        );
        assert_eq!(
            INSTRUMENTS
                .iter()
                .filter(|row| row.kind == InstrumentKind::String)
                .count(),
            7
        );
        for row in INSTRUMENTS {
            assert_eq!(
                (row.slot_mask, row.jobs, row.damage, row.delay),
                (4, 0x400, 0, 240)
            );
            assert_eq!(row.slot_mask & 8, 0); // Native Ammo is never admitted.
            for song in crate::bard_catalog::SONGS {
                let expected = match row.bonus {
                    Some((family, points)) if family == song.family => points,
                    _ => 0,
                };
                assert_eq!(bonus_points(row.native, song.family), expected);
            }
        }
        assert_eq!(bonus_points(17361, Family::Carol), 1);
        assert_eq!(bonus_points(17361, Family::Minne), 0);
        assert_eq!(bonus_points(17346, Family::Requiem), 2);
        assert_eq!(bonus_points(17362, Family::Requiem), 2);
        assert_eq!(bonus_points(17364, Family::Virelai), 1);
        assert_eq!(bonus_points(17364, Family::Lullaby), 0);
        for native in [17345, 17353, 17356] {
            assert_eq!(instrument(native).unwrap().bonus, None);
            assert_eq!(instrument(native).unwrap().stats, Stats::default());
        }
    }

    #[test]
    fn jp_resistance_glyphs_and_printed_artifact_modifiers_are_distinct() {
        let mythic = instrument(17359).unwrap().stats;
        assert_eq!(mythic.resistance[Element::Dark as usize], 15);
        assert_eq!(mythic.resistance[Element::Light as usize], 0);
        let cythara = instrument(17364).unwrap().stats;
        assert_eq!(cythara.resistance[Element::Light as usize], 5);
        assert_eq!(cythara.resistance[Element::Dark as usize], 0);
        assert_eq!(cythara.attributes, [0, 0, 0, 0, 0, 0, 2]);
        assert_eq!(instrument(17362).unwrap().stats.hp, 15);
        let knife = artifact_for(Piece::Weapon).unwrap();
        assert_eq!((knife.damage, knife.delay, knife.slot_mask), (15, 195, 3));
        assert_eq!(knife.stats.attributes, [0, 0, 0, 2, 0, 0, 2]);
        let armor: Vec<_> = ARTIFACTS
            .iter()
            .filter(|row| row.piece.is_armor())
            .collect();
        assert_eq!(armor.iter().map(|row| row.stats.hp).sum::<u16>(), 60);
        assert_eq!(armor.iter().map(|row| row.stats.defense).sum::<u16>(), 105);
        assert_eq!(armor.iter().map(|row| row.stats.enmity).sum::<i16>(), -4);
        assert_eq!(artifact_for(Piece::Head).unwrap().stats.parry_skill, 5);
        assert_eq!(artifact_for(Piece::Body).unwrap().stats.string, 3);
        assert_eq!(artifact_for(Piece::Hands).unwrap().stats.singing, 5);
        assert_eq!(artifact_for(Piece::Legs).unwrap().stats.wind, 3);
        let feet = artifact_for(Piece::Feet).unwrap().stats;
        assert_eq!(
            (feet.evasion, feet.resistance[Element::Wind as usize]),
            (5, 10)
        );
    }

    #[test]
    fn source_validation_refuses_modifier_and_qualification_drift() {
        validate_source(SOURCE).unwrap();
        assert_ne!(identity(), 0);
        for changed in [
            SOURCE.replace("Carol 1", "Minne 1"),
            SOURCE.replace("0,0,0,0,0,0,0,15", "0,0,0,0,0,0,15,0"),
            SOURCE.replace("whole-skill-points", "proficiency-tenths"),
            format!("{SOURCE}\npolicy free-vendor-grants\n"),
        ] {
            assert_ne!(changed, SOURCE);
            assert!(validate_source(&changed).is_err());
            assert_ne!(crate::area::fingerprint(changed.as_bytes()), identity());
        }
    }
}
