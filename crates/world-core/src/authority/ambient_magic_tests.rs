//! Actual independent ordinary NFC casters. Prior Bard75/cap/shared adoption
//! and flat placement of the two defined Sauromugue IDs are analytical inputs,
//! not acquisition, native routing, job admission or package acceptance. Native
//! entry, MP payment, pending clocks and impacts below run without forced RNG,
//! status, damage, HP or outcomes.
use super::*;
use crate::{
    area::{Actor, Binding, Definition, Role as AreaRole},
    battle::Kind,
    field_magic::{self as nfc, Event},
    spellbook::Spell,
};
const SCENE: u64 = 42;
fn send(h: &mut Authority, command: Command) -> bool {
    h.request(Request {
        sequence: h.next_sequence(),
        command,
    })
    .unwrap()
}
fn step(h: &mut Authority, ticks: u16) {
    for _ in 0..ticks {
        h.advance(1. / 60.).unwrap();
    }
}
fn fresh() -> Authority {
    fresh_with_sleep(false)
}
fn fresh_with_sleep(sleep: bool) -> Authority {
    let actors = nfc::ACTORS
        .into_iter()
        .enumerate()
        .map(|(index, id)| Actor {
            id,
            source_row: index as u32 + 1,
            name: format!("Analytical caster {index}"),
            home: Vec3::new(
                if index == 0 { -1. } else { 1. } * if sleep { 9.5 } else { 4. },
                0.,
                if sleep { 0. } else { 4. },
            ),
            radius: 0.3,
            height: 1.8,
            role: AreaRole::Hostile,
        })
        .collect();
    let area = std::sync::Arc::new(
        Definition::new_with_spawn(
            Binding {
                scene: SCENE,
                area_ordinal: 120,
                entity_slot: 6840,
                entity_source: 91,
                area_source: 92,
            },
            actors,
            Vec3::ZERO,
        )
        .unwrap(),
    );
    nfc::validate_pack(&[area.as_ref().clone()]).unwrap();
    Authority::new_area(
        CollisionWorld::new([
            [[-50., 0., -50.], [50., 0., 50.], [50., 0., -50.]],
            [[-50., 0., -50.], [-50., 0., 50.], [50., 0., 50.]],
        ]),
        Vec2::ZERO,
        SCENE,
        area,
    )
    .unwrap()
    .with_control_content(true)
    .unwrap()
    .with_additional_content(true)
    .unwrap()
    .with_field_magic_content(true)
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
    .with_bard_sleep_content(sleep)
    .unwrap()
    .with_bard_tempo_content(true)
    .unwrap()
    .with_item_use_content(true)
    .unwrap()
    .with_ambient_content(true)
    .unwrap()
}
fn fixture() -> Authority {
    let source = ambient_tests::configured(75, true);
    let mut h = fresh();
    let fresh = h.checkpoint();
    let mut cp = source.checkpoint();
    assert!(cp.practice.is_none());
    assert!(!cp.ambient.has_rounds());
    assert!(!cp.field_magic.enabled());
    // Transfer actual typed population/motion identities, never encoded headers.
    cp.area_identity = fresh.area_identity;
    cp.area_combat = fresh.area_combat;
    cp.area_motion = fresh.area_motion;
    cp.position = Vec3::ZERO;
    cp.motion = Default::default();
    h.restore(cp.clone()).unwrap();
    h
}
fn engage(h: &mut Authority, id: u32) {
    assert!(send(h, Command::SelectTarget(Some(id))));
    assert!(send(h, Command::Engage));
    engage_actions::act(h);
    send(h, Command::SetAutoAttack(false));
}
/// Read the frozen NFC1 paid recast projection; never mutate or patch bytes.
/// NFC has no public recast query. Other assertions use its typed live queries.
fn recast(h: &Authority, id: u32, spell: Spell) -> u16 {
    let bytes = h.state.field_magic.encode();
    let row = bytes[32..]
        .as_chunks::<24>()
        .0
        .iter()
        .find(|row| u32::from_le_bytes(row[..4].try_into().unwrap()) == id)
        .expect("actual paid NFC caster row");
    let at = match spell {
        Spell::Poison => 12,
        Spell::Blind => 14,
        _ => panic!("not an NFC spell"),
    };
    u16::from_le_bytes(row[at..at + 2].try_into().unwrap())
}
fn casts(h: &Authority, id: u32) -> usize {
    h.state
        .battle
        .entries()
        .iter()
        .filter(|entry| {
            matches!(entry.kind,
        Kind::FieldMagic(Event::Cast(actor, Spell::Poison, _)) if actor == id)
        })
        .count()
}
fn resolves(h: &Authority, id: u32) -> usize {
    h.state
        .battle
        .entries()
        .iter()
        .filter(|entry| {
            matches!(entry.kind,
        Kind::FieldMagic(Event::Resolve(actor, Spell::Poison, _)) if actor == id)
        })
        .count()
}

