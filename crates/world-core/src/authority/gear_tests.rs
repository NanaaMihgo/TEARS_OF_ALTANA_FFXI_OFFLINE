//! What worn kept gear does: every effect with the piece against without.
use super::*;
use crate::{gear_mods::Mod, jobs::Job, kept_gear::Row, loadout::Slot};
pub(super) const FOE: u32 = 0x0107c006;

pub(super) fn send(h: &mut Authority, command: Command) -> bool {
    h.request(Request {
        sequence: h.next_sequence(),
        command,
    })
    .unwrap()
}
pub(super) fn row(id: u32) -> &'static Row {
    crate::kept_gear::row(crate::inventory::Item::decode(id).unwrap()).unwrap()
}
fn slot_of(r: &Row) -> Slot {
    Slot::ALL
        .into_iter()
        .find(|s| r.slots & (1 << *s as u16) != 0)
        .unwrap()
}
/// The state with the pieces worn in place of what their slots held.
pub(super) fn wear(h: &mut Authority, ids: &[u32]) {
    for id in ids {
        let r = row(*id);
        let bag = &mut h.state.inventory;
        assert!(bag.add(r.item, 1), "{}", r.name);
        assert!(
            bag.equip_slot(slot_of(r), Some(r.item), h.state.career),
            "{}",
            r.name
        );
    }
}
/// A piece outside the hands giving more than nothing of a modifier, and a
/// job that wears it.
fn giving(m: Mod, skip: impl Fn(&Row) -> bool) -> (&'static Row, Job) {
    crate::kept_gear::rows()
        .iter()
        .filter(|r| r.modifier(m) > 0 && slot_of(r) as u8 > Slot::Ammo as u8 && !skip(r))
        .find_map(|r| {
            let job = Job::ROSTER
                .into_iter()
                .find(|j| r.jobs & (1 << *j as u8) != 0)?;
            Some((r, job))
        })
        .unwrap_or_else(|| panic!("no piece gives {m:?}"))
}
pub(super) fn bare(job: Job) -> Authority {
    let mut h = post75_ability_tests::at(job, 99);
    for slot in Slot::ALL {
        let _ = h.state.inventory.equip_slot(slot, None, h.state.career);
    }
    h
}
pub(super) fn with(job: Job, ids: &[u32]) -> Authority {
    let mut h = bare(job);
    wear(&mut h, ids);
    h
}
/// Swings `rounds` times at a foe kept alive and disarmed; the events of the
/// battle log.
pub(super) fn swing(h: &mut Authority, rounds: usize) -> Vec<crate::battle::Kind> {
    swings(h, rounds).concat()
}
pub(super) fn swings(h: &mut Authority, rounds: usize) -> Vec<Vec<crate::battle::Kind>> {
    assert!(send(h, Command::SelectTarget(Some(FOE))));
    assert!(send(h, Command::Engage));
    send(h, Command::SetAutoAttack(false));
    let mut events = Vec::new();
    for _ in 0..rounds {
        let round = h.state.practice.as_mut().unwrap();
        round.enemy_hp = round.max_hp();
        h.state.health.hp = h.state.resource_caps().hp;
        h.state.practice.as_mut().unwrap().player_hp = h.state.health.hp;
        let from = h.state.battle.entries().back().map_or(0, |e| e.sequence);
        assert!(send(h, Command::Attack));
        let paid = h.state.practice.unwrap().cooldown;
        for _ in 0..=paid {
            h.advance(1. / 60.).unwrap();
        }
        events.push(
            h.state
                .battle
                .entries()
                .iter()
                .filter(|e| e.sequence > from)
                .map(|e| e.kind)
                .collect(),
        );
    }
    events
}

