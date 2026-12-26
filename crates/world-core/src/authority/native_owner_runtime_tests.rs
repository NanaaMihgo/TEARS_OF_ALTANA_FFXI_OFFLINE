//! Runtime owner adapters and the supplied checked secondary engine. The128
//! capacity fixture uses real global catalog IDs under an analytical world; it
//! is deliberately NOT a co-location, loaded128-area or earned entry claim.
//! The smaller fixture separately proves actual same-area Context validation.
use super::*;
use crate::{
    native_owners::{Body, Owner, View},
    poison::Poison,
    practice::{Opponent, Outcome, Round},
};

fn small() -> (Authority, Vec<u32>) {
    small_at(35)
}
fn small_at(level: u8) -> (Authority, Vec<u32>) {
    let mut host = ambient_tests::configured(level, true);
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
    // Explicit prior numeric training, not an acquisition/ordinary hit-admission
    // proof. The real frame reprojects Wasp from this live skill ledger.
    let career = host.state.career;
    let dagger = crate::melee_skills::Skill::Dagger;
    assert!(crate::melee_skills::active_cap(career, dagger) >= 5);
    for _ in 0..16_384 {
        if host.state.tactical.skills.raw(dagger) >= 50 {
            break;
        }
        host.state.tactical.skills.train(career, dagger, level);
    }
    assert!(host.state.tactical.skills.raw(dagger) >= 50);
    host.state.tactical.skills.validate(career).unwrap();
    host.state.dagger_study = crate::dagger_study::Study::from_skill_projection(
        host.state.tactical.skills.raw(dagger) / 10,
    );
    assert!(host.state.dagger_study.learned());
    let primary = Round::for_career(
        Opponent::Area(ids[0]),
        host.state.health.hp,
        host.state.career,
    )
    .unwrap();
    host.state.practice = Some(primary);
    (host, ids)
}
fn poison(round: Round, elapsed: usize) -> Poison {
    let mut effect = Poison::default();
    effect.apply(round.opponent, 1000);
    for _ in 0..elapsed {
        assert!(effect.tick().is_none());
    }
    effect
}
fn insert(state: &mut State, id: u32, phase: usize) {
    let mut round = Round::for_career(Opponent::Area(id), state.health.hp, state.career).unwrap();
    round.park_player();
    let world = state
        .area
        .as_ref()
        .map(|area| (area.binding().scene, area.identity()))
        .unwrap();
    let view = View {
        primary: state.practice,
        poison: state.poison,
        group: &state.battle_group,
        ambient: &state.ambient,
    };
    assert!(state
        .mixed
        .owners
        .insert(
            Body {
                round,
                poison: poison(round, phase)
            },
            world,
            view
        )
        .unwrap());
}
fn ordinary_ids() -> Vec<u32> {
    let ids: std::collections::BTreeSet<_> = include_str!("../../content/campaign/enemies.txt")
        .lines()
        .filter_map(|line| {
            let mut words = line.split_whitespace();
            if words.next()? != "spawn" {
                return None;
            }
            words.next()?;
            u32::from_str_radix(words.next()?.strip_prefix("0x")?, 16).ok()
        })
        .collect();
    ids.into_iter()
        .filter(|id| {
            !crate::battle_group::scripted_actor(*id).unwrap()
                && *id != crate::puppetmaster_trial::MENTOR_ACTOR
                && !crate::jobs::Job::ALL
                    .into_iter()
                    .any(|job| crate::limit_break::stars::maat_actor(job) == *id)
        })
        .collect()
}

