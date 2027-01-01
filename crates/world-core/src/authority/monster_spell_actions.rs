//! re723: ordinary field casters cast their role's spells, and species with
//! an authored added effect inflict it on a landed melee hit.
//!
//! Casting (`monster_spells::Book`, session only): a caster of the table
//! enters the book at its first engaged tick with a full MP pool and the
//! role's first-cast wait. Between swings (never while a swing is under
//! way), once its wait and the spell's recast are over and its MP covers
//! the spell's owned cost, it starts a spell its role's job knows at its
//! level, picked by the table weights deterministically from actor, cast
//! count and tick (no saved random stream is drawn). While it casts it is
//! one of the host's casting enemies, so it does not swing. Any damage it
//! takes, sleep, stun or terror, or a target that falls, interrupts the cast
//! (spent MP is kept and the recast starts, as for the player). At the
//! spell's owned cast time it resolves through the existing paths: damage
//! = the spell's campaign potency x percent, the enemy-spell level
//! correction, the engine's resistance tiers (`campaign_magic`), the
//! target's bar spell, Shell and Paladin magic traits, then `hurt_player` /
//! `hurt_companion`, enmity and the player's incoming TP; enfeebles apply
//! the engine's afflictions (bar spells, status guards and traits apply);
//! heals restore the caster's HP. Named and scripted bodies never cast here.
//!
//! Added effects: at the end of each tick, an incoming landed melee `Hit`
//! from a species with an `added` row inflicts its affliction on its chance
//! (again a deterministic draw) and reports `Kind::AddedEffect`.
use super::*;
use crate::battle::{AddedKind, MonsterSpellEvent as Ev, SpellTarget};
use crate::gear_mods::Mod;
use crate::monster_spells::{self as msp, Role, Use};

fn species(state: &State, id: u32) -> Option<&'static str> {
    let actor = state.area.as_ref()?.actor(id)?;
    (actor.role == crate::area::Role::Hostile).then_some(())?;
    // The table's own &'static names, so the borrow ends here.
    let name = actor.name.as_str();
    let t = msp::table();
    t.species
        .iter()
        .map(|(n, _, _)| *n)
        .chain(t.added.iter().map(|a| a.species))
        .find(|n| *n == name)
}
fn role(state: &State, id: u32) -> Option<&'static Role> {
    msp::table().role_of(species(state, id)?)
}
/// Field magic's own casters (the Sauromugue Theologists) keep their
/// authored rotation.
fn excluded(state: &State, id: u32) -> bool {
    monster_skill_actions::scripted(state, id) || crate::field_magic::ACTORS.contains(&id)
}

/// The live pet a cast was begun on (`None`: it is gone or down).
fn pet_target(state: &State, pet: crate::pets::Recipient) -> Option<crate::pets::State> {
    let p = state.pets.player();
    (p.alive() && p.placed() && p.admits(pet)).then_some(p)
}
fn target_alive(state: &State, target: Option<crate::party::Member>) -> bool {
    match target {
        None => state.health.hp > 0,
        Some(m) => {
            let a = state.party_battle.actor(m);
            a.placed && a.hp > 0
        }
    }
}
fn in_range(
    state: &State,
    id: u32,
    target: Option<crate::party::Member>,
    pet: Option<crate::pets::State>,
) -> bool {
    let Some(pose) = state.area_motion.pose(id) else {
        return true;
    };
    let at = match (pet, target) {
        (Some(pet), _) => pet.position(),
        (None, None) => state.player.position,
        (None, Some(m)) => state.party_battle.actor(m).position,
    };
    pose.position.distance(at) <= msp::RANGE
}
fn spell_target(cast: msp::Cast) -> SpellTarget {
    match (cast.itself, cast.pet, cast.target) {
        (true, ..) => SpellTarget::Itself,
        (false, Some(pet), _) => SpellTarget::Pet(pet),
        (false, None, None) => SpellTarget::Player,
        (false, None, Some(m)) => SpellTarget::Companion(m),
    }
}
fn push(
    state: &mut State,
    round: crate::practice::Round,
    spell: crate::spellbook::Spell,
    event: Ev,
) {
    state.battle.push(
        state.clock.ticks(),
        crate::battle::Kind::MonsterSpell {
            opponent: round.opponent,
            spell,
            event,
        },
    );
}

/// re723: whether a field caster is casting (it holds its swing).
pub(super) fn casting(state: &State, id: u32) -> bool {
    state.monster_casts.casting(id).is_some()
}

