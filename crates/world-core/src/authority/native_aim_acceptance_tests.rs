//! Native source/PUP recipient laboratories. Ordinary Maat admission is not
//! asserted for mixed PUP/caster jobs; actual source timers, payment, casts,
//! accuracy, physical resolution and HP/status consumers run unchanged.
use super::*;
use crate::{
    inventory::Bag,
    jobs::{Career, Job},
    limit_break::stars,
    native_recipient_packets::{self as packets, Aim},
    pets::{Recipient, Target},
    practice::{Opponent, Round},
    puppetmaster::{Ability, Action as PetAction},
};

fn progress(job: Job) -> stars::Progress {
    let mut c =
        Career::start_campaign_encounters(job, crate::campaign::Campaign::SanDoria).unwrap();
    c.unlock_first_limit_break().unwrap();
    c.unlock_mountains().unwrap();
    c.unlock_crests().unwrap();
    c.unlock_clouds().unwrap();
    c.award(
        crate::campaign::progression()
            .unwrap()
            .threshold(70)
            .unwrap(),
        crate::job_content::rules_for(c).unwrap(),
    )
    .unwrap();
    let mut p = stars::Progress::default();
    p.adopt(c, true, true).unwrap();
    assert!(p.accept(c, true).unwrap());
    let mut bag = Bag::default();
    assert!(bag.add(stars::trial(job).testimony, 1));
    assert!(p.invite(c, bag));
    assert!(p.admit(&mut c, stars::trial(job).ordinal, &mut bag));
    assert_eq!(bag.count(stars::trial(job).testimony), 0);
    assert!(p.engage());
    p
}
fn laboratory(job: Job) -> Authority {
    let mut h = puppetmaster_actions::fixture(75);
    let actor = stars::maat_actor(job);
    let world = physical_authority_tests::fixture_for_opponent(false, true, actor);
    let area = world.state.area.as_ref().unwrap().clone();
    h.state.pets.arrive();
    h.state.puppetmaster.arrive();
    h.state.puppetmaster_effects.arrive();
    h.state.puppetmaster_triggers.arrive();
    h.state.puppetmaster_feedback.arrive();
    h.state.puppetmaster_circuits.arrive();
    h.state.puppetmaster_damage.arrive();
    h.state.puppetmaster_toolkit.arrive();
    h.state.enmity = Default::default();
    h.state.battle_group = Default::default();
    h.state.battle_magic = Default::default();
    h.state.battle = Default::default();
    h.state.field_magic = Default::default();
    h.state.party_battle = h.state.party_battle.without_poses();
    h.state.area_combat = crate::area_combat::Population::new(&area);
    h.state.area_motion =
        crate::area_motion::Motion::from_population(&area, &h.state.area_combat, None);
    h.state.area = Some(area);
    h.state.npcs = world.state.npcs.clone();
    h.state.collision = world.state.collision.clone();
    h.state.spawn = world.state.spawn;
    h.state.player.position = world.state.player.position;
    h.state.selected_target = Some(actor);
    h.state.auto_attack = None;
    h.state.practice =
        Some(Round::for_career(Opponent::Area(actor), h.state.health.hp, h.state.career).unwrap());
    h.state.puppetmaster_rewards.learn_attachment(2252).unwrap();
    h.state
        .puppetmaster
        .equip_attachment(
            0,
            2252,
            h.state.puppetmaster_rewards.owned_attachments(),
            false,
        )
        .unwrap();
    for _ in 0..600 {
        h.state.puppetmaster.award_skill(0, 75);
    }
    h.state.puppetmaster_effects.adopt();
    h.state.puppetmaster_triggers.adopt();
    h.state.puppetmaster_feedback.adopt();
    h.state.puppetmaster_circuits.adopt();
    h.state.puppetmaster_damage.adopt();
    assert!(h.use_puppetmaster_ability(Ability::Activate).unwrap());
    let (scene, population) = pet_actions::scene(&h.state);
    assert!(h.state.pets.player_mut().place(
        scene,
        population,
        h.state.player.position + Vec3::X * 0.5,
        0.
    ));
    puppetmaster_actions::reconcile(&mut h.state);
    puppetmaster_effects_actions::reconcile(&mut h.state);
    puppetmaster_triggers_actions::reconcile(&mut h.state);
    puppetmaster_feedback_actions::reconcile(&mut h.state).unwrap();
    puppetmaster_circuits_actions::reconcile(&mut h.state).unwrap();
    puppetmaster_damage_actions::reconcile(&mut h.state);
    h
}
fn install_source(h: &mut Authority, job: Job) {
    h.state.stars = progress(job);
    h.state.maat.start(job, h.state.stars.attempts()).unwrap();
}
fn tick_source(h: &mut Authority) {
    h.state.clock.tick();
    pet_actions::prepare_enemy_casts(&mut h.state);
    tick_maat(&mut h.state).unwrap();
    pet_actions::finish_enemy_casts(&mut h.state);
}
fn wait_ranged(h: &mut Authority) {
    for _ in 0..1000 {
        tick_source(h);
        if h.state.maat.ranger_aim().is_some() {
            return;
        }
    }
    panic!("real Maat controller did not pay for a ranged aim");
}
fn finish_aim(h: &mut Authority) {
    for _ in 0..1000 {
        if h.state.maat.ranger_aim().is_none() && h.state.maat.samurai_aim().is_none() {
            return;
        }
        tick_source(h);
    }
    panic!("paid native aim did not complete");
}
fn pet_hurt(h: &Authority) -> Option<u16> {
    h.state
        .battle
        .entries()
        .iter()
        .rev()
        .find_map(|entry| match entry.kind {
            crate::battle::Kind::PetHit {
                pet: Recipient::PlayerPet { .. },
                amount,
                outgoing: false,
                ..
            } => Some(amount),
            _ => None,
        })
}

