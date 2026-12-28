//! Physical impacts involving the independent pet actors. Native owner rounds
//! are never substitutes for the pet's HP, defense, control, or threat ledger.
use super::*;
use crate::puppetmaster_effects::AttackKind;
use crate::{
    melee_skills::Skill,
    pets::{Owner, Pending, Recipient, Target},
};

fn percent(amount: u16, percent: u16) -> u16 {
    (u32::from(amount) * u32::from(percent) / 100).min(u32::from(u16::MAX)) as u16
}

fn damage_hate_for(state: &State, recipient: Recipient, actual: u16) -> u16 {
    if !state.party_abilities.enabled() || actual == 0 {
        return 0;
    }
    let actor = match recipient {
        Recipient::Player => 0,
        Recipient::Companion(member) => member as u8,
        _ => return actual,
    };
    // These are the existing native enmity_damage modifiers, in their native
    // truncation order. Subtle Blow's authored enmity policy is retained here.
    let damage = if actor == 0 && state.party_battle.traits.enabled() {
        crate::job_traits::reduce(
            actual,
            crate::job_traits::percent(state.career, crate::job_traits::Trait::SubtleBlow),
        )
    } else {
        actual
    };
    let damage = if state
        .real_magic
        .complete_effects()
        .has(u32::from(actor), crate::spellbook::Spell::Auspice)
    {
        crate::job_traits::reduce(damage, 10)
    } else {
        damage
    };
    if actor == 0 {
        state.dark_knight.enmity(
            state.career,
            state.scale_enmity(damage),
            state.dark_knight_rewards.merits(),
        )
    } else {
        damage
    }
}

pub(super) fn physical_damage_hate(state: &State, actual: u16) -> u16 {
    damage_hate_for(state, Recipient::Player, actual)
}

/// A single actual damage impact may break the original generation's Bind.
/// Zero, absorption, stale generations and an unbound/dead pet draw no RNG.
pub(super) fn physical_bind_break(state: &mut State, recipient: Recipient, actual: u16) {
    if actual == 0 || !state.tactical.skills.enabled() {
        return;
    }
    let bound = match recipient {
        Recipient::PlayerPet { .. } => {
            state.pets.player().admits(recipient)
                && state.pets.player().remaining(crate::pets::Status::Bind) > 0
        }
        Recipient::HostilePet { .. } => {
            state.pets.hostile().admits(recipient)
                && state.pets.hostile().remaining(crate::pets::Status::Bind) > 0
        }
        _ => false,
    };
    if bound && state.tactical.skills.roll(50) {
        match recipient {
            Recipient::PlayerPet { .. } => {
                state
                    .pets
                    .player_mut()
                    .clear_status(crate::pets::Status::Bind);
            }
            Recipient::HostilePet { .. } => {
                state
                    .pets
                    .hostile_mut()
                    .clear_status(crate::pets::Status::Bind);
            }
            _ => {}
        }
    }
}

/// The shared positive physical-hit callback. Requested damage has already had
/// its accuracy/pDIF roll; this function never repeats that roll or awards TP.
pub(super) fn player_physical_impact(
    state: &mut State,
    recipient: Recipient,
    requested: u16,
    normal_melee: bool,
) -> Result<u16, String> {
    player_physical_impact_with_action(
        state,
        recipient,
        requested,
        normal_melee,
        if normal_melee { 1 } else { 0 },
    )
}
pub(super) fn player_physical_impact_with_action(
    state: &mut State,
    recipient: Recipient,
    requested: u16,
    normal_melee: bool,
    action: u16,
) -> Result<u16, String> {
    Ok(player_physical_impact_outcome_with_action(
        state,
        recipient,
        requested,
        normal_melee,
        action,
    )?
    .actual)
}
pub(super) fn player_physical_impact_outcome_with_action(
    state: &mut State,
    recipient: Recipient,
    requested: u16,
    normal_melee: bool,
    action: u16,
) -> Result<crate::puppetmaster_feedback::DamageOutcome, String> {
    player_physical_impact_packet(
        state,
        recipient,
        requested,
        normal_melee,
        action,
        false,
        false,
    )
}
pub(super) fn player_physical_impact_outcome_with_action_area(
    state: &mut State,
    recipient: Recipient,
    requested: u16,
    normal_melee: bool,
    action: u16,
    area: bool,
) -> Result<crate::puppetmaster_feedback::DamageOutcome, String> {
    player_physical_impact_packet(
        state,
        recipient,
        requested,
        normal_melee,
        action,
        false,
        area,
    )
}
fn player_physical_impact_packet(
    state: &mut State,
    recipient: Recipient,
    requested: u16,
    normal_melee: bool,
    action: u16,
    reactive: bool,
    area: bool,
) -> Result<crate::puppetmaster_feedback::DamageOutcome, String> {
    let pet = state.pets.hostile();
    if requested == 0 || state.health.hp == 0 || !pet.admits(recipient)
        || !dragoon_actions::targetable(state,Recipient::Player)
        || !dragoon_actions::targetable(state,recipient)
        || !pet.owner().is_some_and(|o| matches!(o, Owner::Hostile(owner) if state.round_for_actor(owner).is_some_and(|r| r.active() && r.enemy_hp > 0))) {
        return Ok(crate::puppetmaster_feedback::DamageOutcome::default());
    }
    let requested = percent(requested, pet.incoming_physical_percent());
    let requested = puppetmaster_actions::incoming_damage(state, pet, requested, false);
    let flavor = if state
        .inventory
        .equipped(crate::loadout::Slot::Sub)
        .is_none_or(|item| crate::shield_gear::kind(item).is_some())
    {
        crate::puppetmaster_damage_catalog::weapon_family(crate::melee_skills::weapon(
            state.inventory,
        ))
    } else {
        crate::puppetmaster_damage::DamageFlavor::Unknown
    };
    let mut incoming = crate::puppetmaster_effects::Incoming {
        attack: if reactive && state.puppetmaster_triggers.adopted() {
            AttackKind::Unknown
        } else if normal_melee {
            AttackKind::Melee
        } else {
            AttackKind::Special
        },
        event: state.clock.ticks().saturating_add(1),
        source: Some(Target::Friendly(Recipient::Player)),
        action,
        kind: crate::puppetmaster_effects::DamageKind::Physical,
        amount: requested,
        area,
        // PAX classifies actual counters separately; prior policies retain
        // their committed normal-hit behavior.
        retaliation: reactive && state.puppetmaster_triggers.adopted(),
    };
    let (mut outcome, sacrifice) =
        if state.puppetmaster_effects.adopted() && puppetmaster_actions::compatible(state, true) {
            // Preview the base component without publishing its shadow or Earth
            // consumption. prepare_hit changes only these two copied ledgers.
            // Souleater requires actual base HP damage, and the combined impact
            // must pass lethal rescue and reflection exactly once.
            let ledgers = (
                state.puppetmaster,
                state.puppetmaster_effects,
                state.puppetmaster_triggers,
            );
            let prepared = puppetmaster_effects_actions::prepare_hit_v2(
                state,
                pet,
                crate::puppetmaster_damage::IncomingV2 {
                    base: incoming,
                    flavor,
                    role: crate::puppetmaster_damage::PacketRole::Primary,
                },
            );
            let mut preview = pet;
            let base = preview.receive_damage(prepared.amount);
            state.puppetmaster = ledgers.0;
            state.puppetmaster_effects = ledgers.1;
            state.puppetmaster_triggers = ledgers.2;
            let sacrifice = state
                .dark_knight
                .landed_sacrifice(state.career, state.health.hp, base);
            incoming.amount = requested.saturating_add(percent(
                sacrifice.bonus_damage,
                pet.incoming_physical_percent(),
            ));
            (
                pet_actions::apply_pet_damage_outcome_v2(
                    state,
                    pet,
                    crate::puppetmaster_damage::IncomingV2 {
                        base: incoming,
                        flavor,
                        role: crate::puppetmaster_damage::PacketRole::Primary,
                    },
                )?,
                sacrifice,
            )
        } else {
            let base = pet_actions::apply_pet_damage_outcome_v2(
                state,
                pet,
                crate::puppetmaster_damage::IncomingV2 {
                    base: incoming,
                    flavor,
                    role: crate::puppetmaster_damage::PacketRole::Primary,
                },
            )?;
            if base.actual == 0 {
                return Ok(base);
            }
            let sacrifice =
                state
                    .dark_knight
                    .landed_sacrifice(state.career, state.health.hp, base.actual);
            let extra = state.pets.hostile_mut().receive_damage(percent(
                sacrifice.bonus_damage,
                pet.incoming_physical_percent(),
            ));
            (
                crate::puppetmaster_feedback::DamageOutcome {
                    actual: base.actual.saturating_add(extra),
                    ..base
                },
                sacrifice,
            )
        };
    let actual = outcome.actual;
    if actual == 0 {
        return Ok(outcome);
    }
    state.health.hp = state.health.hp.saturating_sub(sacrifice.hp_cost);
    let healed = if normal_melee {
        state.dark_knight.blood_healing(
            actual,
            state.resource_caps().hp.saturating_sub(state.health.hp),
            true,
        )
    } else {
        0
    };
    state.health.hp = state
        .health
        .hp
        .saturating_add(healed)
        .min(state.resource_caps().hp);
    if healed > 0 {
        state.battle.push(
            state.clock.ticks(),
            crate::battle::Kind::Healed {
                amount: healed,
                source: crate::battle::Source::Strike,
            },
        );
    }
    state.party_battle.player_hit(actual);
    physical_bind_break(state, recipient, actual);
    if state.pets.hostile().alive() {
        let threat = physical_damage_hate(state, actual);
        if threat > 0 {
            state.pets.hostile_mut().enmity_recipient(
                Recipient::Player,
                threat.saturating_mul(2),
                threat.saturating_mul(6),
            )?;
        }
    }
    sync_player_hp(state);
    outcome.actual = actual;
    Ok(outcome)
}

