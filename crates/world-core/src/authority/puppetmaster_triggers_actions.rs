//! Triggered attachment policy. Old PAE-only entry points retain their policy.
use super::puppetmaster_actions as old;
use super::puppetmaster_effects_actions as effects;
use super::*;
use crate::{
    pets::{Kind, Order, Owner, Recipient, Status, Target},
    puppetmaster as pup,
    puppetmaster_effects::{self as fx, AttackKind, DamageKind, Incoming, Memory, PreparedHit},
    puppetmaster_triggers::{self as pax, Actor, SpikesReceipt, WindPayment},
};
fn actor(s: &State, h: bool) -> Actor {
    if h {
        s.puppetmaster_triggers.hostile
    } else {
        s.puppetmaster_triggers.player
    }
}
fn actor_mut(s: &mut State, h: bool) -> &mut Actor {
    if h {
        &mut s.puppetmaster_triggers.hostile
    } else {
        &mut s.puppetmaster_triggers.player
    }
}
fn pae(s: &State, h: bool) -> fx::Actor {
    if h {
        s.puppetmaster_effects.hostile
    } else {
        s.puppetmaster_effects.player
    }
}
fn pae_mut(s: &mut State, h: bool) -> &mut fx::Actor {
    if h {
        &mut s.puppetmaster_effects.hostile
    } else {
        &mut s.puppetmaster_effects.player
    }
}
pub(super) fn reconcile(s: &mut State) {
    if !s.puppetmaster_triggers.adopted() {
        return;
    }
    for h in [false, true] {
        if !old::compatible(s, h) {
            *actor_mut(s, h) = Actor::default();
            continue;
        }
        let p = old::pet(s, h);
        let a = old::assembly(s, h);
        let first_binding = actor(s, h).generation == 0;
        actor_mut(s, h).bind(p, a.assembly());
        if first_binding {
            pae_mut(s, h).memory = [None; 8];
        }
        if actor(s, h).wind.is_some() && p.pending().is_none_or(|q| q.action != fx::REPLICATOR) {
            actor_mut(s, h).wind = None;
        }
        if actor(s, h).spikes.is_some_and(|r| {
            p.pending().is_none_or(|q| {
                q.action != pax::REACTIVE_SHIELD
                    || q.target != r.target
                    || q.generation != p.generation()
                    || q.paid_mp != 0
                    || q.paid_tp != 0
            })
        }) {
            actor_mut(s, h).spikes = None;
        }
        for slot in &mut pae_mut(s, h).memory[1..] {
            *slot = None;
        }
    }
}
pub(super) fn tick(s: &mut State) -> Result<(), String> {
    if !s.puppetmaster_triggers.adopted() {
        return Ok(());
    }
    reconcile(s);
    for h in [false, true] {
        actor_mut(s, h).tick();
    }
    s.puppetmaster_triggers.validate()
}
pub(super) fn begin_ready_action(s: &mut State, h: bool) -> Result<bool, String> {
    if !s.puppetmaster_triggers.adopted() || !old::compatible(s, h) {
        return Ok(false);
    }
    reconcile(s);
    let p = old::pet(s, h);
    let a = old::assembly(s, h);
    let r = old::runtime(s, h);
    let e = actor(s, h);
    if !p.placed()
        || super::bard_sleep_actions::pet_blocked(s, p)
        || p.pending().is_some()
        || p.recovery() > 0
        || p.order() != Order::Attack
    {
        return Ok(false);
    }
    let target = Target::Friendly(p.recipient().ok_or("PAX source retired")?);
    let threshold = if a.attachment(2264) { 75 } else { 50 };
    if a.attachment(2411)
        && r.stacks(2) > 0
        && pae(s, h).shadows == 0
        && e.replicator_recast == 0
        && u32::from(p.hp()) * 100 < u32::from(old::effective_caps(s, p).hp) * threshold
        && old::pet_mut(s, h).begin_action(fx::REPLICATOR, target, 60, 240, 0, 0)
    {
        let stacks = effects::consume(old::runtime_mut(s, h), 2, 3);
        let e = actor_mut(s, h);
        e.replicator_recast = 3600;
        e.wind = Some(WindPayment { stacks });
        let e = pae_mut(s, h);
        e.replicator_clock = 1800;
        e.pending = Some(fx::ReplicatorReceipt {
            target,
            generation: p.generation(),
            scene: p.scene(),
            population: p.population(),
            assembly: a.assembly(),
            shadows: 2,
        });
        return Ok(true);
    }
    if a.attachment(2347)
        && r.stacks(0) > 0
        && e.spikes_recast == 0
        && e.spikes_duration == 0
        && old::pet_mut(s, h).begin_action(pax::REACTIVE_SHIELD, target, 60, 240, 0, 0)
    {
        let fire = r.stacks(0) as u8;
        let optic = effects::optic(a) as u8;
        let e = actor_mut(s, h);
        e.spikes_recast = 3600;
        e.spikes = Some(SpikesReceipt {
            target,
            fire,
            optic,
            power: (5 + 5 * u16::from(fire)) * u16::from(optic),
        });
        return Ok(true);
    }
    Ok(false)
}
pub(super) fn impact(
    s: &mut State,
    h: bool,
    p: crate::pets::State,
    q: crate::pets::Pending,
) -> Result<bool, String> {
    if !s.puppetmaster_triggers.adopted()
        || !matches!(q.action, fx::REPLICATOR | pax::REACTIVE_SHIELD)
    {
        return Ok(false);
    }
    let binding = old::compatible(s, h)
        && actor(s, h).bound(p, old::assembly(s, h).assembly())
        && q.generation == p.generation()
        && q.scene == p.scene()
        && q.target == Target::Friendly(p.recipient().ok_or("PAX source retired")?)
        && q.windup == 60
        && q.paid_mp == 0
        && q.paid_tp == 0;
    if q.action == fx::REPLICATOR {
        let wind = actor_mut(s, h).wind.take();
        let paid = pae_mut(s, h).pending.take();
        if binding
            && wind.is_some_and(|w| (1..=3).contains(&w.stacks))
            && actor(s, h).replicator_recast > 0
            && paid.is_some_and(|r| {
                r.target == q.target
                    && r.generation == q.generation
                    && r.scene == q.scene
                    && r.population == p.population()
                    && r.assembly == old::assembly(s, h).assembly()
                    && r.shadows == 2
            })
            && old::assembly(s, h).attachment(2411)
        {
            pae_mut(s, h).shadows = 2;
            pae_mut(s, h).shadow_duration = 3600;
        }
    } else {
        let paid = actor_mut(s, h).spikes.take();
        if binding && actor(s, h).spikes_recast > 0 && old::assembly(s, h).attachment(2347) {
            if let Some(r) = paid.filter(|r| {
                r.target == q.target
                    && r.optic == effects::optic(old::assembly(s, h)) as u8
                    && (1..=3).contains(&r.fire)
                    && r.power == (5 + 5 * u16::from(r.fire)) * u16::from(r.optic)
            }) {
                actor_mut(s, h).spikes_duration = 3600;
                actor_mut(s, h).spikes_power = r.power;
            }
        }
    }
    Ok(true)
}
#[cfg(test)]
pub(super) fn prepare_hit(s: &mut State, p: crate::pets::State, i: Incoming) -> PreparedHit {
    prepare_hit_v2(
        s,
        p,
        crate::puppetmaster_damage::IncomingV2 {
            base: i,
            flavor: crate::puppetmaster_damage::DamageFlavor::Unknown,
            role: crate::puppetmaster_damage::PacketRole::Primary,
        },
    )
}
pub(super) fn prepare_hit_v2(
    s: &mut State,
    p: crate::pets::State,
    typed: crate::puppetmaster_damage::IncomingV2,
) -> PreparedHit {
    let i = typed.base;
    let mut hit = PreparedHit {
        amount: i.amount,
        incoming: i,
        victim: p.recipient(),
        reflect: 0,
        signature: false,
        intercepted: false,
    };
    if !s.puppetmaster_triggers.adopted()
        || !s.puppetmaster_effects.adopted()
        || p.kind() != Some(Kind::Automaton)
        || !p.alive()
    {
        return hit;
    }
    let h = matches!(p.owner(), Some(Owner::Hostile(_)));
    if !old::compatible(s, h) {
        return hit;
    }
    reconcile(s);
    let a = old::assembly(s, h);
    let r = old::runtime(s, h);
    if i.amount == 0 || matches!(i.kind, DamageKind::Periodic | DamageKind::HpCost) {
        return hit;
    }
    let known = i
        .source
        .is_some_and(|t| pet_actions::target_position(s, t).is_some())
        && i.action > 0;
    if known
        && !i.area
        && !i.retaliation
        && matches!(
            (i.kind, i.attack),
            (DamageKind::Physical, AttackKind::Melee | AttackKind::Ranged)
                | (DamageKind::Magical, AttackKind::Spell)
        )
        && pae(s, h).shadows > 0
        && actor_mut(s, h).blink()
    {
        let e = pae_mut(s, h);
        e.shadows -= 1;
        if e.shadows == 0 {
            e.shadow_duration = 0;
        }
        hit.amount = 0;
        hit.intercepted = true;
        return hit;
    }
    hit.signature = known && !i.retaliation && i.attack == AttackKind::Special && i.event > 0;
    if a.attachment(2252) && hit.signature {
        let matching = pae(s, h).memory[0].is_some_and(|m| {
            Some(m.source) == i.source && m.action == i.action && m.kind == i.kind
        });
        let reduced = if matching && actor(s, h).last_special_event == i.event {
            actor(s, h).last_special_reduced
        } else {
            matching
        };
        if reduced {
            let percent = [2, 4, 7, 10][usize::from(r.stacks(3).min(3))] * effects::optic(a);
            hit.amount = old::percent(hit.amount, 100 - percent.min(20));
        }
    }
    if a.attachment(2325) && i.kind == DamageKind::Physical {
        let cap = old::effective_caps(s, p).hp.max(1);
        let reduction = (u32::from(i.amount)
            * u32::from((10 + 5 * r.stacks(3)) * effects::optic(a))
            / u32::from(cap))
        .min(75) as u16;
        hit.amount = old::percent(hit.amount, 100 - reduction);
    }
    let mut steam_input = typed;
    steam_input.base.amount = hit.amount;
    hit.amount = puppetmaster_damage_actions::preview(s, p, steam_input);
    if a.attachment(2350) && i.kind == DamageKind::Physical && !i.retaliation && r.stacks(3) > 0 {
        let mut preview = p;
        let hp = preview.absorb_damage(hit.amount);
        if hp >= p.hp() {
            effects::consume(old::runtime_mut(s, h), 3, 1);
            hit.amount = hit.amount - hp + p.hp() - 1;
        }
    }
    if known
        && !i.retaliation
        && !i.area
        && i.attack == AttackKind::Melee
        && i.kind == DamageKind::Physical
        && actor(s, h).spikes_duration > 0
    {
        hit.reflect = actor(s, h).spikes_power;
    }
    hit
}
pub(super) fn finish_memory(s: &mut State, hit: PreparedHit, actual: u16) -> Result<(), String> {
    if actual == 0 || !hit.signature || !s.puppetmaster_triggers.adopted() {
        return Ok(());
    }
    let Some(victim) = hit.victim else {
        return Ok(());
    };
    let h = matches!(victim, Recipient::HostilePet { .. });
    let p = old::pet(s, h);
    let generation = match victim {
        Recipient::PlayerPet { generation } | Recipient::HostilePet { generation, .. } => {
            generation
        }
        _ => return Ok(()),
    };
    if generation != p.generation()
        || !actor(s, h).bound(p, old::assembly(s, h).assembly())
        || !old::assembly(s, h).attachment(2252)
    {
        return Ok(());
    }
    let matching = pae(s, h).memory[0].is_some_and(|m| {
        Some(m.source) == hit.incoming.source
            && m.action == hit.incoming.action
            && m.kind == hit.incoming.kind
    });
    if actor(s, h).last_special_event == hit.incoming.event
        && pae(s, h).memory[0].is_some_and(|m| {
            Some(m.source) == hit.incoming.source
                && m.action == hit.incoming.action
                && m.kind == hit.incoming.kind
        })
    {
        return Ok(());
    }
    let source = hit
        .incoming
        .source
        .ok_or("PAX Special source disappeared")?;
    pae_mut(s, h).memory = [None; 8];
    pae_mut(s, h).memory[0] = Some(Memory {
        source,
        action: hit.incoming.action,
        kind: hit.incoming.kind,
        count: 1,
        remaining: 3600,
    });
    actor_mut(s, h).last_special_event = hit.incoming.event;
    actor_mut(s, h).last_special_reduced = matching;
    Ok(())
}
pub(super) fn maneuver(s: &mut State, h: bool, e: usize) -> bool {
    let a = old::assembly(s, h);
    let before = old::runtime(s, h);
    if e >= 8 || before.generation == 0 || before.overload > 0 {
        return false;
    }
    let gain = if e == 0 && a.attachment(2259) {
        15 - 5 * (effects::optic(a) - 1)
    } else {
        25
    };
    let burden = before.burdens[e].saturating_add(gain).min(1000);
    let threshold = if h {
        100
    } else {
        crate::puppetmaster_gear_effects::overload_threshold(
            s.puppetmaster_gear_effects,
            s.career,
            s.inventory,
        ) + s.gear(crate::gear_mods::Mod::Overload).clamp(0, 100) as u16
    };
    // Preserve already-paid state; only a newly admitted non-Water maneuver
    // may consume existing Water to prevent its overload.
    let prevent = e != 5
        && a.attachment(2352)
        && before.overdrive == 0
        && burden > threshold
        && before.stacks(5) > 0;
    if prevent {
        effects::consume(old::runtime_mut(s, h), 5, 1);
    }
    let r = old::runtime_mut(s, h);
    r.burdens[e] = if prevent { threshold } else { burden };
    if r.overdrive == 0 && r.burdens[e] > threshold {
        r.overload = (r.burdens[e] - threshold)
            .saturating_mul(60)
            .clamp(600, 7200);
        return true;
    }
    r.maneuvers.rotate_left(1);
    r.maneuvers[2] = pup::Maneuver {
        element: e as u8,
        remaining: pup::MANEUVER_DURATION,
    };
    true
}
pub(super) fn erase(s: &mut State, h: bool) {
    if old::runtime(s, h).stacks(6) == 0 {
        return;
    }
    for status in [
        Status::Poison,
        Status::Blind,
        Status::Paralyze,
        Status::Silence,
    ] {
        if old::pet(s, h).remaining(status) > 0 {
            old::pet_mut(s, h).clear_status(status);
            old::runtime_mut(s, h).maneuvers = pup::Actor::default().maneuvers;
            break;
        }
    }
}
pub(super) fn validate_checkpoint(cp: &Checkpoint, scene: u64) -> Result<(), String> {
    let f = cp.puppetmaster_triggers;
    f.validate()?;
    if !f.adopted() {
        return Ok(());
    }
    if !cp.puppetmaster_effects.adopted() || !cp.puppetmaster_rewards.starter_earned() {
        return Err("PAX requires prior earned PAE adoption".into());
    }
    for h in [false, true] {
        let a = if h { f.hostile } else { f.player };
        let p = if h {
            cp.pets.hostile()
        } else {
            cp.pets.player()
        };
        let fx = if h {
            cp.puppetmaster_effects.hostile
        } else {
            cp.puppetmaster_effects.player
        };
        let r = if h {
            cp.puppetmaster.hostile
        } else {
            cp.puppetmaster.player
        };
        if a.generation == 0 {
            if p.kind() == Some(Kind::Automaton)
                && pup::assembly_from_profile(p.profile_reference().map_or(0, |r| r.id)).is_some()
                && p.pending().is_some()
            {
                return Err("Unbound PAX cannot authenticate attachment channel".into());
            }
            continue;
        }
        let mut config = cp.puppetmaster;
        if h {
            let (head, frame) =
                pup::assembly_from_profile(p.profile_reference().map_or(0, |r| r.id))
                    .ok_or("PAX hostile assembly")?;
            config = pup::State::default();
            config.configure(head, frame, 63, 15, false)?;
        }
        if !p.alive()
            || !a.bound(p, config.assembly())
            || !(a.scene == 0 && a.population == 0 && !p.placed())
                && (a.scene != scene || a.population != cp.area_identity)
        {
            return Err("PAX actor binding differs".into());
        }
        if a.last_special_event > cp.clock.ticks().saturating_add(1)
            || fx.memory[0].is_some() && (a.last_special_event == 0 || !config.attachment(2252))
        {
            return Err("PAX Special memory lacks a valid event".into());
        }
        if fx.memory[1..].iter().any(Option::is_some)
            || fx.memory[0].is_some_and(|m| m.count != 1)
            || a.spikes_duration > 0 && !config.attachment(2347)
        {
            return Err("PAX effect or last-special memory differs".into());
        }
        match (a.wind, a.spikes, p.pending()) {
            (Some(w), None, Some(q))
                if q.action == fx::REPLICATOR
                    && q.windup == 60
                    && q.paid_mp == 0
                    && q.paid_tp == 0
                    && fx.pending.is_some_and(|r| r.shadows == 2)
                    && w.stacks > 0
                    && r.pending.is_none() => {}
            (None, Some(receipt), Some(q))
                if q.action == pax::REACTIVE_SHIELD
                    && q.windup == 60
                    && q.generation == a.generation
                    && q.scene == a.scene
                    && q.target == receipt.target
                    && q.target == Target::Friendly(p.recipient().ok_or("PAX recipient")?)
                    && q.paid_mp == 0
                    && q.paid_tp == 0
                    && receipt.optic == effects::optic(config) as u8
                    && config.attachment(2347)
                    && r.pending.is_none()
                    && fx.pending.is_none() => {}
            (None, None, Some(q)) if !matches!(q.action, fx::REPLICATOR | pax::REACTIVE_SHIELD) => {
            }
            (None, None, None) => {}
            _ => return Err("PAX attachment receipt differs from actual PET channel".into()),
        }
    }
    Ok(())
}

