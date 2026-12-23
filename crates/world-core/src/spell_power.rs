//! What a spell deals or heals before Magic Attack Bonus, bursts, seals and
//! resistance. Rows: `content/lsb/spell-power.tsv` (LandSandBoat's data);
//! formulas: BG-Wiki's Magic Damage and Cure Formula pages (facts only).
//!
//! - Elemental and ancient magic: the spell's base, plus dINT (the caster's
//!   INT less the target's) times the spell's multiplier for each band of
//!   dINT. A dINT of 0 or less leaves the base. Elemental Magic skill does
//!   not raise damage, only the chance to land unresisted.
//! - Banish and Holy: the base plus dMND times the multiplier, half of that
//!   past the inflection point and nothing past three times it; a negative
//!   dMND takes its points off.
//! - Cure and Cura: power = MND / 2 + VIT / 4 + Healing Magic skill (each
//!   rounded down), through the spell's soft-cap tiers.
//! - Curaga: power = 3 MND + VIT + 3 x (Healing Magic skill / 5), likewise.
//!
//! ENGINE: a monster's INT and MND are the ones its physical profile has
//! (`crate::physical::enemy`: by level, not by family). The authored potencies
//! of the spell catalogs stay as they are (saves carry their fingerprint) and
//! are used by companions, pets and monsters, which do not use this module.
use crate::attributes::{Attribute, Values};
use std::sync::OnceLock;

pub const SOURCE: &str = include_str!("../content/lsb/spell-power.tsv");
/// Where each of a nuke's multipliers starts, and how much dINT it covers.
const BANDS: [(i32, i32); 7] = [
    (0, 50),
    (50, 50),
    (100, 100),
    (200, 100),
    (300, 100),
    (400, 100),
    (500, 100),
];

enum Rule {
    Nuke {
        base: i32,
        percent: [i32; 7],
    },
    Divine {
        base: i32,
        inflection: i32,
        percent: i32,
    },
    /// `curaga`: which of the two power formulas. Tiers: from, less,
    /// divisor, constant.
    Heal {
        curaga: bool,
        least: u16,
        tiers: Vec<[f64; 4]>,
    },
}
struct Row {
    id: u16,
    rule: Rule,
}

fn parse(source: &str) -> Result<Vec<Row>, String> {
    let mut rows: Vec<Row> = Vec::new();
    for line in source
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        let bad = || format!("Invalid spell power row: {line}");
        let f: Vec<&str> = line.split('\t').collect();
        let int = |i: usize| -> Result<i32, String> {
            f.get(i)
                .and_then(|v| v.parse::<u16>().ok())
                .map(i32::from)
                .ok_or_else(bad)
        };
        let id = int(1)? as u16;
        let rule = match (f[0], f.len()) {
            ("nuke", 11) => {
                let mut percent = [0; 7];
                for (i, p) in percent.iter_mut().enumerate() {
                    *p = int(4 + i)?;
                }
                Rule::Nuke {
                    base: int(3)?,
                    percent,
                }
            }
            ("divine", 6) => Rule::Divine {
                base: int(3)?,
                inflection: int(4)?,
                percent: int(5)?,
            },
            ("cure" | "curaga", n) if n > 4 => {
                let curaga = f[0] == "curaga";
                let mut tiers: Vec<[f64; 4]> = Vec::new();
                for part in &f[4..] {
                    let v: Vec<f64> = part
                        .split(':')
                        .map(|v| v.parse().map_err(|_| bad()))
                        .collect::<Result<_, _>>()?;
                    let tier = match (curaga, v[..].len()) {
                        (false, 4) => [v[0], v[1], v[2], v[3]],
                        // Power is halved: twice the divisor. A curaga tier
                        // starts above its bound, so one point later.
                        (true, 3) if v[1] > 0. => {
                            [if v[0] > 0. { v[0] + 1. } else { 0. }, 0., v[1] * 2., v[2]]
                        }
                        _ => return Err(bad()),
                    };
                    let ordered = tiers.last().map_or(tier[0] == 0., |t| t[0] < tier[0]);
                    if !ordered || tier.iter().any(|v| !v.is_finite() || *v < 0.) {
                        return Err(bad());
                    }
                    tiers.push(tier);
                }
                Rule::Heal {
                    curaga,
                    least: int(3)? as u16,
                    tiers,
                }
            }
            _ => return Err(bad()),
        };
        if rows.iter().any(|r| r.id == id) {
            return Err(bad());
        }
        rows.push(Row { id, rule });
    }
    Ok(rows)
}