#[test]
fn native_owner_runtime_complete128_projection_and127_engine_preflight_preserve_order() {
    let (mut host, _) = small();
    let ids = ordinary_ids();
    assert!(ids.len() > 128);
    host.state.practice = Some(
        Round::for_career(
            Opponent::Area(ids[0]),
            host.state.health.hp,
            host.state.career,
        )
        .unwrap(),
    );
    for id in &ids[1..128] {
        insert(&mut host.state, *id, 0);
    }
    let bodies = host.state.native_bodies().unwrap();
    assert_eq!(bodies.len(), 128);
    assert_eq!(bodies[0].owner, Owner::Practice);
    assert!(bodies[1..]
        .iter()
        .all(|body| matches!(body.owner, Owner::AmbientOverflow(_))));
    let all = host.state.try_combat_rounds().unwrap();
    assert_eq!(all.len(), 128);
    assert!(all.iter().all(Option::is_some));
    let mut work = ambient_actions::secondary_rounds(&host.state).unwrap();
    assert_eq!(work.len(), 127);
    assert_eq!(
        work.iter()
            .flatten()
            .map(|round| round.opponent.npc_id())
            .collect::<Vec<_>>(),
        ids[1..128]
    );
    assert!(
        host.state.validate_native_owners().is_err(),
        "global capacity input cannot masquerade as actual loaded same-area content"
    );
    let before = host.checkpoint();
    let mut duplicate = host.state.clone();
    duplicate.practice = all[1];
    let skill_stream = duplicate.tactical.skills;
    assert!(duplicate.try_combat_rounds().is_err());
    assert!(ambient_actions::secondary_rounds(&duplicate).is_err());
    assert_eq!(
        duplicate.tactical.skills, skill_stream,
        "malformed union refuses before accuracy draws"
    );
    let extra = Round::for_career(
        Opponent::Area(ids[128]),
        host.state.health.hp,
        host.state.career,
    )
    .unwrap();
    let mut extra = extra;
    extra.park_player();
    let area = host.state.area.as_ref().unwrap();
    assert!(host
        .state
        .mixed
        .owners
        .insert(
            Body {
                round: extra,
                poison: Poison::default()
            },
            (area.binding().scene, area.identity()),
            View {
                primary: host.state.practice,
                poison: host.state.poison,
                group: &host.state.battle_group,
                ambient: &host.state.ambient
            }
        )
        .is_err());
    assert_eq!(host.checkpoint(), before);
    // Analytical native impact-phase inputs exercise the real supplied slice
    // engine, not root advancement through still-unmigrated source consumers.
    for round in work.iter_mut().flatten() {
        for _ in 0..10_000 {
            if round.enemy_swing == Some(14) {
                break;
            }
            assert_eq!(
                round.tick_events_with_enemy_recovery(true, false, 240),
                [None, None]
            );
        }
        assert_eq!(round.enemy_swing, Some(14));
    }
    let reachable = vec![true; 127];
    let recovery = vec![240; 127];
    let hits = vec![true; 127];
    let slow = vec![false; 127];
    let outgoing = vec![100; 127];
    let pristine = work.clone();
    let draws = std::cell::Cell::new(0usize);
    let refused = crate::battle_group::incoming_slice_resolved_with_slow(
        &mut work,
        &reachable[..126],
        crate::resources::MAX_RESOURCE,
        false,
        &recovery,
        (true, 0),
        &[],
        &hits,
        &slow,
        &outgoing,
        |_, n| n,
        |_, _, _| {
            draws.set(draws.get() + 1);
            1
        },
        |_| false,
        |_, n| n,
    );
    assert!(refused.is_err());
    assert_eq!(draws.get(), 0, "structural preflight precedes damage draws");
    assert_eq!(work, pristine);
    let (hp, events) = crate::battle_group::incoming_slice_resolved_with_slow(
        &mut work,
        &reachable,
        crate::resources::MAX_RESOURCE,
        false,
        &recovery,
        (true, 0),
        &[],
        &hits,
        &slow,
        &outgoing,
        |_, n| n,
        |_, _, _| {
            draws.set(draws.get() + 1);
            1
        },
        |_| false,
        |_, n| n,
    )
    .unwrap();
    assert_eq!(draws.get(), 127);
    assert_eq!(hp, crate::resources::MAX_RESOURCE - 127);
    assert_eq!(events.len(), 127);
    assert_eq!(
        events
            .into_iter()
            .flatten()
            .map(|(opponent, strike)| {
                assert_eq!(strike.amount, 1);
                opponent.npc_id()
            })
            .collect::<Vec<_>>(),
        ids[1..128]
    );
    assert_eq!(
        host.checkpoint(),
        before,
        "transient engine input creates no second durable owner"
    );
}

