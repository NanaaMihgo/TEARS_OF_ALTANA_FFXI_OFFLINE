//! The gates of two dungeons that are more than a door with a hold: the
//! Eldieme Necropolis' alternating gates and Garlaige Citadel's Banishing
//! Gates, and the two key items that open them for one person.
//!
//! What they do (LandSandBoat's zone scripts read as a behavioural
//! reference, no code of theirs; https://www.bg-wiki.com/ffxi/Magicked_astrolabe
//! and https://www.bg-wiki.com/ffxi/Pouch_of_weighted_stones for the facts
//! about the key items):
//!
//! - The Eldieme Necropolis has twenty gates in four groups of five. Two
//!   groups (Shiva's and Leviathan's) stand open while the other two (Odin's
//!   and Titan's) are shut; any of the eight switch plates turns all of them
//!   over. Whoever holds the Magicked Astrolabe opens a shut gate for eight
//!   seconds, from either side. Churano-Shurano of Windurst Waters sells it
//!   once for 10,000 gil.
//! - Garlaige Citadel's three Banishing Gates open while four people stand
//!   on a gate's four plates, or for whoever holds the Pouch of Weighted
//!   Stones: a moment after the talk, for fifteen seconds, from either side.
//!   The pouch lies at a ??? of the citadel's first map.
//!
//! ENGINE: the state of the gates lasts as long as the player stays in the
//! area (the other doors' rule). ENGINE: in place of four people on the
//! plates, the player and three living companions near the gate open it, for
//! the time the plates give; the inner side of a gate always opens, so
//! nobody is shut in.
//!
//! Which gate is which is read from the door tags (`crate::door_tags`): the
//! entities' ids differ between client versions.

/// The Eldieme Necropolis.
pub const ELDIEME: u16 = 195;
/// Garlaige Citadel.
pub const GARLAIGE: u16 = 200;
/// The Pouch of Weighted Stones (key item).
pub const POUCH: u16 = 1846;
/// The Magicked Astrolabe (key item).
pub const ASTROLABE: u16 = 2578;

/// How long the astrolabe holds a gate open.
pub const ASTROLABE_HOLD: u64 = 8 * 60;
/// From the talk to the gate's opening, with the pouch.
pub const POUCH_DELAY: u64 = 90;
/// How long the pouch holds a gate open.
pub const POUCH_HOLD: u64 = 15 * 60;
/// Companions who must stand near a Banishing Gate without the pouch.
pub const HELPERS: usize = 3;
/// How near.
pub const HELPER_RANGE: f32 = 12.;

/// Garlaige Citadel's ??? with the pouch (`content/lsb/quest-points.tsv`).
pub const POUCH_POINT: &str = "qm17";
/// Its own event and the answer that picks the pouch up.
pub const POUCH_EVENT: u16 = 23;
pub const PICKED_UP: i32 = 1;

/// Who sells the astrolabe: Churano-Shurano of Windurst Waters.
pub const SELLER: (u16, &str) = (238, "Churano-Shurano");
/// The offer, the offer after a refusal, and the talk once it is held.
pub const OFFER: u16 = 1080;
pub const OFFER_AGAIN: u16 = 1081;
pub const SOLD: u16 = 280;
/// What it costs.
pub const PRICE: u32 = 10_000;

/// Whether the seller's event ended in a purchase. The client's own script
/// ends with 1 for "yes"; an older one hands back the key item the server
/// named in between.
pub fn bought(option: i32) -> bool {
    option == 1 || option == i32::from(ASTROLABE)
}

/// What a door tag of these areas is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// An alternating gate; `even`: of the groups that stand open at first.
    Gate { even: bool },
    /// A switch plate.
    Plate,
    /// Banishing Gate 1, 2 or 3.
    Banishing(u8),
}