fn rule(spell: u16) -> Option<&'static Rule> {
    static ROWS: OnceLock<Vec<Row>> = OnceLock::new();
    ROWS.get_or_init(|| parse(SOURCE).expect("content/lsb/spell-power.tsv"))
        .iter()
        .find(|r| r.id == spell)
        .map(|r| &r.rule)
}

const COSTS: &str = include_str!("../content/lsb/elemental-costs.tsv");
/// What a spell costs: its MP, cast time and recast (60 Hz ticks).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cost {
    pub mp: u16,
    pub cast: u16,
    pub recast: u16,
}
fn parse_costs(source: &str) -> Result<Vec<(u16, Cost)>, String> {
    let mut rows: Vec<(u16, Cost)> = Vec::new();
    for line in source
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        let bad = || format!("Invalid spell cost row: {line}");
        let f: Vec<&str> = line.split('\t').collect();
        let [id, _, mp, cast, recast] = f[..] else {
            return Err(bad());
        };
        let number = |v: &str| v.parse::<u32>().ok().filter(|v| *v > 0).ok_or_else(bad);
        let ticks = |v: &str| u16::try_from(number(v)? * 60 / 1000).map_err(|_| bad());
        let id = u16::try_from(number(id)?).map_err(|_| bad())?;
        if rows.last().is_some_and(|r| r.0 >= id) {
            return Err(bad());
        }
        let cost = Cost {
            mp: u16::try_from(number(mp)?).map_err(|_| bad())?,
            cast: ticks(cast)?,
            recast: ticks(recast)?,
        };
        rows.push((id, cost));
    }
    Ok(rows)
}
/// ENGINE-AUTHORED (tester report, 0.142.0-rc14): each Elemental Magic
/// spell's own recast is this share of LandSandBoat's, in percent. The
/// table keeps LandSandBoat's figure.
pub const RECAST_PERCENT: u32 = 120;
/// An Elemental Magic recast (ticks) at [`RECAST_PERCENT`].
pub(crate) fn lengthened(recast: u16) -> u16 {
    (u32::from(recast) * RECAST_PERCENT / 100) as u16
}
/// What the Elemental Magic spell with this retail id costs, its recast at
/// [`RECAST_PERCENT`]; `None` for any other spell (its own catalog has it).
pub fn cost(spell: u16) -> Option<Cost> {
    static ROWS: OnceLock<Vec<(u16, Cost)>> = OnceLock::new();
    ROWS.get_or_init(|| {
        let mut rows = parse_costs(COSTS).expect("content/lsb/elemental-costs.tsv");
        for (_, cost) in &mut rows {
            cost.recast = lengthened(cost.recast);
        }
        rows
    })
    .iter()
    .find(|r| r.0 == spell)
    .map(|r| r.1)
}

/// The table's own recast of this spell, before [`RECAST_PERCENT`]: a save
/// of 0.142.0-rc14 or before may hold a cast paid for with it.
pub fn table_recast(spell: u16) -> Option<u16> {
    static ROWS: OnceLock<Vec<(u16, Cost)>> = OnceLock::new();
    ROWS.get_or_init(|| parse_costs(COSTS).expect("content/lsb/elemental-costs.tsv"))
        .iter()
        .find(|r| r.0 == spell)
        .map(|r| r.1.recast)
        .or_else(|| crate::expansion_magic::table_recast(spell))
}

/// What this spell cost before [`cost`]'s table: a save of that time may
/// still be counting its recast down, and an automaton still pays its MP.
pub fn older_cost(spell: u16) -> Option<Cost> {
    static ROWS: OnceLock<Vec<(u16, Cost)>> = OnceLock::new();
    cost(spell)?;
    ROWS.get_or_init(|| {
        [
            crate::campaign_magic::SOURCE,
            crate::elemental_area_magic::SOURCE,
            crate::complete_magic::SOURCE,
        ]
        .iter()
        .flat_map(|source| source.lines())
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| {
            let f: Vec<&str> = l.split('|').collect();
            let n = |i: usize| f.get(i)?.parse::<u16>().ok();
            let cost = Cost {
                mp: n(5)?,
                cast: n(6)?,
                recast: n(7)?,
            };
            Some((n(2)?, cost))
        })
        .collect()
    })
    .iter()
    .find(|r| r.0 == spell)
    .map(|r| r.1)
}