#[test]
fn puppetmaster_native_ranged_paid_pet_target_survives_hate_change_and_exact_codec_phase() {
    let mut h = laboratory(Job::Ranger);
    install_source(&mut h, Job::Ranger);
    let actor = stars::maat_actor(Job::Ranger);
    h.state
        .pets
        .player_mut()
        .enmity_claim(actor, 1000, 1000)
        .unwrap();
    let hero = h.state.health.hp;
    let before = h.state.maat.ranger_quiver();
    wait_ranged(&mut h);
    assert_eq!(h.state.maat.ranger_quiver(), before - 1);
    let recipient = h.state.pets.player().recipient().unwrap();
    assert_eq!(
        h.state
            .pets
            .cast_recipient(actor, packets::TAG_RANGED_NORMAL),
        Some(recipient)
    );
    for _ in 0..17 {
        tick_source(&mut h);
    }
    let saved_pet = h.state.pets.encode();
    let saved_maat = h.state.maat.encode().unwrap();
    assert!(packets::uses_extended_receipts(h.state.pets));
    h.state.pets = crate::pets::Field::decode(&saved_pet).unwrap();
    h.state.maat = crate::maat::Duel::decode(&saved_maat).unwrap();
    assert_eq!(h.state.pets.encode(), saved_pet);
    assert_eq!(h.state.maat.encode().unwrap(), saved_maat);
    // A newly winning Hero threat cannot redirect the already paid PET aim.
    assert!(h.state.pets.player_mut().set_enmity(actor, 0, 0).unwrap());
    finish_aim(&mut h);
    assert_eq!(h.state.health.hp, hero);
    assert!(pet_hurt(&h).is_some()); // Misses remain real outcomes, never forced hits.
    assert!(h.state.pets.cast_bindings().all(|b| b.caster != actor));
    assert_eq!(h.state.maat.ranger_quiver(), before - 1);
}

#[test]
fn puppetmaster_native_hero_and_legacy_aim_never_acquire_later_pet_hate() {
    for legacy in [false, true] {
        let mut h = laboratory(Job::Ranger);
        install_source(&mut h, Job::Ranger);
        let actor = stars::maat_actor(Job::Ranger);
        wait_ranged(&mut h);
        assert_eq!(
            h.state
                .pets
                .cast_recipient(actor, packets::TAG_RANGED_NORMAL),
            Some(Recipient::Player)
        );
        if legacy {
            assert!(h.state.pets.clear_cast(actor));
        }
        let pet = h.state.pets.player();
        h.state
            .pets
            .player_mut()
            .enmity_claim(actor, 1000, 1000)
            .unwrap();
        finish_aim(&mut h);
        assert_eq!(h.state.pets.player().hp(), pet.hp());
        assert!(h.state.battle.entries().iter().any(|entry| matches!(
            entry.kind,
            crate::battle::Kind::Hit {
                outgoing: false,
                source: crate::battle::Source::Ranged,
                ..
            }
        )));
    }
}

