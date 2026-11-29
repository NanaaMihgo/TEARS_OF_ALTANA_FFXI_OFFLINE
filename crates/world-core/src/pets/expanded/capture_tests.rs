//! Captured-channel capacity/provenance proofs. Catalog IDs and typed live PET
//! admissions are real; simultaneous native casting and paid tuples below are
//! explicitly analytical capacity inputs, not native spell/acquisition producers.
use super::*;
use crate::pets::Admission;

const WORLD: (u64, u64) = (7, 9);
fn natives() -> Vec<u32> {
    let ids: std::collections::BTreeSet<_> = include_str!("../../../content/campaign/enemies.txt")
        .lines()
        .filter_map(|line| {
            let mut words = line.split_whitespace();
            if words.next()? != "spawn" {
                return None;
            }
            words.next()?;
            u32::from_str_radix(words.next()?.strip_prefix("0x")?, 16).ok()
        })
        .collect();
    assert!(ids.len() > NATIVE_CAPACITY);
    for id in ids.iter().take(NATIVE_CAPACITY + 1) {
        crate::enemies::builtin().unwrap().actor(*id).unwrap();
    }
    ids.into_iter().collect()
}
fn live_field(owner: u32) -> Field {
    let mut field = Field::default();
    for (state, owner, profile, position) in [
        (
            &mut field.player,
            Owner::Player,
            3,
            glam::Vec3::new(1., 0., 2.),
        ),
        (
            &mut field.hostile,
            Owner::Hostile(owner),
            2,
            glam::Vec3::new(2., 0., 3.),
        ),
    ] {
        assert!(state
            .admit(Admission::called(owner, profile, 25, WORLD.0, WORLD.1).unwrap())
            .unwrap());
        assert!(state.place(WORLD.0, WORLD.1, position, 0.));
    }
    field.validate_record().unwrap();
    field
}
fn paid(field: &Field, overflow: &Overflow) -> Vec<(u32, u16, u16)> {
    overflow
        .checked_view(field)
        .unwrap()
        .cast_bindings()
        .map(|row| (row.caster, row.spell, row.elapsed))
        .collect()
}
fn context<'a>(ids: &'a [u32], clocks: &'a [(u32, u16, u16)]) -> Context<'a> {
    Context {
        enabled: true,
        scene: WORLD.0,
        population: WORLD.1,
        natives: ids,
        paid: clocks,
        friendly_mask: 1,
    }
}
fn full_capture() -> (Field, Overflow, Vec<u32>) {
    let ids = natives();
    let mut field = live_field(ids[0]);
    let mut overflow = Overflow::default();
    let recipients = [
        field.player.recipient().unwrap(),
        field.hostile.recipient().unwrap(),
    ];
    for (index, id) in ids[..NATIVE_CAPACITY].iter().enumerate() {
        overflow
            .bind_cast(&mut field, *id, 1, 3, recipients[index % 2], WORLD)
            .unwrap();
    }
    for (index, id) in [PET_SPELL, PET_PROJECTILE, PET_DARK, PLAYER_MELEE]
        .into_iter()
        .enumerate()
    {
        overflow
            .bind_cast(
                &mut field,
                id,
                if id == PLAYER_MELEE { u16::MAX } else { 1 },
                3,
                recipients[index % 2],
                WORLD,
            )
            .unwrap();
    }
    assert_eq!(field.cast_bindings().count(), super::super::CAST_CAPACITY);
    assert_eq!(overflow.cast_count(), CAST_EXTRA);
    (field, overflow, ids)
}

