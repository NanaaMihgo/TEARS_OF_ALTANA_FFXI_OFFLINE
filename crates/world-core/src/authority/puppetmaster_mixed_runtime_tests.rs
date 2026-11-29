//! Actual PUP runtime over retained overflow lives. Prior assembly, skill and
//! retired allocation history are analytical fixture inputs. This does not claim
//! a loaded33-body encounter, earned acquisition, Host persistence or admission.
use super::*;
use super::{
    puppetmaster_actions as old, puppetmaster_circuits_actions as circuits,
    puppetmaster_feedback_actions as feedback, puppetmaster_toolkit_actions as toolkit,
};
use crate::{
    pets::Target,
    puppetmaster::Head,
    puppetmaster_feedback::Key,
    puppetmaster_toolkit::{EffectKind, NativeSpell},
    spellbook::Spell,
};

fn retained_target() -> (Authority, Target, Key) {
    let mut a = toolkit::tests::setup(Head::Spiritreaver, &[2263]);
    let target = toolkit::tests::hostile_mage(&mut a);
    // Retained lane residency is constructed through the same checked allocator
    // and coordinated retirement as a sequence of prior target lifetimes. Only
    // the final current PET target survives; there are no orphan native cells.
    a.state.pup_arrive().unwrap();
    feedback::reconcile(&mut a.state).unwrap();
    circuits::reconcile(&mut a.state).unwrap();
    toolkit::reconcile(&mut a.state).unwrap();
    let ids = crate::puppetmaster_feedback::expanded::test_support::catalog_ids();
    let mut retired = Vec::new();
    for id in ids.into_iter().take(32) {
        let key = a.state.pfd_allocate(Target::Enemy(id)).unwrap();
        a.state.pct_ensure(key).unwrap();
        a.state
            .ptk_set_effect(key, EffectKind::EvasionDown, 5, 600)
            .unwrap();
        retired.push(key);
    }
    let key = a.state.pfd_allocate(target).unwrap();
    a.state.pct_ensure(key).unwrap();
    a.state
        .ptk_set_effect(key, EffectKind::EvasionDown, 5, 600)
        .unwrap();
    assert_eq!(a.state.mixed.feedback.len(), 1);
    assert_eq!(a.state.mixed.circuits.len(), 1);
    assert_eq!(a.state.mixed.toolkit.len(), 1);
    for old in retired {
        assert!(a.state.pup_retire_key(old).unwrap());
    }
    assert_eq!(a.state.pfd_cells().len(), 1); //only the current overflow life remains
    assert!(a.state.puppetmaster_feedback.find(key).is_none());
    assert!(a.state.pfd_cell(key).is_some());
    validate(&a);
    (a, target, key)
}

fn validate(a: &Authority) {
    let scene = pet_actions::scene(&a.state).0;
    let cp = a.checkpoint();
    feedback::validate_checkpoint(&cp, scene).unwrap();
    circuits::validate_checkpoint(&cp, scene).unwrap();
    toolkit::validate_checkpoint(&cp, scene).unwrap();
}

fn advance(a: &mut Authority, ticks: u16) {
    for _ in 0..ticks {
        a.state.clock.tick();
        a.state.pets.player_mut().tick();
        a.state.pets.hostile_mut().tick();
        old::tick(&mut a.state).unwrap();
        feedback::tick(&mut a.state).unwrap();
        circuits::tick(&mut a.state).unwrap();
        toolkit::tick(&mut a.state).unwrap();
    }
}

fn cold_fields(a: &mut Authority) {
    let f = a.state.puppetmaster_feedback;
    let c = a.state.puppetmaster_circuits;
    let t = a.state.puppetmaster_toolkit;
    let fx = a.state.mixed.feedback.encode(&f).unwrap();
    let view = f.expanded(&a.state.mixed.feedback);
    let cx = a.state.mixed.circuits.encode(&c, &view).unwrap();
    let tx = a.state.mixed.toolkit.encode(&t, &view).unwrap();
    let (f, fx) = crate::puppetmaster_feedback::expanded::decode(&f.encode(), &fx).unwrap();
    let view = f.expanded(&fx);
    let c = crate::puppetmaster_circuits::Field::decode(&c.encode()).unwrap();
    let cx = crate::puppetmaster_circuits::expanded::Overflow::decode(&cx, &c, &view).unwrap();
    let t = crate::puppetmaster_toolkit::Field::decode(&t.encode()).unwrap();
    let tx = crate::puppetmaster_toolkit::expanded::Overflow::decode(&tx, &t, &view).unwrap();
    a.state.puppetmaster_feedback = f;
    a.state.puppetmaster_circuits = c;
    a.state.puppetmaster_toolkit = t;
    a.state.mixed.feedback = fx;
    a.state.mixed.circuits = cx;
    a.state.mixed.toolkit = tx;
    validate(a);
}

