//! Independent host proof for additive WS policy, paid results and local effects.
use crate::{
    identity::{Appearance, CharacterEntry, Profile},
    journal::{Journal, Store},
    save::{self, Snapshot},
    Host,
};
use std::{path::PathBuf, sync::Arc};
use world_core::{
    area::{Actor, Binding, Definition, Role},
    authority::{Authority, Command, Request},
    campaign::Campaign,
    collision::CollisionWorld,
    inventory::Item,
    jobs::Job,
    melee_skills::Skill,
    weapon_skills::Id,
};
const TARGET: u32 = world_core::field_magic::ACTORS[0];
const SHOP: u32 = world_core::progression_gear::WEAPON_SUPPLIER;
struct Temporary(PathBuf);
impl Temporary {
    fn new() -> Self {
        static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        Self(std::env::temp_dir().join(format!(
            "ffxi-ws-host-{}-{}",
            std::process::id(),
            N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        )))
    }
}
impl Drop for Temporary {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
fn camera() -> save::Camera {
    save::Camera {
        yaw: 0.7,
        pitch: 0.35,
        distance: 6.,
    }
}
fn area(scene: u64) -> Definition {
    Definition::new_with_spawn(
        Binding {
            scene,
            area_ordinal: 120,
            entity_slot: 6964,
            entity_source: 91,
            area_source: 92,
        },
        vec![
            Actor {
                id: TARGET,
                source_row: 1,
                name: "Fixture opponent".into(),
                home: glam::Vec3::ZERO,
                radius: 0.3,
                height: 1.8,
                role: Role::Hostile,
            },
            Actor {
                id: SHOP,
                source_row: 2,
                name: "Fixture supplier".into(),
                home: glam::Vec3::new(1., 0., 1.5),
                radius: 0.3,
                height: 1.8,
                role: Role::Interactable,
            },
        ],
        glam::Vec3::new(0., 0., 1.5),
    )
    .unwrap()
}
fn authority(area: &Definition, ws: bool) -> Authority {
    let shop = world_core::area_shop::Definition::new(
        area,
        SHOP,
        world_core::family_weapons::offers().unwrap(),
    )
    .unwrap();
    // A floor of its own under each opponent a mission calls up in this zone;
    // that the real areas hold one is asset-cache's
    // `quest_monsters_have_footing_near_their_spots`.
    let called = world_core::quest_spawns::zone_spawns(area.binding().area_ordinal)
        .filter(|s| matches!(s.caller, world_core::quest_spawns::Caller::Mission(_)))
        .map(|s| s.at);
    let floor = std::iter::once(glam::Vec3::ZERO)
        .chain(called)
        .flat_map(|at| {
            [
                [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
                [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
            ]
            .map(|t| t.map(|v| (at + glam::Vec3::from(v)).to_array()))
        });
    Authority::new_area(
        CollisionWorld::new(floor),
        glam::Vec2::ZERO,
        area.binding().scene,
        Arc::new(area.clone()),
    )
    .unwrap()
    .with_control_content(true)
    .unwrap()
    .with_additional_content(true)
    .unwrap()
    .with_attribute_content(true)
    .unwrap()
    .with_race_attribute_content(true)
    .unwrap()
    .with_physical_content(true)
    .unwrap()
    .with_progression_gear_content(true)
    .unwrap()
    .with_combat_family_content(true)
    .unwrap()
    .with_weapon_skill_content(ws)
    .unwrap()
    .with_area_shop(Arc::new(shop))
    .unwrap()
}
fn fresh(area: &Definition, ws: bool) -> (Temporary, CharacterEntry, Host, save::SaveStore) {
    let root = Temporary::new();
    let store = save::SaveStore::new(&root.0, area.binding().scene);
    let mut entry = CharacterEntry::load(&root.0);
    let mut host = Host::new(authority(area, ws), entry.gate(), store.clone());
    entry
        .enter_with_starting_job("Weapons".into(), Appearance::Default, Some(Job::Warrior))
        .unwrap();
    host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
        .unwrap();
    host.without_kept_items();
    (root, entry, host, store)
}
fn sample(area: &Definition) -> Snapshot {
    let (_root, _entry, mut host, _store) = fresh(area, false);
    let mut cp = host.checkpoint();
    {
        let portable_data = cp.data_mut();
        portable_data.party_battle.race_attributes.adopt(
            portable_data.career,
            portable_data.inventory,
            portable_data.party_battle.attributes,
            world_core::attributes::Race::Hume,
            true,
        )
    }
    .unwrap();
    cp.health.hp = 17;
    host.authority.restore(cp.clone()).unwrap();
    crate::snapshot(host.state(), area.binding().scene, camera())
}
fn profile() -> Profile {
    Profile::with_starting_job("Weapons".into(), Appearance::Default, Some(Job::Warrior)).unwrap()
}
fn checksum(bytes: &mut [u8]) {
    let end = bytes.len() - 8;
    let sum = save::fingerprint(&bytes[..end]);
    bytes[end..].copy_from_slice(&sum.to_le_bytes());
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
#[test]
fn ws1_save97_frozen96_prefix_strict_tail_and_context_dependencies() {
    let old = sample(&area(42));
    let oldbytes = old.encode();
    assert_eq!(oldbytes[8..12], 96u32.to_le_bytes());
    let mut adopted = old.clone();
    {
        let portable_data = adopted.data_mut();
        portable_data.weapon_skills.adopt(
            portable_data.career,
            portable_data.party_battle.physical,
            portable_data.tactical.skills,
            true,
        )
    }
    .unwrap();
    let bytes = adopted.encode();
    assert_eq!(bytes.len(), save::WEAPON_SKILLS_SIZE);
    assert_eq!(bytes[8..12], 97u32.to_le_bytes());
    let mut retained = bytes[..save::RACE_ATTRIBUTES_SIZE - 8].to_vec();
    retained[8..12].copy_from_slice(&96u32.to_le_bytes());
    assert_eq!(retained, oldbytes[..save::RACE_ATTRIBUTES_SIZE - 8]);
    assert_eq!(Snapshot::decode(&bytes).unwrap(), adopted.clone());
    assert_eq!(Snapshot::decode(&oldbytes).unwrap().encode(), oldbytes);
    assert!(std::panic::catch_unwind(|| adopted.encode_extended(96)).is_err());
    for offset in [0, 4, 8, 16, 63] {
        let mut bad = bytes.clone();
        bad[save::RACE_ATTRIBUTES_SIZE - 8 + offset] ^= 128;
        checksum(&mut bad);
        assert!(Snapshot::decode(&bad).is_err(), "context{offset}");
    }
    for offset in [0, 4, 8, 16, 24, 31, 32, 127] {
        let mut bad = bytes.clone();
        bad[save::WEAPON_SKILL_CONTEXT_SIZE - 8 + offset] ^= 128;
        checksum(&mut bad);
        assert!(Snapshot::decode(&bad).is_err(), "field{offset}");
    }
    let mut unknown = bytes.clone();
    unknown[8..12].copy_from_slice(&98u32.to_le_bytes());
    checksum(&mut unknown);
    assert!(Snapshot::decode(&unknown).is_err());
    let mut bad = adopted.clone();
    bad.party_battle.physical = Default::default();
    assert!(bad.validate().is_err());
    let mut bad = adopted.clone();
    bad.tactical.skills = Default::default();
    assert!(bad.validate().is_err());
    let mut actual = authority(&area(42), false);
    let before = actual.checkpoint();
    assert!(actual
        .restore(crate::checkpoint(&(adopted.clone())))
        .is_err());
    assert_eq!(actual.checkpoint(), before.clone());
    assert_eq!(adopted.tactical, old.tactical);
    assert_eq!(adopted.inventory, old.inventory);
    assert_eq!(adopted.health, old.health);
}
#[test]
fn ws1_allvisited_exact_backup_cas_repeat_travel_and_revision_bounds() {
    let areas = [area(42), area(43)];
    let old = sample(&areas[0]);
    let journal = Journal::new(&profile(), old.clone()).unwrap();
    let world =
        crate::snapshot_checkpoint(&(authority(&areas[1], false).checkpoint()), 43, camera());
    let arrival = journal.arrive(old.clone(), world.clone()).unwrap();
    let before = journal.travel(old.clone(), arrival).unwrap().first_commit();
    let root = Temporary::new();
    let store = Store::new(&root.0, &profile()).unwrap();
    store.commit(None, &before).unwrap();
    let original = std::fs::read(store.path()).unwrap();
    assert!(store.adopt_weapon_skills(1, &areas, false).is_err());
    assert!(store.adopt_weapon_skills(1, &areas[..1], true).is_err());
    assert!(store
        .adopt_weapon_skills(
            1,
            &[areas[0].clone(), areas[1].clone(), areas[1].clone()],
            true
        )
        .is_err());
    assert_eq!(std::fs::read(store.path()).unwrap(), original);
    let backup = store.path().with_extension(format!(
        "journeys.before-migration-r1-{:016x}.bak",
        save::fingerprint(&original)
    ));
    std::fs::write(&backup, b"conflict").unwrap();
    assert!(store.adopt_weapon_skills(1, &areas, true).is_err());
    assert_eq!(std::fs::read(store.path()).unwrap(), original);
    std::fs::remove_file(&backup).unwrap();
    assert!(store.adopt_weapon_skills(1, &areas, true).unwrap());
    assert_eq!(std::fs::read(&backup).unwrap(), original);
    let upgraded = store.load().unwrap().unwrap();
    assert_eq!(upgraded.revision(), 2);
    assert_eq!(
        std::fs::read(store.path()).unwrap()[8..12],
        83u32.to_le_bytes()
    );
    for (old, new) in before.visited_worlds().zip(upgraded.visited_worlds()) {
        let mut normalized = new;
        normalized.weapon_skills = Default::default();
        assert_eq!(normalized, old.clone());
    }
    let exact = std::fs::read(store.path()).unwrap();
    let ticket = store.begin_restart().unwrap();
    assert!(store
        .restart(&ticket, &Journal::new(&profile(), old.clone()).unwrap())
        .is_err());
    assert_eq!(std::fs::read(store.path()).unwrap(), exact);
    assert!(!store.adopt_weapon_skills(2, &areas, true).unwrap());
    assert!(store.adopt_weapon_skills(1, &areas, true).is_err());
    assert_eq!(std::fs::read(store.path()).unwrap(), exact);
    let active = upgraded.active();
    let mut down = active.clone();
    down.weapon_skills = Default::default();
    assert!(upgraded.checkpoint(down.clone()).is_err());
    let oldvisit = before.visited_worlds().find(|s| s.zone == 42).unwrap();
    let arrived = upgraded.arrive(active.clone(), oldvisit).unwrap();
    assert!(arrived.weapon_skills.enabled());
    assert!(arrived.weapon_skill_effects.is_empty());
    let travelled = upgraded.travel(active.clone(), arrived).unwrap();
    store.commit(Some(2), &travelled).unwrap();
    assert_eq!(std::fs::read(&backup).unwrap(), original);
    assert_eq!(
        std::fs::read_dir(&root.0)
            .unwrap()
            .flatten()
            .filter(|e| e.path().extension().is_some_and(|x| x == "bak"))
            .count(),
        1
    );
    for revision in [u64::MAX - 1, u64::MAX] {
        let mut bounded = original.clone();
        bounded[24..32].copy_from_slice(&revision.to_le_bytes());
        checksum(&mut bounded);
        std::fs::write(store.path(), &bounded).unwrap();
        if revision == u64::MAX {
            assert!(store.adopt_weapon_skills(revision, &areas, true).is_err());
            assert_eq!(std::fs::read(store.path()).unwrap(), bounded);
        } else {
            assert!(store.adopt_weapon_skills(revision, &areas, true).unwrap());
            assert_eq!(store.load().unwrap().unwrap().revision(), u64::MAX);
            assert!(!store.adopt_weapon_skills(u64::MAX, &areas, true).unwrap());
        }
    }
}
#[test]
fn ws1_paid_shield_break_disk_continue_pause_and_local_cleanup() {
    let area = area(42);
    let (root, _entry, mut host, store) = fresh(&area, true);
    // The fight ends at the home range, which this small floor holds.
    host.set_chase_range(0.);
    assert!(host.state().weapon_skills.enabled());
    assert_eq!(host.state().tactical.amount(), 0);
    assert!(Skill::EVERY
        .into_iter()
        .all(|skill| host.state().tactical.skills.raw(skill) == 0));
    let mut cp = host.checkpoint();
    let rules = world_core::job_content::rules_for(cp.career).unwrap();
    // A controlled level/earned-skill fixture; adoption above granted neither.
    while cp.career.progress(Job::Warrior, rules).unwrap().level < 30 {
        cp.career.award(1000, rules).unwrap();
    }
    let mut wallet = cp.wallet.prepare().encode();
    wallet[16..20].copy_from_slice(&5000u32.to_le_bytes());
    cp.wallet = world_core::currency::Wallet::decode(&wallet).unwrap();
    cp.heading = std::f32::consts::FRAC_PI_2;
    host.authority.restore(cp.clone()).unwrap();
    // Controlled combat fixture starts rested after the synthetic level setup;
    // the real adoption above was independently asserted to grant no resources.
    let mut cp = host.checkpoint();
    cp.health.hp = host.state().resource_caps().hp;
    host.authority.restore(cp.clone()).unwrap();
    // The paid shop uses the same supplier conversation as ordinary play.
    assert!(send(&mut host, Command::Interact));
    assert_eq!(host.state().shop_open_blocker(SHOP), None);
    assert!(send(&mut host, Command::OpenShop(SHOP)));
    let gil = host.state().wallet.gil();
    assert!(send(
        &mut host,
        Command::BuyShop {
            actor: SHOP,
            item: Item::ButterflyAxe,
            count: 1
        }
    ));
    assert_eq!(host.state().wallet.gil(), gil - 2150);
    assert_eq!(host.state().inventory.count(Item::ButterflyAxe), 1);
    assert!(send(&mut host, Command::CloseShop));
    assert!(send(
        &mut host,
        Command::EquipWeapon(Some(Item::ButterflyAxe))
    ));
    let mut cp = host.checkpoint();
    for _ in 0..2000 {
        {
            let portable_data = cp.data_mut();
            portable_data
                .tactical
                .skills
                .train(portable_data.career, Skill::GreatAxe, 30)
        };
        if cp.tactical.skills.raw(Skill::GreatAxe) >= 50 {
            break;
        }
    }
    assert!(cp.tactical.skills.raw(Skill::GreatAxe) >= 50);
    for _ in 0..100 {
        cp.tactical.normal_impact(true, 1, 504);
    }
    host.authority.restore(cp.clone()).unwrap();
    assert!(send(&mut host, Command::SelectTarget(Some(TARGET))));
    assert!(send(&mut host, Command::Engage));
    assert!(send(&mut host, Command::SetAutoAttack(false)));
    let baseline = host.checkpoint();
    assert!(
        host.state().weapon_skill_blocker(Id::ShieldBreak).is_none(),
        "{:?}",
        host.state().weapon_skill_blocker(Id::ShieldBreak)
    );
    let mut paid = None;
    // Find a deterministic input stream with an actual successful proc. Every
    // candidate executes the real paid command; no effect is manually fabricated.
    let mut stream = baseline.tactical.skills;
    for _ in 0..512 {
        let mut candidate = baseline.clone();
        candidate.tactical.skills = stream;
        let mut actual = authority(&area, true);
        actual.restore(candidate.clone()).unwrap();
        // Selection is transient UI state, so reacquire the restored encounter.
        assert!(actual
            .receive(
                &Request {
                    sequence: actual.next_sequence(),
                    command: Command::SelectTarget(Some(TARGET)),
                }
                .encode()
                .unwrap(),
            )
            .unwrap());
        assert_eq!(actual.state().weapon_skill_blocker(Id::ShieldBreak), None);
        assert!(actual
            .receive(
                &Request {
                    sequence: actual.next_sequence(),
                    command: Command::UseWeaponSkill(Id::ShieldBreak)
                }
                .encode()
                .unwrap()
            )
            .unwrap());
        if !actual.state().weapon_skill_effects.is_empty() {
            paid = Some(actual);
            break;
        }
        stream.roll(100);
    }
    let actual = paid.expect("controlled stream must include a live Shield Break proc");
    let paid = crate::snapshot_checkpoint(&(actual.checkpoint()), 42, camera());
    assert!(paid.tactical.amount() < baseline.tactical.amount());
    assert!(paid.weapon_skill_effects.remaining(TARGET) > 0);
    assert_eq!(paid.weapon_skill_effects.evasion_down(TARGET), 40);
    assert_eq!(paid.inventory, baseline.inventory);
    assert_eq!(paid.wallet, baseline.wallet);
    paid.validate().unwrap();
    host.authority.restore(actual.checkpoint()).unwrap();
    host.save(&store, camera()).unwrap();
    let journal_path = host.character_save_path().unwrap().to_path_buf();
    let journey_bytes = std::fs::read(&journal_path).unwrap();
    let profile_bytes = std::fs::read(root.0.join("character.profile")).unwrap();
    let mut no_source = crate::transport::Client::shared_with_campaign(
        authority(&area, false),
        root.0.clone(),
        store.clone(),
        Arc::new(crate::connections::Graph::default()),
        false,
        Some(Campaign::SanDoria),
    )
    .unwrap();
    assert_eq!(
        no_source.enter("Ignored".into()).unwrap_err(),
        "Saved weapon skill policy requires complete content before fresh entry"
    );
    assert!(!no_source.entry().playing);
    assert_eq!(
        std::fs::read(root.0.join("character.profile")).unwrap(),
        profile_bytes
    );
    assert_eq!(std::fs::read(&journal_path).unwrap(), journey_bytes);
    drop(no_source);
    let mut resumed_entry = CharacterEntry::load(&root.0);
    let mut unavailable = Host::new(authority(&area, false), resumed_entry.gate(), store.clone());
    assert!(unavailable.continue_character(&mut resumed_entry).is_err());
    assert_eq!(std::fs::read(&journal_path).unwrap(), journey_bytes);
    drop(unavailable);
    let mut resumed_entry = CharacterEntry::load(&root.0);
    let mut resumed = Host::new(authority(&area, true), resumed_entry.gate(), store.clone());
    resumed.continue_character(&mut resumed_entry).unwrap();
    assert_eq!(resumed.checkpoint(), actual.checkpoint());
    assert_eq!(std::fs::read(&journal_path).unwrap(), journey_bytes);
    store.write(paid.clone()).unwrap();
    let exact = std::fs::read(&store.path).unwrap();
    let loaded = save::SaveStore::new(&root.0, 42).read().unwrap();
    assert_eq!(loaded, paid.clone());
    let mut continued = authority(&area, true);
    continued.restore(crate::checkpoint(&(loaded))).unwrap();
    assert_eq!(continued.checkpoint(), actual.checkpoint());
    let mut control = authority(&area, true);
    control.restore(actual.checkpoint()).unwrap();
    for _ in 0..13 {
        continued.advance(1. / 60.).unwrap();
        control.advance(1. / 60.).unwrap();
    }
    assert_eq!(continued.checkpoint(), control.checkpoint());
    assert_eq!(std::fs::read(&store.path).unwrap(), exact);
    let retained = continued.state().weapon_skill_effects;
    let tp = continued.state().tactical.amount();
    assert!(continued
        .receive(
            &Request {
                sequence: continued.next_sequence(),
                command: Command::TogglePause
            }
            .encode()
            .unwrap()
        )
        .unwrap());
    for _ in 0..60 {
        continued.advance(1. / 60.).unwrap();
    }
    assert_eq!(continued.state().weapon_skill_effects, retained);
    assert_eq!(continued.state().tactical.amount(), tp);
    let mut foreign = paid.clone();
    foreign.zone += 1;
    assert!(foreign.validate().is_err());
    let mut orphan = paid.clone();
    orphan.practice = None;
    assert!(orphan.validate().is_err());
    // Stopping autoattack alone does not retire the encounter or its debuff.
    assert!(!send(&mut host, Command::Disengage));
    assert!(!host.state().weapon_skill_effects.is_empty());
    assert!(send(
        &mut host,
        Command::Input {
            movement: -glam::Vec2::X,
            yaw: 0.,
        },
    ));
    for _ in 0..600 {
        // Refresh the ordinary held input before the host's input lease expires.
        assert!(send(
            &mut host,
            Command::Input {
                movement: -glam::Vec2::X,
                yaw: 0.,
            },
        ));
        host.advance(1. / 60.).unwrap();
        if host.state().practice.is_none_or(|r| !r.active()) {
            break;
        }
    }
    assert_eq!(
        host.state().practice.unwrap().outcome,
        world_core::practice::Outcome::Stopped,
        "ordinary escape beyond home must retire the encounter",
    );
    assert!(host.state().weapon_skill_effects.is_empty());
    assert!(host.state().weapon_skills.enabled());
}

/// A host standing in one authored scene. Only the shared shop fixture actor is
/// declared; the consulate and the mission givers must appear because the pack
/// injects them, not because the test declared them.
fn pack_scene_host(
    scene: u64,
    ordinal: u16,
    carried: world_core::other_nations::State,
    focus: Option<u32>,
) -> (Temporary, CharacterEntry, Host, save::SaveStore) {
    let definition = Definition::new_with_spawn(
        Binding {
            scene,
            area_ordinal: ordinal,
            entity_slot: 6964,
            entity_source: 91,
            area_source: 92,
        },
        vec![Actor {
            id: SHOP,
            source_row: 2,
            name: "Fixture supplier".into(),
            home: glam::Vec3::new(6., 0., 6.),
            radius: 0.3,
            height: 1.8,
            role: Role::Interactable,
        }],
        glam::Vec3::new(0., 0., 1.5),
    )
    .unwrap();
    let (root, entry, mut host, store) = fresh(&definition, false);
    // Travel: the same carry the host performs when it restores a checkpoint into
    // a newly entered area. Only earned state is carried, never a fabricated one.
    let mut cp = host.checkpoint();
    cp.other_nations = carried;
    // Walk up to the actor this step needs: the pack places its actors at
    // spawn-relative slots, so the character stands beside the intended one.
    let spawn = glam::Vec3::new(0., 0., 1.5);
    let offset = focus
        .map(|focus| {
            let slot = world_core::other_nations::actor_slot(scene, focus)
                .expect("the pack places this actor in this scene");
            world_core::other_nations::spawn_offset(slot)
        })
        .unwrap_or(glam::Vec3::ZERO);
    cp.position = glam::Vec3::new(spawn.x + offset.x, spawn.y, spawn.z + offset.z + 0.4);
    cp.heading = 0.;
    host.authority.restore(cp.clone()).unwrap();
    (root, entry, host, store)
}

/// Enlistment is the only in-game way to serve a nation, so it must work from a
/// completely fresh character with no injected state.
#[test]
fn consulate_enlistment_is_reachable_in_game() {
    use world_core::other_nations::{Nation, State};
    for (nation, scene) in [
        (Nation::Bastok, 0xb719_ea50_f241_525e),
        (Nation::Windurst, 0x3ac6_b918_3c1a_0c75),
    ] {
        let (root, _entry, mut host, _store) = pack_scene_host(
            scene,
            234,
            State::default(),
            Some(world_core::other_nations::enlist_actor(nation)),
        );
        assert_eq!(host.state().other_nations.nation(), None);
        let clerk = world_core::other_nations::enlist_actor(nation);
        // The consulate is present without the test declaring it.
        assert!(
            host.state()
                .npcs
                .iter()
                .find(|n| n.id == clerk)
                .is_some_and(|n| !n.pages.is_empty()),
            "{} consulate must stand in its capital",
            nation.label()
        );
        assert!(send(&mut host, Command::Interact));
        assert_eq!(host.state().other_nations.nation(), Some(nation));
        // Enlistment grants no rank and no reward.
        assert_eq!(host.state().other_nations.progress(nation).rank(), 0);
        // A second enlistment is a no-op, and the other nation is refused.
        assert!(send(&mut host, Command::CloseDialogue));
        assert!(send(&mut host, Command::Interact));
        assert_eq!(host.state().other_nations.nation(), Some(nation));
        drop(root);
    }
}

/// Walk every authored rank of one nation through the real authority: enlist at the
/// consulate, accept at that rank's giver, travel to the authored objective scene,
/// close at the giver for the authored reward, and prove each rank round-trips the
/// save codec. `whole_chain` additionally requires the closing citation.
fn walk_other_nation(nation: world_core::other_nations::Nation, whole_chain: bool) {
    use world_core::other_nations::{self, State};
    let authored: Vec<u8> = (1..=other_nations::MAX_RANK)
        .filter(|rank| other_nations::mission(nation, *rank).is_some())
        .collect();
    if whole_chain {
        assert_eq!(
            authored.len(),
            usize::from(other_nations::MAX_RANK),
            "the whole {} chain is authored",
            nation.label()
        );
    } else {
        assert!(
            !authored.is_empty(),
            "{} ranks are authored",
            nation.label()
        );
    }
    let expected: Vec<u8> = (1..=u8::try_from(authored.len()).unwrap()).collect();
    assert_eq!(
        authored,
        expected,
        "{} ranks are contiguous",
        nation.label()
    );

    // Enlist through the consulate in the nation's capital.
    let capital = other_nations::ENLIST
        .iter()
        .find(|(candidate, _, _)| *candidate == nation)
        .unwrap()
        .1;
    let (root, _entry, mut host, _store) = pack_scene_host(
        capital,
        234,
        State::default(),
        Some(other_nations::enlist_actor(nation)),
    );
    assert!(send(&mut host, Command::Interact));
    let mut carried = host.state().other_nations;
    assert_eq!(carried.nation(), Some(nation), "enlisted in game");
    drop(root);

    for rank in authored {
        if world_core::nation_events::line(nation, rank).is_some() {
            // Gate N1: this rank is driven by the owned events.
            walk_owned_line(nation, rank, &mut carried);
            continue;
        }
        let row = other_nations::mission(nation, rank).expect("authored row");
        let (giver, scene_id, target) = (row.giver, row.scene, row.target);

        // Accept at the giver.
        let (root, _entry, mut host, _store) = pack_scene_host(scene_id, 234, carried, Some(giver));
        assert!(
            host.state()
                .npcs
                .iter()
                .find(|n| n.id == giver)
                .is_some_and(|n| !n.pages.is_empty()),
            "rank {rank} giver must stand in its own zone"
        );
        assert_eq!(carried.progress(nation).stage(), 0);
        assert!(send(&mut host, Command::Interact), "rank {rank} accepts");
        carried = host.state().other_nations;
        assert!(carried.progress(nation).active(), "rank {rank} is active");
        assert_eq!(carried.progress(nation).stage(), 0);
        let begin = host.state().wallet.gil();
        let snapshot = crate::snapshot_checkpoint(&(host.checkpoint()), scene_id, camera());
        let saved = crate::save::Snapshot::decode(&snapshot.encode()).unwrap();
        assert_eq!(saved.other_nations.progress(nation).rank(), rank - 1);
        drop(root);

        // Travel to the objective: arriving there is what completes it.
        let (root, _entry, host, _store) = pack_scene_host(target, 234, carried, None);
        carried = host.state().other_nations;
        assert_eq!(
            carried.progress(nation).stage(),
            1,
            "rank {rank} objective completes on arrival"
        );
        assert_eq!(carried.progress(nation).rank(), rank - 1);
        let snapshot = crate::snapshot_checkpoint(&(host.checkpoint()), target, camera());
        let saved = crate::save::Snapshot::decode(&snapshot.encode()).unwrap();
        assert_eq!(
            saved.other_nations.progress(nation).stage(),
            1,
            "rank {rank} objective persists"
        );
        drop(root);

        // Return to the giver and close for the authored reward, exactly once.
        let (root, _entry, mut host, store) = pack_scene_host(scene_id, 234, carried, Some(giver));
        assert!(send(&mut host, Command::Interact), "rank {rank} closes");
        carried = host.state().other_nations;
        assert_eq!(carried.progress(nation).rank(), rank);
        assert!(!carried.progress(nation).active());
        assert_eq!(
            host.state().wallet.gil(),
            begin + row.gil,
            "rank {rank} pays its own reward"
        );
        assert!(send(&mut host, Command::CloseDialogue));
        assert!(send(&mut host, Command::Interact));
        assert_eq!(
            host.state().wallet.gil(),
            begin + row.gil,
            "rank {rank} cannot pay twice"
        );
        host.save(&store, camera()).unwrap();
        let snapshot = crate::snapshot_checkpoint(&(host.checkpoint()), scene_id, camera());
        let saved = crate::save::Snapshot::decode(&snapshot.encode()).unwrap();
        assert_eq!(
            saved.other_nations.progress(nation).rank(),
            rank,
            "rank {rank} survives the save codec"
        );
        assert_eq!(saved.other_nations.nation(), Some(nation));
        drop(root);
    }
    assert_eq!(carried.progress(nation).rank(), authored_len(nation));
    assert_eq!(
        carried.progress(nation).titled(),
        whole_chain,
        "{} citation only when the chain closes",
        nation.label()
    );
    if whole_chain {
        assert!(carried.available(nation).is_none());
        assert!(!carried.accept(nation));
    }
}

/// A host in the owned zone `zone` (its verified landscape), carrying
/// `carried`, standing beside mission NPC `focus` (placed by the authority on
/// the `nation_events` ring).
fn mission_zone_host(
    zone: u16,
    carried: world_core::other_nations::State,
    focus: Option<u32>,
) -> (Temporary, CharacterEntry, Host, save::SaveStore) {
    let scene = world_core::landscapes::VERIFIED
        .iter()
        .find(|l| l.area == zone)
        .expect("a verified landscape for the mission zone")
        .scene;
    let definition = Definition::new_with_spawn(
        Binding {
            scene,
            area_ordinal: zone,
            entity_slot: 6964,
            entity_source: 91,
            area_source: 92,
        },
        vec![Actor {
            id: SHOP,
            source_row: 2,
            name: "Fixture supplier".into(),
            home: glam::Vec3::new(9., 0., 9.),
            radius: 0.3,
            height: 1.8,
            role: Role::Interactable,
        }],
        glam::Vec3::new(0., 0., 1.5),
    )
    .unwrap();
    let (root, entry, mut host, store) = fresh(&definition, false);
    let mut cp = host.checkpoint();
    cp.other_nations = carried;
    // A collection's stage is the number of its parts held.
    if let Some((line, p)) = carried.line() {
        use world_core::nation_events as ne;
        if let Some((first, items)) = ne::collection(line.nation, line.rank, p.active(), p.stage())
        {
            for id in &items[..usize::from(p.stage() - first)] {
                let part = world_core::inventory::Item::decode(u32::from(*id)).unwrap();
                assert!(cp.inventory.add(part, 1));
            }
        }
    }
    // The ambassadors' doors of 3-3 want the Delkfutt Key.
    if focus.is_some_and(|f| world_core::nation_events::DELKFUTT_DOORS.contains(&f)) {
        let key = world_core::inventory::Item::DelkfuttKey;
        assert!(cp.inventory.add(key, 1));
    }
    let spawn = glam::Vec3::new(0., 0., 1.5);
    cp.position = focus
        .map(|focus| {
            let npc = host
                .state()
                .npcs
                .iter()
                .find(|n| n.id == focus)
                .expect("the mission NPC is placed in its zone")
                .position;
            // (On the floor of its own, for a mark far away.)
            npc + ((spawn - npc) * 0.1).clamp_length_max(1.5)
        })
        .unwrap_or(spawn);
    cp.heading = 0.;
    let at = cp.position;
    if let Err(e) = host.authority.restore(cp) {
        panic!("area {zone}, beside {focus:x?} at {at}: {e}");
    }
    (root, entry, host, store)
}

/// Gate N1: walk an owned-event rank step by step through the real
/// authority: each talk names its owned event (`MissionCue`), an accept step
/// waits for the event outcome (a refusal changes nothing), arrivals complete
/// on entry, and the last talk completes the rank for the row's reward.
fn walk_owned_line(
    nation: world_core::other_nations::Nation,
    rank: u8,
    carried: &mut world_core::other_nations::State,
) {
    use world_core::nation_events::{self as ne, Outcome, Trigger};
    let line = ne::line(nation, rank).unwrap();
    let row = world_core::other_nations::mission(nation, rank).unwrap();
    let mut paid = None;
    for i in ne::routes::walk(line) {
        let step = line.step(i).expect("a walk names steps");
        let before = carried.progress(nation);
        match step.trigger {
            Trigger::Talk(talks) => {
                // Each step is checked with its last listed NPC (a guard of
                // another zone for the Bastok guard steps).
                let t = talks.last().unwrap();
                let (root, _entry, mut host, _store) =
                    mission_zone_host(t.npc.zone, *carried, Some(t.npc.id));
                assert!(
                    host.state().npcs.iter().any(|n| n.id == t.npc.id),
                    "{} stands in zone {}",
                    t.npc.name,
                    t.npc.zone
                );
                let gil = host.state().wallet.gil();
                assert!(
                    send(&mut host, Command::Interact),
                    "step {i}: talk to {}",
                    t.npc.name
                );
                let cue = host
                    .state()
                    .battle
                    .entries()
                    .iter()
                    .rev()
                    .find_map(|e| match e.kind {
                        world_core::battle::Kind::MissionCue {
                            nation: n,
                            rank: r,
                            step: s,
                            npc,
                            advances,
                        } => ne::cue(n, r, s, npc, advances),
                        _ => None,
                    });
                let cue = cue.expect("the talk names an owned event");
                assert_eq!(
                    (cue.zone, cue.event, cue.advances),
                    (t.npc.zone, t.event, true)
                );
                if let Outcome::Equals(v) | Outcome::Not(v) = step.outcome {
                    // Still waiting: nothing changed yet.
                    assert_eq!(host.state().other_nations, *carried, "step {i} waits");
                    let refuse = match step.outcome {
                        Outcome::Equals(_) => 31,
                        _ => v,
                    };
                    assert!(!send(
                        &mut host,
                        Command::MissionEventResult {
                            played: true,
                            work: refuse
                        }
                    ));
                    assert_eq!(host.state().other_nations, *carried, "step {i} refused");
                    assert!(send(&mut host, Command::CloseDialogue));
                    assert!(send(&mut host, Command::Interact));
                    let accept = match step.outcome {
                        Outcome::Equals(v) => v,
                        _ => v + 1,
                    };
                    assert!(send(
                        &mut host,
                        Command::MissionEventResult {
                            played: true,
                            work: accept
                        }
                    ));
                }
                if ne::routes::ends(line, i) {
                    paid = Some(host.state().wallet.gil() - gil);
                }
                *carried = host.state().other_nations;
                drop(root);
            }
            Trigger::Scene(_) | Trigger::Arrive(_) => {
                let (zone, scene) = match step.trigger {
                    Trigger::Scene(talks) => (talks[0].npc.zone, Some(talks[0].event)),
                    Trigger::Arrive(zone) => (zone, None),
                    _ => unreachable!(),
                };
                // What a character of this fixture holds before the arrival.
                let (root, _entry, host, _store) =
                    mission_zone_host(zone, world_core::other_nations::State::default(), None);
                let gil = host.state().wallet.gil();
                drop(root);
                let (root, _entry, mut host, _store) = mission_zone_host(zone, *carried, None);
                // One that counts only from a neighbouring area waits for it.
                if let Some(from) = ne::routes::from(line, i) {
                    assert_eq!(
                        host.state().other_nations,
                        *carried,
                        "step {i}: not by itself"
                    );
                    assert!(host.authority.mission_arrival(Some(from)), "step {i}");
                }
                if let Some(event) = scene {
                    assert_eq!(
                        host.state().maw_event.map(|(z, e, _, _)| (z, e)),
                        Some((zone, event)),
                        "step {i}: the scene plays on arriving"
                    );
                }
                if ne::routes::ends(line, i) {
                    paid = Some(host.state().wallet.gil() - gil);
                }
                *carried = host.state().other_nations;
                drop(root);
            }
            Trigger::Geyser(_)
            | Trigger::Defeat { .. }
            | Trigger::Examine(_)
            | Trigger::Collect { .. }
            | Trigger::Fight { .. }
            | Trigger::Battlefield { .. } => {
                // The defeat hook is checked in world-core
                // (`nation_event_tests`); here the step is carried out as the
                // hook does.
                carried.perform_step(nation).unwrap();
            }
        }
        let after = carried.progress(nation);
        if ne::routes::ends(line, i) {
            assert_eq!(after.rank(), rank, "rank {rank} completes");
            assert!(!after.active());
        } else {
            assert!(after.active(), "step {i} leaves the rank active");
            assert_eq!(
                (Some(after.stage()), after.rank()),
                (
                    if before.active() {
                        ne::routes::stage_after(line, true, before.stage(), i)
                    } else {
                        Some(0)
                    },
                    rank - 1
                ),
                "step {i} advances once"
            );
        }
        let snapshot = crate::snapshot_checkpoint(
            &{
                let (root, _e, host, _s) = mission_zone_host(241, *carried, None);
                let cp = host.checkpoint();
                drop(root);
                cp
            },
            0,
            camera(),
        );
        let saved = crate::save::Snapshot::decode(&snapshot.encode()).unwrap();
        assert_eq!(
            saved.other_nations, *carried,
            "step {i} survives the save codec"
        );
    }
    assert_eq!(paid, Some(row.gil), "the rank pays its row's reward once");
}

fn authored_len(nation: world_core::other_nations::Nation) -> u8 {
    (1..=world_core::other_nations::MAX_RANK)
        .filter(|rank| world_core::other_nations::mission(nation, *rank).is_some())
        .count() as u8
}

#[test]
fn bastok_chain_accepts_advances_completes_and_persists() {
    walk_other_nation(world_core::other_nations::Nation::Bastok, true);
}

#[test]
fn windurst_chain_accepts_advances_completes_and_persists() {
    walk_other_nation(world_core::other_nations::Nation::Windurst, true);
}
