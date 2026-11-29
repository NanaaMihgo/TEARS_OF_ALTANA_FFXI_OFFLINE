use super::*;
use crate::pets::{Admission, Benefit, Kind, Status, Target};
use crate::spellbook::Spell;

fn ids() -> Vec<u32> {
    let mut ids: Vec<_> = include_str!("../../../content/campaign/enemies.txt")
        .lines()
        .filter_map(|line| {
            let mut w = line.split_whitespace();
            if w.next()? != "spawn" {
                return None;
            }
            w.next()?;
            u32::from_str_radix(w.next()?.strip_prefix("0x")?, 16).ok()
        })
        .collect();
    ids.sort_unstable();
    ids.dedup();
    assert!(ids.len() > 129);
    ids
}
fn field() -> Field {
    let mut f = Field::default();
    assert!(f
        .player
        .admit(Admission::called(Owner::Player, 3, 25, 7, 9).unwrap())
        .unwrap());
    assert!(f.player.place(7, 9, glam::Vec3::new(1., 0., 2.), 0.));
    assert!(f
        .hostile
        .admit(Admission::called(Owner::Hostile(ids()[0]), 2, 25, 7, 9).unwrap())
        .unwrap());
    assert!(f.hostile.place(7, 9, glam::Vec3::new(2., 0., 3.), 0.));
    f.validate_record().unwrap();
    f
}
fn context<'a>(natives: &'a [u32], paid: &'a [(u32, u16, u16)]) -> Context<'a> {
    Context {
        enabled: true,
        scene: 7,
        population: 9,
        natives,
        paid,
        friendly_mask: 0x7f,
    }
}
fn full() -> (Field, Overflow, Vec<u32>) {
    let ids = ids();
    let mut f = field();
    let mut x = Overflow::default();
    // Actual catalog IDs qualify storage/channel capacity. No loaded128-body
    // world,128 native caster definitions or earned acquisition is asserted.
    for side in [Side::Player, Side::Hostile] {
        for id in &ids[..128] {
            x.enmity_claim(&mut f, side, *id, 1, 200).unwrap();
        }
    }
    let player = f.player.recipient().unwrap();
    let hostile = f.hostile.recipient().unwrap();
    for id in &ids[..128] {
        x.bind_cast(&mut f, *id, 1, 3, player, (7, 9)).unwrap();
    }
    for (id, spell) in [
        (PET_SPELL, 1),
        (PET_PROJECTILE, 1),
        (PET_DARK, 1),
        (PLAYER_MELEE, u16::MAX),
    ] {
        x.bind_cast(&mut f, id, spell, 3, hostile, (7, 9)).unwrap();
    }
    assert_eq!(x.hate_count(Side::Player), 117);
    assert_eq!(x.hate_count(Side::Hostile), 117);
    assert_eq!(x.cast_count(), 124);
    (f, x, ids)
}

