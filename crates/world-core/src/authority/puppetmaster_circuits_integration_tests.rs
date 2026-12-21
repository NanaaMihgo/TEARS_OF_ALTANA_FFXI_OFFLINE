//! Independent actual paid circuit, status, resource and compatibility evidence.
//! These private fixtures do not admit PUP through the ordinary job surface.
use super::*;
use super::{
    puppetmaster_actions as old, puppetmaster_circuits_actions as circuits,
    puppetmaster_feedback_actions as feedback,
};
use crate::{
    pets::{Admission, Owner, Target},
    puppetmaster::{Ability, Action, Frame, Head},
    puppetmaster_circuits::Clock,
    puppetmaster_feedback::WsToken,
    puppetmaster_rewards::Component,
    weapon_skills::Id,
};

fn fixture(level: u8, frame: Frame, attachments: &[u16]) -> Authority {
    // The legacy private job-switch helper roundtrips the frozen Career base,
    // whose separate party record must be restored alongside roster EXP.
    let party = summoner_tests::at_level(level).state.career.saved_party();
    let mut h = old::fixture(level);
    h.state.career.restore_party(party).unwrap();
    h.state
        .party_battle
        .validate(h.state.career, h.state.practice)
        .unwrap();
    h.state.puppetmaster_effects.adopt();
    h.state.puppetmaster_triggers.adopt();
    h.state.puppetmaster_feedback.adopt();
    h.state.puppetmaster_circuits.adopt();
    for component in [
        Component::ValoredgeKit,
        Component::SharpshotKit,
        Component::StormwakerKit,
    ] {
        h.state
            .puppetmaster_rewards
            .acquire_component(component)
            .unwrap();
    }
    let head = match frame {
        Frame::Harlequin => Head::Harlequin,
        Frame::Valoredge => Head::Valoredge,
        Frame::Sharpshot => Head::Sharpshot,
        Frame::Stormwaker => Head::Stormwaker,
    };
    assert!(h.configure_puppetmaster(head, frame).unwrap() || frame == Frame::Harlequin);
    for (slot, &id) in attachments.iter().enumerate() {
        h.state.puppetmaster_rewards.learn_attachment(id).unwrap();
        assert!(h.equip_puppetmaster_attachment(slot as u8, id).unwrap());
    }
    assert!(h.use_puppetmaster_ability(Ability::Activate).unwrap());
    let enemy = h.state.practice.unwrap().opponent.npc_id();
    let target = Target::Enemy(enemy);
    let position = pet_actions::target_position(&h.state, target).unwrap() + Vec3::X;
    let (scene, population) = pet_actions::scene(&h.state);
    assert!(h
        .state
        .pets
        .player_mut()
        .place(scene, population, position, 0.));
    old::reconcile(&mut h.state);
    puppetmaster_effects_actions::reconcile(&mut h.state);
    puppetmaster_triggers_actions::reconcile(&mut h.state);
    feedback::reconcile(&mut h.state).unwrap();
    circuits::reconcile(&mut h.state).unwrap();
    h.state.selected_target = Some(enemy);
    assert!(h.use_puppetmaster_ability(Ability::Deploy).unwrap());
    feedback::reconcile(&mut h.state).unwrap();
    circuits::reconcile(&mut h.state).unwrap();
    h
}
fn target(h: &Authority) -> Target {
    h.state.pets.player().target().unwrap()
}
fn finish(h: &mut Authority) {
    finish_as(h, false);
}
fn finish_as(h: &mut Authority, hostile: bool) {
    let remaining = old::pet(&h.state, hostile)
        .pending()
        .expect("actual paid channel")
        .remaining;
    elapse(h, remaining);
    let paid = old::pet_mut(&mut h.state, hostile)
        .take_ready_action()
        .unwrap();
    let pet = old::pet(&h.state, hostile);
    assert!(old::impact(&mut h.state, hostile, pet, paid).unwrap());
}
fn elapse(h: &mut Authority, ticks: u16) {
    for _ in 0..ticks {
        h.state.clock.tick();
        h.state.pets.player_mut().tick();
        h.state.pets.hostile_mut().tick();
        old::tick(&mut h.state).unwrap();
        feedback::tick(&mut h.state).unwrap();
        circuits::tick(&mut h.state).unwrap();
    }
}
fn native_fixture(frame: Frame, target_profile: u16, attachments: &[u16]) -> (Authority, Target) {
    let result = native_fixture_for_owner(
        frame,
        target_profile,
        attachments,
        crate::nation_mission::finale::COMMANDERS[0],
    );
    assert!(crate::melee_skills::foe_level(result.0.state.practice.unwrap()) >= 70);
    result
}
fn native_fixture_for_owner(
    frame: Frame,
    target_profile: u16,
    attachments: &[u16],
    owner: u32,
) -> (Authority, Target) {
    use crate::jobs::{ChangeContext, Job};
    let mut h = fixture(75, frame, attachments);
    let context = ChangeContext {
        at_job_change_location: true,
        alive: true,
        ..Default::default()
    };
    let rules = crate::job_content::rules_for(h.state.career).unwrap();
    assert!(h
        .state
        .career
        .change_main(Job::Monk, context, rules)
        .unwrap());
    let xp = crate::campaign::progression()
        .unwrap()
        .threshold(37)
        .unwrap()
        .saturating_sub(h.state.career.xp_of(Job::Monk));
    h.state.career.award(xp, rules).unwrap();
    assert!(h
        .state
        .career
        .change_main(Job::Puppetmaster, context, rules)
        .unwrap());
    if !h.state.career.support().ready() {
        assert!(h.state.career.accept_elder_memories().unwrap());
        let mut bag = crate::inventory::Bag::default();
        for item in crate::support_job::ITEMS {
            assert!(bag.add(item, 1));
            assert_eq!(h.state.career.trade_elder_memories(&mut bag), Some(item));
        }
        assert!(h.state.career.observe_support_zone());
    }
    assert!(h
        .state
        .career
        .select_support(Some(Job::Monk), context)
        .unwrap());
    assert_eq!(
        h.state.career.support_level_for_selected(rules).unwrap(),
        Some((Job::Monk, 37))
    );
    h.state
        .weapon_skills
        .adopt(
            h.state.career,
            h.state.party_battle.physical,
            h.state.tactical.skills,
            true,
        )
        .unwrap();
    for _ in 0..16384 {
        if h.state
            .tactical
            .skills
            .effective(h.state.career, Id::RagingFists.family())
            >= Id::RagingFists.required_skill()
        {
            break;
        }
        h.state
            .tactical
            .skills
            .train(h.state.career, Id::RagingFists.family(), 75);
    }
    assert!(
        h.state
            .tactical
            .skills
            .effective(h.state.career, Id::RagingFists.family())
            >= 125
    );
    // The Dark-cast recipient must survive both real opening WSs and their
    // chain. Valoredge needs only the legitimately trained150 skill for
    // Cannibal Blade; maxing it at325 unnecessarily overpowers this fixture.
    let trained = if frame == Frame::Valoredge { 150 } else { 400 };
    for _ in 0..trained {
        h.state.puppetmaster.award_skill(0, 75);
        h.state.puppetmaster.award_skill(2, 75);
    }
    h.state.health.hp = h.state.resource_caps().hp;
    sync_player_hp(&mut h.state);
    // Reuse the existing native high-level owner fixture rather than attach a
    // level75 PET to the starter rabbit. The recipient inherits its real
    // owner's catalog level, as required by native PET lifecycle validation.
    let owner_world = physical_authority_tests::fixture_for_opponent(false, true, owner);
    let area = owner_world.state.area.as_ref().unwrap().clone();
    h.state.pets.arrive();
    h.state.puppetmaster.arrive();
    h.state.puppetmaster_effects.arrive();
    h.state.puppetmaster_triggers.arrive();
    h.state.puppetmaster_feedback.arrive();
    h.state.puppetmaster_circuits.arrive();
    h.state.practice = None;
    h.state.battle_group = Default::default();
    h.state.battle_magic = Default::default();
    h.state.enmity = Default::default();
    h.state.party_battle = h.state.party_battle.without_poses();
    h.state.area_combat = crate::area_combat::Population::new(&area);
    h.state.area_motion =
        crate::area_motion::Motion::from_population(&area, &h.state.area_combat, None);
    h.state.area = Some(area);
    h.state.npcs = owner_world.state.npcs.clone();
    h.state.collision = owner_world.state.collision.clone();
    h.state.spawn = owner_world.state.spawn;
    h.state.player.position = owner_world.state.player.position;
    assert!(h.state.npcs.iter().any(|npc| npc.id == owner));
    h.state.selected_target = Some(owner);
    h.start_encounter(crate::practice::Opponent::Area(owner))
        .unwrap();
    let source = h.state.practice.unwrap();
    assert_eq!(
        source.enemy_reference(),
        Some(
            crate::enemies::builtin()
                .unwrap()
                .actor(owner)
                .unwrap()
                .reference
        )
    );
    let level = crate::melee_skills::foe_level(source);
    let (scene, population) = pet_actions::scene(&h.state);
    h.state
        .pets
        .hostile_mut()
        .admit(
            Admission::called(
                Owner::Hostile(owner),
                target_profile,
                level,
                scene,
                population,
            )
            .unwrap(),
        )
        .unwrap();
    h.state.player.position = Vec3::ZERO;
    assert!(h
        .state
        .pets
        .hostile_mut()
        .place(scene, population, Vec3::X * 1.5, 0.));
    assert!(h
        .state
        .pets
        .player_mut()
        .place(scene, population, Vec3::X * 0.5, 0.));
    old::reconcile(&mut h.state);
    puppetmaster_effects_actions::reconcile(&mut h.state);
    puppetmaster_triggers_actions::reconcile(&mut h.state);
    feedback::reconcile(&mut h.state).unwrap();
    circuits::reconcile(&mut h.state).unwrap();
    pet_actions::settle_lifecycle(&mut h.state).unwrap();
    assert!(h.state.pets.hostile().alive());
    assert_eq!(h.state.pets.hostile().level(), level);
    let target = Target::Friendly(h.state.pets.hostile().recipient().unwrap());
    let crate::pets::Recipient::HostilePet { owner, generation } =
        h.state.pets.hostile().recipient().unwrap()
    else {
        panic!()
    };
    h.state.selected_hostile_pet = Some((owner, generation));
    h.state.selected_target = None;
    (h, target)
}

