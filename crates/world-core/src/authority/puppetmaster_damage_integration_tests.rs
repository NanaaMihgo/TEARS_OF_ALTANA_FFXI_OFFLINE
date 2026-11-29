//! Independent PDM typed damage, actual contact and persistence evidence.
//! These private fixtures do not admit PUP through the ordinary job surface.
use super::*;
use super::{
    puppetmaster_actions as old, puppetmaster_circuits_actions as circuits,
    puppetmaster_damage_actions as damage, puppetmaster_feedback_actions as feedback,
};
use crate::{
    pets::{Admission, Owner, Target},
    puppetmaster::{Ability, Action, Frame, Head},
    puppetmaster_damage::{
        DamageFlavor, IncomingV2, PacketRole, PhysicalForm, SteamFamily, SteamMemory,
    },
    puppetmaster_effects::{AttackKind, DamageKind, Incoming},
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
    h.state.puppetmaster_damage.adopt();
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
    damage::reconcile(&mut h.state);
    h.state.selected_target = Some(enemy);
    assert!(h.use_puppetmaster_ability(Ability::Deploy).unwrap());
    feedback::reconcile(&mut h.state).unwrap();
    circuits::reconcile(&mut h.state).unwrap();
    damage::reconcile(&mut h.state);
    h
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
        damage::tick(&mut h.state).unwrap();
    }
}
pub(super) fn native_fixture(
    frame: Frame,
    target_profile: u16,
    attachments: &[u16],
) -> (Authority, Target) {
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
    h.state.puppetmaster_damage.arrive();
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
    damage::reconcile(&mut h.state);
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
    assert_eq!(h.state.pets.player().pending().unwrap().action, action);
}
fn own(h: &Authority) -> Target {
    Target::Friendly(h.state.pets.player().recipient().unwrap())
}
fn recover(h: &mut Authority) {
    let ticks = h.state.pets.player().recovery();
    elapse(h, ticks);
}
fn hit(
    h: &mut Authority,
    flavor: DamageFlavor,
    kind: DamageKind,
    amount: u16,
) -> crate::puppetmaster_feedback::DamageOutcome {
    let p = h.state.pets.player();
    let typed = IncomingV2 {
        base: Incoming {
            attack: if kind == DamageKind::Magical {
                AttackKind::Spell
            } else {
                AttackKind::Melee
            },
            event: h.state.clock.ticks() + 1,
            source: Some(Target::Enemy(h.state.practice.unwrap().opponent.npc_id())),
            action: 1,
            kind,
            amount,
            area: false,
            retaliation: false,
        },
        flavor,
        role: PacketRole::Primary,
    };
    pet_actions::apply_pet_damage_outcome_v2(&mut h.state, p, typed).unwrap()
}