#[test]
fn pet_expanded_legacy_parity_preserves_wyv1_full_bytes_resources_and_one_real_tick() {
    let ids = ids();
    let mut f = field();
    f.player.award_wyvern_xp(400);
    f.player.receive_damage(20);
    assert!(f.player.pay_clock(0, 300));
    f.player.grant_tp(400);
    assert!(f.player.apply_benefit(Benefit {
        spell: Some(Spell::RegenII),
        remaining: crate::support_magic::duration(Spell::RegenII),
        pool: 0
    }));
    assert!(f.player.apply_benefit(Benefit {
        spell: Some(Spell::Stoneskin),
        remaining: u32::from(crate::stoneskin::DURATION),
        pool: 37
    }));
    assert!(f
        .player
        .begin_action(1, Target::Enemy(ids[0]), 45, 240, 0, 100));
    let mut expected = f;
    let mut x = Overflow::default();
    expected.player.enmity_claim(ids[0], 0, 0).unwrap();
    x.enmity_claim(&mut f, Side::Player, ids[0], 0, 0).unwrap();
    assert_eq!(
        x.checked_view(&f)
            .unwrap()
            .enmity_entry(Side::Player, ids[0]),
        Some((0, 0))
    );
    assert!(!expected.player.set_enmity(ids[0], 0, 0).unwrap());
    assert!(!x.set_enmity(&mut f, Side::Player, ids[0], 0, 0).unwrap());
    assert_eq!(
        x.checked_view(&f)
            .unwrap()
            .enmity_entry(Side::Player, ids[0]),
        None
    );
    for side in [Side::Player, Side::Hostile] {
        pet_mut(&mut expected, side)
            .enmity_damage(ids[1], 10)
            .unwrap();
        x.enmity_damage(&mut f, side, ids[1], 10).unwrap();
        assert_eq!(
            x.checked_view(&f).unwrap().enmity_entry(side, ids[1]),
            Some((20, 60))
        );
        pet_mut(&mut expected, side).enmity_hurt(ids[1], 1);
        x.enmity_hurt(&mut f, side, ids[1], 1).unwrap();
    }
    let recipient = f.player.recipient().unwrap();
    expected.bind_cast(ids[2], 1, 0, recipient).unwrap();
    x.bind_cast(&mut f, ids[2], 1, 0, recipient, (7, 9))
        .unwrap();
    assert_eq!(expected.encode(), f.encode());
    assert!(!x.used());
    let ticks = [expected.player.tick(), expected.hostile.tick()];
    let result = x.tick(&mut f).unwrap();
    assert_eq!(result.ticks, ticks);
    assert_eq!(result.post_tick, [expected.player, expected.hostile]);
    assert_eq!(
        result.pre_recipients,
        [Some(recipient), expected.hostile.recipient()]
    );
    assert!(result.settlement.cancelled.is_empty());
    assert_eq!(result.settlement.leases, [None; 2]);
    assert_eq!(
        f.encode(),
        expected.encode(),
        "WYV1 padding, Regen phase and all paid clocks remain exact"
    );
    assert_eq!(f.player.wyvern_xp(), 400);
    assert_eq!(f.player.recast(0), 299);
    assert!(expected.advance_cast(ids[2], 1, 1));
    assert!(x.advance_cast(&mut f, ids[2], 1, 1).unwrap());
    let removed = x.clear_cast(&mut f, ids[2]).unwrap().unwrap();
    assert_eq!(removed.elapsed, 1);
    assert!(expected.clear_cast(ids[2]));
    expected.arrive_local();
    let settlement = x.arrive_local(&mut f).unwrap();
    assert_eq!(f.encode(), expected.encode());
    assert!(settlement.leases[0].is_some());
    assert!(settlement.leases[1].is_some());
    assert!(!x.used());
    assert_eq!(x.encode(&f).unwrap(), vec![0; RECORD_SIZE]);
}

