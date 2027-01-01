//! Paid manual projectile channel. Its timing and uncertain mathematical terms
//! are explicitly authored offline policy; there is no new random stream.
use crate::{
    inventory::{Bag, Item},
    jobs::Career,
    melee_skills::{self, Skill},
    ranged_gear::{Class, Shot},
};
use glam::Vec3;
pub const SOURCE: &str = include_str!("../content/campaign/ranged-combat.txt");
pub const RECORD_SIZE: usize = 96;
pub const RECOVERY: u16 = 66;
pub fn validate_definition() -> Result<(), String> {
    if !SOURCE.lines().eq([
        "FFXI_RANGED_COMBAT 1",
        "policy RCH1 revision1 fixed96 player-manual-one-shot requires-RSK1 old-records-and-SKL1-rng-frozen no-companion-infinite-ammo no-general-NPC-ranged",
        "policy authored-payment consume-one-at-admission clear-final-Ammo paid-snapshot-no-redebit spent-on-cancel returning-no-debit release-current-stats stored-target-and-gear-no-redirect",
        "policy authored-time aim-ceil-launcher-delay-times60-div110 aftershot105-plus-ceil-ammo-delay-times60-div110 recovery66 aim-aftershot-pause-melee recovery-permits-melee pause-freeze",
        "policy cancel-move-positive-HP-damage-death-sleep-fall-target-loss-scene-or-LOS-range-loss recovery66-no-refund aftershot-retains-max-remaining cooldown-travel-clears-target-and-gear",
        "policy authored-stats attack8-plus-ranged-skill-plus-floor-STR-half accuracy-frozen-skill-conversion-plus-floor-AGI-half existing-attack-percent-modifiers no-melee-critical-DEX-or-HundredFists",
        "policy authored-damage launcher-plus-ammo-DMG throw-own-DMG combined-DMG-rank-div9 fSTR2-twice-MEL1-fSTR ratio-cap3000 positive-defender-level-penalty50-per1000 uniform-ratio-plusminus300 clamp0-3000 fuzz1000-1050",
        "policy authored-critical chance5-plus-positive-AGI-difference-div10 cap20 damage-times125-div100 no-MightyStrikes-bonus",
        "policy authored-distance optimum-bow10-crossbow8-gun6-returning4-thrown4 band-plusminus2 damage-minus75-per1000-per-excess-metre floor500 accuracy-minus5-per-excess-metre cap50 range25-launcher20-throwing",
        "policy hit-rate-shared75-clamp20-95 no-draw-on-geometry-immunity-cancel hit-roll-before-Shield-before-critical-pDIF-fuzz actual-positive-HP-damage-TP-total-delay-and-skill-gain",
        "policy ranged-Shield-only-new-adoption actual-owned-shield-native-skill-facing DEF1-proc-reduction-before-absorption no-Guard-Parry-no-borrowed-player-NPC-gear EagleEye-fixed-ability-adapter",
        "policy outgoing-Blind-Paralyze-not-applied authored-interim-selection-not-retail-immunity era-admission-unresolved incoming-EagleEye-legacy-Blind-policy-retained",
    ]) {return Err("Unknown ranged combat policy".into());}
    Ok(())
}
pub fn identity() -> u64 {
    let mut b = SOURCE.as_bytes().to_vec();
    b.extend(crate::ranged_skills::identity().to_le_bytes());
    b.extend(crate::ranged_gear::SOURCE.as_bytes());
    crate::area::fingerprint(&b)
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Phase {
    #[default]
    Idle = 0,
    Windup = 1,
    Aftershot = 2,
    Recovery = 3,
}
impl Phase {
    pub fn label(self) -> &'static str {
        match self {
            Self::Idle => "Ready",
            Self::Windup => "Aiming",
            Self::Aftershot => "Aftershot",
            Self::Recovery => "Recovery",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pending {
    pub target: u32,
    pub scene: u64,
    pub shot: Shot,
    pub start: Vec3,
    pub heading: f32,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct State {
    phase: Phase,
    remaining: u16,
    pending: Option<Pending>,
}
pub fn aim_ticks(shot: Shot) -> u16 {
    (u32::from(shot.launcher_delay) * 60).div_ceil(110).max(1) as u16
}
/// Putting the weapon back after a shot, one second whatever the weapon (as
/// LandSandBoat); [`RECOVERY`], 1.1 seconds more, follows until the next
/// shot may start. The weapon's delay is the aim's alone ([`aim_ticks`]).
pub const RETURN_TICKS: u16 = 60;
/// The longest a saved shot's aftershot may be. A shot no longer takes it
/// ([`RETURN_TICKS`]); it stands in every saved shot, and an older save may
/// be in the middle of one.
pub fn aftershot_ticks(shot: Shot) -> u16 {
    105 + (u32::from(shot.ammo_delay) * 60).div_ceil(110) as u16
}
impl State {
    pub fn idle(self) -> bool {
        self.phase == Phase::Idle
    }
    pub fn busy(self) -> bool {
        !self.idle()
    }
    pub fn aiming(self) -> bool {
        self.phase == Phase::Windup
    }
    pub fn phase(self) -> Phase {
        self.phase
    }
    pub fn remaining(self) -> u16 {
        self.remaining
    }
    pub fn pending(self) -> Option<Pending> {
        self.pending
    }
    pub fn begin(
        &mut self,
        scene: u64,
        target: u32,
        shot: Shot,
        start: Vec3,
        heading: f32,
    ) -> Result<bool, String> {
        self.begin_with_aim(scene, target, shot, start, heading, aim_ticks(shot))
    }
    pub fn begin_with_aim(
        &mut self,
        scene: u64,
        target: u32,
        shot: Shot,
        start: Vec3,
        heading: f32,
        aim: u16,
    ) -> Result<bool, String> {
        if self.busy() {
            return Ok(false);
        }
        if aim == 0
            || aim > aim_ticks(shot)
            || scene == 0
            || target == 0
            || !start.is_finite()
            || (!heading.is_finite() || heading.abs() > std::f32::consts::PI)
            || crate::ranged_gear::shot_definition(shot.range, shot.ammo)? != shot
        {
            return Err("Invalid projectile admission snapshot".into());
        }
        *self = Self {
            phase: Phase::Windup,
            remaining: aim,
            pending: Some(Pending {
                scene,
                target,
                shot,
                start,
                heading,
            }),
        };
        Ok(true)
    }
    pub fn set_aftershot(&mut self, ticks: u16) -> Result<(), String> {
        let Some(p) = self.pending else {
            return Err("Aftershot lacks its paid projectile".into());
        };
        if self.phase != Phase::Aftershot || ticks == 0 || ticks > aftershot_ticks(p.shot) {
            return Err("Invalid paid aftershot timing".into());
        }
        self.remaining = ticks;
        Ok(())
    }
    /// The caller publishes this cancellation with already-paid inventory.
    pub fn cancel(&mut self) -> bool {
        match self.phase {
            Phase::Idle | Phase::Recovery => false,
            _ => {
                let remaining = if self.phase == Phase::Aftershot {
                    self.remaining.max(RECOVERY)
                } else {
                    RECOVERY
                };
                *self = Self {
                    phase: Phase::Recovery,
                    remaining,
                    pending: None,
                };
                true
            }
        }
    }
    /// Returns the paid impact once; completion never debits inventory.
    pub fn tick(&mut self) -> Option<Pending> {
        if self.idle() {
            return None;
        }
        self.remaining = self.remaining.saturating_sub(1);
        if self.remaining > 0 {
            return None;
        }
        match self.phase {
            Phase::Windup => {
                let p = self.pending.expect("validated windup");
                self.phase = Phase::Aftershot;
                self.remaining = RETURN_TICKS;
                Some(p)
            }
            Phase::Aftershot => {
                *self = Self {
                    phase: Phase::Recovery,
                    remaining: RECOVERY,
                    pending: None,
                };
                None
            }
            _ => {
                *self = Self::default();
                None
            }
        }
    }
    pub fn validate(
        self,
        c: Career,
        b: Bag,
        scene: u64,
        skills: melee_skills::State,
    ) -> Result<(), String> {
        validate_definition()?;
        if self.idle() {
            return if self == Self::default() {
                Ok(())
            } else {
                Err("Idle projectile contains state".into())
            };
        }
        if !skills.ranged_enabled() || self.remaining == 0 {
            return Err("Projectile requires RSK1 and finite timer".into());
        }
        if let Some(p) = self.pending {
            if !matches!(self.phase, Phase::Windup | Phase::Aftershot)
                || p.scene != scene
                || p.scene == 0
                || p.target == 0
                || !p.start.is_finite()
                || (!p.heading.is_finite() || p.heading.abs() > std::f32::consts::PI)
                || crate::ranged_gear::shot(p.shot.range, p.shot.ammo, c)? != p.shot
            {
                return Err("Projectile context/gear mismatch".into());
            }
            if melee_skills::active_cap(c, p.shot.skill) == 0 {
                return Err("Paid shot has no active skill".into());
            }
            if self.remaining
                > if self.aiming() {
                    aim_ticks(p.shot)
                } else {
                    aftershot_ticks(p.shot)
                }
            {
                return Err("Projectile timer exceeds phase".into());
            }
            if p.shot.range.is_some_and(|i| {
                b.count(i) == 0 || b.loadout.get(crate::loadout::Slot::Range) != Some(i)
            }) {
                return Err("Paid launcher missing or changed".into());
            }
            let actual = b.loadout.get(crate::loadout::Slot::Ammo);
            if let Some(item) = p.shot.ammo {
                if actual != Some(item)
                    && !(p.shot.consume == Some(item) && b.count(item) == 0 && actual.is_none())
                {
                    return Err("Paid ammunition equipment changed".into());
                }
            } else if actual.is_some() {
                return Err("Paid returning weapon gained ammunition".into());
            }
        } else if self.phase != Phase::Recovery || self.remaining > aftershot_max() {
            return Err("Noncanonical projectile recovery".into());
        }
        Ok(())
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        let mut b = [0; RECORD_SIZE];
        if self.idle() {
            return b;
        }
        b[..4].copy_from_slice(b"RCH1");
        b[4..8].copy_from_slice(&1u32.to_le_bytes());
        b[8..16].copy_from_slice(&identity().to_le_bytes());
        b[16] = self.phase as u8;
        b[60..62].copy_from_slice(&self.remaining.to_le_bytes());
        if let Some(p) = self.pending {
            b[17] = u8::from(p.shot.consume.is_some());
            b[18] = p.shot.class as u8;
            b[19] = p.shot.skill as u8;
            for (at, v) in [
                (20, p.shot.range.map_or(0, |i| i as u32)),
                (24, p.shot.ammo.map_or(0, |i| i as u32)),
                (28, p.target),
            ] {
                b[at..at + 4].copy_from_slice(&v.to_le_bytes());
            }
            b[32..40].copy_from_slice(&p.scene.to_le_bytes());
            for (at, v) in [
                (40, p.start.x),
                (44, p.start.y),
                (48, p.start.z),
                (52, p.heading),
            ] {
                b[at..at + 4].copy_from_slice(&v.to_le_bytes());
            }
            b[56..58].copy_from_slice(&aim_ticks(p.shot).to_le_bytes());
            b[58..60].copy_from_slice(&aftershot_ticks(p.shot).to_le_bytes());
        }
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() != RECORD_SIZE {
            return Err("Invalid RCH1 extent".into());
        }
        if b.iter().all(|v| *v == 0) {
            return Ok(Self::default());
        }
        if &b[..4] != b"RCH1"
            || b[4..8] != 1u32.to_le_bytes()
            || b[8..16] != identity().to_le_bytes()
            || b[62..].iter().any(|v| *v != 0)
        {
            return Err("Unknown RCH1 revision/identity/padding".into());
        }
        let phase = match b[16] {
            1 => Phase::Windup,
            2 => Phase::Aftershot,
            3 => Phase::Recovery,
            _ => return Err("Unknown projectile phase".into()),
        };
        let remaining = u16::from_le_bytes(b[60..62].try_into().unwrap());
        if remaining == 0 {
            return Err("Empty projectile phase timer".into());
        }
        let pending = if phase == Phase::Recovery {
            if b[17..60].iter().any(|v| *v != 0) || remaining > aftershot_max() {
                return Err("Noncanonical recovery".into());
            }
            None
        } else {
            let word = |at| u32::from_le_bytes(b[at..at + 4].try_into().unwrap());
            let item = |at| {
                let v = word(at);
                if v == 0 {
                    Ok(None)
                } else {
                    Item::recorded(v).map(Some)
                }
            };
            let (worn, former) =
                crate::inventory::noting_former(|| Ok::<_, String>((item(20)?, item(24)?)));
            let (launcher, ammo) = worn?;
            // The weapon had another number, and other times, when this shot
            // was drawn (`crate::artifact_gear`): the shot is given up.
            if former {
                return Ok(Self::default());
            }
            let shot = crate::ranged_gear::shot_definition(launcher, ammo)?;
            let number = |at| f32::from_le_bytes(b[at..at + 4].try_into().unwrap());
            let p = Pending {
                target: word(28),
                scene: u64::from_le_bytes(b[32..40].try_into().unwrap()),
                shot,
                start: Vec3::new(number(40), number(44), number(48)),
                heading: number(52),
            };
            if b[17] != u8::from(shot.consume.is_some())
                || b[18] != shot.class as u8
                || b[19] != shot.skill as u8
                || b[56..58] != aim_ticks(shot).to_le_bytes()
                || b[58..60] != aftershot_ticks(shot).to_le_bytes()
                || p.target == 0
                || p.scene == 0
                || !p.start.is_finite()
                || (!p.heading.is_finite() || p.heading.abs() > std::f32::consts::PI)
                || remaining
                    > if phase == Phase::Windup {
                        aim_ticks(shot)
                    } else {
                        aftershot_ticks(shot)
                    }
            {
                return Err("Malformed paid projectile snapshot".into());
            }
            Some(p)
        };
        let s = Self {
            phase,
            remaining,
            pending,
        };
        if s.encode() != b {
            return Err("Noncanonical projectile encoding".into());
        }
        Ok(s)
    }
}
fn aftershot_max() -> u16 {
    crate::ranged_gear::catalog()
        .map(|rows| {
            rows.iter()
                .filter(|r| {
                    matches!(
                        r.kind,
                        crate::ranged_gear::Kind::Arrow
                            | crate::ranged_gear::Kind::Bolt
                            | crate::ranged_gear::Kind::Bullet
                    )
                })
                .map(|r| 105 + (u32::from(r.delay) * 60).div_ceil(110) as u16)
                .max()
                .unwrap_or(RECOVERY)
        })
        .unwrap_or(RECOVERY)
        .max(RECOVERY)
}

#[derive(Clone, Copy, Debug)]
pub struct Fighter {
    pub level: u8,
    pub attack: u16,
    pub accuracy: u16,
    pub strength: u16,
    pub agility: u16,
    pub damage: u16,
    pub class: Class,
    /// Percent the attack may pass the ratio's own cap by (Damage Limit+).
    pub damage_limit: u8,
}
pub fn player(s: &crate::authority::State, shot: Shot) -> Fighter {
    use crate::gear_mods::{add, Mod};
    let v = s.player_attributes();
    let strength = v.get(crate::attributes::Attribute::Strength);
    let agility = v.get(crate::attributes::Attribute::Agility);
    let skill = s
        .tactical
        .skills
        .effective(s.career, shot.skill)
        // re794: the retail Archery/Marksmanship/Throwing Skill merits.
        .saturating_add(s.merits.retail.skill_bonus(shot.skill as u8, s.career));
    let skill = Mod::weapon_skill(shot.skill).map_or(skill, |m| add(skill, s.gear(m)));
    let mut fighter = Fighter {
        level: melee_skills::career_level(s.career),
        attack: s.tactical.abilities.physical(0, 8 + skill + strength / 2),
        // Timed Surge accuracy is separate; inherited STR already feeds ATK.
        accuracy: crate::physical::skill_accuracy(skill)
            .saturating_add(agility / 2)
            .saturating_add(crate::merits::ranged_accuracy(s.career, s.merits))
            .saturating_add(s.dark_magic.stat_bonus(crate::dark_magic::Stat::Accuracy))
            .saturating_add(crate::physical::dragoon_surge_accuracy(s.career, s.dragoon)),
        strength,
        agility,
        damage: shot.damage,
        class: shot.class,
        damage_limit: s.trait_value(crate::trait_book::id::DAMAGE_LIMIT).min(100) as u8,
    };
    fighter.accuracy = fighter.accuracy.saturating_add(
        s.bard_modifiers(crate::pets::Recipient::Player)
            .ranged_accuracy,
    );
    // The kept gear's Ranged Accuracy and Ranged Attack.
    fighter.accuracy = add(fighter.accuracy, s.gear(Mod::RangedAccuracy));
    fighter.attack = add(fighter.attack, s.gear(Mod::RangedAttack));
    fighter.attack = crate::job_traits::scale_up(fighter.attack, s.side_run.valor.attack());
    // The meal's percents, up to their caps.
    if let Some(meal) = s.meal.effects() {
        use crate::meals::Effects;
        fighter.accuracy = Effects::percent(fighter.accuracy, meal.ranged_accuracy_percent);
        fighter.attack = Effects::percent(fighter.attack, meal.ranged_attack_percent);
    }
    // re799: the job point gifts' ranged bonuses and COR's Ranged Accuracy
    // Bonus type (main job at 99).
    {
        use crate::job_points::modifier as m;
        let jp = s.merits.job_points;
        fighter.attack = fighter
            .attack
            .saturating_add(jp.gift_bonus(m::RANGED_ATTACK, s.career));
        fighter.accuracy = fighter
            .accuracy
            .saturating_add(jp.gift_bonus(m::RANGED_ACCURACY, s.career))
            .saturating_add(jp.value_of("ranged_accuracy_bonus", s.career));
    }
    fighter.accuracy = s.circuits_accuracy(
        crate::pets::Target::Friendly(crate::pets::Recipient::Player),
        fighter.accuracy,
    );
    fighter
}
pub fn maximum_range(class: Class) -> f32 {
    match class {
        Class::Returning | Class::Thrown => 20.,
        _ => 25.,
    }
}
pub fn optimal_range(class: Class) -> f32 {
    match class {
        Class::Bow => 10.,
        Class::Crossbow => 8.,
        Class::Gun => 6.,
        _ => 4.,
    }
}
pub fn distance_terms(class: Class, distance: f32) -> (u16, u16) {
    let optimum = optimal_range(class);
    let excess = ((distance - optimum).abs() - 2.).max(0.);
    (
        (1000. - 75. * excess).clamp(500., 1000.) as u16,
        (5. * excess).min(50.) as u16,
    )
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Resolution {
    pub hit: bool,
    pub damage: u16,
    pub defense: Option<Skill>,
}
pub fn resolve(
    a: Fighter,
    d: crate::physical::Fighter,
    distance: f32,
    p: crate::physical::DefenseProfile,
    rng: &mut melee_skills::State,
) -> Resolution {
    resolve_with_base(a, d, distance, p, None, 0, rng)
}
/// The appended ranged WS pack supplies its complete DMG/fSTR2/WSC/fTP base.
/// Ordinary shots retain their own base and exact historical draw sequence.
pub(crate) fn resolve_weapon_skill(
    a: Fighter,
    d: crate::physical::Fighter,
    distance: f32,
    p: crate::physical::DefenseProfile,
    base: u32,
    accuracy_bonus: i16,
    rng: &mut melee_skills::State,
) -> Resolution {
    resolve_with_base(a, d, distance, p, Some(base), accuracy_bonus, rng)
}
fn resolve_with_base(
    a: Fighter,
    d: crate::physical::Fighter,
    distance: f32,
    p: crate::physical::DefenseProfile,
    base_override: Option<u32>,
    accuracy_bonus: i16,
    rng: &mut melee_skills::State,
) -> Resolution {
    resolve_ranger(
        a,
        d,
        distance,
        p,
        base_override,
        accuracy_bonus,
        Policy::default(),
        rng,
    )
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Policy {
    pub ignore_distance_accuracy: bool,
    pub ignore_positive_level: bool,
    pub eagle_eye: bool,
    /// Percent added to a critical hit's damage (Dead Aim).
    pub critical_damage: u8,
    /// Percent added from the best distance (True Shot).
    pub true_shot: u8,
}
#[allow(clippy::too_many_arguments)]
pub fn resolve_ranger(
    a: Fighter,
    d: crate::physical::Fighter,
    distance: f32,
    p: crate::physical::DefenseProfile,
    base_override: Option<u32>,
    accuracy_bonus: i16,
    policy: Policy,
    rng: &mut melee_skills::State,
) -> Resolution {
    let miss = Resolution {
        hit: false,
        damage: 0,
        defense: None,
    };
    if d.immune || !distance.is_finite() || distance > maximum_range(a.class) || distance < 0. {
        return miss;
    }
    let (mult, penalty) = distance_terms(a.class, distance);
    let accuracy =
        (i32::from(a.accuracy) + i32::from(accuracy_bonus)).clamp(0, i32::from(u16::MAX)) as u16;
    let accuracy = accuracy.saturating_sub(if policy.ignore_distance_accuracy {
        0
    } else {
        penalty
    });
    let attacker_level = if policy.ignore_positive_level {
        a.level.max(d.level)
    } else {
        a.level
    };
    if !rng.roll(melee_skills::hit_rate(
        accuracy,
        d.evasion,
        attacker_level,
        d.level,
    )) {
        return miss;
    }
    let shield = p.eligible[1]
        && p.shield.is_some_and(|(kind, _)| {
            rng.roll(crate::defensive_skills::chance(
                p.skills[1],
                accuracy,
                Some(kind),
            ))
        });
    let critical = rng.roll(
        (5 + (a
            .agility
            .saturating_sub(d.stats.get(crate::attributes::Attribute::Agility)))
            / 10)
            .min(20) as u8,
    );
    let cap = 3000 * u32::from(100 + a.damage_limit) / 100;
    let ratio = (u32::from(a.attack) * 1000 / u32::from(d.defense.max(1)))
        .saturating_sub(u32::from(d.level.saturating_sub(attacker_level)) * 50)
        .min(cap);
    let low = ratio.saturating_sub(300);
    let high = (ratio + 300).min(cap);
    let pdif = low + rng.sample_below(high - low + 1);
    let fuzz = 1000 + rng.sample_below(51);
    let base = base_override.map(u64::from).unwrap_or_else(|| {
        (i32::from(a.damage)
            + 2 * crate::physical::fstr(
                a.strength,
                d.stats.get(crate::attributes::Attribute::Vitality),
                a.damage / 9,
            ))
        .max(0) as u64
    });
    let mut damage =
        base * u64::from(pdif) / 1000 * u64::from(fuzz) / 1000 * u64::from(mult) / 1000;
    if critical {
        damage = damage * u64::from(125 + u32::from(policy.critical_damage)) / 100;
    }
    if mult == 1000 {
        damage = damage * u64::from(100 + u32::from(policy.true_shot)) / 100;
    }
    if shield {
        let (k, def) = p.shield.unwrap();
        damage = damage * u64::from(100 - crate::defensive_skills::shield_reduction(k, def)) / 100;
    }
    if policy.eagle_eye {
        damage = damage.saturating_mul(5);
    }
    Resolution {
        hit: true,
        damage: damage.min(u64::from(u16::MAX)) as u16,
        defense: shield.then_some(Skill::Shield),
    }
}

/// Incoming legacy ranged abilities already performed their hit roll. Never
/// sample Guard/Parry here, even if a caller supplies a melee profile.
pub fn shield_fixed(
    damage: u16,
    accuracy: u16,
    p: crate::physical::DefenseProfile,
    rng: &mut melee_skills::State,
) -> crate::physical::DefenseOutcome {
    if damage == 0 {
        return crate::physical::DefenseOutcome {
            damage,
            defense: None,
            shield_blocked: 0,
        };
    }
    if p.eligible[1]
        && p.shield.is_some_and(|(kind, _)| {
            rng.roll(crate::defensive_skills::chance(
                p.skills[1],
                accuracy,
                Some(kind),
            ))
        })
    {
        let (k, d) = p.shield.unwrap();
        let reduced = (u32::from(damage)
            * u32::from(100 - crate::defensive_skills::shield_reduction(k, d))
            / 100) as u16;
        crate::physical::DefenseOutcome {
            damage: reduced,
            defense: Some(Skill::Shield),
            shield_blocked: damage - reduced,
        }
    } else {
        crate::physical::DefenseOutcome {
            damage,
            defense: None,
            shield_blocked: 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn career() -> Career {
        Career::start_campaign_encounters(
            crate::jobs::Job::Warrior,
            crate::campaign::Campaign::SanDoria,
        )
        .unwrap()
    }
    fn skills() -> melee_skills::State {
        let c = career();
        let mut s = melee_skills::State::default();
        s.adopt(c, [0; 4]).unwrap();
        s.adopt_extension(c, true).unwrap();
        s.adopt_defense(c, true).unwrap();
        s.adopt_ranged(c, true).unwrap();
        s
    }
    fn item(id: u32) -> Item {
        Item::decode(id).unwrap()
    }
    fn shot() -> Shot {
        crate::ranged_gear::shot(Some(item(17152)), Some(item(17330)), career()).unwrap()
    }
    #[test]
    fn ranged_channel_exact_phases_single_release_pause_copy_cancel_and_strict_codec() {
        validate_definition().unwrap();
        let shot = shot();
        let mut s = State::default();
        assert!(s.idle());
        assert_eq!(s.encode(), [0; 96]);
        assert!(!s.cancel());
        assert!(s.begin(42, 123, shot, Vec3::ZERO, 0.).unwrap());
        let paid = s;
        assert!(!s.begin(42, 124, shot, Vec3::ZERO, 0.).unwrap());
        assert_eq!(s, paid);
        assert_eq!(s.remaining(), 197);
        assert_eq!(aftershot_ticks(shot), 171);
        assert_eq!(State::decode(&s.encode()).unwrap(), s);
        for at in (0..16).chain(62..96) {
            let mut b = s.encode();
            b[at] ^= 1;
            assert!(State::decode(&b).is_err(), "byte{at}");
        }
        for at in [16, 17, 18, 19, 56, 58] {
            let mut b = s.encode();
            b[at] ^= 128;
            assert!(State::decode(&b).is_err(), "byte{at}");
        }
        let mut bad = s.encode();
        bad[60..62].copy_from_slice(&198u16.to_le_bytes());
        assert!(State::decode(&bad).is_err());
        for _ in 1..aim_ticks(shot) {
            assert_eq!(s.tick(), None);
        }
        let before = s.encode();
        let resumed = State::decode(&before).unwrap();
        assert_eq!(resumed, s);
        assert_eq!(s.tick(), paid.pending());
        assert_eq!(s.phase(), Phase::Aftershot);
        let aftershot = s;
        for _ in 0..RETURN_TICKS {
            assert_eq!(s.tick(), None);
        }
        assert_eq!(s.phase(), Phase::Recovery);
        assert_eq!(s.remaining(), 66);
        for _ in 0..66 {
            assert_eq!(s.tick(), None);
        }
        assert!(s.idle());
        let mut cancelled = paid;
        assert!(cancelled.cancel());
        assert_eq!(cancelled.phase(), Phase::Recovery);
        assert_eq!(cancelled.remaining(), 66);
        assert!(cancelled.pending().is_none());
        let encoded = cancelled.encode();
        assert_eq!(State::decode(&encoded).unwrap(), cancelled);
        assert!(!cancelled.cancel());
        assert_eq!(cancelled.encode(), encoded);
        let mut cancelled = aftershot;
        assert!(cancelled.cancel());
        assert_eq!(cancelled.remaining(), 66);
        let mut invalid = cancelled.encode();
        invalid[60..62].copy_from_slice(&(aftershot_max() + 1).to_le_bytes());
        assert!(State::decode(&invalid).is_err());
        let mut altered = paid.encode();
        altered[8] ^= 1;
        assert!(State::decode(&altered).is_err());
        assert_ne!(identity(), crate::ranged_skills::identity());
    }
    #[test]
    fn ranged_channel_last_ammo_paid_snapshot_is_valid_without_redebit() {
        let c = career();
        let mut bag = Bag::default();
        bag.enable_loadout(c, crate::journey::Journey::Available)
            .unwrap();
        let shot = shot();
        for i in [shot.range.unwrap(), shot.ammo.unwrap()] {
            assert!(bag.add(i, 1));
        }
        assert!(bag.equip_slot(crate::loadout::Slot::Range, shot.range, c));
        assert!(bag.equip_slot(crate::loadout::Slot::Ammo, shot.ammo, c));
        bag.pay_projectile(shot.consume.unwrap()).unwrap();
        assert_eq!(bag.count(shot.ammo.unwrap()), 0);
        assert_eq!(bag.loadout.get(crate::loadout::Slot::Ammo), None);
        let mut s = State::default();
        s.begin(42, 123, shot, Vec3::ZERO, 0.).unwrap();
        s.validate(c, bag, 42, skills()).unwrap();
        let mut continued = State::decode(&s.encode()).unwrap();
        continued.validate(c, bag, 42, skills()).unwrap();
        for _ in 0..aim_ticks(shot) {
            assert_eq!(s.tick(), continued.tick());
        }
        assert_eq!(s, continued);
        assert_eq!(bag.count(shot.ammo.unwrap()), 0);
        let before = bag;
        assert!(bag.pay_projectile(shot.consume.unwrap()).is_err());
        assert_eq!(bag, before);
        assert!(s.validate(c, bag, 43, skills()).is_err());
    }
    fn pair() -> (Fighter, crate::physical::Fighter) {
        let a = Fighter {
            level: 50,
            attack: 200,
            accuracy: 400,
            strength: 50,
            agility: 50,
            damage: 100,
            class: Class::Bow,
            damage_limit: 0,
        };
        let d = crate::physical::Fighter {
            level: 50,
            stats: crate::attributes::Values([50; 7]),
            damage: 1,
            rank: 1,
            attack: 100,
            defense: 200,
            accuracy: 100,
            evasion: 0,
            staff: false,
            critical: false,
            critical_bonus: 0,
            critical_evasion: 0,
            critical_damage: 0,
            critical_defense: 0,
            damage_limit: 0,
            immune: false,
        };
        (a, d)
    }
    #[test]
    fn ranged_math_distance_level_attributes_and_guard_parry_exclusion_are_actual_damage() {
        let (a, d) = pair();
        let mut seed = skills();
        let p = crate::physical::DefenseProfile {
            skills: [200; 3],
            eligible: [true, false, true],
            ..Default::default()
        };
        let mut plain = seed;
        assert_eq!(
            resolve(a, d, 10., p, &mut seed),
            resolve(a, d, 10., Default::default(), &mut plain)
        );
        assert_eq!(seed, plain, "ranged must never roll guard or parry");
        let mut at = skills();
        while {
            let mut q = at;
            !q.roll(95)
        } {
            at.roll(100);
        }
        let mut optimal = at;
        let good = resolve(a, d, 10., Default::default(), &mut optimal);
        assert!(good.hit && good.damage > 0);
        let mut far = at;
        let bad = resolve(a, d, 25., Default::default(), &mut far);
        assert!(bad.hit);
        assert!(good.damage > bad.damage);
        let mut high = at;
        let weaker = resolve(
            Fighter { attack: 50, ..a },
            d,
            10.,
            Default::default(),
            &mut high,
        );
        assert!(good.damage > weaker.damage);
        let mut low = at;
        let levelled = resolve(
            a,
            crate::physical::Fighter { level: 60, ..d },
            10.,
            Default::default(),
            &mut low,
        );
        assert!(good.damage > levelled.damage);
        for distance in [26., f32::NAN, -1.] {
            let before = at;
            assert!(!resolve(a, d, distance, p, &mut at).hit);
            assert_eq!(at, before);
        }
        let before = at;
        assert!(
            !resolve(
                a,
                crate::physical::Fighter { immune: true, ..d },
                10.,
                p,
                &mut at
            )
            .hit
        );
        assert_eq!(at, before);
        let mut miss = at;
        while {
            let mut q = miss;
            q.roll(20)
        } {
            miss.roll(100);
        }
        let mut expected = miss;
        assert!(!expected.roll(20));
        let o = resolve(
            Fighter { accuracy: 0, ..a },
            crate::physical::Fighter { evasion: 999, ..d },
            10.,
            p,
            &mut miss,
        );
        assert!(!o.hit);
        assert_eq!(miss, expected, "miss consumes exactly hit roll");
    }
    #[test]
    fn ranged_fixed_shield_is_only_defense_and_no_proc_on_zero_or_disabled_profile() {
        let mut rng = skills();
        let p = crate::physical::DefenseProfile {
            eligible: [true, false, true],
            ..Default::default()
        };
        let old = rng;
        assert_eq!(shield_fixed(800, 200, p, &mut rng).damage, 800);
        assert_eq!(rng, old);
        assert_eq!(shield_fixed(0, 200, p, &mut rng).defense, None);
        assert_eq!(rng, old);
        let p = crate::physical::DefenseProfile {
            skills: [300; 3],
            eligible: [true, true, true],
            shield: Some((2, 8)),
            ..Default::default()
        };
        let mut found = false;
        for _ in 0..1000 {
            let mut expected = rng;
            if expected.roll(crate::defensive_skills::chance(300, 200, Some(2))) {
                let o = shield_fixed(800, 200, p, &mut rng);
                assert_eq!(o.defense, Some(Skill::Shield));
                assert_eq!(o.damage, 448);
                assert_eq!(rng, expected);
                found = true;
                break;
            }
            rng.roll(100);
        }
        assert!(found);
    }
}
