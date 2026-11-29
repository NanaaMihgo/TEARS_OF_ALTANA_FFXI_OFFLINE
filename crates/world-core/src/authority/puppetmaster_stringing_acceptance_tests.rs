//! Actual command/impact acceptance in an analytical paid-action laboratory.
//! Earned AF/trial/EXP/skill prerequisites and finite external TP are seeded;
//! these tests do not claim ordinary TP farming, camp respawns or native travel.
//! No test writes landed damage, enemy HP, Won or a final study credit.
use super::*;
use crate::{
    area::{Actor, Binding, Definition, Role},
    inventory::Item,
    jobs::Job,
    melee_skills::Skill,
    pets::{Order, Recipient, Target},
    puppetmaster::{Ability, Action as PetAction},
    puppetmaster_feedback::WsToken,
    puppetmaster_feedback_catalog as catalog,
    puppetmaster_stringing::{self as stringing, Action as Study, Stage},
    skillchains::Chain,
    weapon_skills::Id,
};
use std::sync::Arc;

const PRIEST: u32 = 0x0109719f;

fn send(h: &mut Authority, command: Command) -> bool {
    let request = Request {
        sequence: h.next_sequence(),
        command,
    };
    let bytes = request.encode().unwrap();
    if matches!(command, Command::PuppetmasterStringing(_)) {
        assert_eq!(bytes[9], 195);
    }
    assert_eq!(Request::decode(&bytes).unwrap(), request);
    h.receive(&bytes).unwrap()
}
fn study(h: &mut Authority, action: Study) -> bool {
    send(h, Command::PuppetmasterStringing(action))
}
fn neutral(h: &mut Authority) {
    for _ in 0..2 {
        send(
            h,
            Command::Input {
                movement: Vec2::ZERO,
                yaw: 0.,
            },
        );
    }
}
pub(super) fn fixture() -> Authority {
    let mut h = puppetmaster_trial_source_actions::test_fixture();
    let (mut career, rewards, trial, toolkit) = stringing::tests::earned_context();
    // The domain fixture seeds prerequisite receipts; no command below claims
    // it completed the original artifact routes or the actual solo trial.
    career.restore_party(h.state.career.saved_party()).unwrap();
    h.state.career = career;
    h.state.puppetmaster_rewards = rewards;
    h.state.puppetmaster_trial = trial;
    h.state.puppetmaster_toolkit = toolkit;
    h.state.stars = Default::default();
    h.state.party_battle.reconcile_level(career);
    h.state
        .tactical
        .abilities
        .reconcile(career, true, h.state.party_battle);
    h.state.support_abilities.reconcile(career, true);
    h.state.mnk_toolkit.reconcile(career, true);
    h.state.health.hp = h.state.resource_caps().hp;
    h.state.magic.mana = h.state.resource_caps().mp;
    h.state.wallet = crate::currency::Wallet::default().prepare();
    assert!(h.state.wallet.credit(90_000));
    h.state.puppetmaster_stringing_available = true;
    h.state.weapon_skills_available = true;
    for _ in 0..16_384 {
        if h.state.tactical.skills.effective(career, Skill::HandToHand) >= 225 {
            break;
        }
        h.state.tactical.skills.train(career, Skill::HandToHand, 75);
    }
    assert!(h.state.tactical.skills.effective(career, Skill::HandToHand) >= 225);
    h.state
        .weapon_skills
        .adopt(
            career,
            h.state.party_battle.physical,
            h.state.tactical.skills,
            true,
        )
        .unwrap();
    neutral(&mut h);
    assert_eq!(h.state.puppetmaster_stringing_blocker(Study::Adopt), None);
    h
}
fn fork(h: &Authority) -> Authority {
    let mut next = puppetmaster_trial_source_actions::test_fixture();
    next.state = h.state.clone();
    next.movement = h.movement;
    next.yaw = h.yaw;
    next.accumulator = h.accumulator;
    next.next_sequence = h.next_sequence;
    next
}
fn commissioned() -> Authority {
    let mut h = fixture();
    assert!(study(&mut h, Study::Adopt));
    assert!(study(&mut h, Study::Commission));
    assert!(send(&mut h, Command::EquipWeapon(Some(Item::InfernoClaws))));
    h
}
fn refuses(h: &mut Authority, action: Study) {
    neutral(h);
    let before = Box::new(h.checkpoint());
    assert!(!study(h, action));
    assert_eq!(&h.checkpoint(), before.as_ref());
}
fn floor() -> Arc<CollisionWorld> {
    Arc::new(CollisionWorld::new([
        [[-200., 0., -200.], [200., 0., 200.], [200., 0., -200.]],
        [[-200., 0., -200.], [-200., 0., 200.], [200., 0., 200.]],
    ]))
}
fn world(h: &mut Authority, area: Arc<Definition>) {
    h.state.practice = None;
    h.state.auto_attack = None;
    h.state.battle_group = Default::default();
    h.state.battle_magic = Default::default();
    h.state.enmity = Default::default();
    h.state.selected_target = None;
    h.state.selected_hostile_pet = None;
    h.state.player.position = Vec3::ZERO;
    h.state.player.motion = Default::default();
    h.state.collision = floor();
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
    h.state.area_combat = crate::area_combat::Population::new(&area);
    h.state.area_motion =
        crate::area_motion::Motion::from_population(&area, &h.state.area_combat, None);
    h.state.area = Some(area);
    h.state.party_battle.reset_encounter(0);
    h.state.puppetmaster_feedback.arrive();
    h.movement = Vec2::ZERO;
}
pub(super) fn native(h: &mut Authority, id: u32, area: u16) {
    // Each subsequent study wave may start only after an actual prior defeat.
    // These are bounded fresh encounter preconditions, not shortened NM repops.
    assert!(h.state.practice.is_none_or(|r| !r.active()));
    let enemy = crate::enemies::builtin().unwrap().actor(id).unwrap();
    let scene = crate::landscapes::VERIFIED
        .iter()
        .find(|l| l.area == area)
        .unwrap()
        .scene;
    let definition = Arc::new(
        Definition::new_with_spawn(
            Binding {
                scene,
                area_ordinal: area,
                entity_slot: 6720 + u32::from(area),
                entity_source: 31,
                area_source: 41,
            },
            vec![Actor {
                id,
                source_row: id & 0xfff,
                name: enemy.key.clone(),
                home: Vec3::new(1.7, 0., 0.),
                radius: 0.3,
                height: 1.8,
                role: Role::Hostile,
            }],
            Vec3::ZERO,
        )
        .unwrap(),
    );
    world(h, definition);
    assert!(send(h, Command::SelectTarget(Some(id))));
    assert!(send(h, Command::Engage));
    assert_eq!(h.state.practice.unwrap().enemy_hp, enemy.hp);
}
fn source(h: &mut Authority) {
    if h.state.practice.is_some_and(|r| r.active()) {
        // Complete actual native HP before the analytical source projection.
        let mut budget = 100_000;
        for _ in 0..100 {
            if !h.state.practice.unwrap().active() {
                break;
            }
            paid(h, Id::PupOneInchPunch, &mut budget);
        }
        assert_eq!(
            h.state.practice.unwrap().outcome,
            crate::practice::Outcome::Won
        );
    }
    elapsed(h, 60);
    let area = puppetmaster_trial_source_actions::test_fixture()
        .state
        .area
        .unwrap();
    world(h, area);
    neutral(h);
}
fn elapsed(h: &mut Authority, ticks: u16) {
    // Isolate actual paid master actions: elapse their normal Round recovery and
    // PFD clocks without simulating the camp's enemy/companion AI or TP farming.
    // No swing is queued here, no hit/HP/outcome/credit is supplied to a resolver.
    for _ in 0..ticks {
        h.state.clock.tick();
        h.state.puppetmaster_feedback.tick();
        if let Some(r) = h.state.practice.as_mut() {
            r.tick(false);
        }
    }
}
fn hits(h: &Authority, id: Id) -> Vec<u16> {
    h.state
        .battle
        .entries()
        .iter()
        .filter_map(|e| match e.kind {
            crate::battle::Kind::Hit {
                outgoing: true,
                amount,
                source: crate::battle::Source::WeaponSkill(actual),
                ..
            } if actual == id => Some(amount),
            _ => None,
        })
        .collect()
}
fn paid(h: &mut Authority, id: Id, budget: &mut u32) -> (u16, Option<Chain>) {
    elapsed(h, 180);
    let supply = 1000u16.saturating_sub(h.state.tactical.amount());
    *budget = budget
        .checked_sub(u32::from(supply))
        .expect("finite external TP budget");
    h.state.tactical.weapon_skill_return(supply);
    assert_eq!(h.state.tactical.amount(), 1000);
    h.state.battle = Default::default();
    let points = h.state.puppetmaster_stringing.points();
    let delay = h.state.weapon_skill_tp_delay();
    let target = Target::Enemy(h.state.practice.unwrap().opponent.npc_id());
    let receipt =
        puppetmaster_feedback_shared::capture_master_target(&mut h.state, target).unwrap();
    let target_key = h.state.pfd_key(target).unwrap();
    let event = h.state.clock.ticks() + 1;
    let hp_before = h.state.practice.unwrap().enemy_hp;
    let previous = h.state.pfd_cell(target_key);
    let admitted_properties = crate::puppetmaster_toolkit_master::native_row(id).map_or_else(
        || catalog::properties(WsToken::Master(id)).unwrap(),
        |row| row.properties,
    );
    let predicted = previous
        .filter(|cell| {
            cell.close_age >= catalog::MIN_CLOSE_AGE && cell.close_remaining > 0 && cell.steps < 8
        })
        .and_then(|cell| catalog::predict(cell.properties, admitted_properties));
    assert_eq!(h.state.weapon_skill_blocker(id), None, "{id:?}");
    assert!(send(h, Command::UseWeaponSkill(id)));
    let actual = hits(h, id);
    assert!(!actual.is_empty());
    let returned: u16 = actual
        .iter()
        .enumerate()
        .filter(|(_, n)| **n > 0)
        .map(|(i, _)| crate::weapon_skills::tp_return(i as u8, delay))
        .sum();
    assert_eq!(
        h.state.tactical.amount(),
        returned,
        "actual1000 debit and contact returns"
    );
    // PFD writes its actual returned closure into the target-local receipt;
    // it does not emit the older generic Skillchain battle-log event.
    let mut chain = h
        .state
        .pfd_cell(target_key)
        .filter(|cell| cell.last_event == event)
        .and_then(|cell| match cell.previous {
            Some(WsToken::Chain(chain)) => {
                assert_eq!(
                    cell.source.unwrap().target,
                    Target::Friendly(Recipient::Player)
                );
                Some(chain)
            }
            _ => None,
        });
    if h.state.pfd_cell(target_key).is_none()
        && h.state.practice.unwrap().outcome == crate::practice::Outcome::Won
        && actual.iter().copied().sum::<u16>() < hp_before
    {
        // Master contacts did not exhaust the native HP. The synchronous WS
        // path's actual chain packet killed it and retired the cell. Establish
        // its identity independently of points from the real prior window,
        // admitted properties and durable actual discovery receipt.
        let closed = predicted.expect("only an admitted actual chain can finish this remaining HP");
        assert!(h.state.puppetmaster_feedback.discovered & (1 << (closed as u8 - 1)) != 0);
        chain = Some(closed);
    }
    // Replay only the same observed result and server-captured receipt, at the
    // same source tick. No new hit, resource or point outcome is fabricated.
    let saved = (
        h.state.puppetmaster_stringing,
        h.state.puppetmaster_feedback,
    );
    puppetmaster_feedback_shared::landed_master(
        &mut h.state,
        receipt,
        id,
        actual.iter().copied().sum(),
        actual.iter().any(|n| *n > 0),
    )
    .unwrap();
    assert_eq!(
        (
            h.state.puppetmaster_stringing,
            h.state.puppetmaster_feedback
        ),
        saved
    );
    (h.state.puppetmaster_stringing.points() - points, chain)
}

