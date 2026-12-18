//! Combat presentation the client works out on its own, from the actor
//! state a server would send: a companion's engagement (the weapon draw and
//! stow, played by the body's own battle bank) and the appearing fade
//! (`pop0`) of an actor that comes back after a defeat. Presentation only:
//! nothing here reaches the host or saves.
use asset_cache::body_appear::Appear;
use std::collections::{HashMap, HashSet};

/// Whether a companion is drawn engaged: the player is engaged, the
/// companion stands in the party and is alive. ENGINE-AUTHORED: the host
/// keeps no engagement flag per companion; the companions fight the
/// player's target (`world_core::party_battle`), so they engage with the
/// player, as a party in the original engages with its leader.
pub fn companion_engaged(player_engaged: bool, seated: bool, hp: u16) -> bool {
    player_engaged && seated && hp > 0
}

/// The appearing fades in progress. The client plays `pop0` on an actor the
/// server spawns with a "pop" spawn kind (another kind plays `pop1`); the
/// engine's equivalent is a field monster that returns from its respawn
/// wait.
#[derive(Debug)]
pub struct Appearing {
    timeline: Appear,
    /// Actors hidden by a defeat the last time they were observed.
    hidden: HashSet<u32>,
    /// Ticks since each appearing actor's `pop0` started.
    playing: HashMap<u32, f32>,
}

impl Default for Appearing {
    fn default() -> Self {
        Self {
            timeline: Appear::standard(),
            hidden: HashSet::new(),
            playing: HashMap::new(),
        }
    }
}

impl Appearing {
    /// Observe actor `id` this frame: whether it is hidden because it was
    /// defeated (waiting to respawn) and whether it is drawn. An actor drawn
    /// again after such a wait starts its fade; one that came back out of
    /// sight does not (its draw-distance fade shows it). Advances the fade by `ticks`
    /// (host ticks, 60 per second; 0 while paused) and returns the opacity
    /// while it plays, `Some(1.)` on the frame it ends (so the caller puts
    /// the body back to whole) and `None` otherwise.
    pub fn step(
        &mut self,
        id: u32,
        hidden_by_defeat: bool,
        drawn: bool,
        ticks: f32,
    ) -> Option<f32> {
        if hidden_by_defeat {
            self.hidden.insert(id);
            self.playing.remove(&id);
            return None;
        }
        if self.hidden.remove(&id) && drawn {
            self.playing.insert(id, 0.);
            return Some(self.timeline.alpha(0.));
        }
        let age = self.playing.get_mut(&id)?;
        if ticks.is_finite() && ticks > 0. {
            *age += ticks;
        }
        let age = *age;
        if age >= f32::from(self.timeline.length()) || !drawn {
            self.playing.remove(&id);
            return Some(1.);
        }
        Some(self.timeline.alpha(age))
    }
    /// Whether actor `id`'s fade is playing.
    #[cfg(test)]
    pub fn playing(&self, id: u32) -> bool {
        self.playing.contains_key(&id)
    }
    /// Forget everything (a new area or session).
    pub fn clear(&mut self) {
        self.hidden.clear();
        self.playing.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn companions_engage_with_the_player() {
        assert!(companion_engaged(true, true, 1));
        assert!(!companion_engaged(false, true, 1));
        assert!(!companion_engaged(true, false, 1));
        assert!(!companion_engaged(true, true, 0));
    }

    #[test]
    fn a_respawn_fades_in_over_the_pop0_timeline() {
        let mut a = Appearing::default();
        // Alive and drawn from the start: nothing plays.
        assert_eq!(a.step(1, false, true, 1.), None);
        // Defeated and hidden, then drawn again: the fade starts clear.
        assert_eq!(a.step(1, true, false, 1.), None);
        assert_eq!(a.step(1, true, false, 1.), None);
        assert_eq!(a.step(1, false, true, 1.), Some(0.));
        assert!(a.playing(1));
        // Clear for the first ticks, then rising.
        assert_eq!(a.step(1, false, true, 3.), Some(0.));
        let mid = a.step(1, false, true, 44.).unwrap();
        assert!(mid > 0.4 && mid < 0.6, "{mid}");
        // Paused: no change.
        assert_eq!(a.step(1, false, true, 0.), Some(mid));
        // Ends whole, once, then nothing.
        assert_eq!(a.step(1, false, true, 100.), Some(1.));
        assert!(!a.playing(1));
        assert_eq!(a.step(1, false, true, 1.), None);
    }

    #[test]
    fn a_body_still_drawn_does_not_fade() {
        let mut a = Appearing::default();
        // A corpse that stays drawn and rises (a reraise) is not hidden.
        assert_eq!(a.step(2, false, true, 1.), None);
        assert_eq!(a.step(2, false, true, 1.), None);
        // Back out of sight: no fade when it comes into view later.
        assert_eq!(a.step(4, true, false, 1.), None);
        assert_eq!(a.step(4, false, false, 1.), None);
        assert_eq!(a.step(4, false, true, 1.), None);
        // Back in sight: the fade plays.
        assert_eq!(a.step(3, true, false, 1.), None);
        assert_eq!(a.step(3, false, true, 1.), Some(0.));
        // Leaving the scene mid-fade ends it whole.
        assert_eq!(a.step(3, false, false, 1.), Some(1.));
        assert!(!a.playing(3));
    }
}
