//! Optional PFD controller and actual pair/hit/TP/property consumers. Numerical
//! selections are authored in the separately versioned feedback catalog.
use super::puppetmaster_actions as old;
use super::*;
use crate::{
    pets::{Kind, Order, Owner, Recipient, Status, Target},
    puppetmaster::{self as pup, Action, Merits},
    puppetmaster_damage::{DamageFlavor, IncomingV2, PacketRole, PhysicalForm},
    puppetmaster_damage_catalog as damage_catalog,
    puppetmaster_effects::{AttackKind, DamageKind, Incoming},
    puppetmaster_feedback::{Actor, Channel, DamageOutcome, HitOutcome, Key, Receipt, WsToken},
    puppetmaster_feedback_catalog as catalog,
    skillchains::{Chain, Element},
    spellbook::Spell,
};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Decision {
    NativeSpell(crate::puppetmaster_toolkit::NativeSpell, Target),
    Timed(u16, Target),
    Legacy(Action, Target),
    WeaponSkill(u16, Target),
}
fn actor(s: &State, h: bool) -> Actor {
    if h {
        s.puppetmaster_feedback.hostile
    } else {
        s.puppetmaster_feedback.player
    }
}
fn actor_mut(s: &mut State, h: bool) -> &mut Actor {
    if h {
        &mut s.puppetmaster_feedback.hostile
    } else {
        &mut s.puppetmaster_feedback.player
    }
}
fn has_encounter(s: &State) -> bool {
    s.combat_rounds()
        .into_iter()
        .flatten()
        .any(|r| r.active() && r.enemy_hp > 0)
}
fn live(s: &State, target: Target) -> bool {
    match target {
        Target::Enemy(id) => s
            .round_for_actor(id)
            .is_some_and(|r| r.active() && r.enemy_hp > 0),
        Target::Friendly(Recipient::Player) => {
            (has_encounter(s) || s.puppetmaster_toolkit.adopted()) && s.health.hp > 0
        }
        Target::Friendly(Recipient::Companion(m)) => {
            (if s.puppetmaster_toolkit.adopted() {
                s.party_battle.actor(m).placed
            } else {
                has_encounter(s)
            }) && s.career.party().is_active(m)
                && s.party_battle.actor(m).hp > 0
        }
        Target::Friendly(r) => {
            if s.puppetmaster_toolkit.adopted() {
                s.pets.player().admits(r) && s.pets.player().placed()
                    || s.pets.hostile().admits(r) && s.pets.hostile().placed()
            } else {
                has_encounter(s) && (s.pets.player().admits(r) || s.pets.hostile().admits(r))
            }
        }
    }
}
pub(super) fn key(s: &mut State, target: Target) -> Result<Option<Key>, String> {
    if !s.puppetmaster_feedback.adopted() {
        return Ok(None);
    }
    let mut next = Box::new(s.clone());
    reconcile_in_place(&mut next)?;
    let key = if live(&next, target) {
        Some(next.pfd_allocate(target)?)
    } else {
        None
    };
    *s = *next;
    Ok(key)
}
pub(super) fn retire_target(s: &mut State, target: Target) -> Result<(), String> {
    let mut next = Box::new(s.clone());
    retire_target_in_place(&mut next, target)?;
    *s = *next;
    Ok(())
}
// The outer PFD retirement stages the whole cause-specific transition once;
// its dependent stores reuse that candidate instead of nesting State copies.
pub(super) fn retire_target_in_place(s: &mut State, target: Target) -> Result<(), String> {
    s.validate_pup_composites()?;
    puppetmaster_toolkit_actions::retire_target_in_place(s, target)?;
    if !s.puppetmaster_feedback.adopted() {
        return Ok(());
    }
    puppetmaster_circuits_actions::retire_target_in_place(s, target)?;
    puppetmaster_feedback_shared::retire_master_target(s, target);
    let Some(key) = s.pfd_key(target) else {
        return Ok(());
    };
    for h in [false, true] {
        let a = actor(s, h);
        if a.pending.is_some_and(|r| r.key == key) || a.channel.is_some_and(|r| r.key == key) {
            old::pet_mut(s, h).cancel_action();
            old::runtime_mut(s, h).pending = None;
            if h {
                s.puppetmaster_effects.hostile.augment = None;
                s.puppetmaster_effects.hostile.pending = None;
                s.puppetmaster_triggers.hostile.wind = None;
                s.puppetmaster_triggers.hostile.spikes = None;
            } else {
                s.puppetmaster_effects.player.augment = None;
                s.puppetmaster_effects.player.pending = None;
                s.puppetmaster_triggers.player.wind = None;
                s.puppetmaster_triggers.player.spikes = None;
            }
            let a = actor_mut(s, h);
            a.pending = None;
            a.channel = None;
        }
        let a = actor_mut(s, h);
        if a.attack_key == Some(key) {
            a.attack_key = None;
            a.attack_observed = 0;
            a.attack_feedback = [0; 4];
        }
        if a.defense_key == Some(key) {
            a.defense_key = None;
            a.defense_observed = 0;
            a.defense_feedback = [0; 4];
        }
    }
    s.pup_retire_key(key)?;

    Ok(())
}
pub(super) fn reconcile(s: &mut State) -> Result<(), String> {
    let mut next = Box::new(s.clone());
    reconcile_in_place(&mut next)?;
    *s = *next;
    Ok(())
}
// Callers which already own an unpublished full-state candidate may use this
// entry point without another portable-state copy.
pub(super) fn reconcile_in_place(s: &mut State) -> Result<(), String> {
    if !s.puppetmaster_feedback.adopted() {
        return Ok(());
    }
    // Arrival preserves the actor until actual retirement. Quiet adoption
    // must keep its zero header while still clearing a departed automaton.
    for h in [false, true] {
        if !old::compatible(s, h) {
            *actor_mut(s, h) = Actor::default();
        }
    }
    if s.puppetmaster_feedback.scene == 0
        && s.pfd_cells().iter().all(|c| c.key.is_none())
        && !old::compatible(s, false)
        && !old::compatible(s, true)
        && !has_encounter(s)
    {
        return Ok(());
    }
    let (scene, population) = pet_actions::scene(s);
    if s.puppetmaster_feedback.scene != 0
        && (s.puppetmaster_feedback.scene != scene
            || s.puppetmaster_feedback.population != population)
    {
        let targets: Vec<_> = s
            .pfd_cells()
            .iter()
            .filter_map(|c| c.key.map(|k| k.target))
            .collect();
        for t in targets {
            retire_target(s, t)?;
        }
        s.pup_arrive()?;
    }
    s.puppetmaster_feedback.scene = scene;
    s.puppetmaster_feedback.population = population;
    let retired: Vec<_> = s
        .pfd_cells()
        .iter()
        .filter_map(|c| c.key.filter(|k| !live(s, k.target)).map(|k| k.target))
        .collect();
    for t in retired {
        retire_target(s, t)?;
    }
    for h in [false, true] {
        if !old::compatible(s, h) {
            continue;
        }
        let p = old::pet(s, h);
        let assembly = old::assembly(s, h).assembly();
        actor_mut(s, h).bind(p, assembly);
        if actor(s, h).pending.is_some_and(|r| {
            p.pending().is_none_or(|q| {
                q.action != r.action
                    || q.target != r.key.target
                    || q.generation != r.generation
                    || q.paid_mp != r.mp
                    || q.paid_tp != r.tp
            })
        }) {
            actor_mut(s, h).pending = None;
        }
        if actor(s, h).channel.is_some_and(|r| {
            p.pending()
                .is_none_or(|q| q.action != r.action || q.target != r.key.target)
        }) {
            actor_mut(s, h).channel = None;
        }
    }

    Ok(())
}
pub(super) fn tick(s: &mut State) -> Result<(), String> {
    if !s.puppetmaster_feedback.adopted() {
        return Ok(());
    }
    // The actual frame owns its unpublished full-State candidate.
    reconcile_in_place(s)?;
    s.puppetmaster_feedback
        .expanded_mut(&mut s.mixed.feedback)
        .tick()?;
    for h in [false, true] {
        if !old::compatible(s, h) {
            continue;
        }
        let p = old::pet(s, h);
        let attack = p
            .target()
            .filter(|t| {
                p.placed()
                    && p.order() == Order::Attack
                    && live(s, *t)
                    && old::within(s, p, *t, 20.)
            })
            .and_then(|t| s.pfd_key(t));
        let a = actor_mut(s, h);
        if a.attack_key != attack {
            a.attack_key = attack;
            a.attack_observed = 0;
            a.attack_feedback = [0; 4];
        }
        if attack.is_some() {
            a.attack_observed = a.attack_observed.saturating_add(1).min(3600);
        }
        let defense = actor(s, h).defense_key.filter(|k| {
            s.pfd_cell(*k).is_some()
                && live(s, k.target)
                && p.placed()
                && old::within(s, p, k.target, 20.)
        });
        let a = actor_mut(s, h);
        if a.defense_key != defense {
            a.defense_key = defense;
            a.defense_observed = 0;
            a.defense_feedback = [0; 4];
        }
        if defense.is_some() {
            a.defense_observed = a.defense_observed.saturating_add(1).min(3600);
        }
    }
    s.puppetmaster_feedback
        .expanded(&s.mixed.feedback)
        .validate()
}
fn skill(s: &State, h: bool, index: usize) -> u16 {
    let p = old::pet(s, h);
    let a = old::assembly(s, h);
    if h {
        pup::skill_caps(a.head(), a.frame(), p.level())[index]
    } else {
        a.skill(index, p.level(), old::merits(s))
    }
}
/// The campaign cast API adds an accuracy-threshold adjustment. Enemy
/// catalog affinities use resistance signs; saved weakening effects use bonuses.
pub(super) fn target_threshold_adjustment(s: &State, target: Target, spell: Spell) -> i16 {
    let legacy = match target {
        Target::Friendly(Recipient::Player) => {
            let trial = if super::puppetmaster_trial_runtime_actions::running(s) {
                s.puppetmaster_trial_effects.resistance_adjustment(spell)
            } else {
                0
            };
            trial - i16::from(s.player_elemental_resistance(spell))
        }
        Target::Enemy(id) => {
            -crate::complete_magic::resistance_adjustment(
                s.real_magic.complete_effects(),
                id,
                spell,
            ) + i16::from(s.mixed.control.elemental_resistance_bonus(
                &s.battle_group.controls,
                id,
                spell,
            ))
        }
        Target::Friendly(r) if s.pets.player().admits(r) => {
            s.pet_effects.magic_resistance_bonus(s.pets.player(), spell)
        }
        Target::Friendly(r) if s.pets.hostile().admits(r) => s
            .pet_effects
            .magic_resistance_bonus(s.pets.hostile(), spell),
        _ => 0,
    };
    legacy + super::bard_enfeebling_actions::threshold_bonus(s, target, spell)
}
pub(super) fn spell_adjustment(s: &State, h: bool, spell: Spell, target: Target) -> i16 {
    let a = old::assembly(s, h);
    let p = old::pet(s, h);
    let cap = pup::skill_caps(a.head(), a.frame(), p.level())[2];
    ((i32::from(skill(s, h, 2)) - i32::from(cap)) / 5
        + i32::from(target_threshold_adjustment(s, target, spell))
        + if a.attachment(2348) {
            10 * i32::from(puppetmaster_effects_actions::optic(a))
        } else {
            0
        })
    .clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16
}
fn scanner(s: &State, h: bool, action: Action, target: Target) -> bool {
    let a = old::assembly(s, h);
    if !a.attachment(2244) || old::runtime(s, h).stacks(1) == 0 || action.friendly() {
        return true;
    }
    let Some(spell) = old::spell(action) else {
        return true;
    };
    let Some(level) = target_level(s, target) else {
        return false;
    };
    let threshold = (i32::from(crate::control_magic::resist_threshold(
        old::pet(s, h).level(),
        level,
    )) + i32::from(spell_adjustment(s, h, spell, target)))
    .clamp(0, 95);
    threshold >= 75
}
pub(super) fn target_level(s: &State, target: Target) -> Option<u8> {
    match target {
        Target::Enemy(id) => s
            .round_for_actor(id)
            .filter(|r| r.active())
            .map(crate::melee_skills::foe_level),
        Target::Friendly(Recipient::Player) if s.health.hp > 0 => {
            Some(crate::melee_skills::career_level(s.career))
        }
        Target::Friendly(Recipient::Companion(m)) if s.party_battle.actor(m).hp > 0 => {
            Some(s.party_battle.level())
        }
        Target::Friendly(r) if s.pets.player().admits(r) => Some(s.pets.player().level()),
        Target::Friendly(r) if s.pets.hostile().admits(r) => Some(s.pets.hostile().level()),
        _ => None,
    }
}
fn selected_spell(s: &State, h: bool) -> Option<(Action, Target)> {
    if let Some((action, target)) = old::choose_spell(s, h) {
        if !matches!(action, Action::Protect | Action::Shell | Action::Haste)
            && scanner(s, h, action, target)
        {
            return Some((action, target));
        }
    }
    let p = old::pet(s, h);
    let a = old::assembly(s, h);
    let r = old::runtime(s, h);
    if r.spell_clock > 0 || p.remaining(Status::Silence) > 0 {
        return None;
    }
    let target = p
        .target()
        .filter(|t| live(s, *t) && old::within(s, p, *t, 20.))?;
    let mut choices: Vec<_> = [
        Action::Fire,
        Action::Blizzard,
        Action::Aero,
        Action::Stone,
        Action::Thunder,
        Action::Water,
    ]
    .into_iter()
    .filter(|action| {
        old::eligible_action(
            a,
            *action,
            p.level(),
            if h { Merits::default() } else { old::merits(s) },
            h,
        ) && old::permitted_target(p, *action, target)
            && p.mp() >= puppetmaster_effects_actions::admission_mp(s, h, a, *action)
            && scanner(s, h, *action, target)
    })
    .collect();
    choices.sort_by_key(|a| {
        (
            std::cmp::Reverse(match a {
                Action::Fire => r.stacks(0),
                Action::Blizzard => r.stacks(1),
                Action::Aero => r.stacks(2),
                Action::Stone => r.stacks(3),
                Action::Thunder => r.stacks(4),
                Action::Water => r.stacks(5),
                _ => 0,
            }),
            *a as u16,
        )
    });
    choices.first().map(|a| (*a, target))
}
fn eligible_ws(s: &State, h: bool, action: u16) -> bool {
    let Some(w) = catalog::ws(action) else {
        return false;
    };
    let a = old::assembly(s, h);
    w.frames & (1 << (a.frame() as u8)) != 0
        && skill(s, h, usize::from(a.frame() == pup::Frame::Sharpshot)) >= w.skill
}
fn master(s: &State, h: bool) -> Option<Target> {
    if h {
        match old::pet(s, h).owner() {
            Some(Owner::Hostile(id)) => Some(Target::Enemy(id)),
            _ => None,
        }
    } else {
        Some(Target::Friendly(Recipient::Player))
    }
}
fn held(s: &State, h: bool, target: Target, action: u16) -> bool {
    if !old::assembly(s, h).attachment(2240) {
        return false;
    }
    let Some(master) = master(s, h) else {
        return false;
    };
    let source = s.pfd_key(master);
    let opening = s
        .pfd_key(target)
        .and_then(|key| s.pfd_cell(key))
        .filter(|c| {
            c.source == source
                && source.is_some()
                && matches!(c.previous, Some(WsToken::Master(_) | WsToken::Chain(_)))
                && c.close_remaining > 0
                && catalog::predict(c.properties, catalog::ws(action).unwrap().properties).is_some()
        });
    if let Some(c) = opening {
        return c.close_age < 180;
    }
    let tp = if h {
        enemy_tp::amount(s, master)
    } else {
        s.tactical.amount()
    };
    tp >= 900
}
pub(super) fn candidate(s: &State, h: bool) -> Option<Decision> {
    if !s.puppetmaster_feedback.adopted() || !old::compatible(s, h) {
        return None;
    }
    let p = old::pet(s, h);
    if !p.placed()
        || super::bard_sleep_actions::pet_blocked(s, p)
        || p.pending().is_some()
        || p.recovery() > 0
        || p.order() != Order::Attack
    {
        return None;
    }
    let a = old::assembly(s, h);
    let r = old::runtime(s, h);
    if s.puppetmaster_toolkit.adopted() {
        if let Some(intent) = puppetmaster_toolkit_actions::candidate(s, h) {
            return Some(Decision::NativeSpell(intent.spell, intent.target));
        }
    } else if let Some((action, target)) = selected_spell(s, h) {
        return Some(Decision::Legacy(action, target));
    }
    if s.puppetmaster_circuits.adopted() {
        if let Some(intent) = puppetmaster_circuits_actions::timed_candidate(s, h) {
            return Some(Decision::Timed(intent.action, intent.target));
        }
    }
    if r.attachment_clock == 0 && !s.puppetmaster_circuits.adopted() {
        for (id, action) in [(2238, Action::Strobe), (2263, Action::Flash)] {
            if a.attachment(id) {
                if let Some(t) = p.target().filter(|t| old::within(s, p, *t, 20.)) {
                    return Some(Decision::Legacy(action, t));
                }
            }
        }
        let own = Target::Friendly(p.recipient()?);
        let cap = old::effective_caps(s, p);
        if a.attachment(2267) && p.mp() < cap.mp / 3 && p.hp() > cap.hp / 2 {
            return Some(Decision::Legacy(Action::Converter, own));
        }
        if a.attachment(2354) && r.stacks(7) > 0 && p.mp() < cap.mp / 3 {
            return Some(Decision::Legacy(Action::Economizer, own));
        }
        if a.attachment(2250) && p.benefit(Spell::Stoneskin).spell.is_none() {
            return Some(Decision::Legacy(Action::Shield, own));
        }
        if a.attachment(2328)
            && r.stacks(6) > 0
            && [
                Status::Poison,
                Status::Blind,
                Status::Paralyze,
                Status::Silence,
            ]
            .into_iter()
            .any(|v| p.remaining(v) > 0)
        {
            return Some(Decision::Legacy(Action::Erase, own));
        }
    }
    let target = p.target().filter(|t| live(s, *t))?;
    if p.tp() >= 1000 {
        let opener = if a.attachment(2240) {
            master(s, h).and_then(|t| s.pfd_key(t)).and_then(|master| {
                s.pfd_key(target).and_then(|k| s.pfd_cell(k)).filter(|c| {
                    c.source == Some(master)
                        && c.close_remaining > 0
                        && matches!(c.previous, Some(WsToken::Master(_) | WsToken::Chain(_)))
                })
            })
        } else {
            None
        };
        let compatible = opener.is_some_and(|c| {
            catalog::WEAPON_SKILLS.iter().any(|w| {
                eligible_ws(s, h, w.action)
                    && catalog::predict(c.properties, w.properties).is_some()
            })
        });
        let action = catalog::WEAPON_SKILLS
            .iter()
            .filter(|w| {
                eligible_ws(s, h, w.action)
                    && (!compatible
                        || opener.is_some_and(|c| {
                            catalog::predict(c.properties, w.properties).is_some()
                        }))
                    && old::within(
                        s,
                        p,
                        target,
                        if a.frame() == pup::Frame::Sharpshot {
                            20.
                        } else {
                            2.5
                        },
                    )
            })
            .max_by_key(|w| {
                (
                    r.stacks(usize::from(w.element)),
                    w.skill,
                    std::cmp::Reverse(w.action),
                )
            })
            .map(|w| w.action);
        if let Some(action) = action {
            if !held(s, h, target, action) {
                return Some(Decision::WeaponSkill(action, target));
            }
        }
    }
    if a.frame() == pup::Frame::Sharpshot && r.ranged_clock == 0 && old::within(s, p, target, 20.) {
        return Some(Decision::Legacy(Action::Ranged, target));
    }
    old::within(s, p, target, 2.5).then_some(Decision::Legacy(Action::Melee, target))
}
pub(super) fn begin_ready_action(s: &mut State, h: bool) -> Result<bool, String> {
    if !s.puppetmaster_feedback.adopted() || !old::compatible(s, h) {
        return Ok(false);
    }
    let mut staged = s.clone();
    reconcile_in_place(&mut staged)?;
    let result = evaluate_ready(&mut staged, h)?;
    *s = staged;
    Ok(result)
}
fn evaluate_ready(s: &mut State, h: bool) -> Result<bool, String> {
    let p = old::pet(s, h);
    let native_idle = if p.order() != Order::Attack && s.puppetmaster_toolkit.adopted() {
        puppetmaster_toolkit_actions::candidate(s, h)
    } else {
        None
    };
    let idle_intent = if p.order() != Order::Attack && s.puppetmaster_circuits.adopted() {
        puppetmaster_circuits_actions::timed_candidate(s, h).filter(|i| {
            p.recipient()
                .is_some_and(|r| i.target == Target::Friendly(r))
        })
    } else {
        None
    };
    if !p.placed()
        || super::bard_sleep_actions::pet_blocked(s, p)
        || p.pending().is_some()
        || p.recovery() > 0
        || p.order() != Order::Attack && idle_intent.is_none() && native_idle.is_none()
        || actor(s, h).decision_clock > 0
    {
        return Ok(true);
    }
    if p.remaining(Status::Paralyze) > 0 && s.tactical.skills.roll(20) {
        return Ok(true);
    }
    let a = old::assembly(s, h);
    let ice = old::runtime(s, h).stacks(1);
    actor_mut(s, h).decision_clock = if a.attachment(2323) {
        (60 / (1 + ice)).max(15)
    } else {
        120
    };
    if a.attachment(2323) {
        for b in &mut old::runtime_mut(s, h).burdens {
            *b = b.saturating_add(1).min(1000);
        }
    }
    if let Some(intent) = native_idle {
        puppetmaster_toolkit_actions::begin_spell(s, h, intent.spell, intent.target)?;
        return Ok(true);
    }
    if let Some(intent) = idle_intent {
        puppetmaster_circuits_actions::begin_timed(s, h, intent.action, intent.target)?;
        return Ok(true);
    }
    // Allocate before either triggered attachment can consume its maneuver.
    let own = p
        .recipient()
        .map(Target::Friendly)
        .ok_or("PFD source retired")?;
    if key(s, own)?.is_none() {
        return Ok(true);
    }
    if let Some(master) = master(s, h) {
        key(s, master)?;
    }
    // New triggered channels keep their own receipts, but are also lifetime-bound.
    if puppetmaster_effects_actions::begin_ready_action(s, h)? {
        let q = old::pet(s, h)
            .pending()
            .ok_or("PFD trigger missing PET channel")?;
        let Some(k) = key(s, q.target)? else {
            return Err("PFD trigger target retired".into());
        };
        actor_mut(s, h).channel = Some(Channel {
            action: q.action,
            key: k,
        });
        return Ok(true);
    }
    if let Some(choice) = candidate(s, h) {
        match choice {
            Decision::NativeSpell(spell, target) => {
                puppetmaster_toolkit_actions::begin_spell(s, h, spell, target)?;
            }
            Decision::Timed(action, target) => {
                puppetmaster_circuits_actions::begin_timed(s, h, action, target)?;
            }
            Decision::Legacy(a, t) => {
                begin_legacy_bound(s, h, a, t)?;
            }
            Decision::WeaponSkill(a, t) => {
                begin_ws(s, h, a, t)?;
            }
        }
    }
    Ok(true)
}
pub(super) fn begin_legacy_bound(
    s: &mut State,
    h: bool,
    action: Action,
    target: Target,
) -> Result<bool, String> {
    if s.bard_sleep_available && super::bard_sleep_actions::pet_blocked(s, old::pet(s, h)) {
        return Ok(false);
    }
    if !s.puppetmaster_feedback.adopted() {
        return Ok(false);
    }
    if s.puppetmaster_toolkit.adopted() && action.spell() {
        return match puppetmaster_toolkit_actions::legacy_spell(action) {
            Some(spell) => puppetmaster_toolkit_actions::begin_spell(s, h, spell, target),
            None => Ok(false),
        };
    }
    if s.puppetmaster_circuits.adopted() {
        if action.spell() {
            return puppetmaster_circuits_actions::begin_spell(s, h, action, target);
        }
        if matches!(action as u16, 460..=465) {
            return puppetmaster_circuits_actions::begin_timed(s, h, action as u16, target);
        }
    }
    if catalog::ws(action as u16).is_some() {
        return begin_ws(s, h, action as u16, target);
    }
    if matches!(action, Action::Protect | Action::Shell | Action::Haste)
        || !scanner(s, h, action, target)
    {
        return Ok(false);
    }
    let mut n = s.clone();
    let Some(k) = key(&mut n, target)? else {
        return Ok(false);
    };
    old::begin_legacy(&mut n, h, action, target)?;
    if old::pet(&n, h)
        .pending()
        .is_none_or(|q| q.action != action as u16 || q.target != target)
    {
        return Ok(false);
    }
    actor_mut(&mut n, h).channel = Some(Channel {
        action: action as u16,
        key: k,
    });
    *s = n;
    Ok(true)
}
fn begin_ws(s: &mut State, h: bool, action: u16, target: Target) -> Result<bool, String> {
    if !eligible_ws(s, h, action) {
        return Ok(false);
    }
    let mut n = s.clone();
    let Some(k) = key(&mut n, target)? else {
        return Ok(false);
    };
    let p = old::pet(&n, h);
    let Some(source) = p.recipient().map(Target::Friendly) else {
        return Ok(false);
    };
    if key(&mut n, source)?.is_none() {
        return Ok(false);
    }
    let config = old::assembly(&n, h);
    let row = catalog::ws(action).unwrap();
    if p.tp() < 1000
        || !old::permitted_target(p, Action::Melee, target)
        || !old::within(
            &n,
            p,
            target,
            if config.frame() == pup::Frame::Sharpshot {
                20.
            } else {
                2.5
            },
        )
    {
        return Ok(false);
    }
    let tp = p.tp();
    if !old::pet_mut(&mut n, h).begin_action(action, target, row.windup, row.recovery, 0, tp) {
        return Ok(false);
    }
    let fire = if config.attachment(2409) {
        puppetmaster_effects_actions::consume(old::runtime_mut(&mut n, h), 0, 3)
    } else {
        0
    };
    actor_mut(&mut n, h).pending = Some(Receipt {
        action,
        key: k,
        generation: p.generation(),
        scene: p.scene(),
        population: p.population(),
        assembly: config.assembly(),
        mp: 0,
        tp,
        fire,
        optic: puppetmaster_effects_actions::optic(config) as u8,
    });
    *s = n;
    Ok(true)
}