#[test]
fn haste_shortens_a_swing_to_a_registered_interval_and_the_round_still_validates() {
    let main = 18500; // Sparth: haste 1 percent, a great axe
    let mut h = with(Job::Warrior, &[main]);
    let own = crate::weapon_timing::cycle(h.state.career, h.state.inventory);
    let one = h.state.attack_cycle();
    assert!(one <= own);
    // Swift Belt 4, Aurum Sabatons 2.
    wear(&mut h, &[15457, 11376]);
    assert_eq!(h.state.gear(Mod::Haste), 700);
    let cycle = h.state.attack_cycle();
    assert!(cycle < one);
    let exact = i32::from(own) * 93 / 100;
    assert!((i32::from(cycle) - exact).abs() <= 6, "{cycle} {exact}");
    swing(&mut h, 1);
    assert!(send(&mut h, Command::Attack));
    let round = h.state.practice.unwrap();
    assert!(round.player_swing.is_some());
    assert_eq!(round.cycle_ticks, cycle);
    // The live checkpoint holds the full bag.
    let cp = h.checkpoint();
    h.restore(cp).unwrap();
    // The main save keeps the worn gear apart, and its round fits that bag.
    let bag = h.state.inventory;
    assert!(crate::gear_mods::round_of_kept_gear(bag, true));
    let (rest, _) = bag.split_beside();
    assert!(crate::weapon_timing::validate(&round, h.state.career, rest).is_err());
    crate::weapon_timing::validate(&round.without_kept_weapon(), h.state.career, rest).unwrap();
}
#[test]
fn haste_gear_with_an_ordinary_weapon_is_saved_as_a_finished_swing() {
    let h = with(Job::Warrior, &[15457]);
    let bag = h.state.inventory;
    assert!(bag.beside_weapon().is_none());
    assert!(crate::gear_mods::round_of_kept_gear(bag, true));
    assert!(!crate::gear_mods::round_of_kept_gear(bag, false));
    let h = with(Job::Warrior, &[]);
    assert!(!crate::gear_mods::round_of_kept_gear(
        h.state.inventory,
        true
    ));
    assert_eq!(
        h.state.attack_cycle(),
        crate::weapon_timing::cycle(h.state.career, h.state.inventory)
    );
}
#[test]
fn every_hasted_interval_is_one_a_round_takes() {
    for cycle in (60..=700).step_by(37) {
        for percent in [100, 300, 700, 1300, 2500] {
            let n = crate::gear_mods::hasted(cycle, percent);
            let one = crate::weapon_timing::nearest_registered(n, 1);
            assert!(crate::weapon_timing::valid_cycle(one), "{cycle} {percent}");
            let two = crate::weapon_timing::nearest_registered(n, 2);
            assert!(crate::hand_to_hand::pair_cycle(two), "{cycle} {percent}");
        }
    }
    // The cap of 25 percent.
    assert_eq!(crate::gear_mods::hasted(400, 9000), 300);
}
#[test]
fn accuracy_attack_and_the_rest_reach_the_fighter() {
    // Swift Belt: ATT -5, ACC 3.
    let plain = crate::physical::player(&bare(Job::Warrior).state);
    let worn = crate::physical::player(&with(Job::Warrior, &[15457]).state);
    assert_eq!(plain.attack - worn.attack, 5);
    assert_eq!(worn.accuracy - plain.accuracy, 3);
    // The skill of the weapon in hand, not another's.
    let mut axe = with(Job::Warrior, &[18500]);
    let before = crate::physical::player(&axe.state).accuracy;
    let other = crate::kept_gear::rows()
        .iter()
        .find(|r| {
            r.modifier(Mod::GreatAxe) > 0
                && r.jobs & (1 << Job::Warrior as u8) != 0
                && slot_of(r) != Slot::Main
        })
        .unwrap();
    wear(&mut axe, &[other.item as u32]);
    let after = crate::physical::player(&axe.state).accuracy;
    let own = axe.state.gear(Mod::GreatAxe) + axe.state.gear(Mod::Accuracy);
    assert!(own > 0 && after > before);
}
#[test]
fn a_weapon_with_an_additional_effect_does_it_at_its_chance() {
    let effects = |h: &mut Authority, n| {
        swing(h, n)
            .iter()
            .filter(|k| matches!(k, crate::battle::Kind::AddedEffect { outgoing: true, .. }))
            .count()
    };
    // Boreas Cesti: wind damage at every landed hit.
    let mut cesti = with(Job::Monk, &[18359]);
    assert!(effects(&mut cesti, 12) >= 4);
    let mut none = with(Job::Monk, &[]);
    assert_eq!(effects(&mut none, 12), 0);
}
#[test]
fn a_weapon_of_several_hits_lands_more_than_one() {
    use gear_actions::swing_hits;
    // The mean of the odds, by weapon.
    for (most, sum) in [(1, 100), (2, 145), (3, 190), (4, 250), (5, 310), (6, 350)] {
        let total: u32 = (0..100).map(|d| u32::from(swing_hits(most, d))).sum();
        assert_eq!(total, sum, "{most}");
        assert!((0..100).all(|d| swing_hits(most, d) <= most));
    }
    let most = |ids: &[u32]| {
        swings(&mut with(Job::WhiteMage, ids), 60)
            .iter()
            .map(|s| {
                s.iter()
                    .filter(|k| {
                        matches!(k, crate::battle::Kind::Hit { outgoing: true, amount, .. } if *amount > 0)
                    })
                    .count()
            })
            .max()
            .unwrap()
    };
    // Mercurial Pole: up to five hits a swing; Moepapa Mace: one.
    assert!((3..=5).contains(&most(&[17586])));
    assert_eq!(most(&[17069]), 1);
}
#[test]
fn the_kinds_of_additional_effect_that_run() {
    use crate::{monster_skills::Status, spellbook::Spell};
    use gear_actions::HitEffect;
    // Bolts and arrows, and the crafted weapons.
    for (id, effect) in [
        (18148, HitEffect::Down(Status::DefenseDown, 12, 60)),
        (18159, HitEffect::Down(Status::AttackDown, 12, 60)),
        (18149, HitEffect::Control(Spell::Sleep, 25)),
        (16454, HitEffect::Control(Spell::Blind, 30)),
        (16429, HitEffect::Control(Spell::Silence, 30)),
        (16431, HitEffect::Control(Spell::Stun, 5)),
    ] {
        assert_eq!(HitEffect::of(row(id)).map(|e| e.1), Some(effect), "{id}");
    }
    let of = |id| HitEffect::of(row(id));
    assert_eq!(of(18359), Some((100, HitEffect::Damage(3, 15))));
    assert_eq!(of(17510), Some((10, HitEffect::DrainHp(15))));
    assert_eq!(of(16509), Some((10, HitEffect::DrainMp(3))));
    assert_eq!(of(19160), Some((5, HitEffect::DrainTp(2))));
    assert!(matches!(of(17650), Some((10, HitEffect::Poison(_)))));
    assert_eq!(
        of(16773),
        Some((10, HitEffect::Down(Status::EvasionDown, 12, 60)))
    );
    assert_eq!(of(17069), Some((10, HitEffect::Control(Spell::Flash, 12))));
    assert_eq!(of(16944), Some((5, HitEffect::Dispel)));
    assert_eq!(of(16942), Some((10, HitEffect::Dispel)));
    assert_eq!(of(17651), Some((22, HitEffect::EnDrain)));
    assert_eq!(
        of(18161),
        Some((100, HitEffect::Bane(crate::sky::SUZAKU, 2, 180)))
    );
    // Stygian Ash hurts no one LandSandBoat names; two rows have no numbers.
    for id in [19210, 17750, 19261] {
        assert_eq!(of(id), None, "{id}");
    }
}
#[test]
fn only_a_mithra_wears_what_is_made_for_one() {
    use crate::attributes::Race;
    let gages = row(11906).item;
    assert_eq!(slot_of(row(11906)), Slot::Hands);
    for race in Race::ALL {
        assert_eq!(
            crate::gear_mods::race_allows(gages, Some(race)),
            race == Race::Mithra
        );
        assert!(crate::gear_mods::race_allows(row(15457).item, Some(race)));
    }
    let mut h = bare(Job::Warrior);
    assert!(h.state.inventory.add(gages, 1));
    let blocked = |h: &Authority| {
        h.state
            .slot_equipment_blocker(Slot::Hands, Some(gages))
            .is_some_and(|r| r.contains("race"))
    };
    let race = h.state.party_battle.race_attributes.race();
    assert_eq!(blocked(&h), race.is_some_and(|r| r != Race::Mithra));
}
#[test]
fn damage_taken_and_movement_follow_the_worn_gear() {
    let h = bare(Job::Warrior);
    assert_eq!(h.state.gear_taken(1000, Mod::PhysicalTaken), 1000);
    assert_eq!(h.state.player_pace(), 1.);
    assert_eq!(crate::gear_mods::taken(1000, -500), 950);
    assert_eq!(crate::gear_mods::taken(1000, -9000), 500);
    let (quick, job) = giving(Mod::MoveSpeed, |r| r.modifier(Mod::MoveSpeed) != 12);
    let h = with(job, &[quick.item as u32]);
    assert!((h.state.player_pace() - 1.12).abs() < 0.001);
}
#[test]
fn chances_store_tp_and_magic_read_the_worn_gear() {
    for m in [
        Mod::StoreTp,
        Mod::DoubleAttack,
        Mod::TripleAttack,
        Mod::MagicAttack,
        Mod::MagicAccuracy,
        Mod::SubtleBlow,
        Mod::RestMp,
        Mod::Refresh,
        Mod::Counter,
        Mod::Critical,
        Mod::FastCast,
        Mod::CurePotency,
        Mod::Healing,
        Mod::SpellInterruption,
    ] {
        let (r, job) = giving(m, |_| false);
        let mut h = bare(job);
        let before = (h.state.gear(m), store_tp_bonus(&h.state));
        wear(&mut h, &[r.item as u32]);
        assert_eq!(
            h.state.gear(m) - before.0,
            r.modifier(m),
            "{m:?} {}",
            r.name
        );
        let more = store_tp_bonus(&h.state) - before.1;
        assert_eq!(more, h.state.gear(Mod::StoreTp), "{}", r.name);
    }
}
#[test]
fn latent_bonuses_come_and_go_with_their_condition() {
    use crate::gear_mods::{latents, Condition};
    let mut seen = 0;
    for r in crate::kept_gear::rows() {
        let under = |m: Mod| {
            latents(r)
                .iter()
                .filter(|l| {
                    l.modifier == Some(m)
                        && l.condition == Condition::HpUnderPercent
                        && l.parameter < 100
                })
                .map(|l| l.value)
                .sum::<i32>()
        };
        for m in [
            Mod::Accuracy,
            Mod::StoreTp,
            Mod::Regen,
            Mod::TripleAttack,
            Mod::Damage,
        ] {
            let Some(job) = Job::ROSTER
                .into_iter()
                .find(|j| r.jobs & (1 << *j as u8) != 0)
                .filter(|_| under(m) != 0)
            else {
                continue;
            };
            let mut h = with(job, &[r.item as u32]);
            h.state.health.hp = h.state.resource_caps().hp;
            let full = h.state.gear(m);
            h.state.health.hp = 1;
            // The lowest threshold of all, 1 percent, may stay unmet.
            let more = h.state.gear(m) - full;
            assert!(more > 0 && more >= under(m) - 2, "{} {m:?}", r.name);
            seen += 1;
        }
    }
    assert_eq!(seen, 10);
}

