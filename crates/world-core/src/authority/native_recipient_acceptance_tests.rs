//! Bounded actual native event/recipient laboratories. Progression history,
//! learned skill, finite TP, flat geometry and placements are explicit fixture
//! preconditions. Paid native clocks/PCR/status/HP outcomes are never injected.
//! These cases do not certify original terrain, route playthrough or host CAS.
use super::puppetmaster_auxiliary_acceptance_tests as aux;
use super::*;
use crate::{
    area::{Actor, Binding, Definition, Role},
    nation_mission::{
        finale::{self, fountain},
        rank_seven as rank,
    },
    native_recipient_packets as packets,
    party::Member,
    pets::{Recipient, Status, Target},
    puppetmaster::Ability,
    puppetmaster_toolkit::NativeSpell,
    spellbook::Spell,
    weapon_skills::Id,
};
use std::sync::Arc;

fn send(h: &mut Authority, command: Command) -> bool {
    let bytes = Request {
        sequence: h.next_sequence(),
        command,
    }
    .encode()
    .unwrap();
    h.receive(&bytes).unwrap()
}
fn world(h: &mut Authority, scene: u64, ordinal: u16, formation: u32, primary: u32, ids: &[u32]) {
    let actors = ids
        .iter()
        .enumerate()
        .map(|(i, id)| Actor {
            id: *id,
            // These are unique positive analytical area rows. Catalog keys are
            // not always valid client display labels (Reaper's key is30 bytes).
            source_row: (i + 1) as u32,
            name: match *id {
                0x0108b007 => "Darokbok".into(),
                0x0108b008 => "Jagidbod".into(),
                0x0108b009 => "Derakbak".into(),
                0x0108b00a => "Reaper Clan Warmachine".into(),
                0x0108b00b => "Wolf Clan Warmachine".into(),
                0x0108b00c => "Orcish Wyvern".into(),
                _ => crate::enemies::builtin()
                    .unwrap()
                    .actor(*id)
                    .unwrap()
                    .key
                    .clone(),
            },
            home: if *id == primary {
                Vec3::ZERO
            } else {
                Vec3::new(30. + i as f32 * 9., 0., 0.)
            },
            radius: 0.3,
            height: 1.8,
            role: Role::Hostile,
        })
        .collect();
    let area = Arc::new(
        Definition::new_with_spawn(
            Binding {
                scene,
                area_ordinal: ordinal,
                entity_slot: 6720 + u32::from(ordinal),
                entity_source: 31,
                area_source: 41,
            },
            actors,
            Vec3::new(0., 0., 4.),
        )
        .unwrap(),
    );
    h.state.collision = Arc::new(CollisionWorld::new([
        [[-200., 0., -200.], [200., 0., 200.], [200., 0., -200.]],
        [[-200., 0., -200.], [-200., 0., 200.], [200., 0., 200.]],
    ]));
    h.state.npcs = area
        .actors()
        .iter()
        .map(|a| Npc {
            id: a.id,
            name: a.name.clone(),
            position: a.home,
            pages: Vec::new(),
        })
        .collect();
    h.state.player.position = Vec3::new(0., 0., 4.);
    h.state.player.motion = Default::default();
    h.state.practice = None;
    h.state.battle_group = Default::default();
    h.state.battle_magic = Default::default();
    h.state.auto_attack = None;
    h.state.selected_target = Some(primary);
    h.state.selected_hostile_pet = None;
    h.state.pets = Default::default();
    h.state.enmity = Default::default();
    let round = crate::practice::Round::for_career(
        crate::practice::Opponent::Area(primary),
        h.state.health.hp,
        h.state.career,
    )
    .unwrap();
    h.state.practice = Some(round);
    h.state.battle_group = crate::battle_group::Group::begin(
        crate::battle_group::builtin()
            .unwrap()
            .current(formation)
            .unwrap(),
        round,
        h.state.career,
    )
    .unwrap();
    h.state.area_combat = crate::area_combat::Population::new(&area);
    h.state.area_motion =
        crate::area_motion::Motion::from_population(&area, &h.state.area_combat, Some(round));
    h.state.area = Some(area);
    h.state.party_battle.reset_encounter(primary);
    h.state.puppetmaster_feedback.arrive();
    h.state
        .party_abilities
        .adopt(
            h.state.career,
            h.state.party_battle.physical,
            h.state.tactical.abilities,
            true,
        )
        .unwrap();
}
fn activate(h: &mut Authority, position: Vec3) {
    assert!(send(h, Command::UsePuppetmasterAbility(Ability::Activate)));
    let (scene, population) = pet_actions::scene(&h.state);
    assert!(h
        .state
        .pets
        .player_mut()
        .place(scene, population, position, 0.));
    puppetmaster_actions::reconcile(&mut h.state);
    puppetmaster_feedback_actions::reconcile(&mut h.state).unwrap();
    puppetmaster_toolkit_actions::reconcile(&mut h.state).unwrap();
}
fn secret(primary: u32) -> Authority {
    let mut h = aux::base();
    let mut history = [0; rank::RECORD_SIZE];
    history[..4].copy_from_slice(b"R8M1");
    history[4..8].copy_from_slice(&1u32.to_le_bytes());
    history[8..16].copy_from_slice(&rank::identity().to_le_bytes());
    history[16] = 1;
    history[17] = 2;
    history[18] = 3;
    h.state.rank_seven = rank::Progress::decode(&history).unwrap(); // admitted mission-history input
    let ids: Vec<_> = rank::ORCS.into_iter().chain([rank::WYVERN]).collect();
    world(
        &mut h,
        rank::HORLAIS,
        139,
        rank::SECRET_FORMATION,
        primary,
        &ids,
    );
    assert!(h.state.secret_weapon.begin(h.state.rank_seven));
    h.state
        .secret_weapon
        .validate_context(h.state.rank_seven, rank::HORLAIS)
        .unwrap();
    activate(&mut h, Vec3::new(0., 0., 3.));
    h
}
fn fountain() -> Authority {
    let mut h = aux::base();
    let mut previous = [0; rank::RECORD_SIZE];
    previous[..4].copy_from_slice(b"R8M1");
    previous[4..8].copy_from_slice(&1u32.to_le_bytes());
    previous[8..16].copy_from_slice(&rank::identity().to_le_bytes());
    previous[16] = 3; // prior missions are a labelled prerequisite history input
    h.state.rank_seven = rank::Progress::decode(&previous).unwrap();
    h.state.finale.adopt(h.state.rank_seven, true).unwrap();
    assert!(h
        .state
        .finale
        .accept(finale::Mission::ComingOfAge, h.state.rank_seven));
    assert!(h.state.finale.arrive(
        233,
        1,
        &mut h.state.wallet,
        &mut h.state.inventory,
        h.state.storage
    ));
    assert!(h.state.finale.visit(
        233,
        crate::nation_mission::journey::HALVER,
        1,
        &mut h.state.wallet,
        &mut h.state.inventory
    ));
    assert!(h.state.finale.enter_battle(208, finale::FOUNTAIN));
    world(
        &mut h,
        finale::world::QUICKSAND,
        208,
        fountain::FORMATION,
        finale::SEA_MONKS[1],
        &finale::SEA_MONKS,
    );
    assert!(h
        .state
        .fountain
        .begin(h.state.finale, finale::world::QUICKSAND));
    h.state.fountain_available = true;
    h.state
        .fountain
        .validate_context(
            h.state.finale,
            finale::world::QUICKSAND,
            h.state.battle_group,
            h.state.practice,
        )
        .unwrap();
    activate(&mut h, Vec3::new(2., 0., 0.));
    h
}
fn fountain_tick(h: &mut Authority) {
    // Isolated actual native paid controller/receipt clocks. Ordinary enemy AI
    // is excluded, not replaced by injected casts, statuses or recipients.
    h.state.clock.tick();
    pet_actions::prepare_enemy_casts(&mut h.state);
    super::tick_fountain(&mut h.state).unwrap();
    pet_actions::finish_enemy_casts(&mut h.state);
}
fn wait_cast(h: &mut Authority, spell: fountain::Spell) {
    for _ in 0..1600 {
        fountain_tick(h);
        if h.state
            .fountain
            .paid_cast()
            .is_some_and(|(s, _, _)| s == spell)
        {
            return;
        }
    }
    panic!("finite native controller never paid {}", spell.label());
}
fn finish_cast(h: &mut Authority) {
    for _ in 0..240 {
        if h.state.fountain.paid_cast().is_none() {
            return;
        }
        fountain_tick(h);
    }
    assert!(h.state.fountain.paid_cast().is_none());
}
fn hate_pet(h: &mut Authority, source: u32) {
    // Explicit initial enmity state for target competition, not fabricated HP.
    h.state
        .pets
        .player_mut()
        .set_enmity(source, 8_000, 8_000)
        .unwrap();
}

