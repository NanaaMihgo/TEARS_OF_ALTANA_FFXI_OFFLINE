//! WHM/BLM/RDM/THF ordinary job traits plus the Petrify and Gravity statuses
//! their resistance traits need. Every tier is an authored offline
//! approximation, because the dictionary pages these rows come from state no
//! number for these families. A tier is earned at its main-job level; a support
//! job contributes at the campaign's 37 cap. The merit-gated group-2 families live
//! in [`crate::merits`] and are absent here.
use crate::jobs::{Career, Job};

pub const SOURCE: &str = include_str!("../content/campaign/job-traits-extra.txt");
/// Independent appended trait extension. Never widens the frozen TRT1 WAR/MNK
/// trait extent or any JAB/JAH/JAM extent.
pub const EXTRA_RECORD_SIZE: usize = 64;
pub const ACTORS: usize = 7;

/// Authored status and pulse policy. The content table states the same numbers
/// in its policy lines and `policy_matches_the_table` keeps them in step.
pub const PETRIFY_CHANCE: u8 = 15;
pub const PETRIFY_DURATION: u16 = 900;
pub const PETRIFY_MAX: u16 = PETRIFY_DURATION;
pub const GRAVITY_CHANCE: u8 = 20;
pub const GRAVITY_DURATION: u16 = 1800;
pub const GRAVITY_MAX: u16 = GRAVITY_DURATION;
/// AutoRegen emits its tier's HP every second (60 host ticks).
pub const AUTO_REGEN_PERIOD: u16 = 60;
/// ConserveMP halves the cast's MP cost when it procs.
pub const CONSERVE_MP_PERCENT: u16 = 50;
/// Gravity halves movement speed and doubles the melee cycle.
pub const GRAVITY_SLOW_PERCENT: u16 = 50;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum ExtraTrait {
    MagicAtk = 1,
    MagicDefBonus = 2,
    ClearMind = 3,
    AutoRegen = 4,
    ConserveMp = 5,
    ElementalCelerity = 6,
    FastCast = 7,
    EvasionBonus = 8,
    Gilfinder = 9,
    TreasureScavenger = 10,
    TreasureHunterII = 11,
    TripleAttack = 12,
    ResistPetrify = 13,
    ResistGravity = 14,
}

/// What a tier supplies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    Percent(u16),
    Chance(u8),
    Value(u16),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Percent,
    Chance,
    Value,
}

