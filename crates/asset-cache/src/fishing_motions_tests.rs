//! re882: the fishing routines, clips and rods.
use super::*;
use crate::original_states::tests::clip;

fn step(family: &[u8; 3], start: u16, duration: u16, loops: u8) -> Step {
    Step {
        family: *family,
        start,
        duration,
        blend_in: 16,
        blend_out: 16,
        loops,
    }
}

#[test]
fn routines_are_named_by_show_and_end_or_hold() {
    assert_eq!(Show::Cast.routine(), *b"fsh0");
    assert_eq!(Show::PullLeft.routine(), *b"fsh9");
    assert_eq!(Show::PullRight.routine(), *b"fsh8");
    let ends: Vec<_> = Show::ALL.into_iter().filter(|s| s.ends()).collect();
    assert_eq!(
        ends,
        [
            Show::Caught,
            Show::RodBreaks,
            Show::LineBreaks,
            Show::Monster,
            Show::Stop
        ]
    );
    for s in Show::ALL {
        assert_eq!(s.line(), !s.ends(), "{s:?}");
    }
}

#[test]
fn steps_follow_their_starts_loops_and_holds() {
    // fsh0 as owned: fh0 once over 136, then the fh1 loop (19 x 140).
    let r = Routine {
        steps: vec![step(b"fh0", 0, 136, 1), step(b"fh1", 136, 140, 19)],
        length: 0,
    };
    let (i, s, t) = step_at(&r, 0.).unwrap();
    assert_eq!((i, s.family(), t), (0, *b"fh0", 0.));
    assert!((fraction(s, 68.) - 0.5).abs() < 1e-6);
    let (i, s, t) = step_at(&r, 206.).unwrap();
    assert_eq!((i, s.family(), t), (1, *b"fh1", 70.));
    assert!((fraction(s, t) - 0.5).abs() < 1e-6);
    assert!(!finished(&r, 136. + 140. * 19. - 1.));
    assert!(finished(&r, 136. + 140. * 19.));
    assert_eq!(fraction(s, 140. * 19.), 1.);
    // A forever loop wraps and never finishes.
    let hold = Routine {
        steps: vec![step(b"fh8", 0, 10, 1), step(b"fh2", 10, 76, 0)],
        length: 0,
    };
    assert!(!finished(&hold, 1e6));
    let (_, s, t) = step_at(&hold, 10. + 76. * 3. + 38.).unwrap();
    assert!((fraction(s, t) - 0.5).abs() < 1e-5);
}

#[test]
fn a_rod_without_a_family_holds_the_routine_s_earlier_clip_or_its_idle() {
    let routine = |steps| Routine { steps, length: 0 };
    let mut routines: Vec<_> = (0..ROUTINES)
        .map(|_| routine(vec![step(b"fh1", 0, 140, 0)]))
        .collect();
    // fsh1 asks fh8 then fh2; the rod has only fh2 (Tarutaru's rods).
    routines[1] = routine(vec![step(b"fh8", 0, 10, 1), step(b"fh2", 10, 76, 0)]);
    routines[6] = routine(vec![step(b"fh8", 0, 10, 1)]);
    let rod = Rod {
        model: 4,
        skeleton: Skeleton {
            tag: *b"sao ",
            record_offset: 0,
            header_word: 0,
            bones: Vec::new(),
            opaque_tail_len: 0,
        },
        parts: Vec::new(),
        images: Vec::new(),
        routines,
        clips: vec![
            clip(*b"fh10", 15, 0.2),
            clip(*b"fh20", 20, 0.5),
            clip(*b"idl0", 15, 0.25),
        ],
        cues: (0..ROUTINES)
            .map(|k| {
                if k == 1 {
                    vec![(0, 8233), (40, 8233)]
                } else {
                    Vec::new()
                }
            })
            .collect(),
    };
    // re916: a routine's cues by tick window.
    assert_eq!(rod.cues_between(Show::Bite, 0., 1.), [8233]);
    assert_eq!(rod.cues_between(Show::Bite, 1., 40.), Vec::<u32>::new());
    assert_eq!(rod.cues_between(Show::Bite, 0., 41.), [8233, 8233]);
    assert!(rod.cues_between(Show::Cast, 0., 1000.).is_empty());
    assert_eq!(rod.waves(), [8233]);
    let (c, f) = rod.clip_at(Show::Bite, 5.).unwrap();
    assert_eq!((c.tag, f), (*b"idl0", 0.));
    let (c, _) = rod.clip_at(Show::Bite, 20.).unwrap();
    assert_eq!(c.tag, *b"fh20");
    let (c, _) = rod.clip_at(Show::Cast, 20.).unwrap();
    assert_eq!(c.tag, *b"fh10");
    // An earlier step with a clip is held at its end.
    rod_routine_hold(&rod);
}

