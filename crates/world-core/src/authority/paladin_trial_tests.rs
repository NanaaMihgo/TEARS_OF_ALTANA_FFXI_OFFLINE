//! Authority integration on the retained Horlais identities. Terrain below is
//! analytical fixture support, not an assertion about original zone geometry.
use super::*;
use crate::{
    area::{Actor, Binding, Definition, Role},
    campaign::Campaign,
    inventory::{Bag, Item},
    jobs::{Career, Job},
    limit_break::stars::{self, world, Phase, Reason},
    party::Member,
};
use std::sync::Arc;

fn floor(x: f32, z: f32) -> f32 {
    let warrior = world::opponent(Job::Warrior).home;
    let black = world::opponent(Job::BlackMage).home;
    let arena = world::for_job(Job::Paladin);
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

fn host() -> Authority {
    let arena = *world::for_job(Job::Paladin);
    let mut triangles = Vec::new();
    let mut patch = |x0: f32, x1: f32, z0: f32, z1: f32, height: &dyn Fn(f32, f32) -> f32| {
        let p = |x, z| [x, height(x, z), z];
        triangles.push([p(x0, z0), p(x1, z1), p(x1, z0)]);
        triangles.push([p(x0, z0), p(x0, z1), p(x1, z1)]);
    };
    patch(-175., -135., 100., arena.arrival.z, &floor);
    patch(-175., -135., arena.arrival.z, 155., &floor);
    patch(-550., -500., -230., -190., &|x, _| {
        arena.circle_home.y
            + (arena.lobby.y - arena.circle_home.y) * (x - arena.circle_home.x)
                / (arena.lobby.x - arena.circle_home.x)
    });
    let spawn = Vec3::new(-156., floor(-156., 120.), 120.);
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
    let mut career = Career::start_campaign_encounters(Job::Paladin, Campaign::SanDoria).unwrap();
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
                .threshold(70)
                .unwrap(),
            crate::job_content::rules_for(career).unwrap(),
        )
        .unwrap();
    career.recruit_companion(Member::SanDoriaHealer).unwrap();
    career.invite_companion(Member::SanDoriaHealer).unwrap();
    let mut cp = host.checkpoint();
    cp.career = career;
    cp.inventory = Bag::default();
    assert!(cp.inventory.add(Item::PaladinTestimony, 1));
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
    cp.magic.mana = crate::resources::caps(career).mp - 11;
    host.restore(cp.clone()).unwrap();
    host
}

fn send(host: &mut Authority, command: Command) -> bool {
    host.receive(
        &Request {
            sequence: host.next_sequence(),
            command,
        }
        .encode()
        .unwrap(),
    )
    .unwrap()
}

