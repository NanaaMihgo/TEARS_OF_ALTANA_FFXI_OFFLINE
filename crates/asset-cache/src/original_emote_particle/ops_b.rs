//! Generator ops of the point-light particle and of the zone effects that
//! go with it (client behaviour, read from the client and described in the
//! engine's own words).
//!
//! * **Point lights.** A kind-0x47 particle draws nothing; it is a dynamic
//!   point light at the particle's place, coloured by the particle colour
//!   (0x80 = 1), with a radius and an intensity, each times a scale. Init
//!   0x58 sets the four values; init 0x7C / 0x7D store a curve, its mode and
//!   the current intensity / radius as a curve base in registers N..N+2 (the
//!   shape of init 0x21); update 0x5B / 0x5C set the intensity / radius from
//!   that curve over the particle's life (0 without a curve), update 0x49
//!   the intensity from a curve of the day phase. [`Simulation::lights`]
//!   gives the lights of the live particles: range = radius × radius scale,
//!   strength = max(intensity, 0) × intensity scale × the particle's fade
//!   factor of the update; a range or strength of 0 or less gives no light.
//! * **Depth-driven scale and roll.** Update 0x5A sets the scale to a base
//!   vector plus, past a start depth, the depth beyond it times a rate;
//!   update 0x59 sets rotation z from the depth, wrapped by 2π and moved
//!   down by π. The depth is the particle's sort key (its sort bias minus
//!   the view-space z, or the bias alone with create flag bit 22); without a
//!   camera it is the client constructor's zero.
//! * **Specular colour by day.** Updates 0x4A-0x4D set one byte of a mesh
//!   particle's specular colour from a day curve. The engine draws meshes
//!   without the specular colour (as it does init 0x55's), so they change
//!   nothing here.
use super::{weather, Op, Particle, Particles, Simulation, KIND_LIGHT, REGISTERS};
use glam::{Mat4, Vec3};
use std::f32::consts::{PI, TAU};

/// Create flag bit 22: the sort key is the sort bias alone.
const FLAG_FIXED_SORT: u32 = 1 << 22;

/// The light of a kind-0x47 particle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Light {
    pub radius: f32,
    pub intensity: f32,
    pub radius_scale: f32,
    pub intensity_scale: f32,
}

/// One point light a particle gives, in the particle set's (client) space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ParticleLight {
    /// The particle that gives it.
    pub particle: u32,
    /// Its generator (an index into the set's generators): the client
    /// keys a light's slot by the generator's name.
    pub generator: usize,
    pub position: [f32; 3],
    /// Red, green and blue; 1 = the client's 0x80.
    pub colour: [f32; 3],
    /// Distance beyond which the light adds nothing.
    pub range: f32,
    /// The client strength (its intensity after the scale and the fade).
    pub strength: f32,
}

/// The light a new particle of `kind` starts with: none but for the light
/// particle, whose values the client constructor leaves at zero.
pub(super) fn born(kind: u8) -> Option<Light> {
    (kind == KIND_LIGHT).then_some(Light {
        radius: 0.,
        intensity: 0.,
        radius_scale: 0.,
        intensity_scale: 0.,
    })
}

/// Init 0x58: the light's radius, intensity and their scales (words 2 and
/// 3 hold the scales less one). Only the light particle takes it.
pub(super) fn init_light(p: &mut Particle, op: &Op) {
    if let Some(light) = &mut p.light {
        *light = Light {
            radius: op.f(0),
            intensity: op.f(1),
            radius_scale: op.f(2) + 1.,
            intensity_scale: op.f(3) + 1.,
        };
    }
}

/// Init 0x7C (intensity) / 0x7D (radius): curve at N, mode at N+1 and the
/// light's current value as the curve base at N+2.
pub(super) fn init_light_curve(p: &mut Particle, op: &Op) {
    let r = usize::from(op.reg);
    if r + 2 >= REGISTERS {
        return;
    }
    let base = p.light.map_or(0., |l| {
        if op.code == 0x7c {
            l.intensity
        } else {
            l.radius
        }
    });
    p.regs[r] = op.word(1);
    p.regs[r + 1] = op.word(2);
    p.regs[r + 2] = base.to_bits();
}

/// The curve, mode and base in registers N..N+2.
fn curve_value(set: &Particles, regs: &[u32; REGISTERS], r: usize, u: f32) -> Option<f32> {
    let c = (*regs.get(r)? as usize).checked_sub(1)?;
    let curve = set.curves.get(c)?;
    let mode = *regs.get(r + 1)?;
    let base = f32::from_bits(*regs.get(r + 2)?);
    Some(curve.at(mode, Some(base), u))
}

