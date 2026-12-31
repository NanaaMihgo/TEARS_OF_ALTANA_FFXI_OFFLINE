//! Independent wyvern movement/auto-assist and paid automatic breath impacts.
use super::*;
use crate::dragoon::{self as drg, BreathKind, MasterAction, Mode};
use crate::pets::{Kind, Owner, Recipient, Status, Target};
use crate::puppetmaster_effects::AttackKind;

fn offensive_element(state: &State, target: Target) -> BreathKind {
    // Weakness selection is a bounded authored policy: the six native elements
    // compete by the existing target resistance catalog, with stable tie order.
    BreathKind::ALL
        .into_iter()
        .filter(|k| k.element().is_some())
        .min_by_key(|kind| {
            let spell = breath_spell(*kind).expect("elemental breath");
            let legacy = match target {
                Target::Enemy(enemy) => {
                    crate::campaign_magic::elemental_resistance_adjustment(enemy, spell)
                }
                Target::Friendly(r) if state.pets.hostile().admits(r) => state
                    .pet_effects
                    .magic_resistance_bonus(state.pets.hostile(), spell),
                Target::Friendly(_) => 0,
            };
            legacy - super::bard_enfeebling_actions::threshold_bonus(state, target, spell)
        })
        .unwrap_or(BreathKind::Flame)
}
fn breath_spell(kind: BreathKind) -> Option<crate::spellbook::Spell> {
    use crate::spellbook::Spell;
    match kind {
        BreathKind::Flame => Some(Spell::Fire),
        BreathKind::Frost => Some(Spell::Blizzard),
        BreathKind::Gust => Some(Spell::Aero),
        BreathKind::Sand => Some(Spell::Stone),
        BreathKind::Lightning => Some(Spell::Thunder),
        BreathKind::Hydro => Some(Spell::Water),
        _ => None,
    }
}
fn health(state: &State, recipient: Recipient) -> Option<(u16, u16)> {
    match recipient {
        Recipient::Player if state.health.hp > 0 => {
            Some((state.health.hp, state.resource_caps().hp))
        }
        Recipient::Companion(m) if state.party_battle.used() => {
            let a = state.party_battle.actor(m);
            (state.career.party().is_active(m) && a.hp > 0 && a.placed)
                .then(|| (a.hp, state.party_battle.member_caps(m).hp))
        }
        _ => None,
    }
}
fn healing_target(state: &State) -> Option<Recipient> {
    std::iter::once(Recipient::Player)
        .chain(state.career.party().members().map(Recipient::Companion))
        .filter_map(|r| {
            let (hp, cap) = health(state, r)?;
            (drg::State::healing_eligible(state.career, r, hp, cap)
                && pet_actions::target_position(state, Target::Friendly(r)).is_some_and(|p| {
                    pet_actions::reaches(state, state.pets.player().position(), p, 20.)
                }))
            .then_some((r, hp, cap))
        })
        .min_by(|(_, ah, ac), (_, bh, bc)| {
            (u32::from(*ah) * u32::from(*bc)).cmp(&(u32::from(*bh) * u32::from(*ac)))
        })
        .map(|(r, _, _)| r)
}

pub(super) fn rest_needed(state: &State) -> bool {
    let pet = state.pets.player();
    wyvern_rest_context(
        state.career,
        state.health.hp,
        pet,
        state.dragoon.generation(),
        state.player.position,
        state.practice.is_some_and(|r| r.active()) || state.battle_group.active(),
    ) && pet_actions::reaches(state, state.player.position, pet.position(), 20.)
}
/// Root invokes this only for an actual accepted master rest-clock pulse.
pub(super) fn rest_pulse(state: &mut State) {
    if rest_needed(state) {
        let amount = (state.pets.player().caps().hp / 20).max(1);
        state.pets.player_mut().heal(amount);
    }
}
fn master_cleanse(state: &State) -> Option<Status> {
    use crate::friendly_afflictions::Effect;
    [
        (Status::Poison, Effect::Poison),
        (Status::Blind, Effect::Blind),
        (Status::Paralyze, Effect::Paralyze),
    ]
    .into_iter()
    .find_map(|(s, e)| (state.afflictions.remaining(0, e) > 0).then_some(s))
}