/// The base damage of the attack spell with this retail id at equal INT or
/// MND; `None` for a spell without a row.
pub fn base(spell: u16) -> Option<u16> {
    match rule(spell)? {
        Rule::Nuke { base, .. } | Rule::Divine { base, .. } => Some(*base as u16),
        Rule::Heal { .. } => None,
    }
}

/// What the attack spell with this retail id deals; `None` for a spell
/// without a row.
pub fn damage(spell: u16, caster: Values, target: Values) -> Option<u16> {
    let difference = |a: Attribute| i32::from(caster.get(a)) - i32::from(target.get(a));
    let total = match rule(spell)? {
        Rule::Nuke { base, percent } => {
            let dint = difference(Attribute::Intelligence);
            base + BANDS
                .iter()
                .zip(percent)
                .map(|((from, width), percent)| (dint - from).clamp(0, *width) * percent / 100)
                .sum::<i32>()
        }
        Rule::Divine {
            base,
            inflection,
            percent,
        } => {
            let dmnd = difference(Attribute::Mind).min(3 * inflection);
            base + if dmnd <= 0 {
                dmnd
            } else {
                dmnd.min(*inflection) * percent / 100 + (dmnd - inflection).max(0) * percent / 200
            }
        }
        Rule::Heal { .. } => return None,
    };
    Some(total.clamp(0, i32::from(u16::MAX)) as u16)
}