#[test]
fn native_owner_runtime_unused_legacy_sparse_group_and_ambient_projections_are_exact() {
    let (mut host, ids) = small();
    let formation = crate::battle_group::builtin().unwrap().current(1).unwrap();
    let root = Round::for_career(
        Opponent::Area(formation.members[0]),
        host.state.health.hp,
        host.state.career,
    )
    .unwrap();
    host.state.practice = Some(root);
    host.state.battle_group =
        crate::battle_group::Group::begin(formation, root, host.state.career).unwrap();
    let expected = host.state.battle_group.rounds(Some(root)).to_vec();
    assert_eq!(host.state.try_combat_rounds().unwrap(), expected);
    let secondary = ambient_actions::secondary_rounds(&host.state).unwrap();
    assert_eq!(secondary, expected[1..]);
    assert_eq!(secondary.len(), crate::battle_group::MAX_OTHERS);
    assert!(secondary.iter().any(Option::is_none));
    assert!(!host.state.mixed.owners.used());
    host.state.battle_group = Default::default();
    host.state.practice = Some(
        Round::for_career(
            Opponent::Area(ids[0]),
            host.state.health.hp,
            host.state.career,
        )
        .unwrap(),
    );
    let peer = Round::for_career(
        Opponent::Area(ids[1]),
        host.state.health.hp,
        host.state.career,
    )
    .unwrap();
    let world = {
        let area = host.state.area.as_ref().unwrap();
        (area.binding().scene, area.identity())
    };
    host.state
        .ambient
        .insert(peer, Poison::default(), world)
        .unwrap();
    let mut expected = host.state.battle_group.rounds(host.state.practice).to_vec();
    expected.extend(host.state.ambient.rounds());
    assert_eq!(host.state.try_combat_rounds().unwrap(), expected);
    assert_eq!(ambient_actions::secondary_rounds(&host.state).unwrap(), {
        let mut expected = vec![None; crate::battle_group::MAX_OTHERS];
        for (slot, round) in host.state.ambient.rounds().into_iter().enumerate() {
            expected[slot] = round.filter(|round| round.active());
        }
        expected
    });
    assert!(!host.state.mixed.owners.used());
}

#[test]
fn native_owner_runtime_actual_same_area_store_keeps_poison_paid_focus_and_target_life() {
    let (mut host, ids) = small();
    host.state.poison = poison(host.state.practice.unwrap(), 5);
    insert(&mut host.state, ids[1], 17);
    insert(&mut host.state, ids[2], 41);
    assert!(host
        .state
        .practice
        .as_mut()
        .unwrap()
        .attack_with_timing(20, 60));
    host.state.validate_native_owners().unwrap();
    let area = host.state.area.as_ref().unwrap().clone();
    host.checkpoint().validate_native_owners(&area).unwrap();
    let paid = host.state.practice.unwrap();
    let primary_poison = host.state.poison;
    let other = host.state.native_body(ids[2]).unwrap().unwrap();
    let original = host.state.native_body(ids[1]).unwrap().unwrap();
    let mut impact = original.body.round;
    assert_eq!(impact.apply_extra_damage(3), 3);
    assert!(impact.attack_with_timing(20, 60));
    host.state.store_native_round(impact).unwrap();
    let saved = host.state.native_body(ids[1]).unwrap().unwrap();
    assert_eq!(saved.owner, original.owner);
    assert_eq!(saved.body.poison, original.body.poison);
    assert_eq!(saved.body.round.enemy_hp, original.body.round.enemy_hp - 3);
    assert!(saved.body.round.player_swing.is_none());
    assert_eq!(saved.body.round.cooldown, 0);
    assert_eq!(host.state.practice, Some(paid));
    assert_eq!(host.state.poison, primary_poison);
    assert_eq!(host.state.native_body(ids[2]).unwrap().unwrap(), other);
    host.state.validate_native_owners().unwrap();
    let mut terminal = saved.body.round;
    terminal.apply_extra_damage(u16::MAX);
    assert_eq!(terminal.outcome, Outcome::Won);
    host.state.store_native_round(terminal).unwrap();
    let finished = host.state.native_body(ids[1]).unwrap().unwrap();
    assert_eq!(finished.body.poison, Poison::default());
    assert_eq!(finished.body.round.outcome, Outcome::Won);
    assert_eq!(
        host.state.native_bodies().unwrap().len(),
        3,
        "terminal body remains until actual settlement"
    );
    let before = host.checkpoint();
    let rearmed = Round::for_career(
        Opponent::Area(ids[1]),
        host.state.health.hp,
        host.state.career,
    )
    .unwrap();
    assert!(host.state.store_native_round(rearmed).is_err());
    assert_eq!(host.checkpoint(), before);
    assert!(host.state.mixed.owners.retire(ids[1]));
    let retired = host.checkpoint();
    assert!(host.state.store_native_round(terminal).is_err());
    assert_eq!(
        host.checkpoint(),
        retired,
        "stale actor writeback cannot reuse another sorted overflow slot"
    );
    let retained = host.state.native_body(ids[2]).unwrap().unwrap();
    assert_eq!(retained.body, other.body);
    assert_eq!(other.owner, Owner::AmbientOverflow(1));
    assert_eq!(
        retained.owner,
        Owner::AmbientOverflow(0),
        "retirement compacts the lane without changing its actual body"
    );
}