fn automaton(s: &State, target: Target) -> Option<bool> {
    match target {
        Target::Friendly(r) if s.pets.player().admits(r) && old::compatible(s, false) => {
            Some(false)
        }
        Target::Friendly(r) if s.pets.hostile().admits(r) && old::compatible(s, true) => Some(true),
        _ => None,
    }
}
pub(super) fn preview_pair(
    s: &State,
    source: Target,
    target: Target,
    attack: AttackKind,
    mut attacker: crate::physical::Fighter,
    mut defender: crate::physical::Fighter,
) -> (crate::physical::Fighter, crate::physical::Fighter) {
    if !s.puppetmaster_feedback.adopted() {
        return (attacker, defender);
    }
    let source_key = s.pfd_key(source);
    let target_key = s.pfd_key(target);
    if let Some(h) = automaton(s, source) {
        let config = old::assembly(s, h);
        let r = old::runtime(s, h);
        let optic = puppetmaster_effects_actions::optic(config);
        let a = actor(s, h);
        if config.attachment(2256) && a.attack_key == target_key && target_key.is_some() {
            attacker.accuracy = attacker
                .accuracy
                .saturating_add((a.attack_observed / 120).min(10 * (1 + r.stacks(4)) * optic));
        }
        if matches!(
            attack,
            AttackKind::Melee | AttackKind::Ranged | AttackKind::Special
        ) && defender.level > attacker.level
        {
            let diff = u16::from(defender.level - attacker.level);
            if config.attachment(2322) {
                attacker.attack = old::percent(
                    attacker.attack,
                    100 + (diff * (2 + r.stacks(0)) * optic).min(25),
                );
            }
            if config.attachment(2326) {
                attacker.accuracy = old::percent(
                    attacker.accuracy,
                    100 + (diff * (2 + r.stacks(4)) * optic).min(25),
                );
            }
        }
    }
    if let Some(h) = automaton(s, target) {
        let a = actor(s, h);
        let config = old::assembly(s, h);
        if config.attachment(2248) && a.defense_key == source_key && source_key.is_some() {
            defender.evasion = defender
                .evasion
                .saturating_add((a.defense_observed / 120).min(
                    10 * (1 + old::runtime(s, h).stacks(2))
                        * puppetmaster_effects_actions::optic(config),
                ));
        }
    }
    (attacker, defender)
}
pub(super) fn modify_pair(
    s: &mut State,
    source: Target,
    target: Target,
    attack: AttackKind,
    attacker: crate::physical::Fighter,
    defender: crate::physical::Fighter,
) -> Result<(crate::physical::Fighter, crate::physical::Fighter), String> {
    if !s.puppetmaster_feedback.adopted() {
        return Ok((attacker, defender));
    }
    let source_key = key(s, source)?;
    let target_key = key(s, target)?;
    if let Some(h) = automaton(s, source) {
        // This actual paid physical attempt supplies its own target identity.
        // Elapsed observation still requires deployed selection in tick().
        let a = actor_mut(s, h);
        if a.attack_key != target_key {
            a.attack_key = target_key;
            a.attack_observed = 0;
            a.attack_feedback = [0; 4];
        }
    }
    if let Some(h) = automaton(s, target) {
        let a = actor_mut(s, h);
        if a.defense_key != source_key {
            a.defense_key = source_key;
            a.defense_observed = 0;
            a.defense_feedback = [0; 4];
        }
    }
    Ok(preview_pair(s, source, target, attack, attacker, defender))
}
pub(super) fn record_hit(
    s: &mut State,
    source: Target,
    target: Target,
    outcome: HitOutcome,
) -> Result<(), String> {
    if !s.puppetmaster_feedback.adopted() {
        return Ok(());
    }
    let target_key = s.pfd_key(target);
    let source_key = s.pfd_key(source);
    let index = match outcome {
        HitOutcome::Miss => 0,
        HitOutcome::Defended => 1,
        HitOutcome::Absorbed => 2,
        HitOutcome::Positive => 3,
    };
    if let Some(h) = automaton(s, source) {
        let a = actor_mut(s, h);
        if a.attack_key == target_key && target_key.is_some() {
            a.attack_feedback[index] = a.attack_feedback[index].saturating_add(1);
        }
    }
    if let Some(h) = automaton(s, target) {
        let a = actor_mut(s, h);
        if a.defense_key != source_key {
            a.defense_key = source_key;
            a.defense_observed = 0;
            a.defense_feedback = [0; 4];
        }
        if source_key.is_some() {
            a.defense_feedback[index] = a.defense_feedback[index].saturating_add(1);
        }
    }
    Ok(())
}
pub(super) fn grant_outgoing_tp(s: &mut State, p: crate::pets::State, base: u16) -> u16 {
    let h = matches!(p.owner(), Some(Owner::Hostile(_)));
    if !old::pet(s, h).admits(p.recipient().unwrap_or(Recipient::Player)) {
        return 0;
    }
    let config = old::assembly(s, h);
    let bonus = if s.puppetmaster_feedback.adopted() && config.attachment(2240) {
        [5, 10, 15, 20][usize::from(old::runtime(s, h).stacks(0).min(3))]
            * puppetmaster_effects_actions::optic(config)
    } else {
        0
    };
    let gain = old::percent(base, 100 + bonus);
    let before = old::pet(s, h).tp();
    old::pet_mut(s, h).grant_tp(gain);
    old::pet(s, h).tp() - before
}
pub(super) fn burst(s: &State, key: Key, spell: Spell) -> Option<(Chain, u16)> {
    if !s.puppetmaster_feedback.adopted() {
        return None;
    }
    let cell = s.pfd_cell(key)?;
    let chain = cell
        .burst
        .filter(|_| cell.burst_remaining > 0 && live(s, key.target))?;
    let e = match spell {
        Spell::Drain | Spell::Aspir | Spell::Bio | Spell::BioII | Spell::BioIII => {
            Element::Darkness
        }
        _ => crate::skillchains::spell_element(spell)?,
    };
    let bit = match e {
        Element::Fire => 0,
        Element::Ice => 1,
        Element::Wind => 2,
        Element::Earth => 3,
        Element::Lightning => 4,
        Element::Water => 5,
        Element::Light => 6,
        Element::Darkness => 7,
    };
    // Two steps make the first skillchain. (A chain Light or Darkness ends
    // has forgotten its steps: it counts as one.)
    let links = cell.steps.saturating_sub(1);
    (catalog::elements(chain) & (1 << bit) != 0).then(|| {
        let percent = puppetmaster_feedback_shared::burst_percent(s, key.target, spell, links);
        (chain, percent)
    })
}
pub(super) fn landed_ws(
    s: &mut State,
    source: Key,
    target: Key,
    token: WsToken,
    actual: u16,
    event: u64,
) -> Result<Option<Chain>, String> {
    if token == WsToken::Master(crate::weapon_skills::Id::PupStringingPummel)
        && !s.puppetmaster_stringing.window_authorized()
    {
        return Err("Stringing Pummel requires its independent earned receipt".into());
    }
    if !s.puppetmaster_feedback.adopted() || !live(s, target.target) || event == 0 {
        return Ok(None);
    }
    let Some(cell) = s.pfd_cell(target) else {
        return Ok(None);
    };
    if cell.last_event == event && cell.source == Some(source) {
        return Ok(None);
    }
    let properties = match token {
        WsToken::Master(id) if s.puppetmaster_toolkit.adopted() => {
            crate::puppetmaster_toolkit_master::native_row(id)
                .map_or_else(|| catalog::properties(token), |row| Ok(row.properties))?
        }
        _ => catalog::properties(token)?,
    };
    let predicted = if cell.close_age >= 180 && cell.close_remaining > 0 && cell.steps < 8 {
        catalog::predict(cell.properties, properties)
    } else {
        None
    };
    let (previous, properties, steps, remaining, burst) = if let Some(chain) = predicted {
        let steps = cell.steps.saturating_add(1).min(8);
        let terminal = matches!(chain, Chain::Light | Chain::Darkness);
        (
            WsToken::Chain(chain),
            catalog::properties(WsToken::Chain(chain))?,
            steps,
            if terminal {
                0
            } else {
                600u16.saturating_sub(60 * (u16::from(steps) - 1)).max(180)
            },
            Some(chain),
        )
    } else {
        (token, properties, 1, 600, None)
    };
    let window = s.session_rules.burst_ticks();
    s.pfd_update(target, |c| {
        c.previous = Some(previous);
        c.properties = properties;
        c.close_age = 0;
        c.close_remaining = remaining;
        c.steps = steps;
        c.last_event = event;
        c.source = Some(source);
        if let Some(chain) = burst {
            c.burst = Some(chain);
            c.burst_remaining = window;
        }
        Ok(())
    })?;
    if let Some(chain) = burst {
        s.puppetmaster_feedback.discovered |= 1 << (chain as u8 - 1);
        s.skillchains.note_discovery(chain);
        if actual > 0 {
            chain_damage(s, source, target, chain, actual)?;
        }
    }
    Ok(burst)
}
fn magical_amount(s: &State, source: Target, target: Target, spell: Spell, raw: u16) -> u16 {
    let caster = target_level(s, source).unwrap_or(1);
    let level = target_level(s, target).unwrap_or(1);
    let id = match target {
        Target::Enemy(id) => id,
        Target::Friendly(r) if s.pets.hostile().admits(r) => match s.pets.hostile().owner() {
            Some(Owner::Hostile(id)) => id,
            _ => 0,
        },
        _ => 0,
    };
    let adjustment = target_threshold_adjustment(s, target, spell);
    let divisor = crate::campaign_magic::resistance_divisor_with_adjustment(
        s.clock.ticks(),
        spell,
        id,
        caster,
        level,
        adjustment,
    );
    if divisor == 0 {
        0
    } else {
        raw / u16::from(divisor)
    }
}
fn chain_damage(
    s: &mut State,
    source: Key,
    target: Key,
    chain: Chain,
    closing: u16,
) -> Result<(), String> {
    let elements = catalog::elements(chain);
    let spells = [
        Spell::Fire,
        Spell::Blizzard,
        Spell::Aero,
        Spell::Stone,
        Spell::Thunder,
        Spell::Water,
        Spell::Banish,
        Spell::Bio,
    ];
    let raw = old::percent(closing, catalog::chain_percent(chain));
    let (amount, flavor) = spells
        .into_iter()
        .enumerate()
        .filter(|(index, _)| elements & (1 << index) != 0)
        .map(|(_, spell)| {
            (
                magical_amount(s, source.target, target.target, spell, raw),
                damage_catalog::spell(spell),
            )
        })
        .max_by_key(|(amount, _)| *amount)
        .unwrap_or((0, DamageFlavor::Unknown));
    packet_v2(
        s,
        source.target,
        target.target,
        amount,
        true,
        0,
        AttackKind::Unknown,
        false,
        false,
        flavor,
        PacketRole::Skillchain,
    )?;
    Ok(())
}
#[allow(clippy::too_many_arguments)]
pub(super) fn packet(
    s: &mut State,
    source: Target,
    target: Target,
    amount: u16,
    magical: bool,
    action: u16,
    attack: AttackKind,
    retaliation: bool,
    grant_target_tp: bool,
) -> Result<DamageOutcome, String> {
    packet_v2(
        s,
        source,
        target,
        amount,
        magical,
        action,
        attack,
        retaliation,
        grant_target_tp,
        DamageFlavor::Unknown,
        PacketRole::Primary,
    )
}
#[allow(clippy::too_many_arguments)]
pub(super) fn packet_v2(
    s: &mut State,
    source: Target,
    target: Target,
    amount: u16,
    magical: bool,
    action: u16,
    attack: AttackKind,
    retaliation: bool,
    grant_target_tp: bool,
    flavor: DamageFlavor,
    role: PacketRole,
) -> Result<DamageOutcome, String> {
    packet_v2_area(
        s,
        source,
        target,
        amount,
        magical,
        action,
        attack,
        retaliation,
        grant_target_tp,
        flavor,
        role,
        false,
    )
}
#[allow(clippy::too_many_arguments)]
pub(super) fn packet_v2_area(
    s: &mut State,
    source: Target,
    target: Target,
    amount: u16,
    magical: bool,
    action: u16,
    attack: AttackKind,
    retaliation: bool,
    grant_target_tp: bool,
    flavor: DamageFlavor,
    role: PacketRole,
    area: bool,
) -> Result<DamageOutcome, String> {
    let source_pet = match source {
        Target::Friendly(r) if s.pets.player().admits(r) => Some(s.pets.player()),
        Target::Friendly(r) if s.pets.hostile().admits(r) => Some(s.pets.hostile()),
        _ => None,
    };
    let amount = if !magical && !retaliation {
        source_pet.map_or(amount, |p| {
            old::percent(amount, p.outgoing_physical_percent())
        })
    } else {
        amount
    };
    let result = match target {
        Target::Enemy(id) => {
            let Some(mut r) = s.round_for_actor(id).filter(|r| r.active()) else {
                return Ok(DamageOutcome {
                    actual: 0,
                    intercepted: true,
                    absorbed: 0,
                });
            };
            let amount = if magical && s.maat_opponent(id) {
                s.maat.magic_damage(amount)
            } else {
                amount
            };
            let actual = if magical {
                r.support_magic_damage(amount)
            } else {
                r.support_damage(amount)
            };
            store_control_round(s, r)?;
            if actual > 0 {
                if let Some(h) = automaton(s, source) {
                    if !h {
                        let config = old::assembly(s, h);
                        let stealth = if config.attachment(2260) { 75 } else { 100 };
                        let smoke = if !s.puppetmaster_damage.adopted()
                            && config.attachment(2329)
                            && config.frame() == pup::Frame::Sharpshot
                        {
                            75
                        } else {
                            100
                        };
                        pet_hate!(s).enmity_damage(
                            id,
                            old::percent(old::percent(actual, stealth), smoke),
                        )?;
                    }
                }
                hurt_control_target(s, id, true);
                if grant_target_tp {
                    record_dark_enemy_tp(s, id, 45);
                }
            }
            DamageOutcome {
                actual,
                intercepted: false,
                absorbed: amount.saturating_sub(actual),
            }
        }
        Target::Friendly(r) if s.pets.player().admits(r) || s.pets.hostile().admits(r) => {
            let p = if s.pets.player().admits(r) {
                s.pets.player()
            } else {
                s.pets.hostile()
            };
            let amount = old::incoming_damage(
                s,
                p,
                if magical {
                    p.magical_damage(amount)
                } else {
                    old::percent(amount, p.incoming_physical_percent())
                },
                magical,
            );
            let n = pet_actions::apply_pet_damage_outcome_v2(
                s,
                p,
                IncomingV2 {
                    base: Incoming {
                        source: Some(source),
                        action,
                        attack,
                        event: s.clock.ticks().saturating_add(1),
                        kind: if magical {
                            DamageKind::Magical
                        } else {
                            DamageKind::Physical
                        },
                        amount,
                        area,
                        retaliation,
                    },
                    flavor,
                    role,
                },
            )?;
            if n.actual > 0
                && p.owner().is_some_and(|v| matches!(v, Owner::Hostile(_)))
                && s.pets.hostile().alive()
            {
                if let Target::Friendly(source) = source {
                    s.pets.hostile_mut().enmity_recipient(
                        source,
                        n.actual.saturating_mul(2),
                        n.actual.saturating_mul(6),
                    )?;
                }
            }
            n
        }
        Target::Friendly(Recipient::Player) => {
            let amount = if magical {
                paladin_actions::magic_damage(s, 0, s.real_magic.effects.magical(0, amount))
            } else {
                s.gear_taken(
                    s.paladin.incoming_physical(amount),
                    crate::gear_mods::Mod::PhysicalTaken,
                )
            };
            if !magical && !retaliation {
                if let Some(p) = source_pet {
                    if pet_defense::avoid_contact(s, p, Recipient::Player, amount)? {
                        return Ok(DamageOutcome {
                            actual: 0,
                            intercepted: true,
                            absorbed: 0,
                        });
                    }
                }
            }
            let actual = hurt_player(s, amount);
            if !magical && !retaliation {
                if let Some(p) = source_pet {
                    if grant_target_tp {
                        samurai_normal_tp(
                            (store_tp_bonus(s), &mut s.tactical),
                            s.samurai,
                            false,
                            actual,
                            p.profile()?.cycle,
                            0,
                        );
                    }
                    pet_defense::physical_reactions(s, p, Recipient::Player, actual)?;
                }
            }
            sync_player_hp(s);
            DamageOutcome {
                actual,
                intercepted: false,
                absorbed: amount.saturating_sub(actual),
            }
        }
        Target::Friendly(Recipient::Companion(m)) => {
            let amount = if magical {
                paladin_actions::magic_damage(
                    s,
                    m as u8,
                    s.real_magic.effects.magical(m as u8, amount),
                )
            } else {
                amount
            };
            let actual = if !magical && !retaliation {
                let amount = complete_spells::mitigate(s, m as u8, amount);
                let amount = summoner_incoming(&mut s.summoner_wards, m as u8, amount);
                let prior_tp = s.party_battle.actor(m).tp;
                let event = s
                    .party_battle
                    .hurt_physical(m, amount, s.tactical.skills.enabled());
                let actual = match event {
                    crate::party_battle::Event::Hurt(_, n) => n,
                    _ => 0,
                };
                s.battle
                    .push(s.clock.ticks(), crate::battle::Kind::CompanionAction(event));
                if !grant_target_tp {
                    let gained = s.party_battle.actor(m).tp.saturating_sub(prior_tp);
                    s.party_battle.withdraw_tp(m, gained);
                }
                if actual > 0 {
                    wake_enemy_magic_target(s, m as u8);
                }
                if let Some(p) = source_pet {
                    pet_defense::physical_reactions(s, p, Recipient::Companion(m), actual)?;
                }
                actual
            } else {
                hurt_companion(s, m, amount)
            };
            DamageOutcome {
                actual,
                intercepted: false,
                absorbed: amount.saturating_sub(actual),
            }
        }
        _ => DamageOutcome {
            actual: 0,
            intercepted: true,
            absorbed: 0,
        },
    };
    if !magical
        && !retaliation
        && matches!(attack, AttackKind::Melee | AttackKind::Ranged)
        && !matches!(
            target,
            Target::Friendly(Recipient::PlayerPet { .. } | Recipient::HostilePet { .. })
        )
    {
        record_hit(
            s,
            source,
            target,
            if result.intercepted {
                HitOutcome::Defended
            } else if result.actual == 0 {
                HitOutcome::Absorbed
            } else {
                HitOutcome::Positive
            },
        )?;
    }
    Ok(result)
}
fn fighter(s: &State, target: Target) -> Option<crate::physical::Fighter> {
    match target {
        Target::Enemy(id) => s
            .round_for_actor(id)
            .filter(|r| r.active())
            .map(|r| crate::physical::enemy(s, r)),
        Target::Friendly(Recipient::Player) => Some(crate::physical::player(s)),
        Target::Friendly(Recipient::Companion(m)) => Some(crate::physical::companion(s, m)),
        Target::Friendly(r) if s.pets.player().admits(r) => {
            pet_actions::fighter_with_effects(s, s.pets.player()).ok()
        }
        Target::Friendly(r) if s.pets.hostile().admits(r) => {
            pet_actions::fighter_with_effects(s, s.pets.hostile()).ok()
        }
        _ => None,
    }
}
pub(super) fn source_fighter(
    s: &State,
    h: bool,
    ranged: bool,
) -> Result<crate::physical::Fighter, String> {
    let p = old::pet(s, h);
    let mut f = if ranged {
        pet_actions::fighter_without_smoke_accuracy(s, p)?
    } else {
        pet_actions::fighter_with_effects(s, p)?
    };
    if ranged {
        let config = old::assembly(s, h);
        let melee = skill(s, h, 0);
        let ranged = skill(s, h, 1);
        let div = if p.remaining(Status::Blind) > 0 { 2 } else { 1 };
        f.accuracy = f
            .accuracy
            .saturating_sub(crate::physical::skill_accuracy(melee) / div)
            .saturating_add(crate::physical::skill_accuracy(ranged) / div);
        f.damage = f
            .damage
            .saturating_sub(melee / 12)
            .saturating_add(ranged / 12);
        if config.attachment(2247) {
            f.accuracy = f.accuracy.saturating_add(
                10 * (1 + old::runtime(s, h).stacks(2))
                    * puppetmaster_effects_actions::optic(config),
            );
        }
        if config.attachment(2324) {
            f.accuracy = f.accuracy.saturating_sub(10);
        }
        f.accuracy = puppetmaster_damage_actions::smoke_accuracy(s, p, f.accuracy);
    }
    Ok(f)
}
pub(super) fn settle(s: &mut State, target: Target) -> Result<(), String> {
    if let Target::Enemy(id) = target {
        if let Some(round) = s.round_for_actor(id) {
            if round.outcome == crate::practice::Outcome::Won
                && s.practice.is_some_and(|r| r.opponent == round.opponent)
            {
                award_victory(s)?;
            } else {
                award_control_secondary(s, round)?;
            }
        }
    }
    pet_actions::settle_lifecycle(s)
}

