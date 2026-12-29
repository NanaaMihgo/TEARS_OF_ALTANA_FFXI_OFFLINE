//! Every modifier against the rule that reads it: the same action by the same
//! character, once with nothing and once with what a real piece gives.
use super::{gear_actions::given, gear_tests::*, *};
use crate::{gear_mods::Mod, jobs::Job, spellbook::Spell};

/// What the piece `id` gives of a modifier (a latent's as if it held); it is
/// checked to reach a character who wears it.
fn of(id: u32, m: Mod) -> i32 {
    let r = row(id);
    let own = r.modifier(m);
    if own != 0 {
        let job = Job::ROSTER
            .into_iter()
            .find(|j| r.jobs & (1 << *j as u8) != 0)
            .unwrap();
        assert_eq!(with(job, &[id]).state.gear(m), own, "{} {m:?}", r.name);
        return own;
    }
    let latent: i32 = crate::gear_mods::latents(r)
        .iter()
        .filter(|l| l.modifier == Some(m))
        .map(|l| l.value)
        .sum();
    assert_ne!(latent, 0, "{} gives no {m:?}", r.name);
    latent
}
/// `act` on two copies of `h`: without the modifier, and with `times` the
/// piece's.
fn rule<T>(
    h: &Authority,
    (id, m, times): (u32, Mod, i32),
    act: impl Fn(&mut Authority) -> T,
) -> (T, T) {
    beside(h, &[], (id, m, times), act)
}
/// The foes keep count of their hate.
fn hated(h: &mut Authority) {
    if !h.state.party_abilities.enabled() {
        let (c, s) = (h.state.career, &mut h.state);
        let physical = s.party_battle.physical;
        s.party_abilities
            .adopt(c, physical, s.tactical.abilities, true)
            .unwrap();
    }
}
/// The same with other gear worn both times.
fn beside<T>(
    h: &Authority,
    other: &[(Mod, i32)],
    (id, m, times): (u32, Mod, i32),
    act: impl Fn(&mut Authority) -> T,
) -> (T, T) {
    let n = of(id, m) * times;
    let a = given::during(other, || act(&mut h.clone()));
    let mut all = other.to_vec();
    all.push((m, n));
    (a, given::during(&all, || act(&mut h.clone())))
}
/// Gear that lets the foe's weak hits through.
const SOFT: &[(Mod, i32)] = &[(Mod::Defense, -900), (Mod::Evasion, -900)];
/// `rounds` rounds against a foe that strikes back: what it lost, and what the
/// player did.
fn fight(h: &mut Authority, rounds: usize) -> (u32, u32) {
    assert!(send(h, Command::SelectTarget(Some(FOE))));
    assert!(send(h, Command::Engage));
    send(h, Command::SetAutoAttack(false));
    let mut lost = (0, 0);
    for _ in 0..rounds {
        let full = h.state.resource_caps().hp;
        h.state.health.hp = full;
        assert!(send(h, Command::Attack));
        let round = h.state.practice.as_mut().unwrap();
        round.enemy_hp = round.max_hp();
        round.player_hp = full;
        round.enemy_swing = Some(0);
        for _ in 0..=round.cooldown {
            // The saved stream moved to where the foe's blow lands.
            let round = h.state.practice.unwrap();
            for _ in 0..128 * u8::from(round.enemy_swing == Some(14)) as usize {
                let mut probe = h.state.clone();
                if crate::melee_skills::enemy_check(&mut probe, round, None, true, false) {
                    break;
                }
                h.state.tactical.skills.roll(100);
            }
            h.advance(1. / 60.).unwrap();
        }
        let round = h.state.practice.unwrap();
        lost.0 += u32::from(round.max_hp() - round.enemy_hp);
        lost.1 += u32::from(full.saturating_sub(h.state.health.hp));
    }
    lost
}

#[test]
fn extra_blows_and_their_damage() {
    let h = bare(Job::Warrior);
    let run = |h: &mut Authority| fight(h, 20).0;
    let a = given::during(&[], || run(&mut h.clone()));
    for (m, id, damage, of_it) in [
        (Mod::DoubleAttack, 18515, Mod::DoubleAttackDamage, 10),
        (Mod::TripleAttack, 11673, Mod::TripleAttackDamage, 10),
        (Mod::Counter, 11559, Mod::CounterDamage, 5),
    ] {
        let b = given::during(&[(m, 100)], || run(&mut h.clone()));
        assert!(b > a, "{m:?} {a} {b}");
        let (b, c) = beside(&h, &[(m, 100)], (id, damage, of_it), run);
        assert!(c > b, "{damage:?} {b} {c}");
    }
}

#[test]
fn kicks_criticals_and_enspells() {
    let h = bare(Job::Monk);
    let run = |h: &mut Authority| fight(h, 30).0;
    let (a, b) = rule(&h, (11418, Mod::KickDamage, 1), run);
    assert!(b > a, "{a} {b}");
    let a = given::during(&[], || run(&mut h.clone()));
    let b = given::during(&[(Mod::Critical, 100)], || run(&mut h.clone()));
    assert!(b > a, "critical {a} {b}");
    let c = given::during(&[(Mod::Critical, 100), (Mod::CriticalDamage, 50)], || {
        run(&mut h.clone())
    });
    assert!(c > b, "{b} {c}");
    // A critical hit on the wearer.
    let (a, b) = rule(&h, (19295, Mod::CriticalDefense, 10), |h| {
        let me = crate::physical::player(&h.state);
        let mut foe = me;
        foe.critical = true;
        foe.damage = 200;
        let mut rng = h.state.tactical.skills;
        crate::physical::resolve(foe, me, &mut rng)
    });
    assert!(b > a, "the piece gives less than none: {a} {b}");
    // An enspell.
    let mut h = bare(Job::RedMage);
    assert!(h.state.real_magic.effects.apply(0, Spell::Enfire));
    let (a, b) = rule(&h, (18895, Mod::EnspellDamage, 2), run);
    assert!(b > a, "{a} {b}");
    let plain = bare(Job::RedMage);
    let (a, b) = rule(&plain, (18895, Mod::EnspellDamage, 2), run);
    assert_eq!(a, b, "no enspell, no bonus");
}

#[test]
fn hits_on_the_player_made_nothing_healing_or_mp() {
    let h = bare(Job::Warrior);
    let (a, b) = beside(&h, SOFT, (13658, Mod::NullPhysical, 17), |h| fight(h, 12).1);
    assert!(a > 0 && b == 0, "{a} {b}");
    let shot = |h: &mut Authority| {
        let hp = h.state.health.hp;
        secret_hurt(&mut h.state, None, FOE, 400, false);
        hp - h.state.health.hp
    };
    let (a, b) = rule(&h, (13658, Mod::NullRanged, 17), shot);
    assert!(a > 0 && b == 0, "{a} {b}");
    let mut h = bare(Job::DarkKnight);
    h.state.magic.mana = 0;
    let (a, b) = rule(&h, (15965, Mod::AbsorbToMp, 1), |h| {
        hurt_player(&mut h.state, 200);
        h.state.magic.mana
    });
    assert_eq!((a, b), (0, 6));
    // The same in a round of melee.
    let (a, b) = beside(&h, SOFT, (15965, Mod::AbsorbToMp, 10), |h| {
        fight(h, 12);
        h.state.magic.mana
    });
    assert!(b > a, "{a} {b}");
    let (a, b) = rule(&h, (15093, Mod::CoverToMp, 1), |h| {
        h.state.gear_damage_to_mp(200, false);
        assert_eq!(h.state.magic.mana, 0, "not under Cover");
        h.state.gear_damage_to_mp(200, true);
        h.state.magic.mana
    });
    assert_eq!((a, b), (0, 40));
}

