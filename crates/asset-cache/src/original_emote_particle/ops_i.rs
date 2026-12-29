//! The environment (reflection-map) layer of mesh particles and its colour
//! by day (client behaviour, read from the client's draw and update code
//! and written for this engine).
//!
//! * **What the client draws.** A mesh particle built with the
//!   environment layer (see `ops_d`) draws a second texture stage over its
//!   mesh. Its texture coordinates are the camera-space vertex normal (x
//!   right, y up, z into the screen, normalised) turned by a texture matrix:
//!   with layer flag bit 0 the layer's own rotation, negated, with a quarter
//!   turn taken off its y angle (angles `(-x, -(y + pi/2), -z)`), otherwise
//!   a fixed `(0, -pi/2, 0)`; the turn applies z first, then y, then x. With
//!   flag bit 1 the turned vector is then taken through the camera's view
//!   rotation once more, as though it were a world direction. Only the
//!   first two coordinates are read; the texture repeats, or is clamped
//!   when its chunk name starts with `!sp`. The texture is named by init
//!   0x55 (word 3, a type-0x20 chunk); without one, or when the name is not
//!   found, the client uses its built-in map, the system bank's `spec`
//!   image. The stage adds the map's colour, scaled by the mesh's own alpha,
//!   to the mesh's colour (the mesh alpha is unchanged); the map is first
//!   tinted by the layer colour, `2 x colour / 255` (none when the colour is
//!   exactly 0x80 in every channel), and, without flag bit 0, the colour is
//!   first lit by the scene light (`colour x light / 128`).
//! * **ENGINE.** The scene light is taken as neutral (0x80): the engine does
//!   not give the particle draw the client's scene light colour. The map is
//!   sampled at its full-size level. The mesh's alpha is the engine's final
//!   particle alpha (the client adds before its light stage changes it).
//! * **Bake.** The map is copied into a copy of the mesh visual as its last
//!   image; init 0x55 word 4 (the client's resolved handle, zero in the
//!   data) holds that image's index + 1 and word 8 bit 3 the clamp. That
//!   visual also takes the model's own vertex normals (the plain mesh visual
//!   keeps face normals). Caches baked before keep word 4 at zero and draw
//!   without the layer.
//! * **Colour by day.** Updates 0x4A-0x4D set the red, green, blue and
//!   alpha of the layer colour from a curve of the day phase, times 255 and
//!   kept to a byte the way updates 0x38-0x3B do (no curve gives 0). Without
//!   a day (outside weather) they do nothing.
use super::{ops_d, Generator, Op, Particle, Particles, Section, Visual, VisualKind};
use glam::{Mat3, Vec3};
use std::f32::consts::FRAC_PI_2;

/// Layer flag bit 0 (init 0x55 word 8): the layer's own rotation turns the
/// map, and its colour is not lit.
pub const LAYER_TURNED: u32 = 1;
/// Layer flag bit 1: the turned normal goes through the view rotation.
pub const LAYER_VIEW: u32 = 2;
/// Layer flag bit 3 (set by the bake from the texture's name): clamp.
pub const LAYER_CLAMP: u32 = 8;

/// The environment layer of one drawn mesh particle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Environment {
    /// The map: an image of the particle's visual.
    pub image: usize,
    /// The turn of the camera-space normal, angles about x, y and z
    /// (radians, right-handed, column vectors): `Rx * Ry * Rz`.
    pub turn: [f32; 3],
    /// Take the turned normal through the view rotation once more (flag bit
    /// 1), as a direction of the source (Y-down) world.
    pub view: bool,
    /// The map's tint: red, green, blue.
    pub colour: [f32; 3],
    /// Clamp the map's coordinates instead of repeating them.
    pub clamp: bool,
}
impl Environment {
    /// The turn as a matrix on column vectors.
    pub fn turn_matrix(&self) -> Mat3 {
        let [x, y, z] = self.turn;
        Mat3::from_rotation_x(x) * Mat3::from_rotation_y(y) * Mat3::from_rotation_z(z)
    }
    /// The map coordinates of a world normal (unit) seen through a camera
    /// whose axes (right, up, into the screen) are the rows of `camera`;
    /// `source` takes an engine world direction to the source world (for
    /// flag bit 1).
    pub fn coordinates(&self, normal: Vec3, camera: Mat3, source: Mat3) -> [f32; 2] {
        let t = self.texture_matrix(camera, source) * normal;
        [t.x, t.y]
    }
    /// The matrix from a world normal to the map coordinates (x, y).
    pub fn texture_matrix(&self, camera: Mat3, source: Mat3) -> Mat3 {
        let turned = self.turn_matrix() * camera;
        if self.view {
            camera * source.inverse() * turned
        } else {
            turned
        }
    }
}

