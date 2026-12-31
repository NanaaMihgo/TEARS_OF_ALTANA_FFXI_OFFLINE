//! re782: levels 51-75 end to end, and levels 1-50 pinned.
//!
//! The campaign cap is not a constant to raise: a fresh career starts at the
//! default cap 50 (`campaign::rules`) and earns 55, 60, 65, 70 and 75 from
//! Maat's five authored limit-break quests (`limit_break`, `mountains`,
//! `crests`, `clouds`, `stars`), as retail gates them. These tests prove each
//! system that reads a level keeps working across 51-75 once a cap is earned,
//! and pin every level 1-50 value so the band above cannot move the band
//! below.
use crate::campaign::{self, Campaign};
use crate::jobs::{Career, Job};
use crate::melee_skills::Skill;

/// The transaction a limit-break quest commits.
type Unlock = fn(&mut Career) -> Result<(), String>;

/// The five earned caps and the transaction each quest commits.
const LADDER: [(u8, Unlock); 5] = [
    (55, Career::unlock_first_limit_break),
    (60, Career::unlock_mountains),
    (65, Career::unlock_crests),
    (70, Career::unlock_clouds),
    (75, Career::unlock_stars),
];

fn rules(c: Career) -> &'static crate::jobs::Rules {
    crate::job_content::rules_for(c).unwrap()
}

fn level(c: Career) -> u8 {
    c.progress(c.main().unwrap(), rules(c)).unwrap().level
}

/// A campaign career at `target`, having earned every cap below it.
fn career_at(job: Job, campaign: Campaign, target: u8) -> Career {
    let mut c = Career::start_campaign_encounters(job, campaign).unwrap();
    for (cap, unlock) in LADDER {
        if target > cap - 5 {
            unlock(&mut c).unwrap();
        }
    }
    let xp = campaign::progression().unwrap().threshold(target).unwrap();
    c.award(xp, rules(c)).unwrap();
    assert_eq!(level(c), target);
    c
}

#[test]
fn a_fresh_career_stops_at_fifty_and_each_limit_break_opens_the_next_five_levels() {
    let table = campaign::progression().unwrap();
    for campaign in Campaign::ALL {
        for job in Job::ALL {
            let mut c = Career::start_campaign_encounters(job, campaign).unwrap();
            assert_eq!(rules(c).level_cap(), 50);
            // Far more EXP than level 75 needs: the default cap holds at 50.
            // re788: banked to one short of 51 (235,550 + 7,800 - 1).
            c.award(2_000_000, rules(c)).unwrap();
            let p = c.progress(job, rules(c)).unwrap();
            assert_eq!((p.level, p.total_xp, p.next_level_xp), (50, 243_349, None));
            for (cap, unlock) in LADDER {
                // Adoption keeps the banked EXP exactly; only the limit moves.
                let before = c.xp_of(job);
                unlock(&mut c).unwrap();
                assert_eq!(c.xp_of(job), before, "{job:?} {cap}");
                assert_eq!(rules(c).level_cap(), cap);
                let p = c.progress(job, rules(c)).unwrap();
                assert!(p.next_level_xp.is_some(), "{job:?} below {cap} levels on");
                c.award(2_000_000, rules(c)).unwrap();
                let p = c.progress(job, rules(c)).unwrap();
                assert_eq!(p.level, cap, "{campaign:?} {job:?}");
                // re788: banked to one short of the next level; 75 is the
                // curve's last level and keeps its own threshold.
                let banked = table
                    .threshold(cap + 1)
                    .map_or(table.threshold(cap).unwrap(), |next| next - 1);
                assert_eq!(p.total_xp, banked);
                assert_eq!(p.next_level_xp, None);
                // The career round-trips at every earned cap.
                let restored = Career::decode(&c.encode(rules(c)).unwrap(), rules(c)).unwrap();
                assert_eq!(restored, c);
            }
            // Level 75 is the end of the ladder.
            assert!(Career::unlock_stars(&mut c).is_err());
        }
    }
}

