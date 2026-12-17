//! An action taken while engaged keeps the engagement (tester report: "any
//! action taken during combat also disengages"). Spells, job abilities,
//! weapon skills and items pause the swing at most; only Disengage (or the
//! fight ending) ends it.
use super::*;
use crate::{
    friendly_afflictions::Effect,
    inventory::Item,
    jobs::Job,
    practice::Opponent,
    spellbook::{Scroll, Spell},
};

const TARGET: u32 = 0x01093199;

fn send(h: &mut Authority, command: Command) -> bool {
    h.request(Request {
        sequence: h.next_sequence(),
        command,
    })
    .unwrap()
}
fn step(h: &mut Authority, ticks: u16) {
    for _ in 0..ticks {
        h.advance(1. / 60.).unwrap();
    }
}
fn engaged(job: Job) -> Authority {
    engage(crate::special_abilities::tests::fixture(job))
}
fn engage(mut h: Authority) -> Authority {
    let at = h
        .state
        .npcs
        .iter()
        .find(|n| n.id == TARGET)
        .unwrap()
        .position;
    h.state.player.position = at + Vec3::new(-1.2, 0., 0.);
    assert!(send(&mut h, Command::SelectTarget(Some(TARGET))));
    assert!(
        send(&mut h, Command::Engage),
        "{:?}",
        h.state.engage_blocker()
    );
    step(&mut h, 2);
    assert_eq!(h.state.auto_attack, Some(Opponent::Area(TARGET)));
    assert!(h.state.practice.is_some_and(|r| r.active()));
    h
}
/// Sends `command` as soon as the host takes it (within four seconds).
fn send_when_ready(h: &mut Authority, command: Command) -> bool {
    for _ in 0..240 {
        if send(h, command) {
            return true;
        }
        step(h, 1);
    }
    false
}
/// The engagement holds for `ticks` while the fight and the player last.
fn assert_stays_engaged(h: &mut Authority, ticks: u16, what: &str) {
    for t in 0..ticks {
        let fighting = h.state.practice.is_some_and(|r| r.active()) && h.state.health.hp > 0;
        if !fighting {
            return;
        }
        assert_eq!(
            h.state.auto_attack,
            Some(Opponent::Area(TARGET)),
            "{what} dropped the engagement after {t} ticks"
        );
        step(h, 1);
    }
}
/// Ticks until the player starts a new swing (`None`: no swing in `ticks`).
fn next_swing(h: &mut Authority, ticks: u16) -> Option<u16> {
    let mut was = h.state.practice.is_some_and(|r| r.player_swing.is_some());
    for t in 0..ticks {
        step(h, 1);
        let now = h.state.practice.is_some_and(|r| r.player_swing.is_some());
        if now && !was {
            return Some(t);
        }
        was = now;
    }
    None
}

#[test]
fn an_engaged_spell_keeps_the_engagement() {
    for spell in [Spell::Cure, Spell::Stone] {
        let mut h = crate::special_abilities::tests::fixture(Job::RedMage);
        for scroll in [Scroll::Cure, Scroll::Stone] {
            if !h.state.real_magic.knows(h.state.career, scroll.spell()) {
                assert!(h.state.inventory.add(scroll.item(), 1));
                assert!(send(&mut h, Command::LearnRealScroll(scroll)));
            }
        }
        let mut h = engage(h);
        assert!(
            send_when_ready(&mut h, Command::CastReal(spell)),
            "{spell:?}: {:?}",
            h.state.real_spell_blocker(spell)
        );
        assert_stays_engaged(&mut h, 600, &format!("{spell:?}"));
    }
}

#[test]
fn engaged_abilities_and_weapon_skills_keep_the_engagement() {
    let mut used = 0;
    for job in [Job::Monk, Job::Warrior, Job::WhiteMage] {
        let mut commands = vec![Command::Combo, Command::HeavySwing, Command::FastBlade];
        commands.extend(crate::job_abilities::Ability::EVERY.map(Command::UseJobAbility));
        commands.extend(crate::special_abilities::Ability::ALL.map(Command::UseSpecial));
        commands.extend(crate::weapon_skills::Id::ALL.map(Command::UseWeaponSkill));
        let base = engaged(job);
        for command in commands {
            let mut h = base.clone();
            h.state.tactical.weapon_skill_return(1000);
            if !send_when_ready(&mut h, command) {
                continue;
            }
            used += 1;
            assert_stays_engaged(&mut h, 600, &format!("{job:?} {command:?}"));
        }
    }
    assert!(used >= 3, "only {used} engaged actions were taken");
}

#[test]
fn an_engaged_item_keeps_the_engagement_and_the_swing_resumes() {
    let mut h = engaged(Job::Monk);
    // The medicine rules are switched on in place: their save prerequisites
    // (the additional magic chain) are not what this test is about.
    h.state.medicine_available = true;
    let career = h.state.career;
    h.state.medicine.adopt(career, true).unwrap();
    assert!(h.state.inventory.add(Item::EchoDrops, 2));
    h.state.afflictions.adopt(career, true).unwrap();
    assert!(h.state.apply_affliction(0, Effect::Silence, 900));
    h.state.afflictions.remove(0, Effect::Paralyze);
    assert!(
        send_when_ready(&mut h, Command::UseEchoDrops),
        "{:?}",
        h.state.medicine_item_blocker(Item::EchoDrops)
    );
    assert_eq!(h.state.auto_attack, Some(Opponent::Area(TARGET)));
    // No swing while the item is used or during its aftercast.
    let lock = (0..600)
        .take_while(|_| {
            let locked = h.state.medicine.locked(0);
            if locked {
                assert!(
                    h.state.practice.is_some_and(|r| r.player_swing.is_none()),
                    "swung while using an item"
                );
                step(&mut h, 1);
            }
            locked
        })
        .count();
    assert!(lock > 0 && lock < 600, "item lock lasted {lock} ticks");
    assert!(!h.state.afflictions.silenced(0));
    assert_eq!(h.state.auto_attack, Some(Opponent::Area(TARGET)));
    assert!(
        next_swing(&mut h, 600).is_some(),
        "the swing did not resume after the item"
    );
    assert_eq!(h.state.auto_attack, Some(Opponent::Area(TARGET)));
}

#[test]
fn disengage_still_ends_the_engagement() {
    let mut h = engaged(Job::Monk);
    assert!(send_when_ready(&mut h, Command::Disengage));
    step(&mut h, 2);
    assert_eq!(h.state.auto_attack, None);
    let mut h = engaged(Job::Monk);
    assert!(send_when_ready(&mut h, Command::SetAutoAttack(false)));
    step(&mut h, 2);
    assert_eq!(h.state.auto_attack, None);
}