fn log_hit(s: &mut State, source: Recipient, target: Target, actual: u16) {
    s.battle.push(
        s.clock.ticks(),
        crate::battle::Kind::PetHit {
            pet: source,
            target,
            amount: actual,
            outgoing: true,
        },
    );
}
fn clear_old_payment(s: &mut State, h: bool) {
    old::runtime_mut(s, h).pending = None;
    if h {
        s.puppetmaster_effects.hostile.augment = None;
    } else {
        s.puppetmaster_effects.player.augment = None;
    }
}
fn physical_roll(
    s: &mut State,
    h: bool,
    p: crate::pets::State,
    target: Target,
    ranged: bool,
) -> Result<Option<u16>, String> {
    physical_roll_with_defense_ignore(s, h, p, target, ranged, 0)
}
fn physical_roll_with_defense_ignore(
    s: &mut State,
    h: bool,
    p: crate::pets::State,
    target: Target,
    ranged: bool,
    defense_ignore: u16,
) -> Result<Option<u16>, String> {
    let Some(recipient) = p.recipient() else {
        return Ok(None);
    };
    let source = Target::Friendly(recipient);
    let Some(defender) = fighter(s, target) else {
        return Ok(None);
    };
    let attacker = source_fighter(s, h, ranged)?;
    let (attacker, mut defender) = modify_pair(
        s,
        source,
        target,
        if ranged {
            AttackKind::Ranged
        } else {
            AttackKind::Melee
        },
        attacker,
        defender,
    )?;
    defender.defense =
        (u32::from(defender.defense) * u32::from(100 - defense_ignore.min(100)) / 100) as u16;
    if defender.immune {
        record_hit(s, source, target, HitOutcome::Defended)?;
        log_hit(s, recipient, target, 0);
        return Ok(None);
    }
    let chance = crate::melee_skills::hit_rate(
        attacker.accuracy,
        defender.evasion,
        attacker.level,
        defender.level,
    );
    if !puppetmaster_damage_actions::roll_accuracy(s, source, target, chance) {
        record_hit(s, source, target, HitOutcome::Miss)?;
        log_hit(s, recipient, target, 0);
        return Ok(None);
    }
    let profile = match target {
        Target::Friendly(r) => pet_defense::defense_profile(s, p, r),
        _ => Default::default(),
    };
    let outcome =
        crate::physical::resolve_defended(attacker, defender, profile, &mut s.tactical.skills);
    if let Target::Friendly(r) = target {
        pet_defense::defense_contact(s, p, r, outcome)?;
    }
    if outcome.defense.is_some() && outcome.damage == 0 {
        record_hit(s, source, target, HitOutcome::Defended)?;
        log_hit(s, recipient, target, 0);
        return Ok(None);
    }
    Ok(Some(outcome.damage))
}
fn normal_impact(
    s: &mut State,
    h: bool,
    p: crate::pets::State,
    q: crate::pets::Pending,
) -> Result<(), String> {
    let Some(action) = Action::decode(q.action) else {
        return Ok(());
    };
    let paid = old::runtime(s, h).pending;
    let config = old::assembly(s, h);
    clear_old_payment(s, h);
    let Some(paid) = paid else {
        return Ok(());
    };
    if paid.action != action
        || paid.generation != p.generation()
        || paid.scene != p.scene()
        || paid.population != p.population()
        || paid.assembly != config.assembly()
        || paid.target != q.target
        || paid.mp != q.paid_mp
        || paid.tp != q.paid_tp
        || q.paid_mp != 0
        || q.paid_tp != 0
        || !old::within(s, p, q.target, action.range())
    {
        return Ok(());
    }
    let Some(recipient) = p.recipient() else {
        return Ok(());
    };
    let source = Target::Friendly(recipient);
    let coiler = action == Action::Melee
        && config.attachment(2413)
        && s.tactical.skills.roll(
            ([3, 10, 20, 30][usize::from(old::runtime(s, h).stacks(4).min(3))]
                * puppetmaster_effects_actions::optic(config))
            .min(60) as u8,
        );
    for _ in 0..if coiler { 2 } else { 1 } {
        if !old::pet(s, h).admits(recipient) || !live(s, q.target) {
            break;
        }
        let attack = if action == Action::Ranged {
            AttackKind::Ranged
        } else {
            AttackKind::Melee
        };
        let Some(raw) = physical_roll(s, h, p, q.target, action == Action::Ranged)? else {
            continue;
        };
        let outcome = packet_v2(
            s,
            source,
            q.target,
            raw,
            false,
            q.action,
            attack,
            false,
            true,
            if action == Action::Ranged {
                DamageFlavor::Physical(PhysicalForm::Piercing)
            } else {
                damage_catalog::pup_melee(config.frame())
            },
            PacketRole::Primary,
        )?;

        if !outcome.intercepted {
            grant_outgoing_tp(s, p, 100);
        }
        log_hit(s, recipient, q.target, outcome.actual);
        if config.attachment(2255)
            && action == Action::Melee
            && outcome.actual > 0
            && old::pet(s, h).alive()
            && live(s, q.target)
        {
            if s.puppetmaster_damage.adopted() {
                puppetmaster_damage_actions::volt(s, h, p, q.target)?;
            } else {
                let amount = 3 + 3 * old::runtime(s, h).stacks(4);
                packet(
                    s,
                    source,
                    q.target,
                    amount,
                    true,
                    2255,
                    AttackKind::Unknown,
                    false,
                    true,
                )?;
            }
        }
    }
    if !h && old::within(s, p, q.target, action.range()) && s.tactical.skills.roll(35) {
        s.puppetmaster
            .award_skill(usize::from(action == Action::Ranged), p.level());
    }
    settle(s, q.target)
}
pub(super) fn impact(
    s: &mut State,
    h: bool,
    p: crate::pets::State,
    q: crate::pets::Pending,
) -> Result<bool, String> {
    if puppetmaster_toolkit_actions::owns_action(q.action) {
        return Ok(false);
    }
    if !s.puppetmaster_feedback.adopted() || !old::compatible(s, h) {
        return Ok(false);
    }
    // Trigger proofs belong to PAE/PAX. PFD may hold a lifetime pin when
    // its controller admitted the trigger, but direct admission needs no pin.
    if matches!(
        q.action,
        crate::puppetmaster_effects::REPLICATOR | crate::puppetmaster_triggers::REACTIVE_SHIELD
    ) {
        if actor(s, h)
            .channel
            .is_some_and(|channel| channel.action == q.action && channel.key.target == q.target)
        {
            actor_mut(s, h).channel = None;
        }
        return Ok(false);
    }
    if catalog::ws(q.action).is_some() {
        let receipt = actor_mut(s, h).pending.take();
        let Some(r) = receipt else {
            return Ok(true);
        };
        let row = catalog::ws(q.action).unwrap();
        let config = old::assembly(s, h);
        if !eligible_ws(s, h, q.action)
            || !actor(s, h).bound(p, config.assembly())
            || s.pfd_cell(r.key).is_none()
            || !live(s, r.key.target)
            || r.action != q.action
            || r.key.target != q.target
            || r.generation != p.generation()
            || q.generation != p.generation()
            || r.scene != p.scene()
            || r.population != p.population()
            || r.assembly != config.assembly()
            || q.scene != r.scene
            || q.windup != row.windup
            || r.mp != 0
            || q.paid_mp != 0
            || q.paid_tp != r.tp
            || !(1000..=3000).contains(&r.tp)
            || r.fire > 3
            || r.optic != puppetmaster_effects_actions::optic(config) as u8
            || r.fire > 0 && !config.attachment(2409)
            || old::runtime(s, h).pending.is_some()
        {
            return Ok(true);
        }
        let Some(recipient) = p.recipient() else {
            return Ok(true);
        };
        let source = Target::Friendly(recipient);
        let Some(source_key) = s.pfd_key(source) else {
            return Ok(true);
        };
        let ranged = config.frame() == pup::Frame::Sharpshot;
        let range = if ranged { 20. } else { 2.5 };
        if !old::within(s, p, q.target, range) {
            return Ok(true);
        }
        let mut actual = 0u16;
        let mut landed = 0u16;
        let toolkit = s.puppetmaster_toolkit.adopted();
        let hits = if toolkit {
            puppetmaster_toolkit_master_actions::pet_ws_hits(q.action)
        } else {
            row.hits
        };
        let mut effect_applied = false;
        for _ in 0..hits {
            if !old::pet(s, h).admits(recipient)
                || !live(s, q.target)
                || s.pfd_cell(r.key).is_none()
            {
                break;
            }
            let outcome = if row.magical {
                let raw = if toolkit {
                    puppetmaster_toolkit_master_actions::pet_ws_special_power(
                        s, h, p, q.action, r.tp,
                    )
                    .unwrap_or(0)
                } else {
                    old::percent(p.hp() / 2, 100 + (r.tp - 1000) / 20)
                };
                let raw = old::percent(raw, 100 + 10 * u16::from(r.fire) * u16::from(r.optic));
                let spell = [
                    Spell::Fire,
                    Spell::Blizzard,
                    Spell::Aero,
                    Spell::Stone,
                    Spell::Thunder,
                    Spell::Water,
                    Spell::Banish,
                    Spell::Bio,
                ][usize::from(row.element)];
                let amount = magical_amount(s, source, q.target, spell, raw);
                packet_v2(
                    s,
                    source,
                    q.target,
                    amount,
                    true,
                    q.action,
                    AttackKind::Special,
                    false,
                    true,
                    damage_catalog::spell(spell),
                    PacketRole::Primary,
                )?
            } else {
                let raw = if toolkit && q.action == 407 {
                    if let Some(defender) = fighter(s, q.target) {
                        let attacker = source_fighter(s, h, false)?;
                        let (_, defender) = modify_pair(
                            s,
                            source,
                            q.target,
                            AttackKind::Melee,
                            attacker,
                            defender,
                        )?;
                        (!defender.immune).then(|| {
                            puppetmaster_toolkit_master_actions::pet_ws_special_power(
                                s, h, p, q.action, r.tp,
                            )
                            .unwrap_or(0)
                        })
                    } else {
                        None
                    }
                } else if toolkit {
                    physical_roll_with_defense_ignore(
                        s,
                        h,
                        p,
                        q.target,
                        ranged,
                        puppetmaster_toolkit_master_actions::pet_ws_defense_ignore(q.action, r.tp),
                    )?
                } else {
                    physical_roll(s, h, p, q.target, ranged)?
                };
                let Some(raw) = raw else {
                    continue;
                };
                let raw = if toolkit && q.action == 407 {
                    raw
                } else {
                    let raw = raw.saturating_mul(if matches!(q.action, 406 | 410) { 4 } else { 3 });
                    old::percent(raw, 100 + (r.tp - 1000) / 20) / u16::from(hits)
                };
                let raw = old::percent(raw, 100 + 10 * u16::from(r.fire) * u16::from(r.optic));
                packet_v2(
                    s,
                    source,
                    q.target,
                    raw,
                    false,
                    q.action,
                    AttackKind::Special,
                    false,
                    true,
                    damage_catalog::pup_ws(q.action),
                    PacketRole::Primary,
                )?
            };
            if !outcome.intercepted {
                landed += 1;
            }
            actual = actual.saturating_add(outcome.actual);
            record_hit(
                s,
                source,
                q.target,
                if outcome.intercepted {
                    HitOutcome::Defended
                } else if outcome.actual == 0 {
                    HitOutcome::Absorbed
                } else {
                    HitOutcome::Positive
                },
            )?;
            log_hit(s, recipient, q.target, outcome.actual);
            if q.action == 407 && outcome.actual > 0 {
                let cap = old::effective_caps(s, p).hp;
                old::pet_mut(s, h).heal_capped(outcome.actual, cap);
            }
            if toolkit {
                if !effect_applied && outcome.actual > 0 {
                    puppetmaster_toolkit_master_actions::pet_ws_effect(
                        s,
                        q.target,
                        q.action,
                        outcome.actual,
                    )?;
                    effect_applied = true;
                }
            } else if config.attachment(2412)
                && !s.puppetmaster_circuits.adopted()
                && outcome.actual > 0
                || !toolkit && q.action == 409 && outcome.actual > 0
            {
                old::control(s, h, q.target, Spell::Stun);
            }
        }
        if landed > 0 {
            grant_outgoing_tp(s, p, 100 + 10 * (landed - 1));
            landed_ws(
                s,
                source_key,
                r.key,
                WsToken::Automaton(q.action),
                actual,
                s.clock.ticks().saturating_add(1),
            )?;
        }
        if !h && s.tactical.skills.roll(35) {
            s.puppetmaster.award_skill(usize::from(ranged), p.level());
        }
        settle(s, q.target)?;
        return Ok(true);
    }
    let channel = actor_mut(s, h).channel.take();
    if channel.is_none_or(|r| {
        r.action != q.action
            || r.key.target != q.target
            || s.pfd_cell(r.key).is_none()
            || !live(s, r.key.target)
    }) {
        clear_old_payment(s, h);
        return Ok(true);
    }
    if matches!(q.action, 400 | 401) {
        normal_impact(s, h, p, q)?;
        return Ok(true);
    }
    Ok(false)
}
pub(super) fn validate_checkpoint(cp: &Checkpoint, scene: u64) -> Result<(), String> {
    let f = cp.puppetmaster_feedback;
    cp.validate_pup_composites()?;
    if !f.adopted() {
        return Ok(());
    }
    if !cp.puppetmaster_triggers.adopted() || !cp.puppetmaster_rewards.starter_earned() {
        return Err("PFD lacks prior earned adoption".into());
    }
    if f.scene != 0 && (f.scene != scene || f.population != cp.area_identity) {
        return Err("PFD local population differs".into());
    }
    let encounter = cp
        .combat_rounds()
        .into_iter()
        .flatten()
        .any(|r| r.active() && r.enemy_hp > 0);
    for c in cp.pfd_cells().iter().filter(|c| c.key.is_some()) {
        let target = c.key.unwrap().target;
        let live = match target {
            Target::Enemy(id) => cp
                .combat_rounds()
                .into_iter()
                .flatten()
                .any(|r| r.active() && r.enemy_hp > 0 && r.opponent.npc_id() == id),
            Target::Friendly(Recipient::Player) => {
                (encounter || cp.puppetmaster_toolkit.adopted()) && cp.health.hp > 0
            }
            Target::Friendly(Recipient::Companion(m)) => {
                (if cp.puppetmaster_toolkit.adopted() {
                    cp.party_battle.actor(m).placed
                } else {
                    encounter
                }) && cp.career.party().is_active(m)
                    && cp.party_battle.actor(m).hp > 0
            }
            Target::Friendly(r) => {
                if cp.puppetmaster_toolkit.adopted() {
                    cp.pets.player().admits(r) && cp.pets.player().placed()
                        || cp.pets.hostile().admits(r) && cp.pets.hostile().placed()
                } else {
                    encounter && (cp.pets.player().admits(r) || cp.pets.hostile().admits(r))
                }
            }
        };
        if !live || c.last_event > cp.clock.ticks().saturating_add(1) {
            return Err("PFD cell names retired target or future event".into());
        }
    }
    for h in [false, true] {
        let a = if h { f.hostile } else { f.player };
        let p = if h {
            cp.pets.hostile()
        } else {
            cp.pets.player()
        };
        let native_owned = p.pending().is_some_and(|q| {
            puppetmaster_toolkit_actions::owns_checkpoint(cp, h, q)
                || puppetmaster_trial_runtime_actions::owns_checkpoint(cp, h, q)
        });
        if native_owned && (a.pending.is_some() || a.channel.is_some()) {
            return Err("Native toolkit cast has a second PFD proof".into());
        }
        if a.generation == 0 {
            if native_owned {
                continue;
            }
            if p.kind() == Some(Kind::Automaton)
                && pup::assembly_from_profile(p.profile_reference().map_or(0, |r| r.id)).is_some()
                && p.pending().is_some()
            {
                return Err("Unbound PFD cannot own a channel".into());
            }
            continue;
        }
        let mut config = cp.puppetmaster;
        if h {
            let (head, frame) =
                pup::assembly_from_profile(p.profile_reference().map_or(0, |r| r.id))
                    .ok_or("PFD hostile assembly")?;
            config = pup::State::default();
            config.configure(head, frame, 63, 15, false)?;
        }
        if !p.alive()
            || !a.bound(p, config.assembly())
            || a.scene != 0 && (a.scene != scene || a.population != cp.area_identity)
        {
            return Err("PFD actor binding differs".into());
        }
        if p.pending().is_some_and(|q| {
            puppetmaster_trial_runtime_actions::owns_checkpoint(cp, h, q)
                || puppetmaster_circuits_actions::owns_checkpoint(cp, h, q)
                || puppetmaster_toolkit_actions::owns_checkpoint(cp, h, q)
        }) {
            continue;
        }
        match (a.pending, a.channel, p.pending()) {
            (Some(r), None, Some(q)) => {
                let row = catalog::ws(r.action).ok_or("PFD WS definition missing")?;
                let sk = if h {
                    pup::skill_caps(config.head(), config.frame(), p.level())
                        [usize::from(config.frame() == pup::Frame::Sharpshot)]
                } else {
                    config.skill(
                        usize::from(config.frame() == pup::Frame::Sharpshot),
                        p.level(),
                        if cp.career.main() == Some(crate::jobs::Job::Puppetmaster)
                            && pup::effective_level(cp.career) >= 75
                        {
                            cp.puppetmaster_rewards.merits()
                        } else {
                            Merits::default()
                        },
                    )
                };
                let old = if h {
                    cp.puppetmaster.hostile
                } else {
                    cp.puppetmaster.player
                };
                let fx = if h {
                    cp.puppetmaster_effects.hostile
                } else {
                    cp.puppetmaster_effects.player
                };
                if row.frames & (1 << (config.frame() as u8)) == 0
                    || sk < row.skill
                    || r.action != q.action
                    || r.key.target != q.target
                    || r.generation != q.generation
                    || r.generation != p.generation()
                    || r.scene != q.scene
                    || r.scene != scene
                    || r.population != cp.area_identity
                    || r.assembly != config.assembly()
                    || r.mp != 0
                    || q.paid_mp != 0
                    || r.tp != q.paid_tp
                    || q.windup != row.windup
                    || cp.pfd_cell(r.key).is_none()
                    || r.optic != puppetmaster_effects_actions::optic(config) as u8
                    || r.fire > 0 && !config.attachment(2409)
                    || old.pending.is_some()
                    || fx.augment.is_some()
                    || p.recipient()
                        .and_then(|r| cp.pfd_key(Target::Friendly(r)))
                        .is_none()
                {
                    return Err("PFD WS differs from actual independent PET payment".into());
                }
            }
            (None, Some(r), Some(q))
                if r.action == q.action
                    && r.key.target == q.target
                    && cp.pfd_cell(r.key).is_some()
                    && catalog::ws(q.action).is_none() =>
            {
                if matches!(q.action, 428..=430) {
                    return Err("PFD excludes later automaton support spells".into());
                }
            }
            (None, None, None) => {}
            _ => return Err("PFD typed channel missing".into()),
        }
    }
    Ok(())
}