fn begin_timed(h: &mut Authority, action: u16, target: Target) {
    assert!(circuits::begin_timed(&mut h.state, false, action, target).unwrap());
    let q = h
        .state
        .pets
        .player()
        .pending()
        .expect("actual timed PET channel");
    assert_eq!(q.action, action);
    assert_eq!(q.windup, 15);
    assert_eq!(q.paid_mp, 0);
    assert_eq!(q.paid_tp, 0);
    assert!(h.state.puppetmaster.player.pending.is_none());
    assert!(h.state.puppetmaster_effects.player.augment.is_none());
    assert!(h.state.puppetmaster_feedback.player.channel.is_none());
}
fn own(h: &Authority) -> Target {
    Target::Friendly(h.state.pets.player().recipient().unwrap())
}
fn recover(h: &mut Authority) {
    elapse(h, h.state.pets.player().recovery());
}

#[test]
fn puppetmaster_circuits_strobe_flash_skin_have_independent_paid_clocks_and_actual_consumers() {
    let mut h = fixture(30, Frame::Valoredge, &[2238, 2263, 2250, 2353]);
    for element in [0, 6, 3] {
        assert!(h.state.puppetmaster.player.maneuver(element, false));
    }
    let target = target(&h);
    let Target::Enemy(enemy) = target else {
        panic!()
    };
    let before = h.state.pets.player().enmity_entry(enemy).unwrap_or((0, 0));
    let unchanged = h.checkpoint();
    for _ in 0..8 {
        assert_eq!(
            circuits::timed_candidate(&h.state, false).unwrap().action,
            462
        );
    }
    assert_eq!(h.checkpoint(), unchanged);
    begin_timed(&mut h, 460, target);
    assert_eq!(
        h.state.puppetmaster_circuits.player.clocks[Clock::Strobe as usize],
        1800
    );
    assert_eq!(
        h.state.puppetmaster_circuits.player.clocks[Clock::Flash as usize],
        0
    );
    assert_eq!(
        h.state.puppetmaster_circuits.player.clocks[Clock::Shield as usize],
        0
    );
    finish(&mut h);
    assert_eq!(
        h.state.pets.player().enmity_entry(enemy),
        Some((before.0 + 2, before.1 + 2400))
    );
    recover(&mut h);
    for _ in 0..32 {
        let level = crate::physical::enemy(&h.state, h.state.practice.unwrap()).level;
        let adjustment =
            feedback::spell_adjustment(&h.state, false, crate::spellbook::Spell::Flash, target);
        if crate::campaign_magic::resistance_divisor_with_adjustment(
            h.state.clock.ticks() + 15,
            crate::spellbook::Spell::Flash,
            enemy,
            h.state.pets.player().level(),
            level,
            adjustment,
        ) > 0
        {
            break;
        }
        elapse(&mut h, 1);
    }
    let strobe = h.state.puppetmaster_circuits.player.clocks[Clock::Strobe as usize];
    begin_timed(&mut h, 461, target);
    finish(&mut h);
    assert_eq!(
        h.state.puppetmaster_circuits.player.clocks[Clock::Strobe as usize],
        strobe - 15
    );
    let key = h.state.pfd_key(target).unwrap();
    assert_eq!(h.state.puppetmaster_circuits.flash(key), 80);
    assert_eq!(
        h.state
            .puppetmaster_circuits
            .find(key)
            .unwrap()
            .flash_remaining,
        300
    );
    let p = h.state.pets.player();
    let source = crate::physical::enemy(&h.state, h.state.practice.unwrap());
    let mut unflashed = h.state.clone();
    unflashed.puppetmaster_circuits.remove(key);
    let baseline = crate::physical::enemy(&unflashed, unflashed.practice.unwrap());
    assert_eq!(source.accuracy, baseline.accuracy.saturating_sub(80));
    let defender = pet_actions::fighter_with_effects(&h.state, p).unwrap();
    let (modified, _) = feedback::modify_pair(
        &mut h.state,
        target,
        Target::Friendly(p.recipient().unwrap()),
        crate::puppetmaster_effects::AttackKind::Melee,
        source,
        defender,
    )
    .unwrap();
    assert_eq!(
        modified.accuracy, source.accuracy,
        "the actual fighter already applied Flash exactly once"
    );
    recover(&mut h);
    let self_target = own(&h);
    begin_timed(&mut h, 462, self_target);
    finish(&mut h);
    assert_eq!(
        h.state
            .pets
            .player()
            .benefit(crate::spellbook::Spell::Stoneskin)
            .pool,
        100,
        "no later Earth/Optic/skill pool scaling"
    );
    assert_eq!(
        h.state.puppetmaster.player.attachment_clock, 0,
        "new timed admissions do not reset the frozen shared clock"
    );
    let incoming = crate::puppetmaster_effects::Incoming {
        source: Some(target),
        action: 1,
        attack: crate::puppetmaster_effects::AttackKind::Melee,
        event: h.state.clock.ticks() + 1,
        kind: crate::puppetmaster_effects::DamageKind::Physical,
        amount: 60,
        area: false,
        retaliation: false,
    };
    let pet = h.state.pets.player();
    let hp = pet.hp();
    assert_eq!(
        pet_actions::apply_pet_damage(&mut h.state, pet, incoming).unwrap(),
        0
    );
    let pet = h.state.pets.player();
    assert_eq!(pet.benefit(crate::spellbook::Spell::Stoneskin).pool, 40);
    assert_eq!(
        pet_actions::apply_pet_damage(&mut h.state, pet, incoming).unwrap(),
        20
    );
    assert_eq!(h.state.pets.player().hp(), hp - 20);
    elapse(&mut h, 300);
    assert_eq!(h.state.puppetmaster_circuits.flash(key), 0);
    assert_eq!(h.state.puppetmaster.player.stacks(0), 1);
    assert_eq!(h.state.puppetmaster.player.stacks(6), 1);
    assert_eq!(h.state.puppetmaster.player.stacks(3), 1);
}

