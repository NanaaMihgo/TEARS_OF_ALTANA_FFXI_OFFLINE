//! The carried LandSandBoat quests in play (`crate::quest_log`): talking to
//! a quest's resident begins it or, with its items held, completes it; an
//! accepted quest's own drops go to the quest pouch.
use super::State;
use crate::battle::Kind;
use crate::lsb_talk::{Cue, Show};
use crate::quest_log::{self as ql, Quest};

fn held(state: &State, item: u16) -> u16 {
    if ql::pouch_item(item) {
        state.quest_log.pouch(item)
    } else {
        state.craft_held(item)
    }
}

fn play(state: &mut State, zone: u16, actor: u32, event: u16) {
    let serial = state.resident_talk.map_or(1, |c| c.serial + 1);
    state.resident_talk = Some(Cue {
        zone,
        actor,
        show: Show::Event {
            event,
            params: [0; 8],
        },
        serial,
    });
}

fn complete(state: &mut State, quest: &Quest) -> bool {
    if quest.trade.iter().any(|(i, c)| held(state, *i) < *c) {
        return false;
    }
    let now = state.clock.ticks();
    let first = state.quest_log.status(quest.log, quest.id) != ql::Status::Completed;
    // The rewarded item must fit before anything is taken.
    if let Some(item) = quest.item.filter(|_| first) {
        if !state.craft_give(item, 1) {
            state.battle.push(
                now,
                Kind::LimitBreakEvent("Make room for the quest's reward first."),
            );
            return true;
        }
    }
    for (item, count) in &quest.trade {
        if !ql::pouch_item(*item) {
            state.craft_take(*item, *count);
        }
    }
    state.quest_log.complete(quest);
    let gil = if state.wallet.credit(quest.gil) {
        quest.gil
    } else {
        0
    };
    if let Some(title) = quest.title.filter(|_| first) {
        state.titles.earn(title);
    }
    state.battle.push(
        now,
        Kind::QuestCompleted {
            id: quest.code(),
            gil,
        },
    );
    true
}

/// Talk to `actor`: `true` when a carried quest began or completed.
pub(super) fn talk(state: &mut State, actor: u32) -> bool {
    let Some(row) = crate::lsb_npcs::row(actor) else {
        return false;
    };
    if state.area.as_ref().map(|a| a.binding().area_ordinal) != Some(row.zone) {
        return false;
    }
    let here = |at: &(u16, String, u16)| at.0 == row.zone && at.1 == row.name;
    // Hand in first: an open quest whose items are held.
    for quest in ql::table().iter().filter(|q| here(&q.end)) {
        if state.quest_log.open(quest) && complete(state, quest) {
            if state.quest_log.status(quest.log, quest.id) == ql::Status::Completed {
                play(state, row.zone, actor, quest.end.2);
            }
            return true;
        }
    }
    let level = crate::melee_skills::career_level(state.career);
    if let Some(quest) = ql::table()
        .iter()
        .find(|q| here(&q.begin) && state.quest_log.begin_blocker(q, level).is_none())
    {
        state.quest_log.accept(quest);
        state
            .battle
            .push(state.clock.ticks(), Kind::QuestAccepted(quest.code()));
        play(state, row.zone, actor, quest.begin.2);
        return true;
    }
    // Waiting for the items: the resident speaks as usual.
    if ql::table()
        .iter()
        .any(|q| here(&q.end) && state.quest_log.status(q.log, q.id) == ql::Status::Accepted)
    {
        state.battle.push(
            state.clock.ticks(),
            Kind::LimitBreakEvent("You do not hold what this quest asks for (F4 lists it)."),
        );
    }
    false
}

