//! Group J: the camera and day phase on every bake path, the screen flash
//! (update 0x60) off the weather path, the camera-distance emitter 0x0A
//! off the scene path, and the per-path gates the bakes apply.
//!
//! In the client the camera, the day phase and the screen-colour
//! accumulator are globals: an op that reads them behaves the same for an
//! action effect, an emote, an area effect or the weather. The engine's
//! weather service installs them as its update context; a [`PathView`]
//! given to any other simulation installs the same context for each of its
//! ticks, so the day ops (init 0x60-0x63, update 0x3C-0x3F and the other
//! day curves), the camera-distance fade 0x2E, the band fade 0x48, the
//! box cull 0x15, the camera ops 0x46, 0x59, 0x5A and 0x6E and the flash
//! 0x60 run there with the real camera.
use super::*;

/// The paths a generator can be baked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BakePath {
    /// Owned action effects and emotes (no event host).
    Action,
    /// Event and battle effects presented by the event actor host.
    Event,
    /// Area (scene) effects.
    Scene,
    /// Classic weather.
    Weather,
}
pub const BAKE_PATHS: [BakePath; 4] = [
    BakePath::Action,
    BakePath::Event,
    BakePath::Scene,
    BakePath::Weather,
];

/// The camera, day phase and calendar of the frame being simulated: what
/// the client's globals hold while an effect updates.
#[derive(Clone, Copy, Debug)]
pub struct PathView {
    /// The native (source-space) view; `distance` is the far distance an
    /// emitter 0x0A with a zero far bound uses (the client's draw-distance
    /// option; ENGINE value chosen by the host).
    pub camera: weather::Camera,
    /// The day fraction 0..1 the day curves read.
    pub day_phase: f32,
    /// Moon phase 0-11, weekday 0-7 and the time of day in clock units
    /// (updates 0x45, 0x4E, 0x4F); see [`calendar`].
    pub calendar: [u32; 3],
}

/// The calendar a [`PathView`] carries, from the host clock `tick` (60 Hz)
/// and the day fraction, as the weather computes it.
pub fn calendar(tick: u64, day_phase: f32) -> [u32; 3] {
    const DAY_TICKS: u64 = 207_360;
    let phase = ((tick + DAY_TICKS / 2) / DAY_TICKS / 7 % 12) as u32;
    let weekday = (tick / DAY_TICKS % 8) as u32;
    let now = (day_phase.clamp(0., 1.) * 5_184_000.) as u32 % 5_184_000;
    [phase, weekday, now]
}

/// ENGINE: the far bound of an emitter 0x0A whose own far bound is zero
/// (the client reads its draw-distance option) when the camera carries
/// none (the area-effect camera).
pub const DEFAULT_FAR: f32 = 100.;

impl Simulation {
    /// The camera and day phase of the frame (`None`: no camera; the ops
    /// that need one do nothing, as before). The host sets it before each
    /// advance; it is not part of any checkpoint.
    pub fn set_path_view(&mut self, view: Option<PathView>) -> Result<(), String> {
        if view.is_some_and(|v| !v.camera.valid() || !v.day_phase.is_finite()) {
            return Err("invalid particle path view".into());
        }
        self.path_view = view;
        Ok(())
    }
    pub fn path_view(&self) -> Option<PathView> {
        self.path_view
    }
    /// The screen flashes (update 0x60) of the latest update, in the native
    /// view of the camera they were made with. A flash with `probe` false
    /// has no occlusion query (no update 0x53 before it) and always counts.
    pub fn screen_flashes(&self) -> &[weather::ScreenFlash] {
        &self.weather_flashes
    }
}

/// Install the path view as this tick's update context. Returns whether it
/// did (the weather and the event 2E path install their own). The screen
/// flashes are rebuilt every tick on every path.
pub(super) fn install(sim: &mut Simulation) -> bool {
    sim.weather_flashes.clear();
    let Some(view) = sim.path_view else {
        return false;
    };
    if sim.weather_context.is_some() {
        return false;
    }
    sim.weather_context = Some(weather::visibility::UpdateContext {
        camera: view.camera,
        day_phase: view.day_phase,
        distance: true,
        calendar: view.calendar,
    });
    sim.path_installed = true;
    true
}

