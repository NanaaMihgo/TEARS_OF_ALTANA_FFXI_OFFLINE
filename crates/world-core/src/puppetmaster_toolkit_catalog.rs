//! Selected pre-June2010 automaton repertoire; numbers are authored policy.
//! Head/era evidence and unresolved native details are recorded separately.
use crate::{
    puppetmaster::{Frame, Head},
    puppetmaster_toolkit::NativeSpell,
    spellbook::Spell,
};

pub const SOURCE: &str = include_str!("../content/campaign/puppetmaster_toolkit.txt");
pub const MAGIC_CEILING: u16 = 286;
pub const WINDUP: u16 = 120;
pub const RECOVERY: u16 = 240;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpellRow {
    pub spell: NativeSpell,
    pub native: u16,
    /// Frozen head bits: Harlequin1, Valoredge2, Sharpshot4, Stormwaker8,
    /// Soulsoother16, Spiritreaver32. Only the two mage frames can cast.
    pub heads: u8,
    pub min_level: u8,
    pub skill: u16,
    pub mp: u16,
    pub windup: u16,
    pub recovery: u16,
}
macro_rules! common {
    ($spell:ident,$native:expr,$heads:expr,$skill:expr,$mp:expr) => {
        SpellRow {
            spell: NativeSpell::Common(Spell::$spell),
            native: $native,
            heads: $heads,
            min_level: 1,
            skill: $skill,
            mp: $mp,
            windup: WINDUP,
            recovery: RECOVERY,
        }
    };
}
pub const SPELLS: [SpellRow; 51] = [
    common!(Cure, 1, 0x1f, 12, 8),
    common!(CureII, 2, 0x1f, 45, 24),
    common!(CureIII, 3, 0x1f, 81, 46),
    common!(CureIV, 4, 0x1f, 147, 88),
    common!(CureV, 5, 0x10, 207, 135),
    common!(Poisona, 14, 0x10, 27, 8),
    common!(Paralyna, 15, 0x10, 36, 12),
    common!(Blindna, 16, 0x10, 45, 16),
    common!(Silena, 17, 0x10, 60, 24),
    common!(Stona, 18, 0x10, 120, 40),
    common!(Viruna, 19, 0x10, 105, 48),
    common!(Cursna, 20, 0x10, 90, 30),
    common!(Dia, 23, 0x3d, 0, 7),
    common!(DiaII, 24, 0x3d, 96, 30),
    common!(Slow, 56, 0x3d, 42, 15),
    common!(Paralyze, 58, 0x3d, 21, 6),
    common!(Silence, 59, 0x3d, 57, 16),
    common!(Regen, 108, 0x10, 66, 15),
    common!(RegenII, 110, 0x10, 135, 36),
    common!(RegenIII, 111, 0x10, 232, 64),
    common!(Fire, 144, 0x28, 60, 24),
    common!(FireII, 145, 0x28, 153, 68),
    common!(FireIII, 146, 0x28, 251, 113),
    common!(FireIV, 147, 0x20, 281, 157),
    common!(Blizzard, 149, 0x28, 75, 30),
    common!(BlizzardII, 150, 0x28, 178, 77),
    common!(BlizzardIII, 151, 0x28, 256, 120),
    common!(BlizzardIV, 152, 0x20, 286, 164),
    common!(Aero, 154, 0x28, 45, 18),
    common!(AeroII, 155, 0x28, 138, 59),
    common!(AeroIII, 156, 0x28, 246, 106),
    common!(AeroIV, 157, 0x20, 276, 150),
    common!(Stone, 159, 0x28, 15, 4),
    common!(StoneII, 160, 0x28, 108, 43),
    common!(StoneIII, 161, 0x28, 227, 92),
    common!(StoneIV, 162, 0x20, 266, 138),
    common!(Thunder, 164, 0x28, 90, 37),
    common!(ThunderII, 165, 0x28, 203, 86),
    common!(ThunderIII, 166, 0x28, 261, 128),
    common!(Water, 169, 0x28, 30, 13),
    common!(WaterII, 170, 0x28, 123, 51),
    common!(WaterIII, 171, 0x28, 236, 98),
    common!(WaterIV, 172, 0x20, 271, 144),
    common!(Poison, 220, 0x3d, 18, 5),
    common!(PoisonII, 221, 0x38, 141, 38),
    common!(Bio, 230, 0x3d, 33, 15),
    common!(BioII, 231, 0x3d, 111, 36),
    common!(Drain, 245, 0x20, 45, 21),
    common!(Aspir, 247, 0x20, 78, 10),
    common!(Blind, 254, 0x3d, 27, 5),
    SpellRow {
        spell: NativeSpell::AbsorbInt,
        native: 270,
        heads: 0x20,
        min_level: 1,
        skill: 120,
        mp: 33,
        windup: WINDUP,
        recovery: RECOVERY,
    },
];
pub fn row(spell: NativeSpell) -> Option<&'static SpellRow> {
    SPELLS.iter().find(|r| r.spell == spell)
}
pub fn by_action(action: u16) -> Option<&'static SpellRow> {
    SPELLS.iter().find(|r| r.spell.action() == action)
}
pub fn eligible(spell: NativeSpell, head: Head, frame: Frame, level: u8, skill: u16) -> bool {
    (1..=75).contains(&level)
        && matches!(frame, Frame::Harlequin | Frame::Stormwaker)
        && row(spell).is_some_and(|r| {
            level >= r.min_level
                && r.heads & (1 << head as u8) != 0
                && skill.min(MAGIC_CEILING) >= r.skill
        })
}
pub fn identity() -> u64 {
    let mut bytes = SOURCE.as_bytes().to_vec();
    bytes.extend(MAGIC_CEILING.to_le_bytes());
    for r in SPELLS {
        bytes.push(u8::from(matches!(r.spell, NativeSpell::AbsorbInt)));
        bytes.extend(r.native.to_le_bytes());
        bytes.extend(r.spell.action().to_le_bytes());
        bytes.extend([r.heads, r.min_level]);
        for n in [r.skill, r.mp, r.windup, r.recovery] {
            bytes.extend(n.to_le_bytes());
        }
    }
    crate::area::fingerprint(&bytes)
}
pub fn validate_definition() -> Result<(), String> {
    if !SOURCE.starts_with("FFXI_PUPPETMASTER_TOOLKIT 1\n")
        || !SOURCE.contains("authored-coefficients-not-certified-preJune2010-formulas")
        || !SOURCE.contains("Dia0-no-starting-skill-grant")
        || !SOURCE.contains("no-post2011-category-clocks")
    {
        return Err("Unknown PTK repertoire policy".into());
    }
    let lines: Vec<_> = SOURCE.lines().filter(|l| l.starts_with("spell ")).collect();
    if lines.len() != SPELLS.len() {
        return Err("PTK spell text/table count differs".into());
    }
    for (i, (r, line)) in SPELLS.iter().zip(lines).enumerate() {
        let (native, mp, label) = match r.spell {
            NativeSpell::Common(spell) => (
                spell as u16,
                spell.definition().mp,
                spell.definition().label,
            ),
            NativeSpell::AbsorbInt => (270, 33, "Absorb-INT"),
        };
        if r.native != native
            // The automaton pays its own table's MP, which is the older cost
            // of an Elemental Magic spell.
            || (r.mp != mp
                && crate::spell_power::older_cost(native).is_none_or(|c| c.mp != r.mp))
            || r.heads == 0
            || r.heads & !0x3f != 0
            || r.min_level != 1
            || r.skill > MAGIC_CEILING
            || r.windup != WINDUP
            || r.recovery != RECOVERY
            || SPELLS[..i]
                .iter()
                .any(|old| old.native >= r.native || old.spell == r.spell)
            || line
                != format!(
                    "spell {} {:02x} {} {} {} {} {} {}",
                    r.native,
                    r.heads,
                    r.min_level,
                    r.skill,
                    r.mp,
                    r.windup,
                    r.recovery,
                    label.replace(' ', "_")
                )
        {
            return Err("PTK spell row/identity/cost/text mismatch".into());
        }
    }
    let expected = [13, 4, 13, 32, 25, 36];
    for (head, count) in Head::ALL.into_iter().zip(expected) {
        if SPELLS
            .iter()
            .filter(|r| eligible(r.spell, head, Frame::Stormwaker, 75, u16::MAX))
            .count()
            != count
        {
            return Err("PTK finite head repertoire differs".into());
        }
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn puppetmaster_toolkit_catalog_native_tokens_are_unique_and_not_legacy_action_aliases() {
        validate_definition().unwrap();
        for r in SPELLS {
            assert_eq!(r.spell.native_id(), r.native);
            assert_eq!(r.spell.action(), 0xa000 + r.native);
            assert_eq!(NativeSpell::from_action(r.spell.action()).unwrap(), r.spell);
            assert_eq!(row(r.spell), by_action(r.spell.action()));
        }
        assert_eq!(by_action(400), None);
        assert_eq!(by_action(435), None);
        assert_eq!(
            by_action(0xa000 + 270).unwrap().spell,
            NativeSpell::AbsorbInt
        );
        for s in [
            Spell::Protect,
            Spell::Shell,
            Spell::Haste,
            Spell::Stoneskin,
            Spell::Phalanx,
            Spell::Erase,
            Spell::Dispel,
            Spell::ThunderIV,
        ] {
            assert_eq!(row(NativeSpell::Common(s)), None);
            assert!(!eligible(
                NativeSpell::Common(s),
                Head::Spiritreaver,
                Frame::Stormwaker,
                75,
                u16::MAX
            ));
        }
    }
    #[test]
    fn puppetmaster_toolkit_catalog_real_head_frame_skill_and_level_boundaries() {
        for head in Head::ALL {
            let zero: Vec<_> = SPELLS
                .iter()
                .filter(|r| eligible(r.spell, head, Frame::Harlequin, 1, 0))
                .map(|r| r.spell)
                .collect();
            assert_eq!(
                zero,
                if head == Head::Valoredge {
                    vec![]
                } else {
                    vec![NativeSpell::Common(Spell::Dia)]
                }
            );
            for r in SPELLS {
                assert!(!eligible(r.spell, head, Frame::Valoredge, 75, u16::MAX));
                assert!(!eligible(r.spell, head, Frame::Sharpshot, 75, u16::MAX));
                assert!(!eligible(r.spell, head, Frame::Stormwaker, 0, u16::MAX));
                assert!(!eligible(r.spell, head, Frame::Stormwaker, 76, u16::MAX));
            }
        }
        let cure = NativeSpell::Common(Spell::Cure);
        assert!(!eligible(cure, Head::Valoredge, Frame::Stormwaker, 20, 11));
        assert!(eligible(cure, Head::Valoredge, Frame::Stormwaker, 20, 12));
        assert!(eligible(cure, Head::Sharpshot, Frame::Harlequin, 20, 12));
        assert!(!eligible(
            cure,
            Head::Spiritreaver,
            Frame::Stormwaker,
            75,
            u16::MAX
        ));
        let high = NativeSpell::Common(Spell::BlizzardIV);
        assert!(!eligible(
            high,
            Head::Spiritreaver,
            Frame::Stormwaker,
            75,
            285
        ));
        assert!(eligible(
            high,
            Head::Spiritreaver,
            Frame::Stormwaker,
            75,
            286
        ));
        assert!(!eligible(
            high,
            Head::Stormwaker,
            Frame::Stormwaker,
            75,
            u16::MAX
        ));
        let curev = NativeSpell::Common(Spell::CureV);
        assert!(eligible(
            curev,
            Head::Soulsoother,
            Frame::Stormwaker,
            75,
            207
        ));
        assert!(!eligible(
            curev,
            Head::Harlequin,
            Frame::Stormwaker,
            75,
            u16::MAX
        ));
        assert!(!eligible(
            NativeSpell::Common(Spell::PoisonII),
            Head::Sharpshot,
            Frame::Stormwaker,
            75,
            u16::MAX
        ));
    }
}
