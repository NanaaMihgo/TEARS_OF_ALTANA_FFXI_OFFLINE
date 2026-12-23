//! Immutable pre-cap-increase spell batch. Client-derived metadata is separate
//! from explicitly authored potency and offline supplier prices.
use crate::{
    jobs::{Career, SpellId},
    spellbook::{Definition, Effect, Scroll, Spell, TimingSource},
};
pub const SOURCE: &str = include_str!("../content/campaign/magic75.txt");
pub const EXTENSION_SIZE: usize = 96;
pub struct Entry {
    pub key: &'static str,
    pub definition: Definition,
    pub potency: u16,
    pub buy: u32,
}
pub fn catalog() -> &'static [Entry] {
    static DATA: std::sync::OnceLock<Vec<Entry>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| parse().expect("immutable magic75 catalog"))
}
fn parse() -> Result<Vec<Entry>, String> {
    parse_source(SOURCE, &Spell::SUPPORTED)
}
pub(crate) fn parse_source(source: &'static str, spells: &[Spell]) -> Result<Vec<Entry>, String> {
    let mut rows = Vec::new();
    for line in source
        .lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty())
    {
        let f: Vec<_> = line.split('|').collect();
        if !matches!(f.len(), 12 | 13) || f[1] != "1" {
            return Err("Invalid magic catalog row".into());
        }
        let n = |i: usize| {
            f[i].parse::<u16>()
                .map_err(|_| "Invalid magic number".to_string())
        };
        let spell = Spell::decode(n(2)?)?;
        let scroll = Scroll::decode(u32::from(n(3)?))?;
        // The row's older figures stay in the text, whose fingerprint saves
        // carry; Elemental Magic has today's.
        let row = crate::spell_power::Cost {
            mp: n(5)?,
            cast: n(6)?,
            recast: n(7)?,
        };
        let cost = crate::spell_power::cost(spell as u16).unwrap_or(row);
        let levels: Vec<_> = f[8]
            .split(',')
            .map(|v| {
                v.parse::<u8>()
                    .map_err(|_| "Invalid magic level".to_string())
            })
            .collect::<Result<_, _>>()?;
        let effect = match f[9] {
            "Enfeeble" => Effect::Enfeeble,
            "AbsorbHp" => Effect::AbsorbHp,
            "AbsorbMp" => Effect::AbsorbMp,
            "Defense" => Effect::Defense,
            "MagicDefense" => Effect::MagicDefense,
            "Regeneration" => Effect::Regeneration,
            "Refresh" => Effect::Refresh,
            "AttackSpeed" => Effect::AttackSpeed,
            "Blink" => Effect::Blink,
            "Aquaveil" => Effect::Aquaveil,
            "Enspell" => Effect::Enspell,
            "RestoreHp" => Effect::RestoreHp,
            "RestorePartyHp" => Effect::RestorePartyHp,
            "Raise" => Effect::Raise,
            "EarthDamage" => Effect::EarthDamage,
            "FireDamage" => Effect::FireDamage,
            "IceDamage" => Effect::IceDamage,
            "WindDamage" => Effect::WindDamage,
            "LightningDamage" => Effect::LightningDamage,
            "WaterDamage" => Effect::WaterDamage,
            "LightDamage" => Effect::LightDamage,
            "RemovePetrify" => Effect::RemovePetrify,
            "RemoveVirus" => Effect::RemoveVirus,
            "RemoveCurse" => Effect::RemoveCurse,
            "Esuna" => Effect::Esuna,
            "Sacrifice" => Effect::Sacrifice,
            "Erase" => Effect::Erase,
            _ => return Err("Unknown magic effect".into()),
        };
        let entry = Entry {
            key: f[0],
            definition: Definition {
                spell,
                scroll,
                label: f[4],
                mp: cost.mp,
                casting_ticks: cost.cast,
                recast_ticks: cost.recast,
                initial_job_levels: levels.try_into().map_err(|_| "Expected six magic levels")?,
                // No roster-only job may cast a frozen campaign spell until its own
                // eligibility is authored; the parser never widens these rows.
                roster_job_levels: [0; crate::jobs::ROSTER_EXTRA],
                effect,
                timing_source: if f.get(12) == Some(&"windower-resource") {
                    TimingSource::WindowerResource
                } else {
                    TimingSource::OwnedClient
                },
            },
            potency: n(10)?,
            buy: u32::from(n(11)?),
        };
        let d = &entry.definition;
        if (f.len() == 13 && f[12] != "windower-resource")
            || scroll.spell() != spell
            || d.casting_ticks == 0
            || d.recast_ticks == 0
            || d.recast_ticks < d.casting_ticks && !crate::complete_magic::travel(spell)
            || d.mp == 0
            || entry.potency == 0
            || entry.buy == 0
                && !matches!(spell, Spell::DiaIII | Spell::SlowII | Spell::ParalyzeII)
                && !crate::complete_magic::merit(spell)
            || d.initial_job_levels.iter().any(|l| *l > 75)
            || d.roster_job_levels.iter().any(|l| *l > 75)
            || d.roster_job_levels == [0; crate::jobs::ROSTER_EXTRA]
                && d.initial_job_levels == [0; 6]
            || d.initial_job_levels == [0; 6]
            || rows
                .iter()
                .any(|r: &Entry| r.definition.spell == spell || r.key == entry.key)
        {
            return Err("Invalid magic identity/eligibility/timing".into());
        }
        rows.push(entry);
    }
    if rows.len() != spells.len()
        || spells
            .iter()
            .any(|s| !rows.iter().any(|r| r.definition.spell == *s))
    {
        return Err("Missing required magic definition".into());
    }
    Ok(rows)
}
pub fn entry(spell: Spell) -> &'static Entry {
    if spell.expansion() {
        return crate::expansion_magic::entry(spell);
    }
    if crate::complete_magic::contains(spell) {
        return crate::complete_magic::entry(spell);
    }
    if spell.elemental_area() {
        return crate::elemental_area_magic::entry(spell);
    }
    if spell == Spell::Holy {
        return crate::additional_magic::holy_entry();
    }
    if spell == Spell::Cursna {
        return crate::additional_magic::cursna_entry();
    }
    if matches!(
        spell,
        Spell::Banish | Spell::BanishII | Spell::BanishIII | Spell::Banishga | Spell::BanishgaII
    ) {
        return crate::additional_magic::banish_entry(spell);
    }
    catalog()
        .iter()
        .find(|r| r.definition.spell == spell)
        .expect("complete magic catalog")
}
pub fn definition(spell: Spell) -> &'static Definition {
    &entry(spell).definition
}
pub fn identity() -> u64 {
    crate::area::fingerprint(&[
        b"own-campaign-magic75-v2:60hz:paid-start:self-cures:single-enemy:authored-potency;incoming-interrupt;level-tier-resistance-keyed-by-saved-world-tick-spell-target".as_slice(),
        SOURCE.as_bytes(),
    ].concat())
}
pub(crate) fn legacy_identity() -> u64 {
    crate::area::fingerprint(&[
        b"own-campaign-magic75-v1:60hz:paid-start:self-cures:single-enemy:authored-potency;incoming-interrupt;no-skill-resistance-formula".as_slice(),
        SOURCE.as_bytes(),
    ].concat())
}
/// Deterministic resistance roll keyed by durable simulation time and the
/// spell/target pair, so Continue reproduces the same resolved cast policy.
pub fn resistance_divisor(
    tick: u64,
    spell: Spell,
    target: u32,
    caster_level: u8,
    target_level: u8,
) -> u8 {
    resistance_divisor_with_bonus(tick, spell, target, caster_level, target_level, 0)
}
/// Enspell II resistance reduction adds an authored threshold bonus for the
/// matching element. Spell and target remain part of the deterministic roll.
pub fn resistance_divisor_with_bonus(
    tick: u64,
    spell: Spell,
    target: u32,
    caster_level: u8,
    target_level: u8,
    threshold_bonus: u8,
) -> u8 {
    resistance_divisor_with_adjustment(
        tick,
        spell,
        target,
        caster_level,
        target_level,
        i16::from(threshold_bonus),
    )
}
/// Resolve elemental resistance with a target-specific authored threshold
/// adjustment. Positive values favor resistance; negative values favor hits.
pub fn resistance_divisor_with_adjustment(
    tick: u64,
    spell: Spell,
    target: u32,
    caster_level: u8,
    target_level: u8,
    threshold_adjustment: i16,
) -> u8 {
    let mut key = b"magic75-resist-roll-v1".to_vec();
    key.extend(tick.to_le_bytes());
    key.extend((spell as u16).to_le_bytes());
    key.extend(target.to_le_bytes());
    let roll = (crate::area::fingerprint(&key) % 100) as u8;
    let threshold = i16::from(crate::control_magic::resist_threshold(
        caster_level,
        target_level,
    ));
    let threshold = (threshold + threshold_adjustment).clamp(0, 95) as u8;
    crate::control_magic::resist_divisor(roll, threshold)
}
pub fn elemental_resistance_adjustment(target_actor: u32, spell: Spell) -> i16 {
    let element = match spell.definition().effect {
        Effect::EarthDamage => crate::enemies::Element::Earth,
        Effect::FireDamage => crate::enemies::Element::Fire,
        Effect::IceDamage => crate::enemies::Element::Ice,
        Effect::WindDamage => crate::enemies::Element::Wind,
        Effect::LightningDamage => crate::enemies::Element::Lightning,
        Effect::WaterDamage => crate::enemies::Element::Water,
        Effect::LightDamage => crate::enemies::Element::Light,
        Effect::Enspell => match spell {
            Spell::Enfire | Spell::EnfireII => crate::enemies::Element::Fire,
            Spell::Enblizzard | Spell::EnblizzardII => crate::enemies::Element::Ice,
            Spell::Enaero | Spell::EnaeroII => crate::enemies::Element::Wind,
            Spell::Enstone | Spell::EnstoneII => crate::enemies::Element::Earth,
            Spell::Enthunder | Spell::EnthunderII => crate::enemies::Element::Lightning,
            Spell::Enwater | Spell::EnwaterII => crate::enemies::Element::Water,
            _ => return 0,
        },
        _ => return 0,
    };
    crate::enemies::builtin()
        .ok()
        .and_then(|catalog| catalog.actor(target_actor).ok())
        .map_or(0, |enemy| i16::from(enemy.resistance_adjustment(element)))
}
pub fn eligible(career: Career, spell: Spell, support: bool) -> bool {
    let Ok(rules) = crate::job_content::rules_for(career) else {
        return false;
    };
    let d = definition(spell);
    career.main().is_some_and(|j| {
        career
            .progress(j, rules)
            .is_ok_and(|p| d.eligible(j, p.level))
    }) || support
        && career
            .support_level_for_selected(rules)
            .is_ok_and(|s| s.is_some_and(|(j, l)| d.eligible(j, l)))
}
pub fn knows(known: u128, career: Career, spell: Spell) -> bool {
    if spell.legacy() {
        career.knows(SpellId::new(spell as u16).unwrap())
    } else {
        known & (1u128 << spell.index()) != 0
    }
}
pub fn effect_label(effect: Effect) -> &'static str {
    match effect {
        Effect::Absorption => "Absorbs incoming damage (self only)",
        Effect::RemoveParalyze => "Removes paralysis",
        Effect::RemoveSilence => "Removes silence",
        Effect::RemovePoison => "Removes poison",
        Effect::RemoveBlind => "Removes blindness",
        Effect::RemovePetrify => "Removes petrification",
        Effect::RemoveVirus => "Removes virus",
        Effect::RemoveCurse => "Removes combat curse",
        Effect::Esuna => "Removes the caster's shared ailment from nearby party members",
        Effect::Sacrifice => "Transfers supported ailments from a party member to the caster",
        Effect::Erase => "Removes one supported ailment from the selected party member",
        Effect::Enfeeble => "Enfeebles hostile targets",
        Effect::AbsorbHp => "Absorbs hostile HP",
        Effect::AbsorbMp => "Absorbs hostile MP",
        Effect::Defense => "Enhances physical defense",
        Effect::MagicDefense => "Reduces magical damage",
        Effect::Regeneration => "Gradually restores HP",
        Effect::Refresh => "Gradually restores MP",
        Effect::RestoreHp => "Restores own HP",
        Effect::RestorePartyHp => "Restores nearby party HP",
        Effect::Raise => "Revives a fallen companion",
        Effect::EarthDamage => "Earth damage",
        Effect::FireDamage => "Fire damage",
        Effect::IceDamage => "Ice damage",
        Effect::WindDamage => "Wind damage",
        Effect::LightningDamage => "Lightning damage",
        Effect::WaterDamage => "Water damage",
        Effect::LightDamage => "Light damage",
        Effect::AttackSpeed => "Reduces attack delay",
        Effect::Blink => "Creates shadow images that absorb incoming melee attacks",
        Effect::Aquaveil => "Reduces the chance that incoming melee damage interrupts a spell",
        Effect::Enspell => "Adds authored elemental damage to landed melee hits",
    }
}
pub fn validate_sources(shops: &[&crate::area_shop::Definition]) -> Result<bool, String> {
    if !shops.iter().any(|s| {
        s.offers()
            .iter()
            .any(|o| o.item.real_scroll().is_some_and(|s| !s.spell().legacy()))
    }) {
        return Ok(false);
    }
    for e in catalog() {
        if !shops.iter().any(|s| {
            s.offer(e.definition.scroll.item())
                .is_some_and(|o| o.buy > 0)
        }) {
            return Err(format!(
                "Missing ordinary scroll acquisition: {}",
                e.definition.label
            ));
        }
    }
    Ok(true)
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::jobs::Job;
    #[test]
    fn complete_batch_preserves_legacy_and_excludes_post75() {
        assert_eq!(parse().unwrap().len(), 29);
        assert_ne!(identity(), 0);
        let stone = definition(Spell::Stone);
        assert_eq!(
            (stone.mp, stone.casting_ticks, stone.recast_ticks),
            (4, 30, 144)
        );
        assert_eq!(
            (
                Spell::Stone.definition().mp,
                Spell::Stone.definition().casting_ticks,
                Spell::Stone.definition().recast_ticks
            ),
            (4, 30, 120)
        );
        assert_eq!(
            definition(Spell::CureV).required_level(Job::WhiteMage),
            Some(61)
        );
        assert_eq!(definition(Spell::CureV).required_level(Job::RedMage), None);
        assert_eq!(
            definition(Spell::ThunderIV).required_level(Job::BlackMage),
            Some(75)
        );
        // Cure VI (6) and Fire V (148) are the level 76-99 tiers now
        // (expansion_magic), outside this batch.
        assert!(!crate::complete_magic::contains(Spell::CureVI));
        assert!(Spell::FireV.expansion() && Spell::decode(505).is_err());
    }
    #[test]
    fn elemental_resistance_uses_stable_saved_clock_spell_target_key() {
        let a = resistance_divisor(12_345, Spell::Fire, 0x0106_4007, 50, 50);
        assert_eq!(
            a,
            resistance_divisor(12_345, Spell::Fire, 0x0106_4007, 50, 50)
        );
        let distinct = |rolls: Vec<u8>| rolls.iter().any(|tier| *tier != rolls[0]);
        assert!(distinct(
            (12_345..12_445)
                .map(|tick| resistance_divisor(tick, Spell::Fire, 0x0106_4007, 50, 50))
                .collect()
        ));
        assert!(distinct(
            (0..100)
                .map(|target| resistance_divisor(12_345, Spell::Fire, target, 50, 50))
                .collect()
        ));
        assert!(matches!(a, 0 | 1 | 2 | 4));
        assert_eq!(resistance_divisor(1, Spell::Fire, 1, 75, 1), 1);
    }
    #[test]
    fn enemy_affinities_modify_damage_spell_and_enspell_resistance_rolls() {
        let actor = 0x010650bd; // Authored Ash Bomb encounter binding.
        assert_eq!(elemental_resistance_adjustment(actor, Spell::Fire), 15);
        assert_eq!(elemental_resistance_adjustment(actor, Spell::Water), -15);
        assert_eq!(elemental_resistance_adjustment(actor, Spell::Enfire), 15);
        assert_eq!(
            elemental_resistance_adjustment(actor, Spell::EnwaterII),
            -15
        );
        assert_eq!(elemental_resistance_adjustment(actor, Spell::Cure), 0);

        let score = |divisor| match divisor {
            0 => 0,
            1 => 4,
            2 => 2,
            4 => 1,
            _ => unreachable!(),
        };
        let (mut fire_default, mut fire_affinity, mut water_default, mut water_affinity) =
            (0, 0, 0, 0);
        let mut fire_changed = false;
        let mut water_changed = false;
        for tick in 0..1000 {
            let fire = resistance_divisor(tick, Spell::Fire, actor, 10, 18);
            let fire_resistant = resistance_divisor_with_adjustment(
                tick,
                Spell::Fire,
                actor,
                10,
                18,
                elemental_resistance_adjustment(actor, Spell::Fire),
            );
            let water = resistance_divisor(tick, Spell::Water, actor, 10, 18);
            let water_weak = resistance_divisor_with_adjustment(
                tick,
                Spell::Water,
                actor,
                10,
                18,
                elemental_resistance_adjustment(actor, Spell::Water),
            );
            assert!(score(fire_resistant) >= score(fire));
            assert!(score(water_weak) <= score(water));
            fire_changed |= fire_resistant != fire;
            water_changed |= water_weak != water;
            fire_default += score(fire);
            fire_affinity += score(fire_resistant);
            water_default += score(water);
            water_affinity += score(water_weak);
        }
        assert!(fire_changed && fire_affinity > fire_default);
        assert!(water_changed && water_affinity < water_default);
    }
    #[test]
    fn enspell_ii_resistance_bonus_never_worsens_the_matching_element_tier() {
        let tiers = |bonus| {
            (0..100)
                .map(|tick| {
                    resistance_divisor_with_bonus(tick, Spell::WaterIII, 0x0106_4007, 50, 55, bonus)
                })
                .collect::<Vec<_>>()
        };
        let ordinary = tiers(0);
        let weakened = tiers(crate::control_magic::ENSPELL_II_RESISTANCE_BONUS);
        let strength = |tier| match tier {
            1 => 3,
            2 => 2,
            4 => 1,
            0 => 0,
            _ => unreachable!(),
        };
        assert!(ordinary
            .iter()
            .zip(&weakened)
            .all(|(before, after)| { strength(*after) >= strength(*before) }));
        assert!(ordinary
            .iter()
            .zip(&weakened)
            .any(|(before, after)| before != after));
        assert_eq!(
            ordinary[0],
            resistance_divisor(0, Spell::WaterIII, 0x0106_4007, 50, 55)
        );
    }
}
