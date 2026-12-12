//! Developer-only grants, for testing what a character must otherwise
//! earn first (ENGINE-AUTHORED; not part of the game).
//!
//! They are off unless the running process turns them on ([`enable`]: the
//! viewer does when it is started with `FFXI_DEBUG_GAMEPLAY=1`). The host
//! refuses [`crate::authority::Command::DebugGrant`] otherwise, so a
//! normal game cannot reach them. A grant changes the character like any
//! other play does, and a save made afterwards keeps it.
use std::sync::atomic::{AtomicBool, Ordering};

static ENABLED: AtomicBool = AtomicBool::new(false);

/// Turn the grants on for this process.
pub fn enable() {
    ENABLED.store(true, Ordering::Relaxed);
}
pub fn enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

/// ENGINE: the gil [`Grant::Gil`] adds.
pub const GIL: u32 = 10_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grant {
    /// The Chocobo License, which the stables ask for.
    Licence = 0,
    /// The first Trust spell, learned.
    Trust = 1,
    /// [`GIL`] gil.
    Gil = 2,
    /// A chocobo ride, started where the character stands.
    Ride = 3,
}
impl Grant {
    pub const ALL: [Self; 4] = [Self::Licence, Self::Trust, Self::Gil, Self::Ride];
    pub fn code(self) -> u8 {
        self as u8
    }
    pub fn decode(code: u8) -> Option<Self> {
        Self::ALL.into_iter().find(|g| g.code() == code)
    }
    /// The word after `/debug` in chat.
    pub fn word(self) -> &'static str {
        match self {
            Self::Licence => "licence",
            Self::Trust => "trust",
            Self::Gil => "gil",
            Self::Ride => "ride",
        }
    }
    pub fn from_word(word: &str) -> Option<Self> {
        let word = word.trim();
        Self::ALL
            .into_iter()
            .find(|g| g.word().eq_ignore_ascii_case(word))
            .or_else(|| {
                word.eq_ignore_ascii_case("license")
                    .then_some(Self::Licence)
            })
    }
    /// What the grant does, for the chat's list.
    pub fn about(self) -> &'static str {
        match self {
            Self::Licence => "the Chocobo License (rent at a stable)",
            Self::Trust => "the first Trust spell (call it from the Trust menu, in a field)",
            Self::Gil => "10,000 gil",
            Self::Ride => "a chocobo ride, here and now",
        }
    }
    /// The log line of a grant given.
    pub fn line(self) -> &'static str {
        match self {
            Self::Licence => "Debug: you hold the Chocobo License.",
            Self::Trust => "Debug: you have learned the first Trust spell.",
            Self::Gil => "Debug: you receive 10,000 gil.",
            Self::Ride => "Debug: you mount a chocobo.",
        }
    }
}

/// The chat line listing the grants.
pub fn list() -> String {
    let words: Vec<_> = Grant::ALL.iter().map(|g| g.word()).collect();
    format!("/debug {}", words.join(" | "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grants_round_trip_their_codes_and_words() {
        for grant in Grant::ALL {
            assert_eq!(Grant::decode(grant.code()), Some(grant));
            assert_eq!(Grant::from_word(grant.word()), Some(grant));
            assert!(!grant.about().is_empty() && grant.line().starts_with("Debug: "));
        }
        assert_eq!(Grant::from_word(" LICENSE "), Some(Grant::Licence));
        assert_eq!(Grant::decode(4), None);
        assert_eq!(Grant::from_word("level"), None);
        assert_eq!(list(), "/debug licence | trust | gil | ride");
    }
}
