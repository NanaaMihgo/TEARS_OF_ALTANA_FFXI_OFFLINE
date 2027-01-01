//! Job traits and abilities take effect by themselves, from the main and the
//! support job, and only the strongest tier of a trait counts.
use super::*;
use crate::{
    gear_mods::Mod,
    jobs::{Career, Job},
    support_abilities::Ability,
    trait_book::{self, id},
};

/// A nation career with `main` at `level` and `support` at its own level.
pub(super) fn career(main: Job, level: u8, support: Option<(Job, u8)>) -> Career {
    let context = crate::jobs::ChangeContext {
        at_job_change_location: true,
        alive: true,
        ..Default::default()
    };
    let mut c = trait_book::career_at(Job::Warrior, 99);
    let rules = |c: &Career| crate::job_content::rules_for(*c).unwrap();
    let threshold = |l| {
        crate::campaign::progression_99()
            .unwrap()
            .threshold(l)
            .unwrap()
    };
    assert!(c.accept_elder_memories().unwrap());
    let mut bag = crate::inventory::Bag::default();
    for item in crate::support_job::ITEMS {
        assert!(bag.add(item, 1));
        assert_eq!(c.trade_elder_memories(&mut bag), Some(item));
    }
    assert!(c.observe_support_zone());
    let raise = |c: &mut Career, job: Job, level: u8| {
        let r = rules(c);
        if !c.job_unlocked(job) {
            assert!(c.unlock_expansion_job(job));
        }
        if c.main() != Some(job) {
            c.change_main(job, context, r).unwrap();
        }
        let have = c.xp_of(job);
        if have < threshold(level) {
            c.award(threshold(level) - have, r).unwrap();
        }
    };
    if let Some((job, level)) = support {
        raise(&mut c, job, level);
    }
    if main != Job::Warrior {
        raise(&mut c, main, level);
    } else {
        let r = rules(&c);
        if c.main() != Some(main) {
            c.change_main(main, context, r).unwrap();
        }
    }
    if let Some((job, level)) = support {
        assert!(c.select_support(Some(job), context).unwrap());
        assert_eq!(
            c.support_level_for_selected(rules(&c)).unwrap(),
            Some((job, level))
        );
    }
    c
}

/// An open-field world with every rules pack still waiting, as an old save.
fn world(c: Career) -> Authority {
    let mut h = physical_authority_tests::fixture_for_opponent(
        false,
        false,
        physical_authority_tests::ENEMY,
    );
    h.state.career = c;
    h.state.magic.mana = 0;
    h.state.health.hp = h.state.resource_caps().hp;
    h.state.party_abilities_available = true;
    h.with_automatic_packs(true)
}

fn send(h: &mut Authority, command: Command) -> bool {
    h.request(Request {
        sequence: h.next_sequence(),
        command,
    })
    .unwrap()
}

/// The tester's character: a Black Mage 50 with a Red Mage support, in the
/// field, whose save has no pack started.
#[test]
fn a_black_mage_with_a_red_mage_support_has_both_jobs_traits_and_elemental_seal() {
    let mut h = world(career(Job::BlackMage, 50, Some((Job::RedMage, 50))));
    assert!(!h.state.support_abilities.enabled());
    assert!(!h.state.party_battle.traits_extra.enabled());
    h.advance(1. / 60.).unwrap();
    assert!(h.state.support_abilities.enabled());
    assert!(h.state.party_battle.traits_extra.enabled());
    let lines = h.state.trait_lines();
    let from = |name: &str| {
        lines
            .iter()
            .find(|l| l.name == name)
            .map(|l| l.from.as_str())
    };
    assert_eq!(from("Magic Atk. Bonus III"), Some("BLM 50"), "{lines:?}");
    assert_eq!(from("Fast Cast II"), Some("RDM 35"));
    assert_eq!(from("Magic Def. Bonus II"), Some("RDM 45"));
    assert!(lines.iter().any(|l| l.name.starts_with("Resist Petrify")));
    // One line a trait: Black Mage's and Red Mage's Magic Attack do not add.
    assert_eq!(
        lines
            .iter()
            .filter(|l| l.name.starts_with("Magic Atk"))
            .count(),
        1
    );
    assert_eq!(h.state.gear(Mod::MagicAttack), 28);
    assert_eq!(h.state.gear(Mod::FastCast), 15);
    assert_eq!(
        h.state.support_ability_blocker(Ability::ElementalSeal),
        None
    );
    assert!(send(
        &mut h,
        Command::UseSupportAbility(Ability::ElementalSeal)
    ));
    // Composure is a main Red Mage's.
    assert!(h
        .state
        .support_ability_blocker(Ability::Composure)
        .is_some());
}