/// Called only at a native executor's actual completion boundary. Refused or
/// interrupted actions cancel their captured receipt instead of calling here.
pub(super) fn master_completed(state: &mut State, completed: MasterAction) -> Result<(), String> {
    let Some(admitted) = state.dragoon.master() else {
        return Ok(());
    };
    if admitted.action != completed {
        return Ok(());
    }
    if state.bard_sleep_available
        && super::bard_sleep_actions::pet_blocked(state, state.pets.player())
    {
        state.dragoon.cancel_master();
        return Ok(());
    }
    let mut next = state.clone();
    let Some(receipt) = next.dragoon.complete_master(next.pets.player()) else {
        state.dragoon.cancel_master();
        return Ok(());
    };
    let mode = drg::mode(next.career);
    let merits = next.dragoon_rewards.merits();
    let payment = if completed.is_weapon_skill() {
        if mode == Mode::Healing {
            master_cleanse(&next).and_then(|status| {
                next.dragoon.reserve_cleanse(
                    next.career,
                    merits,
                    next.pets.player_mut(),
                    receipt,
                    status,
                )
            })
        } else {
            let target = completed.target().expect("weapon skill original target");
            if pet_actions::target_position(&next, target).is_none() {
                None
            } else {
                let kind = offensive_element(&next, target);
                next.dragoon.reserve_breath(
                    next.career,
                    merits,
                    next.pets.player_mut(),
                    receipt,
                    kind,
                    target,
                )
            }
        }
    } else if mode != Mode::Offensive {
        healing_target(&next).and_then(|r| {
            next.dragoon.reserve_breath(
                next.career,
                merits,
                next.pets.player_mut(),
                receipt,
                BreathKind::Healing,
                Target::Friendly(r),
            )
        })
    } else {
        None
    };
    if let Some(p) = payment {
        if p.element().is_some() {
            next.pets.player_mut().set_target(Some(p.target));
            next.pets.player_mut().set_order(crate::pets::Order::Attack);
        }
    }
    *state = next;
    Ok(())
}

pub(super) fn tick(state: &mut State) -> Result<(), String> {
    ensure_maat_pet(state)?;
    let pet = state.pets.player();
    if pet.kind() != Some(Kind::Wyvern) || !pet.alive() {
        return Ok(());
    }
    if state.dragoon.payment().is_some() {
        if super::bard_sleep_actions::pet_blocked(state, pet) {
            if pet
                .pending()
                .is_some_and(|p| (201..=208).contains(&p.action))
            {
                state.pets.player_mut().cancel_action();
            }
            state.dragoon.clear_payment();
        } else {
            state.dragoon.start_breath(state.pets.player_mut());
        }
        return Ok(());
    }
    // Auto-assist admits only an already real living encounter. It neither
    // fabricates an owner claim nor starts the master's autoattack.
    if pet.placed() && pet.pending().is_none() && pet.order() != crate::pets::Order::Stay {
        let valid = pet
            .target()
            .is_some_and(|t| pet_actions::target_position(state, t).is_some());
        if !valid {
            if let Some(round) = state.practice.filter(|r| r.active()) {
                let target = Target::Enemy(round.opponent.npc_id());
                state.pets.player_mut().set_target(Some(target));
                state
                    .pets
                    .player_mut()
                    .set_order(crate::pets::Order::Attack);
                pet_hate!(state).enmity_claim(round.opponent.npc_id(), 1, 0)?;
            }
        }
    }
    Ok(())
}

