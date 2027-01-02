//! re735: field doors through the authority (SPEC-field-doors): talk opens
//! a door, a closed door blocks the body and an open one lets it through,
//! the hold runs out and the door closes once the doorway is clear, gated
//! doors give the locked message, and door state never reaches a
//! checkpoint.
use super::*;
use crate::field_doors::{self as fd, Catalog, Door, ZoneDoors};
use std::sync::Arc;

const DOOR: u32 = 0x010e60aa;

fn catalog(id: u32) -> Arc<Catalog> {
    Arc::new(Catalog {
        floors: Vec::new(),
        zones: vec![ZoneDoors {
            zone: 230,
            // A doorway across the walk at z = 5, 2.4 m wide, 3 m tall.
            doors: vec![Door {
                id,
                name: "Door:Helbort's Blades".into(),
                tag: *b"_6ep",
                centre: Vec3::new(0., 1.5, 5.),
                extent: Vec3::new(2.4, 3., 0.15),
                yaw: 0.,
                locked: false,
                opens: Vec::new(),
            }],
            locked: Some("The door is locked..."),
            lines: Vec::new(),
        }],
    })
}

fn sandoria(id: u32) -> Authority {
    let scene = crate::campaign::SOUTHERN_SAN_DORIA;
    let area = Arc::new(
        crate::area::Definition::new_with_spawn(
            crate::area::Binding {
                scene,
                area_ordinal: 230,
                entity_slot: 6964,
                entity_source: 91,
                area_source: 92,
            },
            vec![crate::area::Actor {
                id: 0x010e6011,
                source_row: 16,
                name: "Guard".into(),
                home: Vec3::new(40., 0., -40.),
                radius: 0.3,
                height: 1.8,
                role: crate::area::Role::Interactable,
            }],
            Vec3::new(0., 0., 1.5),
        )
        .unwrap(),
    );
    Authority::new_area(
        CollisionWorld::new([
            [[-200., 0., -200.], [200., 0., 200.], [200., 0., -200.]],
            [[-200., 0., -200.], [-200., 0., 200.], [200., 0., 200.]],
        ]),
        Vec2::new(0., 1.5),
        scene,
        area,
    )
    .unwrap()
    .with_field_doors(catalog(id))
}

fn send(server: &mut Authority, command: Command) -> bool {
    let bytes = Request {
        sequence: server.next_sequence(),
        command,
    }
    .encode()
    .unwrap();
    server.receive(&bytes).unwrap()
}

/// Walk toward +z (camera yaw pi) for `seconds`, then stop.
fn walk(host: &mut Authority, seconds: f32) {
    send(
        host,
        Command::Input {
            movement: Vec2::Y,
            yaw: std::f32::consts::PI,
        },
    );
    for _ in 0..(seconds * 60.) as usize {
        host.advance(1. / 60.).unwrap();
    }
    send(
        host,
        Command::Input {
            movement: Vec2::ZERO,
            yaw: std::f32::consts::PI,
        },
    );
    host.advance(1. / 60.).unwrap();
}

fn place(host: &mut Authority, z: f32) {
    host.state.player = crate::collision::Player::new(Vec3::new(0., 0., z));
}

