//! Actual Host Foe Lullaby, paid clocks and disk Continue. Prior Bard50/RDM70
//! training, support25 unlock, primitive/physical adoption, scroll ownership and
//! the flat native-ID adapter are explicit analytical inputs, not acquisition,
//! native routing, ordinary Bard admission, Horde delivery or human acceptance.
//! Effects, damage, interruption, clocks and subsequent disk records are actual.
use crate::{
    identity::CharacterEntry,
    journal::{Journal, Store},
    save::{Camera, SaveStore, Snapshot},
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
    authority::{Authority, BardTarget, Command, Request},
    bard_catalog::SongId,
    bard_music::{Aim, Key, Source},
    collision::CollisionWorld,
    jobs::{ChangeContext, Job},
    pets::Target,
    spellbook::{Scroll, Spell},
};
const SCENE: u64 = 42;
const NATIVE: u32 = 0x01093023;
struct Temporary(PathBuf);
impl Temporary {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "ffxi-bard-sleep-{}-{stamp}-{}",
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
fn song(id: u16) -> SongId {
    SongId::new(id).unwrap()
}
fn authority(available: bool) -> Authority {
    let area = Arc::new(
        Definition::new_with_spawn(
            Binding {
                scene: SCENE,
                area_ordinal: 147,
                entity_slot: 6867,
                entity_source: 91,
                area_source: 92,
            },
            vec![Actor {
                id: NATIVE,
                source_row: 128,
                name: "Analytical enemy".into(),
                // Analytical ranged opening: the native enemy must actually
                // approach during a ranged opening. It keeps its ordinary movement,
                // attacks and interruption rules throughout both comparisons.
                home: glam::Vec3::new(15., 0., 0.),
                radius: 0.3,
                height: 1.8,
                role: Role::Hostile,
            }],
            glam::Vec3::ZERO,
        )
        .unwrap(),
    );
    Authority::new_area(
        CollisionWorld::new([
            [[-40., 0., -40.], [40., 0., 40.], [40., 0., -40.]],
            [[-40., 0., -40.], [-40., 0., 40.], [40., 0., 40.]],
        ]),
        glam::Vec2::ZERO,
        SCENE,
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
    .with_party_ability_content(true)
    .unwrap()
    .with_progression_gear_content(true)
    .unwrap()
    .with_combat_family_content(true)
    .unwrap()
    .with_bard_content(true)
    .unwrap()
    .with_bard_hostile_content(true)
    .unwrap()
    .with_bard_sleep_content(available)
    .unwrap()
}
fn command(h: &mut Host, c: Command) -> bool {
    h.receive(
        &Request {
            sequence: h.next_sequence(),
            command: c,
        }
        .encode()
        .unwrap(),
    )
    .unwrap()
}
fn step(h: &mut Host, t: u16) {
    for _ in 0..t {
        h.advance(1. / 60.).unwrap();
    }
}
fn fresh(path: &Path, available: bool) -> (CharacterEntry, Host) {
    let e = CharacterEntry::load(path);
    let h = Host::new(authority(available), e.gate(), SaveStore::new(path, SCENE));
    (e, h)
}
fn load(path: &Path) -> (CharacterEntry, Host) {
    let (mut e, mut h) = fresh(path, true);
    h.continue_character(&mut e).unwrap();
    (e, h)
}
fn files(path: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut out: Vec<(PathBuf, Vec<u8>)> = fs::read_dir(path)
        .unwrap()
        .map(|e| {
            let e = e.unwrap();
            assert!(e.file_type().unwrap().is_file());
            (e.file_name().into(), crate::snapshot_read(e.path()))
        })
        .collect();
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}
fn missing_refuses(path: &Path) {
    let bytes = files(path);
    let (mut e, mut h) = fresh(path, false);
    let before = Box::new(h.checkpoint());
    assert!(h.continue_character(&mut e).is_err());
    assert_eq!(h.checkpoint(), *before);
    assert!(!e.view().playing);
    assert!(h.character_save_path().is_none());
    assert_eq!(files(path), bytes);
}
fn cold(path: &Path, e: CharacterEntry, mut h: Host, requires: bool) -> (CharacterEntry, Host) {
    h.save(&SaveStore::new(path, SCENE), camera()).unwrap();
    let expected = Box::new(h.checkpoint());
    let bytes = fs::read(h.character_save_path().unwrap()).unwrap();
    assert_eq!(&bytes[8..12], &126u32.to_le_bytes());
    drop(h);
    drop(e);
    if requires {
        missing_refuses(path);
    }
    let (e, h) = load(path);
    assert_eq!(h.checkpoint(), *expected);
    (e, h)
}
fn prerequisites(songs: &[u16]) -> Snapshot {
    let mut s = super::bard_record_tests::bard_with_physical(true);
    let ctx = ChangeContext {
        alive: true,
        at_job_change_location: true,
        ..Default::default()
    };
    // Prior RDM70 exists in the reused fixture. Learn through that actual typed
    // career rather than falsely claiming Bard can learn elemental magic.
    let rules = world_core::job_content::rules_for(s.career).unwrap();
    assert!(s.career.change_main(Job::RedMage, ctx, rules).unwrap());
    {
        let portable_data = s.data_mut();
        portable_data
            .real_magic
            .adopt_control(portable_data.career, true)
    }
    .unwrap();
    for scroll in [Scroll::Fire, Scroll::Sleep] {
        if s.real_magic.can_learn(s.career, scroll.spell()) {
            assert!(s.inventory.add(scroll.item(), 1));
            assert!({
                let portable_data = s.data_mut();
                portable_data.real_magic.learn_scroll(
                    &mut portable_data.career,
                    &mut portable_data.inventory,
                    scroll,
                    portable_data.journey,
                )
            }
            .unwrap());
        }
    }
    assert!(s.career.change_main(Job::Bard, ctx, rules).unwrap());
    if !s.career.support().unlocked() {
        assert!(s.career.accept_elder_memories().unwrap());
        for item in world_core::support_job::ITEMS {
            assert!(s.inventory.add(item, 1));
            assert_eq!(
                {
                    let portable_data = s.data_mut();
                    portable_data
                        .career
                        .trade_elder_memories(&mut portable_data.inventory)
                },
                Some(item)
            );
        }
    }
    if s.career.support().pending_zone() {
        assert!(s.career.observe_support_zone());
    }
    if s.career.support().selected() != Some(Job::RedMage) {
        assert!(s.career.select_support(Some(Job::RedMage), ctx).unwrap());
    }
    assert_eq!(
        s.career.support_level_for_selected(rules).unwrap(),
        Some((Job::RedMage, 50))
    );
    {
        let portable_data = s.data_mut();
        portable_data
            .inventory
            .reconcile_loadout(portable_data.career)
    };
    {
        let portable_data = s.data_mut();
        portable_data
            .party_battle
            .reconcile_level(portable_data.career)
    };
    s.magic.mana = world_core::resources::caps(s.career).mp;
    s.health.hp = world_core::resources::caps(s.career).hp;
    for id in songs {
        assert!(s
            .inventory
            .add(world_core::bard_items::scroll(song(*id)).unwrap(), 1));
    }
    let base = authority(true).checkpoint();
    let mut cp = crate::checkpoint_ref(&s);
    cp.area_identity = base.area_identity;
    cp.area_combat = base.area_combat;
    cp.area_motion = base.area_motion;
    cp.steal_claims = if cp.steal.enabled() {
        world_core::steal::Claims::new(authority(true).state().area.as_deref().unwrap())
    } else {
        Default::default()
    };
    cp.position = glam::Vec3::ZERO;
    cp.motion = Default::default();
    cp.practice = None;
    world_core::melee_skills::project_studies(&mut cp);
    let s = crate::snapshot_checkpoint(&(cp.clone()), SCENE, camera());
    s.validate().unwrap();
    assert!(!s.bard_tempo.adopted());
    assert_eq!(&s.encode()[8..12], &142u32.to_le_bytes());
    s
}
fn seed(path: &Path, songs: &[u16]) {
    let mut e = CharacterEntry::load(path);
    e.create("LullabyCold".into()).unwrap();
    let p = e.view().profile.as_ref().unwrap().clone();
    let j = Journal::new(&p, prerequisites(songs))
        .unwrap()
        .first_commit();
    Store::new(path, &p).unwrap().commit(None, &j).unwrap();
}
fn learn(h: &mut Host, id: u16) {
    let scroll = world_core::bard_items::scroll(song(id)).unwrap();
    assert_eq!(h.state().inventory.count(scroll), 1);
    assert!(command(h, Command::LearnBardSong(song(id))));
    assert_eq!(h.state().inventory.count(scroll), 0);
    assert!(h.state().bard_knowledge.knows(song(id)));
}
fn begin(h: &mut Host, id: u16, target: Target) -> world_core::bard_runtime::Pending {
    assert!(h.state().bard_knowledge.knows(song(id)));
    assert_eq!(
        h.state()
            .inventory
            .count(world_core::bard_items::scroll(song(id)).unwrap()),
        0
    );
    assert!(command(
        h,
        Command::CastBardSong {
            song: song(id),
            target: BardTarget::Hostile(target)
        }
    ));
    h.state().bard_runtime.pending(Source::Player).unwrap()
}
fn prepared(path: &Path) -> (CharacterEntry, Host, world_core::bard_runtime::Pending) {
    seed(path, &[463, 376]);
    let (e, mut h) = load(path);
    learn(&mut h, 463);
    learn(&mut h, 376);
    // The historical predecessor has a legacy companion but no adopted
    // party-battle order controller. Ordinary dismissal retains recruitment
    // and paid resources without inventing a Hold adoption or combat input.
    let members: Vec<_> = h.state().career.party().members().collect();
    for member in members {
        assert!(command(&mut h, Command::DismissCompanion(member)));
    }
    assert!(h.state().career.party().members().next().is_none());
    assert!(command(&mut h, Command::SelectTarget(Some(NATIVE))));
    let before = Box::new(h.checkpoint());
    assert!(
        h.state()
            .bard_song_blocker(song(376), BardTarget::Hostile(Target::Enemy(NATIVE)))
            .is_some(),
        "Horde still requires full mixed ownership and release census"
    );
    assert!(!command(
        &mut h,
        Command::CastBardSong {
            song: song(376),
            target: BardTarget::Hostile(Target::Enemy(NATIVE))
        }
    ));
    assert_eq!(h.checkpoint(), *before);
    let p = begin(&mut h, 463, Target::Enemy(NATIVE));
    (e, h, p)
}
fn key(p: world_core::bard_runtime::Pending) -> Key {
    let Aim::Hostile(key) = p.aim else {
        panic!("Foe requires its exact life")
    };
    key
}
fn hp(h: &Host) -> u16 {
    h.state().round_for_actor(NATIVE).unwrap().enemy_hp
}
fn old_cap_continue(path: &Path, e: CharacterEntry, mut h: Host) -> (CharacterEntry, Host) {
    h.save(&SaveStore::new(path, SCENE), camera()).unwrap();
    let expected = Box::new(h.checkpoint());
    let disk = files(path);
    drop(h);
    drop(e);
    let (mut e, mut h) = fresh(path, false);
    h.continue_character(&mut e).unwrap();
    assert_eq!(h.checkpoint(), *expected);
    assert_eq!(
        files(path),
        disk,
        "Continue does not migrate an inert record"
    );
    (e, h)
}

#[test]
fn bard_sleep_actual_host_paid_foe_pending_cold_sleep_positive_damage_and_inert_old_cap() {
    let root = Temporary::new();
    let (e, mut h, p) = prepared(&root.0);
    let key = key(p);
    assert_eq!(
        (p.quote.casting, p.quote.recast, p.quote.duration),
        (120, 1440, 1800)
    );
    assert!(!h.state().bard_enfeebling_available);
    assert!(!h.state().bard_tempo.adopted());
    let initial_hp = hp(&h);
    let paid_mp = h.state().magic.mana;
    let paid_tp = h.state().tactical.amount();
    let draws = h.state().bard_effects.counters().1;
    step(&mut h, 17);
    assert_eq!(
        h.state()
            .bard_runtime
            .pending(Source::Player)
            .unwrap()
            .remaining,
        103
    );
    assert_eq!(
        h.state()
            .bard_runtime
            .song_recast(Source::Player, song(463)),
        1423
    );
    assert_eq!(h.state().bard_effects.counters().1, draws);
    let (e, mut h) = cold(&root.0, e, h, true);
    step(&mut h, p.quote.casting - 17);
    assert!(h.state().bard_runtime.pending(Source::Player).is_none());
    assert_eq!(h.state().bard_effects.sleep(key), p.quote.duration);
    assert_eq!(h.state().bard_effects.counters().1, draws + 1);
    assert_eq!(
        h.state()
            .bard_knowledge
            .raw(world_core::bard_knowledge::Skill::Singing),
        1
    );
    assert_eq!(
        h.state().magic.mana,
        paid_mp,
        "Foe has no fabricated MP cost"
    );
    assert_eq!(
        h.state().tactical.amount(),
        paid_tp,
        "Foe has no fabricated TP cost"
    );
    assert_eq!(hp(&h), initial_hp);
    assert!(h.state().battle.entries().iter().any(|entry| matches!(entry.kind,
        world_core::battle::Kind::BardSongResolved { song: actual, target: Target::Enemy(NATIVE), divisor: Some(1), applied: true }
        if actual == song(463))));
    let pose = h.state().area_motion.pose(NATIVE).unwrap().position;
    let player_hp = h.state().health.hp;
    step(&mut h, 179);
    assert_eq!(h.state().bard_effects.sleep(key), p.quote.duration - 179);
    assert_eq!(h.state().area_motion.pose(NATIVE).unwrap().position, pose);
    assert_eq!(h.state().health.hp, player_hp);
    assert!(h
        .state()
        .round_for_actor(NATIVE)
        .unwrap()
        .enemy_swing
        .is_none());
    let (e, mut h) = cold(&root.0, e, h, true);
    // Ordinary Sleep cannot overwrite the independent BFX life. This actual
    // paid attempt still consumes its original spell MP/recast; release leaves
    // the song alone instead of replacing it with a second sleep timer.
    let mp = h.state().magic.mana;
    let sleep_def = h.state().real_magic.definition(Spell::Sleep);
    let sleep = h.state().bard_effects.sleep(key);
    assert!(command(&mut h, Command::CastReal(Spell::Sleep)));
    assert_eq!(h.state().magic.mana, mp - sleep_def.mp);
    assert_eq!(
        h.state().real_magic.remaining(Spell::Sleep),
        sleep_def.recast_ticks
    );
    step(&mut h, sleep_def.casting_ticks);
    assert!(h.state().real_magic.cast().is_none());
    assert!(!h.state().battle_group.controls.asleep(NATIVE));
    assert_eq!(
        h.state().bard_effects.sleep(key),
        sleep - u32::from(sleep_def.casting_ticks)
    );
    assert_eq!(
        h.state().real_magic.remaining(Spell::Sleep),
        sleep_def.recast_ticks
    );
    assert_eq!(h.state().bard_effects.counters().1, draws + 1);
    let mut dual = crate::snapshot_checkpoint(&(h.checkpoint()), SCENE, camera());
    assert!(dual.battle_group.controls.apply(NATIVE, Spell::SleepII, 1));
    assert!(
        dual.validate().is_err(),
        "two active sleep stores cannot be restored"
    );
    let def = h.state().real_magic.definition(Spell::Fire);
    // Select a finite ordinary wait for an actually nonresisted Fire release;
    // advance those real frames, retaining the original producer's clock hash.
    // No result, roll, HP, pending cast or outcome is patched.
    let now = h.state().clock.ticks();
    let round = h.state().round_for_actor(NATIVE).unwrap();
    let target_level = world_core::enemies::builtin()
        .unwrap()
        .resolve(round.enemy_reference().unwrap())
        .unwrap()
        .level;
    let affinity = world_core::complete_magic::resistance_adjustment(
        h.state().real_magic.complete_effects(),
        NATIVE,
        Spell::Fire,
    );
    let wait = (0..100u16)
        .find(|wait| {
            world_core::campaign_magic::resistance_divisor_with_adjustment(
                now + u64::from(*wait) + u64::from(def.casting_ticks),
                Spell::Fire,
                NATIVE,
                world_core::melee_skills::career_level(h.state().career),
                target_level,
                affinity,
            ) > 0
        })
        .expect("finite ordinary wait for positive actual Fire damage");
    step(&mut h, wait);
    assert!(h.state().bard_effects.sleep(key) > u32::from(def.casting_ticks));
    let mp = h.state().magic.mana;
    let hp_before = hp(&h);
    assert!(command(&mut h, Command::CastReal(Spell::Fire)));
    assert_eq!(h.state().magic.mana, mp - def.mp);
    assert_eq!(
        h.state().real_magic.remaining(Spell::Fire),
        def.recast_ticks
    );
    step(&mut h, def.casting_ticks);
    assert!(
        hp(&h) < hp_before,
        "the actual Fire producer must debit positive HP"
    );
    assert_eq!(h.state().bard_effects.sleep(key), 0);
    assert_eq!(
        h.state().real_magic.remaining(Spell::Fire),
        def.recast_ticks
    );
    assert_eq!(h.state().bard_effects.counters().1, draws + 1);
    assert!(
        h.state()
            .bard_runtime
            .song_recast(Source::Player, song(463))
            > 0
    );
    let (_e, h) = old_cap_continue(&root.0, e, h);
    assert_eq!(h.state().bard_effects.sleep(key), 0);
    assert!(
        h.state()
            .bard_runtime
            .song_recast(Source::Player, song(463))
            > 0
    );
    assert!(world_core::job_access::enabled(Job::Bard));
}

#[test]
fn bard_sleep_actual_host_movement_interrupt_keeps_paid_clock_without_sleep_cap() {
    let root = Temporary::new();
    let (e, mut h, p) = prepared(&root.0);
    let key = key(p);
    let mp = h.state().magic.mana;
    let tp = h.state().tactical.amount();
    let draws = h.state().bard_effects.counters().1;
    step(&mut h, 17);
    let (e, mut h) = cold(&root.0, e, h, true);
    assert!(command(
        &mut h,
        Command::Input {
            movement: glam::Vec2::Y,
            yaw: 0.
        }
    ));
    step(&mut h, 1);
    assert!(command(
        &mut h,
        Command::Input {
            movement: glam::Vec2::ZERO,
            yaw: 0.
        }
    ));
    assert!(h.state().bard_runtime.pending(Source::Player).is_none());
    assert_eq!(
        h.state()
            .bard_runtime
            .song_recast(Source::Player, song(463)),
        0
    );
    assert_eq!(h.state().magic.mana, mp);
    assert_eq!(h.state().tactical.amount(), tp);
    assert_eq!(h.state().bard_effects.sleep(key), 0);
    assert_eq!(h.state().bard_effects.counters().1, draws);
    assert_eq!(
        h.state()
            .bard_knowledge
            .raw(world_core::bard_knowledge::Skill::Singing),
        0
    );
    let (_e, h) = old_cap_continue(&root.0, e, h);
    assert_eq!(
        h.state()
            .bard_runtime
            .song_recast(Source::Player, song(463)),
        0
    );
}

#[test]
fn bard_sleep_actual_host_no_refresh_claim_survives_cold_then_exact_expiry_is_inert() {
    let root = Temporary::new();
    let (e, mut h, p) = prepared(&root.0);
    let key = key(p);
    step(&mut h, p.quote.casting);
    assert_eq!(h.state().bard_effects.sleep(key), p.quote.duration);
    step(&mut h, p.quote.recast);
    assert_eq!(
        h.state()
            .bard_runtime
            .song_recast(Source::Player, song(463)),
        0
    );
    assert_eq!(
        h.state().bard_effects.sleep(key),
        p.quote.duration - u32::from(p.quote.recast)
    );
    let second = begin(&mut h, 463, Target::Enemy(NATIVE));
    let (e, mut h) = cold(&root.0, e, h, true);
    step(&mut h, second.quote.casting);
    assert_eq!(
        h.state().bard_effects.sleep(key),
        p.quote.duration - u32::from(p.quote.recast + second.quote.casting),
        "paid fresh release cannot refresh existing Lullaby"
    );
    assert_eq!(h.state().bard_effects.counters().1, 2);
    assert_eq!(
        h.state()
            .bard_knowledge
            .raw(world_core::bard_knowledge::Skill::Singing),
        1
    );
    assert!(h.state().battle.entries().iter().any(|entry| matches!(entry.kind,
        world_core::battle::Kind::BardSongResolved { song: actual, applied: false, .. } if actual == song(463))));
    let (e, mut h) = cold(&root.0, e, h, true);
    let left = h.state().bard_effects.sleep(key) as u16;
    step(&mut h, left - 1);
    assert_eq!(h.state().bard_effects.sleep(key), 1);
    step(&mut h, 1);
    assert_eq!(h.state().bard_effects.sleep(key), 0);
    assert!(
        h.state()
            .bard_runtime
            .song_recast(Source::Player, song(463))
            > 0
    );
    let (_e, h) = old_cap_continue(&root.0, e, h);
    assert_eq!(h.state().bard_effects.counters().1, 2);
}
