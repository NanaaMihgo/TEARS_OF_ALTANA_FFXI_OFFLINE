//! Same-area native lifecycle adapters. Defined actor IDs and typed prior
//! bodies/learned numeric skill are analytical prerequisites; these tests do not
//! admit mixed entry, original acquisition, or a Host persistence envelope.
use super::*;
use crate::{
    native_owners::{Body, View},
    pets::Target,
    poison::Poison,
    practice::{Opponent, Outcome, Round},
};

fn fixture(homes: Option<&[Vec3; 9]>) -> (Authority, Vec<u32>) {
    let mut host = ambient_tests::configured_sleep_with_homes(35, true, false, homes);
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
    let dagger = crate::melee_skills::Skill::Dagger;
    for _ in 0..16_384 {
        if host.state.tactical.skills.raw(dagger) >= 50 {
            break;
        }
        host.state.tactical.skills.train(career, dagger, 35);
    }
    assert!(host.state.tactical.skills.raw(dagger) >= 50);
    host.state.tactical.skills.validate(career).unwrap();
    host.state.dagger_study = crate::dagger_study::Study::from_skill_projection(
        host.state.tactical.skills.raw(dagger) / 10,
    );
    assert!(host.state.dagger_study.learned());
    host.state.practice =
        Some(Round::for_career(Opponent::Area(ids[0]), host.state.health.hp, career).unwrap());
    (host, ids)
}
fn poison(round: Round, phase: usize) -> Poison {
    let mut poison = Poison::default();
    poison.apply(round.opponent, 1000);
    for _ in 0..phase {
        assert!(poison.tick().is_none());
    }
    poison
}
fn insert(state: &mut State, actor: u32, phase: usize) {
    let mut round =
        Round::for_career(Opponent::Area(actor), state.health.hp, state.career).unwrap();
    round.park_player();
    let area = state.area.as_ref().unwrap();
    assert!(state
        .mixed
        .owners
        .insert(
            Body {
                round,
                poison: poison(round, phase)
            },
            (area.binding().scene, area.identity()),
            View {
                primary: state.practice,
                poison: state.poison,
                group: &state.battle_group,
                ambient: &state.ambient
            }
        )
        .unwrap());
}
fn paid_recovery(state: &mut State) -> Round {
    let career = state.career;
    let round = state.practice.as_mut().unwrap();
    assert!(round.attack_with_timing(20, 60));
    // Finish this original paid swing while unreachable. These typed domain
    // ticks qualify prior recovery, not an additional Authority impact source.
    for _ in 0..30 {
        round.tick_events_with_enemy_recovery(
            false,
            false,
            crate::campaign_timing::enemy_recovery(career),
        );
    }
    assert!(round.player_swing.is_none() && round.cooldown > 0 && round.active());
    *round
}
fn world(state: &State) -> (u64, u64) {
    let area = state.area.as_ref().unwrap();
    (area.binding().scene, area.identity())
}

