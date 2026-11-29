use super::*;

fn ids() -> Vec<u32> {
    let mut ids: Vec<_> = include_str!("../../../content/campaign/enemies.txt")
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
    ids.sort_unstable();
    ids.dedup();
    assert!(ids.len() > 129);
    for id in &ids {
        crate::enemies::builtin().unwrap().actor(*id).unwrap();
    }
    ids
}
fn full() -> (Field, Overflow, Vec<u32>) {
    let ids = ids();
    let mut field = Field::default();
    let mut overflow = Overflow::default();
    // Actual native catalog IDs qualify domain capacity. This does not claim
    // that one loaded area already contains these128 actors or admits gameplay.
    for target in &ids[..128] {
        overflow.claim(&mut field, *target, 0, 1, 0, 7, 9).unwrap();
    }
    assert_eq!(overflow.len(), 117);
    assert_eq!(overflow.checked_view(&field).unwrap().len(), 128);
    (field, overflow, ids)
}
fn parity(field: Field, direct: Field, overflow: &Overflow) {
    assert_eq!(field.encode(), direct.encode());
    assert!(!overflow.used());
    assert_eq!(overflow.encode(&field).unwrap(), vec![0; RECORD_SIZE]);
}

#[test]
fn env_combined_legacy_matrix_preserves_exact_bytes_zero_world_and_frozen_behavior() {
    let mut direct = Field::default();
    let mut f = Field::default();
    let mut x = Overflow::default();
    direct.claim(20, 0, 10, 0, 0, 0).unwrap();
    x.claim(&mut f, 20, 0, 10, 0, 0, 0).unwrap();
    direct.damage(10, 2, 100, 0, 0).unwrap();
    x.damage(&mut f, 10, 2, 100, 0, 0).unwrap();
    assert_eq!(x.checked_view(&f).unwrap().entry(10, 2), Some((200, 600)));
    direct.provoke(20, 1, 0, 0).unwrap();
    x.provoke(&mut f, 20, 1, 0, 0).unwrap();
    assert_eq!(x.checked_view(&f).unwrap().victim(20, 0x7f), Some(1));
    // Zero healing still adds base CE once to each existing eligible table;
    // repeated eligible IDs neither multiply the action nor open a new table.
    direct.heal(3, 0, &[10, 10, 30], 0, 0).unwrap();
    x.heal(&mut f, 3, 0, &[10, 10, 30], 0, 0).unwrap();
    assert_eq!(x.checked_view(&f).unwrap().entry(10, 3), Some((1, 0)));
    assert_eq!(x.checked_view(&f).unwrap().membership(30), 0);
    direct.hurt(10, 2, 1, 100);
    x.hurt(&mut f, 10, 2, 1, 100).unwrap();
    assert_eq!(x.checked_view(&f).unwrap().entry(10, 2), Some((182, 600)));
    assert_eq!(
        direct.withdraw(10, 2, 2, 3).unwrap(),
        x.withdraw(&mut f, 10, 2, 2, 3).unwrap()
    );
    direct.set_entry(20, 0, 9999, 9999, 0, 0).unwrap();
    x.set_entry(&mut f, 20, 0, 9999, 9999, 0, 0).unwrap();
    let moved = direct.transfer(1, 25).unwrap();
    assert_eq!(x.transfer(&mut f, 1, 25).unwrap(), moved);
    for _ in 0..7 {
        direct.tick();
        x.tick(&mut f).unwrap();
    }
    parity(f, direct, &x);
    // Preserve the old hp0 no-op even when its ignored actor/world are invalid.
    direct.damage(0, 255, 0, 4, 5).unwrap();
    x.damage(&mut f, 0, 255, 0, 4, 5).unwrap();
    parity(f, direct, &x);
    x.validate(&f, true, 0, 0, &[10, 20], 0x7f).unwrap();
    direct.retain_actors(3);
    x.retain_actors(&mut f, 3).unwrap();
    direct.retain_targets(&[20]);
    x.retain_targets(&mut f, &[20]).unwrap();
    parity(f, direct, &x);
    direct.clear();
    x.clear(&mut f).unwrap();
    parity(f, direct, &x);
}

