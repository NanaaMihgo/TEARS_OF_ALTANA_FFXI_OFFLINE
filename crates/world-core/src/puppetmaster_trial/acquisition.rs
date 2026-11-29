//! Pure earned-certificate progress for the independent PUP trial foundation.
//! No method authenticates a world event, exposes a command or adopts content.
//! The future authority must capture the cycle at NEW encounter admission and
//! submit it only from that exact encounter's actual victory transition.
use crate::{
    inventory::{Bag, Item},
    jobs::{Career, Job},
    storage::Storage,
};

pub const RECORD_SIZE: usize = 128;
pub const SOURCE: &str = include_str!("../../content/campaign/puppetmaster_trial.txt");
pub const TESTIMONY: Item = Item::PuppetmasterTestimony;
pub const MIN_LEVEL: u8 = 66;
pub const STATION_AREA: u16 = 230;
pub const STATION_ACTOR: u32 = 0x010e6061;
pub const SOURCE_AREA: u16 = 162;
pub const SOURCE_ACTOR: u32 = 0x010a20bf;
const MAGIC: &[u8; 4] = b"PPA1";

pub fn identity() -> u64 {
    let mut bytes = SOURCE.as_bytes().to_vec();
    bytes
        .extend(b"PPA1:128:revision1:header16:stage16:cycle20:rest-zero:captured-cycle-witness-v1");
    bytes.extend((TESTIMONY as u32).to_le_bytes());
    bytes.push(MIN_LEVEL);
    bytes.extend(STATION_AREA.to_le_bytes());
    bytes.extend(STATION_ACTOR.to_le_bytes());
    bytes.extend(SOURCE_AREA.to_le_bytes());
    bytes.extend(SOURCE_ACTOR.to_le_bytes());
    bytes.extend([
        Stage::Idle as u8,
        Stage::Accepted as u8,
        Stage::Ready as u8,
        Stage::Issued as u8,
        Stage::Spent as u8,
    ]);
    crate::area::fingerprint(&bytes)
}
pub fn validate_definition() -> Result<(), String> {
    if !SOURCE.starts_with("FFXI_PUPPETMASTER_TRIAL 1\n")
        || !SOURCE.lines().any(|line| {
            line == format!("station {STATION_AREA} {STATION_ACTOR:#010x} Endracion authored-local-alternative")
        })
        || !SOURCE.lines().any(|line| {
            line == format!("source {SOURCE_AREA} {SOURCE_ACTOR:#010x} Demon_Knight actual-new-postaccept-victory-only authored-certificate-not-native-drop")
        })
        || !SOURCE.lines().any(|line| line == format!("eligibility main-PUP level{MIN_LEVEL} three-completed-PWR-artifact-quest-receipts no-equipment-possession-shortcut"))
        || !SOURCE.contains("no-Authority-process-local-tick-ordering")
        || !SOURCE.contains("no-playable-command no-admission-claim")
        || !SOURCE.contains("capture-current-cycle-at-new-encounter-admission")
        || !SOURCE.contains("delivery-GATED")
        || TESTIMONY as u32 != 2333
        || TESTIMONY.testimony_job() != Some(Job::Puppetmaster)
        || !TESTIMONY.stars_rare()
    {
        return Err("Unknown Puppetmaster proof foundation".into());
    }
    Ok(())
}

