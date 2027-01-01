use super::*;
use world_core::{
    battle::{EffectB, EffectBOrigin},
    fire_witness::Life,
};

fn receipt() -> Receipt {
    Receipt {
        action: 30,
        area: 40,
        source: Life {
            actor: 0,
            serial: 10,
        },
        target: Life {
            actor: 50,
            serial: 20,
        },
        paid_tick: 60,
        mp_paid: 9,
        phase: Phase::Result {
            tick: 120,
            amount: 8,
            hit: true,
            effect_b: None,
        },
    }
}
fn bound() -> Binding {
    Binding {
        tick: 125,
        scene: 2,
        receipt: receipt_digest(receipt()),
    }
}
fn resign(bytes: &mut [u8]) {
    let end = bytes.len() - DIGEST;
    let digest = asset_cache::external_decode::sha256(&bytes[..end]);
    bytes[end..].copy_from_slice(&digest);
}

#[test]
fn fire_aggregate_framing_refuses_truncation_oversize_extensions_and_corruption() {
    let bytes = encode(
        bound(),
        b"source-controller",
        b"target-controller",
        b"owned-effects",
        Some(b"fenced-worker-voices"),
    )
    .unwrap();
    let sections = decode(&bytes, bound()).unwrap();
    assert_eq!(sections.source, b"source-controller");
    assert_eq!(sections.target, b"target-controller");
    assert_eq!(sections.effects, b"owned-effects");
    assert_eq!(sections.voices, Some(b"fenced-worker-voices".as_slice()));
    for end in 0..bytes.len() {
        assert!(decode(&bytes[..end], bound()).is_err(), "prefix {end}");
    }
    for at in 0..bytes.len() {
        let mut changed = bytes.clone();
        changed[at] ^= 1;
        assert!(decode(&changed, bound()).is_err(), "byte {at}");
    }
    for at in [56, 60, 64] {
        for length in [0, u32::MAX] {
            let mut changed = bytes.clone();
            changed[at..at + 4].copy_from_slice(&length.to_le_bytes());
            resign(&mut changed);
            assert!(decode(&changed, bound()).is_err());
        }
    }
    let mut changed = bytes.clone();
    changed[72] = 1;
    resign(&mut changed);
    assert!(decode(&changed, bound()).is_err());
    let mut changed = bytes.clone();
    changed.push(0);
    assert!(decode(&changed, bound()).is_err());
    assert!(checked_size([usize::MAX, 1, 1, 0]).is_err());
    assert!(checked_size([1, MAX_CONTROLLER + 1, 1, 0]).is_err());
    assert!(checked_size([MAX_CONTROLLER, MAX_CONTROLLER, MAX_BYTES, 0]).is_err());
    assert!(checked_size([1, 1, 1, MAX_VOICES + 1]).is_err());
    assert!(encode(bound(), &[], b"target", b"effects", None).is_err());
    assert!(encode(bound(), b"source", b"target", b"effects", Some(&[])).is_err());
}

