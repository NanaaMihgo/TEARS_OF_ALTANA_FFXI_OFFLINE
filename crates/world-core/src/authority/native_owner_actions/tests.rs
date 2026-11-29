//! Analytical prior career/formation and allocation inputs exercise the real
//! owner adapters. These are not native entry, earned-source or Host-save proofs.
use super::*;
use crate::area::{Actor, Binding, Role};
use std::sync::Arc;

fn spawns(ordinal: u16) -> Vec<u32> {
    let mut ids: Vec<_> = include_str!("../../../content/campaign/enemies.txt")
        .lines()
        .filter_map(|line| {
            let mut row = line.split_whitespace();
            if row.next()? != "spawn" || row.next()?.parse::<u16>().ok()? != ordinal {
                return None;
            }
            u32::from_str_radix(row.next()?.strip_prefix("0x")?, 16).ok()
        })
        .collect();
    ids.sort_unstable();
    ids.dedup();
    ids
}

fn formation(id: u32) -> Authority {
    let mut a = ambient_tests::configured(75, true);
    let f = crate::battle_group::builtin().unwrap().current(id).unwrap();
    let area = Arc::new(
        Definition::new_with_spawn(
            Binding {
                scene: f.scene,
                area_ordinal: f.area,
                entity_slot: 6822,
                entity_source: 91,
                area_source: 92,
            },
            spawns(f.area)
                .into_iter()
                .enumerate()
                .map(|(i, id)| Actor {
                    id,
                    source_row: i as u32 + 1,
                    name: format!("Defined native {id:08x}"),
                    home: Vec3::new(i as f32 * 3., 0., 2.),
                    radius: 0.3,
                    height: 1.8,
                    role: Role::Hostile,
                })
                .collect(),
            Vec3::ZERO,
        )
        .unwrap(),
    );
    crate::enemies::builtin()
        .unwrap()
        .validate_area(&area)
        .unwrap();
    let s = a.state.as_mut();
    s.area_combat = crate::area_combat::Population::new(&area);
    s.area_motion = crate::area_motion::Motion::from_population(&area, &s.area_combat, None);
    s.area = Some(area);
    s.practice = Some(
        Round::for_career(
            crate::practice::Opponent::Area(f.members[0]),
            s.health.hp,
            s.career,
        )
        .unwrap(),
    );
    s.poison = Poison::default();
    s.battle_group = Group::begin(f, s.practice.unwrap(), s.career).unwrap();
    s.ambient = Roster::default();
    s.mixed = Default::default();
    a
}

fn ordinary(id: u32) -> bool {
    !crate::battle_group::scripted_actor(id).unwrap()
        && id != crate::puppetmaster_trial::MENTOR_ACTOR
        && !crate::jobs::Job::ALL
            .into_iter()
            .any(|job| crate::limit_break::stars::maat_actor(job) == id)
}

fn insert(s: &mut State, id: u32) {
    let mut round =
        Round::for_career(crate::practice::Opponent::Area(id), s.health.hp, s.career).unwrap();
    round.park_player();
    let area = s.area.as_ref().unwrap();
    s.mixed
        .owners
        .insert(
            Body {
                round,
                poison: Poison::default(),
            },
            (area.binding().scene, area.identity()),
            view(s.practice, s.poison, &s.battle_group, &s.ambient),
        )
        .unwrap();
}

fn outside_formation() -> (Authority, u32, u32) {
    let mut a = formation(15);
    let root = a.state.practice.unwrap().opponent.npc_id();
    let id = a
        .state
        .area
        .as_ref()
        .unwrap()
        .actors()
        .iter()
        .map(|actor| actor.id)
        .find(|id| ordinary(*id))
        .unwrap();
    insert(&mut a.state, id);
    let s = a.state.as_mut();
    let area = s.area.as_ref().unwrap();
    assert!(s
        .mixed
        .owners
        .focus(
            &mut s.practice,
            &mut s.poison,
            &mut s.battle_group,
            &mut s.ambient,
            id,
            (area.binding().scene, area.identity())
        )
        .unwrap());
    s.validate_native_owners().unwrap();
    (a, root, id)
}