#[test]
fn a_conditional_attribute_reaches_the_attributes() {
    use crate::gear_mods::{latents, Condition};
    let mut seen = 0;
    for r in crate::kept_gear::rows() {
        for (at, m) in crate::gear_mods::ATTRIBUTES.into_iter().enumerate() {
            let when = |condition| {
                latents(r)
                    .iter()
                    .filter(|l| l.modifier == Some(m) && l.condition == condition)
                    .map(|l| l.value)
                    .sum::<i32>()
            };
            let change = when(Condition::WeaponDrawn) - when(Condition::WeaponSheathed);
            let Some(job) = Job::ROSTER
                .into_iter()
                .find(|j| r.jobs & (1 << *j as u8) != 0)
                .filter(|_| change != 0)
            else {
                continue;
            };
            let mut h = with(job, &[r.item as u32]);
            h.state.auto_attack = None;
            let sheathed = h.state.player_attributes().0[at];
            h.state.auto_attack = Some(crate::practice::Opponent::Area(FOE));
            let drawn = h.state.player_attributes().0[at];
            assert_eq!(i32::from(drawn) - i32::from(sheathed), change, "{}", r.name);
            seen += 1;
        }
    }
    assert!(seen > 0);
}

/// The same reading of a character of the piece's job, without and with it.
fn both<T>(m: Mod, read: impl Fn(&mut Authority) -> T) -> (T, T) {
    let (r, job) = giving(m, |_| false);
    (read(&mut bare(job)), read(&mut with(job, &[r.item as u32])))
}
#[test]
fn the_worn_modifiers_reach_their_rules() {
    let (a, b) = both(Mod::MagicDefense, |h| h.state.magic_def_damage(5000));
    assert!(b < a, "magic defence {a} {b}");
    let (a, b) = both(Mod::MagicAccuracy, |h| player_magic_accuracy(&h.state));
    assert!(b > a, "magic accuracy {a} {b}");
    let (a, b) = both(Mod::SpellInterruption, |h| {
        interruption_resist_percent(&h.state)
    });
    assert!(b > a, "interruption {a} {b}");
    // Whole over the five pulses of ten seconds of rest.
    let (a, b) = both(Mod::RestMp, |h| {
        let mut sum = 0;
        for _ in 0..5 {
            sum += rest_mp_bonus(&h.state);
            for _ in 0..120 {
                h.state.clock.tick();
            }
        }
        sum
    });
    let (r, _) = giving(Mod::RestMp, |_| false);
    assert_eq!((a, i32::from(b)), (0, r.modifier(Mod::RestMp)));
    // Refresh and Regen over the seconds.
    let mana = |h: &mut Authority| {
        h.state.magic.mana = 0;
        for _ in 0..1800 {
            h.advance(1. / 60.).unwrap();
        }
        h.state.magic.mana
    };
    let (a, b) = both(Mod::Refresh, mana);
    assert!(b > a, "refresh {a} {b}");
    let health = |h: &mut Authority| {
        h.state.health.hp = 1;
        for _ in 0..1800 {
            h.advance(1. / 60.).unwrap();
        }
        h.state.health.hp
    };
    let (a, b) = both(Mod::Regen, health);
    assert!(b > a, "regen {a} {b}");
    // More TP a swing with Store TP: the wielded weapon and foe the same.
    let (r, job) = giving(Mod::StoreTp, |r| r.modifier(Mod::StoreTp) < 5);
    let gain = |ids: &[u32]| {
        let mut h = with(job, ids);
        let store = store_tp_bonus(&h.state);
        h.state.tactical.clear();
        let s = &mut h.state;
        samurai_normal_tp(
            (store, &mut s.tactical),
            s.samurai,
            s.career,
            true,
            50,
            240,
            0,
        );
        s.tactical.amount()
    };
    assert!(gain(&[r.item as u32]) > gain(&[]));
}