/// Bake: whether `create` builds the mesh class with the environment layer
/// (as `ops_d`'s test of a generator).
pub(crate) fn layered_create(create: &super::Create) -> bool {
    super::KIND_MESH.contains(&create.kind)
        && create.flags & (1 << 24) != 0
        && create.flags & (3 << 20) == 0
}

/// The environment layer `p` draws with over `visual`, or `None`.
pub(super) fn environment(g: &Generator, p: &Particle, visual: &Visual) -> Option<Environment> {
    if !ops_d::layered(g) || p.layer.texture == 0 || visual.kind != VisualKind::Mesh {
        return None;
    }
    let image = p.layer.texture as usize - 1;
    if image >= visual.layer.surface.images.len() {
        return None;
    }
    let flags = p.layer.flags;
    let r = p.layer.rotation;
    let turn = if flags & LAYER_TURNED != 0 {
        [-r.x, -(r.y + FRAC_PI_2), -r.z]
    } else {
        [0., -FRAC_PI_2, 0.]
    };
    if !turn.iter().all(|a| a.is_finite()) {
        return None;
    }
    Some(Environment {
        image,
        turn,
        view: flags & LAYER_VIEW != 0,
        colour: tint(p.layer.colour),
        clamp: flags & LAYER_CLAMP != 0,
    })
}

/// The map's tint factor from the layer colour (engine order, bytes):
/// `2 x c / 255`, or exactly 1 when every channel is 0x80 (the client then
/// draws the map untinted). ENGINE: the scene light is neutral.
pub(super) fn tint(colour: [i32; 4]) -> [f32; 3] {
    if colour == [0x80; 4] {
        return [1.; 3];
    }
    [0, 1, 2].map(|i| colour[i].clamp(0, 255) as f32 * 2. / 255.)
}

/// Updates 0x4A-0x4D: one channel of the layer colour from the day curve
/// bound at registers N (curve), N + 1 (mode); nothing without a day.
pub(super) fn day_colour(set: &Particles, p: &mut Particle, op: &Op, day: Option<f32>) {
    let (Some(day), Some(channel)) = (day, op.code.checked_sub(0x4a).map(usize::from)) else {
        return;
    };
    if channel > 3 {
        return;
    }
    let r = usize::from(op.reg);
    let value = p
        .regs
        .get(r)
        .and_then(|i| i.checked_sub(1))
        .and_then(|i| set.curves.get(i as usize))
        .map_or(0., |curve| {
            curve.at(p.regs.get(r + 1).copied().unwrap_or(0), None, day)
        });
    p.layer.colour[channel] = ops_d::channel(value);
}

/// Whether the environment layer of a generator names an image its visual
/// holds (word 4 of init 0x55: 0, or an image index + 1 of a mesh visual).
pub(super) fn valid(g: &Generator, visuals: &[Visual]) -> bool {
    g.ops[Section::Init as usize]
        .iter()
        .filter(|o| o.code == 0x55)
        .all(|o| {
            let t = o.word(4) as usize;
            t == 0
                || g.visual
                    .and_then(|v| visuals.get(usize::from(v)))
                    .is_some_and(|v| {
                        v.kind == VisualKind::Mesh && t <= v.layer.surface.images.len()
                    })
        })
}

/// Bake: whether the client clamps the map of the type-0x20 chunk `tag`.
pub(crate) fn clamped(tag: [u8; 4]) -> bool {
    tag.starts_with(b"!sp")
}

