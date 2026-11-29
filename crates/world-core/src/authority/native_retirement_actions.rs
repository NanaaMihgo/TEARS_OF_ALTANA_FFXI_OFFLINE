//! End a native effect life without replacing its actual combat-body owner.
//! The outer terminal producer still owns reward, population and motion order.
use super::*;
use crate::{
    bard_music::{Aim, Source},
    pets::{expanded::Side, Kind, Owner, Target},
};

/// Staged retirement, also valid before an explicitly authenticated new life.
/// No owner, reward, pose, population timer, paid clock or RNG is advanced.
pub(super) fn retire_target(s: &mut State, actor: u32) -> Result<(), String> {
    let mut next = Box::new(s.clone());
    retire_in_place(&mut next, actor, false)?;
    *s = *next;
    Ok(())
}

/// Retire the hostile effects of an actual Charm source whose player lease is
/// already authenticated. The lease is the source's new owner; its hostile
/// life ends without a win, refund or population change. Owner removal and
/// focus promotion stay with the caller.
pub(super) fn retire_leased_source(s: &mut State, actor: u32) -> Result<(), String> {
    let pet = s.pets.player();
    if pet.source_actor() != Some(actor)
        || pet.kind() != Some(Kind::Charmed)
        || pet.owner() != Some(Owner::Player)
    {
        return Err("Leased native retirement lacks its actual player Charm lease".into());
    }
    let mut next = Box::new(s.clone());
    retire_in_place(&mut next, actor, true)?;
    *s = *next;
    Ok(())
}

fn retire_song_and_pup(s: &mut State, target: Target) -> Result<(), String> {
    s.bard_runtime.validate()?;
    s.bard_effects.expanded(&s.mixed.bard).validate()?;
    let enemy = s.bard_runtime.enemy_key();
    for source in [Some(Source::Player), enemy.map(Source::Enemy)]
        .into_iter()
        .flatten()
    {
        if s.bard_runtime
            .pending(source)
            .is_some_and(|pending| matches!(pending.aim, Aim::Hostile(key) if key.target == target))
        {
            s.bard_runtime.interrupt(source);
        }
    }
    if let Some(key) = enemy.filter(|key| key.target == target) {
        s.bard_runtime.retire_enemy(key)?;
    }
    let keys: Vec<_> = s
        .bard_effects
        .expanded(&s.mixed.bard)
        .keys()
        .filter(|key| key.target == target)
        .collect();
    for key in keys {
        s.bard_effects.expanded_mut(&mut s.mixed.bard).retire(key)?;
    }
    // PFD owns the allocator and coordinates its PCT/PTK dependents. Its
    // in-place adapter cancels matching actual PET receipts without refunds.
    puppetmaster_feedback_actions::retire_target_in_place(s, target)
}

fn cancel_caster(s: &mut State, actor: u32) -> Result<(), String> {
    // Composite cancellation observes overflow NFC; the existing adapter then
    // emits any BMS/Maat/Fountain interruption and consumes legacy bindings.
    if let Some(event) = s.mixed.casters.cancel_cast(&mut s.field_magic, actor)? {
        s.battle
            .push(s.clock.ticks(), crate::battle::Kind::FieldMagic(event));
    }
    pet_actions::cancel_enemy_cast(s, actor);
    s.mixed.pets.clear_cast(&mut s.pets, actor)?;
    Ok(())
}

fn retire_hostile_pet(s: &mut State, actor: u32) -> Result<(), String> {
    let pet = s.pets.hostile();
    if !pet.present() || pet.owner() != Some(Owner::Hostile(actor)) {
        return Ok(());
    }
    if s.native_body(actor)?
        .is_none_or(|body| body.body.round.active())
    {
        return Err("Settle the actual terminal native owner before retiring its PET".into());
    }
    let lease = pet.lease().ok_or("Hostile PET lacks its actual lease")?;
    if lease.kind == Kind::Charmed || lease.actor != 0 || lease.native.is_some() {
        return Err("Settle the actual native-source PET return before native retirement".into());
    }
    let recipient = pet
        .recipient()
        .ok_or("Hostile PET lacks its actual generation")?;
    retire_song_and_pup(s, Target::Friendly(recipient))?;
    let settlement = s.mixed.pets.retire(&mut s.pets, Side::Hostile)?;
    if settlement.leases != [None, Some(lease)] {
        return Err("Native PET retirement changed its actual lease obligation".into());
    }
    for binding in settlement.cancelled {
        cancel_caster(s, binding.caster)?;
    }
    // Called PETs have no native return body. Consume their exact generation
    // through the same controller receipts as the existing death lifecycle.
    s.maat.defeat_beastmaster_pet(lease.generation);
    s.maat.defeat_dragoon_pet(lease.generation);
    s.maat.defeat_summoner_pet(lease.generation);
    s.selected_hostile_pet = None;
    Ok(())
}