fn rod_routine_hold(rod: &Rod) {
    let mut rod = rod.clone();
    rod.routines[1] = Routine {
        steps: vec![step(b"fh2", 0, 76, 1), step(b"fh8", 76, 10, 1)],
        length: 0,
    };
    let (c, f) = rod.clip_at(Show::Bite, 80.).unwrap();
    assert_eq!((c.tag, f), (*b"fh20", 1.));
}

#[test]
fn the_cache_round_trips_and_refuses_damage() {
    let mut files = BTreeMap::new();
    files.insert(7, vec![1, 2, 3]);
    files.insert(9, vec![4; 40]);
    let s = Sources {
        races: LookRace::ALL.iter().map(|r| (*r as u8, 7, 8)).collect(),
        models: vec![1],
        files,
    };
    let b = s.encode().unwrap();
    assert_eq!(Sources::parse(&b).unwrap(), s);
    let mut bad = b.clone();
    bad[20] ^= 1;
    assert!(Sources::parse(&bad).is_err());
    assert!(Sources::parse(&b[..b.len() - 1]).is_err());
    // The files are not fishing files: decoding refuses them.
    assert!(s.decode().is_err());
}

/// Families each routine plays, as the owned files hold them (every body).
const FAMILIES: [&[&[u8; 3]]; ROUTINES] = [
    &[b"fh0", b"fh1"],
    &[b"fh8", b"fh2"],
    &[b"fh3", b"fh4"],
    &[b"fh5", b"fha"],
    &[b"fh6", b"fh4"],
    &[b"fh7", b"fh4"],
    &[b"fh9", b"fh4"],
    &[b"fhb"],
    &[b"fhc"],
    &[b"fhd"],
];

fn owned() -> Option<(std::path::PathBuf, FishingMotions)> {
    let root = std::path::PathBuf::from(std::env::var_os("FFXI_DATA_DIR")?);
    let (sources, motions) = bake(&root).unwrap();
    let again = Sources::parse(&sources.encode().unwrap()).unwrap();
    assert_eq!(again, sources);
    Some((root, motions))
}

#[test]
fn owned_bodies_map_every_show_to_their_fishing_clips() {
    let Some((root, motions)) = owned() else {
        return;
    };
    let tables = crate::pc_geometry::Tables::open(&root).unwrap();
    assert_eq!(motions.races.len(), 8);
    for race in LookRace::ALL {
        let r = motions.race(race).unwrap();
        // Hume male: ROM/90/15.DAT (38604) and the rods from 39307.
        if race == LookRace::HumeMale {
            assert_eq!((r.body_file, r.rod_base), (38604, 39307));
        }
        for show in Show::ALL {
            let want: Vec<[u8; 3]> = FAMILIES[show as usize].iter().map(|f| **f).collect();
            assert_eq!(r.body.families(show), want, "{race:?} {show:?}");
            for f in &want {
                assert!(r.body.parts(*f).is_some(), "{race:?} {show:?}");
            }
        }
        let body = crate::pc_geometry::Body::load_default(&root, &tables, race).unwrap();
        assert!(r.body.fits(body.skeleton.bones.len()), "{race:?}");
        // The cast lands the line after fh0 (136 ticks for Hume male).
        let cast = r.body.routine(Show::Cast).steps();
        assert_eq!(cast[1].start(), cast[0].duration(), "{race:?}");
        // The fight's three poses each loop, and the bite holds its loop.
        for show in [Show::Fight, Show::PullLeft, Show::PullRight] {
            assert!(r.body.routine(show).steps()[0].loops() > 1);
        }
        assert_eq!(
            r.rods.iter().map(|r| r.model).collect::<Vec<_>>(),
            [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 14, 15]
        );
    }
}

/// The body's local pose of a routine `ticks` in (source space, no actor
/// scale), from its bind pose.
fn body_pose(
    body: &crate::pc_geometry::Body,
    fishing: &RaceFishing,
    show: Show,
    ticks: f32,
) -> Vec<Mat4> {
    let routine = fishing.body.routine(show);
    let (_, step, local) = step_at(routine, ticks).unwrap();
    let f = fraction(step, local);
    let [legs, upper] = fishing.body.parts(step.family()).unwrap();
    let bind = character::sample_original_locals(&body.skeleton, &[], 0.).unwrap();
    let layers = [legs, upper].map(|c| (c, f * original_blend::cycle_ticks(c), false));
    let local = AnimatedCharacter::over(&body.skeleton, &bind, &layers).unwrap();
    character::original_global_pose(&body.skeleton, &local, &[]).unwrap()
}