#[test]
fn puppetmaster_circuits_bash_is_native_without_hammermill_and_keeps_true_miss_and_absorption() {
    let (mut h, target) = native_fixture(Frame::Valoredge, 44, &[]);
    begin_timed(&mut h, 469, target);
    assert_eq!(
        h.state.puppetmaster_circuits.player.clocks[Clock::Bash as usize],
        10800
    );
    let baseline = h.state.clone();
    let mut stream = baseline.tactical.skills;
    let mut missed = false;
    let mut landed = false;
    for _ in 0..2048 {
        h.state = baseline.clone();
        h.state.tactical.skills = stream;
        let hp = h.state.pets.hostile().hp();
        let own_tp = h.state.pets.player().tp();
        let target_tp = h.state.pets.hostile().tp();
        finish(&mut h);
        if h.state.pets.hostile().hp() == hp {
            assert_eq!(
                h.state.pets.hostile().remaining(crate::pets::Status::Stun),
                0
            );
            missed = true;
        } else {
            assert_eq!(
                h.state.pets.hostile().remaining(crate::pets::Status::Stun),
                120
            );
            assert_eq!(h.state.pets.player().tp(), own_tp);
            assert_eq!(h.state.pets.hostile().tp(), target_tp);
            assert!(
                h.state.pfd_cells().iter().all(|c| c.previous.is_none()),
                "Bash is not a WS opener"
            );
            landed = true;
        }
        if missed && landed {
            break;
        }
        stream.roll(100);
    }
    assert!(missed && landed);
    h.state = baseline.clone();
    h.state
        .pets
        .hostile_mut()
        .apply_benefit(crate::pets::Benefit {
            spell: Some(crate::spellbook::Spell::Stoneskin),
            remaining: 300,
            pool: 100,
        });
    let baseline = h.state.clone();
    let mut stream = baseline.tactical.skills;
    for _ in 0..2048 {
        h.state = baseline.clone();
        h.state.tactical.skills = stream;
        finish(&mut h);
        if h.state
            .pets
            .hostile()
            .benefit(crate::spellbook::Spell::Stoneskin)
            .pool
            < 100
        {
            assert_eq!(h.state.pets.hostile().hp(), baseline.pets.hostile().hp());
            assert_eq!(
                h.state.pets.hostile().remaining(crate::pets::Status::Stun),
                0
            );
            assert_eq!(h.state.pets.hostile().tp(), baseline.pets.hostile().tp());
            return;
        }
        stream.roll(100);
    }
    panic!("actual Bash never landed into the finite absorption pool");
}

#[test]
fn puppetmaster_circuits_hammermill_applies_real_slow_and_removes_only_ws_stun_substitute() {
    let (mut h, target) = native_fixture(Frame::Valoredge, 44, &[2412, 2353]);
    for _ in 0..2 {
        assert!(h.state.puppetmaster.player.maneuver(3, false));
    }
    begin_timed(&mut h, 469, target);
    let baseline = h.state.clone();
    let mut stream = baseline.tactical.skills;
    let mut circuit_stream = baseline.puppetmaster_circuits.player;
    let mut applied = false;
    for _ in 0..2048 {
        h.state = baseline.clone();
        h.state.tactical.skills = stream;
        h.state.puppetmaster_circuits.player.rng = circuit_stream.rng;
        finish(&mut h);
        let key = h.state.pfd_key(target).unwrap();
        if h.state.puppetmaster_circuits.slow(key) > 0 {
            assert_eq!(h.state.puppetmaster_circuits.slow(key), 40);
            assert_eq!(
                h.state
                    .puppetmaster_circuits
                    .find(key)
                    .unwrap()
                    .slow_remaining,
                600
            );
            assert!(h.state.pets.hostile().hp() < baseline.pets.hostile().hp());
            elapse(&mut h, 600);
            assert_eq!(h.state.puppetmaster_circuits.slow(key), 0);
            applied = true;
            break;
        }
        stream.roll(100);
        circuit_stream.random();
    }
    assert!(
        applied,
        "a real positive Hammermill Bash must be able to apply its finite Slow"
    );
    let (mut current, target) = native_fixture(Frame::Valoredge, 44, &[2412]);
    let mut legacy = fixture(75, Frame::Valoredge, &[2412]);
    legacy.state = current.state.clone();
    legacy.state.puppetmaster_circuits = Default::default();
    let current_base = current.state.clone();
    let legacy_base = legacy.state.clone();
    let mut stream = current_base.tactical.skills;
    for _ in 0..2048 {
        current.state = current_base.clone();
        legacy.state = legacy_base.clone();
        current.state.tactical.skills = stream;
        legacy.state.tactical.skills = stream;
        current.state.pets.player_mut().grant_tp(1000);
        legacy.state.pets.player_mut().grant_tp(1000);
        old::begin(&mut current.state, false, Action::ChimeraRipper, target).unwrap();
        old::begin(&mut legacy.state, false, Action::ChimeraRipper, target).unwrap();
        let hp = current.state.pets.hostile().hp();
        finish(&mut current);
        finish(&mut legacy);
        if current.state.pets.hostile().hp() < hp {
            assert_eq!(
                current
                    .state
                    .pets
                    .hostile()
                    .remaining(crate::pets::Status::Stun),
                0
            );
            assert!(
                legacy
                    .state
                    .pets
                    .hostile()
                    .remaining(crate::pets::Status::Stun)
                    > 0
            );
            assert_eq!(
                current.state.pets.hostile().hp(),
                legacy.state.pets.hostile().hp()
            );
            return;
        }
        stream.roll(100);
    }
    panic!("actual Hammermill WS never landed for old/new substitute comparison");
}

