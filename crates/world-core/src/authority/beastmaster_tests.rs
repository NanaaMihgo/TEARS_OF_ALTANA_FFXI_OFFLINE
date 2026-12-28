//! Actual BST authority admissions, paid pet resources and typed lifecycle.
use super::*;
use crate::{
    area::{Actor, Binding, Definition, Role},
    campaign::Campaign,
    inventory::Bag,
    jobs::Career,
    limit_break::stars::{self, world, Phase},
    party::Member,
};
use crate::{
    beastmaster::{Ability, JugId, MoveId},
    inventory::Item,
    jobs::{ChangeContext, Job},
    pets::Command as PetCommand,
};
use std::sync::Arc;

pub(super) fn send(h: &mut Authority, command: Command) -> bool {
    h.request(Request {
        sequence: h.next_sequence(),
        command,
    })
    .unwrap()
}
pub(super) fn step(h: &mut Authority, ticks: usize) {
    for _ in 0..ticks {
        h.advance(1. / 60.).unwrap();
    }
}
pub(super) fn fixture() -> Authority {
    at_level(75)
}
pub(super) fn at_level(level: u8) -> Authority {
    let mut h = physical_authority_tests::ranged_fixture_with_stars(
        Job::Beastmaster,
        level,
        None,
        None,
        0,
        level > 70,
    );
    if level > 70 {
        // The trusted high-level baseline retains the same earned Stars path
        // that a normal character must prove before a level75 Continue.
        let mut c =
            Career::start_campaign_encounters(Job::Beastmaster, Campaign::SanDoria).unwrap();
        for unlock in [
            Career::unlock_first_limit_break,
            Career::unlock_mountains,
            Career::unlock_crests,
            Career::unlock_clouds,
        ] {
            unlock(&mut c).unwrap();
        }
        c.award(
            crate::campaign::progression()
                .unwrap()
                .threshold(70)
                .unwrap(),
            crate::job_content::rules_for(c).unwrap(),
        )
        .unwrap();
        let mut progress = stars::Progress::default();
        progress.adopt(c, true, true).unwrap();
        progress.accept(c, true).unwrap();
        let mut bag = Bag::default();
        bag.add(Item::BeastmasterTestimony, 1);
        assert!(progress.invite(c, bag));
        assert!(progress.admit(&mut c, 139, &mut bag));
        assert!(progress.engage());
        assert!(progress.damage_resolved(true, stars::BEASTMASTER_TRIAL.hp / 5));
        assert!(progress.leave(&mut c).unwrap());
        assert!(progress.report(&mut c).unwrap());
        c.award(
            crate::campaign::progression()
                .unwrap()
                .threshold(level)
                .unwrap()
                - c.xp_of(Job::Beastmaster),
            crate::job_content::rules_for(c).unwrap(),
        )
        .unwrap();
        h.state.stars = progress;
        h.state.limit_break = crate::limit_break::completed_fixture_progress();
        if !h.state.royal_mission.enabled() {
            h.state.royal_mission.adopt(true, true).unwrap();
        }
    }
    if !h.state.career.encounters_enabled() {
        h.state
            .career
            .adopt_encounters(ChangeContext {
                at_job_change_location: true,
                alive: true,
                ..Default::default()
            })
            .unwrap();
        let opponent = h.state.practice.unwrap().opponent;
        h.state.practice = Some(
            crate::practice::Round::for_career(opponent, h.state.health.hp, h.state.career)
                .unwrap(),
        );
    }
    h.state.area_motion = crate::area_motion::Motion::from_population(
        h.state.area.as_ref().unwrap(),
        &h.state.area_combat,
        h.state.practice,
    );
    h
}
pub(super) fn call(h: &mut Authority, jug: JugId) -> u32 {
    let item = Item::decode(jug.native_id()).unwrap();
    assert!(h.state.inventory.add(item, 2));
    assert!(send(
        h,
        Command::EquipSlot {
            slot: crate::loadout::Slot::Ammo,
            item: Some(item)
        }
    ));
    assert_eq!(
        h.state.beastmaster_ability_blocker(Ability::CallBeast),
        None
    );
    assert!(
        send(h, Command::UseBeastmasterAbility(Ability::CallBeast)),
        "{jug:?}"
    );
    step(h, 1);
    assert!(h.state.pets.player().placed());
    h.state.pets.player().generation()
}
#[test]
fn beastmaster_commands_preserve_typed_payload_and_canonical_padding() {
    for command in [
        Command::UseBeastmasterAbility(Ability::Charm),
        Command::UseBeastmasterReady(MoveId::BubbleCurtain),
        Command::SpendBeastmasterMerit(crate::beastmaster_rewards::Merit::BeastAffinity),
        Command::RespecBeastmasterMerits,
        Command::BuyBeastmasterSupply(Item::CarrotBroth),
        Command::ClaimBeastmasterArtifact(crate::artifact_chains::Piece::Weapon),
        Command::LearnBeastmasterQuestedAxe,
        Command::ScanBeastmaster,
    ] {
        let r = Request {
            sequence: 8,
            command,
        };
        let b = r.encode().unwrap();
        assert_eq!(Request::decode(&b).unwrap(), r);
        let mut bad = b;
        bad[31] = 1;
        assert!(Request::decode(&bad).is_err());
    }
}
#[test]
fn real_call_and_reward_pay_only_the_equipped_owned_supply_and_keep_recasts() {
    let mut h = fixture();
    let generation = call(&mut h, JugId::CarrotBroth);
    assert_eq!(h.state.inventory.count(Item::CarrotBroth), 1);
    assert_eq!(h.state.beastmaster.pet_generation(), Some(generation));
    let before = h.checkpoint();
    assert!(!send(
        &mut h,
        Command::UseBeastmasterAbility(Ability::CallBeast)
    ));
    assert_eq!(h.checkpoint(), before);
    assert!(h.state.inventory.add(Item::PetFoodEpsilon, 1));
    assert!(send(
        &mut h,
        Command::EquipSlot {
            slot: crate::loadout::Slot::Ammo,
            item: Some(Item::PetFoodEpsilon)
        }
    ));
    h.state.pets.player_mut().receive_damage(90);
    let hp = h.state.pets.player().hp();
    assert!(send(
        &mut h,
        Command::UseBeastmasterAbility(Ability::Reward)
    ));
    assert!(h.state.pets.player().hp() > hp);
    assert_eq!(h.state.inventory.count(Item::PetFoodEpsilon), 0);
    assert_eq!(
        h.state.inventory.loadout.get(crate::loadout::Slot::Ammo),
        None
    );
    assert!(h.state.beastmaster.recast(Ability::Reward) > 0);
    let paid = h.checkpoint();
    assert!(!send(
        &mut h,
        Command::UseBeastmasterAbility(Ability::Reward)
    ));
    assert_eq!(h.checkpoint(), paid);
}
#[test]
fn real_friendly_ready_save_keeps_paid_tp_charges_and_applies_one_actual_magic_buff() {
    let mut a = fixture();
    call(&mut a, JugId::FishBroth);
    a.state.pets.player_mut().grant_tp(1000);
    assert_eq!(
        a.state.beastmaster_ready_blocker(MoveId::BubbleCurtain),
        None
    );
    assert!(send(
        &mut a,
        Command::UseBeastmasterReady(MoveId::BubbleCurtain)
    ));
    assert_eq!(a.state.pets.player().tp(), 0);
    assert_eq!(a.state.beastmaster.pet_magic_percent(), 100);
    step(&mut a, 7);
    let cp = a.checkpoint();
    let mut b = fixture();
    b.restore(cp.clone()).unwrap();
    step(&mut a, 60);
    step(&mut b, 60);
    assert_eq!(a.checkpoint(), b.checkpoint());
    assert_eq!(a.state.beastmaster.pet_magic_percent(), 80);
    assert_eq!(a.state.beastmaster.pet_defense_percent(), 100);
    assert_eq!(a.state.pets.player().tp(), 0);
    assert!(a.state.beastmaster.charges() < 3);
    assert!(a.state.beastmaster.payment().is_none());
    assert_eq!(
        a.state
            .battle
            .entries()
            .iter()
            .filter(|e| matches!(
                e.kind,
                crate::battle::Kind::BeastmasterMove {
                    id: MoveId::BubbleCurtain,
                    ..
                }
            ))
            .count(),
        1
    );
}
#[test]
fn snarl_transfers_only_exact_admitted_ce_ve_without_overflow_or_owner_alias() {
    let mut h = fixture();
    call(&mut h, JugId::CarrotBroth);
    let enemy = h.state.practice.unwrap().opponent.npc_id();
    let (scene, pop) = pet_actions::scene(&h.state);
    h.state
        .enmity
        .claim(enemy, 0, 700, 500, scene, pop)
        .unwrap();
    h.state
        .pets
        .player_mut()
        .set_enmity(enemy, 9900, 9990)
        .unwrap();
    assert!(send(&mut h, Command::UseBeastmasterAbility(Ability::Snarl)));
    assert_eq!(h.state.enmity.entry(enemy, 0), Some((600, 490)));
    assert_eq!(
        h.state.pets.player().enmity_entry(enemy),
        Some((10000, 10000))
    );
    let mut ledger = h.state.enmity;
    let before = ledger;
    assert!(ledger.withdraw(enemy, 0, 601, 0).is_err());
    assert_eq!(ledger, before);
}
#[test]
fn familiar_changes_real_cap_without_healing_and_paid_shared_clock_survives_release() {
    let mut h = fixture();
    call(&mut h, JugId::CarrotBroth);
    h.state.pets.player_mut().receive_damage(70);
    let hp = h.state.pets.player().hp();
    let cap = h.state.pets.player().caps().hp;
    assert!(send(
        &mut h,
        Command::UseBeastmasterAbility(Ability::Familiar)
    ));
    assert_eq!(h.state.pets.player().hp(), hp);
    assert_eq!(h.state.pets.player().caps().hp, cap + cap / 10);
    assert_eq!(
        h.state.shared_special_recast(),
        crate::beastmaster::SPECIAL_RECAST
    );
    step(&mut h, 3);
    let paid = h.state.shared_special_recast();
    assert!(send(&mut h, Command::PetOrder(PetCommand::Dismiss)));
    assert!(!h.state.pets.player().present());
    assert_eq!(h.state.shared_special_recast(), paid);
}
#[test]
fn incoming_slow_has_native_resistance_real_cycle_continue_and_single_erase_priority() {
    let mut h = fixture();
    let base = h.state.attack_cycle();
    let mut accepted = None;
    let mut resisted = false;
    for _ in 0..128 {
        let mut candidate = h.state.clone();
        let applied = candidate.apply_incoming_slow(0, 10800, 2).unwrap();
        h.state.tactical.skills = candidate.tactical.skills;
        if applied {
            accepted = Some(candidate);
        } else {
            resisted = true;
        }
        if accepted.is_some() && resisted {
            break;
        }
    }
    assert!(
        resisted,
        "native BST ResistSlow must consume actual saved resistance rolls"
    );
    h.state = accepted.unwrap();
    assert_eq!(h.state.pet_effects.slow_remaining(0), 5400);
    assert!(h.state.attack_cycle() > base);
    assert!(!h.state.party_battle.traits_extra.slowed(0));
    let cp = h.checkpoint();
    let mut continued = fixture();
    continued.restore(cp.clone()).unwrap();
    step(&mut h, 5);
    step(&mut continued, 5);
    assert_eq!(h.checkpoint(), continued.checkpoint());
    h.state
        .apply_affliction(0, crate::friendly_afflictions::Effect::Blind, 30);
    assert!(h.state.remove_erase_ailment(0).is_some());
    assert!(h.state.pet_effects.slow_remaining(0) > 0);
    assert!(h.state.remove_erase_ailment(0).is_some());
    assert_eq!(h.state.pet_effects.slow_remaining(0), 0);
}

