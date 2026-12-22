//! Independent paid-channel and actual-impact evidence for the opt-in PFD policy.
//! These private fixtures do not admit PUP through the ordinary job surface.
use super::*;
use super::{puppetmaster_actions as old, puppetmaster_feedback_actions as feedback};
use crate::{
    pets::{Admission, Owner, Recipient, Target},
    puppetmaster::{Ability, Action, Frame, Head},
    puppetmaster_feedback::WsToken,
    puppetmaster_feedback_catalog as catalog,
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
    h.state.selected_target = Some(enemy);
    assert!(h.use_puppetmaster_ability(Ability::Deploy).unwrap());
    feedback::reconcile(&mut h.state).unwrap();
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
    }
}
fn hits(h: &Authority) -> Vec<u16> {
    h.state
        .battle
        .entries()
        .iter()
        .filter_map(|e| match e.kind {
            crate::battle::Kind::PetHit {
                pet: Recipient::PlayerPet { .. },
                amount,
                outgoing: true,
                ..
            } => Some(amount),
            _ => None,
        })
        .collect()
}

#[test]
fn puppetmaster_feedback_processor_pays_only_real_ready_evaluations_and_pause_freezes_it() {
    let mut h = fixture(1, Frame::Valoredge, &[2323]);
    h.state.puppetmaster.player.burdens = [0; 8];
    for _ in 0..3 {
        assert!(h.state.puppetmaster.player.maneuver(1, false));
    }
    let before = h.checkpoint();
    for _ in 0..10 {
        let _ = feedback::candidate(&h.state, false);
    }
    assert_eq!(
        h.checkpoint(),
        before,
        "queries cannot consume burden, RNG or keys"
    );
    assert!(old::begin_ready_action(&mut h.state, false).unwrap());
    assert_eq!(h.state.puppetmaster_feedback.player.decision_clock, 15);
    assert_eq!(
        h.state.puppetmaster.player.burdens,
        before
            .puppetmaster
            .player
            .burdens
            .map(|n| n.saturating_add(1).min(1000))
    );
    assert!(h.state.pets.player().pending().is_some());
    let busy = h.checkpoint();
    assert!(old::begin_ready_action(&mut h.state, false).unwrap());
    assert_eq!(
        h.checkpoint(),
        busy,
        "a paid channel is not another evaluation"
    );
    h.state.paused = true;
    let clock = h.state.clock.ticks();
    for _ in 0..60 {
        h.advance(1. / 60.).unwrap();
    }
    assert_eq!(h.state.clock.ticks(), clock);
    assert_eq!(h.state.puppetmaster_feedback, busy.puppetmaster_feedback);
    assert_eq!(
        h.state.puppetmaster.player.burdens,
        busy.puppetmaster.player.burdens
    );
}

#[test]
fn puppetmaster_feedback_coiler_can_miss_first_and_land_a_separate_second_with_one_store_tp_grant()
{
    let mut h = fixture(1, Frame::Valoredge, &[2413, 2240, 2353]);
    for element in [4, 4, 0] {
        assert!(h.state.puppetmaster.player.maneuver(element, false));
    }
    let destination = target(&h);
    old::begin(&mut h.state, false, Action::Melee, destination).unwrap();
    assert!(h.state.puppetmaster_feedback.player.channel.is_some());
    let baseline = h.state.clone();
    let mut stream = baseline.tactical.skills;
    for _ in 0..4096 {
        h.state = baseline.clone();
        h.state.tactical.skills = stream;
        finish(&mut h);
        let actual = hits(&h);
        let feedback = h.state.puppetmaster_feedback.player.attack_feedback;
        if actual.len() == 2
            && actual[0] == 0
            && actual[1] > 0
            && feedback[0] == 1
            && feedback[3] == 1
        {
            assert_eq!(
                h.state.pets.player().tp(),
                baseline.pets.player().tp() + 120,
                "one landed hit:100TP with Fire StoreTP10 doubled by Optic"
            );
            assert_eq!(h.state.pets.player().mp(), baseline.pets.player().mp());
            assert_eq!(
                h.state
                    .round_for_actor(match destination {
                        Target::Enemy(n) => n,
                        _ => panic!(),
                    })
                    .unwrap()
                    .enemy_hp,
                baseline.practice.unwrap().enemy_hp - actual[1]
            );
            return;
        }
        stream.roll(100);
    }
    panic!(
        "actual Coiler never emitted first accuracy miss followed by separate positive second hit"
    );
}

