//! Actual paid Charm against used native owners. Prior Bard/BST75 training and a
//! typed parked overflow life are analytical prerequisites; Charm, its retries
//! and the following frames are actual commands. No mixed entry, Host
//! persistence, mandatory return or job admission is claimed.
use super::ambient_pet_tests::{fixture, send, step, PEER, SOURCE};
use super::*;
use crate::{
    beastmaster::Ability,
    native_owners::{Body, Owner, View},
    pets::Command as PetCommand,
    poison::Poison,
    practice::{Opponent, Round},
};

#[derive(Clone, Copy, PartialEq)]
enum Source {
    Primary,
    Legacy,
    Overflow,
}

fn insert(state: &mut State, body: Body) -> bool {
    let area = state.area.as_ref().unwrap();
    let world = (area.binding().scene, area.identity());
    let mut owners = state.mixed.owners.clone();
    let inserted = owners.insert(
        body,
        world,
        View {
            primary: state.practice,
            poison: state.poison,
            group: &state.battle_group,
            ambient: &state.ambient,
        },
    );
    if inserted == Ok(true) {
        state.mixed.owners = owners;
        true
    } else {
        false
    }
}

/// Make the owner policy used with one parked overflow life the Charm must
/// never disturb. Optionally move the parked legacy source into overflow.
fn used(source: Source) -> (Authority, u32) {
    let (mut h, _) = fixture(source == Source::Primary);
    if source == Source::Overflow {
        let (round, poison) = h.state.ambient.take_body(SOURCE).unwrap();
        assert!(insert(&mut h.state, Body { round, poison }));
    }
    let candidates: Vec<_> = h
        .state
        .area
        .as_ref()
        .unwrap()
        .actors()
        .iter()
        .filter(|actor| actor.role == crate::area::Role::Hostile)
        .map(|actor| actor.id)
        .filter(|id| ![SOURCE, PEER].contains(id) && h.state.area_combat.available(*id))
        .collect();
    let career = h.state.career;
    let hp = h.state.health.hp;
    let bystander = candidates
        .into_iter()
        .find(|id| {
            let Ok(mut round) = Round::for_career(Opponent::Area(*id), hp, career) else {
                return false;
            };
            round.park_player();
            insert(
                &mut h.state,
                Body {
                    round,
                    poison: Poison::default(),
                },
            )
        })
        .expect("a loaded ordinary hostile bystander");
    assert!(h.state.mixed.owners.used());
    h.state.validate_native_owners().unwrap();
    let owner = h.state.native_body(SOURCE).unwrap().unwrap().owner;
    match source {
        Source::Primary => assert_eq!(owner, Owner::Practice),
        Source::Legacy => assert!(matches!(owner, Owner::AmbientLegacy(_))),
        Source::Overflow => assert!(matches!(owner, Owner::AmbientOverflow(_))),
    }
    (h, bystander)
}