#[test]
fn paladin_trial_authority_shared_actor_engages_and_resumes_paid_controller_through_retry() {
    let mut original = host();
    let actor = stars::maat_actor(Job::Paladin);
    assert_eq!(actor, stars::maat_actor(Job::Warrior));
    assert!(!original.state().npc_visible(actor));
    let before = original.checkpoint();
    assert!(original.admit_stars_trial().unwrap());
    assert_eq!(
        original.state().area.as_ref().unwrap().identity(),
        before.area_identity
    );
    assert_eq!(original.state().inventory.count(Item::PaladinTestimony), 0);
    assert_eq!(original.state().health.hp, before.health.hp);
    assert_eq!(original.state().magic.mana, before.magic.mana);
    assert_eq!(original.state().maat.job(), Some(Job::Paladin));
    assert!(
        original.state().npc_visible(actor),
        "reverse actor lookup must retain the active PLD controller"
    );
    assert!(!original
        .state()
        .npc_visible(stars::maat_actor(Job::BlackMage)));
    assert!(original.state().career.party().members().next().is_none());
    assert!(send(&mut original, Command::SelectTarget(Some(actor))));
    assert!(send(&mut original, Command::Engage));
    for _ in 0..240 {
        original.advance(1. / 60.).unwrap();
        if original.state().maat.casting().is_some() {
            break;
        }
    }
    assert_eq!(original.state().stars.phase(), Phase::Engaged);
    assert_eq!(original.state().practice.unwrap().opponent.npc_id(), actor);
    assert!(original.state().maat.casting().is_some());
    assert!(original.state().maat.mp() < stars::PALADIN_TRIAL.mp);
    let mut saved = original.checkpoint();
    {
        let saved = saved.data_mut();
        saved.stars = stars::Progress::decode(&saved.stars.encode().unwrap()).unwrap();
    }
    {
        let saved = saved.data_mut();
        saved.maat = crate::maat::Duel::decode(&saved.maat.encode().unwrap()).unwrap();
    }
    let mut continued = host();
    continued.restore(saved.clone()).unwrap();
    assert_eq!(continued.checkpoint(), saved);
    let elapsed = continued.state().stars.elapsed();
    let mp = continued.state().maat.mp();
    continued.advance(1. / 60.).unwrap();
    assert_eq!(continued.state().stars.elapsed(), elapsed + 1);
    assert_eq!(
        continued.state().maat.mp(),
        mp,
        "Continue does not pay a pending cast twice"
    );
    let hp = continued.state().health.hp;
    let mana = continued.state().magic.mana;
    let arena = *world::for_job(Job::Paladin);
    assert!(continued
        .exit_stars_with_withdrawal(arena.lobby, 0., true)
        .unwrap());
    assert_eq!(continued.state().stars.reason(), Reason::Withdraw);
    assert_eq!(continued.state().health.hp, hp);
    assert_eq!(continued.state().magic.mana, mana);
    assert_eq!(continued.state().inventory.count(Item::PaladinTestimony), 0);
    assert_eq!(continued.state().maat.job(), None);
    assert!(continued
        .state()
        .stars
        .invite_blocker(continued.state().career, continued.state().inventory)
        .is_some());
    // A resolved source-bound kill is supplied as the retry prerequisite, using
    // the same rare-item transaction as ordinary field acquisition.
    let mut retry = continued.checkpoint();
    let source = stars::PALADIN_SOURCE_ROW;
    assert_eq!(
        stars::acquire(
            retry.stars,
            source.ordinal,
            source.actor,
            source.kind,
            0,
            &mut retry.inventory,
            Default::default()
        ),
        Some((Item::PaladinTestimony, true))
    );
    {
        let retry = retry.data_mut();
        assert!(retry.stars.invite(retry.career, retry.inventory));
    }
    continued.restore(retry.clone()).unwrap();
    assert!(continued.admit_stars_trial().unwrap());
    assert_eq!(continued.state().stars.attempts(), 2);
    assert_eq!(continued.state().maat.job(), Some(Job::Paladin));
    assert_eq!(continued.state().inventory.count(Item::PaladinTestimony), 0);
}

#[test]
fn paladin_trial_authority_refuses_another_jobs_token_without_starting_or_spending() {
    let mut host = host();
    let mut missing = host.checkpoint();
    assert!(missing.inventory.remove(Item::PaladinTestimony, 1));
    assert!(missing.inventory.add(Item::WarriorTestimony, 1));
    host.restore(missing.clone()).unwrap();
    let before = host.checkpoint();
    assert!(!host.admit_stars_trial().unwrap());
    assert_eq!(host.checkpoint(), before);
    assert_eq!(host.state().stars.attempts(), 0);
    assert!(!host.state().maat.enabled());
    assert_eq!(host.state().inventory.count(Item::WarriorTestimony), 1);
}

