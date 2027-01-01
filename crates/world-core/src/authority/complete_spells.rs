//! Complete family resolution shares the ordinary paid cast channel and battle lifecycle.
use super::*;
use crate::{complete_magic as cm, spellbook::Spell};

pub(super) fn friendly_blocker(
    state: &State,
    s: Spell,
    friend: Option<crate::party::Member>,
) -> Option<&'static str> {
    if cm::self_only(s) && friend.is_some() {
        return Some("This spell is centered on its caster");
    }
    if cm::fallen_target(s) && friend.is_none() {
        return Some("Choose a fallen companion");
    }
    if friend
        .is_some_and(|m| !state.career.party().is_active(m) || !state.party_battle.actor(m).placed)
    {
        return Some("Choose an active companion");
    }
    if !state.friendly_reachable(friend) {
        return Some("Target is out of range or sight");
    }
    let hp = friend.map_or(state.health.hp, |m| state.party_battle.actor(m).hp);
    if cm::fallen_target(s) {
        return (hp != 0).then_some("Choose a fallen companion");
    }
    if hp == 0 {
        return Some("Target is defeated");
    }
    if cm::travel(s) {
        if state.practice.is_some_and(|r| r.active()) {
            return Some("Finish or disengage from combat before travel magic");
        }
        if state.stars.inside() || state.kazham.busy() || state.real_magic.spell_travel().is_some()
        {
            return Some("Finish the current journey first");
        }
        return crate::spell_travel::blocker(state, s);
    }
    if !cm::area(s)
        && cm::slot(s) != 0
        && !{
            let actor = friend.map_or(0, |m| m as u32);
            let power = cm::strength(s, crate::melee_skills::career_level(state.career));
            if state.mixed.owners.used() {
                state
                    .real_magic
                    .additional
                    .effects
                    .expanded(&state.mixed.complete_magic)
                    .can_apply(actor, s, power)
                    .unwrap_or(false)
            } else {
                state
                    .real_magic
                    .additional
                    .effects
                    .can_apply(actor, s, power)
            }
        }
    {
        return Some("A stronger effect is active or effect capacity is full");
    }
    None
}
pub(super) fn resolve(state: &mut State, cast: crate::real_magic::Cast) -> Result<bool, String> {
    let s = cast.spell;
    if cm::friendly(s) {
        if friendly_blocker(state, s, cast.friend).is_some() {
            return Ok(false);
        }
        if cm::travel(s) {
            state.real_magic.additional.travel = Some(s);
            return Ok(true);
        }
        if s == Spell::Tractor {
            return Ok(state
                .party_battle
                .tractor(cast.friend.unwrap(), state.player.position));
        }
        if s == Spell::RaiseIII {
            return Ok(state.party_battle.raise_complete(
                state.career.party(),
                cast.friend.unwrap(),
                3,
            ));
        }
        let center = state.player.position;
        let targets: Vec<_> = if cm::area(s) {
            std::iter::once(None)
                .chain(state.career.party().members().map(Some))
                .collect()
        } else {
            vec![cast.friend]
        };
        let mut changed = false;
        for m in targets {
            let actor = m.map_or(0, |m| m as u8);
            if m.is_some_and(|m| state.party_battle.actor(m).hp == 0) {
                continue;
            }
            let Some(p) = state.friendly_position(m) else {
                continue;
            };
            if cm::area(s)
                && (p.distance(center) > 10.
                    || state
                        .collision
                        .segment_hit(center + Vec3::Y, p + Vec3::Y)
                        .is_some())
            {
                continue;
            }
            let applied = if s.support() {
                state.real_magic.effects.apply(actor, s)
            } else {
                cm_apply(
                    state,
                    u32::from(actor),
                    s,
                    cm::strength(s, crate::melee_skills::career_level(state.career)),
                )?
            };
            if applied {
                changed = true;
                state.battle.push(
                    state.clock.ticks(),
                    crate::battle::Kind::SupportMagic {
                        spell: s,
                        member: m,
                    },
                );
            }
        }
        if changed {
            enmity_heal(state, 0, 0);
        }
        return Ok(changed);
    }
    let Some(mut round) = state
        .practice
        .filter(|r| r.active() && Some(r.opponent) == cast.target)
    else {
        return Ok(false);
    };
    let id = round.opponent.npc_id();
    if !ranged_reachable(state, 20.) {
        return Ok(false);
    }
    let adjustment = state
        .real_magic
        .additional
        .effects
        .expanded(&state.mixed.complete_magic)
        .resistance_adjustment(id, s);
    let burst = puppetmaster_feedback_shared::burst(state, crate::pets::Target::Enemy(id), s);
    let bonus = super::weakened_accuracy(id, s, adjustment)
        + state.dark_seal_resistance_adjustment(s, id)
        + super::bard_enfeebling_actions::threshold_bonus(state, crate::pets::Target::Enemy(id), s);
    let landing = super::magic_landing(state, s as u16, round, bonus, burst.is_some());
    let divisor = super::nuke_divisor(state, s as u16, id, landing);
    super::concealment_actions::shed(state, super::concealment_actions::Shed::Detectable);
    enmity_action(state, id, 0);
    let mut amount = 0;
    let mut applied = false;
    if divisor != 0 {
        if cm::ancient(s) || s == Spell::BioIII {
            let base = state.spell_magic_atk_potency(
                s,
                if s == Spell::BioIII {
                    15
                } else {
                    state.spell_damage_base(s, round)
                },
            );
            let base = state.magic_damage_on(s as u16, id, base, burst.is_some());
            let base = burst.map_or(base, |(_, n)| crate::skillchains::scale(base, n));
            let damage = if state.maat_opponent(id) {
                state.maat.magic_damage(base)
            } else {
                base
            };
            let before = round.enemy_hp;
            round.elemental_spell(damage / u16::from(divisor));
            amount = before - round.enemy_hp;
            store_control_round(state, round)?;
            if amount > 0 {
                hurt_control_target(state, id, true);
                enmity_damage(state, id, 0, amount);
                state.gear_occult_acumen(s.definition().mp, amount);
            }
        }
        // Bio's effect is never resisted, only its damage.
        let divisor = if s == Spell::BioIII { 1 } else { divisor };
        if round.active() {
            applied = cm_apply(
                state,
                id,
                s,
                cm::strength(s, crate::melee_skills::career_level(state.career)),
            )?;
            if applied {
                if state.mixed.owners.used() {
                    state
                        .real_magic
                        .additional
                        .effects
                        .expanded_mut(&mut state.mixed.complete_magic)
                        .shorten(id, s, u16::from(divisor))?;
                } else {
                    state
                        .real_magic
                        .additional
                        .effects
                        .shorten(id, s, u16::from(divisor));
                }
            }
            if applied && s == Spell::BioIII {
                control_ops!(state).clear_family(id, Spell::Bio);
            }
            if applied && s == Spell::BlindII {
                control_ops!(state).clear_family(id, Spell::Blind);
            }
        }
    }
    state.battle.push(
        state.clock.ticks(),
        crate::battle::Kind::ControlMagic {
            spell: s,
            opponent: round.opponent,
            applied: applied || amount > 0,
            amount,
            duration: cm::duration(s).min(u32::from(u16::MAX)) as u16,
            hp: 0,
            mp: 0,
        },
    );
    if divisor > 1 {
        state.battle.push(
            state.clock.ticks(),
            crate::battle::Kind::MagicResisted {
                spell: s,
                opponent: round.opponent,
                divisor,
            },
        );
    }
    Ok(true)
}
pub(super) fn tick(state: &mut State) -> Result<(), String> {
    if state.real_magic.additional.enabled() {
        if let Some(i) = state.area.as_ref().and_then(|a| {
            crate::spell_travel::ANCHORS
                .iter()
                .position(|id| *id == a.binding().area_ordinal)
        }) {
            state.real_magic.additional.anchors |= 1 << i;
        }
    }
    let rounds = state.combat_rounds();
    let effects = state
        .real_magic
        .additional
        .effects
        .expanded(&state.mixed.complete_magic)
        .rows()
        .collect::<Vec<_>>();
    for effect in effects {
        if effect.actor <= 6 {
            if effect.actor == 0 {
                if state.health.hp == 0 {
                    state.real_magic.additional.effects.clear_actor(0, true);
                }
            } else {
                let m = crate::party::Member::decode(effect.actor as u8)?;
                if !state.career.party().is_active(m) {
                    state
                        .real_magic
                        .additional
                        .effects
                        .clear_actor(effect.actor, false);
                } else if state.party_battle.actor(m).hp == 0 {
                    state
                        .real_magic
                        .additional
                        .effects
                        .clear_actor(effect.actor, true);
                    if let Some(r) = state.real_magic.additional.effects.at(effect.actor, 4) {
                        let tier = match r.spell {
                            135 => 1,
                            141 => 2,
                            _ => 3,
                        };
                        if state
                            .party_battle
                            .raise_complete(state.career.party(), m, tier)
                        {
                            state.real_magic.additional.effects.remove(effect.actor, 4);
                        }
                    }
                }
            }
            continue;
        }
        let Some(mut round) = rounds
            .iter()
            .flatten()
            .find(|r| r.active() && r.opponent.npc_id() == effect.actor)
            .copied()
        else {
            state
                .real_magic
                .additional
                .effects
                .expanded_mut(&mut state.mixed.complete_magic)
                .clear_actor(effect.actor, false)?;
            continue;
        };
        if state.clock.ticks().is_multiple_of(180) && matches!(effect.spell, 232 | 235..=240) {
            // Reload after an earlier pulse against the same enemy.
            round = state
                .combat_rounds()
                .into_iter()
                .flatten()
                .find(|r| r.opponent.npc_id() == effect.actor)
                .unwrap_or(round);
            let more = if effect.spell == 232 {
                0
            } else {
                state.merit("elemental_debuff_effect")
            };
            let Some(amount) = round.poison(effect.strength + more) else {
                continue;
            };
            store_control_round(state, round)?;
            hurt_control_target(state, effect.actor, amount > 0);
            enmity_damage(state, effect.actor, 0, amount);
            state.battle.push(
                state.clock.ticks(),
                crate::battle::Kind::Hit {
                    opponent: round.opponent,
                    outgoing: true,
                    amount,
                    source: crate::battle::Source::Lingering(Spell::decode(effect.spell)?),
                    braced: false,
                },
            );
            complete_victory(state, round)?;
        }
    }
    Ok(())
}
pub(super) fn reraise(state: &mut State) -> bool {
    if state.health.hp != 0 {
        return false;
    }
    let Some(effect) = state.real_magic.additional.effects.at(0, 4) else {
        return false;
    };
    state.real_magic.additional.effects.remove(0, 4);
    state.real_magic.additional.effects.clear_actor(0, false);
    state.real_magic.additional.weakness = match effect.spell {
        135 => 18000,
        141 => 12000,
        _ => 9000,
    };
    state.health.hp =
        ((u32::from(state.resource_caps().hp) * u32::from(effect.strength)) / 100).max(1) as u16;
    state.magic.mana = 0;
    state.auto_attack = None;
    state.brace.cancel();
    state.magic.interrupt();
    state.real_magic.interrupt();
    if let Some(r) = state.practice.as_mut() {
        r.player_hp = state.health.hp;
        if !r.active() {
            r.finish(crate::practice::Outcome::Stopped);
        }
    }
    state.battle.push(
        state.clock.ticks(),
        crate::battle::Kind::FriendlyMagic {
            spell: Spell::decode(effect.spell).unwrap(),
            member: None,
            amount: state.health.hp,
            raised: true,
        },
    );
    true
}
pub(super) fn elemental_damage(state: &State, actor: u8, s: Spell, amount: u16) -> u16 {
    elemental_damage_after_accuracy(
        state,
        actor,
        s,
        state.legacy_gear_elemental_damage(actor, s, amount),
    )
}
/// Full-accuracy callers already applied equipped resistance in their sole roll.
pub(super) fn elemental_damage_after_accuracy(
    state: &State,
    actor: u8,
    s: Spell,
    amount: u16,
) -> u16 {
    // re796: runes, Vallation/Valiance and Liement.
    let amount = match super::expansion_actions::spell_element(s) {
        Some(element) => state.expansion_elemental(actor, element, amount),
        None => amount,
    };
    let Some(bar) = state.real_magic.additional.effects.at(u32::from(actor), 1) else {
        return amount;
    };
    let element = match s.definition().effect {
        crate::spellbook::Effect::FireDamage => 0,
        crate::spellbook::Effect::IceDamage => 1,
        crate::spellbook::Effect::WindDamage => 2,
        crate::spellbook::Effect::EarthDamage => 3,
        crate::spellbook::Effect::LightningDamage => 4,
        crate::spellbook::Effect::WaterDamage => 5,
        _ => return amount,
    };
    if (bar.spell - 60) % 6 == element {
        (u32::from(amount) * 3 / 4) as u16
    } else {
        amount
    }
}

