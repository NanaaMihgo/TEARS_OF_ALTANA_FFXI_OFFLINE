use super::*;

/// A type-7 payload (record header excluded) with the given middle-section
/// commands; the first and last sections are lone terminators.
fn payload(length: u16, commands: &[Vec<u8>]) -> Vec<u8> {
    let mut middle = Vec::new();
    for c in commands {
        middle.extend(c);
    }
    middle.extend([0, 1, 0, 0]);
    let first = 0x20;
    let second = first + 4;
    let third = second + middle.len();
    let mut out = vec![0; 0x20];
    for (i, o) in [first, second, third].into_iter().enumerate() {
        out[0x10 + 4 * i..0x14 + 4 * i].copy_from_slice(&((o + 0x10) as u32).to_le_bytes());
    }
    out[0x1C..0x1E].copy_from_slice(&length.to_le_bytes());
    out.extend([0, 1, 0, 0]);
    out.extend(middle);
    out.extend([0, 1, 0, 0]);
    while !out.len().is_multiple_of(16) {
        out.push(0);
    }
    out
}

fn part_command(op: u8, delay: u16, duration: u16, target: [f32; 3], part: u32) -> Vec<u8> {
    let mut c = vec![op, 6, 0, 0];
    c.extend(delay.to_le_bytes());
    c.extend(duration.to_le_bytes());
    for v in target {
        c.extend(v.to_le_bytes());
    }
    c.extend(part.to_le_bytes());
    c
}

fn sound(name: &[u8; 4]) -> Vec<u8> {
    let mut c = vec![0x0B, 8, 0, 0, 0, 0, 0, 0];
    c.extend(name);
    c.extend([0; 20]);
    c
}

#[test]
fn a_door_program_keeps_its_part_tracks_on_the_scheduler_clock() {
    // Owned shape (Metalworks door `open`): a sound, then two leaves that
    // swing together; each delay is the wait after its command.
    let bytes = payload(
        70,
        &[
            vec![1, 2, 0, 0, 0, 0, 0, 0],
            sound(b"9021"),
            part_command(0x0D, 0, 70, [0., -1.396, 0.], 0),
            part_command(0x0D, 70, 70, [0., 1.396, 0.], 1),
            part_command(0x0C, 0, 10, [0.5, 0., 0.], 1),
        ],
    );
    let p = program(&bytes).unwrap();
    assert_eq!(p.length, 70);
    // The sound is unresolved until the zone bake looks its name up.
    assert_eq!(
        p.sounds,
        vec![DoorSound {
            at: 0,
            name: *b"9021",
            wave: None
        }]
    );
    // A sound after a 5-tick wait starts at tick 5.
    let late = payload(5, &[vec![1, 2, 0, 0, 5, 0, 0, 0], sound(b"9014")]);
    assert_eq!(program(&late).unwrap().sounds[0].at, 5);
    assert_eq!(p.tracks.len(), 3);
    assert_eq!((p.tracks[0].start, p.tracks[0].duration), (0, 70));
    assert_eq!((p.tracks[1].start, p.tracks[1].part), (0, 1));
    assert_eq!(p.tracks[2].start, 70);
    assert_eq!(p.tracks[2].kind, TrackKind::Translate);
    // Any other command refuses the program.
    let other = payload(1, &[vec![0x2C, 2, 0, 0, 0, 0, 0, 0]]);
    assert!(program(&other).is_err());
}

fn door() -> Door {
    let open = Program {
        length: 70,
        tracks: vec![Track {
            part: 0,
            kind: TrackKind::Rotate,
            start: 0,
            duration: 70,
            target: [0., -1.4, 0.],
        }],
        sounds: vec![DoorSound {
            at: 0,
            name: *b"9021",
            wave: Some(9021),
        }],
    };
    let mut close = open.clone();
    close.tracks[0].target = [0.; 3];
    Door {
        tag: *b"_6lc",
        parts: vec![Part {
            translation: [10., 2., -3.],
            rotation: [0., 0.5, 0.],
            scale: [1., 1., 0.948],
            corners: vec![[10., -2., -3.]; 3],
        }],
        open,
        close,
    }
}

#[test]
fn status_changes_swing_a_door_linearly_and_a_repeat_starts_nothing() {
    let d = door();
    let mut pose = DoorPose::new(1);
    assert!(pose.set_status(&d, 8, 10.));
    assert!(!pose.set_status(&d, 8, 11.), "the same status is no change");
    pose.advance(10.);
    assert_eq!(pose.rotation[0], [0.; 3]);
    pose.advance(45.);
    assert!(
        (pose.rotation[0][1] + 0.7).abs() < 1e-5,
        "{:?}",
        pose.rotation
    );
    pose.advance(200.);
    assert_eq!(pose.rotation[0], [0., -1.4, 0.]);
    assert!(!pose.moving(), "the open pose persists after the program");
    // Closing interpolates from wherever the part is.
    assert!(pose.set_status(&d, 9, 300.));
    pose.advance(335.);
    assert!((pose.rotation[0][1] + 0.7).abs() < 1e-5);
    // An open arriving mid-close restarts from the current value.
    assert!(pose.set_status(&d, 0x2D, 335.));
    pose.advance(405.);
    assert_eq!(pose.rotation[0], [0., -1.4, 0.]);
}

