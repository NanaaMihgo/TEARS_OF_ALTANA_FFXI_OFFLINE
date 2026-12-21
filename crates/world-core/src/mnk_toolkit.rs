//! MNK hand-to-hand closure: the two KickAttacks ranks as a real extra unarmed
//! strike in the melee round, Footwork's slower hand-to-hand stance, and the six
//! MartialArts delay tiers as closed rows over
//! [`crate::campaign_timing::martial_arts_delay_reduction`]. Every magnitude
//! here is an authored offline approximation; the dictionary pages these rows
//! come from record no number. KickAttacks and Footwork are main-job only; a
//! support Monk applies at the campaign's 37 cap, so the delay tiers are the
//! only rows it can earn. The merit-gated rows live in [`crate::merits`]; the
//! two-hours are absent.
use crate::jobs::{Career, Job};

pub const SOURCE: &str = include_str!("../content/campaign/mnk-toolkit.txt");
/// Independent appended hand-to-hand extent. Never widens any frozen JAB/JAH/
/// JAM/TRT/THF/SUP extent.
pub const RECORD_SIZE: usize = 64;

/// Footwork slows one hand-to-hand pair by this authored delay, in 60-Hz ticks
/// (a fifth of the 480-tick base pair).
pub const FOOTWORK_DELAY_TICKS: u16 = 96;
/// Footwork raises the kick chance by this authored percent while it holds.
pub const FOOTWORK_KICK_PERCENT: u16 = 50;

/// The closed trait families this batch closes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Trait {
    KickAttacks = 1,
    MartialArts = 2,
}

impl Trait {
    pub const EVERY: [Self; 2] = [Self::KickAttacks, Self::MartialArts];
    pub fn key(self) -> &'static str {
        match self {
            Self::KickAttacks => "kickattacks",
            Self::MartialArts => "martialarts",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::KickAttacks => "Kick Attacks",
            Self::MartialArts => "Martial Arts",
        }
    }
    /// The row's own job; both families are MNK only.
    pub fn job(self) -> Job {
        Job::Monk
    }
    /// KickAttacks needs the kick subsystem this module adds and stays main-job
    /// only, so it never applies from a support slot.
    pub fn support_applies(self) -> bool {
        matches!(self, Self::MartialArts)
    }
    fn kind(self) -> Kind {
        match self {
            Self::KickAttacks => Kind::Chance,
            Self::MartialArts => Kind::Delay,
        }
    }
    fn from_key(key: &str) -> Option<Self> {
        Self::EVERY.into_iter().find(|t| t.key() == key)
    }
}

/// What a tier supplies. A kick tier states its authored chance; a delay tier
/// states the reduction the hand-to-hand cycle receives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    Chance(u8),
    Delay(u16),
}

