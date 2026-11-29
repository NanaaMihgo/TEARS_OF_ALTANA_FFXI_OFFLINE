//! Cross-system regressions for real Ward/Favor combat consumers.
use super::*;
use crate::summoner_pacts::Effect;

#[test]
fn summoner_wire_commands_round_trip_typed_ids_and_reject_unsolicited_payloads() {
    use crate::{
        artifact_chains::Piece,
        inventory::Item,
        summoner::{Ability, Summon},
        summoner_rewards::Merit,
    };
    let mut commands = vec![
        Command::RespecSummonerMerits,
        Command::LearnSummonerQuestedStaff,
    ];
    commands.extend(
        Summon::ALL
            .into_iter()
            .flat_map(|s| [Command::SummonAvatar(s), Command::AcquireSummon(s)]),
    );
    commands.extend(
        crate::summoner_pacts::Id::ALL
            .into_iter()
            .map(Command::UseBloodPact),
    );
    commands.extend(Ability::ALL.into_iter().map(Command::UseSummonerAbility));
    commands.extend(Merit::EVERY.into_iter().map(Command::SpendSummonerMerit));
    commands.extend(Piece::EVERY.into_iter().map(Command::ClaimSummonerArtifact));
    for item in [Item::FireSpiritPact, Item::DarkSpiritPact] {
        commands.extend([Command::BuySpiritPact(item), Command::LearnSpiritPact(item)]);
    }
    for (i, command) in commands.into_iter().enumerate() {
        let request = Request {
            sequence: i as u64 + 1,
            command,
        };
        let bytes = request.encode().unwrap();
        assert_eq!(Request::decode(&bytes).unwrap(), request);
        let end = match bytes[9] {
            173 | 174 => 24,
            168 => 22,
            172 | 176 => 20,
            _ => 21,
        };
        for at in end..bytes.len() {
            let mut forged = bytes;
            forged[at] = 1;
            assert!(
                Request::decode(&forged).is_err(),
                "command{} extra byte{at}",
                bytes[9]
            );
        }
    }
}

