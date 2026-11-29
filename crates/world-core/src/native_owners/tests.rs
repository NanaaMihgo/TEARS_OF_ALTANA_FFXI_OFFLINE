use super::*;
use crate::{
    area::{Actor, Binding},
    jobs::Job,
};

fn career() -> Career {
    Career::start_campaign_encounters(Job::Warrior, crate::campaign::Campaign::SanDoria).unwrap()
}
fn round(c: Career, actor: u32) -> Round {
    Round::for_career(Opponent::Area(actor), crate::resources::caps(c).hp, c).unwrap()
}
fn body(c: Career, actor: u32) -> Body {
    Body {
        round: round(c, actor),
        poison: Poison::default(),
    }
    .parked()
}
fn poison(r: Round, elapsed: usize) -> Poison {
    let mut p = Poison::default();
    p.apply(r.opponent, 1000);
    for _ in 0..elapsed {
        assert!(p.tick().is_none());
    }
    p
}
fn spawns(area: Option<u16>) -> Vec<u32> {
    let mut result: Vec<_> = include_str!("../../content/campaign/enemies.txt")
        .lines()
        .filter_map(|line| {
            let mut words = line.split_whitespace();
            if words.next()? != "spawn" {
                return None;
            }
            let ordinal = words.next()?.parse::<u16>().ok()?;
            let id = words.next()?;
            if area.is_some_and(|a| a != ordinal) {
                return None;
            }
            Some(u32::from_str_radix(id.strip_prefix("0x")?, 16).unwrap())
        })
        .collect();
    result.sort_unstable();
    result.dedup();
    result
}
fn ordinary_ids() -> Vec<u32> {
    spawns(None)
        .into_iter()
        .filter(|id| ordinary(*id).unwrap())
        .collect()
}
fn view<'a>(p: Option<Round>, q: Poison, g: &'a Group, a: &'a Roster) -> View<'a> {
    View {
        primary: p,
        poison: q,
        group: g,
        ambient: a,
    }
}
fn area(ordinal: u16, scene: u64, ids: &[u32]) -> Definition {
    Definition::new_with_spawn(
        Binding {
            scene,
            area_ordinal: ordinal,
            entity_slot: 6822,
            entity_source: 91,
            area_source: 92,
        },
        ids.iter()
            .enumerate()
            .map(|(i, id)| Actor {
                id: *id,
                source_row: i as u32 + 1,
                name: format!("Defined native {id:08x}"),
                home: glam::Vec3::new(i as f32 * 3., 0., 2.),
                radius: 0.3,
                height: 1.8,
                role: Role::Hostile,
            })
            .collect(),
        glam::Vec3::ZERO,
    )
    .unwrap()
}

