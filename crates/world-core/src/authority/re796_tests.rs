//! re796: Geomancer and Rune Fencer as playable jobs: Indi- and Geo- auras,
//! the luopan and its abilities, runes and the resistance rule, wards,
//! effusions, Foil, the request extension page and the session-only state.
use super::*;
use crate::expansion_runtime::{Ability, Intent, Timer};
use crate::geomancy::{self, Effect};
use crate::jobs::Job;
use crate::rune_fencer::Rune;

const TARGET: u32 = 0x0107c006;

pub(super) fn send(h: &mut Authority, command: Command) -> bool {
    h.request(Request {
        sequence: h.next_sequence(),
        command,
    })
    .unwrap()
}

pub(super) fn intent(h: &mut Authority, i: Intent) -> bool {
    send(h, Command::ExpansionJob(i))
}

pub(super) fn spell(name: &str) -> u8 {
    geomancy::index_of(geomancy::by_name(name).unwrap().id).unwrap()
}

pub(super) fn wait(h: &mut Authority, ticks: u64) {
    for _ in 0..ticks {
        h.advance(1. / 60.).unwrap();
    }
}

/// The hostile fixture as an unlocked `job` at `level` (main), or with
/// `support` as its support job.
pub(super) fn expansion_at(job: Job, level: u8, support: Option<Job>) -> Authority {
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
    let xp = crate::campaign::progression()
        .unwrap()
        .threshold(level)
        .unwrap();
    career.award(xp, rules(career)).unwrap();
    if let Some(sub) = support {
        assert!(career.change_main(sub, context, rules(career)).unwrap());
        career.award(xp, rules(career)).unwrap();
        if !career.select_support(Some(job), context).unwrap() {
            let _ = career.accept_elder_memories();
            let mut bag = crate::inventory::Bag::default();
            for item in crate::support_job::ITEMS {
                assert!(bag.add(item, 1));
                let _ = career.trade_elder_memories(&mut bag);
            }
            let _ = career.observe_support_zone();
            assert!(career.select_support(Some(job), context).unwrap());
        }
    }
    cp.career = career;
    let caps = crate::resources::caps(career);
    cp.health.hp = caps.hp;
    let mut h = bard_actions::tests::hostile_fixture(75, true, true, true);
    h.restore(cp).unwrap();
    h.state.magic.mana = h.state.resource_caps().mp;
    h
}

pub(super) fn engage(h: &mut Authority) {
    assert!(send(h, Command::SelectTarget(Some(TARGET))));
    assert!(send(h, Command::Engage));
    assert!(send(h, Command::SetAutoAttack(false)));
    assert_eq!(h.state.combat_target(), Some(TARGET));
}

pub(super) fn cast(h: &mut Authority, name: &str) {
    let index = spell(name);
    let s = geomancy::spell(index).unwrap();
    assert_eq!(
        h.state.expansion_blocker(Intent::Cast(index)),
        None,
        "{name}"
    );
    let mp = h.state.magic.mana;
    assert!(intent(h, Intent::Cast(index)), "{name}");
    assert_eq!(h.state.magic.mana, mp - s.mp);
    assert!(
        !intent(h, Intent::Cast(index)),
        "{name}: busy while casting"
    );
    wait(h, s.cast_ticks() + 1);
    assert!(h.state.expansion.casting.is_none());
}

#[test]
fn indi_auras_raise_the_geomancer_and_regen_pulses() {
    let mut h = expansion_at(Job::Geomancer, 60, None);
    let before = crate::physical::player(&h.state);
    // Learned by level: Indi-Fury (34) yes, Indi-Haste (93) no.
    assert_eq!(
        h.state.expansion_blocker(Intent::Cast(spell("Indi-Haste"))),
        Some("Level too low")
    );
    cast(&mut h, "Indi-Fury");
    let aura = h.state.expansion.indi.unwrap();
    assert_eq!(aura.spell().effect, Effect::Attack);
    let skill = geomancy::skill(60);
    assert_eq!(
        aura.potency_tenths,
        geomancy::by_name("Indi-Fury")
            .unwrap()
            .potency_tenths(skill)
    );
    let after = crate::physical::player(&h.state);
    assert!(after.attack > before.attack, "{before:?} {after:?}");
    // Its recast holds the spell.
    assert_eq!(
        h.state.expansion_blocker(Intent::Cast(spell("Indi-Fury"))),
        Some("Spell not ready")
    );
    // A new Indi- spell replaces the aura; Regen pulses HP every 3 s.
    wait(&mut h, 12 * 60);
    cast(&mut h, "Indi-Regen");
    h.state.health.hp = h.state.resource_caps().hp / 2;
    let hp = h.state.health.hp;
    wait(&mut h, geomancy::PULSE_TICKS + 1);
    assert!(h.state.health.hp > hp, "regen pulsed");
    assert_eq!(
        h.state.expansion.indi.unwrap().spell().effect,
        Effect::Regen
    );
    // The aura ends after 180 s.
    wait(&mut h, geomancy::INDI_TICKS);
    assert!(h.state.expansion.indi.is_none());
    // A save holds none of it: a restore starts without auras.
    cast_after_recast(&mut h, "Indi-Fury");
    let cp = h.checkpoint();
    h.restore(cp).unwrap();
    assert_eq!(h.state.expansion, Default::default());
}

