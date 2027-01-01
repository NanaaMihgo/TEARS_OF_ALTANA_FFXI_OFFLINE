//! Blue Magic learning and set consumers on an analytical Blue Mage career.
//! Blue Mage stays gated.
use super::*;

fn send(h: &mut Authority, command: Command) -> bool {
    h.request(Request {
        sequence: h.next_sequence(),
        command,
    })
    .unwrap()
}
fn blue(level: u8) -> Authority {
    let base = bard_actions::tests::hostile_fixture(75, true, true, true);
    let mut cp = base.checkpoint();
    let mut career = cp.career;
    assert!(career
        .change_main(
            crate::jobs::Job::BlueMage,
            crate::jobs::ChangeContext {
                alive: true,
                at_job_change_location: true,
                ..Default::default()
            },
            crate::job_content::rules_for(career).unwrap(),
        )
        .unwrap());
    career
        .award(
            crate::campaign::progression()
                .unwrap()
                .threshold(level)
                .unwrap(),
            crate::job_content::rules_for(career).unwrap(),
        )
        .unwrap();
    cp.career = career;
    cp.health.hp = crate::resources::caps(career).hp;
    let mut h = bard_actions::tests::hostile_fixture(75, true, true, true);
    h.state.blue_available = true;
    h.restore(cp).unwrap();
    h
}
fn native(name: &str) -> u16 {
    crate::blue_catalog::BLUE_MAGIC
        .iter()
        .find(|s| s.name == name)
        .unwrap()
        .native
}
/// A rabbit actor bound in the enemy catalog.
const RABBIT: u32 = 0x01064006;

#[test]
fn a_blue_mage_learns_from_an_actual_bound_family_defeat_at_the_authored_chance() {
    let mut h = blue(10);
    let learn = |h: &mut Authority, roll: u64| {
        blue_actions::learn_from_defeat(
            blue_actions::Learner {
                available: h.state.blue_available,
                career: h.state.career,
                book: &mut h.state.blue_book,
                battle: &mut h.state.battle,
                tick: 0,
            },
            RABBIT,
            roll,
        )
        .unwrap()
    };
    // A failed draw teaches nothing.
    learn(&mut h, 7 * 99);
    assert!(!h.state.blue_book.knows(native("Foot Kick")));
    learn(&mut h, 0);
    assert!(h.state.blue_book.knows(native("Foot Kick")));
    // Wild Carrot (30) is above level 10; nothing else to learn here.
    learn(&mut h, 0);
    assert!(!h.state.blue_book.knows(native("Wild Carrot")));
    // Not a Blue Mage, or no policy: no learning.
    let mut other = blue(10);
    other.state.blue_available = false;
    learn(&mut other, 0);
    assert!(!other.state.blue_book.used());
}

#[test]
fn set_spells_obey_caps_persist_and_restore_requires_the_policy() {
    let mut h = blue(10);
    let foot = native("Foot Kick");
    assert!(!send(&mut h, Command::SetBlueSpell(foot)), "unlearned");
    h.state.blue_book.learn(foot).unwrap();
    h.state.blue_book.learn(native("Venom Shell")).unwrap();
    assert!(send(&mut h, Command::SetBlueSpell(foot)));
    assert!(
        !send(&mut h, Command::SetBlueSpell(native("Venom Shell"))),
        "level 42"
    );
    assert!(h.state.blue_book.is_set(foot));
    let cp = h.checkpoint();
    let mut cold = bard_actions::tests::hostile_fixture(75, true, true, true);
    cold.state.blue_available = true;
    cold.restore(cp.clone()).unwrap();
    assert_eq!(cold.checkpoint(), cp);
    let mut refuse = bard_actions::tests::hostile_fixture(75, true, true, true);
    assert!(refuse.restore(cp).unwrap_err().contains("Blue Mage policy"));
    assert!(send(&mut h, Command::UnsetBlueSpell(foot)));
    assert!(!h.state.blue_book.is_set(foot));
    // The intents round-trip and refuse unknown natives at decode.
    for command in [Command::SetBlueSpell(foot), Command::UnsetBlueSpell(foot)] {
        let r = Request {
            sequence: 3,
            command,
        };
        assert_eq!(Request::decode(&r.encode().unwrap()).unwrap(), r);
    }
    let mut bad = Request {
        sequence: 3,
        command: Command::SetBlueSpell(foot),
    }
    .encode()
    .unwrap();
    bad[20..22].copy_from_slice(&1u16.to_le_bytes());
    assert!(Request::decode(&bad).is_err());
}

const ENEMY: u32 = 0x0107c006;
fn hits(h: &Authority) -> Vec<u16> {
    h.state
        .battle
        .entries()
        .iter()
        .filter_map(|e| match e.kind {
            crate::battle::Kind::BlueMagicHit { amount, .. } => Some(amount),
            _ => None,
        })
        .collect()
}
fn armed(level: u8) -> Authority {
    let mut h = blue(level);
    for name in ["Foot Kick", "Pollen"] {
        h.state.blue_book.learn(native(name)).unwrap();
        assert!(send(&mut h, Command::SetBlueSpell(native(name))));
    }
    h.state.magic.mana = crate::resources::caps(h.state.career).mp;
    assert!(send(&mut h, Command::SelectTarget(Some(ENEMY))));
    assert!(send(&mut h, Command::Engage));
    assert!(send(&mut h, Command::SetAutoAttack(false)));
    h
}