/// Resolve a released cast.
pub(super) fn resolve(
    state: &mut State,
    round: crate::practice::Round,
    level: u8,
    row: &msp::Row,
    cast: msp::Cast,
) -> Result<(), String> {
    let id = round.opponent.npc_id();
    let spell = row.spell;
    let target = spell_target(cast);
    if row.use_ == Use::Heal {
        let mut r = state.round_for_actor(id).unwrap_or(round);
        let before = r.enemy_hp;
        let amount = ((u32::from(r.max_hp()) * u32::from(row.percent)).div_ceil(100)).max(1);
        r.enemy_hp = (u32::from(r.enemy_hp) + amount).min(u32::from(r.max_hp())) as u16;
        let healed = r.enemy_hp - before;
        store_control_round(state, r)?;
        push(state, round, spell, Ev::Healed(healed));
        return Ok(());
    }
    if let Some(recipient) = cast.pet {
        let Some(pet) = pet_target(state, recipient).filter(|_| row.use_ == Use::Damage) else {
            return Ok(());
        };
        let divisor = crate::campaign_magic::resistance_divisor_with_adjustment(
            state.clock.ticks(),
            spell,
            id,
            level,
            pet.level(),
            0,
        );
        if divisor == 0 {
            push(state, round, spell, Ev::Resisted(target));
            return Ok(());
        }
        let base = (u32::from(crate::campaign_magic::entry(spell).potency) * u32::from(row.percent)
            / 100)
            .clamp(1, u32::from(u16::MAX)) as u16;
        let n = crate::battle_magic::level_corrected(base, level, pet.level()) / u16::from(divisor);
        monster_skill_actions::strike_pet(state, id, pet, n.max(1), true, false)?;
        return Ok(());
    }
    if !target_alive(state, cast.target) {
        return Ok(());
    }
    let actor = cast.target.map_or(0, |m| m as u8);
    let target_level = match cast.target {
        None => crate::melee_skills::career_level(state.career),
        Some(_) => state.party_battle.level(),
    };
    let evaded = if actor == 0 {
        state.gear_evasion_shift(spell as u16, level)
    } else {
        0
    };
    let divisor = crate::campaign_magic::resistance_divisor_with_adjustment(
        state.clock.ticks(),
        spell,
        u32::from(actor),
        level,
        target_level,
        evaded,
    );
    if divisor == 0 {
        push(state, round, spell, Ev::Resisted(target));
        return Ok(());
    }
    match row.use_ {
        Use::Enfeeble(effect) => {
            let applied = state.apply_affliction(actor, effect, row.ticks / u16::from(divisor));
            if applied {
                super::concealment_actions::struck(state, actor);
            }
            push(state, round, spell, Ev::Enfeebled { target, applied });
        }
        Use::Damage => {
            let base = (u32::from(crate::campaign_magic::entry(spell).potency)
                * u32::from(row.percent)
                / 100)
                .clamp(1, u32::from(u16::MAX)) as u16;
            let n = crate::battle_magic::level_corrected(base, level, target_level)
                / u16::from(divisor);
            let n = complete_spells::elemental_damage(state, actor, spell, n.max(1));
            let n = state.real_magic.effects.magical(actor, n);
            let n = paladin_actions::magic_damage(state, actor, n);
            match cast.target {
                None => {
                    if state.gear_absorbs(spell as u16) {
                        // Taken as healing.
                        let before = state.health.hp;
                        state.player_heal(n);
                        state.battle.push(
                            state.clock.ticks(),
                            crate::battle::Kind::Healed {
                                amount: state.health.hp - before,
                                source: crate::battle::Source::Real(spell),
                            },
                        );
                        return Ok(());
                    }
                    let n = if state.gear_nullifies(Mod::NullMagic) {
                        0
                    } else {
                        n
                    };
                    let actual = hurt_player(state, n);
                    enmity_hurt(state, id, 0, actual);
                    let taken = if state.party_battle.absorption.enabled() {
                        actual
                    } else {
                        n
                    };
                    if taken > 0 {
                        samurai_normal_tp(
                            (store_tp_bonus(state), &mut state.tactical),
                            state.samurai,
                            false,
                            taken,
                            0,
                            0,
                        );
                    }
                    state.battle.push(
                        state.clock.ticks(),
                        crate::battle::Kind::Hit {
                            opponent: round.opponent,
                            outgoing: false,
                            amount: actual,
                            source: crate::battle::Source::Real(spell),
                            braced: false,
                        },
                    );
                }
                Some(m) => {
                    // Its own line tells the damage.
                    let actual = match hurt_companion_untold(state, m, n) {
                        crate::party_battle::Event::Hurt(_, n) => n,
                        _ => 0,
                    };
                    enmity_hurt(state, id, m as u8, actual);
                    push(state, round, spell, Ev::Damaged(m, actual));
                }
            }
        }
        Use::Heal => {}
    }
    Ok(())
}

fn synchronize(state: &mut State) -> Result<(), String> {
    if state.mixed.owners.used() {
        state.synchronize_native_hp(
            (state.health.hp == 0).then_some(crate::practice::Outcome::Lost),
        )?;
    } else if let Some(r) = state.practice.as_mut() {
        r.sync_character(state.career, state.health.hp)?;
        state
            .battle_group
            .synchronize(r, state.career, state.health.hp)?;
    }
    Ok(())
}

