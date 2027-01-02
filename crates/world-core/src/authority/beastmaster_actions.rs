//! Beastmaster's authoritative admissions and actual pet/world consumers.
use super::*;
use crate::beastmaster::{self as bst, Ability, CharmSource, MoveEffect, MoveId, UseContext};
use crate::pets::{Kind, Owner, Recipient, Status, Target};
use crate::puppetmaster_effects::AttackKind;

impl State {
    pub fn beastmaster_ability_blocker(&self, ability: Ability) -> Option<&'static str> {
        if let Some(reason) = self.special_lifecycle_blocker() {
            return Some(reason);
        }
        if self.item_use.busy()
            || self.projectile.busy()
            || self.party_battle.traits_extra.petrified(0)
        {
            return Some("Finish the current action first");
        }
        if matches!(
            ability,
            Ability::Charm | Ability::CallBeast | Ability::Sic | Ability::Tame | Ability::FeralHowl
        ) && (!self.tactical.skills.enabled() || !self.party_battle.physical.enabled())
        {
            return Some("Starts by itself once you are out of combat");
        }
        let ctx = use_context(self, 0);
        if ability == Ability::Charm
            && ctx.source.is_some_and(|source| {
                super::bard_sleep_actions::lullaby_active(self, Target::Enemy(source.actor))
            })
        {
            return Some("Sleeping song target awaits authenticated Charm transfer support");
        }
        if ability == Ability::Sic && super::bard_sleep_actions::pet_blocked(self, ctx.pet) {
            return Some("Pet cannot act");
        }
        if let Some(reason) =
            self.beastmaster
                .blocker(self.career, ability, ctx, self.beastmaster_rewards.merits())
        {
            return Some(reason);
        }
        if matches!(ability, Ability::Charm | Ability::Gauge | Ability::Tame) {
            let source = ctx.source?;
            if !self.career.encounters_enabled() {
                return Some("Adopt authored encounters before controlling a native animal");
            }
            if !control_position(self, source.actor)
                .is_some_and(|p| pet_actions::reaches(self, self.player.position, p, 15.))
            {
                return Some("Approach the animal within 15m and sight");
            }
        }
        if matches!(
            ability,
            Ability::Reward | Ability::Familiar | Ability::Snarl | Ability::KillerInstinct
        ) && (!ctx.pet.placed()
            || !pet_actions::reaches(self, self.player.position, ctx.pet.position(), 20.))
        {
            return Some("Approach your living pet within 20m and sight");
        }
        if matches!(ability, Ability::Sic | Ability::FeralHowl)
            && !ctx
                .target
                .and_then(|t| pet_actions::target_position(self, t))
                .is_some_and(|p| pet_actions::reaches(self, self.player.position, p, 20.))
        {
            return Some("Select a hostile within 20m and sight");
        }
        None
    }
    pub fn beastmaster_ready_blocker(&self, id: MoveId) -> Option<&'static str> {
        if let Some(reason) = self.standing_lifecycle_blocker() {
            return Some(reason);
        }
        if self.item_use.busy() || self.projectile.busy() {
            return Some("Finish the current action first");
        }
        let pet = self.pets.player();
        if super::bard_sleep_actions::pet_blocked(self, pet) {
            return Some("Pet cannot act");
        }
        let Some(target) = move_target(self, id) else {
            return Some("Select a hostile Ready target");
        };
        if let Some(reason) = self.beastmaster.ready_blocker(
            self.career,
            pet,
            id,
            target,
            pet_actions::scene(self).0,
            self.beastmaster_rewards.merits(),
        ) {
            return Some(reason);
        }
        (!pet_actions::target_position(self, target)
            .is_some_and(|p| pet_actions::reaches(self, pet.position(), p, 20.)))
        .then_some("Pet move target beyond20m or obscured")
    }
    pub fn beastmaster_scan_blocker(&self) -> Option<&'static str> {
        if bst::native_level(self.career) == 0 {
            return Some("Earn Beastmaster Wide Scan first");
        }
        self.lifecycle_blocker(false)
    }
    pub fn beastmaster_scan(&self) -> Vec<(u32, u16)> {
        let range = bst::wide_scan(self.career);
        if range == 0. {
            return Vec::new();
        }
        let mut targets: Vec<_> = self
            .npcs
            .iter()
            .filter(|n| {
                self.npc_visible(n.id)
                    && self
                        .area
                        .as_ref()
                        .and_then(|a| a.actor(n.id))
                        .is_some_and(|a| a.role == crate::area::Role::Hostile)
            })
            .filter_map(|n| {
                let d = n.position.distance(self.player.position);
                (d <= range).then_some((n.id, d.ceil() as u16))
            })
            .collect();
        targets.sort_unstable_by_key(|(id, d)| (*d, *id));
        targets
    }
}
fn offensive_target(state: &State) -> Option<Target> {
    if let Some((owner, generation)) = state.selected_hostile_pet {
        return state
            .hostile_pet_selection_blocker(owner, generation)
            .is_none()
            .then_some(Target::Friendly(Recipient::HostilePet {
                owner,
                generation,
            }));
    }
    state
        .attack_target()
        .filter(|id| state.encounter_target_blocker(*id).is_none())
        .map(Target::Enemy)
}
fn move_target(state: &State, id: MoveId) -> Option<Target> {
    if id.definition().friendly {
        state.pets.player().recipient().map(Target::Friendly)
    } else {
        offensive_target(state)
    }
}
fn charm_source(state: &State) -> Option<CharmSource> {
    let Target::Enemy(actor) = offensive_target(state)? else {
        return None;
    };
    let area = state.area.as_ref()?;
    if area.actor(actor)?.role != crate::area::Role::Hostile
        || !state.area_combat.available(actor)
        || state.battle_group.active()
        || state.battle_group.contains(actor)
        || state.stars.inside()
    {
        return None;
    }
    let native = crate::enemies::builtin().ok()?.actor(actor).ok()?;
    bst::charm_family(native.reference)?;
    let round = state.round_for_actor(actor);
    if round.is_some_and(|r| !r.active()) {
        return None;
    }
    let hp = round.map_or(native.hp, |r| r.enemy_hp);
    Some(CharmSource {
        actor,
        native: native.reference,
        hp,
        scene: area.binding().scene,
        population: area.identity(),
    })
}
pub(super) fn use_context(state: &State, roll: u8) -> UseContext {
    use crate::attributes::Attribute;
    let stats = crate::physical::player(state).stats;
    let equipped = state
        .inventory
        .loadout
        .get(crate::loadout::Slot::Ammo)
        .filter(|i| state.inventory.count(*i) > 0);
    UseContext {
        ready: true,
        scene: pet_actions::scene(state).0,
        pet: state.pets.player(),
        target: offensive_target(state),
        source: charm_source(state),
        jug: equipped.and_then(|i| bst::JugId::from_item(i as u32)),
        food: equipped.and_then(|i| bst::FoodId::from_item(i as u32)),
        shared_special_recast: state.shared_special_recast(),
        chr: stats.get(Attribute::Charisma),
        mnd: stats.get(Attribute::Mind),
        roll,
    }
}
/// The jug's pet comes to its master; `roll` picks its levels below the cap.
pub(super) fn admit_jug(next: &mut State, jug: bst::JugId, roll: u8) -> Result<bool, String> {
    let (scene, population) = pet_actions::scene(next);
    let admission = jug.admission(
        next.career,
        next.beastmaster_rewards.merits(),
        scene,
        population,
        roll,
    )?;
    if !next.pets.player_mut().admit(admission)? {
        return Ok(false);
    }
    next.beastmaster.bind_pet(next.pets.player(), Some(jug))?;
    Ok(true)
}
impl Authority {
    pub(super) fn scan_beastmaster(&mut self) -> bool {
        if self.state.beastmaster_scan_blocker().is_some() {
            return false;
        }
        let targets = self.state.beastmaster_scan();
        for (actor, distance) in targets.into_iter().take(16) {
            self.state.battle.push(
                self.state.clock.ticks(),
                crate::battle::Kind::BeastmasterScan { actor, distance },
            );
        }
        true
    }
    pub(super) fn use_beastmaster_ability(&mut self, ability: Ability) -> Result<bool, String> {
        if self.state.beastmaster_ability_blocker(ability).is_some() || self.movement != Vec2::ZERO
        {
            return Ok(false);
        }
        let mut next = self.state.clone();
        let random = matches!(
            ability,
            Ability::Charm | Ability::Tame | Ability::FeralHowl | Ability::Sic | Ability::CallBeast
        );
        let roll = if random {
            next.tactical.skills.sample_below(100) as u8
        } else {
            0
        };
        use crate::gear_mods::Mod;
        let roll = match ability {
            Ability::Tame => roll.saturating_sub(next.gear_chance(Mod::Tame)),
            Ability::Charm => roll.saturating_sub(next.gear_chance(Mod::CharmChance)),
            // The jug pet's levels below its cap: three, the gear's range less.
            Ability::CallBeast => roll % (3 - next.gear(Mod::JugLevel).clamp(0, 2) as u8),
            _ => roll,
        };
        let ctx = use_context(&next, roll);
        let Some(out) =
            next.beastmaster
                .begin(next.career, ability, ctx, next.beastmaster_rewards.merits())
        else {
            return Ok(false);
        };
        if let Some(source) = out.charm {
            let position =
                control_position(&next, source.actor).ok_or("Charm source disappeared")?;
            if !next.collision.can_stand(position, 0.3) {
                return Ok(false);
            }
            let heading = next
                .area_motion
                .pose(source.actor)
                .map_or(0., |p| p.heading);
            // Five percent a point.
            let more = 100 + 5 * next.gear(Mod::CharmTime).clamp(0, 100) as u32;
            let lifetime = (out.charm_lifetime * more / 100).min(crate::pets::MAX_LIFETIME);
            if !next
                .pets
                .player_mut()
                .admit(source.admission(lifetime, position, heading)?)?
            {
                return Ok(false);
            }
            next.selected_target = None;
            next.beastmaster.bind_pet(next.pets.player(), None)?;
            pet_actions::settle_charmed_source(&mut next, source.actor)?;
        }
        if ability == Ability::Charm && !out.success {
            if let Some(source) = ctx.source {
                pet_actions::claim_enemy(&mut next, source.actor, true)?;
            }
        }
        if out.howl {
            if let Some(Target::Enemy(enemy)) = ctx.target {
                pet_actions::claim_enemy(&mut next, enemy, true)?;
            }
        }
        if let Some(jug) = out.call {
            let item = crate::inventory::Item::decode(jug.native_id())?;
            if !next.inventory.consume_equipped_ammo(item) || !admit_jug(&mut next, jug, roll)? {
                return Ok(false);
            }
        }
        if let Some(food) = out.food {
            if !next
                .inventory
                .consume_equipped_ammo(crate::inventory::Item::decode(food.native_id())?)
            {
                return Ok(false);
            }
            let more = next.gear(Mod::RewardHp).clamp(0, 100) as u16;
            let heal = crate::job_traits_extra::scale_up(food.healing(ctx.mnd), more)
                .min(ctx.pet.caps().hp - ctx.pet.hp())
                .max(out.heal);
            let pet = next.pets.player_mut();
            let restored = pet.heal(heal);
            for status in Status::ALL {
                if out.cleanse & (1u16 << (status as u8)) != 0 {
                    pet.clear_status(status);
                }
            }
            if let Some(recipient) = next.pets.player().recipient() {
                super::bard_sleep_actions::direct_heal(
                    &mut next,
                    Target::Friendly(recipient),
                    restored,
                );
            }
        }
        if out.familiar {
            if !next.pets.player_mut().apply_familiar() {
                return Ok(false);
            }
            if next.pets.player().kind() == Some(Kind::Charmed) {
                next.pets.player_mut().extend_familiar_charm();
            }
        }
        if out.tame {
            if let Some(source) = ctx.source {
                calm_source(&mut next, source)?;
            }
        }
        if out.snarl {
            snarl(&mut next)?;
        }
        if let Some(payment) = out.pet_move {
            begin_move(&mut next, payment)?;
        }
        if ability == Ability::Gauge {
            next.battle.push(
                next.clock.ticks(),
                crate::battle::Kind::BeastmasterGauge {
                    actor: ctx.source.unwrap().actor,
                    chance: out.gauge,
                },
            );
        }
        next.battle.push(
            next.clock.ticks(),
            crate::battle::Kind::BeastmasterAbility {
                ability,
                success: out.success,
            },
        );
        self.state = next;
        Ok(true)
    }
    pub(super) fn use_beastmaster_ready(&mut self, id: MoveId) -> Result<bool, String> {
        if self.state.beastmaster_ready_blocker(id).is_some() || self.movement != Vec2::ZERO {
            return Ok(false);
        }
        let mut next = self.state.clone();
        let target = move_target(&next, id).ok_or("Ready target disappeared")?;
        let Some(payment) = next.beastmaster.accept_ready(
            next.career,
            next.pets.player(),
            id,
            target,
            pet_actions::scene(&next).0,
            next.beastmaster_rewards.merits(),
        ) else {
            return Ok(false);
        };
        begin_move(&mut next, payment)?;
        self.state = next;
        Ok(true)
    }
}
fn begin_move(state: &mut State, payment: bst::MovePayment) -> Result<(), String> {
    if let Target::Enemy(enemy) = payment.target {
        pet_actions::claim_enemy(state, enemy, false)?;
    }
    state.pets.player_mut().yield_swing();
    if !state.pets.player_mut().begin_action(
        payment.action,
        payment.target,
        payment.windup,
        payment.recovery,
        0,
        payment.paid_tp,
    ) {
        return Err("Paid pet move failed its generation-bound channel admission".into());
    }
    Ok(())
}
fn calm_source(state: &mut State, source: CharmSource) -> Result<(), String> {
    if let Some(mut round) = state.round_for_actor(source.actor).filter(|r| r.active()) {
        round.finish(crate::practice::Outcome::Stopped);
        state.area_combat.resolve(Some(round));
        state
            .area_motion
            .resolve(state.area.as_deref(), &state.area_combat, Some(round));
        store_control_round(state, round)?;
        state.auto_attack = None;
    }
    Ok(())
}
pub(super) fn snarl(state: &mut State) -> Result<(), String> {
    // Stage both lanes of ENV and PET hate; publish them together below.
    use crate::pets::expanded::Side;
    let used = state.mixed.owners.used();
    let mut env = state.enmity;
    let mut env_overflow = state.mixed.enmity.clone();
    let mut pets = state.pets;
    let mut pet_overflow = state.mixed.pets.clone();
    for round in state
        .combat_rounds()
        .into_iter()
        .flatten()
        .filter(|r| r.active())
    {
        let id = round.opponent.npc_id();
        let Some((ce, ve)) = env_overflow.checked_view(&env)?.entry(id, 0) else {
            continue;
        };
        let (room_ce, room_ve) = if used {
            pet_overflow.enmity_space(&pets, Side::Player, id)?
        } else {
            pets.player().enmity_space(id)?
        };
        let old = if used {
            pet_overflow
                .checked_view(&pets)?
                .enmity_entry(Side::Player, id)
        } else {
            pets.player().enmity_entry(id)
        }
        .unwrap_or((0, 0));
        let admitted = (ce.min(room_ce), ve.min(room_ve));
        super::pet_hate_ops::PetHate::new(used, &mut pet_overflow, &mut pets).set_enmity(
            id,
            old.0 + admitted.0,
            old.1 + admitted.1,
        )?;
        super::enmity_ops::EnmityOps::new(&mut env_overflow, &mut env)
            .withdraw(id, 0, admitted.0, admitted.1)?;
    }
    let hostile = pets.hostile();
    if hostile.alive() {
        let own = pets
            .player()
            .recipient()
            .ok_or("Snarl requires a living called pet")?;
        let source = hostile.recipient_entry(Recipient::Player).unwrap_or((0, 0));
        let room = hostile.recipient_space(own)?;
        let old = hostile.recipient_entry(own).unwrap_or((0, 0));
        let admitted = (source.0.min(room.0), source.1.min(room.1));
        pets.hostile_mut()
            .set_recipient_enmity(own, old.0 + admitted.0, old.1 + admitted.1)?;
        pets.hostile_mut().set_recipient_enmity(
            Recipient::Player,
            source.0 - admitted.0,
            source.1 - admitted.1,
        )?;
    }
    state.enmity = env;
    state.mixed.enmity = env_overflow;
    state.pets = pets;
    state.mixed.pets = pet_overflow;
    Ok(())
}
pub(super) fn reconcile(state: &mut State) {
    state.pet_effects.reconcile(state.pets);
    if state.health.hp == 0 {
        state.pet_effects.clear_slow(0);
    }
    for m in crate::party::Member::ALL {
        if state.party_battle.actor(m).hp == 0 {
            state.pet_effects.clear_slow(m as u8);
        }
    }
    if state.pets.player().familiar_remaining() > 0
        && !bst::eligible(
            state.career,
            Ability::Familiar,
            state.beastmaster_rewards.merits(),
        )
    {
        state.pets.player_mut().clear_familiar();
        state.beastmaster.clear_familiar();
    }
    if state.beastmaster.payment().is_some() && state.pets.player().pending().is_none() {
        state.beastmaster.clear_payment();
    }
    state.beastmaster.reconcile(
        state.career,
        state.health.hp > 0,
        state.beastmaster_rewards.merits(),
        state.pets.player(),
    );
}
pub(super) fn tick(state: &mut State) -> Result<(), String> {
    let player = state.pets.player().recipient();
    let hostile = state.pets.hostile().recipient();
    let damage = state.pet_effects.tick(state.pets);
    if let Some(r) = player {
        let actual = state.pets.player_mut().receive_damage(damage[0]);
        pet_offense::periodic_pet_damage(state, r, actual, false)?;
    }
    if let Some(r) = hostile {
        let actual = state.pets.hostile_mut().receive_damage(damage[1]);
        pet_offense::periodic_pet_damage(state, r, actual, true)?;
    }
    let peace = state.practice.is_none_or(|r| !r.active()) && !state.battle_group.active();
    let out = state.beastmaster.tick(
        state.career,
        state.pets.player(),
        peace,
        state.beastmaster_rewards.merits(),
    );
    if out.heal > 0 {
        state.pets.player_mut().heal(out.heal);
    }
    reconcile(state);
    Ok(())
}
pub(super) fn validate_checkpoint(cp: &Checkpoint, scene: u64) -> Result<(), String> {
    cp.beastmaster_rewards.validate()?;
    if cp.beastmaster_rewards.quested_weapon_skill()
        && !cp
            .weapon_skill_unlocks
            .learned(crate::weapon_skills::Id::QuestedAxe)
    {
        return Err(
            "Beastmaster quested Axe receipt lacks its paid generic weapon-skill unlock".into(),
        );
    }
    cp.pet_effects.validate(cp.pets)?;
    pet_offense::validate_checkpoint(cp)?;
    if cp.health.hp == 0 && cp.pet_effects.slow_remaining(0) > 0 {
        return Err("Dead player retains Slow".into());
    }
    for m in crate::party::Member::ALL {
        if cp.party_battle.actor(m).hp == 0 && cp.pet_effects.slow_remaining(m as u8) > 0 {
            return Err("Dead companion retains Slow".into());
        }
    }
    if matches!(cp.pets.player().kind(), Some(Kind::Charmed | Kind::Jug))
        && cp.beastmaster.pet_generation() != Some(cp.pets.player().generation())
    {
        return Err("Beastmaster pet lacks its actual generation/admission receipt".into());
    }
    cp.beastmaster.validate(
        cp.career,
        cp.health.hp > 0,
        cp.beastmaster_rewards.merits(),
        cp.pets.player(),
    )?;
    if cp
        .pets
        .hostile()
        .pending()
        .is_some_and(|p| (100..=199).contains(&p.action))
    {
        let p = cp.pets.hostile().pending().expect("checked pending");
        if cp.maat.job() != Some(crate::jobs::Job::Beastmaster)
            || cp.maat.beastmaster_pet_generation() != Some(p.generation)
            || p.action != 100
            || p.paid_tp != 1000
            || p.paid_mp != 0
            || cp.pets.hostile().recast(0) == 0
        {
            return Err("NPC Beastmaster move differs from its paid Sic channel".into());
        }
    }
    if cp.pets.player().present() && cp.pets.player().placed() && cp.pets.player().scene() != scene
    {
        return Err("Beastmaster receipt belongs to another loaded scene".into());
    }
    if cp.maat.job() == Some(crate::jobs::Job::Beastmaster) {
        let pet = cp.pets.hostile();
        match cp.maat.beastmaster_pet_generation() {
            None if cp.stars.phase() == crate::limit_break::stars::Phase::Preparing
                && !pet.present() => {}
            Some(g)
                if cp.maat.beastmaster_pet_defeated()
                    && !pet.present()
                    && pet.generation() == g => {}
            Some(g)
                if pet.alive()
                    && pet.generation() == g
                    && pet.owner()
                        == Some(Owner::Hostile(crate::limit_break::stars::BEASTMASTER_MAAT))
                    && pet.level() == 66 => {}
            _ => {
                return Err(
                    "Beastmaster Maat pet differs from its once-per-attempt receipt".into(),
                );
            }
        }
    }
    Ok(())
}