#[test]
fn paladin_and_warrior_abilities() {
    use crate::paladin::Ability;
    let mut h = bare(Job::Paladin);
    assert!(h.use_paladin_ability(Ability::Sentinel).unwrap());
    let (a, b) = rule(&h, (15138, Mod::SentinelEffect, 1), |h| {
        h.state.gear_taken(500, Mod::PhysicalTaken)
    });
    assert_eq!((a, b), (500, 400), "half of the whole less ten points");
    let (a, b) = beside(&h, SOFT, (15138, Mod::SentinelEffect, 5), |h| fight(h, 2).1);
    assert!(a > 0 && b == 0, "{a} {b}");
    let (a, b) = rule(&bare(Job::Paladin), (15078, Mod::RampartSeconds, 1), |h| {
        assert!(h.use_paladin_ability(Ability::Rampart).unwrap());
        let cp = h.checkpoint();
        h.restore(cp).unwrap();
        h.state.paladin.remaining(Ability::Rampart)
    });
    assert_eq!(b - a, 15 * 60);
    let mut cover = crate::paladin::State::default();
    let context = crate::paladin::UseContext {
        ready: true,
        ally: Some(1),
        ..Default::default()
    };
    assert!(cover
        .begin(h.state.career, Ability::Cover, context, Default::default())
        .is_some());
    let before = cover.remaining(Ability::Cover);
    cover.lengthen(Ability::Cover, of(16604, Mod::CoverSeconds) as u16 * 60);
    assert_eq!(cover.remaining(Ability::Cover), before + 300);
    let saved = cover.encode();
    assert_eq!(crate::paladin::State::decode(&saved).unwrap(), cover);
    let (a, b) = rule(&bare(Job::Warrior), (15072, Mod::WarcrySeconds, 1), |h| {
        let more = h
            .state
            .gear_ticks(Mod::WarcrySeconds, crate::gear_mods::LONGEST_WARCRY);
        let mut book = h.state.party_abilities;
        if !book.enabled() {
            let (c, s) = (h.state.career, &h.state);
            assert!(book
                .adopt(c, s.party_battle.physical, s.tactical.abilities, true)
                .unwrap());
        }
        assert!(book.warcry_for(0, 99, more).unwrap());
        let saved = book.encode();
        assert_eq!(crate::party_abilities::Book::decode(&saved).unwrap(), book);
        book.remaining(0)
    });
    assert_eq!(b - a, 600);
}

#[test]
fn spikes_monk_and_samurai() {
    let mut h = bare(Job::RedMage);
    assert!(send(&mut h, Command::SelectTarget(Some(FOE))));
    assert!(send(&mut h, Command::Engage));
    assert!(complete_spells::cm_apply(&mut h.state, 0, Spell::IceSpikes, 50).unwrap());
    let (a, b) = rule(&h, (15121, Mod::SpikesDamage, 1), |h| {
        let hp = h.state.practice.unwrap().enemy_hp;
        complete_spells::reflect(&mut h.state, FOE, 0, 30).unwrap();
        hp - h.state.practice.unwrap().enemy_hp
    });
    assert!(a > 0);
    assert_eq!(b, a * 120 / 100);
    // Chakra.
    let mut h = bare(Job::Monk);
    h.state.health.hp = 1;
    let chakra = Command::UseJobAbility(crate::job_abilities::Ability::Chakra);
    let (a, b) = rule(&h, (15103, Mod::ChakraPercent, 1), |h| {
        assert!(send(h, chakra));
        h.state.health.hp - 1
    });
    assert_eq!(b, a * 130 / 100);
    let _ = h.state.party_battle.traits.adopt(h.state.career, true);
    assert!(h.state.party_battle.traits.apply_virus(0, 600) > 0);
    let (a, b) = rule(&h, (15103, Mod::ChakraRemoval, 1), |h| {
        assert!(send(h, chakra));
        h.state.party_battle.traits.virus(0)
    });
    assert!(a > 0 && b == 0, "{a} {b}");
    // Counterstance.
    let (a, b) = rule(
        &bare(Job::Monk),
        (15133, Mod::CounterstanceEffect, 1),
        |h| {
            let none = gear_actions::Melee::of(&h.state, false).counter;
            assert!(send(
                h,
                Command::UseJobAbility(crate::job_abilities::Ability::Counterstance)
            ));
            (none, gear_actions::Melee::of(&h.state, false).counter)
        },
    );
    assert_eq!((a, b), ((0, 0), (0, 10)));
    // Meditate's sixth pulse.
    let mut h = bare(Job::Samurai);
    h.state.tactical.clear();
    let (a, b) = rule(&h, (15113, Mod::MeditateSeconds, 1), |h| {
        assert!(send(
            h,
            Command::UseSamuraiAbility(crate::samurai::Ability::Meditate)
        ));
        let cp = h.checkpoint();
        h.restore(cp).unwrap();
        for _ in 0..1200 {
            h.advance(1. / 60.).unwrap();
        }
        h.state.tactical.amount()
    });
    assert_eq!(b - a, 200, "{a} {b}");
    // Third Eye under Seigan.
    let answers = |gear: i32| {
        let h = bare(Job::Samurai);
        let career = h.state.career;
        let mut rng = h.state.tactical.skills;
        let mut state = crate::samurai::State::default();
        let context = crate::samurai::UseContext {
            ready: true,
            two_handed: true,
            ..Default::default()
        };
        for a in [
            crate::samurai::Ability::Seigan,
            crate::samurai::Ability::ThirdEye,
        ] {
            assert!(state
                .begin(career, a, context, Default::default())
                .is_some());
        }
        let ready = state;
        (0..400)
            .filter(|_| {
                state = ready;
                samurai_anticipate(&mut state, career, true, true, Some(gear as u8), &mut rng)
                    .counter
            })
            .count()
    };
    let (a, b) = (answers(0), answers(of(15128, Mod::EyeCounter)));
    assert!(b > a + 20, "{a} {b}");
}

fn wait(h: &mut Authority, ticks: u32) {
    for _ in 0..ticks {
        h.advance(1. / 60.).unwrap();
    }
}
/// A mage who knows a spell, facing the foe.
fn mage(job: Job, scrolls: &[crate::spellbook::Scroll]) -> Authority {
    let mut h = bare(job);
    re801_tests::with_additional(&mut h);
    for scroll in scrolls {
        if h.state.real_magic.can_learn(h.state.career, scroll.spell()) {
            re801_tests::learn(&mut h, *scroll);
        }
    }
    h.state.magic.mana = h.state.resource_caps().mp;
    assert!(send(&mut h, Command::SelectTarget(Some(FOE))));
    assert!(send(&mut h, Command::Engage));
    send(&mut h, Command::SetAutoAttack(false));
    h
}
/// Casts a spell to its end: the ticks it took, the MP it paid, and what the
/// foe lost.
fn cast(h: &mut Authority, spell: Spell) -> (u32, u16, u16) {
    let round = h.state.practice.as_mut().unwrap();
    round.enemy_hp = round.max_hp();
    let mana = h.state.magic.mana;
    assert_eq!(h.state.real_spell_blocker(spell), None, "{spell:?}");
    assert!(send(h, Command::CastReal(spell)));
    let paid = mana - h.state.magic.mana;
    let mut ticks = 0;
    while h.state.real_magic.cast().is_some() {
        // No blow of the foe's breaks it.
        let round = h.state.practice.as_mut().unwrap();
        round.interrupt_enemy_swing(200);
        wait(h, 1);
        ticks += 1;
        assert!(ticks < 2000);
    }
    let round = h.state.practice.unwrap();
    (ticks, paid, round.max_hp() - round.enemy_hp)
}

