//! Append-only Ranger records, paid-shot Continue and shared-character travel.
use crate::{
    identity::Profile,
    journal::{Journal, Store},
    save::{self, SaveStore, Snapshot, WAVE_D_DRK_SIZE, WAVE_D_RNG_SIZE},
};
use glam::Vec3;
use std::{
    fs,
    sync::atomic::{AtomicU64, Ordering},
    sync::Arc,
};
use world_core::{
    area::{Actor, Binding, Definition, Role},
    authority::{Authority, Command, Request},
    collision::CollisionWorld,
    inventory::Item,
    jobs::{ChangeContext, Job},
    limit_break::stars::{self, world},
    loadout::Slot,
    ranger::{Ability, UseContext},
};
static NEXT: AtomicU64 = AtomicU64::new(0);
fn temporary(label: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!(
        "ffxi-ranger-{label}-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ))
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
fn legacy() -> Snapshot {
    let mut saved = save::tests::wave_a_sample();
    {
        let portable_data = saved.data_mut();
        portable_data.afflictions.adopt(portable_data.career, true)
    }
    .unwrap();
    {
        let portable_data = saved.data_mut();
        portable_data.party_battle.attributes.adopt(
            portable_data.career,
            portable_data.inventory,
            true,
        )
    }
    .unwrap();
    {
        let portable_data = saved.data_mut();
        portable_data.party_battle.physical.adopt(
            portable_data.career,
            portable_data.party_battle.attributes,
            portable_data.tactical.skills,
            true,
        )
    }
    .unwrap();
    assert!(saved
        .inventory
        .add(world_core::inventory::Item::FieldNeck20, 1));
    saved.validate().unwrap();
    assert_eq!(&saved.encode()[8..12], &120u32.to_le_bytes());
    saved
}
fn firing_authority(saved: Snapshot) -> Authority {
    use world_core::{
        area::{Binding, Definition},
        collision::CollisionWorld,
    };
    let area = std::sync::Arc::new(
        Definition::new_with_spawn(
            Binding {
                scene: saved.zone,
                area_ordinal: 100,
                entity_slot: 6820,
                entity_source: 91,
                area_source: 92,
            },
            vec![world_core::area::Actor {
                id: 0x01064007,
                source_row: 7,
                name: "Ranger Continue fixture".into(),
                role: world_core::area::Role::Hostile,
                home: glam::Vec3::new(8., 0., 0.),
                radius: 0.3,
                height: 1.8,
            }],
            glam::Vec3::ZERO,
        )
        .unwrap(),
    );
    let mut host = Authority::new_area(
        CollisionWorld::new([
            [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
            [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
        ]),
        glam::Vec2::ZERO,
        saved.zone,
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
    let mut cp = crate::checkpoint(&(saved.clone()));
    // A disk Continue preserves paid round/motion and transient actor phases.
    // Only initial fixture placement replaces the prior area's population.
    if cp.area_identity != area.identity() {
        assert!(cp.practice.is_none_or(|round| !round.active()));
        cp.position = glam::Vec3::ZERO;
        cp.motion = Default::default();
        cp.area_identity = area.identity();
        cp.area_combat = world_core::area_combat::Population::new(&area);
        cp.area_motion =
            world_core::area_motion::Motion::from_population(&area, &cp.area_combat, cp.practice);
        cp.steal_claims = if cp.steal.enabled() {
            world_core::steal::Claims::new(&area)
        } else {
            Default::default()
        };
        cp.party_battle.arrive();
        cp.field_magic.arrive();
    }
    host.restore(cp.clone()).unwrap();
    host
}

fn previous() -> Snapshot {
    use world_core::limit_break::stars;
    let mut saved = legacy();
    {
        let portable_data = saved.data_mut();
        portable_data.inventory.equip(None, portable_data.career)
    };
    let rules = world_core::job_content::rules_for(saved.career).unwrap();
    assert!(saved
        .career
        .change_main(
            Job::DarkKnight,
            ChangeContext {
                alive: true,
                at_job_change_location: true,
                ..Default::default()
            },
            rules
        )
        .unwrap());
    saved
        .career
        .select_support(
            None,
            ChangeContext {
                alive: true,
                at_job_change_location: true,
                ..Default::default()
            },
        )
        .unwrap();
    assert_eq!(saved.career.support().selected(), None);
    assert_eq!(world_core::paladin::auto_refresh(saved.career), 0);
    {
        let portable_data = saved.data_mut();
        portable_data.paladin.reconcile(
            portable_data.career,
            true,
            portable_data.paladin_rewards.merits(),
        )
    };
    {
        let portable_data = saved.data_mut();
        portable_data
            .support_abilities
            .reconcile(portable_data.career, true)
    };
    {
        let portable_data = saved.data_mut();
        portable_data
            .mnk_toolkit
            .reconcile(portable_data.career, true)
    };
    {
        let portable_data = saved.data_mut();
        portable_data.tactical.abilities.reconcile(
            portable_data.career,
            true,
            portable_data.party_battle,
        )
    };
    {
        let portable_data = saved.data_mut();
        portable_data
            .party_battle
            .reconcile_level(portable_data.career)
    };
    saved
        .career
        .award(
            world_core::campaign::progression()
                .unwrap()
                .threshold(70)
                .unwrap(),
            rules,
        )
        .unwrap();
    assert!(saved
        .inventory
        .add(world_core::inventory::Item::DarkKnightTestimony, 1));
    assert!({
        let portable_data = saved.data_mut();
        portable_data
            .stars
            .invite(portable_data.career, portable_data.inventory)
    });
    assert!({
        let portable_data = saved.data_mut();
        portable_data.stars.admit(
            &mut portable_data.career,
            stars::DARK_KNIGHT_TRIAL.ordinal,
            &mut portable_data.inventory,
        )
    });
    assert!(saved.stars.engage());
    assert!(saved
        .stars
        .damage_resolved(true, stars::DARK_KNIGHT_TRIAL.hp / 5));
    assert!({
        let portable_data = saved.data_mut();
        portable_data.stars.leave(&mut portable_data.career)
    }
    .unwrap());
    assert!({
        let portable_data = saved.data_mut();
        portable_data.stars.report(&mut portable_data.career)
    }
    .unwrap());
    let rules = world_core::job_content::rules_for(saved.career).unwrap();
    {
        let portable_data = saved.data_mut();
        portable_data.career.award(
            world_core::campaign::progression()
                .unwrap()
                .threshold(75)
                .unwrap()
                .saturating_sub(portable_data.career.xp_of(Job::DarkKnight)),
            rules,
        )
    }
    .unwrap();
    let caps = world_core::resources::caps(saved.career);
    saved.health.hp = caps.hp;
    saved.magic.mana = caps.mp;
    saved.validate().unwrap();
    saved
}
fn destination(mut saved: Snapshot) -> Snapshot {
    use world_core::area::{Actor, Binding, Definition, Role};
    let landscape = world_core::landscapes::VERIFIED
        .iter()
        .find(|row| row.area == 100)
        .unwrap();
    let area = Definition::new_with_spawn(
        Binding {
            scene: landscape.scene,
            area_ordinal: 100,
            entity_slot: 6820,
            entity_source: 91,
            area_source: 92,
        },
        vec![Actor {
            id: 0x01064007,
            source_row: 7,
            name: "Destination fixture".into(),
            role: Role::Hostile,
            home: glam::Vec3::new(8., 0., 0.),
            radius: 0.3,
            height: 1.8,
        }],
        glam::Vec3::ZERO,
    )
    .unwrap();
    saved.zone = landscape.scene;
    saved.position = [0.; 3];
    saved.area_identity = area.identity();
    saved.area_combat = world_core::area_combat::Population::new(&area);
    saved.area_motion =
        world_core::area_motion::Motion::from_population(&area, &saved.area_combat, None);
    saved.steal_claims = if saved.steal.enabled() {
        world_core::steal::Claims::new(&area)
    } else {
        Default::default()
    };
    saved.practice = None;
    saved.dark_knight.arrive();
    saved.ranger.arrive();
    saved.dark_magic.leave_area();
    saved.party_battle.arrive();
    saved.field_magic.arrive();
    saved
}

fn advanced() -> Snapshot {
    use world_core::limit_break::stars;
    let mut saved = previous();
    let context = ChangeContext {
        alive: true,
        at_job_change_location: true,
        ..Default::default()
    };
    let rules = world_core::job_content::rules_for(saved.career).unwrap();
    assert!(saved
        .career
        .change_main(Job::Ranger, context, rules)
        .unwrap());
    {
        let portable_data = saved.data_mut();
        portable_data.dark_knight.reconcile(
            portable_data.career,
            true,
            portable_data.dark_knight_rewards.merits(),
        )
    };
    {
        let portable_data = saved.data_mut();
        portable_data
            .support_abilities
            .reconcile(portable_data.career, true)
    };
    {
        let portable_data = saved.data_mut();
        portable_data
            .mnk_toolkit
            .reconcile(portable_data.career, true)
    };
    {
        let portable_data = saved.data_mut();
        portable_data.tactical.abilities.reconcile(
            portable_data.career,
            true,
            portable_data.party_battle,
        )
    };
    {
        let portable_data = saved.data_mut();
        portable_data
            .party_battle
            .reconcile_level(portable_data.career)
    };
    saved
        .career
        .award(
            world_core::campaign::progression()
                .unwrap()
                .threshold(70)
                .unwrap(),
            rules,
        )
        .unwrap();
    assert!(saved.inventory.add(Item::RangerTestimony, 1));
    assert!({
        let portable_data = saved.data_mut();
        portable_data
            .stars
            .invite(portable_data.career, portable_data.inventory)
    });
    assert!({
        let portable_data = saved.data_mut();
        portable_data.stars.admit(
            &mut portable_data.career,
            stars::RANGER_TRIAL.ordinal,
            &mut portable_data.inventory,
        )
    });
    assert!(saved.stars.engage());
    assert!(saved
        .stars
        .damage_resolved(true, stars::RANGER_TRIAL.hp / 5));
    assert!({
        let portable_data = saved.data_mut();
        portable_data.stars.leave(&mut portable_data.career)
    }
    .unwrap());
    assert!({
        let portable_data = saved.data_mut();
        portable_data.stars.report(&mut portable_data.career)
    }
    .unwrap());
    {
        let portable_data = saved.data_mut();
        portable_data.career.award(
            world_core::campaign::progression()
                .unwrap()
                .threshold(75)
                .unwrap()
                .saturating_sub(portable_data.career.xp_of(Job::Ranger)),
            world_core::job_content::rules_for(portable_data.career).unwrap(),
        )
    }
    .unwrap();
    saved.health.hp = world_core::resources::caps(saved.career).hp;
    saved.magic.mana = 0;
    saved.validate().unwrap();
    saved
}
#[test]
fn ranger_save122_appends_only_and_preserves_previous121_bytes_and_defaults() {
    let old = previous();
    let previous = old.encode();
    assert_eq!(&previous[8..12], &121u32.to_le_bytes());
    let mut current = old.clone();
    let mut receipt = current.ranger_rewards.encode();
    receipt[16] = 1;
    current.ranger_rewards = world_core::ranger_rewards::Book::decode(&receipt).unwrap();
    current.validate().unwrap();
    let bytes = current.encode();
    assert_eq!(&bytes[8..12], &122u32.to_le_bytes());
    assert_eq!(bytes.len(), WAVE_D_RNG_SIZE);
    assert_eq!(bytes.len() - previous.len(), 128 + 32);
    assert_eq!(&bytes[..8], &previous[..8]);
    assert_eq!(
        &bytes[12..WAVE_D_DRK_SIZE - 8],
        &previous[12..WAVE_D_DRK_SIZE - 8]
    );
    assert_eq!(Snapshot::decode(&bytes).unwrap(), current.clone());
    let restored = Snapshot::decode(&previous).unwrap();
    assert_eq!(restored.clone(), old.clone());
    assert!(!restored.ranger.used());
    assert!(!restored.ranger_rewards.used());
    assert!(std::panic::catch_unwind(|| current.encode_extended(121)).is_err());
    for at in [
        WAVE_D_DRK_SIZE - 8,
        WAVE_D_DRK_SIZE + 120,
        WAVE_D_RNG_SIZE - 9,
    ] {
        let mut bad = bytes.clone();
        bad[at] ^= 0x80;
        let end = bad.len() - 8;
        let hash = save::fingerprint(&bad[..end]);
        bad[end..].copy_from_slice(&hash.to_le_bytes());
        assert!(
            Snapshot::decode(&bad).is_err(),
            "corrupt Ranger append byte {at}"
        );
    }
}
#[test]
fn ranger_paid_last_arrow_disk_continue_does_not_charge_or_release_twice() {
    let mut ready = advanced();
    ready.zone = 42;
    ready.position = [0.; 3];
    {
        let portable_data = ready.data_mut();
        portable_data
            .tactical
            .skills
            .adopt_extension(portable_data.career, true)
    }
    .unwrap();
    {
        let portable_data = ready.data_mut();
        portable_data
            .tactical
            .skills
            .adopt_defense(portable_data.career, true)
    }
    .unwrap();
    {
        let portable_data = ready.data_mut();
        portable_data
            .tactical
            .skills
            .adopt_ranged(portable_data.career, true)
    }
    .unwrap();
    let bow = Item::decode(17152).unwrap();
    let arrow = Item::decode(17330).unwrap();
    assert!(ready.inventory.add(bow, 1));
    assert!(ready.inventory.add(arrow, 1));
    assert!({
        let portable_data = ready.data_mut();
        portable_data
            .inventory
            .equip_slot(Slot::Range, Some(bow), portable_data.career)
    });
    assert!({
        let portable_data = ready.data_mut();
        portable_data
            .inventory
            .equip_slot(Slot::Ammo, Some(arrow), portable_data.career)
    });
    let mut host = firing_authority(ready.clone());
    assert!(send(&mut host, Command::SelectTarget(Some(0x01064007))));
    assert!(send(&mut host, Command::FireRanged));
    let paid = crate::snapshot_checkpoint(
        &(host.checkpoint()),
        42,
        crate::saved_camera(&(ready.clone())),
    );
    assert_eq!(paid.inventory.count(arrow), 0);
    assert!(paid.ranger.channel().is_some());
    assert!(paid.projectile.pending().is_some());
    let root = temporary("paid-save122");
    let store = SaveStore::new(&root, 42);
    store.write(paid.clone()).unwrap();
    let loaded = store.read().unwrap();
    assert_eq!(loaded, paid.clone());
    let mut resumed = firing_authority(loaded.clone());
    let remaining = resumed.state().projectile.remaining();
    for _ in 0..remaining {
        resumed.advance(1. / 60.).unwrap();
    }
    assert_ne!(
        resumed.state().projectile.phase(),
        world_core::ranged_combat::Phase::Windup
    );
    assert_eq!(resumed.state().inventory.count(arrow), 0);
    assert!(resumed.state().ranger.channel().is_none());
    let releases = |host: &Authority| {
        host.state()
            .battle
            .entries()
            .iter()
            .filter(|entry| {
                matches!(
                    entry.kind,
                    world_core::battle::Kind::Hit {
                        outgoing: true,
                        source: world_core::battle::Source::Ranged,
                        ..
                    }
                )
            })
            .count()
    };
    let count = releases(&resumed);
    assert_eq!(count, 1);
    resumed.advance(1. / 60.).unwrap();
    assert_eq!(resumed.state().inventory.count(arrow), 0);
    assert_eq!(releases(&resumed), count);
    let finished =
        crate::snapshot_checkpoint(&(resumed.checkpoint()), 42, crate::saved_camera(&(loaded)));
    store.write(finished.clone()).unwrap();
    assert_eq!(store.read().unwrap(), finished.clone());
    fs::remove_dir_all(root).unwrap();
}
#[test]
fn ranger_journal106_retains_paid_timers_receipts_and_shared_travel() {
    let old = previous();
    let profile = Profile::new("Ranger".into()).unwrap();
    let first = Journal::new(&profile, old.clone()).unwrap();
    let mut source = advanced();
    {
        let portable_data = source.data_mut();
        portable_data.ranger.begin(
            portable_data.career,
            Ability::VelocityShot,
            UseContext {
                ready: true,
                ..Default::default()
            },
            Default::default(),
        )
    }
    .unwrap();
    let arrow = Item::decode(17330).unwrap();
    {
        let portable_data = source.data_mut();
        portable_data
            .ranger
            .remember_spent(portable_data.career, arrow, 1)
    };
    assert_eq!(source.ranger.scavenge_loot(), Some((arrow, 1)));
    assert!(source.ranger.owe_ammo(arrow));
    assert_eq!(source.ranger.ammo_credit(), Some(arrow));
    let mut arrived_ranger = source.ranger;
    arrived_ranger.arrive();
    assert_eq!(arrived_ranger.scavenge_loot(), None);
    assert_eq!(arrived_ranger.ammo_credit(), Some(arrow));
    let mut receipt = source.ranger_rewards.encode();
    receipt[16] = 1;
    source.ranger_rewards = world_core::ranger_rewards::Book::decode(&receipt).unwrap();
    let next = first.checkpoint(source.clone()).unwrap();
    let arrived = next
        .arrive(source.clone(), destination(old.clone()))
        .unwrap();
    assert_eq!(arrived.ranger, arrived_ranger);
    assert_eq!(
        arrived.ranger.recast(Ability::VelocityShot),
        source.ranger.recast(Ability::VelocityShot)
    );
    assert_eq!(arrived.ranger.scavenge_loot(), None);
    assert_eq!(arrived.ranger.ammo_credit(), Some(arrow));
    assert_eq!(arrived.ranger_rewards, source.ranger_rewards);
    let traveled = next.travel(source.clone(), arrived.clone()).unwrap();
    let root = temporary("journal106");
    let store = Store::new(&root, &profile).unwrap();
    store.commit(None, &first).unwrap();
    let previous = fs::read(store.path()).unwrap();
    assert_eq!(&previous[8..12], &105u32.to_le_bytes());
    store.commit(Some(first.revision()), &next).unwrap();
    assert_eq!(
        &fs::read(store.path()).unwrap()[8..12],
        &106u32.to_le_bytes()
    );
    let backup = store.path().with_extension(format!(
        "journeys.before-migration-r1-{:016x}.bak",
        save::fingerprint(&previous)
    ));
    assert_eq!(fs::read(backup).unwrap(), previous);
    store.commit(Some(next.revision()), &traveled).unwrap();
    assert_eq!(store.load().unwrap().unwrap(), traveled);
    let revisit = traveled.arrive(arrived.clone(), source.clone()).unwrap();
    assert_eq!(revisit.ranger, arrived_ranger);
    assert_eq!(revisit.ranger_rewards.count(), 1);
    assert_eq!(revisit.career.main(), Some(Job::Ranger));
    fs::remove_dir_all(root).unwrap();
}

fn arena_floor(x: f32, z: f32) -> f32 {
    let warrior = world::opponent(Job::Warrior).home;
    let black = world::opponent(Job::BlackMage).home;
    let arena = world::for_job(Job::Ranger);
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

pub(super) fn arena_authority(saved: Option<Snapshot>) -> Authority {
    let arena = *world::for_job(Job::Ranger);
    let mut triangles = Vec::new();
    let mut patch = |x0: f32, x1: f32, z0: f32, z1: f32, height: &dyn Fn(f32, f32) -> f32| {
        let p = |x, z| [x, height(x, z), z];
        triangles.push([p(x0, z0), p(x1, z1), p(x1, z0)]);
        triangles.push([p(x0, z0), p(x0, z1), p(x1, z1)]);
    };
    patch(-175., -135., 100., arena.arrival.z, &arena_floor);
    patch(-175., -135., arena.arrival.z, 155., &arena_floor);
    patch(-550., -500., -230., -190., &|x, _| {
        arena.circle_home.y
            + (arena.lobby.y - arena.circle_home.y) * (x - arena.circle_home.x)
                / (arena.lobby.x - arena.circle_home.x)
    });
    let spawn = Vec3::new(-156., arena_floor(-156., 120.), 120.);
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
        glam::Vec2::new(spawn.x, spawn.z),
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
    if let Some(saved) = saved {
        assert_eq!(saved.zone, arena.scene);
        assert_eq!(saved.area_identity, area.identity());
        host.restore(crate::checkpoint(&(saved.clone()))).unwrap();
    } else {
        let mut saved = advanced();
        {
            let portable_data = saved.data_mut();
            portable_data.special.adopt(portable_data.career, true)
        }
        .unwrap();
        assert!(saved.inventory.add(Item::RangerTestimony, 1));
        assert!({
            let portable_data = saved.data_mut();
            portable_data
                .stars
                .invite(portable_data.career, portable_data.inventory)
        });
        let mut cp = crate::checkpoint(&(saved.clone()));
        cp.position = spawn;
        cp.motion = Default::default();
        cp.practice = None;
        cp.area_identity = area.identity();
        cp.area_combat = world_core::area_combat::Population::new(&area);
        cp.area_motion =
            world_core::area_motion::Motion::from_population(&area, &cp.area_combat, None);
        // Full Stars admission requires the Royal campaign's acquisition
        // checkpoint even for a Ranger who cannot use the Steal job action.
        assert!(cp.royal_mission.enabled());
        {
            let portable_data = cp.data_mut();
            portable_data
                .steal
                .adopt(portable_data.career, portable_data.royal_mission.enabled())
        }
        .unwrap();
        cp.steal_claims = if cp.steal.enabled() {
            world_core::steal::Claims::new(&area)
        } else {
            Default::default()
        };
        cp.party_battle.arrive();
        cp.field_magic.arrive();
        host.restore(cp.clone()).unwrap();
    }
    host
}

#[test]
fn ranger_maat_paid_eagle_eye_full_save141_continue_is_exactly_once() {
    let mut host = arena_authority(None);
    let actor = stars::maat_actor(Job::Ranger);
    assert_eq!(actor, stars::maat_actor(Job::Warrior));
    assert_eq!(
        world_core::enemies::builtin()
            .unwrap()
            .actor(actor)
            .unwrap()
            .hp,
        3300
    );
    let entry = host.checkpoint();
    assert_eq!(host.state().stars_admission_blocker(), None);
    assert!(host.admit_stars_trial().unwrap());
    assert_eq!(
        host.state().inventory.count(Item::RangerTestimony),
        entry.inventory.count(Item::RangerTestimony) - 1
    );
    assert_eq!(host.state().health.hp, entry.health.hp);
    assert!(send(&mut host, Command::SelectTarget(Some(actor))));
    assert!(send(&mut host, Command::Engage));
    assert_eq!(host.state().maat.ranger_quiver(), 24);
    // A half-HP scenario uses the actual living source-bound round. The normal
    // authority tick must pay and create Eagle Eye's pending aim itself.
    let mut half = host.checkpoint();
    let round = half.practice.as_mut().unwrap();
    assert_eq!(round.opponent.npc_id(), actor);
    assert_eq!(round.enemy_hp, 3300);
    round.enemy_hp = 1650;
    host.restore(half.clone()).unwrap();
    for _ in 0..7 {
        host.advance(1. / 60.).unwrap();
    }
    let pending = host
        .state()
        .maat
        .ranger_aim()
        .expect("live Maat must begin Eagle Eye");
    assert!(pending.0);
    assert!(pending.1 > 0 && pending.1 < world_core::maat::RANGER_AIM);
    assert_eq!(host.state().maat.ranger_quiver(), 23);
    let scene = world::for_job(Job::Ranger).scene;
    let mut paid = crate::snapshot_checkpoint(
        &(host.checkpoint()),
        scene,
        crate::saved_camera(&(advanced())),
    );
    // Select a deterministic saved SKL1 stream through real replay, including
    // the actual accuracy, shield and mitigation draws. No damage is injected.
    let ranged_impacts = |h: &Authority| {
        h.state()
            .battle
            .entries()
            .iter()
            .filter_map(|entry| match entry.kind {
                world_core::battle::Kind::Hit {
                    opponent: world_core::practice::Opponent::Area(id),
                    outgoing: false,
                    source: world_core::battle::Source::Ranged,
                    amount,
                    ..
                } if id == actor => Some(amount),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let mut positive = false;
    for _ in 0..64 {
        let mut probe = arena_authority(Some(paid.clone()));
        for _ in 0..pending.1 - 1 {
            probe.advance(1. / 60.).unwrap();
        }
        let before = probe.state().health.hp;
        probe.advance(1. / 60.).unwrap();
        if let [amount] = ranged_impacts(&probe).as_slice() {
            if *amount > 0 && before.checked_sub(probe.state().health.hp) == Some(*amount) {
                positive = true;
                break;
            }
        }
        paid.tactical.skills.roll(0);
    }
    assert!(
        positive,
        "could not select an actual landed Maat ranged impact"
    );
    paid.validate().unwrap();
    let bytes = paid.encode();
    // New actual Hero aim has an explicit PCR recipient; payload layout stays frozen.
    assert_eq!(&bytes[8..12], &141u32.to_le_bytes());
    assert_eq!(Snapshot::decode(&bytes).unwrap(), paid.clone());
    assert_eq!(
        paid.maat.encode().unwrap()[114],
        1,
        "Eagle Eye payment is persistent"
    );
    let root = temporary("npc-eagle-eye-save122");
    let store = SaveStore::new(&root, scene);
    store.write(paid.clone()).unwrap();
    let loaded = store.read().unwrap();
    assert_eq!(loaded, paid.clone());
    let mut first = arena_authority(Some(loaded.clone()));
    let mut second = arena_authority(Some(Snapshot::decode(&bytes).unwrap()));
    assert_eq!(first.checkpoint(), second.checkpoint());
    for elapsed in 0..pending.1 {
        let hp_before = first.state().health.hp;
        first.advance(1. / 60.).unwrap();
        second.advance(1. / 60.).unwrap();
        assert_eq!(
            first.checkpoint(),
            second.checkpoint(),
            "Continue diverged at aim tick {elapsed}"
        );
        assert_eq!(
            first.state().maat.ranger_quiver(),
            23,
            "pending aim cannot pay twice"
        );
        if elapsed + 1 == pending.1 {
            let impacts = ranged_impacts(&first);
            assert_eq!(impacts.len(), 1);
            assert!(impacts[0] > 0);
            assert_eq!(
                hp_before.checked_sub(first.state().health.hp),
                Some(impacts[0]),
                "typed ranged impact must remove its actual HP amount"
            );
            assert_eq!(
                first.state().practice.unwrap().player_hp,
                first.state().health.hp
            );
        }
    }
    assert!(first.state().maat.ranger_aim().is_none());
    let releases = |h: &Authority| {
        h.state()
            .battle
            .entries()
            .iter()
            .filter(|entry| {
                matches!(
                    entry.kind,
                    world_core::battle::Kind::MaatAction(world_core::maat::Event::RangedShot {
                        eagle_eye: true
                    })
                )
            })
            .count()
    };
    assert_eq!(releases(&first), 1);
    first.advance(1. / 60.).unwrap();
    second.advance(1. / 60.).unwrap();
    assert_eq!(first.checkpoint(), second.checkpoint());
    assert_eq!(releases(&first), 1);
    assert_eq!(ranged_impacts(&first).len(), 1);
    assert_eq!(first.state().maat.ranger_quiver(), 23);
    assert_eq!(first.state().maat.encode().unwrap()[114], 1);
    let finished =
        crate::snapshot_checkpoint(&(first.checkpoint()), scene, crate::saved_camera(&(loaded)));
    store.write(finished.clone()).unwrap();
    assert_eq!(store.read().unwrap(), finished.clone());
    let mut again = arena_authority(Some(store.read().unwrap()));
    again.advance(1. / 60.).unwrap();
    assert_eq!(releases(&again), 0);
    assert!(ranged_impacts(&again).is_empty());
    assert_eq!(again.state().maat.ranger_quiver(), 23);
    assert_eq!(again.state().maat.encode().unwrap()[114], 1);
    fs::remove_dir_all(root).unwrap();
}
