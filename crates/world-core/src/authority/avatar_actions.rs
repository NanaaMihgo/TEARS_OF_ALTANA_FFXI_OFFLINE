//! Independent avatar impacts. Every player pact consumes a saved master-MP
//! receipt and the exact PET generation/scene/action; no owner alias is a hit.
use super::*;
use crate::pets::{Kind, Order, Owner, Recipient, Status, Target};
use crate::puppetmaster_effects::AttackKind;
use crate::spellbook::Spell;
use crate::summoner::{self as smn, Summon};
use crate::summoner_pacts::{Definition, Effect, Group, Id};
use crate::summoner_wards::EnemyEffect;

fn own_summon(state: &State) -> Option<Summon> {
    let pet = state.pets.player();
    (pet.alive() && pet.kind() == Some(Kind::Avatar) && pet.owner() == Some(Owner::Player))
        .then(|| {
            pet.profile()
                .ok()
                .and_then(|p| Summon::from_profile(p.reference.id))
        })
        .flatten()
}
pub(super) fn retained_friend(state: &State, r: Recipient) -> bool {
    match r {
        Recipient::Player => state.health.hp > 0,
        Recipient::Companion(m) => {
            state.party_battle.used()
                && state.career.party().is_active(m)
                && state.party_battle.actor(m).hp > 0
        }
        _ => false,
    }
}
fn alive_friend(state: &State, r: Recipient) -> bool {
    retained_friend(state, r)
        && match r {
            Recipient::Companion(m) => state.party_battle.actor(m).placed,
            Recipient::Player => true,
            _ => false,
        }
}
fn friend_health(state: &State, r: Recipient) -> Option<(u16, u16)> {
    match r {
        Recipient::Player if state.health.hp > 0 => {
            Some((state.health.hp, state.resource_caps().hp))
        }
        Recipient::Companion(m) if alive_friend(state, r) => Some((
            state.party_battle.actor(m).hp,
            state.party_battle.member_caps(m).hp,
        )),
        _ => None,
    }
}
fn friend_target(state: &State) -> Recipient {
    std::iter::once(Recipient::Player)
        .chain(state.career.party().members().map(Recipient::Companion))
        .filter_map(|r| {
            friend_health(state, r).and_then(|(hp, cap)| {
                pet_actions::target_position(state, Target::Friendly(r))
                    .filter(|p| {
                        pet_actions::reaches(state, state.pets.player().position(), *p, 20.)
                    })
                    .map(|_| (r, hp, cap))
            })
        })
        .min_by(|(_, a, ac), (_, b, bc)| {
            (u32::from(*a) * u32::from(*bc)).cmp(&(u32::from(*b) * u32::from(*ac)))
        })
        .map_or(Recipient::Player, |(r, _, _)| r)
}
fn target_for(state: &State, id: Id) -> Option<Target> {
    if id.definition().hostile() {
        dragoon_actions::selected_target(state)
    } else {
        Some(Target::Friendly(if id.definition().area {
            Recipient::Player
        } else {
            friend_target(state)
        }))
    }
}
pub(super) fn pact_blocker(state: &State, id: Id) -> Option<&'static str> {
    let target = match target_for(state, id) {
        Some(t) => t,
        None => return Some("Select a real living hostile target"),
    };
    let ctx = summoner_actions::context(state, true);
    if let Some(b) = state
        .summoner
        .pact_blocker(id, ctx, state.summoner_rewards.merits(), target)
    {
        return Some(b);
    }
    if apogee_cost(state, id) > state.magic.mana {
        return Some("Not enough master MP");
    }
    let pet = state.pets.player();
    if state.bard_sleep_available && super::bard_sleep_actions::pet_blocked(state, pet) {
        return Some("Avatar cannot act");
    }
    if !pet.placed() {
        return Some("Wait for safe avatar placement");
    }
    if !pet_actions::target_position(state, target)
        .is_some_and(|p| pet_actions::reaches(state, pet.position(), p, 20.))
    {
        return Some("Approach the original recipient within 20m and sight");
    }
    None
}
/// The MP a pact takes with Apogee up: half as much again (0 without it;
/// ENGINE: an Astral Flow pact takes every MP already).
fn apogee_cost(state: &State, id: Id) -> u16 {
    let d = id.definition();
    if d.flow || !state.job_kit.active(crate::job_kit::Effect::Apogee) {
        return 0;
    }
    let level = crate::melee_skills::career_level(state.career);
    d.cost(level, state.magic.mana)
        .map_or(0, |cost| cost.saturating_add(cost / 2))
}
pub(super) fn begin_pact(state: &mut State, id: Id) -> Result<bool, String> {
    if pact_blocker(state, id).is_some() {
        return Ok(false);
    }
    let target = target_for(state, id).ok_or("Pact target changed")?;
    let d = id.definition();
    // Target/order changes deliberately cancel an older PET action. Stage them
    // before admitting this new paid channel so they cannot erase its receipt.
    if let Target::Enemy(enemy) = target {
        pet_actions::claim_enemy(state, enemy, false)?;
    }
    if d.hostile() {
        state.pets.player_mut().set_target(Some(target));
        state.pets.player_mut().set_order(Order::Attack);
    }
    let ctx = summoner_actions::context(state, true);
    let paid = state
        .summoner
        .begin_pact(id, ctx, state.summoner_rewards.merits(), target)?;
    let apogee = apogee_cost(state, id).saturating_sub(paid.paid_mp);
    let spent = paid.paid_mp + apogee;
    state.magic.mana = state
        .magic
        .mana
        .checked_sub(spent)
        .ok_or("Pact master MP changed")?;
    {
        use crate::gear_mods::Mod;
        let seconds = (state.gear(Mod::PactDelay).clamp(0, 15)
            + state.gear(Mod::PactDelayMore).clamp(0, 15)) as u32;
        let ward = d.group == crate::summoner_pacts::Group::Ward;
        state.summoner.shorten_pact(ward, seconds * 60);
        // Apogee: half as much MP again, and no recast.
        if state
            .job_kit
            .end(0, crate::job_kit::Effect::Apogee)
            .is_some()
        {
            state.summoner.shorten_pact(ward, u32::MAX);
        }
        if !d.flow && state.gear_resists(Mod::BloodBoon) {
            // Blood Boon: 1 to 8 sixteenths of the cost come back.
            let back = 1 + state.tactical.skills.sample_below(8);
            state.magic.mana += (u32::from(paid.paid_mp) * back / 16) as u16;
        }
    }
    state.pets.player_mut().yield_swing();
    if !state.pets.player_mut().spend_tp(paid.paid_tp)
        || !state
            .pets
            .player_mut()
            .begin_action(id.action(), target, d.windup, d.recovery, 0, 0)
    {
        return Err("Paid pact could not acquire its actual avatar channel".into());
    }
    Ok(true)
}
pub(super) fn prepare_terminal(state: &mut State, paid: smn::SummonPayment) -> Result<(), String> {
    let target = if paid.summon == Summon::Alexander {
        Target::Friendly(Recipient::Player)
    } else {
        paid.target
            .ok_or("Paid Odin lost its captured hostile target")?
    };
    state
        .summoner
        .bind_terminal(paid, state.pets.player(), target)?;
    Ok(())
}
fn start_terminal(state: &mut State) -> Result<(), String> {
    let Some(paid) = state.summoner.payment() else {
        return Ok(());
    };
    if !paid.summon.terminal() {
        return Ok(());
    }
    let pet = state.pets.player();
    if pet.alive()
        && pet.placed()
        && pet.pending().is_none()
        && pet.recovery() == 0
        && !super::bard_sleep_actions::pet_blocked(state, pet)
        && pet_actions::target_position(state, paid.target).is_some()
    {
        let d = paid.id.definition();
        if !state.pets.player_mut().begin_action(
            paid.id.action(),
            paid.target,
            d.windup,
            d.recovery,
            0,
            0,
        ) {
            return Err("Terminal paid avatar action admission changed".into());
        }
    }
    Ok(())
}