#[test]
fn native_owner_lifecycle_focus_exchanges_existing_poison_and_clocks_without_capture_or_payment() {
    let (mut host, ids) = fixture(None);
    host.state.poison = poison(host.state.practice.unwrap(), 5);
    insert(&mut host.state, ids[1], 17);
    insert(&mut host.state, ids[2], 41);
    let original = paid_recovery(&mut host.state);
    let original_poison = host.state.poison;
    let target = host.state.native_body(ids[1]).unwrap().unwrap().body;
    let unrelated = host.state.native_body(ids[2]).unwrap().unwrap().body;
    for id in &ids[..3] {
        let actual_world = world(&host.state);
        host.state
            .bard_effects
            .ensure_key(Target::Enemy(*id), actual_world)
            .unwrap();
    }
    host.state.validate_native_owners().unwrap();
    let clock = host.state.clock;
    let mana = host.state.magic.mana;
    let tp = host.state.tactical.amount();
    let skills = host.state.tactical.skills;
    let captures = (
        host.state.bard_effects,
        host.state.puppetmaster_feedback,
        host.state.mixed.feedback.clone(),
        host.state.puppetmaster_circuits,
        host.state.mixed.circuits.clone(),
        host.state.bard_tempo,
    );
    assert!(host.state.focus_native_owner(ids[1]).unwrap());
    let mut expected = target.round;
    expected.carry_player_from(original);
    assert_eq!(host.state.practice, Some(expected));
    assert_eq!(host.state.poison, target.poison);
    let mut parked = original;
    parked.park_player();
    let old = host.state.native_body(ids[0]).unwrap().unwrap().body;
    assert_eq!(
        old,
        Body {
            round: parked,
            poison: original_poison
        }
    );
    assert_eq!(
        host.state.native_body(ids[2]).unwrap().unwrap().body,
        unrelated
    );
    assert_eq!(host.state.clock, clock);
    assert_eq!(host.state.magic.mana, mana);
    assert_eq!(host.state.tactical.amount(), tp);
    assert_eq!(host.state.tactical.skills, skills);
    assert_eq!(
        (
            host.state.bard_effects,
            host.state.puppetmaster_feedback,
            host.state.mixed.feedback.clone(),
            host.state.puppetmaster_circuits,
            host.state.mixed.circuits.clone(),
            host.state.bard_tempo
        ),
        captures
    );
    host.state.validate_native_owners().unwrap();
    assert!(host.state.focus_native_owner(ids[0]).unwrap());
    assert_eq!(host.state.practice, Some(original));
    assert_eq!(host.state.poison, original_poison);
    assert_eq!(
        host.state.native_body(ids[1]).unwrap().unwrap().body,
        target
    );
    let before = host.checkpoint();
    assert!(!host.state.focus_native_owner(ids[0]).unwrap());
    assert!(!host.state.focus_native_owner(ids[8]).unwrap());
    assert_eq!(host.checkpoint(), before);
    // The ordinary original swing gate still applies to focus changes.
    for _ in 0..original.cooldown {
        host.state
            .practice
            .as_mut()
            .unwrap()
            .tick_events_with_enemy_recovery(false, false, 240);
    }
    assert!(host
        .state
        .practice
        .as_mut()
        .unwrap()
        .attack_with_timing(20, 60));
    let pending = host.checkpoint();
    assert!(!host.state.focus_native_owner(ids[1]).unwrap());
    assert_eq!(host.checkpoint(), pending);
}

#[test]
fn native_owner_lifecycle_settle_retires_terminal_overflow_and_promotes_once_without_reward() {
    for outcome in [Outcome::Won, Outcome::Stopped] {
        let (mut host, ids) = fixture(None);
        host.state.poison = poison(host.state.practice.unwrap(), 5);
        for (actor, phase) in [(ids[1], 17), (ids[2], 41), (ids[3], 53)] {
            insert(&mut host.state, actor, phase);
        }
        let primary = paid_recovery(&mut host.state);
        let survivor = host.state.native_body(ids[2]).unwrap().unwrap().body;
        let unrelated = host.state.native_body(ids[3]).unwrap().unwrap().body;
        let mut finished = host.state.native_body(ids[1]).unwrap().unwrap().body.round;
        finished.finish(Outcome::Stopped);
        host.state.store_native_round(finished).unwrap();
        // Real terminal producers resolve population with the stored outcome.
        host.state.area_combat.resolve(Some(finished));
        let mut ended = primary;
        if outcome == Outcome::Won {
            ended.apply_extra_damage(u16::MAX);
        } else {
            ended.finish(outcome);
        }
        host.state.store_native_round(ended).unwrap();
        host.state.area_combat.resolve(Some(ended));
        host.state.validate_native_owners().unwrap();
        let before_resources = (
            host.state.career,
            host.state.progression,
            host.state.wallet,
            host.state.tactical.amount(),
            host.state.magic.mana,
            host.state.tactical.skills,
            host.state.clock,
        );
        ambient_actions::settle(&mut host.state).unwrap();
        let promoted = host.state.practice.unwrap();
        let mut expected = survivor.round;
        expected.carry_player_from(ended);
        assert_eq!(promoted, expected);
        assert_eq!(host.state.poison, survivor.poison);
        assert_eq!(promoted.cooldown, primary.cooldown);
        assert!(host.state.native_body(ids[0]).unwrap().is_none());
        assert!(host.state.native_body(ids[1]).unwrap().is_none());
        assert_eq!(
            host.state.native_body(ids[3]).unwrap().unwrap().body,
            unrelated
        );
        assert_eq!(host.state.native_bodies().unwrap().len(), 2);
        assert!(
            host.state.ambient.is_empty(),
            "overflow-only settlement cannot depend on legacy lanes"
        );
        assert_eq!(
            host.state.area_combat.remaining(ids[0]),
            Some(if outcome == Outcome::Won {
                crate::area_combat::respawn_ticks(ids[0])
            } else {
                crate::area_combat::RECOVERY
            })
        );
        assert_eq!(
            host.state.area_combat.remaining(ids[1]),
            Some(crate::area_combat::RECOVERY)
        );
        assert_eq!(
            host.state.area_motion.pose(ids[0]).unwrap().phase,
            if outcome == Outcome::Won {
                crate::area_motion::Phase::Defeated
            } else {
                crate::area_motion::Phase::Returning
            }
        );
        assert_eq!(
            host.state.area_motion.pose(ids[1]).unwrap().phase,
            crate::area_motion::Phase::Returning
        );
        assert_eq!(
            (
                host.state.career,
                host.state.progression,
                host.state.wallet,
                host.state.tactical.amount(),
                host.state.magic.mana,
                host.state.tactical.skills,
                host.state.clock
            ),
            before_resources,
            "settlement neither awards a loaded win nor creates payment"
        );
        host.state.validate_native_owners().unwrap();
        let settled = host.checkpoint();
        let events = host.state.battle.entries().clone();
        ambient_actions::settle(&mut host.state).unwrap();
        assert_eq!(host.checkpoint(), settled);
        assert_eq!(host.state.battle.entries(), &events);
    }
}