fn maat_floor(x: f32, z: f32) -> f32 {
    let warrior = world::opponent(Job::Warrior).home;
    let black = world::opponent(Job::BlackMage).home;
    let arena = world::for_job(Job::Beastmaster);
    let x_slope = (black.y - warrior.y) / (black.x - warrior.x);
    if z <= arena.arrival.z {
        warrior.y
            + x_slope * (x - warrior.x)
            + (arena.arrival.y - warrior.y) * (z - warrior.z) / (arena.arrival.z - warrior.z)
    } else {
        arena.arrival.y
            + x_slope * (x - warrior.x)
            + (arena.exit_home.y - arena.arrival.y) * (z - arena.arrival.z)
                / (arena.exit_home.z - arena.arrival.z)
    }
}

fn maat_host() -> Authority {
    let arena = *world::for_job(Job::Beastmaster);
    let mut triangles = Vec::new();
    let mut patch = |x0: f32, x1: f32, z0: f32, z1: f32, height: &dyn Fn(f32, f32) -> f32| {
        let p = |x, z| [x, height(x, z), z];
        triangles.push([p(x0, z0), p(x1, z1), p(x1, z0)]);
        triangles.push([p(x0, z0), p(x0, z1), p(x1, z1)]);
    };
    patch(-175., -135., 100., arena.arrival.z, &maat_floor);
    patch(-175., -135., arena.arrival.z, 155., &maat_floor);
    patch(-550., -500., -230., -190., &|x, _| {
        arena.circle_home.y
            + (arena.lobby.y - arena.circle_home.y) * (x - arena.circle_home.x)
                / (arena.lobby.x - arena.circle_home.x)
    });
    let spawn = Vec3::new(-156., maat_floor(-156., 120.), 120.);
    let mut actors: Vec<_> = world::opponents()
        .iter()
        .filter(|row| stars::trial(row.job).ordinal == arena.ordinal)
        .map(|row| Actor {
            id: row.actor,
            source_row: 1,
            name: "Retained Maat fixture".into(),
            role: Role::Hostile,
            home: row.home,
            radius: 0.3,
            height: 1.8,
        })
        .collect();
    for (id, home) in [
        (arena.circle, arena.circle_home),
        (arena.exit, arena.exit_home),
    ] {
        actors.push(Actor {
            id,
            source_row: 1,
            name: "Battlefield service".into(),
            role: Role::Interactable,
            home,
            radius: 0.3,
            height: 1.8,
        });
    }
    for (index, actor) in actors.iter_mut().enumerate() {
        actor.source_row = index as u32 + 1;
    }
    let area = Arc::new(
        Definition::new_with_spawn(
            Binding {
                scene: arena.scene,
                area_ordinal: arena.ordinal,
                entity_slot: 6720 + u32::from(arena.ordinal),
                entity_source: 1,
                area_source: 1,
            },
            actors,
            spawn,
        )
        .unwrap(),
    );
    world::validate_area(&area).unwrap();
    let mut host = Authority::new_area(
        CollisionWorld::new(triangles),
        spawn.xz(),
        arena.scene,
        area.clone(),
    )
    .unwrap()
    .with_character_storage()
    .unwrap()
    .with_clouds_content(true)
    .unwrap()
    .with_control_content(true)
    .unwrap()
    .with_royal_content(true)
    .unwrap()
    .with_stars_content(true)
    .unwrap()
    .with_steal_content(true)
    .unwrap()
    .with_special_content(true)
    .unwrap()
    .with_additional_content(true)
    .unwrap()
    .with_attribute_content(true)
    .unwrap()
    .with_physical_content(true)
    .unwrap()
    .with_progression_gear_content(true)
    .unwrap()
    .with_combat_family_content(true)
    .unwrap()
    .with_defense_content(true)
    .unwrap()
    .with_ranged_content(true)
    .unwrap()
    .with_weapon_skill_content(true)
    .unwrap();
    // Ordinary prerequisite fixture. No trial state, opponent or payment is
    // injected after admission: the authority owns those transitions below.
    let mut career =
        Career::start_campaign_encounters(Job::Beastmaster, Campaign::SanDoria).unwrap();
    for unlock in [
        Career::unlock_first_limit_break,
        Career::unlock_mountains,
        Career::unlock_crests,
        Career::unlock_clouds,
    ] {
        unlock(&mut career).unwrap();
    }
    career
        .award(
            crate::campaign::progression()
                .unwrap()
                .threshold(66)
                .unwrap(),
            crate::job_content::rules_for(career).unwrap(),
        )
        .unwrap();
    career.recruit_companion(Member::SanDoriaHealer).unwrap();
    career.invite_companion(Member::SanDoriaHealer).unwrap();
    let mut cp = host.checkpoint();
    cp.career = career;
    cp.inventory = Bag::default();
    assert!(cp.inventory.add(Item::BeastmasterTestimony, 1));
    {
        let cp = cp.data_mut();
        cp.inventory.enable_loadout(career, cp.journey).unwrap();
    }
    {
        let cp = cp.data_mut();
        cp.wallet = cp.wallet.prepare();
    }
    cp.real_magic.adopt(career).unwrap();
    cp.real_magic.adopt_party(career).unwrap();
    cp.real_magic.adopt_support(career).unwrap();
    cp.party_battle = crate::party_battle::State::adopt(career).unwrap();
    cp.party_battle.adopt_tiered_magic().unwrap();
    cp.tactical = crate::tactical::Tactical::start(career).unwrap();
    cp.tactical.adopt_melee(career, [0; 4]).unwrap();
    crate::melee_skills::project_studies(&mut cp);
    cp.tactical.abilities.adopt(career, true).unwrap();
    cp.real_magic.adopt_control(career, true).unwrap();
    cp.royal_mission.adopt(true, true).unwrap();
    cp.special.adopt(career, true).unwrap();
    cp.afflictions.adopt(career, true).unwrap();
    {
        let cp = cp.data_mut();
        cp.party_battle
            .attributes
            .adopt(career, cp.inventory, true)
            .unwrap();
    }
    {
        let cp = cp.data_mut();
        cp.party_battle
            .physical
            .adopt(career, cp.party_battle.attributes, cp.tactical.skills, true)
            .unwrap();
    }
    cp.limit_break = crate::limit_break::completed_fixture_progress();
    cp.stars.adopt(career, true, true).unwrap();
    assert!(cp.stars.accept(career, true).unwrap());
    {
        let cp = cp.data_mut();
        assert!(cp.stars.invite(career, cp.inventory));
    }
    cp.steal.adopt(career, true).unwrap();
    cp.steal_claims = crate::steal::Claims::new(&area);
    cp.health.hp = crate::resources::caps(career).hp - 20;
    cp.magic.mana = crate::resources::caps(career).mp;
    host.restore(cp.clone()).unwrap();
    host
}

