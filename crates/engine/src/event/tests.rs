use std::collections::BTreeMap;
use std::sync::Arc;

use formats::event::{script, text, PLAYER_ACTOR};
use glam::Vec3;

use super::*;

#[test]
fn named_event_effect_requests_preserve_scope_endpoints_order_and_single_drain() {
    let mut code = vec![0];
    for (op, source, target, name) in [
        (0x2c, formats::event::OWNER_ACTOR, PLAYER_ACTOR, *b"omc5"),
        (
            0x2d,
            formats::event::OWNER_ACTOR,
            formats::event::OWNER_ACTOR,
            *b"ptc5",
        ),
        (0x2d, 0x010e6555, formats::event::OWNER_ACTOR, *b"bad0"),
    ] {
        code.push(op);
        code.extend(source.to_le_bytes());
        code.extend(target.to_le_bytes());
        code.extend(name);
    }
    code.push(0);
    let mut p = Player::start(
        data(vec![block(NPC, &[(0, 0xffff), (1, 77)], &[], &code)]),
        77,
        setup(),
    )
    .unwrap();
    p.step(1. / 60., &flat);
    let requests = p.drain_named_effects();
    assert_eq!(
        requests.len(),
        2,
        "unresolved actor must not dispatch stale work"
    );
    assert_eq!(
        (
            requests[0].scope,
            requests[0].source,
            requests[0].target,
            requests[0].name
        ),
        (NamedEffectScope::Actor, NPC, PLAYER_ACTOR, *b"omc5")
    );
    assert_eq!(
        (
            requests[1].scope,
            requests[1].source,
            requests[1].target,
            requests[1].name
        ),
        (NamedEffectScope::Area, NPC, NPC, *b"ptc5")
    );
    assert!(requests[0].serial < requests[1].serial);
    assert!(requests.iter().all(|r| r.tick.is_finite()));
    assert_eq!(
        p.actor(NPC).unwrap().motion,
        None,
        "named effect dispatch must not masquerade as a skeletal clip assignment"
    );
    assert!(p.drain_named_effects().is_empty());
    p.step(1. / 60., &flat);
    assert!(
        p.drain_named_effects().is_empty(),
        "redraw cannot replay a drained start"
    );
}

const NPC: u32 = 0x010E_6001;

#[test]
fn named_event_indexed_zero_length_sound_dispatches_without_changing_camera_scheduler() {
    let mut code = vec![0, 0x45];
    code.extend(0x8000u16.to_le_bytes()); // event provider index201 ->30905
    code.extend(PLAYER_ACTOR.to_le_bytes());
    code.extend(PLAYER_ACTOR.to_le_bytes());
    code.extend(*b"qstc");
    code.extend(0x8001u16.to_le_bytes()); // literal repeat operand0
    code.push(0);
    let mut p = Player::start(
        data(vec![block(NPC, &[(0, 0xffff), (1, 77)], &[201, 0], &code)]),
        77,
        setup(),
    )
    .unwrap();
    p.step(1. / 60., &flat);
    let requests = p.drain_named_effects();
    assert_eq!(requests.len(), 1);
    assert_eq!(
        requests[0].scope,
        NamedEffectScope::Indexed {
            file: 30905,
            repeat_operand: 0
        }
    );
    assert_eq!(
        (requests[0].source, requests[0].target, requests[0].name),
        (PLAYER_ACTOR, PLAYER_ACTOR, *b"qstc")
    );
    assert!(p.camera().is_none());
    p.step(1. / 60., &flat);
    assert!(p.drain_named_effects().is_empty());
}

#[test]
fn player_bank_op_7d_dispatches_main_on_the_player_without_waiting() {
    // SPEC-event-player-bank-7d: W + 5112, `main`, player -> player, no
    // wait/yield, no completion-delaying schedule. An invalid slot starts
    // nothing but still advances.
    let mut code = vec![0, 0x7D];
    code.extend(0x8000u16.to_le_bytes()); // constant 2 -> file 5114
    code.push(0x7D);
    code.extend(0x8001u16.to_le_bytes()); // constant -6000 -> no slot
    code.push(0x7D);
    code.extend(0x8002u16.to_le_bytes()); // constant 300: no op-45 remap
    code.push(0);
    let mut p = Player::start(
        data(vec![block(
            NPC,
            &[(0, 0xffff), (1, 77)],
            &[2, -6000, 300],
            &code,
        )]),
        77,
        setup(),
    )
    .unwrap();
    p.step(1. / 60., &flat);
    let requests = p.drain_named_effects();
    assert_eq!(requests.len(), 2);
    for (r, file) in requests.iter().zip([5114, 5412]) {
        assert_eq!(
            r.scope,
            NamedEffectScope::Indexed {
                file,
                repeat_operand: 0
            }
        );
        assert_eq!(
            (r.source, r.target, r.name),
            (PLAYER_ACTOR, PLAYER_ACTOR, *b"main")
        );
    }
    assert!(requests[0].serial < requests[1].serial);
    assert_eq!(
        p.player_bank_starts()
            .iter()
            .map(|s| s.file)
            .collect::<Vec<_>>(),
        [5114, 5412]
    );
    assert!(!p
        .notes()
        .iter()
        .any(|n| matches!(n, Note::Ignored(0x7D, _))));
    assert!(p.actor(PLAYER_ACTOR).unwrap().motion.is_none());
    assert!(p.camera().is_none());
    assert!(
        p.finished(),
        "nothing waits on a player bank start, so the event still completes"
    );
    assert!(p.drain_named_effects().is_empty());
}

#[test]
fn door_status_ops_write_the_owners_status_without_waiting() {
    // SPEC-event-door-status: 4C/4D/8E/8F set the running owner's event
    // animation status (8, 9, 0x2D, 0x2E), take no operand and never wait.
    let code = vec![0, 0x4C, 0x4D, 0x8E, 0x8F, 0];
    let mut p = Player::start(
        data(vec![block(NPC, &[(0, 0xffff), (1, 77)], &[], &code)]),
        77,
        setup(),
    )
    .unwrap();
    p.step(1. / 60., &flat);
    let writes = p.door_statuses();
    assert_eq!(
        writes
            .iter()
            .map(|w| (w.actor, w.status))
            .collect::<Vec<_>>(),
        [(NPC, 8), (NPC, 9), (NPC, 0x2D), (NPC, 0x2E)]
    );
    assert_eq!(
        writes.iter().map(|w| w.opens()).collect::<Vec<_>>(),
        [true, false, true, false]
    );
    assert!(writes.iter().all(|w| w.tick == writes[0].tick));
    assert!(!p
        .notes()
        .iter()
        .any(|n| matches!(n, Note::Ignored(0x4C | 0x4D | 0x8E | 0x8F, _))));
    assert!(p.finished(), "nothing waits on a door status write");
}

#[test]
fn actor_flag_ops_set_each_actors_presentation_flags_without_waiting() {
    // SPEC-event-actor-flags: 7C/81/86/92/94 take B@1 and actor A@2;
    // 84/96 act on the owner; 95 reads W@1 (here constant 0x8000 = 6, so
    // stance 6 & 3 = 2).
    let mut code = vec![0];
    for (op, b, actor) in [
        (0x81, 0, PLAYER_ACTOR),
        (0x7C, 0, formats::event::OWNER_ACTOR),
        (0x86, 3, formats::event::OWNER_ACTOR),
        (0x92, 1, PLAYER_ACTOR),
        (0x94, 2, formats::event::OWNER_ACTOR),
        (0x7C, 5, formats::event::OWNER_ACTOR),
    ] {
        code.extend([op, b]);
        code.extend(actor.to_le_bytes());
    }
    code.extend([0x84, 0x84, 0x95, 0x00, 0x80]);
    code.push(0);
    let mut p = Player::start(
        data(vec![block(NPC, &[(0, 0xffff), (1, 77)], &[6], &code)]),
        77,
        setup(),
    )
    .unwrap();
    assert_eq!(
        p.actor(NPC).unwrap().flags,
        ActorFlags::default(),
        "blinking and lip flap default on, the rest off"
    );
    p.step(1. / 60., &flat);
    let npc = p.actor(NPC).unwrap().flags;
    assert_eq!(
        npc,
        ActorFlags {
            blink: true,
            lip_flap: true,
            refresh_requests: 2,
            no_turn_steps: true,
            name_hidden: false,
            // 0x94 reads only B's lowest bit.
            always_animate: false,
            stance: Some(2),
        }
    );
    let player = p.actor(PLAYER_ACTOR).unwrap().flags;
    assert!(!player.blink && player.name_hidden && player.lip_flap);
    assert_eq!(p.hidden_names().collect::<Vec<_>>(), [PLAYER_ACTOR]);
    assert_eq!(
        p.actor_flag_writes()
            .iter()
            .map(|w| (w.op, w.actor, w.value))
            .collect::<Vec<_>>(),
        [
            (0x81, PLAYER_ACTOR, 0),
            (0x7C, NPC, 0),
            (0x86, NPC, 1),
            (0x92, PLAYER_ACTOR, 1),
            (0x94, NPC, 0),
            (0x7C, NPC, 1),
            (0x84, NPC, 1),
            (0x84, NPC, 1),
            (0x95, NPC, 2),
        ]
    );
    assert!(!p.notes().iter().any(|n| matches!(
        n,
        Note::Ignored(0x7C | 0x81 | 0x84 | 0x86 | 0x92 | 0x94 | 0x95 | 0x96, _)
    )));
    assert!(p.finished(), "nothing waits on an actor flag write");
}

#[test]
fn stance_clear_and_unresolved_flag_actors() {
    // 0x96 clears the owner's stance override; a flag write naming no
    // participant changes nothing and is not recorded.
    let mut code = vec![0, 0x95, 0x00, 0x80, 0x96, 0x92, 1];
    code.extend(0x0101_0101u32.to_le_bytes());
    code.push(0);
    let mut p = Player::start(
        data(vec![block(NPC, &[(0, 0xffff), (1, 77)], &[1], &code)]),
        77,
        setup(),
    )
    .unwrap();
    p.step(1. / 60., &flat);
    assert_eq!(p.actor(NPC).unwrap().flags.stance, None);
    assert_eq!(
        p.actor_flag_writes()
            .iter()
            .map(|w| (w.op, w.value))
            .collect::<Vec<_>>(),
        [(0x95, 1), (0x96, -1)]
    );
    assert_eq!(p.hidden_names().count(), 0);
    assert!(p.finished());
}

