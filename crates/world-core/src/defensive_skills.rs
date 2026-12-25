//! Separately adopted defensive proficiency. Historical tables establish native
//! eligibility; uncertain proc/cone/damage details are explicit offline policy.
use crate::{
    jobs::{Career, Job},
    melee_skills::Skill,
};
pub const SOURCE: &str = include_str!("../content/campaign/defensive-skills.txt");
pub const RECORD_SIZE: usize = 64;
pub fn validate_definition() -> Result<(), String> {
    if !SOURCE.lines().filter(|l| !l.starts_with('#')).eq([
        "FFXI_DEFENSIVE_SKILLS 1",
        "skill guard -- A- -- -- -- --",
        "skill shield C+ -- D -- F F",
        "skill parry C- E -- -- E A-",
        "policy DEF1 revision1 fixed64 requires-SKL1-ATS1-MEL1-SKX1 zero-new-progress preserve-old-records-and-SKL1-rng no-resource-or-skill-grants",
        "policy earned-main-support-max frozen-old-grade-caps independent-C-minus-F-rational-curves historical-table-selection-not-official-formula",
        "policy authored-proc parry5-plus-skill-minus-attacker-accuracy-div10 clamp5-25 guard5-plus-skill-minus-attacker-accuracy-div10 clamp5-25 shield-type1-base45-type2-base35 plus-skill-minus-attacker-accuracy-div5 clamp5-65",
        "policy authored-facing horizontal-dot-at-least-half engaged-parry-guard shield-may-block-unengaged H2H-or-bare-guard drawn-nonH2H-parry actual-owned-shield-only",
        "policy status-admission asleep-stunned-petrified-do-not-disable-defense approximate-except-observed-guard no-magic-ranged-true-damage-admission physical-cones-Guard-Shield-only-fixed-amount-Guard-half-no-parry",
        "policy hit-evasion-before-defense parry-cancels-without-damage-draw guard-pDIF-minus1000-floor0-before-base-multiplication shield-reduction-type1-22-type2-40-plus-floor-DEF-half cap90 before-Brace-absorption-HP",
        "policy activation-only-player-skill-gain shared-SKL1-target-cap-policy npc-capped-skills-no-player-gains no-bonus-TP-on-parry-or-zero-guard no-draw-on-miss-range-immunity-cancel-terminal-disabled pause-freeze",
        "policy shared-primary-secondary-Maat-companion-Trion-recipient explicit-NPC-no-shield fixed-starting-weapon-profile no-gear-grants physical-weaponskill-defense-selected-authored Trion-no-earned-defense-profile",
    ]) { return Err("Unknown defensive skill policy".into()); }
    Ok(())
}
pub fn identity() -> u64 {
    let mut b = SOURCE.as_bytes().to_vec();
    b.extend(crate::melee_skills::identity().to_le_bytes());
    b.extend(crate::physical::identity().to_le_bytes());
    b.extend(crate::extra_skills::identity().to_le_bytes());
    crate::area::fingerprint(&b)
}
pub fn rank(job: Job, skill: Skill) -> Option<&'static str> {
    if job.frozen().is_none() {
        return crate::roster_ranks::grade(job, skill);
    }
    match (job, skill) {
        (Job::Monk, Skill::Guard) | (Job::Thief, Skill::Parry) => Some("A-"),
        (Job::Warrior, Skill::Shield) => Some("C+"),
        (Job::Warrior, Skill::Parry) => Some("C-"),
        (Job::WhiteMage, Skill::Shield) => Some("D"),
        (Job::Monk | Job::RedMage, Skill::Parry) => Some("E"),
        (Job::RedMage | Job::Thief, Skill::Shield) => Some("F"),
        _ => None,
    }
}
/// Integer curves matched against historical75-level numeric documentation.
/// They are independently selected new policy, never a mutation of SKL1 caps.
pub fn grade_cap(rank: &str, level: u8) -> u16 {
    let l = u16::from(level.clamp(1, 75));
    // re791: above 75 both curves rise with retail's grade (`post75`).
    let above = |v: u16| crate::post75::continue_cap(v, level);
    match rank {
        "C-" => above(match l {
            1..=50 => 5 + 28 * (l - 1) / 10,
            51..=60 => 142 + 48 * (l - 50) / 10,
            _ => 190 + 2 * (l - 60),
        }),
        "F" => above(match l {
            1..=50 => 4 + 23 * (l - 1) / 10,
            51..=60 => 116 + 43 * (l - 50) / 10,
            _ => 159 + 2 * (l - 60),
        }),
        _ => crate::melee_skills::grade_cap(rank, level),
    }
}
pub fn cap(job: Job, level: u8, skill: Skill) -> u16 {
    rank(job, skill).map_or(0, |r| grade_cap(r, level))
}
/// Selected proc percentages, not a claim of exact retail coefficients. A
/// native skill at zero can activate and thereby earn its first improvement.
pub fn chance(skill: u16, attack_skill: u16, shield: Option<u8>) -> u8 {
    let delta = i32::from(skill) - i32::from(attack_skill);
    match shield {
        Some(1) => (45 + delta / 5).clamp(5, 65) as u8,
        Some(2) => (35 + delta / 5).clamp(5, 65) as u8,
        // The larger shields monsters drop: LandSandBoat's block rates.
        Some(3) => (45 + delta / 5).clamp(5, 65) as u8,
        Some(4) => (30 + delta / 5).clamp(5, 65) as u8,
        _ => (5 + delta / 10).clamp(5, 25) as u8,
    }
}
pub fn shield_reduction(kind: u8, defense: u16) -> u16 {
    (match kind {
        1 => 22,
        2 => 40,
        3 => 50,
        4 => 55,
        _ => 0,
    } + defense / 2)
        .min(90)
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
                Err("Disabled defenses contain progress".into())
            };
        }
        if !ready || !crate::campaign::nation_play(c.campaign()) {
            return Err("DEF1 requires campaign SKL1/SKX1".into());
        }
        for (i, skill) in Skill::DEFENSIVE.into_iter().enumerate() {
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
                return Err("Defensive skill exceeds earned career caps".into());
            }
        }
        Ok(())
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        let mut b = [0; RECORD_SIZE];
        if !self.enabled {
            return b;
        }
        b[..4].copy_from_slice(b"DEF1");
        b[4..8].copy_from_slice(&1u32.to_le_bytes());
        b[8..16].copy_from_slice(&identity().to_le_bytes());
        let mut count = 0usize;
        for (s, v) in Skill::DEFENSIVE.into_iter().zip(self.values) {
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
            return Err("Invalid defensive skill extent".into());
        }
        if b.iter().all(|v| *v == 0) {
            return Ok(Self::default());
        }
        let count = usize::from(u16::from_le_bytes(b[16..18].try_into().unwrap()));
        if &b[..4] != b"DEF1"
            || b[4..8] != 1u32.to_le_bytes()
            || b[8..16] != identity().to_le_bytes()
            || count > 3
            || b[18..32].iter().any(|v| *v != 0)
            || b[32 + count * 4..].iter().any(|v| *v != 0)
        {
            return Err("Unknown defensive skill revision/identity/padding".into());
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
            let i = Skill::DEFENSIVE
                .iter()
                .position(|s| *s as u16 == id)
                .ok_or("Unknown defensive skill ID")?;
            if id <= previous || v == 0 {
                return Err("Unsorted/empty defensive skill entry".into());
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
    use crate::{inventory::Bag, melee_skills, storage::Storage};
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
    fn skills(c: Career) -> melee_skills::State {
        let mut s = melee_skills::State::default();
        s.adopt(c, [0; 4]).unwrap();
        s.adopt_extension(c, true).unwrap();
        s
    }
    #[test]
    fn defenses_native_ranks_independent_curves_and_frozen_dependencies() {
        validate_definition().unwrap();
        let expected = [
            [0, 230, 220],
            [269, 0, 200],
            [0, 210, 0],
            [0, 0, 0],
            [0, 189, 200],
            [0, 189, 269],
        ];
        for (job, row) in Job::ALL.into_iter().zip(expected) {
            assert_eq!(Skill::DEFENSIVE.map(|s| cap(job, 75, s)), row, "{job:?}");
        }
        for (l, c, f) in [
            (1, 5, 4),
            (25, 72, 59),
            (37, 105, 86),
            (49, 139, 114),
            (50, 142, 116),
            (51, 146, 120),
            (60, 190, 159),
            (61, 192, 161),
            (75, 220, 189),
        ] {
            assert_eq!(grade_cap("C-", l), c);
            assert_eq!(grade_cap("F", l), f);
        }
        for rank in ["C-", "F"] {
            for l in 2..=75 {
                assert!(grade_cap(rank, l) > grade_cap(rank, l - 1));
            }
        }
        assert_eq!(Skill::DEFENSIVE.map(|s| s as u8), [28, 30, 31]);
        assert_eq!(melee_skills::identity(), 0x556e452d0539adec);
        assert_eq!(crate::physical::identity(), 0xd9b2c3e2d92a9557);
    }
    #[test]
    fn defenses_adopt_zero_progress_preserves_prefix_rng_and_requires_all_contexts() {
        let c = career(Job::Warrior, 75);
        let mut s = skills(c);
        s.roll(73);
        let old = s;
        assert!(s.adopt_defense(c, false).is_err());
        assert_eq!(s, old);
        let mut no_extension = melee_skills::State::decode(&s.encode(), c).unwrap();
        let before = no_extension;
        assert!(no_extension.adopt_defense(c, true).is_err());
        assert_eq!(no_extension, before);
        assert!(s.adopt_defense(c, true).unwrap());
        assert_eq!(s.encode(), old.encode());
        assert_eq!(s.encode_extension(), old.encode_extension());
        assert!(Skill::DEFENSIVE.into_iter().all(|k| s.raw(k) == 0));
        let adopted = s;
        assert!(!s.adopt_defense(c, true).unwrap());
        assert_eq!(s, adopted);
        let mut stream = old;
        assert_eq!(s.sample_below(1000001), stream.sample_below(1000001));
        assert_eq!(s.encode(), stream.encode());
        for (a, p) in [(false, true), (true, false), (false, false)] {
            assert!(s
                .validate_defense_context(c, Bag::default(), Storage::default(), a, p)
                .is_err());
        }
        s.validate_defense_context(c, Bag::default(), Storage::default(), true, true)
            .unwrap();
        let before = s;
        assert!(s.restore_extension(&[0; 256], c).is_err());
        assert_eq!(s, before);
    }
    #[test]
    fn defenses_strict_record_roundtrip_and_atomic_failed_restore() {
        let mut c = career(Job::Monk, 75);
        let rules = crate::job_content::rules_for(c).unwrap();
        c.change_main(
            Job::Warrior,
            crate::jobs::ChangeContext {
                at_job_change_location: true,
                alive: true,
                ..Default::default()
            },
            rules,
        )
        .unwrap();
        c.award(
            crate::campaign::progression()
                .unwrap()
                .threshold(75)
                .unwrap(),
            rules,
        )
        .unwrap();
        let p = Progress {
            enabled: true,
            values: [10, 20, 30],
        };
        let mut s = skills(c);
        s.restore_defense(&p.encode(), c).unwrap();
        let saved = s;
        let mut resumed = melee_skills::State::decode(&s.encode(), c).unwrap();
        resumed.restore_extension(&s.encode_extension(), c).unwrap();
        resumed.restore_defense(&s.encode_defense(), c).unwrap();
        assert_eq!(resumed, s);
        for at in (0..16).chain(18..32).chain(44..64) {
            let mut b = p.encode();
            b[at] ^= 1;
            assert!(s.restore_defense(&b, c).is_err(), "byte{at}");
            assert_eq!(s, saved);
        }
        for id in [0u16, 1, 4, 29, u16::MAX] {
            let mut b = p.encode();
            b[32..34].copy_from_slice(&id.to_le_bytes());
            assert!(s.restore_defense(&b, c).is_err());
            assert_eq!(s, saved);
        }
        for (at, v) in [(16, 4u16), (34, 0), (34, u16::MAX), (36, 28)] {
            let mut b = p.encode();
            b[at..at + 2].copy_from_slice(&v.to_le_bytes());
            assert!(s.restore_defense(&b, c).is_err());
            assert_eq!(s, saved);
        }
        for len in 0..64 {
            assert!(s.restore_defense(&p.encode()[..len], c).is_err());
        }
        assert!(s.restore_defense(&[0; 65], c).is_err());
        assert_eq!(s, saved);
        let mut b = Bag::default();
        assert!(b.add(crate::inventory::Item::MapleShield, 1));
        assert!(skills(c)
            .validate_defense_context(c, b, Storage::default(), true, true)
            .is_err());
    }
    #[test]
    fn defenses_earned_training_caps_and_disabled_or_ineligible_no_draw() {
        for (job, skill) in [
            (Job::Warrior, Skill::Parry),
            (Job::Monk, Skill::Guard),
            (Job::WhiteMage, Skill::Shield),
        ] {
            let c = career(job, 50);
            let mut s = skills(c);
            let before = s;
            assert_eq!(s.train(c, skill, 50), 0);
            assert_eq!(s, before);
            s.adopt_defense(c, true).unwrap();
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
            assert!(s.raw(skill) <= cap(job, 50, skill) * 10);
            s.validate(c).unwrap();
        }
        let c = career(Job::BlackMage, 75);
        let mut s = skills(c);
        s.adopt_defense(c, true).unwrap();
        let before = s;
        for k in Skill::DEFENSIVE {
            assert_eq!(s.train(c, k, 75), 0);
        }
        assert_eq!(s, before);
    }
}