#[test]
fn every_level_from_fifty_one_to_seventy_five_has_its_retail_experience_step() {
    // Retail experience to the next level, 50->51 through 74->75.
    let steps = [
        7800, 8000, 9200, 10400, 11600, 12800, 14000, 15200, 16400, 17600, 18800, 20000, 21500,
        23000, 24500, 26000, 27500, 29000, 30500, 32000, 34000, 36000, 38000, 40000, 42000,
    ];
    let table = campaign::progression().unwrap();
    for (i, step) in steps.into_iter().enumerate() {
        let level = 50 + i as u8;
        assert_eq!(
            table.threshold(level + 1).unwrap() - table.threshold(level).unwrap(),
            step,
            "{level}->{}",
            level + 1
        );
    }
    let c = career_at(Job::Warrior, Campaign::SanDoria, 62);
    let p = c.progress(Job::Warrior, rules(c)).unwrap();
    assert_eq!((p.level_xp, p.next_level_xp), (0, Some(21_500)));
}

/// A catalog enemy restaged at `level` with `base_exp`.
fn enemy(level: u8, base_exp: u32) -> crate::enemies::Definition {
    let mut d = crate::enemies::builtin()
        .unwrap()
        .actor(0x01064006)
        .unwrap()
        .clone();
    d.level = level;
    d.base_exp = base_exp;
    d
}

#[test]
fn kill_experience_and_the_gameplay_rate_scale_through_seventy_five() {
    for level in 51..=75u8 {
        let base = crate::regional_content::base_exp(level).unwrap();
        assert!(base >= crate::regional_content::base_exp(level - 1).unwrap());
        let even = enemy(level, base);
        assert_eq!(even.reward(level), 100, "even match at {level}");
        assert_eq!(enemy(level, base).reward(level - 5), 250);
        assert_eq!(enemy(level - 4, base).reward(level), 80);
        assert_eq!(
            enemy(level - 30, base).reward(level),
            0,
            "too weak at {level}"
        );
        // Settings > Gameplay: the experience rate applies above fifty too.
        let double = crate::session_rules::Rules::new(200, 100, 100, 100, 100, 100, 100);
        let half = crate::session_rules::Rules::new(50, 100, 100, 100, 100, 100, 100);
        assert_eq!(double.experience(even.reward(level)), 200);
        assert_eq!(half.experience(even.reward(level)), 50);
    }
    // At a doubled rate a level-74 character still reaches exactly 75.
    let mut c = career_at(Job::Monk, Campaign::Bastok, 74);
    let double = crate::session_rules::Rules::new(200, 100, 100, 100, 100, 100, 100);
    while level(c) < 75 {
        let gained = double.experience(crate::regional_content::base_exp(75).unwrap());
        c.award(gained, rules(c)).unwrap();
    }
    assert_eq!(c.xp_of(Job::Monk), 801_350);
}

#[test]
fn stats_skills_traits_and_spells_keep_growing_after_fifty() {
    for job in Job::ALL {
        let at = |l| career_at(job, Campaign::Windurst, l);
        let fifty = at(50);
        let seventy_five = at(75);
        // Hit points and attributes.
        for race in crate::attributes::Race::ALL {
            let low = crate::attributes::base(race, job, 50, None);
            let high = crate::attributes::base(race, job, 75, None);
            assert!(high.0.iter().zip(low.0).all(|(h, l)| *h >= l), "{job:?}");
            assert!(high.0.iter().sum::<u16>() > low.0.iter().sum::<u16>());
        }
        if fifty.resources_enabled() {
            let (low, high) = (
                crate::resources::caps(fifty),
                crate::resources::caps(seventy_five),
            );
            assert!(high.hp > low.hp, "{job:?}");
            assert!(high.mp >= low.mp);
        }
        // Combat skill caps rise for every skill the job can use.
        for skill in Skill::LEGACY {
            let (low, high) = (
                crate::melee_skills::cap(job, 50, skill),
                crate::melee_skills::cap(job, 75, skill),
            );
            assert!(low == 0 && high == 0 || high > low, "{job:?} {skill:?}");
        }
        // Spells: the catalogue gates by main-job level; the set only grows
        // above fifty and the fifty-one-plus rows open at their own level.
        let eligible = |l: u8| {
            crate::spellbook::Spell::EXTENDED
                .iter()
                .filter(|s| s.definition().eligible(job, l))
                .count()
        };
        for l in 51..=75 {
            assert!(eligible(l) >= eligible(l - 1), "{job:?} {l}");
        }
        for spell in crate::spellbook::Spell::EXTENDED {
            let d = spell.definition();
            if let Some(required) = d.required_level(job).filter(|l| (51..=75).contains(l)) {
                assert!(!d.eligible(job, required - 1) && d.eligible(job, required));
            }
        }
        if matches!(job, Job::WhiteMage | Job::BlackMage | Job::RedMage) {
            assert!(
                eligible(75) > eligible(50),
                "{job:?} learns spells above fifty"
            );
        }
    }
    // Trait tiers above fifty arrive at their own level, never before it.
    trait_tiers_arrive(51..=75);
}