#[test]
fn action_visual_ops_record_each_start_without_waiting() {
    // SPEC-event-action-visual: 0x73 is 0xAD kind 1 (magic, 2800 + W),
    // W@1 / A@3 / A@7; 0xAD reads kind B@1 (high nibble clear), W@2, A@4,
    // A@8. Constants: 0x8000 = 7, 0x8001 = 3.
    let mut code = vec![0, 0x73];
    code.extend(0x8000u16.to_le_bytes());
    code.extend(PLAYER_ACTOR.to_le_bytes());
    code.extend(formats::event::OWNER_ACTOR.to_le_bytes());
    for kind in [0x02u8, 0x12] {
        code.extend([0xAD, kind]);
        code.extend(0x8001u16.to_le_bytes());
        code.extend(formats::event::OWNER_ACTOR.to_le_bytes());
        code.extend(PLAYER_ACTOR.to_le_bytes());
    }
    // A performer outside the event starts nothing.
    code.push(0x73);
    code.extend(0x8000u16.to_le_bytes());
    code.extend(0x0101_0101u32.to_le_bytes());
    code.extend(PLAYER_ACTOR.to_le_bytes());
    code.push(0);
    let mut p = Player::start(
        data(vec![block(NPC, &[(0, 0xffff), (1, 77)], &[7, 3], &code)]),
        77,
        setup(),
    )
    .unwrap();
    p.step(1. / 60., &flat);
    assert_eq!(
        p.action_visual_starts()
            .iter()
            .map(|s| (s.op, s.kind, s.id, s.file, s.source, s.target))
            .collect::<Vec<_>>(),
        [
            (0x73, 1, 7, 2807, PLAYER_ACTOR, NPC),
            (0xAD, 2, 3, 4415, NPC, PLAYER_ACTOR),
        ]
    );
    assert!(!p
        .notes()
        .iter()
        .any(|n| matches!(n, Note::Ignored(0x73 | 0xAD, _))));
    assert!(p.notes().contains(&Note::MissingActor(0x0101_0101)));
    assert!(p.finished(), "nothing waits on an action visual");
}

#[test]
fn participants_include_actors_named_by_a_joining_init_routine() {
    // The init routine (entry 0) runs before the event entry, so an actor
    // only it names (here 0x1E: face 0x010E6005) is a participant, listed
    // after the event entry's actors.
    let other: u32 = 0x010E_6005;
    let mut code = vec![0x1E];
    code.extend(other.to_le_bytes());
    code.extend([0, 0x22, 1, 0]);
    let d = data(vec![block(NPC, &[(0, 0xffff), (6, 77)], &[], &code)]);
    assert_eq!(d.participants(77), [NPC, other]);
    let mut s = setup();
    s.actors.push(Actor {
        id: other,
        name: "Nelcabrit".into(),
        position: Vec3::new(3., 0., 0.),
        heading: 0.,
        spawned: false,
    });
    let p = Player::start(d, 77, s).unwrap();
    assert!(!p.notes().iter().any(|n| matches!(n, Note::MissingActor(_))));
}

fn block(actor: u32, entries: &[(u16, u16)], constants: &[i32], code: &[u8]) -> script::Block {
    script::Block {
        actor,
        entries: entries
            .iter()
            .map(|&(offset, id)| script::Entry { offset, id })
            .collect(),
        constants: constants.to_vec(),
        code: code.to_vec(),
    }
}

fn messages() -> text::MessageFile {
    text::MessageFile::from_strings(vec![
        b"Welcome, \x08.\x7f1\x00".to_vec(),
        b"Page one.\x7f1Page two.\x7f1\x00".to_vec(),
        b"Go?\x0bYes\x07No\x07\x7f1\x00".to_vec(),
    ])
}

fn data(blocks: Vec<script::Block>) -> ZoneData {
    ZoneData {
        zone: 230,
        script: Arc::new(script::ScriptFile { blocks }),
        messages: Arc::new(messages()),
        effects: Arc::new(BTreeMap::new()),
        items: Arc::new(BTreeMap::new()),
    }
}

fn setup() -> Setup {
    Setup {
        player: Actor {
            id: PLAYER_ACTOR,
            name: "Ayame".into(),
            position: Vec3::new(1., 0., 2.),
            heading: 0.,
            spawned: false,
        },
        female: true,
        actors: vec![Actor {
            id: NPC,
            name: "Curilla".into(),
            position: Vec3::ZERO,
            heading: 0.,
            spawned: true,
        }],
        camera: CameraView {
            eye: Vec3::new(0., 2., -5.),
            target: Vec3::ZERO,
            fov: 0.8,
            roll: 0.,
        },
        params: [0; 8],
    }
}

fn flat(_: Vec3) -> Option<f32> {
    Some(0.)
}

fn le16(v: u16) -> [u8; 2] {
    v.to_le_bytes()
}

#[test]
fn event_staging_missing_actor_is_hidden_and_scripted_warp_walk_take_precedence() {
    let player = block(
        PLAYER_ACTOR,
        &[(0, 0xffff), (1, 503)],
        &[1000],
        &[0, 0x1c, 0, 0x80, 0],
    );
    let mut code = vec![0, 0x4e, 0];
    code.extend(NPC.to_le_bytes());
    code.extend([0x1c, 0, 0x80, 0x37]);
    for v in [0x8001, 0x8002, 0x8003, 0x8004] {
        code.extend(le16(v));
    }
    code.extend([0x1c, 0, 0x80, 0x1f, 0]);
    for v in [0x8005, 0x8002, 0x8003] {
        code.extend(le16(v));
    }
    code.extend([0x1f, 1, 0]);
    let npc = block(
        NPC,
        &[(0, 0xffff), (1, 503)],
        &[3, 1047, 0, -46999, 2069, -2563],
        &code,
    );
    let mut p = Player::start(data(vec![player, npc]), 503, setup()).unwrap();
    let real_player = p.actor(PLAYER_ACTOR).unwrap();
    let initial = Vec3::new(142.992, -12.999, -22.261);
    assert!(p.seed_unplaced_actor(NPC, initial, 0.4));
    assert!(
        p.actor(NPC).unwrap().hidden,
        "staging must not show a missing actor"
    );
    assert_eq!(p.actor(NPC).unwrap().position, initial);
    assert!(
        !p.seed_unplaced_actor(NPC, Vec3::ZERO, 0.),
        "one initial seed only"
    );
    assert!(!p.seed_unplaced_actor(PLAYER_ACTOR, initial, 0.));
    assert!(!p.seed_unplaced_actor(0x010e6fff, initial, 0.));
    p.step(1. / 60., &|_| Some(999.));
    assert!(!p.actor(NPC).unwrap().hidden);
    assert_eq!(
        p.actor(NPC).unwrap().position,
        initial,
        "remote scene height cannot snap to source area's floor"
    );
    assert_eq!(
        p.actor(PLAYER_ACTOR).unwrap().position,
        real_player.position
    );
    assert_eq!(p.player_commit(), None);
    // The later owned-style242 warp supersedes the authored library seed.
    for _ in 0..3 {
        p.step(1. / 60., &|_| None);
    }
    // Event1C arms on its first dispatch and releases only once its timer
    // passes below zero. At exactly zero the owned warp has not run yet.
    assert_eq!(p.actor(NPC).unwrap().position, initial);
    p.step(1. / 60., &|_| None);
    assert!((p.actor(NPC).unwrap().position - Vec3::new(1.047, 46.999, 0.)).length() < 0.00001);
    assert!(
        !p.seed_unplaced_actor(NPC, initial, 0.),
        "area/stage changes never reapply the initial seed"
    );
    for _ in 0..70 {
        p.step(1. / 60., &|_| None);
    }
    assert!((p.actor(NPC).unwrap().position - Vec3::new(-2.563, 46.999, 0.)).length() < 0.00001);
    assert_eq!(
        p.actor(PLAYER_ACTOR).unwrap().position,
        real_player.position
    );
    assert_eq!(p.player_commit(), None);
}

#[test]
fn event_staging_respects_provided_actors_and_initialization_warps() {
    let player = block(
        PLAYER_ACTOR,
        &[(0, 0xffff), (1, 503)],
        &[1000],
        &[0, 0x1c, 0, 0x80, 0],
    );
    let npc = block(NPC, &[(0, 0xffff), (1, 503)], &[], &[0, 0]);
    let mut provided = setup();
    provided.actors[0].spawned = false;
    provided.actors[0].position = Vec3::new(7., 8., 9.);
    let mut p = Player::start(data(vec![player.clone(), npc]), 503, provided).unwrap();
    assert!(!p.seed_unplaced_actor(NPC, Vec3::ZERO, 0.));
    assert_eq!(p.actor(NPC).unwrap().position, Vec3::new(7., 8., 9.));
    let mut code = vec![0x37];
    for v in [0x8000, 0x8001, 0x8002, 0x8003] {
        code.extend(le16(v));
    }
    code.extend([0, 0]);
    let npc = block(
        NPC,
        &[(0, 0xffff), (10, 503)],
        &[1047, 0, -46999, 2069],
        &code,
    );
    let mut p = Player::start(data(vec![player, npc]), 503, setup()).unwrap();
    assert!(
        !p.seed_unplaced_actor(NPC, Vec3::ZERO, 0.),
        "script initialization owns an explicit placement"
    );
    assert!((p.actor(NPC).unwrap().position - Vec3::new(1.047, 46.999, 0.)).length() < 0.00001);
}

#[test]
fn event_staging_rejects_invalid_seed_without_consuming_missing_state() {
    let player = block(
        PLAYER_ACTOR,
        &[(0, 0xffff), (1, 503)],
        &[1000],
        &[0, 0x1c, 0, 0x80, 0],
    );
    let npc = block(NPC, &[(0, 0xffff), (1, 503)], &[], &[0, 0]);
    let mut p = Player::start(data(vec![player, npc]), 503, setup()).unwrap();
    assert!(!p.seed_unplaced_actor(NPC, Vec3::splat(f32::NAN), 0.));
    assert!(!p.seed_unplaced_actor(NPC, Vec3::ZERO, f32::INFINITY));
    assert!(p.seed_unplaced_actor(NPC, Vec3::new(1., 2., 3.), 0.));
}