/// Consume queued normal melee rolls once, using actual HP damage for all
/// native attacker callbacks and the independently owned defender's TP.
pub(super) fn settle_player_melee_hits(
    state: &mut State,
    hits: Vec<(Recipient, u16)>,
) -> Result<(), String> {
    for (recipient, requested) in hits {
        let pet = state.pets.hostile();
        if !pet.admits(recipient) || state.health.hp == 0 {
            continue;
        }
        let actual = player_physical_impact(state, recipient, requested, true)?;
        let extra_magic = super::pet_offense::normal_melee_magic_bonus(state, recipient, actual)?;
        if actual > 0 {
            state.pets.hostile_mut().grant_tp(100);
        }
        let delay = state.strike_delay();
        let bonus = crate::merits::percent(
            state.career,
            state.merits,
            crate::merits::Group2::Invigorate,
        );
        samurai_normal_tp(
            (store_tp_bonus(state), &mut state.tactical),
            state.samurai,
            state.career,
            true,
            actual,
            delay,
            bonus,
        );
        if actual > 0 && state.tactical.skills.enabled() {
            let skill = crate::melee_skills::weapon(state.inventory);
            let gain = state
                .tactical
                .skills
                .train(state.career, skill, pet.level());
            if gain > 0 {
                state.battle.push(
                    state.clock.ticks(),
                    crate::battle::Kind::SkillUp {
                        skill,
                        total: state.tactical.skills.raw(skill),
                        gain,
                    },
                );
            }
        }
        if !state.tactical.skills.enabled() {
            let studies = [
                (
                    state
                        .sword_study
                        .hit(state.career, state.inventory.weapon, actual),
                    crate::battle::Kind::LearnedFastBlade,
                ),
                (
                    state
                        .dagger_study
                        .hit(state.career, state.inventory.weapon, actual),
                    crate::battle::Kind::LearnedWaspSting,
                ),
                (
                    state
                        .hand_study
                        .hit(state.career, state.inventory.weapon, actual),
                    crate::battle::Kind::LearnedCombo,
                ),
                (
                    state
                        .staff_study
                        .hit(state.career, state.inventory.weapon, actual),
                    crate::battle::Kind::LearnedHeavySwing,
                ),
            ];
            for (learned, event) in studies {
                if learned {
                    state.battle.push(state.clock.ticks(), event);
                }
            }
        }
        state.battle.push(
            state.clock.ticks(),
            crate::battle::Kind::PetHit {
                pet: recipient,
                target: Target::Friendly(Recipient::Player),
                amount: actual.saturating_add(extra_magic),
                outgoing: false,
            },
        );
    }
    pet_actions::settle_lifecycle(state)
}

pub(super) fn defense_profile(
    state: &State,
    source: crate::pets::State,
    recipient: Recipient,
) -> crate::physical::DefenseProfile {
    let (actor, job, level, weapon, position, heading, engaged, player) = match recipient {
        Recipient::Player => (
            0,
            state.career.main().unwrap(),
            crate::melee_skills::career_level(state.career),
            crate::melee_skills::weapon(state.inventory),
            state.player.position,
            state.player.heading,
            state.auto_attack.is_some()
                || state
                    .practice
                    .is_some_and(|r| r.active() && r.player_swing.is_some()),
            true,
        ),
        Recipient::Companion(m) => {
            let actor = state.party_battle.actor(m);
            let job = crate::party_battle::job(m);
            (
                m as u8,
                job,
                state.party_battle.level(),
                crate::melee_skills::npc_weapon(job),
                actor.position,
                actor.heading,
                actor.placed && state.party_battle.order() == crate::party_battle::Order::Assist,
                false,
            )
        }
        _ => return Default::default(),
    };
    if !state.tactical.skills.defense_enabled() {
        return Default::default();
    }
    let shield = if player {
        state
            .inventory
            .loadout
            .get(crate::loadout::Slot::Sub)
            .filter(|i| state.inventory.count(*i) > 0)
            .and_then(|i| {
                crate::shield_gear::kind(i).zip(crate::loadout::definition(i).map(|d| d.defense))
            })
    } else {
        None
    };
    let facing = crate::physical::defense_facing(position, heading, source.position());
    let skills = Skill::DEFENSIVE.map(|skill| {
        if player {
            state.tactical.skills.effective(state.career, skill)
        } else {
            crate::defensive_skills::cap(job, level, skill)
        }
    });
    let native = Skill::DEFENSIVE.map(|skill| {
        if player {
            crate::melee_skills::active_cap(state.career, skill) > 0
        } else {
            crate::defensive_skills::cap(job, level, skill) > 0
        }
    });
    let eligible = std::array::from_fn(|i| {
        facing
            && native[i]
            && match Skill::DEFENSIVE[i] {
                Skill::Guard => engaged && weapon == Skill::HandToHand,
                Skill::Parry => engaged && weapon != Skill::HandToHand,
                Skill::Shield => shield.is_some(),
                _ => false,
            }
    });
    crate::physical::DefenseProfile {
        recipient: u32::from(actor),
        skills,
        eligible,
        shield,
        parry_bonus: 0,
    }
}