#[test]
fn puppetmaster_stringing_wire195_source_and_earned_commission_gates_are_atomic() {
    let base = fixture();
    for case in 0..15 {
        let mut h = fork(&base);
        match case {
            0 => h.state.puppetmaster_stringing_available = false,
            1 => h.state.player.position = Vec3::new(4., 0., 0.),
            2 => h.state.paused = true,
            3 => h.state.health.hp = 0,
            4 => {
                assert!(send(
                    &mut h,
                    Command::Input {
                        movement: Vec2::X,
                        yaw: 0.
                    }
                ));
            }
            5 => h.state.puppetmaster_toolkit = Default::default(),
            6 => h.state.puppetmaster_rewards = Default::default(),
            7 => h.state.area = None,
            8 => {
                h.state.collision = Arc::new(CollisionWorld::new([
                    [[-2., 0., 1.], [2., 0., 1.], [2., 4., 1.]],
                    [[-2., 0., 1.], [2., 4., 1.], [-2., 4., 1.]],
                ]))
            }
            9 => {
                h.movement = Vec2::X;
            }
            10..=12 => {
                let area = h.state.area.as_ref().unwrap();
                let mut actors = area.actors().to_vec();
                let mut binding = area.binding();
                if case == 10 {
                    actors[0].name = "Impostor".into();
                }
                if case == 11 {
                    actors[0].role = Role::Hostile;
                }
                if case == 12 {
                    binding.scene ^= 1;
                }
                let forged =
                    Arc::new(Definition::new_with_spawn(binding, actors, Vec3::ZERO).unwrap());
                world(&mut h, forged);
            }
            13 => {
                let area = h.state.area.as_ref().unwrap();
                h.state.puppetmaster_feedback.scene = area.binding().scene;
                h.state.puppetmaster_feedback.population = area.identity();
                let key = puppetmaster_feedback_actions::key(
                    &mut h.state,
                    Target::Friendly(Recipient::Player),
                )
                .unwrap()
                .unwrap();
                // No automaton is present at the quiet source. Bind this
                // labelled Stun precondition to the actual PFD player context.
                h.state.puppetmaster_circuits.scene = h.state.puppetmaster_feedback.scene;
                h.state.puppetmaster_circuits.population = h.state.puppetmaster_feedback.population;
                h.state
                    .puppetmaster_circuits
                    .allocate_cell(key)
                    .unwrap()
                    .stun_remaining = 120;
            }
            14 => {
                assert!(send(
                    &mut h,
                    Command::UsePuppetmasterAbility(Ability::Activate)
                ));
                assert!(h.state.pets.player().present());
            }
            _ => unreachable!(),
        }
        if matches!(case, 4 | 9) {
            let before = Box::new(h.checkpoint());
            assert!(!study(&mut h, Study::Adopt));
            assert_eq!(&h.checkpoint(), before.as_ref());
        } else {
            refuses(&mut h, Study::Adopt);
        }
    }
    for case in 0..5 {
        let mut h = fork(&base);
        assert!(study(&mut h, Study::Adopt));
        match case {
            0 => h.state.puppetmaster_trial = Default::default(),
            1 => {
                h.state.puppetmaster_rewards = Default::default();
                h.state
                    .puppetmaster_rewards
                    .acquire_component(crate::puppetmaster_rewards::Component::Starter)
                    .unwrap();
            }
            2 => {
                let threshold = crate::campaign::progression()
                    .unwrap()
                    .threshold(75)
                    .unwrap();
                let xp = h.state.career.xp_of(Job::Puppetmaster);
                let rules = crate::job_content::rules_for(h.state.career).unwrap();
                h.state
                    .career
                    .lose_experience(xp - threshold + 1, rules)
                    .unwrap();
                assert_eq!(crate::melee_skills::career_level(h.state.career), 74);
            }
            3 => h.state.wallet = crate::currency::Wallet::default().prepare(),
            4 => {
                for row in crate::equipment::all_weapons() {
                    if row.item != Item::InfernoClaws && h.state.inventory.count(row.item) == 0 {
                        h.state.inventory.add(row.item, 1);
                    }
                }
                assert!(h.state.inventory.stacks.iter().all(|s| s.item.is_some()));
            }
            _ => unreachable!(),
        }
        assert!(
            h.state
                .puppetmaster_stringing_blocker(Study::Commission)
                .is_some(),
            "case{case}"
        );
        refuses(&mut h, Study::Commission);
    }
    let wire = Request {
        sequence: 1,
        command: Command::PuppetmasterStringing(Study::Adopt),
    }
    .encode()
    .unwrap();
    for tag in [0, 4, 255] {
        let mut invalid = wire;
        invalid[20] = tag;
        assert!(Request::decode(&invalid).is_err());
    }
    let mut invalid = wire;
    invalid[21] = 1;
    assert!(Request::decode(&invalid).is_err());
}

