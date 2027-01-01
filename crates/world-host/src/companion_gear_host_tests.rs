//! re875: the Party window's companion equipment through the host: a
//! character companion's equipment changes in its own save (the same
//! journal format and version, an exact backup before the session's first
//! change, sidecars kept), its seat fights with the gear at once and again
//! after Continue, and the write is refused for a character being played,
//! for the playing character itself, for an item its job or level cannot
//! wear and for an item it does not own.
use super::*;
use crate::identity::{Appearance, CharacterEntry};
use glam::{Vec2, Vec3};
use std::{fs, sync::Arc};
use world_core::{
    area::{Binding, Definition},
    authority::{Command, Request, TrustIntent},
    campaign::Campaign,
    collision::CollisionWorld,
    gambit::Preset,
    inventory::Item,
    jobs::Job,
    loadout::Slot,
    trust, warp_network as wn,
};

fn camera() -> save::Camera {
    save::Camera {
        yaw: 0.,
        pitch: 0.35,
        distance: 6.,
    }
}
fn field(zone: u16) -> Authority {
    let scene = wn::scene(zone).unwrap();
    let floor = CollisionWorld::new([
        [[-12., 0., -12.], [12., 0., 12.], [12., 0., -12.]],
        [[-12., 0., -12.], [-12., 0., 12.], [12., 0., 12.]],
    ]);
    let definition = Arc::new(
        Definition::new_with_spawn(
            Binding {
                scene,
                area_ordinal: zone,
                entity_slot: 6720 + u32::from(zone),
                entity_source: 91,
                area_source: 97,
            },
            vec![],
            Vec3::ZERO,
        )
        .unwrap(),
    );
    Authority::new_area(floor, Vec2::ZERO, scene, definition).unwrap()
}
fn send(host: &mut Host, command: Command) -> bool {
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
fn level(host: &mut Host, level: u8) {
    let mut cp = host.checkpoint();
    let rules = world_core::job_content::rules_for(cp.career).unwrap();
    let job = cp.career.main().unwrap();
    let xp = world_core::campaign::progression()
        .unwrap()
        .threshold(level)
        .unwrap()
        .saturating_sub(cp.career.xp_of(job));
    cp.career.award(xp, rules).unwrap();
    {
        let d = cp.data_mut();
        d.inventory.reconcile_loadout(d.career);
        d.party_battle.reconcile_level(d.career);
    }
    host.restore(cp).unwrap();
}
fn temp_root(tag: &str) -> std::path::PathBuf {
    let root = std::env::temp_dir().join(format!(
        "ffxi-companion-gear-{tag}-{}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos(),
        crate::test_dir_serial()
    ));
    fs::create_dir(&root).unwrap();
    root
}
fn backups(root: &std::path::Path) -> Vec<std::path::PathBuf> {
    fs::read_dir(root)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| {
            p.to_string_lossy()
                .contains(".journeys.before-companion-equipment-r")
        })
        .collect()
}
fn equip(host: &mut Host, row: u8, slot: Slot, item: Option<Item>) -> bool {
    send(
        host,
        Command::Trust(TrustIntent::EquipCharacter { row, slot, item }),
    )
}
fn last_line(host: &Host) -> String {
    host.state()
        .battle
        .entries()
        .back()
        .map(|e| e.kind.line())
        .unwrap_or_default()
}

#[test]
fn equip_intent_round_trips_and_refuses_noncanonical_bytes() {
    for (row, slot, item) in [
        (0, Slot::Main, None),
        (7, Slot::Back, Some(Item::BronzeSword)),
        (3, Slot::Body, Some(Item::BronzeHarness)),
    ] {
        let intent = TrustIntent::EquipCharacter { row, slot, item };
        assert_eq!(TrustIntent::decode(&intent.encode()).unwrap(), intent);
    }
    assert!(
        TrustIntent::decode(&[6, 0, 0xff, 0xff]).is_err(),
        "no such item"
    );
    // A client cannot make the authority apply an equipment change the host
    // did not write: nothing staged, nothing changes.
    let mut a = field(100);
    let r = Request {
        sequence: a.next_sequence(),
        command: Command::Trust(TrustIntent::EquipCharacter {
            row: 0,
            slot: Slot::Body,
            item: None,
        }),
    };
    assert!(!a.receive(&r.encode().unwrap()).unwrap());
}