/// The part `tag` of `zone`; `None` for every other door.
pub fn part(zone: u16, tag: [u8; 4]) -> Option<Part> {
    let place = match tag[3] {
        d @ b'0'..=b'9' => d - b'0',
        l @ b'a'..=b'z' => l - b'a' + 10,
        _ => return None,
    };
    match (zone, &tag[..3], place) {
        // `_5f1` to `_5fk` go round the four groups.
        (ELDIEME, b"_5f", 1..=20) => Some(Part::Gate {
            even: (place - 1) % 2 == 0,
        }),
        (ELDIEME, b"_5f", 21..=28) => Some(Part::Plate),
        (GARLAIGE, b"_5k", _) => match tag[3] {
            b'0' => Some(Part::Banishing(1)),
            b'9' => Some(Part::Banishing(2)),
            b'i' => Some(Part::Banishing(3)),
            _ => None,
        },
        _ => None,
    }
}

/// Whether the part stands open (a plate: pressed) when the area is
/// entered.
pub fn open_at_first(zone: u16, tag: [u8; 4]) -> bool {
    matches!(
        part(zone, tag),
        Some(Part::Gate { even: true } | Part::Plate)
    )
}

/// Whether someone at `feet` stands on the outer side of Banishing Gate
/// `gate`, where its plates are; `centre` is the gate's own.
pub fn outside(gate: u8, centre: glam::Vec3, feet: glam::Vec3) -> bool {
    match gate {
        1 => feet.x < centre.x,
        2 => feet.z > centre.z,
        _ => feet.z < centre.z,
    }
}

/// How long Banishing Gate `gate` stays open for its four plates.
pub fn plate_hold(gate: u8) -> u64 {
    match gate {
        1 => 30 * 60,
        2 => 45 * 60,
        _ => 60 * 60,
    }
}

/// How many living companions stand near `player`.
pub fn helpers(
    player: glam::Vec3,
    career: crate::jobs::Career,
    party: &crate::party_battle::State,
) -> usize {
    career
        .party()
        .members()
        .filter(|m| {
            let actor = party.actor(*m);
            actor.hp > 0 && actor.placed && actor.position.distance(player) <= HELPER_RANGE
        })
        .count()
}

/// A line the gates say. The words shown are the install's, which the field
/// door bake keeps with the zone's doors (`asset_cache::field_doors`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Line {
    /// A Banishing Gate without the pouch.
    Wish,
    /// A Banishing Gate with it.
    Power,
    /// Banishing Gate 1, 2 or 3 opens for its plates.
    Opens(u8),
    /// And closes again.
    Closes(u8),
}

impl Line {
    pub const ALL: [Line; 8] = [
        Line::Wish,
        Line::Power,
        Line::Opens(1),
        Line::Opens(2),
        Line::Opens(3),
        Line::Closes(1),
        Line::Closes(2),
        Line::Closes(3),
    ];

    /// The lines of `zone`'s message file.
    pub fn of(zone: u16) -> &'static [Line] {
        if zone == GARLAIGE {
            &Self::ALL
        } else {
            &[]
        }
    }

    /// Its number in the field door cache.
    pub fn code(self) -> u8 {
        Self::ALL
            .iter()
            .position(|l| *l == self)
            .expect("every line is listed") as u8
    }

    pub fn from_code(code: u8) -> Option<Self> {
        Self::ALL.get(usize::from(code)).copied()
    }

    /// The engine's own wording, when the install's line was not found.
    pub fn engine(self) -> &'static str {
        match self {
            Self::Wish => {
                "The gate is too heavy. Something to weigh down its plates would open it."
            }
            Self::Power => "The weighted stones hold the gate's plates down. It opens.",
            Self::Opens(1) => "Banishing Gate #1 is opening.",
            Self::Opens(2) => "Banishing Gate #2 is opening.",
            Self::Opens(_) => "Banishing Gate #3 is opening.",
            Self::Closes(1) => "Banishing Gate #1 is closing.",
            Self::Closes(2) => "Banishing Gate #2 is closing.",
            Self::Closes(_) => "Banishing Gate #3 is closing.",
        }
    }

    /// Whether `shown`, a message of the zone as it reads, is this line: the
    /// words around the key item's name.
    pub fn is(self, shown: &str) -> bool {
        let gate = |n: u8| ["first", "second", "third"][usize::from(n.clamp(1, 3)) - 1];
        match self {
            Self::Wish => shown.starts_with("If only you had") && shown.contains("banishing gate"),
            Self::Power => {
                shown.starts_with("By the power of your") && shown.contains("gate opens")
            }
            Self::Opens(n) => {
                shown.starts_with(&format!("The {} banishing gate begins to open", gate(n)))
            }
            Self::Closes(n) => {
                shown.starts_with(&format!("The {} banishing gate starts to close", gate(n)))
            }
        }
    }
}

