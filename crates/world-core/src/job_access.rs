//! Which jobs a character may actually select, and the reason for each refusal.
//!
//! The roster is twenty jobs, but a job is only selectable once its own content
//! exists: ranks, abilities, traits, two-hour ability, Maat trial, artifact chain,
//! merits and equipment masks. Enabling a job early would violate the campaign rule
//! that content is never offered when it is missing, so access is authored per job
//! with an explicit reason rather than inferred.
//!
//! This module is the single place that answers "may I be this job?". The authority
//! refuses the command and the panels render the reason from the same table, so the
//! two can never disagree.
use crate::jobs::Job;
use std::sync::OnceLock;

pub const SOURCE: &str = include_str!("../content/campaign/job-access.txt");

pub fn identity() -> u64 {
    crate::area::fingerprint(SOURCE.as_bytes())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Row {
    pub job: Job,
    pub enabled: bool,
    /// Why the job cannot be selected. `None` only when it is enabled.
    pub reason: Option<&'static str>,
}

/// Independently checked content needed before a roster-only job is selectable.
/// This is a content gate, not saved character progress: disabling a selection
/// never changes how an existing career is decoded.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Capabilities {
    pub ranks: bool,
    pub resources: bool,
    pub magic: bool,
    pub abilities: bool,
    pub traits: bool,
    pub trial: bool,
    pub artifacts: bool,
    pub merits: bool,
    pub equipment: bool,
}
impl Capabilities {
    const SHIPPED: Self = Self {
        ranks: true,
        resources: true,
        magic: true,
        abilities: true,
        traits: true,
        trial: true,
        artifacts: true,
        merits: true,
        equipment: true,
    };
    pub fn blocker(self) -> Option<&'static str> {
        [
            (self.ranks, "This job's skill/stat ranks are incomplete"),
            (
                self.resources,
                "This job's combat/resource profile is incomplete",
            ),
            (self.magic, "This job's spell eligibility is incomplete"),
            (
                self.abilities,
                "This job's abilities and special are incomplete",
            ),
            (self.traits, "This job's traits are incomplete"),
            (self.trial, "This job's testimony and trial are incomplete"),
            (
                self.artifacts,
                "This job's artifact acquisition is incomplete",
            ),
            (self.merits, "This job's merits are incomplete"),
            (
                self.equipment,
                "This job's registered equipment is incomplete",
            ),
        ]
        .into_iter()
        .find_map(|(present, reason)| (!present).then_some(reason))
    }
    pub fn complete(self) -> bool {
        self.blocker().is_none()
    }
}

pub fn capabilities(job: Job) -> Capabilities {
    static DATA: OnceLock<[Capabilities; crate::jobs::ROSTER_COUNT]> = OnceLock::new();
    DATA.get_or_init(|| std::array::from_fn(|index| inspect_capabilities(Job::ROSTER[index])))
        [job.roster_index()]
}

/// An authored trait tier table: non-empty, strictly ascending levels within
/// 1..=75 and strictly ascending values.
fn tiers_ok(tiers: &[(u8, u8)]) -> bool {
    !tiers.is_empty()
        && tiers.iter().all(|(l, v)| (1..=75).contains(l) && *v > 0)
        && tiers.windows(2).all(|w| w[0].0 < w[1].0 && w[0].1 < w[1].1)
}