impl Effect {
    fn kind(self) -> Kind {
        match self {
            Self::Chance(_) => Kind::Chance,
            Self::Delay(_) => Kind::Delay,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Chance,
    Delay,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tier {
    pub trait_: Trait,
    pub job: Job,
    pub level: u8,
    pub rank: u8,
    pub effect: Effect,
}

/// The one ordinary ability this batch closes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Ability {
    Footwork = 1,
}

impl Ability {
    pub const EVERY: [Self; 1] = [Self::Footwork];
    pub fn key(self) -> &'static str {
        match self {
            Self::Footwork => "footwork",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Footwork => "Footwork",
        }
    }
    /// Footwork is main-job only, so it has no support row.
    pub fn job(self) -> Job {
        Job::Monk
    }
    pub fn decode(id: u8) -> Result<Self, String> {
        Self::EVERY
            .into_iter()
            .find(|a| *a as u8 == id)
            .ok_or_else(|| "Unknown MNK ability".into())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AbilityEntry {
    pub ability: Ability,
    pub job: Job,
    pub level: u8,
    pub recast: u16,
    /// Authored stance duration in ticks.
    pub duration: u16,
}

struct Rows {
    tiers: Vec<Tier>,
    abilities: Vec<AbilityEntry>,
}

fn tier_row(fields: &[&str]) -> Result<Tier, String> {
    let trait_ = Trait::from_key(fields[1]).ok_or("Unknown MNK trait family")?;
    if fields[2] != "MNK" {
        return Err("MNK toolkit row outside MNK".into());
    }
    let level: u8 = fields[3].parse().map_err(|_| "Invalid tier level")?;
    if !(1..=75).contains(&level) {
        return Err("MNK toolkit level outside 1-75".into());
    }
    let rank: u8 = fields[4]
        .strip_prefix("rank")
        .ok_or("Missing tier rank")?
        .parse()
        .map_err(|_| "Invalid tier rank")?;
    if rank == 0 {
        return Err("MNK toolkit rank must be positive".into());
    }
    let effect = if let Some(v) = fields[5].strip_prefix("chance") {
        Effect::Chance(v.parse().map_err(|_| "Invalid kick chance")?)
    } else if let Some(v) = fields[5].strip_prefix("delay") {
        Effect::Delay(v.parse().map_err(|_| "Invalid delay reduction")?)
    } else {
        return Err("Unknown MNK toolkit effect".into());
    };
    if effect.kind() != trait_.kind() {
        return Err("MNK toolkit effect kind does not match its family".into());
    }
    match effect {
        Effect::Chance(v) if v == 0 || v > 100 => {
            return Err("MNK toolkit chance out of range".into())
        }
        Effect::Delay(v) if v == 0 || v > crate::campaign_timing::BASE_HAND_TO_HAND_DELAY => {
            return Err("MNK toolkit delay reduction out of range".into())
        }
        _ => {}
    }
    Ok(Tier {
        trait_,
        job: trait_.job(),
        level,
        rank,
        effect,
    })
}

fn ability_row(fields: &[&str]) -> Result<AbilityEntry, String> {
    let ability = Ability::EVERY
        .into_iter()
        .find(|a| a.key() == fields[1])
        .ok_or("Unknown MNK ability row")?;
    if fields[2] != "MNK" {
        return Err("MNK ability outside MNK".into());
    }
    let level: u8 = fields[3].parse().map_err(|_| "Invalid MNK ability level")?;
    if !(1..=75).contains(&level) {
        return Err("MNK ability level outside 1-75".into());
    }
    let recast: u16 = fields[4]
        .strip_prefix("recast")
        .ok_or("Missing MNK ability recast")?
        .parse()
        .map_err(|_| "Invalid MNK ability recast")?;
    if recast == 0 {
        return Err("MNK ability recast must be positive".into());
    }
    let duration: u16 = fields[5]
        .strip_prefix("duration")
        .ok_or("Missing MNK ability duration")?
        .parse()
        .map_err(|_| "Invalid MNK ability duration")?;
    if duration == 0 || duration > recast {
        return Err("MNK ability duration outside its recast".into());
    }
    Ok(AbilityEntry {
        ability,
        job: ability.job(),
        level,
        recast,
        duration,
    })
}

fn parse_body(text: &str) -> Result<Rows, String> {
    let mut lines = text.lines().filter(|l| !l.starts_with('#'));
    if lines.next() != Some("FFXI_MNK_TOOLKIT 1") {
        return Err("Unknown MNK toolkit header".into());
    }
    let mut rows = Rows {
        tiers: Vec::new(),
        abilities: Vec::new(),
    };
    for line in lines.filter(|l| !l.is_empty()) {
        if line.starts_with("record ") || line.starts_with("policy ") {
            continue;
        }
        let fields: Vec<&str> = line.split_whitespace().collect();
        match (fields.first().copied(), fields.len()) {
            (Some("tier"), 6) => {
                let tier = tier_row(&fields)?;
                if rows.tiers.iter().any(|t| {
                    t.trait_ == tier.trait_ && (t.rank == tier.rank || t.level == tier.level)
                }) {
                    return Err("Duplicate MNK toolkit tier or level".into());
                }
                rows.tiers.push(tier);
            }
            (Some("ability"), 6) => {
                let ability = ability_row(&fields)?;
                if rows.abilities.iter().any(|a| a.ability == ability.ability) {
                    return Err("Duplicate MNK toolkit ability row".into());
                }
                rows.abilities.push(ability);
            }
            _ => return Err("Malformed MNK toolkit row".into()),
        }
    }
    for t in Trait::EVERY {
        let mut ranks: Vec<u8> = rows
            .tiers
            .iter()
            .filter(|x| x.trait_ == t)
            .map(|x| x.rank)
            .collect();
        if ranks.is_empty() {
            return Err("MNK toolkit family has no tiers".into());
        }
        ranks.sort_unstable();
        if ranks != (1..=ranks.len() as u8).collect::<Vec<u8>>() {
            return Err("MNK toolkit rank ladder is not contiguous".into());
        }
    }
    if rows.abilities.len() != Ability::EVERY.len()
        || Ability::EVERY
            .into_iter()
            .any(|a| !rows.abilities.iter().any(|x| x.ability == a))
    {
        return Err("MNK toolkit ability rows are incomplete".into());
    }
    Ok(rows)
}

fn rows() -> &'static Rows {
    static ROWS: std::sync::OnceLock<Rows> = std::sync::OnceLock::new();
    ROWS.get_or_init(|| {
        let mut rows = parse_body(SOURCE).expect("validated MNK toolkit");
        let post75 = post75_tiers(&rows.tiers);
        rows.tiers.extend(post75);
        rows
    })
}

/// Kick Attacks above 75: the authored level-75 chance continued by the
/// retail rise (`post75::continue_trait`; the source text, and so the
/// identity, is unchanged). Martial Arts is not continued: its delay feeds
/// the round cadences the saved-round validators admit.
fn post75_tiers(frozen: &[Tier]) -> Vec<Tier> {
    let Some(last) = frozen
        .iter()
        .filter(|t| t.trait_ == Trait::KickAttacks)
        .max_by_key(|t| t.rank)
    else {
        return Vec::new();
    };
    let Effect::Chance(base) = last.effect else {
        return Vec::new();
    };
    crate::post75::continue_trait(
        crate::post75_traits::id::KICK_ATTACKS,
        last.job,
        last.rank,
        u32::from(base),
        100,
    )
    .into_iter()
    .map(|(level, rank, value)| Tier {
        trait_: Trait::KickAttacks,
        job: last.job,
        level,
        rank,
        effect: Effect::Chance(value as u8),
    })
    .collect()
}

pub fn tiers() -> &'static [Tier] {
    &rows().tiers
}

pub fn ability(a: Ability) -> &'static AbilityEntry {
    rows()
        .abilities
        .iter()
        .find(|e| e.ability == a)
        .expect("validated MNK ability row")
}

