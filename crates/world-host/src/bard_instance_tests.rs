//! Actual selected PUP instance transactions with retained Bard state. The
//! advanced PUP AF/source/skill history, prior Bard training and completed song
//! below are analytical prerequisites. This proves neither their acquisition,
//! ordinary Bard/PUP job admission, native routing, owned appearance nor human
//! play. Entry, testimony payment, melee admission, cold Continue, grounded
//! circle withdrawal and checked return below use the actual Host paths.
use super::{
    puppetmaster_trial_instance_record_tests::ready135,
    puppetmaster_trial_selected_travel_tests as pup,
};
use crate::{
    identity::CharacterEntry,
    journal::{Journal, Store},
    save::{self, Camera, SaveStore, Snapshot},
    Host,
};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};
use world_core::{
    authority::{Authority, Command, Request},
    bard_catalog::SongId,
    bard_effects::BuffTarget,
    bard_knowledge::Skill,
    bard_music::{self, Aim, Capture, Source},
    bard_tempo::Channel,
    inventory::Item,
    jobs::{ChangeContext, Job},
    loadout::Slot,
    pets::Recipient,
    puppetmaster_trial::progress::Reason,
    puppetmaster_trial_instance as instance,
    puppetmaster_trial_travel::Action,
    WorldSelection,
};

