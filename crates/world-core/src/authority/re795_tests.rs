//! re795: Geomancer and Rune Fencer at the home job station: since re816
//! and re817 their retail quests unlock them, the station changes to a job
//! the career holds, and the support-job gate.

use super::*;
use crate::jobs::Job;

fn send(h: &mut Authority, command: Command) -> bool {
    h.request(Request {
        sequence: h.next_sequence(),
        command,
    })
    .unwrap()
}

/// The Bard fixture at `level`, standing at the San d'Oria home job station.
fn at_station(level: u8) -> Authority {
    let mut h = bard_actions::tests::fixture(level, false);
    h.relocate_within_area(crate::campaign::INITIAL_HOME.into(), 0.)
        .unwrap();
    assert_eq!(h.state.job_choice_blocker(Job::RedMage), None);
    h
}

#[test]
fn the_job_station_leaves_geomancer_and_rune_fencer_to_their_quests() {
    // re816/re817: both jobs are their retail quests' (Children of the Rune,
    // Dances with Luopans); the station refuses them, and nothing changes.
    for level in [20, 40] {
        let mut h = at_station(level);
        let before = h.checkpoint();
        assert_eq!(
            h.state.job_choice_blocker(Job::Geomancer),
            Some(crate::expansion_jobs::GEOMANCER_QUEST)
        );
        assert_eq!(
            h.state.job_choice_blocker(Job::RuneFencer),
            Some(crate::expansion_jobs::RUNE_FENCER_QUEST)
        );
        for job in Job::EXPANSION {
            assert!(!send(&mut h, Command::SelectJob(job)));
        }
        assert_eq!(h.checkpoint(), before);
    }
    // A career that holds Geomancer (its quest, or the station before
    // re817) changes to it at the station, at level 1.
    let mut h = at_station(40);
    let mut career = h.state.career;
    assert!(career.unlock_expansion_job(Job::Geomancer));
    h.state.career = career;
    assert_eq!(h.state.job_choice_blocker(Job::Geomancer), None);
    assert!(send(&mut h, Command::SelectJob(Job::Geomancer)));
    let career = h.state.career;
    assert_eq!(career.main(), Some(Job::Geomancer));
    assert!(career.job_unlocked(Job::Geomancer));
    assert!(!career.job_unlocked(Job::RuneFencer));
    assert!(career.expansion_used());
    let rules = crate::job_content::rules_for(career).unwrap();
    assert_eq!(career.progress(Job::Geomancer, rules).unwrap().level, 1);
    assert_eq!(career.progress(Job::Bard, rules).unwrap().level, 40);
    // Resources follow the new job without healing past its caps.
    let caps = h.state.resource_caps();
    assert!(h.state.health.hp <= caps.hp && caps.hp > 0 && caps.mp > 0);
    // To Red Mage and to Geomancer again: no second unlock is needed.
    assert!(send(&mut h, Command::SelectJob(Job::RedMage)));
    assert_eq!(h.state.job_choice_blocker(Job::Geomancer), None);
    assert!(send(&mut h, Command::SelectJob(Job::Geomancer)));
    // Rune Fencer is still locked as a support job.
    assert!(send(&mut h, Command::SelectJob(Job::RedMage)));
    assert!(h
        .state
        .support_selection_blocker(Some(Job::RuneFencer))
        .is_some());
    assert!(!send(
        &mut h,
        Command::SelectSupportJob(Some(Job::RuneFencer))
    ));
    assert!(!h.state.career.job_unlocked(Job::RuneFencer));
    let mut career = h.state.career;
    assert!(career.unlock_expansion_job(Job::RuneFencer));
    h.state.career = career;
    assert_eq!(h.state.job_choice_blocker(Job::RuneFencer), None);
    assert!(send(&mut h, Command::SelectJob(Job::RuneFencer)));
    assert!(h.state.career.job_unlocked(Job::RuneFencer));
    assert_eq!(
        h.state.job_choice_blocker(Job::Geomancer),
        None,
        "Geomancer stays unlocked"
    );
}