#[test]
fn native_charm_admission_leases_one_real_source_and_lethal_release_never_awards_it() {
    let (mut h, source) = pet_foundation_tests::ambient_fixture();
    let native = at_level(50);
    h.state.career = native.state.career;
    h.state.tactical = native.state.tactical;
    h.state.inventory = native.state.inventory;
    h.state.health.hp = h.state.resource_caps().hp;
    h.state.practice = None;
    h.state.selected_target = Some(source);
    let baseline = h.state.clone();
    let mut rng = baseline.tactical.skills;
    let mut admitted = None;
    for _ in 0..100 {
        let mut next = baseline.clone();
        next.tactical.skills = rng;
        h.state = next;
        assert_eq!(h.state.beastmaster_ability_blocker(Ability::Charm), None);
        assert!(send(&mut h, Command::UseBeastmasterAbility(Ability::Charm)));
        if h.state.pets.player().alive() {
            admitted = Some(h.checkpoint());
            break;
        }
        assert!(h.state.beastmaster.recast(Ability::Charm) > 0);
        rng.sample_below(100);
    }
    assert!(admitted.is_some());
    assert_eq!(h.state.pets.player().source_actor(), Some(source));
    assert!(!h.state.npc_visible(source));
    assert!(h.state.encounter_target_blocker(source).is_some());
    let resources = (h.state.career, h.state.wallet, h.state.inventory);
    h.state.pets.player_mut().receive_damage(u16::MAX);
    pet_actions::settle_lifecycle(&mut h.state).unwrap();
    beastmaster_actions::reconcile(&mut h.state);
    assert!(!h.state.pets.player().present());
    assert_eq!(
        (h.state.career, h.state.wallet, h.state.inventory),
        resources
    );
    assert!(h.state.practice.is_none());
    assert!(h.state.area_combat.remaining(source).unwrap() > crate::area_combat::RECOVERY);
    validate_beastmaster_checkpoint(
        &h.checkpoint(),
        h.state.area.as_ref().unwrap().binding().scene,
    )
    .unwrap();
}
#[test]
fn bst_maat_admission_starts_controller_without_player_sp_book_and_spawns_once_at_engagement() {
    let mut h = maat_host();
    h.state.special = Default::default();
    let paid = (
        h.state.health.hp,
        h.state.magic.mana,
        h.state.inventory.count(Item::BeastmasterTestimony),
    );
    assert!(h.admit_stars_trial().unwrap());
    assert_eq!(h.state.maat.job(), Some(Job::Beastmaster));
    assert!(!h.state.pets.hostile().present());
    assert_eq!((h.state.health.hp, h.state.magic.mana), (paid.0, paid.1));
    assert_eq!(
        h.state.inventory.count(Item::BeastmasterTestimony),
        paid.2 - 1
    );
    let actor = stars::BEASTMASTER_MAAT;
    assert_eq!(actor, stars::maat_actor(Job::Warrior));
    assert!(h.state.npc_visible(actor));
    assert!(send(&mut h, Command::SelectTarget(Some(actor))));
    assert!(send(&mut h, Command::Engage));
    let generation = h.state.pets.hostile().generation();
    assert_eq!(h.state.maat.beastmaster_pet_generation(), Some(generation));
    assert_eq!(h.state.pets.hostile().level(), 66);
    step(&mut h, 2);
    let cp = h.checkpoint();
    let mut b = maat_host();
    b.restore(cp.clone()).unwrap();
    step(&mut h, 20);
    step(&mut b, 20);
    assert_eq!(h.checkpoint(), b.checkpoint());
    assert_eq!(h.state.pets.hostile().generation(), generation);
    let owner_hp = h.state.practice.unwrap().enemy_hp;
    h.state.pets.hostile_mut().receive_damage(u16::MAX);
    pet_actions::settle_lifecycle(&mut h.state).unwrap();
    assert!(h.state.maat.beastmaster_pet_defeated());
    assert_eq!(h.state.practice.unwrap().enemy_hp, owner_hp);
    assert_ne!(h.state.stars.phase(), Phase::Won);
    step(&mut h, 2);
    assert!(!h.state.pets.hostile().present());
    assert_eq!(h.state.pets.hostile().generation(), generation);
}