#[test]
fn runs_a_scripted_event_to_its_end() {
    // Player: camera on, narration, warp, start the NPC's walk and wait for
    // it, a two-page speech by the NPC, a choice, end.
    let mut code = vec![0x00]; // entry 0: init
    let main = code.len() as u16;
    code.extend([0x46, 0x01]);
    code.extend([0x48, 0x00, 0x80]); // msg constant[0] = 0
    code.push(0x23);
    code.extend([0x37]);
    for v in [0x8001u16, 0x8002, 0x8003, 0x8004] {
        code.extend(le16(v));
    }
    code.extend([0x29, 0x20]); // wait for the helper to finish, not merely be selected
    code.extend(NPC.to_le_bytes());
    code.push(2); // entry index 2
    code.extend([0x2B]);
    code.extend(NPC.to_le_bytes());
    code.extend(le16(0x8005));
    code.push(0x23);
    code.extend([0x24]);
    code.extend(le16(0x8006));
    code.extend(le16(0x8000));
    code.extend(le16(0x8000));
    code.push(0x25);
    code.extend([0x03, 0x00, 0x00, 0x00, 0x10]); // local 0 = zone work 0
    code.extend([0x46, 0x00]);
    code.push(0x21);
    let player = block(
        PLAYER_ACTOR,
        &[(0, 0xFFFF), (main, 503)],
        &[0, 5000, 3000, -1000, 1024, 1, 2],
        &code,
    );
    // NPC: idle for the event; entry 2 shows it and walks it 2 units.
    let mut npc_code = vec![0x00, 0x00];
    let walk = npc_code.len() as u16;
    npc_code.extend([0x22, 0x00, 0x32, 0x00, 0x80]);
    npc_code.extend([0x1F, 0x00]);
    for v in [0x8001u16, 0x8002, 0x8003] {
        npc_code.extend(le16(v));
    }
    npc_code.extend([0x1F, 0x01, 0x00]);
    let npc = block(
        NPC,
        &[(0, 0xFFFF), (1, 0xFFFE), (walk, 0xFFFF)],
        &[60, 2000, 0, 0],
        &npc_code,
    );
    let mut p = Player::start(data(vec![player, npc]), 503, setup()).unwrap();
    assert!(p.actor(NPC).unwrap().hidden);
    p.step(1. / 60., &flat);
    assert!(p.camera().is_some());
    let d = p.dialogue().unwrap();
    assert_eq!(d.text, "Welcome, Ayame.");
    assert_eq!(d.speaker, None);
    for _ in 0..10 {
        p.step(1. / 60., &flat);
    }
    assert!(p.dialogue().is_some(), "waits for confirm");
    p.confirm();
    p.step(1. / 60., &flat);
    let me = p.actor(PLAYER_ACTOR).unwrap();
    // Warps snap to the ground (flat at 0 here).
    assert!(
        (me.position - Vec3::new(5., 0., 3.)).length() < 1e-4,
        "{me:?}"
    );
    assert!((me.heading - heading_to_world(std::f32::consts::FRAC_PI_2)).abs() < 1e-4);
    // The spawned NPC is shown unplaced, so it stands 1.6 units in front
    // of the player (5, 3 facing client heading pi/2: at 5, 1.4), then walks
    // the 3.3 units to (2, 0) at 6 units/s: about 33 ticks.
    let mut frames = 0;
    while p.dialogue().is_none() {
        p.step(1. / 60., &flat);
        frames += 1;
        assert!(frames < 200);
    }
    assert!((31..=38).contains(&frames), "{frames}");
    let npc = p.actor(NPC).unwrap();
    assert!(!npc.hidden);
    assert!((npc.position.x - 2.).abs() < 1e-4);
    let d = p.dialogue().unwrap();
    assert_eq!(
        (d.speaker, d.text, d.pages),
        (Some("Curilla"), "Page one.", 2)
    );
    assert!(p.actor(NPC).unwrap().talking);
    p.confirm();
    assert_eq!(p.dialogue().unwrap().text, "Page two.");
    p.confirm();
    p.step(1. / 60., &flat);
    p.step(1. / 60., &flat);
    let c = p.choice().unwrap();
    assert_eq!((c.question, c.options.len()), ("Go?", 2));
    p.choice_move(1);
    p.choose(true);
    p.step(1. / 60., &flat);
    assert!(p.finished());
    assert_eq!(p.result(), 1);
    assert!(p.camera().is_none());
    // Teardown restores the real poses.
    assert_eq!(
        p.actor(PLAYER_ACTOR).unwrap().position,
        Vec3::new(1., 0., 2.)
    );
    assert!(p.notes().is_empty(), "{:?}", p.notes());
}

/// A step along a heading, as the geysers of Dangruf Wadi move the player: the
/// z part has the sine's sign turned round, as a heading's direction has.
#[test]
fn a_step_along_a_heading_goes_to_its_side() {
    let mut code = vec![0x00];
    let main = code.len() as u16;
    // x = cos(a) * 2000, z = sine step(a) * 2000, then a warp there.
    for (op, slot) in [(0x17u8, 0u16), (0x16, 1)] {
        code.push(op);
        for v in [slot, 0x8000, 0x8001] {
            code.extend(le16(v));
        }
    }
    code.push(0x37);
    for v in [0u16, 1, 0x8002, 0x8000] {
        code.extend(le16(v));
    }
    code.extend([0x1C]);
    code.extend(le16(0x8003));
    code.push(0x21);
    // An eighth of a turn.
    let player = block(
        PLAYER_ACTOR,
        &[(0, 0xFFFF), (main, 503)],
        &[512, 2000, 0, 60],
        &code,
    );
    let mut p = Player::start(data(vec![player]), 503, setup()).unwrap();
    p.step(1. / 60., &flat);
    let at = p.actor(PLAYER_ACTOR).unwrap().position;
    assert!((at - Vec3::new(1.414, 0., -1.414)).length() < 2e-3, "{at}");
}

#[test]
fn event_request_duplicate_tags_advance_without_restarting_or_waiting() {
    let mut code = vec![0];
    let main = code.len() as u16;
    for (op, priority) in [(0x27, 5), (0x27, 1), (0x28, 2), (0x29, 3)] {
        code.extend([op, priority]);
        code.extend(PLAYER_ACTOR.to_le_bytes());
        code.push(2);
    }
    code.extend([0x05, 0x01, 0x00, 0x26]);
    let helper = code.len() as u16;
    code.extend([0x1c, 0x00, 0x80, 0x00]);
    let player = block(
        PLAYER_ACTOR,
        &[(0, 0xffff), (main, 7), (helper, 0xffff)],
        &[60],
        &code,
    );
    let mut p = Player::start(data(vec![player]), 7, setup()).unwrap();
    p.step(1. / 60., &flat);
    assert_eq!(
        p.actors[0].local[1], 1,
        "duplicates of28/29 do not become waiters"
    );
    let active: Vec<_> = p.actors[0]
        .threads
        .iter()
        .enumerate()
        .filter(|(_, t)| t.priority != FREE && t.tag == 2)
        .collect();
    assert_eq!(active.len(), 1);
    assert_eq!((active[0].0, active[0].1.priority), (THREADS - 1, 5));
    assert_eq!(active[0].1.requester, Some(0));
}

#[test]
fn event_request_28_observes_selection_while_29_waits_for_retirement() {
    for op in [0x28, 0x29] {
        let mut code = vec![0];
        let main = code.len() as u16;
        code.extend([op, 5]);
        code.extend(NPC.to_le_bytes());
        code.push(1);
        code.extend([0x05, 0x01, 0x00, 0x26]);
        let player = block(PLAYER_ACTOR, &[(0, 0xffff), (main, 7)], &[], &code);
        let npc = block(
            NPC,
            &[(0, 0xffff), (1, 0xffff)],
            &[60],
            &[0, 0x1c, 0x00, 0x80, 0],
        );
        let mut p = Player::start(data(vec![player, npc]), 7, setup()).unwrap();
        p.step(1. / 60., &flat);
        assert_eq!(p.actors[0].local[1], 0);
        p.step(1. / 60., &flat);
        assert!(p.actors[1]
            .threads
            .iter()
            .any(|t| t.priority != FREE && t.tag == 1));
        assert_eq!(p.actors[0].local[1], u8::from(op == 0x28) as i32);
        for _ in 0..65 {
            p.step(1. / 60., &flat);
        }
        assert_eq!(p.actors[0].local[1], 1);
        assert!(p.actors[1]
            .threads
            .iter()
            .all(|t| t.priority == FREE && t.tag == 0));
    }
}

#[test]
fn event_request_busy_retries_and_reserved_slot_is_separate() {
    let mut code = vec![0];
    let main = code.len() as u16;
    code.extend([0x27, 5]);
    code.extend(NPC.to_le_bytes());
    code.push(17);
    code.extend([0x05, 0x01, 0x00, 0x26]);
    let player = block(PLAYER_ACTOR, &[(0, 0xffff), (main, 7)], &[], &code);
    let npc = block(NPC, &[(0, 0xffff); 18], &[], &[0]);
    let mut p = Player::start(data(vec![player, npc]), 7, setup()).unwrap();
    for (i, t) in p.actors[1].threads[..THREADS].iter_mut().enumerate() {
        *t = Thread {
            priority: 5,
            tag: i as u8 + 1,
            ip: 0,
            ..Thread::free()
        };
    }
    p.actors[1].suspended = true;
    p.step(1. / 60., &flat);
    assert_eq!(
        p.actors[0].local[1], 0,
        "reserved slot is not ordinary capacity"
    );
    assert_eq!(p.actors[0].threads[0].sub, 0);
    p.actors[1].threads[7] = Thread::free();
    p.step(1. / 60., &flat);
    assert_eq!(p.actors[0].local[1], 1);
    assert_eq!(p.actors[1].threads[7].tag, 17);
    assert_eq!(p.actors[1].threads[THREADS].priority, FREE);
}

#[test]
fn event_request_reserved_slot_starts_same_tag_and_stop_names_the_operand_actor() {
    let mut code = vec![0];
    let main = code.len() as u16;
    code.extend([0x27, 5]);
    code.extend(NPC.to_le_bytes());
    code.push(1);
    code.extend([0x7a, 4, 6]);
    code.extend(NPC.to_le_bytes());
    code.push(1);
    code.extend([0x7a, 5]);
    code.extend(NPC.to_le_bytes());
    code.extend([0x05, 0x01, 0x00, 0x26]);
    let player = block(PLAYER_ACTOR, &[(0, 0xffff), (main, 7)], &[], &code);
    let npc = block(
        NPC,
        &[(0, 0xffff), (1, 0xffff)],
        &[60],
        &[0, 0x1c, 0x00, 0x80, 0],
    );
    let mut p = Player::start(data(vec![player, npc]), 7, setup()).unwrap();
    p.step(1. / 60., &flat);
    assert_eq!(p.actors[0].local[1], 1);
    assert_eq!(p.actors[1].threads[THREADS - 1].priority, 5);
    assert_eq!(
        p.actors[1].threads[THREADS].tag, 1,
        "reserved call was independently allocated"
    );
    assert_eq!(
        p.actors[1].threads[THREADS].priority, FREE,
        "operand actor's reserved slot stopped"
    );
}

#[test]
fn event_request_29_retains_one_child_through_delayed_dialogue_confirmation() {
    let mut code = vec![0];
    let main = code.len() as u16;
    code.extend([0x29, 5]);
    code.extend(NPC.to_le_bytes());
    code.push(1);
    code.extend([0x05, 0x01, 0x00, 0x26]);
    let player = block(PLAYER_ACTOR, &[(0, 0xffff), (main, 7)], &[], &code);
    let npc = block(
        NPC,
        &[(0, 0xffff), (1, 0xffff)],
        &[0],
        &[0, 0x1d, 0x00, 0x80, 0x23, 0],
    );
    let mut p = Player::start(data(vec![player, npc]), 7, setup()).unwrap();
    for _ in 0..30 {
        p.step(1. / 60., &flat);
        assert!(p.dialogue().is_some());
        assert_eq!(p.actors[0].local[1], 0);
        assert_eq!(
            p.actors[1]
                .threads
                .iter()
                .filter(|t| t.priority != FREE && t.tag == 1)
                .count(),
            1
        );
    }
    p.confirm();
    for _ in 0..3 {
        p.step(1. / 60., &flat);
    }
    assert_eq!(p.actors[0].local[1], 1);
    assert!(p.actors[1]
        .threads
        .iter()
        .all(|t| t.priority == FREE && t.tag == 0));
}

#[test]
fn priorities_threads_waits_and_cancel() {
    // Main thread starts a low-priority-number helper on itself; the helper
    // runs first (blocking main) until it ends.
    let mut code = vec![0x00];
    let main = code.len() as u16;
    code.extend([0x27, 0x05]);
    code.extend(PLAYER_ACTOR.to_le_bytes());
    code.push(2);
    code.push(0x58); // yield: the helper now blocks this thread
    code.extend([0x05, 0x01, 0x00]); // local 1 = 1
    code.extend([0x24, 0x02, 0x80, 0x00, 0x80, 0x00, 0x80, 0x25, 0x00]);
    let helper = code.len() as u16;
    code.extend([0x1C, 0x01, 0x80]); // wait 10 ticks
    code.extend([0x03, 0x02, 0x00, 0x01, 0x00]); // local 2 = local 1
    code.push(0x00);
    let player = block(
        PLAYER_ACTOR,
        &[(0, 0xFFFF), (main, 7), (helper, 0xFFFF)],
        &[0, 10, 2],
        &code,
    );
    let mut p = Player::start(data(vec![player]), 7, setup()).unwrap();
    for _ in 0..15 {
        p.step(1. / 60., &flat);
    }
    // The helper (priority 5) ran to its end before main set local 1.
    assert_eq!(p.actors[0].local[2], 0);
    assert_eq!(p.actors[0].local[1], 1);
    assert!(p.choice().is_some());
    p.choose(false);
    p.step(1. / 60., &flat);
    assert!(p.finished());
    assert_eq!(p.result(), 0xFE);
}