#[test]
fn puppetmaster_native_paid_aim_cancellation_keeps_quiver_and_cannot_fall_back() {
    let mut h = laboratory(Job::Ranger);
    install_source(&mut h, Job::Ranger);
    let actor = stars::maat_actor(Job::Ranger);
    h.state
        .pets
        .player_mut()
        .enmity_claim(actor, 1000, 1000)
        .unwrap();
    wait_ranged(&mut h);
    let quiver = h.state.maat.ranger_quiver();
    let hero = h.state.health.hp;
    // Real recipient departure invalidates its paid aim; no HP result is seeded.
    h.state.pets.player_mut().arrive_local();
    pet_actions::prepare_enemy_casts(&mut h.state);
    assert!(h.state.maat.ranger_aim().is_none());
    assert_eq!(h.state.maat.ranger_quiver(), quiver);
    assert_eq!(h.state.health.hp, hero);
    assert!(h.state.pets.cast_bindings().all(|b| b.caster != actor));
    assert!(h.state.battle.entries().iter().any(|entry| matches!(
        entry.kind,
        crate::battle::Kind::MaatAction(crate::maat::Event::RangedInterrupted { .. })
    )));
}

// Actual finite PET attacks establish the half-HP source trigger. The source
// controller is installed afterwards in the explicitly isolated caster lab;
// no HP, damage result, win or proc is injected.
fn injure_source(h: &mut Authority, job: Job) {
    let actor = stars::maat_actor(job);
    let target = Target::Enemy(actor);
    for _ in 0..3000 {
        if h.state.practice.unwrap().enemy_hp <= stars::trial(job).hp / 2 {
            return;
        }
        if h.state.pets.player().pending().is_none() && h.state.pets.player().recovery() == 0 {
            puppetmaster_actions::begin(&mut h.state, false, PetAction::Melee, target).unwrap();
        }
        // Advance actual PET recovery/channel clocks and the corresponding PUP
        // mirror, then let its normal impact adapter resolve the reserved hit.
        for _ in 0..60 {
            h.state.clock.tick();
            h.state.pets.player_mut().tick();
            puppetmaster_actions::tick(&mut h.state).unwrap();
            puppetmaster_feedback_actions::tick(&mut h.state).unwrap();
            if h.state
                .pets
                .player()
                .pending()
                .is_some_and(|p| p.remaining == 0)
            {
                let source = h.state.pets.player();
                let pending = h.state.pets.player_mut().take_ready_action().unwrap();
                assert!(
                    puppetmaster_actions::impact(&mut h.state, false, source, pending).unwrap()
                );
            }
        }
    }
    panic!("actual PET attacks did not establish the native source injury trigger");
}

#[test]
fn puppetmaster_native_samurai_actual_trigger_pays_tp_and_records_named_special_on_pet() {
    let mut h = laboratory(Job::Samurai);
    injure_source(&mut h, Job::Samurai);
    install_source(&mut h, Job::Samurai);
    let actor = stars::maat_actor(Job::Samurai);
    h.state
        .pets
        .player_mut()
        .enmity_claim(actor, 1000, 1000)
        .unwrap();
    for _ in 0..1000 {
        tick_source(&mut h);
        if h.state.maat.samurai_aim().is_some() {
            break;
        }
    }
    assert_eq!(h.state.maat.samurai_tp(), 2000);
    assert_eq!(
        h.state.maat.samurai_aim(),
        Some((1, crate::maat::SAMURAI_AIM))
    );
    let hero = h.state.health.hp;
    finish_aim(&mut h);
    assert_eq!(h.state.health.hp, hero);
    assert_eq!(h.state.maat.samurai_tp(), 2000);
    assert!(pet_hurt(&h).is_some());
    // A real miss does not manufacture Special memory. Let the remaining
    // finite Meikyo attacks proceed normally until an actual contact occurs.
    for _ in 0..2 {
        if h.state.puppetmaster_effects.player.memory[0].is_some() {
            break;
        }
        for _ in 0..1000 {
            tick_source(&mut h);
            if h.state.maat.samurai_aim().is_some() {
                break;
            }
        }
        assert!(h.state.maat.samurai_aim().is_some());
        finish_aim(&mut h);
    }
    let memory = h.state.puppetmaster_effects.player.memory[0].expect("real paid Samurai contact");
    assert!(
        (Aim::Samurai { strike: 1 }.action()..=Aim::Samurai { strike: 3 }.action())
            .contains(&memory.action)
    );
    assert_eq!(memory.source, Target::Enemy(actor));
    assert_eq!(h.state.health.hp, hero);
}