#[test]
fn puppetmaster_circuits_converter_pays_hp_once_bypasses_skin_and_recovers_exact_finite_pulses() {
    let mut h = fixture(30, Frame::Stormwaker, &[2250, 2267]);
    assert!(h.state.puppetmaster.player.maneuver(3, false));
    let own = own(&h);
    begin_timed(&mut h, 462, own);
    finish(&mut h);
    recover(&mut h);
    let mp = h.state.pets.player().mp();
    assert!(h.state.pets.player_mut().spend_mp(mp));
    assert_eq!(h.state.pets.player().mp(), 0);
    let before = h.state.pets.player();
    begin_timed(&mut h, 464, own);
    let paid = h.state.puppetmaster_circuits.player.pending.unwrap();
    assert_eq!(paid.paid_hp, before.hp() / 2);
    assert_eq!(h.state.pets.player().hp(), before.hp() - paid.paid_hp);
    assert_eq!(h.state.pets.player().mp(), 0);
    assert_eq!(
        h.state
            .pets
            .player()
            .benefit(crate::spellbook::Spell::Stoneskin)
            .pool,
        100
    );
    assert!(h.state.puppetmaster_circuits.player.pulse.is_none());
    let mut interrupted = fixture(30, Frame::Stormwaker, &[2250, 2267]);
    interrupted.state = h.state.clone();
    assert!(interrupted
        .use_puppetmaster_ability(Ability::Retrieve)
        .unwrap());
    assert!(interrupted
        .state
        .puppetmaster_circuits
        .player
        .pending
        .is_none());
    assert!(interrupted
        .state
        .puppetmaster_circuits
        .player
        .pulse
        .is_none());
    assert_eq!(
        interrupted.state.pets.player().hp(),
        before.hp() - paid.paid_hp
    );
    finish(&mut h);
    let pulse = h.state.puppetmaster_circuits.player.pulse.unwrap();
    assert_eq!(pulse.total, paid.paid_hp);
    assert_eq!(pulse.completed, 0);
    assert_eq!(pulse.next_due(), 180);
    let master_hp = h.state.health.hp;
    let master_mp = h.state.magic.mana;
    for completed in 1..=10 {
        let last = h.state.pets.player().mp();
        elapse(&mut h, 179);
        assert_eq!(h.state.pets.player().mp(), last);
        elapse(&mut h, 1);
        assert_eq!(
            h.state.pets.player().mp(),
            (u32::from(paid.paid_hp) * completed / 10) as u16
        );
    }
    assert!(h.state.puppetmaster_circuits.player.pulse.is_none());
    assert_eq!(h.state.pets.player().hp(), before.hp() - paid.paid_hp);
    assert_eq!(h.state.health.hp, master_hp);
    assert_eq!(h.state.magic.mana, master_mp);
    let old = h.state.pets.player().mp();
    elapse(&mut h, 360);
    assert_eq!(h.state.pets.player().mp(), old);
}

#[test]
fn puppetmaster_circuits_converter_capped_entitlement_burns_pause_freezes_and_death_clears_budget()
{
    let mut h = fixture(30, Frame::Stormwaker, &[2267]);
    let mp = h.state.pets.player().mp();
    h.state.pets.player_mut().spend_mp(mp);
    let own = own(&h);
    begin_timed(&mut h, 464, own);
    finish(&mut h);
    let pulse = h.state.puppetmaster_circuits.player.pulse.unwrap();
    let cap = old::effective_caps(&h.state, h.state.pets.player()).mp;
    h.state.pets.player_mut().restore_mp_capped(cap - 1, cap);
    let before = h.state.puppetmaster_circuits;
    h.state.paused = true;
    for _ in 0..60 {
        h.advance(1. / 60.).unwrap();
    }
    assert_eq!(h.state.puppetmaster_circuits, before);
    h.state.paused = false;
    elapse(&mut h, 180);
    assert_eq!(h.state.pets.player().mp(), cap);
    let after = h.state.puppetmaster_circuits.player.pulse.unwrap();
    assert_eq!(after.completed, 1);
    assert_eq!(
        after.remaining(),
        pulse.total - pulse.total / 10,
        "clamped entitlement is spent, not banked"
    );
    let hp = h.state.pets.player().hp();
    h.state.pets.player_mut().receive_damage(hp);
    pet_actions::settle_lifecycle(&mut h.state).unwrap();
    circuits::reconcile(&mut h.state).unwrap();
    assert!(h.state.puppetmaster_circuits.player.pulse.is_none());
    assert!(!h.state.pets.player().alive());
    let generation = h.state.pets.player().generation();
    let (scene, population) = pet_actions::scene(&h.state);
    let profile =
        crate::puppetmaster::profile(h.state.puppetmaster.head(), h.state.puppetmaster.frame());
    h.state
        .pets
        .player_mut()
        .admit(Admission::called(Owner::Player, profile, 30, scene, population).unwrap())
        .unwrap();
    assert!(h
        .state
        .pets
        .player_mut()
        .place(scene, population, Vec3::X, 0.));
    old::reconcile(&mut h.state);
    puppetmaster_effects_actions::reconcile(&mut h.state);
    puppetmaster_triggers_actions::reconcile(&mut h.state);
    feedback::reconcile(&mut h.state).unwrap();
    circuits::reconcile(&mut h.state).unwrap();
    assert!(h.state.pets.player().generation() > generation);
    assert!(
        h.state.puppetmaster_circuits.player.pulse.is_none(),
        "the next admitted generation cannot inherit a paid MP budget"
    );
}

