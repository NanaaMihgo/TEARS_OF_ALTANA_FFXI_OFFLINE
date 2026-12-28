//! WAR/WHM/BLM/RDM ordinary support abilities: the client's "support ability"
//! category (job abilities that change a rule while they hold), not the support
//! job. Every magnitude here is an authored offline approximation; the
//! dictionary pages these rows come from record no potency or accuracy number.
//! A row is gated by main-job level, with a support job applying at the
//! campaign's 37 cap. Merit-gated rows and the two-hours are absent.
use crate::jobs::{Career, Job};

pub const SOURCE: &str = include_str!("../content/campaign/job-support-abilities.txt");
/// Independent appended support-ability extent. Never widens any frozen JAB/
/// JAH/JAM/TRT/THF/FAL extent.
pub const RECORD_SIZE: usize = 64;
pub const ABILITIES: usize = 5;

/// Retaliation answers a received melee hit with this percent of the player's
/// ordinary strike value.
pub const RETALIATION_PERCENT: u16 = 50;
/// Afflatus Solace raises healing that resolves on the player by this percent.
pub const SOLACE_HEAL_PERCENT: u16 = 25;
/// Charges the Solace stance can store, one per resolved heal.
pub const SOLACE_CHARGE_MAX: u8 = 3;
/// Damage a single stored Afflatus charge adds to the strike that spends it.
pub const MISERY_PER_CHARGE: u16 = 10;
/// Elemental Seal forces this resistance divisor, so the cast is unresisted.
pub const ELEMENTAL_SEAL_DIVISOR: u8 = 1;
/// Authored offline Cura bonus: one third of the most recent player damage.
pub const CURA_MISERY_DIVISOR: u16 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Ability {
    Retaliation = 1,
    AfflatusSolace = 2,
    AfflatusMisery = 3,
    ElementalSeal = 4,
    Composure = 5,
}

impl Ability {
    pub const EVERY: [Self; 5] = [
        Self::Retaliation,
        Self::AfflatusSolace,
        Self::AfflatusMisery,
        Self::ElementalSeal,
        Self::Composure,
    ];
    pub fn key(self) -> &'static str {
        match self {
            Self::Retaliation => "retaliation",
            Self::AfflatusSolace => "afflatussolace",
            Self::AfflatusMisery => "afflatusmisery",
            Self::ElementalSeal => "elementalseal",
            Self::Composure => "composure",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Retaliation => "Retaliation",
            Self::AfflatusSolace => "Afflatus Solace",
            Self::AfflatusMisery => "Afflatus Misery",
            Self::ElementalSeal => "Elemental Seal",
            Self::Composure => "Composure",
        }
    }
    /// The job whose level earns the row.
    pub fn job(self) -> Job {
        match self {
            Self::Retaliation => Job::Warrior,
            Self::AfflatusSolace | Self::AfflatusMisery => Job::WhiteMage,
            Self::ElementalSeal => Job::BlackMage,
            Self::Composure => Job::RedMage,
        }
    }
    fn index(self) -> usize {
        self as usize - 1
    }
    fn from_key(key: &str) -> Option<Self> {
        Self::EVERY.into_iter().find(|a| a.key() == key)
    }
    pub fn decode(id: u8) -> Result<Self, String> {
        Self::EVERY
            .into_iter()
            .find(|a| *a as u8 == id)
            .ok_or_else(|| "Unknown support ability".into())
    }
}

/// Afflatus Solace and Afflatus Misery are one mutually exclusive stance pair.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stance {
    Solace = 1,
    Misery = 2,
}

