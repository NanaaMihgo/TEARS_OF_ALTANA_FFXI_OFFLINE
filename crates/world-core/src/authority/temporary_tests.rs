//! Temporary items in the authority: the use intent on the wire, a use
//! that restores HP, refusals that keep the item, the list, and the bag
//! emptied by a restore.
use super::*;
use crate::collision::CollisionWorld;
use crate::temporary_items::{self as tmp, Event};

fn send(h: &mut Authority, command: Command) -> bool {
    h.request(Request {
        sequence: h.next_sequence(),
        command,
    })
    .unwrap()
}

/// A level-50 Warrior on a flat floor in Leujaoam Sanctum.
fn host() -> Authority {
    let zone = crate::landscapes::VERIFIED
        .iter()
        .find(|l| l.area == 69)
        .unwrap();
    let spawn = Vec3::new(0., 0., 3.);
    let area = std::sync::Arc::new(
        crate::area::Definition::new_with_spawn(
            crate::area::Binding {
                scene: zone.scene,
                area_ordinal: 69,
                entity_slot: 6964,
                entity_source: 91,
                area_source: 92,
            },
            Vec::new(),
            spawn,
        )
        .unwrap(),
    );
    let h = 200.;
    let mut a = Authority::new_area(
        CollisionWorld::new([
            [[-h, 0., -h], [h, 0., h], [h, 0., -h]],
            [[-h, 0., -h], [-h, 0., h], [h, 0., h]],
        ]),
        Vec2::new(spawn.x, spawn.z),
        zone.scene,
        area,
    )
    .unwrap();
    let mut c = crate::jobs::Career::start_campaign_encounters(
        crate::jobs::Job::Warrior,
        crate::campaign::Campaign::SanDoria,
    )
    .unwrap();
    c.award(
        crate::campaign::progression()
            .unwrap()
            .threshold(50)
            .unwrap(),
        crate::job_content::rules_for(c).unwrap(),
    )
    .unwrap();
    a.state.as_mut().career = c;
    a
}

fn lines(h: &Authority) -> Vec<Event> {
    h.state
        .battle
        .entries()
        .iter()
        .filter_map(|e| match e.kind {
            crate::battle::Kind::Temporary(a) => Some(a),
            _ => None,
        })
        .collect()
}

/// The intent rides request extension page 1, code 9, the item in bytes
/// 20-21; anything after them is refused.
#[test]
fn the_use_intent_round_trips() {
    let request = Request {
        sequence: 9,
        command: Command::UseTemporaryItem(5431),
    };
    let mut bytes = request.encode().unwrap();
    assert_eq!((bytes[9], bytes[10]), (9, 1));
    assert_eq!(Request::decode(&bytes).unwrap(), request);
    bytes[22] = 1;
    assert!(Request::decode(&bytes).is_err());
}

/// A Dusty Potion restores 300 HP and is spent; a full HP, an item not
/// held, an effect the engine does not carry and a tool refuse and keep
/// the item; 0 lists the bag; a restore empties it.
#[test]
fn a_dusty_potion_restores_hp_and_refusals_keep_the_item() {
    let mut h = host();
    let caps = h.state.resource_caps();
    assert!(caps.hp > 350);
    h.state.as_mut().health.hp = caps.hp;
    // Not held.
    assert!(!send(&mut h, Command::UseTemporaryItem(5431)));
    let st = h.state.as_mut();
    for id in [5431, 5433, 5432, 5385, 605] {
        assert!(st.temporary.give(id));
    }
    // Full HP (and a Warrior's MP is full at 0).
    assert_eq!(h.state.temporary_use_blocker(5431), Some("HP is full"));
    assert!(!send(&mut h, Command::UseTemporaryItem(5431)));
    assert!(!send(&mut h, Command::UseTemporaryItem(5432)));
    assert!(!send(&mut h, Command::UseTemporaryItem(5433)));
    // Effects the engine does not carry, and a tool.
    assert_eq!(
        h.state.temporary_use_blocker(5385),
        Some("Its effect is not carried yet")
    );
    assert!(!send(&mut h, Command::UseTemporaryItem(5385)));
    assert!(!send(&mut h, Command::UseTemporaryItem(605)));
    assert_eq!(h.state.temporary.held().len(), 5);
    // Hurt: the potion restores 300 HP and goes.
    h.state.as_mut().health.hp = caps.hp - 400;
    assert!(send(&mut h, Command::UseTemporaryItem(5431)));
    assert_eq!(h.state.health.hp, caps.hp - 100);
    assert!(!h.state.temporary.has(5431));
    assert_eq!(
        lines(&h).last(),
        Some(&Event::Used {
            item: 5431,
            hp: 300,
            mp: 0
        })
    );
    // The Dusty Elixir: a quarter of maximum HP.
    assert!(send(&mut h, Command::UseTemporaryItem(5433)));
    assert_eq!(h.state.health.hp, caps.hp.min(caps.hp - 100 + caps.hp / 4));
    // The list.
    assert!(send(&mut h, Command::UseTemporaryItem(0)));
    let l = lines(&h);
    assert_eq!(
        l[l.len() - 4..],
        [
            Event::Held(3),
            Event::Listed(5432),
            Event::Listed(5385),
            Event::Listed(605)
        ]
    );
    assert_eq!(Event::Held(3).line(), "Temporary items (3):");
    assert_eq!(Event::Listed(605).line(), "  Pickaxe");
    // A restore empties the bag (it is never saved).
    let cp = h.checkpoint();
    h.restore(cp).unwrap();
    assert!(h.state.temporary.is_empty());
}

/// The table's names are the owned client's item names (English), and the
/// temporary items in the item table are the ones the bag may hold.
/// Returns early without FFXI_DATA_DIR.
#[test]
fn the_temporary_items_are_owned_items_by_name() {
    let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
        return;
    };
    let root = std::path::PathBuf::from(root);
    let tables = formats::ftable::FileTables::open(&root).unwrap();
    let mut files = std::collections::HashMap::new();
    for item in &tmp::tables().items {
        let kind = formats::item_record::Kind::of(u32::from(item.id)).unwrap();
        let (base, _, file) = kind.table();
        let bytes = files.entry(file).or_insert_with(|| {
            std::fs::read(formats::ftable::FileTables::path_for(
                &root,
                &tables.resolve(file as usize).unwrap(),
            ))
            .unwrap()
        });
        let at = (u32::from(item.id) - base) as usize * formats::item_record::RECORD_SIZE;
        let record = formats::item_record::ItemRecord::decode(
            &bytes[at..at + formats::item_record::RECORD_SIZE],
            u32::from(item.id),
        )
        .unwrap();
        // The client abbreviates a long name (Un. Ruins Fireflies).
        let owned = String::from_utf8_lossy(&record.name).into_owned();
        let full = String::from_utf8_lossy(&record.singular).to_lowercase();
        assert!(
            owned == item.name || full.ends_with(&item.name.to_lowercase()),
            "{} {owned:?} {full:?}",
            item.id
        );
    }
}