/// ENGINE: what the gate page and the refusal add about the companions.
pub const HELPERS_NEEDED: &str =
    "Three living companions near you can hold the gate's plates down with you.";
/// The seller's refusal, and the lines of a key item got.
pub const NO_GIL: &str = "You do not have enough gil.";
pub const GOT_POUCH: &str = "Obtained key item: Pouch of Weighted Stones.";
pub const GOT_ASTROLABE: &str = "Obtained key item: Magicked Astrolabe.";

/// What the gates keep while the player stays (never saved).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Session {
    /// The astrolabe was offered and refused (the seller's other offer).
    pub refused: bool,
    /// The Banishing Gates the companions opened, whose closing is told.
    pub helped: [bool; 3],
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::door_tags;

    #[test]
    fn the_table_s_gates_are_the_parts_of_their_kind() {
        let mut even = std::collections::BTreeMap::<&str, Vec<bool>>::new();
        for row in door_tags::zone(ELDIEME) {
            match part(ELDIEME, row.tag) {
                Some(Part::Gate { even: e }) => even.entry(&row.name).or_default().push(e),
                Some(Part::Plate) => {
                    assert!(
                        row.name.ends_with("Plate") && row.is_lever(),
                        "{}",
                        row.name
                    );
                    assert!(open_at_first(ELDIEME, row.tag));
                }
                other => assert!(other.is_none() && row.name == "Cermet Door", "{}", row.name),
            }
        }
        // Groups of five; the two that stand open are across from each
        // other.
        let open = |g: &str| even[g].clone();
        assert_eq!(even.len(), 4);
        assert_eq!(open("Shiva's Gate"), [true; 5]);
        assert_eq!(open("Leviathan's Gate"), [true; 5]);
        assert_eq!(open("Odin's Gate"), [false; 5]);
        assert_eq!(open("Titan's Gate"), [false; 5]);
        let gates: Vec<_> = door_tags::zone(GARLAIGE)
            .map(|r| part(GARLAIGE, r.tag))
            .collect();
        assert_eq!(gates, [1, 2, 3].map(|n| Some(Part::Banishing(n))));
        assert!(door_tags::zone(GARLAIGE).all(|r| !open_at_first(GARLAIGE, r.tag)));
        // The same tags elsewhere are plain doors.
        assert_eq!(part(196, *b"_5f1"), None);
        assert_eq!(part(GARLAIGE, *b"_5kr"), None);
    }

    #[test]
    fn lines_keep_their_number_and_know_their_words() {
        for (n, line) in Line::ALL.into_iter().enumerate() {
            assert_eq!(usize::from(line.code()), n);
            assert_eq!(Line::from_code(line.code()), Some(line));
        }
        assert_eq!(Line::from_code(8), None);
        assert!(Line::Opens(2).is("The second banishing gate begins to open."));
        assert!(!Line::Opens(1).is("The second banishing gate begins to open."));
        assert!(!Line::Closes(2).is("The second banishing gate begins to open."));
        assert!(Line::of(ELDIEME).is_empty());
    }

    #[test]
    fn a_gate_s_outer_side_is_where_its_plates_are() {
        let at = glam::Vec3::new(-201., 3., 220.);
        assert!(outside(1, at, glam::Vec3::new(-204., 0., 220.)));
        assert!(!outside(1, at, glam::Vec3::new(-198., 0., 220.)));
        let at = glam::Vec3::new(-100., 3., 81.);
        assert!(outside(2, at, glam::Vec3::new(-100., 0., 84.)));
        let at = glam::Vec3::new(-100., 3., 359.);
        assert!(outside(3, at, glam::Vec3::new(-100., 0., 356.)));
        assert!([1, 2, 3].map(plate_hold).is_sorted());
    }

    #[test]
    fn the_purchase_is_the_client_s_yes() {
        assert!(bought(1) && bought(2578));
        assert!(!bought(0) && !bought(2));
    }
}
