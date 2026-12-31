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

/// The recast ticks to take off beyond the ordinary one on tick `now` so
/// that a wait lasts `kept` percent: 0 at 100 %, 1 at 50 %, 9 at 10 %.
pub(crate) fn extra(kept: u8, now: u64) -> u32 {
    let kept = u64::from(kept.clamp(1, 100));
    let cut = 100 - kept;
    // Only the tick's place in a round of `kept` ticks matters.
    let now = now % kept;
    ((now + 1) * cut / kept - now * cut / kept) as u32
}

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

/// Take a merit's `less` ticks off a recast of `full` that has just begun.
/// Its own record writes the full wait at the use; the next tick, before any
/// other wait is worked out, comes here once.
pub(crate) fn begin<T>(recast: &mut T, full: u32, less: u32)
where
    T: Copy + Into<u32> + TryFrom<u32>,
{
    let now: u32 = (*recast).into();
    if less > 2 && now + 2 >= full {
        cut(recast, less);
    }
}

/// The abilities whose wait today is shorter than the one their own record
/// writes, in seconds: LandSandBoat's `abilities` table and BG-Wiki agree on
/// each. The records keep the older wait they were made with, so that every
/// save still reads; the clock starts at the wait of today instead.
const TODAY: [(&str, u32); 27] = [
    ("Focus", 120),
    ("Dodge", 120),
    ("Chakra", 180),
    ("Holy Circle", 300),
    ("Shield Bash", 60),
    ("Cover", 180),
    ("Rampart", 180),
    ("Arcane Circle", 300),
    ("Weapon Bash", 180),
    ("Dark Seal", 300),
    ("Diabolic Eye", 300),
    ("Scavenge", 60),
    ("Velocity Shot", 60),
    ("Flashy Shot", 600),
    ("Warding Circle", 300),
    ("Shikikoyo", 300),
    ("Ancient Circle", 300),
    ("Jump", 60),
    ("High Jump", 120),
    ("Spirit Link", 90),
    ("Deep Breathing", 300),
    ("Sic", 90),
    ("Feral Howl", 300),
    ("Killer Instinct", 300),
    ("Avatar's Favor", 30),
    ("Repair", 90),
    ("Role Reversal", 120),
];

/// The wait of an SP ability today: one hour. The records of the older jobs
/// were written with two.
const SPECIAL: u32 = 3600 * 60;
const OLD_SPECIAL: u32 = 2 * SPECIAL;

/// The wait an ability starts with, in ticks, for a record that writes `full`.
pub fn wait(label: &str, full: u32) -> u32 {
    if full == OLD_SPECIAL {
        return SPECIAL;
    }
    TODAY
        .iter()
        .find(|(name, _)| *name == label)
        .map_or(full, |(_, seconds)| full.min(seconds * 60))
}

/// Hold a running recast at the ability's wait of today, less a merit's
/// `less` ticks. Call it every tick, before other waits are worked out: only
/// a recast that has just begun, or an old save's longer one, is changed.
pub(crate) fn today<T>(recast: &mut T, label: &str, full: u32, less: u32)
where
    T: Copy + Into<u32> + TryFrom<u32>,
{
    let now: u32 = (*recast).into();
    if now < 2 || full == OLD_SPECIAL {
        return;
    }
    let wait = wait(label, full);
    if now + 2 >= full {
        cut(recast, full - wait + less);
    } else if now > wait {
        cut(recast, now - wait);
    }
}

/// What is left of an SP ability's wait, as the player waits it: the first
/// half hour of an old record still counts the second hour that [`rest`]
/// takes off later.
pub fn special_left(recast: u32) -> u32 {
    if recast > OLD_SPECIAL - 1810 * 60 {
        recast - SPECIAL
    } else {
        recast
    }
}

/// The gift that shortens the special ability's wait takes `less` ticks off
/// it once, when its longest effect (Familiar's, thirty minutes) is over: a
/// save's own checks tie the recast to the effect while that lasts.
pub(crate) fn rest(recast: &mut u32, full: u32, less: u32) {
    const EFFECT: u32 = 1810 * 60;
    if less > 0 && *recast == full - EFFECT {
        *recast = recast.saturating_sub(less).max(1);
    }
}

/// Whether an effect of `full` ticks that lasts `more` longer stands still on
/// tick `now`: `more` ticks in every `full + more`, evenly spread.
pub(crate) fn held(full: u32, more: u32, now: u64) -> bool {
    let (more, whole) = (u64::from(more), u64::from(full) + u64::from(more));
    let now = now % whole.max(1);
    more > 0 && (now + 1) * more / whole != now * more / whole
}

/// Give a running effect its tick back when it is [`held`].
pub(crate) fn hold<T>(remaining: &mut T, full: u32, more: u32, now: u64)
where
    T: Copy + Into<u32> + TryFrom<u32>,
{
    let left: u32 = (*remaining).into();
    if left > 0 && left < full && held(full, more, now) {
        if let Ok(left) = T::try_from(left + 1) {
            *remaining = left;
        }
    }
}

/// One tick of the player's spell recasts under worn haste and Fast Cast
/// (`State::spell_wait`). ENGINE: they run down faster by what is worn now,
/// where the original shortens the recast once by what was worn at the cast.
/// A spell being cast keeps the clock that proves its payment.
pub(crate) fn tick_spells(state: &mut crate::authority::State) {
    let now = state.clock.ticks();
    let extra = extra(state.spell_wait(), now);
    if extra == 0 {
        return;
    }
    state.real_magic.hasten(extra);
    state.dark_magic.hasten(extra);
    state.paladin.hasten_spells(extra);
    state.ninja_runtime.hasten_spells(extra);
    state.blue_book.hasten_spells(extra);
    state.bard_runtime.hasten_spells(extra);
    state.summoner.hasten_spells(extra);
    state.scholar_state.hasten_spells(extra);
    state.expansion.hasten_spells(extra, now);
}

/// One tick of the session's ability wait.
pub(crate) fn tick(state: &mut crate::authority::State) {
    let now = state.clock.ticks();
    state.merit_recasts();
    state.job_point_recasts();
    state.tactical.abilities.today();
    state.paladin.today();
    state.dark_knight.today();
    state.ranger.today();
    state.samurai.today();
    state.dragoon.today();
    state.beastmaster.today();
    state.summoner.today();
    state.puppetmaster.today();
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
    state.job_kit.hasten(extra);
    state.steal.hasten(extra);
    state.bard_runtime.hasten(extra);
    state.expansion.hasten(extra, now);
}