#[test]
fn env128_actual_components_ranks_heal_damage_hurt_withdraw_transfer_and_cap_loss() {
    let (mut f, mut x, ids) = full();
    let a = ids[11];
    let b = ids[12];
    x.set_entry(&mut f, a, 0, 100, 0, 7, 9).unwrap();
    x.claim(&mut f, a, 1, 100, 1, 7, 9).unwrap();
    x.claim(&mut f, a, 2, 99, 4, 7, 9).unwrap();
    assert_eq!(x.checked_view(&f).unwrap().victim(a, 0x7f), Some(2));
    let disk = x.encode(&f).unwrap();
    let mut cold_f = Field::decode(&f.encode()).unwrap();
    let mut cold = Overflow::decode(&disk, &cold_f).unwrap();
    for _ in 0..4 {
        x.tick(&mut f).unwrap();
        cold.tick(&mut cold_f).unwrap();
    }
    assert_eq!(cold, x);
    assert_eq!(cold_f, f);
    assert_eq!(x.checked_view(&f).unwrap().victim(a, 0x7f), Some(1));
    x.claim(&mut f, a, 0, 0, 0, 7, 9).unwrap();
    assert_eq!(x.checked_view(&f).unwrap().victim(a, 0x7f), Some(0));
    x.heal(&mut f, 4, 0, &[a, a, ids[128]], 7, 9).unwrap();
    assert_eq!(x.checked_view(&f).unwrap().entry(a, 4), Some((1, 0)));
    assert_eq!(x.checked_view(&f).unwrap().membership(ids[128]), 0);
    x.heal(&mut f, 4, 100, &[a], 7, 9).unwrap();
    assert_eq!(x.checked_view(&f).unwrap().entry(a, 4), Some((102, 300)));
    x.damage(&mut f, a, 5, 10, 7, 9).unwrap();
    assert_eq!(x.checked_view(&f).unwrap().entry(a, 5), Some((20, 60)));
    let ranks = x.checked_view(&f).unwrap().row(a).unwrap().ranks;
    x.hurt(&mut f, a, 5, 1, 100).unwrap();
    assert_eq!(x.checked_view(&f).unwrap().entry(a, 5), Some((2, 60)));
    assert_eq!(x.withdraw(&mut f, a, 5, 2, 10).unwrap(), (2, 10));
    assert_eq!(x.checked_view(&f).unwrap().entry(a, 5), Some((0, 50)));
    assert_eq!(
        x.checked_view(&f).unwrap().row(a).unwrap().ranks,
        ranks,
        "hurt/withdraw never refresh recency"
    );
    let before = (f, x.clone());
    assert!(x.withdraw(&mut f, a, 5, 1, 0).is_err());
    assert_eq!((f, x.clone()), before);
    x.set_entry(&mut f, b, 0, super::super::CAP, super::super::CAP, 7, 9)
        .unwrap();
    x.set_entry(&mut f, b, 3, 1001, 2003, 7, 9).unwrap();
    assert_eq!(x.transfer(&mut f, 3, 25).unwrap(), (250, 500));
    assert_eq!(x.checked_view(&f).unwrap().entry(b, 3), Some((751, 1503)));
    assert_eq!(
        x.checked_view(&f).unwrap().entry(b, 0),
        Some((10000, 10000))
    );
    assert_eq!(x.transfer(&mut f, 3, 50).unwrap(), (375, 751));
    assert_eq!(x.checked_view(&f).unwrap().entry(b, 3), Some((376, 752)));
    assert_eq!(
        x.checked_view(&f).unwrap().entry(b, 0),
        Some((10000, 10000)),
        "overflow is lost rather than refunded to the ally"
    );
    x.validate(&f, true, 7, 9, &ids[..128], 0x7f).unwrap();
    let before = (f, x.clone());
    assert!(x.transfer(&mut f, 0, 50).is_err());
    assert_eq!((f, x.clone()), before);
    // No allocation is needed to refresh an existing target at full capacity.
    x.provoke(&mut f, a, 6, 7, 9).unwrap();
    assert_eq!(x.checked_view(&f).unwrap().entry(a, 6), Some((1, 1800)));
}