fn hurt_source(
    state: &mut State,
    source: crate::pets::State,
    amount: u16,
    actor: Recipient,
    generate_hate: bool,
) -> Result<u16, String> {
    if source
        .recipient()
        .is_none_or(|r| !dragoon_actions::targetable(state, r))
    {
        return Ok(0);
    }
    if !state
        .pets
        .hostile()
        .admits(source.recipient().ok_or("Missing hostile pet source")?)
    {
        return Ok(0);
    }
    let amount = puppetmaster_actions::incoming_damage(state, state.pets.hostile(), amount, false);
    let actual = pet_actions::apply_pet_damage(
        state,
        state.pets.hostile(),
        crate::puppetmaster_effects::Incoming {
            attack: AttackKind::Unknown,
            event: state.clock.ticks().saturating_add(1),
            source: Some(Target::Friendly(actor)),
            action: 501,
            kind: crate::puppetmaster_effects::DamageKind::Physical,
            amount,
            area: false,
            retaliation: true,
        },
    )?;
    if actual > 0 {
        physical_bind_break(state, source.recipient().unwrap(), actual);
        let threat = if generate_hate {
            damage_hate_for(state, actor, actual)
        } else {
            0
        };
        if state.pets.hostile().alive() && threat > 0 {
            state.pets.hostile_mut().enmity_recipient(
                actor,
                threat.saturating_mul(2),
                threat.saturating_mul(6),
            )?;
        }
        state.battle.push(
            state.clock.ticks(),
            crate::battle::Kind::PetHit {
                pet: source.recipient().unwrap(),
                target: Target::Friendly(actor),
                amount: actual,
                outgoing: false,
            },
        );
    }
    Ok(actual)
}

#[derive(Clone, Copy)]
enum ReactiveStrike {
    ThirdEye,
    Counter,
    Retaliation,
}

fn counter_source(
    state: &mut State,
    source: crate::pets::State,
    kind: ReactiveStrike,
) -> Result<(), String> {
    if state.health.hp == 0
        || !state.pets.hostile().alive()
        || !dragoon_actions::targetable(state, Recipient::Player)
        || source
            .recipient()
            .is_none_or(|r| !dragoon_actions::targetable(state, r))
    {
        return Ok(());
    }
    let attacker = crate::physical::player(state);
    let defender = pet_actions::fighter_with_effects(state, state.pets.hostile())?;
    let chance = crate::melee_skills::hit_rate(
        attacker.accuracy,
        defender.evasion,
        attacker.level,
        defender.level,
    );
    if !state.tactical.skills.roll(chance) {
        return Ok(());
    }
    let amount = crate::physical::resolve(attacker, defender, &mut state.tactical.skills);
    let amount = match kind {
        ReactiveStrike::ThirdEye => amount,
        ReactiveStrike::Counter => {
            crate::merits::counter_damage(state.career, state.merits, amount)
        }
        ReactiveStrike::Retaliation => crate::support_abilities::retaliation_counter(
            crate::merits::counter_damage(state.career, state.merits, amount),
        ),
    };
    let actual = player_physical_impact_packet(
        state,
        source.recipient().unwrap(),
        amount,
        true,
        1,
        true,
        false,
    )?
    .actual;
    if actual > 0 {
        state.pets.hostile_mut().grant_tp(100);
    }
    state.battle.push(
        state.clock.ticks(),
        crate::battle::Kind::PetHit {
            pet: source.recipient().unwrap(),
            target: Target::Friendly(Recipient::Player),
            amount: actual,
            outgoing: false,
        },
    );
    Ok(())
}