#[test]
fn native_owners_full_union_128_is_checked_across_legacy_lanes_and_cow_codec() {
    let c = career();
    let f = crate::battle_group::builtin().unwrap().current(1).unwrap();
    let primary_round = round(c, f.members[0]);
    let primary = Some(primary_round);
    let group = Group::begin(f, primary_round, c).unwrap();
    let mut ambient = Roster::default();
    let ids = ordinary_ids();
    assert!(
        ids.len() >= 126,
        "all fixtures use actual defined native IDs"
    );
    let world = (f.scene, 0xabc);
    for id in &ids[..7] {
        ambient
            .insert(round(c, *id), Poison::default(), world)
            .unwrap();
    }
    let mut owners = Owners::default();
    // These global dictionary rows prove the pure128-owner bound/codec, not
    // admission of actors from different native areas into one playable world.
    for id in &ids[7..125] {
        assert!(owners
            .insert(
                body(c, *id),
                world,
                view(primary, Poison::default(), &group, &ambient)
            )
            .unwrap());
    }
    let projected = owners
        .project(view(primary, Poison::default(), &group, &ambient))
        .unwrap();
    assert_eq!(projected.len(), 128);
    assert_eq!(projected[0].owner, Owner::Practice);
    assert_eq!(projected[1].owner, Owner::FormationOther(0));
    assert_eq!(projected[3].owner, Owner::AmbientLegacy(0));
    assert_eq!(projected[10].owner, Owner::AmbientOverflow(0));
    assert_eq!(owners.overflow().len(), 118);
    let before = owners.clone();
    let old_group = group.encode();
    let old_ambient = ambient.encode().unwrap();
    assert!(owners
        .insert(
            body(c, ids[125]),
            world,
            view(primary, Poison::default(), &group, &ambient)
        )
        .is_err());
    assert_eq!(owners, before);
    assert_eq!(group.encode(), old_group);
    assert_eq!(ambient.encode().unwrap(), old_ambient);
    assert!(!owners
        .insert(
            body(c, ids[7]),
            world,
            view(primary, Poison::default(), &group, &ambient)
        )
        .unwrap());
    assert_eq!(owners, before);
    let bytes = owners.encode().unwrap();
    assert_eq!(bytes.len(), 10304);
    assert_eq!(Owners::decode(&bytes, c).unwrap(), owners);
    let mut fork = owners.clone();
    assert!(Arc::ptr_eq(&fork.data, &owners.data));
    assert!(fork.retire(ids[7]));
    assert!(!Arc::ptr_eq(&fork.data, &owners.data));
    assert_eq!(owners, before);
    assert_eq!(
        fork.project(view(primary, Poison::default(), &group, &ambient))
            .unwrap()
            .len(),
        127
    );
    assert!(core::mem::size_of::<Owners>() <= 2 * core::mem::size_of::<usize>());
    let handles: Vec<_> = (0..1024).map(|_| owners.clone()).collect();
    assert!(handles.iter().all(|h| Arc::ptr_eq(&h.data, &owners.data)));
}

#[test]
fn native_owners_terminal_rows_still_consume_capacity_and_no_refusal_mutates_owners() {
    let c = career();
    let ids = ordinary_ids();
    assert!(ids.len() >= 129);
    let mut primary = Some(round(c, ids[0]));
    let mut q = Poison::default();
    let mut g = Group::default();
    let mut a = Roster::default();
    let mut owners = Owners::default();
    let world = (1, 2);
    for id in &ids[1..128] {
        owners
            .insert(body(c, *id), world, view(primary, q, &g, &a))
            .unwrap();
    }
    let mut won = owners.overflow()[126];
    won.round.enemy_hp = 0;
    won.round.finish(Outcome::Won);
    owners
        .store(
            &mut primary,
            &mut q,
            &mut g,
            &mut a,
            Owner::AmbientOverflow(126),
            won,
        )
        .unwrap();
    let before = owners.clone();
    assert!(owners
        .insert(body(c, ids[128]), world, view(primary, q, &g, &a))
        .is_err());
    assert_eq!(owners, before);
    assert!(owners
        .insert(body(c, ids[128]), (3, 2), view(primary, q, &g, &a))
        .is_err());
    assert_eq!(owners, before);
    let mut rearmed = won;
    rearmed.round = round(c, won.actor());
    assert!(owners
        .store(
            &mut primary,
            &mut q,
            &mut g,
            &mut a,
            Owner::AmbientOverflow(126),
            rearmed
        )
        .is_err());
    assert_eq!(owners, before);
    // A stale/forged lane locator cannot write a different real actor there.
    assert!(owners
        .store(
            &mut primary,
            &mut q,
            &mut g,
            &mut a,
            Owner::AmbientOverflow(0),
            body(c, ids[128])
        )
        .is_err());
    assert_eq!(owners, before);
    assert!(owners.retire(won.actor()));
    assert!(owners
        .insert(body(c, ids[128]), world, view(primary, q, &g, &a))
        .unwrap());
}