#[test]
fn env128_capacity_holes_lane_authority_cow_and_used_empty_provenance() {
    let (mut f, mut x, ids) = full();
    let before = (f, x.clone());
    assert!(x.claim(&mut f, ids[128], 0, 1, 0, 7, 9).is_err());
    assert_eq!((f, x.clone()), before);
    assert!(x.claim(&mut f, ids[11], 0, 1, 0, 8, 9).is_err());
    assert_eq!((f, x.clone()), before);
    assert!(x.claim(&mut f, ids[11], 7, 1, 0, 7, 9).is_err());
    assert_eq!((f, x.clone()), before);
    let original = x.clone();
    let original_bytes = x.encode(&f).unwrap();
    assert!(Arc::ptr_eq(&original.data, &x.data));
    x.damage(&mut f, ids[11], 6, 1, 7, 9).unwrap();
    assert!(!Arc::ptr_eq(&original.data, &x.data));
    assert_eq!(original.encode(&before.0).unwrap(), original_bytes);
    x.remove(&mut f, ids[0]).unwrap();
    let legacy_hole = f.encode();
    let moved_before = x.len();
    x.provoke(&mut f, ids[11], 1, 7, 9).unwrap();
    assert_eq!(
        f.encode(),
        legacy_hole,
        "an existing overflow target never migrates into a legacy hole"
    );
    assert_eq!(x.len(), moved_before);
    let overflow_bytes = x.encode(&f).unwrap();
    x.claim(&mut f, ids[128], 0, 1, 0, 7, 9).unwrap();
    assert!(f.entries.iter().any(|e| e.target == ids[128]));
    assert_eq!(x.encode(&f).unwrap(), overflow_bytes);
    assert_eq!(x.checked_view(&f).unwrap().len(), 128);
    let before = (f, x.clone());
    assert!(x.claim(&mut f, ids[129], 0, 0, 0, 7, 9).is_err());
    assert_eq!((f, x.clone()), before);
    let bytes = x.encode(&f).unwrap();
    let cold = Overflow::decode(&bytes, &Field::decode(&f.encode()).unwrap()).unwrap();
    assert_eq!(cold, x);
    assert!(core::mem::size_of::<Overflow>() <= 2 * core::mem::size_of::<usize>());
    x.retain_actors(&mut f, 0).unwrap();
    assert!(f.is_empty() && x.is_empty());
    assert!(x.used());
    assert_eq!(x.world(), Some((7, 9)));
    let history = x.encode(&f).unwrap();
    assert_ne!(history, vec![0; RECORD_SIZE]);
    assert_eq!(Overflow::decode(&history, &f).unwrap(), x);
    x.validate(&f, true, 7, 9, &[], 0).unwrap();
    assert!(x.validate(&f, false, 7, 9, &[], 0).is_err());
    assert!(x.claim(&mut f, ids[0], 0, 1, 0, 0, 0).is_err());
    assert_eq!(x.encode(&f).unwrap(), history);
    x.clear(&mut f).unwrap();
    assert!(!x.used());
    assert_eq!(x.encode(&f).unwrap(), vec![0; RECORD_SIZE]);
}