/// Bake: points init 0x55 `args` at image `image` of the generator's
/// visual and records the clamp in word 8 bit 3.
pub(crate) fn bake_layer(args: &mut [u32], image: usize, clamp: bool) -> Result<(), String> {
    if args.len() < 9 {
        return Err("init55 operand count".into());
    }
    args[4] = u32::try_from(image + 1).map_err(|_| "init55 image")?;
    args[8] = (args[8] & 7) | if clamp { LAYER_CLAMP } else { 0 };
    Ok(())
}

/// Bake: the copy of mesh visual `base` that carries the map `image` as its
/// last image and, when given, the model's own vertex normals; with the
/// image's index.
pub(crate) fn environment_visual(
    base: &Visual,
    image: engine::surface::RgbaImage,
    normals: Option<Vec<[f32; 3]>>,
) -> Result<(Visual, usize), String> {
    if base.kind != VisualKind::Mesh {
        return Err("environment layer on a non-mesh visual".into());
    }
    let mut layer = (*base.layer).clone();
    if let Some(normals) = normals.filter(|n| n.len() == layer.mesh.vertices.len()) {
        for (v, n) in layer.mesh.vertices.iter_mut().zip(normals) {
            v.normal = n;
        }
    }
    let index = layer.surface.images.len();
    layer.surface.images.push(image);
    let visual = Visual {
        name: base.name,
        kind: VisualKind::Mesh,
        frames: base.frames.clone(),
        layer: crate::held::Held::new(layer),
        targets: Vec::new(),
        mmb_sections: Vec::new(),
    };
    visual.validate()?;
    Ok((visual, index))
}