#[test]
fn fire_aggregate_requires_exact_paid_action_phase_lives_and_host_clock() {
    let expected = bound();
    let bytes = encode(expected, b"source", b"target", b"effects", None).unwrap();
    assert!(decode(&bytes, expected).unwrap().voices.is_none());
    assert!(decode(
        &bytes,
        Binding {
            tick: expected.tick + 1,
            ..expected
        }
    )
    .is_err());
    assert!(decode(
        &bytes,
        Binding {
            scene: expected.scene + 1,
            ..expected
        }
    )
    .is_err());
    let base = receipt();
    let changed = [
        Receipt {
            action: base.action + 1,
            ..base
        },
        Receipt {
            area: base.area + 1,
            ..base
        },
        Receipt {
            source: Life {
                serial: base.source.serial + 1,
                ..base.source
            },
            ..base
        },
        Receipt {
            target: Life {
                serial: base.target.serial + 1,
                ..base.target
            },
            ..base
        },
        Receipt {
            target: Life {
                actor: base.target.actor + 1,
                ..base.target
            },
            ..base
        },
        Receipt {
            paid_tick: base.paid_tick + 1,
            ..base
        },
        Receipt {
            mp_paid: base.mp_paid + 1,
            ..base
        },
        Receipt {
            phase: Phase::Casting,
            ..base
        },
        Receipt {
            phase: Phase::Interrupted { tick: 120 },
            ..base
        },
        Receipt {
            phase: Phase::Result {
                tick: 121,
                amount: 8,
                hit: true,
                effect_b: None,
            },
            ..base
        },
        Receipt {
            phase: Phase::Result {
                tick: 120,
                amount: 9,
                hit: true,
                effect_b: None,
            },
            ..base
        },
        Receipt {
            phase: Phase::Result {
                tick: 120,
                amount: 8,
                hit: false,
                effect_b: None,
            },
            ..base
        },
    ];
    for receipt in changed {
        assert!(decode(
            &bytes,
            Binding {
                receipt: receipt_digest(receipt),
                ..expected
            }
        )
        .is_err());
    }
    let with_field = |origin| {
        receipt_digest(Receipt {
            phase: Phase::Result {
                tick: 120,
                amount: 8,
                hit: true,
                effect_b: Some(EffectB::new(0, origin).unwrap()),
            },
            ..base
        })
    };
    let native = with_field(EffectBOrigin::AcceptedNativeField);
    let authored = with_field(EffectBOrigin::EngineAuthored);
    assert_ne!(native, authored);
    assert_ne!(
        native, expected.receipt,
        "unknown differs from accepted zero"
    );
    let casting = Binding {
        receipt: receipt_digest(Receipt {
            phase: Phase::Casting,
            ..base
        }),
        ..expected
    };
    let cast = encode(casting, b"source", b"target", b"cast-effects", None).unwrap();
    assert!(decode(&cast, casting).is_ok());
    assert!(decode(&cast, expected).is_err());
}

fn pose() -> effects::ActorPose {
    effects::ActorPose {
        semantics: Some(effects::SemanticBinding {
            rig: asset_cache::action_effects::semantic::RigIdentity::Pc([1; 32]),
            points: std::sync::Arc::new(asset_cache::original_emote_particle::Point::root_table()),
        }),
        body_points: None,
        authored_stone_ordinary: false,
        reaction_state: None,
        reaction_control_holds: None,
        head_model: None,
        ranged: Default::default(),
        id: effects::ActorId::Player,
        race: 1,
        world: Mat4::IDENTITY,
        bones: vec![Mat4::IDENTITY],
        size: 1.,
        generation: 7,
    }
}
#[test]
fn fire_aggregate_capture_demands_actual_current_pose_and_semantic_identity() {
    let original = pose();
    assert!(frame_equal(&original, &original).unwrap());
    let mut changed = original.clone();
    changed.bones[0] = Mat4::from_translation(glam::Vec3::X);
    assert!(!frame_equal(&original, &changed).unwrap());
    let mut changed = original.clone();
    changed.world = Mat4::from_translation(glam::Vec3::Y);
    assert!(!frame_equal(&original, &changed).unwrap());
    let mut changed = original.clone();
    changed.generation += 1;
    assert!(!frame_equal(&original, &changed).unwrap());
    let mut changed = original.clone();
    changed.semantics.as_mut().unwrap().rig =
        asset_cache::action_effects::semantic::RigIdentity::Pc([2; 32]);
    assert!(!frame_equal(&original, &changed).unwrap());
    let mut changed = original.clone();
    changed.bones[0].x_axis.x = f32::NAN;
    assert!(frame_equal(&original, &changed).is_err());
    let mut changed = original.clone();
    changed.bones.resize(257, Mat4::IDENTITY);
    assert!(frame_equal(&original, &changed).is_err());
}
