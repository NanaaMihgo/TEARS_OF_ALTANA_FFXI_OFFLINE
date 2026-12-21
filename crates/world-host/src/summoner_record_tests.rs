//! Independent127/111 append, actual paid spirit acquisition/cast, Continue and
//! travel transactions. Private earned-career fixtures are not human acceptance.
use crate::{
    identity::Profile,
    journal::{Journal, Store},
    save::{
        self, SaveStore, Snapshot, DRAGOON_SIZE, SUMMONER_REWARDS_SIZE, SUMMONER_SIZE,
        SUMMONER_STATE_SIZE,
    },
};
use std::{
    fs,
    sync::atomic::{AtomicU64, Ordering},
};
use world_core::{
    artifact_chains::Piece,
    authority::{Authority, Command, Request},
    inventory::Item,
    jobs::{ChangeContext, Job},
    loadout::Slot,
    summoner::Summon,
};
static NEXT: AtomicU64 = AtomicU64::new(0);
fn temporary(label: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!(
        "ffxi-smn-{label}-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ))
}
fn send(h: &mut Authority, command: Command) -> bool {
    h.receive(
        &Request {
            sequence: h.next_sequence(),
            command,
        }
        .encode()
        .unwrap(),
    )
    .unwrap()
}
fn vendor(s: Snapshot) -> Authority {
    crate::beastmaster_record_tests::source_authority(s.clone(), false)
}
fn capture(h: &Authority, s: Snapshot) -> Snapshot {
    crate::snapshot_checkpoint(&(h.checkpoint()), s.zone, crate::saved_camera(&(s.clone())))
}
fn step(h: &mut Authority, ticks: usize) {
    for _ in 0..ticks {
        h.advance(1. / 60.).unwrap();
    }
}
fn rehash(b: &mut [u8]) {
    let end = b.len() - 8;
    let hash = save::fingerprint(&b[..end]);
    b[end..].copy_from_slice(&hash.to_le_bytes());
}
fn old126() -> Snapshot {
    let mut s = crate::beastmaster_record_tests::legacy_vendor();
    assert!(s.beastmaster_rewards.claim(Piece::Weapon));
    assert!(s.dragoon_rewards.claim(Piece::Weapon));
    s.validate().unwrap();
    assert_eq!(&s.encode()[8..12], &126u32.to_le_bytes());
    s
}
fn summoner_start(mut s: Snapshot) -> Snapshot {
    for slot in Slot::ALL {
        if s.inventory.equipped(slot).is_some() {
            assert!({
                let portable_data = s.data_mut();
                portable_data
                    .inventory
                    .equip_slot(slot, None, portable_data.career)
            });
        }
    }
    let context = ChangeContext {
        alive: true,
        at_job_change_location: true,
        ..Default::default()
    };
    let rules = world_core::job_content::rules_for(s.career).unwrap();
    assert!(s.career.change_main(Job::Summoner, context, rules).unwrap());
    s.career
        .award(
            world_core::campaign::progression()
                .unwrap()
                .threshold(60)
                .unwrap(),
            rules,
        )
        .unwrap();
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
        portable_data
            .party_battle
            .reconcile_level(portable_data.career)
    };
    s.health.hp = world_core::resources::caps(s.career).hp;
    s.magic.mana = world_core::resources::caps(s.career).mp;
    s.validate().unwrap();
    s
}
fn paid_spirit_pending() -> (Snapshot, Snapshot) {
    let old = old126();
    let start = summoner_start(old.clone());
    let mut h = vendor(start.clone());
    let gil = h.state().wallet.gil();
    let price = world_core::summoner_gear::supply(Item::FireSpiritPact)
        .unwrap()
        .price;
    assert_eq!(
        h.state().summoner_supply_blocker(Item::FireSpiritPact),
        None
    );
    assert!(send(&mut h, Command::BuySpiritPact(Item::FireSpiritPact)));
    assert_eq!(h.state().wallet.gil(), gil - price);
    assert_eq!(h.state().inventory.count(Item::FireSpiritPact), 1);
    assert!(!h.state().summoner_rewards.has_summon(Summon::FireSpirit));
    assert!(send(&mut h, Command::LearnSpiritPact(Item::FireSpiritPact)));
    assert_eq!(h.state().inventory.count(Item::FireSpiritPact), 0);
    assert!(h.state().summoner_rewards.has_summon(Summon::FireSpirit));
    let learned = h.checkpoint();
    assert!(!send(
        &mut h,
        Command::LearnSpiritPact(Item::FireSpiritPact)
    ));
    assert!(!send(&mut h, Command::BuySpiritPact(Item::FireSpiritPact)));
    assert_eq!(h.checkpoint(), learned.clone());
    let mp = h.state().magic.mana;
    assert_eq!(h.state().summoner_summon_blocker(Summon::FireSpirit), None);
    assert!(send(&mut h, Command::SummonAvatar(Summon::FireSpirit)));
    assert_eq!(h.state().magic.mana, mp - Summon::FireSpirit.mp());
    let payment = h.state().summoner.summon().unwrap();
    assert_eq!(payment.paid_mp, Summon::FireSpirit.mp());
    assert!(!h.state().pets.player().present());
    step(&mut h, 23);
    let paid = capture(&h, start.clone());
    assert!(paid.summoner.summon().unwrap().remaining > 0);
    assert_eq!(paid.wallet.gil(), gil - price);
    paid.validate().unwrap();
    (old.clone(), paid.clone())
}
#[test]
fn summoner_save127_appends_exact_complete126_prefix_defaults_without_grants_and_refuses_downgrade()
{
    let old = old126();
    let previous = old.encode();
    assert_eq!(previous.len(), DRAGOON_SIZE);
    let restored = Snapshot::decode(&previous).unwrap();
    assert_eq!(restored.clone(), old.clone());
    assert_eq!(restored.summoner, Default::default());
    assert_eq!(restored.summoner_rewards, Default::default());
    assert_eq!(restored.summoner_wards, Default::default());
    let mut current = old.clone();
    assert!(current.summoner_rewards.claim(Piece::Weapon));
    current.validate().unwrap();
    let bytes = current.encode();
    assert_eq!(&bytes[8..12], &127u32.to_le_bytes());
    assert_eq!(bytes.len(), SUMMONER_SIZE);
    assert_eq!(bytes.len() - previous.len(), 2496);
    assert_eq!(&bytes[..8], &previous[..8]);
    assert_eq!(
        &bytes[12..DRAGOON_SIZE - 8],
        &previous[12..DRAGOON_SIZE - 8]
    );
    assert_eq!(Snapshot::decode(&bytes).unwrap(), current.clone());
    assert_eq!(current.career, old.career);
    assert_eq!(current.health, old.health);
    assert_eq!(current.magic, old.magic);
    assert_eq!(current.inventory, old.inventory);
    assert_eq!(current.wallet, old.wallet);
    assert_eq!(current.pets, old.pets);
    assert!(std::panic::catch_unwind(|| current.encode_extended(126)).is_err());
    let mut downgraded = bytes.clone();
    downgraded[8..12].copy_from_slice(&126u32.to_le_bytes());
    rehash(&mut downgraded);
    assert!(Snapshot::decode(&downgraded).is_err());
    assert!(Snapshot::decode(&bytes[..bytes.len() - 1]).is_err());
}
#[test]
fn summoner_corrupt_new_records_with_recomputed_checksum_never_rewrite_disk() {
    let (_, paid) = paid_spirit_pending();
    let bytes = paid.encode();
    let root = temporary("corruption127");
    fs::create_dir_all(&root).unwrap();
    let store = SaveStore::new(&root, paid.zone);
    for at in [
        DRAGOON_SIZE - 8,
        DRAGOON_SIZE - 4,
        DRAGOON_SIZE + 8,
        SUMMONER_STATE_SIZE - 8,
        SUMMONER_STATE_SIZE - 4,
        SUMMONER_REWARDS_SIZE - 8,
        SUMMONER_SIZE - 9,
    ] {
        let mut bad = bytes.clone();
        bad[at] ^= 0x80;
        rehash(&mut bad);
        fs::write(&store.path, &bad).unwrap();
        assert!(store.read().is_err(), "corrupt SMN append byte{at}");
        assert_eq!(fs::read(&store.path).unwrap(), bad);
    }
    fs::remove_dir_all(root).unwrap();
}
#[test]
fn summoner_actual_paid_contract_and_pending_master_cast_disk_continue_spawn_once_without_refill() {
    let (_, paid) = paid_spirit_pending();
    let root = temporary("paid-cast127");
    let store = SaveStore::new(&root, paid.zone);
    store.write(paid.clone()).unwrap();
    assert_eq!(store.read().unwrap(), paid);
    let mut uninterrupted = vendor(paid.clone());
    let mut continued = vendor(store.read().unwrap());
    assert_eq!(continued.state().magic.mana, paid.magic.mana);
    assert_eq!(continued.state().wallet, paid.wallet);
    assert_eq!(continued.state().inventory.count(Item::FireSpiritPact), 0);
    assert_eq!(continued.state().summoner.summon(), paid.summoner.summon());
    let frames = usize::from(paid.summoner.summon().unwrap().remaining) + 2;
    step(&mut uninterrupted, frames);
    step(&mut continued, frames);
    let resolved = capture(&continued, paid.clone());
    assert_eq!(resolved.clone(), capture(&uninterrupted, paid.clone()));
    assert!(resolved.summoner.summon().is_none());
    assert!(resolved.pets.player().alive() && resolved.pets.player().placed());
    assert_eq!(
        resolved.pets.player().profile_reference().unwrap().id,
        Summon::FireSpirit.profile()
    );
    assert_eq!(
        resolved.pets.player().generation(),
        paid.pets.player().generation() + 1
    );
    assert_eq!(resolved.wallet, paid.wallet);
    assert_eq!(resolved.inventory.count(Item::FireSpiritPact), 0);
    store.write(resolved.clone()).unwrap();
    let mut second = vendor(store.read().unwrap());
    assert_eq!(second.state().magic.mana, resolved.magic.mana);
    assert_eq!(
        second.state().pets.player().mp(),
        resolved.pets.player().mp()
    );
    let generation = second.state().pets.player().generation();
    step(&mut second, 10);
    assert_eq!(second.state().pets.player().generation(), generation);
    assert!(second.state().summoner.summon().is_none());
    assert!(second.state().battle.entries().iter().all(|e| !matches!(
        e.kind,
        world_core::battle::Kind::SummonCast { complete: true, .. }
    )));
    fs::remove_dir_all(root).unwrap();
}
#[test]
fn summoner_actual_movement_interrupt_disk_continue_returns_mp_and_keeps_cast_recast() {
    let (_, paid) = paid_spirit_pending();
    let mut original = vendor(paid.clone());
    let mut interrupted = vendor(paid.clone());
    assert!(send(
        &mut interrupted,
        Command::Input {
            movement: glam::Vec2::X,
            yaw: 0.
        }
    ));
    step(&mut original, 1);
    step(&mut interrupted, 1);
    interrupted.expire_movement();
    assert!(interrupted.state().summoner.summon().is_none());
    assert!(!interrupted.state().pets.player().present());
    assert_eq!(
        interrupted.state().magic.mana,
        original.state().magic.mana + Summon::FireSpirit.mp(),
        "the interrupted cast returns exactly what it paid"
    );
    assert_eq!(
        interrupted
            .state()
            .summoner
            .summon_recast(Summon::FireSpirit),
        original.state().summoner.summon_recast(Summon::FireSpirit)
    );
    let cancelled = capture(&interrupted, paid);
    let root = temporary("cancelled127");
    let store = SaveStore::new(&root, cancelled.zone);
    store.write(cancelled.clone()).unwrap();
    let mut continued = vendor(store.read().unwrap());
    assert!(continued.state().summoner.summon().is_none());
    assert_eq!(continued.state().magic.mana, cancelled.magic.mana);
    assert_eq!(
        continued.state().summoner.perp_phase(),
        cancelled.summoner.perp_phase()
    );
    let before = continued.checkpoint();
    assert!(!send(
        &mut continued,
        Command::SummonAvatar(Summon::FireSpirit)
    ));
    assert_eq!(continued.checkpoint(), before.clone());
    step(&mut continued, 100);
    assert!(!continued.state().pets.player().present());
    assert!(continued.state().summoner.summon().is_none());
    fs::remove_dir_all(root).unwrap();
}
fn destination(mut saved: Snapshot) -> Snapshot {
    use world_core::area::{Actor, Binding, Definition, Role};
    let landscape = world_core::landscapes::VERIFIED
        .iter()
        .find(|r| r.area == 100)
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
fn summoner_journal111_prepared_travel_destination_failure_stale_cas_and_original_backup_are_atomic(
) {
    let (old, pending) = paid_spirit_pending();
    let mut h = vendor(pending.clone());
    let frames = usize::from(pending.summoner.summon().unwrap().remaining) + 2;
    step(&mut h, frames);
    assert!(h.state().pets.player().alive());
    for _ in 0..180 {
        if h.state().summoner.perp_phase() == 1 {
            break;
        }
        step(&mut h, 1);
    }
    assert_eq!(h.state().summoner.perp_phase(), 1);
    let paid = capture(&h, pending);
    let profile = Profile::new("Summoner".into()).unwrap();
    let first = Journal::new(&profile, old.clone()).unwrap();
    let next = first.checkpoint(paid.clone()).unwrap();
    let root = temporary("journal111");
    let store = Store::new(&root, &profile).unwrap();
    store.commit(None, &first).unwrap();
    let previous = fs::read(store.path()).unwrap();
    store.commit(Some(first.revision()), &next).unwrap();
    assert_eq!(
        &fs::read(store.path()).unwrap()[8..12],
        &111u32.to_le_bytes()
    );
    let backup = store.path().with_extension(format!(
        "journeys.before-migration-r1-{:016x}.bak",
        save::fingerprint(&previous)
    ));
    assert_eq!(fs::read(&backup).unwrap(), previous);
    let live = h.checkpoint();
    let prepared = h.pet_departure_checkpoint().unwrap();
    assert_eq!(h.checkpoint(), live.clone());
    let departure =
        crate::snapshot_checkpoint(&(prepared), paid.zone, crate::saved_camera(&(paid.clone())));
    assert_eq!(departure.summoner.perp_phase(), 1);
    assert_eq!(departure.magic.mana, paid.magic.mana);
    let target = destination(old);
    let disk = fs::read(store.path()).unwrap();
    let mut invalid = target.clone();
    invalid.position[0] = f32::NAN;
    assert!(next.arrive(departure.clone(), invalid.clone()).is_err());
    assert_eq!(fs::read(store.path()).unwrap(), disk);
    assert_eq!(h.checkpoint(), live.clone());
    let arrived = next.arrive(departure.clone(), target.clone()).unwrap();
    assert_eq!(arrived.summoner.perp_phase(), 1);
    assert_eq!(arrived.magic.mana, paid.magic.mana);
    assert_eq!(arrived.wallet, paid.wallet);
    assert_eq!(
        arrived.pets.player().generation(),
        paid.pets.player().generation()
    );
    assert_eq!(arrived.pets.player().mp(), paid.pets.player().mp());
    assert!(!arrived.pets.player().placed());
    let transaction = next.travel(departure.clone(), arrived).unwrap();
    let competing = next.checkpoint(departure.clone()).unwrap();
    store.commit(Some(next.revision()), &competing).unwrap();
    let disk = fs::read(store.path()).unwrap();
    assert!(store.commit(Some(next.revision()), &transaction).is_err());
    assert_eq!(fs::read(store.path()).unwrap(), disk);
    assert_eq!(h.checkpoint(), live.clone());
    assert_eq!(fs::read(&backup).unwrap(), previous);
    let current = store.load().unwrap().unwrap();
    let arrived = current.arrive(departure.clone(), target.clone()).unwrap();
    let transaction = current.travel(departure.clone(), arrived).unwrap();
    store
        .commit(Some(current.revision()), &transaction)
        .unwrap();
    let committed = store.load().unwrap().unwrap();
    assert_eq!(committed.active().magic.mana, paid.magic.mana);
    assert_eq!(committed.active().summoner.perp_phase(), 1);
    assert_eq!(committed.active().wallet, paid.wallet);
    fs::remove_dir_all(root).unwrap();
}