/// Safe placement and the prepaid terminal action are published together.
/// This executes after actual PET movement and before its impact/melee phase.
pub(super) fn after_movement(state: &mut State) -> Result<(), String> {
    start_terminal(state)
}

/// A ready NPC pact competes at the actual PET free-action boundary. Otherwise
/// continuously restarting melee can starve the owner controller's earlier tick.
pub(super) fn begin_maat_ready_pact(state: &mut State) -> Result<bool, String> {
    let pet = state.pets.hostile();
    if state.maat.job() != Some(crate::jobs::Job::Summoner)
        || state.stars.phase() != crate::limit_break::stars::Phase::Engaged
        || state.health.hp == 0
        || !pet.alive()
        || !pet.placed()
        || pet.pending().is_some()
        || pet.recovery() > 0
        || super::bard_sleep_actions::pet_blocked(state, pet)
    {
        return Ok(false);
    }
    let owner = crate::limit_break::stars::SUMMONER_MAAT;
    if state.native_asleep(owner)
        || state
            .mixed
            .control
            .silenced(&state.battle_group.controls, owner)
        || state
            .mixed
            .control
            .stunned(&state.battle_group.controls, owner)
        || state.paladin.stunned(owner)
        || state.dark_knight.bash_stunned(owner)
        || state.samurai.bash_stunned(owner)
    {
        return Ok(false);
    }
    let Some(round) = state.round_for_actor(owner).filter(|r| r.active()) else {
        return Ok(false);
    };
    let ward = state.maat.summoner_pact_recast(true) == 0
        && u32::from(round.enemy_hp) * 4
            < u32::from(crate::limit_break::stars::SUMMONER_TRIAL.hp) * 3
        && state.maat.mp() >= Id(594).definition().mp;
    let flow = !ward
        && state.maat.summoner_flow_remaining() > 0
        && state.maat.mp() >= u16::from(pet.level()) * 2;
    if !ward
        && (state.maat.summoner_pact_recast(false) > 0
            || (!flow && state.maat.mp() < Id(597).definition().mp))
    {
        return Ok(false);
    }
    maat_event(
        state,
        crate::maat::Event::SummonerPact {
            ward,
            astral_flow: flow,
        },
    )?;
    Ok(state
        .pets
        .hostile()
        .pending()
        .is_some_and(|p| (300..=378).contains(&p.action)))
}

pub(super) fn tick(state: &mut State) -> Result<(), String> {
    ensure_maat_pet(state)?;
    state.summoner_wards.reconcile_pets(state.pets);
    for actor in 0..=6u8 {
        let r = if actor == 0 {
            Recipient::Player
        } else {
            Recipient::Companion(crate::party::Member::decode(actor)?)
        };
        if !retained_friend(state, r) {
            state.summoner_wards.clear(actor);
            continue;
        }
        // Travel clears poses before the actual party-placement pass. Persistent
        // Wards and the relative Favor pulse phase survive that unplaced frame;
        // unplaced recipients receive no live aura or resource pulse.
        if !alive_friend(state, r) {
            continue;
        }
        let hp = state.summoner_favor_bonus(actor, Summon::Carbuncle);
        let mp = state.summoner_favor_bonus(actor, Summon::Diabolos);
        let (hp, mp) = state.summoner_wards.resource_pulse(actor, hp, mp);
        if hp > 0 {
            heal(state, r, hp);
        }
        if mp > 0 {
            match r {
                Recipient::Player => {
                    state.magic.mana = state.magic.mana.saturating_add(
                        mp.min(state.resource_caps().mp.saturating_sub(state.magic.mana)),
                    )
                }
                Recipient::Companion(m) => {
                    state
                        .party_battle
                        .refresh_member(state.career.party(), m, mp);
                }
                _ => {}
            }
        }
    }
    let ids: Vec<_> = state.summoner_wards.enemy_ids().collect();
    for id in ids {
        if !state.round_for_actor(id).is_some_and(|r| r.active()) {
            state.summoner_wards.clear_enemy(id);
        }
    }
    start_terminal(state)?;
    let pet = state.pets.player();
    if let Some(s) = own_summon(state).filter(|s| s.spirit()) {
        if pet.placed()
            && pet.pending().is_none()
            && pet.recovery() == 0
            && pet.recast(0) == 0
            && !super::bard_sleep_actions::pet_blocked(state, pet)
        {
            let target = if s == Summon::LightSpirit {
                Target::Friendly(friend_target(state))
            } else {
                match pet
                    .target()
                    .filter(|t| pet_actions::target_position(state, *t).is_some())
                {
                    Some(t) => t,
                    None => return Ok(()),
                }
            };
            if pet_actions::target_position(state, target)
                .is_some_and(|p| pet_actions::reaches(state, pet.position(), p, 20.))
            {
                // Autonomous casts own their finite PET mana and clock. 390..397
                // are not player pact IDs and cannot consume a master receipt.
                let cost = if s == Summon::LightSpirit { 12 } else { 15 };
                if pet.mp() >= cost
                    && state.pets.player_mut().begin_action(
                        390 + s as u16,
                        target,
                        90,
                        240,
                        cost,
                        0,
                    )
                {
                    let seconds = state.gear(crate::gear_mods::Mod::SpiritCast).clamp(0, 25);
                    state
                        .pets
                        .player_mut()
                        .pay_clock(0, 1800 - seconds as u32 * 60);
                }
            }
        }
    }
    Ok(())
}

