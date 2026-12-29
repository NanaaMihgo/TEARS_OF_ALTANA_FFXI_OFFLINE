//! re846: the story rewards older builds do not know and the earned titles
//! through the host's save: the main file holds none of them (what v117
//! and v118 accept), `.extras` keeps them, Continue gives them back, and
//! without the sidecar the records read as those builds read them.
use super::*;
use crate::identity::{Appearance, CharacterEntry};
use glam::{Vec2, Vec3};
use std::{fs, sync::Arc};
use world_core::{
    area::{Binding, Definition},
    campaign::Campaign,
    collision::CollisionWorld,
    inventory::Item,
    jobs::Job,
    warp_network as wn,
};

pub(crate) fn camera() -> save::Camera {
    save::Camera {
        yaw: 0.,
        pitch: 0.35,
        distance: 6.,
    }
}
pub(crate) fn western_adoulin() -> Authority {
    let c = world_core::lsb_npcs::row(world_core::soa::BRENTON)
        .unwrap()
        .position;
    let (x, y, z, r) = (c.x, c.y, c.z, 6.);
    let floor = CollisionWorld::new([
        [[x - r, y, z - r], [x + r, y, z + r], [x + r, y, z - r]],
        [[x - r, y, z - r], [x - r, y, z + r], [x + r, y, z + r]],
    ]);
    let scene = wn::scene(256).unwrap();
    let definition = Arc::new(
        Definition::new_with_spawn(
            Binding {
                scene,
                area_ordinal: 256,
                entity_slot: 86235 + 256,
                entity_source: 91,
                area_source: 97,
            },
            vec![],
            c + Vec3::new(3., 0., 3.),
        )
        .unwrap(),
    );
    Authority::new_area(floor, Vec2::ZERO, scene, definition).unwrap()
}
pub(crate) fn temp_root(tag: &str) -> std::path::PathBuf {
    let root = std::env::temp_dir().join(format!(
        "ffxi-re846-{tag}-{}-{}-{}",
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
/// `RE846_EXTRAS_FIXTURE`: a copy of the save folder (for the v117/v118
/// upgrade tools' proof).
fn keep_fixture(root: &std::path::Path) {
    if let Some(keep) = std::env::var_os("RE846_EXTRAS_FIXTURE") {
        let keep = std::path::PathBuf::from(keep);
        fs::create_dir_all(&keep).unwrap();
        for e in fs::read_dir(root).unwrap() {
            let e = e.unwrap();
            if e.file_type().unwrap().is_file() {
                fs::copy(e.path(), keep.join(e.file_name())).unwrap();
            }
        }
    }
}

#[test]
fn kept_items_and_titles_ride_beside_the_save_and_old_readers_see_none() {
    let root = temp_root("extras");
    let store = save::SaveStore::new(&root, wn::scene(256).unwrap());
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(western_adoulin(), entry.gate(), store.clone());
    entry
        .enter_with_starting_job("Wayfarer".into(), Appearance::Default, Some(Job::Warrior))
        .unwrap();
    host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
        .unwrap();
    host.without_kept_items();
    let mut cp = host.checkpoint();
    let before = cp.inventory;
    for item in &Item::BESIDE[..4] {
        assert!(cp.inventory.add(*item, 1), "{item:?}");
    }
    assert!(!cp.inventory.add(Item::JeunoanFlag, 1), "rare: one copy");
    let mut titles = world_core::titles::Titles::default();
    titles.earn(601);
    titles.earn(610);
    cp.titles = titles;
    let held = cp.inventory;
    host.restore(cp).unwrap();
    host.save(&store, camera()).unwrap();
    let path = host.character_save_path().unwrap().to_owned();
    let bytes = fs::read(&path).unwrap();
    // The main file: no kept id anywhere in its records (v117/v118 read
    // the bag as it was before the rewards).
    let journal = crate::journal::Journal::decode(&bytes).unwrap();
    for s in journal.snapshots() {
        for item in Item::BESIDE {
            assert_eq!(s.inventory.count(item), 0, "{item:?}");
        }
        assert!(s.titles.is_empty());
    }
    assert_eq!(journal.active().inventory, before);
    // `.extras` keeps them, slot for slot.
    let kept =
        crate::extras::decode(&fs::read(crate::extras::path(&path)).unwrap(), &bytes).unwrap();
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].items, held.split_beside().1);
    assert_eq!(kept[0].items.len(), 4);
    assert_eq!(kept[0].titles, Some(titles));
    keep_fixture(&root);
    drop(host);
    drop(entry);
    // Continue: everything back.
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(western_adoulin(), entry.gate(), store.clone());
    host.continue_character(&mut entry).unwrap();
    assert_eq!(host.state().inventory, held);
    assert_eq!(host.state().titles, titles);
    assert_eq!(host.state().titles.current(), Some(610));
    drop(host);
    drop(entry);
    // A stale sidecar (the main file rewritten, as an older build would):
    // ignored, the bag as the main file has it.
    let mut stale = fs::read(crate::extras::path(&path)).unwrap();
    stale[12] ^= 1;
    fs::write(crate::extras::path(&path), &stale).unwrap();
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(western_adoulin(), entry.gate(), store.clone());
    host.continue_character(&mut entry).unwrap();
    assert_eq!(host.state().inventory, before);
    assert!(host.state().titles.is_empty());
    drop(host);
    drop(entry);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn kept_stacks_return_to_their_slots_or_the_first_free_one() {
    let journey = world_core::journey::Journey::Available;
    let mut bag = world_core::inventory::Bag::legacy(journey);
    assert!(bag.add(Item::BronzeSword, 1));
    assert!(bag.add(Item::Elixir, 1));
    assert!(bag.add(Item::AdamanIngot, 3));
    let (older, kept) = bag.split_beside();
    assert_eq!(
        older.count(Item::Elixir) + older.count(Item::AdamanIngot),
        0
    );
    assert_eq!(older.count(Item::BronzeSword), 1);
    // The legacy bag's starter stack holds slot 0.
    let first = bag
        .stacks
        .iter()
        .position(|s| s.item == Some(Item::Elixir))
        .unwrap() as u8;
    assert_eq!(
        kept,
        vec![(first, Item::Elixir, 1), (first + 1, Item::AdamanIngot, 3)]
    );
    let mut back = older;
    assert_eq!(back.merge_beside(&kept, journey), 2);
    assert_eq!(back, bag);
    // An older build put something in the Elixir's slot: it takes the next
    // free slot; a held one is not doubled.
    let mut moved = older;
    assert!(moved.add(Item::Pebble, 1));
    assert_eq!(moved.merge_beside(&kept, journey), 2);
    assert_eq!(moved.count(Item::Elixir), 1);
    assert_eq!(moved.merge_beside(&kept, journey), 0);
    assert_eq!(moved.count(Item::AdamanIngot), 3);
}

/// re847: `RE847_EXTRAS_FIXTURE`: a copy of the save folder (for the
/// v118/v119 upgrade tools' proof).
fn keep_fixture_847(root: &std::path::Path) {
    if let Some(keep) = std::env::var_os("RE847_EXTRAS_FIXTURE") {
        let keep = std::path::PathBuf::from(keep);
        fs::create_dir_all(&keep).unwrap();
        for e in fs::read_dir(root).unwrap() {
            let e = e.unwrap();
            if e.file_type().unwrap().is_file() {
                fs::copy(e.path(), keep.join(e.file_name())).unwrap();
            }
        }
    }
}

#[test]
fn withheld_rewards_are_given_equipped_kept_and_claimed_beside_the_save() {
    use world_core::{crystal_war as cw, loadout::Slot};
    let root = temp_root("re847");
    let store = save::SaveStore::new(&root, wn::scene(256).unwrap());
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(western_adoulin(), entry.gate(), store.clone());
    entry
        .enter_with_starting_job("Wayfarer".into(), Appearance::Default, Some(Job::Warrior))
        .unwrap();
    host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
        .unwrap();
    host.without_kept_items();
    let before = host.checkpoint().inventory;
    // Steamed Rams completed before re847 (its Sprinter's Shoes withheld):
    // the next tick gives them, once.
    let mut cp = host.checkpoint();
    cp.key_items
        .grant(world_core::key_items::KeyItem::PureWhiteFeather);
    *cp.wotg.quests_mut() = cw::Log::with_completed(cw::STEAMED_RAMS);
    host.restore(cp).unwrap();
    host.advance(1. / 60.).unwrap();
    assert_eq!(host.state().inventory.count(Item::SprintersShoes), 1);
    let steamed = world_core::item_awards::awards()
        .iter()
        .find(|a| a.content == "Steamed Rams")
        .unwrap()
        .index;
    assert!(host.state().claimed.has(steamed));
    assert!(host.state().battle.entries().iter().any(|e| matches!(
        e.kind,
        world_core::battle::Kind::RewardObtained {
            item: Item::SprintersShoes,
            count: 1
        }
    )));
    host.advance(1. / 60.).unwrap();
    assert_eq!(host.state().inventory.count(Item::SprintersShoes), 1);
    // Worn (feet; LandSandBoat's DEF 1 and model 163), and Imperial Bronze
    // Pieces held beside them.
    let mut cp = host.checkpoint();
    assert!(cp.inventory.add(Item::ImperialBronzePiece, 10));
    let career = cp.career;
    assert!(cp
        .inventory
        .equip_slot(Slot::Feet, Some(Item::SprintersShoes), career));
    assert_eq!(cp.inventory.loadout.defense(), before.loadout.defense() + 1);
    let held = cp.inventory;
    host.restore(cp).unwrap();
    host.save(&store, camera()).unwrap();
    let path = host.character_save_path().unwrap().to_owned();
    let bytes = fs::read(&path).unwrap();
    // The main file: neither the shoes nor the pieces, in the bag or worn.
    let journal = crate::journal::Journal::decode(&bytes).unwrap();
    for s in journal.snapshots() {
        for item in Item::BESIDE {
            assert_eq!(s.inventory.count(item), 0, "{item:?}");
        }
        assert_eq!(s.inventory.equipped(Slot::Feet), None);
        assert!(s.claimed.is_empty());
    }
    let kept =
        crate::extras::decode(&fs::read(crate::extras::path(&path)).unwrap(), &bytes).unwrap();
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].equipped, vec![(Slot::Feet, Item::SprintersShoes)]);
    assert!(kept[0].claimed.has(steamed));
    assert_eq!(kept[0].items, held.split_beside().1);
    keep_fixture_847(&root);
    drop(host);
    drop(entry);
    // Continue: worn again, the reward still claimed (not given twice).
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(western_adoulin(), entry.gate(), store.clone());
    host.continue_character(&mut entry).unwrap();
    assert_eq!(host.state().inventory, held);
    assert_eq!(
        host.state().inventory.equipped(Slot::Feet),
        Some(Item::SprintersShoes)
    );
    host.advance(1. / 60.).unwrap();
    assert_eq!(host.state().inventory.count(Item::SprintersShoes), 1);
    drop(host);
    drop(entry);
    // A stale sidecar (an older build rewrote the save): the kept items are
    // gone with it, and the completed quest gives its reward again.
    let mut stale = fs::read(crate::extras::path(&path)).unwrap();
    stale[12] ^= 1;
    fs::write(crate::extras::path(&path), &stale).unwrap();
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(western_adoulin(), entry.gate(), store.clone());
    host.continue_character(&mut entry).unwrap();
    assert_eq!(host.state().inventory.count(Item::SprintersShoes), 0);
    assert_eq!(host.state().inventory.count(Item::ImperialBronzePiece), 0);
    host.advance(1. / 60.).unwrap();
    assert_eq!(host.state().inventory.count(Item::SprintersShoes), 1);
    drop(host);
    drop(entry);
    let _ = fs::remove_dir_all(&root);
}

