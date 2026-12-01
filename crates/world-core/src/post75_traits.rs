//! Job-trait tiers from 76 to 99 for the families the per-job modules own
//! (`content/lsb/traits-99.tsv`, read by [`crate::post75::trait_rows`]).
//!
//! Two rules, the same ones `job_traits` and `job_traits_extra` follow:
//!
//! - A family whose engine magnitude is LandSandBoat's own value (Dark
//!   Knight Attack Bonus, Dual Wield, Shield Mastery TP, Dancer and Puppetmaster
//!   Evasion, the `retail_traits` families, ...) takes the table's value
//!   ([`retail`]).
//! - A family on the engine's authored scale continues its level-75
//!   magnitude by the retail rise, `value / v75` ([`scaled`], i.e.
//!   [`crate::post75::continue_trait`]); a job with no retail tier at 75 has
//!   no scale there and is not continued.
//!
//! Tiers are derived from the career's level and never saved, so no record
//! identity moves, and nothing at or below 75 changes (every row sits at 76
//! or above).
use crate::jobs::Job;

/// LandSandBoat trait ids (`traits.sql`) of the families wired here.
pub mod id {
    pub const ACCURACY_BONUS: u16 = 1;
    pub const EVASION_BONUS: u16 = 2;
    pub const ATTACK_BONUS: u16 = 3;
    pub const DEFENSE_BONUS: u16 = 4;
    pub const MAX_MP_BOOST: u16 = 8;
    pub const AUTO_REFRESH: u16 = 10;
    pub const RAPID_SHOT: u16 = 11;
    pub const STORE_TP: u16 = 14;
    pub const DUAL_WIELD: u16 = 18;
    pub const CLEAR_MIND: u16 = 24;
    pub const SHIELD_MASTERY: u16 = 25;
    pub const BEAST_KILLER: u16 = 32;
    pub const PLANTOID_KILLER: u16 = 33;
    pub const VERMIN_KILLER: u16 = 34;
    pub const LIZARD_KILLER: u16 = 35;
    pub const BIRD_KILLER: u16 = 36;
    pub const AMORPH_KILLER: u16 = 37;
    pub const AQUAN_KILLER: u16 = 38;
    pub const UNDEAD_KILLER: u16 = 39;
    pub const ARCANA_KILLER: u16 = 41;
    pub const DEMON_KILLER: u16 = 42;
    pub const DRAGON_KILLER: u16 = 43;
    pub const RESIST_SLEEP: u16 = 48;
    pub const RESIST_POISON: u16 = 49;
    pub const RESIST_PARALYZE: u16 = 50;
    pub const RESIST_BLIND: u16 = 51;
    pub const RESIST_SLOW: u16 = 59;
    pub const KICK_ATTACKS: u16 = 66;
    pub const SUBTLE_BLOW: u16 = 67;
    pub const ZANSHIN: u16 = 70;
}

/// The table value of `job`'s highest tier of `trait_id` that arrives above
/// 75 and at or below `level` (`None` at or below 75, or with no such row).
pub fn retail(trait_id: u16, job: Job, level: u8) -> Option<u16> {
    crate::post75::trait_rows()
        .iter()
        .filter(|r| r.trait_id == trait_id && r.job == job && r.level <= level)
        .max_by_key(|r| r.rank)
        .map(|r| r.value.clamp(0, i32::from(u16::MAX)) as u16)
}

/// `current` raised to the table value of `job`'s tier above 75 at `level`.
pub fn retail_or(trait_id: u16, job: Job, level: u8, current: u16) -> u16 {
    retail(trait_id, job, level).map_or(current, |v| v.max(current))
}

/// `base`, the engine's level-75 magnitude of the family for `job`,
/// continued to `level` by the retail rise and capped at `cap` (see
/// [`crate::post75::continue_trait`]); `base` itself when no tier above 75 is
/// earned or the job had no retail tier at 75.
pub fn scaled(trait_id: u16, job: Job, level: u8, base: u32, cap: u32) -> u32 {
    if level <= crate::post75::FROZEN_LEVEL || base == 0 {
        return base;
    }
    crate::post75::continue_trait(trait_id, job, 0, base, cap)
        .into_iter()
        .filter(|(at, _, _)| *at <= level)
        .map(|(_, _, value)| value)
        .next_back()
        .unwrap_or(base)
}

