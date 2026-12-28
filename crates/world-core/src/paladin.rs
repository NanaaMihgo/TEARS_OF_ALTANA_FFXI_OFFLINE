//! Paladin's authored offline toolkit, separate from frozen six-job records.
//!
//! The authority owns target/range/lifecycle checks and applies the returned
//! impact exactly once. This state owns paid timers, defensive effects and the
//! Auto Refresh pulse. The authority gates both Invincible and the six original
//! specials against both paid timers, so changing jobs cannot bypass payment.
use crate::jobs::{Career, Job};
use crate::post75_traits::{self, id};

pub const SOURCE: &str = include_str!("../content/campaign/paladin.txt");
pub const RECORD_SIZE: usize = 96;
pub const SPECIAL_RECAST: u32 = 7200 * 60;
/// Reprisal's retail spell id.
pub const REPRISAL_SPELL: u16 = 97;
pub const REPRISAL_MP: u16 = 24;
pub const REPRISAL_CAST: u16 = 60;
pub const REPRISAL_DURATION: u16 = 3600;
pub const REPRISAL_RECAST: u32 = 10800;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Ability {
    HolyCircle = 1,
    ShieldBash = 2,
    Sentinel = 3,
    Cover = 4,
    Rampart = 5,
    Invincible = 6,
    Fealty = 7,
    Chivalry = 8,
}

