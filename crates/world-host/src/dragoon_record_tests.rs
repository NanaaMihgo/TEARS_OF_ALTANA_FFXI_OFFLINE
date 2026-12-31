//! Independent126/110 append, actual paid wyvern actions, Continue and travel.
use crate::{
    identity::Profile,
    journal::{Journal, Store},
    save::{self, SaveStore, Snapshot, BEASTMASTER_SIZE, DRAGOON_SIZE},
};
use std::{
    fs,
    sync::atomic::{AtomicU64, Ordering},
};
use world_core::{
    artifact_chains::Piece,
    authority::{Authority, Command, Request},
    dragoon::Ability,
    jobs::{ChangeContext, Job},
    loadout::Slot,
};
static NEXT: AtomicU64 = AtomicU64::new(0);
fn temporary(label: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!(
        "ffxi-drg-{label}-{}-{}",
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
fn vendor(saved: Snapshot) -> Authority {
    crate::beastmaster_record_tests::source_authority(saved.clone(), false)
}
fn capture(h: &Authority, prior: Snapshot) -> Snapshot {
    crate::snapshot_checkpoint(
        &(h.checkpoint()),
        world_core::campaign::SOUTHERN_SAN_DORIA,
        crate::saved_camera(&(prior.clone())),
    )
}
fn old125() -> Snapshot {
    let mut s = crate::beastmaster_record_tests::legacy_vendor();
    assert!(s.beastmaster_rewards.claim(Piece::Weapon));
    s.validate().unwrap();
    assert_eq!(&s.encode()[8..12], &125u32.to_le_bytes());
    s
}
fn dragoon_start(mut s: Snapshot) -> Snapshot {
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
    assert!(s.career.change_main(Job::Dragoon, context, rules).unwrap());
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
fn paid_link() -> (Snapshot, Snapshot) {
    let old = old125();
    let s = dragoon_start(old.clone());
    let mut h = vendor(s.clone());
    let hp = h.state().health.hp;
    assert_eq!(h.state().dragoon_ability_blocker(Ability::CallWyvern), None);
    assert!(send(
        &mut h,
        Command::UseDragoonAbility(Ability::CallWyvern)
    ));
    for _ in 0..2 {
        h.advance(1. / 60.).unwrap();
    }
    assert!(h.state().pets.player().alive());
    assert!(h.state().pets.player().placed());
    let mut cp = h.checkpoint();
    assert!(cp.pets.player_mut().receive_damage(100) > 0);
    h.restore(cp.clone()).unwrap();
    assert_eq!(h.state().dragoon_ability_blocker(Ability::SpiritLink), None);
    let injured = h.state().pets.player().hp();
    assert!(send(
        &mut h,
        Command::UseDragoonAbility(Ability::SpiritLink)
    ));
    assert!(h.state().health.hp < hp);
    assert!(h.state().pets.player().hp() > injured);
    assert!(h.state().dragoon.recast(Ability::CallWyvern) > 0);
    assert!(h.state().dragoon.recast(Ability::SpiritLink) > 0);
    let paid = capture(&h, s.clone());
    paid.validate().unwrap();
    (old.clone(), paid.clone())
}
#[test]
fn dragoon_save126_appends_complete125_prefix_defaults_and_rejects_corruption() {
    let old = old125();
    let previous = old.encode();
    assert_eq!(previous.len(), BEASTMASTER_SIZE);
    let restored = Snapshot::decode(&previous).unwrap();
    assert_eq!(restored.clone(), old.clone());
    assert_eq!(restored.dragoon, Default::default());
    assert_eq!(restored.dragoon_rewards, Default::default());
    let mut current = old.clone();
    assert!(current.dragoon_rewards.claim(Piece::Weapon));
    current.validate().unwrap();
    let bytes = current.encode();
    assert_eq!(&bytes[8..12], &126u32.to_le_bytes());
    assert_eq!(bytes.len(), DRAGOON_SIZE);
    assert_eq!(
        bytes.len() - previous.len(),
        world_core::dragoon::RECORD_SIZE + world_core::dragoon_rewards::RECORD_SIZE
    );
    assert_eq!(&bytes[..8], &previous[..8]);
    assert_eq!(
        &bytes[12..BEASTMASTER_SIZE - 8],
        &previous[12..BEASTMASTER_SIZE - 8]
    );
    assert_eq!(Snapshot::decode(&bytes).unwrap(), current.clone());
    let mut broken = bytes.clone();
    let at = broken.windows(4).position(|b| b == b"DGW1").unwrap();
    broken[at + 4] ^= 0x80;
    let end = broken.len() - 8;
    let hash = save::fingerprint(&broken[..end]);
    broken[end..].copy_from_slice(&hash.to_le_bytes());
    assert!(Snapshot::decode(&broken).is_err());
    assert!(Snapshot::decode(&bytes[..bytes.len() - 1]).is_err());
}
#[test]
fn dragoon_paid_link_disk_continue_preserves_master_hp_pet_generation_and_both_clocks() {
    let (old, paid) = paid_link();
    let root = temporary("continue");
    let store = SaveStore::new(&root, paid.zone);
    store.write(paid.clone()).unwrap();
    assert_eq!(store.read().unwrap(), paid);
    let mut uninterrupted = vendor(paid.clone());
    let mut continued = vendor(store.read().unwrap());
    for _ in 0..60 {
        uninterrupted.advance(1. / 60.).unwrap();
        continued.advance(1. / 60.).unwrap();
    }
    assert_eq!(
        capture(&continued, old.clone()),
        capture(&uninterrupted, old)
    );
    assert_eq!(
        continued.state().pets.player().generation(),
        paid.pets.player().generation()
    );
    assert_eq!(continued.state().health.hp, paid.health.hp);
    assert_eq!(
        continued.state().dragoon.recast(Ability::SpiritLink),
        // The record starts at three minutes; the clock at one and a half.
        paid.dragoon.recast(Ability::SpiritLink) - 90 * 60 - 60
    );
    let before = continued.checkpoint();
    assert!(!send(
        &mut continued,
        Command::UseDragoonAbility(Ability::SpiritLink)
    ));
    assert_eq!(continued.checkpoint(), before.clone());
    fs::remove_dir_all(root).unwrap();
}
#[test]
fn dragoon_journal110_paid_link_travel_backup_destination_failure_and_stale_cas_never_refund() {
    let (old, paid) = paid_link();
    let profile = Profile::new("Dragoon".into()).unwrap();
    let first = Journal::new(&profile, old.clone()).unwrap();
    let next = first.checkpoint(paid.clone()).unwrap();
    let root = temporary("journal");
    let store = Store::new(&root, &profile).unwrap();
    store.commit(None, &first).unwrap();
    let previous = fs::read(store.path()).unwrap();
    store.commit(Some(first.revision()), &next).unwrap();
    assert_eq!(
        &fs::read(store.path()).unwrap()[8..12],
        &110u32.to_le_bytes()
    );
    let backup = store.path().with_extension(format!(
        "journeys.before-migration-r1-{:016x}.bak",
        save::fingerprint(&previous)
    ));
    assert_eq!(fs::read(backup).unwrap(), previous);
    let h = vendor(paid.clone());
    let live = h.checkpoint();
    let prepared = h.pet_departure_checkpoint().unwrap();
    assert_eq!(h.checkpoint(), live.clone());
    let departure =
        crate::snapshot_checkpoint(&(prepared), paid.zone, crate::saved_camera(&(paid)));
    assert_eq!(
        prepared.pets.player().generation(),
        departure.pets.player().generation()
    );
    let destination = destination(old);
    let disk = fs::read(store.path()).unwrap();
    let mut invalid = destination.clone();
    invalid.position[0] = f32::NAN;
    assert!(next.arrive(departure.clone(), invalid.clone()).is_err());
    assert_eq!(fs::read(store.path()).unwrap(), disk);
    assert_eq!(h.checkpoint(), live.clone());
    let arrived = next.arrive(departure.clone(), destination.clone()).unwrap();
    assert!(!arrived.pets.player().placed());
    assert_eq!(arrived.health.hp, paid.health.hp);
    assert_eq!(arrived.pets.player().hp(), paid.pets.player().hp());
    assert_eq!(
        arrived.dragoon.recast(Ability::SpiritLink),
        paid.dragoon.recast(Ability::SpiritLink)
    );
    assert_eq!(
        arrived.dragoon.recast(Ability::CallWyvern),
        paid.dragoon.recast(Ability::CallWyvern)
    );
    let transaction = next.travel(departure.clone(), arrived).unwrap();
    let competing = next.checkpoint(departure.clone()).unwrap();
    store.commit(Some(next.revision()), &competing).unwrap();
    let disk = fs::read(store.path()).unwrap();
    assert!(store.commit(Some(next.revision()), &transaction).is_err());
    assert_eq!(fs::read(store.path()).unwrap(), disk);
    assert_eq!(h.checkpoint(), live.clone());
    let current = store.load().unwrap().unwrap();
    let arrived = current
        .arrive(departure.clone(), destination.clone())
        .unwrap();
    let transaction = current.travel(departure.clone(), arrived).unwrap();
    store
        .commit(Some(current.revision()), &transaction)
        .unwrap();
    let committed = store.load().unwrap().unwrap();
    assert_eq!(committed.active().health.hp, paid.health.hp);
    assert_eq!(
        committed.active().pets.player().generation(),
        paid.pets.player().generation()
    );
    fs::remove_dir_all(root).unwrap();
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
fn dragoon_real_paid_cure_queues_captured_healing_breath_and_disk_continue_impacts_once() {
    use world_core::{
        battle::Kind,
        dragoon::{self, BreathKind},
        pets::{Recipient, Target},
        spellbook::{Scroll, Spell},
    };
    let mut s = dragoon_start(old125());
    let context = ChangeContext {
        alive: true,
        at_job_change_location: true,
        ..Default::default()
    };
    if !s.career.support().ready() {
        if !s.career.support().used() {
            assert!(s.career.accept_elder_memories().unwrap());
        }
        while let Some(item) = s.career.support().requested() {
            if s.inventory.count(item) == 0 {
                assert!(s.inventory.add(item, 1));
            }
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
        if s.career.support().pending_zone() {
            assert!(s.career.observe_support_zone());
        }
    }
    assert!(s.career.support().ready());
    let rules = world_core::job_content::rules_for(s.career).unwrap();
    assert!(s
        .career
        .change_main(Job::WhiteMage, context, rules)
        .unwrap());
    s.career
        .award(
            world_core::campaign::progression()
                .unwrap()
                .threshold(37)
                .unwrap(),
            rules,
        )
        .unwrap();
    // Scroll study uses the earned main caster job. The selected support job
    // later permits use; it does not permit learning a WHM scroll as Dragoon.
    {
        let portable_data = s.data_mut();
        portable_data
            .support_abilities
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
    let mut h = vendor(s.clone());
    if !h.state().real_magic.knows(h.state().career, Spell::Cure) {
        let mut cp = h.checkpoint();
        if cp.inventory.count(Scroll::Cure.item()) == 0 {
            assert!(cp.inventory.add(Scroll::Cure.item(), 1));
        }
        h.restore(cp.clone()).unwrap();
        assert_eq!(h.state().real_scroll_learning_blocker(Scroll::Cure), None);
        assert!(send(&mut h, Command::LearnRealScroll(Scroll::Cure)));
    }
    s = capture(&h, s.clone());
    assert!(s.career.change_main(Job::Dragoon, context, rules).unwrap());
    assert!(s
        .career
        .select_support(Some(Job::WhiteMage), context)
        .unwrap());
    assert_eq!(dragoon::mode(s.career), dragoon::Mode::Healing);
    {
        let portable_data = s.data_mut();
        portable_data
            .support_abilities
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
    s.health.hp = 1;
    s.magic.mana = world_core::resources::caps(s.career).mp;
    assert!(s.magic.mana >= Spell::Cure.definition().mp);
    let mut h = vendor(s.clone());
    assert!(h.state().real_magic.knows(h.state().career, Spell::Cure));
    assert!(send(
        &mut h,
        Command::UseDragoonAbility(Ability::CallWyvern)
    ));
    for _ in 0..2 {
        h.advance(1. / 60.).unwrap();
    }
    assert_eq!(h.state().health.hp, 1);
    let generation = h.state().pets.player().generation();
    let mut cp = h.checkpoint();
    assert_eq!(cp.pets.player_mut().grant_tp(800), 800);
    h.restore(cp.clone()).unwrap();
    let mana = h.state().magic.mana;
    assert!(send(
        &mut h,
        Command::CastFriendly {
            spell: Spell::Cure,
            member: None
        }
    ));
    assert_eq!(h.state().magic.mana, mana - Spell::Cure.definition().mp);
    for _ in 0..u32::from(Spell::Cure.definition().casting_ticks) + 120 {
        h.advance(1. / 60.).unwrap();
        if h.state().dragoon.payment().is_some() {
            break;
        }
    }
    let payment = h
        .state()
        .dragoon
        .payment()
        .expect("actual completed paid Cure queues healing breath");
    assert_eq!(payment.kind, BreathKind::Healing);
    assert_eq!(payment.target, Target::Friendly(Recipient::Player));
    assert_eq!(payment.generation, generation);
    assert_eq!(payment.paid_tp, 800);
    assert_eq!(h.state().pets.player().tp(), 0);
    assert!(h.state().real_magic.cast().is_none());
    let paid = capture(&h, s.clone());
    paid.validate().unwrap();
    let root = temporary("breath");
    let store = SaveStore::new(&root, paid.zone);
    store.write(paid.clone()).unwrap();
    assert_eq!(store.read().unwrap(), paid.clone());
    let mut original = vendor(paid.clone());
    let mut continued = vendor(store.read().unwrap());
    let mut cancelled = vendor(paid.clone());
    assert_eq!(original.state().magic.mana, paid.magic.mana);
    assert_eq!(
        continued.state().magic.mana,
        paid.magic.mana,
        "decode does not grant MP"
    );
    assert_eq!(continued.state().dragoon.payment(), Some(payment));
    assert!(send(
        &mut cancelled,
        Command::PetOrder(world_core::pets::Command::Follow)
    ));
    assert!(cancelled.state().dragoon.payment().is_none());
    assert_eq!(
        cancelled.state().pets.player().tp(),
        0,
        "Heel does not refund paid breath TP"
    );
    assert_eq!(
        cancelled.state().magic.mana,
        paid.magic.mana,
        "Heel does not refund the completed Cure"
    );
    for _ in 0..180 {
        original.advance(1. / 60.).unwrap();
        continued.advance(1. / 60.).unwrap();
        cancelled.advance(1. / 60.).unwrap();
    }
    assert_eq!(
        capture(&original, paid.clone()),
        capture(&continued, paid.clone())
    );
    assert!(continued.state().health.hp > paid.health.hp);
    assert_eq!(
        continued.state().magic.mana,
        cancelled.state().magic.mana,
        "normal same-clock MP recovery is independent of breath resolution"
    );
    assert_eq!(
        continued.state().real_magic.remaining(Spell::Cure),
        cancelled.state().real_magic.remaining(Spell::Cure)
    );
    assert_eq!(continued.state().pets.player().tp(), 0);
    assert!(continued.state().dragoon.payment().is_none());
    let hits=continued.state().battle.entries().iter().filter(|e|matches!(e.kind,Kind::WyvernBreath{pet:Recipient::PlayerPet{generation:g},target:Target::Friendly(Recipient::Player),amount:1..,..} if g==generation)).count();
    assert_eq!(hits, 1);
    let resolved = capture(&continued, paid.clone());
    store.write(resolved.clone()).unwrap();
    let mut second = vendor(store.read().unwrap());
    assert_eq!(
        second.state().magic.mana,
        resolved.magic.mana,
        "second Continue grants no MP"
    );
    for _ in 0..180 {
        second.advance(1. / 60.).unwrap();
        cancelled.advance(1. / 60.).unwrap();
    }
    assert!(!second
        .state()
        .battle
        .entries()
        .iter()
        .any(|e| matches!(e.kind, Kind::WyvernBreath { .. })));
    assert_eq!(
        second.state().magic.mana,
        cancelled.state().magic.mana,
        "later Continue retains only the same actual passive MP-clock recovery"
    );
    assert_eq!(
        second.state().real_magic.remaining(Spell::Cure),
        cancelled.state().real_magic.remaining(Spell::Cure)
    );
    assert_eq!(cancelled.state().pets.player().tp(), 0);
    assert!(!cancelled
        .state()
        .battle
        .entries()
        .iter()
        .any(|entry| matches!(entry.kind, Kind::WyvernBreath { .. })));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn dragoon_real_spirit_surge_above_base_hp_disk_continue_and_travel_preserve_payment() {
    use world_core::{battle::Kind, pets::Recipient, tactical::MAX_TP};
    let old = old125();
    let s = dragoon_start(old.clone());
    let mut h = vendor(s.clone());
    let ordinary_cap = h.state().resource_caps().hp;
    assert_eq!(h.state().health.hp, ordinary_cap);
    assert_eq!(
        h.state().shared_special_recast(),
        0,
        "the baseline has not spent a shared SP"
    );
    assert!(send(
        &mut h,
        Command::UseDragoonAbility(Ability::CallWyvern)
    ));
    for _ in 0..2 {
        h.advance(1. / 60.).unwrap();
    }
    let wyvern = h.state().pets.player();
    let generation = wyvern.generation();
    assert!(wyvern.alive() && wyvern.placed());
    assert_eq!(wyvern.hp(), wyvern.caps().hp);
    // Only combat TP is an earned private fixture resource. The actual Call and
    // SP commands create their own receipts, costs and retirement atomically.
    let mut cp = h.checkpoint();
    assert_eq!(cp.pets.player_mut().grant_tp(1234), 1234);
    h.restore(cp.clone()).unwrap();
    let player_tp = h.state().tactical.amount();
    let call_clock = h.state().dragoon.recast(Ability::CallWyvern);
    assert_eq!(
        h.state().dragoon_ability_blocker(Ability::SpiritSurge),
        None
    );
    assert!(send(
        &mut h,
        Command::UseDragoonAbility(Ability::SpiritSurge)
    ));
    let surge_cap = h.state().resource_caps().hp;
    assert_eq!(surge_cap, ordinary_cap + wyvern.caps().hp / 5);
    assert_eq!(h.state().health.hp, surge_cap);
    assert!(h.state().health.hp > ordinary_cap);
    assert!(h.state().dragoon.surge_remaining() > 0);
    assert!(h.state().dragoon.surge_strength_bonus() > 0);
    assert_eq!(
        h.state().tactical.amount(),
        player_tp.saturating_add(1234).min(MAX_TP)
    );
    assert!(!h.state().pets.player().present());
    assert!(!h
        .state()
        .pets
        .player()
        .admits(Recipient::PlayerPet { generation }));
    assert_eq!(h.state().dragoon.recast(Ability::CallWyvern), call_clock);
    assert_eq!(
        h.state().shared_special_recast(),
        Ability::SpiritSurge.definition().recast
    );
    let paid = capture(&h, s.clone());
    paid.validate().unwrap();
    assert_eq!(Snapshot::decode(&paid.encode()).unwrap(), paid.clone());
    let root = temporary("surge");
    let save = SaveStore::new(&root, paid.zone);
    save.write(paid.clone()).unwrap();
    assert_eq!(save.read().unwrap(), paid.clone());
    let mut original = vendor(paid.clone());
    let mut continued = vendor(save.read().unwrap());
    assert_eq!(continued.checkpoint(), h.checkpoint());
    assert_eq!(continued.state().resource_caps().hp, surge_cap);
    assert_eq!(continued.state().health.hp, paid.health.hp);
    assert_eq!(
        continued.state().dragoon.surge_strength_bonus(),
        paid.dragoon.surge_strength_bonus()
    );
    for _ in 0..60 {
        original.advance(1. / 60.).unwrap();
        continued.advance(1. / 60.).unwrap();
    }
    assert_eq!(
        capture(&original, paid.clone()),
        capture(&continued, paid.clone())
    );
    assert_eq!(continued.state().health.hp, paid.health.hp);
    assert_eq!(
        continued.state().dragoon.surge_remaining(),
        paid.dragoon.surge_remaining() - 60
    );
    assert_eq!(
        continued.state().shared_special_recast(),
        paid.dragoon.shared_special_recast() - 60
    );
    assert!(!continued.state().pets.player().present());
    assert!(!continued
        .state()
        .battle
        .entries()
        .iter()
        .any(|entry| matches!(
            entry.kind,
            Kind::DragoonAbility {
                ability: Ability::SpiritSurge,
                ..
            }
        )));
    let before = continued.checkpoint();
    assert!(!send(
        &mut continued,
        Command::UseDragoonAbility(Ability::SpiritSurge)
    ));
    assert_eq!(continued.checkpoint(), before.clone());
    let resumed = capture(&continued, paid.clone());
    save.write(resumed.clone()).unwrap();
    let second = vendor(save.read().unwrap());
    assert_eq!(second.state().health.hp, resumed.health.hp);
    assert_eq!(second.state().resource_caps().hp, surge_cap);
    assert_eq!(second.state().dragoon, resumed.dragoon);

    let profile = Profile::new("DragoonSurge".into()).unwrap();
    let first = Journal::new(&profile, old.clone()).unwrap();
    let staged = first.checkpoint(paid.clone()).unwrap();
    let store = Store::new(&root, &profile).unwrap();
    store.commit(None, &first).unwrap();
    store.commit(Some(first.revision()), &staged).unwrap();
    let live = h.checkpoint();
    let prepared = h.pet_departure_checkpoint().unwrap();
    assert_eq!(h.checkpoint(), live.clone());
    assert_eq!(prepared.health.hp, ordinary_cap);
    assert!(prepared.health.hp < paid.health.hp);
    assert_eq!(prepared.dragoon.surge_remaining(), 0);
    assert_eq!(prepared.dragoon.surge_hp_bonus(), 0);
    assert_eq!(prepared.dragoon.surge_strength_bonus(), 0);
    assert_eq!(
        prepared.dragoon.shared_special_recast(),
        paid.dragoon.shared_special_recast()
    );
    assert_eq!(prepared.dragoon.recast(Ability::CallWyvern), call_clock);
    assert_eq!(h.state().health.hp, paid.health.hp);
    assert!(h.state().health.hp > ordinary_cap);
    let departure =
        crate::snapshot_checkpoint(&(prepared), paid.zone, crate::saved_camera(&(paid.clone())));
    departure.validate().unwrap();
    let target = destination(old.clone());
    let before = fs::read(store.path()).unwrap();
    let mut invalid = target.clone();
    invalid.position[0] = f32::NAN;
    assert!(staged.arrive(departure.clone(), invalid.clone()).is_err());
    assert_eq!(fs::read(store.path()).unwrap(), before.clone());
    assert_eq!(h.checkpoint(), live.clone());
    assert!(h.state().health.hp > ordinary_cap);
    let arrived = staged.arrive(departure.clone(), target.clone()).unwrap();
    assert_eq!(arrived.dragoon.surge_remaining(), 0);
    assert_eq!(arrived.dragoon.surge_hp_bonus(), 0);
    assert_eq!(arrived.dragoon.surge_strength_bonus(), 0);
    assert_eq!(arrived.health.hp, ordinary_cap);
    assert!(arrived.health.hp < paid.health.hp);
    assert!(!arrived.pets.player().present());
    assert_eq!(arrived.tactical.amount(), paid.tactical.amount());
    assert_eq!(
        arrived.dragoon.shared_special_recast(),
        paid.dragoon.shared_special_recast()
    );
    assert_eq!(arrived.dragoon.recast(Ability::CallWyvern), call_clock);
    let transaction = staged.travel(departure.clone(), arrived).unwrap();
    let competing = staged.checkpoint(departure.clone()).unwrap();
    store.commit(Some(staged.revision()), &competing).unwrap();
    let before = fs::read(store.path()).unwrap();
    assert!(store.commit(Some(staged.revision()), &transaction).is_err());
    assert_eq!(fs::read(store.path()).unwrap(), before.clone());
    assert_eq!(h.checkpoint(), live.clone());
    let current = store.load().unwrap().unwrap();
    let arrived = current.arrive(departure.clone(), target.clone()).unwrap();
    let transaction = current.travel(departure.clone(), arrived).unwrap();
    store
        .commit(Some(current.revision()), &transaction)
        .unwrap();
    let committed = store.load().unwrap().unwrap().active();
    assert_eq!(committed.health.hp, ordinary_cap);
    assert_eq!(committed.dragoon.surge_remaining(), 0);
    assert_eq!(
        committed.dragoon.shared_special_recast(),
        paid.dragoon.shared_special_recast()
    );
    assert_eq!(committed.dragoon.recast(Ability::CallWyvern), call_clock);
    assert!(!committed.pets.player().present());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn dragoon_full_master_rest_phase119_disk_continue_heals_only_bound_wyvern_once() {
    let s = dragoon_start(old125());
    let mut h = vendor(s.clone());
    let caps = h.state().resource_caps();
    assert_eq!(h.state().health.hp, caps.hp);
    assert_eq!(h.state().magic.mana, caps.mp);
    assert!(send(
        &mut h,
        Command::UseDragoonAbility(Ability::CallWyvern)
    ));
    for _ in 0..2 {
        h.advance(1. / 60.).unwrap();
    }
    let mut cp = h.checkpoint();
    let pet_cap = cp.pets.player().caps().hp;
    let wound = (pet_cap / 2).max(2);
    assert_eq!(cp.pets.player_mut().receive_damage(wound), wound);
    h.restore(cp.clone()).unwrap();
    let generation = h.state().pets.player().generation();
    let injured = h.state().pets.player().hp();
    assert_eq!(h.state().health.resting, None);
    assert!(send(&mut h, Command::Rest));
    assert_eq!(h.state().health.resting, Some(0));
    assert_eq!(
        h.state().pets.player().hp(),
        injured,
        "rest admission does not heal"
    );
    for _ in 0..119 {
        h.advance(1. / 60.).unwrap();
    }
    assert_eq!(h.state().health.resting, Some(119));
    assert_eq!(h.state().pets.player().hp(), injured);
    let paid = capture(&h, s.clone());
    paid.validate().unwrap();
    assert_eq!(Snapshot::decode(&paid.encode()).unwrap(), paid.clone());
    let root = temporary("rest");
    let store = SaveStore::new(&root, paid.zone);
    store.write(paid.clone()).unwrap();
    assert_eq!(store.read().unwrap(), paid.clone());
    let mut original = vendor(paid.clone());
    let mut continued = vendor(store.read().unwrap());
    assert_eq!(continued.state().health.resting, Some(119));
    assert_eq!(
        continued.state().pets.player().hp(),
        injured,
        "decode and Continue do not pulse recovery"
    );
    assert_eq!(continued.state().pets.player().generation(), generation);
    assert_eq!(continued.state().health.hp, caps.hp);
    assert_eq!(continued.state().magic.mana, caps.mp);
    original.advance(1. / 60.).unwrap();
    continued.advance(1. / 60.).unwrap();
    assert_eq!(
        capture(&original, paid.clone()),
        capture(&continued, paid.clone())
    );
    let healed = injured + (pet_cap / 20).max(1);
    assert_eq!(continued.state().pets.player().hp(), healed);
    assert!(healed < pet_cap);
    assert_eq!(continued.state().health.resting, Some(120));
    assert_eq!(continued.state().health.hp, caps.hp);
    assert_eq!(continued.state().magic.mana, caps.mp);
    assert_eq!(
        continued.state().dragoon.recast(Ability::CallWyvern),
        paid.dragoon.recast(Ability::CallWyvern) - 1
    );
    let after = capture(&continued, paid.clone());
    store.write(after.clone()).unwrap();
    let restored = vendor(store.read().unwrap());
    assert_eq!(restored.state().pets.player().hp(), healed);
    assert_eq!(restored.state().health.resting, Some(120));
    for _ in 0..119 {
        continued.advance(1. / 60.).unwrap();
    }
    assert_eq!(continued.state().health.resting, Some(239));
    assert_eq!(
        continued.state().pets.player().hp(),
        healed,
        "only an actual next recovery pulse can heal again"
    );
    assert_eq!(continued.state().pets.player().generation(), generation);
    fs::remove_dir_all(root).unwrap();
}
