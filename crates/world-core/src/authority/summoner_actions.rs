//! Paid Summoner admissions and clocks. MP belongs to the real master; PET's
//! private mana is reserved for autonomous spirits and is never a pact wallet.
use super::*;
use crate::pets::{Kind, Order, Owner, Target};
use crate::summoner::{self as smn, Ability, Summon, UseContext};
use crate::summoner_pacts::Id;

fn busy(state: &State) -> bool {
    state.item_use.busy()
        || state.projectile.busy()
        || state.real_magic.cast().is_some()
        || state.magic.casting.is_some()
        || state.party_battle.traits_extra.petrified(0)
}
pub(super) fn context(state: &State, learned: bool) -> UseContext {
    let (scene, population) = pet_actions::scene(state);
    UseContext {
        career: state.career,
        alive: state.health.hp > 0,
        busy: busy(state),
        pet: state.pets.player(),
        scene,
        population,
        master_mp: state.magic.mana,
        shared_special: state.shared_special_recast(),
        learned,
    }
}
impl State {
    pub fn summoner_summon_blocker(&self, summon: Summon) -> Option<&'static str> {
        if let Some(reason) = self.standing_lifecycle_blocker() {
            return Some(reason);
        }
        if !self.tactical.skills.enabled() || !self.party_battle.physical.enabled() {
            return Some("Starts by itself once you are out of combat");
        }
        if summon == Summon::Odin && dragoon_actions::selected_target(self).is_none() {
            return Some("Select Odin's original living hostile target");
        }
        if self.afflictions.silenced(0) {
            return Some("You are silenced");
        }
        self.summoner.summon_blocker(
            summon,
            context(self, self.summoner_rewards.has_summon(summon)),
        )
    }
    pub fn summoner_ability_blocker(&self, ability: Ability) -> Option<&'static str> {
        if let Some(reason) = self.special_lifecycle_blocker() {
            return Some(reason);
        }
        if let Some(reason) = self.summoner.ability_blocker(ability, context(self, true)) {
            return Some(reason);
        }
        let pet = self.pets.player();
        if matches!(
            ability,
            Ability::Release | Ability::Assault | Ability::Retreat | Ability::ElementalSiphon
        ) && (!pet.alive()
            || pet.kind() != Some(Kind::Avatar)
            || pet.owner() != Some(Owner::Player)
            || Summon::from_profile(pet.profile_reference()?.id).is_none())
        {
            return Some("Use your own living avatar or spirit");
        }
        if ability == Ability::Assault {
            if self.bard_sleep_available && super::bard_sleep_actions::pet_blocked(self, pet) {
                return Some("Avatar cannot act");
            }
            let Some(target) = dragoon_actions::selected_target(self) else {
                return Some("Select a living hostile target");
            };
            if !pet_actions::target_position(self, target)
                .is_some_and(|p| pet_actions::reaches(self, self.player.position, p, 25.))
            {
                return Some("Approach the selected hostile within 25m and sight");
            }
        }
        if ability == Ability::ElementalSiphon {
            if !pet.placed()
                || !pet_actions::reaches(self, self.player.position, pet.position(), 20.)
            {
                return Some("Approach your own spirit within 20m and sight");
            }
            if pet.mp() == 0 || self.magic.mana >= self.resource_caps().mp {
                return Some("A spirit needs actual MP and the master needs missing MP");
            }
        }
        None
    }
    pub fn summoner_pact_blocker(&self, id: Id) -> Option<&'static str> {
        if Id::decode(id.0).is_err() {
            return Some("Unknown blood pact");
        }
        if let Some(reason) = self.standing_lifecycle_blocker() {
            return Some(reason);
        }
        if busy(self) {
            return Some("Finish the current master action first");
        }
        avatar_actions::pact_blocker(self, id)
    }
}
impl Authority {
    pub(super) fn cast_summon(&mut self, summon: Summon) -> Result<bool, String> {
        if self.state.summoner_summon_blocker(summon).is_some() || self.movement != Vec2::ZERO {
            return Ok(false);
        }
        let mut next = self.state.clone();
        let ctx = context(&next, next.summoner_rewards.has_summon(summon));
        let target = if summon == Summon::Odin {
            dragoon_actions::selected_target(&next)
        } else {
            None
        };
        let paid = next.summoner.begin_targeted_summon(
            summon,
            ctx,
            next.summoner_rewards.merits(),
            target,
        )?;
        next.magic.mana = next
            .magic
            .mana
            .checked_sub(paid.paid_mp)
            .ok_or("Summon master payment changed")?;
        bard_tempo_actions::paid_spell(
            &mut next,
            crate::bard_tempo::Channel::Summon(summon),
            summon.recast_ticks(),
            summon as u16,
        )?;
        let percent = next.fast_cast();
        next.summoner.hurry(percent);
        let left = next.summoner.summon_recast(summon);
        bard_tempo_actions::hurried(
            &mut next,
            crate::bard_tempo::Channel::Summon(summon),
            summon as u16,
            left,
        )?;
        next.battle.push(
            next.clock.ticks(),
            crate::battle::Kind::SummonCast {
                summon,
                complete: false,
            },
        );
        self.state = next;
        Ok(true)
    }
    pub(super) fn use_summoner_pact(&mut self, id: Id) -> Result<bool, String> {
        if self.state.summoner_pact_blocker(id).is_some() || self.movement != Vec2::ZERO {
            return Ok(false);
        }
        let mut next = self.state.clone();
        if !avatar_actions::begin_pact(&mut next, id)? {
            return Ok(false);
        }
        self.state = next;
        Ok(true)
    }
    pub(super) fn use_summoner_ability(&mut self, ability: Ability) -> Result<bool, String> {
        if self.state.summoner_ability_blocker(ability).is_some() || self.movement != Vec2::ZERO {
            return Ok(false);
        }
        let mut next = self.state.clone();
        let ctx = context(&next, true);
        next.summoner.begin_ability(ability, ctx)?;
        match ability {
            Ability::Release => {
                pet_actions::release_player(&mut next)?;
                next.summoner.clear_payment();
            }
            Ability::Assault => {
                let target =
                    dragoon_actions::selected_target(&next).ok_or("Assault target changed")?;
                if let Target::Enemy(enemy) = target {
                    pet_actions::claim_enemy(&mut next, enemy, false)?;
                }
                next.pets.player_mut().set_target(Some(target));
                next.pets.player_mut().set_order(Order::Attack);
            }
            Ability::Retreat => {
                next.pets.player_mut().cancel_action();
                next.summoner.clear_payment();
                next.pets.player_mut().set_target(None);
                next.pets.player_mut().set_order(Order::Follow);
            }
            Ability::ElementalSiphon => {
                let amount = next
                    .summoner
                    .siphon_amount(next.career, next.pets.player())
                    .saturating_add(3 * next.job_rank("elemental_siphon_effect"))
                    .min(next.pets.player().mp())
                    .min(next.resource_caps().mp.saturating_sub(next.magic.mana));
                if amount == 0 || !next.pets.player_mut().spend_mp(amount) {
                    return Ok(false);
                }
                next.magic.mana = next.magic.mana.saturating_add(amount);
                // Siphon consumes only the spirit's actual remaining MP. It
                // retains the living source and its independent action clocks.
            }
            Ability::AstralFlow | Ability::AvatarsFavor => {}
        }
        next.battle.push(
            next.clock.ticks(),
            crate::battle::Kind::SummonerAbility(ability),
        );
        self.state = next;
        Ok(true)
    }
}

