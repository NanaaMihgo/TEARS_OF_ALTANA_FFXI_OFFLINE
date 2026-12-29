//! Actual Host Threnody/Finale and cold Continue. Prior Bard/RDM training,
//! support unlock, scroll ownership, typed Stun/called PET and flat native-ID
//! adapters are analytical prerequisites, not acquisition, routing or admission.
//! The no-Threnody branch explicitly retires its effect as an analytical control;
//! no player dispel route, forced roll or changed paid receipt is claimed.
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
    bard_catalog::{Element, SongId},
    bard_knowledge::Skill,
    bard_music::{Aim, Key, Source},
    collision::CollisionWorld,
    jobs::{ChangeContext, Job},
    party_battle::Order,
    pets::{Admission, Benefit, Owner, Status, Target},
    spellbook::{Scroll, Spell},
};
const SCENE: u64 = 42;
// A monster the support Red Mage's skill can reach.
const NATIVE: u32 = 0x01078021;
const PET_OWNER: u32 = 0x01064007;
struct Temporary(PathBuf);
impl Temporary {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "ffxi-bard-enfeebling-{}-{stamp}-{}",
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
fn authority(pet: bool, available: bool) -> Authority {
    let actor = if pet { PET_OWNER } else { NATIVE };
    let area = Arc::new(
        Definition::new_with_spawn(
            Binding {
                scene: SCENE,
                area_ordinal: if pet { 100 } else { 120 },
                entity_slot: if pet { 6820 } else { 6867 },
                entity_source: 91,
                area_source: 92,
            },
            vec![Actor {
                id: actor,
                source_row: 128,
                name: "Analytical enemy".into(),
                // Analytical ranged opening: the native enemy must actually
                // approach after Stun expires. It keeps its ordinary movement,
                // attacks and interruption rules throughout both comparisons.
                home: glam::Vec3::new(if pet { 2. } else { 15. }, 0., 0.),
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
    .with_bard_enfeebling_content(available)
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
fn fresh(path: &Path, pet: bool, available: bool) -> (CharacterEntry, Host) {
    let e = CharacterEntry::load(path);
    let h = Host::new(
        authority(pet, available),
        e.gate(),
        SaveStore::new(path, SCENE),
    );
    (e, h)
}
fn load(path: &Path, pet: bool) -> (CharacterEntry, Host) {
    let (mut e, mut h) = fresh(path, pet, true);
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
fn missing_refuses(path: &Path, pet: bool) {
    let bytes = files(path);
    let (mut e, mut h) = fresh(path, pet, false);
    let before = Box::new(h.checkpoint());
    assert!(h.continue_character(&mut e).is_err());
    assert_eq!(h.checkpoint(), *before);
    assert!(!e.view().playing);
    assert!(h.character_save_path().is_none());
    assert_eq!(files(path), bytes);
}
fn cold(
    path: &Path,
    pet: bool,
    e: CharacterEntry,
    mut h: Host,
    requires: bool,
) -> (CharacterEntry, Host) {
    h.save(&SaveStore::new(path, SCENE), camera()).unwrap();
    let expected = Box::new(h.checkpoint());
    let bytes = fs::read(h.character_save_path().unwrap()).unwrap();
    let expected_version = if expected.fire_witness.used() {
        135u32
    } else {
        126u32
    };
    assert_eq!(&bytes[8..12], &expected_version.to_le_bytes());
    drop(h);
    drop(e);
    if requires {
        missing_refuses(path, pet);
    }
    let (e, h) = load(path, pet);
    assert_eq!(h.checkpoint(), *expected);
    (e, h)
}
fn prerequisites(pet: bool, songs: &[u16]) -> Snapshot {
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
    for scroll in [Scroll::Fire, Scroll::Sleep, Scroll::Blind] {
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
    let base = authority(pet, true).checkpoint();
    let mut cp = crate::checkpoint_ref(&s);
    cp.area_identity = base.area_identity;
    cp.area_combat = base.area_combat;
    cp.area_motion = base.area_motion;
    cp.position = glam::Vec3::ZERO;
    cp.motion = Default::default();
    cp.practice = None;
    // Magic skills of a Red Mage 25: a full one lands so surely at this level
    // that a Threnody could add nothing.
    let mut record = cp.magic_skills.encode();
    record[12] = 1;
    for (i, skill) in world_core::magic_skills::Skill::ALL.into_iter().enumerate() {
        let low = world_core::magic_skills::cap(Job::RedMage, 25, skill) * 10;
        record[20 + i * 2..22 + i * 2].copy_from_slice(&low.to_le_bytes());
    }
    cp.magic_skills = world_core::magic_skills::State::decode(&record).unwrap();
    world_core::melee_skills::project_studies(&mut cp);
    let s = crate::snapshot_checkpoint(&(cp.clone()), SCENE, camera());
    s.validate().unwrap();
    assert!(!s.bard_tempo.adopted());
    assert_eq!(&s.encode()[8..12], &142u32.to_le_bytes());
    s
}
fn seed(path: &Path, pet: bool, songs: &[u16]) {
    let mut e = CharacterEntry::load(path);
    e.create("EnfeeblingCold".into()).unwrap();
    let p = e.view().profile.as_ref().unwrap().clone();
    let j = Journal::new(&p, prerequisites(pet, songs))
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
fn prepared(path: &Path, id: u16) -> (CharacterEntry, Host, Key) {
    seed(path, false, &[id]);
    let (e, mut h) = load(path, false);
    learn(&mut h, id);
    command(&mut h, Command::PartyOrder(Order::Hold));
    assert!(command(&mut h, Command::SelectTarget(Some(NATIVE))));
    // Actual ranged magic pulls the defined enemy; melee Engage would require
    // closing the distance. No attack toggle or synthetic Round is installed.
    if id == 461 {
        // A real prior Blind attempt consumes its actual MP/recast and the
        // existing SKL stream. No roll is patched or selected; the following
        // Sleep uses the next ordinarily paid draw. The prior120-tick Stun does
        // not cover the later song and Sleep; incoming attacks remain enabled.
        let blind = h.state().real_magic.definition(Spell::Blind);
        let mp = h.state().magic.mana;
        assert!(command(&mut h, Command::CastReal(Spell::Blind)));
        assert_eq!(h.state().magic.mana, mp - blind.mp);
        prior_stun(&mut h);
        step(&mut h, blind.casting_ticks);
        assert!(h.state().real_magic.cast().is_none());
        assert_eq!(
            h.state().real_magic.remaining(Spell::Blind),
            blind.recast_ticks - blind.casting_ticks
        );
    }
    let p = begin(&mut h, id, Target::Enemy(NATIVE));
    if id != 461 {
        prior_stun(&mut h);
    }
    let Aim::Hostile(key) = p.aim else {
        panic!("missing native life")
    };
    let mp = h.state().magic.mana;
    step(&mut h, 17);
    assert_eq!(
        h.state()
            .bard_runtime
            .pending(Source::Player)
            .unwrap()
            .remaining,
        p.quote.casting - 17
    );
    assert_eq!(h.state().magic.mana, mp);
    assert_eq!(h.state().bard_knowledge.raw(Skill::Singing), 0);
    let (e, mut h) = cold(path, false, e, h, true);
    step(&mut h, p.quote.casting - 17);
    assert!(h
        .state()
        .bard_effects
        .harmful_songs()
        .any(|pair| pair == (key, song(id))));
    assert_eq!(h.state().bard_knowledge.raw(Skill::Singing), 1);
    assert_eq!(h.state().bard_effects.counters().1, 1);
    let (e, h) = cold(path, false, e, h, true);
    (e, h, key)
}
fn prior_stun(h: &mut Host) {
    // Explicit typed prior120-tick Stun after actual ranged admission. Neither
    // a longer control duration nor paused native movement/attacks is invented.
    let mut cp = h.checkpoint();
    assert!(cp.practice.is_some_and(|round| round.active()));
    assert!(cp.battle_group.controls.apply(NATIVE, Spell::Stun, 1));
    h.restore(cp.clone()).unwrap();
}
fn clone_profile(from: &Path, to: &Path) {
    for (name, bytes) in files(from) {
        fs::write(to.join(name), bytes).unwrap();
    }
}
fn remove_control_threnody(h: &mut Host, key: Key) {
    let mut cp = h.checkpoint();
    assert!(cp.bard_effects.keys().any(|current| current == key));
    cp.bard_effects.retire(key);
    h.restore(cp.clone()).unwrap();
}
fn hp(h: &Host) -> u16 {
    h.state().round_for_actor(NATIVE).unwrap().enemy_hp
}
fn duration(h: &Host) -> u16 {
    h.state()
        .battle_group
        .controls
        .buff_for(NATIVE, Spell::Sleep)
        .remaining
}

#[test]
fn bard_enfeebling_actual_host_fire_threnody_cold_effect_changes_actual_paid_fire_tier() {
    let root = Temporary::new();
    let control = Temporary::new();
    let (e, mut h, key) = prepared(&root.0, 454);
    clone_profile(&root.0, &control.0);
    let (ce, mut c) = load(&control.0, false);
    remove_control_threnody(&mut c, key);
    let bonus = h.state().bard_effects.element_down(key, Element::Fire);
    assert!(bonus > 0);
    assert_eq!(c.state().bard_effects.element_down(key, Element::Fire), 0);
    let def = h.state().real_magic.definition(Spell::Fire);
    let initial_tick = h.state().clock.ticks();
    let with = h.state().spell_hit_rate(Spell::Fire, NATIVE).unwrap();
    let without = c.state().spell_hit_rate(Spell::Fire, NATIVE).unwrap();
    assert!(with > without, "{with} against {without}");
    let wait = (0..100u16)
        .find(|wait| {
            let tick = initial_tick + u64::from(*wait) + u64::from(def.casting_ticks);
            let key = world_core::magic_hit::cast_key(tick, Spell::Fire as u16, NATIVE);
            let roll = world_core::magic_hit::cast_roll(key) / 10_000;
            !world_core::magic_hit::day_weather_counts(!key)
                && (u32::from(without)..u32::from(with)).contains(&roll)
        })
        .expect("a finite natural release-clock tier difference");
    step(&mut h, wait);
    step(&mut c, wait);
    assert_eq!(h.state().clock, c.state().clock);
    let hp_before = hp(&h);
    assert_eq!(hp(&c), hp_before);
    let mp = h.state().magic.mana;
    assert_eq!(c.state().magic.mana, mp);
    assert!(command(&mut h, Command::CastReal(Spell::Fire)));
    assert!(command(&mut c, Command::CastReal(Spell::Fire)));
    assert_eq!(h.state().magic.mana, mp - def.mp);
    assert_eq!(c.state().magic.mana, mp - def.mp);
    assert_eq!(
        h.state().real_magic.remaining(Spell::Fire),
        def.recast_ticks
    );
    assert_eq!(
        c.state().real_magic.remaining(Spell::Fire),
        def.recast_ticks
    );
    step(&mut h, def.casting_ticks);
    step(&mut c, def.casting_ticks);
    assert!(
        hp(&h) < hp(&c),
        "matching Threnody must change actual HP damage at the identical release clock"
    );
    assert!(hp(&h) < hp_before);
    assert!(h.state().real_magic.cast().is_none());
    assert_eq!(
        h.state().real_magic.remaining(Spell::Fire),
        def.recast_ticks - def.casting_ticks
    );
    assert_eq!(h.state().bard_knowledge.raw(Skill::Singing), 1);
    assert_eq!(h.state().bard_effects.counters().1, 1);
    let (e, mut h) = cold(&root.0, false, e, h, true);
    let paid_mp = h.state().magic.mana;
    step(&mut h, 1);
    assert_eq!(h.state().magic.mana, paid_mp);
    h.save(&SaveStore::new(&root.0, SCENE), camera()).unwrap();
    drop(h);
    drop(e);
    drop(c);
    drop(ce);
}

#[test]
fn bard_enfeebling_actual_host_dark_threnody_cold_effect_preserves_actual_paid_sleep_duration() {
    let root = Temporary::new();
    let control = Temporary::new();
    let (e, mut h, key) = prepared(&root.0, 461);
    clone_profile(&root.0, &control.0);
    let (ce, mut c) = load(&control.0, false);
    remove_control_threnody(&mut c, key);
    assert!(h.state().bard_effects.element_down(key, Element::Dark) > 0);
    let def = h.state().real_magic.definition(Spell::Sleep);
    let mp = h.state().magic.mana;
    assert!(command(&mut h, Command::CastReal(Spell::Sleep)));
    assert!(command(&mut c, Command::CastReal(Spell::Sleep)));
    assert_eq!(h.state().magic.mana, mp - def.mp);
    assert_eq!(c.state().magic.mana, mp - def.mp);
    step(&mut h, def.casting_ticks);
    step(&mut c, def.casting_ticks);
    assert_eq!(h.state().clock, c.state().clock);
    assert!(
        duration(&h) > 0,
        "paid Sleep: event={:?}, cast={:?}, battle={:?}",
        h.state().real_magic.event(),
        h.state().real_magic.cast(),
        h.state().battle.entries()
    );
    assert!(
        duration(&h) > duration(&c),
        "matching Dark Threnody changes the actual saved Sleep duration on the same natural draw"
    );
    assert_eq!(
        h.state().real_magic.remaining(Spell::Sleep),
        def.recast_ticks - def.casting_ticks
    );
    assert_eq!(h.state().bard_knowledge.raw(Skill::Singing), 1);
    assert_eq!(h.state().bard_effects.counters().1, 1);
    let before = duration(&h);
    let (e, mut h) = cold(&root.0, false, e, h, true);
    assert_eq!(duration(&h), before);
    step(&mut h, 1);
    assert_eq!(duration(&h), before - 1);
    h.save(&SaveStore::new(&root.0, SCENE), camera()).unwrap();
    drop(h);
    drop(e);
    drop(c);
    drop(ce);
}

#[test]
fn bard_enfeebling_actual_host_empty_pet_finale_pending_cold_preserves_costs_without_training() {
    let root = Temporary::new();
    seed(&root.0, true, &[462]);
    let (e, mut h) = load(&root.0, true);
    learn(&mut h, 462);
    command(&mut h, Command::PartyOrder(Order::Hold));
    assert!(command(&mut h, Command::SelectTarget(Some(PET_OWNER))));
    assert!(command(&mut h, Command::Engage));
    assert!(command(&mut h, Command::SetAutoAttack(false)));
    step(&mut h, 1);
    // Explicit prior called-pet admission. NPC PET benefits have no supported
    // acquisition producer, so this valid disk proof uses an empty benefit
    // store and claims no removal or buff acquisition.
    let mut cp = h.checkpoint();
    let world = (SCENE, cp.area_identity);
    let mut admission =
        Admission::called(Owner::Hostile(PET_OWNER), 2, 2, world.0, world.1).unwrap();
    admission.tp = 321;
    assert!(cp.pets.hostile_mut().admit(admission).unwrap());
    assert!(cp
        .pets
        .hostile_mut()
        .place(world.0, world.1, glam::Vec3::X * 1.2, 0.));
    assert!(cp.pets.hostile_mut().apply_status(Status::Stun, 10000, 1));
    let recipient = cp.pets.hostile().recipient().unwrap();
    h.restore(cp.clone()).unwrap();
    // An invented retained NPC buff must still be rejected atomically. This
    // intentionally invalid candidate never reaches disk or becomes a producer.
    {
        let before = Box::new(h.checkpoint());
        let disk = files(&root.0);
        let mut invalid = before.as_ref().clone();
        assert!(invalid.pets.hostile_mut().apply_benefit(Benefit {
            spell: Some(Spell::Protect),
            remaining: world_core::support_magic::duration(Spell::Protect),
            pool: 0,
        }));
        assert!(h.restore(invalid.clone()).is_err());
        assert_eq!(h.checkpoint(), *before);
        assert_eq!(files(&root.0), disk);
    }
    let p = begin(&mut h, 462, Target::Friendly(recipient));
    let before = h.state().pets.hostile();
    assert_eq!(
        before.benefits(),
        [Benefit::default(); world_core::pets::BENEFIT_COUNT]
    );
    assert_eq!(before.regen_phase(), 0);
    let owner_hp = h.state().round_for_actor(PET_OWNER).unwrap().enemy_hp;
    let mp = h.state().magic.mana;
    step(&mut h, 17);
    assert_eq!(h.state().bard_knowledge.raw(Skill::Singing), 0);
    let (e, mut h) = cold(&root.0, true, e, h, true);
    step(&mut h, p.quote.casting - 17);
    assert!(h.state().bard_runtime.pending(Source::Player).is_none());
    let after = h.state().pets.hostile();
    assert_eq!(after.recipient(), Some(recipient));
    assert_eq!(after.benefits(), before.benefits());
    assert_eq!(after.regen_phase(), 0);
    assert_eq!(
        (after.hp(), after.mp(), after.tp()),
        (before.hp(), before.mp(), before.tp())
    );
    assert_eq!(
        h.state().round_for_actor(PET_OWNER).unwrap().enemy_hp,
        owner_hp
    );
    assert_eq!(h.state().magic.mana, mp);
    assert_eq!(h.state().bard_knowledge.raw(Skill::Singing), 0);
    assert_eq!(h.state().bard_effects.counters().1, 1);
    assert_eq!(
        h.state()
            .bard_runtime
            .song_recast(Source::Player, song(462)),
        p.quote.recast - p.quote.casting
    );
    assert!(h
        .state()
        .battle
        .entries()
        .iter()
        .any(|entry| matches!(entry.kind,
        world_core::battle::Kind::BardSongResolved { song: actual, target, applied: false, .. }
        if actual == song(462) && target == Target::Friendly(recipient))));
    // A finished effectless release and paid recast are inert history: old
    // catalogs can Continue after the pending action has finished.
    let (e, mut h) = cold(&root.0, true, e, h, false);
    let (mut old_entry, mut old) = fresh(&root.0, true, false);
    old.continue_character(&mut old_entry).unwrap();
    assert_eq!(old.state().pets.hostile(), h.state().pets.hostile());
    assert_eq!(old.state().bard_runtime, h.state().bard_runtime);
    drop(old);
    drop(old_entry);
    step(&mut h, 1);
    assert_eq!(h.state().pets.hostile().benefits(), before.benefits());
    assert_eq!(h.state().pets.hostile().regen_phase(), 0);
    assert_eq!(h.state().bard_knowledge.raw(Skill::Singing), 0);
    assert_eq!(h.state().bard_effects.counters().1, 1);
    assert_eq!(
        h.state()
            .bard_runtime
            .song_recast(Source::Player, song(462)),
        p.quote.recast - p.quote.casting - 1
    );
    assert!(world_core::job_access::enabled(Job::Bard));
    h.save(&SaveStore::new(&root.0, SCENE), camera()).unwrap();
    drop(h);
    drop(e);
}