#[test]
fn native_owner_runtime_shared_hp_sync_preserves_work_and_stops_only_explicit_global_lifecycle() {
    let (mut host, ids) = small();
    insert(&mut host.state, ids[1], 17);
    insert(&mut host.state, ids[2], 41);
    host.state.poison = poison(host.state.practice.unwrap(), 5);
    assert!(host
        .state
        .practice
        .as_mut()
        .unwrap()
        .attack_with_timing(20, 60));
    let paid = host.state.practice.unwrap();
    let mut globally_stopped = host.state.clone();
    globally_stopped
        .synchronize_native_hp(Some(Outcome::Stopped))
        .unwrap();
    assert!(globally_stopped
        .native_bodies()
        .unwrap()
        .iter()
        .all(|body| body.body.round.outcome == Outcome::Stopped
            && body.body.poison == Poison::default()));
    assert!(globally_stopped.practice.unwrap().player_swing.is_none());
    let refused = host.checkpoint();
    assert!(host
        .state
        .synchronize_native_hp(Some(Outcome::Won))
        .is_err());
    assert!(host
        .state
        .synchronize_native_hp(Some(Outcome::Lost))
        .is_err());
    assert_eq!(host.checkpoint(), refused);
    let poison_before: Vec<_> = host
        .state
        .native_bodies()
        .unwrap()
        .iter()
        .map(|body| body.body.poison)
        .collect();
    host.state.health.hp -= 1;
    host.state.synchronize_native_hp(None).unwrap();
    host.state.validate_native_owners().unwrap();
    assert_eq!(host.state.practice.unwrap().player_swing, paid.player_swing);
    assert_eq!(host.state.practice.unwrap().cooldown, paid.cooldown);
    assert!(host
        .state
        .native_bodies()
        .unwrap()
        .iter()
        .all(|body| body.body.round.player_hp == host.state.health.hp && body.body.round.active()));
    assert_eq!(
        host.state
            .native_bodies()
            .unwrap()
            .iter()
            .map(|body| body.body.poison)
            .collect::<Vec<_>>(),
        poison_before
    );
    let mut outsider = host.state.native_body(ids[1]).unwrap().unwrap().body.round;
    outsider.finish(Outcome::Stopped);
    host.state.store_native_round(outsider).unwrap();
    host.state.synchronize_native_hp(None).unwrap();
    assert!(host.state.practice.unwrap().active());
    assert!(host
        .state
        .native_body(ids[2])
        .unwrap()
        .unwrap()
        .body
        .round
        .active());
    assert_eq!(
        host.state.native_body(ids[1]).unwrap().unwrap().body.poison,
        Poison::default()
    );
    host.state.health.hp = 0;
    host.state.synchronize_native_hp(None).unwrap();
    let all = host.state.native_bodies().unwrap();
    assert!(all.iter().all(|body| body.body.poison == Poison::default()));
    assert_eq!(host.state.practice.unwrap().outcome, Outcome::Lost);
    assert_eq!(
        host.state
            .native_body(ids[2])
            .unwrap()
            .unwrap()
            .body
            .round
            .outcome,
        Outcome::Lost
    );
    assert_eq!(
        host.state
            .native_body(ids[1])
            .unwrap()
            .unwrap()
            .body
            .round
            .outcome,
        Outcome::Stopped
    );
    assert!(all
        .iter()
        .all(|body| body.body.round.player_swing.is_none()));
    assert!(all
        .iter()
        .filter(|body| body.owner != Owner::Practice)
        .all(|body| body.body.round.cooldown == 0));
}