/// Tester: "with fast cast job trait rank 2, my gravity recast should be
/// 55.5": a Red Mage of 50 casts Gravity in 15 % less time, and its 60 s
/// recast starts at 55.5 s as the spell completes. What the list shows is
/// what it takes. The whole MP must be there to begin.
#[test]
fn fast_cast_two_shortens_gravitys_cast_and_recast() {
    use crate::spellbook::{Scroll, Spell};
    let mut h = re796_tests::expansion_at(Job::RedMage, 50, None).with_automatic_packs(true);
    h.state.party_abilities_available = true;
    h.advance(1. / 60.).unwrap();
    assert_eq!(h.state.gear(Mod::FastCast), 15);
    re801_tests::learn(&mut h, Scroll::Gravity);
    re796_tests::engage(&mut h);
    let d = h.state.real_magic.definition(Spell::Gravity);
    assert_eq!(d.recast_ticks, 60 * 60);
    let (cast, recast) = h.state.spell_times(Spell::Gravity);
    assert_eq!(recast, 3330, "55.5 s");
    assert_eq!(cast, crate::real_magic::shortened(d.casting_ticks, 85));
    h.state.magic.mana = d.mp - 1;
    assert_eq!(
        h.state.real_spell_blocker(Spell::Gravity),
        Some("Not enough MP")
    );
    assert!(!send(&mut h, Command::CastReal(Spell::Gravity)));
    h.state.magic.mana = d.mp;
    let blocker = h.state.real_spell_blocker(Spell::Gravity);
    assert!(
        send(&mut h, Command::CastReal(Spell::Gravity)),
        "{blocker:?}"
    );
    let mut ticks = 0;
    while h.state.real_magic.cast().is_some() {
        // A cast under way shows the recast it will have.
        assert_eq!(h.state.effective_spell_recast(Spell::Gravity), recast);
        h.advance(1. / 60.).unwrap();
        ticks += 1;
        assert!(ticks <= cast);
    }
    assert_eq!(ticks, cast);
    assert_eq!(h.state.effective_spell_recast(Spell::Gravity), recast);
    for left in (recast - 120..recast).rev() {
        h.advance(1. / 60.).unwrap();
        assert_eq!(h.state.effective_spell_recast(Spell::Gravity), left);
    }
    // A save keeps it.
    let saved = h.checkpoint();
    let mut resumed = h.clone();
    resumed.restore(saved).unwrap();
    assert_eq!(
        resumed.state.effective_spell_recast(Spell::Gravity),
        recast - 120
    );
}

/// A new level or job shows its traits the next frame, and a fight only
/// holds back a pack that has not started.
#[test]
fn a_level_and_a_job_change_bring_their_traits_at_once() {
    let mut h = world(career(Job::WhiteMage, 24, None));
    h.advance(1. / 60.).unwrap();
    assert_eq!(h.state.gear(Mod::Regen), 0);
    h.state.career = career(Job::WhiteMage, 25, None);
    assert_eq!(h.state.gear(Mod::Regen), 1);
    h.state.career = career(Job::Thief, 25, None);
    h.advance(1. / 60.).unwrap();
    assert!(h.state.thf.enabled());
    assert_eq!(h.state.gear(Mod::Regen), 0);
    assert!(h.state.gear(Mod::Evasion) > 0);
    // Without the session's switch the packs wait for their commands.
    let mut plain = world(career(Job::BlackMage, 50, None)).with_automatic_packs(false);
    plain.advance(1. / 60.).unwrap();
    assert!(!plain.state.support_abilities.enabled());
}

/// All 22 jobs, as main and as support: every trait of the book counts at
/// the stronger job's tier, and the rules see exactly that.
#[test]
fn every_jobs_traits_count_from_main_and_support_and_never_stack() {
    for (job, code) in trait_book::CODES {
        // A partner that shares many families, so stacking would show.
        let partner = if job == Job::Warrior {
            Job::RedMage
        } else {
            Job::Warrior
        };
        for (main, support) in [(job, partner), (partner, job)] {
            let mut h = world(career(main, 99, Some((support, 99))));
            h.advance(1. / 60.).unwrap();
            for row in trait_book::rows().iter().filter(|r| r.job == job) {
                let strongest =
                    trait_book::at(job, 99, row.id).max(trait_book::at(partner, 99, row.id));
                assert_eq!(h.state.trait_value(row.id), strongest, "{code} {row:?}");
            }
            for m in [
                Mod::Accuracy,
                Mod::Attack,
                Mod::Defense,
                Mod::MagicAttack,
                Mod::MagicDefense,
                Mod::StoreTp,
                Mod::DoubleAttack,
                Mod::FastCast,
                Mod::ConserveMp,
            ] {
                let expected: i32 = trait_book::feeding(m)
                    .iter()
                    .map(|i| {
                        i32::from(trait_book::at(main, 99, *i).max(trait_book::at(support, 99, *i)))
                    })
                    .sum();
                assert_eq!(h.state.trait_bonus(m), expected, "{code} {m:?}");
            }
            let caps = |c: Career| crate::resources::caps(c);
            if trait_book::at(main, 99, id::MAX_HP_BOOST) > 0 {
                assert!(caps(h.state.career).hp > 0);
            }
            assert!(!h.state.trait_lines().is_empty());
        }
    }
}
