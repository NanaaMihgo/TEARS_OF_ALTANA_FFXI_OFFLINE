//! What the level 76 to 99 abilities of `crate::job_kit`, Battuta and Blue
//! Magic's Convergence and monster correlation do. The rules are
//! LandSandBoat's, read as a behaviour reference; ENGINE marks what it lacks.
use super::*;
use crate::gear_mods::Mod;
use crate::job_kit::{perpetuated, Effect, Mark, LONGEST};
use crate::magic_skills::Skill;
use crate::real_magic::Cast;
use crate::spellbook::Spell;

/// The most hits Impetus counts.
const IMPETUS: u16 = 50;
/// The most Restraint adds, in hundredths of a percent.
const RESTRAINT: u16 = 3000;
/// The TP Hagakure keeps after a weapon skill, and what it adds to it.
const KEPT_TP: u16 = 400;
const MORE_TP: u16 = 1000;
/// The chance of Double Shot and Triple Shot in percent.
const SHOT_CHANCE: u16 = 40;

/// What the running effects add to the modifiers worn gear has.
pub(super) fn bonus(s: &State, m: Mod) -> i32 {
    let kit = &s.job_kit;
    let hits = kit.power(Effect::Impetus).unwrap_or(0);
    match m {
        Mod::Attack if hits > 0 => {
            let most = if hits == IMPETUS {
                2 * s.job_rank("impetus_effect")
            } else {
                0
            };
            i32::from(2 * hits + most)
        }
        Mod::Critical => hits.into(),
        // Mana Wall takes half of any damage (in hundredths of a percent).
        Mod::DamageTaken if kit.active(Effect::ManaWall) => -5000,
        Mod::MagicAccuracy if kit.active(Effect::Saboteur) => {
            let own = s
                .real_magic
                .cast()
                .is_some_and(|c| Skill::of(c.spell as u16) == Some(Skill::Enfeebling));
            i32::from(own) * i32::from(2 * s.job_rank("saboteur_effect"))
        }
        _ => 0,
    }
}

/// The swings of one melee round, landed or not: Impetus counts the hits and
/// starts again at a miss; Restraint grows by the round.
pub(super) fn swung(s: &mut State, swings: &[bool]) {
    if swings.is_empty() {
        return;
    }
    if let Some(mut hits) = s.job_kit.power(Effect::Impetus) {
        for landed in swings {
            hits = if *landed { (hits + 1).min(IMPETUS) } else { 0 };
        }
        s.job_kit.set_power(0, Effect::Impetus, hits);
    }
    if let Some(power) = s.job_kit.power(Effect::Restraint) {
        // LandSandBoat's three parts of the delay in 19,250 a round: about
        // 1.3 percent with a great axe.
        let more = u32::from(s.strike_delay()) * 26 / 100;
        let more = more * (100 + 2 * u32::from(s.job_rank("restraint_effect"))) / 100;
        let power = (u32::from(power) + more).min(RESTRAINT.into()) as u16;
        s.job_kit.set_power(0, Effect::Restraint, power);
    }
}
/// Restraint on the weapon skill going off now. ENGINE: it raises the
/// skill's base damage, as Consume Mana does.
pub(super) fn restraint(s: &State, f: &mut crate::physical::Fighter) {
    let more = u32::from(s.job_kit.power(Effect::Restraint).unwrap_or(0));
    f.damage = (u32::from(f.damage) * (10_000 + more) / 10_000).min(u16::MAX.into()) as u16;
}
/// Hagakure spent on the weapon skill just paid for: some TP stays, and the
/// skill counts as having that much more.
pub(super) fn hagakure(s: &mut State) -> u16 {
    if s.job_kit.end(0, Effect::Hagakure).is_none() {
        return 0;
    }
    let left = s.tactical.amount();
    if left < KEPT_TP {
        s.tactical.weapon_skill_return(KEPT_TP - left);
    }
    MORE_TP + 10 * s.job_rank("hagakure_effect")
}

/// The shots Double Shot or Triple Shot adds to one that landed: each uses a
/// further unit of ammunition.
pub(super) fn more_shots(s: &mut State, shot: crate::ranged_gear::Shot) -> u16 {
    let overkill = crate::post75_abilities::Ability::Overkill;
    if s.post75_abilities.active(overkill) {
        // A second shot always, a third at times.
        let third = s.tactical.skills.roll(overkill.definition().power as u8);
        let Some(item) = shot.consume else {
            return 0;
        };
        return (0..1 + u16::from(third))
            .take_while(|_| s.inventory.count(item) > 0 && s.inventory.pay_projectile(item).is_ok())
            .count() as u16;
    }
    let (most, key) = if s.job_kit.active(Effect::TripleShot) {
        (2, "triple_shot_effect")
    } else if s.job_kit.active(Effect::DoubleShot) {
        (1, "double_shot_effect")
    } else {
        return 0;
    };
    let chance = (SHOT_CHANCE + s.job_rank(key)).min(100) as u8;
    let Some(item) = shot.consume.filter(|_| s.tactical.skills.roll(chance)) else {
        return 0;
    };
    (0..most)
        .take_while(|_| s.inventory.count(item) > 0 && s.inventory.pay_projectile(item).is_ok())
        .count() as u16
}

