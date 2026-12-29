//! Ordinary admission of the six jobs enabled after Puppetmaster (Bard, Ninja,
//! Blue Mage, Corsair, Dancer, Scholar), mirroring the per-job scenarios of
//! `verify_successor_package_upgrade`: actual packet17 selection at the real San
//! d'Oria job station with no grants or refill, two cold Continues, the job's
//! first action and two more cold Continues. The catalog policies reach the
//! authority through `Authority::with_content_policies`, the same call the
//! shared content loader (`viewer::area_scene::Content::authority`) makes.
//! Prior earned levels are explicitly analytical history, as in the verifier.
use crate::{
    identity::{Appearance, CharacterEntry},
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
    authority::{Authority, Command, Request},
    campaign::{self, Campaign},
    collision::CollisionWorld,
    content_policies::Selected,
    jobs::{ChangeContext, Job},
};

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
            "ffxi-admitted-job-{}-{nanos}-{serial}",
            std::process::id()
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
fn camera() -> save::Camera {
    save::Camera {
        yaw: 0.,
        pitch: 0.35,
        distance: 6.,
    }
}

/// What a selected catalog offers, as the shared loader would read it.
#[derive(Clone, Copy)]
struct Catalog {
    /// The eleven earlier Bard policy files (primitives through sleep).
    bard: bool,
    policies: Selected,
}
const FULL: Catalog = Catalog {
    bard: true,
    policies: Selected::ALL,
};
/// A predecessor (R4-like) catalog: none of the admission policy files.
const OLD: Catalog = Catalog {
    bard: false,
    policies: Selected {
        bard_horde: false,
        bard_elegy: false,
        ninja: false,
        blue: false,
        corsair: false,
        dancer: false,
        scholar: false,
        zilart: false,
        cop: false,
        cop_spires: false,
        cop_chapter_two: false,
        cop_chapter_three: false,
        cop_chapter_four: false,
        cop_louverance: false,
        cop_three_paths: false,
        cop_chapters_six_seven: false,
        cop_chapter_eight: false,
        cop_dawn: false,
        cop_bibiki: false,
        cop_teleports: false,
        cop_psoxja: false,
        cop_paradox: false,
        zilart_paradox: false,
        cop_chapter_five: false,
        toau: false,
        toau_missions: false,
        toau_chapter_one: false,
        toau_chapter_two: false,
        toau_chapter_three: false,
        toau_chapter_four: false,
        toau_chapter_five: false,
        toau_chapter_six: false,
        toau_finale: false,
    },
};