#[test]
fn puppetmaster_damage_steam_commits_four_families_per_packet_crosses_sources_and_unknown_resets() {
    use crate::skillchains::Element;
    let mut h = fixture(75, Frame::Valoredge, &[2414, 2353]);
    assert!(h.state.puppetmaster.player.maneuver(5, false));
    damage::reconcile(&mut h.state);
    let baseline = h.state.clone();
    for (a, b, family) in [
        (
            DamageFlavor::Physical(PhysicalForm::Slashing),
            DamageFlavor::Physical(PhysicalForm::Slashing),
            SteamFamily::Slashing,
        ),
        (
            DamageFlavor::Physical(PhysicalForm::Piercing),
            DamageFlavor::Physical(PhysicalForm::Piercing),
            SteamFamily::Piercing,
        ),
        (
            DamageFlavor::Physical(PhysicalForm::Blunt),
            DamageFlavor::Physical(PhysicalForm::HandToHand),
            SteamFamily::Blunt,
        ),
        (
            DamageFlavor::Magical(Some(Element::Fire)),
            DamageFlavor::Magical(Some(Element::Ice)),
            SteamFamily::Magic,
        ),
    ] {
        h.state = baseline.clone();
        let kind = if family == SteamFamily::Magic {
            DamageKind::Magical
        } else {
            DamageKind::Physical
        };
        assert_eq!(hit(&mut h, a, kind, 100).actual, 100);
        assert_eq!(hit(&mut h, b, kind, 100).actual, 100);
        assert_eq!(
            h.state.puppetmaster_damage.player.steam,
            Some(SteamMemory { family, count: 2 })
        );
        let before = h.checkpoint();
        let p = h.state.pets.player();
        let typed = IncomingV2 {
            base: Incoming {
                attack: AttackKind::Unknown,
                event: h.state.clock.ticks() + 1,
                source: None,
                action: 0,
                kind,
                amount: 100,
                area: true,
                retaliation: true,
            },
            flavor: b,
            role: PacketRole::Retaliation,
        };
        for _ in 0..8 {
            assert_eq!(damage::preview(&h.state, p, typed), 67);
        }
        assert_eq!(
            h.checkpoint(),
            before,
            "preview never trains or consumes source state"
        );
        assert_eq!(
            pet_actions::apply_pet_damage_outcome_v2(&mut h.state, p, typed)
                .unwrap()
                .actual,
            67,
            "third victim packet qualifies even across attackers, roles and the same tick event"
        );
        assert_eq!(
            h.state.puppetmaster_damage.player.steam,
            Some(SteamMemory { family, count: 3 })
        );
        assert_eq!(
            hit(&mut h, DamageFlavor::Unknown, DamageKind::Physical, 1).actual,
            1
        );
        assert!(h.state.puppetmaster_damage.player.steam.is_none());
    }
    h.state = baseline;
    hit(
        &mut h,
        DamageFlavor::Physical(PhysicalForm::Blunt),
        DamageKind::Physical,
        20,
    );
    hit(
        &mut h,
        DamageFlavor::Physical(PhysicalForm::Blunt),
        DamageKind::Physical,
        20,
    );
    let memory = h.state.puppetmaster_damage.player.steam;
    assert_eq!(
        hit(&mut h, DamageFlavor::Unknown, DamageKind::Periodic, 1).actual,
        1
    );
    assert_eq!(h.state.puppetmaster_damage.player.steam, memory);
    assert_eq!(
        hit(&mut h, DamageFlavor::Unknown, DamageKind::Physical, 0).actual,
        0
    );
    assert_eq!(h.state.puppetmaster_damage.player.steam, memory);
    hit(
        &mut h,
        DamageFlavor::Physical(PhysicalForm::Piercing),
        DamageKind::Physical,
        20,
    );
    assert_eq!(
        h.state.puppetmaster_damage.player.steam,
        Some(SteamMemory {
            family: SteamFamily::Piercing,
            count: 1
        })
    );
    hit(
        &mut h,
        DamageFlavor::Breath(Some(Element::Fire)),
        DamageKind::Magical,
        1,
    );
    assert!(h.state.puppetmaster_damage.player.steam.is_none());
}

#[test]
fn puppetmaster_damage_actual_native_blunt_incoming_trains_and_reduces_the_third_hp_packet() {
    let (mut h, _) = native_fixture(Frame::Valoredge, 44, &[2414, 2238, 2353]);
    h.state.pets.hostile_mut().release().unwrap();
    pet_actions::settle_lifecycle(&mut h.state).unwrap();
    assert!(h.state.puppetmaster.player.maneuver(5, false));
    assert!(h.state.puppetmaster.player.maneuver(0, false));
    damage::reconcile(&mut h.state);
    let enemy = h.state.practice.unwrap().opponent.npc_id();
    let target = Target::Enemy(enemy);
    begin_timed(&mut h, 460, target);
    finish(&mut h);
    assert_eq!(
        pet_actions::defender(&h.state, enemy).unwrap().recipient(),
        h.state.pets.player().recipient()
    );
    let mut positives = 0;
    for _ in 0..1400 {
        let before = h.state.clone();
        let hp = before.pets.player().hp();
        h.advance(1. / 60.).unwrap();
        let actual = hp.saturating_sub(h.state.pets.player().hp());
        if actual == 0 {
            continue;
        }
        positives += 1;
        assert_eq!(
            h.state.puppetmaster_damage.player.steam,
            Some(SteamMemory {
                family: SteamFamily::Blunt,
                count: positives.min(3)
            })
        );
        if positives == 3 {
            let committed = h.state.clone();
            h.state = before;
            h.state.puppetmaster_damage.player.steam = None;
            h.advance(1. / 60.).unwrap();
            let control = hp - h.state.pets.player().hp();
            assert_eq!(actual, old::percent(control, 67));
            assert!(actual < control);
            h.state = committed;
            return;
        }
    }
    panic!("actual native Rojgnoj packets never supplied three positive hits to the automaton");
}

