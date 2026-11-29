//! Native effect retirement against actual same-area owners. Typed native
//! bodies are analytical prerequisites; these cases do not admit mixed entry,
//! settle owners, or claim a Host persistence envelope.
use super::*;
use crate::{
    native_owners::{Body, View},
    poison::Poison,
    practice::{Opponent, Outcome, Round},
};

fn fixture() -> (Authority, Vec<u32>) {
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
    assert!(ids.len() >= 3);
    let career = host.state.career;
    host.state.practice =
        Some(Round::for_career(Opponent::Area(ids[0]), host.state.health.hp, career).unwrap());
    for actor in [ids[1], ids[2]] {
        let mut round =
            Round::for_career(Opponent::Area(actor), host.state.health.hp, career).unwrap();
        round.park_player();
        let area = host.state.area.as_ref().unwrap();
        assert!(host
            .state
            .mixed
            .owners
            .insert(
                Body {
                    round,
                    poison: Poison::default(),
                },
                (area.binding().scene, area.identity()),
                View {
                    primary: host.state.practice,
                    poison: host.state.poison,
                    group: &host.state.battle_group,
                    ambient: &host.state.ambient,
                },
            )
            .unwrap());
    }
    host.state.validate_native_owners().unwrap();
    (host, ids)
}

fn world(state: &State) -> (u64, u64) {
    let area = state.area.as_ref().unwrap();
    (area.binding().scene, area.identity())
}

/// Adopt and prepare native TP, then pay real credit to two native lives.
fn paid_tp(state: &mut State, ids: &[u32]) {
    let rounds = state.try_combat_rounds().unwrap();
    let context = crate::native_tp::Context {
        world: world(state),
        owners: &rounds,
    };
    let mut tp = crate::native_tp::Book::default();
    tp.adopt_checked(
        context,
        crate::native_tp::Legacy {
            career: state.career,
            samurai: &state.samurai,
            dark_magic: &state.dark_magic,
        },
    )
    .unwrap();
    tp.prepare_checked(context).unwrap();
    assert_eq!(tp.credit(context, ids[1], 300).unwrap(), 300);
    assert_eq!(tp.credit(context, ids[2], 500).unwrap(), 500);
    state.mixed.tp = tp;
}

fn finish(state: &mut State, actor: u32) -> Round {
    let mut round = state.native_body(actor).unwrap().unwrap().body.round;
    round.finish(Outcome::Stopped);
    state.store_native_round(round).unwrap();
    state.area_combat.resolve(Some(round));
    round
}

#[test]
fn native_retirement_removes_only_target_effects_and_keeps_owner_population_and_resources() {
    let (mut host, ids) = fixture();
    paid_tp(&mut host.state, &ids);
    let ended = finish(&mut host.state, ids[1]);
    let peer = host.state.native_body(ids[2]).unwrap().unwrap();
    let primary = host.state.practice;
    let population = host.state.area_combat;
    let resources = (
        host.state.career,
        host.state.progression,
        host.state.wallet,
        host.state.tactical.amount(),
        host.state.magic.mana,
        host.state.clock,
    );
    let events = host.state.battle.entries().clone();

    retire_target(&mut host.state, ids[1]).unwrap();

    assert_eq!(host.state.mixed.tp.amount(ids[1]), None);
    assert_eq!(host.state.mixed.tp.amount(ids[2]), Some(500));
    assert_eq!(host.state.mixed.tp.world(), Some(world(&host.state)));
    // Retirement removes no owner, population or primary focus itself.
    assert_eq!(
        host.state.native_body(ids[1]).unwrap().unwrap().body.round,
        ended
    );
    assert_eq!(host.state.native_body(ids[2]).unwrap().unwrap(), peer);
    assert_eq!(host.state.practice, primary);
    assert_eq!(host.state.area_combat, population);
    assert_eq!(
        (
            host.state.career,
            host.state.progression,
            host.state.wallet,
            host.state.tactical.amount(),
            host.state.magic.mana,
            host.state.clock,
        ),
        resources,
        "retirement neither refunds nor rewards"
    );
    assert_eq!(
        host.state.battle.entries(),
        &events,
        "no actual cancellation existed, so none is emitted"
    );
    host.state.validate_native_owners().unwrap();

    let retired = host.checkpoint();
    retire_target(&mut host.state, ids[1]).unwrap();
    assert_eq!(
        host.checkpoint(),
        retired,
        "repeated retirement is idempotent"
    );
    assert_eq!(host.state.battle.entries(), &events);
}

#[test]
fn native_retirement_structural_failure_publishes_nothing() {
    let (mut host, ids) = fixture();
    paid_tp(&mut host.state, &ids);
    finish(&mut host.state, ids[1]);

    // Unknown native identity: refuse before any domain is staged.
    let before = host.checkpoint();
    assert!(retire_target(&mut host.state, u32::MAX).is_err());
    assert_eq!(host.checkpoint(), before);

    // An orphaned paid TP row behind a removed owner is a structural failure:
    // nothing, including the requested target's own row, may be published.
    assert!(host.state.mixed.owners.retire(ids[2]));
    let before = host.checkpoint();
    let events = host.state.battle.entries().clone();
    assert!(retire_target(&mut host.state, ids[1]).is_err());
    assert_eq!(host.checkpoint(), before);
    assert_eq!(host.state.mixed.tp.amount(ids[1]), Some(300));
    assert_eq!(host.state.mixed.tp.amount(ids[2]), Some(500));
    assert_eq!(host.state.battle.entries(), &events);
}

#[test]
fn native_retirement_without_used_owner_effects_is_a_no_op() {
    let (mut host, ids) = fixture();
    finish(&mut host.state, ids[1]);
    let before = host.checkpoint();
    retire_target(&mut host.state, ids[1]).unwrap();
    assert_eq!(host.checkpoint(), before);
}