#[test]
fn puppetmaster_feedback_all_tp_and_fire_are_paid_once_in_a_new_receipt_and_continue() {
    let mut h = fixture(15, Frame::Valoredge, &[2409, 2240, 2353]);
    h.preflight_restore(h.checkpoint()).unwrap();
    assert!(h.state.puppetmaster.player.maneuver(0, false));
    h.state.pets.player_mut().grant_tp(2500);
    let mp = h.state.pets.player().mp();
    assert!(old::begin_ready_action(&mut h.state, false).unwrap());
    let paid = h.state.puppetmaster_feedback.player.pending.unwrap();
    assert_eq!(paid.tp, 2500);
    assert_eq!(paid.fire, 1);
    assert_eq!(paid.optic, 2);
    assert_eq!(h.state.pets.player().tp(), 0);
    assert_eq!(h.state.pets.player().mp(), mp);
    assert_eq!(h.state.puppetmaster.player.stacks(0), 0);
    assert!(h.state.puppetmaster.player.pending.is_none());
    assert!(h.state.puppetmaster_effects.player.augment.is_none());
    assert!(h.state.puppetmaster_feedback.player.channel.is_none());
    let checkpoint = h.checkpoint();
    let mut resumed = fixture(15, Frame::Valoredge, &[2409, 2240, 2353]);
    resumed.restore(checkpoint.clone()).unwrap();
    finish(&mut h);
    finish(&mut resumed);
    assert_eq!(h.checkpoint(), resumed.checkpoint());
    assert_eq!(h.state.puppetmaster.player.stacks(0), 0);
    assert!(h.state.puppetmaster_feedback.player.pending.is_none());
    let mut corrupt = checkpoint.clone();
    corrupt
        .puppetmaster_feedback
        .player
        .pending
        .as_mut()
        .unwrap()
        .tp = 1000;
    assert!(resumed.preflight_restore(corrupt.clone()).is_err());
    let mut corrupt = checkpoint.clone();
    corrupt
        .puppetmaster_feedback
        .player
        .pending
        .as_mut()
        .unwrap()
        .key
        .epoch += 1;
    assert!(resumed.preflight_restore(corrupt.clone()).is_err());
}

#[test]
fn puppetmaster_feedback_actual_paid_legacy_channel_is_cancelled_before_same_id_reuse() {
    let mut h = fixture(1, Frame::Valoredge, &[]);
    let destination = target(&h);
    old::begin(&mut h.state, false, Action::Melee, destination).unwrap();
    let old_key = h.state.puppetmaster_feedback.player.channel.unwrap().key;
    let paid = h.checkpoint();
    feedback::retire_target(&mut h.state, destination).unwrap();
    assert!(h.state.pets.player().pending().is_none());
    assert!(h.state.puppetmaster.player.pending.is_none());
    assert!(h.state.puppetmaster_feedback.player.channel.is_none());
    assert!(h.state.pfd_cell(old_key).is_none());
    let replacement = feedback::key(&mut h.state, destination).unwrap().unwrap();
    assert_eq!(replacement.target, old_key.target);
    assert!(replacement.epoch > old_key.epoch);
    assert_eq!(h.state.pets.player().mp(), paid.pets.player().mp());
    assert_eq!(h.state.pets.player().tp(), paid.pets.player().tp());
    let mut stale = h.checkpoint();
    stale.pets = paid.pets;
    stale.puppetmaster = paid.puppetmaster;
    stale.puppetmaster_feedback.player.channel = paid.puppetmaster_feedback.player.channel;
    assert!(
        h.preflight_restore(stale.clone()).is_err(),
        "aligned old PET/PUP channel must not bind the new same-ID incarnation"
    );
}

