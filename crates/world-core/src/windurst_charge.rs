//! Windurst 1-2 orb progress, checkpoint and conditional save foundation.
//! Selected catalog authorities bind live transactions to current scene receipts.
//!
//! The six identities and place/charge/retrieve ordering are from owned client
//! content. The intact-return branch, per-receptacle association and charm
//! consumption point are explicit engine policy. A host must separately
//! validate the current actor, scene, event receipt, mission and item ownership
//! and commit those records atomically; these methods alone are not authority.
use crate::{
    key_items::{KeyItem, KeyItems},
    other_nations::{Nation, State as Nations},
};

pub const OUTER_SCENE: u64 = 0x0fa0_e35e_544b_8a03;
pub const EAST_SCENE: u64 = crate::windurst_experiment::EAST_SCENE;
pub const WOODS_SCENE: u64 = 0xb282_724e_22d9_7505;
pub const PORE_OHRE: u32 = 0x0107_42a8;
pub const GATE: u32 = 0x010c_2198;
pub const GIZMO_BASE: u32 = 0x010c_2199;
pub const DARK_NATIVE_IDS: [u16; 6] = [37, 51, 52, 53, 54, 55];
pub const GLOW_NATIVE_IDS: [u16; 6] = [59, 60, 61, 62, 63, 64];
pub const SOUTHEASTERN_CHARM_NATIVE_ID: u16 = 112;
pub const DARK_ITEMS: [KeyItem; 6] = [
    KeyItem::DarkManaOrbFirst,
    KeyItem::DarkManaOrbSecond,
    KeyItem::DarkManaOrbThird,
    KeyItem::DarkManaOrbFourth,
    KeyItem::DarkManaOrbFifth,
    KeyItem::DarkManaOrbSixth,
];
pub const GLOW_ITEMS: [KeyItem; 6] = [
    KeyItem::GlowingManaOrbFirst,
    KeyItem::GlowingManaOrbSecond,
    KeyItem::GlowingManaOrbThird,
    KeyItem::GlowingManaOrbFourth,
    KeyItem::GlowingManaOrbFifth,
    KeyItem::GlowingManaOrbSixth,
];
/// Authored click origins near owned cinematic staging, independently checked
/// against terrain. They are not recovered normal-world server actor origins.
pub const PORE_HOME: [f32; 3] = [260.185, 17.25, -458.485];
pub const HOMES: [(u32, [f32; 3]); 7] = [
    (GATE, [623.77, -0.8, -664.345]),
    (GIZMO_BASE, [540.745, 2.5, -619.256]),
    (GIZMO_BASE + 1, [499.992, 2.5, -574.995]),
    (GIZMO_BASE + 2, [459.091, 2.5, -619.114]),
    (GIZMO_BASE + 3, [459.207, 2.5, -700.849]),
    (GIZMO_BASE + 4, [499.982, 2.5, -745.018]),
    (GIZMO_BASE + 5, [540.757, 2.5, -700.748]),
];
/// Engine-authored association: first variant deposits, second retrieves.
/// Owned scripts identify both variants but do not establish this server join.
/// The advances flag selects the retrieval presentation; a bound receipt, not
/// this flag or any echoed event work, authorizes the actual key transaction.
pub fn cue(actor: u32, retrieve: bool) -> Option<crate::nation_events::Cue> {
    let (zone, event) = if actor == PORE_OHRE {
        if retrieve {
            return None;
        }
        (116, 46)
    } else if actor == GATE {
        if retrieve {
            return None;
        }
        (194, 44)
    } else {
        (
            194,
            u16::from(gizmo_index(actor)?) + if retrieve { 58 } else { 46 },
        )
    };
    Some(crate::nation_events::Cue {
        nation: Nation::Windurst,
        rank: 1,
        step: 6,
        advances: retrieve,
        zone,
        event,
        params: [0; 8],
        outcome: crate::nation_events::Outcome::Always,
    })
}
const ALL: u8 = 0x3f;
const MAGIC: &[u8; 4] = b"WHC1";
const POLICY: u64 = 0x5748_4f52_5531_3201;
pub const RECORD_SIZE: usize = 24;