/// [`scaled`] for a `u8` magnitude capped at 100 (a chance or a percent).
pub fn scaled_percent(trait_id: u16, job: Job, level: u8, base: u8) -> u8 {
    scaled(trait_id, job, level, u32::from(base), 100) as u8
}

/// A campaign career of `job` at `target` (1-99), every level cap below it
/// earned (Maat's five, then the Nomad Moogle's), for the trait tests.
#[cfg(test)]
pub(crate) fn career_at(job: Job, target: u8) -> crate::jobs::Career {
    use crate::campaign;
    let mut c =
        crate::jobs::Career::start_campaign_encounters(job, campaign::Campaign::SanDoria).unwrap();
    type Unlock = fn(&mut crate::jobs::Career) -> Result<(), String>;
    let maat: [(u8, Unlock); 5] = [
        (55, crate::jobs::Career::unlock_first_limit_break),
        (60, crate::jobs::Career::unlock_mountains),
        (65, crate::jobs::Career::unlock_crests),
        (70, crate::jobs::Career::unlock_clouds),
        (75, crate::jobs::Career::unlock_stars),
    ];
    for (cap, unlock) in maat {
        if target > cap - 5 {
            unlock(&mut c).unwrap();
        }
    }
    let mut from = 75;
    for cap in campaign::POST_75_CAPS {
        if target > from {
            c.unlock_beyond(cap).unwrap();
        }
        from = cap;
    }
    let xp = campaign::progression_99()
        .unwrap()
        .threshold(target)
        .unwrap();
    let rules = crate::job_content::rules_for(c).unwrap();
    c.award(xp, rules).unwrap();
    assert_eq!(crate::melee_skills::career_level(c), target);
    c
}

/// What a level-99 character of the row's job gets from one
/// `traits-99.tsv` row (the audit in `docs/STATUS.md`).
#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Class {
    /// Applied at its level (here, in `job_traits`/`job_traits_extra`, or in
    /// the family's own module).
    Applied,
    /// Applied in the engine but the family is already at its 100% cap at 75.
    AtCap,
    /// The engine has no such family.
    NoFamily,
    /// The engine has the family, but not for this job at 75, and its scale is
    /// authored, so the tier has no engine magnitude.
    NoScale,
    /// The family exists but its consumer could not take the tier (named in
    /// [`data_only_reason`]).
    Held,
}

/// The audit of every row: which ones a level-99 character gets.
#[cfg(test)]
pub(crate) fn classify(row: &crate::post75::TraitRow) -> Class {
    use Job::*;
    let applied = |c| if c { Class::Applied } else { Class::AtCap };
    match (row.job, row.name) {
        // No engine family at all.
        (
            _,
            "crit._atk._bonus" | "crit._def._bonus" | "shield_def._bonus" | "damage_limit+"
            | "fencer" | "smite" | "tactical_guard" | "tactical_parry" | "skillchain_bonus"
            | "mag._burst_bonus" | "occult_acumen" | "divine_benison" | "stalwart_soul"
            | "stout_servant" | "tandem_blow" | "tandem_strike" | "dead_aim" | "daken"
            | "ws_damage_boost" | "blood_boon" | "resist_amnesia" | "conserve_tp",
        ) => Class::NoFamily,
        // The engine family is another job's and authored (no Ninja or
        // Paladin Max HP Boost, Ninja Subtle Blow or Corsair Recycle tier at
        // 75; Thief Treasure Hunter is an authored loot-roll percent).
        (Ninja | Paladin, "max_hp_boost")
        | (Ninja, "subtle_blow")
        | (Corsair, "recycle")
        | (Thief, "treasure_hunter_iii") => Class::NoScale,
        // Merit-bought (Strafe) or cadence-bound (Martial Arts).
        (Dragoon, "strafe") | (Monk | Puppetmaster, "martial_arts") => Class::Held,
        // Resist Slow on Summoner and Dancer has no consumer.
        (Summoner | Dancer, "resist_slow") => Class::Held,
        // Already at 100% at 75.
        (RedMage, "resist_petrify") | (Thief, "resist_gravity") | (Warrior, "resist_virus") => {
            applied(false)
        }
        (BlackMage, "clear_mind") => applied(false),
        (WhiteMage, "clear_mind") => applied(row.level < 96),
        _ => Class::Applied,
    }
}

