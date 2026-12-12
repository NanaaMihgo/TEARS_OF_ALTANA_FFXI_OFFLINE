//! A Trust call's own cast effects.
//!
//! Each PC body's movement file holds the Trust magic's cast routines:
//! `cafa` (the start: the summoning start clip, then the scheduler `nefa`
//! with the call's generators and sound) and `shfa` (the finish: the
//! scheduler `eifa`, the stop of `nefa`, and the summoning release).
//!
//! An entry is one of the two for one PC body, keyed in the
//! presentation-only [`TRUST_CAST_CATEGORY`]. The body's clips are the
//! cast motions' (`original_cast`), not these entries'.
use super::{bake_event_bank, Entry, Key, TRUST_CAST_CATEGORY};
use formats::pc_tables::LookRace;
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// `cafa`: the call being cast.
    Start = 0,
    /// `shfa`: the call released.
    Finish = 1,
}
impl Stage {
    pub const ALL: [Self; 2] = [Self::Start, Self::Finish];
    pub fn name(self) -> [u8; 4] {
        match self {
            Self::Start => *b"cafa",
            Self::Finish => *b"shfa",
        }
    }
}

/// Whether an action number names a stage.
pub(super) fn known(action: u16) -> bool {
    usize::from(action) < Stage::ALL.len()
}

pub fn key(stage: Stage, race: LookRace) -> Key {
    Key {
        category: TRUST_CAST_CATEGORY,
        action: stage as u16,
        race: race as u8,
    }
}

/// Bake one routine for one body.
pub fn bake(
    root: &Path,
    race: LookRace,
    stage: Stage,
) -> Result<(Entry, Vec<crate::original_emote_effect::Skipped>), String> {
    let key = key(stage, race);
    let movement = super::resource_slot(TRUST_CAST_CATEGORY, key.action, race, true)?;
    let file = u16::try_from(movement).map_err(|_| "Movement file id exceeds its bound")?;
    let (mut entry, skipped) = bake_event_bank(root, file, race, movement, stage.name())?;
    entry.key = key;
    entry.animation = key.action;
    entry.validate()?;
    Ok((entry, skipped))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn owned_trust_cast_routines_bake_for_every_body() {
        assert!(known(0) && known(1) && !known(2));
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let root = Path::new(&root);
        for race in LookRace::ALL {
            for stage in Stage::ALL {
                let (entry, _) =
                    bake(root, race, stage).unwrap_or_else(|e| panic!("{race:?} {stage:?}: {e}"));
                assert_eq!(entry.key, key(stage, race));
                // The finish holds a generator and a sound the engine
                // plays; the start's are of kinds it leaves out.
                if stage == Stage::Finish {
                    assert!(!entry.sounds.is_empty(), "{race:?}");
                    assert!(!entry.particles.generators().is_empty(), "{race:?}");
                }
            }
        }
    }
}