pub(super) fn resolve_breath(
    state: &mut State,
    pet: crate::pets::State,
    pending: crate::pets::Pending,
) -> Result<bool, String> {
    if !(201..=208).contains(&pending.action) {
        return Ok(false);
    }
    let Some(paid) = state.dragoon.payment() else {
        return Ok(true);
    };
    let valid = paid.started
        && paid.action == pending.action
        && paid.generation == pending.generation
        && pet.generation() == pending.generation
        && paid.scene == pending.scene
        && paid.population == pet.population()
        && paid.target == pending.target
        && pending.remaining == 0
        && pending.paid_mp == 0
        && pending.paid_tp == 0
        && state
            .pets
            .player()
            .admits(pet.recipient().ok_or("Breath source retired")?)
        && !super::bard_sleep_actions::pet_blocked(state, pet)
        && pet_actions::target_position(state, paid.target)
            .is_some_and(|p| pet_actions::reaches(state, pet.position(), p, 20.));
    let mut actual = 0;
    let gear = state.gear(crate::gear_mods::Mod::WyvernBreath).clamp(0, 64) as u32;
    if valid {
        if paid.healing() {
            if let Target::Friendly(r) = paid.target {
                let power = paid
                    .power
                    .saturating_add(10 * state.job_rank("wyvern_breath_effect"))
                    .saturating_add((u32::from(pet.caps().hp) * gear / 256) as u16);
                actual = heal(state, r, power)?;
                // Spirit Bond: the wyvern has the same HP back.
                if state.job_kit.active(crate::job_kit::Effect::SpiritBond) {
                    state.pets.player_mut().heal(power);
                }
                healing_hate(state, pet, actual)?;
            }
        } else if paid.cleanse() {
            if let Some(status) = paid.cleanse_status() {
                use crate::friendly_afflictions::Effect;
                let effect = match status {
                    Status::Poison => Some(Effect::Poison),
                    Status::Blind => Some(Effect::Blind),
                    Status::Paralyze => Some(Effect::Paralyze),
                    _ => None,
                };
                if let Some(effect) = effect {
                    actual = u16::from(state.afflictions.remove(0, effect));
                }
            }
        } else {
            actual = elemental_impact(state, pet, paid)?;
        }
    }
    state.dragoon.clear_payment();
    state.battle.push(
        state.clock.ticks(),
        crate::battle::Kind::WyvernBreath {
            pet: pet
                .recipient()
                .ok_or("Breath source lacks its generation")?,
            target: paid.target,
            action: paid.action,
            amount: actual,
        },
    );
    pet_actions::settle_lifecycle(state)?;
    Ok(true)
}

fn heal(state: &mut State, r: Recipient, power: u16) -> Result<u16, String> {
    let actual = match r {
        Recipient::Player if state.health.hp > 0 => {
            let before = state.health.hp;
            state.health.heal_for_cap(power, state.resource_caps().hp);
            sync_player_hp(state);
            state.health.hp.saturating_sub(before)
        }
        Recipient::Companion(m) if state.party_battle.used() => {
            state
                .party_battle
                .heal_member(state.career.party(), m, power)
        }
        _ => 0,
    };
    super::bard_sleep_actions::direct_heal(state, Target::Friendly(r), actual);
    Ok(actual)
}
fn healing_hate(state: &mut State, pet: crate::pets::State, actual: u16) -> Result<(), String> {
    if actual == 0 {
        return Ok(());
    }
    let rounds = state.combat_rounds();
    for round in rounds.into_iter().flatten().filter(|r| r.active()) {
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
            pet.recipient().ok_or("Healing source retired")?,
            actual.saturating_add(1),
            actual.saturating_mul(3),
        )?;
    }
    Ok(())
}