fn friendly_targets(
    state: &State,
    pet: crate::pets::State,
    paid: smn::PactPayment,
) -> Vec<Recipient> {
    let d = paid.id.definition();
    let center = pet.position();
    let candidates: Vec<_> = if d.area {
        std::iter::once(Recipient::Player)
            .chain(state.career.party().members().map(Recipient::Companion))
            .collect()
    } else {
        match paid.target {
            Target::Friendly(r) => vec![r],
            _ => Vec::new(),
        }
    };
    candidates
        .into_iter()
        .filter(|r| {
            alive_friend(state, *r)
                && pet_actions::target_position(state, Target::Friendly(*r))
                    .is_some_and(|p| pet_actions::reaches(state, center, p, 20.))
        })
        .collect()
}
fn hostile_targets(
    state: &State,
    pet: crate::pets::State,
    target: Target,
    area: bool,
) -> Vec<Target> {
    let Some(center) = pet_actions::target_position(state, target) else {
        return Vec::new();
    };
    let mut targets = vec![target];
    if area {
        for r in state
            .combat_rounds()
            .into_iter()
            .flatten()
            .filter(|r| r.active())
        {
            let t = Target::Enemy(r.opponent.npc_id());
            if !targets.contains(&t)
                && pet_actions::target_position(state, t)
                    .is_some_and(|p| super::area_targets::within(center, p, 10.))
            {
                targets.push(t);
            }
        }
        if let Some(r) = state.pets.hostile().recipient() {
            let t = Target::Friendly(r);
            if !targets.contains(&t)
                && pet_actions::target_position(state, t)
                    .is_some_and(|p| super::area_targets::within(center, p, 10.))
            {
                targets.push(t)
            }
        }
    }
    targets
        .into_iter()
        .filter(|t| {
            pet_actions::target_position(state, *t)
                .is_some_and(|p| pet_actions::reaches(state, pet.position(), p, 25.))
        })
        .collect()
}
fn heal(state: &mut State, r: Recipient, power: u16) -> u16 {
    match r {
        Recipient::Player if state.health.hp > 0 => {
            let before = state.health.hp;
            state.health.heal_for_cap(power, state.resource_caps().hp);
            sync_player_hp(state);
            state.health.hp - before
        }
        Recipient::Companion(m) if state.party_battle.used() => {
            state
                .party_battle
                .heal_member(state.career.party(), m, power)
        }
        _ => 0,
    }
}
fn healing_hate(state: &mut State, pet: crate::pets::State, actual: u16) -> Result<(), String> {
    if actual == 0 {
        return Ok(());
    }
    for round in state
        .combat_rounds()
        .into_iter()
        .flatten()
        .filter(|r| r.active())
    {
        let enemy = round.opponent.npc_id();
        if control_position(state, enemy)
            .is_some_and(|p| pet_actions::reaches(state, pet.position(), p, 25.))
        {
            pet_hate!(state).enmity_claim(
                enemy,
                actual.saturating_add(1),
                actual.saturating_mul(3),
            )?;
        }
    }
    if state.pets.hostile().alive() {
        state.pets.hostile_mut().enmity_recipient(
            pet.recipient().ok_or("Healing avatar retired")?,
            actual.saturating_add(1),
            actual.saturating_mul(3),
        )?;
    }
    Ok(())
}
fn beneficial(
    state: &mut State,
    pet: crate::pets::State,
    paid: smn::PactPayment,
) -> Result<u16, String> {
    let d = paid.id.definition();
    let mut amount = 0u16;
    for r in friendly_targets(state, pet, paid) {
        let actor = match r {
            Recipient::Player => 0,
            Recipient::Companion(m) => m as u8,
            _ => continue,
        };
        if matches!(d.effect, Effect::Healing | Effect::HealingCleanse) {
            let power = d.power.saturating_add(state.gear_summoning() / 3);
            let restored = heal(state, r, power);
            super::bard_sleep_actions::direct_heal(state, Target::Friendly(r), restored);
            amount = amount.saturating_add(restored);
            if d.effect == Effect::HealingCleanse {
                for e in [
                    crate::friendly_afflictions::Effect::Poison,
                    crate::friendly_afflictions::Effect::Blind,
                    crate::friendly_afflictions::Effect::Paralyze,
                ] {
                    state.afflictions.remove(actor, e);
                }
            }
        } else {
            if d.effect == Effect::Attributes {
                if paid.id.0 == 515 {
                    // Stable saved world-day selection is an authored policy,
                    // not an assertion of the retail random/moon distribution.
                    state.summoner_wards.apply_attribute(
                        actor,
                        (state.clock.ticks() / 3600 % 7) as usize,
                        d.power,
                        d.duration,
                    );
                } else {
                    for index in 0..7 {
                        state
                            .summoner_wards
                            .apply_attribute(actor, index, d.power, d.duration);
                    }
                }
            } else {
                let duration = d
                    .duration
                    .saturating_add(
                        u32::from(
                            state
                                .gear_summoning()
                                .saturating_sub(smn::skill_cap(pet.level())),
                        ) * 60,
                    )
                    .min(crate::summoner_wards::MAX_DURATION);
                state
                    .summoner_wards
                    .apply(actor, d.effect, d.power, duration);
            }
        }
    }
    healing_hate(state, pet, amount)?;
    Ok(amount)
}
fn spell_for(s: Summon) -> crate::spellbook::Spell {
    use crate::spellbook::Spell::*;
    match s.element() {
        crate::skillchains::Element::Fire => Fire,
        crate::skillchains::Element::Ice => Blizzard,
        crate::skillchains::Element::Wind => Aero,
        crate::skillchains::Element::Earth => Stone,
        crate::skillchains::Element::Lightning => Thunder,
        crate::skillchains::Element::Water => Water,
        crate::skillchains::Element::Light => Banish,
        _ => Bio,
    }
}
fn target_fighter(state: &State, target: Target) -> Option<crate::physical::Fighter> {
    match target {
        Target::Enemy(id) => state
            .round_for_actor(id)
            .filter(|r| r.active())
            .map(|r| crate::physical::enemy(state, r)),
        Target::Friendly(r) if state.pets.hostile().admits(r) => {
            pet_actions::fighter_with_effects(state, state.pets.hostile()).ok()
        }
        _ => None,
    }
}
fn deal(
    state: &mut State,
    pet: crate::pets::State,
    target: Target,
    amount: u16,
    magical: bool,
    action: u16,
    area: bool,
) -> Result<u16, String> {
    deal_v2(
        state,
        pet,
        target,
        amount,
        magical,
        action,
        area,
        crate::puppetmaster_damage::DamageFlavor::Unknown,
    )
}
#[allow(clippy::too_many_arguments)]
fn deal_v2(
    state: &mut State,
    pet: crate::pets::State,
    target: Target,
    amount: u16,
    magical: bool,
    action: u16,
    area: bool,
    flavor: crate::puppetmaster_damage::DamageFlavor,
) -> Result<u16, String> {
    let actual = match target {
        Target::Enemy(enemy) => {
            let Some(mut round) = state.round_for_actor(enemy).filter(|r| r.active()) else {
                return Ok(0);
            };
            let actual = if magical {
                round.support_magic_damage(amount)
            } else {
                round.support_damage(amount)
            };
            store_control_round(state, round)?;
            if actual > 0 {
                pet_hate!(state).enmity_damage(enemy, actual)?;
                hurt_control_target(state, enemy, true);
                record_dark_enemy_tp(state, enemy, 45);
            }
            if round.outcome == crate::practice::Outcome::Won
                && state.practice.is_some_and(|r| r.opponent == round.opponent)
            {
                award_victory(state)?;
            } else {
                award_control_secondary(state, round)?;
            }
            actual
        }
        Target::Friendly(r) if state.pets.hostile().admits(r) => {
            let amount = if magical {
                state.pets.hostile().magical_damage(amount)
            } else {
                amount
            };
            // R1 never applied PUP static mitigation in this producer. Adopted
            // automatons select it before their distinctive incoming hooks.
            let victim = state.pets.hostile();
            let amount = if state.puppetmaster_effects.adopted() {
                puppetmaster_actions::incoming_damage(state, victim, amount, magical)
            } else {
                amount
            };
            let actual = pet_actions::apply_pet_damage_v2(
                state,
                victim,
                crate::puppetmaster_damage::IncomingV2 {
                    base: crate::puppetmaster_effects::Incoming {
                        attack: AttackKind::Special,
                        event: state.clock.ticks().saturating_add(1),
                        source: pet.recipient().map(Target::Friendly),
                        action,
                        kind: if magical {
                            crate::puppetmaster_effects::DamageKind::Magical
                        } else {
                            crate::puppetmaster_effects::DamageKind::Physical
                        },
                        amount,
                        area,
                        retaliation: false,
                    },
                    flavor,
                    role: crate::puppetmaster_damage::PacketRole::Primary,
                },
            )?;
            if actual > 0 && state.pets.hostile().alive() {
                state.pets.hostile_mut().enmity_recipient(
                    pet.recipient().ok_or("Pact source retired")?,
                    actual.saturating_mul(2),
                    actual.saturating_mul(6),
                )?;
                state.pets.hostile_mut().grant_tp(75);
            }
            actual
        }
        _ => 0,
    };
    Ok(actual)
}
fn native_control(
    state: &mut State,
    target: Target,
    spell: crate::spellbook::Spell,
    divisor: u16,
) -> bool {
    if super::bard_sleep_actions::sleep_blocked(state, target, spell) {
        return false;
    }
    let applied = match target {
        Target::Enemy(id) => {
            let rounds = state.combat_rounds();
            control_ops!(state).prepare_pools(&rounds);
            control_ops!(state).apply(id, spell, divisor)
        }
        Target::Friendly(r) if state.pets.hostile().admits(r) => {
            let duration = (crate::control_magic::duration(spell) / divisor.max(1)).max(1);
            use crate::spellbook::Spell;
            match spell {
                Spell::Poison | Spell::PoisonII => {
                    state
                        .pets
                        .hostile_mut()
                        .apply_status(Status::Poison, duration, 3)
                }
                Spell::Blind => state
                    .pets
                    .hostile_mut()
                    .apply_status(Status::Blind, duration, 0),
                Spell::Paralyze => {
                    state
                        .pets
                        .hostile_mut()
                        .apply_status(Status::Paralyze, duration, 0)
                }
                Spell::Sleep | Spell::SleepII => {
                    state
                        .pets
                        .hostile_mut()
                        .apply_status(Status::Sleep, duration, 0)
                }
                Spell::Slow => state
                    .pets
                    .hostile_mut()
                    .apply_status(Status::Slow, duration, 0),
                Spell::Stun => state
                    .pets
                    .hostile_mut()
                    .apply_status(Status::Stun, duration, 0),
                Spell::Bind => state
                    .pets
                    .hostile_mut()
                    .apply_status(Status::Bind, duration, 0),
                Spell::Gravity => state.pets.hostile_mut().apply_gravity(duration),
                _ => false,
            }
        }
        _ => false,
    };
    super::bard_sleep_actions::sleep_landed(state, target, spell, applied);
    applied
}
fn harmful_effect(
    state: &mut State,
    pet: crate::pets::State,
    target: Target,
    d: Definition,
    divisor: u16,
) -> Result<u16, String> {
    use crate::spellbook::Spell;
    if divisor == 0 {
        return Ok(0);
    }
    let duration = (d.duration / divisor.max(1) as u32).min(u32::from(u16::MAX)) as u16;
    match d.effect {
        Effect::EnemyAccuracyEvasion | Effect::StatDrain => {
            if let Target::Enemy(enemy) = target {
                let (scene, population) = pet_actions::scene(state);
                state.summoner_wards.apply_enemy(
                    scene,
                    population,
                    enemy,
                    if d.effect == Effect::EnemyAccuracyEvasion {
                        EnemyEffect::LunarCry
                    } else {
                        EnemyEffect::UltimateTerror
                    },
                    d.power,
                    d.duration / u32::from(divisor),
                );
            } else if let Target::Friendly(r) = target {
                if state.pets.hostile().admits(r) {
                    state.summoner_wards.apply_pet(
                        state.pets.hostile(),
                        if d.effect == Effect::EnemyAccuracyEvasion {
                            EnemyEffect::LunarCry
                        } else {
                            EnemyEffect::UltimateTerror
                        },
                        d.power,
                        u32::from(duration),
                    );
                }
            }
            Ok(0)
        }
        Effect::Dispel => {
            if state.bard_enfeebling_available {
                for _ in 0..d.power {
                    if !super::bard_enfeebling_actions::dispel_target(state, target, 0) {
                        break;
                    }
                }
            } else if let Target::Enemy(enemy) = target {
                if state.maat_opponent(enemy) {
                    for _ in 0..d.power {
                        state.maat.dispel(0);
                    }
                }
            } else if let Target::Friendly(r) = target {
                if state.pets.hostile().admits(r) {
                    let benefits = state.pets.hostile().benefits();
                    state.pets.hostile_mut().clear_benefits();
                    let mut removed = 0;
                    for benefit in benefits.into_iter().filter(|b| b.remaining > 0) {
                        if removed < d.power {
                            removed += 1;
                        } else {
                            state.pets.hostile_mut().apply_benefit(benefit);
                        }
                    }
                }
            }
            Ok(0)
        }
        Effect::Slow => {
            native_control(state, target, Spell::Slow, divisor);
            Ok(0)
        }
        Effect::Sleep => {
            native_control(state, target, Spell::Sleep, divisor);
            Ok(0)
        }
        Effect::Gravity => {
            native_control(state, target, Spell::Gravity, divisor);
            Ok(0)
        }
        Effect::Nightmare => {
            native_control(state, target, Spell::SleepII, divisor);
            native_control(state, target, Spell::Poison, divisor);
            Ok(0)
        }
        _ => {
            let _ = pet;
            Ok(0)
        }
    }
}
fn odin_ordinary(state: &State, id: u32) -> bool {
    let Some(area) = state.area.as_deref() else {
        return false;
    };
    let Some(round) = state.round_for_actor(id).filter(|r| r.active()) else {
        return false;
    };
    if !matches!(round.opponent, crate::practice::Opponent::Area(_)) {
        return false;
    }
    crate::regional_content::actors(area.binding().area_ordinal).is_ok_and(|rows| {
        rows.into_iter().any(|row| {
            row.id == id
                && row.role == crate::area::Role::Hostile
                && round
                    .enemy_reference()
                    .is_some_and(|n| n.id == row.enemy_id)
        })
    })
}
fn harmful(
    state: &mut State,
    pet: crate::pets::State,
    paid: smn::PactPayment,
) -> Result<u16, String> {
    let d = *paid.id.definition();
    let merits = smn::earned_merits(state.career, state.summoner_rewards.merits());
    let mut total = 0u16;
    if let Some(center) = pet_actions::target_position(state, paid.target).filter(|_| d.area) {
        super::area_targets::gather(state, center, 10., 0)?;
    }
    for target in hostile_targets(state, pet, paid.target, d.area) {
        let Some(defender) = target_fighter(state, target) else {
            continue;
        };
        if !dragoon_actions::targetable(
            state,
            match target {
                Target::Friendly(r) => r,
                Target::Enemy(_) => pet.recipient().ok_or("Source retired")?,
            },
        ) {
            continue;
        }
        let mut actual = 0u16;
        if d.effect == Effect::Physical {
            let mut attacker = pet_actions::fighter_with_effects(state, pet)?;
            attacker.accuracy = attacker.accuracy.saturating_add(
                state
                    .gear_summoning()
                    .saturating_sub(smn::skill_cap(pet.level()))
                    / 3,
            );
            for _ in 0..d.hits {
                let chance = crate::melee_skills::hit_rate(
                    attacker.accuracy,
                    defender.evasion,
                    attacker.level,
                    defender.level,
                );
                if state.tactical.skills.roll(chance) {
                    let raw =
                        crate::physical::resolve(attacker, defender, &mut state.tactical.skills);
                    let raw = state.job_scale(raw, "blood_pact_damage", 3);
                    let amount = (u32::from(raw)
                        * u32::from(
                            d.power
                                + paid
                                    .paid_tp
                                    .saturating_add(smn::pact_tp_bonus(
                                        state.career,
                                        paid.id,
                                        merits,
                                    ))
                                    .min(3000)
                                    / 100,
                        )
                        / 100
                        / u32::from(d.hits))
                    .min(u32::from(u16::MAX)) as u16;
                    actual = actual.saturating_add(deal(
                        state,
                        pet,
                        target,
                        amount,
                        false,
                        paid.id.action(),
                        d.area,
                    )?);
                }
            }
        } else {
            let spell = spell_for(d.summon);
            let (id, adjustment) = match target {
                Target::Enemy(id) => (
                    id,
                    crate::campaign_magic::elemental_resistance_adjustment(id, spell),
                ),
                Target::Friendly(Recipient::HostilePet { owner, .. }) => (
                    owner,
                    state
                        .pet_effects
                        .magic_resistance_bonus(state.pets.hostile(), spell),
                ),
                _ => continue,
            };
            let divisor = crate::campaign_magic::resistance_divisor_with_adjustment(
                state.clock.ticks(),
                spell,
                id,
                pet.level(),
                defender.level,
                adjustment - smn::pet_magic_accuracy(state.career, merits) as i16
                    + crate::bard_enfeebling::pact_element(d).map_or(0, |element| {
                        super::bard_enfeebling_actions::element_bonus(state, target, element)
                    }),
            );
            if matches!(d.effect, Effect::Magical | Effect::Odin) && divisor > 0 {
                // Odin's bounded policy defeats ordinary non-boss targets only;
                // named/trial encounters receive finite damage and never a win callback.
                let amount = if d.effect == Effect::Odin
                    && matches!(target,Target::Enemy(id) if odin_ordinary(state,id))
                {
                    state.round_for_actor(id).map_or(d.power, |r| r.enemy_hp)
                } else {
                    d.power
                        .saturating_add(state.gear_summoning() / 2)
                        .saturating_add(
                            paid.paid_tp
                                .saturating_add(smn::pact_tp_bonus(state.career, paid.id, merits))
                                .min(3000)
                                / 10,
                        )
                        .saturating_add(smn::pet_magic_attack(state.career, merits))
                        .saturating_add(u16::from(merits.pact_rank(d.summon)) * 10)
                } / u16::from(divisor);
                actual = deal_v2(
                    state,
                    pet,
                    target,
                    amount,
                    true,
                    paid.id.action(),
                    d.area,
                    crate::puppetmaster_damage::DamageFlavor::Magical(Some(d.element())),
                )?;
            } else {
                harmful_effect(state, pet, target, d, u16::from(divisor))?;
            }
        }
        if actual > 0 {
            for spell in match paid.id.0 {
                513 => vec![Spell::Poison],
                528 => vec![Spell::Blind],
                529 | 627 => vec![Spell::Paralyze],
                560 | 563 => vec![Spell::Slow],
                562 => vec![Spell::Bind],
                567 | 624 | 630 => vec![Spell::Stun],
                _ => Vec::new(),
            } {
                native_control(state, target, spell, 1);
            }
        }
        if actual > 0 && paid.id.0 == 578 {
            match target {
                Target::Enemy(id) => {
                    let (scene, pop) = pet_actions::scene(state);
                    state.summoner_wards.apply_enemy(
                        scene,
                        pop,
                        id,
                        EnemyEffect::EvasionDown,
                        10,
                        3600,
                    );
                }
                Target::Friendly(r) if state.pets.hostile().admits(r) => {
                    state.summoner_wards.apply_pet(
                        state.pets.hostile(),
                        EnemyEffect::EvasionDown,
                        10,
                        3600,
                    );
                }
                _ => {}
            }
        }
        total = total.saturating_add(actual);
    }
    Ok(total)
}

