//! The spells whose effects `job_kit` keeps: the Scholar's eight storms and
//! Klimaform, Flurry I and II, Haste II, Temper, Enlight and Endark on the
//! caster; Distract, Frazzle and Addle on the engaged target; and Gravity II,
//! which lands Gravity's weight.
//!
//! Powers and durations are LandSandBoat's (`enhancing_spell.lua`,
//! `enfeebling_spell.lua`, `enlight.lua`, `endark.lua` and the effects' own
//! scripts). ENGINE: a storm turns the weather for the caster alone (the
//! engine's companions cast without weather); a companion under Haste II has
//! Haste's fifteen percent; Addle's slower casting, Klimaform's area and
//! Gravity II's extra weight are not modelled; and a mark counts against the
//! player's own attacks and spells.
use super::*;
use crate::{
    expansion_magic as xm,
    gear_mods::Mod,
    job_kit::{Effect, Mark, TICKS},
    spellbook::Spell,
};

/// The storms in the elements' order of `magic_hit`: fire, ice, wind, earth,
/// thunder, water, light, dark.
const STORMS: [(Effect, Spell, Mod); 8] = [
    (Effect::Firestorm, Spell::Firestorm, Mod::Str),
    (Effect::Hailstorm, Spell::Hailstorm, Mod::Int),
    (Effect::Windstorm, Spell::Windstorm, Mod::Agi),
    (Effect::Sandstorm, Spell::Sandstorm, Mod::Vit),
    (Effect::Thunderstorm, Spell::Thunderstorm, Mod::Dex),
    (Effect::Rainstorm, Spell::Rainstorm, Mod::Mnd),
    (Effect::Aurorastorm, Spell::Aurorastorm, Mod::Chr),
    (Effect::Voidstorm, Spell::Voidstorm, Mod::Str),
];

/// The element of the storm the player stands in.
fn storm(s: &State) -> Option<u8> {
    STORMS
        .iter()
        .position(|(e, _, _)| s.job_kit.active(*e))
        .map(|i| i as u8)
}
/// The weather's id for the player: the storm's single weather, or `sky`.
pub(super) fn weather(s: &State, sky: Option<u8>) -> Option<u8> {
    let Some(element) = storm(s) else {
        return sky;
    };
    crate::magic_hit::single_weather(element).or(sky)
}