#[test]
fn puppetmaster_damage_steam_precedes_schurzen_and_burns_one_finite_pool_without_training_absorption(
) {
    use crate::{pets::Benefit, spellbook::Spell};
    let mut h = fixture(75, Frame::Valoredge, &[2414, 2350, 2353]);
    for element in [5, 3] {
        assert!(h.state.puppetmaster.player.maneuver(element, false));
    }
    damage::reconcile(&mut h.state);
    for _ in 0..2 {
        hit(
            &mut h,
            DamageFlavor::Physical(PhysicalForm::Blunt),
            DamageKind::Physical,
            20,
        );
    }
    let base = h.state.clone();
    h.state.pets.player_mut().apply_benefit(Benefit {
        spell: Some(Spell::Stoneskin),
        remaining: crate::stoneskin::DURATION.into(),
        pool: 100,
    });
    assert_eq!(
        hit(
            &mut h,
            DamageFlavor::Physical(PhysicalForm::Blunt),
            DamageKind::Physical,
            100
        )
        .actual,
        0
    );
    assert_eq!(h.state.pets.player().benefit(Spell::Stoneskin).pool, 33);
    assert_eq!(h.state.puppetmaster_damage.player.steam.unwrap().count, 2);
    assert_eq!(
        hit(
            &mut h,
            DamageFlavor::Physical(PhysicalForm::Blunt),
            DamageKind::Physical,
            100
        )
        .actual,
        34
    );
    assert_eq!(h.state.pets.player().benefit(Spell::Stoneskin).pool, 0);
    assert_eq!(h.state.puppetmaster_damage.player.steam.unwrap().count, 3);
    h.state = base;
    let cost = h.state.pets.player().hp() - 30;
    h.state.pets.player_mut().receive_damage(cost);
    assert_eq!(
        hit(
            &mut h,
            DamageFlavor::Physical(PhysicalForm::Blunt),
            DamageKind::Physical,
            40
        )
        .actual,
        26
    );
    assert_eq!(h.state.pets.player().hp(), 4);
    assert_eq!(
        h.state.puppetmaster.player.stacks(3),
        1,
        "post-Steam nonlethal damage must not spend Schurzen's Earth"
    );
}

#[test]
fn puppetmaster_damage_actual_converter_cost_and_blink_interception_do_not_change_steam_history() {
    let mut h = fixture(75, Frame::Stormwaker, &[2414, 2267]);
    assert!(h.state.puppetmaster.player.maneuver(5, false));
    damage::reconcile(&mut h.state);
    for _ in 0..2 {
        hit(
            &mut h,
            DamageFlavor::Physical(PhysicalForm::Blunt),
            DamageKind::Physical,
            20,
        );
    }
    let memory = h.state.puppetmaster_damage.player.steam;
    let mp = h.state.pets.player().mp();
    h.state.pets.player_mut().spend_mp(mp);
    let self_target = own(&h);
    begin_timed(&mut h, 464, self_target);
    assert_eq!(h.state.puppetmaster_damage.player.steam, memory);
    finish(&mut h);
    assert_eq!(h.state.puppetmaster_damage.player.steam, memory);
    let mut h = fixture(75, Frame::Harlequin, &[2414, 2411]);
    assert!(h.state.puppetmaster.player.maneuver(5, false));
    assert!(h.state.puppetmaster.player.maneuver(2, false));
    damage::reconcile(&mut h.state);
    for _ in 0..2 {
        hit(
            &mut h,
            DamageFlavor::Physical(PhysicalForm::Blunt),
            DamageKind::Physical,
            20,
        );
    }
    let memory = h.state.puppetmaster_damage.player.steam;
    let cap = old::effective_caps(&h.state, h.state.pets.player()).hp;
    let cost = h.state.pets.player().hp() - (cap / 2 - 1);
    h.state.pets.player_mut().receive_damage(cost);
    assert!(puppetmaster_triggers_actions::begin_ready_action(&mut h.state, false).unwrap());
    assert_eq!(h.state.pets.player().pending().unwrap().action, 466);
    finish(&mut h);
    assert_eq!(
        h.state.puppetmaster_effects.player.shadows, 2,
        "the real PAX receipt must reach its impact dispatcher under PFD/PCT/PDM adoption"
    );
    assert!(pet_actions::target_position(
        &h.state,
        Target::Enemy(h.state.practice.unwrap().opponent.npc_id())
    )
    .is_some());
    assert_eq!(h.state.puppetmaster_damage.player.steam, memory);
    for _ in 0..16 {
        let before = h.state.puppetmaster_damage.player.steam;
        let outcome = hit(
            &mut h,
            DamageFlavor::Physical(PhysicalForm::Blunt),
            DamageKind::Physical,
            20,
        );
        if outcome.intercepted {
            assert_eq!(outcome.actual, 0);
            assert_eq!(h.state.puppetmaster_damage.player.steam, before);
            return;
        }
        assert!(
            outcome.actual > 0,
            "a failed Blink draw must resolve its actual typed hit before the next finite-pool attempt"
        );
    }
    panic!("paid finite Blink never supplied its real interception branch");
}