pub fn validate_definition() -> Result<(), String> {
    parse_body(SOURCE).map(|_| ())
}

pub fn identity() -> u64 {
    let mut bytes = b"own-mnk-toolkit-v1".to_vec();
    bytes.extend(SOURCE.as_bytes());
    crate::area::fingerprint(&bytes)
}

fn main_level(c: Career) -> Option<u8> {
    let rules = crate::job_content::rules_for(c).ok()?;
    c.progress(c.main()?, rules).ok().map(|p| p.level)
}

fn support(c: Career) -> Option<(Job, u8)> {
    let rules = crate::job_content::rules_for(c).ok()?;
    c.support_level_for_selected(rules).ok().flatten()
}

/// The tier in force for a main job and an already-capped support job.
pub fn earned_for(
    t: Trait,
    main: Job,
    main_level: u8,
    support: Option<(Job, u8)>,
) -> Option<&'static Tier> {
    tiers()
        .iter()
        .filter(|x| {
            x.trait_ == t
                && (x.job == main && x.level <= main_level
                    || t.support_applies()
                        && support.is_some_and(|(job, level)| x.job == job && x.level <= level))
        })
        .max_by_key(|x| x.rank)
}

/// Level gate: the main job at or above the row's level, or a support job whose
/// effective level reaches it (already capped at 37 for a level-75 main).
pub fn earned(c: Career, t: Trait) -> Option<&'static Tier> {
    let main = c.main()?;
    let support = t.support_applies().then(|| support(c)).flatten();
    earned_for(t, main, main_level(c)?, support)
}

