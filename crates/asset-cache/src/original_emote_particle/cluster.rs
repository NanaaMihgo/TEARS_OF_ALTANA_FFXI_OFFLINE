//! The closed-form quad cluster of a single-file generator (init 0x56).
//!
//! A sprite generator (create kind 0x0E/0x21) with generator flag bit 29
//! makes one particle per batch, and that particle draws a whole cluster
//! of `(flags & 0x1FF) + 1` quads whose places follow a closed form
//! instead of being simulated one by one. Init 0x56 sets the cluster up
//! from the generator's other commands (the first of each opcode):
//!
//! - radius: init 0x06 word 0, or init 0x07 word 0 with its words 2-4 as
//!   the ellipsoid axes (1, 1, 1 without 0x07);
//! - start velocity: init 0x02 words 0-2; radial speed: init 0x08 word 0;
//! - acceleration: update 0x03 words 0-2; radial acceleration: update
//!   0x2C word 0 minus 1 (0 without 0x2C).
//!
//! Each quad draws three uniform numbers r in [-1, 1) (z, y, x order) at
//! set-up: offset = r × radius × ellipsoid, direction = r normalised,
//! velocity = start velocity + direction × radial speed. At age t its
//! place is offset + t·velocity + t²/2·(acceleration + radial acceleration
//! × direction), through the generator frame, about the particle.
//!
//! The same handlers skip init 0x02 (zeroing its register), 0x06 and 0x08
//! and update 0x03 for the particle itself, so the cluster's centre stays
//! at the particle's place.
//!
//! ENGINE: the random numbers come from the engine's SplitMix64 seeded per
//! particle and generator, not the client's sequence. Clusters whose
//! generator also holds a point list (init 0x4E/0x4F) are drawn as one
//! quad (the point-list term is not modelled off the weather either).
use super::*;

/// The cluster's coefficients. Shared quad scale never scales this volume.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClusterParameters {
    pub radius: f32,
    pub ellipsoid: Vec3,
    pub velocity: Vec3,
    pub radial_speed: f32,
    pub acceleration: Vec3,
    pub radial_acceleration: f32,
}
impl Default for ClusterParameters {
    fn default() -> Self {
        Self {
            radius: 0.,
            ellipsoid: Vec3::ONE,
            velocity: Vec3::ZERO,
            radial_speed: 0.,
            acceleration: Vec3::ZERO,
            radial_acceleration: 0.,
        }
    }
}
impl ClusterParameters {
    pub fn subquad(self, random: Vec3) -> Subquad {
        let direction = random.normalize_or_zero();
        Subquad {
            offset: random * self.radius * self.ellipsoid,
            direction,
            velocity: self.velocity + direction * self.radial_speed,
        }
    }
    pub fn position(self, quad: Subquad, age: f32) -> Vec3 {
        quad.offset
            + age * quad.velocity
            + 0.5 * age * age * (self.acceleration + self.radial_acceleration * quad.direction)
    }
    pub(crate) fn finite(&self) -> bool {
        self.radius.is_finite()
            && self.ellipsoid.is_finite()
            && self.velocity.is_finite()
            && self.radial_speed.is_finite()
            && self.acceleration.is_finite()
            && self.radial_acceleration.is_finite()
    }
}

/// One quad of a cluster, fixed at set-up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Subquad {
    pub offset: Vec3,
    pub direction: Vec3,
    pub velocity: Vec3,
}

/// The coefficients init 0x56 reads from generator `g` (the first command
/// of each opcode, as the client's lookups return).
pub(crate) fn read(g: &Generator) -> ClusterParameters {
    let init = |code: u8| {
        g.ops[Section::Init as usize]
            .iter()
            .find(|o| o.code == code)
    };
    let update = |code: u8| {
        g.ops[Section::Update as usize]
            .iter()
            .find(|o| o.code == code)
    };
    let mut p = ClusterParameters::default();
    if let Some(op) = init(0x08) {
        p.radial_speed = op.f(0);
    }
    if let Some(op) = init(0x06) {
        p.radius = op.f(0);
    }
    if let Some(op) = init(0x07) {
        p.radius = op.f(0);
        p.ellipsoid = op.v3(2);
    }
    if let Some(op) = init(0x02) {
        p.velocity = op.v3(0);
    }
    if let Some(op) = update(0x03) {
        p.acceleration = op.v3(0);
    }
    if let Some(op) = update(0x2c) {
        p.radial_acceleration = op.f(0) - 1.;
    }
    p
}

/// The cluster a particle of generator `g` draws on every path but the
/// weather's (which keeps its own): single-file sprites with init 0x56 and
/// no point list.
pub(crate) fn general(g: &Generator) -> Option<ClusterParameters> {
    let init = &g.ops[Section::Init as usize];
    if !g.single_file()
        || !KIND_SPRITE.contains(&g.create.kind)
        || !init.iter().any(|o| o.code == 0x56)
        || init.iter().any(|o| matches!(o.code, 0x4e | 0x4f))
    {
        return None;
    }
    Some(read(g)).filter(ClusterParameters::finite)
}

/// The `count` quads of particle `id` of generator `generator`.
pub(crate) fn subquads(
    seed: u64,
    id: u32,
    generator: usize,
    count: u32,
    parameters: ClusterParameters,
) -> Vec<Subquad> {
    let mut random =
        Rng(seed ^ u64::from(id).wrapping_mul(0xd6e8_feb8_6659_fd93) ^ generator as u64);
    (0..count)
        .map(|_| {
            let z = (random.next() % 200_000) as f32 * 1e-5 - 1.;
            let y = (random.next() % 200_000) as f32 * 1e-5 - 1.;
            let x = (random.next() % 200_000) as f32 * 1e-5 - 1.;
            parameters.subquad(Vec3::new(x, y, z))
        })
        .collect()
}