#[test]
fn owner_runtime_legacy_sparse_virtual_projection_and_explicit_native_refusal() {
    let mut a = ambient_tests::configured(35, true);
    let virtual_round = Round::for_opponent(crate::practice::Opponent::Scout, a.state.health.hp);
    a.state.practice = Some(virtual_round);
    let expected = predecessor_rounds(a.state.practice, a.state.battle_group, a.state.ambient);
    assert_eq!(expected.len(), crate::battle_group::MAX_OTHERS + 1);
    assert_eq!(a.state.try_combat_rounds().unwrap(), expected);
    assert_eq!(a.checkpoint().try_combat_rounds().unwrap(), expected);
    assert_eq!(a.state.formation_focus().unwrap(), Some(virtual_round));
    assert_eq!(
        a.checkpoint().formation_focus().unwrap(),
        Some(virtual_round)
    );
    assert!(a.state.native_bodies().is_err());
    assert!(a
        .checkpoint()
        .native_body(virtual_round.opponent.npc_id())
        .is_err());
    a.state.validate_native_owners().unwrap();
}

#[test]
fn owner_runtime_logical_transition_preserves_outside_paid_work_and_rolls_back_failure() {
    let (mut a, root, outside) = outside_formation();
    assert!(a
        .state
        .practice
        .as_mut()
        .unwrap()
        .attack_with_timing(20, 210));
    let hero = a.state.practice;
    let logical = a.state.formation_focus().unwrap().unwrap();
    assert_eq!(logical.opponent.npc_id(), root);
    assert_ne!(logical.opponent.npc_id(), outside);
    let before = a.checkpoint();
    let refused: Result<(), String> = a.state.transition_formation(|_, logical, poison| {
        logical.enemy_hp -= 1;
        poison.apply(logical.opponent, 1000);
        Err("analytical transition refusal".into())
    });
    assert!(refused.is_err());
    assert_eq!(a.checkpoint(), before);
    a.state
        .transition_formation(|_, logical, _| {
            logical.enemy_hp -= 1;
            Ok(())
        })
        .unwrap();
    assert_eq!(a.state.practice, hero);
    assert_eq!(
        a.state
            .native_body(root)
            .unwrap()
            .unwrap()
            .body
            .round
            .enemy_hp,
        logical.enemy_hp - 1
    );
    a.state.validate_native_owners().unwrap();
    let area = a.state.area.as_ref().unwrap();
    let cp = a.checkpoint();
    cp.validate_native_owners(area).unwrap();
    assert_eq!(
        cp.formation_focus().unwrap(),
        a.state.formation_focus().unwrap()
    );
    assert_eq!(
        cp.formation_rounds().unwrap(),
        a.state.formation_rounds().unwrap()
    );
    let mut wrong = cp.clone();
    wrong.area_identity ^= 1;
    assert!(wrong.validate_native_owners(area).is_err());
}

#[test]
fn owner_runtime_stopped_outsider_is_not_a_formation_stop_but_logical_stop_is() {
    let (mut a, root, outside) = outside_formation();
    let mut hero = a.state.practice.unwrap();
    hero.finish(Outcome::Stopped);
    a.state.store_native_round(hero).unwrap();
    a.state.synchronize_native_hp(None).unwrap();
    assert!(a
        .state
        .native_body(root)
        .unwrap()
        .unwrap()
        .body
        .round
        .active());
    assert!(a
        .state
        .formation_rounds()
        .unwrap()
        .into_iter()
        .flatten()
        .all(|r| r.active()));
    assert_eq!(
        a.state
            .native_body(outside)
            .unwrap()
            .unwrap()
            .body
            .round
            .outcome,
        Outcome::Stopped
    );
    // A real formation deadline acts on its logical root; Group synchronization
    // stops attendants without substituting the outsider or creating global KO.
    a.state
        .transition_formation(|_, logical, _| {
            logical.finish(Outcome::Stopped);
            Ok(())
        })
        .unwrap();
    a.state.synchronize_native_hp(None).unwrap();
    assert!(a
        .state
        .formation_rounds()
        .unwrap()
        .into_iter()
        .flatten()
        .all(|r| r.outcome == Outcome::Stopped));
    assert_eq!(a.state.health.hp, hero.player_hp);
    for row in a.state.native_bodies().unwrap() {
        a.state.area_combat.resolve(Some(row.body.round));
    }
    assert_terminal_group_context(&a);
    a.state.validate_native_owners().unwrap();
}