#[test]
fn puppetmaster_stringing_actual_inferno409_pair_round_codec_keeps_context_required() {
    let mut h = commissioned();
    native(&mut h, PRIEST, 151);
    assert_eq!(h.state.attack_cycle(), 409);
    assert!(send(&mut h, Command::Attack));
    let round = h.state.practice.unwrap();
    assert_eq!(round.hands(), 2);
    assert_eq!(round.cycle_ticks, 409);
    assert_eq!(round.player_swing, Some(0));
    let encoded = crate::practice::Round::encode_saved(Some(round));
    let restored = crate::practice::Round::decode_saved_with_definition(
        &encoded,
        h.state.resource_caps().hp,
        true,
        true,
        true,
        round.enemy_reference(),
    )
    .unwrap()
    .unwrap();
    assert_eq!(restored, round);
    let effects = crate::weapon_timing::JobEffects {
        dark_knight: h.state.dark_knight,
        merits: h.state.dark_knight_rewards.merits(),
        ranger: h.state.ranger,
        samurai: h.state.samurai,
        dragoon: h.state.dragoon,
    };
    for (adopted, accepted) in [(true, true), (false, false)] {
        assert_eq!(
            crate::weapon_timing::validate_with_puppetmaster(
                &restored,
                h.state.career,
                h.state.inventory,
                h.state.special,
                h.state.real_magic.support_enabled(),
                effects,
                adopted,
            )
            .is_ok(),
            accepted
        );
    }
    // This is a cold Round codec/context check. Host tests separately exercise
    // full character Snapshot/Journal/SaveStore Continue.
}