#[test]
fn native_owners_mixed_focus_preserves_exact_poison_native_clocks_and_one_paid_recovery() {
    let c = career();
    let f = crate::battle_group::builtin().unwrap().current(1).unwrap();
    let mut r = round(c, f.members[0]);
    assert!(r.attack_with_timing(20, 60));
    for _ in 0..30 {
        r.tick_events_with_enemy_recovery(false, false, crate::campaign_timing::enemy_recovery(c));
    }
    assert!(r.active() && r.player_swing.is_none() && r.cooldown > 0);
    let paid = r.cooldown;
    let mut primary = Some(r);
    let mut q = poison(r, 17);
    let mut group = Group::begin(f, r, c).unwrap();
    let (secondary, _) = group.secondary_body(0).unwrap();
    let secondary_poison = poison(secondary, 29);
    group
        .store_secondary_body(0, secondary, secondary_poison)
        .unwrap();
    let mut ambient = Roster::default();
    let world = (f.scene, 0xfeed);
    let ordinary = ordinary_ids();
    let first = body(c, ordinary[0]);
    let second = body(c, ordinary[1]);
    ambient
        .insert(first.round, poison(first.round, 41), world)
        .unwrap();
    let mut owners = Owners::default();
    let second = Body {
        poison: poison(second.round, 53),
        ..second
    };
    owners
        .insert(second, world, view(primary, q, &group, &ambient))
        .unwrap();
    let group_bytes = group.encode();
    let root = r;
    assert!(owners
        .focus(
            &mut primary,
            &mut q,
            &mut group,
            &mut ambient,
            first.actor(),
            world
        )
        .unwrap());
    assert_eq!(primary.unwrap().cooldown, paid);
    assert_eq!(q.effect().unwrap().elapsed, 41);
    assert_eq!(
        group.encode(),
        group_bytes,
        "root parking leaves frozen Group lanes exact"
    );
    let parked = owners.root().unwrap();
    let mut expected = root;
    expected.park_player();
    assert_eq!(parked.round, expected);
    assert_eq!(parked.poison.effect().unwrap().elapsed, 17);
    assert_eq!(
        owners.formation_primary(primary, &group).unwrap(),
        Some(expected)
    );
    assert!(owners
        .focus(
            &mut primary,
            &mut q,
            &mut group,
            &mut ambient,
            secondary.opponent.npc_id(),
            world
        )
        .unwrap());
    assert!(owners.root().is_none());
    assert_eq!(primary.unwrap().opponent, secondary.opponent);
    assert_eq!(primary.unwrap().cooldown, paid);
    assert_eq!(q, secondary_poison);
    let root_lane = group.secondary_body(0).unwrap();
    assert_eq!(root_lane.0, expected);
    assert_eq!(root_lane.1.effect().unwrap().elapsed, 17);
    assert!(owners
        .lookup(view(primary, q, &group, &ambient), first.actor())
        .unwrap()
        .is_some());
    assert!(owners
        .focus(
            &mut primary,
            &mut q,
            &mut group,
            &mut ambient,
            second.actor(),
            world
        )
        .unwrap());
    assert_eq!(primary.unwrap().cooldown, paid);
    assert_eq!(q, second.poison);
    assert_eq!(
        owners
            .project(view(primary, q, &group, &ambient))
            .unwrap()
            .len(),
        5
    );
    let before = (owners.clone(), primary, q, group, ambient);
    assert!(owners
        .focus(
            &mut primary,
            &mut q,
            &mut group,
            &mut ambient,
            root.opponent.npc_id(),
            (world.0 + 1, world.1)
        )
        .is_err());
    assert_eq!((owners.clone(), primary, q, group, ambient), before);
    assert_eq!(
        Owners::decode(&owners.encode().unwrap(), c).unwrap(),
        owners
    );
}

#[test]
fn native_owners_pending_player_swing_refuses_focus_without_payment_or_poison_changes() {
    let c = career();
    let ids = ordinary_ids();
    let mut p = Some(round(c, ids[0]));
    let mut q = Poison::default();
    let mut g = Group::default();
    let mut a = Roster::default();
    let mut o = Owners::default();
    let world = (1, 2);
    o.insert(body(c, ids[1]), world, view(p, q, &g, &a))
        .unwrap();
    assert!(p.as_mut().unwrap().attack_with_timing(20, 60));
    let before = (o.clone(), p, q, g, a);
    assert!(!o
        .focus(&mut p, &mut q, &mut g, &mut a, ids[1], world)
        .unwrap());
    assert_eq!((o, p, q, g, a), before);
}