fn elemental_impact(
    state: &mut State,
    pet: crate::pets::State,
    payment: drg::BreathPayment,
) -> Result<u16, String> {
    let spell = breath_spell(payment.kind).ok_or("Elemental breath lacks an element")?;
    let (target_id, level, adjustment, burst) = match payment.target {
        Target::Enemy(enemy) => {
            let Some(r) = state.round_for_actor(enemy).filter(|r| r.active()) else {
                return Ok(0);
            };
            (
                enemy,
                crate::melee_skills::foe_level(r),
                crate::campaign_magic::elemental_resistance_adjustment(enemy, spell),
                state.skillchains.burst(spell).is_some(),
            )
        }
        Target::Friendly(r @ Recipient::HostilePet { owner, .. })
            if state.pets.hostile().admits(r) =>
        {
            let p = state.pets.hostile();
            (
                owner,
                p.level(),
                state.pet_effects.magic_resistance_bonus(p, spell),
                state.pet_effects.burst(p, spell).is_some(),
            )
        }
        _ => return Ok(0),
    };
    // The old breath magic-burst benefit is accuracy only. No damage multiplier.
    let adjustment = adjustment
        - i16::try_from(payment.accuracy_bonus).unwrap_or(25)
        - i16::try_from(state.trait_value(crate::trait_book::id::STRAFE)).unwrap_or(0)
        - if burst { 20 } else { 0 }
        + super::bard_enfeebling_actions::threshold_bonus(state, payment.target, spell);
    let divisor = crate::campaign_magic::resistance_divisor_with_adjustment(
        state.clock.ticks(),
        spell,
        target_id,
        pet.level(),
        level,
        adjustment,
    );
    if divisor == 0 {
        return Ok(0);
    }
    let gear = state.gear(crate::gear_mods::Mod::WyvernBreath).clamp(0, 64) as u32;
    let more = 10 * u32::from(state.job_rank("wyvern_breath_effect"));
    let damage =
        ((u32::from(payment.power) + more) * (256 + gear) / 256) as u16 / u16::from(divisor);
    let actual = match payment.target {
        Target::Enemy(enemy) => {
            let mut round = state
                .round_for_actor(enemy)
                .ok_or("Breath encounter disappeared")?;
            let actual = round.support_magic_damage(damage);
            store_control_round(state, round)?;
            if actual > 0 {
                pet_hate!(state).enmity_damage(enemy, actual)?;
                hurt_control_target(state, enemy, true);
            }
            if round.outcome == crate::practice::Outcome::Won
                && state
                    .practice
                    .is_none_or(|primary| primary.opponent != round.opponent)
            {
                award_control_secondary(state, round)?;
            }
            actual
        }
        Target::Friendly(r) => {
            let victim = state.pets.hostile();
            let damage = victim.magical_damage(damage);
            let damage = if state.puppetmaster_effects.adopted() {
                puppetmaster_actions::incoming_damage(state, victim, damage, true)
            } else {
                damage
            };
            let actual = pet_actions::apply_pet_damage_v2(
                state,
                victim,
                crate::puppetmaster_damage::IncomingV2 {
                    base: crate::puppetmaster_effects::Incoming {
                        attack: AttackKind::Special,
                        event: state.clock.ticks().saturating_add(1),
                        source: pet.recipient().map(Target::Friendly),
                        action: payment.action,
                        kind: crate::puppetmaster_effects::DamageKind::Magical,
                        amount: damage,
                        area: false,
                        retaliation: false,
                    },
                    flavor: crate::puppetmaster_damage::DamageFlavor::Breath(
                        payment.kind.element(),
                    ),
                    role: crate::puppetmaster_damage::PacketRole::Primary,
                },
            )?;
            if actual > 0 && state.pets.hostile().alive() {
                state.pets.hostile_mut().enmity_recipient(
                    pet.recipient().ok_or("Breath source retired")?,
                    actual.saturating_mul(2),
                    actual.saturating_mul(6),
                )?;
            }
            let _ = r;
            actual
        }
    };
    if actual > 0 {
        enemy_tp::add(state, payment.target, 45)?;
    }
    if state
        .practice
        .is_some_and(|r| r.outcome == crate::practice::Outcome::Won)
    {
        award_victory(state)?;
    }
    Ok(actual)
}

pub(super) fn ensure_maat_pet(state: &mut State) -> Result<(), String> {
    if state.maat.job() != Some(crate::jobs::Job::Dragoon)
        || state.maat.dragoon_pet_generation().is_some()
    {
        return Ok(());
    }
    let owner = crate::limit_break::stars::DRAGOON_MAAT;
    if !state.stars.in_trial()
        || !state
            .practice
            .is_some_and(|r| r.active() && r.opponent.npc_id() == owner)
    {
        return Ok(());
    }
    let (scene, population) = pet_actions::scene(state);
    let mut field = state.pets;
    if field.hostile().present() {
        return Err("Maat's independent wyvern slot is occupied".into());
    }
    if !field.hostile_mut().admit(crate::pets::Admission::called(
        Owner::Hostile(owner),
        3,
        66,
        scene,
        population,
    )?)? {
        return Err("Maat's once-per-attempt wyvern admission failed".into());
    }
    let mut maat = state.maat;
    if !maat.bind_dragoon_pet(field.hostile().generation()) {
        return Err("Maat wyvern attempt changed".into());
    }
    state.pets = field;
    state.maat = maat;
    Ok(())
}