/// Worn haste and Fast Cast run a spell's recast down faster, never one of a
/// spell being cast, and the record stays readable at every tick.
#[test]
fn haste_and_fast_cast_shorten_a_recast() {
    assert_eq!(bare(Job::WhiteMage).state.spell_wait(), 100);
    for m in [Mod::Haste, Mod::FastCast] {
        let (r, job) = giving(m, |r| r.modifier(m) < 3);
        let h = with(job, &[r.item as u32]);
        let left = h.state.spell_wait();
        assert!((20..100).contains(&left), "{m:?} {left}");
        // Out of 6,000 ticks a wait of `left` percent takes that share.
        let mut wait = 6000u32;
        let mut ticks = 0;
        while wait > 0 {
            crate::ability_wait::cut(&mut wait, crate::ability_wait::extra(left, ticks));
            wait -= 1;
            ticks += 1;
        }
        assert!(ticks.abs_diff(60 * u64::from(left)) <= 2, "{ticks} {left}");
    }
    // A real cast, worn against bare: ready sooner, valid all the way.
    let (r, job) = giving(Mod::Haste, |r| {
        r.modifier(Mod::Haste) < 300 || r.jobs & (1 << Job::WhiteMage as u8) == 0
    });
    let _ = job;
    let ready = |ids: &[u32]| {
        let mut h = with(Job::WhiteMage, ids);
        let s = &mut h.state;
        s.magic.mana = s.resource_caps().mp;
        let spell = crate::spellbook::Spell::Cure;
        let scroll = crate::spellbook::Scroll::Cure;
        assert!(s.inventory.add(scroll.item(), 1));
        let mut career = s.career;
        assert!(s
            .real_magic
            .learn_scroll(&mut career, &mut s.inventory, scroll, s.journey)
            .unwrap());
        s.career = career;
        s.health.hp = 50;
        let blocker = h.state.real_spell_blocker(spell);
        assert!(send(&mut h, Command::CastReal(spell)), "{blocker:?}");
        let mut n = 0;
        while h.state.real_magic.remaining(spell) > 0 {
            h.advance(1. / 60.).unwrap();
            h.state.real_magic.validate().unwrap();
            n += 1;
            assert!(n < 5000);
        }
        n
    };
    let (bare, worn) = (ready(&[]), ready(&[r.item as u32]));
    assert!(worn < bare, "{worn} {bare}");
}