#[test]
fn casting_time_cost_and_what_a_spell_returns() {
    use crate::spellbook::Scroll;
    let h = mage(Job::BlackMage, &[Scroll::Fire, Scroll::Drain]);
    let a = given::during(&[], || cast(&mut h.clone(), Spell::Fire));
    let b = given::during(&[(Mod::FastCast, 50)], || cast(&mut h.clone(), Spell::Fire));
    assert!(b.0 * 10 <= a.0 * 6, "{a:?} {b:?}");
    let b = given::during(&[(Mod::ConserveMp, 100)], || {
        cast(&mut h.clone(), Spell::Fire)
    });
    assert!(b.1 < a.1 && b.1 > 0, "{a:?} {b:?}");
    let (a, b) = rule(&h, (11775, Mod::OccultAcumen, 5), |h| {
        h.state.tactical.clear();
        let landed = cast(h, Spell::Fire).2;
        assert!(landed > 0);
        h.state.tactical.amount()
    });
    assert!(b > a, "{a} {b}");
    let (a, b) = rule(&h, (16054, Mod::DrainAspir, 10), |h| {
        // A stream on which the Drain lands.
        for _ in 0..32 {
            let mut probe = h.clone();
            if cast(&mut probe, Spell::Drain).2 > 0 {
                break;
            }
            h.state.tactical.skills.roll(100);
        }
        cast(h, Spell::Drain).2
    });
    assert!(a > 0 && b > a, "{a} {b}");
    // A Scholar's Arts quicken the spells of their own book.
    let h = mage(Job::Scholar, &[Scroll::Stone, Scroll::Cure]);
    let ticks = |arts, spell| {
        rule(&h, (11480, Mod::GrimoireCast, 4), |h| {
            assert!(send(h, Command::UseArts(arts)));
            cast(h, spell).0
        })
    };
    let (a, b) = ticks(crate::scholar::Arts::Dark, Spell::Stone);
    assert!(b < a, "{a} {b}");
    let (a, b) = ticks(crate::scholar::Arts::Light, Spell::Stone);
    assert_eq!(a, b, "not of the Light Arts");
}

#[test]
fn the_damage_of_a_spell_by_day_critical_and_burst() {
    let h = bare(Job::BlackMage);
    let all = |h: &mut Authority, native: u16, burst: bool| -> u32 {
        (0..200)
            .map(|id| u32::from(h.state.magic_damage_on(native, FOE + id, 300, burst)))
            .sum()
    };
    let day = h.state.day_element();
    let of_day = crate::magic_hit::spell(144).unwrap().element == day;
    let (fire, blizzard) = (144, 149);
    let (native, other) = if of_day {
        (fire, blizzard)
    } else {
        (
            (140..220)
                .find(|n| crate::magic_hit::spell(*n).is_some_and(|r| r.element == day))
                .unwrap(),
            fire,
        )
    };
    let (a, b) = rule(&h, (15120, Mod::DayDamage, 1), |h| all(h, native, false));
    assert!(b > a, "{a} {b}");
    let (a, b) = rule(&h, (15120, Mod::DayDamage, 1), |h| all(h, other, false));
    assert_eq!(a, b, "another element's day");
    let (a, b) = rule(&h, (11698, Mod::MagicCritical, 5), |h| all(h, fire, false));
    assert!(b > a, "{a} {b}");
    let (b, c) = beside(
        &h,
        &[(Mod::MagicCritical, 50)],
        (11884, Mod::MagicCriticalDamage, 3),
        |h| all(h, fire, false),
    );
    assert!(c > b, "{b} {c}");
    for (m, n) in [(Mod::BurstBonus, 10), (Mod::BurstBonusUncapped, 10)] {
        let run = |g: &[(Mod, i32)], burst| given::during(g, || all(&mut h.clone(), fire, burst));
        assert!(run(&[(m, n)], true) > run(&[], true), "{m:?}");
        assert_eq!(run(&[(m, n)], false), run(&[], false), "no burst");
    }
}

#[test]
fn regen_barspells_and_enemy_spells() {
    let mut h = bare(Job::WhiteMage);
    h.state.health.hp = 100;
    assert!(h.state.real_magic.effects.apply(0, Spell::Regen));
    let (a, b) = rule(&h, (15089, Mod::RegenPotency, 1), |h| {
        tick_support_effects(&mut h.state, [0; 7]);
        for _ in 0..600 {
            tick_support_effects(&mut h.state, [0; 7]);
            h.state.clock.tick();
        }
        h.state.health.hp - 100
    });
    assert!(a > 0 && b > a, "{a} {b}");
    // Bar-element spells: evasion of their own element, and defense.
    let mut h = bare(Job::RedMage);
    let shift = |h: &mut Authority, spell: Spell| h.state.gear_evasion_shift(spell as u16, 99);
    let bar = (15119, Mod::BarspellEvasion, 3);
    let (a, b) = rule(&h, bar, |h| shift(h, Spell::Fire));
    assert_eq!(a, b, "no bar spell");
    let guard = (17077, Mod::BarspellDefense, 4);
    let blow = |h: &mut Authority| h.state.magic_def_damage(400);
    let (a, b) = rule(&h, guard, blow);
    assert_eq!(a, b, "no bar spell");
    assert!(complete_spells::cm_apply(&mut h.state, 0, Spell::Barfire, 50).unwrap());
    let (a, b) = rule(&h, bar, |h| shift(h, Spell::Fire));
    assert!(b < a, "{a} {b}");
    let (a, b) = rule(&h, bar, |h| shift(h, Spell::Blizzard));
    assert_eq!(a, b, "another element");
    let (a, b) = rule(&h, guard, blow);
    assert!(b < a, "{a} {b}");
    // A monster's spell taken as healing, or as nothing.
    use crate::monster_spells as ms;
    let mut h = bare(Job::Warrior);
    assert!(send(&mut h, Command::SelectTarget(Some(FOE))));
    assert!(send(&mut h, Command::Engage));
    h.state.health.hp = 700;
    let meet = |h: &mut Authority, spell: Spell| {
        let row = ms::Row {
            role: "test",
            spell,
            name: spell.definition().label,
            use_: ms::Use::Damage,
            percent: 100,
            ticks: 0,
            weight: 1,
        };
        let cast = ms::Cast {
            spell,
            elapsed: 0,
            target: None,
            itself: false,
            hp: 1,
            pet: None,
        };
        let round = h.state.practice.unwrap();
        for _ in 0..40 {
            let before = h.state.health.hp;
            monster_spell_actions::resolve(&mut h.state, round, 99, &row, cast).unwrap();
            if h.state.health.hp != before {
                break;
            }
            h.state.clock.tick();
        }
        i32::from(h.state.health.hp) - 700
    };
    for (id, m, spell) in [
        (18480, Mod::DarkAbsorb, Spell::Drain),
        (18476, Mod::EarthAbsorb, Spell::Stone),
        (18474, Mod::IceAbsorb, Spell::Blizzard),
        (18477, Mod::ThunderAbsorb, Spell::Thunder),
        (18478, Mod::WaterAbsorb, Spell::Water),
    ] {
        assert!(of(id, m) > 0);
        let (a, b) = rule(&h, (id, m, 50), |h| h.state.gear_absorbs(spell as u16));
        assert!(!a && b, "{m:?}");
    }
    let (a, b) = rule(&h, (18476, Mod::EarthAbsorb, 50), |h| meet(h, Spell::Stone));
    assert!(a < 0 && b > 0, "{a} {b}");
    let (a, b) = rule(&h, (18476, Mod::EarthAbsorb, 50), |h| meet(h, Spell::Water));
    assert_eq!(a, b, "another element");
    let (a, b) = rule(&h, (14646, Mod::NullMagic, 8), |h| meet(h, Spell::Stone));
    assert!(a < 0 && b == 0, "{a} {b}");
}

