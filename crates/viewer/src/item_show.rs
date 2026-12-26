//! An item used, shown on the player: the body takes it out and releases it
//! (`asset_cache::body_shows::Show::UseItem`), and a scroll's light plays
//! from the release (`asset_cache::action_effects::item_use`).
//!
//! ENGINE: the host has already used the item (a scroll is learned at once),
//! so the show follows the result. Moving ends it.
use asset_cache::action_effects::item_use::Scroll;
use world_core::authority::{Command, CraftIntent};
use world_core::job_content::StarterScroll;

/// An item the host has just used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Used {
    Scroll(Scroll),
    /// Food or a medicine: the body alone.
    Other,
}
impl Used {
    /// What a command the host accepted used, if anything.
    pub fn of(command: &Command) -> Option<Self> {
        // The spell scrolls' own numbers go by item id.
        let spell = |item: u32| match item {
            4607 | 4752..=4848 | 4851..=4927 => Scroll::BlackMagic,
            _ => Scroll::WhiteMagic,
        };
        Some(match command {
            Command::LearnRealScroll(s) => Self::Scroll(spell(*s as u32)),
            Command::LearnScroll(StarterScroll::Healing) | Command::LearnPaladinReprisal => {
                Self::Scroll(Scroll::WhiteMagic)
            }
            Command::LearnScroll(StarterScroll::Elemental) | Command::LearnDarkScroll(_) => {
                Self::Scroll(Scroll::BlackMagic)
            }
            Command::LearnNinjutsu(_) => Self::Scroll(Scroll::Ninjutsu),
            Command::LearnBardSong(_) => Self::Scroll(Scroll::Song),
            Command::Craft(CraftIntent::Use(_)) => Self::Other,
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ItemShow {
    started: u64,
    /// The release and the end of the body's motion, in ticks into the show
    /// (`None`: the body cannot show it; the light plays at once).
    body: Option<(u16, u16)>,
    light: Option<Scroll>,
}
impl ItemShow {
    pub fn new(used: Used, now: u64, body: Option<(u16, u16)>) -> Self {
        Self {
            started: now,
            body,
            light: match used {
                Used::Scroll(s) => Some(s),
                Used::Other => None,
            },
        }
    }
    /// The show is over (or the clock went back under it).
    pub fn done(&self, now: u64) -> bool {
        now.checked_sub(self.started)
            .is_none_or(|t| t >= self.body.map_or(1, |(_, end)| u64::from(end)))
    }
    /// The scroll's light, once, when it is due.
    pub fn light(&mut self, now: u64) -> Option<Scroll> {
        let release = self.body.map_or(0, |(release, _)| u64::from(release));
        (now.checked_sub(self.started)? >= release)
            .then(|| self.light.take())
            .flatten()
    }
    /// The ticks into the body's motion.
    pub fn body(&self, now: u64) -> Option<f32> {
        let (_, end) = self.body?;
        now.checked_sub(self.started)
            .filter(|t| *t < u64::from(end))
            .map(|t| t as f32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use world_core::spellbook::Scroll as Learned;

    #[test]
    fn a_scroll_is_held_then_lights_up_once() {
        let used = Used::of(&Command::LearnRealScroll(Learned::Stone)).unwrap();
        assert_eq!(used, Used::Scroll(Scroll::BlackMagic));
        assert_eq!(
            Used::of(&Command::LearnRealScroll(Learned::Cure)),
            Some(Used::Scroll(Scroll::WhiteMagic))
        );
        assert_eq!(Used::of(&Command::Engage), None);
        let mut show = ItemShow::new(used, 100, Some((127, 247)));
        assert_eq!(show.light(226), None);
        assert_eq!(show.light(227), Some(Scroll::BlackMagic));
        assert_eq!(show.light(228), None);
        assert_eq!(show.body(346), Some(246.));
        assert!(!show.done(346) && show.done(347) && show.done(99));
        // Without the body's motion the light plays at once.
        let mut bare = ItemShow::new(used, 100, None);
        assert_eq!(bare.light(100), Some(Scroll::BlackMagic));
        assert_eq!(bare.body(100), None);
        assert!(bare.done(101));
        // Food has no light of its own here.
        assert_eq!(ItemShow::new(Used::Other, 0, None).light(0), None);
    }
}