#[test]
fn puppetmaster_native_secret_cone_includes_pet_with_exact_geometry_and_typed_area() {
    let source = rank::ORCS[3];
    let base = secret(source);
    let hero = base.state.health.hp;
    let pet = base.state.pets.player().hp();
    let mut hit = aux::fork(&base);
    native_recipient_actions::secret_cone(&mut hit.state, source).unwrap();
    assert!(hit.state.health.hp < hero && hit.state.pets.player().hp() < pet);
    for position in [
        Vec3::new(0., 0., -3.),
        Vec3::new(7., 0., 2.),
        Vec3::new(0., 3.1, 2.),
        Vec3::new(0., 0., 8.1),
    ] {
        let mut outside = aux::fork(&base);
        outside.state.pets.player_mut().set_position(position, 0.);
        let before = outside.state.pets.player().hp();
        native_recipient_actions::secret_cone(&mut outside.state, source).unwrap();
        assert_eq!(
            outside.state.pets.player().hp(),
            before,
            "outside cone at {position:?}"
        );
    }
    let mut wall = aux::fork(&base);
    wall.state.collision = Arc::new(CollisionWorld::new([
        [[-200., 0., -200.], [200., 0., 200.], [200., 0., -200.]],
        [[-200., 0., -200.], [-200., 0., 200.], [200., 0., 200.]],
        [[-2., 0., 1.], [2., 0., 1.], [2., 4., 1.]],
        [[-2., 0., 1.], [2., 4., 1.], [-2., 4., 1.]],
    ]));
    native_recipient_actions::secret_cone(&mut wall.state, source).unwrap();
    assert_eq!(wall.state.pets.player().hp(), pet);
    let mut blink = aux::fork(&base);
    blink
        .state
        .pets
        .player_mut()
        .apply_benefit(crate::pets::Benefit {
            spell: Some(Spell::Blink),
            remaining: 600,
            pool: 2,
        });
    native_recipient_actions::secret_cone(&mut blink.state, source).unwrap();
    assert!(
        blink.state.pets.player().hp() < pet,
        "area Special must not be silently reclassified as a single melee Blink packet"
    );
}