/// The KickAttacks chance, 0 when no tier is earned.
pub fn kick_chance(c: Career) -> u8 {
    match earned(c, Trait::KickAttacks).map(|t| t.effect) {
        Some(Effect::Chance(v)) => v,
        _ => 0,
    }
}

/// The kick chance for this career and loadout: zero unless the row is earned
/// and the career's melee round is a hand-to-hand pair.
pub fn kick_chance_for(c: Career, bag: crate::inventory::Bag) -> u8 {
    if crate::campaign_timing::hands(c, bag) == 2 {
        kick_chance(c)
    } else {
        0
    }
}

/// The MartialArts delay reduction the career earned. The campaign timing table
/// is the only source: the closed MHH1 tiers only present the same numbers.
pub fn martial_arts_delay(c: Career) -> u16 {
    crate::campaign_timing::martial_arts_delay_reduction(c)
}

/// Footwork's authored slower hand-to-hand cycle. Only a hand-to-hand pair
/// takes it; every other loadout keeps its own interval.
pub fn footwork_delay(cycle: u16) -> u16 {
    cycle.saturating_add(FOOTWORK_DELAY_TICKS)
}

/// `base` raised by `percent`. Saturates at `u16::MAX`.
pub fn scale_up(base: u16, percent: u16) -> u16 {
    ((u32::from(base) * u32::from(100 + percent)) / 100).min(u32::from(u16::MAX)) as u16
}

/// The Footwork ability is main-job only.
pub fn earned_ability(c: Career, a: Ability) -> bool {
    let entry = ability(a);
    let Ok(rules) = crate::job_content::rules_for(c) else {
        return false;
    };
    c.main() == Some(entry.job)
        && c.progress(entry.job, rules)
            .is_ok_and(|p| p.level >= entry.level)
}