#[test]
fn a_status_is_refused_and_hate_is_lower() {
    use crate::friendly_afflictions::Effect as E;
    let mut h = bare(Job::Warrior);
    let _ = h.state.afflictions.adopt(h.state.career, true);
    for (m, effect) in [
        (Mod::PoisonResist, E::Poison),
        (Mod::ParalyzeResist, E::Paralyze),
        (Mod::BlindResist, E::Blind),
        (Mod::SilenceResist, E::Silence),
    ] {
        let run = |g: &[(Mod, i32)]| {
            given::during(g, || h.clone().state.apply_affliction(0, effect, 600))
        };
        assert!(run(&[]), "{m:?}");
        assert!(!run(&[(m, 100)]), "{m:?}");
    }
    let mut h = bare(Job::Warrior);
    hated(&mut h);
    assert!(send(&mut h, Command::SelectTarget(Some(FOE))));
    assert!(send(&mut h, Command::Engage));
    let hate = |g: &[(Mod, i32)]| {
        given::during(g, || {
            let mut h = h.clone();
            h.state.enmity.clear();
            enmity_damage(&mut h.state, FOE, 0, 400);
            h.state.enmity.entry(FOE, 0).unwrap()
        })
    };
    let (a, b) = (hate(&[]), hate(&[(Mod::SubtleBlow, 40)]));
    assert!(b.1 < a.1 || b.0 < a.0, "{a:?} {b:?}");
    // The four of the melee tick: each blow of the foe carries its chance.
    let mut h = bare(Job::Warrior);
    let career = h.state.career;
    let _ = h.state.party_battle.traits.adopt(career, true);
    let _ = h.state.party_battle.traits_extra.adopt(career, true);
    let ills = |h: &mut Authority| {
        let mut n = [0; 3];
        for _ in 0..60 {
            fight(h, 1);
            let p = &mut h.state.party_battle;
            n[0] += u32::from(p.traits.virus(0) > 0);
            n[1] += u32::from(p.traits_extra.petrified(0));
            n[2] += u32::from(p.traits_extra.gravity(0) > 0);
            p.traits.clear_virus(0);
            p.traits_extra.clear_petrify(0);
            p.traits_extra.clear_gravity(0);
        }
        n
    };
    let a = given::during(SOFT, || ills(&mut h.clone()));
    assert!(a.iter().sum::<u32>() > 0, "{a:?}");
    let mut all = SOFT.to_vec();
    all.extend([
        (Mod::VirusResist, 100),
        (Mod::PetrifyResist, 100),
        (Mod::GravityResist, 100),
    ]);
    let b = given::during(&all, || ills(&mut h.clone()));
    assert_eq!(b, [0; 3], "{a:?}");
}

#[test]
fn songs_are_stronger_quicker_and_sooner_again() {
    use crate::{bard_catalog::SongId, bard_music::Source};
    let h = bare(Job::Bard);
    let mut h = h;
    h.state.bard_tempo.adopt();
    let sing = |h: &mut Authority, native: u16| {
        let song = SongId::new(native).unwrap();
        let item = crate::bard_items::scroll(song).unwrap();
        assert!(h.state.inventory.add(item, 1));
        assert!(send(h, Command::LearnBardSong(song)));
        let target = match crate::bard_catalog::definition(song).target {
            crate::bard_catalog::TargetKind::FriendlySingle => {
                BardTarget::Friendly(crate::pets::Recipient::Player)
            }
            _ => BardTarget::Party,
        };
        assert_eq!(h.state.bard_song_blocker(song, target), None);
        assert!(send(h, Command::CastBardSong { song, target }));
        let cp = h.checkpoint();
        h.restore(cp).unwrap();
        let p = h.state.bard_runtime.pending(Source::Player).unwrap();
        wait(h, u32::from(p.remaining));
        let recast = h.state.bard_runtime.song_recast(Source::Player, song);
        let cp = h.checkpoint();
        h.restore(cp).unwrap();
        (p.quote.power, p.remaining, recast)
    };
    let named = |family| {
        crate::bard_catalog::SONGS
            .iter()
            .find(|d| d.family == family)
            .unwrap()
            .id
            .native()
    };
    use crate::bard_catalog::Family as F;
    for (id, m, family) in [
        (17358, Mod::Paeon, F::Paeon),
        (18833, Mod::Madrigal, F::Madrigal),
        (18834, Mod::Mambo, F::Mambo),
        (17367, Mod::March, F::March),
        (18833, Mod::Prelude, F::Prelude),
    ] {
        let (a, b) = rule(&h, (id, m, 1), |h| sing(h, named(family)));
        assert!(b.0 > a.0, "{m:?} {a:?} {b:?}");
    }
    for (id, m, family) in [
        (17366, Mod::Lullaby, F::Lullaby),
        (17855, Mod::Finale, F::Finale),
    ] {
        let (a, b) = rule(&h, (id, m, 1), |h| h.state.gear_song(family));
        assert!(a == 0 && b >= 100, "{m:?} {a:?} {b:?}");
    }
    let minuet = crate::bard_catalog::SONGS
        .iter()
        .filter(|d| d.family == F::Minuet && d.level <= 75)
        .max_by_key(|d| d.level)
        .unwrap()
        .id
        .native();
    let run = |h: &mut Authority| sing(h, minuet);
    let (a, b) = rule(&h, (14527, Mod::SongCast, 2), run);
    assert_eq!(b.1, a.1 - a.1 / 5, "{a:?} {b:?}");
    let (a, b) = rule(&h, (15474, Mod::SongRecast, 1), run);
    assert_eq!(b.2, a.2 - 180, "{a:?} {b:?}");
    let (a, b) = rule(&h, (19134, Mod::Singing, 30), run);
    assert!(b.0 > a.0, "{a:?} {b:?}");
}

#[test]
fn weapon_skills_and_their_chain() {
    use crate::weapon_skills::Id;
    let h = weapon_point_tests::warrior(weapon_point_tests::COMMANDER);
    let foe = |h: &Authority| u32::from(h.state.practice.unwrap().enemy_hp);
    // What a weapon skill does on 24 streams.
    let blows = |h: &mut Authority, id: Id| -> (u32, u32) {
        let mut out = (0, 0);
        let mut start = h.state.clone();
        for _ in 0..24 {
            h.state = start.clone();
            let before = foe(h);
            assert!(send(h, Command::UseWeaponSkill(id)));
            let lost = before - foe(h);
            out.0 += u32::from(lost > 0);
            out.1 += lost;
            start.tactical.skills.roll(100);
        }
        out
    };
    // Shield Break is of thunder.
    let thunder = (11759, Mod::ThunderTp, 4);
    let (a, b) = rule(&h, thunder, |h| blows(h, Id::ShieldBreak));
    assert!(a.0 == b.0 && b.1 > a.1, "{a:?} {b:?}");
    let (a, b) = rule(&h, (11755, Mod::FireTp, 4), |h| blows(h, Id::ShieldBreak));
    assert_eq!(a, b, "not of fire");
    let ftp = |h: &mut Authority, element| {
        let id = crate::retail_weapon_skills::rows()
            .iter()
            .find(|r| {
                r.chains
                    .iter()
                    .any(|c| crate::retail_weapon_skills::burst_elements(*c).contains(&element))
            })
            .unwrap()
            .id;
        h.state.gear_element_ftp(id, 1000)
    };
    // The Fotia pieces add to any, the Mekira head on the day's element.
    for element in crate::skillchains::Element::EVERY {
        let any = (27510, Mod::AnyTp, 1);
        assert_eq!(rule(&h, any, |h| ftp(h, element)), (100, 109));
    }
    for (id, m, element) in [
        (11758, Mod::EarthTp, crate::skillchains::Element::Earth),
        (11755, Mod::FireTp, crate::skillchains::Element::Fire),
    ] {
        assert_eq!(rule(&h, (id, m, 1), |h| ftp(h, element)), (100, 109));
    }
    let hard = [(Mod::Accuracy, -150)];
    let (a, b) = beside(&h, &hard, (15479, Mod::WeaponSkillAccuracy, 20), |h| {
        blows(h, Id::ShieldBreak)
    });
    assert!(b.0 > a.0, "{a:?} {b:?}");
    // Fencer: one hand's weapon and nothing two-handed.
    let crit = |h: &mut Authority| crate::physical::player(&h.state).critical_bonus;
    let (a, b) = rule(&h, (18534, Mod::FencerCritical, 1), crit);
    assert_eq!(a, b, "a great axe");
    let one = bare(Job::Warrior);
    let (a, b) = rule(&one, (18534, Mod::FencerCritical, 1), crit);
    assert_eq!(b, a + 1);
    // The closing chain's damage.
    let chain = |h: &mut Authority| {
        let mut start = h.state.clone();
        for _ in 0..256 {
            h.state = start.clone();
            assert!(send(h, Command::UseWeaponSkill(Id::Sturmwind)));
            for _ in 0..40 {
                h.state.tactical.normal_impact(true, 1, 240);
            }
            wait(h, 61);
            let before = foe(h);
            assert!(send(h, Command::UseWeaponSkill(Id::ShieldBreak)));
            if h.state
                .battle
                .entries()
                .iter()
                .any(|e| matches!(e.kind, crate::battle::Kind::Skillchain { .. }))
            {
                return before - foe(h);
            }
            start.tactical.skills.roll(100);
        }
        panic!("no chain");
    };
    let (a, b) = rule(&h, (11672, Mod::SkillchainDamage, 10), chain);
    assert!(b > a, "{a} {b}");
}