#[test]
fn the_closed_pose_places_corners_where_the_zone_mesh_has_them() {
    let d = door();
    let pose = DoorPose::new(1);
    let part = &d.parts[0];
    let m = pose.place(part, 0);
    let model = [0.3, 1.2, -0.4];
    let [x, y, z] = part.placement().transform_point(model);
    let world = glam::Vec3::new(x, -y, z);
    assert!((m.transform_point3(world) - world).length() < 1e-5);
    // An offset turns the corner about the part's own model origin.
    let mut open = DoorPose::new(1);
    open.rotation[0] = [0., 1.0, 0.];
    let moved = open.place(part, 0).transform_point3(world);
    let offset = placement_matrix([0.; 3], [0., 1.0, 0.], [1.; 3]).transform_point3(model.into());
    let [x, y, z] = part.placement().transform_point(offset.to_array());
    assert!((moved - glam::Vec3::new(x, -y, z)).length() < 1e-4);
}

#[test]
fn the_door_cache_round_trips_and_binds_actors() {
    let cache = DoorCache {
        zones: vec![ZoneDoors {
            zone: 237,
            source: [7; 32],
            actors: vec![(0x010ed055, *b"_6lc")],
            doors: vec![door()],
            waves: vec![Wave {
                wave: 9021,
                pcm: Arc::new(formats::bgw::Music {
                    rate: 22050,
                    channels: 1,
                    loop_start: None,
                    samples: vec![1, -2, 3, -4],
                }),
            }],
        }],
    };
    let bytes = cache.encode();
    let back = DoorCache::decode(&bytes).unwrap();
    assert_eq!(back, cache);
    assert_eq!(
        back.zone(237).unwrap().door_of(0x010ed055).unwrap().tag,
        *b"_6lc"
    );
    assert!(back.zone(237).unwrap().door_of(0x010ed056).is_none());
    assert!(DoorCache::decode(&bytes[..bytes.len() - 1]).is_err());
    assert_eq!(back.zone(237).unwrap().pcm(9021).unwrap().samples.len(), 4);
    // An unresolved sound keeps its name and no wave.
    let mut unresolved = cache.clone();
    unresolved.zones[0].doors[0].open.sounds[0].wave = None;
    let back = DoorCache::decode(&unresolved.encode()).unwrap();
    assert_eq!(back.zones[0].doors[0].open.sounds[0].wave, None);
    // A version-1 cache (no sound timing, no waves) is refused.
    let mut v1 = bytes.clone();
    v1[8..12].copy_from_slice(&1u32.to_le_bytes());
    assert!(DoorCache::decode(&v1).unwrap_err().contains("rebake"));
}

/// Owned Metalworks (zone 237): `_6lc` is a two-leaf door whose `open`
/// swings both leaves about the vertical axis over the scheduler length.
#[test]
fn owned_metalworks_door_bakes_two_swinging_leaves() {
    let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
        return;
    };
    let root = std::path::PathBuf::from(root);
    let tables = formats::ftable::FileTables::open(&root).unwrap();
    let r = tables.resolve(100 + 237).unwrap();
    let bytes = std::fs::read(formats::ftable::FileTables::path_for(&root, &r)).unwrap();
    let literal = std::fs::read(root.join("ROM/0/75.DAT")).unwrap();
    let calibration = std::fs::read(root.join("ROM/0/126.DAT")).unwrap();
    let mut log = Vec::new();
    let zone = bake_zone(
        237,
        &bytes,
        &literal,
        &calibration,
        &[(1, *b"_6lc")],
        &mut log,
    )
    .unwrap();
    let d = zone.door_of(1).unwrap();
    assert_eq!(d.parts.len(), 2);
    assert!(d.parts.iter().all(|p| !p.corners.is_empty()));
    assert_eq!(d.open.tracks.len(), 2);
    assert!(d
        .open
        .tracks
        .iter()
        .all(|t| t.kind == TrackKind::Rotate && t.start == 0));
    assert!(d.close.tracks.iter().all(|t| t.target == [0.; 3]));
    assert_eq!(d.open.length, d.open.tracks[0].duration);
    // Both programs start one door sound, resolved from the zone's own
    // type-0x3D chunk to a SeSep wave whose PCM the install holds.
    let d = d.clone();
    let mut zone = zone;
    for p in [&d.open, &d.close] {
        assert_eq!(p.sounds.len(), 1, "{:?}", p.sounds);
        assert!(p.sounds[0].wave.is_some(), "{:?}", p.sounds);
    }
    let wave = d.open.sounds[0].wave.unwrap();
    bake_waves(&mut zone, &root.canonicalize().unwrap(), &mut log);
    assert!(zone.pcm(wave).is_some(), "{log:?}");
}
