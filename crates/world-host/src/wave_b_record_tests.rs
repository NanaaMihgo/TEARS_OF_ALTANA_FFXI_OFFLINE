//! Persistence boundaries for the new paid ranged channel and additive blades.
//! Existing helpers provide validated populations and prerequisite combat packs.
use crate::{
    journal::{Journal, Store},
    save::{self, SaveStore, Snapshot, RANGED_WS_SIZE, WAVE_A_SIZE, WAVE_B_SIZE},
};
use std::{
    fs,
    sync::atomic::{AtomicU64, Ordering},
};
use world_core::{
    authority::{Authority, Command, Request},
    inventory::Item,
    jobs::{ChangeContext, Job},
    loadout::Slot,
    melee_skills::Skill,
    weapon_skills::Id,
};
static NEXT: AtomicU64 = AtomicU64::new(0);
fn temporary(label: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!(
        "ffxi-wave-b-{label}-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ))
}
fn send(authority: &mut Authority, command: Command) -> bool {
    authority
        .receive(
            &Request {
                sequence: authority.next_sequence(),
                command,
            }
            .encode()
            .unwrap(),
        )
        .unwrap()
}
fn paid_weapon_skill() -> (Snapshot, Snapshot) {
    let (mut ready, _) = save::tests::ranged_projectile_samples();
    {
        let ready = ready.data_mut();
        ready.inventory.equip(None, ready.career)
    };
    {
        let ready = ready.data_mut();
        ready.inventory.equip_slot(Slot::Ammo, None, ready.career)
    };
    {
        let ready = ready.data_mut();
        ready
            .inventory
            .remove(Item::Pebble, ready.inventory.count(Item::Pebble))
    };
    let rules = world_core::job_content::rules_for(ready.career).unwrap();
    ready
        .career
        .change_main(
            Job::RedMage,
            ChangeContext {
                alive: true,
                at_job_change_location: true,
                ..Default::default()
            },
            rules,
        )
        .unwrap();
    ready
        .career
        .award(
            world_core::campaign::progression()
                .unwrap()
                .threshold(50)
                .unwrap(),
            rules,
        )
        .unwrap();
    {
        let ready = ready.data_mut();
        ready
            .tactical
            .abilities
            .reconcile(ready.career, true, ready.party_battle)
    };
    let caps = world_core::resources::caps(ready.career);
    ready.health.hp = caps.hp;
    ready.magic.clamp_to_cap(caps.mp);
    {
        let ready = ready.data_mut();
        if let Some(round) = &mut ready.practice {
            round.player_hp = ready.health.hp;
        }
    }
    let bow = Item::decode(17152).unwrap();
    let arrow = Item::decode(17330).unwrap();
    assert!(ready.inventory.add(bow, 1));
    assert!(ready.inventory.add(arrow, 1));
    assert!({
        let ready = ready.data_mut();
        ready
            .inventory
            .equip_slot(Slot::Range, Some(bow), ready.career)
    });
    assert!({
        let ready = ready.data_mut();
        ready
            .inventory
            .equip_slot(Slot::Ammo, Some(arrow), ready.career)
    });
    for _ in 0..2000 {
        {
            let ready = ready.data_mut();
            ready
                .tactical
                .skills
                .train(ready.career, Skill::Archery, 50)
        };
        if {
            let ready = ready.data_mut();
            ready
                .tactical
                .skills
                .effective(ready.career, Skill::Archery)
        } >= 5
        {
            break;
        }
    }
    {
        let ready = ready.data_mut();
        ready.weapon_skills.adopt(
            ready.career,
            ready.party_battle.physical,
            ready.tactical.skills,
            true,
        )
    }
    .unwrap();
    // Prerequisite TP fixture; the command below owns the only payment.
    for _ in 0..20 {
        ready.tactical.normal_impact(true, 1, 360);
    }
    assert!(ready.tactical.amount() >= 1000);
    ready.validate().unwrap();
    let mut authority = save::tests::field_magic_authority(ready.clone());
    assert!(send(
        &mut authority,
        Command::SelectTarget(Some(world_core::field_magic::ACTORS[0]))
    ));
    let before = crate::snapshot_checkpoint(
        &(authority.checkpoint()),
        ready.zone,
        crate::saved_camera(&(ready)),
    );
    assert!(send(
        &mut authority,
        Command::UseWeaponSkill(Id::BowInitiate)
    ));
    let paid = crate::snapshot_checkpoint(
        &(authority.checkpoint()),
        ready.zone,
        crate::saved_camera(&(ready)),
    );
    paid.validate().unwrap();
    (before.clone(), paid.clone())
}

#[test]
fn wave_b_save120_keeps_paid_last_ammo_ranged_ws_through_disk_continue_and_cancel() {
    let (before, paid) = paid_weapon_skill();
    let arrow = Item::decode(17330).unwrap();
    assert_eq!(paid.inventory.count(arrow), 0);
    assert_eq!(paid.inventory.equipped(Slot::Ammo), None);
    assert_eq!(paid.tactical.amount(), 0);
    assert_eq!(
        paid.ranged_weapon_skill.pending(),
        Some((Id::BowInitiate, before.tactical.amount()))
    );
    let bytes = paid.encode();
    assert_eq!(&bytes[8..12], &120u32.to_le_bytes());
    assert_eq!(bytes.len(), WAVE_B_SIZE);
    assert_eq!(Snapshot::decode(&bytes).unwrap(), paid);
    assert!(std::panic::catch_unwind(|| paid.encode_extended(119)).is_err());
    let root = temporary("paid-ws");
    let store = SaveStore::new(&root, paid.zone);
    store.write(paid.clone()).unwrap();
    let loaded = store.read().unwrap();
    assert_eq!(loaded.projectile.remaining(), paid.projectile.remaining());
    let mut resumed = save::tests::field_magic_authority(loaded.clone());
    resumed.advance(1. / 60.).unwrap();
    let advanced = crate::snapshot_checkpoint(
        &(resumed.checkpoint()),
        loaded.zone,
        crate::saved_camera(&(loaded)),
    );
    assert_eq!(
        advanced.projectile.remaining(),
        loaded.projectile.remaining() - 1
    );
    assert_eq!(advanced.inventory.count(arrow), 0);
    assert_eq!(advanced.tactical.amount(), 0);
    assert!(send(&mut resumed, Command::CancelRanged));
    let cancelled = crate::snapshot_checkpoint(
        &(resumed.checkpoint()),
        loaded.zone,
        crate::saved_camera(&(loaded)),
    );
    assert!(!cancelled.ranged_weapon_skill.used());
    assert_eq!(cancelled.tactical.amount(), 0);
    assert_eq!(cancelled.inventory.count(arrow), 0);
    store.write(cancelled.clone()).unwrap();
    assert_eq!(store.read().unwrap(), cancelled.clone());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn wave_b_save120_refuses_orphaned_or_forged_paid_ranged_mode_records() {
    let (_, paid) = paid_weapon_skill();
    let bytes = paid.encode();
    for at in [
        WAVE_A_SIZE - 8,
        WAVE_A_SIZE - 4,
        WAVE_A_SIZE,
        WAVE_A_SIZE + 12,
        RANGED_WS_SIZE - 9,
    ] {
        let mut bad = bytes.clone();
        bad[at] ^= 0x80;
        let end = bad.len() - 8;
        let hash = save::fingerprint(&bad[..end]);
        bad[end..].copy_from_slice(&hash.to_le_bytes());
        assert!(Snapshot::decode(&bad).is_err(), "RWS1 offset {at}");
    }
    let mut orphan = paid.clone();
    orphan.projectile.cancel();
    assert!(orphan.validate().is_err());
    let mut refunded = paid;
    refunded.tactical.normal_impact(true, 1, 360);
    assert!(
        refunded.validate().is_err(),
        "a paid WS cannot retain spendable TP"
    );
}

#[test]
fn wave_b_save120_appends_blades_without_changing_any_save119_skill_bytes_or_rng() {
    let (_, mut current) = save::tests::ranged_samples();
    let previous = current.encode_extended(119);
    let old_skill = current.tactical.skills.encode();
    let old_extended = current.tactical.skills.encode_extension();
    let old_defense = current.tactical.skills.encode_defense();
    let old_ranged = current.tactical.skills.encode_ranged();
    assert!({
        let current = current.data_mut();
        current.tactical.skills.adopt_blades(current.career, true)
    }
    .unwrap());
    assert_eq!(current.tactical.skills.encode(), old_skill);
    assert_eq!(current.tactical.skills.encode_extension(), old_extended);
    assert_eq!(current.tactical.skills.encode_defense(), old_defense);
    assert_eq!(current.tactical.skills.encode_ranged(), old_ranged);
    let bytes = current.encode();
    assert_eq!(&bytes[8..12], &120u32.to_le_bytes());
    assert_eq!(&bytes[12..WAVE_A_SIZE - 8], &previous[12..WAVE_A_SIZE - 8]);
    assert_eq!(Snapshot::decode(&bytes).unwrap(), current);
    assert_eq!(
        Snapshot::decode(&previous).unwrap().encode_extended(119),
        previous
    );
    assert!(std::panic::catch_unwind(|| current.encode_extended(119)).is_err());
    let mut nonzero = current.tactical.skills.encode_blades();
    nonzero[16..18].copy_from_slice(&1u16.to_le_bytes());
    {
        let current = current.data_mut();
        current
            .tactical
            .skills
            .restore_blades(&nonzero, current.career)
    }
    .unwrap();
    assert_eq!(current.tactical.skills.raw(Skill::Katana), 1);
    assert_eq!(
        {
            let current = current.data_mut();
            current
                .tactical
                .skills
                .effective(current.career, Skill::Katana)
        },
        0
    );
    let mut invalid = current.encode();
    invalid[RANGED_WS_SIZE + 8..RANGED_WS_SIZE + 10].copy_from_slice(&u16::MAX.to_le_bytes());
    let end = invalid.len() - 8;
    let hash = save::fingerprint(&invalid[..end]);
    invalid[end..].copy_from_slice(&hash.to_le_bytes());
    assert!(
        Snapshot::decode(&invalid).is_err(),
        "BSK1 cannot exceed any earned job cap"
    );
    assert_eq!(Snapshot::decode(&current.encode()).unwrap(), current);
}

#[test]
fn wave_b_journal104_keeps_blade_progress_and_legacy_rng_across_travel_and_disk_continue() {
    use world_core::area::{Actor, Binding, Definition, Role};
    let (_, adopted) = save::tests::ranged_samples();
    let mut authority = save::tests::damage_recovery_authority(adopted.clone());
    for _ in 37..420 {
        authority.advance(1. / 60.).unwrap();
    }
    let mut source = crate::snapshot_checkpoint(
        &(authority.checkpoint()),
        adopted.zone,
        crate::saved_camera(&(adopted)),
    );
    {
        let portable_data = source.data_mut();
        portable_data
            .tactical
            .skills
            .adopt_blades(portable_data.career, true)
    }
    .unwrap();
    let mut progress = source.tactical.skills.encode_blades();
    progress[16..18].copy_from_slice(&1u16.to_le_bytes());
    {
        let portable_data = source.data_mut();
        portable_data
            .tactical
            .skills
            .restore_blades(&progress, portable_data.career)
    }
    .unwrap();
    let landscape = world_core::landscapes::VERIFIED
        .iter()
        .find(|landscape| landscape.area == 100)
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
    let mut target = source.clone();
    target.zone = landscape.scene;
    target.position = [0.; 3];
    target.area_identity = area.identity();
    target.area_combat = world_core::area_combat::Population::new(&area);
    target.area_motion =
        world_core::area_motion::Motion::from_population(&area, &target.area_combat, None);
    target.steal_claims = if source.steal.enabled() {
        world_core::steal::Claims::new(&area)
    } else {
        Default::default()
    };
    target.practice = None;
    target.party_battle.arrive();
    target.field_magic.arrive();
    source.validate().unwrap();
    target.validate().unwrap();
    let profile = crate::identity::Profile::new("BladeExplorer".into()).unwrap();
    let first = Journal::new(&profile, source.clone()).unwrap();
    let arrived = first.arrive(source.clone(), target.clone()).unwrap();
    let traveled = first.travel(source.clone(), arrived).unwrap();
    assert_eq!(traveled.active().tactical.skills, source.tactical.skills);
    let root = temporary("blade-journal");
    fs::create_dir_all(&root).unwrap();
    let store = Store::new(&root, &profile).unwrap();
    store.commit(None, &first).unwrap();
    store.commit(Some(first.revision()), &traveled).unwrap();
    assert_eq!(
        &fs::read(store.path()).unwrap()[8..12],
        &104u32.to_le_bytes()
    );
    assert_eq!(store.load().unwrap().unwrap(), traveled);
    assert_eq!(
        store
            .load()
            .unwrap()
            .unwrap()
            .active()
            .tactical
            .skills
            .raw(Skill::Katana),
        1
    );
    fs::remove_dir_all(root).unwrap();
}
