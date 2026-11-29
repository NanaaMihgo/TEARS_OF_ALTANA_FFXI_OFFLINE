//! Separately adopted ranged proficiency. Historical tables establish native
//! eligibility; uncertain proc/cone/damage details are explicit offline policy.
use crate::{
    jobs::{Career, Job},
    melee_skills::Skill,
};
pub const SOURCE: &str = include_str!("../content/campaign/ranged-skills.txt");
pub const RECORD_SIZE: usize = 64;
pub fn validate_definition() -> Result<(), String> {
    if !SOURCE.lines().filter(|l|!l.starts_with('#')).eq([
        "FFXI_RANGED_SKILLS 1",
        "skill archery D -- -- -- D C-",
        "skill marksmanship D -- -- -- -- C+",
        "skill throwing D E E D F D",
        "policy RSK1 revision1 fixed64 requires-SKL1-ATS1-MEL1-SKX1-DEF1 zero-new-progress preserve-old-bytes-and-shared-SKL1-stream no-grants",
        "policy native-and-earned-support-max frozen-old-grades DEF1-independent-C-minus-F-curves activation-positive-HP-damage-training old-target-cap-gain-policy",
    ]) {return Err("Unknown ranged skills policy".into());}
    Ok(())
}
pub fn identity() -> u64 {
    let mut b = SOURCE.as_bytes().to_vec();
    b.extend(crate::melee_skills::identity().to_le_bytes());
    b.extend(crate::physical::identity().to_le_bytes());
    b.extend(crate::extra_skills::identity().to_le_bytes());
    b.extend(crate::defensive_skills::identity().to_le_bytes());
    b.extend(crate::ranged_combat::SOURCE.as_bytes());
    crate::area::fingerprint(&b)
}
pub fn rank(job: Job, skill: Skill) -> Option<&'static str> {
    if job.frozen().is_none() {
        return crate::roster_ranks::grade(job, skill);
    }
    match (job, skill) {
        (Job::Warrior, Skill::Archery | Skill::Marksmanship | Skill::Throwing)
        | (Job::RedMage, Skill::Archery)
        | (Job::BlackMage | Job::Thief, Skill::Throwing) => Some("D"),
        (Job::Monk | Job::WhiteMage, Skill::Throwing) => Some("E"),
        (Job::RedMage, Skill::Throwing) => Some("F"),
        (Job::Thief, Skill::Archery) => Some("C-"),
        (Job::Thief, Skill::Marksmanship) => Some("C+"),
        _ => None,
    }
}
pub fn cap(job: Job, level: u8, skill: Skill) -> u16 {
    rank(job, skill).map_or(0, |r| crate::defensive_skills::grade_cap(r, level))
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Progress {
    pub enabled: bool,
    pub values: [u16; 3],
}
impl Progress {
    pub fn validate(self, c: Career, ready: bool) -> Result<(), String> {
        validate_definition()?;
        if !self.enabled {
            return if self == Self::default() {
                Ok(())
            } else {
                Err("Disabled ranged skills contain progress".into())
            };
        }
        if !ready || !crate::campaign::nation_play(c.campaign()) {
            return Err("RSK1 requires campaign SKL1/SKX1".into());
        }
        for (i, skill) in Skill::RANGED.into_iter().enumerate() {
            let max = Job::ROSTER
                .into_iter()
                .map(|j| {
                    c.progress(j, crate::job_content::rules_for(c).unwrap())
                        .map(|p| cap(j, p.level, skill))
                })
                .collect::<Result<Vec<_>, _>>()?
                .into_iter()
                .max()
                .unwrap_or(0)
                * 10;
            if self.values[i] > max {
                return Err("Ranged skill exceeds earned career caps".into());
            }
        }
        Ok(())
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        let mut b = [0; RECORD_SIZE];
        if !self.enabled {
            return b;
        }
        b[..4].copy_from_slice(b"RSK1");
        b[4..8].copy_from_slice(&1u32.to_le_bytes());
        b[8..16].copy_from_slice(&identity().to_le_bytes());
        let mut count = 0usize;
        for (s, v) in Skill::RANGED.into_iter().zip(self.values) {
            if v > 0 {
                let at = 32 + count * 4;
                b[at..at + 2].copy_from_slice(&(s as u16).to_le_bytes());
                b[at + 2..at + 4].copy_from_slice(&v.to_le_bytes());
                count += 1;
            }
        }
        b[16..18].copy_from_slice(&(count as u16).to_le_bytes());
        b
    }
    pub fn decode(b: &[u8], c: Career, ready: bool) -> Result<Self, String> {
        if b.len() != RECORD_SIZE {
            return Err("Invalid ranged skill extent".into());
        }
        if b.iter().all(|v| *v == 0) {
            return Ok(Self::default());
        }
        let count = usize::from(u16::from_le_bytes(b[16..18].try_into().unwrap()));
        if &b[..4] != b"RSK1"
            || b[4..8] != 1u32.to_le_bytes()
            || b[8..16] != identity().to_le_bytes()
            || count > 3
            || b[18..32].iter().any(|v| *v != 0)
            || b[32 + count * 4..].iter().any(|v| *v != 0)
        {
            return Err("Unknown ranged skill revision/identity/padding".into());
        }
        let mut p = Self {
            enabled: true,
            ..Self::default()
        };
        let mut previous = 0;
        for n in 0..count {
            let at = 32 + n * 4;
            let id = u16::from_le_bytes(b[at..at + 2].try_into().unwrap());
            let v = u16::from_le_bytes(b[at + 2..at + 4].try_into().unwrap());
            let i = Skill::RANGED
                .iter()
                .position(|s| *s as u16 == id)
                .ok_or("Unknown ranged skill ID")?;
            if id <= previous || v == 0 {
                return Err("Unsorted/empty ranged skill entry".into());
            }
            p.values[i] = v;
            previous = id;
        }
        p.validate(c, ready)?;
        Ok(p)
    }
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
    fn skills(c: Career) -> crate::melee_skills::State {
        let mut s = crate::melee_skills::State::default();
        s.adopt(c, [0; 4]).unwrap();
        s.adopt_extension(c, true).unwrap();
        s.adopt_defense(c, true).unwrap();
        s
    }
    #[test]
    fn ranged_skills_all_six_native_ranks_and_separate_earned_training() {
        validate_definition().unwrap();
        for (job, expected) in Job::ALL.into_iter().zip([
            [210, 210, 210],
            [0, 0, 200],
            [0, 0, 200],
            [0, 0, 210],
            [210, 0, 189],
            [220, 230, 210],
        ]) {
            assert_eq!(Skill::RANGED.map(|s| cap(job, 75, s)), expected, "{job:?}");
        }
        assert_eq!(Skill::RANGED.map(|s| s as u8), [25, 26, 27]);
        for (job, skill) in [
            (Job::Warrior, Skill::Archery),
            (Job::Thief, Skill::Marksmanship),
            (Job::BlackMage, Skill::Throwing),
        ] {
            let c = career(job, 50);
            let mut s = skills(c);
            let before = s;
            assert_eq!(s.train(c, skill, 50), 0);
            assert_eq!(s, before);
            s.adopt_ranged(c, true).unwrap();
            for _ in 0..1000 {
                s.train(c, skill, 1);
            }
            assert_eq!(s.raw(skill), cap(job, 1, skill) * 10);
            let before = s;
            assert_eq!(s.train(c, skill, 1), 0);
            assert_eq!(s, before);
            for _ in 0..100 {
                s.train(c, skill, 50);
            }
            assert!(s.raw(skill) > cap(job, 1, skill) * 10);
            s.validate(c).unwrap();
        }
    }
    #[test]
    fn ranged_skills_adoption_and_strict_codec_freeze_old_records_and_rng() {
        let c = career(Job::Thief, 75);
        let mut s = skills(c);
        let old = s;
        assert!(s.adopt_ranged(c, false).is_err());
        assert_eq!(s, old);
        s.adopt_ranged(c, true).unwrap();
        assert_eq!(s.encode(), old.encode());
        assert_eq!(s.encode_extension(), old.encode_extension());
        assert_eq!(s.encode_defense(), old.encode_defense());
        let adopted = s;
        assert!(!s.adopt_ranged(c, true).unwrap());
        assert_eq!(s, adopted);
        let mut stream = old;
        assert_eq!(s.sample_below(1000001), stream.sample_below(1000001));
        let p = Progress {
            enabled: true,
            values: [100, 200, 300],
        };
        s.restore_ranged(&p.encode(), c).unwrap();
        let saved = s;
        let mut resumed = crate::melee_skills::State::decode(&s.encode(), c).unwrap();
        resumed.restore_extension(&s.encode_extension(), c).unwrap();
        resumed.restore_defense(&s.encode_defense(), c).unwrap();
        resumed.restore_ranged(&s.encode_ranged(), c).unwrap();
        assert_eq!(resumed, s);
        for at in (0..16).chain(18..32).chain(44..64) {
            let mut b = p.encode();
            b[at] ^= 1;
            assert!(s.restore_ranged(&b, c).is_err(), "byte{at}");
            assert_eq!(s, saved);
        }
        for id in [0u16, 1, 28, 29, 30, 31, u16::MAX] {
            let mut b = p.encode();
            b[32..34].copy_from_slice(&id.to_le_bytes());
            assert!(s.restore_ranged(&b, c).is_err());
            assert_eq!(s, saved);
        }
        let mut b = p.encode();
        b[34..36].copy_from_slice(&u16::MAX.to_le_bytes());
        assert!(s.restore_ranged(&b, c).is_err());
        assert_eq!(s, saved);
        assert!(s.restore_defense(&[0; 64], c).is_err());
        assert_eq!(s, saved);
        assert!(s.restore_extension(&[0; 256], c).is_err());
        assert_eq!(s, saved);
        assert_eq!(crate::melee_skills::identity(), 0x556e452d0539adec);
        assert_eq!(crate::physical::identity(), 0xd9b2c3e2d92a9557);
    }
}