#[test]
fn puppetmaster_circuits_conserve_requires_full_quote_draws_once_and_authenticates_actual_paid_spell(
) {
    let (mut h, target) = native_fixture(Frame::Stormwaker, 44, &[2268, 2327, 2410, 2353]);
    assert!(h.state.puppetmaster.player.maneuver(1, false));
    let quote = circuits::quote_spell(&h.state, false, Action::Fire).unwrap();
    assert_eq!(quote.quoted_mp, 19);
    // Choose a real future impact tick with positive spell resistance. The
    // Conserve stream is independent of this deterministic world-clock choice.
    for _ in 0..32 {
        if crate::campaign_magic::resistance_divisor_with_adjustment(
            h.state.clock.ticks() + u64::from(Action::Fire.windup()),
            crate::spellbook::Spell::Fire,
            0, // The inherited PET spell resolver uses recipient ID zero.
            h.state.pets.player().level(),
            h.state.pets.hostile().level(),
            feedback::spell_adjustment(&h.state, false, crate::spellbook::Spell::Fire, target),
        ) > 0
        {
            break;
        }
        elapse(&mut h, 1);
    }
    let baseline = h.state.clone();
    let mp = h.state.pets.player().mp();
    h.state.pets.player_mut().spend_mp(mp - 18);
    let refused = h.checkpoint();
    for _ in 0..8 {
        assert!(circuits::quote_spell(&h.state, false, Action::Fire).is_some());
        assert!(!circuits::begin_spell(&mut h.state, false, Action::Fire, target).unwrap());
    }
    assert_eq!(
        h.checkpoint(),
        refused,
        "full preproc quote is required without RNG fishing or key allocation"
    );
    h.state = baseline.clone();
    let mut stream = baseline.puppetmaster_circuits.player;
    let mut payments = std::collections::BTreeSet::new();
    let mut saw_plain = false;
    let mut saw_proc = false;
    for _ in 0..4096 {
        h.state = baseline.clone();
        h.state.puppetmaster_circuits.player.rng = stream.rng;
        let before = h.state.pets.player().mp();
        let rng_before = stream.rng;
        assert!(circuits::begin_spell(&mut h.state, false, Action::Fire, target).unwrap());
        let proof = h.state.puppetmaster_circuits.player.pending.unwrap();
        assert_eq!(proof.base_mp, 12);
        assert_eq!(proof.quoted_mp, 19);
        assert_eq!(proof.ice, 1);
        assert_eq!(proof.optic, 2);
        assert_eq!(proof.rng_before, rng_before);
        assert_eq!(proof.rng_after, h.state.puppetmaster_circuits.player.rng);
        assert_eq!(h.state.pets.player().mp(), before - proof.paid_mp);
        assert_eq!(
            h.state.pets.player().pending().unwrap().paid_mp,
            proof.paid_mp
        );
        assert_eq!(h.state.puppetmaster.player.stacks(1), 0);
        assert!(h.state.puppetmaster.player.pending.is_none());
        assert!(h.state.puppetmaster_effects.player.augment.is_none());
        assert!(h.state.puppetmaster_feedback.player.channel.is_none());
        proof.validate().unwrap();
        payments.insert(proof.paid_mp);
        saw_plain |= proof.saving == 0;
        saw_proc |= proof.saving > 0;
        let checkpoint = h.checkpoint();
        let paid_mp = h.state.pets.player().mp();
        let rng = h.state.puppetmaster_circuits.player.rng;
        let target_hp = h.state.pets.hostile().hp();
        finish(&mut h);
        assert!(
            h.state.pets.hostile().hp() < target_hp,
            "the actual sampled paid Fire must resolve against its bound live recipient"
        );
        assert_eq!(h.state.pets.player().mp(), paid_mp);
        assert_eq!(h.state.puppetmaster_circuits.player.rng, rng);
        if proof.saving > 0 {
            let mut forged = checkpoint.clone();
            let paid_mp = {
                let r = forged
                    .puppetmaster_circuits
                    .player
                    .pending
                    .as_mut()
                    .unwrap();
                r.paid_mp += 1;
                r.paid_mp
            };
            let mut bytes = forged.pets.player().encode();
            bytes[166..168].copy_from_slice(&paid_mp.to_le_bytes());
            *forged.pets.player_mut() = crate::pets::State::decode(&bytes).unwrap();
            assert!(
                h.preflight_restore(forged.clone()).is_err(),
                "aligned PET/receipt cost cannot falsify its replayed saving proof"
            );
        }
        if saw_plain && saw_proc && payments.len() >= 3 {
            return;
        }
        stream.random();
    }
    panic!("actual Conserve admissions did not exercise nonproc and distinct sampled paid costs");
}

#[test]
fn puppetmaster_circuits_actual_chain_damage_adds_no_npc_tp_and_preserves_already_earned_tp() {
    use crate::jobs::{ChangeContext, Job};
    let (mut h, _) = native_fixture(Frame::Valoredge, 44, &[]);
    let context = ChangeContext {
        at_job_change_location: true,
        alive: true,
        ..Default::default()
    };
    let rules = crate::job_content::rules_for(h.state.career).unwrap();
    h.state
        .career
        .change_main(Job::DarkKnight, context, rules)
        .unwrap();
    h.state
        .career
        .change_main(Job::Puppetmaster, context, rules)
        .unwrap();
    assert!(h
        .state
        .career
        .select_support(Some(Job::DarkKnight), context)
        .unwrap());
    assert!(dark_knight_tracks_tp(h.state.career));
    let enemy = h.state.practice.unwrap().opponent.npc_id();
    let target = Target::Enemy(enemy);
    h.state.selected_hostile_pet = None;
    h.state.selected_target = Some(enemy);
    let base = h.state.clone();
    let mut stream = base.tactical.skills;
    let mut opened = false;
    for _ in 0..2048 {
        h.state = base.clone();
        h.state.tactical.skills = stream;
        h.state.pets.player_mut().grant_tp(1000);
        old::begin(&mut h.state, false, Action::ChimeraRipper, target).unwrap();
        finish(&mut h);
        if h.state
            .pfd_key(target)
            .and_then(|k| h.state.pfd_cell(k))
            .is_some_and(|c| c.previous == Some(WsToken::Automaton(405)))
        {
            opened = true;
            break;
        }
        stream.roll(100);
    }
    assert!(opened);
    elapse(&mut h, 240);
    let earned = enemy_tp::amount(&h.state, target);
    assert!(earned > 0);
    let key = h.state.pfd_key(target).unwrap();
    let base = h.state.clone();
    let mut stream = base.tactical.skills;
    for _ in 0..2048 {
        h.state = base.clone();
        h.state.tactical.skills = stream;
        let mut plain = fixture(75, Frame::Valoredge, &[]);
        plain.state = h.state.clone();
        let c = plain.state.puppetmaster_feedback.find_mut(key).unwrap();
        c.previous = None;
        c.properties = Default::default();
        c.close_age = 0;
        c.close_remaining = 0;
        c.steps = 0;
        c.source = None;
        let hp = h.state.practice.unwrap().enemy_hp;
        for host in [&mut h, &mut plain] {
            host.state.pets.player_mut().grant_tp(1000);
            old::begin(&mut host.state, false, Action::CannibalBlade, target).unwrap();
            finish(host);
        }
        if h.state
            .pfd_cell(key)
            .is_some_and(|c| c.burst == Some(crate::skillchains::Chain::Compression))
        {
            assert!(h.state.practice.unwrap().enemy_hp < plain.state.practice.unwrap().enemy_hp);
            assert!(plain.state.practice.unwrap().enemy_hp < hp);
            assert_eq!(
                enemy_tp::amount(&h.state, target),
                enemy_tp::amount(&plain.state, target),
                "chain bonus HP damage cannot add a second target TP grant"
            );
            assert!(
                enemy_tp::amount(&h.state, target) > earned,
                "the closing physical hit still adds its normal TP"
            );
            return;
        }
        stream.roll(100);
    }
    panic!("actual NPC chain never closed for target-TP comparison");
}

