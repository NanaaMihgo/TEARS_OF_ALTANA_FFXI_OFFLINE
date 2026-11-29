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
    let arena = world::for_job(Job::DarkKnight);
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
    let arena = *world::for_job(Job::DarkKnight);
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
    let mut career =
        Career::start_campaign_encounters(Job::DarkKnight, Campaign::SanDoria).unwrap();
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
    assert!(cp.inventory.add(Item::DarkKnightTestimony, 1));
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
fn dark_knight_trial_authority_shared_actor_engages_and_resumes_paid_controller_through_retry() {
    let mut original = host();
    let actor = stars::maat_actor(Job::DarkKnight);
    assert_eq!(actor, stars::maat_actor(Job::BlackMage));
    assert!(!original.state().npc_visible(actor));
    let before = original.checkpoint();
    assert!(original.admit_stars_trial().unwrap());
    assert_eq!(
        original.state().area.as_ref().unwrap().identity(),
        before.area_identity
    );
    assert_eq!(
        original.state().inventory.count(Item::DarkKnightTestimony),
        0
    );
    assert_eq!(original.state().health.hp, before.health.hp);
    assert_eq!(original.state().magic.mana, before.magic.mana);
    assert_eq!(original.state().maat.job(), Some(Job::DarkKnight));
    assert!(
        original.state().npc_visible(actor),
        "reverse actor lookup must retain the active DRK controller"
    );
    assert!(!original
        .state()
        .npc_visible(stars::maat_actor(Job::Warrior)));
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
    assert!(original.state().maat.mp() < stars::DARK_KNIGHT_TRIAL.mp);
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
    let arena = *world::for_job(Job::DarkKnight);
    assert!(continued
        .exit_stars_with_withdrawal(arena.lobby, 0., true)
        .unwrap());
    assert_eq!(continued.state().stars.reason(), Reason::Withdraw);
    assert_eq!(continued.state().health.hp, hp);
    assert_eq!(continued.state().magic.mana, mana);
    assert_eq!(
        continued.state().inventory.count(Item::DarkKnightTestimony),
        0
    );
    assert_eq!(continued.state().maat.job(), None);
    assert!(continued
        .state()
        .stars
        .invite_blocker(continued.state().career, continued.state().inventory)
        .is_some());
    // A resolved source-bound kill is supplied as the retry prerequisite, using
    // the same rare-item transaction as ordinary field acquisition.
    let mut retry = continued.checkpoint();
    let source = stars::DARK_KNIGHT_SOURCE_ROW;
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
        Some((Item::DarkKnightTestimony, true))
    );
    {
        let retry = retry.data_mut();
        assert!(retry.stars.invite(retry.career, retry.inventory));
    }
    continued.restore(retry.clone()).unwrap();
    assert!(continued.admit_stars_trial().unwrap());
    assert_eq!(continued.state().stars.attempts(), 2);
    assert_eq!(continued.state().maat.job(), Some(Job::DarkKnight));
    assert_eq!(
        continued.state().inventory.count(Item::DarkKnightTestimony),
        0
    );
}

#[test]
fn dark_knight_trial_authority_refuses_another_jobs_token_without_starting_or_spending() {
    let mut host = host();
    let mut missing = host.checkpoint();
    assert!(missing.inventory.remove(Item::DarkKnightTestimony, 1));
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
fn dark_knight_testimony_ordinary_reward_path_rejects_full_bag_and_repeated_rewards() {
    use crate::practice::{Opponent, Outcome, Round};
    let source = stars::DARK_KNIGHT_SOURCE_ROW;
    let original = host();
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
                name: "Demon Knight".into(),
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
    assert!(cp.inventory.remove(Item::DarkKnightTestimony, 1));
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
    assert_eq!(h.state.inventory.count(Item::DarkKnightTestimony), 1);
    let paid = h.state.progression.wins;
    h.advance(1. / 60.).unwrap();
    assert_eq!(h.state.progression.wins, paid);
    assert_eq!(h.state.inventory.count(Item::DarkKnightTestimony), 1);
    assert!(h.state.inventory.remove(Item::DarkKnightTestimony, 1));
    for id in 0..=40_140 {
        if h.state.inventory.used() == h.state.inventory.capacity() {
            break;
        }
        let Ok(item) = Item::decode(id) else { continue };
        if item != Item::DarkKnightTestimony {
            h.state.inventory.add(item, 1);
        }
    }
    assert_eq!(h.state.inventory.used(), h.state.inventory.capacity());
    set_win(&mut h);
    award_victory(&mut h.state).unwrap();
    assert_eq!(h.state.inventory.count(Item::DarkKnightTestimony), 0);
    assert!(h.state.battle.entries().iter().any(|e| matches!(
        e.kind,
        crate::battle::Kind::NationMissionItem {
            item: Item::DarkKnightTestimony,
            received: false
        }
    )));
    let xp = h.state.career.xp_of(Job::DarkKnight);
    let wins = h.state.progression.wins;
    h.advance(1. / 60.).unwrap();
    assert_eq!(h.state.career.xp_of(Job::DarkKnight), xp);
    assert_eq!(h.state.progression.wins, wins);
    assert_eq!(h.state.inventory.count(Item::DarkKnightTestimony), 0);
    assert_eq!(
        h.state
            .battle
            .entries()
            .iter()
            .filter(|entry| matches!(
                entry.kind,
                crate::battle::Kind::NationMissionItem {
                    item: Item::DarkKnightTestimony,
                    received: true
                }
            ))
            .count(),
        1
    );
}

#[test]
fn dark_knight_trial_resolved_victory_earns_cap_without_field_rewards() {
    let mut h = host();
    assert!(h.admit_stars_trial().unwrap());
    let actor = stars::maat_actor(Job::DarkKnight);
    assert!(send(&mut h, Command::SelectTarget(Some(actor))));
    assert!(send(&mut h, Command::Engage));
    let xp = h.state.career.xp_of(Job::DarkKnight);
    let gil = h.state.wallet;
    let kills = h.state.progression.wins;
    h.state.practice.as_mut().unwrap().enemy_hp = stars::DARK_KNIGHT_TRIAL.hp / 5;
    resolve_stars(&mut h.state);
    assert_eq!(h.state.stars.phase(), Phase::Won);
    assert!(h.state.stars.won(Job::DarkKnight));
    assert_eq!(h.state.career.xp_of(Job::DarkKnight), xp);
    assert_eq!(h.state.wallet, gil);
    assert_eq!(h.state.progression.wins, kills);
    let arena = *world::for_job(Job::DarkKnight);
    assert!(h
        .exit_stars_with_withdrawal(arena.lobby, 0., false)
        .unwrap());
    assert!(h.state.stars.report(&mut h.state.career).unwrap());
    assert_eq!(
        crate::job_content::rules_for(h.state.career)
            .unwrap()
            .level_cap(),
        75
    );
    assert_eq!(h.state.career.xp_of(Job::DarkKnight), xp);
}