struct Temporary(PathBuf);
impl Temporary {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "ffxi-bard-pup-instance-{}-{stamp}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
}
impl Drop for Temporary {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn camera() -> Camera {
    Camera {
        yaw: 0.,
        pitch: 0.35,
        distance: 6.,
    }
}
fn march() -> SongId {
    SongId::new(419).unwrap()
}
fn station() -> Authority {
    pup::station()
        .with_bard_content(true)
        .unwrap()
        .with_bard_tempo_content(true)
        .unwrap()
}
fn room() -> Authority {
    pup::room(true)
        .with_bard_content(true)
        .unwrap()
        .with_bard_tempo_content(true)
        .unwrap()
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
fn step(host: &mut Host, ticks: usize) {
    for _ in 0..ticks {
        host.advance(1. / 60.).unwrap();
    }
}
fn prior_current_pup() -> Snapshot {
    let mut saved = ready135();
    assert!(saved.puppetmaster_instance.adopt());
    assert!(saved.puppetmaster_trial_runtime.adopt());
    assert_eq!(saved.career.main(), Some(Job::Puppetmaster));
    assert_eq!(world_core::melee_skills::career_level(saved.career), 70);
    assert!(saved.bard_knowledge.adopt());
    assert!(saved.bard_runtime.adopt());
    assert!(saved.bard_effects.adopt());
    assert!(saved.bard_tempo.adopt());
    let context = ChangeContext {
        alive: true,
        at_job_change_location: true,
        ..Default::default()
    };
    // Typed prior career/knowledge/payment/release inputs, never job packets or
    // serialized gate edits. No prior live Bard cast or scroll source is claimed.
    let rules = world_core::job_content::rules_for(saved.career).unwrap();
    assert!(saved.career.change_main(Job::Bard, context, rules).unwrap());
    let range = saved.inventory.equipped(Slot::Range);
    assert!({
        let portable_data = saved.data_mut();
        portable_data
            .inventory
            .equip_slot(Slot::Range, None, portable_data.career)
    });
    let target = world_core::campaign::progression()
        .unwrap()
        .threshold(50)
        .unwrap();
    {
        let portable_data = saved.data_mut();
        portable_data
            .career
            .award(target - portable_data.career.xp_of(Job::Bard), rules)
    }
    .unwrap();
    assert_eq!(world_core::melee_skills::career_level(saved.career), 50);
    assert!(saved.bard_knowledge.learn(march()).unwrap());
    let quote = bard_music::quote(
        march(),
        Capture {
            main_bard: true,
            level: 50,
            singing: 0,
            instrument_skill: 0,
            instrument: None,
            charisma: 50,
            ranks: [0; 9],
            magic_haste: 0,
            soul_voice: false,
            nightingale: false,
            troubadour: false,
            pianissimo: false,
        },
    )
    .unwrap();
    assert!({
        let portable_data = saved.data_mut();
        portable_data.bard_runtime.begin(
            Source::Player,
            (portable_data.zone, portable_data.area_identity),
            quote,
            Aim::Party,
        )
    }
    .unwrap());
    for _ in 0..quote.casting {
        saved.bard_runtime.tick();
        saved.clock.tick();
    }
    let released = saved
        .bard_runtime
        .take_ready(Source::Player)
        .unwrap()
        .unwrap();
    assert!(saved
        .bard_effects
        .apply_beneficial(
            BuffTarget::Friendly(Recipient::Player),
            released.origin,
            released.quote
        )
        .unwrap());
    {
        let portable_data = saved.data_mut();
        portable_data
            .bard_knowledge
            .award_successful_song(portable_data.career, None)
    }
    .unwrap();
    assert!(saved
        .career
        .change_main(Job::Puppetmaster, context, rules)
        .unwrap());
    assert!({
        let portable_data = saved.data_mut();
        portable_data
            .inventory
            .equip_slot(Slot::Range, range, portable_data.career)
    });
    saved.bard_runtime.ko_or_job_change();
    assert_eq!(saved.career.main(), Some(Job::Puppetmaster));
    assert_eq!(world_core::melee_skills::career_level(saved.career), 70);
    assert_eq!(saved.bard_knowledge.raw(Skill::Singing), 1);
    assert!(saved.bard_effects.modifiers(Recipient::Player).haste > 0);
    assert_eq!(
        saved.bard_runtime.song_recast(Source::Player, march()),
        quote.recast - quote.casting
    );
    assert_eq!(saved.bard_tempo.receipts().count(), 0);
    saved.validate().unwrap();
    saved
}
fn seed(path: &Path, saved: Snapshot) -> (CharacterEntry, Host) {
    let mut entry = CharacterEntry::load(path);
    entry.create("BardPupInstance".into()).unwrap();
    let profile = entry.view().profile.as_ref().unwrap().clone();
    let journal = Journal::new(&profile, saved.clone())
        .unwrap()
        .first_commit();
    Store::new(path, &profile)
        .unwrap()
        .commit(None, &journal)
        .unwrap();
    let mut host = Host::new(station(), entry.gate(), SaveStore::new(path, saved.zone));
    host.continue_character(&mut entry).unwrap();
    assert_eq!(host.checkpoint(), crate::checkpoint(&(saved.clone())));
    (entry, host)
}
fn cold(path: &Path, selection: WorldSelection) -> (CharacterEntry, Host) {
    let mut entry = CharacterEntry::load(path);
    let inside = selection != WorldSelection::ordinary(instance::RETURN_SCENE);
    let mut host = Host::new(
        if inside { room() } else { station() },
        entry.gate(),
        SaveStore::new(
            path,
            if inside {
                instance::SCENE
            } else {
                instance::RETURN_SCENE
            },
        ),
    )
    .with_world_selection(selection)
    .unwrap();
    host.continue_character(&mut entry).unwrap();
    (entry, host)
}
fn assert_current_music(host: &Host, original: &Snapshot) {
    let elapsed = host.state().clock.ticks() - original.clock.ticks();
    let mut expected_runtime = original.bard_runtime;
    let mut expected_effects = original.bard_effects;
    for _ in 0..elapsed {
        expected_runtime.tick();
        expected_effects.tick([true; 7]).unwrap();
    }
    assert_eq!(
        host.state().bard_runtime.character(),
        expected_runtime.character()
    );
    assert_eq!(
        host.state().bard_effects.character(),
        expected_effects.character()
    );
    assert_eq!(host.state().bard_knowledge, original.bard_knowledge);
    assert!(host.state().bard_tempo.adopted());
    assert_eq!(host.state().career.main(), Some(Job::Puppetmaster));
}
fn approach_mentor(host: &mut Host) {
    for _ in 0..600 {
        let mentor = host
            .state()
            .npcs
            .iter()
            .find(|n| n.id == instance::MENTOR_ACTOR)
            .unwrap()
            .position;
        let delta = mentor - host.state().player.position;
        if delta.length() <= 2. {
            assert!(command(
                host,
                Command::Input {
                    movement: glam::Vec2::ZERO,
                    yaw: 0.
                }
            ));
            step(host, 1);
            return;
        }
        assert!(command(
            host,
            Command::Input {
                movement: glam::Vec2::Y,
                yaw: (-delta.x).atan2(-delta.z)
            }
        ));
        step(host, 1);
        assert!(host.state().health.hp > 0);
    }
    panic!("actual grounded movement did not approach the live mentor");
}
fn assert_instance_bytes(path: &Path) {
    let entry = CharacterEntry::load(path);
    let store = Store::new(path, entry.view().profile.as_ref().unwrap()).unwrap();
    let bytes = fs::read(store.path()).unwrap();
    assert_eq!(&bytes[8..12], &127u32.to_le_bytes());
    let worlds = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
    for index in 0..worlds {
        let at = 48 + index * save::BARD_TEMPO_SIZE;
        assert_eq!(&bytes[at + 8..at + 12], &143u32.to_le_bytes());
    }
    let at = 48 + worlds * save::BARD_TEMPO_SIZE;
    assert_eq!(&bytes[at..at + 4], b"PIS1");
    assert_eq!(
        &bytes[at + 8..at + 12],
        &(save::BARD_TEMPO_SIZE as u32).to_le_bytes()
    );
    assert_eq!(&bytes[at + 16 + 8..at + 16 + 12], &143u32.to_le_bytes());
    let loaded = store.load().unwrap().unwrap();
    assert!(loaded.active_instance().is_some());
}

#[test]
fn bard_instance_actual_pup_paid_swing_cold_continue_withdraw_and_current_return() {
    let root = Temporary::new();
    let original = prior_current_pup();
    let (entry, mut host) = seed(&root.0, original.clone());
    let testimony = original.inventory.count(Item::PuppetmasterTestimony);
    assert_eq!(testimony, 1);
    assert!(action(&mut host, Action::Invite));
    assert!(action(&mut host, Action::Enter));
    let selected = host.pending_world_selection().unwrap();
    host.service_travel_selected(
        room(),
        SaveStore::new(&root.0, instance::SCENE),
        camera(),
        selected,
    )
    .unwrap();
    assert_eq!(host.world_selection(), Some(selected));
    assert!(host.state().puppetmaster_instance.active());
    let binding = host.state().puppetmaster_instance.binding().unwrap();
    assert_eq!(binding.return_scene, original.zone);
    assert_eq!(binding.return_population, original.area_identity);
    let mut paid_inventory = original.inventory;
    assert!(paid_inventory.remove(Item::PuppetmasterTestimony, 1));
    assert_eq!(host.state().inventory, paid_inventory);
    assert_eq!(host.state().wallet, original.wallet);
    assert_eq!(
        host.state().health.hp,
        original.health.hp.min(host.state().resource_caps().hp)
    );
    assert_eq!(
        host.state().magic.mana,
        original.magic.mana.min(host.state().resource_caps().mp)
    );
    assert_current_music(&host, &original);
    pup::engage(&mut host);
    approach_mentor(&mut host);
    assert!(
        command(&mut host, Command::Attack),
        "actual ordinary PUP admission: {:?}",
        host.state().auto_attack_blocker()
    );
    let admitted = host
        .state()
        .bard_tempo
        .receipt(Channel::PlayerMelee)
        .expect("retained March must affect the paid ordinary cycle");
    assert_eq!(
        admitted.march,
        host.state().bard_effects.modifiers(Recipient::Player).haste
    );
    assert_eq!(admitted.observed_remaining, admitted.base_paid);
    assert!(
        host.state()
            .bard_tempo
            .effective_remaining(Channel::PlayerMelee)
            .unwrap()
            < admitted.base_paid
    );
    assert_eq!(host.state().practice.unwrap().player_swing, Some(0));
    step(&mut host, 4);
    assert_eq!(host.state().practice.unwrap().player_swing, Some(4));
    let paid = host.checkpoint();
    let receipt = paid.bard_tempo.receipt(Channel::PlayerMelee).unwrap();
    assert_eq!(receipt.base_paid, admitted.base_paid);
    assert_eq!(receipt.observed_remaining, admitted.base_paid - 4);
    assert_eq!(
        receipt.observed_remaining,
        u32::from(paid.practice.unwrap().cooldown)
    );
    assert_current_music(&host, &original);
    let arena_store = SaveStore::new(&root.0, instance::SCENE);
    host.save(&arena_store, camera()).unwrap();
    assert_instance_bytes(&root.0);
    drop(host);
    drop(entry);
    let (entry, mut host) = cold(&root.0, selected);
    assert_eq!(host.checkpoint(), paid.clone());
    assert_eq!(
        host.state().bard_tempo.receipt(Channel::PlayerMelee),
        Some(receipt)
    );
    assert_current_music(&host, &original);
    step(&mut host, 1);
    assert_eq!(host.state().practice.unwrap().player_swing, Some(5));
    assert_eq!(
        host.state()
            .bard_tempo
            .receipt(Channel::PlayerMelee)
            .unwrap()
            .observed_remaining,
        receipt.observed_remaining - 1
    );
    // Grounded movement to the circle leaves the paid recovery live. This
    // short proof checks payment and travel, not native damage or a victory.
    let circle = host
        .state()
        .area
        .as_ref()
        .unwrap()
        .actor(instance::CIRCLE_ACTORS[0])
        .unwrap()
        .home;
    pup::walk(&mut host, circle, 2.2);
    assert!(host.state().health.hp > 0);
    let before_exit = host.checkpoint();
    let recovering = before_exit
        .bard_tempo
        .receipt(Channel::PlayerMelee)
        .expect("the same paid recovery must still exist at actual circle withdrawal");
    assert_eq!(recovering.base_paid, admitted.base_paid);
    assert_eq!(recovering.march, admitted.march);
    assert!(recovering.observed_remaining > 0);
    assert_eq!(
        recovering.observed_remaining,
        u32::from(before_exit.practice.unwrap().cooldown)
    );
    assert!(before_exit.practice.unwrap().player_swing.is_none());
    assert!(
        before_exit
            .bard_tempo
            .effective_remaining(Channel::PlayerMelee)
            .unwrap()
            > 0
    );
    assert!(action(&mut host, Action::Exit));
    assert_eq!(host.state().clock, before_exit.clock);
    assert_eq!(
        host.state().puppetmaster_trial.progress.reason(),
        Reason::Withdraw
    );
    assert!(host
        .state()
        .bard_tempo
        .receipt(Channel::PlayerMelee)
        .is_none());
    assert_current_music(&host, &original);
    let current = host.checkpoint();
    let returning = host.pending_world_selection().unwrap();
    assert_eq!(returning, WorldSelection::ordinary(instance::RETURN_SCENE));
    let home_store = SaveStore::new(&root.0, instance::RETURN_SCENE);
    host.service_travel_selected(station(), home_store.clone(), camera(), returning)
        .unwrap();
    assert_eq!(host.world_selection(), Some(returning));
    assert!(!host.state().puppetmaster_instance.active());
    assert_eq!(host.state().inventory, current.inventory);
    assert_eq!(host.state().inventory.count(Item::PuppetmasterTestimony), 0);
    assert_eq!(host.state().wallet, current.wallet);
    assert_eq!(host.state().health, current.health);
    assert_eq!(host.state().magic.mana, current.magic.mana);
    assert_eq!(host.state().bard_tempo, current.bard_tempo);
    assert_current_music(&host, &original);
    assert!(host.state().clock.ticks() > original.clock.ticks());
    assert!(
        host.state()
            .bard_runtime
            .song_recast(Source::Player, march())
            < original.bard_runtime.song_recast(Source::Player, march())
    );
    assert!(!action(&mut host, Action::Report));
    host.save(&home_store, camera()).unwrap();
    let returned = host.checkpoint();
    drop(host);
    drop(entry);
    let (_entry, host) = cold(&root.0, returning);
    assert_eq!(host.checkpoint(), returned.clone());
    assert_current_music(&host, &original);
    let entry = CharacterEntry::load(&root.0);
    let journal = Store::new(&root.0, entry.view().profile.as_ref().unwrap())
        .unwrap()
        .load()
        .unwrap()
        .unwrap();
    assert!(journal.active_instance().is_none());
    assert_eq!(
        journal.active(),
        crate::snapshot_checkpoint(&(returned.clone()), instance::RETURN_SCENE, camera())
    );
    assert!(world_core::job_access::enabled(Job::Bard));
}