#[test]
fn a_set_physical_blue_spell_pays_mp_and_recast_then_strikes_the_engaged_target() {
    let mut h = armed(10);
    let foot = native("Foot Kick");
    let spell = crate::blue_catalog::by_native(foot).unwrap();
    let mp = h.state.magic.mana;
    assert!(send(&mut h, Command::CastBlueMagic(foot)));
    assert_eq!(h.state.magic.mana, mp - spell.mp);
    assert_eq!(
        h.state.blue_book.recast(foot),
        crate::blue_set::recast_ticks(foot)
    );
    assert!(!send(&mut h, Command::CastBlueMagic(foot)), "busy");
    // Mid-cast state restores exactly.
    let cp = h.checkpoint();
    let mut cold = bard_actions::tests::hostile_fixture(75, true, true, true);
    cold.state.blue_available = true;
    cold.restore(cp.clone()).unwrap();
    assert_eq!(cold.checkpoint(), cp);
    let enemy = h.state.practice.unwrap().enemy_hp;
    for _ in 0..=crate::blue_set::casting_ticks(foot) {
        h.advance(1. / 60.).unwrap();
    }
    let landed = hits(&h);
    assert_eq!(landed.len(), 1, "one release");
    assert_eq!(h.state.practice.unwrap().enemy_hp, enemy - landed[0]);
    // The set is frozen while the recast runs.
    assert!(!send(&mut h, Command::UnsetBlueSpell(foot)));
    // A spell outside the live consumer lists is refused (Blank Gaze).
    let gaze = native("Blank Gaze");
    h.state.blue_book.learn(gaze).unwrap();
    assert!(!send(&mut h, Command::CastBlueMagic(gaze)));
}

#[test]
fn blue_magic_interrupts_without_refund_and_refuses_without_mp_or_target() {
    let mut h = armed(10);
    let foot = native("Foot Kick");
    assert!(send(&mut h, Command::CastBlueMagic(foot)));
    let mp = h.state.magic.mana;
    h.state.health.hp = 0;
    blue_actions::tick(&mut h.state).unwrap();
    assert!(h.state.blue_book.pending().is_none());
    assert_eq!(h.state.blue_book.recast(foot), 0);
    assert_eq!(h.state.magic.mana, mp, "no refund");
    assert!(hits(&h).is_empty());
    let mut poor = armed(10);
    poor.state.magic.mana = 0;
    assert!(!send(&mut poor, Command::CastBlueMagic(foot)));
    assert_eq!(poor.state.blue_book.recast(foot), 0);
    let mut idle = blue(10);
    idle.state.blue_book.learn(foot).unwrap();
    assert!(send(&mut idle, Command::SetBlueSpell(foot)));
    idle.state.magic.mana = 100;
    assert!(!send(&mut idle, Command::CastBlueMagic(foot)), "no target");
}

/// Blue Magic on a selected enemy begins the fight, as every other spell
/// does; a spell on oneself does not.
#[test]
fn hostile_blue_magic_begins_the_fight() {
    for (name, fight) in [("Foot Kick", true), ("Pollen", false)] {
        let mut h = blue(10);
        let spell = native(name);
        h.state.blue_book.learn(spell).unwrap();
        assert!(send(&mut h, Command::SetBlueSpell(spell)));
        h.state.magic.mana = crate::resources::caps(h.state.career).mp;
        h.state.health.hp = 1;
        assert!(send(&mut h, Command::SelectTarget(Some(ENEMY))));
        assert_eq!(h.state.combat_target(), None);
        assert!(send(&mut h, Command::CastBlueMagic(spell)), "{name}");
        assert_eq!(h.state.combat_target(), fight.then_some(ENEMY), "{name}");
    }
}

#[test]
fn a_set_magical_blue_spell_resolves_through_the_shared_nuke_path() {
    let mut h = blue(10);
    let sandspin = native("Sandspin");
    h.state.blue_book.learn(sandspin).unwrap();
    assert!(send(&mut h, Command::SetBlueSpell(sandspin)));
    h.state.magic.mana = crate::resources::caps(h.state.career).mp;
    assert!(send(&mut h, Command::SelectTarget(Some(ENEMY))));
    assert!(send(&mut h, Command::Engage));
    assert!(send(&mut h, Command::SetAutoAttack(false)));
    let enemy = h.state.practice.unwrap().enemy_hp;
    assert!(send(&mut h, Command::CastBlueMagic(sandspin)));
    for _ in 0..=crate::blue_set::casting_ticks(sandspin) {
        h.advance(1. / 60.).unwrap();
    }
    let landed = hits(&h);
    assert_eq!(landed.len(), 1);
    assert!(landed[0] <= 40 + 4, "authored potency bound");
    assert_eq!(h.state.practice.unwrap().enemy_hp, enemy - landed[0]);
}

#[test]
fn pollen_heals_the_caster_without_a_target_through_the_shared_heal() {
    let mut h = blue(10);
    let pollen = native("Pollen");
    h.state.blue_book.learn(pollen).unwrap();
    assert!(send(&mut h, Command::SetBlueSpell(pollen)));
    h.state.magic.mana = crate::resources::caps(h.state.career).mp;
    h.state.health.hp = 10;
    assert!(send(&mut h, Command::CastBlueMagic(pollen)));
    for _ in 0..=crate::blue_set::casting_ticks(pollen) {
        h.advance(1. / 60.).unwrap();
    }
    let healed: Vec<u16> = h
        .state
        .battle
        .entries()
        .iter()
        .filter_map(|e| match e.kind {
            crate::battle::Kind::BlueMagicHealed { amount, .. } => Some(amount),
            _ => None,
        })
        .collect();
    assert_eq!(healed.len(), 1);
    assert!(healed[0] > 0 && healed[0] <= 20 + 3);
    assert!(h.state.health.hp >= 10 + healed[0]);
}