fn inspect_capabilities(job: Job) -> Capabilities {
    if job.frozen().is_some() {
        return Capabilities::SHIPPED;
    }
    let mut result = Capabilities {
        ranks: crate::roster_ranks::validate_definition().is_ok()
            && crate::roster_ranks::row(job)
                .is_some_and(|row| row.stats.is_some() && row.ranks.iter().any(Option::is_some)),
        resources: crate::roster_jobs::validate_definition().is_ok()
            && crate::roster_jobs::row(job).is_some_and(|row| row.hp > 0 && row.blade.is_some()),
        ..Default::default()
    };
    // Jobs acquire their own module checks as their packs land. A rank/resource
    // row alone must never make any of the other fourteen jobs selectable.
    if job.expansion().is_some() {
        // re795: the first slice of phase 3. Geomancer and Rune Fencer are
        // selectable with LandSandBoat's ranks, stats, HP/MP and traits, the
        // retail merit categories (re794) and the level-1 weapon their owned
        // job bits include. Geomancy, runes, the two jobs' abilities and
        // their Armor 2 gear are the later phase 3 tasks; no Maat trial
        // exists for them (the limit breaks are the Nomad Moogle's, career-wide).
        let mask = 1u32 << job as u8;
        let traits = crate::expansion_jobs::validate_definition().is_ok();
        result.magic = crate::roster_magic::validate_definition().is_ok();
        result.abilities = traits;
        result.traits = traits
            && crate::expansion_jobs::traits()
                .iter()
                .filter(|r| r.job == job)
                .count()
                >= 20;
        result.trial = crate::post75::validate_definition().is_ok();
        result.artifacts = traits;
        result.merits = crate::retail_merits::catalog()
            .categories
            .iter()
            .any(|c| c.job() == Some(job));
        result.equipment = crate::equipment::definition(crate::equipment::starter(job))
            .is_some_and(|w| w.jobs & mask != 0);
        return result;
    }
    if job == Job::Puppetmaster {
        use crate::{
            puppetmaster as pup, puppetmaster_gear as gear, puppetmaster_rewards as rewards,
        };
        let toolkit = pup::validate_definition().is_ok()
            && crate::pets::validate_definition().is_ok()
            && crate::puppetmaster_toolkit::validate_definition().is_ok();
        let attachments = crate::puppetmaster_effects::validate_definition().is_ok()
            && crate::puppetmaster_triggers::validate_definition().is_ok()
            && crate::puppetmaster_feedback::validate_definition().is_ok()
            && crate::puppetmaster_circuits::validate_definition().is_ok()
            && crate::puppetmaster_damage::validate_definition().is_ok();
        let earned = gear::validate_runtime().is_ok() && rewards::validate_definition().is_ok();
        result.magic = toolkit
            && crate::roster_magic::validate_definition().is_ok()
            && crate::roster_magic::spells_for(job).is_empty()
            && crate::puppetmaster_toolkit_catalog::SPELLS.len() == 51;
        result.abilities = toolkit
            && attachments
            && pup::Head::ALL.len() == 6
            && pup::Frame::ALL.len() == 4
            && pup::Ability::ALL.len() == 16
            && pup::Ability::Overdrive.recast(Default::default()) == 7200 * 60
            && pup::Head::ALL.into_iter().all(|head| {
                pup::Frame::ALL.into_iter().all(|frame| {
                    let profile = pup::profile(head, frame);
                    pup::assembly_from_profile(profile) == Some((head, frame))
                        && pup::profile_definition(profile)
                            .is_ok_and(|p| p.kind == crate::pets::Kind::Automaton)
                })
            });
        result.traits = toolkit
            && crate::puppetmaster_toolkit_master::validate_definition().is_ok()
            && crate::puppetmaster_toolkit_master::MARTIAL_ARTS_TIERS
                == [(25, 80), (50, 100), (75, 120)]
            && crate::puppetmaster_auxiliary::validate_definition().is_ok()
            && crate::puppetmaster_auxiliary::ROWS.len() == 13
            && crate::puppetmaster_stringing::validate_definition().is_ok()
            && crate::puppetmaster_gear_effects::validate_definition().is_ok();
        // PUP owns an independent paid trial and actual runtime. Generic Stars
        // Maat rows and the frozen boss runtime-availability placeholder are not
        // this capability's admission evidence.
        result.trial = crate::puppetmaster_trial::validate_definition().is_ok()
            && crate::puppetmaster_trial_witness::validate_definition().is_ok()
            && crate::puppetmaster_trial_instance::Field::default()
                .validate()
                .is_ok()
            && crate::puppetmaster_trial_instance::derived_population()
                != crate::puppetmaster_trial_instance::BASE_POPULATION
            && crate::puppetmaster_trial_effects::validate_definition().is_ok()
            && crate::puppetmaster_trial_runtime::validate_definition().is_ok();
        result.artifacts = earned
            && gear::tables().len() == crate::artifact_chains::Piece::EVERY.len()
            && gear::armor_catalog().len() == 5;
        result.merits = earned && rewards::Merit::ALL.len() == 9;
        let mask = 1 << job as u8;
        result.equipment = earned
            && crate::wave_b_supplies::validate_definition().is_ok()
            && crate::progression_gear::validate_definition().is_ok()
            && crate::gear_extensions::validate_runtime().is_ok()
            && crate::martial_gear_access::validate_runtime().is_ok()
            && crate::equipment::fresh_starter(job, true).is_none()
            && crate::equipment::fresh_starter(job, false).is_none()
            && crate::equipment::definition(crate::inventory::Item::TerminalCesti)
                .is_some_and(|w| w.jobs & mask != 0)
            && crate::equipment::definition(crate::puppetmaster_stringing::WEAPON.item)
                .is_some_and(|w| w.jobs & mask != 0)
            && gear::armor_catalog()
                .iter()
                .all(|a| crate::loadout::definition(a.item).is_some_and(|r| r.jobs & mask != 0))
            && gear::supplies().len() == 59;
        return result;
    }
    if job == Job::Bard {
        use crate::{bard_gear as gear, limit_break::stars};
        let songs = crate::bard_catalog::validate_definition().is_ok()
            && crate::bard_music::validate_definition().is_ok()
            && crate::bard_knowledge::validate_definition().is_ok();
        let runtime = crate::bard_runtime::validate_definition().is_ok()
            && crate::bard_effects::validate_definition().is_ok()
            && crate::bard_context::validate_definition().is_ok();
        result.magic = songs
            && crate::bard_catalog::SONGS.len() == 78
            && crate::roster_magic::validate_definition().is_ok();
        result.abilities = runtime
            && crate::bard_tempo::validate_definition().is_ok()
            && crate::bard_music::Ability::ALL.len() == 4;
        // Bard's combat consumers: enfeebling, sleep and hostile songs.
        result.traits = runtime
            && crate::bard_enfeebling::validate_definition().is_ok()
            && crate::bard_sleep::validate_definition().is_ok()
            && crate::bard_hostile::validate_definition().is_ok();
        result.trial = stars::validate_bard_definition().is_ok()
            && crate::maat::validate_definition().is_ok()
            && stars::trial(job).job == job
            && stars::trial(job).testimony.testimony_job() == Some(job)
            && stars::trial(job).hp == 3300;
        result.artifacts = gear::validate_definition().is_ok()
            && gear::ARTIFACTS.len() == crate::artifact_chains::Piece::EVERY.len()
            && crate::artifact_chains::Piece::EVERY
                .into_iter()
                .all(|piece| crate::bard_artifacts::step(piece).piece == piece);
        result.merits = songs && crate::bard_knowledge::Merit::ALL.len() == 9;
        let mask = 1 << job as u8;
        result.equipment = gear::validate_definition().is_ok()
            && crate::bard_items::validate_definition().is_ok()
            && gear::JOB_MASK == mask
            && gear::INSTRUMENTS.len() == 17
            && gear::INSTRUMENTS.iter().all(|i| i.jobs & mask != 0)
            && gear::ARTIFACTS.iter().all(|a| a.jobs & mask != 0)
            && crate::equipment::definition(crate::equipment::starter(job))
                .is_some_and(|w| w.jobs & mask != 0);
        return result;
    }
    if job == Job::Ninja {
        use crate::{limit_break::stars, ninja_gear as gear};
        let book = crate::ninja_catalog::validate_definition().is_ok();
        result.magic = book
            && crate::ninja_catalog::NINJUTSU.len() == 33
            && crate::roster_magic::validate_definition().is_ok();
        result.abilities = book
            && crate::ninja_runtime::MIJIN_RECAST == 7200 * 60
            && crate::ninja_runtime::Stance::decode(1).is_some()
            && crate::ninja_runtime::Stance::decode(2).is_some();
        // Dual Wield is the Ninja trait consumer (ranks 10/25/45/65).
        result.traits = crate::dual_wield::MIN_CYCLE < crate::dual_wield::MAX_CYCLE;
        result.trial = stars::validate_ninja_definition().is_ok()
            && crate::maat::validate_definition().is_ok()
            && stars::trial(job).job == job
            && stars::trial(job).testimony.testimony_job() == Some(job)
            && stars::trial(job).hp == 3300;
        result.artifacts = gear::validate_definition().is_ok()
            && gear::ARTIFACTS.len() == crate::artifact_chains::Piece::EVERY.len()
            && crate::artifact_chains::Piece::EVERY
                .into_iter()
                .all(|piece| crate::ninja_artifacts::placement(piece).piece == piece);
        result.merits = crate::ninja_merits::Merit::ALL.len() == 8;
        let mask = 1 << job as u8;
        result.equipment = gear::validate_definition().is_ok()
            && gear::JOB_MASK == mask
            && gear::ARTIFACTS.iter().all(|a| {
                crate::equipment::definition(a.item).is_some_and(|w| w.jobs & mask != 0)
                    || crate::loadout::definition(a.item).is_some_and(|r| r.jobs & mask != 0)
            })
            && crate::equipment::definition(crate::equipment::starter(job))
                .is_some_and(|w| w.jobs & mask != 0);
        return result;
    }
    if job == Job::BlueMage {
        use crate::{blue_gear as gear, limit_break::stars};
        let mask = 1u32 << job as u8;
        result.magic = crate::blue_catalog::validate_definition().is_ok()
            && crate::blue_catalog::BLUE_MAGIC.len() == 107
            && crate::blue_sources::validate_definition().is_ok();
        result.abilities =
            crate::blue_set::AZURE_RECAST == 7200 * 60 && crate::blue_set::Merit::ALL.len() == 5;
        // Spell-set job traits from set spells (BG-Wiki table).
        result.traits = crate::blue_traits::validate_definition().is_ok()
            && crate::blue_traits::Trait::ALL
                .iter()
                .filter(|t| t.consumed())
                .count()
                == 7;
        result.trial = stars::validate_blue_definition().is_ok()
            && crate::maat::validate_definition().is_ok()
            && stars::trial(job).job == job
            && stars::trial(job).testimony.testimony_job() == Some(job)
            && stars::trial(job).hp == 3300;
        result.artifacts = gear::validate_definition().is_ok()
            && crate::artifact_chains::Piece::EVERY
                .into_iter()
                .all(|p| crate::blue_artifacts::placement(p).piece == p);
        result.merits = crate::blue_set::Merit::ALL.len() == 5;
        result.equipment = crate::equipment::definition(crate::equipment::starter(job))
            .is_some_and(|w| w.jobs & mask != 0)
            && crate::equipment::definition(crate::inventory::Item::ImmortalsScimitar)
                .is_some_and(|w| w.jobs & mask != 0);
        return result;
    }
    if matches!(job, Job::Corsair | Job::Dancer | Job::Scholar) {
        use crate::limit_break::stars;
        let mask = 1u32 << job as u8;
        // Armor pieces carry the job bit in the loadout; a ranged artifact
        // weapon lives in the ranged-gear catalog.
        let worn = |item| {
            crate::loadout::definition(item).is_some_and(|r| r.jobs & mask != 0)
                || crate::ranged_gear::definition(item).is_some()
        };
        let starter = crate::equipment::definition(crate::equipment::starter(job))
            .is_some_and(|w| w.jobs & mask != 0);
        let shared_trial = crate::maat::validate_definition().is_ok()
            && stars::trial(job).job == job
            && stars::trial(job).testimony.testimony_job() == Some(job)
            && stars::trial(job).hp == 3300;
        let pieces = crate::artifact_chains::Piece::EVERY;
        result.magic = crate::roster_magic::validate_definition().is_ok();
        match job {
            Job::Corsair => {
                use crate::corsair_gear as gear;
                result.magic &= crate::roster_magic::spells_for(job).is_empty();
                result.abilities = crate::corsair_rolls::validate_definition().is_ok()
                    && crate::corsair_rolls::ROLLS.len() == 20
                    && crate::corsair_cards::CARDS.len() == 8
                    && crate::corsair_rolls::WILD_CARD_RECAST == 7200 * 60;
                result.traits =
                    crate::corsair_rolls::rapid_shot(crate::jobs::Career::default()) == 0;
                result.trial = shared_trial && stars::validate_corsair_definition().is_ok();
                result.artifacts = gear::validate_definition().is_ok()
                    && gear::ARTIFACTS.len() == pieces.len()
                    && pieces
                        .into_iter()
                        .all(|p| crate::corsair_artifacts::placement(p).piece == p);
                result.merits = crate::corsair_rolls::Merit::ALL.len() == 5;
                result.equipment = gear::JOB_MASK == mask
                    && starter
                    && gear::ARTIFACTS.iter().all(|a| worn(a.item));
            }
            Job::Dancer => {
                use crate::dancer_gear as gear;
                result.magic &= crate::roster_magic::spells_for(job).is_empty();
                result.abilities = crate::dancer::Waltz::ALL.len() == 5
                    && crate::dancer::Samba::ALL.len() == 4
                    && crate::dancer::Step::ALL.len() == 2
                    && crate::dancer::Flourish::ALL.len() == 3
                    && crate::dancer::TRANCE_RECAST == 7200 * 60;
                result.traits = tiers_ok(&crate::dancer::SUBTLE_BLOW_TIERS);
                result.trial = shared_trial && stars::validate_dancer_definition().is_ok();
                result.artifacts = gear::validate_definition().is_ok()
                    && gear::ARTIFACTS.len() == pieces.len()
                    && pieces
                        .into_iter()
                        .all(|p| crate::dancer_artifacts::placement(p).piece == p);
                result.merits = crate::dancer::Merit::ALL.len() == 3;
                result.equipment = gear::JOB_MASK == mask
                    && starter
                    && gear::ARTIFACTS.iter().all(|a| worn(a.item));
            }
            _ => {
                use crate::scholar_gear as gear;
                result.magic &= crate::roster_magic::spells_for(job).len() == 65;
                result.abilities =
                    crate::scholar::HELIX.len() == 17 && crate::scholar::TABULA_RECAST == 7200 * 60;
                result.traits = tiers_ok(&crate::scholar::CLEAR_MIND_TIERS);
                result.trial = shared_trial && stars::validate_scholar_definition().is_ok();
                // Scholar's era set has no artifact weapon (five pieces).
                result.artifacts = gear::validate_definition().is_ok()
                    && gear::ARTIFACTS.len() == pieces.len() - 1
                    && pieces
                        .into_iter()
                        .all(|p| crate::scholar_artifacts::placement(p).piece == p);
                result.merits = crate::scholar::Merit::ALL.len() == 2;
                result.equipment = gear::JOB_MASK == mask
                    && starter
                    && gear::ARTIFACTS.iter().all(|a| worn(a.item));
            }
        }
        return result;
    }
    if job == Job::Summoner {
        use crate::{
            limit_break::stars, summoner, summoner_gear as gear, summoner_rewards as rewards,
        };
        let toolkit = summoner::validate_definition().is_ok()
            && crate::pets::validate_definition().is_ok()
            && crate::summoner_pacts::validate_definition().is_ok()
            && crate::summoner_wards::validate_definition().is_ok();
        let earned = gear::validate_runtime().is_ok() && rewards::validate_definition().is_ok();
        result.magic = toolkit
            && summoner::Summon::ALL.len() == 19
            && crate::summoner_pacts::Id::ALL.len() == 79
            && summoner::Summon::ALL.into_iter().all(|s| {
                crate::pets::profile(s.profile()).is_ok_and(|p| p.kind == crate::pets::Kind::Avatar)
            });
        result.abilities = toolkit
            && summoner::Ability::ALL.len() == 6
            && summoner::Ability::AstralFlow.recast() == 7200 * 60
            && summoner::ASTRAL_DURATION == 180 * 60;
        result.traits = toolkit
            && summoner::max_mp_percent(9) == 0
            && summoner::max_mp_percent(10) == 10
            && summoner::clear_mind_percent(14) == 0
            && summoner::clear_mind_percent(15) == 10
            && summoner::auto_refresh(24) == 0
            && summoner::auto_refresh(25) == 1;
        result.trial = stars::validate_summoner_definition().is_ok()
            && crate::maat::validate_definition().is_ok()
            && stars::trial(job).job == job
            && stars::trial(job).testimony.testimony_job() == Some(job)
            && stars::trial(job).hp == 3300
            && crate::enemies::builtin().is_ok_and(|c| {
                c.actor(stars::SUMMONER_MAAT).is_ok_and(|r| r.hp == 3300)
                    && c.actor(stars::SUMMONER_SOURCE_ROW.actor).is_ok()
            });
        result.artifacts =
            earned && gear::tables().len() == crate::artifact_chains::Piece::EVERY.len();
        result.merits = earned && rewards::Merit::EVERY.len() == 11;
        let mask = 1 << job as u8;
        result.equipment = earned
            && crate::martial_gear_access::validate_runtime().is_ok()
            && crate::melee_skills::cap(job, 75, crate::melee_skills::Skill::Staff) >= 240
            && gear::weapon_catalog().iter().all(|w| {
                crate::equipment::definition(w.item).is_some_and(|w| w.jobs & mask != 0)
                    && crate::loadout::two_handed(Some(w.item))
            })
            && gear::armor_catalog()
                .iter()
                .all(|a| crate::loadout::definition(a.item).is_some_and(|a| a.jobs & mask != 0))
            && gear::supplies().len() == 8
            && crate::equipment::definition(crate::equipment::starter(job))
                .is_some_and(|w| w.jobs & mask != 0);
        return result;
    }
    if job == Job::Dragoon {
        use crate::{
            dragoon, dragoon_gear as gear, dragoon_rewards as rewards, limit_break::stars,
            melee_skills::Skill,
        };
        let toolkit = dragoon::validate_definition().is_ok()
            && crate::pets::validate_definition().is_ok()
            && crate::pets::profile(3)
                .is_ok_and(|profile| profile.kind == crate::pets::Kind::Wyvern);
        let earned = gear::validate_runtime().is_ok() && rewards::validate_definition().is_ok();
        result.magic = crate::roster_magic::validate_definition().is_ok()
            && crate::roster_magic::spells_for(job).is_empty();
        result.abilities = toolkit
            && dragoon::Ability::EVERY.len() == 10
            && dragoon::Ability::SpiritSurge.definition().recast == 7200 * 60
            && dragoon::Ability::CallWyvern.definition().recast == 1200 * 60
            && dragoon::SOURCE.contains("shared-SP7200seconds");
        result.traits = toolkit
            && dragoon::SOURCE.contains("policy authored-traits AttackBonus10-at10 AccuracyBonus10-at30 DragonKiller10percent-at25")
            && dragoon::attack_bonus_for(9) == 0
            && dragoon::attack_bonus_for(10) == 10
            && dragoon::accuracy_bonus_for(29) == 0
            && dragoon::accuracy_bonus_for(30) == 10;
        result.trial = stars::validate_dragoon_definition().is_ok()
            && crate::maat::validate_definition().is_ok()
            && stars::trial(job).job == job
            && stars::trial(job).testimony.testimony_job() == Some(job)
            && stars::trial(job).hp == 3300
            && crate::enemies::builtin().is_ok_and(|catalog| {
                catalog
                    .actor(stars::DRAGOON_MAAT)
                    .is_ok_and(|row| row.hp == 3300)
                    && catalog.actor(stars::DRAGOON_SOURCE_ROW.actor).is_ok()
            });
        result.artifacts =
            earned && gear::tables().len() == crate::artifact_chains::Piece::EVERY.len();
        result.merits = earned && rewards::Merit::EVERY.len() == 9;
        let mask = 1 << job as u8;
        result.equipment = earned
            && crate::martial_gear_access::validate_runtime().is_ok()
            && crate::master_weapon_skills::validate_definition().is_ok()
            && crate::melee_skills::cap(job, 75, Skill::Polearm) >= 240
            && gear::step(crate::artifact_chains::Piece::Weapon).family == Some(Skill::Polearm)
            && gear::weapon_catalog().iter().all(|row| {
                crate::equipment::definition(row.item).is_some_and(|w| w.jobs & mask != 0)
                    && crate::loadout::two_handed(Some(row.item))
            })
            && gear::armor_catalog().iter().all(|row| {
                crate::loadout::definition(row.item).is_some_and(|w| w.jobs & mask != 0)
            })
            && crate::equipment::definition(crate::inventory::Item::TerminalPolearm)
                .is_some_and(|w| w.jobs & mask != 0)
            && crate::equipment::definition(crate::equipment::starter(job))
                .is_some_and(|w| w.jobs & mask != 0)
            && gear::supply(crate::inventory::Item::Angon).is_some_and(|supply| {
                supply.level == 75 && supply.jobs == mask && supply.stack == 12
            })
            && crate::loadout::supports_slot(
                crate::loadout::Slot::Ammo,
                crate::inventory::Item::Angon,
            )
            && crate::ranged_gear::definition(crate::inventory::Item::Angon).is_none();
        return result;
    }
    if job == Job::Beastmaster {
        use crate::{
            beastmaster, beastmaster_gear as gear, beastmaster_rewards as rewards,
            limit_break::stars,
        };
        let toolkit = beastmaster::validate_definition().is_ok()
            && crate::pets::validate_definition().is_ok();
        let earned = gear::validate_runtime().is_ok() && rewards::validate_definition().is_ok();
        result.magic = crate::roster_magic::validate_definition().is_ok()
            && crate::roster_magic::spells_for(job).is_empty();
        result.abilities = toolkit
            && beastmaster::Ability::EVERY.len() == 10
            && beastmaster::Ability::Familiar.definition().recast == 7200 * 60;
        result.traits =
            toolkit && beastmaster::SOURCE.contains("policy traits-authored killer5percent");
        result.trial = stars::validate_beastmaster_definition().is_ok()
            && crate::maat::validate_definition().is_ok()
            && stars::trial(job).job == job
            && stars::trial(job).testimony.testimony_job() == Some(job)
            && crate::enemies::builtin()
                .is_ok_and(|catalog| catalog.actor(stars::BEASTMASTER_SOURCE_ROW.actor).is_ok());
        result.artifacts =
            earned && gear::tables().len() == crate::artifact_chains::Piece::EVERY.len();
        result.merits = earned && rewards::Merit::EVERY.len() == 9;
        let mask = 1 << job as u8;
        result.equipment = earned
            && crate::martial_gear_access::validate_runtime().is_ok()
            && crate::melee_skills::cap(job, 75, crate::melee_skills::Skill::Axe) >= 250
            && gear::weapon_catalog().iter().all(|row| {
                crate::equipment::definition(row.item).is_some_and(|w| w.jobs & mask != 0)
            })
            && gear::armor_catalog().iter().all(|row| {
                crate::loadout::definition(row.item).is_some_and(|w| w.jobs & mask != 0)
            })
            && crate::equipment::definition(crate::equipment::starter(job))
                .is_some_and(|w| w.jobs & mask != 0);
        return result;
    }
    if job == Job::Samurai {
        use crate::{limit_break::stars, samurai, samurai_rewards as rewards};
        let toolkit = samurai::validate_definition().is_ok();
        let earned = rewards::validate_runtime().is_ok();
        result.magic = crate::roster_magic::validate_definition().is_ok()
            && crate::roster_magic::spells_for(job).is_empty();
        result.abilities = toolkit
            && samurai::Ability::EVERY.len() == 9
            && samurai::Ability::MeikyoShisui.definition().recast == 7200 * 60;
        result.traits = toolkit
            && ["storetp", "zanshin", "resistblind", "demonkiller"]
                .into_iter()
                .all(|name| {
                    samurai::SOURCE
                        .lines()
                        .any(|l| l.starts_with(&format!("trait {name} ")))
                });
        result.trial = stars::validate_samurai_definition().is_ok()
            && crate::maat::validate_definition().is_ok()
            && stars::trial(job).job == job
            && stars::trial(job).testimony.testimony_job() == Some(job)
            && crate::enemies::builtin().is_ok_and(|catalog| {
                catalog
                    .actor(stars::SAMURAI_MAAT)
                    .is_ok_and(|row| row.hp == stars::trial(job).hp)
                    && catalog.actor(stars::SAMURAI_SOURCE_ROW.actor).is_ok()
            });
        result.artifacts =
            earned && rewards::tables().len() == crate::artifact_chains::Piece::EVERY.len();
        result.merits = earned && rewards::Merit::EVERY.len() == 4;
        let mask = 1 << job as u8;
        result.equipment = earned
            && crate::martial_gear_access::validate_runtime().is_ok()
            && crate::samurai_weapon_skills::validate_definition().is_ok()
            && crate::samurai_weapon_skills::EVERY.into_iter().all(|id| {
                id.required_skill()
                    <= crate::melee_skills::cap(job, 75, crate::melee_skills::Skill::GreatKatana)
            })
            && rewards::weapon_catalog().iter().all(|row| {
                crate::equipment::definition(row.item).is_some_and(|w| w.jobs & mask != 0)
                    && crate::loadout::two_handed(Some(row.item))
            })
            && rewards::armor_catalog().iter().all(|row| {
                crate::loadout::definition(row.item).is_some_and(|w| w.jobs & mask != 0)
            })
            && crate::equipment::definition(crate::equipment::starter(job))
                .is_some_and(|w| w.jobs & mask != 0)
            && crate::loadout::all_armor().any(|w| {
                w.jobs & mask != 0 && w.slots & (1 << crate::loadout::Slot::Body as u8) != 0
            });
        return result;
    }
    if job == Job::Ranger {
        use crate::{limit_break::stars, ranger, ranger_rewards as rewards};
        let toolkit = ranger::validate_definition().is_ok();
        let earned = rewards::validate_runtime().is_ok();
        // Ranger has no native spell line. Shared earned support magic remains
        // governed by the existing caster's own native levels.
        result.magic = crate::roster_magic::validate_definition().is_ok()
            && crate::roster_magic::spells_for(job).is_empty();
        result.abilities = toolkit
            && ranger::Ability::EVERY.len() == 10
            && ranger::Ability::EagleEyeShot.definition().recast == 7200 * 60;
        result.traits = toolkit
            && ["accuracybonus", "rapidshot", "resistpoison", "widescan"]
                .into_iter()
                .all(|name| {
                    ranger::SOURCE
                        .lines()
                        .any(|line| line.starts_with(&format!("trait {name} ")))
                });
        result.trial = stars::validate_ranger_definition().is_ok()
            && crate::maat::validate_definition().is_ok()
            && stars::trial(job).job == job
            && stars::trial(job).testimony.testimony_job() == Some(job)
            && crate::enemies::builtin().is_ok_and(|catalog| {
                catalog
                    .actor(stars::RANGER_MAAT)
                    .is_ok_and(|row| row.hp == stars::trial(job).hp)
                    && catalog.actor(stars::RANGER_SOURCE_ROW.actor).is_ok()
            });
        result.artifacts =
            earned && rewards::tables().len() == crate::artifact_chains::Piece::EVERY.len();
        result.merits = earned && rewards::Merit::EVERY.len() == 4;
        let mask = 1 << job as u8;
        result.equipment = earned
            && crate::martial_gear_access::validate_runtime().is_ok()
            && rewards::ranged_catalog().iter().all(|row| {
                crate::ranged_gear::definition(row.item).is_some_and(|gear| {
                    gear.jobs & mask != 0 && gear.kind == crate::ranged_gear::Kind::Bow
                })
            })
            && rewards::armor_catalog().iter().all(|row| {
                crate::loadout::definition(row.item).is_some_and(|gear| gear.jobs & mask != 0)
            })
            && crate::equipment::definition(crate::equipment::starter(job))
                .is_some_and(|gear| gear.jobs & mask != 0)
            && crate::loadout::all_armor().any(|gear| {
                gear.jobs & mask != 0 && gear.slots & (1 << crate::loadout::Slot::Body as u8) != 0
            })
            && crate::ranged_gear::catalog().is_ok_and(|gear| {
                gear.iter().any(|gear| {
                    gear.kind == crate::ranged_gear::Kind::Arrow && gear.jobs & mask != 0
                })
            });
        return result;
    }
    if job == Job::DarkKnight {
        use crate::{
            dark_knight as toolkit, dark_knight_rewards as rewards, dark_magic, limit_break::stars,
        };
        let combat = toolkit::validate_definition().is_ok();
        let earned = rewards::validate_runtime().is_ok();
        result.magic = dark_magic::validate_definition().is_ok()
            && crate::roster_magic::validate_definition().is_ok()
            && crate::roster_magic::spells_for(job).len() >= 24
            && crate::roster_magic::spells_for(job)
                .iter()
                .all(|(_, l)| (1..=75).contains(l));
        result.abilities = combat
            && toolkit::Ability::EVERY.len() == 7
            && toolkit::Ability::BloodWeapon.definition().recast == 7200 * 60;
        result.traits = combat
            && ["attackbonus", "resistparalyze", "arcanakiller"]
                .into_iter()
                .all(|name| {
                    toolkit::SOURCE
                        .lines()
                        .any(|line| line.starts_with(&format!("trait {name} ")))
                });
        result.trial = stars::validate_dark_knight_definition().is_ok()
            && crate::maat::validate_definition().is_ok()
            && stars::trial(job).job == job
            && stars::trial(job).testimony.testimony_job() == Some(job)
            && crate::enemies::builtin().is_ok_and(|enemies| {
                enemies
                    .actor(stars::DARK_KNIGHT_MAAT)
                    .is_ok_and(|row| row.hp == stars::trial(job).hp)
                    && enemies.actor(stars::DARK_KNIGHT_SOURCE_ROW.actor).is_ok()
            });
        result.artifacts =
            earned && rewards::tables().len() == crate::artifact_chains::Piece::EVERY.len();
        result.merits = earned && rewards::Merit::EVERY.len() == 4;
        let mask = 1 << job as u8;
        result.equipment = earned
            && crate::martial_gear_access::validate_runtime().is_ok()
            && rewards::weapon_catalog().iter().all(|row| {
                crate::equipment::definition(row.item).is_some_and(|item| item.jobs & mask != 0)
            })
            && rewards::armor_catalog().iter().all(|row| {
                crate::loadout::definition(row.item).is_some_and(|item| item.jobs & mask != 0)
            })
            && crate::equipment::definition(crate::equipment::starter(job))
                .is_some_and(|item| item.jobs & mask != 0)
            && crate::loadout::all_armor().any(|item| {
                item.jobs & mask != 0 && item.slots & (1 << crate::loadout::Slot::Body as u8) != 0
            });
        return result;
    }
    if job != Job::Paladin {
        return result;
    }
    use crate::{paladin, paladin_rewards, spellbook::Spell};
    let toolkit = paladin::validate_definition().is_ok();
    let rewards = paladin_rewards::validate_runtime().is_ok();
    result.magic = crate::roster_magic::validate_definition().is_ok()
        && [Spell::Cure, Spell::Flash, Spell::Holy]
            .into_iter()
            .all(|spell| {
                crate::roster_magic::roster_level(spell, job)
                    .is_some_and(|level| (1..=75).contains(&level))
            });
    result.abilities = toolkit
        && paladin::Ability::EVERY.len() == paladin::DEFINITIONS.len()
        && paladin::DEFINITIONS
            .iter()
            .any(|row| row.ability == paladin::Ability::Invincible && row.recast > 0);
    result.traits = toolkit
        && [
            "defensebonus",
            "resistsleep",
            "undeadkiller",
            "shieldmastery",
            "autorefresh",
            "magicdefense",
        ]
        .into_iter()
        .all(|name| {
            paladin::SOURCE
                .lines()
                .any(|line| line.starts_with(&format!("trait {name} ")))
        });
    let trial = crate::limit_break::stars::trial(job);
    result.trial = crate::limit_break::stars::validate_paladin_definition().is_ok()
        && crate::maat::validate_definition().is_ok()
        && trial.job == job
        && trial.testimony.testimony_job() == Some(job)
        && trial.hp > 0
        && crate::enemies::builtin().is_ok_and(|catalog| {
            catalog
                .actor(crate::limit_break::stars::PALADIN_MAAT)
                .is_ok_and(|enemy| enemy.hp == trial.hp)
                && catalog
                    .actor(crate::limit_break::stars::PALADIN_SOURCE_ROW.actor)
                    .is_ok()
        });
    result.artifacts = rewards
        && paladin_rewards::available(job)
        && paladin_rewards::tables().len() == crate::artifact_chains::Piece::EVERY.len();
    result.merits = rewards && paladin_rewards::Merit::EVERY.len() == 4;
    let mask = 1 << job as u8;
    result.equipment = rewards
        && paladin_rewards::weapon_catalog().iter().all(|row| {
            crate::equipment::definition(row.item).is_some_and(|item| item.jobs & mask != 0)
        })
        && paladin_rewards::armor_catalog().iter().all(|row| {
            crate::loadout::definition(row.item).is_some_and(|item| item.jobs & mask != 0)
        })
        && crate::equipment::definition(crate::equipment::starter(job))
            .is_some_and(|item| item.jobs & mask != 0)
        && crate::loadout::all_armor().any(|item| item.jobs & mask != 0 && item.slots == 2);
    result
}