/// Fixed authored contact power, independently accurate and natively defended.
pub(super) fn fixed_physical_roll(
    s: &mut State,
    h: bool,
    p: crate::pets::State,
    target: Target,
    power: u16,
) -> Result<Option<u16>, String> {
    let Some(recipient) = p.recipient() else {
        return Ok(None);
    };
    let source = Target::Friendly(recipient);
    let Some(defender) = fighter(s, target) else {
        return Ok(None);
    };
    let attacker = source_fighter(s, h, false)?;
    let (attacker, defender) =
        modify_pair(s, source, target, AttackKind::Melee, attacker, defender)?;
    if defender.immune {
        record_hit(s, source, target, HitOutcome::Defended)?;
        log_hit(s, recipient, target, 0);
        return Ok(None);
    }
    let chance = crate::melee_skills::hit_rate(
        attacker.accuracy,
        defender.evasion,
        attacker.level,
        defender.level,
    );
    if !puppetmaster_damage_actions::roll_accuracy(s, source, target, chance) {
        record_hit(s, source, target, HitOutcome::Miss)?;
        log_hit(s, recipient, target, 0);
        return Ok(None);
    }
    let profile = match target {
        Target::Friendly(r) => pet_defense::defense_profile(s, p, r),
        _ => Default::default(),
    };
    let parry = crate::melee_skills::Skill::DEFENSIVE
        .iter()
        .position(|s| *s == crate::melee_skills::Skill::Parry)
        .unwrap();
    let outcome = if profile.eligible[parry]
        && s.tactical.skills.roll(crate::defensive_skills::chance(
            profile.skills[parry],
            attacker.accuracy,
            None,
        )) {
        crate::physical::DefenseOutcome {
            damage: 0,
            defense: Some(crate::melee_skills::Skill::Parry),
            shield_blocked: 0,
        }
    } else {
        crate::physical::resolve_fixed_defended(
            power,
            attacker.accuracy,
            profile,
            &mut s.tactical.skills,
        )
    };
    if let Target::Friendly(r) = target {
        pet_defense::defense_contact(s, p, r, outcome)?;
    }
    if outcome.defense.is_some() && outcome.damage == 0 {
        record_hit(s, source, target, HitOutcome::Defended)?;
        log_hit(s, recipient, target, 0);
        return Ok(None);
    }
    Ok(Some(outcome.damage))
}

