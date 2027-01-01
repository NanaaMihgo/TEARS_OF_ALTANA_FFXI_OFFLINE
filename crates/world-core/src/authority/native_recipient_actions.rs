//! Correct native event recipients, preserving existing paid controllers and
//! original hero/companion calculations. No substitute HP/status producer.
use super::*;
use crate::{
    nation_mission::finale::{
        self as finale,
        fountain::{self, Event},
    },
    native_recipient_packets::{self as packets, QueuedNativeHit},
    pets::{Owner, Recipient, Status, Target},
    puppetmaster_damage::{DamageFlavor, PacketRole},
    puppetmaster_effects::AttackKind,
};

fn position(s: &State, recipient: Recipient) -> Option<Vec3> {
    let (scene, population) = pet_actions::scene(s);
    match recipient {
        Recipient::Player => {}
        Recipient::Companion(_) if s.party_battle.placement_scene() == scene => {}
        Recipient::PlayerPet { .. } => {
            let pet = s.pets.player();
            if !pet.alive()
                || !pet.placed()
                || pet.owner() != Some(Owner::Player)
                || !pet.admits(recipient)
                || pet.scene() != scene
                || pet.population() != population
            {
                return None;
            }
        }
        _ => return None,
    }
    pet_actions::target_position(s, Target::Friendly(recipient))
}
fn fresh_defender(s: &State, source: u32) -> Option<Recipient> {
    if let Some(pet) = pet_actions::defender(s, source) {
        return pet.recipient().filter(|r| position(s, *r).is_some());
    }
    let recipient =
        super::party_defender_for(s, source).map_or(Recipient::Player, Recipient::Companion);
    position(s, recipient).map(|_| recipient)
}
impl State {
    /// Whom monster `id` is after in the fight it is in: the top of its
    /// enmity as the host has it. `None` for one that does not fight.
    pub fn monster_target(&self, id: u32) -> Option<Recipient> {
        self.round_for_actor(id)
            .filter(|r| r.active() && r.enemy_hp > 0)?;
        fresh_defender(self, id)
    }
}
fn friendly_snapshot(s: &State) -> Vec<Recipient> {
    pet_actions::friendly_recipients(s)
        .into_iter()
        .filter(|r| position(s, *r).is_some())
        .collect()
}
pub(super) fn secret_cone(s: &mut State, source: u32) -> Result<(), String> {
    packets::validate_definition()?;
    let Some(pose) = s.area_motion.pose(source) else {
        return Ok(());
    };
    let reaches = |s: &State, p: Vec3| {
        let delta = p - pose.position;
        delta.length() <= 8.
            && delta.y.abs() <= 3.
            && delta
                .xz()
                .normalize_or_zero()
                .dot(Vec2::new(pose.heading.sin(), pose.heading.cos()))
                >= std::f32::consts::FRAC_1_SQRT_2
            && s.collision
                .segment_hit(pose.position + Vec3::Y, p + Vec3::Y)
                .is_none()
    };
    let targets: Vec<_> = friendly_snapshot(s)
        .into_iter()
        .filter(|r| position(s, *r).is_some_and(|p| reaches(s, p)))
        .collect();
    for recipient in targets {
        if !position(s, recipient).is_some_and(|p| reaches(s, p)) {
            continue;
        }
        match recipient {
            Recipient::Player => super::secret_hurt(s, None, source, 250, true),
            Recipient::Companion(member) => super::secret_hurt(s, Some(member), source, 250, true),
            Recipient::PlayerPet { .. } => {
                let defender = pet_actions::fighter_with_effects(s, s.pets.player())?;
                let amount = crate::loadout::physical_damage(250, defender.defense);
                pet_actions::incoming_hits(
                    s,
                    vec![QueuedNativeHit {
                        enemy: source,
                        recipient,
                        action: packets::ACTION_SECRET_CONE,
                        attack: AttackKind::Special,
                        flavor: DamageFlavor::Unknown,
                        role: PacketRole::Primary,
                        amount,
                        area: true,
                    }],
                )?;
            }
            _ => {}
        }
    }
    Ok(())
}
pub(super) fn secret_ranged_shot(s: &mut State, source: u32) -> Result<(), String> {
    packets::validate_definition()?;
    let Some(recipient) = fresh_defender(s, source) else {
        return Ok(());
    };
    let Some(target) = position(s, recipient) else {
        return Ok(());
    };
    let Some(origin) = control_position(s, source) else {
        return Ok(());
    };
    if !pet_actions::reaches(s, origin, target, 25.) {
        return Ok(());
    }
    if matches!(recipient, Recipient::PlayerPet { .. }) {
        let Some(round) = s.round_for_actor(source).filter(|round| round.active()) else {
            return Ok(());
        };
        let from = Target::Enemy(source);
        let to = Target::Friendly(recipient);
        let mut attacker = crate::physical::enemy(s, round);
        attacker.accuracy = s.circuits_accuracy(
            from,
            s.mixed.control.accuracy(
                &s.battle_group.controls,
                source,
                crate::melee_skills::enemy_stat(70),
            ),
        );
        let defender = pet_actions::fighter_with_effects(s, s.pets.player())?;
        let (attacker, defender) = puppetmaster_feedback_actions::modify_pair(
            s,
            from,
            to,
            AttackKind::Ranged,
            attacker,
            defender,
        )?;
        let chance = crate::melee_skills::hit_rate(
            attacker.accuracy,
            defender.evasion,
            attacker.level,
            defender.level,
        );
        let landed = bard_sleep_actions::pet_asleep(s, s.pets.player())
            || puppetmaster_damage_actions::roll_accuracy(s, from, to, chance);
        if !landed {
            puppetmaster_feedback_actions::record_hit(
                s,
                from,
                to,
                crate::puppetmaster_feedback::HitOutcome::Miss,
            )?;
            s.battle.push(
                s.clock.ticks(),
                crate::battle::Kind::PetHit {
                    pet: recipient,
                    target: from,
                    amount: 0,
                    outgoing: false,
                },
            );
            return Ok(());
        }
        if !position(s, recipient).is_some_and(|p| pet_actions::reaches(s, origin, p, 25.)) {
            return Ok(());
        }
        let amount = crate::loadout::physical_damage(800, defender.defense);
        return pet_actions::incoming_hits(
            s,
            vec![QueuedNativeHit {
                enemy: source,
                recipient,
                action: packets::ACTION_SECRET_EAGLE,
                attack: AttackKind::Ranged,
                flavor: DamageFlavor::Unknown,
                role: PacketRole::Primary,
                amount,
                area: false,
            }],
        );
    }
    let (evasion, level) = match recipient {
        Recipient::Player => (
            s.player_evasion(),
            crate::melee_skills::career_level(s.career),
        ),
        Recipient::Companion(member) => (
            crate::melee_skills::npc_evasion(
                crate::party_battle::job(member),
                s.party_battle.level(),
            ),
            s.party_battle.level(),
        ),
        _ => return Ok(()),
    };
    let evasion = match recipient {
        Recipient::Player => s.tactical.abilities.evasion(0, evasion),
        Recipient::Companion(member) => s.tactical.abilities.evasion(member as u8, evasion),
        _ => evasion,
    };
    let accuracy = s.circuits_accuracy(
        Target::Enemy(source),
        s.mixed.control.accuracy(
            &s.battle_group.controls,
            source,
            crate::melee_skills::enemy_stat(70),
        ),
    );
    let chance = crate::melee_skills::hit_rate(accuracy, evasion, 70, level);
    if !s.circuits_roll_accuracy(Target::Enemy(source), chance) {
        return Ok(());
    }
    // Hate, movement or generation changes cannot manufacture another target
    // between this actual impact selection and the HP sink.
    if !position(s, recipient).is_some_and(|p| pet_actions::reaches(s, origin, p, 25.)) {
        return Ok(());
    }
    match recipient {
        Recipient::Player => super::secret_hurt(s, None, source, 800, false),
        Recipient::Companion(member) => super::secret_hurt(s, Some(member), source, 800, false),
        _ => {}
    }
    Ok(())
}