fn charm(source: Source) {
    let (mut h, bystander) = used(source);
    let mut success = false;
    for _ in 0..8 {
        assert!(send(&mut h, Command::SelectTarget(Some(SOURCE))));
        assert_eq!(h.state.beastmaster_ability_blocker(Ability::Charm), None);
        let original = h.state.practice.unwrap();
        let peer = h.state.native_body(PEER).unwrap().unwrap().body;
        let third = h.state.native_body(bystander).unwrap().unwrap();
        let charmed = h.state.native_body(SOURCE).unwrap().unwrap().body.round;
        let population = h.state.area_combat;
        let motion = h.state.area_motion.encode();
        let resources = (
            h.state.career,
            h.state.wallet,
            h.state.inventory,
            h.state.health.hp,
            h.state.magic.mana,
            h.state.tactical.amount(),
        );
        assert!(send(&mut h, Command::UseBeastmasterAbility(Ability::Charm)));
        assert!(h.state.beastmaster.recast(Ability::Charm) > 0);
        if !h.state.pets.player().alive() {
            // Failed attempts keep their payment; retry on ordinary frames.
            let remaining = h.state.beastmaster.recast(Ability::Charm);
            step(&mut h, remaining);
            continue;
        }
        success = true;
        let pet = h.state.pets.player();
        assert_eq!(pet.source_actor(), Some(SOURCE));
        assert_eq!(pet.hp(), charmed.enemy_hp);
        // The lease is now the source's sole owner.
        assert!(h.state.native_body(SOURCE).unwrap().is_none());
        assert!(h.state.round_for_actor(SOURCE).is_none());
        assert!(h.state.encounter_target_blocker(SOURCE).is_some());
        assert_ne!(h.state.selected_target, Some(SOURCE));
        if source == Source::Primary {
            // Focus passes to the first live canonical successor (the legacy
            // peer) with the player's actual paid recovery; no new life.
            let mut expected = peer.round;
            expected.carry_player_from(original);
            assert_eq!(h.state.practice, Some(expected));
            assert_eq!(h.state.poison, peer.poison);
            assert_eq!(h.state.auto_attack, None);
        } else {
            assert_eq!(h.state.practice, Some(original));
            assert_eq!(h.state.native_body(PEER).unwrap().unwrap().body, peer);
        }
        // Overflow slot indices are sortable positions, not identities.
        let kept = h.state.native_body(bystander).unwrap().unwrap();
        assert_eq!(kept.body, third.body);
        assert!(matches!(kept.owner, Owner::AmbientOverflow(_)));
        assert_eq!(h.state.native_bodies().unwrap().len(), 2);
        // Charm neither wins nor stops the leased population record.
        assert_eq!(h.state.area_combat, population);
        assert!(h.state.area_combat.available(SOURCE));
        assert_eq!(h.state.area_motion.encode(), motion);
        assert_eq!(
            (
                h.state.career,
                h.state.wallet,
                h.state.inventory,
                h.state.health.hp,
                h.state.magic.mana,
                h.state.tactical.amount(),
            ),
            resources,
            "Charm transfer grants no reward or resource"
        );
        h.state.validate_native_owners().unwrap();
        // Repeated frame settlement is idempotent for the transferred source.
        let lifetime = pet.lifetime();
        step(&mut h, 1);
        assert_eq!(h.state.pets.player().source_actor(), Some(SOURCE));
        assert_eq!(h.state.pets.player().lifetime(), lifetime - 1);
        assert!(h.state.native_body(SOURCE).unwrap().is_none());
        assert_eq!(h.state.native_bodies().unwrap().len(), 2);
        h.state.validate_native_owners().unwrap();

        // Retail active return: dismissing the live Charmed pet returns its
        // source to combat with the exact current HP and player enmity. It
        // is never a new full-HP life, a reward or a refund, and the other
        // owners and the player's focus are untouched.
        let owners = h.state.native_bodies().unwrap();
        let focus = h.state.practice;
        let resources = (
            h.state.career,
            h.state.wallet,
            h.state.inventory,
            h.state.magic.mana,
            h.state.tactical.amount(),
        );
        let pet_hp = h.state.pets.player().hp();
        assert!(pet_hp > 0);
        assert!(send(&mut h, Command::PetOrder(PetCommand::Dismiss)));
        assert!(!h.state.pets.player().present());
        assert_eq!(h.state.pets.player().source_actor(), None);
        let back = h.state.native_body(SOURCE).unwrap().unwrap();
        assert!(back.body.round.active());
        assert_eq!(back.body.round.enemy_hp, pet_hp, "exact current HP");
        assert!(h.state.area_combat.available(SOURCE));
        assert_eq!(h.state.native_bodies().unwrap().len(), owners.len() + 1);
        for row in &owners {
            assert_eq!(
                h.state.native_body(row.body.actor()).unwrap().unwrap().body,
                row.body
            );
        }
        assert_eq!(h.state.practice, focus, "the player keeps its live focus");
        assert!(h
            .state
            .enmity_view()
            .is_some_and(|v| v.membership(SOURCE) != 0));
        assert_eq!(
            (
                h.state.career,
                h.state.wallet,
                h.state.inventory,
                h.state.magic.mana,
                h.state.tactical.amount(),
            ),
            resources,
            "active return neither rewards nor refunds"
        );
        h.state.validate_native_owners().unwrap();
        step(&mut h, 1);
        assert!(h
            .state
            .native_body(SOURCE)
            .unwrap()
            .is_some_and(|b| b.body.round.active()));
        h.state.validate_native_owners().unwrap();
        break;
    }
    assert!(success, "bounded genuine paid Charm retries must succeed");
}

#[test]
fn native_charm_primary_source_transfers_lease_and_promotes_live_successor() {
    charm(Source::Primary);
}

#[test]
fn native_charm_parked_legacy_source_transfers_without_touching_overflow() {
    charm(Source::Legacy);
}

#[test]
fn native_charm_overflow_source_transfers_and_releases_capacity() {
    charm(Source::Overflow);
}

#[test]
fn native_charm_pet_hate_overflow_covers_complete_union() {
    let (mut h, _) = used(Source::Legacy);
    // Actual paid Charm with bounded retries yields a live placed pet.
    let mut charmed = false;
    for _ in 0..8 {
        assert!(send(&mut h, Command::SelectTarget(Some(SOURCE))));
        assert!(send(&mut h, Command::UseBeastmasterAbility(Ability::Charm)));
        if h.state.pets.player().alive() {
            charmed = true;
            break;
        }
        let remaining = h.state.beastmaster.recast(Ability::Charm);
        step(&mut h, remaining);
    }
    assert!(charmed);
    let lives = super::native_owner_lifecycle_tests::overflow_lives(&mut h, 14);
    for id in &lives {
        pet_hate!(h.state).enmity_claim(*id, 1, 1).unwrap();
    }
    assert!(
        h.state
            .mixed
            .pets
            .hate_count(crate::pets::expanded::Side::Player)
            > 0
    );
    assert!(lives.iter().all(|id| h.state.pet_enmity_score(*id) > 0));
    // Retention drops exactly the retired targets across both lanes.
    let (kept, dropped) = lives.split_at(7);
    pet_hate!(h.state).retain_enemies(kept);
    assert!(kept.iter().all(|id| h.state.pet_enmity_score(*id) > 0));
    assert!(dropped.iter().all(|id| h.state.pet_enmity_score(*id) == 0));
}