/// The NPC pet's physical pipeline, called before its legacy hit/damage draw.
/// Caller owns the source's outgoing TP, victim threat loss and one hit log.
pub(super) fn npc_physical_impact(
    state: &mut State,
    source: crate::pets::State,
    pending: Pending,
) -> Result<(u16, bool), String> {
    let current = state.pets.hostile();
    let Some(source_recipient) = source.recipient() else {
        return Ok((0, false));
    };
    let Some(Owner::Hostile(owner)) = source.owner() else {
        return Ok((0, false));
    };
    let Target::Friendly(recipient) = pending.target else {
        return Ok((0, false));
    };
    let foot_kick = pending.action == 100
        && current.profile_reference() == Some(crate::pets::profile(6)?.reference)
        && owner == crate::limit_break::stars::BEASTMASTER_MAAT
        && state.maat.beastmaster_pet_generation() == Some(current.generation())
        && pending.paid_tp == 1000
        && pending.paid_mp == 0
        && current.recast(0) > 0;
    let modern = state.tactical.skills.enabled() && state.party_battle.physical.enabled();
    let legacy_wyvern = current.kind() == Some(crate::pets::Kind::Wyvern)
        && state.maat.job() == Some(crate::jobs::Job::Dragoon)
        && state.maat.dragoon_pet_generation() == Some(current.generation())
        && pending.action == 1;
    if !modern && !legacy_wyvern
        || !current.admits(source_recipient)
        || !dragoon_actions::targetable(state, source_recipient)
        || super::bard_sleep_actions::pet_blocked(state, current)
        || pending.remaining != 0
        || (pending.action != 1 && !foot_kick)
        || pending.generation != current.generation()
        || pending.scene != pet_actions::scene(state).0
        || current.scene() != pending.scene
        || !state
            .round_for_actor(owner)
            .is_some_and(|r| r.active() && r.enemy_hp > 0)
        || !pet_actions::target_position(state, pending.target).is_some_and(|p| {
            let reach = pet_actions::melee_reach(pending.target);
            pet_actions::reaches(state, current.position(), p, reach)
        })
    {
        return Ok((0, false));
    }
    let attacker = pet_actions::fighter_with_effects(state, current)?;
    let defender = match recipient {
        Recipient::Player if state.health.hp > 0 => crate::physical::player(state),
        Recipient::Companion(m)
            if state.career.party().members().any(|n| n == m)
                && state.party_battle.actor(m).hp > 0 =>
        {
            crate::physical::companion(state, m)
        }
        Recipient::PlayerPet { .. } if state.pets.player().admits(recipient) => {
            pet_actions::fighter_with_effects(state, state.pets.player())?
        }
        _ => return Ok((0, false)),
    };
    let actor = match recipient {
        Recipient::Player => Some(0),
        Recipient::Companion(m) => Some(m as u8),
        _ => None,
    };
    if defender.immune || actor.is_some_and(|a| state.special.actor(a).dodges_melee()) {
        return Ok((0, false));
    }
    let chance = crate::melee_skills::hit_rate(
        attacker.accuracy,
        defender.evasion,
        attacker.level,
        defender.level,
    );
    if modern && current.kind() == Some(crate::pets::Kind::Wyvern) {
        let circle = state.dragoon.circle_remaining() > 0
            && pet_actions::target_position(state, pending.target)
                .is_some_and(|p| pet_actions::reaches(state, state.player.position, p, 10.));
        let chance = if circle {
            25
        } else if recipient == Recipient::Player {
            crate::dragoon::dragon_killer(state.career)
        } else {
            0
        };
        if chance > 0 && state.tactical.skills.roll(chance) {
            return Ok((0, false));
        }
    }
    if modern && !state.tactical.skills.roll(chance) {
        return Ok((0, false));
    }
    let profile = defense_profile(state, current, recipient);
    let outcome = if modern {
        crate::physical::resolve_defended(attacker, defender, profile, &mut state.tactical.skills)
    } else {
        // The private legacy trial still has a real autonomous wyvern before
        // shared numeric adoption; this deterministic profile fallback never
        // mutates the disabled saved skill RNG.
        crate::physical::DefenseOutcome {
            damage: attacker.damage,
            defense: None,
            shield_blocked: 0,
        }
    };
    defense_contact(state, current, recipient, outcome)?;
    let amount = percent(outcome.damage, current.outgoing_physical_percent());
    let amount = if foot_kick {
        percent(amount, 120)
    } else {
        amount
    };
    let amount = if recipient == Recipient::Player {
        state.gear_taken(
            state.paladin.incoming_physical(amount),
            crate::gear_mods::Mod::PhysicalTaken,
        )
    } else {
        amount
    };
    if avoid_contact(state, current, recipient, amount)? {
        return Ok((0, false));
    }
    let before_tp = match recipient {
        Recipient::Player => state.tactical.amount(),
        Recipient::Companion(m) => state.party_battle.actor(m).tp,
        Recipient::PlayerPet { .. } => state.pets.player().tp(),
        _ => 0,
    };
    let actual = match recipient {
        Recipient::Player => {
            let actual = hurt_player(state, amount);
            samurai_normal_tp(
                (store_tp_bonus(state), &mut state.tactical),
                state.samurai,
                state.career,
                false,
                actual,
                current.profile()?.cycle,
                0,
            );
            actual
        }
        Recipient::Companion(m) => {
            let amount = complete_spells::mitigate(state, m as u8, amount);
            let amount = summoner_incoming(&mut state.summoner_wards, m as u8, amount);
            let event =
                state
                    .party_battle
                    .hurt_physical(m, amount, state.tactical.skills.enabled());
            state.battle.push(
                state.clock.ticks(),
                crate::battle::Kind::CompanionAction(event),
            );
            let actual = match event {
                crate::party_battle::Event::Hurt(_, n) => n,
                _ => 0,
            };
            if actual > 0 {
                wake_enemy_magic_target(state, m as u8);
            }
            actual
        }
        Recipient::PlayerPet { .. } => {
            let amount = percent(amount, state.pets.player().incoming_physical_percent());
            let actual = beastmaster_actions::hurt_player_pet_from(
                state,
                amount,
                false,
                source.recipient().map(Target::Friendly),
                pending.action,
                if foot_kick {
                    AttackKind::Special
                } else {
                    AttackKind::Melee
                },
                false,
            )?;
            physical_bind_break(state, recipient, actual);
            if actual > 0 {
                state.pets.player_mut().grant_tp(100);
            }
            actual
        }
        _ => 0,
    };
    if current.kind() == Some(crate::pets::Kind::Wyvern) && actual > 0 {
        match recipient {
            Recipient::Player => {
                let after = state.tactical.amount();
                let gain = after.saturating_sub(before_tp);
                state.tactical.clear();
                state
                    .tactical
                    .weapon_skill_return(before_tp + gain * 75 / 100);
            }
            Recipient::Companion(m) => {
                let gain = state.party_battle.actor(m).tp.saturating_sub(before_tp);
                state.party_battle.withdraw_tp(m, gain - gain * 75 / 100);
            }
            Recipient::PlayerPet { .. } => {
                let gain = state.pets.player().tp().saturating_sub(before_tp);
                state.pets.player_mut().spend_tp(gain - gain * 75 / 100);
            }
            _ => {}
        }
    }
    physical_reactions(state, current, recipient, actual)?;
    sync_player_hp(state);
    Ok((actual, recipient == Recipient::Player && actual > 0))
}