fn cast_after_recast(h: &mut Authority, name: &str) {
    let index = spell(name);
    let left = h.state.expansion_spell_recast(index);
    wait(h, left + 1);
    cast(h, name);
}

#[test]
fn a_geo_spell_places_a_luopan_that_drains_and_its_abilities_spend_it() {
    let mut h = expansion_at(Job::Geomancer, 75, None);
    // A hostile Geo- spell needs an engaged target.
    assert_eq!(
        h.state.expansion_blocker(Intent::Cast(spell("Geo-Torpor"))),
        Some("Engage a target within 20m")
    );
    engage(&mut h);
    let enemy_before = h
        .state
        .practice
        .map(|r| crate::physical::enemy(&h.state, r))
        .unwrap();
    cast(&mut h, "Geo-Torpor");
    let luopan = h.state.expansion.luopan.unwrap();
    assert_eq!(luopan.max_hp, geomancy::luopan_max_hp(75));
    assert_eq!(luopan.model(), 2851);
    let enemy_after = h
        .state
        .practice
        .map(|r| crate::physical::enemy(&h.state, r))
        .unwrap();
    assert!(
        enemy_after.evasion < enemy_before.evasion,
        "{enemy_before:?} {enemy_after:?}"
    );
    // One luopan at a time.
    assert_eq!(
        h.state
            .expansion_blocker(Intent::Cast(spell("Geo-Barrier"))),
        Some("A luopan is already placed")
    );
    // It drains level/4 every pulse; Lasting Emanation slows that.
    let hp = h.state.expansion.luopan.unwrap().hp;
    wait(&mut h, geomancy::PULSE_TICKS + 1);
    let drained = hp - h.state.expansion.luopan.unwrap().hp;
    assert_eq!(drained, geomancy::luopan_drain(75));
    assert!(intent(&mut h, Intent::Ability(Ability::LastingEmanation)));
    assert_eq!(
        h.state.expansion.luopan.unwrap().drain,
        geomancy::luopan_drain(75) - 75 / 14
    );
    // Life Cycle moves a quarter of the Geomancer's HP to the luopan.
    let hp = h.state.health.hp;
    let l = h.state.expansion.luopan.unwrap().hp;
    assert!(intent(&mut h, Intent::Ability(Ability::LifeCycle)));
    assert_eq!(h.state.health.hp, hp - hp / 4);
    assert!(h.state.expansion.luopan.unwrap().hp > l);
    // Radial Arcana spends the luopan for MP.
    h.state.magic.mana = 0;
    assert!(intent(&mut h, Intent::Ability(Ability::RadialArcana)));
    assert!(h.state.expansion.luopan.is_none());
    assert_eq!(h.state.magic.mana, 3 * 75);
    assert_eq!(
        h.state
            .expansion_blocker(Intent::Ability(Ability::FullCircle)),
        Some("That action requires a luopan")
    );
    // Full Circle returns half the cost at full HP.
    h.state.magic.mana = h.state.resource_caps().mp;
    cast_after_recast(&mut h, "Geo-Barrier");
    let cost = geomancy::by_name("Geo-Barrier").unwrap().mp;
    let l = h.state.expansion.luopan.unwrap();
    let mp = h.state.magic.mana;
    assert!(intent(&mut h, Intent::Ability(Ability::FullCircle)));
    assert_eq!(
        h.state.magic.mana,
        mp + (u32::from(cost) * u32::from(l.hp) / u32::from(l.max_hp) / 2) as u16
    );
    // Blaze of Glory: the next luopan starts at half HP and 1.5x potency.
    wait(&mut h, 12 * 60);
    assert!(intent(&mut h, Intent::Ability(Ability::BlazeOfGlory)));
    cast_after_recast(&mut h, "Geo-Barrier");
    let l = h.state.expansion.luopan.unwrap();
    assert_eq!(l.hp, l.max_hp / 2);
    let base = geomancy::by_name("Geo-Barrier")
        .unwrap()
        .potency_tenths(geomancy::skill(75));
    assert_eq!(l.aura.potency_tenths, base + base / 2);
    assert!(!h
        .state
        .expansion
        .active(Timer::BlazeOfGlory, h.state.clock.ticks()));
    // Mending Halation heals the Geomancer by 7 x level and spends it.
    h.state.health.hp = 1;
    assert!(intent(&mut h, Intent::Ability(Ability::MendingHalation)));
    assert_eq!(h.state.health.hp, 1 + 7 * 75);
    assert!(h.state.expansion.luopan.is_none());
    // Bolster doubles the Indi- aura while it lasts.
    assert!(intent(&mut h, Intent::Ability(Ability::Bolster)));
    cast_after_recast(&mut h, "Indi-Barrier");
    let p = h.state.expansion.indi.unwrap().potency_tenths;
    let auras = h.state.expansion_auras_at(h.state.player.position, false);
    assert_eq!(auras, [(Effect::Defense, p * 2)]);
}

