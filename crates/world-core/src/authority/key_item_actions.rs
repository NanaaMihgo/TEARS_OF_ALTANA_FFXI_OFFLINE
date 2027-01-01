//! Every key item gained is told in the log.
//!
//! Key items come from many places (missions, quests, treasure, desks), and
//! most of them say so themselves. This looks at what the character holds
//! whenever the world runs: a key item that is new and that no line since
//! has named gets the area's own line ([`Kind::KeyItemObtained`],
//! `crate::activity_lines`).
use super::*;
use crate::battle::Kind;
use crate::key_items::{Held, KeyItems};

/// What was held at the last look, and the log's place then. Session only:
/// a restored character's key items are history.
#[derive(Clone, Copy)]
pub(super) struct Seen {
    own: KeyItems,
    quest: [u8; crate::quest_log::KEY_BYTES],
    sequence: u64,
}

fn look(state: &State) -> Seen {
    Seen {
        own: state.key_items,
        quest: state.quest_log.key_bits(),
        sequence: state.battle.entries().back().map_or(0, |e| e.sequence + 1),
    }
}

/// Tells the key items gained since the last look. While a dialogue is open
/// it waits, so that the line comes after it; so it does for Garlaige's
/// pouch, which is only the character's once its event is answered.
pub(super) fn tell(state: &mut State, seen: &mut Option<Seen>) {
    let asked = state
        .event_answer
        .as_ref()
        .is_some_and(|p| p.otherwise == crate::event_answer::Otherwise::Pouch);
    if state.paused || state.conversation.is_open() || asked {
        if seen.is_none() {
            *seen = Some(look(state));
        }
        return;
    }
    let now = look(state);
    let Some(before) = seen.replace(now) else {
        return;
    };
    if before.own == now.own && before.quest == now.quest {
        return;
    }
    let zone = state.area.as_ref().map_or(0, |a| a.binding().area_ordinal);
    let own = state
        .key_items
        .held()
        .filter(|k| !before.own.has(*k))
        .map(Held::Own);
    let quest = state
        .quest_log
        .keys()
        .filter(|k| before.quest[usize::from(k / 8)] >> (k % 8) & 1 == 0)
        .map(Held::Quest);
    let mut told: Vec<String> = state
        .battle
        .entries()
        .iter()
        .filter(|e| e.sequence >= before.sequence)
        .map(|e| e.kind.line().to_lowercase())
        .collect();
    for key in own.chain(quest).collect::<Vec<_>>() {
        let name = key.name().to_lowercase();
        if told.iter().any(|l| l.contains(&name)) {
            continue;
        }
        // One key item may stand in both records.
        told.push(name);
        state
            .battle
            .push(state.clock.ticks(), Kind::KeyItemObtained { zone, key });
    }
    *seen = Some(look(state));
}

#[cfg(test)]
mod tests {
    use super::*;
    fn lines(h: &Authority) -> Vec<String> {
        let entries = h.state.battle.entries().iter();
        entries
            .map(|e| e.kind.line())
            .filter(|l| l.contains("key item"))
            .collect()
    }
    fn step(h: &mut Authority) {
        h.advance(1. / 60.).unwrap();
    }
    #[test]
    fn a_key_item_gained_without_a_word_is_told_once() {
        let mut h = super::bard_actions::tests::enfeebling_fixture(5, true, false, false);
        assert!(h.state.quest_log.give_key(crate::rov::RHAPSODY_IN_UMBER));
        step(&mut h);
        assert!(lines(&h).is_empty(), "held before: history");
        assert!(h.state.quest_log.give_key(crate::rov::RHAPSODY_IN_WHITE));
        step(&mut h);
        step(&mut h);
        assert_eq!(lines(&h), ["Obtained key item: Rhapsody in White."]);
        let kind = h.state.battle.entries().back().unwrap().kind;
        // The area's own message words it, where the install has it.
        let own = crate::activity_lines::original(&Kind::KeyItemObtained {
            zone: 252,
            key: Held::Quest(crate::rov::RHAPSODY_IN_WHITE),
        });
        assert!(own.is_some());
        assert!(matches!(kind, Kind::KeyItemObtained { .. }));
        // One a mission's own line names is not told twice.
        assert!(h.state.quest_log.give_key(crate::rov::RHAPSODY_IN_AZURE));
        h.state.battle.push(
            1,
            Kind::Rhapsodies(crate::rov::Log::Obtained(crate::rov::RHAPSODY_IN_AZURE)),
        );
        step(&mut h);
        assert_eq!(lines(&h).len(), 2);
        // The other record's too.
        let feather = crate::key_items::KeyItem::PureWhiteFeather;
        assert!(h.state.key_items.grant(feather));
        step(&mut h);
        assert!(lines(&h)[2].contains(feather.label()));
    }
}
