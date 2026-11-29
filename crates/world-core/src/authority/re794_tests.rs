//! re794: retail merits in the authority — the authored pool's refund, the
//! projection onto the job books, the merit menu's commands, limit points
//! from a won fight, limit mode, the Nomad Moogle's costs and the merit
//! weapon-skill gate.

use super::*;
use crate::jobs::Job;
use crate::retail_merits::{self as rm, Intent};

pub(super) fn send(h: &mut Authority, command: Command) -> bool {
    h.request(Request {
        sequence: h.next_sequence(),
        command,
    })
    .unwrap()
}

fn merit(key: &str) -> u16 {
    rm::index(key).unwrap() as u16
}

/// The field fixture's defined enemy.
pub(super) const ENEMY: u32 = 0x01064007;

/// A hostile-fixture authority (Stars complete, limit 75) whose main `job`
/// is at `level` under a limit of `cap`; retail merits on when `retail`.
pub(super) fn camp_at(job: Job, cap: u8, level: u8, retail: bool) -> Authority {
    let base = bard_actions::tests::hostile_fixture(75, true, false, true);
    let mut cp = base.checkpoint();
    let mut career = cp.career;
    let context = crate::jobs::ChangeContext {
        alive: true,
        at_job_change_location: true,
        ..Default::default()
    };
    if career.main() != Some(job) {
        assert!(career
            .change_main(job, context, crate::job_content::rules_for(career).unwrap())
            .unwrap());
    }
    // Start the job from level 1 (the fixture's prior Warrior holds EXP).
    let rules = crate::job_content::rules_for(career).unwrap();
    career.lose_experience(u32::MAX, rules).unwrap();
    for q in crate::limit_break::beyond::QUESTS
        .iter()
        .filter(|q| q.to <= cap)
    {
        career.unlock_beyond(q.to).unwrap();
    }
    let rules = crate::job_content::rules_for(career).unwrap();
    let xp = crate::campaign::progression_99()
        .unwrap()
        .threshold(level)
        .unwrap();
    career.award(xp, rules).unwrap();
    cp.career = career;
    let caps = crate::resources::caps(career);
    cp.health.hp = caps.hp;
    cp.magic.mana = caps.mp;
    let mut host = bard_actions::tests::hostile_fixture(75, true, false, true);
    host.state.retail_merits_available = retail;
    host.restore(cp).unwrap();
    host
}

/// Win the fixture's fight.
pub(super) fn win(host: &mut Authority) {
    assert!(send(host, Command::SelectTarget(Some(ENEMY))));
    assert!(send(host, Command::Engage));
    host.state.practice.as_mut().unwrap().enemy_hp = 1;
    for _ in 0..1200 {
        if host.state.practice.is_some_and(|r| !r.active()) {
            break;
        }
        host.advance(1. / 60.).unwrap();
    }
    assert_eq!(
        host.state.practice.unwrap().outcome,
        crate::practice::Outcome::Won
    );
}

#[test]
fn an_authored_pool_is_refunded_into_retail_merits_on_restore() {
    // An authored character: 7 earned, Warrior's Charge (1), STR (1) and the
    // Enhancing Group-1 row (1) spent, 4 points held and 6,000 partial EXP.
    let mut authored = camp_at(Job::Warrior, 75, 75, false);
    let mut cp = authored.checkpoint();
    let mut book = crate::merits::Book::default();
    book.earn(crate::merits::POINTS_PER_EXCESS * 7 + 6_000);
    assert!(book
        .spend(cp.career, crate::merits::Group2::WarriorsCharge)
        .unwrap());
    let mut general = crate::merits::GeneralBook::default();
    assert!(general.spend_strength(&mut book).unwrap());
    let mut group1 = crate::merits::Group1Book::default();
    assert!(group1.spend_enhancing(&mut book).unwrap());
    assert_eq!((book.points(), book.partial()), (4, 6_000));
    cp.merits = book;
    cp.general_merits = general;
    cp.group1_merits = group1;
    authored.restore(cp.clone()).unwrap();
    assert!(!authored.state.merits.retail.active());
    // The same checkpoint restored by a retail host: 7 points back, the
    // partial EXP kept as limit points, every authored book cleared.
    let mut host = camp_at(Job::Warrior, 75, 75, true);
    host.restore(cp).unwrap();
    let r = host.state.merits.retail;
    assert!(r.active());
    assert_eq!((r.points(), r.limit(), r.owed()), (7, 6_000, 0));
    assert_eq!(host.state.general_merits, Default::default());
    assert_eq!(host.state.group1_merits, Default::default());
    assert!(!host
        .state
        .merits
        .allocated(crate::merits::Group2::WarriorsCharge));
    assert_eq!(host.state.merits.points(), 0);
    // Restoring a retail checkpoint again changes nothing.
    let again = host.checkpoint();
    host.restore(again.clone()).unwrap();
    assert_eq!(host.checkpoint(), again);
    // The authored commands are retired.
    assert!(!send(&mut host, Command::SpendGeneralStrengthMerit));
    assert!(!send(
        &mut host,
        Command::SpendMerit(crate::merits::Group2::Tomahawk)
    ));
}