/// A kept weapon in the main hand: the record's main file bytes hold the
/// empty hand and no weapon (what the builds before it read), `.extras`
/// holds the stack in the record's own entry and the weapon in its main
/// weapon entry. (The hand is set on the record directly: this level-1
/// Warrior may not wield the level-75 Sturdy Axe, and the host refuses it;
/// `kept_gear`'s tests put it back in a level-75 hand,
/// `Bag::restore_beside_weapon`.) Through the host's save and Continue the
/// stack alone rides beside the save and comes back.
#[test]
fn a_kept_main_weapon_rides_in_its_own_entry() {
    let root = temp_root("kept-weapon");
    let store = save::SaveStore::new(&root, wn::scene(256).unwrap());
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(western_adoulin(), entry.gate(), store.clone());
    entry
        .enter_with_starting_job("Wayfarer".into(), Appearance::Default, Some(Job::Warrior))
        .unwrap();
    host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
        .unwrap();
    host.without_kept_items();
    let mut cp = host.checkpoint();
    assert!(cp.inventory.add(Item::SturdyAxe, 1));
    host.restore(cp.clone()).unwrap();
    let hand = cp.inventory.weapon;
    cp.inventory.weapon = Some(Item::SturdyAxe);
    let record = crate::snapshot_checkpoint(&cp, 42, camera());
    let main = record.encode();
    let id = (Item::SturdyAxe as u32).to_le_bytes();
    assert_eq!(main[128..132], [0; 4]);
    assert!(!main[64..128].windows(4).any(|w| w == id));
    let bytes = crate::extras::encode(&main, [&record].into_iter()).unwrap();
    let kept = crate::extras::decode(&bytes, &main).unwrap();
    assert_eq!(
        kept.iter().map(|k| k.index).collect::<Vec<_>>(),
        [0, crate::extras::WEAPON]
    );
    // The record's own entry: the stack, no equipped slot (the main slot
    // never goes there: the older readers refuse it).
    assert!(kept[0].equipped.is_empty());
    assert_eq!(kept[0].items, cp.inventory.split_beside().1);
    let story = kept[1].story.unwrap();
    assert_eq!(story[..4], id);
    assert!(story[4..].iter().all(|b| *b == 0));
    assert!(kept[1].items.is_empty() && kept[1].equipped.is_empty());
    // The host's save and Continue: the stack beside the save, back.
    host.save(&store, camera()).unwrap();
    drop(host);
    drop(entry);
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(western_adoulin(), entry.gate(), store.clone());
    host.continue_character(&mut entry).unwrap();
    assert_eq!(host.state().inventory.count(Item::SturdyAxe), 1);
    assert_eq!(host.state().inventory.weapon, hand);
    drop(host);
    drop(entry);
    let _ = fs::remove_dir_all(&root);
}

/// What is worn from a Mog Wardrobe is saved in it and worn again after a
/// Continue, with a full inventory too: weapon and armour, once each. A lost
/// `.room` file costs what lay in the wardrobe and no more.
#[test]
fn wardrobe_pieces_are_worn_again_after_a_continue() {
    use world_core::{loadout::Slot, mog_bags};
    let root = temp_root("wardrobe-worn");
    let store = save::SaveStore::new(&root, wn::scene(256).unwrap());
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(western_adoulin(), entry.gate(), store.clone());
    entry
        .enter_with_starting_job("Wayfarer".into(), Appearance::Default, Some(Job::Warrior))
        .unwrap();
    host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
        .unwrap();
    let mut cp = host.checkpoint();
    let weapon = cp.inventory.weapon.expect("the starter weapon");
    let mut worn = vec![(Slot::Main, weapon)];
    // A kept piece and a plain one.
    let career = cp.career;
    cp.inventory.add(Item::BronzeHarness, 1);
    cp.inventory
        .equip_slot(Slot::Body, Some(Item::BronzeHarness), career);
    worn.push((Slot::Body, Item::BronzeHarness));
    worn.extend(
        [Slot::Hands, Slot::Legs, Slot::Feet, Slot::RingLeft]
            .into_iter()
            .filter_map(|s| Some((s, cp.inventory.equipped(s)?))),
    );
    for (slot, item) in &worn {
        let data = &mut *cp;
        let (bag, bags) = (&mut data.inventory, &mut data.mog_room.bags);
        bag.equip_slot(*slot, None, career);
        let n = bag.count(*item);
        assert!(bags.transfer(mog_bags::WARDROBES, bag, *item, 1, n, true));
        bags.fetch(bag, *slot, *item).unwrap();
        assert!(bag.equip_slot(*slot, Some(*item), career), "{item:?}");
    }
    for id in 1.. {
        if cp.inventory.used() == cp.inventory.capacity() {
            break;
        }
        if let Ok(other) = Item::decode(id) {
            if world_core::drop_gear::sell_price(other).is_some() && cp.inventory.count(other) == 0
            {
                cp.inventory.add(other, 1);
            }
        }
    }
    host.restore(cp.clone()).unwrap();
    host.save(&store, camera()).unwrap();
    drop(host);
    drop(entry);
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(western_adoulin(), entry.gate(), store.clone());
    host.continue_character(&mut entry).unwrap();
    let state = host.state();
    assert_eq!(state.inventory, cp.inventory);
    assert_eq!(state.mog_room, cp.mog_room);
    for (slot, item) in &worn {
        assert_eq!(state.inventory.equipped(*slot), Some(*item));
        assert_eq!(state.mog_room.bags.home(*slot), Some(mog_bags::WARDROBES));
    }
    drop(host);
    drop(entry);
    let _ = fs::remove_dir_all(&root);
}

/// Worn haste gear: the main file holds neither the piece nor the interval it
/// gave the swing under way, which is saved as finished.
#[test]
fn a_hasted_swing_is_saved_without_the_gears_interval() {
    use world_core::{jobs::Career, loadout::Slot, practice};
    let root = temp_root("hasted-swing");
    let store = save::SaveStore::new(&root, wn::scene(256).unwrap());
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(western_adoulin(), entry.gate(), store);
    entry
        .enter_with_starting_job("Wayfarer".into(), Appearance::Default, Some(Job::Warrior))
        .unwrap();
    host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
        .unwrap();
    host.without_kept_items();
    let mut cp = host.checkpoint();
    let belt = Item::decode(15457).unwrap(); // Swift Belt, level 50
    assert!(cp.inventory.add(belt, 1));
    let mut able = Career::start_campaign_encounters(Job::Warrior, Campaign::SanDoria).unwrap();
    let rules = world_core::job_content::rules_for(able).unwrap();
    able.award(
        world_core::campaign::progression_99()
            .unwrap()
            .threshold(50)
            .unwrap(),
        rules,
    )
    .unwrap();
    let plain = cp.inventory;
    assert!(cp.inventory.equip_slot(Slot::Waist, Some(belt), able));
    let mut round =
        practice::Round::for_career(practice::Opponent::Area(0x01064007), 1, able).unwrap();
    assert!(round.attack_with_hands(10, 230, 1));
    cp.practice = Some(round);
    let saved = |cp: &world_core::authority::Checkpoint| {
        crate::snapshot_checkpoint(cp, 42, camera()).encode()[136..168].to_vec()
    };
    let finished = practice::Round::encode_saved(Some(round.without_kept_weapon()));
    assert_eq!(saved(&cp), finished);
    // Without the belt the swing is saved as it is.
    cp.inventory = plain;
    assert_eq!(saved(&cp), practice::Round::encode_saved(Some(round)));
    drop(host);
    drop(entry);
    let _ = fs::remove_dir_all(&root);
}

/// The Vigil weapons' weapon skill points (`.wsp`) and a completed
/// Unlocking a Myth (`.quests`) through the host's save and Continue: both
/// come back, and the learned mythic weapon skill with them.
#[test]
fn weapon_skill_points_and_a_learned_myth_ride_beside_the_save() {
    let root = temp_root("weapon-points");
    let store = save::SaveStore::new(&root, wn::scene(256).unwrap());
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(western_adoulin(), entry.gate(), store.clone());
    entry
        .enter_with_starting_job("Wayfarer".into(), Appearance::Default, Some(Job::Warrior))
        .unwrap();
    host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
        .unwrap();
    let mut cp = host.checkpoint();
    assert!(cp.inventory.add(Item::SturdyAxe, 1));
    assert_eq!(cp.weapon_points.credit(Item::SturdyAxe, 120), 120);
    let chain = world_core::quest_log::chain(3, 102).unwrap();
    for _ in 0..chain.steps.len() {
        cp.quest_log.advance(chain);
    }
    host.restore(cp).unwrap();
    host.save(&store, camera()).unwrap();
    assert!(fs::read_dir(&root).unwrap().any(|e| e
        .unwrap()
        .file_name()
        .to_string_lossy()
        .ends_with(".wsp")));
    drop(host);
    drop(entry);
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(western_adoulin(), entry.gate(), store.clone());
    host.continue_character(&mut entry).unwrap();
    assert_eq!(host.state().inventory.count(Item::SturdyAxe), 1);
    assert_eq!(host.state().weapon_points.points(Item::SturdyAxe), 120);
    assert_eq!(
        host.state().quest_log.status(3, 102),
        world_core::quest_log::Status::Completed
    );
    assert!(host.state().quest_log.mythic_learned(90, 1));
    drop(host);
    drop(entry);
    let _ = fs::remove_dir_all(&root);
}

/// re847: WotG mission 16 with Bonds That Never Die complete and Seekers of
/// Adoulin 2-5-1 at status 1 through the host's save: CWQ1, `.missions`
/// and `.coalition` hold only what v118/v119 read (mission 15 at status 0,
/// 2-5-1 at status 0, neither quest), `.extras` the rest; Continue gives
/// it back; a stale `.extras` leaves the older readers' view.
#[test]
fn the_story_past_v119_rides_in_extras() {
    use world_core::{crystal_war as cw, soa, wotg};
    let root = temp_root("re847-story");
    let store = save::SaveStore::new(&root, wn::scene(256).unwrap());
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(western_adoulin(), entry.gate(), store.clone());
    entry
        .enter_with_starting_job("Wayfarer".into(), Appearance::Default, Some(Job::Warrior))
        .unwrap();
    host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
        .unwrap();
    let mut cp = host.checkpoint();
    cp.key_items
        .grant(world_core::key_items::KeyItem::PureWhiteFeather);
    let mut w = wotg::Progress::wings_seed(wotg::SANDSWEPT_MEMORIES, 0).unwrap();
    *w.quests_mut() = w.quests().valor_seed(cw::BONDS_THAT_NEVER_DIE, 9).unwrap();
    cp.wotg = w;
    let mut a = soa::Record::coalition_seed(10)
        .unwrap()
        .mission_step_seed(soa::THE_CELENNIA_MEMORIAL_LIBRARY)
        .unwrap();
    a.history().unwrap();
    cp.soa = a;
    host.restore(cp).unwrap();
    let held = (host.state().wotg, host.state().soa);
    host.save(&store, camera()).unwrap();
    let path = host.character_save_path().unwrap().to_owned();
    let bytes = fs::read(&path).unwrap();
    // What the older readers see: no quest of mission 15's gate, mission 15
    // at status 0, 2-5-1 at status 0.
    let journal = crate::journal::Journal::decode(&bytes).unwrap();
    for s in journal.snapshots() {
        assert_eq!(
            s.wotg.quests().status(cw::BONDS_THAT_NEVER_DIE),
            cw::Status::Available
        );
    }
    let side = crate::coalition_desk::decode(
        &fs::read(crate::coalition_desk::path(&path)).unwrap(),
        &bytes,
    )
    .unwrap();
    let story = side[0].story.unwrap();
    assert_eq!((story[6], story[7]), (wotg::LAST_STORIED, 0));
    assert_eq!(side[0].desk.unwrap()[4], soa::THE_CELENNIA_MEMORIAL_LIBRARY);
    let kept =
        crate::extras::decode(&fs::read(crate::extras::path(&path)).unwrap(), &bytes).unwrap();
    assert_eq!(kept.len(), 1);
    assert!(kept[0].story.is_some());
    keep_fixture_847(&root);
    drop(host);
    drop(entry);
    // Continue: all of it back.
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(western_adoulin(), entry.gate(), store.clone());
    host.continue_character(&mut entry).unwrap();
    assert_eq!((host.state().wotg, host.state().soa), held);
    assert_eq!(
        host.state().wotg.mission(&host.state().key_items),
        wotg::SANDSWEPT_MEMORIES
    );
    drop(host);
    drop(entry);
    // A stale `.extras`: the older readers' view.
    let mut stale = fs::read(crate::extras::path(&path)).unwrap();
    stale[12] ^= 1;
    fs::write(crate::extras::path(&path), &stale).unwrap();
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(western_adoulin(), entry.gate(), store.clone());
    host.continue_character(&mut entry).unwrap();
    let st = host.state();
    assert_eq!(st.wotg.mission(&st.key_items), wotg::CROSSROADS_OF_TIME);
    assert_eq!(
        st.wotg.quests().status(cw::BONDS_THAT_NEVER_DIE),
        cw::Status::Available
    );
    assert_eq!(st.soa.mission(), soa::THE_CELENNIA_MEMORIAL_LIBRARY);
    assert_eq!(st.soa.later_story(), None);
    drop(host);
    drop(entry);
    let _ = fs::remove_dir_all(&root);
}