fn finish(a: &mut Authority) -> crate::pets::Pending {
    let remaining = a.state.pets.player().pending().unwrap().remaining;
    advance(a, remaining);
    let source = a.state.pets.player();
    let ready = a.state.pets.player_mut().take_ready_action().unwrap();
    assert!(old::impact(&mut a.state, false, source, ready).unwrap());
    ready
}

#[test]
fn pup_mixed_runtime_actual_paid_native_overflow_receipt_cold_release_once() {
    let (mut a, target, key) = retained_target();
    let mp = a.state.pets.player().mp();
    assert!(toolkit::begin_spell(
        &mut a.state,
        false,
        NativeSpell::Common(Spell::Fire),
        target,
    )
    .unwrap());
    let paid = a.state.puppetmaster_toolkit.player.pending.unwrap();
    assert_eq!(paid.key, Some(key));
    assert_eq!(a.state.pets.player().mp(), mp - paid.paid_mp);
    assert_eq!(
        a.state.pets.player().pending().unwrap().paid_mp,
        paid.paid_mp
    );
    advance(&mut a, 17);
    assert_eq!(
        a.state.puppetmaster_toolkit.player.cadence,
        paid.cadence - 17
    );
    assert_eq!(
        a.state.pets.player().pending().unwrap().remaining,
        paid.windup - 17
    );
    validate(&a);
    let mut cold = toolkit::tests::setup(Head::Spiritreaver, &[2263]);
    cold.state = a.state.clone();
    cold_fields(&mut cold);
    assert_eq!(a.checkpoint(), cold.checkpoint());
    let ready = finish(&mut a);
    assert_eq!(finish(&mut cold), ready);
    assert_eq!(a.checkpoint(), cold.checkpoint());
    assert_eq!(a.state.pets.player().mp(), mp - paid.paid_mp);
    assert!(a.state.puppetmaster_toolkit.player.pending.is_none());
    let before = a.checkpoint();
    let source = a.state.pets.player();
    assert!(old::impact(&mut a.state, false, source, ready).unwrap());
    assert_eq!(
        a.checkpoint(),
        before,
        "consumed receipt cannot resolve twice"
    );
}

#[test]
fn pup_mixed_runtime_retirement_cancels_real_payment_and_preserves_used_arrival() {
    let (mut a, target, key) = retained_target();
    assert!(toolkit::begin_spell(
        &mut a.state,
        false,
        NativeSpell::Common(Spell::Fire),
        target,
    )
    .unwrap());
    advance(&mut a, 17);
    let paid = a.state.puppetmaster_toolkit.player;
    let mp = a.state.pets.player().mp();
    let recovery = a.state.pets.player().recovery();
    // A malformed allocation receipt refuses before cancellation or any change
    // to actual MP, recovery, random continuation or pending work.
    let epoch = a.state.puppetmaster_feedback.next_epoch;
    a.state.puppetmaster_feedback.next_epoch = key.epoch;
    let malformed = a.checkpoint();
    assert!(feedback::retire_target(&mut a.state, target).is_err());
    assert_eq!(a.checkpoint(), malformed);
    a.state.puppetmaster_feedback.next_epoch = epoch;
    feedback::retire_target(&mut a.state, target).unwrap();
    assert!(a.state.pets.player().pending().is_none());
    assert!(a.state.puppetmaster_toolkit.player.pending.is_none());
    assert_eq!(a.state.pets.player().mp(), mp);
    assert_eq!(a.state.pets.player().recovery(), recovery);
    assert_eq!(a.state.puppetmaster_toolkit.player.cadence, paid.cadence);
    assert_eq!(
        a.state.puppetmaster_toolkit.player.conserve_rng,
        paid.conserve_rng
    );
    assert!(a.state.pfd_cell(key).is_none());
    assert!(a.state.pct_cells().iter().all(|c| c.key != Some(key)));
    assert!(a.state.ptk_cells().iter().all(|c| c.key != Some(key)));
    let fresh = feedback::key(&mut a.state, target).unwrap().unwrap();
    assert!(fresh.epoch > key.epoch);
    a.state.pup_arrive().unwrap();
    for world in [
        a.state.mixed.feedback.world(),
        a.state.mixed.circuits.world(),
        a.state.mixed.toolkit.world(),
    ] {
        assert_eq!(world, Some((0, 0)));
    }
    assert!(a.state.mixed.feedback.used());
    assert!(a.state.mixed.circuits.used());
    assert!(a.state.mixed.toolkit.used());
    assert_eq!(a.state.puppetmaster_feedback.next_epoch, epoch + 1);
    assert_eq!(a.state.puppetmaster_toolkit.player.cadence, paid.cadence);
    assert_eq!(a.state.pets.player().mp(), mp);
    // Arrival fields are tested directly here. Current world/actor rebinding is
    // the ordinary next reconcile; Host travel remains independently gated.
    feedback::reconcile(&mut a.state).unwrap();
    circuits::reconcile(&mut a.state).unwrap();
    toolkit::reconcile(&mut a.state).unwrap();
    cold_fields(&mut a);
}