#[test]
fn native_owner_lifecycle_no_successor_retains_terminal_primary_and_used_world_history() {
    let (mut host, ids) = fixture(None);
    insert(&mut host.state, ids[1], 17);
    let mut peer = host.state.native_body(ids[1]).unwrap().unwrap().body.round;
    peer.finish(Outcome::Stopped);
    host.state.store_native_round(peer).unwrap();
    let mut primary = host.state.practice.unwrap();
    primary.finish(Outcome::Stopped);
    host.state.store_native_round(primary).unwrap();
    let actual_world = world(&host.state);
    ambient_actions::settle(&mut host.state).unwrap();
    assert_eq!(host.state.practice, Some(primary));
    assert!(host.state.native_body(ids[1]).unwrap().is_none());
    assert_eq!(host.state.native_bodies().unwrap().len(), 1);
    assert!(host.state.mixed.owners.used());
    assert_eq!(host.state.mixed.owners.world(), Some(actual_world));
    let before = host.checkpoint();
    ambient_actions::settle(&mut host.state).unwrap();
    assert_eq!(host.checkpoint(), before);
}

#[test]
fn native_owner_lifecycle_leash_handles_overflow_only_without_advancing_nearby_or_focus_work() {
    let homes = [
        Vec3::new(1., 0., 0.),
        Vec3::new(30., 0., 0.),
        Vec3::new(1., 0., 2.),
        Vec3::new(2., 0., 2.),
        Vec3::new(3., 0., 2.),
        Vec3::new(4., 0., 2.),
        Vec3::new(5., 0., 2.),
        Vec3::new(6., 0., 2.),
        Vec3::new(7., 0., 2.),
    ];
    let (mut host, ids) = fixture(Some(&homes));
    host.set_chase_range(0.);
    insert(&mut host.state, ids[1], 17);
    insert(&mut host.state, ids[2], 41);
    let primary = paid_recovery(&mut host.state);
    let peer = host.state.native_body(ids[1]).unwrap().unwrap().body;
    let nearby = host.state.native_body(ids[2]).unwrap().unwrap().body;
    host.state.validate_native_owners().unwrap();
    let clock = host.state.clock;
    let skills = host.state.tactical.skills;
    ambient_actions::leash_peers(&mut host.state).unwrap();
    let leashed = host.state.native_body(ids[1]).unwrap().unwrap().body;
    let mut expected = peer.round;
    expected.finish(Outcome::Stopped);
    assert_eq!(
        leashed,
        Body {
            round: expected,
            poison: Poison::default()
        }
    );
    assert_eq!(host.state.practice, Some(primary));
    assert_eq!(
        host.state.native_body(ids[2]).unwrap().unwrap().body,
        nearby
    );
    assert_eq!(host.state.clock, clock);
    assert_eq!(host.state.tactical.skills, skills);
    assert!(host.state.ambient.is_empty());
    assert_eq!(
        host.state.area_combat.remaining(ids[1]),
        Some(crate::area_combat::RECOVERY)
    );
    assert_eq!(
        host.state.area_motion.pose(ids[1]).unwrap().phase,
        crate::area_motion::Phase::Returning
    );
    ambient_actions::settle(&mut host.state).unwrap();
    assert!(host.state.native_body(ids[1]).unwrap().is_none());
    assert_eq!(
        host.state.native_body(ids[2]).unwrap().unwrap().body,
        nearby
    );
    assert_eq!(host.state.practice, Some(primary));
}

