//! Ordinary WAR/MNK job traits. Every tier here is an authored offline
//! approximation, because the dictionary pages these rows come from state no
//! number for these families. A tier is earned at its main-job level; a support
//! job contributes at the campaign's 37 cap. Merit-gated group-2 traits live in
//! [`crate::merits`]; KickAttacks lives in [`crate::mnk_toolkit`].
use crate::jobs::{Career, Job};

pub const SOURCE: &str = include_str!("../content/campaign/job-traits.txt");
/// Independent appended trait context. Never widens the JAB/JAH/JAM/FAL/MED
/// extents; trait state itself is derived from the career, so only adoption is
/// recorded here.
pub const RECORD_SIZE: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Trait {
    DefenseBonus = 1,
    AttackBonus = 2,
    MaxHpBoost = 3,
    MaxHpBoostII = 4,
    DoubleAttack = 5,
    SubtleBlow = 6,
    Counter = 7,
    ResistVirus = 8,
}

impl Trait {
    pub const EVERY: [Self; 8] = [
        Self::DefenseBonus,
        Self::AttackBonus,
        Self::MaxHpBoost,
        Self::MaxHpBoostII,
        Self::DoubleAttack,
        Self::SubtleBlow,
        Self::Counter,
        Self::ResistVirus,
    ];
    /// Stable key used by the content table.
    pub fn key(self) -> &'static str {
        match self {
            Self::DefenseBonus => "defensebonus",
            Self::AttackBonus => "attackbonus",
            Self::MaxHpBoost => "maxhpboost",
            Self::MaxHpBoostII => "maxhpboostii",
            Self::DoubleAttack => "doubleattack",
            Self::SubtleBlow => "subtleblow",
            Self::Counter => "counter",
            Self::ResistVirus => "resistvirus",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::DefenseBonus => "Defense Bonus",
            Self::AttackBonus => "Attack Bonus",
            Self::MaxHpBoost => "Max HP Boost",
            Self::MaxHpBoostII => "Max HP Boost II",
            Self::DoubleAttack => "Double Attack",
            Self::SubtleBlow => "Subtle Blow",
            Self::Counter => "Counter",
            Self::ResistVirus => "Resist Virus",
        }
    }
    /// Jobs this family belongs to. Max HP Boost is shared by both jobs.
    pub fn jobs(self) -> &'static [Job] {
        match self {
            Self::DefenseBonus | Self::AttackBonus | Self::DoubleAttack => &[Job::Warrior],
            Self::MaxHpBoost => &[Job::Warrior, Job::Monk],
            Self::MaxHpBoostII | Self::SubtleBlow | Self::Counter => &[Job::Monk],
            Self::ResistVirus => &[Job::Warrior],
        }
    }
    /// Percent families scale a value; the others roll a chance.
    pub fn is_percent(self) -> bool {
        matches!(
            self,
            Self::DefenseBonus
                | Self::AttackBonus
                | Self::MaxHpBoost
                | Self::MaxHpBoostII
                | Self::SubtleBlow
                | Self::ResistVirus
        )
    }
    fn from_key(key: &str) -> Option<Self> {
        Self::EVERY.into_iter().find(|t| t.key() == key)
    }
}

