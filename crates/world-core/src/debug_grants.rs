//! Developer-only grants, for testing what a character must otherwise
//! earn first (ENGINE-AUTHORED; not part of the game).
//!
//! They are off unless the running process turns them on ([`enable`]: the
//! viewer does when it is started with `FFXI_DEBUG_GAMEPLAY=1`). The host
//! refuses [`crate::authority::Command::DebugGrant`] otherwise, so a
//! normal game cannot reach them. A grant changes the character like any
//! other play does, and a save made afterwards keeps it.
use std::sync::atomic::{AtomicBool, Ordering};

static ENABLED: AtomicBool = AtomicBool::new(false);

/// Turn the grants on for this process.
pub fn enable() {
    ENABLED.store(true, Ordering::Relaxed);
}
pub fn enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

/// ENGINE: the gil [`Grant::Gil`] adds.
pub const GIL: u32 = 10_000;
/// ENGINE: the most of an item one [`Grant::Item`] gives.
pub const ITEM_COUNT: u8 = 99;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grant {
    /// The Chocobo License, which the stables ask for.
    Licence,
    /// The first Trust spell, learned.
    Trust,
    /// [`GIL`] gil.
    Gil,
    /// A chocobo ride, started where the character stands.
    Ride,
    /// The main job raised to this level (never lowered).
    Level(u8),
    /// An item by its id, this many (1 to [`ITEM_COUNT`]).
    Item { id: u16, count: u8 },
}
impl Grant {
    /// The four request bytes: the kind, then its operands.
    pub fn encode(self) -> [u8; 4] {
        match self {
            Self::Licence => [0, 0, 0, 0],
            Self::Trust => [1, 0, 0, 0],
            Self::Gil => [2, 0, 0, 0],
            Self::Ride => [3, 0, 0, 0],
            Self::Level(level) => [4, level, 0, 0],
            Self::Item { id, count } => {
                let id = id.to_le_bytes();
                [5, id[0], id[1], count]
            }
        }
    }
    /// The grant of four request bytes, canonical ones only.
    pub fn decode(bytes: [u8; 4]) -> Option<Self> {
        let grant = match bytes {
            [0, 0, 0, 0] => Self::Licence,
            [1, 0, 0, 0] => Self::Trust,
            [2, 0, 0, 0] => Self::Gil,
            [3, 0, 0, 0] => Self::Ride,
            [4, level @ 1..=99, 0, 0] => Self::Level(level),
            [5, a, b, count @ 1..=ITEM_COUNT] if (a, b) != (0, 0) => Self::Item {
                id: u16::from_le_bytes([a, b]),
                count,
            },
            _ => return None,
        };
        Some(grant)
    }
    /// The grant of the words after `/debug` in chat (`licence`, `trust`,
    /// `gil`, `ride`, `level 30`, `item 4096 12`).
    pub fn parse(words: &str) -> Option<Self> {
        let mut parts = words.split_whitespace();
        let head = parts.next()?.to_ascii_lowercase();
        let grant = match head.as_str() {
            "licence" | "license" => Self::Licence,
            "trust" => Self::Trust,
            "gil" => Self::Gil,
            "ride" => Self::Ride,
            "level" => Self::Level(parts.next()?.parse().ok()?),
            "item" => Self::Item {
                id: parts.next()?.parse().ok()?,
                count: match parts.next() {
                    Some(count) => count.parse().ok()?,
                    None => 1,
                },
            },
            _ => return None,
        };
        // Only what the host would take.
        (parts.next().is_none() && Self::decode(grant.encode()) == Some(grant)).then_some(grant)
    }
    /// What the grant does, for a refusal.
    pub fn about(self) -> &'static str {
        match self {
            Self::Licence => "the Chocobo License is already held",
            Self::Trust => "the first Trust spell is already learned",
            Self::Gil => "the purse is full",
            Self::Ride => "a ride cannot start now",
            Self::Level(_) => "the main job is already at that level or above, or cannot rise",
            Self::Item { .. } => "no such item, or no room for it",
        }
    }
    /// The log line of a grant given.
    pub fn line(self) -> &'static str {
        match self {
            Self::Licence => "Debug: you hold the Chocobo License.",
            Self::Trust => "Debug: you have learned the first Trust spell.",
            Self::Gil => "Debug: you receive 10,000 gil.",
            Self::Ride => "Debug: you mount a chocobo.",
            Self::Level(_) => "Debug: your main job's level is raised.",
            Self::Item { .. } => "Debug: you receive the item.",
        }
    }
}

/// The chat line listing the commands (`warp` is the viewer's own).
pub const LIST: &str =
    "/debug licence | trust | gil | ride | level N | item ID [COUNT] | warp AREA";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grants_round_trip_their_bytes_and_words() {
        let all = [
            (Grant::Licence, "licence"),
            (Grant::Trust, "trust"),
            (Grant::Gil, "gil"),
            (Grant::Ride, "ride"),
            (Grant::Level(30), "level 30"),
            (
                Grant::Item {
                    id: 4096,
                    count: 12,
                },
                "item 4096 12",
            ),
        ];
        for (grant, words) in all {
            assert_eq!(Grant::decode(grant.encode()), Some(grant));
            assert_eq!(Grant::parse(words), Some(grant), "{words}");
            assert!(!grant.about().is_empty() && grant.line().starts_with("Debug: "));
        }
        assert_eq!(Grant::parse(" LICENSE "), Some(Grant::Licence));
        assert_eq!(
            Grant::parse("item 4096"),
            Some(Grant::Item { id: 4096, count: 1 })
        );
        // Out of range, malformed or with words left over: nothing.
        for words in [
            "",
            "level",
            "level 0",
            "level 100",
            "level x",
            "item",
            "item 0",
            "item 4096 0",
            "item 4096 100",
            "gil 5",
            "warp bastok",
            "mission",
        ] {
            assert_eq!(Grant::parse(words), None, "{words}");
        }
        for bytes in [
            [0, 1, 0, 0],
            [4, 0, 0, 0],
            [4, 30, 1, 0],
            [5, 0, 0, 1],
            [6, 0, 0, 0],
        ] {
            assert_eq!(Grant::decode(bytes), None, "{bytes:?}");
        }
    }
}