#[test]
fn shots_aim_repeat_and_keep_their_arrows() {
    let h = ranger_combat_tests::fixture(10);
    // Of 100 streams: the shortest and the whole aim, and the arrows spent.
    let shoot = |h: &mut Authority| {
        let mut start = h.checkpoint();
        let (mut least, mut all) = (u32::MAX, 0);
        for _ in 0..100 {
            h.restore(start.clone()).unwrap();
            assert!(send(h, Command::FireRanged));
            let aim = u32::from(h.state.ranger.channel().unwrap().aim);
            // A saved shot of these pieces loads.
            let cp = h.checkpoint();
            h.restore(cp).unwrap();
            least = least.min(aim);
            all += aim;
            start.tactical.skills.roll(100);
        }
        (least, all)
    };
    let (a, b) = rule(&h, (15028, Mod::Snapshot, 4), shoot);
    assert_eq!(b.0, a.0 * 80 / 100);
    let (a, b) = rule(&h, (15097, Mod::RapidShot, 8), shoot);
    assert!(b.1 < a.1, "{a:?} {b:?}");
    let spent = |h: &mut Authority| {
        let arrow = crate::inventory::Item::StoneArrow;
        assert!(send(h, Command::FireRanged));
        while h.state.projectile.busy() {
            wait(h, 1);
        }
        let cp = h.checkpoint();
        h.restore(cp).unwrap();
        10 - h.state.inventory.count(arrow)
    };
    let (a, b) = rule(&h, (15082, Mod::Recycle, 4), spent);
    assert_eq!((a, b), (1, 0));
}

#[test]
fn dancer_corsair_and_ninja() {
    use crate::dancer::{Flourish, Step, Waltz};
    let mut h = bare(Job::Dancer);
    h.state.tactical.weapon_skill_return(3000);
    h.state.health.hp = 10;
    let (a, b) = rule(&h, (11478, Mod::WaltzPotency, 4), |h| {
        assert!(send(h, Command::UseWaltz(Waltz::CuringWaltzII)));
        h.state.health.hp - 10
    });
    assert_eq!(b, (u32::from(a) * 120 / 100) as u16);
    let (a, b) = rule(&h, (16360, Mod::JigDuration, 1), |h| {
        assert!(send(h, Command::UseChocoboJig));
        let cp = h.checkpoint();
        h.restore(cp).unwrap();
        h.state.dancer_state.jig_remaining()
    });
    assert_eq!(u32::from(b), u32::from(a) * 125 / 100);
    h.state.health.hp = h.state.resource_caps().hp;
    assert!(send(&mut h, Command::SelectTarget(Some(FOE))));
    assert!(send(&mut h, Command::Engage));
    send(&mut h, Command::SetAutoAttack(false));
    let steps = |h: &mut Authority| {
        let mut start = h.state.clone();
        (0..60)
            .filter(|_| {
                h.state = start.clone();
                assert!(send(h, Command::UseStep(Step::Quickstep)));
                start.tactical.skills.roll(100);
                h.state.dancer_state.step().is_some()
            })
            .count()
    };
    let (a, b) = rule(&h, (11396, Mod::StepAccuracy, 8), steps);
    assert!(b > a, "{a} {b}");
    for _ in 0..40 {
        if h.state.dancer_state.finishing_moves() > 0 {
            break;
        }
        while h.state.dancer_state.step_recast() > 0 {
            wait(&mut h, 1);
        }
        h.state.health.hp = h.state.resource_caps().hp;
        h.state.tactical.weapon_skill_return(1000);
        assert!(send(&mut h, Command::UseStep(Step::Quickstep)));
    }
    // The foe is far below the player's level, so the chance is at its most:
    // the piece is set against 60 points less.
    let stuns = |n: i32| {
        given::during(&[(Mod::FlourishAccuracy, n)], || {
            let h = &mut h.clone();
            let mut start = h.state.clone();
            (0..60)
                .filter(|_| {
                    h.state = start.clone();
                    let from = h.state.battle.entries().back().map_or(0, |e| e.sequence);
                    assert!(send(h, Command::UseFlourish(Flourish::ViolentFlourish)));
                    start.tactical.skills.roll(100);
                    h.state.battle.entries().iter().any(|e| {
                        e.sequence > from
                            && matches!(
                                e.kind,
                                crate::battle::Kind::FlourishResolved { applied: true, .. }
                            )
                    })
                })
                .count()
        })
    };
    let (a, b) = (stuns(-60), stuns(-60 + of(11305, Mod::FlourishAccuracy)));
    assert!(b > a, "{a} {b}");
    // Random Deal's second ability.
    let mut h = bare(Job::Corsair);
    assert!(send(&mut h, Command::PhantomRoll(0)));
    assert!(send(&mut h, Command::SnakeEye));
    assert!(h.state.corsair_roll.snake_recast() > 0);
    let (a, b) = rule(&h, (11295, Mod::RandomDeal, 10), |h| {
        // The chance is at most one in two.
        let mut start = h.state.clone();
        (0..40)
            .filter(|_| {
                h.state = start.clone();
                assert!(send(h, Command::RandomDeal));
                start.tactical.skills.roll(100);
                h.state.corsair_roll.snake_recast() == 0
            })
            .count()
    });
    assert!(a == 0 && (8..32).contains(&b), "{a} {b}");
    // A ninjutsu's tool and its damage.
    let mut h = bare(Job::Ninja);
    h.state.ninja_available = true;
    h.state.ninja_runtime.learn(320).unwrap();
    let tool = crate::inventory::Item::Uchitake;
    assert!(h.state.inventory.add(tool, 5));
    assert!(send(&mut h, Command::SelectTarget(Some(FOE))));
    assert!(send(&mut h, Command::Engage));
    send(&mut h, Command::SetAutoAttack(false));
    let throw = |h: &mut Authority| {
        let mut start = h.state.clone();
        for _ in 0..64 {
            h.state = start.clone();
            let before = h.state.practice.unwrap().enemy_hp;
            assert!(send(h, Command::CastNinjutsu(320)));
            let left = h.state.inventory.count(tool);
            while h.state.ninja_runtime.pending().is_some() {
                let round = h.state.practice.as_mut().unwrap();
                round.interrupt_enemy_swing(200);
                wait(h, 1);
            }
            let lost = before - h.state.practice.unwrap().enemy_hp;
            if lost > 0 {
                return (left, lost);
            }
            start.tactical.skills.roll(100);
        }
        panic!("no Katon landed");
    };
    let (a, b) = rule(&h, (15114, Mod::NinjaTool, 5), throw);
    assert_eq!((a.0, b.0), (4, 5));
    let (a, b) = rule(&h, (15084, Mod::NinjutsuDamage, 6), throw);
    assert!(b.1 > a.1, "{a:?} {b:?}");
}