fn retire_in_place(s: &mut State, actor: u32, leased: bool) -> Result<(), String> {
    crate::enemies::builtin()?.actor(actor)?;
    let world = s
        .area
        .as_ref()
        .map(|area| (area.binding().scene, area.identity()))
        .ok_or("Native retirement requires its actual world")?;
    let rounds = s.try_combat_rounds()?;
    let retained: Vec<_> = rounds
        .iter()
        .flatten()
        .filter(|round| round.active() && round.opponent.npc_id() != actor)
        .copied()
        .map(Some)
        .collect();
    let ids: Vec<_> = retained
        .iter()
        .flatten()
        .map(|round| round.opponent.npc_id())
        .collect();
    let occupied_ids: Vec<_> = rounds
        .iter()
        .flatten()
        .map(|round| round.opponent.npc_id())
        .collect();
    s.validate_pup_composites()?;
    s.mixed.pets.checked_view(&s.pets)?;
    s.bard_effects
        .expanded(&s.mixed.bard)
        .validate_world(world)?;
    s.mixed.weapon_skills.validate(
        &s.weapon_skill_effects,
        s.weapon_skills,
        world.0,
        world.1,
        &occupied_ids,
    )?;
    // Only the caller-authenticated player Charm lease may name this source.
    let mut leases = [s.pets.player(), s.pets.hostile()].into_iter();
    if leased {
        leases.next();
    }
    if leases.any(|pet| pet.source_actor() == Some(actor)) {
        return Err("Settle the actual native-source PET lease before native retirement".into());
    }
    if s.mixed.enmity.world().is_some_and(|bound| bound != world) {
        return Err("Native retirement enmity belongs to another world".into());
    }
    retire_hostile_pet(s, actor)?;
    retire_song_and_pup(s, Target::Enemy(actor))?;
    // PFD's target retirement also consumes a real master spell/projectile
    // aimed here. Retain the sealed ability's paid clock, dropping only its
    // no-longer-pending cast association.
    if s.real_magic.cast().is_none() {
        s.tactical.abilities.clear_sealed_cast(0);
    }
    cancel_caster(s, actor)?;
    if let Some(event) = s.secret_weapon.interrupt_actor(actor) {
        s.battle
            .push(s.clock.ticks(), crate::battle::Kind::SecretWeapon(event));
    }
    s.mixed
        .control
        .reconcile(&mut s.battle_group.controls, &retained)?;
    s.mixed.enmity.remove(&mut s.enmity, actor)?;
    for event in s
        .mixed
        .casters
        .reconcile_checked(&mut s.field_magic, world.0, &retained)?
    {
        s.battle
            .push(s.clock.ticks(), crate::battle::Kind::FieldMagic(event));
        if let crate::field_magic::Event::Interrupted(caster, _) = event {
            cancel_caster(s, caster)?;
        }
    }
    for side in [Side::Player, Side::Hostile] {
        s.mixed.pets.retain_enemies(&mut s.pets, side, &ids)?;
    }
    for hostile in [false, true] {
        let pet = puppetmaster_actions::pet(s, hostile);
        if pet
            .pending()
            .is_some_and(|pending| pending.target == Target::Enemy(actor))
        {
            pet_actions::cancel_bard_sleep(
                s,
                pet.recipient()
                    .ok_or("Paid PET work lacks its actual generation")?,
            )?;
        }
    }
    s.mixed
        .weapon_skills
        .remove(&mut s.weapon_skill_effects, actor)?;
    s.real_magic
        .additional
        .effects
        .expanded_mut(&mut s.mixed.complete_magic)
        .clear_actor(actor, false)?;
    s.mixed.tp.retire_checked(
        crate::native_tp::Context {
            world,
            owners: &rounds,
        },
        actor,
    )?;
    s.mixed.captured.retire(actor);
    retire_legacy(s, actor, world);
    s.validate_pup_composites()?;
    s.bard_runtime.validate()?;
    s.bard_effects.expanded(&s.mixed.bard).validate()?;
    Ok(())
}

fn retire_legacy(s: &mut State, actor: u32, world: (u64, u64)) {
    if s.paladin.cover_target() == Some(actor) {
        s.paladin.cancel_effect(crate::paladin::Ability::Cover);
    }
    if s.paladin.stunned(actor) {
        s.paladin.cancel_effect(crate::paladin::Ability::ShieldBash);
    }
    s.dark_knight.retire_native_target(actor);
    if s.ranger.bind_target() == Some(actor) {
        s.ranger.cancel_effect(crate::ranger::Ability::Shadowbind);
    }
    if s.ranger
        .channel()
        .is_some_and(|channel| channel.target == actor)
    {
        s.ranger.clear_channel();
    }
    if s.samurai.bound_target() == Some((world.0, actor)) {
        s.samurai.clear_target();
    }
    if s.dark_magic.cast().is_some_and(|cast| {
        cast.scene == world.0
            && cast.target == Some(actor)
            && s.dark_magic.cast_pet_target().is_none()
    }) {
        s.dark_magic.cancel();
    }
    if s.dark_magic.transfer_source() == Some((world.0, actor)) {
        s.dark_magic.clear_transfers();
    }
    if s.dark_magic.enemy_tp_source() == Some((world.0, actor)) {
        s.dark_magic.clear_enemy_tp();
    }
    s.beastmaster.retire_native_target(world.0, world.1, actor);
    if s.dragoon
        .angon()
        .is_some_and(|effect| effect.scene == world.0 && effect.target == Target::Enemy(actor))
    {
        s.dragoon.clear_target_effects();
    }
    if s.dragoon.master().is_some_and(|receipt| {
        receipt.scene == world.0 && receipt.action.target() == Some(Target::Enemy(actor))
    }) {
        s.dragoon.cancel_master();
    }
}

#[cfg(test)]
mod tests;