impl Ability {
    pub const EVERY: [Self; 8] = [
        Self::HolyCircle,
        Self::ShieldBash,
        Self::Sentinel,
        Self::Cover,
        Self::Rampart,
        Self::Invincible,
        Self::Fealty,
        Self::Chivalry,
    ];
    pub fn decode(id: u8) -> Result<Self, String> {
        Self::EVERY
            .into_iter()
            .find(|a| *a as u8 == id)
            .ok_or_else(|| "Unknown Paladin ability; preserve save".into())
    }
    pub fn definition(self) -> &'static Definition {
        &DEFINITIONS[self as usize - 1]
    }
    pub fn label(self) -> &'static str {
        self.definition().label
    }
    pub fn menu_id(self) -> u8 {
        215 + self as u8
    }
    fn index(self) -> usize {
        self as usize - 1
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Definition {
    pub ability: Ability,
    pub label: &'static str,
    pub level: u8,
    pub duration: u16,
    pub recast: u32,
}

const fn definition(
    ability: Ability,
    label: &'static str,
    level: u8,
    duration: u16,
    recast: u32,
) -> Definition {
    Definition {
        ability,
        label,
        level,
        duration: duration * 60,
        recast: recast * 60,
    }
}

pub const DEFINITIONS: [Definition; 8] = [
    definition(Ability::HolyCircle, "Holy Circle", 5, 180, 600),
    definition(Ability::ShieldBash, "Shield Bash", 15, 0, 300),
    definition(Ability::Sentinel, "Sentinel", 30, 30, 300),
    definition(Ability::Cover, "Cover", 35, 15, 300),
    definition(Ability::Rampart, "Rampart", 62, 30, 300),
    definition(Ability::Invincible, "Invincible", 1, 30, 7200),
    definition(Ability::Fealty, "Fealty", 75, 60, 600),
    definition(Ability::Chivalry, "Chivalry", 75, 0, 600),
];

/// re788: the trait lines as they read before re788 (the PLD1 record binds
/// this identity; see `retail_traits::frozen_source`).
const RE788_FROZEN: [(&str, &str); 2] = [
    (
        "trait resistsleep 20 40 60 75 percent20-per-tier",
        "trait resistsleep 5 25 50 75 percent20-per-tier",
    ),
    (
        "trait shieldmastery 25 50 75 tp10-per-tier",
        "trait shieldmastery 25 50 70 tp10-per-tier",
    ),
];
pub fn identity() -> u64 {
    crate::area::fingerprint(&crate::retail_traits::frozen_source(SOURCE, &RE788_FROZEN))
}

pub fn validate_definition() -> Result<(), String> {
    let mut lines = SOURCE
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'));
    if lines.next() != Some("FFXI_PALADIN 1")
        || lines.next() != Some("record PLD1 revision1 fixed96 player-state no-frozen-identities")
    {
        return Err("Unknown Paladin definition".into());
    }
    for d in DEFINITIONS {
        let expected = format!(
            "ability {} {} {} {} {}",
            d.ability as u8,
            d.label.replace(' ', "_"),
            d.level,
            d.duration / 60,
            d.recast / 60
        );
        if lines.next() != Some(expected.as_str()) {
            return Err("Paladin ability identity or timing mismatch".into());
        }
    }
    if !lines.eq([
        "policy main-or-earned-support except-invincible-and-merits-main-only",
        "policy paid-start host60 pause-freeze travel-retain death-job-change-clear-effects retain-recasts",
        "policy shieldbash-needs-shield-enemy damage20-plus-level stun120 cover-needs-living-ally",
        "policy sentinel-half-physical rampart-magic80percent defense110percent invincible-physical-zero",
        "policy holycircle-undead-physical115percent fealty-status-resistance100percent",
        "policy chivalry-spends-all-current-tp restores-tenth-tp-capped-missing-mp no-free-empty-use",
        "policy merits-ranks0-5 group-total10 fealty-duration-plus5seconds-per-extra-rank recasts-minus60seconds-per-extra-rank",
        "policy ironwill-rampart-interruption-resistance25percent-per-rank guardian-sentinel-enmity-loss-reduction25percent-per-rank cap100",
        "trait defensebonus 10 30 50 70 percent5-per-tier",
        "trait resistsleep 20 40 60 75 percent20-per-tier",
        "trait undeadkiller 5 percent10",
        "trait shieldmastery 25 50 75 tp10-per-tier",
        "trait autorefresh 35 mp1-every180ticks",
        "trait magicdefense 20 40 60 percent5-per-tier",
        "spell reprisal 97 scroll4715 PLD61 mp24 cast60 duration3600 recast10800 windower-resource-metadata",
        "policy reprisal-paid-learned pending-cast-once shield-reflect25percent-blocked-damage authored-effect no-auto-block",
    ]) {
        return Err("Unknown Paladin policy; preserve save".into());
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Merits {
    pub fealty: u8,
    pub chivalry: u8,
    pub iron_will: u8,
    pub guardian: u8,
}

impl Merits {
    pub fn validate(self) -> Result<(), String> {
        let ranks = [self.fealty, self.chivalry, self.iron_will, self.guardian];
        if ranks.into_iter().any(|rank| rank > 5)
            || ranks.into_iter().map(u16::from).sum::<u16>() > 10
        {
            return Err("Invalid Paladin merit ranks".into());
        }
        Ok(())
    }
}

fn level(c: Career, main_only: bool) -> u8 {
    let Ok(rules) = crate::job_content::rules_for(c) else {
        return 0;
    };
    if c.main() == Some(Job::Paladin) {
        return c.progress(Job::Paladin, rules).map_or(0, |p| p.level);
    }
    if main_only {
        return 0;
    }
    c.support_level_for_selected(rules)
        .ok()
        .flatten()
        .filter(|(job, _)| *job == Job::Paladin)
        .map_or(0, |(_, level)| level)
}

pub fn eligible(c: Career, ability: Ability, merits: Merits) -> bool {
    if merits.validate().is_err() {
        return false;
    }
    let main_only = matches!(
        ability,
        Ability::Invincible | Ability::Fealty | Ability::Chivalry
    );
    if level(c, main_only) < ability.definition().level {
        return false;
    }
    match ability {
        Ability::Fealty => merits.fealty > 0,
        Ability::Chivalry => merits.chivalry > 0,
        _ => true,
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UseContext {
    pub ready: bool,
    pub has_shield: bool,
    pub enemy: Option<u32>,
    pub ally: Option<u32>,
    pub tp: u16,
    pub missing_mp: u16,
    pub shared_special_recast: u32,
}

/// Immediate authority-owned payment and impact. Timed effects already reside
/// in State when this is returned. A refusal leaves every byte unchanged.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Outcome {
    pub target: Option<u32>,
    pub damage: u16,
    pub stun_ticks: u16,
    pub mp: u16,
    pub tp_cost: u16,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct State {
    recasts: [u32; 8],
    remaining: [u16; 8],
    cover_target: u32,
    refresh_ticks: u16,
    reprisal_learned: bool,
    reprisal_cast: u16,
    reprisal_remaining: u16,
    reprisal_recast: u32,
    bash_target: u32,
    bash_ticks: u16,
}

/// The most worn gear lengthens an ability (`crate::gear_mods`).
fn gear_ticks(ability: Ability) -> u16 {
    match ability {
        Ability::Cover => crate::gear_mods::LONGEST_COVER,
        Ability::Rampart => crate::gear_mods::LONGEST_RAMPART,
        _ => 0,
    }
}
impl State {
    pub fn used(self) -> bool {
        self != Self::default()
    }
    pub fn recast(self, ability: Ability) -> u32 {
        self.recasts[ability.index()]
    }
    pub fn remaining(self, ability: Ability) -> u16 {
        self.remaining[ability.index()]
    }
    pub fn active(self, ability: Ability) -> bool {
        self.remaining(ability) > 0
    }
    pub fn cover_target(self) -> Option<u32> {
        (self.active(Ability::Cover) && self.cover_target != 0).then_some(self.cover_target)
    }
    pub fn stunned(self, target: u32) -> bool {
        self.bash_ticks > 0 && self.bash_target == target
    }
    pub fn reprisal_learned(self) -> bool {
        self.reprisal_learned
    }
    pub fn reprisal_cast_ticks(self) -> u16 {
        self.reprisal_cast
    }
    pub fn reprisal_remaining(self) -> u16 {
        self.reprisal_remaining
    }
    pub fn reprisal_recast(self) -> u32 {
        self.reprisal_recast
    }
    pub(crate) fn tempo_clear_reprisal(&mut self, expected: u32) -> Result<bool, String> {
        self.validate_record()?;
        if self.reprisal_recast != expected || self.reprisal_cast > 0 || self.reprisal_remaining > 0
        {
            return Ok(false);
        }
        let mut next = *self;
        next.reprisal_recast = 0;
        next.validate_record()?;
        *self = next;
        Ok(true)
    }
    pub fn learn_reprisal(&mut self, c: Career) -> bool {
        if self.reprisal_learned || level(c, true) < 61 {
            return false;
        }
        self.reprisal_learned = true;
        true
    }
    /// Checks the offered MP; caller debits REPRISAL_MP only after true.
    pub fn begin_reprisal(&mut self, c: Career, mana: u16, ready: bool) -> bool {
        if !ready
            || !self.reprisal_learned
            || level(c, true) < 61
            || mana < REPRISAL_MP
            || self.reprisal_recast > 0
            || self.reprisal_cast > 0
        {
            return false;
        }
        self.reprisal_cast = REPRISAL_CAST;
        self.reprisal_recast = REPRISAL_RECAST;
        true
    }
    pub fn cancel_reprisal(&mut self) -> bool {
        let changed = self.reprisal_cast > 0;
        if changed {
            self.reprisal_recast = 0;
        }
        self.reprisal_cast = 0;
        changed
    }
    pub fn shield_reflection(self, blocked: u16) -> u16 {
        if self.reprisal_remaining > 0 {
            scale(blocked, 25)
        } else {
            0
        }
    }
    pub fn begin(
        &mut self,
        c: Career,
        ability: Ability,
        ctx: UseContext,
        merits: Merits,
    ) -> Option<Outcome> {
        if !ctx.ready || !eligible(c, ability, merits) || self.recast(ability) > 0 {
            return None;
        }
        let mut out = Outcome::default();
        match ability {
            Ability::ShieldBash => {
                if !ctx.has_shield || ctx.enemy.is_none_or(|id| id == 0) {
                    return None;
                }
                out.target = ctx.enemy;
                out.damage = 20 + u16::from(level(c, false));
                out.stun_ticks = 120;
            }
            Ability::Cover => {
                let target = ctx.ally.filter(|id| *id != 0)?;
                out.target = Some(target);
            }
            Ability::Invincible if ctx.shared_special_recast > 0 => return None,
            Ability::Chivalry => {
                out.mp = (ctx.tp / 10).min(ctx.missing_mp);
                if out.mp == 0 {
                    return None;
                }
                out.tp_cost = ctx.tp;
            }
            _ => {}
        }
        let rank = match ability {
            Ability::Fealty => merits.fealty,
            Ability::Chivalry => merits.chivalry,
            _ => 0,
        };
        let d = ability.definition();
        self.recasts[ability.index()] = d
            .recast
            .saturating_sub(u32::from(rank.saturating_sub(1)) * 3600);
        self.remaining[ability.index()] = d.duration
            + if ability == Ability::Fealty {
                u16::from(rank.saturating_sub(1)) * 300
            } else {
                0
            };
        if ability == Ability::Cover {
            self.cover_target = out.target.unwrap();
        }
        if ability == Ability::ShieldBash {
            self.bash_target = out.target.unwrap();
            self.bash_ticks = out.stun_ticks;
        }
        Some(out)
    }
    /// Worn gear's longer Cover or Rampart, just begun.
    pub fn lengthen(&mut self, ability: Ability, ticks: u16) {
        if self.active(ability) {
            self.remaining[ability.index()] += ticks.min(gear_ticks(ability));
        }
    }
    /// Retains a payment made through any other job's shared special ability.
    /// Call before Invincible admission and after adopting legacy SP state.
    pub fn retain_shared_special_recast(&mut self, remaining: u32) {
        self.recasts[Ability::Invincible.index()] = self
            .recast(Ability::Invincible)
            .max(remaining.min(SPECIAL_RECAST));
    }
    pub fn clear_effects(&mut self) {
        self.remaining = [0; 8];
        self.cover_target = 0;
        self.refresh_ticks = 0;
        self.reprisal_remaining = 0;
        self.reprisal_cast = 0;
    }
    /// Failed paid activations remove only their own newly activated effect.
    pub fn cancel_effect(&mut self, ability: Ability) {
        self.remaining[ability.index()] = 0;
        if ability == Ability::Cover {
            self.cover_target = 0;
        }
        if ability == Ability::ShieldBash {
            self.bash_target = 0;
            self.bash_ticks = 0;
        }
    }
    /// Area-bound recipient identities never cross a landscape transition.
    /// Paid timers and self-centered effects continue normally.
    pub fn arrive(&mut self) {
        self.bash_target = 0;
        self.bash_ticks = 0;
        self.cover_target = 0;
        self.remaining[Ability::Cover.index()] = 0;
        self.reprisal_cast = 0;
    }
    pub fn reconcile(&mut self, c: Career, alive: bool, merits: Merits) {
        for ability in Ability::EVERY {
            if !alive || !eligible(c, ability, merits) {
                self.remaining[ability.index()] = 0;
            }
        }
        if !self.active(Ability::Cover) {
            self.cover_target = 0;
        }
        if !alive || auto_refresh(c) == 0 {
            self.refresh_ticks = 0;
        }
        if !alive || level(c, true) < 61 {
            self.reprisal_cast = 0;
            self.reprisal_remaining = 0;
        }
    }
    /// Worn haste and Fast Cast (`crate::ability_wait::tick_spells`).
    pub(crate) fn hasten_spells(&mut self, extra: u32) {
        // The spikes' clock proves their payment while they stand.
        if self.reprisal_cast == 0 && self.reprisal_remaining == 0 {
            crate::ability_wait::cut(&mut self.reprisal_recast, extra);
        }
    }
    /// The host controls pause: do not call this while the simulation is frozen.
    /// Returned MP is applied through the ordinary cap-aware restore path.
    pub fn tick(&mut self, c: Career, alive: bool) -> u16 {
        self.tick_with_clock(c, alive, true)
    }
    pub fn tick_with_clock(&mut self, c: Career, alive: bool, spell_clock: bool) -> u16 {
        for n in &mut self.recasts {
            *n = n.saturating_sub(1);
        }
        for n in &mut self.remaining {
            *n = n.saturating_sub(1);
        }
        self.bash_ticks = self.bash_ticks.saturating_sub(1);
        if self.bash_ticks == 0 {
            self.bash_target = 0;
        }
        if !self.active(Ability::Cover) {
            self.cover_target = 0;
        }
        if spell_clock {
            self.reprisal_recast = self.reprisal_recast.saturating_sub(1);
        }
        self.reprisal_remaining = self.reprisal_remaining.saturating_sub(1);
        if !alive || level(c, true) < 61 {
            self.reprisal_cast = 0;
            self.reprisal_remaining = 0;
        }
        if self.reprisal_cast > 0 && spell_clock {
            self.reprisal_cast -= 1;
            if self.reprisal_cast == 0 {
                self.reprisal_remaining = REPRISAL_DURATION;
            }
        }
        if !alive || auto_refresh(c) == 0 {
            self.refresh_ticks = 0;
            return 0;
        }
        self.refresh_ticks += 1;
        if self.refresh_ticks == 180 {
            self.refresh_ticks = 0;
            auto_refresh(c)
        } else {
            0
        }
    }
    pub fn incoming_physical(self, damage: u16) -> u16 {
        if self.active(Ability::Invincible) {
            0
        } else if self.active(Ability::Sentinel) {
            scale(damage, 50)
        } else {
            damage
        }
    }
    pub fn incoming_magic(self, damage: u16) -> u16 {
        if self.active(Ability::Rampart) {
            scale(damage, 80)
        } else {
            damage
        }
    }
    pub fn defense(self, base: u16) -> u16 {
        if self.active(Ability::Rampart) {
            scale(base, 110)
        } else {
            base
        }
    }
    pub fn physical_against_undead(self, damage: u16) -> u16 {
        if self.active(Ability::HolyCircle) {
            scale(damage, 115)
        } else {
            damage
        }
    }
    pub fn status_resistance(self) -> u8 {
        if self.active(Ability::Fealty) {
            100
        } else {
            0
        }
    }
    pub fn interruption_resist(self, merits: Merits) -> u8 {
        if self.active(Ability::Rampart) {
            merits.iron_will.saturating_mul(25).min(100)
        } else {
            0
        }
    }
    pub fn enmity_loss_percent(self, merits: Merits) -> u8 {
        if self.active(Ability::Sentinel) {
            100 - merits.guardian.saturating_mul(25).min(100)
        } else {
            100
        }
    }
    pub fn validate(self, c: Career, alive: bool, merits: Merits) -> Result<(), String> {
        self.validate_record()?;
        merits.validate()?;
        for ability in Ability::EVERY {
            if self.active(ability) && (!alive || !eligible(c, ability, merits)) {
                return Err("Paladin effect lacks its living eligible caster".into());
            }
        }
        if self.refresh_ticks > 0 && (!alive || auto_refresh(c) == 0) {
            return Err("Paladin refresh pulse lacks its trait".into());
        }
        if (self.reprisal_cast > 0 || self.reprisal_remaining > 0)
            && (!alive || level(c, true) < 61)
        {
            return Err("Reprisal lacks its living eligible caster".into());
        }
        Ok(())
    }
    /// The special ability's shorter wait (`crate::ability_wait::rest`).
    pub(crate) fn rest_special(&mut self, less: u32) {
        crate::ability_wait::rest(
            &mut self.recasts[Ability::Invincible.index()],
            SPECIAL_RECAST,
            less,
        );
    }
    /// The session's ability wait: take `extra` more off the recasts of
    /// abilities whose effect is over. The last tick is the clock's own.
    pub fn hasten(&mut self, extra: u32) {
        let before = *self;
        for a in Ability::EVERY {
            if a == Ability::Invincible
                || self.active(a)
                || a == Ability::ShieldBash && self.bash_ticks > 0
            {
                continue;
            }
            crate::ability_wait::cut(&mut self.recasts[a.index()], extra);
        }
        // A recast that proves something else stays as it was.
        if self.validate_record().is_err() {
            *self = before;
        }
    }
    /// A merit's cut of a recast that has just begun
    /// (`crate::ability_wait::begin`).
    pub(crate) fn shorten(&mut self, a: Ability, less: u32) {
        crate::ability_wait::begin(&mut self.recasts[a.index()], a.definition().recast, less);
    }
    fn validate_record(self) -> Result<(), String> {
        for ability in Ability::EVERY {
            let d = ability.definition();
            let max_duration = d.duration
                + if ability == Ability::Fealty { 1200 } else { 0 }
                + gear_ticks(ability);
            if self.recast(ability) > d.recast
                || self.remaining(ability) > max_duration
                || u32::from(self.remaining(ability)) > self.recast(ability)
            {
                return Err("Invalid paid Paladin timer".into());
            }
        }
        if self.refresh_ticks >= 180 || self.active(Ability::Cover) != (self.cover_target != 0) {
            return Err("Invalid Paladin pulse or Cover target".into());
        }
        if self.bash_ticks > 120
            || (self.bash_ticks > 0) != (self.bash_target != 0)
            || u32::from(self.bash_ticks) > self.recast(Ability::ShieldBash)
        {
            return Err("Invalid Shield Bash control timer".into());
        }
        if self.reprisal_cast > REPRISAL_CAST
            || self.reprisal_remaining > REPRISAL_DURATION
            || self.reprisal_recast > REPRISAL_RECAST
            || (self.reprisal_cast > 0 || self.reprisal_remaining > 0 || self.reprisal_recast > 0)
                && !self.reprisal_learned
            || self.reprisal_cast > 0
                && (self.reprisal_remaining > 0
                    || self.reprisal_recast
                        != REPRISAL_RECAST - u32::from(REPRISAL_CAST - self.reprisal_cast))
            || u32::from(self.reprisal_remaining) > self.reprisal_recast
        {
            return Err("Invalid paid Reprisal state".into());
        }
        Ok(())
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        if !self.used() {
            return [0; RECORD_SIZE];
        }
        let mut b = [0; RECORD_SIZE];
        b[..4].copy_from_slice(b"PLD1");
        b[4..8].copy_from_slice(&1u32.to_le_bytes());
        b[8..16].copy_from_slice(&identity().to_le_bytes());
        for (i, n) in self.recasts.into_iter().enumerate() {
            b[16 + i * 4..20 + i * 4].copy_from_slice(&n.to_le_bytes());
        }
        for (i, n) in self.remaining.into_iter().enumerate() {
            b[48 + i * 2..50 + i * 2].copy_from_slice(&n.to_le_bytes());
        }
        b[64..68].copy_from_slice(&self.cover_target.to_le_bytes());
        b[68..70].copy_from_slice(&self.refresh_ticks.to_le_bytes());
        b[70] = u8::from(self.reprisal_learned);
        b[72..74].copy_from_slice(&self.reprisal_cast.to_le_bytes());
        b[74..76].copy_from_slice(&self.reprisal_remaining.to_le_bytes());
        b[76..80].copy_from_slice(&self.reprisal_recast.to_le_bytes());
        b[80..84].copy_from_slice(&self.bash_target.to_le_bytes());
        b[84..86].copy_from_slice(&self.bash_ticks.to_le_bytes());
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() != RECORD_SIZE {
            return Err("Invalid Paladin record extent".into());
        }
        if b.iter().all(|n| *n == 0) {
            return Ok(Self::default());
        }
        if &b[..4] != b"PLD1"
            || b[4..8] != 1u32.to_le_bytes()
            || b[8..16] != identity().to_le_bytes()
            || b[70] > 1
            || b[71] != 0
            || b[86..].iter().any(|n| *n != 0)
        {
            return Err("Unknown Paladin record; preserve save".into());
        }
        let s = Self {
            recasts: std::array::from_fn(|i| {
                u32::from_le_bytes(b[16 + i * 4..20 + i * 4].try_into().unwrap())
            }),
            remaining: std::array::from_fn(|i| {
                u16::from_le_bytes(b[48 + i * 2..50 + i * 2].try_into().unwrap())
            }),
            cover_target: u32::from_le_bytes(b[64..68].try_into().unwrap()),
            refresh_ticks: u16::from_le_bytes(b[68..70].try_into().unwrap()),
            reprisal_learned: b[70] != 0,
            reprisal_cast: u16::from_le_bytes(b[72..74].try_into().unwrap()),
            reprisal_remaining: u16::from_le_bytes(b[74..76].try_into().unwrap()),
            reprisal_recast: u32::from_le_bytes(b[76..80].try_into().unwrap()),
            bash_target: u32::from_le_bytes(b[80..84].try_into().unwrap()),
            bash_ticks: u16::from_le_bytes(b[84..86].try_into().unwrap()),
        };
        s.validate_record()?;
        Ok(s)
    }
}

fn scale(value: u16, percent: u16) -> u16 {
    (u32::from(value) * u32::from(percent) / 100).min(u32::from(u16::MAX)) as u16
}
fn tiers(c: Career, levels: &[u8]) -> u16 {
    let level = level(c, false);
    levels.iter().filter(|l| level >= **l).count() as u16
}
pub fn defense_bonus(c: Career) -> u16 {
    defense_bonus_for(Job::Paladin, level(c, false))
}
/// Authored 5% per tier to 75; above 75 continued by the retail rise
/// (`post75_traits::scaled`).
pub fn defense_bonus_for(job: Job, level: u8) -> u16 {
    if job == Job::Paladin {
        let base = [10, 30, 50, 70].into_iter().filter(|l| level >= *l).count() as u32 * 5;
        post75_traits::scaled(id::DEFENSE_BONUS, job, level, base, 100) as u16
    } else {
        0
    }
}
/// re788: retail levels (LandSandBoat 20/40/60/75), the authored 20% per tier;
/// above 75 continued by the retail rise.
pub fn sleep_resistance(c: Career) -> u8 {
    let levels =
        crate::retail_traits::levels(Job::Paladin, crate::retail_traits::Trait::ResistSleep);
    let base = (tiers(c, &levels) * 20) as u8;
    post75_traits::scaled_percent(id::RESIST_SLEEP, Job::Paladin, level(c, false), base)
}
pub fn undead_killer(c: Career) -> u8 {
    if level(c, false) >= 5 {
        post75_traits::scaled_percent(id::UNDEAD_KILLER, Job::Paladin, level(c, false), 10)
    } else {
        0
    }
}
/// re788: retail levels (LandSandBoat 25/50/75), the authored 10 TP per tier
/// (LandSandBoat's own values). Above 75 the main job's retail tier applies:
/// Paladin's fourth, and Warrior's and Red Mage's, which arrive above 75.
pub fn shield_mastery_tp(c: Career) -> u16 {
    let levels =
        crate::retail_traits::levels(Job::Paladin, crate::retail_traits::Trait::ShieldMastery);
    let native = tiers(c, &levels) * 10;
    match c.main() {
        Some(job) => post75_traits::retail_or(
            id::SHIELD_MASTERY,
            job,
            crate::melee_skills::career_level(c),
            native,
        ),
        None => native,
    }
}
pub fn auto_refresh(c: Career) -> u16 {
    u16::from(level(c, false) >= 35)
}
pub fn magic_defense(c: Career) -> u16 {
    tiers(c, &[20, 40, 60]) * 5
}

#[cfg(test)]
mod tests {
    use super::*;
    fn career(job: Job, level: u8) -> Career {
        let mut c =
            Career::start_campaign_encounters(job, crate::campaign::Campaign::SanDoria).unwrap();
        if level > 50 {
            c.unlock_first_limit_break().unwrap();
            c.unlock_mountains().unwrap();
            c.unlock_crests().unwrap();
            c.unlock_clouds().unwrap();
            c.unlock_stars().unwrap();
        }
        c.award(
            crate::campaign::progression()
                .unwrap()
                .threshold(level)
                .unwrap(),
            crate::job_content::rules_for(c).unwrap(),
        )
        .unwrap();
        c
    }
    fn ready() -> UseContext {
        UseContext {
            ready: true,
            ..Default::default()
        }
    }
    /// Levels 76-99: the retail tiers continue the families (75 holds).
    #[test]
    fn trait_tiers_continue_above_seventy_five() {
        let at = |job, l| crate::post75_traits::career_at(job, l);
        let pld = |l| at(Job::Paladin, l);
        // Defense Bonus: authored 20% at 75, x60/48 at 76, x72/48 at 91.
        assert_eq!(defense_bonus(pld(75)), 20);
        assert_eq!(defense_bonus(pld(76)), 25);
        assert_eq!(defense_bonus(pld(90)), 25);
        assert_eq!(defense_bonus(pld(91)), 30);
        // Resist Sleep: 80% at 75, x30/25 at 81.
        assert_eq!(sleep_resistance(pld(80)), 80);
        assert_eq!(sleep_resistance(pld(81)), 96);
        // Undead Killer: 10% to 85, x10/8 at 86.
        assert_eq!(undead_killer(pld(85)), 10);
        assert_eq!(undead_killer(pld(86)), 12);
        // Shield Mastery: 30 TP at 75, the table's 40 at 96.
        assert_eq!(shield_mastery_tp(pld(95)), 30);
        assert_eq!(shield_mastery_tp(pld(96)), 40);
        // Warrior (80/87/94) and Red Mage (87/97) gain it above 75.
        let war = |l| shield_mastery_tp(at(Job::Warrior, l));
        assert_eq!(
            [war(75), war(79), war(80), war(87), war(94)],
            [0, 0, 10, 20, 30]
        );
        let rdm = |l| shield_mastery_tp(at(Job::RedMage, l));
        assert_eq!([rdm(86), rdm(87), rdm(97)], [0, 10, 20]);
    }
    #[test]
    fn catalog_is_bound_and_preserves_engine_identifiers() {
        validate_definition().unwrap();
        for a in Ability::EVERY {
            assert_eq!(Ability::decode(a as u8).unwrap(), a);
            assert_eq!(a.menu_id(), 215 + a as u8);
        }
        assert!(Ability::decode(9).is_err());
        assert!(Merits {
            fealty: 6,
            ..Default::default()
        }
        .validate()
        .is_err());
        assert!(Merits {
            fealty: 5,
            chivalry: 5,
            guardian: 1,
            ..Default::default()
        }
        .validate()
        .is_err());
    }
    #[test]
    fn refusal_is_atomic_and_shield_bash_pays_once() {
        let mut s = State::default();
        let low = career(Job::Paladin, 14);
        let eligible = career(Job::Paladin, 15);
        let ctx = UseContext {
            has_shield: true,
            enemy: Some(123),
            ..ready()
        };
        assert_eq!(
            s.begin(low, Ability::ShieldBash, ctx, Merits::default()),
            None
        );
        assert_eq!(s, State::default());
        assert_eq!(
            s.begin(eligible, Ability::ShieldBash, ready(), Merits::default()),
            None
        );
        let out = s
            .begin(eligible, Ability::ShieldBash, ctx, Merits::default())
            .unwrap();
        assert_eq!(
            (out.target, out.damage, out.stun_ticks),
            (Some(123), 35, 120)
        );
        let paid = s;
        assert_eq!(
            s.begin(eligible, Ability::ShieldBash, ctx, Merits::default()),
            None
        );
        assert_eq!(s, paid);
        assert_eq!(State::decode(&s.encode()).unwrap(), paid);
    }
    #[test]
    fn invincible_shares_payment_and_only_stops_physical_damage() {
        let c = career(Job::Paladin, 1);
        let mut s = State::default();
        assert_eq!(
            s.begin(
                c,
                Ability::Invincible,
                UseContext {
                    shared_special_recast: 1,
                    ..ready()
                },
                Merits::default()
            ),
            None
        );
        assert!(s
            .begin(c, Ability::Invincible, ready(), Merits::default())
            .is_some());
        assert_eq!(s.recast(Ability::Invincible), SPECIAL_RECAST);
        assert_eq!(s.incoming_physical(300), 0);
        assert_eq!(s.incoming_magic(300), 300);
        s.reconcile(c, false, Merits::default());
        assert_eq!(s.incoming_physical(300), 300);
        assert_eq!(s.recast(Ability::Invincible), SPECIAL_RECAST);
        s.retain_shared_special_recast(10);
        assert_eq!(s.recast(Ability::Invincible), SPECIAL_RECAST);
    }
    #[test]
    fn sentinel_cover_traits_and_refresh_retain_paid_state() {
        let c = career(Job::Paladin, 35);
        let mut s = State::default();
        assert!(s
            .begin(c, Ability::Sentinel, ready(), Merits::default())
            .is_some());
        assert_eq!(s.incoming_physical(101), 50);
        assert_eq!(s.begin(c, Ability::Cover, ready(), Merits::default()), None);
        assert!(s
            .begin(
                c,
                Ability::Cover,
                UseContext {
                    ally: Some(42),
                    ..ready()
                },
                Merits::default()
            )
            .is_some());
        assert_eq!(s.cover_target(), Some(42));
        assert_eq!(defense_bonus(c), 10);
        // re788: retail tiers 20/40/60/75.
        assert_eq!(sleep_resistance(c), 20);
        assert_eq!(shield_mastery_tp(c), 10);
        assert_eq!(magic_defense(c), 5);
        for _ in 0..179 {
            assert_eq!(s.tick(c, true), 0);
        }
        let back = State::decode(&s.encode()).unwrap();
        assert_eq!(back, s);
        assert_eq!(s.tick(c, true), 1);
        let mut back = back;
        assert_eq!(back.tick(c, true), 1);
        s.reconcile(career(Job::Warrior, 35), true, Merits::default());
        assert_eq!(s.cover_target(), None);
        assert!(s.recast(Ability::Cover) > 0);
        s.validate(career(Job::Warrior, 35), true, Merits::default())
            .unwrap();
    }
    #[test]
    fn codec_rejects_unknown_identity_unpaid_effects_and_padding() {
        assert_eq!(State::decode(&[0; RECORD_SIZE]).unwrap(), State::default());
        let c = career(Job::Paladin, 30);
        let mut s = State::default();
        s.begin(c, Ability::Sentinel, ready(), Merits::default())
            .unwrap();
        let mut bytes = s.encode();
        bytes[8] ^= 1;
        assert!(State::decode(&bytes).is_err());
        let mut bytes = s.encode();
        bytes[92] = 1;
        assert!(State::decode(&bytes).is_err());
        let mut bytes = s.encode();
        bytes[16 + Ability::Sentinel.index() * 4..20 + Ability::Sentinel.index() * 4].fill(0);
        assert!(State::decode(&bytes).is_err());
    }
    #[test]
    fn earned_merits_gate_actions_pay_tp_and_modify_live_effects() {
        let c = career(Job::Paladin, 75);
        let mut s = State::default();
        assert_eq!(
            s.begin(
                c,
                Ability::Chivalry,
                UseContext {
                    tp: 1000,
                    missing_mp: 200,
                    ..ready()
                },
                Merits::default()
            ),
            None
        );
        assert_eq!(s, State::default());
        let merits = Merits {
            fealty: 3,
            chivalry: 3,
            iron_will: 2,
            guardian: 2,
        };
        assert_eq!(
            s.begin(
                c,
                Ability::Chivalry,
                UseContext {
                    tp: 0,
                    missing_mp: 200,
                    ..ready()
                },
                merits
            ),
            None
        );
        assert_eq!(
            s.begin(
                c,
                Ability::Chivalry,
                UseContext {
                    tp: 1000,
                    missing_mp: 0,
                    ..ready()
                },
                merits
            ),
            None
        );
        let out = s
            .begin(
                c,
                Ability::Chivalry,
                UseContext {
                    tp: 1500,
                    missing_mp: 90,
                    ..ready()
                },
                merits,
            )
            .unwrap();
        assert_eq!((out.mp, out.tp_cost), (90, 1500));
        assert_eq!(s.recast(Ability::Chivalry), 480 * 60);
        assert!(s.begin(c, Ability::Fealty, ready(), merits).is_some());
        assert_eq!(s.remaining(Ability::Fealty), 70 * 60);
        assert_eq!(s.status_resistance(), 100);
        assert!(s.begin(c, Ability::Rampart, ready(), merits).is_some());
        assert!(s.begin(c, Ability::Sentinel, ready(), merits).is_some());
        assert_eq!(s.interruption_resist(merits), 50);
        assert_eq!(s.enmity_loss_percent(merits), 50);
        assert_eq!(s.incoming_magic(200), 160);
        assert_eq!(s.defense(100), 110);
        s.validate(c, true, merits).unwrap();
        assert_eq!(State::decode(&s.encode()).unwrap(), s);
        let paid = s.recast(Ability::Fealty);
        s.reconcile(c, true, Merits::default());
        assert!(!s.active(Ability::Fealty));
        assert_eq!(s.recast(Ability::Fealty), paid);
    }
    #[test]
    fn reprisal_requires_learning_and_saves_paid_cast_without_duplicate_completion() {
        let c = career(Job::Paladin, 61);
        let mut s = State::default();
        assert!(!s.learn_reprisal(career(Job::Paladin, 60)));
        assert!(!s.begin_reprisal(c, REPRISAL_MP, true));
        assert!(s.learn_reprisal(c));
        assert!(!s.learn_reprisal(c));
        assert!(!s.begin_reprisal(c, REPRISAL_MP - 1, true));
        assert!(s.begin_reprisal(c, REPRISAL_MP, true));
        assert!(!s.begin_reprisal(c, REPRISAL_MP, true));
        for _ in 0..30 {
            s.tick(c, true);
        }
        let mut resumed = State::decode(&s.encode()).unwrap();
        for _ in 0..30 {
            s.tick(c, true);
            resumed.tick(c, true);
        }
        assert_eq!(s, resumed);
        assert_eq!(s.reprisal_remaining(), REPRISAL_DURATION);
        assert_eq!(s.shield_reflection(100), 25);
        s.tick(c, true);
        assert_eq!(s.reprisal_remaining(), REPRISAL_DURATION - 1);
        assert_eq!(s.reprisal_recast(), REPRISAL_RECAST - 61);
        s.reconcile(c, false, Merits::default());
        assert_eq!(s.shield_reflection(100), 0);
        assert_eq!(s.reprisal_recast(), REPRISAL_RECAST - 61);
        assert!(s.reprisal_learned());
        let mut pending = State::default();
        pending.learn_reprisal(c);
        pending.begin_reprisal(c, REPRISAL_MP, true);
        assert!(pending.cancel_reprisal());
        assert_eq!(pending.reprisal_recast(), 0);
        assert!(!pending.cancel_reprisal());
    }
}