#[test]
fn pet_expanded_both128_hate_and132_casters_are_atomic_stable_across_holes_cow_and_codec() {
    let (mut f, mut x, ids) = full();
    let paid: Vec<_> = x
        .checked_view(&f)
        .unwrap()
        .cast_bindings()
        .map(|e| (e.caster, e.spell, e.elapsed))
        .collect();
    assert_eq!(paid.len(), 132);
    x.validate(&f, context(&ids[..128], &paid)).unwrap();
    for side in [Side::Player, Side::Hostile] {
        assert!(x.set_enmity(&mut f, side, ids[11], 0, 0).unwrap());
        x.enmity_claim(&mut f, side, ids[11], 0, 0).unwrap();
        assert_eq!(
            x.checked_view(&f).unwrap().enmity_entry(side, ids[11]),
            Some((0, 0))
        );
        assert!(!x.set_enmity(&mut f, side, ids[11], 0, 0).unwrap());
        assert_eq!(
            x.checked_view(&f).unwrap().enmity_entry(side, ids[11]),
            None,
            "false result still removes an actual zero-score row"
        );
        x.enmity_claim(&mut f, side, ids[11], 100, 200).unwrap();
        let loss = (1800 / u32::from(pet(&f, side).caps().hp)) as u16;
        x.enmity_hurt(&mut f, side, ids[11], 1).unwrap();
        assert_eq!(
            x.checked_view(&f).unwrap().enmity_entry(side, ids[11]),
            Some((100 - loss, 200))
        );
        x.set_enmity(&mut f, side, ids[11], 1, 200).unwrap();
        assert_eq!(
            x.checked_view(&f).unwrap().enmity_targets(side).count(),
            128
        );
        let before = (f, x.clone());
        assert!(x.enmity_claim(&mut f, side, ids[128], 1, 0).is_err());
        assert_eq!((f, x.clone()), before);
        assert!(x.enmity_space(&f, side, ids[128]).is_err());
        assert_eq!(x.enmity_space(&f, side, ids[11]).unwrap(), (9999, 9800));
        assert!(x.set_enmity(&mut f, side, ids[0], 0, 0).unwrap());
        let old = f.encode();
        x.enmity_claim(&mut f, side, ids[11], 2, 3).unwrap();
        assert_eq!(
            f.encode(),
            old,
            "occupied overflow hate never moves into a legacy hole"
        );
        let old = x.encode(&f).unwrap();
        x.enmity_claim(&mut f, side, ids[0], 1, 200).unwrap();
        assert_eq!(x.encode(&f).unwrap(), old);
        assert_eq!(
            x.checked_view(&f).unwrap().enmity_targets(side).count(),
            128
        );
    }
    let player = f.player.recipient().unwrap();
    let before = (f, x.clone());
    assert!(x.bind_cast(&mut f, ids[128], 1, 0, player, (7, 9)).is_err());
    assert_eq!((f, x.clone()), before);
    assert!(x.bind_cast(&mut f, ids[8], 2, 4, player, (7, 9)).is_err());
    assert_eq!((f, x.clone()), before);
    assert!(x.bind_cast(&mut f, ids[8], 1, 2, player, (7, 9)).is_err());
    assert_eq!((f, x.clone()), before);
    let hostile = f.hostile.recipient().unwrap();
    assert!(x.bind_cast(&mut f, ids[8], 1, 4, hostile, (7, 9)).is_err());
    assert_eq!((f, x.clone()), before);
    let token = x.clear_cast(&mut f, ids[0]).unwrap().unwrap();
    assert_eq!(token.recipient, player);
    let old = f.encode();
    assert!(x.advance_cast(&mut f, ids[8], 1, 4).unwrap());
    assert_eq!(f.encode(), old);
    let old = x.encode(&f).unwrap();
    x.bind_cast(&mut f, ids[0], 1, 3, player, (7, 9)).unwrap();
    assert_eq!(x.encode(&f).unwrap(), old);
    assert_eq!(x.checked_view(&f).unwrap().cast_bindings().count(), 132);
    let original = x.clone();
    let saved = x.encode(&f).unwrap();
    assert!(Arc::ptr_eq(&original.data, &x.data));
    x.enmity_damage(&mut f, Side::Player, ids[11], 1).unwrap();
    assert!(!Arc::ptr_eq(&original.data, &x.data));
    assert_eq!(original.encode(&f).unwrap(), saved);
    assert_eq!(saved.len(), 5408);
    let cold_f = Field::decode(&f.encode()).unwrap();
    assert_eq!(
        Overflow::decode(&x.encode(&f).unwrap(), &cold_f).unwrap(),
        x
    );
    assert!(core::mem::size_of::<Overflow>() <= 2 * core::mem::size_of::<usize>());
}

