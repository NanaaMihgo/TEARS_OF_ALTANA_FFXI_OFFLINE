//! Generator ops read from the client's behaviour: init ops that
//! bind curves, copy what the particle's parent holds, pick a spawn point
//! from a point list, tune sound particles or carry anchor offsets, and
//! update op 0x64 (turn with the direction of travel).
//!
//! The client hands a particle's init list the element it was emitted from
//! (the particle a child generator rides on, a dying particle's death
//! burst, the particle whose init op 0x3C fired a burst). [`Parent`] is
//! what the engine knows of that element.
//!
//! Notes on the client's behaviour, in the engine's terms:
//! - Init 0x1A adds a signed random amount below each of its three 16-bit
//!   arguments to the red, green and blue colour rates (the halves of the
//!   registers init 0x19 sets and update 0x0B steps by).
//! - Init 0x39, 0x50, 0x51, 0x95 and 0x97 bind a curve (register N) and its
//!   mode (N+1) like init 0x21; 0x95 and 0x97 run 0x21's and 0x23's
//!   handlers (base: position x or z). 0x39's base (N+2) is the distortion
//!   strength of a distortion mesh or ring. 0x50 and 0x51 then copy the x
//!   or y velocity of the generator's first update op 0x02 into its z.
//! - Init 0x49, 0x4A, 0x79, 0x7A, 0x98 and 0x9D read the parent: scale,
//!   texture offset, rotation added, scale added, life and the registers of
//!   its init op 0x3E, sort bias. Init 0x47 takes the parent's rotation,
//!   0x48 its colour (all four bytes), and 0x46 its velocity: the
//!   registers of the parent generator's first update op 0x02, times word
//!   0, into registers N..N+2, with 1.0 in N+3.
//! - Init 0x4E and 0x4F add one point of a point list (a type-0x3E chunk
//!   the bake copies into the op) to the position: a random one, or the
//!   generator's particle count modulo the list. A single-file generator
//!   only stores the index in a kind-specific field instead.
//! - Init 0x87 saves the position for update 0x64, which turns the particle
//!   by the change in its horizontal travel direction.
//! - Init 0x9B places the particle at its parent's world position.
//! - Init 0x7B is never run by the interpreter: the generator's anchor
//!   reads its two vectors as offsets of the caster and target points,
//!   turned by each actor's heading ([`anchor_offsets`]).
//! - Init 0x7E and 0x7F (copy the parent light's intensity / radius) are
//!   run by `ops_f`; [`Parent`] carries the parent's light for them.
//! - No-ops in the engine: 0x57 (kind 0x23 only), 0x88 and 0x9C (a four-character tag; no particle code reads
//!   it), 0x8A, 0x92 and 0x9E (a sound particle's out-of-range and
//!   distance modes, which `ops_g` reads when a sound is born).

use super::{
    get_vec, set_vec, Generator, Op, Particle, Particles, Rng, Section, Simulation, TransferParent,
    FLAG_DISTORTION, KIND_MESH, KIND_RING, REGISTERS,
};
use glam::{Mat4, Vec3};

/// The init ops this module runs (or admits as no-ops).
pub(super) fn init_op(code: u8) -> bool {
    matches!(
        code,
        0x1a | 0x39
            | 0x46
            | 0x47
            | 0x48
            | 0x49
            | 0x4a
            | 0x4e
            | 0x4f
            | 0x50
            | 0x51
            | 0x57
            | 0x79
            | 0x7a
            | 0x7b
            | 0x87
            | 0x88
            | 0x8a
            | 0x92
            | 0x95
            | 0x97
            | 0x98
            | 0x9b
            | 0x9c
            | 0x9d
            | 0x9e
    )
}

/// The update ops this module runs.
pub(super) fn update_op(code: u8) -> bool {
    code == 0x64
}

/// The most points an init 0x4E/0x4F command holds inline (the bake copies
/// the list into the op's argument words after the three of its own; the
/// install's lists hold up to a few hundred).
pub const MAX_INLINE_POINTS: usize = 512;