fn earned_support(h: &mut Authority, job: Job) {
    let context = ChangeContext {
        at_job_change_location: true,
        alive: true,
        ..Default::default()
    };
    if !h.state.career.support().ready() {
        h.state.career.accept_elder_memories().unwrap();
        let mut bag = Bag::default();
        for item in crate::support_job::ITEMS {
            bag.add(item, 1);
            h.state.career.trade_elder_memories(&mut bag);
        }
        h.state.career.observe_support_zone();
    }
    h.state
        .career
        .change_main(
            job,
            context,
            crate::job_content::rules_for(h.state.career).unwrap(),
        )
        .unwrap();
    let target = crate::campaign::progression()
        .unwrap()
        .threshold(37)
        .unwrap();
    h.state
        .career
        .award(
            target.saturating_sub(h.state.career.xp_of(job)),
            crate::job_content::rules_for(h.state.career).unwrap(),
        )
        .unwrap();
    h.state
        .career
        .change_main(
            Job::Beastmaster,
            context,
            crate::job_content::rules_for(h.state.career).unwrap(),
        )
        .unwrap();
    let mut bytes = h.state.career.encode_support_extension();
    bytes[16] = job as u8;
    h.state.career.restore_support_extension(&bytes).unwrap();
    h.state.health.hp = h.state.resource_caps().hp;
    h.state
        .practice
        .as_mut()
        .unwrap()
        .sync_character(h.state.career, h.state.health.hp)
        .unwrap();
}
fn selected_npc_pet(h: &mut Authority) -> crate::pets::Recipient {
    let r = h.state.practice.unwrap();
    let (scene, pop) = pet_actions::scene(&h.state);
    h.state
        .pets
        .hostile_mut()
        .admit(
            crate::pets::Admission::called(
                crate::pets::Owner::Hostile(r.opponent.npc_id()),
                4,
                crate::melee_skills::foe_level(r),
                scene,
                pop,
            )
            .unwrap(),
        )
        .unwrap();
    h.state
        .pets
        .hostile_mut()
        .place(scene, pop, h.state.player.position + Vec3::X * 1.2, 0.);
    let g = h.state.pets.hostile().generation();
    assert!(send(
        h,
        Command::SelectHostilePet {
            owner: r.opponent.npc_id(),
            generation: g
        }
    ));
    crate::pets::Recipient::HostilePet {
        owner: r.opponent.npc_id(),
        generation: g,
    }
}
#[test]
fn earned_support_bashes_pay_native_recast_stun_only_actual_pet_and_never_hit_native_owner() {
    for support in [Job::Paladin, Job::DarkKnight] {
        let mut h = fixture();
        earned_support(&mut h, support);
        let item = if support == Job::Paladin {
            Item::MapleShield
        } else {
            Item::BronzeZaghnal
        };
        h.state.inventory.add(item, 1);
        assert!(send(
            &mut h,
            Command::EquipSlot {
                slot: if support == Job::Paladin {
                    crate::loadout::Slot::Sub
                } else {
                    crate::loadout::Slot::Main
                },
                item: Some(item)
            }
        ));
        let recipient = selected_npc_pet(&mut h);
        let original = h.state.practice.unwrap();
        let env = h.state.enmity;
        let hp = h.state.pets.hostile().hp();
        let command = if support == Job::Paladin {
            Command::UsePaladinAbility(crate::paladin::Ability::ShieldBash)
        } else {
            Command::UseDarkKnightAbility(crate::dark_knight::Ability::WeaponBash)
        };
        assert!(send(&mut h, command));
        assert!(h.state.pets.hostile().hp() < hp);
        assert!(h.state.pets.hostile().remaining(crate::pets::Status::Stun) > 0);
        assert_eq!(h.state.practice.unwrap().enemy_hp, original.enemy_hp);
        assert_eq!(h.state.enmity, env);
        assert!(!h.state.paladin.stunned(original.opponent.npc_id()));
        assert!(!h.state.dark_knight.bash_stunned(original.opponent.npc_id()));
        assert!(h
            .state
            .pets
            .hostile()
            .recipient_entry(crate::pets::Recipient::Player)
            .is_some());
        let paid = h.checkpoint();
        assert!(!send(&mut h, command));
        assert_eq!(h.checkpoint(), paid);
        assert!(h.state.pets.hostile().admits(recipient));
        let mut b = fixture();
        b.restore(paid.clone()).unwrap();
        step(&mut h, 3);
        step(&mut b, 3);
        assert_eq!(h.checkpoint(), b.checkpoint());
    }
}
fn nfc_host() -> Authority {
    let mut h = at_level(50);
    let actor = crate::field_magic::ACTORS[0];
    let scene = crate::landscapes::VERIFIED
        .iter()
        .find(|r| r.area == 120)
        .unwrap()
        .scene;
    let area = Arc::new(
        Definition::new_with_spawn(
            Binding {
                scene,
                area_ordinal: 120,
                entity_slot: 6840,
                entity_source: 91,
                area_source: 92,
            },
            vec![Actor {
                id: actor,
                source_row: 29,
                name: "Yagudo Theologist".into(),
                home: Vec3::new(0., 0., 2.),
                radius: 0.3,
                height: 1.8,
                role: Role::Hostile,
            }],
            Vec3::ZERO,
        )
        .unwrap(),
    );
    h.state.area = Some(area.clone());
    h.state.npcs = vec![Npc {
        id: actor,
        name: "Yagudo Theologist".into(),
        position: Vec3::new(0., 0., 2.),
        pages: vec![],
    }];
    h.state.player = Player::new(Vec3::ZERO);
    h.state.area_combat = crate::area_combat::Population::new(&area);
    h.state.practice = Some(
        crate::practice::Round::for_career(
            crate::practice::Opponent::Area(actor),
            h.state.health.hp,
            h.state.career,
        )
        .unwrap(),
    );
    h.state.selected_target = Some(actor);
    h.state.battle_group = Default::default();
    h.state.area_motion =
        crate::area_motion::Motion::from_population(&area, &h.state.area_combat, h.state.practice);
    h.state.afflictions.adopt(h.state.career, true).unwrap();
    h.state.real_magic.adopt(h.state.career).unwrap();
    h.state.real_magic.adopt_party(h.state.career).unwrap();
    h.state.real_magic.adopt_support(h.state.career).unwrap();
    h.state
        .real_magic
        .adopt_control(h.state.career, true)
        .unwrap();
    h.state.field_magic_available = true;
    h.state.field_magic.prepare(scene, &[h.state.practice]);
    call(&mut h, JugId::CarrotBroth);
    h.state
        .pets
        .player_mut()
        .enmity_claim(actor, 10000, 10000)
        .unwrap();
    let mut bytes = h.state.field_magic.encode();
    bytes[48..50].copy_from_slice(&0u16.to_le_bytes());
    h.state.field_magic =
        crate::field_magic::State::decode(&bytes, scene, &[h.state.practice], true).unwrap();
    h
}
#[test]
fn actual_nfc_cast_keeps_captured_pet_across_hate_changes_continue_and_paid_cancellation() {
    let mut a = nfc_host();
    let actor = crate::field_magic::ACTORS[0];
    let mp = a.state.field_magic.mp(actor).unwrap();
    step(&mut a, 1);
    let (spell, _, _) = a.state.field_magic.casting(actor).unwrap();
    let paid = a.state.field_magic.mp(actor).unwrap();
    assert!(paid < mp);
    let generation = a.state.pets.player().generation();
    assert_eq!(
        a.state.pets.cast_recipient(actor, spell as u16),
        Some(crate::pets::Recipient::PlayerPet { generation })
    );
    // Choose a deterministic accepted resistance roll for this trusted fixture;
    // the admitted native caster still owns its original paid cast and impact.
    let threshold = crate::control_magic::resist_threshold(
        crate::melee_skills::foe_level(a.state.practice.unwrap()),
        a.state.pets.player().level(),
    );
    for _ in 0..100 {
        let mut probe = a.state.tactical.skills;
        if crate::control_magic::resist_divisor(probe.percentile(), threshold) > 0 {
            break;
        }
        a.state.tactical.skills = probe;
    }
    let cp = a.checkpoint();
    let mut b = nfc_host();
    b.restore(cp.clone()).unwrap();
    for h in [&mut a, &mut b] {
        h.state.pets.player_mut().set_enmity(actor, 0, 0).unwrap();
        let (scene, pop) = pet_actions::scene(&h.state);
        h.state
            .enmity
            .claim(actor, 0, 10000, 10000, scene, pop)
            .unwrap();
    }
    step(&mut a, usize::from(spell.definition().casting_ticks) + 1);
    step(&mut b, usize::from(spell.definition().casting_ticks) + 1);
    assert_eq!(a.checkpoint(), b.checkpoint());
    assert!(a.state.pets.player().remaining(crate::pets::Status::Poison) > 0);
    assert_eq!(
        a.state
            .afflictions
            .remaining(0, crate::friendly_afflictions::Effect::Poison),
        0
    );
    assert_eq!(a.state.field_magic.mp(actor), Some(paid));
    let mut canceled = nfc_host();
    step(&mut canceled, 1);
    let paid = canceled.state.field_magic.mp(actor);
    let before = canceled.checkpoint();
    let outgoing = canceled.pet_departure_checkpoint().unwrap();
    assert_eq!(canceled.checkpoint(), before);
    assert!(outgoing.field_magic.casting(actor).is_none());
    assert_eq!(outgoing.field_magic.mp(actor), paid);
    assert!(send(&mut canceled, Command::PetOrder(PetCommand::Dismiss)));
    assert!(canceled.state.field_magic.casting(actor).is_none());
    assert_eq!(canceled.state.field_magic.mp(actor), paid);
    let cp = canceled.checkpoint();
    let mut resumed = nfc_host();
    resumed.restore(cp.clone()).unwrap();
    step(&mut resumed, 60);
    assert_eq!(
        resumed
            .state
            .afflictions
            .remaining(0, crate::friendly_afflictions::Effect::Poison),
        0
    );
    assert_eq!(resumed.state.field_magic.mp(actor), paid);
}

