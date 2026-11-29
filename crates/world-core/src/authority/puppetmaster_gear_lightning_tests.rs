//! Isolated native caster/receiver laboratories. These are actual paid channels
//! and HP packets, not ordinary PUP entry into a BLM Maat trial. Eligibility,
//! owned gear, placement and the initial clock are explicit analytical inputs.
use super::*;
use crate::{
    inventory::Item,
    jobs::{Career, Job},
    loadout::Slot,
    pets::{Owner, Recipient, Target},
    puppetmaster::{self as pup, Frame, Head},
    puppetmaster_toolkit::NativeSpell,
    spellbook::Spell,
};
fn send(h: &mut Authority, command: Command) -> bool {
    let b = Request {
        sequence: h.next_sequence(),
        command,
    }
    .encode()
    .unwrap();
    h.receive(&b).unwrap()
}
fn receiver() -> Authority {
    let mut h = puppetmaster_auxiliary_acceptance_tests::base();
    h.state.puppetmaster_gear_effects_available = true;
    assert!(send(&mut h, Command::AdoptPuppetmasterGearEffects));
    assert!(h.state.inventory.add(Item::PuppetryBabouches, 1));
    assert!(send(
        &mut h,
        Command::EquipSlot {
            slot: Slot::Feet,
            item: Some(Item::PuppetryBabouches)
        }
    ));
    h.state.health.hp = h.state.resource_caps().hp;
    h
}
fn native_world(h: &mut Authority, owner: u32) {
    let world = physical_authority_tests::fixture_for_opponent(false, true, owner);
    h.state.area = world.state.area.clone();
    h.state.npcs = world.state.npcs.clone();
    h.state.collision = world.state.collision.clone();
    h.state.spawn = world.state.spawn;
    h.state.player.position = world.state.player.position;
    h.state.area_combat = crate::area_combat::Population::new(h.state.area.as_ref().unwrap());
    h.state.area_motion = crate::area_motion::Motion::from_population(
        h.state.area.as_ref().unwrap(),
        &h.state.area_combat,
        None,
    );
    h.state.practice = Some(
        crate::practice::Round::for_career(
            crate::practice::Opponent::Area(owner),
            h.state.health.hp,
            h.state.career,
        )
        .unwrap(),
    );
    h.state.battle_group = Default::default();
    h.state.battle_magic = Default::default();
    h.state.enmity = Default::default();
    h.state.selected_target = Some(owner);
    h.state.party_battle = h.state.party_battle.without_poses();
}
fn legacy_caster() -> Authority {
    let mut h = receiver();
    let job = Job::BlackMage;
    let mut caster =
        Career::start_campaign_encounters(job, crate::campaign::Campaign::SanDoria).unwrap();
    caster.unlock_first_limit_break().unwrap();
    caster.unlock_mountains().unwrap();
    caster.unlock_crests().unwrap();
    caster.unlock_clouds().unwrap();
    caster
        .award(
            crate::campaign::progression()
                .unwrap()
                .threshold(70)
                .unwrap(),
            crate::job_content::rules_for(caster).unwrap(),
        )
        .unwrap();
    let mut stars = crate::limit_break::stars::Progress::default();
    stars.adopt(caster, true, true).unwrap();
    assert!(stars.accept(caster, true).unwrap());
    let mut bag = crate::inventory::Bag::default();
    let trial = crate::limit_break::stars::trial(job);
    assert!(bag.add(trial.testimony, 1));
    assert!(stars.invite(caster, bag));
    assert!(stars.admit(&mut caster, trial.ordinal, &mut bag));
    assert_eq!(bag.count(trial.testimony), 0);
    assert!(stars.engage());
    h.state.stars = stars;
    h.state.maat.start(job, stars.attempts()).unwrap();
    native_world(&mut h, crate::limit_break::stars::maat_actor(job));
    h
}
fn run_thunder(h: &mut Authority) -> (u64, u16) {
    let near = h.state.player.position;
    let mut paid = false;
    for _ in 0..10000 {
        // Real earlier rotation casts pay normally. Their analytical out-of-range
        // receiver avoids consuming this focused Thunder HP budget.
        h.state.player.position = if h
            .state
            .maat
            .casting()
            .is_some_and(|c| c.spell != Spell::ThunderIII)
        {
            near + Vec3::X * 100.
        } else {
            near
        };
        let previous = h.state.maat.casting();
        let mp = h.state.maat.mp();
        let hp = h.state.health.hp;
        let before = h.state.battle.entries().len();
        h.state.clock.tick();
        tick_maat(&mut h.state).unwrap();
        if previous.is_none()
            && h.state
                .maat
                .casting()
                .is_some_and(|c| c.spell == Spell::ThunderIII)
        {
            assert_eq!(mp - h.state.maat.mp(), Spell::ThunderIII.definition().mp);
            paid = true;
        }
        let impact = h.state.battle.entries().iter().skip(before).any(|e| {
            matches!(
                e.kind,
                crate::battle::Kind::MaatAction(crate::maat::Event::Impact(Spell::ThunderIII))
            )
        });
        if impact {
            assert!(paid);
            assert!(h.state.health.hp > 0);
            let actual = hp - h.state.health.hp;
            assert!(h.state.battle.entries().iter().any(|e|matches!(e.kind,crate::battle::Kind::Hit {outgoing:false,amount,source:crate::battle::Source::Real(Spell::ThunderIII),..} if amount==actual)));
            return (h.state.clock.ticks(), actual);
        }
    }
    panic!("native paid ThunderIII did not impact")
}
#[test]
fn puppetmaster_gear_effects_native_paid_thunder_resists_only_lightning_before_actual_hp() {
    let base = legacy_caster();
    let mut witnessed = false;
    for offset in 0..100 {
        let mut with = puppetmaster_auxiliary_acceptance_tests::fork(&base);
        for _ in 0..offset {
            with.state.clock.tick();
        }
        let mut without = puppetmaster_auxiliary_acceptance_tests::fork(&with);
        assert!(send(
            &mut without,
            Command::EquipSlot {
                slot: Slot::Feet,
                item: None
            }
        ));
        let (tick, protected) = run_thunder(&mut with);
        let (other, raw) = run_thunder(&mut without);
        assert_eq!(tick, other);
        assert_eq!(with.state.maat.mp(), without.state.maat.mp());
        assert!(raw > 0);
        assert_eq!(with.state.player_elemental_resistance(Spell::FireIII), 0);
        if protected < raw {
            assert_eq!(protected, raw / 2);
            witnessed = true;
            break;
        }
    }
    assert!(
        witnessed,
        "finite actual-clock matrix must witness a native half-tier"
    );
}
fn hostile_thunder(h: &mut Authority) {
    let owner = crate::nation_mission::finale::COMMANDERS[0];
    native_world(h, owner);
    let level = crate::melee_skills::foe_level(h.state.practice.unwrap());
    let (scene, pop) = pet_actions::scene(&h.state);
    let mut config = pup::State::default();
    config
        .configure(Head::Spiritreaver, Frame::Stormwaker, 63, 15, false)
        .unwrap();
    let caps = puppetmaster_effects_actions::configured_caps(config, level, true);
    let mut a = crate::pets::Admission::called(
        Owner::Hostile(owner),
        pup::profile(Head::Spiritreaver, Frame::Stormwaker),
        level,
        scene,
        pop,
    )
    .unwrap();
    a.hp = caps.hp;
    a.mp = caps.mp;
    assert!(h.state.pets.hostile_mut().admit(a).unwrap());
    assert!(h.state.pets.hostile_mut().place(
        scene,
        pop,
        h.state.player.position + Vec3::X * 1.5,
        0.
    ));
    puppetmaster_actions::reconcile(&mut h.state);
    puppetmaster_feedback_actions::reconcile(&mut h.state).unwrap();
    puppetmaster_toolkit_actions::reconcile(&mut h.state).unwrap();
}
#[test]
fn puppetmaster_gear_effects_paid_pet_thunder_has_one_accuracy_resistance_and_no_native_second_half(
) {
    let mut base = receiver();
    hostile_thunder(&mut base);
    let mut witnessed = false;
    for offset in 0..100 {
        let mut h = puppetmaster_auxiliary_acceptance_tests::fork(&base);
        for _ in 0..offset {
            h.state.clock.tick();
        }
        let before = h.state.pets.hostile().mp();
        assert!(puppetmaster_toolkit_actions::begin_spell(
            &mut h.state,
            true,
            NativeSpell::Common(Spell::Thunder),
            Target::Friendly(Recipient::Player)
        )
        .unwrap());
        assert_eq!(before - h.state.pets.hostile().mp(), 37);
        let ticks = h.state.pets.hostile().pending().unwrap().remaining;
        for _ in 0..ticks {
            h.state.clock.tick();
            h.state.pets.hostile_mut().tick();
            puppetmaster_actions::tick(&mut h.state).unwrap();
            puppetmaster_feedback_actions::tick(&mut h.state).unwrap();
            puppetmaster_toolkit_actions::tick(&mut h.state).unwrap();
        }
        let target = Target::Friendly(Recipient::Player);
        assert_eq!(
            puppetmaster_feedback_actions::target_threshold_adjustment(
                &h.state,
                target,
                Spell::Thunder
            ),
            -10
        );
        let source = h.state.pets.hostile();
        let native = h.state.pets.hostile_mut().take_ready_action().unwrap();
        let hp = h.state.health.hp;
        assert!(puppetmaster_actions::impact(&mut h.state, true, source, native).unwrap());
        let damage = hp - h.state.health.hp;
        if damage > 0
            && h.state
                .legacy_gear_elemental_damage(0, Spell::Thunder, damage)
                < damage
        {
            // The actual full-accuracy result stays intact at a clock where
            // mistakenly applying the legacy receiver adapter would halve it.
            let adjustment = puppetmaster_toolkit_actions::adjustment(
                &h.state,
                true,
                NativeSpell::Common(Spell::Thunder),
                target,
            );
            let divisor = crate::campaign_magic::resistance_divisor_with_adjustment(
                h.state.clock.ticks(),
                Spell::Thunder,
                0,
                source.level(),
                crate::melee_skills::career_level(h.state.career),
                adjustment,
            );
            assert!(divisor > 0);
            let skill = pup::skill_caps(Head::Spiritreaver, Frame::Stormwaker, source.level())[2];
            let raw = crate::campaign_magic::entry(Spell::Thunder).potency
                + skill / 3
                + (puppetmaster_toolkit_actions::int_difference(&h.state, true, target).max(0) / 2)
                    as u16;
            let expected = raw / u16::from(divisor);
            assert_eq!(damage, expected);
            assert_eq!(before - h.state.pets.hostile().mp(), 37);
            witnessed = true;
            break;
        }
    }
    assert!(witnessed);
}
