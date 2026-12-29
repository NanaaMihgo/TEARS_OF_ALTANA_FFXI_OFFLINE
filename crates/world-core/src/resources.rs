//! Host-derived resource profiles. Numerical values are authored prototype balance,
//! not retail race/job statistics. Legacy careers keep their exact fixed caps.
use crate::jobs::Career;
/// Host and disk validation share exactly the same active resource ceiling.
/// Appended job effects never alter the frozen resource curve definitions.
#[allow(clippy::too_many_arguments)] // Each is one saved source of HP or MP.
pub fn active_caps(
    career: Career,
    race: Option<crate::attributes::Race>,
    group1: crate::merits::Group1Book,
    weakness: bool,
    cursed: bool,
    dark_knight: crate::dark_knight::State,
    dark_magic: crate::dark_magic::State,
    dragoon: crate::dragoon::State,
) -> Caps {
    let mut value = crate::race_resources::apply(caps(career), career, race);
    value.hp = value
        .hp
        .saturating_add(group1.hp_bonus())
        .saturating_add(dark_magic.max_hp_bonus())
        .saturating_add(dragoon.surge_hp_bonus())
        .min(MAX_RESOURCE);
    value.hp = dark_knight.max_hp(value.hp);
    value.mp = value.mp.saturating_add(group1.mp_bonus()).min(MAX_RESOURCE);
    if weakness {
        value.hp = (value.hp / 4).max(1);
        value.mp /= 4;
    }
    crate::limit_break::crests::apply_curse(value, cursed)
}

/// The caps with what the worn expansion gear (re801), the worn kept gear
/// (re847) and the meal (`crate::meals`: a percent of the maximum up to its
/// cap, then the flat amount; a job without MP gains none) add. The live
/// world, a checkpoint and a save record all count these here: a record
/// that left one out would refuse the HP the live character has.
pub fn with_gear_and_meal(
    mut caps: Caps,
    career: Career,
    bag: crate::inventory::Bag,
    meal: crate::meals::Meal,
) -> Caps {
    let (hp, mp) = crate::expansion_gear::resources(career, bag);
    caps.hp = caps.hp.saturating_add(hp).min(MAX_RESOURCE);
    caps.mp = caps.mp.saturating_add(mp).min(MAX_RESOURCE);
    caps = crate::kept_gear::apply_resources(caps, career, bag);
    if let Some(meal) = meal.effects() {
        use crate::meals::Effects;
        caps.hp = Effects::resource(caps.hp, meal.hp_percent, meal.hp);
        if caps.mp > 0 {
            caps.mp = Effects::resource(caps.mp, meal.mp_percent, meal.mp);
        }
    }
    caps
}