/// What a new particle reads of the element it was emitted from. Fields the
/// engine does not know for this kind of parent are `None` (the op then
/// leaves the particle as it is).
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Parent {
    rotation: Option<Vec3>,
    scale: Option<Vec3>,
    uv: Option<[f32; 2]>,
    sort: Option<f32>,
    colour: Option<[i32; 4]>,
    /// Remaining and total life.
    life: Option<(f32, f32)>,
    /// The parent's registers and generator.
    regs: Option<([u32; REGISTERS], usize)>,
    /// The parent's point light (a kind-0x47 parent), for `ops_f`.
    light: Option<super::ops_b::Light>,
}
impl Parent {
    fn of(p: &Particle) -> Self {
        Self {
            rotation: Some(p.rotation),
            scale: Some(p.scale),
            uv: Some(p.uv),
            sort: Some(p.sort),
            colour: Some(p.colour),
            life: Some((p.life, p.total)),
            regs: Some((p.regs, p.generator)),
            light: p.light,
        }
    }
    /// The parent particle's generator, when the parent is a particle.
    pub(super) fn generator(&self) -> Option<usize> {
        self.regs.map(|(_, g)| g)
    }

    /// The parent's point light, if it is a light particle.
    pub(super) fn light(&self) -> Option<super::ops_b::Light> {
        self.light
    }
}

/// Whether any init op of `g` reads its particle's parent.
fn reads_parent(g: &Generator) -> bool {
    g.ops[Section::Init as usize].iter().any(|o| {
        matches!(
            o.code,
            0x46 | 0x47 | 0x48 | 0x49 | 0x4a | 0x79 | 0x7a | 0x7e | 0x7f | 0x94 | 0x98 | 0x9d
        )
    })
}

/// The parent a particle of `g` is born from: the particle its instance
/// rides on, the particle a burst comes from, else what a hand-off or a
/// transfer carries of its source element.
pub(super) fn parent(
    sim: &Simulation,
    g: &Generator,
    rider: Option<u32>,
    burst: bool,
    handoff: Option<(Vec3, Vec3, Vec3)>,
    transfer: Option<&TransferParent>,
) -> Option<Parent> {
    if !reads_parent(g) {
        return None;
    }
    let source = if burst { sim.burst_parent } else { rider };
    if let Some(q) = source.and_then(|id| sim.particles.iter().find(|q| q.id == id)) {
        return Some(Parent::of(q));
    }
    if let Some((_, rotation, scale)) = handoff {
        return Some(Parent {
            rotation: Some(rotation),
            scale: Some(scale),
            ..Parent::default()
        });
    }
    transfer.map(|t| Parent {
        rotation: Some(t.rotation),
        sort: Some(t.sort),
        ..Parent::default()
    })
}

/// What the init ops of this module read besides the particle.
pub(super) struct InitContext<'a> {
    pub(super) set: &'a Particles,
    pub(super) generator: &'a Generator,
    pub(super) parent: Option<&'a Parent>,
    /// Particles the instance made before this one.
    pub(super) counter: u32,
    /// A hand-off batch's source particle's world position.
    pub(super) handoff: Option<Vec3>,
    pub(super) frame: Mat4,
    pub(super) frame_scale: Vec3,
}

/// A signed random value below `n` in size (0 when `n` is 0): the client's
/// signed remainder of its 32-bit random number.
fn signed_below(rng: &mut Rng, n: i32) -> i32 {
    if n == 0 {
        0
    } else {
        (rng.next() as i32).wrapping_rem(n)
    }
}

/// One wrap of an angle past ±π, with the client's constants.
#[allow(clippy::approx_constant)]
fn wrap_client(a: f32) -> f32 {
    let w = if a > 3.141_592 {
        a - 6.283_184
    } else if a < -3.141_592 {
        a + 6.283_184
    } else {
        a
    };
    if w.is_finite() {
        w
    } else {
        0.
    }
}

