//! PTK master/WS effects at the real combat boundary. Source/target fighters
//! consume these once at their base producer, before accuracy and resistance.
use super::puppetmaster_actions as old;
use super::*;
use crate::{
    attributes::Attribute,
    pets::{Recipient, Status, Target},
    physical::Fighter,
    puppetmaster_damage::{DamageFlavor, PacketRole, PhysicalForm},
    puppetmaster_effects::AttackKind,
    puppetmaster_toolkit::EffectKind,
    puppetmaster_toolkit_master as master,
    spellbook::Spell,
    weapon_skills::Id,
};

pub const KNOCKOUT_POWER: u16 = master::KNOCKOUT_POWER;
pub const KNOCKOUT_DURATION: u16 = master::KNOCKOUT_DURATION;
pub const STUN_DURATION: u16 = master::STUN_DURATION;

pub(super) fn modify_fighter(s: &State, target: Target, mut f: Fighter) -> Fighter {
    if !s.puppetmaster_toolkit.adopted() {
        return f;
    }
    if let Target::Friendly(r) = target {
        let p = if s.pets.player().admits(r) {
            Some(s.pets.player())
        } else if s.pets.hostile().admits(r) {
            Some(s.pets.hostile())
        } else {
            None
        };
        if let Some(p) = p {
            f.stats.0[Attribute::Intelligence as usize] = f
                .stats
                .get(Attribute::Intelligence)
                .saturating_add(puppetmaster_toolkit_actions::int_bonus(s, p));
        }
    }
    if let Some(key) = s.pfd_key(target) {
        if let Some(effect) = s
            .puppetmaster_toolkit
            .expanded(&s.mixed.toolkit)
            .effect(key, EffectKind::EvasionDown)
        {
            f.evasion = f.evasion.saturating_sub(effect.power);
        }
        if let Some(effect) = s
            .puppetmaster_toolkit
            .expanded(&s.mixed.toolkit)
            .effect(key, EffectKind::IntelligenceDown)
        {
            f.stats.0[Attribute::Intelligence as usize] = f
                .stats
                .get(Attribute::Intelligence)
                .saturating_sub(effect.power)
                .max(1);
        }
    }
    match puppetmaster_toolkit_actions::dot_spell(s, target) {
        Some(Spell::Dia) => f.defense = old::percent(f.defense, 100 - master::DIA_DEFENSE_DOWN[0]),
        Some(Spell::DiaII) => {
            f.defense = old::percent(f.defense, 100 - master::DIA_DEFENSE_DOWN[1])
        }
        Some(Spell::Bio) => f.attack = old::percent(f.attack, 100 - master::BIO_ATTACK_DOWN[0]),
        Some(Spell::BioII) => f.attack = old::percent(f.attack, 100 - master::BIO_ATTACK_DOWN[1]),
        _ => {}
    }
    f
}

/// One real Stun representation for every recipient class. Hero and companion
/// use the already shared action-cancellation path, never a Sleep alias.
pub(super) fn stun(s: &mut State, target: Target) -> Result<(), String> {
    match target {
        Target::Enemy(id)
            if s.round_for_actor(id)
                .is_some_and(|r| r.active() && r.enemy_hp > 0) =>
        {
            let rounds = s.combat_rounds();
            control_ops!(s).prepare_pools(&rounds);
            control_ops!(s).apply(id, Spell::Stun, 1);
        }
        Target::Friendly(r) if s.pets.player().admits(r) => {
            s.pets
                .player_mut()
                .apply_status(Status::Stun, STUN_DURATION, 0);
        }
        Target::Friendly(r) if s.pets.hostile().admits(r) => {
            s.pets
                .hostile_mut()
                .apply_status(Status::Stun, STUN_DURATION, 0);
        }
        Target::Friendly(r @ (Recipient::Player | Recipient::Companion(_))) => {
            if let Some(key) = puppetmaster_feedback_actions::key(s, target)? {
                s.pct_update(key, |cell| {
                    cell.stun_remaining = cell.stun_remaining.max(STUN_DURATION);
                    Ok(())
                })?;
                puppetmaster_circuits_shared::interrupt_stunned(s, r);
            }
        }
        _ => {}
    }
    Ok(())
}

pub(super) fn pet_ws_effect(
    s: &mut State,
    target: Target,
    action: u16,
    actual_hp: u16,
) -> Result<(), String> {
    if !s.puppetmaster_toolkit.adopted() || actual_hp == 0 {
        return Ok(());
    }
    match action {
        403 => {
            if let Some(key) = puppetmaster_feedback_actions::key(s, target)? {
                s.ptk_set_effect(
                    key,
                    EffectKind::EvasionDown,
                    KNOCKOUT_POWER,
                    KNOCKOUT_DURATION,
                )?;
            }
        }
        409 | 468 => stun(s, target)?,
        _ => {}
    }
    Ok(())
}

