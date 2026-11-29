//! Independent earned Stringing Pummel study. This authored offline commission
//! does not implement the original Nyzul/Salaheem/Zalsuhm/Mythic acquisition.
//! Source, payment, inventory and actual combat receipts remain authority-owned.
use crate::{
    equipment::Weapon,
    inventory::{Bag, Item},
    jobs::{Career, Job},
    melee_skills::Skill,
    puppetmaster_rewards::Book,
    puppetmaster_toolkit, puppetmaster_trial,
    skillchains::{self, Chain},
    storage::Storage,
};

pub const SOURCE: &str = include_str!("../content/campaign/puppetmaster-stringing.txt");
pub const RECORD_SIZE: usize = 128;
pub const COMMISSION_GIL: u32 = 15_000;
pub const STUDY_POINTS: u16 = 250;
pub const MIN_LEVEL: u8 = 75;
pub const STATION_AREA: u16 = 230;
pub const STATION_SCENE: u64 = crate::campaign::SOUTHERN_SAN_DORIA;
pub const STATION_ACTOR: u32 = crate::puppetmaster_gear::STATION;
pub const WEAPON: Weapon = Weapon {
    item: Item::InfernoClaws,
    level: MIN_LEVEL,
    jobs: 0x0004_0000,
    // Description-cross-checked H2H additions. Raw18/289 include storage
    // offsets3/240 and are not the damage/delay bonuses used by combat.
    damage: 15,
    client_delay: 49,
};
const MAGIC: &[u8; 4] = b"PSR1";
const REVISION: u32 = 1;
const CREDIT_TOTALS: [u16; 4] = [1, 2, 3, 5];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Action {
    Adopt = 1,
    Commission = 2,
    Report = 3,
}
impl Action {
    pub fn decode(tag: u8) -> Result<Self, String> {
        match tag {
            1 => Ok(Self::Adopt),
            2 => Ok(Self::Commission),
            3 => Ok(Self::Report),
            _ => Err("Unknown independent Stringing action".into()),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Stage {
    #[default]
    Absent = 0,
    Idle = 1,
    Studying = 2,
    Ready = 3,
    Learned = 4,
}
impl Stage {
    fn decode(tag: u8) -> Result<Self, String> {
        match tag {
            0 => Ok(Self::Absent),
            1 => Ok(Self::Idle),
            2 => Ok(Self::Studying),
            3 => Ok(Self::Ready),
            4 => Ok(Self::Learned),
            _ => Err("Unknown independent Stringing stage".into()),
        }
    }
}

/// Only this new extent names the commission/study policy. No frozen toolkit,
/// feedback, weapon-skill, equipment or artifact identity is extended.
pub fn identity() -> u64 {
    let mut bytes = SOURCE.as_bytes().to_vec();
    bytes.extend(b"PSR1:revision4:identity8:stage16:points18:last-credit24:issue-serial32:reserved-zero:absence-all-zero");
    bytes.extend((RECORD_SIZE as u64).to_le_bytes());
    bytes.extend(REVISION.to_le_bytes());
    bytes.extend(COMMISSION_GIL.to_le_bytes());
    bytes.extend(STUDY_POINTS.to_le_bytes());
    bytes.extend([
        MIN_LEVEL,
        Stage::Absent as u8,
        Stage::Idle as u8,
        Stage::Studying as u8,
        Stage::Ready as u8,
        Stage::Learned as u8,
        Action::Adopt as u8,
        Action::Commission as u8,
        Action::Report as u8,
    ]);
    bytes.extend((WEAPON.item as u32).to_le_bytes());
    bytes.extend(WEAPON.jobs.to_le_bytes());
    bytes.extend(WEAPON.damage.to_le_bytes());
    bytes.extend(WEAPON.client_delay.to_le_bytes());
    bytes.extend(STATION_AREA.to_le_bytes());
    bytes.extend(STATION_SCENE.to_le_bytes());
    bytes.extend(STATION_ACTOR.to_le_bytes());
    for total in CREDIT_TOTALS {
        bytes.extend(total.to_le_bytes());
    }
    crate::area::fingerprint(&bytes)
}

pub fn is_weapon(item: Item) -> bool {
    item == WEAPON.item
}
pub fn family(item: Item) -> Option<Skill> {
    is_weapon(item).then_some(Skill::HandToHand)
}

pub fn validate_definition() -> Result<(), String> {
    let weapon = format!(
        "weapon Inferno-Claws native{} jobs0x{:08x} level{} H2H-skill1 damage-bonus{} delay-bonus{} stack1",
        WEAPON.item as u32, WEAPON.jobs, WEAPON.level, WEAPON.damage, WEAPON.client_delay
    );
    let commission = format!("commission mainPUP{MIN_LEVEL} earned-Starter three-AF-quests completed-independent-PUP-trial-report gil{COMMISSION_GIL} exactly-one-owned-weapon");
    let source = format!("source Southern-San-dOria area{STATION_AREA} Endracion actor0x{STATION_ACTOR:08x} quiet-range-LOS-authenticated");
    let study = format!("study points{STUDY_POINTS} actual-paid-master-WS exact-owned-equipped18754 actual-XP-eligible-encounter landed-contact");
    let record = format!("receipt PSR1 revision{REVISION} size{RECORD_SIZE} stage16 points18 last-credit-tick24 issue-serial32 unused-zero absence-all-zero");
    let credit = format!("credit total{} chain-level1-total{} chain-level2-total{} chain-level3-total{} once-per-master-action monotonic-sourceclock-plus1", CREDIT_TOTALS[0], CREDIT_TOTALS[1], CREDIT_TOTALS[2], CREDIT_TOTALS[3]);
    if WEAPON.item as u32 != 18754
        || WEAPON.jobs != 1 << Job::Puppetmaster as u8
        || !SOURCE.lines().any(|line| line == weapon)
        || !SOURCE.lines().any(|line| line == commission)
        || !SOURCE.lines().any(|line| line == source)
        || !SOURCE.lines().any(|line| line == study)
        || !SOURCE.lines().any(|line| line == record)
        || !SOURCE.lines().any(|line| line == credit)
        || [Chain::Liquefaction, Chain::Gravitation, Chain::Light]
            .into_iter()
            .map(skillchains::level)
            .ne([1, 2, 3])
    {
        return Err("Independent Stringing policy differs from its source".into());
    }
    Field::default().validate()
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Field {
    stage: Stage,
    points: u16,
    last_credit_tick: u64,
    issue_serial: u32,
}
impl Field {
    pub fn adopted(self) -> bool {
        self.stage != Stage::Absent
    }
    pub fn used(self) -> bool {
        self.adopted()
    }
    pub fn stage(self) -> Stage {
        self.stage
    }
    pub fn points(self) -> u16 {
        self.points
    }
    pub fn last_credit_tick(self) -> u64 {
        self.last_credit_tick
    }
    pub fn issue_serial(self) -> u32 {
        self.issue_serial
    }
    pub fn issued(self) -> bool {
        self.issue_serial > 0
            && matches!(self.stage, Stage::Studying | Stage::Ready | Stage::Learned)
    }
    pub fn permanent(self) -> bool {
        self.stage == Stage::Learned
    }
    pub fn temporary(self) -> bool {
        self.stage == Stage::Ready
    }
    /// A legitimately paid native12 window survives subsequent unequip. The
    /// actual use guard separately authenticates current job and weapon family.
    pub fn window_authorized(self) -> bool {
        matches!(self.stage, Stage::Ready | Stage::Learned)
    }
    pub fn validate(self) -> Result<(), String> {
        let legal = match self.stage {
            Stage::Absent | Stage::Idle => {
                self.points == 0 && self.last_credit_tick == 0 && self.issue_serial == 0
            }
            Stage::Studying => {
                self.issue_serial > 0
                    && self.points < STUDY_POINTS
                    && (self.points == 0) == (self.last_credit_tick == 0)
            }
            Stage::Ready | Stage::Learned => {
                self.issue_serial > 0 && self.points == STUDY_POINTS && self.last_credit_tick > 0
            }
        };
        if !legal {
            return Err("Independent Stringing stage, points or issue receipt disagree".into());
        }
        Ok(())
    }
    pub fn adopt(&mut self) -> bool {
        if *self != Self::default() {
            return false;
        }
        self.stage = Stage::Idle;
        true
    }
    /// An accepted issue/recovery consumes a new serial even when permanent
    /// learning is unchanged. Caller publishes this with the paid item atomically.
    pub fn issue(&mut self) -> Result<bool, String> {
        self.validate()?;
        if !self.adopted() {
            return Err("Adopt independent Stringing study before commissioning".into());
        }
        let next = self
            .issue_serial
            .checked_add(1)
            .ok_or("Independent Stringing issue serial exhausted")?;
        self.issue_serial = next;
        if !self.permanent() {
            self.stage = Stage::Studying;
            self.points = 0;
            self.last_credit_tick = 0;
        }
        Ok(true)
    }
    /// One authenticated actual master action gives a total award, including
    /// any actual player chain closure. It never awards each contact/recipient.
    pub fn credit(&mut self, event: u64, chain: Option<Chain>) -> bool {
        if self.stage != Stage::Studying || event == 0 || event <= self.last_credit_tick {
            return false;
        }
        let amount = match chain.map(skillchains::level) {
            None => CREDIT_TOTALS[0],
            Some(1) => CREDIT_TOTALS[1],
            Some(2) => CREDIT_TOTALS[2],
            Some(3) => CREDIT_TOTALS[3],
            _ => return false,
        };
        self.points = self.points.saturating_add(amount).min(STUDY_POINTS);
        self.last_credit_tick = event;
        if self.points == STUDY_POINTS {
            self.stage = Stage::Ready;
        }
        true
    }
    pub fn report(&mut self) -> bool {
        if self.stage != Stage::Ready {
            return false;
        }
        self.stage = Stage::Learned;
        true
    }
    pub fn encode(self) -> Result<[u8; RECORD_SIZE], String> {
        self.validate()?;
        let mut bytes = [0; RECORD_SIZE];
        if !self.used() {
            return Ok(bytes);
        }
        bytes[..4].copy_from_slice(MAGIC);
        bytes[4..8].copy_from_slice(&REVISION.to_le_bytes());
        bytes[8..16].copy_from_slice(&identity().to_le_bytes());
        bytes[16] = self.stage as u8;
        bytes[18..20].copy_from_slice(&self.points.to_le_bytes());
        bytes[24..32].copy_from_slice(&self.last_credit_tick.to_le_bytes());
        bytes[32..36].copy_from_slice(&self.issue_serial.to_le_bytes());
        Ok(bytes)
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() != RECORD_SIZE {
            return Err("Independent Stringing record has the wrong extent".into());
        }
        if bytes.iter().all(|byte| *byte == 0) {
            return Ok(Self::default());
        }
        if &bytes[..4] != MAGIC
            || bytes[4..8] != REVISION.to_le_bytes()
            || bytes[8..16] != identity().to_le_bytes()
        {
            return Err("Unknown independent Stringing revision or policy".into());
        }
        let field = Self {
            stage: Stage::decode(bytes[16])?,
            points: u16::from_le_bytes(bytes[18..20].try_into().unwrap()),
            last_credit_tick: u64::from_le_bytes(bytes[24..32].try_into().unwrap()),
            issue_serial: u32::from_le_bytes(bytes[32..36].try_into().unwrap()),
        };
        if field.encode()? != bytes {
            return Err("Independent Stringing record is not canonical".into());
        }
        Ok(field)
    }
}

/// Authenticate only this extent's dependencies. Current main-job restrictions
/// apply when using/issuing, while earned study survives a legitimate job change.
pub fn validate_context(
    field: Field,
    career: Career,
    bag: Bag,
    rewards: Book,
    trial: puppetmaster_trial::Field,
    toolkit: puppetmaster_toolkit::Field,
) -> Result<(), String> {
    validate_holdings(field, bag, Storage::default())?;
    if !field.used() {
        return Ok(());
    }
    rewards.validate()?;
    toolkit.validate()?;
    if !toolkit.adopted() || !rewards.starter_earned() {
        return Err("Independent Stringing needs its earned Starter and adopted toolkit".into());
    }
    if field.issued() {
        trial.validate()?;
        // The issued source receipt retains the enforced-at-issue level75
        // prerequisite across legitimate later EXP loss. Current use/commission
        // gates still require main75; history itself is not a level grant.
        if !rewards.three_artifact_quests_complete() || !trial.progress.completed() {
            return Err(
                "Independent Stringing lacks its earned PUP75, artifacts or trial report".into(),
            );
        }
    }
    if bag.weapon == Some(WEAPON.item)
        && (career.main() != Some(Job::Puppetmaster)
            || crate::melee_skills::career_level(career) < MIN_LEVEL)
    {
        return Err("Equipped Inferno Claws require main Puppetmaster75".into());
    }
    Ok(())
}

/// Both persistence boundaries additionally authenticate storage. No native
/// Nyzul loot receipt exists yet; every owned18754 currently needs this issue.
pub fn validate_holdings(field: Field, bag: Bag, storage: Storage) -> Result<(), String> {
    field.validate()?;
    let owned = u32::from(bag.count(WEAPON.item)) + u32::from(storage.count(WEAPON.item));
    if owned > 1 || owned > 0 && !field.issued() {
        return Err("Inferno Claws ownership disagrees with its independent issue receipt".into());
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::{artifact_chains::Piece, campaign::Campaign, puppetmaster_rewards::Component};

    fn studying() -> Field {
        let mut field = Field::default();
        assert!(field.adopt());
        assert!(field.issue().unwrap());
        field
    }
    fn ready() -> Field {
        let mut field = studying();
        for event in 1..=50 {
            assert!(field.credit(event, Some(Chain::Light)));
        }
        field
    }

    #[test]
    fn puppetmaster_stringing_study_is_monotonic_once_per_action_and_capped() {
        validate_definition().unwrap();
        let mut field = Field::default();
        assert!(!field.credit(1, None));
        assert!(!field.report());
        assert!(field.issue().is_err());
        assert_eq!(field, Field::default());
        assert!(field.adopt());
        assert!(!field.adopt());
        assert!(!field.credit(1, Some(Chain::Light)));
        assert!(field.issue().unwrap());
        for (event, chain, total) in [
            (1, None, 1),
            (2, Some(Chain::Liquefaction), 3),
            (3, Some(Chain::Gravitation), 6),
            (4, Some(Chain::Light), 11),
        ] {
            assert!(field.credit(event, chain));
            assert_eq!(field.points(), total);
            let paid = field;
            assert!(!field.credit(event, Some(Chain::Darkness)));
            assert!(!field.credit(0, None));
            assert!(!field.credit(event - 1, None));
            assert_eq!(field, paid);
            field = Field::decode(&field.encode().unwrap()).unwrap();
            assert!(!field.credit(event, chain));
        }
        for event in 5..=51 {
            assert!(field.credit(event, Some(Chain::Darkness)));
        }
        assert_eq!(field.points(), 246);
        assert!(field.credit(52, Some(Chain::Light)));
        assert_eq!(field.points(), STUDY_POINTS);
        assert!(field.temporary());
        assert!(field.window_authorized());
        assert!(!field.permanent());
        let ready = field;
        assert!(!field.credit(53, None));
        assert_eq!(field, ready);
        assert!(field.report());
        assert!(field.permanent());
        assert!(field.window_authorized());
        assert!(!field.temporary());
        let learned = field;
        assert!(!field.report());
        assert!(!field.credit(54, Some(Chain::Light)));
        assert_eq!(field, learned);
    }

    #[test]
    fn puppetmaster_stringing_recovery_serial_distinguishes_reset_and_permanence() {
        let mut field = studying();
        assert!(field.credit(10, Some(Chain::Gravitation)));
        assert!(field.issue().unwrap());
        assert_eq!(
            (
                field.stage(),
                field.points(),
                field.last_credit_tick(),
                field.issue_serial()
            ),
            (Stage::Studying, 0, 0, 2)
        );
        let mut field = ready();
        assert!(field.issue().unwrap());
        assert_eq!(
            (
                field.stage(),
                field.points(),
                field.last_credit_tick(),
                field.issue_serial()
            ),
            (Stage::Studying, 0, 0, 2)
        );
        let mut field = ready();
        assert!(field.report());
        let earned = (field.points(), field.last_credit_tick());
        assert!(field.issue().unwrap());
        assert_eq!(field.issue_serial(), 2);
        assert!(field.permanent());
        assert_eq!((field.points(), field.last_credit_tick()), earned);
        field.issue_serial = u32::MAX;
        let exhausted = field;
        assert!(field.issue().is_err());
        assert_eq!(field, exhausted);
    }

    #[test]
    fn puppetmaster_stringing_codec_rejects_unknown_reserved_and_impossible_records() {
        assert_eq!(Field::default().encode().unwrap(), [0; RECORD_SIZE]);
        assert_eq!(Field::decode(&[0; RECORD_SIZE]).unwrap(), Field::default());
        let mut idle = Field::default();
        assert!(idle.adopt());
        for field in [idle, studying(), ready(), {
            let mut f = ready();
            f.report();
            f
        }] {
            let encoded = field.encode().unwrap();
            assert_eq!(Field::decode(&encoded).unwrap(), field);
            for offset in [0, 4, 8, 17, 20, 23, 36, 127] {
                let mut damaged = encoded;
                damaged[offset] ^= 1;
                assert!(Field::decode(&damaged).is_err(), "offset{offset}");
            }
            assert!(Field::decode(&encoded[..127]).is_err());
            let mut oversized = encoded.to_vec();
            oversized.push(0);
            assert!(Field::decode(&oversized).is_err());
        }
        let valid = ready().encode().unwrap();
        for (stage, points, event, serial) in [
            (0, 0, 0, 0),
            (1, 0, 0, 1),
            (2, 250, 5, 1),
            (2, 1, 0, 1),
            (2, 0, 1, 1),
            (3, 249, 5, 1),
            (3, 250, 0, 1),
            (4, 250, 5, 0),
            (255, 250, 5, 1),
        ] {
            let mut invalid = valid;
            invalid[16] = stage;
            invalid[18..20].copy_from_slice(&(points as u16).to_le_bytes());
            invalid[24..32].copy_from_slice(&(event as u64).to_le_bytes());
            invalid[32..36].copy_from_slice(&(serial as u32).to_le_bytes());
            assert!(Field::decode(&invalid).is_err());
        }
        for (tag, action) in [
            (1, Action::Adopt),
            (2, Action::Commission),
            (3, Action::Report),
        ] {
            assert_eq!(Action::decode(tag).unwrap(), action);
        }
        for tag in [0, 4, 255] {
            assert!(Action::decode(tag).is_err());
        }
        assert_eq!(family(Item::InfernoClaws), Some(Skill::HandToHand));
        assert_eq!(family(Item::Cesti), None);
    }

    /// Pure-domain admission fixture, with trusted seeded AF victory receipts
    /// and concession. This is not actual combat, NPC entry or disk acceptance.
    pub(crate) fn earned_context() -> (
        Career,
        Book,
        puppetmaster_trial::Field,
        puppetmaster_toolkit::Field,
    ) {
        let mut career =
            Career::start_campaign_encounters(Job::Puppetmaster, Campaign::SanDoria).unwrap();
        career.unlock_first_limit_break().unwrap();
        career.unlock_mountains().unwrap();
        career.unlock_crests().unwrap();
        career.unlock_clouds().unwrap();
        career
            .award(
                crate::campaign::progression()
                    .unwrap()
                    .threshold(66)
                    .unwrap(),
                crate::job_content::rules_for(career).unwrap(),
            )
            .unwrap();
        let mut rewards = Book::default();
        rewards.acquire_component(Component::Starter).unwrap();
        for (i, piece) in [Piece::Weapon, Piece::Legs, Piece::Head]
            .into_iter()
            .enumerate()
        {
            let step = crate::puppetmaster_gear::step(piece);
            assert!(rewards.start_quest(piece, 10 + i as u64 * 2).unwrap());
            assert!(rewards
                .record_victory(step.area, step.actor, 11 + i as u64 * 2)
                .unwrap());
            assert!(rewards.claim(piece).unwrap());
        }
        let mut toolkit = puppetmaster_toolkit::Field::default();
        toolkit.adopt();
        let mut trial = puppetmaster_trial::Field::default();
        let mut bag = Bag::default();
        assert!(trial
            .accept_proof(career, true, bag, Storage::default())
            .unwrap());
        assert!(trial
            .proof
            .record_victory(162, 0x010a20bf, trial.proof.cycle())
            .unwrap());
        assert!(trial.proof.claim(&mut bag, Storage::default()).unwrap());
        assert!(trial.invite(true).unwrap());
        assert!(trial
            .admit_attempt(
                puppetmaster_trial::progress::Attempt {
                    number: 1,
                    scene: puppetmaster_trial::ARENA_SCENE,
                    population: 0x1234,
                    owner: puppetmaster_trial::MENTOR_ACTOR,
                },
                &mut bag,
                Storage::default()
            )
            .unwrap());
        career.set_solo_trial(true).unwrap();
        assert!(trial.progress.engage());
        assert!(trial
            .progress
            .observe(puppetmaster_trial::progress::Outcome {
                player_alive: true,
                owner_hp: 250,
                owner_max_hp: 1000,
                valkeng_alive: true,
            }));
        assert!(trial.leave_attempt().unwrap());
        career.set_solo_trial(false).unwrap();
        assert!(trial
            .report(
                &mut career,
                crate::limit_break::stars::Progress::default(),
                rewards,
                toolkit
            )
            .unwrap());
        career
            .award(
                crate::campaign::progression()
                    .unwrap()
                    .threshold(75)
                    .unwrap(),
                crate::job_content::rules_for(career).unwrap(),
            )
            .unwrap();
        (career, rewards, trial, toolkit)
    }

    #[test]
    fn puppetmaster_stringing_context_requires_earned_dependencies_but_preserves_job_history() {
        let (career, rewards, trial, toolkit) = earned_context();
        let field = studying();
        let mut bag = Bag::default();
        assert!(bag.add(WEAPON.item, 1));
        validate_context(field, career, bag, rewards, trial, toolkit).unwrap();
        assert!(validate_context(field, career, bag, Book::default(), trial, toolkit).is_err());
        assert!(
            validate_context(field, career, bag, rewards, Default::default(), toolkit).is_err()
        );
        assert!(validate_context(field, career, bag, rewards, trial, Default::default()).is_err());
        let mut starter_only = Book::default();
        starter_only.acquire_component(Component::Starter).unwrap();
        assert!(validate_context(field, career, bag, starter_only, trial, toolkit).is_err());
        let mut idle = Field::default();
        assert!(idle.adopt());
        validate_context(
            idle,
            career,
            Bag::default(),
            starter_only,
            puppetmaster_trial::Field::default(),
            toolkit,
        )
        .unwrap();
        let mut changed = career;
        changed
            .change_main(
                Job::Warrior,
                crate::jobs::ChangeContext {
                    at_job_change_location: true,
                    alive: true,
                    ..Default::default()
                },
                crate::job_content::rules_for(changed).unwrap(),
            )
            .unwrap();
        validate_context(field, changed, bag, rewards, trial, toolkit).unwrap();
        bag.weapon = Some(WEAPON.item);
        assert!(validate_context(field, changed, bag, rewards, trial, toolkit).is_err());
        validate_context(field, career, bag, rewards, trial, toolkit).unwrap();
        let mut reduced = career;
        let rules = crate::job_content::rules_for(reduced).unwrap();
        let level74 = crate::campaign::progression()
            .unwrap()
            .threshold(74)
            .unwrap();
        let loss = reduced.xp_of(Job::Puppetmaster) - level74;
        assert_eq!(reduced.lose_experience(loss, rules).unwrap(), loss);
        assert_eq!(crate::melee_skills::career_level(reduced), 74);
        let mut carried = bag;
        carried.weapon = None;
        validate_context(field, reduced, carried, rewards, trial, toolkit).unwrap();
        assert!(validate_context(field, reduced, bag, rewards, trial, toolkit).is_err());
        let low = Career::start_campaign_encounters(Job::Puppetmaster, Campaign::SanDoria).unwrap();
        assert!(validate_context(field, low, bag, rewards, trial, toolkit).is_err());
    }

    #[test]
    fn puppetmaster_stringing_holdings_reject_unreceipted_and_cross_container_duplicates() {
        let field = studying();
        let mut bag = Bag::default();
        let mut storage = Storage::default();
        assert!(bag.add(WEAPON.item, 1));
        assert!(validate_holdings(Field::default(), bag, storage).is_err());
        let mut adopted = Field::default();
        adopted.adopt();
        assert!(validate_holdings(adopted, bag, storage).is_err());
        validate_holdings(field, bag, storage).unwrap();
        assert!(storage.transfer(&mut bag, WEAPON.item, 1, 1, true));
        validate_holdings(field, bag, storage).unwrap();
        assert!(validate_holdings(Field::default(), bag, storage).is_err());
        assert!(bag.add(WEAPON.item, 1));
        assert!(validate_holdings(field, bag, storage).is_err());
        assert!(bag.remove(WEAPON.item, 1));
        assert!(storage.transfer(&mut bag, WEAPON.item, 1, 1, false));
        assert!(bag.remove(WEAPON.item, 1));
        validate_holdings(field, bag, storage).unwrap();
        // Lost/discarded holdings do not silently erase the study receipt.
        assert!(field.issued());
    }

    #[test]
    fn puppetmaster_stringing_owned_inferno_description_additions_when_available() {
        use std::io::{Read, Seek, SeekFrom};
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let root = std::path::PathBuf::from(root);
        let item = WEAPON.item as u32;
        assert_eq!(formats::weapon::RECORD_SIZE, 3072);
        let read = |relative: &str| {
            let mut file = std::fs::File::open(root.join(relative)).unwrap();
            assert_eq!(file.metadata().unwrap().len(), 6656 * 3072);
            file.seek(SeekFrom::Start(u64::from(item - 16384) * 3072))
                .unwrap();
            let mut record = [0; 3072];
            file.read_exact(&mut record).unwrap();
            record
        };
        // Exactly two bounded records for18754; no item-table/DAT scan. The
        // decoder verifies localized numeric agreement and EN description text.
        let en = read("ROM/118/108.DAT");
        let jp = read("ROM/0/6.DAT");
        let record = formats::weapon::HandToHandRecord::decode_pair(&en, &jp, item).unwrap();
        assert_eq!(record.name_bytes.as_slice(), b"Inferno Claws");
        assert_eq!(
            (record.damage_bonus, record.delay_bonus),
            (WEAPON.damage, WEAPON.client_delay)
        );
        assert_eq!((record.damage_raw, record.delay_raw), (18, 289));
        assert_eq!(record.level_raw, u16::from(WEAPON.level));
        assert_eq!(record.jobs_raw, WEAPON.jobs);
        assert_eq!(record.family_raw, 1);
    }
}