/// Bake: the vertex normals of a type-0x1F model, in the order the mesh
/// visual keeps its vertices (triangles of zero area dropped, as the visual
/// drops them). A source normal that is not finite or has no length gives
/// way to the triangle's own normal.
pub(crate) fn source_normals(payload: &[u8]) -> Option<Vec<[f32; 3]>> {
    let geometry = formats::effect::parse_type31_geometry(payload).ok()?;
    let mut out = Vec::new();
    for group in &geometry.groups {
        for triangle in group.vertices.as_chunks::<3>().0 {
            let points = triangle.map(|v| Vec3::from(v.position));
            let cross = (points[1] - points[0]).cross(points[2] - points[0]);
            if !cross.is_finite() || cross.length_squared() == 0. {
                continue;
            }
            let face = cross.normalize();
            for v in triangle {
                let n = Vec3::from(v.normal_bits.map(f32::from_bits));
                let n = if n.is_finite() && n.length_squared() > 1e-12 {
                    n.normalize()
                } else {
                    face
                };
                out.push(n.to_array());
            }
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::super::{
        visual_layer, weather, white, Create, CurvePoints, Geometry, Launch, Point, Pose, Schedule,
        Simulation,
    };
    use super::*;
    use glam::Mat4;
    use std::f32::consts::PI;

    fn wop(code: u8, reg: u8, args: &[u32]) -> Op {
        Op {
            code,
            reg,
            args: args.to_vec(),
        }
    }
    fn point() -> Point {
        Point {
            index: 0,
            bone: 0,
            offset: [0.; 3],
            rotation: [0.; 3],
        }
    }
    fn image(rgba: [u8; 4]) -> engine::surface::RgbaImage {
        engine::surface::RgbaImage {
            width: 2,
            height: 2,
            pixels: rgba.repeat(4),
        }
    }
    /// A one-triangle mesh visual.
    fn mesh() -> Visual {
        let tri = vec![
            ([0., 0., 0.], 0x8080_8080, [0., 0.], 0),
            ([1., 0., 0.], 0x8080_8080, [1., 0.], 0),
            ([0., 1., 0.], 0x8080_8080, [0., 1.], 0),
        ];
        let (layer, frames) = visual_layer(
            &Geometry {
                frames: vec![tri],
                images: vec![white()],
            },
            true,
        )
        .unwrap();
        Visual {
            name: *b"mesh",
            kind: VisualKind::Mesh,
            frames,
            layer: crate::held::Held::new(layer),
            targets: Vec::new(),
            mmb_sections: Vec::new(),
        }
    }
    /// One layered mesh generator over `visuals[0]`.
    fn set(init: Vec<Op>, update: Vec<Op>, visuals: Vec<Visual>, flags: u32) -> Particles {
        Particles {
            visuals,
            curves: vec![CurvePoints {
                points: vec![[0., 0.], [1., 1.]],
            }],
            generators: vec![Generator {
                name: *b"test",
                anchor: 0x0440_02b1,
                caster: point(),
                target: point(),
                interval: [999, 0],
                flags: 0,
                scale_factors: [0.; 2],
                create: Create {
                    flags,
                    position: [0.; 3],
                    kind: 0x0b,
                    life: 10,
                    life_random: 0,
                },
                visual: Some(0),
                wave: None,
                ops: [vec![wop(0x11, 0, &[0x3ff])], init, update, Vec::new()],
            }],
        }
    }
    fn run(set: &Particles, ticks: u32, day: Option<f32>) -> Simulation {
        let bones = [Mat4::IDENTITY];
        let pose = Pose {
            world: Mat4::IDENTITY,
            bones: &bones,
            size: 1.,
            light: None,
            ground: None,
        };
        let schedule = Schedule {
            launches: vec![Launch {
                at: 0,
                duration: 1,
                generator: 0,
            }],
            stops: Vec::new(),
            handoffs: Vec::new(),
        };
        let mut sim = Simulation::new(1);
        sim.weather_context = day.map(|day_phase| weather::visibility::UpdateContext {
            camera: weather::Camera {
                view: Mat4::IDENTITY,
                distance: 100.,
            },
            day_phase,
            distance: false,
            calendar: [0; 3],
        });
        sim.advance_to(set, &schedule, ticks, &pose);
        sim
    }
    /// Init 0x55 with rotation (x, y, z), texture slot `t`, colour, flags.
    fn init55(rotation: [f32; 3], t: u32, colour: u32, flags: u32) -> Op {
        let r = rotation.map(f32::to_bits);
        wop(
            0x55,
            0,
            &[
                r[0],
                r[1],
                r[2],
                0,
                t,
                10f32.to_bits(),
                30f32.to_bits(),
                colour,
                flags,
            ],
        )
    }
    const LAYERED: u32 = 1 << 24;

    #[test]
    fn layered_mesh_draws_its_map_with_rotation_colour_and_flags() {
        let (visual, index) = environment_visual(&mesh(), image([255; 4]), None).unwrap();
        assert_eq!(index, 1);
        let s = set(
            vec![init55([0.5, 0.25, -1.], 2, 0x8040_2010, 3 | LAYER_CLAMP)],
            Vec::new(),
            vec![visual],
            LAYERED,
        );
        s.validate(1).unwrap();
        let sim = run(&s, 1, None);
        let draws = sim.draws(&s);
        let env = draws[0].environment.unwrap();
        assert_eq!(env.image, 1);
        assert_eq!(env.turn, [-0.5, -(0.25 + FRAC_PI_2), 1.]);
        assert!(env.view && env.clamp);
        // Colour bytes 0x10, 0x20, 0x40 (red, green, blue) times 2 / 255.
        let want = [0x10, 0x20, 0x40].map(|c| c as f32 * 2. / 255.);
        assert_eq!(env.colour, want);
        // Without flag bit 0 the fixed quarter turn; 0x80 everywhere is 1.
        let s = set(
            vec![init55([0.5, 0.25, -1.], 2, 0x8080_8080, 0)],
            Vec::new(),
            s.visuals.clone(),
            LAYERED,
        );
        let env = run(&s, 1, None).draws(&s)[0].environment.unwrap();
        assert_eq!(env.turn, [0., -FRAC_PI_2, 0.]);
        assert_eq!(env.colour, [1.; 3]);
        assert!(!env.view && !env.clamp);
    }

    #[test]
    fn no_layer_without_its_image_or_the_layered_create() {
        let (visual, _) = environment_visual(&mesh(), image([255; 4]), None).unwrap();
        // An old cache: word 4 still zero.
        let s = set(
            vec![init55([0.; 3], 0, 0x8080_8080, 1)],
            Vec::new(),
            vec![visual.clone()],
            LAYERED,
        );
        assert_eq!(run(&s, 1, None).draws(&s)[0].environment, None);
        // Create flag bit 20 builds another class: no layer.
        let s = set(
            vec![init55([0.; 3], 2, 0x8080_8080, 1)],
            Vec::new(),
            vec![visual],
            LAYERED | 1 << 20,
        );
        assert_eq!(run(&s, 1, None).draws(&s)[0].environment, None);
        // An image past the visual's is refused by validation.
        let s = set(
            vec![init55([0.; 3], 3, 0x8080_8080, 1)],
            Vec::new(),
            vec![mesh()],
            LAYERED,
        );
        assert!(s.validate(1).is_err());
    }

    #[test]
    fn layer_rotation_and_colour_updates_reach_the_draw() {
        let (visual, _) = environment_visual(&mesh(), image([255; 4]), None).unwrap();
        // Init 0x59 binds the ramp to the rotation's x (base = x / pi),
        // update 0x35 writes it; init 0x5C / update 0x38 the red channel.
        let init = vec![
            init55([0.5, 0., 0.], 2, 0x8080_8040, 1),
            wop(0x59, 2, &[0, 1, 0]),
            wop(0x5c, 5, &[0, 1, 0]),
        ];
        let update = vec![wop(0x35, 2, &[]), wop(0x38, 5, &[])];
        let s = set(init, update, vec![visual], LAYERED);
        s.validate(1).unwrap();
        let sim = run(&s, 3, None);
        let p = &sim.particles[0];
        let env = sim.draws(&s)[0].environment.unwrap();
        assert_eq!(env.turn[0], -p.layer.rotation.x);
        assert!(p.layer.rotation.x != 0.);
        assert_eq!(env.colour, tint(p.layer.colour));
        assert!(
            (0x3c..=0x44).contains(&p.layer.colour[0]),
            "{:?}",
            p.layer.colour
        );
    }

    #[test]
    fn day_curve_sets_the_layer_colour() {
        let (visual, _) = environment_visual(&mesh(), image([255; 4]), None).unwrap();
        let init = vec![
            init55([0.; 3], 2, 0x8080_8080, 1),
            wop(0x6d, 2, &[0, 1, 0]),
            wop(0x6e, 4, &[0, 1, 0]),
        ];
        // Red from the ramp, green from no curve (register 8 empty), blue
        // and alpha from the ramp.
        let update = vec![
            wop(0x4a, 2, &[]),
            wop(0x4b, 8, &[]),
            wop(0x4c, 4, &[]),
            wop(0x4d, 4, &[]),
        ];
        let s = set(init, update, vec![visual], LAYERED);
        let p = &run(&s, 2, Some(0.5)).particles[0];
        assert_eq!(p.layer.colour, [127, 0, 127, 127]);
        // The main colour is untouched.
        assert_eq!(p.colour, [0x80; 4]);
        // Without a day the updates do nothing.
        let p = &run(&s, 2, None).particles[0];
        assert_eq!(p.layer.colour, [0x80; 4]);
        // Above 1 the byte wraps, as for updates 0x38-0x3B.
        let mut hot = s.clone();
        hot.curves[0].points = vec![[0., 1.2], [1., 1.2]];
        let p = &run(&hot, 2, Some(0.5)).particles[0];
        assert_eq!(p.layer.colour[0], (1.2f32 * 255.) as i32 & 0xff);
    }

    #[test]
    fn texture_matrix_follows_the_client_stage() {
        // A camera looking down engine -z: right x, up y, into the screen -z.
        let camera = Mat3::from_cols(Vec3::X, Vec3::Y, Vec3::NEG_Z).transpose();
        let source = Mat3::from_diagonal(Vec3::new(1., -1., 1.));
        let fixed = Environment {
            image: 0,
            turn: [0., -FRAC_PI_2, 0.],
            view: false,
            colour: [1.; 3],
            clamp: false,
        };
        // A normal facing the viewer is camera-space (0, 0, -1); a turn of
        // -pi/2 about y takes it to (1, 0, 0).
        let uv = fixed.coordinates(Vec3::Z, camera, source);
        assert!((uv[0] - 1.).abs() < 1e-6 && uv[1].abs() < 1e-6, "{uv:?}");
        // Screen-up normal: camera (0, 1, 0), unchanged by a y turn.
        let uv = fixed.coordinates(Vec3::Y, camera, source);
        assert!(uv[0].abs() < 1e-6 && (uv[1] - 1.).abs() < 1e-6, "{uv:?}");
        // The layer's own turn about z (applied first) rolls the map.
        let rolled = Environment {
            turn: [0., 0., -PI / 2.],
            ..fixed
        };
        let uv = rolled.coordinates(Vec3::X, camera, source);
        assert!(uv[0].abs() < 1e-6 && (uv[1] + 1.).abs() < 1e-6, "{uv:?}");
        // Flag bit 1: the turned vector, read as a source-world direction,
        // through the view once more: source y is engine -y, so with no
        // turn an up normal comes out pointing down.
        let view = Environment {
            turn: [0.; 3],
            view: true,
            ..fixed
        };
        let uv = view.coordinates(Vec3::Y, camera, source);
        assert!(uv[0].abs() < 1e-6 && (uv[1] + 1.).abs() < 1e-6, "{uv:?}");
    }

    #[test]
    fn bake_helpers_record_image_clamp_and_normals() {
        let mut args = vec![0; 9];
        args[8] = 7;
        bake_layer(&mut args, 3, true).unwrap();
        assert_eq!((args[4], args[8]), (4, 7 | LAYER_CLAMP));
        bake_layer(&mut args, 0, false).unwrap();
        assert_eq!((args[4], args[8]), (1, 7));
        assert!(bake_layer(&mut [0; 5], 0, false).is_err());
        assert!(clamped(*b"!sp0") && !clamped(*b"spec"));
        let base = mesh();
        let normals = vec![[0., 0., 1.], [0., 1., 0.], [1., 0., 0.]];
        let (v, i) = environment_visual(&base, image([1, 2, 3, 4]), Some(normals.clone())).unwrap();
        assert_eq!(i, 1);
        assert_eq!(v.layer.surface.images[1].pixels[..4], [1, 2, 3, 4]);
        let got: Vec<_> = v.layer.mesh.vertices.iter().map(|v| v.normal).collect();
        assert_eq!(got, normals);
        // A wrong count keeps the face normals.
        let (v, _) = environment_visual(&base, image([0; 4]), Some(vec![[0.; 3]])).unwrap();
        assert_eq!(v.layer.mesh.vertices, base.layer.mesh.vertices);
    }

    #[test]
    fn source_normals_follow_the_kept_triangles() {
        // A type-0x1F model of one untextured group of two triangles, the
        // first of zero area (dropped), the second with one NaN normal.
        let mut bytes = 6u32.to_le_bytes().to_vec();
        bytes.extend_from_slice(&[0, 1]);
        bytes.extend_from_slice(&2u16.to_le_bytes());
        bytes.extend_from_slice(&2u16.to_le_bytes());
        bytes.extend_from_slice(&[0; 4]);
        let vertex = |b: &mut Vec<u8>, p: [f32; 3], n: [f32; 3]| {
            for v in p.into_iter().chain(n) {
                b.extend_from_slice(&v.to_le_bytes());
            }
            b.extend_from_slice(&0x8080_8080u32.to_le_bytes());
            b.extend_from_slice(&[0; 8]);
        };
        for _ in 0..3 {
            vertex(&mut bytes, [1., 1., 1.], [0., 1., 0.]);
        }
        vertex(&mut bytes, [0., 0., 0.], [0., 0., 2.]);
        vertex(&mut bytes, [1., 0., 0.], [f32::NAN, 0., 0.]);
        vertex(&mut bytes, [0., 1., 0.], [0., 3., 4.]);
        bytes.resize(bytes.len().next_multiple_of(16), 0);
        let normals = source_normals(&bytes).unwrap();
        assert_eq!(normals, vec![[0., 0., 1.], [0., 0., 1.], [0., 0.6, 0.8]]);
    }
}
