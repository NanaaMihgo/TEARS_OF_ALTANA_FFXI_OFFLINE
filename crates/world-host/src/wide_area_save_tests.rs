//! Field spawn revision 28: the second actor extension record (AXT2) of
//! save167 in a journal149. A population above AXT1's 384 rows (the area
//! bound is 512) carries its rows beyond 384 there, after the TRU1 slot
//! (all zero while Trust is unused); a smaller one keeps its predecessor
//! version and bytes.
use super::*;
use glam::Vec3;
use world_core::area::{Binding, Definition};

/// Al'Taieu as field spawn revision `upto` grows it (revision 28 passes 384
/// actors).
fn altaieu(upto: u8) -> Definition {
    let zone = 33;
    let scene = world_core::landscapes::VERIFIED
        .iter()
        .find(|l| l.area == zone)
        .map(|l| l.scene)
        .unwrap();
    let empty = Definition::new_with_spawn(
        Binding {
            scene,
            area_ordinal: zone,
            entity_slot: 6720 + u32::from(zone),
            entity_source: 71,
            area_source: 72,
        },
        vec![],
        Vec3::new(0., -500., 0.),
    )
    .unwrap();
    let grown = world_core::field_spawns::extend(&empty).unwrap().unwrap();
    world_core::field_spawns::upto(&grown, upto).unwrap()
}

fn saved(area: &Definition) -> Snapshot {
    let mut s = crate::save::tests::support_sample();
    s.career
        .adopt_encounters(world_core::jobs::ChangeContext {
            alive: true,
            at_job_change_location: true,
            ..Default::default()
        })
        .unwrap();
    s.zone = area.binding().scene;
    s.area_identity = area.identity();
    s.area_combat = world_core::area_combat::Population::new(area);
    s.area_motion = world_core::area_motion::Motion::from_population(area, &s.area_combat, None);
    s.position = [0., -500., 0.];
    s.motion = Default::default();
    s.practice = None;
    s.area_objective = Default::default();
    s.area_loot = Default::default();
    s.area_shop = Default::default();
    if s.steal.enabled() {
        s.steal_claims = world_core::steal::Claims::new(area);
    }
    s.validate().unwrap();
    s
}

fn fingerprinted(mut bytes: Vec<u8>) -> Vec<u8> {
    let end = bytes.len() - 8;
    let check = crate::save::fingerprint(&bytes[..end]);
    bytes[end..].copy_from_slice(&check.to_le_bytes());
    bytes
}

/// A save taken mid-fight in Al'Taieu grown by revision 28, its last enemy
/// (beyond the 384 rows AXT1 holds) with a running timer, is a save167; it
/// round-trips, tampering with AXT2 is refused, and the journal is a
/// journal149. Revision 27's Al'Taieu (within 384 rows) stays a save155.
#[test]
fn a_population_above_384_actors_is_a_save167_in_a_journal149() {
    let wide = altaieu(28);
    assert!(wide.actors().len() > world_core::area::EXTENSION_ACTORS);
    let mut s = saved(&wide);
    let count = s.area_combat.ids().count();
    let last = s.area_combat.ids().last().unwrap();
    let mut overflow = s.area_combat.encode_overflow().to_vec();
    let mut overflow2 = s.area_combat.encode_overflow2();
    let row = (count - 1 - world_core::area::EXTENSION_ACTORS) * 8;
    overflow2[row + 4..row + 8].copy_from_slice(&100u32.to_le_bytes());
    overflow.extend_from_slice(&overflow2);
    s.area_combat = world_core::area_combat::Population::decode_extended(
        &s.area_combat.encode(),
        Some(&overflow),
    )
    .unwrap();
    s.area_motion = world_core::area_motion::Motion::from_population(&wide, &s.area_combat, None);
    s.validate().unwrap();
    assert!(s.actors_extended() && s.actors_extended2());
    let bytes = s.encode();
    assert_eq!(
        bytes[8..12],
        crate::save::WIDE_AREA_SAVE_VERSION.to_le_bytes()
    );
    let decoded = Snapshot::decode(&bytes).unwrap();
    assert_eq!(decoded, s);
    assert_eq!(decoded.encode(), bytes);
    assert!(decoded.area_combat.remaining(last).unwrap() > 0);
    // AXT2 sits last, before the (empty) envelope's length; the TRU1 slot
    // before it is all zero.
    let axt2 = bytes.len() - 8 - 4 - world_core::actor_extension::RECORD2_SIZE;
    assert_eq!(&bytes[axt2..axt2 + 4], b"AXT2");
    let tru = axt2 - world_core::trust::RECORD_SIZE;
    assert!(bytes[tru..axt2].iter().all(|b| *b == 0));
    for at in [axt2, axt2 + 9, axt2 + 12, tru] {
        let mut bad = bytes.clone();
        bad[at] ^= 1;
        assert!(Snapshot::decode(&fingerprinted(bad)).is_err(), "byte {at}");
    }
    // The journal is a journal149 and round-trips.
    let profile = Profile::new("WideArea".into()).unwrap();
    let journal = Journal::new(&profile, s.clone()).unwrap().first_commit();
    let encoded = journal.encode().unwrap();
    assert_eq!(encoded[8..12], 149u32.to_le_bytes());
    let back = Journal::decode(&encoded).unwrap();
    assert_eq!(back.encode().unwrap(), encoded);
    assert_eq!(back.record(wide.binding().scene).unwrap(), &s);
    // Within 384 rows the record needs no AXT2: revision 27's Al'Taieu.
    let narrow = altaieu(27);
    assert!(narrow.actors().len() > world_core::area::LEGACY_ACTORS);
    assert!(narrow.actors().len() <= world_core::area::EXTENSION_ACTORS);
    let small = saved(&narrow);
    assert!(small.actors_extended() && !small.actors_extended2());
    assert_eq!(
        small.encode()[8..12],
        crate::save::ACTOR_EXTENSION_SAVE_VERSION.to_le_bytes()
    );
}