#[test]
fn pet_expanded_real_paid_melee_clock_and_two_generations_retire_without_inheritance() {
    let ids = ids();
    let mut f = field();
    let mut x = Overflow::default();
    for side in [Side::Player, Side::Hostile] {
        for id in &ids[..12] {
            x.enmity_claim(&mut f, side, *id, 1, 2).unwrap();
        }
    }
    let c = crate::jobs::Career::start_campaign_encounters(
        crate::jobs::Job::Warrior,
        crate::campaign::Campaign::SanDoria,
    )
    .unwrap();
    let mut swing = crate::practice::Round::for_career(
        crate::practice::Opponent::Area(ids[0]),
        crate::resources::caps(c).hp,
        c,
    )
    .unwrap();
    assert!(swing.attack_with_timing(20, 60));
    let recipient = f.hostile.recipient().unwrap();
    x.bind_cast(
        &mut f,
        PLAYER_MELEE,
        u16::MAX,
        swing.player_swing.unwrap(),
        recipient,
        (7, 9),
    )
    .unwrap();
    let paid = [(PLAYER_MELEE, u16::MAX, swing.player_swing.unwrap())];
    x.validate(&f, context(&ids[..12], &paid)).unwrap();
    swing.tick_events_with_enemy_recovery(false, false, crate::campaign_timing::enemy_recovery(c));
    let proof = [(PLAYER_MELEE, u16::MAX, swing.player_swing.unwrap())];
    assert!(
        x.validate(&f, context(&ids[..12], &proof)).is_err(),
        "restore requires exact paid elapsed"
    );
    assert!(
        x.retain_casts(&mut f, &proof).unwrap().is_empty(),
        "retention accepts independently advanced actual clock"
    );
    assert!(x
        .advance_cast(&mut f, PLAYER_MELEE, u16::MAX, proof[0].2)
        .unwrap());
    x.validate(&f, context(&ids[..12], &proof)).unwrap();
    assert!(!x.advance_cast(&mut f, PLAYER_MELEE, u16::MAX, 0).unwrap());
    assert!(f.hostile.pay_clock(0, 300));
    let generation = f.hostile.generation();
    let out = x.retire(&mut f, Side::Hostile).unwrap();
    assert_eq!(out.leases[1].unwrap().generation, generation);
    assert_eq!(out.cancelled.len(), 1);
    assert_eq!(out.cancelled[0].caster, PLAYER_MELEE);
    assert_eq!(f.hostile.generation(), generation);
    assert_eq!(f.hostile.recast(0), 300);
    assert!(!f.hostile.present());
    assert_eq!(x.hate_count(Side::Hostile), 0);
    assert_eq!(x.data.lives[1], None);
    let cold_f = Field::decode(&f.encode()).unwrap();
    assert_eq!(
        Overflow::decode(&x.encode(&f).unwrap(), &cold_f).unwrap(),
        x,
        "retired hostile has no unverifiable owner header"
    );
    assert!(f
        .hostile
        .admit(Admission::called(Owner::Hostile(ids[0]), 2, 25, 7, 9).unwrap())
        .unwrap());
    f.hostile.place(7, 9, glam::Vec3::new(2., 0., 3.), 0.);
    assert_eq!(f.hostile.generation(), generation + 1);
    assert_eq!(
        x.checked_view(&f)
            .unwrap()
            .enmity_entry(Side::Hostile, ids[11]),
        None
    );
    let old = f.player.recipient().unwrap();
    for id in &ids[..9] {
        x.bind_cast(&mut f, *id, 1, 0, old, (7, 9)).unwrap();
    }
    f.hostile.enmity_recipient(old, 12, 13).unwrap();
    // A trusted actual new admission changes the existing generation. The
    // explicit reconciler returns every stale old8+overflow link for real
    // channel cancellation; this domain cannot perform those outside actions.
    f.player.retire();
    assert!(f
        .player
        .admit(Admission::called(Owner::Player, 3, 25, 7, 9).unwrap())
        .unwrap());
    f.player.place(7, 9, glam::Vec3::new(1., 0., 2.), 0.);
    assert!(x.checked_view(&f).is_err());
    let out = x.reconcile(&mut f).unwrap();
    assert_eq!(out.cancelled.len(), 9);
    assert!(out.cancelled.iter().all(|e| e.recipient == old));
    assert!(f.cast_bindings().next().is_none());
    assert_eq!(x.cast_count(), 0);
    assert_eq!(x.hate_count(Side::Player), 0);
    assert_eq!(f.hostile.recipient_entry(old), None);
    assert_eq!(x.data.lives[0].unwrap().generation, f.player.generation());
    x.checked_view(&f).unwrap();
    let current_player = f.player.recipient().unwrap();
    x.bind_cast(&mut f, ids[0], 1, 0, current_player, (7, 9))
        .unwrap();
    let mut expected = f;
    expected.arrive_local();
    let out = x.arrive_local(&mut f).unwrap();
    assert_eq!(f, expected);
    assert_eq!(out.cancelled.len(), 1);
    assert!(x.used() && x.is_empty());
    assert_eq!(x.world(), None);
    assert_eq!(x.data.lives, [None; 2]);
    let bytes = x.encode(&f).unwrap();
    assert_eq!(super::super::get16(&bytes, 18), 1);
    assert_eq!(Overflow::decode(&bytes, &f).unwrap(), x);
    assert!(bytes[20..32].iter().all(|b| *b == 0));
    assert!(bytes[40..].iter().all(|b| *b == 0));
}