#[test]
fn companions_follow_the_player_to_seventy_five() {
    let dmg = |i: Option<crate::inventory::Item>| {
        i.and_then(crate::equipment::definition)
            .map_or(0, |w| w.damage)
    };
    for m in crate::party::Member::ALL {
        let mut last = crate::party_battle::caps(m, 50);
        for level in 51..=75 {
            let now = crate::party_battle::caps(m, level);
            assert!(now.hp > last.hp && now.mp >= last.mp, "{m:?} {level}");
            last = now;
            assert!(
                dmg(crate::party_battle::companion_weapon(m, level))
                    >= dmg(crate::party_battle::companion_weapon(m, level - 1))
            );
        }
    }
    // The battle state reconciles companions to the player's earned level.
    let with_party = |l| {
        let mut c = career_at(Job::Warrior, Campaign::SanDoria, l);
        c.recruit_companion(crate::party::Member::SanDoriaHealer)
            .unwrap();
        c.invite_companion(crate::party::Member::SanDoriaHealer)
            .unwrap();
        c
    };
    let mut party = crate::party_battle::State::adopt(with_party(50)).unwrap();
    assert_eq!(party.level(), 50);
    for target in [55, 63, 75] {
        party.reconcile_level(with_party(target));
        assert_eq!(party.level(), target);
    }
}

/// A fingerprint of every level-1-`max` value the bands above could disturb
/// (re791: the same bytes as re782's 1-50 fingerprint when `max` is 50).
fn levels_fingerprint(max: u8) -> u64 {
    let mut b = Vec::new();
    let table = campaign::progression().unwrap();
    let default = campaign::rules(Campaign::SanDoria).unwrap();
    b.extend(default.identity().to_le_bytes());
    b.push(default.level_cap());
    for l in 1..=max {
        b.extend(table.threshold(l).unwrap().to_le_bytes());
        b.extend(crate::regional_content::base_exp(l).unwrap().to_le_bytes());
    }
    for player in 1..=max {
        for mob in player.saturating_sub(6).max(1)..=(player + 6) {
            let d = enemy(mob, 1000);
            b.extend(d.reward(player).to_le_bytes());
            b.extend(d.difficulty(player).as_bytes());
        }
    }
    for job in Job::ALL {
        for l in 1..=max {
            let c = career_at(job, Campaign::SanDoria, l);
            let caps = crate::resources::caps(c);
            b.extend(caps.hp.to_le_bytes());
            b.extend(caps.mp.to_le_bytes());
            for skill in Skill::LEGACY {
                b.extend(crate::melee_skills::cap(job, l, skill).to_le_bytes());
            }
            for race in crate::attributes::Race::ALL {
                for v in crate::attributes::base(race, job, l, None).0 {
                    b.extend(v.to_le_bytes());
                }
            }
            for id in 0..crate::jobs::MAX_SPELLS as u16 {
                let id = crate::jobs::SpellId::new(id).unwrap();
                b.push(u8::from(c.can_learn(id, rules(c)).unwrap()));
            }
            for spell in crate::spellbook::Spell::EXTENDED {
                b.push(u8::from(spell.definition().eligible(job, l)));
            }
        }
    }
    for m in crate::party::Member::ALL {
        for l in 1..=max {
            let caps = crate::party_battle::caps(m, l);
            b.extend(caps.hp.to_le_bytes());
            b.extend(caps.mp.to_le_bytes());
            b.extend(
                crate::party_battle::companion_weapon(m, l)
                    .map_or(0, |i| i as u32)
                    .to_le_bytes(),
            );
        }
    }
    crate::area::fingerprint(&b)
}