pub(super) fn defense_contact(
    state: &mut State,
    current: crate::pets::State,
    recipient: Recipient,
    outcome: crate::physical::DefenseOutcome,
) -> Result<(), String> {
    if let Some(skill) = outcome.defense {
        let gain = if recipient == Recipient::Player {
            state
                .tactical
                .skills
                .train(state.career, skill, current.level())
        } else {
            0
        };
        if gain > 0 {
            state.battle.push(
                state.clock.ticks(),
                crate::battle::Kind::SkillUp {
                    skill,
                    total: state.tactical.skills.raw(skill),
                    gain,
                },
            );
        }
        if recipient == Recipient::Player && skill == Skill::Shield {
            if !state.samurai.active(crate::samurai::Ability::MeikyoShisui) {
                state.tactical.weapon_skill_return(shield_mastery_tp(state));
            }
            let reflected = state.paladin.shield_reflection(outcome.shield_blocked);
            let _ = hurt_source(state, current, reflected, Recipient::Player, true)?;
        }
    }
    Ok(())
}
pub(super) fn avoid_contact(
    state: &mut State,
    current: crate::pets::State,
    recipient: Recipient,
    amount: u16,
) -> Result<bool, String> {
    if recipient == Recipient::Player {
        let eye = state.gear_chance(crate::gear_mods::Mod::EyeCounter);
        let avoid = samurai_anticipate(
            &mut state.samurai,
            state.career,
            crate::loadout::two_handed_weapon(state.inventory.weapon),
            amount > 0,
            Some(eye),
            &mut state.tactical.skills,
        );
        if avoid.avoided {
            if avoid.counter {
                counter_source(state, current, ReactiveStrike::ThirdEye)?;
            }
            return Ok(true);
        }
        if amount > 0 {
            if let Some(remaining) = state.real_magic.effects.consume_blink_shadow(0) {
                state.battle.push(
                    state.clock.ticks(),
                    crate::battle::Kind::BlinkAbsorbed { remaining },
                );
                return Ok(true);
            }
        }
    }
    Ok(false)
}
pub(super) fn physical_reactions(
    state: &mut State,
    current: crate::pets::State,
    recipient: Recipient,
    actual: u16,
) -> Result<(), String> {
    let modern = state.tactical.skills.enabled() && state.party_battle.physical.enabled();
    let actor = match recipient {
        Recipient::Player => Some(0),
        Recipient::Companion(m) => Some(m as u8),
        _ => None,
    };
    if actual > 0 && recipient == Recipient::Player {
        state.dark_magic.cancel();
        if state.health.hp > 0 {
            // Consume only reflected HP actually removed from this exact pet.
            let reflected = if state.dark_magic.dread_remaining() > 0 {
                actual
                    .min(state.dark_magic.dread_pool())
                    .min(state.pets.hostile().hp())
            } else {
                0
            };
            let reflected = hurt_source(state, current, reflected, Recipient::Player, false)?;
            let paid = state
                .dark_magic
                .claim_dread(reflected, reflected, false, true);
            let healed = paid.min(state.resource_caps().hp.saturating_sub(state.health.hp));
            state.health.hp = state.health.hp.saturating_add(healed);
            if healed > 0 {
                state.battle.push(
                    state.clock.ticks(),
                    crate::battle::Kind::Healed {
                        amount: healed,
                        source: crate::battle::Source::Real(crate::spellbook::Spell::Drain),
                    },
                );
            }
            let counter = if state.party_battle.traits.enabled() {
                crate::job_traits::chance(state.career, crate::job_traits::Trait::Counter)
            } else {
                0
            }
            // Gated Avenger's Roll and the Counter gifts (main job at 99).
            .saturating_add(
                state
                    .corsair_roll
                    .strength(crate::corsair_rolls::Effect::Counter),
            )
            .saturating_add(
                state
                    .merits
                    .job_points
                    .gift_bonus(crate::job_points::modifier::COUNTER, state.career)
                    .min(100) as u8,
            )
            .saturating_add(state.gear_chance(crate::gear_mods::Mod::Counter));
            if modern
                && state.pets.hostile().alive()
                && counter > 0
                && state.tactical.skills.roll(counter)
            {
                counter_source(state, current, ReactiveStrike::Counter)?;
            }
            if state.support_abilities.retaliating() {
                counter_source(state, current, ReactiveStrike::Retaliation)?;
            }
            if modern
                && state.paladin.status_resistance() < 100
                && !state.summoner_wards.status_guard(0)
            {
                if state.party_battle.traits.enabled() {
                    trait_virus(
                        &mut state.party_battle.traits,
                        state.career,
                        true,
                        crate::job_traits::VIRUS_CHANCE,
                        &mut state.tactical.skills,
                    );
                }
                if state.party_battle.traits_extra.enabled() {
                    crate::job_traits_extra::trait_petrify(
                        &mut state.party_battle.traits_extra,
                        state.career,
                        true,
                        crate::job_traits_extra::PETRIFY_CHANCE,
                        &mut state.tactical.skills,
                    );
                    crate::job_traits_extra::trait_gravity(
                        &mut state.party_battle.traits_extra,
                        state.career,
                        true,
                        crate::job_traits_extra::GRAVITY_CHANCE,
                        &mut state.tactical.skills,
                    );
                }
            }
        }
    }
    if actual > 0 {
        if let Some(actor) = actor {
            if let Some(effect) = state.real_magic.complete_effects().at(u32::from(actor), 8) {
                if let Ok(spell) = crate::spellbook::Spell::decode(effect.spell) {
                    let _ = hurt_source(state, current, effect.strength, recipient, true)?;
                    if state.pets.hostile().alive() {
                        if spell == crate::spellbook::Spell::IceSpikes {
                            state.pets.hostile_mut().apply_status(
                                crate::pets::Status::Paralyze,
                                8,
                                0,
                            );
                        }
                        if spell == crate::spellbook::Spell::ShockSpikes {
                            state
                                .pets
                                .hostile_mut()
                                .apply_status(crate::pets::Status::Stun, 2, 0);
                        }
                    }
                }
            }
        }
    }
    sync_player_hp(state);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{dark_knight::Ability as DarkAbility, jobs::Job, pets::Admission};

    fn send(h: &mut Authority, command: Command) -> bool {
        h.receive(
            &Request {
                sequence: h.next_sequence(),
                command,
            }
            .encode()
            .unwrap(),
        )
        .unwrap()
    }

    fn admit_hostile(h: &mut Authority) -> Recipient {
        let owner = h
            .state
            .area
            .as_ref()
            .unwrap()
            .actors()
            .iter()
            .find(|a| a.role == crate::area::Role::Hostile)
            .unwrap()
            .id;
        // A legacy round retains its conservative native level-one fallback.
        // Never raise a pet above its actual living owner's resolved level.
        let round = crate::practice::Round::for_career(
            crate::practice::Opponent::Area(owner),
            h.state.health.hp,
            h.state.career,
        )
        .unwrap();
        let level = crate::melee_skills::foe_level(round);
        h.state.practice = Some(round);
        let (scene, population) = pet_actions::scene(&h.state);
        let admission =
            Admission::called(Owner::Hostile(owner), 4, level, scene, population).unwrap();
        assert!(h.state.pets.hostile_mut().admit(admission).unwrap());
        let position = h.state.player.position + Vec3::X * 1.2;
        assert!(h
            .state
            .pets
            .hostile_mut()
            .place(scene, population, position, 0.));
        h.state.pets.hostile().recipient().unwrap()
    }

    fn paid_swing(h: &mut Authority, target: Recipient) -> (crate::pets::State, Pending) {
        assert!(h
            .state
            .pets
            .hostile_mut()
            .begin_action(1, Target::Friendly(target), 3, 30, 0, 0));
        for _ in 0..3 {
            h.state.pets.hostile_mut().tick();
        }
        let pending = h.state.pets.hostile_mut().take_ready_action().unwrap();
        (h.state.pets.hostile(), pending)
    }

    fn low_fixture() -> Authority {
        let mut h = physical_authority_tests::ranged_fixture(Job::Warrior, 1, None, None, 0);
        h.state.player.position = Vec3::ZERO;
        admit_hostile(&mut h);
        h
    }

    fn positive_stream(h: &mut Authority, source: crate::pets::State, pending: Pending) {
        for _ in 0..512 {
            let mut probe = h.state.clone();
            if npc_physical_impact(&mut probe, source, pending).unwrap().0 > 0 {
                return;
            }
            h.state.tactical.skills.roll(100);
        }
        panic!("native pet physical fixture has no positive saved-stream impact");
    }

    #[test]
    fn native_souleater_blood_weapon_and_tp_use_only_actual_pet_overkill_damage() {
        let mut h = dark_knight_combat_tests::fixture();
        h.state.health.hp -= 200;
        assert!(send(
            &mut h,
            Command::UseDarkKnightAbility(DarkAbility::Souleater)
        ));
        assert!(send(
            &mut h,
            Command::UseDarkKnightAbility(DarkAbility::BloodWeapon)
        ));
        let recipient = admit_hostile(&mut h);
        let hp = h.state.pets.hostile().hp();
        h.state.pets.hostile_mut().receive_damage(hp - 1);
        let before = h.state.health.hp;
        let cost = h
            .state
            .dark_knight
            .sacrifice(h.state.career, before)
            .hp_cost;
        let owner_hp = h.state.practice.unwrap().enemy_hp;
        let enmity = h.state.enmity;
        let career = h.state.career;
        let tp = h.state.tactical.amount();
        settle_player_melee_hits(&mut h.state, vec![(recipient, u16::MAX)]).unwrap();
        assert_eq!(h.state.health.hp, before - cost + 1);
        assert_eq!(h.state.practice.unwrap().enemy_hp, owner_hp);
        assert_eq!(h.state.practice.unwrap().player_hp, h.state.health.hp);
        assert_eq!(h.state.enmity, enmity);
        assert_eq!(
            h.state.career, career,
            "a dead pet cannot award its owner's victory"
        );
        assert!(h.state.tactical.amount() > tp);
        assert!(h.state.battle.entries().iter().any(|e| matches!(e.kind,
            crate::battle::Kind::PetHit { pet, amount: 1, outgoing: false, .. } if pet == recipient)));
    }

    #[test]
    fn zero_and_stale_player_hits_cannot_pay_souleater_heal_or_grant_tp() {
        let mut h = dark_knight_combat_tests::fixture();
        h.state.health.hp -= 200;
        assert!(send(
            &mut h,
            Command::UseDarkKnightAbility(DarkAbility::Souleater)
        ));
        assert!(send(
            &mut h,
            Command::UseDarkKnightAbility(DarkAbility::BloodWeapon)
        ));
        let recipient = admit_hostile(&mut h);
        let Recipient::HostilePet { owner, generation } = recipient else {
            panic!()
        };
        let stale = Recipient::HostilePet {
            owner,
            generation: generation + 1,
        };
        let before = h.state.clone();
        settle_player_melee_hits(&mut h.state, vec![(recipient, 0), (stale, u16::MAX)]).unwrap();
        assert_eq!(h.state.health.hp, before.health.hp);
        assert_eq!(h.state.tactical, before.tactical);
        assert_eq!(h.state.pets.hostile().hp(), before.pets.hostile().hp());
        assert_eq!(h.state.pets.hostile().tp(), before.pets.hostile().tp());
        assert_eq!(h.state.dark_knight, before.dark_knight);
        assert_eq!(h.state.enmity, before.enmity);
    }

    #[test]
    fn paid_physical_generation_scene_windup_and_dead_source_refuse_before_rng() {
        let mut h = low_fixture();
        let (source, pending) = paid_swing(&mut h, Recipient::Player);
        for forged in [
            Pending {
                generation: pending.generation + 1,
                ..pending
            },
            Pending {
                scene: pending.scene + 1,
                ..pending
            },
            Pending {
                remaining: 1,
                ..pending
            },
            Pending {
                action: 100,
                paid_tp: 1000,
                ..pending
            },
        ] {
            let before = h.state.clone();
            assert_eq!(
                npc_physical_impact(&mut h.state, source, forged).unwrap(),
                (0, false)
            );
            assert_eq!(h.state.tactical, before.tactical);
            assert_eq!(h.state.health.hp, before.health.hp);
            assert_eq!(h.state.pets, before.pets);
        }
        let hp = h.state.pets.hostile().hp();
        h.state.pets.hostile_mut().receive_damage(hp);
        let before = h.state.tactical;
        assert_eq!(
            npc_physical_impact(&mut h.state, source, pending).unwrap(),
            (0, false)
        );
        assert_eq!(h.state.tactical, before);
    }

    #[test]
    fn landed_physical_blink_and_absorption_prevent_hp_tp_and_damage_callbacks() {
        let mut h = low_fixture();
        let (source, pending) = paid_swing(&mut h, Recipient::Player);
        positive_stream(&mut h, source, pending);
        assert!(h
            .state
            .real_magic
            .effects
            .apply(0, crate::spellbook::Spell::Blink));
        let hp = h.state.health.hp;
        let tp = h.state.tactical.amount();
        let owner = h.state.practice.unwrap().enemy_hp;
        assert_eq!(
            npc_physical_impact(&mut h.state, source, pending).unwrap(),
            (0, false)
        );
        assert_eq!(h.state.health.hp, hp);
        assert_eq!(h.state.tactical.amount(), tp);
        assert_eq!(h.state.practice.unwrap().enemy_hp, owner);
        assert!(h
            .state
            .battle
            .entries()
            .iter()
            .any(|e| matches!(e.kind, crate::battle::Kind::BlinkAbsorbed { .. })));
        // A second independent fixture tests a real saved barrier, without
        // relying on the remaining Blink shadows to conceal the damage.
        let mut absorbed = low_fixture();
        let (source, pending) = paid_swing(&mut absorbed, Recipient::Player);
        positive_stream(&mut absorbed, source, pending);
        absorbed
            .state
            .party_battle
            .absorption
            .adopt(absorbed.state.career, true)
            .unwrap();
        assert!(absorbed.state.party_battle.absorption.apply(0, 350, 60));
        let hp = absorbed.state.health.hp;
        let tp = absorbed.state.tactical.amount();
        assert_eq!(
            npc_physical_impact(&mut absorbed.state, source, pending).unwrap(),
            (0, false)
        );
        assert_eq!(absorbed.state.health.hp, hp);
        assert_eq!(absorbed.state.tactical.amount(), tp);
        assert!(absorbed.state.party_battle.absorption.at(0).capacity < 350);
    }

    #[test]
    fn summoner_lunar_cry_changes_actual_hostile_pet_melee_with_the_same_saved_stream() {
        // The retained owner is level46. Match its level and train real Evasion
        // so both accuracy rates lie inside the clamp instead of staying95%.
        let mut h = physical_authority_tests::ranged_fixture(Job::Warrior, 46, None, None, 0);
        h.state.player.position = Vec3::ZERO;
        let cap = crate::melee_skills::cap(Job::Warrior, 46, Skill::Evasion);
        for _ in 0..30000 {
            if h.state
                .tactical
                .skills
                .effective(h.state.career, Skill::Evasion)
                == cap
            {
                break;
            }
            h.state
                .tactical
                .skills
                .train(h.state.career, Skill::Evasion, 46);
        }
        assert_eq!(
            h.state
                .tactical
                .skills
                .effective(h.state.career, Skill::Evasion),
            cap
        );
        admit_hostile(&mut h);
        let (source, pending) = paid_swing(&mut h, Recipient::Player);
        for _ in 0..512 {
            let mut plain = h.state.clone();
            let mut weakened = h.state.clone();
            assert!(weakened.summoner_wards.apply_pet(
                source,
                crate::summoner_wards::EnemyEffect::LunarCry,
                30,
                180
            ));
            let owner_hp = plain.practice.unwrap().enemy_hp;
            let base = npc_physical_impact(&mut plain, source, pending).unwrap().0;
            let adjusted = npc_physical_impact(&mut weakened, source, pending)
                .unwrap()
                .0;
            if base > 0 && adjusted == 0 {
                assert_eq!(plain.practice.unwrap().enemy_hp, owner_hp);
                assert_eq!(weakened.practice.unwrap().enemy_hp, owner_hp);
                assert_eq!(weakened.health.hp, h.state.health.hp);
                assert!(plain.health.hp < weakened.health.hp);
                return;
            }
            h.state.tactical.skills.roll(100);
        }
        panic!("Lunar Cry never changed an actual hostile pet hit across bounded saved streams");
    }

    #[test]
    fn actual_hostile_pet_damage_returns_incoming_tp_without_owner_damage() {
        let mut h = low_fixture();
        let (source, pending) = paid_swing(&mut h, Recipient::Player);
        positive_stream(&mut h, source, pending);
        let hp = h.state.health.hp;
        let tp = h.state.tactical.amount();
        let owner = h.state.practice.unwrap().enemy_hp;
        let enmity = h.state.enmity;
        let (actual, player_damage) = npc_physical_impact(&mut h.state, source, pending).unwrap();
        assert!(actual > 0 && player_damage);
        assert_eq!(h.state.health.hp, hp - actual);
        assert_eq!(h.state.practice.unwrap().player_hp, h.state.health.hp);
        assert_eq!(h.state.practice.unwrap().enemy_hp, owner);
        assert_eq!(h.state.enmity, enmity);
        assert!(h.state.tactical.amount() > tp);
    }

    #[test]
    fn actual_third_eye_consumes_the_paid_eye_before_hostile_pet_damage() {
        let mut h = samurai_weapon_skill_tests::fixture();
        assert!(send(
            &mut h,
            Command::UseSamuraiAbility(crate::samurai::Ability::ThirdEye)
        ));
        admit_hostile(&mut h);
        let (source, pending) = paid_swing(&mut h, Recipient::Player);
        // Find an otherwise positive roll with the same physical setup.
        for _ in 0..512 {
            let mut probe = h.state.clone();
            let before_eye = probe.samurai;
            let (amount, _) = npc_physical_impact(&mut probe, source, pending).unwrap();
            if probe.samurai != before_eye {
                assert_eq!(amount, 0);
                let hp = h.state.health.hp;
                let tp = h.state.tactical.amount();
                assert_eq!(
                    npc_physical_impact(&mut h.state, source, pending).unwrap(),
                    (0, false)
                );
                assert_eq!(h.state.health.hp, hp);
                assert_eq!(h.state.tactical.amount(), tp);
                assert!(!h.state.samurai.active(crate::samurai::Ability::ThirdEye));
                return;
            }
            h.state.tactical.skills.roll(100);
        }
        panic!("native Third Eye fixture never reached its paid avoidance callback");
    }

    fn dread_fixture() -> Authority {
        let mut h = dark_knight_combat_tests::fixture();
        let spell = crate::dark_magic::Spell::DreadSpikes;
        assert!(h.state.inventory.add(spell.scroll_item(), 1));
        assert!(send(&mut h, Command::LearnDarkScroll(spell)));
        assert!(send(&mut h, Command::CastDark(spell)));
        for _ in 0..spell.definition().cast_ticks {
            h.advance(1. / 60.).unwrap();
        }
        assert!(h.state.dark_magic.dread_remaining() > 0);
        h.state.health.hp -= 50;
        admit_hostile(&mut h);
        h
    }

    #[test]
    fn paid_dread_spikes_hurts_the_actual_pet_and_cannot_revive_a_lethal_recipient() {
        let mut h = dread_fixture();
        let (source, pending) = paid_swing(&mut h, Recipient::Player);
        positive_stream(&mut h, source, pending);
        let owner_hp = h.state.practice.unwrap().enemy_hp;
        let pet_hp = h.state.pets.hostile().hp();
        let pool = h.state.dark_magic.dread_pool();
        let hp = h.state.health.hp;
        let hate = h.state.pets.hostile().recipient_entry(Recipient::Player);
        let (actual, _) = npc_physical_impact(&mut h.state, source, pending).unwrap();
        let reflected = actual.min(pet_hp).min(pool);
        assert_eq!(h.state.pets.hostile().hp(), pet_hp - reflected);
        assert_eq!(h.state.dark_magic.dread_pool(), pool - reflected);
        assert_eq!(h.state.health.hp, hp - actual + reflected);
        assert_eq!(h.state.practice.unwrap().enemy_hp, owner_hp);
        assert_eq!(
            h.state.pets.hostile().recipient_entry(Recipient::Player),
            hate,
            "native Dread Spikes generates neither damage nor healing hate"
        );

        let mut lethal = dread_fixture();
        let (source, pending) = paid_swing(&mut lethal, Recipient::Player);
        positive_stream(&mut lethal, source, pending);
        lethal.state.health.hp = 1;
        sync_player_hp(&mut lethal.state);
        let pool = lethal.state.dark_magic.dread_pool();
        let pet_hp = lethal.state.pets.hostile().hp();
        let (actual, _) = npc_physical_impact(&mut lethal.state, source, pending).unwrap();
        assert_eq!(actual, 1);
        assert_eq!(lethal.state.health.hp, 0);
        assert_eq!(lethal.state.pets.hostile().hp(), pet_hp);
        assert_eq!(lethal.state.dark_magic.dread_pool(), pool);
    }

    #[test]
    fn earned_native_counter_hurts_the_source_pet_without_hitting_its_owner() {
        let mut h = physical_authority_tests::ranged_fixture(Job::Monk, 50, None, None, 0);
        h.state.player.position = Vec3::ZERO;
        h.state
            .party_battle
            .traits
            .adopt(h.state.career, true)
            .unwrap();
        admit_hostile(&mut h);
        let (source, pending) = paid_swing(&mut h, Recipient::Player);
        let pet_hp = h.state.pets.hostile().hp();
        let owner_hp = h.state.practice.unwrap().enemy_hp;
        let enmity = h.state.enmity;
        for _ in 0..1024 {
            let mut probe = h.state.clone();
            let (actual, _) = npc_physical_impact(&mut probe, source, pending).unwrap();
            if actual > 0 && probe.pets.hostile().hp() < pet_hp {
                npc_physical_impact(&mut h.state, source, pending).unwrap();
                assert!(h.state.pets.hostile().hp() < pet_hp);
                assert_eq!(h.state.practice.unwrap().enemy_hp, owner_hp);
                assert_eq!(h.state.enmity, enmity);
                return;
            }
            h.state.tactical.skills.roll(100);
        }
        panic!("earned Monk counter never reached the independent pet recipient");
    }

    #[test]
    fn guard_uses_actual_pet_facing_and_earned_player_skill_training() {
        let mut h = physical_authority_tests::ranged_fixture(Job::Monk, 50, None, None, 0);
        h.state.player.position = Vec3::ZERO;
        h.state.player.heading = std::f32::consts::FRAC_PI_2;
        admit_hostile(&mut h);
        h.state.practice.as_mut().unwrap().player_swing = Some(0);
        let (source, pending) = paid_swing(&mut h, Recipient::Player);
        let profile = defense_profile(&h.state, source, Recipient::Player);
        let guard = Skill::DEFENSIVE
            .iter()
            .position(|s| *s == Skill::Guard)
            .unwrap();
        assert!(
            profile.eligible[guard],
            "face the pet rather than its native owner"
        );
        let before = h.state.tactical.skills.raw(Skill::Guard);
        for _ in 0..2048 {
            let mut probe = h.state.clone();
            npc_physical_impact(&mut probe, source, pending).unwrap();
            if probe.tactical.skills.raw(Skill::Guard) > before {
                assert!(probe.battle.entries().iter().any(|e| matches!(
                    e.kind,
                    crate::battle::Kind::SkillUp {
                        skill: Skill::Guard,
                        ..
                    }
                )));
                return;
            }
            h.state.tactical.skills.roll(100);
        }
        panic!("real pet Guard defense never trained the earned skill");
    }

    #[test]
    fn actual_positive_physical_breaks_pet_bind_with_exactly_one_native_saved_roll() {
        let mut h = low_fixture();
        let recipient = h.state.pets.hostile().recipient().unwrap();
        assert!(h
            .state
            .pets
            .hostile_mut()
            .apply_status(crate::pets::Status::Bind, 60, 0));
        let mut expected = h.state.tactical.skills;
        let breaks = expected.roll(50);
        assert_eq!(
            player_physical_impact(&mut h.state, recipient, 1, true).unwrap(),
            1
        );
        assert_eq!(h.state.tactical.skills, expected);
        assert_eq!(
            h.state.pets.hostile().remaining(crate::pets::Status::Bind) == 0,
            breaks
        );
        let before = h.state.clone();
        let Recipient::HostilePet { owner, generation } = recipient else {
            panic!()
        };
        assert_eq!(
            player_physical_impact(&mut h.state, recipient, 0, true).unwrap(),
            0
        );
        assert_eq!(
            player_physical_impact(
                &mut h.state,
                Recipient::HostilePet {
                    owner,
                    generation: generation + 1
                },
                1,
                true
            )
            .unwrap(),
            0
        );
        assert_eq!(h.state.tactical, before.tactical);
        assert_eq!(h.state.pets, before.pets);
        assert_eq!(h.state.enmity, before.enmity);
    }

    #[test]
    fn typed_physical_hate_matches_native_modifier_order_and_ce_ve_without_owner_env_writes() {
        let mut h = physical_authority_tests::ranged_fixture(Job::Monk, 75, None, None, 0);
        h.state
            .party_abilities
            .adopt(
                h.state.career,
                h.state.party_battle.physical,
                h.state.tactical.abilities,
                true,
            )
            .unwrap();
        h.state
            .party_battle
            .traits
            .adopt(h.state.career, true)
            .unwrap();
        h.state.real_magic.adopt(h.state.career).unwrap();
        h.state.real_magic.adopt_party(h.state.career).unwrap();
        h.state.real_magic.adopt_support(h.state.career).unwrap();
        h.state
            .real_magic
            .adopt_control(h.state.career, true)
            .unwrap();
        h.state
            .real_magic
            .adopt_additional(h.state.career, true)
            .unwrap();
        assert!(h.state.real_magic.additional.effects.apply(
            0,
            crate::spellbook::Spell::Auspice,
            1
        ));
        assert!(h
            .state
            .inventory
            .add(crate::inventory::Item::AuthoredEnmityGear, 1));
        assert!(h.state.inventory.equip_slot(
            crate::loadout::Slot::EarLeft,
            Some(crate::inventory::Item::AuthoredEnmityGear),
            h.state.career
        ));
        let recipient = admit_hostile(&mut h);
        let owner = h.state.practice.unwrap().opponent.npc_id();
        let mut native = h.state.clone();
        enmity_damage(&mut native, owner, 0, 10);
        let expected = native.enmity.entry(owner, 0).unwrap();
        let before = h.state.enmity;
        assert_eq!(
            player_physical_impact(&mut h.state, recipient, 10, true).unwrap(),
            10
        );
        assert_eq!(
            h.state.pets.hostile().recipient_entry(Recipient::Player),
            Some(expected)
        );
        assert_eq!(h.state.enmity, before);
        assert_eq!(expected.0, physical_damage_hate(&h.state, 10) * 2);
        assert_eq!(expected.1, physical_damage_hate(&h.state, 10) * 6);

        let mut legacy = low_fixture();
        legacy.state.party_abilities = Default::default();
        let recipient = legacy.state.pets.hostile().recipient().unwrap();
        assert_eq!(
            player_physical_impact(&mut legacy.state, recipient, 1, true).unwrap(),
            1
        );
        assert!(legacy
            .state
            .pets
            .hostile()
            .recipient_entry(Recipient::Player)
            .is_none());
    }

    #[test]
    fn native_enemy_hits_on_a_paid_player_pet_break_bind_once_and_zero_draws_none() {
        let mut h = beastmaster_tests::fixture();
        assert!(h
            .state
            .inventory
            .add(crate::inventory::Item::CarrotBroth, 1));
        assert!(send(
            &mut h,
            Command::EquipSlot {
                slot: crate::loadout::Slot::Ammo,
                item: Some(crate::inventory::Item::CarrotBroth)
            }
        ));
        assert!(send(
            &mut h,
            Command::UseBeastmasterAbility(crate::beastmaster::Ability::CallBeast)
        ));
        h.advance(1. / 60.).unwrap();
        assert!(h.state.pets.player().placed());
        assert!(h
            .state
            .pets
            .player_mut()
            .apply_status(crate::pets::Status::Bind, 60, 0));
        let generation = h.state.pets.player().generation();
        let owner = h.state.practice.unwrap().opponent.npc_id();
        let before = h.state.tactical.skills;
        let (action, attack, flavor) = native_incoming_packet_context(&h.state, owner);
        let hit = crate::native_recipient_packets::QueuedNativeHit {
            enemy: owner,
            recipient: crate::pets::Recipient::PlayerPet { generation },
            action,
            attack,
            flavor,
            role: crate::puppetmaster_damage::PacketRole::Primary,
            amount: 0,
            area: false,
        };
        pet_actions::incoming_hits(&mut h.state, vec![hit]).unwrap();
        assert_eq!(h.state.tactical.skills, before);
        assert_eq!(
            h.state.pets.player().remaining(crate::pets::Status::Bind),
            60
        );
        let mut expected = before;
        let breaks = expected.roll(50);
        pet_actions::incoming_hits(
            &mut h.state,
            vec![crate::native_recipient_packets::QueuedNativeHit { amount: 1, ..hit }],
        )
        .unwrap();
        assert_eq!(
            h.state.tactical.skills, expected,
            "one actual impact must not double-roll Bind"
        );
        assert_eq!(
            h.state.pets.player().remaining(crate::pets::Status::Bind) == 0,
            breaks
        );
    }
}