/// What the healing spell with this retail id restores; `None` for a spell
/// without a row.
pub fn healing(spell: u16, caster: Values, skill: u16) -> Option<u16> {
    let Rule::Heal {
        curaga,
        least,
        tiers,
    } = rule(spell)?
    else {
        return None;
    };
    let mind = caster.get(Attribute::Mind);
    let vitality = caster.get(Attribute::Vitality);
    let power = f64::from(if *curaga {
        3 * mind + vitality + 3 * (skill / 5)
    } else {
        mind / 2 + vitality / 4 + skill
    });
    let [_, less, divisor, constant] = *tiers.iter().rfind(|t| power >= t[0])?;
    let healed = constant
        + if divisor > 0. {
            (power - less) / divisor
        } else {
            0.
        };
    Some((healed as u16).max(*least))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stats(vitality: u16, intelligence: u16, mind: u16) -> Values {
        let mut v = Values([1; 7]);
        v.0[Attribute::Vitality as usize] = vitality;
        v.0[Attribute::Intelligence as usize] = intelligence;
        v.0[Attribute::Mind as usize] = mind;
        v
    }

    #[test]
    fn stone_follows_int_against_the_target() {
        let stone = |int, foe| damage(159, stats(1, int, 1), stats(1, foe, 1)).unwrap();
        assert_eq!(stone(10, 10), 10);
        assert_eq!(stone(5, 30), 10, "a cleverer foe leaves the base");
        assert_eq!(stone(15, 10), 20);
        assert_eq!(stone(60, 10), 110);
        assert_eq!(stone(90, 10), 140, "the second band gives half");
        assert_eq!(stone(110, 10), 160);
        assert_eq!(stone(400, 10), 160, "nothing past the last band");
    }

    #[test]
    fn divine_magic_follows_mnd_past_its_inflection_point() {
        let banish = |mnd, foe| damage(28, stats(1, 1, mnd), stats(1, 1, foe)).unwrap();
        assert_eq!(banish(20, 20), 14);
        assert_eq!(banish(30, 20), 24);
        assert_eq!(banish(65, 20), 14 + 25 + 10);
        assert_eq!(banish(300, 20), 14 + 25 + 25);
        assert_eq!(banish(10, 20), 4);
        assert_eq!(banish(10, 100), 0);
    }

    #[test]
    fn cure_rises_with_skill_through_its_soft_caps() {
        let cure = |skill| healing(1, stats(8, 1, 10), skill).unwrap();
        assert_eq!(cure(0), 11, "power 7");
        assert_eq!(cure(13), 15, "power 20");
        assert_eq!(cure(33), 30, "power 40, the first soft cap");
        assert_eq!(cure(43), 31);
        assert_eq!(cure(192), 44);
        assert_eq!(cure(193), 45, "power 200");
        assert_eq!(cure(900), 65, "the hard cap");
        assert_eq!(healing(2, stats(8, 1, 10), 0), Some(60), "at least 60");
    }

    #[test]
    fn curaga_uses_the_older_power() {
        let curaga = |mnd, skill| healing(7, stats(20, 1, mnd), skill).unwrap();
        assert_eq!(curaga(10, 0), 60, "the least");
        // 3 x 40 + 20 + 3 x 20 = 200.
        assert_eq!(curaga(40, 100), 90);
        assert!(healing(9, stats(60, 1, 80), 250) > healing(8, stats(60, 1, 80), 250));
    }

    #[test]
    fn more_power_never_heals_less() {
        for id in [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 93, 474, 475] {
            let mut last = 0;
            for skill in 0..900 {
                let now = healing(id, stats(40, 1, 40), skill).unwrap();
                assert!(
                    now + 1 >= last,
                    "spell {id} at skill {skill}: {last} to {now}"
                );
                last = now;
            }
        }
    }

    #[test]
    fn every_damage_and_cure_spell_has_a_row() {
        use crate::spellbook::Spell;
        for spell in Spell::SHARED {
            let id = spell as u16;
            if spell.area_damage() || spell.elemental_attack() || spell.divine_attack() {
                assert!(base(id).is_some(), "{spell:?}");
            }
            if spell.healing() {
                assert!(healing(id, stats(9, 9, 9), 9).is_some(), "{spell:?}");
            }
        }
        assert!(base(56).is_none(), "Slow deals none");
        assert!(healing(159, stats(9, 9, 9), 9).is_none());
    }

    /// A cast saved half way in 0.142.0-rc14, under the table's own recast,
    /// still loads.
    #[test]
    fn a_cast_saved_before_the_longer_recast_still_loads() {
        use crate::spellbook::Spell;
        for spell in [Spell::StoneII, Spell::FireV, Spell::Firaja] {
            let d = if spell.expansion() {
                spell.definition()
            } else {
                crate::campaign_magic::definition(spell)
            };
            let old = table_recast(spell as u16).unwrap();
            assert_eq!(d.recast_ticks, lengthened(old), "{spell:?}");
            assert_eq!(d.paid_cast(10, old - 10), Some(d.casting_ticks));
            assert_eq!(d.paid_cast(10, d.recast_ticks - 10), Some(d.casting_ticks));
            assert_eq!(d.paid_cast(10, old - 11), None);
        }
    }
    #[test]
    fn elemental_spells_cost_what_the_table_says() {
        use crate::spellbook::Spell;
        for (spell, mp, cast, recast) in [
            (Spell::Stone, 4, 30, 144),
            (Spell::StoneII, 16, 90, 432),
            (Spell::StoneIII, 40, 180, 1080),
            (Spell::StoneIV, 88, 300, 2160),
        ] {
            assert_eq!(cost(spell as u16), Some(Cost { mp, cast, recast }));
            let d = crate::campaign_magic::definition(spell);
            assert_eq!((d.mp, d.casting_ticks, d.recast_ticks), (mp, cast, recast));
        }
        // The starter Stone of a character without the campaign magic keeps
        // the client's own figures.
        for spell in Spell::SHARED
            .into_iter()
            .filter(|s| s.elemental_attack() && !s.legacy())
        {
            if let Some(c) = cost(spell as u16) {
                let d = spell.definition();
                assert_eq!(
                    (d.mp, d.casting_ticks, d.recast_ticks),
                    (c.mp, c.cast, c.recast),
                    "{spell:?}"
                );
            }
        }
        assert_eq!(cost(1), None, "Cure's own catalog has its cost");
        assert!(parse_costs("159\tstone").is_err());
        assert!(parse_costs("159\tstone\t0\t500\t2000").is_err());
        assert!(parse_costs("159\ta\t4\t500\t2000\n159\tb\t4\t500\t2000").is_err());
    }

    #[test]
    fn malformed_rows_are_refused() {
        for bad in [
            "nuke\t1\tx\t10",
            "nuke\t1\tx\t10\t-1\t0\t0\t0\t0\t0\t0",
            "cure\t1\tx\t10\t5:0:4:10",
            "curaga\t1\tx\t10\t0:0:10",
            "heal\t1\tx\t10\t0:0:4:10",
            "divine\t1\tx\t1\t1\t1\ndivine\t1\tx\t1\t1\t1",
        ] {
            assert!(parse(bad).is_err(), "{bad}");
        }
    }
}
