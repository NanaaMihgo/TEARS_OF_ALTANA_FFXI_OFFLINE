//! Versioned authored TP accumulation for the existing starter combat loop.
//! The0..3000 display follows Square Enix's2014 change. Fixed100/50 gains and
//! clearing on equipment/job/death are own balance, not retail formula proof.
//! ENGINE-AUTHORED: resting keeps stored TP (from v3 of these rules).
use crate::{health::Health, jobs::Career};
pub const RECORD_SIZE: usize = 16;
pub const MAX_TP: u16 = 3000;
pub const OUTGOING_TP: u16 = 100;
const INCOMING_TP: u16 = 50;
#[derive(Clone, Copy, Debug, Default)]
pub struct Tactical {
    enabled: bool,
    amount: u16,
    pub skills: crate::melee_skills::State,
    pub abilities: crate::job_abilities::State,
    /// The rules identity the record was read with (`None`: the current
    /// one). Only [`as_read`] writes it back; it is not part of the state.
    read_identity: Option<u64>,
}
impl PartialEq for Tactical {
    fn eq(&self, other: &Self) -> bool {
        (self.enabled, self.amount, self.skills, self.abilities)
            == (other.enabled, other.amount, other.skills, other.abilities)
    }
}
impl Eq for Tactical {}
thread_local! {
    static AS_READ: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}
