//! Elder Memories, The Old Lady and Gilgamesh's Introductory Letter,
//! played through the authority's commands.
use super::super::*;
use crate::inventory::Item;
use crate::quest_log::Status;
use crate::support_job::{ELDER_MEMORIES, ISACIO, ITEMS, THE_OLD_LADY, VERA};

/// A Warrior of `level` beside `person`'s own spot in `zone`.
fn beside(zone: u16, person: u32, level: u8) -> Authority {
    let spot = crate::lsb_npcs::row(person).unwrap().position;
    let landscape = crate::landscapes::VERIFIED
        .iter()
        .find(|l| l.area == zone)
        .unwrap();
    let spawn = spot + Vec3::new(0., 0., 1.5);
    let area = std::sync::Arc::new(
        crate::area::Definition::new_with_spawn(
            crate::area::Binding {
                scene: landscape.scene,
                area_ordinal: zone,
                entity_slot: 6964,
                entity_source: 91,
                area_source: 92,
            },
            Vec::new(),
            spawn,
        )
        .unwrap(),
    );
    let (y, r) = (spot.y, 300.);
    let mut h = Authority::new_area(
        CollisionWorld::new([
            [[-r, y, -r], [r, y, r], [r, y, -r]],
            [[-r, y, -r], [-r, y, r], [r, y, r]],
        ]),
        Vec2::new(spawn.x, spawn.z),
        landscape.scene,
        area,
    )
    .unwrap();
    let mut career = crate::jobs::Career::start_campaign_encounters(
        crate::jobs::Job::Warrior,
        crate::campaign::Campaign::Bastok,
    )
    .unwrap();
    let rules = crate::job_content::rules_for(career).unwrap();
    while crate::melee_skills::career_level(career) < level {
        career.award(500, rules).unwrap();
    }
    h.state.career = career;
    h.state.wallet = h.state.wallet.prepare();
    h
}

fn send(h: &mut Authority, command: Command) -> bool {
    let r = Request {
        sequence: h.next_sequence(),
        command,
    };
    h.receive(&r.encode().unwrap()).unwrap()
}

/// Speaks to `person`: the event they play.
fn speak(h: &mut Authority, person: u32) -> Option<u16> {
    act(h, person, Command::Interact)
}
fn act(h: &mut Authority, person: u32, command: Command) -> Option<u16> {
    let before = h.state.resident_talk.map(|c| c.serial);
    if h.state.conversation.is_open() {
        send(h, Command::CloseDialogue);
    }
    send(h, Command::SelectTarget(Some(person)));
    send(h, command);
    let cue = h.state.resident_talk.filter(|c| Some(c.serial) != before)?;
    match cue.show {
        crate::lsb_talk::Show::Event { event, .. } => Some(event),
        _ => None,
    }
}

fn status(h: &Authority, (log, id): (u8, u16)) -> Status {
    h.state.quest_log.status(log, id)
}
fn letter(h: &mut Authority) {
    assert!(h
        .state
        .quest_log
        .give_key(crate::rov::GILGAMESHS_INTRODUCTORY_LETTER));
}
/// A second of play.
fn second(h: &mut Authority) {
    for _ in 0..61 {
        h.advance(1. / 60.).unwrap();
    }
}

#[test]
fn the_letter_unlocks_support_jobs_with_either_person() {
    for (zone, person, own, begins, ends) in [
        (248, ISACIO, ELDER_MEMORIES, 111, 117),
        (249, VERA, THE_OLD_LADY, 131, 137),
    ] {
        // Below level 18 the letter does nothing yet; the log says when.
        let mut low = beside(zone, person, 17);
        letter(&mut low);
        speak(&mut low, person);
        assert_eq!(status(&low, own), Status::Available);
        assert!(low
            .state
            .battle
            .entries()
            .iter()
            .any(|e| e.kind.line().contains("level 18")));
        assert!(crate::quest_guide::open(&low.state)
            .iter()
            .any(|h| h.title.contains("Letter") && !h.active));

        let mut h = beside(zone, person, 18);
        letter(&mut h);
        assert!(crate::quest_guide::open(&h.state)
            .iter()
            .any(|h| h.title.contains("Letter") && h.active && h.zones.contains(&zone)));
        assert_eq!(speak(&mut h, person), Some(begins));
        assert_eq!(status(&h, own), Status::Accepted);
        assert!(!h.state.career.support().unlocked());
        assert_eq!(speak(&mut h, person), Some(ends));
        assert_eq!(status(&h, own), Status::Completed);
        assert!(h.state.career.support().ready());
        assert!(!crate::quest_guide::open(&h.state)
            .iter()
            .any(|h| h.title.contains("Letter")));
        second(&mut h);
        // Kept, and the other quest stays closed.
        let saved = h.checkpoint();
        h.restore(saved).unwrap();
        assert!(h.state.career.support().ready());
        assert!([ELDER_MEMORIES, THE_OLD_LADY]
            .iter()
            .all(|k| *k == own || status(&h, *k) == Status::Available));
    }
}