#[test]
fn levels_one_to_fifty_are_unchanged() {
    assert_eq!(levels_fingerprint(50), PINNED_ONE_TO_FIFTY);
}

/// Computed on master `0fbe8892` before re782 (14_619_225_608_085_811_238);
/// any change below 51 fails here. re788 moved it deliberately: of the
/// values this fingerprint covers only WAR Resist Virus changed (its first
/// tier moved from 15 to LandSandBoat's 5, so a Warrior at 5-14 now holds
/// rank 1). `re788_changes_below_fifty_are_exactly_these` lists that and
/// every other 1-50 value re788 changed. `crate::check` moved it again: the
/// check words and the experience paid follow the original's table.
const PINNED_ONE_TO_FIFTY: u64 = RE788_PINNED_ONE_TO_FIFTY;

/// Every trait row in a level range is its job's best from its level on.
fn trait_tiers_arrive(levels: std::ops::RangeInclusive<u8>) {
    use crate::trait_book::{best_of, rows};
    let mut seen = 0;
    for row in rows().iter().filter(|r| levels.contains(&r.level)) {
        let rank = |l| best_of([Some((row.job, l)), None], row.id).map_or(0, |r| r.rank);
        let worth = |l| best_of([Some((row.job, l)), None], row.id).map_or(0, |r| r.value);
        // A tier the table repeats at a later level is worth more there.
        assert!(
            rank(row.level - 1) < row.rank || worth(row.level - 1) < row.value,
            "{row:?}"
        );
        assert!(rank(row.level) >= row.rank, "{row:?}");
        seen += 1;
    }
    assert!(seen > 0);
}

/// re788: every 1-50 value re788 changed, old and new.
#[test]
fn re788_changes_below_fifty_are_exactly_these() {
    use crate::corsair_rolls::ROLLS;
    let level_of = |name: &str| ROLLS.iter().find(|r| r.name == name).unwrap().level;
    // Phantom Roll levels (LandSandBoat's `abilities`): was -> now.
    for (name, was, now) in [
        ("Corsair's Roll", 75, 5),
        ("Ninja Roll", 5, 8), // was named "Ninja's Roll"
        ("Hunter's Roll", 8, 11),
        ("Chaos Roll", 11, 14),
        ("Magus's Roll", 14, 17),
        ("Healer's Roll", 17, 20),
        ("Drachen Roll", 52, 23),
        ("Choral Roll", 23, 26),
        ("Monk's Roll", 26, 31),
        ("Beast Roll", 31, 34),
        ("Samurai Roll", 34, 37),
        ("Puppet Roll", 20, 52),
        ("Gallant's Roll", 37, 55),
        ("Wizard's Roll", 55, 58),
    ] {
        assert_ne!(was, now);
        assert_eq!(level_of(name), now, "{name}");
    }
    for (name, unchanged) in [
        ("Evoker's Roll", 40),
        ("Rogue's Roll", 43),
        ("Warlock's Roll", 46),
        ("Fighter's Roll", 49),
    ] {
        assert_eq!(level_of(name), unchanged);
    }
    // EXP at the default cap: was 235,550 (the cap's threshold).
    assert_eq!(
        campaign::rules(Campaign::SanDoria)
            .unwrap()
            .banked_maximum(),
        243_349
    );
}