#[test]
fn pup_mixed_runtime_actual_timed_flash_overflow_admission_impact_and_expiry() {
    let (mut base, target, key) = retained_target();
    assert!(base.state.puppetmaster.player.maneuver(6, false));
    let before = base.checkpoint();
    let mut landed = None;
    // Genuine paid attempts at independent prior clock positions permit normal
    // resistance. No random stream, target HP or outcome is overwritten.
    for offset in 0..200 {
        let mut a = toolkit::tests::setup(Head::Spiritreaver, &[2263]);
        a.state = base.state.clone();
        advance(&mut a, offset);
        assert!(circuits::begin_timed(&mut a.state, false, 461, target).unwrap());
        let receipt = a.state.puppetmaster_circuits.player.pending.unwrap();
        assert_eq!(receipt.key, Some(key));
        assert_eq!(a.state.pets.player().pending().unwrap().paid_mp, 0);
        advance(&mut a, 7);
        cold_fields(&mut a);
        finish(&mut a);
        if a.state
            .puppetmaster_circuits
            .expanded(&a.state.mixed.circuits)
            .flash(key)
            > 0
        {
            landed = Some(a);
            break;
        }
    }
    let mut a = landed.expect("actual Flash did not land in bounded paid attempts");
    assert_eq!(
        base.checkpoint(),
        before,
        "independent attempts retain their source"
    );
    assert_eq!(a.state.mixed.circuits.len(), 1);
    assert_eq!(
        a.state
            .puppetmaster_circuits
            .expanded(&a.state.mixed.circuits)
            .flash(key),
        40
    );
    let clocks = a.state.puppetmaster_circuits.player.clocks;
    advance(&mut a, crate::puppetmaster_circuits_catalog::FLASH_DURATION);
    assert_eq!(
        a.state
            .puppetmaster_circuits
            .expanded(&a.state.mixed.circuits)
            .flash(key),
        0
    );
    assert!(a
        .state
        .puppetmaster_circuits
        .expanded(&a.state.mixed.circuits)
        .find(key)
        .is_some());
    for (now, previous) in a
        .state
        .puppetmaster_circuits
        .player
        .clocks
        .into_iter()
        .zip(clocks)
    {
        assert_eq!(
            now,
            previous.saturating_sub(crate::puppetmaster_circuits_catalog::FLASH_DURATION)
        );
    }
    cold_fields(&mut a);
}

#[test]
fn pup_mixed_runtime_key_exhaustion_and_reconcile_failure_are_atomic() {
    let (mut a, target, key) = retained_target();
    assert_eq!(a.state.pfd_key(target), Some(key));
    assert!(a
        .state
        .pfd_key(Target::Friendly(crate::pets::Recipient::Player))
        .is_none());
    a.state.puppetmaster_feedback.next_epoch = u64::MAX;
    let before = a.checkpoint();
    assert!(feedback::key(
        &mut a.state,
        Target::Friendly(crate::pets::Recipient::Player),
    )
    .is_err());
    assert_eq!(a.checkpoint(), before);
    // A structural dependency failure cannot publish actor reconciliation that
    // ran before discovering the mismatched typed-key world.
    a.state.puppetmaster_circuits.population ^= 1;
    let before = a.checkpoint();
    assert!(circuits::reconcile(&mut a.state).is_err());
    assert_eq!(a.checkpoint(), before);
}