#[test]
fn native_owner_runtime_actual_advance_ticks_overflow_poison_and_paid_focus_once() {
    let (mut host, ids) = small();
    host.state.poison = poison(host.state.practice.unwrap(), 13);
    insert(&mut host.state, ids[1], 119);
    assert!(host
        .state
        .practice
        .as_mut()
        .unwrap()
        .attack_with_timing(20, 60));
    host.state.validate_native_owners().unwrap();
    let prior = host.state.practice.unwrap();
    let peer = host.state.native_body(ids[1]).unwrap().unwrap();
    let phase = peer.body.poison.effect().unwrap();
    let clock = host.state.clock.ticks();
    let poison_hits = |state: &State| {
        state
            .battle
            .entries()
            .iter()
            .filter(|entry| {
                matches!(entry.kind, crate::battle::Kind::Hit {
            opponent, outgoing: true, amount: 2,
            source: crate::battle::Source::Poison, ..
        } if opponent == peer.body.round.opponent)
            })
            .count()
    };
    let hits_before = poison_hits(&host.state);
    // Prior owner/body/Wasp inputs above are typed analytical prerequisites.
    // This proof runs the real Authority frame and actual supplied-engine,
    // owner writeback and extension pulse adapters, not a simulated pulse.
    host.advance(1. / 60.).unwrap();
    assert_eq!(host.state.clock.ticks(), clock + 1);
    let current = host.state.practice.unwrap();
    assert_eq!(current.player_swing, Some(1));
    assert_eq!(current.cooldown, prior.cooldown - 1);
    assert_eq!(current.cycle_ticks, prior.cycle_ticks);
    assert_eq!(host.state.poison.effect().unwrap().elapsed, 14);
    let current_peer = host.state.native_body(ids[1]).unwrap().unwrap();
    assert_eq!(current_peer.owner, peer.owner);
    let mut expected_peer = peer.body.round;
    assert_eq!(
        expected_peer.tick_events_with_enemy_recovery(
            true,
            false,
            crate::campaign_timing::enemy_recovery(host.state.career)
        ),
        [None, None]
    );
    assert_eq!(expected_peer.poison(2), Some(2));
    expected_peer.park_player();
    assert_eq!(
        current_peer.body.round, expected_peer,
        "actual native clock advanced exactly once"
    );
    assert_eq!(
        current_peer.body.round.enemy_hp,
        peer.body.round.enemy_hp - 2
    );
    assert_eq!(current_peer.body.poison.effect().unwrap().elapsed, 0);
    assert_eq!(
        current_peer.body.poison.effect().unwrap().remaining,
        phase.remaining - 1
    );
    assert!(current_peer.body.round.player_swing.is_none());
    assert_eq!(current_peer.body.round.cooldown, 0);
    assert_eq!(poison_hits(&host.state), hits_before + 1);
    host.state.validate_native_owners().unwrap();
    host.advance(1. / 60.).unwrap();
    let next = host.state.native_body(ids[1]).unwrap().unwrap();
    assert_eq!(host.state.clock.ticks(), clock + 2);
    assert_eq!(next.body.poison.effect().unwrap().elapsed, 1);
    assert_eq!(next.body.round.enemy_hp, current_peer.body.round.enemy_hp);
    assert_eq!(
        poison_hits(&host.state),
        hits_before + 1,
        "next frame cannot replay the paid target pulse"
    );
    assert_eq!(host.state.practice.unwrap().player_swing, Some(2));
    assert_eq!(host.state.practice.unwrap().cooldown, prior.cooldown - 2);
}

#[test]
fn native_owner_runtime_malformed_union_request_and_advance_refuse_before_clocks_or_rng() {
    let (mut host, ids) = small();
    insert(&mut host.state, ids[1], 119);
    let actual_primary = host.state.practice.unwrap();
    // Test-only malformed ownership, not an encodable or admitted checkpoint.
    // The existing real body is duplicated; no invented source actor is used.
    host.state.practice = Some(host.state.native_body(ids[1]).unwrap().unwrap().body.round);
    let before = host.checkpoint();
    let sequence = host.next_sequence();
    let accumulator = host.accumulator;
    let rng = host.state.tactical.skills;
    let battle = host.state.battle.entries().clone();
    assert!(host
        .request(Request {
            sequence,
            command: Command::TogglePause
        })
        .is_err());
    assert_eq!(host.next_sequence(), sequence);
    assert_eq!(host.checkpoint(), before);
    assert_eq!(host.state.battle.entries(), &battle);
    assert!(host.advance(1. / 60.).is_err());
    assert_eq!(host.checkpoint(), before);
    assert_eq!(host.accumulator, accumulator);
    assert_eq!(host.state.tactical.skills, rng);
    assert_eq!(host.state.battle.entries(), &battle);
    // Repair only the deliberate duplicate fixture, then observe precisely one
    // real frame: the refused frame did not bank time or consume the pulse.
    host.state.practice = Some(actual_primary);
    host.state.validate_native_owners().unwrap();
    let old_clock = host.state.clock.ticks();
    let hp = host
        .state
        .native_body(ids[1])
        .unwrap()
        .unwrap()
        .body
        .round
        .enemy_hp;
    host.advance(1. / 60.).unwrap();
    assert_eq!(host.state.clock.ticks(), old_clock + 1);
    assert_eq!(
        host.state
            .native_body(ids[1])
            .unwrap()
            .unwrap()
            .body
            .round
            .enemy_hp,
        hp - 2
    );
    assert_eq!(
        host.state
            .native_body(ids[1])
            .unwrap()
            .unwrap()
            .body
            .poison
            .effect()
            .unwrap()
            .elapsed,
        0
    );
}

