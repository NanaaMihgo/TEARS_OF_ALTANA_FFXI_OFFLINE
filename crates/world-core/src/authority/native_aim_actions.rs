//! Actual paid Maat aims with independently captured native recipients.
//!
//! The producer keeps its frozen MAAT timers/costs. PCR only addresses its
//! already paid channel; an old pending aim without PCR remains aimed at Hero.
use super::*;
use crate::{
    maat::Event,
    native_recipient_packets::{Aim, QueuedNativeHit},
    pets::{Recipient, Target},
    puppetmaster_damage::{DamageFlavor, PacketRole},
    puppetmaster_effects::AttackKind,
};

fn pet_live(s: &State, recipient: Recipient) -> bool {
    let p = s.pets.player();
    matches!(recipient, Recipient::PlayerPet { .. })
        && s.health.hp > 0
        && p.admits(recipient)
        && p.placed()
        && p.scene() == pet_actions::scene(s).0
        && p.population() == pet_actions::scene(s).1
        && dragoon_actions::targetable(s, recipient)
}
fn reaches(s: &State, actor: u32, recipient: Recipient, aim: Aim) -> bool {
    let range = match aim {
        Aim::Ranged { .. } => 20.,
        Aim::Samurai { .. } => 4.,
    };
    control_position(s, actor).is_some_and(|source| {
        pet_actions::target_position(s, Target::Friendly(recipient))
            .is_some_and(|target| pet_actions::reaches(s, source, target, range))
    })
}
fn pet_impact(
    s: &mut State,
    round: crate::practice::Round,
    aim: Aim,
    recipient: Recipient,
) -> Result<(), String> {
    if !pet_live(s, recipient) || !reaches(s, round.opponent.npc_id(), recipient, aim) {
        return Ok(());
    }
    let enemy = round.opponent.npc_id();
    let source = Target::Enemy(enemy);
    let target = Target::Friendly(recipient);
    let attack = match aim {
        Aim::Ranged { .. } => AttackKind::Ranged,
        Aim::Samurai { .. } => AttackKind::Special,
    };
    let mut attacker = crate::physical::enemy(s, round);
    attacker.accuracy = s.mixed.control.accuracy(
        &s.battle_group.controls,
        enemy,
        crate::melee_skills::enemy_stat(70),
    );
    attacker.accuracy = s.circuits_accuracy(source, attacker.accuracy);
    let defender = pet_actions::fighter_with_effects(s, s.pets.player())?;
    let (attacker, defender) =
        puppetmaster_feedback_actions::modify_pair(s, source, target, attack, attacker, defender)?;
    let chance = crate::melee_skills::hit_rate(
        attacker.accuracy,
        defender.evasion,
        attacker.level,
        defender.level,
    );
    let landed = bard_sleep_actions::pet_asleep(s, s.pets.player())
        || puppetmaster_damage_actions::roll_accuracy(s, source, target, chance);
    if !landed {
        puppetmaster_feedback_actions::record_hit(
            s,
            source,
            target,
            crate::puppetmaster_feedback::HitOutcome::Miss,
        )?;
        s.battle.push(
            s.clock.ticks(),
            crate::battle::Kind::PetHit {
                pet: recipient,
                target: source,
                amount: 0,
                outgoing: false,
            },
        );
        return Ok(());
    }
    let raw = match aim {
        Aim::Ranged { eagle_eye } => crate::maat::ranger_shot_damage(eagle_eye),
        Aim::Samurai { strike } => crate::maat::samurai_strike_damage(strike),
    };
    // PET defenses are its real physical stats/status/pools, never the master's
    // shield, Third Eye or job traits. Incoming percent and PUP effects run once
    // in the shared typed sink, after this actual physical resolution.
    let amount = crate::loadout::physical_damage(raw, defender.defense);
    pet_actions::incoming_hits(
        s,
        vec![QueuedNativeHit {
            enemy,
            recipient,
            action: aim.action(),
            attack,
            flavor: DamageFlavor::Unknown,
            role: PacketRole::Primary,
            amount,
            area: false,
        }],
    )
}

pub(super) fn maat_event(
    s: &mut State,
    event: Event,
    pet_candidate: Option<crate::pets::State>,
    round: Option<crate::practice::Round>,
) -> Result<bool, String> {
    let Some(job) = s.maat.job() else {
        return Ok(false);
    };
    let actor = crate::limit_break::stars::maat_actor(job);
    let (aim, beginning) = match event {
        Event::RangedAim { eagle_eye } => (Aim::Ranged { eagle_eye }, true),
        Event::RangedShot { eagle_eye } => (Aim::Ranged { eagle_eye }, false),
        Event::SamuraiAim { strike } => (Aim::Samurai { strike }, true),
        Event::SamuraiStrike { strike } => (Aim::Samurai { strike }, false),
        Event::RangedInterrupted { .. } | Event::SamuraiInterrupted { .. } => {
            s.pets.clear_cast(actor);
            return Ok(true);
        }
        _ => return Ok(false),
    };
    if beginning {
        let recipient = pet_candidate
            .and_then(|p| p.recipient())
            .unwrap_or(Recipient::Player);
        if (recipient != Recipient::Player && !pet_live(s, recipient))
            || !reaches(s, actor, recipient, aim)
            || s.pets.bind_cast(actor, aim.tag(), 0, recipient).is_err()
        {
            pet_actions::cancel_enemy_cast(s, actor);
        }
        return Ok(true);
    }
    let binding = s.pets.cast_bindings().find(|b| b.caster == actor);
    s.pets.clear_cast(actor);
    let recipient = match binding {
        Some(b) if b.spell == aim.tag() => b.recipient,
        Some(_) => return Err("Native Maat aim differs from its paid recipient receipt".into()),
        None => Recipient::Player,
    };
    let Some(round) =
        round.filter(|r| r.opponent.npc_id() == actor && r.active() && r.enemy_hp > 0)
    else {
        return Ok(true);
    };
    if s.health.hp == 0 || !reaches(s, actor, recipient, aim) {
        return Ok(true);
    }
    match recipient {
        Recipient::Player if dragoon_actions::targetable(s, recipient) => match aim {
            Aim::Ranged { eagle_eye } => maat_ranged_impact(s, round, eagle_eye),
            Aim::Samurai { strike } => maat_samurai_impact(s, round, strike),
        },
        Recipient::PlayerPet { .. } => pet_impact(s, round, aim, recipient)?,
        _ => {}
    }
    Ok(true)
}