#[test]
fn runes_feed_the_resistance_rule_and_effusions_spend_them() {
    use crate::spellbook::Spell;
    let mut h = expansion_at(Job::RuneFencer, 70, None);
    let plain = complete_spells::elemental_damage(&h.state, 0, Spell::Fire, 1000);
    assert_eq!(plain, 1000);
    // Three runes at 65+; Unda resists fire.
    for _ in 0..3 {
        assert!(intent(&mut h, Intent::Rune(Rune::Unda)));
        assert!(!intent(&mut h, Intent::Rune(Rune::Unda)), "5 s recast");
        wait(&mut h, crate::rune_fencer::RUNE_RECAST_TICKS);
    }
    assert!(intent(&mut h, Intent::Rune(Rune::Unda)));
    let now = h.state.clock.ticks();
    assert_eq!(h.state.expansion.runes(now).len(), 3);
    let power = u16::from(crate::rune_fencer::rune_power(70));
    let resisted = complete_spells::elemental_damage(&h.state, 0, Spell::Fire, 1000);
    let pct = crate::rune_fencer::resistance_percent(3 * power);
    let off = |p: u16| 1000 - (1000 * u32::from(p) / 100) as u16;
    assert_eq!(resisted, off(pct));
    assert_eq!(
        complete_spells::elemental_damage(&h.state, 0, Spell::Blizzard, 1000),
        1000,
        "Unda resists fire only"
    );
    // Vallation adds 15% per ward rune of the element.
    assert!(intent(&mut h, Intent::Ability(Ability::Vallation)));
    let warded = complete_spells::elemental_damage(&h.state, 0, Spell::Fire, 1000);
    assert_eq!(warded, off((pct + 45).min(90)));
    // Swordplay rises every pulse.
    assert!(intent(&mut h, Intent::Ability(Ability::Swordplay)));
    let start = crate::physical::player(&h.state).accuracy;
    wait(&mut h, geomancy::PULSE_TICKS * 2 + 1);
    assert!(crate::physical::player(&h.state).accuracy > start);
    // Lunge spends every rune against the engaged target.
    engage(&mut h);
    let hp = h.state.practice.unwrap().enemy_hp;
    assert!(intent(&mut h, Intent::Ability(Ability::Lunge)));
    let now = h.state.clock.ticks();
    assert!(h.state.expansion.runes(now).is_empty());
    assert!(h.state.practice.is_none_or(|r| r.enemy_hp < hp));
    assert_eq!(
        h.state.expansion_blocker(Intent::Ability(Ability::Swipe)),
        Some("Ability not ready"),
        "Swipe shares Lunge's recast"
    );
    assert_eq!(
        h.state.expansion_blocker(Intent::Ability(Ability::Gambit)),
        Some("That action requires a rune")
    );
}