fn area() -> Arc<Definition> {
    let spawn = Vec3::from_array(campaign::INITIAL_HOME);
    Arc::new(
        Definition::new_with_spawn(
            Binding {
                scene: campaign::SOUTHERN_SAN_DORIA,
                area_ordinal: 230,
                entity_slot: 6720 + 230,
                entity_source: 91,
                area_source: 92,
            },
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
            spawn,
        )
        .unwrap(),
    )
}
/// The host's area metadata (Bard adoption checks its exact Endracion).
fn graph() -> Arc<crate::connections::Graph> {
    Arc::new(crate::connections::puppetmaster_auxiliary_test_graph(vec![
        area().as_ref().clone(),
    ]))
}
fn authority(catalog: Catalog) -> Authority {
    let spawn = Vec3::from_array(campaign::INITIAL_HOME);
    let area = area();
    let (x, z) = (spawn.x, spawn.z);
    // Same order as Content::authority: shared packs, Bard group, then the
    // catalog-selected admission policies through the one shared call.
    // A 48 m square floor in 4 m cells around the spawn; the cell under the
    // 27H2 session speaker Hinaree (whom the full catalog's three-paths
    // capability adds to Southern San d'Oria) sits at her sampled floor
    // height, as in the baked landscape.
    let h = world_core::cop_missions::HINAREE.home;
    // No floor under the retail Endracion (12 m off): he stays at his home.
    let cells = (0..12)
        .flat_map(|i| (0..12).map(move |j| (i, j)))
        .filter(move |(i, j)| {
            let at = Vec3::new(-112.8, 0., -37.2);
            !(((at.x - x + 24.) / 4.) as i32 == *i && ((at.z - z + 24.) / 4.) as i32 == *j)
        });
    let floor = cells.flat_map(|(i, j)| {
        let (x0, z0) = (x - 24. + 4. * i as f32, z - 24. + 4. * j as f32);
        let under = (x0..x0 + 4.).contains(&h.x) && (z0..z0 + 4.).contains(&h.z);
        let y = if under { h.y } else { 0. };
        [
            [[x0, y, z0], [x0 + 4., y, z0 + 4.], [x0 + 4., y, z0]],
            [[x0, y, z0], [x0, y, z0 + 4.], [x0 + 4., y, z0 + 4.]],
        ]
    });
    Authority::new_area(
        CollisionWorld::new(floor),
        Vec2::new(x, z),
        campaign::SOUTHERN_SAN_DORIA,
        area,
    )
    .unwrap()
    .with_character_storage()
    .unwrap()
    .with_clouds_content(true)
    .unwrap()
    .with_control_content(true)
    .unwrap()
    .with_royal_content(true)
    .unwrap()
    .with_special_content(true)
    .unwrap()
    .with_steal_content(true)
    .unwrap()
    .with_stars_content(true)
    .unwrap()
    .with_bard_content(catalog.bard)
    .unwrap()
    .with_bard_tempo_content(catalog.bard)
    .unwrap()
    .with_bard_hostile_content(catalog.bard)
    .unwrap()
    .with_bard_sleep_content(catalog.bard)
    .unwrap()
    .with_bard_enfeebling_content(catalog.bard)
    .unwrap()
    .with_content_policies(catalog.policies)
    .unwrap()
    .with_additional_content(true)
    .unwrap()
    .with_attribute_content(true)
    .unwrap()
    .with_physical_content(true)
    .unwrap()
    .with_progression_gear_content(true)
    .unwrap()
    .with_combat_family_content(true)
    .unwrap()
    .with_weapon_skill_content(true)
    .unwrap()
    .with_party_ability_content(true)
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
fn fresh(root: &Path, catalog: Catalog) -> (CharacterEntry, Box<Host>, SaveStore) {
    let mut entry = CharacterEntry::load(root);
    entry
        .create_with_starting_job("Admitted".into(), Appearance::Default, Some(Job::Warrior))
        .unwrap();
    entry.enter(String::new()).unwrap();
    let store = SaveStore::new(root, campaign::SOUTHERN_SAN_DORIA);
    let mut host = Box::new(Host::with_connections(
        authority(catalog),
        entry.gate(),
        store.clone(),
        graph(),
    ));
    host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
        .unwrap();
    (entry, host, store)
}
fn cold(root: &Path, catalog: Catalog) -> (CharacterEntry, Box<Host>) {
    let mut entry = CharacterEntry::load(root);
    let mut host = Box::new(Host::with_connections(
        authority(catalog),
        entry.gate(),
        SaveStore::new(root, campaign::SOUTHERN_SAN_DORIA),
        graph(),
    ));
    host.continue_character(&mut entry).unwrap();
    (entry, host)
}
/// The profile's journal file and its natural on-disk format version.
fn journal(entry: &CharacterEntry, root: &Path) -> (PathBuf, u32) {
    use std::io::Read;
    let profile = entry.view().profile.clone().unwrap();
    let path = crate::journal::Store::new(root, &profile)
        .unwrap()
        .path()
        .to_path_buf();
    let mut header = [0u8; 12];
    fs::File::open(&path)
        .unwrap()
        .read_exact(&mut header)
        .unwrap();
    assert_eq!(&header[..8], b"FFXIJRNL");
    (path, u32::from_le_bytes(header[8..12].try_into().unwrap()))
}
/// Save, then two genuinely rebuilt Host/CharacterEntry Continues that each
/// reproduce the saved checkpoint exactly.
fn two_cold_continues(
    root: &Path,
    entry: CharacterEntry,
    mut host: Box<Host>,
    store: &SaveStore,
) -> (CharacterEntry, Box<Host>) {
    host.save(store, camera()).unwrap();
    let mut entry = entry;
    for _ in 0..2 {
        let expected = Box::new(host.checkpoint());
        drop(host);
        drop(entry);
        (entry, host) = cold(root, FULL);
        assert_eq!(&host.checkpoint(), expected.as_ref(), "cold Continue");
        host.save(store, camera()).unwrap();
    }
    (entry, host)
}
/// Labelled prior earned level for `job` (history, not combat-to-level), then
/// back to the Warrior main, exactly as the package verifier seeds it.
fn prior_level(host: &mut Host, job: Job, level: u8) {
    let mut cp = Box::new(host.checkpoint());
    let rules = world_core::job_content::rules_for(cp.career).unwrap();
    let context = ChangeContext {
        alive: true,
        at_job_change_location: true,
        ..Default::default()
    };
    let data = cp.data_mut();
    data.career.change_main(job, context, rules).unwrap();
    data.career
        .award(
            campaign::progression().unwrap().threshold(level).unwrap(),
            rules,
        )
        .unwrap();
    data.career
        .change_main(Job::Warrior, context, rules)
        .unwrap();
    data.party_battle.reconcile_level(data.career);
    data.tactical
        .abilities
        .reconcile(data.career, true, data.party_battle);
    host.restore(*cp).unwrap();
}

fn first_bard(h: &mut Host) {
    // Starts with the job: no command of its own is needed.
    h.advance(1. / 60.).unwrap();
    assert!(h.state().bard_knowledge.adopted());
}
fn first_ninja(h: &mut Host) {
    use world_core::ninja_runtime::Stance;
    assert!(send(h, Command::UseNinjaStance(Stance::Yonin)));
    assert_eq!(h.state().ninja_runtime.stance(), Some(Stance::Yonin));
    refusal(h, Command::UseNinjaStance(Stance::Innin));
}
fn first_blue(h: &mut Host) {
    let foot = world_core::blue_catalog::BLUE_MAGIC
        .iter()
        .find(|s| s.name == "Foot Kick")
        .unwrap()
        .native;
    refusal(h, Command::SetBlueSpell(foot));
    assert!(!h.state().blue_book.used());
}
fn first_corsair(h: &mut Host) {
    const CHAOS: u8 = 2;
    assert!(send(h, Command::PhantomRoll(CHAOS)));
    assert!(h.state().corsair_roll.active().is_some());
    refusal(h, Command::PhantomRoll(CHAOS));
}
fn first_dancer(h: &mut Host) {
    use world_core::dancer::Waltz;
    refusal(h, Command::UseWaltz(Waltz::CuringWaltz));
    // Chocobo Jig is level 55, above this campaign's level-50 cap.
    refusal(h, Command::UseChocoboJig);
    assert!(send(h, Command::UseTrance));
    refusal(h, Command::UseTrance);
}
fn first_scholar(h: &mut Host) {
    use world_core::scholar::Arts;
    assert!(send(h, Command::UseArts(Arts::Light)));
    assert_eq!(h.state().scholar_state.arts(), Some(Arts::Light));
    refusal(h, Command::UseArts(Arts::Dark));
}

fn scenario(job: Job, prior: Option<u8>, first: fn(&mut Host)) {
    assert!(world_core::job_access::enabled(job), "{job:?} row");
    assert_eq!(world_core::job_access::blocker(job), None);
    // A predecessor catalog without the policy keeps new entry refused
    // atomically, with the catalog reason, even though the row is enabled.
    {
        let root = Temporary::new();
        let (_entry, mut host, _store) = fresh(&root.0, OLD);
        if let Some(level) = prior {
            prior_level(&mut host, job, level);
        }
        let reason = host.state().job_choice_blocker(job).unwrap();
        assert!(reason.contains(job.label()), "{reason}");
        refusal(&mut host, Command::SelectJob(job));
        refusal(&mut host, Command::SelectSupportJob(Some(job)));
    }
    let root = Temporary::new();
    let (entry, mut host, store) = fresh(&root.0, FULL);
    if let Some(level) = prior {
        prior_level(&mut host, job, level);
    }
    assert_eq!(host.state().job_catalog_blocker(job), None);
    assert_eq!(host.state().job_choice_blocker(job), None);
    let before = Box::new(host.checkpoint());
    assert!(send(&mut host, Command::SelectJob(job)), "{job:?} packet17");
    let s = host.state();
    assert_eq!(s.career.main(), Some(job));
    assert_eq!(
        world_core::melee_skills::career_level(s.career),
        prior.unwrap_or(1)
    );
    assert_eq!(
        s.career.xp_of(Job::Warrior),
        before.career.xp_of(Job::Warrior)
    );
    assert_eq!(s.career.xp_of(job), before.career.xp_of(job));
    assert_eq!(s.wallet, before.wallet, "no currency grant");
    // Selection may unequip a weapon the new job cannot use; nothing is added.
    assert_eq!(s.inventory.stacks, before.inventory.stacks, "no item grant");
    assert!(s.health.hp <= before.health.hp, "no refill");
    assert!(s.magic.mana <= before.magic.mana, "no refill");
    assert!(s.tactical.amount() <= before.tactical.amount(), "no refill");
    let (entry, mut host) = two_cold_continues(&root.0, entry, host, &store);
    first(&mut host);
    step(&mut host, 1);
    let (_entry, host) = two_cold_continues(&root.0, entry, host, &store);
    assert_eq!(host.state().career.main(), Some(job));
}

#[test]
fn admitted_bard_selection_adoption_and_cold_continues() {
    scenario(Job::Bard, None, first_bard);
}
#[test]
fn admitted_ninja_prior40_selection_yonin_and_cold_continues() {
    scenario(Job::Ninja, Some(40), first_ninja);
}
#[test]
fn admitted_blue_mage_selection_unlearned_set_refused_and_cold_continues() {
    scenario(Job::BlueMage, None, first_blue);
}
#[test]
fn admitted_corsair_prior20_selection_chaos_roll_and_cold_continues() {
    scenario(Job::Corsair, Some(20), first_corsair);
}
#[test]
fn admitted_dancer_prior50_selection_trance_and_cold_continues() {
    scenario(Job::Dancer, Some(50), first_dancer);
}
#[test]
fn admitted_scholar_prior10_selection_light_arts_and_cold_continues() {
    scenario(Job::Scholar, Some(10), first_scholar);
}

/// A save written by a predecessor catalog (none of the admission policies)
/// Continues unchanged under a catalog that turns every policy on, keeps its
/// natural pre-147 format when saved again, and still Continues under the
/// predecessor catalog afterwards.
#[test]
fn predecessor_save_continues_unchanged_under_the_full_policy_catalog() {
    let root = Temporary::new();
    let (entry, mut host, store) = fresh(&root.0, OLD);
    prior_level(&mut host, Job::Warrior, 30);
    host.save(&store, camera()).unwrap();
    let expected = Box::new(host.checkpoint());
    let (path, version) = journal(&entry, &root.0);
    // journal129 is the framed tail that carries save145-147 records.
    assert!(version < 129, "predecessor fixture wrote journal{version}");
    let bytes = fs::read(&path).unwrap();
    drop(host);
    drop(entry);
    let (entry, mut full) = cold(&root.0, FULL);
    assert_eq!(&full.checkpoint(), expected.as_ref());
    assert!(full.state().ninja_available && full.state().zilart_available);
    assert!(full.state().bard_catalog_complete());
    assert_eq!(fs::read(&path).unwrap(), bytes, "Continue never writes");
    step(&mut full, 1);
    full.save(&store, camera()).unwrap();
    assert_eq!(journal(&entry, &root.0).1, version, "format unchanged");
    let saved = Box::new(full.checkpoint());
    drop(full);
    drop(entry);
    let (_entry, old) = cold(&root.0, OLD);
    assert_eq!(&old.checkpoint(), saved.as_ref());
}

/// Bard's catalog gate needs every Bard policy, including Horde and Elegy.
#[test]
fn bard_catalog_gate_requires_horde_and_elegy() {
    for (horde, elegy) in [(false, true), (true, false), (false, false)] {
        let catalog = Catalog {
            bard: true,
            policies: Selected {
                bard_horde: horde,
                bard_elegy: elegy,
                ..Selected::ALL
            },
        };
        let a = authority(catalog);
        assert!(!a.state().bard_catalog_complete());
        assert_eq!(
            a.state().job_catalog_blocker(Job::Bard),
            Some("Complete Bard catalog unavailable")
        );
        assert_eq!(a.state().job_catalog_blocker(Job::Ninja), None);
    }
    assert!(authority(FULL).state().bard_catalog_complete());
}
