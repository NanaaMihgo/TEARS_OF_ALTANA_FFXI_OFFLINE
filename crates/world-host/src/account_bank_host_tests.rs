//! The account bank through the host: transfers, crashes, older saves and a
//! second character.
use super::*;
use crate::extras_host_tests::{camera, temp_root};
use crate::identity::{Appearance, CharacterEntry};
use glam::{Vec2, Vec3};
use std::{fs, sync::Arc};
use world_core::{
    account_bank::Key,
    area::{Binding, Definition},
    authority::{Command, MogHouseCommand},
    campaign::{Campaign, INITIAL_HOME, SOUTHERN_SAN_DORIA},
    collision::CollisionWorld,
    inventory::Item,
    jobs::Job,
};

const RARE: Key = Key::Item(Item::MineGravel);

/// Southern San d'Oria, whose Mog House the characters stand in.
fn town() -> Authority {
    let (c, r) = (Vec3::from(INITIAL_HOME), 40.);
    let floor = CollisionWorld::new([
        [
            [c.x - r, c.y, c.z - r],
            [c.x + r, c.y, c.z + r],
            [c.x + r, c.y, c.z - r],
        ],
        [
            [c.x - r, c.y, c.z - r],
            [c.x - r, c.y, c.z + r],
            [c.x + r, c.y, c.z + r],
        ],
    ]);
    let definition = Definition::new_with_spawn(
        Binding {
            scene: SOUTHERN_SAN_DORIA,
            area_ordinal: 230,
            entity_slot: 6950,
            entity_source: 91,
            area_source: 92,
        },
        vec![],
        c,
    )
    .unwrap();
    Authority::new_area(floor, Vec2::ZERO, SOUTHERN_SAN_DORIA, Arc::new(definition)).unwrap()
}
fn store(root: &std::path::Path) -> save::SaveStore {
    save::SaveStore::new(root, SOUTHERN_SAN_DORIA)
}
/// A new character in its Mog House, or an older one continued.
fn enter(root: &std::path::Path, name: Option<&str>) -> (Host, CharacterEntry) {
    let mut entry = CharacterEntry::load(root);
    let mut host = Host::new(town(), entry.gate(), store(root));
    if let Some(name) = name {
        entry
            .enter_with_starting_job(name.into(), Appearance::Default, Some(Job::Warrior))
            .unwrap();
        host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
            .unwrap();
    } else {
        host.continue_character(&mut entry).unwrap();
    }
    at_home(&mut host);
    (host, entry)
}
/// In the Mog House, so that the bank is in reach.
fn at_home(host: &mut Host) {
    let mut cp = host.checkpoint();
    let exit = world_core::mog_house::exit(230, 1).unwrap();
    cp.mog_house.visit = Some(world_core::mog_house::Visit {
        zone: 230,
        entrance: 1,
        model: exit.own_model,
        back: host.state().player.position,
        back_heading: 0.,
    });
    host.restore(cp).unwrap();
    host.advance(1. / 60.).unwrap();
}
fn hold(host: &mut Host, item: Item, n: u16) {
    let mut cp = host.checkpoint();
    assert!(cp.inventory.add(item, n));
    host.restore(cp).unwrap();
}
fn send(host: &mut Host, key: Key, count: u16, deposit: bool) -> bool {
    let state = host.state();
    let expected = if deposit {
        state.bank_held(key)
    } else {
        state.bank_count(key)
    };
    let command = Command::MogHouse(MogHouseCommand::Bank {
        key,
        count,
        expected,
        deposit,
    });
    let request = world_core::authority::Request {
        sequence: host.authority.next_sequence(),
        command,
    };
    host.receive(&request.encode().unwrap()).unwrap()
}
fn has(host: &Host, key: Key) -> (u16, u32) {
    (
        host.state().bank_held(key),
        host.state().bank.bank.count(key),
    )
}