#[test]
fn pet_expanded_capture_first_eight_keep_frozen_prefix_bytes_and_elapsed_rules() {
    let ids = natives();
    let mut field = live_field(ids[0]);
    let mut original = field;
    let mut overflow = Overflow::default();
    let recipients = [
        field.player.recipient().unwrap(),
        field.hostile.recipient().unwrap(),
    ];
    let channels = [
        ids[0],
        ids[1],
        ids[2],
        ids[3],
        PET_SPELL,
        PET_PROJECTILE,
        PET_DARK,
        PLAYER_MELEE,
    ];
    for (index, id) in channels.into_iter().enumerate() {
        let spell = if id == PLAYER_MELEE { u16::MAX } else { 1 };
        let recipient = recipients[index % 2];
        original.bind_cast(id, spell, 3, recipient).unwrap();
        overflow
            .bind_cast(&mut field, id, spell, 3, recipient, WORLD)
            .unwrap();
        assert_eq!(field.encode(), original.encode());
        assert!(!overflow.used());
        assert_eq!(overflow.encode(&field).unwrap(), vec![0; RECORD_SIZE]);
        assert_eq!(
            overflow
                .checked_view(&field)
                .unwrap()
                .cast_recipient(id, spell),
            Some(recipient)
        );
        assert_eq!(
            original.advance_cast(id, spell, 4),
            overflow.advance_cast(&mut field, id, spell, 4).unwrap()
        );
        assert_eq!(
            original.advance_cast(id, spell, 2),
            overflow.advance_cast(&mut field, id, spell, 2).unwrap()
        );
        assert_eq!(field.encode(), original.encode());
    }
    let exact = paid(&field, &overflow);
    overflow
        .validate(&field, context(&ids[..4], &exact))
        .unwrap();
    for id in channels {
        let token = overflow.clear_cast(&mut field, id).unwrap().unwrap();
        assert_eq!(token.elapsed, 4);
        assert!(original.clear_cast(id));
        assert_eq!(field.encode(), original.encode());
    }
    assert!(overflow
        .checked_view(&field)
        .unwrap()
        .cast_bindings()
        .next()
        .is_none());
}

#[test]
fn pet_expanded_capture_132_mixed_recipient_paid_proofs_and_partitioned_retirement() {
    let (mut field, mut overflow, ids) = full_capture();
    let exact = paid(&field, &overflow);
    assert_eq!(exact.len(), CAST_CAPACITY);
    overflow
        .validate(&field, context(&ids[..128], &exact))
        .unwrap();
    let player = field.player.recipient().unwrap();
    let hostile = field.hostile.recipient().unwrap();
    let before = (field, overflow.clone());
    assert!(overflow
        .bind_cast(&mut field, ids[128], 1, 3, player, WORLD)
        .is_err());
    assert_eq!((field, overflow.clone()), before);
    assert!(overflow
        .validate(&field, context(&ids[..129], &exact))
        .is_err());
    for id in [ids[0], ids[8], PET_DARK] {
        for (spell, elapsed, recipient) in [(2, 4, player), (1, 2, player), (1, 4, hostile)] {
            // ids[0]/ids[8]/PET_DARK all captured the player generation.
            assert!(overflow
                .bind_cast(&mut field, id, spell, elapsed, recipient, WORLD)
                .is_err());
            assert_eq!((field, overflow.clone()), before);
        }
    }
    let mut duplicate = exact.clone();
    duplicate[1] = duplicate[0];
    assert!(overflow
        .validate(&field, context(&ids[..128], &duplicate))
        .is_err());
    let mut extra = exact.clone();
    extra.push((ids[128], 1, 3));
    assert!(overflow
        .validate(&field, context(&ids[..128], &extra))
        .is_err());
    let mut later = exact.clone();
    later.iter_mut().find(|row| row.0 == ids[8]).unwrap().2 = 4;
    assert!(overflow
        .validate(&field, context(&ids[..128], &later))
        .is_err());
    assert!(overflow
        .retain_casts(&mut field, &later)
        .unwrap()
        .is_empty());
    assert_eq!(
        (field, overflow.clone()),
        before,
        "retention never invents elapsed advancement"
    );
    assert!(overflow.advance_cast(&mut field, ids[8], 1, 4).unwrap());
    overflow
        .validate(&field, context(&ids[..128], &later))
        .unwrap();
    let saved_field = field;
    let saved_overflow = overflow.clone();
    let bytes = overflow.encode(&field).unwrap();
    let cold_field = Field::decode(&field.encode()).unwrap();
    let cold = Overflow::decode(&bytes, &cold_field).unwrap();
    assert_eq!(cold, overflow);
    cold.validate(&cold_field, context(&ids[..128], &later))
        .unwrap();
    let expected: Vec<_> = overflow
        .checked_view(&field)
        .unwrap()
        .cast_bindings()
        .filter(|row| row.recipient == player)
        .collect();
    assert_eq!(expected.len(), 66);
    assert!(field.player.pay_clock(0, 300));
    assert!(field.hostile.pay_clock(0, 500));
    let generation = field.player.generation();
    let settlement = overflow.retire(&mut field, Side::Player).unwrap();
    assert_eq!(settlement.cancelled, expected);
    assert_eq!(settlement.leases[0].unwrap().generation, generation);
    assert!(settlement.leases[1].is_none());
    assert_eq!(field.player.recast(0), 300);
    assert_eq!(field.hostile.recast(0), 500);
    assert_eq!(field.player.generation(), generation);
    assert!(!field.player.present());
    assert!(overflow
        .checked_view(&field)
        .unwrap()
        .cast_bindings()
        .all(|row| row.recipient == hostile));
    let remaining = paid(&field, &overflow);
    assert_eq!(remaining.len(), 66);
    overflow
        .validate(&field, context(&ids[..128], &remaining))
        .unwrap();
    assert_eq!(
        saved_overflow.encode(&saved_field).unwrap(),
        bytes,
        "retained COW checkpoint remains exact"
    );
    assert!(field
        .player
        .admit(Admission::called(Owner::Player, 3, 25, WORLD.0, WORLD.1).unwrap())
        .unwrap());
    assert!(field
        .player
        .place(WORLD.0, WORLD.1, glam::Vec3::new(1., 0., 2.), 0.));
    assert_eq!(field.player.generation(), generation + 1);
    let before_stale = (field, overflow.clone());
    assert!(overflow
        .bind_cast(&mut field, ids[0], 1, 3, player, WORLD)
        .is_err());
    assert_eq!((field, overflow.clone()), before_stale);
    assert!(
        Overflow::decode(&bytes, &field).is_err(),
        "old captured generation cannot decode against its successor"
    );
    let next_recipient = field.player.recipient().unwrap();
    overflow
        .bind_cast(&mut field, ids[0], 1, 0, next_recipient, WORLD)
        .unwrap();
    assert_eq!(
        overflow
            .checked_view(&field)
            .unwrap()
            .cast_recipient(ids[0], 1),
        Some(next_recipient)
    );
    // These returned cancellation identities still require actual paid-channel
    // cancellation by the future Authority adapter; this test grants no refund.
}