#[test]
fn drops_gil_steal_and_mug() {
    let mut h = bare(Job::Thief);
    let career = h.state.career;
    let _ = h.state.party_battle.traits_extra.adopt(career, true);
    let (a, b) = rule(&h, (14075, Mod::Gilfinder, 1), |h| {
        h.state.victory_gil(1000)
    });
    assert!(b > a, "{a} {b}");
    let (a, b) = rule(&h, (15107, Mod::TreasureHunter, 1), |h| {
        (0..1000u64)
            .map(|seed| {
                let rules = h.state.session_rules.hunting(h.state.gear_hunter(0));
                let (_, template) = crate::field_drops::templates().next().unwrap();
                let zone = crate::field_drops::templates().next().unwrap().0;
                let rolls = crate::field_drops::rolls(zone, template);
                crate::field_drops::chosen(rolls, rules, seed).len()
            })
            .sum::<usize>()
    });
    assert!(b > a, "{a} {b}");
    let (a, b) = rule(&h, (15107, Mod::TreasureHunter, 1), |h| {
        h.state.victory_drop_count(4)
    });
    assert_eq!(b, a + 1);
    let more = |n: i32| {
        (0..4000u64)
            .filter(|n64| crate::steal::lands(crate::zone_weather::mix(*n64), n as u8))
            .count()
    };
    assert!(more(of(15122, Mod::Steal)) > more(0) + 60);
    // The command itself, on a stream where the bare hand fails.
    use crate::steal::tests as st;
    let mut h = st::fixture(true, Some(crate::area_loot::Material::RockSalt));
    assert!(send(&mut h, Command::SelectTarget(Some(st::victim(true)))));
    let rock = crate::inventory::Item::RockSalt;
    let run = |h: &mut Authority| {
        assert!(send(h, Command::Steal));
        h.state.inventory.count(rock)
    };
    for _ in 0..64 {
        if given::during(&[], || run(&mut h.clone())) == 0 {
            break;
        }
        h.state.clock.tick();
    }
    let (a, b) = rule(&h, (15122, Mod::Steal, 20), run);
    assert_eq!((a, b), (0, 1));
}

#[test]
fn blue_breaths_shield_bash_and_absorbs() {
    let mut h = bare(Job::BlueMage);
    h.state.blue_available = true;
    assert!(send(&mut h, Command::SelectTarget(Some(FOE))));
    let named = |name| {
        (1..1000)
            .find(|n| crate::blue_catalog::by_native(*n).is_some_and(|s| s.name == name))
            .unwrap()
    };
    let (breath, other) = (named("Frost Breath"), named("Sandspin"));
    for n in [breath, other] {
        h.state.blue_book.learn(n).unwrap();
        assert!(send(&mut h, Command::SetBlueSpell(n)));
    }
    assert!(send(&mut h, Command::Engage));
    send(&mut h, Command::SetAutoAttack(false));
    h.state.magic.mana = h.state.resource_caps().mp;
    let blow = |h: &mut Authority, native: u16| {
        let mut start = h.state.clone();
        for _ in 0..64 {
            h.state = start.clone();
            let before = h.state.practice.unwrap().enemy_hp;
            assert!(send(h, Command::CastBlueMagic(native)));
            while h.state.blue_book.pending().is_some() {
                let round = h.state.practice.as_mut().unwrap();
                round.interrupt_enemy_swing(200);
                wait(h, 1);
            }
            let lost = before - h.state.practice.unwrap().enemy_hp;
            if lost > 0 {
                return lost;
            }
            start.tactical.skills.roll(100);
        }
        panic!("the spell never landed");
    };
    let gear = (11465, Mod::BreathDamage, 3);
    let (a, b) = rule(&h, gear, |h| blow(h, breath));
    assert!(b > a, "{a} {b}");
    let (a, b) = rule(&h, gear, |h| blow(h, other));
    assert_eq!(a, b, "no breath");

    let mut h = with(Job::Paladin, &[12362]);
    assert!(send(&mut h, Command::SelectTarget(Some(FOE))));
    assert!(send(&mut h, Command::Engage));
    let (a, b) = rule(&h, (15108, Mod::ShieldBash, 1), |h| {
        let before = h.state.practice.unwrap().enemy_hp;
        assert!(h
            .use_paladin_ability(crate::paladin::Ability::ShieldBash)
            .unwrap());
        before - h.state.practice.unwrap().enemy_hp
    });
    assert_eq!(b + 5, a, "the shield worn gives 15 of its own");

    use crate::dark_magic::Spell as Dark;
    const PREY: u32 = 0x01093199;
    let mut h = dark_knight_combat_tests::fixture();
    let spell = Dark::AbsorbStr;
    assert!(h.state.dark_magic.learn(h.state.career, spell));
    assert!(send(&mut h, Command::SelectTarget(Some(PREY))));
    let (a, b) = rule(&h, (15013, Mod::AbsorbSeconds, 1), |h| {
        let mut start = h.checkpoint();
        for _ in 0..64 {
            h.restore(start.clone()).unwrap();
            assert!(send(h, Command::SelectTarget(Some(PREY))));
            assert!(send(h, Command::CastDark(spell)));
            while h.state.dark_magic.cast().is_some() {
                wait(h, 1);
            }
            let left = h.state.dark_magic.stat_remaining(spell.stat().unwrap());
            if left > 0 {
                let cp = h.checkpoint();
                h.restore(cp).unwrap();
                return left;
            }
            start.tactical.skills.roll(100);
        }
        panic!("no Absorb landed");
    });
    assert_eq!(b, a + 600);
}

#[test]
fn jug_pets_and_charmed_animals() {
    use crate::beastmaster::{Ability, JugId};
    // The level a pet is called at, over a hundred streams.
    let mut h = beastmaster_tests::fixture();
    let levels = |h: &mut Authority| {
        let mut start = h.state.clone();
        (0..60)
            .map(|_| {
                h.state = start.clone();
                beastmaster_tests::call(h, JugId::CarrotBroth);
                start.tactical.skills.roll(100);
                let cp = h.checkpoint();
                h.restore(cp).unwrap();
                h.state.pets.player().level()
            })
            .min()
            .unwrap()
    };
    let (a, b) = rule(&h, (15110, Mod::JugLevel, 1), levels);
    assert_eq!(b, a + 1);
    // Reward.
    beastmaster_tests::call(&mut h, JugId::CarrotBroth);
    let food = crate::inventory::Item::PetFoodAlpha;
    assert!(h.state.inventory.add(food, 1));
    assert!(send(
        &mut h,
        Command::EquipSlot {
            slot: crate::loadout::Slot::Ammo,
            item: Some(food)
        }
    ));
    let hp = h.state.pets.player().hp();
    h.state.pets.player_mut().receive_damage(hp - 1);
    let (a, b) = rule(&h, (15140, Mod::RewardHp, 1), |h| {
        assert!(send(h, Command::UseBeastmasterAbility(Ability::Reward)));
        h.state.pets.player().hp() - 1
    });
    assert!(b > a && a > 0, "{a} {b}");
    // Charm and Tame, on a wild animal.
    let (mut h, source) = pet_foundation_tests::ambient_fixture();
    let native = beastmaster_tests::at_level(50);
    h.state.career = native.state.career;
    h.state.tactical = native.state.tactical;
    h.state.inventory = native.state.inventory;
    h.state.health.hp = h.state.resource_caps().hp;
    h.state.practice = None;
    h.state.selected_target = Some(source);
    let (a, b) = rule(&h, (15095, Mod::CharmTime, 1), |h| {
        let mut start = h.state.clone();
        for _ in 0..100 {
            h.state = start.clone();
            assert!(send(h, Command::UseBeastmasterAbility(Ability::Charm)));
            if h.state.pets.player().alive() {
                let cp = h.checkpoint();
                h.restore(cp).unwrap();
                return h.state.pets.player().lifetime();
            }
            start.tactical.skills.roll(100);
        }
        panic!("no Charm landed");
    });
    assert_eq!(b, a * 130 / 100);
    let (a, b) = rule(&h, (14658, Mod::Tame, 3), |h| {
        let mut start = h.state.clone();
        (0..60)
            .filter(|_| {
                h.state = start.clone();
                assert!(send(h, Command::UseBeastmasterAbility(Ability::Tame)));
                start.tactical.skills.roll(100);
                h.state.beastmaster.remaining(Ability::Tame) > 0
            })
            .count()
    });
    assert!(b > a, "{a} {b}");
}