pub(super) fn reconcile(state: &mut State) -> Result<(), String> {
    // Settle KO/dismissal before publishing a same-frame checkpoint or travel.
    // Living unplaced recipients retain their paid Wards during arrival.
    for actor in 0..=6 {
        let recipient = if actor == 0 {
            crate::pets::Recipient::Player
        } else {
            crate::pets::Recipient::Companion(crate::party::Member::decode(actor)?)
        };
        if !avatar_actions::retained_friend(state, recipient) {
            state.summoner_wards.clear(actor);
        }
    }
    state.summoner_wards.reconcile_pets(state.pets);
    let enemy_ids: Vec<_> = state.summoner_wards.enemy_ids().collect();
    for id in enemy_ids {
        if !state.round_for_actor(id).is_some_and(|r| r.active()) {
            state.summoner_wards.clear_enemy(id);
        }
    }

    if state.maat.job() == Some(crate::jobs::Job::Summoner)
        && state.maat.summoner_paid_pact().is_some_and(|(id, _)| {
            state.pets.hostile().pending().is_none_or(|p| {
                p.action != id.action() || p.generation != state.pets.hostile().generation()
            })
        })
    {
        // Sleep/Stun can cancel PET after this frame's NPC controller tick.
        // Settle that cancellation now so an immediate checkpoint is valid.
        state.maat.clear_summoner_pact();
    }
    state
        .summoner
        .reconcile(state.career, state.health.hp > 0, state.pets.player());
    let pet = state.pets.player();
    if pet.kind() == Some(Kind::Avatar) && pet.owner() == Some(Owner::Player) {
        if smn::native_level(state.career) == 0 || state.health.hp == 0 {
            pet_actions::release_player(state)?;
            state.summoner.clear_payment();
        } else {
            let terminal = pet
                .profile_reference()
                .and_then(|p| Summon::from_profile(p.id))
                .is_some_and(Summon::terminal);
            if terminal {
                let paid = state.summoner.payment();
                let lost =
                    paid.is_none_or(|p| pet_actions::target_position(state, p.target).is_none());
                // A newly admitted terminal may wait only while unplaced. Once
                // placed, after_movement starts its single action in this frame.
                // Missing pending after that boundary means cancellation, never
                // permission to replay the already-paid action.
                if lost || pet.placed() && pet.pending().is_none() {
                    state.summoner.clear_payment();
                    pet_actions::release_player(state)?;
                }
            } else if state.summoner.payment().is_some() && pet.pending().is_none() {
                state.summoner.clear_payment();
            }
        }
    }
    Ok(())
}

