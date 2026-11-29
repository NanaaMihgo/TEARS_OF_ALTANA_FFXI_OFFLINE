//! Actual fresh cycle-2 testimony and attempt-2 admission. AF eligibility and the
//! first proof are seeded by the selected-travel fixture. Trusted Host::travel
//! exercises the ordinary travel adapter, not a full walking route or native
//! ToAU access. All subsequent witness, spell, victory, claim and cost receipts
//! come from real commands, authoritative combat and disk Continue.
use super::{
    puppetmaster_trial_selected_travel_tests::{engage, enter, room, seed, station, walk},
    puppetmaster_trial_source_record_tests::source_world,
};
use crate::{
    identity::CharacterEntry,
    journal::Store,
    save::{Camera, SaveStore},
    Host,
};
use std::{
    fs,
    sync::atomic::{AtomicU64, Ordering},
};
use world_core::{
    authority::{Authority, Command, Request},
    inventory::Item,
    pets,
    puppetmaster::Ability,
    puppetmaster_trial::{
        acquisition::{self, Stage},
        progress::Reason,
    },
    puppetmaster_trial_instance as instance,
    puppetmaster_trial_travel::Action,
    puppetmaster_trial_witness::{Action as SourceAction, Phase as WitnessPhase},
};
static NEXT: AtomicU64 = AtomicU64::new(0);
fn camera() -> Camera {
    Camera {
        yaw: 0.,
        pitch: 0.35,
        distance: 6.,
    }
}
fn command(host: &mut Host, command: Command) -> bool {
    host.receive(
        &Request {
            sequence: host.next_sequence(),
            command,
        }
        .encode()
        .unwrap(),
    )
    .unwrap()
}
fn action(host: &mut Host, action: Action) -> bool {
    command(host, Command::PuppetmasterTrialTravel(action))
}
fn source_action(host: &mut Host, action: SourceAction) -> bool {
    command(host, Command::PuppetmasterTrialSource(action))
}
fn step(host: &mut Host, ticks: usize) {
    for _ in 0..ticks {
        host.advance(1. / 60.).unwrap();
    }
}
fn keep() -> Authority {
    source_world()
        .with_puppetmaster_trial_runtime_content(true)
        .unwrap()
}