#[test]
fn pet_expanded_capture_codec_rejects_cross_lane_and_exact_recipient_forgery() {
    let (field, overflow, ids) = full_capture();
    let bytes = overflow.encode(&field).unwrap();
    for (offset, replacement) in [
        (CASTS_AT, ids[0].to_le_bytes().to_vec()),
        (CASTS_AT + 4, 0u16.to_le_bytes().to_vec()),
        (CASTS_AT + 8, vec![255]),
    ] {
        let mut bad = bytes.clone();
        bad[offset..offset + replacement.len()].copy_from_slice(&replacement);
        assert!(Overflow::decode(&bad, &field).is_err());
    }
    let first = overflow.data.casts[0];
    let successor = match first.recipient {
        Recipient::PlayerPet { generation } => Recipient::PlayerPet {
            generation: generation + 1,
        },
        Recipient::HostilePet { owner, generation } => Recipient::HostilePet {
            owner,
            generation: generation + 1,
        },
        _ => panic!("fixture captures actual pets"),
    };
    let mut stale = bytes.clone();
    super::super::encode_recipient(successor, &mut stale[CASTS_AT + 8..CASTS_AT + 28]);
    assert!(Overflow::decode(&stale, &field).is_err());
    let mut departing_field = field;
    let mut departing = overflow.clone();
    let expected: Vec<_> = departing
        .checked_view(&departing_field)
        .unwrap()
        .cast_bindings()
        .collect();
    let settlement = departing.arrive_local(&mut departing_field).unwrap();
    assert_eq!(settlement.cancelled, expected);
    assert!(settlement.leases.iter().all(Option::is_some));
    assert!(departing.used() && departing.is_empty());
    assert_eq!(departing.world(), None);
    let inert = departing.encode(&departing_field).unwrap();
    assert_ne!(inert, vec![0; RECORD_SIZE], "used history survives arrival");
    assert_eq!(
        Overflow::decode(&inert, &departing_field).unwrap(),
        departing
    );
    assert_eq!(overflow.encode(&field).unwrap(), bytes);
}