pub(super) fn tick(state: &mut State, moving: bool) -> Result<(), String> {
    state.summoner.tick();
    if state.afflictions.silenced(0)
        || state.player_asleep()
        || state.party_battle.traits_extra.petrified(0)
    {
        state.summoner.cancel_summon();
    }
    let (scene, population) = pet_actions::scene(state);
    if state.summoner.summon().is_some_and(|p| {
        moving
            || p.scene != scene
            || p.population != population
            || state.health.hp == 0
            || smn::native_level(state.career) < p.summon.level()
            || state.pets.player().present()
    }) {
        state.summoner.cancel_summon();
    }
    if let Some(paid) = state.summoner.take_ready_summon() {
        let admission = crate::pets::Admission::called(
            Owner::Player,
            paid.summon.profile(),
            smn::native_level(state.career),
            scene,
            population,
        )?;
        if !state.pets.player_mut().admit(admission)? {
            return Err("Paid summon could not acquire its empty PET slot".into());
        }
        state.summoner.gain_skill(state.career);
        state.battle.push(
            state.clock.ticks(),
            crate::battle::Kind::SummonCast {
                summon: paid.summon,
                complete: true,
            },
        );
        if paid.summon.terminal() {
            avatar_actions::prepare_terminal(state, paid)?;
        }
    }
    let pet = state.pets.player();
    // Shared PET124 admitted generic Carbuncle4 before SMN's authored job pack.
    // New upkeep belongs only to an actually paid summoning history and its
    // earned contract. Native Auto Refresh may initialize other SMN phases and
    // therefore State::used() is not evidence of a paid avatar admission.
    let paid_avatar = state.summoner.generation() > 0
        && pet
            .profile_reference()
            .and_then(|p| Summon::from_profile(p.id))
            .is_some_and(|summon| state.summoner_rewards.has_summon(summon));
    if pet.alive()
        && pet.kind() == Some(Kind::Avatar)
        && pet.owner() == Some(Owner::Player)
        && paid_avatar
        && state.summoner.perpetuation_pulse(pet)
    {
        let cost = state.summoner.perpetuation_cost(state.career, pet);
        // Worn gear lowers it, to 1 at the least.
        let cost = cost.min(crate::gear_mods::add(cost, -state.gear_perpetuation(pet)).max(1));
        let halved = state.gear(crate::gear_mods::Mod::HalfCarbuncle) > 0
            && pet
                .profile_reference()
                .and_then(|p| Summon::from_profile(p.id))
                == Some(Summon::Carbuncle);
        let cost = if halved { cost.div_ceil(2) } else { cost };
        if state.magic.mana < cost || cost > 0 && state.magic.mana == 0 {
            pet_actions::release_player(state)?;
            state.summoner.clear_payment();
        } else {
            state.magic.mana -= cost;
        }
    }
    // The MP itself comes with the traits' pulse (`State::gear`).
    let _ = state
        .summoner
        .refresh_pulse(state.career, state.health.hp > 0);
    avatar_actions::tick(state)?;
    reconcile(state)
}

/// A paid merit respec retains clocks and permanent learning. A pact already
/// paid under the old ranks is cancelled rather than reinterpreted or refunded.
pub(super) fn reconcile_respec(state: &mut State) -> Result<(), String> {
    if state.summoner.payment().is_some() {
        state.pets.player_mut().cancel_action();
    }
    state.summoner.clear_merit_effects();
    reconcile(state)
}

pub(super) fn validate_checkpoint(cp: &Checkpoint, scene: u64) -> Result<(), String> {
    avatar_actions::validate_checkpoint(cp, scene)
}