/// KickAttacks' extra strike: its own roll on the round's saved melee stream,
/// resolved through the same extra-strike path Double Attack uses. It only lands
/// while the round holds a hand-to-hand pair, so an armed fighter gains nothing
/// and spends no draw.
pub fn kick_strike(
    round: &mut crate::practice::Round,
    chance: u8,
    strike: u16,
    rng: &mut crate::melee_skills::State,
) -> bool {
    if chance == 0 || strike == 0 || !round.active() || round.hands() != 2 {
        return false;
    }
    if !rng.roll(chance) {
        return false;
    }
    round.apply_extra_damage(strike) > 0
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Context {
    enabled: bool,
    footwork: u16,
    recast: u16,
}

impl Context {
    pub fn enabled(self) -> bool {
        self.enabled
    }
    pub fn footwork_ticks(self) -> u16 {
        self.footwork
    }
    pub fn holding_footwork(self) -> bool {
        self.footwork > 0
    }
    pub fn recast(self) -> u16 {
        self.recast
    }
    /// The cycle the round actually swings with: Footwork's slower hand-to-hand
    /// interval while the stance holds, otherwise the loadout's own delay.
    pub fn slower_cycle(self, cycle: u16, hands: u16) -> u16 {
        if self.enabled && self.holding_footwork() && hands == 2 {
            footwork_delay(cycle)
        } else {
            cycle
        }
    }
    /// The kick chance including Footwork's authored raise while it holds.
    pub fn kick_chance(self, chance: u8) -> u8 {
        if self.enabled && self.holding_footwork() && chance > 0 {
            scale_up(u16::from(chance), FOOTWORK_KICK_PERCENT).min(100) as u8
        } else {
            chance
        }
    }
    /// Adoption requires the campaign pack; it grants no level, item or trait.
    pub fn adopt(&mut self, c: Career, ready: bool) -> Result<bool, String> {
        validate_definition()?;
        if !ready || !crate::campaign::nation_play(c.campaign()) {
            return Err("MNK toolkit requires the complete San d'Oria campaign pack".into());
        }
        let changed = !self.enabled;
        self.enabled = true;
        Ok(changed)
    }
    /// Toggles the Footwork stance while the row is earned.
    pub fn toggle_footwork(&mut self, c: Career) -> bool {
        if !self.enabled || !earned_ability(c, Ability::Footwork) {
            return false;
        }
        self.footwork = if self.footwork > 0 {
            0
        } else {
            ability(Ability::Footwork).duration
        };
        true
    }
    pub fn start_recast(&mut self, a: Ability) -> bool {
        if !self.enabled {
            return false;
        }
        self.recast = ability(a).recast;
        true
    }
    pub fn validate(self, c: Career, ready: bool) -> Result<(), String> {
        if self.enabled {
            let mut check = Self::default();
            check.adopt(c, ready)?;
            self.validate_timers()?;
        } else if self != Self::default() {
            return Err("Unadopted MNK toolkit retains state; preserve save".into());
        }
        Ok(())
    }
    fn validate_timers(self) -> Result<(), String> {
        if self.footwork > ability(Ability::Footwork).duration
            || self.recast > ability(Ability::Footwork).recast
        {
            return Err("MNK toolkit timer out of range; preserve save".into());
        }
        Ok(())
    }
    /// Death and job changes drop the stance; the recast survives, like every
    /// other ordinary pack's recasts.
    pub fn reconcile(&mut self, c: Career, alive: bool) {
        if !alive {
            self.footwork = 0;
            return;
        }
        if self.holding_footwork() && !earned_ability(c, Ability::Footwork) {
            self.footwork = 0;
        }
    }
    /// Decrements every timer once.
    pub fn tick(&mut self) {
        self.footwork = self.footwork.saturating_sub(1);
        self.recast = self.recast.saturating_sub(1);
    }
    /// The session's ability wait: take `extra` more off the recasts of
    /// abilities whose effect is over. The last tick is the clock's own.
    pub fn hasten(&mut self, extra: u32) {
        crate::ability_wait::cut(&mut self.recast, extra);
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        let mut b = [0; RECORD_SIZE];
        if self.enabled {
            b[..4].copy_from_slice(b"MHH1");
            b[4..8].copy_from_slice(&1u32.to_le_bytes());
            b[8..16].copy_from_slice(&identity().to_le_bytes());
            b[16..18].copy_from_slice(&self.footwork.to_le_bytes());
            b[18..20].copy_from_slice(&self.recast.to_le_bytes());
        }
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        validate_definition()?;
        if b.len() != RECORD_SIZE {
            return Err("Unknown MNK toolkit extent".into());
        }
        if b.iter().all(|v| *v == 0) {
            return Ok(Self::default());
        }
        if &b[..4] != b"MHH1"
            || b[4..8] != 1u32.to_le_bytes()
            || b[8..16] != identity().to_le_bytes()
            || b[20..].iter().any(|v| *v != 0)
        {
            return Err("Unknown MNK toolkit revision/padding; preserve save".into());
        }
        let pair = |at: usize| u16::from_le_bytes([b[at], b[at + 1]]);
        let ctx = Self {
            enabled: true,
            footwork: pair(16),
            recast: pair(18),
        };
        ctx.validate_timers()?;
        Ok(ctx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inventory::{Bag, Item};
    use crate::practice::Round;

    /// A campaign career starts on the cap-50 rules, so a level above 50 first
    /// earns the limit-break chain and then the EXP its level needs.
    fn reach(c: &mut Career, level: u8) {
        let progression = crate::campaign::progression().unwrap();
        let target = progression.threshold(level).unwrap();
        let current = progression
            .threshold(crate::melee_skills::career_level(*c))
            .unwrap();
        if level > 50 && crate::job_content::rules_for(*c).unwrap().level_cap() == 50 {
            c.unlock_first_limit_break().unwrap();
            c.unlock_mountains().unwrap();
            c.unlock_crests().unwrap();
            c.unlock_clouds().unwrap();
            c.unlock_stars().unwrap();
        }
        c.award(target - current, crate::job_content::rules_for(*c).unwrap())
            .unwrap();
    }

    fn career(job: Job, level: u8) -> Career {
        let mut c =
            Career::start_campaign_encounters(job, crate::campaign::Campaign::SanDoria).unwrap();
        reach(&mut c, level);
        c
    }

    /// A Warrior main that has unlocked the support slot and carries a Monk far
    /// enough for `level`, then switched back so the Monk is the support job.
    fn warrior_with_monk_support(level: u8) -> Career {
        let context = crate::jobs::ChangeContext {
            at_job_change_location: true,
            alive: true,
            ..Default::default()
        };
        let rules = crate::job_content::rules_for(career(Job::Warrior, 75)).unwrap();
        let mut c = career(Job::Warrior, 75);
        assert!(c.accept_elder_memories().unwrap());
        let mut bag = Bag::default();
        for item in crate::support_job::ITEMS {
            assert!(bag.add(item, 1));
            assert_eq!(c.trade_elder_memories(&mut bag), Some(item));
        }
        assert!(c.observe_support_zone());
        c.change_main(Job::Monk, context, rules).unwrap();
        reach(&mut c, level);
        c.change_main(Job::Warrior, context, rules).unwrap();
        assert!(c.select_support(Some(Job::Monk), context).unwrap());
        assert_eq!(
            c.support_level_for_selected(crate::job_content::rules_for(c).unwrap())
                .unwrap(),
            Some((Job::Monk, level.min(37)))
        );
        c
    }

    /// Levels 76-99: Kick Attacks 30% x14/12 at 76 (75 holds).
    #[test]
    fn kick_attacks_continue_above_seventy_five() {
        let mnk = |l| kick_chance(crate::post75_traits::career_at(Job::Monk, l));
        assert_eq!([mnk(75), mnk(76), mnk(99)], [30, 35, 35]);
        assert_eq!(
            earned_for(Trait::KickAttacks, Job::Monk, 76, None).map(|t| t.rank),
            Some(3)
        );
    }

    #[test]
    fn definition_is_strict_and_matches_the_policy() {
        validate_definition().unwrap();
        // Eight authored rows, plus Kick Attacks III at 76.
        assert_eq!(tiers().iter().filter(|t| t.level <= 75).count(), 8);
        assert_eq!(tiers().len(), 9);
        assert_eq!(Trait::KickAttacks.job(), Job::Monk);
        assert!(!Trait::KickAttacks.support_applies());
        assert!(Trait::MartialArts.support_applies());
        let bad = |body: &str| parse_body(&format!("FFXI_MNK_TOOLKIT 1\n{body}\n"));
        assert!(bad("tier kickattacks MNK 51 rank1 chance20\n\
             tier kickattacks MNK 52 rank1 chance20")
        .is_err());
        assert!(bad("tier kickattacks MNK 51 rank2 chance20").is_err());
        assert!(bad("tier kickattacks MNK 51 rank0 chance20").is_err());
        assert!(bad("tier kickattacks MNK 76 rank1 chance20").is_err());
        assert!(bad("tier kickattacks WAR 51 rank1 chance20").is_err());
        assert!(bad("tier kickattacks MNK 51 rank1 delay20").is_err());
        assert!(bad("tier martialarts MNK 1 rank1 chance20").is_err());
        assert!(bad("tier martialarts MNK 1 rank1 delay0").is_err());
        assert!(bad("tier martialarts MNK 1 rank1 delay600").is_err());
        assert!(bad("tier flurry MNK 1 rank1 delay80").is_err());
        assert!(bad("trait kickattacks MNK 51 rank1 chance20").is_err());
        assert!(bad("ability footwork MNK 65 recast18000 duration0").is_err());
        assert!(bad("ability footwork MNK 65 recast1800 duration3600").is_err());
        assert!(bad("ability footwork MNK 65 recast0 duration1800").is_err());
        assert!(bad("ability footwork WAR 65 recast18000 duration1800").is_err());
        assert!(bad("ability shadowbind MNK 65 recast18000 duration1800").is_err());
        // The source policy carries the same constants the code uses.
        for needle in [
            "footwork-delay-ticks96",
            "footwork-kick-percent50",
            "levels1-16-31-46-61-75",
            "support-applies-at-37-cap",
            "own-saved-roll",
            "hand-to-hand-only",
        ] {
            assert!(SOURCE.contains(needle), "missing policy {needle}");
        }
    }

    #[test]
    fn kick_attacks_add_a_hand_to_hand_strike_and_never_outside_it() {
        let mut rng = crate::melee_skills::State::default();
        let mut round = Round::default();
        assert!(round.attack_with_hands(20, 480, 2));
        let before = round.enemy_hp;
        assert!(kick_strike(&mut round, 100, 20, &mut rng));
        assert!(round.enemy_hp < before);
        // A one-handed round is not hand-to-hand: no hit and no draw spent.
        let mut single = Round::default();
        assert!(single.attack_with_hands(20, 480, 1));
        let before = single.enemy_hp;
        let draws = rng.encode();
        assert!(!kick_strike(&mut single, 100, 20, &mut rng));
        assert_eq!(single.enemy_hp, before);
        assert_eq!(rng.encode(), draws);
        // An unearned tier passes chance 0, which also spends nothing.
        assert!(!kick_strike(&mut round, 0, 20, &mut rng));
        assert_eq!(rng.encode(), draws);
        // Rank II is the higher authored chance; the loadout decides whether the
        // kick exists at all.
        let bag = Bag::default();
        assert_eq!(kick_chance_for(career(Job::Monk, 50), bag), 0);
        assert_eq!(kick_chance_for(career(Job::Monk, 51), bag), 20);
        assert_eq!(kick_chance_for(career(Job::Monk, 71), bag), 30);
        let mut armed = Bag::default();
        assert!(armed.add(Item::OnionStaff, 1));
        let monk = career(Job::Monk, 71);
        assert!(armed.equip(Some(Item::OnionStaff), monk));
        assert_eq!(kick_chance_for(monk, armed), 0);
        // KickAttacks is main only, so a support Monk never earns it.
        assert_eq!(kick_chance(warrior_with_monk_support(71)), 0);
    }

    #[test]
    fn footwork_slows_the_hand_to_hand_cycle_and_raises_the_kick_chance() {
        let monk = career(Job::Monk, 65);
        let mut ctx = Context::default();
        assert!(ctx.adopt(monk, true).unwrap());
        assert!(!ctx.holding_footwork());
        assert_eq!(ctx.slower_cycle(320, 2), 320);
        assert!(ctx.toggle_footwork(monk));
        assert!(ctx.holding_footwork());
        assert_eq!(ctx.footwork_ticks(), ability(Ability::Footwork).duration);
        assert_eq!(ctx.slower_cycle(320, 2), 320 + FOOTWORK_DELAY_TICKS);
        // A weapon round keeps its own interval; Footwork is hand-to-hand only.
        assert_eq!(ctx.slower_cycle(366, 1), 366);
        assert_eq!(
            u16::from(ctx.kick_chance(30)),
            scale_up(30, FOOTWORK_KICK_PERCENT)
        );
        assert_eq!(ctx.kick_chance(0), 0);
        // The stance is a toggle and the cooldown gates the next activation.
        assert!(ctx.toggle_footwork(monk));
        assert!(!ctx.holding_footwork());
        assert!(ctx.start_recast(Ability::Footwork));
        assert_eq!(ctx.recast(), ability(Ability::Footwork).recast);
        let back = Context::decode(&ctx.encode()).unwrap();
        assert_eq!(back, ctx);
        let mut ticked = back;
        ticked.tick();
        assert_eq!(ticked.recast(), back.recast() - 1);
        assert_eq!(
            Context::decode(&[0; RECORD_SIZE]).unwrap(),
            Context::default()
        );
        let mut bad = back.encode();
        bad[16..18].copy_from_slice(&(ability(Ability::Footwork).duration + 1).to_le_bytes());
        assert!(Context::decode(&bad).is_err());
        let mut bad = back.encode();
        bad[20] = 1;
        assert!(Context::decode(&bad).is_err());
        // Death drops the stance and keeps the recast; a career below the row
        // loses it on the next beat.
        let mut held = back;
        assert!(held.toggle_footwork(monk));
        held.reconcile(monk, false);
        assert!(!held.holding_footwork());
        assert_eq!(held.recast(), back.recast());
        let mut held = back;
        assert!(held.toggle_footwork(monk));
        held.reconcile(career(Job::Monk, 64), true);
        assert!(!held.holding_footwork());
        // Footwork is main only and level 65.
        assert!(!earned_ability(career(Job::Monk, 64), Ability::Footwork));
        assert!(earned_ability(career(Job::Monk, 65), Ability::Footwork));
        assert!(!earned_ability(
            warrior_with_monk_support(75),
            Ability::Footwork
        ));
        assert!(!Context::default().toggle_footwork(monk));
    }

    #[test]
    fn martial_arts_rows_match_the_campaign_timing_table_and_follow_main_or_support() {
        // The closed trait rows and the live delay path are two independent
        // sources; they must agree tier for tier.
        let mut levels = Vec::new();
        for tier in tiers().iter().filter(|t| t.trait_ == Trait::MartialArts) {
            let Effect::Delay(reduction) = tier.effect else {
                panic!("MartialArts row is not a delay tier");
            };
            assert_eq!(
                crate::campaign_timing::martial_arts_delay_reduction_at_level(tier.level),
                reduction
            );
            levels.push(tier.level);
        }
        assert_eq!(levels, [1, 16, 31, 46, 61, 75]);
        // Below the next tier the previous reduction still holds, so the trait in
        // force can never exceed the timing table's own answer.
        for level in 1..=75u8 {
            let expected = crate::campaign_timing::martial_arts_delay_reduction_at_level(level);
            assert_eq!(martial_arts_delay(career(Job::Monk, level)), expected);
        }
        // Main level: rank follows the level the career has earned.
        let rank = |c: Career| earned(c, Trait::MartialArts).map(|t| t.rank);
        assert_eq!(rank(career(Job::Monk, 15)), Some(1));
        assert_eq!(rank(career(Job::Monk, 16)), Some(2));
        assert_eq!(rank(career(Job::Monk, 45)), Some(3));
        assert_eq!(rank(career(Job::Monk, 61)), Some(5));
        assert_eq!(rank(career(Job::Monk, 75)), Some(6));
        // Support applies at the 37 cap, so a level-75 Warrior carrying a Monk
        // reaches rank 3 and no further.
        let support = warrior_with_monk_support(75);
        assert_eq!(rank(support), Some(3));
        assert_eq!(martial_arts_delay(support), 120);
        assert_eq!(
            crate::campaign_timing::martial_arts_delay_reduction(support),
            120
        );
        // A non-Monk career earns nothing.
        assert_eq!(rank(career(Job::Warrior, 75)), None);
    }

    #[test]
    fn martial_arts_delay_delegates_to_the_campaign_timing_tiers() {
        // One source: the delay the task's own rows present must be exactly what
        // the campaign table answers at each of the six learned levels.
        for (level, expected) in [
            (1u8, 80u16),
            (16, 100),
            (31, 120),
            (46, 140),
            (61, 160),
            (75, 180),
        ] {
            assert_eq!(
                crate::campaign_timing::martial_arts_delay_reduction_at_level(level),
                expected
            );
            assert_eq!(martial_arts_delay(career(Job::Monk, level)), expected);
            let tier = tiers()
                .iter()
                .find(|t| t.trait_ == Trait::MartialArts && t.level == level)
                .expect("closed MartialArts tier");
            assert_eq!(tier.effect, Effect::Delay(expected));
        }
        // A career with no Monk level, main or support, has no reduction.
        assert_eq!(martial_arts_delay(career(Job::Warrior, 75)), 0);
    }
}