/// re855: `RE855_EXTRAS_FIXTURE`: a copy of the save folder (for the
/// v120/v121 upgrade tools' proof).
fn keep_fixture_855(root: &std::path::Path) {
    if let Some(keep) = std::env::var_os("RE855_EXTRAS_FIXTURE") {
        let keep = std::path::PathBuf::from(keep);
        fs::create_dir_all(&keep).unwrap();
        for e in fs::read_dir(root).unwrap() {
            let e = e.unwrap();
            if e.file_type().unwrap().is_file() {
                fs::copy(e.path(), keep.join(e.file_name())).unwrap();
            }
        }
    }
}

/// re855: WotG mission 18 and SoA 2-7-1 current through the host's save:
/// `.missions` and `.coalition` hold what v118/v119 read, `.extras`' story
/// bytes what v120/v121 read (WotG 17, SoA 2-5-2 at status 0) and its
/// later-story entry the rest; Continue gives it all back; the sidecar as
/// v120/v121 rewrite it (no later-story entry) reads as their view; a
/// stale one as the older readers'.
#[test]
fn the_story_past_v121_rides_in_the_later_story_entry() {
    use world_core::{soa, wotg};
    let root = temp_root("re855-story");
    let store = save::SaveStore::new(&root, wn::scene(256).unwrap());
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(western_adoulin(), entry.gate(), store.clone());
    entry
        .enter_with_starting_job("Wayfarer".into(), Appearance::Default, Some(Job::Warrior))
        .unwrap();
    host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
        .unwrap();
    let mut cp = host.checkpoint();
    cp.key_items
        .grant(world_core::key_items::KeyItem::PureWhiteFeather);
    cp.wotg = wotg::Progress::wings_seed(wotg::TRAITOR_IN_THE_MIDST, 0).unwrap();
    cp.soa = soa::Record::coalition_seed(10)
        .unwrap()
        .mission_step_seed(soa::BEHIND_THE_SLUICES)
        .unwrap();
    host.restore(cp).unwrap();
    let held = (host.state().wotg, host.state().soa);
    host.save(&store, camera()).unwrap();
    let path = host.character_save_path().unwrap().to_owned();
    let bytes = fs::read(&path).unwrap();
    let side = crate::coalition_desk::decode(
        &fs::read(crate::coalition_desk::path(&path)).unwrap(),
        &bytes,
    )
    .unwrap();
    let story = side[0].story.unwrap();
    assert_eq!((story[6], story[7]), (wotg::LAST_STORIED, 0));
    assert_eq!(side[0].desk.unwrap()[4], soa::THE_CELENNIA_MEMORIAL_LIBRARY);
    let extras = fs::read(crate::extras::path(&path)).unwrap();
    let kept = crate::extras::decode(&extras, &bytes).unwrap();
    assert_eq!(kept.len(), 2);
    let v = world_core::crystal_war::VALOR_STORY_SIZE;
    assert_eq!(
        kept[0].story.unwrap()[v..],
        [wotg::LAST_EXTRAS, 0, soa::LAST_EXTRAS, 0]
    );
    assert_eq!(kept[1].index, crate::extras::LATER + kept[0].index);
    keep_fixture_855(&root);
    drop(host);
    drop(entry);
    // Continue: all of it back.
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(western_adoulin(), entry.gate(), store.clone());
    host.continue_character(&mut entry).unwrap();
    assert_eq!((host.state().wotg, host.state().soa), held);
    assert!(host
        .state()
        .wotg
        .mission_key_items(&host.state().key_items)
        .contains(&wotg::SHADOW_BUG));
    drop(host);
    drop(entry);
    // The sidecar without its later-story entry (as v120/v121 write it):
    // WotG 17 and SoA 2-5-2 at status 0.
    let entry_len = 3 + crate::extras::STORY_SIZE;
    let mut v2 = extras[..extras.len() - 8 - entry_len].to_vec();
    v2[28..30].copy_from_slice(&1u16.to_le_bytes());
    let check = save::fingerprint(&v2);
    v2.extend_from_slice(&check.to_le_bytes());
    fs::write(crate::extras::path(&path), &v2).unwrap();
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(western_adoulin(), entry.gate(), store.clone());
    host.continue_character(&mut entry).unwrap();
    let st = host.state();
    assert_eq!(st.wotg.mission(&st.key_items), wotg::NORTHLAND_EXPOSURE);
    assert_eq!(
        (st.soa.mission(), st.soa.status()),
        (soa::FOR_WHOM_DO_WE_TOIL, 0)
    );
    drop(host);
    drop(entry);
    // A stale `.extras`: the older readers' view.
    let mut stale = v2;
    stale[12] ^= 1;
    fs::write(crate::extras::path(&path), &stale).unwrap();
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(western_adoulin(), entry.gate(), store.clone());
    host.continue_character(&mut entry).unwrap();
    let st = host.state();
    assert_eq!(st.wotg.mission(&st.key_items), wotg::CROSSROADS_OF_TIME);
    assert_eq!(st.soa.mission(), soa::THE_CELENNIA_MEMORIAL_LIBRARY);
    drop(host);
    drop(entry);
    let _ = fs::remove_dir_all(&root);
}

/// re861: `RE861_EXTRAS_FIXTURE`: a copy of the save folder (for the
/// v121-v123 `ffxi-upgrade-field-spawns` checks).
fn keep_fixture_861(root: &std::path::Path) {
    if let Some(keep) = std::env::var_os("RE861_EXTRAS_FIXTURE") {
        let keep = std::path::PathBuf::from(keep);
        fs::create_dir_all(&keep).unwrap();
        for e in fs::read_dir(root).unwrap() {
            let e = e.unwrap();
            if e.file_type().unwrap().is_file() {
                fs::copy(e.path(), keep.join(e.file_name())).unwrap();
            }
        }
    }
}

/// re861: WotG mission 19 at status 1 and SoA 2-7-3 with its `Timer`
/// through the host's save: `.coalition` keeps no 2-7-3 day (v118-v123
/// would refuse it there), `.extras`' later-story entry holds what
/// v122/v123 read (WotG 18, SoA 2-7-1 at status 0) and its deeper bytes
/// the rest; Continue gives it all back; the entry with its deeper bytes
/// zero (as re855 wrote it, and as v122/v123 apply it) reads as their
/// view.
#[test]
fn the_story_past_v123_rides_in_the_later_story_entrys_deeper_bytes() {
    use world_core::{soa, wotg};
    let root = temp_root("re861-story");
    let store = save::SaveStore::new(&root, wn::scene(256).unwrap());
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(western_adoulin(), entry.gate(), store.clone());
    entry
        .enter_with_starting_job("Wayfarer".into(), Appearance::Default, Some(Job::Warrior))
        .unwrap();
    host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
        .unwrap();
    let mut cp = host.checkpoint();
    cp.key_items
        .grant(world_core::key_items::KeyItem::PureWhiteFeather);
    cp.wotg = wotg::Progress::wings_seed(wotg::BETRAYAL_AT_BEAUCEDINE, 1).unwrap();
    let mut adoulin = soa::Record::coalition_seed(10)
        .unwrap()
        .mission_step_seed(soa::THE_LEAFKIN_MONARCH)
        .unwrap();
    let mut log = Vec::new();
    assert!(adoulin.castle_gate_area(500, &mut log).is_some());
    assert_eq!(adoulin.mission(), soa::YGGDRASIL);
    cp.soa = adoulin;
    host.restore(cp).unwrap();
    let held = (host.state().wotg, host.state().soa);
    host.save(&store, camera()).unwrap();
    let path = host.character_save_path().unwrap().to_owned();
    let bytes = fs::read(&path).unwrap();
    let side = crate::coalition_desk::decode(
        &fs::read(crate::coalition_desk::path(&path)).unwrap(),
        &bytes,
    )
    .unwrap();
    let story = side[0].story.unwrap();
    assert_eq!((story[6], story[7]), (wotg::LAST_STORIED, 0));
    assert_eq!((story[8], story[9]), (0, 0), "no 2-7-3 day in .coalition");
    let extras = fs::read(crate::extras::path(&path)).unwrap();
    let kept = crate::extras::decode(&extras, &bytes).unwrap();
    assert_eq!(kept.len(), 2);
    let v = world_core::crystal_war::VALOR_STORY_SIZE;
    assert_eq!(
        kept[0].story.unwrap()[v..],
        [wotg::LAST_EXTRAS, 0, soa::LAST_EXTRAS, 0]
    );
    assert_eq!(kept[1].index, crate::extras::LATER + kept[0].index);
    let later = kept[1].story.unwrap();
    assert_eq!(
        later[v..],
        [wotg::LAST_LATER, 0, soa::LAST_LATER, 0],
        "what v122/v123 apply"
    );
    let day = 501u16.to_le_bytes();
    assert_eq!(
        later[..crate::extras::DEEPER],
        [
            wotg::BETRAYAL_AT_BEAUCEDINE,
            1,
            soa::YGGDRASIL,
            0,
            0,
            day[0],
            day[1],
            0
        ]
    );
    keep_fixture_861(&root);
    drop(host);
    drop(entry);
    // Continue: all of it back.
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(western_adoulin(), entry.gate(), store.clone());
    host.continue_character(&mut entry).unwrap();
    assert_eq!((host.state().wotg, host.state().soa), held);
    drop(host);
    drop(entry);
    // The entry's deeper bytes zero (re855's format; v122/v123's view):
    // WotG 18 and SoA 2-7-1 at status 0.
    let mut older = extras[..extras.len() - 8].to_vec();
    let at = older.len() - crate::extras::STORY_SIZE;
    older[at..at + crate::extras::DEEPER].fill(0);
    let check = save::fingerprint(&older);
    older.extend_from_slice(&check.to_le_bytes());
    fs::write(crate::extras::path(&path), &older).unwrap();
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(western_adoulin(), entry.gate(), store.clone());
    host.continue_character(&mut entry).unwrap();
    let st = host.state();
    assert_eq!(
        (st.wotg.mission(&st.key_items), st.wotg.status()),
        (wotg::TRAITOR_IN_THE_MIDST, 0)
    );
    assert_eq!(
        (st.soa.mission(), st.soa.status()),
        (soa::BEHIND_THE_SLUICES, 0)
    );
    drop(host);
    drop(entry);
    let _ = fs::remove_dir_all(&root);
}

/// re871: SoA 3-1-2 at status 1 (Ploh's word, the Eternal Flame and the
/// vial) and 3-1-4 with its `Timer` through the host's save: the later-
/// story entry's deeper bytes hold what v124/v125 read (3-1-2 at status
/// 0), the further story entry the rest (its index above every later
/// entry, the bytes past the SoA part zero); Continue gives it back; with
/// the further entry gone (v124/v125's view, or a save they rewrote) the
/// record is 3-1-2 at status 0. With `RE871_EXTRAS_FIXTURE` the save is
/// kept there (the v121-v125 tools' check).
#[test]
fn the_story_past_v125_rides_in_the_further_story_entry() {
    use world_core::soa::{self, chapter_three as c3};
    for (case, stage) in [("re871-curse", 0), ("re871-key", 1)] {
        let root = temp_root(case);
        let store = save::SaveStore::new(&root, wn::scene(256).unwrap());
        let mut entry = CharacterEntry::load(&root);
        let mut host = Host::new(western_adoulin(), entry.gate(), store.clone());
        entry
            .enter_with_starting_job("Wayfarer".into(), Appearance::Default, Some(Job::Warrior))
            .unwrap();
        host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
            .unwrap();
        let mut cp = host.checkpoint();
        let mut adoulin = soa::Record::coalition_seed(10)
            .unwrap()
            .mission_step_seed(soa::A_CURSE_FROM_THE_PAST)
            .unwrap();
        let mut log = Vec::new();
        let mut adoulin_ploh = adoulin;
        assert!(adoulin_ploh.ploh_trishbahk(12, &mut log).is_some());
        adoulin = adoulin_ploh;
        assert!(adoulin.rigobertine(&mut log).is_some());
        assert!(adoulin.frontier_relic(true, &mut log).is_some());
        let want = if stage == 0 {
            [soa::A_CURSE_FROM_THE_PAST, 1, 3, 0, 0]
        } else {
            assert!(adoulin.frontier_relic(false, &mut log).is_some());
            assert!(adoulin.erminold(&mut log).is_some());
            assert!(adoulin.purgation_area(700, &mut log).is_some());
            let d = 701u16.to_le_bytes();
            [c3::THE_KEY, 0, 0, d[0], d[1]]
        };
        assert_eq!(adoulin.further_story(), Some(want));
        cp.soa = adoulin;
        host.restore(cp).unwrap();
        let held = host.state().soa;
        host.save(&store, camera()).unwrap();
        let path = host.character_save_path().unwrap().to_owned();
        let bytes = fs::read(&path).unwrap();
        let extras = fs::read(crate::extras::path(&path)).unwrap();
        let kept = crate::extras::decode(&extras, &bytes).unwrap();
        assert_eq!(kept.len(), 3);
        let v = world_core::crystal_war::VALOR_STORY_SIZE;
        assert_eq!(kept[1].index, crate::extras::LATER + kept[0].index);
        let later = kept[1].story.unwrap();
        assert_eq!(later[v + 2..], [soa::LAST_LATER, 0]);
        assert_eq!(
            later[2..7],
            [soa::LAST_DEEPER, 0, 0, 0, 0],
            "what v124/v125 apply"
        );
        assert_eq!(kept[2].index, crate::extras::FURTHER + kept[0].index);
        let further = kept[2].story.unwrap();
        assert_eq!(further[..5], want);
        assert!(further[5..].iter().all(|b| *b == 0));
        if let Some(keep) = std::env::var_os("RE871_EXTRAS_FIXTURE") {
            let keep = std::path::PathBuf::from(keep).join(case);
            fs::create_dir_all(&keep).unwrap();
            for e in fs::read_dir(&root).unwrap() {
                let e = e.unwrap();
                if e.file_type().unwrap().is_file() {
                    fs::copy(e.path(), keep.join(e.file_name())).unwrap();
                }
            }
        }
        drop(host);
        drop(entry);
        // Continue: all of it back.
        let mut entry = CharacterEntry::load(&root);
        let mut host = Host::new(western_adoulin(), entry.gate(), store.clone());
        host.continue_character(&mut entry).unwrap();
        assert_eq!(host.state().soa, held);
        drop(host);
        drop(entry);
        // Without the further entry (v124/v125's view): 3-1-2 at status 0.
        let mut older = extras[..extras.len() - 8].to_vec();
        older.truncate(older.len() - (3 + crate::extras::STORY_SIZE));
        let n = u16::from_le_bytes([older[28], older[29]]) - 1;
        older[28..30].copy_from_slice(&n.to_le_bytes());
        let check = save::fingerprint(&older);
        older.extend_from_slice(&check.to_le_bytes());
        assert_eq!(crate::extras::decode(&older, &bytes).unwrap().len(), 2);
        fs::write(crate::extras::path(&path), &older).unwrap();
        let mut entry = CharacterEntry::load(&root);
        let mut host = Host::new(western_adoulin(), entry.gate(), store.clone());
        host.continue_character(&mut entry).unwrap();
        let st = host.state();
        assert_eq!(
            (st.soa.mission(), st.soa.status()),
            (soa::A_CURSE_FROM_THE_PAST, 0)
        );
        assert!(st.soa.further_story().is_none());
        drop(host);
        drop(entry);
        let _ = fs::remove_dir_all(&root);
    }
}

