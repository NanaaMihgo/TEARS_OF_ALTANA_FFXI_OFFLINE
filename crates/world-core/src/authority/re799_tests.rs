//! re799: job points in the authority — capacity points from a won fight at
//! main level 99 with the Job Breaker, the Nomad Moogle's Job Breaker, the
//! job point menu's raise and the gifts' effects.

use super::re794_tests::{camp_at, send, win};
use super::*;
use crate::job_points::{self as jp, modifier, Intent};
use crate::jobs::Job;
use crate::key_items::KeyItem;

fn last_line(host: &Authority) -> String {
    // re846: a title earned follows the line it is earned by.
    host.state
        .battle
        .entries()
        .iter()
        .rev()
        .filter(|e| !e.kind.is_award())
        .map(|e| e.kind.line())
        .next()
        .unwrap_or_default()
}

#[test]
fn a_level_ninety_nine_fight_pays_capacity_points_with_the_job_breaker() {
    let mut host = camp_at(Job::Warrior, 99, 99, true);
    // No Job Breaker: nothing.
    assert_eq!(job_point_actions::award_at(host.state.as_mut(), 99), 0);
    host.state.key_items.grant(KeyItem::JobBreaker);
    // A creature below 99 pays nothing; one at 99 the curve's 89, one at
    // 100 its 93.
    assert_eq!(job_point_actions::award_at(host.state.as_mut(), 98), 0);
    assert_eq!(job_point_actions::award_at(host.state.as_mut(), 99), 89);
    assert_eq!(last_line(&host), "You gain 89 capacity points.");
    assert_eq!(job_point_actions::award_at(host.state.as_mut(), 100), 93);
    let l = host.state.merits.job_points;
    assert_eq!((l.capacity(Job::Warrior), l.points(Job::Warrior)), (182, 0));
    // The 30,000th capacity point is a job point.
    host.state
        .merits
        .job_points
        .add_capacity(Job::Warrior, 30_000 - 182 - 50);
    assert_eq!(job_point_actions::award_at(host.state.as_mut(), 99), 89);
    assert_eq!(
        last_line(&host),
        "You gain 89 capacity points. You earn a job point! (Total: 1)"
    );
    let l = host.state.merits.job_points;
    assert_eq!((l.capacity(Job::Warrior), l.points(Job::Warrior)), (39, 1));
    // The fixture's own creature is level 2: its victory pays none.
    win(&mut host);
    assert_eq!(host.state.merits.job_points, l);
    // Below main 99, or without retail merits, nothing is paid.
    let mut low = camp_at(Job::Warrior, 99, 98, true);
    low.state.key_items.grant(KeyItem::JobBreaker);
    assert_eq!(job_point_actions::award_at(low.state.as_mut(), 99), 0);
    let mut authored = camp_at(Job::Warrior, 99, 99, false);
    authored.state.key_items.grant(KeyItem::JobBreaker);
    assert_eq!(job_point_actions::award_at(authored.state.as_mut(), 99), 0);
}

#[test]
fn the_nomad_moogle_gives_the_job_breaker_at_ninety_nine() {
    use crate::limit_break::beyond;
    let career = camp_at(Job::Warrior, 99, 99, true).state.career;
    let mut keys = crate::key_items::KeyItems::default();
    let mut merits = crate::retail_merits::Ledger::default();
    assert!(!beyond::job_breaker_due(career, keys, merits), "authored");
    merits.activate();
    assert!(beyond::job_breaker_due(career, keys, merits));
    assert_eq!(
        beyond::offer(career, keys, merits),
        Some(beyond::JOB_BREAKER)
    );
    let bag = crate::inventory::Bag::default();
    assert!(beyond::pages_merits(career, bag, keys, merits)[0].contains("Job Breaker"));
    assert!(beyond::give_job_breaker(career, &mut keys, merits));
    assert!(keys.has(KeyItem::JobBreaker));
    assert!(!beyond::give_job_breaker(career, &mut keys, merits));
    assert_eq!(beyond::offer(career, keys, merits), None);
    // At 98 under the limit of 99 it is not due yet.
    let low = camp_at(Job::Warrior, 99, 98, true).state.career;
    assert!(!beyond::job_breaker_due(
        low,
        crate::key_items::KeyItems::default(),
        merits
    ));
    // Under a limit below 99 the Moogle still offers its limit break.
    let mid = camp_at(Job::Warrior, 95, 95, true).state.career;
    assert_eq!(
        beyond::offer(mid, crate::key_items::KeyItems::default(), merits),
        Some(13)
    );
}