#[test]
fn unknown_forms_are_noted_and_rejected_events_fail() {
    let code = [0x00, 0xE0, 0x21];
    let player = block(PLAYER_ACTOR, &[(0, 0xFFFF), (1, 9)], &[], &code);
    assert!(Player::start(data(vec![player.clone()]), 10, setup()).is_err());
    let mut p = Player::start(data(vec![player]), 9, setup()).unwrap();
    p.step(1. / 60., &flat);
    assert!(p.notes().contains(&Note::Undecodable(0xE0, None)));
    // 0xE0 has no handler: the thread ends, the event does not.
    assert!(!p.finished());
    let code = [0x00, 0x5A, 0x09, 0x21];
    let player = block(PLAYER_ACTOR, &[(0, 0xFFFF), (1, 9)], &[], &code);
    let mut p = Player::start(data(vec![player]), 9, setup()).unwrap();
    p.step(1. / 60., &flat);
    assert!(p.notes().contains(&Note::Undecodable(0x5A, Some(9))));
}

#[test]
fn heading_conversion_round_trips() {
    for h in [-3.0f32, -1.0, 0.0, 0.5, 2.0, 3.1] {
        assert!((heading_to_world(heading_to_client(h)) - h).abs() < 1e-5);
    }
    assert!((lens_fov(192.) - std::f32::consts::FRAC_PI_2).abs() < 1e-5);
    assert_eq!(fade_colour(0x8000_0000), [0., 0., 0.]);
    // Both neutral words: a scene that ends its tint is not left white.
    assert_eq!(fade_colour(0x0080_8080), [1., 1., 1.]);
    assert_eq!(fade_colour(0x8080_8080), [1., 1., 1.]);
    // A tint above 0x80 brightens.
    assert_eq!(fade_colour(0x80C0_8040), [0.5, 1., 1.5]);
}

#[test]
fn a_fade_runs_each_colour_straight_to_its_factor() {
    let player = block(PLAYER_ACTOR, &[(0, 0xFFFF), (1, 9)], &[], &[0x00, 0x26]);
    let mut p = Player::start(data(vec![player]), 9, setup()).unwrap();
    assert_eq!(p.fade(), [1.; 3], "a scene starts as drawn");
    p.fade = Fade {
        from: [1.; 3],
        to: [0., 0.5, 1.5],
        start: 0.,
        duration: 60.,
    };
    p.clock = 30.;
    assert_eq!(p.fade(), [0.5, 0.75, 1.25]);
    p.clock = 60.;
    assert_eq!(p.fade(), [0., 0.5, 1.5]);
}

#[test]
fn plays_motions_emotes_area_switches_and_sky_overrides() {
    let npc = NPC.to_le_bytes();
    let mut code = vec![0x00];
    let main = code.len() as u16;
    // 0x5B id 115 on the NPC, name tlk0 (yields).
    code.push(0x5B);
    code.extend(le16(0x8000));
    code.extend(npc);
    code.extend(npc);
    code.extend(*b"tlk0");
    // 0x66 id 21 (race bank) on the NPC: sl00.
    code.push(0x66);
    code.extend(le16(0x8001));
    code.extend(npc);
    code.extend(npc);
    code.extend(*b"sl00");
    // 0x77 hour 8, weather 0xFF; 0x34 area 239.
    code.push(0x77);
    code.extend(le16(0x8002));
    code.extend(le16(0x8003));
    code.push(0x34);
    code.extend(le16(0x8004));
    // 0x6E: emote 8 (wave) on the NPC.
    code.push(0x6E);
    code.extend(npc);
    code.extend(le16(0x8002));
    code.push(0x58);
    // Back: 0x35 230, 0x78.
    code.push(0x35);
    code.extend(le16(0x8005));
    code.push(0x78);
    code.push(0x58);
    code.push(0x21);
    let mut s = setup();
    s.params[2] = 536;
    let mut p = Player::start(
        data(vec![
            block(
                PLAYER_ACTOR,
                &[(0, 0xFFFF), (main, 7)],
                &[115, 21, 8, 0xFF, 239, 230],
                &code,
            ),
            block(NPC, &[(0, 0xFFFF), (0, 7)], &[], &[0x00]),
        ]),
        7,
        s,
    )
    .unwrap();
    assert_eq!(p.zone_work[4], 536, "event parameter 2 is zone work 0x1004");
    p.step(1. / 60., &flat);
    let m = p.actor(NPC).unwrap().routine.unwrap();
    assert_eq!((m.file, &m.name, m.race), (0x7D68 + 115, b"tlk0", false));
    assert_eq!(m.target, NPC);
    p.step(1. / 60., &flat);
    let m = p.actor(NPC).unwrap().routine.unwrap();
    assert_eq!((m.file, &m.name, m.race), (32712 + 21, b"sl00", true));
    p.step(1. / 60., &flat);
    assert_eq!(p.sky(), Some((Some(8), None)));
    assert_eq!(p.area(), Some(239));
    p.step(1. / 60., &flat);
    let view = p.actor(NPC).unwrap();
    assert!(view.routine.is_none());
    assert_eq!(view.emote.map(|e| e.id), Some(8));
    p.step(1. / 60., &flat);
    assert_eq!(p.area(), None, "back in the event's own zone");
    p.step(1. / 60., &flat);
    assert_eq!(p.sky(), None);
    for _ in 0..4 {
        p.step(1. / 60., &flat);
    }
    assert!(p.finished());
}

/// re828: Western Adoulin (zone 256) is client area 700. Its owned scripts
/// switch to 700 (their own stage) and to 701 (Eastern Adoulin's); only the
/// latter is another stage.
#[test]
fn a_zone_from_256_switching_to_its_own_area_stays_home() {
    let mut code = vec![0x00];
    let main = code.len() as u16;
    code.push(0x34);
    code.extend(le16(0x8000));
    code.push(0x58);
    code.push(0x34);
    code.extend(le16(0x8001));
    code.push(0x58);
    code.push(0x21);
    let mut zone = data(vec![
        block(PLAYER_ACTOR, &[(0, 0xFFFF), (main, 7)], &[700, 701], &code),
        block(NPC, &[(0, 0xFFFF), (0, 7)], &[], &[0x00]),
    ]);
    zone.zone = 256;
    let mut p = Player::start(zone, 7, setup()).unwrap();
    let mut areas = Vec::new();
    for _ in 0..8 {
        p.step(1. / 60., &flat);
        areas.push(p.area());
    }
    // Area 700 is Western Adoulin itself; 701 is Eastern Adoulin.
    assert_eq!(areas.first(), Some(&None), "{areas:?}");
    assert!(areas.contains(&Some(701)), "{areas:?}");
    assert!(!areas.contains(&Some(700)), "{areas:?}");
}

#[test]
fn expanded_motion_banks_preserve_targets_load_only_and_unsupported_ids() {
    let mut code = vec![0x00];
    for (constant, name) in [(0, *b"tlk0"), (1, *b"xxxx"), (2, *b"sl00")] {
        code.push(0x66);
        code.extend(le16(0x8000 | constant));
        code.extend(NPC.to_le_bytes());
        code.extend(PLAYER_ACTOR.to_le_bytes());
        code.extend(name);
    }
    code.push(0x26);
    let mut p = Player::start(
        data(vec![
            block(PLAYER_ACTOR, &[(0, 0xFFFF), (1, 7)], &[70, 140, 280], &code),
            block(NPC, &[(0, 0xFFFF), (0, 7)], &[], &[0x00]),
        ]),
        7,
        setup(),
    )
    .unwrap();
    p.step(1. / 60., &flat);
    let first = p.actor(NPC).unwrap().routine.unwrap();
    assert_eq!(
        (first.file, first.target, first.name),
        (61241, PLAYER_ACTOR, *b"tlk0")
    );
    p.step(1. / 60., &flat);
    assert_eq!(
        p.actor(NPC).unwrap().routine,
        Some(first),
        "load-only keeps the playing routine"
    );
    p.step(1. / 60., &flat);
    assert_eq!(
        p.actor(NPC).unwrap().routine,
        Some(first),
        "unsupported id does not replace a routine"
    );
    assert!(p
        .notes()
        .contains(&Note::MissingSchedule(280 | 0x8000_0000, *b"sl00")));
    p.step(1. / 60., &flat);
    assert!(p
        .threads()
        .iter()
        .any(|t| t.actor == PLAYER_ACTOR && t.opcode == Some((0x26, None))));
    assert!(
        !p.finished(),
        "a parked live thread is not an exhausted event"
    );
}

#[test]
fn exhausted_event_waits_for_its_last_page_and_restores_the_scene() {
    let code = [
        0x00, 0x46, 0x01, 0x77, 0x01, 0x80, 0x02, 0x80, 0x34, 0x03, 0x80, 0x48, 0x00, 0x80, 0x00,
    ];
    let mut p = Player::start(
        data(vec![block(
            PLAYER_ACTOR,
            &[(0, 0xFFFF), (1, 7)],
            &[0, 8, 6, 239],
            &code,
        )]),
        7,
        setup(),
    )
    .unwrap();
    for _ in 0..5 {
        p.step(1. / 60., &flat);
    }
    assert!(p.dialogue().is_some());
    assert!(p.threads().is_empty());
    assert!(
        !p.finished(),
        "the final page remains confirmable after its runner returns"
    );
    assert_eq!(p.area(), Some(239));
    p.confirm();
    p.step(1. / 60., &flat);
    assert!(p.finished());
    assert_eq!(p.area(), None);
    assert_eq!(p.sky(), None);
    assert_eq!(p.camera(), None);
}

#[test]
fn another_live_runner_prevents_exhausted_event_completion() {
    let mut p = Player::start(
        data(vec![
            block(PLAYER_ACTOR, &[(0, 0xFFFF), (0, 7)], &[], &[0x00]),
            block(
                NPC,
                &[(0, 0xFFFF), (1, 7)],
                &[30],
                &[0x00, 0x1C, 0x00, 0x80, 0x00],
            ),
        ]),
        7,
        setup(),
    )
    .unwrap();
    p.step(1. / 60., &flat);
    assert!(!p.finished());
    assert!(p
        .threads()
        .iter()
        .any(|t| t.actor == NPC && t.opcode == Some((0x1C, None))));
    for _ in 0..35 {
        p.step(1. / 60., &flat);
    }
    assert!(p.finished());
}