/// re907: SoA 3-4-1 after a lost match (`Status` 2) and 3-5-0 with Ploh
/// Trishbahk's 5063 seen through the host's save: the further story entry
/// holds what v127-v133 read (3-4-0 at status 0), the furthest story entry
/// the rest (its index above every further entry, the bytes past the SoA
/// part zero); Continue gives it back; with the furthest entry gone
/// (v127-v133's view, or a save they rewrote) the record is 3-4-0 at
/// status 0. With `RE907_EXTRAS_FIXTURE` the save is kept there (the
/// older tools' check).
#[test]
fn the_story_past_v133_rides_in_the_furthest_story_entry() {
    use world_core::soa::{self, chapter_three as c3, chapter_three_late as late};
    for (case, stage) in [("re907-victor", 0), ("re907-beauty", 1)] {
        let root = temp_root(case);
        let store = save::SaveStore::new(&root, wn::scene(256).unwrap());
        let mut entry = CharacterEntry::load(&root);
        let mut host = Host::new(western_adoulin(), entry.gate(), store.clone());
        entry
            .enter_with_starting_job("Wayfarer".into(), Appearance::Default, Some(Job::Warrior))
            .unwrap();
        host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
            .unwrap();
        let mut cp = host.checkpoint();
        let mut adoulin = soa::Record::coalition_seed(10)
            .unwrap()
            .mission_step_seed(c3::THE_MAN_IN_BLACK)
            .unwrap();
        let mut log = Vec::new();
        adoulin.settle_boom_or_bust(true, 2, &mut log);
        let want = if stage == 0 {
            [late::TO_THE_VICTOR, 2, 0, 0, 0]
        } else {
            assert!(adoulin.settle_boom_or_bust(true, 0, &mut log).won);
            assert!(adoulin.levil_on(9, &mut log).is_some());
            assert!(adoulin
                .arrive_from(soa::CELENNIA_MEMORIAL_LIBRARY, None, 9, &mut log)
                .is_some());
            assert!(adoulin.ploh_trishbahk(12, &mut log).is_some());
            assert!(adoulin.ploh_trishbahk(12, &mut log).is_some());
            [late::BEAUTY_AND_THE_BEAST, 0, 16, 0, 0]
        };
        assert_eq!(adoulin.furthest_story(), Some(want));
        cp.soa = adoulin;
        host.restore(cp).unwrap();
        let held = host.state().soa;
        host.save(&store, camera()).unwrap();
        let path = host.character_save_path().unwrap().to_owned();
        let bytes = fs::read(&path).unwrap();
        let extras = fs::read(crate::extras::path(&path)).unwrap();
        let kept = crate::extras::decode(&extras, &bytes).unwrap();
        assert_eq!(kept.len(), 4);
        assert_eq!(kept[1].index, crate::extras::LATER + kept[0].index);
        assert_eq!(kept[1].story.unwrap()[2..7], [soa::LAST_DEEPER, 0, 0, 0, 0]);
        assert_eq!(kept[2].index, crate::extras::FURTHER + kept[0].index);
        let further = kept[2].story.unwrap();
        assert_eq!(
            further[..5],
            [late::LAST_FURTHER, 0, 0, 0, 0],
            "what v127-v133 apply"
        );
        assert!(further[5..].iter().all(|b| *b == 0));
        assert_eq!(kept[3].index, crate::extras::FURTHEST + kept[0].index);
        let furthest = kept[3].story.unwrap();
        assert_eq!(furthest[..5], want);
        assert!(furthest[5..].iter().all(|b| *b == 0));
        if let Some(keep) = std::env::var_os("RE907_EXTRAS_FIXTURE") {
            let keep = std::path::PathBuf::from(keep).join(case);
            fs::create_dir_all(&keep).unwrap();
            for e in fs::read_dir(&root).unwrap() {
                let e = e.unwrap();
                if e.file_type().unwrap().is_file() {
                    fs::copy(e.path(), keep.join(e.file_name())).unwrap();
                }
            }
        }
        drop(host);
        drop(entry);
        // Continue: all of it back.
        let mut entry = CharacterEntry::load(&root);
        let mut host = Host::new(western_adoulin(), entry.gate(), store.clone());
        host.continue_character(&mut entry).unwrap();
        assert_eq!(host.state().soa, held);
        drop(host);
        drop(entry);
        // Without the furthest entry (v127-v133's view): 3-4-0 at status 0.
        let mut older = extras[..extras.len() - 8].to_vec();
        older.truncate(older.len() - (3 + crate::extras::STORY_SIZE));
        let n = u16::from_le_bytes([older[28], older[29]]) - 1;
        older[28..30].copy_from_slice(&n.to_le_bytes());
        let check = save::fingerprint(&older);
        older.extend_from_slice(&check.to_le_bytes());
        assert_eq!(crate::extras::decode(&older, &bytes).unwrap().len(), 3);
        fs::write(crate::extras::path(&path), &older).unwrap();
        let mut entry = CharacterEntry::load(&root);
        let mut host = Host::new(western_adoulin(), entry.gate(), store.clone());
        host.continue_character(&mut entry).unwrap();
        let st = host.state();
        assert_eq!(
            (st.soa.mission(), st.soa.status()),
            (c3::THE_MAN_IN_BLACK, 0)
        );
        assert!(st.soa.furthest_story().is_none());
        drop(host);
        drop(entry);
        let _ = fs::remove_dir_all(&root);
    }
}

/// re848: a kept Elixir is used from the bag (the medicine intent): it
/// restores LandSandBoat's quarter of maximum HP at once, logs the
/// recovery, and is refused while HP and MP are full; nothing is written
/// into the main file for it (the bag's other Elixirs stay beside it).
#[test]
fn a_kept_elixir_restores_its_share_and_is_refused_at_full() {
    use world_core::authority::{item_use_command, Command, Request};
    let root = temp_root("re848");
    let store = save::SaveStore::new(&root, wn::scene(256).unwrap());
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(western_adoulin(), entry.gate(), store.clone());
    entry
        .enter_with_starting_job("Wayfarer".into(), Appearance::Default, Some(Job::Warrior))
        .unwrap();
    host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
        .unwrap();
    let send = |host: &mut Host, command: Command| {
        let packet = Request {
            sequence: host.next_sequence(),
            command,
        }
        .encode()
        .unwrap();
        host.receive(&packet).unwrap()
    };
    let command = item_use_command(Item::Elixir).unwrap();
    assert_eq!(command, Command::UseMedicine(Item::Elixir));
    let mut cp = host.checkpoint();
    assert!(cp.inventory.add(Item::Elixir, 1));
    assert!(cp.inventory.add(Item::HiElixir, 1));
    host.restore(cp).unwrap();
    // Full HP and MP: refused, nothing spent.
    assert_eq!(
        host.state().kept_use_blocker(Item::Elixir),
        Some("HP and MP are full")
    );
    assert!(!send(&mut host, command));
    assert_eq!(host.state().inventory.count(Item::Elixir), 1);
    let cap = host.state().resource_caps().hp;
    let mut cp = host.checkpoint();
    cp.health.hp = 1;
    host.restore(cp).unwrap();
    assert!(send(&mut host, command));
    let healed = cap / 4;
    assert_eq!(host.state().health.hp, (1 + healed).min(cap));
    assert_eq!(host.state().inventory.count(Item::Elixir), 0);
    assert!(host.state().battle.entries().iter().any(|e| matches!(
        e.kind,
        world_core::battle::Kind::ItemRecovered {
            item: Item::Elixir,
            hp,
            mp: 0
        } if hp == healed.min(cap - 1)
    )));
    // The Hi-Elixir (half) tops it up.
    assert!(send(&mut host, Command::UseMedicine(Item::HiElixir)));
    assert_eq!(host.state().health.hp, (1 + healed + cap / 2).min(cap));
    // Saved with an Elixir and the Fullmetal Bullet kept:
    // the main file holds neither, `.extras` both.
    let mut cp = host.checkpoint();
    assert!(cp.inventory.add(Item::Elixir, 1));
    assert!(cp.inventory.add(Item::FullmetalBullet, 1));
    host.restore(cp).unwrap();
    host.save(&store, camera()).unwrap();
    let path = host.character_save_path().unwrap().to_owned();
    let bytes = fs::read(&path).unwrap();
    let journal = crate::journal::Journal::decode(&bytes).unwrap();
    for s in journal.snapshots() {
        for item in Item::BESIDE {
            assert_eq!(s.inventory.count(item), 0, "{item:?}");
        }
    }
    let kept =
        crate::extras::decode(&fs::read(crate::extras::path(&path)).unwrap(), &bytes).unwrap();
    assert!(kept[0].items.iter().any(|k| k.1 == Item::Elixir));
    assert!(kept[0].items.iter().any(|k| k.1 == Item::FullmetalBullet));
    if let Some(keep) = std::env::var_os("RE848_EXTRAS_FIXTURE") {
        let keep = std::path::PathBuf::from(keep);
        fs::create_dir_all(&keep).unwrap();
        for e in fs::read_dir(&root).unwrap() {
            let e = e.unwrap();
            if e.file_type().unwrap().is_file() {
                fs::copy(e.path(), keep.join(e.file_name())).unwrap();
            }
        }
    }
    drop(host);
    drop(entry);
    let _ = fs::remove_dir_all(&root);
}

fn keep_fixture_870(root: &std::path::Path) {
    if let Some(keep) = std::env::var_os("RE870_EXTRAS_FIXTURE") {
        let keep = std::path::PathBuf::from(keep);
        fs::create_dir_all(&keep).unwrap();
        for e in fs::read_dir(root).unwrap() {
            let e = e.unwrap();
            if e.file_type().unwrap().is_file() {
                fs::copy(e.path(), keep.join(e.file_name())).unwrap();
            }
        }
    }
}