/// Update 0x5B (intensity) / 0x5C (radius): the curve over the particle's
/// life; 0 without a curve.
pub(super) fn update_light_curve(set: &Particles, p: &mut Particle, op: &Op) {
    let value = curve_value(set, &p.regs, usize::from(op.reg), p.t).unwrap_or(0.);
    if let Some(light) = &mut p.light {
        if op.code == 0x5b {
            light.intensity = value;
        } else {
            light.radius = value;
        }
    }
}

/// Update 0x49: the intensity from the curve at N (mode N+1) at the day
/// phase; nothing without a day (outside the weather update).
pub(super) fn update_light_day(set: &Particles, p: &mut Particle, op: &Op, day: Option<f32>) {
    let Some(day) = day else {
        return;
    };
    let r = usize::from(op.reg);
    let value = p
        .regs
        .get(r)
        .and_then(|i| i.checked_sub(1))
        .and_then(|i| set.curves.get(i as usize))
        .map_or(0., |curve| {
            curve.at(p.regs.get(r + 1).copied().unwrap_or(0), None, day)
        });
    if let Some(light) = &mut p.light {
        light.intensity = value;
    }
}

/// The particle's sort key under `view` (its sort bias minus the view-space
/// z, or the bias alone with create flag bit 22); 0 without a view, the
/// client constructor's value. ENGINE: the key of the current place, where
/// the client reads the one its previous draw left.
pub(super) fn sort_key(p: &Particle, frame: Mat4, view: Option<Mat4>) -> f32 {
    let Some(view) = view else {
        return 0.;
    };
    if p.flags & FLAG_FIXED_SORT != 0 {
        return p.sort;
    }
    let camera = weather::Camera { view, distance: 1. };
    p.sort - weather::visibility::view_point(p, frame, camera).z
}

/// Update 0x5A: scale = (a0, a1, a2) + max(key - a3, 0) × a4.
pub(super) fn depth_scale(p: &mut Particle, op: &Op, key: f32) {
    let d = key - op.f(3);
    let grow = if d > 0. { d * op.f(4) } else { 0. };
    p.scale = op.v3(0) + Vec3::splat(grow);
}

/// Update 0x59: rotation z = (key × a0 + a1) mod 2π − π, the remainder
/// keeping the sign of the dividend.
pub(super) fn depth_roll(p: &mut Particle, op: &Op, key: f32) {
    let v = (key * op.f(0) + op.f(1)) % TAU - PI;
    if v.is_finite() {
        p.rotation.z = v;
    }
}