#[test]
fn native_owners_actual_loaded_mixed_context_refuses_bad_root_hp_cap_world_and_lease() {
    let c = career();
    let f = crate::battle_group::builtin().unwrap().current(15).unwrap();
    let ids = spawns(Some(f.area));
    let a = area(f.area, f.scene, &ids);
    let population = Population::new(&a);
    let world = (f.scene, a.identity());
    let mut p = Some(round(c, f.members[0]));
    let mut q = Poison::default();
    let mut g = Group::begin(f, p.unwrap(), c).unwrap();
    let mut legacy = Roster::default();
    let mut o = Owners::default();
    let outsider = ids.into_iter().find(|id| ordinary(*id).unwrap()).unwrap();
    o.insert(body(c, outsider), world, view(p, q, &g, &legacy))
        .unwrap();
    assert!(o
        .focus(&mut p, &mut q, &mut g, &mut legacy, outsider, world)
        .unwrap());
    let ctx = Context {
        view: view(p, q, &g, &legacy),
        career: c,
        area: &a,
        population,
        hp: crate::resources::caps(c).hp,
        hp_cap: crate::resources::caps(c).hp,
        study: Study::default(),
        lease_actors: [None; 2],
    };
    o.validate(ctx).unwrap();
    let before = o.clone();
    assert!(o
        .validate(Context {
            hp: ctx.hp - 1,
            ..ctx
        })
        .is_err());
    assert!(o
        .validate(Context {
            hp_cap: ctx.hp_cap - 1,
            ..ctx
        })
        .is_err());
    assert!(o
        .validate(Context {
            population: Population::default(),
            ..ctx
        })
        .is_err());
    assert!(o
        .validate(Context {
            lease_actors: [Some(outsider), None],
            ..ctx
        })
        .is_err());
    assert_eq!(o, before);
    let mut bad = o.clone();
    Arc::make_mut(&mut bad.data).root = None;
    assert!(bad.project(ctx.view).is_err());
    let mut bad = o.clone();
    Arc::make_mut(&mut bad.data).root = Some(body(c, outsider));
    assert!(bad.project(ctx.view).is_err());
    let mut bad = o.clone();
    Arc::make_mut(&mut bad.data).world = Some((world.0 + 1, world.1));
    assert!(bad.validate(ctx).is_err());
    let no_group = Group::default();
    assert!(o.project(view(p, q, &no_group, &legacy)).is_err());
    let bytes = o.encode().unwrap();
    let cold = Owners::decode(&bytes, c).unwrap();
    cold.validate(ctx).unwrap();
    assert_eq!(cold, o);
}

#[test]
fn native_owners_codec_refuses_padding_holes_reference_order_and_inert_history_erasure() {
    let c = career();
    let ids = ordinary_ids();
    let p = Some(round(c, ids[0]));
    let g = Group::default();
    let a = Roster::default();
    let mut o = Owners::default();
    assert_eq!(o.encode().unwrap(), [0; RECORD_SIZE]);
    assert_eq!(
        Owners::decode(&[0; RECORD_SIZE], Career::default()).unwrap(),
        o
    );
    o.insert(body(c, ids[1]), (1, 2), view(p, Poison::default(), &g, &a))
        .unwrap();
    o.insert(body(c, ids[2]), (1, 2), view(p, Poison::default(), &g, &a))
        .unwrap();
    let good = o.encode().unwrap();
    for index in [
        0,
        8,
        14,
        16,
        24,
        40,
        41,
        63,
        HEADER,
        HEADER + ROW + 32,
        HEADER + ROW * 3,
        RECORD_SIZE - 1,
    ] {
        let mut bytes = good;
        bytes[index] ^= 1;
        assert!(Owners::decode(&bytes, c).is_err(), "byte{index}");
    }
    let mut reversed = good;
    let first = good[HEADER + ROW..HEADER + 2 * ROW].to_vec();
    reversed.copy_within(HEADER + 2 * ROW..HEADER + 3 * ROW, HEADER + ROW);
    reversed[HEADER + 2 * ROW..HEADER + 3 * ROW].copy_from_slice(&first);
    assert!(Owners::decode(&reversed, c).is_err());
    assert!(Owners::decode(&good, Career::default()).is_err());
    o.depart();
    assert!(o.used() && o.is_empty());
    assert_eq!(o.world(), Some((1, 2)));
    assert_ne!(o.encode().unwrap(), [0; RECORD_SIZE]);
    assert_eq!(Owners::decode(&o.encode().unwrap(), c).unwrap(), o);
}