/// What a caster's effects give as worn gear would.
pub(super) fn bonus(s: &State, m: Mod) -> i32 {
    let up = |e: Effect| i32::from(s.job_kit.power(e).unwrap_or(0));
    let mark = |k: Mark| {
        s.attack_target()
            .and_then(|id| s.job_kit.mark(id, k))
            .map_or(0, |h| i32::from(h.power))
    };
    match m {
        // The spell it replaces and it never add up.
        Mod::Haste => {
            (up(Effect::HasteII) - i32::from(s.real_magic.effects.haste_percent(0))).max(0)
        }
        Mod::Snapshot => up(Effect::Flurry),
        Mod::DoubleAttack => up(Effect::Temper),
        Mod::Accuracy => {
            let lit = s.job_kit.active(Effect::Enlight);
            mark(Mark::Distracted)
                + if lit {
                    i32::from(s.job_rank("enlight_effect"))
                } else {
                    0
                }
        }
        Mod::MagicEvasion => mark(Mark::Addled),
        _ => storm_and_boost(s, m, up),
    }
}
fn storm_and_boost(s: &State, m: Mod, up: impl Fn(Effect) -> i32) -> i32 {
    const STATS: [Mod; 7] = [
        Mod::Str,
        Mod::Dex,
        Mod::Vit,
        Mod::Agi,
        Mod::Int,
        Mod::Mnd,
        Mod::Chr,
    ];
    let Some(i) = STATS.iter().position(|stat| *stat == m) else {
        return 0;
    };
    let storm = if m == Mod::Str && s.job_kit.active(Effect::Voidstorm) {
        // Half, as LandSandBoat's Voidstorm.
        up(Effect::Voidstorm) / 2 + up(Effect::Firestorm)
    } else {
        STORMS
            .iter()
            .find(|(_, spell, stat)| *stat == m && *spell != Spell::Voidstorm)
            .map_or(0, |(e, _, _)| up(*e))
    };
    storm + up(Effect::ATTRIBUTES[i])
}
/// The attributes a companion's Boost spells give it, Strength first.
pub(super) fn attributes(s: &State, actor: u8) -> [u16; 7] {
    Effect::ATTRIBUTES.map(|e| s.job_kit.held(actor, e).map_or(0, |h| h.power))
}
/// How many ticks a kit spell of `seconds` lasts on `actor`: an enhancing one
/// of a Red Mage longer by the merits and job points, and on the caster three
/// times as long under Composure. Set at the cast, for these records hold any
/// time.
pub(super) fn lasting(s: &State, spell: Spell, actor: u8, seconds: u32) -> u32 {
    if xm::row(spell).skill != 34 {
        return seconds * TICKS;
    }
    let longer = if s.career.main() == Some(crate::jobs::Job::RedMage) {
        s.merit("enhancing_magic_duration") + s.job_rank("enhancing_magic_duration")
    } else {
        0
    };
    let ticks = (seconds + u32::from(longer)) * TICKS;
    if actor == 0 && s.support_abilities.composed() {
        ticks + crate::support_abilities::composure_more(ticks)
    } else {
        ticks
    }
}
/// Boost on the party within ten yalms, or Gain on the caster: five, and one
/// more for every ten points of Enhancing Magic past 300, up to 25.
fn boost(s: &mut State, spell: Spell, i: usize, party: bool) -> bool {
    let effect = Effect::ATTRIBUTES[i];
    let skill = s.magic_skill(crate::magic_skills::Skill::Enhancing);
    let power = 5 + (skill.saturating_sub(300) / 10).min(20);
    let center = s.player.position;
    let members = s.career.party().members().map(Some);
    let targets: Vec<_> = std::iter::once(None)
        .chain(members.filter(|_| party))
        .collect();
    let mut changed = false;
    for m in targets {
        let actor = m.map_or(0, |m| m as u8);
        let near = s
            .friendly_position(m)
            .is_some_and(|p| p.distance(center) <= 10.);
        let stronger = s
            .job_kit
            .held(actor, effect)
            .is_some_and(|h| h.power > power);
        if !near || stronger || m.is_some_and(|m| s.party_battle.actor(m).hp == 0) {
            continue;
        }
        let ticks = lasting(s, spell, actor, 300);
        s.job_kit.raise(actor, effect, ticks, power);
        changed = true;
        s.battle.push(
            s.clock.ticks(),
            crate::battle::Kind::SupportMagic { spell, member: m },
        );
    }
    if changed {
        enmity_heal(s, 0, 0);
    }
    changed
}
/// Arise: Raise III, and Reraise III on the one who stands again.
pub(super) fn arise(s: &mut State, cast: crate::real_magic::Cast) -> bool {
    let Some(m) = cast.friend else {
        return false;
    };
    if s.health.hp == 0 || !s.party_battle.raise_complete(s.career.party(), m, 3) {
        return false;
    }
    let level = crate::melee_skills::career_level(s.career);
    let power = crate::complete_magic::strength(Spell::ReraiseIII, level);
    let _ = complete_spells::cm_apply(s, m as u32, Spell::ReraiseIII, power);
    s.battle.push(
        s.clock.ticks(),
        crate::battle::Kind::SupportMagic {
            spell: cast.spell,
            member: Some(m),
        },
    );
    true
}
/// A monster turned to stone neither moves nor acts: the shared stun is held
/// on it for as long as the mark lasts.
pub(super) fn hold_petrified(s: &mut State) {
    for id in s.job_kit.marked(Mark::Petrified) {
        control_ops!(s).apply_duration(id, Spell::Stun, 2);
    }
}
/// The light or dark damage Enlight or Endark adds to a hit.
pub(super) fn strike(s: &State) -> Option<(Spell, u16)> {
    let of = |e, spell| s.job_kit.power(e).map(|power| (spell, power));
    of(Effect::Enlight, Spell::Enlight).or_else(|| of(Effect::Endark, Spell::Endark))
}
/// The magic accuracy against `target`: Frazzle's, and Klimaform's fifteen
/// for a spell of the weather's element.
pub(super) fn accuracy(s: &State, target: u32, native: u16) -> i32 {
    let frazzle = s
        .job_kit
        .mark(target, Mark::Frazzled)
        .map_or(0, |h| i32::from(h.power));
    let sky = s.weather_now().and_then(crate::zone_weather::element);
    let klimaform = s.job_kit.active(Effect::Klimaform)
        && sky.is_some()
        && crate::magic_hit::spell(native).map(|r| r.element) == sky;
    frazzle + if klimaform { 15 } else { 0 }
}

