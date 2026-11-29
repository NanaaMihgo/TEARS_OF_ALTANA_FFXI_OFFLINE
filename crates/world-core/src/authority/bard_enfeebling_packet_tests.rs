//! Producer-qualified prior Threnody history and actual paid avatar/automaton
//! impacts. These analytical fixtures do not admit Bard/PUP or prove quests,
//! source scroll supply, native presentation or package acceptance.
use super::*;
use crate::{
    bard_catalog::SongId,
    bard_music::{self, Aim, Source},
    jobs::{Career, Job},
    pets::Target,
    puppetmaster::{Ability, Action, Frame, Head},
    puppetmaster_rewards::Component,
    spellbook::Spell,
    summoner::Summon,
    summoner_pacts::Id,
};

fn configured(source: &Authority, available: bool) -> Authority {
    let area = source.state.area.clone().unwrap();
    let (x, z) = (source.state.spawn.x, source.state.spawn.z);
    Authority::new_area(
        CollisionWorld::new([
            [
                [x - 200., 0., z - 200.],
                [x + 200., 0., z + 200.],
                [x + 200., 0., z - 200.],
            ],
            [
                [x - 200., 0., z - 200.],
                [x - 200., 0., z + 200.],
                [x + 200., 0., z + 200.],
            ],
        ]),
        source.state.spawn.xz(),
        area.binding().scene,
        area,
    )
    .unwrap()
    .with_character_storage()
    .unwrap()
    .with_control_content(true)
    .unwrap()
    .with_additional_content(true)
    .unwrap()
    .with_absorption_content(true)
    .unwrap()
    .with_attribute_content(true)
    .unwrap()
    .with_physical_content(true)
    .unwrap()
    .with_clouds_content(true)
    .unwrap()
    .with_royal_content(true)
    .unwrap()
    .with_stars_content(true)
    .unwrap()
    .with_progression_gear_content(true)
    .unwrap()
    .with_combat_family_content(true)
    .unwrap()
    .with_defense_content(true)
    .unwrap()
    .with_ranged_content(true)
    .unwrap()
    .with_party_ability_content(true)
    .unwrap()
    .with_weapon_skill_content(true)
    .unwrap()
    .with_bard_content(true)
    .unwrap()
    .with_bard_hostile_content(true)
    .unwrap()
    .with_bard_enfeebling_content(available)
    .unwrap()
    .with_bard_tempo_content(true)
    .unwrap()
    .with_item_use_content(true)
    .unwrap()
}

fn smn_fixture(available: bool) -> Authority {
    let source = summoner_tests::at_level(40);
    let mut h = configured(&source, available);
    h.restore(source.checkpoint()).unwrap();
    h
}

fn prior_threnody(h: &mut Authority, song: u16) -> crate::bard_music::Key {
    // A naturally eligible prior Bard supplies the finished paid source. The
    // current job, learned spell namespaces and ordinary admission stay intact.
    let mut prior =
        Career::start_campaign_encounters(Job::Bard, crate::campaign::Campaign::SanDoria).unwrap();
    prior
        .award(
            crate::campaign::progression()
                .unwrap()
                .threshold(40)
                .unwrap(),
            crate::job_content::rules_for(prior).unwrap(),
        )
        .unwrap();
    let song = SongId::new(song).unwrap();
    assert!(
        crate::bard_catalog::definition(song).level
            <= crate::bard_knowledge::effective_level(prior)
    );
    let mut cp = h.checkpoint();
    cp.bard_knowledge.adopt();
    assert!(cp.bard_knowledge.learn(song).unwrap());
    cp.bard_runtime.adopt();
    cp.bard_effects.adopt();
    let world = (
        h.state.area.as_ref().unwrap().binding().scene,
        cp.area_identity,
    );
    let target = Target::Enemy(cp.practice.unwrap().opponent.npc_id());
    let key = cp.bard_effects.ensure_key(target, world).unwrap();
    let quote = bard_music::quote(
        song,
        bard_music::Capture {
            main_bard: true,
            level: 40,
            singing: 0,
            instrument_skill: 0,
            instrument: None,
            charisma: 60,
            ranks: [0; 9],
            magic_haste: 0,
            soul_voice: false,
            nightingale: false,
            troubadour: false,
            pianissimo: false,
        },
    )
    .unwrap();
    assert!(cp
        .bard_runtime
        .begin(Source::Player, world, quote, Aim::Hostile(key))
        .unwrap());
    for _ in 0..quote.casting {
        cp.bard_runtime.tick();
    }
    let paid = cp.bard_runtime.take_ready(Source::Player).unwrap().unwrap();
    assert!(cp
        .bard_effects
        .apply_hostile(key, paid.origin, paid.quote, 1)
        .unwrap());
    cp.bard_runtime.ko_or_job_change();
    h.restore(cp.clone()).unwrap();
    key
}