/// This controller is independent of adoption of the player's SP/job books.
pub(super) fn maat_event(state: &mut State, event: crate::maat::Event) -> Result<bool, String> {
    if state.maat.job() != Some(crate::jobs::Job::Dragoon) {
        return Ok(false);
    }
    let owner = crate::limit_break::stars::DRAGOON_MAAT;
    match event {
        crate::maat::Event::SpiritSurge => {
            let pet = state.pets.hostile();
            if !pet.alive()
                || pet.kind() != Some(Kind::Wyvern)
                || state.maat.dragoon_pet_generation() != Some(pet.generation())
            {
                return Err("Maat Surge lost its captured living wyvern".into());
            }
            let strength = (pet_actions::fighter_with_effects(state, pet)?
                .stats
                .get(crate::attributes::Attribute::Strength)
                / 4)
            .max(1);
            if !state.maat.bind_dragoon_surge_strength(strength) {
                return Err("Maat Surge strength was already admitted".into());
            }
            let mut round = state
                .round_for_actor(owner)
                .filter(|r| r.active())
                .ok_or("Maat Surge owner disappeared")?;
            // Explicit authored fixed-cap arena approximation: never alter the
            // retained WAR profile or manufacture absorbed HP/TP.
            round.enemy_hp = round.enemy_hp.saturating_add(pet.hp()).min(round.max_hp());
            store_control_round(state, round)?;
            enemy_tp::add(state, Target::Enemy(owner), pet.tp())?;
            if let Some(recipient) = pet.recipient() {
                pet_actions::cancel_bound_casts(state, recipient);
            }
            state.pets.hostile_mut().retire();
            state.selected_hostile_pet = None;
            state.pet_effects.reconcile(state.pets);
            pet_offense::reconcile(state);
        }
        crate::maat::Event::DragoonJump { kind } => {
            if kind == 3 {
                if state.maat.dragoon_pet_generation() == Some(state.pets.hostile().generation()) {
                    state.pets.hostile_mut().cancel_action();
                }
                return Ok(true);
            }
            if !matches!(kind, 1 | 2)
                || !dragoon_actions::targetable(state, Recipient::Player)
                || !state.round_for_actor(owner).is_some_and(|r| r.active())
            {
                return Ok(true);
            }
            let round = state.round_for_actor(owner).expect("checked Maat owner");
            if !control_position(state, owner)
                .is_some_and(|p| pet_actions::reaches(state, p, state.player.position, 10.))
            {
                return Ok(true);
            }
            let source = crate::physical::enemy(state, round);
            let target = crate::physical::player(state);
            let damage = if state.tactical.skills.enabled() && state.party_battle.physical.enabled()
            {
                let chance = crate::melee_skills::hit_rate(
                    source.accuracy,
                    target.evasion,
                    source.level,
                    target.level,
                );
                if state.tactical.skills.roll(chance) {
                    crate::physical::resolve(source, target, &mut state.tactical.skills)
                } else {
                    0
                }
            } else {
                source.damage
            };
            let damage = (u32::from(damage) * if kind == 1 { 125 } else { 100 } / 100)
                .min(u32::from(u16::MAX)) as u16;
            let damage = state.gear_taken(
                state.paladin.incoming_physical(damage),
                crate::gear_mods::Mod::PhysicalTaken,
            );
            let actual = hurt_player(state, damage);
            if actual > 0 {
                let delay = crate::melee_skills::player_delay(state.career, state.inventory);
                samurai_normal_tp(
                    (store_tp_bonus(state), &mut state.tactical),
                    state.samurai,
                    false,
                    actual,
                    delay,
                    0,
                );
                enemy_tp::add(state, Target::Enemy(owner), 100)?;
                if state.maat.dragoon_surge_remaining() > 0 && kind == 2 {
                    let before = state.tactical.amount();
                    let drained = (u32::from(before) * u32::from(actual)
                        / u32::from(state.resource_caps().hp.max(1)))
                    .min(u32::from(before)) as u16;
                    state.tactical.clear();
                    state.tactical.weapon_skill_return(before - drained);
                }
            }
        }
        _ => return Ok(false),
    }
    Ok(true)
}