/// A hit on the player: what Mana Wall has still to take from the MP.
pub(super) fn struck(s: &mut State, damage: u16) {
    if let Some(owed) = s.job_kit.power(Effect::ManaWall) {
        let owed = owed.saturating_add(damage);
        s.job_kit.set_power(0, Effect::ManaWall, owed);
    }
}
/// Mana Wall turns the damage just taken into MP spent, and ends without MP.
/// ENGINE: it does so on the next tick, so a hit greater than the HP left
/// still knocks out.
fn pay_wall(s: &mut State) {
    let Some(owed) = s.job_kit.power(Effect::ManaWall).filter(|n| *n > 0) else {
        return;
    };
    s.job_kit.set_power(0, Effect::ManaWall, 0);
    let share = 100 - u32::from(s.job_rank("mana_wall_effect").min(100));
    let price = (u32::from(owed) * share).div_ceil(100) as u16;
    let paid = price.min(s.magic.mana);
    let back = if paid == price {
        owed
    } else {
        (u32::from(owed) * u32::from(paid) / u32::from(price)) as u16
    };
    s.magic.mana -= paid;
    let cap = s.resource_caps().hp;
    s.health.heal_for_cap(back, cap);
    if let Some(r) = s.practice.as_mut().filter(|r| r.active()) {
        r.player_hp = s.health.hp;
    }
    if s.magic.mana == 0 {
        s.job_kit.end(0, Effect::ManaWall);
        s.battle.push(
            s.clock.ticks(),
            crate::battle::Kind::JobKitOff(Effect::ManaWall),
        );
    }
}

/// A spell of the player took effect: Perpetuance doubles an enhancing
/// spell's time, Saboteur an enfeebling one's (a quarter more on a notorious
/// monster). The effect's own record keeps its bounds; the effect stands
/// still for the added time instead ([`hold`]).
/// ENGINE: Saboteur's greater potency is left out.
pub(super) fn landed(s: &mut State, cast: Cast) {
    let native = cast.spell as u16;
    match Skill::of(native) {
        Some(Skill::Enhancing) if cast.friendly() => {
            let held = s.job_kit.end(0, Effect::Perpetuance).is_some();
            for actor in 0..=6u8 {
                let key = perpetuated(actor, native);
                s.job_kit.unmark(key, Mark::Perpetuated);
                let one = cast.friend.map_or(0, |m| m as u8) == actor;
                let left = enhanced(s, actor, cast.spell);
                if let Some(left) = left.filter(|_| held && (one || area(cast.spell))) {
                    s.job_kit.set_mark(key, Mark::Perpetuated, left, native);
                }
            }
        }
        Some(Skill::Enfeebling) if !cast.friendly() => {
            let Some(target) = cast.target else {
                return;
            };
            let id = target.npc_id();
            if s.job_kit.end(0, Effect::Saboteur).is_none() {
                if s.job_kit
                    .mark(id, Mark::Sabotaged)
                    .is_some_and(|h| h.power == native)
                {
                    s.job_kit.unmark(id, Mark::Sabotaged);
                }
                return;
            }
            let nm = s
                .practice
                .is_some_and(|r| r.opponent == target && r.notorious());
            let longer = |left: u32| if nm { left / 4 } else { left };
            // The marks of this record have no bound of their own to keep.
            let own = match cast.spell {
                Spell::Distract | Spell::DistractII => Some(Mark::Distracted),
                Spell::Frazzle | Spell::FrazzleII => Some(Mark::Frazzled),
                Spell::Addle => Some(Mark::Addled),
                _ => None,
            };
            if let Some((m, h)) = own.and_then(|m| Some((m, s.job_kit.mark(id, m)?))) {
                s.job_kit.set_mark(id, m, h.left + longer(h.left), h.power);
            } else if let Some(left) = enfeebled(s, id, cast.spell) {
                let more = longer(left);
                s.job_kit.set_mark(id, Mark::Sabotaged, more, native);
            }
        }
        _ => {}
    }
}
/// Whether the spell reaches the whole party by itself.
fn area(spell: Spell) -> bool {
    crate::expansion_magic::attribute(spell).is_some_and(|(_, party)| party)
        || spell.expansion() && crate::expansion_magic::party_area(spell)
        || matches!(spell as u16, 66..=71 | 86 | 125..=134)
}
fn enhanced(s: &State, actor: u8, spell: Spell) -> Option<u32> {
    let own = Effect::of_spell(spell).and_then(|e| s.job_kit.held(actor, e));
    own.map(|h| h.left)
        .or_else(|| s.real_magic.effects.left(actor, spell))
        .or_else(|| {
            s.real_magic
                .additional
                .effects
                .left(actor.into(), spell as u16)
        })
}
fn enfeebled(s: &State, id: u32, spell: Spell) -> Option<u32> {
    let shared = s.battle_group.controls.left(id, spell);
    shared.or_else(|| s.real_magic.additional.effects.left(id, spell as u16))
}
/// Give each held effect the tick back that its record's clock took.
fn hold(s: &mut State) {
    for (key, native) in s.job_kit.marks(Mark::Perpetuated) {
        let actor = (key >> 16) as u8;
        let Ok(spell) = Spell::decode(native) else {
            continue;
        };
        if enhanced(s, actor, spell).is_none() {
            s.job_kit.unmark(key, Mark::Perpetuated);
        } else if let Some((e, h)) =
            Effect::of_spell(spell).and_then(|e| Some((e, s.job_kit.held(actor, e)?)))
        {
            let left = (h.left + 1).min(LONGEST);
            s.job_kit.raise(actor, e, left, h.power);
        } else {
            s.real_magic.effects.give_back(actor, spell);
            let more = &mut s.real_magic.additional.effects;
            more.give_back(actor.into(), native);
        }
    }
    for (id, native) in s.job_kit.marks(Mark::Sabotaged) {
        let Ok(spell) = Spell::decode(native) else {
            continue;
        };
        if enfeebled(s, id, spell).is_none() {
            s.job_kit.unmark(id, Mark::Sabotaged);
        } else {
            s.battle_group.controls.give_back(id, spell);
            s.real_magic.additional.effects.give_back(id, native);
        }
    }
}

