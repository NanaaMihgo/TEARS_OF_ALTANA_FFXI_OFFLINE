//! Actual Host Requiem commands, native HP pulses and cold Continue. The prior
//! Bard50 career/cap/history, primitive adoption, scroll ownership and flat
//! analytical field adapter are inputs. This does not prove their acquisition,
//! native routing, owned appearance, ordinary Bard admission or human play.
use crate::{
    identity::CharacterEntry,
    journal::{Journal, Store},
    save::{Camera, SaveStore},
    Host,
};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};
use world_core::{
    authority::{BardTarget, Command, Request},
    bard_catalog::SongId,
    bard_knowledge::Skill,
    bard_music::{Aim, Source},
    party_battle::Order,
    pets::Target,
};

const SCENE: u64 = 42;
const TARGET: u32 = 0x01064007;
struct Temporary(PathBuf);
impl Temporary {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "ffxi-bard-hostile-host-{}-{stamp}-{}",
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
fn requiem() -> SongId {
    SongId::new(368).unwrap()
}
fn fresh(path: &Path, available: bool) -> (CharacterEntry, Host) {
    let entry = CharacterEntry::load(path);
    let authority = super::bard_record_tests::authority(true, true)
        .with_bard_hostile_content(available)
        .unwrap();
    let host = Host::new(authority, entry.gate(), SaveStore::new(path, SCENE));
    (entry, host)
}
fn load(path: &Path) -> (CharacterEntry, Host) {
    let (mut entry, mut host) = fresh(path, true);
    host.continue_character(&mut entry).unwrap();
    (entry, host)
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
fn advance(host: &mut Host, ticks: u16) {
    for _ in 0..ticks {
        host.advance(1. / 60.).unwrap();
    }
}
fn files(path: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut files: Vec<(PathBuf, Vec<u8>)> = fs::read_dir(path)
        .unwrap()
        .map(|entry| {
            let entry = entry.unwrap();
            assert!(entry.file_type().unwrap().is_file());
            (entry.file_name().into(), fs::read(entry.path()).unwrap())
        })
        .collect();
    files.sort_by(|a, b| a.0.cmp(&b.0));
    files
}
fn missing_cap_refuses_without_mutation(path: &Path) {
    let bytes = files(path);
    let (mut entry, mut host) = fresh(path, false);
    let untouched = Box::new(host.checkpoint());
    assert!(host.continue_character(&mut entry).is_err());
    assert_eq!(host.checkpoint(), *untouched);
    assert!(!entry.view().playing);
    assert!(host.character_save_path().is_none());
    assert_eq!(files(path), bytes);
}
fn cold(path: &Path, entry: CharacterEntry, mut host: Host) -> (CharacterEntry, Host) {
    host.save(&SaveStore::new(path, SCENE), camera()).unwrap();
    let expected = Box::new(host.checkpoint());
    assert!(!expected.bard_tempo.adopted());
    let bytes = fs::read(host.character_save_path().unwrap()).unwrap();
    assert_eq!(&bytes[8..12], &126u32.to_le_bytes());
    drop(host);
    drop(entry);
    missing_cap_refuses_without_mutation(path);
    let (entry, host) = load(path);
    assert_eq!(host.checkpoint(), *expected);
    (entry, host)
}
fn seed(path: &Path) {
    let mut entry = CharacterEntry::load(path);
    entry.create("RequiemCold".into()).unwrap();
    let profile = entry.view().profile.as_ref().unwrap().clone();
    let mut saved = super::bard_record_tests::bard_with_physical(true);
    assert!(!saved.bard_tempo.adopted());
    assert!(saved
        .inventory
        .add(world_core::bard_items::scroll(requiem()).unwrap(), 1));
    saved.validate().unwrap();
    assert_eq!(&saved.encode()[8..12], &142u32.to_le_bytes());
    let journal = Journal::new(&profile, saved.clone())
        .unwrap()
        .first_commit();
    Store::new(path, &profile)
        .unwrap()
        .commit(None, &journal)
        .unwrap();
}
fn hp(host: &Host) -> u16 {
    host.state().round_for_actor(TARGET).unwrap().enemy_hp
}
fn training_and_draw(host: &Host, training: u16, draws: u64) {
    assert_eq!(host.state().bard_knowledge.raw(Skill::Singing), training);
    assert_eq!(host.state().bard_knowledge.raw(Skill::Wind), 0);
    assert_eq!(host.state().bard_knowledge.raw(Skill::String), 0);
    assert_eq!(host.state().bard_effects.counters().1, draws);
}

#[test]
fn bard_hostile_actual_host_requiem_paid_pending_and_relative_pulse_cold_continue() {
    let root = Temporary::new();
    seed(&root.0);
    let (entry, mut host) = load(&root.0);
    let scroll = world_core::bard_items::scroll(requiem()).unwrap();
    assert!(command(&mut host, Command::LearnBardSong(requiem())));
    assert_eq!(host.state().inventory.count(scroll), 0);
    assert!(host.state().bard_knowledge.knows(requiem()));
    // Actual Hold keeps companion attacks out of the HP proof. Incoming native
    // attacks remain real and may change the singer's own HP/TP.
    command(&mut host, Command::PartyOrder(Order::Hold));
    assert!(!host.state().party_battle.used() || host.state().party_battle.order() == Order::Hold);
    assert!(command(&mut host, Command::SelectTarget(Some(TARGET))));
    let mp = host.state().magic;
    let tp = host.state().tactical.amount();
    let draws = host.state().bard_effects.counters().1;
    assert!(command(
        &mut host,
        Command::CastBardSong {
            song: requiem(),
            target: BardTarget::Hostile(Target::Enemy(TARGET)),
        }
    ));
    let pending = host.state().bard_runtime.pending(Source::Player).unwrap();
    let quote = pending.quote;
    let Aim::Hostile(key) = pending.aim else {
        panic!("Requiem needs its actual native life");
    };
    assert_eq!((key.target, key.scene), (Target::Enemy(TARGET), SCENE));
    assert_eq!(
        (quote.casting, quote.recast, quote.pulse, quote.power),
        (120, 1440, 180, 1)
    );
    assert_eq!(quote.capture.instrument, None);
    assert_eq!(host.state().magic, mp, "songs fabricate no MP debit");
    assert_eq!(
        host.state().tactical.amount(),
        tp,
        "songs fabricate no TP debit"
    );
    assert!(host.state().auto_attack.is_none());
    let initial_hp = hp(&host);
    assert_eq!(initial_hp, 60);
    training_and_draw(&host, 0, draws);
    advance(&mut host, 17);
    assert_eq!(hp(&host), initial_hp);
    assert_eq!(
        host.state()
            .bard_runtime
            .pending(Source::Player)
            .unwrap()
            .remaining,
        quote.casting - 17
    );
    assert_eq!(
        host.state()
            .bard_runtime
            .song_recast(Source::Player, requiem()),
        quote.recast - 17
    );
    training_and_draw(&host, 0, draws);
    let (entry, mut host) = cold(&root.0, entry, host);
    advance(&mut host, quote.casting - 17);
    assert!(host.state().bard_runtime.pending(Source::Player).is_none());
    assert!(host
        .state()
        .bard_effects
        .harmful_songs()
        .any(|pair| pair == (key, requiem())));
    assert_eq!(
        hp(&host),
        initial_hp,
        "release does not grant a free HP pulse"
    );
    assert!(host.state().battle.entries().iter().any(|entry| matches!(entry.kind,
        world_core::battle::Kind::BardSongResolved {song,target:Target::Enemy(TARGET),divisor:Some(1),applied:true} if song == requiem())));
    training_and_draw(&host, 1, draws + 1);
    advance(&mut host, 179);
    assert_eq!(hp(&host), initial_hp);
    let (entry, mut host) = cold(&root.0, entry, host);
    advance(&mut host, 1);
    assert_eq!(hp(&host), initial_hp - quote.power);
    assert!(host.state().battle.entries().iter().any(|entry| matches!(
        entry.kind,
        world_core::battle::Kind::BardSongDamage {
            target: Target::Enemy(TARGET),
            amount: 1
        }
    )));
    training_and_draw(&host, 1, draws + 1);
    let (entry, mut host) = cold(&root.0, entry, host);
    assert_eq!(
        hp(&host),
        initial_hp - quote.power,
        "Continue does not duplicate a pulse"
    );
    advance(&mut host, 179);
    assert_eq!(hp(&host), initial_hp - quote.power);
    advance(&mut host, 1);
    assert_eq!(hp(&host), initial_hp - 2 * quote.power);
    assert_eq!(
        host.state()
            .bard_runtime
            .song_recast(Source::Player, requiem()),
        quote.recast - quote.casting - 360
    );
    training_and_draw(&host, 1, draws + 1);
    assert!(!host.state().bard_tempo.adopted());
    assert!(world_core::job_access::enabled(world_core::jobs::Job::Bard));
    // Keep the actual entry session live until its final disk write.
    host.save(&SaveStore::new(&root.0, SCENE), camera())
        .unwrap();
    drop(host);
    drop(entry);
}