#[test]
fn ambient_actual_two_nfc_casters_keep_independent_mp_pending_recasts_and_cold_impacts() {
    let mut h = fixture();
    let ids = nfc::ACTORS;
    let definition = Spell::Poison.definition();
    let before = h.checkpoint();
    engage(&mut h, ids[0]);
    step(&mut h, 1);
    assert_eq!(h.state.field_magic.mp(ids[0]), Some(nfc::MP));
    assert_eq!(h.state.field_magic.mp(ids[1]), None);
    step(&mut h, 16);
    engage(&mut h, ids[1]);
    step(&mut h, 1);
    assert_eq!(h.state.field_magic.mp(ids[0]), Some(nfc::MP));
    assert_eq!(h.state.field_magic.mp(ids[1]), Some(nfc::MP));
    assert_eq!(h.state.combat_rounds().into_iter().flatten().count(), 2);
    assert!(
        !h.state.battle_group.active(),
        "ordinary casters must not fabricate a formation"
    );
    assert_eq!(h.state.ambient.len(), 1);
    assert!(h.state.auto_attack.is_none());
    assert_eq!(h.state.magic, before.magic);
    assert_eq!(h.state.inventory, before.inventory);
    let mut starts = [None; 2];
    for _ in 0..240 {
        for (index, id) in ids.into_iter().enumerate() {
            if starts[index].is_none() {
                if let Some((spell, elapsed, _)) = h.state.field_magic.casting(id) {
                    assert_eq!((spell, elapsed), (Spell::Poison, 0));
                    starts[index] = Some(h.state.clock.ticks());
                    assert_eq!(h.state.field_magic.mp(id), Some(nfc::MP - definition.mp));
                    assert_eq!(recast(&h, id, spell), definition.recast_ticks);
                    if index == 0 {
                        assert_eq!(
                            h.state.field_magic.mp(ids[1]),
                            Some(nfc::MP),
                            "one caster's payment cannot debit its peer"
                        );
                    }
                }
            }
        }
        if starts.iter().all(Option::is_some) {
            break;
        }
        step(&mut h, 1);
    }
    let starts = starts.map(|start| start.expect("both actual native casters pay and begin"));
    assert_eq!(
        starts[1] - starts[0],
        17,
        "independent admission clocks retain the real entry stagger"
    );
    for (index, id) in ids.into_iter().enumerate() {
        let (spell, elapsed, _) = h.state.field_magic.casting(id).unwrap();
        assert_eq!(spell, Spell::Poison);
        assert_eq!(u64::from(elapsed), h.state.clock.ticks() - starts[index]);
        assert!(elapsed < definition.casting_ticks);
        assert_eq!(h.state.field_magic.mp(id), Some(nfc::MP - definition.mp));
        assert_eq!(recast(&h, id, spell), definition.recast_ticks - elapsed);
        assert_eq!(casts(&h, id), 1);
        assert_eq!(resolves(&h, id), 0);
        assert_eq!(
            h.state.round_for_actor(id).unwrap().enemy_hp,
            crate::enemies::builtin().unwrap().actor(id).unwrap().hp
        );
    }
    let pending = Box::new(h.checkpoint());
    h.preflight_restore((*pending).clone()).unwrap();
    let mut cold = fresh();
    cold.restore((*pending).clone()).unwrap();
    assert_eq!(cold.checkpoint(), *pending);
    let cold_casts = ids.map(|id| casts(&cold, id));
    let cold_resolves = ids.map(|id| resolves(&cold, id));
    let end = starts[1] + u64::from(definition.casting_ticks);
    while h.state.clock.ticks() < end {
        step(&mut h, 1);
        step(&mut cold, 1);
        assert_eq!(
            h.checkpoint(),
            cold.checkpoint(),
            "every actual impact frame must match the continued timeline"
        );
        for (index, id) in ids.into_iter().enumerate() {
            let elapsed = h.state.clock.ticks() - starts[index];
            assert_eq!(h.state.field_magic.mp(id), Some(nfc::MP - definition.mp));
            assert_eq!(cold.state.field_magic.mp(id), Some(nfc::MP - definition.mp));
            assert_eq!(
                recast(&h, id, Spell::Poison),
                definition.recast_ticks - elapsed as u16
            );
            assert_eq!(casts(&h, id), 1);
            assert_eq!(
                casts(&cold, id),
                cold_casts[index],
                "Continue cannot replay admission or payment"
            );
            if elapsed < u64::from(definition.casting_ticks) {
                assert_eq!(h.state.field_magic.casting(id).unwrap().1, elapsed as u16);
                assert_eq!(resolves(&h, id), 0);
            } else {
                assert!(h.state.field_magic.casting(id).is_none());
                assert_eq!(resolves(&h, id), 1);
                assert_eq!(resolves(&cold, id), cold_resolves[index] + 1);
            }
        }
    }
    // Resolve is the actual native impact attempt; resistance is deliberately
    // unconstrained. Neither full resistance nor Continue refunds its payment.
    for id in ids {
        assert_eq!(h.state.field_magic.mp(id), Some(nfc::MP - definition.mp));
        assert!(h.state.field_magic.casting(id).is_none());
    }
    let after = Box::new(h.checkpoint());
    let mut second_cold = fresh();
    second_cold.restore((*after).clone()).unwrap();
    assert_eq!(second_cold.checkpoint(), *after);
    step(&mut h, 1);
    step(&mut second_cold, 1);
    assert_eq!(h.checkpoint(), second_cold.checkpoint());
    for id in ids {
        assert_eq!(h.state.field_magic.mp(id), Some(nfc::MP - definition.mp));
        assert_eq!(resolves(&h, id), 1);
        assert_eq!(casts(&h, id), 1);
    }
}