#[test]
fn native_owner_lifecycle_malformed_used_projection_refuses_focus_leash_and_settle_atomically() {
    let (mut host, ids) = fixture(None);
    insert(&mut host.state, ids[1], 17);
    let actual = host.state.native_body(ids[1]).unwrap().unwrap().body;
    host.state.practice = Some(actual.round);
    host.state.poison = actual.poison;
    let before = host.checkpoint();
    let feed = host.state.battle.entries().clone();
    assert!(host.state.focus_native_owner(ids[0]).is_err());
    assert_eq!(host.checkpoint(), before);
    assert!(ambient_actions::leash_peers(&mut host.state).is_err());
    assert_eq!(host.checkpoint(), before);
    assert!(ambient_actions::settle(&mut host.state).is_err());
    assert_eq!(host.checkpoint(), before);
    assert_eq!(host.state.battle.entries(), &feed);
}

#[test]
fn native_owner_lifecycle_actual_select_engage_focus_preserves_paid_recovery_and_refuses_new_life()
{
    let (mut host, ids) = fixture(None);
    host.state.poison = poison(host.state.practice.unwrap(), 5);
    insert(&mut host.state, ids[1], 17);
    let paid = paid_recovery(&mut host.state);
    let target = host.state.native_body(ids[1]).unwrap().unwrap().body;
    let actual_world = world(&host.state);
    let bfx_keys = [ids[0], ids[1]].map(|actor| {
        host.state
            .bard_effects
            .ensure_key(Target::Enemy(actor), actual_world)
            .unwrap()
    });
    assert!(bfx_keys.iter().all(|key| key.epoch != 0));
    // PFD is absent in this fixture: unchanged PFD fields below establish no
    // new capture, not preservation of an existing paid automaton receipt.
    assert!(!host.state.puppetmaster_feedback.adopted());
    let send = |host: &mut Authority, command| {
        host.request(Request {
            sequence: host.next_sequence(),
            command,
        })
        .unwrap()
    };
    let resources = (
        host.state.magic.mana,
        host.state.tactical.amount(),
        host.state.wallet,
    );
    let source_keys = (
        host.state.bard_effects.counters(),
        host.state.puppetmaster_feedback.next_epoch,
        host.state.mixed.feedback.clone(),
        host.state.puppetmaster_circuits,
        host.state.bard_tempo,
    );
    let sequence = host.next_sequence();
    assert!(send(&mut host, Command::SelectTarget(Some(ids[1]))));
    assert!(host.state.engage_blocker().is_none());
    assert!(send(&mut host, Command::Engage));
    assert_eq!(host.next_sequence(), sequence + 2);
    let mut expected = target.round;
    expected.carry_player_from(paid);
    assert_eq!(host.state.practice, Some(expected));
    assert_eq!(host.state.poison, target.poison);
    assert_eq!(host.state.auto_attack, Some(target.round.opponent));
    assert_eq!(host.state.native_bodies().unwrap().len(), 2);
    assert_eq!(
        (
            host.state.magic.mana,
            host.state.tactical.amount(),
            host.state.wallet
        ),
        resources
    );
    assert_eq!(
        (
            host.state.bard_effects.counters(),
            host.state.puppetmaster_feedback.next_epoch,
            host.state.mixed.feedback.clone(),
            host.state.puppetmaster_circuits,
            host.state.bard_tempo
        ),
        source_keys
    );
    for key in bfx_keys {
        assert_eq!(
            host.state
                .bard_effects
                .keys()
                .find(|current| current.target == key.target),
            Some(key),
            "Request-based focus retains the exact allocated Bard target life"
        );
    }
    host.state.validate_native_owners().unwrap();
    // This actor really is loaded, but has no owned life. Selection cannot turn
    // the new mixed-entry gate into a fresh body or another capture/TP source.
    assert!(send(&mut host, Command::SelectTarget(Some(ids[8]))));
    assert!(host.state.engage_blocker().is_some());
    let before_refusal = host.checkpoint();
    assert!(!send(&mut host, Command::Engage));
    assert_eq!(host.checkpoint(), before_refusal);
    assert!(host.state.native_body(ids[8]).unwrap().is_none());
    // Prior domain recovery completes while unreachable, then an actual paid
    // pending swing must still block Request-based focus admission.
    for _ in 0..paid.cooldown {
        host.state
            .practice
            .as_mut()
            .unwrap()
            .tick_events_with_enemy_recovery(false, false, 240);
    }
    assert!(host
        .state
        .practice
        .as_mut()
        .unwrap()
        .attack_with_timing(20, 60));
    assert!(send(&mut host, Command::SelectTarget(Some(ids[0]))));
    let pending = host.checkpoint();
    let pending_sequence = host.next_sequence();
    assert!(!send(&mut host, Command::Engage));
    assert_eq!(
        host.next_sequence(),
        pending_sequence + 1,
        "valid no-effect commands retain ordinary sequence semantics"
    );
    assert_eq!(host.checkpoint(), pending);
    assert_eq!(host.state.practice.unwrap().opponent, target.round.opponent);
    assert_eq!(host.state.practice.unwrap().player_swing, Some(0));
    assert_eq!(host.state.practice.unwrap().cooldown, 60);
}