#[test]
fn puppetmaster_selected_retry_real_cycle2_capture_paid_keep_continue_claim_and_attempt2_once() {
    let path = std::env::temp_dir().join(format!(
        "ffxi-pup-real-retry-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir(&path).unwrap();
    let (entry, mut host, _) = seed(&path, false);
    let old_origin = host.state().puppetmaster_witness.origin().unwrap();
    let first = enter(&mut host, &path);
    engage(&mut host);
    let circle = host
        .state()
        .area
        .as_ref()
        .unwrap()
        .actor(instance::CIRCLE_ACTORS[0])
        .unwrap()
        .home;
    walk(&mut host, circle, 2.2);
    assert!(action(&mut host, Action::Exit));
    assert_eq!(
        host.state().puppetmaster_trial.progress.reason(),
        Reason::Withdraw
    );
    let target = host.pending_world_selection().unwrap();
    let source_store = SaveStore::new(&path, instance::RETURN_SCENE);
    host.service_travel_selected(station(), source_store.clone(), camera(), target)
        .unwrap();
    assert_eq!(host.state().puppetmaster_trial.progress.attempts(), 1);
    assert_eq!(host.state().inventory.count(Item::PuppetmasterTestimony), 0);
    assert!(source_action(&mut host, SourceAction::AcceptProof));
    assert_eq!(host.state().puppetmaster_trial.proof.cycle(), 2);
    assert_eq!(
        host.state().puppetmaster_witness.phase(),
        WitnessPhase::Idle
    );
    assert_eq!(
        host.state().puppetmaster_witness.last_resolved(),
        old_origin.serial
    );
    assert!(!source_action(&mut host, SourceAction::ClaimProof));
    assert!(!action(&mut host, Action::Invite));
    assert!(!action(&mut host, Action::Enter));

    // Explicit adapter-level travel. There is no reconstructed Won round,
    // assigned source HP, resolved witness injection or free testimony here.
    let keep_store = SaveStore::new(&path, world_core::puppetmaster_trial_witness::SOURCE_SCENE);
    host.travel(keep(), keep_store.clone(), camera()).unwrap();
    assert_eq!(
        host.state().puppetmaster_witness.phase(),
        WitnessPhase::Idle
    );
    assert!(command(
        &mut host,
        Command::SelectTarget(Some(acquisition::SOURCE_ACTOR))
    ));
    assert!(command(&mut host, Command::Engage));
    assert!(command(&mut host, Command::Disengage));
    assert_eq!(
        host.state().puppetmaster_witness.phase(),
        WitnessPhase::Captured
    );
    let captured = host.state().puppetmaster_witness.origin().unwrap();
    assert_eq!(captured.cycle, 2);
    assert!(captured.serial > old_origin.serial);
    assert!(host.state().practice.unwrap().active());
    assert_eq!(host.state().inventory.count(Item::PuppetmasterTestimony), 0);
    assert!(command(
        &mut host,
        Command::UsePuppetmasterAbility(Ability::Activate)
    ));
    for _ in 0..120 {
        if host.state().pets.player().placed() {
            break;
        }
        step(&mut host, 1);
    }
    assert!(host.state().pets.player().placed());
    assert!(command(&mut host, Command::PetOrder(pets::Command::Attack)));
    for _ in 0..1800 {
        if host.state().puppetmaster_toolkit.player.pending.is_some() {
            break;
        }
        step(&mut host, 1);
        assert!(
            host.state().health.hp > 0,
            "living finite-resource source fixture"
        );
    }
    assert!(host.state().puppetmaster_toolkit.player.pending.is_some());
    assert!(
        host.state()
            .puppetmaster_toolkit
            .player
            .pending
            .unwrap()
            .paid_mp
            > 0
    );
    assert_eq!(
        host.state().puppetmaster_witness.phase(),
        WitnessPhase::Captured
    );
    let paid_mp = host.state().pets.player().mp();
    host.save(&keep_store, camera()).unwrap();
    let paid = host.saved_record(&keep_store).unwrap();
    let profile = entry.view().profile.as_ref().unwrap().clone();
    drop(host);
    drop(entry);

    let mut entry = CharacterEntry::load(&path);
    // The137 outside-instance record requires runtime capability at Keep too.
    let mut host = Host::new(keep(), entry.gate(), keep_store.clone());
    host.continue_character(&mut entry).unwrap();
    assert_eq!(host.saved_record(&keep_store).unwrap(), paid);
    assert_eq!(host.state().pets.player().mp(), paid_mp);
    assert_eq!(host.state().puppetmaster_witness.origin(), Some(captured));
    for _ in 0..24000 {
        if host.state().puppetmaster_trial.proof.stage() == Stage::Ready {
            break;
        }
        assert!(
            host.state().health.hp > 0,
            "actual cycle2 source victory must be living"
        );
        step(&mut host, 1);
    }
    assert_eq!(host.state().puppetmaster_trial.proof.stage(), Stage::Ready);
    assert_eq!(
        host.state().puppetmaster_witness.phase(),
        WitnessPhase::Witnessed
    );
    assert_eq!(
        host.state().practice.unwrap().outcome,
        world_core::practice::Outcome::Won
    );
    assert_eq!(host.state().practice.unwrap().enemy_hp, 0);
    let resolved = host.state().puppetmaster_witness.origin().unwrap();
    assert_eq!(resolved.serial, captured.serial);
    assert_eq!(resolved.cycle, 2);
    assert!(resolved.resolution_tick >= resolved.capture_tick);
    assert_eq!(host.state().inventory.count(Item::PuppetmasterTestimony), 0);
    assert!(command(
        &mut host,
        Command::UsePuppetmasterAbility(Ability::Deactivate)
    ));
    host.travel(station(), source_store.clone(), camera())
        .unwrap();
    assert_eq!(host.state().puppetmaster_witness.origin(), Some(resolved));
    assert!(source_action(&mut host, SourceAction::ClaimProof));
    assert!(!source_action(&mut host, SourceAction::ClaimProof));
    assert_eq!(host.state().inventory.count(Item::PuppetmasterTestimony), 1);
    assert_eq!(host.state().puppetmaster_trial.proof.stage(), Stage::Issued);
    assert!(action(&mut host, Action::Invite));
    assert!(action(&mut host, Action::Enter));
    let second = host.pending_world_selection().unwrap();
    assert_ne!(second, first);
    let hp = host.state().health.hp;
    let arena_store = SaveStore::new(&path, instance::SCENE);
    host.service_travel_selected(room(true), arena_store.clone(), camera(), second)
        .unwrap();
    assert_eq!(host.state().puppetmaster_trial.progress.attempts(), 2);
    assert_eq!(host.state().puppetmaster_trial.proof.cycle(), 2);
    assert_eq!(host.state().puppetmaster_trial.proof.stage(), Stage::Spent);
    assert_eq!(host.state().inventory.count(Item::PuppetmasterTestimony), 0);
    assert!(host.state().health.hp <= hp);
    assert_eq!(host.state().puppetmaster_witness.origin(), Some(resolved));
    let store = Store::new(&path, &profile).unwrap();
    let bytes = fs::read(store.path()).unwrap();
    assert!(host
        .service_travel_selected(room(true), arena_store.clone(), camera(), second)
        .is_err());
    assert_eq!(fs::read(store.path()).unwrap(), bytes);
    drop(host);
    drop(entry);
    let mut entry = CharacterEntry::load(&path);
    let mut host = Host::new(room(true), entry.gate(), arena_store.clone())
        .with_world_selection(second)
        .unwrap();
    host.continue_character(&mut entry).unwrap();
    assert_eq!(host.world_selection(), Some(second));
    assert_eq!(host.state().puppetmaster_trial.progress.attempts(), 2);
    assert_eq!(host.state().inventory.count(Item::PuppetmasterTestimony), 0);
    assert_eq!(host.state().puppetmaster_witness.origin(), Some(resolved));
    assert_eq!(
        host.saved_record(&arena_store)
            .unwrap()
            .world_selection()
            .unwrap(),
        second
    );
    fs::remove_dir_all(path).unwrap();
}