/// Source position, quietness, living actor and ordinary campaign checks belong
/// to the future authority boundary, not this inventory-independent predicate.
pub fn eligibility(career: Career, three_af: bool) -> Option<&'static str> {
    if career.main() != Some(Job::Puppetmaster) {
        Some("Use main Puppetmaster")
    } else if crate::melee_skills::career_level(career) < MIN_LEVEL {
        Some("Earn main Puppetmaster66")
    } else if !three_af {
        Some("Complete all three Puppetmaster artifact quests")
    } else {
        None
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Stage {
    #[default]
    Idle,
    Accepted,
    Ready,
    Issued,
    Spent,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Proof {
    stage: Stage,
    cycle: u32,
}
fn owns_testimony(bag: Bag, storage: Storage) -> bool {
    bag.count(TESTIMONY) > 0 || storage.count(TESTIMONY) > 0
}
impl Proof {
    pub fn used(self) -> bool {
        self != Self::default()
    }
    pub fn stage(self) -> Stage {
        self.stage
    }
    pub fn cycle(self) -> u32 {
        self.cycle
    }
    /// An issued item that was discarded/lost also requires a new cycle/victory.
    /// An accepted or claimable proof is retained rather than silently reset.
    pub fn accept(
        &mut self,
        career: Career,
        three_af: bool,
        bag: Bag,
        storage: Storage,
    ) -> Result<bool, String> {
        self.validate()?;
        if eligibility(career, three_af).is_some()
            || owns_testimony(bag, storage)
            || !matches!(self.stage, Stage::Idle | Stage::Issued | Stage::Spent)
        {
            return Ok(false);
        }
        let cycle = self
            .cycle
            .checked_add(1)
            .ok_or("Puppetmaster proof cycle exhausted")?;
        *self = Self {
            stage: Stage::Accepted,
            cycle,
        };
        Ok(true)
    }
    /// Trusted future authority callback ONLY. Matching arguments are necessary
    /// but cannot prove that a battle occurred: a queried/restored old Won round
    /// must never call this. The witness cycle was captured at its admission.
    pub fn record_victory(
        &mut self,
        area: u16,
        actor: u32,
        accepted_cycle: u32,
    ) -> Result<bool, String> {
        self.validate()?;
        if self.stage != Stage::Accepted
            || accepted_cycle == 0
            || accepted_cycle != self.cycle
            || area != SOURCE_AREA
            || actor != SOURCE_ACTOR
        {
            return Ok(false);
        }
        self.stage = Stage::Ready;
        Ok(true)
    }
    /// The future caller authenticates checked Endracion return before this
    /// transaction. Full bags and either duplicate location retain Ready proof.
    pub fn claim(&mut self, bag: &mut Bag, storage: Storage) -> Result<bool, String> {
        self.validate()?;
        if self.stage != Stage::Ready || owns_testimony(*bag, storage) {
            return Ok(false);
        }
        let mut candidate = *bag;
        if !candidate.add(TESTIMONY, 1) {
            return Ok(false);
        }
        self.stage = Stage::Issued;
        *bag = candidate;
        Ok(true)
    }
    /// Future actual arena admission only, after every actor/arrival/lifecycle
    /// check, including absence of a stored duplicate. The caller stages this
    /// with its own admission receipt atomically.
    /// Invitation, transport, failed entry and queries must never consume it.
    pub fn consume(&mut self, bag: &mut Bag) -> Result<bool, String> {
        self.validate()?;
        if self.stage != Stage::Issued || bag.count(TESTIMONY) != 1 {
            return Ok(false);
        }
        let mut candidate = *bag;
        if !candidate.remove(TESTIMONY, 1) {
            return Ok(false);
        }
        self.stage = Stage::Spent;
        *bag = candidate;
        Ok(true)
    }
    pub fn validate(self) -> Result<(), String> {
        if (self.stage == Stage::Idle) != (self.cycle == 0) {
            return Err("Puppetmaster proof stage/cycle mismatch".into());
        }
        Ok(())
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        let mut bytes = [0; RECORD_SIZE];
        if !self.used() {
            return bytes;
        }
        bytes[..4].copy_from_slice(MAGIC);
        bytes[4..8].copy_from_slice(&1u32.to_le_bytes());
        bytes[8..16].copy_from_slice(&identity().to_le_bytes());
        bytes[16] = self.stage as u8;
        bytes[20..24].copy_from_slice(&self.cycle.to_le_bytes());
        bytes
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() != RECORD_SIZE {
            return Err("Unknown Puppetmaster proof extent".into());
        }
        if bytes.iter().all(|b| *b == 0) {
            return Ok(Self::default());
        }
        validate_definition()?;
        if &bytes[..4] != MAGIC
            || bytes[4..8] != 1u32.to_le_bytes()
            || bytes[8..16] != identity().to_le_bytes()
        {
            return Err("Unknown Puppetmaster proof revision/source".into());
        }
        let stage = match bytes[16] {
            1 => Stage::Accepted,
            2 => Stage::Ready,
            3 => Stage::Issued,
            4 => Stage::Spent,
            _ => return Err("Unknown Puppetmaster proof stage".into()),
        };
        let proof = Self {
            stage,
            cycle: u32::from_le_bytes(bytes[20..24].try_into().unwrap()),
        };
        proof.validate()?;
        if proof.encode() != bytes {
            return Err("Noncanonical Puppetmaster proof padding".into());
        }
        Ok(proof)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{campaign::Campaign, inventory::Stack};

    fn career(job: Job, level: u8) -> Career {
        let mut c = Career::start_campaign_encounters(Job::Warrior, Campaign::SanDoria).unwrap();
        c.unlock_first_limit_break().unwrap();
        c.unlock_mountains().unwrap();
        c.unlock_crests().unwrap();
        c.unlock_clouds().unwrap();
        let rules = crate::job_content::rules_for(c).unwrap();
        let mut bytes = c.encode(rules).unwrap();
        bytes[4] = job as u8;
        let mut c = Career::decode(&bytes, rules).unwrap();
        c.award(
            crate::campaign::progression()
                .unwrap()
                .threshold(level)
                .unwrap(),
            rules,
        )
        .unwrap();
        c
    }
    fn accepted() -> (Proof, Bag) {
        let mut p = Proof::default();
        let bag = Bag::default();
        assert!(p
            .accept(career(Job::Puppetmaster, 66), true, bag, Storage::default())
            .unwrap());
        (p, bag)
    }
    fn ready() -> (Proof, Bag) {
        let (mut p, bag) = accepted();
        assert!(p
            .record_victory(SOURCE_AREA, SOURCE_ACTOR, p.cycle())
            .unwrap());
        (p, bag)
    }
    fn stored_testimony(c: Career) -> Storage {
        let mut bytes = [0; crate::storage::RECORD_SIZE];
        bytes[..4].copy_from_slice(b"STO1");
        bytes[4..8].copy_from_slice(&1u32.to_le_bytes());
        bytes[8..12].copy_from_slice(&(TESTIMONY as u32).to_le_bytes());
        bytes[12..16].copy_from_slice(&1u32.to_le_bytes());
        Storage::decode(&bytes, c).unwrap()
    }
    #[test]
    fn puppetmaster_trial_proof_eligibility_is_main66_and_all_three_receipts() {
        validate_definition().unwrap();
        let mut p = Proof::default();
        for (c, af) in [
            (career(Job::Warrior, 66), true),
            (career(Job::Puppetmaster, 65), true),
            (career(Job::Puppetmaster, 66), false),
        ] {
            assert!(!p.accept(c, af, Bag::default(), Storage::default()).unwrap());
            assert_eq!(p, Proof::default());
        }
        assert!(p
            .accept(
                career(Job::Puppetmaster, 66),
                true,
                Bag::default(),
                Storage::default()
            )
            .unwrap());
        assert_eq!(p.stage(), Stage::Accepted);
        assert_eq!(p.cycle(), 1);
    }
    #[test]
    fn puppetmaster_trial_proof_requires_current_captured_cycle_and_exact_source() {
        let (mut p, mut bag) = accepted();
        let before = p;
        for args in [
            (161, SOURCE_ACTOR, 1),
            (SOURCE_AREA, SOURCE_ACTOR - 1, 1),
            (SOURCE_AREA, SOURCE_ACTOR, 0),
            (SOURCE_AREA, SOURCE_ACTOR, 2),
        ] {
            assert!(!p.record_victory(args.0, args.1, args.2).unwrap());
            assert_eq!(p, before);
        }
        assert!(p.record_victory(SOURCE_AREA, SOURCE_ACTOR, 1).unwrap());
        let mut p = Proof::decode(&p.encode()).unwrap();
        assert!(p.claim(&mut bag, Storage::default()).unwrap());
        let issued = p;
        assert!(!p.claim(&mut bag, Storage::default()).unwrap());
        assert_eq!(p, issued);
        assert!(p.consume(&mut bag).unwrap());
        assert_eq!(bag.count(TESTIMONY), 0);
        assert!(!p.consume(&mut bag).unwrap());
        assert!(p
            .accept(career(Job::Puppetmaster, 66), true, bag, Storage::default())
            .unwrap());
        assert_eq!(p.cycle(), 2);
        let mut p = Proof::decode(&p.encode()).unwrap();
        assert!(!p.record_victory(SOURCE_AREA, SOURCE_ACTOR, 1).unwrap());
        assert!(p.record_victory(SOURCE_AREA, SOURCE_ACTOR, 2).unwrap());
    }
    #[test]
    fn puppetmaster_trial_proof_full_bag_and_stored_duplicate_preserve_claimable_progress() {
        let (mut p, mut bag) = ready();
        bag.stacks.fill(Stack::default());
        for item in [
            Item::WarriorTestimony,
            Item::MonkTestimony,
            Item::WhiteMageTestimony,
            Item::BlackMageTestimony,
            Item::RedMageTestimony,
            Item::ThiefTestimony,
            Item::PaladinTestimony,
            Item::DarkKnightTestimony,
        ] {
            assert!(bag.add(item, 1));
        }
        let before = (p, bag);
        assert!(!p.claim(&mut bag, Storage::default()).unwrap());
        assert_eq!((p, bag), before);
        assert!(bag.remove(Item::WarriorTestimony, 1));
        let stored = stored_testimony(career(Job::Puppetmaster, 66));
        let before = (p, bag);
        assert!(!p.claim(&mut bag, stored).unwrap());
        assert_eq!((p, bag), before);
        assert!(p.claim(&mut bag, Storage::default()).unwrap());
        assert_eq!(bag.count(TESTIMONY), 1);
    }
    #[test]
    fn puppetmaster_trial_proof_missing_issued_item_requires_fresh_victory_and_does_not_wrap() {
        let (mut p, mut bag) = ready();
        assert!(p.claim(&mut bag, Storage::default()).unwrap());
        assert!(!p
            .accept(career(Job::Puppetmaster, 66), true, bag, Storage::default())
            .unwrap());
        assert!(bag.remove(TESTIMONY, 1));
        let missing = p;
        assert!(!p.consume(&mut bag).unwrap());
        assert_eq!(p, missing);
        assert!(p
            .accept(career(Job::Puppetmaster, 66), true, bag, Storage::default())
            .unwrap());
        assert_eq!(p.stage(), Stage::Accepted);
        assert_eq!(p.cycle(), 2);
        assert!(!p.claim(&mut bag, Storage::default()).unwrap());
        let mut exhausted = Proof {
            stage: Stage::Spent,
            cycle: u32::MAX,
        };
        let before = exhausted;
        assert!(exhausted
            .accept(career(Job::Puppetmaster, 66), true, bag, Storage::default())
            .is_err());
        assert_eq!(exhausted, before);
    }
    #[test]
    fn puppetmaster_trial_proof_codec_roundtrips_every_stage_and_rejects_reserved_or_unknown() {
        assert_eq!(Proof::default().encode(), [0; RECORD_SIZE]);
        assert_eq!(Proof::decode(&[0; RECORD_SIZE]).unwrap(), Proof::default());
        for stage in [Stage::Accepted, Stage::Ready, Stage::Issued, Stage::Spent] {
            let p = Proof { stage, cycle: 7 };
            let bytes = p.encode();
            assert_eq!(Proof::decode(&bytes).unwrap(), p);
            for at in [0, 4, 8, 16, 17, 18, 19, 24, 63, 127] {
                let mut bad = bytes;
                bad[at] ^= 0x80;
                assert!(Proof::decode(&bad).is_err(), "corrupt byte {at}");
            }
            let mut bad = bytes;
            bad[20..24].fill(0);
            assert!(Proof::decode(&bad).is_err());
        }
        assert!(Proof::decode(&[0; RECORD_SIZE - 1]).is_err());
        let mut bad = [0; RECORD_SIZE];
        bad[127] = 1;
        assert!(Proof::decode(&bad).is_err());
    }
}