#[test]
fn talking_to_a_door_opens_it_and_lets_the_body_through() {
    let mut host = sandoria(DOOR);
    place(&mut host, 1.5);
    walk(&mut host, 2.);
    let z = host.state.player.position.z;
    assert!(z > 4. && z < 4.6, "the closed door stops the body at {z}");
    assert!(!host.state.field_doors.is_open(DOOR));
    assert!(send(&mut host, Command::Interact));
    assert!(host.state.field_doors.is_open(DOOR));
    let w: Vec<_> = host.state.field_doors.writes_after(0).copied().collect();
    assert_eq!(w.len(), 1);
    assert_eq!((w[0].id, w[0].status), (DOOR, fd::OPEN));
    walk(&mut host, 2.);
    assert!(
        host.state.player.position.z > 6.,
        "{:?}",
        host.state.player.position
    );
    // The hold runs out with the body clear of the doorway: it closes.
    for _ in 0..fd::HOLD_TICKS {
        host.advance(1. / 60.).unwrap();
    }
    assert!(!host.state.field_doors.is_open(DOOR));
    let last = *host
        .state
        .field_doors
        .writes_after(w[0].serial)
        .next()
        .unwrap();
    assert_eq!(last.status, fd::CLOSE);
    assert!(last.tick - w[0].tick >= fd::HOLD_TICKS);
    // Closed behind: walking back stops at the far face.
    send(
        &mut host,
        Command::Input {
            movement: Vec2::Y,
            yaw: 0.,
        },
    );
    for _ in 0..120 {
        host.advance(1. / 60.).unwrap();
    }
    let z = host.state.player.position.z;
    assert!(z > 5.4 && z < 6., "the door closed behind at {z}");
}

#[test]
fn without_a_target_the_closer_of_door_and_person_answers() {
    for (guard, opens) in [(4., true), (0.8, false)] {
        let mut host = sandoria(DOOR);
        place(&mut host, 3.5);
        host.state.as_mut().npcs[0].position = Vec3::new(guard, 0., 3.5);
        host.state.as_mut().npcs[0].pages = vec!["Halt.".into()];
        let door = host.state.field_doors.door(DOOR).unwrap();
        let near = door.footprint_distance(host.state.player.position);
        assert!(near > 0.8 && near < 2., "{near}");
        assert!(send(&mut host, Command::Interact));
        assert_eq!(host.state.field_doors.is_open(DOOR), opens, "{guard}");
    }
}

#[test]
fn a_targeted_door_answers_and_a_door_out_of_reach_does_not() {
    let mut host = sandoria(DOOR);
    place(&mut host, -3.);
    assert!(send(&mut host, Command::SelectTarget(Some(DOOR))));
    assert_eq!(host.state.selected_target, Some(DOOR));
    // 8 m away: nothing answers.
    assert!(!send(&mut host, Command::Interact));
    assert!(!host.state.field_doors.is_open(DOOR));
    place(&mut host, 3.);
    assert!(send(&mut host, Command::Interact));
    assert!(host.state.field_doors.is_open(DOOR));
}

#[test]
fn a_gated_door_gives_the_locked_message_and_stays_shut() {
    let id = crate::nation_events::AUDIENCE_CHAMBER.id;
    let mut host = sandoria(id);
    place(&mut host, 3.5);
    assert!(send(&mut host, Command::Interact));
    assert!(!host.state.field_doors.is_open(id));
    assert_eq!(host.state.field_doors.writes_after(0).count(), 0);
    assert!(host.state.battle.entries().iter().any(|e| matches!(
        e.kind,
        crate::battle::Kind::PassageBlocked("The door is locked...")
    )));
    walk(&mut host, 2.);
    assert!(host.state.player.position.z < 4.6);
}