#[test]
fn puppetmaster_stringing_actual_commission_storage_duplicate_and_paid_recovery() {
    let mut h = fixture();
    let before = Box::new(h.checkpoint());
    assert!(study(&mut h, Study::Adopt));
    assert_eq!(h.state.wallet, before.wallet);
    assert_eq!(h.state.inventory, before.inventory);
    assert_eq!(h.state.puppetmaster_stringing.points(), 0);
    refuses(&mut h, Study::Adopt);
    let gil = h.state.wallet.gil();
    assert!(study(&mut h, Study::Commission));
    assert_eq!(h.state.wallet.gil(), gil - stringing::COMMISSION_GIL);
    assert_eq!(h.state.inventory.count(Item::InfernoClaws), 1);
    assert_eq!(h.state.puppetmaster_stringing.issue_serial(), 1);
    refuses(&mut h, Study::Commission);
    // Actual storage service commands at the authored home station; relocation
    // is an explicit analytical fixture precondition, not a travel acceptance.
    h.state.player.position = Vec3::from_array(crate::campaign::INITIAL_HOME);
    assert!(send(
        &mut h,
        Command::StorageTransfer {
            item: Item::InfernoClaws,
            count: 1,
            expected: 1,
            deposit: true
        }
    ));
    h.state.player.position = Vec3::ZERO;
    refuses(&mut h, Study::Commission);
    h.state.player.position = Vec3::from_array(crate::campaign::INITIAL_HOME);
    assert!(send(
        &mut h,
        Command::StorageTransfer {
            item: Item::InfernoClaws,
            count: 1,
            expected: 1,
            deposit: false
        }
    ));
    h.state.player.position = Vec3::ZERO;
    assert!(send(&mut h, Command::EquipWeapon(Some(Item::InfernoClaws))));
    native(&mut h, PRIEST, 151);
    let mut budget = 10_000;
    for _ in 0..10 {
        let (credit, _) = paid(&mut h, Id::PupOneInchPunch, &mut budget);
        if credit > 0 {
            break;
        }
    }
    assert!(h.state.puppetmaster_stringing.points() > 0);
    source(&mut h);
    assert!(send(&mut h, Command::EquipWeapon(None)));
    assert!(send(
        &mut h,
        Command::DiscardItem {
            item: Item::InfernoClaws,
            count: 1,
            expected: 1
        }
    ));
    let gil = h.state.wallet.gil();
    assert!(study(&mut h, Study::Commission));
    assert_eq!(h.state.wallet.gil(), gil - stringing::COMMISSION_GIL);
    assert_eq!(h.state.puppetmaster_stringing.issue_serial(), 2);
    assert_eq!(h.state.puppetmaster_stringing.points(), 0);
    assert_eq!(h.state.puppetmaster_stringing.last_credit_tick(), 0);
    assert_eq!(h.state.inventory.count(Item::InfernoClaws), 1);
}