pub(super) fn ensure_maat_pet(state: &mut State) -> Result<(), String> {
    if state.maat.job() != Some(crate::jobs::Job::Beastmaster)
        || state.maat.beastmaster_pet_generation().is_some()
    {
        return Ok(());
    }
    let owner = crate::limit_break::stars::BEASTMASTER_MAAT;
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
        return Err("Maat's independent pet slot is already occupied".into());
    }
    let admission =
        crate::pets::Admission::called(Owner::Hostile(owner), 6, 66, scene, population)?;
    if !field.hostile_mut().admit(admission)? {
        return Err("Maat's once-per-attempt pet could not be admitted".into());
    }
    let mut maat = state.maat;
    if !maat.bind_beastmaster_pet(field.hostile().generation()) {
        return Err("Maat pet attempt receipt changed".into());
    }
    state.pets = field;
    state.maat = maat;
    Ok(())
}

pub(super) fn enemy_family(state: &State, id: u32) -> bst::Family {
    state
        .round_for_actor(id)
        .and_then(|r| r.enemy_reference())
        .and_then(bst::charm_family)
        .unwrap_or(bst::Family::None)
}
pub(super) fn intimidation(state: &State, id: u32, player: bool) -> u8 {
    if !state.tactical.skills.enabled() {
        return 0;
    }
    let family = enemy_family(state, id);
    let native = if player {
        bst::killer(state.career, state.beastmaster_rewards.merits(), family)
            .saturating_add(state.gear_killer(id))
    } else {
        0
    };
    native
        .saturating_add(state.beastmaster.killer_effect(family))
        .min(95)
}
pub(super) fn pet_fighter(
    state: &State,
    pet: crate::pets::State,
) -> Result<crate::physical::Fighter, String> {
    let mut fighter = if pet
        .profile_reference()
        .is_some_and(|r| (38..=61).contains(&r.id))
    {
        puppetmaster_actions::fighter(state, pet, pet_actions::base_fighter(pet)?)
    } else {
        pet_actions::fighter(pet)?
    };
    if pet.owner() == Some(Owner::Player)
        && state.beastmaster.pet_generation() == Some(pet.generation())
    {
        fighter.attack =
            (u32::from(fighter.attack) * u32::from(state.beastmaster.pet_attack_percent()) / 100)
                .min(u32::from(u16::MAX)) as u16;
        fighter.defense =
            (u32::from(fighter.defense) * u32::from(state.beastmaster.pet_defense_percent()) / 100)
                .min(u32::from(u16::MAX)) as u16;
    }
    state.pet_effects.apply_fighter_modifiers(pet, &mut fighter);
    if let Some(recipient) = pet.recipient() {
        let reduction = state
            .dragoon
            .angon_defense_percent(pet_actions::scene(state).0, Target::Friendly(recipient));
        fighter.defense = (u32::from(fighter.defense) * u32::from(100 - reduction) / 100)
            .min(u32::from(u16::MAX)) as u16;
    }
    Ok(fighter)
}
pub(super) fn hurt_player_pet_from(
    state: &mut State,
    amount: u16,
    magical: bool,
    source: Option<Target>,
    action: u16,
    attack: AttackKind,
    area: bool,
) -> Result<u16, String> {
    hurt_player_pet_from_v2(
        state,
        amount,
        magical,
        source,
        action,
        attack,
        area,
        crate::puppetmaster_damage::DamageFlavor::Unknown,
        crate::puppetmaster_damage::PacketRole::Primary,
    )
}
#[allow(clippy::too_many_arguments)]
pub(super) fn hurt_player_pet_from_v2(
    state: &mut State,
    amount: u16,
    magical: bool,
    source: Option<Target>,
    action: u16,
    attack: AttackKind,
    area: bool,
    flavor: crate::puppetmaster_damage::DamageFlavor,
    role: crate::puppetmaster_damage::PacketRole,
) -> Result<u16, String> {
    let amount = if magical {
        state.pets.player().magical_damage(
            (u32::from(amount) * u32::from(state.beastmaster.pet_magic_percent()) / 100) as u16,
        )
    } else {
        amount
    };
    // Stout Servant.
    let less = state
        .trait_value(crate::trait_book::id::STOUT_SERVANT)
        .min(100);
    let amount = (u32::from(amount) * u32::from(100 - less) / 100) as u16;
    let amount = puppetmaster_actions::incoming_damage(state, state.pets.player(), amount, magical);
    let remaining = state.beastmaster.absorb_pet_damage(amount);
    pet_actions::apply_pet_damage_v2(
        state,
        state.pets.player(),
        crate::puppetmaster_damage::IncomingV2 {
            flavor,
            role,
            base: crate::puppetmaster_effects::Incoming {
                attack,
                event: state.clock.ticks().saturating_add(1),
                source,
                action,
                kind: if magical {
                    crate::puppetmaster_effects::DamageKind::Magical
                } else {
                    crate::puppetmaster_effects::DamageKind::Physical
                },
                amount: remaining,
                area,
                retaliation: false,
            },
        },
    )
}
#[cfg(test)]
pub(super) fn hurt_player_pet(state: &mut State, amount: u16, magical: bool) -> u16 {
    let amount = if magical {
        state.pets.player().magical_damage(
            (u32::from(amount) * u32::from(state.beastmaster.pet_magic_percent()) / 100) as u16,
        )
    } else {
        amount
    };
    // Stout Servant.
    let less = state
        .trait_value(crate::trait_book::id::STOUT_SERVANT)
        .min(100);
    let amount = (u32::from(amount) * u32::from(100 - less) / 100) as u16;
    let amount = puppetmaster_actions::incoming_damage(state, state.pets.player(), amount, magical);
    let remaining = state.beastmaster.absorb_pet_damage(amount);
    state.pets.player_mut().receive_damage(remaining)
}
/// Called only after the shared PET channel reached its actual paid impact.
pub(super) fn resolve_move(
    state: &mut State,
    pet: crate::pets::State,
    pending: crate::pets::Pending,
) -> Result<bool, String> {
    if !(100..200).contains(&pending.action) {
        return Ok(false);
    }
    let id = MoveId::decode(pending.action)?;
    let Some(payment) = state.beastmaster.payment() else {
        return Err("Pet move impact lacks its paid Beastmaster receipt".into());
    };
    if payment.action != pending.action
        || payment.generation != pet.generation()
        || payment.target != pending.target
        || payment.scene != pending.scene
    {
        return Err("Pet move changed its captured admission".into());
    }
    let d = id.definition();
    let valid = pet.alive()
        && !super::bard_sleep_actions::pet_blocked(state, pet)
        && pet.scene() == pet_actions::scene(state).0
        && pet_actions::target_position(state, pending.target)
            .is_some_and(|p| pet_actions::reaches(state, pet.position(), p, 20.));
    if !valid {
        state.beastmaster.clear_payment();
        return Ok(true);
    }
    if d.friendly {
        if !state.beastmaster.apply_move_effect(id) {
            return Err("Pet support move lacks its bound paid effect".into());
        }
        state.beastmaster.clear_payment();
        state.battle.push(
            state.clock.ticks(),
            crate::battle::Kind::BeastmasterMove {
                id,
                target: pending.target,
                amount: 0,
            },
        );
        return Ok(true);
    }
    let center = pet_actions::target_position(state, pending.target).unwrap();
    let mut targets = vec![pending.target];
    if d.area {
        super::area_targets::gather(state, center, 8., 0)?;
        for r in state
            .combat_rounds()
            .into_iter()
            .flatten()
            .filter(|r| r.active())
        {
            let target = Target::Enemy(r.opponent.npc_id());
            if !targets.contains(&target)
                && pet_actions::target_position(state, target)
                    .is_some_and(|p| super::area_targets::within(center, p, 8.))
            {
                targets.push(target);
            }
        }
        if let Some(r) = state.pets.hostile().recipient() {
            let target = Target::Friendly(r);
            if !targets.contains(&target)
                && pet_actions::target_position(state, target)
                    .is_some_and(|p| super::area_targets::within(center, p, 8.))
            {
                targets.push(target);
            }
        }
    }
    for target in targets {
        let defender = match target {
            Target::Enemy(enemy) => state
                .round_for_actor(enemy)
                .filter(|r| r.active())
                .map(|r| crate::physical::enemy(state, r)),
            Target::Friendly(r @ Recipient::HostilePet { .. })
                if state.pets.hostile().admits(r) =>
            {
                Some(pet_actions::fighter_with_effects(
                    state,
                    state.pets.hostile(),
                )?)
            }
            _ => None,
        };
        let Some(defender) = defender else {
            continue;
        };
        let source = pet_actions::fighter_with_effects(state, pet)?;
        let chance = crate::melee_skills::hit_rate(
            source.accuracy,
            defender.evasion,
            source.level,
            defender.level,
        );
        let landed = state.tactical.skills.roll(chance);
        let mut damage = 0;
        if landed
            && matches!(
                d.effect,
                MoveEffect::Damage | MoveEffect::MagicDamage | MoveEffect::Stun
            )
        {
            let base = if d.effect == MoveEffect::MagicDamage {
                u16::from(pet.level()) * 2 + pet.profile()?.damage
            } else {
                crate::physical::resolve(source, defender, &mut state.tactical.skills)
            };
            damage = (u32::from(base) * u32::from(d.power) / 100).min(u32::from(u16::MAX)) as u16;
            damage = state.job_scale(damage, "ready_effect", 1);
        }
        let actual = match target {
            Target::Enemy(enemy) => {
                let mut round = state.round_for_actor(enemy).unwrap();
                let actual = if d.effect == MoveEffect::MagicDamage {
                    round.support_magic_damage(damage)
                } else {
                    round.support_damage(damage)
                };
                store_control_round(state, round)?;
                if actual > 0 {
                    pet_hate!(state).enmity_damage(enemy, actual)?;
                    hurt_control_target(state, enemy, true);
                    record_dark_enemy_tp(state, enemy, 60);
                }
                if landed && round.active() {
                    let spell = match d.effect {
                        MoveEffect::Blind => Some(crate::spellbook::Spell::Blind),
                        MoveEffect::Stun => Some(crate::spellbook::Spell::Stun),
                        MoveEffect::Sleep => Some(crate::spellbook::Spell::Sleep),
                        MoveEffect::Paralyze => Some(crate::spellbook::Spell::Paralyze),
                        MoveEffect::Poison => Some(crate::spellbook::Spell::Poison),
                        MoveEffect::Silence => Some(crate::spellbook::Spell::Silence),
                        MoveEffect::Slow => Some(crate::spellbook::Spell::Slow),
                        MoveEffect::Bind => Some(crate::spellbook::Spell::Bind),
                        _ => None,
                    };
                    if let Some(spell) = spell {
                        if !super::bard_sleep_actions::sleep_blocked(
                            state,
                            Target::Enemy(enemy),
                            spell,
                        ) {
                            let applied = control_ops!(state).apply(enemy, spell, 1);
                            super::bard_sleep_actions::sleep_landed(
                                state,
                                Target::Enemy(enemy),
                                spell,
                                applied,
                            );
                        }
                        pet_hate!(state).enmity_claim(enemy, 1, 1)?;
                    }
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
            Target::Friendly(r @ Recipient::HostilePet { .. })
                if state.pets.hostile().admits(r) =>
            {
                let victim = state.pets.hostile();
                // Keep R1's original producer policy; only the adopted branch
                // selects automaton mitigation and typed effect context.
                let magical = d.effect == MoveEffect::MagicDamage;
                let damage = if state.puppetmaster_effects.adopted() {
                    puppetmaster_actions::incoming_damage(
                        state,
                        victim,
                        if magical {
                            victim.magical_damage(damage)
                        } else {
                            damage
                        },
                        magical,
                    )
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
                            action: pending.action,
                            kind: if magical {
                                crate::puppetmaster_effects::DamageKind::Magical
                            } else {
                                crate::puppetmaster_effects::DamageKind::Physical
                            },
                            amount: damage,
                            area: d.area,
                            retaliation: false,
                        },
                        flavor: crate::puppetmaster_damage_catalog::ready_move(pending.action),
                        role: crate::puppetmaster_damage::PacketRole::Primary,
                    },
                )?;
                let source = pet.recipient().unwrap();
                if landed {
                    state.pets.hostile_mut().enmity_recipient(
                        source,
                        actual.saturating_mul(2).max(1),
                        actual.saturating_mul(6).max(1),
                    )?;
                }
                if actual > 0 {
                    state.pets.hostile_mut().grant_tp(100);
                }
                let status = match d.effect {
                    MoveEffect::Blind => Some(Status::Blind),
                    MoveEffect::Stun => Some(Status::Stun),
                    MoveEffect::Sleep => Some(Status::Sleep),
                    MoveEffect::Paralyze => Some(Status::Paralyze),
                    MoveEffect::Poison => Some(Status::Poison),
                    MoveEffect::Silence => Some(Status::Silence),
                    MoveEffect::Slow => Some(Status::Slow),
                    MoveEffect::Bind => Some(Status::Bind),
                    _ => None,
                };
                if landed {
                    if let Some(status) = status {
                        if status == Status::Sleep {
                            pet_actions::apply_sleep(
                                state,
                                r,
                                crate::spellbook::Spell::Sleep,
                                d.duration.min(u32::from(u16::MAX)) as u16,
                                d.power,
                            );
                        } else {
                            state.pets.hostile_mut().apply_status(
                                status,
                                d.duration.min(u32::from(u16::MAX)) as u16,
                                d.power,
                            );
                        }
                    }
                }
                actual
            }
            _ => 0,
        };
        state.battle.push(
            state.clock.ticks(),
            crate::battle::Kind::BeastmasterMove {
                id,
                target,
                amount: actual,
            },
        );
    }
    state.beastmaster.clear_payment();
    pet_actions::settle_lifecycle(state)?;
    Ok(true)
}