impl Simulation {
    /// The point lights of the live light particles (kind 0x47), in birth
    /// order: at the particle's place in its frame, its colour / 0x80, range
    /// radius × radius scale and strength max(intensity, 0) × intensity
    /// scale × its fade factor (weather or scene) of the last update. A
    /// light whose range or strength is not positive gives nothing.
    pub fn lights(&self) -> Vec<ParticleLight> {
        self.particles
            .iter()
            .filter_map(|p| {
                let light = p.light?;
                let range = light.radius * light.radius_scale;
                let fade = self.weather_factors.get(&p.id).copied().unwrap_or(1.)
                    * self.scene_history.get(&p.id).map_or(1., |h| h.visibility);
                let strength = light.intensity.max(0.) * light.intensity_scale * fade;
                if !(range > 0. && strength > 0.) || !range.is_finite() || !strength.is_finite() {
                    return None;
                }
                let frame = self.instance_frame(p);
                let position = super::particle_frame(p, frame).transform_point3(Vec3::ZERO);
                if !position.is_finite() {
                    return None;
                }
                Some(ParticleLight {
                    particle: p.id,
                    generator: p.generator,
                    position: position.to_array(),
                    colour: [0, 1, 2].map(|c| p.colour[c].clamp(0, 255) as f32 / 128.),
                    range,
                    strength,
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::super::{
        known, reference, weather, Create, CurvePoints, Generator, Launch, Op, Particles, Point,
        Pose, Reference, Schedule, Section, Simulation, KIND_LIGHT,
    };
    use glam::{Mat4, Vec3};
    use std::f32::consts::{PI, TAU};

    fn op(code: u8, reg: u8, args: &[f32]) -> Op {
        Op {
            code,
            reg,
            args: args.iter().map(|v| v.to_bits()).collect(),
        }
    }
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
    /// One generator of `kind` with no visual, ten ticks of life.
    fn set(kind: u8, init: Vec<Op>, update: Vec<Op>, curves: Vec<CurvePoints>) -> Particles {
        Particles {
            visuals: Vec::new(),
            curves,
            generators: vec![Generator {
                name: *b"test",
                anchor: 0x0440_02b1,
                caster: point(),
                target: point(),
                interval: [999, 0],
                flags: 0,
                scale_factors: [0.; 2],
                create: Create {
                    flags: 0,
                    position: [0.; 3],
                    kind,
                    life: 10,
                    life_random: 0,
                },
                visual: None,
                wave: None,
                ops: [vec![wop(0x11, 0, &[0x3ff])], init, update, Vec::new()],
            }],
        }
    }
    /// Run `set` for `ticks` ticks (one launch at tick 0) under `context`.
    fn run(
        set: &Particles,
        ticks: u32,
        context: Option<weather::visibility::UpdateContext>,
    ) -> Simulation {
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
        sim.weather_context = context;
        sim.advance_to(set, &schedule, ticks, &pose);
        sim
    }
    fn context(day_phase: f32, view: Mat4) -> weather::visibility::UpdateContext {
        weather::visibility::UpdateContext {
            camera: weather::Camera {
                view,
                distance: 100.,
            },
            day_phase,
            distance: true,
            calendar: [0; 3],
        }
    }
    fn ramp() -> CurvePoints {
        CurvePoints {
            points: vec![[0., 0.], [1., 1.]],
        }
    }

    #[test]
    fn ops_are_known_and_reference_their_curves() {
        for code in [0x58, 0x6c, 0x6d, 0x6e, 0x6f, 0x70, 0x7c, 0x7d] {
            assert!(known(Section::Init, code), "init {code:02x}");
        }
        for code in [0x49, 0x4a, 0x4b, 0x4c, 0x4d, 0x59, 0x5a, 0x5b, 0x5c] {
            assert!(known(Section::Update, code), "update {code:02x}");
        }
        // Update 0x43 (a sound's volume by day) is played by ops_g.
        assert!(known(Section::Update, 0x43));
        for code in [0x6c, 0x6d, 0x6e, 0x6f, 0x70, 0x7c, 0x7d] {
            assert_eq!(reference(Section::Init, code), Reference::Curve);
        }
        assert_eq!(reference(Section::Init, 0x58), Reference::None);
        // A light particle has no visual and is playable.
        set(
            KIND_LIGHT,
            vec![op(0x58, 0, &[1.; 4])],
            Vec::new(),
            Vec::new(),
        )
        .validate(1)
        .unwrap();
    }

    #[test]
    fn a_light_particle_gives_its_light() {
        let init = vec![
            wop(0x16, 0, &[0x80_20_40_80]),
            op(0x58, 0, &[10., 20., 0.5, 1.]),
        ];
        let lit = set(
            KIND_LIGHT,
            init.clone(),
            vec![wop(0x0e, 0, &[])],
            Vec::new(),
        );
        let sim = run(&lit, 2, None);
        let lights = sim.lights();
        assert_eq!(lights.len(), 1);
        let light = lights[0];
        assert_eq!(light.range, 15.);
        assert_eq!(light.strength, 40.);
        assert_eq!(light.colour, [1., 0.5, 0.25]);
        assert_eq!(light.position, [0.; 3]);
        // Another kind takes no light from 0x58.
        let mesh = set(0x0b, init, Vec::new(), Vec::new());
        assert!(run(&mesh, 2, None).lights().is_empty());
        // A negative intensity or a zero radius gives none.
        for args in [[10., -1., 0., 0.], [0., 20., 0., 0.]] {
            let dark = set(KIND_LIGHT, vec![op(0x58, 0, &args)], Vec::new(), Vec::new());
            assert!(run(&dark, 2, None).lights().is_empty());
        }
    }

    #[test]
    fn light_curves_run_from_the_light_s_own_values() {
        let init = vec![
            op(0x58, 0, &[4., 2., 0., 0.]),
            wop(0x7c, 0, &[0, 1, 0]),
            wop(0x7d, 3, &[0, 1, 0]),
        ];
        // 0x7C/0x7D: curve, mode and the current intensity / radius.
        let s = set(KIND_LIGHT, init.clone(), Vec::new(), vec![ramp()]);
        let sim = run(&s, 1, None);
        let regs = &sim.particles[0].regs;
        assert_eq!(&regs[..6], &[1, 0, 2f32.to_bits(), 1, 0, 4f32.to_bits()]);
        // 0x5B/0x5C: the ramp from the base to 1 over the life.
        let update = vec![wop(0x0e, 0, &[]), wop(0x5b, 0, &[]), wop(0x5c, 3, &[])];
        let s = set(KIND_LIGHT, init, update, vec![ramp()]);
        let sim = run(&s, 4, None);
        let p = &sim.particles[0];
        let light = p.light.unwrap();
        assert!(p.t > 0.);
        assert!((light.intensity - (2. + (1. - 2.) * p.t)).abs() < 1e-6);
        assert!((light.radius - (4. + (1. - 4.) * p.t)).abs() < 1e-6);
        // No curve: the value is 0.
        let update = vec![wop(0x5b, 7, &[]), wop(0x5c, 7, &[])];
        let s = set(
            KIND_LIGHT,
            vec![op(0x58, 0, &[4., 2., 0., 0.])],
            update,
            Vec::new(),
        );
        let light = run(&s, 2, None).particles[0].light.unwrap();
        assert_eq!((light.intensity, light.radius), (0., 0.));
    }

    #[test]
    fn the_day_curve_sets_the_intensity_only_with_a_day() {
        let init = vec![op(0x58, 0, &[4., 2., 0., 0.]), wop(0x6c, 0, &[0, 1, 0])];
        let s = set(KIND_LIGHT, init, vec![wop(0x49, 0, &[])], vec![ramp()]);
        // 0x6C stores the curve and its mode.
        let sim = run(&s, 2, None);
        assert_eq!(&sim.particles[0].regs[..2], &[1, 0]);
        // Without a day the intensity keeps 0x58's value.
        assert_eq!(sim.particles[0].light.unwrap().intensity, 2.);
        let sim = run(&s, 2, Some(context(0.25, Mat4::IDENTITY)));
        assert_eq!(sim.particles[0].light.unwrap().intensity, 0.25);
    }

    #[test]
    fn day_register_ops_store_curve_and_mode() {
        let init = (0x6c..=0x70)
            .enumerate()
            .map(|(i, code)| wop(code, 2 * i as u8, &[0, 1, 5]))
            .collect();
        let update = vec![
            wop(0x4a, 0, &[]),
            wop(0x4b, 2, &[]),
            wop(0x4c, 4, &[]),
            wop(0x4d, 6, &[]),
        ];
        let s = set(0x0b, init, update, vec![ramp()]);
        let sim = run(&s, 2, Some(context(0.5, Mat4::IDENTITY)));
        let p = &sim.particles[0];
        assert_eq!(&p.regs[..10], &[1, 5, 1, 5, 1, 5, 1, 5, 1, 5]);
        // The specular colour is not drawn: the colour is untouched.
        assert_eq!(p.colour, [0x80; 4]);
    }

    #[test]
    fn depth_scales_and_rolls_the_particle() {
        // A camera 30 units behind the particle (view z = -30), sort bias 2.
        let view = Mat4::from_translation(Vec3::new(0., 0., -30.));
        let init = vec![op(0x30, 0, &[2.])];
        let update = vec![
            op(0x5a, 0, &[1., 2., 3., 12., 0.5]),
            op(0x59, 0, &[0.25, 1.]),
        ];
        let s = set(0x0b, init.clone(), update.clone(), Vec::new());
        let p = &run(&s, 2, Some(context(0., view))).particles[0];
        // key = 2 - (-30) = 32: scale = base + (32 - 12) × 0.5.
        assert_eq!(p.scale, Vec3::new(11., 12., 13.));
        assert!((p.rotation.z - ((32. * 0.25 + 1.) % TAU - PI)).abs() < 1e-5);
        // Without a camera the key is 0: the base scale, a1 − π.
        let p = &run(&s, 2, None).particles[0];
        assert_eq!(p.scale, Vec3::new(1., 2., 3.));
        assert!((p.rotation.z - (1. - PI)).abs() < 1e-6);
        // Create flag bit 22: the key is the bias alone (2 < 12).
        let mut fixed = s.clone();
        fixed.generators[0].create.flags = 1 << 22;
        let p = &run(&fixed, 2, Some(context(0., view))).particles[0];
        assert_eq!(p.scale, Vec3::new(1., 2., 3.));
    }
}