/// Remove what [`install`] installed and forget the per-particle cache of
/// particles that died.
pub(super) fn uninstall(sim: &mut Simulation, installed: bool) {
    if !installed {
        return;
    }
    sim.weather_context = None;
    sim.path_installed = false;
    let live: std::collections::BTreeSet<_> = sim.particles.iter().map(|p| p.id).collect();
    sim.weather_views.retain(|id, _| live.contains(id));
    sim.weather_factors.retain(|id, _| live.contains(id));
}

/// The camera eye (source space) for emitter 0x0A and its far bound for a
/// zero operand: the area-effect camera, else the path view.
pub(super) fn emission_eye(sim: &Simulation) -> Option<(Vec3, f32)> {
    sim.scene_emission_camera
        .map(|c| (Vec3::from(c.eye), DEFAULT_FAR))
        .or_else(|| sim.path_view.map(|v| (v.camera.eye(), v.camera.distance)))
}

/// Emitter 0x0A: whether the generator is hidden this tick (no emission;
/// the rest of the emitter list is skipped). Hidden when its world point
/// lies farther from the eye than the far bound (operand 0; zero takes
/// `default_far`) or nearer than the near bound (operand 1). Without a
/// camera the generator stays hidden. Operand 2 bit 0 also makes the
/// client release an object the generator holds; the engine's generators
/// hold none there (ENGINE: nothing more happens).
pub(super) fn camera_hidden(op: &Op, point: Vec3, eye: Option<(Vec3, f32)>) -> bool {
    let Some((eye, default_far)) = eye else {
        return true;
    };
    let d = eye.distance(point);
    if !d.is_finite() {
        return true;
    }
    let far = if op.f(0) == 0. { default_far } else { op.f(0) };
    d > far || d < op.f(1)
}

/// The particle's placement as the client's update reads it: the view
/// point and sort key of the previous placement and its world point.
pub(super) fn placement(p: &Particle, frame: Mat4, camera: weather::Camera) -> PlacedPoint {
    let view = weather::visibility::view_point(p, frame, camera);
    let world = particle_frame(p, frame).transform_point3(Vec3::ZERO);
    let sort = if p.flags & (1 << 22) != 0 {
        p.sort
    } else {
        p.sort - view.z
    };
    PlacedPoint { view, world, sort }
}
#[derive(Clone, Copy, Debug)]
pub(super) struct PlacedPoint {
    pub view: Vec3,
    pub world: Vec3,
    pub sort: f32,
}

/// The client's ramp of the flash: 1 below `a`, 0 past `b` (`None`: the
/// flash is dropped), falling linearly between.
fn ramp(v: f32, a: f32, b: f32) -> Option<f32> {
    if v < a {
        Some(1.)
    } else if v > b {
        None
    } else if b > a {
        Some(1. - (v - a) / (b - a))
    } else {
        Some(1.)
    }
}

/// Update 0x60 off the weather's 53/60 pair: the screen flash. Operands:
/// near and far world distance, near and far squared screen radius,
/// strength and flags. Gated by the sort key (0 to the far distance), a
/// nonzero update factor and the point lying in front of the camera; the
/// world-distance ramp from the eye and the actor scalar (flags bit 0
/// picks which side gets `strength`, bits 1 and 2 leave out the source and
/// the target when asking whether the local player takes part) scale the
/// colour; the screen ramp is applied by the host from the projection.
/// `probe` is the radius of a preceding update 0x53's occlusion cube.
pub(super) fn flash(
    op: &Op,
    placed: PlacedPoint,
    colour: [i32; 4],
    factor: f32,
    eye: Vec3,
    scope: ActorScope,
    probe: Option<(f32, bool)>,
) -> Option<weather::ScreenFlash> {
    let q = placed.view;
    if !(placed.sort >= 0. && placed.sort <= op.f(1)) || factor == 0. || q.z >= 0. || !q.is_finite()
    {
        return None;
    }
    let d = (placed.world - eye).length();
    let distance = ramp(d, op.f(0), op.f(1))?;
    let scalar = scope.scalar(op.word(5) as u8, op.f(4));
    let weight = distance * scalar;
    let colour = [0, 1, 2].map(|c| colour[c].clamp(0, 255) as u8);
    (weight.is_finite() && weight > 0. && colour.iter().any(|c| *c != 0)).then_some(
        weather::ScreenFlash {
            colour,
            distance: weight,
            view: q.to_array(),
            radius: probe.map_or(0., |p| p.0),
            boolean: probe.is_some_and(|p| p.1),
            screen: [op.f(2), op.f(3)],
            probe: probe.is_some(),
        },
    )
}