fn paid_normal(h: &mut Authority, action: Action, target: Target) {
    old::begin(&mut h.state, false, action, target).unwrap();
    assert_eq!(
        h.state.pets.player().pending().unwrap().action,
        action as u16
    );
    finish(h);
}
#[test]
fn puppetmaster_damage_smoke_applies_once_after_real_melee_and_ranged_conversion_with_real_misses()
{
    for action in [Action::Melee, Action::Ranged] {
        let (frame, smoke_ids, plain_ids) = if action == Action::Melee {
            (Frame::Valoredge, vec![2329, 2353], vec![2353])
        } else {
            (Frame::Sharpshot, vec![2329, 2247, 2353], vec![2247, 2353])
        };
        let (mut smoke, target) = native_fixture(frame, 44, &smoke_ids);
        let (mut plain, plain_target) = native_fixture(frame, 44, &plain_ids);
        for h in [&mut smoke, &mut plain] {
            for _ in 0..120 {
                h.state.puppetmaster.award_skill(1, 75);
            }
            assert!(
                h.state.tactical.skills.enabled(),
                "paired thresholds require the actually adopted saved SKL1 stream"
            );
            assert!(h.state.puppetmaster.player.maneuver(7, false));
            damage::reconcile(&mut h.state);
        }
        let p = smoke.state.pets.player();
        let raw = pet_actions::fighter_without_smoke_accuracy(&smoke.state, p).unwrap();
        let actual = pet_actions::fighter_with_effects(&smoke.state, p).unwrap();
        assert_eq!(actual.accuracy, old::percent(raw.accuracy, 95));
        let control =
            pet_actions::fighter_with_effects(&plain.state, plain.state.pets.player()).unwrap();
        assert_eq!(actual.evasion, control.evasion + 10);
        assert_eq!(damage::smoke_accuracy(&smoke.state, p, 100), 95);
        assert_eq!(damage::smoke_evasion(&smoke.state, p, 100), 110);
        let defender =
            pet_actions::fighter_with_effects(&smoke.state, smoke.state.pets.hostile()).unwrap();
        let accuracy = |host: &Authority| {
            let p = host.state.pets.player();
            let mut value = pet_actions::fighter_without_smoke_accuracy(&host.state, p)
                .unwrap()
                .accuracy;
            if action == Action::Ranged {
                let book = host.state.puppetmaster;
                value = value
                    .saturating_sub(crate::physical::skill_accuracy(book.skill(
                        0,
                        p.level(),
                        old::merits(&host.state),
                    )))
                    .saturating_add(crate::physical::skill_accuracy(book.skill(
                        1,
                        p.level(),
                        old::merits(&host.state),
                    )));
                value += 20;
            }
            damage::smoke_accuracy(&host.state, p, value)
        };
        let smoke_rate = crate::melee_skills::hit_rate(
            accuracy(&smoke),
            defender.evasion,
            p.level(),
            defender.level,
        );
        let plain_rate = crate::melee_skills::hit_rate(
            accuracy(&plain),
            defender.evasion,
            p.level(),
            defender.level,
        );
        assert!(
            smoke_rate < plain_rate,
            "{action:?} must have distinct real pre-roll thresholds: {smoke_rate}/{plain_rate}"
        );
        let a = smoke.state.clone();
        let b = plain.state.clone();
        let mut stream = a.tactical.skills;
        for _ in 0..4096 {
            smoke.state = a.clone();
            plain.state = b.clone();
            smoke.state.tactical.skills = stream;
            plain.state.tactical.skills = stream;
            let hp = smoke.state.pets.hostile().hp();
            paid_normal(&mut smoke, action, target);
            paid_normal(&mut plain, action, plain_target);
            if smoke.state.pets.hostile().hp() == hp && plain.state.pets.hostile().hp() < hp {
                break;
            }
            stream.roll(100);
        }
        assert_eq!(smoke.state.pets.hostile().hp(), a.pets.hostile().hp());
        assert!(
            plain.state.pets.hostile().hp() < b.pets.hostile().hp(),
            "a real paired threshold must expose Smoke's accuracy tradeoff"
        );
    }
}