#[test]
fn native_owners_duplicate_union_poison_wake_and_explicit_global_stop_are_exact() {
    let c = career();
    let ids = ordinary_ids();
    let primary_round = round(c, ids[0]);
    let p = Some(primary_round);
    let q = Poison::default();
    let g = Group::default();
    let mut a = Roster::default();
    let world = (1, 2);
    let peer = body(c, ids[1]);
    a.insert(peer.round, Poison::default(), world).unwrap();
    let mut o = Owners::default();
    let mut poisoned = body(c, ids[2]);
    poisoned.poison = poison(poisoned.round, 119);
    o.insert(poisoned, world, view(p, q, &g, &a)).unwrap();
    let old = o.clone();
    let events = o.poison_ticks();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].0, Owner::AmbientOverflow(0));
    assert_eq!(events[0].2, crate::poison::DAMAGE);
    assert_eq!(
        o.overflow()[0].round.enemy_hp,
        poisoned.round.enemy_hp - crate::poison::DAMAGE
    );
    assert_eq!(o.overflow()[0].poison.effect().unwrap().elapsed, 0);
    assert_eq!(old.overflow()[0], poisoned);
    let mut duplicate = o.clone();
    let data = Arc::make_mut(&mut duplicate.data);
    data.overflow.push(peer);
    data.overflow.sort_by_key(|b| b.actor());
    assert!(duplicate.project(view(p, q, &g, &a)).is_err());
    let mut disallowed = o.clone();
    Arc::make_mut(&mut disallowed.data).overflow[0].poison = poison(primary_round, 3);
    assert!(disallowed.encode().is_err());
    let study = Study::from_skill_projection(crate::dagger_study::THRESHOLD);
    o.overflow()[0]
        .poison
        .validate_context(study, Some(o.overflow()[0].round))
        .unwrap();
    let mut called = 0;
    assert!(o
        .validate_poison_with(view(p, q, &g, &a), |poison| {
            called += 1;
            if poison.effect().is_some() {
                Err("actual Control-poison exclusion".into())
            } else {
                Ok(())
            }
        })
        .is_err());
    assert_eq!(called, 3);
    o.synchronize(c, crate::resources::caps(c).hp - 1, None)
        .unwrap();
    assert!(o.overflow()[0].round.active());
    o.synchronize(c, crate::resources::caps(c).hp - 1, Some(Outcome::Stopped))
        .unwrap();
    assert_eq!(o.overflow()[0].round.outcome, Outcome::Stopped);
    assert_eq!(o.overflow()[0].poison, Poison::default());
}