#[test]
fn puppetmaster_stringing_full250_uses_actual_paid_master_contacts_and_chain_totals() {
    let mut h = commissioned();
    native(&mut h, PRIEST, 151);
    assert!(h.state.practice.unwrap().reward() > 0);
    let mut budget = 400_000u32;
    let mut closures = [false; 3];
    let mut kills = 0;
    let mut accepted = 0;
    for id in [
        Id::LegacyCombo,
        Id::PupSpinningAttack,
        Id::PupHowlingFist,
        Id::PupDragonKick,
    ]
    .into_iter()
    .cycle()
    .take(400)
    {
        if h.state.puppetmaster_stringing.temporary() {
            break;
        }
        if h.state.practice.is_some_and(|r| !r.active()) {
            assert_eq!(
                h.state.practice.unwrap().outcome,
                crate::practice::Outcome::Won
            );
            kills += 1;
            native(&mut h, PRIEST, 151);
        }
        let before = h.state.puppetmaster_stringing;
        let (earned, chain) = paid(&mut h, id, &mut budget);
        accepted += 1;
        let positive = hits(&h, id).iter().any(|n| *n > 0);
        let weight = if positive {
            match chain.map(crate::skillchains::level) {
                Some(1) => 2,
                Some(2) => 3,
                Some(3) => 5,
                _ => 1,
            }
        } else {
            0
        };
        let remaining = stringing::STUDY_POINTS - before.points();
        assert_eq!(earned, weight.min(remaining));
        if let Some(chain) = chain {
            closures[usize::from(crate::skillchains::level(chain) - 1)] = true;
        }
        let saved = h.state.puppetmaster_stringing;
        assert_eq!(
            stringing::Field::decode(&saved.encode().unwrap()).unwrap(),
            saved
        );
        assert!(
            !send(&mut h, Command::UseWeaponSkill(id)),
            "real recovery refuses replay"
        );
        assert_eq!(h.state.puppetmaster_stringing, saved);
    }
    assert!(accepted > 50 && accepted <= 400);
    assert!(budget < 400_000);
    assert!(kills > 0, "fresh waves follow actual native defeats");
    assert_eq!(
        closures, [true; 3],
        "actual player closures prove totals2/3/5"
    );
    assert_eq!(h.state.puppetmaster_stringing.stage(), Stage::Ready);
    assert_eq!(h.state.puppetmaster_stringing.points(), 250);
    let receipt = h.state.puppetmaster_stringing;
    source(&mut h);
    let gil = h.state.wallet.gil();
    assert!(study(&mut h, Study::Report));
    assert!(h.state.puppetmaster_stringing.permanent());
    assert_eq!(h.state.puppetmaster_stringing.points(), receipt.points());
    assert_eq!(
        h.state.puppetmaster_stringing.last_credit_tick(),
        receipt.last_credit_tick()
    );
    assert_eq!(h.state.wallet.gil(), gil);
    assert_eq!(h.state.inventory.count(Item::InfernoClaws), 1);
    refuses(&mut h, Study::Report);
    assert!(send(&mut h, Command::EquipWeapon(None)));
    assert!(send(
        &mut h,
        Command::DiscardItem {
            item: Item::InfernoClaws,
            count: 1,
            expected: 1
        }
    ));
    assert!(study(&mut h, Study::Commission));
    assert!(h.state.puppetmaster_stringing.permanent());
    assert_eq!(h.state.puppetmaster_stringing.issue_serial(), 2);
    assert_eq!(h.state.puppetmaster_stringing.points(), 250);
    assert_eq!(h.state.wallet.gil(), gil - stringing::COMMISSION_GIL);
}