/// What a tier supplies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    Percent(u16),
    Chance(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tier {
    pub trait_: Trait,
    pub job: Job,
    pub level: u8,
    pub rank: u8,
    pub effect: Effect,
}

fn effect_of(token: &str, percent_family: bool) -> Result<Effect, String> {
    if let Some(v) = token.strip_prefix("percent") {
        if !percent_family {
            return Err("Chance family carries a percent value".into());
        }
        let v: u16 = v.parse().map_err(|_| "Invalid job-trait percent")?;
        if !(1..=100).contains(&v) {
            return Err("Job-trait percent out of range".into());
        }
        return Ok(Effect::Percent(v));
    }
    if let Some(v) = token.strip_prefix("chance") {
        if percent_family {
            return Err("Percent family carries a chance value".into());
        }
        let v: u8 = v.parse().map_err(|_| "Invalid job-trait chance")?;
        if !(1..=100).contains(&v) {
            return Err("Job-trait chance out of range".into());
        }
        return Ok(Effect::Chance(v));
    }
    Err("Unknown job-trait effect".into())
}

fn parse_body(text: &str) -> Result<Vec<Tier>, String> {
    let mut lines = text.lines().filter(|l| !l.starts_with('#'));
    if lines.next() != Some("FFXI_JOB_TRAITS 1") {
        return Err("Unknown job-trait header".into());
    }
    let mut tiers: Vec<Tier> = Vec::new();
    for line in lines.filter(|l| !l.is_empty() && !l.starts_with('#')) {
        if line.starts_with("record ") || line.starts_with("policy ") {
            continue;
        }
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.len() != 6 || fields[0] != "tier" {
            return Err("Malformed job-trait row".into());
        }
        let trait_ = Trait::from_key(fields[1]).ok_or("Unknown job-trait family")?;
        let job = match fields[2] {
            "WAR" => Job::Warrior,
            "MNK" => Job::Monk,
            _ => return Err("Job-trait family outside WAR/MNK".into()),
        };
        if !trait_.jobs().contains(&job) {
            return Err("Job-trait family does not belong to that job".into());
        }
        let level: u8 = fields[3].parse().map_err(|_| "Invalid tier level")?;
        if !(1..=75).contains(&level) {
            return Err("Job-trait level outside 1-75".into());
        }
        let rank: u8 = fields[4]
            .strip_prefix("rank")
            .ok_or("Missing tier rank")?
            .parse()
            .map_err(|_| "Invalid tier rank")?;
        let effect = effect_of(fields[5], trait_.is_percent())?;
        if tiers
            .iter()
            .any(|t| t.trait_ == trait_ && t.job == job && (t.rank == rank || t.level == level))
        {
            return Err("Duplicate job-trait tier or level".into());
        }
        tiers.push(Tier {
            trait_,
            job,
            level,
            rank,
            effect,
        });
    }
    // Every (family, job) pair present must carry a contiguous 1..=N ladder.
    for t in Trait::EVERY {
        for job in t.jobs() {
            let mut ranks: Vec<u8> = tiers
                .iter()
                .filter(|x| x.trait_ == t && x.job == *job)
                .map(|x| x.rank)
                .collect();
            if ranks.is_empty() {
                return Err("Job-trait family has no tiers for a job".into());
            }
            ranks.sort_unstable();
            if ranks != (1..=ranks.len() as u8).collect::<Vec<u8>>() {
                return Err("Job-trait rank ladder is not contiguous".into());
            }
        }
    }
    Ok(tiers)
}

/// Validated tier table. Panics only if the embedded source fails validation,
/// matching the other content modules' `expect("validated …")` convention.
pub fn tables() -> &'static [Tier] {
    static TIERS: std::sync::OnceLock<Vec<Tier>> = std::sync::OnceLock::new();
    TIERS.get_or_init(|| {
        let mut tiers = parse_body(SOURCE).expect("validated job traits");
        tiers.extend(post75_tiers(&tiers));
        tiers
    })
}

/// re791: LandSandBoat's trait id for each family (`post75::continue_trait`).
fn retail_id(t: Trait) -> u16 {
    match t {
        Trait::DefenseBonus => 4,
        Trait::AttackBonus => 3,
        Trait::MaxHpBoost => 7,
        Trait::MaxHpBoostII => 135,
        Trait::DoubleAttack => 15,
        Trait::SubtleBlow => 67,
        Trait::Counter => 17,
        Trait::ResistVirus => 54,
    }
}