#[test]
fn native_secondary_slice_ticks_all127_and_refuses_mismatched_work_before_callbacks() {
    let c = career();
    let ids = ordinary_ids();
    let mut rows: Vec<_> = ids[..127]
        .iter()
        .map(|id| Some(body(c, *id).round))
        .collect();
    let before = rows.clone();
    // Native recovery intentionally freezes outside reach. These actual
    // first frames are in reach, before any windup can resolve an impact.
    let reachable = vec![true; 127];
    let clocks = vec![60; 127];
    let hits = vec![true; 127];
    let slow = vec![false; 127];
    let outgoing = vec![100; 127];
    let mut visited = Vec::new();
    let (hp, events) = crate::battle_group::incoming_slice_resolved_with_slow(
        &mut rows,
        &reachable,
        crate::resources::caps(c).hp,
        false,
        &clocks,
        (false, 0),
        &[],
        &hits,
        &slow,
        &outgoing,
        |id, n| {
            visited.push(id);
            n
        },
        |_, _, n| n,
        |_| false,
        |_, n| n,
    )
    .unwrap();
    assert_eq!(hp, crate::resources::caps(c).hp);
    assert_eq!(events.len(), 127);
    assert_eq!(visited, ids[..127]);
    assert!(rows.iter().zip(&before).all(|(a, b)| a != b));
    for (after, before) in rows.iter().zip(&before) {
        // The frozen public Round codec exposes its native recovery at word7.
        // Read the actual emitted clocks; never patch a saved record to tick it.
        let before = Round::encode_saved(*before);
        let after = Round::encode_saved(*after);
        let paid = u16::from_le_bytes(before[14..16].try_into().unwrap());
        let remaining = u16::from_le_bytes(after[14..16].try_into().unwrap());
        assert!(paid > 1);
        assert_eq!(remaining, paid - 1);
        assert_eq!(&after[..14], &before[..14]);
        assert_eq!(&after[16..], &before[16..]);
    }
    let exact = rows.clone();
    let mut calls = 0;
    assert!(crate::battle_group::incoming_slice_resolved_with_slow(
        &mut rows,
        &reachable[..126],
        hp,
        false,
        &clocks,
        (false, 0),
        &[],
        &hits,
        &slow,
        &outgoing,
        |_, n| {
            calls += 1;
            n
        },
        |_, _, n| n,
        |_| false,
        |_, n| n
    )
    .is_err());
    assert_eq!(calls, 0);
    assert_eq!(rows, exact);
    rows.push(Some(body(c, ids[127]).round));
    let old = rows.clone();
    assert!(crate::battle_group::incoming_slice_resolved_with_slow(
        &mut rows,
        &[false; 128],
        hp,
        false,
        &vec![60; 128],
        (false, 0),
        &[],
        &[true; 128],
        &[false; 128],
        &vec![100; 128],
        |_, n| {
            calls += 1;
            n
        },
        |_, _, n| n,
        |_| false,
        |_, n| n
    )
    .is_err());
    assert_eq!(calls, 0);
    assert_eq!(rows, old);
}

#[test]
fn native_owners_parked_shadow_phase_and_group_promotion_never_replace_outsider_payment() {
    let c = career();
    let f = crate::battle_group::builtin().unwrap().current(5).unwrap();
    let mut primary = Some(round(c, f.members[0]));
    let mut q = Poison::default();
    let mut group = Group::begin(f, primary.unwrap(), c).unwrap();
    let mut ambient = Roster::default();
    let mut o = Owners::default();
    let mut outsider = body(c, ordinary_ids()[0]);
    assert!(outsider.round.attack_with_timing(20, 60));
    for _ in 0..30 {
        outsider.round.tick_events_with_enemy_recovery(
            false,
            false,
            crate::campaign_timing::enemy_recovery(c),
        );
    }
    // Ordinary overflow must be parked. Carry the actual completed paid swing
    // onto the current formation focus, then focus the ordinary actual body.
    primary.as_mut().unwrap().carry_player_from(outsider.round);
    outsider.round.park_player();
    outsider.poison = poison(outsider.round, 47);
    let world = (f.scene, 0xcafe);
    o.insert(outsider, world, view(primary, q, &group, &ambient))
        .unwrap();
    assert!(o
        .focus(
            &mut primary,
            &mut q,
            &mut group,
            &mut ambient,
            outsider.actor(),
            world
        )
        .unwrap());
    let actual = primary.unwrap();
    let actual_poison = q;
    assert!(actual.cooldown > 0 && actual.player_swing.is_none());
    let mut won = o.root().unwrap();
    let hp = won.round.enemy_hp;
    assert_eq!(won.round.apply_extra_damage(hp), hp);
    assert_eq!(won.round.outcome, Outcome::Won);
    o.store(
        &mut primary,
        &mut q,
        &mut group,
        &mut ambient,
        Owner::FormationPrimary,
        won,
    )
    .unwrap();
    assert!(o
        .formation_transition(&mut primary, &mut q, &mut group, &ambient, |g, r, p| {
            let changed = g.advance_phase(r, c)?;
            p.reconcile(Some(*r));
            Ok(changed)
        })
        .unwrap());
    assert!(group.second_phase_active(o.formation_primary(primary, &group).unwrap()));
    assert_eq!(o.root().unwrap().actor(), f.second_phase.unwrap());
    assert_eq!(primary, Some(actual));
    assert_eq!(q, actual_poison);
    assert_eq!(o.root().unwrap().round.cooldown, 0);
    let cold = Owners::decode(&o.encode().unwrap(), c).unwrap();
    assert_eq!(cold, o);
    let before = (o.clone(), primary, q, group);
    assert!(o
        .formation_transition(&mut primary, &mut q, &mut group, &ambient, |_, r, _| {
            r.enemy_hp = 1;
            Err::<(), String>("reject staged controller operation".into())
        })
        .is_err());
    assert_eq!((o.clone(), primary, q, group), before);
    // A real second-form fatal is settled by the caller before Group retires.
    let mut won = o.root().unwrap();
    let hp = won.round.enemy_hp;
    assert_eq!(won.round.apply_extra_damage(hp), hp);
    o.store(
        &mut primary,
        &mut q,
        &mut group,
        &mut ambient,
        Owner::FormationPrimary,
        won,
    )
    .unwrap();
    assert!(!o
        .formation_transition(&mut primary, &mut q, &mut group, &ambient, |g, r, p| Ok(
            g.advance_target(r, p)
        ))
        .unwrap());
    assert!(!group.active());
    assert!(o.root().is_none());
    assert_eq!(primary, Some(actual));
    assert_eq!(q, actual_poison);
    assert_eq!(
        o.project(view(primary, q, &group, &ambient)).unwrap().len(),
        1
    );
}