#[test]
fn puppetmaster_native_secret_eagle_selects_real_pet_hate_then_preserves_miss_rng() {
    let source = rank::ORCS[1];
    let mut base = secret(source);
    hate_pet(&mut base, source);
    assert_eq!(
        pet_actions::defender(&base.state, source)
            .unwrap()
            .recipient(),
        base.state.pets.player().recipient()
    );
    let hero = base.state.health.hp;
    let hp = base.state.pets.player().hp();
    let mut stream = base.state.tactical.skills;
    let mut hit = false;
    let mut miss = false;
    for _ in 0..256 {
        let mut h = aux::fork(&base);
        h.state.tactical.skills = stream;
        native_recipient_actions::secret_ranged_shot(&mut h.state, source).unwrap();
        assert_eq!(h.state.health.hp, hero);
        hit |= h.state.pets.player().hp() < hp;
        miss |= h.state.pets.player().hp() == hp;
        if hit && miss {
            break;
        }
        stream.roll(100);
    }
    assert!(
        hit && miss,
        "actual accuracy must admit hits and misses without forced outcomes"
    );
    let mut out = aux::fork(&base);
    out.state
        .pets
        .player_mut()
        .set_position(Vec3::new(0., 0., 26.), 0.);
    let before = out.state.tactical.skills;
    native_recipient_actions::secret_ranged_shot(&mut out.state, source).unwrap();
    assert_eq!(out.state.pets.player().hp(), hp);
    assert_eq!(out.state.tactical.skills, before);
    let (scene, population) = pet_actions::scene(&base.state);
    base.state
        .enmity
        .set_entry(source, 0, 10_000, 10_000, scene, population)
        .unwrap();
    assert!(pet_actions::defender(&base.state, source).is_none());
    let mut damaged = false;
    for _ in 0..128 {
        let mut h = aux::fork(&base);
        h.state.tactical.skills = stream;
        native_recipient_actions::secret_ranged_shot(&mut h.state, source).unwrap();
        assert_eq!(h.state.pets.player().hp(), hp);
        if h.state.health.hp < hero {
            damaged = true;
            break;
        }
        stream.roll(100);
    }
    assert!(
        damaged,
        "legitimate original Hero target still receives Eagle Eye"
    );
}