pub(super) fn mitigate(state: &State, actor: u8, amount: u16) -> u16 {
    amount.saturating_sub(
        state
            .real_magic
            .complete_effects()
            .at(u32::from(actor), 3)
            .map_or(0, |e| e.strength)
            .max(state.summoner_wards.phalanx(actor)),
    )
}

pub(super) fn status_bar(state: &State, actor: u8, base: u16) -> bool {
    state
        .real_magic
        .complete_effects()
        .at(u32::from(actor), 2)
        .is_some_and(|e| e.spell == base || e.spell == base + 14)
}

pub(super) fn reflect(state: &mut State, id: u32, actor: u8, damage: u16) -> Result<(), String> {
    if damage == 0 {
        return Ok(());
    }
    let native = state.real_magic.complete_effects().at(u32::from(actor), 8);
    let ward = state.summoner_wards.spikes(actor);
    let (s, power) = if let Some((element, power)) =
        ward.filter(|(_, p)| native.is_none_or(|e| *p > e.strength))
    {
        (
            if element == crate::skillchains::Element::Ice {
                Spell::IceSpikes
            } else {
                Spell::ShockSpikes
            },
            power,
        )
    } else if let Some(e) = native {
        (Spell::decode(e.spell)?, e.strength)
    } else {
        return Ok(());
    };
    let Some(mut round) = state
        .combat_rounds()
        .into_iter()
        .flatten()
        .find(|r| r.active() && r.opponent.npc_id() == id)
    else {
        return Ok(());
    };
    let power = if actor == 0 {
        let more = state
            .gear(crate::gear_mods::Mod::SpikesDamage)
            .clamp(0, 100);
        crate::job_traits_extra::scale_up(power, more as u16)
    } else {
        power
    };
    let amount = round.apply_extra_damage(power);
    store_control_round(state, round)?;
    if amount > 0 {
        hurt_control_target(state, id, true);
        enmity_damage(state, id, actor, amount);
    }
    if s == Spell::IceSpikes {
        control_ops!(state).apply(id, Spell::Paralyze, 8);
    }
    if s == Spell::ShockSpikes {
        control_ops!(state).apply(id, Spell::Stun, 2);
    }
    state.battle.push(
        state.clock.ticks(),
        crate::battle::Kind::Hit {
            opponent: round.opponent,
            outgoing: true,
            amount,
            source: crate::battle::Source::Real(s),
            braced: false,
        },
    );
    complete_victory(state, round)?;
    Ok(())
}
pub(super) fn settle_bars(state: &mut State, before: [(u16, u16); 7]) {
    for actor in 0..=6 {
        let (virus, petrify) = before[usize::from(actor)];
        let new = state.party_battle.traits.virus(actor);
        if new > virus && status_bar(state, actor, 78) {
            state.party_battle.traits.clear_virus(actor);
            state.party_battle.traits.apply_virus(actor, new / 2);
        }
        let new = state.party_battle.traits_extra.petrify(actor);
        if new > petrify && status_bar(state, actor, 77) {
            state.party_battle.traits_extra.clear_petrify(actor);
            state
                .party_battle
                .traits_extra
                .apply_petrify(actor, new / 2);
        }
    }
}

fn complete_victory(state: &mut State, round: crate::practice::Round) -> Result<(), String> {
    if round.outcome == crate::practice::Outcome::Won
        && state.practice.is_some_and(|r| r.opponent == round.opponent)
    {
        award_victory(state)
    } else {
        award_control_secondary(state, round)
    }
}

/// Applications allocate CompleteMagic overflow only under used native
/// owners; scripted formations keep the exact legacy capacity refusal.
pub(super) fn cm_apply(
    state: &mut State,
    actor: u32,
    s: Spell,
    power: u16,
) -> Result<bool, String> {
    if state.mixed.owners.used() {
        state
            .real_magic
            .additional
            .effects
            .expanded_mut(&mut state.mixed.complete_magic)
            .apply(actor, s, power)
    } else {
        Ok(state.real_magic.additional.effects.apply(actor, s, power))
    }
}