/// Run init op `op` (one of [`init_op`]) on the new particle `p`.
pub(super) fn init(op: &Op, p: &mut Particle, rng: &mut Rng, cx: &InitContext<'_>) {
    let r = usize::from(op.reg);
    let parent = cx.parent;
    match op.code {
        0x1a => {
            if r + 1 < REGISTERS {
                for k in 0..3 {
                    let n = i32::from((op.word(k / 2) >> (16 * (k % 2))) as u16 as i16);
                    let d = signed_below(rng, n) as u16;
                    let word = &mut p.regs[r + k / 2];
                    let shift = 16 * (k % 2);
                    let rate = ((*word >> shift) as u16).wrapping_add(d);
                    *word = (*word & !(0xffff << shift)) | (u32::from(rate) << shift);
                }
            }
        }
        0x39 | 0x50 | 0x51 | 0x95 | 0x97 => {
            if r + 2 >= REGISTERS {
                return;
            }
            p.regs[r] = op.word(1);
            p.regs[r + 1] = op.word(2);
            match op.code {
                0x95 => p.regs[r + 2] = p.position.x.to_bits(),
                0x97 => p.regs[r + 2] = p.position.z.to_bits(),
                0x39 => {
                    if let Some(strength) = distortion_strength(cx.generator, op) {
                        p.regs[r + 2] = strength.to_bits();
                    }
                }
                _ => {
                    let velocity = cx.generator.ops[Section::Update as usize]
                        .iter()
                        .find(|o| o.code == 0x02)
                        .map(|o| usize::from(o.reg));
                    if let Some(n) = velocity.filter(|n| n + 2 < REGISTERS) {
                        p.regs[n + 2] = p.regs[n + usize::from(op.code - 0x50)];
                    }
                }
            }
        }
        0x46 => {
            let Some((regs, generator)) = parent.and_then(|q| q.regs) else {
                return;
            };
            let velocity = cx
                .set
                .generators
                .get(generator)
                .and_then(|g| {
                    g.ops[Section::Update as usize]
                        .iter()
                        .find(|o| o.code == 0x02)
                })
                .map(|o| usize::from(o.reg));
            if let Some(m) = velocity.filter(|m| m + 2 < REGISTERS && r + 3 < REGISTERS) {
                set_vec(&mut p.regs, r, get_vec(&regs, m) * op.f(0));
                p.regs[r + 3] = 1f32.to_bits();
            }
        }
        0x47 => {
            if let Some(rotation) = parent.and_then(|q| q.rotation) {
                p.rotation = rotation;
            }
        }
        0x48 => {
            if let Some(colour) = parent.and_then(|q| q.colour) {
                p.colour = colour;
            }
        }
        0x49 => {
            if let Some(scale) = parent.and_then(|q| q.scale) {
                p.scale = scale;
            }
        }
        0x4a => {
            if let Some(uv) = parent.and_then(|q| q.uv) {
                p.uv = uv;
            }
        }
        0x79 => {
            if let Some(rotation) = parent.and_then(|q| q.rotation) {
                p.rotation += rotation;
            }
        }
        0x7a => {
            if let Some(scale) = parent.and_then(|q| q.scale) {
                p.scale += scale;
            }
        }
        0x9d => {
            if let Some(sort) = parent.and_then(|q| q.sort) {
                p.sort = sort;
            }
        }
        0x98 => {
            let Some((life, total)) = parent.and_then(|q| q.life) else {
                return;
            };
            if life == 0. {
                return;
            }
            p.life = life;
            p.total = total;
            let Some((regs, generator)) = parent.and_then(|q| q.regs) else {
                return;
            };
            let slot = cx
                .set
                .generators
                .get(generator)
                .and_then(|g| {
                    g.ops[Section::Init as usize]
                        .iter()
                        .find(|o| o.code == 0x3e)
                })
                .map(|o| usize::from(o.reg));
            if let Some(n) = slot.filter(|n| n + 3 < REGISTERS && r + 3 < REGISTERS) {
                p.regs[r] = regs[n];
                p.regs[r + 3] = regs[n + 3];
            }
        }
        0x4e | 0x4f => {
            if cx.generator.single_file() {
                return;
            }
            // Init 0x94 may have given this op another generator's list.
            let op = super::ops_h::point_list(cx.set, op);
            let count = (op.word(1) as usize)
                .min(MAX_INLINE_POINTS)
                .min(op.args.len().saturating_sub(3) / 3);
            if count == 0 {
                return;
            }
            let i = if op.code == 0x4e {
                rng.next() as usize % count
            } else {
                (cx.counter as usize + 1) % count
            };
            p.position += op.v3(3 + 3 * i);
        }
        0x87 => {
            if r + 5 < REGISTERS {
                set_vec(&mut p.regs, r, p.position);
                set_vec(&mut p.regs, r + 3, Vec3::ZERO);
            }
        }
        0x9b => {
            // The engine's frame already carries a riding or bursting
            // parent's place; only a hand-off batch has its source apart.
            // ENGINE: divided by the frame scale like init 0x45's hand-off.
            if let Some(world) = cx.handoff {
                p.position += cx.frame.inverse().transform_point3(world)
                    / cx.frame_scale.max(Vec3::splat(1e-3));
            }
        }
        // 0x57: only a kind-0x23 particle; 0x7E/0x7F: only a kind-0x47
        // particle (kinds the engine never plays). 0x88/0x9C: a tag no
        // particle code reads. 0x8A/0x92/0x9E: a sound particle's
        // out-of-range flag and distance mode (3D, horizontal), which the
        // engine's audio does not model. 0x7B: read by the anchor only.
        _ => (),
    }
}