#[test]
fn native_owner_lifecycle_scripted_battlefield_entry_refuses_coexisting_native_lives() {
    const BLOCKED: &str = "Finish the ordinary native encounters first";
    let (mut host, ids) = fixture(None);
    insert(&mut host.state, ids[1], 17);
    assert!(!host.state.ambient.has_rounds(), "overflow-only ownership");
    assert_eq!(host.state.battlefield_entry_blocker(), Some(BLOCKED));
    // A terminal overflow body awaiting settlement still blocks entry.
    let mut peer = host.state.native_body(ids[1]).unwrap().unwrap().body.round;
    peer.finish(Outcome::Stopped);
    host.state.store_native_round(peer).unwrap();
    host.state.area_combat.resolve(Some(peer));
    assert_eq!(host.state.battlefield_entry_blocker(), Some(BLOCKED));
    let mut primary = host.state.practice.unwrap();
    primary.finish(Outcome::Stopped);
    host.state.store_native_round(primary).unwrap();
    host.state.area_combat.resolve(Some(primary));
    ambient_actions::settle(&mut host.state).unwrap();
    // Only the settled terminal observation remains; the native rule no longer
    // applies and ordinary mission-location rules decide entry.
    assert_eq!(host.state.native_bodies().unwrap().len(), 1);
    assert!(host.state.mixed.owners.used());
    assert_ne!(host.state.battlefield_entry_blocker(), Some(BLOCKED));
    // Malformed used ownership fails closed.
    let mut broken = host.state.clone();
    broken.area = None;
    assert!(broken.battlefield_entry_blocker().is_some());
}

#[test]
fn native_owner_lifecycle_generic_combat_rounds_see_complete_used_union() {
    let (mut host, ids) = fixture(None);
    // Unused policy: the exact predecessor sparse projection.
    assert!(!host.state.mixed.owners.used());
    let legacy = host.state.combat_rounds();
    assert_eq!(legacy, host.state.try_combat_rounds().unwrap());
    assert!(legacy
        .iter()
        .flatten()
        .all(|round| round.opponent.npc_id() != ids[1]));
    // Used policy: generic consumers see the overflow life too, in the same
    // canonical order as the checked projection.
    insert(&mut host.state, ids[1], 17);
    let used = host.state.combat_rounds();
    assert_eq!(used, host.state.try_combat_rounds().unwrap());
    assert_eq!(used.iter().flatten().count(), 2);
    assert!(used
        .iter()
        .flatten()
        .any(|round| round.opponent.npc_id() == ids[1] && round.active()));
    let checkpoint = host.checkpoint();
    assert_eq!(checkpoint.combat_rounds(), used);
    // A retain-style legacy reconciler no longer drops the overflow body's
    // record merely because the predecessor projection omitted it.
    let mut controls = host.state.battle_group.controls;
    controls.reconcile(&used);
    assert_eq!(controls, host.state.battle_group.controls);
}

