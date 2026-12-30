//! The banner that tells a gained nation rank: "R A N K  3", large, in the
//! middle of the picture, once the mission's cutscenes are over. The install
//! holds no such presentation that was found, so it is ENGINE-AUTHORED.

/// How long the banner stands (host ticks; ENGINE).
const SHOWN: u64 = 6 * 60;

#[derive(Default)]
pub struct RankBanner {
    /// The character, their nation and the rank last seen.
    seen: Option<(String, u8, u8)>,
    /// A gained rank, and when its banner opened.
    gained: Option<(u8, Option<u64>)>,
}

impl RankBanner {
    /// The banner's text this frame. `busy`: a cutscene plays or is about to,
    /// so a gained rank waits. Another character's rank, or another nation's,
    /// is no gain. `rank`: the nation and the rank in it.
    pub fn shown(
        &mut self,
        character: Option<&str>,
        rank: Option<(u8, u8)>,
        busy: bool,
        ticks: u64,
    ) -> Option<String> {
        let (nation, rank) = rank?;
        let character = character.unwrap_or_default();
        match &mut self.seen {
            Some((name, of, last)) if name == character && *of == nation => {
                if rank > *last {
                    self.gained = Some((rank, None));
                } else if rank < *last {
                    // An older save was loaded.
                    self.gained = None;
                }
                *last = rank;
            }
            seen => {
                *seen = Some((character.to_owned(), nation, rank));
                self.gained = None;
            }
        }
        let (gained, opened) = self.gained.as_mut()?;
        if busy {
            return None;
        }
        let since = *opened.get_or_insert(ticks);
        if ticks < since || ticks - since >= SHOWN {
            self.gained = None;
            return None;
        }
        Some(format!("R A N K   {gained}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_gained_rank_shows_after_the_cutscene_and_goes() {
        let mut b = RankBanner::default();
        assert_eq!(b.shown(Some("A"), Some((1, 2)), false, 0), None);
        // The rank is gained while the scene plays: it waits for its end.
        assert_eq!(b.shown(Some("A"), Some((1, 3)), true, 10), None);
        assert_eq!(b.shown(Some("A"), Some((1, 3)), true, 9000), None);
        let text = Some("R A N K   3".to_owned());
        assert_eq!(b.shown(Some("A"), Some((1, 3)), false, 9001), text);
        assert_eq!(b.shown(Some("A"), Some((1, 3)), false, 9000 + SHOWN), text);
        assert_eq!(b.shown(Some("A"), Some((1, 3)), false, 9001 + SHOWN), None);
        assert_eq!(b.shown(Some("A"), Some((1, 3)), false, 20000), None);
        // Another nation's rank is no gain.
        assert_eq!(b.shown(Some("A"), Some((2, 6)), false, 20000), None);
        // Another character, and an older save, gain nothing.
        assert_eq!(b.shown(Some("B"), Some((1, 5)), false, 20001), None);
        assert_eq!(b.shown(Some("B"), Some((1, 4)), false, 20002), None);
    }
}
