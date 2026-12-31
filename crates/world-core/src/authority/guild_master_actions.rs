//! Talking or trading with a guild master (`crate::crafting::guild_masters`):
//! the rank tests of the eight craft guilds and the fishermen's.
//!
//! LandSandBoat's `guild_master.lua` read as a reference: the talk event
//! gets the test item (once the craft is within two levels of its cap), the
//! craft's level and cap and the guilds joined, and says by them what the
//! guild master says; the next event answers the item, by the new rank.
//!
//! ENGINE:
//! - Everyone is a member of every guild: no sign-up question.
//! - As with the carried quests, a talk with the test item in the bag hands
//!   it over; a trade does too, and takes only what was offered.
//! - The Expert test is like the others: the master's Expert mini-quest (a
//!   key item bought for guild points, a signed item) is not kept. The scene
//!   asks for the item with the words of the Veteran test, whose event the
//!   level and cap 90 choose.
//! - A log line repeats what the next rank needs.
use super::*;
use crate::battle::Kind;
use crate::crafting as craft;

/// Every guild's bit (`Guild_Member`).
const ALL_GUILDS: i32 = 0x1ff;
/// The cap the talk event is told for the Expert test: from 100 its script
/// begins the mini-quest.
const PLAIN_TEST_CAP: i32 = 90;

/// The guild master `actor` of `zone`.
fn master(zone: u16, actor: u32) -> Option<&'static craft::GuildMaster> {
    let row = crate::lsb_npcs::row(actor).filter(|r| r.zone == zone)?;
    craft::guild_masters()
        .iter()
        .find(|m| (m.zone, m.name) == (zone, row.name))
}

