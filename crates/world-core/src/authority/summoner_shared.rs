//! Shared party impact consumers for persistent Wards and live avatar auras.
use super::*;

/// One actual native companion hand may admit one Ifrit extra strike and one
/// strongest enspell hit. Presentation entries cannot recursively trigger this.
pub(super) fn companion_hit(
    state: &mut State,
    member: crate::party::Member,
    enemy: u32,
    actual: u16,
) -> Result<(), String> {
    if actual == 0
        || !state.party_battle.used()
        || !state.career.party().is_active(member)
        || state.party_battle.actor(member).hp == 0
    {
        return Ok(());
    }
    let chance = state
        .summoner_favor_bonus(member as u8, crate::summoner::Summon::Ifrit)
        .min(100) as u8;
    let enchant = state.summoner_wards.enspell_damage(member as u8);
    if chance == 0 && enchant == 0 {
        return Ok(());
    }
    let Some(mut round) = state
        .combat_rounds()
        .into_iter()
        .flatten()
        .find(|r| r.active() && r.enemy_hp > 0 && r.opponent.npc_id() == enemy)
    else {
        return Ok(());
    };
    let Some(position) = control_position(state, enemy) else {
        return Ok(());
    };
    let source = state.party_battle.actor(member);
    if !source.placed
        || source.position.distance(position) > crate::monster_size::melee_reach(enemy)
        || state
            .collision
            .segment_hit(source.position + Vec3::Y, position + Vec3::Y)
            .is_some()
    {
        return Ok(());
    }
    let mut total = 0;
    if chance > 0 && state.tactical.skills.roll(chance) {
        let a = crate::physical::companion(state, member);
        let d = crate::physical::enemy(state, round);
        let hit = crate::melee_skills::hit_rate(a.accuracy, d.evasion, a.level, d.level);
        if !d.immune && state.tactical.skills.roll(hit) {
            let requested = crate::physical::resolve(a, d, &mut state.tactical.skills);
            let n = round.apply_extra_damage(requested);
            total += n;
            if n > 0 {
                state.party_battle.grant_tp(member, 100);
                record_dark_enemy_tp(state, enemy, 60);
            }
        }
    }
    // Ward Enspell is a magical secondary impact, never a second physical hand.
    if enchant > 0 && round.enemy_hp > 0 {
        let divisor = crate::campaign_magic::resistance_divisor_with_adjustment(
            state.clock.ticks(),
            crate::spellbook::Spell::Enthunder,
            enemy,
            state.party_battle.level(),
            crate::melee_skills::foe_level(round),
            state.summoner_favor_bonus(member as u8, crate::summoner::Summon::Leviathan) as i16
                + super::bard_enfeebling_actions::threshold_bonus(
                    state,
                    crate::pets::Target::Enemy(enemy),
                    crate::spellbook::Spell::Enthunder,
                ),
        );
        if divisor > 0 {
            total = total.saturating_add(round.apply_extra_damage(enchant / u16::from(divisor)));
        }
    }
    store_control_round(state, round)?;
    if total > 0 {
        hurt_control_target(state, enemy, true);
        enmity_damage(state, enemy, member as u8, total);
        state.battle.push(
            state.clock.ticks(),
            crate::battle::Kind::CompanionAction(crate::party_battle::Event::Hit(member, total)),
        );
    }
    if round.outcome == crate::practice::Outcome::Won {
        if state.practice.is_some_and(|r| r.opponent == round.opponent) {
            award_victory(state)?;
        } else {
            award_control_secondary(state, round)?;
        }
    }
    Ok(())
}

/// Stoneskin and Blink keep one finite family across native spells and Wards.
/// Settlement only removes a weaker paid pool; it never refills either source.
pub(super) fn settle_native_families(state: &mut State) {
    use crate::{spellbook::Spell, summoner_pacts::Effect};
    for actor in 0..=6 {
        let native = state.party_battle.absorption.at(actor).capacity;
        let ward = state.summoner_wards.effect(actor, Effect::Stoneskin).pool;
        if native > 0 && ward > 0 {
            if native >= ward {
                state.summoner_wards.clear_effect(actor, Effect::Stoneskin);
            } else {
                state.party_battle.absorption.clear(actor);
            }
        }
        let native = state
            .real_magic
            .effects
            .buff_for(actor, Spell::Blink)
            .shadows;
        let ward = state.summoner_wards.effect(actor, Effect::Blink).pool;
        if native > 0 && ward > 0 {
            if u16::from(native) >= ward {
                state.summoner_wards.clear_effect(actor, Effect::Blink);
            } else {
                while state
                    .real_magic
                    .effects
                    .consume_blink_shadow(actor)
                    .is_some()
                {}
            }
        }
    }
}
pub(super) fn validate_families(cp: &Checkpoint) -> Result<(), String> {
    use crate::{spellbook::Spell, summoner_pacts::Effect};
    if (0..=6).any(|a| {
        cp.party_battle.absorption.at(a).capacity > 0
            && cp.summoner_wards.effect(a, Effect::Stoneskin).pool > 0
            || cp.real_magic.effects.buff_for(a, Spell::Blink).shadows > 0
                && cp.summoner_wards.effect(a, Effect::Blink).pool > 0
    }) {
        return Err(
            "Native and Summoner finite effect families cannot stack; preserve save".into(),
        );
    }
    Ok(())
}
