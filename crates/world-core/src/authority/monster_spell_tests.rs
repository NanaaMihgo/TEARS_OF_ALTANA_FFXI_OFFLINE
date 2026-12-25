//! re723: field monster spells, melee added effects and counters.
//! Analytical flat terrain; the actor keeps West Ronfaure's catalog-bound
//! identity under the fixture name of a caster or added-effect species.
use super::*;
use crate::area::{Actor, Binding, Definition, Role};
use crate::battle::{Kind, MonsterSpellEvent, Source};

const MONSTER: u32 = 0x01064006;

fn send(h: &mut Authority, command: Command) -> bool {
    let bytes = Request {
        sequence: h.next_sequence(),
        command,
    }
    .encode()
    .unwrap();
    h.receive(&bytes).unwrap()
}

fn field(name: &str) -> Authority {
    let area = std::sync::Arc::new(
        Definition::new(
            Binding {
                scene: 71,
                area_ordinal: 100,
                entity_slot: 6820,
                entity_source: 91,
                area_source: 92,
            },
            vec![Actor {
                id: MONSTER,
                source_row: 1,
                name: name.into(),
                home: Vec3::new(4., 0., 0.),
                radius: 0.3,
                height: 1.8,
                role: Role::Hostile,
            }],
        )
        .unwrap(),
    );
    let mut h = Authority::new_area(
        CollisionWorld::new([
            [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
            [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
        ]),
        Vec2::ZERO,
        71,
        area,
    )
    .unwrap();
    let mut cp = h.checkpoint();
    cp.position = h.state.npcs[0].position + Vec3::Z * 1.2;
    cp.career = crate::jobs::Career::start_timed(crate::jobs::Job::Warrior).unwrap();
    cp.magic.mana = crate::resources::caps(cp.career).mp;
    h.restore(cp).unwrap();
    assert!(send(&mut h, Command::SelectTarget(Some(MONSTER))));
    assert!(send(&mut h, Command::Engage));
    h
}

fn spell_events(h: &Authority) -> Vec<MonsterSpellEvent> {
    h.state
        .battle
        .entries()
        .iter()
        .filter_map(|e| match e.kind {
            Kind::MonsterSpell { event, .. } => Some(event),
            _ => None,
        })
        .collect()
}

#[test]
fn a_field_caster_starts_holds_its_swing_and_resolves_a_spell() {
    let mut h = field("Yagudo Scribe");
    h.state.health.hp = 999.min(h.state.resource_caps().hp);
    // The player does not swing, so nothing interrupts the cast.
    assert!(send(&mut h, Command::SetAutoAttack(false)));
    let mut cast_at = None;
    let mut resolved = false;
    for n in 0..3600 {
        h.advance(1. / 60.).unwrap();
        if cast_at.is_none() && h.state.monster_casts.casting(MONSTER).is_some() {
            cast_at = Some(n);
            // While it casts it does not swing.
            assert!(h.state.practice.unwrap().enemy_swing.is_none());
        }
        let incoming_spell = h.state.battle.entries().iter().any(|e| {
            matches!(
                e.kind,
                Kind::Hit {
                    outgoing: false,
                    source: Source::Real(_),
                    ..
                }
            )
        });
        if incoming_spell
            || spell_events(&h).iter().any(|e| {
                matches!(
                    e,
                    MonsterSpellEvent::Resisted(_) | MonsterSpellEvent::Enfeebled { .. }
                )
            })
        {
            resolved = true;
            break;
        }
        if h.state.health.hp == 0 {
            break;
        }
    }
    let cast_at = cast_at.expect("the Scribe casts");
    assert!(cast_at >= 10 * 60, "the role's first-cast wait: {cast_at}");
    assert!(
        resolved,
        "the cast resolved: {:?}",
        h.state
            .battle
            .entries()
            .iter()
            .map(|e| (e.tick, e.kind.line()))
            .collect::<Vec<_>>()
    );
    let events = spell_events(&h);
    assert!(matches!(
        events.first(),
        Some(MonsterSpellEvent::Casting(
            crate::battle::SpellTarget::Player
        ))
    ));
    // A black caster of its level spends the spell's owned MP.
    let caster = *h.state.monster_casts.get(MONSTER).unwrap();
    let level = crate::melee_skills::foe_level(h.state.practice.unwrap());
    assert!(caster.mp < 4 * u16::from(level));
    assert_eq!(caster.uses, 1);
    // The log names the caster's spell.
    let line = h
        .state
        .battle
        .entries()
        .iter()
        .find(|e| matches!(e.kind, Kind::MonsterSpell { .. }))
        .unwrap()
        .kind
        .line();
    assert!(line.contains("starts casting"), "{line}");
}

#[test]
fn damage_interrupts_a_cast_and_casting_is_never_saved() {
    let mut h = field("Yagudo Scribe");
    h.state.health.hp = 999.min(h.state.resource_caps().hp);
    assert!(send(&mut h, Command::SetAutoAttack(false)));
    for _ in 0..3600 {
        h.advance(1. / 60.).unwrap();
        if h.state.monster_casts.casting(MONSTER).is_some() {
            break;
        }
    }
    assert!(h.state.monster_casts.casting(MONSTER).is_some());
    // A checkpoint carries no monster cast: a fresh host restored from it
    // has none and the checkpoints are equal.
    let cp = h.checkpoint();
    let mut fresh = field("Yagudo Scribe");
    fresh.restore(cp.clone()).unwrap();
    assert!(fresh.state.monster_casts.is_empty());
    assert_eq!(fresh.checkpoint(), cp);
    // Any damage taken interrupts it.
    let mut r = h.state.practice.unwrap();
    r.enemy_hp -= 1;
    h.state.practice = Some(r);
    h.advance(1. / 60.).unwrap();
    assert!(h.state.monster_casts.casting(MONSTER).is_none());
    assert!(spell_events(&h).contains(&MonsterSpellEvent::Interrupted));
}

#[test]
fn species_outside_the_table_never_cast() {
    let mut h = field("Fixture actor");
    h.state.health.hp = 999.min(h.state.resource_caps().hp);
    for _ in 0..1800 {
        h.advance(1. / 60.).unwrap();
    }
    assert!(spell_events(&h).is_empty());
    assert!(h.state.monster_casts.is_empty());
}

#[test]
fn an_added_effect_species_poisons_on_a_landed_hit() {
    let mut h = field("Bumblebee");
    h.state.health.hp = 999.min(h.state.resource_caps().hp);
    let campaign = crate::jobs::Career::start_campaign_encounters(
        crate::jobs::Job::Warrior,
        crate::campaign::Campaign::SanDoria,
    )
    .unwrap();
    h.state.afflictions.adopt(campaign, true).unwrap();
    let bee = crate::practice::Opponent::Area(MONSTER);
    let tick = h.state.clock.ticks();
    for _ in 0..64 {
        h.state.battle.push(
            tick,
            Kind::Hit {
                opponent: bee,
                outgoing: false,
                amount: 3,
                source: Source::Strike,
                braced: false,
            },
        );
    }
    super::monster_spell_actions::added_effects(&mut h.state).unwrap();
    let added = h
        .state
        .battle
        .entries()
        .iter()
        .filter(|e| {
            matches!(
                e.kind,
                Kind::AddedEffect {
                    outgoing: false,
                    ..
                }
            )
        })
        .count();
    // 64 draws at 15%: some land, not all.
    assert!((1..40).contains(&added), "{added}");
    assert!(
        h.state
            .afflictions
            .remaining(0, crate::friendly_afflictions::Effect::Poison)
            > 0
    );
    // A missed swing never inflicts it.
    let mut h = field("Bumblebee");
    let tick = h.state.clock.ticks();
    for _ in 0..64 {
        h.state.battle.push(
            tick,
            Kind::Hit {
                opponent: bee,
                outgoing: false,
                amount: 0,
                source: Source::Strike,
                braced: false,
            },
        );
    }
    super::monster_spell_actions::added_effects(&mut h.state).unwrap();
    assert!(!h
        .state
        .battle
        .entries()
        .iter()
        .any(|e| matches!(e.kind, Kind::AddedEffect { .. })));
}

#[test]
fn the_extra_hit_amounts_match_the_boolean_form() {
    let h = field("Fixture actor");
    let round = h.state.practice.unwrap();
    let strike = Some(crate::practice::Strike {
        outgoing: true,
        amount: 7,
        braced: false,
    });
    let incoming = Some(crate::practice::Strike {
        outgoing: false,
        amount: 3,
        braced: false,
    });
    let mut rng = h.state.tactical.skills;
    let mut countered = false;
    for _ in 0..64 {
        rng.roll(50);
        let (mut a, mut b) = (round, round);
        let (mut ra, mut rb) = (rng, rng);
        let flags =
            trait_strikes_with_impact(&mut a, 30, 20, 40, strike, incoming, 9, &mut ra, |_, _| {});
        let amounts = trait_strike_amounts(
            &mut b,
            (30, 0),
            (20, 0),
            40,
            strike,
            incoming,
            9,
            &mut rb,
            |_, _| {},
        );
        assert_eq!(flags, amounts.map(|n| n > 0));
        assert_eq!(a, b);
        assert_eq!(ra, rb);
        countered |= amounts[2] > 0;
    }
    assert!(countered);
}