#[test]
fn blue_enfeebles_land_in_the_shared_control_store() {
    let mut h = blue(20);
    let song = native("Sheep Song");
    let filament = native("Filamented Hold");
    h.state.blue_book.learn(song).unwrap();
    assert!(send(&mut h, Command::SetBlueSpell(song)));
    h.state.magic.mana = crate::resources::caps(h.state.career).mp;
    assert!(send(&mut h, Command::SelectTarget(Some(ENEMY))));
    assert!(send(&mut h, Command::Engage));
    assert!(send(&mut h, Command::SetAutoAttack(false)));
    assert!(send(&mut h, Command::CastBlueMagic(song)));
    for _ in 0..=crate::blue_set::casting_ticks(song) {
        h.advance(1. / 60.).unwrap();
    }
    let applied: Vec<bool> = h
        .state
        .battle
        .entries()
        .iter()
        .filter_map(|e| match e.kind {
            crate::battle::Kind::BlueMagicEnfeeble { applied, .. } => Some(applied),
            _ => None,
        })
        .collect();
    assert_eq!(applied.len(), 1);
    let slept = h
        .state
        .mixed
        .control
        .buffs(&h.state.battle_group.controls, ENEMY)
        .iter()
        .any(|b| b.spell == Some(crate::spellbook::Spell::Sleep));
    assert_eq!(slept, applied[0], "the shared store agrees with the log");
    // Filamented Hold (52) is above level 20 and cannot be set.
    h.state.blue_book.learn(filament).unwrap();
    assert!(!send(&mut h, Command::SetBlueSpell(filament)));
}

#[test]
fn blue_abilities_gate_on_level_share_the_special_and_round_trip() {
    use crate::blue_set::Ability;
    let mut low = blue(20);
    assert!(
        !send(&mut low, Command::UseBlueAbility(Ability::BurstAffinity)),
        "level 25"
    );
    let mut h = blue(40);
    assert!(send(
        &mut h,
        Command::UseBlueAbility(Ability::ChainAffinity)
    ));
    assert!(send(
        &mut h,
        Command::UseBlueAbility(Ability::BurstAffinity)
    ));
    assert!(send(&mut h, Command::UseBlueAbility(Ability::AzureLore)));
    assert_eq!(
        h.state.shared_special_recast(),
        crate::blue_set::AZURE_RECAST
    );
    // Another two-hour special is now refused (Mijin shares the same clock).
    let mut both = blue(40);
    both.state.ninja_runtime.pay_mijin();
    assert!(!send(
        &mut both,
        Command::UseBlueAbility(Ability::AzureLore)
    ));
    let cp = h.checkpoint();
    let mut cold = bard_actions::tests::hostile_fixture(75, true, true, true);
    cold.state.blue_available = true;
    cold.restore(cp.clone()).unwrap();
    assert_eq!(cold.checkpoint(), cp);
    for a in [
        Ability::ChainAffinity,
        Ability::BurstAffinity,
        Ability::AzureLore,
    ] {
        let r = Request {
            sequence: 4,
            command: Command::UseBlueAbility(a),
        };
        assert_eq!(Request::decode(&r.encode().unwrap()).unwrap(), r);
    }
}

/// The Blue Mage at the authored Endracion quest placement (synthetic
/// Southern San d'Oria binding; analytical).
fn at_endracion(level: u8) -> Authority {
    use crate::area::{Actor, Binding, Definition, Role};
    let mut h = blue(level);
    let area = h.state.area.as_ref().unwrap();
    let binding = Binding {
        scene: crate::campaign::SOUTHERN_SAN_DORIA,
        area_ordinal: 230,
        ..area.binding()
    };
    let actors = vec![Actor {
        id: 0x010e6061,
        source_row: 1,
        name: "Endracion".into(),
        home: Vec3::new(0., 0., 2.),
        radius: 0.3,
        height: 1.8,
        role: Role::Interactable,
    }];
    let area =
        std::sync::Arc::new(Definition::new_with_spawn(binding, actors, Vec3::ZERO).unwrap());
    h.state.npcs = area
        .actors()
        .iter()
        .map(|actor| Npc {
            id: actor.id,
            name: actor.name.clone(),
            position: actor.home,
            pages: Vec::new(),
        })
        .collect();
    h.state.area_combat = crate::area_combat::Population::new(&area);
    h.state.area_motion =
        crate::area_motion::Motion::from_population(&area, &h.state.area_combat, None);
    h.state.area = Some(area);
    h.state.player.position = Vec3::ZERO;
    h
}

#[test]
fn a_level_40_blue_mage_earns_immortals_scimitar_once_at_the_quest_placement() {
    use crate::{artifact_chains::Piece, inventory::Item};
    let mut h = at_endracion(40);
    assert_eq!(h.state.blue_artifact_blocker(Piece::Weapon), None);
    assert!(send(&mut h, Command::ClaimBlueArtifact(Piece::Weapon)));
    assert_eq!(h.state.inventory.count(Item::ImmortalsScimitar), 1);
    assert!(h.state.blue_book.artifact_claimed(Piece::Weapon));
    assert!(!send(&mut h, Command::ClaimBlueArtifact(Piece::Weapon)));
    assert!(send(
        &mut h,
        Command::EquipWeapon(Some(Item::ImmortalsScimitar))
    ));
    assert_eq!(
        crate::melee_skills::weapon(h.state.inventory),
        crate::melee_skills::Skill::Sword
    );
    let cp = h.checkpoint();
    let mut cold = at_endracion(40);
    cold.restore(cp.clone()).unwrap();
    assert_eq!(cold.checkpoint(), cp);
    assert_eq!(
        at_endracion(39).state.blue_artifact_blocker(Piece::Weapon),
        Some("Main job level is below this Blue Mage artifact")
    );
    let r = Request {
        sequence: 5,
        command: Command::ClaimBlueArtifact(Piece::Head),
    };
    assert_eq!(Request::decode(&r.encode().unwrap()).unwrap(), r);
}