/// The facts of one generator the path gates read.
pub(crate) struct Facts<'a> {
    pub anchor: u32,
    pub create: Create,
    pub ops: &'a [Vec<Op>; 4],
}

/// Update 0x2E off the weather: the camera-distance fade on the frame
/// branches the engine's view point follows (create bits 17 and 26 clear,
/// not the bit 2 + bit 3 screen path) with its three operands.
pub(crate) fn distance_fade_supported(create_flags: u32, op: &Op) -> bool {
    create_flags & ((1 << 17) | FLAG_WORLD) == 0
        && create_flags & 12 != 12
        && op.args.len() == 3
        && [0, 1].iter().all(|&i| {
            let v = f32::from_bits(op.word(i));
            v.is_finite() && v >= 0.
        })
}

/// The bake's refusal of one op on `path`, if any.
pub(crate) fn op_refusal(
    path: BakePath,
    section: Section,
    op: &Op,
    g: &Facts<'_>,
) -> Option<String> {
    // The weather's 53 is its occlusion query with the certified operand
    // shape; elsewhere 53 keeps the ordinary (always visible) behaviour.
    if path == BakePath::Weather
        && section == Section::Update
        && op.code == 0x53
        && weather::lightning::Query53::from_words(&op.args).is_err()
    {
        return Some("weather 53 operands outside the live shape".into());
    }
    if path != BakePath::Weather
        && section == Section::Update
        && op.code == 0x2e
        && !distance_fade_supported(g.create.flags, op)
    {
        return Some("update 2E on an unmodelled frame branch".into());
    }
    if path == BakePath::Scene && section == Section::Update && op.code == 0x50 {
        // The weather owner's opacity: an area effect has no weather owner.
        return Some("update 50 needs the weather owner's opacity".into());
    }
    None
}

/// The refusal of the generator as a whole on `path` (kind and the runtime
/// gates of the path's simulation).
pub(crate) fn generator_refusal(path: BakePath, g: &Facts<'_>) -> Option<String> {
    if g.create.kind == KIND_FLARE && path != BakePath::Weather {
        // The screen-space flare presenter is the weather's (sun and moon).
        return Some("flare kind 39 off weather".into());
    }
    if path == BakePath::Scene && scene_attached(g) {
        return Some("area effect attached to an actor or following one".into());
    }
    None
}

/// The area-effect path is world-fixed (no actor poses): generators that
/// attach to or follow an actor cannot play there.
pub(crate) fn scene_attached(g: &Facts<'_>) -> bool {
    g.anchor != 0
        || g.create.flags & FLAG_BONE_COPY != 0
        || g.ops[0].iter().any(|op| op.code == 0x11)
        || g.ops[1]
            .iter()
            .any(|op| matches!(op.code, 0x46 | 0x47 | 0x44 | 0x53 | 0x6a))
}