/// re791: the tiers above 75, derived from the frozen 1-75 ladder and the
/// retail rise (identity unchanged: the source text is not edited).
fn post75_tiers(frozen: &[Tier]) -> Vec<Tier> {
    let mut out = Vec::new();
    for t in Trait::EVERY {
        for job in t.jobs() {
            let Some(last) = frozen
                .iter()
                .filter(|x| x.trait_ == t && x.job == *job)
                .max_by_key(|x| x.rank)
            else {
                continue;
            };
            let base = match last.effect {
                Effect::Percent(v) => u32::from(v),
                Effect::Chance(v) => u32::from(v),
            };
            for (level, rank, value) in
                crate::post75::continue_trait(retail_id(t), *job, last.rank, base, 100)
            {
                out.push(Tier {
                    trait_: t,
                    job: *job,
                    level,
                    rank,
                    effect: match last.effect {
                        Effect::Percent(_) => Effect::Percent(value as u16),
                        Effect::Chance(_) => Effect::Chance(value as u8),
                    },
                });
            }
        }
    }
    out
}

pub fn validate_definition() -> Result<(), String> {
    parse_body(SOURCE).map(|_| ())
}

pub fn identity() -> u64 {
    let mut bytes = b"own-job-traits-v1".to_vec();
    bytes.extend(SOURCE.as_bytes());
    crate::area::fingerprint(&bytes)
}

/// Highest tier of `t` earned for a main job at `main_level` with an optional
/// support pair. The support level is already capped at 37 by
/// `support_job::effective_level`.
pub fn earned_for(
    t: Trait,
    main: Job,
    main_level: u8,
    support: Option<(Job, u8)>,
) -> Option<&'static Tier> {
    tables()
        .iter()
        .filter(|x| {
            x.trait_ == t
                && (x.job == main && x.level <= main_level
                    || support.is_some_and(|(job, level)| x.job == job && x.level <= level))
        })
        .max_by_key(|x| x.rank)
}

fn main_level(c: Career) -> Option<u8> {
    let rules = crate::job_content::rules_for(c).ok()?;
    let main = c.main()?;
    c.progress(main, rules).ok().map(|p| p.level)
}

fn support(c: Career) -> Option<(Job, u8)> {
    let rules = crate::job_content::rules_for(c).ok()?;
    c.support_level_for_selected(rules).ok().flatten()
}

/// Highest tier of `t` earned by this career, from the main job and the capped
/// support job together.
pub fn earned(c: Career, t: Trait) -> Option<&'static Tier> {
    let support = support(c);
    earned_for(t, c.main()?, main_level(c)?, support)
}

/// Percent a percent-family tier supplies, or 0 when the career has none.
pub fn percent(c: Career, t: Trait) -> u16 {
    match earned(c, t).map(|x| x.effect) {
        Some(Effect::Percent(v)) => v,
        _ => 0,
    }
}

/// Chance a chance-family tier supplies, or 0 when the career has none.
pub fn chance(c: Career, t: Trait) -> u8 {
    match earned(c, t).map(|x| x.effect) {
        Some(Effect::Chance(v)) => v,
        _ => 0,
    }
}

/// Combined Max HP percent from both boost families. Max HP Boost II is a
/// separate family in the ledger, so its tier adds to the base family.
pub fn hp_boost_percent(c: Career) -> u16 {
    percent(c, Trait::MaxHpBoost).saturating_add(percent(c, Trait::MaxHpBoostII))
}

/// Percent of an incoming Virus application that ResistVirus refuses. 100 is a
/// full resist, so the producer applies 0 ticks.
pub fn virus_resist_percent(c: Career) -> u16 {
    percent(c, Trait::ResistVirus)
}

/// Ticks a producer would apply to this career after ResistVirus. Always clamped
/// to the authored maximum and never longer than the base duration.
pub fn virus_ticks_for(c: Career) -> u16 {
    reduce(VIRUS_DURATION, virus_resist_percent(c)).min(VIRUS_MAX)
}

/// `base` raised by `percent`. Saturates at `u16::MAX`.
pub fn scale_up(base: u16, percent: u16) -> u16 {
    ((u32::from(base) * u32::from(100 + percent)) / 100).min(u32::from(u16::MAX)) as u16
}

