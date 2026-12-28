//! Job career foundation, separate from authored Medic/Guard training roles.
//! EXP thresholds and spell eligibility come from explicitly supplied content.
//! No retail formulas, job IDs, spell IDs, or default EXP table are asserted.

/// The six jobs whose EXP lives in the frozen career record. This is an
/// **encoded extent**, not the roster: `Career::xp` is `[u32; JOB_COUNT]` at bytes
/// 16..40 with `learned[]` hard-coded at offset 40, so widening this constant
/// silently moves every later field and invalidates every prior save. The full
/// roster count is [`ROSTER_COUNT`].
pub const JOB_COUNT: usize = 6;
/// Every job: the twenty of the 1-75 era and, from re795, Geomancer and Rune
/// Fencer (Seekers of Adoulin). Roster jobs outside [`JOB_COUNT`] have no byte
/// in the frozen career record; their EXP belongs to the appended sidecars
/// instead (XJ1 for jobs 7-20, XJ2 for jobs 21-22).
pub const ROSTER_COUNT: usize = 22;
/// re795: the jobs of the 1-75 era, whose roster-only EXP lives in XJ1. XJ1's
/// width and job-order identity are frozen at these twenty.
pub const LEGACY_ROSTER_COUNT: usize = 20;
/// re795: the roster-only jobs XJ1 holds (7-20). Frozen.
pub const XJ1_JOBS: usize = LEGACY_ROSTER_COUNT - JOB_COUNT;
/// re795: the jobs after the 1-75 era, whose EXP and unlock live in XJ2.
pub const EXPANSION_COUNT: usize = ROSTER_COUNT - LEGACY_ROSTER_COUNT;
pub const MAX_SPELLS: usize = 1024;
pub const RECORD_SIZE: usize = 176;
pub const MAX_RECORD_SIZE: usize = 184;

/// Roster-only jobs whose EXP is stored outside the frozen career record. This
/// sizes in-memory per-job columns only (spell eligibility and the like); no
/// encoded record is sized by it.
pub const ROSTER_EXTRA: usize = ROSTER_COUNT - JOB_COUNT;
/// Independent appended extent for [`XJ1_JOBS`] EXP words: four magic bytes,
/// a `u32` revision, an eight-byte job-order identity, then one `u32` per
/// roster-only job of the 1-75 era. No frozen WSK1/SKL1/save extents widen.
pub const ROSTER_XP_RECORD: usize = 16 + 4 * XJ1_JOBS;
/// re795: the XJ2 sidecar: four magic bytes, a `u32` revision, an eight-byte
/// job-order identity, a `u32` of unlocked-job bits (bit n: the n-th job of
/// [`Job::EXPANSION`]), then one `u32` EXP word per expansion job.
pub const EXPANSION_RECORD: usize = 20 + 4 * EXPANSION_COUNT;
const EXPANSION_MAGIC: [u8; 4] = *b"XJ2\0";
const EXPANSION_VERSION: u32 = 1;
/// The expansion job order hashed into XJ2, for the same reason as XJ1's.
fn expansion_identity() -> u64 {
    let mut bytes = b"ffxi-expansion-jobs-v1\0".to_vec();
    for job in Job::EXPANSION {
        bytes.push(job as u8);
    }
    crate::area::fingerprint(&bytes)
}
const ROSTER_XP_MAGIC: [u8; 4] = *b"XJ1\0";
const ROSTER_XP_VERSION: u32 = 1;
/// Stable identity of the roster-only job order. If a job id is ever reordered or
/// reused, every stored roster EXP word would silently change owner, so the
/// order is hashed into the record.
fn roster_xp_identity() -> u64 {
    let mut bytes = b"ffxi-roster-xp-v1\0".to_vec();
    for job in Job::ROSTER.into_iter().skip(JOB_COUNT).take(XJ1_JOBS) {
        bytes.push(job as u8);
    }
    crate::area::fingerprint(&bytes)
}

/// Own stable record identifiers for every 1-75 job.
///
/// Values 1-6 are the encoded roster; values 7-20 are decodable and storable but
/// hold no byte in the frozen career record. Identifiers are stable forever: an
/// id is never reused or reordered, because saves and equipment bitmasks name
/// jobs by this value.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Job {
    Warrior = 1,
    Monk = 2,
    WhiteMage = 3,
    BlackMage = 4,
    RedMage = 5,
    Thief = 6,
    Paladin = 7,
    DarkKnight = 8,
    Beastmaster = 9,
    Bard = 10,
    Ranger = 11,
    Samurai = 12,
    Ninja = 13,
    Dragoon = 14,
    Summoner = 15,
    BlueMage = 16,
    Corsair = 17,
    Puppetmaster = 18,
    Dancer = 19,
    Scholar = 20,
    /// re795: Seekers of Adoulin. Unlocked at the job station (authored; the
    /// retail Adoulin quests wait for phase 7).
    Geomancer = 21,
    RuneFencer = 22,
}
impl Job {
    /// The six jobs encoded in the frozen career record, in `xp[]` order. Every
    /// encoded array is sized by this and must stay that way.
    pub const ALL: [Self; JOB_COUNT] = [
        Self::Warrior,
        Self::Monk,
        Self::WhiteMage,
        Self::BlackMage,
        Self::RedMage,
        Self::Thief,
    ];
    /// The complete 1-75 roster in stable id order. Iterate this to *describe*
    /// jobs; iterate [`Self::ALL`] to touch an encoded array.
    pub const ROSTER: [Self; ROSTER_COUNT] = [
        Self::Warrior,
        Self::Monk,
        Self::WhiteMage,
        Self::BlackMage,
        Self::RedMage,
        Self::Thief,
        Self::Paladin,
        Self::DarkKnight,
        Self::Beastmaster,
        Self::Bard,
        Self::Ranger,
        Self::Samurai,
        Self::Ninja,
        Self::Dragoon,
        Self::Summoner,
        Self::BlueMage,
        Self::Corsair,
        Self::Puppetmaster,
        Self::Dancer,
        Self::Scholar,
        Self::Geomancer,
        Self::RuneFencer,
    ];
    /// re795: the jobs after the 1-75 era, in XJ2 order.
    pub const EXPANSION: [Self; EXPANSION_COUNT] = [Self::Geomancer, Self::RuneFencer];
    pub fn decode(id: u8) -> Result<Self, String> {
        Self::ROSTER
            .into_iter()
            .find(|job| *job as u8 == id)
            .ok_or_else(|| "Unknown career job.".into())
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Warrior => "Warrior",
            Self::Monk => "Monk",
            Self::WhiteMage => "White Mage",
            Self::BlackMage => "Black Mage",
            Self::RedMage => "Red Mage",
            Self::Thief => "Thief",
            Self::Paladin => "Paladin",
            Self::DarkKnight => "Dark Knight",
            Self::Beastmaster => "Beastmaster",
            Self::Bard => "Bard",
            Self::Ranger => "Ranger",
            Self::Samurai => "Samurai",
            Self::Ninja => "Ninja",
            Self::Dragoon => "Dragoon",
            Self::Summoner => "Summoner",
            Self::BlueMage => "Blue Mage",
            Self::Corsair => "Corsair",
            Self::Puppetmaster => "Puppetmaster",
            Self::Dancer => "Dancer",
            Self::Scholar => "Scholar",
            Self::Geomancer => "Geomancer",
            Self::RuneFencer => "Rune Fencer",
        }
    }
    /// re795: position within [`Self::EXPANSION`], or `None` for a job of the
    /// 1-75 era.
    pub fn expansion(self) -> Option<usize> {
        Self::EXPANSION.iter().position(|job| *job == self)
    }
    /// Position within the complete roster, 0..[`ROSTER_COUNT`]. Only
    /// [`Self::frozen`] may index an encoded array.
    pub fn roster_index(self) -> usize {
        self as usize - 1
    }
    /// Position within the frozen six, or `None` for a roster-only job. This is
    /// the only index that may address `Career::xp` and the other encoded arrays.
    pub fn frozen(self) -> Option<usize> {
        Self::ALL.iter().position(|job| *job == self)
    }
}