#[test]
fn raising_job_points_needs_the_job_breaker_and_gifts_apply_at_ninety_nine() {
    let mut host = camp_at(Job::Warrior, 99, 99, true);
    host.state
        .merits
        .job_points
        .add_capacity(Job::Warrior, 30_000 * 10);
    let raise = |index| {
        Command::JobPoint(Intent::Raise {
            job: Job::Warrior,
            index,
        })
    };
    assert_eq!(
        host.state.job_point_blocker(Job::Warrior, 1),
        Some("Job points need the Job Breaker (the Nomad Moogle, Ru'Lude Gardens)")
    );
    assert!(!send(&mut host, raise(1)));
    host.state.key_items.grant(KeyItem::JobBreaker);
    let before = crate::physical::player(&host.state);
    // Berserk Effect to rank 2 (1 + 2), then Brazen Rush to 2 (1 + 2):
    // 6 spent unlocks the 5-point gifts (DEF +10, Capacity Point Bonus 5%).
    for index in [1, 1, 2, 2] {
        assert!(send(&mut host, raise(index)));
    }
    assert_eq!(
        last_line(&host),
        "Your Brazen Rush Effect modification has risen to level 2."
    );
    let l = host.state.merits.job_points;
    assert_eq!((l.spent(Job::Warrior), l.points(Job::Warrior)), (6, 4));
    assert_eq!(l.unlocked(Job::Warrior), 2);
    let after = crate::physical::player(&host.state);
    assert_eq!(after.defense, before.defense + 10);
    assert_eq!(after.attack, before.attack);
    assert_eq!(l.gift(modifier::CAPACITY_BONUS, host.state.career), 5);
    // The bonus raises a fight's capacity points: 89 at 99 becomes 93.
    assert_eq!(job_point_actions::award_at(host.state.as_mut(), 99), 93);
    // 10 spent: the Attack Bonus gift (+10).
    assert!(send(&mut host, raise(3)));
    assert!(send(&mut host, raise(3)));
    assert!(send(&mut host, raise(4)));
    assert_eq!(host.state.merits.job_points.spent(Job::Warrior), 10);
    let attack = crate::physical::player(&host.state).attack;
    assert!(attack > after.attack, "{attack} > {}", after.attack);
    // Nothing left to spend; another job's types take its own points.
    assert!(!send(&mut host, raise(5)));
    assert!(!send(
        &mut host,
        Command::JobPoint(Intent::Raise {
            job: Job::Monk,
            index: 0
        })
    ));
    // The gifts and type values count only for the main job at 99.
    let low = camp_at(Job::Warrior, 99, 98, true);
    let mut ledger = host.state.merits.job_points;
    assert_eq!(ledger.gift(modifier::DEFENSE, low.state.career), 0);
    assert_eq!(ledger.gift(modifier::DEFENSE, host.state.career), 10);
    ledger.add_capacity(Job::Monk, 30_000);
    ledger.raise(Job::Monk, 0).unwrap();
    assert_eq!(ledger.value(Job::Monk, 0, host.state.career), 0);
    assert_eq!(ledger.value(Job::Warrior, 1, host.state.career), 2 * 4);
    assert_eq!(ledger.value_of("berserk_effect", host.state.career), 8);
}

#[test]
fn the_job_point_intent_rides_request_page_one() {
    for intent in [
        Intent::Raise {
            job: Job::Warrior,
            index: 0,
        },
        Intent::Raise {
            job: Job::RuneFencer,
            index: 9,
        },
    ] {
        let bytes = Request {
            sequence: 4,
            command: Command::JobPoint(intent),
        }
        .encode()
        .unwrap();
        assert_eq!((bytes[9], bytes[10]), (1, 1));
        assert_eq!(
            Request::decode(&bytes).unwrap().command,
            Command::JobPoint(intent)
        );
    }
    let mut bad = Request {
        sequence: 1,
        command: Command::JobPoint(Intent::Raise {
            job: Job::Warrior,
            index: 0,
        }),
    }
    .encode()
    .unwrap();
    bad[22] = jp::PER_JOB as u8;
    assert!(Request::decode(&bad).is_err());
    bad[22] = 0;
    bad[23] = 1;
    assert!(Request::decode(&bad).is_err());
}