#[test]
fn a_refund_beyond_the_stock_is_owed_and_flows_in_as_points_are_spent() {
    let mut host = camp_at(Job::Paladin, 75, 75, false);
    let mut cp = host.checkpoint();
    let mut book = crate::merits::Book::default();
    book.earn(crate::merits::POINTS_PER_EXCESS * 30);
    let mut pld = crate::paladin_rewards::Book::default();
    for _ in 0..5 {
        pld.spend(cp.career, &mut book, crate::paladin_rewards::Merit::Fealty)
            .unwrap();
    }
    book.earn(crate::merits::POINTS_PER_EXCESS * 5);
    assert_eq!(book.points(), 30);
    cp.merits = book;
    cp.paladin_rewards = pld;
    host.state.retail_merits_available = true;
    host.restore(cp).unwrap();
    let r = host.state.merits.retail;
    assert_eq!((r.points(), r.owed()), (30, 5));
    // The Fealty ranks were refunded, not kept.
    assert_eq!(
        host.state
            .paladin_rewards
            .rank(crate::paladin_rewards::Merit::Fealty),
        0
    );
    // Raising Fealty (3 points) lets three owed points in.
    assert!(send(
        &mut host,
        Command::RetailMerit(Intent::Raise(merit("fealty")))
    ));
    let r = host.state.merits.retail;
    assert_eq!((r.points(), r.owed(), r.rank_of("fealty")), (30, 2, 1));
    // The projection: the Paladin book mirrors the retail rank.
    assert_eq!(
        host.state
            .paladin_rewards
            .rank(crate::paladin_rewards::Merit::Fealty),
        1
    );
    assert_eq!(host.state.paladin_rewards.merits().fealty, 1);
}

#[test]
fn raising_merits_applies_their_stats_and_lowering_returns_nothing() {
    let mut host = camp_at(Job::Warrior, 75, 75, true);
    let base_str = host
        .state
        .player_attributes()
        .get(crate::attributes::Attribute::Strength);
    let base_hp = host.state.resource_caps().hp;
    host.state.merits.retail.grant_points(30);
    assert!(send(
        &mut host,
        Command::RetailMerit(Intent::Raise(merit("str")))
    ));
    assert!(send(
        &mut host,
        Command::RetailMerit(Intent::Raise(merit("max_hp")))
    ));
    assert!(send(
        &mut host,
        Command::RetailMerit(Intent::Raise(merit("max_hp")))
    ));
    assert_eq!(host.state.merits.retail.points(), 30 - 3 - 1 - 2);
    assert_eq!(
        host.state
            .player_attributes()
            .get(crate::attributes::Attribute::Strength),
        base_str + 1
    );
    assert_eq!(host.state.resource_caps().hp, base_hp + 20);
    assert!(send(
        &mut host,
        Command::RetailMerit(Intent::Lower(merit("max_hp")))
    ));
    assert_eq!(host.state.resource_caps().hp, base_hp + 10);
    assert_eq!(host.state.merits.retail.points(), 24);
    // Warrior's Charge: its first upgrade opens the engine's own row.
    assert!(!crate::merits::allocated(
        host.state.career,
        host.state.merits,
        crate::merits::Group2::WarriorsCharge
    ));
    assert!(send(
        &mut host,
        Command::RetailMerit(Intent::Raise(merit("warriors_charge")))
    ));
    assert!(crate::merits::allocated(
        host.state.career,
        host.state.merits,
        crate::merits::Group2::WarriorsCharge
    ));
    // A category holds at most its maximum; an unaffordable raise is refused.
    host.state.merits.retail = {
        let mut l = rm::Ledger::default();
        l.activate();
        l
    };
    assert!(!send(
        &mut host,
        Command::RetailMerit(Intent::Raise(merit("str")))
    ));
}