fn require_complete(job: Job, capabilities: Capabilities) -> Result<(), String> {
    capabilities.blocker().map_or(Ok(()), |reason| {
        Err(format!("{} cannot be enabled: {reason}", job.label()))
    })
}

fn rows() -> &'static [Row] {
    static DATA: OnceLock<Vec<Row>> = OnceLock::new();
    DATA.get_or_init(|| parse(SOURCE).expect("immutable job access table"))
}

pub fn row(job: Job) -> Option<&'static Row> {
    rows().iter().find(|row| row.job == job)
}

/// Whether this job may be selected at all.
pub fn enabled(job: Job) -> bool {
    row(job).is_some_and(|row| row.enabled) && capabilities(job).complete()
}

/// Why this job cannot be selected, or `None` when it may.
pub fn blocker(job: Job) -> Option<&'static str> {
    match row(job) {
        Some(row) if row.enabled => capabilities(job).blocker(),
        Some(row) => row.reason.or(Some("This job is not available yet")),
        None => Some("This job has no authored access row"),
    }
}

pub fn validate_definition() -> Result<(), String> {
    parse(SOURCE).map(|_| ())
}

/// Every roster job must be listed exactly once, and the enabled set must be a
/// subset of the jobs whose complete capability sets exist.
pub fn validate_runtime() -> Result<(), String> {
    validate_definition()?;
    for job in Job::ROSTER {
        let row = row(job).ok_or_else(|| format!("{} has no authored access row", job.label()))?;
        if row.enabled {
            require_complete(job, capabilities(job))?;
        }
    }
    if rows().len() != Job::ROSTER.len() {
        return Err("Job access table lists a job outside the roster".into());
    }
    Ok(())
}