/// Returns true for an avatar-owned action even when its original target has
/// disappeared. Consuming a stale action never falls through to generic melee.
pub(super) fn impact(
    state: &mut State,
    hostile: bool,
    pet: crate::pets::State,
    pending: crate::pets::Pending,
) -> Result<bool, String> {
    if (390..=397).contains(&pending.action) {
        if hostile {
            return Ok(true);
        }
        let Some(s) = Summon::from_profile(pet.profile()?.reference.id).filter(|s| s.spirit())
        else {
            return Ok(true);
        };
        if pending.action != 390 + s as u16
            || pending.generation != pet.generation()
            || pending.scene != pet_actions::scene(state).0
            || pending.paid_mp != if s == Summon::LightSpirit { 12 } else { 15 }
            || pending.paid_tp != 0
        {
            return Ok(true);
        }
        if !pet_actions::target_position(state, pending.target)
            .is_some_and(|p| pet_actions::reaches(state, pet.position(), p, 20.))
        {
            return Ok(true);
        }
        let power = 60 + u16::from(pet.level()) * 2;
        let power = if s == Summon::LightSpirit {
            power
        } else {
            power + 5 * state.job_rank("spirit_mag_damage")
        };
        if s == Summon::LightSpirit {
            if let Target::Friendly(r) = pending.target {
                let actual = heal(state, r, power);
                super::bard_sleep_actions::direct_heal(state, Target::Friendly(r), actual);
                healing_hate(state, pet, actual)?;
            }
        } else if let Some(f) = target_fighter(state, pending.target) {
            let spell = spell_for(s);
            let id = match pending.target {
                Target::Enemy(id) => id,
                Target::Friendly(Recipient::HostilePet { owner, .. }) => owner,
                _ => return Ok(true),
            };
            let div = crate::campaign_magic::resistance_divisor_with_adjustment(
                state.clock.ticks(),
                spell,
                id,
                pet.level(),
                f.level,
                super::bard_enfeebling_actions::threshold_bonus(state, pending.target, spell),
            );
            if div > 0 {
                deal_v2(
                    state,
                    pet,
                    pending.target,
                    power / u16::from(div),
                    true,
                    pending.action,
                    false,
                    crate::puppetmaster_damage_catalog::spell(spell),
                )?;
            }
        }
        return Ok(true);
    }
    let Ok(id) = Id::from_action(pending.action) else {
        return Ok(false);
    };
    if hostile {
        return npc_impact(state, pet, pending, id);
    }
    let Some(paid) = state.summoner.payment() else {
        return Ok(true);
    };
    state.summoner.clear_payment();
    let exact = paid.id == id
        && paid.generation == pet.generation()
        && pending.generation == pet.generation()
        && paid.scene == pending.scene
        && paid.scene == pet_actions::scene(state).0
        && paid.population == pet_actions::scene(state).1
        && paid.target == pending.target
        && pending.paid_mp == 0
        && pending.paid_tp == 0
        && pet.profile()?.reference.id == paid.summon.profile();
    let mut amount = 0;
    if exact
        && pet.alive()
        && pet.placed()
        && !super::bard_sleep_actions::pet_blocked(state, pet)
        && pet_actions::target_position(state, paid.target)
            .is_some_and(|p| pet_actions::reaches(state, pet.position(), p, 25.))
    {
        amount = if id.definition().hostile() {
            harmful(state, pet, paid)?
        } else {
            beneficial(state, pet, paid)?
        };
        state.summoner.gain_skill(state.career);
    }
    state.battle.push(
        state.clock.ticks(),
        crate::battle::Kind::BloodPact {
            id,
            target: paid.target,
            amount,
        },
    );
    if paid.summon.terminal() {
        pet_actions::release_player(state)?;
    }
    pet_actions::settle_lifecycle(state)?;
    Ok(true)
}