#[test]
fn env128_codec_and_context_refuse_malformed_components_ranks_binding_duplicates_and_retired_targets(
) {
    let (f, x, ids) = full();
    let good = x.encode(&f).unwrap();
    assert_eq!(good.len(), 4744);
    assert_eq!(Overflow::decode(&good, &f).unwrap(), x);
    assert!(Overflow::decode(&good[..good.len() - 1], &f).is_err());
    for at in [0, 8, 14, 16, 24, 48, 63, HEADER + 5, HEADER + 6, HEADER + 7] {
        let mut bad = good.clone();
        bad[at] ^= 1;
        assert!(Overflow::decode(&bad, &f).is_err(), "byte{at}");
    }
    let mut bad = good.clone();
    bad[12..14].copy_from_slice(&118u16.to_le_bytes());
    assert!(Overflow::decode(&bad, &f).is_err());
    let mut bad = good.clone();
    bad[32..40].fill(0);
    assert!(Overflow::decode(&bad, &f).is_err());
    let mut bad = good.clone();
    bad[40..48].fill(0);
    assert!(Overflow::decode(&bad, &f).is_err());
    let mut bad = good.clone();
    bad[HEADER + 4] = 0x80;
    assert!(Overflow::decode(&bad, &f).is_err());
    let mut bad = good.clone();
    bad[HEADER + 8..HEADER + 12].fill(0);
    assert!(Overflow::decode(&bad, &f).is_err());
    let mut bad = good.clone();
    bad[HEADER + 12..HEADER + 14].copy_from_slice(&10001u16.to_le_bytes());
    assert!(Overflow::decode(&bad, &f).is_err());
    let mut bad = good.clone();
    bad[HEADER + 16..HEADER + 18].copy_from_slice(&1u16.to_le_bytes());
    assert!(
        Overflow::decode(&bad, &f).is_err(),
        "nonmember cannot retain components"
    );
    let mut bad = good.clone();
    bad[HEADER..HEADER + 4].copy_from_slice(&ids[0].to_le_bytes());
    assert!(Overflow::decode(&bad, &f).is_err(), "cross-lane duplicate");
    let mut bad = good.clone();
    bad.copy_within(HEADER..HEADER + ROW, HEADER + ROW);
    assert!(Overflow::decode(&bad, &f).is_err());
    let mut bad = good.clone();
    let first = good[HEADER..HEADER + ROW].to_vec();
    bad.copy_within(HEADER + ROW..HEADER + 2 * ROW, HEADER);
    bad[HEADER + ROW..HEADER + 2 * ROW].copy_from_slice(&first);
    assert!(Overflow::decode(&bad, &f).is_err());
    assert!(x.validate(&f, true, 8, 9, &ids[..128], 0x7f).is_err());
    assert!(x.validate(&f, false, 7, 9, &ids[..128], 0x7f).is_err());
    assert!(x.validate(&f, true, 7, 9, &ids[..127], 0x7f).is_err());
    assert!(x.validate(&f, true, 7, 9, &ids[..129], 0x7f).is_err());
    let mut repeated = ids[..128].to_vec();
    repeated[127] = repeated[126];
    assert!(x.validate(&f, true, 7, 9, &repeated, 0x7f).is_err());
    assert!(x.validate(&f, true, 7, 9, &ids[..128], 0x7e).is_err());
    let mut mismatch = f;
    mismatch.scene = 8;
    assert!(x.checked_view(&mismatch).is_err());
    let mut duplicate = f;
    duplicate.entries[0].target = ids[11];
    duplicate.canonicalize();
    assert!(x.checked_view(&duplicate).is_err());
    let mut y = x.clone();
    let before = (mismatch, y.clone());
    assert!(y.tick(&mut mismatch).is_err());
    assert_eq!((mismatch, y), before);
    // Unused zero records preserve the original legal zero-world field path.
    let empty = Overflow::default();
    assert_eq!(
        Overflow::decode(&vec![0; RECORD_SIZE], &Field::default()).unwrap(),
        empty
    );
    assert_eq!(x.encode(&f).unwrap(), good);
}

#[test]
fn env_overflow_allocation_requires_nonzero_world_and_zero_score_membership_survives_decay() {
    let ids = ids();
    let mut f = Field::default();
    let mut x = Overflow::default();
    for id in &ids[..11] {
        x.claim(&mut f, *id, 0, 0, 0, 0, 0).unwrap();
    }
    let before = (f, x.clone());
    assert!(x.claim(&mut f, ids[11], 0, 0, 0, 0, 0).is_err());
    assert_eq!((f, x.clone()), before);
    x.clear(&mut f).unwrap();
    for id in &ids[..12] {
        x.claim(&mut f, *id, 6, 0, 1, 7, 9).unwrap();
    }
    let ranks = x.checked_view(&f).unwrap().row(ids[11]).unwrap().ranks;
    x.tick(&mut f).unwrap();
    assert_eq!(x.checked_view(&f).unwrap().entry(ids[11], 6), Some((0, 0)));
    assert_eq!(x.checked_view(&f).unwrap().victim(ids[11], 1 << 6), Some(6));
    assert_eq!(
        x.checked_view(&f).unwrap().row(ids[11]).unwrap().ranks,
        ranks
    );
    let legacy_before = f.encode();
    x.retain_targets(&mut f, &ids[..11]).unwrap();
    assert!(x.is_empty() && x.used());
    assert_eq!(f.encode(), legacy_before);
    let mut bad = x.encode(&f).unwrap();
    bad[HEADER] = 1;
    assert!(
        Overflow::decode(&bad, &f).is_err(),
        "used-empty trailing rows are zero"
    );
}