fn track_tp(h: &mut Authority) {
    use crate::jobs::{ChangeContext, Job};
    let c = ChangeContext {
        at_job_change_location: true,
        alive: true,
        ..Default::default()
    };
    let rules = crate::job_content::rules_for(h.state.career).unwrap();
    h.state
        .career
        .change_main(Job::DarkKnight, c, rules)
        .unwrap();
    h.state
        .career
        .change_main(Job::Puppetmaster, c, rules)
        .unwrap();
    h.state
        .career
        .select_support(Some(Job::DarkKnight), c)
        .unwrap();
    assert!(dark_knight_tracks_tp(h.state.career));
}
#[test]
fn puppetmaster_damage_actual_ordinary_and_coiler_volt_use_saved_draws_and_add_no_extra_tp() {
    let (mut h, _) = native_fixture(Frame::Valoredge, 44, &[2255, 2413, 2353]);
    let (mut control, _) = native_fixture(Frame::Valoredge, 44, &[2413, 2353]);
    for host in [&mut h, &mut control] {
        assert!(host.state.puppetmaster.player.maneuver(4, false));
        track_tp(host);
        damage::reconcile(&mut host.state);
    }
    let enemy = h.state.practice.unwrap().opponent.npc_id();
    let target = Target::Enemy(enemy);
    let mut proc = false;
    let mut nonproc = false;
    let mut coiler = false;
    assert_eq!(h.state.puppetmaster_damage.player.volt_rng, 0);
    assert_eq!(
        pet_actions::fighter_with_effects(&h.state, h.state.pets.player())
            .unwrap()
            .attack,
        pet_actions::fighter_with_effects(&control.state, control.state.pets.player())
            .unwrap()
            .attack,
        "adopted Volt supplies no old flat ATK"
    );
    for iteration in 0..64 {
        recover(&mut h);
        recover(&mut control);
        let a = h.state.clone();
        let b = control.state.clone();
        let mut stream = a.tactical.skills;
        let mut selected = false;
        let mut extra = 0;
        let mut gain = 0;
        for _ in 0..4096 {
            h.state = a.clone();
            control.state = b.clone();
            h.state.tactical.skills = stream;
            control.state.tactical.skills = stream;
            let hp = h.state.practice.unwrap().enemy_hp;
            let plain_hp = control.state.practice.unwrap().enemy_hp;
            paid_normal(&mut h, Action::Melee, target);
            paid_normal(&mut control, Action::Melee, target);
            gain = control
                .state
                .pets
                .player()
                .tp()
                .saturating_sub(b.pets.player().tp());
            if control.state.practice.unwrap().enemy_hp < plain_hp && (iteration > 0 || gain == 200)
            {
                extra = (hp - h.state.practice.unwrap().enemy_hp)
                    .saturating_sub(plain_hp - control.state.practice.unwrap().enemy_hp);
                selected = true;
                break;
            }
            stream.roll(100);
        }
        assert!(
            selected,
            "a genuine paid Coiler pair/positive ordinary contact must be reachable"
        );
        let before = a.puppetmaster_damage.player.volt_rng;
        let after = h.state.puppetmaster_damage.player.volt_rng;
        assert_ne!(
            after, before,
            "a committed positive ordinary HP contact draws the next saved Volt value"
        );
        proc |= extra > 0;
        nonproc |= extra == 0;
        coiler |= gain == 200;
        if gain > 0 && a.pets.player().tp() + gain < 3000 {
            let mut expected = a.puppetmaster_damage.player;
            for _ in 0..gain / 100 {
                expected.roll_percent(
                    [10, 20, 35, 50][usize::from(a.puppetmaster.player.stacks(4).min(3))],
                );
            }
            assert_eq!(
                after, expected.volt_rng,
                "each genuine ordinary/Coiler hit consumes exactly its own draw"
            );
        }
        assert_eq!(h.state.pets.player().tp(), control.state.pets.player().tp());
        assert_eq!(
            enemy_tp::amount(&h.state, target),
            enemy_tp::amount(&control.state, target),
            "added Lightning grants no extra native NPC TP"
        );
        assert_eq!(
            h.state.tactical.skills, control.state.tactical.skills,
            "Volt uses its independent persisted stream"
        );
        if proc && nonproc && coiler {
            return;
        }
    }
    panic!(
        "actual ordinary/Coiler coverage missing: proc={proc}, nonproc={nonproc}, coiler={coiler}, rng={}, tp={}, foe_hp={}",
        h.state.puppetmaster_damage.player.volt_rng,
        h.state.pets.player().tp(),
        h.state.practice.unwrap().enemy_hp
    );
}