/// re788: re782's fingerprint after the WAR Resist Virus move (with that
/// line reverted the fingerprint computes to re782's pin again: checked).
/// Moved once more with the user's own experience rule (100 at an even level).
/// The values of the traits come from the trait book now, which moved it again.
const RE788_PINNED_ONE_TO_FIFTY: u64 = 1_796_309_989_550_028_816;

// ---------------------------------------------------------------------------
// re791: levels 76-99, and levels 1-75 pinned.
// ---------------------------------------------------------------------------

/// A campaign career at `target` (up to 99), having earned every cap below it:
/// Maat's five limits, then the Nomad Moogle's.
fn career_to(job: Job, campaign: Campaign, target: u8) -> Career {
    let mut c = Career::start_campaign_encounters(job, campaign).unwrap();
    for (cap, unlock) in LADDER {
        if target > cap - 5 {
            unlock(&mut c).unwrap();
        }
    }
    let mut from = 75;
    for cap in campaign::POST_75_CAPS {
        if target > from {
            c.unlock_beyond(cap).unwrap();
        }
        from = cap;
    }
    let xp = campaign::progression_99()
        .unwrap()
        .threshold(target)
        .unwrap();
    c.award(xp, rules(c)).unwrap();
    assert_eq!(level(c), target);
    c
}

#[test]
fn each_nomad_moogle_limit_opens_the_next_band_up_to_ninety_nine() {
    let table = campaign::progression_99().unwrap();
    // The first 75 rows are the 75-row curve's, so no 1-75 identity moves.
    for l in 1..=75 {
        assert_eq!(
            table.threshold(l),
            campaign::progression().unwrap().threshold(l)
        );
    }
    let old: Vec<u64> = [50, 55, 60, 65, 70, 75]
        .iter()
        .map(|cap| rules(career_at(Job::Warrior, Campaign::SanDoria, *cap)).identity())
        .collect();
    for campaign in Campaign::ALL {
        for job in Job::ALL {
            let mut c = career_at(job, campaign, 75);
            c.award(5_000_000, rules(c)).unwrap();
            assert_eq!(level(c), 75);
            for cap in campaign::POST_75_CAPS {
                let before = c.xp_of(job);
                c.unlock_beyond(cap).unwrap();
                assert_eq!(c.xp_of(job), before, "{job:?} {cap}");
                assert_eq!(rules(c).level_cap(), cap);
                assert!(!old.contains(&rules(c).identity()));
                // Repeating a step is refused.
                assert!(c.unlock_beyond(cap).is_err());
                c.award(5_000_000, rules(c)).unwrap();
                let p = c.progress(job, rules(c)).unwrap();
                assert_eq!((p.level, p.next_level_xp), (cap, None), "{job:?}");
                // re788: EXP banks to one short of the next level; 99 is the
                // curve's last row and stops at its own threshold.
                let banked = table
                    .threshold(cap + 1)
                    .map_or_else(|| table.threshold(cap).unwrap(), |next| next - 1);
                assert_eq!(p.total_xp, banked, "{job:?} {cap}");
                let restored = Career::decode(&c.encode(rules(c)).unwrap(), rules(c)).unwrap();
                assert_eq!(restored, c);
                // A saved identity resolves to the same rules.
                assert_eq!(
                    campaign::rules_for_identity(campaign, rules(c).identity())
                        .unwrap()
                        .identity(),
                    rules(c).identity()
                );
            }
            assert!(c.unlock_beyond(99).is_err());
            assert_eq!(c.xp_of(job), 1_995_350);
        }
    }
    // Retail's EXP to the next level, 75->76 through 98->99.
    let steps = [
        44000, 44500, 45000, 45500, 46000, 46500, 47000, 47500, 48000, 48500, 49000, 49500, 50000,
        50500, 51000, 51500, 52000, 52500, 53000, 53500, 54000, 54500, 55000, 55500,
    ];
    for (i, step) in steps.into_iter().enumerate() {
        let l = 75 + i as u8;
        assert_eq!(
            table.threshold(l + 1).unwrap() - table.threshold(l).unwrap(),
            step
        );
    }
    // The default cap stays 50; there is no limit "75" above Maat's.
    assert_eq!(campaign::rules(Campaign::SanDoria).unwrap().level_cap(), 50);
    assert!(campaign::post_75_rules(75).is_err());
}