#[test]
fn event_warp_uses_actor_area_query_and_opcode33_bit_zero_only() {
    use std::cell::Cell;
    for (actor, flag, should_query) in [
        (NPC, 0u8, true),
        (NPC, 2, true),
        (NPC, 1, false),
        (NPC, 3, false),
        (PLAYER_ACTOR, 0, true),
    ] {
        let mut code = vec![0, 0x33, flag, 0x37];
        for value in [0x8000, 0x8001, 0x8002, 0x8003] {
            code.extend(le16(value));
        }
        code.extend([0x1c, 0x04, 0x80, 0]);
        let script = block(
            actor,
            &[(0, 0xffff), (1, 503)],
            &[1000, 2000, -7000, 0, 1000],
            &code,
        );
        let other = if actor == NPC {
            block(
                PLAYER_ACTOR,
                &[(0, 0xffff), (1, 503)],
                &[1000],
                &[0, 0x1c, 0, 0x80, 0],
            )
        } else {
            block(NPC, &[(0, 0xffff), (1, 503)], &[], &[0, 0])
        };
        let mut supplied = setup();
        supplied.actors[0].spawned = false;
        let mut event = Player::start(data(vec![script, other]), 503, supplied).unwrap();
        event.area = Some(151);
        let calls = Cell::new(0);
        event.step_with_warp_ground(1. / 60., &|_| Some(99.), &|point, player, area| {
            calls.set(calls.get() + 1);
            assert_eq!(point, Vec3::new(1., 7., 2.));
            assert_eq!(player, actor == PLAYER_ACTOR);
            assert_eq!(area, Some(151));
            None // Explicit miss must preserve the scripted Y.
        });
        assert_eq!(calls.get(), usize::from(should_query));
        assert_eq!(event.actor(actor).unwrap().position.y, 7.);
    }
}

#[test]
fn event_warp_grounding_is_visible_to_the_next_instruction_during_init_and_play() {
    let mut commands = vec![0x36];
    for operand in [0x8000, 0x8001, 0x8002] {
        commands.extend(le16(operand));
    }
    commands.push(0x03);
    commands.extend(le16(0x1005));
    commands.extend(le16(0x51));
    for initialize in [true, false] {
        let mut code = Vec::new();
        let main;
        if initialize {
            code.extend(&commands);
            code.push(0);
            main = code.len() as u16;
        } else {
            code.push(0);
            main = 1;
            code.extend(&commands);
        }
        code.extend([0x1c, 0x03, 0x80, 0]);
        let player = block(
            PLAYER_ACTOR,
            &[(0, 0xffff), (main, 503)],
            &[1000, 2000, -7000, 1000],
            &code,
        );
        let npc = block(NPC, &[(0, 0xffff), (1, 503)], &[], &[0, 0]);
        let mut supplied = setup();
        supplied.actors[0].spawned = false;
        let mut event = Player::start_with_warp_ground(
            data(vec![player, npc]),
            503,
            supplied,
            &|_, is_player, area| {
                assert!(is_player);
                assert_eq!(area, None);
                Some(2.)
            },
        )
        .unwrap();
        if !initialize {
            event.step_with_warp_ground(1. / 60., &|_| None, &|_, is_player, area| {
                assert!(is_player);
                assert_eq!(area, None);
                Some(2.)
            });
        }
        assert_eq!(
            event.zone_work(5),
            -2000,
            "the immediately following opcode sees grounded client Y"
        );
        assert_eq!(event.actor(PLAYER_ACTOR).unwrap().position.y, 2.);
    }
}

#[test]
fn explicit_walk_forms_ground_in_order_and_yield_on_arrival_or_timeout() {
    use std::cell::RefCell;
    for op in [0x1f, 0x31, 0x5a] {
        let mut code = vec![0, op, 0];
        for operand in [0x8000, 0x8001, 0x8002] {
            code.extend(le16(operand));
        }
        if op == 0x31 {
            code.extend(le16(0x8003)); // expired budget
        }
        code.extend([op, 1, 0x03]);
        code.extend(le16(0x1005));
        code.extend(le16(0x51));
        code.extend([0x1c, 0x04, 0x80, 0]);
        let player = block(
            PLAYER_ACTOR,
            &[(0, 0xffff), (1, 503)],
            &[1000, 2000, -3000, 0, 1000],
            &code,
        );
        let npc = block(NPC, &[(0, 0xffff), (1, 503)], &[], &[0, 0]);
        let mut event = Player::start(data(vec![player, npc]), 503, setup()).unwrap();
        let queries = RefCell::new(Vec::new());
        event.step_with_warp_ground(1. / 60., &|_| None, &|point, is_player, _| {
            assert!(is_player);
            let mut q = queries.borrow_mut();
            q.push(point);
            Some(if q.len() == 1 { 2. } else { 4. })
        });
        let q = queries.into_inner();
        match op {
            0x1f => {
                assert_eq!(q, [Vec3::new(1., 0., 2.), Vec3::new(1., 3., 2.)]);
                assert_eq!(event.actor(PLAYER_ACTOR).unwrap().position.y, 4.);
                assert_eq!(event.zone_work(5), 0, "arrival must yield");
                event.step_with_warp_ground(1. / 60., &|_| None, &|_, _, _| None);
                assert_eq!(event.zone_work(5), -4000);
            }
            0x31 => {
                assert_eq!(q, [Vec3::new(1., 0., 2.), Vec3::new(1., 2., 2.)]);
                assert_eq!(event.actor(PLAYER_ACTOR).unwrap().position.y, 4.);
                assert_eq!(event.zone_work(5), 0, "timeout must yield");
                event.step_with_warp_ground(1. / 60., &|_| None, &|_, _, _| None);
                assert_eq!(event.zone_work(5), -4000);
            }
            _ => {
                assert!(q.is_empty(), "5A does not ground");
                let position = event.actor(PLAYER_ACTOR).unwrap().position;
                assert!(position.y > 0. && position.y < 3., "5A moves in 3D");
                assert_eq!(event.zone_work(5), 0);
            }
        }
    }
}

#[test]
fn walk_destination_setup_grounds_current_pose_before_next_instruction() {
    for op in [0x1f, 0x31, 0x5a] {
        let mut code = vec![0, op, 0];
        for operand in [0x8000, 0x8001, 0x8002] {
            code.extend(le16(operand));
        }
        if op == 0x31 {
            code.extend(le16(0x8003));
        }
        code.push(0x03);
        code.extend(le16(0x1005));
        code.extend(le16(0x51));
        code.extend([0x1c, 0x04, 0x80, 0]);
        let player = block(
            PLAYER_ACTOR,
            &[(0, 0xffff), (1, 503)],
            &[9000, 8000, -7000, 10, 1000],
            &code,
        );
        let npc = block(NPC, &[(0, 0xffff), (1, 503)], &[], &[0, 0]);
        let mut event = Player::start(data(vec![player, npc]), 503, setup()).unwrap();
        event.step_with_warp_ground(1. / 60., &|_| None, &|point, _, _| {
            assert_eq!(point, Vec3::new(1., 0., 2.));
            Some(2.)
        });
        assert_eq!(event.zone_work(5), if op == 0x5a { 0 } else { -2000 });
    }
}

#[test]
fn walk_ground_skip_uses_bit_zero_and_miss_preserves_authored_height() {
    use std::cell::Cell;
    for (flag, expected_queries) in [(2, 2), (3, 0)] {
        let mut code = vec![0, 0x33, flag, 0x1f, 0];
        for operand in [0x8000, 0x8001, 0x8002] {
            code.extend(le16(operand));
        }
        code.extend([0x1f, 1, 0x1c, 0x03, 0x80, 0]);
        let player = block(
            PLAYER_ACTOR,
            &[(0, 0xffff), (1, 503)],
            &[1000, 2000, -3000, 1000],
            &code,
        );
        let npc = block(NPC, &[(0, 0xffff), (1, 503)], &[], &[0, 0]);
        let mut event = Player::start(data(vec![player, npc]), 503, setup()).unwrap();
        let queries = Cell::new(0);
        event.step_with_warp_ground(1. / 60., &|_| None, &|_, _, _| {
            queries.set(queries.get() + 1);
            None
        });
        assert_eq!(queries.get(), expected_queries);
        assert_eq!(event.actor(PLAYER_ACTOR).unwrap().position.y, 3.);
    }
}

#[test]
fn scene_receipt_distinguishes_completed_aborted_and_undecodable_playback() {
    let make = |code: &[u8]| {
        Player::start(
            data(vec![block(PLAYER_ACTOR, &[(0, 0xffff), (1, 9)], &[], code)]),
            9,
            setup(),
        )
        .unwrap()
    };
    let mut ended = make(&[0, 0x21]);
    assert!(!ended.completed());
    ended.step(1. / 60., &flat);
    assert!(ended.completed());
    ended.abort();
    assert!(
        ended.completed(),
        "a completed receipt is not changed by later cleanup"
    );
    let mut aborted = make(&[0, 0x21]);
    aborted.abort();
    assert!(aborted.finished());
    assert!(!aborted.completed());
    let mut unknown = make(&[0, 0xe0, 0x21]);
    unknown.step(1. / 60., &flat);
    unknown.abort();
    assert!(unknown.finished());
    assert!(!unknown.completed());
}

#[test]
fn op59_light_group_switch_sets_owner_and_actor_and_leaves_others_unset() {
    // SPEC-world-actor-light-intensity §8: 0x59 sub 7 = owner ← W@2, sub 8 =
    // A@2 ← W@6; any non-zero value selects the world group.
    let mut code = vec![0, 0x59, 7];
    code.extend(le16(0x8000)); // constant 5: non-zero → world
    code.extend([0x59, 8]);
    code.extend(PLAYER_ACTOR.to_le_bytes());
    code.extend(le16(0x8001)); // constant 0 → actor group
    code.extend([0x59, 8]);
    code.extend(0x0123_4567u32.to_le_bytes()); // unresolved: no-op
    code.extend(le16(0x8000));
    code.push(0);
    let mut p = Player::start(
        data(vec![block(NPC, &[(0, 0xffff), (1, 77)], &[5, 0], &code)]),
        77,
        setup(),
    )
    .unwrap();
    assert_eq!(
        p.actor(NPC).unwrap().world_light,
        None,
        "unset before the op"
    );
    p.step(1. / 60., &flat);
    assert_eq!(p.actor(NPC).unwrap().world_light, Some(true));
    assert_eq!(p.actor(PLAYER_ACTOR).unwrap().world_light, Some(false));
    assert_eq!(p.opcodes().get(&(0x59, Some(7))), Some(&1));
    assert_eq!(p.opcodes().get(&(0x59, Some(8))), Some(&2));
    assert!(p.finished(), "neither switch waits");
    // An event that never switches reports no group, so the host keeps the
    // group the actor already had.
    let quiet = Player::start(
        data(vec![block(NPC, &[(0, 0xffff), (1, 77)], &[], &[0, 0])]),
        77,
        setup(),
    )
    .unwrap();
    assert!(quiet.actors().all(|a| a.world_light.is_none()));
}

/// SPEC-event-host-state ops leave no `Ignored` note.
fn host_ops_ignored(p: &Player) -> Vec<Note> {
    p.notes()
        .iter()
        .copied()
        .filter(|n| {
            matches!(
                n,
                Note::Ignored(
                    0x20 | 0x38 | 0x5D | 0x69 | 0x75 | 0x8A | 0x8B | 0x9E | 0xC8,
                    _
                ) | Note::Ignored(0x5F, Some(0 | 1))
                    | Note::Ignored(0x5C, Some(0xA0 | 0xA1))
            )
        })
        .collect()
}

fn host_ops(p: &Player) -> Vec<HostOp> {
    p.host_writes().iter().map(|w| w.what).collect()
}

/// `0x38 <constant 0>`, then the main code in `rest` (entry 0 at offset
/// 0 ends at once; the event entry starts at offset 1).
fn mode_code(rest: &[u8]) -> Vec<u8> {
    let mut code = vec![0, 0x38];
    code.extend(le16(0x8000));
    code.extend(rest);
    code
}

