//! A synthesis's crystal effect.
//!
//! The original presents a synthesis with the crystal's item effect file:
//! file-table slot 4912 + the effect number the server sends, one per
//! crystal element. Each file holds the scheduler `frst` (the work: it
//! starts the file's `strt` and then its `loop` five times, and asks the
//! body for its crafting clip) and one scheduler per result: `ednn`
//! (success), `edmm` (failure) and `edxx` (high quality).
//!
//! An entry is one of those schedulers for one PC body (its semantic
//! points), keyed in the presentation-only [`SYNTHESIS_CATEGORY`]. The
//! client's own order is: `frst`, then the result scheduler when `frst`
//! ends.
use super::{bake_event_bank, Entry, Key, SYNTHESIS_CATEGORY};
use formats::pc_tables::LookRace;
use std::path::Path;

/// The first crystal effect's file: the item effect file of effect 0x10.
pub const FIRST_FILE: u16 = 4912 + 0x10;
/// The crystal effects, one per element.
pub const EFFECTS: u8 = 8;

/// One scheduler of a crystal effect file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// `frst`: the work.
    Work = 0,
    /// `ednn`: a normal result.
    Success = 1,
    /// `edmm`: a break.
    Failure = 2,
    /// `edxx`: a high-quality result.
    HighQuality = 3,
}
impl Stage {
    pub const ALL: [Self; 4] = [Self::Work, Self::Success, Self::Failure, Self::HighQuality];
    pub fn name(self) -> [u8; 4] {
        match self {
            Self::Work => *b"frst",
            Self::Success => *b"ednn",
            Self::Failure => *b"edmm",
            Self::HighQuality => *b"edxx",
        }
    }
}

// SOURCE: LandSandBoat src/map/enums/synthesis_effect.h and
//   src/map/utils/synthutils.cpp (crystalProps) at commit
//   8b86eb22dfce75f4883a133f148a729abe9c16f4.
// LICENSE: GPL-3.0 (see NOTICE).
// Modified: reduced to the effect's index above 0x10 per crystal element,
//   in the engine's element order (`world_core::crafting::element`: Fire,
//   Ice, Wind, Earth, Lightning, Water, Light, Dark).
const EFFECT_OF_ELEMENT: [u8; 8] = [2, 5, 1, 3, 4, 0, 6, 7];

/// The crystal effect (0..8) of a crystal's element
/// (`world_core::crafting::element`).
pub fn effect(element: u8) -> Option<u8> {
    EFFECT_OF_ELEMENT.get(usize::from(element)).copied()
}

/// The entry's action number: the effect and the stage.
pub fn action(effect: u8, stage: Stage) -> Option<u16> {
    (effect < EFFECTS).then(|| u16::from(effect) * 8 + stage as u16)
}

/// The file an action number's entry is baked from.
pub(super) fn file(action: u16) -> Option<u32> {
    (action / 8 < u16::from(EFFECTS) && action % 8 < Stage::ALL.len() as u16)
        .then(|| u32::from(FIRST_FILE) + u32::from(action / 8))
}

pub fn key(effect: u8, stage: Stage, race: LookRace) -> Option<Key> {
    Some(Key {
        category: SYNTHESIS_CATEGORY,
        action: action(effect, stage)?,
        race: race as u8,
    })
}

/// Bake one scheduler of a crystal effect for one body.
pub fn bake(
    root: &Path,
    race: LookRace,
    effect: u8,
    stage: Stage,
) -> Result<(Entry, Vec<crate::original_emote_effect::Skipped>), String> {
    let key = key(effect, stage, race).ok_or("Unknown crystal effect")?;
    // The body's movement file gives the semantic points.
    let skeleton = super::resource_slot(super::CAST_CATEGORY, 0, race, true)?;
    let (mut entry, skipped) = bake_event_bank(
        root,
        FIRST_FILE + u16::from(effect),
        race,
        skeleton,
        stage.name(),
    )?;
    entry.key = key;
    entry.animation = key.action;
    entry.validate()?;
    Ok((entry, skipped))
}

/// How long an entry's scheduler runs: its own commands' delays, in
/// ticks. The original starts the result scheduler when `frst` has run
/// through.
///
/// The files' `stcr`, which the client starts when a synthesis is cut
/// short, only stops `frst`, `strt` and `loop` and ends their generators:
/// the engine stops the show's effects itself (`stop_show`).
pub fn length(entry: &Entry) -> Option<u16> {
    let set = entry.program.as_ref()?;
    let root = set.programs.get(usize::from(set.entry))?;
    let total: i32 = root
        .commands
        .iter()
        .map(|c| i32::from(c.delay).max(0))
        .sum();
    u16::try_from(total).ok().filter(|t| *t > 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn actions_name_their_file_and_stage() {
        assert_eq!(action(0, Stage::Work), Some(0));
        assert_eq!(action(7, Stage::HighQuality), Some(59));
        assert_eq!(action(8, Stage::Work), None);
        assert_eq!(file(0), Some(4928));
        assert_eq!(file(59), Some(4935));
        assert_eq!(file(4), None, "no fifth stage");
        assert_eq!(file(64), None);
        // Fire crystals show the fire effect, water crystals the first.
        assert_eq!(effect(0), Some(2));
        assert_eq!(effect(5), Some(0));
        assert_eq!(effect(8), None);
        let mut seen: Vec<_> = (0..8).filter_map(effect).collect();
        seen.sort_unstable();
        assert_eq!(seen, (0..8).collect::<Vec<_>>());
    }

    #[test]
    fn owned_crystal_effects_bake_their_work_and_result_schedulers() {
        let Some(root) = owned_tests::install() else {
            return;
        };
        let root = Path::new(&root);
        for effect in 0..EFFECTS {
            for stage in Stage::ALL {
                let (entry, _) = bake(root, LookRace::Mithra, effect, stage)
                    .unwrap_or_else(|e| panic!("effect {effect} {stage:?}: {e}"));
                assert_eq!(entry.key, key(effect, stage, LookRace::Mithra).unwrap());
                assert_eq!(entry.slot, u32::from(FIRST_FILE) + u32::from(effect));
                let length = length(&entry).expect("a scheduler with a length");
                assert!(
                    (30..=1200).contains(&length),
                    "effect {effect} {stage:?} runs {length}"
                );
                assert!(!entry.particles.generators().is_empty());
            }
        }
    }
}
