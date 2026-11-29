//! Actual paid/learned passive attachment clock. Eligibility/resources are
//! bounded analytical inputs; no native acquisition route or PUP admission claim.
use super::puppetmaster_band_record_tests::{band, root, source};
use super::puppetmaster_damage_record_tests::{capture, send, step};
use super::puppetmaster_gear_effects_record_tests::{restore, station};
use crate::{
    identity::Profile,
    journal::{Journal, Store},
    save::SaveStore,
};
use std::fs;
use world_core::{
    authority::Command,
    inventory::Item,
    puppetmaster::{Ability, Frame, Head},
    puppetmaster_rewards::Component,
};
#[test]
fn puppetmaster_actual_four_passive_attachments180_phase_pause_two_cold_continues_no_phase_replay_or_refill(
) {
    let path = root("passive-phase");
    let mut s = band(75);
    for c in [Component::ValoredgeKit, Component::StormwakerKit] {
        assert!(s.puppetmaster_rewards.acquire_component(c).unwrap());
    }
    let (mut host, model) = source(s.clone());
    assert!(send(
        &mut host,
        Command::ConfigurePuppetmaster {
            head: Head::Valoredge,
            frame: Frame::Stormwaker
        }
    ));
    let initial_gil = host.state().wallet.gil();
    for (slot, raw, price) in [
        (0, 2262, 3400),
        (1, 2265, 3700),
        (2, 2266, 3800),
        (3, 2269, 4100),
    ] {
        let item = Item::decode(raw).unwrap();
        let gil = host.state().wallet.gil();
        assert!(send(&mut host, Command::BuyPuppetmasterSupply(item)));
        assert_eq!(host.state().wallet.gil(), gil - price);
        assert!(send(&mut host, Command::LearnPuppetmasterAttachment(item)));
        assert_eq!(host.state().inventory.count(item), 0);
        assert!(send(
            &mut host,
            Command::EquipPuppetmasterAttachment {
                slot,
                attachment: raw as u16
            }
        ));
        assert!(!send(&mut host, Command::LearnPuppetmasterAttachment(item)));
    }
    assert_eq!(host.state().wallet.gil(), initial_gil - 15_000);
    assert!(send(
        &mut host,
        Command::UsePuppetmasterAbility(Ability::Activate)
    ));
    step(&mut host, 67);
    assert!(host.state().pets.player().placed());
    assert_eq!(host.state().puppetmaster.player.pulse, 67);
    // Finite missing resources, produced by actual cost/damage primitives. This
    // does not claim an enemy hit or an outgoing cast as their original source.
    let mut cp = host.checkpoint();
    assert_eq!(cp.pets.player_mut().receive_damage(50), 50);
    assert!(cp.pets.player_mut().spend_mp(50));
    host.restore(cp.clone()).unwrap();
    let hp = host.state().pets.player().hp();
    let mp = host.state().pets.player().mp();
    let tp = host.state().pets.player().tp();
    let paid = Box::new(host.checkpoint());
    assert!(send(&mut host, Command::TogglePause));
    step(&mut host, 180);
    assert!(host.checkpoint() == *paid);
    assert!(send(&mut host, Command::TogglePause));
    let first_saved = capture(&host, model);
    first_saved.validate().unwrap();
    let profile = Profile::new("PassivePhase".into()).unwrap();
    let journal = Journal::new(&profile, first_saved.clone())
        .unwrap()
        .first_commit();
    let store = Store::new(&path, &profile).unwrap();
    store.commit(None, &journal).unwrap();
    let disk = SaveStore::new(&path, first_saved.zone);
    disk.write(first_saved.clone()).unwrap();
    let first = store.load().unwrap().unwrap();
    assert_eq!(first.active(), disk.read().unwrap());
    let mut resumed = Box::new(restore(station(), first.active()));
    assert!(resumed.checkpoint() == host.checkpoint());
    step(&mut host, 112);
    step(&mut resumed, 112);
    assert!(resumed.checkpoint() == host.checkpoint());
    assert_eq!(host.state().puppetmaster.player.pulse, 179);
    assert_eq!(host.state().pets.player().hp(), hp);
    assert_eq!(host.state().pets.player().mp(), mp);
    let second_saved = capture(&host, first_saved.clone());
    let candidate = first.checkpoint(second_saved.clone()).unwrap();
    store.commit(Some(first.revision()), &candidate).unwrap();
    disk.write(second_saved.clone()).unwrap();
    let second = store.load().unwrap().unwrap();
    assert_eq!(second.active(), disk.read().unwrap());
    let mut cold = Box::new(restore(station(), second.active()));
    assert!(cold.checkpoint() == host.checkpoint());
    step(&mut host, 1);
    step(&mut cold, 1);
    assert!(cold.checkpoint() == host.checkpoint());
    assert_eq!(host.state().puppetmaster.player.pulse, 0);
    assert_eq!(host.state().pets.player().hp(), hp + 3);
    assert_eq!(host.state().pets.player().mp(), mp + 3);
    assert_eq!(host.state().pets.player().tp(), tp);
    assert_eq!(host.state().wallet.gil(), initial_gil - 15_000);
    step(&mut host, 179);
    step(&mut cold, 179);
    assert!(cold.checkpoint() == host.checkpoint());
    assert_eq!(host.state().pets.player().hp(), hp + 3);
    step(&mut host, 1);
    step(&mut cold, 1);
    assert!(cold.checkpoint() == host.checkpoint());
    assert_eq!(host.state().pets.player().hp(), hp + 6);
    assert_eq!(host.state().pets.player().mp(), mp + 6);
    assert!(send(
        &mut cold,
        Command::UsePuppetmasterAbility(Ability::Deactivate)
    ));
    assert_eq!(cold.state().puppetmaster.player.generation, 0);
    assert_eq!(cold.state().puppetmaster.player.pulse, 0);
    assert!(
        cold.state().puppetmaster.recast(Ability::Activate) > 0,
        "injured retirement cannot refund Activate"
    );
    assert!(send(
        &mut cold,
        Command::ConfigurePuppetmaster {
            head: Head::Harlequin,
            frame: Frame::Harlequin
        }
    ));
    assert_eq!(cold.state().puppetmaster.player.pulse, 0);
    assert!(!send(
        &mut cold,
        Command::UsePuppetmasterAbility(Ability::Activate)
    ));
    assert_eq!(
        fs::read_dir(&path)
            .unwrap()
            .filter_map(Result::ok)
            .filter(|e| e.path().extension().is_some_and(|v| v == "bak"))
            .count(),
        0,
        "phase changes do not migrate the schema"
    );
    fs::remove_dir_all(path).unwrap();
}
