//! What a character's race does to its maximum HP and MP.
//!
//! In the original, a character's own HP and MP are the sum of a race part,
//! a main job part, a level bonus and half a support job part
//! (`content/lsb/race-resources.tsv`, `content/lsb/growth-99.tsv`).
//!
//! ENGINE-AUTHORED: the engine's job curves (`crate::resources`) are its
//! own, higher at level 1 and lower for MP later, and its monsters are
//! balanced against them. So the race enters as a ratio: the maximum of the
//! engine's curve is scaled by what the race would have in the original
//! against a Hume of the same jobs and level. A Hume keeps the engine's
//! curve as it is.
use crate::{
    attributes::Race,
    jobs::{Career, Job},
    resources::{Caps, MAX_RESOURCE},
};
use std::sync::OnceLock;

const SOURCE: &str = include_str!("../content/lsb/race-resources.tsv");

struct Table {
    /// Each race's HP and MP grade.
    races: [(usize, usize); 5],
    hp: [[u32; 4]; 7],
    /// In tenths.
    mp: [[u32; 3]; 7],
}

fn parse(source: &str) -> Result<Table, String> {
    let mut lines = source.lines().filter(|l| !l.starts_with('#'));
    if lines.next() != Some("FFXI_RACE_RESOURCES 1") {
        return Err("Unknown race resource definition".into());
    }
    let mut out = Table {
        races: [(0, 0); 5],
        hp: [[0; 4]; 7],
        mp: [[0; 3]; 7],
    };
    let grade = |g: &str| -> Result<usize, String> {
        match g.as_bytes() {
            [b @ b'a'..=b'g'] => Ok(usize::from(b - b'a')),
            _ => Err(format!("Unknown race resource grade {g}")),
        }
    };
    let number = |v: &str| -> Result<u32, String> {
        v.parse()
            .ok()
            .filter(|n| *n <= 200)
            .ok_or_else(|| format!("Invalid race resource value {v}"))
    };
    const RACES: [&str; 5] = ["hume", "elvaan", "tarutaru", "mithra", "galka"];
    let (mut races, mut hp, mut mp) = (0, 0, 0);
    for line in lines {
        match line.split('\t').collect::<Vec<_>>()[..] {
            ["race", race, h, m] if RACES.get(races) == Some(&race) => {
                out.races[races] = (grade(h)?, grade(m)?);
                races += 1;
            }
            ["hp", g, a, b, c, d] if grade(g)? == hp => {
                out.hp[hp] = [number(a)?, number(b)?, number(c)?, number(d)?];
                hp += 1;
            }
            ["mp", g, a, b, c] if grade(g)? == mp => {
                out.mp[mp] = [number(a)?, number(b)?, number(c)?];
                mp += 1;
            }
            _ => return Err("Unknown race resource row".into()),
        }
    }
    if (races, hp, mp) != (5, 7, 7) {
        return Err("Incomplete race resource definition".into());
    }
    Ok(out)
}

fn table() -> &'static Table {
    static DATA: OnceLock<Table> = OnceLock::new();
    DATA.get_or_init(|| parse(SOURCE).expect("bundled race resources"))
}

pub fn validate_definition() -> Result<(), String> {
    parse(SOURCE).map(|_| ())
}

fn hp_part(grade: usize, level: u32) -> u32 {
    let [base, first, more, late] = table().hp[grade];
    base + first * (level.min(60) - 1)
        + more * (level.min(60).saturating_sub(30))
        + late * (level.min(75).saturating_sub(60))
}
/// In tenths.
fn mp_part(grade: usize, level: u32) -> u32 {
    let [base, first, late] = table().mp[grade];
    base + first * (level.min(60) - 1) + late * (level.min(75).saturating_sub(60))
}

/// The original's own HP, and MP in tenths, of a character without gear,
/// merits or traits.
fn original(race: Race, job: Job, level: u8, sub: Option<(Job, u8)>) -> (u32, u32) {
    let (race_hp, race_mp) = table().races[race as usize - 1];
    let (job_hp, job_mp) = crate::post75::grades(job);
    let l = u32::from(level.max(1));
    let mut hp = hp_part(race_hp, l)
        + hp_part(job_hp, l)
        + u32::from(crate::post75::hp_rise(job, level))
        + 2 * (l.saturating_sub(10) + l.min(60).saturating_sub(50));
    let mut mp = job_mp.map_or(0, |g| {
        mp_part(race_mp, l) + mp_part(g, l) + 10 * u32::from(crate::post75::mp_rise(job, level))
    });
    if let Some((sub, level)) = sub.filter(|(_, l)| *l > 0) {
        let (sub_hp, sub_mp) = crate::post75::grades(sub);
        let l = u32::from(level);
        hp += (hp_part(sub_hp, l)
            + u32::from(crate::post75::hp_rise(sub, level))
            + l.min(30).saturating_sub(10)
            + l.saturating_sub(30))
            / 2;
        if let Some(g) = sub_mp {
            // A main job without MP takes its race's part from the support
            // job's level.
            let race = if job_mp.is_none() {
                mp_part(race_mp, l)
            } else {
                0
            };
            mp += (race + mp_part(g, l) + 10 * u32::from(crate::post75::mp_rise(sub, level))) / 2;
        }
    }
    (hp, mp)
}