/// Convergence spent on the magical Blue Magic spell going off now: the
/// percent of its magic attack and magic accuracy.
pub(super) fn converge(s: &mut State) -> u16 {
    if s.job_kit.end(0, Effect::Convergence).is_none() {
        return 0;
    }
    s.merit("convergence")
}
/// Monster correlation on a physical Blue Magic spell, in thousandths: a
/// quarter more against the ecosystem its own is strong against, a quarter
/// less against the one it is weak to. The merit adds to the bonus only.
pub(super) fn correlation(s: &State, native: u16, target: u32) -> u32 {
    let own = crate::blue_ecosystems::of(native);
    let strength = own
        .zip(crate::roe::ecosystem(target))
        .map_or(0, |(own, foe)| crate::blue_ecosystems::strength(own, foe));
    match strength {
        1 => 1250 + u32::from(s.merit("monster_correlation")),
        -1 => 750,
        _ => 1000,
    }
}

impl State {
    /// What Battuta adds to the player's parry rate, in percent.
    pub(crate) fn battuta_parry(&self) -> u8 {
        if !self.battuta() {
            return 0;
        }
        let more = self.merit("battuta");
        crate::rune_fencer::BATTUTA_PARRY.saturating_add(more.min(50) as u8)
    }
    fn battuta(&self) -> bool {
        self.expansion
            .active(crate::expansion_runtime::Timer::Battuta, self.clock.ticks())
    }
}
/// Battuta's answer to a parry: damage by the runes harboured.
fn answer(s: &mut State) {
    let now = s.clock.ticks();
    if !s.battuta() {
        return;
    }
    let parried = s
        .battle
        .entries()
        .iter()
        .rev()
        .take_while(|e| e.tick + 1 >= now)
        .filter(|e| {
            e.tick + 1 == now
                && matches!(
                    e.kind,
                    crate::battle::Kind::Defended {
                        recipient: 0,
                        skill: crate::melee_skills::Skill::Parry,
                        ..
                    }
                )
        })
        .count() as u16;
    // The merit's client text: four points of damage a rune and rank.
    let each = crate::rune_fencer::BATTUTA_SPIKES + s.merit("battuta");
    let runes = s.expansion.ward_runes.len() as u16;
    let Some(round) = s.practice.filter(|r| r.active()) else {
        return;
    };
    let damage = parried * runes * each;
    if damage == 0 {
        return;
    }
    let _ = expansion_actions::strike(s, round.opponent.npc_id(), damage).map(|amount| {
        s.battle.push(
            now,
            crate::battle::Kind::Hit {
                opponent: round.opponent,
                outgoing: true,
                amount,
                source: crate::battle::Source::Strike,
                braced: false,
            },
        );
    });
}

/// One 60 Hz tick.
pub(super) fn tick(s: &mut State) {
    if s.health.hp == 0 {
        return;
    }
    pay_wall(s);
    hold(s);
    answer(s);
}
