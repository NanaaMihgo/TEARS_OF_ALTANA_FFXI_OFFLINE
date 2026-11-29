//! Additive katana/great-katana grades, earned proficiency and derived WS.
//! Frozen skill indices and identities remain unchanged. NIN/SAM access is
//! owned by their future job packs; authoring grades never enables either job.
use crate::{
    jobs::{Career, Job},
    melee_skills::Skill,
    weapon_skills::{Definition, Id, TpAxis},
};

pub const SOURCE: &str = include_str!("../content/campaign/blade-skills.txt");
pub const RECORD_SIZE: usize = 32;
pub const FAMILIES: [Skill; 2] = [Skill::Katana, Skill::GreatKatana];
pub const WEAPON_SKILLS: [Id; 4] = [
    Id::KatanaInitiate,
    Id::KatanaAdept,
    Id::GreatKatanaInitiate,
    Id::GreatKatanaAdept,
];
const LABELS: [&str; 4] = [
    "Katana Initiation",
    "Katana Adept",
    "Great Katana Initiation",
    "Great Katana Adept",
];
const DEFINITIONS: [Definition; 4] = [
    damage(1, [300, 300, 0, 0, 0, 0, 0], [1000, 1500, 2000]),
    damage(2, [300, 300, 0, 0, 0, 0, 0], [1500, 1750, 2000]),
    damage(1, [500, 0, 0, 0, 0, 0, 0], [1500, 1750, 2000]),
    damage(2, [500, 0, 0, 0, 0, 0, 0], [1750, 2000, 2250]),
];
const fn damage(hits: u8, wsc: [u16; 7], ftp: [u16; 3]) -> Definition {
    Definition {
        hits,
        tp_axis: TpAxis::Damage,
        effect: None,
        wsc,
        ftp,
        accuracy: [0; 3],
    }
}
pub fn identity() -> u64 {
    crate::area::fingerprint(SOURCE.as_bytes())
}
pub fn index(skill: Skill) -> Option<usize> {
    FAMILIES.iter().position(|candidate| *candidate == skill)
}
pub fn rank(job: Job, skill: Skill) -> Option<&'static str> {
    match (job, skill) {
        (Job::Ninja, Skill::Katana) => Some("A-"),
        (Job::Samurai, Skill::GreatKatana) => Some("A+"),
        _ => None,
    }
}
pub fn cap(job: Job, level: u8, skill: Skill) -> u16 {
    rank(job, skill).map_or(0, |grade| crate::melee_skills::grade_cap(grade, level))
}
pub fn active_cap(career: Career, skill: Skill) -> u16 {
    let main = career.main().map_or(0, |job| {
        cap(job, crate::melee_skills::career_level(career), skill)
    });
    let support = crate::job_content::rules_for(career)
        .ok()
        .and_then(|rules| career.support_level_for_selected(rules).ok())
        .flatten()
        .map_or(0, |(job, level)| cap(job, level, skill));
    main.max(support)
}
pub fn ws_index(id: Id) -> Option<usize> {
    WEAPON_SKILLS.iter().position(|candidate| *candidate == id)
}
pub fn ws_from_id(id: u16) -> Option<Id> {
    WEAPON_SKILLS
        .into_iter()
        .find(|candidate| candidate.id() == id)
}
pub fn ws_label(id: Id) -> &'static str {
    LABELS[ws_index(id).expect("blade WS")]
}
pub fn ws_family(id: Id) -> Skill {
    FAMILIES[ws_index(id).expect("blade WS") / 2]
}
pub fn ws_threshold(id: Id) -> u16 {
    if ws_index(id).expect("blade WS").is_multiple_of(2) {
        5
    } else {
        125
    }
}
pub fn ws_definition(id: Id) -> &'static Definition {
    &DEFINITIONS[ws_index(id).expect("blade WS")]
}
pub fn ws_permitted(id: Id, job: Job) -> bool {
    cap(job, 75, ws_family(id)) > 0
}
pub fn validate_definition() -> Result<(), String> {
    let lines: Vec<_> = SOURCE
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .collect();
    if lines.len() != 10 || lines[..6] != [
        "FFXI_BLADE_SKILLS 1",
        "record BSK1 revision1 fixed32 two-deci-skills no-rng preserve-SKL1-SKX1-DEF1-RSK1",
        "rank nin katana A-", "rank sam greatkatana A+",
        "policy native-or-earned-support shared-frozen-cap-curves no-default-grade no-job-access-grant",
        "policy training-positive-ordinary-hits target-level-cap shared-SKL1-roll50 gain1-5-tenths no-WS-skillups",
    ] { return Err("Unknown blade skill definition".into()); }
    for (i, id) in WEAPON_SKILLS.into_iter().enumerate() {
        let d = ws_definition(id);
        let stats = ["STR", "DEX", "VIT", "AGI", "INT", "MND", "CHR"]
            .into_iter()
            .zip(d.wsc)
            .filter(|(_, value)| *value > 0)
            .map(|(name, value)| format!("{name}{value}"))
            .collect::<Vec<_>>()
            .join(" ");
        let expected = format!(
            "ws {} {} {} {} hits{} damageTP {} fTP{}-{}-{}",
            42070 + i,
            ws_label(id).replace(' ', "_"),
            ws_family(id).key(),
            ws_threshold(id),
            d.hits,
            stats,
            d.ftp[0],
            d.ftp[1],
            d.ftp[2]
        );
        if id.id() != 42070 + i as u16 || lines[6 + i] != expected {
            return Err("Blade WS definition differs from runtime".into());
        }
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Progress {
    pub(crate) enabled: bool,
    pub(crate) values: [u16; 2],
}
impl Progress {
    pub fn enabled(self) -> bool {
        self.enabled
    }
    pub fn raw(self, skill: Skill) -> u16 {
        index(skill).map_or(0, |i| self.values[i])
    }
    pub fn validate(self, career: Career, predecessor: bool) -> Result<(), String> {
        if !self.enabled {
            return if self == Self::default() {
                Ok(())
            } else {
                Err("Disabled blade skills contain progress".into())
            };
        }
        if !predecessor || !crate::campaign::nation_play(career.campaign()) {
            return Err("BSK1 requires campaign melee progression".into());
        }
        let rules = crate::job_content::rules_for(career)?;
        for skill in FAMILIES {
            let maximum = Job::ROSTER
                .into_iter()
                .map(|job| {
                    career
                        .progress(job, rules)
                        .map(|p| cap(job, p.level, skill))
                })
                .collect::<Result<Vec<_>, _>>()?
                .into_iter()
                .max()
                .unwrap_or(0)
                * 10;
            if self.raw(skill) > maximum {
                return Err("Blade proficiency exceeds every earned job cap".into());
            }
        }
        Ok(())
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        let mut bytes = [0; RECORD_SIZE];
        if !self.enabled {
            return bytes;
        }
        bytes[..4].copy_from_slice(b"BSK1");
        bytes[4..8].copy_from_slice(&1u32.to_le_bytes());
        bytes[8..16].copy_from_slice(&identity().to_le_bytes());
        for (i, value) in self.values.into_iter().enumerate() {
            bytes[16 + 2 * i..18 + 2 * i].copy_from_slice(&value.to_le_bytes());
        }
        bytes
    }
    pub fn decode(bytes: &[u8], career: Career, predecessor: bool) -> Result<Self, String> {
        if bytes.len() != RECORD_SIZE {
            return Err("Invalid blade skill extent".into());
        }
        if bytes.iter().all(|byte| *byte == 0) {
            return Ok(Self::default());
        }
        if &bytes[..4] != b"BSK1"
            || bytes[4..8] != 1u32.to_le_bytes()
            || bytes[8..16] != identity().to_le_bytes()
            || bytes[20..].iter().any(|byte| *byte != 0)
        {
            return Err("Unknown blade skill revision/source/reserved bytes".into());
        }
        let value = Self {
            enabled: true,
            values: std::array::from_fn(|i| {
                u16::from_le_bytes(bytes[16 + 2 * i..18 + 2 * i].try_into().unwrap())
            }),
        };
        value.validate(career, predecessor)?;
        Ok(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn career(job: Job, level: u8) -> Career {
        let mut career =
            Career::start_campaign_encounters(job, crate::campaign::Campaign::SanDoria).unwrap();
        let rules = crate::job_content::rules_for(career).unwrap();
        career
            .award(
                crate::campaign::progression()
                    .unwrap()
                    .threshold(level)
                    .unwrap(),
                rules,
            )
            .unwrap();
        career
    }
    #[test]
    fn blade_skills_append_after_every_frozen_index_and_keep_record_extents() {
        assert_eq!(&Skill::EVERY[..17], &Skill::LEGACY);
        for (index, (skill, id)) in Skill::LEGACY
            .into_iter()
            .zip([1, 2, 3, 11, 12, 29, 4, 5, 6, 7, 8, 28, 30, 31, 25, 26, 27])
            .enumerate()
        {
            assert_eq!(skill as u8, id);
            assert_eq!(skill.index(), index);
        }
        assert_eq!(Skill::Katana.index(), 17);
        assert_eq!(Skill::GreatKatana.index(), 18);
        assert_eq!(crate::melee_skills::RECORD_SIZE, 256);
        assert_eq!(crate::extra_skills::RECORD_SIZE, 256);
        assert_eq!(crate::defensive_skills::RECORD_SIZE, 64);
        assert_eq!(crate::ranged_skills::RECORD_SIZE, 64);
        assert_eq!(
            crate::melee_skills::identity(),
            crate::area::fingerprint(crate::melee_skills::SOURCE.as_bytes())
        );
        for job in Job::ROSTER {
            for skill in FAMILIES {
                assert_eq!(
                    crate::roster_ranks::grade(job, skill),
                    None,
                    "BSK grades never index RRK1"
                );
                assert_eq!(
                    crate::melee_skills::cap(job, 75, skill),
                    cap(job, 75, skill)
                );
            }
        }
    }
    #[test]
    fn blade_skills_grade_only_the_authored_future_jobs_and_never_enable_them() {
        validate_definition().unwrap();
        assert_eq!(cap(Job::Ninja, 75, Skill::Katana), 269);
        assert_eq!(cap(Job::Samurai, 75, Skill::GreatKatana), 276);
        for job in Job::ROSTER {
            for skill in FAMILIES {
                if !matches!(
                    (job, skill),
                    (Job::Ninja, Skill::Katana) | (Job::Samurai, Skill::GreatKatana)
                ) {
                    assert_eq!(cap(job, 75, skill), 0);
                }
            }
        }
        // Ninja, Samurai and Bard are admitted by their complete packs, not
        // by these foundation grades or stock.
        assert!(crate::job_access::enabled(Job::Ninja));
        assert!(crate::job_access::enabled(Job::Samurai));
        assert!(crate::job_access::enabled(Job::Bard));
    }
    #[test]
    fn blade_skills_record_preserves_earned_progress_and_rejects_invalid_contexts() {
        let c = career(Job::Ninja, 30);
        let progress = Progress {
            enabled: true,
            values: [cap(Job::Ninja, 30, Skill::Katana) * 10, 0],
        };
        let bytes = progress.encode();
        assert_eq!(Progress::decode(&bytes, c, true).unwrap(), progress);
        assert!(Progress::decode(&bytes, c, false).is_err());
        assert!(Progress::decode(&bytes, career(Job::Ninja, 1), true).is_err());
        for at in [0, 4, 8, 20, 31] {
            let mut bad = bytes;
            bad[at] ^= 1;
            assert!(Progress::decode(&bad, c, true).is_err());
        }
        assert!(Progress::decode(&bytes[..31], c, true).is_err());
        assert_eq!(
            Progress::decode(&[0; RECORD_SIZE], c, false).unwrap(),
            Progress::default()
        );
    }
    #[test]
    fn blade_skills_training_uses_the_existing_stream_and_stays_target_capped() {
        let c = career(Job::Ninja, 30);
        let mut state = crate::melee_skills::State::default();
        state.adopt(c, [0; 4]).unwrap();
        state.adopt_extension(c, true).unwrap();
        let old_skl = state.encode();
        let old_skx = state.encode_extension();
        assert!(state.adopt_blades(c, true).unwrap());
        assert_eq!(
            state.encode(),
            old_skl,
            "adoption grants no proficiency or RNG draws"
        );
        assert_eq!(state.encode_extension(), old_skx);
        let untouched = state;
        assert_eq!(state.train(c, Skill::GreatKatana, 30), 0);
        assert_eq!(state, untouched, "a nonnative family must consume no roll");
        for _ in 0..2000 {
            state.train(c, Skill::Katana, 1);
        }
        assert_eq!(
            state.raw(Skill::Katana),
            cap(Job::Ninja, 1, Skill::Katana) * 10
        );
        let capped = state;
        assert_eq!(state.train(c, Skill::Katana, 1), 0);
        assert_eq!(state, capped, "target cap refuses without RNG mutation");
        let saved = state.encode_blades();
        let mut restored = crate::melee_skills::State::decode(&state.encode(), c).unwrap();
        restored
            .restore_extension(&state.encode_extension(), c)
            .unwrap();
        restored.restore_blades(&saved, c).unwrap();
        assert_eq!(restored, state);
        for _ in 0..50 {
            assert_eq!(
                state.train(c, Skill::Katana, 30),
                restored.train(c, Skill::Katana, 30)
            );
        }
        assert_eq!(state, restored);
        for _ in 0..2000 {
            state.train(c, Skill::Katana, 30);
        }
        assert_eq!(
            state.raw(Skill::Katana),
            cap(Job::Ninja, 30, Skill::Katana) * 10
        );
        state.validate(c).unwrap();
        assert_eq!(state.raw(Skill::GreatKatana), 0);
    }
}