#[test]
fn bard_sleep_actual_foe_cancels_one_paid_nfc_cast_preserves_peer_impact_and_cold_clocks() {
    use crate::{
        bard_catalog::SongId,
        bard_music::{Aim, Source},
        pets::Target,
    };
    let source = ambient_tests::configured(75, true);
    let mut h = fresh_with_sleep(true);
    let fresh = h.checkpoint();
    let mut cp = source.checkpoint();
    cp.area_identity = fresh.area_identity;
    cp.area_combat = fresh.area_combat;
    cp.area_motion = fresh.area_motion;
    cp.position = Vec3::ZERO;
    cp.motion = Default::default();
    h.restore(cp.clone()).unwrap();
    let song = SongId::new(crate::bard_sleep::FOE).unwrap();
    let scroll = crate::bard_items::scroll(song).unwrap();
    assert!(h.state.inventory.add(scroll, 1));
    assert!(send(&mut h, Command::LearnBardSong(song)));
    let ids = nfc::ACTORS;
    engage(&mut h, ids[0]);
    step(&mut h, 17);
    engage(&mut h, ids[1]);
    step(&mut h, 83);
    assert!(send(
        &mut h,
        Command::CastBardSong {
            song,
            target: BardTarget::Hostile(Target::Enemy(ids[0]))
        }
    ));
    let pending = h.state.bard_runtime.pending(Source::Player).unwrap();
    let Aim::Hostile(key) = pending.aim else {
        panic!("actual life")
    };
    step(&mut h, pending.remaining);
    assert!(h.state.bard_effects.sleep(key) > 0);
    assert!(h.state.native_asleep(ids[0]));
    let mp = nfc::MP - Spell::Poison.definition().mp;
    assert_eq!(h.state.field_magic.mp(ids[0]), Some(mp));
    assert_eq!(h.state.field_magic.mp(ids[1]), Some(mp));
    assert!(h.state.field_magic.casting(ids[0]).is_none());
    assert!(h.state.field_magic.casting(ids[1]).is_some());
    assert_eq!(resolves(&h, ids[0]), 0);
    assert_eq!(casts(&h, ids[0]), 1);
    assert!(h.state.battle.entries().iter().any(
        |e| matches!(e.kind,Kind::FieldMagic(Event::Interrupted(id,Spell::Poison)) if id==ids[0])
    ));
    let paid_recast = recast(&h, ids[0], Spell::Poison);
    assert!(paid_recast > 0);
    let saved = Box::new(h.checkpoint());
    h.preflight_restore((*saved).clone()).unwrap();
    let mut cold = fresh_with_sleep(true);
    cold.restore((*saved).clone()).unwrap();
    let mut peer_resolved = false;
    for elapsed in 1..=120 {
        step(&mut h, 1);
        step(&mut cold, 1);
        assert_eq!(h.checkpoint(), cold.checkpoint());
        assert_eq!(h.state.field_magic.mp(ids[0]), Some(mp));
        assert_eq!(recast(&h, ids[0], Spell::Poison), paid_recast - elapsed);
        assert!(h.state.field_magic.casting(ids[0]).is_none());
        peer_resolved |= resolves(&h, ids[1]) == 1;
    }
    assert!(
        peer_resolved,
        "awake peer must complete its independently paid actual impact"
    );
    assert_eq!(resolves(&h, ids[0]), 0);
    assert!(h.state.native_asleep(ids[0]));
}