#[cfg(test)]
mod toolkit_tests {
    use super::*;
    use crate::puppetmaster::{Frame, Head};
    use crate::puppetmaster_rewards::Component;

    fn fork(source: &Authority) -> Authority {
        // These cases resolve paid actions synchronously; navigation caches are
        // recreated while all gameplay state and command controls are copied.
        let mut next = old::fixture(75);
        next.state = source.state.clone();
        next.movement = source.movement;
        next.yaw = source.yaw;
        next.accumulator = source.accumulator;
        next.next_sequence = source.next_sequence;
        next
    }

    fn fixture(frame: Frame) -> Authority {
        let mut a = old::fixture(75);
        let owner = crate::nation_mission::finale::COMMANDERS[0];
        let native = physical_authority_tests::fixture_for_opponent(false, true, owner);
        let area = native.state.area.as_ref().unwrap().clone();
        a.state.practice = None;
        a.state.battle_group = Default::default();
        a.state.battle_magic = Default::default();
        a.state.enmity = Default::default();
        a.state.area_combat = crate::area_combat::Population::new(&area);
        a.state.area_motion =
            crate::area_motion::Motion::from_population(&area, &a.state.area_combat, None);
        a.state.area = Some(area);
        a.state.npcs = native.state.npcs.clone();
        a.state.collision = native.state.collision.clone();
        a.state.spawn = native.state.spawn;
        a.state.player.position = native.state.player.position;
        a.state.selected_target = Some(owner);
        a.start_encounter(crate::practice::Opponent::Area(owner))
            .unwrap();
        for component in [
            Component::ValoredgeKit,
            Component::SharpshotKit,
            Component::StormwakerKit,
        ] {
            a.state
                .puppetmaster_rewards
                .acquire_component(component)
                .unwrap();
        }
        let head = match frame {
            Frame::Harlequin => Head::Harlequin,
            Frame::Valoredge => Head::Valoredge,
            Frame::Sharpshot => Head::Sharpshot,
            Frame::Stormwaker => Head::Stormwaker,
        };
        a.state
            .puppetmaster
            .configure(
                head,
                frame,
                a.state.puppetmaster_rewards.owned_heads(),
                a.state.puppetmaster_rewards.owned_frames(),
                false,
            )
            .unwrap();
        for _ in 0..400 {
            for i in 0..3 {
                a.state.puppetmaster.award_skill(i, 75);
            }
        }
        a.state.puppetmaster_effects.adopt();
        a.state.puppetmaster_triggers.adopt();
        a.state.puppetmaster_feedback.adopt();
        a.state.puppetmaster_circuits.adopt();
        a.state.puppetmaster_damage.adopt();
        a.state.puppetmaster_toolkit.adopt();
        assert!(a.use_puppetmaster_ability(pup::Ability::Activate).unwrap());
        let (scene, population) = pet_actions::scene(&a.state);
        let target = Target::Enemy(owner);
        let pos = pet_actions::target_position(&a.state, target).unwrap() - Vec3::X;
        assert!(a.state.pets.player_mut().place(scene, population, pos, 0.));
        a.state.pets.player_mut().set_target(Some(target));
        a.state.pets.player_mut().set_order(Order::Attack);
        old::reconcile(&mut a.state);
        puppetmaster_effects_actions::reconcile(&mut a.state);
        puppetmaster_triggers_actions::reconcile(&mut a.state);
        reconcile(&mut a.state).unwrap();
        puppetmaster_circuits_actions::reconcile(&mut a.state).unwrap();
        puppetmaster_damage_actions::reconcile(&mut a.state);
        puppetmaster_toolkit_actions::reconcile(&mut a.state).unwrap();
        assert!(a.state.practice.unwrap().enemy_hp > 1500);
        a
    }
    fn fire(a: &mut Authority, action: u16, tp: u16) -> u16 {
        let target = a.state.pets.player().target().unwrap();
        a.state.pets.player_mut().grant_tp(tp);
        assert!(
            begin_ws(&mut a.state, false, action, target).unwrap(),
            "action{action}"
        );
        assert_eq!(a.state.pets.player().tp(), 0);
        assert_eq!(a.state.pets.player().pending().unwrap().paid_tp, tp);
        assert!(a.state.puppetmaster.player.pending.is_none());
        let receipt = a.state.puppetmaster_feedback.player.pending.unwrap();
        for _ in 0..60 {
            a.state.pets.player_mut().tick();
        }
        let q = a.state.pets.player_mut().take_ready_action().unwrap();
        let p = a.state.pets.player();
        let hp = a.state.practice.unwrap().enemy_hp;
        assert!(impact(&mut a.state, false, p, q).unwrap());
        assert!(a.state.puppetmaster_feedback.player.pending.is_none());
        assert_eq!(receipt.tp, tp);
        hp - a.state.practice.unwrap().enemy_hp
    }
    #[test]
    fn puppetmaster_toolkit_all_ten_ws_use_real_paid_contacts_and_new_hit_shapes() {
        for (action, frame, hits) in [
            (402, Frame::Harlequin, 3),
            (403, Frame::Harlequin, 1),
            (404, Frame::Harlequin, 1),
            (405, Frame::Valoredge, 1),
            (406, Frame::Valoredge, 2),
            (407, Frame::Valoredge, 1),
            (408, Frame::Sharpshot, 1),
            (409, Frame::Sharpshot, 1),
            (410, Frame::Sharpshot, 1),
            (468, Frame::Valoredge, 3),
        ] {
            let mut a = fixture(frame);
            let source = a.state.pets.player().recipient().unwrap();
            let before = a.state.battle.entries().len();
            fire(&mut a, action, 3000);
            let packets = a
                .state
                .battle
                .entries()
                .iter()
                .skip(before)
                .filter(|e| matches!(e.kind,crate::battle::Kind::PetHit{pet,..} if pet==source))
                .count();
            assert_eq!(packets, hits, "action{action}");
            assert!(
                a.state.pets.player().tp() <= 120,
                "only actual own contactTP; action{action}"
            );
        }
    }
    #[test]
    fn puppetmaster_toolkit_actual_mortar_missing_hp_is_not_a_cost_or_magic_burst() {
        let base = fixture(Frame::Harlequin);
        let mut full = fork(&base);
        assert_eq!(fire(&mut full, 404, 1000), 0);
        let mut wounded = base;
        let cap = old::effective_caps(&wounded.state, wounded.state.pets.player()).hp;
        assert!(wounded.state.pets.player_mut().pay_hp_cost(cap / 2));
        let hp = wounded.state.pets.player().hp();
        assert!(fire(&mut wounded, 404, 1000) > 0);
        assert_eq!(wounded.state.pets.player().hp(), hp);
        assert!(full
            .state
            .puppetmaster_feedback
            .cells
            .iter()
            .any(|cell| cell.previous == Some(WsToken::Automaton(404))));
    }
    #[test]
    fn puppetmaster_toolkit_paid_cannibal_ignores_hit_rng_and_heals_only_removed_hp() {
        let mut a = fixture(Frame::Valoredge);
        let cap = old::effective_caps(&a.state, a.state.pets.player()).hp;
        assert!(a.state.pets.player_mut().pay_hp_cost(cap / 2));
        let hp = a.state.pets.player().hp();
        let p = a.state.pets.player();
        let target = p.target().unwrap();
        let attacker = source_fighter(&a.state, false, false).unwrap();
        let defender = fighter(&a.state, target).unwrap();
        assert!(defender.defense > 0);
        let chance = crate::melee_skills::hit_rate(
            attacker.accuracy,
            defender.evasion,
            attacker.level,
            defender.level,
        );
        for _ in 0..4096 {
            let mut probe = a.state.tactical.skills;
            if !probe.roll(chance) {
                break;
            }
            a.state.tactical.skills.roll(100);
        }
        let mut proof = a.state.tactical.skills;
        assert!(!proof.roll(chance), "selected actual ordinary miss stream");
        let mut expected = a.state.tactical.skills;
        expected.roll(35);
        let damage = fire(&mut a, 407, 1000);
        assert!(damage > 0);
        assert_eq!(
            a.state.pets.player().hp(),
            hp.saturating_add(damage).min(cap)
        );
        assert_eq!(
            a.state.tactical.skills, expected,
            "no accuracy/ratio/critical draws for guaranteed skill-based Cannibal"
        );
    }
    #[test]
    fn puppetmaster_toolkit_paid_knockout_and_bone_install_actual_effects_without_defdown() {
        for (action, frame) in [
            (403, Frame::Harlequin),
            (468, Frame::Valoredge),
            (409, Frame::Sharpshot),
        ] {
            let base = fixture(frame);
            let target = base.state.pets.player().target().unwrap();
            let before = fighter(&base.state, target).unwrap();
            let mut found = None;
            for skip in 0..128 {
                let mut a = fork(&base);
                for _ in 0..skip {
                    a.state.tactical.skills.roll(100);
                }
                if fire(&mut a, action, 1000) > 0 {
                    found = Some(a);
                    break;
                }
            }
            let mut a = found.expect("real WS must land");
            let after = fighter(&a.state, target).unwrap();
            assert_eq!(
                after.defense, before.defense,
                "Bone never borrows ArmorShatterer's effect"
            );
            if action == 403 {
                assert_eq!(after.evasion, before.evasion.saturating_sub(50));
                let key = a.state.puppetmaster_feedback.key(target).unwrap();
                assert_eq!(
                    a.state
                        .puppetmaster_toolkit
                        .effect(key, crate::puppetmaster_toolkit::EffectKind::EvasionDown)
                        .unwrap()
                        .remaining,
                    1800
                );
                for _ in 0..1800 {
                    let _ = a.state.puppetmaster_toolkit.tick();
                }
                assert_eq!(fighter(&a.state, target).unwrap().evasion, before.evasion);
            } else {
                let Target::Enemy(npc) = target else { panic!() };
                assert_eq!(
                    a.state
                        .mixed
                        .control
                        .buff_for(&a.state.battle_group.controls, npc, Spell::Stun)
                        .remaining,
                    120
                );
            }
        }
    }
    #[test]
    fn puppetmaster_toolkit_master_traits_change_actual_cadence_tp_and_fighter_at_boundaries() {
        for (level, reduction, evasion) in [
            (19, 0, 0),
            (20, 0, 10),
            (24, 0, 10),
            (25, 80, 10),
            (39, 80, 10),
            (40, 80, 22),
            (49, 80, 22),
            (50, 100, 22),
            (59, 100, 22),
            (60, 100, 35),
            (74, 100, 35),
            (75, 120, 35),
        ] {
            let mut a = old::fixture(level);
            let before = crate::physical::player(&a.state);
            a.state.puppetmaster_toolkit.adopt();
            let after = crate::physical::player(&a.state);
            // The Evasion trait counts from the level on, with or without.
            assert_eq!(after.evasion, before.evasion, "level{level}");
            assert_eq!(
                a.state.gear(crate::gear_mods::Mod::Evasion),
                evasion,
                "level{level}"
            );
            assert_eq!(
                a.state.attack_cycle(),
                480 - reduction,
                "actual pair cadence level{level}"
            );
            assert_eq!(
                a.state.strike_delay(),
                (480 - reduction) / 2,
                "actual perhand TP divisor level{level}"
            );
        }
    }
    fn master_fixture() -> Authority {
        use crate::{inventory::Item, loadout::Slot};
        let mut base = fixture(Frame::Valoredge);
        assert!(base.state.inventory.add(Item::TerminalCesti, 1));
        assert!(base.state.inventory.equip_slot(
            Slot::Main,
            Some(Item::TerminalCesti),
            base.state.career
        ));
        for _ in 0..16384 {
            if base
                .state
                .tactical
                .skills
                .effective(base.state.career, crate::melee_skills::Skill::HandToHand)
                >= 225
            {
                break;
            }
            base.state.tactical.skills.train(
                base.state.career,
                crate::melee_skills::Skill::HandToHand,
                75,
            );
        }
        base.state
            .weapon_skills
            .adopt(
                base.state.career,
                base.state.party_battle.physical,
                base.state.tactical.skills,
                true,
            )
            .unwrap();
        base.state.weapon_skills_available = true;
        base
    }
    #[test]
    fn puppetmaster_toolkit_actual_native_master_rows_pay_all_tp_and_stringing_stays_locked() {
        use crate::weapon_skills::Id;
        let base = master_fixture();
        for id in crate::puppetmaster_toolkit_master::NATIVE_IDS
            .into_iter()
            .chain([Id::RagingFists])
        {
            let mut a = fork(&base);
            a.state.tactical.weapon_skill_return(2500);
            let before = a.checkpoint();
            if id == Id::PupStringingPummel {
                assert!(a.state.weapon_skill_blocker(id).is_some());
                assert!(!a.use_weapon_skill(id).unwrap());
                assert_eq!(a.checkpoint(), before);
            } else {
                assert_eq!(a.state.weapon_skill_blocker(id), None, "{id:?}");
                assert!(a.use_weapon_skill(id).unwrap(), "{id:?}");
                assert!(a.state.tactical.amount() < 1000, "all2500TPspent: {id:?}");
                assert_eq!(a.state.pets.player().mp(), before.pets.player().mp());
            }
        }
    }
    fn spinning_fixture() -> Authority {
        use crate::pets::{Admission, Owner};
        let mut base = master_fixture();
        let owner = base.state.practice.unwrap().opponent.npc_id();
        let level = crate::melee_skills::foe_level(base.state.practice.unwrap());
        let (scene, population) = pet_actions::scene(&base.state);
        base.state
            .pets
            .hostile_mut()
            .admit(
                Admission::called(
                    Owner::Hostile(owner),
                    pup::profile(Head::Harlequin, Frame::Harlequin),
                    level,
                    scene,
                    population,
                )
                .unwrap(),
            )
            .unwrap();
        let pos = base.state.player.position + Vec3::X;
        base.state
            .pets
            .hostile_mut()
            .place(scene, population, pos, 0.);
        old::reconcile(&mut base.state);
        reconcile(&mut base.state).unwrap();
        puppetmaster_toolkit_actions::reconcile(&mut base.state).unwrap();
        base
    }
    #[test]
    fn puppetmaster_toolkit_actual_spinning_attack_hits_secondary_pet_without_extra_master_tp() {
        let base = spinning_fixture();
        let pos = base.state.pets.hostile().position();
        let mut found = false;
        for skip in 0..128 {
            let mut near = fork(&base);
            for _ in 0..skip {
                near.state.tactical.skills.roll(100);
            }
            let mut far = fork(&near);
            far.state
                .pets
                .hostile_mut()
                .set_position(pos + Vec3::X * 50., 0.);
            let hp = near.state.pets.hostile().hp();
            near.state.tactical.weapon_skill_return(1000);
            far.state.tactical.weapon_skill_return(1000);
            assert!(near
                .use_weapon_skill(crate::weapon_skills::Id::PupSpinningAttack)
                .unwrap());
            assert!(far
                .use_weapon_skill(crate::weapon_skills::Id::PupSpinningAttack)
                .unwrap());
            assert_eq!(
                far.state.pets.hostile().hp(),
                hp,
                "far recipient remains untouched"
            );
            if near.state.pets.hostile().hp() < hp && near.state.pets.hostile().tp() == 120 {
                assert_eq!(far.state.pets.hostile().tp(), 0);
                assert_eq!(
                    near.state.pets.hostile().tp(),
                    120,
                    "two actual positive secondary contacts grant60TPeach"
                );
                assert_eq!(
                    near.state.tactical.amount(),
                    far.state.tactical.amount(),
                    "secondary area contacts cannot double master TP"
                );
                found = true;
                break;
            }
        }
        assert!(
            found,
            "real paid native Spinning must hit a nearby secondary PET"
        );
    }
    #[test]
    fn puppetmaster_toolkit_paid_spinning_primary_misses_do_not_suppress_secondary_contacts() {
        let base = spinning_fixture();
        let id = crate::weapon_skills::Id::PupSpinningAttack;
        let mut found = false;
        for skip in 0..512 {
            let mut a = fork(&base);
            for _ in 0..skip {
                a.state.tactical.skills.roll(100);
            }
            // Select a real stream with two ordinary primary accuracy misses;
            // the subsequent paid producer still owns every damage outcome.
            let round = a.state.practice.unwrap();
            let duel = crate::physical::duel(&a.state, round, None).unwrap();
            let mut probe = a.state.tactical.skills;
            if (0..crate::weapon_skills::definition(id).hits).any(|hit| {
                crate::weapon_skills::resolve_hit(
                    id,
                    hit,
                    1000,
                    duel.friendly,
                    duel.enemy,
                    duel.defense_profile(true),
                    &mut probe,
                )
                .landed
            }) {
                continue;
            }
            let primary_hp = round.enemy_hp;
            let secondary_hp = a.state.pets.hostile().hp();
            a.state.tactical.weapon_skill_return(1000);
            assert!(a.use_weapon_skill(id).unwrap());
            assert_eq!(a.state.practice.unwrap().enemy_hp, primary_hp);
            assert_eq!(
                a.state.tactical.amount(),
                0,
                "all TP paid; secondary contacts cannot return master TP"
            );
            if a.state.pets.hostile().hp() < secondary_hp {
                assert!(matches!(a.state.pets.hostile().tp(), 60 | 120));
                found = true;
                break;
            }
        }
        assert!(
            found,
            "actual paid primary accuracy misses must permit independently landed nearby contacts"
        );
    }
    #[test]
    fn puppetmaster_toolkit_paid_backhand_tp_really_changes_critical_outcome() {
        let base = master_fixture();
        let mut found = false;
        for skip in 0..256 {
            let mut low = fork(&base);
            for _ in 0..skip {
                low.state.tactical.skills.roll(100);
            }
            let mut high = fork(&low);
            low.state.tactical.weapon_skill_return(1000);
            high.state.tactical.weapon_skill_return(3000);
            assert!(low
                .use_weapon_skill(crate::weapon_skills::Id::PupBackhandBlow)
                .unwrap());
            assert!(high
                .use_weapon_skill(crate::weapon_skills::Id::PupBackhandBlow)
                .unwrap());
            if high.state.practice.unwrap().enemy_hp < low.state.practice.unwrap().enemy_hp {
                // Backhand's fTP is constant: this extra real damage comes from
                // the sampled critical-TP axis, not a damage-TP substitution.
                assert_eq!(low.state.tactical.skills, high.state.tactical.skills);
                found = true;
                break;
            }
        }
        assert!(found, "true sampled critical axis must distinguish paid TP");
    }
    #[test]
    fn puppetmaster_toolkit_actual_hostile_bone_stun_blocks_hero_without_sleep_or_waking_on_damage()
    {
        use crate::pets::{Admission, Owner};
        let base = fixture(Frame::Valoredge);
        let owner = base.state.practice.unwrap().opponent.npc_id();
        let mut found = None;
        for skip in 0..128 {
            let mut a = fork(&base);
            let (scene, population) = pet_actions::scene(&a.state);
            let level = crate::melee_skills::foe_level(a.state.practice.unwrap());
            a.state
                .pets
                .hostile_mut()
                .admit(
                    Admission::called(
                        Owner::Hostile(owner),
                        pup::profile(Head::Valoredge, Frame::Valoredge),
                        level,
                        scene,
                        population,
                    )
                    .unwrap(),
                )
                .unwrap();
            let pos = a.state.player.position + Vec3::X;
            a.state.pets.hostile_mut().place(scene, population, pos, 0.);
            a.state
                .pets
                .hostile_mut()
                .set_target(Some(Target::Friendly(Recipient::Player)));
            a.state.pets.hostile_mut().set_order(Order::Attack);
            old::reconcile(&mut a.state);
            puppetmaster_effects_actions::reconcile(&mut a.state);
            puppetmaster_triggers_actions::reconcile(&mut a.state);
            reconcile(&mut a.state).unwrap();
            puppetmaster_circuits_actions::reconcile(&mut a.state).unwrap();
            puppetmaster_damage_actions::reconcile(&mut a.state);
            puppetmaster_toolkit_actions::reconcile(&mut a.state).unwrap();
            for _ in 0..skip {
                a.state.tactical.skills.roll(100);
            }
            a.state.pets.hostile_mut().grant_tp(1000);
            assert!(
                begin_ws(&mut a.state, true, 468, Target::Friendly(Recipient::Player)).unwrap()
            );
            for _ in 0..60 {
                a.state.pets.hostile_mut().tick();
            }
            let q = a.state.pets.hostile_mut().take_ready_action().unwrap();
            let p = a.state.pets.hostile();
            assert!(impact(&mut a.state, true, p, q).unwrap());
            let key = a
                .state
                .puppetmaster_feedback
                .key(Target::Friendly(Recipient::Player))
                .unwrap();
            if a.state.puppetmaster_circuits.stun(key) > 0 {
                found = Some((a, key, p));
                break;
            }
        }
        let (mut a, key, p) = found.expect("a genuine paid native Bone contact must Stun");
        assert_eq!(a.state.puppetmaster_circuits.stun(key), 120);
        assert!(!a.state.player_asleep());
        assert!(a.state.player_action_blocked());
        packet_v2(
            &mut a.state,
            Target::Friendly(p.recipient().unwrap()),
            Target::Friendly(Recipient::Player),
            1,
            false,
            400,
            AttackKind::Melee,
            false,
            true,
            DamageFlavor::Physical(PhysicalForm::Slashing),
            PacketRole::Primary,
        )
        .unwrap();
        assert_eq!(
            a.state.puppetmaster_circuits.stun(key),
            120,
            "physical contact cannot wake Stun"
        );
        for _ in 0..120 {
            a.state.puppetmaster_circuits.tick();
        }
        assert!(!a.state.player_action_blocked());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn setup(ids: &[u16]) -> Authority {
        let mut a = old::fixture(75);
        a.state
            .puppetmaster_rewards
            .acquire_component(crate::puppetmaster_rewards::Component::ValoredgeKit)
            .unwrap();
        a.state
            .puppetmaster
            .configure(
                pup::Head::Valoredge,
                pup::Frame::Valoredge,
                a.state.puppetmaster_rewards.owned_heads(),
                a.state.puppetmaster_rewards.owned_frames(),
                false,
            )
            .unwrap();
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
        for _ in 0..300 {
            a.state.puppetmaster.award_skill(0, 75);
        }
        a.state.puppetmaster_effects.adopt();
        a.state.puppetmaster_triggers.adopt();
        a.state.puppetmaster_feedback.adopt();
        assert!(a.use_puppetmaster_ability(pup::Ability::Activate).unwrap());
        let (scene, pop) = pet_actions::scene(&a.state);
        let target = Target::Enemy(a.state.practice.unwrap().opponent.npc_id());
        let pos = pet_actions::target_position(&a.state, target).unwrap() - Vec3::X * 1.5;
        assert!(a.state.pets.player_mut().place(scene, pop, pos, 0.));
        assert!(a.state.pets.player_mut().set_target(Some(target)));
        assert!(a.state.pets.player_mut().set_order(Order::Attack));
        puppetmaster_effects_actions::reconcile(&mut a.state);
        puppetmaster_triggers_actions::reconcile(&mut a.state);
        reconcile(&mut a.state).unwrap();
        a
    }
    #[test]
    fn puppetmaster_damage_actual_smoke_hit_checks_use_saved_fallback_without_adopting_skills() {
        let mut a = setup(&[2329]);
        a.state.puppetmaster_circuits.adopt();
        a.state.puppetmaster_damage.adopt();
        a.state.tactical.skills = Default::default();
        let p = a.state.pets.player();
        let source = Target::Friendly(p.recipient().unwrap());
        let target = p.target().unwrap();
        let before = a.state.puppetmaster_damage;
        assert!(puppetmaster_damage_actions::roll_accuracy(
            &mut a.state,
            source,
            target,
            50
        ));
        assert_eq!(a.state.puppetmaster_damage, before);
        assert!(a.state.puppetmaster.player.maneuver(7, false));
        let mut misses = 0;
        for _ in 0..128 {
            misses += usize::from(
                physical_roll(&mut a.state, false, p, target, false)
                    .unwrap()
                    .is_none(),
            );
        }
        assert!(misses > 0 && misses < 128);
        assert_ne!(a.state.puppetmaster_damage.accuracy_rng(), 0);
        assert_eq!(a.state.puppetmaster_damage.player.volt_rng, 0);
        assert_eq!(
            a.state.tactical.skills,
            crate::melee_skills::State::default()
        );
        a.state.tactical.skills.validate(a.state.career).unwrap();
    }
    #[test]
    fn puppetmaster_feedback_actual_check_cost_is_separate_from_pure_query_and_paid_recovery() {
        let mut a = setup(&[2323]);
        assert!(a.state.puppetmaster.player.maneuver(1, false));
        let before = a.checkpoint();
        for _ in 0..10 {
            candidate(&a.state, false);
        }
        assert_eq!(a.checkpoint(), before);
        let burdens = a.state.puppetmaster.player.burdens;
        assert!(old::begin_ready_action(&mut a.state, false).unwrap());
        assert_eq!(a.state.puppetmaster_feedback.player.decision_clock, 30);
        assert_eq!(a.state.puppetmaster.player.burdens, burdens.map(|n| n + 1));
        let paid = a.checkpoint();
        assert!(old::begin_ready_action(&mut a.state, false).unwrap());
        assert_eq!(a.checkpoint(), paid);
    }
    #[test]
    fn puppetmaster_feedback_bone_crusher_owns_all_tp_and_fire_receipt() {
        let mut a = setup(&[2240, 2409, 2353]);
        assert!(a.state.puppetmaster.player.maneuver(0, false));
        a.state.pets.player_mut().grant_tp(2500);
        let target = a.state.pets.player().target().unwrap();
        assert!(begin_ws(&mut a.state, false, catalog::BONE_CRUSHER, target).unwrap());
        assert_eq!(a.state.pets.player().tp(), 0);
        assert_eq!(a.state.pets.player().pending().unwrap().paid_tp, 2500);
        let receipt = a.state.puppetmaster_feedback.player.pending.unwrap();
        assert_eq!(receipt.fire, 1);
        assert_eq!(receipt.optic, 2);
        assert_eq!(a.state.puppetmaster.player.stacks(0), 0);
        assert!(a.state.puppetmaster.player.pending.is_none());
        assert!(a.state.puppetmaster_effects.player.augment.is_none());
        let cp = a.checkpoint();
        let scene = pet_actions::scene(&a.state).0;
        old::validate_checkpoint(&cp, scene).unwrap();
        validate_checkpoint(&cp, scene).unwrap();
        let mut forged = cp.clone();
        forged
            .puppetmaster_feedback
            .player
            .pending
            .as_mut()
            .unwrap()
            .tp = 1000;
        assert!(validate_checkpoint(&forged, scene).is_err());
    }
    #[test]
    fn puppetmaster_feedback_retirement_cancels_actual_legacy_channel_and_never_reuses_epoch() {
        let mut a = setup(&[]);
        let target = a.state.pets.player().target().unwrap();
        assert!(begin_legacy_bound(&mut a.state, false, Action::Melee, target).unwrap());
        let old_key = a.state.puppetmaster_feedback.player.channel.unwrap().key;
        retire_target(&mut a.state, target).unwrap();
        assert!(a.state.pets.player().pending().is_none());
        assert!(a.state.puppetmaster.player.pending.is_none());
        assert!(a.state.puppetmaster_effects.player.augment.is_none());
        let next = key(&mut a.state, target).unwrap().unwrap();
        assert!(next.epoch > old_key.epoch);
        assert!(a.state.puppetmaster_feedback.find(old_key).is_none());
    }
    #[test]
    fn puppetmaster_feedback_store_tp_one_floor_and_pair_modifiers_are_read_only() {
        let mut a = setup(&[2240, 2322, 2326, 2256, 2248, 2353]);
        assert!(a.state.puppetmaster.player.maneuver(0, false));
        let p = a.state.pets.player();
        assert_eq!(grant_outgoing_tp(&mut a.state, p, 100), 120);
        a.state.pets.player_mut().grant_tp(100);
        assert_eq!(a.state.pets.player().tp(), 220);
        let source = Target::Friendly(p.recipient().unwrap());
        let target = p.target().unwrap();
        let target_key = key(&mut a.state, target).unwrap();
        key(&mut a.state, source).unwrap();
        a.state.puppetmaster_feedback.player.attack_key = target_key;
        a.state.puppetmaster_feedback.player.attack_observed = 2400;
        let mut attacker = source_fighter(&a.state, false, false).unwrap();
        attacker.attack = 100;
        attacker.accuracy = 100;
        let mut defender = fighter(&a.state, target).unwrap();
        defender.level = attacker.level + 5;
        let before = a.checkpoint();
        let (pair, _) = preview_pair(
            &a.state,
            source,
            target,
            AttackKind::Melee,
            attacker,
            defender,
        );
        assert_eq!(pair.attack, 125);
        assert_eq!(pair.accuracy, 144);
        assert_eq!(a.checkpoint(), before);
    }
    #[test]
    fn puppetmaster_feedback_inhibitor_respects_young_master_opening_after_master_spends_tp() {
        let mut a = setup(&[2240]);
        let target = a.state.pets.player().target().unwrap();
        let target_key = key(&mut a.state, target).unwrap().unwrap();
        let master = key(&mut a.state, Target::Friendly(Recipient::Player))
            .unwrap()
            .unwrap();
        let source = Target::Friendly(a.state.pets.player().recipient().unwrap());
        let pet = key(&mut a.state, source).unwrap().unwrap();
        let opening = crate::weapon_skills::Id::HardSlash;
        assert!(catalog::WEAPON_SKILLS
            .iter()
            .any(|w| eligible_ws(&a.state, false, w.action)
                && catalog::predict(catalog::master_properties(opening), w.properties).is_some()));
        landed_ws(
            &mut a.state,
            master,
            target_key,
            WsToken::Master(opening),
            0,
            1,
        )
        .unwrap();
        a.state.pets.player_mut().grant_tp(1000);
        a.state.tactical.clear();
        assert!(!matches!(
            candidate(&a.state, false),
            Some(Decision::WeaponSkill(..))
        ));
        for _ in 0..180 {
            a.state.puppetmaster_feedback.tick();
        }
        let Some(Decision::WeaponSkill(action, _)) = candidate(&a.state, false) else {
            panic!("actual compatible old-enough master opening must be closable");
        };
        let before = a.state.practice.unwrap().enemy_hp;
        let chain = landed_ws(
            &mut a.state,
            pet,
            target_key,
            WsToken::Automaton(action),
            0,
            2,
        )
        .unwrap()
        .unwrap();
        assert_eq!(a.state.practice.unwrap().enemy_hp, before);
        assert!(a.state.skillchains.discovered(chain));
        assert_eq!(
            a.state
                .puppetmaster_feedback
                .find(target_key)
                .unwrap()
                .burst,
            Some(chain)
        );
    }
}
