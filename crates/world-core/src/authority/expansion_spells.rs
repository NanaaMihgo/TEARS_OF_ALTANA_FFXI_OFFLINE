//! re801: the shared spells past the frozen 208 slots (`expansion_magic`).
//! Shell V, Regen IV, Baramnesra, Protect V and Regen V reach the caster's
//! party within 10 m; Crusade and Baramnesia the caster; Refresh II the
//! chosen party member within the 20 m cast range. Aspir II drains the
//! engaged target's MP; Poisonga II poisons the target and the enemies
//! within 10 m of it. The -ra and -ja spells take the shared area-damage path
//! (`apply_area_damage_spell`), the tier V nukes and Holy II the shared
//! single-target damage path, Cure VI, Curaga V and Cura II/III the shared
//! party healing path (`apply_party_spell`).
use super::*;
use crate::expansion_magic::{self as xm, Kind};
use crate::spellbook::Spell;

pub(super) fn resolve(state: &mut State, cast: crate::real_magic::Cast) -> Result<bool, String> {
    let s = cast.spell;
    match xm::kind(s) {
        Kind::Shell | Kind::Regen | Kind::Crusade | Kind::Bar | Kind::Protect | Kind::Refresh => {
            Ok(friendly(state, s, cast.friend))
        }
        Kind::Aspir => aspir(state, cast),
        Kind::Poison => poison(state, cast),
        Kind::Kit => Ok(kit_spells::friendly(state, cast)),
        Kind::Mark => mark(state, cast),
        Kind::Raise => Ok(kit_spells::arise(state, cast)),
        Kind::Steal => steal(state, cast),
        // The shared healing and damage paths resolve these.
        Kind::Ra | Kind::Heal | Kind::Nuke | Kind::Ja => Ok(false),
    }
}

