//! Three additive authored Great Katana rows; every frozen predecessor stays exact.
//! The existing physical resolver owns damage, actual hits, paid TP and effects.
use crate::{
    jobs::{Career, Job},
    melee_skills::{self, Skill},
    skillchains::Chain,
    weapon_skills::{Definition, Id, TpAxis},
};
pub const SOURCE: &str = include_str!("../content/campaign/samurai-weapon-skills.txt");
pub const QUEST_FEE: u32 = 12_000;
pub const EVERY: [Id; 3] = [
    Id::GreatKatanaVeteran,
    Id::GreatKatanaMaster,
    Id::GreatKatanaQuested,
];
const LABELS: [&str; 3] = [
    "Great Katana Veteran",
    "Great Katana Master",
    "Great Katana Quested",
];
const THRESHOLDS: [u16; 3] = [175, 225, 250];
const fn damage(hits: u8, strength: u16, ftp: [u16; 3]) -> Definition {
    Definition {
        hits,
        tp_axis: TpAxis::Damage,
        effect: None,
        wsc: [strength, 0, 0, 0, 0, 0, 0],
        ftp,
        accuracy: [0; 3],
    }
}
const DEFINITIONS: [Definition; 3] = [
    damage(1, 500, [1750, 2000, 2250]),
    damage(1, 600, [2000, 2250, 2500]),
    damage(3, 500, [1500, 1750, 2000]),
];
pub fn identity() -> u64 {
    crate::area::fingerprint(SOURCE.as_bytes())
}
pub fn index(id: Id) -> Option<usize> {
    EVERY.iter().position(|candidate| *candidate == id)
}
pub fn from_id(id: u16) -> Option<Id> {
    EVERY.into_iter().find(|candidate| candidate.id() == id)
}
pub fn label(id: Id) -> &'static str {
    LABELS[index(id).expect("Samurai weapon skill")]
}
pub fn family(id: Id) -> Skill {
    index(id).expect("Samurai weapon skill");
    Skill::GreatKatana
}
pub fn threshold(id: Id) -> u16 {
    THRESHOLDS[index(id).expect("Samurai weapon skill")]
}
pub fn required_skill(id: Id) -> u16 {
    threshold(id)
}
pub fn definition(id: Id) -> &'static Definition {
    &DEFINITIONS[index(id).expect("Samurai weapon skill")]
}
pub fn permitted(id: Id, job: Job) -> bool {
    index(id).is_some() && job == Job::Samurai
}
pub fn main_only(id: Id) -> bool {
    id == Id::GreatKatanaQuested
}
/// The host checks actual home/idle context and publishes the gil and SMW1 bit
/// atomically. This pure gate cannot grant skill, TP, money, or an unlock itself.
pub fn quest_learn_reason(
    c: Career,
    skills: melee_skills::State,
    learned: bool,
    gil: u32,
) -> Option<&'static str> {
    if c.main() != Some(Job::Samurai) || melee_skills::career_level(c) < 75 {
        Some("Earn main Samurai level 75")
    } else if !skills.blades_enabled() {
        Some("Starts by itself once you are out of combat")
    } else if skills.effective(c, Skill::GreatKatana) < 250 {
        Some("Earn Great Katana skill 250")
    } else if learned {
        Some("Great Katana quested skill already learned")
    } else if gil < QUEST_FEE {
        Some("Need 12000 gil for the authored station quest")
    } else {
        None
    }
}
/// Additive pairs are deliberately separate from the frozen SCB1 source table.
/// A previous token is exactly one weapon OR chain, never both or neither.
pub fn closing(
    previous_weapon: Option<Id>,
    previous_chain: Option<Chain>,
    next: Id,
) -> Option<Chain> {
    match (previous_weapon, previous_chain, next) {
        (Some(Id::GreatKatanaInitiate), None, Id::GreatKatanaAdept) => Some(Chain::Induration),
        (None, Some(Chain::Induration), Id::GreatKatanaVeteran) => Some(Chain::Distortion),
        (None, Some(Chain::Distortion), Id::GreatKatanaMaster) => Some(Chain::Darkness),
        (Some(Id::GreatKatanaVeteran), None, Id::GreatKatanaMaster) => Some(Chain::Liquefaction),
        (None, Some(Chain::Liquefaction), Id::GreatKatanaQuested) => Some(Chain::Fusion),
        (None, Some(Chain::Fusion), Id::GreatKatanaQuested) => Some(Chain::Light),
        _ => None,
    }
}
pub fn validate_definition() -> Result<(), String> {
    let lines: Vec<_> = SOURCE.lines().filter(|l| !l.starts_with('#')).collect();
    if lines.len() != 13 || lines[0] != "FFXI_SAMURAI_WEAPON_SKILLS 1"
        || lines[1] != "policy preserve-BSK1-WSK1-WSU1-SCB1-source-identities no-new-proficiency-record"
        || lines[2] != "policy actual-owned-greatkatana actual-earned-skill TP-paid-at-admission shared-physical-resolver" {
        return Err("Unknown additive Samurai weapon-skill policy".into());
    }
    for (i, id) in EVERY.into_iter().enumerate() {
        let d = definition(id);
        let expected = format!(
            "skill {} {} {} hits{} STR{} fTP{}-{}-{}",
            id.id(),
            label(id).replace(' ', "_"),
            threshold(id),
            d.hits,
            d.wsc[0],
            d.ftp[0],
            d.ftp[1],
            d.ftp[2]
        );
        if id.id() != 42074 + i as u16 || lines[3 + i] != expected {
            return Err("Samurai weapon-skill source/runtime mismatch".into());
        }
    }
    if lines[6..] != [
        "quest 42076 main-sam75 skill250 fee12000 checked-home-station one-SMW1-bit no-default-grant",
        "pair ws42072 42073 induration", "pair induration 42074 distortion", "pair distortion 42075 darkness",
        "pair ws42074 42075 liquefaction", "pair liquefaction 42076 fusion", "pair fusion 42076 light",
    ] { return Err("Unknown Samurai quest/chain source".into()); }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn samurai_three_rows_are_closed_additive_and_reachable_by_native75_cap() {
        validate_definition().unwrap();
        for (i, id) in EVERY.into_iter().enumerate() {
            assert_eq!(from_id(42074 + i as u16), Some(id));
            assert_eq!(family(id), Skill::GreatKatana);
            assert!(
                threshold(id) <= crate::blade_skills::cap(Job::Samurai, 75, Skill::GreatKatana)
            );
            assert!(permitted(id, Job::Samurai));
            assert!(!permitted(id, Job::Warrior));
            assert!(definition(id).ftp.windows(2).all(|p| p[0] <= p[1]));
        }
        for id in [0, 42073, 42077, u16::MAX] {
            assert_eq!(from_id(id), None);
        }
        assert!(!main_only(Id::GreatKatanaVeteran));
        assert!(main_only(Id::GreatKatanaQuested));
        assert_eq!(crate::blade_skills::ws_threshold(Id::GreatKatanaAdept), 125);
    }
    #[test]
    fn samurai_additive_chains_reject_mismatched_tokens_and_preserve_tier_order() {
        assert_eq!(
            closing(Some(Id::GreatKatanaInitiate), None, Id::GreatKatanaAdept),
            Some(Chain::Induration)
        );
        assert_eq!(
            closing(None, Some(Chain::Induration), Id::GreatKatanaVeteran),
            Some(Chain::Distortion)
        );
        assert_eq!(
            closing(None, Some(Chain::Distortion), Id::GreatKatanaMaster),
            Some(Chain::Darkness)
        );
        assert_eq!(
            closing(Some(Id::GreatKatanaVeteran), None, Id::GreatKatanaMaster),
            Some(Chain::Liquefaction)
        );
        assert_eq!(
            closing(None, Some(Chain::Liquefaction), Id::GreatKatanaQuested),
            Some(Chain::Fusion)
        );
        assert_eq!(
            closing(None, Some(Chain::Fusion), Id::GreatKatanaQuested),
            Some(Chain::Light)
        );
        for id in EVERY {
            assert_eq!(closing(None, None, id), None);
            assert_eq!(
                closing(Some(Id::GreatKatanaInitiate), Some(Chain::Fusion), id),
                None
            );
            assert_eq!(closing(Some(Id::HardSlash), None, id), None);
        }
    }
    #[test]
    fn samurai_station_unlock_refuses_unearned_job_and_skill_without_mutating_resources() {
        let c =
            Career::start_campaign_encounters(Job::Samurai, crate::campaign::Campaign::SanDoria)
                .unwrap();
        let skills = melee_skills::State::default();
        assert_eq!(
            quest_learn_reason(c, skills, false, QUEST_FEE),
            Some("Earn main Samurai level 75")
        );
        assert_eq!(
            quest_learn_reason(c, skills, true, u32::MAX),
            Some("Earn main Samurai level 75")
        );
        assert_eq!(skills, melee_skills::State::default());
    }
    #[test]
    fn samurai_station_gate_requires_actual_skill_gil_and_single_unlock_at75() {
        let mut c =
            Career::start_campaign_encounters(Job::Samurai, crate::campaign::Campaign::SanDoria)
                .unwrap();
        for unlock in [
            Career::unlock_first_limit_break,
            Career::unlock_mountains,
            Career::unlock_crests,
            Career::unlock_clouds,
            Career::unlock_stars,
        ] {
            unlock(&mut c).unwrap();
        }
        c.award(
            crate::campaign::progression()
                .unwrap()
                .threshold(75)
                .unwrap(),
            crate::job_content::rules_for(c).unwrap(),
        )
        .unwrap();
        let mut tactical = crate::tactical::Tactical::start(c).unwrap();
        tactical.adopt_melee(c, [0; 4]).unwrap();
        tactical.skills.adopt_extension(c, true).unwrap();
        assert_eq!(
            quest_learn_reason(c, tactical.skills, false, QUEST_FEE),
            Some("Starts by itself once you are out of combat")
        );
        tactical.skills.adopt_blades(c, true).unwrap();
        assert_eq!(
            quest_learn_reason(c, tactical.skills, false, QUEST_FEE),
            Some("Earn Great Katana skill 250")
        );
        for _ in 0..32768 {
            if tactical.skills.effective(c, Skill::GreatKatana) >= 250 {
                break;
            }
            tactical.skills.train(c, Skill::GreatKatana, 75);
        }
        assert!(tactical.skills.effective(c, Skill::GreatKatana) >= 250);
        assert_eq!(
            quest_learn_reason(c, tactical.skills, false, QUEST_FEE - 1),
            Some("Need 12000 gil for the authored station quest")
        );
        assert_eq!(
            quest_learn_reason(c, tactical.skills, false, QUEST_FEE),
            None
        );
        assert_eq!(
            quest_learn_reason(c, tactical.skills, true, QUEST_FEE),
            Some("Great Katana quested skill already learned")
        );
        assert_eq!(tactical.amount(), 0, "training and gate checks grant no TP");
    }
    #[test]
    fn samurai_shared_chain_state_keeps_frozen_prefix_and_round_trips_new_ws_tokens() {
        let mut c =
            Career::start_campaign_encounters(Job::Samurai, crate::campaign::Campaign::SanDoria)
                .unwrap();
        for unlock in [
            Career::unlock_first_limit_break,
            Career::unlock_mountains,
            Career::unlock_crests,
            Career::unlock_clouds,
            Career::unlock_stars,
        ] {
            unlock(&mut c).unwrap();
        }
        c.award(
            crate::campaign::progression()
                .unwrap()
                .threshold(75)
                .unwrap(),
            crate::job_content::rules_for(c).unwrap(),
        )
        .unwrap();
        let mut state = crate::skillchains::State::default();
        assert_eq!(
            state.closing(c, Id::GreatKatanaVeteran),
            crate::skillchains::Closing::NoPair
        );
        let encoded = state.encode();
        assert_eq!(
            &encoded[..16],
            &crate::skillchains::State::default().encode()[..16]
        );
        assert_eq!(u16::from_le_bytes([encoded[19], encoded[20]]), 42074);
        assert_eq!(crate::skillchains::State::decode(&encoded).unwrap(), state);
        for (id, chain) in [
            (Id::GreatKatanaMaster, Chain::Liquefaction),
            (Id::GreatKatanaQuested, Chain::Fusion),
            (Id::GreatKatanaQuested, Chain::Light),
        ] {
            assert_eq!(
                state.closing(c, id),
                crate::skillchains::Closing::Closed { chain }
            );
            assert_eq!(state.burst_chain(), Some(chain));
            assert_eq!(state.burst_remaining(), crate::skillchains::BURST_WINDOW);
            state = crate::skillchains::State::decode(&state.encode()).unwrap();
        }
        assert_eq!(state.discovered_count(), 3);
        for _ in 0..crate::skillchains::BURST_WINDOW {
            state.tick();
        }
        assert_eq!(state.burst_remaining(), 0);
    }
}
