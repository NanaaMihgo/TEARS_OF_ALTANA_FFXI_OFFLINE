//! Saved, source-bound Marauder controller using the same Hundred Fists actor
//! rules as Monk players and Maat, ticked by the admitted live host encounter.
use super::{Mission, Progress, MARAUDER, WEST_RONFAURE};
use crate::{
    jobs::Job,
    special_abilities::{Ability, Actor},
};
pub const SOURCE: &str = include_str!("../../../content/campaign/rank-seven-combat.txt");
pub const RECORD_SIZE: usize = 64;
pub fn validate_definition() -> Result<(), String> {
    if !SOURCE.lines().filter(|l|!l.is_empty()&&!l.starts_with('#')).eq([
        "FFXI_RANK7_COMBAT 1",
        "action 1 1 enemy.marauder.hundred-fists 100 0x010641c9 threshold-percent50 shared-mnk-special once-per-attempt",
        "policy host-ticks pause-freeze activation-requires-can-act paid-recast retain-on-restart no-player-resource-reset death-or-withdraw-retire",
        "policy ordinary-melee-cycle shared-hundred-fists-quarter-delay no-generic-damage-button",
    ]){return Err("Unknown rank 7 encounter controller".into());}
    crate::special_abilities::validate_definition()
}
fn identity() -> u64 {
    let mut bytes = SOURCE.as_bytes().to_vec();
    bytes.extend_from_slice(&crate::special_abilities::identity().to_le_bytes());
    bytes.extend_from_slice(
        &crate::enemies::builtin()
            .expect("immutable enemy catalog")
            .actor(MARAUDER)
            .expect("Marauder definition")
            .reference
            .encode(),
    );
    crate::area::fingerprint(&bytes)
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Marauder {
    active: bool,
    triggered: bool,
    special: Actor,
}
impl Marauder {
    pub fn active(self) -> bool {
        self.active
    }
    pub fn triggered(self) -> bool {
        self.triggered
    }
    pub fn special(self) -> Actor {
        self.special
    }
    pub fn begin(&mut self, progress: Progress, scene: u64, actor: u32) -> bool {
        if self.active
            || scene != WEST_RONFAURE
            || actor != MARAUDER
            || progress.active() != Some(Mission::PrestigeOfThePapsque)
            || progress.stage() != 2
        {
            return false;
        }
        *self = Self {
            active: true,
            ..Self::default()
        };
        true
    }
    /// Invoked once per unpaused host tick with the actual attributed opponent
    /// HP. It never receives or mutates player/party resources.
    pub fn tick(&mut self, scene: u64, actor: u32, hp: u16, ready: bool) -> Option<Ability> {
        if !self.active || scene != WEST_RONFAURE || actor != MARAUDER {
            return None;
        }
        if hp == 0 {
            self.retire();
            return None;
        }
        self.special.tick();
        let maximum = crate::enemies::builtin()
            .expect("immutable catalog")
            .actor(MARAUDER)
            .expect("Marauder")
            .hp;
        if !self.triggered
            && u32::from(hp) * 2 <= u32::from(maximum)
            && self.special.begin(Ability::HundredFists, Job::Monk, ready)
        {
            self.triggered = true;
            return Some(Ability::HundredFists);
        }
        None
    }
    pub fn cycle(self, base: u16) -> u16 {
        if self.active {
            self.special.cycle(base)
        } else {
            base
        }
    }
    pub fn retire(&mut self) {
        *self = Self::default();
    }
    pub fn validate_context(self, progress: Progress, scene: u64) -> Result<(), String> {
        let expected =
            progress.active() == Some(Mission::PrestigeOfThePapsque) && progress.stage() == 2;
        if self.active != expected || self.active && scene != WEST_RONFAURE {
            return Err("Marauder controller/mission/area mismatch; preserve save".into());
        }
        self.validate()
    }
    fn validate(self) -> Result<(), String> {
        if !self.active && self != Self::default()
            || !self.triggered && self.special != Actor::default()
            || self
                .special
                .last()
                .is_some_and(|a| a != Ability::HundredFists)
            || self.triggered && self.special.last().is_none() && self.special != Actor::default()
        {
            return Err("Invalid Marauder special state; preserve save".into());
        }
        self.special.encode()?;
        Ok(())
    }
    pub fn encode(self) -> Result<[u8; RECORD_SIZE], String> {
        self.validate()?;
        let mut out = [0; RECORD_SIZE];
        if !self.active {
            return Ok(out);
        }
        out[..4].copy_from_slice(b"R7C1");
        out[4..8].copy_from_slice(&1u32.to_le_bytes());
        out[8..16].copy_from_slice(&identity().to_le_bytes());
        out[16..20].copy_from_slice(&MARAUDER.to_le_bytes());
        out[20] = u8::from(self.triggered);
        out[24..36].copy_from_slice(&self.special.encode()?);
        Ok(out)
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() != RECORD_SIZE {
            return Err("Unknown Marauder record extent; preserve save".into());
        }
        if bytes.iter().all(|b| *b == 0) {
            return Ok(Self::default());
        }
        if &bytes[..4] != b"R7C1"
            || bytes[4..8] != 1u32.to_le_bytes()
            || bytes[8..16] != identity().to_le_bytes()
            || bytes[16..20] != MARAUDER.to_le_bytes()
            || bytes[20] > 1
            || bytes[21..24] != [0; 3]
            || bytes[36..].iter().any(|b| *b != 0)
        {
            return Err("Unknown Marauder identity/revision/padding; preserve save".into());
        }
        let out = Self {
            active: true,
            triggered: bytes[20] != 0,
            special: Actor::decode(&bytes[24..36])?,
        };
        out.validate()?;
        Ok(out)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn entered() -> Progress {
        Progress {
            enabled: true,
            active: Some(Mission::PrestigeOfThePapsque),
            stage: 2,
            ..Progress::default()
        }
    }
    #[test]
    fn actual_threshold_uses_shared_timing_survives_restart_and_does_not_repay() {
        validate_definition().unwrap();
        let mut c = Marauder::default();
        let q = entered();
        assert!(!c.begin(Progress::default(), WEST_RONFAURE, MARAUDER));
        assert!(!c.begin(q, super::super::HORLAIS, MARAUDER));
        assert!(c.begin(q, WEST_RONFAURE, MARAUDER));
        assert!(!c.begin(q, WEST_RONFAURE, MARAUDER));
        assert_eq!(c.tick(WEST_RONFAURE, MARAUDER, 8001, true), None);
        assert_eq!(c.cycle(240), 240);
        let before = c;
        assert_eq!(c.tick(WEST_RONFAURE, MARAUDER, 8000, false), None);
        assert_eq!(
            c, before,
            "An unable-to-act enemy must not activate/pay its special"
        );
        assert_eq!(c.tick(WEST_RONFAURE, MARAUDER + 1, 1, true), None);
        assert_eq!(c, before);
        assert_eq!(
            c.tick(WEST_RONFAURE, MARAUDER, 8000, true),
            Some(Ability::HundredFists)
        );
        assert_eq!(c.special().remaining(), 45 * 60);
        assert_eq!(c.special().recast(), crate::special_abilities::RECAST);
        assert_eq!(c.cycle(240), 60);
        assert_eq!(c.cycle(60), 30);
        for _ in 0..419 {
            assert_eq!(c.tick(WEST_RONFAURE, MARAUDER, 7999, true), None);
        }
        let paid = c;
        c = Marauder::decode(&c.encode().unwrap()).unwrap();
        assert_eq!(c, paid);
        c.validate_context(q, WEST_RONFAURE).unwrap();
        assert!(c.validate_context(q, super::super::HORLAIS).is_err());
        for _ in 0..45 * 60 - 419 {
            c.tick(WEST_RONFAURE, MARAUDER, 100, true);
        }
        assert!(c.triggered());
        assert_eq!(c.special().remaining(), 0);
        assert_eq!(c.cycle(240), 240);
        assert_eq!(c.tick(WEST_RONFAURE, MARAUDER, 8000, true), None);
        c = Marauder::decode(&c.encode().unwrap()).unwrap();
        c.tick(WEST_RONFAURE, MARAUDER, 0, true);
        assert_eq!(c, Marauder::default());
        assert!(c.begin(q, WEST_RONFAURE, MARAUDER));
        assert_eq!(
            c.tick(WEST_RONFAURE, MARAUDER, 8000, true),
            Some(Ability::HundredFists)
        );
        c.retire();
        assert_eq!(c, Marauder::default());
    }
    #[test]
    fn corrupt_and_foreign_ability_records_reject_recoverably() {
        let mut c = Marauder::default();
        c.begin(entered(), WEST_RONFAURE, MARAUDER);
        c.tick(WEST_RONFAURE, MARAUDER, 8000, true);
        let original = c.encode().unwrap();
        for offset in [0, 4, 8, 16, 20, 21, 36, 63] {
            let mut bad = original;
            bad[offset] ^= 0x80;
            assert!(Marauder::decode(&bad).is_err(), "offset{offset}");
        }
        let mut wrong = original;
        let mut monk = Actor::default();
        assert!(monk.begin(Ability::MightyStrikes, Job::Warrior, true));
        wrong[24..36].copy_from_slice(&monk.encode().unwrap());
        assert!(Marauder::decode(&wrong).is_err());
        wrong = original;
        wrong[20] = 0;
        assert!(Marauder::decode(&wrong).is_err());
        assert_eq!(Marauder::decode(&[0; 64]).unwrap(), Marauder::default());
        assert!(Marauder::decode(&original[..63]).is_err());
        assert!(Marauder::default()
            .validate_context(entered(), WEST_RONFAURE)
            .is_err());
    }
}