#[test]
fn puppetmaster_circuits_daze_retains_its_own_ws_stun_under_new_policy() {
    let (mut h, target) = native_fixture(Frame::Sharpshot, 44, &[]);
    for _ in 0..150 {
        h.state.puppetmaster.award_skill(1, 75);
    }
    h.state.pets.player_mut().grant_tp(1000);
    old::begin(&mut h.state, false, Action::Daze, target).unwrap();
    let baseline = h.state.clone();
    let mut stream = baseline.tactical.skills;
    for _ in 0..2048 {
        h.state = baseline.clone();
        h.state.tactical.skills = stream;
        let hp = h.state.pets.hostile().hp();
        finish(&mut h);
        if h.state.pets.hostile().hp() < hp {
            assert!(h.state.pets.hostile().remaining(crate::pets::Status::Stun) > 0);
            return;
        }
        stream.roll(100);
    }
    panic!("actual Daze never landed to prove its intrinsic stun remains");
}

#[test]
fn puppetmaster_circuits_actual_target_death_cancels_paid_bash_before_same_slot_replacement() {
    let (mut h, target) = native_fixture(Frame::Valoredge, 44, &[]);
    begin_timed(&mut h, 469, target);
    let paid = h.checkpoint();
    let receipt = paid.puppetmaster_circuits.player.pending.unwrap();
    let old_key = receipt.key.unwrap();
    let pet = h.state.pets.hostile();
    let owner = pet.owner().unwrap();
    let profile = pet.profile_reference().unwrap().id;
    let level = pet.level();
    let generation = pet.generation();
    h.state.pets.hostile_mut().receive_damage(pet.hp());
    pet_actions::settle_lifecycle(&mut h.state).unwrap();
    assert!(h.state.pets.player().pending().is_none());
    assert!(h.state.puppetmaster_circuits.player.pending.is_none());
    assert!(h.state.pfd_cell(old_key).is_none());
    assert_eq!(
        h.state.puppetmaster_circuits.player.clocks,
        paid.puppetmaster_circuits.player.clocks
    );
    assert_eq!(h.state.pets.player().mp(), paid.pets.player().mp());
    assert_eq!(h.state.pets.player().tp(), paid.pets.player().tp());
    let (scene, population) = pet_actions::scene(&h.state);
    h.state
        .pets
        .hostile_mut()
        .admit(Admission::called(owner, profile, level, scene, population).unwrap())
        .unwrap();
    assert!(h
        .state
        .pets
        .hostile_mut()
        .place(scene, population, Vec3::X * 1.5, 0.));
    old::reconcile(&mut h.state);
    puppetmaster_effects_actions::reconcile(&mut h.state);
    puppetmaster_triggers_actions::reconcile(&mut h.state);
    feedback::reconcile(&mut h.state).unwrap();
    circuits::reconcile(&mut h.state).unwrap();
    assert!(h.state.pets.hostile().generation() > generation);
    let replacement = Target::Friendly(h.state.pets.hostile().recipient().unwrap());
    let new_key = feedback::key(&mut h.state, replacement).unwrap().unwrap();
    assert!(new_key.epoch > old_key.epoch);
    let mut stale = h.checkpoint();
    *stale.pets.player_mut() = paid.pets.player();
    stale.puppetmaster_circuits.player.pending = Some(receipt);
    assert!(
        h.preflight_restore(stale.clone()).is_err(),
        "a real replacement recipient cannot inherit the old paid Bash lifetime"
    );
}