/// A bonus to the most HP or MP under a condition of the world counts while
/// it holds, and a record taken then still opens.
#[test]
fn conditional_hp_and_mp_come_and_go_and_a_record_holds() {
    use crate::gear_mods::Condition;
    // Every row but the ones of a status nobody has runs.
    for r in crate::kept_gear::rows() {
        for l in crate::gear_mods::latents(r) {
            let absent = l.condition == Condition::Status
                && crate::gear_mods::ABSENT_STATUSES.contains(&l.parameter);
            assert_eq!(l.running(), !absent && l.modifier.is_some(), "{l:?}");
        }
    }
    let ring = row(15760);
    let job = Job::ROSTER
        .into_iter()
        .find(|j| ring.jobs & (1 << *j as u8) != 0 && bare(*j).state.resource_caps().mp > 0)
        .unwrap();
    let mut h = with(job, &[15760]);
    let day = crate::clock::TICKS_PER_MINUTE * 1440;
    let at = |h: &mut Authority, n: u64| {
        h.state.clock = crate::clock::WorldClock::decode(day * n + 600).unwrap();
        h.state.resource_caps().mp
    };
    let (fire, earth) = (at(&mut h, 8), at(&mut h, 9));
    assert_eq!(fire, earth + 15);
    at(&mut h, 8);
    h.state.magic.mana = fire;
    let cp = h.checkpoint();
    assert_eq!(cp.magic.mana, earth, "a record holds the career's own");
    assert_eq!(h.state.magic.mana, fire, "the living character keeps it");
    at(&mut h, 9);
    h.state.settle_conditional_caps();
    assert_eq!(h.state.magic.mana, earth);
}