pub(super) fn validate_checkpoint(cp: &Checkpoint, scene: u64) -> Result<(), String> {
    if cp
        .pets
        .hostile()
        .benefits()
        .into_iter()
        .any(|b| b.spell.is_some())
    {
        return Err("NPC pet benefits have no authored acquisition producer".into());
    }
    if cp.maat.job() == Some(crate::jobs::Job::Dragoon) {
        let pet = cp.pets.hostile();
        match cp.maat.dragoon_pet_generation() {
            None if cp.stars.phase() == crate::limit_break::stars::Phase::Preparing
                && !pet.present() => {}
            Some(g)
                if cp.maat.dragoon_pet_defeated() && !pet.present() && pet.generation() == g => {}
            Some(g)
                if pet.alive()
                    && pet.kind() == Some(Kind::Wyvern)
                    && pet.generation() == g
                    && pet.owner()
                        == Some(Owner::Hostile(crate::limit_break::stars::DRAGOON_MAAT))
                    && pet.level() == 66 => {}
            _ => {
                return Err("Dragoon Maat wyvern differs from its once-per-attempt receipt".into());
            }
        }
    }
    if let Some(payment) = cp.dragoon.payment() {
        let target_live = match payment.target {
            Target::Enemy(enemy) => cp
                .combat_rounds()
                .into_iter()
                .flatten()
                .any(|r| r.active() && r.opponent.npc_id() == enemy),
            Target::Friendly(Recipient::Player) => cp.health.hp > 0,
            Target::Friendly(Recipient::Companion(m)) => {
                cp.party_battle.used()
                    && cp.career.party().is_active(m)
                    && cp.party_battle.actor(m).hp > 0
                    && cp.party_battle.actor(m).placed
            }
            Target::Friendly(r) => cp.pets.hostile().admits(r),
        };
        if payment.scene != scene || payment.population != cp.area_identity || !target_live {
            return Err("Paid wyvern breath lost its actual source or recipient".into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod puppetmaster_effects_tests {
    use super::*;
    #[test]
    fn puppetmaster_effects_paid_wyvern_breath_is_magical_and_preserves_physical_shadows() {
        let mut a = dragoon_tests::fixture();
        dragoon_tests::call(&mut a);
        let recipient = puppetmaster_effects_actions::fixture_hostile_shadow(&mut a);
        a.state
            .pets
            .player_mut()
            .set_order(crate::pets::Order::Stay);
        while a.state.pets.player().recovery() > 0 {
            a.state.pets.player_mut().tick();
        }
        // Keep the real breath finite and nonlethal for this low-level owner.
        let wound = a.state.pets.player().hp() - 60;
        assert_eq!(a.state.pets.player_mut().receive_damage(wound), wound);
        a.state.pets.player_mut().grant_tp(1000);
        let master = MasterAction::WeaponSkill {
            id: crate::weapon_skills::Id::DoubleThrust,
            target: Target::Friendly(recipient),
            paid_tp: 1000,
            effective_tp: 1000,
        };
        let source = a.state.pets.player();
        assert!(a.state.dragoon.capture_master(source, master).is_some());
        master_completed(&mut a.state, master).unwrap();
        let paid = a.state.dragoon.payment().unwrap();
        assert_eq!(paid.paid_tp, 1000);
        assert_eq!(a.state.pets.player().tp(), 0);
        assert!(a.state.dragoon.start_breath(a.state.pets.player_mut()));
        let remaining = a.state.pets.player().pending().unwrap().remaining;
        for _ in 0..remaining {
            a.state.pets.player_mut().tick();
        }
        let pending = a.state.pets.player_mut().take_ready_action().unwrap();
        let source = a.state.pets.player();
        let hp = a.state.pets.hostile().hp();
        assert!(resolve_breath(&mut a.state, source, pending).unwrap());
        assert!(a.state.pets.hostile().alive());
        assert!(a.state.pets.hostile().hp() < hp);
        assert_eq!(a.state.puppetmaster_effects.hostile.shadows, 1);
        assert!(a.state.dragoon.payment().is_none());
    }
}
