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

/// A weapon skill waits for no part of the automatic swing or its recovery
/// (tester report), and a swing under way still lands.
#[test]
fn an_engaged_weapon_skill_never_waits_for_the_swing() {
    for job in [Job::Monk, Job::Warrior] {
        let base = engaged(job);
        let cycle = base.state.practice.unwrap().cycle_ticks;
        for t in 0..cycle {
            let mut h = base.clone();
            step(&mut h, t);
            let blocker = h.state.weapon_skill_activity_blocker();
            assert!(
                matches!(blocker, None | Some("Need 1000 TP")),
                "{job:?} tick {t}: {blocker:?}"
            );
        }
    }
    // A weapon skill lands and the engagement holds; the next waits its second.
    let mut h = engaged(Job::Monk);
    let career = h.state.career;
    for _ in 0..16_384 {
        let skill = crate::melee_skills::Skill::HandToHand;
        if h.state.tactical.skills.effective(career, skill) >= 5 {
            break;
        }
        h.state.tactical.skills.train(career, skill, 1);
    }
    while h.state.practice.unwrap().player_swing.is_none() {
        step(&mut h, 1);
    }
    h.state.tactical.weapon_skill_return(1000);
    assert_eq!(h.state.weapon_skill_activity_blocker(), None);
    let swing = h.state.practice.unwrap();
    let mut landed = Vec::new();
    for command in [
        Command::Combo,
        Command::UseWeaponSkill(crate::weapon_skills::Id::Combo),
    ] {
        let mut h = h.clone();
        if send(&mut h, command) {
            landed.push(command);
            assert_eq!(
                h.state.weapon_skill_activity_blocker(),
                Some("Weapon skill recovery")
            );
            let after = h.state.practice.unwrap();
            assert_eq!(
                (after.player_swing, after.cooldown, after.cycle_ticks),
                (swing.player_swing, swing.cooldown, swing.cycle_ticks),
                "the swing under way was cut"
            );
            assert_stays_engaged(&mut h, 300, &format!("{command:?}"));
        }
    }
    assert!(!landed.is_empty(), "no engaged Monk weapon skill went off");
}

/// A weapon skill used on a target in reach without engaging opens the
/// fight, and the player does not start swinging.
#[test]
fn a_weapon_skill_needs_no_engagement() {
    let mut h = crate::special_abilities::tests::fixture(Job::Monk);
    let at = h
        .state
        .npcs
        .iter()
        .find(|n| n.id == TARGET)
        .unwrap()
        .position;
    let career = h.state.career;
    for _ in 0..16_384 {
        let skill = crate::melee_skills::Skill::HandToHand;
        if h.state.tactical.skills.effective(career, skill) >= 5 {
            break;
        }
        h.state.tactical.skills.train(career, skill, 1);
    }
    h.state.tactical.weapon_skill_return(1000);
    h.state.player.position = at + Vec3::new(-20., 0., 0.);
    assert!(send(&mut h, Command::SelectTarget(Some(TARGET))));
    let command = [
        Command::Combo,
        Command::UseWeaponSkill(crate::weapon_skills::Id::Combo),
    ];
    // Out of reach nothing happens and no fight begins.
    for c in command {
        assert!(!send(&mut h, c));
    }
    assert!(h.state.practice.is_none());
    h.state.player.position = at + Vec3::new(-1.2, 0., 0.);
    assert!(
        command.into_iter().any(|c| send(&mut h, c)),
        "{:?}",
        h.state.weapon_skill_activity_blocker()
    );
    let round = h.state.practice.unwrap();
    assert_eq!(round.opponent, Opponent::Area(TARGET));
    assert!(h.state.tactical.amount() < 1000);
    assert_eq!(h.state.auto_attack, None);
    for _ in 0..240 {
        step(&mut h, 1);
        assert!(h.state.practice.is_none_or(|r| r.player_swing.is_none()));
    }
}

/// A Red Mage at peace, eight metres from the target, who knows Stone and
/// Dia.
fn at_peace(selected: bool) -> Authority {
    let mut h = crate::special_abilities::tests::fixture(Job::RedMage);
    for scroll in [Scroll::Stone, Scroll::Dia] {
        if !h.state.real_magic.knows(h.state.career, scroll.spell()) {
            assert!(h.state.inventory.add(scroll.item(), 1));
            assert!(send(&mut h, Command::LearnRealScroll(scroll)));
        }
    }
    let at = position(&h);
    h.state.player.position = at + Vec3::new(-8., 0., 0.);
    if selected {
        assert!(send(&mut h, Command::SelectTarget(Some(TARGET))));
    }
    h
}
fn position(h: &Authority) -> Vec3 {
    h.state
        .npcs
        .iter()
        .find(|n| n.id == TARGET)
        .unwrap()
        .position
}

