//! Capability-gated Windurst1-1 experiment policy. Owned identities/events/key
//! come from SPEC-windurst11-horutoto-objective. The broken selection, durable
//! examination rules and placements are explicitly engine-authored server
//! policy; event work values never decide ownership or mission eligibility.
use crate::{
    key_items::{KeyItem, KeyItems},
    other_nations::{Nation, Performed, State as Nations},
};

pub const EAST_SCENE: u64 = 0x280b_6c8f_4418_4ac5;
pub const INNER_SCENE: u64 = 0x5427_6002_b3a2_28ab;
pub const GATE: u32 = 0x010c_00e3;
pub const ANCIENT_BASE: u32 = 0x010c_00db;
pub const GIZMOS: u8 = 6;
/// The owned key-item table's explicit identity, not its physical row or this
/// engine's stable enum code73.
pub const NATIVE_CRACKED_ORB: u16 = 28;
pub const RECORD_SIZE: usize = 24;
const MAGIC: &[u8; 4] = b"WHE1";
const POLICY: u64 = 0x5748_4f52_5531_3101;
const NO_SELECTION: u8 = u8::MAX;

/// Ground-side interaction homes calibrated on the converted owned geometry.
/// These are authored offsets near the owned cinematic player stages, NOT
/// recovered server object origins. All are supported standing poses, and all
/// six have continuous Original-player approaches from the experiment Gate.
pub const HOMES: [(u32, [f32; 3]); 7] = [
    (GATE, [420., 0.031_085, -37.]),
    (ANCIENT_BASE, [460.5, 0.052_291, 101.7]),
    (ANCIENT_BASE + 1, [410., -0.5, 64.]),
    (ANCIENT_BASE + 2, [460.5, 0.052_291, 21.7]),
    (ANCIENT_BASE + 3, [299.5, 0.010_124, 21.7]),
    (ANCIENT_BASE + 4, [350., -0.418_796, 64.]),
    (ANCIENT_BASE + 5, [299.5, 0.010_124, 101.7]),
];

pub fn gizmo_index(actor: u32) -> Option<u8> {
    actor
        .checked_sub(ANCIENT_BASE)
        .filter(|n| *n < u32::from(GIZMOS))
        .map(|n| n as u8)
}
/// Presentation-only association: the first member of each owned pair is
/// used for an intact examination, the second for the selected broken orb.
/// This pairing is explicit authored policy; the client does not prove it.
pub fn cue(actor: u32, advances: bool) -> Option<crate::nation_events::Cue> {
    let event = if actor == GATE {
        if advances {
            return None;
        }
        42
    } else {
        48 + u16::from(gizmo_index(actor)?) * 2 + u16::from(advances)
    };
    Some(crate::nation_events::Cue {
        nation: Nation::Windurst,
        rank: 1,
        step: 2,
        advances,
        zone: 192,
        event,
        params: [0; 8],
        outcome: crate::nation_events::Outcome::Always,
    })
}

