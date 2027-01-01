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

/// Ninjutsu, Blue Magic and helices on an enemy, whose rules strike the
/// running fight's target.
impl State {
    /// Why such a cast has nobody to strike; `None` with a fight running, and
    /// with an enemy selected within `range` that the cast would begin one
    /// with, as every other spell does.
    pub(super) fn hostile_cast_blocker(&self, range: f32) -> Option<&'static str> {
        if self.combat_target().is_some() {
            return None;
        }
        self.real_damage_target_blocker(range)
    }
}
impl Authority {
    /// Such a cast is paid: the fight with its target begins, or turns to the
    /// selected enemy when that one is in it already.
    pub(super) fn meet_cast_target(&mut self) -> Result<(), String> {
        let s = &self.state;
        let Some(target) = s.attack_opponent() else {
            return Ok(());
        };
        let fighting = s.combat_target();
        if fighting == Some(target.npc_id())
            || fighting.is_some() && !s.battle_group.contains(target.npc_id())
        {
            return Ok(());
        }
        self.start_encounter(target)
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

/// Why an action has to wait for the swing in progress.
pub(super) const STRIKING: &str = "Striking";
/// Why an action has to wait for the player to stand still.
pub(super) const MOVING: &str = "Stop moving first";

/// A job ability is used on the run, as in the original: the run stands
/// aside while the command is judged ([`resume_run`] puts it back).
pub(super) fn pause_run(authority: &mut Authority) -> (Vec2, bool) {
    (
        std::mem::replace(&mut authority.movement, Vec2::ZERO),
        std::mem::replace(&mut authority.state.moving, false),
    )
}
pub(super) fn resume_run(authority: &mut Authority, (movement, moving): (Vec2, bool)) {
    authority.movement = movement;
    authority.state.moving = moving;
}
/// The authority a job ability refused during the player's own swing is
/// tried from again: with the swing set aside, as a spell sets it aside.
/// `None` without a swing.
pub(super) fn hands_free(refused: &Authority) -> Option<Authority> {
    refused
        .state
        .practice
        .filter(|r| r.player_swing.is_some())?;
    let mut next = refused.clone();
    drop_swing(&mut next.state);
    Some(next)
}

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
    drop_swing(state);
}
fn drop_swing(state: &mut State) {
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
