use super::*;
use formats::event::{script, text, OWNER_ACTOR, PLAYER_ACTOR};
use std::{collections::BTreeMap, sync::Arc};
const NPC: u32 = 0x010e6001;
fn player(main: &[u8]) -> Player {
    let mut code = vec![0];
    code.extend(main);
    let data = ZoneData {
        zone: 230,
        script: Arc::new(script::ScriptFile {
            blocks: vec![script::Block {
                actor: NPC,
                entries: vec![
                    script::Entry {
                        offset: 0,
                        id: 0xffff,
                    },
                    script::Entry { offset: 1, id: 77 },
                ],
                constants: vec![360],
                code,
            }],
        }),
        messages: Arc::new(text::MessageFile::from_strings(vec![])),
        effects: Arc::new(BTreeMap::new()),
        items: Arc::new(BTreeMap::new()),
    };
    let setup = Setup {
        player: Actor {
            id: PLAYER_ACTOR,
            name: "Player".into(),
            position: Vec3::ZERO,
            heading: 0.,
            spawned: false,
        },
        female: false,
        actors: vec![Actor {
            id: NPC,
            name: "Actual".into(),
            position: Vec3::ZERO,
            heading: 0.,
            spawned: false,
        }],
        camera: CameraView {
            eye: Vec3::new(0., 2., -5.),
            target: Vec3::ZERO,
            fov: 0.8,
            roll: 0.,
        },
        params: [0; 8],
    };
    Player::start_strict_with_warp_ground(data, 77, setup, &|_, _, _| Some(0.)).unwrap()
}
fn named(op: u8, name: [u8; 4]) -> Vec<u8> {
    let mut c = vec![op];
    c.extend(OWNER_ACTOR.to_le_bytes());
    c.extend(OWNER_ACTOR.to_le_bytes());
    c.extend(name);
    c
}
fn step(p: &mut Player) {
    p.step(1. / 60., &|_| Some(0.));
}
#[test]
fn named_bridge_real_wait_replies_and_old_host_receipts_are_not_interchangeable() {
    let mut code = vec![0x5b];
    code.extend(0x8000u16.to_le_bytes());
    code.extend(OWNER_ACTOR.to_le_bytes());
    code.extend(OWNER_ACTOR.to_le_bytes());
    code.extend(*b"poi1");
    code.extend(named(0x53, *b"poi1"));
    code.push(0);
    let mut p = player(&code);
    step(&mut p);
    let request = p.take_named_tasks(|_| true).pop().unwrap();
    assert!(matches!(
        request.action,
        NamedTaskAction::LoadStart { file: 32464, .. }
    ));
    assert!(!p.finished());
    let mut forged = request.clone();
    forged.target = PLAYER_ACTOR;
    assert!(p.reply_named_task(&forged, NamedTaskReply::Ready).is_err());
    p.reply_named_task(&request, NamedTaskReply::Ready).unwrap();
    assert!(p.reply_named_task(&request, NamedTaskReply::Ready).is_err());
    step(&mut p);
    let wait = p.take_named_tasks(|_| true).pop().unwrap();
    assert_eq!(wait.action, NamedTaskAction::Query);
    p.reply_named_task(&wait, NamedTaskReply::Busy).unwrap();
    step(&mut p);
    assert!(!p.finished());
    step(&mut p);
    let later = p.take_named_tasks(|_| true).pop().unwrap();
    assert!(later.serial > wait.serial);
    assert!(p.reply_named_task(&wait, NamedTaskReply::Ready).is_err());
    p.reply_named_task(&later, NamedTaskReply::Ready).unwrap();
    step(&mut p);
    assert!(p.completed());
    let mut other = player(&code);
    step(&mut other);
    assert!(other
        .reply_named_task(&request, NamedTaskReply::Ready)
        .is_err());
}
#[test]
fn named_bridge_normal_end_retains_async_start_but_abort_retracts_undispatched_work() {
    let mut code = named(0x2c, *b"tlk0");
    code.push(0);
    let mut p = player(&code);
    step(&mut p);
    assert!(p.finished());
    assert!(
        !p.completed(),
        "unacknowledged presentation work cannot claim a strict completion"
    );
    let requests = p.take_named_tasks(|_| true);
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].action, NamedTaskAction::Start);
    p.reply_named_task(&requests[0], NamedTaskReply::Ready)
        .unwrap();
    assert!(p.completed());
    assert!(p.take_named_tasks(|_| true).is_empty());
    let mut refused = player(&code);
    step(&mut refused);
    let request = refused.take_named_tasks(|_| true).pop().unwrap();
    refused
        .reply_named_task(
            &request,
            NamedTaskReply::Unavailable("provider unavailable after VM END".into()),
        )
        .unwrap();
    assert!(!refused.completed());
    assert!(refused.named_task_failure().is_some());
    assert!(refused
        .reply_named_task(&request, NamedTaskReply::Ready)
        .is_err());
    let mut code = named(0x2d, *b"beam");
    code.extend([0x1c, 0x01, 0x00, 0]);
    let mut p = player(&code);
    step(&mut p);
    p.abort();
    assert!(p.take_named_tasks(|_| true).is_empty());
}
#[test]
fn named_bridge_stop_and_wait_keep_typed_provider_scope_and_literal_name() {
    let mut code = named(0x50, *b"poi3");
    code.extend(named(0x51, *b"beam"));
    code.extend(named(0x54, *b"beam"));
    code.push(0);
    let mut p = player(&code);
    step(&mut p);
    let requests = p.take_named_tasks(|_| true);
    assert_eq!(requests.len(), 3);
    assert_eq!(
        (requests[0].scope, requests[0].action, requests[0].name),
        (NamedTaskScope::Actor, NamedTaskAction::Stop, *b"poi3")
    );
    assert_eq!(
        (requests[1].scope, requests[1].action),
        (NamedTaskScope::Area, NamedTaskAction::Stop)
    );
    assert_eq!(
        (requests[2].scope, requests[2].action),
        (NamedTaskScope::Area, NamedTaskAction::Query)
    );
    assert!(!p.finished());
    for request in &requests {
        p.reply_named_task(request, NamedTaskReply::Ready).unwrap();
    }
    step(&mut p);
    assert!(p.completed());
}