#[test]
fn owned_rods_sit_in_the_hands_and_follow_the_pulls() {
    let Some((root, motions)) = owned() else {
        return;
    };
    let tables = crate::pc_geometry::Tables::open(&root).unwrap();
    for race in LookRace::ALL {
        let r = motions.race(race).unwrap();
        let body = crate::pc_geometry::Body::load_default(&root, &tables, race).unwrap();
        for rod in &r.rods {
            for (show, ticks) in [
                (Show::Cast, 200.),
                (Show::Bite, 40.),
                (Show::Fight, 30.),
                (Show::PullLeft, 30.),
                (Show::PullRight, 30.),
                (Show::Caught, 60.),
            ] {
                // The rod, drawn in the body's actor space, passes through
                // a hand (semantic points 10 and 11) in every pose.
                let pose = body_pose(&body, r, show, ticks);
                let hands = [10, 11].map(|i| body.point(&pose, i).unwrap());
                let rod_pose = rod.pose(show, ticks, 1.).unwrap();
                let near = hands
                    .iter()
                    .map(|h| rod_distance(&rod_pose, *h))
                    .fold(f32::MAX, f32::min);
                assert!(near < 0.12, "{race:?} rod {} {show:?}: {near}", rod.model);
                let tip = Rod::tip(&rod_pose).unwrap();
                assert!(tip.y < hands[0].y - 0.1, "{race:?} {show:?}: the tip is up");
            }
            // The pulls swing the tip to either side of the fight's: source
            // +Z is the left hand's side (point 11, the shield arm).
            let tip = |show| Rod::tip(&rod.pose(show, 38., 1.).unwrap()).unwrap().z;
            assert!(tip(Show::PullRight) < tip(Show::Fight) - 0.3, "{race:?}");
            assert!(tip(Show::PullLeft) > tip(Show::Fight) + 0.3, "{race:?}");
            // The rod takes the body's actor scale.
            let half = rod.pose(Show::Cast, 200., 0.5).unwrap();
            let full = rod.pose(Show::Cast, 200., 1.).unwrap();
            let (a, b) = (Rod::tip(&half).unwrap(), Rod::tip(&full).unwrap());
            assert!((a * 2. - b).length() < 1e-4);
        }
    }
}

/// The distance from `p` to the rod's bone chain (bones 1-8).
fn rod_distance(pose: &[Mat4], p: Vec3) -> f32 {
    let points: Vec<Vec3> = pose[1..]
        .iter()
        .map(|m| m.transform_point3(Vec3::ZERO))
        .collect();
    points
        .windows(2)
        .map(|s| {
            let e = s[1] - s[0];
            let t = ((p - s[0]).dot(e) / e.length_squared().max(1e-9)).clamp(0., 1.);
            (s[0] + e * t).distance(p)
        })
        .fold(f32::MAX, f32::min)
}

/// re916: every owned rod's routines play the same seven fishing waves:
/// the cast and the line landing, the bite and the fight, the catch, the
/// rod break, the line break and a monster; stop plays none.
#[test]
fn owned_rods_play_the_fishing_sounds() {
    let Some((root, motions)) = owned() else {
        return;
    };
    for r in &motions.races {
        for rod in &r.rods {
            let all = |s: Show| rod.cues_between(s, 0., 10_000.);
            assert_eq!(all(Show::Cast), [6095, 8231], "{:?} {}", r.race, rod.model);
            for s in [Show::Bite, Show::Fight, Show::PullLeft, Show::PullRight] {
                assert_eq!(all(s), [8233], "{s:?}");
            }
            assert_eq!(all(Show::Caught), [8234]);
            assert_eq!(all(Show::RodBreaks), [8236]);
            assert_eq!(all(Show::LineBreaks), [8232]);
            assert_eq!(all(Show::Monster), [8235]);
            assert!(all(Show::Stop).is_empty());
            assert_eq!(rod.waves(), crate::fishing_sounds::WAVES);
        }
    }
    let sounds = crate::fishing_sounds::bake(&root, &motions).unwrap();
    assert_eq!(
        crate::fishing_sounds::FishingSounds::parse(&sounds.encode().unwrap()).unwrap(),
        sounds
    );
    for w in crate::fishing_sounds::WAVES {
        let pcm = sounds.pcm(w).unwrap();
        assert!(pcm.rate > 0 && !pcm.samples.is_empty(), "{w}");
    }
}

#[test]
fn owned_rods_draw_their_mesh_and_texture() {
    let Some((_, motions)) = owned() else {
        return;
    };
    for r in &motions.races {
        for rod in &r.rods {
            let pose = rod.pose(Show::Fight, 10., 1.).unwrap();
            let mesh = rod.mesh(&pose).unwrap();
            let surface = rod.surface().unwrap();
            assert_eq!(mesh.vertices.len(), surface.vertices.len());
            assert!(surface.images.len() >= 2, "a rod texture");
            assert!(mesh.vertices.len() >= 30);
        }
    }
}