#[test]
fn native_owner_lifecycle_enmity_overflow_covers_complete_union_without_capacity_panic() {
    // Analytical: typed parked lives from the global native dictionary exceed
    // the eleven legacy ENV rows; this is not loaded-area admission evidence.
    let (mut host, _) = fixture(None);
    assert!(host.state.party_abilities.enabled());
    let inserted = overflow_lives(&mut host, 15);
    reconcile_party_abilities(&mut host.state).unwrap();
    let view = host.state.enmity_view().unwrap();
    assert_eq!(view.len(), 16, "every active body holds initial enmity");
    for id in &inserted {
        assert_ne!(view.membership(*id), 0);
    }
    assert!(
        !host.state.mixed.enmity.is_empty(),
        "excess rows use overflow"
    );
    // Idempotent: a second reconciliation claims nothing new.
    let before = (host.state.enmity, host.state.mixed.enmity.clone());
    reconcile_party_abilities(&mut host.state).unwrap();
    assert_eq!((host.state.enmity, host.state.mixed.enmity.clone()), before);
}

/// Analytical typed parked lives from the global native dictionary, inserted
/// into the used overflow lane of the loaded fixture world.
pub(super) fn overflow_lives(host: &mut Authority, count: usize) -> Vec<u32> {
    let area = host.state.area.as_ref().unwrap();
    let world = (area.binding().scene, area.identity());
    let candidates: Vec<u32> = include_str!("../../content/campaign/enemies.txt")
        .lines()
        .filter_map(|line| {
            let mut row = line.split_whitespace();
            if row.next()? != "spawn" {
                return None;
            }
            row.next()?;
            u32::from_str_radix(row.next()?.strip_prefix("0x")?, 16).ok()
        })
        .collect();
    let mut inserted = Vec::new();
    for id in candidates {
        if inserted.len() == count || inserted.contains(&id) {
            continue;
        }
        let Ok(mut round) =
            Round::for_career(Opponent::Area(id), host.state.health.hp, host.state.career)
        else {
            continue;
        };
        round.park_player();
        let mut owners = host.state.mixed.owners.clone();
        if owners.insert(
            Body {
                round,
                poison: Poison::default(),
            },
            world,
            View {
                primary: host.state.practice,
                poison: host.state.poison,
                group: &host.state.battle_group,
                ambient: &host.state.ambient,
            },
        ) == Ok(true)
        {
            host.state.mixed.owners = owners;
            inserted.push(id);
        }
    }
    assert_eq!(inserted.len(), count);
    inserted
}

#[test]
fn native_owner_lifecycle_weapon_skill_effects_overflow_apply_tick_and_retain() {
    let (mut host, _) = fixture(None);
    let lives = overflow_lives(&mut host, 15);
    let area = host.state.area.as_ref().unwrap();
    let (scene, population) = (area.binding().scene, area.identity());
    let state = &mut host.state;
    for (i, id) in lives.iter().enumerate() {
        assert!(state
            .mixed
            .weapon_skills
            .apply(
                &mut state.weapon_skill_effects,
                *id,
                2 + i as u16 % 2,
                scene,
                population
            )
            .unwrap());
    }
    assert!(
        state.mixed.weapon_skills.count() > 0,
        "excess rows use overflow"
    );
    for id in &lives {
        assert!(
            state
                .mixed
                .weapon_skills
                .remaining(&state.weapon_skill_effects, *id)
                > 0
        );
    }
    reconcile_weapon_skill_effects(state).unwrap();
    for id in &lives {
        assert!(
            state
                .mixed
                .weapon_skills
                .remaining(&state.weapon_skill_effects, *id)
                > 0
        );
    }
    // Two ticks expire every window across both lanes; used history remains.
    for _ in 0..3 {
        state
            .mixed
            .weapon_skills
            .tick(&mut state.weapon_skill_effects)
            .unwrap();
    }
    assert!(lives.iter().all(|id| state
        .mixed
        .weapon_skills
        .remaining(&state.weapon_skill_effects, *id)
        == 0));
    assert_eq!(state.mixed.weapon_skills.count(), 0);
    assert!(state.mixed.weapon_skills.used());
}