/// A defeated monster's rolls: an accepted quest's own item goes to the
/// pouch.
pub(super) fn drops(state: &mut State, rolls: &[crate::field_drops::Roll], seed: u64) {
    for item in crate::field_drops::chosen(rolls, state.session_rules, seed) {
        if state.quest_log.wants(item) && state.quest_log.collect(item) {
            state.battle.push(
                state.clock.ticks(),
                Kind::LimitBreakEvent("You find an item for a quest (F4 lists it)."),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::authority::Authority;
    use crate::collision::CollisionWorld;
    use glam::{Vec2, Vec3};

    fn host(zone: u16) -> Authority {
        let scene = crate::landscapes::VERIFIED
            .iter()
            .find(|l| l.area == zone)
            .unwrap()
            .scene;
        let area = std::sync::Arc::new(
            crate::area::Definition::new_with_spawn(
                crate::area::Binding {
                    scene,
                    area_ordinal: zone,
                    entity_slot: 6964,
                    entity_source: 91,
                    area_source: 92,
                },
                Vec::new(),
                Vec3::new(0., 0., 1.5),
            )
            .unwrap(),
        );
        Authority::new_area(
            CollisionWorld::new([
                [[-200., 0., -200.], [200., 0., 200.], [200., 0., -200.]],
                [[-200., 0., -200.], [-200., 0., 200.], [200., 0., 200.]],
            ]),
            Vec2::new(0., 1.5),
            scene,
            area,
        )
        .unwrap()
    }
    fn resident(zone: u16, name: &str) -> u32 {
        crate::lsb_npcs::rows()
            .iter()
            .find(|r| r.zone == zone && r.name == name)
            .unwrap()
            .id
    }

    /// The Quadav's Curse (Bastok 4): Corann of Port Bastok takes a Quadav
    /// backplate for a bronze subligar and Bastok fame.
    #[test]
    fn talking_begins_a_quest_and_talking_with_its_item_completes_it() {
        let mut h = host(236);
        let corann = resident(236, "Corann");
        let q = ql::quest(1, 4).unwrap();
        assert!(talk(&mut h.state, corann));
        assert_eq!(h.state.quest_log.status(1, 4), ql::Status::Accepted);
        assert!(matches!(
            h.state.resident_talk.unwrap().show,
            Show::Event { event: 80, .. }
        ));
        assert!(matches!(
            h.state.battle.entries().back().unwrap().kind,
            Kind::QuestAccepted(c) if c == q.code()
        ));
        // Without the backplate nothing completes; the resident speaks.
        assert!(!talk(&mut h.state, corann));
        assert_eq!(h.state.quest_log.status(1, 4), ql::Status::Accepted);
        assert!(h.state.craft_give(596, 1));
        assert!(talk(&mut h.state, corann));
        assert_eq!(h.state.quest_log.status(1, 4), ql::Status::Completed);
        assert_eq!((h.state.craft_held(596), h.state.craft_held(12832)), (0, 1));
        assert_eq!(h.state.quest_log.fame_points(1), 120);
        let cue = h.state.resident_talk.unwrap();
        assert!(matches!(cue.show, Show::Event { event: 81, .. }));
        assert_eq!(cue.serial, 2);
        let line = h.state.battle.entries().back().unwrap().kind.line();
        assert_eq!(line, "The Quadavs Curse complete.");
        // Done once: nothing more begins or completes.
        assert!(h.state.craft_give(596, 1));
        assert!(!talk(&mut h.state, corann));
        assert_eq!(h.state.craft_held(596), 1);
        // A resident of another zone, or no resident, is not a quest's.
        assert!(!talk(&mut h.state, resident(234, "Detzo")));
        assert!(!talk(&mut h.state, 7));
    }

    /// Minesweeper (Bastok 39): its soot is a quest drop kept in the pouch,
    /// and the quest repeats.
    #[test]
    fn an_accepted_quests_drop_fills_the_pouch_and_a_repeatable_quest_repeats() {
        let mut h = host(234);
        let gerbaum = resident(234, "Gerbaum");
        let soot = [crate::field_drops::Roll {
            rate: 1000,
            items: vec![(560, 1)],
        }];
        drops(&mut h.state, &soot, 1);
        assert_eq!(h.state.quest_log.pouch(560), 0, "not accepted yet");
        assert!(talk(&mut h.state, gerbaum));
        for seed in 0..5 {
            drops(&mut h.state, &soot, seed);
        }
        assert_eq!(h.state.quest_log.pouch(560), 3, "only what is asked");
        let gil = h.state.wallet.gil();
        assert!(talk(&mut h.state, gerbaum));
        assert_eq!(h.state.quest_log.pouch(560), 0);
        assert_eq!(h.state.wallet.gil(), gil + 150);
        assert_eq!(h.state.quest_log.fame_points(1), 8);
        assert!(h.state.titles.has(98));
        // Again, with three more.
        for seed in 0..3 {
            drops(&mut h.state, &soot, seed);
        }
        assert_eq!(h.state.quest_log.pouch(560), 3);
        assert!(talk(&mut h.state, gerbaum));
        assert_eq!(h.state.wallet.gil(), gil + 300);
        assert_eq!(h.state.quest_log.fame_points(1), 16);
        // The checkpoint carries the ledger.
        let cp = h.checkpoint();
        let mut other = host(234);
        other.restore(cp).unwrap();
        assert_eq!(other.state.quest_log, h.state.quest_log);
    }
}