#[test]
fn puppetmaster_damage_smoke_evasion_changes_real_native_incoming_hit_before_damage() {
    let (mut smoke, _) = native_fixture(Frame::Valoredge, 44, &[2329, 2353, 2238, 2246, 2249]);
    let (mut plain, _) = native_fixture(Frame::Valoredge, 44, &[2353, 2238, 2246, 2249]);
    let enemy = smoke.state.practice.unwrap().opponent.npc_id();
    for host in [&mut smoke, &mut plain] {
        host.state.pets.hostile_mut().release().unwrap();
        pet_actions::settle_lifecycle(&mut host.state).unwrap();
        assert!(host.state.puppetmaster.player.maneuver(0, false));
        damage::reconcile(&mut host.state);
        begin_timed(host, 460, Target::Enemy(enemy));
        finish(host);
        for element in [7, 2, 2] {
            assert!(host.state.puppetmaster.player.maneuver(element, false));
        }
        assert_eq!(host.state.puppetmaster.player.stacks(7), 1);
        assert_eq!(host.state.puppetmaster.player.stacks(2), 2);
        assert_eq!(host.state.puppetmaster.player.overload, 0);
        assert!(host.state.tactical.skills.enabled());
        assert_eq!(
            pet_actions::defender(&host.state, enemy)
                .unwrap()
                .recipient(),
            host.state.pets.player().recipient()
        );
    }
    for _ in 0..240 {
        if smoke.state.practice.unwrap().enemy_swing == Some(14) {
            break;
        }
        smoke.advance(1. / 60.).unwrap();
        plain.advance(1. / 60.).unwrap();
    }
    assert_eq!(smoke.state.practice.unwrap().enemy_swing, Some(14));
    assert_eq!(plain.state.practice.unwrap().enemy_swing, Some(14));
    let attacker = crate::physical::enemy(&smoke.state, smoke.state.practice.unwrap());
    let smoke_fighter =
        pet_actions::fighter_with_effects(&smoke.state, smoke.state.pets.player()).unwrap();
    let plain_fighter =
        pet_actions::fighter_with_effects(&plain.state, plain.state.pets.player()).unwrap();
    let smoke_rate = crate::melee_skills::hit_rate(
        attacker.accuracy,
        smoke_fighter.evasion,
        attacker.level,
        smoke_fighter.level,
    );
    let plain_rate = crate::melee_skills::hit_rate(
        attacker.accuracy,
        plain_fighter.evasion,
        attacker.level,
        plain_fighter.level,
    );
    assert!(
        smoke_rate < plain_rate,
        "actual incoming thresholds must differ: {smoke_rate}/{plain_rate}"
    );
    let a = smoke.state.clone();
    let b = plain.state.clone();
    let mut stream = a.tactical.skills;
    for _ in 0..4096 {
        smoke.state = a.clone();
        plain.state = b.clone();
        smoke.state.tactical.skills = stream;
        plain.state.tactical.skills = stream;
        let hp = smoke.state.pets.player().hp();
        smoke.advance(1. / 60.).unwrap();
        plain.advance(1. / 60.).unwrap();
        if smoke.state.pets.player().hp() == hp && plain.state.pets.player().hp() < hp {
            return;
        }
        stream.roll(100);
    }
    panic!("actual native incoming consumer never exposed Smoke's pre-roll evasion bonus");
}