#[test]
fn named_bridge_busy_async_reply_cannot_duplicate_one_start() {
    let mut code = named(0x2c, *b"tlk0");
    code.extend([0x1c, 1, 0, 0]);
    let mut p = player(&code);
    step(&mut p);
    let request = p.take_named_tasks(|_| true).pop().unwrap();
    p.reply_named_task(&request, NamedTaskReply::Busy).unwrap();
    assert!(p.reply_named_task(&request, NamedTaskReply::Busy).is_err());
    let retry = p.take_named_tasks(|_| true);
    assert_eq!(retry.len(), 1);
    assert_eq!(retry[0], request);
    p.reply_named_task(&retry[0], NamedTaskReply::Ready)
        .unwrap();
    assert!(p.take_named_tasks(|_| true).is_empty());
    assert!(p
        .reply_named_task(&retry[0], NamedTaskReply::Ready)
        .is_err());
}

#[test]
fn named_bridge_replaced_thread_cannot_receive_old_load_answer() {
    let mut code = vec![0x5b];
    code.extend(0x8000u16.to_le_bytes());
    code.extend(OWNER_ACTOR.to_le_bytes());
    code.extend(OWNER_ACTOR.to_le_bytes());
    code.extend(*b"poi1");
    code.push(0);
    let mut p = player(&code);
    step(&mut p);
    let request = p.take_named_tasks(|_| true).pop().unwrap();
    let runner = p.actors.iter().position(|actor| actor.id == NPC).unwrap();
    p.actors[runner].threads[0] = Thread::free();
    assert!(p.take_named_tasks(|_| true).is_empty());
    assert_eq!(p.pending_named_tasks(), 0);
    assert!(p.reply_named_task(&request, NamedTaskReply::Ready).is_err());
}