#[test]
fn puppetmaster_circuits_native_hostile_bash_stuns_only_its_actual_hero_or_companion_recipient() {
    use crate::{
        jobs::{ChangeContext, Job},
        party::Member,
        pets::Recipient,
        spellbook::{Scroll, Spell},
    };
    fn issue(h: &mut Authority, command: Command) -> bool {
        h.request(Request {
            sequence: h.next_sequence(),
            command,
        })
        .unwrap()
    }
    for companion in [false, true] {
        let profile = crate::puppetmaster::profile(Head::Valoredge, Frame::Valoredge);
        let (mut h, _) = native_fixture(Frame::Valoredge, profile, &[]);
        // Learn through the real BLM main job before choosing BLM37 support.
        let context = ChangeContext {
            at_job_change_location: true,
            alive: true,
            ..Default::default()
        };
        let rules = crate::job_content::rules_for(h.state.career).unwrap();
        h.state
            .career
            .change_main(Job::BlackMage, context, rules)
            .unwrap();
        let xp = crate::campaign::progression()
            .unwrap()
            .threshold(37)
            .unwrap()
            .saturating_sub(h.state.career.xp_of(Job::BlackMage));
        h.state.career.award(xp, rules).unwrap();
        for scroll in [Scroll::Fire, Scroll::Stone] {
            if !h.state.real_magic.knows(h.state.career, scroll.spell()) {
                let count = h.state.inventory.count(scroll.item());
                assert!(h.state.inventory.add(scroll.item(), 1));
                assert!(h
                    .state
                    .real_magic
                    .learn_scroll(
                        &mut h.state.career,
                        &mut h.state.inventory,
                        scroll,
                        h.state.journey
                    )
                    .unwrap());
                assert_eq!(h.state.inventory.count(scroll.item()), count);
            }
            assert!(h.state.real_magic.knows(h.state.career, scroll.spell()));
        }
        h.state
            .career
            .change_main(Job::Puppetmaster, context, rules)
            .unwrap();
        h.state
            .career
            .select_support(Some(Job::BlackMage), context)
            .unwrap();
        h.state.real_magic.adopt_support(h.state.career).unwrap();
        let caps = h.state.resource_caps();
        h.state.magic.mana = caps.mp;
        h.state.health.hp = caps.hp / 2;
        sync_player_hp(&mut h.state);
        for member in [Member::SanDoriaHealer, Member::SanDoriaVanguard] {
            if !h.state.career.party().is_recruited(member) {
                h.state.career.recruit_companion(member).unwrap();
            }
            if !h.state.career.party().is_active(member) {
                h.state.career.invite_companion(member).unwrap();
            }
        }
        h.state.party_battle = crate::party_battle::State::adopt(h.state.career).unwrap();
        h.state
            .party_battle
            .set_order(crate::party_battle::Order::Assist);
        let scene = pet_actions::scene(&h.state).0;
        let owner_position = h.state.player.position;
        let enemy_position = pet_actions::target_position(
            &h.state,
            Target::Enemy(h.state.practice.unwrap().opponent.npc_id()),
        );
        h.state.party_battle.move_members(
            &h.state.collision,
            h.state.career.party(),
            crate::party_battle::Movement {
                scene,
                owner: owner_position,
                enemy: enemy_position,
                enemy_reach: crate::monster_size::DEFAULT_REACH,
                asleep: [false; 6],
                engaged: true,
            },
            &[],
            &mut Default::default(),
        );
        let healer = Member::SanDoriaHealer;
        let vanguard = Member::SanDoriaVanguard;
        let reach = h.state.party_battle.action_reach(
            h.state.career.party(),
            enemy_position,
            crate::monster_size::DEFAULT_REACH,
        );
        let heal_reach = h.state.party_battle.healing_reach(
            &h.state.collision,
            h.state.career.party(),
            owner_position,
        );
        let unspent = h.state.party_battle.actor(healer).mp;
        h.state.party_battle.tick(
            h.state.career.party(),
            h.state.practice.as_mut(),
            reach,
            heal_reach,
            &mut h.state.health.hp,
            caps.hp,
        );
        assert!(
            h.state.party_battle.casting_pose(healer).is_some(),
            "the real companion producer must start its paid Cure"
        );
        let companion_paid = h.state.party_battle.actor(healer).mp;
        assert!(companion_paid < unspent);
        assert_eq!(h.state.pet_spell_blocker(Spell::Fire), None);
        assert!(h.begin_pet_spell(Spell::Fire).unwrap());
        let hero_paid = h.state.magic.mana;
        assert!(hero_paid < caps.mp);
        let recipient = if companion {
            Recipient::Companion(healer)
        } else {
            Recipient::Player
        };
        let target = Target::Friendly(recipient);
        let position = pet_actions::target_position(&h.state, target).unwrap();
        let (scene, population) = pet_actions::scene(&h.state);
        assert!(h
            .state
            .pets
            .hostile_mut()
            .place(scene, population, position + Vec3::X, 0.));
        assert!(circuits::begin_timed(&mut h.state, true, 469, target).unwrap());
        assert_eq!(h.state.pets.hostile().pending().unwrap().action, 469);
        let paid = h.state.clone();
        let other = paid.party_battle.actor(vanguard);
        let mut stream = paid.tactical.skills;
        let mut landed = false;
        for _ in 0..2048 {
            h.state = paid.clone();
            h.state.tactical.skills = stream;
            finish_as(&mut h, true);
            if h.state.circuits_stunned(recipient) {
                landed = true;
                break;
            }
            stream.roll(100);
        }
        assert!(landed, "the real native hostile Valoredge Bash must land");
        let key = h.state.pfd_key(target).unwrap();
        assert_eq!(h.state.puppetmaster_circuits.stun(key), 120);
        assert!(!h.state.player_asleep());
        assert!(!h.state.battle_magic.asleep(healer as u8));
        assert!(!h.state.circuits_stunned(Recipient::Companion(vanguard)));
        assert_eq!(h.state.party_battle.actor(vanguard), other);
        assert_eq!(h.state.magic.mana, hero_paid);
        assert_eq!(h.state.party_battle.actor(healer).mp, companion_paid);
        if companion {
            assert!(h.state.party_battle.casting_pose(healer).is_none());
            assert_eq!(h.state.party_battle.actor(healer).swing, u16::MAX);
            assert!(!h.state.party_battle.actor(healer).moving);
            assert!(
                h.state.real_magic.cast().is_some(),
                "another actor's paid cast remains admitted"
            );
            assert!(!h.state.player_action_blocked());
        } else {
            assert!(h.state.real_magic.cast().is_none());
            assert!(h
                .state
                .pets
                .cast_bindings()
                .all(|b| b.caster != pet_offense::PET_SPELL));
            assert!(
                h.state.party_battle.casting_pose(healer).is_some(),
                "hero Stun does not cancel a companion's paid Cure"
            );
            assert!(h.state.player_action_blocked());
        }
        // Resolve a second actual hostile physical action during the status.
        // Keep the untouched Bash impact for the exact normal-tick expiry test.
        let stunned = h.state.clone();
        let recovery = h.state.pets.hostile().recovery();
        elapse(&mut h, recovery);
        old::begin(&mut h.state, true, Action::Melee, target).unwrap();
        assert_eq!(h.state.pets.hostile().pending().unwrap().target, target);
        let physical = h.state.clone();
        let remaining = h.state.puppetmaster_circuits.stun(key);
        let mut stream = physical.tactical.skills;
        let mut hit = false;
        for _ in 0..2048 {
            h.state = physical.clone();
            h.state.tactical.skills = stream;
            let hp = if companion {
                h.state.party_battle.actor(healer).hp
            } else {
                h.state.health.hp
            };
            finish_as(&mut h, true);
            let after = if companion {
                h.state.party_battle.actor(healer).hp
            } else {
                h.state.health.hp
            };
            if after < hp {
                assert_eq!(
                    h.state.puppetmaster_circuits.stun(key),
                    remaining - Action::Melee.windup(),
                    "actual positive physical damage cannot wake Stun"
                );
                hit = true;
                break;
            }
            stream.roll(100);
        }
        assert!(hit, "the actual hostile normal attack must hit during Stun");
        h.state = stunned;
        let fixed_position = pet_actions::target_position(&h.state, target).unwrap();
        let clocks = h.state.puppetmaster_circuits.hostile.clocks;
        let rng = h.state.puppetmaster_circuits.hostile.rng;
        let mp = h.state.pets.hostile().mp();
        for elapsed in 1..120u16 {
            if !companion {
                assert!(!issue(&mut h, Command::CastReal(Spell::Stone)));
                assert!(!issue(&mut h, Command::Attack));
                assert!(!issue(
                    &mut h,
                    Command::Input {
                        movement: -Vec2::X,
                        yaw: 0.
                    }
                ));
            }
            h.advance(1. / 60.).unwrap();
            assert_eq!(h.state.puppetmaster_circuits.stun(key), 120 - elapsed);
            assert_eq!(
                pet_actions::target_position(&h.state, target),
                Some(fixed_position)
            );
            if companion {
                assert!(h.state.party_battle.casting_pose(healer).is_none());
                assert_eq!(h.state.party_battle.actor(healer).swing, u16::MAX);
                assert!(!h.state.party_battle.actor(healer).moving);
            } else {
                assert!(h.state.real_magic.cast().is_none());
                assert!(!h.state.moving);
            }
            assert!(!h.state.player_asleep());
            assert!(!h.state.battle_magic.asleep(healer as u8));
        }
        assert_eq!(
            h.state.puppetmaster_circuits.hostile.clocks[Clock::Bash.index()],
            clocks[Clock::Bash.index()] - 119
        );
        assert_eq!(h.state.puppetmaster_circuits.hostile.rng, rng);
        assert_eq!(h.state.pets.hostile().mp(), mp);
        h.advance(1. / 60.).unwrap();
        assert_eq!(h.state.puppetmaster_circuits.stun(key), 0);
        assert!(!h.state.circuits_stunned(recipient));
        if !companion {
            assert_eq!(h.state.pet_spell_blocker(Spell::Stone), None);
            assert!(h.begin_pet_spell(Spell::Stone).unwrap());
            // The stun returned the first cast's MP; the second is paid anew.
            assert!(h.state.magic.mana < caps.mp);
            assert!(issue(
                &mut h,
                Command::Input {
                    movement: -Vec2::X,
                    yaw: 0.
                }
            ));
            h.advance(1. / 60.).unwrap();
            assert_ne!(h.state.player.position, fixed_position);
        }
    }
}