/// Research: every path's first refusal of the type-5 generator `payload`
/// whose ops are all known (`None`: admitted).
pub(crate) fn research(payload: &[u8], tag: [u8; 4]) -> Result<[Option<String>; 4], String> {
    let program = formats::effect::parse_type5_program(payload).map_err(|e| e.to_string())?;
    let header = program.header;
    let u32_at = |at: usize| u32::from_le_bytes(header[at..at + 4].try_into().unwrap());
    let create_command = program.sections[1]
        .commands
        .first()
        .filter(|c| c.opcode() == 1)
        .ok_or("no particle")?;
    let (create, _) = create(create_command.data)?;
    let sections = [
        Section::Emitter,
        Section::Init,
        Section::Update,
        Section::Death,
    ];
    let mut ops: [Vec<Op>; 4] = Default::default();
    for (s, section) in program.sections.iter().enumerate() {
        let list = if s == Section::Update as usize {
            commands(&ops_e::update_section(section))?
        } else {
            commands(section)?
        };
        ops[s] = list
            .into_iter()
            .map(|(header, args)| Op {
                code: header as u8,
                reg: ((header >> 13) & 0x3f) as u8,
                args,
            })
            .collect();
    }
    ops[1].remove(0);
    let _ = tag;
    let facts = Facts {
        anchor: u32_at(0),
        create,
        ops: &ops,
    };
    Ok(BAKE_PATHS.map(|path| {
        generator_refusal(path, &facts).or_else(|| {
            sections.iter().find_map(|&section| {
                ops[section as usize]
                    .iter()
                    .find_map(|op| op_refusal(path, section, op, &facts))
            })
        })
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn op(code: u8, args: &[f32]) -> Op {
        Op {
            code,
            reg: 0,
            args: args.iter().map(|v| v.to_bits()).collect(),
        }
    }

    /// One world-fixed sprite generator at the origin with `emitter` and
    /// `update` as its emitter and update lists.
    fn set(emitter: Vec<Op>, update: Vec<Op>) -> Particles {
        let mut set = sample_particles();
        let g = &mut set.generators[0];
        g.anchor = 0;
        g.caster = Point {
            index: 0,
            bone: 0,
            offset: [0.; 3],
            rotation: [0.; 3],
        };
        g.target = g.caster;
        g.interval = [999, 0];
        g.create.position = [0.; 3];
        g.create.life_random = 0;
        g.ops[0] = emitter;
        g.ops[1].clear();
        g.ops[2] = update;
        set
    }

    /// A camera `d` units along +z from the origin, looking down -z.
    fn view(d: f32) -> PathView {
        PathView {
            camera: weather::Camera {
                view: Mat4::from_translation(Vec3::new(0., 0., -d)),
                distance: 100.,
            },
            day_phase: 0.25,
            calendar: [0; 3],
        }
    }

    fn run(set: &Particles, view: Option<PathView>, ticks: u32) -> Simulation {
        let bones = [Mat4::IDENTITY];
        let pose = Pose {
            world: Mat4::IDENTITY,
            bones: &bones,
            size: 1.,
            light: None,
            ground: None,
        };
        let commands = [ActionCommand {
            at: 0,
            op: ActionOp::Launch {
                generator: 0,
                duration: 100,
            },
        }];
        let mut sim = Simulation::new(1);
        sim.set_path_view(view).unwrap();
        sim.advance_actions_between_points(set, &commands, ticks, &pose, &pose, &[], &[])
            .unwrap();
        sim
    }

    #[test]
    fn the_flash_gates_ramps_and_scales_like_the_client() {
        // Near 10, far 100, screen 0..1e6, strength 0, flags 1.
        let flash60 = |strength: f32, flags: u32| Op {
            code: 0x60,
            reg: 0,
            args: vec![
                10f32.to_bits(),
                100f32.to_bits(),
                0,
                1e6f32.to_bits(),
                strength.to_bits(),
                flags,
            ],
        };
        let placed = |z: f32, sort: f32| PlacedPoint {
            view: Vec3::new(0., 0., z),
            world: Vec3::new(0., 0., 0.),
            sort,
        };
        let eye = Vec3::new(0., 0., 50.);
        let colour = [200, 100, 0, 255];
        let none = ActorScope::default();
        let f = flash(
            &flash60(0., 1),
            placed(-50., 50.),
            colour,
            1.,
            eye,
            none,
            None,
        )
        .unwrap();
        // d = 50: 1 - (50 - 10) / 90.
        assert!((f.distance - (1. - 40. / 90.)).abs() < 1e-6, "{f:?}");
        assert_eq!(f.colour, [200, 100, 0]);
        assert!(!f.probe);
        assert_eq!(f.screen, [0., 1e6]);
        // Behind the camera, a sort key outside 0..far, a zero factor or a
        // point past the far distance: nothing.
        assert!(flash(
            &flash60(0., 1),
            placed(1., 50.),
            colour,
            1.,
            eye,
            none,
            None
        )
        .is_none());
        assert!(flash(
            &flash60(0., 1),
            placed(-50., -1.),
            colour,
            1.,
            eye,
            none,
            None
        )
        .is_none());
        assert!(flash(
            &flash60(0., 1),
            placed(-50., 101.),
            colour,
            1.,
            eye,
            none,
            None
        )
        .is_none());
        assert!(flash(
            &flash60(0., 1),
            placed(-50., 50.),
            colour,
            0.,
            eye,
            none,
            None
        )
        .is_none());
        let far = Vec3::new(0., 0., 150.);
        assert!(flash(
            &flash60(0., 1),
            placed(-50., 50.),
            colour,
            1.,
            far,
            none,
            None
        )
        .is_none());
        // Flags bit 0 clear and the local player not involved: the strength
        // (0.5 when zero); involved: full.
        let half = flash(
            &flash60(0., 0),
            placed(-50., 50.),
            colour,
            1.,
            eye,
            none,
            None,
        )
        .unwrap();
        assert!((half.distance - f.distance * 0.5).abs() < 1e-6);
        let local = ActorScope {
            source: Some(7),
            target: Some(8),
            local: Some(7),
        };
        let full = flash(
            &flash60(0.3, 0),
            placed(-50., 50.),
            colour,
            1.,
            eye,
            local,
            None,
        )
        .unwrap();
        assert!((full.distance - f.distance).abs() < 1e-6);
        // Bit 1 leaves the source out: not involved, the strength.
        let out = flash(
            &flash60(0.3, 2),
            placed(-50., 50.),
            colour,
            1.,
            eye,
            local,
            None,
        )
        .unwrap();
        assert!((out.distance - f.distance * 0.3).abs() < 1e-6);
        // A 53 before it keeps its cube.
        let cube = flash(
            &flash60(0., 1),
            placed(-50., 50.),
            colour,
            1.,
            eye,
            none,
            Some((4., true)),
        )
        .unwrap();
        assert!(cube.probe && cube.boolean && cube.radius == 4.);
    }

    #[test]
    fn an_action_effect_flashes_the_screen_only_with_a_camera() {
        let flash60 = Op {
            code: 0x60,
            reg: 0,
            args: vec![0, 100f32.to_bits(), 0, 1e9f32.to_bits(), 0, 1],
        };
        let set = set(Vec::new(), vec![flash60]);
        let blind = run(&set, None, 3);
        assert!(!blind.particles.is_empty());
        assert!(blind.screen_flashes().is_empty());
        let seen = run(&set, Some(view(50.)), 3);
        let flashes = seen.screen_flashes();
        assert_eq!(flashes.len(), 1, "{flashes:?}");
        // The particle sits at the origin, 50 in front of the camera.
        assert!((flashes[0].view[2] + 50.).abs() < 1e-3, "{flashes:?}");
        assert!(!flashes[0].probe);
        assert!(flashes[0].distance > 0.4 && flashes[0].distance < 0.6);
        // The context is the tick's only: nothing stays installed.
        assert!(seen.weather_context.is_none());
        // Turned away (the origin behind the camera): no flash.
        let mut behind = view(50.);
        behind.camera.view = Mat4::from_rotation_y(PI) * behind.camera.view;
        assert!(run(&set, Some(behind), 3).screen_flashes().is_empty());
    }

    #[test]
    fn emitter_0a_hides_by_the_path_views_eye() {
        // Shown from 0 to 60 units away.
        let set = set(vec![op(0x0a, &[60., 0., 0.])], Vec::new());
        assert_eq!(run(&set, Some(view(50.)), 2).next_id, 1);
        assert_eq!(run(&set, Some(view(70.)), 2).next_id, 0);
        // No camera: hidden, as the area path without one.
        assert_eq!(run(&set, None, 2).next_id, 0);
        // A zero far bound takes the camera's far distance (100 here).
        let zero = self::set(vec![op(0x0a, &[0., 0., 0.])], Vec::new());
        assert_eq!(run(&zero, Some(view(90.)), 2).next_id, 1);
        assert_eq!(run(&zero, Some(view(110.)), 2).next_id, 0);
        let hidden = |far: f32, near: f32, d: f32| {
            camera_hidden(
                &op(0x0a, &[far, near, 0.]),
                Vec3::ZERO,
                Some((Vec3::new(d, 0., 0.), DEFAULT_FAR)),
            )
        };
        assert!(!hidden(60., 10., 10.));
        assert!(hidden(60., 10., 9.));
        assert!(!hidden(60., 10., 60.));
        assert!(hidden(60., 10., 61.));
    }

    #[test]
    fn a_path_view_runs_the_day_ops() {
        // Update 0x3F fades by the day curve at the path view's day phase:
        // a flat curve of 0.25 x the stored alpha.
        let mut set = set(
            Vec::new(),
            vec![Op {
                code: 0x3f,
                reg: 0,
                args: Vec::new(),
            }],
        );
        set.curves.push(CurvePoints {
            points: vec![[0., 0.25], [1., 0.25]],
        });
        let curve = u32::try_from(set.curves.len()).unwrap();
        set.generators[0].ops[1].push(Op {
            code: 0x63,
            reg: 0,
            args: vec![0, curve, 0],
        });
        let plain = run(&set, None, 3);
        let day = run(&set, Some(view(50.)), 3);
        let alpha = |sim: &Simulation| sim.draws(&set)[0].tint[3];
        assert!(
            alpha(&day) < alpha(&plain) * 0.9,
            "{} vs {}",
            alpha(&day),
            alpha(&plain)
        );
    }

    #[test]
    fn the_path_gates_refuse_only_what_the_engine_cannot_play() {
        let ops: [Vec<Op>; 4] = Default::default();
        let mut create = sample_particles().generators[0].create;
        create.flags = 0;
        let facts = |create: Create| Facts {
            anchor: 0,
            create,
            ops: &ops,
        };
        let fade = Op {
            code: 0x2e,
            reg: 0,
            args: vec![0, 100f32.to_bits(), 0],
        };
        let bad53 = op(0x53, &[-1., 0.]);
        let opacity = op(0x50, &[0.]);
        for path in BAKE_PATHS {
            let refused = |op: &Op, create: Create| {
                op_refusal(path, Section::Update, op, &facts(create)).is_some()
            };
            assert!(!refused(&fade, create), "{path:?}");
            let mut world = create;
            world.flags = FLAG_WORLD;
            assert_eq!(refused(&fade, world), path != BakePath::Weather);
            assert_eq!(refused(&bad53, create), path == BakePath::Weather);
            assert_eq!(refused(&opacity, create), path == BakePath::Scene);
            // The day ops and the flash pass everywhere.
            assert!(!refused(&op(0x3c, &[]), create));
            assert!(!refused(&op(0x60, &[0.; 6]), create));
            assert!(
                op_refusal(path, Section::Emitter, &op(0x0a, &[0.; 3]), &facts(create)).is_none()
            );
        }
        let attached = Facts {
            anchor: 2,
            create,
            ops: &ops,
        };
        assert!(generator_refusal(BakePath::Scene, &attached).is_some());
        assert!(generator_refusal(BakePath::Action, &attached).is_none());
    }

    #[test]
    fn an_area_effect_admits_day_ops_and_view_point_fades() {
        let fade = Op {
            code: 0x2e,
            reg: 0,
            args: vec![0, 100f32.to_bits(), 0],
        };
        let day = set(Vec::new(), vec![op(0x3c, &[]), fade]);
        let camera = SceneEmissionCamera { eye: [0.; 3] };
        assert!(scene::validate(&day, Mat4::IDENTITY, camera, &[]).is_ok());
        let weather_opacity = set(Vec::new(), vec![op(0x50, &[0.])]);
        assert!(scene::validate(&weather_opacity, Mat4::IDENTITY, camera, &[]).is_err());
    }
}
