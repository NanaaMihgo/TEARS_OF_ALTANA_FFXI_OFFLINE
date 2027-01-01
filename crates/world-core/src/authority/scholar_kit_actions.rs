//! How the stratagems, Majesty and Sublimation of `crate::job_kit` change a
//! cast and the player's MP. The rules are LandSandBoat's (`magic_state.cpp`,
//! `battleutils.cpp`, `magic_aoe.lua`), read as a behaviour reference.
use super::*;
use crate::job_kit::{Ability, Effect, TICKS};
use crate::jobs::Job;
use crate::real_magic::Cast;
use crate::scholar::{Arts, BLACK, WHITE};
use crate::spellbook::Spell;

/// White spells Accession spreads (LandSandBoat `spell_list`, its AOE column).
const ACCESSION: [std::ops::RangeInclusive<u16>; 15] = [
    1..=4,
    14..=20,
    43..=55,
    60..=65,
    72..=78,
    84..=84,
    99..=106,
    108..=111,
    113..=119,
    136..=138,
    143..=143,
    477..=478,
    495..=495,
    504..=504,
    308..=309,
];
/// Black spells Manifestation spreads: those the engine puts on one enemy at
/// a time through the shared enfeebling path.
const MANIFESTATION: [u16; 12] = [216, 220, 221, 230, 231, 245, 247, 252, 253, 254, 258, 259];
const DISPEL: u16 = 260;
/// How far from the target the spread reaches, in metres.
const SPREAD: f32 = 10.;

fn accession(native: u16) -> bool {
    ACCESSION.iter().any(|r| r.contains(&native))
}
fn manifestation(native: u16) -> bool {
    MANIFESTATION.contains(&native) || native == DISPEL
}
/// The effect that spreads this spell over the party or the enemies now.
fn spread(s: &State, native: u16) -> Option<Effect> {
    let kit = &s.job_kit;
    if accession(native) && kit.active(Effect::Accession) {
        Some(Effect::Accession)
    } else if manifestation(native) && kit.active(Effect::Manifestation) {
        Some(Effect::Manifestation)
    } else {
        None
    }
}
/// Whether an enfeebling cast reaches the enemies round its target.
pub(super) fn manifested(s: &State, native: u16) -> bool {
    spread(s, native) == Some(Effect::Manifestation)
}