#[test]
fn jumps_and_the_wyvern() {
    use crate::{dragoon::Ability, pets::Target};
    let mut h = dragoon_tests::fixture();
    dragoon_tests::call(&mut h);
    hated(&mut h);
    let enemy = h.state.practice.unwrap().opponent.npc_id();
    h.state.player = Player::new(control_position(&h.state, enemy).unwrap() + Vec3::Z * 2.);
    h.state.selected_target = Some(enemy);
    h.state.tactical.clear();
    let (a, b) = rule(&h, (18128, Mod::JumpTp, 1), |h| {
        assert!(send(h, Command::UseDragoonAbility(Ability::Jump)));
        h.state.tactical.amount()
    });
    assert!(b >= a + 50, "{a} {b}");
    enmity_damage(&mut h.state, enemy, 0, 500);
    let (a, b) = rule(&h, (15130, Mod::HighJumpEnmity, 2), |h| {
        assert!(send(h, Command::UseDragoonAbility(Ability::HighJump)));
        h.state.enmity.entry(enemy, 0).unwrap()
    });
    assert!(b.0 < a.0 || b.1 < a.1, "{a:?} {b:?}");
    // The breath a weapon skill calls for.
    let target = Target::Enemy(enemy);
    let breath = |h: &mut Authority| {
        h.state
            .pets
            .player_mut()
            .set_order(crate::pets::Order::Stay);
        h.state.pets.player_mut().grant_tp(1000);
        let master = crate::dragoon::MasterAction::WeaponSkill {
            id: crate::weapon_skills::Id::DoubleThrust,
            target,
            paid_tp: 1000,
            effective_tp: 1000,
        };
        let pet = h.state.pets.player();
        assert!(h.state.dragoon.capture_master(pet, master).is_some());
        let before = h.state.round_for_actor(enemy).unwrap().enemy_hp;
        wyvern_actions::master_completed(&mut h.state, master).unwrap();
        for _ in 0..600 {
            wait(h, 1);
            if h.state.dragoon.payment().is_none() {
                break;
            }
        }
        before - h.state.round_for_actor(enemy).unwrap().enemy_hp
    };
    let (a, b) = rule(&h, (15085, Mod::WyvernBreath, 1), |h| {
        // A breath the foe does not resist.
        let mut start = h.state.clone();
        for _ in 0..64 {
            h.state = start.clone();
            let n = breath(h);
            if n > 0 {
                return n;
            }
            start.clock.tick();
        }
        panic!("every breath was resisted");
    });
    assert!(b > a, "{a} {b}");
}

#[test]
fn summons_cost_less_and_act_sooner() {
    use crate::{summoner::Summon, summoner_pacts::Id};
    let mut h = summoner_tests::fixture();
    summoner_tests::summon(&mut h, Summon::Carbuncle);
    let target = h.state.practice.unwrap().opponent.npc_id();
    h.state.selected_target = Some(target);
    let pact = |h: &mut Authority| {
        let mana = h.state.magic.mana;
        assert!(send(h, Command::UseBloodPact(Id(513))));
        let cp = h.checkpoint();
        h.restore(cp).unwrap();
        (mana - h.state.magic.mana, h.state.summoner.rage_recast())
    };
    let (a, b) = rule(&h, (14468, Mod::PactDelay, 1), pact);
    assert_eq!((b.0, b.1), (a.0, a.1 - 300));
    let (a, b) = rule(&h, (17105, Mod::BloodBoon, 20), pact);
    assert!(b.0 <= a.0 && b.1 == a.1, "{a:?} {b:?}");
    // The dearest pact shows the return.
    let (a, b) = rule(&h, (17105, Mod::BloodBoon, 20), |h| {
        let mana = h.state.magic.mana;
        assert!(send(h, Command::UseBloodPact(Id(514))));
        mana - h.state.magic.mana
    });
    assert!(b < a, "{a} {b}");
    // Upkeep: what one pulse takes.
    let upkeep = |h: &mut Authority| {
        while h.state.summoner.perp_phase() > 1 {
            wait(h, 1);
        }
        h.state.magic.mana = 100;
        wait(h, 1);
        100 - i32::from(h.state.magic.mana)
    };
    let (a, b) = rule(&h, (14062, Mod::HalfCarbuncle, 1), upkeep);
    assert_eq!(b, (a + 1) / 2, "{a}");
    let day = |on: bool| {
        let mut h = summoner_tests::fixture();
        let element = h.state.day_element();
        let s = Summon::ALL
            .into_iter()
            .find(|s| !s.spirit() && (s.element() as u8 - 1 == element) == on)
            .unwrap();
        summoner_tests::summon(&mut h, s);
        rule(&h, (15101, Mod::DayPerpetuation, 1), upkeep)
    };
    let (a, b) = day(true);
    assert_eq!(b, a - 3);
    let (a, b) = day(false);
    assert_eq!(a, b, "another element's day");
    let a = given::during(&[], || upkeep(&mut h.clone()));
    let b = given::during(&[(Mod::Perpetuation, 2)], || upkeep(&mut h.clone()));
    assert_eq!(b, a - 2);
}

#[test]
fn fencer_makes_a_weapon_skill_stronger() {
    use crate::{inventory::Item, melee_skills::Skill};
    let mut h = weapon_point_tests::warrior(weapon_point_tests::COMMANDER);
    let career = h.state.career;
    assert!(h.state.inventory.add(Item::DarksteelAxe, 1));
    assert!(h.state.inventory.equip(Some(Item::DarksteelAxe), career));
    for _ in 0..16384 {
        if h.state.tactical.skills.effective(career, Skill::Axe) >= 200 {
            break;
        }
        h.state.tactical.skills.train(career, Skill::Axe, 75);
    }
    let id = crate::weapon_skills::Id::ALL
        .into_iter()
        .find(|id| {
            let ftp = |tp| crate::weapon_skills::ftp(*id, career, tp);
            ftp(3000) > ftp(1000) && h.state.weapon_skill_blocker(*id).is_none()
        })
        .unwrap();
    h.state.tactical.clear();
    h.state.tactical.weapon_skill_return(1000);
    let (a, b) = rule(&h, (18534, Mod::FencerTp, 20), |h| {
        let mut start = h.state.clone();
        (0..24)
            .map(|_| {
                h.state = start.clone();
                start.tactical.skills.roll(100);
                let before = h.state.practice.unwrap().enemy_hp;
                assert!(send(h, Command::UseWeaponSkill(id)));
                u32::from(before - h.state.practice.unwrap().enemy_hp)
            })
            .sum::<u32>()
    });
    assert!(b > a, "{id:?} {a} {b}");
}

