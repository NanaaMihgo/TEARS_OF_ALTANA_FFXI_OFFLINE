//! Master-action acceptance through actual wire177 commands. The private career,
//! component, merit pool and analytical encounter fixtures represent explicitly
//! seeded earned prerequisites; they are not a native quest playthrough.
use super::*;
use crate::{
    jobs::Job,
    loadout::Slot,
    pets::{Admission, Kind, Order, Owner, Recipient, Status, Target},
    puppetmaster::{Ability, Action as PetAction, Merits},
    puppetmaster_rewards::Merit,
};
use std::sync::Arc;

fn send(h: &mut Authority, command: Command) -> Result<bool, String> {
    let request = Request {
        sequence: h.next_sequence(),
        command,
    };
    let bytes = request.encode()?;
    if matches!(command, Command::UsePuppetmasterAbility(_)) {
        assert_eq!(bytes[9], 177);
    }
    assert_eq!(Request::decode(&bytes)?, request);
    h.receive(&bytes)
}
fn ability(h: &mut Authority, action: Ability) -> Result<bool, String> {
    send(h, Command::UsePuppetmasterAbility(action))
}
fn neutral(h: &mut Authority) {
    // Canonicalize ordinary inherited target/reconciliation state before a
    // refusal comparison. Death first synchronizes the round, then the next
    // command clears the former party target. Neither pass advances a clock.
    for _ in 0..2 {
        send(
            h,
            Command::Input {
                movement: Vec2::ZERO,
                yaw: 0.,
            },
        )
        .unwrap();
    }
}
fn fixture(level: u8, ranks: u8) -> Authority {
    fixture_in(level, ranks, 1)
}
fn fixture_in(level: u8, ranks: u8, formation_id: u32) -> Authority {
    let party = summoner_tests::at_level(level).state.career.saved_party();
    let mut h = puppetmaster_actions::fixture(level);
    h.state.career.restore_party(party).unwrap();
    h.state
        .party_abilities
        .adopt(
            h.state.career,
            h.state.party_battle.physical,
            h.state.tactical.abilities,
            true,
        )
        .unwrap();
    if level == 75 {
        h.state.merits.earn(10 * crate::merits::POINTS_PER_EXCESS);
        for merit in [Merit::RoleReversal, Merit::Ventriloquy] {
            for _ in 0..ranks {
                assert!(h
                    .state
                    .puppetmaster_rewards
                    .spend(h.state.career, &mut h.state.merits, merit)
                    .unwrap());
            }
        }
    }
    // Three existing native enemy definitions in the existing formation. Only
    // local poses/floor are analytical; no new content/reference is invented.
    let formation = crate::battle_group::builtin()
        .unwrap()
        .current(formation_id)
        .unwrap();
    let actors = formation
        .members
        .iter()
        .enumerate()
        .map(|(i, &id)| crate::area::Actor {
            id,
            source_row: id & 0x0fff,
            name: crate::enemies::builtin()
                .unwrap()
                .actor(id)
                .unwrap()
                .key
                .clone(),
            home: Vec3::new(1.7 + i as f32 * 5., 0., 0.),
            radius: 0.3,
            height: 1.8,
            role: crate::area::Role::Hostile,
        })
        .collect();
    let area = Arc::new(
        crate::area::Definition::new_with_spawn(
            crate::area::Binding {
                scene: formation.scene,
                area_ordinal: formation.area,
                entity_slot: 6851,
                entity_source: 91,
                area_source: 92,
            },
            actors,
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
    h.state.collision = Arc::new(CollisionWorld::new([
        [[-100., 0., -100.], [100., 0., 100.], [100., 0., -100.]],
        [[-100., 0., -100.], [-100., 0., 100.], [100., 0., 100.]],
    ]));
    h.state.player.position = Vec3::ZERO;
    h.state.player.motion = Default::default();
    h.state.health.hp = h.state.resource_caps().hp;
    h.state.practice = Some(
        crate::practice::Round::for_career(
            crate::practice::Opponent::Area(formation.members[0]),
            h.state.health.hp,
            h.state.career,
        )
        .unwrap(),
    );
    h.state.battle_group =
        crate::battle_group::Group::begin(formation, h.state.practice.unwrap(), h.state.career)
            .unwrap();
    h.state.area_combat = crate::area_combat::Population::new(&area);
    h.state.area_motion =
        crate::area_motion::Motion::from_population(&area, &h.state.area_combat, h.state.practice);
    h.state.area = Some(area);
    h.state.battle_magic =
        crate::battle_magic::State::begin(h.state.battle_group, h.state.practice.unwrap()).unwrap();
    h.state.selected_target = Some(formation.members[0]);
    h.state.auto_attack = None;
    h.state.enmity = Default::default();
    h.state.party_battle.reset_encounter(formation.members[0]);
    assert!(ability(&mut h, Ability::Activate).unwrap());
    let (scene, population) = pet_actions::scene(&h.state);
    assert!(h
        .state
        .pets
        .player_mut()
        .place(scene, population, Vec3::new(0., 0., 1.), 0.));
    h.state.pets.player_mut().set_order(Order::Stay);
    neutral(&mut h);
    h
}
fn enemy(h: &Authority) -> u32 {
    h.state.practice.unwrap().opponent.npc_id()
}
fn hp(h: &mut Authority, master: u16, pet: u16) {
    assert!(master > 0 && master <= h.state.resource_caps().hp);
    h.state.health.hp = master;
    sync_player_hp(&mut h.state);
    let caps = puppetmaster_actions::effective_caps(&h.state, h.state.pets.player());
    assert!(pet > 0 && pet <= caps.hp);
    let before = h.state.pets.player().hp();
    if before > pet {
        h.state.pets.player_mut().receive_damage(before - pet);
    } else {
        h.state.pets.player_mut().heal_capped(pet - before, caps.hp);
    }
    assert_eq!(h.state.pets.player().hp(), pet);
}
fn refuses(h: &mut Authority, action: Ability) {
    neutral(h);
    refuses_canonical(h, action);
}
fn refuses_canonical(h: &mut Authority, action: Ability) {
    let before = Box::new(h.checkpoint());
    assert!(!ability(h, action).unwrap());
    assert_eq!(&h.checkpoint(), before.as_ref());
}
fn complete_support(career: &mut crate::jobs::Career) {
    // These exact source items are seeded fixture inputs. Run the existing
    // acquisition mutators so both SJB flags AND its career policy advance.
    if !career.support().ready() {
        assert!(career.accept_elder_memories().unwrap());
        let mut quest_items = crate::inventory::Bag::default();
        for item in crate::support_job::ITEMS {
            assert!(quest_items.add(item, 1));
            assert_eq!(career.trade_elder_memories(&mut quest_items), Some(item));
        }
        assert!(career.observe_support_zone());
    }
    assert!(career.support().ready());
}
fn caster_support(h: &mut Authority, job: Job) {
    // Seed earned caster37 and a completed Elder Memories record. Selection still
    // uses the real permitted support API; it grants no EXP or resources.
    let mut career = h.state.career;
    let rules = crate::job_content::rules_for(career).unwrap();
    let context = crate::jobs::ChangeContext {
        at_job_change_location: true,
        alive: true,
        ..Default::default()
    };
    assert!(career.change_main(job, context, rules).unwrap());
    let earned = crate::campaign::progression()
        .unwrap()
        .threshold(37)
        .unwrap();
    career
        .award(earned.saturating_sub(career.xp_of(job)), rules)
        .unwrap();
    assert!(career
        .change_main(Job::Puppetmaster, context, rules)
        .unwrap());
    complete_support(&mut career);
    assert!(career.select_support(Some(job), context).unwrap());
    let (selected, level) = career.support_level_for_selected(rules).unwrap().unwrap();
    assert_eq!(selected, job);
    assert!(level >= 37);
    h.state.career = career;
    h.state.magic.mana = h.state.resource_caps().mp;
    assert!(h.state.magic.mana > 0);
    neutral(h);
}

#[test]
fn puppetmaster_master_role_reversal_wire_swaps_absolute_quantities_and_distinct_caps() {
    for (master, pet) in [(1, 400), (300, 19), (257, 257)] {
        let mut h = fixture(75, 1);
        caster_support(&mut h, Job::WhiteMage);
        hp(&mut h, master, pet);
        h.state.magic.mana = h.state.magic.mana.min(17);
        h.state.tactical.weapon_skill_return(247);
        h.state.pets.player_mut().grant_tp(719);
        assert!(h.state.pets.player_mut().spend_mp(11));
        assert!(h.state.magic.mana > 0);
        assert_ne!(h.state.magic.mana, h.state.pets.player().mp());
        let p = h.state.pets.player();
        let caps = puppetmaster_actions::effective_caps(&h.state, p);
        let fighter = pet_actions::fighter_with_effects(&h.state, p).unwrap();
        let before = Box::new(h.checkpoint());
        assert!(ability(&mut h, Ability::RoleReversal).unwrap());
        let after = h.state.pets.player();
        assert_eq!(h.state.health.hp, pet.min(h.state.resource_caps().hp));
        assert_eq!(after.hp(), master.min(caps.hp));
        assert_eq!(h.state.practice.unwrap().player_hp, h.state.health.hp);
        assert_eq!(h.state.magic, before.magic);
        assert_eq!(h.state.tactical, before.tactical);
        assert_eq!((after.mp(), after.tp()), (p.mp(), p.tp()));
        assert_eq!(after.generation(), p.generation());
        assert_eq!(after.profile_reference(), p.profile_reference());
        assert_eq!(after.caps(), p.caps());
        assert_eq!(puppetmaster_actions::effective_caps(&h.state, after), caps);
        assert_eq!(
            pet_actions::fighter_with_effects(&h.state, after).unwrap(),
            fighter
        );
        assert_eq!(h.state.party_battle, before.party_battle);
        assert_eq!(h.state.puppetmaster.recast(Ability::RoleReversal), 300 * 60);
        refuses(&mut h, Ability::RoleReversal);
    }

    // Harlequin's configured maximum is925 at75. The hero cap is deliberately
    // unequal; both recipient clamps are checked using actual resource caps.
    let mut h = fixture(75, 1);
    let hero_cap = h.state.resource_caps().hp;
    let pet_cap = puppetmaster_actions::effective_caps(&h.state, h.state.pets.player()).hp;
    assert_ne!(hero_cap, pet_cap);
    hp(&mut h, hero_cap, pet_cap);
    assert!(ability(&mut h, Ability::RoleReversal).unwrap());
    assert_eq!(h.state.health.hp, hero_cap.min(pet_cap));
    assert_eq!(h.state.pets.player().hp(), hero_cap.min(pet_cap));
}

#[test]
fn puppetmaster_master_both_actions_preserve_a_real_paid_pet_cast_and_its_resources() {
    for action in [Ability::RoleReversal, Ability::Ventriloquy] {
        let mut h = fixture(75, 5);
        hp(&mut h, 17, 300);
        let id = enemy(&h);
        let (scene, population) = pet_actions::scene(&h.state);
        h.state
            .enmity
            .claim(id, 0, 71, 133, scene, population)
            .unwrap();
        h.state.pets.player_mut().set_enmity(id, 19, 43).unwrap();
        assert!(h
            .state
            .pets
            .player_mut()
            .set_target(Some(Target::Enemy(id))));
        assert!(h.state.pets.player_mut().set_order(Order::Attack));
        // Explicitly seeded earned magic12 also makes Cure eligible under an
        // already adopted PTK policy. No cast/MP/receipt is fabricated.
        for _ in 0..12 {
            assert!(h.state.puppetmaster.award_skill(2, 75));
        }
        let mp = h.state.pets.player().mp();
        assert!(puppetmaster_actions::begin_ready_action(&mut h.state, false).unwrap());
        let pending = h
            .state
            .pets
            .player()
            .pending()
            .expect("autonomous paid PET cast");
        let expected_action = if h.state.puppetmaster_toolkit.adopted() {
            crate::puppetmaster_toolkit::NativeSpell::Common(crate::spellbook::Spell::Cure).action()
        } else {
            PetAction::Cure as u16
        };
        assert_eq!(pending.action, expected_action);
        assert!(pending.paid_mp > 0);
        assert_eq!(h.state.pets.player().mp(), mp - pending.paid_mp);
        let p = h.state.pets.player();
        let receipt = h.state.puppetmaster.player.pending;
        let clock = h.state.puppetmaster.player.spell_clock;
        let toolkit_receipt = h.state.puppetmaster_toolkit.player.pending;
        let circuit_receipt = h.state.puppetmaster_circuits.player.pending;
        let feedback_channel = h.state.puppetmaster_feedback.player.channel;
        assert!(ability(&mut h, action).unwrap());
        assert_eq!(h.state.pets.player().pending(), Some(pending));
        assert_eq!(h.state.pets.player().recovery(), p.recovery());
        assert_eq!(h.state.puppetmaster.player.pending, receipt);
        assert_eq!(h.state.puppetmaster.player.spell_clock, clock);
        assert_eq!(h.state.puppetmaster_toolkit.player.pending, toolkit_receipt);
        assert_eq!(
            h.state.puppetmaster_circuits.player.pending,
            circuit_receipt
        );
        assert_eq!(
            h.state.puppetmaster_feedback.player.channel,
            feedback_channel
        );
        assert_eq!(h.state.pets.player().mp(), p.mp());
        assert_eq!(h.state.pets.player().tp(), p.tp());
        assert_eq!(
            h.state.puppetmaster.recast(action),
            action.recast(Merits {
                role_reversal: 5,
                ventriloquy: 5,
                ..Default::default()
            })
        );
        refuses(&mut h, action);
    }
}

#[test]
fn puppetmaster_master_ventriloquy_exchanges_selected_ce_and_ve_only_and_controls_real_victim() {
    for pet_wins_before in [false, true] {
        // The low-level Ghelsba enemy cannot reliably penetrate a level75
        // automaton. Existing Yorgos64 supplies an actual damaging melee foe;
        // the two existing casters remain controlled during this proof.
        let mut h = fixture_in(75, 1, 7);
        let id = enemy(&h);
        let other = h.state.battle_group.secondary_ids()[0].unwrap();
        let companion = crate::party::Member::SanDoriaGuardian;
        h.state.career.recruit_companion(companion).unwrap();
        h.state.career.invite_companion(companion).unwrap();
        h.state
            .party_battle
            .set_order(crate::party_battle::Order::Hold);
        // Real companion placement, with all opponents temporarily controlled.
        for target in h
            .state
            .battle_group
            .rounds(h.state.practice)
            .into_iter()
            .flatten()
        {
            h.state.battle_group.controls.apply(
                target.opponent.npc_id(),
                crate::spellbook::Spell::SleepII,
                1,
            );
        }
        h.advance(1. / 60.).unwrap();
        assert!(h.state.party_battle.actor(companion).placed);
        let (scene, population) = pet_actions::scene(&h.state);
        let (master, pet) = if pet_wins_before {
            ((17, 43), (4300, 3701))
        } else {
            ((4300, 3701), (17, 43))
        };
        h.state
            .enmity
            .set_entry(id, 0, master.0, master.1, scene, population)
            .unwrap();
        h.state
            .enmity
            .set_entry(id, companion as u8, 5, 7, scene, population)
            .unwrap();
        h.state
            .enmity
            .set_entry(other, 0, 901, 307, scene, population)
            .unwrap();
        h.state
            .pets
            .player_mut()
            .set_enmity(id, pet.0, pet.1)
            .unwrap();
        h.state
            .pets
            .player_mut()
            .set_enmity(other, 113, 997)
            .unwrap();
        neutral(&mut h);
        assert_eq!(
            pet_actions::defender(&h.state, id).is_some(),
            pet_wins_before
        );
        let other_master = h.state.enmity.entry(other, 0);
        let other_pet = h.state.pets.player().enmity_entry(other);
        let companion_hate = h.state.enmity.entry(id, companion as u8);
        let resources = (
            h.state.health.hp,
            h.state.magic.mana,
            h.state.tactical.amount(),
            h.state.pets.player().hp(),
            h.state.pets.player().mp(),
            h.state.pets.player().tp(),
        );
        assert!(ability(&mut h, Ability::Ventriloquy).unwrap());
        assert_eq!(h.state.enmity.entry(id, 0), Some(pet));
        assert_eq!(h.state.pets.player().enmity_entry(id), Some(master));
        assert_eq!(h.state.enmity.entry(other, 0), other_master);
        assert_eq!(h.state.pets.player().enmity_entry(other), other_pet);
        assert_eq!(h.state.enmity.entry(id, companion as u8), companion_hate);
        assert_eq!(
            resources,
            (
                h.state.health.hp,
                h.state.magic.mana,
                h.state.tactical.amount(),
                h.state.pets.player().hp(),
                h.state.pets.player().mp(),
                h.state.pets.player().tp()
            )
        );
        assert_eq!(
            pet_actions::defender(&h.state, id).is_some(),
            !pet_wins_before
        );
        refuses(&mut h, Ability::Ventriloquy);

        // Release only the selected foe. Enemy combat chooses its own recipient;
        // the test does not call a manually addressed damage producer.
        h.state.battle_group.controls = Default::default();
        for target in h.state.battle_group.secondary_ids().into_iter().flatten() {
            h.state
                .battle_group
                .controls
                .apply(target, crate::spellbook::Spell::SleepII, 1);
        }
        let hero_hp = h.state.health.hp;
        let pet_hp = h.state.pets.player().hp();
        for _ in 0..4800 {
            assert!(
                h.state
                    .battle_group
                    .secondary_ids()
                    .into_iter()
                    .flatten()
                    .all(|other| {
                        h.state
                            .mixed
                            .control
                            .asleep(&h.state.battle_group.controls, other)
                    }),
                "unselected foes must stay controlled for the entire observation"
            );
            h.advance(1. / 60.).unwrap();
            if h.state.health.hp < hero_hp || h.state.pets.player().hp() < pet_hp {
                break;
            }
        }
        if pet_wins_before {
            assert!(
                h.state.health.hp < hero_hp,
                "ordinary foe must hit new hero recipient"
            );
            assert_eq!(h.state.pets.player().hp(), pet_hp);
        } else {
            assert!(
                h.state.pets.player().hp() < pet_hp,
                "ordinary foe must hit new PET recipient"
            );
            assert_eq!(h.state.health.hp, hero_hp);
            let recipient = h.state.pets.player().recipient().unwrap();
            assert!(h.state.battle.entries().iter().any(|e| matches!(
                e.kind,
                crate::battle::Kind::PetHit {
                    pet,
                    target: Target::Enemy(source),
                    amount,
                    outgoing: false,
                } if pet == recipient && source == id && amount > 0
            )));
        }
    }
}

#[test]
fn puppetmaster_master_actions_require_paid_merits_level_animator_live_owned_pet_and_sight() {
    for action in [Ability::RoleReversal, Ability::Ventriloquy] {
        for case in 0..13 {
            let mut h = fixture(
                if case == 1 { 74 } else { 75 },
                if case == 0 { 0 } else { 1 },
            );
            match case {
                0 | 1 => {}
                2 => {
                    assert!(h
                        .state
                        .inventory
                        .equip_slot(Slot::Range, None, h.state.career));
                }
                3 => {
                    h.state.pets.player_mut().retire();
                }
                4 => {
                    h.state.pets.player_mut().receive_damage(u16::MAX);
                }
                5 => {
                    h.state
                        .pets
                        .player_mut()
                        .apply_status(Status::Sleep, 600, 0);
                }
                6 => {
                    h.state.pets.player_mut().apply_status(Status::Stun, 120, 0);
                }
                7 => {
                    let (s, p) = pet_actions::scene(&h.state);
                    assert!(h
                        .state
                        .pets
                        .player_mut()
                        .place(s, p, Vec3::new(21., 0., 0.), 0.));
                }
                8 => {
                    h.state.collision = Arc::new(CollisionWorld::new([
                        [[-2., 0., 0.5], [2., 0., 0.5], [2., 4., 0.5]],
                        [[-2., 0., 0.5], [2., 4., 0.5], [-2., 4., 0.5]],
                    ]));
                    assert!(h
                        .state
                        .collision
                        .segment_hit(
                            h.state.player.position + Vec3::Y,
                            h.state.pets.player().position() + Vec3::Y
                        )
                        .is_some());
                }
                9 => {
                    h.state.paused = true;
                }
                10 => {
                    h.state.health.hp = 0;
                    sync_player_hp(&mut h.state);
                }
                11 => {
                    h.state.puppetmaster_effects.adopt();
                    h.state.puppetmaster_triggers.adopt();
                    h.state.puppetmaster_feedback.adopt();
                    h.state.puppetmaster_circuits.adopt();
                    puppetmaster_feedback_actions::reconcile(&mut h.state).unwrap();
                    puppetmaster_circuits_actions::reconcile(&mut h.state).unwrap();
                    let key = puppetmaster_feedback_actions::key(
                        &mut h.state,
                        Target::Friendly(Recipient::Player),
                    )
                    .unwrap()
                    .unwrap();
                    h.state
                        .puppetmaster_circuits
                        .allocate_cell(key)
                        .unwrap()
                        .stun_remaining = 120;
                    assert!(h.state.player_action_blocked());
                }
                12 => {
                    // Valid native caster-state fixture with real Sleep storage.
                    h = fixture_in(75, 1, 7);
                    let mut bytes = h.state.battle_magic.encode();
                    bytes[128..130].copy_from_slice(&600u16.to_le_bytes());
                    h.state.battle_magic = crate::battle_magic::State::decode(&bytes).unwrap();
                    assert!(h.state.player_asleep());
                }
                _ => unreachable!(),
            }
            assert!(
                h.state.puppetmaster_ability_blocker(action).is_some(),
                "case{case} {action:?}"
            );
            refuses(&mut h, action);
        }
        for profile in [4, 5] {
            let mut foreign = fixture(75, 1);
            if profile == 4 {
                caster_support(&mut foreign, Job::Summoner);
            }
            foreign.state.pets.player_mut().retire();
            neutral(&mut foreign);
            let (scene, pop) = pet_actions::scene(&foreign.state);
            // Actual called Avatar4 has the wrong kind. Legacy automaton5 has
            // the right kind but no owned configurable assembly mapping.
            let called = Admission::called(
                Owner::Player,
                profile,
                if profile == 4 { 37 } else { 75 },
                scene,
                pop,
            )
            .unwrap();
            assert_eq!(called.kind == Kind::Automaton, profile == 5);
            assert!(foreign.state.pets.player_mut().admit(called).unwrap());
            assert!(foreign
                .state
                .pets
                .player_mut()
                .place(scene, pop, Vec3::X, 0.));
            let generation = foreign.state.pets.player().generation();
            assert!(foreign.state.puppetmaster_ability_blocker(action).is_some());
            // No neutral reconciliation after this explicit foreign fixture:
            // prove the requested refusal while that exact PET still exists.
            refuses_canonical(&mut foreign, action);
            assert!(foreign.state.pets.player().alive());
            assert_eq!(foreign.state.pets.player().generation(), generation);
            assert_eq!(
                foreign.state.pets.player().profile_reference().unwrap().id,
                profile
            );
        }
    }
}

#[test]
fn puppetmaster_master_ventriloquy_ties_zeros_missing_selection_and_capacity_are_atomic() {
    for (hero, pet) in [((50, 70), (50, 70)), ((71, 13), (0, 0)), ((0, 0), (91, 37))] {
        let mut h = fixture(75, 1);
        let id = enemy(&h);
        let (scene, pop) = pet_actions::scene(&h.state);
        h.state
            .enmity
            .set_entry(id, 0, hero.0, hero.1, scene, pop)
            .unwrap();
        h.state
            .pets
            .player_mut()
            .set_enmity(id, pet.0, pet.1)
            .unwrap();
        assert!(ability(&mut h, Ability::Ventriloquy).unwrap());
        assert_eq!(h.state.enmity.entry(id, 0), Some(pet));
        assert_eq!(
            h.state.pets.player().enmity_entry(id),
            (hero != (0, 0)).then_some(hero)
        );
        assert_eq!(
            pet_actions::defender(&h.state, id).is_some(),
            hero.0 + hero.1 > pet.0 + pet.1
        );
    }
    let mut missing = fixture(75, 1);
    missing.state.selected_target = None;
    refuses(&mut missing, Ability::Ventriloquy);
    let mut disabled = fixture(75, 1);
    disabled.state.party_abilities = Default::default();
    refuses(&mut disabled, Ability::Ventriloquy);

    // Bounded setter check: absent zero is a no-op, even when every real slot
    // is occupied. A nonzero new target must still refuse without mutation.
    let mut h = fixture(75, 1);
    let p = h.state.pets.player_mut();
    for id in 1..=crate::pets::HATE_CAPACITY as u32 {
        p.set_enmity(id, 7, 11).unwrap();
    }
    let before = *p;
    assert_eq!(p.set_enmity(99, 0, 0), Ok(false));
    assert_eq!(*p, before);
    assert!(p.set_enmity(99, 1, 0).is_err());
    assert_eq!(*p, before);
}

#[test]
fn puppetmaster_master_actions_accept_twenty_metres_and_refuse_support_only_or_hostile_pet() {
    for action in [Ability::RoleReversal, Ability::Ventriloquy] {
        let mut boundary = fixture(75, 1);
        let (scene, population) = pet_actions::scene(&boundary.state);
        assert!(boundary.state.pets.player_mut().place(
            scene,
            population,
            Vec3::new(20., 0., 0.),
            0.
        ));
        assert_eq!(boundary.state.puppetmaster_ability_blocker(action), None);
        assert!(ability(&mut boundary, action).unwrap());

        let mut support = fixture(75, 1);
        // Seed a valid unlocked support record, preserving both jobs' earned
        // roster EXP. Ordinary PUP selection remains gated independently.
        let mut career = support.state.career;
        complete_support(&mut career);
        let rules = crate::job_content::rules_for(career).unwrap();
        assert!(career
            .change_main(
                Job::Summoner,
                crate::jobs::ChangeContext {
                    at_job_change_location: true,
                    alive: true,
                    ..Default::default()
                },
                rules
            )
            .unwrap());
        let mut extension = career.encode_support_extension();
        extension[16] = Job::Puppetmaster as u8;
        career.restore_support_extension(&extension).unwrap();
        assert_eq!(crate::puppetmaster::effective_level(career), 75);
        support.state.career = career;
        // Replace the former main75 PET with a legally eligible support 75 PET,
        // so the refusal demonstrates main-only/75 rather than pet retirement.
        let profile = support.state.pets.player().profile_reference().unwrap().id;
        support.state.pets.player_mut().retire();
        let (scene, population) = pet_actions::scene(&support.state);
        let admission = Admission::called(Owner::Player, profile, 75, scene, population).unwrap();
        assert!(support.state.pets.player_mut().admit(admission).unwrap());
        assert!(support
            .state
            .pets
            .player_mut()
            .place(scene, population, Vec3::X, 0.));
        assert!(support.state.puppetmaster_ability_blocker(action).is_some());
        refuses(&mut support, action);
        assert!(support.state.pets.player().alive());
        assert_eq!(support.state.pets.player().level(), 75);

        let mut hostile = fixture(75, 1);
        hostile.state.pets.player_mut().retire();
        let owner = enemy(&hostile);
        let (scene, population) = pet_actions::scene(&hostile.state);
        let admission = Admission::called(
            Owner::Hostile(owner),
            crate::puppetmaster::profile(
                crate::puppetmaster::Head::Harlequin,
                crate::puppetmaster::Frame::Harlequin,
            ),
            crate::melee_skills::foe_level(hostile.state.practice.unwrap()),
            scene,
            population,
        )
        .unwrap();
        assert!(hostile.state.pets.hostile_mut().admit(admission).unwrap());
        assert!(hostile
            .state
            .pets
            .hostile_mut()
            .place(scene, population, Vec3::X, 0.));
        assert!(hostile.state.pets.hostile().alive());
        refuses(&mut hostile, action);
        assert!(hostile.state.pets.hostile().alive());
    }
}

#[test]
fn puppetmaster_master_adopted_h2h_excludes_desperate_blows_without_rewriting_legacy() {
    let mut h = fixture(75, 1);
    // Seed the already-earned DRK75/PUP75 roster and completed support quest.
    // PUP support remains an analytical fixture while ordinary PUP is gated.
    for slot in Slot::ALL {
        if h.state.inventory.equipped(slot).is_some() {
            assert!(h.state.inventory.equip_slot(slot, None, h.state.career));
        }
    }
    h.state.pets.player_mut().retire();
    let mut career = h.state.career;
    let rules = crate::job_content::rules_for(career).unwrap();
    let context = crate::jobs::ChangeContext {
        at_job_change_location: true,
        alive: true,
        ..Default::default()
    };
    assert!(career.change_main(Job::DarkKnight, context, rules).unwrap());
    let target = crate::campaign::progression()
        .unwrap()
        .threshold(75)
        .unwrap();
    career
        .award(target.saturating_sub(career.xp_of(Job::DarkKnight)), rules)
        .unwrap();
    complete_support(&mut career);
    let mut extension = career.encode_support_extension();
    extension[16] = Job::Puppetmaster as u8;
    career.restore_support_extension(&extension).unwrap();
    assert_eq!(crate::puppetmaster::effective_level(career), 75);
    h.state.career = career;
    h.state.health.hp = h.state.resource_caps().hp;
    sync_player_hp(&mut h.state);
    let fists = crate::inventory::Item::MetalKnuckles;
    if h.state.inventory.count(fists) == 0 {
        assert!(h.state.inventory.add(fists, 1));
    }
    assert!(h
        .state
        .inventory
        .equip_slot(Slot::Main, Some(fists), career));
    h.state
        .inventory
        .loadout
        .validate(h.state.inventory, career)
        .unwrap();
    for _ in 0..5 {
        assert!(h
            .state
            .dark_knight_rewards
            .spend(
                career,
                &mut h.state.merits,
                crate::dark_knight_rewards::Merit::DesperateBlows,
            )
            .unwrap());
    }
    neutral(&mut h);
    assert!(send(
        &mut h,
        Command::UseDarkKnightAbility(crate::dark_knight::Ability::LastResort)
    )
    .unwrap());
    assert!(h
        .state
        .dark_knight
        .active(crate::dark_knight::Ability::LastResort));
    let legacy = h.state.attack_cycle();
    assert_eq!(legacy, 432);
    assert!(h.state.puppetmaster_toolkit.adopt());
    assert_eq!(h.state.attack_cycle(), 456);
    assert_eq!(h.state.weapon_hands(), 2);
    h.state.puppetmaster_toolkit = Default::default();
    assert_eq!(h.state.attack_cycle(), legacy);
}