#[test]
fn puppetmaster_native_secret_actual_paid_windups_codec_and_no_refund_on_stun() {
    use rank::secret::Event;
    for source in [rank::ORCS[3], rank::ORCS[1]] {
        let mut h = secret(source);
        h.state.player.position = Vec3::new(0., 0., 1.7);
        hate_pet(&mut h, source);
        let mut paid = false;
        // Finite external TP and real admitted H2H contacts. Native HP samples
        // and Eagle threshold arise from actual damage, never a written HP.
        let mut budget = 128_000u32;
        for _ in 0..128 {
            aux::lab_ticks(&mut h, 60);
            let supply = 1000u16.saturating_sub(h.state.tactical.amount());
            budget = budget.checked_sub(u32::from(supply)).unwrap();
            h.state.tactical.weapon_skill_return(supply);
            assert!(send(&mut h, Command::UseWeaponSkill(Id::PupOneInchPunch)));
            assert!(h.state.tactical.amount() < 1000);
            assert!(
                h.state.round_for_actor(source).unwrap().enemy_hp > 0,
                "bounded damage fixture must leave source alive for its actual special"
            );
            h.state.clock.tick();
            super::tick_secret_weapon(&mut h.state).unwrap();
            if h.state.secret_weapon.presentation_frame(source).is_some() {
                paid = true;
                break;
            }
        }
        assert!(paid, "actual contacts never admitted native special");
        let encoded = h.state.secret_weapon.encode().unwrap();
        assert_eq!(
            rank::secret::Secret::decode(&encoded).unwrap(),
            h.state.secret_weapon
        );
        if source == rank::ORCS[3] {
            assert_eq!(h.state.secret_weapon.tp(0), 0);
        }
        let mut interrupted = aux::fork(&h);
        let rounds = interrupted
            .state
            .battle_group
            .rounds(interrupted.state.practice);
        interrupted
            .state
            .battle_group
            .controls
            .prepare_pools(&rounds);
        assert!(interrupted
            .state
            .battle_group
            .controls
            .apply(source, Spell::Stun, 1));
        super::tick_secret_weapon(&mut interrupted.state).unwrap();
        assert!(interrupted
            .state
            .secret_weapon
            .presentation_frame(source)
            .is_none());
        if source == rank::ORCS[3] {
            assert_eq!(interrupted.state.secret_weapon.tp(0), 0);
        }
        let before = h.state.pets.player().hp();
        let windup = if source == rank::ORCS[3] { 120 } else { 30 };
        let mut stream = h.state.tactical.skills;
        let mut observed = false;
        for _ in 0..128 {
            let mut completed = aux::fork(&h);
            completed.state.tactical.skills = stream;
            for _ in 0..windup {
                completed.state.clock.tick();
                super::tick_secret_weapon(&mut completed.state).unwrap();
            }
            let fired = completed.state.battle.entries().iter().any(|entry| {
                matches!(entry.kind,
                crate::battle::Kind::SecretWeapon(Event::Cone(id)) if id==source)
            }) || completed.state.battle.entries().iter().any(|entry| {
                matches!(
                    entry.kind,
                    crate::battle::Kind::SecretWeapon(Event::EagleEyeShot)
                )
            });
            assert!(fired, "actual paid windup must resolve its own named event");
            if completed.state.pets.player().hp() < before {
                observed = true;
                break;
            }
            stream.roll(100);
        }
        assert!(
            observed,
            "actual paid native special must damage the eligible PET"
        );
    }
}

