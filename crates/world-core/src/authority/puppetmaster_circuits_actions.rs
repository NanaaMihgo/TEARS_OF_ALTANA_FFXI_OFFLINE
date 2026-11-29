//! PCT owns its actual spell/timed payments; frozen receipts are never forged.
use super::*;
use super::{puppetmaster_actions as old, puppetmaster_feedback_actions as feedback};
use crate::{
    pets::{Kind, Recipient, Status, Target},
    puppetmaster::{self as pup, Action, Frame, Merits},
    puppetmaster_circuits::{self as pct, Actor, Clock, Pulse, Receipt, ReceiptKind, SpellQuote},
    puppetmaster_circuits_catalog as catalog,
    puppetmaster_effects::AttackKind,
    puppetmaster_feedback::{HitOutcome, Key},
    spellbook::Spell,
};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct TimedIntent {
    pub action: u16,
    pub target: Target,
}
fn actor(s: &State, h: bool) -> Actor {
    if h {
        s.puppetmaster_circuits.hostile
    } else {
        s.puppetmaster_circuits.player
    }
}
fn actor_mut(s: &mut State, h: bool) -> &mut Actor {
    if h {
        &mut s.puppetmaster_circuits.hostile
    } else {
        &mut s.puppetmaster_circuits.player
    }
}
fn owned_action(action: u16) -> bool {
    catalog::timed(action).is_some() || Action::decode(action).is_some_and(Action::spell)
}
pub(super) fn owns_pending(s: &State, h: bool, q: crate::pets::Pending) -> bool {
    let p = old::pet(s, h);
    s.puppetmaster_circuits.adopted()
        && p.kind() == Some(Kind::Automaton)
        && pup::assembly_from_profile(p.profile_reference().map_or(0, |r| r.id)).is_some()
        && owned_action(q.action)
}
pub(super) fn owns_checkpoint(cp: &Checkpoint, h: bool, q: crate::pets::Pending) -> bool {
    let p = if h {
        cp.pets.hostile()
    } else {
        cp.pets.player()
    };
    cp.puppetmaster_circuits.adopted()
        && p.kind() == Some(Kind::Automaton)
        && pup::assembly_from_profile(p.profile_reference().map_or(0, |r| r.id)).is_some()
        && owned_action(q.action)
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
    if !s.puppetmaster_circuits.adopted() {
        return Ok(());
    }
    for h in [false, true] {
        if actor(s, h)
            .pending
            .is_some_and(|r| r.target == target && r.key.is_some())
        {
            old::pet_mut(s, h).cancel_action();
            actor_mut(s, h).pending = None;
        }
    }
    let keys: Vec<_> = s
        .pct_cells()
        .iter()
        .filter_map(|c| c.key.filter(|k| k.target == target))
        .collect();
    for key in keys {
        s.pct_remove(key)?;
    }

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
    if !s.puppetmaster_circuits.adopted() {
        return Ok(());
    }
    // Arrival preserves the actor until actual retirement. Quiet adoption
    // must keep its zero header while still clearing a departed automaton.
    for h in [false, true] {
        if !old::compatible(s, h) {
            *actor_mut(s, h) = Actor::default();
        }
    }
    if s.puppetmaster_circuits.scene == 0
        && s.pct_cells().iter().all(|c| c.key.is_none())
        && !old::compatible(s, false)
        && !old::compatible(s, true)
    {
        return Ok(());
    }
    let (scene, population) = pet_actions::scene(s);
    if s.puppetmaster_circuits.scene != 0
        && (s.puppetmaster_circuits.scene != scene
            || s.puppetmaster_circuits.population != population)
    {
        for h in [false, true] {
            if actor(s, h).pending.is_some() {
                old::pet_mut(s, h).cancel_action();
            }
        }
        s.pup_arrive()?;
    }
    s.puppetmaster_circuits.scene = scene;
    s.puppetmaster_circuits.population = population;
    let missing: Vec<_> = s
        .pct_cells()
        .iter()
        .filter_map(|c| c.key.filter(|k| s.pfd_cell(*k).is_none()).map(|k| k.target))
        .collect();
    for target in missing {
        retire_target(s, target)?;
    }
    for h in [false, true] {
        if !old::compatible(s, h) {
            continue;
        }
        let p = old::pet(s, h);
        let assembly = old::assembly(s, h).assembly();
        let legacy = old::runtime(s, h).attachment_clock;
        actor_mut(s, h).bind(p, assembly, legacy);
        if actor(s, h).pending.is_some_and(|r| {
            p.pending().is_none_or(|q| {
                q.action != r.action
                    || q.target != r.target
                    || q.paid_mp != r.paid_mp
                    || q.paid_tp != 0
                    || q.generation != r.generation
            }) || r.key.is_some_and(|k| s.pfd_cell(k).is_none())
        }) {
            actor_mut(s, h).pending = None;
            old::pet_mut(s, h).cancel_action();
        }
    }

    Ok(())
}
pub(super) fn tick(s: &mut State) -> Result<(), String> {
    if !s.puppetmaster_circuits.adopted() {
        return Ok(());
    }
    // The actual frame owns its unpublished full-State candidate.
    reconcile_in_place(s)?;
    let stunned: Vec<_> = s
        .pct_cells()
        .iter()
        .filter(|c| c.stun_remaining > 0)
        .filter_map(|c| c.key)
        .filter_map(|k| match k.target {
            Target::Friendly(r @ (Recipient::Player | Recipient::Companion(_))) => Some(r),
            _ => None,
        })
        .collect();
    for recipient in stunned {
        puppetmaster_circuits_shared::interrupt_stunned(s, recipient);
    }
    {
        let pfd = s.puppetmaster_feedback.expanded(&s.mixed.feedback);
        s.puppetmaster_circuits
            .expanded_mut(&mut s.mixed.circuits)
            .tick(&pfd)?;
    }
    for h in [false, true] {
        if !old::compatible(s, h) {
            continue;
        }
        let due = actor_mut(s, h).pulse.as_mut().and_then(Pulse::tick);
        if let Some(mp) = due {
            let cap = old::effective_caps(s, old::pet(s, h)).mp;
            old::pet_mut(s, h).restore_mp_capped(mp, cap);
        }
        if actor(s, h).pulse.is_some_and(Pulse::finished) {
            actor_mut(s, h).pulse = None;
        }
    }
    s.puppetmaster_circuits
        .expanded(&s.mixed.circuits)
        .validate(&s.puppetmaster_feedback.expanded(&s.mixed.feedback))
}
pub(super) fn quote_spell(s: &State, h: bool, action: Action) -> Option<SpellQuote> {
    if !s.puppetmaster_circuits.adopted() || !action.spell() {
        return None;
    }
    let a = old::assembly(s, h);
    let r = old::runtime(s, h);
    pct::quote_spell(
        action,
        a.attachment(2327),
        a.attachment(2410),
        a.attachment(2268),
        r.stacks(1) as u8,
        r.stacks(7) as u8,
        puppetmaster_effects_actions::optic(a) as u8,
    )
    .ok()
}
fn ready(s: &State, h: bool) -> bool {
    let p = old::pet(s, h);
    old::compatible(s, h)
        && p.placed()
        && !super::bard_sleep_actions::pet_blocked(s, p)
        && p.pending().is_none()
        && p.recovery() == 0
}
fn self_target(s: &State, h: bool) -> Option<Target> {
    old::pet(s, h).recipient().map(Target::Friendly)
}
fn timed_eligible(s: &State, h: bool, action: u16, target: Target) -> bool {
    let Some(row) = catalog::timed(action) else {
        return false;
    };
    let current = actor(s, h);
    let p = old::pet(s, h);
    let cooldown = if current.bound(p, old::assembly(s, h).assembly()) {
        current.clocks[row.clock.index()]
    } else {
        old::runtime(s, h).attachment_clock.min(row.clock.recast())
    };
    if !ready(s, h) || cooldown > 0 {
        return false;
    }
    let a = old::assembly(s, h);
    let p = old::pet(s, h);
    let r = old::runtime(s, h);
    if row.attachment.is_some_and(|id| !a.attachment(id)) {
        return false;
    }
    match row.clock {
        Clock::Shield => {
            self_target(s, h) == Some(target)
                && r.stacks(3) > 0
                && p.benefit(Spell::Stoneskin).spell.is_none()
        }
        Clock::Erase => {
            self_target(s, h) == Some(target)
                && r.stacks(6) > 0
                && [
                    Status::Poison,
                    Status::Blind,
                    Status::Paralyze,
                    Status::Silence,
                ]
                .into_iter()
                .any(|status| p.remaining(status) > 0)
        }
        Clock::Converter => {
            let cap = old::effective_caps(s, p).mp;
            self_target(s, h) == Some(target)
                && cap > 0
                && p.mp() < cap / 3
                && p.hp() >= 2
                && actor(s, h).pulse.is_none()
        }
        Clock::Economizer => {
            self_target(s, h) == Some(target)
                && r.stacks(7) > 0
                && p.mp() < old::effective_caps(s, p).mp / 3
        }
        Clock::Strobe => {
            r.stacks(0) > 0
                && old::permitted_target(p, Action::Melee, target)
                && old::within(s, p, target, 20.)
        }
        Clock::Flash => {
            r.stacks(6) > 0
                && old::permitted_target(p, Action::Melee, target)
                && old::within(s, p, target, 20.)
        }
        Clock::Bash => {
            a.frame() == Frame::Valoredge
                && old::permitted_target(p, Action::Melee, target)
                && old::within(s, p, target, 2.5)
        }
    }
}
pub(super) fn timed_candidate(s: &State, h: bool) -> Option<TimedIntent> {
    if !s.puppetmaster_circuits.adopted() || !ready(s, h) {
        return None;
    }
    let own = self_target(s, h)?;
    for action in [462, 463, 464, 465] {
        if timed_eligible(s, h, action, own) {
            return Some(TimedIntent {
                action,
                target: own,
            });
        }
    }
    let p = old::pet(s, h);
    if p.order() != crate::pets::Order::Attack {
        return None;
    }
    let target = p.target()?;
    for action in [catalog::BASH, 460, 461] {
        if timed_eligible(s, h, action, target) {
            return Some(TimedIntent { action, target });
        }
    }
    None
}
fn blank(
    s: &State,
    h: bool,
    action: u16,
    target: Target,
    key: Option<Key>,
    kind: ReceiptKind,
) -> Receipt {
    let p = old::pet(s, h);
    Receipt {
        kind,
        action,
        target,
        key,
        generation: p.generation(),
        scene: p.scene(),
        population: p.population(),
        assembly: old::assembly(s, h).assembly(),
        fire: 0,
        ice: 0,
        earth: 0,
        light: 0,
        dark: 0,
        optic: puppetmaster_effects_actions::optic(old::assembly(s, h)) as u8,
        base_mp: 0,
        quoted_mp: 0,
        paid_mp: 0,
        paid_hp: 0,
        rng_before: 0,
        rng_after: 0,
        roll: 0,
        saving: 0,
        conserver: false,
        channeler: false,
        ice_maker: false,
    }
}
pub(super) fn begin_spell(
    s: &mut State,
    h: bool,
    action: Action,
    target: Target,
) -> Result<bool, String> {
    if s.bard_sleep_available && super::bard_sleep_actions::pet_blocked(s, old::pet(s, h)) {
        return Ok(false);
    }
    if s.puppetmaster_toolkit.adopted() {
        return match puppetmaster_toolkit_actions::legacy_spell(action) {
            Some(native) => puppetmaster_toolkit_actions::begin_spell(s, h, native, target),
            None => Ok(false),
        };
    }
    if !s.puppetmaster_circuits.adopted()
        || !ready(s, h)
        || !action.spell()
        || matches!(action, Action::Protect | Action::Shell | Action::Haste)
        || old::runtime(s, h).spell_clock > 0
        || old::pet(s, h).remaining(Status::Silence) > 0
    {
        return Ok(false);
    }
    let p = old::pet(s, h);
    let a = old::assembly(s, h);
    if !old::eligible_action(
        a,
        action,
        p.level(),
        if h { Merits::default() } else { old::merits(s) },
        h,
    ) || !old::permitted_target(p, action, target)
        || !old::within(
            s,
            p,
            target,
            action.range().max(if action.friendly() { 20. } else { 0. }),
        )
    {
        return Ok(false);
    }
    let Some(quote) = quote_spell(s, h, action) else {
        return Ok(false);
    };
    if p.mp() < quote.quoted_mp {
        return Ok(false);
    }
    let mut n = s.clone();
    feedback::reconcile(&mut n)?;
    let Some(key) = feedback::key(&mut n, target)? else {
        return Ok(false);
    };
    reconcile(&mut n)?;
    let payment = quote.pay(actor(&n, h).rng)?;
    if !old::pet_mut(&mut n, h).begin_action(
        action as u16,
        target,
        action.windup(),
        240,
        payment.paid_mp,
        0,
    ) {
        return Ok(false);
    }
    if quote.ice > 0
        && puppetmaster_effects_actions::consume(old::runtime_mut(&mut n, h), 1, quote.ice)
            != quote.ice
    {
        return Err("PCT Ice capture changed during admission".into());
    }
    let mut receipt = blank(&n, h, action as u16, target, Some(key), ReceiptKind::Spell);
    receipt.ice = quote.ice;
    receipt.dark = quote.dark;
    receipt.base_mp = quote.base_mp;
    receipt.quoted_mp = quote.quoted_mp;
    receipt.paid_mp = payment.paid_mp;
    receipt.rng_before = payment.rng_before;
    receipt.rng_after = payment.rng_after;
    receipt.roll = payment.roll;
    receipt.saving = payment.saving;
    receipt.conserver = quote.conserver;
    receipt.channeler = quote.channeler;
    receipt.ice_maker = quote.ice_maker;
    actor_mut(&mut n, h).rng = payment.rng_after;
    actor_mut(&mut n, h).pending = Some(receipt);
    old::runtime_mut(&mut n, h).spell_clock =
        if a.attachment(2242) { 900 } else { 1200 } + if a.attachment(2327) { 300 } else { 0 };
    *s = n;
    Ok(true)
}
pub(super) fn begin_timed(
    s: &mut State,
    h: bool,
    action: u16,
    target: Target,
) -> Result<bool, String> {
    if s.bard_sleep_available && super::bard_sleep_actions::pet_blocked(s, old::pet(s, h)) {
        return Ok(false);
    }
    if !s.puppetmaster_circuits.adopted() {
        return Ok(false);
    }
    let row = catalog::timed(action).ok_or("PCT timed definition missing")?;
    let mut n = s.clone();
    feedback::reconcile(&mut n)?;
    reconcile(&mut n)?;
    if !timed_eligible(&n, h, action, target) {
        return Ok(false);
    }
    let key = if matches!(row.clock, Clock::Strobe | Clock::Flash | Clock::Bash) {
        let Some(key) = feedback::key(&mut n, target)? else {
            return Ok(false);
        };
        Some(key)
    } else {
        None
    };
    if matches!(row.clock, Clock::Flash | Clock::Bash) {
        n.pct_ensure(key.ok_or("PCT status target key missing")?)?;
    }
    let r = old::runtime(&n, h);
    let mut receipt = blank(&n, h, action, target, key, ReceiptKind::Timed);
    match row.clock {
        Clock::Strobe => receipt.fire = r.stacks(0) as u8,
        Clock::Flash | Clock::Erase => receipt.light = r.stacks(6) as u8,
        Clock::Shield | Clock::Bash => receipt.earth = r.stacks(3) as u8,
        Clock::Economizer => receipt.dark = r.stacks(7) as u8,
        Clock::Converter => {}
    }
    let hp = if row.clock == Clock::Converter {
        let hp = old::pet(&n, h).hp();
        (hp / 2).min(hp - 1)
    } else {
        0
    };
    if !old::pet_mut(&mut n, h).begin_action(
        action,
        target,
        catalog::WINDUP,
        catalog::RECOVERY,
        0,
        0,
    ) {
        return Ok(false);
    }
    if hp > 0 && !old::pet_mut(&mut n, h).pay_hp_cost(hp) {
        return Ok(false);
    }
    receipt.paid_hp = hp;
    if row.clock == Clock::Economizer {
        puppetmaster_effects_actions::consume(old::runtime_mut(&mut n, h), 7, 3);
    }
    actor_mut(&mut n, h).clocks[row.clock.index()] = row.clock.recast();
    actor_mut(&mut n, h).pending = Some(receipt);
    *s = n;
    Ok(true)
}