/// What the player's weapons do to a monster: evasion down is felt by the
/// hit rate, a dispel takes one boost.
#[test]
fn evasion_down_and_dispel_change_the_monster() {
    use crate::monster_skills::{Effect, Holder, Status};
    let mut h = with(Job::DarkKnight, &[16773]);
    let mut seen = false;
    for _ in 0..12 {
        seen |= swing(&mut h, 10).iter().any(|k| {
            matches!(
                k,
                crate::battle::Kind::MonsterStatus {
                    holder: Holder::Monster(FOE),
                    status: Status::EvasionDown,
                    gained: true,
                }
            )
        });
        if seen {
            break;
        }
    }
    assert!(seen, "the scythe lowers evasion");
    let mut h = bare(Job::Warrior);
    assert!(send(&mut h, Command::SelectTarget(Some(FOE))));
    assert!(send(&mut h, Command::Engage));
    let round = h.state.practice.unwrap();
    let evasion = |h: &Authority| crate::physical::enemy(&h.state, round).evasion;
    let (before, now) = (evasion(&h), h.state.clock.ticks());
    h.state
        .monster_statuses
        .weaken(FOE, Status::EvasionDown, now, 600, 12);
    assert_eq!(evasion(&h), before - 12);
    let boost = Effect::Status(Status::EvasionBoost);
    h.state.monster_statuses.buff(FOE, boost, now, 600, 30);
    assert_eq!(evasion(&h), before + 18);
    assert!(blue_actions::dispel_one(&mut h.state, FOE, 0));
    assert_eq!(
        evasion(&h),
        before - 12,
        "the boost is gone, the down stays"
    );
    assert!(!blue_actions::dispel_one(&mut h.state, FOE, 0));
}
#[test]
fn dainslaif_drains_by_intelligence() {
    use gear_actions::en_drain;
    let drains = [-20, 0, 15, 16, 30, 100].map(en_drain);
    assert_eq!(drains, [37, 40, 55, 56, 63, 72]);
    let melee = |ids: &[u32]| {
        let mut h = with(Job::DarkKnight, ids);
        assert!(send(&mut h, Command::SelectTarget(Some(FOE))));
        assert!(send(&mut h, Command::Engage));
        gear_actions::Melee::of(&h.state, false).en_drain
    };
    assert!((37..=72).contains(&melee(&[17651])));
    assert_eq!(melee(&[]), 0);
}
/// Suzaku's Sune-Ate burn who hits their wearer.
#[test]
fn worn_spikes_burn_the_attacker() {
    let r = row(12946);
    let job = Job::ROSTER
        .into_iter()
        .find(|j| r.jobs & (1 << *j as u8) != 0)
        .unwrap();
    let burns = |ids: &[u32]| {
        swing(&mut with(job, ids), 60)
            .iter()
            .filter(|k| {
                matches!(
                    k,
                    crate::battle::Kind::Hit {
                        outgoing: true,
                        source: crate::battle::Source::Real(crate::spellbook::Spell::BlazeSpikes),
                        ..
                    }
                )
            })
            .count()
    };
    assert_eq!(burns(&[]), 0);
    assert!(burns(&[12946]) > 0);
}
/// The winds of the Sky hurt their own god and no one else.
#[test]
fn a_bane_shot_hurts_its_own_god_only() {
    let mut h = bare(Job::Ranger);
    assert!(send(&mut h, Command::SelectTarget(Some(FOE))));
    assert!(send(&mut h, Command::Engage));
    let mut round = h.state.practice.unwrap();
    let wind = row(18161).item;
    let shot = crate::ranged_gear::Shot {
        range: None,
        ammo: Some(wind),
        skill: crate::melee_skills::Skill::Archery,
        class: crate::ranged_gear::Class::Bow,
        damage: 1,
        launcher_delay: 1,
        ammo_delay: 1,
        consume: Some(wind),
    };
    assert_eq!(h.state.shot_effect(shot, &mut round), None);
    round.opponent = crate::practice::Opponent::Area(crate::sky::SUZAKU);
    let mut hurt = 0;
    for _ in 0..20 {
        round.enemy_hp = round.max_hp();
        h.advance(1. / 60.).unwrap();
        hurt += usize::from(h.state.shot_effect(shot, &mut round).is_some());
    }
    assert!(hurt > 0);
}

/// An acid bolt lowers the foe's defense, a sleep bolt puts it to sleep.
#[test]
fn the_status_of_a_bolt_lands_on_its_mark() {
    let h = with(Job::Ranger, &[]);
    let hit = |id: u32| {
        let mut h = h.clone();
        assert!(send(&mut h, Command::SelectTarget(Some(FOE))));
        assert!(send(&mut h, Command::Engage));
        let mut round = h.state.practice.unwrap();
        let bolt = row(id).item;
        let shot = crate::ranged_gear::Shot {
            range: None,
            ammo: Some(bolt),
            skill: crate::melee_skills::Skill::Marksmanship,
            class: crate::ranged_gear::Class::Crossbow,
            damage: 1,
            launcher_delay: 1,
            ammo_delay: 1,
            consume: Some(bolt),
        };
        let before = crate::physical::enemy(&h.state, round).defense;
        let id = round.opponent.npc_id();
        for _ in 0..40 {
            assert_eq!(h.state.shot_effect(shot, &mut round), None);
            h.advance(1. / 60.).unwrap();
            if h.state.battle_group.controls.asleep(id) {
                return (true, false);
            }
        }
        let now = crate::physical::enemy(&h.state, round).defense;
        (false, now < before)
    };
    assert_eq!(hit(18149), (true, false));
    assert_eq!(hit(18148), (false, true));
}

