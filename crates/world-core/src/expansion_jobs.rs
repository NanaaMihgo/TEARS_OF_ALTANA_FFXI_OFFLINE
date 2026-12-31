//! re795: Geomancer and Rune Fencer, the first slice of post-75 phase 3.
//!
//! What this slice gives the two jobs:
//! - the roster ids 21 and 22 ([`Job::EXPANSION`]), with their EXP and
//!   unlock in the XJ2 sidecar (`jobs::Career::encode_expansion`), so neither
//!   the frozen career record nor XJ1 widens;
//! - skill and attribute grades (`roster-ranks.txt`), HP/MP rows
//!   (`roster-jobs.txt`) and the 76-99 HP/MP grades (`growth-99.tsv`), all
//!   from LandSandBoat's data tables;
//! - their LandSandBoat traits, in the book of every job
//!   ([`crate::trait_book`]);
//! - an authored unlock at the home job station ([`unlock_blocker`]), standing
//!   in for retail's Adoulin quests ("Dances with Luopans", "Children of the
//!   Rune") until phase 7 brought Adoulin (re816: Children of the Rune;
//!   re817: Dances with Luopans; the station now unlocks neither).
//!
//! Not yet: the luopan, Indi-/Geo- spells, runes, Ward/Effusion, Lunge, the
//! two jobs' abilities and their Armor 2 gear (later phase 3 tasks).
use crate::jobs::{Career, Job};

/// re795: why the home job station cannot grant `job` now, or `None`. The
/// authored stand-in for the Adoulin unlock quests: any job of the career at
/// level 30 or more (the level retail's two quests ask of a job) and the job
/// not yet held.
pub fn unlock_blocker(career: Career, job: Job) -> Option<&'static str> {
    if job.expansion().is_none() {
        return Some("Only Geomancer and Rune Fencer are unlocked here");
    }
    if career.job_unlocked(job) {
        return Some("This job is already unlocked");
    }
    // re816: retail's Children of the Rune (Octavien, Eastern Adoulin) now
    // works, so it is the Rune Fencer's only unlock; re817: so does Dances
    // with Luopans (Sylvie, Western Adoulin; the Petrified Log is a field
    // drop), the Geomancer's only unlock.
    if job == Job::RuneFencer {
        return Some(RUNE_FENCER_QUEST);
    }
    if job == Job::Geomancer {
        return Some(GEOMANCER_QUEST);
    }
    if career.main().is_none() {
        return Some("Choose a main job first");
    }
    let highest = crate::job_content::rules_for(career)
        .ok()
        .and_then(|rules| {
            Job::ROSTER
                .into_iter()
                .filter_map(|j| career.progress(j, rules).ok().map(|p| p.level))
                .max()
        })
        .unwrap_or(0);
    (highest < UNLOCK_LEVEL).then_some("Reach level 30 on any job first")
}

/// re817: what the job station says of the Geomancer.
pub const GEOMANCER_QUEST: &str =
    "Geomancer is learned through Dances with Luopans (Sylvie, Western Adoulin)";

/// re816: what the job station says of the Rune Fencer.
pub const RUNE_FENCER_QUEST: &str =
    "Rune Fencer is learned through Children of the Rune (Octavien, Eastern Adoulin)";

/// The job level the unlock asks for (retail's Adoulin quests ask 30).
pub const UNLOCK_LEVEL: u8 = 30;