#[test]
fn a_crash_after_the_bank_was_written_settles_to_one() {
    let root = temp_root("bank-crash");
    let (mut host, entry) = enter(&root, Some("Wayfarer"));
    assert_eq!(host.state().bank_access_blocker(), None);
    hold(&mut host, Item::MineGravel, 1);
    host.save(&store(&root), camera()).unwrap();
    // In the bank; the character's save still has it.
    assert!(send(&mut host, RARE, 1, true));
    assert_eq!(has(&host, RARE), (0, 1));
    drop((host, entry));
    let (mut host, entry) = enter(&root, None);
    assert_eq!(has(&host, RARE), (0, 1));
    assert!(host.state().bank.note.is_some());
    host.save(&store(&root), camera()).unwrap();
    // Out of the bank; the save does not have it.
    assert!(send(&mut host, RARE, 1, false));
    assert_eq!(has(&host, RARE), (1, 0));
    drop((host, entry));
    let (host, entry) = enter(&root, None);
    assert_eq!(has(&host, RARE), (0, 1));
    // Settled, and gone again before any save.
    drop((host, entry));
    let (mut host, entry) = enter(&root, None);
    assert_eq!(has(&host, RARE), (0, 1));
    // Saved after the transfer: nothing to settle.
    assert!(send(&mut host, RARE, 1, false));
    host.save(&store(&root), camera()).unwrap();
    drop((host, entry));
    let (host, entry) = enter(&root, None);
    assert_eq!(has(&host, RARE), (1, 0));
    assert!(host.state().bank.note.is_none());
    drop((host, entry));
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn an_older_save_put_back_does_not_double() {
    let root = temp_root("bank-older");
    let (mut host, entry) = enter(&root, Some("Wayfarer"));
    hold(&mut host, Item::MineGravel, 1);
    host.save(&store(&root), camera()).unwrap();
    let main = host.character_save_path().unwrap().to_path_buf();
    let files: Vec<_> = fs::read_dir(&root)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.starts_with(&root) && p.is_file())
        .filter(|p| {
            let stem = main.file_name().unwrap().to_string_lossy().into_owned();
            let name = p.file_name().unwrap().to_string_lossy().into_owned();
            name.starts_with(&stem) && !name.ends_with(".lock")
        })
        .map(|p| (fs::read(&p).unwrap(), p))
        .collect();
    assert!(send(&mut host, RARE, 1, true));
    host.save(&store(&root), camera()).unwrap();
    drop((host, entry));
    for (bytes, p) in files {
        fs::write(p, bytes).unwrap();
    }
    let (host, entry) = enter(&root, None);
    assert_eq!(has(&host, RARE), (0, 1));
    drop((host, entry));
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn a_bank_that_cannot_be_written_moves_nothing() {
    let root = temp_root("bank-unwritten");
    let (mut host, entry) = enter(&root, Some("Wayfarer"));
    hold(&mut host, Item::MineGravel, 1);
    // A folder in the file's place.
    fs::create_dir(root.join("account.bank")).unwrap();
    assert!(!send(&mut host, RARE, 1, true));
    assert_eq!(host.state().bank_held(RARE), 1);
    assert!(host.state().bank.closed.is_some());
    fs::remove_dir(root.join("account.bank")).unwrap();
    host.open_bank();
    assert!(send(&mut host, RARE, 1, true));
    assert_eq!(has(&host, RARE), (0, 1));
    drop((host, entry));
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn another_character_finds_what_the_first_put_in() {
    let root = temp_root("bank-shared");
    let (mut host, entry) = enter(&root, Some("Wayfarer"));
    hold(&mut host, Item::MineGravel, 1);
    assert!(send(&mut host, RARE, 1, true));
    host.save(&store(&root), camera()).unwrap();
    drop((host, entry));
    let (mut host, entry) = enter(&root, Some("Traveler"));
    assert_eq!(has(&host, RARE), (0, 1));
    assert!(send(&mut host, RARE, 1, false));
    assert_eq!(has(&host, RARE), (1, 0));
    // A second one stays in the bank: one Rare to a character.
    crate::account_bank::transfer(&root, 9, RARE, 1, [0; 3], |_| true).unwrap();
    host.open_bank();
    assert!(!send(&mut host, RARE, 1, false));
    assert_eq!(has(&host, RARE), (1, 1));
    drop((host, entry));
    let _ = fs::remove_dir_all(&root);
}