impl State {
    /// Shared incoming Slow admission. Its duration and native BST resistance
    /// use the actual friendly actor; Gravity remains a separate status.
    pub fn apply_incoming_slow(
        &mut self,
        actor: u8,
        ticks: u16,
        divisor: u16,
    ) -> Result<bool, String> {
        if actor > 6 || ticks == 0 || ticks > 10800 || !matches!(divisor, 1 | 2 | 4) {
            return Err("Invalid incoming Slow admission".into());
        }
        let alive = if actor == 0 {
            self.health.hp > 0
        } else {
            let m = crate::party::Member::decode(actor)?;
            self.career.party().is_active(m)
                && self.party_battle.actor(m).placed
                && self.party_battle.actor(m).hp > 0
        };
        if !alive {
            return Ok(false);
        }
        let chance = if actor == 0 {
            self.gear_chance(crate::gear_mods::Mod::SlowResist)
        } else {
            0
        };
        if chance > 0 && !self.tactical.skills.enabled() {
            return Err("Adopt native combat skills before resolving Slow resistance".into());
        }
        if chance > 0 && self.tactical.skills.roll(chance) {
            return Ok(false);
        }
        Ok(self.pet_effects.apply_slow(actor, ticks / divisor))
    }
}

#[cfg(test)]
mod puppetmaster_effects_tests {
    use super::*;
    #[test]
    fn puppetmaster_effects_actual_paid_ready_physical_hit_consumes_one_hostile_shadow() {
        let mut a = beastmaster_tests::fixture();
        let item = crate::inventory::Item::decode(bst::JugId::CarrotBroth.native_id()).unwrap();
        assert!(a.state.inventory.add(item, 1));
        assert!(a.state.inventory.equip_slot(
            crate::loadout::Slot::Ammo,
            Some(item),
            a.state.career
        ));
        assert!(a.use_beastmaster_ability(Ability::CallBeast).unwrap());
        let (scene, pop) = pet_actions::scene(&a.state);
        let pos = a.state.player.position + Vec3::X;
        assert!(a.state.pets.player_mut().place(scene, pop, pos, 0.));
        let recipient = puppetmaster_effects_actions::fixture_hostile_shadow(&mut a);
        a.state.pets.player_mut().grant_tp(1000);
        let pet = a.state.pets.player();
        let payment = a
            .state
            .beastmaster
            .accept_ready(
                a.state.career,
                pet,
                MoveId::FootKick,
                Target::Friendly(recipient),
                scene,
                a.state.beastmaster_rewards.merits(),
            )
            .unwrap();
        begin_move(&mut a.state, payment).unwrap();
        assert_eq!(a.state.pets.player().tp(), 0);
        for _ in 0..payment.windup {
            a.state.pets.player_mut().tick();
        }
        let pending = a.state.pets.player_mut().take_ready_action().unwrap();
        let pet = a.state.pets.player();
        let before = a.state.clone();
        let hp = before.pets.hostile().hp();
        let mut landed = false;
        for offset in 0..128 {
            let mut attempt = before.clone();
            for _ in 0..offset {
                attempt.tactical.skills.roll(50);
            }
            assert!(resolve_move(&mut attempt, pet, pending).unwrap());
            if attempt.puppetmaster_effects.hostile.shadows == 0 {
                assert_eq!(attempt.pets.hostile().hp(), hp);
                assert!(attempt.beastmaster.payment().is_none());
                assert_eq!(attempt.pets.player().tp(), 0);
                landed = true;
                break;
            }
        }
        assert!(
            landed,
            "bounded deterministic Ready fixtures must include a landed physical hit"
        );
    }
}
