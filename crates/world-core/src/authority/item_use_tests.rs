//! Using items and enchantments on a real authority state
//! (`super::item_use_actions`).
use super::*;
use crate::{
    item_uses::{self as uses, TICKS},
    loadout::Slot,
};

fn fresh() -> Authority {
    let mut h = gear_tests::bare(crate::jobs::Job::RedMage);
    adopt(&mut h);
    h
}
/// The magic a full installation has.
fn adopt(h: &mut Authority) {
    let s = h.state.as_mut();
    let career = s.career;
    let _ = s.afflictions.adopt(career, true);
    let _ = s.party_battle.absorption.adopt(career, true);
    let _ = s.party_battle.adopt_additional();
    re801_tests::with_additional(h);
}
fn give(h: &mut Authority, id: u16, n: u16) {
    assert!(h.state.as_mut().craft_give(id, n), "{id}");
}
fn send(h: &mut Authority, item: u16) -> bool {
    let bytes = Request {
        sequence: h.next_sequence(),
        command: Command::Craft(CraftIntent::Use(item)),
    }
    .encode()
    .unwrap();
    h.receive(&bytes).unwrap()
}
fn run(h: &mut Authority, ticks: u32) {
    for _ in 0..ticks {
        h.advance(1. / 60.).unwrap();
    }
}
fn lines(h: &Authority) -> Vec<String> {
    let entries = h.state.battle.entries();
    entries.iter().map(|e| e.kind.line()).collect()
}
/// Start a use and see it through.
fn consume(h: &mut Authority, item: u16) {
    assert_eq!(h.state.use_blocker(item), None, "{item}");
    assert!(send(h, item));
    run(h, uses::row(item).unwrap().cast + 1);
    assert!(!h.state.item_run.busy());
}

#[test]
fn a_strength_potion_takes_its_time_and_medicates() {
    use crate::attributes::Attribute::Strength;
    let mut h = fresh();
    assert_eq!(h.state.use_blocker(4199), Some("You have none"));
    give(&mut h, 4199, 2);
    let before = h.state.player_attributes().get(Strength);
    let cast = uses::row(4199).unwrap().cast;
    assert!(send(&mut h, 4199));
    run(&mut h, cast - 2);
    // Nothing yet, and nothing else can be started.
    assert_eq!(h.state.craft_held(4199), 2);
    assert!(!send(&mut h, 4199));
    run(&mut h, 3);
    assert_eq!(h.state.craft_held(4199), 1);
    assert_eq!(h.state.player_attributes().get(Strength), before + 7);
    assert!(h.state.item_uses.up(80));
    assert_eq!(
        h.state.use_blocker(4199),
        Some("You are still medicated"),
        "{:?}",
        lines(&h)
    );
    // It is kept through a checkpoint, and runs out.
    let cp = h.checkpoint();
    h.restore(cp).unwrap();
    assert!(h.state.item_uses.up(80));
    run(&mut h, 180 * TICKS + 2);
    assert_eq!(h.state.player_attributes().get(Strength), before);
    assert!(lines(&h)
        .iter()
        .any(|l| l == "Your STR Boost effect wears off."));
}

#[test]
fn moving_breaks_a_use_off_and_keeps_the_item() {
    let mut h = fresh();
    give(&mut h, 4172, 1);
    assert!(send(&mut h, 4172));
    run(&mut h, 10);
    let bytes = Request {
        sequence: h.next_sequence(),
        command: Command::Input {
            movement: Vec2::new(0., 1.),
            yaw: 0.,
        },
    }
    .encode()
    .unwrap();
    h.receive(&bytes).unwrap();
    assert!(!h.state.item_run.busy());
    assert_eq!(h.state.craft_held(4172), 1);
    assert!(lines(&h).iter().any(|l| l.starts_with("You stop using")));
}

/// A powder holds the spell's effect for its own, longer time; a Reraiser
/// survives the fall it is for.
#[test]
fn powders_and_reraisers_hold_the_spells_effects_for_their_own_time() {
    use crate::complete_magic::slot;
    use crate::spellbook::Spell;
    let mut h = fresh();
    give(&mut h, 4164, 1);
    give(&mut h, 4172, 1);
    consume(&mut h, 4164);
    let up = |h: &Authority, s| {
        let effects = h.state.real_magic.additional.effects;
        effects.at(0, slot(s)).is_some()
    };
    assert!(up(&h, Spell::Invisible));
    // Twice the spell's five minutes.
    run(&mut h, 599 * TICKS);
    assert!(up(&h, Spell::Invisible));
    run(&mut h, 3 * TICKS);
    assert!(!up(&h, Spell::Invisible));
    assert_eq!(h.state.item_uses.held().count(), 0);
    consume(&mut h, 4172);
    assert!(up(&h, Spell::Reraise));
    h.state.as_mut().health.hp = 0;
    run(&mut h, 2);
    assert_eq!(h.state.item_uses.held().count(), 1);
}

#[test]
fn drinks_refresh_and_regenerate() {
    let mut h = fresh();
    give(&mut h, 4558, 1);
    give(&mut h, 4303, 1);
    consume(&mut h, 4558);
    consume(&mut h, 4303);
    let s = h.state.as_mut();
    s.health.hp = 10;
    s.magic.mana = 0;
    run(&mut h, 10 * 180);
    assert!(h.state.magic.mana >= 18, "{}", h.state.magic.mana);
    assert!(h.state.health.hp >= 46, "{}", h.state.health.hp);
}

