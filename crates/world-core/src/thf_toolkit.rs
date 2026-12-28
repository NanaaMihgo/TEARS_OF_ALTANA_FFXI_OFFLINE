//! THF stealth/positional toolkit. Every magnitude is an authored offline
//! approximation; the dictionary pages these rows come from record no number.
//! Abilities and traits are gated by main-job level, with a support job applying
//! at the campaign's 37 cap. The merit-gated rows (Assassin's Charge, Feint,
//! Aura Steal) live in [`crate::merits`] and are absent here.
use crate::jobs::{Career, Job};
use glam::{Vec2, Vec3};

pub const SOURCE: &str = include_str!("../content/campaign/thf-toolkit.txt");
/// Independent appended toolkit extent. Never widens any frozen JAB/JAH/JAM/TRT/
/// FAL extent.
pub const RECORD_SIZE: usize = 64;
pub const ABILITIES: usize = 5;

/// Authored policy, mirrored by the source's policy lines and pinned by a test.
pub const BEHIND_DOT: f32 = -0.5;
pub const SNEAK_PERCENT: u16 = 100;
pub const TRICK_PERCENT: u16 = 75;
pub const MUG_PERCENT: u16 = 25;
/// re765: the share of Mugs that land, in percent: LandSandBoat's chance
/// (90 + the thief's level − the target's) at level parity. A Mug that
/// fails deals nothing and still spends its recast and the steal window.
pub const MUG_CHANCE_PERCENT: u64 = 90;
/// re765: whether a Mug lands on its share of the steal window's roll (the
/// bits above Steal's one-in-five).
pub fn mug_lands(roll: u64) -> bool {
    (roll >> 32) % 100 < MUG_CHANCE_PERCENT
}
pub const ASSASSIN_PERCENT: u16 = 50;
pub const AMBUSH_ACCURACY: u8 = 25;
pub const FLEE_DURATION: u16 = 1800;
pub const HIDE_DURATION: u16 = 3600;
pub const SNEAK_ARM: u16 = 600;
pub const TRICK_ARM: u16 = 600;
/// Normal radius at which a hostile notices the player.
pub const DETECT_METRES: f32 = 5.;
/// Authored Radar passive: a hostile notices the player 1m later, and while
/// hidden the radius shrinks further.
pub const RADAR_DETECT_METRES: f32 = 4.;
pub const HIDE_DETECT_METRES: f32 = 2.;
pub const HIDDEN_RADAR_DETECT_METRES: f32 = 1.;
pub const FLEE_STRIDE: f32 = 1.5;
/// Authored melee reach for the positional strike, matching the ordinary attack
/// range used by engagement.
pub const POSITION_REACH: f32 = 10.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Thf {
    SneakAttack = 1,
    TrickAttack = 2,
    Mug = 3,
    Hide = 4,
    Flee = 5,
    Assassin = 6,
    Ambush = 7,
    Radar = 8,
}