/// Labelled249-point boundary precondition, never presented as earned study.
/// The actual final point below must come from the real command/impact hook.
fn ready_boundary() -> Authority {
    let mut h = commissioned();
    let mut record = h.state.puppetmaster_stringing.encode().unwrap();
    record[18..20].copy_from_slice(&249u16.to_le_bytes());
    record[24..32].copy_from_slice(&(h.state.clock.ticks() - 1).to_le_bytes());
    h.state.puppetmaster_stringing = stringing::Field::decode(&record).unwrap();
    native(&mut h, PRIEST, 151);
    let mut budget = 10_000;
    for _ in 0..10 {
        paid(&mut h, Id::PupOneInchPunch, &mut budget);
        if h.state.puppetmaster_stringing.temporary() {
            return h;
        }
    }
    panic!("real final contact never reached temporary boundary");
}

#[test]
fn puppetmaster_stringing_temporary_and_permanent_actual_native12_six_contacts_tp_crit() {
    let mut base = ready_boundary();
    elapsed(&mut base, 180);
    // Six contacts and TP-scaled critical probability share the saved resolver.
    // Search finite saved-stream offsets; no hit or critical outcome is forced.
    let mut stream = base.state.tactical.skills;
    let mut observed_tp_difference = false;
    assert_eq!(
        crate::weapon_skills::definition(Id::PupStringingPummel).ftp,
        [1000; 3]
    );
    assert_eq!(
        crate::weapon_skills::definition(Id::PupStringingPummel).accuracy,
        [0; 3]
    );
    for _ in 0..128 {
        let mut low = fork(&base);
        let mut high = fork(&base);
        low.state.tactical.skills = stream;
        high.state.tactical.skills = stream;
        low.state.tactical.clear();
        high.state.tactical.clear();
        low.state.tactical.weapon_skill_return(1000);
        high.state.tactical.weapon_skill_return(3000);
        low.state.battle = Default::default();
        high.state.battle = Default::default();
        assert_eq!(low.state.weapon_skill_blocker(Id::PupStringingPummel), None);
        assert!(send(
            &mut low,
            Command::UseWeaponSkill(Id::PupStringingPummel)
        ));
        assert!(send(
            &mut high,
            Command::UseWeaponSkill(Id::PupStringingPummel)
        ));
        let a = hits(&low, Id::PupStringingPummel);
        let b = hits(&high, Id::PupStringingPummel);
        assert_eq!(a.len(), 6);
        assert_eq!(b.len(), 6);
        assert!(low.state.tactical.amount() < 1000 && high.state.tactical.amount() < 1000);
        assert_eq!(
            low.state.puppetmaster_stringing,
            base.state.puppetmaster_stringing
        );
        let key = low.state.pfd_key(Target::Enemy(PRIEST)).unwrap();
        let cell = low.state.pfd_cell(key).unwrap();
        assert!(cell.properties.iter().any(|p| p == Chain::Gravitation));
        assert!(cell.properties.iter().any(|p| p == Chain::Liquefaction));
        if a != b {
            observed_tp_difference = true;
            break;
        }
        stream.roll(100);
    }
    assert!(
        observed_tp_difference,
        "actual1000/3000 TP change critical outcomes"
    );
    source(&mut base);
    if base.state.inventory.count(Item::Katars) == 0 {
        assert!(base.state.inventory.add(Item::Katars, 1));
    }
    assert_eq!(base.state.inventory.count(Item::Katars), 1);
    assert_eq!(base.state.equipment_blocker(Some(Item::Katars)), None);
    assert!(send(&mut base, Command::EquipWeapon(Some(Item::Katars))));
    native(&mut base, PRIEST, 151);
    base.state.tactical.weapon_skill_return(1000);
    assert!(base
        .state
        .weapon_skill_blocker(Id::PupStringingPummel)
        .is_some());
    let before = Box::new(base.checkpoint());
    assert!(!send(
        &mut base,
        Command::UseWeaponSkill(Id::PupStringingPummel)
    ));
    assert_eq!(&base.checkpoint(), before.as_ref());
    source(&mut base);
    assert!(study(&mut base, Study::Report));
    native(&mut base, PRIEST, 151);
    base.state.tactical.weapon_skill_return(1000);
    assert_eq!(
        base.state.weapon_skill_blocker(Id::PupStringingPummel),
        None
    );
    assert!(send(
        &mut base,
        Command::UseWeaponSkill(Id::PupStringingPummel)
    ));
    assert_eq!(hits(&base, Id::PupStringingPummel).len(), 6);
    source(&mut base);
    assert!(send(&mut base, Command::EquipWeapon(None)));
    let threshold = crate::campaign::progression()
        .unwrap()
        .threshold(75)
        .unwrap();
    let xp = base.state.career.xp_of(Job::Puppetmaster);
    let rules = crate::job_content::rules_for(base.state.career).unwrap();
    base.state
        .career
        .lose_experience(xp - threshold + 1, rules)
        .unwrap();
    assert_eq!(crate::melee_skills::career_level(base.state.career), 74);
    assert!(base.state.puppetmaster_stringing.permanent());
    assert!(base
        .state
        .puppetmaster_stringing_blocker(Study::Commission)
        .is_some());
    native(&mut base, PRIEST, 151);
    base.state.tactical.weapon_skill_return(1000);
    assert!(base
        .state
        .weapon_skill_blocker(Id::PupStringingPummel)
        .is_some());
    assert!(!send(
        &mut base,
        Command::UseWeaponSkill(Id::PupStringingPummel)
    ));
}