/// `caps` as a character of `race` with these jobs and levels has them.
pub fn scale(caps: Caps, race: Race, job: Job, level: u8, sub: Option<(Job, u8)>) -> Caps {
    let (hp, mp) = original(race, job, level, sub);
    let (hume_hp, hume_mp) = original(Race::Hume, job, level, sub);
    let part = |value: u16, own: u32, hume: u32| {
        if value == 0 || hume == 0 {
            return value;
        }
        ((u32::from(value) * own + hume / 2) / hume).clamp(1, u32::from(MAX_RESOURCE)) as u16
    };
    Caps {
        hp: part(caps.hp, hp, hume_hp),
        mp: part(caps.mp, mp, hume_mp),
    }
}

/// [`scale`] for the player's own jobs; unchanged for a character without a
/// recorded race or without the job resource rules.
pub fn apply(caps: Caps, career: Career, race: Option<Race>) -> Caps {
    let Some(race) = race.filter(|r| *r != Race::Hume && career.resources_enabled()) else {
        return caps;
    };
    let Some((job, rules)) = career
        .main()
        .zip(crate::job_content::rules_for(career).ok())
    else {
        return caps;
    };
    let Ok(progress) = career.progress(job, rules) else {
        return caps;
    };
    let sub = career.support_level_for_selected(rules).ok().flatten();
    scale(caps, race, job, progress.level, sub)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// BG-Wiki's race pages, level 1: HP and MP of a Hume, an Elvaan and a
    /// Tarutaru differ by their race alone.
    #[test]
    fn the_races_differ_at_level_one_as_bg_wiki_lists_them() {
        let wiki = [
            (Race::Hume, 28, 18),
            (Race::Elvaan, 30, 16),
            (Race::Tarutaru, 24, 24),
        ];
        for (race, hp, mp) in wiki {
            let (h, m) = table().races[race as usize - 1];
            assert_eq!(hp_part(h, 1) + 14, hp, "{race:?}");
            assert_eq!(mp_part(m, 1) / 10 + 8, mp, "{race:?}");
        }
        // Its Mithra page gives the race's part alone.
        let (h, m) = table().races[Race::Mithra as usize - 1];
        assert_eq!((hp_part(h, 1), mp_part(m, 1) / 10), (14, 10));
    }

    /// The original's totals at 75 by hand: a Hume Warrior with no support
    /// job, and the races around it.
    #[test]
    fn the_original_totals_add_race_job_and_level() {
        let hp = |race| original(race, Job::Warrior, 75, None).0;
        // 14 + 6*59 + 3*15 = 413; 17 + 8*59 + 30 + 3*15 = 564; (65 + 10) * 2.
        assert_eq!(hp(Race::Hume), 413 + 564 + 150);
        // 19 + 9*59 + 30 + 45.
        assert_eq!(hp(Race::Galka), 625 + 564 + 150);
        // 10 + 3*59 + 2*15.
        assert_eq!(hp(Race::Tarutaru), 217 + 564 + 150);
        let mp = |race| original(race, Job::WhiteMage, 75, None).1;
        assert_eq!(mp(Race::Hume), 2470 + 3080);
        assert_eq!(mp(Race::Tarutaru), 4300 + 3080);
        assert_eq!(mp(Race::Galka), 4 * 10 + 295 + 150 + 3080);
        assert_eq!(original(Race::Tarutaru, Job::Warrior, 75, None).1, 0);
    }

    /// Every race, job and level: a Hume keeps the engine's curve, a Galka
    /// has the most HP and a Tarutaru the least, the other way round for MP,
    /// and a job without MP gets none.
    #[test]
    fn every_race_scales_every_job() {
        for job in Job::ALL {
            for level in [1, 10, 37, 75, 99] {
                let sub = Some((Job::WhiteMage, (level / 2).max(1))).filter(|s| s.0 != job);
                let caps = crate::resources::caps_for(job, level, sub.map(|s| s.0));
                let by = |r| scale(caps, r, job, level, sub);
                assert_eq!(by(Race::Hume), caps);
                assert_eq!(by(Race::Mithra), caps);
                assert!(by(Race::Galka).hp > by(Race::Elvaan).hp);
                assert!(by(Race::Elvaan).hp > caps.hp);
                assert!(by(Race::Tarutaru).hp < caps.hp);
                assert!(by(Race::Tarutaru).mp > caps.mp);
                assert!(by(Race::Elvaan).mp < caps.mp);
                assert!(by(Race::Galka).mp < by(Race::Elvaan).mp);
                assert!(by(Race::Galka).mp > 0);
            }
        }
        let none = Caps { hp: 100, mp: 0 };
        assert_eq!(scale(none, Race::Tarutaru, Job::Monk, 1, None).mp, 0);
        assert!(parse(&SOURCE.replace("race\tgalka", "race\tother")).is_err());
        assert!(parse("FFXI_RACE_RESOURCES 1\n").is_err());
        validate_definition().unwrap();
    }
}