#[test]
fn native_owner_runtime_simultaneous_fatal_primary_and_overflow_poison_award_once() {
    let (mut host, ids) = small_at(3);
    super::roe_tests::basics_done(&mut host);
    let mut primary = host.state.practice.unwrap();
    primary.apply_extra_damage(primary.enemy_hp - 2);
    host.state.practice = Some(primary);
    host.state.poison = poison(primary, 119);
    insert(&mut host.state, ids[1], 119);
    insert(&mut host.state, ids[2], 41);
    let mut secondary = host.state.native_body(ids[1]).unwrap().unwrap().body.round;
    secondary.apply_extra_damage(secondary.enemy_hp - 2);
    host.state.store_native_round(secondary).unwrap();
    host.state.validate_native_owners().unwrap();
    let job = host.state.career.main().unwrap();
    let xp_before = host.state.career.xp_of(job);
    let wins_before = host.state.progression.wins;
    let expected_xp = primary.reward() + secondary.reward();
    assert!(primary.reward() > 0 && secondary.reward() > 0);
    let survivor = host.state.native_body(ids[2]).unwrap().unwrap().body;
    let won = |state: &State| {
        state
            .battle
            .entries()
            .iter()
            .filter_map(|entry| {
                if let crate::battle::Kind::Won { opponent, xp, .. } = entry.kind {
                    [primary.opponent, secondary.opponent]
                        .contains(&opponent)
                        .then_some((opponent, xp))
                } else {
                    None
                }
            })
            .collect::<Vec<_>>()
    };
    let old_wins = won(&host.state);
    // Both actual poison clocks cross their pulse boundary on the same accepted
    // Authority frame. Secondary reward lookup must see a canonical primary:
    // terminal Wasp history cannot survive into checked owner projection.
    host.advance(1. / 60.).unwrap();
    assert_eq!(host.state.career.xp_of(job) - xp_before, expected_xp);
    assert_eq!(host.state.progression.wins - wins_before, 2);
    let actual_wins = won(&host.state);
    assert_eq!(&actual_wins[..old_wins.len()], old_wins.as_slice());
    assert_eq!(
        &actual_wins[old_wins.len()..],
        &[
            (secondary.opponent, secondary.reward()),
            (primary.opponent, primary.reward()),
        ]
    );
    for id in [ids[0], ids[1]] {
        // Settled dead lives no longer occupy owner capacity; their actual
        // rewards above and population receipts below remain durable.
        assert!(host.state.native_body(id).unwrap().is_none());
        assert!(host.state.area_combat.remaining(id).unwrap() > 0);
    }
    let promoted = host.state.native_body(ids[2]).unwrap().unwrap();
    assert_eq!(promoted.owner, Owner::Practice);
    let living = promoted.body;
    assert!(living.round.active());
    assert_eq!(living.round.enemy_hp, survivor.round.enemy_hp);
    assert_eq!(living.poison.effect().unwrap().elapsed, 42);
    assert_eq!(
        living.poison.effect().unwrap().remaining,
        survivor.poison.effect().unwrap().remaining - 1
    );
    host.state.validate_native_owners().unwrap();
    let paid_xp = host.state.career.xp_of(job);
    let paid_wins = host.state.progression.wins;
    host.advance(1. / 60.).unwrap();
    assert_eq!(host.state.career.xp_of(job), paid_xp);
    assert_eq!(host.state.progression.wins, paid_wins);
    assert_eq!(won(&host.state), actual_wins);
    assert_eq!(
        host.state
            .native_body(ids[2])
            .unwrap()
            .unwrap()
            .body
            .poison
            .effect()
            .unwrap()
            .elapsed,
        43
    );
}