#[test]
fn puppetmaster_native_primary_melee_technique_uses_actual_special_consumer_and_multiplier_once() {
    let mut h = laboratory(Job::Warrior);
    install_source(&mut h, Job::Warrior);
    let actor = stars::maat_actor(Job::Warrior);
    h.state
        .pets
        .player_mut()
        .enmity_claim(actor, 1000, 1000)
        .unwrap();
    // Initial native PET order is an explicit laboratory input. Follow would
    // walk away from the paid melee geometry while the source winds up.
    assert!(h
        .state
        .pets
        .player_mut()
        .set_order(crate::pets::Order::Stay));
    for _ in 0..1000 {
        tick_source(&mut h);
        if h.state.maat.technique().is_some() {
            break;
        }
    }
    let technique = h.state.maat.technique().expect("actual native telegraph");
    let context = native_incoming_packet_context(&h.state, actor);
    // A missed first windup legitimately consumes its technique and emits no
    // PET hit. Choose a bounded saved stream by running the actual first round
    // on clones, never by seeding a hit, HP, damage or proc. Stop at technique
    // consumption, not at a later ordinary positive contact.
    let mut prepared = h.state.clone();
    let mut selected = false;
    let mut probe = laboratory(Job::Warrior);
    for _ in 0..64 {
        probe.state = prepared.clone();
        probe.area_navigation.clear();
        probe.party_navigation.clear();
        probe.pet_navigation.clear();
        for _ in 0..1200 {
            probe.advance(1. / 60.).unwrap();
            if probe.state.maat.technique().is_none() {
                break;
            }
        }
        if probe.state.maat.technique().is_none()
            && pet_hurt(&probe).is_some_and(|amount| amount > 0)
            && probe.state.puppetmaster_effects.player.memory[0]
                .is_some_and(|m| m.action == packets::technique_action(technique))
        {
            selected = true;
            break;
        }
        prepared.tactical.skills.roll(100);
    }
    assert!(selected, "bounded real first technique contact");
    h.state = prepared;
    // Continue through the real primary combat producer rather than submitting
    // a constructed QueuedNativeHit to the consumer.
    let initial_pet = h.state.pets.player().hp();
    let initial_hero = h.state.health.hp;
    let mut ordinary = h.state.clone();
    assert!(ordinary.maat.consume_technique());
    let mut ordinary_host = laboratory(Job::Warrior);
    ordinary_host.state = ordinary;
    for _ in 0..1200 {
        h.advance(1. / 60.).unwrap();
        ordinary_host.advance(1. / 60.).unwrap();
        if h.state.maat.technique().is_none() {
            break;
        }
    }
    assert!(
        h.state.maat.technique().is_none(),
        "first technique round completed"
    );
    let special = pet_hurt(&h).expect("actual first technique PET packet");
    let normal = pet_hurt(&ordinary_host).expect("matching ordinary physical packet");
    assert!(special > 0 && normal > 0);
    assert_eq!(special, (u32::from(normal) * 160 / 100) as u16);
    assert_eq!(h.state.health.hp, initial_hero);
    assert_eq!(h.state.pets.player().hp(), initial_pet - special);
    let memory =
        h.state.puppetmaster_effects.player.memory[0].expect("Analyzer actual Special memory");
    assert_eq!(memory.action, packets::technique_action(technique));
    assert_eq!(memory.source, Target::Enemy(actor));
    assert_eq!(
        memory.kind,
        crate::puppetmaster_effects::DamageKind::Physical
    );
    assert!(ordinary_host.state.puppetmaster_effects.player.memory[0].is_none());
    assert_eq!(
        context,
        (
            packets::technique_action(technique),
            crate::puppetmaster_effects::AttackKind::Special,
            crate::puppetmaster_damage::DamageFlavor::Unknown,
        )
    );
}

#[test]
fn puppetmaster_native_actual_paid_aim_capacity_fault_cancels_without_refund_or_redirect() {
    let mut h = laboratory(Job::Ranger);
    install_source(&mut h, Job::Ranger);
    for _ in 0..crate::maat::RANGER_SHOT_CYCLE - 1 {
        tick_source(&mut h);
    }
    assert!(h.state.maat.ranger_aim().is_none());
    // Inject only the documented internal ledger-capacity fault, immediately
    // before the genuine producer. No result, event, damage or HP is injected.
    for caster in 1..=crate::pets::CAST_CAPACITY as u32 {
        h.state
            .pets
            .bind_cast(caster, 1, 0, Recipient::Player)
            .unwrap();
    }
    let quiver = h.state.maat.ranger_quiver();
    let hero = h.state.health.hp;
    h.state.clock.tick();
    tick_maat(&mut h.state).unwrap();
    assert!(h.state.maat.ranger_aim().is_none());
    assert_eq!(h.state.maat.ranger_quiver(), quiver - 1);
    assert_eq!(h.state.health.hp, hero);
    assert!(h.state.battle.entries().iter().any(|entry| matches!(
        entry.kind,
        crate::battle::Kind::MaatAction(crate::maat::Event::RangedInterrupted { .. })
    )));
}