/// re870: WotG mission 21 with its petition's signatures through the
/// host's save: the later-story entry's deeper bytes hold what v124/v125
/// read (Proof of Valor at status 0), the wings entry after it the rest
/// (mission, signatures, petition bits); Continue gives it all back;
/// without the wings entry (as v121-v125 rewrite the sidecar) it reads as
/// their view.
#[test]
fn the_petition_rides_in_the_wings_entry_after_the_later_story() {
    use world_core::wotg;
    let root = temp_root("re870-wings");
    let store = save::SaveStore::new(&root, wn::scene(256).unwrap());
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(western_adoulin(), entry.gate(), store.clone());
    entry
        .enter_with_starting_job("Wayfarer".into(), Appearance::Default, Some(Job::Warrior))
        .unwrap();
    host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
        .unwrap();
    let mut cp = host.checkpoint();
    cp.key_items
        .grant(world_core::key_items::KeyItem::PureWhiteFeather);
    let keys = cp.key_items;
    let mut p = wotg::Progress::wings_seed(wotg::PROOF_OF_VALOR, 0).unwrap();
    for (actor, _, _) in wotg::SIGNERS.iter().take(4) {
        p.petition_knight(&keys, *actor, |_| false).unwrap();
    }
    p.settle(
        &keys,
        wotg::Answer::Signatures { bit: 12, count: 9 },
        true,
        |_| true,
    );
    assert_eq!(p.signatures(), 13);
    cp.wotg = p;
    host.restore(cp).unwrap();
    let held = host.state().wotg;
    host.save(&store, camera()).unwrap();
    let path = host.character_save_path().unwrap().to_owned();
    let bytes = fs::read(&path).unwrap();
    let extras = fs::read(crate::extras::path(&path)).unwrap();
    let kept = crate::extras::decode(&extras, &bytes).unwrap();
    assert_eq!(kept.len(), 3);
    assert_eq!(kept[1].index, crate::extras::LATER + kept[0].index);
    assert_eq!(kept[2].index, crate::extras::WINGS + kept[0].index);
    let later = kept[1].story.unwrap();
    assert_eq!(later[..2], [wotg::LAST_DEEPER, 0], "what v124/v125 apply");
    let wings = kept[2].story.unwrap();
    assert_eq!(wings[..3], [wotg::PROOF_OF_VALOR, 0, 13]);
    assert_eq!(Some(wings), held.wings_story());
    keep_fixture_870(&root);
    drop(host);
    drop(entry);
    // Continue: all of it back.
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(western_adoulin(), entry.gate(), store.clone());
    host.continue_character(&mut entry).unwrap();
    assert_eq!(host.state().wotg, held);
    drop(host);
    drop(entry);
    // Without the wings entry (an older build's rewrite): Proof of Valor
    // at status 0 with no signatures.
    let mut older = extras[..extras.len() - 8].to_vec();
    older.truncate(older.len() - 3 - crate::extras::STORY_SIZE);
    let count = u16::from_le_bytes([older[28], older[29]]) - 1;
    older[28..30].copy_from_slice(&count.to_le_bytes());
    let check = save::fingerprint(&older);
    older.extend_from_slice(&check.to_le_bytes());
    fs::write(crate::extras::path(&path), &older).unwrap();
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(western_adoulin(), entry.gate(), store.clone());
    host.continue_character(&mut entry).unwrap();
    let st = host.state();
    assert_eq!(
        (st.wotg.mission(&st.key_items), st.wotg.signatures()),
        (wotg::PROOF_OF_VALOR, 0)
    );
    drop(host);
    drop(entry);
    let _ = fs::remove_dir_all(&root);
}

/// re870: WotG mission 26 at status 2 with Blood of Heroes accepted (its
/// vial held) through the host's save: the wings entry holds the mission
/// and the two quests' bytes, CWQ1 and `.coalition` neither quest;
/// Continue gives it all back.
#[test]
fn the_heroes_quests_ride_in_the_wings_entry() {
    use world_core::{crystal_war as cw, wotg};
    let root = temp_root("re870-heroes");
    let store = save::SaveStore::new(&root, wn::scene(256).unwrap());
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(western_adoulin(), entry.gate(), store.clone());
    entry
        .enter_with_starting_job("Wayfarer".into(), Appearance::Default, Some(Job::Warrior))
        .unwrap();
    host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
        .unwrap();
    let mut cp = host.checkpoint();
    cp.key_items
        .grant(world_core::key_items::KeyItem::PureWhiteFeather);
    let mut p = wotg::Progress::wings_seed(wotg::FATE_IN_HAZE, 2).unwrap();
    let mut log = p.quests().valor_seed(cw::BONDS_THAT_NEVER_DIE, 9).unwrap();
    log.begin(cw::SONGBIRDS_IN_A_SNOWSTORM);
    log.complete(cw::SONGBIRDS_IN_A_SNOWSTORM);
    let held = cw::Held {
        mission_twenty_five_done: true,
        ..cw::Held::default()
    };
    for actor in [
        cw::Actor::AnimalSpoor,
        cw::Actor::WheelRut,
        cw::Actor::AnimalSpoor,
    ] {
        cw::talk_with(actor, &mut log, held).unwrap();
    }
    assert_eq!(log.heroes_keys().last(), Some(&cw::PRISM_POWDER));
    *p.quests_mut() = log;
    cp.wotg = p;
    host.restore(cp).unwrap();
    let held = host.state().wotg;
    host.save(&store, camera()).unwrap();
    let path = host.character_save_path().unwrap().to_owned();
    let bytes = fs::read(&path).unwrap();
    let extras = fs::read(crate::extras::path(&path)).unwrap();
    let kept = crate::extras::decode(&extras, &bytes).unwrap();
    let wings = kept
        .iter()
        .find(|k| k.index >= crate::extras::WINGS)
        .unwrap()
        .story
        .unwrap();
    assert_eq!(wings[..2], [wotg::FATE_IN_HAZE, 2]);
    assert_eq!(wings[10..], held.quests().heroes_story());
    assert_eq!(wings[10] & 3, 2, "Songbirds complete");
    assert_eq!(wings[11] & 3, 1, "Blood of Heroes accepted");
    keep_fixture_870_as(&root, "RE870_EXTRAS_FIXTURE_HEROES");
    drop(host);
    drop(entry);
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(western_adoulin(), entry.gate(), store.clone());
    host.continue_character(&mut entry).unwrap();
    assert_eq!(host.state().wotg, held);
    drop(host);
    drop(entry);
    let _ = fs::remove_dir_all(&root);
}

fn keep_fixture_870_as(root: &std::path::Path, var: &str) {
    if let Some(keep) = std::env::var_os(var) {
        let keep = std::path::PathBuf::from(keep);
        fs::create_dir_all(&keep).unwrap();
        for e in fs::read_dir(root).unwrap() {
            let e = e.unwrap();
            if e.file_type().unwrap().is_file() {
                fs::copy(e.path(), keep.join(e.file_name())).unwrap();
            }
        }
    }
}

/// re871 (after re870): a record holding both the WotG wings entry (Proof
/// of Valor with signatures) and the SoA further story entry (3-1-4 with
/// its `Timer`): the entries keep their own index ranges in order (own,
/// later-story, `WINGS` +, `FURTHER` +), Continue gives both back, and
/// with both removed (v124/v125's rewrite) the record is their view. With
/// `RE871_EXTRAS_FIXTURE` the save is kept there as `re871-both` (the
/// v121-v125 tools' check).
#[test]
fn the_wings_and_further_story_entries_ride_together() {
    use world_core::{soa, wotg};
    let root = temp_root("re871-both");
    let store = save::SaveStore::new(&root, wn::scene(256).unwrap());
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(western_adoulin(), entry.gate(), store.clone());
    entry
        .enter_with_starting_job("Wayfarer".into(), Appearance::Default, Some(Job::Warrior))
        .unwrap();
    host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
        .unwrap();
    let mut cp = host.checkpoint();
    cp.key_items
        .grant(world_core::key_items::KeyItem::PureWhiteFeather);
    let keys = cp.key_items;
    let mut p = wotg::Progress::wings_seed(wotg::PROOF_OF_VALOR, 0).unwrap();
    for (actor, _, _) in wotg::SIGNERS.iter().take(4) {
        p.petition_knight(&keys, *actor, |_| false).unwrap();
    }
    cp.wotg = p;
    let mut adoulin = soa::Record::coalition_seed(10)
        .unwrap()
        .mission_step_seed(soa::A_CURSE_FROM_THE_PAST)
        .unwrap()
        .mission_status_seed(2)
        .unwrap();
    let mut log = Vec::new();
    assert!(adoulin.erminold(&mut log).is_some());
    assert!(adoulin.purgation_area(700, &mut log).is_some());
    cp.soa = adoulin;
    host.restore(cp).unwrap();
    let held = (host.state().wotg, host.state().soa);
    assert!(held.0.wings_story().is_some());
    host.save(&store, camera()).unwrap();
    let path = host.character_save_path().unwrap().to_owned();
    let bytes = fs::read(&path).unwrap();
    let extras = fs::read(crate::extras::path(&path)).unwrap();
    let kept = crate::extras::decode(&extras, &bytes).unwrap();
    assert_eq!(kept.len(), 4);
    let own = kept[0].index;
    assert_eq!(
        kept.iter().map(|k| k.index).collect::<Vec<_>>(),
        [
            own,
            crate::extras::LATER + own,
            crate::extras::WINGS + own,
            crate::extras::FURTHER + own
        ]
    );
    let later = kept[1].story.unwrap();
    assert_eq!(later[..2], [wotg::LAST_DEEPER, 0]);
    assert_eq!(later[2..7], [soa::LAST_DEEPER, 0, 0, 0, 0]);
    assert_eq!(Some(kept[2].story.unwrap()), held.0.wings_story());
    let d = 701u16.to_le_bytes();
    assert_eq!(
        kept[3].story.unwrap()[..5],
        [soa::chapter_three::THE_KEY, 0, 0, d[0], d[1]]
    );
    if let Some(keep) = std::env::var_os("RE871_EXTRAS_FIXTURE") {
        let keep = std::path::PathBuf::from(keep).join("re871-both");
        fs::create_dir_all(&keep).unwrap();
        for e in fs::read_dir(&root).unwrap() {
            let e = e.unwrap();
            if e.file_type().unwrap().is_file() {
                fs::copy(e.path(), keep.join(e.file_name())).unwrap();
            }
        }
    }
    drop(host);
    drop(entry);
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(western_adoulin(), entry.gate(), store.clone());
    host.continue_character(&mut entry).unwrap();
    assert_eq!((host.state().wotg, host.state().soa), held);
    drop(host);
    drop(entry);
    // Both entries past the later-story one removed (v124/v125's view).
    let mut older = extras[..extras.len() - 8].to_vec();
    older.truncate(older.len() - 2 * (3 + crate::extras::STORY_SIZE));
    let count = u16::from_le_bytes([older[28], older[29]]) - 2;
    older[28..30].copy_from_slice(&count.to_le_bytes());
    let check = save::fingerprint(&older);
    older.extend_from_slice(&check.to_le_bytes());
    fs::write(crate::extras::path(&path), &older).unwrap();
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(western_adoulin(), entry.gate(), store.clone());
    host.continue_character(&mut entry).unwrap();
    let st = host.state();
    assert_eq!(st.wotg.mission(&st.key_items), wotg::PROOF_OF_VALOR);
    assert_eq!(
        (st.soa.mission(), st.soa.status()),
        (soa::A_CURSE_FROM_THE_PAST, 0)
    );
    drop(host);
    drop(entry);
    let _ = fs::remove_dir_all(&root);
}

