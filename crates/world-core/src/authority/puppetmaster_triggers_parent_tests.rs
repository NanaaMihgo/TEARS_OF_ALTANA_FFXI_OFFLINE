//! Actual shared damage producers must retain their source/category metadata.
use super::*;
use crate::{
    pets::{Order, Target},
    puppetmaster::{self as pup, Ability},
    puppetmaster_effects::AttackKind,
};

fn active_spikes() -> Authority {
    let mut h = puppetmaster_actions::fixture(75);
    h.state.puppetmaster_effects.adopt();
    h.state.puppetmaster_triggers.adopt();
    for (slot, id) in [2347, 2252].into_iter().enumerate() {
        h.state.puppetmaster_rewards.learn_attachment(id).unwrap();
        h.state
            .puppetmaster
            .equip_attachment(
                slot as u8,
                id,
                h.state.puppetmaster_rewards.owned_attachments(),
                false,
            )
            .unwrap();
    }
    assert!(h.use_puppetmaster_ability(Ability::Activate).unwrap());
    let (scene, population) = pet_actions::scene(&h.state);
    let position = h.state.player.position + Vec3::X;
    assert!(h
        .state
        .pets
        .player_mut()
        .place(scene, population, position, 0.));
    let target = Target::Enemy(h.state.practice.unwrap().opponent.npc_id());
    assert!(h.state.pets.player_mut().set_target(Some(target)));
    assert!(h.state.pets.player_mut().set_order(Order::Attack));
    assert!(h.use_puppetmaster_ability(Ability::FireManeuver).unwrap());
    puppetmaster_effects_actions::reconcile(&mut h.state);
    puppetmaster_triggers_actions::reconcile(&mut h.state);
    assert!(puppetmaster_actions::begin_ready_action(&mut h.state, false).unwrap());
    assert_eq!(h.state.pets.player().pending().unwrap().action, 467);
    for _ in 0..60 {
        h.state.pets.player_mut().tick();
    }
    let pending = h.state.pets.player_mut().take_ready_action().unwrap();
    let pet = h.state.pets.player();
    assert!(puppetmaster_actions::impact(&mut h.state, false, pet, pending).unwrap());
    assert_eq!(h.state.puppetmaster_triggers.player.spikes_power, 10);
    h
}

#[test]
fn puppetmaster_triggers_actual_native_melee_retaliates_without_training_analyzer() {
    let mut h = active_spikes();
    let enemy = h.state.practice.unwrap().opponent.npc_id();
    let enemy_hp = h.state.round_for_actor(enemy).unwrap().enemy_hp;
    let pet_hp = h.state.pets.player().hp();
    let generation = h.state.pets.player().generation();
    let (action, attack, flavor) = native_incoming_packet_context(&h.state, enemy);
    let hit = crate::native_recipient_packets::QueuedNativeHit {
        enemy,
        recipient: crate::pets::Recipient::PlayerPet { generation },
        action,
        attack,
        flavor,
        role: crate::puppetmaster_damage::PacketRole::Primary,
        amount: 50,
        area: false,
    };
    pet_actions::incoming_hits(&mut h.state, vec![hit]).unwrap();
    assert!(h.state.pets.player().hp() < pet_hp);
    assert!(h.state.round_for_actor(enemy).unwrap().enemy_hp < enemy_hp);
    assert!(h
        .state
        .puppetmaster_effects
        .player
        .memory
        .iter()
        .all(Option::is_none));
    assert_eq!(h.state.puppetmaster_triggers.player.last_special_event, 0);
}

#[test]
fn puppetmaster_triggers_actual_spell_packet_neither_retaliates_nor_trains_analyzer() {
    let mut h = active_spikes();
    let enemy = h.state.practice.unwrap().opponent.npc_id();
    let enemy_hp = h.state.round_for_actor(enemy).unwrap().enemy_hp;
    let pet_hp = h.state.pets.player().hp();
    let actual = beastmaster_actions::hurt_player_pet_from(
        &mut h.state,
        50,
        true,
        Some(Target::Enemy(enemy)),
        crate::spellbook::Spell::Fire as u16,
        AttackKind::Spell,
        false,
    )
    .unwrap();
    assert!(actual > 0);
    assert_eq!(h.state.pets.player().hp(), pet_hp - actual);
    assert_eq!(h.state.round_for_actor(enemy).unwrap().enemy_hp, enemy_hp);
    assert!(h
        .state
        .puppetmaster_effects
        .player
        .memory
        .iter()
        .all(Option::is_none));
    assert_eq!(h.state.puppetmaster_triggers.player.last_special_event, 0);
    assert_eq!(h.state.puppetmaster_triggers.player.spikes_power, 10);
    assert!(pup::Action::decode(467).is_none());
}