#[test]
fn puppetmaster_stringing_wrong_weapon_too_weak_and_actual_miss_never_credit() {
    for wrong in [false, true] {
        let mut h = commissioned();
        if wrong {
            if h.state.inventory.count(Item::Katars) == 0 {
                assert!(h.state.inventory.add(Item::Katars, 1));
            }
            assert_eq!(h.state.inventory.count(Item::Katars), 1);
            assert_eq!(h.state.equipment_blocker(Some(Item::Katars)), None);
            assert!(send(&mut h, Command::EquipWeapon(Some(Item::Katars))));
            native(&mut h, PRIEST, 151);
        } else {
            native(&mut h, 0x01064007, 100);
        }
        if !wrong {
            assert_eq!(h.state.practice.unwrap().reward(), 0);
        }
        let before = h.state.puppetmaster_stringing;
        let mut budget = 1000;
        paid(&mut h, Id::PupOneInchPunch, &mut budget);
        assert_eq!(h.state.puppetmaster_stringing, before);
    }
    let mut h = commissioned();
    native(&mut h, PRIEST, 151);
    h.state.tactical.weapon_skill_return(1000);
    let round = h.state.practice.unwrap();
    let duel = crate::physical::duel(&h.state, round, None).unwrap();
    let mut stream = h.state.tactical.skills;
    let mut found = false;
    for _ in 0..256 {
        let mut candidate = stream;
        if !crate::weapon_skills::resolve_hit(
            Id::PupOneInchPunch,
            0,
            1000,
            duel.friendly,
            duel.enemy,
            duel.defense_profile(true),
            &mut candidate,
        )
        .landed
        {
            h.state.tactical.skills = stream;
            found = true;
            break;
        }
        stream.roll(100);
    }
    assert!(found, "finite saved RNG stream contains an ordinary miss");
    let before = h.state.puppetmaster_stringing;
    h.state.battle = Default::default();
    assert!(send(&mut h, Command::UseWeaponSkill(Id::PupOneInchPunch)));
    assert_eq!(hits(&h, Id::PupOneInchPunch), [0]);
    assert_eq!(h.state.tactical.amount(), 0);
    assert_eq!(h.state.puppetmaster_stringing, before);
}

