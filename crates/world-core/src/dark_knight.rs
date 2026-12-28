//! Dark Knight's authored offline pre-2010 level1-75 toolkit.
//!
//! The authority owns lifecycle admission, target range/visibility and final
//! physical damage. It must commit a Souleater preview only after a landed,
//! nonzero physical impact, and pass actual damage to Blood Weapon. Neither a
//! preview nor a refused request spends HP. Paid timers survive effect cleanup.
use crate::jobs::{Career, Job};
use crate::post75_traits::{self, id};

pub const SOURCE: &str = include_str!("../content/campaign/dark-knight.txt");
pub const RECORD_SIZE: usize = 96;
pub const SPECIAL_RECAST: u32 = 7200 * 60;
pub const BASH_STUN: u16 = 120;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Ability {
    LastResort = 1,
    Souleater = 2,
    ArcaneCircle = 3,
    WeaponBash = 4,
    BloodWeapon = 5,
    DarkSeal = 6,
    DiabolicEye = 7,
}

impl Ability {
    pub const EVERY: [Self; 7] = [
        Self::LastResort,
        Self::Souleater,
        Self::ArcaneCircle,
        Self::WeaponBash,
        Self::BloodWeapon,
        Self::DarkSeal,
        Self::DiabolicEye,
    ];
    pub fn decode(id: u8) -> Result<Self, String> {
        Self::EVERY
            .into_iter()
            .find(|ability| *ability as u8 == id)
            .ok_or_else(|| "Unknown Dark Knight ability; preserve save".into())
    }
    pub fn definition(self) -> &'static Definition {
        &DEFINITIONS[self.index()]
    }
    pub fn label(self) -> &'static str {
        self.definition().label
    }
    pub fn menu_id(self) -> u16 {
        299 + self as u16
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

pub const DEFINITIONS: [Definition; 7] = [
    definition(Ability::LastResort, "Last Resort", 15, 30, 300),
    definition(Ability::Souleater, "Souleater", 30, 60, 360),
    definition(Ability::ArcaneCircle, "Arcane Circle", 5, 180, 600),
    definition(Ability::WeaponBash, "Weapon Bash", 20, 0, 300),
    definition(Ability::BloodWeapon, "Blood Weapon", 1, 30, 7200),
    definition(Ability::DarkSeal, "Dark Seal", 75, 60, 900),
    definition(Ability::DiabolicEye, "Diabolic Eye", 75, 180, 900),
];

const POLICIES: [&str; 15] = [
    "policy main-or-earned-support except-bloodweapon-and-merits-main-only",
    "policy paid-start host60 pause-freeze travel-retain-self death-job-change-clear-effects retain-recasts",
    "policy lastresort-attack115percent-defense85percent twohand-delay-minus5percent-per-desperateblows-rank cap25percent",
    "policy souleater-landed-melee-only hp-cost10percent-current minimum1 leave1hp support-bonus-half no-cost-on-zero-damage",
    "policy bloodweapon-actual-landed-melee-damage capped-missing-hp drainable-only no-ws-ranged-magic",
    "policy weaponbash-twohand-enemy damage20-plus-level stun120 target-cleared-on-travel",
    "policy darkseal-one-accepted-paid-dark-cast no-consumption-on-refusal",
    "policy darkseal-registered-pending-spell-target-paid-binding interruption-clears-binding-no-refund",
    "policy diaboliceye-maxhp85percent minimum1 clamp-current-no-restoration accuracy20-plus5-per-extra-rank",
    "policy merits-ranks0-5 group-total10 main75-only darkseal-diaboliceye-recast-minus150seconds-per-extra-rank",
    "policy mutedsoul-souleater-enmity-minus10percent-per-rank",
    "policy arcanacircle-arcana-physical115percent killer25percent strongest-once",
    "trait attackbonus 10:10 30:22 50:35 70:48 flat-strongest-once",
    "trait resistparalyze 20 40 60 75 percent20-per-tier strongest-once",
    "trait arcanakiller 25 percent10 strongest-once",
];

/// Authored family membership binds definitions and revisions, never names.
pub const ARCANA: [(u32, u32); 12] = [
    (7, 1),
    (8, 1),
    (9, 1),
    (150, 1),
    (151, 1),
    (152, 1),
    (7, 2),
    (8, 2),
    (9, 2),
    (150, 2),
    (151, 2),
    (152, 2),
];

pub fn identity() -> u64 {
    crate::area::fingerprint(SOURCE.as_bytes())
}

pub fn validate_definition() -> Result<(), String> {
    let mut lines = SOURCE
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'));
    if lines.next() != Some("FFXI_DARK_KNIGHT 1")
        || lines.next() != Some("record DKT1 revision1 fixed96 player-state no-frozen-identities")
    {
        return Err("Unknown Dark Knight definition".into());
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
            return Err("Dark Knight ability identity or timing mismatch".into());
        }
    }
    for policy in POLICIES {
        if lines.next() != Some(policy) {
            return Err("Unknown Dark Knight policy; preserve save".into());
        }
    }
    // The complete catalog validates the canonical source. Its definition
    // accessor is private, so bind each family pair to an explicit source row;
    // runtime membership still resolves the full saved fingerprint below.
    crate::enemies::builtin()?;
    let declared: Vec<_> = include_str!("../content/campaign/enemies.txt")
        .lines()
        .filter_map(|line| {
            let mut fields = line.split_whitespace();
            if fields.next()? != "enemy" {
                return None;
            }
            Some((
                fields.next()?.parse::<u32>().ok()?,
                fields.next()?.parse::<u32>().ok()?,
            ))
        })
        .collect();
    for (id, revision) in ARCANA {
        let expected = format!("arcana {id} {revision}");
        if lines.next() != Some(expected.as_str()) {
            return Err("Unknown Dark Knight arcana binding".into());
        }
        if !declared.contains(&(id, revision)) {
            return Err("Dark Knight arcana binding lacks its enemy definition".into());
        }
    }
    if lines.next().is_some() {
        return Err("Unexpected Dark Knight content rows".into());
    }
    Ok(())
}