/// Each weekday favours its own element.
#[test]
fn the_day_favours_its_own_element() {
    let mut h = bare(Job::BlackMage);
    let names = [
        "fire", "ice", "wind", "earth", "thunder", "water", "light", "dark",
    ];
    for (day, own) in crate::limbus_sectors::DAY_ELEMENTS.iter().enumerate() {
        let ticks = crate::clock::TICKS_PER_MINUTE * 1440 * day as u64 + 600;
        h.state.clock = crate::clock::WorldClock::decode(ticks).unwrap();
        assert_eq!(names[usize::from(h.state.day_element())], *own);
    }
}

/// Magic attack, Cure Potency and Healing skill reach the spell's numbers.
#[test]
fn magic_attack_and_cure_potency_reach_the_spell() {
    use crate::spellbook::Spell;
    let (a, b) = both(Mod::MagicAttack, |h| h.state.magic_atk_bonus_percent());
    let (r, _) = giving(Mod::MagicAttack, |_| false);
    assert_eq!(i32::from(b) - i32::from(a), r.modifier(Mod::MagicAttack));
    let (a, b) = both(Mod::CurePotency, |h| {
        h.state.spell_healing_potency(Spell::Cure, 1000)
    });
    let (r, _) = giving(Mod::CurePotency, |_| false);
    assert_eq!(
        u32::from(b),
        u32::from(a) * (100 + r.modifier(Mod::CurePotency) as u32) / 100
    );
}

/// A piece's magic evasion of an element lowers the chance to land of that
/// element's spells and of no other.
#[test]
fn element_evasion_resists_its_own_element_only() {
    use crate::spellbook::Spell;
    let spells = [
        Spell::Fire,
        Spell::Blizzard,
        Spell::Aero,
        Spell::Stone,
        Spell::Thunder,
        Spell::Water,
    ];
    for own in 0..spells.len() {
        let m = Mod::element_evasion(own as u8).unwrap();
        let alone = |r: &Row| {
            r.modifier(Mod::MagicEvasion) != 0
                || (0..spells.len())
                    .any(|o| o != own && r.modifier(Mod::element_evasion(o as u8).unwrap()) != 0)
        };
        let (r, job) = giving(m, alone);
        let h = with(job, &[r.item as u32]);
        for (at, spell) in spells.into_iter().enumerate() {
            let shift = h.state.gear_evasion_shift(spell as u16, 99);
            assert_eq!(shift < 0, at == own, "{} {spell:?} {shift}", r.name);
        }
    }
    // A shift down is a resist: fewer rolls land whole.
    let whole = |shift: i16| {
        (0..400u64)
            .filter(|t| {
                crate::campaign_magic::resistance_divisor_with_adjustment(
                    *t,
                    Spell::Fire,
                    0,
                    75,
                    75,
                    shift,
                ) == 1
            })
            .count()
    };
    assert!(whole(-30) < whole(0));
}

/// Gear's Double and Triple Attack add blows, and its killer effect counts
/// against its own family.
#[test]
fn extra_attacks_and_killers_read_the_worn_gear() {
    for m in [Mod::DoubleAttack, Mod::TripleAttack, Mod::Counter] {
        let (r, job) = giving(m, |_| false);
        let melee = gear_actions::Melee::of(&with(job, &[r.item as u32]).state, false);
        let read = match m {
            Mod::DoubleAttack => melee.double,
            Mod::TripleAttack => melee.triple,
            _ => melee.counter,
        };
        assert_eq!(i32::from(read), r.modifier(m), "{}", r.name);
        assert!(melee.strikes());
    }
    // Killers sit on weapons too: any slot, against a monster of each family.
    let foe_of = |family: &str| {
        crate::lsb_mobs::tables()
            .unwrap()
            .spawns
            .iter()
            .map(|s| s.id)
            .find(|id| crate::roe::ecosystem(*id) == Some(family))
            .unwrap()
    };
    for (m, own, other, not) in [
        (Mod::BeastKiller, "beast", "bird", Mod::BirdKiller),
        (Mod::BirdKiller, "bird", "beast", Mod::BeastKiller),
        (Mod::DragonKiller, "dragon", "beast", Mod::BeastKiller),
    ] {
        let r = crate::kept_gear::rows()
            .iter()
            .find(|r| r.modifier(m) > 0 && r.modifier(not) == 0)
            .unwrap();
        let job = Job::ROSTER
            .into_iter()
            .find(|j| r.jobs & (1 << *j as u8) != 0)
            .unwrap();
        let h = with(job, &[r.item as u32]);
        let gear = h.state.gear_killer(foe_of(own));
        assert_eq!(i32::from(gear), r.modifier(m), "{}", r.name);
        assert_eq!(h.state.gear_killer(foe_of(other)), 0, "{}", r.name);
    }
    // Some monster of every family a piece names is told apart.
    let known: std::collections::BTreeSet<&str> = crate::lsb_mobs::tables()
        .unwrap()
        .species
        .values()
        .map(|s| s.ecosystem.as_str())
        .collect();
    for f in [
        "beast", "plantoid", "aquan", "bird", "undead", "arcana", "dragon",
    ] {
        assert!(known.contains(f), "{f}: {known:?}");
    }
}

