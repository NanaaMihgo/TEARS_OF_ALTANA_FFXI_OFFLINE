//! Checked transient travel intents. Permits are minted only by accepted core
//! commands, never decoded from client bytes or persisted as authorization.
use crate::{
    puppetmaster_trial::progress::{Attempt, Reason},
    puppetmaster_trial_instance::Binding,
    WorldSelection,
};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Action {
    AdoptRuntime = 1,
    Invite = 2,
    Enter = 3,
    Exit = 4,
    Report = 5,
}
impl Action {
    pub fn decode(tag: u8) -> Result<Self, String> {
        match tag {
            1 => Ok(Self::AdoptRuntime),
            2 => Ok(Self::Invite),
            3 => Ok(Self::Enter),
            4 => Ok(Self::Exit),
            5 => Ok(Self::Report),
            _ => Err("Unknown Puppetmaster checked travel action".into()),
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EntryPermit {
    binding: Binding,
    proof_cycle: u32,
    witness_serial: u64,
}
impl EntryPermit {
    pub(crate) fn mint(
        binding: Binding,
        proof_cycle: u32,
        witness_serial: u64,
    ) -> Result<Self, String> {
        binding.validate()?;
        if proof_cycle == 0 || witness_serial == 0 {
            return Err("PUP entry permit lacks earned proof lineage".into());
        }
        Ok(Self {
            binding,
            proof_cycle,
            witness_serial,
        })
    }
    pub fn selection(self) -> WorldSelection {
        WorldSelection::puppetmaster(self.binding.attempt).expect("sealed PUP entry selection")
    }
    pub fn binding(self) -> Binding {
        self.binding
    }
    pub fn source_scene(self) -> u64 {
        self.binding.return_scene
    }
    pub fn source_population(self) -> u64 {
        self.binding.return_population
    }
    pub fn proof_cycle(self) -> u32 {
        self.proof_cycle
    }
    pub fn witness_serial(self) -> u64 {
        self.witness_serial
    }
    pub fn attempt(self) -> Attempt {
        self.binding.attempt
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReturnPermit {
    binding: Binding,
    proof_cycle: u32,
    witness_serial: u64,
    reason: Reason,
    corpse: bool,
}
impl ReturnPermit {
    pub(crate) fn mint(
        binding: Binding,
        proof_cycle: u32,
        witness_serial: u64,
        reason: Reason,
        corpse: bool,
    ) -> Result<Self, String> {
        binding.validate()?;
        if proof_cycle == 0
            || witness_serial == 0
            || reason == Reason::None
            || corpse && reason != Reason::Defeat
        {
            return Err("PUP return permit lacks terminal earned context".into());
        }
        Ok(Self {
            binding,
            proof_cycle,
            witness_serial,
            reason,
            corpse,
        })
    }
    pub fn selection(self) -> WorldSelection {
        WorldSelection::ordinary(self.binding.return_scene)
    }
    pub fn binding(self) -> Binding {
        self.binding
    }
    pub fn proof_cycle(self) -> u32 {
        self.proof_cycle
    }
    pub fn witness_serial(self) -> u64 {
        self.witness_serial
    }
    pub fn attempt(self) -> Attempt {
        self.binding.attempt
    }
    pub fn reason(self) -> Reason {
        self.reason
    }
    pub fn corpse(self) -> bool {
        self.corpse
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Request {
    Entry(EntryPermit),
    Return(ReturnPermit),
}
impl Request {
    pub fn selection(self) -> WorldSelection {
        match self {
            Self::Entry(p) => p.selection(),
            Self::Return(p) => p.selection(),
        }
    }
    pub fn binding(self) -> Binding {
        match self {
            Self::Entry(p) => p.binding(),
            Self::Return(p) => p.binding(),
        }
    }
}
/// Shared137-only entry clamp. Call after solo projection using the existing
/// active_caps result; no TP, recast, item or earned state is changed.
pub fn clamp_solo_resources(
    health: &mut crate::health::Health,
    magic: &mut crate::magic::Magic,
    caps: crate::resources::Caps,
) {
    health.hp = health.hp.min(caps.hp);
    magic.clamp_to_cap(caps.mp);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn checked_pup_travel_action_tags_are_bounded() {
        for tag in 1..=5 {
            assert_eq!(Action::decode(tag).unwrap() as u8, tag);
        }
        for tag in [0, 6, 194, 255] {
            assert!(Action::decode(tag).is_err());
        }
    }
}