/// Own bounded spell key; future content maps this to presentation/behavior.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct SpellId(u16);
impl SpellId {
    pub fn new(id: u16) -> Result<Self, String> {
        if usize::from(id) >= MAX_SPELLS {
            return Err("Spell key exceeds career capacity.".into());
        }
        Ok(Self(id))
    }
    pub fn value(self) -> u16 {
        self.0
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpellRule {
    pub id: SpellId,
    /// Required main-job levels, in Job::ALL order; zero means unavailable.
    pub levels: [u8; JOB_COUNT],
    /// Required levels for the roster-only jobs, in [`Job::ROSTER`] order after the
    /// encoded six; zero means unavailable.
    ///
    /// Deliberately **excluded from [`Rules::identity`]**: the identity is stored in
    /// every career record, so hashing these columns would invalidate every existing
    /// save the moment a new job's spell eligibility was authored. They are additive
    /// and cannot change whether an encoded job may cast anything.
    pub roster_levels: [u8; ROSTER_EXTRA],
}
impl SpellRule {
    /// The required level for any roster job; zero means unavailable.
    pub fn level_for(&self, job: Job) -> u8 {
        match job.frozen() {
            Some(slot) => self.levels[slot],
            None => self.roster_levels[job.roster_index() - JOB_COUNT],
        }
    }
}

/// Explicit content, not a hardcoded substitute for retail EXP/spell tables.
/// Thresholds are cumulative EXP at each level, starting with zero at level 1.
pub struct Rules {
    thresholds: Vec<u32>,
    spells: Vec<SpellRule>,
    identity: u64,
    /// re788: the most EXP a career may bank at the level cap: one short of
    /// the next level when the curve has one (retail banks to there at a
    /// limit), else the cap's own threshold. Not part of the identity: it
    /// changes no saved EXP's level.
    ceiling: Option<u32>,
}
impl Rules {
    pub fn new(thresholds: Vec<u32>, mut spells: Vec<SpellRule>) -> Result<Self, String> {
        if !(2..=99).contains(&thresholds.len())
            || thresholds[0] != 0
            || thresholds.windows(2).any(|pair| pair[0] >= pair[1])
            || spells.len() > MAX_SPELLS
        {
            return Err("Invalid job progression table.".into());
        }
        spells.sort_by_key(|spell| spell.id);
        if spells.windows(2).any(|pair| pair[0].id == pair[1].id)
            || spells.iter().any(|spell| {
                spell.levels == [0; JOB_COUNT]
                    || spell
                        .levels
                        .iter()
                        .any(|level| usize::from(*level) > thresholds.len())
            })
        {
            return Err("Invalid job spell eligibility table.".into());
        }
        // Fingerprint only gameplay data, not names or source paths. Parent
        // persistence supplies its own checksum; this binds careers to rules.
        let mut bytes = b"own-job-rules-v1".to_vec();
        bytes.extend((thresholds.len() as u32).to_le_bytes());
        for threshold in &thresholds {
            bytes.extend(threshold.to_le_bytes());
        }
        bytes.extend((spells.len() as u32).to_le_bytes());
        for spell in &spells {
            bytes.extend(spell.id.value().to_le_bytes());
            bytes.extend(spell.levels);
        }
        let identity = bytes.iter().fold(0xcbf29ce484222325u64, |hash, byte| {
            (hash ^ u64::from(*byte)).wrapping_mul(0x100000001b3)
        });
        if identity == 0 {
            return Err("Invalid zero job rules identity.".into());
        }
        Ok(Self {
            thresholds,
            spells,
            identity,
            ceiling: None,
        })
    }
    /// re788: bank to one short of `next` (the next level's threshold) at
    /// the level cap.
    pub(crate) fn bank_below(&mut self, next: u32) -> Result<(), String> {
        if next <= self.maximum_xp() {
            return Err("Banked EXP ceiling below the level cap.".into());
        }
        self.ceiling = Some(next - 1);
        Ok(())
    }
    pub(crate) fn bind_content(&mut self, id: &str, revision: u32, fingerprint: u64) {
        let mut bytes = b"versioned-job-rules-v1".to_vec();
        bytes.extend(id.as_bytes());
        bytes.extend(revision.to_le_bytes());
        bytes.extend(fingerprint.to_le_bytes());
        bytes.extend(self.identity.to_le_bytes());
        self.identity = crate::area::fingerprint(&bytes);
    }
    pub(crate) fn thresholds(&self) -> &[u32] {
        &self.thresholds
    }
    pub fn identity(&self) -> u64 {
        self.identity
    }
    pub fn level_cap(&self) -> u8 {
        self.thresholds.len() as u8
    }
    fn maximum_xp(&self) -> u32 {
        self.ceiling
            .unwrap_or_else(|| *self.thresholds.last().unwrap())
    }
    /// re788: the most EXP a career may bank under these rules.
    pub fn banked_maximum(&self) -> u32 {
        self.maximum_xp()
    }
    fn level(&self, xp: u32) -> u8 {
        self.thresholds
            .partition_point(|threshold| *threshold <= xp) as u8
    }
    fn spell(&self, id: SpellId) -> Option<&SpellRule> {
        self.spells
            .binary_search_by_key(&id, |spell| spell.id)
            .ok()
            .map(|index| &self.spells[index])
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct JobProgress {
    pub level: u8,
    pub total_xp: u32,
    pub level_xp: u32,
    /// None at the configured cap. No additional cap buffer is implemented.
    pub next_level_xp: Option<u32>,
}

/// Host-originated conditions; transport must never accept these from a client.
/// Actual location/LOS/casting/equipment checks remain authority integration work.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ChangeContext {
    pub at_job_change_location: bool,
    pub alive: bool,
    pub in_combat: bool,
    pub casting: bool,
    pub moving: bool,
    pub resting: bool,
    pub paused: bool,
}
impl ChangeContext {
    fn allowed(self) -> bool {
        self.at_job_change_location
            && self.alive
            && !self.in_combat
            && !self.casting
            && !self.moving
            && !self.resting
            && !self.paused
    }
}

/// None is an explicit legacy training career; it grants no job or learned magic.
/// Training wins are never reinterpreted as job EXP.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Career {
    main: Option<Job>,
    rules: u64,
    combat: u64,
    benediction: u32,
    manafont_recast: u32,
    manafont_active: u16,
    xp: [u32; JOB_COUNT],
    /// EXP for the fourteen roster-only jobs. Never part of the frozen career
    /// record; appended as its own save record, which is why a career with all
    /// zeroes still encodes byte-identically to its predecessor.
    roster_xp: [u32; XJ1_JOBS],
    /// re795: EXP for Geomancer and Rune Fencer (XJ2).
    expansion_xp: [u32; EXPANSION_COUNT],
    /// re795: unlocked expansion jobs, bit n for [`Job::EXPANSION`]`[n]` (XJ2).
    expansion_unlocked: u8,
    learned: [u64; MAX_SPELLS / 64],
    archived_prototype: u8,
    campaign: Option<crate::campaign::Campaign>,
    encounters: bool,
    party: crate::party::Party,
    support: crate::support_job::Progress,
    solo_trial: bool,
    /// A battlefield's level cap (0: none). Session state only: no record
    /// holds it, so a loaded career never has one.
    level_cap: u8,
}
impl Career {
    /// Hold every job's level at `cap` (0: none) until it is lifted. The
    /// experience stays as earned.
    pub fn set_level_cap(&mut self, cap: u8) {
        self.level_cap = cap;
    }
    /// The level cap in force, if any.
    pub fn level_cap(self) -> Option<u8> {
        (self.level_cap != 0).then_some(self.level_cap)
    }
    /// The level `job` plays at: its earned one, at most the cap.
    fn capped_level(self, job: Job, rules: &Rules) -> u8 {
        let level = rules.level(self.xp_of(job));
        self.level_cap().map_or(level, |cap| level.min(cap))
    }
    pub fn start(main: Job, rules: &Rules) -> Self {
        Self {
            main: Some(main),
            rules: rules.identity,
            combat: crate::job_content::interruption_identity(),
            ..Self::default()
        }
    }
    /// Schema8 foundation constructor, retained for explicit saved-rule adoption.
    pub fn start_real(main: Job) -> Result<Self, String> {
        let rules = crate::job_content::real_spell_rules()?;
        let mut career = Self::start(main, rules);
        career.combat = crate::spellbook::mechanics_identity();
        career.validate(rules)?;
        Ok(career)
    }
    /// A fresh job career uses the integrated real starter cast rules. Existing
    /// records still require explicit adoption and retain their saved identity.
    pub fn start_real_cast(main: Job) -> Result<Self, String> {
        let mut career = Self::start_real(main)?;
        career.combat = crate::spellbook::cast_mechanics_identity();
        career.validate(crate::job_content::real_spell_rules()?)?;
        Ok(career)
    }
    /// Current fresh career; previous constructors keep their historical identities.
    pub fn start_equipped(main: Job) -> Result<Self, String> {
        let mut career = Self::start_real_cast(main)?;
        career.combat = crate::equipment::identity();
        career.validate(crate::job_content::real_spell_rules()?)?;
        Ok(career)
    }
    /// Fresh timing-enabled career; historical constructors retain their rules.
    pub fn start_timed(main: Job) -> Result<Self, String> {
        let mut career = Self::start_equipped(main)?;
        career.adopt_weapon_timing(ChangeContext {
            at_job_change_location: true,
            alive: true,
            ..Default::default()
        })?;
        Ok(career)
    }
    /// Separate campaign start; no legacy career is reinterpreted or migrated.
    pub fn start_campaign(main: Job, campaign: crate::campaign::Campaign) -> Result<Self, String> {
        let mut career = Self::start_timed(main)?;
        career.combat = crate::campaign_timing::identity(false);
        career.campaign = Some(campaign);
        career.rules = crate::campaign::rules(campaign)?.identity();
        career.validate(crate::job_content::rules_for(career)?)?;
        Ok(career)
    }
    pub fn start_campaign_encounters(
        main: Job,
        campaign: crate::campaign::Campaign,
    ) -> Result<Self, String> {
        let mut career = Self::start_campaign(main, campaign)?;
        career.encounters = true;
        career.validate(crate::job_content::rules_for(career)?)?;
        Ok(career)
    }
    /// Host migration only, after the complete saved-world set has been checked.
    /// No EXP, job, resource, knowledge or timer value changes here.
    pub fn adopt_encounters(&mut self, context: ChangeContext) -> Result<bool, String> {
        self.validate(crate::job_content::rules_for(*self)?)?;
        if self.campaign.is_none() || self.encounters || !context.allowed() {
            return Ok(false);
        }
        let mut next = *self;
        next.encounters = true;
        next.validate(crate::job_content::rules_for(next)?)?;
        *self = next;
        Ok(true)
    }
    /// Explicit compatibility migration for existing San d'Oria careers.
    /// Progress, learned spells, equipment policy and recast timers are retained.
    pub fn adopt_campaign_timing(&mut self, context: ChangeContext) -> Result<bool, String> {
        let rules = crate::job_content::rules_for(*self)?;
        self.validate(rules)?;
        if !crate::campaign::nation_play(self.campaign)
            || !self.encounters_enabled()
            || crate::campaign_timing::enabled(*self)
            || !self.weapon_timing_enabled()
            || !context.allowed()
        {
            return Ok(false);
        }
        let mut next = *self;
        next.combat = crate::campaign_timing::identity(self.upgrades_enabled());
        next.validate(rules)?;
        *self = next;
        Ok(true)
    }
    pub fn encounters_enabled(self) -> bool {
        self.encounters
    }
    pub fn campaign(self) -> Option<crate::campaign::Campaign> {
        self.campaign
    }
    pub fn party(self) -> crate::party::Party {
        if self.solo_trial {
            self.party.suspended()
        } else {
            self.party
        }
    }
    /// Persistence retains the chosen roster even while a solo trial hides it.
    pub fn saved_party(self) -> crate::party::Party {
        self.party
    }
    pub fn solo_trial(self) -> bool {
        self.solo_trial
    }
    /// Only the earned trial admission/exit transaction changes this context.
    pub(crate) fn set_solo_trial(&mut self, active: bool) -> Result<(), String> {
        let mut next = *self;
        next.solo_trial = active;
        next.validate(crate::job_content::rules_for(next)?)?;
        *self = next;
        Ok(())
    }
    pub fn support(self) -> crate::support_job::Progress {
        self.support
    }
    pub fn accept_elder_memories(&mut self) -> Result<bool, String> {
        self.validate(crate::job_content::rules_for(*self)?)?;
        if !crate::campaign::nation_play(self.campaign) || !self.encounters {
            return Ok(false);
        }
        let level = self
            .progress(self.main.unwrap(), crate::job_content::rules_for(*self)?)?
            .level;
        let upgrades = self.upgrades_enabled();
        if !self.support.accept(level) {
            return Ok(false);
        }
        self.combat = crate::support_job::identity(upgrades);
        Ok(true)
    }
    pub fn trade_elder_memories(
        &mut self,
        bag: &mut crate::inventory::Bag,
    ) -> Option<crate::inventory::Item> {
        self.support.trade(bag)
    }
    /// Support jobs unlocked at once: Gilgamesh's Introductory Letter, or
    /// The Old Lady's last item (`authority::support_quest_actions`). `false`
    /// when they already are.
    pub fn unlock_support(&mut self) -> Result<bool, String> {
        self.validate(crate::job_content::rules_for(*self)?)?;
        if !crate::campaign::nation_play(self.campaign) || !self.encounters {
            return Ok(false);
        }
        let upgrades = self.upgrades_enabled();
        if !self.support.unlock() {
            return Ok(false);
        }
        self.combat = crate::support_job::identity(upgrades);
        Ok(true)
    }
    pub fn observe_support_zone(&mut self) -> bool {
        self.support.observe_zone()
    }
    pub fn select_support(
        &mut self,
        job: Option<Job>,
        context: ChangeContext,
    ) -> Result<bool, String> {
        self.validate(crate::job_content::rules_for(*self)?)?;
        if self.solo_trial
            || !context.allowed()
            || job.is_some_and(|job| !crate::job_access::enabled(job) || !self.job_unlocked(job))
        {
            return Ok(false);
        }
        Ok(self.support.choose(job, self.main.ok_or("No main job")?))
    }
    pub fn support_level_for(self, job: Job, rules: &Rules) -> Result<u8, String> {
        self.validate(rules)?;
        Ok(crate::support_job::effective_level(
            // The support job's half follows the capped main job, and a
            // support job is itself held at the cap.
            self.capped_level(job, rules),
            self.capped_level(self.main.ok_or("No main job")?, rules),
        ))
    }
    pub fn support_level_for_selected(self, rules: &Rules) -> Result<Option<(Job, u8)>, String> {
        self.validate(rules)?;
        if self.solo_trial {
            return Ok(None);
        }
        self.support
            .selected()
            .map(|job| self.support_level_for(job, rules).map(|level| (job, level)))
            .transpose()
    }
    pub fn healer_companion_mp(self) -> u16 {
        self.party.healer_mp()
    }
    pub fn healer_companion_cure_recast(self) -> u16 {
        self.party.healer_cure_recast()
    }
    pub fn begin_healer_companion_cure(&mut self) -> bool {
        !self.solo_trial && self.party.begin_healer_cure()
    }
    pub fn recover_healer_companion_mp_on_rest(&mut self) -> bool {
        !self.solo_trial && self.party.recover_healer_mp_on_rest()
    }
    /// Host-owned campaign reward/recruitment hook. Callers must first validate
    /// the corresponding dialogue or objective; clients cannot set roster bits.
    pub fn recruit_companion(&mut self, member: crate::party::Member) -> Result<bool, String> {
        if !crate::campaign::nation_play(self.campaign) {
            return Err("Companion recruitment requires a San d'Oria campaign.".into());
        }
        let mut next = *self;
        let changed = next.party.recruit(member);
        next.validate(crate::job_content::rules_for(next)?)?;
        *self = next;
        Ok(changed)
    }
    pub fn invite_companion(&mut self, member: crate::party::Member) -> Result<bool, String> {
        if self.solo_trial {
            return Ok(false);
        }
        if !crate::campaign::nation_play(self.campaign) {
            return Err("Companions require a San d'Oria campaign.".into());
        }
        let mut next = *self;
        let changed = next.party.invite(member)?;
        next.validate(crate::job_content::rules_for(next)?)?;
        *self = next;
        Ok(changed)
    }
    pub fn dismiss_companion(&mut self, member: crate::party::Member) -> Result<bool, String> {
        if self.solo_trial {
            return Ok(false);
        }
        let mut next = *self;
        let changed = next.party.dismiss(member)?;
        next.validate(crate::job_content::rules_for(next)?)?;
        *self = next;
        Ok(changed)
    }
    /// re823: an alter ego left a seat that was not recruited before it was
    /// called: the seat returns to unrecruited (only while not in the party).
    pub fn unrecruit_companion(&mut self, member: crate::party::Member) -> Result<bool, String> {
        let mut next = *self;
        let changed = next.party.unrecruit(member);
        next.validate(crate::job_content::rules_for(next)?)?;
        *self = next;
        Ok(changed)
    }
    /// Trusted persistence boundary; validates campaign ownership before restore.
    pub fn restore_party(&mut self, party: crate::party::Party) -> Result<(), String> {
        party.validate_campaign(self.campaign)?;
        self.party = party;
        Ok(())
    }
    pub fn rules_identity(self) -> u64 {
        self.rules
    }
    /// Explicit campaign progression adoption preserves all six job EXP values,
    /// learned spells and combat timers; only the validated rules identity changes.
    pub fn adopt_campaign_progression(&mut self, context: ChangeContext) -> Result<bool, String> {
        let campaign = self.campaign.ok_or("Career is not in a campaign.")?;
        let old = crate::campaign::rules_for_identity(campaign, self.rules)?;
        self.validate(old)?;
        let next_rules = crate::campaign::rules(campaign)?;
        if self.rules == next_rules.identity() || !context.allowed() {
            return Ok(false);
        }
        crate::campaign::validate_rules_extension(campaign, self.rules, next_rules.identity())?;
        let mut next = *self;
        next.rules = next_rules.identity();
        next.validate(next_rules)?;
        *self = next;
        Ok(true)
    }
    /// Only the validated Maat quest transaction calls this. EXP/timers remain exact.
    pub(crate) fn unlock_first_limit_break(&mut self) -> Result<(), String> {
        let current = crate::job_content::rules_for(*self)?;
        self.validate(current)?;
        if !crate::campaign::nation_play(self.campaign)
            || current.identity()
                != crate::campaign::rules(crate::campaign::Campaign::SanDoria)?.identity()
            || current.level_cap() != 50
        {
            return Err("In Defiant Challenge requires the current cap50 campaign rules".into());
        }
        let rules = crate::campaign::level_fifty_five_rules()?;
        if !rules.thresholds.starts_with(&current.thresholds) || rules.spells != current.spells {
            return Err("Limit-break rules must preserve EXP and spell definitions".into());
        }
        let mut next = *self;
        next.rules = rules.identity();
        next.validate(rules)?;
        *self = next;
        Ok(())
    }
    pub(crate) fn unlock_mountains(&mut self) -> Result<(), String> {
        let current = crate::job_content::rules_for(*self)?;
        self.validate(current)?;
        let next_rules = crate::campaign::level_sixty_rules()?;
        if !crate::campaign::nation_play(self.campaign)
            || current.identity() != crate::campaign::level_fifty_five_rules()?.identity()
            || !next_rules.thresholds.starts_with(&current.thresholds)
            || next_rules.spells != current.spells
        {
            return Err(
                "Atop the Highest Mountains requires the earned cap55 campaign rules".into(),
            );
        }
        let mut next = *self;
        next.rules = next_rules.identity();
        next.validate(next_rules)?;
        *self = next;
        Ok(())
    }
    pub(crate) fn unlock_crests(&mut self) -> Result<(), String> {
        let current = crate::job_content::rules_for(*self)?;
        self.validate(current)?;
        let next_rules = crate::campaign::level_sixty_five_rules()?;
        if !crate::campaign::nation_play(self.campaign)
            || current.identity() != crate::campaign::level_sixty_rules()?.identity()
            || !next_rules.thresholds.starts_with(&current.thresholds)
            || next_rules.spells != current.spells
        {
            return Err("Whence Blows the Wind requires the earned cap60 campaign rules".into());
        }
        let mut next = *self;
        next.rules = next_rules.identity();
        next.validate(next_rules)?;
        *self = next;
        Ok(())
    }
    pub(crate) fn unlock_clouds(&mut self) -> Result<(), String> {
        let current = crate::job_content::rules_for(*self)?;
        self.validate(current)?;
        let next_rules = crate::campaign::level_seventy_rules()?;
        if !crate::campaign::nation_play(self.campaign)
            || current.identity() != crate::campaign::level_sixty_five_rules()?.identity()
            || !next_rules.thresholds.starts_with(&current.thresholds)
            || next_rules.spells != current.spells
        {
            return Err("Riding on the Clouds requires the earned cap65 campaign rules".into());
        }
        let mut next = *self;
        next.rules = next_rules.identity();
        next.validate(next_rules)?;
        *self = next;
        Ok(())
    }
    pub(crate) fn unlock_stars(&mut self) -> Result<(), String> {
        let current = crate::job_content::rules_for(*self)?;
        self.validate(current)?;
        let rules = crate::campaign::level_seventy_five_rules()?;
        if !crate::campaign::nation_play(self.campaign)
            || current.identity() != crate::campaign::level_seventy_rules()?.identity()
            || !rules.thresholds.starts_with(&current.thresholds)
            || rules.spells != current.spells
        {
            return Err("Shattering Stars requires the earned cap70 campaign rules".into());
        }
        let mut next = *self;
        next.rules = rules.identity();
        next.validate(rules)?;
        *self = next;
        Ok(())
    }
    /// re791: one Nomad Moogle limit break (75 -> 80 -> 85 -> 90 -> 95 -> 99).
    /// Only the validated `limit_break::beyond` transaction calls this; the
    /// banked EXP, knowledge and timers stay exact, only the rules move.
    pub(crate) fn unlock_beyond(&mut self, cap: u8) -> Result<(), String> {
        let current = crate::job_content::rules_for(*self)?;
        self.validate(current)?;
        let steps = crate::campaign::POST_75_CAPS;
        let index = steps
            .iter()
            .position(|c| *c == cap)
            .ok_or("No such limit break above 75")?;
        let from = if index == 0 {
            crate::campaign::level_seventy_five_rules()?
        } else {
            crate::campaign::post_75_rules(steps[index - 1])?
        };
        let next_rules = crate::campaign::post_75_rules(cap)?;
        if !crate::campaign::nation_play(self.campaign)
            || current.identity() != from.identity()
            || !next_rules.thresholds.starts_with(&current.thresholds)
            || next_rules.spells != current.spells
        {
            return Err(format!(
                "The limit break to {cap} requires the earned cap{} campaign rules",
                from.level_cap()
            ));
        }
        let mut next = *self;
        next.rules = next_rules.identity();
        next.validate(next_rules)?;
        *self = next;
        Ok(())
    }
    pub(crate) fn combat_identity(self) -> u64 {
        crate::support_job::baseline(self.combat)
    }
    /// Explicit safe adoption keeps saved progress/knowledge/timers unchanged.
    /// The caller publishes the career and one-time weapon grant together.
    pub fn adopt_equipment_rules(&mut self, context: ChangeContext) -> Result<bool, String> {
        self.validate(crate::job_content::rules_for(*self)?)?;
        if !self.real_casts_enabled() || self.equipment_enabled() || !context.allowed() {
            return Ok(false);
        }
        let mut next = *self;
        next.combat = crate::equipment::identity();
        next.validate(crate::job_content::rules_for(next)?)?;
        *self = next;
        Ok(true)
    }
    pub fn equipment_enabled(self) -> bool {
        self.combat_identity() == crate::equipment::identity()
            || self.upgrades_enabled()
            || self.weapon_timing_enabled()
    }
    pub fn upgrades_enabled(self) -> bool {
        self.combat_identity() == crate::equipment_upgrades::identity()
            || self.combat_identity() == crate::weapon_timing::identity(true)
            || self.combat_identity() == crate::hand_to_hand::identity(true)
            || self.combat_identity() == crate::campaign_timing::identity(true)
    }
    pub(crate) fn adopt_upgrade_rules(&mut self, context: ChangeContext) -> Result<bool, String> {
        self.validate(crate::job_content::rules_for(*self)?)?;
        if !self.equipment_enabled() || self.upgrades_enabled() || !context.allowed() {
            return Ok(false);
        }
        let mut next = *self;
        next.combat = if self.support.used() {
            crate::support_job::identity(true)
        } else if crate::campaign_timing::enabled(*self) {
            crate::campaign_timing::identity(true)
        } else if self.hand_to_hand_enabled() {
            crate::hand_to_hand::identity(true)
        } else if self.weapon_timing_enabled() {
            crate::weapon_timing::identity(true)
        } else {
            crate::equipment_upgrades::identity()
        };
        next.validate(crate::job_content::rules_for(next)?)?;
        *self = next;
        Ok(true)
    }
    pub fn weapon_timing_enabled(self) -> bool {
        [
            crate::weapon_timing::identity(false),
            crate::weapon_timing::identity(true),
            crate::hand_to_hand::identity(false),
            crate::hand_to_hand::identity(true),
            crate::campaign_timing::identity(false),
            crate::campaign_timing::identity(true),
        ]
        .contains(&self.combat_identity())
    }
    pub fn hand_to_hand_enabled(self) -> bool {
        [
            crate::hand_to_hand::identity(false),
            crate::hand_to_hand::identity(true),
        ]
        .contains(&self.combat_identity())
    }
    pub(crate) fn adopt_hand_to_hand(&mut self, context: ChangeContext) -> Result<bool, String> {
        self.validate(crate::job_content::rules_for(*self)?)?;
        if self.main != Some(Job::Monk)
            || !self.weapon_timing_enabled()
            || crate::campaign_timing::enabled(*self)
            || self.hand_to_hand_enabled()
            || !context.allowed()
        {
            return Ok(false);
        }
        let mut next = *self;
        next.combat = crate::hand_to_hand::identity(self.upgrades_enabled());
        next.validate(crate::job_content::rules_for(next)?)?;
        *self = next;
        Ok(true)
    }
    pub fn adopt_weapon_timing(&mut self, context: ChangeContext) -> Result<bool, String> {
        self.validate(crate::job_content::rules_for(*self)?)?;
        if !self.equipment_enabled() || self.weapon_timing_enabled() || !context.allowed() {
            return Ok(false);
        }
        let mut next = *self;
        next.combat = crate::weapon_timing::identity(self.upgrades_enabled());
        next.validate(crate::job_content::rules_for(next)?)?;
        *self = next;
        Ok(true)
    }
    pub fn real_spells_enabled(self) -> bool {
        self.combat_identity() == crate::spellbook::mechanics_identity()
            || self.real_casts_enabled()
    }
    pub fn real_casts_enabled(self) -> bool {
        self.combat_identity() == crate::spellbook::cast_mechanics_identity()
            || self.equipment_enabled()
    }
    /// Preserve schema8 records until explicit safe runtime adoption.
    pub fn adopt_real_cast_rules(&mut self, context: ChangeContext) -> Result<bool, String> {
        self.validate(crate::job_content::rules_for(*self)?)?;
        if !self.real_spells_enabled() || self.real_casts_enabled() || !context.allowed() {
            return Ok(false);
        }
        self.combat = crate::spellbook::cast_mechanics_identity();
        self.validate(crate::job_content::rules_for(*self)?)?;
        Ok(true)
    }
    /// Safe explicit content adoption preserves progress, knowledge and timers.
    /// Prototype knowledge moves into a separate noncastable namespace.
    pub fn adopt_real_spell_rules(&mut self, context: ChangeContext) -> Result<bool, String> {
        self.validate(crate::job_content::rules_for(*self)?)?;
        if self.main.is_none() || !context.allowed() || self.real_spells_enabled() {
            return Ok(false);
        }
        let rules = crate::job_content::real_spell_rules()?;
        let mut candidate = *self;
        for (bit, scroll) in crate::job_content::StarterScroll::ALL
            .into_iter()
            .enumerate()
        {
            let id = usize::from(scroll.spell().value());
            if candidate.knows(scroll.spell()) {
                candidate.archived_prototype |= 1 << bit;
                candidate.learned[id / 64] &= !(1 << (id % 64));
            }
        }
        candidate.rules = rules.identity();
        candidate.combat = crate::spellbook::mechanics_identity();
        candidate.validate(rules)?;
        *self = candidate;
        Ok(true)
    }
    pub fn knows_archived_prototype(self, scroll: crate::job_content::StarterScroll) -> bool {
        let bit = match scroll {
            crate::job_content::StarterScroll::Healing => 0,
            crate::job_content::StarterScroll::Elemental => 1,
        };
        self.archived_prototype & (1 << bit) != 0
    }
    pub fn main(self) -> Option<Job> {
        self.main
    }
    pub fn has_combat_rules(self) -> bool {
        self.combat != 0
    }
    pub fn training_actions_allowed(self) -> bool {
        ![
            crate::job_content::career_identity(),
            crate::job_content::ability_identity(),
            crate::resources::identity(),
            crate::job_content::manafont_identity(),
            crate::job_content::interruption_identity(),
            crate::spellbook::mechanics_identity(),
            crate::spellbook::cast_mechanics_identity(),
            crate::equipment::identity(),
            crate::equipment_upgrades::identity(),
            crate::weapon_timing::identity(false),
            crate::weapon_timing::identity(true),
            crate::hand_to_hand::identity(false),
            crate::hand_to_hand::identity(true),
            crate::campaign_timing::identity(false),
            crate::campaign_timing::identity(true),
        ]
        .contains(&self.combat_identity())
    }
    pub fn abilities_enabled(self) -> bool {
        self.combat_identity() == crate::job_content::ability_identity() || self.resources_enabled()
    }
    pub fn resources_enabled(self) -> bool {
        self.combat_identity() == crate::resources::identity() || self.manafont_enabled()
    }
    pub fn manafont_enabled(self) -> bool {
        self.combat_identity() == crate::job_content::manafont_identity()
            || self.damage_interruptions_enabled()
    }
    pub fn damage_interruptions_enabled(self) -> bool {
        self.combat_identity() == crate::job_content::interruption_identity()
            || self.real_spells_enabled()
    }
    pub fn manafont_cooldown(self) -> u32 {
        self.manafont_recast
    }
    pub fn manafont_remaining(self) -> u16 {
        self.manafont_active
    }
    pub fn begin_manafont(&mut self) -> bool {
        if !self.manafont_enabled()
            || self.main != Some(Job::BlackMage)
            || self.manafont_recast != 0
        {
            return false;
        }
        self.manafont_recast = crate::job_content::MANAFONT_RECAST;
        self.manafont_active = crate::job_content::MANAFONT_DURATION;
        true
    }
    pub fn cancel_manafont(&mut self) {
        self.manafont_active = 0;
    }
    /// A cast paid at acceptance keeps its cost even when the effect expires.
    pub fn authorizes_free_cast(self, elapsed: u16) -> bool {
        self.manafont_enabled()
            && crate::job_content::MANAFONT_RECAST.saturating_sub(self.manafont_recast)
                >= u32::from(elapsed)
            && self.manafont_recast > 0
            && self.main == Some(Job::BlackMage)
            && crate::job_content::MANAFONT_RECAST
                .saturating_sub(self.manafont_recast)
                .saturating_sub(u32::from(elapsed))
                < u32::from(crate::job_content::MANAFONT_DURATION)
    }
    pub fn benediction_cooldown(self) -> u32 {
        self.benediction
    }
    /// The special ability's shorter wait (`crate::ability_wait::rest`).
    pub(crate) fn rest_special(&mut self, less: u32) {
        crate::ability_wait::rest(
            &mut self.benediction,
            crate::job_content::BENEDICTION_RECAST,
            less,
        );
        crate::ability_wait::rest(
            &mut self.manafont_recast,
            crate::job_content::MANAFONT_RECAST,
            less,
        );
    }
    pub fn begin_benediction(&mut self) -> bool {
        if !self.abilities_enabled() || self.main != Some(Job::WhiteMage) || self.benediction != 0 {
            return false;
        }
        self.benediction = crate::job_content::BENEDICTION_RECAST;
        true
    }
    pub fn tick_abilities(&mut self) {
        self.benediction = self.benediction.saturating_sub(1);
        self.manafont_recast = self.manafont_recast.saturating_sub(1);
        self.manafont_active = self.manafont_active.saturating_sub(1);
        self.party.tick_resources();
    }
    /// Old careers retain saved mechanics until explicit safe station adoption.
    pub fn adopt_combat_rules(
        &mut self,
        context: ChangeContext,
        rules: &Rules,
    ) -> Result<bool, String> {
        self.validate(rules)?;
        if self.main.is_none() || !context.allowed() || self.damage_interruptions_enabled() {
            return Ok(false);
        }
        self.combat = crate::job_content::interruption_identity();
        Ok(true)
    }
    pub fn validate(self, rules: &Rules) -> Result<(), String> {
        if self.solo_trial
            && (!crate::campaign::nation_play(self.campaign)
                || !self.encounters
                || rules.level_cap() < 70)
        {
            return Err("Solo trial context requires the earned cap70 campaign".into());
        }
        self.support.validate(self.main)?;
        let support_identity = [
            crate::support_job::identity(false),
            crate::support_job::identity(true),
        ]
        .contains(&self.combat);
        if support_identity != self.support.used()
            || self.support.used()
                && (!crate::campaign::nation_play(self.campaign) || !self.encounters)
        {
            return Err("Support progress requires its versioned campaign mechanics".into());
        }
        if self.support.used() {
            crate::support_job::validate_definition()?;
        }
        self.party.validate_campaign(self.campaign)?;
        if self.main.is_none() {
            if self != Self::default() {
                return Err("Training career contains job progress.".into());
            }
            return Ok(());
        }
        if ![
            crate::hand_to_hand::identity(false),
            crate::hand_to_hand::identity(true),
            0,
            crate::job_content::combat_identity(),
            crate::job_content::career_identity(),
            crate::job_content::ability_identity(),
            crate::resources::identity(),
            crate::job_content::manafont_identity(),
            crate::job_content::interruption_identity(),
            crate::spellbook::mechanics_identity(),
            crate::spellbook::cast_mechanics_identity(),
            crate::equipment::identity(),
            crate::equipment_upgrades::identity(),
            crate::weapon_timing::identity(false),
            crate::weapon_timing::identity(true),
            crate::hand_to_hand::identity(false),
            crate::hand_to_hand::identity(true),
            crate::campaign_timing::identity(false),
            crate::campaign_timing::identity(true),
            crate::support_job::identity(false),
            crate::support_job::identity(true),
        ]
        .contains(&self.combat)
        {
            return Err("Unknown saved job combat rules.".into());
        }
        if self.archived_prototype > 3
            || (!self.real_spells_enabled() && self.archived_prototype != 0)
        {
            return Err("Invalid archived prototype knowledge.".into());
        }
        if self.benediction > crate::job_content::BENEDICTION_RECAST
            || (!self.abilities_enabled() && self.benediction != 0)
        {
            return Err("Invalid saved Benediction recast.".into());
        }
        let age = crate::job_content::MANAFONT_RECAST.saturating_sub(self.manafont_recast);
        let available = u32::from(crate::job_content::MANAFONT_DURATION).saturating_sub(age);
        if self.manafont_recast > crate::job_content::MANAFONT_RECAST
            || (self.manafont_active != 0 && u32::from(self.manafont_active) != available)
            || (self.manafont_active > 0 && self.main != Some(Job::BlackMage))
            || (!self.manafont_enabled()
                && (self.manafont_recast != 0 || self.manafont_active != 0))
        {
            return Err("Invalid saved Manafont timers.".into());
        }
        if self.encounters && self.campaign.is_none() {
            return Err("Versioned encounters require campaign progression.".into());
        }
        if self.campaign.is_some() && !self.weapon_timing_enabled() {
            return Err("Campaign career requires supported weapon timing mechanics.".into());
        }
        let expected_real_rules = match self.campaign {
            Some(campaign) => crate::campaign::rules_for_identity(campaign, self.rules)?,
            None => crate::job_content::real_spell_rules()?,
        };
        if (self.real_spells_enabled() && rules.identity() != expected_real_rules.identity())
            || self.rules != rules.identity
            || self.xp.iter().any(|xp| *xp > rules.maximum_xp())
            || self.roster_xp.iter().any(|xp| *xp > rules.maximum_xp())
            || self.expansion_xp.iter().any(|xp| *xp > rules.maximum_xp())
        {
            return Err("Career rules or EXP do not match content.".into());
        }
        for (word, bits) in self.learned.iter().enumerate() {
            let mut set = *bits;
            while set != 0 {
                let bit = set.trailing_zeros() as usize;
                let id = SpellId((word * 64 + bit) as u16);
                if rules.spell(id).is_none() {
                    return Err("Career knows an undefined spell.".into());
                }
                set &= set - 1;
            }
        }
        Ok(())
    }
    /// EXP for any roster job. Frozen jobs read the encoded array; roster-only
    /// jobs read the appended words. This is the only correct way to read EXP:
    /// `Job::index()` panics outside the frozen six, by design.
    pub fn xp_of(self, job: Job) -> u32 {
        match (job.frozen(), job.expansion()) {
            (Some(slot), _) => self.xp[slot],
            (None, Some(slot)) => self.expansion_xp[slot],
            (None, None) => self.roster_xp[job.roster_index() - JOB_COUNT],
        }
    }
    fn xp_of_mut(&mut self, job: Job) -> &mut u32 {
        match (job.frozen(), job.expansion()) {
            (Some(slot), _) => &mut self.xp[slot],
            (None, Some(slot)) => &mut self.expansion_xp[slot],
            (None, None) => &mut self.roster_xp[job.roster_index() - JOB_COUNT],
        }
    }
    /// re795: whether this job may be held. Every job of the 1-75 era may; an
    /// expansion job once its unlock is earned.
    pub fn job_unlocked(self, job: Job) -> bool {
        job.expansion()
            .is_none_or(|slot| self.expansion_unlocked & (1 << slot) != 0)
    }
    /// re795: grant an expansion job (the job station's authored unlock).
    /// Returns false when it is already held or not an expansion job.
    pub fn unlock_expansion_job(&mut self, job: Job) -> bool {
        let Some(slot) = job.expansion() else {
            return false;
        };
        if self.main.is_none() || self.expansion_unlocked & (1 << slot) != 0 {
            return false;
        }
        self.expansion_unlocked |= 1 << slot;
        true
    }
    /// re795: true when XJ2 is required to represent this career.
    pub fn expansion_used(self) -> bool {
        self.expansion_unlocked != 0 || self.expansion_xp.iter().any(|xp| *xp != 0)
    }
    /// re795: a held expansion job (main or support) and any expansion EXP
    /// must have their unlock. Checked by the save, after XJ2 is restored.
    pub fn validate_expansion(self) -> Result<(), String> {
        let support = self.support.selected();
        for (slot, job) in Job::EXPANSION.into_iter().enumerate() {
            if !self.job_unlocked(job)
                && (self.main == Some(job) || support == Some(job) || self.expansion_xp[slot] != 0)
            {
                return Err(format!("{} is held without its unlock.", job.label()));
            }
        }
        if u32::from(self.expansion_unlocked) >> EXPANSION_COUNT != 0
            || self.main.is_none() && self.expansion_used()
        {
            return Err("Invalid expansion job record.".into());
        }
        Ok(())
    }
    /// re795: the XJ2 record. Independent of the frozen career bytes and XJ1.
    pub fn encode_expansion(self) -> [u8; EXPANSION_RECORD] {
        let mut bytes = [0; EXPANSION_RECORD];
        bytes[..4].copy_from_slice(&EXPANSION_MAGIC);
        bytes[4..8].copy_from_slice(&EXPANSION_VERSION.to_le_bytes());
        bytes[8..16].copy_from_slice(&expansion_identity().to_le_bytes());
        bytes[16..20].copy_from_slice(&u32::from(self.expansion_unlocked).to_le_bytes());
        for (index, xp) in self.expansion_xp.iter().enumerate() {
            bytes[20 + index * 4..24 + index * 4].copy_from_slice(&xp.to_le_bytes());
        }
        bytes
    }
    /// re795: restore XJ2, refusing (never clamping) a damaged record.
    pub fn restore_expansion(&mut self, bytes: &[u8]) -> Result<(), String> {
        if bytes.len() != EXPANSION_RECORD
            || bytes[..4] != EXPANSION_MAGIC
            || u32::from_le_bytes(bytes[4..8].try_into().unwrap()) != EXPANSION_VERSION
        {
            return Err("Unknown expansion job record.".into());
        }
        if u64::from_le_bytes(bytes[8..16].try_into().unwrap()) != expansion_identity() {
            return Err("Expansion job record names a different job order.".into());
        }
        let unlocked = u32::from_le_bytes(bytes[16..20].try_into().unwrap());
        if unlocked >> EXPANSION_COUNT != 0 {
            return Err("Expansion job record unlocks an unknown job.".into());
        }
        let mut next = *self;
        next.expansion_unlocked = unlocked as u8;
        for (index, xp) in next.expansion_xp.iter_mut().enumerate() {
            *xp = u32::from_le_bytes(bytes[20 + index * 4..24 + index * 4].try_into().unwrap());
        }
        if !next.expansion_used() {
            return Err("An unused expansion job record is never written.".into());
        }
        next.validate_expansion()?;
        *self = next;
        Ok(())
    }
    /// True when any roster-only job holds EXP, i.e. when the appended record is
    /// required to represent this career.
    pub fn roster_xp_used(self) -> bool {
        self.roster_xp.iter().any(|xp| *xp != 0)
    }
    pub fn extended_support_used(self) -> bool {
        self.support.extended()
    }
    pub fn encode_support_extension(self) -> [u8; crate::support_job::EXTENSION_SIZE] {
        self.support.encode_extension()
    }
    pub fn restore_support_extension(&mut self, bytes: &[u8]) -> Result<(), String> {
        self.support.restore_extension(bytes, self.main)
    }
    /// The appended roster EXP record. Independent of the frozen career bytes.
    pub fn encode_roster_xp(self) -> [u8; ROSTER_XP_RECORD] {
        let mut bytes = [0; ROSTER_XP_RECORD];
        bytes[..4].copy_from_slice(&ROSTER_XP_MAGIC);
        bytes[4..8].copy_from_slice(&ROSTER_XP_VERSION.to_le_bytes());
        bytes[8..16].copy_from_slice(&roster_xp_identity().to_le_bytes());
        for (index, xp) in self.roster_xp.iter().enumerate() {
            bytes[16 + index * 4..20 + index * 4].copy_from_slice(&xp.to_le_bytes());
        }
        bytes
    }
    /// Restore the appended roster EXP record. Bounds are checked here rather
    /// than clamped, so a damaged record is refused instead of silently
    /// rewriting a character's progress.
    pub fn restore_roster_xp(&mut self, bytes: &[u8]) -> Result<(), String> {
        if bytes.len() != ROSTER_XP_RECORD {
            return Err("Roster experience record has the wrong extent.".into());
        }
        if bytes[..4] != ROSTER_XP_MAGIC {
            return Err("Unknown roster experience record.".into());
        }
        if u32::from_le_bytes(bytes[4..8].try_into().unwrap()) != ROSTER_XP_VERSION {
            return Err("Unknown roster experience revision.".into());
        }
        if u64::from_le_bytes(bytes[8..16].try_into().unwrap()) != roster_xp_identity() {
            return Err("Roster experience record names a different job order.".into());
        }
        let mut next = *self;
        for (index, xp) in next.roster_xp.iter_mut().enumerate() {
            *xp = u32::from_le_bytes(bytes[16 + index * 4..20 + index * 4].try_into().unwrap());
        }
        *self = next;
        Ok(())
    }
    pub fn progress(self, job: Job, rules: &Rules) -> Result<JobProgress, String> {
        self.validate(rules)?;
        if self.main.is_none() {
            return Err("Training character has no job progression.".into());
        }
        let xp = self.xp_of(job);
        let level = rules.level(xp);
        let start = rules.thresholds[usize::from(level) - 1];
        Ok(JobProgress {
            level: self.capped_level(job, rules),
            total_xp: xp,
            level_xp: xp - start,
            next_level_xp: rules
                .thresholds
                .get(usize::from(level))
                .map(|next| next - start),
        })
    }
    /// Caller supplies an authority-generated reward amount, never a client claim.
    /// Only the current main job receives EXP. Excess at the configured cap is lost.
    /// The earned-merit model reads that discarded excess through
    /// [`Self::award_with_merit`]; this wrapper keeps every other caller exact.
    pub fn award(&mut self, amount: u32, rules: &Rules) -> Result<u32, String> {
        Ok(self.award_with_merit(amount, rules)?.0)
    }
    /// The same award, additionally reporting the EXP the configured cap would
    /// discard. Only a main job already at its earned cap can produce excess, so
    /// a career below the cap always reports zero.
    pub fn award_with_merit(&mut self, amount: u32, rules: &Rules) -> Result<(u32, u32), String> {
        self.validate(rules)?;
        let main = self.main.ok_or("Training career cannot earn job EXP.")?;
        let xp = self.xp_of_mut(main);
        let before = *xp;
        *xp = xp.saturating_add(amount).min(rules.maximum_xp());
        let applied = *xp - before;
        Ok((applied, amount.saturating_sub(applied)))
    }
    pub fn lose_experience(&mut self, amount: u32, rules: &Rules) -> Result<u32, String> {
        self.validate(rules)?;
        let main = self.main.ok_or("Training career has no job EXP.")?;
        let xp = self.xp_of_mut(main);
        let before = *xp;
        *xp = xp.saturating_sub(amount);
        Ok(before - *xp)
    }
    pub fn change_main(
        &mut self,
        job: Job,
        context: ChangeContext,
        rules: &Rules,
    ) -> Result<bool, String> {
        self.validate(rules)?;
        if self.solo_trial
            || self.main.is_none()
            || !context.allowed()
            || self.main == Some(job)
            || !self.job_unlocked(job)
        {
            return Ok(false);
        }
        self.cancel_manafont();
        self.main = Some(job);
        self.support.main_changed(job);
        Ok(true)
    }
    pub fn knows(self, id: SpellId) -> bool {
        let index = usize::from(id.0);
        self.learned[index / 64] & (1 << (index % 64)) != 0
    }
    fn eligible(self, id: SpellId, rules: &Rules) -> Result<bool, String> {
        if self.real_spells_enabled() && crate::spellbook::Spell::decode(id.value()).is_err() {
            return Ok(false);
        }
        let Some(job) = self.main else {
            return Ok(false);
        };
        let Some(spell) = rules.spell(id) else {
            return Ok(false);
        };
        let minimum = spell.level_for(job);
        Ok(minimum != 0 && self.capped_level(job, rules) >= minimum)
    }
    pub fn can_learn(self, id: SpellId, rules: &Rules) -> Result<bool, String> {
        self.validate(rules)?;
        Ok(!self.knows(id) && self.eligible(id, rules)?)
    }
    /// This updates knowledge only. The authority's LearnScroll command consumes
    /// an owned scroll and publishes bag/career together.
    pub fn learn(&mut self, id: SpellId, rules: &Rules) -> Result<bool, String> {
        if !self.can_learn(id, rules)? {
            return Ok(false);
        }
        let index = usize::from(id.0);
        self.learned[index / 64] |= 1 << (index % 64);
        Ok(true)
    }
    pub fn can_cast(self, id: SpellId, rules: &Rules) -> Result<bool, String> {
        self.validate(rules)?;
        let sub_eligible = self
            .support_level_for_selected(rules)?
            .is_some_and(|(job, level)| {
                rules
                    .spell(id)
                    .is_some_and(|spell| spell.level_for(job) != 0 && level >= spell.level_for(job))
            });
        Ok(self.knows(id) && (self.eligible(id, rules)? || sub_eligible))
    }
    /// Own bounded record: schemas1..5 use176 bytes; schemas6..19 use184 bytes.
    /// Schema19 explicitly records solo trial context, retaining all selections.
    /// Zero imports training mode. Nonzero records carry schema and rules identity.
    pub fn encode(self, rules: &Rules) -> Result<Vec<u8>, String> {
        self.validate(rules)?;
        let mut bytes = vec![
            0;
            if self.manafont_enabled() {
                MAX_RECORD_SIZE
            } else {
                RECORD_SIZE
            }
        ];
        if self.main.is_none() {
            return Ok(bytes);
        }
        let schema = if self.solo_trial {
            19u32
        } else if self.support.used() {
            18u32
        } else if self.encounters {
            17u32
        } else if self.campaign.is_some() {
            16u32
        } else if self.hand_to_hand_enabled() {
            if self.upgrades_enabled() {
                15u32
            } else {
                14u32
            }
        } else if self.weapon_timing_enabled() {
            if self.upgrades_enabled() {
                13u32
            } else {
                12u32
            }
        } else if self.upgrades_enabled() {
            11u32
        } else if self.equipment_enabled() {
            10u32
        } else if self.real_casts_enabled() {
            9u32
        } else if self.real_spells_enabled() {
            8u32
        } else if self.damage_interruptions_enabled() {
            7u32
        } else if self.manafont_enabled() {
            6u32
        } else if self.resources_enabled() {
            5u32
        } else if self.abilities_enabled() {
            4u32
        } else if !self.training_actions_allowed() {
            3u32
        } else if self.has_combat_rules() {
            2
        } else {
            1
        };
        bytes[..4].copy_from_slice(&schema.to_le_bytes());
        bytes[4] = self.main.unwrap() as u8;
        bytes[5..8].copy_from_slice(&self.benediction.to_le_bytes()[..3]);
        bytes[8..16].copy_from_slice(&self.rules.to_le_bytes());
        for (i, xp) in self.xp.iter().enumerate() {
            bytes[16 + i * 4..20 + i * 4].copy_from_slice(&xp.to_le_bytes());
        }
        for (i, learned) in self.learned.iter().enumerate() {
            bytes[40 + i * 8..48 + i * 8].copy_from_slice(&learned.to_le_bytes());
        }
        bytes[168..176].copy_from_slice(&self.combat.to_le_bytes());
        if self.manafont_enabled() {
            bytes[176..180].copy_from_slice(&self.manafont_recast.to_le_bytes());
            bytes[180..182].copy_from_slice(&self.manafont_active.to_le_bytes());
            if self.real_spells_enabled() {
                bytes[182] = self.archived_prototype | (self.support.packed() << 2);
                bytes[183] = self.campaign.map_or(0, |c| c as u8);
            }
        }
        Ok(bytes)
    }
    pub fn decode(bytes: &[u8], rules: &Rules) -> Result<Self, String> {
        if ![RECORD_SIZE, MAX_RECORD_SIZE].contains(&bytes.len()) {
            return Err("Invalid career record size.".into());
        }
        if bytes.iter().all(|byte| *byte == 0) {
            return Ok(Self::default());
        }
        let schema = u32::from_le_bytes(bytes[..4].try_into().unwrap());
        let combat = u64::from_le_bytes(bytes[168..176].try_into().unwrap());
        if !matches!(schema, 1..=19)
            || (schema >= 6 && bytes.len() != MAX_RECORD_SIZE)
            || (schema < 6
                && bytes.len() == MAX_RECORD_SIZE
                && bytes[176..].iter().any(|b| *b != 0))
            || ((6..=7).contains(&schema) && bytes[182..] != [0; 2])
            || ((8..=17).contains(&schema) && bytes[182] > 3)
            || ((8..=15).contains(&schema) && bytes[183] != 0)
            || (schema >= 16 && bytes[183] == 0)
            || (schema < 4 && bytes[5..8] != [0; 3])
            || (schema == 1 && combat != 0)
            || (schema == 2 && combat != crate::job_content::combat_identity())
            || (schema == 3 && combat != crate::job_content::career_identity())
            || (schema == 4 && combat != crate::job_content::ability_identity())
            || (schema == 5 && combat != crate::resources::identity())
            || (schema == 6 && combat != crate::job_content::manafont_identity())
            || (schema == 7 && combat != crate::job_content::interruption_identity())
            || (schema == 8 && combat != crate::spellbook::mechanics_identity())
            || (schema == 9 && combat != crate::spellbook::cast_mechanics_identity())
            || (schema == 10 && combat != crate::equipment::identity())
            || (schema == 11 && combat != crate::equipment_upgrades::identity())
            || (schema == 12 && combat != crate::weapon_timing::identity(false))
            || (schema == 13 && combat != crate::weapon_timing::identity(true))
            || (schema == 14 && combat != crate::hand_to_hand::identity(false))
            || (schema == 15 && combat != crate::hand_to_hand::identity(true))
        {
            return Err("Invalid career schema/reserved bytes.".into());
        }
        let mut career = Self {
            main: Some(Job::decode(bytes[4])?),
            rules: u64::from_le_bytes(bytes[8..16].try_into().unwrap()),
            combat,
            benediction: u32::from_le_bytes([bytes[5], bytes[6], bytes[7], 0]),
            ..Self::default()
        };
        for (i, xp) in career.xp.iter_mut().enumerate() {
            *xp = u32::from_le_bytes(bytes[16 + i * 4..20 + i * 4].try_into().unwrap());
        }
        for (i, learned) in career.learned.iter_mut().enumerate() {
            *learned = u64::from_le_bytes(bytes[40 + i * 8..48 + i * 8].try_into().unwrap());
        }
        if schema >= 6 {
            career.manafont_recast = u32::from_le_bytes(bytes[176..180].try_into().unwrap());
            career.manafont_active = u16::from_le_bytes(bytes[180..182].try_into().unwrap());
            if schema >= 8 {
                career.archived_prototype = bytes[182] & 3;
                if schema >= 18 {
                    career.support =
                        crate::support_job::Progress::decode(bytes[182] >> 2, career.main)?;
                    if schema == 18 && !career.support.used() {
                        return Err("Noncanonical empty support record".into());
                    }
                }
                if schema >= 16 {
                    career.campaign = Some(crate::campaign::Campaign::decode(bytes[183])?);
                    career.encounters = schema >= 17;
                }
                career.solo_trial = schema == 19;
            }
        }
        career.validate(rules)?;
        Ok(career)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn campaign_progression_preserves_legacy_and_all_six_jobs_roundtrip() {
        use crate::campaign::{Campaign, SUPPORTED_LEVEL};
        for job in Job::ALL {
            let legacy = Career::start_timed(job).unwrap();
            let legacy_rules = crate::job_content::rules_for(legacy).unwrap();
            let original = legacy.encode(legacy_rules).unwrap();
            let mut c = Career::start_campaign(job, Campaign::SanDoria).unwrap();
            let rules = crate::job_content::rules_for(c).unwrap();
            assert_ne!(rules.identity(), legacy_rules.identity());
            assert_eq!(c.award(499, rules).unwrap(), 499);
            assert_eq!(c.progress(job, rules).unwrap().level, 1);
            assert_eq!(c.award(1, rules).unwrap(), 1);
            assert_eq!(c.progress(job, rules).unwrap().level, 2);
            assert!(crate::resources::caps(c).hp > 100);
            assert!(c.adopt_upgrade_rules(change()).unwrap());
            assert_eq!(c.campaign(), Some(Campaign::SanDoria));
            let bytes = c.encode(rules).unwrap();
            assert_eq!(u32::from_le_bytes(bytes[..4].try_into().unwrap()), 16);
            assert_eq!(
                Career::decode(
                    &bytes,
                    crate::job_content::rules_for_record(&bytes).unwrap()
                )
                .unwrap(),
                c
            );
            assert!(Career::decode(&bytes, legacy_rules).is_err());
            for at in [8, 183] {
                let mut bad = bytes.clone();
                bad[at] ^= 255;
                assert!(crate::job_content::rules_for_record(&bad)
                    .and_then(|r| Career::decode(&bad, r))
                    .is_err());
            }
            let mut downgrade = bytes.clone();
            downgrade[..4].copy_from_slice(&13u32.to_le_bytes());
            assert!(Career::decode(&downgrade, rules).is_err());
            c.award(u32::MAX, rules).unwrap();
            assert_eq!(c.progress(job, rules).unwrap().level, SUPPORTED_LEVEL);
            assert_eq!(c.award(30, rules).unwrap(), 0);
            assert_eq!(
                Career::decode(&original, legacy_rules)
                    .unwrap()
                    .encode(legacy_rules)
                    .unwrap(),
                original
            );
        }
    }

    #[test]
    fn level_five_campaign_save_loads_then_explicitly_adopts_current_rules() {
        let campaign = crate::campaign::Campaign::SanDoria;
        let current = crate::campaign::rules(campaign).unwrap();
        let predecessor = crate::campaign::predecessor_rules(campaign).unwrap();
        let mut saved = Career::start_campaign(Job::Warrior, campaign)
            .unwrap()
            .encode(current)
            .unwrap();
        saved[8..16].copy_from_slice(&predecessor.identity().to_le_bytes());
        let mut career = Career::decode(&saved, predecessor).unwrap();
        assert_eq!(
            crate::job_content::rules_for_record(&saved)
                .unwrap()
                .level_cap(),
            5
        );
        career.award(3500, predecessor).unwrap();
        let before = career.encode(predecessor).unwrap();
        assert!(career
            .adopt_campaign_progression(ChangeContext {
                alive: true,
                at_job_change_location: true,
                ..Default::default()
            })
            .unwrap());
        let upgraded = crate::job_content::rules_for(career).unwrap();
        assert_eq!(upgraded.level_cap(), 50);
        assert_eq!(career.progress(Job::Warrior, upgraded).unwrap().level, 5);
        assert_eq!(
            career.progress(Job::Warrior, upgraded).unwrap().total_xp,
            3500
        );
        let after = career.encode(upgraded).unwrap();
        assert_eq!(&before[16..168], &after[16..168]);
        assert_ne!(&before[8..16], &after[8..16]);
        career.award(1500, upgraded).unwrap();
        assert_eq!(career.progress(Job::Warrior, upgraded).unwrap().level, 6);
    }

    #[test]
    fn campaign_timing_adoption_preserves_campaign_state_and_upgrade_tier() {
        let rules = crate::campaign::rules(crate::campaign::Campaign::SanDoria).unwrap();
        let context = ChangeContext {
            alive: true,
            at_job_change_location: true,
            ..Default::default()
        };
        for upgrades in [false, true] {
            let mut encoded =
                Career::start_campaign(Job::WhiteMage, crate::campaign::Campaign::SanDoria)
                    .unwrap()
                    .encode(rules)
                    .unwrap();
            encoded[168..176]
                .copy_from_slice(&crate::weapon_timing::identity(upgrades).to_le_bytes());
            let mut career = Career::decode(&encoded, rules).unwrap();
            career.award(275, rules).unwrap();
            career.adopt_encounters(context).unwrap();
            let before = career.encode(rules).unwrap();
            let unchanged = career;
            assert!(!career
                .adopt_campaign_timing(ChangeContext::default())
                .unwrap());
            assert_eq!(career, unchanged);
            assert!(career.adopt_campaign_timing(context).unwrap());
            let after = career.encode(rules).unwrap();
            assert_eq!(&after[..168], &before[..168]);
            assert_ne!(&after[168..176], &before[168..176]);
            assert_eq!(&after[176..], &before[176..]);
            assert_eq!(career, Career::decode(&after, rules).unwrap());
            assert_eq!(career.upgrades_enabled(), upgrades);
            assert!(!career.adopt_campaign_timing(context).unwrap());
        }
    }
    #[test]
    fn campaign_scroll_learning_uses_current_rules_and_job_eligibility() {
        use crate::{campaign::Campaign, inventory::Bag, journey::Journey, spellbook::Scroll};
        for (job, scroll) in [
            (Job::WhiteMage, Scroll::Cure),
            (Job::BlackMage, Scroll::Stone),
        ] {
            let mut career = Career::start_campaign(job, Campaign::SanDoria).unwrap();
            let mut bag = Bag::default();
            assert!(bag.add(scroll.item(), 1));
            assert!(bag
                .learn_real_scroll(&mut career, scroll, Journey::Available)
                .unwrap());
            assert!(career.knows(SpellId::new(scroll.spell() as u16).unwrap()));
            assert_eq!(bag.count(scroll.item()), 0);
            assert!(!bag
                .learn_real_scroll(&mut career, scroll, Journey::Available)
                .unwrap());
        }
    }
    // Explicit synthetic data, not asserted retail EXP/scroll tables.
    fn rules() -> Rules {
        Rules::new(
            vec![0, 100, 250, 500],
            vec![
                SpellRule {
                    id: SpellId::new(7).unwrap(),
                    levels: [0, 0, 2, 0, 3, 0],
                    roster_levels: [0; ROSTER_EXTRA],
                },
                SpellRule {
                    id: SpellId::new(1023).unwrap(),
                    levels: [0, 0, 0, 1, 0, 0],
                    roster_levels: [0; ROSTER_EXTRA],
                },
            ],
        )
        .unwrap()
    }
    fn change() -> ChangeContext {
        ChangeContext {
            at_job_change_location: true,
            alive: true,
            ..ChangeContext::default()
        }
    }
    #[test]
    fn timing_adoption_preserves_claim_and_progress_without_regrant() {
        let context = ChangeContext {
            at_job_change_location: true,
            alive: true,
            ..Default::default()
        };
        let rules = crate::job_content::real_spell_rules().unwrap();
        for upgrade_first in [false, true] {
            let mut career = Career::start_equipped(Job::Warrior).unwrap();
            career.award(50, rules).unwrap();
            if upgrade_first {
                assert!(career.adopt_upgrade_rules(context).unwrap());
            }
            let progress = career.progress(Job::Warrior, rules).unwrap();
            assert!(career.adopt_weapon_timing(context).unwrap());
            assert_eq!(career.upgrades_enabled(), upgrade_first);
            assert_eq!(career.progress(Job::Warrior, rules).unwrap(), progress);
            let encoded = career.encode(rules).unwrap();
            assert_eq!(Career::decode(&encoded, rules).unwrap(), career);
            assert_eq!(
                u32::from_le_bytes(encoded[..4].try_into().unwrap()),
                if upgrade_first { 13 } else { 12 }
            );
            assert!(!career.adopt_weapon_timing(context).unwrap());
            if !upgrade_first {
                assert!(career.adopt_upgrade_rules(context).unwrap());
            }
            assert!(career.weapon_timing_enabled());
            assert!(career.upgrades_enabled());
            assert!(!career.adopt_upgrade_rules(context).unwrap());
        }
    }
    #[test]
    fn schema8_runtime_adoption_is_explicit_lossless_and_codec_bound() {
        let rules = crate::job_content::real_spell_rules().unwrap();
        let mut career = Career::start_real(Job::WhiteMage).unwrap();
        career.award(100, rules).unwrap();
        career.learn(SpellId::new(1).unwrap(), rules).unwrap();
        assert!(career.begin_benediction());
        career.tick_abilities();
        let old = career;
        let bytes = old.encode(rules).unwrap();
        assert_eq!(&bytes[..4], &8u32.to_le_bytes());
        assert_eq!(Career::decode(&bytes, rules).unwrap(), old);
        assert!(!career
            .adopt_real_cast_rules(ChangeContext::default())
            .unwrap());
        assert_eq!(career, old);
        assert!(career.adopt_real_cast_rules(change()).unwrap());
        assert_eq!(
            career.progress(Job::WhiteMage, rules).unwrap(),
            old.progress(Job::WhiteMage, rules).unwrap()
        );
        assert_eq!(career.benediction_cooldown(), old.benediction_cooldown());
        assert!(career.knows(SpellId::new(1).unwrap()));
        let mut new = career.encode(rules).unwrap();
        assert_eq!(&new[..4], &9u32.to_le_bytes());
        assert_eq!(Career::decode(&new, rules).unwrap(), career);
        assert!(!career.adopt_real_cast_rules(change()).unwrap());
        new[..4].copy_from_slice(&8u32.to_le_bytes());
        assert!(Career::decode(&new, rules).is_err());
        let mut bad = bytes;
        bad[..4].copy_from_slice(&9u32.to_le_bytes());
        assert!(Career::decode(&bad, rules).is_err());
    }

    #[test]
    fn real_spell_adoption_preserves_old_fields_and_archives_prototype_knowledge() {
        let old_rules = crate::job_content::prototype().unwrap();
        let new_rules = crate::job_content::real_spell_rules().unwrap();
        let mend = SpellId::new(crate::job_content::STARTER_HEALING).unwrap();
        let ember = SpellId::new(crate::job_content::STARTER_ELEMENTAL).unwrap();
        let cure = SpellId::new(crate::spellbook::Spell::Cure as u16).unwrap();
        let stone = SpellId::new(crate::spellbook::Spell::Stone as u16).unwrap();
        for combat in [
            0,
            crate::job_content::combat_identity(),
            crate::job_content::career_identity(),
            crate::job_content::ability_identity(),
            crate::resources::identity(),
            crate::job_content::manafont_identity(),
            crate::job_content::interruption_identity(),
        ] {
            let mut old = Career::start(Job::WhiteMage, old_rules);
            old.award(500, old_rules).unwrap();
            assert!(old.learn(mend, old_rules).unwrap());
            old.combat = combat;
            if old.abilities_enabled() {
                assert!(old.begin_benediction());
            }
            assert!(old
                .change_main(Job::BlackMage, change(), old_rules)
                .unwrap());
            old.award(500, old_rules).unwrap();
            assert!(old.learn(ember, old_rules).unwrap());
            if old.manafont_enabled() {
                assert!(old.begin_manafont());
            }
            let old_bytes = old.encode(old_rules).unwrap();
            let mut adopted = Career::decode(&old_bytes, old_rules).unwrap();
            let mut denied = change();
            denied.casting = true;
            assert!(!adopted.adopt_real_spell_rules(denied).unwrap());
            assert_eq!(adopted, old);
            assert!(adopted.adopt_real_spell_rules(change()).unwrap());
            assert_eq!(adopted.main, old.main);
            assert_eq!(adopted.xp, old.xp);
            let mut cleared = old.learned;
            for key in [mend, ember] {
                let id = usize::from(key.value());
                cleared[id / 64] &= !(1 << (id % 64));
            }
            assert_eq!(adopted.learned, cleared);
            assert_eq!(adopted.benediction, old.benediction);
            assert_eq!(adopted.manafont_recast, old.manafont_recast);
            assert_eq!(adopted.manafont_active, old.manafont_active);
            assert!(!adopted.knows(mend) && !adopted.knows(ember));
            for scroll in crate::job_content::StarterScroll::ALL {
                assert!(adopted.knows_archived_prototype(scroll));
            }
            assert!(!adopted.knows(cure) && !adopted.knows(stone));
            assert!(!adopted.can_cast(mend, new_rules).unwrap());
            assert!(!adopted.can_cast(ember, new_rules).unwrap());
            assert!(!adopted.can_learn(mend, new_rules).unwrap());
            assert!(adopted.learn(stone, new_rules).unwrap());
            assert!(!adopted.learn(cure, new_rules).unwrap());
            let encoded = adopted.encode(new_rules).unwrap();
            assert_eq!(encoded.len(), MAX_RECORD_SIZE);
            assert_eq!(&encoded[..4], &8u32.to_le_bytes());
            assert_eq!(Career::decode(&encoded, new_rules).unwrap(), adopted);
            assert_eq!(encoded[182], 3);
            for at in [182, 183] {
                let mut bad = encoded.clone();
                bad[at] |= 4;
                assert!(Career::decode(&bad, new_rules).is_err());
            }
            let mut leaked = encoded.clone();
            let at = 40 + (usize::from(mend.value()) / 64) * 8;
            let mut word = u64::from_le_bytes(leaked[at..at + 8].try_into().unwrap());
            word |= 1 << (mend.value() % 64);
            leaked[at..at + 8].copy_from_slice(&word.to_le_bytes());
            assert!(Career::decode(&leaked, new_rules).is_err());
            assert!(Career::decode(&encoded, old_rules).is_err());
            let mut forged = encoded;
            forged[..4].copy_from_slice(&7u32.to_le_bytes());
            assert!(Career::decode(&forged, new_rules).is_err());
            assert_eq!(old.encode(old_rules).unwrap(), old_bytes);
            assert!(!adopted.adopt_real_spell_rules(change()).unwrap());
        }
        assert!(!Career::default().adopt_real_spell_rules(change()).unwrap());
    }
    #[test]
    fn real_spell_career_keeps_resource_and_melee_rules_and_exact_learning_boundaries() {
        let rules = crate::job_content::real_spell_rules().unwrap();
        let mut career = Career::start_real(Job::RedMage).unwrap();
        let cure = SpellId::new(1).unwrap();
        let stone = SpellId::new(159).unwrap();
        career.award(250, rules).unwrap();
        assert!(career.learn(cure, rules).unwrap());
        assert!(!career.learn(stone, rules).unwrap());
        career.award(250, rules).unwrap();
        assert!(career.learn(stone, rules).unwrap());
        assert!(
            career.resources_enabled()
                && career.manafont_enabled()
                && career.damage_interruptions_enabled()
        );
        assert!(!career.training_actions_allowed());
        assert_eq!(
            crate::resources::caps(career),
            crate::resources::Caps { hp: 118, mp: 49 }
        );
        assert_eq!(
            crate::job_content::strike_damage(
                career,
                crate::inventory::Bag::default(),
                crate::progression::Progress::default(),
                crate::roles::Role::Medic
            )
            .unwrap(),
            25
        );
        let mut downgraded = career;
        assert!(!downgraded.adopt_combat_rules(change(), rules).unwrap());
        assert_eq!(downgraded, career);
        assert!(career
            .validate(crate::job_content::prototype().unwrap())
            .is_err());
    }

    #[test]
    fn progress_is_per_job_with_exact_boundaries_and_saturating_awards() {
        let rules = rules();
        let mut career = Career::start(Job::Warrior, &rules);
        for (award, level, level_xp, next) in [
            (99, 1, 99, Some(100)),
            (1, 2, 0, Some(150)),
            (149, 2, 149, Some(150)),
            (1, 3, 0, Some(250)),
        ] {
            assert_eq!(career.award(award, &rules).unwrap(), award);
            let p = career.progress(Job::Warrior, &rules).unwrap();
            assert_eq!(
                (p.level, p.level_xp, p.next_level_xp),
                (level, level_xp, next)
            );
        }
        assert!(career
            .change_main(Job::WhiteMage, change(), &rules)
            .unwrap());
        assert_eq!(career.progress(Job::WhiteMage, &rules).unwrap().level, 1);
        career.award(100, &rules).unwrap();
        assert_eq!(career.progress(Job::WhiteMage, &rules).unwrap().level, 2);
        assert_eq!(career.progress(Job::Warrior, &rules).unwrap().total_xp, 250);
        assert!(career.change_main(Job::Warrior, change(), &rules).unwrap());
        assert_eq!(career.award(u32::MAX, &rules).unwrap(), 250);
        assert_eq!(
            career.progress(Job::Warrior, &rules).unwrap(),
            JobProgress {
                level: 4,
                total_xp: 500,
                level_xp: 0,
                next_level_xp: None
            }
        );
        assert_eq!(career.award(1, &rules).unwrap(), 0);
        assert_eq!(career.progress(Job::Thief, &rules).unwrap().total_xp, 0);
    }
    #[test]
    fn knowledge_requires_main_job_and_level_and_survives_switch_or_level_loss() {
        let rules = rules();
        let heal = SpellId::new(7).unwrap();
        let last = SpellId::new(1023).unwrap();
        let mut career = Career::start(Job::WhiteMage, &rules);
        assert!(!career.can_cast(heal, &rules).unwrap());
        assert!(!career.learn(heal, &rules).unwrap());
        career.award(100, &rules).unwrap();
        assert!(
            !career.can_cast(heal, &rules).unwrap(),
            "level alone cannot grant an unlearned spell"
        );
        assert!(career.learn(heal, &rules).unwrap());
        assert!(career.can_cast(heal, &rules).unwrap());
        let known = career;
        assert!(!career.learn(heal, &rules).unwrap());
        assert_eq!(career, known, "repeat learning mutated career");
        assert!(career.change_main(Job::Warrior, change(), &rules).unwrap());
        assert!(career.knows(heal));
        assert!(!career.can_cast(heal, &rules).unwrap());
        assert!(!career.learn(last, &rules).unwrap());
        assert!(career.change_main(Job::RedMage, change(), &rules).unwrap());
        career.award(100, &rules).unwrap();
        assert!(
            !career.can_cast(heal, &rules).unwrap(),
            "another job's level unlocked casting"
        );
        career.award(150, &rules).unwrap();
        assert!(career.can_cast(heal, &rules).unwrap());
        assert_eq!(career.lose_experience(1, &rules).unwrap(), 1);
        assert!(career.knows(heal));
        assert!(!career.can_cast(heal, &rules).unwrap());
        assert_eq!(career.lose_experience(u32::MAX, &rules).unwrap(), 249);
        assert_eq!(career.progress(Job::RedMage, &rules).unwrap().level, 1);
        assert!(career
            .change_main(Job::WhiteMage, change(), &rules)
            .unwrap());
        assert!(career.can_cast(heal, &rules).unwrap());
        assert!(career
            .change_main(Job::BlackMage, change(), &rules)
            .unwrap());
        assert!(career.learn(last, &rules).unwrap());
        assert!(career.can_cast(last, &rules).unwrap());
    }
    #[test]
    fn blocked_job_changes_preserve_all_career_state() {
        let rules = rules();
        let mut career = Career::start(Job::WhiteMage, &rules);
        career.award(100, &rules).unwrap();
        career.learn(SpellId::new(7).unwrap(), &rules).unwrap();
        let before = career;
        for context in [
            ChangeContext {
                at_job_change_location: false,
                ..change()
            },
            ChangeContext {
                alive: false,
                ..change()
            },
            ChangeContext {
                in_combat: true,
                ..change()
            },
            ChangeContext {
                casting: true,
                ..change()
            },
            ChangeContext {
                moving: true,
                ..change()
            },
            ChangeContext {
                resting: true,
                ..change()
            },
            ChangeContext {
                paused: true,
                ..change()
            },
        ] {
            assert!(!career.change_main(Job::Warrior, context, &rules).unwrap());
            assert_eq!(career, before);
        }
        assert!(!career
            .change_main(Job::WhiteMage, change(), &rules)
            .unwrap());
        assert_eq!(career, before);
    }
    #[test]
    fn explicit_legacy_training_record_grants_no_job_or_spell() {
        let rules = rules();
        let mut training = Career::default();
        assert_eq!(training.main(), None);
        assert_eq!(training.encode(&rules).unwrap(), [0; RECORD_SIZE]);
        assert_eq!(Career::decode(&[0; RECORD_SIZE], &rules).unwrap(), training);
        assert!(training.award(100, &rules).is_err());
        assert!(training.lose_experience(1, &rules).is_err());
        assert!(training.progress(Job::WhiteMage, &rules).is_err());
        assert!(!training
            .change_main(Job::WhiteMage, change(), &rules)
            .unwrap());
        assert!(!training.learn(SpellId::new(7).unwrap(), &rules).unwrap());
        assert_eq!(training, Career::default());
    }
    #[test]
    fn record_roundtrip_rejects_unknown_rules_ids_knowledge_and_reserved_bytes() {
        let rules = rules();
        let mut career = Career::start(Job::BlackMage, &rules);
        career.award(250, &rules).unwrap();
        career.learn(SpellId::new(1023).unwrap(), &rules).unwrap();
        career
            .change_main(Job::WhiteMage, change(), &rules)
            .unwrap();
        career.award(100, &rules).unwrap();
        career.learn(SpellId::new(7).unwrap(), &rules).unwrap();
        let bytes = career.encode(&rules).unwrap();
        assert_eq!(Career::decode(&bytes, &rules).unwrap(), career);
        for at in [0, 4, 7, 8, 168, 175] {
            let mut damaged = bytes.clone();
            damaged[at] = 255;
            assert!(
                Career::decode(&damaged, &rules).is_err(),
                "accepted damage at{at}"
            );
        }
        let mut damaged = bytes.clone();
        damaged[16..20].copy_from_slice(&501u32.to_le_bytes());
        assert!(Career::decode(&damaged, &rules).is_err());
        let mut damaged = bytes.clone();
        damaged[40] |= 1; // undefined spell zero
        assert!(Career::decode(&damaged, &rules).is_err());
        for len in 0..RECORD_SIZE {
            assert!(Career::decode(&bytes[..len], &rules).is_err());
        }
        assert!(Career::decode(&[0; RECORD_SIZE + 1], &rules).is_err());
        let other = Rules::new(vec![0, 101, 250, 500], rules.spells.clone()).unwrap();
        assert!(Career::decode(&bytes, &other).is_err());
        let before = career;
        assert!(career.award(1, &other).is_err());
        assert!(career.can_cast(SpellId::new(10).unwrap(), &other).is_err());
        assert!(career.can_learn(SpellId::new(7).unwrap(), &other).is_err());
        assert_eq!(career, before);
    }
    #[test]
    fn benediction_schema5_bounds_recast_and_preserves_it_across_jobs_and_adoption() {
        let rules = rules();
        let mut career = Career::start(Job::WhiteMage, &rules);
        assert!(career.begin_benediction());
        let used = career;
        assert_eq!(
            career.benediction_cooldown(),
            crate::job_content::BENEDICTION_RECAST
        );
        assert!(!career.begin_benediction());
        assert_eq!(
            Career::decode(&career.encode(&rules).unwrap(), &rules).unwrap(),
            career
        );
        assert!(career
            .change_main(Job::BlackMage, change(), &rules)
            .unwrap());
        for _ in 0..60 {
            career.tick_abilities();
        }
        assert!(career
            .change_main(Job::WhiteMage, change(), &rules)
            .unwrap());
        assert_eq!(
            career.benediction_cooldown(),
            used.benediction_cooldown() - 60
        );
        assert!(!career.adopt_combat_rules(change(), &rules).unwrap());
        for _ in 0..career.benediction_cooldown() {
            career.tick_abilities();
        }
        assert_eq!(career.benediction_cooldown(), 0);
        assert!(career.begin_benediction());
        let mut bad = career.encode(&rules).unwrap();
        bad[5..8].copy_from_slice(&(crate::job_content::BENEDICTION_RECAST + 1).to_le_bytes()[..3]);
        assert!(Career::decode(&bad, &rules).is_err());
        let mut old_bytes = used.encode(&rules).unwrap();
        old_bytes.truncate(crate::jobs::RECORD_SIZE);
        old_bytes[..4].copy_from_slice(&3u32.to_le_bytes());
        old_bytes[168..176].copy_from_slice(&crate::job_content::career_identity().to_le_bytes());
        assert!(Career::decode(&old_bytes, &rules).is_err());
        old_bytes[5..8].fill(0);
        let mut old = Career::decode(&old_bytes, &rules).unwrap();
        assert_eq!(old.encode(&rules).unwrap(), old_bytes);
        assert!(!old.training_actions_allowed());
        assert!(!old.begin_benediction());
        assert!(old.adopt_combat_rules(change(), &rules).unwrap());
        assert_eq!(old.benediction_cooldown(), 0);
        assert!(old.begin_benediction());
        assert_eq!(old, used);
    }

    #[test]
    fn manafont_timers_reject_impossible_records_and_survive_switch_adoption() {
        let rules = rules();
        let mut career = Career::start(Job::BlackMage, &rules);
        assert!(career.begin_manafont());
        let bytes = career.encode(&rules).unwrap();
        assert_eq!(bytes.len(), MAX_RECORD_SIZE);
        for (at, values) in [
            (
                176,
                (crate::job_content::MANAFONT_RECAST + 1)
                    .to_le_bytes()
                    .to_vec(),
            ),
            (
                180,
                (crate::job_content::MANAFONT_DURATION + 1)
                    .to_le_bytes()
                    .to_vec(),
            ),
            (182, vec![1, 0]),
        ] {
            let mut bad = bytes.clone();
            bad[at..at + values.len()].copy_from_slice(&values);
            assert!(Career::decode(&bad, &rules).is_err());
        }
        career.tick_abilities();
        let recast = career.manafont_cooldown();
        assert!(career.change_main(Job::Warrior, change(), &rules).unwrap());
        assert_eq!(career.manafont_remaining(), 0);
        assert_eq!(career.manafont_cooldown(), recast);
        assert!(career
            .change_main(Job::BlackMage, change(), &rules)
            .unwrap());
        assert!(!career.begin_manafont());
        for _ in 0..recast {
            career.tick_abilities();
        }
        assert!(career.begin_manafont());
        let mut old = Career::start(Job::WhiteMage, &rules);
        assert!(old.begin_benediction());
        let mut old_bytes = old.encode(&rules).unwrap();
        old_bytes.truncate(RECORD_SIZE);
        old_bytes[..4].copy_from_slice(&5u32.to_le_bytes());
        old_bytes[168..176].copy_from_slice(&crate::resources::identity().to_le_bytes());
        let mut legacy = Career::decode(&old_bytes, &rules).unwrap();
        assert_eq!(legacy.encode(&rules).unwrap(), old_bytes);
        assert!(legacy.adopt_combat_rules(change(), &rules).unwrap());
        assert_eq!(legacy, old);
    }

    #[test]
    fn combat_schema_import_identity_and_explicit_adoption_preserve_progress() {
        let rules = rules();
        let mut current = Career::start(Job::BlackMage, &rules);
        current.award(250, &rules).unwrap();
        current.learn(SpellId::new(1023).unwrap(), &rules).unwrap();
        let modern = current.encode(&rules).unwrap();
        assert_eq!(&modern[..4], &7u32.to_le_bytes());
        let mut old = modern.clone();
        old.truncate(crate::jobs::RECORD_SIZE);
        old[..4].copy_from_slice(&1u32.to_le_bytes());
        old[168..].fill(0);
        let mut legacy = Career::decode(&old, &rules).unwrap();
        assert_eq!(legacy.encode(&rules).unwrap(), old);
        assert!(!legacy.has_combat_rules());
        assert_eq!(
            legacy.progress(Job::BlackMage, &rules).unwrap(),
            current.progress(Job::BlackMage, &rules).unwrap()
        );
        assert!(legacy.knows(SpellId::new(1023).unwrap()));
        let before = legacy;
        assert!(!legacy
            .adopt_combat_rules(
                ChangeContext {
                    paused: true,
                    ..change()
                },
                &rules
            )
            .unwrap());
        assert_eq!(legacy, before);
        assert!(legacy.adopt_combat_rules(change(), &rules).unwrap());
        assert_eq!(legacy, current);
        assert!(!legacy.adopt_combat_rules(change(), &rules).unwrap());
        let mut hybrid_bytes = modern.clone();
        hybrid_bytes.truncate(crate::jobs::RECORD_SIZE);
        hybrid_bytes[..4].copy_from_slice(&2u32.to_le_bytes());
        hybrid_bytes[168..176]
            .copy_from_slice(&crate::job_content::combat_identity().to_le_bytes());
        let mut hybrid = Career::decode(&hybrid_bytes, &rules).unwrap();
        assert_eq!(hybrid.encode(&rules).unwrap(), hybrid_bytes);
        assert!(hybrid.has_combat_rules());
        assert!(hybrid.training_actions_allowed());
        assert!(hybrid.adopt_combat_rules(change(), &rules).unwrap());
        assert_eq!(hybrid, current);
        let mut wrong_schema = modern.clone();
        wrong_schema.truncate(crate::jobs::RECORD_SIZE);
        wrong_schema[..4].copy_from_slice(&2u32.to_le_bytes());
        assert!(Career::decode(&wrong_schema, &rules).is_err());
        wrong_schema = hybrid_bytes;
        wrong_schema.truncate(crate::jobs::RECORD_SIZE);
        wrong_schema[..4].copy_from_slice(&3u32.to_le_bytes());
        assert!(Career::decode(&wrong_schema, &rules).is_err());
        let mut unknown = modern.clone();
        unknown[168] ^= 255;
        assert!(Career::decode(&unknown, &rules).is_err());
        let mut unbound = modern.clone();
        unbound[168..].fill(0);
        assert!(Career::decode(&unbound, &rules).is_err());
        let mut smuggled = old;
        smuggled[168] = 1;
        assert!(Career::decode(&smuggled, &rules).is_err());
    }

    #[test]
    fn rules_require_bounded_monotonic_exp_and_unique_reachable_spell_eligibility() {
        for thresholds in [
            vec![],
            vec![0],
            vec![1, 100],
            vec![0, 0],
            vec![0, 100, 99],
            vec![0; 100],
        ] {
            assert!(Rules::new(thresholds, vec![]).is_err());
        }
        assert!(SpellId::new(1024).is_err());
        let id = SpellId::new(7).unwrap();
        assert!(Rules::new(
            vec![0, 100],
            vec![SpellRule {
                id,
                levels: [0; 6],
                roster_levels: [0; ROSTER_EXTRA],
            }]
        )
        .is_err());
        assert!(Rules::new(
            vec![0, 100],
            vec![SpellRule {
                id,
                levels: [3, 0, 0, 0, 0, 0],
                roster_levels: [0; ROSTER_EXTRA],
            }]
        )
        .is_err());
        let spell = SpellRule {
            id,
            levels: [1, 0, 0, 0, 0, 0],
            roster_levels: [0; ROSTER_EXTRA],
        };
        assert!(Rules::new(vec![0, 100], vec![spell, spell]).is_err());
        let ordered = rules();
        let reverse = Rules::new(
            ordered.thresholds.clone(),
            ordered.spells.iter().rev().copied().collect(),
        )
        .unwrap();
        assert_eq!(ordered.identity(), reverse.identity());
        for job in Job::ALL {
            assert_eq!(Job::decode(job as u8).unwrap(), job);
        }
        assert!(Job::decode(0).is_err());
        // Value 7 is Paladin since the roster widened; 21 and 22 are
        // Geomancer and Rune Fencer (re795); the first out-of-range
        // identifier is 23, one past the last roster job.
        assert_eq!(Job::decode(7).unwrap(), Job::Paladin);
        assert_eq!(Job::decode(21).unwrap(), Job::Geomancer);
        assert_eq!(Job::decode(22).unwrap(), Job::RuneFencer);
        assert!(Job::decode(23).is_err());
    }

    /// The roster is the twenty 1-75 jobs; `ALL` stays the frozen six that the
    /// career record encodes. Widening `ALL` would move `learned[]` off offset
    /// 40 and invalidate every prior save, so the split is load-bearing.
    #[test]
    fn roster_is_twenty_and_the_encoded_six_are_unchanged() {
        // re795: twenty-two with Geomancer and Rune Fencer; XJ1 stays at the
        // fourteen jobs of the 1-75 era.
        assert_eq!(ROSTER_COUNT, 22);
        assert_eq!(LEGACY_ROSTER_COUNT, 20);
        assert_eq!(XJ1_JOBS, 14);
        assert_eq!(ROSTER_XP_RECORD, 16 + 4 * 14);
        assert_eq!(Job::EXPANSION, [Job::Geomancer, Job::RuneFencer]);
        assert_eq!(JOB_COUNT, 6);
        assert_eq!(Job::ALL.len(), 6);
        assert_eq!(
            Job::ALL.map(|job| job as u8),
            [1, 2, 3, 4, 5, 6],
            "the encoded job identifiers are frozen"
        );
        assert_eq!(Job::ROSTER.len(), ROSTER_COUNT);
        // Stable ids, in order, one per position, with no gaps or repeats.
        for (index, job) in Job::ROSTER.into_iter().enumerate() {
            assert_eq!(job as u8 as usize, index + 1, "{job:?}");
            assert_eq!(job.roster_index(), index);
            assert_eq!(Job::decode(job as u8).unwrap(), job);
        }
        // Every encoded job is a roster job, in the same order, and only an
        // encoded job can address an encoded array.
        for (index, job) in Job::ALL.into_iter().enumerate() {
            assert_eq!(job.frozen(), Some(index));
            assert_eq!(Job::ROSTER[index], job);
        }
        let roster_only = Job::ROSTER.len() - Job::ALL.len();
        assert_eq!(roster_only, 16);
        for job in Job::ROSTER.into_iter().skip(JOB_COUNT) {
            assert_eq!(job.frozen(), None, "{job:?} must not be encoded");
        }
    }

    #[test]
    fn every_roster_job_has_a_distinct_label() {
        let mut labels: Vec<&str> = Job::ROSTER.into_iter().map(|job| job.label()).collect();
        labels.sort_unstable();
        let total = labels.len();
        labels.dedup();
        assert_eq!(labels.len(), total, "job labels must be distinct");
        assert!(Job::ROSTER
            .into_iter()
            .all(|job| !job.label().is_empty() && job.label().len() <= 16));
        assert_eq!(Job::Paladin.label(), "Paladin");
        assert_eq!(Job::DarkKnight.label(), "Dark Knight");
        assert_eq!(Job::Scholar.label(), "Scholar");
    }

    /// Roster-only progress lives entirely in the appended record: awards,
    /// losses and level reads never touch the frozen six-job array.
    #[test]
    fn roster_only_job_experience_uses_the_appended_record() {
        let mut c =
            Career::start_campaign_encounters(Job::Paladin, crate::campaign::Campaign::SanDoria)
                .unwrap();
        let rules = crate::job_content::rules_for(c).unwrap();
        assert!(!c.roster_xp_used());
        assert!(Job::ALL.into_iter().all(|job| c.xp_of(job) == 0));
        assert_eq!(c.xp_of(Job::Paladin), 0);

        assert_eq!(c.award(1_000, rules).unwrap(), 1_000);
        assert_eq!(c.xp_of(Job::Paladin), 1_000);
        assert_eq!(c.progress(Job::Paladin, rules).unwrap().total_xp, 1_000);
        assert!(c.roster_xp_used());
        // Nothing leaked into the encoded six.
        assert!(Job::ALL.into_iter().all(|job| c.xp_of(job) == 0));
        assert!(c.xp.iter().all(|xp| *xp == 0));

        // The other roster-only jobs stay independent.
        assert_eq!(c.xp_of(Job::DarkKnight), 0);
        assert_eq!(c.lose_experience(400, rules).unwrap(), 400);
        assert_eq!(c.xp_of(Job::Paladin), 600);
        assert!(c.xp.iter().all(|xp| *xp == 0));

        // The record round-trips and is refused for a foreign job order.
        let record = c.encode_roster_xp();
        let mut restored = c;
        restored.roster_xp = [0; XJ1_JOBS];
        assert!(!restored.roster_xp_used());
        restored.restore_roster_xp(&record).unwrap();
        assert_eq!(restored.xp_of(Job::Paladin), 600);
        assert_eq!(restored.encode_roster_xp(), record);

        // A frozen job still reads only its own encoded word.
        let mut frozen = c;
        frozen.xp[0] = 42;
        assert_eq!(frozen.xp_of(Job::Warrior), 42);
        assert_eq!(frozen.xp_of(Job::Paladin), 600);
    }
    /// A roster-only job must never reach an encoded array. `trial` and the
    /// starter/offer tables answer explicitly instead of indexing past six.
    #[test]
    fn roster_only_jobs_answer_no_trial_and_no_encoded_index() {
        assert_eq!(crate::limit_break::stars::maat_actor(Job::Puppetmaster), 0);
        assert_eq!(
            crate::limit_break::stars::Progress::arena_name(Job::Puppetmaster),
            "No trial staged"
        );
        assert_eq!(
            crate::limit_break::stars::trial(Job::Puppetmaster).ordinal,
            0
        );
        assert_eq!(crate::limit_break::stars::trial(Job::Warrior).ordinal, 139);
        // The six encoded jobs keep their real trials.
        for job in Job::ALL {
            assert_ne!(crate::limit_break::stars::trial(job).ordinal, 0, "{job:?}");
            assert_ne!(crate::limit_break::stars::maat_actor(job), 0, "{job:?}");
        }
    }
}