/// Called once for an authenticated completed native master WS. Primary contact
/// TP/windows remain with the existing caller. AoE secondaries have independent
/// hit/defense/pool/HP outcomes and never duplicate the master's TP return.
pub(super) fn master_ws_effect(
    s: &mut State,
    id: Id,
    primary: Target,
    tp: u16,
    landed: bool,
    actual_hp: u16,
) -> Result<(), String> {
    if !s.puppetmaster_toolkit.adopted() {
        return Ok(());
    }
    if id == Id::PupShoulderTackle && landed && actual_hp > 0 {
        if super::puppetmaster_gear_effects_actions::shoulder(s, id, primary, tp, actual_hp)? {
            return Ok(());
        }
        return stun(s, primary);
    }
    if id != Id::PupSpinningAttack || s.health.hp == 0 {
        return Ok(());
    }
    let source = Target::Friendly(Recipient::Player);
    let origin = s.player.position;
    super::area_targets::gather(s, origin, master::AREA_RADIUS, 0)?;
    let mut targets: Vec<_> = s
        .combat_rounds()
        .into_iter()
        .flatten()
        .filter(|r| r.active() && r.enemy_hp > 0)
        .map(|r| Target::Enemy(r.opponent.npc_id()))
        .filter(|target| *target != primary)
        .filter(|target| {
            pet_actions::target_position(s, *target).is_some_and(|position| {
                super::area_targets::within(origin, position, master::AREA_RADIUS)
            })
        })
        .collect();
    let hostile = s.pets.hostile();
    if hostile.alive() && hostile.placed() {
        if let Some(r) = hostile.recipient() {
            let target = Target::Friendly(r);
            if target != primary
                && super::area_targets::within(origin, hostile.position(), master::AREA_RADIUS)
            {
                targets.push(target);
            }
        }
    }
    for target in targets {
        if s.health.hp == 0 {
            break;
        }
        let mut actual = 0u16;
        for hit in 0..master::definition(id).hits {
            let Some(mut defender) = target_fighter(s, target) else {
                break;
            };
            let mut attacker = crate::physical::player(s);
            (attacker, defender) = puppetmaster_feedback_actions::modify_pair(
                s,
                source,
                target,
                AttackKind::Melee,
                attacker,
                defender,
            )?;
            let profile = match target {
                Target::Enemy(npc) => s
                    .round_for_actor(npc)
                    .and_then(|r| crate::physical::duel(s, r, None))
                    .map_or(Default::default(), |d| d.enemy_defense),
                _ => Default::default(),
            };
            let out = master::resolve_hit(
                id,
                hit,
                tp,
                attacker,
                defender,
                profile,
                &mut s.tactical.skills,
            );
            if !out.landed {
                continue;
            }
            let outcome = puppetmaster_feedback_actions::packet_v2_area(
                s,
                source,
                target,
                out.defense.damage,
                false,
                0x1000 + id.id(),
                AttackKind::Special,
                false,
                false,
                DamageFlavor::Physical(PhysicalForm::HandToHand),
                PacketRole::Primary,
                true,
            )?;
            actual = actual.saturating_add(outcome.actual);
            if outcome.actual > 0 {
                match target {
                    Target::Enemy(npc) => record_dark_enemy_tp(s, npc, master::SECONDARY_TARGET_TP),
                    Target::Friendly(recipient)
                        if s.pets.hostile().admits(recipient) && s.pets.hostile().alive() =>
                    {
                        s.pets.hostile_mut().grant_tp(master::SECONDARY_TARGET_TP);
                    }
                    _ => {}
                }
            }
            if let Target::Enemy(npc) = target {
                if let Some(r) = s.round_for_actor(npc) {
                    s.battle.push(
                        s.clock.ticks(),
                        crate::battle::Kind::Hit {
                            opponent: r.opponent,
                            outgoing: true,
                            amount: outcome.actual,
                            source: crate::battle::Source::WeaponSkill(id),
                            braced: false,
                        },
                    );
                }
            }
        }
        if let Target::Enemy(npc) = target {
            enmity_damage(s, npc, 0, actual);
        }
        puppetmaster_feedback_actions::settle(s, target)?;
    }
    Ok(())
}
fn target_fighter(s: &State, target: Target) -> Option<Fighter> {
    match target {
        Target::Enemy(id) => s
            .round_for_actor(id)
            .filter(|r| r.active() && r.enemy_hp > 0)
            .map(|r| crate::physical::enemy(s, r)),
        Target::Friendly(r) if s.pets.hostile().admits(r) => {
            pet_actions::fighter_with_effects(s, s.pets.hostile()).ok()
        }
        _ => None,
    }
}

/// New policy's finite WS shape; action/native identities stay in frozen PFD.
pub(super) fn pet_ws_hits(action: u16) -> u8 {
    master::PET_WS_HITS
        .into_iter()
        .find(|(id, _)| *id == action)
        .map_or(1, |(_, hits)| hits)
}
pub(super) fn pet_ws_defense_ignore(action: u16, tp: u16) -> u16 {
    if action == 410 {
        master::tp_scale(master::PIERCE_DEFENSE, tp)
    } else {
        0
    }
}
pub(super) fn pet_ws_special_power(
    s: &State,
    h: bool,
    p: crate::pets::State,
    action: u16,
    tp: u16,
) -> Option<u16> {
    let base = match action {
        404 => old::effective_caps(s, p).hp.saturating_sub(p.hp()) / master::MORTAR_DIVISOR,
        407 => {
            let config = old::assembly(s, h);
            let skill = if h {
                crate::puppetmaster::skill_caps(config.head(), config.frame(), p.level())[0]
            } else {
                s.puppetmaster.skill(0, p.level(), old::merits(s))
            };
            old::percent(skill, master::CANNIBAL_SKILL_PERCENT)
        }
        _ => return None,
    };
    Some(old::percent(
        base,
        100 + (tp.clamp(1000, 3000) - 1000) / master::TP_POWER_DIVISOR,
    ))
}