/// Why the grimoire does not allow `spell` now: some of a Scholar's spells
/// need the Addendum of their Arts. A spell the other job casts itself
/// needs none.
pub(super) fn addendum_blocker(s: &State, spell: Spell) -> Option<&'static str> {
    if !s.scholar_available || crate::melee_skills::job_level(s.career, Job::Scholar) == 0 {
        return None;
    }
    let (effect, words) = match spell as u16 {
        13..=20 | 135 | 140..=143 => (Effect::AddendumWhite, "Requires Addendum: White"),
        147 | 148 | 152 | 153 | 157 | 158 | 162 | 163 | 167 | 168 | 172 | 173 | 253 | 255 | 259
        | 260 => (Effect::AddendumBlack, "Requires Addendum: Black"),
        _ => return None,
    };
    if s.job_kit.active(effect) || s.job_kit.active(Effect::Enlightenment) {
        return None;
    }
    // Another job of the two that has the spell itself needs no Addendum.
    let own = [s.career.main(), s.career.support().selected()]
        .into_iter()
        .flatten()
        .filter(|job| *job != Job::Scholar)
        .any(|job| {
            let level = crate::melee_skills::job_level(s.career, job);
            level > 0 && s.real_magic.definition(spell).eligible(job, level)
        });
    (!own).then_some(words)
}
/// Twice the MP for a spread spell: whether there is enough.
pub(super) fn spread_mp_blocker(s: &State, spell: Spell) -> Option<&'static str> {
    let native = spell as u16;
    if spread(s, native).is_none() || s.career.manafont_remaining() > 0 {
        return None;
    }
    let cost = u32::from(s.real_magic.definition(spell).mp)
        * u32::from(cost_percent(s, native).unwrap_or(100))
        / 100;
    (u32::from(s.magic.mana) < cost).then_some("Not enough MP")
}
/// The cost percent of a spread spell: double, whatever the Arts; Penury and
/// Parsimony still halve it.
pub(super) fn cost_percent(s: &State, native: u16) -> Option<u16> {
    use crate::scholar::Stratagem;
    spread(s, native)?;
    let halved = match s.scholar_state.armed() {
        Some(Stratagem::Penury) => WHITE.contains(&native),
        Some(Stratagem::Parsimony) => BLACK.contains(&native),
        _ => false,
    };
    Some(if halved { 100 } else { 200 })
}
fn school(native: u16) -> Option<Arts> {
    if WHITE.contains(&native) {
        Some(Arts::Light)
    } else if BLACK.contains(&native) {
        Some(Arts::Dark)
    } else {
        None
    }
}
fn quick(s: &State, native: u16) -> bool {
    match school(native) {
        Some(Arts::Light) => s.job_kit.active(Effect::Celerity),
        Some(Arts::Dark) => s.job_kit.active(Effect::Alacrity),
        None => false,
    }
}
/// What worn gear adds to Celerity and Alacrity, in percent, for a spell of
/// the weather's element.
pub(super) fn quick_gear(s: &State, native: u16) -> u16 {
    let element = crate::magic_hit::spell(native).map(|r| r.element);
    let here = s.weather_now().and_then(crate::zone_weather::element);
    if element.is_none() || element != here {
        return 0;
    }
    s.gear(crate::gear_mods::Mod::QuickStratagem).clamp(0, 40) as u16
}
/// The cast time percent with Celerity or Alacrity: half, less the gear's.
pub(super) fn cast_percent(s: &State, native: u16, percent: u16) -> u16 {
    if quick(s, native) {
        (percent * (50 - quick_gear(s, native)) / 100).max(1)
    } else {
        percent
    }
}
/// What the merit stratagems give the spell being cast: its accuracy, and
/// the enmity it does not draw.
pub(super) fn cast_bonus(s: &State, m: crate::gear_mods::Mod) -> i32 {
    use crate::gear_mods::Mod;
    let power = |e: Effect| i32::from(s.job_kit.power(e).unwrap_or(0));
    match m {
        Mod::Int | Mod::Mnd => power(Effect::Enlightenment),
        Mod::Enmity | Mod::MagicAccuracy => {
            let arts = s.real_magic.cast().and_then(|c| school(c.spell as u16));
            match (m, arts) {
                (Mod::Enmity, Some(Arts::Light)) => -power(Effect::Tranquility),
                (Mod::Enmity, Some(Arts::Dark)) => -power(Effect::Equanimity),
                (_, Some(Arts::Light)) => power(Effect::Altruism),
                (_, Some(Arts::Dark)) => power(Effect::Focalization),
                _ => 0,
            }
        }
        _ => 0,
    }
}
/// The cast landed on its own target: with Accession or Majesty it reaches
/// the rest of the party round that target too.
pub(super) fn spread_friendly(s: &mut State, cast: Cast, hit: bool) -> Result<bool, String> {
    let native = cast.spell as u16;
    // Majesty: the Cure and the Protect families.
    let majesty = s.job_kit.active(Effect::Majesty) && matches!(native, 1..=6 | 43..=47);
    if !cast.friendly() || !(majesty || spread(s, native) == Some(Effect::Accession)) {
        return Ok(hit);
    }
    let Some(centre) = s.friendly_position(cast.friend) else {
        return Ok(hit);
    };
    let mut any = hit;
    let others: Vec<_> = std::iter::once(None)
        .chain(s.career.party().members().map(Some))
        .filter(|m| *m != cast.friend)
        .collect();
    for friend in others {
        let hp = friend.map_or(s.health.hp, |m| s.party_battle.actor(m).hp);
        let near = s
            .friendly_position(friend)
            .is_some_and(|p| p.distance(centre) <= SPREAD);
        if hp == 0 || !near {
            continue;
        }
        let one = Cast { friend, ..cast };
        any |= if cast.spell.expansion() {
            // The expansion spells are the caster's own; a storm is not.
            false
        } else if crate::complete_magic::contains(cast.spell) {
            complete_spells::resolve(s, one)?
        } else {
            apply_party_spell(s, one)
        };
    }
    Ok(any)
}
/// A finished cast: its recast by Celerity, Alacrity, Accession and Majesty,
/// and the stratagems it spends.
pub(super) fn finished(s: &mut State, spell: Spell) -> Result<(), String> {
    let native = spell as u16;
    let full = u32::from(s.real_magic.definition(spell).recast_ticks);
    let mut left = s.recast_after(full);
    if spread(s, native).is_some() {
        // ENGINE: a save holds no more than the spell's own recast.
        left = (left * 2).min(full);
    }
    if quick(s, native) {
        left = left * 60 / 100;
        left = left * u32::from(100 - quick_gear(s, native)) / 100;
    }
    let white = school(native) == Some(Arts::Light);
    if white && s.job_kit.active(Effect::Majesty) {
        left = left * 75 / 100;
    }
    super::spell_recast_actions::start(s, spell, left)?;
    let spread = spread(s, native);
    let spent: &[Effect] = match school(native) {
        Some(Arts::Light) => &[
            Effect::Celerity,
            Effect::Enlightenment,
            Effect::Altruism,
            Effect::Tranquility,
        ],
        Some(Arts::Dark) => &[
            Effect::Alacrity,
            Effect::Enlightenment,
            Effect::Focalization,
            Effect::Equanimity,
        ],
        None => &[],
    };
    for e in spent.iter().copied().chain(spread) {
        s.job_kit.end(0, e);
    }
    Ok(())
}
/// The Arts changed: what belonged to the others ends.
pub(super) fn arts_changed(s: &mut State) {
    let gone = match s.scholar_state.arts() {
        Some(Arts::Light) => Arts::Dark,
        Some(Arts::Dark) => Arts::Light,
        None => return,
    };
    for a in Ability::ALL {
        if a.stratagem() == Some(gone) {
            if let Some((e, _)) = a.effect() {
                s.job_kit.end(0, e);
            }
        }
    }
}