#[test]
fn owner_runtime_full_context_excludes_wasp_against_actual_control_overflow_poison() {
    let mut a = ambient_tests::configured(35, true);
    let ids: Vec<_> = spawns(147)
        .into_iter()
        .filter(|id| ordinary(*id))
        .take(9)
        .collect();
    assert_eq!(ids.len(), 9);
    let scene = crate::landscapes::VERIFIED
        .iter()
        .find(|row| row.area == 147)
        .unwrap()
        .scene;
    let area = Arc::new(
        Definition::new_with_spawn(
            Binding {
                scene,
                area_ordinal: 147,
                entity_slot: 6822,
                entity_source: 91,
                area_source: 92,
            },
            ids.iter()
                .copied()
                .enumerate()
                .map(|(i, id)| Actor {
                    id,
                    source_row: i as u32 + 1,
                    name: format!("Defined native {id:08x}"),
                    home: Vec3::new(i as f32 * 3., 0., 2.),
                    radius: 0.3,
                    height: 1.8,
                    role: Role::Hostile,
                })
                .collect(),
            Vec3::ZERO,
        )
        .unwrap(),
    );
    crate::enemies::builtin()
        .unwrap()
        .validate_area(&area)
        .unwrap();
    a.state.area_combat = crate::area_combat::Population::new(&area);
    a.state.area_motion =
        crate::area_motion::Motion::from_population(&area, &a.state.area_combat, None);
    a.state.area = Some(area);
    a.state.practice = Some(
        Round::for_career(
            crate::practice::Opponent::Area(ids[0]),
            a.state.health.hp,
            a.state.career,
        )
        .unwrap(),
    );
    a.state.dagger_study =
        crate::dagger_study::Study::from_skill_projection(crate::dagger_study::THRESHOLD);
    let target = *ids.last().unwrap();
    for id in ids.iter().copied().skip(1) {
        insert(&mut a.state, id);
    }
    {
        let s = a.state.as_mut();
        for id in &ids {
            assert!(s
                .mixed
                .control
                .apply(
                    &mut s.battle_group.controls,
                    *id,
                    crate::spellbook::Spell::Blind,
                    1
                )
                .unwrap());
        }
        let current = s.native_body(target).unwrap().unwrap();
        let mut body = current.body;
        body.poison.apply(body.round.opponent, 1000);
        s.mixed
            .owners
            .store(
                &mut s.practice,
                &mut s.poison,
                &mut s.battle_group,
                &mut s.ambient,
                current.owner,
                body,
            )
            .unwrap();
    }
    assert_eq!(a.state.mixed.control.status_count(), 1);
    a.state.validate_native_owners().unwrap();
    let area = a.state.area.as_ref().unwrap().clone();
    a.checkpoint().validate_native_owners(&area).unwrap();
    {
        let s = a.state.as_mut();
        assert!(s
            .mixed
            .control
            .apply(
                &mut s.battle_group.controls,
                target,
                crate::spellbook::Spell::Poison,
                1
            )
            .unwrap());
    }
    assert_eq!(
        a.state
            .battle_group
            .controls
            .buff_for(target, crate::spellbook::Spell::Poison)
            .remaining,
        0,
        "the conflicting actual Poison is in overflow, outside the old8 rows"
    );
    assert!(a.state.validate_native_owners().is_err());
    assert!(a.checkpoint().validate_native_owners(&area).is_err());
}

#[test]
fn owner_runtime_shared_hp_sync_runs_actual_boss_attendant_completion() {
    let mut a = formation(4);
    // Typed prior retired allocation marks used history without fabricating a
    // current cross-area owner. Only the actual same-area formation is live.
    // This is not evidence of an earned historical mixed-entry route.
    let retired = spawns(100).into_iter().find(|id| ordinary(*id)).unwrap();
    insert(&mut a.state, retired);
    assert!(a.state.mixed.owners.retire(retired));
    assert!(a.state.mixed.owners.used());
    a.state.validate_native_owners().unwrap();
    let career = a.state.career;
    let boss = a.state.battle_group.formation_id().unwrap();
    let boss = crate::battle_group::builtin()
        .unwrap()
        .current(boss)
        .unwrap()
        .victory_actor
        .unwrap();
    let mut won = a.state.native_body(boss).unwrap().unwrap().body.round;
    won.enemy_hp = 0;
    won.finish(Outcome::Won);
    a.state.store_native_round(won).unwrap();
    a.state.synchronize_native_hp(None).unwrap();
    let rows = a.state.formation_rounds().unwrap();
    assert!(rows
        .into_iter()
        .flatten()
        .any(|r| r.opponent.npc_id() == boss && r.outcome == Outcome::Won));
    assert!(rows
        .into_iter()
        .flatten()
        .filter(|r| r.opponent.npc_id() != boss)
        .all(|r| r.outcome == Outcome::Stopped));
    assert_eq!(a.state.career, career, "synchronization grants no reward");
    for row in a.state.native_bodies().unwrap() {
        a.state.area_combat.resolve(Some(row.body.round));
    }
    assert_terminal_group_context(&a);
    a.state.validate_native_owners().unwrap();
}

