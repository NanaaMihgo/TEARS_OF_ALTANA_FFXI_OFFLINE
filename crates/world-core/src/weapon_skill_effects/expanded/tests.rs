use super::*;
fn context() -> Context {
    let c = crate::jobs::Career::start_campaign_encounters(
        crate::jobs::Job::Warrior,
        crate::campaign::Campaign::SanDoria,
    )
    .unwrap();
    let mut bag = crate::inventory::Bag::default();
    bag.enable_loadout(c, crate::journey::Journey::Available)
        .unwrap();
    let mut skills = crate::melee_skills::State::default();
    skills.adopt(c, [0; 4]).unwrap();
    skills.adopt_extension(c, true).unwrap();
    let mut attrs = crate::attributes::Context::default();
    attrs.adopt(c, bag, true).unwrap();
    let mut physical = crate::physical::Context::default();
    physical.adopt(c, attrs, skills, true).unwrap();
    let mut context = Context::default();
    context.adopt(c, physical, skills, true).unwrap();
    context
}
// Capacity coverage uses actual catalog identities, not a claim that these
// actors coexist in one playable area or that Shield Break has been earned.
fn ids() -> Vec<u32> {
    let mut ids: Vec<_> = include_str!("../../../content/campaign/enemies.txt")
        .lines()
        .filter_map(|l| {
            let mut w = l.split_whitespace();
            if w.next()? != "spawn" {
                return None;
            }
            w.next()?;
            u32::from_str_radix(w.next()?.strip_prefix("0x")?, 16).ok()
        })
        .collect();
    ids.sort_unstable();
    ids.dedup();
    assert!(ids.len() > 128);
    ids
}
fn filled() -> (Field, Overflow, Vec<u32>) {
    let ids = ids();
    let mut f = Field::default();
    let mut o = Overflow::default();
    for id in &ids[..128] {
        assert!(o.apply(&mut f, *id, 100, 7, 9).unwrap());
    }
    (f, o, ids)
}
#[test]
fn expanded_ws_all128_exact_expiry_cold_cow_and_129th_rollback() {
    let (mut f, mut o, ids) = filled();
    o.validate(&f, context(), 7, 9, &ids[..128]).unwrap();
    let retained = o.clone();
    let old = f;
    assert!(o.apply(&mut f, ids[128], 100, 7, 9).is_err());
    assert_eq!(f, old);
    assert_eq!(o, retained);
    assert!(o.apply(&mut f, ids[127], 101, 7, 9).unwrap());
    assert_eq!(retained.remaining(&old, ids[127]), 100);
    let b = o.encode(&f).unwrap();
    let mut cold = Overflow::decode(&b, &f).unwrap();
    let mut cold_f = f;
    for _ in 0..100 {
        o.tick(&mut f).unwrap();
        cold.tick(&mut cold_f).unwrap();
    }
    assert_eq!((f, &o), (cold_f, &cold));
    assert!(f.is_empty());
    assert_eq!(o.count(), 1);
    assert_eq!(o.remaining(&f, ids[127]), 1);
    o.tick(&mut f).unwrap();
    assert!(o.used());
    assert_eq!(o.count(), 0);
    assert_ne!(o.encode(&f).unwrap(), vec![0; RECORD_SIZE]);
    assert_eq!(Overflow::decode(&o.encode(&f).unwrap(), &f).unwrap(), o);
    let prior = o.clone();
    assert!(o.apply(&mut f, ids[0], 1, 8, 9).is_err());
    assert_eq!(o, prior);
    o.clear(&mut f);
    assert_eq!(o.encode(&f).unwrap(), vec![0; RECORD_SIZE]);
}
#[test]
fn expanded_ws_legacy_parity_and_overflow_never_migrates_into_holes() {
    let ids = ids();
    let mut old = Field::default();
    let mut f = Field::default();
    let mut o = Overflow::default();
    for id in &ids[..12] {
        assert_eq!(old.apply(*id, 200, 7, 9), o.apply(&mut f, *id, 200, 7, 9));
    }
    old.tick();
    o.tick(&mut f).unwrap();
    assert_eq!(f.encode(), old.encode());
    assert_eq!(o.encode(&f).unwrap(), vec![0; RECORD_SIZE]);
    o.apply(&mut f, ids[12], 200, 7, 9).unwrap();
    o.remove(&mut f, ids[0]).unwrap();
    let bytes = f.encode();
    assert!(o.apply(&mut f, ids[12], 201, 7, 9).unwrap());
    assert_eq!(f.encode(), bytes);
    assert_eq!(o.count(), 1);
    assert_eq!(o.evasion_down(&f, ids[12]), 40);
    assert!(!o.apply(&mut f, ids[12], 200, 7, 9).unwrap());
    o.retain(&mut f, &[ids[12]]).unwrap();
    assert!(f.is_empty());
    assert_eq!(o.count(), 1);
    o.remove(&mut f, ids[12]).unwrap();
    assert_eq!(o.evasion_down(&f, ids[12]), 0);
}
#[test]
fn expanded_ws_rejects_corrupt_codecs_and_complete_context() {
    let (f, o, ids) = filled();
    let b = o.encode(&f).unwrap();
    for at in [0, 8, 16, 40, 70] {
        let mut bad = b.clone();
        bad[at] ^= 1;
        assert!(Overflow::decode(&bad, &f).is_err(), "{at}");
    }
    assert!(Overflow::decode(&b[..b.len() - 1], &f).is_err());
    let mut duplicate = b.clone();
    duplicate[64..68].copy_from_slice(&ids[0].to_le_bytes());
    assert!(Overflow::decode(&duplicate, &f).is_err());
    let mut orphan = b.clone();
    orphan[68..70].fill(0);
    assert!(Overflow::decode(&orphan, &f).is_err());
    assert!(o
        .validate(&f, Context::default(), 7, 9, &ids[..128])
        .is_err());
    assert!(o.validate(&f, context(), 8, 9, &ids[..128]).is_err());
    assert!(o.validate(&f, context(), 7, 9, &ids[..127]).is_err());
    assert!(o.validate(&f, context(), 7, 9, &ids[..129]).is_err());
    let mut repeated = ids[..128].to_vec();
    repeated[127] = repeated[0];
    assert!(o.validate(&f, context(), 7, 9, &repeated).is_err());
}
#[test]
fn expanded_ws_cross_lane_duplicate_and_invalid_mutation_are_atomic() {
    let (mut f, mut o, ids) = filled();
    let before = (f, o.clone());
    for (id, ticks, scene) in [
        (0, 10, 7),
        (ids[127], 0, 7),
        (ids[127], MAX_TICKS + 1, 7),
        (ids[127], 200, 8),
    ] {
        assert!(o.apply(&mut f, id, ticks, scene, 9).is_err());
        assert_eq!((f, &o), (before.0, &before.1));
    }
    Arc::make_mut(&mut o.data).rows[0].target = ids[0];
    let bad = (f, o.clone());
    assert!(o.tick(&mut f).is_err());
    assert_eq!((f, &o), (bad.0, &bad.1));
    assert!(o.remove(&mut f, ids[0]).is_err());
    assert_eq!((f, &o), (bad.0, &bad.1));
}