fn paid_pact(h: &mut Authority, id: Id) {
    assert_eq!(avatar_actions::pact_blocker(&h.state, id), None);
    let mp = h.state.magic.mana;
    assert!(avatar_actions::begin_pact(&mut h.state, id).unwrap());
    let paid = h.state.summoner.payment().unwrap();
    assert_eq!(h.state.magic.mana, mp - paid.paid_mp);
    let ticks = h.state.pets.player().pending().unwrap().remaining;
    for _ in 0..ticks / 2 {
        h.state.clock.tick();
        h.state.pets.player_mut().tick();
    }
    // Continue the actual already-paid independent PET channel, including the
    // retained Threnody life. No synthetic pending or payment is constructed.
    let mut continued = configured(h, true);
    continued.restore(h.checkpoint()).unwrap();
    for host in [&mut *h, &mut continued] {
        for _ in ticks / 2..ticks {
            host.state.clock.tick();
            host.state.pets.player_mut().tick();
        }
        let pending = host.state.pets.player_mut().take_ready_action().unwrap();
        let pet = host.state.pets.player();
        assert!(avatar_actions::impact(&mut host.state, false, pet, pending).unwrap());
        assert!(host.state.summoner.payment().is_none());
    }
    assert_eq!(h.checkpoint(), continued.checkpoint());
}

#[test]
fn bard_enfeebling_paid_shiva_sleepga_matches_dark_not_avatar_ice_and_continues() {
    let mut h = smn_fixture(true);
    summoner_tests::summon(&mut h, Summon::Shiva);
    let enemy = h.state.practice.unwrap().opponent.npc_id();
    h.state.battle_group.controls.hurt(enemy, true, false);
    let key = prior_threnody(&mut h, 461);
    let target = Target::Enemy(enemy);
    let d = *Id(611).definition();
    let power = bard_enfeebling_actions::element_bonus(
        &h.state,
        target,
        crate::bard_catalog::Element::Dark,
    );
    assert!(power > 0);
    assert_eq!(
        bard_enfeebling_actions::element_bonus(&h.state, target, crate::bard_catalog::Element::Ice),
        0
    );
    let pet = h.state.pets.player();
    let old = crate::campaign_magic::elemental_resistance_adjustment(enemy, Spell::Blizzard)
        - crate::summoner::pet_magic_accuracy(
            h.state.career,
            crate::summoner::earned_merits(h.state.career, h.state.summoner_rewards.merits()),
        ) as i16;
    let now = h.state.clock.ticks();
    let delta = (0..4096u64)
        .find(|delta| {
            let tick = now + delta + u64::from(d.windup);
            let tier = |bonus| {
                crate::campaign_magic::resistance_divisor_with_adjustment(
                    tick,
                    Spell::Blizzard,
                    enemy,
                    pet.level(),
                    crate::melee_skills::foe_level(h.state.practice.unwrap()),
                    old + bonus,
                )
            };
            tier(power) > 0 && (tier(0) == 0 || tier(power) < tier(0))
        })
        .expect("bounded existing roll stream exposes Dark weakening");
    for _ in 0..delta {
        h.state.clock.tick();
    }
    let expected = crate::campaign_magic::resistance_divisor_with_adjustment(
        h.state.clock.ticks() + u64::from(d.windup),
        Spell::Blizzard,
        enemy,
        pet.level(),
        crate::melee_skills::foe_level(h.state.practice.unwrap()),
        old + power,
    );
    let checkpoint = h.checkpoint();
    let mut resumed = configured(&h, true);
    resumed.restore(checkpoint.clone()).unwrap();
    let mut absent = configured(&h, false);
    assert!(
        absent.restore(checkpoint.clone()).is_err(),
        "retained Threnody requires its exact consumer"
    );
    paid_pact(&mut h, Id(611));
    paid_pact(&mut resumed, Id(611));
    assert_eq!(h.checkpoint(), resumed.checkpoint());
    assert_eq!(
        h.state
            .mixed
            .control
            .buff_for(&h.state.battle_group.controls, enemy, Spell::Sleep)
            .remaining,
        (d.duration / u32::from(expected)) as u16
    );
    h.state.bard_effects.retire(key);
    assert_eq!(
        bard_enfeebling_actions::element_bonus(
            &h.state,
            target,
            crate::bard_catalog::Element::Dark
        ),
        0
    );
}

