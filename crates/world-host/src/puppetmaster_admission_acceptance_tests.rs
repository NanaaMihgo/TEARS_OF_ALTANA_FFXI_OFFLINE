//! Final ordinary admission through the production gate and actual Host packets.
//! Prior XP/caps, quest eligibility, training and finite resources are explicitly
//! analytical. Service/source floors are analytical, not native town/road proof.
//! No saved PUP main-byte substitution, injected live outcome or paid receipt.
use crate::{
    identity::{Appearance, CharacterEntry},
    journal::Store,
    save::{self, SaveStore},
    Host,
};
use glam::{Vec2, Vec3};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};
use world_core::{
    area::{Actor, Binding, Definition, Role},
    artifact_chains::Piece,
    authority::{Authority, Checkpoint, Command, Request},
    campaign::{self, Campaign},
    collision::CollisionWorld,
    currency::Wallet,
    inventory::Item,
    jobs::{ChangeContext, Job},
    loadout::Slot,
    puppetmaster::{self as pup, Ability},
    puppetmaster_rewards::Component,
};

const ENEMY: u32 = 0x01064007;
#[derive(Clone, Copy)]
enum World {
    Home,
    Field,
}
impl World {
    fn scene(self) -> u64 {
        match self {
            Self::Home => campaign::SOUTHERN_SAN_DORIA,
            Self::Field => {
                world_core::landscapes::VERIFIED
                    .iter()
                    .find(|r| r.area == 100)
                    .unwrap()
                    .scene
            }
        }
    }
}
struct Temporary(PathBuf);
impl Temporary {
    fn new() -> Self {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let serial = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "ffxi-pup-final-admission-{}-{nanos}-{serial}",
            std::process::id()
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
    fn files(&self) -> Vec<(std::ffi::OsString, Vec<u8>)> {
        let mut files: Vec<_> = fs::read_dir(&self.0)
            .unwrap()
            .map(|row| {
                let row = row.unwrap();
                assert!(row.file_type().unwrap().is_file());
                (row.file_name(), fs::read(row.path()).unwrap())
            })
            .collect();
        files.sort_by(|a, b| a.0.cmp(&b.0));
        files
    }
}
impl Drop for Temporary {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn enabled() {
    assert!(
        world_core::job_access::enabled(Job::Puppetmaster),
        "final proof requires the real production candidate gate; no test override"
    );
    assert_eq!(world_core::job_access::blocker(Job::Puppetmaster), None);
}
fn camera() -> save::Camera {
    save::Camera {
        yaw: 0.,
        pitch: 0.35,
        distance: 6.,
    }
}
fn context() -> ChangeContext {
    ChangeContext {
        alive: true,
        at_job_change_location: true,
        ..Default::default()
    }
}
fn authority(world: World, complete: bool) -> Authority {
    let (ordinal, spawn, actors) = match world {
        World::Home => {
            let spawn = Vec3::from_array(campaign::INITIAL_HOME);
            // Exact existing source identities on an explicitly analytical
            // floor beside the real campaign job-service coordinates.
            (
                230,
                spawn,
                vec![
                    Actor {
                        id: world_core::puppetmaster_gear::STATION,
                        source_row: 97,
                        name: "Endracion".into(),
                        home: spawn + Vec3::new(0., 0., 2.),
                        radius: 0.3,
                        height: 1.8,
                        role: Role::Interactable,
                    },
                    Actor {
                        id: world_core::puppetmaster_gear::SUPPLIER,
                        source_row: 128,
                        name: "Valeriano".into(),
                        home: spawn + Vec3::new(2., 0., 0.),
                        radius: 0.3,
                        height: 1.8,
                        role: Role::Interactable,
                    },
                ],
            )
        }
        World::Field => {
            let native = world_core::enemies::builtin()
                .unwrap()
                .actor(ENEMY)
                .unwrap();
            (
                100,
                Vec3::ZERO,
                vec![Actor {
                    id: ENEMY,
                    source_row: ENEMY & 0xfff,
                    name: native.key.clone(),
                    home: Vec3::new(1.9, 0., 0.),
                    radius: 0.3,
                    height: 1.8,
                    role: Role::Hostile,
                }],
            )
        }
    };
    let area = Arc::new(
        Definition::new_with_spawn(
            Binding {
                scene: world.scene(),
                area_ordinal: ordinal,
                entity_slot: 6720 + u32::from(ordinal),
                entity_source: 91,
                area_source: 92,
            },
            actors,
            spawn,
        )
        .unwrap(),
    );
    if matches!(world, World::Field) {
        world_core::enemies::builtin()
            .unwrap()
            .validate_area(&area)
            .unwrap();
    }
    let (x, z) = (spawn.x, spawn.z);
    // The floor ends short of the retail Endracion: he stays at his home.
    Authority::new_area(
        CollisionWorld::new([
            [
                [x - 24., 0., z - 24.],
                [x + 24., 0., z + 10.],
                [x + 24., 0., z - 24.],
            ],
            [
                [x - 24., 0., z - 24.],
                [x - 24., 0., z + 10.],
                [x + 24., 0., z + 10.],
            ],
        ]),
        Vec2::new(x, z),
        world.scene(),
        area,
    )
    .unwrap()
    .with_control_content(true)
    .unwrap()
    .with_additional_content(true)
    .unwrap()
    .with_clouds_content(true)
    .unwrap()
    .with_royal_content(true)
    .unwrap()
    .with_stars_content(true)
    .unwrap()
    .with_attribute_content(true)
    .unwrap()
    .with_physical_content(true)
    .unwrap()
    .with_progression_gear_content(true)
    .unwrap()
    .with_combat_family_content(true)
    .unwrap()
    .with_party_ability_content(true)
    .unwrap()
    .with_weapon_skill_content(true)
    .unwrap()
    .with_puppetmaster_trial_source_content(true)
    .unwrap()
    .with_puppetmaster_trial_runtime_content(true)
    .unwrap()
    .with_puppetmaster_stringing_content(true)
    .unwrap()
    .with_puppetmaster_auxiliary_content(true)
    .unwrap()
    .with_puppetmaster_gear_effects_content(true)
    .unwrap()
    .with_puppetmaster_complete_content(complete)
    .unwrap()
}
fn send(host: &mut Host, command: Command) -> bool {
    let bytes = Request {
        sequence: host.next_sequence(),
        command,
    }
    .encode()
    .unwrap();
    host.receive(&bytes)
        .unwrap_or_else(|error| panic!("Actual {command:?}: {error}"))
}
fn refusal(host: &mut Host, command: Command) {
    let before = Box::new(host.checkpoint());
    assert!(!send(host, command));
    assert_eq!(&host.checkpoint(), before.as_ref());
}
fn step(host: &mut Host, frames: usize) {
    for _ in 0..frames {
        host.advance(1. / 60.).unwrap();
    }
}
fn melee_deliveries(host: &Host, generation: u32) -> usize {
    host.state()
        .battle
        .entries()
        .iter()
        .filter(|event| {
            matches!(event.kind,
                world_core::battle::Kind::PetHit {
                    pet:world_core::pets::Recipient::PlayerPet { generation:source },
                    target:world_core::pets::Target::Enemy(target),outgoing:true,..
                } if source==generation && target==ENEMY
            )
        })
        .count()
}
fn fresh(root: &Path, job: Job, complete: bool) -> (CharacterEntry, Box<Host>, SaveStore) {
    let mut entry = CharacterEntry::load(root);
    entry
        .create_with_starting_job("Admission".into(), Appearance::Default, Some(job))
        .unwrap();
    entry.enter(String::new()).unwrap();
    let store = SaveStore::new(root, World::Home.scene());
    let mut host = Box::new(Host::new(
        authority(World::Home, complete),
        entry.gate(),
        store.clone(),
    ));
    host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
        .unwrap();
    (entry, host, store)
}
fn cold(root: &Path, world: World, complete: bool) -> (CharacterEntry, Box<Host>, SaveStore) {
    let mut entry = CharacterEntry::load(root);
    let store = SaveStore::new(root, world.scene());
    let mut host = Box::new(Host::new(
        authority(world, complete),
        entry.gate(),
        store.clone(),
    ));
    assert_eq!(
        host.next_sequence(),
        0,
        "network sequence is session-local, not a saved receipt"
    );
    host.continue_character(&mut entry).unwrap();
    (entry, host, store)
}
fn fund(cp: &mut Checkpoint, gil: u32) {
    // Finite prior resources, explicitly analytical; not a reward outcome.
    let mut bytes = cp.wallet.prepare().encode();
    bytes[16..20].copy_from_slice(&gil.to_le_bytes());
    cp.wallet = Wallet::decode(&bytes).unwrap();
}
fn train(cp: &mut Checkpoint, level: u8) {
    let rules = world_core::job_content::rules_for(cp.career).unwrap();
    let job = cp.career.main().unwrap();
    let target = campaign::progression().unwrap().threshold(level).unwrap();
    assert!(
        cp.career.xp_of(job) <= target,
        "fixture cannot silently reduce an existing earned level"
    );
    {
        let portable_data = cp.data_mut();
        portable_data
            .career
            .award(target - portable_data.career.xp_of(job), rules)
    }
    .unwrap();
    assert_eq!(cp.career.progress(job, rules).unwrap().level, level);
    {
        let portable_data = cp.data_mut();
        portable_data
            .party_battle
            .reconcile_level(portable_data.career)
    };
    {
        let portable_data = cp.data_mut();
        portable_data.tactical.abilities.reconcile(
            portable_data.career,
            true,
            portable_data.party_battle,
        )
    };
    {
        let portable_data = cp.data_mut();
        portable_data.paladin.reconcile(
            portable_data.career,
            true,
            portable_data.paladin_rewards.merits(),
        )
    };
    {
        let portable_data = cp.data_mut();
        portable_data.dark_knight.reconcile(
            portable_data.career,
            true,
            portable_data.dark_knight_rewards.merits(),
        )
    };
    {
        let portable_data = cp.data_mut();
        portable_data
            .support_abilities
            .reconcile(portable_data.career, true)
    };
    {
        let portable_data = cp.data_mut();
        portable_data
            .mnk_toolkit
            .reconcile(portable_data.career, true)
    };
}
fn prior_war30(host: &mut Host, gil: u32) {
    let mut cp = Box::new(host.checkpoint());
    train(&mut cp, 30);
    fund(&mut cp, gil);
    host.restore(*cp).unwrap();
}
fn starter(host: &mut Host) {
    let gil = host.state().wallet.gil();
    assert!(send(
        host,
        Command::AcquirePuppetmasterComponent(Component::Starter)
    ));
    assert_eq!(host.state().wallet.gil(), gil - 1000);
    assert_eq!(host.state().inventory.count(Item::Animator), 1);
    assert_eq!(host.state().puppetmaster_rewards.owned_heads(), 1);
    assert_eq!(host.state().puppetmaster_rewards.owned_frames(), 1);
    refusal(
        host,
        Command::AcquirePuppetmasterComponent(Component::Starter),
    );
}
fn main_pup(host: &mut Host) {
    assert!(send(host, Command::SelectJob(Job::Puppetmaster)));
    assert_eq!(host.state().career.main(), Some(Job::Puppetmaster));
    assert!(send(
        host,
        Command::EquipSlot {
            slot: Slot::Range,
            item: Some(Item::Animator)
        }
    ));
}
fn prior_cap75(host: &mut Host, job: Job, level: u8) {
    // Existing NON-PUP cap70 checkpoint and public Stars receipt/report build
    // explicitly analytical PRIOR HISTORY. This proves neither a Maat victory
    // nor a cap walk, and never substitutes generic Maat for PUP's own trial.
    let mut prior = Box::new(save::ordinary_ability_tests::solo_sample());
    let prior = prior.as_mut();
    assert_ne!(prior.career.main(), Some(Job::Puppetmaster));
    assert!(prior.stars.engage());
    assert!(prior.stars.damage_resolved(true, 0));
    assert!({
        let portable_data = prior.data_mut();
        portable_data.stars.leave(&mut portable_data.career)
    }
    .unwrap());
    assert!({
        let portable_data = prior.data_mut();
        portable_data.stars.report(&mut portable_data.career)
    }
    .unwrap());
    for member in world_core::party::Member::ALL {
        if prior.career.party().is_active(member) {
            assert!(prior.career.dismiss_companion(member).unwrap());
        }
    }
    let mut cp = Box::new(host.checkpoint());
    let prior_war_xp = cp.career.xp_of(Job::Warrior);
    cp.career = prior.career;
    cp.limit_break = prior.limit_break;
    cp.stars = prior.stars;
    let rules = world_core::job_content::rules_for(cp.career).unwrap();
    assert_eq!(rules.level_cap(), 75);
    if prior_war_xp > cp.career.xp_of(Job::Warrior) {
        assert!(cp
            .career
            .change_main(Job::Warrior, context(), rules)
            .unwrap());
        {
            let portable_data = cp.data_mut();
            portable_data.career.award(
                prior_war_xp - portable_data.career.xp_of(Job::Warrior),
                rules,
            )
        }
        .unwrap();
    }
    assert!(cp.career.change_main(job, context(), rules).unwrap());
    if cp
        .inventory
        .weapon
        .is_some_and(|item| !world_core::equipment::allowed(cp.career, item))
    {
        assert!({
            let portable_data = cp.data_mut();
            portable_data.inventory.equip(None, portable_data.career)
        });
    }
    {
        let portable_data = cp.data_mut();
        portable_data
            .inventory
            .reconcile_loadout(portable_data.career)
    };
    train(&mut cp, level);
    host.restore(*cp).unwrap();
}
fn prior_turbo(cp: &mut Checkpoint) {
    // Prior earned Turbo/AF receipt, not acquisition evidence in this test.
    // Below40 current level represents analytical prior delevel history.
    let row = world_core::puppetmaster_gear::step(Piece::Weapon);
    assert!(cp
        .puppetmaster_rewards
        .start_quest(Piece::Weapon, 10)
        .unwrap());
    assert!(cp
        .puppetmaster_rewards
        .record_victory(row.area, row.actor, 11)
        .unwrap());
    assert!(cp.puppetmaster_rewards.claim(Piece::Weapon).unwrap());
    cp.clock = world_core::clock::WorldClock::decode(20).unwrap();
    assert!(cp.inventory.add(Item::TurboAnimator, 1));
}
fn prior_elder(cp: &mut Checkpoint) {
    // Prior quest eligibility/history only, not a native quest-walk claim.
    assert!(cp.career.accept_elder_memories().unwrap());
    for item in world_core::support_job::ITEMS {
        assert!(cp.inventory.add(item, 1));
        assert_eq!(
            {
                let portable_data = cp.data_mut();
                portable_data
                    .career
                    .trade_elder_memories(&mut portable_data.inventory)
            },
            Some(item)
        );
    }
    assert!(cp.career.observe_support_zone());
}
fn checkpoint_save(host: &mut Host, store: &SaveStore) -> Box<Checkpoint> {
    let expected = Box::new(host.checkpoint());
    host.save(store, camera()).unwrap();
    expected
}

#[test]
fn puppetmaster_admission_actual_war30_paid_starter_pup1_and_two_cold_pending_continues() {
    enabled();
    let root = Temporary::new();
    let (entry, mut host, home_store) = fresh(&root.0, Job::Warrior, true);
    let identity = entry.view().profile.as_ref().unwrap().clone();
    prior_war30(&mut host, 999);
    refusal(
        &mut host,
        Command::AcquirePuppetmasterComponent(Component::Starter),
    );
    let mut cp = Box::new(host.checkpoint());
    fund(&mut cp, 1000);
    host.restore(*cp).unwrap();
    starter(&mut host);
    let war_xp = host.state().career.xp_of(Job::Warrior);
    main_pup(&mut host);
    assert_eq!(host.state().career.xp_of(Job::Warrior), war_xp);
    assert_eq!(pup::effective_level(host.state().career), 1);
    assert_eq!(host.state().wallet.gil(), 0);
    assert!(!host.state().puppetmaster_stringing.used());
    assert_eq!(host.state().inventory.count(Item::AutomatonOil), 0);
    for piece in Piece::EVERY {
        assert!(!host.state().puppetmaster_rewards.claimed(piece));
    }
    assert!(send(
        &mut host,
        Command::UsePuppetmasterAbility(Ability::Activate)
    ));
    let generation = host.state().pets.player().generation();
    assert!(generation > 0);
    assert_eq!(
        host.state().pets.player().profile_reference().unwrap().id,
        pup::profile(pup::Head::Harlequin, pup::Frame::Harlequin)
    );
    assert_eq!(
        host.state().puppetmaster.recast(Ability::Activate),
        Ability::Activate.recast(Default::default())
    );
    host.save(&home_store, camera()).unwrap();
    let field_store = SaveStore::new(&root.0, World::Field.scene());
    host.travel(authority(World::Field, true), field_store.clone(), camera())
        .unwrap();
    assert_eq!(host.state().pets.player().generation(), generation);
    assert!(send(&mut host, Command::SelectTarget(Some(ENEMY))));
    assert!(!host.state().pets.player().placed());
    assert_eq!(
        host.state().puppetmaster_ability_blocker(Ability::Deploy),
        Some("Wait for the automaton to arrive in this area")
    );
    refusal(&mut host, Command::UsePuppetmasterAbility(Ability::Deploy));
    step(&mut host, 1);
    let area = host.state().area.as_ref().unwrap();
    let arrived = host.state().pets.player();
    assert!(arrived.placed());
    assert_eq!(
        (arrived.scene(), arrived.population()),
        (area.binding().scene, area.identity())
    );
    assert!(send(
        &mut host,
        Command::UsePuppetmasterAbility(Ability::Deploy)
    ));
    // Harlequin may legitimately cast its level1 Dia before swinging. Let the
    // actual AI finish earlier choices; capture the first actual melee receipt.
    for _ in 0..800 {
        if host
            .state()
            .pets
            .player()
            .pending()
            .is_some_and(|pending| pending.action == pup::Action::Melee as u16)
        {
            break;
        }
        step(&mut host, 1);
        assert!(
            host.state().health.hp > 0,
            "ordinary PUP1 pending fixture must remain alive"
        );
    }
    let pending = host
        .state()
        .pets
        .player()
        .pending()
        .expect("actual autonomous pending");
    assert_eq!(pending.action, pup::Action::Melee as u16);
    assert_eq!((pending.paid_mp, pending.paid_tp), (0, 0));
    assert!(pending.remaining > 2);
    assert!(
        host.state().puppetmaster.player.pending.is_some()
            || host.state().puppetmaster_feedback.player.pending.is_some()
    );
    let paid = Box::new(host.checkpoint());
    host.save(&field_store, camera()).unwrap();
    let revision = Store::new(&root.0, &identity)
        .unwrap()
        .load()
        .unwrap()
        .unwrap()
        .revision();
    drop(host);
    drop(entry);
    let (entry, mut first, store) = cold(&root.0, World::Field, true);
    assert_eq!(&first.checkpoint(), paid.as_ref());
    assert_eq!(entry.view().profile.as_ref(), Some(&identity));
    assert_eq!(first.state().pets.player().generation(), generation);
    refusal(
        &mut first,
        Command::UsePuppetmasterAbility(Ability::Activate),
    );
    assert_eq!(
        first.next_sequence(),
        1,
        "fresh session advances its own real packet sequence"
    );
    step(&mut first, 1);
    let retained = Box::new(first.checkpoint());
    assert!(first.state().pets.player().pending().unwrap().remaining > 0);
    first.save(&store, camera()).unwrap();
    assert_eq!(
        Store::new(&root.0, &identity)
            .unwrap()
            .load()
            .unwrap()
            .unwrap()
            .revision(),
        revision + 1
    );
    drop(first);
    drop(entry);
    let (_entry, mut second, _store) = cold(&root.0, World::Field, true);
    assert_eq!(&second.checkpoint(), retained.as_ref());
    let remaining = second.state().pets.player().pending().unwrap().remaining;
    step(&mut second, usize::from(remaining));
    assert!(second.state().pets.player().pending().is_none());
    assert!(second.state().puppetmaster.player.pending.is_none());
    assert!(second
        .state()
        .puppetmaster_feedback
        .player
        .pending
        .is_none());
    assert!(second
        .state()
        .puppetmaster_feedback
        .player
        .channel
        .is_none());
    assert_eq!(
        melee_deliveries(&second, generation),
        1,
        "original retained melee delivers once, including a genuine miss/zero result"
    );
    assert_eq!(second.state().pets.player().generation(), generation);
    assert_eq!(second.state().wallet.gil(), 0);
    assert_eq!(second.state().inventory.count(Item::Animator), 1);
    assert_eq!(
        second.state().puppetmaster.recast(Ability::Activate),
        paid.puppetmaster.recast(Ability::Activate) - u32::from(remaining) - 1
    );
    step(&mut second, 2);
    assert_eq!(
        melee_deliveries(&second, generation),
        1,
        "completed receipt cannot replay in following recovery frames"
    );
    assert!(second.state().pets.player().pending().is_none());
    let journal = Store::new(&root.0, &identity)
        .unwrap()
        .load()
        .unwrap()
        .unwrap();
    assert_eq!(journal.world_count(), 2);
    assert!(
        journal
            .visited_worlds()
            .all(|s| s.puppetmaster_rewards.starter_earned()
                && s.inventory.count(Item::Animator) == 1)
    );
}

#[test]
fn puppetmaster_admission_fresh_candidate_has_no_assembly_kit_and_partial_entry_is_atomic() {
    enabled();
    let root = Temporary::new();
    let (_entry, mut host, _store) = fresh(&root.0, Job::Puppetmaster, true);
    assert_eq!(host.state().career.main(), Some(Job::Puppetmaster));
    assert_eq!(pup::effective_level(host.state().career), 1);
    assert!(host.state().inventory.weapon.is_none());
    assert_eq!(host.state().inventory.count(Item::Animator), 0);
    assert!(!host.state().puppetmaster_rewards.starter_earned());
    assert!(!host.state().pets.player().present());
    refusal(
        &mut host,
        Command::UsePuppetmasterAbility(Ability::Activate),
    );
    let partial = Temporary::new();
    let mut entry = CharacterEntry::load(&partial.0);
    entry
        .create_with_starting_job(
            "Partial".into(),
            Appearance::Default,
            Some(Job::Puppetmaster),
        )
        .unwrap();
    entry.enter(String::new()).unwrap();
    let store = SaveStore::new(&partial.0, World::Home.scene());
    let mut host = Box::new(Host::new(
        authority(World::Home, false),
        entry.gate(),
        store.clone(),
    ));
    let files = partial.files();
    let before = Box::new(host.checkpoint());
    assert!(host
        .begin_campaign_character(&entry, Some(Campaign::SanDoria))
        .is_err());
    assert_eq!(partial.files(), files);
    assert_eq!(&host.checkpoint(), before.as_ref());
    assert!(!store.path.exists());
    assert!(
        Store::new(&partial.0, entry.view().profile.as_ref().unwrap())
            .unwrap()
            .load()
            .unwrap()
            .is_none()
    );
}

#[test]
fn puppetmaster_admission_eligible_native_cure_pays_real_mp_and_survives_two_cold_continues() {
    enabled();
    let root = Temporary::new();
    let (entry, mut host, store) = fresh(&root.0, Job::Warrior, true);
    prior_war30(&mut host, 1000);
    starter(&mut host);
    main_pup(&mut host);
    let mut cp = Box::new(host.checkpoint());
    // Prior main-PUP30/magic training and injury are analytical inputs. The
    // following actual Activate/AI quote/payment/heal are the consumer proof.
    train(&mut cp, 30);
    for _ in 0..400 {
        cp.puppetmaster.award_skill(2, 30);
    }
    cp.health.hp = 1;
    host.restore(*cp).unwrap();
    assert!(host.state().puppetmaster_toolkit.adopted());
    assert!(send(
        &mut host,
        Command::UsePuppetmasterAbility(Ability::Activate)
    ));
    let starting_mp = host.state().pets.player().mp();
    for _ in 0..1300 {
        if host.state().puppetmaster_toolkit.player.pending.is_some() {
            break;
        }
        step(&mut host, 1);
    }
    let receipt = host
        .state()
        .puppetmaster_toolkit
        .player
        .pending
        .expect("actual idle PTK healing payment");
    assert!(receipt.paid_mp > 0);
    assert!(receipt.spell.common().unwrap().healing());
    assert_eq!(
        host.state().pets.player().mp(),
        starting_mp - receipt.paid_mp
    );
    let remaining = host.state().pets.player().pending().unwrap().remaining;
    assert!(remaining > 1);
    let paid = checkpoint_save(&mut host, &store);
    drop(host);
    drop(entry);
    let (entry, mut first, store) = cold(&root.0, World::Home, true);
    assert_eq!(&first.checkpoint(), paid.as_ref());
    step(&mut first, 1);
    let retained = checkpoint_save(&mut first, &store);
    drop(first);
    drop(entry);
    let (_entry, mut second, _store) = cold(&root.0, World::Home, true);
    assert_eq!(&second.checkpoint(), retained.as_ref());
    let mp = second.state().pets.player().mp();
    let remaining = second.state().pets.player().pending().unwrap().remaining;
    step(&mut second, usize::from(remaining));
    assert!(second.state().health.hp > paid.health.hp);
    assert_eq!(second.state().pets.player().mp(), mp);
    assert!(second.state().puppetmaster_toolkit.player.pending.is_none());
    assert!(second.state().pets.player().pending().is_none());
    let heals=second.state().battle.entries().iter().filter(|event| matches!(event.kind,
        world_core::battle::Kind::PetHit { outgoing:true,target:world_core::pets::Target::Friendly(world_core::pets::Recipient::Player),amount,.. } if amount>0
    )).count();
    assert_eq!(
        heals, 1,
        "the retained original healing receipt resolves once"
    );
}

#[test]
fn puppetmaster_admission_actual_support37_and_main_only_gear_preserve_current_support_on_partial_continue(
) {
    enabled();
    let root = Temporary::new();
    let (entry, mut host, store) = fresh(&root.0, Job::Warrior, true);
    prior_war30(&mut host, 100000);
    starter(&mut host);
    prior_cap75(&mut host, Job::Puppetmaster, 37);
    let mut cp = Box::new(host.checkpoint());
    let rules = world_core::job_content::rules_for(cp.career).unwrap();
    assert!(cp
        .career
        .change_main(Job::Warrior, context(), rules)
        .unwrap());
    {
        let portable_data = cp.data_mut();
        portable_data
            .inventory
            .reconcile_loadout(portable_data.career)
    };
    train(&mut cp, 75);
    prior_elder(&mut cp);
    prior_turbo(&mut cp);
    assert!(cp.inventory.add(Item::AnimatorPlusOne, 1));
    assert!(cp.inventory.add(Item::AutomatonOil, 1));
    host.restore(*cp).unwrap();
    assert!(send(
        &mut host,
        Command::SelectSupportJob(Some(Job::Puppetmaster))
    ));
    assert_eq!(
        host.state()
            .career
            .support_level_for_selected(
                world_core::job_content::rules_for(host.state().career).unwrap()
            )
            .unwrap(),
        Some((Job::Puppetmaster, 37))
    );
    assert!(send(
        &mut host,
        Command::EquipSlot {
            slot: Slot::Range,
            item: Some(Item::Animator)
        }
    ));
    assert!(send(
        &mut host,
        Command::UsePuppetmasterAbility(Ability::Activate)
    ));
    assert_eq!(host.state().pets.player().level(), 37);
    assert!(send(
        &mut host,
        Command::UsePuppetmasterAbility(Ability::FireManeuver)
    ));
    refusal(
        &mut host,
        Command::UsePuppetmasterAbility(Ability::Overdrive),
    );
    for item in [
        Item::AutomatonOil,
        Item::TurboAnimator,
        Item::AnimatorPlusOne,
    ] {
        let slot = if item == Item::AutomatonOil {
            Slot::Ammo
        } else {
            Slot::Range
        };
        refusal(
            &mut host,
            Command::EquipSlot {
                slot,
                item: Some(item),
            },
        );
        refusal(&mut host, Command::BuyPuppetmasterSupply(item));
    }
    let current = checkpoint_save(&mut host, &store);
    drop(host);
    drop(entry);
    let (entry, mut first, store) = cold(&root.0, World::Home, false);
    assert!(first.state().puppetmaster_catalog_blocker().is_some());
    assert_eq!(&first.checkpoint(), current.as_ref());
    let retained = checkpoint_save(&mut first, &store);
    drop(first);
    drop(entry);
    let (_entry, mut second, _store) = cold(&root.0, World::Home, false);
    assert_eq!(&second.checkpoint(), retained.as_ref());
    assert!(send(
        &mut second,
        Command::UsePuppetmasterAbility(Ability::Deactivate)
    ));
    assert!(send(&mut second, Command::SelectSupportJob(None)));
    refusal(
        &mut second,
        Command::SelectSupportJob(Some(Job::Puppetmaster)),
    );
    assert!(send(&mut second, Command::SelectJob(Job::Monk)));
}

#[test]
fn puppetmaster_admission_main_animator_levels_and_actual_plus_one_purchase_remain_exact() {
    enabled();
    let root = Temporary::new();
    let (_entry, mut host, _store) = fresh(&root.0, Job::Warrior, true);
    prior_war30(&mut host, 100000);
    starter(&mut host);
    prior_cap75(&mut host, Job::Puppetmaster, 39);
    let mut cp = Box::new(host.checkpoint());
    prior_turbo(&mut cp);
    host.restore(*cp).unwrap();
    refusal(
        &mut host,
        Command::EquipSlot {
            slot: Slot::Range,
            item: Some(Item::TurboAnimator),
        },
    );
    let mut cp = Box::new(host.checkpoint());
    train(&mut cp, 40);
    host.restore(*cp).unwrap();
    assert!(send(
        &mut host,
        Command::EquipSlot {
            slot: Slot::Range,
            item: Some(Item::TurboAnimator)
        }
    ));
    assert!(
        world_core::puppetmaster_gear::supply(Item::TurboAnimator).is_none(),
        "Turbo remains its earned AF reward, not a shop alias"
    );
    let mut cp = Box::new(host.checkpoint());
    train(&mut cp, 70);
    host.restore(*cp).unwrap();
    refusal(
        &mut host,
        Command::BuyPuppetmasterSupply(Item::AnimatorPlusOne),
    );
    let mut cp = Box::new(host.checkpoint());
    train(&mut cp, 71);
    host.restore(*cp).unwrap();
    assert_eq!(
        host.state()
            .puppetmaster_supply_blocker(Item::AnimatorPlusOne),
        Some("Complete all three artifact quests before Animator+1")
    );
    refusal(
        &mut host,
        Command::BuyPuppetmasterSupply(Item::AnimatorPlusOne),
    );
    let mut cp = Box::new(host.checkpoint());
    // Explicit analytical PRIOR three-AF eligibility. These domain receipts
    // do not claim an AF encounter/report consumer proof or grant AF items.
    for (piece, tick) in [(Piece::Legs, 30), (Piece::Head, 40)] {
        let row = world_core::puppetmaster_gear::step(piece);
        assert!(cp.puppetmaster_rewards.start_quest(piece, tick).unwrap());
        assert!(cp
            .puppetmaster_rewards
            .record_victory(row.area, row.actor, tick + 1)
            .unwrap());
        assert!(cp.puppetmaster_rewards.claim(piece).unwrap());
    }
    cp.clock = world_core::clock::WorldClock::decode(50).unwrap();
    assert!(cp.puppetmaster_rewards.three_artifact_quests_complete());
    host.restore(*cp).unwrap();
    let gil = host.state().wallet.gil();
    assert!(send(
        &mut host,
        Command::BuyPuppetmasterSupply(Item::AnimatorPlusOne)
    ));
    assert_eq!(host.state().wallet.gil(), gil - 40000);
    assert_eq!(host.state().inventory.count(Item::AnimatorPlusOne), 1);
    assert!(send(
        &mut host,
        Command::EquipSlot {
            slot: Slot::Range,
            item: Some(Item::AnimatorPlusOne)
        }
    ));
}

#[test]
fn puppetmaster_admission_partial_catalog_refuses_new_main_but_two_current_main_continues_are_exact(
) {
    enabled();
    let root = Temporary::new();
    let (entry, mut host, store) = fresh(&root.0, Job::Warrior, true);
    prior_war30(&mut host, 1000);
    starter(&mut host);
    host.save(&store, camera()).unwrap();
    drop(host);
    drop(entry);
    let (entry, mut partial, _store) = cold(&root.0, World::Home, false);
    assert_eq!(partial.state().career.main(), Some(Job::Warrior));
    assert_eq!(
        partial.state().job_choice_blocker(Job::Puppetmaster),
        Some("Complete Puppetmaster catalog unavailable")
    );
    refusal(&mut partial, Command::SelectJob(Job::Puppetmaster));
    drop(partial);
    drop(entry);
    let (entry, mut complete, store) = cold(&root.0, World::Home, true);
    main_pup(&mut complete);
    let current = checkpoint_save(&mut complete, &store);
    drop(complete);
    drop(entry);
    let (entry, mut first, store) = cold(&root.0, World::Home, false);
    assert_eq!(&first.checkpoint(), current.as_ref());
    let retained = checkpoint_save(&mut first, &store);
    drop(first);
    drop(entry);
    let (_entry, mut second, _store) = cold(&root.0, World::Home, false);
    assert_eq!(&second.checkpoint(), retained.as_ref());
    assert!(send(&mut second, Command::SelectJob(Job::Warrior)));
    refusal(&mut second, Command::SelectJob(Job::Puppetmaster));
    assert!(send(&mut second, Command::SelectJob(Job::Monk)));
}

#[test]
fn puppetmaster_admission_world_range_commands_wait_for_real_arrival_placement() {
    enabled();
    let root = Temporary::new();
    let (_entry, mut host, _store) = fresh(&root.0, Job::Warrior, true);
    prior_war30(&mut host, 1000);
    starter(&mut host);
    main_pup(&mut host);
    prior_cap75(&mut host, Job::Puppetmaster, 75);
    let mut cp = Box::new(host.checkpoint());
    // Explicit analytical prior cap/merit EXP/oil inputs. The behavior under
    // proof is current-world command admission after actual Host travel.
    assert_eq!(cp.merits.earn(20_000), 2);
    for merit in [
        world_core::puppetmaster_rewards::Merit::RoleReversal,
        world_core::puppetmaster_rewards::Merit::Ventriloquy,
    ] {
        assert!({
            let portable_data = cp.data_mut();
            portable_data.puppetmaster_rewards.spend(
                portable_data.career,
                &mut portable_data.merits,
                merit,
            )
        }
        .unwrap());
    }
    assert!(cp.inventory.add(Item::AutomatonOil, 1));
    assert!({
        let portable_data = cp.data_mut();
        portable_data.inventory.equip_slot(
            world_core::loadout::Slot::Ammo,
            Some(Item::AutomatonOil),
            portable_data.career,
        )
    });
    cp.health.hp = world_core::resources::caps(cp.career).hp;
    host.restore(*cp).unwrap();
    assert!(send(
        &mut host,
        Command::UsePuppetmasterAbility(Ability::Activate)
    ));
    host.travel(
        authority(World::Field, true),
        SaveStore::new(&root.0, World::Field.scene()),
        camera(),
    )
    .unwrap();
    assert!(send(&mut host, Command::SelectTarget(Some(ENEMY))));
    assert!(send(&mut host, Command::Engage));
    assert!(send(&mut host, Command::SetAutoAttack(false)));
    assert!(!host.state().pets.player().placed());
    for ability in [
        Ability::Deploy,
        Ability::Repair,
        Ability::RoleReversal,
        Ability::Ventriloquy,
    ] {
        assert_eq!(
            host.state().puppetmaster_ability_blocker(ability),
            Some("Wait for the automaton to arrive in this area")
        );
        refusal(&mut host, Command::UsePuppetmasterAbility(ability));
    }
    step(&mut host, 1);
    let pet = host.state().pets.player();
    let area = host.state().area.as_ref().unwrap();
    assert!(pet.placed());
    assert_eq!(
        (pet.scene(), pet.population()),
        (area.binding().scene, area.identity())
    );
    for ability in [
        Ability::Deploy,
        Ability::Repair,
        Ability::RoleReversal,
        Ability::Ventriloquy,
    ] {
        assert_ne!(
            host.state().puppetmaster_ability_blocker(ability),
            Some("Wait for the automaton to arrive in this area")
        );
    }
}