pub(super) fn ensure_maat_pet(state: &mut State) -> Result<(), String> {
    if state.maat.job() != Some(crate::jobs::Job::Summoner)
        || state.maat.summoner_pet_generation().is_some()
    {
        return Ok(());
    }
    let owner = crate::limit_break::stars::SUMMONER_MAAT;
    if !state.stars.in_trial() || !state.round_for_actor(owner).is_some_and(|r| r.active()) {
        return Ok(());
    }
    if state.pets.hostile().present() {
        return Err("Maat's independent Summoner avatar slot is occupied".into());
    }
    let (scene, population) = pet_actions::scene(state);
    if !state
        .pets
        .hostile_mut()
        .admit(crate::pets::Admission::called(
            Owner::Hostile(owner),
            Summon::Garuda.profile(),
            66,
            scene,
            population,
        )?)?
    {
        return Err("Independent Maat avatar admission failed".into());
    }
    if !state
        .maat
        .bind_summoner_pet(state.pets.hostile().generation())
    {
        return Err("Maat avatar attempt changed".into());
    }
    Ok(())
}
pub(super) fn maat_event(state: &mut State, event: crate::maat::Event) -> Result<bool, String> {
    let (ward, flow) = match event {
        crate::maat::Event::AstralFlow => return Ok(true),
        crate::maat::Event::SummonerPact { ward, astral_flow } => (ward, astral_flow),
        _ => return Ok(false),
    };
    let pet = state.pets.hostile();
    if state.maat.job() != Some(crate::jobs::Job::Summoner)
        || state.maat.summoner_pet_generation() != Some(pet.generation())
        || !pet.alive()
        || !pet.placed()
        || pet.pending().is_some()
        || pet.recovery() > 0
        || super::bard_sleep_actions::pet_blocked(state, pet)
    {
        return Ok(true);
    }
    let owner = crate::limit_break::stars::SUMMONER_MAAT;
    let id = if ward {
        Id(594)
    } else if flow {
        Id(600)
    } else {
        Id(597)
    };
    let target = if ward {
        Target::Enemy(owner)
    } else {
        pet.target()
            .filter(|t| matches!(t, Target::Friendly(_)))
            .unwrap_or(Target::Friendly(Recipient::Player))
    };
    if !pet_actions::target_position(state, target)
        .is_some_and(|p| pet_actions::reaches(state, pet.position(), p, 20.))
    {
        return Ok(true);
    }
    let d = id.definition();
    let Some(cost) = d.cost(pet.level(), state.maat.mp()) else {
        return Ok(true);
    };
    let mut duel = state.maat;
    if !duel.begin_summoner_pact(pet.generation(), id, ward, flow, cost) {
        return Ok(true);
    }
    if !state
        .pets
        .hostile_mut()
        .begin_action(id.action(), target, d.windup, d.recovery, 0, 0)
    {
        return Err("Independent paid Maat pact could not start".into());
    }
    state.maat = duel;
    Ok(true)
}
fn npc_impact(
    state: &mut State,
    pet: crate::pets::State,
    pending: crate::pets::Pending,
    id: Id,
) -> Result<bool, String> {
    let paid = state.maat.summoner_paid_pact();
    state.maat.clear_summoner_pact();
    let owner = crate::limit_break::stars::SUMMONER_MAAT;
    if paid.is_none_or(|(p, _)| p != id)
        || state.maat.job() != Some(crate::jobs::Job::Summoner)
        || state.maat.summoner_pet_generation() != Some(pet.generation())
        || pet.owner() != Some(Owner::Hostile(owner))
        || pending.generation != pet.generation()
        || pending.scene != pet_actions::scene(state).0
        || pending.paid_mp != 0
        || pending.paid_tp != 0
        || !pet_actions::target_position(state, pending.target)
            .is_some_and(|p| pet_actions::reaches(state, pet.position(), p, 20.))
    {
        return Ok(true);
    }
    let d = id.definition();
    let mut amount = 0;
    if d.group == Group::Ward {
        if pending.target == Target::Enemy(owner) {
            if let Some(mut r) = state.round_for_actor(owner).filter(|r| r.active()) {
                amount = d.power.min(
                    crate::limit_break::stars::trial(crate::jobs::Job::Summoner)
                        .hp
                        .saturating_sub(r.enemy_hp),
                );
                r.enemy_hp += amount;
                store_control_round(state, r)?;
            }
        }
    } else if let Target::Friendly(recipient) = pending.target {
        if dragoon_actions::targetable(state, recipient) {
            let power = d.power.saturating_add(90);
            amount = match recipient {
                Recipient::Player => {
                    let n = state.real_magic.effects.magical(0, power);
                    let n = paladin_actions::magic_damage(state, 0, n);
                    let actual = hurt_player(state, n);
                    sync_player_hp(state);
                    actual
                }
                Recipient::Companion(m)
                    if state.party_battle.used() && state.party_battle.actor(m).hp > 0 =>
                {
                    let n = state.real_magic.effects.magical(m as u8, power);
                    let n = paladin_actions::magic_damage(state, m as u8, n);
                    hurt_companion(state, m, n)
                }
                Recipient::PlayerPet { .. } if state.pets.player().admits(recipient) => {
                    let n = state.pets.player().magical_damage(power);
                    beastmaster_actions::hurt_player_pet_from_v2(
                        state,
                        n,
                        true,
                        pet.recipient().map(Target::Friendly),
                        id.action(),
                        AttackKind::Special,
                        false,
                        if d.effect == Effect::Magical {
                            crate::puppetmaster_damage::DamageFlavor::Magical(Some(d.element()))
                        } else {
                            crate::puppetmaster_damage::DamageFlavor::Unknown
                        },
                        crate::puppetmaster_damage::PacketRole::Primary,
                    )?
                }
                _ => 0,
            };
            if amount > 0 {
                let cap = match recipient {
                    Recipient::Player => state.resource_caps().hp,
                    Recipient::Companion(m) => state.party_battle.member_caps(m).hp,
                    Recipient::PlayerPet { .. } => {
                        state.puppetmaster_pet_caps(state.pets.player()).hp
                    }
                    _ => 1,
                };
                state
                    .pets
                    .hostile_mut()
                    .recipient_hurt_with_cap(recipient, amount, cap);
            }
        }
    }
    state.battle.push(
        state.clock.ticks(),
        crate::battle::Kind::BloodPact {
            id,
            target: pending.target,
            amount,
        },
    );
    pet_actions::settle_lifecycle(state)?;
    Ok(true)
}

