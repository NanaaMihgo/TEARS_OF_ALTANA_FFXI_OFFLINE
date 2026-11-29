//! Composite envelope proofs over actual same-area native owners. Typed bodies
//! and paid native TP are analytical prerequisites; this is not Host save
//! admission or disk Continue evidence.
use super::*;
use crate::{
    native_owners::{Body, View},
    poison::Poison,
    practice::{Opponent, Round},
};

pub(in crate::authority) fn used() -> (Authority, Vec<u32>, u64) {
    let mut host =
        crate::authority::ambient_tests::configured_sleep_with_homes(35, true, false, None);
    let ids: Vec<_> = host
        .state
        .area
        .as_ref()
        .unwrap()
        .actors()
        .iter()
        .filter(|actor| actor.role == crate::area::Role::Hostile)
        .map(|actor| actor.id)
        .collect();
    let career = host.state.career;
    host.state.practice =
        Some(Round::for_career(Opponent::Area(ids[0]), host.state.health.hp, career).unwrap());
    let area = host.state.area.as_ref().unwrap();
    let world = (area.binding().scene, area.identity());
    // Poison needs the learned dagger study; TP below covers paid state.
    for actor in [ids[1], ids[2]] {
        let mut round =
            Round::for_career(Opponent::Area(actor), host.state.health.hp, career).unwrap();
        round.park_player();
        let poison = Poison::default();
        assert!(host
            .state
            .mixed
            .owners
            .insert(
                Body { round, poison },
                world,
                View {
                    primary: host.state.practice,
                    poison: host.state.poison,
                    group: &host.state.battle_group,
                    ambient: &host.state.ambient,
                },
            )
            .unwrap());
    }
    // Paid native TP on the two overflow lives: a real non-owner component.
    let rounds = host.state.try_combat_rounds().unwrap();
    let context = crate::native_tp::Context {
        world,
        owners: &rounds,
    };
    let mut tp = crate::native_tp::Book::default();
    tp.adopt_checked(
        context,
        crate::native_tp::Legacy {
            career: host.state.career,
            samurai: &host.state.samurai,
            dark_magic: &host.state.dark_magic,
        },
    )
    .unwrap();
    tp.prepare_checked(context).unwrap();
    tp.credit(context, ids[1], 300).unwrap();
    tp.credit(context, ids[2], 700).unwrap();
    host.state.mixed.tp = tp;
    host.state.validate_native_owners().unwrap();
    (host, ids, world.0)
}

#[test]
fn mixed_envelope_round_trips_used_history_exactly() {
    let (host, ids, scene) = used();
    let cp = host.checkpoint();
    let bytes = cp.encode_mixed(scene).unwrap();
    let mut cold = cp.clone();
    cold.data_mut().mixed = Default::default();
    cold.decode_mixed(&bytes, scene).unwrap();
    assert_eq!(cold, cp);
    assert_eq!(cold.mixed.tp.amount(ids[1]), Some(300));
    assert_eq!(cold.mixed.tp.amount(ids[2]), Some(700));
    assert_eq!(cold.encode_mixed(scene).unwrap(), bytes);
    let area = host.state.area.as_ref().unwrap();
    cold.validate_native_owners(area).unwrap();
}

#[test]
fn mixed_envelope_refuses_unused_corrupt_and_foreign_input_atomically() {
    let (host, _, scene) = used();
    let cp = host.checkpoint();
    let bytes = cp.encode_mixed(scene).unwrap();
    // Unused history never gets an envelope.
    let mut unused = cp.clone();
    unused.data_mut().mixed = Default::default();
    assert!(unused.encode_mixed(scene).is_err());
    let before = unused.clone();
    let bad = |mutate: &dyn Fn(&mut Vec<u8>)| {
        let mut b = bytes.clone();
        mutate(&mut b);
        let mut target = before.clone();
        assert!(target.decode_mixed(&b, scene).is_err());
        assert_eq!(target, before, "failed decode publishes nothing");
    };
    bad(&|b| b[0] ^= 1); // magic
    bad(&|b| b[8] = 1); // retired V1 / foreign version
    bad(&|b| b[12] = 12); // component count
    bad(&|b| {
        b.pop();
    }); // truncation
    bad(&|b| b.push(0)); // trailing bytes
    bad(&|b| {
        let at = b.len() - 1;
        b[at] ^= 0xff;
    }); // corrupt trailing CRX1 component
        // A foreign scene cannot authenticate world-bound components.
    let mut target = before.clone();
    assert!(target.decode_mixed(&bytes, scene ^ 1).is_err());
    assert_eq!(target, before);
}
