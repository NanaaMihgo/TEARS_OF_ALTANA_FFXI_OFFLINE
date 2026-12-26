//! Campaign melee cadence aligned to documented FFXI delay values.
//!
//! A host tick is 1/60 s. FFXI delay is commonly approximated at 60 units/s;
//! actual observations vary slightly. Hit damage, attack rounds, and enemy
//! intervals remain separate authored policies until source-checked.
use crate::{
    inventory::Bag,
    jobs::{Career, Job},
};

pub const BASE_HAND_TO_HAND_DELAY: u16 = 480;
pub const CESTI_DELAY: u16 = crate::hand_to_hand::CESTI.client_delay;
/// Authored starter-enemy round: 240 delay ticks total, including the 30-tick
/// wind-up/animation window represented by Round. Exact animal delays are open.
pub const STARTER_ENEMY_ATTACK_ROUND_TICKS: u16 = 240;

/// FFXI Martial Arts delay at the level where each trait rank is learned.
/// Level 75 receives Martial Arts VI; later ranks are outside this campaign.
const MARTIAL_ARTS: [(u8, u16); 6] = [
    (1, 80),
    (16, 100),
    (31, 120),
    (46, 140),
    (61, 160),
    (75, 180),
];

pub fn identity(upgrades: bool) -> u64 {
    static IDS: std::sync::OnceLock<[u64; 2]> = std::sync::OnceLock::new();
    IDS.get_or_init(|| {
        [false, true].map(|upgrades| {
            let mut bytes =
                b"sandoria-ffxi-delay-cadence-v1:60hz:hand-to-hand-480:monk-martial-arts".to_vec();
            bytes.extend(crate::weapon_timing::identity(upgrades).to_le_bytes());
            bytes.extend(BASE_HAND_TO_HAND_DELAY.to_le_bytes());
            bytes.extend(CESTI_DELAY.to_le_bytes());
            for (level, reduction) in MARTIAL_ARTS {
                bytes.push(level);
                bytes.extend(reduction.to_le_bytes());
            }
            bytes.iter().fold(0xcbf29ce484222325, |h, b| {
                (h ^ u64::from(*b)).wrapping_mul(0x100000001b3)
            })
        })
    })[usize::from(upgrades)]
}

pub fn enabled(career: Career) -> bool {
    [identity(false), identity(true)].contains(&career.combat_identity())
}

pub fn martial_arts_delay_reduction(career: Career) -> u16 {
    let rules = crate::job_content::rules_for(career).expect("validated timing rules");
    let main = if career.main() == Some(Job::Monk) {
        career.progress(Job::Monk, rules).map_or(1, |p| p.level)
    } else {
        0
    };
    let sub = career
        .support_level_for_selected(rules)
        .ok()
        .flatten()
        .filter(|(job, _)| *job == Job::Monk)
        .map_or(0, |(_, level)| level);
    martial_arts_delay_reduction_at_level(main.max(sub))
}

pub fn martial_arts_delay_reduction_at_level(level: u8) -> u16 {
    MARTIAL_ARTS
        .iter()
        .rev()
        .find(|(required, _)| level >= *required)
        .map_or(0, |(_, reduction)| *reduction)
}

/// Jobs with a documented hand-to-hand skill receive two strikes per round.
/// Other jobs still use the unarmed 480-delay baseline, with one strike.
pub fn hands(career: Career, bag: Bag) -> u16 {
    if crate::dual_wield::paired(career, bag).is_some() {
        return 2;
    }
    if !enabled(career) {
        return crate::hand_to_hand::hands(career, bag);
    }
    let sub_monk = !career.solo_trial() && career.support().selected() == Some(Job::Monk);
    let authored_native = career.main().is_some_and(|job| {
        job.frozen().is_none()
            && crate::melee_skills::cap(
                job,
                crate::melee_skills::career_level(career),
                crate::melee_skills::Skill::HandToHand,
            ) > 0
    });
    let has_skill = matches!(career.main(), Some(Job::Warrior | Job::Monk | Job::Thief))
        || sub_monk
        || authored_native;
    if bag.weapon.is_some_and(crate::midgame::is_hand_to_hand) && has_skill
        || bag.weapon.is_none() && (career.main() == Some(Job::Monk) || sub_monk)
    {
        2
    } else {
        1
    }
}