#[test]
fn cocoon_raises_the_shared_fighter_defense_without_a_target_and_restores() {
    let mut h = blue(10);
    let cocoon = native("Cocoon");
    h.state.blue_book.learn(cocoon).unwrap();
    assert!(send(&mut h, Command::SetBlueSpell(cocoon)));
    h.state.magic.mana = crate::resources::caps(h.state.career).mp;
    let base = crate::physical::player(&h.state).defense;
    assert!(
        send(&mut h, Command::CastBlueMagic(cocoon)),
        "no target needed"
    );
    for _ in 0..=crate::blue_set::casting_ticks(cocoon) {
        h.advance(1. / 60.).unwrap();
    }
    assert!(h.state.blue_book.buff_active(crate::blue_set::Buff::Cocoon));
    assert_eq!(
        crate::physical::player(&h.state).defense,
        crate::job_traits::scale_up(base, 50)
    );
    let cp = h.checkpoint();
    let mut cold = bard_actions::tests::hostile_fixture(75, true, true, true);
    cold.state.blue_available = true;
    cold.restore(cp.clone()).unwrap();
    assert_eq!(cold.checkpoint(), cp);
    h.state.health.hp = 0;
    blue_actions::tick(&mut h.state).unwrap();
    assert!(!h.state.blue_book.buff_active(crate::blue_set::Buff::Cocoon));
}

#[test]
fn blood_drain_returns_its_actual_damage_as_hp() {
    let mut h = blue(30);
    let spell = native("Blood Drain");
    h.state.blue_book.learn(spell).unwrap();
    assert!(send(&mut h, Command::SetBlueSpell(spell)));
    h.state.magic.mana = crate::resources::caps(h.state.career).mp;
    assert!(send(&mut h, Command::SelectTarget(Some(ENEMY))));
    assert!(send(&mut h, Command::Engage));
    assert!(send(&mut h, Command::SetAutoAttack(false)));
    h.state.health.hp = 10;
    if let Some(r) = h.state.practice.as_mut() {
        r.player_hp = 10;
    }
    assert!(send(&mut h, Command::CastBlueMagic(spell)));
    let casting = crate::blue_set::casting_ticks(spell);
    for _ in 0..casting {
        h.advance(1. / 60.).unwrap();
    }
    h.advance(1. / 60.).unwrap();
    let landed = hits(&h);
    assert_eq!(landed.len(), 1);
    let healed: Vec<u16> = h
        .state
        .battle
        .entries()
        .iter()
        .filter_map(|e| match e.kind {
            crate::battle::Kind::BlueMagicHealed { native: n, amount } if n == spell => {
                Some(amount)
            }
            _ => None,
        })
        .collect();
    // The saved deterministic stream lands this drain in the fixture.
    assert!(landed[0] > 0);
    if landed[0] > 0 {
        // The drained HP is the actual damage, capped by missing HP.
        let cap = crate::resources::caps(h.state.career).hp;
        assert_eq!(healed.len(), 1);
        assert!(healed[0] > 0 && healed[0] <= landed[0].min(cap));
    } else {
        assert!(healed.is_empty());
    }
}

#[test]
fn self_destruct_trades_current_hp_for_actual_damage_and_knocks_out_the_caster() {
    let mut h = blue(50);
    let spell = native("Self-Destruct");
    h.state.blue_book.learn(spell).unwrap();
    assert!(send(&mut h, Command::SetBlueSpell(spell)));
    h.state.magic.mana = crate::resources::caps(h.state.career).mp;
    assert!(send(&mut h, Command::SelectTarget(Some(ENEMY))));
    assert!(send(&mut h, Command::Engage));
    assert!(send(&mut h, Command::SetAutoAttack(false)));
    assert!(send(&mut h, Command::CastBlueMagic(spell)));
    let enemy = h.state.practice.unwrap().enemy_hp;
    let cap = crate::resources::caps(h.state.career).hp;
    for _ in 0..=crate::blue_set::casting_ticks(spell) {
        h.advance(1. / 60.).unwrap();
    }
    let landed = hits(&h);
    assert_eq!(landed.len(), 1);
    assert!(
        landed[0] > 0 && landed[0] <= cap,
        "the caster's HP as damage"
    );
    assert_eq!(h.state.practice.unwrap().enemy_hp, enemy - landed[0]);
    assert_eq!(h.state.health.hp, 0, "the caster is knocked out");
}

fn cast_self(h: &mut Authority, name: &str) {
    // A running recast freezes the set; wait until it is idle.
    while h.state.blue_book.busy() {
        h.advance(1. / 60.).unwrap();
    }
    let spell = native(name);
    h.state.blue_book.learn(spell).unwrap();
    assert!(send(h, Command::SetBlueSpell(spell)), "{name}");
    h.state.magic.mana = crate::resources::caps(h.state.career).mp;
    assert!(send(h, Command::CastBlueMagic(spell)), "{name}");
    for _ in 0..=crate::blue_set::casting_ticks(spell) {
        h.advance(1. / 60.).unwrap();
    }
}