/// Runs `encode` with TP records (and area motion records,
/// `crate::area_motion`) written under the rules identity they were read
/// with, to check that a decoded save is canonical in its own bytes. A save
/// written before the current rules keeps its earlier identity there; any
/// other write uses the current identity, which upgrades the save.
pub fn as_read<T>(encode: impl FnOnce() -> T) -> T {
    struct Restore(bool);
    impl Drop for Restore {
        fn drop(&mut self) {
            AS_READ.with(|f| f.set(self.0));
        }
    }
    let _restore = Restore(AS_READ.with(|f| f.replace(true)));
    encode()
}
/// Whether records are being written as read (inside [`as_read`]).
pub(crate) fn writing_as_read() -> bool {
    AS_READ.with(std::cell::Cell::get)
}
impl Tactical {
    /// Fresh job journeys start accumulating immediately; legacy decode stays disabled.
    pub fn start(career: Career) -> Result<Self, String> {
        let mut state = Self::default();
        if !state.adopt(career) {
            return Err("Starting TP requires current starter equipment rules.".into());
        }
        Ok(state)
    }
    pub fn adopt_melee(&mut self, c: Career, studies: [u16; 4]) -> Result<bool, String> {
        if !self.enabled {
            return Err("Enable tactical points before combat skills".into());
        }
        self.skills.adopt(c, studies)
    }
    pub fn normal_impact(&mut self, outgoing: bool, damage: u16, delay: u16) {
        self.normal_impact_with_percent(outgoing, damage, delay, 0);
    }
    /// The same return, additionally raised by one authored percent on an
    /// outgoing hit. The earned-merit Invigorate row supplies it; zero is
    /// exactly the historical return.
    pub fn normal_impact_with_percent(
        &mut self,
        outgoing: bool,
        damage: u16,
        delay: u16,
        percent: u16,
    ) {
        let scale = |tp: u16| {
            if !outgoing || percent == 0 {
                tp
            } else {
                ((u32::from(tp) * u32::from(100 + percent)) / 100).min(u32::from(u16::MAX)) as u16
            }
        };
        if self.skills.enabled() {
            if self.enabled && damage > 0 {
                self.amount = self
                    .amount
                    .saturating_add(scale(if outgoing {
                        crate::melee_skills::tp_for_delay(delay)
                    } else {
                        crate::melee_skills::tp_for_delay(delay) / 3
                    }))
                    .min(MAX_TP);
            }
        } else if self.enabled && damage > 0 {
            self.amount = self
                .amount
                .saturating_add(scale(if outgoing { OUTGOING_TP } else { INCOMING_TP }))
                .min(MAX_TP);
        }
    }
    pub fn encode_prefix(mut self) -> [u8; RECORD_SIZE] {
        self.skills = Default::default();
        self.abilities = Default::default();
        self.encode()
    }
    pub fn enabled(self) -> bool {
        self.enabled
    }
    pub fn amount(self) -> u16 {
        self.amount
    }
    pub(crate) fn adopt(&mut self, career: Career) -> bool {
        if self.enabled || !career.equipment_enabled() {
            return false;
        }
        self.enabled = true;
        true
    }
    // Private legacy test helper; live authority TP now passes its actual-hit
    // modifiers through the shared Samurai-aware boundary.
    #[cfg(test)]
    pub(crate) fn hit(&mut self, outgoing: bool, hp_damage: u16) {
        self.normal_impact_with_percent(outgoing, hp_damage, 0, 0);
    }
    /// New WSK1 dispatch supplies its own frozen first/additional-hit return.
    /// Historical normal_impact and TPC1 encoding remain unchanged.
    pub(crate) fn weapon_skill_return(&mut self, amount: u16) {
        if self.enabled {
            self.amount = self.amount.saturating_add(amount).min(MAX_TP);
        }
    }
    pub(crate) fn clear(&mut self) {
        self.amount = 0;
    }
    /// Spend TP for an ability; `false` (nothing spent) when short.
    pub(crate) fn spend(&mut self, n: u16) -> bool {
        if !self.enabled || self.amount < n {
            return false;
        }
        self.amount -= n;
        true
    }
    pub fn validate_context(self, career: Career, health: Health) -> Result<(), String> {
        self.skills.validate(career)?;
        if (self.skills.enabled() && !self.enabled)
            || self.amount > MAX_TP
            || (!self.enabled && self.amount != 0)
            || (self.enabled && !career.equipment_enabled())
            || (self.amount > 0 && health.hp == 0)
        {
            return Err("Invalid tactical points or activity/rules context.".into());
        }
        Ok(())
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        assert!(!self.skills.enabled(), "Combat skills require save64");
        assert!(!self.abilities.enabled(), "Job abilities require save66");
        if !self.enabled {
            return [0; RECORD_SIZE];
        }
        let mut bytes = [0; RECORD_SIZE];
        bytes[..4].copy_from_slice(b"TPC1");
        bytes[4..6].copy_from_slice(&self.amount.to_le_bytes());
        let rules = match self.read_identity {
            Some(read) if AS_READ.with(std::cell::Cell::get) => read,
            _ => identity(),
        };
        bytes[8..].copy_from_slice(&rules.to_le_bytes());
        bytes
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() != RECORD_SIZE {
            return Err("Invalid TP record size.".into());
        }
        if bytes == [0; RECORD_SIZE] {
            return Ok(Self::default());
        }
        let amount = u16::from_le_bytes(bytes[4..6].try_into().unwrap());
        let rules = u64::from_le_bytes(bytes[8..].try_into().unwrap());
        if &bytes[..4] != b"TPC1"
            || bytes[6..8] != [0; 2]
            || amount > MAX_TP
            || ![identity(), v2_identity(), legacy_identity()].contains(&rules)
        {
            return Err("Unknown or invalid tactical rules record.".into());
        }
        Ok(Self {
            enabled: true,
            amount,
            skills: Default::default(),
            abilities: Default::default(),
            read_identity: (rules != identity()).then_some(rules),
        })
    }
}
pub fn identity() -> u64 {
    b"own-starter-tp-v3:normal-melee-100:incoming-50:ws-return-landed-normal-hit-per-weapon-delay:cap3000:miss-magic-heal0:clear-equip-job-death:rest-keeps:travel-save-retain"
        .iter().fold(0xcbf29ce484222325, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x100000001b3))
}
/// Saves written before rest kept TP; their records read unchanged.
fn v2_identity() -> u64 {
    b"own-starter-tp-v2:normal-melee-100:incoming-50:ws-return-landed-normal-hit-per-weapon-delay:cap3000:miss-magic-heal0:clear-rest-equip-job-death:travel-save-retain"
        .iter().fold(0xcbf29ce484222325, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x100000001b3))
}
fn legacy_identity() -> u64 {
    b"own-starter-tp-v1:normal-melee-100:incoming-50:cap3000:miss-magic-heal0:clear-rest-equip-job-death:travel-save-retain"
        .iter().fold(0xcbf29ce484222325, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x100000001b3))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn an_authored_outgoing_percent_raises_only_the_outgoing_return() {
        let career =
            Career::start_campaign(crate::jobs::Job::Monk, crate::campaign::Campaign::SanDoria)
                .unwrap();
        let mut plain = Tactical::start(career).unwrap();
        let mut boosted = Tactical::start(career).unwrap();
        plain.normal_impact(true, 1, 240);
        boosted.normal_impact_with_percent(true, 1, 240, 25);
        assert_eq!(plain.amount(), OUTGOING_TP);
        assert_eq!(boosted.amount(), OUTGOING_TP + OUTGOING_TP / 4);
        // An incoming return never takes the percent, and a miss earns nothing.
        let mut incoming = Tactical::start(career).unwrap();
        let mut boosted_incoming = Tactical::start(career).unwrap();
        incoming.normal_impact_with_percent(false, 1, 240, 0);
        boosted_incoming.normal_impact_with_percent(false, 1, 240, 50);
        assert_eq!(incoming.amount(), INCOMING_TP);
        assert_eq!(boosted_incoming.amount(), INCOMING_TP);
        let mut missed = Tactical::start(career).unwrap();
        missed.normal_impact_with_percent(true, 0, 240, 25);
        assert_eq!(missed.amount(), 0);
    }
    #[test]
    fn adopted_normal_hits_use_delay_tp_misses_do_not_and_legacy_remains_fixed() {
        let c = Career::start_campaign(
            crate::jobs::Job::Warrior,
            crate::campaign::Campaign::SanDoria,
        )
        .unwrap();
        let mut modern = Tactical::start(c).unwrap();
        modern.adopt_melee(c, [0; 4]).unwrap();
        modern.normal_impact(true, 0, 228);
        assert_eq!(modern.amount(), 0);
        modern.normal_impact(true, 1, 228);
        assert_eq!(modern.amount(), 61);
        modern.normal_impact(false, 1, 240);
        assert_eq!(modern.amount(), 82);
        modern.normal_impact(true, 1, 288);
        assert_eq!(modern.amount(), 158);
        let mut legacy = Tactical::start(c).unwrap();
        legacy.normal_impact(true, 1, 228);
        legacy.normal_impact(false, 1, 240);
        assert_eq!(legacy.amount(), 150);
    }
    #[test]
    fn bounded_gains_codec_and_future_rules_rejection() {
        let mut state = Tactical {
            read_identity: None,
            enabled: true,
            amount: 0,
            skills: Default::default(),
            abilities: Default::default(),
        };
        state.hit(true, 0);
        assert_eq!(state.amount(), 0);
        state.hit(true, 1);
        state.hit(false, 1);
        assert_eq!(state.amount(), 150);
        for _ in 0..100 {
            state.hit(true, u16::MAX);
        }
        assert_eq!(state.amount(), MAX_TP);
        assert_eq!(Tactical::decode(&state.encode()).unwrap(), state);
        let mut legacy = state.encode();
        legacy[8..].copy_from_slice(&v2_identity().to_le_bytes());
        assert_eq!(Tactical::decode(&legacy).unwrap(), state);
        legacy[8..].copy_from_slice(&legacy_identity().to_le_bytes());
        assert_eq!(Tactical::decode(&legacy).unwrap(), state);
        assert_eq!(
            Tactical::decode(&legacy).unwrap().encode()[8..],
            identity().to_le_bytes()
        );
        // Checked as read, an earlier record is canonical in its own bytes.
        for rules in [v2_identity(), legacy_identity(), identity()] {
            legacy[8..].copy_from_slice(&rules.to_le_bytes());
            let read = Tactical::decode(&legacy).unwrap();
            assert_eq!(as_read(|| read.encode()), legacy);
            assert_eq!(read.encode()[8..], identity().to_le_bytes());
        }
        assert_eq!(as_read(|| state.encode()), state.encode());
        for at in [0, 6, 8, 15] {
            let mut bytes = state.encode();
            bytes[at] ^= 1;
            assert!(Tactical::decode(&bytes).is_err());
        }
        let mut bytes = state.encode();
        bytes[4..6].copy_from_slice(&3001u16.to_le_bytes());
        assert!(Tactical::decode(&bytes).is_err());
        state.clear();
        assert!(state.enabled());
        assert_eq!(state.amount(), 0);
        let mut old = Tactical::default();
        old.hit(true, 20);
        assert_eq!(old, Tactical::default());
        assert_eq!(Tactical::decode(&[0; RECORD_SIZE]).unwrap(), old);
    }
}