/// Trusted catalog identity join. The host supplies this only after checking
/// the exact authored walking pair; it is not a command or a provenance claim.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Capability {
    east: u64,
    inner: u64,
}
impl Capability {
    pub fn from_populations(areas: &[crate::area::Definition]) -> Result<Self, String> {
        let find = |scene, ordinal| {
            let mut found = areas.iter().filter(|a| a.binding().scene == scene);
            let area = found
                .next()
                .ok_or("Horutoto capability lacks a required population")?;
            if found.next().is_some() || area.binding().area_ordinal != ordinal {
                return Err(
                    "Horutoto capability has duplicate or mismatched scene/area identities",
                );
            }
            Ok(area)
        };
        let east = find(EAST_SCENE, 116)?;
        let inner = find(INNER_SCENE, 192)?;
        if HOMES.iter().any(|(id, _)| inner.actor(*id).is_some()) {
            return Err("Horutoto population already defines an experimental actor; explicit placement migration required".into());
        }
        Ok(Self {
            east: east.identity(),
            inner: inner.identity(),
        })
    }
    pub fn validate_area(self, area: &crate::area::Definition) -> Result<(), String> {
        let expected = match area.binding().scene {
            EAST_SCENE => Some((self.east, 116)),
            INNER_SCENE => Some((self.inner, 192)),
            _ => None,
        };
        if expected.is_some_and(|(identity, ordinal)| {
            area.identity() != identity || area.binding().area_ordinal != ordinal
        }) {
            return Err(
                "Loaded Horutoto capability population differs from its checked catalog".into(),
            );
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Phase {
    #[default]
    Unused = 0,
    Required = 1,
    Searching = 2,
    OrbHeld = 3,
    Reported = 4,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct State {
    phase: Phase,
    selected: u8,
    examined: u8,
}
impl Default for State {
    fn default() -> Self {
        Self {
            phase: Phase::Unused,
            selected: NO_SELECTION,
            examined: 0,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Examination {
    Intact,
    AlreadyExamined,
    Obtained,
}
fn stage(nations: Nations) -> Option<u8> {
    let p = nations.progress(Nation::Windurst);
    (nations.nation() == Some(Nation::Windurst) && p.rank() == 0 && p.active()).then_some(p.stage())
}
impl State {
    pub fn used(self) -> bool {
        self.phase != Phase::Unused
    }
    pub fn phase(self) -> Phase {
        self.phase
    }
    pub fn selected(self) -> Option<u8> {
        (self.selected < GIZMOS).then_some(self.selected)
    }
    pub fn examined(self) -> u8 {
        self.examined
    }
    /// Ordinary adoption of an accepted but unfinished1-1 only. Legacy stage2
    /// or later remains grandfathered: no rewind, invented item or reward.
    pub fn adopt(&mut self, nations: Nations) -> bool {
        if self.used() || !stage(nations).is_some_and(|s| s <= 1) {
            return false;
        }
        self.phase = Phase::Required;
        true
    }
    /// Once adopted, a later session cannot silently fall back to East arrival.
    pub fn require_capability(self, enabled: bool) -> Result<(), String> {
        if self.used() && !enabled {
            return Err(
                "Saved Horutoto experiment requires its complete capability; preserve save".into(),
            );
        }
        Ok(())
    }
    /// Caller has consumed this exact Gate42 pending presentation successfully.
    /// The passed index is authored host selection and is persisted once; it
    /// is never a race property, event parameter or returned work value.
    pub fn begin_search(&mut self, nations: Nations, selected: u8) -> bool {
        if self.phase != Phase::Required || stage(nations) != Some(1) || selected >= GIZMOS {
            return false;
        }
        self.phase = Phase::Searching;
        self.selected = selected;
        true
    }
    /// Called only after a current ordinary, area/actor-bound examination.
    /// Clones all three portable records and publishes them together. This is
    /// stage2, not a rank completion, so it never pays XP/gil or rank rewards.
    pub fn examine(
        &mut self,
        nations: &mut Nations,
        keys: &mut KeyItems,
        index: u8,
    ) -> Result<Examination, String> {
        self.validate(*nations, keys)?;
        if self.phase != Phase::Searching || stage(*nations) != Some(1) || index >= GIZMOS {
            return Err("No current Horutoto receptacle examination".into());
        }
        let bit = 1 << index;
        if self.examined & bit != 0 {
            return Ok(Examination::AlreadyExamined);
        }
        let mut next = *self;
        let mut progress = *nations;
        let mut held = *keys;
        next.examined |= bit;
        let outcome = if index == self.selected {
            if !held.grant(KeyItem::CrackedManaOrb)
                || progress.perform_step(Nation::Windurst) != Some(Performed::Advanced)
                || stage(progress) != Some(2)
            {
                return Err("Horutoto item and objective must advance together".into());
            }
            next.phase = Phase::OrbHeld;
            Examination::Obtained
        } else {
            Examination::Intact
        };
        next.validate(progress, &held)?;
        *self = next;
        *nations = progress;
        *keys = held;
        Ok(outcome)
    }
    /// Caller has completed the current Port94 presentation. A false/cancelled
    /// or stale presentation never calls this. The exact key is consumed once.
    pub fn report(&mut self, nations: &mut Nations, keys: &mut KeyItems) -> Result<bool, String> {
        self.validate(*nations, keys)?;
        if self.phase != Phase::OrbHeld || stage(*nations) != Some(2) {
            return Ok(false);
        }
        let mut progress = *nations;
        let mut held = *keys;
        if !held.take(KeyItem::CrackedManaOrb)
            || progress.perform_step(Nation::Windurst) != Some(Performed::Advanced)
            || stage(progress) != Some(3)
        {
            return Err("Horutoto report and exact key consumption must commit together".into());
        }
        let mut next = *self;
        next.phase = Phase::Reported;
        next.validate(progress, &held)?;
        *self = next;
        *nations = progress;
        *keys = held;
        Ok(true)
    }
    fn validate_structure(self) -> Result<(), String> {
        let selected = self.selected < GIZMOS;
        let selected_examined = selected && self.examined & (1 << self.selected) != 0;
        let valid = self.examined < 1 << GIZMOS
            && match self.phase {
                Phase::Unused | Phase::Required => {
                    self.selected == NO_SELECTION && self.examined == 0
                }
                Phase::Searching => selected && !selected_examined,
                Phase::OrbHeld | Phase::Reported => selected_examined,
            };
        if !valid {
            return Err("Invalid Horutoto experiment phase/selector/examined mask".into());
        }
        Ok(())
    }
    pub fn validate(self, nations: Nations, keys: &KeyItems) -> Result<(), String> {
        self.validate_structure()?;
        let held = keys.has(KeyItem::CrackedManaOrb);
        if held != (self.phase == Phase::OrbHeld) {
            return Err("Horutoto experiment and cracked Mana Orb disagree".into());
        }
        if !self.used() {
            return Ok(());
        }
        let p = nations.progress(Nation::Windurst);
        let valid = nations.nation() == Some(Nation::Windurst)
            && match self.phase {
                Phase::Unused => unreachable!(),
                Phase::Required => stage(nations).is_some_and(|s| s <= 1),
                Phase::Searching => stage(nations) == Some(1),
                Phase::OrbHeld => stage(nations) == Some(2),
                Phase::Reported => p.rank() >= 1 || stage(nations).is_some_and(|s| s >= 3),
            };
        if !valid {
            return Err("Horutoto experiment differs from accepted Windurst progress".into());
        }
        Ok(())
    }
    /// Unused has all-zero bytes. Every predecessor save chooses its existing
    /// codec; only used experiment history selects the new conditional tail.
    pub fn encode(self) -> Result<[u8; RECORD_SIZE], String> {
        self.validate_structure()?;
        let mut out = [0; RECORD_SIZE];
        if self.used() {
            out[..4].copy_from_slice(MAGIC);
            out[4..8].copy_from_slice(&1u32.to_le_bytes());
            out[8] = self.phase as u8;
            out[9] = self.selected;
            out[10] = self.examined;
            out[16..24].copy_from_slice(&POLICY.to_le_bytes());
        }
        Ok(out)
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() != RECORD_SIZE {
            return Err("Wrong Horutoto experiment record extent".into());
        }
        if bytes == [0; RECORD_SIZE] {
            return Ok(Self::default());
        }
        let phase = match bytes[8] {
            1 => Phase::Required,
            2 => Phase::Searching,
            3 => Phase::OrbHeld,
            4 => Phase::Reported,
            _ => return Err("Unknown Horutoto experiment phase".into()),
        };
        let out = Self {
            phase,
            selected: bytes[9],
            examined: bytes[10],
        };
        if out.encode()? != bytes {
            return Err("Noncanonical Horutoto experiment record".into());
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn accepted(stage: u8) -> Nations {
        let mut nations = Nations::default();
        nations.adopt(Nation::Windurst).unwrap();
        assert!(nations.accept(Nation::Windurst));
        for _ in 0..stage {
            assert_eq!(
                nations.perform_step(Nation::Windurst),
                Some(Performed::Advanced)
            );
        }
        nations
    }
    #[test]
    fn windurst_experiment_unused_bytes_and_legacy_progress_are_preserved() {
        assert_eq!(State::default().encode().unwrap(), [0; RECORD_SIZE]);
        assert_eq!(State::decode(&[0; RECORD_SIZE]).unwrap(), State::default());
        for stage in 2..=crate::other_nations::MAX_STAGE {
            // ONM1's stable Windurst slot permits historical stages beyond
            // today's line. Preserve those too, without replaying the line.
            let mut bytes = accepted(2).encode();
            bytes[25] = stage;
            let progress = Nations::decode(&bytes).unwrap();
            let before = progress.encode();
            let mut experiment = State::default();
            assert!(!experiment.adopt(progress));
            assert!(!experiment.used());
            assert_eq!(progress.encode(), before);
            experiment.validate(progress, &KeyItems::default()).unwrap();
        }
    }
    #[test]
    fn windurst_experiment_selector_mask_key_and_report_commit_once_and_roundtrip() {
        let mut nations = accepted(1);
        let mut keys = KeyItems::default();
        let mut experiment = State::default();
        assert!(experiment.adopt(nations));
        assert!(!experiment.adopt(nations));
        assert!(experiment.require_capability(false).is_err());
        assert!(experiment.begin_search(nations, 4));
        assert!(
            !experiment.begin_search(nations, 0),
            "repeat Gate cannot reroll"
        );
        assert_eq!(
            experiment.examine(&mut nations, &mut keys, 2).unwrap(),
            Examination::Intact
        );
        assert_eq!(
            experiment.examine(&mut nations, &mut keys, 2).unwrap(),
            Examination::AlreadyExamined
        );
        assert_eq!(stage(nations), Some(1));
        assert!(!keys.used());
        let mut cold = State::decode(&experiment.encode().unwrap()).unwrap();
        cold.validate(nations, &keys).unwrap();
        assert_eq!(cold.selected(), Some(4));
        assert_eq!(cold.examined(), 1 << 2);
        assert_eq!(
            cold.examine(&mut nations, &mut keys, 4).unwrap(),
            Examination::Obtained
        );
        assert_eq!(stage(nations), Some(2));
        assert!(keys.has(KeyItem::CrackedManaOrb));
        assert_eq!(NATIVE_CRACKED_ORB, 28);
        assert_eq!(KeyItem::CrackedManaOrb as u8, 73);
        let mut cold = State::decode(&cold.encode().unwrap()).unwrap();
        assert!(cold.report(&mut nations, &mut keys).unwrap());
        let before = (cold, nations, keys);
        assert!(!cold.report(&mut nations, &mut keys).unwrap());
        assert_eq!((cold, nations, keys), before);
        assert_eq!(stage(nations), Some(3));
        assert!(!keys.has(KeyItem::CrackedManaOrb));
        assert_eq!(State::decode(&cold.encode().unwrap()).unwrap(), cold);
    }
    #[test]
    fn windurst_experiment_rejects_missing_context_orphan_keys_and_record_corruption() {
        let mut nations = accepted(1);
        let mut keys = KeyItems::default();
        let mut experiment = State::default();
        experiment.adopt(nations);
        let before = (experiment, nations, keys);
        assert!(experiment.examine(&mut nations, &mut keys, 0).is_err());
        assert_eq!((experiment, nations, keys), before);
        assert!(!experiment.begin_search(nations, 6));
        assert!(!experiment.begin_search(accepted(0), 0));
        assert!(experiment.begin_search(nations, 0));
        let bytes = experiment.encode().unwrap();
        for (offset, value) in [(0, 0), (4, 2), (8, 5), (9, 6), (10, 1), (11, 1), (16, 0)] {
            let mut corrupt = bytes;
            corrupt[offset] = value;
            assert!(State::decode(&corrupt).is_err(), "offset {offset}");
        }
        assert!(experiment.validate(accepted(2), &keys).is_err());
        keys.grant(KeyItem::CrackedManaOrb);
        assert!(State::default().validate(nations, &keys).is_err());
        assert!(experiment.validate(nations, &keys).is_err());
    }
}