impl ExtraTrait {
    pub const EVERY: [Self; 14] = [
        Self::MagicAtk,
        Self::MagicDefBonus,
        Self::ClearMind,
        Self::AutoRegen,
        Self::ConserveMp,
        Self::ElementalCelerity,
        Self::FastCast,
        Self::EvasionBonus,
        Self::Gilfinder,
        Self::TreasureScavenger,
        Self::TreasureHunterII,
        Self::TripleAttack,
        Self::ResistPetrify,
        Self::ResistGravity,
    ];
    pub fn key(self) -> &'static str {
        match self {
            Self::MagicAtk => "magicatk",
            Self::MagicDefBonus => "magicdef_bonus",
            Self::ClearMind => "clearmind",
            Self::AutoRegen => "autoregen",
            Self::ConserveMp => "conservermp",
            Self::ElementalCelerity => "elementalcelerity",
            Self::FastCast => "fastcast",
            Self::EvasionBonus => "evasionbonus",
            Self::Gilfinder => "gilfinder",
            Self::TreasureScavenger => "treasurescavenger",
            Self::TreasureHunterII => "treasurehunterii",
            Self::TripleAttack => "tripleattack",
            Self::ResistPetrify => "resistpetrify",
            Self::ResistGravity => "resistgravity",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::MagicAtk => "Magic Attack Bonus",
            Self::MagicDefBonus => "Magic Defense Bonus",
            Self::ClearMind => "Clear Mind",
            Self::AutoRegen => "Auto Regen",
            Self::ConserveMp => "Conserve MP",
            Self::ElementalCelerity => "Elemental Celerity",
            Self::FastCast => "Fast Cast",
            Self::EvasionBonus => "Evasion Bonus",
            Self::Gilfinder => "Gilfinder",
            Self::TreasureScavenger => "Treasure Scavenger",
            Self::TreasureHunterII => "Treasure Hunter II",
            Self::TripleAttack => "Triple Attack",
            Self::ResistPetrify => "Resist Petrify",
            Self::ResistGravity => "Resist Gravity",
        }
    }
    /// Jobs this family belongs to. Magic Attack, Magic Defense Bonus and Clear
    /// Mind are shared across two jobs.
    pub fn jobs(self) -> &'static [Job] {
        match self {
            Self::MagicAtk => &[Job::BlackMage, Job::RedMage],
            Self::MagicDefBonus => &[Job::WhiteMage, Job::RedMage],
            Self::ClearMind => &[Job::WhiteMage, Job::BlackMage, Job::RedMage],
            Self::AutoRegen => &[Job::WhiteMage],
            Self::ConserveMp | Self::ElementalCelerity => &[Job::BlackMage],
            Self::FastCast | Self::ResistPetrify => &[Job::RedMage],
            Self::EvasionBonus
            | Self::Gilfinder
            | Self::TreasureScavenger
            | Self::TreasureHunterII
            | Self::TripleAttack
            | Self::ResistGravity => &[Job::Thief],
        }
    }
    pub fn kind(self) -> Kind {
        match self {
            Self::AutoRegen => Kind::Value,
            Self::ConserveMp | Self::TreasureScavenger | Self::TripleAttack => Kind::Chance,
            _ => Kind::Percent,
        }
    }
    fn from_key(key: &str) -> Option<Self> {
        Self::EVERY.into_iter().find(|t| t.key() == key)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tier {
    pub trait_: ExtraTrait,
    pub job: Job,
    pub level: u8,
    pub rank: u8,
    pub effect: Effect,
}

fn effect_of(token: &str, kind: Kind) -> Result<Effect, String> {
    let (effect, matched) = if let Some(v) = token.strip_prefix("percent") {
        (
            Effect::Percent(v.parse().map_err(|_| "Invalid percent")?),
            Kind::Percent,
        )
    } else if let Some(v) = token.strip_prefix("chance") {
        (
            Effect::Chance(v.parse().map_err(|_| "Invalid chance")?),
            Kind::Chance,
        )
    } else if let Some(v) = token.strip_prefix("value") {
        (
            Effect::Value(v.parse().map_err(|_| "Invalid value")?),
            Kind::Value,
        )
    } else {
        return Err("Unknown job-trait-extra effect".into());
    };
    if matched != kind {
        return Err("Job-trait-extra effect kind does not match its family".into());
    }
    match effect {
        Effect::Percent(v) | Effect::Value(v) if v == 0 || v > 999 => {
            return Err("Job-trait-extra value out of range".into())
        }
        Effect::Chance(v) if v == 0 || v > 100 => {
            return Err("Job-trait-extra chance out of range".into())
        }
        _ => {}
    }
    Ok(effect)
}

fn parse_body(text: &str) -> Result<Vec<Tier>, String> {
    let mut lines = text.lines().filter(|l| !l.starts_with('#'));
    if lines.next() != Some("FFXI_JOB_TRAITS_EXTRA 1") {
        return Err("Unknown job-trait-extra header".into());
    }
    let mut tiers: Vec<Tier> = Vec::new();
    for line in lines.filter(|l| !l.is_empty()) {
        if line.starts_with("record ") || line.starts_with("policy ") {
            continue;
        }
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.len() != 6 || fields[0] != "tier" {
            return Err("Malformed job-trait-extra row".into());
        }
        let trait_ = ExtraTrait::from_key(fields[1]).ok_or("Unknown job-trait-extra family")?;
        let job = match fields[2] {
            "WAR" => Job::Warrior,
            "MNK" => Job::Monk,
            "WHM" => Job::WhiteMage,
            "BLM" => Job::BlackMage,
            "RDM" => Job::RedMage,
            "THF" => Job::Thief,
            _ => return Err("Unknown job-trait-extra job".into()),
        };
        if !trait_.jobs().contains(&job) {
            return Err("Job-trait-extra family does not belong to that job".into());
        }
        let level: u8 = fields[3].parse().map_err(|_| "Invalid tier level")?;
        if !(1..=75).contains(&level) {
            return Err("Job-trait-extra level outside 1-75".into());
        }
        let rank: u8 = fields[4]
            .strip_prefix("rank")
            .ok_or("Missing tier rank")?
            .parse()
            .map_err(|_| "Invalid tier rank")?;
        let effect = effect_of(fields[5], trait_.kind())?;
        if tiers
            .iter()
            .any(|t| t.trait_ == trait_ && t.job == job && (t.rank == rank || t.level == level))
        {
            return Err("Duplicate job-trait-extra tier or level".into());
        }
        tiers.push(Tier {
            trait_,
            job,
            level,
            rank,
            effect,
        });
    }
    for t in ExtraTrait::EVERY {
        for job in t.jobs() {
            let mut ranks: Vec<u8> = tiers
                .iter()
                .filter(|x| x.trait_ == t && x.job == *job)
                .map(|x| x.rank)
                .collect();
            if ranks.is_empty() {
                return Err("Job-trait-extra family has no tiers for a job".into());
            }
            ranks.sort_unstable();
            if ranks != (1..=ranks.len() as u8).collect::<Vec<u8>>() {
                return Err("Job-trait-extra rank ladder is not contiguous".into());
            }
        }
    }
    Ok(tiers)
}

pub fn tables() -> &'static [Tier] {
    static TIERS: std::sync::OnceLock<Vec<Tier>> = std::sync::OnceLock::new();
    TIERS.get_or_init(|| {
        let mut tiers = parse_body(SOURCE).expect("validated job traits extra");
        tiers.extend(post75_tiers(&tiers));
        tiers
    })
}