/// Sublimation used: start storing, or take back what is stored.
pub(super) fn sublimate(s: &mut State) -> u16 {
    let stored = s
        .job_kit
        .end(0, Effect::SublimationComplete)
        .or_else(|| s.job_kit.end(0, Effect::Sublimation));
    let Some(stored) = stored else {
        s.real_magic.effects.end(0, Spell::Refresh);
        s.job_kit.raise(0, Effect::Sublimation, 7200 * TICKS, 0);
        return 0;
    };
    let before = s.magic.mana;
    s.magic.mana = before
        .saturating_add(stored)
        .min(s.resource_caps().mp)
        .max(before);
    s.magic.mana - before
}
/// Sublimation's own clock: every three seconds two HP go and the level's MP
/// is stored (one more of each for each point of the gear's bonus), until half the maximum HP is stored or HP falls to half.
pub(super) fn tick_sublimation(s: &mut State) {
    let Some(h) = s.job_kit.held(0, Effect::Sublimation) else {
        return;
    };
    s.real_magic.effects.end(0, Spell::Refresh);
    if h.left % (3 * TICKS) != 0 || s.health.hp == 0 {
        return;
    }
    let cap = s.resource_caps().hp;
    let level = crate::melee_skills::job_level(s.career, crate::jobs::Job::Scholar);
    let low = |hp: u16| u32::from(hp) * 100 < 51 * u32::from(cap);
    let limit = cap / 2 + s.merit("max_sublimation") + 3 * s.job_rank("sublimation_effect");
    let more = s.gear(crate::gear_mods::Mod::Sublimation).clamp(0, 20) as u16;
    let stored = h.power + u16::from(level.saturating_sub(15) / 10) + more;
    let mut done = low(s.health.hp);
    if !done {
        let hurt = s.party_battle.absorption.absorb(0, 2 + more);
        s.health.hp = s.health.hp.saturating_sub(hurt).max(1);
        if let Some(r) = s.practice.as_mut() {
            r.player_hp = s.health.hp;
        }
        done = low(s.health.hp);
    }
    if done || stored > limit {
        s.job_kit.end(0, Effect::Sublimation);
        s.job_kit.raise(
            0,
            Effect::SublimationComplete,
            7200 * TICKS,
            stored.min(limit),
        );
    } else {
        s.job_kit.set_power(0, Effect::Sublimation, stored);
    }
}
