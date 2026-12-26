//! The effect of a scroll being used.
//!
//! The original presents an item with the item effect file of its animation
//! number (file-table slot 4912 + the number); each scroll file holds one
//! scheduler, `main`, which starts as the body releases the item.
//!
//! An entry is that scheduler for one PC body, keyed in the
//! presentation-only [`ITEM_USE_CATEGORY`] by the animation number.
use super::{bake_event_bank, Entry, Key, ITEM_USE_CATEGORY};
use formats::pc_tables::LookRace;
use std::path::Path;

const FIRST_FILE: u16 = 4912;

// SOURCE: LandSandBoat sql/item_usable.sql (animation of the spell scrolls)
//   at commit 8b86eb22dfce75f4883a133f148a729abe9c16f4.
// LICENSE: GPL-3.0 (see NOTICE).
// Modified: reduced to the four numbers the spell scrolls use.
/// A spell scroll's kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scroll {
    WhiteMagic = 11,
    BlackMagic = 12,
    Ninjutsu = 14,
    Song = 15,
}
impl Scroll {
    pub const ALL: [Self; 4] = [
        Self::WhiteMagic,
        Self::BlackMagic,
        Self::Ninjutsu,
        Self::Song,
    ];
}

/// The file an animation number's entry is baked from.
pub(super) fn file(action: u16) -> Option<u32> {
    Scroll::ALL
        .iter()
        .any(|s| *s as u16 == action)
        .then(|| u32::from(FIRST_FILE + action))
}

pub fn key(scroll: Scroll, race: LookRace) -> Key {
    Key {
        category: ITEM_USE_CATEGORY,
        action: scroll as u16,
        race: race as u8,
    }
}

/// Bake one scroll's effect for one body.
pub fn bake(
    root: &Path,
    race: LookRace,
    scroll: Scroll,
) -> Result<(Entry, Vec<crate::original_emote_effect::Skipped>), String> {
    let key = key(scroll, race);
    // The body's movement file gives the semantic points.
    let skeleton = super::resource_slot(super::CAST_CATEGORY, 0, race, true)?;
    let (mut entry, skipped) =
        bake_event_bank(root, FIRST_FILE + key.action, race, skeleton, *b"main")?;
    entry.key = key;
    entry.animation = key.action;
    entry.validate()?;
    Ok((entry, skipped))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn owned_scroll_effects_bake_for_every_body() {
        assert_eq!(file(11), Some(4923));
        assert_eq!(file(13), None);
        let Some(root) = owned_tests::install() else {
            return;
        };
        let root = Path::new(&root);
        for race in LookRace::ALL {
            for scroll in Scroll::ALL {
                let (entry, _) =
                    bake(root, race, scroll).unwrap_or_else(|e| panic!("{race:?} {scroll:?}: {e}"));
                assert_eq!(entry.key, key(scroll, race));
                assert!(
                    !entry.particles.generators().is_empty() && !entry.sounds.is_empty(),
                    "{race:?} {scroll:?}"
                );
            }
        }
    }
}