fn learn(h: &mut Authority, id: u16) {
    let song = crate::bard_catalog::SongId::new(id).unwrap();
    let item = crate::bard_items::scroll(song).unwrap();
    assert!(h.state.inventory.add(item, 1));
    assert!(send(h, Command::LearnBardSong(song)));
}

#[test]
fn bard_elegy_actual_captures_paid_nfc_recast_extension_independent_of_expiry() {
    use crate::bard_music::Source;
    let mut h = fixture();
    // Explicit adoption of the enfeebling and captured-recovery policies.
    h.state.bard_enfeebling_available = true;
    h.state.bard_elegy_available = true;
    let caster = nfc::ACTORS[0];
    let song = crate::bard_catalog::SongId::new(421).unwrap();
    learn(&mut h, 421);
    engage(&mut h, caster);
    let target = crate::authority::BardTarget::Hostile(crate::pets::Target::Enemy(caster));
    // Genuine paid casts with bounded retries until one Elegy actually lands.
    let mut landed = false;
    for _ in 0..12 {
        if h.state.bard_song_blocker(song, target).is_some() {
            step(&mut h, 60);
            continue;
        }
        assert!(send(&mut h, Command::CastBardSong { song, target }));
        let p = h.state.bard_runtime.pending(Source::Player).unwrap();
        step(&mut h, p.remaining);
        if bard_enfeebling_actions::elegy_power(&h.state, caster) > 0 {
            landed = true;
            break;
        }
    }
    assert!(landed, "bounded genuine Elegy casts must land");
    assert_eq!(bard_enfeebling_actions::elegy_power(&h.state, caster), 25);
    // Wait for the caster's next actual paid Poison under Elegy.
    let before = casts(&h, caster);
    let mut waited = 0;
    while casts(&h, caster) == before {
        step(&mut h, 1);
        waited += 1;
        assert!(waited < 6000, "caster must pay a Poison");
    }
    let base = Spell::Poison.definition().recast_ticks;
    let slot = nfc::slot_index(Spell::Poison) as u8;
    let captured = h.state.mixed.captured.extra(caster, slot);
    assert_eq!(captured, base * 25 / 100, "extension captured at payment");
    assert!(
        recast(&h, caster, Spell::Poison) <= base,
        "legacy recast unchanged"
    );
    // Expiry/dispel of the Elegy never shortens the captured paid recovery.
    let keys: Vec<_> = h
        .state
        .bard_effects
        .expanded(&h.state.mixed.bard)
        .keys()
        .filter(|k| k.target == crate::pets::Target::Enemy(caster))
        .collect();
    for key in keys {
        bard_fx!(h.state).retire(key);
    }
    assert_eq!(bard_enfeebling_actions::elegy_power(&h.state, caster), 0);
    assert_eq!(h.state.mixed.captured.extra(caster, slot), captured);
    // Cold restore carries CRX1 exactly.
    let checkpoint = Box::new(h.checkpoint());
    let mut cold = fixture();
    cold.state.bard_enfeebling_available = true;
    cold.state.bard_elegy_available = true;
    cold.restore((*checkpoint).clone()).unwrap();
    assert_eq!(cold.checkpoint(), *checkpoint);
    // The same spell is not paid again until legacy recast plus capture elapse.
    let paid = casts(&h, caster);
    let legacy_left = recast(&h, caster, Spell::Poison);
    step(&mut h, legacy_left + captured - 1);
    step(&mut cold, legacy_left + captured - 1);
    assert_eq!(h.checkpoint(), cold.checkpoint());
    assert_eq!(
        casts(&h, caster),
        paid,
        "held through the captured extension"
    );
    assert_eq!(recast(&h, caster, Spell::Poison), 0);
    assert!(h.state.mixed.captured.extra(caster, slot) <= 1);
}