/// Actual Fire retaliation selects elemental resistance and the real source's
/// magical mitigation once. It never re-enters a melee-contact producer.
pub(super) fn retaliate_fire(
    s: &mut State,
    p: crate::pets::State,
    hit: PreparedHit,
    actual: u16,
) -> Result<(), String> {
    use crate::spellbook::Spell;
    if actual == 0 || hit.reflect == 0 {
        return Ok(());
    }
    let Some(source) = hit.incoming.source else {
        return Ok(());
    };
    let (target_id, level, adjustment) = match source {
        Target::Enemy(id) => {
            let Some(r) = s.round_for_actor(id).filter(|r| r.active()) else {
                return Ok(());
            };
            (
                id,
                crate::melee_skills::foe_level(r),
                crate::complete_magic::resistance_adjustment(
                    s.real_magic.complete_effects(),
                    id,
                    Spell::Fire,
                ) + i16::from(s.mixed.control.elemental_resistance_bonus(
                    &s.battle_group.controls,
                    id,
                    Spell::Fire,
                )),
            )
        }
        Target::Friendly(Recipient::Player) if s.health.hp > 0 => {
            (0, crate::melee_skills::career_level(s.career), 0)
        }
        Target::Friendly(Recipient::Companion(m))
            if s.career.party().is_active(m) && s.party_battle.actor(m).hp > 0 =>
        {
            (u32::from(m as u8), s.party_battle.level(), 0)
        }
        Target::Friendly(r) if s.pets.player().admits(r) => {
            let t = s.pets.player();
            (
                0,
                t.level(),
                s.pet_effects.magic_resistance_bonus(t, Spell::Fire),
            )
        }
        Target::Friendly(r) if s.pets.hostile().admits(r) => {
            let t = s.pets.hostile();
            let owner = match t.owner() {
                Some(Owner::Hostile(n)) => n,
                _ => 0,
            };
            (
                owner,
                t.level(),
                s.pet_effects.magic_resistance_bonus(t, Spell::Fire),
            )
        }
        _ => return Ok(()),
    };
    let divisor = crate::campaign_magic::resistance_divisor_with_adjustment(
        s.clock.ticks(),
        Spell::Fire,
        target_id,
        p.level(),
        level,
        adjustment + super::bard_enfeebling_actions::threshold_bonus(s, source, Spell::Fire),
    );
    if divisor == 0 {
        return Ok(());
    }
    let amount = hit.reflect / u16::from(divisor);
    match source {
        Target::Enemy(id) => {
            let Some(mut r) = s.round_for_actor(id).filter(|r| r.active()) else {
                return Ok(());
            };
            let amount = if s.maat_opponent(id) {
                s.maat.magic_damage(amount)
            } else {
                amount
            };
            let actual = r.support_magic_damage(amount);
            store_control_round(s, r)?;
            if actual > 0 {
                if p.owner() == Some(Owner::Player) && s.pets.player().alive() {
                    pet_hate!(s).enmity_damage(id, actual)?;
                }
                hurt_control_target(s, id, true);
                record_dark_enemy_tp(s, id, 45);
            }
            if r.outcome == crate::practice::Outcome::Won
                && s.practice.is_some_and(|x| x.opponent == r.opponent)
            {
                award_victory(s)?;
            } else {
                award_control_secondary(s, r)?;
            }
        }
        Target::Friendly(Recipient::Player) => {
            let n = paladin_actions::magic_damage(s, 0, s.real_magic.effects.magical(0, amount));
            hurt_player(s, n);
            sync_player_hp(s);
        }
        Target::Friendly(Recipient::Companion(m)) => {
            let n = paladin_actions::magic_damage(
                s,
                m as u8,
                s.real_magic.effects.magical(m as u8, amount),
            );
            hurt_companion(s, m, n);
        }
        Target::Friendly(r) => {
            let target = if s.pets.player().admits(r) {
                s.pets.player()
            } else if s.pets.hostile().admits(r) {
                s.pets.hostile()
            } else {
                return Ok(());
            };
            let n = old::incoming_damage(s, target, target.magical_damage(amount), true);
            pet_actions::apply_pet_damage_v2(
                s,
                target,
                crate::puppetmaster_damage::IncomingV2 {
                    base: Incoming {
                        source: p
                            .recipient()
                            .map(Target::Friendly)
                            .or(hit.victim.map(Target::Friendly)),
                        action: 2347,
                        attack: AttackKind::Spell,
                        event: s.clock.ticks().saturating_add(1),
                        kind: DamageKind::Magical,
                        amount: n,
                        area: false,
                        retaliation: true,
                    },
                    flavor: crate::puppetmaster_damage::DamageFlavor::Magical(Some(
                        crate::skillchains::Element::Fire,
                    )),
                    role: crate::puppetmaster_damage::PacketRole::Retaliation,
                },
            )?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn setup(ids: &[u16]) -> Authority {
        let mut a = old::fixture(75);
        a.state.puppetmaster_effects.adopt();
        a.state.puppetmaster_triggers.adopt();
        for (slot, id) in ids.iter().copied().enumerate() {
            a.state.puppetmaster_rewards.learn_attachment(id).unwrap();
            a.state
                .puppetmaster
                .equip_attachment(
                    slot as u8,
                    id,
                    a.state.puppetmaster_rewards.owned_attachments(),
                    false,
                )
                .unwrap();
        }
        assert!(a.use_puppetmaster_ability(pup::Ability::Activate).unwrap());
        let (scene, pop) = pet_actions::scene(&a.state);
        let pos = a.state.player.position + Vec3::X;
        assert!(a.state.pets.player_mut().place(scene, pop, pos, 0.));
        effects::reconcile(&mut a.state);
        reconcile(&mut a.state);
        let target = Target::Enemy(a.state.practice.unwrap().opponent.npc_id());
        assert!(a.state.pets.player_mut().set_target(Some(target)));
        assert!(a.state.pets.player_mut().set_order(Order::Attack));
        a
    }
    fn input(
        a: &Authority,
        attack: AttackKind,
        kind: DamageKind,
        amount: u16,
        event: u64,
    ) -> Incoming {
        Incoming {
            source: Some(Target::Enemy(a.state.practice.unwrap().opponent.npc_id())),
            action: 20,
            attack,
            event,
            kind,
            amount,
            area: false,
            retaliation: false,
        }
    }
    fn hit(a: &mut Authority, i: Incoming) -> u16 {
        let p = a.state.pets.player();
        let prepared = effects::prepare_hit(&mut a.state, p, i);
        let n = a.state.pets.player_mut().receive_damage(prepared.amount);
        effects::finish_hit(&mut a.state, prepared, n).unwrap();
        n
    }
    fn finish(a: &mut Authority) {
        let remaining = a.state.pets.player().pending().unwrap().remaining;
        for _ in 0..remaining {
            a.state.pets.player_mut().tick();
            old::tick(&mut a.state).unwrap();
            effects::tick(&mut a.state).unwrap();
            tick(&mut a.state).unwrap();
        }
        let q = a.state.pets.player_mut().take_ready_action().unwrap();
        let p = a.state.pets.player();
        assert!(old::impact(&mut a.state, false, p, q).unwrap());
    }
    #[test]
    fn puppetmaster_triggers_replicator_strict_low_hp_pays_all_wind_fixed_two_and_continue() {
        let mut a = setup(&[2411, 2353]);
        assert!(a.state.puppetmaster.player.maneuver(2, false));
        assert!(a.state.puppetmaster.player.maneuver(2, false));
        let cap = old::effective_caps(&a.state, a.state.pets.player()).hp;
        let boundary = cap.div_ceil(2);
        let damage = a.state.pets.player().hp() - boundary;
        a.state.pets.player_mut().receive_damage(damage);
        assert!(!begin_ready_action(&mut a.state, false).unwrap());
        a.state.pets.player_mut().receive_damage(1);
        assert!(old::begin_ready_action(&mut a.state, false).unwrap());
        assert_eq!(a.state.puppetmaster.player.stacks(2), 0);
        assert_eq!(a.state.puppetmaster_triggers.player.wind.unwrap().stacks, 2);
        assert_eq!(
            a.state.puppetmaster_effects.player.pending.unwrap().shadows,
            2
        );
        assert_eq!(a.state.puppetmaster_triggers.player.replicator_recast, 3600);
        assert_eq!(a.state.puppetmaster_effects.player.replicator_clock, 1800);
        let bytes = a.state.puppetmaster_triggers.encode();
        a.state.puppetmaster_triggers = pax::Field::decode(&bytes).unwrap();
        let scene = pet_actions::scene(&a.state).0;
        old::validate_checkpoint(&a.checkpoint(), scene).unwrap();
        effects::validate_checkpoint(&a.checkpoint(), scene).unwrap();
        validate_checkpoint(&a.checkpoint(), scene).unwrap();
        finish(&mut a);
        assert_eq!(a.state.puppetmaster_effects.player.shadows, 2);
        assert!(a.state.puppetmaster_triggers.player.wind.is_none());
        assert_eq!(a.state.puppetmaster_triggers.player.replicator_recast, 3540);
    }
    #[test]
    fn puppetmaster_triggers_damage_gauge_and_failed_or_cancelled_wind_payment() {
        let mut a = setup(&[2411, 2264]);
        assert!(a.state.puppetmaster.player.maneuver(2, false));
        let cap = old::effective_caps(&a.state, a.state.pets.player()).hp;
        let hp = (u32::from(cap) * 75).div_ceil(100) as u16;
        let n = a.state.pets.player().hp() - hp;
        a.state.pets.player_mut().receive_damage(n);
        assert!(!begin_ready_action(&mut a.state, false).unwrap());
        assert_eq!(a.state.puppetmaster.player.stacks(2), 1);
        a.state.pets.player_mut().receive_damage(1);
        assert!(begin_ready_action(&mut a.state, false).unwrap());
        a.state.pets.player_mut().cancel_action();
        effects::reconcile(&mut a.state);
        reconcile(&mut a.state);
        assert_eq!(a.state.puppetmaster.player.stacks(2), 0);
        assert_eq!(a.state.puppetmaster_triggers.player.replicator_recast, 3600);
        assert_eq!(a.state.puppetmaster_effects.player.shadows, 0);
        assert!(a.state.puppetmaster_triggers.player.wind.is_none());
    }
    #[test]
    fn puppetmaster_triggers_blink_draws_only_eligible_packets_and_can_fail() {
        let mut a = setup(&[2411]);
        a.state.puppetmaster_effects.player.shadows = 2;
        a.state.puppetmaster_effects.player.shadow_duration = 3600;
        let before = a.state.puppetmaster_triggers.player.blink_rng;
        for (attack, kind, area) in [
            (AttackKind::Unknown, DamageKind::Physical, false),
            (AttackKind::Special, DamageKind::Physical, false),
            (AttackKind::Melee, DamageKind::Physical, true),
            (AttackKind::Spell, DamageKind::Periodic, false),
        ] {
            let mut i = input(&a, attack, kind, 10, 1);
            i.area = area;
            let p = a.state.pets.player();
            assert_eq!(prepare_hit(&mut a.state, p, i).amount, 10);
            assert_eq!(a.state.puppetmaster_triggers.player.blink_rng, before);
            assert_eq!(a.state.puppetmaster_effects.player.shadows, 2);
        }
        for success in [false, true] {
            let seed = (1..1000)
                .find(|seed| {
                    let mut c = a.state.puppetmaster_triggers.player;
                    c.blink_rng = *seed;
                    c.blink() == success
                })
                .unwrap();
            a.state.puppetmaster_triggers.player.blink_rng = seed;
            let i = input(&a, AttackKind::Spell, DamageKind::Magical, 10, 2);
            let p = a.state.pets.player();
            let h = prepare_hit(&mut a.state, p, i);
            assert_eq!(h.amount, if success { 0 } else { 10 });
            assert_ne!(a.state.puppetmaster_triggers.player.blink_rng, seed);
        }
        assert_eq!(a.state.puppetmaster_effects.player.shadows, 1);
    }
    #[test]
    fn puppetmaster_triggers_spikes_paid_467_late_activation_and_melee_only_flat_power() {
        let mut a = setup(&[2347, 2353]);
        assert!(a.state.puppetmaster.player.maneuver(0, false));
        assert!(old::begin_ready_action(&mut a.state, false).unwrap());
        assert_eq!(a.state.pets.player().pending().unwrap().action, 467);
        assert_eq!(a.state.puppetmaster.player.stacks(0), 1);
        assert_eq!(a.state.puppetmaster_triggers.player.spikes_duration, 0);
        assert_eq!(
            a.state.puppetmaster_triggers.player.spikes.unwrap().power,
            20
        );
        let scene = pet_actions::scene(&a.state).0;
        old::validate_checkpoint(&a.checkpoint(), scene).unwrap();
        effects::validate_checkpoint(&a.checkpoint(), scene).unwrap();
        validate_checkpoint(&a.checkpoint(), scene).unwrap();
        finish(&mut a);
        assert_eq!(a.state.puppetmaster_triggers.player.spikes_duration, 3600);
        for attack in [
            AttackKind::Ranged,
            AttackKind::Spell,
            AttackKind::Special,
            AttackKind::Unknown,
        ] {
            let i = input(&a, attack, DamageKind::Physical, 100, 1);
            let p = a.state.pets.player();
            assert_eq!(prepare_hit(&mut a.state, p, i).reflect, 0);
        }
        for amount in [10, 100] {
            let i = input(&a, AttackKind::Melee, DamageKind::Physical, amount, 1);
            let p = a.state.pets.player();
            assert_eq!(prepare_hit(&mut a.state, p, i).reflect, 20);
        }
        let mut forged = a.checkpoint();
        forged.puppetmaster_triggers.player.spikes_power = 41;
        assert!(validate_checkpoint(&forged, scene).is_err());
    }
    #[test]
    fn puppetmaster_triggers_analyzer_last_special_and_all_subhits_use_event_entry_memory() {
        let mut a = setup(&[2252]);
        for _ in 0..2 {
            let i = input(&a, AttackKind::Special, DamageKind::Physical, 100, 1);
            assert_eq!(hit(&mut a, i), 100);
        }
        assert!(!a.state.puppetmaster_triggers.player.last_special_reduced);
        for _ in 0..2 {
            let i = input(&a, AttackKind::Special, DamageKind::Physical, 100, 2);
            assert_eq!(hit(&mut a, i), 98);
        }
        assert!(a.state.puppetmaster_triggers.player.last_special_reduced);
        assert_eq!(
            a.state.puppetmaster_effects.player.memory[0].unwrap().count,
            1
        );
        assert!(a.state.puppetmaster_effects.player.memory[1..]
            .iter()
            .all(Option::is_none));
        let prior = a.state.puppetmaster_effects.player.memory;
        let i = input(&a, AttackKind::Spell, DamageKind::Magical, 50, 3);
        assert_eq!(hit(&mut a, i), 50);
        assert_eq!(a.state.puppetmaster_effects.player.memory, prior);
        let mut changed = input(&a, AttackKind::Special, DamageKind::Magical, 20, 4);
        changed.action = 21;
        assert_eq!(hit(&mut a, changed), 20);
        let mut old = input(&a, AttackKind::Special, DamageKind::Physical, 20, 5);
        old.action = 20;
        assert_eq!(hit(&mut a, old), 20);
    }
    #[test]
    fn puppetmaster_triggers_equalizer_continuous_physical_schurzen_excludes_magic() {
        let mut a = setup(&[2325, 2350]);
        assert!(a.state.puppetmaster.player.maneuver(3, false));
        let i = input(&a, AttackKind::Melee, DamageKind::Physical, 100, 1);
        let p = a.state.pets.player();
        let reduction =
            (u32::from(100u16) * 15 / u32::from(old::effective_caps(&a.state, p).hp)) as u16;
        assert_eq!(
            prepare_hit(&mut a.state, p, i).amount,
            old::percent(100, 100 - reduction)
        );
        let hp = p.hp();
        let i = input(&a, AttackKind::Spell, DamageKind::Magical, hp + 1, 2);
        assert_eq!(prepare_hit(&mut a.state, p, i).amount, hp + 1);
        assert_eq!(a.state.puppetmaster.player.stacks(3), 1);
        let i = input(&a, AttackKind::Special, DamageKind::Physical, hp * 3, 3);
        let h = prepare_hit(&mut a.state, p, i);
        assert_eq!(h.amount, hp - 1);
        assert_eq!(a.state.puppetmaster.player.stacks(3), 0);
    }
    #[test]
    fn puppetmaster_triggers_fire_only_heatsink_and_single_eraser_spends_all_maneuvers() {
        let mut a = setup(&[2259, 2328]);
        a.state.puppetmaster.player.burdens = [0; 8];
        assert!(effects::maneuver(&mut a.state, false, 1));
        assert_eq!(a.state.puppetmaster.player.burdens[1], 25);
        assert!(effects::maneuver(&mut a.state, false, 0));
        assert_eq!(a.state.puppetmaster.player.burdens[0], 15);
        assert!(a.state.puppetmaster.player.maneuver(6, false));
        a.state
            .pets
            .player_mut()
            .apply_status(Status::Poison, 300, 1);
        a.state
            .pets
            .player_mut()
            .apply_status(Status::Blind, 300, 0);
        effects::erase(&mut a.state, false);
        assert_eq!(a.state.pets.player().remaining(Status::Poison), 0);
        assert!(a.state.pets.player().remaining(Status::Blind) > 0);
        assert_eq!(
            a.state.puppetmaster.player.maneuvers,
            pup::Actor::default().maneuvers
        );
    }
    #[test]
    fn puppetmaster_triggers_finite_spikes_rng_and_recast_survive_arrival_without_reseed() {
        let mut a = setup(&[2347]);
        a.state.puppetmaster_triggers.player.spikes_duration = 300;
        a.state.puppetmaster_triggers.player.spikes_power = 10;
        a.state.puppetmaster_triggers.player.spikes_recast = 200;
        a.state.puppetmaster_triggers.player.replicator_recast = 150;
        let rng = a.state.puppetmaster_triggers.player.blink_rng;
        a.state.puppetmaster_triggers.arrive();
        a.state.puppetmaster_effects.arrive();
        a.state.puppetmaster.arrive();
        a.state.pets.player_mut().arrive();
        let bytes = a.state.puppetmaster_triggers.encode();
        a.state.puppetmaster_triggers = pax::Field::decode(&bytes).unwrap();
        let (scene, pop) = pet_actions::scene(&a.state);
        let pos = a.state.player.position + Vec3::X;
        a.state.pets.player_mut().place(scene, pop, pos, 0.);
        effects::reconcile(&mut a.state);
        reconcile(&mut a.state);
        assert_eq!(a.state.puppetmaster_triggers.player.blink_rng, rng);
        assert_eq!(a.state.puppetmaster_triggers.player.spikes_duration, 300);
        assert_eq!(a.state.puppetmaster_triggers.player.spikes_recast, 200);
        assert_eq!(a.state.puppetmaster_triggers.player.replicator_recast, 150);
        for _ in 0..300 {
            tick(&mut a.state).unwrap();
        }
        assert_eq!(a.state.puppetmaster_triggers.player.spikes_power, 0);
    }
    #[test]
    fn puppetmaster_triggers_actual_fire_spikes_obey_zero_hp_absorption_magic_immunity_and_resistance(
    ) {
        use crate::spellbook::Spell;
        let mut a = setup(&[2347]);
        assert!(a.state.puppetmaster.player.maneuver(0, false));
        assert!(begin_ready_action(&mut a.state, false).unwrap());
        finish(&mut a);
        assert!(a
            .state
            .pets
            .player_mut()
            .apply_benefit(crate::pets::Benefit {
                spell: Some(Spell::Stoneskin),
                remaining: 300,
                pool: 10
            }));
        let before = a.state.practice.unwrap().enemy_hp;
        let i = input(&a, AttackKind::Melee, DamageKind::Physical, 10, 1);
        assert_eq!(hit(&mut a, i), 0);
        assert_eq!(a.state.practice.unwrap().enemy_hp, before);
        let mut round = a.state.practice.unwrap();
        round.set_barrier(crate::shadow_battle::Barrier::Magic);
        store_control_round(&mut a.state, round).unwrap();
        let i = input(&a, AttackKind::Melee, DamageKind::Physical, 10, 2);
        assert_eq!(hit(&mut a, i), 10);
        assert_eq!(a.state.practice.unwrap().enemy_hp, before);
        let mut round = a.state.practice.unwrap();
        round.set_barrier(crate::shadow_battle::Barrier::None);
        store_control_round(&mut a.state, round).unwrap();
        let id = round.opponent.npc_id();
        let level = crate::melee_skills::foe_level(round);
        let power = a.state.puppetmaster_triggers.player.spikes_power;
        let adjustment = crate::complete_magic::resistance_adjustment(
            a.state.real_magic.complete_effects(),
            id,
            Spell::Fire,
        ) + i16::from(a.state.mixed.control.elemental_resistance_bonus(
            &a.state.battle_group.controls,
            id,
            Spell::Fire,
        ));
        let mut chosen = None;
        for _ in 0..1000 {
            let div = crate::campaign_magic::resistance_divisor_with_adjustment(
                a.state.clock.ticks(),
                Spell::Fire,
                id,
                a.state.pets.player().level(),
                level,
                adjustment,
            );
            if div > 1 {
                chosen = Some(div);
                break;
            }
            a.state.clock.tick();
        }
        let divisor = chosen.expect("bounded Fire resistance fixtures include a partial resist");
        let expected = power / u16::from(divisor);
        let i = input(&a, AttackKind::Melee, DamageKind::Physical, 50, 3);
        assert_eq!(hit(&mut a, i), 50);
        assert_eq!(a.state.practice.unwrap().enemy_hp, before - expected);
        let enemy = a.state.practice.unwrap().enemy_hp;
        let mut i = input(&a, AttackKind::Melee, DamageKind::Physical, 10, 4);
        i.retaliation = true;
        assert_eq!(hit(&mut a, i), 10);
        assert_eq!(a.state.practice.unwrap().enemy_hp, enemy);
    }
}