#[test]
fn puppetmaster_stringing_actual_automaton_chain_closer_does_not_credit_master() {
    let mut h = commissioned();
    native(&mut h, PRIEST, 151);
    let mut budget = 1000;
    paid(&mut h, Id::PupHowlingFist, &mut budget);
    assert_eq!(h.state.puppetmaster_stringing.points(), 1);
    assert!(send(
        &mut h,
        Command::UsePuppetmasterAbility(Ability::Activate)
    ));
    let (scene, population) = pet_actions::scene(&h.state);
    assert!(h
        .state
        .pets
        .player_mut()
        .place(scene, population, Vec3::X, 0.));
    h.state
        .pets
        .player_mut()
        .set_target(Some(Target::Enemy(PRIEST)));
    h.state.pets.player_mut().set_order(Order::Attack);
    for _ in 0..200 {
        h.state.puppetmaster.award_skill(0, 75);
    }
    puppetmaster_actions::reconcile(&mut h.state);
    puppetmaster_feedback_actions::reconcile(&mut h.state).unwrap();
    elapsed(&mut h, 180);
    h.state.pets.player_mut().grant_tp(1000); // finite external PET TP, not study credit
    let before = h.state.puppetmaster_stringing;
    assert!(puppetmaster_feedback_actions::begin_legacy_bound(
        &mut h.state,
        false,
        PetAction::Slapstick,
        Target::Enemy(PRIEST)
    )
    .unwrap());
    assert_eq!(h.state.pets.player().tp(), 0);
    let receipt = h.state.puppetmaster_feedback.player.pending.unwrap();
    let remaining = h.state.pets.player().pending().unwrap().remaining;
    for _ in 0..remaining {
        h.state.clock.tick();
        h.state.pets.player_mut().tick();
        puppetmaster_actions::tick(&mut h.state).unwrap();
        puppetmaster_feedback_actions::tick(&mut h.state).unwrap();
    }
    let pending = h.state.pets.player_mut().take_ready_action().unwrap();
    let pet = h.state.pets.player();
    assert!(puppetmaster_actions::impact(&mut h.state, false, pet, pending).unwrap());
    let cell = h.state.pfd_cell(receipt.key).unwrap();
    assert_eq!(cell.previous, Some(WsToken::Chain(Chain::Reverberation)));
    assert_eq!(cell.burst, Some(Chain::Reverberation));
    assert_eq!(
        cell.source.unwrap().target,
        Target::Friendly(Recipient::PlayerPet {
            generation: pet.generation()
        })
    );
    assert_eq!(h.state.puppetmaster_stringing, before);
}