pub fn is_arcana(reference: Option<crate::enemies::Reference>) -> bool {
    reference.is_some_and(|reference| {
        ARCANA.contains(&(reference.id, reference.revision))
            && crate::enemies::builtin().is_ok_and(|catalog| catalog.resolve(reference).is_ok())
    })
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Merits {
    pub dark_seal: u8,
    pub diabolic_eye: u8,
    pub muted_soul: u8,
    pub desperate_blows: u8,
}

impl Merits {
    pub fn validate(self) -> Result<(), String> {
        let ranks = [
            self.dark_seal,
            self.diabolic_eye,
            self.muted_soul,
            self.desperate_blows,
        ];
        if ranks.into_iter().any(|rank| rank > 5)
            || ranks.into_iter().map(u16::from).sum::<u16>() > 10
        {
            return Err("Invalid Dark Knight merit ranks".into());
        }
        Ok(())
    }
}

fn level(c: Career, main_only: bool) -> u8 {
    let Ok(rules) = crate::job_content::rules_for(c) else {
        return 0;
    };
    if c.main() == Some(Job::DarkKnight) {
        return c.progress(Job::DarkKnight, rules).map_or(0, |p| p.level);
    }
    if main_only {
        return 0;
    }
    c.support_level_for_selected(rules)
        .ok()
        .flatten()
        .filter(|(job, _)| *job == Job::DarkKnight)
        .map_or(0, |(_, level)| level)
}

pub fn eligible(c: Career, ability: Ability, merits: Merits) -> bool {
    if merits.validate().is_err() {
        return false;
    }
    let main_only = matches!(
        ability,
        Ability::BloodWeapon | Ability::DarkSeal | Ability::DiabolicEye
    );
    if level(c, main_only) < ability.definition().level {
        return false;
    }
    match ability {
        Ability::DarkSeal => merits.dark_seal > 0,
        Ability::DiabolicEye => merits.diabolic_eye > 0,
        _ => true,
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UseContext {
    /// All authority-owned lifecycle, range, visibility and control checks passed.
    pub ready: bool,
    pub hp: u16,
    /// Maximum before Diabolic Eye's own modifier; never an already-reduced cap.
    pub max_hp: u16,
    pub two_handed: bool,
    pub enemy: Option<u32>,
    pub shared_special_recast: u32,
}

/// A paid admission publishes this impact once through the ordinary authority.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Outcome {
    pub target: Option<u32>,
    pub damage: u16,
    pub stun_ticks: u16,
    /// Diabolic Eye's current-HP clamp; removing Eye never restores this payment.
    pub hp_cost: u16,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Sacrifice {
    pub hp_cost: u16,
    pub bonus_damage: u16,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct State {
    recasts: [u32; 7],
    remaining: [u16; 7],
    bash_target: u32,
    bash_ticks: u16,
    sealed_spell: u16,
    sealed_target: u32,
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
    pub fn bash_target(self) -> Option<u32> {
        (self.bash_ticks > 0 && self.bash_target != 0).then_some(self.bash_target)
    }
    pub fn bash_stunned(self, enemy: u32) -> bool {
        enemy != 0 && self.bash_target() == Some(enemy)
    }
    pub fn blocker(
        self,
        c: Career,
        ability: Ability,
        ctx: UseContext,
        merits: Merits,
    ) -> Option<&'static str> {
        if !eligible(c, ability, merits) {
            Some("Dark Knight level or earned merit required")
        } else if !ctx.ready || ctx.hp == 0 {
            Some("Cannot use Dark Knight ability now")
        } else if self.recast(ability) > 0 {
            Some("Dark Knight ability is recharging")
        } else if ability == Ability::BloodWeapon && ctx.shared_special_recast > 0 {
            Some("Shared special ability is recharging")
        } else if ability == Ability::WeaponBash
            && (!ctx.two_handed || ctx.enemy.is_none_or(|enemy| enemy == 0))
        {
            Some("Weapon Bash requires a two-handed weapon and enemy")
        } else if ability == Ability::DiabolicEye && (ctx.max_hp == 0 || ctx.hp > ctx.max_hp) {
            Some("Diabolic Eye needs a valid HP cap")
        } else {
            None
        }
    }
    /// Every refusal is atomic; all immediate HP/target effects stay caller-owned.
    pub fn begin(
        &mut self,
        c: Career,
        ability: Ability,
        ctx: UseContext,
        merits: Merits,
    ) -> Option<Outcome> {
        if self.blocker(c, ability, ctx, merits).is_some() {
            return None;
        }
        let mut out = Outcome::default();
        if ability == Ability::WeaponBash {
            out.target = ctx.enemy;
            out.damage = 20 + u16::from(level(c, false));
            out.stun_ticks = BASH_STUN;
        } else if ability == Ability::DiabolicEye {
            out.hp_cost = ctx.hp.saturating_sub(eye_max_hp(ctx.max_hp));
        }
        let rank = match ability {
            Ability::DarkSeal => merits.dark_seal,
            Ability::DiabolicEye => merits.diabolic_eye,
            _ => 0,
        };
        let definition = ability.definition();
        self.recasts[ability.index()] = definition
            .recast
            .saturating_sub(u32::from(rank.saturating_sub(1)) * 150 * 60);
        self.remaining[ability.index()] = definition.duration;
        if ability == Ability::WeaponBash {
            self.bash_target = out.target.unwrap();
            self.bash_ticks = out.stun_ticks;
        }
        Some(out)
    }
    /// A job point type's longer effect (`ability_wait::hold`).
    pub(crate) fn hold(&mut self, a: Ability, more: u32, now: u64) {
        let full = a.definition().duration;
        crate::ability_wait::hold(&mut self.remaining[a.index()], full.into(), more, now);
    }
    pub fn retain_shared_special_recast(&mut self, remaining: u32) {
        self.recasts[Ability::BloodWeapon.index()] = self
            .recast(Ability::BloodWeapon)
            .max(remaining.min(SPECIAL_RECAST));
    }
    pub fn clear_effects(&mut self) {
        self.remaining = [0; 7];
        self.bash_target = 0;
        self.bash_ticks = 0;
        self.clear_sealed_cast();
    }
    /// A downstream rejected impact cancels its effect, never its paid recast.
    pub fn cancel_effect(&mut self, ability: Ability) {
        self.remaining[ability.index()] = 0;
        if ability == Ability::WeaponBash {
            self.bash_target = 0;
            self.bash_ticks = 0;
        }
    }
    /// Local enemy identity never crosses travel; self effects and payments do.
    pub fn arrive(&mut self) {
        self.bash_target = 0;
        self.bash_ticks = 0;
        self.clear_sealed_cast();
    }
    pub fn reconcile(&mut self, c: Career, alive: bool, merits: Merits) {
        for ability in Ability::EVERY {
            if !alive || !eligible(c, ability, merits) {
                self.cancel_effect(ability);
            }
        }
        if !alive || !eligible(c, Ability::DarkSeal, merits) {
            self.clear_sealed_cast();
        }
    }
    /// Host owns pause: never call while the simulation is frozen. Tick does not
    /// restore HP when Diabolic Eye expires or refund a consumed Dark Seal.
    pub fn tick(&mut self, c: Career, alive: bool) {
        if !alive || level(c, true) < 75 {
            self.clear_sealed_cast();
        }
        for timer in &mut self.recasts {
            *timer = timer.saturating_sub(1);
        }
        if self.recast(Ability::DarkSeal) == 0 {
            self.clear_sealed_cast();
        }
        for timer in &mut self.remaining {
            *timer = timer.saturating_sub(1);
        }
        self.bash_ticks = self.bash_ticks.saturating_sub(1);
        if self.bash_ticks == 0 || !alive || level(c, false) < 20 {
            self.bash_target = 0;
            self.bash_ticks = 0;
        }
        // The host also calls reconcile with current merit allocation.
        for ability in Ability::EVERY {
            let main_only = matches!(
                ability,
                Ability::BloodWeapon | Ability::DarkSeal | Ability::DiabolicEye
            );
            if !alive || level(c, main_only) < ability.definition().level {
                self.cancel_effect(ability);
            }
        }
    }
    /// Preview only. Route bonus through the ordinary physical damage path and
    /// commit the HP cost only when that complete impact actually lands.
    pub fn sacrifice(self, c: Career, hp: u16) -> Sacrifice {
        if !self.active(Ability::Souleater) || level(c, false) < 30 || hp <= 1 {
            return Sacrifice::default();
        }
        let cost = (hp / 10).max(1).min(hp - 1);
        Sacrifice {
            hp_cost: cost,
            bonus_damage: if c.main() == Some(Job::DarkKnight) {
                cost
            } else {
                cost / 2
            },
        }
    }
    /// Confirmation helper for an actual melee hit. Zero includes misses,
    /// physical immunity, blocks and rejected/invalid target impacts.
    pub fn landed_sacrifice(self, c: Career, hp: u16, final_damage: u16) -> Sacrifice {
        if final_damage == 0 {
            Sacrifice::default()
        } else {
            self.sacrifice(c, hp)
        }
    }
    /// Normal melee only; caller must exclude WS/ranged/magic and undead/drain
    /// immunity, and pass damage actually removed after mitigation and overkill.
    pub fn blood_healing(self, actual_damage: u16, missing_hp: u16, drainable: bool) -> u16 {
        if self.active(Ability::BloodWeapon) && drainable {
            actual_damage.min(missing_hp)
        } else {
            0
        }
    }
    pub fn attack(self, base: u16, more: u16) -> u16 {
        scale(
            base,
            if self.active(Ability::LastResort) {
                115 + more
            } else {
                100
            },
        )
    }
    pub fn defense(self, base: u16, more: u16) -> u16 {
        scale(
            base,
            if self.active(Ability::LastResort) {
                85 - more.min(85)
            } else {
                100
            },
        )
    }
    pub fn max_hp(self, base: u16) -> u16 {
        if self.active(Ability::DiabolicEye) {
            eye_max_hp(base)
        } else {
            base
        }
    }
    pub fn accuracy(self, c: Career, base: u16, merits: Merits) -> u16 {
        if self.active(Ability::DiabolicEye) && eligible(c, Ability::DiabolicEye, merits) {
            base.saturating_add(20 + 5 * u16::from(merits.diabolic_eye - 1))
        } else {
            base
        }
    }
    pub fn melee_delay(self, c: Career, base: u16, two_handed: bool, merits: Merits) -> u16 {
        if self.active(Ability::LastResort)
            && two_handed
            && level(c, true) >= 75
            && merits.validate().is_ok()
        {
            scale(base, 100 - 5 * u16::from(merits.desperate_blows)).max(1)
        } else {
            base
        }
    }
    pub fn enmity(self, c: Career, base: u16, merits: Merits) -> u16 {
        if self.active(Ability::Souleater) && level(c, true) >= 75 && merits.validate().is_ok() {
            scale(base, 100 - 10 * u16::from(merits.muted_soul))
        } else {
            base
        }
    }
    pub fn physical_against_arcana(self, damage: u16, arcana: bool) -> u16 {
        if arcana && self.active(Ability::ArcaneCircle) {
            scale(damage, 115)
        } else {
            damage
        }
    }
    pub fn arcana_intimidation(self, c: Career, arcana: bool) -> u8 {
        if !arcana {
            0
        } else {
            arcana_killer(c).max(if self.active(Ability::ArcaneCircle) {
                25
            } else {
                0
            })
        }
    }
    /// Call only after an eligible dark cast has been accepted and paid. Capture
    /// the return value in that cast's saved state; interruption never refunds it.
    pub fn consume_dark_seal(&mut self, c: Career, eligible_spell: bool) -> bool {
        if eligible_spell && level(c, true) >= 75 && self.active(Ability::DarkSeal) {
            self.remaining[Ability::DarkSeal.index()] = 0;
            true
        } else {
            false
        }
    }
    /// Legacy registered dark spells keep their one-cast seal in this sidecar.
    /// Call only AFTER the real cast accepts its target and pays MP/recast.
    pub fn mark_sealed_cast(&mut self, spell: u16, target: u32) -> bool {
        if target == 0
            || !registered_dark_spell(spell)
            || self.sealed_spell != 0
            || !self.active(Ability::DarkSeal)
        {
            return false;
        }
        self.remaining[Ability::DarkSeal.index()] = 0;
        self.sealed_spell = spell;
        self.sealed_target = target;
        true
    }
    pub fn sealed_cast(self, spell: u16, target: u32) -> bool {
        target != 0
            && self.sealed_spell != 0
            && self.sealed_spell == spell
            && self.sealed_target == target
    }
    pub fn clear_sealed_cast(&mut self) {
        self.sealed_spell = 0;
        self.sealed_target = 0;
    }
    /// End only this native life; paid recasts and unrelated self effects stay.
    pub(crate) fn retire_native_target(&mut self, actor: u32) {
        if self.bash_target == actor {
            self.cancel_effect(Ability::WeaponBash);
        }
        if self.sealed_target == actor {
            self.clear_sealed_cast();
        }
    }
    /// Restore rejects a binding detached from its already-paid real cast.
    pub fn validate_pending_seal(self, pending: Option<(u16, u32)>) -> Result<(), String> {
        if self.sealed_spell != 0 && pending != Some((self.sealed_spell, self.sealed_target)) {
            return Err("Dark Seal binding lacks its matching paid cast".into());
        }
        Ok(())
    }
    pub fn validate(self, c: Career, alive: bool, merits: Merits) -> Result<(), String> {
        self.validate_record()?;
        merits.validate()?;
        for ability in Ability::EVERY {
            if self.active(ability) && (!alive || !eligible(c, ability, merits)) {
                return Err("Dark Knight effect lacks its living eligible caster".into());
            }
        }
        if self.bash_target().is_some() && (!alive || !eligible(c, Ability::WeaponBash, merits)) {
            return Err("Weapon Bash control lacks its living eligible caster".into());
        }
        if self.sealed_spell != 0 && (!alive || !eligible(c, Ability::DarkSeal, merits)) {
            return Err("Paid Dark Seal cast lacks its living eligible caster".into());
        }
        Ok(())
    }
    /// The special ability's shorter wait (`crate::ability_wait::rest`).
    pub(crate) fn rest_special(&mut self, less: u32) {
        crate::ability_wait::rest(
            &mut self.recasts[Ability::BloodWeapon.index()],
            SPECIAL_RECAST,
            less,
        );
    }
    /// The session's ability wait: take `extra` more off the recasts of
    /// abilities whose effect is over. The last tick is the clock's own.
    pub fn hasten(&mut self, extra: u32) {
        let before = *self;
        for a in Ability::EVERY {
            if a == Ability::BloodWeapon
                || self.active(a)
                || a == Ability::WeaponBash && self.bash_ticks > 0
                || a == Ability::DarkSeal && self.sealed_spell != 0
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
            let definition = ability.definition();
            if self.recast(ability) > definition.recast
                || self.remaining(ability) > definition.duration
                || u32::from(self.remaining(ability)) > self.recast(ability)
            {
                return Err("Invalid paid Dark Knight timer".into());
            }
        }
        if self.bash_ticks > BASH_STUN
            || (self.bash_ticks > 0) != (self.bash_target != 0)
            || u32::from(self.bash_ticks) > self.recast(Ability::WeaponBash)
        {
            return Err("Invalid Weapon Bash control timer".into());
        }
        if (self.sealed_spell == 0) != (self.sealed_target == 0)
            || self.sealed_spell != 0
                && (!registered_dark_spell(self.sealed_spell)
                    || self.recast(Ability::DarkSeal) == 0
                    || self.active(Ability::DarkSeal))
        {
            return Err("Invalid paid Dark Seal cast binding".into());
        }
        Ok(())
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        if !self.used() {
            return [0; RECORD_SIZE];
        }
        let mut bytes = [0; RECORD_SIZE];
        bytes[..4].copy_from_slice(b"DKT1");
        bytes[4..8].copy_from_slice(&1u32.to_le_bytes());
        bytes[8..16].copy_from_slice(&identity().to_le_bytes());
        for (i, timer) in self.recasts.into_iter().enumerate() {
            bytes[16 + i * 4..20 + i * 4].copy_from_slice(&timer.to_le_bytes());
        }
        for (i, timer) in self.remaining.into_iter().enumerate() {
            bytes[44 + i * 2..46 + i * 2].copy_from_slice(&timer.to_le_bytes());
        }
        bytes[60..64].copy_from_slice(&self.bash_target.to_le_bytes());
        bytes[64..66].copy_from_slice(&self.bash_ticks.to_le_bytes());
        bytes[66..68].copy_from_slice(&self.sealed_spell.to_le_bytes());
        bytes[68..72].copy_from_slice(&self.sealed_target.to_le_bytes());
        bytes
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() != RECORD_SIZE {
            return Err("Invalid Dark Knight record extent".into());
        }
        if bytes.iter().all(|byte| *byte == 0) {
            return Ok(Self::default());
        }
        if &bytes[..4] != b"DKT1"
            || bytes[4..8] != 1u32.to_le_bytes()
            || bytes[8..16] != identity().to_le_bytes()
            || bytes[58..60].iter().any(|byte| *byte != 0)
            || bytes[72..].iter().any(|byte| *byte != 0)
        {
            return Err("Unknown Dark Knight record; preserve save".into());
        }
        let state = Self {
            recasts: std::array::from_fn(|i| {
                u32::from_le_bytes(bytes[16 + i * 4..20 + i * 4].try_into().unwrap())
            }),
            remaining: std::array::from_fn(|i| {
                u16::from_le_bytes(bytes[44 + i * 2..46 + i * 2].try_into().unwrap())
            }),
            bash_target: u32::from_le_bytes(bytes[60..64].try_into().unwrap()),
            bash_ticks: u16::from_le_bytes(bytes[64..66].try_into().unwrap()),
            sealed_spell: u16::from_le_bytes(bytes[66..68].try_into().unwrap()),
            sealed_target: u32::from_le_bytes(bytes[68..72].try_into().unwrap()),
        };
        state.validate_record()?;
        Ok(state)
    }
}

fn registered_dark_spell(spell: u16) -> bool {
    use crate::spellbook::Spell;
    matches!(
        Spell::decode(spell),
        Ok(Spell::Bio | Spell::BioII | Spell::BioIII | Spell::Drain | Spell::Aspir | Spell::Stun)
    )
}

fn scale(value: u16, percent: u16) -> u16 {
    (u32::from(value) * u32::from(percent) / 100).min(u32::from(u16::MAX)) as u16
}

fn eye_max_hp(base: u16) -> u16 {
    scale(base, 85).max(u16::from(base > 0))
}

/// Flat points, not a percentage. The consumer chooses max(main, support) once.
/// Above 75 the retail tiers (LandSandBoat's own values, as these) apply.
pub fn attack_bonus_for(job: Job, level: u8) -> u16 {
    if job != Job::DarkKnight {
        return 0;
    }
    let to_75 = [(10, 10), (30, 22), (50, 35), (70, 48)]
        .into_iter()
        .filter(|(minimum, _)| level >= *minimum)
        .map(|(_, bonus)| bonus)
        .max()
        .unwrap_or(0);
    post75_traits::retail_or(id::ATTACK_BONUS, job, level, to_75)
}
pub fn attack_bonus(c: Career) -> u16 {
    attack_bonus_for(Job::DarkKnight, level(c, false))
}
/// The authored 20% per tier; above 75 continued by the retail rise.
pub fn paralysis_resistance_for(job: Job, level: u8) -> u8 {
    if job != Job::DarkKnight {
        return 0;
    }
    let base = [20, 40, 60, 75]
        .into_iter()
        .filter(|minimum| level >= *minimum)
        .count() as u8
        * 20;
    post75_traits::scaled_percent(id::RESIST_PARALYZE, job, level, base)
}
pub fn paralysis_resistance(c: Career) -> u8 {
    paralysis_resistance_for(Job::DarkKnight, level(c, false))
}
pub fn arcana_killer_for(job: Job, level: u8) -> u8 {
    if job == Job::DarkKnight && level >= 25 {
        post75_traits::scaled_percent(id::ARCANA_KILLER, job, level, 10)
    } else {
        0
    }
}
pub fn arcana_killer(c: Career) -> u8 {
    arcana_killer_for(Job::DarkKnight, level(c, false))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Levels 76-99: the retail tiers continue the families (75 holds).
    #[test]
    fn trait_tiers_continue_above_seventy_five() {
        let drk = Job::DarkKnight;
        let atk = |l| attack_bonus_for(drk, l);
        assert_eq!(
            [atk(75), atk(76), atk(83), atk(91), atk(99)],
            [48, 60, 72, 84, 96]
        );
        assert_eq!(attack_bonus(post75_traits::career_at(drk, 99)), 96);
        assert_eq!(paralysis_resistance_for(drk, 80), 80);
        assert_eq!(paralysis_resistance_for(drk, 81), 96);
        assert_eq!(paralysis_resistance(post75_traits::career_at(drk, 81)), 96);
        assert_eq!(arcana_killer_for(drk, 85), 10);
        assert_eq!(arcana_killer_for(drk, 86), 12);
        assert_eq!(arcana_killer(post75_traits::career_at(drk, 99)), 12);
        assert_eq!(attack_bonus_for(Job::Warrior, 99), 0);
    }

    fn career(job: Job, level: u8) -> Career {
        let mut career =
            Career::start_campaign_encounters(job, crate::campaign::Campaign::SanDoria).unwrap();
        if level > 50 {
            career.unlock_first_limit_break().unwrap();
            career.unlock_mountains().unwrap();
            career.unlock_crests().unwrap();
            career.unlock_clouds().unwrap();
            career.unlock_stars().unwrap();
        }
        career
            .award(
                crate::campaign::progression()
                    .unwrap()
                    .threshold(level)
                    .unwrap(),
                crate::job_content::rules_for(career).unwrap(),
            )
            .unwrap();
        career
    }
    fn ready() -> UseContext {
        UseContext {
            ready: true,
            hp: 1000,
            max_hp: 1000,
            ..Default::default()
        }
    }
    #[test]
    fn catalog_binds_pre2010_abilities_and_explicit_arcana() {
        validate_definition().unwrap();
        assert_eq!(Ability::LastResort.menu_id(), 300);
        assert_eq!(Ability::DiabolicEye.menu_id(), 306);
        assert!(Ability::decode(8).is_err());
        let catalog = crate::enemies::builtin().unwrap();
        let bomb = catalog.actor(0x010650bd).unwrap().reference;
        assert_eq!((bomb.id, bomb.revision), (7, 2));
        assert!(is_arcana(Some(bomb)));
        // A test-only binding exposes the preserved legacy revision through
        // the public actor API, retaining its canonical catalog fingerprint.
        let legacy = crate::enemies::Catalog::parse(&format!(
            "{}\nspawn 101 0xfffffff0 7 1\n",
            include_str!("../content/campaign/enemies.txt")
        ))
        .unwrap();
        assert!(is_arcana(Some(legacy.actor(0xfffffff0).unwrap().reference)));
        for actor in [0x010650f4, 0x01065143, 0x0109f00e, 0x0109f00f, 0x0109f010] {
            assert!(is_arcana(Some(catalog.actor(actor).unwrap().reference)));
        }
        // A Goblin Bombardier remains a goblin; names never infer membership.
        assert!(!is_arcana(Some(
            catalog.actor(0x01052148).unwrap().reference
        )));
        assert!(!is_arcana(Some(crate::enemies::Reference {
            fingerprint: 0,
            ..bomb
        })));
        assert!(!is_arcana(None));
        assert_eq!(attack_bonus_for(Job::DarkKnight, 29), 10);
        assert_eq!(attack_bonus_for(Job::DarkKnight, 30), 22);
        assert_eq!(attack_bonus_for(Job::DarkKnight, 75), 48);
        assert_eq!(attack_bonus_for(Job::Warrior, 75), 0);
        assert!(Merits {
            dark_seal: 6,
            ..Default::default()
        }
        .validate()
        .is_err());
        assert!(Merits {
            dark_seal: 5,
            diabolic_eye: 5,
            muted_soul: 1,
            desperate_blows: 0
        }
        .validate()
        .is_err());
    }
    #[test]
    fn refused_ability_cannot_pay_or_replace_an_existing_effect() {
        let career = career(Job::DarkKnight, 30);
        let mut state = State::default();
        assert!(state
            .begin(career, Ability::WeaponBash, ready(), Merits::default())
            .is_none());
        assert_eq!(state, State::default());
        let ctx = UseContext {
            two_handed: true,
            enemy: Some(123),
            ..ready()
        };
        let out = state
            .begin(career, Ability::WeaponBash, ctx, Merits::default())
            .unwrap();
        assert_eq!(
            (out.target, out.damage, out.stun_ticks),
            (Some(123), 50, BASH_STUN)
        );
        assert!(state.bash_stunned(123));
        let paid = state;
        assert!(state
            .begin(career, Ability::WeaponBash, ctx, Merits::default())
            .is_none());
        assert_eq!(state, paid);
        assert_eq!(State::decode(&state.encode()).unwrap(), paid);
        state.arrive();
        assert!(!state.bash_stunned(123));
        assert_eq!(
            state.recast(Ability::WeaponBash),
            paid.recast(Ability::WeaponBash)
        );
    }
    #[test]
    fn landed_hit_costs_do_not_leak_to_misses_immunity_or_full_hp_heals() {
        let career = career(Job::DarkKnight, 30);
        let mut state = State::default();
        state
            .begin(career, Ability::Souleater, ready(), Merits::default())
            .unwrap();
        state
            .begin(career, Ability::BloodWeapon, ready(), Merits::default())
            .unwrap();
        assert_eq!(
            state.landed_sacrifice(career, 1000, 0),
            Sacrifice::default()
        );
        assert_eq!(
            state.landed_sacrifice(career, 1000, 1),
            Sacrifice {
                hp_cost: 100,
                bonus_damage: 100
            }
        );
        assert_eq!(state.landed_sacrifice(career, 1, 100), Sacrifice::default());
        assert_eq!(state.landed_sacrifice(career, 2, 100).hp_cost, 1);
        assert_eq!(
            state.landed_sacrifice(career, u16::MAX, u16::MAX).hp_cost,
            6553
        );
        assert_eq!(state.blood_healing(0, 100, true), 0);
        assert_eq!(state.blood_healing(100, 0, true), 0);
        assert_eq!(state.blood_healing(100, 30, true), 30);
        assert_eq!(state.blood_healing(u16::MAX, u16::MAX, true), u16::MAX);
        assert_eq!(state.blood_healing(100, 30, false), 0);
    }
    #[test]
    fn paid_seal_is_consumed_once_and_eye_never_restores_its_hp_clamp() {
        let career = career(Job::DarkKnight, 75);
        let merits = Merits {
            dark_seal: 5,
            diabolic_eye: 5,
            ..Default::default()
        };
        let mut state = State::default();
        state
            .begin(career, Ability::DarkSeal, ready(), merits)
            .unwrap();
        assert!(!state.consume_dark_seal(career, false));
        assert!(state.active(Ability::DarkSeal));
        assert!(state.consume_dark_seal(career, true));
        assert!(!state.consume_dark_seal(career, true));
        assert_eq!(state.recast(Ability::DarkSeal), 300 * 60);
        let out = state
            .begin(career, Ability::DiabolicEye, ready(), merits)
            .unwrap();
        assert_eq!(out.hp_cost, 150);
        assert_eq!(state.max_hp(1000), 850);
        assert_eq!(state.max_hp(1), 1);
        assert_eq!(state.accuracy(career, 100, merits), 140);
        assert_eq!(state.accuracy(career, u16::MAX, merits), u16::MAX);
        let hp = ready().hp - out.hp_cost;
        state.clear_effects();
        assert_eq!((hp, state.max_hp(1000)), (850, 1000));
        assert_eq!(state.recast(Ability::DiabolicEye), 300 * 60);
        assert!(state
            .begin(career, Ability::DiabolicEye, ready(), merits)
            .is_none());
    }
    #[test]
    fn paid_registered_seal_keeps_its_exact_cast_across_reload_then_interrupts_without_refund() {
        use crate::spellbook::Spell;
        let c = career(Job::DarkKnight, 75);
        let merits = Merits {
            dark_seal: 1,
            ..Default::default()
        };
        let mut state = State::default();
        state.begin(c, Ability::DarkSeal, ready(), merits).unwrap();
        assert!(!state.mark_sealed_cast(Spell::Fire as u16, 123));
        assert!(!state.mark_sealed_cast(Spell::Drain as u16, 0));
        assert!(state.active(Ability::DarkSeal));
        assert!(state.mark_sealed_cast(Spell::Drain as u16, 123));
        let mut restored = State::decode(&state.encode()).unwrap();
        restored.validate(c, true, merits).unwrap();
        restored
            .validate_pending_seal(Some((Spell::Drain as u16, 123)))
            .unwrap();
        assert!(restored.validate_pending_seal(None).is_err());
        assert!(restored
            .validate_pending_seal(Some((Spell::Drain as u16, 124)))
            .is_err());
        assert!(restored.sealed_cast(Spell::Drain as u16, 123));
        assert!(!restored.sealed_cast(Spell::Aspir as u16, 123));
        assert!(!restored.mark_sealed_cast(Spell::Aspir as u16, 123));
        restored.clear_sealed_cast();
        assert!(!restored.sealed_cast(Spell::Drain as u16, 123));
        assert!(!restored.active(Ability::DarkSeal));
        assert_eq!(restored.recast(Ability::DarkSeal), 900 * 60);
        assert!(restored
            .begin(c, Ability::DarkSeal, ready(), merits)
            .is_none());
    }
    #[test]
    fn last_resort_merits_and_circle_apply_once_without_overflow() {
        let career = career(Job::DarkKnight, 75);
        let merits = Merits {
            muted_soul: 5,
            desperate_blows: 5,
            ..Default::default()
        };
        let mut state = State::default();
        for ability in [
            Ability::LastResort,
            Ability::Souleater,
            Ability::ArcaneCircle,
        ] {
            state.begin(career, ability, ready(), merits).unwrap();
        }
        assert_eq!(state.attack(100, 0), 115);
        assert_eq!(state.attack(u16::MAX, 0), u16::MAX);
        assert_eq!(state.defense(100, 0), 85);
        assert_eq!(state.melee_delay(career, 240, true, merits), 180);
        assert_eq!(state.melee_delay(career, 240, false, merits), 240);
        assert_eq!(state.enmity(career, 100, merits), 50);
        assert_eq!(state.physical_against_arcana(100, true), 115);
        assert_eq!(state.physical_against_arcana(100, false), 100);
        assert_eq!(state.arcana_intimidation(career, true), 25);
        assert_eq!(state.arcana_intimidation(career, false), 0);
        assert_eq!(paralysis_resistance(career), 80);
    }
    #[test]
    fn shared_special_payment_survives_travel_death_job_change_and_reload() {
        let career = career(Job::DarkKnight, 30);
        let mut state = State::default();
        assert!(state
            .begin(
                career,
                Ability::BloodWeapon,
                UseContext {
                    shared_special_recast: 1,
                    ..ready()
                },
                Merits::default()
            )
            .is_none());
        state
            .begin(career, Ability::BloodWeapon, ready(), Merits::default())
            .unwrap();
        state.arrive();
        assert!(state.active(Ability::BloodWeapon));
        let mut back = State::decode(&state.encode()).unwrap();
        state.tick(career, true);
        back.tick(career, true);
        assert_eq!(back, state);
        let paid = state.recast(Ability::BloodWeapon);
        state.reconcile(career, false, Merits::default());
        assert!(!state.active(Ability::BloodWeapon));
        assert_eq!(state.recast(Ability::BloodWeapon), paid);
        state.reconcile(
            super::tests::career(Job::Warrior, 30),
            true,
            Merits::default(),
        );
        state.retain_shared_special_recast(1);
        assert_eq!(state.recast(Ability::BloodWeapon), paid);
        state
            .validate(
                super::tests::career(Job::Warrior, 30),
                true,
                Merits::default(),
            )
            .unwrap();
    }
    #[test]
    fn save_rejects_unknown_contract_padding_and_unpaid_effects() {
        assert_eq!(State::decode(&[0; RECORD_SIZE]).unwrap(), State::default());
        assert!(State::decode(&[0; RECORD_SIZE - 1]).is_err());
        let mut state = State::default();
        state
            .begin(
                career(Job::DarkKnight, 30),
                Ability::Souleater,
                ready(),
                Merits::default(),
            )
            .unwrap();
        for index in [0, 4, 8, 58, 59, 66, 95] {
            let mut bytes = state.encode();
            bytes[index] ^= 1;
            assert!(State::decode(&bytes).is_err());
        }
        let mut bytes = state.encode();
        bytes[16 + Ability::Souleater.index() * 4..20 + Ability::Souleater.index() * 4].fill(0);
        assert!(State::decode(&bytes).is_err());
        let mut bytes = state.encode();
        bytes[60..64].copy_from_slice(&123u32.to_le_bytes());
        assert!(State::decode(&bytes).is_err());
        let mut bytes = state.encode();
        bytes[16..20].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(State::decode(&bytes).is_err());
    }
}
