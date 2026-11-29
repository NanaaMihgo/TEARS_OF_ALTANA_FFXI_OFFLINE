//! Departure over actual same-area native owners with paid native TP. Typed
//! bodies are analytical prerequisites; Host travel and disk Continue are not
//! claimed here.
use crate::authority::mixed_native_codec::tests::used;

#[test]
fn native_departure_settles_every_life_once_and_keeps_used_empty_history() {
    let (mut host, ids, scene) = used();
    assert_eq!(host.state.native_bodies().unwrap().len(), 3);
    let resources = (
        host.state.career,
        host.state.progression,
        host.state.wallet,
        host.state.inventory,
        host.state.magic.mana,
        host.state.tactical.amount(),
        host.state.health.hp,
    );
    let events = host.state.battle.entries().clone();
    host.state.depart_native().unwrap();
    // Every life ended Stopped: recovery timer and home withdrawal, no reward.
    for id in &ids[..3] {
        assert_eq!(
            host.state.area_combat.remaining(*id),
            Some(crate::area_combat::RECOVERY)
        );
        assert_eq!(
            host.state.area_motion.pose(*id).unwrap().phase,
            crate::area_motion::Phase::Returning
        );
        assert!(host.state.native_body(*id).unwrap().is_none());
    }
    assert!(host.state.native_bodies().unwrap().is_empty());
    assert_eq!(host.state.practice, None);
    assert_eq!(host.state.poison, Default::default());
    assert_eq!(host.state.selected_target, None);
    assert_eq!(host.state.mixed.tp.amount(ids[1]), None);
    assert_eq!(host.state.mixed.tp.world(), None, "explicit TP departure");
    assert!(
        host.state.mixed.owners.used(),
        "used-empty history persists"
    );
    assert!(host.state.mixed.used());
    assert_eq!(
        (
            host.state.career,
            host.state.progression,
            host.state.wallet,
            host.state.inventory,
            host.state.magic.mana,
            host.state.tactical.amount(),
            host.state.health.hp,
        ),
        resources,
        "departure neither rewards nor refunds"
    );
    assert_eq!(host.state.battle.entries(), &events);
    host.state.validate_native_owners().unwrap();
    // Idempotent.
    let departed = host.checkpoint();
    host.state.depart_native().unwrap();
    assert_eq!(host.checkpoint(), departed);
    // The used-empty history round-trips through the envelope.
    let bytes = departed.encode_mixed(scene).unwrap();
    let mut cold = departed.clone();
    cold.data_mut().mixed = Default::default();
    cold.decode_mixed(&bytes, scene).unwrap();
    assert_eq!(cold, departed);
}

#[test]
fn native_departure_leaves_unused_policy_untouched() {
    let mut host =
        crate::authority::ambient_tests::configured_sleep_with_homes(35, true, false, None);
    let before = host.checkpoint();
    host.state.depart_native().unwrap();
    assert_eq!(host.checkpoint(), before);
}