/// re906: a character on the Bastok route (Honor Under Fire in its
/// Everbloom Hollow battle, the Flare Grenade spent) at WotG mission 32,
/// status 3, with Beans Ahoy under way: the nation entry follows every
/// other entry (`NATION` + the record's index); the wings entry holds
/// Prelude to a Storm at status 0 and CWQ1 none of the route's quests but
/// Fire in the Hole's completion (what v127-v132 read); Continue gives the
/// whole progress back; without the nation entry the record is the older
/// builds' view. With `RE906_EXTRAS_FIXTURE` the save is kept there (the
/// v124-v132 tools' check).
#[test]
fn the_nation_entry_rides_after_every_other_entry() {
    use world_core::{crystal_war as cw, wotg};
    let root = temp_root("re906-nation");
    let store = save::SaveStore::new(&root, wn::scene(256).unwrap());
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(western_adoulin(), entry.gate(), store.clone());
    entry
        .enter_with_starting_job("Wayfarer".into(), Appearance::Default, Some(Job::Warrior))
        .unwrap();
    host.begin_campaign_character(&entry, Some(Campaign::Bastok))
        .unwrap();
    let mut cp = host.checkpoint();
    cp.key_items
        .grant(world_core::key_items::KeyItem::PureWhiteFeather);
    let p = bastok_route_progress();
    let log = p.quests();
    cp.wotg = p;
    host.restore(cp).unwrap();
    let held = host.state().wotg;
    assert_eq!(held.quests(), log);
    host.save(&store, camera()).unwrap();
    let path = host.character_save_path().unwrap().to_owned();
    let bytes = fs::read(&path).unwrap();
    let extras = fs::read(crate::extras::path(&path)).unwrap();
    let kept = crate::extras::decode(&extras, &bytes).unwrap();
    let last = kept.last().unwrap();
    assert!(last.index >= crate::extras::NATION, "{kept:?}");
    let nation = last.story.unwrap();
    assert_eq!(nation[..4], [wotg::STORMS_CRESCENDO, 3, 0, 0]);
    let wings = kept
        .iter()
        .find(|k| (crate::extras::WINGS..crate::extras::FURTHER).contains(&k.index))
        .unwrap()
        .story
        .unwrap();
    assert_eq!(wings[..2], [wotg::PRELUDE_TO_A_STORM, 0]);
    // Indices increase; every index past the record's own range is its
    // own range's (what the earlier readers check).
    assert!(kept.windows(2).all(|w| w[0].index < w[1].index));
    keep_fixture_870_as(&root, "RE906_EXTRAS_FIXTURE");
    // The older builds' view: the sidecar without the nation entry.
    let older = crate::extras::encode_without_nation(&bytes, &extras).unwrap();
    fs::write(crate::extras::path(&path), &older).unwrap();
    drop(host);
    drop(entry);
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(western_adoulin(), entry.gate(), store.clone());
    host.continue_character(&mut entry).unwrap();
    let view = host.state().wotg;
    let keys = host.state().key_items;
    assert_eq!(view.mission(&keys), wotg::PRELUDE_TO_A_STORM);
    assert!(view.quests().completed(cw::FIRE_IN_THE_HOLE));
    assert!(view.quests().completed(cw::LIGHT_IN_THE_DARKNESS));
    assert!(!view.quests().nation_used());
    drop(host);
    drop(entry);
    // With it, Continue gives everything back.
    fs::write(crate::extras::path(&path), &extras).unwrap();
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(western_adoulin(), entry.gate(), store.clone());
    host.continue_character(&mut entry).unwrap();
    assert_eq!(host.state().wotg, held);
    drop(host);
    drop(entry);
    let _ = fs::remove_dir_all(&root);
}

/// re906: WotG mission 32 at status 3 with the Bastok route in Honor Under
/// Fire's battle (the Flare Grenade spent) and Beans Ahoy accepted.
fn bastok_route_progress() -> world_core::wotg::Progress {
    use world_core::{crystal_war as cw, wotg};
    let mut p = wotg::Progress::wings_seed(wotg::STORMS_CRESCENDO, 3).unwrap();
    let mut log = p.quests();
    for q in [
        cw::THE_FIGHTING_FOURTH,
        cw::BETTER_PART_OF_VALOR,
        cw::FIRES_OF_DISCONTENT,
        cw::LIGHT_IN_THE_DARKNESS,
    ] {
        log.begin(q);
        log.complete(q);
    }
    let held = cw::Held {
        day: 7,
        nation: cw::NationHeld {
            mission: wotg::STORMS_CRESCENDO,
            mission_two_done: true,
            mess_tin: true,
            mushpot: true,
            twinkle_powder: true,
            ..cw::NationHeld::default()
        },
        ..cw::Held::default()
    };
    use cw::Actor::*;
    let gt = |log: &mut cw::Log| cw::talk_with(GentleTiger, log, held).unwrap();
    gt(&mut log);
    cw::talk_with(Engelhart, &mut log, held).unwrap();
    cw::talk_with(Sarcophagus, &mut log, held).unwrap();
    gt(&mut log);
    cw::talk_with(Blatherix, &mut log, held).unwrap();
    log.validate().unwrap();
    cw::arrive_in(&mut log, Some(88), 87, wotg::STORMS_CRESCENDO, 9).unwrap();
    for a in [GentleTiger, Monument, GraubergMarker] {
        cw::talk_with(a, &mut log, held).unwrap();
    }
    assert!(log.completed(cw::STORM_ON_THE_HORIZON));
    // Fire in the Hole is the seed's (CWQ1 holds it): Quelling is next.
    cw::arrive_in(&mut log, Some(88), 87, wotg::STORMS_CRESCENDO, 9).unwrap();
    for a in [
        GentleTiger,
        Paul,
        Biggorf,
        Wilhelmina,
        GentleTiger,
        Blatherix,
        Blatherix,
        GentleTiger,
        VunkerlQuestMarker,
        Blatherix,
        GentleTiger,
        VunkerlQuestMarker,
        BeastmanEnsign,
        GentleTiger,
        BeastmanEnsign,
    ] {
        cw::talk_with(a, &mut log, held).unwrap();
    }
    assert!(log.completed(cw::QUELLING_THE_STORM));
    assert!(log.enter_nation_instance(cw::HONOR_UNDER_FIRE));
    cw::talk_with(Thierride, &mut log, held).unwrap();
    log.validate().unwrap();
    *p.quests_mut() = log;
    p
}

/// re906 after the merge with re907: a record past SoA 3-4-0 (3-4-1 after
/// a lost match) and past Prelude to a Storm with Bastok-route progress
/// holds both new entries: re907's furthest story entry at `FURTHEST`
/// (0xC000) + index, then re906's nation entry at `NATION` (0xD000) +
/// index, last. Continue gives both back; without the nation entry the
/// record is re907's view (SoA intact, WotG 31 at status 0, no route);
/// without both, v127-v133's (SoA 3-4-0 at status 0 too). With
/// `RE906_BOTH_FIXTURE` the save is kept there (the older tools' check).
#[test]
fn the_furthest_story_and_nation_entries_ride_together() {
    use world_core::{
        soa::{self, chapter_three as c3, chapter_three_late as late},
        wotg,
    };
    let root = temp_root("re906-both");
    let store = save::SaveStore::new(&root, wn::scene(256).unwrap());
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(western_adoulin(), entry.gate(), store.clone());
    entry
        .enter_with_starting_job("Wayfarer".into(), Appearance::Default, Some(Job::Warrior))
        .unwrap();
    host.begin_campaign_character(&entry, Some(Campaign::Bastok))
        .unwrap();
    let mut cp = host.checkpoint();
    cp.key_items
        .grant(world_core::key_items::KeyItem::PureWhiteFeather);
    let mut adoulin = soa::Record::coalition_seed(10)
        .unwrap()
        .mission_step_seed(c3::THE_MAN_IN_BLACK)
        .unwrap();
    let mut lines = Vec::new();
    adoulin.settle_boom_or_bust(true, 2, &mut lines);
    assert_eq!(
        adoulin.furthest_story(),
        Some([late::TO_THE_VICTOR, 2, 0, 0, 0])
    );
    cp.soa = adoulin;
    cp.wotg = bastok_route_progress();
    host.restore(cp).unwrap();
    let (soa_held, wotg_held) = (host.state().soa, host.state().wotg);
    host.save(&store, camera()).unwrap();
    let path = host.character_save_path().unwrap().to_owned();
    let bytes = fs::read(&path).unwrap();
    let extras = fs::read(crate::extras::path(&path)).unwrap();
    let kept = crate::extras::decode(&extras, &bytes).unwrap();
    let r = kept[0].index;
    let idx: Vec<usize> = kept.iter().map(|k| k.index).collect();
    assert_eq!(
        idx,
        [
            r,
            crate::extras::LATER + r,
            crate::extras::WINGS + r,
            crate::extras::FURTHER + r,
            crate::extras::FURTHEST + r,
            crate::extras::NATION + r,
        ]
    );
    assert_eq!(crate::extras::NATION, 0xd000);
    assert_eq!(kept[2].story.unwrap()[..2], [wotg::PRELUDE_TO_A_STORM, 0]);
    assert_eq!(
        kept[3].story.unwrap()[..5],
        [late::LAST_FURTHER, 0, 0, 0, 0]
    );
    assert_eq!(
        kept[4].story.unwrap()[..5],
        [late::TO_THE_VICTOR, 2, 0, 0, 0]
    );
    assert_eq!(
        kept[5].story.unwrap()[..4],
        [wotg::STORMS_CRESCENDO, 3, 0, 0]
    );
    keep_fixture_870_as(&root, "RE906_BOTH_FIXTURE");
    drop(host);
    drop(entry);
    let reload = |sidecar: &[u8]| {
        fs::write(crate::extras::path(&path), sidecar).unwrap();
        let mut entry = CharacterEntry::load(&root);
        let mut host = Host::new(western_adoulin(), entry.gate(), store.clone());
        host.continue_character(&mut entry).unwrap();
        (host.state().soa, host.state().wotg, host.state().key_items)
    };
    // Continue: both back.
    let (s, w, _) = reload(&extras);
    assert_eq!((s, w), (soa_held, wotg_held));
    // Without the nation entry (re907's view): SoA intact, WotG 31.
    let no_nation = crate::extras::encode_without_nation(&bytes, &extras).unwrap();
    let (s, w, keys) = reload(&no_nation);
    assert_eq!(s, soa_held);
    assert_eq!(
        (w.mission(&keys), w.status()),
        (wotg::PRELUDE_TO_A_STORM, 0)
    );
    assert!(!w.quests().nation_used());
    // Without both (v127-v133's view): SoA 3-4-0 at status 0 as well.
    let mut older = no_nation[..no_nation.len() - 8].to_vec();
    older.truncate(older.len() - (3 + crate::extras::STORY_SIZE));
    let n = u16::from_le_bytes([older[28], older[29]]) - 1;
    older[28..30].copy_from_slice(&n.to_le_bytes());
    let check = save::fingerprint(&older);
    older.extend_from_slice(&check.to_le_bytes());
    let (s, w, keys) = reload(&older);
    assert_eq!((s.mission(), s.status()), (c3::THE_MAN_IN_BLACK, 0));
    assert_eq!(w.mission(&keys), wotg::PRELUDE_TO_A_STORM);
    let _ = fs::remove_dir_all(&root);
}

/// A record past Seekers of Adoulin 3-6-3's battle and on WotG mission 37
/// inside its battle holds the dusk entry, last (`DUSK` + the record's
/// index): the nation entry holds Darkness Descends at status 0 and the
/// furthest story entry 3-6-3 at status 0 (what the builds before it
/// read). Continue gives both back; without the dusk entry the record is
/// those builds' view.
#[test]
fn the_dusk_entry_rides_after_the_nation_entry() {
    use world_core::{
        soa::{self, chapter_three_late as late},
        wotg,
    };
    let root = temp_root("dusk-entry");
    let store = save::SaveStore::new(&root, wn::scene(256).unwrap());
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(western_adoulin(), entry.gate(), store.clone());
    entry
        .enter_with_starting_job("Wayfarer".into(), Appearance::Default, Some(Job::Warrior))
        .unwrap();
    host.begin_campaign_character(&entry, Some(Campaign::Bastok))
        .unwrap();
    let mut cp = host.checkpoint();
    cp.key_items
        .grant(world_core::key_items::KeyItem::PureWhiteFeather);
    let keys = cp.key_items;
    let mut adoulin = soa::Record::coalition_seed(10)
        .unwrap()
        .mission_step_seed(late::STONEWALLED)
        .unwrap();
    assert_eq!(adoulin.dusk_story(), None);
    assert!(adoulin.stonewall_battle_won());
    assert_eq!(
        adoulin.dusk_story(),
        Some([late::STONEWALLED, late::STONEWALL_WON, 0, 0, 0])
    );
    let mut wings = wotg::Progress::wings_seed(wotg::DARKNESS_DESCENDS, 1).unwrap();
    assert!(wings.throne_door(&keys).is_some());
    let door = wings.dusk_story().unwrap();
    assert_eq!(door[..2], [wotg::DARKNESS_DESCENDS, 1]);
    cp.soa = adoulin;
    cp.wotg = wings;
    host.restore(cp).unwrap();
    let (soa_held, wotg_held) = (host.state().soa, host.state().wotg);
    assert_eq!((soa_held, wotg_held), (adoulin, wings));
    host.save(&store, camera()).unwrap();
    let path = host.character_save_path().unwrap().to_owned();
    let bytes = fs::read(&path).unwrap();
    let extras = fs::read(crate::extras::path(&path)).unwrap();
    let kept = crate::extras::decode(&extras, &bytes).unwrap();
    assert!(kept.windows(2).all(|w| w[0].index < w[1].index));
    let r = kept[0].index;
    let last = kept.last().unwrap();
    assert_eq!(last.index, crate::extras::DUSK + r);
    assert_eq!(crate::extras::DUSK, 0xe000);
    let d = last.story.unwrap();
    assert_eq!(d[..4], door);
    assert_eq!(d[4..9], [late::STONEWALLED, late::STONEWALL_WON, 0, 0, 0]);
    assert!(d[9..].iter().all(|b| *b == 0));
    let story = |base: usize| {
        kept.iter()
            .find(|k| k.index == base + r)
            .unwrap()
            .story
            .unwrap()
    };
    assert_eq!(
        story(crate::extras::NATION)[..4],
        [wotg::DARKNESS_DESCENDS, 0, 0, 0]
    );
    assert_eq!(
        story(crate::extras::FURTHEST)[..5],
        [late::STONEWALLED, 0, 0, 0, 0]
    );
    drop(host);
    drop(entry);
    let reload = |sidecar: &[u8]| {
        fs::write(crate::extras::path(&path), sidecar).unwrap();
        let mut entry = CharacterEntry::load(&root);
        let mut host = Host::new(western_adoulin(), entry.gate(), store.clone());
        host.continue_character(&mut entry).unwrap();
        (host.state().soa, host.state().wotg, host.state().key_items)
    };
    // Continue: both back.
    let (s, w, _) = reload(&extras);
    assert_eq!((s, w), (soa_held, wotg_held));
    // Without the dusk entry (the earlier builds' view): 3-6-3 and
    // Darkness Descends at status 0.
    let mut older = extras[..extras.len() - 8].to_vec();
    older.truncate(older.len() - (3 + crate::extras::STORY_SIZE));
    let n = u16::from_le_bytes([older[28], older[29]]) - 1;
    older[28..30].copy_from_slice(&n.to_le_bytes());
    let check = save::fingerprint(&older);
    older.extend_from_slice(&check.to_le_bytes());
    let (s, w, keys) = reload(&older);
    assert_eq!((s.mission(), s.status()), (late::STONEWALLED, 0));
    assert_eq!((w.mission(&keys), w.status()), (wotg::DARKNESS_DESCENDS, 0));
    assert!(!w.darkness_battle_entered(&keys));
    let _ = fs::remove_dir_all(&root);
}