#[test]
fn kill_experience_pays_through_ninety_nine_against_restaged_creatures() {
    for level in 76..=99u8 {
        let base = crate::regional_content::base_exp(level).unwrap();
        assert!(base >= crate::regional_content::base_exp(level - 1).unwrap());
        // A level-75 catalog creature tracks the player above 75: an even
        // match paying 100.
        let tracked = enemy(75, crate::regional_content::base_exp(75).unwrap());
        assert_eq!(tracked.difficulty(level), "Even match");
        assert_eq!(tracked.reward(level), 100, "{level}");
        // A level-72 one stays three below.
        let lower = enemy(72, crate::regional_content::base_exp(72).unwrap());
        assert_eq!(lower.difficulty(level), "Decent challenge");
        assert_eq!(lower.reward(level), 85);
        // Below the scaling floor a creature keeps its level and pays nothing.
        assert_eq!(enemy(40, 1000).reward(level), 0);
        let double = crate::session_rules::Rules::new(200, 100, 100, 100, 100, 100, 100);
        assert_eq!(double.experience(tracked.reward(level)), 200);
    }
    assert!(crate::regional_content::base_exp(100).is_err());
    // A level-98 character lands exactly on the level-99 total.
    let mut c = career_to(Job::Thief, Campaign::Windurst, 98);
    while level(c) < 99 {
        c.award(crate::regional_content::base_exp(99).unwrap(), rules(c))
            .unwrap();
    }
    assert_eq!(c.xp_of(Job::Thief), 1_995_350);
    // The creature's combat level and HP follow (identity at or below 75).
    assert_eq!(crate::post75::scaled_level(75, 90), 90);
    assert_eq!(crate::post75::scaled_level(75, 75), 75);
    assert_eq!(crate::post75::scaled_level(80, 99), 99);
    assert_eq!(crate::post75::scaled_level(69, 99), 69);
    assert_eq!(crate::post75::scaled_hp(3000, 75, 75), 3000);
    assert!(crate::post75::scaled_hp(3000, 75, 90) > 3000);
}

#[test]
fn stats_skills_traits_and_support_keep_growing_to_ninety_nine() {
    for job in Job::ALL {
        let at = |l| career_to(job, Campaign::Bastok, l);
        let (c75, c99) = (at(75), at(99));
        if c75.resources_enabled() {
            let (low, high) = (crate::resources::caps(c75), crate::resources::caps(c99));
            assert!(high.hp > low.hp, "{job:?}");
            assert!(high.mp >= low.mp);
        }
    }
    for job in Job::ROSTER {
        for race in crate::attributes::Race::ALL {
            let low = crate::attributes::base(race, job, 75, None);
            let high = crate::attributes::base(race, job, 99, None);
            // Retail: eighteen points to every attribute by 99.
            assert!(
                high.0.iter().zip(low.0).all(|(h, l)| *h == l + 18),
                "{job:?}"
            );
            // A support job of the main's own level is allowed and adds to it.
            let support = crate::attributes::base(race, job, 99, Some((Job::Warrior, 99)));
            assert!(support.0.iter().zip(high.0).all(|(s, h)| *s >= h));
        }
        for skill in Skill::LEGACY {
            let (low, high) = (
                crate::melee_skills::cap(job, 75, skill),
                crate::melee_skills::cap(job, 99, skill),
            );
            assert!(low == 0 && high == 0 || high > low, "{job:?} {skill:?}");
            let mut last = low;
            for l in 76..=99 {
                let now = crate::melee_skills::cap(job, l, skill);
                assert!(now >= last);
                last = now;
            }
        }
    }
    // Retail's level-99 caps: A+ 424, B 398, E 300, C- 368.
    assert_eq!(crate::melee_skills::grade_cap("A+", 99), 424);
    assert_eq!(crate::melee_skills::grade_cap("B", 99), 398);
    assert_eq!(crate::melee_skills::grade_cap("E", 99), 300);
    assert_eq!(crate::defensive_skills::grade_cap("C-", 99), 368);
    assert_eq!(crate::support_job::effective_level(99, 99), 99);
    // Trait tiers above 75 arrive at their own level.
    trait_tiers_arrive(76..=99);
}