/// Why a [`Class::Held`] row stays data only.
#[cfg(test)]
pub(crate) fn data_only_reason(row: &crate::post75::TraitRow) -> &'static str {
    match row.name {
        "strafe" => "the engine's Strafe is a merit purchase, not a level ladder",
        "martial_arts" => "the saved-round cadence validators admit 300 ticks at least",
        "resist_slow" => "nothing in the engine slows the player for that job",
        _ => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retail_and_scaled_read_only_above_seventy_five() {
        assert_eq!(retail(id::ATTACK_BONUS, Job::DarkKnight, 75), None);
        assert_eq!(retail(id::ATTACK_BONUS, Job::DarkKnight, 76), Some(60));
        assert_eq!(retail(id::ATTACK_BONUS, Job::DarkKnight, 99), Some(96));
        assert_eq!(retail_or(id::DUAL_WIELD, Job::Thief, 82, 0), 0);
        assert_eq!(retail_or(id::DUAL_WIELD, Job::Thief, 83, 0), 10);
        // Ranger Resist Poison: 60 at 75 (authored), x25/20 at 81.
        assert_eq!(scaled(id::RESIST_POISON, Job::Ranger, 75, 60, 100), 60);
        assert_eq!(scaled(id::RESIST_POISON, Job::Ranger, 80, 60, 100), 60);
        assert_eq!(scaled(id::RESIST_POISON, Job::Ranger, 81, 60, 100), 75);
        // A job with no tier at 75 is not continued.
        assert_eq!(scaled(id::SHIELD_MASTERY, Job::Warrior, 99, 10, 100), 10);
        assert_eq!(scaled(id::RESIST_SLEEP, Job::Paladin, 99, 0, 100), 0);
    }

    #[test]
    fn every_level_ninety_nine_row_is_classified() {
        let rows = crate::post75::trait_rows();
        let count = |c| rows.iter().filter(|r| classify(r) == c).count();
        for r in rows.iter().filter(|r| classify(r) == Class::Held) {
            assert!(!data_only_reason(r).is_empty(), "{r:?}");
        }
        assert_eq!(rows.len(), 222);
        assert_eq!(
            [
                count(Class::Applied),
                count(Class::AtCap),
                count(Class::NoFamily),
                count(Class::NoScale),
                count(Class::Held),
            ],
            [APPLIED, AT_CAP, NO_FAMILY, NO_SCALE, HELD]
        );
    }
    const APPLIED: usize = 85;
    const AT_CAP: usize = 5;
    const NO_FAMILY: usize = 120;
    const NO_SCALE: usize = 6;
    const HELD: usize = 6;

    /// The 28 tiers `job_traits` and `job_traits_extra` continue above 75
    /// are rows classed as applied, at the row's level.
    #[test]
    fn the_continued_ladders_are_applied_rows() {
        let mut tiers: Vec<(Job, u8)> = crate::job_traits::tables()
            .iter()
            .filter(|t| t.level > 75)
            .map(|t| (t.job, t.level))
            .collect();
        tiers.extend(
            crate::job_traits_extra::tables()
                .iter()
                .filter(|t| t.level > 75)
                .map(|t| (t.job, t.level)),
        );
        assert_eq!(tiers.len(), 28);
        for (job, level) in tiers {
            assert!(
                crate::post75::trait_rows()
                    .iter()
                    .any(|r| r.job == job && r.level == level && classify(r) == Class::Applied),
                "{job:?} {level}"
            );
        }
    }
}