fn pup_fixture() -> Authority {
    let source = bard_actions::tests::hostile_fixture(40, true, true, true);
    let mut cp = source.checkpoint();
    let mut career =
        Career::start_campaign_encounters(Job::Puppetmaster, crate::campaign::Campaign::SanDoria)
            .unwrap();
    career
        .award(
            crate::campaign::progression()
                .unwrap()
                .threshold(40)
                .unwrap(),
            crate::job_content::rules_for(career).unwrap(),
        )
        .unwrap();
    career.restore_party(cp.career.saved_party()).unwrap();
    cp.career = career;
    cp.inventory = crate::inventory::Bag::default();
    {
        let cp = cp.data_mut();
        cp.inventory.enable_loadout(career, cp.journey).unwrap();
    }
    cp.health.hp = crate::resources::caps(career).hp;
    cp.magic.mana = crate::resources::caps(career).mp;
    cp.tactical = crate::tactical::Tactical::start(career).unwrap();
    cp.tactical.adopt_melee(career, [0; 4]).unwrap();
    cp.tactical.abilities.adopt(career, true).unwrap();
    cp.party_battle.reconcile_level(career);
    cp.puppetmaster_effects.adopt();
    cp.puppetmaster_triggers.adopt();
    cp.puppetmaster_feedback.adopt();
    for component in [Component::Starter, Component::StormwakerKit] {
        cp.puppetmaster_rewards
            .acquire_component(component)
            .unwrap();
    }
    let mut h = configured(&source, true);
    h.restore(cp.clone()).unwrap();
    // The Bard field baseline has not pulled an enemy. Admit the real loaded
    // hostile with the typed PUP career, then accept a frame to synchronize
    // its population/motion and encounter context before any PET bindings.
    let enemy = h
        .state
        .area
        .as_ref()
        .unwrap()
        .actors()
        .iter()
        .find(|actor| actor.role == crate::area::Role::Hostile)
        .unwrap()
        .id;
    assert!(h.state.practice.is_none());
    h.state.selected_target = Some(enemy);
    h.start_encounter(crate::practice::Opponent::Area(enemy))
        .unwrap();
    h.advance(1. / 60.).unwrap();
    assert!(h.state.practice.is_some_and(|round| {
        round.active() && round.opponent == crate::practice::Opponent::Area(enemy)
    }));
    let animator = crate::inventory::Item::decode(17859).unwrap();
    assert!(h.state.inventory.add(animator, 1));
    assert!(h.state.inventory.equip_slot(
        crate::loadout::Slot::Range,
        Some(animator),
        h.state.career
    ));
    assert!(h
        .configure_puppetmaster(Head::Stormwaker, Frame::Stormwaker)
        .unwrap());
    assert!(h.use_puppetmaster_ability(Ability::Activate).unwrap());
    let (scene, population) = pet_actions::scene(&h.state);
    assert!(h
        .state
        .pets
        .player_mut()
        .place(scene, population, Vec3::X, 0.));
    puppetmaster_actions::reconcile(&mut h.state);
    puppetmaster_effects_actions::reconcile(&mut h.state);
    puppetmaster_triggers_actions::reconcile(&mut h.state);
    puppetmaster_feedback_actions::reconcile(&mut h.state).unwrap();
    h.state.selected_target = Some(h.state.practice.unwrap().opponent.npc_id());
    assert!(h.use_puppetmaster_ability(Ability::Deploy).unwrap());
    h
}