/// Tester report 0.142.0-rc17: monsters turned on the caster as the cast
/// began. One turns on the caster when the spell reaches it.
#[test]
fn a_spell_rouses_its_target_when_it_lands() {
    for spell in [Spell::Stone, Spell::Dia] {
        let mut h = at_peace(true);
        let home = position(&h);
        assert!(send_when_ready(&mut h, Command::CastReal(spell)));
        let mut casting = 0;
        while h.state.real_magic.cast().is_some() {
            assert!(h.state.aggro.unaware(TARGET), "{spell:?}");
            assert_eq!(position(&h), home, "{spell:?}: it does not come yet");
            assert!(!h.state.aggro.unaware(TARGET + 1));
            let round = h.state.practice.unwrap();
            assert_eq!((round.enemy_hp, round.enemy_swing), (round.max_hp(), None));
            step(&mut h, 1);
            casting += 1;
            assert!(casting < 1200);
        }
        assert!(casting > 20, "{spell:?} took {casting} ticks");
        assert!(!h.state.aggro.unaware(TARGET));
        assert!(h.state.practice.is_some_and(|r| r.active()));
        step(&mut h, 60);
        assert!(
            position(&h).distance(h.state.player.position) < 7.9,
            "{spell:?}: it comes for the caster"
        );
    }
}

/// Tester report: MP went when casting began. It is spent when the spell
/// completes, and an interrupted one costs nothing.
#[test]
fn mp_is_spent_when_the_spell_completes() {
    for interrupted in [false, true] {
        let mut h = at_peace(true);
        let full = h.state.mana();
        let cost = h.state.real_magic.definition(Spell::Stone).mp;
        assert!(cost > 0);
        assert!(send_when_ready(&mut h, Command::CastReal(Spell::Stone)));
        let mut ticks = 0;
        while h.state.real_magic.cast().is_some() {
            assert_eq!(h.state.mana(), full, "casting");
            if interrupted && ticks == 10 {
                h.state.real_magic.interrupt();
            }
            step(&mut h, 1);
            ticks += 1;
            assert!(ticks < 1200);
        }
        step(&mut h, 1);
        let spent = if interrupted { 0 } else { cost };
        assert_eq!(h.state.mana(), full - spent);
        assert_eq!(h.state.magic.mana, full - spent);
    }
}

#[test]
fn an_interrupted_spell_leaves_its_target_at_peace() {
    for engaged in [false, true] {
        let mut h = at_peace(true);
        if engaged {
            assert!(send(&mut h, Command::Engage));
            assert!(engage_actions::pending(&h.state).is_some());
        }
        assert!(send_when_ready(&mut h, Command::CastReal(Spell::Stone)));
        step(&mut h, 10);
        assert!(h.state.aggro.unaware(TARGET));
        h.state.real_magic.interrupt();
        step(&mut h, 2);
        assert!(!h.state.aggro.unaware(TARGET));
        assert_eq!(h.state.practice, None);
        assert!(h.state.area_combat.available(TARGET));
        assert!(!h.state.area_motion.returning(TARGET));
        assert_eq!(h.state.encounter_target_blocker(TARGET), None);
        assert_eq!(engage_actions::pending(&h.state).is_some(), engaged);
        // Saved and restored, and cast at again.
        let saved = h.checkpoint();
        h.clone().restore(saved).unwrap();
        assert!(send_when_ready(&mut h, Command::CastReal(Spell::Stone)));
        assert!(h.state.aggro.unaware(TARGET));
    }
}

/// A save made during the cast opens again; the monster fights then.
#[test]
fn a_save_during_a_cast_at_a_monster_at_peace_opens() {
    let mut h = at_peace(true);
    assert!(send_when_ready(&mut h, Command::CastReal(Spell::Stone)));
    step(&mut h, 5);
    let saved = h.checkpoint();
    let mut resumed = h.clone();
    resumed.restore(saved).unwrap();
    assert!(!resumed.state.aggro.unaware(TARGET));
    assert!(resumed.state.practice.is_some_and(|r| r.active()));
    step(&mut resumed, 120);
}