#[test]
fn paladin_maat_invincible_blocks_paid_ranged_and_melee_weapon_skills_without_rng_or_tp_return() {
    use crate::{
        battle::{Kind, Source},
        loadout::Slot,
        melee_skills::Skill,
        weapon_skills::Id,
    };
    let mut host = host();
    let mut cp = host.checkpoint();
    {
        let cp = cp.data_mut();
        cp.afflictions.adopt(cp.career, true).unwrap();
    }
    {
        let cp = cp.data_mut();
        cp.tactical.skills.adopt_extension(cp.career, true).unwrap();
    }
    {
        let cp = cp.data_mut();
        cp.tactical.skills.adopt_defense(cp.career, true).unwrap();
    }
    {
        let cp = cp.data_mut();
        cp.tactical.skills.adopt_ranged(cp.career, true).unwrap();
    }
    {
        let cp = cp.data_mut();
        cp.party_battle
            .attributes
            .adopt(cp.career, cp.inventory, true)
            .unwrap();
    }
    {
        let cp = cp.data_mut();
        cp.party_battle
            .physical
            .adopt(
                cp.career,
                cp.party_battle.attributes,
                cp.tactical.skills,
                true,
            )
            .unwrap();
    }
    {
        let cp = cp.data_mut();
        cp.weapon_skills
            .adopt(
                cp.career,
                cp.party_battle.physical,
                cp.tactical.skills,
                true,
            )
            .unwrap();
    }
    for skill in [Skill::Archery, Skill::Sword] {
        for _ in 0..16_384 {
            if cp.tactical.skills.effective(cp.career, skill) >= 5 {
                break;
            }
            {
                let cp = cp.data_mut();
                cp.tactical.skills.train(cp.career, skill, 70);
            }
        }
        {
            let cp = cp.data_mut();
            assert!(cp.tactical.skills.effective(cp.career, skill) >= 5);
        }
    }
    for (slot, item) in [
        (Slot::Main, Item::BronzeSword),
        (Slot::Range, Item::Shortbow),
        (Slot::Ammo, Item::StoneArrow),
    ] {
        assert!(cp.inventory.add(item, 1));
        {
            let cp = cp.data_mut();
            assert!(cp.inventory.equip_slot(slot, Some(item), cp.career));
        }
    }
    crate::melee_skills::project_studies(&mut cp);
    host.restore(cp.clone()).unwrap();
    assert!(host.admit_stars_trial().unwrap());
    let actor = stars::maat_actor(Job::Paladin);
    let home = world::opponent(Job::Paladin).home;
    host.relocate_within_area(
        Vec3::new(home.x, floor(home.x, home.z + 6.), home.z + 6.),
        0.,
    )
    .unwrap();
    assert!(send(&mut host, Command::SelectTarget(Some(actor))));
    assert!(send(&mut host, Command::Engage));
    host.state.practice.as_mut().unwrap().enemy_hp = stars::PALADIN_TRIAL.hp / 2;
    tick_maat(&mut host.state).unwrap();
    assert!(host.state.maat.invincible());
    assert!(host.state.maat_opponent(actor));
    let round = host.state.practice.unwrap();
    let enemy = crate::physical::enemy(&host.state, round);
    let ranged_enemy = crate::physical::ranged_enemy(&host.state, round);
    assert!(enemy.immune && ranged_enemy.immune);
    let rng = host.state.tactical.skills;
    let mut probe = rng;
    let melee = crate::weapon_skills::resolve_hit(
        Id::LegacyFastBlade,
        0,
        2400,
        crate::physical::player(&host.state),
        enemy,
        Default::default(),
        &mut probe,
    );
    assert!(!melee.landed);
    assert_eq!(melee.defense.damage, 0);
    assert_eq!(probe, rng, "immune melee WS draws no RNG");
    host.state.tactical.weapon_skill_return(2400);
    let shot = crate::ranged_gear::shot(
        Some(Item::Shortbow),
        Some(Item::StoneArrow),
        host.state.career,
    )
    .unwrap();
    assert!(
        send(&mut host, Command::UseWeaponSkill(Id::BowInitiate)),
        "{:?}",
        host.state.weapon_skill_blocker(Id::BowInitiate)
    );
    assert_eq!(host.state.tactical.amount(), 0);
    assert_eq!(host.state.inventory.count(Item::StoneArrow), 0);
    let paid_rng = host.state.tactical.skills;
    let hp = host.state.health.hp;
    for _ in 0..crate::ranged_combat::aim_ticks(shot) {
        tick_projectile(&mut host.state, hp).unwrap();
    }
    assert_eq!(host.state.practice.unwrap().enemy_hp, round.enemy_hp);
    assert_eq!(
        host.state.tactical.amount(),
        0,
        "blocked physical WS grants no TP return"
    );
    assert_eq!(
        host.state.tactical.skills, paid_rng,
        "immune ranged WS draws no RNG or skill gain"
    );
    assert_eq!(
        host.state.inventory.count(Item::StoneArrow),
        0,
        "paid last arrow stays spent"
    );
    assert!(!host.state.ranged_weapon_skill.used());
    assert_eq!(
        host.state.projectile.phase(),
        crate::ranged_combat::Phase::Aftershot
    );
    assert!(host.state.battle.entries().iter().any(|entry| matches!(
        entry.kind,
        Kind::Hit {
            outgoing: true,
            amount: 0,
            source: Source::WeaponSkill(Id::BowInitiate),
            ..
        }
    )));
}
