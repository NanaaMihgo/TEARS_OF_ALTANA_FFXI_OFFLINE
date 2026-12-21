//! Bard142/126 persistence and checked empty adoption. Prior levels, learned
//! songs and pure paid-channel fixtures below are analytical inputs, not earned
//! Bard acquisition, ordinary job admission or native route/playthrough proof.
//! The actual Host release/pulse test starts from the existing advanced fixture
//! (whose legacy training history is analytical), then sends real learn, ability
//! and song requests. Its prior scroll ownership and HP deficit are explicit
//! inputs; no scroll purchase, damage history or earned cap is claimed.
use crate::{
    identity::{CharacterEntry, Profile},
    journal::{Journal, Store},
    save::{self, Camera, SaveStore, Snapshot, BARD_SIZE, PUPPETMASTER_GEAR_EFFECTS_SIZE},
    Host,
};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    },
};
use world_core::{
    area::{Actor, Binding, Definition, Role},
    authority::{Authority, Command, Request},
    bard_catalog::SongId,
    bard_effects::BuffTarget,
    bard_music::{self as music, Aim, Capture, Origin, Source},
    collision::CollisionWorld,
    jobs::{ChangeContext, Job},
    pets::{Recipient, Target},
};

struct Temporary(PathBuf);
impl Temporary {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let time = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "ffxi-bard-records-{}-{time}-{}",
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
fn song(native: u16) -> SongId {
    SongId::new(native).unwrap()
}
fn command(host: &mut Host, command: Command) -> Result<bool, String> {
    host.receive(
        &Request {
            sequence: host.next_sequence(),
            command,
        }
        .encode()
        .unwrap(),
    )
}
fn area(field: bool) -> Arc<Definition> {
    Arc::new(
        Definition::new_with_spawn(
            Binding {
                scene: if field {
                    42
                } else {
                    world_core::campaign::SOUTHERN_SAN_DORIA
                },
                area_ordinal: if field { 100 } else { 230 },
                entity_slot: if field { 6820 } else { 6950 },
                entity_source: 91,
                area_source: 92,
            },
            vec![Actor {
                id: if field {
                    0x01064007
                } else {
                    world_core::puppetmaster_gear::STATION
                },
                source_row: 128,
                name: if field {
                    "Private field source"
                } else {
                    "Endracion"
                }
                .into(),
                home: glam::Vec3::new(
                    if field { 14. } else { 0. },
                    0.,
                    if field { 0. } else { 2. },
                ),
                radius: 0.3,
                height: 1.8,
                role: if field {
                    Role::Hostile
                } else {
                    Role::Interactable
                },
            }],
            glam::Vec3::ZERO,
        )
        .unwrap(),
    )
}
pub(super) fn authority(field: bool, available: bool) -> Authority {
    let area = area(field);
    Authority::new_area(
        CollisionWorld::new([
            [[-40., 0., -40.], [40., 0., 40.], [40., 0., -40.]],
            [[-40., 0., -40.], [-40., 0., 40.], [40., 0., 40.]],
        ]),
        glam::Vec2::ZERO,
        area.binding().scene,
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
    .with_bard_content(available)
    .unwrap()
}
fn ordinary(field: bool) -> Snapshot {
    let raw = authority(field, false);
    let host =
        super::puppetmaster_gear_effects_record_tests::restore(raw, save::tests::wave_a_sample());
    crate::snapshot_checkpoint(&(host.checkpoint()), area(field).binding().scene, camera())
}
fn adopt(saved: &mut Snapshot) {
    assert!(saved.bard_knowledge.adopt());
    assert!(saved.bard_runtime.adopt());
    assert!(saved.bard_effects.adopt());
    saved.validate().unwrap();
}
fn bard(field: bool) -> Snapshot {
    let mut s = ordinary(field);
    // Typed prior Bard training. This is not packet17 admission; the real gate
    // remains unavailable throughout these persistence tests.
    {
        let portable_data = s.data_mut();
        portable_data.inventory.equip_slot(
            world_core::loadout::Slot::Main,
            None,
            portable_data.career,
        )
    };
    assert!({
        let portable_data = s.data_mut();
        portable_data.career.change_main(
            Job::Bard,
            ChangeContext {
                alive: true,
                at_job_change_location: true,
                ..Default::default()
            },
            world_core::job_content::rules_for(portable_data.career).unwrap(),
        )
    }
    .unwrap());
    {
        let portable_data = s.data_mut();
        portable_data
            .inventory
            .reconcile_loadout(portable_data.career)
    };
    {
        let portable_data = s.data_mut();
        portable_data.career.award(
            world_core::campaign::progression()
                .unwrap()
                .threshold(50)
                .unwrap(),
            world_core::job_content::rules_for(portable_data.career).unwrap(),
        )
    }
    .unwrap();
    {
        let portable_data = s.data_mut();
        portable_data
            .party_battle
            .reconcile_level(portable_data.career)
    };
    {
        let portable_data = s.data_mut();
        portable_data.tactical.abilities.reconcile(
            portable_data.career,
            true,
            portable_data.party_battle,
        )
    };
    {
        let portable_data = s.data_mut();
        portable_data.paladin.reconcile(
            portable_data.career,
            true,
            portable_data.paladin_rewards.merits(),
        )
    };
    {
        let portable_data = s.data_mut();
        portable_data.dark_knight.reconcile(
            portable_data.career,
            true,
            portable_data.dark_knight_rewards.merits(),
        )
    };
    {
        let portable_data = s.data_mut();
        portable_data
            .support_abilities
            .reconcile(portable_data.career, true)
    };
    {
        let portable_data = s.data_mut();
        portable_data
            .mnk_toolkit
            .reconcile(portable_data.career, true)
    };
    let caps = s.resource_caps();
    s.health.hp = s.health.hp.min(caps.hp);
    s.magic.clamp_to_cap(caps.mp);
    adopt(&mut s);
    s
}
pub(super) fn bard_with_physical(field: bool) -> Snapshot {
    let mut s = bard(field);
    // Typed prior adoption supplies Minne's actual shared consumer policies.
    // This analytical persistence fixture does not prove station admission,
    // earned training or combat acquisition of those predecessor policies.
    s.party_battle.adopt_tiered_magic().unwrap();
    s.adopt_melee().unwrap();
    {
        let portable_data = s.data_mut();
        portable_data.afflictions.adopt(portable_data.career, true)
    }
    .unwrap();
    {
        let portable_data = s.data_mut();
        portable_data.party_battle.attributes.adopt(
            portable_data.career,
            portable_data.inventory,
            true,
        )
    }
    .unwrap();
    {
        let portable_data = s.data_mut();
        portable_data.party_battle.physical.adopt(
            portable_data.career,
            portable_data.party_battle.attributes,
            portable_data.tactical.skills,
            portable_data.afflictions.enabled(),
        )
    }
    .unwrap();
    let mut cp = crate::checkpoint_ref(&s);
    world_core::melee_skills::project_studies(&mut cp);
    let s = crate::snapshot_checkpoint(&(cp.clone()), s.zone, crate::saved_camera(&(s.clone())));
    assert!(s.party_battle.attributes.enabled());
    assert!(s.party_battle.physical.enabled());
    assert!(s.tactical.skills.enabled());
    s.validate().unwrap();
    s
}
fn capture(saved: Snapshot) -> Capture {
    Capture {
        main_bard: true,
        level: world_core::bard_knowledge::effective_level(saved.career),
        singing: saved
            .bard_knowledge
            .effective(saved.career, world_core::bard_knowledge::Skill::Singing)
            / 10,
        instrument_skill: 0,
        instrument: None,
        charisma: 50,
        ranks: [0; 9],
        magic_haste: 0,
        soul_voice: false,
        nightingale: false,
        troubadour: false,
        pianissimo: false,
    }
}
fn graph(areas: Vec<Definition>) -> Arc<crate::connections::Graph> {
    Arc::new(crate::connections::puppetmaster_auxiliary_test_graph(areas))
}
fn load(path: &Path, field: bool, available: bool) -> (CharacterEntry, Host) {
    let mut entry = CharacterEntry::load(path);
    let mut host = Host::with_connections(
        authority(field, available),
        entry.gate(),
        SaveStore::new(path, area(field).binding().scene),
        graph(vec![
            area(false).as_ref().clone(),
            area(true).as_ref().clone(),
        ]),
    );
    host.continue_character(&mut entry).unwrap();
    (entry, host)
}
fn tempo_authority(field: bool, available: bool) -> Authority {
    authority(field, true)
        .with_bard_tempo_content(available)
        .unwrap()
}
fn tempo_load(path: &Path, field: bool) -> (CharacterEntry, Host) {
    let mut entry = CharacterEntry::load(path);
    let mut host = Host::with_connections(
        tempo_authority(field, true),
        entry.gate(),
        SaveStore::new(path, area(field).binding().scene),
        graph(vec![
            area(false).as_ref().clone(),
            area(true).as_ref().clone(),
        ]),
    );
    host.continue_character(&mut entry).unwrap();
    (entry, host)
}
fn profile(path: &Path) -> Profile {
    let mut entry = CharacterEntry::load(path);
    entry.create("BardRecords".into()).unwrap();
    entry.view().profile.as_ref().unwrap().clone()
}
fn backups(path: &Path) -> Vec<Vec<u8>> {
    fs::read_dir(path)
        .unwrap()
        .filter_map(Result::ok)
        .filter(|e| e.path().extension().is_some_and(|v| v == "bak"))
        .map(|e| fs::read(e.path()).unwrap())
        .collect()
}
fn rehash(bytes: &mut [u8]) {
    let at = bytes.len() - 8;
    let hash = save::fingerprint(&bytes[..at]);
    bytes[at..].copy_from_slice(&hash.to_le_bytes());
}

#[test]
fn bard_records_zero_predecessors_keep_natural_bytes_and_conditional142_appends_exact_extents() {
    assert!(world_core::job_access::enabled(Job::Bard));
    let mut pup = super::puppetmaster_trial_instance_record_tests::ready135();
    pup.puppetmaster_instance.adopt();
    pup.puppetmaster_trial_runtime.adopt();
    pup.validate().unwrap();
    assert_eq!(&pup.encode()[8..12], &137u32.to_le_bytes());
    for old in [ordinary(false), pup.clone()] {
        let before = old.encode();
        assert_eq!(Snapshot::decode(&before).unwrap().encode(), before);
        assert!(!old.bard_format());
        let zero = old.encode_extended(142);
        assert_eq!(zero.len(), BARD_SIZE);
        assert_eq!(Snapshot::decode(&zero).unwrap().encode(), before);
    }
    let old = ordinary(false);
    let before = old.encode();
    let mut saved = old.clone();
    adopt(&mut saved);
    let bytes = saved.encode();
    assert_eq!(bytes.len(), PUPPETMASTER_GEAR_EFFECTS_SIZE + 28768);
    assert_eq!(&bytes[8..12], &142u32.to_le_bytes());
    assert_eq!(&bytes[12..before.len() - 8], &before[12..before.len() - 8]);
    assert_eq!(Snapshot::decode(&bytes).unwrap(), saved.clone());
    assert!(std::panic::catch_unwind(|| saved.encode_extended(141)).is_err());
    for at in [
        PUPPETMASTER_GEAR_EFFECTS_SIZE - 8 + 63,
        save::BARD_KNOWLEDGE_SIZE - 8 + 20,
        save::BARD_RUNTIME_SIZE - 8 + 11,
    ] {
        let mut bad = bytes.clone();
        bad[at] ^= 0x80;
        rehash(&mut bad);
        assert!(Snapshot::decode(&bad).is_err());
    }
    let mut bad = bytes;
    bad.push(0);
    assert!(Snapshot::decode(&bad).is_err());
    let mut partial = saved.clone();
    partial.bard_effects = Default::default();
    assert!(partial.validate().is_err());
}

#[test]
fn bard_records_natural_paid_native141_keeps_exact_predecessor_and_receipt_when_extended() {
    // Reuse actual Ranger Maat admission and its paid native ranged aim. The
    // existing helper's advanced career is prior analytical setup; this is a
    // natural receipt141 predecessor, not a PUP job or Bard admission claim.
    let (authority, old, aim) = super::native_recipient_record_tests::paid(Job::Ranger);
    assert_eq!(
        old.pets.cast_recipient(
            world_core::limit_break::stars::maat_actor(Job::Ranger),
            aim.tag()
        ),
        Some(Recipient::Player)
    );
    assert_eq!(authority.state().maat.ranger_quiver(), 23);
    drop(authority);
    assert!(!old.bard_format());
    let before = old.encode();
    assert_eq!(&before[8..12], &141u32.to_le_bytes());
    assert_eq!(Snapshot::decode(&before).unwrap(), old);
    let zero = old.encode_extended(142);
    assert_eq!(zero.len(), BARD_SIZE);
    assert_eq!(Snapshot::decode(&zero).unwrap().encode(), before);
    let mut adopted = old.clone();
    adopt(&mut adopted);
    let bytes = adopted.encode();
    assert_eq!(&bytes[8..12], &142u32.to_le_bytes());
    assert_eq!(&bytes[12..before.len() - 8], &before[12..before.len() - 8]);
    assert_eq!(adopted.pets, old.pets);
    assert_eq!(adopted.maat, old.maat);
    assert_eq!(Snapshot::decode(&bytes).unwrap(), adopted);
    assert!(world_core::job_access::enabled(Job::Bard));
}

#[test]
fn bard_records_actual_host_soul_voice_paeon_cold_release_trains_once_and_pulses_only_after180() {
    use world_core::{
        authority::BardTarget, bard_knowledge::Skill, bard_music::Ability, inventory::Item,
        loadout::Slot,
    };
    fn advance(host: &mut Host, ticks: u16) {
        for _ in 0..ticks {
            host.advance(1. / 60.).unwrap();
        }
    }
    fn clocks(host: &Host, elapsed: u16) {
        let runtime = &host.state().bard_runtime;
        assert_eq!(
            runtime.ability_remaining(Source::Player, Ability::SoulVoice),
            10_800 - elapsed
        );
        assert_eq!(
            runtime.ability_recast(Source::Player, Ability::SoulVoice),
            432_000 - u32::from(elapsed)
        );
        assert_eq!(
            runtime.song_recast(Source::Player, song(378)),
            1440 - elapsed
        );
    }
    let root = Temporary::new();
    let profile = profile(&root.0);
    let mut saved = bard(false);
    // Prior scroll ownership and injury isolate real command payment and healing
    // consumers. No acquisition route or combat-created injury is asserted.
    assert!(saved.inventory.add(Item::ArmysPaeonScroll, 1));
    assert_eq!(saved.inventory.equipped(Slot::Range), None);
    saved.health.hp = saved.resource_caps().hp - 20;
    saved.validate().unwrap();
    let hp = saved.health.hp;
    let j = Journal::new(&profile, saved.clone())
        .unwrap()
        .first_commit();
    let store = Store::new(&root.0, &profile).unwrap();
    store.commit(None, &j).unwrap();
    let disk = SaveStore::new(&root.0, saved.zone);
    let (entry, mut host) = load(&root.0, false, true);
    assert!(command(&mut host, Command::LearnBardSong(song(378))).unwrap());
    assert_eq!(host.state().inventory.count(Item::ArmysPaeonScroll), 0);
    assert!(host.state().bard_knowledge.knows(song(378)));
    assert!(command(&mut host, Command::UseBardAbility(Ability::SoulVoice)).unwrap());
    assert!(command(
        &mut host,
        Command::CastBardSong {
            song: song(378),
            target: BardTarget::Party,
        }
    )
    .unwrap());
    let quote = host
        .state()
        .bard_runtime
        .pending(Source::Player)
        .unwrap()
        .quote;
    assert!(quote.capture.soul_voice);
    assert_eq!(quote.capture.instrument, None);
    assert_eq!(
        (quote.power, quote.casting, quote.recast, quote.pulse),
        (2, 480, 1440, 180)
    );
    assert_eq!(host.state().bard_knowledge.raw(Skill::Singing), 0);
    advance(&mut host, 17);
    assert_eq!(host.state().health.hp, hp);
    assert_eq!(
        host.state()
            .bard_runtime
            .pending(Source::Player)
            .unwrap()
            .remaining,
        463
    );
    assert_eq!(host.state().bard_knowledge.raw(Skill::Singing), 0);
    clocks(&host, 17);
    host.save(&disk, camera()).unwrap();
    let midway = host.checkpoint();
    drop(host);
    drop(entry);
    let (entry, mut host) = load(&root.0, false, true);
    assert_eq!(host.checkpoint(), midway.clone());
    assert_eq!(host.state().health.hp, hp);
    clocks(&host, 17);
    advance(&mut host, quote.casting - 17);
    assert!(host.state().bard_runtime.pending(Source::Player).is_none());
    assert_eq!(
        host.state().health.hp,
        hp,
        "release grants no immediate pulse"
    );
    assert_eq!(host.state().bard_knowledge.raw(Skill::Singing), 1);
    assert_eq!(host.state().bard_knowledge.raw(Skill::Wind), 0);
    assert_eq!(host.state().bard_knowledge.raw(Skill::String), 0);
    clocks(&host, 480);
    advance(&mut host, 179);
    assert_eq!(host.state().health.hp, hp);
    advance(&mut host, 1);
    assert_eq!(host.state().health.hp, hp + 2);
    assert!(host.state().battle.entries().iter().any(|e| matches!(
        e.kind,
        world_core::battle::Kind::Healed {
            amount: 2,
            source: world_core::battle::Source::BardSong
        }
    )));
    assert_eq!(host.state().bard_knowledge.raw(Skill::Singing), 1);
    clocks(&host, 660);
    host.save(&disk, camera()).unwrap();
    let after_pulse = host.checkpoint();
    drop(host);
    drop(entry);
    let (entry, mut host) = load(&root.0, false, true);
    assert_eq!(host.checkpoint(), after_pulse.clone());
    assert_eq!(host.state().health.hp, hp + 2, "Continue grants no pulse");
    assert_eq!(host.state().bard_knowledge.raw(Skill::Singing), 1);
    clocks(&host, 660);
    advance(&mut host, 179);
    assert_eq!(host.state().health.hp, hp + 2);
    advance(&mut host, 1);
    assert_eq!(host.state().health.hp, hp + 4);
    assert_eq!(host.state().bard_knowledge.raw(Skill::Singing), 1);
    assert_eq!(host.state().bard_knowledge.raw(Skill::Wind), 0);
    assert_eq!(host.state().bard_knowledge.raw(Skill::String), 0);
    clocks(&host, 840);
    advance(&mut host, 10_800 - 840);
    assert_eq!(
        host.state()
            .bard_runtime
            .ability_remaining(Source::Player, Ability::SoulVoice),
        0
    );
    assert_eq!(
        host.state()
            .bard_runtime
            .ability_recast(Source::Player, Ability::SoulVoice),
        421_200
    );
    assert_eq!(host.state().shared_special_recast(), 421_200);
    assert_eq!(
        host.state()
            .bard_runtime
            .song_recast(Source::Player, song(378)),
        0
    );
    assert_eq!(host.state().health.hp, host.state().resource_caps().hp);
    assert_eq!(host.state().bard_knowledge.raw(Skill::Singing), 1);
    assert_eq!(host.state().bard_knowledge.raw(Skill::Wind), 0);
    assert_eq!(host.state().bard_knowledge.raw(Skill::String), 0);
    host.save(&disk, camera()).unwrap();
    let expired = host.checkpoint();
    drop(host);
    drop(entry);
    let (_entry, host) = load(&root.0, false, true);
    assert_eq!(host.checkpoint(), expired.clone());
    assert_eq!(
        host.state()
            .bard_runtime
            .ability_remaining(Source::Player, Ability::SoulVoice),
        0
    );
    assert_eq!(
        host.state()
            .bard_runtime
            .ability_recast(Source::Player, Ability::SoulVoice),
        421_200
    );
    assert_eq!(host.state().shared_special_recast(), 421_200);
    assert_eq!(host.state().health.hp, host.state().resource_caps().hp);
    assert_eq!(host.state().bard_knowledge.raw(Skill::Singing), 1);
    assert!(backups(&root.0).is_empty());
    assert!(world_core::job_access::enabled(Job::Bard));
}

#[test]
fn bard_records_actual198_all_visited_backup_replay_cas_and_metadata_refusals_grant_nothing() {
    let root = Temporary::new();
    let profile = profile(&root.0);
    let field = ordinary(true);
    let home = ordinary(false);
    let j = Journal::new(&profile, field.clone()).unwrap();
    let incoming = j.arrive(field.clone(), home.clone()).unwrap();
    let j = j.travel(field.clone(), incoming).unwrap().first_commit();
    let store = Store::new(&root.0, &profile).unwrap();
    store.commit(None, &j).unwrap();
    let before = fs::read(store.path()).unwrap();
    let areas = vec![area(false).as_ref().clone(), area(true).as_ref().clone()];
    for wrong in [
        vec![areas[0].clone()],
        vec![areas[0].clone(), areas[1].clone(), areas[1].clone()],
    ] {
        assert!(store.adopt_bard(j.revision(), &wrong).is_err());
        assert_eq!(fs::read(store.path()).unwrap(), before);
        assert!(backups(&root.0).is_empty());
    }
    let (_entry, mut host) = load(&root.0, false, true);
    let original = host.checkpoint();
    assert!(command(&mut host, Command::AdoptBard).unwrap());
    assert_eq!(host.state().inventory, original.inventory);
    assert_eq!(host.state().storage, original.storage);
    assert_eq!(host.state().wallet, original.wallet);
    assert_eq!(host.state().career, original.career);
    assert_eq!(host.state().health, original.health);
    assert_eq!(host.state().magic.mana, original.magic.mana);
    assert_eq!(host.state().tactical, original.tactical);
    assert_eq!(
        host.state()
            .bard_knowledge
            .raw(world_core::bard_knowledge::Skill::Singing),
        0
    );
    assert!(!host.state().bard_knowledge.knows(song(389)));
    let next = store.load().unwrap().unwrap();
    assert_eq!(next.world_count(), 2);
    for r in next.visited_worlds() {
        assert!(r.bard_knowledge.adopted() && r.bard_runtime.adopted() && r.bard_effects.adopted());
    }
    assert_eq!(backups(&root.0), vec![before]);
    let bytes = fs::read(store.path()).unwrap();
    assert_eq!(&bytes[8..12], &126u32.to_le_bytes());
    for i in 0..2 {
        assert_eq!(
            &bytes[48 + i * BARD_SIZE + 8..48 + i * BARD_SIZE + 12],
            &142u32.to_le_bytes()
        );
    }
    assert!(!command(&mut host, Command::AdoptBard).unwrap());
    assert_eq!(fs::read(store.path()).unwrap(), bytes);
    assert_eq!(backups(&root.0).len(), 1);
    assert!(store.adopt_bard(j.revision(), &areas).is_err());
    assert_eq!(fs::read(store.path()).unwrap(), bytes);
    assert!(!store.adopt_bard(next.revision(), &areas).unwrap());
}

#[test]
fn bard_records_partial_continue_preserves_disk_and_paid_runtime_has_two_cold_sessions() {
    let root = Temporary::new();
    let profile = profile(&root.0);
    let mut saved = bard_with_physical(false);
    saved.bard_knowledge.learn(song(389)).unwrap();
    let q = music::quote(song(389), capture(saved.clone())).unwrap();
    assert!({
        let portable_data = saved.data_mut();
        portable_data.bard_runtime.begin(
            Source::Player,
            (portable_data.zone, portable_data.area_identity),
            q,
            Aim::Party,
        )
    }
    .unwrap());
    for _ in 0..17 {
        saved.bard_runtime.tick();
    }
    let disk = SaveStore::new(&root.0, saved.zone);
    disk.write(saved.clone()).unwrap();
    let j = Journal::new(&profile, saved.clone())
        .unwrap()
        .first_commit();
    let store = Store::new(&root.0, &profile).unwrap();
    store.commit(None, &j).unwrap();
    let original = fs::read(store.path()).unwrap();
    let legacy = fs::read(&disk.path).unwrap();
    let mut entry = CharacterEntry::load(&root.0);
    let mut missing = Host::new(authority(false, false), entry.gate(), disk.clone());
    assert!(missing.continue_character(&mut entry).is_err());
    assert_eq!(fs::read(store.path()).unwrap(), original);
    assert_eq!(fs::read(&disk.path).unwrap(), legacy);
    assert!(backups(&root.0).is_empty());
    drop(missing);
    drop(entry);
    let (entry, mut host) = load(&root.0, false, true);
    assert_eq!(host.checkpoint(), crate::checkpoint(&(saved.clone())));
    assert_eq!(
        host.state()
            .bard_runtime
            .pending(Source::Player)
            .unwrap()
            .remaining,
        q.casting - 17
    );
    host.save(&disk, camera()).unwrap();
    let expected = host.checkpoint();
    drop(host);
    drop(entry);
    let (entry, mut host) = load(&root.0, false, true);
    assert_eq!(host.checkpoint(), expected.clone());
    host.save(&disk, camera()).unwrap();
    drop(host);
    drop(entry);
    let (_entry, host) = load(&root.0, false, true);
    assert_eq!(host.checkpoint(), expected.clone());
    assert_eq!(
        host.state()
            .bard_runtime
            .song_recast(Source::Player, q.song),
        q.recast - 17
    );
    assert!(backups(&root.0).is_empty());
}

#[test]
fn bard_records_world_projection_cancels_pending_keeps_costs_and_preserves_native_state_and_counters(
) {
    let root = Temporary::new();
    let profile = profile(&root.0);
    let mut old = bard(true);
    let mut home = bard(false);
    let target = {
        let portable_data = old.data_mut();
        portable_data.bard_effects.ensure_key(
            Target::Enemy(0x01064007),
            (portable_data.zone, portable_data.area_identity),
        )
    }
    .unwrap();
    old.bard_runtime.bind_enemy(target).unwrap();
    let q = music::quote(song(389), capture(old.clone())).unwrap();
    {
        let portable_data = old.data_mut();
        portable_data.bard_runtime.begin(
            Source::Enemy(target),
            (portable_data.zone, portable_data.area_identity),
            q,
            Aim::EnemyParty,
        )
    }
    .unwrap();
    for _ in 0..3 {
        old.bard_effects.sample_percent(100).unwrap();
    }
    let native_runtime = old.bard_runtime;
    let native_field = old.bard_effects;
    let j = Journal::new(&profile, old.clone()).unwrap();
    let incoming = j.arrive(old.clone(), home.clone()).unwrap();
    let j = j.travel(old.clone(), incoming).unwrap();
    home = j.active();
    home.bard_knowledge.learn(song(389)).unwrap();
    let q = music::quote(song(389), capture(home.clone())).unwrap();
    {
        let portable_data = home.data_mut();
        portable_data.bard_runtime.begin(
            Source::Player,
            (portable_data.zone, portable_data.area_identity),
            q,
            Aim::Party,
        )
    }
    .unwrap();
    {
        let portable_data = home.data_mut();
        portable_data.bard_effects.apply_beneficial(
            BuffTarget::Friendly(Recipient::Player),
            Origin {
                source: Source::Player,
                serial: portable_data.bard_runtime.last_serial(),
            },
            q,
        )
    }
    .unwrap();
    home.bard_effects.sample_percent(100).unwrap();
    let recast = home.bard_runtime.song_recast(Source::Player, q.song);
    let j = j.checkpoint(home.clone()).unwrap();
    let incoming = j.arrive(home.clone(), old.clone()).unwrap();
    assert!(incoming.bard_runtime.pending(Source::Player).is_none());
    assert_eq!(
        incoming.bard_runtime.song_recast(Source::Player, q.song),
        recast
    );
    assert_eq!(
        incoming.bard_runtime.pending(Source::Enemy(target)),
        native_runtime.pending(Source::Enemy(target))
    );
    assert_eq!(incoming.bard_runtime.enemy_key(), Some(target));
    assert_eq!(
        incoming.bard_effects.modifiers(Recipient::Player),
        home.bard_effects.modifiers(Recipient::Player)
    );
    assert_eq!(
        incoming.bard_effects.counters().0,
        native_field
            .counters()
            .0
            .max(home.bard_effects.counters().0)
    );
    assert_eq!(
        incoming.bard_effects.counters().1,
        native_field
            .counters()
            .1
            .max(home.bard_effects.counters().1)
    );
    let next = j
        .travel(home.clone(), incoming.clone())
        .unwrap()
        .first_commit();
    let store = Store::new(&root.0, &profile).unwrap();
    store.commit(None, &next).unwrap();
    let saved = store.load().unwrap().unwrap().active();
    assert_eq!(saved, incoming);
    assert!(saved.bard_runtime.pending(Source::Player).is_none());
    assert!(saved.bard_runtime.pending(Source::Enemy(target)).is_some());
}

#[test]
fn bard_records_uniform126_instance_slot_keeps_paid_testimony_and_exact_binding() {
    let root = Temporary::new();
    let profile = profile(&root.0);
    let mut source = super::puppetmaster_trial_instance_record_tests::invited136();
    adopt(&mut source);
    // Existing explicitly domain-seeded attempt helper; this is envelope
    // acceptance, not checked Host entry/native combat testimony evidence.
    let inside = super::puppetmaster_trial_instance_record_tests::inside(source.clone());
    let j = Journal::new(&profile, source.clone())
        .unwrap()
        .enter_instance(source.clone(), inside.clone())
        .unwrap()
        .first_commit();
    let store = Store::new(&root.0, &profile).unwrap();
    store.commit(None, &j).unwrap();
    let bytes = fs::read(store.path()).unwrap();
    assert_eq!(&bytes[8..12], &126u32.to_le_bytes());
    let trailer = 48 + BARD_SIZE;
    assert_eq!(&bytes[trailer..trailer + 4], b"PIS1");
    assert_eq!(
        &bytes[trailer + 8..trailer + 12],
        &(BARD_SIZE as u32).to_le_bytes()
    );
    assert_eq!(
        &bytes[trailer + 16 + 8..trailer + 16 + 12],
        &142u32.to_le_bytes()
    );
    let loaded = store.load().unwrap().unwrap();
    assert_eq!(loaded.active_instance(), Some(inside.clone()));
    assert_eq!(loaded.visited_worlds().next().unwrap(), source.clone());
    assert_eq!(
        loaded.active().puppetmaster_instance.binding(),
        inside.puppetmaster_instance.binding()
    );
    assert_eq!(
        loaded
            .active()
            .inventory
            .count(world_core::inventory::Item::PuppetmasterTestimony),
        0
    );
}

#[test]
fn bard_records_committed_knowledge_skills_and_allocators_cannot_regress() {
    let root = Temporary::new();
    let profile = profile(&root.0);
    let mut saved = bard(false);
    saved.bard_knowledge.learn(song(389)).unwrap();
    {
        let portable_data = saved.data_mut();
        portable_data
            .bard_knowledge
            .award_successful_song(portable_data.career, None)
    }
    .unwrap();
    let q = music::quote(song(389), capture(saved.clone())).unwrap();
    {
        let portable_data = saved.data_mut();
        portable_data.bard_runtime.begin(
            Source::Player,
            (portable_data.zone, portable_data.area_identity),
            q,
            Aim::Party,
        )
    }
    .unwrap();
    saved.bard_runtime.interrupt(Source::Player);
    saved.bard_effects.sample_percent(100).unwrap();
    saved.validate().unwrap();
    let j = Journal::new(&profile, saved.clone())
        .unwrap()
        .first_commit();
    let store = Store::new(&root.0, &profile).unwrap();
    store.commit(None, &j).unwrap();
    let bytes = fs::read(store.path()).unwrap();
    for kind in 0..4 {
        let mut bad = saved.clone();
        match kind {
            0 => {
                bad.bard_knowledge = Default::default();
                bad.bard_knowledge.adopt();
            }
            1 => {
                bad.bard_knowledge = Default::default();
                bad.bard_knowledge.adopt();
                bad.bard_knowledge.learn(song(389)).unwrap();
            }
            2 => {
                bad.bard_runtime = Default::default();
                bad.bard_runtime.adopt();
            }
            _ => {
                bad.bard_effects = Default::default();
                bad.bard_effects.adopt();
            }
        }
        bad.validate().unwrap();
        assert!(j.checkpoint(bad.clone()).is_err());
        assert_eq!(fs::read(store.path()).unwrap(), bytes);
    }
}

#[test]
fn bard_records_actual_host_travel_refuses_partial_content_atomically_and_cold_continues_paid_clock(
) {
    let root = Temporary::new();
    let profile = profile(&root.0);
    let mut saved = bard_with_physical(false);
    saved.bard_knowledge.learn(song(389)).unwrap();
    let quote = music::quote(song(389), capture(saved.clone())).unwrap();
    {
        let portable_data = saved.data_mut();
        portable_data.bard_runtime.begin(
            Source::Player,
            (portable_data.zone, portable_data.area_identity),
            quote,
            Aim::Party,
        )
    }
    .unwrap();
    for _ in 0..11 {
        saved.bard_runtime.tick();
    }
    let j = Journal::new(&profile, saved.clone())
        .unwrap()
        .first_commit();
    let store = Store::new(&root.0, &profile).unwrap();
    store.commit(None, &j).unwrap();
    let before = fs::read(store.path()).unwrap();
    let (entry, mut host) = load(&root.0, false, true);
    let paid = host.checkpoint();
    let destination = SaveStore::new(&root.0, 42);
    assert!(host
        .travel(authority(true, false), destination.clone(), camera())
        .is_err());
    assert_eq!(host.checkpoint(), paid.clone());
    assert_eq!(fs::read(store.path()).unwrap(), before);
    assert!(host.state().bard_runtime.pending(Source::Player).is_some());
    host.travel(authority(true, true), destination.clone(), camera())
        .unwrap();
    assert!(host.state().bard_runtime.pending(Source::Player).is_none());
    assert_eq!(
        host.state()
            .bard_runtime
            .song_recast(Source::Player, quote.song),
        quote.recast - 11
    );
    assert_eq!(host.state().inventory, paid.inventory);
    assert_eq!(host.state().health, paid.health);
    host.save(&destination, camera()).unwrap();
    let expected = host.checkpoint();
    drop(host);
    drop(entry);
    let (entry, mut host) = load(&root.0, true, true);
    assert_eq!(host.checkpoint(), expected.clone());
    host.save(&destination, camera()).unwrap();
    drop(host);
    drop(entry);
    let (_entry, host) = load(&root.0, true, true);
    assert_eq!(host.checkpoint(), expected.clone());
    assert!(
        backups(&root.0).is_empty(),
        "ordinary paid travel/Continue does not re-adopt"
    );
}

#[test]
fn bard_records_native_instrument_hp_is_a_cap_only_and_holdings_cannot_use_an_old_envelope() {
    let mut saved = bard(false);
    let target = world_core::campaign::progression()
        .unwrap()
        .threshold(70)
        .unwrap();
    {
        let portable_data = saved.data_mut();
        portable_data.career.award(
            target - portable_data.career.xp_of(Job::Bard),
            world_core::job_content::rules_for(portable_data.career).unwrap(),
        )
    }
    .unwrap();
    {
        let portable_data = saved.data_mut();
        portable_data
            .party_battle
            .reconcile_level(portable_data.career)
    };
    {
        let portable_data = saved.data_mut();
        portable_data.tactical.abilities.reconcile(
            portable_data.career,
            true,
            portable_data.party_battle,
        )
    };
    let before = saved.resource_caps();
    let current = saved.health.hp;
    // Explicit prior native ownership for the equipment/persistence consumer;
    // no Shofar craft, material drop or source acquisition is claimed here.
    let shofar = world_core::inventory::Item::decode(17362).unwrap();
    assert!(saved.inventory.add(shofar, 1));
    assert!({
        let portable_data = saved.data_mut();
        portable_data.inventory.equip_slot(
            world_core::loadout::Slot::Range,
            Some(shofar),
            portable_data.career,
        )
    });
    assert_eq!(saved.resource_caps().hp, before.hp + 15);
    assert_eq!(
        saved.health.hp, current,
        "equipping HP does not heal current HP"
    );
    saved.validate().unwrap();
    assert_eq!(Snapshot::decode(&saved.encode()).unwrap(), saved.clone());
    let mut missing = saved.clone();
    missing.bard_knowledge = Default::default();
    missing.bard_runtime = Default::default();
    missing.bard_effects = Default::default();
    assert!(
        missing.bard_format(),
        "native holdings select the new grammar even when invalid"
    );
    assert!(missing.validate().is_err());
    assert!(std::panic::catch_unwind(|| missing.encode_extended(141)).is_err());
}

#[test]
fn bard_tempo_records_zero143_predecessors_keep_natural_bytes_and_strict_append() {
    fn unchanged(old: Snapshot) {
        let before = old.encode();
        assert!(!old.bard_tempo.used());
        assert_eq!(Snapshot::decode(&before).unwrap(), old);
        let zero = old.encode_extended(143);
        assert_eq!(zero.len(), save::BARD_TEMPO_SIZE);
        assert_eq!(Snapshot::decode(&zero).unwrap().encode(), before);
    }
    unchanged(ordinary(false));
    let mut pup = super::puppetmaster_trial_instance_record_tests::ready135();
    pup.puppetmaster_instance.adopt();
    pup.puppetmaster_trial_runtime.adopt();
    assert_eq!(&pup.encode()[8..12], &137u32.to_le_bytes());
    unchanged(pup.clone());
    let (host, native, _) = super::native_recipient_record_tests::paid(Job::Ranger);
    drop(host);
    assert_eq!(&native.encode()[8..12], &141u32.to_le_bytes());
    unchanged(native);
    let mut saved = bard(false);
    let before = saved.encode();
    assert_eq!(&before[8..12], &142u32.to_le_bytes());
    unchanged(saved.clone());
    assert!(saved.bard_tempo.adopt());
    saved.validate().unwrap();
    let bytes = saved.encode();
    assert_eq!(&bytes[8..12], &143u32.to_le_bytes());
    assert_eq!(bytes.len(), BARD_SIZE + 16384);
    assert_eq!(&bytes[12..before.len() - 8], &before[12..before.len() - 8]);
    assert_eq!(Snapshot::decode(&bytes).unwrap(), saved.clone());
    assert!(std::panic::catch_unwind(|| saved.encode_extended(142)).is_err());
    for offset in [63, 16383] {
        let mut bad = bytes.clone();
        bad[BARD_SIZE - 8 + offset] = 1;
        rehash(&mut bad);
        assert!(Snapshot::decode(&bad).is_err());
    }
    let mut extra = bytes;
    extra.push(0);
    assert!(Snapshot::decode(&extra).is_err());
    let mut missing = ordinary(false);
    missing.bard_tempo.adopt();
    assert!(
        missing.validate().is_err(),
        "tempo cannot supply missing Bard primitives"
    );
}

#[test]
fn bard_tempo_records_actual204_adoption_requires_capability_metadata_cas_and_exact_backup() {
    let root = Temporary::new();
    let profile = profile(&root.0);
    let mut home = ordinary(false);
    let mut field = ordinary(true);
    adopt(&mut home);
    adopt(&mut field);
    let journal = Journal::new(&profile, field.clone()).unwrap();
    let incoming = journal.arrive(field.clone(), home.clone()).unwrap();
    let journal = journal
        .travel(field.clone(), incoming)
        .unwrap()
        .first_commit();
    let store = Store::new(&root.0, &profile).unwrap();
    store.commit(None, &journal).unwrap();
    let predecessor = fs::read(store.path()).unwrap();
    let areas = [area(false).as_ref().clone(), area(true).as_ref().clone()];
    for wrong in [
        vec![areas[0].clone()],
        vec![areas[0].clone(), areas[1].clone(), areas[1].clone()],
    ] {
        assert!(store.adopt_bard_tempo(journal.revision(), &wrong).is_err());
        assert_eq!(fs::read(store.path()).unwrap(), predecessor);
        assert!(backups(&root.0).is_empty());
    }
    let (entry, mut unavailable) = load(&root.0, false, true);
    let before = unavailable.checkpoint();
    assert!(!command(&mut unavailable, Command::AdoptBardTempo).unwrap());
    assert_eq!(unavailable.checkpoint(), before.clone());
    assert_eq!(fs::read(store.path()).unwrap(), predecessor);
    assert!(backups(&root.0).is_empty());
    drop(unavailable);
    drop(entry);
    let (entry, mut host) = tempo_load(&root.0, false);
    let mut expected = host.checkpoint();
    let request = Request {
        sequence: host.next_sequence(),
        command: Command::AdoptBardTempo,
    }
    .encode()
    .unwrap();
    assert_eq!(request[9], 204);
    assert_eq!(&request[20..32], &[0; 12]);
    assert!(host.receive(&request).unwrap());
    expected.bard_tempo.adopt();
    assert_eq!(
        host.checkpoint(),
        expected.clone(),
        "empty adoption grants nothing else"
    );
    let next = store.load().unwrap().unwrap();
    assert_eq!(next.world_count(), 2);
    for saved in next.visited_worlds() {
        assert!(saved.bard_tempo.adopted());
        assert_eq!(saved.bard_tempo.receipts().count(), 0);
    }
    assert_eq!(backups(&root.0), vec![predecessor]);
    let bytes = fs::read(store.path()).unwrap();
    assert_eq!(&bytes[8..12], &127u32.to_le_bytes());
    for index in 0..2 {
        let at = 48 + index * save::BARD_TEMPO_SIZE;
        assert_eq!(&bytes[at + 8..at + 12], &143u32.to_le_bytes());
    }
    assert!(!command(&mut host, Command::AdoptBardTempo).unwrap());
    assert!(store.adopt_bard_tempo(journal.revision(), &areas).is_err());
    assert!(!store.adopt_bard_tempo(next.revision(), &areas).unwrap());
    assert_eq!(fs::read(store.path()).unwrap(), bytes);
    assert_eq!(backups(&root.0).len(), 1);
    let mut mixed = bytes.clone();
    let at = 48 + BARD_SIZE - 8;
    mixed[at..at + 16384].fill(0);
    rehash(&mut mixed[48..48 + save::BARD_TEMPO_SIZE]);
    rehash(&mut mixed);
    fs::write(store.path(), mixed).unwrap();
    assert!(
        store.load().is_err(),
        "all visits must agree on tempo adoption"
    );
    fs::write(store.path(), &bytes).unwrap();
    drop(host);
    drop(entry);
    let (_entry, host) = tempo_load(&root.0, false);
    assert_eq!(host.checkpoint(), expected.clone());
    assert!(world_core::job_access::enabled(Job::Bard));
}

#[test]
fn bard_tempo_records_paid_legacy_cure_capture_cold_continue_interrupt_and_actual_travel() {
    use world_core::{
        bard_tempo::{Capture as TempoCapture, Channel},
        spellbook::{Scroll, Spell},
    };
    let root = Temporary::new();
    let profile = profile(&root.0);
    let mut saved = ordinary(false);
    adopt(&mut saved);
    saved.bard_tempo.adopt();
    assert!(!saved.wave_a_format());
    assert!(!saved.paladin.used());
    // Prior career and scroll ownership are analytical. This calls the real
    // legacy MP-paid cast producer, then explicitly seeds a captured tempo
    // receipt: it proves persistence, not live March or earned song sources.
    if saved.real_magic.can_learn(saved.career, Spell::Cure) {
        assert!(saved.inventory.add(Scroll::Cure.item(), 1));
        assert!({
            let portable_data = saved.data_mut();
            portable_data.real_magic.learn_scroll(
                &mut portable_data.career,
                &mut portable_data.inventory,
                Scroll::Cure,
                portable_data.journey,
            )
        }
        .unwrap());
    }
    let mp = saved.magic.mana;
    assert!({
        let portable_data = saved.data_mut();
        portable_data.real_magic.begin_friendly(
            Spell::Cure,
            None,
            portable_data.career,
            &mut portable_data.magic.mana,
        )
    }
    .unwrap());
    let base = saved.real_magic.definition(Spell::Cure).recast_ticks;
    assert_eq!(saved.real_magic.remaining(Spell::Cure), base);
    assert_eq!(
        saved.magic.mana,
        mp - saved.real_magic.definition(Spell::Cure).mp
    );
    assert!(saved
        .bard_tempo
        .capture(
            Channel::PlayerSpell(Spell::Cure),
            u32::from(base),
            Spell::Cure as u16,
            TempoCapture {
                native: 0,
                march: 10
            },
            0
        )
        .unwrap());
    saved.validate().unwrap();
    let journal = Journal::new(&profile, saved.clone())
        .unwrap()
        .first_commit();
    let store = Store::new(&root.0, &profile).unwrap();
    store.commit(None, &journal).unwrap();
    let before = fs::read(store.path()).unwrap();
    let mut entry = CharacterEntry::load(&root.0);
    let mut missing = Host::new(
        authority(false, true),
        entry.gate(),
        SaveStore::new(&root.0, saved.zone),
    );
    assert!(missing.continue_character(&mut entry).is_err());
    assert_eq!(fs::read(store.path()).unwrap(), before);
    drop(missing);
    drop(entry);
    let (entry, mut host) = tempo_load(&root.0, false);
    assert_eq!(host.checkpoint(), crate::checkpoint(&(saved.clone())));
    assert!(host.state().real_magic.cast().is_some());
    let disk = SaveStore::new(&root.0, saved.zone);
    host.save(&disk, camera()).unwrap();
    assert!(backups(&root.0).is_empty());
    let expected = host.checkpoint();
    drop(host);
    drop(entry);
    let (entry, mut host) = tempo_load(&root.0, false);
    assert_eq!(host.checkpoint(), expected.clone());
    assert!(command(
        &mut host,
        Command::Input {
            movement: glam::Vec2::X,
            yaw: 0.
        }
    )
    .unwrap());
    host.advance(1. / 60.).unwrap();
    assert!(command(
        &mut host,
        Command::Input {
            movement: glam::Vec2::ZERO,
            yaw: 0.
        }
    )
    .unwrap());
    assert!(host.state().real_magic.cast().is_none());
    // The interrupted cast returned its MP; its recast stays spent.
    assert_eq!(host.state().magic.mana, mp);
    let receipt = host
        .state()
        .bard_tempo
        .receipt(Channel::PlayerSpell(Spell::Cure))
        .unwrap();
    assert_eq!(receipt.base_paid, u32::from(base));
    assert_eq!(
        receipt.observed_remaining,
        u32::from(host.state().real_magic.remaining(Spell::Cure))
    );
    let paid = host.checkpoint();
    // The legacy prior PLD fixture starts before its first AutoRefresh phase.
    // This actual tick makes PaladinState used and activates the existing
    // WaveA migration detector. Its exact backup is independent of BTM1.
    let mut live = crate::snapshot_checkpoint(&(paid.clone()), saved.zone, camera());
    assert!(live.paladin.used());
    assert!(live.wave_a_format());
    live.paladin = saved.paladin;
    assert!(
        !live.wave_a_format(),
        "the new WaveA use is exactly the Paladin phase"
    );
    assert!(backups(&root.0).is_empty());
    let pretravel = fs::read(store.path()).unwrap();
    let destination = SaveStore::new(&root.0, 42);
    host.travel(tempo_authority(true, true), destination.clone(), camera())
        .unwrap();
    assert_eq!(host.state().bard_tempo, paid.bard_tempo);
    assert_eq!(
        host.state().real_magic.remaining(Spell::Cure),
        paid.real_magic.remaining(Spell::Cure)
    );
    assert_eq!(host.state().magic.mana, paid.magic.mana);
    assert_eq!(backups(&root.0), vec![pretravel.clone()]);
    host.save(&destination, camera()).unwrap();
    let travelled = host.checkpoint();
    drop(host);
    drop(entry);
    let (_entry, host) = tempo_load(&root.0, true);
    assert_eq!(host.checkpoint(), travelled.clone());
    assert_eq!(
        host.state()
            .bard_tempo
            .receipt(Channel::PlayerSpell(Spell::Cure)),
        Some(receipt)
    );
    assert_eq!(
        backups(&root.0),
        vec![pretravel],
        "tempo Continue and clock retention add no backup"
    );
}

#[test]
fn bard_tempo_records_uniform127_instance_slot_and_adoption_cannot_regress() {
    let root = Temporary::new();
    let profile = profile(&root.0);
    let mut source = super::puppetmaster_trial_instance_record_tests::invited136();
    adopt(&mut source);
    source.bard_tempo.adopt();
    source.validate().unwrap();
    // Existing domain-seeded instance fixture proves its durable envelope,
    // not Host trial entry or native combat acceptance.
    let inside = super::puppetmaster_trial_instance_record_tests::inside(source.clone());
    let journal = Journal::new(&profile, source.clone())
        .unwrap()
        .enter_instance(source.clone(), inside.clone())
        .unwrap()
        .first_commit();
    let store = Store::new(&root.0, &profile).unwrap();
    store.commit(None, &journal).unwrap();
    let bytes = fs::read(store.path()).unwrap();
    assert_eq!(&bytes[8..12], &127u32.to_le_bytes());
    assert_eq!(&bytes[48 + 8..48 + 12], &143u32.to_le_bytes());
    let trailer = 48 + save::BARD_TEMPO_SIZE;
    assert_eq!(&bytes[trailer..trailer + 4], b"PIS1");
    assert_eq!(
        &bytes[trailer + 8..trailer + 12],
        &(save::BARD_TEMPO_SIZE as u32).to_le_bytes()
    );
    assert_eq!(
        &bytes[trailer + 16 + 8..trailer + 16 + 12],
        &143u32.to_le_bytes()
    );
    let loaded = store.load().unwrap().unwrap();
    assert_eq!(loaded.active_instance(), Some(inside.clone()));
    let mut lost = inside.clone();
    lost.bard_tempo = Default::default();
    lost.validate().unwrap();
    assert!(loaded.checkpoint(lost.clone()).is_err());
    assert_eq!(fs::read(store.path()).unwrap(), bytes);
}

#[test]
fn bard_tempo_records_actual_host_march_cold_release_and_next_song_keeps_captured_bru_recast() {
    use world_core::{authority::BardTarget, bard_knowledge::Skill, loadout::Slot};
    fn advance(host: &mut Host, ticks: u16) {
        for _ in 0..ticks {
            host.advance(1. / 60.).unwrap();
        }
    }
    fn haste(host: &Host) -> u8 {
        host.state().bard_effects.modifiers(Recipient::Player).haste
    }
    fn trained(host: &Host, singing: u16) {
        assert_eq!(host.state().bard_knowledge.raw(Skill::Singing), singing);
        assert_eq!(host.state().bard_knowledge.raw(Skill::Wind), 0);
        assert_eq!(host.state().bard_knowledge.raw(Skill::String), 0);
    }
    let root = Temporary::new();
    let profile = profile(&root.0);
    // Existing analytical prior level/cap/history and shared-policy adoption.
    // Held scrolls are explicit prior ownership; this does not prove their
    // acquisition, a native route, ordinary Bard admission or an owned look.
    let mut saved = bard_with_physical(false);
    let march_scroll = world_core::bard_items::scroll(song(419)).unwrap();
    let paeon_scroll = world_core::bard_items::scroll(song(378)).unwrap();
    assert!(saved.inventory.add(march_scroll, 1));
    assert!(saved.inventory.add(paeon_scroll, 1));
    assert_eq!(saved.inventory.equipped(Slot::Range), None);
    assert!(!saved.bard_tempo.adopted());
    saved.validate().unwrap();
    let journal = Journal::new(&profile, saved.clone())
        .unwrap()
        .first_commit();
    let store = Store::new(&root.0, &profile).unwrap();
    store.commit(None, &journal).unwrap();
    let predecessor = fs::read(store.path()).unwrap();
    let disk = SaveStore::new(&root.0, saved.zone);
    let (entry, mut host) = tempo_load(&root.0, false);
    assert!(command(&mut host, Command::AdoptBardTempo).unwrap());
    assert!(host.state().bard_tempo.adopted());
    assert_eq!(host.state().bard_tempo.receipts().count(), 0);
    let mp = host.state().magic.mana;
    let tp = host.state().tactical.amount();
    assert!(command(&mut host, Command::LearnBardSong(song(419))).unwrap());
    assert_eq!(host.state().inventory.count(march_scroll), 0);
    assert_eq!(host.state().inventory.count(paeon_scroll), 1);
    assert!(command(
        &mut host,
        Command::CastBardSong {
            song: song(419),
            target: BardTarget::Party,
        }
    )
    .unwrap());
    let march = host
        .state()
        .bard_runtime
        .pending(Source::Player)
        .unwrap()
        .quote;
    assert_eq!(march.capture.magic_haste, 0);
    assert_eq!(
        (march.casting, march.recast, march.capacity),
        (480, 1440, 1)
    );
    advance(&mut host, 17);
    assert_eq!(
        host.state()
            .bard_runtime
            .pending(Source::Player)
            .unwrap()
            .remaining,
        463
    );
    assert_eq!(
        host.state()
            .bard_runtime
            .song_recast(Source::Player, song(419)),
        march.recast - 17
    );
    assert_eq!(host.state().magic.mana, mp);
    assert_eq!(host.state().tactical.amount(), tp);
    assert_eq!(haste(&host), 0);
    trained(&host, 0);
    host.save(&disk, camera()).unwrap();
    let first_pending = host.checkpoint();
    drop(host);
    drop(entry);
    let (entry, mut host) = tempo_load(&root.0, false);
    assert_eq!(host.checkpoint(), first_pending.clone());
    advance(&mut host, march.casting - 17);
    assert!(host.state().bard_runtime.pending(Source::Player).is_none());
    let march_haste = haste(&host);
    assert!((1..=43).contains(&march_haste));
    assert!(host
        .state()
        .bard_effects
        .beneficial_songs()
        .any(|(target, id)| target == BuffTarget::Friendly(Recipient::Player) && id == song(419)));
    trained(&host, 1);
    assert_eq!(
        host.state().bard_tempo.receipts().count(),
        0,
        "BRU songs use no BTM receipt"
    );
    assert!(command(&mut host, Command::LearnBardSong(song(378))).unwrap());
    assert_eq!(host.state().inventory.count(paeon_scroll), 0);
    assert!(command(
        &mut host,
        Command::CastBardSong {
            song: song(378),
            target: BardTarget::Party,
        }
    )
    .unwrap());
    let paeon = host
        .state()
        .bard_runtime
        .pending(Source::Player)
        .unwrap()
        .quote;
    assert_eq!(paeon.capture.magic_haste, march_haste);
    assert_eq!(paeon.capture.instrument, None);
    assert_eq!(paeon.capacity, 1);
    assert_eq!(paeon.casting, 480, "March changes recast, not cast time");
    assert_eq!(
        u32::from(paeon.recast),
        1440 * (100 - u32::from(march_haste)) / 100
    );
    assert!(paeon.recast < 1440);
    advance(&mut host, 11);
    assert_eq!(
        host.state()
            .bard_runtime
            .pending(Source::Player)
            .unwrap()
            .remaining,
        469
    );
    assert_eq!(
        host.state()
            .bard_runtime
            .song_recast(Source::Player, song(378)),
        paeon.recast - 11
    );
    assert_eq!(haste(&host), march_haste);
    trained(&host, 1);
    assert_eq!(host.state().magic.mana, mp);
    assert_eq!(host.state().tactical.amount(), tp);
    assert_eq!(host.state().bard_tempo.receipts().count(), 0);
    host.save(&disk, camera()).unwrap();
    let second_pending = host.checkpoint();
    drop(host);
    drop(entry);
    let (entry, mut host) = tempo_load(&root.0, false);
    assert_eq!(host.checkpoint(), second_pending.clone());
    assert_eq!(
        host.state()
            .bard_runtime
            .pending(Source::Player)
            .unwrap()
            .quote,
        paeon
    );
    advance(&mut host, paeon.casting - 11);
    assert!(host.state().bard_runtime.pending(Source::Player).is_none());
    assert_eq!(haste(&host), 0, "voice-only Paeon replaces the March slot");
    let player_songs: Vec<_> = host
        .state()
        .bard_effects
        .beneficial_songs()
        .filter(|(target, _)| *target == BuffTarget::Friendly(Recipient::Player))
        .map(|(_, id)| id)
        .collect();
    assert_eq!(player_songs, vec![song(378)]);
    trained(&host, 2);
    assert_eq!(host.state().magic.mana, mp);
    assert_eq!(host.state().tactical.amount(), tp);
    assert_eq!(host.state().bard_tempo.receipts().count(), 0);
    let remaining = paeon.recast - paeon.casting;
    assert_eq!(
        host.state()
            .bard_runtime
            .song_recast(Source::Player, song(378)),
        remaining
    );
    host.save(&disk, camera()).unwrap();
    let after_replacement = host.checkpoint();
    drop(host);
    drop(entry);
    let (_entry, mut host) = tempo_load(&root.0, false);
    assert_eq!(host.checkpoint(), after_replacement.clone());
    assert_eq!(haste(&host), 0);
    assert_eq!(
        host.state()
            .bard_runtime
            .song_recast(Source::Player, song(378)),
        remaining
    );
    advance(&mut host, remaining - 1);
    assert_eq!(
        host.state()
            .bard_runtime
            .song_recast(Source::Player, song(378)),
        1
    );
    trained(&host, 2);
    advance(&mut host, 1);
    assert_eq!(
        host.state()
            .bard_runtime
            .song_recast(Source::Player, song(378)),
        0
    );
    trained(&host, 2);
    assert_eq!(
        host.state()
            .bard_runtime
            .song_recast(Source::Player, song(419)),
        0
    );
    assert_eq!(host.state().bard_tempo.receipts().count(), 0);
    assert_eq!(host.state().magic.mana, mp);
    assert_eq!(host.state().tactical.amount(), tp);
    assert_eq!(backups(&root.0), vec![predecessor]);
    assert!(world_core::job_access::enabled(Job::Bard));
}