#[test]
fn puppetmaster_circuits_actual_flash_affects_native_npc_incoming_without_adopting_combat_policies()
{
    use crate::spellbook::Spell;
    let (mut h, _) = native_fixture_for_owner(Frame::Valoredge, 44, &[2263, 2353], 0x01093023);
    assert!(crate::melee_skills::foe_level(h.state.practice.unwrap()) <= 40);
    // A weak native opponent makes untrained accuracy observable without
    // requiring dozens of boss rounds. Both attackers retain actual costs.
    assert!(h.use_puppetmaster_ability(Ability::Retrieve).unwrap());
    h.state.practice.as_mut().unwrap().park_player();
    // This case measures the native owner. Retire the unrelated fixture PET
    // and hold companions so no additional producer can share the impact tick.
    h.state.pets.hostile_mut().release().unwrap();
    pet_actions::settle_lifecycle(&mut h.state).unwrap();
    h.state
        .party_battle
        .set_order(crate::party_battle::Order::Hold);
    // Stage the paid Flash immediately before an actual native impact.
    // Later rounds may require another fully paid application.
    for _ in 0..240 {
        if h.state.practice.unwrap().enemy_swing == Some(14) {
            break;
        }
        h.advance(1. / 60.).unwrap();
    }
    assert_eq!(h.state.practice.unwrap().enemy_swing, Some(14));
    assert!(h.state.puppetmaster.player.maneuver(6, false));
    let enemy = h.state.practice.unwrap().opponent.npc_id();
    let target = Target::Enemy(enemy);
    for _ in 0..32 {
        if crate::campaign_magic::resistance_divisor_with_adjustment(
            h.state.clock.ticks() + 15,
            Spell::Flash,
            enemy,
            h.state.pets.player().level(),
            crate::melee_skills::foe_level(h.state.practice.unwrap()),
            feedback::spell_adjustment(&h.state, false, Spell::Flash, target),
        ) > 0
        {
            break;
        }
        elapse(&mut h, 1);
    }
    begin_timed(&mut h, 461, target);
    finish(&mut h);
    let key = h.state.pfd_key(target).unwrap();
    assert_eq!(h.state.puppetmaster_circuits.flash(key), 80);
    // Source retirement must not erase the still-live recipient's paid Flash.
    assert!(h.use_puppetmaster_ability(Ability::Deactivate).unwrap());
    assert_eq!(h.state.puppetmaster_circuits.flash(key), 80);
    h.state.tactical = Default::default();
    h.state.party_battle.physical = Default::default();
    h.state
        .party_battle
        .set_order(crate::party_battle::Order::Hold);
    assert!(!h.state.tactical.enabled());
    assert!(!h.state.tactical.skills.enabled());
    assert!(!h.state.party_battle.physical.enabled());
    assert!(pet_actions::defender(&h.state, enemy).is_none());
    for attempt in 0..4 {
        // Each unsuccessful candidate is consumed by its actual Authority
        // impact, preserving the PCT header stream for the next native round.
        for _ in 0..240 {
            if h.state.practice.unwrap().enemy_swing == Some(14) {
                break;
            }
            h.advance(1. / 60.).unwrap();
        }
        assert_eq!(h.state.practice.unwrap().enemy_swing, Some(14));
        assert!(
            h.state.puppetmaster_circuits.flash(key) > 0,
            "next native impact stays within paid Flash"
        );
        let staged = h.state.clone();
        let mut flashed = staged.clone();
        flashed.clock.tick();
        let round = flashed.practice.unwrap();
        let hit = pet_actions::enemy_check(&mut flashed, round, None, true, false).unwrap();
        let mut clear = staged.clone();
        clear.puppetmaster_circuits.remove(key);
        clear.clock.tick();
        assert!(
            pet_actions::enemy_check(&mut clear, round, None, true, false).unwrap(),
            "absence retains the actual legacy always-contact incoming branch"
        );
        assert_eq!(
            flashed.tactical.skills,
            crate::melee_skills::State::default(),
            "a Flash hit check cannot manufacture an unpersistable unadopted SKL1 stream"
        );
        let hp = staged.health.hp;
        if !hit {
            assert!(
                attempt > 0,
                "the persisted first draw was consumed by a prior real incoming hit"
            );
            h.state = staged.clone();
            h.advance(1. / 60.).unwrap();
            let flashed_hp = h.state.health.hp;
            h.state = staged;
            h.state.puppetmaster_circuits.remove(key);
            h.advance(1. / 60.).unwrap();
            assert_eq!(
                flashed_hp, hp,
                "the real flashed native incoming packet misses"
            );
            assert!(
                h.state.health.hp < hp,
                "the otherwise identical native incoming control lands positive HP damage"
            );
            assert!(!h.state.tactical.skills.enabled());
            assert!(!h.state.party_battle.physical.enabled());
            return;
        }
        let before = h.state.puppetmaster_circuits.accuracy_rng();
        h.advance(1. / 60.).unwrap();
        assert!(
            h.state.health.hp < hp,
            "the earlier actual native impact must consume the first hit draw"
        );
        assert_ne!(h.state.puppetmaster_circuits.accuracy_rng(), before);
        assert_eq!(
            h.state.puppetmaster_circuits.accuracy_rng(),
            flashed.puppetmaster_circuits.accuracy_rng(),
            "the actual impact consumes the same authenticated header draw as its preview"
        );
    }
    panic!(
        "paid Flash did not affect any actual native incoming impact with physical and tactical policies absent"
    );
}