fn assert_terminal_group_context(a: &Authority) {
    let s = a.state.as_ref();
    let area = s.area.as_ref().unwrap();
    let logical = s.formation_focus().unwrap();
    assert!(logical.is_some_and(|round| !round.active()));
    assert!(
        s.battle_group
            .validate_for_cap(
                logical,
                s.career,
                area.binding().scene,
                area.identity(),
                &s.area_combat,
                s.resource_caps().hp
            )
            .is_err(),
        "the predecessor active-formation validator retains its exact refusal"
    );
    s.battle_group
        .validate_owned_for_cap(
            logical,
            s.career,
            area.binding().scene,
            area.identity(),
            &s.area_combat,
            s.resource_caps().hp,
        )
        .unwrap();
    assert!(
        s.battle_group
            .validate_owned_for_cap(
                logical,
                s.career,
                area.binding().scene ^ 1,
                area.identity(),
                &s.area_combat,
                s.resource_caps().hp
            )
            .is_err(),
        "terminal ownership still authenticates the formation scene"
    );
    let mut invalid = logical.unwrap();
    invalid.cooldown = invalid.cycle_ticks + 1;
    assert!(
        s.battle_group
            .validate_owned_for_cap(
                Some(invalid),
                s.career,
                area.binding().scene,
                area.identity(),
                &s.area_combat,
                s.resource_caps().hp
            )
            .is_err(),
        "terminal ownership does not bypass saved timing validation"
    );
}

#[test]
fn owner_runtime_terminal_deadline_context_has_exact_limit_and_full_stop_receipts() {
    let (mut a, _, _) = outside_formation();
    let s = a.state.as_ref();
    let area = s.area.as_ref().unwrap().clone();
    let career = s.career;
    let cap = s.resource_caps().hp;
    let hp = s.health.hp;
    let population = s.area_combat;
    let limit = crate::battle_group::builtin()
        .unwrap()
        .current(s.battle_group.formation_id().unwrap())
        .unwrap()
        .limit_ticks;
    a.state
        .transition_formation(|group, logical, _| {
            for tick in 1..=limit {
                assert_eq!(group.tick_deadline(), tick == limit);
            }
            assert!(
                group
                    .validate_owned_for_cap(
                        Some(*logical),
                        career,
                        area.binding().scene,
                        area.identity(),
                        &population,
                        cap
                    )
                    .is_err(),
                "active expired owners are refused"
            );
            logical.finish(Outcome::Stopped);
            assert!(
                group
                    .validate_owned_for_cap(
                        Some(*logical),
                        career,
                        area.binding().scene,
                        area.identity(),
                        &population,
                        cap
                    )
                    .is_err(),
                "a stopped root with active attendants is not settled"
            );
            group.synchronize(logical, career, hp)?;
            Ok(())
        })
        .unwrap();
    // Before actual population receipts, even fully stopped bodies are invalid.
    assert!(a.state.validate_native_owners().is_err());
    for row in a.state.native_bodies().unwrap() {
        a.state.area_combat.resolve(Some(row.body.round));
    }
    assert_terminal_group_context(&a);
    a.state.validate_native_owners().unwrap();
    let s = a.state.as_ref();
    let mut late = s.battle_group;
    assert!(late.tick_deadline());
    assert!(
        late.validate_owned_for_cap(
            s.formation_focus().unwrap(),
            s.career,
            area.binding().scene,
            area.identity(),
            &s.area_combat,
            s.resource_caps().hp
        )
        .is_err(),
        "terminal ownership never accepts elapsed beyond the exact deadline"
    );
}