#[test]
fn mug_repair_and_the_spirits_and_wyverns_own() {
    let mut h = bare(Job::Thief);
    let career = h.state.career;
    let _ = h.state.thf.adopt(career, true);
    let _ = h.state.steal.adopt(career, true);
    assert!(send(&mut h, Command::SelectTarget(Some(FOE))));
    assert!(send(&mut h, Command::Engage));
    let (a, b) = rule(&h, (15077, Mod::MugEffect, 5), |h| {
        let mut start = h.state.clone();
        for _ in 0..200 {
            h.state = start.clone();
            let before = h.state.practice.unwrap().enemy_hp;
            assert!(send(
                h,
                Command::UseThfAbility(crate::thf_toolkit::Thf::Mug)
            ));
            let lost = before - h.state.practice.unwrap().enemy_hp;
            if lost > 0 {
                return lost;
            }
            start.clock.tick();
        }
        panic!("no Mug landed");
    });
    assert!(b > a, "{a} {b}");

    let mut h = puppetmaster_actions::fixture(15);
    puppetmaster_actions::tests::activate(&mut h);
    let oil = crate::inventory::Item::decode(18731).unwrap();
    h.state.inventory.add(oil, 1);
    let career = h.state.career;
    assert!(h
        .state
        .inventory
        .equip_slot(crate::loadout::Slot::Ammo, Some(oil), career));
    h.state.pets.player_mut().receive_damage(50);
    let hp = h.state.pets.player().hp();
    let (a, b) = rule(&h, (15999, Mod::RepairPotency, 2), |h| {
        assert!(h
            .use_puppetmaster_ability(crate::puppetmaster::Ability::Repair)
            .unwrap());
        // Each pulse checks the paid oil's record too.
        for _ in 0..200 {
            puppetmaster_actions::tick(&mut h.state).unwrap();
        }
        h.state.pets.player().hp() - hp
    });
    assert!(a > 0 && b > a, "{a} {b}");

    // A spirit's clock between its casts.
    let mut h = summoner_tests::fixture();
    let enemy = h.state.practice.unwrap().opponent.npc_id();
    summoner_tests::summon(&mut h, crate::summoner::Summon::FireSpirit);
    let (a, b) = rule(&h, (15131, Mod::SpiritCast, 1), |h| {
        let target = crate::pets::Target::Enemy(enemy);
        let at = control_position(&h.state, enemy).unwrap() + Vec3::X * 1.2;
        let pet = h.state.pets.player_mut();
        pet.set_position(at, 0.);
        pet.set_target(Some(target));
        pet.set_order(crate::pets::Order::Attack);
        for _ in 0..2400 {
            avatar_actions::tick(&mut h.state).unwrap();
            let left = h.state.pets.player().recast(0);
            if left > 0 {
                return left;
            }
            h.state.pets.player_mut().tick();
        }
        panic!("the spirit cast nothing");
    });
    assert_eq!(b, a - 300);

    // The support job's traits on the wyvern.
    let mut h = dragoon_tests::fixture();
    dragoon_tests::earned_support(&mut h, Job::Warrior);
    dragoon_tests::call(&mut h);
    let (a, b) = rule(&h, (15100, Mod::WyvernTraits, 1), |h| {
        pet_actions::fighter_with_effects(&h.state, h.state.pets.player()).unwrap()
    });
    assert!(b.attack > a.attack && b.defense > a.defense, "{a:?} {b:?}");
}

#[test]
fn an_instruments_skill_strengthens_its_songs() {
    use crate::{bard_catalog::SongId, bard_gear::InstrumentKind, inventory::Item, loadout::Slot};
    for (id, m, kind) in [
        (15111, Mod::WindSkill, InstrumentKind::Wind),
        (15141, Mod::StringSkill, InstrumentKind::String),
    ] {
        let mut h = bare(Job::Bard);
        let career = h.state.career;
        let item = (17300..17400)
            .filter(|n| crate::bard_gear::instrument(*n).is_some_and(|i| i.kind == kind))
            .find_map(|n| {
                let item = Item::decode(u32::from(n)).ok()?;
                let mut bag = h.state.inventory;
                (bag.add(item, 1) && bag.equip_slot(Slot::Range, Some(item), career)).then_some(bag)
            })
            .unwrap();
        h.state.inventory = item;
        let song = SongId::new(394).unwrap(); // Valor Minuet
        let scroll = crate::bard_items::scroll(song).unwrap();
        assert!(h.state.inventory.add(scroll, 1));
        assert!(send(&mut h, Command::LearnBardSong(song)));
        let (a, b) = rule(&h, (id, m, 40), |h| {
            assert!(send(
                h,
                Command::CastBardSong {
                    song,
                    target: BardTarget::Party
                }
            ));
            let p = h
                .state
                .bard_runtime
                .pending(crate::bard_music::Source::Player)
                .unwrap();
            p.quote.power
        });
        assert!(b > a, "{m:?} {a} {b}");
    }
}

#[test]
fn a_summon_costs_less_in_the_weather_of_its_element() {
    use crate::{summoner::Summon, zone_weather};
    let mut h = summoner_tests::fixture();
    // A summon whose weather comes to the area, and that weather.
    let area = h.state.area.as_ref().unwrap().binding().area_ordinal;
    let weather = |h: &Authority| {
        zone_weather::table()
            .id_at(area, h.state.clock.ticks())
            .and_then(zone_weather::element)
    };
    let mut at = h.clone();
    let summon = (0..400)
        .find_map(|_| {
            for _ in 0..zone_weather::SLOT_TICKS {
                at.state.clock.tick();
            }
            let e = weather(&at)?;
            Summon::ALL
                .into_iter()
                .find(|s| !s.spirit() && s.element() as u8 - 1 == e)
        })
        .expect("the area has a weather of an element");
    summoner_tests::summon(&mut h, summon);
    let less = |h: &mut Authority| h.state.gear_perpetuation(h.state.pets.player());
    let gear = (15086, Mod::WeatherPerpetuation, 1);
    assert_eq!(rule(&at, gear, less), (0, 0), "no summon");
    at.state.pets = h.state.pets;
    assert_eq!(rule(&at, gear, less), (0, 3));
    while weather(&at) == Some(summon.element() as u8 - 1) {
        at.state.clock.tick();
    }
    assert_eq!(rule(&at, gear, less), (0, 0), "another weather");
}

/// An elemental staff: its own element stronger and surer, the one it is weak
/// to weaker.
#[test]
fn elemental_staves() {
    let h = bare(Job::BlackMage);
    let of = |id: u32, element: u8, m: Mod, n: i32| {
        assert_eq!(row(id).modifier(m), n, "{id}");
        given::during(&[(m, n)], || h.state.gear_spell_percent(element, 1, 0))
    };
    let base = given::during(&[], || h.state.gear_spell_percent(1, 1, 0));
    assert_eq!(of(17548, 1, Mod::IceStaff, 3), base * 115 / 100);
    assert_eq!(of(17546, 1, Mod::IceStaff, -3), base * 85 / 100);
    // Another element's spells stay as they are.
    let wind = given::during(&[], || h.state.gear_spell_percent(2, 1, 0));
    assert_eq!(of(17548, 2, Mod::IceStaff, 3), wind);
}

/// A guild's smock is a level of its craft, field clothes spare the tools.
#[test]
fn smocks_and_field_clothes() {
    use crate::crafting::Craft;
    let h = bare(Job::Warrior);
    let level = |h: &mut Authority| h.state.gear_craft(Craft::Smithing);
    assert_eq!(rule(&h, (11330, Mod::Smithing, 1), level), (0, 1));
    let other = |h: &mut Authority| h.state.gear_craft(Craft::Alchemy);
    assert_eq!(rule(&h, (11330, Mod::Smithing, 1), other), (0, 0));
    assert_eq!(row(14176).modifier(Mod::Harvesting), 73);
    let breaks = |draw| crate::helm::breaks(crate::helm::Kind::Harvesting, draw);
    assert!(breaks(32) && !breaks(33) && !breaks(32 + 7));
}

/// The killers of the crafted pieces hold back their own kind.
#[test]
fn every_killer_has_its_kind() {
    for (id, m, n) in [
        (17729, Mod::VerminKiller, 2),
        (17735, Mod::DemonKiller, 2),
        (18914, Mod::AmorphKiller, 5),
        (18914, Mod::LizardKiller, 5),
    ] {
        assert_eq!(row(id).modifier(m), n, "{id}");
    }
}

#[test]
fn a_martial_weapon_adds_its_tp_and_a_strap_quickens_the_swing() {
    use crate::{inventory::Item, loadout::Slot};
    let mut h = weapon_point_tests::warrior(weapon_point_tests::COMMANDER);
    let career = h.state.career;
    assert_eq!(h.state.weapon_tp(1500, Slot::Main), 1500);
    assert!(h.state.inventory.add(Item::MartialAxe, 1));
    assert!(h.state.inventory.equip(Some(Item::MartialAxe), career));
    assert_eq!(h.state.weapon_tp(1500, Slot::Main), 2500);
    assert_eq!(h.state.weapon_tp(2500, Slot::Main), 3000);
    let strap = crate::kept_gear::row(Item::SwordStrap).unwrap();
    assert_eq!(strap.modifier(Mod::DelayPercent), -3);
    assert!(crate::gear_mods::SWING.contains(&Mod::DelayPercent));
}