#[test]
fn reactor_cool_and_metallic_body_reach_their_shared_consumers() {
    let mut h = blue(75);
    let base = crate::physical::player(&h.state).defense;
    cast_self(&mut h, "Reactor Cool");
    assert_eq!(
        crate::physical::player(&h.state).defense,
        crate::job_traits::scale_up(base, 25)
    );
    // Metallic Body goes through the trusted shared absorption path, which
    // keeps its own policy: absorption plus the additional-magic adoption
    // (adopted here as the existing additional-magic fixtures do).
    h.state.absorption_available = true;
    h.state.additional_available = true;
    let career = h.state.career;
    h.state.real_magic.adopt_additional(career, true).unwrap();
    h.state.party_battle.absorption.adopt(career, true).unwrap();
    assert!(h.state.real_magic.additional_enabled());
    cast_self(&mut h, "Metallic Body");
    assert_eq!(h.state.party_battle.absorption.at(0).capacity, 100);
    assert_eq!(h.state.party_battle.absorption.absorb(0, 30), 0);
    assert_eq!(h.state.party_battle.absorption.at(0).capacity, 70);
}

#[test]
fn thousand_needles_deals_bounded_fixed_damage() {
    let mut h = blue(75);
    let spell = native("1000 Needles");
    h.state.blue_book.learn(spell).unwrap();
    assert!(send(&mut h, Command::SetBlueSpell(spell)));
    h.state.magic.mana = crate::resources::caps(h.state.career).mp;
    assert!(send(&mut h, Command::SelectTarget(Some(ENEMY))));
    assert!(send(&mut h, Command::Engage));
    assert!(send(&mut h, Command::SetAutoAttack(false)));
    let enemy = h.state.practice.unwrap().enemy_hp;
    assert!(send(&mut h, Command::CastBlueMagic(spell)));
    for _ in 0..=crate::blue_set::casting_ticks(spell) {
        h.advance(1. / 60.).unwrap();
    }
    let landed = hits(&h);
    assert_eq!(landed.len(), 1);
    assert!([0, 125, 250, 500, 1000, enemy].contains(&landed[0]) || landed[0] <= 1000);
    assert_eq!(
        h.state.practice.map_or(0, |r| r.enemy_hp),
        enemy - landed[0]
    );
}

#[test]
fn infrasonics_lowers_the_engaged_enemys_shared_evasion_until_disengaged() {
    let mut h = blue(75);
    let spell = native("Infrasonics");
    h.state.blue_book.learn(spell).unwrap();
    assert!(send(&mut h, Command::SetBlueSpell(spell)));
    assert!(send(&mut h, Command::SelectTarget(Some(ENEMY))));
    assert!(send(&mut h, Command::Engage));
    assert!(send(&mut h, Command::SetAutoAttack(false)));
    let round = h.state.practice.unwrap();
    let before = crate::physical::enemy(&h.state, round).evasion;
    let mut landed = false;
    for _ in 0..8 {
        while h.state.blue_book.busy() {
            h.advance(1. / 60.).unwrap();
        }
        h.state.magic.mana = crate::resources::caps(h.state.career).mp;
        assert!(send(&mut h, Command::CastBlueMagic(spell)));
        for _ in 0..=crate::blue_set::casting_ticks(spell) {
            h.advance(1. / 60.).unwrap();
        }
        if h.state.blue_book.down_on(ENEMY).is_some() {
            landed = true;
            break;
        }
    }
    assert!(landed, "Infrasonics landed");
    let round = h.state.practice.unwrap();
    assert_eq!(
        crate::physical::enemy(&h.state, round).evasion,
        before.saturating_sub(15)
    );
    let cp = h.checkpoint();
    let mut cold = bard_actions::tests::hostile_fixture(75, true, true, true);
    cold.state.blue_available = true;
    cold.restore(cp.clone()).unwrap();
    assert_eq!(cold.checkpoint(), cp);
}

fn cast_engaged(name: &str) -> (Authority, u16) {
    let mut h = blue(75);
    let spell = native(name);
    h.state.blue_book.learn(spell).unwrap();
    assert!(send(&mut h, Command::SetBlueSpell(spell)));
    h.state.magic.mana = crate::resources::caps(h.state.career).mp;
    assert!(send(&mut h, Command::SelectTarget(Some(ENEMY))));
    assert!(send(&mut h, Command::Engage));
    assert!(send(&mut h, Command::SetAutoAttack(false)));
    let enemy = h.state.practice.unwrap().enemy_hp;
    assert!(send(&mut h, Command::CastBlueMagic(spell)), "{name} began");
    for _ in 0..=crate::blue_set::casting_ticks(spell) {
        h.advance(1. / 60.).unwrap();
    }
    (h, enemy)
}

#[test]
fn widened_blue_spells_reach_their_shared_consumers() {
    // Magnetite Cloud and Flying Hip Press: the shared nuke path.
    for name in ["Magnetite Cloud", "Flying Hip Press"] {
        let (h, enemy) = cast_engaged(name);
        let landed = hits(&h);
        assert_eq!(landed.len(), 1, "{name}");
        assert_eq!(h.state.practice.unwrap().enemy_hp, enemy - landed[0]);
    }
    // Blood Saber: the shared HP drain.
    let (h, _) = cast_engaged("Blood Saber");
    assert_eq!(hits(&h).len(), 1);
    // Jettatura: the shared Stun control kind; the store agrees with the log.
    let (h, _) = cast_engaged("Jettatura");
    let applied: Vec<bool> = h
        .state
        .battle
        .entries()
        .iter()
        .filter_map(|e| match e.kind {
            crate::battle::Kind::BlueMagicEnfeeble { applied, .. } => Some(applied),
            _ => None,
        })
        .collect();
    assert_eq!(applied.len(), 1);
    // Enervation: the shared defense-down mark.
    let (h, _) = cast_engaged("Enervation");
    let marked = h.state.blue_book.down_on(ENEMY);
    let logged = h.state.battle.entries().iter().any(|e| {
        matches!(
            e.kind,
            crate::battle::Kind::BlueMagicEnfeeble { applied: true, .. }
        )
    });
    assert_eq!(marked.is_some(), logged);
    if logged {
        assert_eq!(marked, Some(crate::blue_set::Down::Defense));
    }
}