#[test]
fn containers_open_into_their_items_and_need_room() {
    let mut h = fresh();
    give(&mut h, 4104, 1);
    let held = h.state.craft_held(4096);
    consume(&mut h, 4104);
    assert_eq!(h.state.craft_held(4096), held + 12);
    assert_eq!(h.state.craft_held(4104), 0);
}

/// A worn ring's enchantment: it is used worn, after its equip delay, loses a
/// charge, waits, and its effect ends with the ring's removal.
#[test]
fn a_ring_is_used_worn_and_its_charges_and_wait_are_kept() {
    let ring = crate::inventory::Item::decode(15558).unwrap();
    let row = uses::row(15558).unwrap();
    let mut h = fresh();
    assert!(h.state.as_mut().inventory.add(ring, 1));
    assert_eq!(h.state.use_blocker(15558), Some("Put it on first"));
    assert!(!send(&mut h, 15558));
    let career = h.state.career;
    let bag = &mut h.state.as_mut().inventory;
    assert!(bag.equip_slot(Slot::RingLeft, Some(ring), career));
    run(&mut h, 2);
    assert_eq!(
        h.state.use_blocker(15558),
        Some("Wear it a little longer first")
    );
    run(&mut h, row.equip * TICKS);
    assert_eq!(
        h.state.item_command(ring),
        Some(Command::Craft(CraftIntent::Use(15558)))
    );
    let attack = crate::physical::player(&h.state).attack;
    consume(&mut h, 15558);
    assert!(crate::physical::player(&h.state).attack > attack);
    assert_eq!(h.state.item_uses.charges_left(row), row.charges - 1);
    assert_eq!(
        h.state.use_blocker(15558),
        Some("It cannot be used again yet")
    );
    assert!(h
        .state
        .enchantment_note(15558)
        .unwrap()
        .starts_with("Charges 49/50, ready in"));
    let cp = h.checkpoint();
    h.restore(cp).unwrap();
    assert_eq!(h.state.item_uses.charges_left(row), row.charges - 1);
    // Off: the enchantment ends.
    let bag = &mut h.state.as_mut().inventory;
    assert!(bag.equip_slot(Slot::RingLeft, None, career));
    run(&mut h, 2);
    assert!(!h.state.item_uses.up(uses::ENCHANTMENT));
    assert_eq!(crate::physical::player(&h.state).attack, attack);
    // Sold: a new one is whole.
    assert!(h.state.as_mut().inventory.remove(ring, 1));
    run(&mut h, 61);
    assert_eq!(h.state.item_uses.charges_left(row), row.charges);
}

/// Every row can be started and seen through when its reasons hold, and
/// spends the item or a charge: none is held and inert.
#[test]
fn every_item_of_the_table_can_be_used() {
    for row in uses::rows() {
        // The ways there need a world area (`world_host`'s test).
        if row.acts.iter().any(|a| {
            matches!(
                a,
                uses::Act::To(_) | uses::Act::WarpHome | uses::Act::WarpOutpost
            )
        }) {
            continue;
        }
        let piece = crate::inventory::Item::decode(u32::from(row.item))
            .ok()
            .and_then(crate::kept_gear::row);
        let mut h = match piece.filter(|_| row.enchantment()) {
            None => fresh(),
            Some(r) => {
                // A job with MP, for the pieces that restore it.
                let job = [crate::jobs::Job::RedMage]
                    .into_iter()
                    .chain(crate::jobs::Job::ROSTER)
                    .find(|j| r.jobs & (1 << *j as u8) != 0)
                    .unwrap();
                let mut h = gear_tests::with(job, &[u32::from(row.item)]);
                run(&mut h, row.equip * TICKS + 1);
                h
            }
        };
        adopt(&mut h);
        let s = h.state.as_mut();
        s.health.hp = 1;
        s.magic.mana = 0;
        for act in &row.acts {
            match act {
                uses::Act::Cure { of, .. } => ail(s, of),
                uses::Act::Medicine => ail(s, &crate::meals::medicine(row.item).unwrap().cures),
                uses::Act::Digest => s.meal = crate::meals::Meal::eat(&crate::meals::foods()[0]),
                _ => {}
            }
        }
        if !row.enchantment() {
            give(&mut h, row.item, 1);
        }
        consume(&mut h, row.item);
        if row.enchantment() {
            let c = h.state.item_uses.charge(row.item);
            assert!(c.wait > 0, "{}", row.name);
        } else {
            assert_eq!(h.state.craft_held(row.item), 0, "{}", row.name);
        }
    }
}
fn ail(s: &mut State, cures: &[crate::meals::Cure]) {
    use crate::meals::Cure;
    let now = s.clock.ticks();
    for c in cures {
        match c {
            // Blind first: Silence and the rest stop no item.
            Cure::Affliction(a) => {
                assert!(s.afflictions.apply(0, *a, 6000));
                if *a == crate::friendly_afflictions::Effect::Paralyze {
                    s.afflictions.remove(0, *a);
                    s.afflictions
                        .apply(0, crate::friendly_afflictions::Effect::Poison, 6000);
                }
            }
            Cure::Status(st) => s.monster_statuses.afflict(
                0,
                crate::monster_skills::Effect::Status(*st),
                now,
                6000,
                1,
            ),
        }
    }
}