#[cfg(test)]
use crate::jobs::Job;
use std::sync::OnceLock;
pub const MAX_RESOURCE: u16 = 9999;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Caps {
    pub hp: u16,
    pub mp: u16,
}
impl Caps {
    pub const LEGACY: Self = Self { hp: 100, mp: 40 };
}
// HP at level1, HP growth, MP at level1, MP growth. Job::ALL order.
/// Placeholder profile for a roster-only job, which has no authored HP/MP row
/// yet. It is deliberately the flattest shape in this table (100 HP, no MP, the
/// smallest authored growth) so it can never outclass a real job. It exists only
/// so `caps` is total; the availability gate keeps such a career out of play and
/// each job replaces this with its own authored row in its content pack.
const ROSTER_PROFILE: (u16, u16, u16, u16) = (100, 4, 0, 0);
const PROFILES: [(u16, u16, u16, u16); 6] = [
    (100, 8, 0, 0),  // Warrior
    (100, 10, 0, 0), // Monk
    (100, 4, 40, 3), // White Mage
    (100, 4, 40, 4), // Black Mage
    (100, 6, 40, 3), // Red Mage
    (100, 6, 0, 0),  // Thief
];
pub fn identity() -> u64 {
    static ID: OnceLock<u64> = OnceLock::new();
    *ID.get_or_init(|| {
        let mut bytes = b"own-job-resources-v1".to_vec();
        bytes.extend(crate::job_content::ability_identity().to_le_bytes());
        for (hp, hp_growth, mp, mp_growth) in PROFILES {
            for value in [hp, hp_growth, mp, mp_growth] {
                bytes.extend(value.to_le_bytes());
            }
        }
        bytes.extend(MAX_RESOURCE.to_le_bytes());
        bytes.iter().fold(0xcbf29ce484222325, |hash, byte| {
            (hash ^ u64::from(*byte)).wrapping_mul(0x100000001b3)
        })
    })
}
/// The authored HP/MP row for a job, or the documented placeholder for a
/// roster-only job. Never index `PROFILES` by job value: that array is the frozen
/// six and a larger id indexes past it.
fn profile(job: crate::jobs::Job) -> (u16, u16, u16, u16) {
    match job.frozen() {
        Some(slot) => PROFILES[slot],
        // An authored roster job uses its own row; an unauthored one keeps the
        // documented placeholder so its caps can never implicate a real job.
        None => crate::roster_jobs::profile(job).unwrap_or(ROSTER_PROFILE),
    }
}
/// re823: the base caps of a `job` at `level` with an optional support job
/// at half that level (rounded down, at least 1): the same base, post-75
/// and half-support formulas as [`caps`], without a career's traits. An
/// alter ego (`crate::trust`) has its own job and level but no career.
pub fn caps_for(job: crate::jobs::Job, level: u8, sub: Option<crate::jobs::Job>) -> Caps {
    let level = level.clamp(1, crate::post75::MAX_LEVEL);
    let (hp, hp_growth, mp, mp_growth) = profile(job);
    let levels = u16::from(level.min(crate::post75::FROZEN_LEVEL) - 1);
    let mut caps = Caps {
        hp: (hp + hp_growth * levels + crate::post75::hp_rise(job, level)).min(MAX_RESOURCE),
        mp: (mp
            + mp_growth * levels
            + if mp > 0 {
                crate::post75::mp_rise(job, level)
            } else {
                0
            })
        .min(MAX_RESOURCE),
    };
    if let Some(sub) = sub.filter(|s| *s != job) {
        let (hp, growth, mp, mp_growth) = profile(sub);
        let levels = u16::from((level / 2).max(1) - 1);
        caps.hp = caps
            .hp
            .saturating_add((hp + growth * levels) / 2)
            .min(MAX_RESOURCE);
        caps.mp = caps
            .mp
            .saturating_add((mp + mp_growth * levels) / 2)
            .min(MAX_RESOURCE);
    }
    caps
}
pub fn caps(career: Career) -> Caps {
    if !career.resources_enabled() {
        return Caps::LEGACY;
    }
    let job = career
        .main()
        .expect("resource rules require an active career");
    let level = career
        .progress(
            job,
            crate::job_content::rules_for(career).expect("validated resource progression"),
        )
        .expect("validated career resources")
        .level;
    let (hp, hp_growth, mp, mp_growth) = profile(job);
    // re791: the engine's own curve runs to 75; each level above adds
    // retail's per-level HP/MP for the job's grade (`post75`).
    let levels = u16::from(level.min(crate::post75::FROZEN_LEVEL) - 1);
    let mut caps = Caps {
        hp: hp + hp_growth * levels + crate::post75::hp_rise(job, level),
        mp: mp
            + mp_growth * levels
            + if mp > 0 {
                crate::post75::mp_rise(job, level)
            } else {
                0
            },
    };
    if let Some((sub, level)) = career
        .support_level_for_selected(
            crate::job_content::rules_for(career).expect("validated support rules"),
        )
        .expect("validated support level")
    {
        let (hp, growth, mp, mp_growth) = profile(sub);
        // The main job's own curve, at half: to 75, then `post75`'s rise.
        let levels = u16::from(level.min(crate::post75::FROZEN_LEVEL) - 1);
        let mp_rise = if mp > 0 {
            crate::post75::mp_rise(sub, level)
        } else {
            0
        };
        caps.hp = caps
            .hp
            .saturating_add((hp + growth * levels + crate::post75::hp_rise(sub, level)) / 2)
            .min(MAX_RESOURCE);
        caps.mp = caps
            .mp
            .saturating_add((mp + mp_growth * levels + mp_rise) / 2)
            .min(MAX_RESOURCE);
    }
    // Ordinary Max HP Boost traits raise the cap after the base and support
    // contributions. Magnitudes are authored approximations in job-traits.txt.
    caps.hp = crate::job_traits::scale_up(caps.hp, crate::job_traits::hp_boost_percent(career))
        .min(MAX_RESOURCE);
    // re795: Rune Fencer's and Geomancer's flat Max HP/MP Boost (0 for
    // every other job).
    caps.hp = caps
        .hp
        .saturating_add(crate::expansion_jobs::max_hp_bonus(career))
        .min(MAX_RESOURCE);
    if caps.mp > 0 {
        caps.mp = caps
            .mp
            .saturating_add(crate::expansion_jobs::max_mp_bonus(career))
            .min(MAX_RESOURCE);
    }
    // re788: SCH Max MP Boost (LandSandBoat's `traits`: +10% at 30) is the
    // same family; the strongest one applies.
    caps.mp = crate::job_traits::scale_up(
        caps.mp,
        crate::summoner::max_mp_percent(crate::summoner::native_level(career))
            .max(crate::retail_traits::scholar_max_mp(career)),
    )
    .min(MAX_RESOURCE);
    caps
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_job_profiles_grow_with_main_level_and_melee_jobs_have_no_mp() {
        let rules = crate::job_content::prototype().unwrap();
        for job in Job::ALL {
            let mut career = Career::start(job, rules);
            let first = caps(career);
            assert_eq!(first.hp, 100);
            assert_eq!(
                first.mp,
                if matches!(job, Job::WhiteMage | Job::BlackMage | Job::RedMage) {
                    40
                } else {
                    0
                }
            );
            career.award(100, rules).unwrap();
            let second = caps(career);
            assert!(second.hp > first.hp && second.hp <= MAX_RESOURCE);
            assert_eq!(second.mp > first.mp, first.mp != 0);
        }
    }

    #[test]
    fn max_hp_boost_tiers_raise_the_cap_after_the_base_value() {
        let progression = crate::campaign::progression().unwrap();
        let campaign = crate::campaign::Campaign::SanDoria;
        let reach = |c: &mut Career, level: u8| {
            let target = progression.threshold(level).unwrap();
            let current = progression
                .threshold(crate::melee_skills::career_level(*c))
                .unwrap();
            let rules = crate::job_content::rules_for(*c).unwrap();
            c.award(target - current, rules).unwrap();
        };
        let mut monk = Career::start_campaign_encounters(Job::Monk, campaign).unwrap();
        // Monk base HP is 100 + 10*(level-1) before any trait.
        let base = |level: u8| 100 + 10 * u16::from(level - 1);
        // Level 14 is below the first Max HP Boost tier.
        reach(&mut monk, 14);
        assert_eq!(caps(monk).hp, base(14));
        // Level 15 earns rank 1, an authored +10%.
        reach(&mut monk, 15);
        assert_eq!(caps(monk).hp, crate::job_traits::scale_up(base(15), 10));
        // Levels past 50 need the earned limit-break unlocks this campaign uses.
        monk.unlock_first_limit_break().unwrap();
        monk.unlock_mountains().unwrap();
        monk.unlock_crests().unwrap();
        monk.unlock_clouds().unwrap();
        monk.unlock_stars().unwrap();
        // Level 75 reaches rank 6 (+20%) plus Max HP Boost II (+10%).
        reach(&mut monk, 75);
        assert_eq!(
            caps(monk).hp,
            crate::job_traits::scale_up(base(75), 30).min(MAX_RESOURCE)
        );
        // A Warrior uses the shared family at its own tiers: rank 1 only at 30.
        let mut warrior = Career::start_campaign_encounters(Job::Warrior, campaign).unwrap();
        reach(&mut warrior, 29);
        assert_eq!(caps(warrior).hp, 100 + 8 * 28);
        reach(&mut warrior, 30);
        assert_eq!(
            caps(warrior).hp,
            crate::job_traits::scale_up(100 + 8 * 29, 10)
        );
    }
}