pub fn cycle(career: Career, bag: Bag) -> Option<u16> {
    if !enabled(career) {
        return None;
    }
    if let Some(item) = bag.weapon {
        if let Some(weapon) = crate::midgame::hand_bonus(item) {
            let base = BASE_HAND_TO_HAND_DELAY + weapon.client_delay;
            return Some(base.saturating_sub(martial_arts_delay_reduction(career)));
        }
        return crate::equipment::definition(item).map(|weapon| weapon.client_delay);
    }
    Some(BASE_HAND_TO_HAND_DELAY.saturating_sub(martial_arts_delay_reduction(career)))
}

pub fn valid_cycle(cycle: u16) -> bool {
    (300..=BASE_HAND_TO_HAND_DELAY + CESTI_DELAY).contains(&cycle)
        || cycle > 0
            && crate::equipment::legacy_timing_weapons().any(|weapon| weapon.client_delay == cycle)
        || crate::equipment::legacy_timing_weapons()
            .filter(|w| crate::midgame::is_hand_to_hand(w.item))
            .any(|w| (300..=BASE_HAND_TO_HAND_DELAY + w.client_delay).contains(&cycle))
}

pub fn enemy_recovery(career: Career) -> u16 {
    if career.encounters_enabled() && enabled(career) {
        STARTER_ENEMY_ATTACK_ROUND_TICKS.saturating_sub(30)
    } else {
        60
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inventory::Item;

    #[test]
    fn documented_unarmed_and_martial_arts_delays_map_to_sixty_hz_ticks() {
        let warrior =
            Career::start_campaign(Job::Warrior, crate::campaign::Campaign::SanDoria).unwrap();
        let monk = Career::start_campaign(Job::Monk, crate::campaign::Campaign::SanDoria).unwrap();
        assert_eq!(cycle(warrior, Bag::default()), Some(480));
        assert_eq!(cycle(monk, Bag::default()), Some(400));
        assert_eq!(hands(warrior, Bag::default()), 1);
        assert_eq!(hands(monk, Bag::default()), 2);
        for (level, expected) in [
            (1, 80),
            (16, 100),
            (31, 120),
            (46, 140),
            (61, 160),
            (75, 180),
        ] {
            assert_eq!(martial_arts_delay_reduction_at_level(level), expected);
        }
        assert_eq!(
            BASE_HAND_TO_HAND_DELAY - martial_arts_delay_reduction_at_level(75),
            300
        );
    }

    #[test]
    fn cesti_adds_its_delay_before_martial_arts_and_weapon_delays_stay_exact() {
        let monk = Career::start_campaign(Job::Monk, crate::campaign::Campaign::SanDoria).unwrap();
        let mut bag = Bag::default();
        assert!(bag.add(Item::Cesti, 1));
        assert!(bag.equip(Some(Item::Cesti), monk));
        assert_eq!(cycle(monk, bag), Some(448));
        assert_eq!(hands(monk, bag), 2);
        assert!(bag.add(Item::OnionStaff, 1));
        assert!(bag.equip(Some(Item::OnionStaff), monk));
        assert_eq!(cycle(monk, bag), Some(366));
    }

    #[test]
    fn campaign_enemy_round_uses_the_authored_four_second_baseline() {
        let career =
            Career::start_campaign_encounters(Job::Warrior, crate::campaign::Campaign::SanDoria)
                .unwrap();
        let mut round = crate::practice::Round::for_career(
            crate::practice::Opponent::Area(0x01064006),
            100,
            career,
        )
        .unwrap();
        let mut hit_ticks = Vec::new();
        for tick in 1..=STARTER_ENEMY_ATTACK_ROUND_TICKS * 2 {
            let events = round.tick_events_with_enemy_recovery(true, false, enemy_recovery(career));
            if events[1].is_some() {
                hit_ticks.push(tick);
            }
        }
        assert_eq!(hit_ticks, [225, 465]);
    }
}