#[test]
fn a_banked_limit_or_limit_mode_turns_exp_into_limit_points_and_limit_mode_needs_the_limit_breaker()
{
    // At 75 under the limit of 75 the EXP is already the most it holds (75
    // is the curve's last row and keeps its threshold).
    let mut host = camp_at(Job::Warrior, 75, 75, true);
    let rules = crate::job_content::rules_for(host.state.career).unwrap();
    let total = |h: &Authority| {
        h.state
            .career
            .progress(
                Job::Warrior,
                crate::job_content::rules_for(h.state.career).unwrap(),
            )
            .unwrap()
            .total_xp
    };
    let before = total(&host);
    win(&mut host);
    assert_eq!(total(&host), before, "a banked limit takes no EXP");
    // The award itself (the victory path's EXP after the Settings rate).
    assert!(rm::earns_limit(
        host.state.career,
        rules,
        host.state.merits.retail
    ));
    let limit = host.state.merits.retail.limit();
    assert_eq!(
        retail_merit_actions::award(host.state.as_mut(), 12_000, rules),
        Some((12_000, 1))
    );
    let r = host.state.merits.retail;
    assert_eq!(
        (u32::from(r.points()) * rm::LIMIT_PER_POINT + u32::from(r.limit())),
        u32::from(limit) + 12_000
    );
    assert_eq!(total(&host), before);
    // Below the bank, limit mode needs the Limit Breaker.
    let mut fresh = camp_at(Job::Warrior, 80, 75, true);
    // (Adoption gave it the Limit Breaker: its limit is already past 75.)
    assert!(fresh
        .state
        .key_items
        .take(crate::key_items::KeyItem::LimitBreaker));
    assert_eq!(
        fresh.state.limit_mode_blocker(),
        Some("Limit mode needs the Limit Breaker (the Nomad Moogle, Ru'Lude Gardens)")
    );
    assert!(!send(
        &mut fresh,
        Command::RetailMerit(Intent::LimitMode(true))
    ));
    fresh
        .state
        .key_items
        .grant(crate::key_items::KeyItem::LimitBreaker);
    assert!(send(
        &mut fresh,
        Command::RetailMerit(Intent::LimitMode(true))
    ));
    let fresh_rules = crate::job_content::rules_for(fresh.state.career).unwrap();
    assert!(rm::earns_limit(
        fresh.state.career,
        fresh_rules,
        fresh.state.merits.retail
    ));
    let before = total(&fresh);
    win(&mut fresh);
    assert_eq!(total(&fresh), before, "limit mode takes no EXP");
    assert!(send(
        &mut fresh,
        Command::RetailMerit(Intent::LimitMode(false))
    ));
    assert!(!rm::earns_limit(
        fresh.state.career,
        fresh_rules,
        fresh.state.merits.retail
    ));
    assert_eq!(
        retail_merit_actions::award(fresh.state.as_mut(), 500, fresh_rules),
        None
    );
    // Below 75 nothing becomes limit points, in limit mode or not.
    let low = camp_at(Job::Warrior, 75, 74, true);
    let low_rules = crate::job_content::rules_for(low.state.career).unwrap();
    let mut on = low.state.merits.retail;
    on.set_limit_mode(true);
    assert!(!rm::earns_limit(low.state.career, low_rules, on));
}