/// re723: once per tick, before the rounds advance (and before the host
/// collects its casting enemies): every field caster's cast advances,
/// resolves or is interrupted, and idle casters may start one.
pub(super) fn act(state: &mut State) -> Result<(), String> {
    let rounds = state.try_combat_rounds()?;
    let fighting: Vec<u32> = rounds
        .iter()
        .flatten()
        .filter(|r| r.active() && r.enemy_hp > 0)
        .map(|r| r.opponent.npc_id())
        .collect();
    state.monster_casts.retain(|id| fighting.contains(&id));
    let mut changed = false;
    for round in rounds.into_iter().flatten() {
        let id = round.opponent.npc_id();
        if !round.active() || round.enemy_hp == 0 {
            continue;
        }
        let Some(role) = role(state, id) else {
            continue;
        };
        if excluded(state, id) {
            continue;
        }
        let level = crate::melee_skills::foe_level(round);
        state.monster_casts.enter(id, role, level);
        let held = monster_skill_actions::held(state, id);
        if let Some(cast) = state.monster_casts.casting(id) {
            let lost = !cast.itself
                && cast.pet.map_or_else(
                    || !target_alive(state, cast.target),
                    |pet| pet_target(state, pet).is_none(),
                );
            if held || round.enemy_hp < cast.hp || lost {
                state.monster_casts.finish(id, role);
                push(state, round, cast.spell, Ev::Interrupted);
                continue;
            }
            let cast = state.monster_casts.tick_cast(id).expect("casting");
            if cast.elapsed >= cast.spell.definition().casting_ticks {
                state.monster_casts.finish(id, role);
                let row = msp::table()
                    .spells
                    .iter()
                    .find(|r| r.role == role.name && r.spell == cast.spell)
                    .ok_or("monster spell row")?;
                resolve(state, round, level, row, cast)?;
                changed = true;
            }
            continue;
        }
        let Some(caster) = state.monster_casts.get(id).copied() else {
            continue;
        };
        if caster.wait > 0 || held || round.enemy_swing.is_some() || state.health.hp == 0 {
            continue;
        }
        let pet = pet_actions::defender(state, id);
        let target = physical_party_defender_for(state, id).filter(|_| pet.is_none());
        if !target_alive(state, target) || !in_range(state, id, target, pet) {
            continue;
        }
        let actor = target.map_or(0, |m| m as u8);
        let hurt =
            u32::from(round.enemy_hp) * 100 < u32::from(round.max_hp()) * msp::HEAL_BELOW_PERCENT;
        let rows: Vec<&msp::Row> = msp::table()
            .known(role, level)
            .into_iter()
            .filter(|r| {
                r.spell.definition().mp <= caster.mp
                    && caster.recast(r.spell) == 0
                    && match r.use_ {
                        Use::Heal => hurt,
                        // A pet holds none of these.
                        Use::Enfeeble(_) if pet.is_some() => false,
                        Use::Enfeeble(effect) => state.afflictions.remaining(actor, effect) == 0,
                        Use::Damage => true,
                    }
            })
            .collect();
        let Some(row) = msp::pick(&rows, id, caster.uses, state.clock.ticks()) else {
            continue;
        };
        let itself = row.use_ == Use::Heal;
        let cast = msp::Cast {
            spell: row.spell,
            elapsed: 0,
            target,
            itself,
            pet: pet.and_then(|p| p.recipient()),
            hp: round.enemy_hp,
        };
        if state.monster_casts.start(id, cast) {
            push(state, round, row.spell, Ev::Casting(spell_target(cast)));
        }
    }
    state.monster_casts.advance();
    if changed {
        synchronize(state)?;
    }
    Ok(())
}

/// re723: at the end of a tick, every landed incoming melee hit of this tick
/// from a species with an added effect inflicts it on its chance.
pub(super) fn added_effects(state: &mut State) -> Result<(), String> {
    let now = state.clock.ticks();
    let hits: Vec<(crate::practice::Opponent, u64)> = state
        .battle
        .entries()
        .iter()
        .filter(|e| e.tick == now)
        .filter_map(|e| match e.kind {
            crate::battle::Kind::Hit {
                opponent: opponent @ crate::practice::Opponent::Area(_),
                outgoing: false,
                amount,
                source: crate::battle::Source::Strike,
                ..
            } if amount > 0 => Some((opponent, e.sequence)),
            _ => None,
        })
        .collect();
    for (opponent, sequence) in hits {
        let id = opponent.npc_id();
        let Some(added) = species(state, id).and_then(|s| msp::table().added_of(s)) else {
            continue;
        };
        if excluded(state, id) || state.health.hp == 0 {
            continue;
        }
        let roll = msp::draw(id, sequence as u32, now, b"monster-added-effect-v1", 100);
        if roll >= u32::from(added.chance) {
            continue;
        }
        if state.apply_affliction(0, added.effect, added.ticks) {
            state.battle.push(
                now,
                crate::battle::Kind::AddedEffect {
                    opponent,
                    outgoing: false,
                    effect: AddedKind::Affliction(added.effect),
                },
            );
        }
    }
    Ok(())
}
