//! What a spell asks of the player's other actions: a swing in progress
//! gives way to it, and the next spell waits a moment after it.
use super::*;

/// The time after a finished spell before the next one can start: the
/// client's casting animation, which LandSandBoat holds a caster in
/// (`sql/spell_list.sql`, `animationTime`: 2000 ms for every player spell).
pub(super) const AFTER: u16 = 120;

/// The player's casting, watched from tick to tick. Never saved: a loaded
/// character may cast at once.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Aftercast {
    casting: bool,
    left: u16,
}

impl State {
    /// Whether the player still recovers from the spell just finished.
    pub(super) fn after_cast(&self) -> bool {
        self.aftercast.left > 0
    }
}

/// One tick: a cast that has ended other than by interruption starts the
/// wait.
pub(super) fn tick(state: &mut State) {
    let casting = state.real_magic.cast().is_some()
        || state.dark_magic.cast().is_some()
        || state
            .bard_runtime
            .pending(crate::bard_music::Source::Player)
            .is_some();
    let ended = state.aftercast.casting && !casting;
    state.aftercast.casting = casting;
    if ended && state.real_magic.event() != crate::real_magic::Event::Interrupted {
        state.aftercast.left = AFTER;
    } else {
        state.aftercast.left = state.aftercast.left.saturating_sub(1);
    }
}

/// Why an ability has to wait for the swing in progress.
pub(super) const STRIKING: &str = "Striking";

/// A spell, song or summoning has begun: the swing in progress ends. One that had not landed
/// yet comes again as soon as the spell is done (ENGINE: the original's
/// swing lands at once, so there is nothing to interrupt).
pub(super) fn set_swing_aside(state: &mut State) {
    let casting = state.real_magic.cast().is_some()
        || state.dark_magic.cast().is_some()
        || state.magic.casting.is_some()
        || state.summoner.summon().is_some()
        || state
            .bard_runtime
            .pending(crate::bard_music::Source::Player)
            .is_some();
    if !casting {
        return;
    }
    if let Some(round) = state.practice.as_mut() {
        if round
            .player_swing
            .take()
            .is_some_and(|elapsed| elapsed < 15)
        {
            round.cooldown = 0;
        }
    }
}
