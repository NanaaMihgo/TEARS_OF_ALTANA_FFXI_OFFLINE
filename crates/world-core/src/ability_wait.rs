//! The session's ability wait (docs/SETTINGS.md, "Gameplay"): the player's
//! job abilities are ready again after a share of their normal recast. An
//! engine option (ENGINE-AUTHORED), 100 % by default.
//!
//! The recasts run down faster instead of starting shorter, so a save holds
//! ordinary values and the setting applies to a wait that has begun. An
//! ability whose record ties its recast to its effect (the paid windows of
//! Sentinel, Hasso and the like) waits at the normal pace while that effect
//! lasts. Two-hour and one-hour abilities, spells, companions and pets keep
//! their wait.

/// Take `extra` off a running recast. The last tick stays for the clock
/// itself, which also ends what depends on it.
pub(crate) fn cut<T>(recast: &mut T, extra: u32)
where
    T: Copy + Into<u32> + TryFrom<u32>,
{
    let now: u32 = (*recast).into();
    if now > 1 {
        if let Ok(left) = T::try_from(now.saturating_sub(extra).max(1)) {
            *recast = left;
        }
    }
}

/// One tick of the session's ability wait.
pub(crate) fn tick(state: &mut crate::authority::State) {
    let now = state.clock.ticks();
    let extra = state.session_rules.ability_wait_extra(now);
    if extra == 0 {
        return;
    }
    state.tactical.abilities.hasten(extra);
    state.support_abilities.hasten(extra);
    state.thf.hasten(extra);
    state.mnk_toolkit.hasten(extra);
    state.merits.hasten(extra);
    state.paladin.hasten(extra);
    state.dark_knight.hasten(extra);
    state.ranger.hasten(extra);
    state.samurai.hasten(extra);
    state.ninja_runtime.hasten(extra);
    state.dragoon.hasten(extra);
    state.beastmaster.hasten(extra);
    state.summoner.hasten(extra);
    state.corsair_roll.hasten(extra);
    state.dancer_state.hasten(extra);
    state.scholar_state.hasten(extra);
    state.blue_book.hasten(extra);
    state.puppetmaster.hasten(extra);
    state.post75_abilities.hasten(extra);
    state.steal.hasten(extra);
    state.bard_runtime.hasten(extra);
    state.expansion.hasten(extra, now);
}