#[test]
fn wards_shields_and_foil_protect_the_rune_fencer() {
    let mut h = expansion_at(Job::RuneFencer, 70, None);
    // Elemental Sforzo: no magic damage for 30 s.
    assert_eq!(paladin_actions::magic_damage(&h.state, 0, 500), {
        h.state.magic_def_damage(500)
    });
    assert!(intent(&mut h, Intent::Ability(Ability::ElementalSforzo)));
    assert_eq!(paladin_actions::magic_damage(&h.state, 0, 500), 0);
    wait(&mut h, 30 * 60 + 1);
    assert!(paladin_actions::magic_damage(&h.state, 0, 500) > 0);
    // Vivacious Pulse heals 10 + divine/2 and half the runes' attributes.
    assert!(intent(&mut h, Intent::Rune(Rune::Ignis)));
    h.state.health.hp = 1;
    assert!(intent(&mut h, Intent::Ability(Ability::VivaciousPulse)));
    let divine = crate::melee_skills::grade_cap("B", 70);
    let strength = h.state.player_attributes().0[0];
    assert_eq!(
        h.state.health.hp,
        1 + crate::rune_fencer::pulse_base(divine) + strength / 2
    );
    // Gambit marks the target and spends the runes; the mark raises the
    // player's spell damage of that element.
    engage(&mut h);
    let plain = h
        .state
        .spell_magic_atk_potency(crate::spellbook::Spell::Fire, 1000);
    assert!(intent(&mut h, Intent::Ability(Ability::Gambit)));
    assert!(h.state.expansion.runes.is_empty());
    assert!(
        h.state
            .spell_magic_atk_potency(crate::spellbook::Spell::Fire, 1000)
            > plain
    );
    // Foil (58): cast, then a monster TP move may miss.
    assert_eq!(h.state.expansion_blocker(Intent::Foil), None);
    let mp = h.state.magic.mana;
    assert!(intent(&mut h, Intent::Foil));
    assert_eq!(h.state.magic.mana, mp - crate::rune_fencer::FOIL_MP);
    wait(&mut h, crate::rune_fencer::FOIL_CAST_TICKS + 1);
    assert_eq!(h.state.expansion_foil_percent(), 15);
    assert!(h.state.expansion.active(Timer::Foil, h.state.clock.ticks()));
}

#[test]
fn a_support_rune_fencer_holds_one_rune_and_the_luopan_is_a_main_jobs() {
    let mut h = expansion_at(Job::RuneFencer, 40, Some(Job::Warrior));
    let (level, main) =
        crate::expansion_runtime::job_level(h.state.career, Job::RuneFencer).unwrap();
    assert!(!main && level <= 49, "{level}");
    for r in [Rune::Lux, Rune::Tenebrae, Rune::Ignis] {
        assert!(intent(&mut h, Intent::Rune(r)));
        wait(&mut h, crate::rune_fencer::RUNE_RECAST_TICKS);
    }
    let now = h.state.clock.ticks();
    assert_eq!(
        h.state.expansion.runes(now).len(),
        crate::rune_fencer::max_runes(level)
    );
    assert_eq!(
        h.state
            .expansion_blocker(Intent::Ability(Ability::ElementalSforzo)),
        Some("Main job only")
    );
    assert_eq!(
        h.state
            .expansion_blocker(Intent::Ability(Ability::Vallation)),
        None
    );
    let mut g = expansion_at(Job::Geomancer, 40, Some(Job::Warrior));
    assert_eq!(
        g.state.expansion_blocker(Intent::Cast(spell("Geo-Regen"))),
        Some("Geo- spells need a main Geomancer")
    );
    assert_eq!(
        g.state.expansion_blocker(Intent::Cast(spell("Indi-Regen"))),
        None
    );
    assert!(intent(&mut g, Intent::Cast(spell("Indi-Regen"))));
    wait(&mut g, 2 * 60 + 1);
    assert!(
        g.state.expansion.indi.is_some(),
        "a support Geomancer's Indi-"
    );
}

#[test]
fn the_intent_rides_request_page_one_and_older_pages_refuse_it() {
    for i in [
        Intent::Cast(spell("Geo-Frailty")),
        Intent::Ability(Ability::OneForAll),
        Intent::Rune(Rune::Gelus),
        Intent::Foil,
    ] {
        let r = Request {
            sequence: 9,
            command: Command::ExpansionJob(i),
        };
        let bytes = r.encode().unwrap();
        assert_eq!((bytes[9], bytes[10]), (0, 1));
        assert_eq!(Request::decode(&bytes).unwrap(), r);
        // A page-1 intent with a stray payload byte or an unknown opcode.
        let mut stray = bytes;
        stray[30] = 1;
        assert!(Request::decode(&stray).is_err());
        let mut unknown = bytes;
        unknown[9] = 1;
        assert!(Request::decode(&unknown).is_err());
        let mut page = bytes;
        page[10] = 2;
        assert!(Request::decode(&page).is_err());
    }
    // Page 0 is unchanged: an ordinary intent still has byte 10 zero.
    let r = Request {
        sequence: 1,
        command: Command::Attack,
    };
    assert_eq!(r.encode().unwrap()[10], 0);
}