#[test]
fn summoner_wards_change_shared_fighter_attributes_cadence_and_magic_without_resource_grants() {
    let mut h = summoner_tests::fixture();
    let before = h.checkpoint();
    let fighter = crate::physical::player(&h.state);
    let cycle = h.state.attack_cycle();
    for (effect, power) in [
        (Effect::Defense, 10),
        (Effect::Attack, 15),
        (Effect::AccuracyEvasion, 15),
        (Effect::Haste, 15),
        (Effect::MagicStats, 10),
    ] {
        assert!(h.state.summoner_wards.apply(0, effect, power, 1800));
    }
    assert!(h.state.summoner_wards.apply_attribute(0, 0, 10, 1800));
    let after = crate::physical::player(&h.state);
    assert!(
        after.attack > fighter.attack
            && after.defense > fighter.defense
            && after.accuracy > fighter.accuracy
            && after.evasion > fighter.evasion
    );
    assert_eq!(after.stats.0[0], fighter.stats.0[0] + 10);
    assert!(h.state.attack_cycle() < cycle);
    assert!(h.state.magic_atk_potency(100) > 100);
    assert!(h.state.magic_def_damage(100) < 100);
    assert_eq!(h.state.health, before.health);
    assert_eq!(h.state.magic, before.magic);
    sync_player_hp(&mut h.state);
    let cp = h.checkpoint();
    let mut resumed = summoner_tests::fixture();
    resumed.restore(cp.clone()).unwrap();
    assert_eq!(resumed.checkpoint(), cp);
}
#[test]
fn summoner_blink_stoneskin_phalanx_and_perfect_defense_affect_actual_damage_and_status_once() {
    let mut h = summoner_tests::fixture();
    assert!(h.state.summoner_wards.apply(0, Effect::Blink, 2, 1800));
    let hp = h.state.health.hp;
    assert_eq!(hurt_player(&mut h.state, 100), 0);
    assert_eq!(hurt_player(&mut h.state, 100), 0);
    assert_eq!(h.state.health.hp, hp);
    assert!(h
        .state
        .summoner_wards
        .apply(0, Effect::Stoneskin, 200, 1800));
    assert_eq!(hurt_player(&mut h.state, 120), 0);
    assert_eq!(hurt_player(&mut h.state, 120), 40);
    assert!(h.state.summoner_wards.apply(0, Effect::Phalanx, 13, 1800));
    assert!(h
        .state
        .summoner_wards
        .apply(0, Effect::PerfectDefense, 90, 1800));
    assert_eq!(hurt_player(&mut h.state, 113), 10);
    for status in [
        crate::friendly_afflictions::Effect::Poison,
        crate::friendly_afflictions::Effect::Blind,
        crate::friendly_afflictions::Effect::Silence,
        crate::friendly_afflictions::Effect::Paralyze,
    ] {
        assert!(!h.state.apply_affliction(0, status, 180));
    }
    sync_player_hp(&mut h.state);
    let cp = h.checkpoint();
    let mut resumed = summoner_tests::fixture();
    resumed.restore(cp.clone()).unwrap();
    assert_eq!(
        hurt_player(&mut h.state, 113),
        hurt_player(&mut resumed.state, 113)
    );
    assert_eq!(h.state.summoner_wards, resumed.state.summoner_wards);
}
#[test]
fn summoner_ward_cadence_freezes_on_pause_and_world_local_debuffs_do_not_travel() {
    let mut h = summoner_tests::fixture();
    assert!(h.state.summoner_wards.apply(0, Effect::Haste, 15, 1800));
    assert!(summoner_tests::send(&mut h, Command::TogglePause));
    let before = h.checkpoint();
    h.advance(1.).unwrap();
    assert_eq!(h.checkpoint(), before);
    assert!(summoner_tests::send(&mut h, Command::TogglePause));
    summoner_tests::step(&mut h, 1);
    assert_eq!(
        h.state.summoner_wards.effect(0, Effect::Haste).remaining,
        1799
    );
    let mut field = h.state.summoner_wards;
    field.arrive();
    assert_eq!(
        field.effect(0, Effect::Haste),
        h.state.summoner_wards.effect(0, Effect::Haste)
    );
}

#[test]
fn summoner_native_and_ward_finite_families_never_stack_or_refill_each_other() {
    use crate::spellbook::Spell;
    for (native, ward) in [(350, 200), (200, 350)] {
        let mut h = summoner_tests::fixture();
        h.state
            .party_battle
            .absorption
            .adopt(h.state.career, true)
            .unwrap();
        assert!(h.state.party_battle.absorption.apply(0, native, 1800));
        assert!(h
            .state
            .summoner_wards
            .apply(0, Effect::Stoneskin, ward, 1800));
        assert_eq!(
            hurt_player(&mut h.state, 400),
            50,
            "finite sources may not combine"
        );
        assert_eq!(h.state.party_battle.absorption.at(0).capacity, 0);
        assert_eq!(h.state.summoner_wards.effect(0, Effect::Stoneskin).pool, 0);
    }
    for ward in [2, 3] {
        let mut h = summoner_tests::fixture();
        assert!(h.state.real_magic.effects.apply(0, Spell::Blink));
        assert!(h.state.summoner_wards.apply(0, Effect::Blink, ward, 1800));
        summoner_shared::settle_native_families(&mut h.state);
        let native = u16::from(h.state.real_magic.effects.buff_for(0, Spell::Blink).shadows);
        let remaining = h.state.summoner_wards.effect(0, Effect::Blink).pool;
        assert_eq!(native + remaining, ward.max(2));
        let before = h.checkpoint();
        summoner_shared::settle_native_families(&mut h.state);
        assert_eq!(h.checkpoint(), before, "settlement cannot refill");
    }
}