#[test]
fn beastmaster_testimony_ordinary_reward_path_rejects_full_bag_and_repeated_rewards() {
    use crate::practice::{Opponent, Outcome, Round};
    let source = stars::BEASTMASTER_SOURCE_ROW;
    let original = maat_host();
    let scene = crate::landscapes::VERIFIED
        .iter()
        .find(|row| row.area == source.ordinal)
        .unwrap()
        .scene;
    // A trusted resolved-round fixture supplies one real kill; ordinary frame
    // advancement below proves the terminal round cannot be rewarded again.
    let area = Arc::new(
        Definition::new_with_spawn(
            Binding {
                scene,
                area_ordinal: source.ordinal,
                entity_slot: 6882,
                entity_source: 1,
                area_source: 1,
            },
            vec![Actor {
                id: source.actor,
                source_row: 191,
                name: "Goblin Trader".into(),
                home: Vec3::new(0., 0., 2.),
                role: Role::Hostile,
                radius: 0.3,
                height: 1.8,
            }],
            Vec3::ZERO,
        )
        .unwrap(),
    );
    let mut h = Authority::new_area(
        CollisionWorld::new([
            [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
            [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
        ]),
        Vec2::ZERO,
        scene,
        area.clone(),
    )
    .unwrap()
    .with_character_storage()
    .unwrap()
    .with_clouds_content(true)
    .unwrap()
    .with_control_content(true)
    .unwrap()
    .with_royal_content(true)
    .unwrap()
    .with_stars_content(true)
    .unwrap()
    .with_steal_content(true)
    .unwrap()
    .with_special_content(true)
    .unwrap()
    .with_additional_content(true)
    .unwrap()
    .with_attribute_content(true)
    .unwrap()
    .with_physical_content(true)
    .unwrap()
    .with_progression_gear_content(true)
    .unwrap()
    .with_combat_family_content(true)
    .unwrap()
    .with_defense_content(true)
    .unwrap()
    .with_ranged_content(true)
    .unwrap()
    .with_weapon_skill_content(true)
    .unwrap();
    let mut cp = original.checkpoint();
    assert!(cp.inventory.remove(Item::BeastmasterTestimony, 1));
    cp.position = Vec3::ZERO;
    cp.motion = Default::default();
    cp.area_identity = area.identity();
    cp.area_combat = crate::area_combat::Population::new(&area);
    {
        let cp = cp.data_mut();
        cp.area_motion = crate::area_motion::Motion::from_population(&area, &cp.area_combat, None);
    }
    cp.steal_claims = crate::steal::Claims::new(&area);
    cp.party_battle.arrive();
    cp.field_magic.arrive();
    h.restore(cp.clone()).unwrap();
    let set_win = |h: &mut Authority| {
        let mut round = Round::for_career(
            Opponent::Area(source.actor),
            h.state.health.hp,
            h.state.career,
        )
        .unwrap();
        round.enemy_hp = 0;
        round.finish(Outcome::Won);
        h.state.practice = Some(round);
        let wins = u64::from(h.state.progression.wins + 1);
        let tick = (0..1000u64)
            .find(|tick| {
                let roll = tick.wrapping_mul(0x9e3779b97f4a7c15)
                    ^ wins.rotate_left(23)
                    ^ u64::from(source.actor);
                roll.is_multiple_of(source.chance)
            })
            .unwrap();
        h.state.clock = crate::clock::WorldClock::decode(tick).unwrap();
    };
    set_win(&mut h);
    award_victory(&mut h.state).unwrap();
    assert_eq!(h.state.inventory.count(Item::BeastmasterTestimony), 1);
    let paid = h.state.progression.wins;
    h.advance(1. / 60.).unwrap();
    assert_eq!(h.state.progression.wins, paid);
    assert_eq!(h.state.inventory.count(Item::BeastmasterTestimony), 1);
    assert!(h.state.inventory.remove(Item::BeastmasterTestimony, 1));
    for id in 0..=40_140 {
        if h.state.inventory.used() == h.state.inventory.capacity() {
            break;
        }
        let Ok(item) = Item::decode(id) else { continue };
        if item != Item::BeastmasterTestimony {
            h.state.inventory.add(item, 1);
        }
    }
    assert_eq!(h.state.inventory.used(), h.state.inventory.capacity());
    set_win(&mut h);
    award_victory(&mut h.state).unwrap();
    assert_eq!(h.state.inventory.count(Item::BeastmasterTestimony), 0);
    assert!(h.state.battle.entries().iter().any(|e| matches!(
        e.kind,
        crate::battle::Kind::NationMissionItem {
            item: Item::BeastmasterTestimony,
            received: false
        }
    )));
    let xp = h.state.career.xp_of(Job::Beastmaster);
    let wins = h.state.progression.wins;
    h.advance(1. / 60.).unwrap();
    assert_eq!(h.state.career.xp_of(Job::Beastmaster), xp);
    assert_eq!(h.state.progression.wins, wins);
    assert_eq!(h.state.inventory.count(Item::BeastmasterTestimony), 0);
    assert_eq!(
        h.state
            .battle
            .entries()
            .iter()
            .filter(|entry| matches!(
                entry.kind,
                crate::battle::Kind::NationMissionItem {
                    item: Item::BeastmasterTestimony,
                    received: true
                }
            ))
            .count(),
        1
    );
}

#[test]
fn bst_trial_actual_owner_hit_wins_once_clears_npc_pet_retains_paid_jug_and_reports_cap75() {
    let mut h = maat_host();
    let own = call(&mut h, JugId::FishOilBroth);
    h.state.pets.player_mut().receive_damage(70);
    h.state.pets.player_mut().grant_tp(600);
    h.state.pets.player_mut().pay_clock(6, 400);
    let pools = (h.state.pets.player().hp(), h.state.pets.player().tp());
    assert!(h.admit_stars_trial().unwrap());
    assert_eq!(h.state.pets.player().generation(), own);
    assert_eq!(
        (h.state.pets.player().hp(), h.state.pets.player().tp()),
        pools
    );
    assert!(send(
        &mut h,
        Command::SelectTarget(Some(stars::BEASTMASTER_MAAT))
    ));
    assert!(send(&mut h, Command::Engage));
    step(&mut h, 1);
    h.state.practice.as_mut().unwrap().enemy_hp = stars::BEASTMASTER_TRIAL.hp / 5 + 1;
    let initial = h.checkpoint();
    let rewards = (
        h.state.career.xp_of(Job::Beastmaster),
        h.state.wallet,
        h.state.progression.wins,
    );
    let mut won = false;
    for skipped in 0..128 {
        h.restore(initial.clone()).unwrap();
        for _ in 0..skipped {
            h.state.tactical.skills.percentile();
        }
        assert!(h.state.practice.unwrap().player_swing.is_some());
        assert_eq!(h.state.action_blocker(Action::Strike), Some("Cooldown"));
        step(&mut h, 30);
        if h.state.stars.phase() == Phase::Won {
            won = true;
            break;
        }
    }
    assert!(
        won,
        "A real admitted nativeownerhit mustcross the concession threshold"
    );
    assert!(h.state.stars.won(Job::Beastmaster));
    assert!(!h.state.pets.hostile().present());
    assert_eq!(h.state.pets.player().generation(), own);
    assert_eq!(
        (h.state.pets.player().hp(), h.state.pets.player().tp()),
        pools
    );
    assert!(h.state.pets.player().recast(6) > 0);
    assert_eq!(
        (
            h.state.career.xp_of(Job::Beastmaster),
            h.state.wallet,
            h.state.progression.wins
        ),
        rewards
    );
    let arena = *world::for_job(Job::Beastmaster);
    assert!(h
        .exit_stars_with_withdrawal(arena.lobby, 0., false)
        .unwrap());
    assert_eq!(h.state.pets.player().generation(), own);
    assert!(!h.state.pets.player().placed());
    assert_eq!(
        (h.state.pets.player().hp(), h.state.pets.player().tp()),
        pools
    );
    assert!(h.state.stars.report(&mut h.state.career).unwrap());
    assert_eq!(
        crate::job_content::rules_for(h.state.career)
            .unwrap()
            .level_cap(),
        75
    );
    assert_eq!(h.state.career.xp_of(Job::Beastmaster), rewards.0);
}
#[test]
fn bst_trial_paid_retry_consumes_new_testimony_without_resummoning_or_refilling_character_pet() {
    let mut h = maat_host();
    let own = call(&mut h, JugId::FishOilBroth);
    h.state.pets.player_mut().receive_damage(80);
    h.state.pets.player_mut().grant_tp(500);
    h.state.pets.player_mut().pay_clock(6, 400);
    let pools = (h.state.pets.player().hp(), h.state.pets.player().tp());
    assert!(h.admit_stars_trial().unwrap());
    assert!(send(
        &mut h,
        Command::SelectTarget(Some(stars::BEASTMASTER_MAAT))
    ));
    assert!(send(&mut h, Command::Engage));
    step(&mut h, 1);
    let npc = h.state.pets.hostile().generation();
    let arena = *world::for_job(Job::Beastmaster);
    assert!(h.exit_stars_with_withdrawal(arena.lobby, 0., true).unwrap());
    assert!(!h.state.pets.hostile().present());
    assert_eq!(h.state.pets.player().generation(), own);
    assert_eq!(
        (h.state.pets.player().hp(), h.state.pets.player().tp()),
        pools
    );
    assert_eq!(h.state.inventory.count(Item::BeastmasterTestimony), 0);
    let source = stars::BEASTMASTER_SOURCE_ROW;
    assert_eq!(
        stars::acquire(
            h.state.stars,
            source.ordinal,
            source.actor,
            source.kind,
            0,
            &mut h.state.inventory,
            Default::default()
        ),
        Some((Item::BeastmasterTestimony, true))
    );
    assert!(h.state.stars.invite(h.state.career, h.state.inventory));
    assert!(h
        .admit_stars_with_arrival(Some((arena.arrival, 0.)))
        .unwrap());
    assert_eq!(h.state.stars.attempts(), 2);
    assert_eq!(h.state.inventory.count(Item::BeastmasterTestimony), 0);
    assert_eq!(h.state.pets.player().generation(), own);
    assert_eq!(
        (h.state.pets.player().hp(), h.state.pets.player().tp()),
        pools
    );
    assert!(h.state.pets.player().recast(6) > 0);
    assert!(!h.state.pets.hostile().present());
    approach_maat(&mut h);
    assert!(send(
        &mut h,
        Command::SelectTarget(Some(stars::BEASTMASTER_MAAT))
    ));
    assert_eq!(h.state.engage_blocker(), None);
    assert!(send(&mut h, Command::Engage));
    assert!(h.state.pets.hostile().generation() > npc);
    assert_eq!(
        h.state.maat.beastmaster_pet_generation(),
        Some(h.state.pets.hostile().generation())
    );
    h.state
        .maat
        .validate(Some(Job::Beastmaster), h.state.stars.attempts(), true, true)
        .unwrap();
    assert!(h
        .state
        .maat
        .validate(
            Some(Job::Beastmaster),
            h.state.stars.attempts() - 1,
            true,
            true
        )
        .is_err());
    let admitted = h.state.pets.hostile().generation();
    step(&mut h, 1);
    assert_eq!(h.state.pets.hostile().generation(), admitted);
}

fn approach_maat(h: &mut Authority) {
    for _ in 0..600 {
        let target = h
            .state
            .npcs
            .iter()
            .find(|n| n.id == stars::BEASTMASTER_MAAT)
            .unwrap()
            .position;
        let delta = target - h.state.player.position;
        if delta.length() <= 2.2 {
            break;
        }
        let direction = delta.xz().normalize();

        send(
            h,
            Command::Input {
                movement: Vec2::new(direction.x, -direction.y),
                yaw: 0.,
            },
        );
        step(h, 1);
    }
    send(
        h,
        Command::Input {
            movement: Vec2::ZERO,
            yaw: h.yaw,
        },
    );
    let target = h
        .state
        .npcs
        .iter()
        .find(|n| n.id == stars::BEASTMASTER_MAAT)
        .unwrap()
        .position;
    assert!(
        h.state.player.position.distance(target) <= 2.5,
        "Native supported movement must approach Maat from the actual arrival"
    );
}

#[test]
fn failed_paid_charm_claims_real_neutral_source_for_master_without_free_attack_or_damage() {
    let (mut h, source) = pet_foundation_tests::ambient_fixture();
    let native = at_level(50);
    h.state.career = native.state.career;
    h.state.tactical = native.state.tactical;
    h.state.inventory = native.state.inventory;
    h.state.health.hp = h.state.resource_caps().hp;
    h.state.practice = None;
    h.state.selected_target = Some(source);
    let row = crate::enemies::builtin().unwrap().actor(source).unwrap();
    let (scene, population) = pet_actions::scene(&h.state);
    let chance = crate::beastmaster::charm_chance(
        h.state.career,
        crate::beastmaster::CharmSource {
            actor: source,
            native: row.reference,
            hp: row.hp,
            scene,
            population,
        },
        crate::physical::player(&h.state)
            .stats
            .get(crate::attributes::Attribute::Charisma),
        false,
    );
    let mut found = false;
    for _ in 0..512 {
        let mut probe = h.state.tactical.skills;
        if probe.sample_below(100) >= u32::from(chance) {
            found = true;
            break;
        }
        h.state.tactical.skills = probe;
    }
    assert!(found);
    let hp = h.state.health.hp;
    assert!(send(&mut h, Command::UseBeastmasterAbility(Ability::Charm)));
    assert!(!h.state.pets.player().present());
    assert!(h.state.beastmaster.recast(Ability::Charm) > 0);
    let r = h.state.practice.unwrap();
    assert!(r.active());
    assert_eq!(r.opponent.npc_id(), source);
    assert_eq!(r.enemy_hp, row.hp);
    assert_eq!(h.state.health.hp, hp);
    assert!(r.player_swing.is_none());
    assert!(h.state.auto_attack.is_none());
    assert_eq!(pet_actions::defender(&h.state, source), None);
    let cp = h.checkpoint();
    let (mut b, _) = pet_foundation_tests::ambient_fixture();
    b.restore(cp.clone()).unwrap();
    step(&mut h, 20);
    step(&mut b, 20);
    assert_eq!(h.checkpoint(), b.checkpoint());
    assert!(h.state.beastmaster.recast(Ability::Charm) > 0);
}
#[test]
fn actual_fight_claims_native_enemy_for_pet_without_master_autoattack_and_continue_keeps_order() {
    let mut a = at_level(50);
    call(&mut a, JugId::CarrotBroth);
    let enemy = a.state.practice.unwrap().opponent.npc_id();
    a.state.practice = None;
    a.state.enmity.clear();
    a.state.area_motion = crate::area_motion::Motion::from_population(
        a.state.area.as_ref().unwrap(),
        &a.state.area_combat,
        None,
    );
    assert_eq!(a.state.pet_order_blocker(PetCommand::Attack), None);
    assert!(send(&mut a, Command::PetOrder(PetCommand::Attack)));
    assert!(a.state.practice.unwrap().active());
    assert_eq!(a.state.practice.unwrap().opponent.npc_id(), enemy);
    assert!(a.state.practice.unwrap().player_swing.is_none());
    assert!(a.state.auto_attack.is_none());
    assert_eq!(a.state.enmity.membership(enemy), 0);
    assert_eq!(a.state.pets.player().enmity_entry(enemy), Some((1, 0)));
    assert!(pet_actions::defender(&a.state, enemy).is_some());
    assert!(send(&mut a, Command::Engage));
    assert!(send(&mut a, Command::Disengage));
    assert!(a.state.practice.unwrap().active());
    assert_eq!(a.state.pets.player().order(), crate::pets::Order::Attack);
    assert_eq!(
        a.state.pets.player().target(),
        Some(crate::pets::Target::Enemy(enemy))
    );
    let cp = a.checkpoint();
    let mut b = at_level(50);
    b.restore(cp.clone()).unwrap();
    step(&mut a, 15);
    step(&mut b, 15);
    assert_eq!(a.checkpoint(), b.checkpoint());
    let hp = a.state.pets.player().hp();
    let tp = a.state.pets.player().tp();
    assert_eq!(a.state.pets.player().order(), crate::pets::Order::Attack);
    let before = a.checkpoint();
    let outgoing = a.pet_departure_checkpoint().unwrap();
    assert_eq!(a.checkpoint(), before);
    assert!(outgoing.pets.player().pending().is_none());
    assert_eq!(
        (outgoing.pets.player().hp(), outgoing.pets.player().tp()),
        (hp, tp)
    );
}

#[test]
fn actual_follow_moves_toward_the_moving_owner_with_camera_relative_input() {
    let mut h = at_level(50);
    call(&mut h, JugId::CarrotBroth);
    let owner = h.state.player.position;
    let pet = h.state.pets.player().position();
    let initial = pet.distance(owner);
    assert!(send(
        &mut h,
        Command::Input {
            movement: Vec2::NEG_X,
            yaw: 0.
        }
    ));
    step(&mut h, 45);
    send(
        &mut h,
        Command::Input {
            movement: Vec2::ZERO,
            yaw: 0.,
        },
    );
    let moved = h.state.player.position - owner;
    let pet_moved = h.state.pets.player().position() - pet;
    assert!(moved.length() > 2.);
    assert!(
        pet_moved.dot(moved) > 0.5,
        "Pet navigation must follow the actual owner rather than walk away"
    );
    assert!(
        h.state
            .pets
            .player()
            .position()
            .distance(h.state.player.position)
            <= initial + 1.0
    );
    assert!(h
        .state
        .collision
        .can_stand(h.state.pets.player().position(), 0.3));
}
#[test]
fn every_jug_up_to_75_calls_its_pet_with_its_moves() {
    use crate::beastmaster as bst;
    assert_eq!(JugId::EVERY.len(), 29);
    let mut called = std::collections::BTreeSet::new();
    for jug in JugId::EVERY {
        let mut h = fixture();
        call(&mut h, jug);
        let pet = h.state.pets.player();
        let profile = pet.profile().unwrap();
        assert_eq!(profile.label, jug.definition().pet_label);
        assert!(called.insert(profile.reference.id), "{jug:?}");
        assert_eq!(
            h.state
                .inventory
                .count(Item::decode(jug.native_id()).unwrap()),
            1,
            "one jug is spent"
        );
        for m in bst::jug_moves(jug) {
            assert_eq!(MoveId::decode(*m as u16), Ok(*m));
            assert!(MoveId::READY.contains(m), "{m:?} has no menu row");
        }
        // A save carries it.
        let saved = h.checkpoint();
        let mut back = fixture();
        back.restore(saved.clone()).unwrap();
        assert_eq!(back.checkpoint().pets, saved.pets);
    }
}
#[test]
fn bestial_loyalty_calls_the_pet_and_keeps_the_jug() {
    use crate::job_kit::Ability as Kit;
    let mut h = fixture();
    let item = Item::decode(JugId::MoleBroth.native_id()).unwrap();
    assert!(h.state.inventory.add(item, 1));
    assert!(send(
        &mut h,
        Command::EquipSlot {
            slot: crate::loadout::Slot::Ammo,
            item: Some(item)
        }
    ));
    assert!(send(&mut h, Command::JobKit(Kit::BestialLoyalty)));
    assert!(h.state.pets.player().present());
    assert_eq!(h.state.inventory.count(item), 1);
    assert_eq!(h.state.job_kit.recast(Kit::BestialLoyalty), 1200 * 60);
    // Call Beast has its own wait.
    assert_eq!(
        h.state.beastmaster_ability_blocker(Ability::CallBeast),
        Some("Release the current pet first")
    );
}

/// A pet left far behind is brought to its owner, and a defeated one is
/// reported as fallen rather than released.
#[test]
fn a_far_pet_is_brought_along_and_a_defeated_one_falls() {
    let mut h = at_level(50);
    call(&mut h, JugId::CarrotBroth);
    let owner = h.state.player.position;
    let far = owner + Vec3::X * 40.;
    assert!(h.state.pets.player_mut().set_position(far, 0.));
    step(&mut h, 1);
    let near = h.state.pets.player().position().distance(owner);
    assert!(near < 6., "{near}");
    let profile = h.state.pets.player().profile().unwrap().reference.id;
    while h.state.pets.player().alive() {
        let hp = h.state.pets.player().hp();
        h.state.pets.player_mut().receive_damage(hp);
    }
    step(&mut h, 2);
    assert!(!h.state.pets.player().present());
    let fell = |k: &crate::battle::Kind| matches!(k, crate::battle::Kind::PetFell { profile: p } if *p == profile);
    let entries = h.state.battle.entries();
    assert_eq!(entries.iter().filter(|e| fell(&e.kind)).count(), 1);
    assert!(!entries
        .iter()
        .any(|e| matches!(e.kind, crate::battle::Kind::PetReleased { .. })));
}

/// A pet more than a route graph's reach behind still walks after its owner.
#[test]
fn a_pet_twenty_yalms_behind_walks_after_its_owner() {
    let mut h = at_level(50);
    call(&mut h, JugId::CarrotBroth);
    step(&mut h, 2);
    let owner = h.state.player.position;
    let start = (0..16)
        .map(|n| {
            let (z, x) = (n as f32 * std::f32::consts::TAU / 16.).sin_cos();
            owner + Vec3::new(x, 0., z) * 20.
        })
        .filter_map(|p| {
            let g = h.state.collision.ground(p.xz(), owner.y + 1.)?;
            Some(Vec3::new(p.x, g.height, p.z))
        })
        .find(|p| {
            h.state.collision.can_stand(*p, 0.3)
                && h.state
                    .collision
                    .segment_hit(*p + Vec3::Y, owner + Vec3::Y)
                    .is_none()
        })
        .expect("open ground twenty yalms off");
    assert!(h.state.pets.player_mut().set_position(start, 0.));
    step(&mut h, 60);
    let left = h.state.pets.player().position().distance(owner);
    assert!(left < 18., "{left}");
}
/// The pet's own swing and the wait after it do not hold back a Ready move:
/// the master's order comes first. A move under way does.
#[test]
fn a_ready_move_comes_before_the_pets_next_swing() {
    let mut h = fixture();
    call(&mut h, JugId::FishBroth);
    let enemy = h.state.practice.unwrap().opponent.npc_id();
    let target = crate::pets::Target::Enemy(enemy);
    let p = h.state.pets.player_mut();
    p.yield_swing();
    p.grant_tp(1000);
    assert!(p.begin_action(crate::pets::SWING, target, 15, 240, 0, 0));
    assert!(p.recovery() > 0);
    let id = MoveId::BubbleCurtain;
    assert_eq!(h.state.beastmaster_ready_blocker(id), None);
    assert!(send(&mut h, Command::UseBeastmasterReady(id)));
    let pending = h.state.pets.player().pending().unwrap();
    assert_eq!(pending.action, id as u16);
    assert_eq!(h.state.pets.player().tp(), 0);
    h.state.pets.player_mut().grant_tp(1000);
    assert!(h.state.beastmaster_ready_blocker(id).is_some());
}

/// A body on the straight way back does not hold the pet up.
#[test]
fn a_pet_comes_back_past_a_body_in_its_way() {
    let mut h = at_level(50);
    call(&mut h, JugId::CarrotBroth);
    step(&mut h, 2);
    let area = h.state.area.clone().unwrap();
    let (body, at) = area
        .actors()
        .iter()
        .find_map(|a| {
            // One with open ground on both sides of it.
            (0..8).find_map(|n| {
                let (z, x) = (n as f32 * std::f32::consts::TAU / 8.).sin_cos();
                let way = Vec3::new(x, 0., z) * 4.;
                let sides = [a.home + way, a.home - way];
                sides
                    .iter()
                    .all(|p| {
                        let g = h.state.collision.ground(p.xz(), p.y + 0.5);
                        g.is_some_and(|g| (g.height - p.y).abs() < 0.05)
                            && h.state.collision.can_stand(*p, 0.3)
                    })
                    .then_some((a.home, sides))
            })
        })
        .expect("an actor on open ground");
    // Its place beside the owner lies straight behind the body.
    h.state.player.position = at[0] - Vec3::new(-1.5, 0., 1.5);
    assert!(h.state.pets.player_mut().set_position(at[1], 0.));
    assert!(at[1].distance(body) > 3.);
    step(&mut h, 180);
    let left = h.state.pets.player().position().distance(at[0]);
    assert!(left < 2., "{left}");
}

/// A pet in a gap too tight for the route graph, walled off from its master,
/// comes back to it instead of standing there for good.
#[test]
fn a_pet_pinned_against_a_wall_comes_back_to_its_master() {
    let mut h = at_level(50);
    call(&mut h, JugId::CarrotBroth);
    step(&mut h, 2);
    let owner = h.state.player.position;
    let y = owner.y;
    let pet = owner + Vec3::new(10., 0., 0.);
    let quad = |a: [f32; 3], b: [f32; 3], c: [f32; 3], d: [f32; 3]| [[a, b, c], [a, c, d]];
    let (x0, z0, x1, z1) = (owner.x - 40., owner.z - 40., owner.x + 40., owner.z + 40.);
    let mut tris = Vec::from(quad([x0, y, z0], [x0, y, z1], [x1, y, z1], [x1, y, z0]));
    let g = 0.4;
    let corners = [(-g, -g), (g, -g), (g, g), (-g, g)].map(|(x, z)| (pet.x + x, pet.z + z));
    for i in 0..4 {
        let ((ax, az), (bx, bz)) = (corners[i], corners[(i + 1) % 4]);
        tris.extend(quad(
            [ax, y, az],
            [bx, y, bz],
            [bx, y + 4., bz],
            [ax, y + 4., az],
        ));
    }
    h.state.collision = std::sync::Arc::new(crate::collision::CollisionWorld::new(tris));
    assert!(h.state.collision.can_stand(pet, 0.3));
    assert!(h.state.pets.player_mut().set_position(pet, 0.));
    step(&mut h, 60);
    let left = h
        .state
        .pets
        .player()
        .position()
        .distance(h.state.player.position);
    assert!(left < 5., "{left}");
}

/// A pet follows its master down a ledge, by order or in a fight.
#[test]
fn a_pet_comes_down_a_ledge() {
    let mut h = at_level(50);
    call(&mut h, JugId::CarrotBroth);
    step(&mut h, 2);
    let owner = h.state.player.position;
    let (y, top) = (owner.y, owner.y + 3.);
    let quad = |a: [f32; 3], b: [f32; 3], c: [f32; 3], d: [f32; 3]| [[a, b, c], [a, c, d]];
    let (x0, z0, x1, z1) = (owner.x - 40., owner.z - 40., owner.x + 40., owner.z + 40.);
    let edge = owner.x + 8.;
    let mut tris = Vec::from(quad([x0, y, z0], [x0, y, z1], [x1, y, z1], [x1, y, z0]));
    tris.extend(quad(
        [edge, top, z0],
        [edge, top, z1],
        [x1, top, z1],
        [x1, top, z0],
    ));
    tris.extend(quad(
        [edge, y, z0],
        [edge, y, z1],
        [edge, top, z1],
        [edge, top, z0],
    ));
    h.state.collision = std::sync::Arc::new(crate::collision::CollisionWorld::new(tris));
    let pet = Vec3::new(owner.x + 11., top, owner.z);
    assert!(h.state.pets.player_mut().set_position(pet, 0.));
    let mut last = pet;
    for _ in 0..240 {
        step(&mut h, 1);
        let now = h.state.pets.player().position();
        // It walks and drops; it is not set down beside its master.
        assert!((now - last).xz().length() < 2.5, "{last} {now}");
        last = now;
    }
    assert!((last.y - y).abs() < 0.1, "{last}");
    assert!(last.distance(h.state.player.position) < 4., "{last}");
}

/// Hits wear the pet's hate down to nothing: the monster stays on the pet
/// that fights it, not on the master who has done nothing.
#[test]
fn a_monster_stays_on_a_pet_whose_hate_has_worn_off() {
    let mut h = fixture();
    call(&mut h, JugId::FishBroth);
    let enemy = h.state.practice.unwrap().opponent.npc_id();
    let p = h.state.pets.player_mut();
    p.set_target(Some(crate::pets::Target::Enemy(enemy)));
    p.set_order(crate::pets::Order::Attack);
    p.enmity_claim(enemy, 1, 0).unwrap();
    let cap = p.caps().hp;
    p.enmity_hurt(enemy, cap);
    assert_eq!(h.state.pet_enmity_score(enemy), 0);
    let view = h.state.enmity_view().unwrap();
    let mask = crate::enmity::actor_mask(h.state.career, h.state.health.hp, h.state.party_battle);
    let master = view.victim(enemy, mask).and_then(|a| view.entry(enemy, a));
    assert!(master.is_none_or(|m| m == (0, 0)), "{master:?}");
    assert!(pet_actions::defender(&h.state, enemy).is_some());
    h.state
        .pets
        .player_mut()
        .set_order(crate::pets::Order::Follow);
    assert!(pet_actions::defender(&h.state, enemy).is_none());
}