/// Tester report 0.142.0-rc17: the character went on swinging at a monster
/// behind it. The engagement stays, the swing waits until it faces it.
#[test]
fn a_fighter_facing_away_waits_with_its_swing() {
    let mut h = engaged(Job::Warrior);
    let target = Some(TARGET);
    let turn = |h: &mut Authority, away: bool| {
        let at = h
            .state
            .npcs
            .iter()
            .find(|n| Some(n.id) == target)
            .unwrap()
            .position;
        h.state.health.hp = h.state.resource_caps().hp;
        h.state.player.position = at + Vec3::new(-1.2, 0., 0.);
        h.state.player.heading =
            std::f32::consts::FRAC_PI_2 + if away { std::f32::consts::PI } else { 0. };
    };
    assert!(send(&mut h, Command::LockFacing(false)));
    // Whatever was under way ends.
    for _ in 0..120 {
        turn(&mut h, true);
        step(&mut h, 1);
    }
    let hp = h.state.practice.unwrap().enemy_hp;
    for _ in 0..600 {
        turn(&mut h, true);
        step(&mut h, 1);
        assert!(h.state.practice.unwrap().player_swing.is_none());
        assert_eq!(h.state.auto_attack, Some(Opponent::Area(TARGET)));
    }
    assert!(h.state.practice.unwrap().enemy_hp >= hp);
    turn(&mut h, true);
    assert_eq!(h.state.action_blocker(Action::Strike), Some(NOT_FACING));
    let swung = (0..600).any(|_| {
        turn(&mut h, false);
        step(&mut h, 1);
        h.state.practice.is_none_or(|r| r.player_swing.is_some())
    });
    assert!(swung, "it swings again once it faces the monster");
}

/// The run held forward.
fn run(h: &mut Authority) {
    assert!(send(
        h,
        Command::Input {
            movement: Vec2::Y,
            yaw: 0.,
        }
    ));
    step(h, 1);
    assert!(h.state.moving, "the player does not run");
}

/// Testers' report: Provoke did not happen. The host refused every job
/// ability of a running player.
#[test]
fn a_job_ability_is_used_on_the_run() {
    let mut h = crate::special_abilities::tests::fixture(Job::Warrior);
    h.state.player.position = position(&h) + Vec3::new(-8., 0., 0.);
    assert!(send(&mut h, Command::SelectTarget(Some(TARGET))));
    let command = Command::UseJobAbility(crate::job_abilities::Ability::Berserk);
    run(&mut h);
    let place = h.state.player.position;
    assert!(send(&mut h, command), "Berserk was refused on the run");
    assert_ne!(h.movement, Vec2::ZERO, "the run ended");
    assert!(h.state.moving);
    step(&mut h, 5);
    assert_ne!(h.state.player.position, place, "the player stands still");
}

/// Nor does it wait for the player's own swing, which comes again after it.
#[test]
fn a_job_ability_does_not_wait_for_the_swing() {
    let base = engaged(Job::Warrior);
    let command = Command::UseJobAbility(crate::job_abilities::Ability::Berserk);
    for elapsed in [1, 14, 16] {
        let mut h = base.clone();
        next_swing(&mut h, 600).expect("no swing");
        step(&mut h, elapsed);
        assert!(h.state.practice.unwrap().player_swing.is_some());
        assert!(send(&mut h, command), "Berserk after {elapsed} ticks");
        // A save made right after it opens.
        crate::special_abilities::tests::fixture(Job::Warrior)
            .restore(h.checkpoint())
            .unwrap();
        assert_stays_engaged(&mut h, 60, "the ability");
        // Another swing comes, unless the foe has fallen.
        let again = next_swing(&mut h, 600).is_some();
        assert!(
            again || !h.state.practice.is_some_and(|r| r.active()),
            "the swings ended"
        );
    }
}

/// A spell still needs the player to stand.
#[test]
fn a_spell_is_not_cast_on_the_run() {
    let mut h = crate::special_abilities::tests::fixture(Job::RedMage);
    let cure = Scroll::Cure;
    if !h.state.real_magic.knows(h.state.career, cure.spell()) {
        assert!(h.state.inventory.add(cure.item(), 1));
        assert!(send(&mut h, Command::LearnRealScroll(cure)));
    }
    run(&mut h);
    assert!(!send(&mut h, Command::CastReal(Spell::Cure)));
}