/// A record on Seekers of Adoulin 4-1-5 (A Day in the Life of a Pioneer)
/// with its must-zone and `Timer` day rides in the dusk entry (the day in
/// its last two bytes); the furthest story entry holds 3-6-3 at status 0.
/// Continue gives it back; without the dusk entry the record is the
/// earlier builds' view.
#[test]
fn the_dusk_entry_carries_a_mission_timer() {
    use world_core::soa::{self, chapter_four as four, chapter_three_late as late};
    let root = temp_root("dusk-timer");
    let store = save::SaveStore::new(&root, wn::scene(256).unwrap());
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(western_adoulin(), entry.gate(), store.clone());
    entry
        .enter_with_starting_job("Wayfarer".into(), Appearance::Default, Some(Job::Warrior))
        .unwrap();
    host.begin_campaign_character(&entry, Some(Campaign::Bastok))
        .unwrap();
    let mut cp = host.checkpoint();
    let mut adoulin = soa::Record::coalition_seed(10)
        .unwrap()
        .mission_step_seed(four::MINISTERIAL_WHISPERS)
        .unwrap();
    let mut log = Vec::new();
    assert_eq!(
        adoulin.levil_on(700, &mut log).unwrap().event,
        four::LEVIL_WHISPERS
    );
    assert_eq!(
        adoulin.dusk_story(),
        Some([
            four::A_DAY_IN_THE_LIFE_OF_A_PIONEER,
            four::MUST_ZONE,
            0,
            189,
            2
        ])
    );
    cp.soa = adoulin;
    host.restore(cp).unwrap();
    let held = host.state().soa;
    assert_eq!(held, adoulin);
    host.save(&store, camera()).unwrap();
    let path = host.character_save_path().unwrap().to_owned();
    let bytes = fs::read(&path).unwrap();
    let extras = fs::read(crate::extras::path(&path)).unwrap();
    let kept = crate::extras::decode(&extras, &bytes).unwrap();
    let r = kept[0].index;
    let last = kept.last().unwrap();
    assert_eq!(last.index, crate::extras::DUSK + r);
    let d = last.story.unwrap();
    assert!(d[..4].iter().all(|b| *b == 0));
    assert_eq!(
        d[4..9],
        [
            four::A_DAY_IN_THE_LIFE_OF_A_PIONEER,
            four::MUST_ZONE,
            0,
            189,
            2
        ]
    );
    let furthest = kept
        .iter()
        .find(|k| k.index == crate::extras::FURTHEST + r)
        .unwrap()
        .story
        .unwrap();
    assert_eq!(furthest[..5], [late::STONEWALLED, 0, 0, 0, 0]);
    drop(host);
    drop(entry);
    let reload = |sidecar: &[u8]| {
        fs::write(crate::extras::path(&path), sidecar).unwrap();
        let mut entry = CharacterEntry::load(&root);
        let mut host = Host::new(western_adoulin(), entry.gate(), store.clone());
        host.continue_character(&mut entry).unwrap();
        host.state().soa
    };
    assert_eq!(reload(&extras), held);
    // Without the dusk entry: 3-6-3 at status 0.
    let mut older = extras[..extras.len() - 8].to_vec();
    older.truncate(older.len() - (3 + crate::extras::STORY_SIZE));
    let n = u16::from_le_bytes([older[28], older[29]]) - 1;
    older[28..30].copy_from_slice(&n.to_le_bytes());
    let check = save::fingerprint(&older);
    older.extend_from_slice(&check.to_le_bytes());
    let s = reload(&older);
    assert_eq!((s.mission(), s.status()), (late::STONEWALLED, 0));
    let _ = fs::remove_dir_all(&root);
}

/// A save made in an area before its field spawns were added (field spawn
/// revision 18: here The Sanctuary of Zi'Tah, spawn-only before) is refused
/// by the grown area as it is; the journal's field spawn upgrade (which the
/// viewer runs at start-up, `viewer::field_growth`) grows the record, and
/// Continue then enters the grown area with the character as it was. A
/// second upgrade changes nothing.
#[test]
fn a_save_made_before_an_areas_field_spawns_continues_in_the_grown_area() {
    grown_record_continues(121, 0, "field18-continue");
}

/// Field spawn revision 20 grows areas revision 18 had already populated
/// (here Wajaom Woodlands, its Trolls and Qutrubs): a save made there at
/// revision 19 holds the area without the revision 20 rows
/// (`field_spawns::upto`), and the same upgrade grows it.
#[test]
fn a_save_made_at_revision_nineteen_continues_in_the_area_revision_twenty_grew() {
    grown_record_continues(51, 19, "field20-continue");
}

/// Field spawn revision 21 gives The Shrine of Ru'Avitau its first field
/// monsters: a save made there at revision 20 holds the area without them
/// (`field_spawns::upto`, here `base`), and the same upgrade grows it.
#[test]
fn a_save_made_at_revision_twenty_continues_in_the_sky_revision_twenty_one_filled() {
    let empty = world_core::field_spawns::zone_spawns(178).all(|s| s.revision >= 21);
    assert!(empty);
    grown_record_continues(178, 20, "field21-continue");
}

/// Field spawn revision 22 gives Ru'Aun Gardens Despot and its sixteen
/// placeholder Groundskeepers: a save made there at revision 21 holds the
/// area without them (`field_spawns::upto`), and the same upgrade grows it.
#[test]
fn a_save_made_at_revision_twenty_one_continues_in_ruaun_gardens_with_despot() {
    let added = world_core::field_spawns::zone_spawns(130)
        .filter(|s| s.revision == 22)
        .count();
    assert_eq!(added, 17);
    grown_record_continues(130, 21, "field22-continue");
}

/// Field spawn revision 23 gives Al'Taieu its first field monsters: a save
/// made there at revision 22 holds the area without them, and the same
/// upgrade grows it.
#[test]
fn a_save_made_at_revision_twenty_two_continues_in_the_sea_revision_twenty_three_filled() {
    let empty = world_core::field_spawns::zone_spawns(33).all(|s| s.revision >= 23);
    assert!(empty);
    grown_record_continues(33, 22, "field23-continue");
}

/// Field spawn revision 25 grows the Sea's three areas and the Sky's two
/// palaces again (the Phuabo, Hpemde, Yovra, Euvhi, Zdei, Detectors,
/// Defenders and Mother Globe): saves made there at revision 24 are grown
/// by the same upgrade.
#[test]
fn a_save_made_at_revision_twenty_four_continues_in_the_areas_revision_twenty_five_grew() {
    for zone in [33u16, 34, 35, 177, 178] {
        let grew = world_core::field_spawns::zone_spawns(zone).any(|s| s.revision == 25);
        assert!(grew, "{zone}");
        grown_record_continues(zone, 24, &format!("field25-continue-{zone}"));
    }
}

/// Field spawn revision 26 grows six Abyssea areas (the species whose
/// drops call the ???' notorious monsters): saves made there at revision 25
/// are grown by the same upgrade.
#[test]
fn a_save_made_at_revision_twenty_five_continues_in_the_abyssea_areas_revision_twenty_six_grew() {
    for zone in [15u16, 45, 132, 215, 218, 254] {
        let grew = world_core::field_spawns::zone_spawns(zone).any(|s| s.revision == 26);
        assert!(grew, "{zone}");
        grown_record_continues(zone, 25, &format!("field26-continue-{zone}"));
    }
}

/// Field spawn revision 27 gives the level-99 areas Escha - Zi'Tah, Escha -
/// Ru'Aun and Reisenjima their first field monsters: saves made there at
/// revision 26 hold the areas without them, and the same upgrade grows them.
#[test]
fn a_save_made_at_revision_twenty_six_continues_in_the_level99_areas_revision_twenty_seven_filled()
{
    for zone in [288u16, 289, 291] {
        let empty = world_core::field_spawns::zone_spawns(zone).all(|s| s.revision == 27);
        assert!(empty, "{zone}");
        grown_record_continues(zone, 26, &format!("field27-continue-{zone}"));
    }
}

/// Field spawn revision 28 grows Al'Taieu, The Garden of Ru'Hmet and The
/// Shrine of Ru'Avitau by the spawns the old bound left out: saves made
/// there at revision 27 are grown by the same upgrade. Al'Taieu's and the
/// Garden's grown populations pass AXT1's 384 rows, so their grown records
/// are save167s (AXT2) in a journal149.
#[test]
fn a_save_made_at_revision_twenty_seven_continues_in_the_areas_revision_twenty_eight_grew() {
    for zone in [33u16, 35, 178] {
        let grew = world_core::field_spawns::zone_spawns(zone).any(|s| s.revision == 28);
        assert!(grew, "{zone}");
        grown_record_continues(zone, 27, &format!("field28-continue-{zone}"));
    }
}

/// Save a character in `zone` as field spawn revision `saved_at` left it,
/// grow the record by the journal's field spawn upgrade and continue in the
/// area every revision fills.
fn grown_record_continues(zone: u16, saved_at: u8, label: &str) {
    let scene = wn::scene(zone).unwrap();
    let entry = Vec3::new(0., -500., 0.);
    let binding = Binding {
        scene,
        area_ordinal: zone,
        entity_slot: 6720 + u32::from(zone),
        entity_source: 91,
        area_source: 97,
    };
    let empty = Definition::new_with_spawn(binding, vec![], entry).unwrap();
    let after = world_core::field_spawns::extend(&empty).unwrap().unwrap();
    assert!(after.actors().len() > 150);
    let before = world_core::field_spawns::upto(&after, saved_at).unwrap();
    assert!(before.actors().len() < after.actors().len());
    let pad = |c: Vec3, r: f32| {
        [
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
        ]
    };
    let floor = || {
        let mut t = Vec::new();
        t.extend(pad(entry, 20.));
        for a in after.actors() {
            t.extend(pad(a.home, 1.));
        }
        CollisionWorld::new(t)
    };
    let area = |d: &Definition| {
        Authority::new_area(floor(), Vec2::ZERO, scene, Arc::new(d.clone())).unwrap()
    };
    let root = temp_root(label);
    let store = save::SaveStore::new(&root, scene);
    let mut character = CharacterEntry::load(&root);
    let mut host = Host::new(area(&before), character.gate(), store.clone());
    character
        .enter_with_starting_job("Wayfarer".into(), Appearance::Default, Some(Job::Warrior))
        .unwrap();
    host.begin_campaign_character(&character, Some(Campaign::SanDoria))
        .unwrap();
    let held = host.state().career;
    host.save(&store, camera()).unwrap();
    drop(host);
    drop(character);
    // As it is, the grown area refuses the record.
    let mut character = CharacterEntry::load(&root);
    let mut host = Host::new(area(&after), character.gate(), store.clone());
    assert!(host.continue_character(&mut character).is_err());
    drop(host);
    let profile = character.view().profiles[0].clone();
    drop(character);
    // The upgrade: the record is exactly the area without its field spawns
    // (or without those of the revisions after the one it was saved at).
    if saved_at == 0 {
        assert_eq!(world_core::field_spawns::base(&after).unwrap(), before);
    }
    assert_eq!(
        world_core::field_spawns::extend(&before).unwrap(),
        Some(after.clone())
    );
    let collision = floor().for_scene(scene);
    let change = crate::population_migration::Change {
        expansion: Some(crate::population_migration::Expansion::FieldSpawns),
        before: &before,
        after: &after,
        collision: &collision,
        objective: None,
        loot: None,
        shop: None,
    };
    let journals = crate::journal::Store::new(&root, &profile).unwrap();
    let saved = journals.load().unwrap().unwrap();
    assert_eq!(saved.population_identity(scene), Some(before.identity()));
    assert!(journals
        .upgrade_field_spawns(saved.revision(), std::slice::from_ref(&change))
        .unwrap());
    let grown = journals.load().unwrap().unwrap();
    assert_eq!(grown.population_identity(scene), Some(after.identity()));
    assert!(!journals
        .upgrade_field_spawns(grown.revision(), std::slice::from_ref(&change))
        .unwrap());
    let mut character = CharacterEntry::load(&root);
    let mut host = Host::new(area(&after), character.gate(), store.clone());
    host.continue_character(&mut character).unwrap();
    assert_eq!(host.state().career, held);
    assert_eq!(
        host.state().area.as_ref().unwrap().identity(),
        after.identity()
    );
    drop(host);
    drop(character);
    let _ = fs::remove_dir_all(&root);
}