/// re791: LandSandBoat's trait id for each family (`post75::continue_trait`).
fn retail_id(t: ExtraTrait) -> u16 {
    match t {
        ExtraTrait::MagicAtk => 5,
        ExtraTrait::MagicDefBonus => 6,
        ExtraTrait::ClearMind => 24,
        ExtraTrait::AutoRegen => 9,
        ExtraTrait::ConserveMp => 13,
        ExtraTrait::ElementalCelerity => 112,
        ExtraTrait::FastCast => 12,
        ExtraTrait::EvasionBonus => 2,
        ExtraTrait::Gilfinder => 20,
        ExtraTrait::TreasureScavenger => 0,
        ExtraTrait::TreasureHunterII => 65,
        ExtraTrait::TripleAttack => 16,
        ExtraTrait::ResistPetrify => 53,
        ExtraTrait::ResistGravity => 58,
    }
}

/// re791: the tiers above 75 from the frozen ladder and the retail rise.
fn post75_tiers(frozen: &[Tier]) -> Vec<Tier> {
    let mut out = Vec::new();
    for t in ExtraTrait::EVERY {
        for job in t.jobs() {
            let Some(last) = frozen
                .iter()
                .filter(|x| x.trait_ == t && x.job == *job)
                .max_by_key(|x| x.rank)
            else {
                continue;
            };
            let (base, cap) = match last.effect {
                Effect::Percent(v) => (u32::from(v), 100),
                Effect::Chance(v) => (u32::from(v), 100),
                Effect::Value(v) => (u32::from(v), 50),
            };
            for (level, rank, value) in
                crate::post75::continue_trait(retail_id(t), *job, last.rank, base, cap)
            {
                out.push(Tier {
                    trait_: t,
                    job: *job,
                    level,
                    rank,
                    effect: match last.effect {
                        Effect::Percent(_) => Effect::Percent(value as u16),
                        Effect::Chance(_) => Effect::Chance(value as u8),
                        Effect::Value(_) => Effect::Value(value as u16),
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
    let mut bytes = b"own-job-traits-extra-v1".to_vec();
    bytes.extend(SOURCE.as_bytes());
    crate::area::fingerprint(&bytes)
}

pub fn earned_for(
    t: ExtraTrait,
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

pub fn earned(c: Career, t: ExtraTrait) -> Option<&'static Tier> {
    let support = support(c);
    earned_for(t, c.main()?, main_level(c)?, support)
}

pub fn percent(c: Career, t: ExtraTrait) -> u16 {
    match earned(c, t).map(|x| x.effect) {
        Some(Effect::Percent(v)) => v,
        _ => 0,
    }
}

pub fn chance(c: Career, t: ExtraTrait) -> u8 {
    match earned(c, t).map(|x| x.effect) {
        Some(Effect::Chance(v)) => v,
        _ => 0,
    }
}

pub fn value(c: Career, t: ExtraTrait) -> u16 {
    match earned(c, t).map(|x| x.effect) {
        Some(Effect::Value(v)) => v,
        _ => 0,
    }
}

pub fn magic_atk_percent(c: Career) -> u16 {
    percent(c, ExtraTrait::MagicAtk)
}
pub fn magic_def_percent(c: Career) -> u16 {
    percent(c, ExtraTrait::MagicDefBonus)
}
pub fn clear_mind_percent(c: Career) -> u16 {
    percent(c, ExtraTrait::ClearMind)
}
pub fn auto_regen_hp(c: Career) -> u16 {
    value(c, ExtraTrait::AutoRegen)
}
pub fn conserve_mp_chance(c: Career) -> u8 {
    chance(c, ExtraTrait::ConserveMp)
}
pub fn elemental_celerity_percent(c: Career) -> u16 {
    percent(c, ExtraTrait::ElementalCelerity)
}
pub fn fast_cast_percent(c: Career) -> u16 {
    percent(c, ExtraTrait::FastCast)
}
pub fn evasion_bonus_percent(c: Career) -> u16 {
    percent(c, ExtraTrait::EvasionBonus)
}
pub fn gilfinder_percent(c: Career) -> u16 {
    percent(c, ExtraTrait::Gilfinder)
}
pub fn treasure_scavenger_chance(c: Career) -> u8 {
    chance(c, ExtraTrait::TreasureScavenger)
}
pub fn treasure_hunter_percent(c: Career) -> u16 {
    percent(c, ExtraTrait::TreasureHunterII)
}
pub fn triple_attack_chance(c: Career) -> u8 {
    chance(c, ExtraTrait::TripleAttack)
}
pub fn resist_petrify_percent(c: Career) -> u16 {
    percent(c, ExtraTrait::ResistPetrify)
}
pub fn resist_gravity_percent(c: Career) -> u16 {
    percent(c, ExtraTrait::ResistGravity)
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
    petrify: [u16; ACTORS],
    gravity: [u16; ACTORS],
    /// AutoRegen pulse counter for the player (actor 0).
    regen_phase: u16,
}

impl Context {
    pub fn enabled(self) -> bool {
        self.enabled
    }
    pub fn adopt(&mut self, c: Career, ready: bool) -> Result<bool, String> {
        validate_definition()?;
        if !ready || !crate::campaign::nation_play(c.campaign()) {
            return Err("Job traits extra require the complete San d'Oria campaign pack".into());
        }
        let changed = !self.enabled;
        self.enabled = true;
        Ok(changed)
    }
    pub fn validate(self, c: Career, ready: bool) -> Result<(), String> {
        if self.enabled {
            let mut check = Self::default();
            check.adopt(c, ready)?;
        } else if self.petrify.iter().chain(&self.gravity).any(|v| *v != 0) || self.regen_phase != 0
        {
            return Err("Unadopted job traits extra retain state; preserve save".into());
        }
        Ok(())
    }
    pub fn petrify(self, actor: u8) -> u16 {
        self.petrify.get(usize::from(actor)).copied().unwrap_or(0)
    }
    pub fn gravity(self, actor: u8) -> u16 {
        self.gravity.get(usize::from(actor)).copied().unwrap_or(0)
    }
    pub fn petrified(self, actor: u8) -> bool {
        self.petrify(actor) > 0
    }
    pub fn slowed(self, actor: u8) -> bool {
        self.gravity(actor) > 0
    }
    pub fn apply_petrify(&mut self, actor: u8, ticks: u16) -> u16 {
        if !self.enabled || usize::from(actor) >= ACTORS {
            return 0;
        }
        let applied = ticks.min(PETRIFY_MAX);
        let slot = &mut self.petrify[usize::from(actor)];
        *slot = (*slot).max(applied);
        *slot
    }
    pub fn apply_gravity(&mut self, actor: u8, ticks: u16) -> u16 {
        if !self.enabled || usize::from(actor) >= ACTORS {
            return 0;
        }
        let applied = ticks.min(GRAVITY_MAX);
        let slot = &mut self.gravity[usize::from(actor)];
        *slot = (*slot).max(applied);
        *slot
    }
    pub fn clear_petrify(&mut self, actor: u8) {
        if let Some(slot) = self.petrify.get_mut(usize::from(actor)) {
            *slot = 0;
        }
    }
    pub fn clear_gravity(&mut self, actor: u8) {
        if let Some(slot) = self.gravity.get_mut(usize::from(actor)) {
            *slot = 0;
        }
    }
    /// Decrements every status once and returns the player's remaining pair.
    pub fn tick_statuses(&mut self) -> (u16, u16) {
        for v in &mut self.petrify {
            *v = v.saturating_sub(1);
        }
        for v in &mut self.gravity {
            *v = v.saturating_sub(1);
        }
        (self.petrify[0], self.gravity[0])
    }
    /// Advances the AutoRegen pulse. Returns the HP to restore this tick, 0 when
    /// the family is not earned or the pulse has not come round.
    pub fn tick_auto_regen(&mut self, hp: u16) -> u16 {
        if !self.enabled || hp == 0 {
            return 0;
        }
        self.regen_phase += 1;
        if self.regen_phase < AUTO_REGEN_PERIOD {
            return 0;
        }
        self.regen_phase = 0;
        hp
    }
    pub fn encode(self) -> [u8; EXTRA_RECORD_SIZE] {
        let mut b = [0; EXTRA_RECORD_SIZE];
        if self.enabled {
            b[..4].copy_from_slice(b"TRT2");
            b[4..8].copy_from_slice(&1u32.to_le_bytes());
            b[8..16].copy_from_slice(&identity().to_le_bytes());
            for (i, v) in self.petrify.iter().enumerate() {
                b[16 + i * 2..18 + i * 2].copy_from_slice(&v.to_le_bytes());
            }
            for (i, v) in self.gravity.iter().enumerate() {
                b[30 + i * 2..32 + i * 2].copy_from_slice(&v.to_le_bytes());
            }
            b[44..46].copy_from_slice(&self.regen_phase.to_le_bytes());
        }
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        validate_definition()?;
        if b.len() != EXTRA_RECORD_SIZE {
            return Err("Unknown job-trait-extra context extent".into());
        }
        if b.iter().all(|v| *v == 0) {
            return Ok(Self::default());
        }
        if &b[..4] != b"TRT2"
            || b[4..8] != 1u32.to_le_bytes()
            || b[8..16] != identity().to_le_bytes()
            || b[46..].iter().any(|v| *v != 0)
        {
            return Err("Unknown job-trait-extra revision/padding; preserve save".into());
        }
        let pair = |at: usize| u16::from_le_bytes([b[at], b[at + 1]]);
        let petrify = std::array::from_fn(|i| pair(16 + i * 2));
        let gravity = std::array::from_fn(|i| pair(30 + i * 2));
        let regen_phase = pair(44);
        if petrify.iter().any(|v| *v > PETRIFY_MAX)
            || gravity.iter().any(|v| *v > GRAVITY_MAX)
            || regen_phase >= AUTO_REGEN_PERIOD
        {
            return Err("Job-trait-extra status out of range; preserve save".into());
        }
        Ok(Self {
            enabled: true,
            petrify,
            gravity,
            regen_phase,
        })
    }
}

/// Petrify producer: an ordinary enemy action can petrify the player. The caller
/// supplies whether the enemy acted and the authored chance so a test can force
/// the outcome; ResistPetrify shortens the applied duration and a full resist
/// applies none. Returns the ticks applied.
pub fn petrify_ticks_for(c: Career) -> u16 {
    reduce(PETRIFY_DURATION, resist_petrify_percent(c)).min(PETRIFY_MAX)
}
pub fn gravity_ticks_for(c: Career) -> u16 {
    reduce(GRAVITY_DURATION, resist_gravity_percent(c)).min(GRAVITY_MAX)
}

pub fn trait_petrify(
    ctx: &mut Context,
    c: Career,
    enemy_acted: bool,
    chance: u8,
    rng: &mut crate::melee_skills::State,
) -> u16 {
    if !enemy_acted || chance == 0 || !rng.roll(chance) {
        return 0;
    }
    let ticks = petrify_ticks_for(c);
    if ticks == 0 {
        return 0;
    }
    ctx.apply_petrify(0, ticks)
}

pub fn trait_gravity(
    ctx: &mut Context,
    c: Career,
    enemy_acted: bool,
    chance: u8,
    rng: &mut crate::melee_skills::State,
) -> u16 {
    if !enemy_acted || chance == 0 || !rng.roll(chance) {
        return 0;
    }
    let ticks = gravity_ticks_for(c);
    if ticks == 0 {
        return 0;
    }
    ctx.apply_gravity(0, ticks)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn definition_is_strict_and_covers_the_batch() {
        validate_definition().unwrap();
        assert_eq!(tables().iter().filter(|x| x.level <= 75).count(), 48);
        for t in ExtraTrait::EVERY {
            assert!(tables().iter().any(|x| x.trait_ == t), "{t:?} missing");
        }
        let bad = |body: &str| {
            let text = format!("FFXI_JOB_TRAITS_EXTRA 1\n{body}\n");
            parse_body(&text)
        };
        assert!(
            bad("tier magicatk BLM 10 rank1 percent10\ntier magicatk BLM 11 rank1 percent10")
                .is_err()
        );
        assert!(bad("tier magicatk BLM 76 rank1 percent10").is_err());
        assert!(bad("tier magicatk WHM 10 rank1 percent10").is_err());
        assert!(bad("tier tripleattack THF 55 rank1 percent10").is_err());
        assert!(bad("tier counter2 BLM 10 rank1 percent10").is_err());
    }

    #[test]
    fn gates_follow_main_level_and_the_support_cap() {
        assert!(earned_for(ExtraTrait::Gilfinder, Job::Thief, 4, None).is_none());
        assert_eq!(
            earned_for(ExtraTrait::Gilfinder, Job::Thief, 5, None)
                .unwrap()
                .rank,
            1
        );
        assert!(earned_for(ExtraTrait::MagicAtk, Job::WhiteMage, 75, None).is_none());
        assert_eq!(
            earned_for(
                ExtraTrait::MagicAtk,
                Job::WhiteMage,
                1,
                Some((Job::BlackMage, 37))
            )
            .unwrap()
            .rank,
            2
        );
        // Shared families track their own per-job ladder.
        assert_eq!(
            earned_for(ExtraTrait::ClearMind, Job::BlackMage, 75, None)
                .unwrap()
                .rank,
            5
        );
        assert_eq!(
            earned_for(ExtraTrait::ClearMind, Job::WhiteMage, 65, None)
                .unwrap()
                .rank,
            4
        );
    }

    #[test]
    fn policy_matches_the_table_and_resistance_shortens_statuses() {
        assert!(SOURCE.contains("petrify enemy-chance15 duration900"));
        assert!(SOURCE.contains("gravity enemy-chance20 duration1800"));
        assert_eq!(PETRIFY_CHANCE, 15);
        assert_eq!(GRAVITY_CHANCE, 20);
        let campaign = crate::campaign::Campaign::SanDoria;
        let progression = crate::campaign::progression().unwrap();
        let mut rdm = Career::start_campaign_encounters(Job::RedMage, campaign).unwrap();
        let reach = |c: &mut Career, level: u8| {
            let target = progression.threshold(level).unwrap();
            let current = progression
                .threshold(crate::melee_skills::career_level(*c))
                .unwrap();
            c.award(target - current, crate::job_content::rules_for(*c).unwrap())
                .unwrap();
        };
        reach(&mut rdm, 10);
        assert_eq!(petrify_ticks_for(rdm), PETRIFY_DURATION * 3 / 4);
        rdm.unlock_first_limit_break().unwrap();
        rdm.unlock_mountains().unwrap();
        rdm.unlock_crests().unwrap();
        rdm.unlock_clouds().unwrap();
        rdm.unlock_stars().unwrap();
        reach(&mut rdm, 70);
        assert_eq!(petrify_ticks_for(rdm), 0, "rank 4 is a full resist");
        // Gravity is a Thief family; a job without it takes the full duration.
        let blm = Career::start_campaign_encounters(Job::BlackMage, campaign).unwrap();
        assert_eq!(gravity_ticks_for(blm), GRAVITY_DURATION);
    }

    #[test]
    fn context_round_trips_statuses_and_regens() {
        let campaign = crate::campaign::Campaign::SanDoria;
        let c = Career::start_campaign_encounters(Job::RedMage, campaign).unwrap();
        let mut ctx = Context::default();
        assert!(ctx.adopt(c, true).unwrap());
        assert_eq!(ctx.apply_petrify(0, 300), 300);
        assert_eq!(ctx.apply_gravity(0, 600), 600);
        let back = Context::decode(&ctx.encode()).unwrap();
        assert_eq!(back.petrify(0), 300);
        assert_eq!(back.gravity(0), 600);
        assert!(back.petrified(0) && back.slowed(0));
        let mut ticked = back;
        assert_eq!(ticked.tick_statuses(), (299, 599));
        ticked.clear_petrify(0);
        assert_eq!(ticked.petrify(0), 0);
        // AutoRegen pulses once per period and only while enabled and alive.
        let mut regen = back;
        let mut restored = 0;
        for _ in 0..AUTO_REGEN_PERIOD {
            restored += regen.tick_auto_regen(3);
        }
        assert_eq!(restored, 3);
        assert_eq!(regen.tick_auto_regen(0), 0);
        // Out-of-range status bytes are refused.
        let mut bad = back.encode();
        bad[16..18].copy_from_slice(&(PETRIFY_MAX + 1).to_le_bytes());
        assert!(Context::decode(&bad).is_err());
    }
}
