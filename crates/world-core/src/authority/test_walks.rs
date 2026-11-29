//! Shared, deterministic walk prefixes for the long mission-line tests.
//!
//! The Promathia, Zilart and later lines are tested from 1-1 through the
//! ordinary Interact and combat commands, and many tests start from the same
//! prefix (e.g. "1-1 to 5-3 unseeded"). Replaying a prefix costs seconds to
//! minutes of simulated combat per call, so each prefix is walked once per
//! test process, with every assertion inside the walk, and later callers get
//! a clone of the resulting [`Authority`]. An `Authority` holds no shared
//! interior mutability, so its clone is the same state a fresh walk reaches.
//! A walk that panics leaves its slot empty: every caller then replays it and
//! fails the same way, as before.
use super::Authority;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

/// The walk named `key`, built once per process by `walk`, then cloned.
/// `key` must name the walk and every argument it depends on.
pub(super) fn walk_once(key: String, walk: impl FnOnce() -> Authority) -> Authority {
    type Slots = Mutex<HashMap<String, Arc<OnceLock<Authority>>>>;
    static WALKS: OnceLock<Slots> = OnceLock::new();
    let slot = WALKS
        .get_or_init(Slots::default)
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .entry(key)
        .or_default()
        .clone();
    slot.get_or_init(walk).clone()
}

/// [`walk_once`] keyed by the calling module, a walk name and (optionally) the
/// one argument the walk depends on.
macro_rules! walked {
    ($name:literal, $walk:expr) => {
        super::test_walks::walk_once(concat!(module_path!(), "::", $name).to_string(), $walk)
    };
    ($name:literal, $arg:expr, $walk:expr) => {
        super::test_walks::walk_once(
            format!(concat!(module_path!(), "::", $name, "({:?})"), $arg),
            $walk,
        )
    };
}
pub(super) use walked;