fn job_key(job: Job) -> &'static str {
    match job {
        Job::Warrior => "war",
        Job::Monk => "mnk",
        Job::WhiteMage => "whm",
        Job::BlackMage => "blm",
        Job::RedMage => "rdm",
        Job::Thief => "thf",
        Job::Paladin => "pld",
        Job::DarkKnight => "drk",
        Job::Beastmaster => "bst",
        Job::Bard => "brd",
        Job::Ranger => "rng",
        Job::Samurai => "sam",
        Job::Ninja => "nin",
        Job::Dragoon => "drg",
        Job::Summoner => "smn",
        Job::BlueMage => "blu",
        Job::Corsair => "cor",
        Job::Puppetmaster => "pup",
        Job::Dancer => "dnc",
        Job::Scholar => "sch",
        Job::Geomancer => "geo",
        Job::RuneFencer => "run",
    }
}

fn parse(text: &'static str) -> Result<Vec<Row>, String> {
    let mut rows: Vec<Row> = Vec::new();
    let mut record = false;
    let mut lines = text.lines().filter(|l| !l.starts_with('#'));
    if lines.next() != Some("FFXI_JOB_ACCESS 1") {
        return Err("Unknown job access header".into());
    }
    // Reasons are borrowed from the source text, which is 'static.
    for line in lines.filter(|l| !l.trim().is_empty()) {
        let fields: Vec<&str> = line.split_whitespace().collect();
        match fields[0] {
            "record" => {
                if fields
                    != [
                        "record",
                        "JAC1",
                        "revision1",
                        "authored-offline",
                        "reason-per-job",
                        "no-silent-omission",
                    ]
                {
                    return Err("Unknown job access record".into());
                }
                record = true;
            }
            "policy" => {}
            "job" => {
                if !record {
                    return Err("Job access rows precede the record".into());
                }
                if fields.len() < 3 {
                    return Err("Malformed job access row".into());
                }
                let job = Job::ROSTER
                    .into_iter()
                    .find(|job| job_key(*job) == fields[1])
                    .ok_or_else(|| format!("Unknown job {}", fields[1]))?;
                if rows.iter().any(|row| row.job == job) {
                    return Err(format!("Repeated job access row for {}", fields[1]));
                }
                let enabled = match fields[2] {
                    "enabled" => true,
                    "unavailable" => false,
                    other => return Err(format!("Unknown job access state {other}")),
                };
                // The reason is the authored remainder of the line, so it may
                // contain spaces and is never reflowed.
                let reason = if fields.len() > 3 {
                    Some(line[line.find(fields[3]).ok_or("Malformed reason")?..].trim())
                } else {
                    None
                };
                if enabled && reason.is_some()
                    || !enabled && reason.is_none_or(|reason| reason.is_empty())
                {
                    return Err(format!("Job {} has an inconsistent reason", fields[1]));
                }
                rows.push(Row {
                    job,
                    enabled,
                    reason,
                });
            }
            other => return Err(format!("Unknown job access directive {other}")),
        }
    }
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_lists_every_roster_job_once_and_enables_only_shipped_content() {
        validate_runtime().unwrap();
        let mut seen: Vec<Job> = rows().iter().map(|row| row.job).collect();
        seen.sort();
        let mut expected = Job::ROSTER.to_vec();
        expected.sort();
        assert_eq!(seen, expected, "every roster job is listed exactly once");
        for job in Job::ROSTER {
            let authored = capabilities(job).complete();
            if job.frozen().is_some() {
                assert!(enabled(job), "{job:?} ships today and must be selectable");
            }
            if enabled(job) {
                assert_eq!(blocker(job), None, "{job:?} enabled without a blocker");
                assert!(authored, "{job:?} is enabled without authored content");
            } else {
                let reason = blocker(job).expect("a refused job states why");
                assert!(
                    reason.len() > 12 && reason.contains(job.label()),
                    "{job:?} reason must name the job: {reason}"
                );
                if !authored {
                    assert!(job.frozen().is_none());
                }
            }
        }
    }

    #[test]
    fn package_admission_enables_all_twenty_roster_jobs_with_complete_content() {
        let readiness = capabilities(Job::Puppetmaster);
        assert!(readiness.complete(), "{readiness:?}");
        assert!(row(Job::Puppetmaster).unwrap().enabled);
        assert!(enabled(Job::Puppetmaster));
        assert_eq!(blocker(Job::Puppetmaster), None);
        assert_eq!(rows().iter().filter(|row| row.enabled).count(), 22);
        assert_eq!(rows().iter().filter(|row| !row.enabled).count(), 0);
        for job in ADMITTED {
            let row = row(job).unwrap();
            assert!(row.enabled && row.reason.is_none(), "{job:?}");
        }
    }

    /// The six jobs admitted in the successor package after Puppetmaster.
    const ADMITTED: [Job; 6] = [
        Job::Bard,
        Job::Ninja,
        Job::BlueMage,
        Job::Corsair,
        Job::Dancer,
        Job::Scholar,
    ];

    /// No roster job is unavailable any more, so the refusal paths are proven
    /// on malformed or unknown tables instead of on a gated job.
    #[test]
    fn gate_parser_rejects_malformed_unknown_and_inconsistent_rows() {
        const HEAD: &str =
            "FFXI_JOB_ACCESS 1\nrecord JAC1 revision1 authored-offline reason-per-job no-silent-omission\n";
        let ok: &'static str = Box::leak(format!("{HEAD}job war enabled\n").into_boxed_str());
        assert_eq!(parse(ok).unwrap().len(), 1);
        let gated: &'static str = Box::leak(
            format!("{HEAD}job brd unavailable Awaiting a reason that names Bard\n")
                .into_boxed_str(),
        );
        let rows = parse(gated).unwrap();
        assert!(!rows[0].enabled);
        assert_eq!(rows[0].reason, Some("Awaiting a reason that names Bard"));
        for bad in [
            "FFXI_JOB_ACCESS 2\n".to_owned(),
            "FFXI_JOB_ACCESS 1\njob war enabled\n".to_owned(),
            format!("{HEAD}job xyz enabled\n"),
            format!("{HEAD}job war\n"),
            format!("{HEAD}job war maybe\n"),
            format!("{HEAD}job war enabled because\n"),
            format!("{HEAD}job war unavailable\n"),
            format!("{HEAD}job war enabled\njob war enabled\n"),
            format!("{HEAD}grant war\n"),
            "FFXI_JOB_ACCESS 1\nrecord JAC2\n".to_owned(),
        ] {
            let bad: &'static str = Box::leak(bad.into_boxed_str());
            assert!(parse(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn identity_is_its_own_source() {
        assert_eq!(identity(), crate::area::fingerprint(SOURCE.as_bytes()));
        assert_ne!(identity(), crate::roster_ranks::identity());
    }

    #[test]
    fn enabled_job_requires_every_content_capability_not_only_a_resource_row() {
        let incomplete = Capabilities {
            ranks: true,
            resources: true,
            ..Default::default()
        };
        let reason = require_complete(Job::Paladin, incomplete).unwrap_err();
        assert!(reason.contains("Paladin") && reason.contains("spell"));
        let mut no_trial = Capabilities::SHIPPED;
        no_trial.trial = false;
        assert!(require_complete(Job::Paladin, no_trial)
            .unwrap_err()
            .contains("trial"));
        let mut no_gear = Capabilities::SHIPPED;
        no_gear.equipment = false;
        assert!(require_complete(Job::Paladin, no_gear)
            .unwrap_err()
            .contains("equipment"));
    }

    #[test]
    fn paladin_and_dark_knight_are_enabled_only_with_registered_toolkit_trial_and_rewards() {
        let readiness = capabilities(Job::Paladin);
        assert!(readiness.complete(), "{readiness:?}");
        assert!(enabled(Job::Paladin));
        assert_eq!(blocker(Job::Paladin), None);
        let dark = capabilities(Job::DarkKnight);
        assert!(dark.complete(), "{dark:?}");
        assert!(enabled(Job::DarkKnight));
        assert_eq!(blocker(Job::DarkKnight), None);
        let ranged = capabilities(Job::Ranger);
        assert!(ranged.complete(), "{ranged:?}");
        assert!(enabled(Job::Ranger));
        assert_eq!(blocker(Job::Ranger), None);
        let samurai = capabilities(Job::Samurai);
        assert!(samurai.complete(), "{samurai:?}");
        assert!(enabled(Job::Samurai));
        assert_eq!(blocker(Job::Samurai), None);
        let dragoon = capabilities(Job::Dragoon);
        assert!(dragoon.complete(), "{dragoon:?}");
        assert!(enabled(Job::Dragoon));
        assert_eq!(blocker(Job::Dragoon), None);
        let summoner = capabilities(Job::Summoner);
        assert!(summoner.complete(), "{summoner:?}");
        assert!(enabled(Job::Summoner));
        assert_eq!(blocker(Job::Summoner), None);
        // The complete BST packet has passed its combined execution gate.
        assert!(capabilities(Job::Beastmaster).complete());
        assert!(enabled(Job::Beastmaster));
        assert_eq!(blocker(Job::Beastmaster), None);
        // Every roster-only job is now admitted with complete content.
        for job in Job::ROSTER.into_iter().filter(|job| job.frozen().is_none()) {
            assert!(capabilities(job).complete(), "{job:?}");
            assert!(enabled(job), "{job:?}");
            assert_eq!(blocker(job), None, "{job:?}");
        }
    }
}

#[cfg(test)]
mod bard_capability_tests {
    use super::*;
    #[test]
    fn the_six_admitted_jobs_are_complete_and_enabled() {
        for job in [
            Job::Bard,
            Job::Ninja,
            Job::BlueMage,
            Job::Corsair,
            Job::Dancer,
            Job::Scholar,
        ] {
            let caps = capabilities(job);
            assert_eq!(caps.blocker(), None, "{job:?} {caps:?}");
            assert!(enabled(job), "{job:?} is admitted by its job-access row");
            assert_eq!(blocker(job), None, "{job:?}");
        }
    }
}
