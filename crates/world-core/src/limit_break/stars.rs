//! Shattering Stars admission, individual concession rules and earned cap75.
//! World/battle adapters must supply authoritative outcomes, never client claims.
//! Encounter HP/MP, damage concession and5000-heal alternative are approximations.
use crate::{
    inventory::{Bag, Item},
    jobs::{Career, Job},
    storage::Storage,
};
pub mod transport;
pub mod world;
pub const QUEST_ID: u32 = 8;
/// Owned identities; the chosen job/instance association is authored staging.
pub fn maat_actor(job: Job) -> u32 {
    match job {
        Job::Warrior => 0x0108b019,
        Job::Monk => 0x01092019,
        Job::WhiteMage => 0x0109201c,
        Job::BlackMage => 0x0108b01c,
        Job::RedMage => 0x01090022,
        Job::Thief => 0x01090025,
        Job::Paladin => PALADIN_MAAT,
        Job::DarkKnight => DARK_KNIGHT_MAAT,
        Job::Ranger => RANGER_MAAT,
        Job::Samurai => SAMURAI_MAAT,
        Job::Beastmaster => BEASTMASTER_MAAT,
        Job::Dragoon => DRAGOON_MAAT,
        Job::Summoner => SUMMONER_MAAT,
        Job::Bard => BARD_MAAT,
        Job::Ninja => NINJA_MAAT,
        Job::BlueMage => BLUE_MAAT,
        Job::Corsair => CORSAIR_MAAT,
        Job::Dancer => DANCER_MAAT,
        Job::Scholar => SCHOLAR_MAAT,
        // No Maat trial is staged for a roster-only job yet. Zero is never a
        // real owned actor, so `maat_job` cannot resolve one of these rows.
        _ => 0,
    }
}
pub fn maat_job(ordinal: u16, actor: u32) -> Option<Job> {
    Job::ROSTER
        .into_iter()
        .find(|j| trial(*j).ordinal == ordinal && maat_actor(*j) == actor)
}
/// A physical arena actor may stage multiple authored job controllers. Match the
/// active Stars job directly; `maat_job` only identifies whether an actor is Maat
/// and returns the frozen WAR association for PLD's shared Horlais body.
pub fn maat_matches(ordinal: u16, actor: u32, job: Job) -> bool {
    trial(job).hp != 0 && trial(job).ordinal == ordinal && maat_actor(job) == actor
}
/// Exact additive acquisition/trial populations, preserving existing services.
pub fn validate_population_extension(
    before: &crate::area::Definition,
    after: &crate::area::Definition,
) -> Result<(), String> {
    before.validate_extension(after)?;
    crate::landscapes::validate(after)?;
    use crate::area::Role;
    let expected: Vec<(u32, Role)> = match after.binding().area_ordinal {
        147 => vec![
            (0x01093189, Role::Hostile),
            (0x0109319a, Role::Hostile),
            (0x01093199, Role::Hostile),
        ],
        151 => vec![(0x0109717f, Role::Hostile)],
        144 | 146 => {
            world::validate_area(after)?;
            let a = world::for_scene(after.binding().scene).unwrap();
            world::opponents()
                .iter()
                .filter(|o| trial(o.job).ordinal == a.ordinal)
                .map(|o| (o.actor, Role::Hostile))
                .chain([(a.exit, Role::Interactable)])
                .collect()
        }
        _ => return Err("No Stars population migration for this area".into()),
    };
    let added = after
        .actors()
        .iter()
        .filter(|a| before.actor(a.id).is_none())
        .collect::<Vec<_>>();
    if added.len() != expected.len()
        || expected
            .iter()
            .any(|(id, role)| !added.iter().any(|a| a.id == *id && a.role == *role))
    {
        return Err("Stars extension must contain exactly its source-bound opponents and return; preserve existing actors".into());
    }
    crate::enemies::builtin()?.validate_area(after)
}
pub const RECORD_SIZE: usize = 128;
/// The authored main-job level the invitation gate requires. The source row is
/// `quest 8 1 jeuno.shattering.stars 66 75`; the earned cap is 75.
pub const GATE_LEVEL: u8 = 66;
pub const DEADLINE: u32 = 600 * 60;
pub const SURVIVAL: u32 = 300 * 60;
pub const SOURCE: &str = include_str!("../../content/campaign/stars.txt");
/// Additive authored PLD content. The six-job source identity stays frozen.
pub const PALADIN_SOURCE: &str = include_str!("../../content/campaign/stars-paladin.txt");
pub const PALADIN_MAAT: u32 = 0x0108b019;
pub const PALADIN_TRIAL: Trial = Trial {
    job: Job::Paladin,
    testimony: Item::PaladinTestimony,
    ordinal: 139,
    hp: 3300,
    mp: 600,
};
pub const PALADIN_SOURCE_ROW: Source = Source {
    job: Job::Paladin,
    ordinal: 147,
    actor: 0x01093199,
    kind: Acquisition::Kill,
    chance: 5,
};
/// Source-backed body/acquisition identities; job association and combat policy are authored.
pub const DARK_KNIGHT_SOURCE: &str = include_str!("../../content/campaign/stars-dark-knight.txt");
pub const DARK_KNIGHT_MAAT: u32 = 0x0108b01c;
pub const DARK_KNIGHT_TRIAL: Trial = Trial {
    job: Job::DarkKnight,
    testimony: Item::DarkKnightTestimony,
    ordinal: 139,
    hp: 2500,
    mp: 650,
};
pub const DARK_KNIGHT_SOURCE_ROW: Source = Source {
    job: Job::DarkKnight,
    ordinal: 162,
    actor: 0x010a20bf,
    kind: Acquisition::Kill,
    chance: 5,
};
pub const RANGER_SOURCE: &str = include_str!("../../content/campaign/stars-ranger.txt");
pub const RANGER_MAAT: u32 = 0x0108b019;
pub const RANGER_TRIAL: Trial = Trial {
    job: Job::Ranger,
    testimony: Item::RangerTestimony,
    ordinal: 139,
    hp: 3300,
    mp: 0,
};
pub const RANGER_SOURCE_ROW: Source = Source {
    job: Job::Ranger,
    ordinal: 148,
    actor: 0x01094001,
    kind: Acquisition::Kill,
    chance: 5,
};
pub const SAMURAI_SOURCE: &str = include_str!("../../content/campaign/stars-samurai.txt");
pub const SAMURAI_MAAT: u32 = 0x0108b019;
pub const SAMURAI_TRIAL: Trial = Trial {
    job: Job::Samurai,
    testimony: Item::SamuraiTestimony,
    ordinal: 139,
    hp: 3300,
    mp: 0,
};
pub const SAMURAI_SOURCE_ROW: Source = Source {
    job: Job::Samurai,
    ordinal: 151,
    actor: 0x01097180,
    kind: Acquisition::Kill,
    chance: 5,
};
pub const BEASTMASTER_SOURCE: &str = include_str!("../../content/campaign/stars-beastmaster.txt");
pub const BEASTMASTER_MAAT: u32 = 0x0108b019;
pub const BEASTMASTER_TRIAL: Trial = Trial {
    job: Job::Beastmaster,
    testimony: Item::BeastmasterTestimony,
    ordinal: 139,
    hp: 3300,
    mp: 0,
};
pub const BEASTMASTER_SOURCE_ROW: Source = Source {
    job: Job::Beastmaster,
    ordinal: 114,
    actor: 0x01072122,
    kind: Acquisition::Kill,
    chance: 5,
};
pub const DRAGOON_SOURCE: &str = include_str!("../../content/campaign/stars-dragoon.txt");
pub const DRAGOON_MAAT: u32 = 0x0108b019;
pub const DRAGOON_TRIAL: Trial = Trial {
    job: Job::Dragoon,
    testimony: Item::DragoonTestimony,
    ordinal: 139,
    hp: 3300,
    mp: 0,
};
pub const DRAGOON_SOURCE_ROW: Source = Source {
    job: Job::Dragoon,
    ordinal: 150,
    actor: 0x01096017,
    kind: Acquisition::Kill,
    chance: 5,
};
pub const SUMMONER_SOURCE: &str = include_str!("../../content/campaign/stars-summoner.txt");
pub const SUMMONER_MAAT: u32 = 0x0108b019;
pub const SUMMONER_TRIAL: Trial = Trial {
    job: Job::Summoner,
    testimony: Item::SummonerTestimony,
    ordinal: 139,
    hp: 3300,
    mp: 800,
};
pub const SUMMONER_SOURCE_ROW: Source = Source {
    job: Job::Summoner,
    ordinal: 150,
    actor: 0x01096036,
    kind: Acquisition::Kill,
    chance: 5,
};
pub const BARD_SOURCE: &str = include_str!("../../content/campaign/stars-bard.txt");
/// Authored Bard controller on the unchanged verified WAR body. Songs go
/// through the shared enemy Bard runtime and cost no MP.
pub const BARD_MAAT: u32 = 0x0108b019;
pub const BARD_TRIAL: Trial = Trial {
    job: Job::Bard,
    testimony: Item::BardTestimony,
    ordinal: 139,
    hp: 3300,
    mp: 0,
};
/// Authored offline source: Davoi's Orcish Fighter scout, unique among rows.
pub const BARD_SOURCE_ROW: Source = Source {
    job: Job::Bard,
    ordinal: 149,
    actor: 0x01095006,
    kind: Acquisition::Kill,
    chance: 5,
};
pub const NINJA_SOURCE: &str = include_str!("../../content/campaign/stars-ninja.txt");
/// Authored NIN controller on the same verified WAR body and arena.
pub const NINJA_MAAT: u32 = 0x0108b019;
pub const NINJA_TRIAL: Trial = Trial {
    job: Job::Ninja,
    testimony: Item::NinjaTestimony,
    ordinal: 139,
    hp: 3300,
    mp: 0,
};
/// Authored offline source: Davoi's second Orcish Fighter, unique among rows.
pub const NINJA_SOURCE_ROW: Source = Source {
    job: Job::Ninja,
    ordinal: 149,
    actor: 0x01095007,
    kind: Acquisition::Kill,
    chance: 5,
};
pub const BLUE_SOURCE: &str = include_str!("../../content/campaign/stars-blue.txt");
/// Authored BLU controller on the same verified WAR body and arena.
pub const BLUE_MAAT: u32 = 0x0108b019;
pub const BLUE_TRIAL: Trial = Trial {
    job: Job::BlueMage,
    testimony: Item::BlueMageTestimony,
    ordinal: 139,
    hp: 3300,
    mp: 0,
};
/// Authored offline source: a Beadeaux Garnet Quadav, unique among rows.
pub const BLUE_SOURCE_ROW: Source = Source {
    job: Job::BlueMage,
    ordinal: 147,
    actor: 0x01093023,
    kind: Acquisition::Kill,
    chance: 5,
};
pub const CORSAIR_SOURCE: &str = include_str!("../../content/campaign/stars-corsair.txt");
/// Authored COR controller on the same verified WAR body and arena.
pub const CORSAIR_MAAT: u32 = 0x0108b019;
pub const CORSAIR_TRIAL: Trial = Trial {
    job: Job::Corsair,
    testimony: Item::CorsairTestimony,
    ordinal: 139,
    hp: 3300,
    mp: 0,
};
/// Authored offline source: the second Beadeaux Garnet Quadav, unique among rows.
pub const CORSAIR_SOURCE_ROW: Source = Source {
    job: Job::Corsair,
    ordinal: 147,
    actor: 0x01093024,
    kind: Acquisition::Kill,
    chance: 5,
};
pub const DANCER_SOURCE: &str = include_str!("../../content/campaign/stars-dancer.txt");
/// Authored DNC controller on the same verified WAR body and arena.
pub const DANCER_MAAT: u32 = 0x0108b019;
pub const DANCER_TRIAL: Trial = Trial {
    job: Job::Dancer,
    testimony: Item::DancerTestimony,
    ordinal: 139,
    hp: 3300,
    mp: 0,
};
/// Authored offline source: the first Beadeaux Zircon Quadav camp body,
/// unique among rows.
pub const DANCER_SOURCE_ROW: Source = Source {
    job: Job::Dancer,
    ordinal: 147,
    actor: 0x01093025,
    kind: Acquisition::Kill,
    chance: 5,
};
pub const SCHOLAR_SOURCE: &str = include_str!("../../content/campaign/stars-scholar.txt");
/// Authored SCH controller on the same verified WAR body and arena.
pub const SCHOLAR_MAAT: u32 = 0x0108b019;
pub const SCHOLAR_TRIAL: Trial = Trial {
    job: Job::Scholar,
    testimony: Item::ScholarTestimony,
    ordinal: 139,
    hp: 3300,
    mp: 0,
};
/// Authored offline source: the second Beadeaux Zircon Quadav camp body,
/// unique among rows.
pub const SCHOLAR_SOURCE_ROW: Source = Source {
    job: Job::Scholar,
    ordinal: 147,
    actor: 0x01093026,
    kind: Acquisition::Kill,
    chance: 5,
};
pub const TESTIMONIES: [Item; 19] = [
    Item::WarriorTestimony,
    Item::MonkTestimony,
    Item::WhiteMageTestimony,
    Item::BlackMageTestimony,
    Item::RedMageTestimony,
    Item::ThiefTestimony,
    Item::PaladinTestimony,
    Item::DarkKnightTestimony,
    Item::RangerTestimony,
    Item::SamuraiTestimony,
    Item::BeastmasterTestimony,
    Item::DragoonTestimony,
    Item::SummonerTestimony,
    Item::BardTestimony,
    Item::NinjaTestimony,
    Item::BlueMageTestimony,
    Item::CorsairTestimony,
    Item::DancerTestimony,
    Item::ScholarTestimony,
];
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Trial {
    pub job: Job,
    pub testimony: Item,
    pub ordinal: u16,
    pub hp: u16,
    pub mp: u16,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn samurai_stars_unique_testimony_and_revision_five_preserve_ranger_and_older_records() {
        validate_samurai_definition().unwrap();
        let (mut c, mut p, mut bag) = fixture(Job::Samurai, 70);
        assert!(p.accept(c, true).unwrap());
        assert!(bag.remove(Item::SamuraiTestimony, 1));
        let source = SAMURAI_SOURCE_ROW;
        assert_eq!(source.actor, 0x01097180);
        assert!(SOURCES
            .iter()
            .chain([
                &PALADIN_SOURCE_ROW,
                &DARK_KNIGHT_SOURCE_ROW,
                &RANGER_SOURCE_ROW
            ])
            .all(|row| row.actor != source.actor));
        assert_eq!(
            acquire(
                p,
                source.ordinal,
                source.actor,
                source.kind,
                0,
                &mut bag,
                Storage::default()
            ),
            Some((Item::SamuraiTestimony, true))
        );
        assert_eq!(
            acquire(
                p,
                source.ordinal,
                source.actor,
                source.kind,
                0,
                &mut bag,
                Storage::default()
            ),
            Some((Item::SamuraiTestimony, false))
        );
        assert_eq!(bag.count(Item::SamuraiTestimony), 1);
        assert!(p.invite(c, bag));
        assert!(p.admit(&mut c, SAMURAI_TRIAL.ordinal, &mut bag));
        assert_eq!(bag.count(Item::SamuraiTestimony), 0);
        assert!(p.engage());
        assert!(p.damage_resolved(true, SAMURAI_TRIAL.hp / 5));
        let bytes = p.encode().unwrap();
        assert_eq!(&bytes[8..12], &5u32.to_le_bytes());
        assert!(p.samurai_trials_used());
        assert_eq!(Progress::decode(&bytes).unwrap(), p);
        let mut forged = bytes;
        forged[8..12].copy_from_slice(&4u32.to_le_bytes());
        forged[12..20].copy_from_slice(&ranger_identity().to_le_bytes());
        assert!(Progress::decode(&forged).is_err());
        for job in [Job::Warrior, Job::Paladin, Job::DarkKnight, Job::Ranger] {
            let (mut c, mut p, b) = fixture(job, 70);
            assert!(p.accept(c, true).unwrap());
            assert!(p.invite(c, b));
            let mut b = b;
            assert!(p.admit(&mut c, trial(job).ordinal, &mut b));
            let bytes = p.encode().unwrap();
            assert!(!p.samurai_trials_used());
            assert_eq!(Progress::decode(&bytes).unwrap().encode().unwrap(), bytes);
        }
    }
    #[test]
    fn ranger_stars_unique_source_and_revision_four_preserve_older_records() {
        validate_ranger_definition().unwrap();
        let (mut career, mut p, mut bag) = fixture(Job::Ranger, 70);
        assert!(p.accept(career, true).unwrap());
        assert!(bag.remove(Item::RangerTestimony, 1));
        let source = RANGER_SOURCE_ROW;
        assert_eq!(source.actor, 0x01094001);
        assert_eq!(source.chance, 5);
        assert!(SOURCES.iter().all(|row| row.actor != source.actor));
        assert_eq!(
            acquire(
                p,
                source.ordinal,
                source.actor,
                source.kind,
                0,
                &mut bag,
                Storage::default()
            ),
            Some((Item::RangerTestimony, true))
        );
        assert_eq!(
            acquire(
                p,
                source.ordinal,
                source.actor,
                source.kind,
                0,
                &mut bag,
                Storage::default()
            ),
            Some((Item::RangerTestimony, false))
        );
        assert_eq!(bag.count(Item::RangerTestimony), 1);
        assert!(p.invite(career, bag));
        assert!(p.admit(&mut career, RANGER_TRIAL.ordinal, &mut bag));
        assert_eq!(bag.count(Item::RangerTestimony), 0);
        assert!(p.engage());
        assert!(p.damage_resolved(true, RANGER_TRIAL.hp / 5));
        assert!(p.ranger_trials_used());
        assert!(p.won(Job::Ranger));
        let bytes = p.encode().unwrap();
        assert_eq!(&bytes[8..12], &4u32.to_le_bytes());
        assert_eq!(Progress::decode(&bytes).unwrap(), p);
        let mut forged = bytes;
        forged[8..12].copy_from_slice(&3u32.to_le_bytes());
        forged[12..20].copy_from_slice(&dark_knight_identity().to_le_bytes());
        assert!(Progress::decode(&forged).is_err());
        for job in [Job::Warrior, Job::Paladin, Job::DarkKnight] {
            let (mut c, mut old, mut b) = fixture(job, 70);
            assert!(old.accept(c, true).unwrap());
            b.add(trial(job).testimony, 1);
            assert!(old.invite(c, b));
            assert!(old.admit(&mut c, trial(job).ordinal, &mut b));
            let old_bytes = old.encode().unwrap();
            assert_eq!(
                Progress::decode(&old_bytes).unwrap().encode().unwrap(),
                old_bytes
            );
            assert!(!old.ranger_trials_used());
        }
    }
    #[test]
    fn paladin_testimony_uses_a_real_kill_source_and_remains_rare() {
        let (c, p, _) = fixture(Job::Paladin, 66);
        validate_definition().unwrap();
        assert_eq!(
            trial(Job::Paladin).testimony.testimony_job(),
            Some(Job::Paladin)
        );
        let source = PALADIN_SOURCE_ROW;
        let enemy = crate::enemies::builtin()
            .unwrap()
            .actor(source.actor)
            .unwrap();
        assert!(enemy.hp > 0 && enemy.level >= 60);
        let mut bag = Bag::default();
        assert_eq!(
            acquire(
                p,
                source.ordinal,
                source.actor,
                source.kind,
                1,
                &mut bag,
                Storage::default()
            ),
            None,
        );
        assert_eq!(
            acquire(
                p,
                source.ordinal,
                source.actor,
                source.kind,
                5,
                &mut bag,
                Storage::default()
            ),
            Some((Item::PaladinTestimony, true)),
        );
        assert_eq!(
            acquire(
                p,
                source.ordinal,
                source.actor,
                source.kind,
                10,
                &mut bag,
                Storage::default()
            ),
            Some((Item::PaladinTestimony, false)),
        );
        assert_eq!(bag.count(Item::PaladinTestimony), 1);
        assert_eq!(crate::melee_skills::career_level(c), 66);
    }

    #[test]
    fn paladin_trial_pays_once_survives_retry_and_earns_cap75_without_exp_grants() {
        let (mut c, mut p, mut bag) = fixture(Job::Paladin, 66);
        assert!(p.accept(c, true).unwrap());
        assert!(p.invite(c, bag));
        let before = bag;
        assert!(!p.admit(&mut c, 146, &mut bag));
        assert_eq!(bag, before);
        assert!(p.admit(&mut c, 139, &mut bag));
        assert_eq!(bag.count(Item::PaladinTestimony), 0);
        assert!(!p.admit(&mut c, 139, &mut bag));
        assert_eq!(p.attempts(), 1);
        let bytes = p.encode().unwrap();
        assert_eq!(u32::from_le_bytes(bytes[8..12].try_into().unwrap()), 2);
        p = Progress::decode(&bytes).unwrap();
        assert!(p.fail(Reason::Withdraw));
        assert!(p.leave(&mut c).unwrap());
        assert!(!p.invite(c, bag), "a retry never refunds its testimony");
        assert!(bag.add(Item::PaladinTestimony, 1));
        assert!(p.invite(c, bag));
        assert!(p.admit(&mut c, 139, &mut bag));
        assert_eq!(p.attempts(), 2);
        assert!(p.engage());
        assert!(!p.damage_resolved(true, PALADIN_TRIAL.hp / 5 + 1));
        assert!(p.damage_resolved(true, PALADIN_TRIAL.hp / 5));
        assert!(p.won(Job::Paladin));
        assert!(!p.won(Job::Ninja));
        assert!(
            !p.report(&mut c).unwrap(),
            "report requires a checked battlefield exit"
        );
        assert!(p.leave(&mut c).unwrap());
        let before_xp = c.xp_of(Job::Paladin);
        assert!(p.report(&mut c).unwrap());
        assert_eq!(c.xp_of(Job::Paladin), before_xp);
        assert_eq!(crate::job_content::rules_for(c).unwrap().level_cap(), 75);
        assert!(!p.report(&mut c).unwrap());
        let saved = p.encode().unwrap();
        assert_eq!(Progress::decode(&saved).unwrap(), p);
        p.validate(c, true, bag, Storage::default()).unwrap();
        let target = crate::campaign::progression()
            .unwrap()
            .threshold(75)
            .unwrap();
        c.award(
            target.saturating_sub(c.xp_of(Job::Paladin)),
            crate::job_content::rules_for(c).unwrap(),
        )
        .unwrap();
        assert_eq!(crate::melee_skills::career_level(c), 75);
    }

    #[test]
    fn paladin_records_do_not_reinterpret_the_six_job_star1_schema() {
        let (_, p, _) = fixture(Job::Warrior, 66);
        let old = p.encode().unwrap();
        assert_eq!(&old[8..12], &1u32.to_le_bytes());
        assert_eq!(&old[12..20], &identity().to_le_bytes());
        assert_eq!(Progress::decode(&old).unwrap().encode().unwrap(), old);
        let (_, mut p, bag) = fixture(Job::Paladin, 66);
        let c = fixture(Job::Paladin, 66).0;
        assert!(p.accept(c, true).unwrap());
        assert!(p.invite(c, bag));
        let mut forged = p.encode().unwrap();
        forged[8..12].copy_from_slice(&1u32.to_le_bytes());
        forged[12..20].copy_from_slice(&identity().to_le_bytes());
        assert!(
            Progress::decode(&forged).is_err(),
            "PLD never hides in a STAR1 record"
        );
    }

    #[test]
    fn dark_knight_trial_uses_unique_kill_source_paid_admission_and_revision3() {
        validate_dark_knight_definition().unwrap();
        let (mut c, mut p, mut bag) = fixture(Job::DarkKnight, 66);
        assert!(p.accept(c, true).unwrap());
        assert!(p.invite(c, bag));
        let before = bag;
        assert!(!p.admit(&mut c, 144, &mut bag));
        assert_eq!(bag, before);
        assert!(p.admit(&mut c, 139, &mut bag));
        assert_eq!(bag.count(Item::DarkKnightTestimony), 0);
        assert_eq!(p.attempts(), 1);
        assert!(p.expanded_trials_used());
        let bytes = p.encode().unwrap();
        assert_eq!(&bytes[8..12], &3u32.to_le_bytes());
        p = Progress::decode(&bytes).unwrap();
        let mut forged = bytes;
        forged[8..12].copy_from_slice(&2u32.to_le_bytes());
        forged[12..20].copy_from_slice(&paladin_identity().to_le_bytes());
        assert!(
            Progress::decode(&forged).is_err(),
            "DRK cannot hide in old PLD revision"
        );
        assert!(p.engage());
        assert!(p.damage_resolved(true, DARK_KNIGHT_TRIAL.hp / 5));
        assert!(p.won(Job::DarkKnight));
        assert!(p.leave(&mut c).unwrap());
        let xp = c.xp_of(Job::DarkKnight);
        assert!(p.report(&mut c).unwrap());
        assert_eq!(c.xp_of(Job::DarkKnight), xp);
        assert_eq!(Progress::decode(&p.encode().unwrap()).unwrap(), p);
        assert_eq!(crate::job_content::rules_for(c).unwrap().level_cap(), 75);
    }

    #[test]
    fn dark_knight_testimony_drops_only_from_its_normal_kill_and_is_rare() {
        let (_, p, _) = fixture(Job::DarkKnight, 66);
        let source = DARK_KNIGHT_SOURCE_ROW;
        let mut bag = Bag::default();
        assert_eq!(
            acquire(
                p,
                source.ordinal,
                source.actor,
                Acquisition::Steal,
                5,
                &mut bag,
                Storage::default()
            ),
            None
        );
        assert_eq!(
            acquire(
                p,
                source.ordinal,
                source.actor,
                Acquisition::Kill,
                1,
                &mut bag,
                Storage::default()
            ),
            None
        );
        assert_eq!(
            acquire(
                p,
                source.ordinal,
                source.actor,
                Acquisition::Kill,
                5,
                &mut bag,
                Storage::default()
            ),
            Some((Item::DarkKnightTestimony, true))
        );
        assert_eq!(
            acquire(
                p,
                source.ordinal,
                source.actor,
                Acquisition::Kill,
                10,
                &mut bag,
                Storage::default()
            ),
            Some((Item::DarkKnightTestimony, false))
        );
        assert_eq!(bag.count(Item::DarkKnightTestimony), 1);
        let (mut career, mut earned, mut admission_bag) = fixture(Job::DarkKnight, 66);
        assert!(earned.accept(career, true).unwrap());
        assert!(earned.invite(career, admission_bag));
        assert!(earned.admit(&mut career, DARK_KNIGHT_TRIAL.ordinal, &mut admission_bag));
        assert!(earned.engage());
        assert!(earned.damage_resolved(true, DARK_KNIGHT_TRIAL.hp / 5));
        assert!(earned.leave(&mut career).unwrap());
        assert!(earned.report(&mut career).unwrap());
        assert!(earned.won(Job::DarkKnight));
        assert!(earned.encode().is_ok());
        let staged = Progress {
            wins: earned.wins | (1 << (Job::Beastmaster as u8 - 1)),
            ..earned
        };
        assert!(
            staged.encode().is_ok(),
            "BST has an implemented independent trial receipt"
        );
        let dragoon = Progress {
            wins: earned.wins | (1 << (Job::Dragoon as u8 - 1)),
            ..earned
        };
        assert!(
            dragoon.encode().is_ok(),
            "DRG has an independent wyvern trial receipt"
        );
        let summoner = Progress {
            wins: earned.wins | (1 << (Job::Summoner as u8 - 1)),
            ..earned
        };
        assert!(
            summoner.encode().is_ok(),
            "SMN has an independent finite-avatar trial receipt"
        );
        let forged = Progress {
            wins: earned.wins | (1 << (Job::Puppetmaster as u8 - 1)),
            ..earned
        };
        assert!(
            forged.encode().is_err(),
            "Puppetmaster remains prohibited until its automaton/trial slice is complete"
        );
    }

    fn fixture(job: Job, level: u8) -> (Career, Progress, Bag) {
        let mut c =
            Career::start_campaign_encounters(job, crate::campaign::Campaign::SanDoria).unwrap();
        c.unlock_first_limit_break().unwrap();
        c.unlock_mountains().unwrap();
        c.unlock_crests().unwrap();
        c.unlock_clouds().unwrap();
        c.award(
            crate::campaign::progression()
                .unwrap()
                .threshold(level)
                .unwrap(),
            crate::job_content::rules_for(c).unwrap(),
        )
        .unwrap();
        let mut p = Progress::default();
        p.adopt(c, true, true).unwrap();
        let mut b = Bag::default();
        b.add(trial(job).testimony, 1);
        (c, p, b)
    }
    fn admitted(job: Job) -> (Career, Progress, Bag) {
        let (mut c, mut p, mut b) = fixture(job, 66);
        assert!(p.accept(c, true).unwrap());
        assert!(p.invite(c, b));
        assert!(p.admit(&mut c, trial(job).ordinal, &mut b));
        (c, p, b)
    }
    #[test]
    fn puppetmaster_trial_stars_context_preserves_legacy_and_empty_context_transactions() {
        // The adapter must preserve even disabled-record short-circuit behavior.
        let mut disabled = Progress::default();
        assert_eq!(disabled.accept(Career::default(), false), Ok(false));
        assert_eq!(
            disabled.accept_with_context(Career::default(), false, None),
            Ok(false)
        );
        for context in [
            None,
            Some(IndependentContext::from_validated_puppetmaster(
                false, false,
            )),
        ] {
            for job in Job::ALL {
                let (mut old_career, mut old, mut old_bag) = fixture(job, 66);
                let (mut career, mut current, mut bag) = (old_career, old, old_bag);
                assert_eq!(
                    old.accept(old_career, true),
                    current.accept_with_context(career, true, context)
                );
                assert_eq!(old.invite(old_career, old_bag), current.invite(career, bag));
                assert_eq!(
                    old.admit(&mut old_career, trial(job).ordinal, &mut old_bag),
                    current.admit(&mut career, trial(job).ordinal, &mut bag)
                );
                assert!(old.engage());
                assert!(current.engage());
                assert!(old.damage_resolved(true, trial(job).hp / 5));
                assert!(current.damage_resolved(true, trial(job).hp / 5));
                assert!(old.leave(&mut old_career).unwrap());
                assert!(current.leave(&mut career).unwrap());
                assert_eq!(
                    old.report(&mut old_career),
                    current.report_with_context(&mut career, context)
                );
                assert_eq!(
                    (old_career, old_bag, old.encode().unwrap()),
                    (career, bag, current.encode().unwrap())
                );
                assert_eq!(
                    crate::job_content::rules_for(career).unwrap().level_cap(),
                    75
                );
                assert_eq!(
                    old.validate(old_career, true, old_bag, Storage::default()),
                    current.validate_with_context(career, true, bag, Storage::default(), context)
                );
            }
        }
    }
    #[test]
    fn puppetmaster_trial_stars_context_reported_cap_never_supplies_a_maat_win() {
        let (mut career, mut stars, mut bag) = fixture(Job::Warrior, 66);
        // Unit-test the trusted cap boundary without manufacturing a Stars win.
        // Actual PUP trial/report production callers are intentionally absent.
        career.unlock_stars().unwrap();
        let context = Some(IndependentContext::from_validated_puppetmaster(true, false));
        let empty = stars.encode().unwrap();
        assert!(stars
            .validate(career, true, bag, Storage::default())
            .is_err());
        stars
            .validate_with_context(career, true, bag, Storage::default(), context)
            .unwrap();
        assert_eq!(stars.encode().unwrap(), empty);
        assert!(!stars.accept(career, true).unwrap());
        assert!(stars.accept_with_context(career, true, context).unwrap());
        assert!(!stars.completed());
        assert_eq!(stars.wins, 0);
        let before = (career, stars);
        assert!(!stars.report_with_context(&mut career, context).unwrap());
        assert_eq!((career, stars), before);
        // A later ordinary Maat attempt still pays its matching testimony and
        // must genuinely engage, concede and exit before its own report.
        assert!(stars.invite(career, bag));
        assert!(stars.admit(&mut career, trial(Job::Warrior).ordinal, &mut bag));
        assert_eq!(bag.count(Item::WarriorTestimony), 0);
        stars
            .validate_with_context(career, true, bag, Storage::default(), context)
            .unwrap();
        assert!(stars.engage());
        assert!(!stars.damage_resolved(true, trial(Job::Warrior).hp / 5 + 1));
        assert!(stars.damage_resolved(true, trial(Job::Warrior).hp / 5));
        assert!(stars.won(Job::Warrior));
        assert!(!stars.won(Job::Puppetmaster));
        assert!(!stars.report_with_context(&mut career, context).unwrap());
        assert!(stars.leave(&mut career).unwrap());
        let before_report = (career, stars);
        assert!(stars.report(&mut career).is_err());
        assert_eq!(
            (career, stars),
            before_report,
            "legacy report still rejects an external cap"
        );
        assert!(stars.report_with_context(&mut career, context).unwrap());
        assert_eq!(
            career, before_report.0,
            "already-earned cap cannot rewrite EXP, jobs or resources"
        );
        assert!(stars.completed());
        assert!(!stars.won(Job::Puppetmaster));
        stars
            .validate(career, true, bag, Storage::default())
            .unwrap();
        assert!(!stars.report_with_context(&mut career, context).unwrap());
        assert_eq!(Progress::decode(&stars.encode().unwrap()).unwrap(), stars);
    }
    #[test]
    fn puppetmaster_trial_stars_context_inside_without_cap_preserves_stars_and_blocks_acceptance() {
        let (mut career, mut stars, _) = fixture(Job::Puppetmaster, 66);
        career.set_solo_trial(true).unwrap();
        let context = Some(IndependentContext::from_validated_puppetmaster(false, true));
        let before = (career, stars.encode().unwrap());
        assert!(stars
            .validate(career, true, Bag::default(), Storage::default())
            .is_err());
        stars
            .validate_with_context(career, true, Bag::default(), Storage::default(), context)
            .unwrap();
        assert!(!stars.accept_with_context(career, true, context).unwrap());
        assert!(!stars.report_with_context(&mut career, context).unwrap());
        assert_eq!((career, stars.encode().unwrap()), before);
        assert_eq!(
            crate::job_content::rules_for(career).unwrap().level_cap(),
            70
        );
        assert_eq!(stars.wins, 0);
    }
    #[test]
    fn puppetmaster_trial_stars_context_rejects_malformed_caps_solo_jobs_and_overlapping_trials() {
        let (career, mut stars, _) = fixture(Job::Puppetmaster, 66);
        for context in [
            IndependentContext::from_validated_puppetmaster(true, false),
            IndependentContext::from_validated_puppetmaster(false, true),
        ] {
            let before = (career, stars);
            assert!(stars
                .validate_with_context(
                    career,
                    true,
                    Bag::default(),
                    Storage::default(),
                    Some(context)
                )
                .is_err());
            assert!(stars
                .accept_with_context(career, true, Some(context))
                .is_err());
            let mut report_career = career;
            assert!(stars
                .report_with_context(&mut report_career, Some(context))
                .is_err());
            assert_eq!((report_career, stars), before);
        }
        for (job, level) in [(Job::Warrior, 66), (Job::Puppetmaster, 65)] {
            let (mut career, stars, _) = fixture(job, level);
            career.set_solo_trial(true).unwrap();
            assert!(stars
                .validate_with_context(
                    career,
                    true,
                    Bag::default(),
                    Storage::default(),
                    Some(IndependentContext::from_validated_puppetmaster(false, true))
                )
                .is_err());
        }
        let (mut career, stars, bag) = admitted(Job::Warrior);
        assert!(stars
            .validate_with_context(
                career,
                true,
                bag,
                Storage::default(),
                Some(IndependentContext::from_validated_puppetmaster(false, true))
            )
            .is_err());
        assert!(career.solo_trial());
        career.set_solo_trial(false).unwrap();
        assert!(stars
            .validate_with_context(
                career,
                true,
                bag,
                Storage::default(),
                Some(IndependentContext::from_validated_puppetmaster(
                    false, false
                ))
            )
            .is_err());
        let (mut career, stars, bag) = fixture(Job::Warrior, 66);
        career.unlock_stars().unwrap();
        assert!(stars
            .validate_with_context(
                career,
                true,
                bag,
                Storage::default(),
                Some(IndependentContext::from_validated_puppetmaster(
                    false, false
                ))
            )
            .is_err());
    }
    fn trial_host(job: Job) -> crate::authority::Authority {
        trial_host_rules(job, false)
    }
    fn trial_host_rules(job: Job, special: bool) -> crate::authority::Authority {
        use crate::{
            area::{Actor, Binding, Definition, Role},
            authority::Authority,
            collision::CollisionWorld,
            party::Member,
        };
        use glam::{Vec2, Vec3};
        let (mut c, mut stars, bag) = fixture(job, 70);
        c.recruit_companion(Member::SanDoriaHealer).unwrap();
        c.invite_companion(Member::SanDoriaHealer).unwrap();
        let scene = crate::landscapes::VERIFIED
            .iter()
            .find(|a| a.area == trial(job).ordinal)
            .unwrap()
            .scene;
        let area = std::sync::Arc::new(
            Definition::new_with_spawn(
                Binding {
                    scene,
                    area_ordinal: trial(job).ordinal,
                    entity_slot: 6720 + u32::from(trial(job).ordinal),
                    entity_source: 1,
                    area_source: 1,
                },
                vec![Actor {
                    id: maat_actor(job),
                    source_row: 1,
                    name: "Private Maat fixture".into(),
                    role: Role::Hostile,
                    home: Vec3::new(8., 0., 0.),
                    radius: 0.3,
                    height: 1.8,
                }],
                Vec3::ZERO,
            )
            .unwrap(),
        );
        let mut h = Authority::new_area(
            CollisionWorld::new([
                [[-40., 0., -40.], [40., 0., 40.], [40., 0., -40.]],
                [[-40., 0., -40.], [-40., 0., 40.], [40., 0., 40.]],
            ]),
            Vec2::ZERO,
            scene,
            area.clone(),
        )
        .unwrap()
        .with_character_storage()
        .unwrap()
        .with_clouds_content(true)
        .unwrap()
        .with_control_content(true)
        .unwrap()
        .with_royal_content(true)
        .unwrap()
        .with_stars_content(true)
        .unwrap()
        .with_steal_content(true)
        .unwrap()
        .with_special_content(special)
        .unwrap();
        let mut cp = h.checkpoint();
        cp.career = c;
        cp.inventory = bag;
        {
            let cp = cp.data_mut();
            cp.inventory.enable_loadout(c, cp.journey).unwrap();
        }
        {
            let cp = cp.data_mut();
            cp.wallet = cp.wallet.prepare();
        }
        cp.real_magic.adopt(c).unwrap();
        cp.real_magic.adopt_party(c).unwrap();
        cp.real_magic.adopt_support(c).unwrap();
        cp.party_battle = crate::party_battle::State::adopt(c).unwrap();
        cp.party_battle.adopt_tiered_magic().unwrap();
        cp.party_battle.hurt(Member::SanDoriaHealer, 17);
        cp.tactical = crate::tactical::Tactical::start(c).unwrap();
        cp.tactical.adopt_melee(c, [0; 4]).unwrap();
        crate::melee_skills::project_studies(&mut cp);
        cp.tactical.abilities.adopt(c, true).unwrap();
        cp.real_magic.adopt_control(c, true).unwrap();
        cp.royal_mission.adopt(true, true).unwrap();
        if special {
            {
                let cp = cp.data_mut();
                cp.special.adopt(cp.career, true).unwrap();
            }
        }
        cp.limit_break = crate::limit_break::Progress {
            stage: 2,
            mountains: crate::limit_break::mountains::Progress::from_bytes([2, 7]),
            crests: crate::limit_break::crests::Progress::unpack([
                2 | (7 << 2) | (5 << 5),
                15,
                0,
                0,
                0,
                0,
            ]),
            clouds: crate::limit_break::clouds::Progress::from_header(
                crate::limit_break::QUEST_ID | (2 << 8) | (15 << 10),
            )
            .unwrap(),
        };
        cp.limit_break.validate(c).unwrap();
        assert!(stars.accept(c, true).unwrap());
        assert!(stars.invite(c, cp.inventory));
        cp.stars = stars;
        cp.steal.adopt(c, true).unwrap();
        cp.steal_claims = crate::steal::Claims::new(&area);
        cp.health.hp = crate::resources::caps(c).hp - 20;
        cp.magic.mana = crate::resources::caps(c).mp.saturating_sub(11);
        h.restore(cp.clone()).unwrap();
        h
    }
    fn send(h: &mut crate::authority::Authority, command: crate::authority::Command) -> bool {
        h.receive(
            &crate::authority::Request {
                sequence: h.next_sequence(),
                command,
            }
            .encode()
            .unwrap(),
        )
        .unwrap()
    }
    #[test]
    fn host_refusal_starts_nothing_without_the_matching_testimony_or_in_the_wrong_arena() {
        let mut h = trial_host_rules(Job::Warrior, true);
        let mut cp = h.checkpoint();
        {
            let cp = cp.data_mut();
            cp.special.adopt(cp.career, true).unwrap();
        }
        h.restore(cp.clone()).unwrap();
        assert!(!h.state().maat.enabled());
        // The matching testimony is the paid admission token: without it the
        // engine names its own refusal and no attempt, testimony or state moves.
        let mut missing = h.checkpoint();
        assert!(missing.inventory.remove(Item::WarriorTestimony, 1));
        h.restore(missing.clone()).unwrap();
        assert_eq!(
            h.state().stars_admission_blocker(),
            Some("Bring the testimony for your invited main job")
        );
        let refused = h.checkpoint();
        assert!(!h.admit_stars_trial().unwrap());
        assert_eq!(h.checkpoint(), refused);
        assert_eq!(h.state().stars.attempts(), 0);
        assert!(!h.state().stars.inside());
        assert!(!h.state().career.solo_trial());
        assert!(!h.state().maat.enabled());
        // Another job's invitation in this arena is refused, not started.
        let mut wrong = h.checkpoint();
        assert!(wrong.inventory.add(Item::WarriorTestimony, 1));
        wrong.stars.job = Some(Job::Monk);
        h.restore(wrong.clone()).unwrap();
        assert_eq!(
            h.state().stars_admission_blocker(),
            Some("Enter the arena named in Maat's invitation")
        );
        let refused = h.checkpoint();
        assert!(!h.admit_stars_trial().unwrap());
        assert_eq!(h.checkpoint(), refused);
        assert!(!h.state().maat.enabled());
        assert_eq!(h.state().inventory.count(Item::WarriorTestimony), 1);
        // The matching job, arena and testimony start the real Maat duel.
        let mut ready = h.checkpoint();
        ready.stars.job = Some(Job::Warrior);
        h.restore(ready.clone()).unwrap();
        assert!(h.admit_stars_trial().unwrap());
        assert!(h.state().maat.enabled());
        assert_eq!(h.state().maat.job(), Some(Job::Warrior));
        assert_eq!(h.state().stars.attempts(), 1);
        assert_eq!(h.state().stars.phase(), Phase::Preparing);
        assert!(h.state().career.solo_trial());
        assert_eq!(h.state().inventory.count(Item::WarriorTestimony), 0);
    }
    #[test]
    fn host_admission_preparation_pause_restart_timeout_and_exit_keep_paid_state() {
        use crate::authority::Command;
        let mut overlap = trial_host(Job::Warrior);
        overlap
            .relocate_within_area(glam::Vec3::new(8., 0., 0.), 0.)
            .unwrap();
        let refused = overlap.checkpoint();
        assert!(!overlap.admit_stars_trial().unwrap());
        assert_eq!(overlap.checkpoint(), refused);
        let mut h = trial_host(Job::Warrior);
        let before = h.checkpoint();
        assert!(h.admit_stars_trial().unwrap());
        assert!(!h.admit_stars_trial().unwrap());
        assert_eq!(h.state().inventory.count(Item::WarriorTestimony), 0);
        assert!(h.state().career.party().members().next().is_none());
        assert_eq!(h.state().career.saved_party(), before.career.saved_party());
        assert_eq!(
            h.state().party_battle.without_poses(),
            before.party_battle.without_poses()
        );
        assert_eq!(h.state().health, before.health);
        assert_eq!(h.state().magic.mana, before.magic.mana);
        assert!(!send(&mut h, Command::Respawn));
        assert!(send(
            &mut h,
            Command::SelectTarget(Some(maat_actor(Job::Warrior)))
        ));
        h.advance(1. / 60.).unwrap();
        assert_eq!(h.state().stars.elapsed(), 1);
        assert_eq!(h.state().stars.phase(), Phase::Preparing);
        assert!(h.state().practice.is_none());
        let saved = h.checkpoint();
        let mut resumed = trial_host(Job::Warrior);
        resumed.restore(saved.clone()).unwrap();
        assert_eq!(resumed.checkpoint(), saved);
        send(&mut resumed, Command::TogglePause);
        resumed.advance(0.1).unwrap();
        assert_eq!(resumed.state().stars.elapsed(), 1);
        send(&mut resumed, Command::TogglePause);
        let mut deadline = resumed.checkpoint();
        for _ in 1..DEADLINE - 1 {
            deadline.stars.advance_tick(true);
        }
        resumed.restore(deadline.clone()).unwrap();
        assert!(send(&mut resumed, Command::Emote(crate::emote::Kind::Wave)));
        resumed.advance(1. / 60.).unwrap();
        assert_eq!(resumed.state().stars.reason(), Reason::Timeout);
        assert!(resumed.state().career.solo_trial());
        assert!(!resumed
            .exit_stars_trial(glam::Vec3::new(0., 10., 0.), 0.)
            .unwrap_or(false));
        assert!(resumed.state().career.solo_trial());
        assert!(resumed.exit_stars_trial(glam::Vec3::ZERO, 0.).unwrap());
        assert_eq!(resumed.state().career, before.career);
        assert_eq!(resumed.state().health.hp, before.health.hp);
        assert_eq!(resumed.state().magic.mana, before.magic.mana);
        assert_eq!(resumed.state().progression, before.progression);
        assert_eq!(resumed.state().wallet, before.wallet);
    }
    #[test]
    fn trial_defeat_requires_home_service_and_retains_failure_without_a_free_retry() {
        use crate::authority::Command;
        let mut h = trial_host(Job::Warrior);
        assert!(h.admit_stars_trial().unwrap());
        let mut cp = h.checkpoint();
        cp.health.hp = 0;
        h.restore(cp.clone()).unwrap();
        h.advance(1. / 60.).unwrap();
        assert_eq!(h.state().stars.reason(), Reason::Defeat);
        assert!(h.state().stars.inside());
        assert!(!send(&mut h, Command::Respawn));
        let before = h.checkpoint();
        let recovered = h.recovered_checkpoint().unwrap();
        assert_eq!(
            h.checkpoint(),
            before,
            "preparation does not publish a recovery"
        );
        assert_eq!(recovered.stars.reason(), Reason::Defeat);
        assert!(!recovered.stars.inside());
        assert!(!recovered.career.solo_trial());
        assert_eq!(recovered.inventory.count(Item::WarriorTestimony), 0);
        assert_eq!(recovered.stars.attempts(), 1);
        assert_eq!(recovered.career.saved_party(), before.career.saved_party());
        assert_eq!(recovered.steal, before.steal);
        assert_eq!(recovered.wallet, before.wallet);
        assert_eq!(recovered.progression, before.progression);
    }
    #[test]
    fn host_real_cure_counts_actual_healing_and_concedes_without_victory_rewards() {
        use crate::{
            authority::Command,
            jobs::SpellId,
            practice::{Opponent, Round},
            spellbook::Spell,
        };
        let mut h = trial_host(Job::WhiteMage);
        assert!(h.admit_stars_trial().unwrap());
        let mut cp = h.checkpoint();
        {
            let cp = cp.data_mut();
            cp.career
                .learn(
                    SpellId::new(1).unwrap(),
                    crate::job_content::rules_for(cp.career).unwrap(),
                )
                .unwrap();
        }
        cp.stars.engage();
        assert!(!cp.stars.healing_resolved(true, 4990));
        {
            let cp = cp.data_mut();
            cp.health.hp = crate::resources::caps(cp.career).hp - 10;
        }
        {
            let cp = cp.data_mut();
            cp.practice = Some(
                Round::for_career(
                    Opponent::Area(maat_actor(Job::WhiteMage)),
                    cp.health.hp,
                    cp.career,
                )
                .unwrap(),
            );
        }
        {
            let cp = cp.data_mut();
            cp.area_motion = crate::area_motion::Motion::from_population(
                h.state().area.as_deref().unwrap(),
                &cp.area_combat,
                cp.practice,
            );
        }
        // Private resource/timer fixture: Maat stays outside melee for this cast.
        h.restore(cp.clone()).unwrap();
        assert!(send(&mut h, Command::CastReal(Spell::Cure)));
        let paid = h.checkpoint();
        for _ in 0..Spell::Cure.definition().casting_ticks + 2 {
            h.advance(1. / 60.).unwrap();
        }
        assert_eq!(h.state().stars.phase(), Phase::Won);
        assert_eq!(h.state().stars.reason(), Reason::Healing);
        assert_eq!(h.state().stars.healed(), 5000);
        assert!(!h.state().practice.unwrap().active());
        assert_eq!(h.state().progression, paid.progression);
        assert_eq!(h.state().wallet, paid.wallet);
        assert_eq!(h.state().career, paid.career);
        assert_eq!(h.state().magic.mana, paid.magic.mana);
        let saved = h.checkpoint();
        let mut resumed = trial_host(Job::WhiteMage);
        resumed.restore(saved.clone()).unwrap();
        assert_eq!(resumed.checkpoint(), saved);
    }
    #[test]
    fn host_thief_normal_steal_concedes_and_failed_return_cannot_refund_or_repeat() {
        use crate::authority::Command;
        let mut h = trial_host(Job::Thief);
        assert!(h.admit_stars_trial().unwrap());
        h.relocate_within_area(glam::Vec3::new(6., 0., 0.), 0.)
            .unwrap();
        let mut cp = h.checkpoint();
        let tick = (0..1000)
            .find(|t| {
                let mut b = cp.steal;
                b.begin(0, true, maat_actor(Job::Thief), *t) == Some(true)
            })
            .unwrap();
        cp.clock = crate::clock::WorldClock::decode(tick).unwrap();
        h.restore(cp.clone()).unwrap();
        assert!(send(
            &mut h,
            Command::SelectTarget(Some(maat_actor(Job::Thief)))
        ));
        let before = h.checkpoint();
        assert!(send(&mut h, Command::Steal));
        assert_eq!(h.state().stars.reason(), Reason::Steal);
        assert_eq!(h.state().inventory.count(Item::InstantWarp), 1);
        assert_eq!(h.state().steal.recast(0), crate::steal::RECAST);
        assert_eq!(h.state().practice.unwrap().enemy_hp, trial(Job::Thief).hp);
        assert!(!h.state().practice.unwrap().active());
        assert_eq!(h.state().career, before.career);
        assert_eq!(h.state().health, before.health);
        assert_eq!(h.state().progression, before.progression);
        assert_eq!(h.state().wallet, before.wallet);
        let saved = h.checkpoint();
        let mut resumed = trial_host(Job::Thief);
        resumed.restore(saved.clone()).unwrap();
        assert_eq!(resumed.checkpoint(), saved);
        assert!(!send(&mut resumed, Command::Steal));
        assert!(resumed
            .exit_stars_trial(glam::Vec3::new(8., 0., 0.), 0.)
            .is_err());
        assert_eq!(resumed.checkpoint(), saved);
        assert!(resumed
            .exit_stars_trial(glam::Vec3::new(0., 10., 0.), 0.)
            .is_err());
        assert_eq!(resumed.checkpoint(), saved);
        assert!(resumed.exit_stars_trial(glam::Vec3::ZERO, 0.).unwrap());
        assert_eq!(resumed.state().steal, saved.steal);
        assert_eq!(resumed.state().inventory, saved.inventory);
        assert_eq!(resumed.state().health, saved.health);
        assert!(!resumed.state().career.solo_trial());
        assert_eq!(
            crate::job_content::rules_for(resumed.state().career)
                .unwrap()
                .level_cap(),
            70
        );
    }
    #[test]
    fn solo_context_keeps_roster_knowledge_resources_and_subjob_selection_through_retry() {
        use crate::{jobs::ChangeContext, party::Member, spellbook::Spell};
        let (mut c, mut p, mut b) = fixture(Job::Warrior, 70);
        let rules = crate::job_content::rules_for(c).unwrap();
        let context = ChangeContext {
            at_job_change_location: true,
            alive: true,
            ..Default::default()
        };
        c.change_main(Job::WhiteMage, context, rules).unwrap();
        c.award(
            crate::campaign::progression()
                .unwrap()
                .threshold(35)
                .unwrap(),
            rules,
        )
        .unwrap();
        c.learn(
            crate::jobs::SpellId::new(Spell::Cure as u16).unwrap(),
            rules,
        )
        .unwrap();
        c.change_main(Job::Warrior, context, rules).unwrap();
        assert!(c.accept_elder_memories().unwrap());
        for item in crate::support_job::ITEMS {
            assert!(b.add(item, 1));
            assert_eq!(c.trade_elder_memories(&mut b), Some(item));
        }
        assert!(c.observe_support_zone());
        assert!(c.select_support(Some(Job::WhiteMage), context).unwrap());
        c.recruit_companion(Member::SanDoriaHealer).unwrap();
        c.invite_companion(Member::SanDoriaHealer).unwrap();
        let mut roster = c.saved_party();
        roster.restore_healer_resources(7, 50).unwrap();
        c.restore_party(roster).unwrap();
        assert!(c
            .can_cast(
                crate::jobs::SpellId::new(Spell::Cure as u16).unwrap(),
                rules
            )
            .unwrap());
        let full_caps = crate::resources::caps(c);
        let before = c;
        let old_record = c.encode(rules).unwrap();
        assert_eq!(u32::from_le_bytes(old_record[..4].try_into().unwrap()), 18);
        assert!(p.accept(c, true).unwrap());
        assert!(p.invite(c, b));
        assert!(p.admit(&mut c, 139, &mut b));
        assert!(c.solo_trial());
        assert!(p.inside());
        assert_eq!(c.saved_party(), roster);
        assert!(c.party().members().next().is_none());
        assert!(!c
            .can_cast(
                crate::jobs::SpellId::new(Spell::Cure as u16).unwrap(),
                rules
            )
            .unwrap());
        assert!(c.knows(crate::jobs::SpellId::new(Spell::Cure as u16).unwrap()));
        assert_eq!(c.support(), before.support());
        assert!(c.support_level_for_selected(rules).unwrap().is_none());
        assert!(crate::resources::caps(c).mp < full_caps.mp);
        assert!(!c.begin_healer_companion_cure());
        assert!(!c.recover_healer_companion_mp_on_rest());
        assert!(!c.invite_companion(Member::SanDoriaHealer).unwrap());
        assert!(!c.dismiss_companion(Member::SanDoriaHealer).unwrap());
        assert!(!c.select_support(None, context).unwrap());
        assert!(!c.change_main(Job::Monk, context, rules).unwrap());
        let record = c.encode(rules).unwrap();
        assert_eq!(u32::from_le_bytes(record[..4].try_into().unwrap()), 19);
        let mut restored = Career::decode(
            &record,
            crate::job_content::rules_for_record(&record).unwrap(),
        )
        .unwrap();
        restored.restore_party(roster).unwrap();
        assert_eq!(restored, c);
        p = Progress::decode(&p.encode().unwrap()).unwrap();
        p.validate(restored, true, b, Storage::default()).unwrap();
        assert!(p.validate(before, true, b, Storage::default()).is_err());
        assert!(
            !p.leave(&mut c).unwrap(),
            "cannot escape a live trial by clearing the flag"
        );
        assert!(p.fail(Reason::Withdraw));
        assert!(
            c.solo_trial(),
            "terminal battle remains solo until checked exit"
        );
        assert!(!p.invite(c, b));
        assert!(p.leave(&mut c).unwrap());
        assert!(!p.leave(&mut c).unwrap());
        assert_eq!(c, before);
        assert_eq!(c.encode(rules).unwrap(), old_record);
        assert!(c
            .can_cast(
                crate::jobs::SpellId::new(Spell::Cure as u16).unwrap(),
                rules
            )
            .unwrap());
        assert_eq!(c.party(), roster);
        assert_eq!(crate::resources::caps(c), full_caps);
        p.validate(c, true, b, Storage::default()).unwrap();
    }
    #[test]
    fn every_job_has_its_testimony_arena_and_earned_no_level_grant() {
        for job in Job::ALL {
            let (mut c, mut p, mut b) = fixture(job, 66);
            assert_eq!(
                Item::decode(trial(job).testimony as u32)
                    .unwrap()
                    .testimony_job(),
                Some(job)
            );
            assert!(!p.accept(c, false).unwrap());
            assert!(p.accept(c, true).unwrap());
            assert!(!p.invite(c, Bag::default()));
            assert!(p.invite(c, b));
            let unchanged = (p, b);
            assert!(!p.admit(&mut c, 0, &mut b));
            assert_eq!((p, b), unchanged);
            assert!(p.first_transport());
            assert!(p.admit(&mut c, trial(job).ordinal, &mut b));
            assert!(!p.admit(&mut c, trial(job).ordinal, &mut b));
            assert_eq!(b.count(trial(job).testimony), 0);
            assert!(
                !p.damage_resolved(true, 0),
                "passive preparation cannot claim damage"
            );
            assert!(p.engage());
            assert!(!p.damage_resolved(true, trial(job).hp / 5 + 1));
            assert!(p.damage_resolved(true, trial(job).hp / 5));
            assert_eq!(p.phase(), Phase::Won);
            assert!(p.won(job));
            assert_eq!(crate::job_content::rules_for(c).unwrap().level_cap(), 70);
            assert!(!p.report(&mut c).unwrap());
            assert!(p.leave(&mut c).unwrap());
            let before = c;
            let xp = Job::ALL.map(|j| {
                c.progress(j, crate::job_content::rules_for(c).unwrap())
                    .unwrap()
                    .total_xp
            });
            assert!(p.report(&mut c).unwrap());
            assert!(!p.report(&mut c).unwrap());
            assert_eq!(crate::job_content::rules_for(c).unwrap().level_cap(), 75);
            assert_eq!(crate::melee_skills::career_level(c), 66);
            assert_eq!(c.main(), before.main());
            assert_eq!(c.party(), before.party());
            assert_eq!(
                xp,
                Job::ALL.map(|j| c
                    .progress(j, crate::job_content::rules_for(c).unwrap())
                    .unwrap()
                    .total_xp)
            );
            p.validate(c, true, b, Storage::default()).unwrap();
            assert!(
                Progress::default()
                    .validate(c, true, b, Storage::default())
                    .is_err(),
                "cap75 needs earned Stars proof"
            );
        }
    }
    #[test]
    fn admission_level_prerequisites_and_retry_costs_are_atomic() {
        let (c, mut p, mut b) = fixture(Job::Warrior, 65);
        assert!(!p.accept(c, true).unwrap());
        assert!(!p.invite(c, b));
        let (mut c, mut p, mut b2) = admitted(Job::Warrior);
        b = b2;
        assert!(p.fail(Reason::Withdraw));
        let lost = p;
        assert!(!p.invite(c, b));
        assert_eq!(p, lost);
        assert!(b.add(Item::WarriorTestimony, 1));
        assert!(!p.invite(c, b));
        assert!(p.leave(&mut c).unwrap());
        assert!(p.invite(c, b));
        assert!(p.admit(&mut c, 139, &mut b));
        assert_eq!(p.attempts(), 2);
        assert_eq!(b.count(Item::WarriorTestimony), 0);
        assert!(!b.add(Item::WarriorTestimony, 2));
        assert!(b.add(Item::WarriorTestimony, 1));
        assert!(!b.add(Item::WarriorTestimony, 1));
        b2 = b;
        b2.stacks
            .iter_mut()
            .find(|s| s.item == Some(Item::WarriorTestimony))
            .unwrap()
            .count = 2;
        assert!(b2.validate(crate::journey::Journey::default()).is_err());
        let mut refused = Progress::default();
        let original = refused;
        assert!(refused.adopt(c, false, true).is_err());
        assert_eq!(refused, original);
        assert!(refused.adopt(c, true, false).is_err());
        assert_eq!(refused, original);
        assert!(refused.adopt(c, true, true).unwrap());
        assert!(!refused.adopt(c, true, true).unwrap());
    }
    #[test]
    fn entry_names_each_job_gate_state_without_starting_anything() {
        // Not accepted yet: the engine's own refusal, unchanged.
        let (c, p, b) = fixture(Job::Warrior, 65);
        assert_eq!(
            p.entry(c, b, Job::Warrior),
            Entry::Refused("Speak with Maat at main level66+ after Riding on the Clouds")
        );
        // A held invitation is the only start state; another job's row refuses.
        let (mut c, mut p, mut b) = fixture(Job::Warrior, 66);
        assert!(p.accept(c, true).unwrap());
        assert!(p.invite(c, b));
        assert_eq!(p.entry(c, b, Job::Warrior), Entry::Invited);
        assert_eq!(
            p.entry(c, b, Job::Monk),
            Entry::Refused("The invitation binds to your current main job")
        );
        // The spent testimony is the named refusal; carrying one is readiness.
        assert!(p.admit(&mut c, trial(Job::Warrior).ordinal, &mut b));
        assert!(p.fail(Reason::Withdraw));
        assert!(p.leave(&mut c).unwrap());
        assert_eq!(
            p.entry(c, b, Job::Warrior),
            Entry::Refused("Bring the testimony for your current main job in your bag")
        );
        let mut carrying = b;
        assert!(carrying.add(Item::WarriorTestimony, 1));
        assert_eq!(p.entry(c, carrying, Job::Warrior), Entry::InviteReady);
        // Naming a trial moves nothing: no testimony, invitation or attempt.
        let before = (p, c, carrying);
        assert_eq!(
            p.entry(c, b, Job::Monk),
            Entry::Refused("The invitation binds to your current main job")
        );
        assert_eq!((p, c, carrying), before);
    }
    #[test]
    fn entry_deadline_includes_preparation_and_death_wins_ties() {
        let (_, mut p, _) = admitted(Job::BlackMage);
        for _ in 0..DEADLINE - 1 {
            p.advance_tick(true);
        }
        assert_eq!(p.phase(), Phase::Preparing);
        assert_eq!(p.engaged_ticks(), 0);
        let saved = p.encode().unwrap();
        p = Progress::decode(&saved).unwrap();
        p.advance_tick(true);
        assert_eq!(p.reason(), Reason::Timeout);
        assert_eq!(p.elapsed(), DEADLINE);
        let end = p;
        p.advance_tick(true);
        assert_eq!(p, end);
        let (_, mut p, _) = admitted(Job::Warrior);
        p.engage();
        assert!(!p.damage_resolved(false, 0));
        assert_eq!(p.reason(), Reason::Defeat);
        assert!(!p.won(Job::Warrior));
    }
    #[test]
    fn whm_alternatives_count_engaged_ticks_and_actual_healing_only() {
        let (_, mut p, _) = admitted(Job::WhiteMage);
        for _ in 0..600 {
            p.advance_tick(true);
        }
        assert_eq!(p.engaged_ticks(), 0);
        p.engage();
        assert!(!p.healing_resolved(true, 0));
        assert_eq!(p.healed(), 0);
        for _ in 0..SURVIVAL - 1 {
            p.advance_tick(true);
        }
        assert_eq!(p.phase(), Phase::Engaged);
        p = Progress::decode(&p.encode().unwrap()).unwrap();
        p.advance_tick(true);
        assert_eq!(p.reason(), Reason::Survival);
        let (_, mut p, _) = admitted(Job::WhiteMage);
        p.engage();
        assert!(!p.healing_resolved(false, 5000));
        assert!(!p.healing_resolved(true, 4999));
        assert!(p.healing_resolved(true, 1));
        assert_eq!(p.reason(), Reason::Healing);
        let (_, mut p, _) = admitted(Job::RedMage);
        p.engage();
        assert!(!p.healing_resolved(true, 5000));
    }
    #[test]
    fn thief_steal_first_win_requires_real_item_room_and_replay_needs_damage() {
        let (mut c, mut p, mut b) = admitted(Job::Thief);
        assert!(b.add(Item::InstantWarp, 1));
        let unchanged = (p, b);
        assert!(!p.steal_resolved(true, &mut b, Storage::default()));
        assert_eq!((p, b), unchanged);
        b.remove(Item::InstantWarp, 1);
        assert!(p.steal_resolved(true, &mut b, Storage::default()));
        assert_eq!(p.reason(), Reason::Steal);
        assert_eq!(b.count(Item::InstantWarp), 1);
        assert!(!p.steal_resolved(true, &mut b, Storage::default()));
        assert!(p.leave(&mut c).unwrap());
        p.report(&mut c).unwrap();
        b.remove(Item::InstantWarp, 1);
        b.add(Item::ThiefTestimony, 1);
        assert!(p.invite(c, b));
        assert!(!p.first_transport());
        assert!(p.admit(&mut c, 144, &mut b));
        let unchanged = (p, b);
        assert!(!p.steal_resolved(true, &mut b, Storage::default()));
        assert_eq!((p, b), unchanged);
        p.engage();
        assert!(p.damage_resolved(true, 0));
        assert!(p.leave(&mut c).unwrap());
        p.report(&mut c).unwrap();
        assert!(p.completed());
        assert_eq!(crate::job_content::rules_for(c).unwrap().level_cap(), 75);
    }
    #[test]
    fn keyed_codec_rejects_revisions_claims_reserved_bytes_and_preserves_old_disabled() {
        assert_eq!(Progress::default().encode().unwrap(), [0; RECORD_SIZE]);
        let (_, p, _) = admitted(Job::Monk);
        let bytes = p.encode().unwrap();
        assert_eq!(Progress::decode(&bytes).unwrap(), p);
        for at in [0, 8, 12, 26, 27, 44, 70, 127] {
            let mut bad = bytes;
            bad[at] ^= 1;
            assert!(Progress::decode(&bad).is_err(), "offset{at}");
        }
        let mut forged = bytes;
        forged[22] = 1;
        assert!(Progress::decode(&forged).is_err());
        let mut forged = bytes;
        forged[21] = 1;
        assert!(Progress::decode(&forged).is_err());
        assert!(parse(&SOURCE.replace("1426", "1427")).is_err());
        assert!(parse(&SOURCE.replace("trial 1 1426 139", "trial 1 1426 146")).is_err());
    }
    fn live_maat(job: Job) -> crate::authority::Authority {
        let mut h = trial_host_rules(job, true);
        let mut cp = h.checkpoint();
        {
            let cp = cp.data_mut();
            cp.special.adopt(cp.career, true).unwrap();
        }
        h.restore(cp.clone()).unwrap();
        assert!(h.admit_stars_trial().unwrap());
        assert!(h.state().maat.enabled());
        h
    }
    fn engage_live_maat(h: &mut crate::authority::Authority, hp: u16) {
        let mut cp = h.checkpoint();
        let job = cp.stars.job().unwrap();
        cp.stars.engage();
        let mut r = crate::practice::Round::for_career(
            crate::practice::Opponent::Area(maat_actor(job)),
            cp.health.hp,
            cp.career,
        )
        .unwrap();
        r.enemy_hp = hp;
        cp.practice = Some(r);
        {
            let cp = cp.data_mut();
            cp.area_motion = crate::area_motion::Motion::from_population(
                h.state().area.as_deref().unwrap(),
                &cp.area_combat,
                cp.practice,
            );
        }
        h.restore(cp.clone()).unwrap();
    }
    #[test]
    fn normal_maat_dialogue_accepts_invites_and_reports_without_progress_or_resource_grants() {
        use crate::{
            area::{Actor, Binding, Definition, Role},
            authority::{Authority, Command},
            collision::CollisionWorld,
        };
        use glam::{Vec2, Vec3};
        let source = trial_host_rules(Job::Warrior, true).checkpoint();
        let area = std::sync::Arc::new(
            Definition::new_with_spawn(
                Binding {
                    scene: crate::limit_break::RULUDE,
                    area_ordinal: 243,
                    entity_slot: 6963,
                    entity_source: 1,
                    area_source: 1,
                },
                vec![Actor {
                    id: crate::limit_break::MAAT,
                    source_row: 1,
                    name: "Private Maat giver".into(),
                    role: Role::Interactable,
                    home: Vec3::new(2., 0., 0.),
                    radius: 0.3,
                    height: 1.8,
                }],
                Vec3::ZERO,
            )
            .unwrap(),
        );
        let mut h = Authority::new_area(
            CollisionWorld::new([
                [[-40., 0., -40.], [40., 0., 40.], [40., 0., -40.]],
                [[-40., 0., -40.], [-40., 0., 40.], [40., 0., 40.]],
            ]),
            Vec2::ZERO,
            crate::limit_break::RULUDE,
            area.clone(),
        )
        .unwrap()
        .with_character_storage()
        .unwrap()
        .with_clouds_content(true)
        .unwrap()
        .with_control_content(true)
        .unwrap()
        .with_royal_content(true)
        .unwrap()
        .with_stars_content(true)
        .unwrap()
        .with_steal_content(true)
        .unwrap()
        .with_special_content(true)
        .unwrap()
        .with_maat_transport_content(true)
        .unwrap();
        let mut cp = source;
        cp.area_identity = area.identity();
        cp.area_combat = crate::area_combat::Population::new(&area);
        {
            let cp = cp.data_mut();
            cp.area_motion =
                crate::area_motion::Motion::from_population(&area, &cp.area_combat, None);
        }
        cp.steal_claims = crate::steal::Claims::new(&area);
        cp.stars = Progress::default();
        {
            let cp = cp.data_mut();
            cp.stars.adopt(cp.career, true, true).unwrap();
        }
        h.restore(cp.clone()).unwrap();
        let before = h.checkpoint();
        assert!(!send(&mut h, Command::HandInQuest));
        assert!(send(&mut h, Command::Interact));
        assert!(h.state().stars.accepted());
        assert_eq!(h.state().dialogue_quest(), Some(QUEST_ID));
        assert!(h.state().quest_hand_in_blocker().is_none());
        assert!(send(&mut h, Command::HandInQuest));
        assert_eq!(h.state().stars.phase(), Phase::Invited);
        assert_eq!(h.state().inventory, before.inventory);
        assert_eq!(h.state().health, before.health);
        assert_eq!(h.state().magic.mana, before.magic.mana);
        assert_eq!(h.state().wallet, before.wallet);
        assert_eq!(h.state().career, before.career);
        assert_eq!(h.state().progression, before.progression);
        let invited = h.checkpoint();
        assert!(!send(&mut h, Command::HandInQuest));
        assert_eq!(h.checkpoint(), invited);
        assert!(h.state().maat_transport_blocker().is_none());
        let mut no_testimony = invited.inventory;
        assert!(no_testimony.remove(trial(Job::Warrior).testimony, 1));
        assert!(transport::destination(invited.stars, invited.career, no_testimony).is_none());
        let (other_job, _, _) = fixture(Job::Monk, 70);
        assert!(transport::destination(invited.stars, other_job, invited.inventory).is_none());
        assert!(send(&mut h, Command::MaatTransport));
        assert!(!h.state().conversation.is_open());
        assert_eq!(h.checkpoint(), invited);
        assert!(!send(&mut h, Command::MaatTransport));
        // Private terminal fixture, not a simulated earned combat or leveling tour.
        let mut won = invited.clone();
        {
            let won = won.data_mut();
            assert!(won.stars.admit(
                &mut won.career,
                trial(Job::Warrior).ordinal,
                &mut won.inventory
            ));
        }
        won.stars.engage();
        assert!(won.stars.damage_resolved(true, 0));
        {
            let won = won.data_mut();
            assert!(won.stars.leave(&mut won.career).unwrap());
        }
        h.restore(won.clone()).unwrap();
        assert!(send(&mut h, Command::Interact));
        assert!(h.state().quest_hand_in_blocker().is_none());
        let before_report = h.checkpoint();
        assert!(send(&mut h, Command::HandInQuest));
        assert!(h.state().stars.completed());
        assert_eq!(
            h.state().maat_transport_blocker(),
            Some("Walk to the assigned Burning Circle for replays")
        );
        assert_eq!(
            crate::job_content::rules_for(h.state().career)
                .unwrap()
                .level_cap(),
            75
        );
        assert_eq!(crate::melee_skills::career_level(h.state().career), 70);
        assert_eq!(h.state().inventory, before_report.inventory);
        assert_eq!(h.state().health, before_report.health);
        assert_eq!(h.state().magic.mana, before_report.magic.mana);
        assert_eq!(h.state().wallet, before_report.wallet);
        assert_eq!(h.state().progression, before_report.progression);
        for entry in h.state().battle.entries() {
            let _ = entry.kind.line();
        }
        assert!(!send(&mut h, Command::HandInQuest));
    }

    #[test]
    fn live_maat_manafont_cast_pays_no_mp_and_pending_spell_restarts_once() {
        let mut h = live_maat(Job::BlackMage);
        engage_live_maat(&mut h, trial(Job::BlackMage).hp / 2);
        h.advance(1. / 60.).unwrap();
        assert!(h.state().maat.special().manafont());
        let mp = h.state().maat.mp();
        for _ in 0..180 {
            h.advance(1. / 60.).unwrap();
        }
        let pending = h.checkpoint();
        let cast = pending.maat.casting().unwrap();
        assert_eq!(cast.spell, crate::spellbook::Spell::Aspir);
        assert_eq!(pending.maat.mp(), mp);
        let mut restarted = trial_host_rules(Job::BlackMage, true);
        restarted.restore(pending.clone()).unwrap();
        assert_eq!(restarted.checkpoint(), pending);
        let mut erased = pending.clone();
        erased.maat = Default::default();
        assert!(restarted.restore(erased.clone()).is_err());
        for _ in 0..cast.remaining {
            h.advance(1. / 60.).unwrap();
            restarted.advance(1. / 60.).unwrap();
        }
        assert_eq!(h.checkpoint(), restarted.checkpoint());
        assert_eq!(h.state().health.hp, pending.health.hp);
        assert_eq!(h.state().magic.mana, pending.magic.mana);
        assert_eq!(h.state().maat.mp(), mp);
        assert!(h.state().maat.casting().is_none());
        assert_eq!(h.state().wallet, pending.wallet);
        assert_eq!(h.state().progression, pending.progression);
        let before = h.checkpoint();
        assert!(send(&mut h, crate::authority::Command::TogglePause));
        h.advance(0.1).unwrap();
        assert_eq!(h.state().maat, before.maat);
    }
    #[test]
    fn live_red_mage_maat_uses_aspir_to_transfer_player_mp() {
        use crate::battle::Kind;

        let mut h = live_maat(Job::RedMage);
        engage_live_maat(&mut h, trial(Job::RedMage).hp);
        let mut saw_transfer = false;
        for _ in 0..12_000 {
            let player_mp = h.state().magic.mana;
            let maat_mp = h.state().maat.mp();
            h.advance(1. / 60.).unwrap();
            if let Some(amount) = h.state().battle.entries().iter().rev().find_map(|entry| {
                if let Kind::MaatManaDrain { amount } = entry.kind {
                    Some(amount)
                } else {
                    None
                }
            }) {
                assert!(amount > 0);
                assert_eq!(h.state().magic.mana, player_mp - amount);
                assert_eq!(h.state().maat.mp(), maat_mp + amount);
                assert_eq!(
                    crate::maat::Duel::decode(&h.state().maat.encode().unwrap()).unwrap(),
                    h.state().maat
                );
                saw_transfer = true;
                break;
            }
        }
        assert!(
            saw_transfer,
            "RDM Maat never resolved its Aspir cast: {:?}; recent {:?}",
            h.state().maat,
            h.state()
                .battle
                .entries()
                .iter()
                .rev()
                .take(8)
                .map(|e| e.kind)
                .collect::<Vec<_>>()
        );
    }
    #[test]
    fn live_black_mage_maat_uses_aspir_before_elemental_offense() {
        use crate::battle::Kind;

        let mut h = live_maat(Job::BlackMage);
        engage_live_maat(&mut h, trial(Job::BlackMage).hp);
        let mut saw_transfer = false;
        for _ in 0..3000 {
            let player_mp = h.state().magic.mana;
            let maat_mp = h.state().maat.mp();
            h.advance(1. / 60.).unwrap();
            if let Some(amount) = h.state().battle.entries().iter().rev().find_map(|entry| {
                if let Kind::MaatManaDrain { amount } = entry.kind {
                    Some(amount)
                } else {
                    None
                }
            }) {
                assert!(amount > 0);
                assert_eq!(h.state().magic.mana, player_mp - amount);
                assert_eq!(h.state().maat.mp(), maat_mp + amount);
                assert_eq!(
                    crate::maat::Duel::decode(&h.state().maat.encode().unwrap()).unwrap(),
                    h.state().maat
                );
                saw_transfer = true;
                break;
            }
        }
        assert!(saw_transfer, "BLM Maat never resolved its Aspir cast");
    }
    #[test]
    fn live_black_mage_maat_drain_hurts_player_and_restores_only_actual_hp() {
        use crate::battle::{Kind, Source};
        use crate::maat::Event;
        use crate::spellbook::Spell;

        let mut h = live_maat(Job::BlackMage);
        let max_enemy_hp = trial(Job::BlackMage).hp;
        engage_live_maat(&mut h, max_enemy_hp - 250);
        let mut checkpoint = h.checkpoint();
        checkpoint.maat.prepare_drain_test_cast();
        h.restore(checkpoint.clone()).unwrap();

        h.advance(1. / 60.).unwrap();
        assert!(h
            .state()
            .battle
            .entries()
            .iter()
            .any(|entry| matches!(entry.kind, Kind::MaatAction(Event::Cast(Spell::Drain)))));
        let pending = h.checkpoint();
        let recast =
            u16::from_le_bytes(pending.maat.encode().unwrap()[98..100].try_into().unwrap());
        assert_eq!(recast, Spell::Drain.definition().recast_ticks);
        let mut restarted = trial_host_rules(Job::BlackMage, true);
        restarted.restore(pending.clone()).unwrap();
        let cast_ticks = pending.maat.casting().unwrap().remaining;
        let hp_before = pending.health.hp;
        let enemy_hp_before = pending.practice.unwrap().enemy_hp;
        for _ in 0..cast_ticks {
            h.advance(1. / 60.).unwrap();
            restarted.advance(1. / 60.).unwrap();
            assert_eq!(h.checkpoint(), restarted.checkpoint());
        }
        let player_damage = hp_before - h.state().health.hp;
        let enemy_hp_after = h.state().practice.unwrap().enemy_hp;
        let restored_hp = enemy_hp_after - enemy_hp_before;
        assert!(player_damage > 0);
        assert_eq!(restored_hp, player_damage.min(250));
        assert!(h.state().battle.entries().iter().any(|entry| matches!(
            entry.kind,
            Kind::MaatHealed {
                amount,
                source: Source::Real(Spell::Drain)
            } if amount == restored_hp
        )));
        assert!(h.state().battle.entries().iter().any(|entry| matches!(
            entry.kind,
            Kind::Hit {
                outgoing: false,
                amount,
                source: Source::Real(Spell::Drain),
                ..
            } if amount == player_damage
        )));
    }
    #[test]
    fn live_black_mage_maat_sleep_ii_applies_and_resumes_its_long_sleep() {
        use crate::battle::Kind;
        use crate::maat::Event;
        use crate::spellbook::Spell;

        let mut h = live_maat(Job::BlackMage);
        engage_live_maat(&mut h, trial(Job::BlackMage).hp - 250);
        let mut checkpoint = h.checkpoint();
        checkpoint.maat.prepare_sleep_ii_test_cast();
        h.restore(checkpoint.clone()).unwrap();
        h.advance(1. / 60.).unwrap();
        assert!(h
            .state()
            .battle
            .entries()
            .iter()
            .any(|entry| matches!(entry.kind, Kind::MaatAction(Event::Cast(Spell::SleepII)))));
        let pending = h.checkpoint();
        assert_eq!(
            u16::from_le_bytes(pending.maat.encode().unwrap()[100..102].try_into().unwrap()),
            Spell::SleepII.definition().recast_ticks
        );
        let mut restarted = trial_host_rules(Job::BlackMage, true);
        restarted.restore(pending.clone()).unwrap();
        let remaining = pending.maat.casting().unwrap().remaining;
        for _ in 0..remaining {
            h.advance(1. / 60.).unwrap();
            restarted.advance(1. / 60.).unwrap();
            assert_eq!(h.checkpoint(), restarted.checkpoint());
        }
        assert!(h.state().player_asleep());
        assert_eq!(
            h.state().maat.sleep_ticks(),
            crate::control_magic::duration(Spell::SleepII)
        );
        assert!(h
            .state()
            .battle
            .entries()
            .iter()
            .any(|entry| matches!(entry.kind, Kind::MaatAction(Event::Impact(Spell::SleepII)))));
    }
    #[test]
    fn live_red_mage_maat_aspir_pays_even_when_the_player_has_no_mp() {
        use crate::battle::Kind;

        let mut h = live_maat(Job::RedMage);
        engage_live_maat(&mut h, trial(Job::RedMage).hp);
        let mut cp = h.checkpoint();
        cp.magic.mana = 0;
        h.restore(cp.clone()).unwrap();
        let mut saw_empty_transfer = false;
        for _ in 0..3000 {
            h.advance(1. / 60.).unwrap();
            if h.state()
                .battle
                .entries()
                .iter()
                .any(|entry| matches!(entry.kind, Kind::MaatManaDrain { amount: 0 }))
            {
                let recast = u16::from_le_bytes(
                    h.state().maat.encode().unwrap()[96..98].try_into().unwrap(),
                );
                assert!(recast > 0, "empty Aspir still pays its recast");
                assert_eq!(h.state().magic.mana, 0);
                saw_empty_transfer = true;
                break;
            }
        }
        assert!(
            saw_empty_transfer,
            "RDM Maat did not reach its paid Aspir cast"
        );
    }
    #[test]
    fn live_monk_maat_has_two_distinct_impacts_and_resumes_between_them() {
        let mut h = live_maat(Job::Monk);
        engage_live_maat(&mut h, trial(Job::Monk).hp / 2);
        let mut close = h.checkpoint();
        close.position = glam::Vec3::new(6., 0., 0.);
        h.restore(close.clone()).unwrap();
        for _ in 0..300 {
            h.advance(1. / 60.).unwrap();
            if h.state().practice.unwrap().enemy_swing == Some(14) {
                break;
            }
        }
        assert_eq!(h.state().practice.unwrap().enemy_swing, Some(14));
        assert_eq!(
            h.state().maat.special().active(),
            Some(crate::special_abilities::Ability::HundredFists)
        );
        let first_sequence = h.state().battle.entries().back().map_or(0, |e| e.sequence);
        for _ in 0..6 {
            h.advance(1. / 60.).unwrap();
        }
        assert_eq!(h.state().practice.unwrap().enemy_swing, Some(20));
        let pending = h.checkpoint();
        let mut copy = trial_host_rules(Job::Monk, true);
        copy.restore(pending.clone()).unwrap();
        h.advance(1. / 60.).unwrap();
        copy.advance(1. / 60.).unwrap();
        assert_eq!(h.checkpoint(), copy.checkpoint());
        let impacts = h
            .state()
            .battle
            .entries()
            .iter()
            .filter(|e| {
                e.sequence > first_sequence
                    && matches!(
                        e.kind,
                        crate::battle::Kind::Hit {
                            outgoing: false,
                            ..
                        }
                    )
            })
            .count();
        assert_eq!(
            impacts, 2,
            "Maat's second hand must resolve as a separate accuracy/damage event"
        );
        assert_eq!(copy.state().practice.unwrap().enemy_swing, Some(21));
    }
    #[test]
    fn live_warrior_signature_scales_the_authoritative_incoming_strike() {
        use crate::battle::{Kind, Source};

        let mut h = live_maat(Job::Warrior);
        engage_live_maat(&mut h, trial(Job::Warrior).hp);
        let mut cp = h.checkpoint();
        cp.position = glam::Vec3::new(6., 0., 0.);
        h.restore(cp.clone()).unwrap();

        // Wait for the actual Maat attack cycle to reach its pre-impact tick.
        for _ in 0..300 {
            h.advance(1. / 60.).unwrap();
            if h.state().practice.unwrap().enemy_swing == Some(14) {
                break;
            }
        }
        assert_eq!(h.state().practice.unwrap().enemy_swing, Some(14));
        assert_eq!(h.state().maat.melee_damage_percent(100), 160);
        let mut pending = h.checkpoint();
        let mut skill_record = pending.tactical.skills.encode();
        skill_record[16..24].copy_from_slice(&1u64.to_le_bytes());
        {
            let pending = pending.data_mut();
            pending.tactical.skills =
                crate::melee_skills::State::decode(&skill_record, pending.career).unwrap();
        }
        let mut ordinary = pending.clone();
        assert!(ordinary.maat.consume_technique());

        let hit_amount = |host: &crate::authority::Authority| {
            host.state()
                .battle
                .entries()
                .iter()
                .filter_map(|e| match e.kind {
                    Kind::Hit {
                        opponent: crate::practice::Opponent::Area(actor),
                        outgoing: false,
                        amount,
                        source: Source::Strike,
                        ..
                    } if actor == maat_actor(Job::Warrior) => Some(amount),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        h.restore(ordinary.clone()).unwrap();
        h.advance(1. / 60.).unwrap();
        let normal = hit_amount(&h);
        h.restore(pending.clone()).unwrap();
        h.advance(1. / 60.).unwrap();
        let heavy = hit_amount(&h);
        assert_eq!(normal.len(), 1, "expected one ordinary Maat impact");
        assert_eq!(heavy.len(), 1, "expected one Heavy Swing impact");
        assert!(
            heavy[0] > normal[0],
            "signature hit {heavy:?}, ordinary {normal:?}"
        );
        assert_eq!(h.state().maat.melee_damage_percent(100), 100);
    }
    #[test]
    fn live_monk_signature_buffs_both_authoritative_hands_then_consumes() {
        use crate::battle::{Kind, Source};

        let mut h = live_maat(Job::Monk);
        engage_live_maat(&mut h, trial(Job::Monk).hp);
        let mut cp = h.checkpoint();
        cp.position = glam::Vec3::new(6., 0., 0.);
        h.restore(cp.clone()).unwrap();
        for _ in 0..300 {
            h.advance(1. / 60.).unwrap();
            if h.state().practice.unwrap().enemy_swing == Some(14) {
                break;
            }
        }
        assert_eq!(h.state().practice.unwrap().enemy_swing, Some(14));
        let mut pending = h.checkpoint();
        assert_eq!(pending.maat.melee_damage_percent(100), 130);
        let mut skill_record = pending.tactical.skills.encode();
        skill_record[16..24].copy_from_slice(&1u64.to_le_bytes());
        {
            let pending = pending.data_mut();
            pending.tactical.skills =
                crate::melee_skills::State::decode(&skill_record, pending.career).unwrap();
        }
        let mut ordinary = pending.clone();
        assert!(ordinary.maat.consume_technique());

        let hit_amounts = |host: &crate::authority::Authority| {
            host.state()
                .battle
                .entries()
                .iter()
                .filter_map(|e| match e.kind {
                    Kind::Hit {
                        opponent: crate::practice::Opponent::Area(actor),
                        outgoing: false,
                        amount,
                        source: Source::Strike,
                        ..
                    } if actor == maat_actor(Job::Monk) => Some(amount),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        h.restore(ordinary.clone()).unwrap();
        for _ in 0..7 {
            h.advance(1. / 60.).unwrap();
        }
        let normal = hit_amounts(&h);
        h.restore(pending.clone()).unwrap();
        for _ in 0..7 {
            h.advance(1. / 60.).unwrap();
        }
        let flurry = hit_amounts(&h);
        assert_eq!(normal.len(), 2, "expected two ordinary Maat impacts");
        assert_eq!(flurry.len(), 2, "expected two Hand Flurry impacts");
        assert!(
            flurry
                .iter()
                .zip(normal.iter())
                .all(|(boosted, base)| boosted > base),
            "signature impacts {flurry:?}, ordinary impacts {normal:?}"
        );
        assert_eq!(h.state().maat.melee_damage_percent(100), 100);
    }
    #[test]
    fn live_maat_benediction_heals_only_opponent_and_leaves_earned_state_alone() {
        let mut h = live_maat(Job::WhiteMage);
        engage_live_maat(&mut h, trial(Job::WhiteMage).hp / 2);
        let before = h.checkpoint();
        h.advance(1. / 60.).unwrap();
        assert_eq!(
            h.state().practice.unwrap().enemy_hp,
            trial(Job::WhiteMage).hp
        );
        assert_eq!(h.state().health, before.health);
        assert_eq!(h.state().magic.mana, before.magic.mana);
        assert_eq!(h.state().career, before.career);
        assert_eq!(h.state().wallet, before.wallet);
        assert_eq!(h.state().stars.healed(), 0);
        assert_eq!(
            h.state().maat.special().last(),
            Some(crate::special_abilities::Ability::Benediction)
        );
    }
    #[test]
    fn live_maat_sleep_blocks_controls_and_damage_wakes_without_resetting_attempt() {
        let mut h = live_maat(Job::BlackMage);
        engage_live_maat(&mut h, trial(Job::BlackMage).hp);
        let mut cp = h.checkpoint();
        cp.maat.sleep_player();
        h.restore(cp.clone()).unwrap();
        assert!(h.state().player_asleep());
        assert!(!send(&mut h, crate::authority::Command::Attack));
        let saved = h.checkpoint();
        let mut copy = trial_host_rules(Job::BlackMage, true);
        copy.restore(saved.clone()).unwrap();
        assert!(copy.state().player_asleep());
        for _ in 0..600 {
            copy.advance(1. / 60.).unwrap();
            if !copy.state().player_asleep() {
                break;
            }
        }
        assert!(!copy.state().player_asleep());
        assert_eq!(copy.state().stars.attempts(), 1);
    }

    #[test]
    fn acquisition_keeps_steal_separate_and_refuses_duplicates_and_full_bags() {
        let (_, p, mut bag) = fixture(Job::RedMage, 66);
        bag.remove(Item::RedMageTestimony, 1);
        assert_eq!(
            acquire(
                p,
                148,
                0x01094009,
                Acquisition::Kill,
                1,
                &mut bag,
                Storage::default()
            ),
            None
        );
        assert_eq!(
            acquire(
                p,
                148,
                0x01094009,
                Acquisition::Kill,
                5,
                &mut bag,
                Storage::default()
            ),
            Some((Item::RedMageTestimony, true))
        );
        let unchanged = bag;
        assert_eq!(
            acquire(
                p,
                148,
                0x01094009,
                Acquisition::Kill,
                10,
                &mut bag,
                Storage::default()
            ),
            Some((Item::RedMageTestimony, false))
        );
        assert_eq!(bag, unchanged);
        assert_eq!(
            acquire(
                p,
                147,
                0x01093199,
                Acquisition::Kill,
                0,
                &mut bag,
                Storage::default()
            ),
            Some((Item::PaladinTestimony, true)),
            "The separate Paladin kill source must not turn into a Thief death drop"
        );
        assert_eq!(bag.count(Item::ThiefTestimony), 0);
        assert_eq!(
            acquire(
                p,
                147,
                0x01093199,
                Acquisition::Steal,
                0,
                &mut bag,
                Storage::default()
            ),
            Some((Item::ThiefTestimony, true))
        );
        let unchanged = bag;
        assert_eq!(
            acquire(
                Progress::default(),
                151,
                0x0109719f,
                Acquisition::Kill,
                0,
                &mut bag,
                Storage::default()
            ),
            None
        );
        assert_eq!(bag, unchanged);
        let mut full = Bag::default();
        for item in [
            Item::RabbitHide,
            Item::BatWing,
            Item::BirdFeather,
            Item::BombAsh,
            Item::LizardTail,
            Item::RockSalt,
            Item::InsectWing,
        ] {
            assert!(full.add(item, 1));
        }
        let before = full;
        assert_eq!(
            acquire(
                p,
                151,
                0x0109719f,
                Acquisition::Kill,
                0,
                &mut full,
                Storage::default()
            ),
            Some((Item::WhiteMageTestimony, false))
        );
        assert_eq!(full, before);
    }
}
pub fn trials() -> &'static [Trial] {
    static DATA: std::sync::OnceLock<Vec<Trial>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| parse(SOURCE).expect("immutable Stars definition"))
}
/// The authored trial for an encoded job. A roster-only job has no trial yet, so
/// it answers a zero row that every admission path rejects; this keeps the
/// accessor total instead of indexing a six-row table with a larger job value.
pub fn trial(job: Job) -> &'static Trial {
    if job == Job::Bard {
        return &BARD_TRIAL;
    }
    if job == Job::Ninja {
        return &NINJA_TRIAL;
    }
    if job == Job::BlueMage {
        return &BLUE_TRIAL;
    }
    if job == Job::Corsair {
        return &CORSAIR_TRIAL;
    }
    if job == Job::Dancer {
        return &DANCER_TRIAL;
    }
    if job == Job::Scholar {
        return &SCHOLAR_TRIAL;
    }
    if job == Job::Summoner {
        return &SUMMONER_TRIAL;
    }
    if job == Job::Dragoon {
        return &DRAGOON_TRIAL;
    }
    if job == Job::Beastmaster {
        return &BEASTMASTER_TRIAL;
    }
    static UNSTAGED: Trial = Trial {
        job: Job::Warrior,
        testimony: Item::WarriorTestimony,
        ordinal: 0,
        hp: 0,
        mp: 0,
    };
    if job == Job::Paladin {
        return &PALADIN_TRIAL;
    }
    if job == Job::DarkKnight {
        return &DARK_KNIGHT_TRIAL;
    }
    if job == Job::Ranger {
        return &RANGER_TRIAL;
    }
    if job == Job::Samurai {
        return &SAMURAI_TRIAL;
    }
    match job.frozen() {
        Some(index) => &trials()[index],
        None => &UNSTAGED,
    }
}
pub fn identity() -> u64 {
    crate::area::fingerprint(SOURCE.as_bytes())
}
pub fn validate_definition() -> Result<(), String> {
    parse(SOURCE)?;
    validate_paladin_definition()?;
    validate_dark_knight_definition()?;
    validate_ranger_definition()?;
    validate_samurai_definition()?;
    validate_beastmaster_definition()?;
    validate_dragoon_definition()?;
    validate_summoner_definition()?;
    validate_bard_definition()?;
    validate_ninja_definition()?;
    validate_blue_definition()?;
    validate_corsair_definition()?;
    validate_dancer_definition()?;
    validate_scholar_definition()
}
/// Bind the new job's authored trial without changing any six-job identity.
pub fn paladin_identity() -> u64 {
    crate::area::fingerprint(PALADIN_SOURCE.as_bytes()) ^ identity()
}
pub fn validate_paladin_definition() -> Result<(), String> {
    if !PALADIN_SOURCE
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .eq([
            "FFXI_PALADIN_STARS 1",
            "trial 7 1432 139 3300 600",
            "source 7 147 0x01093199 kill 5",
            "maat 0x0108b019 -156 25.250616 118",
            "policy reuse-existing-WAR-arena-body-and-profile independent-PLD-controller no-population-mutation",
            "policy invincible-once-half-hp physical-only1800ticks paid-CureIV-ProtectIV-ShellIV-Holy",
            "policy preserve-six-job-STAR1-and-MAAT1-identities no-exp-or-resource-grants",
        ])
        || PALADIN_TRIAL.testimony.testimony_job() != Some(Job::Paladin)
    {
        return Err("Unknown Paladin trial extension".into());
    }
    Ok(())
}
/// Independent extension identity, leaving STAR1 and PLD's revision2 unchanged.
pub fn dark_knight_identity() -> u64 {
    crate::area::fingerprint(DARK_KNIGHT_SOURCE.as_bytes()) ^ paladin_identity()
}
pub fn validate_dark_knight_definition() -> Result<(), String> {
    if !DARK_KNIGHT_SOURCE.lines().filter(|line| !line.is_empty() && !line.starts_with('#')).eq([
        "FFXI_DARK_KNIGHT_STARS 1",
        "trial 8 1433 139 2500 650",
        "source 8 162 0x010a20bf kill 5",
        "maat 0x0108b01c -152 25.090384 118",
        "policy reuse-existing-BLM-arena-body-and-profile independent-DRK-controller no-population-mutation",
        "policy bloodweapon-once-half-hp actual-landed-physical-healing1800ticks paid-Drain-Aspir-FireII",
        "policy preserve-six-job-STAR1-and-Paladin-revision2 no-exp-or-resource-grants",
    ]) || DARK_KNIGHT_TRIAL.testimony.testimony_job() != Some(Job::DarkKnight) {
        return Err("Unknown Dark Knight trial extension".into());
    }
    let enemies = crate::enemies::builtin()?;
    if enemies.actor(DARK_KNIGHT_MAAT)?.hp != DARK_KNIGHT_TRIAL.hp
        || enemies.actor(DARK_KNIGHT_SOURCE_ROW.actor).is_err()
    {
        return Err("Dark Knight trial lacks its retained source actor/profile".into());
    }
    Ok(())
}
/// Ranger is a separate append revision; older six/PLD/DRK fingerprints stay fixed.
pub fn ranger_identity() -> u64 {
    crate::area::fingerprint(RANGER_SOURCE.as_bytes()) ^ dark_knight_identity()
}
pub fn validate_ranger_definition() -> Result<(), String> {
    if !RANGER_SOURCE.lines().filter(|line| !line.is_empty() && !line.starts_with('#')).eq([
        "FFXI_RANGER_STARS 1",
        "trial 11 1436 139 3300 0",
        "source 11 148 0x01094001 kill 5",
        "maat 0x0108b019 -156 25.250616 118",
        "policy reuse-existing-WAR-arena-body-and-profile independent-RNG-controller no-population-mutation",
        "policy quiver24 paid-aim60ticks repeat180ticks shot80 eagleeye320 once-half-hp range20-los no-refund no-spells",
        "policy ranged-damage-is-not-melee no-Dread-Spikes-reflection ordinary-arena-melee-retained",
        "policy preserve-six-PLD-DRK-records no-exp-or-resource-grants",
    ]) || RANGER_TRIAL.testimony.testimony_job() != Some(Job::Ranger) {
        return Err("Unknown Ranger trial extension".into());
    }
    let enemies = crate::enemies::builtin()?;
    if enemies.actor(RANGER_MAAT)?.hp != RANGER_TRIAL.hp
        || enemies.actor(RANGER_SOURCE_ROW.actor).is_err()
    {
        return Err("Ranger trial lacks its retained source actor/profile".into());
    }
    Ok(())
}
pub fn samurai_identity() -> u64 {
    crate::area::fingerprint(SAMURAI_SOURCE.as_bytes()) ^ ranger_identity()
}
pub fn validate_samurai_definition() -> Result<(), String> {
    if !SAMURAI_SOURCE.lines().filter(|line|!line.is_empty()&&!line.starts_with('#')).eq([
        "FFXI_SAMURAI_STARS 1",
        "trial 12 1437 139 3300 0",
        "source 12 151 0x01097180 kill 5",
        "maat 0x0108b019 -156 25.250616 118",
        "policy reuse-existing-WAR-arena-body-and-profile independent-SAM-controller no-population-mutation",
        "policy meikyo-once-half-hp TP3000 three-paid1000-WS aim45ticks repeat180ticks range4-los no-refund no-spells",
        "policy physical-weapon-skill-damage not-normal-melee no-Blood-Weapon-or-Dread-Spikes ordinary-arena-melee-retained",
        "policy preserve-six-PLD-DRK-RNG-records no-exp-or-resource-grants",
    ]) || SAMURAI_TRIAL.testimony.testimony_job()!=Some(Job::Samurai) {
        return Err("Unknown Samurai trial extension".into());
    }
    let enemies = crate::enemies::builtin()?;
    if enemies.actor(SAMURAI_MAAT)?.hp != SAMURAI_TRIAL.hp
        || enemies.actor(SAMURAI_SOURCE_ROW.actor).is_err()
    {
        return Err("Samurai trial lacks its retained source actor/profile".into());
    }
    Ok(())
}
pub fn beastmaster_identity() -> u64 {
    crate::area::fingerprint(BEASTMASTER_SOURCE.as_bytes()) ^ samurai_identity()
}
pub fn dragoon_identity() -> u64 {
    crate::area::fingerprint(DRAGOON_SOURCE.as_bytes()) ^ beastmaster_identity()
}
pub fn summoner_identity() -> u64 {
    crate::area::fingerprint(SUMMONER_SOURCE.as_bytes()) ^ dragoon_identity()
}
pub fn bard_identity() -> u64 {
    crate::area::fingerprint(BARD_SOURCE.as_bytes()) ^ summoner_identity()
}
pub fn ninja_identity() -> u64 {
    crate::area::fingerprint(NINJA_SOURCE.as_bytes()) ^ bard_identity()
}
pub fn blue_identity() -> u64 {
    crate::area::fingerprint(BLUE_SOURCE.as_bytes()) ^ ninja_identity()
}
pub fn corsair_identity() -> u64 {
    crate::area::fingerprint(CORSAIR_SOURCE.as_bytes()) ^ blue_identity()
}
pub fn dancer_identity() -> u64 {
    crate::area::fingerprint(DANCER_SOURCE.as_bytes()) ^ corsair_identity()
}
pub fn scholar_identity() -> u64 {
    crate::area::fingerprint(SCHOLAR_SOURCE.as_bytes()) ^ dancer_identity()
}
pub fn validate_scholar_definition() -> Result<(), String> {
    if !SCHOLAR_SOURCE
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .eq([
            "FFXI_SCHOLAR_STARS 1",
            "trial 20 2557 139 3300 0",
            "source 20 147 0x01093026 kill 5",
            "maat 0x0108b019 -156 25.250616 118",
            "policy reuse-existing-WAR-arena-body-and-profile independent-SCH-controller no-population-mutation",
            "policy maat-helix-each-think damage110-through-shared-player-damage spell-blocked-by-silence no-arts-or-stratagems",
            "policy tabula-rasa-once-half-hp used-bit-only concession-rule-unchanged no-double-rewards no-exp-or-resource-grants",
        ])
        || SCHOLAR_TRIAL.testimony.testimony_job() != Some(Job::Scholar)
    {
        return Err("Unknown Scholar trial extension".into());
    }
    let enemies = crate::enemies::builtin()?;
    if enemies.actor(SCHOLAR_MAAT)?.hp != 3300 || enemies.actor(SCHOLAR_SOURCE_ROW.actor).is_err() {
        return Err("Scholar trial lacks its actual source/profile".into());
    }
    Ok(())
}
pub fn validate_dancer_definition() -> Result<(), String> {
    if !DANCER_SOURCE
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .eq([
            "FFXI_DANCER_STARS 1",
            "trial 19 2556 139 3300 0",
            "source 19 147 0x01093025 kill 5",
            "maat 0x0108b019 -156 25.250616 118",
            "policy reuse-existing-WAR-arena-body-and-profile independent-DNC-controller no-population-mutation",
            "policy maat-violent-flourish-each-think damage90-through-shared-player-damage no-steps-or-finishing-moves",
            "policy trance-once-half-hp used-bit-only concession-rule-unchanged no-double-rewards no-exp-or-resource-grants",
        ])
        || DANCER_TRIAL.testimony.testimony_job() != Some(Job::Dancer)
    {
        return Err("Unknown Dancer trial extension".into());
    }
    let enemies = crate::enemies::builtin()?;
    if enemies.actor(DANCER_MAAT)?.hp != 3300 || enemies.actor(DANCER_SOURCE_ROW.actor).is_err() {
        return Err("Dancer trial lacks its actual source/profile".into());
    }
    Ok(())
}
pub fn validate_corsair_definition() -> Result<(), String> {
    if !CORSAIR_SOURCE
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .eq([
            "FFXI_CORSAIR_STARS 1",
            "trial 17 2332 139 3300 0",
            "source 17 147 0x01093024 kill 5",
            "maat 0x0108b019 -156 25.250616 118",
            "policy reuse-existing-WAR-arena-body-and-profile independent-COR-controller no-population-mutation",
            "policy maat-quick-draw-each-think damage100-through-shared-player-damage no-cards",
            "policy wild-card-once-half-hp used-bit-only concession-rule-unchanged no-double-rewards no-exp-or-resource-grants",
        ])
        || CORSAIR_TRIAL.testimony.testimony_job() != Some(Job::Corsair)
    {
        return Err("Unknown Corsair trial extension".into());
    }
    let enemies = crate::enemies::builtin()?;
    if enemies.actor(CORSAIR_MAAT)?.hp != 3300 || enemies.actor(CORSAIR_SOURCE_ROW.actor).is_err() {
        return Err("Corsair trial lacks its actual source/profile".into());
    }
    Ok(())
}
pub fn validate_blue_definition() -> Result<(), String> {
    if !BLUE_SOURCE
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .eq([
            "FFXI_BLUE_STARS 1",
            "trial 16 2331 139 3300 0",
            "source 16 147 0x01093023 kill 5",
            "maat 0x0108b019 -156 25.250616 118",
            "policy reuse-existing-WAR-arena-body-and-profile independent-BLU-controller no-population-mutation",
            "policy maat-physical-blue-magic-strike-each-think damage120-through-shared-player-damage no-MP",
            "policy azure-lore-once-half-hp doubles-strikes-30s concession-rule-unchanged no-double-rewards no-exp-or-resource-grants",
        ])
        || BLUE_TRIAL.testimony.testimony_job() != Some(Job::BlueMage)
    {
        return Err("Unknown Blue Mage trial extension".into());
    }
    let enemies = crate::enemies::builtin()?;
    if enemies.actor(BLUE_MAAT)?.hp != 3300 || enemies.actor(BLUE_SOURCE_ROW.actor).is_err() {
        return Err("Blue Mage trial lacks its actual source/profile".into());
    }
    Ok(())
}
pub fn validate_ninja_definition() -> Result<(), String> {
    if !NINJA_SOURCE
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .eq([
            "FFXI_NINJA_STARS 1",
            "trial 13 1438 139 3300 0",
            "source 13 149 0x01095007 kill 5",
            "maat 0x0108b019 -156 25.250616 118",
            "policy reuse-existing-WAR-arena-body-and-profile independent-NIN-controller no-population-mutation",
            "policy maat-utsusemi-three-shadows-absorb-player-melee recast30s instant-authored no-tools",
            "policy mijin-gakure-once-half-hp damage-quarter-current-maat-hp-to-player maat-survives concession-rule-unchanged no-double-rewards no-exp-or-resource-grants",
        ])
        || NINJA_TRIAL.testimony.testimony_job() != Some(Job::Ninja)
    {
        return Err("Unknown Ninja trial extension".into());
    }
    let enemies = crate::enemies::builtin()?;
    if enemies.actor(NINJA_MAAT)?.hp != 3300 || enemies.actor(NINJA_SOURCE_ROW.actor).is_err() {
        return Err("Ninja trial lacks its actual source/profile".into());
    }
    Ok(())
}
pub fn validate_bard_definition() -> Result<(), String> {
    if !BARD_SOURCE
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .eq([
            "FFXI_BARD_STARS 1",
            "trial 10 1435 139 3300 0",
            "source 10 149 0x01095006 kill 5",
            "maat 0x0108b019 -156 25.250616 118",
            "policy reuse-existing-WAR-arena-body-and-profile independent-BRD-controller no-population-mutation",
            "policy enemy-songs-through-shared-runtime songs-cost-no-MP foe-requiem-on-player magic-finale-on-player-songs",
            "policy self-valor-minuet-raises-own-melee-by-inverse-defense-rule no-double-rewards no-exp-or-resource-grants",
        ])
        || BARD_TRIAL.testimony.testimony_job() != Some(Job::Bard)
    {
        return Err("Unknown Bard trial extension".into());
    }
    let enemies = crate::enemies::builtin()?;
    if enemies.actor(BARD_MAAT)?.hp != 3300 || enemies.actor(BARD_SOURCE_ROW.actor).is_err() {
        return Err("Bard trial lacks its actual source/profile".into());
    }
    Ok(())
}
pub fn validate_summoner_definition() -> Result<(), String> {
    if !SUMMONER_SOURCE.lines().filter(|l|!l.is_empty()&&!l.starts_with('#')).eq([
"FFXI_SUMMONER_STARS 1","trial 15 1440 139 3300 800","source 15 150 0x01096036 kill 5","maat 0x0108b019 -156 25.250616 118",
"policy reuse-existing-WAR-arena-body-and-profile independent-SMN-controller no-population-mutation",
"policy one-hostile-Garuda-level66 finite-master-MP800 separate-rage-ward60seconds actual-PET1-resources no-pet-defeat-owner-victory",
"policy astral-flow-once-half-hp paid-pacts no-NPC-resummon no-double-rewards no-exp-or-resource-grants",
])||SUMMONER_TRIAL.testimony.testimony_job()!=Some(Job::Summoner){return Err("Unknown Summoner trial extension".into());}
    let enemies = crate::enemies::builtin()?;
    if enemies.actor(SUMMONER_MAAT)?.hp != 3300 || enemies.actor(SUMMONER_SOURCE_ROW.actor).is_err()
    {
        return Err("Summoner trial lacks its actual source/profile".into());
    }
    Ok(())
}
pub fn validate_dragoon_definition() -> Result<(), String> {
    if !DRAGOON_SOURCE.lines().filter(|l| !l.is_empty() && !l.starts_with('#')).eq([
        "FFXI_DRAGOON_STARS 1",
        "trial 14 1439 139 3300 0",
        "source 14 150 0x01096017 kill 5",
        "maat 0x0108b019 -156 25.250616 118",
        "policy reuse-existing-WAR-arena-body-and-profile independent-DRG-controller no-population-mutation",
        "policy one-hostile-wyvern-level66 actual-PET1-resources no-pet-defeat-owner-victory no-double-rewards",
        "policy owner-defeat-clears-pet paid-player-call-and-SP-retained no-exp-or-resource-grants",
    ]) || DRAGOON_TRIAL.testimony.testimony_job() != Some(Job::Dragoon) {
        return Err("Unknown Dragoon trial extension".into());
    }
    let enemies = crate::enemies::builtin()?;
    if enemies.actor(DRAGOON_MAAT)?.hp != DRAGOON_TRIAL.hp
        || enemies.actor(DRAGOON_SOURCE_ROW.actor).is_err()
    {
        return Err("Dragoon trial lacks its retained source actor/profile".into());
    }
    Ok(())
}
pub fn validate_beastmaster_definition() -> Result<(), String> {
    if !BEASTMASTER_SOURCE.lines().filter(|l|!l.is_empty()&&!l.starts_with('#')).eq([
        "FFXI_BEASTMASTER_STARS 1",
        "trial 9 1434 139 3300 0",
        "source 9 114 0x01072122 kill 5",
        "maat 0x0108b019 -156 25.250616 118",
        "policy reuse-existing-WAR-arena-body-and-profile independent-BST-controller no-population-mutation",
        "policy one-hostile-pet-level66 actual-PET1-resources no-pet-defeat-owner-victory no-double-rewards",
        "policy owner-defeat-clears-pet paid-player-jugs-and-SP-retained no-exp-or-resource-grants",
    ]) || BEASTMASTER_TRIAL.testimony.testimony_job()!=Some(Job::Beastmaster) {
        return Err("Unknown Beastmaster trial extension".into());
    }
    let enemies = crate::enemies::builtin()?;
    if enemies.actor(BEASTMASTER_MAAT)?.hp != BEASTMASTER_TRIAL.hp
        || enemies.actor(BEASTMASTER_SOURCE_ROW.actor).is_err()
    {
        return Err("Beastmaster trial lacks its retained source actor/profile".into());
    }
    Ok(())
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Acquisition {
    Kill,
    Steal,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Source {
    pub job: Job,
    pub ordinal: u16,
    pub actor: u32,
    pub kind: Acquisition,
    pub chance: u64,
}
pub const SOURCES: [Source; 6] = [
    Source {
        job: Job::Warrior,
        ordinal: 147,
        actor: 0x01093189,
        kind: Acquisition::Kill,
        chance: 5,
    },
    Source {
        job: Job::Monk,
        ordinal: 151,
        actor: 0x0109717f,
        kind: Acquisition::Kill,
        chance: 5,
    },
    Source {
        job: Job::WhiteMage,
        ordinal: 151,
        actor: 0x0109719f,
        kind: Acquisition::Kill,
        chance: 5,
    },
    Source {
        job: Job::BlackMage,
        ordinal: 147,
        actor: 0x0109319a,
        kind: Acquisition::Kill,
        chance: 5,
    },
    Source {
        job: Job::RedMage,
        ordinal: 148,
        actor: 0x01094009,
        kind: Acquisition::Kill,
        chance: 5,
    },
    Source {
        job: Job::Thief,
        ordinal: 147,
        actor: 0x01093199,
        kind: Acquisition::Steal,
        chance: 5,
    },
];
/// Called once by the authoritative resolved-kill/Steal transaction, which owns
/// the saved random nonce and repeat-claim gate. Item drops do not require quest
/// acceptance; rarity covers the bag and home storage together.
pub fn acquire(
    progress: Progress,
    ordinal: u16,
    actor: u32,
    kind: Acquisition,
    roll: u64,
    bag: &mut Bag,
    storage: Storage,
) -> Option<(Item, bool)> {
    acquire_at(
        crate::session_rules::Rules::DEFAULT,
        progress,
        ordinal,
        actor,
        kind,
        roll,
        bag,
        storage,
    )
}
/// re754: [`acquire`] with the source's one-in-N chance at the session drop
/// rate (unchanged by default).
#[allow(clippy::too_many_arguments)]
pub fn acquire_at(
    rules: crate::session_rules::Rules,
    progress: Progress,
    ordinal: u16,
    actor: u32,
    kind: Acquisition,
    roll: u64,
    bag: &mut Bag,
    storage: Storage,
) -> Option<(Item, bool)> {
    if !progress.enabled() {
        return None;
    }
    let source = SOURCES
        .iter()
        .chain(std::iter::once(&PALADIN_SOURCE_ROW))
        .chain(std::iter::once(&DARK_KNIGHT_SOURCE_ROW))
        .chain(std::iter::once(&RANGER_SOURCE_ROW))
        .chain(std::iter::once(&SAMURAI_SOURCE_ROW))
        .chain(std::iter::once(&BEASTMASTER_SOURCE_ROW))
        .chain(std::iter::once(&DRAGOON_SOURCE_ROW))
        .chain(std::iter::once(&SUMMONER_SOURCE_ROW))
        .chain(std::iter::once(&BARD_SOURCE_ROW))
        .chain(std::iter::once(&NINJA_SOURCE_ROW))
        .chain(std::iter::once(&BLUE_SOURCE_ROW))
        .chain(std::iter::once(&CORSAIR_SOURCE_ROW))
        .chain(std::iter::once(&DANCER_SOURCE_ROW))
        .chain(std::iter::once(&SCHOLAR_SOURCE_ROW))
        .find(|s| s.ordinal == ordinal && s.actor == actor && s.kind == kind)?;
    if !rules.one_in(roll, source.chance) {
        return None;
    }
    let item = trial(source.job).testimony;
    let received = storage.count(item) == 0 && bag.add(item, 1);
    Some((item, received))
}
fn parse(source: &str) -> Result<Vec<Trial>, String> {
    let mut lines = source
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'));
    for expected in [
        "FFXI_STARS 1",
        "quest 8 1 jeuno.shattering.stars 66 75",
        "policy solo no-support-job ten-minute-entry-clock first-win-report-at-maat single-use-testimony no-entry-refill pause-freeze no-exp-grant",
        "policy whm-engaged-five-minutes-or-actual5000healing thf-first-completion-instant-warp-steal replay-damage-required",
    ] {
        if lines.next() != Some(expected) {
            return Err("Unknown Shattering Stars policy".into());
        }
    }
    let mut out = Vec::new();
    for job in Job::ALL {
        let f = lines
            .next()
            .ok_or("Missing trial")?
            .split_whitespace()
            .collect::<Vec<_>>();
        if f.len() != 6 || f[0] != "trial" {
            return Err("Invalid Stars trial row".into());
        }
        let n = |i: usize| {
            f[i].parse::<u16>()
                .map_err(|_| "Invalid Stars number".to_string())
        };
        let row = Trial {
            job,
            testimony: Item::decode(u32::from(n(2)?))?,
            ordinal: n(3)?,
            hp: n(4)?,
            mp: n(5)?,
        };
        let expected_arena = match job {
            Job::Warrior | Job::BlackMage => 139,
            Job::Monk | Job::WhiteMage => 146,
            Job::RedMage | Job::Thief => 144,
            // The Stars pack is authored for the six encoded jobs only.
            _ => return Err("Stars row names a job with no authored trial".into()),
        };
        if n(1)? != job as u16
            || row.testimony.testimony_job() != Some(job)
            || row.ordinal != expected_arena
            || row.hp < 1000
            || row.mp > 2000
        {
            return Err("Invalid Stars job/testimony/arena".into());
        }
        out.push(row);
    }
    for source in SOURCES {
        let kind = match source.kind {
            Acquisition::Kill => "kill",
            Acquisition::Steal => "steal",
        };
        let row = format!(
            "source {} {} {:#010x} {kind} {}",
            source.job as u8, source.ordinal, source.actor, source.chance
        );
        if lines.next() != Some(row.as_str()) {
            return Err("Invalid Stars acquisition identity/policy".into());
        }
    }
    if lines.next().is_some() {
        return Err("Unexpected Stars definitions".into());
    }
    Ok(out)
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Phase {
    #[default]
    Idle,
    Invited,
    Preparing,
    Engaged,
    Won,
    Lost,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Reason {
    #[default]
    None,
    Damage,
    Survival,
    Healing,
    Steal,
    Defeat,
    Timeout,
    Withdraw,
}
/// What the authored gate allows for one job right now. Read-only: naming a job
/// never grants an invitation, consumes a testimony or starts a duel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Entry {
    /// No invitation is held; Maat can grant one for this job.
    InviteReady,
    /// The invitation for this job is held; the arena service starts the attempt.
    Invited,
    /// The engine refuses this job now, with its own reason.
    Refused(&'static str),
}
/// Trusted bridge for an independently validated Puppetmaster trial record.
/// This has no wire representation or public raw constructor. Its adapters are
/// inactive until the independent arena and persistence integration is present.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IndependentContext {
    reported_cap75: bool,
    inside: bool,
}
impl IndependentContext {
    /// Only the independent PUP record validator may supply this context, after
    /// checking its full receipt. A mere victory is not a reported cap receipt.
    pub(crate) fn from_validated_puppetmaster(reported_cap75: bool, inside: bool) -> Self {
        Self {
            reported_cap75,
            inside,
        }
    }
    fn validate(
        self,
        career: Career,
        stars_complete: bool,
        stars_inside: bool,
    ) -> Result<(), String> {
        let cap = crate::job_content::rules_for(career)?.level_cap();
        if !crate::campaign::nation_play(career.campaign())
            || (cap >= 75) != (stars_complete || self.reported_cap75)
            || career.solo_trial() != (stars_inside || self.inside)
            || self.inside
                && (stars_inside
                    || career.main() != Some(Job::Puppetmaster)
                    || crate::melee_skills::career_level(career) < GATE_LEVEL)
        {
            return Err(
                "Independent PUP receipt, career cap or solo context disagree; preserve save"
                    .into(),
            );
        }
        Ok(())
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Progress {
    enabled: bool,
    accepted: bool,
    complete: bool,
    wins: u32,
    job: Option<Job>,
    phase: Phase,
    reason: Reason,
    attempts: u32,
    elapsed: u32,
    engaged: u32,
    healed: u32,
    inside: bool,
}
impl Progress {
    pub fn enabled(self) -> bool {
        self.enabled
    }
    pub fn accepted(self) -> bool {
        self.accepted
    }
    pub fn completed(self) -> bool {
        self.complete
    }
    pub fn phase(self) -> Phase {
        self.phase
    }
    pub fn reason(self) -> Reason {
        self.reason
    }
    pub fn job(self) -> Option<Job> {
        self.job
    }
    pub fn attempts(self) -> u32 {
        self.attempts
    }
    pub fn elapsed(self) -> u32 {
        self.elapsed
    }
    pub fn engaged_ticks(self) -> u32 {
        self.engaged
    }
    pub fn healed(self) -> u32 {
        self.healed
    }
    pub fn won(self, job: Job) -> bool {
        trial(job).hp != 0 && self.wins & (1 << (job as u8 - 1)) != 0
    }
    /// Requires the Wave D envelope; old readers cannot interpret new job trial state.
    pub fn expanded_trials_used(self) -> bool {
        self.job == Some(Job::DarkKnight)
            || self.ranger_trials_used()
            || self.samurai_trials_used()
            || self.beastmaster_trials_used()
            || self.summoner_trials_used()
            || self.bard_trials_used()
            || self.ninja_trials_used()
            || self.blue_trials_used()
            || self.corsair_trials_used()
            || self.dancer_trials_used()
            || self.scholar_trials_used()
            || self.wins & !0x7f != 0
    }
    pub fn ranger_trials_used(self) -> bool {
        self.job == Some(Job::Ranger) || self.won(Job::Ranger)
    }
    pub fn beastmaster_trials_used(self) -> bool {
        self.job == Some(Job::Beastmaster) || self.won(Job::Beastmaster)
    }
    pub fn scholar_trials_used(self) -> bool {
        self.job == Some(Job::Scholar) || self.won(Job::Scholar)
    }
    pub fn dancer_trials_used(self) -> bool {
        self.job == Some(Job::Dancer) || self.won(Job::Dancer)
    }
    pub fn corsair_trials_used(self) -> bool {
        self.job == Some(Job::Corsair) || self.won(Job::Corsair)
    }
    pub fn blue_trials_used(self) -> bool {
        self.job == Some(Job::BlueMage) || self.won(Job::BlueMage)
    }
    pub fn ninja_trials_used(self) -> bool {
        self.job == Some(Job::Ninja) || self.won(Job::Ninja)
    }
    pub fn bard_trials_used(self) -> bool {
        self.job == Some(Job::Bard) || self.won(Job::Bard)
    }
    pub fn summoner_trials_used(self) -> bool {
        self.job == Some(Job::Summoner) || self.won(Job::Summoner)
    }
    pub fn dragoon_trials_used(self) -> bool {
        self.job == Some(Job::Dragoon) || self.won(Job::Dragoon)
    }
    pub fn samurai_trials_used(self) -> bool {
        self.job == Some(Job::Samurai) || self.won(Job::Samurai)
    }
    pub fn in_trial(self) -> bool {
        matches!(self.phase, Phase::Preparing | Phase::Engaged)
    }
    /// Restrictions persist through concession/defeat until the host exits.
    pub fn inside(self) -> bool {
        self.inside
    }
    pub fn validate_arena(
        self,
        scene: u64,
        round: Option<crate::practice::Round>,
    ) -> Result<(), String> {
        if !self.inside {
            return Ok(());
        }
        let job = self.job.ok_or("Solo trial has no job")?;
        let arena = crate::landscapes::VERIFIED
            .iter()
            .find(|a| a.area == trial(job).ordinal)
            .ok_or("Missing verified trial landscape")?;
        if arena.scene != scene
            || round.is_some_and(|r| r.opponent.npc_id() != maat_actor(job))
            || self.phase == Phase::Preparing && round.is_some_and(|r| r.active())
            || matches!(self.phase, Phase::Won | Phase::Lost) && round.is_some_and(|r| r.active())
        {
            return Err("Saved trial does not match its arena or opponent; preserve save".into());
        }
        Ok(())
    }
    pub fn first_transport(self) -> bool {
        self.phase == Phase::Invited && !self.complete
    }
    pub fn adopt(
        &mut self,
        career: Career,
        royal_enabled: bool,
        complete_pack: bool,
    ) -> Result<bool, String> {
        if !crate::campaign::nation_play(career.campaign()) || !royal_enabled || !complete_pack {
            return Err("Shattering Stars requires the complete source-bound trial/acquisition pack and Royal checkpoint".into());
        }
        if self.enabled {
            return Ok(false);
        }
        if *self != Self::default() {
            return Err("Unknown Stars state; preserve save".into());
        }
        self.enabled = true;
        Ok(true)
    }
    fn validate_record(self) -> Result<(), String> {
        parse(SOURCE)?;
        if !self.enabled {
            return if self == Self::default() {
                Ok(())
            } else {
                Err("Disabled Stars record contains progress".into())
            };
        }
        // Bits 0..=16 (Warrior..Corsair), 18 (Dancer) and 19 (Scholar);
        // Puppetmaster's bit 17 stays prohibited.
        if self.wins & !0xdffff != 0
            || self.job.is_some_and(|job| trial(job).hp == 0)
            || self.in_trial() && !self.inside
            || self.inside
                && !matches!(
                    self.phase,
                    Phase::Preparing | Phase::Engaged | Phase::Won | Phase::Lost
                )
            || self.elapsed > DEADLINE
            || self.engaged > self.elapsed
            || self.healed > 1_000_000
            || self.complete && (!self.accepted || self.wins == 0)
            || !self.accepted && (self.phase != Phase::Idle || self.wins != 0 || self.attempts != 0)
            || self.phase == Phase::Idle
                && (self.job.is_some()
                    || self.reason != Reason::None
                    || self.elapsed != 0
                    || self.engaged != 0
                    || self.healed != 0)
            || self.phase != Phase::Idle && (!self.accepted || self.job.is_none())
            || self.phase == Phase::Invited
                && (self.reason != Reason::None
                    || self.elapsed != 0
                    || self.engaged != 0
                    || self.healed != 0)
            || self.in_trial() && (self.reason != Reason::None || self.attempts == 0)
            || self.phase == Phase::Preparing && (self.engaged != 0 || self.healed != 0)
            || self.phase == Phase::Won
                && (!matches!(
                    self.reason,
                    Reason::Damage | Reason::Survival | Reason::Healing | Reason::Steal
                ) || self.attempts == 0
                    || self.job.is_none_or(|j| !self.won(j)))
            || self.phase == Phase::Lost
                && (!matches!(
                    self.reason,
                    Reason::Defeat | Reason::Timeout | Reason::Withdraw
                ) || self.attempts == 0)
            || self.reason == Reason::Timeout && self.elapsed != DEADLINE
            || matches!(self.reason, Reason::Survival | Reason::Healing)
                && self.job != Some(Job::WhiteMage)
            || self.reason == Reason::Survival && self.engaged != SURVIVAL
            || self.reason == Reason::Healing && self.healed < 5000
            || self.reason == Reason::Steal && (self.job != Some(Job::Thief) || self.complete)
            || !self.complete
                && self.wins != 0
                && (self.phase != Phase::Won || self.wins.count_ones() != 1)
        {
            return Err("Inconsistent Stars stage/claim/timer; preserve save".into());
        }
        Ok(())
    }
    pub fn validate(
        self,
        career: Career,
        clouds: bool,
        bag: Bag,
        storage: Storage,
    ) -> Result<(), String> {
        self.validate_with_context(career, clouds, bag, storage, None)
    }
    /// An independent receipt supplies only its own cap/solo context; every
    /// Stars claim, testimony, prerequisite and job invariant still applies.
    pub fn validate_with_context(
        self,
        career: Career,
        clouds: bool,
        bag: Bag,
        storage: Storage,
        context: Option<IndependentContext>,
    ) -> Result<(), String> {
        self.validate_record()?;
        if let Some(context) = context {
            context.validate(career, self.complete, self.inside)?;
        }
        let cap = crate::job_content::rules_for(career)?.level_cap();
        if (self.complete || context.is_some_and(|c| c.reported_cap75)) != (cap >= 75)
            || career.solo_trial() != (self.inside || context.is_some_and(|c| c.inside))
            || self.enabled && !crate::campaign::nation_play(career.campaign())
            || self.accepted && (!clouds || cap < 70)
            || self.inside && career.main() != self.job
            || TESTIMONIES.into_iter().chain([Item::InstantWarp]).any(|i| {
                let n = u32::from(bag.count(i)) + u32::from(storage.count(i));
                n > 1 || n != 0 && !self.enabled
            })
        {
            return Err(
                "Stars progress, rare ownership or earned level limit disagree; preserve save"
                    .into(),
            );
        }
        Ok(())
    }
    pub fn accept(&mut self, career: Career, clouds: bool) -> Result<bool, String> {
        self.accept_with_context(career, clouds, None)
    }
    /// Optional later Maat progression after an independently earned cap75.
    /// Acceptance grants no Stars win or completion and cannot overlap trials.
    pub fn accept_with_context(
        &mut self,
        career: Career,
        clouds: bool,
        context: Option<IndependentContext>,
    ) -> Result<bool, String> {
        if let Some(context) = context {
            context.validate(career, self.complete, self.inside)?;
            if context.inside {
                return Ok(false);
            }
        }
        if !self.enabled || self.accepted || !clouds {
            return Ok(false);
        }
        let cap = crate::job_content::rules_for(career)?.level_cap();
        if !(cap == 70 || cap >= 75 && context.is_some_and(|c| c.reported_cap75))
            || crate::melee_skills::career_level(career) < GATE_LEVEL
        {
            return Ok(false);
        }
        self.accepted = true;
        Ok(true)
    }
    pub fn arena_name(job: Job) -> &'static str {
        match job {
            Job::Warrior
            | Job::BlackMage
            | Job::Paladin
            | Job::DarkKnight
            | Job::Ranger
            | Job::Samurai
            | Job::Dragoon
            | Job::Summoner
            | Job::Bard
            | Job::Ninja
            | Job::BlueMage
            | Job::Corsair
            | Job::Dancer
            | Job::Scholar => "Horlais Peak",
            Job::Monk | Job::WhiteMage => "Balga's Dais",
            Job::RedMage | Job::Thief => "Waughroon Shrine",
            _ => "No trial staged",
        }
    }
    pub fn report_blocker(self, career: Career) -> Option<&'static str> {
        if !self.enabled {
            Some("Install and adopt the Shattering Stars pack first")
        } else if self.inside || career.solo_trial() {
            Some("Leave the solo battlefield before reporting to Maat")
        } else if self.phase != Phase::Won {
            Some("Win your solo trial first")
        } else {
            None
        }
    }
    pub fn pages(self, career: Career, bag: Bag) -> Vec<String> {
        let mut pages=vec!["Shattering Stars: prove your current main job against Maat in a solo, ten-minute trial. Support jobs and companions are suspended until you leave. One matching testimony is consumed only when you enter; preparation is part of the timer.".into()];
        if !self.accepted {
            pages.push("Complete Riding on the Clouds and speak with Maat at main level66 or higher. Each supported job has its own testimony and trial. No EXP, equipment or resources are granted by acceptance.".into());
            return pages;
        }
        let current = career.main();
        match self.phase {
            Phase::Idle=>{if self.complete {pages.push("The earned level limit is75. Continue gaining ordinary EXP on any supported job. Additional job trials remain optional replays; they do not grant levels or replenish resources.".into());}
                pages.push(current.map_or("Select a main job first.".into(),|j|format!("Bring {} in your bag and press G here for a {} invitation to {}. Your testimony is retained until admission. Bag: {}.",trial(j).testimony.label(),j.label(),Self::arena_name(j),bag.count(trial(j).testimony))));},
            Phase::Invited=>{let j=self.job.unwrap();pages.push(format!("Invitation: {} at {}. Bring {} to that arena's Burning Circle. Speak at the circle and choose Shattering Stars. You may prepare before provoking Maat, but the ten-minute clock runs after entry.",j.label(),Self::arena_name(j),trial(j).testimony.label()));},
            Phase::Preparing|Phase::Engaged=>{let seconds=(DEADLINE-self.elapsed).div_ceil(60);pages.push(format!("Solo trial: {} | {:02}:{:02} remaining. Testimony consumed. {}",self.job.unwrap().label(),seconds/60,seconds%60,if self.phase==Phase::Preparing {"Prepare, then provoke Maat to begin combat."}else{"Defeat/concession or withdrawal ends this attempt."}));},
            Phase::Won=>pages.push(if self.inside {"Maat concedes. Leave through the battlefield return service, then report to Maat in Ru'Lude Gardens. Your paid resources and cooldowns are retained.".into()}else if !self.complete {"You won. Press G here to report your victory and earn the permanent level75 limit. This unlocks progression; it does not grant EXP or levels.".into()}else{"You won this replay. Press G here to record the report. No repeat EXP, gil, item or resource grant is awarded.".into()}),
            Phase::Lost=>pages.push(format!("Attempt ended: {}. {} Another entry needs a newly acquired matching testimony; earned character progress and paid costs remain.",match self.reason {Reason::Defeat=>"defeat",Reason::Timeout=>"time expired",Reason::Withdraw=>"withdrawal",_=>"failed"},if self.inside {"Leave at the battlefield return; if defeated, return to your home point."}else{"Bring a new testimony to Maat and press G for another invitation."})),
        }
        if self.complete {
            pages.push(format!(
                "Job victories: {}.",
                Job::ROSTER
                    .into_iter()
                    .filter(|j| self.won(*j))
                    .map(Job::label)
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        pages
    }
    pub fn invite_blocker(self, career: Career, bag: Bag) -> Option<&'static str> {
        if !self.enabled {
            Some("Install and adopt the complete Shattering Stars content pack first")
        } else if !self.accepted {
            Some("Speak with Maat at main level66+ after Riding on the Clouds")
        } else if self.inside || self.phase == Phase::Won {
            Some("Finish or report the current trial first")
        } else if self.phase == Phase::Invited && self.job == career.main() {
            Some("Invitation already held; take your testimony to the assigned Burning Circle")
        } else if crate::melee_skills::career_level(career) < GATE_LEVEL {
            Some("Your current main job must be at least level66")
        } else if career.main().is_none_or(|job| trial(job).hp == 0) {
            Some("No trial is authored for your current main job")
        } else if career
            .main()
            .is_none_or(|j| bag.count(trial(j).testimony) != 1)
        {
            Some("Bring the testimony for your current main job in your bag")
        } else {
            None
        }
    }
    /// The gate state of one job's trial, reusing the invitation predicates
    /// above. `Invited` is the only state that reaches arena admission; that
    /// service then applies its own testimony, arena and lifecycle checks.
    pub fn entry(self, career: Career, bag: Bag, job: Job) -> Entry {
        if !self.enabled || !self.accepted || self.inside || self.phase == Phase::Won {
            return Entry::Refused(
                self.invite_blocker(career, bag)
                    .unwrap_or("Finish or report the current trial first"),
            );
        }
        if self.phase == Phase::Invited && self.job == Some(job) {
            return Entry::Invited;
        }
        if career.main() != Some(job) {
            return Entry::Refused("The invitation binds to your current main job");
        }
        match self.invite_blocker(career, bag) {
            Some(reason) => Entry::Refused(reason),
            None => Entry::InviteReady,
        }
    }
    pub fn invite(&mut self, career: Career, bag: Bag) -> bool {
        if self.invite_blocker(career, bag).is_some() {
            return false;
        }
        self.job = career.main();
        self.phase = Phase::Invited;
        self.reason = Reason::None;
        self.elapsed = 0;
        self.engaged = 0;
        self.healed = 0;
        true
    }
    /// Successful arena admission consumes exactly one testimony. Admission does
    /// changes only solo eligibility, not progress, HP/MP/TP, gear or cooldowns.
    pub fn admit(&mut self, career: &mut Career, ordinal: u16, bag: &mut Bag) -> bool {
        let Some(job) = self.job else {
            return false;
        };
        if self.phase != Phase::Invited
            || career.main() != Some(job)
            || ordinal != trial(job).ordinal
            || trial(job).hp == 0
            || crate::melee_skills::career_level(*career) < GATE_LEVEL
            || self.attempts == u32::MAX
        {
            return false;
        }
        let mut next = *bag;
        if !next.remove(trial(job).testimony, 1) {
            return false;
        }
        let mut next_career = *career;
        if next_career.set_solo_trial(true).is_err() {
            return false;
        }
        self.attempts += 1;
        self.phase = Phase::Preparing;
        self.inside = true;
        *bag = next;
        *career = next_career;
        true
    }
    /// The host first stops the encounter and returns to its checked arrival.
    /// No job, resource, timer, equipment or roster is refunded by this operation.
    pub fn leave(&mut self, career: &mut Career) -> Result<bool, String> {
        self.validate_record()?;
        if !self.inside || !matches!(self.phase, Phase::Won | Phase::Lost) {
            return Ok(false);
        }
        if !career.solo_trial() || career.main() != self.job {
            return Err("Trial exit and saved solo context disagree; preserve save".into());
        }
        career.set_solo_trial(false)?;
        self.inside = false;
        Ok(true)
    }
    /// Any authoritative hostile action, even an absorbed/resisted one, engages
    /// Maat. Selecting a target, moving, resting or self-buffing does not.
    pub fn engage(&mut self) -> bool {
        if self.phase != Phase::Preparing {
            return false;
        }
        self.phase = Phase::Engaged;
        true
    }
    fn victory(&mut self, reason: Reason) -> bool {
        if !self.in_trial() {
            return false;
        }
        let Some(job) = self.job else {
            return false;
        };
        self.wins |= 1 << (job as u8 - 1);
        self.reason = reason;
        self.phase = Phase::Won;
        true
    }
    /// Called with resolved authoritative HP; player defeat wins a simultaneous
    /// lethal exchange.20percent is the pack's explicit concession approximation.
    pub fn damage_resolved(&mut self, player_alive: bool, maat_hp: u16) -> bool {
        if !self.in_trial() {
            return false;
        }
        if !player_alive {
            self.fail(Reason::Defeat);
            return false;
        }
        let Some(job) = self.job else {
            return false;
        };
        self.phase == Phase::Engaged
            && u32::from(maat_hp) * 5 <= u32::from(trial(job).hp)
            && self.victory(Reason::Damage)
    }
    pub fn healing_resolved(&mut self, player_alive: bool, actual_hp: u16) -> bool {
        if self.phase != Phase::Engaged || self.job != Some(Job::WhiteMage) || !player_alive {
            return false;
        }
        self.credit_healing(actual_hp);
        self.healed >= 5000 && self.victory(Reason::Healing)
    }
    /// Credit actual spell/ability healing during a host tick, then resolve the
    /// concession after that tick's damage so defeat takes precedence.
    pub fn credit_healing(&mut self, actual_hp: u16) {
        if self.phase != Phase::Engaged || self.job != Some(Job::WhiteMage) {
            return;
        }
        self.healed = self
            .healed
            .saturating_add(u32::from(actual_hp))
            .min(1_000_000);
    }
    /// Call only after the shared Steal action actually succeeds. No successful
    /// quest claim is produced if its real rare-item transaction cannot fit.
    pub fn steal_resolved(&mut self, player_alive: bool, bag: &mut Bag, storage: Storage) -> bool {
        if !self.in_trial()
            || self.job != Some(Job::Thief)
            || self.complete
            || !player_alive
            || storage.count(Item::InstantWarp) != 0
        {
            return false;
        }
        let mut next = *bag;
        if !next.add(Item::InstantWarp, 1) {
            return false;
        }
        self.engage();
        if !self.victory(Reason::Steal) {
            return false;
        }
        *bag = next;
        true
    }
    pub fn fail(&mut self, reason: Reason) -> bool {
        if !self.in_trial()
            || !matches!(reason, Reason::Defeat | Reason::Timeout | Reason::Withdraw)
            || reason == Reason::Timeout && self.elapsed != DEADLINE
        {
            return false;
        }
        self.phase = Phase::Lost;
        self.reason = reason;
        true
    }
    /// One accepted simulation tick. Offline pause/menu freezes are handled by
    /// the host; no wall-clock time or offline progress is used.
    pub fn advance_tick(&mut self, player_alive: bool) {
        if !self.in_trial() {
            return;
        }
        if !player_alive {
            self.fail(Reason::Defeat);
            return;
        }
        self.elapsed += 1;
        if self.elapsed == DEADLINE {
            self.fail(Reason::Timeout);
            return;
        }
        if self.phase == Phase::Engaged && self.job == Some(Job::WhiteMage) {
            self.engaged += 1;
            if self.engaged == SURVIVAL {
                self.victory(Reason::Survival);
            }
        }
    }
    pub fn report(&mut self, career: &mut Career) -> Result<bool, String> {
        self.report_with_context(career, None)
    }
    /// Only a genuine, finished Maat victory can complete Stars. A prior PUP
    /// cap receipt avoids a second cap transition and never supplies a win bit.
    pub fn report_with_context(
        &mut self,
        career: &mut Career,
        context: Option<IndependentContext>,
    ) -> Result<bool, String> {
        self.validate_record()?;
        if let Some(context) = context {
            context.validate(*career, self.complete, self.inside)?;
        }
        if self.phase != Phase::Won || self.inside || career.solo_trial() {
            return Ok(false);
        }
        let cap = crate::job_content::rules_for(*career)?.level_cap();
        let already_earned = self.complete || context.is_some_and(|c| c.reported_cap75);
        if !crate::campaign::nation_play(career.campaign())
            || if already_earned { cap < 75 } else { cap != 70 }
        {
            return Err("Stars report and saved campaign limit disagree; preserve save".into());
        }
        let mut next = *career;
        if cap == 70 {
            next.unlock_stars()?;
        }
        let mut p = *self;
        p.complete = true;
        p.phase = Phase::Idle;
        p.job = None;
        p.reason = Reason::None;
        p.elapsed = 0;
        p.engaged = 0;
        p.healed = 0;
        p.validate_record()?;
        *self = p;
        *career = next;
        Ok(true)
    }
    pub fn encode(self) -> Result<[u8; RECORD_SIZE], String> {
        self.validate_record()?;
        let mut b = [0; RECORD_SIZE];
        if !self.enabled {
            return Ok(b);
        }
        b[..8].copy_from_slice(b"FFXISTAR");
        let paladin = self.job == Some(Job::Paladin) || self.won(Job::Paladin);
        let expanded = self.expanded_trials_used();
        b[8..12].copy_from_slice(
            &(if self.scholar_trials_used() {
                14u32
            } else if self.dancer_trials_used() {
                13u32
            } else if self.corsair_trials_used() {
                12u32
            } else if self.blue_trials_used() {
                11u32
            } else if self.ninja_trials_used() {
                10u32
            } else if self.bard_trials_used() {
                9u32
            } else if self.summoner_trials_used() {
                8u32
            } else if self.dragoon_trials_used() {
                7u32
            } else if self.beastmaster_trials_used() {
                6u32
            } else if self.samurai_trials_used() {
                5u32
            } else if self.ranger_trials_used() {
                4u32
            } else if expanded {
                3u32
            } else if paladin {
                2u32
            } else {
                1u32
            })
            .to_le_bytes(),
        );
        b[12..20].copy_from_slice(
            &(if self.scholar_trials_used() {
                scholar_identity()
            } else if self.dancer_trials_used() {
                dancer_identity()
            } else if self.corsair_trials_used() {
                corsair_identity()
            } else if self.blue_trials_used() {
                blue_identity()
            } else if self.ninja_trials_used() {
                ninja_identity()
            } else if self.bard_trials_used() {
                bard_identity()
            } else if self.summoner_trials_used() {
                summoner_identity()
            } else if self.dragoon_trials_used() {
                dragoon_identity()
            } else if self.beastmaster_trials_used() {
                beastmaster_identity()
            } else if self.samurai_trials_used() {
                samurai_identity()
            } else if self.ranger_trials_used() {
                ranger_identity()
            } else if expanded {
                dark_knight_identity()
            } else if paladin {
                paladin_identity()
            } else {
                identity()
            })
            .to_le_bytes(),
        );
        b[20] = u8::from(self.accepted);
        b[21] = u8::from(self.complete);
        b[22] = self.wins as u8;
        if expanded {
            b[44..48].copy_from_slice(&(self.wins >> 8).to_le_bytes());
        }
        b[23] = self.job.map_or(0, |j| j as u8);
        b[24] = self.phase as u8;
        b[25] = self.reason as u8;
        b[26] = u8::from(self.inside);
        for (at, n) in [
            (28, self.attempts),
            (32, self.elapsed),
            (36, self.engaged),
            (40, self.healed),
        ] {
            b[at..at + 4].copy_from_slice(&n.to_le_bytes());
        }
        Ok(b)
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() != RECORD_SIZE {
            return Err("Invalid Stars record extent".into());
        }
        if b.iter().all(|v| *v == 0) {
            return Ok(Self::default());
        }
        let revision = u32::from_le_bytes(b[8..12].try_into().unwrap());
        let record_identity = u64::from_le_bytes(b[12..20].try_into().unwrap());
        if &b[..8] != b"FFXISTAR"
            || !matches!(revision, 1..=14)
            || record_identity
                != if revision == 14 {
                    scholar_identity()
                } else if revision == 13 {
                    dancer_identity()
                } else if revision == 12 {
                    corsair_identity()
                } else if revision == 11 {
                    blue_identity()
                } else if revision == 10 {
                    ninja_identity()
                } else if revision == 9 {
                    bard_identity()
                } else if revision == 8 {
                    summoner_identity()
                } else if revision == 7 {
                    dragoon_identity()
                } else if revision == 6 {
                    beastmaster_identity()
                } else if revision == 5 {
                    samurai_identity()
                } else if revision == 4 {
                    ranger_identity()
                } else if revision == 3 {
                    dark_knight_identity()
                } else if revision == 2 {
                    paladin_identity()
                } else {
                    identity()
                }
            || b[20] > 1
            || b[21] > 1
            || b[26] > 1
        {
            return Err("Unknown Stars record/revision; preserve save".into());
        }
        let n = |at: usize| u32::from_le_bytes(b[at..at + 4].try_into().unwrap());
        let p = Self {
            enabled: true,
            accepted: b[20] != 0,
            complete: b[21] != 0,
            wins: u32::from(b[22]) | if revision >= 3 { n(44) << 8 } else { 0 },
            job: if b[23] == 0 {
                None
            } else {
                Some(Job::decode(b[23])?)
            },
            phase: match b[24] {
                0 => Phase::Idle,
                1 => Phase::Invited,
                2 => Phase::Preparing,
                3 => Phase::Engaged,
                4 => Phase::Won,
                5 => Phase::Lost,
                _ => return Err("Unknown Stars phase".into()),
            },
            reason: match b[25] {
                0 => Reason::None,
                1 => Reason::Damage,
                2 => Reason::Survival,
                3 => Reason::Healing,
                4 => Reason::Steal,
                5 => Reason::Defeat,
                6 => Reason::Timeout,
                7 => Reason::Withdraw,
                _ => return Err("Unknown Stars result".into()),
            },
            attempts: n(28),
            elapsed: n(32),
            engaged: n(36),
            healed: n(40),
            inside: b[26] != 0,
        };
        p.validate_record()?;
        if p.encode()? != b {
            return Err("Noncanonical Stars record/reserved bytes".into());
        }
        Ok(p)
    }
}

#[cfg(test)]
mod summoner_tests {
    use super::*;
    #[test]
    fn summoner_trial_is_actual_paid_and_independent_from_pet_defeat() {
        validate_summoner_definition().unwrap();
        assert_eq!(maat_actor(Job::Summoner), SUMMONER_MAAT);
        assert_eq!(
            (trial(Job::Summoner).hp, trial(Job::Summoner).mp),
            (3300, 800)
        );
        assert!(maat_matches(139, SUMMONER_MAAT, Job::Summoner));
        let p = Progress {
            enabled: true,
            accepted: true,
            wins: 1 << (Job::Summoner as u8 - 1),
            complete: true,
            ..Progress::default()
        };
        let b = p.encode().unwrap();
        assert_eq!(u32::from_le_bytes(b[8..12].try_into().unwrap()), 8);
        assert_eq!(Progress::decode(&b).unwrap(), p);
        let mut forged = b;
        forged[8..12].copy_from_slice(&7u32.to_le_bytes());
        forged[12..20].copy_from_slice(&dragoon_identity().to_le_bytes());
        assert!(Progress::decode(&forged).is_err());
        assert_eq!(DRAGOON_TRIAL.hp, 3300);
    }
}
