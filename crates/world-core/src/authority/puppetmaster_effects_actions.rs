//! PAE1 adopted mechanics. Numerical policy is authored: Optic doubles declared
//! attachment consumers; shadows last 60s, recast30s; Analyzer remembers60s;
//! Equalizer handles hits >= one quarter effective maximum HP; Schurzen leaves1HP.
use super::puppetmaster_actions as old;
use super::*;
use crate::{
    pets::{Kind, Order, Owner, Recipient, Status, Target},
    puppetmaster::{self as pup, Action},
    puppetmaster_effects::{
        self as fx, Actor, Augment, DamageKind, Incoming, Memory, PreparedHit, ReplicatorReceipt,
    },
};
fn actor(s: &State, h: bool) -> Actor {
    if h {
        s.puppetmaster_effects.hostile
    } else {
        s.puppetmaster_effects.player
    }
}
fn actor_mut(s: &mut State, h: bool) -> &mut Actor {
    if h {
        &mut s.puppetmaster_effects.hostile
    } else {
        &mut s.puppetmaster_effects.player
    }
}
pub(super) fn optic(a: pup::State) -> u16 {
    if a.attachment(2353) {
        2
    } else {
        1
    }
}
pub(super) fn configured_caps(a: pup::State, level: u8, adopted: bool) -> crate::pets::Caps {
    let caps = a.effective_caps(level);
    if !adopted || !a.attachment(2353) {
        return caps;
    }
    let l = u16::from(level.clamp(1, crate::post75::MAX_LEVEL));
    let (basehp, basemp) = match a.frame() {
        pup::Frame::Harlequin => (100 + 11 * l, 45 + 5 * l),
        pup::Frame::Valoredge => (140 + 16 * l, 0),
        pup::Frame::Sharpshot => (110 + 12 * l, 0),
        pup::Frame::Stormwaker => (80 + 9 * l, 80 + 9 * l),
    };
    crate::pets::Caps {
        hp: caps.hp + (caps.hp - basehp),
        mp: caps.mp + (caps.mp - basemp),
        ..caps
    }
}
pub(super) fn effective_caps(s: &State, p: crate::pets::State) -> crate::pets::Caps {
    configured_caps(
        old::assembly(s, matches!(p.owner(), Some(Owner::Hostile(_)))),
        p.level(),
        s.puppetmaster_effects.adopted(),
    )
}
fn elemental(a: Action) -> bool {
    matches!(
        a,
        Action::Fire
            | Action::Blizzard
            | Action::Aero
            | Action::Stone
            | Action::Thunder
            | Action::Water
    )
}
pub(super) fn admission_mp(s: &State, h: bool, a: pup::State, action: Action) -> u16 {
    if s.puppetmaster_toolkit.adopted() && action.spell() {
        return puppetmaster_toolkit_actions::legacy_spell(action)
            .and_then(|native| puppetmaster_toolkit_actions::quote_spell(s, h, native))
            .map_or(u16::MAX, |q| q.quoted_mp);
    }
    if s.puppetmaster_circuits.adopted() && action.spell() {
        return puppetmaster_circuits_actions::quote_spell(s, h, action)
            .map_or(u16::MAX, |q| q.quoted_mp);
    }
    let base = old::expected_mp(a, action);
    if s.puppetmaster_effects.adopted() && a.attachment(2410) && elemental(action) {
        old::percent(base, 100 + 20 * old::runtime(s, h).stacks(1) * optic(a))
    } else {
        base
    }
}
pub(super) fn paid_mp(f: fx::Field, h: bool, a: pup::State, action: Action) -> u16 {
    let base = old::expected_mp(a, action);
    if !f.adopted() {
        return base;
    }
    let r = if h { f.hostile } else { f.player };
    r.augment
        .filter(|x| x.action == action as u16)
        .map_or(u16::MAX, |x| {
            old::percent(base, 100 + 20 * u16::from(x.ice) * u16::from(x.optic))
        })
}
pub(super) fn consume(r: &mut pup::Actor, e: usize, count: u8) -> u8 {
    let mut n = 0;
    for m in &mut r.maneuvers {
        if n < count && m.remaining > 0 && usize::from(m.element) == e {
            *m = pup::Maneuver::default();
            n += 1;
        }
    }
    n
}
pub(super) fn capture(s: &mut State, h: bool, a: pup::State, action: Action, mp: u16, tp: u16) {
    if !s.puppetmaster_effects.adopted() {
        return;
    }
    reconcile(s);
    let fire = if action.weapon_skill() && a.attachment(2409) {
        consume(old::runtime_mut(s, h), 0, 3)
    } else {
        0
    };
    let ice = if elemental(action) && a.attachment(2410) {
        consume(old::runtime_mut(s, h), 1, 3)
    } else {
        0
    };
    actor_mut(s, h).augment = Some(Augment {
        action: action as u16,
        mp,
        tp,
        fire,
        ice,
        optic: optic(a) as u8,
    });
}
pub(super) fn take_capture(s: &mut State, h: bool) -> Option<Augment> {
    actor_mut(s, h).augment.take()
}
pub(super) fn maneuver(s: &mut State, h: bool, e: usize) -> bool {
    if s.puppetmaster_triggers.adopted() {
        return puppetmaster_triggers_actions::maneuver(s, h, e);
    }
    let a = old::assembly(s, h);
    let before = old::runtime(s, h);
    if e >= 8 || before.generation == 0 || before.overload > 0 {
        return false;
    }
    let gain = if a.attachment(2259) {
        15 - 5 * (optic(a) - 1)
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
    // Compatible correction for new admissions: existing Water can prevent a
    // different element's overload, never the Water maneuver's own overload.
    let prevent = e != 5
        && a.attachment(2352)
        && before.overdrive == 0
        && burden > threshold
        && before.stacks(5) > 0;
    if prevent {
        consume(old::runtime_mut(s, h), 5, 1);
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
    if s.puppetmaster_triggers.adopted() {
        puppetmaster_triggers_actions::erase(s, h);
        return;
    }
    for status in [
        Status::Poison,
        Status::Blind,
        Status::Paralyze,
        Status::Silence,
    ] {
        if old::runtime(s, h).stacks(6) == 0 {
            break;
        }
        if old::pet(s, h).remaining(status) > 0 {
            old::pet_mut(s, h).clear_status(status);
            consume(old::runtime_mut(s, h), 6, 1);
        }
    }
}
pub(super) fn reconcile(s: &mut State) {
    if !s.puppetmaster_effects.adopted() {
        return;
    }
    for h in [false, true] {
        if !old::compatible(s, h) {
            *actor_mut(s, h) = Actor::default();
            continue;
        }
        let p = old::pet(s, h);
        let a = old::assembly(s, h);
        actor_mut(s, h).bind(p, a.assembly());
        let pending = p.pending();
        if actor(s, h).pending.is_some_and(|r| {
            pending.is_none_or(|q| {
                q.action != fx::REPLICATOR
                    || q.generation != r.generation
                    || q.target != r.target
                    || q.scene != r.scene
                    || q.paid_mp != 0
                    || q.paid_tp != 0
            })
        }) {
            actor_mut(s, h).pending = None;
        }
        if actor(s, h).augment.is_some_and(|x| {
            pending.is_none_or(|q| q.action != x.action || q.paid_mp != x.mp || q.paid_tp != x.tp)
        }) {
            actor_mut(s, h).augment = None;
        }
    }
}
pub(super) fn tick(s: &mut State) -> Result<(), String> {
    if !s.puppetmaster_effects.adopted() {
        return Ok(());
    }
    reconcile(s);
    for h in [false, true] {
        actor_mut(s, h).tick();
        let a = old::assembly(s, h);
        if a.attachment(2259) && old::runtime(s, h).generation > 0 && old::runtime(s, h).decay == 0
        {
            if s.puppetmaster_triggers.adopted() {
                let b = &mut old::runtime_mut(s, h).burdens[0];
                *b = b.saturating_sub(optic(a));
            } else {
                for b in &mut old::runtime_mut(s, h).burdens {
                    *b = b.saturating_sub(optic(a));
                }
            }
        }
    }
    s.puppetmaster_effects.validate()
}
pub(super) fn begin_ready_action(s: &mut State, h: bool) -> Result<bool, String> {
    if s.puppetmaster_triggers.adopted() {
        return puppetmaster_triggers_actions::begin_ready_action(s, h);
    }
    if !s.puppetmaster_effects.adopted() || !old::compatible(s, h) {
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
    if a.attachment(2411) && r.stacks(2) > 0 && e.shadows == 0 && e.replicator_clock == 0 {
        let target = Target::Friendly(p.recipient().ok_or("Replicator recipient retired")?);
        let shadows = (r.stacks(2) * optic(a)).min(6) as u8;
        if old::pet_mut(s, h).begin_action(fx::REPLICATOR, target, 60, 240, 0, 0) {
            let e = actor_mut(s, h);
            e.replicator_clock = 1800;
            e.pending = Some(ReplicatorReceipt {
                target,
                generation: p.generation(),
                scene: p.scene(),
                population: p.population(),
                assembly: a.assembly(),
                shadows,
            });
            return Ok(true);
        }
    }
    Ok(false)
}
pub(super) fn impact(
    s: &mut State,
    h: bool,
    p: crate::pets::State,
    pending: crate::pets::Pending,
) -> Result<bool, String> {
    if s.puppetmaster_triggers.adopted() {
        return puppetmaster_triggers_actions::impact(s, h, p, pending);
    }
    if pending.action != fx::REPLICATOR || !s.puppetmaster_effects.adopted() {
        return Ok(false);
    }
    let paid = actor_mut(s, h).pending.take();
    if let Some(r) = paid {
        if old::compatible(s, h)
            && actor(s, h).bound(p, old::assembly(s, h).assembly())
            && r.generation == pending.generation
            && r.scene == pending.scene
            && r.target == pending.target
            && r.target == Target::Friendly(p.recipient().ok_or("Replicator retired")?)
            && pending.paid_mp == 0
            && pending.paid_tp == 0
            && old::assembly(s, h).attachment(2411)
        {
            actor_mut(s, h).shadows = r.shadows;
            actor_mut(s, h).shadow_duration = fx::EFFECT_DURATION;
        }
    }
    Ok(true)
}
pub(super) fn prepare_hit(s: &mut State, p: crate::pets::State, incoming: Incoming) -> PreparedHit {
    prepare_hit_v2(
        s,
        p,
        crate::puppetmaster_damage::IncomingV2 {
            base: incoming,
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
    let incoming = typed.base;
    if s.puppetmaster_triggers.adopted() {
        return puppetmaster_triggers_actions::prepare_hit_v2(s, p, typed);
    }
    let mut result = PreparedHit {
        amount: incoming.amount,
        incoming,
        victim: p.recipient(),
        reflect: 0,
        signature: false,
        intercepted: false,
    };
    if !s.puppetmaster_effects.adopted() || p.kind() != Some(Kind::Automaton) || !p.alive() {
        return result;
    }
    let h = matches!(p.owner(), Some(Owner::Hostile(_)));
    if !old::compatible(s, h) {
        return result;
    }
    reconcile(s);
    let a = old::assembly(s, h);
    let r = old::runtime(s, h);
    if incoming.amount == 0 || matches!(incoming.kind, DamageKind::Periodic | DamageKind::HpCost) {
        return result;
    }
    let known_source = incoming
        .source
        .is_some_and(|t| pet_actions::target_position(s, t).is_some());
    if incoming.kind == DamageKind::Physical
        && !incoming.area
        && !incoming.retaliation
        && known_source
        && actor(s, h).shadows > 0
    {
        let e = actor_mut(s, h);
        e.shadows -= 1;
        if e.shadows == 0 {
            e.shadow_duration = 0;
        }
        result.amount = 0;
        result.intercepted = true;
        return result;
    }
    result.signature = known_source && incoming.action > 0 && !incoming.retaliation;
    if a.attachment(2252) && result.signature {
        if let Some(m) = actor(s, h).memory.into_iter().flatten().find(|m| {
            Some(m.source) == incoming.source
                && m.action == incoming.action
                && m.kind == incoming.kind
        }) {
            result.amount = old::percent(
                result.amount,
                100 - (10 * u16::from(m.count) * optic(a)).min(60),
            );
        }
    }
    if a.attachment(2325) && u32::from(incoming.amount) * 4 >= u32::from(effective_caps(s, p).hp) {
        result.amount = old::percent(result.amount, 100 - (10 + 5 * r.stacks(3)) * optic(a));
    }
    let mut steam_input = typed;
    steam_input.base.amount = result.amount;
    result.amount = puppetmaster_damage_actions::preview(s, p, steam_input);
    let mut preview = p;
    let hp_damage = preview.absorb_damage(result.amount);
    if a.attachment(2350) && r.stacks(3) > 0 && hp_damage >= p.hp() && p.hp() > 0 {
        consume(old::runtime_mut(s, h), 3, 1);
        result.amount = result.amount - hp_damage + p.hp() - 1;
    }
    if a.attachment(2347)
        && incoming.kind == DamageKind::Physical
        && !incoming.retaliation
        && known_source
        && incoming.action > 0
    {
        result.reflect = (10 + 5 * r.stacks(0)) * optic(a);
    }
    result
}
pub(super) fn finish_hit(s: &mut State, hit: PreparedHit, actual: u16) -> Result<(), String> {
    if actual == 0 || !s.puppetmaster_effects.adopted() {
        return Ok(());
    }
    let Some(victim) = hit.victim else {
        return Ok(());
    };
    let h = matches!(victim, Recipient::HostilePet { .. });
    let p = old::pet(s, h);
    let same_generation = match victim {
        Recipient::PlayerPet { generation } => {
            p.owner() == Some(Owner::Player) && p.generation() == generation
        }
        Recipient::HostilePet { owner, generation } => {
            p.owner() == Some(Owner::Hostile(owner)) && p.generation() == generation
        }
        _ => false,
    };
    if !same_generation {
        return Ok(());
    }
    let a = old::assembly(s, h);
    if !actor(s, h).bound(p, a.assembly()) {
        return Ok(());
    }
    if s.puppetmaster_triggers.adopted() {
        puppetmaster_triggers_actions::finish_memory(s, hit, actual)?;
    } else if a.attachment(2252) && hit.signature {
        let source = hit.incoming.source.ok_or("PAE source disappeared")?;
        let memory = actor(s, h).memory;
        let matching = memory.iter().position(|m| {
            m.is_some_and(|m| {
                m.source == source && m.action == hit.incoming.action && m.kind == hit.incoming.kind
            })
        });
        let slot = matching
            .or_else(|| memory.iter().position(Option::is_none))
            .unwrap_or_else(|| {
                memory
                    .iter()
                    .enumerate()
                    .min_by_key(|(i, m)| (m.map_or(0, |m| m.remaining), *i))
                    .map_or(0, |(i, _)| i)
            });
        let count = matching
            .and_then(|i| memory[i])
            .map_or(1, |m| m.count.saturating_add(1).min(3));
        actor_mut(s, h).memory[slot] = Some(Memory {
            source,
            action: hit.incoming.action,
            kind: hit.incoming.kind,
            count,
            remaining: fx::EFFECT_DURATION,
        });
    }
    if super::puppetmaster_trial_runtime_effects::blocks_legacy_spikes(s, victim) {
        return Ok(());
    }
    if s.puppetmaster_triggers.adopted() {
        return puppetmaster_triggers_actions::retaliate_fire(s, p, hit, actual);
    }
    let amount = old::percent(actual, hit.reflect);
    if amount == 0 {
        return Ok(());
    }
    let Some(source) = hit.incoming.source else {
        return Ok(());
    };
    match source {
        Target::Enemy(id) => {
            if let Some(mut r) = s.round_for_actor(id).filter(|r| r.active()) {
                r.support_magic_damage(amount);
                store_control_round(s, r)?;
                if r.outcome == crate::practice::Outcome::Won
                    && s.practice.is_some_and(|x| x.opponent == r.opponent)
                {
                    award_victory(s)?;
                } else {
                    award_control_secondary(s, r)?;
                }
            }
        }
        Target::Friendly(Recipient::Player) => {
            hurt_player(s, amount);
            sync_player_hp(s);
        }
        Target::Friendly(Recipient::Companion(m)) => {
            hurt_companion(s, m, amount);
        }
        Target::Friendly(target) => {
            let target_h = if s.pets.player().admits(target) {
                false
            } else if s.pets.hostile().admits(target) {
                true
            } else {
                return Ok(());
            };
            let target_pet = old::pet(s, target_h);
            let n = old::incoming_damage(s, target_pet, target_pet.magical_damage(amount), true);
            let incoming = Incoming {
                source: Some(Target::Friendly(victim)),
                action: 2347,
                attack: fx::AttackKind::Spell,
                event: s.clock.ticks().saturating_add(1),
                kind: DamageKind::Magical,
                amount: n,
                area: false,
                retaliation: true,
            };
            let prepared = prepare_hit(s, target_pet, incoming);
            let actual = old::pet_mut(s, target_h).receive_damage(prepared.amount);
            super::bard_sleep_actions::wake_target(s, Target::Friendly(target), actual);
            finish_hit(s, prepared, actual)?;
        }
    }
    Ok(())
}
pub(super) fn validate_checkpoint(cp: &Checkpoint, scene: u64) -> Result<(), String> {
    let f = cp.puppetmaster_effects;
    f.validate()?;
    if !f.adopted() {
        return Ok(());
    }
    if !cp.puppetmaster_rewards.starter_earned() {
        return Err("Adopted mechanics lack starter provenance".into());
    }
    for h in [false, true] {
        let a = if h { f.hostile } else { f.player };
        let p = if h {
            cp.pets.hostile()
        } else {
            cp.pets.player()
        };
        if a.generation == 0 {
            // All-visited adoption preserves dormant old PUP/PET snapshots.
            // A zero PAE actor adds no effects; first-frame reconcile only binds.
            if p.kind() == Some(Kind::Automaton)
                && pup::assembly_from_profile(p.profile_reference().map_or(0, |r| r.id)).is_some()
                && p.pending().is_some()
            {
                return Err("Unbound PAE cannot authenticate paid action".into());
            }
            continue;
        }
        let mut config = cp.puppetmaster;
        if h {
            let (head, frame) =
                pup::assembly_from_profile(p.profile_reference().map_or(0, |r| r.id))
                    .ok_or("PAE hostile assembly")?;
            config = pup::State::default();
            config.configure(head, frame, 63, 15, false)?;
        }
        if !p.alive()
            || !a.bound(p, config.assembly())
            || !(a.scene == 0 && a.population == 0 && !p.placed())
                && (a.scene != scene || a.population != cp.area_identity)
        {
            return Err("PAE generation/scene/assembly mismatch".into());
        }
        let r = if h {
            cp.puppetmaster.hostile
        } else {
            cp.puppetmaster.player
        };
        match (a.pending, p.pending()) {
            (Some(receipt), Some(q))
                if q.action == fx::REPLICATOR
                    && q.target == receipt.target
                    && q.target == Target::Friendly(p.recipient().ok_or("PAE recipient")?)
                    && q.generation == receipt.generation
                    && q.scene == receipt.scene
                    && q.paid_mp == 0
                    && q.paid_tp == 0
                    && q.windup == 60
                    && r.pending.is_none()
                    && config.attachment(2411)
                    && receipt.shadows <= (3 * optic(config)) as u8 => {}
            (None, Some(q)) if q.action != fx::REPLICATOR => {}
            (None, None) => {}
            _ => return Err("PAE Replicator differs from actual PET payment".into()),
        }
        match (a.augment, r.pending) {
            (Some(x), Some(receipt))
                if x.action == receipt.action as u16
                    && x.mp == receipt.mp
                    && x.tp == receipt.tp
                    && x.mp == paid_mp(f, h, config, receipt.action)
                    && x.optic == optic(config) as u8
                    && (x.fire == 0
                        || config.attachment(2409) && receipt.action.weapon_skill())
                    && (x.ice == 0 || config.attachment(2410) && elemental(receipt.action)) => {}
            (None, None) => {}
            _ => return Err("PAE paid augmentation differs from PUP receipt".into()),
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
        let (s, pop) = pet_actions::scene(&a.state);
        let pos = a.state.player.position + Vec3::X;
        assert!(a.state.pets.player_mut().place(s, pop, pos, 0.));
        reconcile(&mut a.state);
        a
    }
    fn incoming(a: &Authority, kind: DamageKind, amount: u16) -> Incoming {
        Incoming {
            source: Some(Target::Enemy(a.state.practice.unwrap().opponent.npc_id())),
            action: 100,
            attack: fx::AttackKind::Unknown,
            event: a.state.clock.ticks().saturating_add(1),
            kind,
            amount,
            area: false,
            retaliation: false,
        }
    }
    fn hit(a: &mut Authority, i: Incoming) -> u16 {
        let p = a.state.pets.player();
        let prepared = prepare_hit(&mut a.state, p, i);
        let actual = a.state.pets.player_mut().receive_damage(prepared.amount);
        finish_hit(&mut a.state, prepared, actual).unwrap();
        actual
    }
    fn roundtrip(a: &mut Authority) {
        let bytes = a.state.puppetmaster_effects.encode();
        a.state.puppetmaster_effects = fx::Field::decode(&bytes).unwrap();
    }
    #[test]
    fn puppetmaster_effects_replicator_owns466_finite_typed_shadow_channel() {
        let mut a = setup(&[2411]);
        assert!(a.state.puppetmaster.player.maneuver(2, false));
        let target = Target::Enemy(a.state.practice.unwrap().opponent.npc_id());
        assert!(a.state.pets.player_mut().set_target(Some(target)));
        assert!(a.state.pets.player_mut().set_order(Order::Attack));
        assert!(old::begin_ready_action(&mut a.state, false).unwrap());
        assert_eq!(a.state.pets.player().pending().unwrap().action, 466);
        assert!(a.state.puppetmaster.player.pending.is_none());
        assert!(pup::Action::decode(466).is_none());
        let scene = pet_actions::scene(&a.state).0;
        old::validate_checkpoint(&a.checkpoint(), scene).unwrap();
        validate_checkpoint(&a.checkpoint(), scene).unwrap();
        roundtrip(&mut a);
        for _ in 0..60 {
            a.state.pets.player_mut().tick();
        }
        let q = a.state.pets.player_mut().take_ready_action().unwrap();
        let p = a.state.pets.player();
        impact(&mut a.state, false, p, q).unwrap();
        assert_eq!(a.state.puppetmaster_effects.player.shadows, 1);
        let mut unknown = incoming(&a, DamageKind::Physical, 50);
        unknown.source = None;
        assert_eq!(hit(&mut a, unknown), 50);
        assert_eq!(a.state.puppetmaster_effects.player.shadows, 1);
        let i = incoming(&a, DamageKind::Periodic, 10);
        assert_eq!(hit(&mut a, i), 10);
        assert_eq!(a.state.puppetmaster_effects.player.shadows, 1);
        let mut area = incoming(&a, DamageKind::Physical, 10);
        area.area = true;
        assert_eq!(hit(&mut a, area), 10);
        assert_eq!(a.state.puppetmaster_effects.player.shadows, 1);
        let i = incoming(&a, DamageKind::Physical, 50);
        assert_eq!(hit(&mut a, i), 0);
        assert_eq!(a.state.puppetmaster_effects.player.shadows, 0);
        let i = incoming(&a, DamageKind::Physical, 50);
        assert_eq!(hit(&mut a, i), 50);
    }
    #[test]
    fn puppetmaster_effects_analyzer_remembers_signature_after_positive_hp_damage() {
        let mut a = setup(&[2252]);
        let i = incoming(&a, DamageKind::Physical, 100);
        assert_eq!(hit(&mut a, i), 100);
        roundtrip(&mut a);
        assert_eq!(hit(&mut a, i), 90);
        let mut different = i;
        different.action += 1;
        assert_eq!(hit(&mut a, different), 100);
        different.kind = DamageKind::Magical;
        assert_eq!(hit(&mut a, different), 100);
        let before = a.state.puppetmaster_effects.player.memory;
        let current_pet = a.state.pets.player();
        let zero = prepare_hit(&mut a.state, current_pet, Incoming { amount: 0, ..i });
        finish_hit(&mut a.state, zero, 0).unwrap();
        assert_eq!(a.state.puppetmaster_effects.player.memory, before);
    }
    #[test]
    fn puppetmaster_effects_equalizer_severe_context_and_schurzen_one_earth() {
        let mut a = setup(&[2325, 2350]);
        let cap = effective_caps(&a.state, a.state.pets.player()).hp;
        let i = incoming(&a, DamageKind::Physical, 20);
        assert_eq!(hit(&mut a, i), 20);
        assert!(a.state.puppetmaster.player.maneuver(3, false));
        assert!(a.state.puppetmaster.player.maneuver(0, false));
        let hp = a.state.pets.player().hp();
        let i = incoming(&a, DamageKind::Physical, hp.saturating_mul(2));
        assert_eq!(hit(&mut a, i), hp - 1);
        assert_eq!(a.state.pets.player().hp(), 1);
        assert_eq!(a.state.puppetmaster.player.stacks(3), 0);
        assert_eq!(a.state.puppetmaster.player.stacks(0), 1);
        assert!(cap > 100);
        let i = incoming(&a, DamageKind::HpCost, 1);
        assert_eq!(hit(&mut a, i), 1);
        assert!(!a.state.pets.player().alive());
    }
    #[test]
    fn puppetmaster_effects_reactive_shield_uses_actual_source_and_no_periodic_retaliation() {
        let mut a = setup(&[2347]);
        let before = a.state.health.hp;
        let enemy = a.state.practice.unwrap().enemy_hp;
        let i = Incoming {
            source: Some(Target::Friendly(Recipient::Player)),
            action: 55,
            attack: fx::AttackKind::Unknown,
            event: a.state.clock.ticks().saturating_add(1),
            kind: DamageKind::Physical,
            amount: 100,
            area: false,
            retaliation: false,
        };
        assert_eq!(hit(&mut a, i), 100);
        assert_eq!(a.state.health.hp, before - 10);
        assert_eq!(a.state.practice.unwrap().enemy_hp, enemy);
        let before = a.state.health.hp;
        let mut periodic = i;
        periodic.kind = DamageKind::Periodic;
        hit(&mut a, periodic);
        assert_eq!(a.state.health.hp, before);
        let mut reflection = i;
        reflection.retaliation = true;
        hit(&mut a, reflection);
        assert_eq!(a.state.health.hp, before);
    }
    #[test]
    fn puppetmaster_effects_condenser_spends_water_while_heatsink_only_mitigates() {
        let mut a = setup(&[2352]);
        assert!(a.state.puppetmaster.player.maneuver(5, false));
        assert!(a.state.puppetmaster.player.maneuver(6, false));
        a.state.puppetmaster.player.burdens[0] = 99;
        assert!(maneuver(&mut a.state, false, 0));
        assert_eq!(a.state.puppetmaster.player.overload, 0);
        assert_eq!(a.state.puppetmaster.player.stacks(5), 0);
        assert_eq!(a.state.puppetmaster.player.stacks(6), 1);
        let mut b = setup(&[2259]);
        assert!(b.state.puppetmaster.player.maneuver(5, false));
        b.state.puppetmaster.player.burdens[0] = 99;
        assert!(maneuver(&mut b.state, false, 0));
        assert!(b.state.puppetmaster.player.overload > 0);
        assert_eq!(b.state.puppetmaster.player.stacks(5), 1);
    }
    #[test]
    fn puppetmaster_effects_paid_ice_capture_survives_consumption_and_codec() {
        let mut a = setup(&[2410]);
        assert!(a.state.puppetmaster.player.maneuver(1, false));
        let config = a.state.puppetmaster;
        assert_eq!(admission_mp(&a.state, false, config, Action::Fire), 14);
        let target = Target::Enemy(a.state.practice.unwrap().opponent.npc_id());
        let mp = a.state.pets.player().mp();
        old::begin(&mut a.state, false, Action::Fire, target).unwrap();
        assert_eq!(a.state.pets.player().mp(), mp - 14);
        assert_eq!(a.state.puppetmaster.player.stacks(1), 0);
        assert_eq!(a.state.puppetmaster_effects.player.augment.unwrap().ice, 1);
        roundtrip(&mut a);
        assert_eq!(
            paid_mp(a.state.puppetmaster_effects, false, config, Action::Fire),
            14
        );
        validate_checkpoint(&a.checkpoint(), pet_actions::scene(&a.state).0).unwrap();
        let mut forged = a.checkpoint();
        forged
            .puppetmaster_effects
            .player
            .augment
            .as_mut()
            .unwrap()
            .ice = 0;
        assert!(validate_checkpoint(&forged, pet_actions::scene(&a.state).0).is_err());
        a.state.pets.player_mut().cancel_action();
        old::reconcile(&mut a.state);
        reconcile(&mut a.state);
        assert!(a.state.puppetmaster_effects.player.augment.is_none());
        assert_eq!(a.state.pets.player().mp(), mp - 14);
        assert_eq!(a.state.puppetmaster.player.stacks(1), 0);
    }
    #[test]
    fn puppetmaster_effects_flame_holder_captures_only_fire_and_eraser_only_lights() {
        let mut a = setup(&[2409, 2328]);
        assert!(a.state.puppetmaster.player.maneuver(0, false));
        assert!(a.state.puppetmaster.player.maneuver(1, false));
        a.state.pets.player_mut().grant_tp(1000);
        let target = Target::Enemy(a.state.practice.unwrap().opponent.npc_id());
        for _ in 0..50 {
            a.state.puppetmaster.award_skill(0, 75);
        }
        old::begin(&mut a.state, false, Action::Slapstick, target).unwrap();
        assert_eq!(a.state.puppetmaster.player.stacks(0), 0);
        assert_eq!(a.state.puppetmaster.player.stacks(1), 1);
        assert_eq!(a.state.puppetmaster_effects.player.augment.unwrap().fire, 1);
        a.state.pets.player_mut().cancel_action();
        reconcile(&mut a.state);
        a.state.puppetmaster.player.maneuvers = pup::Actor::default().maneuvers;
        assert!(a.state.puppetmaster.player.maneuver(6, false));
        assert!(a.state.puppetmaster.player.maneuver(7, false));
        a.state
            .pets
            .player_mut()
            .apply_status(Status::Poison, 300, 1);
        a.state
            .pets
            .player_mut()
            .apply_status(Status::Blind, 300, 0);
        erase(&mut a.state, false);
        assert_eq!(a.state.pets.player().remaining(Status::Poison), 0);
        assert!(a.state.pets.player().remaining(Status::Blind) > 0);
        assert_eq!(a.state.puppetmaster.player.stacks(7), 1);
    }
    #[test]
    fn puppetmaster_effects_optic_caps_do_not_refill_and_default_is_exact_r1() {
        let mut a = setup(&[2266, 2353]);
        let legacy = a.state.puppetmaster.effective_caps(75);
        let caps = effective_caps(&a.state, a.state.pets.player());
        assert!(caps.mp > legacy.mp);
        let mp = a.state.pets.player().mp();
        reconcile(&mut a.state);
        assert_eq!(a.state.pets.player().mp(), mp);
        let p = a.state.pets.player();
        a.state.puppetmaster_effects = fx::Field::default();
        let i = Incoming {
            source: None,
            action: 0,
            attack: fx::AttackKind::Unknown,
            event: 0,
            kind: DamageKind::Physical,
            amount: 100,
            area: false,
            retaliation: false,
        };
        assert_eq!(prepare_hit(&mut a.state, p, i).amount, 100);
        assert_eq!(effective_caps(&a.state, p), legacy);
    }
    #[test]
    fn puppetmaster_effects_travel_preserves_finite_pool_and_paid_recast() {
        let mut a = setup(&[2411]);
        a.state.puppetmaster_effects.player.shadows = 2;
        a.state.puppetmaster_effects.player.shadow_duration = 1900;
        a.state.puppetmaster_effects.player.replicator_clock = 1400;
        let hp = a.state.pets.player().hp();
        a.state.puppetmaster_effects.arrive();
        a.state.puppetmaster.arrive();
        a.state.pets.player_mut().arrive();
        let scene = pet_actions::scene(&a.state).0;
        validate_checkpoint(&a.checkpoint(), scene).unwrap();
        roundtrip(&mut a);
        let (s, pop) = pet_actions::scene(&a.state);
        let pos = a.state.player.position + Vec3::X;
        a.state.pets.player_mut().place(s, pop, pos, 0.);
        reconcile(&mut a.state);
        assert_eq!(a.state.puppetmaster_effects.player.shadows, 2);
        assert_eq!(a.state.puppetmaster_effects.player.shadow_duration, 1900);
        assert_eq!(a.state.puppetmaster_effects.player.replicator_clock, 1400);
        assert_eq!(a.state.pets.player().hp(), hp);
        validate_checkpoint(&a.checkpoint(), scene).unwrap();
    }
    #[test]
    fn puppetmaster_effects_schurzen_requires_post_absorption_lethal_context() {
        let mut a = setup(&[2350]);
        assert!(a.state.puppetmaster.player.maneuver(3, false));
        // PET Stoneskin deliberately caps actual pools at350. Use a wounded
        // automaton so a valid200-point pool covers a lethal-looking packet.
        let excess = a.state.pets.player().hp() - 200;
        assert_eq!(a.state.pets.player_mut().receive_damage(excess), excess);
        let hp = a.state.pets.player().hp();
        assert!(a
            .state
            .pets
            .player_mut()
            .apply_benefit(crate::pets::Benefit {
                spell: Some(crate::spellbook::Spell::Stoneskin),
                remaining: 300,
                pool: hp,
            }));
        let i = incoming(&a, DamageKind::Physical, hp);
        assert_eq!(hit(&mut a, i), 0);
        assert_eq!(a.state.puppetmaster.player.stacks(3), 1);
        assert_eq!(
            a.state
                .pets
                .player()
                .benefit(crate::spellbook::Spell::Stoneskin)
                .pool,
            0
        );
        let i = incoming(&a, DamageKind::Physical, hp);
        assert_eq!(hit(&mut a, i), hp - 1);
        assert_eq!(a.state.puppetmaster.player.stacks(3), 0);
    }
    #[test]
    fn puppetmaster_effects_optic_heatsink_threshold_is_applied_before_condenser() {
        let mut a = setup(&[2259, 2352, 2353]);
        assert!(a.state.puppetmaster.player.maneuver(5, false));
        a.state.puppetmaster.player.burdens[0] = 90;
        assert!(maneuver(&mut a.state, false, 0));
        assert_eq!(a.state.puppetmaster.player.burdens[0], 100);
        assert_eq!(a.state.puppetmaster.player.overload, 0);
        assert_eq!(a.state.puppetmaster.player.stacks(5), 1);
    }
    #[test]
    fn puppetmaster_effects_analyzer_retains_eight_interleaved_signatures() {
        let mut a = setup(&[2252]);
        for action in 1..=8 {
            let mut i = incoming(&a, DamageKind::Physical, 10);
            i.action = action;
            assert_eq!(hit(&mut a, i), 10);
        }
        assert_eq!(
            a.state
                .puppetmaster_effects
                .player
                .memory
                .iter()
                .flatten()
                .count(),
            8
        );
        roundtrip(&mut a);
        let mut i = incoming(&a, DamageKind::Physical, 100);
        i.action = 1;
        assert_eq!(hit(&mut a, i), 90);
        i.action = 9;
        assert_eq!(hit(&mut a, i), 100);
        assert_eq!(
            a.state
                .puppetmaster_effects
                .player
                .memory
                .iter()
                .flatten()
                .count(),
            8
        );
    }
    #[test]
    fn puppetmaster_effects_economizer_removes_dark_only_after_real_paid_action() {
        let mut a = setup(&[2354]);
        assert!(a.state.puppetmaster.player.maneuver(7, false));
        assert!(a.state.puppetmaster.player.maneuver(2, false));
        a.state.pets.player_mut().spend_mp(100);
        let before = a.state.pets.player().mp();
        let target = Target::Friendly(a.state.pets.player().recipient().unwrap());
        old::begin(&mut a.state, false, Action::Economizer, target).unwrap();
        let remaining = a.state.pets.player().pending().unwrap().remaining;
        for _ in 0..remaining {
            a.state.pets.player_mut().tick();
        }
        let q = a.state.pets.player_mut().take_ready_action().unwrap();
        let p = a.state.pets.player();
        assert!(old::impact(&mut a.state, false, p, q).unwrap());
        assert_eq!(a.state.pets.player().mp(), before + 50);
        assert_eq!(a.state.puppetmaster.player.stacks(7), 0);
        assert_eq!(a.state.puppetmaster.player.stacks(2), 1);
        assert!(a.state.puppetmaster_effects.player.augment.is_none());
    }
}

/// Private incoming-producer fixture: the future hostile PUP admission has no
/// attachment loadout yet, so this finite pool is installed explicitly for tests.
#[cfg(test)]
pub(super) fn fixture_hostile_shadow(a: &mut Authority) -> Recipient {
    a.state
        .puppetmaster_rewards
        .acquire_component(crate::puppetmaster_rewards::Component::Starter)
        .unwrap();
    a.state.puppetmaster_effects.adopt();
    let owner_round = a
        .state
        .practice
        .filter(|r| r.active())
        .expect("Hostile PUP fixture requires an actual active owner encounter");
    let owner = owner_round.opponent.npc_id();
    let level = crate::melee_skills::foe_level(owner_round);
    let (scene, pop) = pet_actions::scene(&a.state);
    let mut config = pup::State::default();
    config
        .configure(pup::Head::Valoredge, pup::Frame::Valoredge, 63, 15, false)
        .unwrap();
    let mut admission = crate::pets::Admission::called(
        Owner::Hostile(owner),
        pup::profile(pup::Head::Valoredge, pup::Frame::Valoredge),
        level,
        scene,
        pop,
    )
    .unwrap();
    let caps = config.effective_caps(level);
    admission.hp = caps.hp;
    admission.mp = caps.mp;
    assert!(a.state.pets.hostile_mut().admit(admission).unwrap());
    let pos = a.state.player.position + Vec3::X * 2.;
    assert!(a.state.pets.hostile_mut().place(scene, pop, pos, 0.));
    old::reconcile(&mut a.state);
    reconcile(&mut a.state);
    a.state.puppetmaster_effects.hostile.shadows = 1;
    a.state.puppetmaster_effects.hostile.shadow_duration = fx::EFFECT_DURATION;
    a.state.pets.hostile().recipient().unwrap()
}

#[cfg(test)]
mod incoming_producer_tests {
    use super::*;
    #[test]
    fn puppetmaster_effects_souleater_actual_shadow_hit_pays_no_hp_and_cannot_replay_pool() {
        let mut a = dark_knight_combat_tests::fixture();
        // This fixture starts quiet; establish its real named owner encounter.
        a.state.player.position = Vec3::new(0.8, 0., 0.);
        assert!(beastmaster_tests::send(
            &mut a,
            Command::SelectTarget(Some(0x01093199))
        ));
        assert!(beastmaster_tests::send(&mut a, Command::Engage));
        assert!(a
            .use_dark_knight_ability(crate::dark_knight::Ability::Souleater)
            .unwrap());
        let recipient = fixture_hostile_shadow(&mut a);
        let master = a.state.health.hp;
        let hp = a.state.pets.hostile().hp();
        assert_eq!(
            pet_defense::player_physical_impact_with_action(&mut a.state, recipient, 50, true, 1)
                .unwrap(),
            0
        );
        assert_eq!(a.state.health.hp, master);
        assert_eq!(a.state.pets.hostile().hp(), hp);
        assert_eq!(a.state.puppetmaster_effects.hostile.shadows, 0);
        let sacrifice = a
            .state
            .dark_knight
            .landed_sacrifice(a.state.career, master, 50);
        assert!(sacrifice.hp_cost > 0);
        let actual =
            pet_defense::player_physical_impact_with_action(&mut a.state, recipient, 50, true, 1)
                .unwrap();
        assert_eq!(actual, 50 + sacrifice.bonus_damage);
        assert_eq!(a.state.health.hp, master - sacrifice.hp_cost);
        assert_eq!(a.state.pets.hostile().hp(), hp - actual);
    }
}
