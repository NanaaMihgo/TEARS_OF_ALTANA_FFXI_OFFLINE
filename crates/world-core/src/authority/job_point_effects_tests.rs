use super::re794_tests::send;
use super::re801_tests::expansion_99;
use super::*;
use crate::{gear_mods::Mod, job_points as jp, jobs::Job};

fn raised(job: Job, key: &str, ranks: u8) -> Authority {
    let mut h = expansion_99(job, 99);
    let i = jp::index_of(job, key).unwrap();
    let ledger = &mut h.state.merits.job_points;
    for _ in 0..ranks {
        while ledger.raise(job, i).is_err() {
            ledger.add_capacity(job, 30_000);
        }
    }
    h
}

#[test]
fn a_type_counts_while_its_ability_is_up() {
    let mut h = raised(Job::Warrior, "berserk_effect", 3);
    let before = h.state.gear(Mod::Attack);
    let berserk = crate::job_abilities::Ability::Berserk;
    assert!(h.state.tactical.abilities.begin(0, berserk, true));
    assert_eq!(h.state.gear(Mod::Attack), before + 6);
    let h = raised(Job::Dancer, "waltz_potency", 4);
    assert_eq!(h.state.gear(Mod::WaltzPotency), 8);
    let h = raised(Job::Paladin, "shield_bash_effect", 2);
    assert_eq!(h.state.gear(Mod::ShieldBash), 20);
}

#[test]
fn a_type_without_a_rule_takes_no_points() {
    for c in &jp::catalog().categories {
        let wired = c.key.as_deref().is_some_and(|k| jp::WIRED.contains(&k));
        let mut keys = crate::key_items::KeyItems::default();
        keys.grant(crate::key_items::KeyItem::JobBreaker);
        let blocker = jp::raise_blocker(Default::default(), keys, c.job, usize::from(c.index));
        assert_eq!(
            blocker == Some("No effect in this version"),
            !wired,
            "{:?}",
            c.key
        );
    }
    for key in jp::WIRED {
        assert!(
            jp::catalog()
                .categories
                .iter()
                .any(|c| c.key.as_deref() == Some(key)),
            "{key}"
        );
    }
}

#[test]
fn the_special_abilitys_gift_shortens_its_wait_once() {
    let full = crate::dancer::TRANCE_RECAST;
    let mut wait = full;
    let mut ticks = 0;
    while wait > 0 {
        crate::ability_wait::rest(&mut wait, full, 900 * 60);
        wait -= 1;
        ticks += 1;
    }
    assert!((full - 900 * 60..=full - 900 * 60 + 1).contains(&ticks));
}

/// Points an older save put into a type without a rule go back to the stock,
/// and such a type takes points again once the others are full.
#[test]
fn an_idle_types_points_can_be_taken_back() {
    let job = Job::Warrior;
    let idle = (0..jp::PER_JOB).find(|i| jp::idle(job, *i)).unwrap();
    let key = jp::category(job, idle).key.clone().unwrap();
    let mut h = raised(job, &key, 3);
    h.state.merits.retail.activate();
    h.state
        .key_items
        .grant(crate::key_items::KeyItem::JobBreaker);
    let ledger = h.state.merits.job_points;
    assert_eq!(ledger.spent(job), 6, "they still count for the gifts");
    let points = ledger.points(job);
    let back = |index: usize| {
        Command::JobPoint(jp::Intent::TakeBack {
            job,
            index: index as u8,
        })
    };
    for left in [2, 1, 0] {
        assert!(send(&mut h, back(idle)));
        assert_eq!(h.state.merits.job_points.rank(job, idle), left);
    }
    assert_eq!(h.state.merits.job_points.points(job), points + 6);
    assert!(!send(&mut h, back(idle)), "nothing is left");
    let wired = (0..jp::PER_JOB).filter(|i| !jp::idle(job, *i));
    let mut full = h.state.merits.job_points;
    for i in wired.clone() {
        while full.next_cost(job, i).is_some() {
            full.add_capacity(job, 30_000);
            let _ = full.raise(job, i);
        }
        assert_eq!(full.take_back_value(job, i), None);
    }
    full.add_capacity(job, 30_000);
    h.state.merits.job_points = full;
    assert_eq!(h.state.job_point_blocker(job, idle), None);
    let rode = back(idle);
    let bytes = Request {
        sequence: 1,
        command: rode,
    }
    .encode()
    .unwrap();
    assert_eq!(Request::decode(&bytes).unwrap().command, rode);
}

/// Every job keeps at least one type with a rule, so its menu is usable.
#[test]
fn every_job_has_types_with_a_rule() {
    for job in Job::ALL {
        assert!((0..jp::PER_JOB).any(|i| !jp::idle(job, i)), "{job:?}");
    }
}