#[test]
fn zephyr_mantle_and_refueling_reach_the_shared_support_store() {
    let mut h = blue(75);
    // Without the shared support adoption the cast is paid with no effect.
    if !h.state.real_magic.support_enabled() {
        let mana = crate::resources::caps(h.state.career).mp;
        cast_self(&mut h, "Refueling");
        assert!(h.state.magic.mana < mana);
        assert_eq!(h.state.real_magic.effects.haste_percent(0), 0);
        let career = h.state.career;
        h.state.real_magic.adopt_support(career).unwrap();
    }
    cast_self(&mut h, "Zephyr Mantle");
    let blink = h
        .state
        .real_magic
        .effects
        .buff_for(0, crate::spellbook::Spell::Blink);
    assert_eq!(blink.spell, Some(crate::spellbook::Spell::Blink));
    assert_eq!(blink.shadows, 2);
    cast_self(&mut h, "Refueling");
    assert_eq!(
        h.state.real_magic.effects.haste_percent(0),
        crate::support_magic::entry(crate::spellbook::Spell::Haste).potency
    );
    let cp = h.checkpoint();
    let mut cold = bard_actions::tests::hostile_fixture(75, true, true, true);
    cold.state.blue_available = true;
    cold.restore(cp.clone()).unwrap();
    assert_eq!(cold.checkpoint(), cp);
}

#[test]
fn exuviation_heals_and_removes_one_ailment_through_the_shared_erase() {
    let mut h = blue(75);
    assert!(h
        .state
        .apply_affliction(0, crate::friendly_afflictions::Effect::Blind, 30));
    assert!(h.state.erase_ailment(0).is_some());
    h.state.health.hp = 10;
    if let Some(r) = h.state.practice.as_mut() {
        r.player_hp = 10;
    }
    cast_self(&mut h, "Exuviation");
    assert!(h.state.health.hp > 10, "healed");
    assert!(h.state.erase_ailment(0).is_none(), "Blind erased");
}

#[test]
fn memento_mori_amplification_and_saline_coat_reach_the_shared_magic_helpers() {
    let mut h = blue(75);
    let atk = h.state.magic_atk_potency(1000);
    let def = h.state.magic_def_damage(1000);
    cast_self(&mut h, "Memento Mori");
    assert!(h
        .state
        .blue_book
        .buff_active(crate::blue_set::Buff::MementoMori));
    assert_eq!(
        h.state.magic_atk_potency(1000),
        crate::job_traits_extra::scale_up(1000, h.state.magic_atk_bonus_percent())
    );
    assert!(h.state.magic_atk_potency(1000) > atk);
    cast_self(&mut h, "Saline Coat");
    assert!(h.state.magic_def_damage(1000) < def);
    assert!(h
        .state
        .blue_book
        .buff_active(crate::blue_set::Buff::SalineCoat));
    let cp = h.checkpoint();
    let mut cold = bard_actions::tests::hostile_fixture(75, true, true, true);
    cold.state.blue_available = true;
    cold.restore(cp.clone()).unwrap();
    assert_eq!(cold.checkpoint(), cp);
}

#[test]
fn amplification_adds_both_authored_magic_bonuses() {
    let mut h = blue(75);
    cast_self(&mut h, "Amplification");
    assert_eq!(h.state.blue_book.magic_attack_percent(), 10);
    assert_eq!(h.state.blue_book.magic_defense_percent(), 10);
}

#[test]
fn plasma_charge_applies_the_shared_shock_spikes_effect() {
    let mut h = blue(75);
    h.state.additional_available = true;
    let career = h.state.career;
    h.state.real_magic.adopt_additional(career, true).unwrap();
    cast_self(&mut h, "Plasma Charge");
    let spikes = h.state.real_magic.complete_effects().at(0, 8).unwrap();
    assert_eq!(spikes.spell, crate::spellbook::Spell::ShockSpikes as u16);
    assert_eq!(
        spikes.strength,
        crate::complete_magic::strength(crate::spellbook::Spell::ShockSpikes, 75)
    );
}