#[test]
fn the_nomad_moogle_gives_the_limit_breaker_then_takes_merit_points() {
    use crate::inventory::Item;
    use crate::limit_break::beyond;
    let mut career = camp_at(Job::Warrior, 75, 75, true).state.career;
    let mut bag = crate::inventory::Bag::default();
    let mut keys = crate::key_items::KeyItems::default();
    let mut merits = rm::Ledger::default();
    merits.activate();
    assert!(bag.add(Item::KindredSeal, 5));
    // First G: the Limit Breaker, nothing traded.
    let o = beyond::hand_in_merits(&mut career, &mut bag, &mut keys, &mut merits, 1)
        .unwrap()
        .unwrap();
    assert!(!o.raised);
    assert!(keys.has(crate::key_items::KeyItem::LimitBreaker));
    assert_eq!(bag.count(Item::KindredSeal), 5);
    // Then New Worlds Await takes 3 merit points beside the seals.
    assert_eq!(
        beyond::hand_in_blocker_merits(career, bag, keys, merits),
        Some("New Worlds Await: the Moogle also takes 3 merit points")
    );
    merits.grant_points(4);
    let o = beyond::hand_in_merits(&mut career, &mut bag, &mut keys, &mut merits, 1)
        .unwrap()
        .unwrap();
    assert!(o.raised);
    assert_eq!(merits.points(), 1);
    assert_eq!(bag.count(Item::KindredSeal), 0);
    assert_eq!(
        [9, 10, 11, 12, 13].map(|id| beyond::merit_cost(beyond::quest(id).unwrap())),
        [3, 4, 5, 10, 0]
    );
    // An upgraded career already past 75 receives the Limit Breaker.
    let mut past = camp_at(Job::Warrior, 80, 76, false);
    let cp = past.checkpoint();
    assert!(!cp.key_items.has(crate::key_items::KeyItem::LimitBreaker));
    past.state.retail_merits_available = true;
    past.restore(cp).unwrap();
    assert!(past
        .state
        .key_items
        .has(crate::key_items::KeyItem::LimitBreaker));
}

#[test]
fn merit_weapon_skills_need_their_merit_and_level_ninety_six() {
    let host = camp_at(Job::Warrior, 99, 99, true);
    let id = crate::retail_weapon_skills::rows()
        .iter()
        .find(|r| r.name == "Resolution")
        .unwrap()
        .id;
    assert_eq!(
        retail_weapon_skill_actions::use_blocker(&host.state, id),
        Some("Raise this weapon skill's merit first (merit menu)")
    );
    let mut learned = host;
    learned.state.merits.retail.grant_points(30);
    assert!(send(
        &mut learned,
        Command::RetailMerit(Intent::Raise(merit("resolution")))
    ));
    assert_eq!(
        retail_weapon_skill_actions::use_blocker(&learned.state, id),
        None
    );
    assert_eq!(rm::weapon_skill_key("Blade: Shun"), "blade_shun");
    assert_eq!(rm::weapon_skill_key("Tachi: Shoha"), "tachi_shoha");
    for r in crate::retail_weapon_skills::rows()
        .iter()
        .filter(|r| r.gate == crate::retail_weapon_skills::Gate::Merit)
    {
        assert!(
            rm::index(&rm::weapon_skill_key(r.name)).is_some(),
            "{} has a LandSandBoat merit",
            r.name
        );
    }
}

#[test]
fn the_retail_merit_intent_round_trips_and_refuses_unknown_merits() {
    for intent in [
        Intent::Raise(0),
        Intent::Raise(273),
        Intent::Lower(5),
        Intent::LimitMode(true),
        Intent::LimitMode(false),
    ] {
        let request = Request {
            sequence: 9,
            command: Command::RetailMerit(intent),
        };
        let bytes = request.encode().unwrap();
        assert_eq!(bytes[9], 255);
        assert_eq!(
            Request::decode(&bytes).unwrap().command,
            Command::RetailMerit(intent)
        );
    }
    let mut bad = Request {
        sequence: 1,
        command: Command::RetailMerit(Intent::Raise(0)),
    }
    .encode()
    .unwrap();
    bad[21..23].copy_from_slice(&274u16.to_le_bytes());
    assert!(Request::decode(&bad).is_err());
}