fn mixed_fixture() -> (Authority, Target) {
    mixed_fixture_with(Frame::Harlequin, 44)
}
fn mixed_fixture_with(frame: Frame, target_profile: u16) -> (Authority, Target) {
    use crate::jobs::{ChangeContext, Job};
    let mut h = fixture(75, frame, &[]);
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
    let owner = crate::nation_mission::finale::COMMANDERS[0];
    let owner_world = physical_authority_tests::fixture_for_opponent(false, true, owner);
    let area = owner_world.state.area.as_ref().unwrap().clone();
    h.state.pets.arrive();
    h.state.puppetmaster.arrive();
    h.state.puppetmaster_effects.arrive();
    h.state.puppetmaster_triggers.arrive();
    h.state.puppetmaster_feedback.arrive();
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
    assert!(level >= 70);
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
fn paid_pet_ws(h: &mut Authority, action: Action, target: Target) {
    h.state.pets.player_mut().grant_tp(1000);
    old::begin(&mut h.state, false, action, target).unwrap();
    assert_eq!(
        h.state.puppetmaster_feedback.player.pending.unwrap().action,
        action as u16
    );
    finish(h);
}
fn actual_master_ws(h: &mut Authority) -> u16 {
    let before = h.state.pets.hostile().hp();
    assert_eq!(h.state.pet_weapon_skill_blocker(Id::RagingFists), None);
    assert!(h.use_pet_weapon_skill(Id::RagingFists).unwrap());
    before - h.state.pets.hostile().hp()
}

fn fusion_fixture() -> (Authority, Target, crate::puppetmaster_feedback::Key) {
    use crate::skillchains::Chain;
    let (mut h, target) = mixed_fixture();
    let baseline = h.state.clone();
    let mut stream = baseline.tactical.skills;
    let mut opened = false;
    for _ in 0..1024 {
        h.state = baseline.clone();
        h.state.tactical.skills = stream;
        paid_pet_ws(&mut h, Action::MagicMortar, target);
        if h.state
            .pfd_key(target)
            .and_then(|k| h.state.pfd_cell(k))
            .is_some_and(|c| c.previous == Some(WsToken::Automaton(404)))
        {
            opened = true;
            break;
        }
        stream.roll(100);
    }
    assert!(
        opened,
        "real MagicMortar never opened its own token/property window"
    );
    elapse(&mut h, 240);
    h.state.tactical.clear();
    h.state.tactical.weapon_skill_return(1000);
    let key = h.state.pfd_key(target).unwrap();
    let baseline = h.state.clone();
    let mut stream = baseline.tactical.skills;
    let mut closed = false;
    for _ in 0..2048 {
        h.state = baseline.clone();
        h.state.tactical.skills = stream;
        let before = h.state.pets.hostile().hp();
        let mut plain = fixture(75, Frame::Harlequin, &[]);
        plain.state = h.state.clone();
        let cell = plain.state.puppetmaster_feedback.find_mut(key).unwrap();
        cell.previous = None;
        cell.properties = Default::default();
        cell.close_age = 0;
        cell.close_remaining = 0;
        cell.steps = 0;
        cell.source = None;
        let ordinary = actual_master_ws(&mut plain);
        let boosted = actual_master_ws(&mut h);
        if h.state
            .pfd_cell(key)
            .is_some_and(|c| c.burst == Some(Chain::Fusion))
        {
            assert!(
                ordinary > 0 && boosted > ordinary,
                "real closing damage must include a separate resisted chain packet"
            );
            assert!(
                boosted < before,
                "recipient must survive for actual burst proof"
            );
            closed = true;
            break;
        }
        stream.roll(100);
    }
    assert!(
        closed,
        "landed RagingFists never closed actual Mortar Liquefaction into Fusion"
    );
    assert_ne!(
        h.state.puppetmaster_feedback.discovered & (1 << (Chain::Fusion as u16 - 1)),
        0
    );
    assert_eq!(
        feedback::burst(&h.state, key, crate::spellbook::Spell::Fire),
        Some((Chain::Fusion, 220))
    );
    (h, target, key)
}

#[test]
fn puppetmaster_feedback_actual_pet_to_master_fusion_deals_chain_damage_and_bursts_paid_fire() {
    let (mut h, target, key) = fusion_fixture();
    // Compare the same actual paid Fire channel with and without its live burst.
    let mut plain = fixture(75, Frame::Harlequin, &[]);
    plain.state = h.state.clone();
    plain
        .state
        .puppetmaster_feedback
        .find_mut(key)
        .unwrap()
        .burst = None;
    plain
        .state
        .puppetmaster_feedback
        .find_mut(key)
        .unwrap()
        .burst_remaining = 0;
    let hp = h.state.pets.hostile().hp();
    old::begin(&mut h.state, false, Action::Fire, target).unwrap();
    old::begin(&mut plain.state, false, Action::Fire, target).unwrap();
    assert!(h.state.puppetmaster_feedback.player.channel.is_some());
    let mp = h.state.pets.player().mp();
    finish(&mut h);
    finish(&mut plain);
    let ordinary = hp - plain.state.pets.hostile().hp();
    let boosted = hp - h.state.pets.hostile().hp();
    assert!(ordinary > 0 && boosted > ordinary);
    assert_eq!(h.state.pets.player().mp(), mp);
    assert_eq!(h.state.pets.player().mp(), plain.state.pets.player().mp());
}

#[test]
fn puppetmaster_feedback_actual_master_to_pet_closes_only_after_minimum_age() {
    use crate::skillchains::Chain;
    let (mut h, target) = mixed_fixture();
    let baseline = h.state.clone();
    let mut stream = baseline.tactical.skills;
    let mut opened = false;
    for _ in 0..2048 {
        h.state = baseline.clone();
        h.state.tactical.skills = stream;
        h.state.tactical.clear();
        h.state.tactical.weapon_skill_return(1000);
        actual_master_ws(&mut h);
        if h.state
            .pfd_key(target)
            .and_then(|k| h.state.pfd_cell(k))
            .is_some_and(|c| c.previous == Some(WsToken::Master(Id::RagingFists)))
        {
            opened = true;
            break;
        }
        stream.roll(100);
    }
    assert!(opened);
    let key = h.state.pfd_key(target).unwrap();
    assert_eq!(h.state.pfd_cell(key).unwrap().close_age, 0);
    let original = h.state.puppetmaster_feedback;
    for _ in 0..8 {
        assert_eq!(
            catalog::predict(
                catalog::master_properties(Id::RagingFists),
                catalog::ws(403).unwrap().properties
            ),
            Some(Chain::Detonation)
        );
    }
    assert_eq!(h.state.puppetmaster_feedback, original);
    elapse(&mut h, 180);
    let baseline = h.state.clone();
    let mut stream = baseline.tactical.skills;
    for _ in 0..1024 {
        h.state = baseline.clone();
        h.state.tactical.skills = stream;
        paid_pet_ws(&mut h, Action::Knockout, target);
        if h.state
            .pfd_cell(key)
            .is_some_and(|c| c.burst == Some(Chain::Detonation))
        {
            assert_eq!(
                feedback::burst(&h.state, key, crate::spellbook::Spell::Aero),
                Some((Chain::Detonation, 220))
            );
            assert_eq!(
                feedback::burst(&h.state, key, crate::spellbook::Spell::Fire),
                None
            );
            assert!(h.state.pets.hostile().alive());
            return;
        }
        stream.roll(100);
    }
    panic!("real Knockout did not close the actual master opening");
}

fn hostile_source(h: &mut Authority) -> Target {
    let owner = h.state.practice.unwrap().opponent.npc_id();
    let (scene, population) = pet_actions::scene(&h.state);
    h.state
        .pets
        .hostile_mut()
        .admit(Admission::called(Owner::Hostile(owner), 44, 1, scene, population).unwrap())
        .unwrap();
    let position = h.state.pets.player().position() + Vec3::X;
    assert!(h
        .state
        .pets
        .hostile_mut()
        .place(scene, population, position, 0.));
    old::reconcile(&mut h.state);
    puppetmaster_effects_actions::reconcile(&mut h.state);
    puppetmaster_triggers_actions::reconcile(&mut h.state);
    feedback::reconcile(&mut h.state).unwrap();
    Target::Friendly(h.state.pets.player().recipient().unwrap())
}

#[test]
fn puppetmaster_feedback_actual_absorbed_melee_is_not_a_miss_and_returns_landed_tp() {
    let mut h = fixture(15, Frame::Valoredge, &[2250]);
    let own = Target::Friendly(h.state.pets.player().recipient().unwrap());
    old::begin(&mut h.state, false, Action::Shield, own).unwrap();
    finish(&mut h);
    assert!(h
        .state
        .pets
        .player()
        .benefit(crate::spellbook::Spell::Stoneskin)
        .spell
        .is_some());
    let target = hostile_source(&mut h);
    old::begin(&mut h.state, true, Action::Melee, target).unwrap();
    let baseline = h.state.clone();
    let mut stream = baseline.tactical.skills;
    for _ in 0..2048 {
        h.state = baseline.clone();
        h.state.tactical.skills = stream;
        finish_as(&mut h, true);
        if h.state.puppetmaster_feedback.hostile.attack_feedback[2] == 1 {
            assert_eq!(h.state.puppetmaster_feedback.hostile.attack_feedback[0], 0);
            assert_eq!(h.state.puppetmaster_feedback.player.defense_feedback[2], 1);
            assert_eq!(h.state.pets.player().hp(), baseline.pets.player().hp());
            assert_eq!(
                h.state.pets.hostile().tp(),
                baseline.pets.hostile().tp() + 100
            );
            return;
        }
        stream.roll(100);
    }
    panic!("actual paid Shield never absorbed a real landed hostile automaton swing");
}

#[test]
fn puppetmaster_feedback_actual_paid_blink_interception_is_defended_and_grants_no_outgoing_tp() {
    let mut h = fixture(15, Frame::Valoredge, &[2411]);
    let amount = h.state.pets.player().hp() * 2 / 3;
    h.state.pets.player_mut().receive_damage(amount);
    assert!(h.state.puppetmaster.player.maneuver(2, false));
    assert!(old::begin_ready_action(&mut h.state, false).unwrap());
    assert_eq!(h.state.pets.player().pending().unwrap().action, 466);
    finish(&mut h);
    assert_eq!(h.state.puppetmaster_effects.player.shadows, 2);
    let target = hostile_source(&mut h);
    for _ in 0..4 {
        elapse(&mut h, 240);
        old::begin(&mut h.state, true, Action::Melee, target).unwrap();
        let baseline = h.state.clone();
        let mut stream = baseline.tactical.skills;
        let mut landed = false;
        for _ in 0..2048 {
            h.state = baseline.clone();
            h.state.tactical.skills = stream;
            finish_as(&mut h, true);
            if h.state.puppetmaster_feedback.hostile.attack_feedback[1]
                > baseline.puppetmaster_feedback.hostile.attack_feedback[1]
            {
                assert_eq!(h.state.pets.player().hp(), baseline.pets.player().hp());
                assert_eq!(h.state.pets.hostile().tp(), baseline.pets.hostile().tp());
                assert_eq!(
                    h.state.puppetmaster_effects.player.shadows,
                    baseline.puppetmaster_effects.player.shadows - 1
                );
                assert_eq!(
                    h.state.puppetmaster_feedback.hostile.attack_feedback[0],
                    baseline.puppetmaster_feedback.hostile.attack_feedback[0]
                );
                return;
            }
            if h.state.puppetmaster_feedback.hostile.attack_feedback[3]
                > baseline.puppetmaster_feedback.hostile.attack_feedback[3]
            {
                landed = true;
                break;
            }
            stream.roll(100);
        }
        assert!(
            landed,
            "ordinary native hit rate never admitted a qualifying Blink roll"
        );
    }
    panic!("actual finite paid Blink stream never intercepted a landed native swing");
}

#[test]
fn puppetmaster_feedback_actual_magic_mortar_cannot_magic_burst_inside_real_fusion() {
    use crate::spellbook::Spell;
    let (mut h, target, key) = fusion_fixture();
    assert_eq!(
        feedback::burst(&h.state, key, Spell::Banish),
        Some((crate::skillchains::Chain::Fusion, 220))
    );
    // Lower only the caster's actual HP so neither branch can hide an unwanted
    // multiplier behind target HP clamping. This is damage, not a resource grant.
    let damage = h.state.pets.player().hp() - 120;
    h.state.pets.player_mut().receive_damage(damage);
    assert!(h.state.pets.hostile().hp() > 120);
    // Keep the actual packet positive so a full resist cannot mask a bad
    // multiplier. Both controls still perform the native resistance check.
    for _ in 0..32 {
        let owner = match h.state.pets.hostile().owner() {
            Some(Owner::Hostile(id)) => id,
            _ => panic!(),
        };
        if crate::campaign_magic::resistance_divisor_with_adjustment(
            h.state.clock.ticks() + 60,
            Spell::Banish,
            owner,
            h.state.pets.player().level(),
            h.state.pets.hostile().level(),
            0,
        ) > 0
        {
            break;
        }
        elapse(&mut h, 1);
    }
    assert!(h.state.pfd_cell(key).unwrap().burst_remaining > 60);
    let mut plain = fixture(75, Frame::Harlequin, &[]);
    plain.state = h.state.clone();
    plain
        .state
        .puppetmaster_feedback
        .find_mut(key)
        .unwrap()
        .burst = None;
    plain
        .state
        .puppetmaster_feedback
        .find_mut(key)
        .unwrap()
        .burst_remaining = 0;
    let before = h.state.pets.hostile().hp();
    paid_pet_ws(&mut h, Action::MagicMortar, target);
    paid_pet_ws(&mut plain, Action::MagicMortar, target);
    let actual = before - h.state.pets.hostile().hp();
    assert!(actual > 0);
    assert_eq!(
        actual,
        before - plain.state.pets.hostile().hp(),
        "a magical weapon skill retains HP/TP/Fire scaling and resistance, but gets no spell burst bonus"
    );
    assert_eq!(h.state.pets.player().tp(), plain.state.pets.player().tp());
    assert_eq!(h.state.pets.player().mp(), plain.state.pets.player().mp());
}

fn dark_caster(h: &mut Authority) {
    use crate::jobs::{ChangeContext, Job};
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
    // Scroll learning uses the actual eligible main job; selecting BLM as
    // support authorizes later casting but does not authorize learning.
    for scroll in [
        crate::spellbook::Scroll::Drain,
        crate::spellbook::Scroll::Aspir,
        crate::spellbook::Scroll::Bio,
    ] {
        let spell = scroll.spell();
        let blocker = h.state.real_scroll_learning_blocker(scroll);
        let known = h.state.real_magic.knows(h.state.career, spell);
        assert!(
            h.state.real_magic.can_learn(h.state.career, spell),
            "learn {spell:?}: blocker={blocker:?}, known={known}, main={:?}",
            h.state.career.main()
        );
        let count = h.state.inventory.count(scroll.item());
        assert!(h.state.inventory.add(scroll.item(), 1));
        assert!(
            h.state
                .real_magic
                .learn_scroll(
                    &mut h.state.career,
                    &mut h.state.inventory,
                    scroll,
                    h.state.journey
                )
                .unwrap(),
            "learn {spell:?}: blocker={blocker:?}, known={known}"
        );
        assert_eq!(
            h.state.inventory.count(scroll.item()),
            count,
            "{spell:?} consumes exactly its real scroll"
        );
        assert!(
            h.state.real_magic.knows(h.state.career, spell),
            "{spell:?} must be learned"
        );
    }
    h.state
        .career
        .change_main(Job::Puppetmaster, context, rules)
        .unwrap();
    assert!(h
        .state
        .career
        .select_support(Some(Job::BlackMage), context)
        .unwrap());
    h.state.real_magic.adopt_support(h.state.career).unwrap();
    for spell in [
        crate::spellbook::Spell::Drain,
        crate::spellbook::Spell::Aspir,
        crate::spellbook::Spell::Bio,
    ] {
        assert!(h.state.real_magic.knows(h.state.career, spell));
        assert!(
            h.state.real_magic.can_cast(h.state.career, spell),
            "{spell:?} must be castable on actual PUP/BLM after main-job scroll learning"
        );
    }
    let caps = h.state.resource_caps();
    assert!(caps.mp >= 80);
    h.state.magic.mana = caps.mp / 2;
    h.state.health.hp = caps.hp - 200;
    sync_player_hp(&mut h.state);
}
fn compression_with_paid_cast(
    spell: crate::spellbook::Spell,
) -> (Authority, Target, crate::puppetmaster_feedback::Key, u16) {
    compression_with_paid_cast_for(spell, false)
}
fn compression_with_paid_cast_for(
    spell: crate::spellbook::Spell,
    npc: bool,
) -> (Authority, Target, crate::puppetmaster_feedback::Key, u16) {
    use crate::skillchains::Chain;
    let (mut h, pet_target) = mixed_fixture_with(Frame::Valoredge, 38);
    dark_caster(&mut h);
    let target = if npc {
        let owner = h.state.practice.unwrap().opponent.npc_id();
        h.state.selected_hostile_pet = None;
        h.state.selected_target = Some(owner);
        Target::Enemy(owner)
    } else {
        pet_target
    };
    let baseline = h.state.clone();
    let mut stream = baseline.tactical.skills;
    let mut opened = false;
    for _ in 0..1024 {
        h.state = baseline.clone();
        h.state.tactical.skills = stream;
        paid_pet_ws(&mut h, Action::ChimeraRipper, target);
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
    let baseline = h.state.clone();
    let mut stream = baseline.tactical.skills;
    for _ in 0..2048 {
        h.state = baseline.clone();
        h.state.tactical.skills = stream;
        h.state.pets.player_mut().grant_tp(1000);
        old::begin(&mut h.state, false, Action::CannibalBlade, target).unwrap();
        let q = h.state.pets.player().pending().unwrap();
        let mp = h.state.magic.mana;
        if npc {
            assert_eq!(h.state.real_spell_blocker(spell), None);
            assert!(h
                .request(Request {
                    sequence: h.next_sequence(),
                    command: Command::CastReal(spell)
                })
                .unwrap());
        } else {
            assert_eq!(h.state.pet_spell_blocker(spell), None);
            assert!(h.begin_pet_spell(spell).unwrap());
        }
        assert!(h.state.magic.mana < mp);
        // Start the real cast during the actual WS windup, so a180-tick Drain
        // can land inside the180-tick burst window without extending that window.
        for _ in 0..q.remaining {
            elapse(&mut h, 1);
            assert!(h.state.real_magic.advance_tick().unwrap().is_none());
        }
        let pending = h.state.pets.player_mut().take_ready_action().unwrap();
        let source = h.state.pets.player();
        assert!(old::impact(&mut h.state, false, source, pending).unwrap());
        let Some(key) = h.state.pfd_key(target) else {
            // A real primary/chain kill retires the lifetime. Try another
            // actual resolution stream instead of resurrecting its key/HP.
            stream.roll(100);
            continue;
        };
        let durable = match target {
            Target::Enemy(id) => h
                .state
                .round_for_actor(id)
                .is_some_and(|r| r.active() && r.enemy_hp > 160),
            Target::Friendly(r) => {
                h.state.pets.hostile().admits(r)
                    && h.state.pets.hostile().hp() > 160
                    && h.state.pets.hostile().mp() > 60
            }
        };
        if durable
            && h.state
                .pfd_cell(key)
                .is_some_and(|c| c.burst == Some(Chain::Compression))
        {
            assert_eq!(
                feedback::burst(&h.state, key, spell),
                Some((Chain::Compression, 220))
            );
            assert!(h.state.real_magic.cast().is_some());
            return (h, target, key, mp);
        }
        stream.roll(100);
    }
    panic!("real ChimeraRipper/CannibalBlade did not create Compression around a paid cast");
}
fn finish_paid_pet_magic(h: &mut Authority) {
    for _ in 0..600 {
        elapse(h, 1);
        if let Some(cast) = h.state.real_magic.advance_tick().unwrap() {
            assert!(pet_offense::resolve_pending_pet_spell(&mut h.state, cast).unwrap());
            return;
        }
    }
    panic!("real paid dark cast did not finish");
}

#[test]
fn puppetmaster_feedback_actual_paid_dark_casts_burst_real_compression_without_free_resources_or_dot_boost(
) {
    use crate::spellbook::Spell;
    for spell in [Spell::Drain, Spell::Aspir, Spell::Bio] {
        let (mut h, _target, key, mp_before_admission) = compression_with_paid_cast(spell);
        positive_cast_stream(&mut h);
        let mut plain = fixture(75, Frame::Valoredge, &[]);
        plain.state = h.state.clone();
        plain
            .state
            .puppetmaster_feedback
            .find_mut(key)
            .unwrap()
            .burst = None;
        plain
            .state
            .puppetmaster_feedback
            .find_mut(key)
            .unwrap()
            .burst_remaining = 0;
        let hp = h.state.pets.hostile().hp();
        let pet_mp = h.state.pets.hostile().mp();
        let master_hp = h.state.health.hp;
        let paid_mp = h.state.magic.mana;
        assert!(paid_mp < mp_before_admission);
        finish_paid_pet_magic(&mut h);
        finish_paid_pet_magic(&mut plain);
        if spell == Spell::Aspir {
            let ordinary = pet_mp - plain.state.pets.hostile().mp();
            let boosted = pet_mp - h.state.pets.hostile().mp();
            assert!(ordinary > 0 && boosted > ordinary);
            assert_eq!(h.state.magic.mana - paid_mp, boosted);
            assert_eq!(plain.state.magic.mana - paid_mp, ordinary);
            assert_eq!(h.state.pets.hostile().hp(), hp);
            assert_eq!(h.state.health.hp, master_hp);
        } else {
            let ordinary = hp - plain.state.pets.hostile().hp();
            let boosted = hp - h.state.pets.hostile().hp();
            assert!(ordinary > 0 && boosted > ordinary);
            assert_eq!(h.state.magic.mana, paid_mp);
            assert_eq!(plain.state.magic.mana, paid_mp);
            if spell == Spell::Drain {
                let room = h.state.resource_caps().hp - master_hp;
                assert_eq!(h.state.health.hp - master_hp, boosted.min(room));
                assert_eq!(plain.state.health.hp - master_hp, ordinary);
            } else {
                assert_eq!(h.state.health.hp, master_hp);
                assert_eq!(h.state.pets.hostile().dot_spell(), Some(Spell::Bio));
                assert_eq!(
                    h.state.pets.hostile().dot_remaining(),
                    plain.state.pets.hostile().dot_remaining()
                );
                let after = h.state.pets.hostile().hp();
                let plain_after = plain.state.pets.hostile().hp();
                elapse(&mut h, 180);
                elapse(&mut plain, 180);
                let pulse = after - h.state.pets.hostile().hp();
                let ordinary_pulse = plain_after - plain.state.pets.hostile().hp();
                assert!(pulse > 0);
                assert_eq!(
                    pulse, ordinary_pulse,
                    "only Bio's initial direct hit bursts"
                );
            }
        }
    }
}

#[test]
fn puppetmaster_feedback_resistance_signs_and_seven_existing_damage_elements_remain_correct() {
    use crate::{skillchains::Chain, spellbook::Spell};
    let (mut h, target, key, _) = compression_with_paid_cast(Spell::Drain);
    let before = h.checkpoint();
    for (spell, chain) in [
        (Spell::Fire, Chain::Liquefaction),
        (Spell::Blizzard, Chain::Induration),
        (Spell::Aero, Chain::Detonation),
        (Spell::Stone, Chain::Scission),
        (Spell::Thunder, Chain::Impaction),
        (Spell::Water, Chain::Reverberation),
        (Spell::Banish, Chain::Transfixion),
    ] {
        // Isolated pure-query mapping coverage; actual paid dark/fire producers
        // and their native windows are covered independently above.
        let mut query = h.state.clone();
        let cell = query.puppetmaster_feedback.find_mut(key).unwrap();
        cell.burst = Some(chain);
        cell.burst_remaining = 180;
        assert_eq!(feedback::burst(&query, key, spell), Some((chain, 220)));
    }
    assert_eq!(h.checkpoint(), before);
    let fire_before = feedback::spell_adjustment(&h.state, false, Spell::Fire, target);
    assert!(h
        .state
        .pet_effects
        .apply_enspell_weakness(h.state.pets.hostile(), Spell::EnblizzardII));
    let weakness = h
        .state
        .pet_effects
        .magic_resistance_bonus(h.state.pets.hostile(), Spell::Fire);
    assert!(weakness > 0);
    assert_eq!(
        feedback::spell_adjustment(&h.state, false, Spell::Fire, target),
        fire_before + weakness,
        "positive PET weakness raises actual hit threshold"
    );
    let npc = Target::Enemy(0x010650bd); // authored native bomb Fire resistance+15
    let resistance = crate::complete_magic::resistance_adjustment(
        h.state.real_magic.complete_effects(),
        0x010650bd,
        Spell::Fire,
    );
    assert!(resistance > 0);
    let no_target = feedback::spell_adjustment(&h.state, false, Spell::Fire, Target::Enemy(0));
    assert_eq!(
        feedback::spell_adjustment(&h.state, false, Spell::Fire, npc),
        no_target - resistance,
        "positive catalog resistance lowers actual hit threshold"
    );
}

fn positive_cast_stream(h: &mut Authority) {
    for _ in 0..1024 {
        let mut probe = h.state.tactical.skills;
        if probe.percentile() <= 5 {
            return;
        }
        h.state.tactical.skills.roll(100);
    }
    panic!("no positive native resistance stream");
}
fn finish_paid_npc_magic(h: &mut Authority) {
    for _ in 0..600 {
        elapse(h, 1);
        if let Some(cast) = h.state.real_magic.advance_tick().unwrap() {
            let hit = apply_control_spell(&mut h.state, cast).unwrap();
            assert!(hit);
            assert!(h.state.real_magic.resolve(hit).unwrap());
            pet_actions::settle_lifecycle(&mut h.state).unwrap();
            return;
        }
    }
    panic!("actual paid NPC dark cast did not finish");
}
#[test]
fn puppetmaster_feedback_actual_paid_master_drain_bursts_native_npc_compression() {
    use crate::spellbook::Spell;
    let (mut h, target, key, mp_before_admission) =
        compression_with_paid_cast_for(Spell::Drain, true);
    positive_cast_stream(&mut h);
    let Target::Enemy(owner) = target else {
        panic!()
    };
    assert!(h
        .state
        .round_for_actor(owner)
        .unwrap()
        .enemy_reference()
        .is_some());
    let mut plain = fixture(75, Frame::Valoredge, &[]);
    plain.state = h.state.clone();
    plain
        .state
        .puppetmaster_feedback
        .find_mut(key)
        .unwrap()
        .burst = None;
    plain
        .state
        .puppetmaster_feedback
        .find_mut(key)
        .unwrap()
        .burst_remaining = 0;
    let hp = h.state.round_for_actor(owner).unwrap().enemy_hp;
    let master_hp = h.state.health.hp;
    let paid_mp = h.state.magic.mana;
    assert!(paid_mp < mp_before_admission);
    finish_paid_npc_magic(&mut h);
    finish_paid_npc_magic(&mut plain);
    let boosted = hp - h.state.round_for_actor(owner).unwrap().enemy_hp;
    let ordinary = hp - plain.state.round_for_actor(owner).unwrap().enemy_hp;
    assert!(ordinary > 0 && boosted > ordinary);
    let room = h.state.resource_caps().hp - master_hp;
    assert_eq!(h.state.health.hp - master_hp, boosted.min(room));
    assert_eq!(plain.state.health.hp - master_hp, ordinary);
    assert_eq!(h.state.magic.mana, paid_mp);
    assert_eq!(plain.state.magic.mana, paid_mp);
}
