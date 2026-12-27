//! Developer-only grants, for testing what a character must otherwise
//! earn first (ENGINE-AUTHORED; not part of the game).
//!
//! They are off unless the running process turns them on ([`enable`]: the
//! viewer does when it is started with `FFXI_DEBUG_GRANTS=1`). The host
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
    /// The character moved beside this actor of the current area (the
    /// chat finds it by name: `/debug npc NAME`).
    Near(u32),
    /// The character moved to this place of the area, in whole metres (east,
    /// up, north), on the ground there.
    At([i16; 3]),
    /// Into the Mog House through this town's first entrance.
    Mog,
}
impl Grant {
    /// The eight request bytes: the kind, its operands, zeros.
    pub fn encode(self) -> [u8; 8] {
        let mut bytes = [0; 8];
        match self {
            Self::Licence => bytes[0] = 0,
            Self::Trust => bytes[0] = 1,
            Self::Gil => bytes[0] = 2,
            Self::Ride => bytes[0] = 3,
            Self::Level(level) => bytes[..2].copy_from_slice(&[4, level]),
            Self::Item { id, count } => {
                let id = id.to_le_bytes();
                bytes[..4].copy_from_slice(&[5, id[0], id[1], count]);
            }
            Self::Near(actor) => {
                bytes[0] = 6;
                bytes[4..].copy_from_slice(&actor.to_le_bytes());
            }
            Self::Mog => bytes[0] = 7,
            Self::At(at) => {
                bytes[0] = 8;
                for (b, v) in bytes[2..].as_chunks_mut::<2>().0.iter_mut().zip(at) {
                    *b = v.to_le_bytes();
                }
            }
        }
        bytes
    }
    /// The grant of eight request bytes, canonical ones only.
    pub fn decode(bytes: [u8; 8]) -> Option<Self> {
        let grant = match bytes {
            [0, 0, 0, 0, 0, 0, 0, 0] => Self::Licence,
            [1, 0, 0, 0, 0, 0, 0, 0] => Self::Trust,
            [2, 0, 0, 0, 0, 0, 0, 0] => Self::Gil,
            [3, 0, 0, 0, 0, 0, 0, 0] => Self::Ride,
            [4, level @ 1..=99, 0, 0, 0, 0, 0, 0] => Self::Level(level),
            [5, a, b, count @ 1..=ITEM_COUNT, 0, 0, 0, 0] if (a, b) != (0, 0) => Self::Item {
                id: u16::from_le_bytes([a, b]),
                count,
            },
            [6, 0, 0, 0, a, b, c, d] if (a, b, c, d) != (0, 0, 0, 0) => {
                Self::Near(u32::from_le_bytes([a, b, c, d]))
            }
            [7, 0, 0, 0, 0, 0, 0, 0] => Self::Mog,
            [8, 0, a, b, c, d, e, f] => Self::At([
                i16::from_le_bytes([a, b]),
                i16::from_le_bytes([c, d]),
                i16::from_le_bytes([e, f]),
            ]),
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
            "mog" => Self::Mog,
            "at" => {
                let mut next = || parts.next()?.parse().ok();
                Self::At([next()?, next()?, next()?])
            }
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
            Self::Near(_) => "no such actor here, or no footing beside it",
            Self::At(_) => "no footing there, or you are not free to go",
            Self::Mog => "no Mog House entrance here, or you are not free to go",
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
            Self::Near(_) => "Debug: you are moved beside them.",
            Self::At(_) => "Debug: you are moved.",
            Self::Mog => "Debug: you enter your Mog House.",
        }
    }
}

/// The chat line listing the commands (`warp` is the viewer's own).
pub const LIST: &str =
    "/debug licence | trust | gil | ride | level N | item ID [COUNT] | warp AREA | npc NAME | at X Y Z | mog";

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
            (Grant::At([-133, -2, 512]), "at -133 -2 512"),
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
            "at 1 2",
            "at 1 2 40000",
        ] {
            assert_eq!(Grant::parse(words), None, "{words}");
        }
        // The chat finds an actor by name; the grant carries its id.
        let near = Grant::Near(0x010e_6001);
        assert_eq!(Grant::decode(near.encode()), Some(near));
        assert_eq!(Grant::decode(Grant::Mog.encode()), Some(Grant::Mog));
        assert_eq!(Grant::parse("mog"), Some(Grant::Mog));
        assert_eq!(Grant::parse("npc someone"), None);
        for head in [
            [0, 1, 0, 0],
            [4, 0, 0, 0],
            [4, 30, 1, 0],
            [5, 0, 0, 1],
            [6, 1, 0, 0],
            [7, 1, 0, 0],
            [8, 1, 0, 0],
            [9, 0, 0, 0],
        ] {
            let mut bytes = [0; 8];
            bytes[..4].copy_from_slice(&head);
            assert_eq!(Grant::decode(bytes), None, "{bytes:?}");
        }
        assert_eq!(Grant::decode([6, 0, 0, 0, 0, 0, 0, 0]), None);
        assert_eq!(Grant::decode([0, 0, 0, 0, 1, 0, 0, 0]), None);
    }
}