#[test]
fn door_state_is_session_presentation_only() {
    let mut opened = sandoria(DOOR);
    let mut closed = sandoria(DOOR);
    place(&mut opened, 3.);
    place(&mut closed, 3.);
    assert!(send(&mut opened, Command::Interact));
    assert!(opened.state.field_doors.is_open(DOOR));
    // Opening the door changed no durable state.
    assert_eq!(opened.checkpoint(), closed.checkpoint());
    // A restored session starts with every door closed.
    let mut restored = sandoria(DOOR);
    restored.restore(opened.checkpoint()).unwrap();
    assert!(!restored.state.field_doors.is_open(DOOR));
    // Without the catalog the door is not there at all.
    let plain = Authority::new(
        CollisionWorld::new([
            [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
            [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
        ]),
        Vec2::ZERO,
    )
    .unwrap();
    assert!(plain.state.field_doors.doors().is_empty());
}

/// re737: a door whose actor the authority serves itself (here the area's
/// guard row) answers through the authority, whether that actor stands beside
/// the door or its spot is elsewhere: a mission door is used at the door.
#[test]
fn a_door_the_authority_serves_yields_to_its_actor_in_reach() {
    let guard = 0x010e6011;
    let blocked = |host: &Authority| {
        host.state
            .battle
            .entries()
            .iter()
            .any(|e| matches!(e.kind, crate::battle::Kind::PassageBlocked(_)))
    };
    // The actor's spot far away: the door itself is its actor.
    let mut far = sandoria(guard);
    place(&mut far, 3.5);
    far.state.selected_target = Some(guard);
    assert!(send(&mut far, Command::Interact));
    let served = far
        .state
        .npcs
        .iter()
        .any(|n| n.id == guard && !n.pages.is_empty());
    assert_eq!(blocked(&far), !served);
    assert!(!far.state.field_doors.is_open(guard));
    // The actor beside the door: the door yields to it.
    let mut near = sandoria(guard);
    place(&mut near, 3.5);
    let npc = near.state.npcs.iter_mut().find(|n| n.id == guard).unwrap();
    npc.position = Vec3::new(1., 0., 3.5);
    let served = !npc.pages.is_empty();
    near.state.selected_target = Some(guard);
    send(&mut near, Command::Interact);
    assert!(!near.state.field_doors.is_open(guard));
    assert_eq!(blocked(&near), !served);
    // The closed box still blocks the body.
    walk(&mut near, 2.);
    assert!(near.state.player.position.z < 4.6);
}

/// re737: a door the bake locks by policy (a lever or event door the
/// authority does not serve) answers like a gated one.
#[test]
fn a_lever_or_event_door_gives_the_locked_message_and_stays_shut() {
    let mut c = (*catalog(DOOR)).clone();
    c.zones[0].doors[0].locked = true;
    c.zones[0].doors[0].name = "Brass Door".into();
    let mut host = sandoria(DOOR).with_field_doors(Arc::new(c));
    place(&mut host, 3.5);
    assert!(send(&mut host, Command::Interact));
    assert!(!host.state.field_doors.is_open(DOOR));
    assert_eq!(host.state.field_doors.writes_after(0).count(), 0);
    assert!(host.state.battle.entries().iter().any(|e| matches!(
        e.kind,
        crate::battle::Kind::PassageBlocked("The door is locked...")
    )));
    walk(&mut host, 2.);
    assert!(host.state.player.position.z < 4.6);
}

/// re744: a Brass Door its Handle opens. Talking to the door gives the
/// zone's message; the handle beside it pulls and opens the door, and the
/// body walks through.
#[test]
fn a_lever_opens_its_door_through_the_authority() {
    const HANDLE: u32 = 0x010e60ab;
    let mut cat = (*catalog(DOOR)).clone();
    cat.zones[0].locked = Some("The door is firmly shut.");
    cat.zones[0].doors[0].locked = true;
    cat.zones[0].doors.push(Door {
        id: HANDLE,
        name: "Handle".into(),
        tag: *b"_6eq",
        centre: Vec3::new(2., 1.1, 3.),
        extent: Vec3::new(0.32, 0.33, 0.73),
        yaw: 0.,
        locked: false,
        opens: vec![DOOR],
    });
    let mut host = sandoria(DOOR).with_field_doors(Arc::new(cat));
    place(&mut host, 3.5);
    assert!(send(&mut host, Command::SelectTarget(Some(DOOR))));
    assert!(send(&mut host, Command::Interact));
    assert!(!host.state.field_doors.is_open(DOOR));
    assert!(host.state.battle.entries().iter().any(|e| matches!(
        e.kind,
        crate::battle::Kind::PassageBlocked("The door is firmly shut.")
    )));
    host.state.player = crate::collision::Player::new(Vec3::new(1.5, 0., 2.));
    assert!(send(&mut host, Command::SelectTarget(Some(HANDLE))));
    assert!(send(&mut host, Command::Interact));
    assert!(host.state.field_doors.is_open(HANDLE));
    assert!(host.state.field_doors.is_open(DOOR));
    let w: Vec<_> = host
        .state
        .field_doors
        .writes_after(0)
        .map(|w| (w.id, w.status))
        .collect();
    assert_eq!(w, vec![(HANDLE, fd::OPEN), (DOOR, fd::OPEN)]);
    place(&mut host, 3.);
    walk(&mut host, 2.);
    assert!(
        host.state.player.position.z > 6.,
        "{:?}",
        host.state.player.position
    );
}

/// re747: the area's closed floor slabs join its collision when the field
/// doors are configured (once), so every body stands on them; other zones'
/// slabs and a catalog without slabs leave the collision as it was.
#[test]
fn closed_floor_slabs_join_the_area_collision() {
    let slab = |zone: u16| {
        let mut c = (*catalog(DOOR)).clone();
        c.floors = vec![fd::ZoneFloors {
            zone,
            floors: vec![fd::Floor {
                tag: *b"_6ez",
                centre: Vec3::new(0., 0.2, 10.),
                extent: Vec3::new(4., 0.2, 4.),
                yaw: 0.5,
            }],
        }];
        Arc::new(c)
    };
    let plain = sandoria(DOOR);
    let base = plain.state.collision.triangle_count();
    let ground = |host: &Authority| {
        host.state
            .collision
            .ground(Vec2::new(0., 10.), 1.)
            .map(|g| g.height)
    };
    assert_eq!(ground(&plain), Some(0.));
    let other = sandoria(DOOR).with_field_doors(slab(231));
    assert_eq!(other.state.collision.triangle_count(), base);
    let fresh = Authority::new_area(
        CollisionWorld::new([
            [[-200., 0., -200.], [200., 0., 200.], [200., 0., -200.]],
            [[-200., 0., -200.], [-200., 0., 200.], [200., 0., 200.]],
        ]),
        Vec2::new(0., 1.5),
        crate::campaign::SOUTHERN_SAN_DORIA,
        plain.state.area.clone().unwrap(),
    )
    .unwrap()
    .with_field_doors(slab(230));
    assert_eq!(fresh.state.collision.triangle_count(), base + 2);
    assert!((ground(&fresh).unwrap() - 0.3).abs() < 1e-5);
    // A second configuration adds nothing more.
    let again = fresh.with_field_doors(slab(230));
    assert_eq!(again.state.collision.triangle_count(), base + 2);
    // The body steps up onto the plate.
    let mut host = again;
    place(&mut host, 6.);
    walk(&mut host, 1.);
    let p = host.state.player.position;
    assert!(p.z > 8.5 && (p.y - 0.3).abs() < 1e-3, "{p:?}");
}

/// Norg's Oaken Door (the rc19 report): the zone's walls hold the door's own
/// leaf, and the mission's actor stood on top of it, out of reach and of
/// sight, while the door gave way to the actor. The door is selected and used
/// as the door.
#[test]
fn a_mission_actor_inside_or_on_its_door_is_reached_at_the_door() {
    let guard = 0x010e6011;
    let mut host = sandoria(guard);
    // The leaf as walls: both faces and the top, z 4.925 to 5.075.
    let mut walls = vec![
        [[-200., 0., -200.], [200., 0., 200.], [200., 0., -200.]],
        [[-200., 0., -200.], [-200., 0., 200.], [200., 0., 200.]],
        [[-1.2, 3., 4.925], [1.2, 3., 5.075], [1.2, 3., 4.925]],
        [[-1.2, 3., 4.925], [-1.2, 3., 5.075], [1.2, 3., 5.075]],
    ];
    for z in [4.925, 5.075] {
        walls.push([[-1.2, 0., z], [1.2, 0., z], [1.2, 3., z]]);
        walls.push([[-1.2, 0., z], [1.2, 3., z], [-1.2, 3., z]]);
    }
    host.state.as_mut().collision = Arc::new(CollisionWorld::new(walls));
    for y in [0., 3.] {
        let npc = host
            .state
            .as_mut()
            .npcs
            .iter_mut()
            .find(|n| n.id == guard)
            .unwrap();
        npc.position = Vec3::new(0., y, 5.);
        npc.pages = vec!["Nothing.".into()];
        let npc = npc.clone();
        place(&mut host, 3.5);
        let feet = host.state.player.position;
        // Inside the leaf a line to it crosses a wall, on top of it it is out
        // of reach.
        let (eye, spot) = (feet + Vec3::Y, npc.position + Vec3::Y);
        assert!(
            host.state.collision.segment_hit(eye, spot).is_some()
                || npc.position.distance(feet) > 2.5
        );
        assert!(host.state.target_in_sight(&npc));
        assert!(send(&mut host, Command::SelectTarget(None)));
        assert!(send(&mut host, Command::SelectTarget(Some(guard))));
        assert!(send(&mut host, Command::Interact), "actor at {y}");
        assert_eq!(host.state.conversation.npc_id(), Some(guard));
        send(&mut host, Command::CloseDialogue);
        // Out of the door's reach nobody answers.
        place(&mut host, -3.);
        assert!(!send(&mut host, Command::Interact));
    }
}

/// Bostaunieux Oubliette's Sewer Lid: the floor over the way down while it
/// is closed, nobody's obstacle, and no floor once it is opened by talk, so
/// the character drops to the lower level; it closes again behind them. The
/// lid is a slab in a cache baked before it had a door
/// (`Catalog::with_lids`).
#[test]
fn the_sewer_lid_opens_the_way_down() {
    const LID: u32 = 0x010a_710a;
    let scene = crate::warp_network::scene(167).unwrap();
    let area = Arc::new(
        crate::area::Definition::new_with_spawn(
            crate::area::Binding {
                scene,
                area_ordinal: 167,
                entity_slot: 6887,
                entity_source: 91,
                area_source: 92,
            },
            vec![crate::area::Actor {
                id: 0x010a_7fff,
                source_row: 16,
                name: "Far row".into(),
                home: Vec3::new(40., 17.9, 60.),
                radius: 0.3,
                height: 1.8,
                role: crate::area::Role::Interactable,
            }],
            Vec3::new(-19., 17.9, 15.),
        )
        .unwrap(),
    );
    // An upper floor at 17.9 with a 2 m hole at the lid, a lower floor at 4.
    let quad = |x0: f32, x1: f32, z0: f32, z1: f32, y: f32| {
        [
            [[x0, y, z0], [x1, y, z1], [x1, y, z0]],
            [[x0, y, z0], [x0, y, z1], [x1, y, z1]],
        ]
    };
    let floors = [
        quad(-100., 100., -100., 19., 17.9),
        quad(-100., 100., 21., 100., 17.9),
        quad(-100., -20., 19., 21., 17.9),
        quad(-18., 100., 19., 21., 17.9),
        quad(-100., 100., -100., 100., 4.),
    ];
    let slabs = Catalog {
        zones: Vec::new(),
        floors: vec![fd::ZoneFloors {
            zone: 167,
            floors: vec![fd::Floor {
                tag: *b"_4n2",
                centre: Vec3::new(-19., 17.9, 20.),
                extent: Vec3::new(2., 0.2, 2.),
                yaw: 0.,
            }],
        }],
    };
    let catalog = slabs.with_lids();
    assert!(catalog.floors(167).is_empty());
    assert_eq!(catalog.zone(167).unwrap().doors[0].id, LID);
    let mut host = Authority::new_area(
        CollisionWorld::new(floors.into_iter().flatten()),
        Vec2::new(-19., 15.),
        scene,
        area,
    )
    .unwrap()
    .with_field_doors(Arc::new(catalog));
    // Closed: it is walked over.
    host.state.player = crate::collision::Player::new(Vec3::new(-19., 17.9, 18.));
    walk(&mut host, 0.4);
    let on = host.state.player.position;
    assert!(on.z > 19.2 && (on.y - 18.).abs() < 0.05, "{on:?}");
    // Opened, the character on it drops through.
    host.state.player = crate::collision::Player::new(Vec3::new(-19., 18., 20.));
    assert!(send(&mut host, Command::SelectTarget(Some(LID))));
    assert!(send(&mut host, Command::Interact));
    assert!(host.state.field_doors.is_open(LID));
    for _ in 0..180 {
        host.advance(1. / 60.).unwrap();
    }
    let landed = host.state.player.position;
    assert!(
        (landed.y - 4.).abs() < 0.05,
        "{landed:?} {:?}",
        host.state.player.motion
    );
    for _ in 0..fd::HOLD_TICKS {
        host.advance(1. / 60.).unwrap();
    }
    assert!(!host.state.field_doors.is_open(LID), "closed again");
    assert!(host
        .state
        .collision
        .ground(Vec2::new(-19., 20.), 18.5)
        .is_some_and(|g| g.height > 17.));
}

/// Aht Urhgan Whitegate's Walahra Temple, the way its door is baked: a
/// mission speaks through the door, and nobody is kept out of the temple.
fn temple(id: u32, tag: [u8; 4]) -> Authority {
    let scene = crate::aht_urhgan_zones::AHT_URHGAN_WHITEGATE.scene;
    let area = crate::area::Definition::new_with_spawn(
        crate::area::Binding {
            scene,
            area_ordinal: 50,
            entity_slot: 6770,
            entity_source: 91,
            area_source: 92,
        },
        vec![crate::area::Actor {
            id,
            source_row: id & 0xfff,
            name: "Door: Walahra Temple".into(),
            home: Vec3::new(40., 0., -40.),
            radius: 0.3,
            height: 1.8,
            role: crate::area::Role::Interactable,
        }],
        Vec3::new(0., 0., 1.5),
    );
    let mut doors = (*catalog(id)).clone();
    doors.zones[0].zone = 50;
    doors.zones[0].doors[0].tag = tag;
    Authority::new_area(
        CollisionWorld::new([
            [[-200., 0., -200.], [200., 0., 200.], [200., 0., -200.]],
            [[-200., 0., -200.], [-200., 0., 200.], [200., 0., 200.]],
        ]),
        Vec2::new(0., 1.5),
        scene,
        Arc::new(area.unwrap()),
    )
    .unwrap()
    .with_field_doors(Arc::new(doors))
}

#[test]
fn a_door_nobody_is_kept_out_of_opens_though_a_mission_speaks_through_it() {
    use crate::toau_missions as tm;
    let door = tm::WALAHRA_DOOR;
    let used = |tag: [u8; 4], pages: &[&str]| {
        let mut host = temple(door, tag);
        host.state.npcs[0].pages = pages.iter().map(|p| p.to_string()).collect();
        place(&mut host, 3.5);
        send(&mut host, Command::SelectTarget(Some(door)));
        send(&mut host, Command::Interact);
        let (open, talks) = (
            host.state.field_doors.is_open(door),
            host.state.conversation.is_open(),
        );
        (open, talks)
    };
    let stage = tm::STAGES.iter().find(|s| s.actor == door).unwrap();
    // Nothing due there: the door opens and says nothing.
    assert_eq!(used(*b"_1e3", &[stage.early]), (true, false));
    assert_eq!(used(*b"_1e3", &[stage.after]), (true, false));
    // The step that waits there speaks, and the door opens.
    assert_eq!(used(*b"_1e3", &[stage.prompt]), (true, true));
    // Any other mission door stays shut and speaks.
    assert_eq!(used(*b"_1e0", &[stage.early]), (false, true));
}
