//! The level 76-99 job abilities of the engine's existing families: a
//! character of the job reaches each new ability at LandSandBoat's level
//! (never below it), it works at its own numbers through the family's path,
//! and the 1-75 abilities keep theirs.
use super::*;
use crate::jobs::Job;

fn send(h: &mut Authority, command: Command) -> bool {
    h.request(Request {
        sequence: h.next_sequence(),
        command,
    })
    .unwrap()
}

/// LandSandBoat's `abilities` row of `id`: (job, level, recast seconds).
fn lsb(id: u16) -> (u8, u8, u16) {
    let row = crate::lsb_battle::tables()
        .abilities
        .iter()
        .find(|a| a.id == id)
        .unwrap();
    (row.job, row.level, row.recast)
}

/// A hostile-fixture authority with `job` as main job at `level` (past 75
/// through the limit-break unlocks), every gated job policy adopted first.
pub(super) fn at(job: Job, level: u8) -> Authority {
    let base = bard_actions::tests::hostile_fixture(75, true, true, true);
    let mut cp = base.checkpoint();
    let mut career = cp.career;
    let rules = |c| crate::job_content::rules_for(c).unwrap();
    for j in Job::EXPANSION {
        assert!(career.unlock_expansion_job(j));
    }
    let context = crate::jobs::ChangeContext {
        alive: true,
        at_job_change_location: true,
        ..Default::default()
    };
    if career.main() != Some(job) {
        assert!(career.change_main(job, context, rules(career)).unwrap());
    }
    for q in crate::limit_break::beyond::QUESTS {
        career.unlock_beyond(q.to).unwrap();
    }
    let xp = crate::campaign::progression_99()
        .unwrap()
        .threshold(level)
        .unwrap();
    career.award(xp, rules(career)).unwrap();
    cp.career = career;
    cp.health.hp = crate::resources::caps(career).hp;
    let mut h = bard_actions::tests::hostile_fixture(75, true, true, true);
    h.state.corsair_available = true;
    h.state.dancer_available = true;
    h.state.scholar_available = true;
    h.restore(cp).unwrap();
    h.state.magic.mana = h.state.resource_caps().mp;
    h
}

#[test]
fn curing_waltz_v_and_divine_waltz_ii_open_at_their_levels() {
    use crate::dancer::Waltz;
    for (waltz, level, id, tp, potency) in [
        (Waltz::DivineWaltzII, 78, 262, 800, 540),
        (Waltz::CuringWaltzV, 87, 311, 800, 600),
    ] {
        assert_eq!(lsb(id).0, 19);
        assert_eq!(lsb(id).1, level);
        assert_eq!((waltz.level(), waltz.ability_id()), (level, id));
        assert_eq!((waltz.tp(), waltz.potency()), (tp, potency));
        let mut low = at(Job::Dancer, level - 1);
        low.state.tactical.weapon_skill_return(1000);
        assert!(!send(&mut low, Command::UseWaltz(waltz)), "{waltz:?}");
        let mut h = at(Job::Dancer, level);
        h.state.tactical.weapon_skill_return(1000);
        h.state.health.hp = 10;
        let before = h.state.tactical.amount();
        assert!(send(&mut h, Command::UseWaltz(waltz)), "{waltz:?}");
        assert_eq!(h.state.tactical.amount(), before - tp);
        assert!(h.state.health.hp > 10);
        let r = Request {
            sequence: 3,
            command: Command::UseWaltz(waltz),
        };
        assert_eq!(Request::decode(&r.encode().unwrap()).unwrap(), r);
    }
    // The 1-75 tiers keep their numbers.
    assert_eq!(
        Waltz::ALL[..5]
            .iter()
            .map(|w| (w.level(), w.tp(), w.potency()))
            .collect::<Vec<_>>(),
        [
            (15, 200, 80),
            (25, 400, 120),
            (30, 350, 180),
            (45, 500, 320),
            (70, 650, 450)
        ]
    );
}

#[test]
fn the_rolls_past_seventy_five_open_at_their_levels_with_retail_powers() {
    use crate::corsair_rolls::{strength, Effect, ROLLS};
    for (index, name, level, id, effect, at_lucky) in [
        (20, "Bolter's Roll", 76, 118, Effect::MovementSpeed, 16),
        (21, "Caster's Roll", 79, 119, Effect::FastCast, 15),
        (22, "Tactician's Roll", 86, 122, Effect::Regain, 30),
        (23, "Allies' Roll", 89, 302, Effect::SkillchainBonus, 20),
        (24, "Avenger's Roll", 97, 305, Effect::Counter, 12),
    ] {
        let row = &ROLLS[index];
        assert_eq!((row.name, row.level, row.effect), (name, level, effect));
        assert_eq!(crate::corsair_rolls::ABILITY_IDS[index], id);
        assert_eq!(lsb(id).0, 17);
        assert_eq!(lsb(id).1, level);
        assert_eq!(strength(row, row.lucky), at_lucky, "{name}");
        assert_eq!(strength(row, 12), 0, "{name} bust");
        let mut low = at(Job::Corsair, level - 1);
        assert!(!send(&mut low, Command::PhantomRoll(index as u8)), "{name}");
        let mut h = at(Job::Corsair, level);
        assert!(send(&mut h, Command::PhantomRoll(index as u8)), "{name}");
        let (active, total) = h.state.corsair_roll.active().unwrap();
        assert_eq!(active.name, name);
        assert_eq!(h.state.corsair_roll.strength(effect), strength(row, total));
        // The saved index round-trips (index + 1 in the record).
        let cp = h.checkpoint();
        assert_eq!(cp.corsair_roll.encode().unwrap()[8], index as u8 + 1);
        let mut cold = bard_actions::tests::hostile_fixture(75, true, true, true);
        cold.state.corsair_available = true;
        cold.state.dancer_available = true;
        cold.state.scholar_available = true;
        cold.restore(cp.clone()).unwrap();
        assert_eq!(cold.checkpoint(), cp);
    }
    // The 1-75 rows keep the authored rule (Ninja Roll: lucky 4 doubles).
    assert_eq!(strength(&ROLLS[0], 4), 8);
    assert_eq!(strength(&ROLLS[0], 8), 1);
    assert_eq!(strength(&ROLLS[0], 5), 5);
}