/// The quest ledger (`world_core::quest_log`) rides beside the save in
/// `.questlog`: Continue gives it back, and without the sidecar the
/// character has no fame and no quests begun.
#[test]
fn the_quest_ledger_rides_beside_the_save() {
    let root = temp_root("questlog");
    let store = save::SaveStore::new(&root, wn::scene(256).unwrap());
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(western_adoulin(), entry.gate(), store.clone());
    entry
        .enter_with_starting_job("Wayfarer".into(), Appearance::Default, Some(Job::Warrior))
        .unwrap();
    host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
        .unwrap();
    let mut cp = host.checkpoint();
    let mut ledger = world_core::quest_log::Ledger::default();
    let quest = world_core::quest_log::quest(1, 39).unwrap();
    ledger.accept(quest);
    assert!(ledger.collect(560));
    ledger.add_fame(1, 130);
    cp.data_mut().quest_log = ledger;
    host.restore(cp).unwrap();
    host.save(&store, camera()).unwrap();
    let path = host.character_save_path().unwrap().to_owned();
    let side = crate::quest_log::path(&path);
    assert!(side.exists());
    drop(host);
    drop(entry);
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(western_adoulin(), entry.gate(), store.clone());
    host.continue_character(&mut entry).unwrap();
    assert_eq!(host.state().quest_log, ledger);
    assert_eq!(host.state().quest_log.fame_level(1), 3);
    drop(host);
    drop(entry);
    // Without the sidecar: a character who has begun nothing.
    fs::remove_file(&side).unwrap();
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(western_adoulin(), entry.gate(), store.clone());
    host.continue_character(&mut entry).unwrap();
    assert!(host.state().quest_log.is_default());
    drop(host);
    drop(entry);
    let _ = fs::remove_dir_all(&root);
}

/// A new campaign character wears its race's starter clothes and carries
/// the Monk's White Belt (`world_core::starter_outfit`); a Hume in San
/// d'Oria is away from home, so no ring. They are kept beside the save and
/// come back worn on Continue.
#[test]
fn a_new_monk_starts_dressed_with_the_white_belt() {
    use world_core::loadout::Slot;
    let root = temp_root("starter-outfit");
    let store = save::SaveStore::new(&root, wn::scene(256).unwrap());
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(western_adoulin(), entry.gate(), store.clone());
    entry
        .enter_with_starting_job("Wayfarer".into(), Appearance::Default, Some(Job::Monk))
        .unwrap();
    host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
        .unwrap();
    let body = Appearance::Default.body();
    let clothes = world_core::starter_outfit::clothes(body);
    let bag = host.state().inventory;
    for (slot, item) in clothes {
        assert_eq!(bag.equipped(slot), Some(item), "{slot:?}");
    }
    assert_eq!(bag.count(Item::WhiteBelt), 1);
    for ring in [
        Item::SanDorianRing,
        Item::BastokanRing,
        Item::WindurstianRing,
    ] {
        assert_eq!(bag.count(ring), 0);
    }
    assert_eq!(bag.equipped(Slot::Waist), None);
    // DEF: tunic 2, gloves 1, slacks 2, boots 1.
    assert_eq!(bag.loadout.defense(), 6);
    host.save(&store, camera()).unwrap();
    drop(host);
    drop(entry);
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(western_adoulin(), entry.gate(), store.clone());
    host.continue_character(&mut entry).unwrap();
    assert_eq!(host.state().inventory, bag);
    drop(host);
    drop(entry);
    let _ = fs::remove_dir_all(&root);
}

/// The tester's case: a Monk who begins in Bastok. A Hume (Bastok is its
/// home) carries the Bastokan Ring as well; a Galka wears its own race's
/// starter clothes and carries the belt and the ring.
#[test]
fn a_new_bastok_monk_carries_the_ring_and_a_galka_wears_its_own_clothes() {
    use world_core::loadout::Slot;
    let root = temp_root("starter-outfit-bastok");
    let scene = world_core::campaign::BASTOK_MARKETS;
    let store = save::SaveStore::new(&root, scene);
    let markets = Authority::new_area(
        CollisionWorld::new([
            [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
            [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
        ]),
        Vec2::ZERO,
        scene,
        Arc::new(
            Definition::new_with_spawn(
                Binding {
                    scene,
                    area_ordinal: 235,
                    entity_slot: 6820,
                    entity_source: 91,
                    area_source: 92,
                },
                vec![],
                Vec3::ZERO,
            )
            .unwrap(),
        ),
    )
    .unwrap();
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(markets, entry.gate(), store.clone());
    // The nation is the profile's, as the creation screen records it.
    entry
        .enter_with_nation(
            "Wayfarer".into(),
            Appearance::Default,
            Appearance::Default.implied_look(),
            Some(Job::Monk),
            Campaign::Bastok,
        )
        .unwrap();
    host.begin_campaign_character(&entry, Some(Campaign::Bastok))
        .unwrap();
    let bag = host.state().inventory;
    for (slot, item) in world_core::starter_outfit::clothes(Appearance::Default.body()) {
        assert_eq!(bag.equipped(slot), Some(item), "{slot:?}");
    }
    assert_eq!(bag.count(Item::WhiteBelt), 1);
    assert_eq!(bag.count(Item::BastokanRing), 1);
    assert_eq!(bag.count(Item::SanDorianRing), 0);
    // The same Monk as a Galka, from a bag without the outfit.
    let mut cp = host.checkpoint();
    cp.inventory = cp.inventory.split_beside().0;
    assert_eq!(cp.inventory.count(Item::WhiteBelt), 0);
    give_starter_outfit(&mut cp, Appearance::Galka, Job::Monk, Campaign::Bastok).unwrap();
    let galka = world_core::starter_outfit::clothes(Appearance::Galka.body());
    assert_ne!(
        galka,
        world_core::starter_outfit::clothes(Appearance::Default.body())
    );
    for (slot, item) in galka {
        assert_eq!(cp.inventory.equipped(slot), Some(item), "{slot:?}");
    }
    assert_eq!(cp.inventory.count(Item::WhiteBelt), 1);
    assert_eq!(cp.inventory.count(Item::BastokanRing), 1);
    assert_eq!(cp.inventory.equipped(Slot::Waist), None);
    drop(host);
    drop(entry);
    let _ = fs::remove_dir_all(&root);
}

/// Every starting job carries its starting items once (the White and Black
/// Mage's scrolls not doubled by the engine kit's), and keeps the engine
/// weapon it fights with.
#[test]
fn each_starting_job_carries_its_starting_items_once() {
    // A world without and with control magic (Dia is a control spell).
    let world = |control: bool| {
        let world = western_adoulin();
        if control {
            world.with_control_content(true).unwrap()
        } else {
            world
        }
    };
    let mut dia = 0;
    for (job, control) in [
        Job::Warrior,
        Job::Monk,
        Job::WhiteMage,
        Job::BlackMage,
        Job::RedMage,
        Job::Thief,
    ]
    .into_iter()
    .flat_map(|j| [(j, false), (j, true)])
    {
        let root = temp_root(&format!("starter-job-{}-{control}", job as u8));
        let store = save::SaveStore::new(&root, wn::scene(256).unwrap());
        let mut entry = CharacterEntry::load(&root);
        let mut host = Host::new(world(control), entry.gate(), store.clone());
        entry
            .enter_with_starting_job("Wayfarer".into(), Appearance::Default, Some(job))
            .unwrap();
        host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
            .unwrap();
        let bag = host.state().inventory;
        assert_eq!(host.state().real_magic.control_enabled(), control);
        dia += bag.count(Item::DiaScroll);
        for item in world_core::starter_outfit::job_items(job) {
            let given = control || *item != Item::DiaScroll;
            assert_eq!(bag.count(*item), u16::from(given), "{job:?} {item:?}");
        }
        for scroll in [Item::CureScroll, Item::StoneScroll] {
            assert_eq!(bag.count(scroll), 1, "{job:?} {scroll:?}");
        }
        assert_eq!(
            bag.weapon,
            world_core::equipment::fresh_starter(job, true),
            "{job:?}"
        );
        host.save(&store, camera()).unwrap();
        drop(host);
        drop(entry);
        let mut entry = CharacterEntry::load(&root);
        let mut host = Host::new(world(control), entry.gate(), store.clone());
        host.continue_character(&mut entry).unwrap();
        assert_eq!(host.state().inventory, bag, "{job:?}");
        drop(host);
        drop(entry);
        let _ = fs::remove_dir_all(&root);
    }
    // The Red Mage in the world with control magic.
    assert_eq!(dia, 1);
}

/// rc18 testers' report ("Invalid saved mana/cast/timing."): the HP rings
/// lower the most MP and are kept beside the record, so the record held more
/// MP than the character wearing them may have. It comes down, and the save
/// opens.
#[test]
fn a_ring_that_lowers_mp_never_makes_the_save_unreadable() {
    use world_core::loadout::Slot;
    let root = temp_root("mp-ring");
    let store = save::SaveStore::new(&root, wn::scene(256).unwrap());
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(western_adoulin(), entry.gate(), store.clone());
    entry
        .enter_with_starting_job("Wayfarer".into(), Appearance::Default, Some(Job::WhiteMage))
        .unwrap();
    host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
        .unwrap();
    let ring = Item::decode(13454).unwrap();
    let mut cp = host.checkpoint();
    let career = cp.career;
    let own = host.state().resource_caps().mp;
    assert!(cp.inventory.add(ring, 1));
    assert!(cp.inventory.equip_slot(Slot::RingLeft, Some(ring), career));
    // Full of the MP without the ring: it was put on after the record was read.
    cp.magic.mana = own;
    host.restore(cp).unwrap();
    let least = host.state().resource_caps().mp;
    assert!(least < own);
    assert_eq!(host.state().magic.mana, least);
    host.save(&store, camera()).unwrap();
    host.save(&store, camera()).unwrap();
    let path = host.character_save_path().unwrap().to_owned();
    // What rc18 wrote: the record alone may hold the whole MP.
    let mut journal = crate::journal::Journal::decode(&fs::read(&path).unwrap()).unwrap();
    for s in journal.snapshots_mut() {
        s.data_mut().magic.mana = own;
    }
    let bytes = journal.encode_for_test().unwrap();
    let old = fs::read(&path).unwrap();
    let side = crate::extras::path(&path);
    // The file beside it names the bytes it belongs to.
    let mut beside = fs::read(&side).unwrap();
    beside[12..20].copy_from_slice(&(bytes.len() as u64).to_le_bytes());
    beside[20..28].copy_from_slice(&save::fingerprint(&bytes).to_le_bytes());
    let end = beside.len() - 8;
    let check = save::fingerprint(&beside[..end]);
    beside[end..].copy_from_slice(&check.to_le_bytes());
    crate::extras::decode(&beside, &bytes).unwrap();
    assert_ne!(old, bytes);
    drop(host);
    drop(entry);
    fs::write(&path, &bytes).unwrap();
    fs::write(&side, &beside).unwrap();
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(western_adoulin(), entry.gate(), store.clone());
    host.continue_character(&mut entry).unwrap();
    assert_eq!(host.state().inventory.equipped(Slot::RingLeft), Some(ring));
    assert_eq!(host.state().magic.mana, least);
    fs::remove_dir_all(&root).unwrap();
}