/// Init 0x39's base: a distortion mesh's or ring's strength (the last init
/// 0x32 before `op`; ENGINE: 0 without one). `None` for other particles.
fn distortion_strength(g: &Generator, op: &Op) -> Option<f32> {
    let kind = g.create.kind;
    let distortion = kind == KIND_RING && g.create.flags & FLAG_DISTORTION != 0
        || KIND_MESH.contains(&kind) && g.create.flags & (1 << 21) != 0;
    if !distortion {
        return None;
    }
    let ops = &g.ops[Section::Init as usize];
    let at = ops
        .iter()
        .position(|o| std::ptr::eq(o, op))
        .unwrap_or(ops.len());
    Some(
        ops[..at]
            .iter()
            .rev()
            .find(|o| o.code == 0x32)
            .map_or(0., |o| o.f(1)),
    )
}

/// Run update op 0x64 on `p`: the angle between the last two steps of the
/// particle's horizontal travel, times each nonzero argument, becomes that
/// rotation component; then the position and step are saved again.
pub(super) fn update(op: &Op, p: &mut Particle) {
    let r = usize::from(op.reg);
    if op.code != 0x64 || r + 5 >= REGISTERS {
        return;
    }
    let step = p.position - get_vec(&p.regs, r);
    let previous = get_vec(&p.regs, r + 3);
    let a = -previous.z.atan2(previous.x);
    let (s, c) = a.sin_cos();
    let turn = (step.x * s + step.z * c).atan2(step.x * c - step.z * s);
    for k in 0..3 {
        let factor = op.f(k);
        if factor != 0. {
            p.rotation[k] = wrap_client(turn * factor);
        }
    }
    set_vec(&mut p.regs, r, p.position);
    set_vec(&mut p.regs, r + 3, step);
}

/// Init 0x7B's two vectors: offsets of the caster and target points of the
/// generator's anchor, each turned by its actor's heading. Zero without
/// the op.
pub(super) fn anchor_offsets(g: &Generator) -> (Vec3, Vec3) {
    g.ops[Section::Init as usize]
        .iter()
        .find(|o| o.code == 0x7b)
        .map_or((Vec3::ZERO, Vec3::ZERO), |o| (o.v3(0), o.v3(3)))
}