#[test]
fn puppetmaster_native_fountain_paid_pet_center_delivers_statuses_without_hp_damage() {
    let mut h = fountain();
    let source = finale::SEA_MONKS[1];
    hate_pet(&mut h, source);
    h.state.player.position = Vec3::new(14., 0., 0.);
    // Initial missing HP/learned magic are eligibility inputs for the actual
    // paid Cure canceled below, not an asserted native damage outcome.
    h.state.health.hp = h.state.health.hp.saturating_sub(100);
    h.state.practice.as_mut().unwrap().player_hp = h.state.health.hp;
    for _ in 0..225 {
        h.state.puppetmaster.award_skill(2, 75);
    }
    // Active companion and body placements are analytical preconditions.
    h.state
        .career
        .recruit_companion(Member::SanDoriaHealer)
        .unwrap();
    h.state
        .career
        .invite_companion(Member::SanDoriaHealer)
        .unwrap();
    let scene = pet_actions::scene(&h.state).0;
    h.state.party_battle.auxiliary_test_scene(scene);
    let actor = h
        .state
        .party_battle
        .auxiliary_test_actor(Member::SanDoriaHealer);
    actor.placed = true;
    actor.position = Vec3::new(3., 0., 0.);
    let hp = h.state.pets.player().hp();
    let hero = h.state.health.hp;
    let mp = h.state.fountain.mp();
    wait_cast(&mut h, fountain::Spell::Silencega);
    assert_eq!(h.state.fountain.mp(), mp - 32);
    let (_, elapsed, legacy) = h.state.fountain.paid_cast().unwrap();
    assert_eq!((elapsed, legacy), (0, 0));
    let binding = h
        .state
        .pets
        .cast_bindings()
        .find(|row| row.caster == source)
        .unwrap();
    assert_eq!(binding.spell, 359);
    assert_eq!(
        binding.recipient,
        h.state.pets.player().recipient().unwrap()
    );
    assert!(packets::uses_extended_receipts(h.state.pets));
    // Changed hate cannot redirect the paid center.
    let (s, p) = pet_actions::scene(&h.state);
    h.state
        .enmity
        .set_entry(source, 0, 10_000, 10_000, s, p)
        .unwrap();
    for _ in 0..239 {
        fountain_tick(&mut h);
    }
    assert!(puppetmaster_toolkit_actions::begin_spell(
        &mut h.state,
        false,
        NativeSpell::Common(Spell::Cure),
        Target::Friendly(Recipient::Player)
    )
    .unwrap());
    let paid_mp = h.state.pets.player().mp();
    let quote = h.state.puppetmaster_toolkit.player.pending.unwrap();
    assert!(quote.paid_mp > 0);
    h.state.pets.player_mut().tick();
    puppetmaster_actions::tick(&mut h.state).unwrap();
    puppetmaster_feedback_actions::tick(&mut h.state).unwrap();
    puppetmaster_toolkit_actions::tick(&mut h.state).unwrap();
    let paid_recovery = h.state.pets.player().recovery();
    let cadence = h.state.puppetmaster_toolkit.player.cadence;
    finish_cast(&mut h);
    assert_eq!(h.state.pets.player().remaining(Status::Silence), 7200);
    assert!(!h.state.afflictions.silenced(0));
    assert!(h.state.afflictions.silenced(Member::SanDoriaHealer as u8));
    assert_eq!(h.state.pets.player().hp(), hp);
    assert_eq!(h.state.health.hp, hero);
    assert!(!packets::uses_extended_receipts(h.state.pets));
    assert!(h.state.pets.player().pending().is_none());
    assert!(h.state.puppetmaster_toolkit.player.pending.is_none());
    assert_eq!(
        h.state.pets.player().mp(),
        paid_mp,
        "actual Silencega cancellation never refunds paid Cure"
    );
    assert_eq!(h.state.pets.player().recovery(), paid_recovery);
    assert_eq!(h.state.puppetmaster_toolkit.player.cadence, cadence);
    // Real Silence consumer refuses an otherwise eligible learned Cure.
    assert!(!puppetmaster_toolkit_actions::begin_spell(
        &mut h.state,
        false,
        NativeSpell::Common(Spell::Cure),
        Target::Friendly(Recipient::Player)
    )
    .unwrap());
    h.state.enmity.set_entry(source, 0, 0, 0, s, p).unwrap();
    hate_pet(&mut h, source);
    let remaining = h.state.fountain.mp();
    wait_cast(&mut h, fountain::Spell::Paralyga);
    assert_eq!(h.state.fountain.mp(), remaining - 12);
    finish_cast(&mut h);
    assert_eq!(h.state.pets.player().remaining(Status::Paralyze), 10800);
    assert_eq!(h.state.pets.player().hp(), hp);
}

