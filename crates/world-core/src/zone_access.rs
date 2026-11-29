//! The one gate every way into an area asks (re751's teleports and re750's
//! walking [S] lock share it, re752).
//!
//! Wings of the Goddess areas (the "[S]" past) are locked until the
//! character holds the Pure White Feather, which examining a Cavernous Maw
//! grants (`shadowreign`, re750). Walking crossings
//! (`shadowreign::passage_blocker`) and teleports (Home Points, Survival
//! Guides, outpost warps and the defeat return to a set home point,
//! [`entry_blocker`]) both ask [`past_blocker`]; the menus show its reason
//! instead of the warp.
use crate::key_items::{KeyItem, KeyItems};

/// What a refused way into the past says (walking or teleport).
pub const LOCKED: &str =
    "A mysterious force bars the way into the past. Examine a Cavernous Maw first.";

/// Whether `area` (an area ordinal) is a Wings of the Goddess past area.
/// The [S] areas are ordinals 80-99 (the three nations' past cities and
/// their regions), the past Beaucedine, Xarcabard and Castle Zvahl (136-138,
/// 155 and the Throne Room 156), the past Garlaige Citadel (164), Crawlers'
/// Nest (171), The Eldieme Necropolis (175) and the Walk of Echoes (182).
pub fn is_past(area: u16) -> bool {
    matches!(area, 80..=99 | 136..=138 | 155 | 156 | 164 | 171 | 175 | 182)
}

/// Whether a character holding `keys` has done the Cavernous Maw unlock.
pub fn past_unlocked_by(keys: &KeyItems) -> bool {
    keys.has(KeyItem::PureWhiteFeather)
}

/// Whether the character may enter the [S] areas: it holds the Pure White
/// Feather (re750's unlock).
pub fn past_unlocked(state: &crate::authority::State) -> bool {
    past_unlocked_by(&state.key_items)
}

/// The shared decision: why a character holding `keys` may not go from
/// area `from` (`None` for a teleport, which may start anywhere) into area
/// `to`. Only the past is gated, and a walk from one past area into another
/// or back to the present is always open.
pub fn past_blocker(from: Option<u16>, to: u16, keys: &KeyItems) -> Option<&'static str> {
    (is_past(to) && !from.is_some_and(is_past) && !past_unlocked_by(keys)).then_some(LOCKED)
}

/// Why a teleport may not carry this character into `area`, or `None` when it
/// may. The gate for every teleport destination.
pub fn entry_blocker(area: u16, state: &crate::authority::State) -> Option<&'static str> {
    // re803: Abyssea asks main level 30 (its maws are its only way in).
    if crate::abyssea::is_abyssea(area) && state.warp_level() < crate::abyssea::LEVEL {
        return Some(ABYSSEA_LEVEL);
    }
    past_blocker(None, area, &state.key_items)
}

/// re803: what a refused way into Abyssea says.
pub const ABYSSEA_LEVEL: &str = "Requires level 30";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_past_areas_are_the_wings_of_the_goddess_ordinals() {
        for area in [80, 87, 94, 99, 136, 137, 138, 155, 156, 164, 171, 175, 182] {
            assert!(is_past(area), "{area}");
        }
        for area in [79, 100, 135, 139, 154, 157, 230, 231, 241, 26] {
            assert!(!is_past(area), "{area}");
        }
    }

    #[test]
    fn walking_and_teleports_share_the_feather_gate() {
        let mut keys = KeyItems::default();
        assert_eq!(past_blocker(None, 80, &keys), Some(LOCKED));
        assert_eq!(past_blocker(Some(230), 80, &keys), Some(LOCKED));
        assert_eq!(past_blocker(Some(80), 230, &keys), None);
        assert_eq!(past_blocker(Some(80), 81, &keys), None);
        assert_eq!(past_blocker(None, 230, &keys), None);
        keys.grant(KeyItem::PureWhiteFeather);
        assert_eq!(past_blocker(None, 80, &keys), None);
        assert_eq!(past_blocker(Some(230), 80, &keys), None);
    }
}