fn paid_fire(h: &mut Authority, target: Target) -> u16 {
    let before = h.state.practice.unwrap().enemy_hp;
    let mp = h.state.pets.player().mp();
    puppetmaster_actions::begin(&mut h.state, false, Action::Fire, target).unwrap();
    let paid = h
        .state
        .pets
        .player()
        .pending()
        .expect("real paid automaton Fire");
    assert_eq!(h.state.pets.player().mp(), mp - paid.paid_mp);
    for _ in 0..paid.remaining {
        h.state.clock.tick();
        h.state.pets.player_mut().tick();
        puppetmaster_actions::tick(&mut h.state).unwrap();
        puppetmaster_feedback_actions::tick(&mut h.state).unwrap();
    }
    let pending = h.state.pets.player_mut().take_ready_action().unwrap();
    let pet = h.state.pets.player();
    assert!(puppetmaster_actions::impact(&mut h.state, false, pet, pending).unwrap());
    assert!(h.state.puppetmaster.player.pending.is_none());
    before - h.state.practice.unwrap().enemy_hp
}

#[test]
fn bard_enfeebling_actual_paid_pup_fire_packet_improves_only_matching_live_element() {
    let mut h = pup_fixture();
    let target = Target::Enemy(h.state.practice.unwrap().opponent.npc_id());
    let key = prior_threnody(&mut h, 454);
    let bonus = bard_enfeebling_actions::threshold_bonus(&h.state, target, Spell::Fire);
    assert!(bonus > 0);
    let with =
        puppetmaster_feedback_actions::spell_adjustment(&h.state, false, Spell::Fire, target);
    let mut baseline = h.state.clone();
    baseline.bard_effects.retire(key);
    let without =
        puppetmaster_feedback_actions::spell_adjustment(&baseline, false, Spell::Fire, target);
    assert_eq!(
        with - without,
        bonus,
        "shared feedback adds the bonus exactly once"
    );
    assert_eq!(
        puppetmaster_feedback_actions::spell_adjustment(&h.state, false, Spell::Blizzard, target),
        puppetmaster_feedback_actions::spell_adjustment(&baseline, false, Spell::Blizzard, target)
    );
    let Target::Enemy(enemy) = target else {
        unreachable!()
    };
    let p = h.state.pets.player();
    let level = crate::melee_skills::foe_level(h.state.practice.unwrap());
    let now = h.state.clock.ticks();
    let delta = (0..4096u64)
        .find(|delta| {
            let tick = now + delta + u64::from(Action::Fire.windup());
            let tier = |adjustment| {
                crate::campaign_magic::resistance_divisor_with_adjustment(
                    tick,
                    Spell::Fire,
                    enemy,
                    p.level(),
                    level,
                    adjustment,
                )
            };
            tier(with) > 0 && (tier(without) == 0 || tier(with) < tier(without))
        })
        .expect("bounded existing stream exposes Fire weakening");
    for _ in 0..delta {
        h.state.clock.tick();
    }
    let mut ordinary = configured(&h, true);
    let mut cp = h.checkpoint();
    cp.bard_effects.retire(key);
    ordinary.restore(cp.clone()).unwrap();
    let mut resumed = configured(&h, true);
    resumed.restore(h.checkpoint()).unwrap();
    let damage = paid_fire(&mut h, target);
    assert!(damage > paid_fire(&mut ordinary, target));
    assert_eq!(damage, paid_fire(&mut resumed, target));
    assert_eq!(h.checkpoint(), resumed.checkpoint());
    assert!(h.state.battle.entries().iter().any(|e| matches!(e.kind, crate::battle::Kind::PetHit { target: t, outgoing: true, amount, .. } if t == target && amount == damage)));
    h.state.bard_effects.retire(key);
    assert_eq!(
        bard_enfeebling_actions::threshold_bonus(&h.state, target, Spell::Fire),
        0
    );
}