pub(super) fn friendly(state: &mut State, cast: crate::real_magic::Cast) -> bool {
    if state.health.hp == 0 {
        return false;
    }
    let spell = cast.spell;
    if let Some((i, party)) = xm::attribute(spell) {
        return boost(state, spell, i, party);
    }
    let member = cast.friend.filter(|_| spell == Spell::HasteII);
    let skill = |s: &State, k| s.magic_skill(k) / 8 + 12;
    use crate::magic_skills::Skill;
    if let Some(m) = member {
        let near = state
            .friendly_position(Some(m))
            .is_some_and(|p| p.distance(state.player.position) <= crate::party_magic::CAST_RANGE);
        if !near
            || state.party_battle.actor(m).hp == 0
            || !state.real_magic.effects.apply(m as u8, Spell::Haste)
        {
            return false;
        }
    } else {
        let (effect, power) = match spell {
            Spell::Klimaform => (Effect::Klimaform, 1),
            Spell::Flurry => (Effect::Flurry, 15),
            Spell::FlurryII => (Effect::Flurry, 30),
            Spell::HasteII => (Effect::HasteII, 30),
            Spell::Temper => {
                let skill = state.magic_skill(Skill::Enhancing);
                let power = if skill >= 360 { (skill - 300) / 10 } else { 5 };
                (Effect::Temper, power)
            }
            Spell::Enlight => (
                Effect::Enlight,
                skill(state, Skill::Divine) + state.job_rank("enlight_effect"),
            ),
            Spell::Endark => (Effect::Endark, skill(state, Skill::Dark)),
            _ => {
                let Some((effect, _, _)) = STORMS.iter().find(|(_, s, _)| *s == spell) else {
                    return false;
                };
                (*effect, 2 + state.merit("stormsurge"))
            }
        };
        // Less never replaces more.
        if state.job_kit.power(effect).is_some_and(|now| now > power) {
            return false;
        }
        if STORMS.iter().any(|(e, _, _)| *e == effect) {
            for (e, _, _) in STORMS {
                state.job_kit.end(0, e);
            }
        }
        if spell == Spell::HasteII {
            state.real_magic.effects.end(0, Spell::Haste);
        }
        let ticks = lasting(state, spell, 0, 180);
        state.job_kit.raise(0, effect, ticks, power);
    }
    state.battle.push(
        state.clock.ticks(),
        crate::battle::Kind::SupportMagic { spell, member },
    );
    enmity_heal(state, 0, 0);
    true
}

/// Distract, Frazzle, Addle and Gravity II on the engaged target.
pub(super) fn enfeeble(
    state: &mut State,
    spell: Spell,
    round: crate::practice::Round,
    divisor: u16,
) -> (bool, u16) {
    let id = round.opponent.npc_id();
    let landed = std::num::NonZeroU16::new(divisor);
    if spell == Spell::GravityII {
        let applied =
            landed.is_some_and(|d| control_ops!(state).apply(id, Spell::Gravity, d.get()));
        return (applied, crate::control_magic::duration(Spell::Gravity));
    }
    let skill = u32::from(state.magic_skill(crate::magic_skills::Skill::Enfeebling));
    let more = crate::magic_hit::spell(spell as u16).map_or(0, |row| {
        let own = i32::from(state.player_attributes().get(row.stat));
        let its = i32::from(crate::physical::enemy(state, round).stats.get(row.stat));
        ((own - its) / 5).clamp(0, 10) as u32
    });
    let (mark, power, seconds) = match spell {
        Spell::Distract => (Mark::Distracted, (skill / 5).min(25) + more, 120),
        Spell::DistractII => (Mark::Distracted, (skill * 4 / 35).min(40) + more, 120),
        Spell::Frazzle => (Mark::Frazzled, (skill / 5).min(25) + more, 120),
        // ENGINE: thirty seconds, less what the target resists.
        Spell::Break => (Mark::Petrified, 1, 30),
        Spell::FrazzleII => (Mark::Frazzled, (skill * 4 / 35).min(40) + more, 120),
        _ => (Mark::Addled, 20, 180),
    };
    let Some(divisor) = landed else {
        return (false, 0);
    };
    if state
        .job_kit
        .mark(id, mark)
        .is_some_and(|h| u32::from(h.power) > power)
    {
        return (false, 0);
    }
    let ticks = seconds * TICKS / u32::from(divisor.get());
    state.job_kit.set_mark(id, mark, ticks, power as u16);
    (true, ticks as u16)
}