#[test]
fn companions_follow_the_player_to_ninety_nine() {
    for m in crate::party::Member::ALL {
        let mut last = crate::party_battle::caps(m, 75);
        for level in 76..=99 {
            let now = crate::party_battle::caps(m, level);
            assert!(now.hp > last.hp && now.mp >= last.mp, "{m:?} {level}");
            last = now;
        }
    }
    let with_party = |l| {
        let mut c = career_to(Job::Warrior, Campaign::SanDoria, l);
        c.recruit_companion(crate::party::Member::SanDoriaHealer)
            .unwrap();
        c.invite_companion(crate::party::Member::SanDoriaHealer)
            .unwrap();
        c
    };
    let mut party = crate::party_battle::State::adopt(with_party(75)).unwrap();
    for target in [80, 88, 99] {
        party.reconcile_level(with_party(target));
        assert_eq!(party.level(), target);
    }
}

#[test]
fn levels_one_to_seventy_five_are_unchanged() {
    assert_eq!(levels_fingerprint(75), PINNED_ONE_TO_SEVENTY_FIVE);
}

/// re791 computed 12_868_913_013_070_303_686 on master `4833f649`. re788
/// (merged first) deliberately moved trait tiers, rolls and the EXP bank (see
/// `re788_changes_below_fifty_are_exactly_these`). The same function on
/// master `4833f649` + re788 alone gives the value below (and its 1-50 value
/// equals re788's pin), so re791 changes nothing at or below 75.
/// `crate::check` moved it with the 1-50 pin, for the same reason, and again
/// when the experience a kill pays became 100 at the player's own level, 30
/// more per level above and 5 less per level below (`reward` is the only value
/// here that this changes). The traits' values come from the trait book now,
/// which moved it once more.
const PINNED_ONE_TO_SEVENTY_FIVE: u64 = 11_776_775_763_935_791_700;

// ---------------------------------------------------------------------------
// re795: Geomancer and Rune Fencer, levels 1-99.
// ---------------------------------------------------------------------------

/// An unlocked expansion-job career at `target`, every cap below it earned.
fn expansion_career_to(job: Job, target: u8) -> Career {
    assert!(job.expansion().is_some());
    let c = career_to(job, Campaign::SanDoria, 1);
    let mut c = c;
    assert!(c.unlock_expansion_job(job));
    c.validate_expansion().unwrap();
    for (cap, unlock) in LADDER {
        if target > cap - 5 {
            unlock(&mut c).unwrap();
        }
    }
    let mut from = 75;
    for cap in campaign::POST_75_CAPS {
        if target > from {
            c.unlock_beyond(cap).unwrap();
        }
        from = cap;
    }
    let xp = campaign::progression_99()
        .unwrap()
        .threshold(target)
        .unwrap();
    c.award(xp, rules(c)).unwrap();
    assert_eq!(level(c), target);
    c
}

/// Every level-1-99 value of the two jobs: HP/MP caps, skill caps, base
/// attributes for every race and the LandSandBoat trait tiers.
fn expansion_fingerprint() -> u64 {
    let mut b = Vec::new();
    for job in Job::EXPANSION {
        for l in 1..=99 {
            let c = expansion_career_to(job, l);
            let caps = crate::resources::caps(c);
            b.extend(caps.hp.to_le_bytes());
            b.extend(caps.mp.to_le_bytes());
            for skill in Skill::LEGACY {
                b.extend(crate::melee_skills::cap(job, l, skill).to_le_bytes());
            }
            for race in crate::attributes::Race::ALL {
                for v in crate::attributes::base(race, job, l, None).0 {
                    b.extend(v.to_le_bytes());
                }
            }
        }
    }
    crate::area::fingerprint(&b)
}