#[test]
fn pet_expanded_expiry_and_periodic_damage_return_post_clock_evidence_and_actual_lease_hp() {
    let ids = ids();
    let def = crate::enemies::builtin().unwrap().actor(ids[0]).unwrap();
    for hp in [1, def.hp] {
        let mut f = field();
        f.hostile = State::default();
        f.hostile
            .admit(Admission::called(Owner::Hostile(ids[20]), 2, 25, 7, 9).unwrap())
            .unwrap();
        f.hostile.place(7, 9, glam::Vec3::new(2., 0., 3.), 0.);
        f.player = State::default();
        assert!(f
            .player
            .admit(Admission {
                owner: Owner::Player,
                kind: Kind::Charmed,
                profile: crate::pets::profile(1).unwrap().reference,
                level: def.level,
                hp,
                mp: 0,
                tp: 200,
                scene: 7,
                population: 9,
                source_actor: ids[0],
                native: Some(def.reference),
                lifetime: 180,
                position: glam::Vec3::new(1., 0., 2.),
                heading: 0.,
                placed: true
            })
            .unwrap());
        assert!(f.player.apply_status(Status::Poison, 180, 2));
        assert!(f.player.pay_clock(0, 300));
        assert!(f
            .player
            .begin_action(1, Target::Enemy(ids[1]), 300, 240, 0, 100));
        let recipient = f.player.recipient().unwrap();
        let generation = f.player.generation();
        let mut x = Overflow::default();
        for id in &ids[1..13] {
            x.enmity_claim(&mut f, Side::Player, *id, 1, 300).unwrap();
        }
        for id in &ids[1..10] {
            x.bind_cast(&mut f, *id, 1, 0, recipient, (7, 9)).unwrap();
        }
        for _ in 0..179 {
            let out = x.tick(&mut f).unwrap();
            assert!(!out.ticks[0].expired);
            assert!(out.settlement.leases[0].is_none());
            assert!(out.settlement.cancelled.is_empty());
        }
        let cold_f = Field::decode(&f.encode()).unwrap();
        let mut cold = Overflow::decode(&x.encode(&f).unwrap(), &cold_f).unwrap();
        let mut cold_f = cold_f;
        let result = x.tick(&mut f).unwrap();
        let cold_result = cold.tick(&mut cold_f).unwrap();
        assert_eq!(cold_result, result);
        assert_eq!(cold, x);
        assert_eq!(cold_f, f);
        assert!(result.ticks[0].expired);
        assert_eq!(result.ticks[0].poison, hp.min(2));
        assert_eq!(result.ticks[0].died, hp <= 2);
        assert_eq!(result.pre_recipients[0], Some(recipient));
        assert_eq!(result.post_tick[0].generation(), generation);
        assert_eq!(result.post_tick[0].hp(), hp.saturating_sub(2));
        assert_eq!(result.post_tick[0].lifetime(), 0);
        assert_eq!(result.post_tick[0].recast(0), 120);
        let lease = result.settlement.leases[0].unwrap();
        assert_eq!(lease.actor, ids[0]);
        assert_eq!(lease.native, Some(def.reference));
        assert_eq!(lease.hp, hp.saturating_sub(2));
        assert_eq!(result.settlement.cancelled.len(), 9);
        assert!(result
            .settlement
            .cancelled
            .iter()
            .all(|e| e.recipient == recipient));
        assert!(!f.player.present());
        assert_eq!(f.player.generation(), generation);
        assert_eq!(f.player.recast(0), 120);
        assert_eq!(x.hate_count(Side::Player), 0);
        assert_eq!(
            f.hostile, result.post_tick[1],
            "the other actual State ticks once and is not retired"
        );
        f.validate_record().unwrap();
        x.encode(&f).unwrap();
        // No native body/HP return is performed here. Publication still owes
        // this exact Lease and actual channel cancellations to outer adapters.
    }
}