/// Bake init 0x4E/0x4F: copy the named type-0x3E point list (`payload`:
/// a count, 12 bytes, then 16-byte points) into `args` after the op's
/// own three words (word 1, the name, becomes the point count). A
/// single-file generator does not read the list: its op keeps no points.
pub(crate) fn bake_point_list(
    code: u8,
    args: &mut Vec<u32>,
    payload: Option<&[u8]>,
    single_file: bool,
) -> Result<(), String> {
    if args.len() != 3 {
        return Err(format!("init {code:02x} size"));
    }
    if single_file {
        args[1] = 0;
        return Ok(());
    }
    if args[2] & 1 != 0 {
        // The client turns the point by the attached actor's matrix; the
        // engine has no such frame for it yet.
        return Err(format!("init {code:02x} attached point list"));
    }
    let payload = payload.ok_or_else(|| format!("init {code:02x} no point list"))?;
    let word = |at: usize| -> Option<u32> {
        Some(u32::from_le_bytes(
            payload.get(at..at + 4)?.try_into().ok()?,
        ))
    };
    let count = word(0).ok_or_else(|| format!("init {code:02x} point list"))? as usize;
    if count == 0 || count > MAX_INLINE_POINTS {
        return Err(format!("init {code:02x} point list of {count}"));
    }
    let mut points = Vec::with_capacity(3 * count);
    for i in 0..count {
        for c in 0..3 {
            let v =
                word(16 + 16 * i + 4 * c).ok_or_else(|| format!("init {code:02x} point list"))?;
            if !f32::from_bits(v).is_finite() {
                return Err(format!("init {code:02x} point list"));
            }
            points.push(v);
        }
    }
    args[0] = 0;
    args[1] = count as u32;
    args.extend(points);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::{Create, Launch, Point, Pose, Schedule, Visual};
    use super::*;

    fn point() -> Point {
        Point {
            index: 0,
            bone: 0,
            offset: [0.; 3],
            rotation: [0.; 3],
        }
    }

    fn wop(code: u8, reg: u8, args: &[u32]) -> Op {
        Op {
            code,
            reg,
            args: args.to_vec(),
        }
    }

    fn f(v: &[f32]) -> Vec<u32> {
        v.iter().map(|x| x.to_bits()).collect()
    }

    fn generator(init: Vec<Op>, update: Vec<Op>) -> Generator {
        Generator {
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
                kind: 0x57,
                life: 10,
                life_random: 0,
            },
            visual: None,
            wave: None,
            ops: [Vec::new(), init, update, Vec::new()],
        }
    }

    fn set(generators: Vec<Generator>) -> Particles {
        Particles {
            visuals: Vec::<Visual>::new(),
            curves: vec![super::super::CurvePoints {
                points: vec![[0., 0.], [1., 1.]],
            }],
            generators,
        }
    }

    /// The particles of the first tick of generator 0.
    fn born(s: &Particles, seed: u64) -> Simulation {
        assert!(s.validate(1).is_ok(), "set validates");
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
        let mut sim = Simulation::new(seed);
        sim.advance_to(s, &schedule, 1, &pose);
        sim
    }

    #[test]
    fn module_ops_are_known() {
        for code in [
            0x1a, 0x39, 0x49, 0x4a, 0x4e, 0x4f, 0x50, 0x51, 0x57, 0x79, 0x7a, 0x7b, 0x87, 0x88,
            0x8a, 0x92, 0x95, 0x97, 0x98, 0x9b, 0x9c, 0x9d, 0x9e,
        ] {
            assert!(init_op(code), "{code:02x}");
            assert!(super::super::known(Section::Init, code), "{code:02x}");
        }
        assert!(super::super::known(Section::Update, 0x64));
        // 0x86, 0x89, 0x93 and 0x94: see ops_h; init 0x6B is played by ops_g.
        assert!(!super::super::known(Section::Init, 0x8e));
    }

    #[test]
    fn init_1a_adds_signed_random_rates_below_each_argument() {
        // Rates R, G, B at 0x100 each; spreads 0x60, 0x50 and 0.
        let rates = [0x0100_0100, 0x0000_0100];
        let spread = [(0x50u32 << 16) | 0x60, 0];
        let s = set(vec![generator(
            vec![wop(0x19, 4, &rates), wop(0x1a, 4, &spread)],
            Vec::new(),
        )]);
        let mut seen = [false; 2];
        for seed in 0..64 {
            let sim = born(&s, seed);
            let regs = sim.particles[0].regs;
            let r = (regs[4] as u16 as i16 - 0x100) as i32;
            let g = ((regs[4] >> 16) as u16 as i16 - 0x100) as i32;
            let b = regs[5] as u16 as i16;
            assert!(r.abs() < 0x60 && g.abs() < 0x50, "{r} {g}");
            assert_eq!(b, 0x100, "a zero spread keeps the rate");
            assert_eq!(regs[5] >> 16, 0, "alpha rate untouched");
            seen[usize::from(r < 0)] = true;
        }
        assert_eq!(seen, [true; 2], "both signs occur");
    }

    #[test]
    fn curve_bindings_store_curve_mode_and_base() {
        let mut g = generator(
            vec![
                wop(0x95, 0, &[0, 1, 1]),
                wop(0x97, 3, &[0, 1, 0]),
                wop(0x39, 6, &[0, 0, 1]),
            ],
            Vec::new(),
        );
        g.create.position = [2., 3., 4.];
        let sim = born(&set(vec![g]), 1);
        let regs = sim.particles[0].regs;
        assert_eq!(regs[..3], [1, 1, 2f32.to_bits()]);
        assert_eq!(regs[3..6], [1, 0, 4f32.to_bits()]);
        // Not a distortion particle: 0x39 leaves its base alone.
        assert_eq!(regs[6..9], [0, 1, 0]);
        let mut ring = generator(vec![wop(0x39, 0, &[0, 1, 1])], Vec::new());
        ring.create.kind = KIND_RING;
        ring.create.flags = FLAG_DISTORTION;
        let before = wop(0x32, 0, &f(&[0., 0.25]));
        ring.ops[1].insert(0, before);
        assert_eq!(
            distortion_strength(&ring, &ring.ops[1][1]),
            Some(0.25),
            "a ring's strength from the init 0x32 before it"
        );
        assert_eq!(distortion_strength(&ring, &ring.ops[1][0]), Some(0.));
    }

    #[test]
    fn init_50_51_copy_a_velocity_component_into_z() {
        let init = vec![
            wop(0x02, 2, &f(&[1., 2., 3.])),
            wop(0x50, 8, &[0, 1, 0]),
            wop(0x51, 11, &[0, 1, 0]),
        ];
        let s = set(vec![generator(init, vec![wop(0x02, 2, &[])])]);
        let regs = born(&s, 1).particles[0].regs;
        // 0x50: z = x (1); then 0x51: z = y (2).
        assert_eq!(f32::from_bits(regs[4]), 2.);
        assert_eq!(regs[8..10], [1, 0]);
        assert_eq!(regs[11..13], [1, 0]);
        let s = set(vec![generator(
            vec![wop(0x02, 2, &f(&[1., 2., 3.])), wop(0x50, 8, &[0, 1, 0])],
            Vec::new(),
        )]);
        let regs = born(&s, 1).particles[0].regs;
        assert_eq!(f32::from_bits(regs[4]), 3., "no update 0x02: no copy");
    }

    #[test]
    fn point_lists_bake_inline_and_pick_a_point() {
        let mut list = vec![0u8; 16];
        list[0] = 3;
        for p in [[1f32, 0., 0.], [0., 2., 0.], [0., 0., 3.]] {
            for v in p.into_iter().chain([1.]) {
                list.extend(v.to_le_bytes());
            }
        }
        let mut args = vec![0, u32::from_le_bytes(*b"path"), 0];
        bake_point_list(0x4f, &mut args, Some(&list), false).unwrap();
        assert_eq!(args.len(), 12);
        assert_eq!(args[1], 3);
        // Sequential: particle n takes point (n + 1) mod 3.
        let mut g = generator(vec![wop(0x4f, 0, &args)], Vec::new());
        g.flags = 2; // three per batch
        let sim = born(&set(vec![g.clone()]), 1);
        let positions: Vec<Vec3> = sim.particles.iter().map(|p| p.position).collect();
        assert_eq!(
            positions,
            [Vec3::new(0., 2., 0.), Vec3::new(0., 0., 3.), Vec3::X]
        );
        // Random: always one of the points.
        g.ops[1][0].code = 0x4e;
        for seed in 0..8 {
            for p in born(&set(vec![g.clone()]), seed).particles {
                assert!([Vec3::X, Vec3::Y * 2., Vec3::Z * 3.].contains(&p.position));
            }
        }
        // Single file: the point is not used.
        g.flags = super::super::GEN_SINGLE_FILE;
        let sim = born(&set(vec![g]), 1);
        assert_eq!(sim.particles[0].position, Vec3::ZERO);
        // Refusals: too many points, no list, an attached list.
        list[0] = 5;
        let mut args = vec![0, 1, 0];
        assert!(bake_point_list(0x4e, &mut args, Some(&list), false).is_err());
        assert!(bake_point_list(0x4e, &mut vec![0, 1, 0], None, false).is_err());
        assert!(bake_point_list(0x4e, &mut vec![0, 1, 1], Some(&list), false).is_err());
        let mut args = vec![0, 1, 0];
        bake_point_list(0x4e, &mut args, None, true).unwrap();
        assert_eq!(args, [0, 0, 0]);
    }

    #[test]
    fn parent_reads_copy_or_add_the_parents_fields() {
        let q = Parent {
            rotation: Some(Vec3::new(0.1, 0.2, 0.3)),
            scale: Some(Vec3::splat(2.)),
            uv: Some([0.25, 0.5]),
            sort: Some(7.),
            colour: None,
            life: Some((5., 9.)),
            regs: None,
            light: None,
        };
        let g = generator(Vec::new(), Vec::new());
        let s = set(vec![g.clone()]);
        let mut sim = born(&s, 1);
        let mut rng = Rng(3);
        let cx = InitContext {
            set: &s,
            generator: &g,
            parent: Some(&q),
            counter: 0,
            handoff: None,
            frame: Mat4::IDENTITY,
            frame_scale: Vec3::ONE,
        };
        let p = &mut sim.particles[0];
        p.rotation = Vec3::splat(1.);
        for code in [0x49, 0x7a, 0x4a, 0x79, 0x9d, 0x98] {
            init(&wop(code, 0, &[]), p, &mut rng, &cx);
        }
        assert_eq!(p.scale, Vec3::splat(4.), "copied, then added");
        assert_eq!(p.uv, [0.25, 0.5]);
        assert_eq!(p.rotation, Vec3::new(1.1, 1.2, 1.3));
        assert_eq!(p.sort, 7.);
        assert_eq!((p.life, p.total), (5., 9.));
        // Without a parent nothing changes.
        let before = p.scale;
        let cx = InitContext { parent: None, ..cx };
        init(&wop(0x49, 0, &[]), p, &mut rng, &cx);
        assert_eq!(p.scale, before);
    }

    #[test]
    fn init_46_47_48_take_the_parents_velocity_rotation_and_colour() {
        // The parent generator integrates its velocity from register 8.
        let parent_g = generator(Vec::new(), vec![wop(0x02, 8, &[])]);
        let g = generator(Vec::new(), Vec::new());
        let s = set(vec![g.clone(), parent_g]);
        let mut regs = [0u32; REGISTERS];
        set_vec(&mut regs, 8, Vec3::new(1., -2., 3.));
        let q = Parent {
            rotation: Some(Vec3::new(0.1, 0.2, 0.3)),
            colour: Some([10, 20, 30, 40]),
            regs: Some((regs, 1)),
            ..Parent::default()
        };
        let mut sim = born(&s, 1);
        let mut rng = Rng(3);
        let cx = InitContext {
            set: &s,
            generator: &g,
            parent: Some(&q),
            counter: 0,
            handoff: None,
            frame: Mat4::IDENTITY,
            frame_scale: Vec3::ONE,
        };
        let p = &mut sim.particles[0];
        p.rotation = Vec3::splat(1.);
        init(&wop(0x46, 4, &f(&[0.5])), p, &mut rng, &cx);
        init(&wop(0x47, 0, &[]), p, &mut rng, &cx);
        init(&wop(0x48, 0, &[]), p, &mut rng, &cx);
        assert_eq!(get_vec(&p.regs, 4), Vec3::new(0.5, -1., 1.5));
        assert_eq!(f32::from_bits(p.regs[7]), 1.);
        assert_eq!(p.rotation, Vec3::new(0.1, 0.2, 0.3), "replaced, not added");
        assert_eq!(p.colour, [10, 20, 30, 40]);
        // A parent generator without update 0x02 leaves the registers.
        let s = set(vec![g.clone(), generator(Vec::new(), Vec::new())]);
        let cx = InitContext { set: &s, ..cx };
        let p = &mut sim.particles[0];
        p.regs = [0; REGISTERS];
        init(&wop(0x46, 4, &f(&[0.5])), p, &mut rng, &cx);
        assert_eq!(p.regs, [0; REGISTERS]);
    }

    #[test]
    fn child_and_burst_particles_inherit_from_their_parent() {
        // Root (scale 3, uv 0.5) carries child 1 (0x44) and bursts 2 (0x3C).
        let mut root = generator(
            vec![
                wop(0x0f, 0, &f(&[3., 3., 3.])),
                wop(0x44, 0, &[0, 2]),
                wop(0x3c, 0, &[0, 3]),
            ],
            vec![wop(0x25, 0, &[])],
        );
        root.ops[1].insert(1, wop(0x2e, 0, &[0, 0, 0]));
        let inherit = |life: i16| {
            let mut g = generator(vec![wop(0x49, 0, &[]), wop(0x4a, 0, &[])], Vec::new());
            g.create.life = life;
            g.interval = [0, 0];
            g
        };
        let s = set(vec![root, inherit(10), inherit(11)]);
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
        sim.advance_to(&s, &schedule, 3, &pose);
        for generator in [1, 2] {
            let p = sim
                .particles
                .iter()
                .find(|p| p.generator == generator)
                .unwrap_or_else(|| panic!("generator {generator} emitted"));
            assert_eq!(p.scale, Vec3::splat(3.), "generator {generator}");
        }
        assert!(sim.burst_parent.is_none(), "restored after the burst");
    }

    #[test]
    fn update_64_turns_with_the_travel_direction() {
        let g = generator(
            vec![wop(0x87, 0, &[])],
            vec![wop(0x64, 0, &f(&[0., 1., 0.]))],
        );
        let s = set(vec![g.clone()]);
        let mut sim = born(&s, 1);
        let p = &mut sim.particles[0];
        assert_eq!(p.regs[..6], [0; 6]);
        let op = &g.ops[2][0];
        // First step along +z: the absolute direction (atan2(z, x)).
        p.position = Vec3::new(0., 0., 1.);
        update(op, p);
        assert!((p.rotation.y - std::f32::consts::FRAC_PI_2).abs() < 1e-6);
        assert_eq!(get_vec(&p.regs, 0), p.position);
        assert_eq!(get_vec(&p.regs, 3), Vec3::Z);
        // Then along +x: a quarter turn the other way.
        p.position += Vec3::X;
        update(op, p);
        assert!((p.rotation.y + std::f32::consts::FRAC_PI_2).abs() < 1e-6);
        assert_eq!(p.rotation.x, 0., "a zero factor leaves x alone");
        // Factor 3 on a half turn wraps once.
        assert!(
            (wrap_client(1.5 * std::f32::consts::PI) + 0.5 * std::f32::consts::PI).abs() < 1e-5
        );
    }

    #[test]
    fn init_9b_places_a_handoff_particle_at_its_source() {
        let g = generator(Vec::new(), Vec::new());
        let s = set(vec![g.clone()]);
        let mut sim = born(&s, 1);
        let mut rng = Rng(1);
        let cx = InitContext {
            set: &s,
            generator: &g,
            parent: None,
            counter: 0,
            handoff: Some(Vec3::new(3., 4., 0.)),
            frame: Mat4::from_translation(Vec3::X),
            frame_scale: Vec3::splat(2.),
        };
        let p = &mut sim.particles[0];
        p.position = Vec3::ZERO;
        init(&wop(0x9b, 0, &[]), p, &mut rng, &cx);
        assert_eq!(p.position, Vec3::new(1., 2., 0.));
        let cx = InitContext {
            handoff: None,
            ..cx
        };
        init(&wop(0x9b, 0, &[]), p, &mut rng, &cx);
        assert_eq!(p.position, Vec3::new(1., 2., 0.), "no hand-off: no change");
    }

    #[test]
    fn init_7b_offsets_the_anchor_points() {
        let mut g = generator(
            vec![wop(0x7b, 0, &f(&[0., -0.5, 0., 1., 0., 0.]))],
            Vec::new(),
        );
        assert_eq!(anchor_offsets(&g), (Vec3::new(0., -0.5, 0.), Vec3::X));
        g.anchor = 0x0440_0001;
        let s = set(vec![g.clone()]);
        let sim = Simulation::new(1);
        let bones = [Mat4::IDENTITY];
        let pose = Pose {
            world: Mat4::from_rotation_y(std::f32::consts::FRAC_PI_2)
                * Mat4::from_scale(Vec3::splat(2.)),
            bones: &bones,
            size: 1.,
            light: None,
            ground: None,
        };
        let (frame, _, _) = sim.anchor(&s.generators[0], &pose);
        // The offset is turned by the heading, not scaled with the actor.
        let at = frame.transform_point3(Vec3::ZERO);
        assert!((at - Vec3::new(0., -0.5, 0.)).length() < 1e-5, "{at}");
        // Without the op the anchor is the point itself.
        g.ops[1].clear();
        let (frame, _, _) = sim.anchor(&g, &pose);
        assert!(frame.transform_point3(Vec3::ZERO).length() < 1e-5);
        // Every op of the module is admitted by validation.
        let mut all = generator(Vec::new(), vec![wop(0x64, 0, &f(&[0., 1., 0.]))]);
        for code in [0x57, 0x7e, 0x7f, 0x88, 0x8a, 0x92, 0x9c, 0x9e] {
            all.ops[1].push(wop(code, 0, &[0]));
        }
        assert!(set(vec![all]).validate(1).is_ok());
    }
}
