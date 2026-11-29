//! Append-only Samurai123 records, earned quest receipt and paid Maat Continue.
use crate::{
    identity::Profile,
    journal::{Journal, Store},
    save::{self, SaveStore, Snapshot, WAVE_D_RNG_SIZE, WAVE_D_SAM_SIZE},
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
    samurai::{Ability, UseContext},
};
static NEXT: AtomicU64 = AtomicU64::new(0);
fn temporary(label: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!(
        "ffxi-samurai-{label}-{}-{}",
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
fn dark_knight_base() -> Snapshot {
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
    saved.samurai.arrive();
    saved.dark_magic.leave_area();
    saved.party_battle.arrive();
    saved.field_magic.arrive();
    saved
}

fn previous() -> Snapshot {
    use world_core::limit_break::stars;
    let mut saved = dark_knight_base();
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
        .change_main(Job::Samurai, context, rules)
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
        portable_data.ranger.reconcile(
            portable_data.career,
            true,
            portable_data.ranger_rewards.merits(),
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
    assert!(saved.inventory.add(Item::SamuraiTestimony, 1));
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
            stars::SAMURAI_TRIAL.ordinal,
            &mut portable_data.inventory,
        )
    });
    assert!(saved.stars.engage());
    assert!(saved
        .stars
        .damage_resolved(true, stars::SAMURAI_TRIAL.hp / 5));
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
                .saturating_sub(portable_data.career.xp_of(Job::Samurai)),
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
fn samurai_save123_appends_only_and_preserves_previous122_bytes_and_defaults() {
    let old = previous();
    let previous = old.encode();
    assert_eq!(&previous[8..12], &122u32.to_le_bytes());
    let mut current = old.clone();
    let mut receipt = current.samurai_rewards.encode();
    receipt[16] = 1;
    current.samurai_rewards = world_core::samurai_rewards::Book::decode(&receipt).unwrap();
    current.validate().unwrap();
    let bytes = current.encode();
    assert_eq!(&bytes[8..12], &123u32.to_le_bytes());
    assert_eq!(bytes.len(), WAVE_D_SAM_SIZE);
    assert_eq!(bytes.len() - previous.len(), 128 + 32);
    assert_eq!(&bytes[..8], &previous[..8]);
    assert_eq!(
        &bytes[12..WAVE_D_RNG_SIZE - 8],
        &previous[12..WAVE_D_RNG_SIZE - 8]
    );
    assert_eq!(Snapshot::decode(&bytes).unwrap(), current.clone());
    let restored = Snapshot::decode(&previous).unwrap();
    assert_eq!(restored.clone(), old.clone());
    assert!(!restored.samurai.used());
    assert!(!restored.samurai_rewards.used());
    assert!(std::panic::catch_unwind(|| current.encode_extended(122)).is_err());
    for at in [
        WAVE_D_RNG_SIZE - 8,
        WAVE_D_RNG_SIZE + 120,
        WAVE_D_SAM_SIZE - 9,
    ] {
        let mut bad = bytes.clone();
        bad[at] ^= 0x80;
        let end = bad.len() - 8;
        let hash = save::fingerprint(&bad[..end]);
        bad[end..].copy_from_slice(&hash.to_le_bytes());
        assert!(
            Snapshot::decode(&bad).is_err(),
            "corrupt Samurai append byte {at}"
        );
    }
}
#[test]
fn samurai_journal107_retains_paid_timers_receipts_and_shared_travel() {
    let old = previous();
    let profile = Profile::new("Samurai".into()).unwrap();
    let first = Journal::new(&profile, old.clone()).unwrap();
    let mut source = advanced();
    assert!(source.inventory.add(Item::Magoroku, 1));
    assert!({
        let portable_data = source.data_mut();
        portable_data
            .inventory
            .equip(Some(Item::Magoroku), portable_data.career)
    });
    {
        let portable_data = source.data_mut();
        portable_data.samurai.begin(
            portable_data.career,
            Ability::Hasso,
            UseContext {
                ready: true,
                two_handed: true,
                great_katana: true,
                ..Default::default()
            },
            Default::default(),
        )
    }
    .unwrap();
    let mut arrived_samurai = source.samurai;
    arrived_samurai.arrive();
    let mut receipt = source.samurai_rewards.encode();
    receipt[16] = 1;
    source.samurai_rewards = world_core::samurai_rewards::Book::decode(&receipt).unwrap();
    let next = first.checkpoint(source.clone()).unwrap();
    let arrived = next
        .arrive(source.clone(), destination(old.clone()))
        .unwrap();
    assert_eq!(arrived.samurai, arrived_samurai);
    assert_eq!(
        arrived.samurai.recast(Ability::Hasso),
        source.samurai.recast(Ability::Hasso)
    );
    assert_eq!(arrived.samurai_rewards, source.samurai_rewards);
    let traveled = next.travel(source.clone(), arrived.clone()).unwrap();
    let root = temporary("journal107");
    let store = Store::new(&root, &profile).unwrap();
    store.commit(None, &first).unwrap();
    let previous = fs::read(store.path()).unwrap();
    assert_eq!(&previous[8..12], &106u32.to_le_bytes());
    store.commit(Some(first.revision()), &next).unwrap();
    assert_eq!(
        &fs::read(store.path()).unwrap()[8..12],
        &107u32.to_le_bytes()
    );
    let backup = store.path().with_extension(format!(
        "journeys.before-migration-r1-{:016x}.bak",
        save::fingerprint(&previous)
    ));
    assert_eq!(fs::read(backup).unwrap(), previous);
    store.commit(Some(next.revision()), &traveled).unwrap();
    assert_eq!(store.load().unwrap().unwrap(), traveled);
    let revisit = traveled.arrive(arrived.clone(), source.clone()).unwrap();
    assert_eq!(revisit.samurai, arrived_samurai);
    assert_eq!(revisit.samurai_rewards.count(), 1);
    assert_eq!(revisit.career.main(), Some(Job::Samurai));
    fs::remove_dir_all(root).unwrap();
}

fn arena_floor(x: f32, z: f32) -> f32 {
    let warrior = world::opponent(Job::Warrior).home;
    let black = world::opponent(Job::BlackMage).home;
    let arena = world::for_job(Job::Samurai);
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
    let arena = *world::for_job(Job::Samurai);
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
        assert!(saved.inventory.add(Item::SamuraiTestimony, 1));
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
        // checkpoint even for a Samurai who cannot use the Steal job action.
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
fn samurai_maat_paid_meikyo_full_save141_continue_is_exactly_once() {
    let mut host = arena_authority(None);
    let actor = stars::maat_actor(Job::Samurai);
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
        host.state().inventory.count(Item::SamuraiTestimony),
        entry.inventory.count(Item::SamuraiTestimony) - 1
    );
    assert_eq!(host.state().health.hp, entry.health.hp);
    assert!(send(&mut host, Command::SelectTarget(Some(actor))));
    assert!(send(&mut host, Command::Engage));
    assert_eq!(host.state().maat.samurai_tp(), 0);
    // A half-HP scenario uses the actual living source-bound round. The normal
    // authority tick must pay and create Meikyo Shisui's pending aim itself.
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
        .samurai_aim()
        .expect("live Maat must begin Meikyo Shisui");
    assert_eq!(pending.0, 1);
    assert!(pending.1 > 0 && pending.1 < world_core::maat::SAMURAI_AIM);
    assert_eq!(host.state().maat.samurai_tp(), 2000);
    let scene = world::for_job(Job::Samurai).scene;
    let mut paid = crate::snapshot_checkpoint(
        &(host.checkpoint()),
        scene,
        crate::saved_camera(&(advanced())),
    );
    // Select a deterministic saved SKL1 stream through real replay, including
    // the actual accuracy, shield and mitigation draws. No damage is injected.
    let weapon_skill_impacts = |h: &Authority| {
        h.state()
            .battle
            .entries()
            .iter()
            .filter_map(|entry| match entry.kind {
                world_core::battle::Kind::Hit {
                    opponent: world_core::practice::Opponent::Area(id),
                    outgoing: false,
                    source:
                        world_core::battle::Source::WeaponSkill(
                            world_core::weapon_skills::Id::GreatKatanaInitiate,
                        ),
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
        if let [amount] = weapon_skill_impacts(&probe).as_slice() {
            if *amount > 0 && before.checked_sub(probe.state().health.hp) == Some(*amount) {
                positive = true;
                break;
            }
        }
        paid.tactical.skills.roll(0);
    }
    assert!(
        positive,
        "could not select an actual landed Maat weapon-skill impact"
    );
    paid.validate().unwrap();
    let bytes = paid.encode();
    // New actual Hero aim has an explicit PCR recipient; payload layout stays frozen.
    assert_eq!(&bytes[8..12], &141u32.to_le_bytes());
    assert_eq!(Snapshot::decode(&bytes).unwrap(), paid.clone());
    assert_eq!(
        paid.maat.encode().unwrap()[115],
        1,
        "Meikyo Shisui payment is persistent"
    );
    let root = temporary("npc-meikyo-save123");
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
            first.state().maat.samurai_tp(),
            2000,
            "pending aim cannot pay twice"
        );
        if elapsed + 1 == pending.1 {
            let impacts = weapon_skill_impacts(&first);
            assert_eq!(impacts.len(), 1);
            assert!(impacts[0] > 0);
            assert_eq!(
                hp_before.checked_sub(first.state().health.hp),
                Some(impacts[0]),
                "typed weapon-skill impact must remove its actual HP amount"
            );
            assert_eq!(
                first.state().practice.unwrap().player_hp,
                first.state().health.hp
            );
        }
    }
    assert!(first.state().maat.samurai_aim().is_none());
    let releases = |h: &Authority| {
        h.state()
            .battle
            .entries()
            .iter()
            .filter(|entry| {
                matches!(
                    entry.kind,
                    world_core::battle::Kind::MaatAction(world_core::maat::Event::SamuraiStrike {
                        strike: 1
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
    assert_eq!(weapon_skill_impacts(&first).len(), 1);
    assert_eq!(first.state().maat.samurai_tp(), 2000);
    assert_eq!(first.state().maat.encode().unwrap()[115], 1);
    let finished =
        crate::snapshot_checkpoint(&(first.checkpoint()), scene, crate::saved_camera(&(loaded)));
    store.write(finished.clone()).unwrap();
    assert_eq!(store.read().unwrap(), finished.clone());
    let mut again = arena_authority(Some(store.read().unwrap()));
    again.advance(1. / 60.).unwrap();
    assert_eq!(releases(&again), 0);
    assert!(weapon_skill_impacts(&again).is_empty());
    assert_eq!(again.state().maat.samurai_tp(), 2000);
    assert_eq!(again.state().maat.encode().unwrap()[115], 1);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn samurai_save123_quested_receipt_retains_latent_skill_after_job_change_and_rejects_forgery() {
    let mut s = advanced();
    {
        let portable_data = s.data_mut();
        portable_data
            .tactical
            .skills
            .adopt_extension(portable_data.career, true)
    }
    .unwrap();
    {
        let portable_data = s.data_mut();
        portable_data
            .tactical
            .skills
            .adopt_blades(portable_data.career, true)
    }
    .unwrap();
    for _ in 0..10000 {
        {
            let portable_data = s.data_mut();
            portable_data.tactical.skills.train(
                portable_data.career,
                world_core::melee_skills::Skill::GreatKatana,
                75,
            )
        };
        if s.tactical
            .skills
            .effective(s.career, world_core::melee_skills::Skill::GreatKatana)
            >= 250
        {
            break;
        }
    }
    assert!({
        let portable_data = s.data_mut();
        portable_data
            .samurai_rewards
            .learn_quested_weapon_skill(portable_data.career, portable_data.tactical.skills)
    }
    .unwrap());
    assert!(s.samurai_rewards.quested_weapon_skill());
    s.validate().unwrap();
    let raw = s
        .tactical
        .skills
        .raw(world_core::melee_skills::Skill::GreatKatana);
    let rules = world_core::job_content::rules_for(s.career).unwrap();
    assert!(s
        .career
        .change_main(
            Job::Warrior,
            ChangeContext {
                alive: true,
                at_job_change_location: true,
                ..Default::default()
            },
            rules
        )
        .unwrap());
    {
        let portable_data = s.data_mut();
        portable_data.samurai.reconcile(
            portable_data.career,
            true,
            portable_data.samurai_rewards.merits(),
        )
    };
    {
        let portable_data = s.data_mut();
        portable_data
            .party_battle
            .reconcile_level(portable_data.career)
    };
    {
        let portable_data = s.data_mut();
        portable_data.tactical.abilities.reconcile(
            portable_data.career,
            true,
            portable_data.party_battle,
        )
    };
    s.health.hp = world_core::resources::caps(s.career).hp;
    s.magic.mana = 0;
    assert_eq!(
        s.tactical
            .skills
            .raw(world_core::melee_skills::Skill::GreatKatana),
        raw
    );
    assert_eq!(
        s.tactical
            .skills
            .effective(s.career, world_core::melee_skills::Skill::GreatKatana),
        0
    );
    s.validate().unwrap();
    assert_eq!(Snapshot::decode(&s.encode()).unwrap(), s.clone());
    let root = temporary("quested-save123");
    let store = SaveStore::new(&root, s.zone);
    store.write(s.clone()).unwrap();
    assert_eq!(store.read().unwrap(), s.clone());
    let mut forged = s.clone();
    forged.tactical.skills = Default::default();
    assert!(forged.validate().is_err());
    fs::remove_dir_all(root).unwrap();
}

fn sleeping_trial_source(h: &mut Authority) {
    let mut cp = h.checkpoint();
    assert!(cp
        .practice
        .is_some_and(|r| r.active() && r.opponent.npc_id() == stars::SAMURAI_MAAT));
    assert!(cp.battle_group.controls.apply(
        stars::SAMURAI_MAAT,
        world_core::spellbook::Spell::Sleep,
        1
    ));
    h.restore(cp.clone()).unwrap();
    assert!(send(h, Command::SelectTarget(Some(stars::SAMURAI_MAAT))));
}
fn player_paid_ranged_sample(sekkanoki: bool, last_after_expiry: bool) -> Snapshot {
    let mut h = arena_authority(None);
    let mut cp = h.checkpoint();
    {
        let portable_data = cp.data_mut();
        portable_data
            .tactical
            .skills
            .adopt_extension(portable_data.career, true)
    }
    .unwrap();
    {
        let portable_data = cp.data_mut();
        portable_data
            .tactical
            .skills
            .adopt_defense(portable_data.career, true)
    }
    .unwrap();
    {
        let portable_data = cp.data_mut();
        portable_data
            .tactical
            .skills
            .adopt_ranged(portable_data.career, true)
    }
    .unwrap();
    {
        let portable_data = cp.data_mut();
        portable_data
            .tactical
            .skills
            .adopt_blades(portable_data.career, true)
    }
    .unwrap();
    for skill in [
        world_core::melee_skills::Skill::Archery,
        world_core::melee_skills::Skill::GreatKatana,
    ] {
        for _ in 0..32768 {
            if cp.tactical.skills.effective(cp.career, skill) >= 5 {
                break;
            }
            {
                let portable_data = cp.data_mut();
                portable_data
                    .tactical
                    .skills
                    .train(portable_data.career, skill, 75)
            };
        }
        assert!(cp.tactical.skills.effective(cp.career, skill) >= 5);
    }
    {
        let portable_data = cp.data_mut();
        portable_data.weapon_skills.adopt(
            portable_data.career,
            portable_data.party_battle.physical,
            portable_data.tactical.skills,
            true,
        )
    }
    .unwrap();
    assert!(cp.inventory.add(Item::InitiateGreatKatana, 1));
    assert!(cp.inventory.add(Item::decode(17152).unwrap(), 1));
    assert!(cp.inventory.add(Item::decode(17330).unwrap(), 1));
    h.restore(cp.clone()).unwrap();
    assert!(send(
        &mut h,
        Command::EquipWeapon(Some(Item::InitiateGreatKatana))
    ));
    for (slot, id) in [
        (world_core::loadout::Slot::Range, 17152),
        (world_core::loadout::Slot::Ammo, 17330),
    ] {
        assert!(send(
            &mut h,
            Command::EquipSlot {
                slot,
                item: Some(Item::decode(id).unwrap())
            }
        ));
    }
    assert_eq!(h.state().stars_admission_blocker(), None);
    assert!(h.admit_stars_trial().unwrap());
    assert!(send(
        &mut h,
        Command::SelectTarget(Some(stars::SAMURAI_MAAT))
    ));
    assert!(send(&mut h, Command::Engage));
    // The control fixture belongs to this genuinely engaged source. Restoring
    // its valid round suspends autoattack without changing motion/recovery.
    let live = h.checkpoint();
    h.restore(live.clone()).unwrap();
    sleeping_trial_source(&mut h);
    assert!(send(
        &mut h,
        Command::UseSamuraiAbility(Ability::MeikyoShisui)
    ));
    assert_eq!(h.state().tactical.amount(), 3000);
    if last_after_expiry {
        // Spend two actual melee WS first, so this is the final1000->0
        // Meikyo payment rather than an artificial zero gauge.
        for remaining in [2000, 1000] {
            let cp = h.checkpoint();
            h.restore(cp.clone()).unwrap();
            assert!(send(
                &mut h,
                Command::SelectTarget(Some(stars::SAMURAI_MAAT))
            ));
            for _ in 0..600 {
                if h.state()
                    .practice
                    .is_some_and(|r| r.active() && r.player_swing.is_none() && r.cooldown == 0)
                {
                    break;
                }
                h.advance(1. / 60.).unwrap();
            }
            assert!(send(
                &mut h,
                Command::UseWeaponSkill(world_core::weapon_skills::Id::GreatKatanaInitiate)
            ));
            assert_eq!(h.state().tactical.amount(), remaining);
            sleeping_trial_source(&mut h);
        }
        while h.state().samurai.remaining(Ability::MeikyoShisui) > 100 {
            h.advance(1. / 60.).unwrap();
        }
        sleeping_trial_source(&mut h);
    }
    if sekkanoki {
        assert!(send(&mut h, Command::UseSamuraiAbility(Ability::Sekkanoki)));
    }
    assert!(send(
        &mut h,
        Command::UseWeaponSkill(world_core::weapon_skills::Id::BowInitiate)
    ));
    assert_eq!(
        h.state().tactical.amount(),
        if last_after_expiry { 0 } else { 2000 }
    );
    let elapsed = if last_after_expiry { 105 } else { 7 };
    for _ in 0..elapsed {
        h.advance(1. / 60.).unwrap();
    }
    assert!(h.state().projectile.aiming());
    if last_after_expiry {
        assert!(!h.state().samurai.active(Ability::MeikyoShisui));
    }
    let saved = crate::snapshot_checkpoint(
        &(h.checkpoint()),
        world::for_job(Job::Samurai).scene,
        crate::saved_camera(&(advanced())),
    );
    saved.validate().unwrap();
    saved
}
fn assert_bad_paid_tuple(saved: Snapshot, state: world_core::samurai::State, label: &str) {
    let mut bad = saved.clone();
    bad.samurai = state;
    assert!(bad.validate().is_err(), "Snapshot accepted {label}");
    let mut receiver = arena_authority(Some(saved.clone()));
    assert!(
        receiver.restore(crate::checkpoint(&(bad.clone()))).is_err(),
        "Authority accepted {label}"
    );
    let mut bytes = saved.encode();
    let at = WAVE_D_RNG_SIZE - 8;
    bytes[at..at + world_core::samurai::RECORD_SIZE].copy_from_slice(&state.encode());
    let end = bytes.len() - 8;
    let hash = save::fingerprint(&bytes[..end]);
    bytes[end..].copy_from_slice(&hash.to_le_bytes());
    assert!(
        Snapshot::decode(&bytes).is_err(),
        "full Save123 accepted {label}"
    );
}
#[test]
fn samurai_player_paid_ranged_modes_disk_continue_and_malformed_bindings_are_checked() {
    use world_core::{
        battle::{Kind, Source},
        weapon_skills::Id,
    };
    for (sekkanoki, last) in [(true, false), (false, false), (false, true)] {
        let mut paid = player_paid_ranged_sample(sekkanoki, last);
        let payment = paid.samurai.paid_payment().unwrap();
        let mode = if sekkanoki { 1 } else { 2 };
        let effective = if sekkanoki || last { 1000 } else { 3000 };
        assert_eq!(
            (payment.mode, payment.cost, payment.effective_tp),
            (mode, 1000, effective)
        );
        assert_eq!(
            paid.ranged_weapon_skill.pending(),
            Some((Id::BowInitiate, effective))
        );
        assert_eq!(paid.inventory.count(Item::decode(17330).unwrap()), 0);
        let impacts = |h: &Authority| {
            h.state()
                .battle
                .entries()
                .iter()
                .filter_map(|entry| match entry.kind {
                    Kind::Hit {
                        opponent: world_core::practice::Opponent::Area(id),
                        source: Source::WeaponSkill(Id::BowInitiate),
                        outgoing: true,
                        amount,
                        ..
                    } if id == stars::SAMURAI_MAAT => Some(amount),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        // Preserve all payment/balance fields while selecting an actual final
        // positive ranged hit through the saved authoritative random stream.
        let mut positive = false;
        for _ in 0..64 {
            let mut probe = arena_authority(Some(paid.clone()));
            for _ in 0..paid.projectile.remaining() {
                probe.advance(1. / 60.).unwrap();
            }
            if impacts(&probe).as_slice().iter().any(|n| *n > 0) {
                positive = true;
                break;
            }
            paid.tactical.skills.roll(0);
        }
        assert!(positive);
        let balance = paid.tactical.amount();
        let hp = paid.practice.unwrap().enemy_hp;
        let root = temporary(if last {
            "player-final-meikyo"
        } else if sekkanoki {
            "player-sek"
        } else {
            "player-meikyo"
        });
        let store = SaveStore::new(&root, paid.zone);
        store.write(paid.clone()).unwrap();
        let loaded = store.read().unwrap();
        assert_eq!(loaded, paid.clone());
        let mut first = arena_authority(Some(loaded));
        let mut second = arena_authority(Some(Snapshot::decode(&paid.encode()).unwrap()));
        for tick in 0..paid.projectile.remaining() {
            first.advance(1. / 60.).unwrap();
            second.advance(1. / 60.).unwrap();
            assert_eq!(
                first.checkpoint(),
                second.checkpoint(),
                "paid mode{mode} diverged at tick{tick}"
            );
            assert_eq!(
                first.state().tactical.amount(),
                balance,
                "a paid WS cannot charge or return TP twice"
            );
        }
        let hits = impacts(&first);
        assert_eq!(hits.len(), 1);
        assert!(hits[0] > 0);
        assert_eq!(hp - first.state().practice.unwrap().enemy_hp, hits[0]);
        assert!(first.state().samurai.paid_payment().is_none());
        assert!(!first.state().ranged_weapon_skill.used());
        first.advance(1. / 60.).unwrap();
        assert_eq!(impacts(&first), hits);
        let done = crate::snapshot_checkpoint(
            &(first.checkpoint()),
            paid.zone,
            crate::saved_camera(&(paid.clone())),
        );
        store.write(done.clone()).unwrap();
        let mut again = arena_authority(Some(store.read().unwrap()));
        again.advance(1. / 60.).unwrap();
        assert!(impacts(&again).is_empty());
        assert_eq!(again.state().tactical.amount(), balance);
        for field in ["scene", "target", "id", "effective"] {
            let mut record = paid.samurai.encode();
            match field {
                "scene" => record[112..120].copy_from_slice(&(paid.zone + 1).to_le_bytes()),
                "target" => {
                    record[108..112].copy_from_slice(&stars::DARK_KNIGHT_MAAT.to_le_bytes())
                }
                "id" => record[120..122].copy_from_slice(&Id::BowAdept.id().to_le_bytes()),
                _ => {
                    if sekkanoki {
                        continue;
                    }
                    record[124..126].copy_from_slice(
                        &if effective == 1000 { 2000u16 } else { 1000u16 }.to_le_bytes(),
                    );
                }
            }
            let state = world_core::samurai::State::decode(&record).unwrap();
            assert_bad_paid_tuple(paid.clone(), state, field);
        }
        let mut erased = paid.samurai;
        erased.clear_payment();
        assert_bad_paid_tuple(
            paid.clone(),
            erased,
            if last {
                "zeroTP expired Meikyo missing receipt"
            } else {
                "erased paid receipt"
            },
        );
        // A dead profile must not retain a paid pending projectile, even with
        // its round marked lost and its otherwise-valid payment tuple intact.
        let mut ko = paid.clone();
        ko.health.hp = 0;
        if let Some(r) = &mut ko.practice {
            r.player_hp = 0;
            r.finish(world_core::practice::Outcome::Lost);
        }
        assert!(ko.validate().is_err());
        let mut receiver = arena_authority(Some(paid.clone()));
        assert!(receiver.restore(crate::checkpoint(&(ko.clone()))).is_err());
        fs::remove_dir_all(root).unwrap();
    }
}
