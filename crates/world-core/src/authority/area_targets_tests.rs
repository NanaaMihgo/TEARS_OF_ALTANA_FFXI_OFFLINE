//! Whom the party's area moves reach (`area_targets`): West Ronfaure's field
//! spawns on a flat floor.
use super::{
    aggro_tests::{field, fighting},
    *,
};
use crate::{
    area::{Definition, Role},
    session_rules::Rules,
    spellbook::Spell,
};

/// The one fought, an idle one beside it, and one too far from both.
const MAIN: u32 = 0x0106_4084;
const NEAR: u32 = 0x0106_4087;
const FAR: u32 = 0x0106_408a;
/// A person standing among them.
const PERSON: u32 = 0x0106_4009;

fn camp() -> Authority {
    let mut h = field(
        30,
        &[
            (MAIN, "Orcish Fodder", Vec3::new(0., 0., -4.)),
            (NEAR, "Orcish Fodder", Vec3::new(2., 0., -6.)),
            (FAR, "Orcish Fodder", Vec3::new(0., 0., -40.)),
            (PERSON, "Wild Rabbit", Vec3::new(-2., 0., -5.)),
        ],
        Rules::DEFAULT,
    );
    let area = h.state.area.clone().unwrap();
    let mut actors = area.actors().to_vec();
    let person = actors.iter_mut().find(|a| a.id == PERSON).unwrap();
    person.role = Role::Interactable;
    let area = Definition::new_with_spawn(area.binding(), actors, Vec3::ZERO).unwrap();
    h.state.area = Some(std::sync::Arc::new(area));
    assert!(aggro_actions::admit(&mut h.state, MAIN, 0));
    assert!(fighting(&h, MAIN) && !fighting(&h, NEAR));
    h
}
fn cast(spell: Spell) -> crate::real_magic::Cast {
    crate::real_magic::Cast {
        spell,
        target: Some(crate::practice::Opponent::Area(MAIN)),
        friend: None,
        elapsed: 0,
        free: true,
    }
}
/// What `id` has lost.
fn lost(h: &Authority, id: u32) -> u16 {
    let round = h.state.round_for_actor(id);
    round.map_or(0, |r| r.max_hp() - r.enemy_hp)
}
/// Only the neighbour joined, and it turns on the one who struck it.
fn only_the_neighbour_joined(h: &Authority) {
    assert!(h.state.round_for_actor(NEAR).is_some(), "the neighbour");
    assert!(h.state.round_for_actor(FAR).is_none(), "the far one");
    assert!(h.state.round_for_actor(PERSON).is_none(), "the person");
}

/// The user's report: a -ga spell hit only those that fought already.
#[test]
fn a_ga_spell_strikes_the_idle_neighbour_and_draws_it_in() {
    for spell in [Spell::Firaga, Spell::Blizzaga, Spell::Banishga] {
        let mut h = camp();
        assert!(apply_area_damage_spell(&mut h.state, cast(spell)).unwrap());
        only_the_neighbour_joined(&h);
        assert!(lost(&h, MAIN) > 0 && lost(&h, NEAR) > 0, "{spell:?}");
        assert_eq!(physical_party_defender_for(&h.state, NEAR), None);
    }
}

#[test]
fn an_area_enfeeble_and_an_area_weapon_skill_reach_it_too() {
    let mut h = camp();
    apply_control_spell(&mut h.state, cast(Spell::Sleepga)).unwrap();
    only_the_neighbour_joined(&h);
    // One of a single target draws nobody.
    let mut h = camp();
    apply_control_spell(&mut h.state, cast(Spell::Sleep)).unwrap();
    assert!(h.state.round_for_actor(NEAR).is_none());

    use crate::weapon_skills::Id;
    for (id, others) in [(Id::Shockwave, true), (Id::HardSlash, false)] {
        let mut h = camp();
        let at = control_position(&h.state, MAIN).unwrap();
        area_targets::weapon_skill(&mut h.state, id, MAIN, at, 12, 1000).unwrap();
        assert_eq!(h.state.round_for_actor(NEAR).is_some(), others, "{id:?}");
        // The first one's own damage is the skill's, not the splash's.
        assert_eq!((lost(&h, MAIN), lost(&h, NEAR) > 0), (0, others), "{id:?}");
        assert!(h.state.round_for_actor(FAR).is_none());
    }
}

#[test]
fn blue_magic_reaches_round_its_target_or_in_front_of_the_caster() {
    let native = |name: &str| {
        let row = crate::blue_catalog::BLUE_MAGIC
            .iter()
            .find(|s| s.name == name);
        row.unwrap().native
    };
    // Round the target.
    let mut h = camp();
    let hit = blue_actions::struck(&mut h.state, native("Sheep Song"), MAIN).unwrap();
    assert_eq!(hit, [MAIN, NEAR]);
    only_the_neighbour_joined(&h);
    // A cone of five yalms from the caster: the neighbour is beyond it.
    let mut h = camp();
    let hit = blue_actions::struck(&mut h.state, native("Poison Breath"), MAIN).unwrap();
    assert_eq!(hit, [MAIN]);
    // One target.
    let hit = blue_actions::struck(&mut h.state, native("Foot Kick"), MAIN).unwrap();
    assert_eq!(hit, [MAIN]);
    assert!(h.state.round_for_actor(NEAR).is_none());
}

/// More than the ordinary roster holds: there is no limit to the number.
#[test]
fn there_is_no_limit_to_how_many_an_area_spell_strikes() {
    let orcs: Vec<_> = crate::field_spawns::zone_spawns(100)
        .filter(|s| s.window.is_none() && s.condition == crate::field_spawns::Condition::Always)
        .take(12)
        .collect();
    let actors: Vec<_> = orcs
        .iter()
        .enumerate()
        .map(|(i, s)| {
            (
                s.id,
                s.name.as_str(),
                Vec3::new(i as f32 * 0.85 - 5., 0., -4.),
            )
        })
        .collect();
    let orcs: Vec<u32> = orcs.iter().map(|s| s.id).collect();
    assert_eq!(orcs.len(), 12);
    let mut h = field(30, &actors, Rules::DEFAULT);
    assert!(aggro_actions::admit(&mut h.state, orcs[0], 0));
    let center = control_position(&h.state, orcs[0]).unwrap();
    area_targets::gather(&mut h.state, center, 10., 0).unwrap();
    let missing: Vec<_> = orcs
        .iter()
        .filter(|id| h.state.round_for_actor(**id).is_none())
        .collect();
    assert!(missing.is_empty(), "{missing:x?}");
}