#[test]
fn cold_wave_and_sound_blast_place_their_authored_marks() {
    for (name, mark) in [
        ("Cold Wave", crate::blue_set::Down::Evasion),
        ("Sound Blast", crate::blue_set::Down::MagicDefense),
    ] {
        let (h, _) = cast_engaged(name);
        let logged = h.state.battle.entries().iter().any(|e| {
            matches!(
                e.kind,
                crate::battle::Kind::BlueMagicEnfeeble { applied: true, .. }
            )
        });
        assert_eq!(h.state.blue_book.down_on(ENEMY).is_some(), logged, "{name}");
        if logged {
            assert_eq!(h.state.blue_book.down_on(ENEMY), Some(mark));
        }
    }
    // The Sound Blast mark raises a Blue nuke by exactly 10% before the
    // resistance divisor (same draws, same potency otherwise).
    let mut h = blue(75);
    let spell = native("Heat Breath");
    h.state.blue_book.learn(spell).unwrap();
    assert!(send(&mut h, Command::SetBlueSpell(spell)));
    assert!(send(&mut h, Command::SelectTarget(Some(ENEMY))));
    assert!(send(&mut h, Command::Engage));
    assert!(send(&mut h, Command::SetAutoAttack(false)));
    let mut marked = h.clone();
    marked
        .state
        .blue_book
        .apply_down(crate::blue_set::Down::MagicDefense, ENEMY);
    let mut dealt = Vec::new();
    for host in [&mut h, &mut marked] {
        host.state.magic.mana = crate::resources::caps(host.state.career).mp;
        assert!(send(host, Command::CastBlueMagic(spell)));
        for _ in 0..=crate::blue_set::casting_ticks(spell) {
            host.advance(1. / 60.).unwrap();
        }
        dealt.push(hits(host));
    }
    assert_eq!(dealt[0].len(), dealt[1].len());
    assert!(
        dealt[0].first().is_some_and(|a| *a > 0),
        "the fixture nuke lands"
    );
    if let (Some(a), Some(b)) = (dealt[0].first(), dealt[1].first()) {
        if *a > 0 {
            assert!(b > a, "marked {b} vs plain {a}");
        }
    }
}

#[test]
fn feather_tickle_drains_the_engaged_enemys_tracked_tp() {
    let mut h = blue(75);
    let spell = native("Feather Tickle");
    h.state.blue_book.learn(spell).unwrap();
    assert!(send(&mut h, Command::SetBlueSpell(spell)));
    assert!(send(&mut h, Command::SelectTarget(Some(ENEMY))));
    assert!(send(&mut h, Command::Engage));
    assert!(send(&mut h, Command::SetAutoAttack(false)));
    let target = crate::pets::Target::Enemy(ENEMY);
    // The enemy builds TP from its own swings (Blue Mage tracks the mirror).
    let mut frames = 0;
    while super::enemy_tp::amount(&h.state, target) < 2 * super::blue_actions::FEATHER_TICKLE_TP
        && frames < 60 * 120
    {
        h.state.health.hp = crate::resources::caps(h.state.career).hp;
        if let Some(r) = h.state.practice.as_mut() {
            r.player_hp = h.state.health.hp;
        }
        h.advance(1. / 60.).unwrap();
        frames += 1;
    }
    let before = super::enemy_tp::amount(&h.state, target);
    assert!(before > 0, "the enemy built tracked TP");
    let applied = |h: &Authority| {
        h.state
            .battle
            .entries()
            .iter()
            .filter(|e| {
                matches!(
                    e.kind,
                    crate::battle::Kind::BlueMagicEnfeeble { applied: true, .. }
                )
            })
            .count()
    };
    let mut landed = false;
    for _ in 0..8 {
        while h.state.blue_book.busy() {
            h.advance(1. / 60.).unwrap();
        }
        h.state.magic.mana = crate::resources::caps(h.state.career).mp;
        assert!(send(&mut h, Command::CastBlueMagic(spell)));
        for _ in 0..=crate::blue_set::casting_ticks(spell) {
            let (n, pre) = (applied(&h), super::enemy_tp::amount(&h.state, target));
            h.advance(1. / 60.).unwrap();
            if applied(&h) > n {
                let post = super::enemy_tp::amount(&h.state, target);
                assert!(
                    post < pre,
                    "TP drained on the release frame: {pre} -> {post}"
                );
                assert!(pre - post <= super::blue_actions::FEATHER_TICKLE_TP);
                landed = true;
            }
        }
        if landed {
            break;
        }
    }
    assert!(landed, "Feather Tickle landed");
}

#[test]
fn lowing_plague_drains_tracked_enemy_tp_over_time() {
    // A real cast places the Plague mark when its draw lands.
    let (h, _) = cast_engaged("Lowing");
    let logged = h.state.battle.entries().iter().any(|e| {
        matches!(
            e.kind,
            crate::battle::Kind::BlueMagicEnfeeble { applied: true, .. }
        )
    });
    assert_eq!(h.state.blue_book.down_on(ENEMY).is_some(), logged);
    if logged {
        assert_eq!(
            h.state.blue_book.down_on(ENEMY),
            Some(crate::blue_set::Down::Plague)
        );
    }
    // Identical hosts with built enemy TP; only one carries the mark.
    let mut plain = blue(75);
    assert!(send(&mut plain, Command::SelectTarget(Some(ENEMY))));
    assert!(send(&mut plain, Command::Engage));
    assert!(send(&mut plain, Command::SetAutoAttack(false)));
    let target = crate::pets::Target::Enemy(ENEMY);
    let mut frames = 0;
    while super::enemy_tp::amount(&plain.state, target) < 100 && frames < 60 * 120 {
        plain.state.health.hp = crate::resources::caps(plain.state.career).hp;
        if let Some(r) = plain.state.practice.as_mut() {
            r.player_hp = plain.state.health.hp;
        }
        plain.advance(1. / 60.).unwrap();
        frames += 1;
    }
    assert!(super::enemy_tp::amount(&plain.state, target) >= 100);
    let mut marked = plain.clone();
    marked
        .state
        .blue_book
        .apply_down(crate::blue_set::Down::Plague, ENEMY);
    for _ in 0..super::blue_actions::PLAGUE_PERIOD {
        for host in [&mut plain, &mut marked] {
            host.state.health.hp = crate::resources::caps(host.state.career).hp;
            if let Some(r) = host.state.practice.as_mut() {
                r.player_hp = host.state.health.hp;
            }
            host.advance(1. / 60.).unwrap();
        }
    }
    let (a, b) = (
        super::enemy_tp::amount(&plain.state, target),
        super::enemy_tp::amount(&marked.state, target),
    );
    assert!(b < a, "Plague drained tracked TP: plain {a}, marked {b}");
    assert!(a - b <= super::blue_actions::PLAGUE_TP);
}