fn friendly(state: &mut State, s: Spell, cast_friend: Option<crate::party::Member>) -> bool {
    if state.health.hp == 0 {
        return false;
    }
    let center = state.player.position;
    let targets: Vec<_> = if xm::party_area(s) {
        std::iter::once(None)
            .chain(state.career.party().members().map(Some))
            .collect()
    } else if xm::self_only(s) {
        vec![None]
    } else {
        // Refresh II: the chosen party member (or the caster).
        vec![cast_friend]
    };
    let reach = if xm::party_area(s) || xm::self_only(s) {
        10.
    } else {
        crate::party_magic::CAST_RANGE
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
        if p.distance(center) > reach
            || state
                .collision
                .segment_hit(center + Vec3::Y, p + Vec3::Y)
                .is_some()
        {
            continue;
        }
        if state.real_magic.effects.apply_expansion(actor, s) {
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
    changed
}

/// The engaged target, in range and sight, with its centre.
fn engaged(state: &State, cast: crate::real_magic::Cast) -> Option<(crate::practice::Round, Vec3)> {
    let target = cast.target?;
    let primary = state
        .practice
        .filter(|r| r.active() && r.opponent == target)?;
    let center = control_position(state, target.npc_id())?;
    (state.health.hp > 0
        && state.player.position.distance(center) <= 20.
        && state
            .collision
            .segment_hit(state.player.position + Vec3::Y, center + Vec3::Y)
            .is_none())
    .then_some((primary, center))
}

/// The shared enfeebling resistance divisor (0 = resisted) against `round`.
fn divisor(state: &mut State, round: crate::practice::Round, carrier: Spell) -> u16 {
    let id = round.opponent.npc_id();
    let bonus = state.dark_seal_resistance_adjustment(carrier, id)
        + bard_enfeebling_actions::threshold_bonus(state, crate::pets::Target::Enemy(id), carrier);
    let landing = super::magic_landing(state, carrier as u16, round, bonus, false);
    u16::from(super::magic_divisor(state, landing))
}

fn aspir(state: &mut State, cast: crate::real_magic::Cast) -> Result<bool, String> {
    let Some((round, _)) = engaged(state, cast) else {
        return Ok(false);
    };
    let id = round.opponent.npc_id();
    let immune = crate::control_magic::undead(round);
    let divisor = if immune {
        0
    } else {
        divisor(state, round, Spell::Aspir)
    };
    let mut drained = 0;
    if let Some(divisor) = std::num::NonZeroU16::new(divisor) {
        let power = puppetmaster_feedback_shared::spell_power(
            state,
            crate::pets::Target::Enemy(id),
            cast.spell,
            crate::campaign_magic::entry(cast.spell).potency,
        );
        let requested =
            (power / divisor).min(state.resource_caps().mp.saturating_sub(state.magic.mana));
        drained = puppetmaster_auxiliary_shared::drain_enemy_mp(state, id, requested);
        state.magic.mana = state
            .magic
            .mana
            .saturating_add(drained)
            .min(state.resource_caps().mp);
    }
    state.battle.push(
        state.clock.ticks(),
        crate::battle::Kind::ControlMagic {
            spell: cast.spell,
            opponent: round.opponent,
            applied: drained > 0,
            amount: drained,
            duration: 0,
            hp: 0,
            mp: drained,
        },
    );
    super::concealment_actions::shed(state, super::concealment_actions::Shed::Detectable);
    enmity_action(state, id, 0);
    Ok(true)
}

/// Poisonga II lands the engine's Poisonga poison (LandSandBoat gives both
/// the same tier; Poisonga II's longer 120 s is a gap: the control record
/// keys its timer by the carrier spell).
fn poison(state: &mut State, cast: crate::real_magic::Cast) -> Result<bool, String> {
    let Some((primary, center)) = engaged(state, cast) else {
        return Ok(false);
    };
    super::area_targets::gather(state, center, 10., 0)?;
    let mut landed = false;
    for round in state.combat_rounds().into_iter().flatten() {
        if !round.active() {
            continue;
        }
        let id = round.opponent.npc_id();
        if round.opponent != primary.opponent {
            let Some(p) = control_position(state, id) else {
                continue;
            };
            if p.distance(center) > 10.
                || state
                    .collision
                    .segment_hit(center + Vec3::Y, p + Vec3::Y)
                    .is_some()
            {
                continue;
            }
        }
        let divisor = divisor(state, round, Spell::Poisonga);
        let applied = std::num::NonZeroU16::new(divisor)
            .is_some_and(|d| control_ops!(state).apply(id, Spell::Poisonga, d.get()));
        state.battle.push(
            state.clock.ticks(),
            crate::battle::Kind::ControlMagic {
                spell: cast.spell,
                opponent: round.opponent,
                applied,
                amount: 0,
                duration: if applied {
                    crate::control_magic::duration(Spell::Poisonga)
                } else {
                    0
                },
                hp: 0,
                mp: 0,
            },
        );
        if applied {
            hurt_control_target(state, id, false);
        }
        super::concealment_actions::shed(state, super::concealment_actions::Shed::Detectable);
        enmity_action(state, id, 0);
        landed |= applied;
    }
    Ok(landed || primary.active())
}

fn mark(state: &mut State, cast: crate::real_magic::Cast) -> Result<bool, String> {
    let Some((round, _)) = engaged(state, cast) else {
        return Ok(false);
    };
    let id = round.opponent.npc_id();
    let divisor = divisor(state, round, cast.spell);
    let (applied, duration) = kit_spells::enfeeble(state, cast.spell, round, divisor);
    state.battle.push(
        state.clock.ticks(),
        crate::battle::Kind::ControlMagic {
            spell: cast.spell,
            opponent: round.opponent,
            applied,
            amount: 0,
            duration: if applied { duration } else { 0 },
            hp: 0,
            mp: 0,
        },
    );
    super::concealment_actions::shed(state, super::concealment_actions::Shed::Detectable);
    enmity_action(state, id, 0);
    Ok(true)
}

/// Absorb-Attri takes one enhancement off the target, as Dispel does, and a
/// second under Nether Void. ENGINE: what it takes is lost, since a monster's
/// enhancements have no counterpart on the player.
fn steal(state: &mut State, cast: crate::real_magic::Cast) -> Result<bool, String> {
    let Some((round, _)) = engaged(state, cast) else {
        return Ok(false);
    };
    let id = round.opponent.npc_id();
    let mut taken = 0;
    if divisor(state, round, cast.spell) != 0 {
        let double = state
            .post75_abilities
            .consume(crate::post75_abilities::Ability::NetherVoid);
        let most = if double { 2 } else { 1 };
        while taken < most
            && bard_enfeebling_actions::dispel_target(state, crate::pets::Target::Enemy(id), 0)
        {
            taken += 1;
        }
    }
    state.battle.push(
        state.clock.ticks(),
        crate::battle::Kind::ControlMagic {
            spell: cast.spell,
            opponent: round.opponent,
            applied: taken > 0,
            amount: taken,
            duration: 0,
            hp: 0,
            mp: 0,
        },
    );
    super::concealment_actions::shed(state, super::concealment_actions::Shed::Detectable);
    enmity_action(state, id, 0);
    Ok(true)
}
