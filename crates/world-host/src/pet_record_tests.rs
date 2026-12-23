//! Independent append-only pet records, paid actions and character travel.
//! Trusted private fixtures exercise the shared foundation without enabling jobs.
use crate::{
    identity::Profile,
    journal::{Journal, Store},
    save::{self, SaveStore, Snapshot, PET_SIZE, WAVE_D_SAM_SIZE},
};
use std::{
    fs,
    sync::atomic::{AtomicU64, Ordering},
};
use world_core::{
    authority::Authority,
    battle::Kind,
    jobs::{ChangeContext, Job},
    pets::{Admission, Owner, Recipient, Target},
};
static NEXT: AtomicU64 = AtomicU64::new(0);
fn temporary(label: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!(
        "ffxi-pet-{label}-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ))
}
fn capture(host: &Authority, camera: Snapshot) -> Snapshot {
    crate::snapshot_checkpoint(
        &(host.checkpoint()),
        camera.zone,
        crate::saved_camera(&(camera.clone())),
    )
}
fn rehash(bytes: &mut [u8]) {
    let end = bytes.len() - 8;
    let hash = save::fingerprint(&bytes[..end]);
    bytes[end..].copy_from_slice(&hash.to_le_bytes());
}
fn generation_receipt() -> (Snapshot, Snapshot) {
    let old = save::tests::wave_a_sample();
    let mut current = old.clone();
    assert!(current
        .pets
        .player_mut()
        .admit(Admission::called(Owner::Player, 2, 1, old.zone, old.area_identity).unwrap())
        .unwrap());
    current.pets.player_mut().retire();
    current.validate().unwrap();
    (old.clone(), current.clone())
}
#[test]
fn pet_save124_appends_only_and_previous123_defaults_remain_exact() {
    let (old, current) = generation_receipt();
    let previous = old.encode_extended(123);
    assert_eq!(previous.len(), WAVE_D_SAM_SIZE);
    assert_eq!(Snapshot::decode(&previous).unwrap(), old);
    assert!(!Snapshot::decode(&previous).unwrap().pets.used());
    let bytes = current.encode();
    assert_eq!(&bytes[8..12], &124u32.to_le_bytes());
    assert_eq!(bytes.len(), PET_SIZE);
    assert_eq!(bytes.len() - previous.len(), world_core::pets::RECORD_SIZE);
    assert_eq!(&bytes[..8], &previous[..8]);
    assert_eq!(
        &bytes[12..WAVE_D_SAM_SIZE - 8],
        &previous[12..WAVE_D_SAM_SIZE - 8]
    );
    assert_eq!(Snapshot::decode(&bytes).unwrap(), current);
    assert!(std::panic::catch_unwind(|| current.encode_extended(123)).is_err());
}
#[test]
fn corrupt_pet_append_with_recomputed_checksums_fails_without_rewriting_disk() {
    let (_, current) = generation_receipt();
    let bytes = current.encode();
    let root = temporary("corruption");
    fs::create_dir_all(&root).unwrap();
    let store = SaveStore::new(&root, current.zone);
    for offset in [0, 4, 8, 508, 1024, 1279] {
        let mut bad = bytes.clone();
        bad[WAVE_D_SAM_SIZE - 8 + offset] ^= 0x80;
        rehash(&mut bad);
        fs::write(&store.path, &bad).unwrap();
        assert!(store.read().is_err(), "corrupt pet append byte {offset}");
        assert_eq!(fs::read(&store.path).unwrap(), bad);
    }
    let mut oversized = bytes;
    oversized.push(0);
    fs::write(&store.path, &oversized).unwrap();
    assert!(store.read().is_err());
    assert_eq!(fs::read(&store.path).unwrap(), oversized);
    fs::remove_dir_all(root).unwrap();
}
fn paid_hostile() -> Snapshot {
    let (mut saved, _) = save::tests::ranged_projectile_samples();
    let owner = world_core::field_magic::ACTORS[0];
    assert_eq!(saved.practice.unwrap().opponent.npc_id(), owner);
    // Legacy owner rounds deliberately have no native reference; use the
    // same conservative level-one fallback as the runtime admission guard.
    let owner_level = saved
        .practice
        .unwrap()
        .enemy_reference()
        .and_then(|reference| {
            world_core::enemies::builtin()
                .ok()?
                .resolve(reference)
                .ok()
                .map(|definition| definition.level)
        })
        .unwrap_or(1);
    let member = if saved.party_abilities.enabled() {
        {
            let saved = saved.data_mut();
            saved.enmity.victim(
                owner,
                world_core::enmity::actor_mask(saved.career, saved.health.hp, saved.party_battle),
            )
        }
        .and_then(|actor| {
            if actor == 0 {
                None
            } else {
                world_core::party::Member::decode(actor).ok()
            }
        })
    } else {
        {
            let saved = saved.data_mut();
            saved.party_battle.defender(saved.career.party())
        }
    };
    let target = Target::Friendly(member.map_or(Recipient::Player, Recipient::Companion));
    let position = member.map_or(glam::Vec3::from_array(saved.position), |m| {
        saved.party_battle.actor(m).position
    });
    let (pet_zone, pet_population) = (saved.zone, saved.area_identity);
    let pet = saved.pets.hostile_mut();
    assert!(pet
        .admit(
            Admission::called(
                Owner::Hostile(owner),
                4,
                owner_level,
                pet_zone,
                pet_population
            )
            .unwrap()
        )
        .unwrap());
    assert!(pet.place(
        pet_zone,
        pet_population,
        position + glam::Vec3::new(1.2, 0., 0.),
        0.
    ));
    assert_eq!(pet.grant_tp(1000), 1000);
    assert!(pet.set_target(Some(target)));
    assert!(pet.set_order(world_core::pets::Order::Attack));
    assert!(pet.begin_action(1, target, 15, 240, 10, 500));
    saved.validate().unwrap();
    saved
}
fn impacts(host: &Authority, recipient: Recipient) -> usize {
    host.state()
        .battle
        .entries()
        .iter()
        .filter(|entry| {
            matches!(entry.kind,
                Kind::PetHit{pet,outgoing:true,..} if pet==recipient
            )
        })
        .count()
}
#[test]
fn paid_hostile_pet_disk_continue_preserves_resources_and_resolves_once() {
    let source = paid_hostile();
    let mut uninterrupted = save::tests::field_magic_authority(source.clone());
    for _ in 0..3 {
        uninterrupted.advance(1. / 60.).unwrap();
    }
    let paid = capture(&uninterrupted, source.clone());
    let actor = paid.pets.hostile();
    let recipient = actor.recipient().unwrap();
    assert_eq!(actor.mp(), source.pets.hostile().caps().mp - 10);
    assert_eq!(actor.tp(), 500);
    assert!(actor
        .pending()
        .is_some_and(|p| p.remaining > 0 && p.remaining < 15));
    assert_eq!(impacts(&uninterrupted, recipient), 0);
    let root = temporary("continue");
    let store = SaveStore::new(&root, paid.zone);
    store.write(paid.clone()).unwrap();
    assert_eq!(
        &fs::read(&store.path).unwrap()[8..12],
        &124u32.to_le_bytes()
    );
    assert_eq!(store.read().unwrap(), paid.clone());
    let mut continued = save::tests::field_magic_authority(store.read().unwrap());
    assert_eq!(continued.state().pets, paid.pets);
    for _ in 0..40 {
        uninterrupted.advance(1. / 60.).unwrap();
        continued.advance(1. / 60.).unwrap();
    }
    assert_eq!(
        capture(&continued, source.clone()),
        capture(&uninterrupted, source.clone())
    );
    assert_eq!(impacts(&continued, recipient), 1);
    assert_eq!(continued.state().pets.hostile().mp(), actor.mp());
    let earned = continued
        .state()
        .battle
        .entries()
        .iter()
        .filter(|entry| {
            matches!(entry.kind,
                Kind::PetHit{pet,outgoing:true,amount:1..,..} if pet==recipient
            )
        })
        .count() as u16
        * 60;
    assert_eq!(continued.state().pets.hostile().tp(), actor.tp() + earned);
    assert!(continued.state().pets.hostile().pending().is_none());
    let resolved = capture(&continued, source.clone());
    store.write(resolved.clone()).unwrap();
    let mut second = save::tests::field_magic_authority(store.read().unwrap());
    for _ in 0..40 {
        second.advance(1. / 60.).unwrap();
    }
    assert_eq!(impacts(&second, recipient), 0);
    assert_eq!(second.state().pets.hostile().mp(), actor.mp());
    assert_eq!(
        second.state().pets.hostile().tp(),
        resolved.pets.hostile().tp()
    );
    fs::remove_dir_all(root).unwrap();
}
fn private_player() -> (Authority, Snapshot, Snapshot) {
    let mut old = save::tests::support_sample();
    let context = ChangeContext {
        alive: true,
        at_job_change_location: true,
        ..Default::default()
    };
    let rules = world_core::job_content::rules_for(old.career).unwrap();
    if !old.career.encounters_enabled() {
        assert!(old.career.adopt_encounters(context).unwrap());
    }
    if !old.career.support().ready() {
        if !old.career.support().used() {
            assert!(old.career.accept_elder_memories().unwrap());
        }
        while let Some(item) = old.career.support().requested() {
            assert!(old.inventory.add(item, 1));
            assert_eq!(
                {
                    let portable_data = old.data_mut();
                    portable_data
                        .career
                        .trade_elder_memories(&mut portable_data.inventory)
                },
                Some(item)
            );
        }
        if old.career.support().pending_zone() {
            assert!(old.career.observe_support_zone());
        }
    }
    assert!(old.career.support().ready());
    // Retained generic-avatar support fixture: enabling the new Summoner pack
    // must not invent its contracts or reinterpret these historical PET receipts.
    assert!(old
        .career
        .change_main(Job::Summoner, context, rules)
        .unwrap());
    old.career
        .award(
            world_core::campaign::progression()
                .unwrap()
                .threshold(2)
                .unwrap(),
            rules,
        )
        .unwrap();
    assert!(old
        .career
        .change_main(Job::Warrior, context, rules)
        .unwrap());
    old.career
        .award(
            world_core::campaign::progression()
                .unwrap()
                .threshold(25)
                .unwrap(),
            rules,
        )
        .unwrap();
    assert!(old.career.encounters_enabled());
    assert_eq!(old.stars, Default::default());
    let mut support = old.career.encode_support_extension();
    support[16] = Job::Summoner as u8;
    old.career.restore_support_extension(&support).unwrap();
    assert_eq!(old.career.support().selected(), Some(Job::Summoner));
    for slot in world_core::loadout::Slot::ALL {
        if old.inventory.equipped(slot).is_some() {
            assert!({
                let portable_data = old.data_mut();
                portable_data
                    .inventory
                    .equip_slot(slot, None, portable_data.career)
            });
        }
    }
    {
        let portable_data = old.data_mut();
        portable_data.paladin.reconcile(
            portable_data.career,
            true,
            portable_data.paladin_rewards.merits(),
        )
    };
    {
        let portable_data = old.data_mut();
        portable_data
            .support_abilities
            .reconcile(portable_data.career, true)
    };
    {
        let portable_data = old.data_mut();
        portable_data
            .party_battle
            .reconcile_level(portable_data.career)
    };
    let caps = world_core::resources::caps(old.career);
    old.health.hp = caps.hp;
    old.magic.mana = caps.mp;
    // Encounters become valid only after the canonical source area supplies
    // its identity and population; validate the complete captured snapshot.
    old.zone = 42;
    let mut host = save::tests::field_magic_authority(old.clone());
    old = capture(&host, old.clone());
    old.validate().unwrap();
    let mut paid = old.clone();
    let target = world_core::field_magic::ACTORS[0];
    paid.practice = Some(
        world_core::practice::Round::for_career(
            world_core::practice::Opponent::Area(target),
            paid.health.hp,
            paid.career,
        )
        .unwrap(),
    );
    paid.area_motion = world_core::area_motion::Motion::from_population(
        host.state().area.as_ref().unwrap(),
        &paid.area_combat,
        paid.practice,
    );
    let (pet_zone, pet_population) = (paid.zone, paid.area_identity);
    let pet = paid.pets.player_mut();
    assert!(pet
        .admit(Admission::called(Owner::Player, 4, 1, pet_zone, pet_population).unwrap())
        .unwrap());
    assert!(pet.place(pet_zone, pet_population, glam::Vec3::new(1., 0., 0.), 0.));
    assert_eq!(pet.grant_tp(1000), 1000);
    assert!(pet.pay_clock(3, 900));
    assert!(pet.begin_action(1, Target::Enemy(target), 30, 240, 10, 500));
    paid.validate().unwrap();
    assert!(world_core::job_access::enabled(Job::Summoner));
    assert!(world_core::job_access::enabled(Job::Bard));
    host.restore(crate::checkpoint(&(paid.clone()))).unwrap();
    (host, old.clone(), paid.clone())
}
fn destination(mut saved: Snapshot) -> Snapshot {
    use world_core::area::{Actor, Binding, Definition, Role};
    let landscape = world_core::landscapes::VERIFIED
        .iter()
        .find(|row| row.area == 100)
        .unwrap();
    let area = Definition::new_with_spawn(
        Binding {
            scene: landscape.scene,
            area_ordinal: 100,
            entity_slot: 6820,
            entity_source: 91,
            area_source: 92,
        },
        vec![Actor {
            id: 0x01064007,
            source_row: 7,
            name: "Destination fixture".into(),
            role: Role::Hostile,
            home: glam::Vec3::new(8., 0., 0.),
            radius: 0.3,
            height: 1.8,
        }],
        glam::Vec3::ZERO,
    )
    .unwrap();
    saved.zone = landscape.scene;
    saved.position = [0.; 3];
    saved.area_identity = area.identity();
    saved.area_combat = world_core::area_combat::Population::new(&area);
    saved.area_motion =
        world_core::area_motion::Motion::from_population(&area, &saved.area_combat, None);
    saved.steal_claims = if saved.steal.enabled() {
        world_core::steal::Claims::new(&area)
    } else {
        Default::default()
    };
    saved.practice = None;
    saved.pets = Default::default();
    saved.party_battle.arrive();
    saved.field_magic.arrive();
    saved.validate().unwrap();
    saved
}
#[test]
fn journal108_travel_cancels_pending_once_and_keeps_paid_player_pools_and_clocks() {
    let (mut host, old, source) = private_player();
    // The fight ends at the home range, which this small floor holds.
    host.set_chase_range(0.);
    let profile = Profile::new("Petfoundation".into()).unwrap();
    let first = Journal::new(&profile, old.clone()).unwrap();
    let next = first.checkpoint(source.clone()).unwrap();
    let root = temporary("journal108");
    let store = Store::new(&root, &profile).unwrap();
    store.commit(None, &first).unwrap();
    let previous = fs::read(store.path()).unwrap();
    store.commit(Some(first.revision()), &next).unwrap();
    assert_eq!(
        &fs::read(store.path()).unwrap()[8..12],
        &108u32.to_le_bytes()
    );
    let backup = store.path().with_extension(format!(
        "journeys.before-migration-r1-{:016x}.bak",
        save::fingerprint(&previous)
    ));
    assert_eq!(fs::read(backup).unwrap(), previous);
    assert!(
        next.arrive(source.clone(), destination(old.clone()))
            .is_err(),
        "real active combat cannot travel"
    );
    let _ = host
        .receive(
            &world_core::authority::Request {
                sequence: host.next_sequence(),
                command: world_core::authority::Command::Disengage,
            }
            .encode()
            .unwrap(),
        )
        .unwrap();
    assert!(host.state().auto_attack.is_none());
    assert!(host.state().practice.unwrap().player_swing.is_none());
    assert!(host
        .receive(
            &world_core::authority::Request {
                sequence: host.next_sequence(),
                command: world_core::authority::Command::Input {
                    movement: glam::Vec2::new(0., -1.),
                    yaw: 0.,
                },
            }
            .encode()
            .unwrap()
        )
        .unwrap());
    let mut elapsed = 0;
    for _ in 0..600 {
        host.advance(1. / 60.).unwrap();
        elapsed += 1;
        if host.state().practice.is_some_and(|round| !round.active()) {
            break;
        }
    }
    host.expire_movement();
    assert_eq!(
        host.state().practice.unwrap().outcome,
        world_core::practice::Outcome::Stopped,
        "ordinary movement must actually leash the encounter before travel"
    );
    let live = host.checkpoint();
    let prepared = host.pet_departure_checkpoint().unwrap();
    assert_eq!(
        host.checkpoint(),
        live.clone(),
        "departure preparation never mutates the live source"
    );
    assert!(prepared.pets.player().pending().is_none());
    assert_eq!(prepared.pets.player().mp(), source.pets.player().mp());
    let positive = host
        .state()
        .battle
        .entries()
        .iter()
        .filter(|entry| {
            matches!(
                entry.kind, Kind::PetHit { pet, outgoing: true, amount: 1.., .. }
                    if pet == source.pets.player().recipient().unwrap()
            )
        })
        .count() as u16;
    assert_eq!(
        prepared.pets.player().tp(),
        source.pets.player().tp() + positive * 60
    );
    assert_eq!(
        prepared.pets.player().recast(3),
        900u32.saturating_sub(elapsed)
    );
    let departure =
        crate::snapshot_checkpoint(&(prepared), source.zone, crate::saved_camera(&(source)));
    departure.validate().unwrap();
    let stopped = next.checkpoint(departure.clone()).unwrap();
    store.commit(Some(next.revision()), &stopped).unwrap();
    let arrived = stopped.arrive(departure.clone(), destination(old)).unwrap();
    let pet = arrived.pets.player();
    assert!(pet.alive());
    assert!(!pet.placed());
    assert_eq!(pet.generation(), source.pets.player().generation());
    assert_eq!(pet.mp(), 40);
    assert_eq!(pet.tp(), prepared.pets.player().tp());
    assert_eq!(pet.recast(3), prepared.pets.player().recast(3));
    assert!(pet.pending().is_none());
    let traveled = stopped.travel(departure.clone(), arrived.clone()).unwrap();
    store.commit(Some(stopped.revision()), &traveled).unwrap();
    assert_eq!(store.load().unwrap().unwrap(), traveled);
    let revisit = traveled.arrive(arrived.clone(), source.clone()).unwrap();
    assert_eq!(revisit.pets, arrived.pets);
    let before = fs::read(store.path()).unwrap();
    let mut unsafe_source = arrived.clone();
    unsafe_source.health.hp = 0;
    assert!(traveled.arrive(unsafe_source.clone(), source).is_err());
    assert_eq!(fs::read(store.path()).unwrap(), before);
    assert!(world_core::job_access::enabled(Job::Bard));
    fs::remove_dir_all(root).unwrap();
}
#[test]
fn pet_restore_rejects_unbound_hostile_owner_atomically() {
    let (source, _) = save::tests::ranged_projectile_samples();
    let mut host = save::tests::field_magic_authority(source.clone());
    let before = host.checkpoint();
    let mut invalid = before.clone();
    let pet = invalid.pets.hostile_mut();
    assert!(pet
        .admit(
            Admission::called(
                Owner::Hostile(world_core::field_magic::ACTORS[1]),
                4,
                1,
                source.zone,
                source.area_identity
            )
            .unwrap()
        )
        .unwrap());
    assert!(pet.place(
        source.zone,
        source.area_identity,
        glam::Vec3::new(1., 0., 0.),
        0.
    ));
    assert!(host.restore(invalid.clone()).is_err());
    assert_eq!(host.checkpoint(), before.clone());
}