#[test]
fn native_owners_legacy_only_focus_does_not_adopt_an_unused_extension() {
    let c = career();
    let f = crate::battle_group::builtin().unwrap().current(1).unwrap();
    let mut p = Some(round(c, f.members[0]));
    let mut q = Poison::default();
    let mut g = Group::begin(f, p.unwrap(), c).unwrap();
    let mut a = Roster::default();
    let mut o = Owners::default();
    let mut expected_group = g;
    let mut expected = p.unwrap();
    let mut expected_poison = q;
    assert!(expected_group.switch(&mut expected, &mut expected_poison, f.members[1]));
    assert!(o
        .focus(&mut p, &mut q, &mut g, &mut a, f.members[1], (f.scene, 1))
        .unwrap());
    assert_eq!(g, expected_group);
    assert_eq!(p, Some(expected));
    assert_eq!(q, expected_poison);
    assert!(!o.used());
    assert_eq!(o.encode().unwrap(), [0; RECORD_SIZE]);
}

#[test]
fn native_secondary_duplicate_body_refuses_before_any_clock_or_callback() {
    let c = career();
    let r = body(c, ordinary_ids()[0]).round;
    let mut rows = [Some(r); 2];
    let before = rows;
    let mut calls = 0;
    assert!(crate::battle_group::incoming_slice_resolved_with_slow(
        &mut rows,
        &[true; 2],
        r.player_hp,
        false,
        &[60; 2],
        (false, 0),
        &[],
        &[true; 2],
        &[false; 2],
        &[100; 2],
        |_, n| {
            calls += 1;
            n
        },
        |_, _, n| n,
        |_| false,
        |_, n| n
    )
    .is_err());
    assert_eq!(calls, 0);
    assert_eq!(rows, before);
}

#[test]
fn legacy_group_wrappers_keep_empty_paths_lazy_and_reject_bad_career_rules_fallibly() {
    // A typed career under a different rule identity reproduces the existing
    // negative Authority restore fixture without changing any encoded bytes.
    let other = crate::jobs::Rules::new(vec![0, 100], vec![]).unwrap();
    let wrong = Career::start(Job::Monk, &other);
    let empty = Group::default();
    empty
        .validate(None, wrong, 0, 0, &Population::default())
        .unwrap();
    assert_eq!(Group::decode(&empty.encode(), wrong).unwrap(), empty);
    let c = career();
    let formation = crate::battle_group::builtin().unwrap().current(1).unwrap();
    let primary = round(c, formation.members[0]);
    let occupied = Group::begin(formation, primary, c).unwrap();
    assert!(Group::decode(&occupied.encode(), wrong).is_err());
    assert!(occupied
        .validate(
            Some(primary),
            wrong,
            formation.scene,
            1,
            &Population::default()
        )
        .is_err());
}