/// `value` reduced by `percent`. Never returns more than `value`.
pub fn reduce(value: u16, percent: u16) -> u16 {
    ((u32::from(value) * u32::from(100u16.saturating_sub(percent.min(100)))) / 100) as u16
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Context {
    enabled: bool,
    /// Player/companion Virus ticks, persisted in the same TRT1 extent so the
    /// status survives Continue without widening any other pack's bytes.
    virus: [u16; ACTORS],
}

/// Actors the trait record covers: the player plus six companions.
pub const ACTORS: usize = 7;
/// Authored offline Virus policy. The content table carries the same numbers in
/// its virus policy line and `virus_policy_matches_the_table` keeps them in step.
pub const VIRUS_CHANCE: u8 = 20;
pub const VIRUS_DURATION: u16 = 1800;
pub const VIRUS_MAX: u16 = VIRUS_DURATION;
/// Player healing is halved while Virus holds. Authored approximation.
pub const VIRUS_HEAL_PENALTY: u16 = 50;

impl Context {
    pub fn enabled(self) -> bool {
        self.enabled
    }
    /// Remaining Virus ticks for an actor, 0 when clear or out of range.
    pub fn virus(self, actor: u8) -> u16 {
        self.virus.get(usize::from(actor)).copied().unwrap_or(0)
    }
    /// Applies Virus ticks, clamped to the authored maximum. A pack that was never
    /// adopted keeps no status and reports 0 so a caller cannot leak state.
    pub fn apply_virus(&mut self, actor: u8, ticks: u16) -> u16 {
        if !self.enabled || usize::from(actor) >= ACTORS {
            return 0;
        }
        let applied = ticks.min(VIRUS_MAX);
        let slot = &mut self.virus[usize::from(actor)];
        *slot = (*slot).max(applied);
        *slot
    }
    pub fn clear_virus(&mut self, actor: u8) {
        if let Some(slot) = self.virus.get_mut(usize::from(actor)) {
            *slot = 0;
        }
    }
    /// Decrements every active Virus once and returns the remaining ticks.
    pub fn tick_virus(&mut self) -> [u16; ACTORS] {
        for v in &mut self.virus {
            *v = v.saturating_sub(1);
        }
        self.virus
    }
    /// Adoption requires the campaign trait pack; it grants no level, item or
    /// trait by itself.
    pub fn adopt(&mut self, c: Career, ready: bool) -> Result<bool, String> {
        validate_definition()?;
        if !ready || !crate::campaign::nation_play(c.campaign()) {
            return Err("Job traits require the complete San d'Oria campaign pack".into());
        }
        let changed = !self.enabled;
        self.enabled = true;
        Ok(changed)
    }
    pub fn validate(self, c: Career, ready: bool) -> Result<(), String> {
        if self.enabled {
            let mut check = Self::default();
            check.adopt(c, ready)?;
        } else if self.virus.iter().any(|v| *v != 0) {
            return Err("Unadopted job traits retain Virus; preserve save".into());
        }
        Ok(())
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        let mut b = [0; RECORD_SIZE];
        if self.enabled {
            b[..4].copy_from_slice(b"TRT1");
            b[4..8].copy_from_slice(&1u32.to_le_bytes());
            b[8..16].copy_from_slice(&identity().to_le_bytes());
            for (i, v) in self.virus.iter().enumerate() {
                b[16 + i * 2..18 + i * 2].copy_from_slice(&v.to_le_bytes());
            }
        }
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        validate_definition()?;
        if b.len() != RECORD_SIZE {
            return Err("Unknown job-trait context extent".into());
        }
        if b.iter().all(|v| *v == 0) {
            return Ok(Self::default());
        }
        if &b[..4] != b"TRT1"
            || b[4..8] != 1u32.to_le_bytes()
            || b[8..16] != identity().to_le_bytes()
            || b[16 + ACTORS * 2..].iter().any(|v| *v != 0)
        {
            return Err("Unknown job-trait revision/padding; preserve save".into());
        }
        let virus = std::array::from_fn(|i| {
            let at = 16 + i * 2;
            u16::from_le_bytes(b[at..at + 2].try_into().unwrap())
        });
        if virus.iter().any(|v| *v > VIRUS_MAX) {
            return Err("Job-trait Virus out of range; preserve save".into());
        }
        Ok(Self {
            enabled: true,
            virus,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn definition_is_strict_and_covers_the_batch() {
        validate_definition().unwrap();
        let t = tables();
        assert_eq!(t.iter().filter(|x| x.level <= 75).count(), 26);
        for trait_ in Trait::EVERY {
            assert!(t.iter().any(|x| x.trait_ == trait_), "{trait_:?} missing");
        }
        assert!(Trait::from_key("nope").is_none());
        let dup = [
            "FFXI_JOB_TRAITS 1",
            "tier defensebonus WAR 10 rank1 percent10",
            "tier defensebonus WAR 11 rank1 percent10",
        ]
        .join("\n");
        assert!(parse_body(&dup).is_err());
        let oob = [
            "FFXI_JOB_TRAITS 1",
            "tier defensebonus WAR 76 rank1 percent10",
        ]
        .join("\n");
        assert!(parse_body(&oob).is_err());
        let mismatch = [
            "FFXI_JOB_TRAITS 1",
            "tier doubleattack WAR 25 rank1 percent10",
        ]
        .join("\n");
        assert!(parse_body(&mismatch).is_err());
        let gap = ["FFXI_JOB_TRAITS 1", "tier counter MNK 10 rank2 chance10"].join("\n");
        assert!(parse_body(&gap).is_err());
        let wrong_job = ["FFXI_JOB_TRAITS 1", "tier counter WAR 10 rank1 chance10"].join("\n");
        assert!(parse_body(&wrong_job).is_err());
    }

    #[test]
    fn tiers_gate_on_main_level_and_the_support_cap() {
        assert!(earned_for(Trait::DefenseBonus, Job::Warrior, 9, None).is_none());
        assert_eq!(
            earned_for(Trait::DefenseBonus, Job::Warrior, 10, None)
                .unwrap()
                .rank,
            1
        );
        assert_eq!(
            earned_for(Trait::DefenseBonus, Job::Warrior, 44, None)
                .unwrap()
                .rank,
            1
        );
        assert_eq!(
            earned_for(Trait::DefenseBonus, Job::Warrior, 45, None)
                .unwrap()
                .rank,
            2
        );
        // A main job above the last threshold never invents a tier.
        assert_eq!(
            earned_for(Trait::DefenseBonus, Job::Warrior, 75, None)
                .unwrap()
                .rank,
            2
        );
        // Support applies only at or below the 37 cap.
        assert_eq!(
            earned_for(Trait::DefenseBonus, Job::Monk, 1, Some((Job::Warrior, 37)))
                .unwrap()
                .rank,
            1
        );
        assert!(earned_for(Trait::DefenseBonus, Job::Monk, 1, Some((Job::Warrior, 9))).is_none());
        // Monk families never leak into a Warrior career and vice versa.
        assert!(earned_for(Trait::SubtleBlow, Job::Warrior, 75, None).is_none());
        assert!(earned_for(Trait::DoubleAttack, Job::Monk, 75, None).is_none());
        // The shared HP family reaches its top tier at 65, and the II family at 75.
        assert_eq!(percent_of(Trait::MaxHpBoost, Job::Monk, 65), 20);
        assert_eq!(percent_of(Trait::MaxHpBoostII, Job::Monk, 75), 10);
        // ResistVirus is a Warrior family; rank 4 at 70 is a full resist.
        assert!(earned_for(Trait::ResistVirus, Job::Monk, 75, None).is_none());
        assert_eq!(percent_of(Trait::ResistVirus, Job::Warrior, 15), 25);
        assert_eq!(percent_of(Trait::ResistVirus, Job::Warrior, 69), 75);
        assert_eq!(percent_of(Trait::ResistVirus, Job::Warrior, 70), 100);
    }

    fn percent_of(t: Trait, job: Job, level: u8) -> u16 {
        match earned_for(t, job, level, None).map(|x| x.effect) {
            Some(Effect::Percent(v)) => v,
            _ => 0,
        }
    }

    #[test]
    fn context_adoption_is_explicit_and_recoverable() {
        let c = Career::start_campaign(Job::Warrior, crate::campaign::Campaign::SanDoria).unwrap();
        let mut ctx = Context::default();
        assert!(ctx.adopt(c, false).is_err());
        assert!(ctx.adopt(c, true).unwrap());
        assert!(!ctx.adopt(c, true).unwrap());
        let bytes = ctx.encode();
        assert_eq!(Context::decode(&bytes).unwrap(), ctx);
        assert_eq!(
            Context::decode(&[0; RECORD_SIZE]).unwrap(),
            Context::default()
        );
        let mut bad = bytes;
        bad[30] = 1;
        assert!(Context::decode(&bad).is_err());
        assert!(Context::decode(&bytes[..32]).is_err());
        // Virus survives the round-trip, ticks down, and rejects out-of-range bytes.
        let mut v = Context::default();
        v.adopt(c, true).unwrap();
        assert_eq!(v.apply_virus(0, VIRUS_MAX), VIRUS_MAX);
        assert_eq!(
            v.apply_virus(0, 10),
            VIRUS_MAX,
            "shorter application cannot reduce"
        );
        let back = Context::decode(&v.encode()).unwrap();
        assert_eq!(back.virus(0), VIRUS_MAX);
        let mut ticked = back;
        assert_eq!(ticked.tick_virus()[0], VIRUS_MAX - 1);
        ticked.clear_virus(0);
        assert_eq!(ticked.virus(0), 0);
        let mut oob = v.encode();
        oob[16..18].copy_from_slice(&(VIRUS_MAX + 1).to_le_bytes());
        assert!(Context::decode(&oob).is_err());
    }

    #[test]
    fn virus_policy_matches_the_table_and_resistance_shortens_application() {
        assert!(SOURCE.contains("chance20"), "table chance drifted");
        assert!(SOURCE.contains("duration1800"), "table duration drifted");
        let campaign = crate::campaign::Campaign::SanDoria;
        let progression = crate::campaign::progression().unwrap();
        let mut warrior = Career::start_campaign_encounters(Job::Warrior, campaign).unwrap();
        let reach = |c: &mut Career, level: u8| {
            let target = progression.threshold(level).unwrap();
            let current = progression
                .threshold(crate::melee_skills::career_level(*c))
                .unwrap();
            c.award(target - current, crate::job_content::rules_for(*c).unwrap())
                .unwrap();
        };
        // Rank 1 at 15 refuses a quarter of the duration.
        reach(&mut warrior, 15);
        assert_eq!(virus_ticks_for(warrior), VIRUS_DURATION * 3 / 4);
        reach(&mut warrior, 35);
        assert_eq!(virus_ticks_for(warrior), VIRUS_DURATION / 2);
        warrior.unlock_first_limit_break().unwrap();
        warrior.unlock_mountains().unwrap();
        warrior.unlock_crests().unwrap();
        warrior.unlock_clouds().unwrap();
        warrior.unlock_stars().unwrap();
        reach(&mut warrior, 70);
        assert_eq!(virus_ticks_for(warrior), 0, "rank 4 is a full resist");
        // A job without the trait takes the full authored duration.
        let monk = Career::start_campaign_encounters(Job::Monk, campaign).unwrap();
        assert_eq!(virus_ticks_for(monk), VIRUS_DURATION);
    }

    #[test]
    fn scaling_helpers_are_monotone_and_bounded() {
        assert_eq!(scale_up(100, 0), 100);
        assert_eq!(scale_up(100, 20), 120);
        assert_eq!(reduce(100, 0), 100);
        assert_eq!(reduce(100, 30), 70);
        assert!(reduce(100, 150) <= 100);
    }
}