#[test]
fn companion_equipment_is_written_to_its_own_save_and_its_seat_fights_with_it() {
    let root = temp_root("own-save");
    let store = |z| save::SaveStore::new(&root, wn::scene(z).unwrap());
    // The base catalog (armor.txt): Bronze Harness (Lv1 WAR...), Leather
    // Vest (Lv7), Robe (no WAR).
    let def = |i| world_core::loadout::definition(i).unwrap();
    let (fits, too_high, other_job) = (
        def(Item::BronzeHarness),
        def(Item::LeatherVest),
        def(Item::Robe),
    );
    // Ayla: a level 5 Warrior with the equipment rules, carrying armor.
    {
        let mut entry = CharacterEntry::load(&root);
        let mut host = Host::new(field(100), entry.gate(), store(100));
        entry
            .enter_with_starting_job("Ayla".into(), Appearance::Default, Some(Job::Warrior))
            .unwrap();
        host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
            .unwrap();
        host.without_kept_items();
        level(&mut host, 5);
        let mut cp = host.checkpoint();
        {
            let d = cp.data_mut();
            d.inventory.enable_loadout(d.career, d.journey).unwrap();
            for a in [fits, too_high, other_job] {
                assert!(d.inventory.add(a.item, 1));
            }
        }
        host.restore(cp).unwrap();
        host.save(&store(100), camera()).unwrap();
    }
    let ayla_path = fs::read_dir(&root)
        .unwrap()
        .map(|e| e.unwrap().path())
        .find(|p| p.extension().is_some_and(|x| x == "journeys"))
        .unwrap();
    let original = fs::read(&ayla_path).unwrap();

    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(field(100), entry.gate(), store(100));
    entry
        .create_with_starting_job("Pathfinder".into(), Appearance::Default, Some(Job::Warrior))
        .unwrap();
    entry
        .enter_with_starting_job("Pathfinder".into(), Appearance::Default, Some(Job::Warrior))
        .unwrap();
    host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
        .unwrap();
    host.without_kept_items();
    level(&mut host, 5);
    let mut cp = host.checkpoint();
    cp.data_mut().trust = trust::Record::verification_seed().unwrap();
    host.restore(cp).unwrap();
    let ayla = alter_egos::list(&root, "Pathfinder")
        .into_iter()
        .find(|c| c.profile.name == "Ayla")
        .unwrap();
    assert_eq!(ayla.locked, None);
    assert_eq!(ayla.gear.unwrap().1.equipped(Slot::Body), None);
    // The companion's own rules: job, level, ownership.
    assert_eq!(
        alter_egos::equip_blocker(&ayla, Slot::Body, Some(fits.item)),
        None
    );
    assert!(
        alter_egos::equip_blocker(&ayla, Slot::Body, Some(too_high.item))
            .is_some_and(|r| r.contains("level"))
    );
    assert!(
        alter_egos::equip_blocker(&ayla, Slot::Body, Some(other_job.item))
            .is_some_and(|r| r.contains("job"))
    );
    assert!(
        alter_egos::equip_blocker(&ayla, Slot::Head, Some(Item::BronzeCap))
            .is_some_and(|r| r.contains("copy"))
    );
    assert!(alter_egos::candidates(&ayla.gear.unwrap().1, Slot::Body).contains(&Some(fits.item)));

    // Called, she fights with her own (empty) equipment.
    assert!(send(
        &mut host,
        Command::Trust(TrustIntent::CallCharacter {
            row: ayla.row,
            preset: Preset::Melee,
        })
    ));
    for _ in 0..180 {
        host.advance(1. / 60.).unwrap();
    }
    let m = host
        .state()
        .trust
        .seat_of_alter_ego("Ayla")
        .expect("Ayla joined");
    let bare = host
        .state()
        .party_battle
        .seat_gear(m)
        .expect("her gear staged");
    assert_eq!(bare.defense, 0);
    assert!(bare.damage > 0);

    // The Party window's change: written into Ayla's own save.
    assert!(
        equip(&mut host, ayla.row, Slot::Body, Some(fits.item)),
        "{}",
        last_line(&host)
    );
    assert!(last_line(&host).contains("Ayla's equipment changes"));
    let written = fs::read(&ayla_path).unwrap();
    assert_ne!(written, original);
    assert_eq!(
        written[..12],
        original[..12],
        "same journal format and version"
    );
    let reread = alter_egos::list(&root, "Pathfinder")
        .into_iter()
        .find(|c| c.profile.name == "Ayla")
        .unwrap();
    assert_eq!(reread.gear.unwrap().1.equipped(Slot::Body), Some(fits.item));
    assert_eq!(reread.outfit[1], Some(fits.item), "her look follows");
    assert_eq!(
        reread.gear.unwrap().1.count(fits.item),
        1,
        "the item stayed in her own bag"
    );
    assert_eq!(
        host.state().inventory.count(fits.item),
        0,
        "never the player's"
    );
    // Exactly one backup, of the save as it was.
    let saved = backups(&root);
    assert_eq!(saved.len(), 1);
    assert_eq!(fs::read(&saved[0]).unwrap(), original);
    // Her seat now wears it (live, the next tick).
    host.advance(1. / 60.).unwrap();
    let worn = host.state().party_battle.seat_gear(m).unwrap();
    assert_eq!(worn.defense, fits.defense);

    // Refused: too high a level, another job's armor (nothing written).
    for refused in [too_high.item, other_job.item] {
        assert!(!equip(&mut host, ayla.row, Slot::Body, Some(refused)));
        assert!(
            last_line(&host).contains("job or level"),
            "{}",
            last_line(&host)
        );
    }
    assert_eq!(fs::read(&ayla_path).unwrap(), written);
    // The playing character is never a companion.
    let me = crate::roster::Store::new(&root)
        .load()
        .unwrap()
        .roster()
        .profiles()
        .iter()
        .position(|p| p.name == "Pathfinder")
        .unwrap() as u8;
    assert!(alter_egos::equip(&root, "Pathfinder", me, Slot::Body, None, &mut Vec::new()).is_err());
    // A character being played is never written.
    {
        let _playing = alter_egos::playing_lock(&ayla_path, false).unwrap();
        assert!(!equip(&mut host, ayla.row, Slot::Body, None));
        assert!(
            last_line(&host).contains("being played"),
            "{}",
            last_line(&host)
        );
        assert_eq!(fs::read(&ayla_path).unwrap(), written);
    }
    // Unequip: a second change, no second backup this session.
    assert!(equip(&mut host, ayla.row, Slot::Body, None));
    assert_eq!(backups(&root).len(), 1);
    assert!(equip(&mut host, ayla.row, Slot::Body, Some(fits.item)));
    let last = fs::read(&ayla_path).unwrap();
    assert_eq!(last[..12], original[..12]);

    // Save & Continue: called again, her seat wears what her own save holds.
    host.save(&store(100), camera()).unwrap();
    drop(host);
    drop(entry);
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(field(100), entry.gate(), store(100));
    host.continue_character(&mut entry).unwrap();
    // Alter egos leave as the game is left: she is called again.
    assert_eq!(host.state().trust.seat_of_alter_ego("Ayla"), None);
    assert_eq!(host.state().party_battle.seat_gear(m), None);
    // (The recast of her last call runs on: minutes, not more.)
    let called = (0..40).any(|_| {
        for _ in 0..600 {
            host.advance(1. / 60.).unwrap();
        }
        send(
            &mut host,
            Command::Trust(TrustIntent::CallCharacter {
                row: ayla.row,
                preset: Preset::Melee,
            }),
        )
    });
    assert!(called, "{}", last_line(&host));
    for _ in 0..180 {
        host.advance(1. / 60.).unwrap();
    }
    let m = host
        .state()
        .trust
        .seat_of_alter_ego("Ayla")
        .expect("Ayla joined again");
    assert_eq!(
        host.state().party_battle.seat_gear(m).map(|g| g.defense),
        Some(fits.defense)
    );
    // Ayla herself, played afterwards, wears it from her own save.
    drop(host);
    drop(entry);
    let profile = crate::roster::Store::new(&root)
        .load()
        .unwrap()
        .roster()
        .profiles()
        .iter()
        .find(|p| p.name == "Ayla")
        .cloned()
        .unwrap();
    let journal = crate::journal::Store::new(&root, &profile)
        .unwrap()
        .load()
        .unwrap()
        .unwrap();
    assert_eq!(
        journal.active().inventory.equipped(Slot::Body),
        Some(fits.item)
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn a_played_character_holds_its_session_lock_until_its_host_ends() {
    let root = temp_root("session-lock");
    let store = |z| save::SaveStore::new(&root, wn::scene(z).unwrap());
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(field(100), entry.gate(), store(100));
    entry
        .enter_with_starting_job("Ayla".into(), Appearance::Default, Some(Job::Warrior))
        .unwrap();
    host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
        .unwrap();
    host.without_kept_items();
    host.save(&store(100), camera()).unwrap();
    let path = host.character_save_path().unwrap().to_owned();
    assert!(
        alter_egos::playing_lock(&path, false).is_err(),
        "held while played"
    );
    // The session's own saves still take the commit lock.
    host.save(&store(100), camera()).unwrap();
    drop(host);
    assert!(
        alter_egos::playing_lock(&path, false).is_ok(),
        "released after"
    );
    // No new file: the session lock lives inside the existing lock file.
    let names: Vec<String> = fs::read_dir(&root)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert!(names.iter().all(|n| !n.contains("playing")), "{names:?}");
    drop(entry);
    let _ = fs::remove_dir_all(&root);
}

/// rc19 testers' report: a companion's jobs are changed from the Trust list,
/// in the companion's own save.
#[test]
fn companion_jobs_are_changed_in_its_own_save() {
    let root = temp_root("jobs");
    let store = |z| save::SaveStore::new(&root, wn::scene(z).unwrap());
    let harness = world_core::loadout::definition(Item::BronzeHarness).unwrap();
    for name in ["Ayla", "Pathfinder"] {
        let mut entry = CharacterEntry::load(&root);
        let mut host = Host::new(field(100), entry.gate(), store(100));
        if name == "Pathfinder" {
            entry
                .create_with_starting_job(name.into(), Appearance::Default, Some(Job::Warrior))
                .unwrap();
        }
        entry
            .enter_with_starting_job(name.into(), Appearance::Default, Some(Job::Warrior))
            .unwrap();
        host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
            .unwrap();
        host.without_kept_items();
        level(&mut host, 20);
        let mut cp = host.checkpoint();
        {
            let d = cp.data_mut();
            d.inventory.enable_loadout(d.career, d.journey).unwrap();
            assert!(d.inventory.add(harness.item, 1));
            let career = d.career;
            assert!(d
                .inventory
                .equip_slot(Slot::Body, Some(harness.item), career));
            d.trust = trust::Record::verification_seed().unwrap();
        }
        host.restore(cp).unwrap();
        if name == "Ayla" {
            host.save(&store(100), camera()).unwrap();
            continue;
        }
        let ayla = || {
            alter_egos::list(&root, "Pathfinder")
                .into_iter()
                .find(|c| c.profile.name == "Ayla")
                .unwrap()
        };
        let row = ayla().row;
        let change = |host: &mut Host, support, job| {
            send(
                host,
                Command::Trust(TrustIntent::ChangeCharacterJob { row, support, job }),
            )
        };
        // No support job before its quest; an unlocked job it may take.
        assert!(alter_egos::jobs(&ayla(), true).is_empty());
        assert!(!change(&mut host, true, Some(Job::WhiteMage)));
        assert!(last_line(&host).contains("support jobs"));
        assert!(alter_egos::jobs(&ayla(), false).contains(&(Job::Warrior, 20)));
        assert!(alter_egos::jobs(&ayla(), false).contains(&(Job::BlackMage, 1)));
        assert!(
            change(&mut host, false, Some(Job::BlackMage)),
            "{}",
            last_line(&host)
        );
        assert!(last_line(&host).contains("Ayla changes jobs"));
        let now = ayla();
        let ego = now.ego.as_ref().unwrap();
        assert_eq!((ego.job, ego.level), (Job::BlackMage, 1));
        // What a Black Mage cannot wear came off, into the bag.
        let bag = now.gear.unwrap().1;
        assert_eq!(bag.equipped(Slot::Body), None);
        assert_eq!(bag.count(harness.item), 1);
        assert_eq!(backups(&root).len(), 1);
        // Back again: the Warrior's level was kept.
        assert!(change(&mut host, false, Some(Job::Warrior)));
        assert_eq!(ayla().ego.unwrap().level, 20);
        // Not while it is in the party.
        assert!(send(
            &mut host,
            Command::Trust(TrustIntent::CallCharacter {
                row,
                preset: Preset::Melee,
            })
        ));
        for _ in 0..180 {
            host.advance(1. / 60.).unwrap();
        }
        assert!(!change(&mut host, false, Some(Job::BlackMage)));
        assert!(last_line(&host).contains("Release"));
    }
    // It still plays on as itself.
    let mut entry = CharacterEntry::load(&root);
    entry
        .enter_with_starting_job("Ayla".into(), Appearance::Default, None)
        .unwrap();
    std::fs::remove_dir_all(&root).unwrap();
}