/// Talk to `actor`: `true` when a guild master answered.
pub(super) fn talk(state: &mut State, actor: u32) -> bool {
    let Some(zone) = state.area.as_ref().map(|a| a.binding().area_ordinal) else {
        return false;
    };
    let Some(m) = master(zone, actor) else {
        return false;
    };
    let test = state.crafts.test_ready(m.craft);
    let offered = |item: u16| {
        state
            .trade_offer
            .is_none_or(|o| o.iter().any(|(i, n)| *i == item && *n > 0))
    };
    if test.is_some_and(offered) && crafting_actions::rank_test(state, m.craft) == Ok(true) {
        let rank = i32::from(state.crafts.rank(m.craft));
        // The sixth parameter: the Expert item bears the maker's name.
        quest_log_actions::play_with(state, zone, actor, m.event + 1, [0, 0, 0, 0, rank, 1, 0, 0]);
        return true;
    }
    let level = i32::from(state.crafts.level(m.craft));
    let cap = i32::from(state.crafts.cap(m.craft) / 10);
    let params = match test {
        Some(item) => [
            i32::from(item),
            level.min(PLAIN_TEST_CAP),
            cap.min(PLAIN_TEST_CAP),
            ALL_GUILDS,
            0,
            0,
            0,
            0,
        ],
        None => [0, level, cap, ALL_GUILDS, 0, 0, 0, 0],
    };
    quest_log_actions::play_with(state, zone, actor, m.event, params);
    let rank = state.crafts.rank(m.craft);
    if rank < craft::LAST_RANK {
        state.battle.push(
            state.clock.ticks(),
            Kind::CraftTest {
                craft: m.craft,
                rank: rank + 1,
                ready: test.is_some(),
            },
        );
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crafting::{Craft, Record};
    use crate::lsb_talk::Show;

    /// `m`'s town over a flat floor at his feet, the player beside him.
    fn town(m: &craft::GuildMaster) -> (Authority, u32) {
        let row = crate::lsb_npcs::area_npcs(m.zone)
            .find(|r| r.name == m.name)
            .unwrap();
        let at = row.position;
        let scene = 0x6d41_0000 | u64::from(m.zone);
        let area = std::sync::Arc::new(
            crate::area::Definition::new(
                crate::area::Binding {
                    scene,
                    area_ordinal: m.zone,
                    entity_slot: 6720 + u32::from(m.zone),
                    entity_source: 1,
                    area_source: 2,
                },
                vec![crate::area::Actor {
                    id: 0x0100_0fff | u32::from(m.zone) << 12,
                    source_row: 1,
                    name: "Far row".into(),
                    home: at + Vec3::new(90., 0., 90.),
                    radius: 0.3,
                    height: 1.8,
                    role: crate::area::Role::Interactable,
                }],
            )
            .unwrap(),
        );
        let (x, y, z) = (at.x, at.y, at.z);
        let floor = CollisionWorld::new([
            [
                [x - 100., y, z - 100.],
                [x + 100., y, z + 100.],
                [x + 100., y, z - 100.],
            ],
            [
                [x - 100., y, z - 100.],
                [x - 100., y, z + 100.],
                [x + 100., y, z + 100.],
            ],
        ]);
        let mut h = Authority::new_area(floor, Vec2::new(x, z), scene, area).unwrap();
        let mut checkpoint = h.checkpoint();
        checkpoint.position = at + Vec3::X;
        h.restore(checkpoint).unwrap();
        h.state.as_mut().career = crate::jobs::Career::start_campaign(
            crate::jobs::Job::Warrior,
            crate::campaign::Campaign::SanDoria,
        )
        .unwrap();
        (h, row.id)
    }

    fn send(h: &mut Authority, command: Command) -> bool {
        let bytes = Request {
            sequence: h.next_sequence(),
            command,
        }
        .encode()
        .unwrap();
        h.receive(&bytes).unwrap()
    }

    fn event(h: &Authority) -> (u16, [i32; 8]) {
        match h.state.resident_talk.unwrap().show {
            Show::Event { event, params } => (event, params),
            show => panic!("{show:?}"),
        }
    }

    fn talk_to(h: &mut Authority, id: u32) -> (u16, [i32; 8]) {
        while h.state.conversation.is_open() {
            assert!(send(h, Command::Interact));
        }
        assert!(send(h, Command::SelectTarget(Some(id))));
        assert!(send(h, Command::Interact));
        let shown = event(h);
        while h.state.conversation.is_open() {
            assert!(send(h, Command::Interact));
        }
        shown
    }

    /// Each of the ten: too low, ready, the item handed over, Expert, and
    /// nothing more at the top.
    #[test]
    fn every_guild_master_tests_every_rank() {
        for m in craft::guild_masters() {
            let (mut h, id) = town(m);
            let c = m.craft;
            assert!(h.state.town_residents.contains(&id), "{}", m.name);
            assert_eq!(
                talk_to(&mut h, id),
                (m.event, [0, 0, 10, 0x1ff, 0, 0, 0, 0]),
                "{}",
                m.name
            );
            for rank in 1..=craft::LAST_RANK {
                let cap = craft::rank_cap(rank - 1);
                let item = craft::test_item(c, rank).unwrap();
                h.state.as_mut().crafts = Record::default().with(c, cap, rank - 1);
                let (shown, params) = talk_to(&mut h, id);
                assert_eq!((shown, params[0]), (m.event, i32::from(item)));
                assert!(params[2] <= 90 && params[1] <= params[2]);
                assert_eq!(h.state.crafts.rank(c), rank - 1);
                assert!(h
                    .state
                    .battle
                    .entries()
                    .back()
                    .unwrap()
                    .kind
                    .line()
                    .contains(&craft::item_name(item)));
                // Two, or one of a rare item.
                let s = h.state.as_mut();
                assert!(s.craft_give(item, 1), "{item}");
                let more = u16::from(s.craft_give(item, 1));
                assert_eq!(
                    talk_to(&mut h, id),
                    (m.event + 1, [0, 0, 0, 0, i32::from(rank), 1, 0, 0])
                );
                assert_eq!(h.state.crafts.rank(c), rank);
                assert_eq!(h.state.craft_held(item), more, "one is taken");
            }
            // Expert: nothing to bring.
            h.state.as_mut().crafts = Record::default().with(c, 1100, 10);
            assert_eq!(
                talk_to(&mut h, id),
                (m.event, [0, 110, 110, 0x1ff, 0, 0, 0, 0])
            );
        }
    }

    /// A trade takes the test item, and nothing else in its place.
    #[test]
    fn a_trade_hands_over_only_the_test_item() {
        let m = craft::guild_masters()
            .iter()
            .find(|m| m.name == "Mevreauche")
            .unwrap();
        let (mut h, id) = town(m);
        let test = craft::test_item(Craft::Smithing, 1).unwrap();
        let s = h.state.as_mut();
        s.crafts = Record::default().with(Craft::Smithing, 100, 0);
        assert!(s.craft_give(test, 1) && s.craft_give(688, 1));
        assert!(send(&mut h, Command::SelectTarget(Some(id))));
        send(
            &mut h,
            Command::Trade {
                offer: [(688, 1), (0, 0), (0, 0), (0, 0)],
            },
        );
        assert_eq!(event(&h).0, 626);
        assert_eq!(h.state.crafts.rank(Craft::Smithing), 0);
        assert_eq!((h.state.craft_held(test), h.state.craft_held(688)), (1, 1));
        while h.state.conversation.is_open() {
            assert!(send(&mut h, Command::Interact));
        }
        assert!(send(
            &mut h,
            Command::Trade {
                offer: [(test, 1), (0, 0), (0, 0), (0, 0)],
            }
        ));
        assert_eq!(event(&h).0, 627);
        assert_eq!(h.state.crafts.rank(Craft::Smithing), 1);
        assert_eq!(h.state.craft_held(test), 0);
    }
}