/// Identity-bound population join only. A host must additionally verify the
/// authored doorway pair and each actor's collision-supported placement before
/// exposing this capability or changing mission behavior.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Capability {
    east: u64,
    outer: u64,
    woods: u64,
}
impl Capability {
    pub fn from_populations(areas: &[crate::area::Definition]) -> Result<Self, String> {
        let find = |scene, ordinal| {
            let mut matches = areas.iter().filter(|a| a.binding().scene == scene);
            let area = matches
                .next()
                .ok_or("Windurst orb capability lacks a required population")?;
            if matches.next().is_some() || area.binding().area_ordinal != ordinal {
                return Err(
                    "Windurst orb capability has duplicate or mismatched area identities"
                        .to_owned(),
                );
            }
            Ok(area)
        };
        let east = find(EAST_SCENE, 116)?;
        let outer = find(OUTER_SCENE, 194)?;
        let woods = find(WOODS_SCENE, 241)?;
        if east.actor(PORE_OHRE).is_some()
            || outer.actor(GATE).is_some()
            || (0..6).any(|i| outer.actor(GIZMO_BASE + i).is_some())
        {
            return Err(
                "Windurst orb actor already exists; explicit population migration required".into(),
            );
        }
        Ok(Self {
            east: east.identity(),
            outer: outer.identity(),
            woods: woods.identity(),
        })
    }
    pub fn validate_area(self, area: &crate::area::Definition) -> Result<(), String> {
        let expected = match area.binding().scene {
            EAST_SCENE => Some((self.east, 116)),
            OUTER_SCENE => Some((self.outer, 194)),
            WOODS_SCENE => Some((self.woods, 241)),
            _ => None,
        };
        if expected.is_some_and(|(identity, ordinal)| {
            area.identity() != identity || area.binding().area_ordinal != ordinal
        }) {
            return Err("Loaded Windurst orb population differs from checked catalog".into());
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Phase {
    #[default]
    Unused = 0,
    AwaitingBriefing = 1,
    Placing = 2,
    Energized = 3,
    Collected = 4,
    Reported = 5,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Access {
    #[default]
    Unobtained = 0,
    Held = 1,
    Consumed = 2,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct State {
    phase: Phase,
    access: Access,
    placed: u8,
    retrieved: u8,
}

/// Projection of actual host key items, supplied independently by the host.
/// Bit positions are authored receptacle ordinals, not native item IDs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ItemWitness {
    pub dark: u8,
    pub glowing: u8,
    pub charm: bool,
    pub legacy_dark: bool,
    pub legacy_glowing: bool,
}
impl ItemWitness {
    pub fn from_keys(keys: &KeyItems) -> Self {
        let mask = |items: &[KeyItem; 6]| {
            items
                .iter()
                .enumerate()
                .fold(0, |bits, (i, item)| bits | (u8::from(keys.has(*item)) << i))
        };
        Self {
            dark: mask(&DARK_ITEMS),
            glowing: mask(&GLOW_ITEMS),
            charm: keys.has(KeyItem::SoutheasternStarCharm),
            legacy_dark: keys.has(KeyItem::DarkManaOrbs),
            legacy_glowing: keys.has(KeyItem::GlowingManaOrbs),
        }
    }
}

pub fn gizmo_index(actor: u32) -> Option<u8> {
    actor
        .checked_sub(GIZMO_BASE)
        .filter(|v| *v < 6)
        .map(|v| v as u8)
}

/// Presentation lookup only: stable engine codes are not owned identities.
pub fn native_item_id(item: KeyItem) -> Option<u16> {
    if item == KeyItem::SoutheasternStarCharm {
        return Some(SOUTHEASTERN_CHARM_NATIVE_ID);
    }
    DARK_ITEMS
        .iter()
        .position(|&v| v == item)
        .map(|i| DARK_NATIVE_IDS[i])
        .or_else(|| {
            GLOW_ITEMS
                .iter()
                .position(|&v| v == item)
                .map(|i| GLOW_NATIVE_IDS[i])
        })
}

fn stage(nations: Nations) -> Option<u8> {
    let p = nations.progress(Nation::Windurst);
    (nations.nation() == Some(Nation::Windurst) && p.rank() == 0 && p.active()).then_some(p.stage())
}

impl State {
    pub fn phase(self) -> Phase {
        self.phase
    }
    pub fn access(self) -> Access {
        self.access
    }
    pub fn placed(self) -> u8 {
        self.placed
    }
    pub fn retrieved(self) -> u8 {
        self.retrieved
    }
    pub fn used(self) -> bool {
        self.phase != Phase::Unused
    }

    /// Cached areas may be older, but cannot contain a deposited/retrieved
    /// orb or access step missing from the active saved character. Ordinary
    /// in-memory Continue may rewind to the last saved checkpoint; this check
    /// belongs at journal boundaries.
    pub fn retains_history(self, previous: Self) -> bool {
        self.phase as u8 >= previous.phase as u8
            && self.access as u8 >= previous.access as u8
            && self.placed & previous.placed == previous.placed
            && self.retrieved & previous.retrieved == previous.retrieved
    }

    /// Reject divergence between the progress record and independently held
    /// keys. Unused records preserve aggregate legacy keys, but cannot own any
    /// of this capability's individual items without the progress record.
    pub fn validate_items(self, items: ItemWitness) -> Result<(), String> {
        self.validate()?;
        if !self.used() {
            return if items.dark == 0 && items.glowing == 0 && !items.charm {
                Ok(())
            } else {
                Err("Individual Windurst orb keys require their progress record".into())
            };
        }
        let charm = self.access == Access::Held;
        let valid = items.dark & !ALL == 0
            && items.glowing & !ALL == 0
            && !items.legacy_dark
            && !items.legacy_glowing
            && items.charm == charm
            && match self.phase {
                Phase::Unused => unreachable!(),
                Phase::AwaitingBriefing => items.dark == 0 && items.glowing == 0,
                Phase::Placing => items.dark == (ALL & !self.placed) && items.glowing == 0,
                Phase::Energized => items.dark == 0 && items.glowing == self.retrieved,
                Phase::Collected => items.dark == 0 && items.glowing == ALL,
                Phase::Reported => items.dark == 0 && items.glowing == 0,
            };
        if valid {
            Ok(())
        } else {
            Err("Windurst orb progress and key-item witness differ".into())
        }
    }

    /// Cross-record validation for conditional saves and host transactions.
    /// The caller must not publish the final retrieval without advancing the
    /// mission to stage6 in the same transaction, or the report without its
    /// corresponding stage advance.
    pub fn validate_records(self, nations: Nations, keys: &KeyItems) -> Result<(), String> {
        self.validate_items(ItemWitness::from_keys(keys))?;
        if !self.used() {
            return Ok(());
        }
        let p = nations.progress(Nation::Windurst);
        let valid = nations.nation() == Some(Nation::Windurst)
            && match self.phase {
                Phase::Unused => unreachable!(),
                Phase::AwaitingBriefing => stage(nations) == Some(4),
                Phase::Placing | Phase::Energized => stage(nations) == Some(5),
                Phase::Collected => stage(nations) == Some(6),
                Phase::Reported => p.rank() >= 1 || stage(nations).is_some_and(|s| s >= 7),
            };
        if valid {
            Ok(())
        } else {
            Err("Windurst orb progress differs from mission stage".into())
        }
    }

    pub fn require_capability(self, enabled: bool) -> Result<(), String> {
        if self.used() && !enabled {
            Err(
                "Saved Windurst orb progress requires its complete capability; preserve save"
                    .into(),
            )
        } else {
            Ok(())
        }
    }

    /// Upgrade the aggregate item emitted by the existing briefing only when
    /// this record was adopted before it. No mission progress is changed.
    pub fn briefed_items(&mut self, nations: Nations, keys: &mut KeyItems) -> Result<bool, String> {
        let before = ItemWitness::from_keys(keys);
        if self.phase != Phase::AwaitingBriefing || stage(nations) != Some(5) {
            return Ok(false);
        }
        if before
            != (ItemWitness {
                legacy_dark: true,
                ..Default::default()
            })
        {
            return Err("Unexpected keys at Windurst orb briefing".into());
        }
        let mut next = *self;
        let mut held = *keys;
        if !next.briefed(nations)
            || !held.take(KeyItem::DarkManaOrbs)
            || DARK_ITEMS.iter().any(|item| !held.grant(*item))
        {
            return Err("Windurst orb briefing transaction failed".into());
        }
        next.validate_items(ItemWitness::from_keys(&held))?;
        *self = next;
        *keys = held;
        Ok(true)
    }

    /// Apply a single already-authorized key/progress transaction. The host
    /// must still gate this by current mission, actor and completed event.
    pub fn apply(&mut self, keys: &mut KeyItems, action: Action) -> Result<bool, String> {
        self.validate_items(ItemWitness::from_keys(keys))?;
        let mut next = *self;
        let mut held = *keys;
        let changed = match action {
            Action::GrantAccess => {
                next.grant_access() && held.grant(KeyItem::SoutheasternStarCharm)
            }
            Action::OpenLab => next.open_lab() && held.take(KeyItem::SoutheasternStarCharm),
            Action::Deposit(i) if i < 6 => next.deposit(i) && held.take(DARK_ITEMS[usize::from(i)]),
            Action::Charge => next.charge(),
            Action::Retrieve(i) if i < 6 => {
                next.retrieve(i) && held.grant(GLOW_ITEMS[usize::from(i)])
            }
            Action::Report => next.report() && GLOW_ITEMS.iter().all(|item| held.take(*item)),
            _ => false,
        };
        if !changed {
            return Ok(false);
        }
        next.validate_items(ItemWitness::from_keys(&held))?;
        *self = next;
        *keys = held;
        Ok(true)
    }

    /// Opt in only before the briefing. Existing stage5+ saves are never
    /// silently adopted or rewritten. The caller must also have a complete
    /// explicitly selected catalog capability.
    pub fn adopt(&mut self, nations: Nations, capability: bool, keys: &KeyItems) -> bool {
        if self.used()
            || !capability
            || stage(nations) != Some(4)
            || ItemWitness::from_keys(keys) != ItemWitness::default()
        {
            return false;
        }
        self.phase = Phase::AwaitingBriefing;
        true
    }
    /// Called after the host's accepted current briefing advances to stage5;
    /// it must atomically replace the aggregate legacy orb with six real items.
    fn briefed(&mut self, nations: Nations) -> bool {
        if self.phase != Phase::AwaitingBriefing || stage(nations) != Some(5) {
            return false;
        }
        self.phase = Phase::Placing;
        true
    }
    fn grant_access(&mut self) -> bool {
        if self.phase != Phase::Placing || self.access != Access::Unobtained {
            return false;
        }
        self.access = Access::Held;
        true
    }
    fn open_lab(&mut self) -> bool {
        if self.phase != Phase::Placing || self.access != Access::Held {
            return false;
        }
        self.access = Access::Consumed;
        true
    }
    fn deposit(&mut self, index: u8) -> bool {
        if self.phase != Phase::Placing || index >= 6 {
            return false;
        }
        let bit = 1 << index;
        if self.placed & bit != 0 {
            return false;
        }
        self.placed |= bit;
        true
    }
    fn charge(&mut self) -> bool {
        if self.phase != Phase::Placing || self.access != Access::Consumed || self.placed != ALL {
            return false;
        }
        self.phase = Phase::Energized;
        true
    }
    fn retrieve(&mut self, index: u8) -> bool {
        if self.phase != Phase::Energized || index >= 6 {
            return false;
        }
        let bit = 1 << index;
        if self.retrieved & bit != 0 {
            return false;
        }
        self.retrieved |= bit;
        if self.retrieved == ALL {
            self.phase = Phase::Collected;
        }
        true
    }
    /// Intact-return policy only; theft remains a separate future branch.
    fn report(&mut self) -> bool {
        if self.phase != Phase::Collected {
            return false;
        }
        self.phase = Phase::Reported;
        true
    }
    fn validate(self) -> Result<(), String> {
        let valid = self.placed & !ALL == 0
            && self.retrieved & !ALL == 0
            && match self.phase {
                Phase::Unused | Phase::AwaitingBriefing => {
                    self.access == Access::Unobtained && self.placed == 0 && self.retrieved == 0
                }
                Phase::Placing => self.retrieved == 0,
                Phase::Energized => {
                    self.access == Access::Consumed && self.placed == ALL && self.retrieved != ALL
                }
                Phase::Collected | Phase::Reported => {
                    self.access == Access::Consumed && self.placed == ALL && self.retrieved == ALL
                }
            };
        if valid {
            Ok(())
        } else {
            Err("Invalid Windurst orb progress record".into())
        }
    }
    pub fn encode(self) -> Result<[u8; RECORD_SIZE], String> {
        self.validate()?;
        let mut out = [0; RECORD_SIZE];
        if self.used() {
            out[..4].copy_from_slice(MAGIC);
            out[4..8].copy_from_slice(&1u32.to_le_bytes());
            out[8] = self.phase as u8;
            out[9] = self.access as u8;
            out[10] = self.placed;
            out[11] = self.retrieved;
            out[16..].copy_from_slice(&POLICY.to_le_bytes());
        }
        Ok(out)
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() != RECORD_SIZE {
            return Err("Wrong Windurst orb record extent".into());
        }
        if bytes == [0; RECORD_SIZE] {
            return Ok(Self::default());
        }
        let phase = match bytes[8] {
            1 => Phase::AwaitingBriefing,
            2 => Phase::Placing,
            3 => Phase::Energized,
            4 => Phase::Collected,
            5 => Phase::Reported,
            _ => return Err("Unknown Windurst orb phase".into()),
        };
        let access = match bytes[9] {
            0 => Access::Unobtained,
            1 => Access::Held,
            2 => Access::Consumed,
            _ => return Err("Unknown Windurst orb access state".into()),
        };
        let state = Self {
            phase,
            access,
            placed: bytes[10],
            retrieved: bytes[11],
        };
        if state.encode()? != bytes {
            return Err("Noncanonical Windurst orb record".into());
        }
        Ok(state)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    GrantAccess,
    OpenLab,
    Deposit(u8),
    Charge,
    Retrieve(u8),
    Report,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::area::{Actor, Binding, Definition, Role};
    use glam::Vec3;
    fn area(scene: u64, ordinal: u16, actors: Vec<Actor>) -> Definition {
        Definition::new_with_spawn(
            Binding {
                scene,
                area_ordinal: ordinal,
                entity_slot: 1,
                entity_source: 2,
                area_source: 3,
            },
            actors,
            Vec3::ZERO,
        )
        .unwrap()
    }
    fn progress(stage: u8) -> Nations {
        let mut n = Nations::default();
        n.adopt(Nation::Windurst).unwrap();
        assert!(n.accept(Nation::Windurst));
        for _ in 0..stage {
            n.perform_step(Nation::Windurst).unwrap();
        }
        n
    }
    fn roundtrip(state: State) {
        assert_eq!(State::decode(&state.encode().unwrap()).unwrap(), state);
    }
    #[test]
    fn exact_owned_ids_and_legacy_nonadoption_are_explicit() {
        assert_eq!(DARK_NATIVE_IDS, [37, 51, 52, 53, 54, 55]);
        assert_eq!(GLOW_NATIVE_IDS, [59, 60, 61, 62, 63, 64]);
        assert_eq!(SOUTHEASTERN_CHARM_NATIVE_ID, 112);
        for (item, id) in DARK_ITEMS
            .into_iter()
            .zip(DARK_NATIVE_IDS)
            .chain(GLOW_ITEMS.into_iter().zip(GLOW_NATIVE_IDS))
        {
            assert_eq!(native_item_id(item), Some(id));
        }
        assert_eq!(native_item_id(KeyItem::SoutheasternStarCharm), Some(112));
        assert_eq!(native_item_id(KeyItem::DarkManaOrbs), None);
        assert_eq!(
            (0..6)
                .map(|i| gizmo_index(GIZMO_BASE + i))
                .collect::<Vec<_>>(),
            (0..6).map(Some).collect::<Vec<_>>()
        );
        assert_eq!(gizmo_index(GATE), None);
        assert_eq!(gizmo_index(GIZMO_BASE + 6), None);
        let mut state = State::default();
        assert_eq!(state.encode().unwrap(), [0; RECORD_SIZE]);
        assert!(!state.adopt(progress(4), false, &KeyItems::default()));
        assert!(!state.adopt(progress(3), true, &KeyItems::default()));
        assert!(!state.adopt(progress(5), true, &KeyItems::default()));
        assert_eq!(state, State::default());
        let mut conflicting = KeyItems::default();
        conflicting.grant(KeyItem::DarkManaOrbs);
        assert!(!state.adopt(progress(4), true, &conflicting));
        assert!(state.adopt(progress(4), true, &KeyItems::default()));
        assert!(!state.adopt(progress(4), true, &KeyItems::default()));
        assert!(!state.briefed(progress(4)));
        assert!(state.briefed(progress(5)));
        roundtrip(state);
    }
    #[test]
    fn population_capability_requires_exact_distinct_unclaimed_areas() {
        let east = area(EAST_SCENE, 116, vec![]);
        let outer = area(OUTER_SCENE, 194, vec![]);
        let cap = Capability::from_populations(&[
            east.clone(),
            outer.clone(),
            area(WOODS_SCENE, 241, vec![]),
        ])
        .unwrap();
        assert!(cap.validate_area(&east).is_ok());
        assert!(cap.validate_area(&outer).is_ok());
        assert!(Capability::from_populations(std::slice::from_ref(&east)).is_err());
        assert!(
            Capability::from_populations(&[east.clone(), east.clone(), outer.clone()]).is_err()
        );
        assert!(
            Capability::from_populations(&[east.clone(), area(OUTER_SCENE, 193, vec![])]).is_err()
        );
        let reserved = Actor {
            id: GIZMO_BASE + 2,
            source_row: 1,
            name: "existing".into(),
            home: Vec3::ZERO,
            radius: 0.3,
            height: 1.8,
            role: Role::Interactable,
        };
        let occupied = area(OUTER_SCENE, 194, vec![reserved]);
        assert!(Capability::from_populations(&[east, occupied.clone()]).is_err());
        assert!(cap.validate_area(&occupied).is_err());
    }
    #[test]
    fn six_unique_deposits_charge_and_retrievals_are_ordered_once() {
        let mut state = State::default();
        assert!(state.adopt(progress(4), true, &KeyItems::default()));
        assert!(state.briefed(progress(5)));
        assert!(!state.charge());
        assert!(!state.open_lab());
        assert!(state.grant_access());
        assert!(!state.grant_access());
        assert!(state.open_lab());
        assert!(!state.open_lab());
        for i in [3, 1, 5, 0, 4, 2] {
            assert!(state.deposit(i));
            assert!(!state.deposit(i));
            roundtrip(state);
        }
        assert!(!state.deposit(6));
        assert!(state.charge());
        assert!(!state.charge());
        assert!(!state.deposit(0));
        assert!(!state.report());
        for i in [5, 0, 2, 4, 1, 3] {
            assert!(state.retrieve(i));
            assert!(!state.retrieve(i));
            roundtrip(state);
        }
        assert_eq!(state.phase(), Phase::Collected);
        assert!(state.report());
        assert!(!state.report());
        roundtrip(state);
    }
    #[test]
    fn record_rejects_partial_or_forged_states() {
        assert!(State::decode(&[0; RECORD_SIZE - 1]).is_err());
        let mut state = State::default();
        assert!(state.adopt(progress(4), true, &KeyItems::default()));
        let original = state.encode().unwrap();
        for (offset, value) in [
            (0, b'X'),
            (4, 2),
            (8, 9),
            (9, 3),
            (10, 0x80),
            (11, 1),
            (12, 1),
            (23, 0),
        ] {
            let mut bad = original;
            bad[offset] = value;
            assert!(State::decode(&bad).is_err(), "offset {offset}");
        }
        assert_eq!(State::decode(&original).unwrap(), state);
    }

    #[test]
    fn item_witness_rejects_duplicate_missing_or_legacy_keys() {
        let mut state = State::default();
        // Legacy records remain entirely outside the opt-in policy.
        assert!(state
            .validate_items(ItemWitness {
                legacy_dark: true,
                ..Default::default()
            })
            .is_ok());
        assert!(state
            .validate_items(ItemWitness {
                dark: 1,
                ..Default::default()
            })
            .is_err());
        assert!(state.adopt(progress(4), true, &KeyItems::default()));
        assert!(state.validate_items(ItemWitness::default()).is_ok());
        assert!(state.briefed(progress(5)));
        let mut items = ItemWitness {
            dark: ALL,
            ..Default::default()
        };
        assert!(state.validate_items(items).is_ok());
        assert!(state
            .validate_items(ItemWitness {
                legacy_dark: true,
                ..items
            })
            .is_err());
        assert!(state.grant_access());
        items.charm = true;
        assert!(state.validate_items(items).is_ok());
        assert!(state.open_lab());
        items.charm = false;
        for index in 0..6 {
            assert!(state.deposit(index));
            assert!(
                state.validate_items(items).is_err(),
                "key must be consumed atomically"
            );
            items.dark &= !(1 << index);
            assert!(state.validate_items(items).is_ok());
        }
        assert!(state.charge());
        for index in 0..6 {
            assert!(state.retrieve(index));
            assert!(
                state.validate_items(items).is_err(),
                "charged key must be granted atomically"
            );
            items.glowing |= 1 << index;
            assert!(state.validate_items(items).is_ok());
        }
        assert!(state.report());
        assert!(state.validate_items(items).is_err());
        items.glowing = 0;
        assert!(state.validate_items(items).is_ok());
    }

    #[test]
    fn item_transactions_are_atomic_and_keep_distinct_owned_identities() {
        let mut state = State::default();
        let mut keys = KeyItems::default();
        assert!(state.adopt(progress(4), true, &KeyItems::default()));
        let original = (state, keys);
        assert!(state.briefed_items(progress(5), &mut keys).is_err());
        assert_eq!((state, keys), original);
        assert!(keys.grant(KeyItem::DarkManaOrbs));
        assert!(state.briefed_items(progress(5), &mut keys).unwrap());
        assert!(!keys.has(KeyItem::DarkManaOrbs));
        for item in DARK_ITEMS {
            assert!(keys.has(item));
        }
        assert_eq!(KeyItems::decode(&keys.encode().unwrap()).unwrap(), keys);
        assert!(state.apply(&mut keys, Action::GrantAccess).unwrap());
        assert!(state.apply(&mut keys, Action::OpenLab).unwrap());
        for index in 0..6 {
            assert!(state.apply(&mut keys, Action::Deposit(index)).unwrap());
            let saved = (state, keys);
            assert!(!state.apply(&mut keys, Action::Deposit(index)).unwrap());
            assert_eq!((state, keys), saved);
        }
        assert!(state.apply(&mut keys, Action::Charge).unwrap());
        for index in 0..6 {
            assert!(state.apply(&mut keys, Action::Retrieve(index)).unwrap());
        }
        for item in GLOW_ITEMS {
            assert!(keys.has(item));
        }
        assert_eq!(KeyItems::decode(&keys.encode().unwrap()).unwrap(), keys);
        assert!(state.apply(&mut keys, Action::Report).unwrap());
        assert!(!state.apply(&mut keys, Action::Report).unwrap());
        assert!(!keys.used());
        let mut forged = keys;
        assert!(forged.grant(KeyItem::GlowingManaOrbFirst));
        let prior = (state, forged);
        assert!(state.apply(&mut forged, Action::Report).is_err());
        assert_eq!((state, forged), prior);
    }

    #[test]
    fn saved_record_requires_matching_mission_and_capability() {
        let mut state = State::default();
        let mut keys = KeyItems::default();
        assert!(state.adopt(progress(4), true, &keys));
        assert!(state.validate_records(progress(4), &keys).is_ok());
        assert!(state.validate_records(progress(5), &keys).is_err());
        assert!(state.require_capability(false).is_err());
        assert!(state.require_capability(true).is_ok());
        keys.grant(KeyItem::DarkManaOrbs);
        assert!(state.briefed_items(progress(5), &mut keys).unwrap());
        assert!(state.validate_records(progress(5), &keys).is_ok());
        state.apply(&mut keys, Action::GrantAccess).unwrap();
        state.apply(&mut keys, Action::OpenLab).unwrap();
        for i in 0..6 {
            state.apply(&mut keys, Action::Deposit(i)).unwrap();
        }
        state.apply(&mut keys, Action::Charge).unwrap();
        for i in 0..6 {
            state.apply(&mut keys, Action::Retrieve(i)).unwrap();
        }
        assert!(state.validate_records(progress(5), &keys).is_err());
        assert!(state.validate_records(progress(6), &keys).is_ok());
        state.apply(&mut keys, Action::Report).unwrap();
        assert!(state.validate_records(progress(6), &keys).is_err());
        assert!(state.validate_records(progress(7), &keys).is_ok());
    }

    #[test]
    fn individual_keys_cannot_enter_authority_checkpoint_without_progress() {
        use glam::Vec2;
        let floor = crate::collision::CollisionWorld::new([
            [[-20., 0., -20.], [20., 0., 20.], [20., 0., -20.]],
            [[-20., 0., -20.], [-20., 0., 20.], [20., 0., 20.]],
        ]);
        let mut authority = crate::authority::Authority::new(floor, Vec2::ZERO).unwrap();
        let before = authority.checkpoint();
        let mut forged = before.clone();
        assert!(forged.key_items.grant(KeyItem::DarkManaOrbFirst));
        assert!(authority.restore(forged).is_err());
        assert_eq!(authority.checkpoint(), before);
    }
}