/// Every tick of a hasted round, as the live checkpoint holds it (the whole
/// bag) and as the main save does (without the kept gear, and the swing under
/// way finished): both read back.
#[test]
fn a_hasted_round_reads_back_at_every_phase() {
    use crate::inventory::Item;
    let knives = [Item::BronzeKnife, Item::BronzeKnife];
    for (job, main, weapons) in [
        (Job::Warrior, Some(18500), None),
        (Job::Ninja, None, Some(knives)),
        (Job::Monk, None, None),
        (Job::Monk, Some(18359), None),
    ] {
        let mut h = bare(job);
        wear(&mut h, &main.into_iter().collect::<Vec<_>>());
        if let Some([a, b]) = weapons {
            let c = h.state.career;
            let bag = &mut h.state.inventory;
            assert!(bag.add(a, 2));
            assert!(bag.equip_slot(Slot::Main, Some(a), c));
            assert!(bag.equip_slot(Slot::Sub, Some(b), c));
        }
        let slow = h.state.attack_cycle();
        wear(&mut h, &[15457]); // Swift Belt: 4 percent
        assert!(h.state.attack_cycle() < slow, "{job:?}");
        assert!(send(&mut h, Command::SelectTarget(Some(FOE))));
        assert!(send(&mut h, Command::Engage));
        send(&mut h, Command::SetAutoAttack(false));
        assert!(send(&mut h, Command::Attack));
        let cycle = h.state.practice.unwrap().cycle_ticks;
        for tick in 0..=cycle {
            if tick % 20 == 0 {
                let at = format!("{job:?} {main:?} {tick} of {cycle}");
                let live = h.checkpoint();
                let mut again = h.clone();
                again
                    .restore(live.clone())
                    .unwrap_or_else(|e| panic!("{at}: {e}"));
                let mut saved = live;
                let round = saved.practice.unwrap();
                if crate::gear_mods::round_of_kept_gear(
                    saved.inventory,
                    round.player_swing.is_some(),
                ) {
                    saved.practice = Some(round.without_kept_weapon());
                    saved
                        .bard_tempo
                        .retire(crate::bard_tempo::Channel::PlayerMelee);
                }
                saved.inventory = saved.inventory.split_beside().0;
                saved.health.hp = saved.health.hp.min(100);
                saved.practice.as_mut().unwrap().player_hp = saved.health.hp;
                saved.magic.mana = 0;
                again
                    .restore(saved)
                    .unwrap_or_else(|e| panic!("saved, {at}: {e}"));
            }
            h.advance(1. / 60.).unwrap();
        }
    }
}
/// Fast Cast, the Red Mage's trait and gear's, shortens the cast, and the
/// time the cast bar runs to is the time it takes.
#[test]
fn fast_cast_shortens_the_cast_and_what_its_bar_shows() {
    use crate::spellbook::{Scroll, Spell};
    let (r, _) = giving(Mod::FastCast, |r| {
        r.modifier(Mod::FastCast) < 5 || r.jobs & (1 << Job::RedMage as u8) == 0
    });
    let cast = |job: Job, ids: &[u32]| {
        let mut h = with(job, ids);
        let s = &mut h.state;
        s.magic.mana = s.resource_caps().mp;
        assert!(s.inventory.add(Scroll::Cure.item(), 1));
        let mut career = s.career;
        assert!(s
            .real_magic
            .learn_scroll(&mut career, &mut s.inventory, Scroll::Cure, s.journey)
            .unwrap());
        s.career = career;
        s.health.hp = 50;
        let career = s.career;
        s.party_battle.traits_extra.adopt(career, true).unwrap();
        let blocker = h.state.real_spell_blocker(Spell::Cure);
        assert!(send(&mut h, Command::CastReal(Spell::Cure)), "{blocker:?}");
        let shown = h.state.real_cast_ticks().unwrap();
        let mut n = 0;
        while h.state.real_magic.cast().is_some() {
            h.advance(1. / 60.).unwrap();
            n += 1;
            assert!(n < 5000);
        }
        (shown, n)
    };
    let whole = Spell::Cure.definition().casting_ticks;
    let (shown, took) = cast(Job::WhiteMage, &[]);
    assert_eq!((shown, took), (whole, whole));
    let (shown, took) = cast(Job::RedMage, &[]);
    assert_eq!(shown, took);
    assert!(took < whole, "the trait: {took} of {whole}");
    let (geared, took_geared) = cast(Job::RedMage, &[r.item as u32]);
    assert_eq!(geared, took_geared);
    assert!(took_geared < took, "{}: {took_geared} {took}", r.name);
}