#[test]
fn puppetmaster_damage_volt_refuses_real_miss_absorbed_ranged_ws_bash_and_spell_contacts_without_draws(
) {
    use crate::{pets::Benefit, spellbook::Spell};
    let (mut h, target) = native_fixture(Frame::Valoredge, 44, &[2255]);
    let baseline = h.state.clone();
    let mut stream = baseline.tactical.skills;
    let mut missed = false;
    for _ in 0..2048 {
        h.state = baseline.clone();
        h.state.tactical.skills = stream;
        let hp = h.state.pets.hostile().hp();
        paid_normal(&mut h, Action::Melee, target);
        if h.state.pets.hostile().hp() == hp {
            assert_eq!(h.state.puppetmaster_damage.player.volt_rng, 0);
            missed = true;
            break;
        }
        stream.roll(100);
    }
    assert!(missed);
    h.state = baseline.clone();
    h.state.pets.hostile_mut().apply_benefit(Benefit {
        spell: Some(Spell::Stoneskin),
        remaining: crate::stoneskin::DURATION.into(),
        pool: 350,
    });
    let absorbed = h.state.clone();
    let mut stream = absorbed.tactical.skills;
    let mut landed = false;
    for _ in 0..2048 {
        h.state = absorbed.clone();
        h.state.tactical.skills = stream;
        paid_normal(&mut h, Action::Melee, target);
        if h.state.pets.hostile().benefit(Spell::Stoneskin).pool < 350 {
            assert_eq!(h.state.pets.hostile().hp(), absorbed.pets.hostile().hp());
            assert_eq!(h.state.puppetmaster_damage.player.volt_rng, 0);
            landed = true;
            break;
        }
        stream.roll(100);
    }
    assert!(landed);
    for ws in [false, true] {
        h.state = baseline.clone();
        if ws {
            h.state.pets.player_mut().grant_tp(1000);
            old::begin(&mut h.state, false, Action::ChimeraRipper, target).unwrap();
        } else {
            begin_timed(&mut h, 469, target);
        }
        let paid = h.state.clone();
        let mut stream = paid.tactical.skills;
        let mut positive = false;
        for _ in 0..2048 {
            h.state = paid.clone();
            h.state.tactical.skills = stream;
            let hp = h.state.pets.hostile().hp();
            finish(&mut h);
            if h.state.pets.hostile().hp() < hp {
                assert_eq!(h.state.puppetmaster_damage.player.volt_rng, 0);
                positive = true;
                break;
            }
            stream.roll(100);
        }
        assert!(positive, "the actual excluded paid action must land");
    }
    let (mut ranged, target) = native_fixture(Frame::Sharpshot, 44, &[2255]);
    for _ in 0..150 {
        ranged.state.puppetmaster.award_skill(1, 75);
    }
    let baseline = ranged.state.clone();
    let mut stream = baseline.tactical.skills;
    let mut positive = false;
    for _ in 0..2048 {
        ranged.state = baseline.clone();
        ranged.state.tactical.skills = stream;
        let hp = ranged.state.pets.hostile().hp();
        paid_normal(&mut ranged, Action::Ranged, target);
        if ranged.state.pets.hostile().hp() < hp {
            assert_eq!(ranged.state.puppetmaster_damage.player.volt_rng, 0);
            positive = true;
            break;
        }
        stream.roll(100);
    }
    assert!(positive);
    let (mut caster, target) = native_fixture(Frame::Stormwaker, 44, &[2255]);
    for _ in 0..32 {
        if crate::campaign_magic::resistance_divisor_with_adjustment(
            caster.state.clock.ticks() + u64::from(Action::Fire.windup()),
            Spell::Fire,
            0,
            caster.state.pets.player().level(),
            caster.state.pets.hostile().level(),
            feedback::spell_adjustment(&caster.state, false, Spell::Fire, target),
        ) > 0
        {
            break;
        }
        elapse(&mut caster, 1);
    }
    let hp = caster.state.pets.hostile().hp();
    let mp = caster.state.pets.player().mp();
    paid_normal(&mut caster, Action::Fire, target);
    assert!(caster.state.pets.player().mp() < mp);
    assert!(caster.state.pets.hostile().hp() < hp);
    assert_eq!(caster.state.puppetmaster_damage.player.volt_rng, 0);
}