#[test]
fn native_owner_lifecycle_control_overflow_apply_read_tick_and_reconcile() {
    use crate::spellbook::Spell;
    let (mut host, _) = fixture(None);
    assert!(
        host.state.real_magic.control_enabled(),
        "fixture adopts control rules"
    );
    let lives = overflow_lives(&mut host, 15);
    let state = &mut host.state;
    for id in &lives {
        assert!(control_ops!(state).apply(*id, Spell::Paralyze, 1));
    }
    assert!(
        state.mixed.control.status_count() > 0,
        "excess rows use overflow"
    );
    for id in &lives {
        assert!(state
            .mixed
            .control
            .paralyzed(&state.battle_group.controls, *id));
    }
    // Retiring half the bodies drops exactly their rows across both lanes.
    let (kept, retired) = lives.split_at(8);
    for id in retired {
        assert!(state.mixed.owners.retire(*id));
    }
    let rounds = state.try_combat_rounds().unwrap();
    control_ops!(state).reconcile(&rounds);
    for id in kept {
        assert!(state
            .mixed
            .control
            .paralyzed(&state.battle_group.controls, *id));
    }
    for id in retired {
        assert!(!state
            .mixed
            .control
            .paralyzed(&state.battle_group.controls, *id));
    }
    // Ticking expires every remaining status in both lanes.
    for _ in 0..crate::control_magic::duration(Spell::Paralyze) {
        control_ops!(state).advance_tick();
    }
    assert!(kept.iter().all(|id| !state
        .mixed
        .control
        .paralyzed(&state.battle_group.controls, *id)));
    assert_eq!(state.mixed.control.status_count(), 0);
}

#[test]
fn native_owner_lifecycle_overflow_only_lives_count_as_combat_for_lifecycle_gates() {
    let (mut host, _) = fixture(None);
    // Settle the focus so only parked overflow lives remain engaged.
    overflow_lives(&mut host, 2);
    host.state.practice = None;
    host.state.poison = Default::default();
    assert!(!host.state.ambient.has_rounds());
    assert!(!host.state.mixed.owners.is_empty());
    assert_eq!(host.state.lifecycle_blocker(false), Some("In combat"));
    host.state.mixed.owners.depart();
    assert_ne!(host.state.lifecycle_blocker(false), Some("In combat"));
}

#[test]
fn native_owner_lifecycle_enemy_tp_uses_the_authoritative_native_book() {
    use crate::pets::Target;
    let (mut host, _) = fixture(None);
    let lives = overflow_lives(&mut host, 2);
    let area = host.state.area.as_ref().unwrap();
    let world = (area.binding().scene, area.identity());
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
    host.state.mixed.tp = tp;
    let id = lives[0];
    assert_eq!(enemy_tp::amount(&host.state, Target::Enemy(id)), 0);
    enemy_tp::add(&mut host.state, Target::Enemy(id), 450).unwrap();
    assert_eq!(host.state.mixed.tp.amount(id), Some(450));
    assert_eq!(enemy_tp::amount(&host.state, Target::Enemy(id)), 450);
    assert_eq!(
        enemy_tp::drain(&mut host.state, Target::Enemy(id), 100).unwrap(),
        100
    );
    assert_eq!(host.state.mixed.tp.amount(id), Some(350));
    let scene = world.0;
    assert_eq!(
        enemy_tp::spend_native(&mut host.state, scene, id).unwrap(),
        350
    );
    assert_eq!(host.state.mixed.tp.amount(id), Some(0));
    // The other life's book row is untouched.
    assert_eq!(host.state.mixed.tp.amount(lives[1]), Some(0));
}