pub(super) fn fountain_context_recipient(s: &State) -> Option<Recipient> {
    let source = finale::SEA_MONKS[1];
    if let Some((spell, _, actor)) = s.fountain.paid_cast() {
        // Existing casts with no PCR retain their actual saved legacy center.
        // A captured stale generation remains the selected identity; it never
        // causes a fresh hate query or implicit Hero replacement.
        if let Some(row) = s.pets.cast_bindings().find(|row| row.caster == source) {
            return (row.spell == spell.native_id()).then_some(row.recipient);
        }
        return if actor == 0 {
            Some(Recipient::Player)
        } else {
            crate::party::Member::decode(actor)
                .ok()
                .map(Recipient::Companion)
        };
    }
    fresh_defender(s, source)
}
fn cancel_fountain(s: &mut State) {
    if let Some(event) = s.fountain.cancel_cast() {
        s.battle
            .push(s.clock.ticks(), crate::battle::Kind::Fountain(event));
    }
    s.pets.clear_cast(finale::SEA_MONKS[1]);
}
pub(super) fn fountain_event(
    s: &mut State,
    event: Event,
    candidate: Option<Recipient>,
) -> Result<bool, String> {
    packets::validate_definition()?;
    let source = finale::SEA_MONKS[1];
    match event {
        Event::Cast(spell, _) => {
            let Some(recipient) = candidate.filter(|r| position(s, *r).is_some()) else {
                cancel_fountain(s);
                return Ok(true);
            };
            if s.pets
                .bind_cast(source, spell.native_id(), 0, recipient)
                .is_err()
            {
                cancel_fountain(s);
            }
            Ok(true)
        }
        Event::Interrupted => {
            s.pets.clear_cast(source);
            Ok(true)
        }
        Event::Resolve(spell, actor) => {
            let binding = s.pets.cast_bindings().find(|row| row.caster == source);
            s.pets.clear_cast(source);
            let recipient = if let Some(row) = binding {
                if row.spell != spell.native_id() {
                    return Ok(true);
                }
                row.recipient
            } else if actor == 0 {
                Recipient::Player
            } else if let Ok(member) = crate::party::Member::decode(actor) {
                Recipient::Companion(member)
            } else {
                return Ok(true);
            };
            let Some(center) = position(s, recipient) else {
                return Ok(true);
            };
            let Some(origin) = control_position(s, source) else {
                return Ok(true);
            };
            if !s
                .round_for_actor(source)
                .is_some_and(|r| r.active() && r.enemy_hp > 0)
                || !pet_actions::reaches(s, origin, center, fountain::RANGE)
            {
                return Ok(true);
            }
            let targets: Vec<_> = friendly_snapshot(s)
                .into_iter()
                .filter(|r| {
                    position(s, *r)
                        .is_some_and(|p| super::area_targets::within(center, p, fountain::RADIUS))
                })
                .collect();
            for recipient in targets {
                if !position(s, recipient)
                    .is_some_and(|p| super::area_targets::within(center, p, fountain::RADIUS))
                {
                    continue;
                }
                match recipient {
                    Recipient::Player => {
                        s.apply_affliction(0, spell.effect(), spell.duration());
                    }
                    Recipient::Companion(member) => {
                        s.apply_affliction(member as u8, spell.effect(), spell.duration());
                    }
                    Recipient::PlayerPet { .. } => {
                        s.pets.player_mut().apply_status(
                            match spell {
                                fountain::Spell::Silencega => Status::Silence,
                                fountain::Spell::Paralyga => Status::Paralyze,
                            },
                            spell.duration(),
                            0,
                        );
                        puppetmaster_toolkit_actions::reconcile(s)?;
                    }
                    _ => {}
                }
            }
            Ok(true)
        }
        _ => Ok(false),
    }
}