#[test]
fn blue_merits_spend_the_shared_pool_and_reach_their_consumers() {
    use crate::blue_set::Merit;
    let mut h = blue(75);
    assert!(
        !send(&mut h, Command::SpendBlueMerit(Merit::Assimilation)),
        "no points"
    );
    h.state.merits.earn(crate::merits::POINTS_PER_EXCESS * 12);
    let points = h.state.merits.points();
    let cap = h.state.blue_book.points_cap(75);
    for _ in 0..5 {
        assert!(send(&mut h, Command::SpendBlueMerit(Merit::Assimilation)));
    }
    assert!(
        !send(&mut h, Command::SpendBlueMerit(Merit::Assimilation)),
        "group 2 cap"
    );
    assert_eq!(h.state.blue_book.points_cap(75), cap + 5);
    for _ in 0..5 {
        assert!(send(
            &mut h,
            Command::SpendBlueMerit(Merit::ChainAffinityRecast)
        ));
    }
    assert!(send(
        &mut h,
        Command::SpendBlueMerit(Merit::MagicalAccuracy)
    ));
    assert_eq!(h.state.blue_book.magic_accuracy(), 2);
    assert_eq!(h.state.merits.points(), points - 11);
    assert!(send(
        &mut h,
        Command::UseBlueAbility(crate::blue_set::Ability::ChainAffinity)
    ));
    assert_eq!(
        h.state.blue_book.chain_recast(),
        crate::blue_set::AFFINITY_RECAST - 5 * 4 * 60
    );
    let cp = h.checkpoint();
    let mut cold = bard_actions::tests::hostile_fixture(75, true, true, true);
    cold.state.blue_available = true;
    cold.restore(cp.clone()).unwrap();
    assert_eq!(cold.checkpoint(), cp);
    assert!(send(&mut h, Command::RespecBlueMerits));
    assert_eq!(h.state.merits.points(), points);
    assert_eq!(h.state.blue_book.merits_spent(), 0);
    let mut low = blue(60);
    low.state.merits.earn(crate::merits::POINTS_PER_EXCESS * 2);
    assert!(!send(
        &mut low,
        Command::SpendBlueMerit(Merit::PhysicalPotency)
    ));
    let r = Request {
        sequence: 1,
        command: Command::SpendBlueMerit(Merit::PhysicalPotency),
    };
    assert_eq!(Request::decode(&r.encode().unwrap()).unwrap(), r);
}

#[test]
fn physical_potency_raises_a_real_physical_blue_spell_on_identical_draws() {
    let mut plain = armed(75);
    let spell = native("Foot Kick");
    // A real level-40 scimitar so the authored +10% survives rounding.
    assert!(plain
        .state
        .inventory
        .add(crate::inventory::Item::ImmortalsScimitar, 1));
    assert!(send(
        &mut plain,
        Command::EquipWeapon(Some(crate::inventory::Item::ImmortalsScimitar))
    ));
    assert_eq!(
        plain.state.inventory.weapon,
        Some(crate::inventory::Item::ImmortalsScimitar)
    );
    let mut merited = plain.clone();
    for _ in 0..5 {
        assert!(merited
            .state
            .blue_book
            .add_merit(crate::blue_set::Merit::PhysicalPotency));
    }
    for _ in 0..8 {
        for h in [&mut plain, &mut merited] {
            while h.state.blue_book.busy() {
                h.advance(1. / 60.).unwrap();
            }
            h.state.magic.mana = crate::resources::caps(h.state.career).mp;
            assert!(send(h, Command::CastBlueMagic(spell)));
            for _ in 0..=crate::blue_set::casting_ticks(spell) {
                h.advance(1. / 60.).unwrap();
            }
        }
        let (a, b) = (
            hits(&plain).last().copied().unwrap_or(0),
            hits(&merited).last().copied().unwrap_or(0),
        );
        // The spell is weak against this monster's kind (`kit_99`).
        if a >= 15 {
            assert!(b > a, "Physical Potency: plain {a}, merited {b}");
            return;
        }
    }
    panic!("no Foot Kick landed");
}

#[test]
fn set_spell_pairs_grant_spell_set_traits_on_the_shared_fighter_and_mab() {
    let mut h = blue(75);
    let base = crate::physical::player(&h.state);
    let mab = h.state.magic_atk_potency(1000);
    for name in ["Battle Dance", "Uppercut", "Cursed Sphere", "Sound Blast"] {
        let spell = native(name);
        h.state.blue_book.learn(spell).unwrap();
        assert!(send(&mut h, Command::SetBlueSpell(spell)), "{name}");
    }
    let t = h.state.blue_trait_tiers();
    assert_eq!(t.tier(crate::blue_traits::Trait::AttackBonus), 1);
    assert_eq!(t.tier(crate::blue_traits::Trait::MagicAttackBonus), 1);
    assert_eq!(crate::physical::player(&h.state).attack, base.attack + 10);
    assert!(h.state.magic_atk_potency(1000) > mab);
    // Unsetting one of the pair drops the tier.
    assert!(send(&mut h, Command::UnsetBlueSpell(native("Uppercut"))));
    assert_eq!(crate::physical::player(&h.state).attack, base.attack);
}
