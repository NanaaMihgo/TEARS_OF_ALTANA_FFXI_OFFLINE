//! The recast of the player's spells (tester: "my gravity spell recast time
//! is not being reduced").
//!
//! **Behaviour** (BG-Wiki's Fast Cast page; LandSandBoat's order and caps read
//! as a behaviour reference): a recast is worked out once, as the spell
//! completes: half the Fast Cast of that moment off, at most 40 %, then gear
//! haste (at most 25 %) and magic haste (at most 43 %) together, never less
//! than a fifth of the spell's own. What is worn afterwards changes nothing.
//! ENGINE: gear that slows does not lengthen it, and a save holds no recast
//! above the spell's own.
//!
//! The records pay the whole recast as the cast begins (an interrupted one
//! gives it back, `crate::mp_refund`), so it is set here at the cast's end.
//! Hasso, Seigan and Composure slow the spell clock itself. Reprisal's clock
//! proves its spikes and runs down faster instead
//! (`crate::ability_wait::tick_reprisal`).
use super::{bard_tempo_actions, State};
use crate::{
    bard_catalog::SongId,
    bard_tempo::Channel,
    dark_magic,
    gear_mods::{self, Mod},
    spellbook::Spell,
    summoner::Summon,
};

/// A cast in progress outside the spell book (whose own ends in
/// `scholar_kit_actions::finished`). Songs, Geomancy and Foil set theirs where
/// they end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Casting {
    Dark(dark_magic::Spell),
    Summon(Summon),
    Ninjutsu { native: u16, recast: u16 },
    Blue(u16),
    Helix,
}
/// What the player is casting as a tick begins.
#[derive(Clone, Copy, Debug)]
pub(super) struct Before([Option<Casting>; 5]);

fn casting(s: &State) -> [Option<Casting>; 5] {
    [
        s.dark_magic.cast().map(|c| Casting::Dark(c.spell)),
        s.summoner.summon().map(|p| Casting::Summon(p.summon)),
        s.ninja_runtime.pending().map(|p| Casting::Ninjutsu {
            native: p.quote.native,
            recast: p.quote.recast,
        }),
        s.blue_book.pending_native().map(Casting::Blue),
        s.scholar_state.helix_pending().map(|_| Casting::Helix),
    ]
}
pub(super) fn before(s: &State) -> Before {
    Before(casting(s))
}
/// The casts of [`before`] that completed in this tick start their recasts.
pub(super) fn settle(s: &mut State, before: Before) -> Result<(), String> {
    let now = casting(s);
    for (was, is) in before.0.into_iter().zip(now) {
        if was == is {
            continue;
        }
        // An interrupted cast has no recast left: each record then refuses.
        match was {
            None => {}
            Some(Casting::Dark(spell)) => {
                if s.dark_magic.recast(spell) > 0 {
                    let full = u32::from(spell.definition().recast_ticks);
                    let left = s.recast_after(full);
                    let raw = receipt(
                        s,
                        Channel::Dark(spell),
                        full,
                        spell.definition().spell_id,
                        left,
                    )?;
                    s.dark_magic.start_recast(spell, raw as u16);
                }
            }
            Some(Casting::Summon(summon)) => {
                if s.summoner.summon_recast(summon) > 0 {
                    let full = summon.recast_ticks();
                    let left = s.recast_after(full);
                    let raw = receipt(s, Channel::Summon(summon), full, summon as u16, left)?;
                    s.summoner.start_recast(summon, raw);
                }
            }
            Some(Casting::Ninjutsu { native, recast }) => {
                let left = s.recast_after(recast.into());
                s.ninja_runtime.start_recast(native, left as u16);
            }
            Some(Casting::Blue(native)) => {
                let left = s.recast_after(crate::blue_set::recast_ticks(native).into());
                s.blue_book.start_recast(native, left as u16);
            }
            Some(Casting::Helix) => {
                let left = s.recast_after(crate::scholar::HELIX_RECAST.into());
                s.scholar_state.start_helix_recast(left as u16);
            }
        }
    }
    Ok(())
}

/// The clock to write for a recast of `left` ticks: the tempo record takes
/// what magic haste saves off the clock it is shown, so a fresh receipt's
/// saving is added to it.
fn receipt(
    s: &mut State,
    channel: Channel,
    full: u32,
    subject: u16,
    left: u32,
) -> Result<u32, String> {
    if !s.bard_tempo.adopted() || channel.index().is_none() {
        return Ok(left);
    }
    let haste = bard_tempo_actions::capture(s, 0);
    s.bard_tempo.retire(channel);
    s.bard_tempo.capture(channel, full, subject, haste, 0)?;
    let saved = s
        .bard_tempo
        .effective_remaining(channel)
        .map_or(0, |paid| full - paid);
    let raw = (left + saved).min(full);
    bard_tempo_actions::hurried(s, channel, subject, raw)?;
    Ok(raw)
}

/// A song of the player's ended: its receipt holds the magic haste it was
/// paid under, and the worn gear's shorter song recast comes off last.
pub(super) fn song(s: &mut State, song: SongId) {
    let paid = s.bard_runtime.song_paid(song);
    let less = s.gear_ticks(Mod::SongRecast, 600);
    let left = (s.recast_under(paid.into(), 0) as u16).saturating_sub(less);
    s.bard_runtime.start_recast(song, left);
}

/// A spell of the book completed: its recast starts at `left` ticks.
pub(super) fn start(s: &mut State, spell: Spell, left: u32) -> Result<(), String> {
    let full = u32::from(s.real_magic.definition(spell).recast_ticks);
    let left = left.min(full);
    let raw = receipt(s, Channel::PlayerSpell(spell), full, spell as u16, left)?;
    s.real_magic.start_recast(spell, raw as u16);
    Ok(())
}

impl State {
    /// What a spell's recast of `full` ticks becomes if it completes now.
    pub fn recast_after(&self, full: u32) -> u32 {
        self.recast_under(full, bard_tempo_actions::capture(self, 0).total())
    }
    /// The same under `magic` percent of magic haste.
    fn recast_under(&self, full: u32, magic: u8) -> u32 {
        let gifts = if self.party_battle.traits_extra.enabled() {
            i32::from(self.fast_cast_gifts())
        } else {
            0
        };
        // Half the Fast Cast, in halves of a percent.
        let fast = (gifts + self.gear(Mod::FastCast)).clamp(0, 80) as u64;
        let gear = self.gear(Mod::Haste).clamp(0, gear_mods::MOST_HASTE) as u64;
        let haste = gear + u64::from(magic) * 100;
        let full = u64::from(full);
        (full * (200 - fast) * (10_000 - haste) / (200 * 10_000)).max(full / 5) as u32
    }
    /// The cast time and recast (ticks) `spell` would take now: what the
    /// spell lists show.
    pub fn spell_times(&self, spell: Spell) -> (u16, u16) {
        let d = self.real_magic.definition(spell);
        let percent = self.cast_percent_of(spell, spell.friendly());
        (
            crate::real_magic::shortened(d.casting_ticks, percent),
            self.recast_after(d.recast_ticks.into()) as u16,
        )
    }
    /// The same for dark magic.
    pub fn dark_spell_times(&self, spell: dark_magic::Spell) -> (u16, u16) {
        let d = spell.definition();
        (
            d.cast_ticks - crate::real_magic::ahead(d.cast_ticks, self.fast_cast()),
            self.recast_after(d.recast_ticks.into()) as u16,
        )
    }
}