#[test]
fn tacticians_roll_returns_tp_on_the_three_second_pulse() {
    use crate::corsair_rolls::Effect;
    let mut h = at(Job::Corsair, 86);
    assert!(send(&mut h, Command::PhantomRoll(22)));
    let regain = h.state.corsair_roll.strength(Effect::Regain);
    let before = h.state.tactical.amount();
    for _ in 0..corsair_actions::REFRESH_PERIOD {
        h.advance(1. / 60.).unwrap();
    }
    if regain > 0 {
        assert!(h.state.tactical.amount() >= before + u16::from(regain));
    } else {
        // A total of 8 is Tactician's zero.
        assert_eq!(h.state.tactical.amount(), before);
    }
}

/// Spends every job point type of `job` to rank 20 (2,100 points), which
/// unlocks every gift of the job.
fn spend_all(l: &mut crate::job_points::Ledger, job: Job) {
    for index in 0..crate::job_points::PER_JOB {
        while l.rank(job, index) < 20 {
            if l.raise(job, index).is_err() {
                l.add_capacity(job, 30_000 * 400);
                l.raise(job, index).unwrap();
            }
        }
    }
    assert_eq!(l.spent(job), 2_100);
}

#[test]
fn the_gifts_of_the_modelled_stats_apply_at_ninety_nine() {
    use crate::job_points::modifier as m;
    // Monk: Subtle Blow 2+2+3+3, Counter 2+2+3+3, Guarding Skill 5+8+10+13.
    let mut h = at(Job::Monk, 99);
    let blow = player_subtle_blow(&h.state);
    spend_all(&mut h.state.merits.job_points, Job::Monk);
    let l = h.state.merits.job_points;
    assert_eq!(l.gift_bonus(m::COUNTER, h.state.career), 10);
    assert_eq!(l.gift_bonus(m::GUARD, h.state.career), 36);
    assert_eq!(player_subtle_blow(&h.state), blow + 10);
    // Samurai: Store TP 2 x 4 on a normal hit, Zanshin.
    let mut h = at(Job::Samurai, 99);
    let store =
        |h: &Authority| store_tp_bonus(&h.state.corsair_roll, &h.state.merits, h.state.career);
    assert_eq!(store(&h), 0);
    spend_all(&mut h.state.merits.job_points, Job::Samurai);
    assert_eq!(store(&h), 8);
    let l = h.state.merits.job_points;
    assert_eq!(l.gift_bonus(m::ZANSHIN, h.state.career), 20);
    // White Mage: Cure Potency 5+5+6+7 (23%).
    let mut h = at(Job::WhiteMage, 99);
    let cure = |h: &Authority| {
        h.state
            .spell_healing_potency(crate::spellbook::Spell::CureIV, 1000)
    };
    let plain = cure(&h);
    spend_all(&mut h.state.merits.job_points, Job::WhiteMage);
    assert!(cure(&h) > plain, "{} > {plain}", cure(&h));
    // Black Mage: Magic Damage 5+5+6+7 adds to a nuke's base.
    let mut h = at(Job::BlackMage, 99);
    let fire = |h: &Authority| {
        h.state
            .spell_magic_atk_potency(crate::spellbook::Spell::Fire, 100)
    };
    let plain = fire(&h);
    spend_all(&mut h.state.merits.job_points, Job::BlackMage);
    assert!(fire(&h) >= plain + 23, "{} >= {plain} + 23", fire(&h));
    // Paladin: Shield Mastery 3+3+4+5 TP on a block.
    let mut h = at(Job::Paladin, 99);
    let tp = shield_mastery_tp(&h.state);
    spend_all(&mut h.state.merits.job_points, Job::Paladin);
    assert_eq!(shield_mastery_tp(&h.state), tp + 15);
    // Below 99 nothing counts.
    let mut low = at(Job::Monk, 98);
    spend_all(&mut low.state.merits.job_points, Job::Monk);
    let l = low.state.merits.job_points;
    assert_eq!(l.gift_bonus(m::COUNTER, low.state.career), 0);
}