#[test]
fn presentation_mode_hides_non_participants_by_class_every_frame_until_the_end() {
    // SPEC-event-host-state §2: bit 0x10 hides NPCs that take no part in
    // the event, bit 0x2 player characters (actor ids with a zero top
    // byte). The event's own actors are never hidden. The client recomputes
    // it every frame from the current word, so a later op 0x38 without the
    // bit shows them again and the end shows everyone.
    const OTHER_NPC: u32 = 0x0107_0002;
    const OTHER_PC: u32 = 0x0001_0002;
    let mut rest = vec![0x1C];
    rest.extend(le16(0x8001)); // wait 10 ticks
    rest.push(0x38);
    rest.extend(le16(0x8002));
    rest.push(0x1C);
    rest.extend(le16(0x8001));
    rest.push(0x21);
    let mut p = Player::start(
        data(vec![block(
            NPC,
            &[(0, 0xffff), (1, 77)],
            &[0x10, 10, 0x2],
            &mode_code(&rest),
        )]),
        77,
        setup(),
    )
    .unwrap();
    assert!(!p.hides_non_participant(OTHER_NPC), "nothing before the op");
    p.step(1. / 60., &flat);
    assert_eq!(p.presentation_mode(), 0x2010);
    assert!(p.hides_non_participant(OTHER_NPC));
    assert!(p.hides_other_npcs());
    assert!(!p.hides_non_participant(OTHER_PC), "0x10 is NPCs only");
    assert!(!p.hides_non_participant(NPC), "participants stay drawn");
    assert!(!p.hides_non_participant(PLAYER_ACTOR));
    for _ in 0..12 {
        p.step(1. / 60., &flat);
    }
    assert_eq!(p.presentation_mode(), 0x2002);
    assert!(p.hides_non_participant(OTHER_PC));
    assert!(!p.hides_non_participant(OTHER_NPC), "recomputed per frame");
    assert!(!p.hides_other_npcs());
    for _ in 0..12 {
        p.step(1. / 60., &flat);
    }
    assert!(p.finished());
    assert!(!p.hides_non_participant(OTHER_PC) && !p.hides_non_participant(OTHER_NPC));
    assert_eq!(p.end_presentation().unwrap().mode, 0x2002);
    assert!(mode::hides(0x2012, OTHER_PC) && mode::hides(0x2012, OTHER_NPC));
    assert!(!mode::hides(0x2001, OTHER_PC) && !mode::hides(0x2001, OTHER_NPC));
}

#[test]
fn presentation_mode_values_hide_by_class() {
    // Every mode word the reference install's zone events set (W | 0x2000),
    // and the classes of non-participants each hides. Only bits 0x2 (PCs)
    // and 0x10 (NPCs, monsters, pets, Trusts) decide who is drawn; the
    // pose, tint and other bits do not.
    use mode::{Class, Hidden};
    let cases: [(u16, bool, bool); 21] = [
        (0x000, false, false),
        (0x001, false, false),
        (0x002, true, false),
        (0x003, true, false),
        (0x004, false, false),
        (0x006, true, false),
        (0x008, false, false),
        (0x00B, true, false),
        (0x010, false, true),
        (0x012, true, true),
        (0x013, true, true),
        (0x016, true, true),
        (0x01B, true, true),
        (0x093, true, true),
        (0x09B, true, true),
        (0x103, true, false),
        (0x401, false, false),
        (0x403, true, false),
        (0x413, true, true),
        (0x803, true, false),
        (0x813, true, true),
    ];
    for (w, pcs, npcs) in cases {
        let word = w | mode::SET_BY_SCRIPT;
        assert_eq!(mode::hidden(word), Hidden { pcs, npcs }, "{w:#x}");
        assert_eq!(mode::hides_class(word, Class::Pc), pcs, "{w:#x}");
        assert_eq!(mode::hides_class(word, Class::Npc), npcs, "{w:#x}");
        // The id decides the class: a zero top byte is a player character.
        assert_eq!(mode::hides(word, 0x0001_0002), pcs, "{w:#x}");
        assert_eq!(mode::hides(word, 0x0107_0002), npcs, "{w:#x}");
        assert_eq!(mode::hides(word, 0xFFF0_0001), npcs, "{w:#x}");
    }
    assert_eq!(Class::of(0x00FF_FFFF), Class::Pc);
    assert_eq!(Class::of(0x0100_0000), Class::Npc);
}

/// An event of NPC's block that sets the mode word to constant `word`,
/// waits 10 ticks after `extra` and ends; NAMED is an actor the host
/// provides that the event names but that has no joining block.
fn named_actor_event(word: i32, extra: &[u8]) -> Player {
    const NAMED: u32 = 0x010E_6002;
    let mut rest = extra.to_vec();
    rest.push(0x1C);
    rest.extend(le16(0x8001));
    rest.push(0x21);
    let mut code = vec![0, 0x38];
    code.extend(le16(0x8000));
    code.extend(rest);
    let mut s = setup();
    s.actors.push(Actor {
        id: NAMED,
        name: "Named".into(),
        position: Vec3::ZERO,
        heading: 0.,
        spawned: false,
    });
    Player::start(
        data(vec![
            block(NPC, &[(0, 0xffff), (1, 77)], &[word, 10], &code),
            // NAMED's own block joins another event only.
            block(NAMED, &[(0, 0xffff), (1, 78)], &[], &[0, 0x21]),
        ]),
        77,
        s,
    )
    .unwrap()
}

#[test]
fn presentation_mode_hides_an_actor_the_event_names_but_that_does_not_join() {
    // The client marks as taking part only the entities whose block joins
    // the event; the hide pass skips them alone. An actor the event merely
    // names (a speaker, a look target, a block it starts code on) is hidden
    // like any bystander. Before, the engine counted every actor it was
    // handed as a participant, so these stayed drawn in staged scenes.
    const NAMED: u32 = 0x010E_6002;
    let mut p = named_actor_event(0x13, &[]);
    p.step(1. / 60., &flat);
    assert_eq!(p.presentation_mode(), 0x2013);
    assert!(p.actor(NAMED).is_some(), "the host's actor is in the event");
    assert!(!p.takes_part(NAMED));
    assert!(p.takes_part(NPC) && p.takes_part(PLAYER_ACTOR));
    assert!(p.hides_non_participant(NAMED));
    assert!(!p.hides_non_participant(NPC), "the joining block is drawn");
    assert!(
        !p.hides_non_participant(PLAYER_ACTOR),
        "the player is drawn"
    );
    // The host decides the class of its own party seats: an NPC-style id
    // drawn as a player character follows bit 0x2.
    let mut pcs = named_actor_event(0x3, &[]);
    pcs.step(1. / 60., &flat);
    assert!(!pcs.hides_non_participant(NAMED), "0x3 hides no NPC");
    assert!(pcs.hides_as(NAMED, mode::Class::Pc));
    assert!(!pcs.hides_as(NPC, mode::Class::Pc), "participants never");
    // A word without the NPC bit leaves it drawn; the end shows everyone.
    let mut plain = named_actor_event(0x1, &[]);
    plain.step(1. / 60., &flat);
    assert!(!plain.hides_non_participant(NAMED));
    for _ in 0..20 {
        p.step(1. / 60., &flat);
    }
    assert!(p.finished());
    assert!(!p.hides_non_participant(NAMED));
}

#[test]
fn op_ac_sub_2_keeps_an_actor_drawn_under_the_mode_word_until_sub_3() {
    const NAMED: u32 = 0x010E_6002;
    // 0xAC 2 <NAMED>: drawn whatever the hide bits.
    let mut keep = vec![0xAC, 2];
    keep.extend(NAMED.to_le_bytes());
    let mut p = named_actor_event(0x13, &keep);
    p.step(1. / 60., &flat);
    assert!(!p.hides_non_participant(NAMED));
    assert!(p.hides_non_participant(0x010E_6003), "others stay hidden");
    assert!(!p
        .notes()
        .iter()
        .any(|n| matches!(n, Note::Ignored(0xAC, _))));
    // ... then 0xAC 3 <NAMED> takes it back.
    let mut both = keep.clone();
    both.extend([0xAC, 3]);
    both.extend(NAMED.to_le_bytes());
    let mut q = named_actor_event(0x13, &both);
    q.step(1. / 60., &flat);
    assert!(q.hides_non_participant(NAMED));
}

#[test]
fn presentation_words_lists_every_reachable_op_0x38_and_its_operand() {
    // Entry 1: 0x38 <constant 0>, 0x38 <constant 5 (missing)>, 0x38 <work
    // 0x1002>, end.
    let mut code = vec![0, 0x38];
    code.extend(le16(0x8000));
    code.push(0x38);
    code.extend(le16(0x8005));
    code.push(0x38);
    code.extend(le16(0x1002));
    code.push(0x21);
    let zone = data(vec![block(NPC, &[(0, 0xffff), (1, 77)], &[0x1B], &code)]);
    let words: Vec<_> = zone.presentation_words(77).iter().map(|w| w.word).collect();
    assert_eq!(words.len(), 3);
    assert!(words.contains(&ModeOperand::Word(0x201B)));
    assert!(words.contains(&ModeOperand::MissingConstant));
    assert!(words.contains(&ModeOperand::Variable));
    assert!(zone.presentation_words(78).is_empty(), "no block joins 78");
}

/// A player event that sets the mode word `word`, warps the player to
/// (5, `height` / 1000, 6) in the client frame and ends.
fn player_warp_event(word: i32, height: i32) -> Player {
    let mut rest = vec![0x37];
    for v in [0x8001, 0x8002, 0x8003, 0x8004] {
        rest.extend(le16(v));
    }
    rest.push(0x21);
    Player::start(
        data(vec![block(
            PLAYER_ACTOR,
            &[(0, 0xffff), (1, 77)],
            &[word, 5000, 6000, height, 0],
            &mode_code(&rest),
        )]),
        77,
        setup(),
    )
    .unwrap()
}

#[test]
fn presentation_mode_end_keeps_the_player_event_pose_with_bit_1_or_4() {
    // Teardown: bit 0x1 commits the player's event pose as its real pose;
    // with bit 0x4 the real pose followed the event body all along. Without
    // either the player is back where it stood (1, 0, 2).
    for (word, kept) in [
        (1, true),
        (4, true),
        (0x13, true),
        (0x12, false),
        (0, false),
    ] {
        let mut p = player_warp_event(word, 0);
        p.step(1. / 60., &flat);
        assert!(p.finished(), "word {word:#x}");
        let end = p.end_presentation().unwrap();
        assert_eq!(end.mode, word as u16 | 0x2000);
        assert!(!end.grounded && !end.in_other_area);
        let at = p.actor(PLAYER_ACTOR).unwrap().position;
        if kept {
            let (position, _) = end.player_pose.expect("kept");
            assert!(
                (position - Vec3::new(5., 0., 6.)).length() < 1e-4,
                "{position}"
            );
            assert!((at - position).length() < 1e-4, "the actor keeps it too");
        } else {
            assert_eq!(end.player_pose, None, "word {word:#x}");
            assert_eq!(at, Vec3::new(1., 0., 2.), "back at the pre-event pose");
        }
    }
}