impl Stance {
    pub fn ability(self) -> Ability {
        match self {
            Self::Solace => Ability::AfflatusSolace,
            Self::Misery => Ability::AfflatusMisery,
        }
    }
    fn decode(id: u8) -> Option<Self> {
        match id {
            1 => Some(Self::Solace),
            2 => Some(Self::Misery),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry {
    pub ability: Ability,
    pub level: u8,
    pub recast: u16,
    /// Authored effect duration; 0 means the effect holds until it is spent.
    pub duration: u16,
}

fn parse_body(text: &str) -> Result<Vec<Entry>, String> {
    let mut lines = text.lines().filter(|l| !l.starts_with('#'));
    if lines.next() != Some("FFXI_JOB_SUPPORT_ABILITIES 1") {
        return Err("Unknown support ability header".into());
    }
    let mut entries: Vec<Entry> = Vec::new();
    for line in lines.filter(|l| !l.is_empty()) {
        if line.starts_with("record ") || line.starts_with("policy ") {
            continue;
        }
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.len() != 6 || fields[0] != "ability" {
            return Err("Malformed support ability row".into());
        }
        let ability = Ability::from_key(fields[1]).ok_or("Unknown support ability")?;
        let job = match fields[2] {
            "WAR" => Job::Warrior,
            "WHM" => Job::WhiteMage,
            "BLM" => Job::BlackMage,
            "RDM" => Job::RedMage,
            _ => return Err("Support ability outside WAR/WHM/BLM/RDM".into()),
        };
        if ability.job() != job {
            return Err("Support ability row names the wrong job".into());
        }
        let level: u8 = fields[3]
            .parse()
            .map_err(|_| "Invalid support ability level")?;
        if !(1..=75).contains(&level) {
            return Err("Support ability level outside 1-75".into());
        }
        let recast: u16 = fields[4]
            .strip_prefix("recast")
            .ok_or("Missing support ability recast")?
            .parse()
            .map_err(|_| "Invalid support ability recast")?;
        if recast == 0 {
            return Err("Support ability recast must be positive".into());
        }
        let duration: u16 = fields[5]
            .strip_prefix("duration")
            .ok_or("Missing support ability duration")?
            .parse()
            .map_err(|_| "Invalid support ability duration")?;
        if duration > recast {
            return Err("Support ability duration exceeds its recast".into());
        }
        if entries.iter().any(|e| e.ability == ability) {
            return Err("Duplicate support ability row".into());
        }
        entries.push(Entry {
            ability,
            level,
            recast,
            duration,
        });
    }
    if entries.len() != Ability::EVERY.len()
        || Ability::EVERY
            .into_iter()
            .any(|a| !entries.iter().any(|e| e.ability == a))
    {
        return Err("Support ability rows are incomplete".into());
    }
    Ok(entries)
}

/// Validated row table. Panics only if the embedded source fails validation,
/// matching the other content modules' `expect("validated …")` convention.
pub fn tables() -> &'static [Entry] {
    static ROWS: std::sync::OnceLock<Vec<Entry>> = std::sync::OnceLock::new();
    ROWS.get_or_init(|| parse_body(SOURCE).expect("validated support abilities"))
}

pub fn validate_definition() -> Result<(), String> {
    parse_body(SOURCE).map(|_| ())
}

pub fn identity() -> u64 {
    let mut bytes = b"own-support-abilities-v1".to_vec();
    bytes.extend(SOURCE.as_bytes());
    crate::area::fingerprint(&bytes)
}
pub(crate) fn previous_identity() -> u64 {
    const OLD_SOURCE: &str = "# WAR/WHM/BLM/RDM ordinary support abilities for the level 1-75 mainline, plus\n# the mutually exclusive Afflatus Solace/Misery stance pair. Every magnitude here\n# is an authored offline approximation; the dictionary pages these rows come from\n# record no potency or accuracy number for these abilities (see\n# docs/LEVEL75_LEDGER.md). A row is gated by main-job level, with a support job\n# applying at the campaign's 37 cap. Merit-gated abilities and the WHM/BLM/RDM\n# two-hours are absent.\nFFXI_JOB_SUPPORT_ABILITIES 1\nrecord SUP1 revision1 fixed64 WAR-WHM-BLM-RDM-level-gated no-merit no-two-hour\npolicy retaliation-percent50 duration1800 answers-one-received-melee-hit\npolicy solace-heal-percent25 charge-maximum3 one-charge-per-resolved-heal\npolicy misery-per-charge10 spends-every-stored-charge-on-the-next-strike\npolicy elemental-seal-divisor1 spends-itself-on-one-offensive-elemental-cast\npolicy composure-divisor-halves-while-active accuracy-and-duration-follow-the-divisor\npolicy main-level-gate support-applies-at-37-cap stance-pair-mutually-exclusive\npolicy host-ticks pause-freeze travel-retain death-job-change-clear-effects retain-recasts\nability retaliation WAR 60 recast10800 duration1800\nability afflatussolace WHM 40 recast3600 duration1800\nability afflatusmisery WHM 40 recast3600 duration1800\nability elementalseal BLM 15 recast36000 duration0\nability composure RDM 50 recast18000 duration1800\n";
    crate::area::fingerprint(
        &[
            b"own-support-abilities-v1".as_slice(),
            OLD_SOURCE.as_bytes(),
        ]
        .concat(),
    )
}

pub fn entry(a: Ability) -> &'static Entry {
    tables()
        .iter()
        .find(|e| e.ability == a)
        .expect("validated support ability row")
}

/// Level gate: the main job at or above the row's level, or a support job whose
/// effective level reaches it (already capped at 37 for a level-75 main).
pub fn earned(c: Career, a: Ability) -> bool {
    let level = entry(a).level;
    let job = a.job();
    let rules = match crate::job_content::rules_for(c) {
        Ok(r) => r,
        Err(_) => return false,
    };
    let main_ok = c.main() == Some(job) && c.progress(job, rules).is_ok_and(|p| p.level >= level);
    let support_ok = c
        .support_level_for_selected(rules)
        .ok()
        .flatten()
        .is_some_and(|(support, l)| support == job && l >= level);
    main_ok || support_ok
}

/// `base` raised by `percent`. Saturates at `u16::MAX`.
pub fn scale_up(base: u16, percent: u16) -> u16 {
    ((u32::from(base) * u32::from(100 + percent)) / 100).min(u32::from(u16::MAX)) as u16
}

/// Damage one strike gains for `charges` stored Afflatus charges.
pub fn misery_bonus(charges: u8) -> u16 {
    u16::from(charges) * MISERY_PER_CHARGE
}

/// Retaliation's counter value for one received hit: an authored percent of the
/// player's ordinary strike.
pub fn retaliation_counter(base: u16) -> u16 {
    scale_up(base, RETALIATION_PERCENT)
}

/// Applies Retaliation's answer on the existing practice round. Returns the
/// damage the enemy actually lost; a stance that received nothing answers none.
pub fn retaliation_answer(round: &mut crate::practice::Round, received: bool, base: u16) -> u16 {
    if !received || base == 0 || !round.active() {
        return 0;
    }
    round.apply_extra_damage(retaliation_counter(base))
}

/// An enfeebling cast's resistance divisor while Composure holds: the tier
/// halves, so the same roll lands stronger and lasts longer. A full resist (a
/// zero divisor) still refuses the cast.
pub fn composure_divisor(divisor: u16) -> u16 {
    match divisor {
        0 | 1 => divisor,
        d => (d / 2).max(1),
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Context {
    enabled: bool,
    stance: Option<Stance>,
    stance_ticks: u16,
    retaliation: u16,
    composure: u16,
    seal: bool,
    charges: u8,
    recasts: [u16; ABILITIES],
    misery_damage: u16,
}

impl Context {
    pub fn enabled(self) -> bool {
        self.enabled
    }
    pub fn stance(self) -> Option<Stance> {
        self.stance
    }
    pub fn stance_ticks(self) -> u16 {
        self.stance_ticks
    }
    pub fn solace_charges(self) -> u8 {
        self.charges
    }
    pub fn retaliating(self) -> bool {
        self.retaliation > 0
    }
    pub fn composed(self) -> bool {
        self.composure > 0
    }
    pub fn seal_armed(self) -> bool {
        self.seal
    }
    pub fn misery_damage(self) -> u16 {
        self.misery_damage
    }
    pub fn record_misery_damage(&mut self, damage: u16, cap: u16) {
        if self.enabled && self.stance == Some(Stance::Misery) && damage > 0 {
            self.misery_damage = damage.min(cap);
        }
    }
    /// Cura spends Misery's most-recent-damage record; potency is an explicitly
    /// authored offline approximation until the historical level cap formula is audited.
    pub fn cura_potency(&mut self, base: u16) -> u16 {
        if !self.enabled || self.stance != Some(Stance::Misery) {
            return base;
        }
        let damage = std::mem::take(&mut self.misery_damage);
        base.saturating_add(damage / CURA_MISERY_DIVISOR)
    }
    pub fn recast(self, a: Ability) -> u16 {
        self.recasts.get(a.index()).copied().unwrap_or(0)
    }
    /// A merit's cut of a recast that has just begun
    /// (`crate::ability_wait::begin`).
    pub(crate) fn shorten(&mut self, a: Ability, less: u32) {
        crate::ability_wait::begin(&mut self.recasts[a.index()], entry(a).recast.into(), less);
    }
    pub fn start_recast(&mut self, a: Ability) -> bool {
        match self.recasts.get_mut(a.index()) {
            Some(slot) => {
                *slot = entry(a).recast;
                true
            }
            None => false,
        }
    }
    /// Toggles one stance. The other stance of the pair blocks a switch: the
    /// command refuses, so a career never holds both.
    pub fn toggle_stance(&mut self, s: Stance) -> bool {
        if !self.enabled {
            return false;
        }
        if self.stance == Some(s) {
            self.stance = None;
            self.stance_ticks = 0;
            self.misery_damage = 0;
            return true;
        }
        if self.stance.is_some() {
            return false;
        }
        self.stance = Some(s);
        self.stance_ticks = entry(s.ability()).duration;
        self.misery_damage = 0;
        true
    }
    /// Healing that resolves on the player while Solace holds is raised by the
    /// authored percent. Outside the stance the amount is unchanged.
    pub fn solace_heal(self, base: u16, more: u16) -> u16 {
        if self.enabled && self.stance == Some(Stance::Solace) {
            scale_up(base, SOLACE_HEAL_PERCENT + more)
        } else {
            base
        }
    }
    /// Stores one charge for a resolved heal. Returns whether one was stored.
    pub fn store_heal_charge(&mut self) -> bool {
        if !self.enabled || self.stance != Some(Stance::Solace) || self.charges >= SOLACE_CHARGE_MAX
        {
            return false;
        }
        self.charges += 1;
        true
    }
    /// Misery's strike bonus, spending every stored charge. Zero outside the
    /// stance or with nothing stored.
    pub fn spend_misery_charges(&mut self) -> u16 {
        if !self.enabled || self.stance != Some(Stance::Misery) || self.charges == 0 {
            return 0;
        }
        let charges = std::mem::take(&mut self.charges);
        misery_bonus(charges)
    }
    /// Arms Retaliation; it answers every received melee hit until it lapses.
    pub fn arm_retaliation(&mut self) -> bool {
        if !self.enabled {
            return false;
        }
        self.retaliation = entry(Ability::Retaliation).duration;
        true
    }
    /// Toggles Composure, the named enfeebling/casting stance.
    pub fn toggle_composure(&mut self) -> bool {
        if !self.enabled {
            return false;
        }
        self.composure = if self.composure > 0 {
            0
        } else {
            entry(Ability::Composure).duration
        };
        true
    }
    /// Arms Elemental Seal for one offensive cast.
    pub fn arm_seal(&mut self) -> bool {
        if !self.enabled || self.seal {
            return false;
        }
        self.seal = true;
        true
    }
    /// Spends the armed seal, if any. Returns whether it was armed.
    pub fn take_seal(&mut self) -> bool {
        let armed = self.seal;
        self.seal = false;
        armed
    }
    /// The next offensive elemental cast's divisor: Elemental Seal forces the
    /// authored unresisted tier and spends itself; otherwise the saved roll
    /// decides.
    pub fn offensive_divisor(&mut self, rolled: u8) -> u8 {
        if self.take_seal() {
            ELEMENTAL_SEAL_DIVISOR
        } else {
            rolled
        }
    }
    /// An enfeebling cast's resistance divisor while Composure holds.
    pub fn enfeebling_divisor(self, rolled: u16) -> u16 {
        if self.composed() {
            composure_divisor(rolled)
        } else {
            rolled
        }
    }
    /// Adoption requires the campaign pack; it grants no level, item or ability.
    pub fn adopt(&mut self, c: Career, ready: bool) -> Result<bool, String> {
        validate_definition()?;
        if !ready || !crate::campaign::nation_play(c.campaign()) {
            return Err("Support abilities require the complete San d'Oria campaign pack".into());
        }
        let changed = !self.enabled;
        self.enabled = true;
        Ok(changed)
    }
    pub fn validate(self, c: Career, ready: bool) -> Result<(), String> {
        if self.enabled {
            let mut check = Self::default();
            check.adopt(c, ready)?;
            self.validate_timers()?;
        } else if self != Self::default() {
            return Err("Unadopted support abilities retain state; preserve save".into());
        }
        Ok(())
    }
    fn validate_timers(self) -> Result<(), String> {
        if self.stance_ticks > entry(Ability::AfflatusSolace).duration
            || self.retaliation > entry(Ability::Retaliation).duration
            || self.composure > entry(Ability::Composure).duration
            || self.charges > SOLACE_CHARGE_MAX
            || self
                .recasts
                .iter()
                .enumerate()
                .any(|(i, v)| *v > entry(Ability::EVERY[i]).recast)
        {
            return Err("Support ability timer out of range; preserve save".into());
        }
        if self.stance.is_none() && self.stance_ticks > 0 {
            return Err("Support ability stance ticks without a stance; preserve save".into());
        }
        if self.misery_damage > 0 && self.stance != Some(Stance::Misery) {
            return Err("Afflatus Misery damage record lacks its stance; preserve save".into());
        }
        Ok(())
    }
    /// Death and job changes clear the stances and the armed seal; recasts and
    /// stored charges survive, like every other ordinary pack's recasts.
    pub fn reconcile(&mut self, c: Career, alive: bool) {
        if !alive {
            self.stance = None;
            self.stance_ticks = 0;
            self.retaliation = 0;
            self.composure = 0;
            self.seal = false;
            self.misery_damage = 0;
            return;
        }
        if self.stance.is_some_and(|s| !earned(c, s.ability())) {
            self.stance = None;
            self.stance_ticks = 0;
            self.misery_damage = 0;
        }
        if self.retaliating() && !earned(c, Ability::Retaliation) {
            self.retaliation = 0;
        }
        if self.composed() && !earned(c, Ability::Composure) {
            self.composure = 0;
        }
        if self.seal && !earned(c, Ability::ElementalSeal) {
            self.seal = false;
        }
    }
    /// Decrements every timer once.
    pub fn tick(&mut self) {
        self.stance_ticks = self.stance_ticks.saturating_sub(1);
        if self.stance.is_some() && self.stance_ticks == 0 {
            self.stance = None;
            self.misery_damage = 0;
        }
        self.retaliation = self.retaliation.saturating_sub(1);
        self.composure = self.composure.saturating_sub(1);
        for v in &mut self.recasts {
            *v = v.saturating_sub(1);
        }
    }
    /// The session's ability wait: take `extra` more off the recasts of
    /// abilities whose effect is over. The last tick is the clock's own.
    pub fn hasten(&mut self, extra: u32) {
        for n in &mut self.recasts {
            crate::ability_wait::cut(n, extra);
        }
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        let mut b = [0; RECORD_SIZE];
        if self.enabled {
            b[..4].copy_from_slice(b"SUP1");
            b[4..8].copy_from_slice(&1u32.to_le_bytes());
            b[8..16].copy_from_slice(&identity().to_le_bytes());
            b[16] = self.stance.map_or(0, |s| s as u8);
            b[17..19].copy_from_slice(&self.stance_ticks.to_le_bytes());
            b[19..21].copy_from_slice(&self.retaliation.to_le_bytes());
            b[21] = u8::from(self.seal);
            b[22] = self.charges;
            b[24..26].copy_from_slice(&self.composure.to_le_bytes());
            for (i, v) in self.recasts.iter().enumerate() {
                b[26 + i * 2..28 + i * 2].copy_from_slice(&v.to_le_bytes());
            }
            b[36..38].copy_from_slice(&self.misery_damage.to_le_bytes());
        }
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        validate_definition()?;
        if b.len() != RECORD_SIZE {
            return Err("Unknown support ability extent".into());
        }
        if b.iter().all(|v| *v == 0) {
            return Ok(Self::default());
        }
        if &b[..4] != b"SUP1"
            || b[4..8] != 1u32.to_le_bytes()
            || (b[8..16] != identity().to_le_bytes()
                && b[8..16] != previous_identity().to_le_bytes())
            || b[23] != 0
            || (b[8..16] == previous_identity().to_le_bytes() && b[36..].iter().any(|v| *v != 0))
            || (b[8..16] == identity().to_le_bytes() && b[38..].iter().any(|v| *v != 0))
        {
            return Err("Unknown support ability revision/padding; preserve save".into());
        }
        let pair = |at: usize| u16::from_le_bytes([b[at], b[at + 1]]);
        let stance = if b[16] == 0 {
            None
        } else {
            Some(Stance::decode(b[16]).ok_or("Unknown support ability stance")?)
        };
        let ctx = Self {
            enabled: true,
            stance,
            stance_ticks: pair(17),
            retaliation: pair(19),
            composure: pair(24),
            seal: match b[21] {
                0 => false,
                1 => true,
                _ => return Err("Support ability seal byte out of range; preserve save".into()),
            },
            charges: b[22],
            recasts: std::array::from_fn(|i| pair(26 + i * 2)),
            misery_damage: if b[8..16] == identity().to_le_bytes() {
                pair(36)
            } else {
                0
            },
        };
        ctx.validate_timers()?;
        Ok(ctx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn definition_is_strict_and_matches_the_policy() {
        validate_definition().unwrap();
        assert_eq!(tables().len(), ABILITIES);
        for a in Ability::EVERY {
            let e = entry(a);
            assert!(e.level <= 75);
            assert!(e.recast > 0);
        }
        let bad = |body: &str| parse_body(&format!("FFXI_JOB_SUPPORT_ABILITIES 1\n{body}\n"));
        assert!(bad("ability retaliation WAR 60 recast10800 duration1800\n\
             ability retaliation WAR 61 recast10800 duration1800")
        .is_err());
        assert!(bad("ability retaliation WAR 76 recast10800 duration1800").is_err());
        assert!(bad("ability retaliation MNK 60 recast10800 duration1800").is_err());
        assert!(bad("ability composure WHM 50 recast18000 duration1800").is_err());
        assert!(bad("ability unknown WAR 60 recast10800 duration1800").is_err());
        assert!(bad("ability retaliation WAR 60 recast0 duration1800").is_err());
        assert!(bad("ability retaliation WAR 60 recast1800 duration3600").is_err());
        assert!(bad("trait retaliation WAR 60 recast10800 duration1800").is_err());
        assert!(bad("ability elementalseal BLM 15 recast36000").is_err());
        // The source policy carries the same constants the code uses.
        for needle in [
            "retaliation-percent50",
            "solace-heal-percent25",
            "charge-maximum3",
            "misery-per-charge10",
            "elemental-seal-divisor1",
            "composure-divisor-halves-while-active",
        ] {
            assert!(SOURCE.contains(needle), "missing policy {needle}");
        }
    }

    #[test]
    fn gates_follow_main_level_and_the_support_cap() {
        let campaign = crate::campaign::Campaign::SanDoria;
        let progression = crate::campaign::progression().unwrap();
        let reach = |c: &mut Career, level: u8| {
            let target = progression.threshold(level).unwrap();
            let current = progression
                .threshold(crate::melee_skills::career_level(*c))
                .unwrap();
            c.award(target - current, crate::job_content::rules_for(*c).unwrap())
                .unwrap();
        };
        let mut black_mage = Career::start_campaign_encounters(Job::BlackMage, campaign).unwrap();
        assert!(!earned(black_mage, Ability::ElementalSeal));
        reach(&mut black_mage, 15);
        assert!(earned(black_mage, Ability::ElementalSeal));
        // A level-40 White Mage earns both stances; a Red Mage needs 50.
        let mut white_mage = Career::start_campaign_encounters(Job::WhiteMage, campaign).unwrap();
        reach(&mut white_mage, 40);
        assert!(earned(white_mage, Ability::AfflatusSolace));
        assert!(earned(white_mage, Ability::AfflatusMisery));
        assert!(!earned(white_mage, Ability::Composure));
        let mut red_mage = Career::start_campaign_encounters(Job::RedMage, campaign).unwrap();
        reach(&mut red_mage, 40);
        assert!(!earned(red_mage, Ability::Composure));
        red_mage.unlock_first_limit_break().unwrap();
        red_mage.unlock_mountains().unwrap();
        red_mage.unlock_crests().unwrap();
        red_mage.unlock_clouds().unwrap();
        red_mage.unlock_stars().unwrap();
        reach(&mut red_mage, 50);
        assert!(earned(red_mage, Ability::Composure));
        // The support job applies at its 37 cap, so WAR 60 stays main only.
        let warrior = Career::start_campaign_encounters(Job::Warrior, campaign).unwrap();
        assert!(!earned(warrior, Ability::Retaliation));
    }

    #[test]
    fn stance_pair_charges_seal_and_composure_round_trip() {
        let campaign = crate::campaign::Campaign::SanDoria;
        let white_mage = Career::start_campaign_encounters(Job::WhiteMage, campaign).unwrap();
        let mut ctx = Context::default();
        assert!(ctx.adopt(white_mage, true).unwrap());
        assert!(ctx.toggle_stance(Stance::Solace));
        assert_eq!(ctx.stance_ticks(), entry(Ability::AfflatusSolace).duration);
        assert_eq!(ctx.solace_heal(40, 0), scale_up(40, SOLACE_HEAL_PERCENT));
        for _ in 0..SOLACE_CHARGE_MAX {
            assert!(ctx.store_heal_charge());
        }
        assert!(!ctx.store_heal_charge());
        assert_eq!(ctx.solace_charges(), SOLACE_CHARGE_MAX);
        // The pair is exclusive while the other stance holds.
        assert!(!ctx.toggle_stance(Stance::Misery));
        assert!(ctx.toggle_stance(Stance::Solace));
        assert_eq!(ctx.stance(), None);
        assert!(ctx.toggle_stance(Stance::Misery));
        assert_eq!(ctx.solace_heal(40, 0), 40);
        ctx.record_misery_damage(90, 500);
        assert_eq!(ctx.misery_damage(), 90);
        let saved_damage = Context::decode(&ctx.encode()).unwrap();
        assert_eq!(saved_damage.misery_damage(), 90);
        let mut old_record = saved_damage.encode();
        old_record[8..16].copy_from_slice(&previous_identity().to_le_bytes());
        old_record[36..38].fill(0);
        assert_eq!(Context::decode(&old_record).unwrap().misery_damage(), 0);
        assert_eq!(ctx.cura_potency(120), 150);
        assert_eq!(ctx.misery_damage(), 0);
        assert_eq!(ctx.spend_misery_charges(), misery_bonus(SOLACE_CHARGE_MAX));
        assert_eq!(ctx.spend_misery_charges(), 0);
        assert_eq!(ctx.solace_charges(), 0);
        assert!(ctx.arm_retaliation());
        assert!(ctx.retaliating());
        assert!(ctx.arm_seal() && ctx.seal_armed() && !ctx.arm_seal());
        assert_eq!(ctx.offensive_divisor(4), ELEMENTAL_SEAL_DIVISOR);
        assert!(!ctx.seal_armed());
        assert_eq!(ctx.offensive_divisor(4), 4);
        assert!(ctx.toggle_composure() && ctx.composed());
        assert_eq!(ctx.enfeebling_divisor(4), 2);
        assert!(ctx.toggle_composure() && !ctx.composed());
        assert_eq!(ctx.enfeebling_divisor(4), 4);
        let back = Context::decode(&ctx.encode()).unwrap();
        assert_eq!(back, ctx);
        let mut ticked = back;
        ticked.tick();
        assert_eq!(ticked.stance_ticks(), back.stance_ticks() - 1);
        assert_eq!(
            Context::decode(&[0; RECORD_SIZE]).unwrap(),
            Context::default()
        );
        let mut bad = back.encode();
        bad[22] = SOLACE_CHARGE_MAX + 1;
        assert!(Context::decode(&bad).is_err());
        let mut bad = back.encode();
        bad[23] = 1;
        assert!(Context::decode(&bad).is_err());
        // Death clears the effects and keeps the recasts.
        let mut dead = back;
        dead.start_recast(Ability::Retaliation);
        dead.reconcile(white_mage, false);
        assert_eq!(dead.stance(), None);
        assert!(!dead.retaliating() && !dead.composed() && !dead.seal_armed());
        assert_eq!(
            dead.recast(Ability::Retaliation),
            entry(Ability::Retaliation).recast
        );
        // A career that no longer earns a row loses its effect on the next beat.
        let warrior = Career::start_campaign_encounters(Job::Warrior, campaign).unwrap();
        let mut lapsed = back;
        lapsed.reconcile(warrior, true);
        assert_eq!(lapsed.stance(), None);
        assert!(!lapsed.retaliating() && !lapsed.composed());
    }

    #[test]
    fn composure_halves_the_tier_and_retaliation_scales_the_strike() {
        assert_eq!(composure_divisor(8), 4);
        assert_eq!(composure_divisor(4), 2);
        assert_eq!(composure_divisor(2), 1);
        assert_eq!(composure_divisor(1), 1);
        assert_eq!(composure_divisor(0), 0);
        assert_eq!(misery_bonus(0), 0);
        assert!(misery_bonus(3) > misery_bonus(1));
        assert_eq!(retaliation_counter(30), 45);
    }
}