/// Strict enclosing checkpoint proof for new paid channels. A legacy generic
/// Carbuncle4 with no new SMN records retains its historical PET semantics.
pub(super) fn validate_checkpoint(cp: &Checkpoint, scene: u64) -> Result<(), String> {
    cp.summoner.validate(
        cp.career,
        cp.health.hp > 0,
        cp.pets.player(),
        cp.summoner_rewards.merits(),
    )?;
    cp.summoner_wards.validate()?;
    cp.summoner_wards.validate_pets(cp.pets)?;
    if cp
        .summoner_wards
        .enemy_scene()
        .is_some_and(|p| p != (scene, cp.area_identity))
    {
        return Err("Summoner native debuffs differ from saved scene/population".into());
    }
    let player_pet = cp.pets.player();
    if player_pet.alive()
        && player_pet.kind() == Some(Kind::Avatar)
        && player_pet.profile_reference().is_some_and(|p| p.id != 4)
    {
        let summon = player_pet
            .profile_reference()
            .and_then(|p| Summon::from_profile(p.id))
            .ok_or("Unknown player avatar profile")?;
        if !cp.summoner_rewards.has_summon(summon) || cp.summoner.generation() == 0 {
            return Err("Player avatar lacks its earned contract and paid summon history".into());
        }
        if summon.terminal() && cp.summoner.payment().is_none() {
            return Err("Terminal avatar has no single prepaid action".into());
        }
    }
    for id in cp.summoner_wards.enemy_ids() {
        if !cp
            .combat_rounds()
            .into_iter()
            .flatten()
            .any(|r| r.active() && r.opponent.npc_id() == id)
        {
            return Err("Summoner debuff has no actual living saved enemy".into());
        }
    }
    if let Some(paid) = cp.summoner.summon() {
        if paid.scene != scene
            || paid.population != cp.area_identity
            || cp.pets.player().present()
            || cp.real_magic.cast().is_some()
            || cp.magic.casting.is_some()
            || cp.projectile.busy()
        {
            return Err("Saved summon differs from its original paid master channel".into());
        }
    }
    if let Some(paid) = cp.summoner.payment() {
        let pet = cp.pets.player();
        let terminal_wait = paid.summon.terminal() && !pet.placed() && pet.pending().is_none();
        if !cp.summoner_rewards.has_summon(paid.summon)
            || paid.scene != scene
            || paid.population != cp.area_identity
            || pet.owner() != Some(Owner::Player)
            || pet.generation() != paid.generation
            || pet.profile()?.reference.id != paid.summon.profile()
            || !terminal_wait
                && pet.pending().is_none_or(|p| {
                    p.action != paid.id.action()
                        || p.generation != paid.generation
                        || p.target != paid.target
                        || p.scene != paid.scene
                        || p.paid_mp != 0
                        || p.paid_tp != 0
                })
        {
            return Err(
                "Saved pact differs from its actual prepaid master and avatar channel".into(),
            );
        }
    }
    if let Some(p) = cp.pets.player().pending() {
        if (300..=378).contains(&p.action) && cp.summoner.payment().is_none() {
            return Err("Avatar pact has no paid Summoner receipt".into());
        }
        if (390..=397).contains(&p.action) {
            let pet = cp.pets.player();
            let s = pet
                .profile()
                .ok()
                .and_then(|d| Summon::from_profile(d.reference.id))
                .ok_or("Spirit action has no actual summon profile")?;
            if !s.spirit()
                || p.action != 390 + s as u16
                || !cp.summoner_rewards.has_summon(s)
                || p.paid_mp != if s == Summon::LightSpirit { 12 } else { 15 }
                || p.paid_tp != 0
                || pet.recast(0) == 0
            {
                return Err("Spirit cast has no actual finite payment/clock".into());
            }
        }
    }
    let npc = cp.pets.hostile();
    if cp.maat.job() == Some(crate::jobs::Job::Summoner) {
        if let Some(g) = cp.maat.summoner_pet_generation() {
            if !cp.maat.summoner_pet_defeated()
                && (!npc.alive()
                    || npc.generation() != g
                    || npc.profile()?.reference.id != Summon::Garuda.profile()
                    || npc.owner()
                        != Some(Owner::Hostile(crate::limit_break::stars::SUMMONER_MAAT)))
            {
                return Err("Maat Summoner avatar source generation changed".into());
            }
        }
        if let Some((id, _)) = cp.maat.summoner_paid_pact() {
            if npc.pending().is_none_or(|p| {
                (if id.definition().group == Group::Ward {
                    p.target != Target::Enemy(crate::limit_break::stars::SUMMONER_MAAT)
                } else {
                    !matches!(
                        p.target,
                        Target::Friendly(
                            Recipient::Player
                                | Recipient::Companion(_)
                                | Recipient::PlayerPet { .. }
                        )
                    )
                }) || p.action != id.action()
                    || p.generation != npc.generation()
                    || p.paid_mp != 0
                    || p.paid_tp != 0
            }) {
                return Err(
                    "Maat pact receipt differs from its independently paid avatar channel".into(),
                );
            }
        }
    }
    if let Some(p) = npc.pending() {
        if (300..=378).contains(&p.action) && cp.maat.summoner_paid_pact().is_none() {
            return Err("Hostile avatar pact lacks its independent Maat payment".into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod puppetmaster_effects_tests {
    use super::*;
    #[test]
    fn puppetmaster_effects_actual_avatar_damage_tracks_single_area_and_magical_packets() {
        let mut a = summoner_tests::fixture();
        summoner_tests::summon(&mut a, Summon::Carbuncle);
        let recipient = puppetmaster_effects_actions::fixture_hostile_shadow(&mut a);
        let source = a.state.pets.player();
        let target = Target::Friendly(recipient);
        let hp = a.state.pets.hostile().hp();
        let action = Id::ALL[0].action();
        assert_eq!(
            deal(&mut a.state, source, target, 100, false, action, true).unwrap(),
            100
        );
        assert_eq!(a.state.puppetmaster_effects.hostile.shadows, 1);
        assert_eq!(
            deal(&mut a.state, source, target, 100, true, action, false).unwrap(),
            100
        );
        assert_eq!(a.state.puppetmaster_effects.hostile.shadows, 1);
        assert_eq!(
            deal(&mut a.state, source, target, 100, false, action, false).unwrap(),
            0
        );
        assert_eq!(a.state.puppetmaster_effects.hostile.shadows, 0);
        assert_eq!(a.state.pets.hostile().hp(), hp - 200);
    }
}