#[test]
fn native_owner_lifecycle_complete_magic_overflow_apply_read_tick_and_retire() {
    use crate::spellbook::Spell;
    let (mut host, _) = fixture(None);
    let lives = overflow_lives(&mut host, 64);
    let level = crate::melee_skills::career_level(host.state.career);
    let has = |state: &State, id: u32, s: Spell| {
        state
            .real_magic
            .additional
            .effects
            .expanded(&state.mixed.complete_magic)
            .has(id, s)
    };
    // 64 lives x two non-opposed DoTs (Burn, Shock) fill the 128 legacy rows;
    // a third non-opposed DoT (Choke) must use the overflow lane.
    for id in &lives {
        for s in [Spell::Burn, Spell::Shock] {
            let power = crate::complete_magic::strength(s, level);
            assert!(complete_spells::cm_apply(&mut host.state, *id, s, power).unwrap());
        }
    }
    assert!(
        host.state.mixed.complete_magic.is_empty(),
        "legacy rows suffice so far"
    );
    let shocked = &lives[..4];
    let power = crate::complete_magic::strength(Spell::Choke, level);
    for id in shocked {
        assert!(complete_spells::cm_apply(&mut host.state, *id, Spell::Choke, power).unwrap());
    }
    assert!(
        !host.state.mixed.complete_magic.is_empty(),
        "excess rows use overflow"
    );
    assert!(shocked.iter().all(|id| has(&host.state, *id, Spell::Choke)));
    // A retired shocked life loses its overflow and legacy rows in the CM tick.
    let retired = lives[0];
    assert!(host.state.mixed.owners.retire(retired));
    complete_spells::tick(&mut host.state).unwrap();
    assert!(!has(&host.state, retired, Spell::Choke));
    assert!(!has(&host.state, retired, Spell::Burn));
    assert!(shocked[1..]
        .iter()
        .all(|id| has(&host.state, *id, Spell::Choke)));
    // Overflow rows expire through their own duration tick.
    for _ in 0..crate::complete_magic::duration(Spell::Choke) {
        host.state.real_magic.advance_recasts();
        host.state.mixed.complete_magic.tick_overflow();
    }
    assert!(shocked[1..]
        .iter()
        .all(|id| !has(&host.state, *id, Spell::Choke)));
    assert!(host.state.mixed.complete_magic.is_empty());
    assert!(host.state.mixed.complete_magic.used());
}

#[test]
fn native_owner_lifecycle_bard_keys_overflow_beyond_legacy_native_slots() {
    let (mut host, _) = fixture(None);
    assert!(host.state.bard_effects.adopted());
    let lives = overflow_lives(&mut host, 15);
    let world = world(&host.state);
    let state = &mut host.state;
    let mut keys = Vec::new();
    for id in &lives {
        keys.push(
            bard_fx!(state)
                .ensure_key(Target::Enemy(*id), world)
                .unwrap(),
        );
    }
    assert!(
        !state.mixed.bard.is_empty(),
        "keys beyond the legacy slots use overflow"
    );
    let view: Vec<_> = state
        .bard_effects
        .expanded(&state.mixed.bard)
        .keys()
        .collect();
    assert!(keys.iter().all(|k| view.contains(k)));
    // Retirement removes exactly the requested lifetime keys in both lanes.
    let (kept, retired) = keys.split_at(5);
    for key in retired {
        bard_fx!(state).retire(*key);
    }
    let view: Vec<_> = state
        .bard_effects
        .expanded(&state.mixed.bard)
        .keys()
        .collect();
    assert!(kept.iter().all(|k| view.contains(k)));
    assert!(retired.iter().all(|k| !view.contains(k)));
    assert!(state.mixed.bard.used());
}

#[test]
fn native_owner_lifecycle_restore_validates_overflow_bodies_and_composite_control() {
    use crate::spellbook::Spell;
    let (mut host, ids) = fixture(None);
    insert(&mut host.state, ids[1], 0);
    insert(&mut host.state, ids[2], 0);
    let state = &mut host.state;
    for id in [ids[0], ids[1], ids[2]] {
        assert!(control_ops!(state).apply(id, Spell::Paralyze, 1));
    }
    host.state.validate_native_owners().unwrap();
    // One actual frame engages every participant's motion as live play does.
    host.advance(1. / 60.).unwrap();
    assert!([ids[1], ids[2]]
        .iter()
        .all(|id| host.state.native_body(*id).unwrap().is_some()));
    let saved = host.checkpoint();
    // Loaded ordinary overflow lives restore through the composite Control
    // validation and advance like the live authority.
    let (mut cold, _) = fixture(None);
    cold.restore(saved.clone()).unwrap();
    assert_eq!(cold.checkpoint(), saved);
    let mut twin = host.clone();
    cold.advance(1. / 60.).unwrap();
    twin.advance(1. / 60.).unwrap();
    assert_eq!(cold.checkpoint(), twin.checkpoint());
    // An overflow body that is not a loaded hostile of this area is refused
    // atomically, exactly like a legacy ambient peer.
    let mut foreign = host;
    let strays = overflow_lives(&mut foreign, 10);
    let area = foreign.state.area.as_ref().unwrap();
    assert!(strays.iter().any(|id| area.actor(*id).is_none()));
    let bad = foreign.checkpoint();
    let (mut target, _) = fixture(None);
    let before = target.checkpoint();
    assert!(target.restore(bad).is_err());
    assert_eq!(target.checkpoint(), before);
}