#[test]
fn presentation_mode_end_does_not_keep_a_pose_carried_back_from_another_area() {
    // A pose the event gave the player on another area's stage (op 0x34)
    // and carried home by the switch back (op 0x35) is that stage's pose:
    // the engine does not keep it (as for a pose still on the other stage).
    // A pose placed after the return, or one the other stage never changed,
    // is this zone's and is kept.
    let warp = |x: u16, z: u16| {
        let mut op = vec![0x37];
        for v in [x, z, 0x8005, 0x8005] {
            op.extend(le16(v));
        }
        op
    };
    let switch = |op: u8, area: u16| {
        let mut code = vec![op];
        code.extend(le16(area));
        code
    };
    let away = switch(0x34, 0x8001);
    let home = switch(0x35, 0x8002);
    let there = warp(0x8003, 0x8004);
    let here = warp(0x8006, 0x8007);
    for (name, ops, kept) in [
        ("carried back", vec![&away, &there, &home], None),
        (
            "placed after the return",
            vec![&away, &there, &home, &here],
            Some((7., 8.)),
        ),
        (
            "never moved there",
            vec![&there, &away, &home],
            Some((5., 6.)),
        ),
    ] {
        let mut rest: Vec<u8> = ops.into_iter().flatten().copied().collect();
        rest.push(0x21);
        let mut p = Player::start(
            data(vec![block(
                PLAYER_ACTOR,
                &[(0, 0xffff), (1, 77)],
                &[1, 169, 230, 5000, 6000, 0, 7000, 8000],
                &mode_code(&rest),
            )]),
            77,
            setup(),
        )
        .unwrap();
        for _ in 0..10 {
            p.step(1. / 60., &flat);
        }
        assert!(p.finished(), "{name}");
        assert_eq!(p.area(), None, "{name}: back in the event's zone");
        let end = p.end_presentation().unwrap();
        match kept {
            None => {
                assert_eq!(end.player_pose, None, "{name}");
                assert!(end.in_other_area, "{name}");
                assert_eq!(
                    p.actor(PLAYER_ACTOR).unwrap().position,
                    Vec3::new(1., 0., 2.)
                );
            }
            Some((x, z)) => {
                let (position, _) = end.player_pose.expect(name);
                assert!(
                    (position - Vec3::new(x, 0., z)).length() < 1e-4,
                    "{name}: {position}"
                );
                assert!(!end.in_other_area, "{name}");
            }
        }
    }
}

#[test]
fn presentation_mode_end_ground_snap_puts_the_kept_pose_on_the_ground() {
    // Bit 0x8000 (set by no owned scene, and never by the engine's server):
    // at the end the kept pose goes on the ground below it, within 50.
    let floor = |_: Vec3| Some(-4.);
    let no_warp_ground = |_: Vec3, _: bool, _: Option<u16>| None;
    for (word, grounded) in [(0x8001, true), (1, false)] {
        let mut p = player_warp_event(word, 3000);
        p.step_with_warp_ground(1. / 60., &floor, &no_warp_ground);
        assert!(p.finished());
        let end = p.end_presentation().unwrap();
        assert_eq!(end.grounded, grounded);
        let (position, _) = end.player_pose.unwrap();
        let y = if grounded { -4. } else { -3. };
        assert!((position.y - y).abs() < 1e-4, "{word:#x}: {position}");
        assert!((p.actor(PLAYER_ACTOR).unwrap().position.y - y).abs() < 1e-4);
    }
    // Out of the probe's range nothing moves.
    let mut p = player_warp_event(0x8001, 3000);
    p.step_with_warp_ground(1. / 60., &|_| Some(-60.), &no_warp_ground);
    assert!(!p.end_presentation().unwrap().grounded);
}

#[test]
fn presentation_mode_tint_reset_follows_the_word_when_the_event_goes_live() {
    // Bit 0x200 clear when the event goes live (after the entry-0
    // initializers): the event's actors have their tint reset to neutral
    // for the event. An initializer that sets 0x200 keeps their tint; a
    // later op 0x38 does not undo the one-shot reset.
    const OTHER_NPC: u32 = 0x0107_0002;
    let mut late = vec![0, 0x1C];
    late.extend(le16(0x8001));
    late.push(0x38);
    late.extend(le16(0x8000));
    late.push(0x21);
    let mut p = Player::start(
        data(vec![block(
            NPC,
            &[(0, 0xffff), (1, 77)],
            &[0x200, 10],
            &late,
        )]),
        77,
        setup(),
    )
    .unwrap();
    assert!(p.neutral_tint(NPC));
    assert!(!p.neutral_tint(OTHER_NPC), "only the event's actors");
    assert!(
        !p.neutral_tint(PLAYER_ACTOR),
        "the player has no block joining this event"
    );
    for _ in 0..12 {
        p.step(1. / 60., &flat);
    }
    assert!(p.finished());
    assert!(!p.neutral_tint(NPC), "the event is over");
    // 0x38 0x200 in the initializer (before going live) keeps the tint.
    let mut init = vec![0x38];
    init.extend(le16(0x8000));
    init.push(0);
    let main = init.len() as u16;
    init.push(0x1C);
    init.extend(le16(0x8001));
    init.push(0x21);
    let p = Player::start(
        data(vec![block(
            NPC,
            &[(0, 0xffff), (main, 77)],
            &[0x200, 10],
            &init,
        )]),
        77,
        setup(),
    )
    .unwrap();
    assert_eq!(p.presentation_mode(), 0x2200);
    assert!(!p.neutral_tint(NPC));
}

#[test]
fn hold_and_presentation_mode_are_recorded_and_torn_down_at_the_end() {
    // SPEC-event-host-state: 0x20 sets the interaction hold to the raw byte
    // B@1; 0x38 sets the mode word W@1 | 0x2000. Neither waits. The end
    // clears the mode and, with no op 0x30, the hold.
    let mut code = vec![0, 0x20, 1, 0x38];
    code.extend(le16(0x8000)); // constant 19
    code.push(0x1C); // wait 10 ticks
    code.extend(le16(0x8001));
    code.push(0x21);
    let mut p = Player::start(
        data(vec![block(NPC, &[(0, 0xffff), (1, 77)], &[19, 10], &code)]),
        77,
        setup(),
    )
    .unwrap();
    p.step(1. / 60., &flat);
    assert!(p.interaction_hold());
    assert_eq!(p.presentation_mode(), 19 | 0x2000);
    assert_eq!(
        host_ops(&p),
        [
            HostOp::InteractionHold(1),
            HostOp::PresentationMode(19 | 0x2000)
        ]
    );
    for _ in 0..30 {
        p.step(1. / 60., &flat);
    }
    assert!(p.finished());
    assert_eq!(p.presentation_mode(), 0, "the end clears the mode word");
    assert!(!p.interaction_hold(), "no op 0x30: the end clears the hold");
    assert!(host_ops_ignored(&p).is_empty());

    // Op 0x30 keeps the hold past the end.
    let code = vec![0, 0x20, 1, 0x30, 0x21];
    let mut p = Player::start(
        data(vec![block(NPC, &[(0, 0xffff), (1, 77)], &[], &code)]),
        77,
        setup(),
    )
    .unwrap();
    p.step(1. / 60., &flat);
    assert!(p.finished());
    assert!(p.interaction_hold(), "op 0x30 keeps the hold");
}

#[test]
fn bgm_volume_ops_record_target_and_fade_with_a_serial() {
    // 0x5D W@1 volume, W@3 fade; 0x5C A0/A1 W@2, W@4 (the same call). The
    // client masks the volume to 7 bits. Nothing waits.
    let mut code = vec![0, 0x5D];
    code.extend(le16(0x8000)); // 0
    code.extend(le16(0x8001)); // 120
    code.extend([0x5C, 0xA0]);
    code.extend(le16(0x8002)); // 255 → 127
    code.extend(le16(0x8003)); // 60
    code.push(0);
    let mut p = Player::start(
        data(vec![block(
            NPC,
            &[(0, 0xffff), (1, 77)],
            &[0, 120, 255, 60],
            &code,
        )]),
        77,
        setup(),
    )
    .unwrap();
    assert_eq!(p.bgm_volume(), None);
    p.step(1. / 60., &flat);
    assert_eq!(
        host_ops(&p),
        [
            HostOp::BgmVolume {
                volume: 0,
                fade: 120
            },
            HostOp::BgmVolume {
                volume: 127,
                fade: 60
            }
        ]
    );
    let v = p.bgm_volume().unwrap();
    assert_eq!((v.serial, v.volume, v.fade), (2, 127, 60));
    assert_eq!(v.gain(), 1.);
    assert!(p.finished(), "no volume change waits");
    assert_eq!(
        p.bgm_volume(),
        Some(v),
        "the volume outlives the end until the next track"
    );
    assert!(host_ops_ignored(&p).is_empty());
}

#[test]
fn sub_area_model_swap_records_the_area_file_and_never_waits() {
    // 0x75 sub 0 loads area W@2's model (file W + 100, or + 0x144F7 from
    // 600) into the sub-area slot; sub 1 is the loader barrier; sub 2
    // notifies the server with the work word four bytes before the op.
    let mut code = vec![0, 0x75, 0];
    code.extend(le16(0x8000)); // 328
    code.extend([0x75, 1]);
    code.extend([0x75, 2]); // ip 7: reads the word at 3 (constant 328)
    code.extend([0x75, 0]);
    code.extend(le16(0x8001)); // 700
    code.push(0);
    let mut p = Player::start(
        data(vec![block(
            NPC,
            &[(0, 0xffff), (1, 77)],
            &[328, 700],
            &code,
        )]),
        77,
        setup(),
    )
    .unwrap();
    p.step(1. / 60., &flat);
    assert_eq!(
        host_ops(&p),
        [
            HostOp::SubAreaModel {
                area: 328,
                file: 428
            },
            HostOp::SubAreaWait,
            HostOp::SubAreaNotice(328),
            HostOp::SubAreaModel {
                area: 700,
                file: 700 + 0x144F7
            },
        ]
    );
    assert_eq!(p.sub_area(), Some(700));
    assert!(p.finished(), "the engine's sub-area loader is never busy");
    assert!(host_ops_ignored(&p).is_empty());
}

#[test]
fn sound_mute_map_owner_flag_and_event_flag_ops_are_recorded() {
    let mut code = vec![0, 0x69, 1];
    code.extend(le16(0x8000)); // mask 0x0E
    code.extend([0x5F, 1, 0x5F, 0]);
    code.extend([0x9E, 0]);
    code.push(0xC8);
    for c in [0x8001u16, 0x8002, 0x8003] {
        code.extend(le16(c)); // map 49, sub-map 50, flag 1
    }
    code.push(0x8B);
    for c in [0x8001u16, 0x8004, 0x8005, 0x8006] {
        code.extend(le16(c)); // map 49, slot 2, x 1500, z -2500
    }
    code.extend(*b"Ru'Lude_Gardens\0");
    code.push(0x8A);
    code.push(0);
    let mut p = Player::start(
        data(vec![block(
            NPC,
            &[(0, 0xffff), (1, 77)],
            &[0x0E, 49, 50, 1, 2, 1500, -2500],
            &code,
        )]),
        77,
        setup(),
    )
    .unwrap();
    p.step(1. / 60., &flat);
    assert_eq!(
        host_ops(&p),
        [
            HostOp::SoundMute {
                muted: true,
                mask: 0x0E
            },
            HostOp::OwnerFlag {
                actor: NPC,
                set: true
            },
            HostOp::OwnerFlag {
                actor: NPC,
                set: false
            },
            HostOp::EventFlag(true),
            HostOp::MapOpen {
                map: 49,
                sub_map: 50,
                flag: true
            },
            HostOp::MapMarker {
                map: 49,
                slot: 2,
                x: 1500,
                z: -2500
            },
            HostOp::MapClose,
        ]
    );
    assert!(p.finished(), "none of these waits");
    assert!(host_ops_ignored(&p).is_empty());
}

