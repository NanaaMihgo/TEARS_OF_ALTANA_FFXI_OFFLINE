use super::*;
#[test]
fn puppetmaster_wire_roundtrips_every_typed_family_and_rejects_payload_aliases() {
    use crate::{
        puppetmaster::{Ability, Frame, Head},
        puppetmaster_rewards::{Component, Merit},
    };
    let mut commands = Vec::new();
    commands.extend(Ability::ALL.map(Command::UsePuppetmasterAbility));
    for head in Head::ALL {
        for frame in Frame::ALL {
            commands.push(Command::ConfigurePuppetmaster { head, frame });
        }
    }
    for slot in 0..12 {
        commands.push(Command::EquipPuppetmasterAttachment {
            slot,
            attachment: 2238,
        });
        commands.push(Command::EquipPuppetmasterAttachment {
            slot,
            attachment: 0,
        });
    }
    commands.extend(Component::ALL.map(Command::AcquirePuppetmasterComponent));
    commands.extend(Merit::ALL.map(Command::SpendPuppetmasterMerit));
    commands.extend([
        Command::RespecPuppetmasterMerits,
        Command::LearnPuppetmasterQuestedFists,
        Command::AdoptPuppetmasterMechanics,
        Command::AdoptPuppetmasterTriggers,
        Command::AdoptPuppetmasterFeedback,
        Command::AdoptPuppetmasterCircuits,
        Command::AdoptPuppetmasterDamage,
        Command::AdoptPuppetmasterToolkit,
    ]);
    for item in [
        crate::inventory::Item::Animator,
        crate::inventory::Item::AutomatonOil,
        crate::inventory::Item::Strobe,
    ] {
        commands.push(Command::BuyPuppetmasterSupply(item));
        commands.push(Command::LearnPuppetmasterAttachment(item));
    }
    commands.extend(crate::artifact_chains::Piece::EVERY.map(Command::ClaimPuppetmasterArtifact));
    for command in commands {
        let request = Request {
            sequence: 11,
            command,
        };
        let bytes = request.encode().unwrap();
        assert_eq!(Request::decode(&bytes).unwrap(), request);
        let end = match bytes[9] {
            177 | 180 | 183 | 184 => 21,
            178 => 22,
            179 => 23,
            181 | 182 => 24,
            _ => 20,
        };
        for offset in end..32 {
            let mut forged = bytes;
            forged[offset] = 1;
            assert!(
                Request::decode(&forged).is_err(),
                "tag{} offset{}",
                bytes[9],
                offset
            );
        }
    }
    let mut bad = Request {
        sequence: 12,
        command: Command::EquipPuppetmasterAttachment {
            slot: 0,
            attachment: 2238,
        },
    }
    .encode()
    .unwrap();
    bad[20] = 12;
    assert!(Request::decode(&bad).is_err());
    bad[20] = 0;
    bad[21..23].copy_from_slice(&u16::MAX.to_le_bytes());
    assert!(Request::decode(&bad).is_err());
}
#[test]
fn puppetmaster_exact_enmity_replacement_is_enemy_specific_and_binding_atomic() {
    let mut hate = crate::enmity::Field::default();
    hate.claim(10, 0, 100, 200, 1, 2).unwrap();
    hate.claim(20, 0, 300, 400, 1, 2).unwrap();
    hate.claim(10, 1, 90, 80, 1, 2).unwrap();
    hate.set_entry(10, 0, 5, 6, 1, 2).unwrap();
    assert_eq!(hate.entry(10, 0), Some((5, 6)));
    assert_eq!(hate.entry(20, 0), Some((300, 400)));
    assert_eq!(hate.entry(10, 1), Some((90, 80)));
    let before = hate;
    assert!(hate.set_entry(10, 0, 1, 1, 2, 3).is_err());
    assert_eq!(hate, before);
    let reloaded = crate::enmity::Field::decode(&hate.encode()).unwrap();
    assert_eq!(reloaded, hate);
}
#[test]
fn puppetmaster_resource_ceiling_helpers_never_expand_legacy_profile_envelopes() {
    let mut pet = crate::pets::State::default();
    pet.admit(crate::pets::Admission::called(crate::pets::Owner::Player, 5, 50, 1, 2).unwrap())
        .unwrap();
    let original = pet.caps();
    let caps = crate::pets::Caps {
        hp: original.hp / 2,
        mp: original.mp / 2,
        tp: 3000,
    };
    assert!(pet.clamp_caps(caps));
    assert_eq!((pet.hp(), pet.mp()), (caps.hp, caps.mp));
    assert_eq!(pet.heal_capped(100, caps.hp), 0);
    assert_eq!(pet.restore_mp_capped(100, caps.mp), 0);
    pet.receive_damage(17);
    assert_eq!(pet.heal_capped(100, caps.hp), 17);
    let before = pet;
    assert!(!pet.clamp_caps(original));
    assert_eq!(pet, before);
    let restored = crate::pets::State::decode(&pet.encode()).unwrap();
    assert_eq!(restored, pet);
}

#[test]
fn puppetmaster_overdrive_participates_in_both_directions_of_shared_special_clock() {
    use crate::puppetmaster::{Ability, Merits};
    let mut h = puppetmaster_actions::fixture(75);
    h.state.special.adopt(h.state.career, true).unwrap();
    assert!(h.state.special.begin(
        0,
        crate::special_abilities::Ability::MightyStrikes,
        crate::jobs::Job::Warrior,
        true
    ));
    h.state
        .special
        .reconcile(h.state.career, true, h.state.party_battle);
    assert_eq!(
        h.state.puppetmaster_ability_blocker(Ability::Overdrive),
        Some("Shared special ability cooldown")
    );
    let before = h.checkpoint();
    assert!(!h.use_puppetmaster_ability(Ability::Overdrive).unwrap());
    assert_eq!(h.checkpoint(), before);
    let mut other = puppetmaster_actions::fixture(75);
    assert!(other
        .state
        .puppetmaster
        .pay(Ability::Overdrive, Merits::default()));
    assert_eq!(other.state.shared_special_recast(), 7200 * 60);
    assert_eq!(
        other
            .state
            .dark_knight
            .recast(crate::dark_knight::Ability::BloodWeapon),
        0
    );
}