impl Thf {
    pub const EVERY: [Self; 8] = [
        Self::SneakAttack,
        Self::TrickAttack,
        Self::Mug,
        Self::Hide,
        Self::Flee,
        Self::Assassin,
        Self::Ambush,
        Self::Radar,
    ];
    pub const ABILITY: [Self; 5] = [
        Self::SneakAttack,
        Self::TrickAttack,
        Self::Mug,
        Self::Hide,
        Self::Flee,
    ];
    pub fn key(self) -> &'static str {
        match self {
            Self::SneakAttack => "sneakattack",
            Self::TrickAttack => "trickattack",
            Self::Mug => "mug",
            Self::Hide => "hide",
            Self::Flee => "flee",
            Self::Assassin => "assassin",
            Self::Ambush => "ambush",
            Self::Radar => "radar",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::SneakAttack => "Sneak Attack",
            Self::TrickAttack => "Trick Attack",
            Self::Mug => "Mug",
            Self::Hide => "Hide",
            Self::Flee => "Flee",
            Self::Assassin => "Assassin",
            Self::Ambush => "Ambush",
            Self::Radar => "Radar",
        }
    }
    pub fn is_ability(self) -> bool {
        Self::ABILITY.contains(&self)
    }
    pub fn ability_index(self) -> Option<usize> {
        Self::ABILITY.iter().position(|t| *t == self)
    }
    fn from_key(key: &str) -> Option<Self> {
        Self::EVERY.into_iter().find(|t| t.key() == key)
    }
    pub fn decode(id: u8) -> Result<Self, String> {
        Self::EVERY
            .into_iter()
            .find(|t| *t as u8 == id)
            .ok_or_else(|| "Unknown THF toolkit row".into())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry {
    pub thf: Thf,
    pub level: u8,
    pub recast: u16,
}

fn parse_body(text: &str) -> Result<Vec<Entry>, String> {
    let mut lines = text.lines().filter(|l| !l.starts_with('#'));
    if lines.next() != Some("FFXI_THF_TOOLKIT 1") {
        return Err("Unknown THF toolkit header".into());
    }
    let mut entries: Vec<Entry> = Vec::new();
    for line in lines.filter(|l| !l.is_empty()) {
        if line.starts_with("record ") || line.starts_with("policy ") {
            continue;
        }
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.len() < 4 || fields[0] != "entry" {
            return Err("Malformed THF toolkit row".into());
        }
        let thf = Thf::from_key(fields[1]).ok_or("Unknown THF toolkit row")?;
        let ability = match fields[2] {
            "ability" => true,
            "trait" => false,
            _ => return Err("Unknown THF toolkit kind".into()),
        };
        if ability != thf.is_ability() {
            return Err("THF toolkit kind does not match its row".into());
        }
        let level: u8 = fields[3].parse().map_err(|_| "Invalid THF level")?;
        if !(1..=75).contains(&level) {
            return Err("THF toolkit level outside 1-75".into());
        }
        let recast = if ability {
            let token = fields.get(4).ok_or("Ability needs a recast")?;
            let v: u16 = token
                .strip_prefix("recast")
                .ok_or("Missing THF recast")?
                .parse()
                .map_err(|_| "Invalid THF recast")?;
            if v == 0 || fields.len() != 5 {
                return Err("Invalid THF recast row".into());
            }
            v
        } else {
            if fields.len() != 4 {
                return Err("Trait must not carry a recast".into());
            }
            0
        };
        if entries.iter().any(|e| e.thf == thf) {
            return Err("Duplicate THF toolkit row".into());
        }
        entries.push(Entry { thf, level, recast });
    }
    if entries.len() != Thf::EVERY.len()
        || Thf::EVERY
            .into_iter()
            .any(|t| !entries.iter().any(|e| e.thf == t))
    {
        return Err("THF toolkit rows are incomplete".into());
    }
    Ok(entries)
}

pub fn tables() -> &'static [Entry] {
    static ROWS: std::sync::OnceLock<Vec<Entry>> = std::sync::OnceLock::new();
    ROWS.get_or_init(|| parse_body(SOURCE).expect("validated THF toolkit"))
}

pub fn validate_definition() -> Result<(), String> {
    parse_body(SOURCE).map(|_| ())
}

pub fn identity() -> u64 {
    let mut bytes = b"own-thf-toolkit-v1".to_vec();
    bytes.extend(SOURCE.as_bytes());
    crate::area::fingerprint(&bytes)
}

pub fn entry(t: Thf) -> &'static Entry {
    tables()
        .iter()
        .find(|e| e.thf == t)
        .expect("validated THF toolkit row")
}

/// Level gate: the main job at or above the row's level, or a support job whose
/// effective level reaches it (already capped at 37 for a level-75 main).
pub fn earned(c: Career, t: Thf) -> bool {
    let level = entry(t).level;
    let main = c.main();
    let rules = match crate::job_content::rules_for(c) {
        Ok(r) => r,
        Err(_) => return false,
    };
    let main_ok = main == Some(Job::Thief)
        && main
            .and_then(|job| c.progress(job, rules).ok())
            .is_some_and(|p| p.level >= level);
    let support_ok = c
        .support_level_for_selected(rules)
        .ok()
        .flatten()
        .is_some_and(|(job, l)| job == Job::Thief && l >= level);
    main_ok || support_ok
}

pub fn scale_up(base: u16, percent: u16) -> u16 {
    ((u32::from(base) * u32::from(100 + percent)) / 100).min(u32::from(u16::MAX)) as u16
}