#[test]
fn puppetmaster_native_fountain_replacement_and_source_stun_cancel_paid_cast_without_redirect() {
    for replace in [false, true] {
        let mut h = fountain();
        let source = finale::SEA_MONKS[1];
        hate_pet(&mut h, source);
        wait_cast(&mut h, fountain::Spell::Silencega);
        let mp = h.state.fountain.mp();
        if replace {
            let generation = h.state.pets.player().generation();
            assert!(send(
                &mut h,
                Command::UsePuppetmasterAbility(Ability::Deactivate)
            ));
            pet_actions::prepare_enemy_casts(&mut h.state);
            activate(&mut h, Vec3::new(2., 0., 0.));
            assert!(h.state.pets.player().generation() > generation);
        } else {
            let rounds = h.state.battle_group.rounds(h.state.practice);
            h.state.battle_group.controls.prepare_pools(&rounds);
            assert!(h.state.battle_group.controls.apply(source, Spell::Stun, 1));
            fountain_tick(&mut h);
        }
        assert!(h.state.fountain.paid_cast().is_none());
        assert_eq!(h.state.fountain.mp(), mp);
        assert!(!h.state.afflictions.silenced(0));
        assert!(!packets::uses_extended_receipts(h.state.pets));
        for _ in 0..239 {
            fountain_tick(&mut h);
        }
        assert!(!h.state.afflictions.silenced(0));
    }
}

#[test]
fn puppetmaster_native_fountain_legacy_saved_hero_center_does_not_acquire_new_pet_hate() {
    let mut h = fountain();
    wait_cast(&mut h, fountain::Spell::Silencega);
    // Remove only the newly introduced PCR to model the exact old paid Pair
    // grammar. Original saved target0 is the legitimate Hero, not an aim query.
    h.state.pets.clear_cast(finale::SEA_MONKS[1]);
    h.state
        .pets
        .player_mut()
        .set_position(Vec3::new(15., 0., 4.), 0.);
    hate_pet(&mut h, finale::SEA_MONKS[1]);
    finish_cast(&mut h);
    assert!(h.state.afflictions.silenced(0));
    assert_eq!(h.state.pets.player().remaining(Status::Silence), 0);
}