fn status_stun(s: &mut State, target: Target, key: Option<Key>) -> Result<(), String> {
    match target {
        Target::Enemy(id) => {
            control_ops!(s).apply(id, Spell::Stun, 1);
        }
        Target::Friendly(r) if s.pets.player().admits(r) => {
            s.pets.player_mut().apply_status(Status::Stun, 120, 0);
        }
        Target::Friendly(r) if s.pets.hostile().admits(r) => {
            s.pets.hostile_mut().apply_status(Status::Stun, 120, 0);
        }
        Target::Friendly(r @ (Recipient::Player | Recipient::Companion(_))) => {
            s.pct_update(key.ok_or("PCT hero Stun key missing")?, |cell| {
                cell.stun_remaining = cell.stun_remaining.max(120);
                Ok(())
            })?;
            puppetmaster_circuits_shared::interrupt_stunned(s, r);
        }
        _ => {}
    }
    Ok(())
}
fn target_level(s: &State, target: Target) -> Option<u8> {
    match target {
        Target::Enemy(id) => s
            .round_for_actor(id)
            .filter(|r| r.active())
            .map(crate::melee_skills::foe_level),
        Target::Friendly(Recipient::Player) if s.health.hp > 0 => {
            Some(crate::melee_skills::career_level(s.career))
        }
        Target::Friendly(Recipient::Companion(m))
            if s.career.party().is_active(m) && s.party_battle.actor(m).hp > 0 =>
        {
            Some(s.party_battle.level())
        }
        Target::Friendly(r) if s.pets.player().admits(r) => Some(s.pets.player().level()),
        Target::Friendly(r) if s.pets.hostile().admits(r) => Some(s.pets.hostile().level()),
        _ => None,
    }
}
fn spell_flags_match(s: &State, h: bool, r: Receipt) -> bool {
    let a = old::assembly(s, h);
    r.conserver == a.attachment(2268)
        && r.channeler == a.attachment(2327)
        && r.ice_maker == a.attachment(2410)
        && r.optic == puppetmaster_effects_actions::optic(a) as u8
}
pub(super) fn impact(
    s: &mut State,
    h: bool,
    p: crate::pets::State,
    q: crate::pets::Pending,
) -> Result<bool, String> {
    if !owns_pending(s, h, q) {
        return Ok(false);
    }
    let receipt = actor_mut(s, h).pending.take();
    let Some(r) = receipt else {
        return Ok(true);
    };
    let a = old::assembly(s, h);
    if r.validate().is_err()
        || !r.bound(p, a.assembly())
        || !actor(s, h).bound(p, a.assembly())
        || q.action != r.action
        || q.target != r.target
        || q.generation != r.generation
        || q.scene != r.scene
        || q.paid_mp != r.paid_mp
        || q.paid_tp != 0
        || r.key.is_some_and(|k| s.pfd_cell(k).is_none())
        || !p.alive()
        || super::bard_sleep_actions::pet_blocked(s, p)
    {
        return Ok(true);
    }
    let own = p
        .recipient()
        .map(Target::Friendly)
        .ok_or("PCT impact source retired")?;
    if r.kind == ReceiptKind::Spell {
        let action = Action::decode(r.action).ok_or("PCT actual spell missing")?;
        if !spell_flags_match(s, h, r)
            || actor(s, h).rng != r.rng_after
            || p.remaining(Status::Silence) > 0
            || q.windup != action.windup()
            || !old::eligible_action(
                a,
                action,
                p.level(),
                if h { Merits::default() } else { old::merits(s) },
                h,
            )
            || !old::permitted_target(p, action, r.target)
            || !old::within(
                s,
                p,
                r.target,
                action.range().max(if action.friendly() { 20. } else { 0. }),
            )
        {
            return Ok(true);
        }
        return old::resolve_validated_action(
            s,
            h,
            p,
            old::ImpactContext {
                action,
                target: r.target,
                augmentation: Some(old::PayloadAugment {
                    fire: 0,
                    ice: r.ice,
                    optic: r.optic,
                }),
            },
        );
    }
    let row = catalog::timed(r.action).ok_or("PCT timed impact missing")?;
    if q.windup != catalog::WINDUP
        || actor(s, h).clocks[row.clock.index()] == 0
        || row.attachment.is_some_and(|id| !a.attachment(id))
        || r.optic != puppetmaster_effects_actions::optic(a) as u8
    {
        return Ok(true);
    }
    let self_action = matches!(
        row.clock,
        Clock::Shield | Clock::Erase | Clock::Converter | Clock::Economizer
    );
    if self_action && r.target != own
        || !self_action
            && (!old::permitted_target(p, Action::Melee, r.target)
                || !old::within(
                    s,
                    p,
                    r.target,
                    if row.clock == Clock::Bash { 2.5 } else { 20. },
                ))
    {
        return Ok(true);
    }
    let mut amount = 0;
    match row.clock {
        Clock::Strobe => match r.target {
            Target::Enemy(id) if !h => {
                pet_hate!(s).enmity_claim(id, u16::from(r.optic), 1200 * u16::from(r.optic))?;
            }
            Target::Friendly(recipient) if h => {
                s.pets.hostile_mut().enmity_recipient(
                    recipient,
                    u16::from(r.optic),
                    1200 * u16::from(r.optic),
                )?;
            }
            _ => {}
        },
        Clock::Flash => {
            let Some(level) = target_level(s, r.target) else {
                return Ok(true);
            };
            let id = match r.target {
                Target::Enemy(id) => id,
                Target::Friendly(Recipient::HostilePet { owner, .. }) => owner,
                _ => 0,
            };
            let adjustment = feedback::spell_adjustment(s, h, Spell::Flash, r.target);
            let divisor = crate::campaign_magic::resistance_divisor_with_adjustment(
                s.clock.ticks(),
                Spell::Flash,
                id,
                p.level(),
                level,
                adjustment,
            );
            let immune = match r.target {
                Target::Enemy(id) => s
                    .round_for_actor(id)
                    .is_none_or(|r| r.barrier() == crate::shadow_battle::Barrier::Magic),
                _ => false,
            };
            if divisor > 0 && !immune {
                s.pct_update(r.key.ok_or("PCT Flash key missing")?, |cell| {
                    cell.flash_remaining = catalog::FLASH_DURATION;
                    cell.flash_power = 40 * u16::from(r.optic);
                    Ok(())
                })?;
            }
        }
        Clock::Shield => {
            if p.benefit(Spell::Stoneskin).spell.is_none() {
                old::pet_mut(s, h).apply_benefit(crate::pets::Benefit {
                    spell: Some(Spell::Stoneskin),
                    remaining: u32::from(crate::stoneskin::DURATION),
                    pool: 100,
                });
            }
        }
        Clock::Converter => {
            if actor(s, h).pulse.is_none() {
                actor_mut(s, h).pulse = Some(Pulse::new(r.paid_hp)?);
            }
        }
        Clock::Erase => {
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
        Clock::Economizer => {
            let cap = old::effective_caps(s, p).mp;
            amount = old::pet_mut(s, h)
                .restore_mp_capped((30 + 20 * u16::from(r.dark)) * u16::from(r.optic), cap);
        }
        Clock::Bash => {
            if a.frame() != Frame::Valoredge {
                return Ok(true);
            }
            let power = catalog::bash_power(p.level(), a.attachment(2412), r.optic);
            let Some(raw) = feedback::fixed_physical_roll(s, h, p, r.target, power)? else {
                feedback::settle(s, r.target)?;
                return Ok(true);
            };
            {
                let result = feedback::packet_v2(
                    s,
                    own,
                    r.target,
                    raw,
                    false,
                    catalog::BASH,
                    AttackKind::Special,
                    false,
                    false,
                    crate::puppetmaster_damage::DamageFlavor::Physical(
                        crate::puppetmaster_damage::PhysicalForm::Blunt,
                    ),
                    crate::puppetmaster_damage::PacketRole::Primary,
                )?;
                amount = result.actual;
                feedback::record_hit(
                    s,
                    own,
                    r.target,
                    if result.intercepted {
                        HitOutcome::Defended
                    } else if amount == 0 {
                        HitOutcome::Absorbed
                    } else {
                        HitOutcome::Positive
                    },
                )?;
                if amount > 0
                    && r.key.is_some_and(|key| s.pfd_cell(key).is_some())
                    && target_level(s, r.target).is_some()
                {
                    status_stun(s, r.target, r.key)?;
                    if a.attachment(2412)
                        && r.earth > 0
                        && actor_mut(s, h).roll(catalog::slow_chance(r.earth))
                    {
                        s.pct_update(r.key.ok_or("PCT Bash key missing")?, |cell| {
                            cell.slow_remaining = catalog::SLOW_DURATION;
                            cell.slow_power = catalog::slow_power(r.earth, r.optic);
                            Ok(())
                        })?;
                    }
                }
            }
        }
    }
    if let Some(pet) = p.recipient() {
        s.battle.push(
            s.clock.ticks(),
            crate::battle::Kind::PetHit {
                pet,
                target: r.target,
                amount,
                outgoing: true,
            },
        );
    }
    feedback::settle(s, r.target)?;
    Ok(true)
}
pub(super) fn validate_checkpoint(cp: &Checkpoint, scene: u64) -> Result<(), String> {
    let field = cp.puppetmaster_circuits;
    cp.puppetmaster_circuits
        .expanded(&cp.mixed.circuits)
        .validate(&cp.puppetmaster_feedback.expanded(&cp.mixed.feedback))?;
    if !field.adopted() {
        return Ok(());
    }
    if !cp.puppetmaster_feedback.adopted() || !cp.puppetmaster_rewards.starter_earned() {
        return Err("PCT requires prior earned PFD adoption".into());
    }
    if field.scene != 0 && (field.scene != scene || field.population != cp.area_identity) {
        return Err("PCT population differs".into());
    }
    for cell in cp.pct_cells().iter().filter(|c| c.key.is_some()) {
        if cp.pfd_cell(cell.key.unwrap()).is_none() {
            return Err("PCT status names a retired lifetime".into());
        }
        if cell.stun_remaining > 0
            && !matches!(
                cell.key.unwrap().target,
                Target::Friendly(Recipient::Player | Recipient::Companion(_))
            )
        {
            return Err("PCT separate Stun must name a hero or companion".into());
        }
    }
    for h in [false, true] {
        let a = if h { field.hostile } else { field.player };
        let p = if h {
            cp.pets.hostile()
        } else {
            cp.pets.player()
        };
        if a.generation == 0 {
            if p.pending().is_some_and(|q| owns_checkpoint(cp, h, q)) {
                return Err("Unbound PCT cannot own pending action".into());
            }
            continue;
        }
        let mut config = cp.puppetmaster;
        if h {
            let (head, frame) =
                pup::assembly_from_profile(p.profile_reference().map_or(0, |r| r.id))
                    .ok_or("PCT hostile profile missing")?;
            config = pup::State::default();
            config.configure(head, frame, 63, 15, false)?;
        }
        if !p.alive()
            || !a.bound(p, config.assembly())
            || a.scene != 0 && (a.scene != scene || a.population != cp.area_identity)
        {
            return Err("PCT source binding differs".into());
        }
        if a.pulse.is_some_and(|pulse| {
            !config.attachment(2267)
                || config.effective_caps(p.level()).mp == 0
                || pulse.paid_hp
                    > puppetmaster_effects_actions::configured_caps(
                        config,
                        p.level(),
                        cp.puppetmaster_effects.adopted(),
                    )
                    .hp / 2
        }) {
            return Err("PCT pulse lacks eligible paid source capacity".into());
        }
        match (a.pending, p.pending()) {
            (Some(r), Some(q)) => {
                if !owns_checkpoint(cp, h, q)
                    || r.action != q.action
                    || r.target != q.target
                    || r.generation != q.generation
                    || r.scene != q.scene
                    || q.paid_mp != r.paid_mp
                    || q.paid_tp != 0
                    || !r.bound(p, config.assembly())
                    || r.key.is_some_and(|key| cp.pfd_cell(key).is_none())
                    || r.optic != puppetmaster_effects_actions::optic(config) as u8
                {
                    return Err("PCT differs from actual paid PET channel".into());
                }
                let old = if h {
                    cp.puppetmaster.hostile
                } else {
                    cp.puppetmaster.player
                };
                let effect = if h {
                    cp.puppetmaster_effects.hostile
                } else {
                    cp.puppetmaster_effects.player
                };
                let feedback = if h {
                    cp.puppetmaster_feedback.hostile
                } else {
                    cp.puppetmaster_feedback.player
                };
                if old.pending.is_some()
                    || effect.augment.is_some()
                    || feedback.pending.is_some()
                    || feedback.channel.is_some()
                {
                    return Err("PCT action cannot borrow frozen policy receipts".into());
                }
                match r.kind {
                    ReceiptKind::Spell => {
                        let action = Action::decode(r.action).ok_or("PCT spell action unknown")?;
                        let merits = if !h
                            && cp.career.main() == Some(crate::jobs::Job::Puppetmaster)
                            && pup::effective_level(cp.career) >= 75
                        {
                            cp.puppetmaster_rewards.merits()
                        } else {
                            Merits::default()
                        };
                        if !action.spell()
                            || matches!(action, Action::Protect | Action::Shell | Action::Haste)
                            || q.windup != action.windup()
                            || old.spell_clock == 0
                            || !old::eligible_action(config, action, p.level(), merits, h)
                            || !old::permitted_target(p, action, r.target)
                            || r.conserver != config.attachment(2268)
                            || r.channeler != config.attachment(2327)
                            || r.ice_maker != config.attachment(2410)
                        {
                            return Err(
                                "PCT spell eligibility, timing or captured modifiers differ".into(),
                            );
                        }
                    }
                    ReceiptKind::Timed => {
                        let row = catalog::timed(r.action).ok_or("PCT timed action missing")?;
                        if q.windup != catalog::WINDUP
                            || row.attachment.is_some_and(|id| !config.attachment(id))
                            || row.clock == Clock::Bash && config.frame() != Frame::Valoredge
                            || matches!(row.clock, Clock::Strobe | Clock::Flash | Clock::Bash)
                                && !old::permitted_target(p, Action::Melee, r.target)
                        {
                            return Err("PCT timed eligibility or timing differs".into());
                        }
                    }
                }
            }
            (None, Some(q)) if !owns_checkpoint(cp, h, q) => {}
            (None, None) => {}
            _ => return Err("PCT typed payment missing".into()),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn setup(frame: Frame, ids: &[u16]) -> Authority {
        let mut a = old::fixture(75);
        for component in [
            crate::puppetmaster_rewards::Component::ValoredgeKit,
            crate::puppetmaster_rewards::Component::StormwakerKit,
        ] {
            a.state
                .puppetmaster_rewards
                .acquire_component(component)
                .unwrap();
        }
        let head = match frame {
            Frame::Valoredge => pup::Head::Valoredge,
            Frame::Stormwaker => pup::Head::Stormwaker,
            _ => pup::Head::Harlequin,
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
        for _ in 0..400 {
            a.state.puppetmaster.award_skill(0, 75);
            a.state.puppetmaster.award_skill(2, 75);
        }
        a.state.puppetmaster_effects.adopt();
        a.state.puppetmaster_triggers.adopt();
        a.state.puppetmaster_feedback.adopt();
        a.state.puppetmaster_circuits.adopt();
        assert!(a.use_puppetmaster_ability(pup::Ability::Activate).unwrap());
        let target = Target::Enemy(a.state.practice.unwrap().opponent.npc_id());
        let (scene, pop) = pet_actions::scene(&a.state);
        let pos = pet_actions::target_position(&a.state, target).unwrap() + Vec3::X;
        assert!(a.state.pets.player_mut().place(scene, pop, pos, 0.));
        assert!(a.state.pets.player_mut().set_target(Some(target)));
        assert!(a
            .state
            .pets
            .player_mut()
            .set_order(crate::pets::Order::Attack));
        feedback::reconcile(&mut a.state).unwrap();
        reconcile(&mut a.state).unwrap();
        a
    }
    fn finish(a: &mut Authority) {
        let ticks = a.state.pets.player().pending().unwrap().remaining;
        for _ in 0..ticks {
            a.state.clock.tick();
            a.state.pets.player_mut().tick();
            old::tick(&mut a.state).unwrap();
            feedback::tick(&mut a.state).unwrap();
            tick(&mut a.state).unwrap();
        }
        let q = a.state.pets.player_mut().take_ready_action().unwrap();
        let p = a.state.pets.player();
        assert!(old::impact(&mut a.state, false, p, q).unwrap());
    }
    #[test]
    fn puppetmaster_circuits_full_quote_gates_before_proc_or_ice_payment() {
        let mut a = setup(Frame::Stormwaker, &[2268, 2327, 2410, 2353]);
        assert!(a.state.puppetmaster.player.maneuver(1, false));
        let q = quote_spell(&a.state, false, Action::Fire).unwrap();
        assert_eq!(q.quoted_mp, 19);
        let cost = a.state.pets.player().mp() - (q.quoted_mp - 1);
        a.state.pets.player_mut().spend_mp(cost);
        let target = a.state.pets.player().target().unwrap();
        let before = a.checkpoint();
        assert!(!begin_spell(&mut a.state, false, Action::Fire, target).unwrap());
        assert_eq!(a.checkpoint(), before);
    }
    #[test]
    fn puppetmaster_circuits_actual_conserve_payment_owns_proof_without_legacy_receipts() {
        let mut a = setup(Frame::Stormwaker, &[2268, 2327, 2410, 2353]);
        assert!(a.state.puppetmaster.player.maneuver(1, false));
        let quote = quote_spell(&a.state, false, Action::Fire).unwrap();
        let seed = (1..10000)
            .find(|rng| quote.pay(*rng).unwrap().saving > 0)
            .unwrap();
        a.state.puppetmaster_circuits.player.rng = seed;
        let target = a.state.pets.player().target().unwrap();
        let mp = a.state.pets.player().mp();
        assert!(begin_spell(&mut a.state, false, Action::Fire, target).unwrap());
        let paid = a.state.puppetmaster_circuits.player.pending.unwrap();
        assert_eq!(paid.kind, ReceiptKind::Spell);
        assert!(paid.paid_mp < paid.quoted_mp);
        assert_eq!(a.state.pets.player().mp(), mp - paid.paid_mp);
        assert_eq!(a.state.puppetmaster.player.stacks(1), 0);
        assert!(a.state.puppetmaster.player.pending.is_none());
        assert!(a.state.puppetmaster_effects.player.augment.is_none());
        assert!(a.state.puppetmaster_feedback.player.channel.is_none());
        let cp = a.checkpoint();
        let scene = pet_actions::scene(&a.state).0;
        old::validate_checkpoint(&cp, scene).unwrap();
        feedback::validate_checkpoint(&cp, scene).unwrap();
        validate_checkpoint(&cp, scene).unwrap();
        let mut forged = cp.clone();
        forged
            .puppetmaster_circuits
            .player
            .pending
            .as_mut()
            .unwrap()
            .saving = 0;
        assert!(validate_checkpoint(&forged, scene).is_err());
    }
    #[test]
    fn puppetmaster_circuits_converter_pays_through_skin_then_exact_finite_capped_pulses() {
        let mut a = setup(Frame::Stormwaker, &[2267]);
        let own = self_target(&a.state, false).unwrap();
        let cap = old::effective_caps(&a.state, a.state.pets.player()).mp;
        a.state.pets.player_mut().spend_mp(cap);
        assert!(a
            .state
            .pets
            .player_mut()
            .apply_benefit(crate::pets::Benefit {
                spell: Some(Spell::Stoneskin),
                remaining: 3000,
                pool: 100
            }));
        let hp = a.state.pets.player().hp();
        assert!(begin_timed(&mut a.state, false, 464, own).unwrap());
        assert_eq!(a.state.pets.player().hp(), hp - hp / 2);
        assert_eq!(a.state.pets.player().benefit(Spell::Stoneskin).pool, 100);
        assert_eq!(a.state.pets.player().mp(), 0);
        finish(&mut a);
        assert_eq!(a.state.pets.player().mp(), 0);
        assert_eq!(
            a.state.puppetmaster_circuits.player.pulse.unwrap().total,
            hp / 2
        );
        for _ in 0..179 {
            tick(&mut a.state).unwrap();
        }
        assert_eq!(a.state.pets.player().mp(), 0);
        tick(&mut a.state).unwrap();
        let first = (hp / 2) / 10;
        assert_eq!(a.state.pets.player().mp(), first);
        a.state.pets.player_mut().restore_mp_capped(cap, cap);
        for _ in 0..1620 {
            tick(&mut a.state).unwrap();
        }
        assert!(a.state.puppetmaster_circuits.player.pulse.is_none());
        assert_eq!(a.state.pets.player().mp(), cap);
        a.state.pets.player_mut().spend_mp(50);
        for _ in 0..180 {
            tick(&mut a.state).unwrap();
        }
        assert_eq!(a.state.pets.player().mp(), cap - 50);
    }
    #[test]
    fn puppetmaster_circuits_timed_clocks_are_independent_and_skin_is_fixed100() {
        let mut a = setup(Frame::Valoredge, &[2250, 2238]);
        assert!(a.state.puppetmaster.player.maneuver(3, false));
        let own = self_target(&a.state, false).unwrap();
        assert!(begin_timed(&mut a.state, false, 462, own).unwrap());
        assert_eq!(
            a.state.puppetmaster_circuits.player.clocks[Clock::Strobe.index()],
            0
        );
        finish(&mut a);
        assert_eq!(a.state.pets.player().benefit(Spell::Stoneskin).pool, 100);
        while a.state.pets.player().recovery() > 0 {
            a.state.pets.player_mut().tick();
            tick(&mut a.state).unwrap();
        }
        assert!(a.state.puppetmaster.player.maneuver(0, false));
        let target = a.state.pets.player().target().unwrap();
        assert!(begin_timed(&mut a.state, false, 460, target).unwrap());
        assert!(a.state.puppetmaster_circuits.player.clocks[Clock::Shield.index()] > 0);
        assert_eq!(
            a.state.puppetmaster_circuits.player.clocks[Clock::Strobe.index()],
            1800
        );
        assert_eq!(a.state.puppetmaster.player.attachment_clock, 0);
    }
    #[test]
    fn puppetmaster_circuits_following_self_intent_uses_one_check_without_fake_world_key() {
        let mut a = setup(Frame::Valoredge, &[2250, 2323]);
        assert!(a.state.puppetmaster.player.maneuver(3, false));
        let target = a.state.pets.player().target().unwrap();
        feedback::retire_target(&mut a.state, target).unwrap();
        let mut r = a.state.practice.unwrap();
        r.finish(crate::practice::Outcome::Stopped);
        store_control_round(&mut a.state, r).unwrap();
        a.state
            .pets
            .player_mut()
            .set_order(crate::pets::Order::Follow);
        feedback::reconcile(&mut a.state).unwrap();
        let burdens = a.state.puppetmaster.player.burdens;
        assert!(old::begin_ready_action(&mut a.state, false).unwrap());
        let paid = a.state.puppetmaster_circuits.player.pending.unwrap();
        assert_eq!(paid.action, 462);
        assert!(paid.key.is_none());
        assert!(a
            .state
            .puppetmaster_feedback
            .cells
            .iter()
            .all(|c| c.key.is_none()));
        assert_eq!(a.state.puppetmaster.player.burdens, burdens.map(|n| n + 1));
        assert_eq!(a.state.puppetmaster_feedback.player.decision_clock, 60);
        let before = a.checkpoint();
        assert!(old::begin_ready_action(&mut a.state, false).unwrap());
        assert_eq!(a.checkpoint(), before);
    }
}