/// The items' way at Isacio: he takes the one he asks for out of the bag,
/// spoken to, by G and by a trade, and the quest log follows.
#[test]
fn elder_memories_takes_its_items_in_order() {
    let mut h = beside(248, ISACIO, 18);
    // The apron held first is not taken: the builds up to rc19 took it here
    // and called the quest complete without unlocking anything.
    assert!(h.state.inventory.add(ITEMS[2], 1));
    assert_eq!(speak(&mut h, ISACIO), Some(111));
    assert_eq!(speak(&mut h, ISACIO), Some(114));
    assert_eq!(h.state.inventory.count(ITEMS[2]), 1);
    assert!(h.state.inventory.add(ITEMS[0], 1));
    assert!(h.state.inventory.add(ITEMS[1], 1));
    let serial = h.state.resident_talk.unwrap().serial;
    assert!(send(&mut h, Command::HandInElderMemories));
    let cue = h.state.resident_talk.unwrap();
    assert!(cue.serial > serial);
    let crate::lsb_talk::Show::Event { event, params } = cue.show else {
        panic!("{cue:?}");
    };
    assert_eq!((event, params[0]), (115, ITEMS[1] as i32));
    let chain = crate::quest_log::chain(4, 24).unwrap();
    assert_eq!(h.state.quest_log.steps_done(chain), 2);
    let offer = |i: Item| {
        let mut offer = TradeOffer::default();
        offer[0] = (i as u16, 1);
        Command::Trade { offer }
    };
    // Out of order: refused.
    assert_eq!(act(&mut h, ISACIO, offer(ITEMS[2])), Some(114));
    assert_eq!(act(&mut h, ISACIO, offer(ITEMS[1])), Some(116));
    // Speaking alone hands the last over, and the log says so.
    assert_eq!(speak(&mut h, ISACIO), Some(117));
    assert!(h
        .state
        .battle
        .entries()
        .iter()
        .any(|e| matches!(e.kind, crate::battle::Kind::HandedOver(539, 1))));
    assert!(h.state.career.support().unlocked());
    assert_eq!(status(&h, ELDER_MEMORIES), Status::Completed);
    assert!(ITEMS.iter().all(|i| h.state.inventory.count(*i) == 0));
}

/// The Old Lady's three items, spoken over one by one, unlock support jobs.
#[test]
fn the_old_lady_unlocks_support_jobs() {
    let mut h = beside(249, VERA, 18);
    assert_eq!(speak(&mut h, VERA), Some(131));
    for (item, event) in [(542, 135), (541, 136), (540, 137)] {
        assert_eq!(speak(&mut h, VERA), Some(132));
        assert!(!h.state.career.support().unlocked());
        assert!(h.state.craft_give(item, 1));
        assert_eq!(speak(&mut h, VERA), Some(event));
        assert_eq!(h.state.craft_held(item), 0);
    }
    assert!(h.state.career.support().ready());
    assert_eq!(status(&h, THE_OLD_LADY), Status::Completed);
    assert_eq!(status(&h, ELDER_MEMORIES), Status::Available);
}

/// One begun closes the other; a save of an older build with both under way
/// goes on with each, and the letter ends both.
#[test]
fn both_under_way() {
    let mut h = beside(249, VERA, 18);
    assert!(h.state.career.accept_elder_memories().unwrap());
    assert_eq!(speak(&mut h, VERA), Some(130));
    assert_eq!(status(&h, THE_OLD_LADY), Status::Available);

    let old = crate::quest_log::chain(4, 10).unwrap();
    h.state.quest_log.advance(old);
    assert_eq!(speak(&mut h, VERA), Some(132));
    letter(&mut h);
    assert_eq!(speak(&mut h, VERA), Some(137));
    assert!(h.state.career.support().ready());
    assert_eq!(status(&h, ELDER_MEMORIES), Status::Available);
    second(&mut h);
    assert_eq!(status(&h, ELDER_MEMORIES), Status::Available);
}

/// Saves of the builds up to rc19: a quest the log calls complete unlocks
/// support jobs, and Elder Memories half done has its step in the log.
#[test]
fn an_older_save_carries_on() {
    for (log, id) in [ELDER_MEMORIES, THE_OLD_LADY] {
        let mut h = beside(249, VERA, 18);
        h.state.quest_log.mark(log, id, Status::Completed);
        second(&mut h);
        assert!(h.state.career.support().ready(), "{log} {id}");
    }
    let mut h = beside(248, ISACIO, 18);
    let elder = crate::quest_log::chain(4, 24).unwrap();
    h.state.quest_log.advance(elder);
    assert!(h.state.career.accept_elder_memories().unwrap());
    h.state.inventory.add(ITEMS[0], 1);
    let mut bag = h.state.inventory;
    h.state.career.trade_elder_memories(&mut bag).unwrap();
    h.state.inventory = bag;
    second(&mut h);
    assert_eq!(h.state.quest_log.steps_done(elder), 2);
    assert_eq!(speak(&mut h, ISACIO), Some(114));
}
