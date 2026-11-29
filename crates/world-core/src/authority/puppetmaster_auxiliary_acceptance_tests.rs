//! Actual wire196/WS acceptance in an analytical finite-resource laboratory.
//! Prior AF/trial/EXP, learned family skills, support proofs and finite resource
//! pools are explicit fixture inputs. Actual damage/status/MP outcomes are never
//! injected. This does not claim native routes, camp farming or a playthrough.
use super::*;
use crate::{
    attributes::Attribute,
    inventory::Item,
    jobs::Job,
    melee_skills::Skill,
    party::Member,
    pets::{Admission, Owner, Recipient, Status, Target},
    puppetmaster::{Frame, Head},
    puppetmaster_auxiliary::{self as auxiliary, Kind},
    puppetmaster_feedback::WsToken,
    puppetmaster_toolkit::EffectKind,
    spellbook::Spell,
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
    if command == Command::AdoptPuppetmasterAuxiliary {
        assert_eq!(bytes[9], 196);
    }
    assert_eq!(Request::decode(&bytes).unwrap(), request);
    h.receive(&bytes).unwrap()
}
pub(super) fn base() -> Authority {
    let mut h = puppetmaster_stringing_acceptance_tests::fixture();
    h.state.puppetmaster_auxiliary_available = true; // trusted complete-catalog fixture
    h.state.progression_gear_available = true;
    h.state.combat_families_available = true;
    h
}
pub(super) fn fork(h: &Authority) -> Authority {
    let mut n = puppetmaster_trial_source_actions::test_fixture();
    n.state = h.state.clone();
    n.movement = h.movement;
    n.yaw = h.yaw;
    n.accumulator = h.accumulator;
    n.next_sequence = h.next_sequence;
    n
}
fn support(h: &mut Authority, job: Job) {
    // Seed earned support37 through the actual Career progression mutators.
    // The three Elder Memories items below are finite fixture proof inputs.
    let mut c = h.state.career;
    let rules = crate::job_content::rules_for(c).unwrap();
    let context = crate::jobs::ChangeContext {
        at_job_change_location: true,
        alive: true,
        ..Default::default()
    };
    assert!(c.change_main(job, context, rules).unwrap());
    let earned = crate::campaign::progression()
        .unwrap()
        .threshold(37)
        .unwrap();
    c.award(earned.saturating_sub(c.xp_of(job)), rules).unwrap();
    assert!(c.change_main(Job::Puppetmaster, context, rules).unwrap());
    if !c.support().ready() {
        assert!(c.accept_elder_memories().unwrap());
        let mut b = crate::inventory::Bag::default();
        for item in crate::support_job::ITEMS {
            assert!(b.add(item, 1));
            assert_eq!(c.trade_elder_memories(&mut b), Some(item));
        }
        assert!(c.observe_support_zone());
    }
    assert!(c.select_support(Some(job), context).unwrap());
    h.state.career = c;
    h.state.party_battle.reconcile_level(c);
    h.state.health.hp = h.state.resource_caps().hp;
    h.state.magic.mana = h.state.resource_caps().mp;
}
fn armed(family: Skill, selected: Option<Job>) -> Authority {
    let mut h = base();
    assert!(send(&mut h, Command::AdoptPuppetmasterAuxiliary));
    if let Some(job) = selected {
        support(&mut h, job);
    }
    for skill in [Skill::Dagger, Skill::Club] {
        for _ in 0..16_384 {
            if h.state.tactical.skills.effective(h.state.career, skill)
                == crate::melee_skills::cap(Job::Puppetmaster, 75, skill)
            {
                break;
            }
            h.state.tactical.skills.train(h.state.career, skill, 75);
        }
    }
    // Enable the shipped actual player/party hate consumer in this eligibility
    // fixture; the paid damage paths below must populate ENV themselves.
    h.state
        .party_abilities
        .adopt(
            h.state.career,
            h.state.party_battle.physical,
            h.state.tactical.abilities,
            true,
        )
        .unwrap();
    let item = if family == Skill::Dagger {
        Item::BronzeKnife
    } else {
        Item::decode(17026).unwrap()
    };
    if h.state.inventory.count(item) == 0 {
        assert!(h.state.inventory.add(item, 1));
    }
    assert_eq!(h.state.equipment_blocker(Some(item)), None);
    assert!(send(&mut h, Command::EquipWeapon(Some(item))));
    h
}
pub(super) fn native(h: &mut Authority) {
    puppetmaster_stringing_acceptance_tests::native(h, PRIEST, 151);
    let r = h.state.practice;
    h.state.battle_group.controls.prepare_pools(&[r]);
}
pub(super) fn lab_ticks(h: &mut Authority, ticks: u16) {
    // Isolated paid-action recovery, not a simulation of enemy/companion AI.
    for _ in 0..ticks {
        h.state.clock.tick();
        h.state.puppetmaster_auxiliary.tick();
        h.state.puppetmaster_feedback.tick();
        if let Some(r) = h.state.practice.as_mut() {
            r.tick(false);
        }
    }
}
fn pay(h: &mut Authority, id: Id, tp: u16, budget: &mut u32) {
    let supply = tp
        .checked_sub(h.state.tactical.amount())
        .expect("bounded external TP fixture");
    *budget = budget
        .checked_sub(u32::from(supply))
        .expect("finite external TP budget");
    h.state.tactical.weapon_skill_return(supply);
    h.state.battle = Default::default();
    assert_eq!(h.state.weapon_skill_blocker(id), None, "{id:?}");
    let before = h.state.tactical.amount();
    assert_eq!(before, tp);
    assert!(send(h, Command::UseWeaponSkill(id)), "{id:?}");
    assert_eq!(h.state.puppetmaster_auxiliary.recovery(), 60);
    if auxiliary::row(id).is_none_or(|row| row.kind == Kind::Physical) {
        assert!(h.state.tactical.amount() < 1000);
    } else {
        assert_eq!(h.state.tactical.amount(), 0);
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
fn no_window(h: &Authority, id: Id) {
    assert!(!h
        .state
        .pfd_cells()
        .iter()
        .any(|c| c.previous == Some(WsToken::Master(id))));
}

pub(super) fn hostile_pet(h: &mut Authority, owner: u32, automaton: bool) -> Recipient {
    let (scene, population) = pet_actions::scene(&h.state);
    let owner_round = h
        .state
        .round_for_actor(owner)
        .expect("actual hostile owner round");
    assert!(owner_round.active() && owner_round.enemy_hp > 0);
    // Ordinary lifecycle authentication caps a hostile PET to its real owner's
    // level. A level75 fixture against the72/64 owner is correctly retired.
    let level = crate::melee_skills::foe_level(owner_round);
    let profile = if automaton {
        crate::puppetmaster::profile(Head::Harlequin, Frame::Harlequin)
    } else {
        4
    };
    assert!(h
        .state
        .pets
        .hostile_mut()
        .admit(Admission::called(Owner::Hostile(owner), profile, level, scene, population).unwrap())
        .unwrap());
    assert!(h
        .state
        .pets
        .hostile_mut()
        .place(scene, population, Vec3::new(1., 0., 1.), 0.));
    puppetmaster_actions::reconcile(&mut h.state);
    puppetmaster_feedback_actions::reconcile(&mut h.state).unwrap();
    puppetmaster_toolkit_actions::reconcile(&mut h.state).unwrap();
    let generation = h.state.pets.hostile().generation();
    pet_actions::settle_lifecycle(&mut h.state).unwrap();
    assert!(h.state.pets.hostile().alive() && h.state.pets.hostile().placed());
    assert_eq!(h.state.pets.hostile().generation(), generation);
    assert_eq!(
        (
            h.state.pets.hostile().scene(),
            h.state.pets.hostile().population()
        ),
        (scene, population)
    );
    h.state.pets.hostile().recipient().unwrap()
}

#[test]
fn puppetmaster_auxiliary_actual_physical_statuses_and_target_int_consumers() {
    for id in [
        Id::PupViperBite,
        Id::PupShadowstitch,
        Id::PupBrainshaker,
        Id::PupSkullbreaker,
    ] {
        let family = auxiliary::row(id).unwrap().family;
        let mut base = armed(
            family,
            Some(if family == Skill::Dagger {
                Job::RedMage
            } else {
                Job::WhiteMage
            }),
        );
        native(&mut base);
        let before_int = crate::physical::enemy(&base.state, base.state.practice.unwrap())
            .stats
            .get(Attribute::Intelligence);
        let hero_int = crate::physical::player(&base.state)
            .stats
            .get(Attribute::Intelligence);
        let mut stream = base.state.tactical.skills;
        let mut observed = false;
        for _ in 0..128 {
            let mut h = fork(&base);
            h.state.tactical.skills = stream;
            let mut budget = 3000;
            pay(&mut h, id, 3000, &mut budget);
            let applied = match id {
                Id::PupViperBite => {
                    h.state
                        .mixed
                        .control
                        .buff_for(&h.state.battle_group.controls, PRIEST, Spell::PoisonII)
                        .remaining
                        > 0
                }
                Id::PupShadowstitch => h
                    .state
                    .mixed
                    .control
                    .bound(&h.state.battle_group.controls, PRIEST),
                Id::PupBrainshaker => h
                    .state
                    .mixed
                    .control
                    .stunned(&h.state.battle_group.controls, PRIEST),
                _ => h
                    .state
                    .pfd_key(Target::Enemy(PRIEST))
                    .and_then(|key| {
                        h.state
                            .puppetmaster_toolkit
                            .effect(key, EffectKind::IntelligenceDown)
                    })
                    .is_some(),
            };
            if applied {
                assert!(hits(&h, id).iter().any(|n| *n > 0));
                assert_eq!(
                    crate::physical::player(&h.state)
                        .stats
                        .get(Attribute::Intelligence),
                    hero_int,
                    "no caster Absorb-INT bonus"
                );
                if id == Id::PupViperBite {
                    let effect = h.state.mixed.control.buff_for(
                        &h.state.battle_group.controls,
                        PRIEST,
                        Spell::PoisonII,
                    );
                    assert_eq!(effect.spell, Some(Spell::PoisonII));
                    assert!([5400, 2700, 1350, 675].contains(&effect.remaining));
                    assert!(h.state.poison.effect().is_none());
                    let a = crate::physical::player(&base.state);
                    let d = crate::physical::enemy(&base.state, base.state.practice.unwrap());
                    let (boosted, same) =
                        puppetmaster_auxiliary_actions::physical_pair(&base.state, id, a, d);
                    assert_eq!(boosted.attack, a.attack.saturating_mul(2));
                    assert_eq!(same, d);
                    assert_eq!(
                        crate::physical::player(&h.state).attack,
                        a.attack,
                        "Viper does not install a persistent ATK buff"
                    );
                } else if id == Id::PupShadowstitch {
                    assert_eq!(
                        h.state
                            .mixed
                            .control
                            .buff_for(&h.state.battle_group.controls, PRIEST, Spell::Bind)
                            .remaining,
                        3600
                    );
                } else if id == Id::PupBrainshaker {
                    assert_eq!(
                        h.state
                            .mixed
                            .control
                            .buff_for(&h.state.battle_group.controls, PRIEST, Spell::Stun)
                            .remaining,
                        120
                    );
                } else {
                    let after = crate::physical::enemy(&h.state, h.state.practice.unwrap())
                        .stats
                        .get(Attribute::Intelligence);
                    assert_eq!(after, before_int.saturating_sub(10).max(1));
                    let key = h.state.pfd_key(Target::Enemy(PRIEST)).unwrap();
                    let q = h
                        .state
                        .puppetmaster_toolkit
                        .effect(key, EffectKind::IntelligenceDown)
                        .unwrap();
                    assert_eq!((q.power, q.remaining), (10, 3600));
                }
                observed = true;
                break;
            }
            stream.roll(100);
        }
        assert!(
            observed,
            "finite actual paid contacts never delivered {id:?}"
        );
    }
}

#[test]
fn puppetmaster_auxiliary_real_magic_resistance_and_player_closing_window() {
    for id in [Id::PupGustSlash, Id::PupShiningStrike, Id::PupSeraphStrike] {
        let row = auxiliary::row(id).unwrap();
        let mut h = armed(
            row.family,
            Some(if row.family == Skill::Dagger {
                Job::RedMage
            } else {
                Job::WhiteMage
            }),
        );
        native(&mut h);
        h.state.tactical.weapon_skill_return(1000);
        let raw = h.state.puppetmaster_auxiliary_magic_quote(id).unwrap();
        let spell = if row.kind == Kind::Light {
            Spell::Banish
        } else {
            Spell::Aero
        };
        let divisor = crate::campaign_magic::resistance_divisor_with_adjustment(
            h.state.clock.ticks(),
            spell,
            PRIEST,
            75,
            72,
            crate::campaign_magic::elemental_resistance_adjustment(PRIEST, spell),
        );
        let hp = h.state.practice.unwrap().enemy_hp;
        let mut budget = 0;
        pay(&mut h, id, 1000, &mut budget);
        assert_eq!(
            hp - h.state.practice.unwrap().enemy_hp,
            raw / u16::from(divisor)
        );
        assert_eq!(
            h.state.tactical.amount(),
            0,
            "magical WS never returns physical TP"
        );
    }
    let mut h = armed(Skill::Club, Some(Job::RedMage));
    native(&mut h);
    let mut budget = 2000;
    pay(&mut h, Id::PupShiningStrike, 1000, &mut budget);
    lab_ticks(&mut h, 180);
    if h.state.inventory.count(Item::BronzeKnife) == 0 {
        assert!(h.state.inventory.add(Item::BronzeKnife, 1));
    }
    assert!(send(&mut h, Command::EquipWeapon(Some(Item::BronzeKnife))));
    pay(&mut h, Id::PupGustSlash, 1000, &mut budget);
    let key = h.state.pfd_key(Target::Enemy(PRIEST)).unwrap();
    let cell = h.state.pfd_cell(key).unwrap();
    assert_eq!(
        cell.previous,
        Some(WsToken::Chain(crate::skillchains::Chain::Detonation))
    );
    assert_eq!(
        cell.source.unwrap().target,
        Target::Friendly(Recipient::Player)
    );
    assert_eq!(h.state.tactical.amount(), 0);
}

#[test]
fn puppetmaster_auxiliary_pet_mp_conservation_and_stale_generation_refusal() {
    let mut h = armed(Skill::Dagger, Some(Job::RedMage));
    native(&mut h);
    let r = hostile_pet(&mut h, PRIEST, false);
    let generation = h.state.pets.hostile().generation();
    assert!(send(
        &mut h,
        Command::SelectHostilePet {
            owner: PRIEST,
            generation
        }
    ));
    h.state.magic.mana = h.state.resource_caps().mp - 9;
    let pet = h.state.pets.hostile();
    let mp = pet.mp();
    let hp = pet.hp();
    let mut budget = 10_000;
    pay(&mut h, Id::PupEnergyDrain, 3000, &mut budget);
    let removed = mp - h.state.pets.hostile().mp();
    assert!(removed > 0 && removed <= 9);
    assert_eq!(h.state.magic.mana, h.state.resource_caps().mp - 9 + removed);
    assert_eq!(h.state.pets.hostile().hp(), hp);
    no_window(&h, Id::PupEnergyDrain);
    assert_eq!(r, h.state.pets.hostile().recipient().unwrap());
    lab_ticks(&mut h, 60);
    // Explicit lifetime replacement precondition, not a fabricated kill/hit.
    h.state.pets.hostile_mut().retire();
    let replacement = hostile_pet(&mut h, PRIEST, false);
    assert_ne!(replacement, r);
    h.state.selected_hostile_pet = Some((PRIEST, generation));
    h.state.tactical.weapon_skill_return(1000);
    let pet = h.state.pets.hostile();
    let mana = h.state.magic.mana;
    let tp = h.state.tactical.amount();
    assert!(!send(&mut h, Command::UseWeaponSkill(Id::PupEnergyDrain)));
    assert_eq!(h.state.pets.hostile(), pet);
    assert_eq!(h.state.magic.mana, mana);
    assert_eq!(h.state.tactical.amount(), tp);
    assert_eq!(h.state.puppetmaster_auxiliary.recovery(), 0);
}

#[test]
fn puppetmaster_auxiliary_actual_pet_physical_controls_int_and_paid_cast_stun() {
    for id in [
        Id::PupViperBite,
        Id::PupShadowstitch,
        Id::PupBrainshaker,
        Id::PupSkullbreaker,
        Id::PupJudgment,
    ] {
        let family = auxiliary::row(id).unwrap().family;
        let mut base = armed(
            family,
            Some(if family == Skill::Dagger {
                Job::RedMage
            } else {
                Job::WhiteMage
            }),
        );
        native(&mut base);
        let recipient = hostile_pet(&mut base, PRIEST, id == Id::PupBrainshaker);
        let generation = base.state.pets.hostile().generation();
        assert!(send(
            &mut base,
            Command::SelectHostilePet {
                owner: PRIEST,
                generation
            }
        ));
        let mut paid_mp = None;
        if id == Id::PupBrainshaker {
            // Initial injured automaton precondition; actual Cure admission
            // below debits MP and creates its genuine bound paid channel.
            let injury = base.state.pets.hostile().hp() / 3;
            base.state.pets.hostile_mut().receive_damage(injury);
            let before = base.state.pets.hostile().mp();
            assert!(puppetmaster_toolkit_actions::begin_spell(
                &mut base.state,
                true,
                crate::puppetmaster_toolkit::NativeSpell::Common(Spell::Cure),
                Target::Friendly(recipient)
            )
            .unwrap());
            assert!(base.state.pets.hostile().pending().is_some());
            assert!(base.state.pets.hostile().mp() < before);
            paid_mp = Some(base.state.pets.hostile().mp());
        }
        let mut stream = base.state.tactical.skills;
        let mut observed = false;
        for _ in 0..128 {
            let mut h = fork(&base);
            h.state.tactical.skills = stream;
            let hp = h.state.pets.hostile().hp();
            let mut budget = 3000;
            pay(&mut h, id, 3000, &mut budget);
            let p = h.state.pets.hostile();
            let applied = match id {
                Id::PupViperBite => p.remaining(Status::Poison) > 0,
                Id::PupShadowstitch => p.remaining(Status::Bind) > 0,
                Id::PupBrainshaker => p.remaining(Status::Stun) > 0,
                Id::PupSkullbreaker => h
                    .state
                    .pfd_key(Target::Friendly(recipient))
                    .and_then(|key| {
                        h.state
                            .puppetmaster_toolkit
                            .effect(key, EffectKind::IntelligenceDown)
                    })
                    .is_some(),
                _ => p.hp() < hp,
            };
            if applied {
                assert!(p.hp() < hp);
                assert_eq!(p.generation(), generation);
                if id == Id::PupBrainshaker {
                    assert_eq!(p.remaining(Status::Stun), 120);
                    assert!(p.pending().is_none());
                    assert!(h.state.puppetmaster_toolkit.hostile.pending.is_none());
                    assert_eq!(
                        Some(p.mp()),
                        paid_mp,
                        "interrupt never refunds the actual Cure cost"
                    );
                }
                observed = true;
                break;
            }
            stream.roll(100);
        }
        assert!(observed, "actual PET recipient never received {id:?}");
    }
}

#[test]
fn puppetmaster_auxiliary_real_starlight_outside_round_zero_full_and_pause_recovery() {
    let mut h = armed(Skill::Club, None);
    assert_eq!(h.state.resource_caps().mp, 0);
    // A utility action ignores the stale hostile selector and creates no Round.
    h.state.selected_hostile_pet = Some((PRIEST, 77));
    let mut budget = 10_000;
    pay(&mut h, Id::PupStarlight, 1000, &mut budget);
    assert!(h.state.practice.is_none());
    assert_eq!(h.state.magic.mana, 0);
    assert!(send(&mut h, Command::TogglePause));
    h.advance(1.).unwrap();
    assert_eq!(h.state.puppetmaster_auxiliary.recovery(), 60);
    assert!(send(&mut h, Command::TogglePause));
    for _ in 0..59 {
        h.advance(1. / 60.).unwrap();
    }
    assert_eq!(h.state.puppetmaster_auxiliary.recovery(), 1);
    h.advance(1. / 60.).unwrap();
    assert_eq!(h.state.puppetmaster_auxiliary.recovery(), 0);
    native(&mut h);
    pay(&mut h, Id::TrueStrike, 1000, &mut budget);
    assert!(!send(&mut h, Command::Attack));
    assert!(h.state.weapon_skill_blocker(Id::PupStarlight).is_some());
    let mut h = armed(Skill::Club, Some(Job::WhiteMage));
    h.state.magic.mana = h.state.resource_caps().mp - 5;
    let mut budget = 6000;
    pay(&mut h, Id::PupStarlight, 3000, &mut budget);
    assert_eq!(h.state.magic.mana, h.state.resource_caps().mp);
    lab_ticks(&mut h, 60);
    let full = h.state.magic.mana;
    pay(&mut h, Id::PupStarlight, 3000, &mut budget);
    assert_eq!(h.state.magic.mana, full);
    assert!(h.state.practice.is_none());
}

fn group(h: &mut Authority) -> [u32; 3] {
    use crate::area::{Actor, Binding, Definition, Role};
    let formation = crate::battle_group::builtin().unwrap().current(7).unwrap();
    assert_eq!(formation.members.len(), 3);
    let ids: [u32; 3] = formation.members.clone().try_into().unwrap();
    // Existing three native references and real initial HP. Only the arena
    // placement/encounter precondition is analytical; no victory is supplied.
    let area = Arc::new(
        Definition::new_with_spawn(
            Binding {
                scene: formation.scene,
                area_ordinal: formation.area,
                entity_slot: 6720 + u32::from(formation.area),
                entity_source: 31,
                area_source: 41,
            },
            ids.into_iter()
                .enumerate()
                .map(|(i, id)| Actor {
                    id,
                    source_row: id & 0xfff,
                    name: crate::enemies::builtin()
                        .unwrap()
                        .actor(id)
                        .unwrap()
                        .key
                        .clone(),
                    home: Vec3::new([1.7, 3., 8.][i], 0., 0.),
                    radius: 0.3,
                    height: 1.8,
                    role: Role::Hostile,
                })
                .collect(),
            Vec3::ZERO,
        )
        .unwrap(),
    );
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
    h.state.player.position = Vec3::ZERO;
    h.state.player.motion = Default::default();
    h.state.collision = Arc::new(CollisionWorld::new([
        [[-100., 0., -100.], [100., 0., 100.], [100., 0., -100.]],
        [[-100., 0., -100.], [-100., 0., 100.], [100., 0., 100.]],
    ]));
    let round = crate::practice::Round::for_career(
        crate::practice::Opponent::Area(ids[0]),
        h.state.health.hp,
        h.state.career,
    )
    .unwrap();
    h.state.practice = Some(round);
    h.state.battle_group =
        crate::battle_group::Group::begin(formation, round, h.state.career).unwrap();
    h.state.battle_magic = crate::battle_magic::State::begin(h.state.battle_group, round).unwrap();
    h.state.area_combat = crate::area_combat::Population::new(&area);
    h.state.area_motion =
        crate::area_motion::Motion::from_population(&area, &h.state.area_combat, h.state.practice);
    h.state.area = Some(area);
    h.state.selected_target = Some(ids[0]);
    h.state.auto_attack = None;
    h.state.enmity = Default::default();
    h.state.party_battle.reset_encounter(ids[0]);
    h.state.puppetmaster_feedback.arrive();
    ids
}

#[test]
fn puppetmaster_auxiliary_cyclone_actual_npc_area_pet_shell_and_primary_only_window() {
    let mut h = armed(Skill::Dagger, Some(Job::RedMage));
    let ids = group(&mut h);
    let recipient = hostile_pet(&mut h, ids[0], false);
    let p = h.state.pets.hostile();
    let hp = p.hp();
    assert!(h
        .state
        .pets
        .hostile_mut()
        .apply_benefit(crate::pets::Benefit {
            spell: Some(Spell::ShellIV),
            remaining: 600,
            pool: 0
        }));
    let mut unprotected = fork(&h);
    unprotected.state.pets.hostile_mut().clear_benefits();
    let mut far = fork(&h);
    assert!(far
        .state
        .pets
        .hostile_mut()
        .set_position(Vec3::new(10., 0., 0.), 0.));
    let before = ids.map(|id| h.state.round_for_actor(id).unwrap().enemy_hp);
    let mut budget = 1000;
    pay(&mut h, Id::PupCyclone, 1000, &mut budget);
    let mut budget = 1000;
    pay(&mut unprotected, Id::PupCyclone, 1000, &mut budget);
    let mut budget = 1000;
    pay(&mut far, Id::PupCyclone, 1000, &mut budget);
    assert!(h.state.round_for_actor(ids[0]).unwrap().enemy_hp < before[0]);
    assert!(h.state.round_for_actor(ids[1]).unwrap().enemy_hp < before[1]);
    assert_eq!(h.state.round_for_actor(ids[2]).unwrap().enemy_hp, before[2]);
    let protected = hp - h.state.pets.hostile().hp();
    let exposed = hp - unprotected.state.pets.hostile().hp();
    assert!(
        protected > 0 && protected < exposed,
        "actual Shell mitigates true magical area contact"
    );
    assert_eq!(far.state.pets.hostile().hp(), hp);
    assert_eq!(h.state.pets.hostile().recipient(), Some(recipient));
    assert_eq!(
        h.state
            .pfd_cells()
            .iter()
            .filter(|c| c.previous == Some(WsToken::Master(Id::PupCyclone)))
            .count(),
        1
    );
    assert_eq!(h.state.tactical.amount(), 0, "no per-target TP returns");
    for id in [ids[0], ids[1]] {
        assert!(
            h.state.enmity.entry(id, 0).is_some(),
            "actual player damage hate for each NPC"
        );
    }
    let mut undead = armed(Skill::Dagger, Some(Job::RedMage));
    puppetmaster_stringing_acceptance_tests::native(&mut undead, 0x01070001, 112);
    assert!(crate::control_magic::undead(undead.state.practice.unwrap()));
    undead.state.magic.mana = 0;
    let hp = undead.state.practice.unwrap().enemy_hp;
    let stream = undead.state.tactical.skills;
    let mut budget = 1000;
    pay(&mut undead, Id::PupEnergySteal, 1000, &mut budget);
    assert_eq!(undead.state.magic.mana, 0);
    assert_eq!(undead.state.practice.unwrap().enemy_hp, hp);
    assert_eq!(
        undead.state.tactical.skills, stream,
        "undead immunity precedes resist draw"
    );
}

#[test]
fn puppetmaster_auxiliary_moonlight_refreshes_only_real_party_room_and_weakness_caps() {
    let mut h = armed(Skill::Club, Some(Job::WhiteMage));
    let members = [
        Member::SanDoriaHealer,
        Member::SanDoriaMage,
        Member::SanDoriaSupport,
        Member::SanDoriaGuardian,
        Member::SanDoriaRanger,
    ];
    for member in members {
        h.state.career.recruit_companion(member).unwrap();
        if !h.state.career.party().is_active(member) {
            assert!(h.state.career.invite_companion(member).unwrap());
        }
    }
    h.state.party_battle.reconcile_level(h.state.career);
    let scene = pet_actions::scene(&h.state).0;
    h.state.party_battle.auxiliary_test_scene(scene);
    h.state
        .party_battle
        .auxiliary_test_weakness(Member::SanDoriaHealer, 600);
    for member in members {
        let caps = h.state.party_battle.member_caps(member);
        let actor = h.state.party_battle.auxiliary_test_actor(member);
        actor.hp = caps.hp;
        actor.mp = 0;
        actor.placed = true;
        actor.position = Vec3::new(1., 0., 0.);
        actor.route_home = actor.position;
    }
    // Labelled initial placement/resource/weakness preconditions. Actual MP
    // mutation below occurs only through the paid Moonlight/refresh_member path.
    let healer_cap = h.state.party_battle.member_caps(Member::SanDoriaHealer).mp;
    assert!(healer_cap > 2);
    h.state
        .party_battle
        .auxiliary_test_actor(Member::SanDoriaHealer)
        .mp = healer_cap - 2;
    h.state
        .party_battle
        .auxiliary_test_actor(Member::SanDoriaMage)
        .position = Vec3::new(20., 0., 0.);
    h.state
        .party_battle
        .auxiliary_test_actor(Member::SanDoriaSupport)
        .position = Vec3::new(-2., 0., 0.);
    h.state
        .party_battle
        .auxiliary_test_actor(Member::SanDoriaGuardian)
        .placed = false;
    h.state
        .party_battle
        .auxiliary_test_actor(Member::SanDoriaRanger)
        .hp = 0;
    h.state.collision = Arc::new(CollisionWorld::new([
        [[-100., 0., -100.], [100., 0., 100.], [100., 0., -100.]],
        [[-100., 0., -100.], [-100., 0., 100.], [100., 0., 100.]],
        [[-1., 0., -1.], [-1., 3., -1.], [-1., 3., 1.]],
        [[-1., 0., -1.], [-1., 3., 1.], [-1., 0., 1.]],
    ]));
    let before = members.map(|m| h.state.party_battle.actor(m).mp);
    let mp = h.state.magic.mana;
    let mut budget = 3000;
    pay(&mut h, Id::PupMoonlight, 3000, &mut budget);
    assert!(h.state.practice.is_none());
    assert_eq!(h.state.magic.mana, mp);
    assert_eq!(
        h.state.party_battle.actor(Member::SanDoriaHealer).mp,
        healer_cap
    );
    for (i, member) in members.into_iter().enumerate().skip(1) {
        assert_eq!(h.state.party_battle.actor(member).mp, before[i]);
    }
    assert_eq!(
        h.state.party_battle.weakness_ticks(Member::SanDoriaHealer),
        600
    );
    no_window(&h, Id::PupMoonlight);
}

#[test]
fn puppetmaster_auxiliary_actual_tp_chance_diff_and_miss_refusal_preserve_resources() {
    let mut base = armed(Skill::Dagger, Some(Job::RedMage));
    native(&mut base);
    let mut stream = base.state.tactical.skills;
    let mut observed = false;
    for _ in 0..128 {
        let mut low = fork(&base);
        let mut high = fork(&base);
        low.state.tactical.skills = stream;
        high.state.tactical.skills = stream;
        let mut budget = 1000;
        pay(&mut low, Id::PupShadowstitch, 1000, &mut budget);
        let mut budget = 3000;
        pay(&mut high, Id::PupShadowstitch, 3000, &mut budget);
        if !low
            .state
            .mixed
            .control
            .bound(&low.state.battle_group.controls, PRIEST)
            && high
                .state
                .mixed
                .control
                .bound(&high.state.battle_group.controls, PRIEST)
        {
            assert_eq!(
                hits(&low, Id::PupShadowstitch),
                hits(&high, Id::PupShadowstitch)
            );
            assert!(hits(&high, Id::PupShadowstitch)[0] > 0);
            observed = true;
            break;
        }
        stream.roll(100);
    }
    assert!(
        observed,
        "real TP changes proc chance, not the fixed Bind duration"
    );
    let mut h = armed(Skill::Club, Some(Job::WhiteMage));
    native(&mut h);
    let round = h.state.practice.unwrap();
    let duel = crate::physical::duel(&h.state, round, None).unwrap();
    let mut stream = h.state.tactical.skills;
    let mut found = false;
    for _ in 0..256 {
        let mut candidate = stream;
        if !crate::weapon_skills::resolve_hit(
            Id::PupJudgment,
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
    assert!(found);
    let hp = h.state.practice.unwrap().enemy_hp;
    let mut budget = 1000;
    pay(&mut h, Id::PupJudgment, 1000, &mut budget);
    assert_eq!(hits(&h, Id::PupJudgment), [0]);
    assert_eq!(h.state.practice.unwrap().enemy_hp, hp);
    assert_eq!(h.state.tactical.amount(), 0);
    no_window(&h, Id::PupJudgment);
    let mut h = armed(Skill::Dagger, Some(Job::RedMage));
    native(&mut h);
    // Actual selected support is retained, but the real solo suppression query
    // removes its EX permission. Entry itself is not claimed by this fixture.
    h.state.career.set_solo_trial(true).unwrap();
    h.state.tactical.weapon_skill_return(1000);
    let before = Box::new(h.checkpoint());
    assert!(!send(&mut h, Command::UseWeaponSkill(Id::PupCyclone)));
    assert_eq!(&h.checkpoint(), before.as_ref());
}

#[test]
fn puppetmaster_auxiliary_wire196_adopts_only_at_actual_quiet_source_without_grants() {
    let mut h = base();
    let before = Box::new(h.checkpoint());
    assert!(send(&mut h, Command::AdoptPuppetmasterAuxiliary));
    assert!(h.state.puppetmaster_auxiliary.adopted());
    assert_eq!(h.state.puppetmaster_auxiliary.recovery(), 0);
    assert_eq!(h.state.tactical, before.tactical);
    assert_eq!(h.state.inventory, before.inventory);
    assert_eq!(h.state.wallet, before.wallet);
    assert_eq!(h.state.career, before.career);
    assert_eq!(h.state.magic, before.magic);
    assert_eq!(h.state.health, before.health);
    let adopted = Box::new(h.checkpoint());
    assert!(!send(&mut h, Command::AdoptPuppetmasterAuxiliary));
    assert_eq!(&h.checkpoint(), adopted.as_ref());
    for case in 0..5 {
        let mut h = base();
        match case {
            0 => h.state.puppetmaster_auxiliary_available = false,
            1 => h.state.player.position = Vec3::new(20., 0., 0.),
            2 => h.state.paused = true,
            3 => h.state.puppetmaster_toolkit = Default::default(),
            4 => h.state.puppetmaster_rewards = Default::default(),
            _ => unreachable!(),
        }
        let before = Box::new(h.checkpoint());
        assert!(h.state.puppetmaster_auxiliary_adoption_blocker().is_some());
        assert!(!send(&mut h, Command::AdoptPuppetmasterAuxiliary));
        assert_eq!(&h.checkpoint(), before.as_ref());
    }
    let mut wire = Request {
        sequence: 1,
        command: Command::AdoptPuppetmasterAuxiliary,
    }
    .encode()
    .unwrap();
    wire[20] = 1;
    assert!(Request::decode(&wire).is_err());
}

#[test]
fn puppetmaster_auxiliary_all13_actual_commands_pay_once_and_use_correct_recipient_model() {
    for row in auxiliary::ROWS {
        let selected = if row.family == Skill::Dagger {
            Job::RedMage
        } else {
            Job::WhiteMage
        };
        let mut h = armed(row.family, Some(selected));
        if !matches!(row.kind, Kind::SelfMp | Kind::PartyMp) {
            native(&mut h);
        }
        let hp = h.state.practice.map(|r| r.enemy_hp);
        let mana = h.state.magic.mana;
        let budget = 30_000;
        let mut remaining = budget;
        let read = Box::new(h.checkpoint());
        h.state.puppetmaster_auxiliary_mp_quote(row.id);
        h.state.puppetmaster_auxiliary_magic_quote(row.id);
        h.state.puppetmaster_auxiliary_target_mp();
        h.state.puppetmaster_auxiliary_mp_recipients();
        assert_eq!(&h.checkpoint(), read.as_ref(), "read-only readiness");
        pay(&mut h, row.id, 1000, &mut remaining);
        assert!(remaining < budget);
        match row.kind {
            Kind::Physical => assert_eq!(hits(&h, row.id).len(), 1),
            Kind::Wind | Kind::WindArea | Kind::Light => {
                assert_eq!(hits(&h, row.id).len(), 1);
                assert!(h.state.practice.unwrap().enemy_hp < hp.unwrap());
            }
            _ => {
                assert!(hits(&h, row.id).is_empty());
                assert_eq!(h.state.practice.map(|r| r.enemy_hp), hp);
                no_window(&h, row.id);
                assert!(h.state.magic.mana >= mana);
            }
        }
        let paid = Box::new(h.checkpoint());
        assert!(!send(&mut h, Command::UseWeaponSkill(row.id)));
        assert_eq!(&h.checkpoint(), paid.as_ref());
    }
}

#[test]
fn puppetmaster_auxiliary_actual_npc_mp_is_conserved_room_clamped_and_exhausted() {
    let mut h = armed(Skill::Dagger, Some(Job::RedMage));
    native(&mut h);
    let target = puppetmaster_auxiliary_shared::enemy_mp(&h.state, PRIEST).unwrap();
    assert!(target > 100);
    h.state.magic.mana = h.state.resource_caps().mp - 7;
    let hp = h.state.practice.unwrap().enemy_hp;
    let mut budget = 20_000;
    pay(&mut h, Id::PupEnergySteal, 3000, &mut budget);
    let taken = target - puppetmaster_auxiliary_shared::enemy_mp(&h.state, PRIEST).unwrap();
    assert!(taken > 0 && taken <= 7);
    assert_eq!(h.state.magic.mana, h.state.resource_caps().mp - 7 + taken);
    assert_eq!(h.state.practice.unwrap().enemy_hp, hp);
    no_window(&h, Id::PupEnergySteal);
    lab_ticks(&mut h, 60);
    // Explicit finite pool precondition after unrelated prior consumption.
    let remaining = h
        .state
        .mixed
        .control
        .mp(&h.state.battle_group.controls, PRIEST)
        .unwrap();
    assert_eq!(
        h.state
            .battle_group
            .controls
            .drain_mp(PRIEST, remaining - 3),
        remaining - 3
    );
    h.state.magic.mana = 0;
    for _ in 0..8 {
        pay(&mut h, Id::PupEnergyDrain, 3000, &mut budget);
        if h.state
            .mixed
            .control
            .mp(&h.state.battle_group.controls, PRIEST)
            == Some(0)
        {
            break;
        }
        lab_ticks(&mut h, 60);
    }
    assert_eq!(
        h.state
            .mixed
            .control
            .mp(&h.state.battle_group.controls, PRIEST),
        Some(0)
    );
    assert_eq!(h.state.magic.mana, 3);
    lab_ticks(&mut h, 60);
    let r = h.state.practice;
    h.state.battle_group.controls.prepare_pools(&[r]);
    let mp = h.state.magic.mana;
    pay(&mut h, Id::PupEnergyDrain, 1000, &mut budget);
    assert_eq!(
        puppetmaster_auxiliary_shared::enemy_mp(&h.state, PRIEST),
        Some(0)
    );
    assert_eq!(h.state.magic.mana, mp);
    assert_eq!(h.state.practice.unwrap().enemy_hp, hp);
}