#[test]
fn end_records_npc_participants_event_poses_before_teardown() {
    // SPEC-event-host-state §2.5: every NPC participant's event position is
    // committed at teardown whatever the bits. The engine's actors return to
    // the server's poses; the end keeps the participants' event poses for
    // the host (the authority's event-end placement).
    let mut npc_code = vec![0, 0x37];
    for v in [0x8000, 0x8001, 0x8002, 0x8003] {
        npc_code.extend(le16(v));
    }
    npc_code.push(0x21);
    for spawned in [false, true] {
        let mut s = setup();
        s.actors[0].spawned = spawned;
        let mut p = Player::start(
            data(vec![
                block(
                    PLAYER_ACTOR,
                    &[(0, 0xffff), (1, 77)],
                    &[1000],
                    &[0, 0x1c, 0, 0x80, 0],
                ),
                block(NPC, &[(0, 0xffff), (1, 77)], &[7000, 8000, 0, 0], &npc_code),
            ]),
            77,
            s,
        )
        .unwrap();
        assert!(p.npc_end_poses().is_empty(), "nothing before the end");
        p.step(1. / 60., &flat);
        assert!(p.finished());
        let poses = p.npc_end_poses();
        assert_eq!(poses.len(), 1);
        assert_eq!(poses[0].id, NPC);
        assert!(
            (poses[0].position - Vec3::new(7., 0., 8.)).length() < 1e-4,
            "{:?}",
            poses[0].position
        );
        // A spawned actor no script showed is hidden at the end.
        assert_eq!(poses[0].hidden, spawned);
        assert!(!poses[0].floating);
        // The engine's own actor is back at the server's pose.
        assert_eq!(p.actor(NPC).unwrap().position, Vec3::ZERO);
    }
}

#[test]
fn a_walk_in_flight_at_the_end_ends_where_it_stops_whenever_the_event_ends() {
    // A floating NPC rises along a long 3D walk (op 5A) while the player's
    // thread waits `ticks` and ends the event. Ending mid-walk (a page
    // confirmed at once, as a skip does) and ending after the walk arrived
    // (a page read slowly) record the same end pose: the walk's target.
    // Op 0x31 stops where its tick budget runs out, also either way.
    let end = |walk: &[u8], ticks: i32| {
        let mut code = vec![0, 0x33, 1];
        code.extend(walk);
        code.push(0);
        let mut p = Player::start(
            data(vec![
                block(
                    PLAYER_ACTOR,
                    &[(0, 0xffff), (1, 77)],
                    &[ticks],
                    &[0, 0x1c, 0, 0x80, 0x21],
                ),
                block(
                    NPC,
                    &[(0, 0xffff), (1, 77)],
                    &[20_000, 0, -6_000, 120],
                    &code,
                ),
            ]),
            77,
            Setup {
                actors: vec![Actor {
                    spawned: false,
                    ..setup().actors[0].clone()
                }],
                ..setup()
            },
        )
        .unwrap();
        let mut moving = false;
        while !p.finished() {
            p.step(1. / 60., &flat);
            moving |= p.actor(NPC).unwrap().moving;
        }
        assert!(moving);
        let poses = p.npc_end_poses();
        assert_eq!(poses.len(), 1);
        assert!(poses[0].floating);
        (poses[0].position, poses[0].heading)
    };
    let mut five_a = vec![0x5a, 0];
    let mut thirty_one = vec![0x31, 0];
    for v in [0x8000u16, 0x8001, 0x8002] {
        five_a.extend(le16(v));
        thirty_one.extend(le16(v));
    }
    five_a.extend([0x5a, 1]);
    thirty_one.extend(le16(0x8003));
    thirty_one.extend([0x31, 1]);
    let target = Vec3::new(20., 6., 0.);
    // 120 ticks at 5 a second: 10 along the way.
    let budgeted = target * (10. / target.length());
    for (walk, at) in [(&five_a, target), (&thirty_one, budgeted)] {
        let (early, early_heading) = end(walk, 30);
        let (late, late_heading) = end(walk, 600);
        assert!((late - at).length() < 0.05, "{late:?} {at:?}");
        assert!((early - late).length() < 0.05, "{early:?} {late:?}");
        assert!((early_heading - late_heading).abs() < 1e-3);
    }
}

/// re688: a speaker's page queues its mouth movements, the actor's flag
/// gates them, and blinks run on the event clock seeded by the actor id.
type FaceTrace = Vec<(f32, Option<f32>, Option<f32>)>;
fn face_run(lip_flap: bool) -> (Player, FaceTrace) {
    face_run_with(lip_flap, crate::face::SpeechRule::Page, &[300])
}
fn face_run_with(
    lip_flap: bool,
    rule: crate::face::SpeechRule,
    confirms: &[usize],
) -> (Player, FaceTrace) {
    let mut code = vec![0];
    if !lip_flap {
        code.extend([0x7C, 0]);
        code.extend(formats::event::OWNER_ACTOR.to_le_bytes());
    }
    code.extend([0x1d, 0x00, 0x80, 0x23, 0]);
    let mut p = Player::start(
        data(vec![block(NPC, &[(0, 0xffff), (1, 77)], &[1], &code)]),
        77,
        setup(),
    )
    .unwrap();
    p.set_speech_rule(rule);
    let mut trace = vec![];
    for frame in 0..600 {
        if confirms.contains(&frame) {
            p.confirm();
        }
        p.step(2. / 60., &flat);
        let face = p.actor(NPC).unwrap().face;
        trace.push((p.clock(), face.blink, face.mouth));
    }
    (p, trace)
}

#[test]
fn speaker_pages_queue_lip_flap_and_blinks_follow_the_event_clock() {
    let (p, trace) = face_run(true);
    assert_eq!(face_run(true).1, trace, "the same run replays exactly");
    let npc = p.actor(NPC).unwrap().face;
    // "Page one." and "Page two." each queue one movement.
    let report = p.face_report();
    assert_eq!((report.lines, report.mouths, report.speakers), (2, 2, 1));
    assert_eq!(npc.mouth, Some(trace[300].0), "the second page's mouth");
    // Every actor's first blink is 120 ticks in; later ones are seeded by
    // the actor id, so the player and the NPC part ways.
    assert_eq!(trace.iter().find_map(|t| t.1), Some(122.));
    let player = p.actor(PLAYER_ACTOR).unwrap().face;
    assert!(report.blinks >= 4 && report.blinkers == 2);
    assert_ne!(player.blink, npc.blink);
    // Op 0x7C off: the text still shows, the mouth never moves.
    let (quiet, _) = face_run(false);
    let report = quiet.face_report();
    assert_eq!((report.lines, report.mouths), (2, 0));
    assert_eq!(quiet.actor(NPC).unwrap().face.mouth, None);
}

/// re699: the client's message rule voices the whole message once and the
/// closed window rests its speaker's mouth; the default page rule is
/// re688's and leaves the mouth alone at the close.
#[test]
fn message_rule_voices_once_and_the_closed_window_rests_the_mouth() {
    use crate::face::SpeechRule;
    let (page, page_trace) = face_run_with(true, SpeechRule::Page, &[300, 310]);
    let report = page.face_report();
    assert_eq!((report.lines, report.mouths), (2, 2));
    assert_eq!(page.actor(NPC).unwrap().face.mouth_rest, None);
    let (message, trace) = face_run_with(true, SpeechRule::Message, &[300, 310]);
    assert_eq!(
        face_run_with(true, SpeechRule::Message, &[300, 310]).1,
        trace
    );
    // "Page one." + "Page two." is one line of 18 characters: one movement,
    // at the first update after the message opened.
    let report = message.face_report();
    assert_eq!((report.lines, report.mouths, report.speakers), (1, 1, 1));
    let face = message.actor(NPC).unwrap().face;
    assert_eq!(face.mouth, Some(trace[0].0));
    // The window closed at the confirm before frame 310.
    assert_eq!(face.mouth_rest, Some(trace[309].0));
    // Blinks do not depend on the rule.
    let blinks = |t: &FaceTrace| t.iter().map(|f| f.1).collect::<Vec<_>>();
    assert_eq!(blinks(&trace), blinks(&page_trace));
    // Op 0x7C off: still one line, and the mouth never moves.
    let (quiet, _) = face_run_with(false, SpeechRule::Message, &[300, 310]);
    let report = quiet.face_report();
    assert_eq!((report.lines, report.mouths), (1, 0));
    assert_eq!(quiet.actor(NPC).unwrap().face.mouth, None);
}

/// re871: an update request (op 0x43 sub 0) sends zone work 0x1001; the
/// reply served for that option replaces the event parameters (zone work
/// 0x1002..0x1009), an option without one leaves them.
#[test]
fn an_update_request_takes_its_served_reply() {
    // 0x1001 = 843; request; wait; 0x1001 = 7; request; wait; end.
    let code = [
        0x00, 0x03, 0x01, 0x10, 0x00, 0x80, 0x43, 0x00, 0x43, 0x01, 0x03, 0x01, 0x10, 0x01, 0x80,
        0x43, 0x00, 0x43, 0x01, 0x21,
    ];
    let run = |replies: &[EventUpdate]| {
        let npc = block(NPC, &[(0, 0xffff), (1, 77)], &[843, 7], &code);
        let mut s = setup();
        s.params = [1, 2, 3, 4, 5, 6, 7, 8];
        let mut p = Player::start(data(vec![npc]), 77, s).unwrap();
        p.set_event_updates(replies);
        for _ in 0..10 {
            p.step(1. / 60., &flat);
        }
        assert!(p.finished());
        assert_eq!(p.updates_sent(), [843, 7]);
        (2..10).map(|i| p.zone_work(i)).collect::<Vec<i32>>()
    };
    assert_eq!(run(&[]), [1, 2, 3, 4, 5, 6, 7, 8]);
    let reply = EventUpdate {
        option: 843,
        params: [258, 8, 0, 1, 0, 0, 0, 1],
    };
    assert_eq!(run(&[reply]), reply.params);
    let other = EventUpdate {
        option: 7,
        params: [9; 8],
    };
    assert_eq!(run(&[reply, other]), [9; 8]);
}

/// Op 0x6C: 128 is a solid actor, as the scripts that fade a cast in use it.
#[test]
fn an_actor_faded_to_128_is_solid() {
    for (operand, alpha) in [(0, 0.), (64, 0.5), (128, 1.), (255, 1.)] {
        let mut code = vec![0, 0x6C];
        code.extend(PLAYER_ACTOR.to_le_bytes());
        code.extend(0x8000u16.to_le_bytes());
        code.extend(0x8001u16.to_le_bytes());
        code.push(0);
        let mut p = Player::start(
            data(vec![block(
                NPC,
                &[(0, 0xffff), (1, 77)],
                &[operand, 1],
                &code,
            )]),
            77,
            setup(),
        )
        .unwrap();
        for _ in 0..4 {
            p.step(1. / 60., &flat);
        }
        assert_eq!(p.actor(PLAYER_ACTOR).unwrap().alpha, alpha, "{operand}");
    }
}