pub fn reduce(value: u16, percent: u16) -> u16 {
    ((u32::from(value) * u32::from(100u16.saturating_sub(percent.min(100)))) / 100) as u16
}

/// True when `player` is inside the enemy's rear arc: the vector from the enemy
/// to the player points opposite the enemy's facing by more than the authored
/// threshold. The frontal counterpart is `physical::defense_facing`.
pub fn behind(enemy: Vec3, heading: f32, player: Vec3) -> bool {
    let delta = Vec2::new(player.x, player.z) - Vec2::new(enemy.x, enemy.z);
    if delta.length_squared() <= 1e-6 {
        return false;
    }
    let forward = Vec2::new(heading.sin(), heading.cos());
    forward.dot(delta.normalize()) < BEHIND_DOT
}

/// The positional pair must also be within the ordinary engagement reach.
pub fn within_reach(enemy: Vec3, player: Vec3) -> bool {
    Vec2::new(enemy.x, enemy.z).distance_squared(Vec2::new(player.x, player.z))
        <= POSITION_REACH * POSITION_REACH
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Context {
    enabled: bool,
    sneak_armed: u16,
    trick_armed: u16,
    hidden: u16,
    flee: u16,
    recasts: [u16; ABILITIES],
}

impl Context {
    pub fn enabled(self) -> bool {
        self.enabled
    }
    pub fn adopt(&mut self, c: Career, ready: bool) -> Result<bool, String> {
        validate_definition()?;
        if !ready || !crate::campaign::nation_play(c.campaign()) {
            return Err("THF toolkit requires the complete San d'Oria campaign pack".into());
        }
        let changed = !self.enabled;
        self.enabled = true;
        Ok(changed)
    }
    pub fn validate(self, c: Career, ready: bool) -> Result<(), String> {
        if self.enabled {
            let mut check = Self::default();
            check.adopt(c, ready)?;
            if self.sneak_armed > SNEAK_ARM
                || self.trick_armed > TRICK_ARM
                || self.hidden > HIDE_DURATION
                || self.flee > FLEE_DURATION
                || self.recasts.iter().any(|v| *v > 18000)
            {
                return Err("THF toolkit timer out of range; preserve save".into());
            }
        } else if self != Self::default() {
            return Err("Unadopted THF toolkit retains state; preserve save".into());
        }
        Ok(())
    }
    pub fn sneak_armed(self) -> bool {
        self.sneak_armed > 0
    }
    pub fn trick_armed(self) -> bool {
        self.trick_armed > 0
    }
    pub fn hidden(self) -> bool {
        self.hidden > 0
    }
    pub fn hidden_ticks(self) -> u16 {
        self.hidden
    }
    /// Ticks left of Sneak Attack, Trick Attack and Flee.
    pub fn windows(self) -> [u16; 3] {
        [self.sneak_armed, self.trick_armed, self.flee]
    }
    pub fn fleeing(self) -> bool {
        self.flee > 0
    }
    pub fn arm_sneak(&mut self) -> bool {
        if !self.enabled || self.sneak_armed() {
            return false;
        }
        self.sneak_armed = SNEAK_ARM;
        true
    }
    pub fn arm_trick(&mut self) -> bool {
        if !self.enabled || self.trick_armed() {
            return false;
        }
        self.trick_armed = TRICK_ARM;
        true
    }
    /// Consumes the armed Sneak Attack; returns whether it was armed.
    pub fn take_sneak(&mut self) -> bool {
        let armed = self.sneak_armed();
        self.sneak_armed = 0;
        armed
    }
    pub fn take_trick(&mut self) -> bool {
        let armed = self.trick_armed();
        self.trick_armed = 0;
        armed
    }
    pub fn set_hidden(&mut self) -> bool {
        if !self.enabled || self.hidden() {
            return false;
        }
        self.hidden = HIDE_DURATION;
        true
    }
    /// Acting breaks the hidden state. Returns whether it was hidden.
    pub fn break_hide(&mut self) -> bool {
        let was = self.hidden();
        self.hidden = 0;
        was
    }
    pub fn set_flee(&mut self) -> bool {
        if !self.enabled || self.fleeing() {
            return false;
        }
        self.flee = FLEE_DURATION;
        true
    }
    pub fn recast(self, t: Thf) -> u16 {
        t.ability_index()
            .and_then(|i| self.recasts.get(i).copied())
            .unwrap_or(0)
    }
    /// A merit's cut of a recast that has just begun
    /// (`crate::ability_wait::begin`).
    pub(crate) fn shorten(&mut self, t: Thf, less: u32) {
        if let Some(i) = t.ability_index() {
            crate::ability_wait::begin(&mut self.recasts[i], entry(t).recast.into(), less);
        }
    }
    pub fn start_recast(&mut self, t: Thf) -> bool {
        if let Some(i) = t.ability_index() {
            self.recasts[i] = entry(t).recast;
            true
        } else {
            false
        }
    }
    /// Decrements every timer once.
    pub fn tick(&mut self) {
        self.sneak_armed = self.sneak_armed.saturating_sub(1);
        self.trick_armed = self.trick_armed.saturating_sub(1);
        self.hidden = self.hidden.saturating_sub(1);
        self.flee = self.flee.saturating_sub(1);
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
            b[..4].copy_from_slice(b"THF1");
            b[4..8].copy_from_slice(&1u32.to_le_bytes());
            b[8..16].copy_from_slice(&identity().to_le_bytes());
            b[16..18].copy_from_slice(&self.sneak_armed.to_le_bytes());
            b[18..20].copy_from_slice(&self.trick_armed.to_le_bytes());
            b[20..22].copy_from_slice(&self.hidden.to_le_bytes());
            b[22..24].copy_from_slice(&self.flee.to_le_bytes());
            for (i, v) in self.recasts.iter().enumerate() {
                b[24 + i * 2..26 + i * 2].copy_from_slice(&v.to_le_bytes());
            }
        }
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        validate_definition()?;
        if b.len() != RECORD_SIZE {
            return Err("Unknown THF toolkit extent".into());
        }
        if b.iter().all(|v| *v == 0) {
            return Ok(Self::default());
        }
        if &b[..4] != b"THF1"
            || b[4..8] != 1u32.to_le_bytes()
            || b[8..16] != identity().to_le_bytes()
            || b[24 + ABILITIES * 2..].iter().any(|v| *v != 0)
        {
            return Err("Unknown THF toolkit revision/padding; preserve save".into());
        }
        let pair = |at: usize| u16::from_le_bytes([b[at], b[at + 1]]);
        let ctx = Self {
            enabled: true,
            sneak_armed: pair(16),
            trick_armed: pair(18),
            hidden: pair(20),
            flee: pair(22),
            recasts: std::array::from_fn(|i| pair(24 + i * 2)),
        };
        ctx.validate_without_career()?;
        Ok(ctx)
    }
    fn validate_without_career(self) -> Result<(), String> {
        if self.sneak_armed > SNEAK_ARM
            || self.trick_armed > TRICK_ARM
            || self.hidden > HIDE_DURATION
            || self.flee > FLEE_DURATION
            || self.recasts.iter().any(|v| *v > 18000)
        {
            return Err("THF toolkit timer out of range; preserve save".into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn definition_is_strict_and_matches_the_policy() {
        validate_definition().unwrap();
        assert_eq!(tables().len(), 8);
        for t in Thf::EVERY {
            let e = entry(t);
            assert!(e.level <= 75);
            assert_eq!(e.recast > 0, t.is_ability());
        }
        let bad = |body: &str| parse_body(&format!("FFXI_THF_TOOLKIT 1\n{body}\n"));
        assert!(bad(
            "entry sneakattack ability 15 recast3600\nentry sneakattack ability 16 recast3600"
        )
        .is_err());
        assert!(bad("entry sneakattack ability 76 recast3600").is_err());
        assert!(bad("entry sneakattack trait 15").is_err());
        assert!(bad("entry assassin ability 60 recast3600").is_err());
        assert!(bad("entry unknown ability 15 recast3600").is_err());
        // The source policy carries the same constants the code uses.
        for needle in [
            "sneak-percent100",
            "trick-percent75",
            "mug-percent25",
            "assassin-percent50",
            "ambush-accuracy25",
            "flee-duration1800",
            "hide-duration3600",
            "hide-detect-metres2",
            "detect-metres5",
            "radar-detect-metres4",
            "hidden-radar-detect-metres1",
        ] {
            assert!(SOURCE.contains(needle), "missing policy {needle}");
        }
    }

    #[test]
    fn gates_follow_main_level_and_the_support_cap() {
        let campaign = crate::campaign::Campaign::SanDoria;
        let progression = crate::campaign::progression().unwrap();
        let mut thief = Career::start_campaign_encounters(Job::Thief, campaign).unwrap();
        let reach = |c: &mut Career, level: u8| {
            let target = progression.threshold(level).unwrap();
            let current = progression
                .threshold(crate::melee_skills::career_level(*c))
                .unwrap();
            c.award(target - current, crate::job_content::rules_for(*c).unwrap())
                .unwrap();
        };
        assert!(!earned(thief, Thf::SneakAttack));
        reach(&mut thief, 15);
        assert!(earned(thief, Thf::SneakAttack));
        assert!(!earned(thief, Thf::Hide));
        thief.unlock_first_limit_break().unwrap();
        thief.unlock_mountains().unwrap();
        thief.unlock_crests().unwrap();
        thief.unlock_clouds().unwrap();
        thief.unlock_stars().unwrap();
        reach(&mut thief, 75);
        assert!(earned(thief, Thf::Hide) && earned(thief, Thf::Ambush));
        // A non-Thief main never earns a THF row without the support job.
        let warrior = Career::start_campaign_encounters(Job::Warrior, campaign).unwrap();
        assert!(!earned(warrior, Thf::Radar) || warrior.main() == Some(Job::Thief));
    }

    #[test]
    fn behind_is_the_rear_arc_and_requires_a_live_pose() {
        let enemy = Vec3::new(0., 0., 0.);
        let heading = 0.; // faces +Z
        assert!(behind(enemy, heading, Vec3::new(0., 0., -1.)));
        assert!(!behind(enemy, heading, Vec3::new(0., 0., 1.)));
        assert!(!behind(enemy, heading, Vec3::new(1., 0., 0.)));
        // 45 degrees behind still counts; 45 degrees in front does not.
        assert!(behind(enemy, heading, Vec3::new(0.7, 0., -0.7)));
        assert!(!behind(enemy, heading, Vec3::new(0.7, 0., 0.7)));
        assert!(!behind(enemy, heading, enemy));
        assert!(!within_reach(enemy, Vec3::new(0., 0., -20.)));
        assert!(within_reach(enemy, Vec3::new(0., 0., -9.)));
    }

    #[test]
    fn context_arms_takes_hides_ticks_and_round_trips() {
        let campaign = crate::campaign::Campaign::SanDoria;
        let c = Career::start_campaign_encounters(Job::Thief, campaign).unwrap();
        let mut ctx = Context::default();
        assert!(ctx.adopt(c, true).unwrap());
        assert!(ctx.arm_sneak() && !ctx.arm_sneak());
        assert!(ctx.arm_trick());
        assert!(ctx.take_sneak() && !ctx.take_sneak());
        assert!(ctx.take_trick());
        assert!(ctx.set_hidden() && !ctx.set_hidden());
        assert!(ctx.break_hide() && !ctx.break_hide());
        assert!(ctx.set_flee() && !ctx.set_flee());
        assert!(ctx.start_recast(Thf::Mug));
        assert_eq!(ctx.recast(Thf::Mug), entry(Thf::Mug).recast);
        ctx.tick();
        assert_eq!(ctx.recast(Thf::Mug), entry(Thf::Mug).recast - 1);
        let back = Context::decode(&ctx.encode()).unwrap();
        assert_eq!(back, ctx);
        assert_eq!(
            Context::decode(&[0; RECORD_SIZE]).unwrap(),
            Context::default()
        );
        let mut bad = ctx.encode();
        bad[34] ^= 0x40;
        assert!(Context::decode(&bad).is_err());
        let mut out = ctx.encode();
        out[16..18].copy_from_slice(&(SNEAK_ARM + 1).to_le_bytes());
        assert!(Context::decode(&out).is_err());
    }
}