/// ENGINE: the seed of the general paths' clusters (the weather seeds its
/// own per owner).
pub(crate) const SEED: u64 = 0x5eed_c105_7e00;

/// ENGINE: the most cluster quads one simulation draws in a frame; past
/// it, a cluster particle draws as one quad.
pub const MAX_CLUSTER_QUADS: usize = 16_384;

/// Expand `draw` of particle `p` into its cluster's quads (an empty list
/// when it has none). `frame` is the particle's generator frame.
pub(super) fn expand(
    set: &Particles,
    p: &Particle,
    frame: Mat4,
    draw: &Draw,
    budget: &mut usize,
) -> Vec<Draw> {
    let g = &set.generators[p.generator];
    let Some(parameters) = general(g) else {
        return Vec::new();
    };
    if draw.overlay.is_some() {
        return Vec::new();
    }
    let count = (g.flags & 0x1ff) + 1;
    if *budget < count as usize {
        return Vec::new();
    }
    *budget -= count as usize;
    let linear = Mat3::from_mat4(frame);
    let age = (p.total - p.life - 1.).max(0.);
    subquads(SEED, p.id, p.generator, count, parameters)
        .into_iter()
        .filter_map(|quad| {
            let offset = linear * parameters.position(quad, age);
            let mut out = *draw;
            out.matrix = Mat4::from_translation(offset) * draw.matrix;
            out.matrix.is_finite().then_some(out)
        })
        .collect()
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

    #[test]
    fn init56_reads_the_first_of_each_op_and_07_wins_the_radius() {
        let mut g = sample_particles().generators[0].clone();
        g.ops[1] = vec![
            op(0x06, &[2.]),
            op(0x07, &[3., 0., 1., 2., 0.5]),
            op(0x07, &[9., 0., 9., 9., 9.]),
            op(0x02, &[0., -1., 0.]),
            op(0x08, &[0.25]),
            op(0x56, &[]),
        ];
        g.ops[2] = vec![op(0x03, &[0., 0.1, 0.]), op(0x2c, &[0.9])];
        let p = read(&g);
        assert_eq!(p.radius, 3.);
        assert_eq!(p.ellipsoid, Vec3::new(1., 2., 0.5));
        assert_eq!(p.velocity, Vec3::new(0., -1., 0.));
        assert_eq!(p.radial_speed, 0.25);
        assert_eq!(p.acceleration, Vec3::new(0., 0.1, 0.));
        assert!((p.radial_acceleration + 0.1).abs() < 1e-6);
    }

    #[test]
    fn without_2c_the_radial_acceleration_is_zero_and_the_axes_one() {
        let mut g = sample_particles().generators[0].clone();
        g.ops[1] = vec![op(0x06, &[2.]), op(0x56, &[])];
        g.ops[2].clear();
        let p = read(&g);
        assert_eq!(p.radial_acceleration, 0.);
        assert_eq!(p.ellipsoid, Vec3::ONE);
        assert_eq!(p.radius, 2.);
    }

    #[test]
    fn closed_form_place_over_age() {
        let p = ClusterParameters {
            radius: 2.,
            ellipsoid: Vec3::new(1., 0.5, 1.),
            velocity: Vec3::new(0., 1., 0.),
            radial_speed: 3.,
            acceleration: Vec3::new(0., 0.5, 0.),
            radial_acceleration: -0.5,
        };
        let q = p.subquad(Vec3::new(0.6, 0., 0.8));
        assert_eq!(q.offset, Vec3::new(1.2, 0., 1.6));
        assert!((q.direction - Vec3::new(0.6, 0., 0.8)).length() < 1e-6);
        assert!((q.velocity - Vec3::new(1.8, 1., 2.4)).length() < 1e-6);
        let at = p.position(q, 2.);
        // offset + 2 v + 2 (a + r d)
        let expected = q.offset + 2. * q.velocity + 2. * (p.acceleration - 0.5 * q.direction);
        assert!((at - expected).length() < 1e-5);
    }

    #[test]
    fn only_single_file_sprites_with_56_and_no_point_list_cluster() {
        let mut g = sample_particles().generators[0].clone();
        g.ops[1] = vec![op(0x06, &[2.]), op(0x56, &[])];
        assert!(general(&g).is_none(), "not single-file");
        g.flags |= GEN_SINGLE_FILE;
        assert!(general(&g).is_some());
        g.create.kind = 0x0b;
        assert!(general(&g).is_none(), "a mesh draws one");
        g.create.kind = 0x0e;
        g.ops[1].push(op(0x4f, &[]));
        assert!(
            general(&g).is_none(),
            "point-list clusters are not modelled"
        );
        g.ops[1].pop();
        g.ops[1].retain(|o| o.code != 0x56);
        assert!(general(&g).is_none(), "no init 0x56");
    }

    #[test]
    fn subquads_are_deterministic_and_inside_the_cube() {
        let p = ClusterParameters {
            radius: 1.,
            ..Default::default()
        };
        let a = subquads(SEED, 7, 2, 50, p);
        assert_eq!(a, subquads(SEED, 7, 2, 50, p));
        assert_ne!(a, subquads(SEED, 8, 2, 50, p));
        assert_eq!(a.len(), 50);
        assert!(a
            .iter()
            .all(|q| q.offset.abs().max_element() <= 1. && q.velocity == Vec3::ZERO));
    }
}