#[test]
fn geomancer_and_rune_fencer_level_one_to_ninety_nine() {
    for job in Job::EXPANSION {
        let mut last = crate::resources::Caps { hp: 0, mp: 0 };
        for l in 1..=99 {
            let now = crate::resources::caps(expansion_career_to(job, l));
            assert!(
                now.hp > last.hp && now.mp >= last.mp && now.mp > 0,
                "{job:?} {l}"
            );
            last = now;
        }
    }
    // LandSandBoat's grades: Rune Fencer (HP B) outlasts Geomancer (HP D),
    // Geomancer (MP C) holds more MP than Rune Fencer (MP F).
    let geo = crate::resources::caps(expansion_career_to(Job::Geomancer, 99));
    let run = crate::resources::caps(expansion_career_to(Job::RuneFencer, 99));
    assert!(run.hp > geo.hp && geo.mp > run.mp, "{geo:?} {run:?}");
    // Max HP/MP Boost (+240 HP and +40 MP at 99) are in the caps.
    assert_eq!(
        crate::trait_book::at(Job::RuneFencer, 99, crate::trait_book::id::MAX_HP_BOOST),
        240
    );
    assert_eq!(
        crate::trait_book::at(Job::Geomancer, 99, crate::trait_book::id::MAX_MP_BOOST),
        40
    );
    assert_eq!(
        crate::trait_book::at(Job::RuneFencer, 19, crate::trait_book::id::MAX_HP_BOOST),
        0
    );
    // Skill grades: RUN great sword A+ (424 at 99), GEO club B+, no GEO axe.
    assert_eq!(
        crate::melee_skills::cap(Job::RuneFencer, 99, Skill::GreatSword),
        424
    );
    assert_eq!(
        crate::melee_skills::cap(Job::Geomancer, 75, Skill::Club),
        crate::melee_skills::grade_cap("B+", 75)
    );
    assert_eq!(crate::melee_skills::cap(Job::Geomancer, 75, Skill::Axe), 0);
    // The twenty jobs of the 1-75 era are untouched, and the two new jobs
    // are pinned.
    assert_eq!(levels_fingerprint(75), PINNED_ONE_TO_SEVENTY_FIVE);
    assert_eq!(expansion_fingerprint(), PINNED_EXPANSION_ONE_TO_NINETY_NINE);
}

/// re795: Geomancer and Rune Fencer's 1-99 values. Their trait values are the
/// trait book's since the traits of every job come from it.
const PINNED_EXPANSION_ONE_TO_NINETY_NINE: u64 = 17_397_055_207_495_490_539;

/// The level 76-99 abilities of the shared record are learned past 75 only
/// and by their own job only: nothing in the 1-75 band gains one, and the
/// 1-75 pins hold.
#[test]
fn the_recorded_post75_abilities_add_nothing_from_one_to_seventy_five() {
    use crate::post75_abilities::{learned, Ability};
    for a in Ability::ALL {
        let d = a.definition();
        for job in Job::ROSTER {
            for level in 1..=75 {
                assert!(!learned(Some(job), level, None, a), "{job:?} {level} {a:?}");
            }
            assert_eq!(
                learned(Some(job), 99, None, a),
                job == d.job,
                "{job:?} {a:?}"
            );
        }
        assert!(!learned(Some(d.job), d.level - 1, None, a));
        assert!(learned(Some(d.job), d.level, None, a));
        assert!(!learned(None, 99, None, a));
        // A support job at that level gives it too, but never its SP ability.
        let other = if d.job == Job::Warrior {
            Job::Monk
        } else {
            Job::Warrior
        };
        assert_eq!(
            learned(Some(other), 99, Some((d.job, 99)), a),
            a != Ability::BrazenRush,
            "{a:?}"
        );
        assert!(!learned(Some(other), 99, Some((d.job, d.level - 1)), a));
    }
    assert_eq!(levels_fingerprint(75), PINNED_ONE_TO_SEVENTY_FIVE);
}