#[test]
fn pet_expanded_codec_context_and_lifecycle_refusals_are_canonical_and_atomic() {
    let (f, x, ids) = full();
    let good = x.encode(&f).unwrap();
    let paid: Vec<_> = x
        .checked_view(&f)
        .unwrap()
        .cast_bindings()
        .map(|e| (e.caster, e.spell, e.elapsed))
        .collect();
    assert_eq!(Overflow::decode(&good, &f).unwrap(), x);
    assert!(Overflow::decode(&good[..good.len() - 1], &f).is_err());
    for at in [0, 8, 18, 32, 56, 63] {
        let mut bad = good.clone();
        bad[at] ^= 1;
        assert!(Overflow::decode(&bad, &f).is_err(), "byte{at}");
    }
    for at in [12, 14, 16] {
        let mut bad = good.clone();
        super::super::put16(&mut bad, at, 133);
        assert!(Overflow::decode(&bad, &f).is_err());
    }
    let mut bad = good.clone();
    super::super::put64(&mut bad, 40, 8);
    assert!(Overflow::decode(&bad, &f).is_err());
    let mut bad = good.clone();
    super::super::put32(&mut bad, 20, f.player.generation() + 1);
    assert!(Overflow::decode(&bad, &f).is_err());
    let mut bad = good.clone();
    super::super::put32(&mut bad, 28, ids[1]);
    assert!(Overflow::decode(&bad, &f).is_err());
    let mut bad = good.clone();
    super::super::put16(&mut bad, HEADER + 4, 10001);
    assert!(Overflow::decode(&bad, &f).is_err());
    let mut bad = good.clone();
    super::super::put32(&mut bad, HEADER, ids[0]);
    assert!(Overflow::decode(&bad, &f).is_err());
    let mut bad = good.clone();
    bad.copy_within(HEADER..HEADER + HATE_ROW, HEADER + HATE_ROW);
    assert!(Overflow::decode(&bad, &f).is_err());
    let mut bad = good.clone();
    super::super::put32(&mut bad, CASTS_AT, ids[0]);
    assert!(
        Overflow::decode(&bad, &f).is_err(),
        "cross-lane captured caster"
    );
    let mut bad = good.clone();
    bad[CASTS_AT + 8..CASTS_AT + 28].fill(0);
    assert!(Overflow::decode(&bad, &f).is_err());
    assert!(x
        .validate(
            &f,
            Context {
                enabled: false,
                ..context(&ids[..128], &paid)
            }
        )
        .is_err());
    assert!(x
        .validate(
            &f,
            Context {
                scene: 8,
                ..context(&ids[..128], &paid)
            }
        )
        .is_err());
    assert!(x.validate(&f, context(&ids[..127], &paid)).is_err());
    assert!(x.validate(&f, context(&ids[..129], &paid)).is_err());
    let mut wrong = paid.clone();
    wrong[9].2 += 1;
    assert!(x.validate(&f, context(&ids[..128], &wrong)).is_err());
    assert!(x
        .validate(
            &f,
            Context {
                friendly_mask: 0,
                ..context(&ids[..128], &paid)
            }
        )
        .is_err());
    let mut repeated = paid.clone();
    repeated.push(paid[0]);
    assert!(x.validate(&f, context(&ids[..128], &repeated)).is_err());
    let mut y = x.clone();
    let mut current = f;
    let before = (current, y.clone());
    let current_hostile = current.hostile.recipient().unwrap();
    assert!(y
        .bind_cast(&mut current, ids[8], 1, 4, current_hostile, (7, 9))
        .is_err());
    assert_eq!((current, y.clone()), before);
    current.player = State::default();
    let old = current;
    assert!(y
        .enmity_claim(&mut current, Side::Player, ids[11], 1, 1)
        .is_err());
    assert_eq!(current, old);
    assert_eq!(y, before.1);
    let mut retired = f;
    let mut y = x.clone();
    let leases = y.arrive(&mut retired).unwrap();
    assert_eq!(leases.cancelled.len(), 132);
    assert!(y.used() && y.is_empty());
    assert_eq!(y.world(), None);
    let mut bad = y.encode(&retired).unwrap();
    bad[HEADER] = 1;
    assert!(Overflow::decode(&bad, &retired).is_err());
}

#[test]
fn pet_expanded_arrival_history_has_an_explicit_empty_worldless_character_context() {
    let ids = ids();
    let mut f = field();
    let mut x = Overflow::default();
    for id in &ids[..12] {
        x.enmity_claim(&mut f, Side::Player, *id, 1, 2).unwrap();
    }
    x.arrive_local(&mut f).unwrap();
    let worldless = Context {
        enabled: true,
        scene: 0,
        population: 0,
        natives: &[],
        paid: &[],
        friendly_mask: 1,
    };
    assert!(x.used() && x.world().is_none());
    assert!(f.player.present() && !f.player.placed());
    x.validate(&f, worldless).unwrap();
    assert!(x
        .validate(
            &f,
            Context {
                scene: 7,
                ..worldless
            }
        )
        .is_err());
    assert!(x
        .validate(
            &f,
            Context {
                population: 9,
                ..worldless
            }
        )
        .is_err());
    assert!(x
        .validate(
            &f,
            Context {
                enabled: false,
                ..worldless
            }
        )
        .is_err());
    assert!(x
        .validate(
            &f,
            Context {
                natives: &ids[..1],
                ..worldless
            }
        )
        .is_err());
    let paid = [(PLAYER_MELEE, u16::MAX, 0)];
    assert!(x
        .validate(
            &f,
            Context {
                paid: &paid,
                ..worldless
            }
        )
        .is_err());
    let mut placed = f;
    assert!(placed.player.place(7, 9, glam::Vec3::new(1., 0., 2.), 0.));
    assert!(x.validate(&placed, worldless).is_err());
    let cold =
        Overflow::decode(&x.encode(&f).unwrap(), &Field::decode(&f.encode()).unwrap()).unwrap();
    cold.validate(&f, worldless).unwrap();
}
