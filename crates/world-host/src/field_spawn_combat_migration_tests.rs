//! re770: the field spawn upgrade of a journal saved mid-fight (a v101 save
//! taken while engaged). The fight is played and saved through the host on
//! an analytical floor (a pad under each authored home); never reads a
//! player profile.
use super::*;
use crate::{
    identity::{Appearance, CharacterEntry},
    population_migration::{Change, Expansion},
    save, Host,
};
use glam::{Vec2, Vec3};
use std::sync::Arc;
use world_core::{
    area::{Actor, Binding, Definition, Role},
    attributes::Race,
    authority::{Authority, Command, Request},
    campaign::Campaign,
    collision::CollisionWorld,
    jobs::Job,
    party_abilities::Ability,
    practice::Outcome,
};

const TARGET: u32 = world_core::field_magic::ACTORS[0];
/// re774: a second ordinary hostile of the zone.
const KIN: u32 = world_core::field_magic::ACTORS[1];
const ZONE: u16 = 120;
const SCENE: u64 = 0x5eed_0000 + ZONE as u64;
const ENTRY: Vec3 = Vec3::new(0., -500., 0.);

struct Temporary(PathBuf);
impl Temporary {
    fn new() -> Self {
        static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let root = std::env::temp_dir().join(format!(
            "ffxi-field-spawn-combat-{}-{}",
            std::process::id(),
            N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        fs::create_dir_all(&root).unwrap();
        Self(root)
    }
    fn files(&self) -> Vec<(PathBuf, Vec<u8>)> {
        let mut files = fs::read_dir(&self.0)
            .unwrap()
            .map(|e| {
                let p = e.unwrap().path();
                (p.clone(), crate::snapshot_read(p))
            })
            .collect::<Vec<_>>();
        files.sort();
        files
    }
}
impl Drop for Temporary {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn pad(c: Vec3, half: f32) -> [[[f32; 3]; 3]; 2] {
    let (a, b) = (c - Vec3::new(half, 0., half), c + Vec3::new(half, 0., half));
    [
        [[a.x, c.y, a.z], [b.x, c.y, b.z], [b.x, c.y, a.z]],
        [[a.x, c.y, a.z], [a.x, c.y, b.z], [b.x, c.y, b.z]],
    ]
}

/// The three populations of one zone: the pre-field (v97 "toau") one with
/// its one authored hostile, the revision 1-2 field population (v99
/// "field2") and the current revision 3 one (v102 "field3").
struct Zone {
    toau: Definition,
    field2: Definition,
    field3: Definition,
    collision: CollisionWorld,
    triangles: Vec<[[f32; 3]; 3]>,
}
impl Zone {
    fn new() -> Self {
        Self::with_kin(false)
    }
    /// re774: `kin`: a second authored hostile 3 m from the first.
    fn with_kin(kin: bool) -> Self {
        assert!(world_core::regional_content::region(ZONE).is_none());
        let binding = Binding {
            scene: SCENE,
            area_ordinal: ZONE,
            entity_slot: 6964,
            entity_source: 91,
            area_source: 92,
        };
        let mut actors = vec![Actor {
            id: TARGET,
            source_row: 1,
            name: "Fixture opponent".into(),
            home: ENTRY,
            radius: 0.3,
            height: 1.8,
            role: Role::Hostile,
        }];
        if kin {
            actors.push(Actor {
                id: KIN,
                source_row: 2,
                name: "Fixture kin".into(),
                home: ENTRY + Vec3::new(3., 0., 0.),
                radius: 0.3,
                height: 1.8,
                role: Role::Hostile,
            });
        }
        let toau =
            Definition::new_with_spawn(binding, actors, ENTRY + Vec3::new(0., 0., 1.5)).unwrap();
        let field3 = world_core::field_spawns::extend(&toau).unwrap().unwrap();
        let older: Vec<_> = field3
            .actors()
            .iter()
            .filter(|a| {
                toau.actor(a.id).is_none()
                    && world_core::field_spawns::spawn(a.id).is_some_and(|s| s.revision <= 2)
            })
            .cloned()
            .collect();
        assert!(!older.is_empty());
        let field2 = toau.extend_actors(older).unwrap();
        assert!(field2.actors().len() < field3.actors().len());
        world_core::field_spawns::validate_expansion(&field2, &field3).unwrap();
        let mut triangles = Vec::new();
        triangles.extend(pad(ENTRY, 30.));
        for actor in field3.actors() {
            triangles.extend(pad(actor.home, 1.));
        }
        let collision = CollisionWorld::new(triangles.clone()).for_scene(SCENE);
        for area in [&toau, &field2, &field3] {
            area.validate_scene(SCENE, &collision).unwrap();
        }
        Self {
            toau,
            field2,
            field3,
            collision,
            triangles,
        }
    }
    fn change<'a>(&'a self, before: &'a Definition) -> Change<'a> {
        Change {
            expansion: Some(Expansion::FieldSpawns),
            before,
            after: &self.field3,
            collision: &self.collision,
            objective: None,
            loot: None,
            shop: None,
        }
    }
    fn authority(&self, area: &Definition) -> Authority {
        self.authority_with(area, false)
    }
    /// re774: with the ordinary multi-enemy roster (where linked and
    /// aggressive field monsters park) available.
    fn authority_with(&self, area: &Definition, ambient: bool) -> Authority {
        Authority::new_area(
            CollisionWorld::new(self.triangles.clone()),
            ENTRY.truncate(),
            SCENE,
            Arc::new(area.clone()),
        )
        .unwrap()
        .with_control_content(true)
        .unwrap()
        .with_additional_content(true)
        .unwrap()
        .with_attribute_content(true)
        .unwrap()
        .with_race_attribute_source(Some(world_core::race_attributes::SOURCE_V2))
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
        .with_ambient_content(ambient)
        .unwrap()
    }
}

fn camera() -> save::Camera {
    save::Camera {
        yaw: 0.7,
        pitch: 0.35,
        distance: 6.,
    }
}

fn send(host: &mut Host, command: Command) -> bool {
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

/// Play into a fight with `before`'s hostile and save mid-fight, exactly as
/// v101 autosaves an engaged character: a Hume through the host's own save,
/// another race (adopted on the created character, as the race upgrade
/// does) through its profile's journal.
fn saved_mid_fight(zone: &Zone, before: &Definition, race: Race) -> Temporary {
    let (root, mut host, store, _entry) = created(zone, before, race);
    assert!(send(&mut host, Command::SelectTarget(Some(TARGET))));
    assert!(send(
        &mut host,
        Command::UsePartyAbility {
            ability: Ability::Provoke,
            member: None
        }
    ));
    let _ = send(&mut host, Command::Engage);
    for _ in 0..240 {
        host.advance(1. / 60.).unwrap();
    }
    let round = host.state().practice.expect("engaged");
    assert!(round.active());
    assert!(!host.state().enmity.is_empty());
    persist(&root, &mut host, &store, race);
    root
}

/// A level 30 Warrior of `race` at full HP beside `before`'s hostile.
fn created(
    zone: &Zone,
    before: &Definition,
    race: Race,
) -> (Temporary, Host, save::SaveStore, CharacterEntry) {
    created_with(zone, before, race, false)
}
fn created_with(
    zone: &Zone,
    before: &Definition,
    race: Race,
    ambient: bool,
) -> (Temporary, Host, save::SaveStore, CharacterEntry) {
    let root = Temporary::new();
    let store = save::SaveStore::new(&root.0, SCENE);
    let mut entry = CharacterEntry::load(&root.0);
    let mut host = Host::new(
        zone.authority_with(before, ambient),
        entry.gate(),
        store.clone(),
    );
    entry
        .enter_with_starting_job("Midfight".into(), Appearance::Default, Some(Job::Warrior))
        .unwrap();
    host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
        .unwrap();
    let mut cp = host.checkpoint();
    let rules = world_core::job_content::rules_for(cp.career).unwrap();
    while cp.career.progress(Job::Warrior, rules).unwrap().level < 30 {
        cp.career.award(1000, rules).unwrap();
    }
    if race != Race::Hume {
        let data = cp.data_mut();
        data.party_battle.race_attributes = Default::default();
        data.party_battle
            .race_attributes
            .adopt_with_readiness(
                data.career,
                data.inventory,
                data.party_battle.attributes,
                race,
                world_core::race_attributes::Readiness::from_source(
                    SCENE,
                    world_core::race_attributes::SOURCE_V2,
                )
                .unwrap(),
            )
            .unwrap();
    }
    host.authority.restore(cp).unwrap();
    let mut cp = host.checkpoint();
    cp.health.hp = host.state().resource_caps().hp;
    host.authority.restore(cp).unwrap();
    (root, host, store, entry)
}

/// Save as v101 does: a Hume through the host, another race through its
/// profile's journal.
fn persist(root: &Temporary, host: &mut Host, store: &save::SaveStore, race: Race) {
    if race == Race::Hume {
        host.save(store, camera()).unwrap();
    } else {
        // As `Host::save`: the called monsters leave first (the zone's
        // field masters' pets join once nothing fights; no save holds one).
        host.authority.dismiss_quest_spawns().unwrap();
        let snapshot = crate::snapshot(host.state(), SCENE, camera());
        let profile = profile(race);
        let journal = Journal::new(&profile, snapshot).unwrap().first_commit();
        Store::new(&root.0, &profile)
            .unwrap()
            .commit(None, &journal)
            .unwrap();
    }
}

fn profile(race: Race) -> Profile {
    let appearance = match race {
        Race::Hume => Appearance::Default,
        Race::Mithra => Appearance::Mithra,
        Race::Galka => Appearance::Galka,
        _ => unreachable!(),
    };
    Profile::with_starting_job("Midfight".into(), appearance, Some(Job::Warrior)).unwrap()
}

/// Play `authority` until its fight ends.
fn finish(authority: &mut Authority) -> world_core::practice::Round {
    for _ in 0..60 * 300 {
        if authority.state().practice.is_some_and(|r| !r.active()) {
            break;
        }
        authority.advance(1. / 60.).unwrap();
    }
    authority.state().practice.unwrap()
}

/// Upgrade a mid-fight journal (`before` -> field3), then load it on the
/// field3 world: the same fight goes on to the same end it reaches on the
/// predecessor world.
fn upgrade_and_finish(zone: &Zone, before: &Definition, race: Race) {
    let root = saved_mid_fight(zone, before, race);
    let profile = profile(race);
    let store = Store::new(&root.0, &profile).unwrap();
    let old = store.load().unwrap().unwrap();
    let prior = old.active();
    assert_eq!(prior.area_identity, before.identity());
    let fight = prior.practice.unwrap();
    assert!(fight.active());
    // The departure check (travel, other upgrades) still refuses this save.
    assert_eq!(
        safe_departure(&prior).unwrap_err(),
        "Finish combat, casting or rest before travelling."
    );
    assert!(store
        .upgrade_field_spawns(old.revision(), &[zone.change(before)])
        .unwrap());
    let current = store.load().unwrap().unwrap();
    assert_eq!(current.revision(), old.revision() + 1);
    let record = current.active();
    assert_eq!(record.area_identity, zone.field3.identity());
    // re772: the grown population (zone 120 through revision 5, 294
    // hostiles) is above the inline 128 rows: the mid-fight record is a
    // save155 (AXT1) inside a journal137.
    assert!(zone.field3.actors().len() > world_core::area::LEGACY_ACTORS);
    assert!(record.actors_extended());
    assert_eq!(
        record.encode()[8..12],
        save::ACTOR_EXTENSION_SAVE_VERSION.to_le_bytes()
    );
    assert_eq!(current.encode().unwrap()[8..12], 137u32.to_le_bytes());
    // The fight, the enemy's HP, its hate and the character are exactly the
    // saved ones: nothing is settled, refunded or granted.
    let mut same = record.clone();
    same.area_identity = prior.area_identity;
    same.area_combat = prior.area_combat;
    same.area_motion = prior.area_motion;
    same.steal_claims = prior.steal_claims;
    same.fire_witness = prior.fire_witness.clone();
    same.enmity = prior.enmity;
    same.weapon_skill_effects = prior.weapon_skill_effects;
    assert_eq!(same, prior);
    assert_eq!(record.practice, Some(fight));
    for id in before.actors().iter().map(|a| a.id) {
        assert_eq!(
            record.area_combat.remaining(id),
            prior.area_combat.remaining(id)
        );
        assert_eq!(record.area_motion.pose(id), prior.area_motion.pose(id));
    }
    for actor in zone.field3.actors() {
        if before.actor(actor.id).is_none() {
            let pose = record.area_motion.pose(actor.id).unwrap();
            assert_eq!(pose.position, actor.home);
        }
    }
    assert_eq!(
        record.enmity.entry(TARGET, 0),
        prior.enmity.entry(TARGET, 0)
    );
    // Exact predecessor backup.
    let original = old.encode().unwrap();
    let backup = store.path().with_extension(format!(
        "journeys.before-migration-r{}-{:016x}.bak",
        old.revision(),
        fingerprint(&original)
    ));
    assert_eq!(fs::read(backup).unwrap(), original);
    // Already current: a no-op.
    let files = root.files();
    assert!(!store
        .upgrade_field_spawns(current.revision(), &[zone.change(before)])
        .unwrap());
    assert_eq!(root.files(), files);
    // The game loads it on the grown world and the fight goes on: it ends
    // exactly as the same save's fight ends on the predecessor world.
    let mut grown = zone.authority(&zone.field3);
    grown.restore(crate::checkpoint(&record)).unwrap();
    assert_eq!(grown.state().practice, Some(fight));
    let mut control = zone.authority(before);
    control.restore(crate::checkpoint(&prior)).unwrap();
    let ended = finish(&mut grown);
    assert!(matches!(ended.outcome, Outcome::Won | Outcome::Lost));
    assert_eq!(ended, finish(&mut control));
    assert_eq!(grown.state().health, control.state().health);
    assert_eq!(grown.state().career, control.state().career);
    assert_eq!(grown.state().inventory, control.state().inventory);
    if race == Race::Hume {
        // Continue through the host on the grown world.
        let saves = save::SaveStore::new(&root.0, SCENE);
        let mut entry = CharacterEntry::load(&root.0);
        let mut host = Host::new(zone.authority(&zone.field3), entry.gate(), saves);
        host.continue_character(&mut entry).unwrap();
        assert_eq!(host.state().practice, Some(fight));
        assert_eq!(host.checkpoint(), crate::checkpoint(&record));
    }
}

#[test]
fn a_toau_save_taken_mid_fight_grows_to_field3_and_the_fight_continues() {
    let zone = Zone::new();
    upgrade_and_finish(&zone, &zone.toau, Race::Hume);
}

#[test]
fn a_field2_save_taken_mid_fight_grows_to_field3_and_the_fight_continues() {
    let zone = Zone::new();
    upgrade_and_finish(&zone, &zone.field2, Race::Hume);
}

#[test]
fn a_mithra_and_a_galka_saved_mid_fight_grow_from_toau_and_field2() {
    let zone = Zone::new();
    for race in [Race::Mithra, Race::Galka] {
        upgrade_and_finish(&zone, &zone.toau, race);
        upgrade_and_finish(&zone, &zone.field2, race);
    }
}

/// A save taken while resting upgrades with its rest in progress, and the
/// rest goes on exactly as on the predecessor world.
#[test]
fn a_save_taken_while_resting_grows_and_keeps_resting() {
    let zone = Zone::new();
    for before in [&zone.toau, &zone.field2] {
        let (root, mut host, store, _entry) = created(&zone, before, Race::Mithra);
        let mut cp = host.checkpoint();
        cp.health.hp /= 3;
        host.authority.restore(cp).unwrap();
        assert!(send(&mut host, Command::Rest));
        for _ in 0..120 {
            host.advance(1. / 60.).unwrap();
        }
        assert!(host.state().health.resting.is_some());
        persist(&root, &mut host, &store, Race::Mithra);
        let store = Store::new(&root.0, &profile(Race::Mithra)).unwrap();
        let old = store.load().unwrap().unwrap();
        let prior = old.active();
        assert!(safe_departure(&prior).is_err());
        assert!(store
            .upgrade_field_spawns(old.revision(), &[zone.change(before)])
            .unwrap());
        let record = store.load().unwrap().unwrap().active();
        assert_eq!(record.health, prior.health);
        let mut grown = zone.authority(&zone.field3);
        grown.restore(crate::checkpoint(&record)).unwrap();
        let mut control = zone.authority(before);
        control.restore(crate::checkpoint(&prior)).unwrap();
        for _ in 0..600 {
            grown.advance(1. / 60.).unwrap();
            control.advance(1. / 60.).unwrap();
        }
        assert!(grown.state().health.hp > prior.health.hp);
        assert_eq!(grown.state().health, control.state().health);
    }
}

/// A defeated save (the fight lost, waiting to return home) is still
/// refused before anything is written, with a message the player can act on.
#[test]
fn a_defeated_save_is_refused_without_touching_the_journal() {
    let zone = Zone::new();
    let (root, mut host, store, _entry) = created(&zone, &zone.toau, Race::Hume);
    let mut cp = host.checkpoint();
    cp.health.hp = 1;
    host.authority.restore(cp).unwrap();
    assert!(send(&mut host, Command::SelectTarget(Some(TARGET))));
    let _ = send(&mut host, Command::Engage);
    for _ in 0..60 * 120 {
        if host.state().health.hp == 0 {
            break;
        }
        host.advance(1. / 60.).unwrap();
    }
    assert_eq!(host.state().health.hp, 0);
    persist(&root, &mut host, &store, Race::Hume);
    let store = Store::new(&root.0, &profile(Race::Hume)).unwrap();
    let old = store.load().unwrap().unwrap();
    let files = root.files();
    assert_eq!(
        store
            .upgrade_field_spawns(old.revision(), &[zone.change(&zone.toau)])
            .unwrap_err(),
        "Return home after the defeat in the previous build (launcher: Switch build), save, then play this build again."
    );
    assert_eq!(root.files(), files);
}

/// re774: a save taken while linked field monsters fight beside the focus
/// (parked bodies of the ordinary roster), and one whose roster was used
/// and is empty again, grow in place: the parked bodies, their enemy HP and
/// the roster's history are carried and relabelled to the grown world.
#[test]
fn a_save_with_parked_linked_monsters_grows_and_keeps_them() {
    let zone = Zone::with_kin(true);
    let before = &zone.field2;
    for emptied in [false, true] {
        let (root, mut host, store, _entry) = created_with(&zone, before, Race::Hume, true);
        assert!(send(&mut host, Command::SelectTarget(Some(TARGET))));
        let _ = send(&mut host, Command::Engage);
        for _ in 0..120 {
            host.advance(1. / 60.).unwrap();
        }
        assert!(host.state().practice.is_some_and(|r| r.active()));
        // The kin enters the fight and the first opponent parks beside
        // the new focus (the ordinary roster re774's linking parks in).
        assert!(send(&mut host, Command::SelectTarget(Some(KIN))));
        let mut entered = false;
        for _ in 0..600 {
            if send(&mut host, Command::Engage) && host.state().ambient.has_rounds() {
                entered = true;
                break;
            }
            // An engaged field monster is held until the player reaches it.
            let d = host
                .state()
                .npcs
                .iter()
                .find(|n| n.id == KIN)
                .unwrap()
                .position
                - host.state().player.position;
            send(
                &mut host,
                Command::Input {
                    movement: if d.length() > 2. { Vec2::Y } else { Vec2::ZERO },
                    yaw: (-d.x).atan2(-d.z),
                },
            );
            host.advance(1. / 60.).unwrap();
        }
        send(
            &mut host,
            Command::Input {
                movement: Vec2::ZERO,
                yaw: 0.,
            },
        );
        assert!(entered, "the kin never entered the fight");
        let mut cp = host.checkpoint();
        if emptied {
            // The parked body leaves; the roster keeps its history.
            world_core::authority::retire_ambient_checkpoint(&mut cp).unwrap();
        }
        host.authority.restore(cp).unwrap();
        assert_eq!(host.state().ambient.has_rounds(), !emptied);
        assert!(host.state().ambient.used());
        persist(&root, &mut host, &store, Race::Hume);
        let store = Store::new(&root.0, &profile(Race::Hume)).unwrap();
        let old = store.load().unwrap().unwrap();
        let prior = old.active();
        assert!(store
            .upgrade_field_spawns(old.revision(), &[zone.change(before)])
            .unwrap());
        let record = store.load().unwrap().unwrap().active();
        assert_eq!(record.ambient.rounds(), prior.ambient.rounds());
        assert_eq!(
            record.ambient.world(),
            Some((SCENE, zone.field3.identity()))
        );
        assert_eq!(record.practice, prior.practice);
        let mut grown = zone.authority_with(&zone.field3, true);
        grown.restore(crate::checkpoint(&record)).unwrap();
        assert_eq!(grown.state().ambient.has_rounds(), !emptied);
    }
}

/// The save a player makes (a prepared one, written with the weather) works
/// while field monsters' pets have joined the area.
#[test]
fn a_prepared_save_sends_the_called_monsters_away_first() {
    let mut zone = Zone::new();
    // Floor for a pet beside each master.
    for s in world_core::quest_spawns::zone_spawns(ZONE) {
        let master = world_core::monster_pets::master_of(s.id);
        if let Some(m) = master.and_then(|m| zone.field3.actor(m)) {
            zone.triangles.extend(pad(m.home, 6.));
        }
    }
    let (_root, mut host, store, _entry) = created(&zone, &zone.field3, Race::Hume);
    let base = zone.field3.identity();
    for _ in 0..60 {
        host.authority.advance(1. / 60.).unwrap();
    }
    let joined = |h: &Host| h.state().area.as_ref().unwrap().identity() != base;
    assert!(joined(&host), "the masters' pets join");
    let barrier =
        crate::transport::presentation::SaveBarrier::new(&mut host, store.clone(), camera(), 1)
            .unwrap();
    assert_eq!(barrier.ticket.area_identity, base);
    let ticket = barrier.ticket.clone();
    barrier.commit(&mut host, ticket, None).unwrap();
    host.recall_after_save();
    // And once more, over the record just written.
    for _ in 0..60 {
        host.authority.advance(1. / 60.).unwrap();
    }
    assert!(joined(&host), "and join again");
    let again =
        crate::transport::presentation::SaveBarrier::new(&mut host, store, camera(), 2).unwrap();
    let ticket = again.ticket.clone();
    again.commit(&mut host, ticket, None).unwrap();
}
