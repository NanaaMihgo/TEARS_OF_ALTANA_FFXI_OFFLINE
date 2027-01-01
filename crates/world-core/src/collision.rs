//! Engine-independent triangle collision with an X/Z spatial grid.
//! Authored from scratch. The player's own body follows the original
//! client's movement rules (see [`Rules`]); other bodies keep authored rules.
use glam::{Vec2, Vec3};
use std::collections::HashMap;

const CELL: f32 = 8.0;
const MIN_UP: f32 = 0.65;
/// Original client step-up: the walking ground probe starts 0.5 above the
/// feet, so anything up to 0.5 is stepped onto (engine-authored 0.6 before).
const STEP_HEIGHT: f32 = 0.5;
const MAX_RISER_WIDTH: f32 = 0.3;
/// A step edge's normal is within about 0.6 degrees of horizontal.
const STEP_EDGE_LEAN: f32 = 0.01;
/// A face whose normal rises less than this is a wall or a riser, not a
/// steep floor ([`CollisionWorld::steep_floor`]).
const STEEP_FLOOR_LEAN: f32 = 0.05;
/// ENGINE: a falling body that hangs on faces it cannot stand on settles on
/// walkable ground at most this far away ([`Player::settle`]).
const SETTLE_REACH: f32 = 4.;
/// ENGINE: and at most this far below it.
const SETTLE_DROP: f32 = 16.;
/// Original client: after each frame's moves the player's feet must have a
/// face (of any slope, either side) on the vertical line from
/// [`GROUND_ABOVE`] above them to this far below, or the whole frame is
/// undone and the fall speed cleared ([`CollisionWorld::ground_below`]).
const GROUND_REACH: f32 = 40.;
/// ENGINE: how long, in 1/60 s ticks, a fall the player's body takes off
/// into may take to land ([`Player::tick_facing`]): a free fall of the
/// full [`GROUND_REACH`] lasts under a second, a slide down a long steep
/// face longer; well inside the bounded recovery's [`crate::falling::MAX_TICKS`].
/// A fall that stops moving at full speed for a sixth of a second before
/// then hangs, and fails at once.
const LANDING_TICKS: usize = 400;
/// Original client: where that line starts above the feet.
const GROUND_ABOVE: f32 = 0.5;
/// ENGINE: the step the player's body takes, a little over the original's
/// half metre: the stairs of Northern San d'Oria's harbour rise 0.51 m at
/// their foot, and nobody got onto them.
const PLAYER_STEP: f32 = 0.55;
/// ENGINE: the widest gap between two planks the player's body, 0.6 m wide,
/// is carried over ([`CollisionWorld::planks`]).
const PLANK_GAP: f32 = 0.6;
/// ENGINE: a stair tread slopes by at most about 37 degrees
/// ([`CollisionWorld::step_contact`]).
const STEP_TREAD: f32 = 0.8;
/// Movement rules for one controlled body. The player's own body follows the
/// original client ([`Rules::ORIGINAL`]); NPC bodies, navigation and the
/// placement probes that choose authored actor homes keep the engine's
/// authored rules ([`Rules::AUTHORED`]) so that their routes, saved poses and
/// verified packages stay exactly as they were.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rules {
    /// Running speed in units (yalms) per second.
    pub speed: f32,
    /// Downward acceleration in units/s².
    pub gravity: f32,
    /// Fall speed cap in units/s.
    pub terminal: f32,
    /// A grounded body stays glued to support that drops by up to this much;
    /// anything deeper is a fall.
    pub glue: f32,
    /// Three-step stick factor (stop / walk / run) instead of normalising.
    pub analog: bool,
    /// ENGINE: the player's footing. Walking into a slope too steep to
    /// stand on, or off an edge with nothing below it, is not a takeoff,
    /// and a fall that hangs on faces it cannot stand on settles on the
    /// walkable ground beside it ([`Player::settle`]). Off for the
    /// authored rules, whose probes and verified poses stay as they were.
    pub footing: bool,
    /// Original client: a wall holds the player only from its front
    /// ([`leaves`]). Pets and alter egos, which steer by themselves, are
    /// held on both sides ([`Rules::FOLLOWER`]).
    pub one_sided: bool,
}
impl Rules {
    /// Original client: an actor's default speed is 5.0 u/s; fall speed
    /// grows by 0.0408333 units per 1/60 s tick each tick (≈147 u/s²) and is
    /// capped at 1 unit per tick (60 u/s); the walking ground probe reaches
    /// 0.4 below the feet; analog input has three steps.
    pub const ORIGINAL: Self = Self {
        speed: RUN_SPEED,
        gravity: 0.040_833_3 * 60. * 60.,
        terminal: 60.,
        glue: 0.4,
        analog: true,
        footing: true,
        one_sided: true,
    };
    /// A pet's own body: the player's rules, held by a wall on both sides.
    pub const FOLLOWER: Self = Self {
        one_sided: false,
        ..Self::ORIGINAL
    };
    /// Engine-authored rules used before the original's were read.
    pub const AUTHORED: Self = Self {
        speed: 4.,
        gravity: crate::falling::GRAVITY,
        terminal: 32.,
        glue: 1.,
        analog: false,
        footing: false,
        one_sided: false,
    };
}
/// Original client default running speed (units/s).
pub const RUN_SPEED: f32 = 5.;
/// Original client walk speed factor: walking is a third of current speed.
pub const WALK_FACTOR: f32 = 1. / 3.;
/// Original client stick factor from an input vector of length `m`:
/// m ≤ 0.05 stops, m ≤ 0.9 walks (1/3), anything longer runs.
pub fn stick_factor(m: f32) -> f32 {
    if m <= 0.05 {
        0.
    } else if m <= 0.9 {
        WALK_FACTOR
    } else {
        1.
    }
}
/// A stick length that the original's factor reads as walking; hosts pass
/// a direction scaled to this when the walk toggle is on.
pub const WALK_INPUT: f32 = 0.5;

/// Bound for authority-derived status speed, never an input-packet statistic.
/// Horizontal sweeps still use <=0.1m substeps and gravity uses real frame time.
pub const MAX_STATUS_STRIDE: f32 = 2.;
/// ENGINE-AUTHORED: the share of the running speed a body facing a target
/// keeps while it steps away from it (a back step, [`StepSide::Back`]).
/// The install's data and LandSandBoat do not give the original client's
/// figure.
pub const BACK_STEP_STRIDE: f32 = 0.5;
/// Original client: the ground speed of a side step ([`StepSide::Left`],
/// [`StepSide::Right`]) of a body facing a target, in units a second. The
/// client sets a sideways step to a fixed 0.0625 units each 1/60 s tick,
/// whatever the body's own speed (three quarters of the default run).
/// ENGINE: a side step is never faster than the step it replaces, so a
/// slowed or walking body is not sped up by stepping sideways.
pub const SIDE_STEP_SPEED: f32 = 0.0625 * 60.;

/// Which way a body that keeps facing a target steps (the original
/// client's four quarters: forward, right, back, left; each spans 90
/// degrees about its axis, so a diagonal forward step is forward).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StepSide {
    Forward,
    Right,
    Back,
    Left,
}

/// The quarter of a step `step` (any length) taken by a body facing along
/// `facing` (horizontal; both are read on X/Z). Original client: the step is
/// compared with the facing turned 45 degrees each way, so the forward
/// quarter keeps both diagonals ahead of the body, and the diagonals behind
/// it are side steps. `None` for a step too short to have a side, or a
/// facing of no length.
pub fn step_side(step: Vec3, facing: Vec3) -> Option<StepSide> {
    let step = Vec2::new(step.x, step.z);
    let facing = Vec2::new(facing.x, facing.z).normalize_or_zero();
    if !step.is_finite() || step.length_squared() < 1e-12 || facing == Vec2::ZERO {
        return None;
    }
    // The body's right: the facing turned a quarter clockwise seen from
    // above (`right` of a camera yaw, as `Player::tick_facing` builds it).
    let right = Vec2::new(-facing.y, facing.x);
    let along = step.dot(facing);
    let across = step.dot(right);
    Some(if along >= across.abs() {
        StepSide::Forward
    } else if -along > across.abs() {
        StepSide::Back
    } else if across > 0. {
        StepSide::Right
    } else {
        StepSide::Left
    })
}
/// Areas whose collision uses riser landing rule 2 (checkpoint 28D2), which
/// is fixed per area when it is admitted. Nashmau's stair treads rise 0.02 m
/// over their 0.67 m depth, so the floor 0.05 m beside a riser edge sits
/// 0.0015 m off the edge and rule 1's 1 mm level test never finds it.
/// Every other area keeps rule 1 so that its recorded walks, saved poses
/// and verified packages stay exactly as they were: rule 2 would reclassify
/// risers in every bundled zone. (Caedarva Mire's one-way terraces are a
/// different limit: 0.75 m faces steeper than a walkable slope and taller
/// than `STEP_HEIGHT`, which neither rule makes steps.)
///
/// The Mamool Ja Training Grounds take rule 2 too: each of its doorways
/// has a sill, a groove about 0.15 m wide whose far face rises 0.3 m to
/// the threshold, and that face's lower edge sits about 0.014 m under the
/// sloping floor before it, so rule 1 never finds its landing and every
/// doorway stops a walker (the floor walked from LandSandBoat's Imperial
/// Agent Rescue start ends at its first doorway). Rule 2 keeps every
/// rule-1 step.
///
/// Periqia takes rule 2 as well: its doorways' thresholds (one prefab,
/// repeated through the area) rise over a riser 0.34 m tall and 0.19 m
/// deep whose lower edge meets a floor tilted about 4 degrees, so rule 1
/// finds no level landing and every such doorway stops a walker (the walk
/// from LandSandBoat's Seagull Grounded start covered 3,680 cells and none
/// of its 18 monsters; under rule 2 it covers some 45,000 and all of them).
///
/// So does Leujaoam Sanctum: its terraces and the feet of its trench walls
/// are stepped in risers up to 0.5 m whose landings are sloped faces, not
/// level ones, so under rule 1 hardly a riser is a step (776 in the area,
/// 26,641 under rule 2) and the character's reach from LandSandBoat's
/// Leujaoam Cleansing start (`navigation::Reach::by_player`) was a small
/// part of the area's floor (some 43,000 cells of 1 m against some
/// 152,000 under rule 2, which reaches every one of its worms).
///
/// And Monarch Linn: a ridge of ledges 0.15 to 0.25 m high between sloping
/// rock faces crosses its entrance tunnel, and rings its arena. Under rule 1
/// the walk from a battlefield's start stopped after some 6 m.
pub const SLOPED_LANDING_SCENES: &[u64] = &[
    crate::landscapes::MONARCH_LINN_SCENE,
    crate::landscapes::NASHMAU_SCENE,
    crate::landscapes::MAMOOL_JA_TRAINING_GROUNDS_SCENE,
    crate::landscapes::PERIQIA_SCENE,
    crate::landscapes::LEUJAOAM_SANCTUM_SCENE,
];

/// Authored, scene-specific allowance for the six raised southeastern gizmo
/// platforms and the short connecting stair in Outer Horutoto. It does not
/// change the half-meter step limit or classify the rest of the area with the
/// more permissive rule. Coordinates are a bounded engine policy, not a
/// claim about the original client's collision flags.
fn outer_horutoto_mission_riser(vertices: &[Vec3; 3]) -> bool {
    let center = (vertices[0] + vertices[1] + vertices[2]) / 3.;
    let low = vertices.iter().map(|p| p.y).fold(f32::INFINITY, f32::min);
    let high = vertices
        .iter()
        .map(|p| p.y)
        .fold(f32::NEG_INFINITY, f32::max);
    const PLATFORMS: [(f32, f32); 6] = [
        (540.745, -619.256),
        (499.992, -574.995),
        (459.091, -619.114),
        (459.207, -700.849),
        (499.982, -745.018),
        (540.757, -700.748),
    ];
    (low >= -1.
        && high <= 3.
        && PLATFORMS
            .iter()
            .any(|&(x, z)| center.xz().distance_squared(glam::Vec2::new(x, z)) <= 49.))
        || (center.x >= 559.
            && center.x <= 562.
            && center.z >= -662.
            && center.z <= -658.
            && low >= 15.
            && high <= 17.)
}

#[derive(Clone, Copy)]
struct Triangle {
    vertices: [Vec3; 3],
    normal: Vec3,
    walkable: bool,
    step_riser: bool,
}

/// Original client: a face steeper than about 45 degrees is a wall...
const WALL_UP: f32 = 0.708;
/// ...that holds only from its front. Whether a body sphere of `radius` going
/// from `from` to `to` is let through such a face: it is behind it, or has
/// just come through from behind and is on its way out. The install's
/// collision counts on it: the ring of unseen walls round a rock in Davoi's
/// river keeps swimmers off the rock, not whoever drops onto it.
fn leaves(t: &Triangle, from: Vec3, to: Vec3, radius: f32) -> bool {
    if t.normal.y.abs() > WALL_UP {
        return false;
    }
    let side = |p: Vec3| (p - t.vertices[0]).dot(t.normal);
    let was = side(from);
    was < 0.
        || side(to) >= was - 1e-5
            && closest_point(from, t.vertices).distance_squared(from) < radius * radius - 1e-5
}

pub struct CollisionWorld {
    triangles: Vec<Triangle>,
    cells: Grid<Vec<usize>>,
    /// Each cell's triangles again over its [`SUB`]×[`SUB`] sub-cells
    /// ([`Fine`]), for the floor and standing queries, which look at a
    /// point or a body's width.
    fine: Grid<Fine>,
    /// Each cell's faces that have a height at some point (not the upright
    /// ones), over its [`COLUMNS`]×[`COLUMNS`] columns, for the queries
    /// that ask what lies above or below one point ([`Self::column`]).
    columns: Grid<Columns>,
    large: Vec<usize>,
    /// The oversized faces again, as in a column.
    large_flat: Vec<Flat>,
    sloped_landings: bool,
    /// The last falls asked about and whether they land
    /// ([`Player::fall_lands`]).
    falls: std::sync::Mutex<std::collections::VecDeque<(Fall, bool)>>,
}

/// Whether a step off an edge asks if its fall lands.
#[derive(Clone, Copy, PartialEq)]
enum Landing {
    Ask,
    Skip,
    Until(std::time::Instant),
}

/// A fall as [`Player::fall_lands`] is asked about it.
#[derive(PartialEq)]
struct Fall {
    position: Vec3,
    motion: crate::falling::Motion,
    input: Vec2,
    view_and_stride: (f32, f32),
    rules: Rules,
    face: Option<Vec3>,
    obstacles: Vec<BodyObstacle>,
}

/// A map over the grid's cells. Walking looks cells up many thousand times
/// a frame, so their two small numbers are mixed instead of hashed against
/// chosen keys.
type Grid<T> = HashMap<(i32, i32), T, std::hash::BuildHasherDefault<CellHasher>>;
#[derive(Default)]
struct CellHasher(u64);
impl std::hash::Hasher for CellHasher {
    fn finish(&self) -> u64 {
        self.0 ^ (self.0 >> 32)
    }
    fn write(&mut self, bytes: &[u8]) {
        for b in bytes {
            self.write_i32(i32::from(*b));
        }
    }
    fn write_i32(&mut self, i: i32) {
        self.0 = (self.0.rotate_left(29) ^ u64::from(i as u32)).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    }
}

/// The clearance of a body known to fit wherever it steps
/// ([`CollisionWorld::open_floor`]).
pub(crate) const OPEN: f32 = f32::INFINITY;

/// Columns across a cell of the grid, each [`CELL`] / `COLUMNS` metres.
const COLUMNS: i32 = 8;

/// One cell's faces over its columns: column `s` (`x * COLUMNS + z` within
/// the cell) holds `items[starts[s]..starts[s + 1]]`, in the cell's order:
/// every face of the cell for which [`projected_height`] can give a height
/// somewhere in the column.
struct Columns {
    starts: [u32; (COLUMNS * COLUMNS + 1) as usize],
    items: Vec<Flat>,
}

/// A face in a column: its bounds seen from above, and heights that every
/// [`projected_height`] of it lies between, so that most faces are passed
/// over without reading them.
#[derive(Clone, Copy)]
struct Flat {
    min: Vec2,
    max: Vec2,
    low: f32,
    high: f32,
    face: u32,
}

impl Flat {
    fn new(t: &Triangle, face: usize) -> Self {
        let [a, b, c] = t.vertices;
        let (min, max) = (a.min(b).min(c), a.max(b).max(c));
        // Far past `projected_height`'s tolerance and rounding.
        let slack = 0.01 + 1e-3 * (max.y - min.y);
        Self {
            min: min.xz(),
            max: max.xz(),
            low: min.y - slack,
            high: max.y + slack,
            face: face as u32,
        }
    }
    /// `projected_height`'s own first test.
    fn holds(&self, xz: Vec2) -> bool {
        !(xz.x < self.min.x || xz.x > self.max.x || xz.y < self.min.y || xz.y > self.max.y)
    }
}

impl Columns {
    fn new(triangles: &[Triangle], (cx, cz): (i32, i32), list: &[usize]) -> Self {
        const WIDTH: f32 = CELL / COLUMNS as f32;
        let mut found: Vec<(u32, Flat)> = Vec::new();
        for &i in list {
            let flat = Flat::new(&triangles[i], i);
            let [a, b, c] = triangles[i].vertices.map(|v| v.xz());
            // `projected_height`'s own test: an upright face has no height.
            let area = (b - a).perp_dot(c - a);
            if area.abs() < 1e-8 {
                continue;
            }
            let (min, max) = (a.min(b).min(c), a.max(b).max(c));
            let of = |v: f32, cell: i32| column(v) - cell * COLUMNS;
            let (x0, x1) = (of(min.x, cx).max(0), of(max.x, cx).min(COLUMNS - 1));
            let (z0, z1) = (of(min.y, cz).max(0), of(max.y, cz).min(COLUMNS - 1));
            // A column wholly outside one side of the face is left out. The
            // slack is far past `projected_height`'s tolerance (a hundred
            // thousandth of the face) and rounding.
            let slack = 0.02 + 1e-3 * (max - min).max_element();
            let sides = [(a, b), (b, c), (c, a)].map(|(p, q)| {
                let out = (p - q).perp() * area.signum();
                (p, out, out.length() * slack)
            });
            for x in x0..=x1 {
                for z in z0..=z1 {
                    let corner = Vec2::new(
                        (cx * COLUMNS + x) as f32 * WIDTH,
                        (cz * COLUMNS + z) as f32 * WIDTH,
                    );
                    let outside = sides.iter().any(|&(p, out, slack)| {
                        // The column's corner deepest inside this side.
                        let near = corner
                            + Vec2::new(
                                if out.x < 0. { WIDTH } else { 0. },
                                if out.y < 0. { WIDTH } else { 0. },
                            );
                        (near - p).dot(out) > slack
                    });
                    if !outside {
                        found.push(((x * COLUMNS + z) as u32, flat));
                    }
                }
            }
        }
        // By column; the cell's order within each (a stable sort).
        found.sort_by_key(|f| f.0);
        let mut starts = [0; (COLUMNS * COLUMNS + 1) as usize];
        for (s, _) in &found {
            starts[*s as usize + 1] += 1;
        }
        for s in 1..starts.len() {
            starts[s] += starts[s - 1];
        }
        Self {
            starts,
            items: found.into_iter().map(|f| f.1).collect(),
        }
    }
}

/// The column (counted over the whole world) holding `value`.
fn column(value: f32) -> i32 {
    (value / (CELL / COLUMNS as f32)).floor() as i32
}

/// Sub-cells across a cell of the grid, each [`CELL`] / `SUB` metres.
const SUB: i32 = 4;

/// One cell's triangles split over its sub-cells: sub-cell `s` (`x * SUB +
/// z` within the cell) holds `items[starts[s]..starts[s + 1]]`, each the
/// cell's triangles whose bounds meet the sub-cell, in the cell's order.
/// A query looking at sub-cells alone sees every triangle the cell's list
/// gives it that can touch what it looks at, and no other.
struct Fine {
    starts: [u32; (SUB * SUB + 1) as usize],
    items: Vec<u32>,
}

impl Fine {
    fn sub(&self, x: i32, z: i32) -> &[u32] {
        let s = (x * SUB + z) as usize;
        &self.items[self.starts[s] as usize..self.starts[s + 1] as usize]
    }
}

#[derive(Clone, Copy, Debug)]
pub struct GroundHit {
    pub height: f32,
    pub normal: Vec3,
}

fn projected_height(t: &Triangle, xz: Vec2) -> Option<f32> {
    let [a, b, c] = t.vertices.map(|v| v.xz());
    // Barycentric tolerance must not extend a floor beyond its bounds: ground
    // queries visit one grid cell, while body queries visit neighboring cells.
    // Otherwise the same point can be unsupported yet covered at a cell edge.
    let min = a.min(b).min(c);
    let max = a.max(b).max(c);
    if xz.x < min.x || xz.x > max.x || xz.y < min.y || xz.y > max.y {
        return None;
    }
    let denominator = (b - a).perp_dot(c - a);
    if denominator.abs() < 1e-8 {
        return None;
    }
    let u = (xz - a).perp_dot(c - a) / denominator;
    let v = (b - a).perp_dot(xz - a) / denominator;
    if u < -1e-5 || v < -1e-5 || u + v > 1.0 + 1e-5 {
        return None;
    }
    Some(
        t.vertices[0].y
            + u * (t.vertices[1].y - t.vertices[0].y)
            + v * (t.vertices[2].y - t.vertices[0].y),
    )
}

// Solve the first entry into a sphere/cylinder cross-section over t in [0,1].
fn quadratic_entry(offset: Vec3, velocity: Vec3, radius: f32) -> Option<f32> {
    let a = velocity.as_dvec3().length_squared();
    if a <= 1e-20 {
        return None;
    }
    let b = offset.as_dvec3().dot(velocity.as_dvec3());
    let c = offset.as_dvec3().length_squared() - f64::from(radius).powi(2);
    let discriminant = b * b - a * c;
    if discriminant < 0. {
        return None;
    }
    let t = (-b - discriminant.sqrt()) / a;
    (0. ..=1.).contains(&t).then_some(t as f32)
}
fn sphere_triangle_hit(
    start: Vec3,
    velocity: Vec3,
    radius: f32,
    triangle: &Triangle,
) -> Option<f32> {
    if closest_point(start, triangle.vertices).distance_squared(start) <= radius * radius {
        return Some(0.);
    }
    let [a, b, c] = triangle.vertices;
    let mut nearest: Option<f32> = None;
    let mut accept = |t: f32| {
        nearest = Some(nearest.map_or(t, |previous| previous.min(t)));
    };
    let distance = (start - a).dot(triangle.normal);
    let speed = velocity.dot(triangle.normal);
    if speed.abs() > 1e-10 {
        for side in [-radius, radius] {
            let t = (side - distance) / speed;
            if (0. ..=1.).contains(&t) {
                let center = start + velocity * t;
                let contact = center - triangle.normal * side;
                if closest_point(contact, triangle.vertices).distance_squared(contact) < 1e-6 {
                    accept(t);
                }
            }
        }
    }
    for (a, b) in [(a, b), (b, c), (c, a)] {
        let axis = b - a;
        let length = axis.length_squared();
        let offset = start - a;
        let perpendicular_offset = offset - axis * (offset.dot(axis) / length);
        let perpendicular_velocity = velocity - axis * (velocity.dot(axis) / length);
        if let Some(t) = quadratic_entry(perpendicular_offset, perpendicular_velocity, radius) {
            let along = (offset + velocity * t).dot(axis) / length;
            if (0. ..=1.).contains(&along) {
                accept(t);
            }
        }
        if let Some(t) = quadratic_entry(offset, velocity, radius) {
            accept(t);
        }
    }
    nearest
}

/// The probed floor's plane extended back to a riser edge vertex `p`.
fn landing_height(g: GroundHit, sample: Vec2, p: &Vec3) -> f32 {
    let d = p.xz() - sample;
    g.height - (g.normal.x * d.x + g.normal.z * d.y) / g.normal.y
}

fn cell(value: f32) -> i32 {
    (value / CELL).floor() as i32
}

/// The sub-cell (a [`Fine`] grid's, counted over the whole world) holding
/// `value`. `CELL` and its sub-cells are powers of two, so each value's
/// sub-cell lies within its cell: `sub(v).div_euclid(SUB) == cell(v)`.
fn sub(value: f32) -> i32 {
    (value / (CELL / SUB as f32)).floor() as i32
}

impl CollisionWorld {
    /// Riser landing rule 1 (level landings), which every area admitted
    /// before checkpoint 28D2 keeps.
    pub fn new(triangles: impl IntoIterator<Item = [[f32; 3]; 3]>) -> Self {
        Self::build(triangles, false, false)
    }
    /// Riser landing rule 2 (sloped landings): a riser edge also lands on a
    /// floor whose plane, extended back from the probe to the edge, meets the
    /// edge within the same 1 mm. Every rule-1 step stays a step.
    pub fn new_sloped_landings(triangles: impl IntoIterator<Item = [[f32; 3]; 3]>) -> Self {
        Self::build(triangles, true, false)
    }
    /// The production rule for an area: rule 2 only for the scenes in
    /// [`SLOPED_LANDING_SCENES`], rule 1 (this world, unchanged) otherwise.
    pub fn for_scene(self, scene: u64) -> Self {
        if !self.sloped_landings && scene == crate::landscapes::OUTER_HORUTOTO_RUINS_SCENE {
            return Self::build(
                self.triangles
                    .iter()
                    .map(|t| t.vertices.map(|v| v.to_array())),
                false,
                true,
            );
        }
        if self.sloped_landings || !SLOPED_LANDING_SCENES.contains(&scene) {
            return self;
        }
        Self::new_sloped_landings(
            self.triangles
                .iter()
                .map(|t| t.vertices.map(|v| v.to_array())),
        )
    }
    pub fn sloped_landings(&self) -> bool {
        self.sloped_landings
    }
    /// A fingerprint of what the queries read: every triangle's corners
    /// and its walkable and riser marks (so the scene's landing rule is
    /// in it), in order. Two worlds alike in it answer alike; a cache of
    /// results over a world keys on it. Not a proof of the data's source.
    pub fn fingerprint(&self) -> u64 {
        let mut h: u64 = 0xcbf29ce484222325;
        let mut eat = |bytes: &[u8]| {
            for b in bytes {
                h = (h ^ u64::from(*b)).wrapping_mul(0x100000001b3);
            }
        };
        eat(&(self.triangles.len() as u64).to_le_bytes());
        eat(&[u8::from(self.sloped_landings)]);
        for t in &self.triangles {
            for v in t.vertices {
                for c in v.to_array() {
                    eat(&c.to_bits().to_le_bytes());
                }
            }
            eat(&[u8::from(t.walkable), u8::from(t.step_riser)]);
        }
        h
    }
    /// This world with `extra` triangles added (re747: a zone's closed floor
    /// slabs), rebuilt under the production rule for `scene` so every riser
    /// and landing is classified against the joined floors.
    pub fn with_triangles(
        &self,
        extra: impl IntoIterator<Item = [[f32; 3]; 3]>,
        scene: u64,
    ) -> Self {
        Self::build(
            self.triangles
                .iter()
                .map(|t| t.vertices.map(|v| v.to_array()))
                .chain(extra),
            self.sloped_landings,
            false,
        )
        .for_scene(scene)
    }
    /// Indices of the faces classified as step risers (diagnostics).
    pub fn step_risers(&self) -> Vec<usize> {
        (0..self.triangles.len())
            .filter(|&i| self.triangles[i].step_riser)
            .collect()
    }
    fn build(
        triangles: impl IntoIterator<Item = [[f32; 3]; 3]>,
        sloped_landings: bool,
        outer_mission: bool,
    ) -> Self {
        // Rule 2's probe ceiling: the most a walkable floor (normal.y >=
        // MIN_UP, gradient <= 1.17) can rise over the landing probe's
        // 0.05·√2 m offset from the edge, about 0.083 m. The probed floor's
        // plane must still meet the edge itself within 1 mm.
        let landing_rise = 0.05 * std::f32::consts::SQRT_2 * (1. - MIN_UP * MIN_UP).sqrt() / MIN_UP;
        let mut world = Self {
            triangles: Vec::new(),
            cells: Grid::default(),
            fine: Grid::default(),
            columns: Grid::default(),
            large: Vec::new(),
            large_flat: Vec::new(),
            sloped_landings,
            falls: Default::default(),
        };
        for vertices in triangles {
            let v = vertices.map(Vec3::from);
            if !v.iter().all(|v| v.is_finite()) {
                continue;
            }
            let cross = (v[1] - v[0]).cross(v[2] - v[0]);
            if cross.length_squared() < 1e-10 {
                continue;
            }
            let normal = cross.normalize();
            let triangle = Triangle {
                vertices: v,
                normal,
                walkable: normal.y >= MIN_UP,
                step_riser: false,
            };
            let min = v[0].min(v[1]).min(v[2]);
            let max = v[0].max(v[1]).max(v[2]);
            let index = world.triangles.len();
            world.triangles.push(triangle);
            let (x0, x1, z0, z1) = (cell(min.x), cell(max.x), cell(min.z), cell(max.z));
            let span_x = i64::from(x1) - i64::from(x0) + 1;
            let span_z = i64::from(z1) - i64::from(z0) + 1;
            if span_x > 4096 || span_z > 4096 || span_x * span_z > 4096 {
                world.large.push(index);
                world.large_flat.push(Flat::new(&triangle, index));
                continue;
            }
            for x in x0..=x1 {
                for z in z0..=z1 {
                    world.cells.entry((x, z)).or_default().push(index);
                }
            }
        }
        world.fine = world
            .cells
            .iter()
            .map(|(&(cx, cz), list)| {
                let mut buckets: [Vec<u32>; (SUB * SUB) as usize] =
                    std::array::from_fn(|_| Vec::new());
                for &i in list {
                    let v = world.triangles[i].vertices;
                    let (min, max) = (v[0].min(v[1]).min(v[2]), v[0].max(v[1]).max(v[2]));
                    let x0 = (sub(min.x) - cx * SUB).max(0);
                    let x1 = (sub(max.x) - cx * SUB).min(SUB - 1);
                    let z0 = (sub(min.z) - cz * SUB).max(0);
                    let z1 = (sub(max.z) - cz * SUB).min(SUB - 1);
                    for x in x0..=x1 {
                        for z in z0..=z1 {
                            buckets[(x * SUB + z) as usize].push(i as u32);
                        }
                    }
                }
                let mut fine = Fine {
                    starts: [0; (SUB * SUB + 1) as usize],
                    items: Vec::with_capacity(buckets.iter().map(Vec::len).sum()),
                };
                for (s, bucket) in buckets.iter().enumerate() {
                    fine.items.extend_from_slice(bucket);
                    fine.starts[s + 1] = fine.items.len() as u32;
                }
                ((cx, cz), fine)
            })
            .collect();
        world.columns = world
            .cells
            .iter()
            .map(|(&at, list)| (at, Columns::new(&world.triangles, at, list)))
            .collect();
        // A short riser between walkable landings is a step, including
        // vertical faces and slopes steeper than a continuous walking slope.
        // Classify against the original floors only: steps cannot recursively
        // turn a long triangulated cliff into a walkable ramp.
        let risers: Vec<_> = world
            .triangles
            .iter()
            .enumerate()
            .filter_map(|(i, t)| {
                if t.walkable || t.normal.y < -0.0001 {
                    return None;
                }
                let min = t.vertices.iter().map(|p| p.y).fold(f32::INFINITY, f32::min);
                let max = t
                    .vertices
                    .iter()
                    .map(|p| p.y)
                    .fold(f32::NEG_INFINITY, f32::max);
                if max - min > STEP_HEIGHT || max - min < 0.0001 {
                    return None;
                }
                let across = t.normal.xz().normalize();
                let lo = t
                    .vertices
                    .iter()
                    .map(|p| p.xz().dot(across))
                    .fold(f32::INFINITY, f32::min);
                let hi = t
                    .vertices
                    .iter()
                    .map(|p| p.xz().dot(across))
                    .fold(f32::NEG_INFINITY, f32::max);
                if hi - lo > MAX_RISER_WIDTH {
                    return None;
                }
                // Rule 2 (sloped landings). The probed floor's plane is
                // extended back to the edge vertex `p`. The upper landing must
                // meet the top edge within 1 mm. The lower landing may also
                // meet the face above its bottom edge (but below its top): a
                // riser skirt sunk under the end of a sloped lower tread, as
                // at the top of each Nashmau stair, where the last tread
                // reaches y+0.02 m against a riser that starts at y.
                let sloped_landing = |sample: Vec2, p: &Vec3, bottom: bool| {
                    let ceiling = if bottom { max - 0.001 } else { p.y + 0.001 };
                    world
                        .ground(sample, ceiling + landing_rise)
                        .is_some_and(|g| {
                            let h = landing_height(g, sample, p);
                            if bottom {
                                h > p.y - 0.001 && h < max - 0.001
                            } else {
                                (h - p.y).abs() < 0.001
                            }
                        })
                };
                let landing = |y: f32| {
                    t.vertices
                        .iter()
                        .filter(|p| (p.y - y).abs() < 0.001)
                        .any(|p| {
                            // Riser edge vertices commonly overlap both
                            // floors. Probe just beside the face so the
                            // higher landing cannot mask the lower one (or
                            // vice versa) at the shared boundary. Move a
                            // little into the face as well so its end vertices
                            // do not sample a support gap at the tread edge.
                            let tangent = glam::Vec2::new(-across.y, across.x);
                            [
                                p.xz() + across * 0.05 + tangent * 0.05,
                                p.xz() + across * 0.05 - tangent * 0.05,
                                p.xz() - across * 0.05 + tangent * 0.05,
                                p.xz() - across * 0.05 - tangent * 0.05,
                            ]
                            .into_iter()
                            .any(|sample| {
                                world
                                    .ground(sample, p.y + 0.001)
                                    .is_some_and(|g| (g.height - p.y).abs() < 0.001)
                                    || ((sloped_landings
                                        || (outer_mission
                                            && outer_horutoto_mission_riser(&t.vertices)))
                                        && sloped_landing(sample, p, y == min))
                            })
                        })
                };
                (landing(min) && landing(max)).then_some(i)
            })
            .collect();
        for i in risers {
            world.triangles[i].step_riser = true;
            // Vertical risers have no supporting area in X/Z.
            world.triangles[i].walkable = world.triangles[i].normal.y > 0.01;
        }
        world
    }

    pub fn triangle_count(&self) -> usize {
        self.triangles.len()
    }

    /// re896: the horizontal extent (x, z minimum and maximum) of the
    /// walkable ground: the field map's "whole area" view. Each face's
    /// corners count by its ground area, and the outermost 0.5 % of that
    /// area on each side is left out, so a far-off stray floor (a distant
    /// ledge, a hidden room) does not shrink the area to a speck. `None`
    /// with no walkable face.
    pub fn walkable_bounds(&self) -> Option<(Vec2, Vec2)> {
        let mut points: Vec<(Vec2, f32)> = Vec::new();
        for t in &self.triangles {
            if !t.walkable || !t.vertices.iter().all(|v| v.is_finite()) {
                continue;
            }
            let [a, b, c] = t.vertices.map(|v| v.xz());
            let area = ((b - a).perp_dot(c - a).abs() / 2.).max(1e-3);
            points.extend([a, b, c].map(|p| (p, area / 3.)));
        }
        if points.is_empty() {
            return None;
        }
        let total: f32 = points.iter().map(|p| p.1).sum();
        let trim = total * 0.005;
        let mut range = |axis: fn(Vec2) -> f32| {
            points.sort_by(|p, q| axis(p.0).total_cmp(&axis(q.0)));
            let at = |from_end: bool| {
                let mut sum = 0.;
                let mut pick = |p: &(Vec2, f32)| {
                    sum += p.1;
                    sum > trim
                };
                let found = if from_end {
                    points.iter().rev().find(|p| pick(p))
                } else {
                    points.iter().find(|p| pick(p))
                };
                axis(found.unwrap_or(&points[0]).0)
            };
            (at(false), at(true))
        };
        let (x0, x1) = range(|p| p.x);
        let (z0, z1) = range(|p| p.y);
        Some((Vec2::new(x0, z0), Vec2::new(x1, z1)))
    }

    /// Highest walkable support beneath the allowed step ceiling. Floors
    /// above this ceiling cannot teleport a player onto an overpass.
    pub fn ground(&self, xz: Vec2, ceiling: f32) -> Option<GroundHit> {
        if !xz.is_finite() || ceiling.is_nan() {
            return None;
        }
        // The highest; the last of equals in the map's order.
        let mut best: Option<GroundHit> = None;
        for flat in self.column(xz) {
            if flat.low > ceiling + 1e-4 || best.is_some_and(|b| flat.high < b.height) {
                continue;
            }
            let t = &self.triangles[flat.face as usize];
            if !t.walkable {
                continue;
            }
            let Some(y) = projected_height(t, xz).filter(|&y| y <= ceiling + 1e-4) else {
                continue;
            };
            if best.is_none_or(|b| y.total_cmp(&b.height).is_ge()) {
                best = Some(GroundHit {
                    height: y,
                    normal: t.normal,
                });
            }
        }
        best
    }

    /// ENGINE: the height to draw a body at whose feet stand at `feet`: the
    /// mean floor around them, so a flight of stairs is drawn as a ramp and
    /// a flat or sloped floor as it is. Floors more than a step above or
    /// below (walls' tops, ledges) do not count. Feet that are not on the
    /// floors around them (a jump, a fall, a lift, a flying body) stay
    /// where they are. Drawing only: rules and saves keep `feet`.
    pub fn ramp(&self, feet: Vec3) -> f32 {
        const STEP: f32 = 0.5;
        const RADII: [f32; 3] = [0.15, 0.3, 0.45];
        const AROUND: usize = 8;
        if !feet.is_finite() {
            return feet.y;
        }
        let at = |x: f32, z: f32| {
            self.ground(Vec2::new(feet.x + x, feet.z + z), feet.y + STEP)
                .map(|h| h.height)
                .filter(|y| (y - feet.y).abs() <= STEP)
        };
        let Some(centre) = at(0., 0.) else {
            return feet.y;
        };
        let (mut low, mut high, mut sum, mut weight) = (centre, centre, centre, 1.);
        for (ring, radius) in RADII.into_iter().enumerate() {
            for i in 0..AROUND {
                // Alternate rings are turned half a gap, so a tread's edge
                // passes the points one by one.
                let turn = (i as f32 + 0.5 * (ring % 2) as f32) / AROUND as f32;
                let (s, c) = (turn * std::f32::consts::TAU).sin_cos();
                let (here, there) = (at(s * radius, c * radius), at(-s * radius, -c * radius));
                // Opposite points count together: beside a wall or a ledge
                // the slope along it stays true.
                if let (Some(a), Some(b)) = (here, there) {
                    let w = ring as f32 + 1.;
                    low = low.min(a);
                    high = high.max(a);
                    sum += (a + b) * 0.5 * w;
                    weight += w;
                }
            }
        }
        if feet.y < low - 0.02 || feet.y > high + 0.02 {
            return feet.y;
        }
        sum / weight
    }

    /// [`Self::ground`] for a walking step. ENGINE: a step that lands in
    /// a crack narrower than a centimetre between two floors (the treads of
    /// a stair whose risers lean a millimetre, as on a flight in Windurst
    /// Waters) stands on the higher floor beside it; without this a frame
    /// whose step ends in the crack finds no floor, and at that frame
    /// length every later frame does too, so the body stops on the stair.
    fn walk_ground(&self, xz: Vec2, ceiling: f32) -> Option<GroundHit> {
        const CRACK: f32 = 0.005;
        self.ground(xz, ceiling).or_else(|| {
            [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y]
                .into_iter()
                .filter_map(|d| self.ground(xz + d * CRACK, ceiling))
                .max_by(|a, b| a.height.total_cmp(&b.height))
        })
    }

    /// ENGINE: the footing of the player's body where the ground right under
    /// `xz` is missing or too deep: between two planks of a rope bridge, the
    /// treads of an open stair or the stones of a causeway. Walkable ground
    /// on both sides of the point, closer together than the body is wide
    /// ([`PLANK_GAP`]) and within a step above and `glue` below `feet`,
    /// carries the body over at the height between them. The engine probes
    /// the ground at one point, so without this the body sinks into the gap
    /// and hangs between the planks.
    fn planks(&self, xz: Vec2, feet: f32, glue: f32) -> Option<GroundHit> {
        const DIRECTIONS: usize = 8;
        const SAMPLE: f32 = 0.05;
        let side = |dir: Vec2| {
            (1..)
                .map(|k| k as f32 * SAMPLE)
                .take_while(|d| *d < PLANK_GAP)
                .find_map(|d| {
                    self.ground(xz + dir * d, feet + PLAYER_STEP)
                        .filter(|g| feet - g.height <= glue)
                        .map(|g| (d, g))
                })
        };
        (0..DIRECTIONS)
            .filter_map(|k| {
                let angle = k as f32 * std::f32::consts::PI / DIRECTIONS as f32;
                let dir = Vec2::new(angle.cos(), angle.sin());
                let ((a, ahead), (b, behind)) = (side(dir)?, side(-dir)?);
                // One sample each side is past the plank's edge.
                (a + b - 2. * SAMPLE < PLANK_GAP
                    && (ahead.height - behind.height).abs() <= PLAYER_STEP)
                    .then(|| {
                        let t = b / (a + b);
                        (
                            a + b,
                            GroundHit {
                                height: behind.height + (ahead.height - behind.height) * t,
                                normal: (ahead.normal * t + behind.normal * (1. - t))
                                    .normalize_or(Vec3::Y),
                            },
                        )
                    })
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, hit)| hit)
    }

    /// ENGINE: the highest walkable edge under the body's sides at `at`:
    /// higher than the ground right under it and no more than a step above
    /// `feet`. Between two planks, or before a tread whose riser the step
    /// rules do not know, the body stands on that edge instead of catching
    /// on its side.
    fn edge(&self, at: Vec3, feet: f32) -> Option<f32> {
        self.edge_toward(at, feet, Vec2::ZERO)
    }

    /// [`Self::edge`] with only the sides that lie toward `way` (all for no
    /// way).
    fn edge_toward(&self, at: Vec3, feet: f32, way: Vec2) -> Option<f32> {
        Self::footprint(at.xz())
            .filter(|xz| way == Vec2::ZERO || (*xz - at.xz()).dot(way) > 0.)
            .filter_map(|xz| self.ground(xz, feet + PLAYER_STEP))
            .map(|g| g.height)
            .filter(|h| *h > at.y + 0.01)
            .max_by(f32::total_cmp)
    }

    /// Spots under the body's sides around `xz`.
    fn footprint(xz: Vec2) -> impl Iterator<Item = Vec2> {
        const DIRECTIONS: usize = 16;
        [0.15, 0.3].into_iter().flat_map(move |reach| {
            (0..DIRECTIONS).map(move |k| {
                let angle = k as f32 * std::f32::consts::TAU / DIRECTIONS as f32;
                xz + Vec2::new(angle.cos(), angle.sin()) * reach
            })
        })
    }

    /// Whether the player's body stands at `feet`: on the ground there, on
    /// an edge under its sides ([`Self::edge`]), or carried over a gap
    /// between planks ([`Self::planks`]).
    pub fn carries(&self, feet: Vec3) -> bool {
        self.ground(feet.xz(), feet.y + 0.05)
            .is_some_and(|g| (g.height - feet.y).abs() <= 0.02)
            || Self::footprint(feet.xz())
                .filter_map(|xz| self.ground(xz, feet.y + 0.05))
                .any(|g| (g.height - feet.y).abs() <= 0.02)
            || self
                .planks(feet.xz(), feet.y, Rules::ORIGINAL.glue)
                .is_some()
    }

    /// The highest face under `xz`, no higher than `ceiling`, that faces up
    /// but is too steep to stand on (a hillside or a pit wall steeper than
    /// [`MIN_UP`]); near-vertical faces (risers, walls) are not counted.
    fn steep_floor(&self, xz: Vec2, ceiling: f32) -> Option<f32> {
        if !xz.is_finite() || ceiling.is_nan() {
            return None;
        }
        self.column(xz)
            .filter_map(|flat| {
                let t = &self.triangles[flat.face as usize];
                if t.walkable || t.normal.y <= STEEP_FLOOR_LEAN {
                    return None;
                }
                projected_height(t, xz).filter(|&y| y <= ceiling + 1e-4)
            })
            .max_by(f32::total_cmp)
    }

    /// Event warp's bounded vertical join on the converted scene. This uses
    /// all projected faces rather than the walking slope filter. Native face
    /// eligibility/source transforms may differ from the converted terrain.
    /// The far endpoint of each segment is excluded; a complete miss stays None.
    pub fn event_warp_ground(&self, feet: Vec3, player: bool, area: u16) -> Option<f32> {
        if !feet.is_finite() {
            return None;
        }
        let margin = if player {
            0.51
        } else if area == 149 {
            0.5
        } else {
            2.
        };
        let start = feet.y + margin;
        let end = if player { start - 50. } else { feet.y - 50. };
        self.vertical_segment(feet.xz(), start, end)
            .or_else(|| self.vertical_segment(feet.xz(), feet.y - margin, feet.y - margin + 15.))
    }

    /// The original client's ground check for the player's feet: whether
    /// any face (of any slope, facing either way) crosses the vertical
    /// line from [`GROUND_ABOVE`] above them to [`GROUND_REACH`] below.
    /// Where none does the client undoes the frame's movement: an edge
    /// over nothing, or over a drop deeper than that, holds like a wall.
    pub fn ground_below(&self, feet: Vec3) -> bool {
        feet.is_finite()
            && self
                .vertical_segment(feet.xz(), feet.y + GROUND_ABOVE, feet.y - GROUND_REACH)
                .is_some()
    }

    /// Every face that has a height at `xz` ([`projected_height`]), and few
    /// others, in the map's order (the oversized ones last).
    fn column(&self, xz: Vec2) -> impl Iterator<Item = &Flat> + '_ {
        let (cx, cz) = (cell(xz.x), cell(xz.y));
        let (x, z) = (column(xz.x) - cx * COLUMNS, column(xz.y) - cz * COLUMNS);
        self.columns
            .get(&(cx, cz))
            .map_or(&[][..], |c| {
                let s = (x * COLUMNS + z) as usize;
                &c.items[c.starts[s] as usize..c.starts[s + 1] as usize]
            })
            .iter()
            .chain(self.large_flat.iter())
            .filter(move |flat| flat.holds(xz))
    }

    fn vertical_segment(&self, xz: Vec2, start: f32, end: f32) -> Option<f32> {
        let descending = start > end;
        self.column(xz)
            .filter_map(|flat| projected_height(&self.triangles[flat.face as usize], xz))
            .filter(|&y| {
                if descending {
                    y <= start && y > end
                } else {
                    y >= start && y < end
                }
            })
            .min_by(|a, b| (a - start).abs().total_cmp(&(b - start).abs()))
    }

    /// Three overlapping spheres approximate the standing character's body.
    /// Support and low upward-facing step edges are handled by ground queries.
    /// Higher floors covering the feet also block the body: a platform need
    /// not have a separate underside. Its open edge must remain escapable when
    /// stepping down; lateral walls and downward faces retain sphere coverage.
    pub fn can_stand(&self, feet: Vec3, radius: f32) -> bool {
        self.can_stand_with_clearance(feet, radius, 0.5)
    }
    pub(crate) fn can_stand_with_clearance(&self, feet: Vec3, radius: f32, clearance: f32) -> bool {
        if clearance == OPEN {
            return feet.is_finite();
        }
        self.stands(feet, radius, clearance, false, None)
    }
    /// [`Self::can_stand`] for a body that comes from `from`: a wall it
    /// [`leaves`] does not hold it.
    fn can_step(&self, from: Vec3, feet: Vec3, clearance: f32) -> bool {
        if clearance == OPEN {
            return feet.is_finite();
        }
        self.stands(feet, 0.3, clearance, false, Some(from))
    }

    /// Engine policy for the pose an event leaves the player at
    /// (`crate::event_placement`; the client copies that pose unprobed).
    /// It is [`Self::can_stand`] at the body radius, except that a
    /// near-vertical face lying wholly within a step height above the feet
    /// is a step edge, not an obstruction. Some authored risers lean a
    /// fraction of a millimetre outward at the bottom, so their normal
    /// points slightly down and the step-riser rule never classifies them
    /// (Heavens Tower's Vestal Chamber stair: 0.25 m tall, normal y
    /// -0.002). Such a pose must still let the first walking substep
    /// (0.1 m in one of eight directions) stand strictly, so the player is
    /// never left where it cannot move.
    pub fn can_stand_at_event_end(&self, feet: Vec3) -> bool {
        const BODY: f32 = 0.3;
        if self.can_stand(feet, BODY) {
            return true;
        }
        if !self.stands(feet, BODY, 0.5, true, None) {
            return false;
        }
        (0..8).any(|i| {
            let angle = i as f32 * std::f32::consts::FRAC_PI_4;
            let step = feet.xz() + Vec2::new(angle.sin(), angle.cos()) * 0.1;
            self.ground(step, feet.y + STEP_HEIGHT)
                .filter(|g| feet.y - g.height <= Rules::ORIGINAL.glue)
                .is_some_and(|g| self.can_stand(Vec3::new(step.x, g.height, step.y), BODY))
        })
    }

    /// The triangles of cell `(x, z)` in its sub-cells that meet the box
    /// `lo`..`hi` across (each as often as its sub-cells there): every
    /// triangle of the cell whose bounds meet the box is among them.
    fn within(&self, (x, z): (i32, i32), lo: Vec2, hi: Vec2) -> impl Iterator<Item = usize> + '_ {
        let (sx0, sx1) = (sub(lo.x) - x * SUB, sub(hi.x) - x * SUB);
        let (sz0, sz1) = (sub(lo.y) - z * SUB, sub(hi.y) - z * SUB);
        self.fine.get(&(x, z)).into_iter().flat_map(move |f| {
            (sx0.max(0)..=sx1.min(SUB - 1)).flat_map(move |a| {
                (sz0.max(0)..=sz1.min(SUB - 1))
                    .flat_map(move |b| f.sub(a, b).iter().map(|&i| i as usize))
            })
        })
    }

    /// Whether nothing but near-level floor lies about the straight way
    /// from `from` (feet on the floor) to `to`: every face that the body, or
    /// a floor within a drop of it, could meet beside the way can be stood on
    /// and lies within a quarter metre of `from`'s height. A walker taking the
    /// way then stays at that height (each step's floor is one of these),
    /// so no face reaches its body or covers it, and it fits at every step
    /// ([`OPEN`]).
    pub(crate) fn open_floor(&self, from: Vec3, to: Vec3) -> bool {
        const LEVEL: f32 = 0.25;
        if !from.is_finite() || !to.is_finite() {
            return false;
        }
        // The body's half width, and the hand's breadth a walker may stray.
        let reach = Vec2::splat(0.35);
        let (lo, hi) = (
            from.xz().min(to.xz()) - reach,
            from.xz().max(to.xz()) + reach,
        );
        let (x0, x1, z0, z1) = (cell(lo.x), cell(hi.x), cell(lo.y), cell(hi.y));
        if x1 - x0 > 4 || z1 - z0 > 4 {
            return false;
        }
        (x0..=x1).all(|x| {
            (z0..=z1).all(|z| {
                self.within((x, z), lo, hi)
                    .chain(self.large.iter().copied())
                    .all(|i| {
                        let t = &self.triangles[i];
                        let [a, b, c] = t.vertices;
                        let (min, max) = (a.min(b).min(c), a.max(b).max(c));
                        max.xz().cmplt(lo).any()
                            || min.xz().cmpgt(hi).any()
                            || max.y < from.y - 1.7
                            || min.y > from.y + 2.5
                            || t.walkable && min.y >= from.y - LEVEL && max.y <= from.y + LEVEL
                    })
            })
        })
    }

    fn stands(
        &self,
        feet: Vec3,
        radius: f32,
        clearance: f32,
        step_edges: bool,
        from: Option<Vec3>,
    ) -> bool {
        if !feet.is_finite() {
            return false;
        }
        // Each cell's sub-cells within the body's reach (and a centimetre
        // more, well past rounding): every triangle of the cell that a body
        // sphere can touch lies in one of them.
        let reach = Vec2::splat(radius + 0.01);
        let (lo, hi) = (feet.xz() - reach, feet.xz() + reach);
        // The box the three body spheres fill (a centimetre wider): a
        // triangle whose bounds miss it touches none of them.
        let (below, above) = (clearance.min(1.0), clearance.max(1.5));
        let body_lo = Vec3::new(lo.x, feet.y + below - radius - 0.01, lo.y);
        let body_hi = Vec3::new(hi.x, feet.y + above + radius + 0.01, hi.y);
        for x in cell(feet.x - radius)..=cell(feet.x + radius) {
            for z in cell(feet.z - radius)..=cell(feet.z + radius) {
                for i in self
                    .within((x, z), lo, hi)
                    .chain(self.large.iter().copied())
                {
                    let t = &self.triangles[i];
                    let [a, b, c] = t.vertices;
                    if a.max(b).max(c).cmplt(body_lo).any() || a.min(b).min(c).cmpgt(body_hi).any()
                    {
                        continue;
                    }
                    if t.walkable
                        && projected_height(t, feet.xz()).is_none_or(|y| y <= feet.y + STEP_HEIGHT)
                    {
                        continue;
                    }
                    // Short vertical stair faces must not catch the lower body
                    // sphere before the feet cross onto the adjoining tread.
                    // Only faces bounded by original support at both ends are
                    // classified; higher walls and floating ledges stay solid.
                    if t.step_riser
                        && t.vertices
                            .iter()
                            .all(|p| p.y <= feet.y + STEP_HEIGHT + 0.0001)
                    {
                        continue;
                    }
                    let low = t
                        .vertices
                        .iter()
                        .all(|p| p.y <= feet.y + STEP_HEIGHT + 0.0001);
                    if step_edges && low && t.normal.y.abs() <= STEP_EDGE_LEAN {
                        continue;
                    }
                    for height in [clearance, 1.0, 1.5] {
                        let p = feet + Vec3::Y * height;
                        let contact = closest_point(p, t.vertices);
                        if contact.distance_squared(p) >= radius * radius - 1e-5 {
                            continue;
                        }
                        if from.is_some_and(|from| leaves(t, from + Vec3::Y * height, p, radius)) {
                            continue;
                        }
                        // Asked only of a face the body touches.
                        if low && self.floating_step(t, feet) {
                            break;
                        }
                        if !self.step_contact(t, contact, feet) {
                            return false;
                        }
                    }
                }
            }
        }
        true
    }

    /// ENGINE: whether a face lying wholly within a step height above
    /// `feet` belongs to a floating step: walkable ground no lower than the
    /// face's top, and within a step height of the feet, covers it, and no
    /// walkable ground meets its bottom (each sampled at its middle and just
    /// to either side). The original client climbs anything up to
    /// [`STEP_HEIGHT`] with its ground probe; the engine's lowest body
    /// sphere reaches 0.2 m above the feet, so without this rule the front
    /// and underside of a stair slab that floats over the floor (open-riser
    /// stairs: in Bastok Mines 0.29 m treads, 0.1 m thick) stop the body at
    /// the foot of the stair, where nothing drawn stands in the way. A
    /// riser that stands on a landing is left to the riser rules
    /// (`build`, [`SLOPED_LANDING_SCENES`]).
    fn floating_step(&self, t: &Triangle, feet: Vec3) -> bool {
        let [a, b, c] = t.vertices;
        let top = a.y.max(b.y).max(c.y);
        let bottom = a.y.min(b.y).min(c.y);
        let middle = ((a + b + c) / 3.).xz();
        let side = t.normal.xz().normalize_or_zero() * 0.05;
        let samples = [middle, middle - side, middle + side];
        samples.iter().any(|&xz| {
            self.ground(xz, feet.y + STEP_HEIGHT)
                .is_some_and(|g| g.height >= top - 0.001)
        }) && samples.iter().all(|&xz| {
            self.ground(xz, bottom + 0.01)
                .is_none_or(|g| g.height < bottom - 0.01)
        })
    }

    /// ENGINE: whether the body may touch steep face `t` at `contact`
    /// because the face there is the front of a step, not a wall: on one
    /// side of the face walkable ground lies below the contact, no higher
    /// than a step above the feet, and on the other side walkable ground
    /// no more than a step above that covers the contact. The original
    /// client climbs anything up to [`STEP_HEIGHT`] with its ground probe
    /// and has no body to catch on a stair; the engine's lowest body sphere
    /// reaches 0.2 m above the feet and 0.3 m ahead, so without this rule a
    /// riser that the riser rules do not classify (its foot sunk a few
    /// millimetres under the floor, as on the block stairs of Bastok
    /// Markets, or standing on a sloped landing) stops the body like an
    /// invisible wall, and so does the riser of the next tread on a stair
    /// whose treads are shallower than the body. A wall still blocks:
    /// nothing walkable covers it at the contact within a step of the
    /// ground before it, and its higher contacts (the body spheres at 1.0
    /// and 1.5 m) are never covered; so does a ledge taller than a step.
    /// The ground probe still decides every step.
    fn step_contact(&self, t: &Triangle, contact: Vec3, feet: Vec3) -> bool {
        // A riser may lean out at its foot by up to about 3 degrees (one
        // in Metalworks leans 0.7); a face leaning further is an overhang.
        if t.walkable || t.normal.y < -0.05 {
            return false;
        }
        let out = t.normal.xz().normalize_or_zero();
        if out == Vec2::ZERO {
            return false;
        }
        // Horizontal run of the face's plane over a rise (none for a
        // vertical face): ground is sought just past the face, and past
        // the rest of a steep slope up to the height wanted.
        let run = |rise: f32| rise.max(0.) * t.normal.y.abs() / t.normal.xz().length();
        let along = |dir: Vec2, rise: f32| {
            let limit = 0.05 + run(rise).min(0.5) + 1e-4;
            (1..=11)
                .map(|k| k as f32 * 0.05)
                .take_while(move |&s| s <= limit)
                .map(move |s| contact.xz() + dir * s)
        };
        [out, -out].into_iter().any(|dir| {
            along(dir, contact.y - feet.y)
                .find_map(|xz| self.ground(xz, contact.y))
                .filter(|front| front.height <= feet.y + STEP_HEIGHT)
                .is_some_and(|front| {
                    let ceiling = front.height + STEP_HEIGHT;
                    along(-dir, ceiling - contact.y).any(|xz| {
                        self.ground(xz, ceiling).is_some_and(|tread| {
                            tread.height >= contact.y - 0.01 && tread.normal.y >= STEP_TREAD
                        })
                    })
                })
        })
    }

    /// First two-sided triangle hit along a finite segment, using traversed
    /// grid cells for candidates. Camera rays stop before solid terrain.
    pub fn segment_hit(&self, start: Vec3, end: Vec3) -> Option<f32> {
        if !start.is_finite() || !end.is_finite() {
            return None;
        }
        let dir = end - start;
        let mut current = (cell(start.x), cell(start.z));
        let end_cell = (cell(end.x), cell(end.z));
        let step = (
            if dir.x >= 0.0 { 1 } else { -1 },
            if dir.z >= 0.0 { 1 } else { -1 },
        );
        let next_boundary = |c: i32, d: f32| {
            if d >= 0.0 {
                (c as f32 + 1.0) * CELL
            } else {
                c as f32 * CELL
            }
        };
        let mut tx = if dir.x == 0.0 {
            f32::INFINITY
        } else {
            (next_boundary(current.0, dir.x) - start.x) / dir.x
        };
        let mut tz = if dir.z == 0.0 {
            f32::INFINITY
        } else {
            (next_boundary(current.1, dir.z) - start.z) / dir.z
        };
        let dx = CELL / dir.x.abs();
        let dz = CELL / dir.z.abs();
        let mut nearest: Option<f32> = None;
        let mut meet = |indices: &[usize]| {
            for &i in indices {
                let [a, b, c] = self.triangles[i].vertices;
                let ab = b - a;
                let ac = c - a;
                let h = dir.cross(ac);
                let det = ab.dot(h);
                if det.abs() < 1e-8 {
                    continue;
                }
                let inv = 1.0 / det;
                let s = start - a;
                let u = s.dot(h) * inv;
                if !(0.0..=1.0).contains(&u) {
                    continue;
                }
                let q = s.cross(ab);
                let v = dir.dot(q) * inv;
                if v < 0.0 || u + v > 1.0 {
                    continue;
                }
                let t = ac.dot(q) * inv;
                if t > 1e-4 && t <= 1.0 && nearest.is_none_or(|previous| t < previous) {
                    nearest = Some(t);
                }
            }
            nearest
        };
        // The faces kept out of the grid, once for the whole segment.
        let mut found = meet(&self.large);
        loop {
            if let Some(list) = self.cells.get(&current) {
                found = meet(list);
            }
            // A later cell holds no nearer contact: every face is listed in
            // each cell it reaches, so a contact before this cell's far side
            // (a margin well past rounding kept) is the segment's first.
            if current == end_cell || found.is_some_and(|t| t < tx.min(tz) - 1e-3) {
                break;
            }
            // An endpoint on a boundary belongs to its floored end cell. Never
            // step beyond an already-complete axis when both crossings are t=1.
            if current.0 == end_cell.0 {
                tx = f32::INFINITY;
            }
            if current.1 == end_cell.1 {
                tz = f32::INFINITY;
            }
            if tx < tz {
                current.0 += step.0;
                tx += dx;
            } else if tz < tx {
                current.1 += step.1;
                tz += dz;
            } else {
                current.0 += step.0;
                current.1 += step.1;
                tx += dx;
                tz += dz;
            }
        }
        found
    }

    /// First contact of a moving sphere with two-sided terrain, including edges
    /// and vertices. Used for the camera volume, independently of actor physics.
    /// Oversized broadphase queries fail closed rather than scanning unbounded cells.
    pub fn swept_sphere_hit(&self, start: Vec3, end: Vec3, radius: f32) -> Option<f32> {
        if !start.is_finite() || !end.is_finite() || !radius.is_finite() || radius <= 0. {
            return None;
        }
        let min = start.min(end) - Vec3::splat(radius);
        let max = start.max(end) + Vec3::splat(radius);
        let (x0, x1, z0, z1) = (cell(min.x), cell(max.x), cell(min.z), cell(max.z));
        let nx = i64::from(x1) - i64::from(x0) + 1;
        let nz = i64::from(z1) - i64::from(z0) + 1;
        if nx > 4096 || nz > 4096 || nx * nz > 4096 {
            return Some(0.);
        }
        // The triangles whose bounds meet the sweep's box (a centimetre wider,
        // well past rounding), each once, as in `body_contact`.
        let (lo, hi) = (min - Vec3::splat(0.01), max + Vec3::splat(0.01));
        let mut candidates = Vec::new();
        for x in x0..=x1 {
            for z in z0..=z1 {
                candidates.extend(self.within((x, z), lo.xz(), hi.xz()));
            }
        }
        candidates.extend(self.large.iter().copied());
        candidates.retain(|&i| {
            let [a, b, c] = self.triangles[i].vertices;
            !(a.max(b).max(c).cmplt(min).any() || a.min(b).min(c).cmpgt(max).any())
        });
        candidates.sort_unstable();
        candidates.dedup();
        let mut nearest: Option<f32> = None;
        for i in candidates {
            let triangle = &self.triangles[i];
            if let Some(t) = sphere_triangle_hit(start, end - start, radius, triangle) {
                nearest = Some(nearest.map_or(t, |previous| previous.min(t)));
                if t == 0. {
                    return nearest;
                }
            }
        }
        nearest
    }

    /// First inward contact of the same three body spheres used by standing
    /// clearance. Contact normals let gravity slide off edges rather than hang.
    /// With `one_sided` a wall it [`leaves`] is no contact.
    fn body_contact(&self, start: Vec3, end: Vec3, one_sided: bool) -> Option<(f32, Vec3)> {
        let velocity = end - start;
        let min = start.min(end) - Vec3::splat(0.3);
        let max = start.max(end) + Vec3::new(0.3, 1.8, 0.3);
        let (x0, x1, z0, z1) = (cell(min.x), cell(max.x), cell(min.z), cell(max.z));
        let count = (i64::from(x1) - i64::from(x0) + 1) * (i64::from(z1) - i64::from(z0) + 1);
        if !(1..=4096).contains(&count) {
            return Some((0., -velocity.normalize_or_zero()));
        }
        // The triangles the swept spheres can meet: those whose bounds meet
        // the sweep's box (a centimetre wider, well past rounding), each
        // once, in index order.
        let (lo, hi) = (min - Vec3::splat(0.01), max + Vec3::splat(0.01));
        let mut indices = Vec::new();
        for x in x0..=x1 {
            for z in z0..=z1 {
                indices.extend(self.within((x, z), lo.xz(), hi.xz()));
            }
        }
        indices.extend(self.large.iter().copied());
        indices.retain(|&i| {
            let [a, b, c] = self.triangles[i].vertices;
            !(a.max(b).max(c).cmplt(lo).any() || a.min(b).min(c).cmpgt(hi).any())
        });
        indices.sort_unstable();
        indices.dedup();
        let mut nearest: Option<(f32, Vec3)> = None;
        for i in indices {
            let triangle = &self.triangles[i];
            let [a, b, c] = triangle.vertices;
            let (low, high) = (a.y.min(b.y).min(c.y), a.y.max(b.y).max(c.y));
            for height in [0.5, 1., 1.5] {
                let center = start + Vec3::Y * height;
                // A face above or below all of this sphere's way (a
                // centimetre more, well past rounding) does not meet it.
                let (from, to) = (center.y, center.y + velocity.y);
                if high < from.min(to) - 0.31 || low > from.max(to) + 0.31 {
                    continue;
                }
                if one_sided && leaves(triangle, center, center + velocity, 0.3) {
                    continue;
                }
                if let Some(t) = sphere_triangle_hit(center, velocity, 0.3, triangle) {
                    let at = center + velocity * t;
                    let normal = (at - closest_point(at, triangle.vertices)).normalize_or_zero();
                    if velocity.dot(normal) < -1e-7 && nearest.is_none_or(|(old, _)| t < old) {
                        nearest = Some((t, normal));
                    }
                }
            }
        }
        nearest
    }
    fn slide_body(&self, start: Vec3, delta: Vec3, one_sided: bool) -> Vec3 {
        let mut position = start;
        let mut remaining = delta;
        for _ in 0..4 {
            if remaining.length_squared() < 1e-12 {
                break;
            }
            let Some((t, normal)) = self.body_contact(position, position + remaining, one_sided)
            else {
                return position + remaining;
            };
            position += remaining * (t - 1e-4).max(0.);
            remaining *= 1. - t;
            remaining -= normal * remaining.dot(normal).min(0.);
        }
        position
    }

    /// Choose a broad, upward-facing surface near the requested location,
    /// rejecting narrow ledges and candidates beside nearby walls.
    pub fn spawn_near(&self, target: Vec2) -> Option<Vec3> {
        self.spawn_near_with_obstacles(target, &[])
    }
    /// Population-aware entry selection; occupied candidates are skipped before
    /// choosing the nearest supported triangle, not rejected after selection.
    pub fn spawn_near_with_obstacles(&self, target: Vec2, bodies: &[BodyObstacle]) -> Option<Vec3> {
        let mut best = None;
        let mut score = f32::INFINITY;
        for t in &self.triangles {
            if t.normal.y < 0.8 {
                continue;
            }
            let [a, b, c] = t.vertices;
            if (b - a).cross(c - a).length() < 0.5 {
                continue;
            }
            let mut feet = (a + b + c) / 3.0;
            let distance = feet.xz().distance_squared(target);
            if distance >= score {
                continue;
            }
            let Some(hit) = self.ground(feet.xz(), f32::INFINITY) else {
                continue;
            };
            feet.y = hit.height;
            if bodies.iter().any(|body| body.blocks(feet)) {
                continue;
            }
            // Spawn on the top supported surface rather than on a buried
            // triangle, and require room around the feet to begin walking.
            let supported = [
                Vec2::X,
                Vec2::NEG_X,
                Vec2::Y,
                Vec2::NEG_Y,
                Vec2::new(4.0, 0.0),
                Vec2::new(-4.0, 0.0),
                Vec2::new(0.0, 4.0),
                Vec2::new(0.0, -4.0),
                Vec2::new(4.0, 4.0),
                Vec2::new(-4.0, 4.0),
                Vec2::new(4.0, -4.0),
                Vec2::new(-4.0, -4.0),
            ]
            .into_iter()
            .all(|offset| {
                self.ground(feet.xz() + offset, feet.y + 1.5)
                    .is_some_and(|h| {
                        (h.height - feet.y).abs() < 1.5
                            && self.can_stand(
                                Vec3::new(feet.x + offset.x, h.height, feet.z + offset.y),
                                0.3,
                            )
                    })
            });
            if supported && self.can_stand(feet, 0.3) {
                score = distance;
                best = Some(feet);
            }
        }
        best
    }
}

use glam::Vec3Swizzles;

fn closest_point(p: Vec3, [a, b, c]: [Vec3; 3]) -> Vec3 {
    let ab = b - a;
    let ac = c - a;
    let ap = p - a;
    let d1 = ab.dot(ap);
    let d2 = ac.dot(ap);
    if d1 <= 0.0 && d2 <= 0.0 {
        return a;
    }
    let bp = p - b;
    let d3 = ab.dot(bp);
    let d4 = ac.dot(bp);
    if d3 >= 0.0 && d4 <= d3 {
        return b;
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        return a + ab * (d1 / (d1 - d3));
    }
    let cp = p - c;
    let d5 = ab.dot(cp);
    let d6 = ac.dot(cp);
    if d6 >= 0.0 && d5 <= d6 {
        return c;
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        return a + ac * (d2 / (d2 - d6));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && d4 - d3 >= 0.0 && d5 - d6 >= 0.0 {
        return b + (c - b) * ((d4 - d3) / ((d4 - d3) + (d5 - d6)));
    }
    let inv = 1.0 / (va + vb + vc);
    a + ab * (vb * inv) + ac * (vc * inv)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BodyObstacle {
    pub feet: Vec3,
    pub radius: f32,
    pub height: f32,
}

impl BodyObstacle {
    pub fn blocks(&self, feet: Vec3) -> bool {
        feet.y < self.feet.y + self.height
            && feet.y + 1.8 > self.feet.y
            && feet.xz().distance_squared(self.feet.xz()) < (0.3 + self.radius).powi(2)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Player {
    pub position: Vec3,
    pub heading: f32,
    pub distance_walked: f32,
    pub motion: crate::falling::Motion,
}

impl Player {
    pub fn new(position: Vec3) -> Self {
        Self {
            position,
            heading: 0.0,
            distance_walked: 0.0,
            motion: Default::default(),
        }
    }

    /// Camera-relative walking and authored gravity; pause is owned by the host.
    pub fn tick(&mut self, world: &CollisionWorld, input: Vec2, camera_yaw: f32, dt: f32) {
        self.tick_with_obstacles(world, input, camera_yaw, dt, &[]);
    }

    pub fn tick_with_obstacles(
        &mut self,
        world: &CollisionWorld,
        input: Vec2,
        camera_yaw: f32,
        dt: f32,
        obstacles: &[BodyObstacle],
    ) {
        self.tick_with_rules(
            world,
            input,
            (camera_yaw, 1.),
            dt,
            obstacles,
            Rules::AUTHORED,
        );
    }
    /// A pet's own body ([`Rules::FOLLOWER`]). Status-specific walking speed
    /// leaves gravity and simulation time unchanged.
    pub fn tick_with_stride(
        &mut self,
        world: &CollisionWorld,
        input: Vec2,
        view_and_stride: (f32, f32),
        dt: f32,
        obstacles: &[BodyObstacle],
    ) {
        self.tick_with_rules(
            world,
            input,
            view_and_stride,
            dt,
            obstacles,
            Rules::FOLLOWER,
        );
    }
    pub fn tick_with_rules(
        &mut self,
        world: &CollisionWorld,
        input: Vec2,
        view_and_stride: (f32, f32),
        dt: f32,
        obstacles: &[BodyObstacle],
        rules: Rules,
    ) {
        self.tick_facing(world, input, view_and_stride, dt, obstacles, rules, None);
    }
    /// [`Self::tick_with_rules`] for a body that keeps facing `face` (a
    /// point in the world) while it moves: the step is still camera-relative,
    /// but the heading turns to `face` instead of to the step. As in the
    /// original client the step's quarter ([`step_side`]) sets its speed: a
    /// forward step keeps it, a side step goes at [`SIDE_STEP_SPEED`] and a
    /// back step at [`BACK_STEP_STRIDE`] of it (ENGINE-AUTHORED share).
    /// The player's lock-on and engaged movement.
    /// [`Self::tick_with_rules`] for a look at where a step would lead.
    /// Whether the fall of a step off an edge lands is the one costly
    /// question ([`LANDING_TICKS`]): it is asked only until `until`, or not
    /// at all, and a body whose fall is not known to hang is given back
    /// airborne. Any step that stays on the ground ends as the tick's does.
    pub fn probe_step(
        &mut self,
        world: &CollisionWorld,
        input: Vec2,
        camera_yaw: f32,
        dt: f32,
        rules: Rules,
        until: Option<std::time::Instant>,
    ) {
        let landing = until.map_or(Landing::Skip, Landing::Until);
        self.tick_landing(
            world,
            input,
            (camera_yaw, 1.),
            dt,
            &[],
            rules,
            None,
            landing,
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub fn tick_facing(
        &mut self,
        world: &CollisionWorld,
        input: Vec2,
        view_and_stride: (f32, f32),
        dt: f32,
        obstacles: &[BodyObstacle],
        rules: Rules,
        face: Option<Vec3>,
    ) {
        self.tick_landing(
            world,
            input,
            view_and_stride,
            dt,
            obstacles,
            rules,
            face,
            Landing::Ask,
        );
    }

    /// [`Self::tick_facing`]; `landing` says how a step off an edge asks
    /// whether its fall lands.
    #[allow(clippy::too_many_arguments)]
    fn tick_landing(
        &mut self,
        world: &CollisionWorld,
        input: Vec2,
        view_and_stride: (f32, f32),
        dt: f32,
        obstacles: &[BodyObstacle],
        rules: Rules,
        face: Option<Vec3>,
        landing: Landing,
    ) {
        use crate::falling::Motion;
        let (start, motion, walked) = (self.position, self.motion, self.distance_walked);
        self.advance(world, input, view_and_stride, dt, obstacles, rules, face);
        // Original client: a frame that leaves the feet with no face from
        // half a unit above them to 40 below is undone and the fall speed
        // cleared. Walking off an edge over nothing (or over a deeper
        // drop) stops there as at a wall.
        let lost = |p: &Self| {
            rules.footing
                && motion != Motion::Recovering
                && p.motion != Motion::Recovering
                && p.position != start
                && !world.ground_below(p.position)
                && (p.motion.airborne() || !world.carries(p.position))
        };
        if lost(self) && motion.airborne() && input != Vec2::ZERO {
            // ENGINE: in the original a fall steered over such a place
            // hangs in the air, every frame undone, for as long as the
            // steering holds. Here the steering is what is refused: the
            // body falls on where it was, as with no input.
            let heading = self.heading;
            (self.position, self.motion, self.distance_walked) = (start, motion, walked);
            self.advance(
                world,
                Vec2::ZERO,
                view_and_stride,
                dt,
                obstacles,
                rules,
                face,
            );
            self.heading = heading;
        }
        // ENGINE: nor does the player's body take off into a fall that
        // cannot land: one that, steered on as now, would still be falling
        // after [`LANDING_TICKS`] (hung on faces it cannot stand on, or
        // pushed out over nothing where the original would hang in the
        // air), which only the bounded recovery would end. The edge
        // holds like a wall instead.
        if landing != Landing::Skip
            && rules.footing
            && motion == Motion::Grounded
            && self.motion.airborne()
            && !self.fall_lands(
                world,
                input,
                view_and_stride,
                obstacles,
                rules,
                face,
                landing,
            )
        {
            (self.position, self.motion, self.distance_walked) = (start, motion, walked);
            return;
        }
        if lost(self) {
            self.position = start;
            self.distance_walked = walked;
            self.motion = match (motion, self.motion) {
                (Motion::Grounded, _) => Motion::Grounded,
                (_, Motion::Falling { origin, ticks, .. }) => Motion::Falling {
                    origin,
                    velocity: 0.,
                    ticks,
                },
                (before, _) => before,
            };
        }
    }

    /// Whether the fall this body has just begun, steered on as now, ends
    /// within [`LANDING_TICKS`]. Up to that many whole steps, so the last
    /// answers are kept with the map: a body held at an edge asks the same
    /// in every tick. Out of time ([`Landing::Until`]), it counts as landing.
    #[allow(clippy::too_many_arguments)]
    fn fall_lands(
        &self,
        world: &CollisionWorld,
        input: Vec2,
        view_and_stride: (f32, f32),
        obstacles: &[BodyObstacle],
        rules: Rules,
        face: Option<Vec3>,
        landing: Landing,
    ) -> bool {
        use crate::falling::Motion;
        const KEPT: usize = 8;
        // All the fall reads besides the map, which never changes.
        let asked = Fall {
            position: self.position,
            motion: self.motion,
            input,
            view_and_stride,
            rules,
            face,
            obstacles: obstacles.to_vec(),
        };
        let kept = || world.falls.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_, lands)) = kept().iter().find(|(fall, _)| *fall == asked) {
            return *lands;
        }
        let mut fall = *self;
        let mut still = 0;
        // Where the body was at full fall speed.
        let mut been: Vec<Vec3> = Vec::new();
        for _ in 0..LANDING_TICKS {
            if matches!(landing, Landing::Until(t) if std::time::Instant::now() >= t) {
                return true;
            }
            let before = fall.position;
            fall.tick_facing(
                world,
                input,
                view_and_stride,
                1. / 60.,
                obstacles,
                rules,
                face,
            );
            // A body at full fall speed that has not moved for a sixth
            // of a second (past the settling) hangs.
            let full = matches!(fall.motion, Motion::Falling { velocity, .. } if velocity <= -rules.terminal);
            still = if full && fall.position == before {
                still + 1
            } else {
                0
            };
            if !fall.motion.airborne() || still >= 10 {
                break;
            }
            // Back where it was at the same speed, it goes round for good.
            if full && still == 0 {
                if been.contains(&fall.position) {
                    break;
                }
                been.push(fall.position);
            }
        }
        let lands = fall.motion == Motion::Grounded;
        let mut kept = kept();
        if kept.len() >= KEPT {
            kept.pop_front();
        }
        kept.push_back((asked, lands));
        lands
    }

    #[allow(clippy::too_many_arguments)]
    fn advance(
        &mut self,
        world: &CollisionWorld,
        input: Vec2,
        view_and_stride: (f32, f32),
        dt: f32,
        obstacles: &[BodyObstacle],
        rules: Rules,
        face: Option<Vec3>,
    ) {
        let (camera_yaw, stride) = view_and_stride;
        if !stride.is_finite() || !(0.0..=MAX_STATUS_STRIDE).contains(&stride) {
            return;
        }
        use crate::falling::{Motion, MAX_DROP, MAX_TICKS};
        if !input.is_finite() || !dt.is_finite() || !camera_yaw.is_finite() || dt <= 0. {
            return;
        }
        if self.motion == Motion::Recovering {
            if input == Vec2::ZERO {
                self.motion = Motion::Grounded;
            }
            return;
        }
        let dt = dt.min(0.1);
        let tick_start = self.position;
        let input = if rules.analog {
            input.normalize_or_zero() * stick_factor(input.length())
        } else {
            input.normalize_or_zero()
        };
        let forward = Vec3::new(-camera_yaw.sin(), 0., -camera_yaw.cos());
        let right = Vec3::new(camera_yaw.cos(), 0., -camera_yaw.sin());
        let mut delta = (right * input.x + forward * input.y) * rules.speed * dt * stride;
        let facing = face
            .filter(|f| f.is_finite())
            .map(|f| (f - self.position).with_y(0.))
            .filter(|f| f.length_squared() > 1e-6)
            .map(Vec3::normalize);
        if let Some(facing) = facing {
            match step_side(delta, facing) {
                Some(StepSide::Back) => delta *= BACK_STEP_STRIDE,
                Some(StepSide::Left | StepSide::Right) => {
                    let length = delta.length();
                    let arc = length.min(SIDE_STEP_SPEED * dt);
                    delta *= arc / length;
                    // Original client: a side step circles the faced
                    // point, so the distance to it is kept (a straight
                    // step would spiral away from it).
                    let centre = face.filter(|f| f.is_finite());
                    let radius = centre.map_or(0., |c| (self.position - c).with_y(0.).length());
                    if let Some(centre) = centre.filter(|_| radius > 0.5) {
                        let from = (self.position - centre).with_y(0.);
                        // The turn's direction is the step's own.
                        let way = delta.dot(Vec3::new(from.z, 0., -from.x)).signum();
                        let (sin, cos) = (way * arc / radius).sin_cos();
                        let to =
                            Vec3::new(from.x * cos + from.z * sin, 0., from.z * cos - from.x * sin);
                        delta = to - from;
                    }
                }
                Some(StepSide::Forward) | None => (),
            }
        }
        let held_for_recovery = matches!(
            self.motion,
            Motion::Falling {
                ticks: MAX_TICKS,
                ..
            }
        );
        if !held_for_recovery && delta.length_squared() > 1e-10 {
            self.heading = delta.x.atan2(delta.z);
            let steps = (delta.length() / 0.1).ceil().max(1.) as usize;
            let step = delta / steps as f32;
            for _ in 0..steps {
                let before = self.position;
                let was_airborne = self.motion.airborne();
                if !self.try_walk_or_fall(world, step, obstacles, rules) {
                    let x = Vec3::new(step.x, 0., 0.);
                    self.try_walk_or_fall(world, x, obstacles, rules);
                    let z = Vec3::new(0., 0., step.z);
                    self.try_walk_or_fall(world, z, obstacles, rules);
                    if rules.footing && !was_airborne && self.position == before {
                        self.slide_along(world, step, obstacles, rules);
                    }
                }
                self.distance_walked += if was_airborne || self.motion.airborne() {
                    self.position.xz().distance(before.xz())
                } else {
                    self.position.distance(before)
                };
            }
            // Facing a target, the body turns to it from where it stands
            // now, not to the step.
            if let Some(f) = face.map(|f| (f - self.position).with_y(0.)) {
                if f.is_finite() && f.length_squared() > 1e-6 {
                    self.heading = f.x.atan2(f.z);
                }
            }
        }
        let Motion::Falling {
            origin,
            velocity,
            ticks,
        } = self.motion
        else {
            return;
        };
        let velocity = (velocity - rules.gravity * dt).max(-rules.terminal);
        let ticks = ticks.saturating_add(1);
        if ticks > MAX_TICKS || origin.y - (self.position.y + velocity * dt) > MAX_DROP {
            // Bounded, supported recovery. Preserve HP/resources and walked
            // distance; require neutral input before any further walking.
            for ring in 0..=8_i32 {
                for x in -ring..=ring {
                    for z in -ring..=ring {
                        if x.abs().max(z.abs()) != ring {
                            continue;
                        }
                        let xz = origin.xz() + Vec2::new(x as f32, z as f32);
                        if let Some(ground) = world.ground(xz, origin.y + STEP_HEIGHT) {
                            if (ground.height - origin.y).abs() > 1. {
                                continue;
                            }
                            let feet = Vec3::new(xz.x, ground.height, xz.y);
                            if world.can_stand(feet, 0.3)
                                && !obstacles.iter().any(|b| b.blocks(feet))
                            {
                                self.position = feet;
                                self.motion = Motion::Recovering;
                                return;
                            }
                        }
                    }
                }
            }
            self.motion = Motion::Falling {
                origin,
                velocity: 0.,
                ticks: MAX_TICKS,
            };
            return;
        }
        self.motion = Motion::Falling {
            origin,
            velocity,
            ticks,
        };
        let steps = (velocity.abs() * dt / 0.1).ceil().max(1.) as usize;
        for _ in 0..steps {
            let before = self.position;
            let down = Vec3::Y * (velocity * dt / steps as f32);
            let mut candidate = world.slide_body(before, down, rules.one_sided);
            let support = world
                .ground(candidate.xz(), before.y + 0.01)
                .filter(|g| g.height >= candidate.y);
            if let Some(ground) = support {
                candidate.y = ground.height;
            }
            let fits = if rules.one_sided {
                world.can_step(before, candidate, 0.5)
            } else {
                world.can_stand(candidate, 0.3)
            };
            if fits && !obstacles.iter().any(|b| b.blocks(candidate)) {
                self.position = candidate;
                if support.is_some() {
                    self.motion = Motion::Grounded;
                    return;
                }
            }
        }
        // ENGINE: a body falling at full speed that did not move at all this
        // tick hangs on faces it cannot stand on (a slope steeper than
        // [`MIN_UP`] under an overhang, the crease at the foot of a steep
        // wall); every later tick would be the same until the bounded
        // recovery put it back. It settles on the walkable ground beside it
        // instead, as a fall that lands there.
        if rules.footing
            && velocity <= -rules.terminal
            && self.position.distance_squared(tick_start) < 1e-8
        {
            if let Some(feet) = Self::settle(world, self.position, obstacles) {
                self.position = feet;
                self.motion = Motion::Grounded;
            }
        }
    }

    /// The nearest standing pose on walkable ground within [`SETTLE_REACH`]
    /// of a body hanging at `at`: no more than a step above it and no more
    /// than [`SETTLE_DROP`] below, with nothing between them (a line at the body's
    /// lowest sphere across, and one down to the feet) and room to stand.
    fn settle(world: &CollisionWorld, at: Vec3, obstacles: &[BodyObstacle]) -> Option<Vec3> {
        const RINGS: usize = 16;
        const DIRECTIONS: usize = 16;
        for ring in 1..=RINGS {
            let reach = SETTLE_REACH * ring as f32 / RINGS as f32;
            for k in 0..DIRECTIONS {
                let angle = k as f32 * std::f32::consts::TAU / DIRECTIONS as f32;
                let xz = at.xz() + Vec2::new(angle.cos(), angle.sin()) * reach;
                let Some(ground) = world.ground(xz, at.y + STEP_HEIGHT) else {
                    continue;
                };
                if ground.height < at.y - SETTLE_DROP {
                    continue;
                }
                let feet = Vec3::new(xz.x, ground.height, xz.y);
                let across = Vec3::new(xz.x, at.y.max(feet.y) + 0.5, xz.y);
                if world
                    .segment_hit(at.with_y(at.y.max(feet.y)) + Vec3::Y * 0.5, across)
                    .is_some()
                    || world.segment_hit(across, feet + Vec3::Y * 0.05).is_some()
                    || !world.can_stand(feet, 0.3)
                    || obstacles.iter().any(|b| b.blocks(feet))
                {
                    continue;
                }
                return Some(feet);
            }
        }
        None
    }

    /// ENGINE: a grounded step that neither its own way nor one of the two
    /// axes takes slides along what is before it: the smallest turn to
    /// one side that is free, with the share of the step that goes that
    /// way; one that is as free on both sides is head-on and stops. The
    /// two axes alone hang on a wall that runs aslant and on one that bends
    /// inward by a hair, such as the ropes of a bridge.
    fn slide_along(
        &mut self,
        world: &CollisionWorld,
        step: Vec3,
        obstacles: &[BodyObstacle],
        rules: Rules,
    ) {
        // Walls only: whoever walks into a body stops there.
        if obstacles
            .iter()
            .any(|body| body.blocks(self.position + step))
        {
            return;
        }
        // Not out over a drop on the edge of the floor beside it.
        let footed = |at: Vec3| {
            world
                .walk_ground(at.xz(), at.y + PLAYER_STEP)
                .is_some_and(|g| at.y - g.height <= rules.glue)
                || world.planks(at.xz(), at.y, rules.glue).is_some()
        };
        for turn in 1..=7 {
            let [left, right] = [1., -1.].map(|side: f32| {
                let (sin, cos) = (side * turn as f32 * 10_f32.to_radians()).sin_cos();
                let way = Vec3::new(step.x * cos + step.z * sin, 0., step.z * cos - step.x * sin);
                let mut there = *self;
                (there.try_move_glued(world, way * cos, obstacles, 0.5, rules)
                    && footed(there.position))
                .then_some(there)
            });
            match (left, right) {
                // Head-on: only the last hair before the wall is free.
                (Some(_), Some(_)) => return,
                (Some(there), None) | (None, Some(there)) => {
                    *self = there;
                    return;
                }
                (None, None) => {}
            }
        }
    }

    fn try_walk_or_fall(
        &mut self,
        world: &CollisionWorld,
        delta: Vec3,
        obstacles: &[BodyObstacle],
        rules: Rules,
    ) -> bool {
        use crate::falling::Motion;
        let glue = rules.glue;
        if delta.length_squared() < 1e-12 {
            return false;
        }
        if self.motion == Motion::Grounded
            && self.try_move_glued(world, delta, obstacles, 0.5, rules)
        {
            return true;
        }
        let candidate = self.position + delta;
        if self.motion == Motion::Grounded
            && world
                .walk_ground(candidate.xz(), self.position.y + STEP_HEIGHT)
                .is_some_and(|g| self.position.y - g.height <= glue)
        {
            return false; // A blocked wall/step is not a takeoff.
        }
        // Nor is a gap between planks the body would be carried over, or
        // the foot of a tread whose edge carries it.
        if self.motion == Motion::Grounded
            && rules.footing
            && (world
                .planks(candidate.xz(), self.position.y, glue)
                .is_some()
                || world
                    .edge_toward(
                        candidate.with_y(self.position.y - glue),
                        self.position.y,
                        delta.xz(),
                    )
                    .is_some())
        {
            return false;
        }
        // Nor is a slope too steep to stand on that rises (or runs level)
        // ahead, such as a pit wall or hillside steeper than [`MIN_UP`] at
        // the edge of walkable ground: the original client treats a face
        // steeper than about 45 degrees as a wall, which pushes the body
        // back sideways and lifts it a fifth as much, so walking into one
        // is blocked. Without this the body stepped off the floor into the
        // crease below the slope, hung there and after ten seconds was
        // put back ("return to safe footing"), as testers met in
        // Gustaberg. A slope falling away ahead is still a takeoff.
        if self.motion == Motion::Grounded && rules.footing {
            let ceiling = self.position.y + STEP_HEIGHT;
            let steep = world.steep_floor(candidate.xz(), ceiling);
            if steep.is_some_and(|h| h >= self.position.y) {
                return false;
            }
        }
        let candidate = world.slide_body(self.position, delta, rules.one_sided);
        // The original client's ground check ([`CollisionWorld::ground_below`])
        // would undo the frame of a step off an edge over nothing; checked
        // here per step as well, so that a step along such an edge slides
        // along it like a wall (the engine's slide) instead of stopping.
        if candidate.y > self.position.y + 1e-5
            || (rules.footing && self.motion == Motion::Grounded && !world.ground_below(candidate))
            || !(if rules.one_sided {
                world.can_step(self.position, candidate, 0.5)
            } else {
                world.can_stand(candidate, 0.3)
            })
            || obstacles.iter().any(|b| b.blocks(candidate))
        {
            return false;
        }
        if candidate.distance_squared(self.position) < 1e-10 {
            return false;
        }
        if self.motion == Motion::Grounded {
            self.motion = Motion::Falling {
                origin: self.position,
                velocity: 0.,
                ticks: 0,
            };
        }
        self.position = candidate;
        true
    }

    /// Grounded NPC/navigation policy: paths never advertise unsupported drops.
    pub fn tick_grounded_with_obstacles(
        &mut self,
        world: &CollisionWorld,
        input: Vec2,
        camera_yaw: f32,
        dt: f32,
        obstacles: &[BodyObstacle],
    ) {
        self.tick_grounded_with_clearance(world, input, camera_yaw, dt, obstacles, 0.5);
    }
    /// Stepped battlefield actors use a wider torso clearance than ordinary bodies.
    pub(crate) fn tick_grounded_with_clearance(
        &mut self,
        world: &CollisionWorld,
        input: Vec2,
        camera_yaw: f32,
        dt: f32,
        obstacles: &[BodyObstacle],
        clearance: f32,
    ) {
        if !input.is_finite() || !dt.is_finite() || !camera_yaw.is_finite() || dt <= 0.0 {
            return;
        }
        let input = input.normalize_or_zero();
        let forward = Vec3::new(-camera_yaw.sin(), 0.0, -camera_yaw.cos());
        let right = Vec3::new(camera_yaw.cos(), 0.0, -camera_yaw.sin());
        let delta = (right * input.x + forward * input.y) * 4.0 * dt.min(0.1);
        if delta.length_squared() < 1e-10 {
            return;
        }
        self.heading = delta.x.atan2(delta.z);
        let steps = (delta.length() / 0.1).ceil().max(1.0) as usize;
        let step = delta / steps as f32;
        for _ in 0..steps {
            let before = self.position;
            if !self.try_move(world, step, obstacles, clearance) {
                self.try_move(world, Vec3::new(step.x, 0.0, 0.0), obstacles, clearance);
                self.try_move(world, Vec3::new(0.0, 0.0, step.z), obstacles, clearance);
            }
            self.distance_walked += self.position.distance(before);
        }
    }

    fn try_move(
        &mut self,
        world: &CollisionWorld,
        delta: Vec3,
        obstacles: &[BodyObstacle],
        clearance: f32,
    ) -> bool {
        self.try_move_glued(world, delta, obstacles, clearance, Rules::AUTHORED)
    }
    fn try_move_glued(
        &mut self,
        world: &CollisionWorld,
        delta: Vec3,
        obstacles: &[BodyObstacle],
        clearance: f32,
        rules: Rules,
    ) -> bool {
        let (glue, planks) = (rules.glue, rules.footing);
        if delta.length_squared() < 1e-12 {
            return false;
        }
        let candidate = self.position + delta;
        let feet = self.position.y;
        let step = if planks { PLAYER_STEP } else { STEP_HEIGHT };
        let Some(hit) = world
            .walk_ground(candidate.xz(), feet + step)
            .filter(|hit| feet - hit.height <= glue)
            .or_else(|| {
                planks
                    .then(|| world.planks(candidate.xz(), feet, glue))
                    .flatten()
            })
            .or_else(|| {
                // On the edge of the tread ahead, the floor before it a
                // step below: it goes on carrying the body.
                planks
                    .then(|| world.edge_toward(candidate.with_y(feet - glue), feet, delta.xz()))
                    .flatten()
                    .map(|height| GroundHit {
                        height,
                        normal: Vec3::Y,
                    })
            })
        else {
            return false;
        };
        let candidate = Vec3::new(candidate.x, hit.height, candidate.z);
        let from = self.position;
        let fits = |at: Vec3| {
            (if rules.one_sided {
                world.can_step(from, at, clearance)
            } else {
                world.can_stand_with_clearance(at, 0.3, clearance)
            }) && !obstacles.iter().any(|body| body.blocks(at))
        };
        let at = if fits(candidate) {
            candidate
        } else {
            // The edge of a plank or tread under the body's side carries it.
            let Some(edge) = planks
                .then(|| world.edge(candidate, feet))
                .flatten()
                .map(|height| candidate.with_y(height))
                .filter(|at| fits(*at))
            else {
                return false;
            };
            edge
        };
        self.position = at;
        true
    }
}

#[cfg(test)]
mod tests {
    /// Original client: a wall holds only from its front. Whoever stands
    /// inside a ring of walls that face outward (the rock in Davoi's river)
    /// walks or falls out of it, and nobody gets in; the authored rules hold
    /// on both sides.
    #[test]
    fn walls_hold_the_player_from_their_front_only() {
        let quad = |a: [f32; 3], b: [f32; 3], c: [f32; 3], d: [f32; 3]| [[a, b, c], [a, c, d]];
        let (s, h) = (2., 4.);
        let ring = [
            quad([s, 0., s], [s, 0., -s], [s, h, -s], [s, h, s]),
            quad([-s, 0., -s], [-s, 0., s], [-s, h, s], [-s, h, -s]),
            quad([-s, 0., s], [s, 0., s], [s, h, s], [-s, h, s]),
            quad([s, 0., -s], [-s, 0., -s], [-s, h, -s], [s, h, -s]),
        ];
        let floor = quad(
            [-20., 0., -20.],
            [-20., 0., 20.],
            [20., 0., 20.],
            [20., 0., -20.],
        );
        // A rock in the middle to drop off.
        let rock = quad([-1., 2., -1.], [-1., 2., 1.], [1., 2., 1.], [1., 2., -1.]);
        let world = CollisionWorld::new(ring.into_iter().chain([floor, rock]).flatten());
        for t in &world.triangles {
            if !t.walkable {
                let middle = (t.vertices[0] + t.vertices[1] + t.vertices[2]) / 3.;
                assert!(t.normal.dot(middle.with_y(0.)) > 0., "the ring faces out");
            }
        }
        let walk = |from: Vec3, yaw: f32, rules: Rules| {
            let mut player = Player::new(from);
            for _ in 0..120 {
                player.tick_with_rules(&world, Vec2::Y, (yaw, 1.), 1. / 60., &[], rules);
            }
            player
        };
        let away = |p: &Player| p.position.xz().abs().max_element();
        for k in 0..16 {
            let yaw = k as f32 * std::f32::consts::TAU / 16.;
            for start in [Vec3::new(0., 2., 0.), Vec3::ZERO] {
                let out = walk(start, yaw, Rules::ORIGINAL);
                assert!(away(&out) > 5., "{start} {yaw}: {}", out.position);
                assert_eq!(out.motion, crate::falling::Motion::Grounded);
            }
            assert!(away(&walk(Vec3::ZERO, yaw, Rules::AUTHORED)) < s);
            // A pet or an alter ego is held on both sides.
            assert!(away(&walk(Vec3::ZERO, yaw, Rules::FOLLOWER)) < s);
            // From ten metres out, back toward the middle.
            let from = Vec3::new(10. * yaw.sin(), 0., 10. * yaw.cos());
            let held = walk(from, yaw, Rules::ORIGINAL);
            assert!(away(&held) > s + 0.2, "{yaw}: {}", held.position);
        }
    }

    /// re896: the walkable extent covers the ground and leaves out a tiny
    /// stray floor far away; walls do not count.
    #[test]
    fn walkable_bounds_cover_the_ground_without_stray_floors() {
        let ground = [
            [[-100., 0., -50.], [-100., 0., 50.], [100., 0., -50.]],
            [[100., 0., -50.], [-100., 0., 50.], [100., 0., 50.]],
        ];
        let world = CollisionWorld::new(ground);
        assert_eq!(
            world.walkable_bounds(),
            Some((Vec2::new(-100., -50.), Vec2::new(100., 50.)))
        );
        let stray = [[2000., 0., 2000.], [2000., 0., 2001.], [2001., 0., 2000.]];
        let wall = [[0., 0., 900.], [0., 10., 900.], [10., 0., 900.]];
        let world = CollisionWorld::new(ground.into_iter().chain([stray, wall]));
        assert_eq!(
            world.walkable_bounds(),
            Some((Vec2::new(-100., -50.), Vec2::new(100., 50.)))
        );
        assert_eq!(CollisionWorld::new([wall]).walkable_bounds(), None);
    }

    #[test]
    fn mixed_endpoint_grid_boundaries_stop_without_overrun_and_keep_wall_hits() {
        let start = Vec3::new(-108., 1., -46.);
        let end = Vec3::new(-112., 1., -40.);
        let floor = CollisionWorld::new([
            [[-120., 0., -60.], [-100., 0., -30.], [-100., 0., -60.]],
            [[-120., 0., -60.], [-120., 0., -30.], [-100., 0., -30.]],
        ]);
        assert_eq!(floor.segment_hit(start, end), None);
        let wall = CollisionWorld::new([[[-110., 0., -50.], [-110., 4., -50.], [-110., 0., -35.]]]);
        assert!((wall.segment_hit(start, end).unwrap() - 0.5).abs() < 0.00001);
        assert_eq!(floor.segment_hit(end, start), None);
    }

    use super::*;

    /// Worlds alike in their triangles and rule share a fingerprint; a
    /// moved corner or the sloped-landing rule tells them apart.
    #[test]
    fn a_worlds_fingerprint_follows_its_floor_and_rule() {
        let floor = || {
            sloped_tread_stair()
                .into_iter()
                .chain([[[0., 0., 0.], [0., 0., 9.], [9., 0., 9.]]])
        };
        let print = CollisionWorld::new(floor()).fingerprint();
        assert_eq!(CollisionWorld::new(floor()).fingerprint(), print);
        let moved = floor().map(|mut t| {
            if t[0] == [0., 0., 0.] {
                t[2][1] = 0.001;
            }
            t
        });
        assert_ne!(CollisionWorld::new(moved).fingerprint(), print);
        assert_ne!(
            CollisionWorld::new_sloped_landings(floor()).fingerprint(),
            print
        );
    }
    fn riser_mesh(width: f32, rise: f32, upper: bool) -> Vec<[[f32; 3]; 3]> {
        let quad = |x0, y0, x1, y1| {
            [
                [[x0, y0, -2.], [x1, y1, 2.], [x1, y1, -2.]],
                [[x0, y0, -2.], [x0, y0, 2.], [x1, y1, 2.]],
            ]
        };
        let mut mesh = quad(-2., 0., 0., 0.).to_vec();
        mesh.extend(quad(0., 0., width, rise));
        if upper {
            mesh.extend(quad(width, rise, 2., rise));
        }
        mesh
    }
    /// Heavens Tower's Vestal Chamber stair foot, reduced: a lower floor at
    /// 0 to z 0.1255, a 0.25 m riser whose bottom edge sits 0.5 mm further
    /// out than its top (normal y about -0.002) and an upper tread at 0.25.
    /// `lower` sets how far the lower floor reaches back from the riser.
    fn leaning_riser(lower: f32, tread: bool, high: f32) -> CollisionWorld {
        let (bottom, top) = (0.1255, 0.125);
        let mut mesh = vec![
            [
                [-2., 0., bottom - lower],
                [2., 0., bottom],
                [2., 0., bottom - lower],
            ],
            [
                [-2., 0., bottom - lower],
                [-2., 0., bottom],
                [2., 0., bottom],
            ],
            [[-2., 0., bottom], [2., high, top], [2., 0., bottom]],
            [[-2., 0., bottom], [-2., high, top], [2., high, top]],
        ];
        if tread {
            mesh.push([[-2., high, top], [2., high, 2.], [2., high, top]]);
            mesh.push([[-2., high, top], [-2., high, 2.], [2., high, 2.]]);
        }
        CollisionWorld::new(mesh)
    }
    #[test]
    fn event_end_stand_treats_a_short_outward_leaning_riser_as_a_step_edge() {
        let feet = Vec3::new(0.484, 0., 0.01);
        let world = leaning_riser(4., true, 0.25);
        assert!(
            world.triangles.iter().all(|t| !t.step_riser),
            "the lean keeps the riser out of the step-riser rule"
        );
        // The strict body touches it, but as the front of a step (walkable
        // tread on top, within a step of the floor), not a wall.
        assert!(world.can_stand(feet, 0.3), "a step contact");
        assert!(world.can_stand_at_event_end(feet));
        // Without the tread it is a fin, which the strict body does not
        // pass but the event-end step-edge policy still does.
        let fin = leaning_riser(4., false, 0.25);
        assert!(!fin.can_stand(feet, 0.3), "the strict body touches it");
        assert!(fin.can_stand_at_event_end(feet));
        // A strictly standable pose stays standable.
        assert!(world.can_stand_at_event_end(Vec3::new(0., 0., -1.)));
        // A face taller than a step still blocks the body.
        let wall = leaning_riser(4., false, 0.8);
        assert!(!wall.can_stand_at_event_end(feet));
        // So does a step edge the player could not walk out of: a 5 cm
        // ledge above a 2 m drop, every first substep falling off it.
        let mut ledge = vec![
            [[-0.05, 0., -0.05], [0.05, 0., 0.05], [0.05, 0., -0.05]],
            [[-0.05, 0., -0.05], [-0.05, 0., 0.05], [0.05, 0., 0.05]],
            [[-2., 0., 0.1005], [2., 0.25, 0.1], [2., 0., 0.1005]],
            [[-2., 0., 0.1005], [-2., 0.25, 0.1], [2., 0.25, 0.1]],
        ];
        ledge.push([[-4., -2., -4.], [4., -2., 4.], [4., -2., -4.]]);
        ledge.push([[-4., -2., -4.], [-4., -2., 4.], [4., -2., 4.]]);
        let ledge = CollisionWorld::new(ledge);
        assert!(!ledge.can_stand(Vec3::ZERO, 0.3));
        assert!(!ledge.can_stand_at_event_end(Vec3::ZERO));
    }
    #[test]
    fn short_riser_walks_both_directions_and_stops_on_exact_support_at_multiple_strides() {
        for offset in [Vec3::ZERO, Vec3::new(4000., 12., -4000.)] {
            let world = CollisionWorld::new(
                riser_mesh(0.08, 0.2, true)
                    .into_iter()
                    .map(|t| t.map(|p| (Vec3::from(p) + offset).to_array())),
            );
            let stopped = offset + Vec3::new(0.04, 0.1, 0.);
            assert!(
                (world.ground(stopped.xz(), stopped.y + 0.01).unwrap().height - stopped.y).abs()
                    < 0.001
            );
            assert!(world.can_stand(stopped, 0.3));
            for dt in [0.00625, 1. / 60., 0.1] {
                let mut p = Player::new(offset + Vec3::new(-0.5, 0., 0.));
                for _ in 0..(0.5 / dt) as usize {
                    p.tick(&world, Vec2::X, 0., dt);
                    assert_eq!(p.motion, crate::falling::Motion::Grounded);
                    assert!(
                        (world
                            .ground(p.position.xz(), p.position.y + 0.01)
                            .unwrap()
                            .height
                            - p.position.y)
                            .abs()
                            < 0.001
                    );
                }
                assert!(p.position.x > offset.x + 0.9);
                assert!((p.position.y - offset.y - 0.2).abs() < 0.001);
                for _ in 0..(0.5 / dt) as usize {
                    p.tick(&world, Vec2::NEG_X, 0., dt);
                    assert_eq!(p.motion, crate::falling::Motion::Grounded);
                }
                assert!(p.position.distance(offset + Vec3::new(-0.5, 0., 0.)) < 0.01);
            }
        }
    }
    #[test]
    fn shared_edge_riser_checks_landings_away_from_the_overlapping_edge() {
        let quad = |x0, y0, x1, y1| {
            [
                [[x0, y0, -2.], [x1, y1, 2.], [x1, y1, -2.]],
                [[x0, y0, -2.], [x0, y0, 2.], [x1, y1, 2.]],
            ]
        };
        let mut triangles = quad(-2., 0., 0.08, 0.).to_vec();
        triangles.extend([
            [[0.08, 0., -2.], [0.08, 0.25, 2.], [0.08, 0.25, -2.]],
            [[0.08, 0., -2.], [0.08, 0., 2.], [0.08, 0.25, 2.]],
        ]);
        triangles.extend(quad(0.08, 0.25, 2., 0.25));
        let world = CollisionWorld::new(triangles);
        for (start, direction, expected) in [
            (Vec3::new(-0.5, 0., 0.), Vec2::X, 0.25),
            (Vec3::new(0.5, 0.25, 0.), Vec2::NEG_X, 0.),
        ] {
            let mut player = Player::new(start);
            for _ in 0..30 {
                player.tick(&world, direction, 0., 1. / 60.);
            }
            assert_eq!(player.motion, crate::falling::Motion::Grounded);
            if direction == Vec2::X {
                assert!(player.position.x > start.x + 0.5);
            } else {
                assert!(player.position.x < start.x - 0.5);
            }
            assert!((player.position.y - expected).abs() < 0.001);
        }
    }
    /// Nashmau's stair (28D2): 1/3 m risers between treads that rise 0.02 m
    /// over their 0.667 m depth, the last riser sunk 0.02 m under the end of
    /// the last tread.
    fn sloped_tread_stair() -> Vec<[[f32; 3]; 3]> {
        let quad = |x0: f32, y0: f32, x1: f32, y1: f32| {
            [
                [[x0, y0, -2.], [x1, y1, 2.], [x1, y1, -2.]],
                [[x0, y0, -2.], [x0, y0, 2.], [x1, y1, 2.]],
            ]
        };
        let riser = |x: f32, bottom: f32, top: f32| {
            [
                [[x, bottom, -2.], [x, top, -2.], [x, top, 2.]],
                [[x, bottom, -2.], [x, top, 2.], [x, bottom, 2.]],
            ]
        };
        let mut triangles = quad(-1., 0., 1., 0.).to_vec();
        let mut bottom = 0.;
        let mut x = -1.;
        for k in 0..3 {
            let top = (k + 1) as f32 / 3.;
            triangles.extend(riser(x, bottom, top));
            triangles.extend(quad(x - 0.667, top + 0.02, x, top));
            x -= 0.667;
            bottom = top + 0.02;
        }
        triangles.extend(riser(x, 1., 4. / 3.));
        triangles.extend(quad(x - 4., 4. / 3., x, 4. / 3.));
        triangles
    }
    #[test]
    fn sloped_tread_stairs_climb_only_under_landing_rule_two() {
        let climb = |world: &CollisionWorld| {
            let mut p = Player::new(Vec3::new(0.5, 0., 0.));
            for _ in 0..75 {
                p.tick(world, Vec2::NEG_X, 0., 1. / 60.);
            }
            assert_eq!(p.motion, crate::falling::Motion::Grounded);
            p.position
        };
        let level = CollisionWorld::new(sloped_tread_stair());
        let sloped = CollisionWorld::new_sloped_landings(sloped_tread_stair());
        assert!(!level.sloped_landings() && sloped.sloped_landings());
        // Rule 1: the first riser's upper landing is 0.0015 m off at the
        // probe, so the riser is not a step riser; the body still climbs it
        // as the front of a step (`CollisionWorld::step_contact`).
        let top = climb(&level);
        assert!((top.y - 4. / 3.).abs() < 0.001 && top.x < -3.1, "{top:?}");
        let top = climb(&sloped);
        assert!((top.y - 4. / 3.).abs() < 0.001 && top.x < -3.1, "{top:?}");
        // And back down.
        let mut p = Player::new(top);
        for _ in 0..75 {
            p.tick(&sloped, Vec2::X, 0., 1. / 60.);
        }
        assert!(p.position.y.abs() < 0.001 && p.position.x > -1., "{p:?}");
        // Rule 2 only adds steps; every other mesh in this module keeps its
        // rule-1 classification under rule 2 or gains steps only.
        for mesh in [
            sloped_tread_stair(),
            riser_mesh(0., 0.5, true),
            riser_mesh(0.2, 0.25, true),
        ] {
            let one = CollisionWorld::new(mesh.clone()).step_risers();
            let two = CollisionWorld::new_sloped_landings(mesh).step_risers();
            assert!(one.iter().all(|i| two.contains(i)));
        }
        assert_eq!(sloped.step_risers().len(), 8);
        assert!(level.step_risers().len() < 8);
    }
    #[test]
    fn landing_rule_two_applies_only_to_its_admitted_scenes() {
        assert_eq!(
            SLOPED_LANDING_SCENES,
            &[
                crate::landscapes::MONARCH_LINN_SCENE,
                crate::landscapes::NASHMAU_SCENE,
                crate::landscapes::MAMOOL_JA_TRAINING_GROUNDS_SCENE,
                crate::landscapes::PERIQIA_SCENE,
                crate::landscapes::LEUJAOAM_SANCTUM_SCENE
            ]
        );
        for scene in SLOPED_LANDING_SCENES {
            let admitted = CollisionWorld::new(sloped_tread_stair()).for_scene(*scene);
            assert!(admitted.sloped_landings());
            assert_eq!(admitted.step_risers().len(), 8);
        }
        for scene in [
            crate::landscapes::CAEDARVA_MIRE_SCENE,
            crate::landscapes::AHT_URHGAN_WHITEGATE_SCENE,
            0,
        ] {
            let other = CollisionWorld::new(sloped_tread_stair()).for_scene(scene);
            assert!(!other.sloped_landings());
            assert_eq!(
                other.step_risers(),
                CollisionWorld::new(sloped_tread_stair()).step_risers()
            );
        }
    }
    #[test]
    fn outer_horutoto_sloped_risers_are_limited_to_mission_stairs() {
        let translated = |x: f32, z: f32| {
            sloped_tread_stair()
                .into_iter()
                .map(|tri| tri.map(|p| [p[0] + x, p[1], p[2] + z]))
                .collect::<Vec<_>>()
        };
        let mission = translated(499.992, -574.995);
        let rule1 = CollisionWorld::new(mission.clone()).step_risers();
        let admitted = CollisionWorld::new(mission.clone())
            .for_scene(crate::landscapes::OUTER_HORUTOTO_RUINS_SCENE)
            .step_risers();
        assert!(admitted.len() > rule1.len());
        assert_eq!(
            admitted,
            CollisionWorld::new_sloped_landings(mission).step_risers()
        );
        let outside = translated(400., -575.);
        assert_eq!(
            CollisionWorld::new(outside.clone())
                .for_scene(crate::landscapes::OUTER_HORUTOTO_RUINS_SCENE)
                .step_risers(),
            CollisionWorld::new(outside).step_risers()
        );
        let other_scene = translated(499.992, -574.995);
        assert_eq!(
            CollisionWorld::new(other_scene.clone())
                .for_scene(1)
                .step_risers(),
            CollisionWorld::new(other_scene).step_risers()
        );
    }
    /// A rope bridge: planks 0.3 m wide with open gaps between them, sagging
    /// in the middle, over a gorge. The body walks from bank to bank without
    /// falling and stands anywhere on it; a gap as wide as the body stays one.
    #[test]
    fn the_player_walks_over_the_gaps_of_a_plank_bridge() {
        let quad = |x: f32, z0: f32, z1: f32, y0: f32, y1: f32| {
            [
                [[-x, y0, z0], [x, y1, z1], [x, y0, z0]],
                [[-x, y0, z0], [-x, y1, z1], [x, y1, z1]],
            ]
        };
        let bridge = |gap: f32| {
            let sag = |z: f32| -1.5 * (z / 12. * std::f32::consts::PI).sin();
            let planks = (0..)
                .map(|k| k as f32 * (0.3 + gap))
                .take_while(|z| *z < 12.)
                .map(|z| quad(1., z, z + 0.3, sag(z + 0.15), sag(z + 0.15)));
            let banks = [
                quad(5., -5., 0., 0., 0.),
                quad(5., 12., 20., 0., 0.),
                quad(50., -50., 50., -12., -12.),
            ];
            CollisionWorld::new(planks.chain(banks).flatten())
        };
        for gap in [0.1, 0.25, 0.4, 0.55] {
            let world = bridge(gap);
            let mut p = Player::new(Vec3::new(0., 0., -1.));
            for tick in 0..240 {
                p.tick_with_rules(
                    &world,
                    Vec2::new(0., 1.),
                    (std::f32::consts::PI, 1.),
                    1. / 60.,
                    &[],
                    Rules::ORIGINAL,
                );
                assert!(!p.motion.airborne(), "gap {gap}, tick {tick}: {p:?}");
                assert!(world.carries(p.position), "gap {gap}: {p:?}");
            }
            assert!(p.position.z > 13., "gap {gap}: {p:?}");
        }
        let world = bridge(0.9);
        let mut p = Player::new(Vec3::new(0., 0., -1.));
        for _ in 0..240 {
            p.tick_with_rules(
                &world,
                Vec2::new(0., 1.),
                (std::f32::consts::PI, 1.),
                1. / 60.,
                &[],
                Rules::ORIGINAL,
            );
        }
        assert!(p.position.y < -2., "{p:?}");
    }
    /// Stairs whose risers are a hair over half a metre are climbed; a ledge
    /// clearly higher still stops the body.
    #[test]
    fn the_player_climbs_stairs_a_hair_over_a_step_high() {
        let tread = |z: f32, y: f32, depth: f32| {
            [
                [[-2., y, z], [2., y, z + depth], [2., y, z]],
                [[-2., y, z], [-2., y, z + depth], [2., y, z + depth]],
            ]
        };
        let riser = |z: f32, low: f32, high: f32| {
            [
                [[-2., low, z], [2., high, z], [2., low, z]],
                [[-2., low, z], [-2., high, z], [2., high, z]],
            ]
        };
        for (rise, climbs) in [(0.51, true), (0.7, false)] {
            let stairs = (1..=4).flat_map(|k| {
                let (z, y) = (k as f32, k as f32 * rise);
                let depth = if k == 4 { 5. } else { 1. };
                tread(z, y, depth).into_iter().chain(riser(z, y - rise, y))
            });
            let world = CollisionWorld::new(tread(-5., 0., 6.).into_iter().chain(stairs));
            let mut p = Player::new(Vec3::new(1., 0., -1.));
            for _ in 0..120 {
                p.tick_with_rules(
                    &world,
                    Vec2::new(0.3, 1.),
                    (std::f32::consts::PI, 1.),
                    1. / 60.,
                    &[],
                    Rules::ORIGINAL,
                );
            }
            let top = (p.position.y - 4. * rise).abs() < 0.01;
            assert_eq!(top, climbs, "rise {rise}: {p:?}");
        }
    }
    #[test]
    fn four_short_stair_risers_walk_from_a_lower_floor_to_an_upper_landing() {
        let flat = |x0, y, x1| {
            [
                [[x0, y, -2.], [x1, y, 2.], [x1, y, -2.]],
                [[x0, y, -2.], [x0, y, 2.], [x1, y, 2.]],
            ]
        };
        let mut triangles = flat(4., 0., 6.).to_vec();
        for i in 0..4 {
            let x0 = 4. - i as f32;
            let x1 = x0 - 1.;
            let y = (i + 1) as f32 * 0.5;
            triangles.extend(flat(x1, y, x0));
            triangles.extend([
                [[x0, y - 0.5, -2.], [x0, y, -2.], [x0, y, 2.]],
                [[x0, y - 0.5, -2.], [x0, y, 2.], [x0, y - 0.5, 2.]],
            ]);
        }
        triangles.extend(flat(-2., 2., 0.));
        let world = CollisionWorld::new(triangles);
        let mut player = Player::new(Vec3::new(3.5, 0.5, 0.));
        for _ in 0..60 {
            player.tick(&world, Vec2::NEG_X, 0., 1. / 60.);
        }
        assert_eq!(player.motion, crate::falling::Motion::Grounded);
        assert!(player.position.x < -0.4, "stalled at {:?}", player.position);
        assert!((player.position.y - 2.).abs() < 0.001);
    }
    #[test]
    fn vertical_stairs_walk_both_directions_but_high_and_unsupported_faces_block() {
        // The original client steps up anything up to 0.5.
        for rise in [0.25, 0.5] {
            for dt in [0.00625, 1. / 60., 0.1] {
                let world = CollisionWorld::new(riser_mesh(0., rise, true));
                let mut p = Player::new(Vec3::new(-0.5, 0., 0.));
                for _ in 0..(0.4 / dt) as usize {
                    p.tick(&world, Vec2::X, 0., dt);
                }
                assert!(p.position.x > 0.8, "ascending {rise}: {:?}", p.position);
                assert!((p.position.y - rise).abs() < 0.001);
                for _ in 0..(0.4 / dt) as usize {
                    p.tick(&world, Vec2::NEG_X, 0., dt);
                }
                assert!(p.position.distance(Vec3::new(-0.5, 0., 0.)) < 0.01);
                assert_eq!(p.motion, crate::falling::Motion::Grounded);
            }
        }
        for (rise, upper) in [(0.6, true), (0.8, true), (0.5, false)] {
            let world = CollisionWorld::new(riser_mesh(0., rise, upper));
            let mut p = Player::new(Vec3::new(-0.5, 0., 0.));
            for _ in 0..60 {
                p.tick(&world, Vec2::X, 0., 1. / 60.);
            }
            assert!(p.position.x < 0.);
        }
    }
    /// A floor at 0 under a stair of 0.1 m thick slabs (each `rise` above
    /// the last, 0.5 m deep, floating over the floor) and a landing at the
    /// top: no riser has a landing at its bottom edge.
    fn open_riser_stair(rise: f32, steps: usize) -> Vec<[[f32; 3]; 3]> {
        let quad = |a: [f32; 3], b: [f32; 3], c: [f32; 3], d: [f32; 3]| [[a, b, c], [a, c, d]];
        let (z0, z1) = (-1.5, 1.5);
        let mut t = Vec::new();
        t.extend(quad(
            [-3., 0., z0],
            [-3., 0., z1],
            [8., 0., z1],
            [8., 0., z0],
        ));
        for k in 1..=steps {
            let (x0, x1) = ((k - 1) as f32 * 0.5, k as f32 * 0.5);
            let (top, bottom) = (rise * k as f32, rise * k as f32 - 0.1);
            t.extend(quad(
                [x0, top, z0],
                [x0, top, z1],
                [x1, top, z1],
                [x1, top, z0],
            ));
            t.extend(quad(
                [x0, bottom, z0],
                [x1, bottom, z0],
                [x1, bottom, z1],
                [x0, bottom, z1],
            ));
            t.extend(quad(
                [x0, bottom, z0],
                [x0, bottom, z1],
                [x0, top, z1],
                [x0, top, z0],
            ));
            t.extend(quad(
                [x1, bottom, z0],
                [x1, top, z0],
                [x1, top, z1],
                [x1, bottom, z1],
            ));
        }
        let (x, y) = (steps as f32 * 0.5, rise * steps as f32);
        t.extend(quad([x, y, z0], [x, y, z1], [12., y, z1], [12., y, z0]));
        t
    }

    #[test]
    fn open_riser_stairs_climb_and_descend_but_high_slabs_block() {
        for dt in [0.00625, 1. / 60., 0.1] {
            let world = CollisionWorld::new(open_riser_stair(0.29, 8));
            let start = Vec3::new(-1., 0., 0.);
            assert!(world.can_stand(start, 0.3));
            let mut p = Player::new(start);
            for _ in 0..(2. / dt) as usize {
                p.tick(&world, Vec2::X, 0., dt);
            }
            assert!(p.position.x > 5., "ascending: {:?}", p.position);
            assert!((p.position.y - 0.29 * 8.).abs() < 0.001);
            assert_eq!(p.motion, crate::falling::Motion::Grounded);
            for _ in 0..(2. / dt) as usize {
                p.tick(&world, Vec2::NEG_X, 0., dt);
            }
            assert!(p.position.x < -0.5, "descending: {:?}", p.position);
            assert!(p.position.y.abs() < 0.001);
        }
        // Each pose on the stair is a standing pose (saves restore there).
        let world = CollisionWorld::new(open_riser_stair(0.29, 8));
        for k in 1..=8 {
            let x = k as f32 * 0.5 - 0.25;
            let g = world
                .ground(Vec2::new(x, 0.), 0.29 * k as f32 + 0.1)
                .unwrap();
            assert!(world.can_stand(Vec3::new(x, g.height, 0.), 0.3), "step {k}");
        }
        // A slab higher than a step stays solid, and so does a low face with
        // no walkable ground on top of it.
        let world = CollisionWorld::new(open_riser_stair(0.6, 4));
        let mut p = Player::new(Vec3::new(-1., 0., 0.));
        for _ in 0..120 {
            p.tick(&world, Vec2::X, 0., 1. / 60.);
        }
        assert!(p.position.x < 0., "{:?}", p.position);
        let mut fin = open_riser_stair(0.29, 0);
        fin.push([[1., 0., -1.5], [1., 0.4, -1.5], [1., 0.4, 1.5]]);
        fin.push([[1., 0., -1.5], [1., 0.4, 1.5], [1., 0., 1.5]]);
        let world = CollisionWorld::new(fin);
        let mut p = Player::new(Vec3::new(0., 0., 0.));
        for _ in 0..120 {
            p.tick(&world, Vec2::X, 0., 1. / 60.);
        }
        assert!(p.position.x < 1., "{:?}", p.position);
    }

    fn quad(a: [f32; 3], b: [f32; 3], c: [f32; 3], d: [f32; 3]) -> [[[f32; 3]; 3]; 2] {
        [[a, b, c], [a, c, d]]
    }

    /// A floor at 0 running on under a solid block stair: each step a
    /// block `rise` above the last and `depth` deep, its riser sunk `sink`
    /// under the tread before it (so no riser has a level landing at its
    /// foot) and its sides reaching 0.5 under the floor; a landing at the
    /// top.
    fn block_stair(rise: f32, depth: f32, steps: usize, sink: f32) -> Vec<[[f32; 3]; 3]> {
        let (z0, z1) = (-1.5, 1.5);
        let mut t = Vec::new();
        t.extend(quad(
            [-3., 0., z0],
            [-3., 0., z1],
            [12., 0., z1],
            [12., 0., z0],
        ));
        for k in 1..=steps {
            let (x0, x1) = ((k - 1) as f32 * depth, k as f32 * depth);
            let (top, foot) = (rise * k as f32, rise * (k - 1) as f32 - sink);
            t.extend(quad(
                [x0, top, z0],
                [x0, top, z1],
                [x1, top, z1],
                [x1, top, z0],
            ));
            t.extend(quad(
                [x0, foot, z0],
                [x0, foot, z1],
                [x0, top, z1],
                [x0, top, z0],
            ));
            for z in [z0, z1] {
                t.extend(quad(
                    [x0, -0.5, z],
                    [x1, -0.5, z],
                    [x1, top, z],
                    [x0, top, z],
                ));
            }
        }
        let (x, y) = (steps as f32 * depth, rise * steps as f32);
        t.extend(quad([x, y, z0], [x, y, z1], [12., y, z1], [12., y, z0]));
        t
    }

    fn walk(world: &CollisionWorld, from: Vec3, input: Vec2, seconds: f32, dt: f32) -> Player {
        let mut p = Player::new(from);
        for _ in 0..(seconds / dt) as usize {
            p.tick(world, input, 0., dt);
        }
        p
    }

    /// ENGINE step contacts: the block stairs of Bastok Markets (risers
    /// sunk a few millimetres under the tread before them, and a flight
    /// whose 0.29 m treads are shallower than the body, so the next riser
    /// is within its reach), a riser on a sloped landing and a steep riser
    /// wider than the riser rules allow all climb and descend at three
    /// frame lengths, and every tread is a standing pose.
    #[test]
    fn block_stairs_and_risers_on_sloped_landings_climb_and_descend() {
        let sloped_landing = {
            // The floor falls 0.07 m per metre towards the riser.
            let mut t = quad(
                [-3., 0.21, -1.5],
                [-3., 0.21, 1.5],
                [0., 0., 1.5],
                [0., 0., -1.5],
            )
            .to_vec();
            t.extend(quad(
                [0., 0., -1.5],
                [0., 0., 1.5],
                [0., 0.3, 1.5],
                [0., 0.3, -1.5],
            ));
            t.extend(quad(
                [0., 0.3, -1.5],
                [0., 0.3, 1.5],
                [12., 0.3, 1.5],
                [12., 0.3, -1.5],
            ));
            t
        };
        let wide_riser = {
            // 0.45 m up over 0.35 m: too steep to walk, wider than a riser.
            let mut t = quad(
                [-3., 0., -1.5],
                [-3., 0., 1.5],
                [12., 0., 1.5],
                [12., 0., -1.5],
            )
            .to_vec();
            t.extend(quad(
                [0., 0., -1.5],
                [0., 0., 1.5],
                [0.35, 0.45, 1.5],
                [0.35, 0.45, -1.5],
            ));
            t.extend(quad(
                [0.35, 0.45, -1.5],
                [0.35, 0.45, 1.5],
                [12., 0.45, 1.5],
                [12., 0.45, -1.5],
            ));
            t
        };
        let cases = [
            ("block", block_stair(0.2, 0.5, 6, 0.009), 1.2, -1.),
            (
                "shallow",
                block_stair(0.286, 0.29, 8, 0.009),
                0.286 * 8.,
                -1.,
            ),
            ("thick", block_stair(0.45, 0.6, 4, 0.02), 1.8, -1.),
            ("sloped landing", sloped_landing, 0.3, -1.5),
            ("wide riser", wide_riser, 0.45, -1.),
        ];
        for (name, mesh, top, start_x) in cases {
            let world = CollisionWorld::new(mesh);
            assert!(
                world.step_risers().is_empty(),
                "{name}: a riser rule applies"
            );
            let start = Vec3::new(
                start_x,
                world.ground(Vec2::new(start_x, 0.), 1.).unwrap().height,
                0.,
            );
            assert!(world.can_stand(start, 0.3), "{name}");
            for dt in [0.00625, 1. / 60., 0.1] {
                let p = walk(&world, start, Vec2::X, 2.5, dt);
                assert!(
                    p.position.x > 5.,
                    "{name} ascending at {dt}: {:?}",
                    p.position
                );
                assert!(
                    (p.position.y - top).abs() < 0.001,
                    "{name}: {:?}",
                    p.position
                );
                assert_eq!(p.motion, crate::falling::Motion::Grounded);
                let p = walk(&world, p.position, Vec2::NEG_X, 2.5, dt);
                assert!(
                    p.position.x < start_x + 0.5,
                    "{name} descending at {dt}: {:?}",
                    p.position
                );
                assert_eq!(p.motion, crate::falling::Motion::Grounded);
            }
            for i in 0..40 {
                let x = start_x + i as f32 * 0.15;
                let g = world.ground(Vec2::new(x, 0.), top + 0.1).unwrap();
                assert!(
                    world.can_stand(Vec3::new(x, g.height, 0.), 0.3),
                    "{name} at {x}"
                );
            }
        }
    }

    /// The step contacts open nothing a step does not reach: a block ledge
    /// taller than a step, a wall built of short bands, a wall behind a
    /// low plinth and a hillside behind a short steep lip (its slope too
    /// steep for a tread) still stop the body.
    #[test]
    fn ledges_banded_walls_and_steep_hillsides_still_block() {
        let floor = || {
            quad(
                [-3., 0., -1.5],
                [-3., 0., 1.5],
                [12., 0., 1.5],
                [12., 0., -1.5],
            )
        };
        let ledge = block_stair(0.6, 0.5, 4, 0.);
        let mut banded = floor().to_vec();
        for k in 0..5 {
            let (lo, hi) = (k as f32 * 0.4, (k + 1) as f32 * 0.4);
            banded.extend(quad(
                [1., lo, -1.5],
                [1., lo, 1.5],
                [1., hi, 1.5],
                [1., hi, -1.5],
            ));
        }
        let mut plinth = floor().to_vec();
        plinth.extend(quad(
            [0.7, 0., -1.5],
            [0.7, 0., 1.5],
            [0.7, 0.3, 1.5],
            [0.7, 0.3, -1.5],
        ));
        plinth.extend(quad(
            [0.7, 0.3, -1.5],
            [0.7, 0.3, 1.5],
            [1., 0.3, 1.5],
            [1., 0.3, -1.5],
        ));
        plinth.extend(quad(
            [1., 0.3, -1.5],
            [1., 0.3, 1.5],
            [1., 3., 1.5],
            [1., 3., -1.5],
        ));
        let mut hillside = floor().to_vec();
        hillside.extend(quad(
            [1., 0., -1.5],
            [1., 0., 1.5],
            [1.1, 0.3, 1.5],
            [1.1, 0.3, -1.5],
        ));
        // Walkable by the slope limit (about 46 degrees), not a tread.
        hillside.extend(quad(
            [1.1, 0.3, -1.5],
            [1.1, 0.3, 1.5],
            [4.1, 3.4, 1.5],
            [4.1, 3.4, -1.5],
        ));
        // Where each face starts.
        for (name, mesh, face) in [
            ("ledge", ledge, 0.),
            ("banded wall", banded, 1.),
            ("plinth", plinth, 1.),
            ("hillside", hillside, 1.),
        ] {
            let world = CollisionWorld::new(mesh);
            for dt in [0.00625, 1. / 60., 0.1] {
                let p = walk(&world, Vec3::new(-1., 0., 0.), Vec2::X, 2., dt);
                assert!(
                    p.position.x < face - 0.1,
                    "{name} at {dt}: {:?}",
                    p.position
                );
                assert!(p.position.y < 0.31, "{name} at {dt}: {:?}", p.position);
            }
        }
    }

    #[test]
    fn grounded_checkpoint_on_short_riser_restores_exactly_and_rejects_floating_pose() {
        use crate::authority::{Authority, Checkpoint, CheckpointData};
        let world = || {
            CollisionWorld::new(riser_mesh(0.08, 0.2, true).into_iter().map(|t| {
                t.map(|[x, y, z]| {
                    [
                        if x == -2. {
                            -50.
                        } else if x == 2. {
                            50.
                        } else {
                            x
                        },
                        y,
                        z * 25.,
                    ]
                })
            }))
        };
        let mut host = Authority::new(world(), Vec2::new(-25., 0.)).unwrap();
        let stopped = Vec3::new(0.04, 0.1, 0.);
        let saved = Checkpoint::new(CheckpointData {
            position: stopped,
            ..host.checkpoint().data().clone()
        });
        host.restore(saved.clone()).unwrap();
        let mut restarted = Authority::new(world(), Vec2::new(-25., 0.)).unwrap();
        restarted.restore(saved.clone()).unwrap();
        assert_eq!(restarted.checkpoint(), saved);
        assert!(restarted
            .restore(Checkpoint::new(CheckpointData {
                position: stopped + Vec3::Y,
                ..saved.data().clone()
            }))
            .is_err());
        assert_eq!(restarted.checkpoint(), saved);
    }
    #[test]
    fn riser_classification_does_not_promote_cliffs_long_slopes_or_unattached_faces() {
        for (width, rise, upper) in [(0.08, 0.8, true), (1., 2., true), (0.08, 0.2, false)] {
            let world = CollisionWorld::new(riser_mesh(width, rise, upper));
            assert!(world
                .ground(Vec2::new(width * 0.5, 0.), rise + 1.)
                .is_none());
        }
        let mut subdivided = Vec::new();
        for i in 0..8 {
            subdivided.extend(
                riser_mesh(0.08, 0.2, false)[2..]
                    .iter()
                    .map(|t| t.map(|[x, y, z]| [x + i as f32 * 0.08, y + i as f32 * 0.2, z])),
            );
        }
        subdivided.extend(riser_mesh(0.08, 1.6, true)[..2].iter().copied());
        subdivided.extend([
            [[0.64, 1.6, -2.], [2., 1.6, 2.], [2., 1.6, -2.]],
            [[0.64, 1.6, -2.], [0.64, 1.6, 2.], [2., 1.6, 2.]],
        ]);
        let world = CollisionWorld::new(subdivided);
        for i in 0..8 {
            assert!(world
                .ground(Vec2::new((i as f32 + 0.5) * 0.08, 0.), 2.)
                .is_none());
        }
        let world = CollisionWorld::new([
            [[-2., 0., -2.], [0., 0., 2.], [0., 0., -2.]],
            [[-2., 0., -2.], [-2., 0., 2.], [0., 0., 2.]],
            [[0.08, 0.2, -2.], [2., 0.2, 2.], [2., 0.2, -2.]],
            [[0.08, 0.2, -2.], [0.08, 0.2, 2.], [2., 0.2, 2.]],
        ]);
        assert!(world.ground(Vec2::new(0.04, 0.), 1.).is_none());
        let world = CollisionWorld::new(riser_mesh(0.08, 0.2, true));
        let body = BodyObstacle {
            feet: Vec3::new(0.6, 0.2, 0.),
            radius: 0.3,
            height: 1.8,
        };
        let mut p = Player::new(Vec3::new(-0.5, 0., 0.));
        for _ in 0..120 {
            p.tick_with_obstacles(&world, Vec2::X, 0., 1. / 60., &[body]);
        }
        assert!(!body.blocks(p.position));
        assert_eq!(p.motion, crate::falling::Motion::Grounded);
        assert!(p.position.x < 0.1);
    }
    fn drop_world(lower: bool) -> CollisionWorld {
        let mut triangles = vec![
            [[-4., 0., -4.], [-4., 0., 4.], [0., 0., -4.]],
            [[0., 0., -4.], [-4., 0., 4.], [0., 0., 4.]],
        ];
        if lower {
            triangles.extend([
                [[0., -4., -4.], [0., -4., 4.], [12., -4., -4.]],
                [[12., -4., -4.], [0., -4., 4.], [12., -4., 4.]],
            ]);
        }
        CollisionWorld::new(triangles)
    }
    #[test]
    fn walking_leaves_a_ledge_gravity_continues_without_input_and_lands() {
        use crate::falling::Motion;
        let world = drop_world(true);
        let mut player = Player::new(Vec3::new(-0.4, 0., 0.));
        for _ in 0..8 {
            player.tick(&world, Vec2::X, 0., 1. / 60.);
        }
        assert!(player.motion.airborne());
        assert!(player.position.y < 0. && player.position.y > -1.);
        let suspended = player;
        player.tick(&world, Vec2::NAN, 0., 1. / 60.);
        assert_eq!(player.position, suspended.position);
        assert_eq!(player.motion, suspended.motion);
        for _ in 0..120 {
            player.tick(&world, Vec2::ZERO, 0., 1. / 60.);
        }
        assert_eq!(player.motion, Motion::Grounded);
        assert_eq!(player.position.y, -4.);
        assert!(world.can_stand(player.position, 0.3));
        assert!(
            player.distance_walked < 1.,
            "gravity must not count as walking"
        );
        assert!(Motion::decode(&suspended.motion.encode(), suspended.position).is_ok());
    }
    #[test]
    fn missing_floor_recovers_to_support_and_held_input_cannot_repeat_the_fall() {
        use crate::falling::Motion;
        let world = drop_world(false);
        let mut player = Player::new(Vec3::new(-0.4, 0., 0.));
        for _ in 0..400 {
            player.tick(&world, Vec2::X, 0., 1. / 60.);
            if player.motion == Motion::Recovering {
                break;
            }
        }
        assert_eq!(player.motion, Motion::Recovering);
        assert_eq!(player.position.y, 0.);
        let recovered = player;
        for _ in 0..60 {
            player.tick(&world, Vec2::X, 0., 1. / 60.);
        }
        assert_eq!(player.position, recovered.position);
        assert_eq!(player.distance_walked, recovered.distance_walked);
        player.tick(&world, Vec2::ZERO, 0., 1. / 60.);
        assert_eq!(player.motion, Motion::Grounded);
        player.tick(&world, -Vec2::X, 0., 1. / 60.);
        assert!(player.position.x < recovered.position.x);
    }
    #[test]
    fn terminal_speed_fall_sweeps_thin_walls_floors_and_actor_bodies() {
        use crate::falling::Motion;
        let mut world = drop_world(true);
        world = CollisionWorld::new(
            world
                .triangles
                .iter()
                .map(|t| t.vertices.map(|v| v.to_array()))
                .chain([
                    [[1., -8., -4.], [1., 4., -4.], [1., -8., 4.]],
                    [[1., -8., 4.], [1., 4., -4.], [1., 4., 4.]],
                ]),
        );
        let mut player = Player::new(Vec3::new(0.5, -1., 0.));
        player.motion = Motion::Falling {
            origin: Vec3::new(-0.4, 0., 0.),
            velocity: -32.,
            ticks: 90,
        };
        player.tick(&world, Vec2::X, 0., 0.1);
        assert!(
            player.position.x <= 0.701,
            "thin wall was crossed: {:?}",
            player.position
        );
        assert_eq!(player.position.y, -4.);
        assert_eq!(player.motion, Motion::Grounded);
        let body = BodyObstacle {
            feet: Vec3::new(0.5, -4., 0.),
            radius: 0.4,
            height: 1.8,
        };
        player.position = Vec3::new(0.5, -1., 0.);
        player.motion = Motion::Falling {
            origin: Vec3::new(-0.4, 0., 0.),
            velocity: -32.,
            ticks: 90,
        };
        player.tick_with_obstacles(&world, Vec2::ZERO, 0., 0.1, &[body]);
        assert!(player.motion.airborne());
        assert!(
            !body.blocks(player.position),
            "fall clipped through an actor"
        );
        for _ in 0..30 {
            player.tick(&world, Vec2::ZERO, 0., 1. / 60.);
        }
        assert_eq!(player.position.y, -4.);
        assert_eq!(player.motion, Motion::Grounded);
    }
    #[test]
    fn occupied_recovery_support_holds_bounded_pose_until_it_clears() {
        use crate::falling::{Motion, MAX_TICKS};
        let world = CollisionWorld::new([
            [[-0.4, 0., -0.1], [-0.4, 0., 0.1], [-0.2, 0., -0.1]],
            [[-0.2, 0., -0.1], [-0.4, 0., 0.1], [-0.2, 0., 0.1]],
        ]);
        let origin = Vec3::new(-0.3, 0., 0.);
        let body = BodyObstacle {
            feet: origin,
            radius: 0.4,
            height: 1.8,
        };
        let mut player = Player::new(Vec3::new(0.5, -63.9, 0.));
        player.motion = Motion::Falling {
            origin,
            velocity: -32.,
            ticks: 599,
        };
        player.tick_with_obstacles(&world, Vec2::ZERO, 0., 1. / 60., &[body]);
        let held = player;
        for _ in 0..60 {
            player.tick_with_obstacles(&world, Vec2::X, 0., 1. / 60., &[body]);
        }
        assert_eq!(player.position, held.position);
        assert_eq!(
            player.motion,
            Motion::Falling {
                origin,
                velocity: 0.,
                ticks: MAX_TICKS
            }
        );
        assert!(player.motion.validate(player.position).is_ok());
        player.tick(&world, Vec2::X, 0., 1. / 60.);
        assert_eq!(player.position, origin);
        assert_eq!(player.motion, Motion::Recovering);
    }
    fn ground() -> Vec<[[f32; 3]; 3]> {
        vec![
            [[-10.0, 0.0, -10.0], [10.0, 0.0, 10.0], [10.0, 0.0, -10.0]],
            [[-10.0, 0.0, -10.0], [-10.0, 0.0, 10.0], [10.0, 0.0, 10.0]],
        ]
    }
    #[test]
    fn stairs_are_drawn_as_a_ramp_and_floors_as_they_are() {
        // Treads 0.4 deep and 0.2 high along x, from x = 0 to 4.
        let quad = |x0: f32, x1: f32, y0: f32, y1: f32| {
            let (a, b) = ([x0, y0, -3.], [x1, y1, -3.]);
            let (c, d) = ([x1, y1, 3.], [x0, y0, 3.]);
            [[a, c, b], [a, d, c]]
        };
        let stairs = CollisionWorld::new((0..10).flat_map(|i| {
            let (x, y) = (i as f32 * 0.4, i as f32 * 0.2);
            quad(x, x + 0.4, y, y)
        }));
        let floor = |x: f32| stairs.ground(Vec2::new(x, 0.), 9.).unwrap().height;
        let mut last = stairs.ramp(Vec3::new(1., floor(1.), 0.));
        for i in 1..=100 {
            let x = 1. + i as f32 * 0.02;
            let y = stairs.ramp(Vec3::new(x, floor(x), 0.));
            // The host's feet jump 0.2 at an edge; the drawn body never
            // moves more than a fraction of that in two centimetres, and
            // stays on the ramp's line.
            assert!((-0.001..0.05).contains(&(y - last)), "{x}: {last} to {y}");
            assert!((y - (x * 0.5 - 0.1)).abs() < 0.06, "{x}: {y}");
            last = y;
        }
        // Above the stairs (a jump) or hanging below: where it is.
        assert_eq!(stairs.ramp(Vec3::new(2.1, 3., 0.)), 3.);
        // A slope and a floor beside a drop are drawn as they are.
        let slope = CollisionWorld::new(quad(-4., 4., -2., 2.));
        for x in [-1., 0., 0.7] {
            assert!((slope.ramp(Vec3::new(x, x * 0.5, 0.)) - x * 0.5).abs() < 1e-3);
        }
        let ledge = CollisionWorld::new(
            quad(-4., 0., 0., 0.)
                .into_iter()
                .chain(quad(0., 4., -3., -3.)),
        );
        assert!(ledge.ramp(Vec3::new(-0.1, 0., 0.)).abs() < 1e-6);
        assert_eq!(CollisionWorld::new([]).ramp(Vec3::Y), 1.);
    }

    #[test]
    fn event_warp_ground_is_bounded_selects_nearest_and_distinguishes_actor_margin() {
        let floors = |heights: &[f32]| {
            CollisionWorld::new(heights.iter().flat_map(|&y| {
                ground()
                    .into_iter()
                    .map(move |t| t.map(|[x, _, z]| [x, y, z]))
            }))
        };
        let feet = Vec3::ZERO;
        assert_eq!(
            floors(&[-4., 1.]).event_warp_ground(feet, false, 151),
            Some(1.)
        );
        assert_eq!(
            floors(&[-4., 1.]).event_warp_ground(feet, true, 151),
            Some(-4.)
        );
        assert_eq!(
            floors(&[-4., 1.]).event_warp_ground(feet, false, 149),
            Some(-4.)
        );
        assert_eq!(
            floors(&[-51., 3., 8.]).event_warp_ground(feet, false, 151),
            Some(3.)
        );
        assert_eq!(
            floors(&[-51., 13.]).event_warp_ground(feet, false, 151),
            None
        );
        assert_eq!(floors(&[-50.]).event_warp_ground(feet, false, 151), None);
        assert_eq!(floors(&[2.]).event_warp_ground(feet, false, 151), Some(2.));
        assert_eq!(
            floors(&[-48.]).event_warp_ground(feet, false, 151),
            Some(-48.)
        );
        assert_eq!(floors(&[]).event_warp_ground(feet, false, 151), None);
        let inverted = ground().into_iter().map(|[a, b, c]| [a, c, b]);
        let world = CollisionWorld::new(inverted);
        assert!(world.ground(Vec2::ZERO, 2.).is_none());
        assert_eq!(world.event_warp_ground(feet, false, 151), Some(0.));
    }
    #[test]
    fn spawn_prefers_room_to_walk_over_a_nearer_narrow_ledge() {
        let mut triangles = ground()
            .into_iter()
            .map(|v| v.map(|p| [p[0] * 0.2, p[1], p[2] * 0.2]))
            .collect::<Vec<_>>();
        triangles.extend(
            ground()
                .into_iter()
                .map(|v| v.map(|p| [p[0] + 20.0, p[1], p[2]])),
        );
        let world = CollisionWorld::new(triangles);
        let spawn = world.spawn_near(Vec2::ZERO).unwrap();
        assert!(spawn.x > 10.0, "spawn selected the narrow ledge: {spawn:?}");
        let mut player = Player::new(spawn);
        for _ in 0..120 {
            player.tick(&world, Vec2::Y, 0.0, 1.0 / 60.0);
        }
        assert!(player.distance_walked > 7.9);
    }

    #[test]
    fn step_down_edge_remains_clear_at_multiple_walking_strides() {
        let floor = |left, right, y| {
            [
                [[left, y, -20.], [right, y, 20.], [right, y, -20.]],
                [[left, y, -20.], [left, y, 20.], [right, y, 20.]],
            ]
        };
        let world = CollisionWorld::new(floor(-20., 0., 0.).into_iter().chain(floor(0., 20., 0.8)));
        for stride in [0.025, 2.8 / 60., 4. / 60.] {
            let mut player = Player::new(Vec3::new(2., 0.8, 0.));
            for _ in 0..(4f32 / stride).ceil() as usize {
                let before = player.position;
                player.tick(&world, Vec2::NEG_X, 0., stride / 4.);
                let expected = before.x - stride;
                assert!(
                    (player.position.x - expected).abs() < 0.0001,
                    "stride={stride} before={before:?} after={:?} support={:?} heights={:?}",
                    player.position,
                    world.ground(Vec2::new(expected, 0.), before.y + STEP_HEIGHT),
                    world
                        .triangles
                        .iter()
                        .map(|t| projected_height(t, Vec2::new(expected, 0.)))
                        .collect::<Vec<_>>()
                );
                assert!(world.can_stand(player.position, 0.3));
            }
            assert_eq!(player.position.y, 0.);
        }
    }

    #[test]
    fn elevated_floor_blocks_body_from_below_without_an_underside() {
        let mut triangles = ground();
        triangles.extend(
            ground()
                .into_iter()
                .map(|tri| tri.map(|p| [p[0], 1.2, p[2]])),
        );
        let world = CollisionWorld::new(triangles);
        assert_eq!(world.ground(Vec2::ZERO, STEP_HEIGHT).unwrap().height, 0.);
        assert!(!world.can_stand(Vec3::ZERO, 0.3));
        assert!(world.can_stand(Vec3::new(0., 1.2, 0.), 0.3));
        let mut triangles = ground();
        triangles.extend(
            ground()
                .into_iter()
                .map(|tri| tri.map(|p| [p[0], 2., p[2]])),
        );
        assert!(CollisionWorld::new(triangles).can_stand(Vec3::ZERO, 0.3));
    }

    #[test]
    fn upward_step_edge_remains_climbable_but_higher_floor_blocks_walk() {
        let platform = |height| {
            vec![
                [[0., height, -10.], [10., height, 10.], [10., height, -10.]],
                [[0., height, -10.], [0., height, 10.], [10., height, 10.]],
            ]
        };
        let make_world = |height| CollisionWorld::new(ground().into_iter().chain(platform(height)));
        let world = make_world(0.5);
        let mut player = Player::new(Vec3::new(-1., 0., 0.));
        for _ in 0..60 {
            player.tick(&world, Vec2::X, 0., 1. / 60.);
        }
        assert!(player.position.x > 2.9);
        assert_eq!(player.position.y, 0.5);
        let world = make_world(1.2);
        let mut player = Player::new(Vec3::new(-1., 0., 0.));
        for _ in 0..60 {
            player.tick(&world, Vec2::X, 0., 1. / 60.);
        }
        assert!(
            player.position.x < 0.,
            "walked through platform: {:?}",
            player.position
        );
        assert_eq!(player.position.y, 0.);
    }

    #[test]
    fn floors_overpasses_and_edges() {
        let mut triangles = ground();
        triangles.extend(ground().into_iter().map(|v| {
            v.map(|mut p| {
                p[1] = 5.0;
                p
            })
        }));
        let world = CollisionWorld::new(triangles);
        assert_eq!(world.ground(Vec2::ZERO, 0.6).unwrap().height, 0.0);
        assert_eq!(world.ground(Vec2::ZERO, 6.0).unwrap().height, 5.0);
        assert!(world.ground(Vec2::new(20.0, 0.0), 1.0).is_none());
    }
    #[test]
    fn accelerated_stride_keeps_distance_wall_body_and_diagonal_sweeps() {
        let world = CollisionWorld::new(ground());
        for stride in [1., 1.12, 1.25, 1.5, MAX_STATUS_STRIDE] {
            let mut straight = Player::new(Vec3::X * -9.);
            let mut diagonal = Player::new(Vec3::ZERO);
            for _ in 0..10 {
                straight.tick_with_stride(&world, Vec2::X, (0., stride), 0.1, &[]);
                diagonal.tick_with_stride(&world, Vec2::new(-1., 1.), (0., stride), 0.1, &[]);
            }
            // The player runs at the original client's 5.0 units/s.
            assert!((straight.distance_walked - RUN_SPEED * stride).abs() < 0.0001);
            assert!((straight.distance_walked - diagonal.distance_walked).abs() < 0.0001);
        }
        let mut triangles = ground();
        triangles.extend([
            // Facing the walker: a wall holds from its front.
            [[1., 0., -10.], [1., 3., 10.], [1., 3., -10.]],
            [[1., 0., -10.], [1., 0., 10.], [1., 3., 10.]],
        ]);
        let wall = CollisionWorld::new(triangles);
        let body = BodyObstacle {
            feet: Vec3::X,
            radius: 0.3,
            height: 1.8,
        };
        let mut w = Player::new(Vec3::ZERO);
        let mut b = w;
        for _ in 0..10 {
            w.tick_with_stride(&wall, Vec2::X, (0., MAX_STATUS_STRIDE), 0.1, &[]);
            b.tick_with_stride(&world, Vec2::X, (0., MAX_STATUS_STRIDE), 0.1, &[body]);
        }
        assert!(w.position.x <= 0.701 && w.position.x > 0.5);
        assert!(b.position.x <= 0.401 && b.position.x > 0.2);
    }
    /// The original client's four quarters of a step against the facing:
    /// both forward diagonals are forward, the back diagonals side steps.
    #[test]
    fn step_quarters_follow_the_facing_with_forward_diagonals() {
        let f = Vec3::new(0., 0., -1.);
        // The right of a body facing -Z (camera yaw 0) is +X.
        let quarter = |x: f32, z: f32| step_side(Vec3::new(x, 0.3, z), f);
        assert_eq!(quarter(0., -1.), Some(StepSide::Forward));
        assert_eq!(quarter(1., 0.), Some(StepSide::Right));
        assert_eq!(quarter(-1., 0.), Some(StepSide::Left));
        assert_eq!(quarter(0., 1.), Some(StepSide::Back));
        assert_eq!(quarter(1., -1.), Some(StepSide::Forward), "ahead right");
        assert_eq!(quarter(-1., -1.), Some(StepSide::Forward), "ahead left");
        assert_eq!(quarter(1., 1.), Some(StepSide::Right), "behind right");
        assert_eq!(quarter(-1., 1.), Some(StepSide::Left), "behind left");
        assert_eq!(quarter(1., -0.9), Some(StepSide::Right));
        assert_eq!(quarter(0.9, 1.), Some(StepSide::Back));
        // Read on X/Z only; a turned facing turns the quarters with it.
        let east = Vec3::X * 4.;
        assert_eq!(
            step_side(Vec3::new(0., 0., 1.), east),
            Some(StepSide::Right)
        );
        assert_eq!(
            step_side(Vec3::new(0., 0., -1.), east),
            Some(StepSide::Left)
        );
        assert_eq!(step_side(Vec3::Y, f), None);
        assert_eq!(step_side(Vec3::X, Vec3::Y), None);
        assert_eq!(step_side(Vec3::new(f32::NAN, 0., 0.), f), None);
    }
    /// Facing a point, a forward step keeps the speed, a side step goes at
    /// the client's fixed side speed (never faster than the step), a back
    /// step at the back-step share.
    #[test]
    fn facing_steps_take_the_speed_of_their_quarter() {
        let world = CollisionWorld::new(ground());
        let walked = |input: Vec2, stride: f32| {
            let mut p = Player::new(Vec3::ZERO);
            for _ in 0..30 {
                // A far point ahead (-Z, camera yaw 0) stays ahead.
                let face = p.position + Vec3::new(0., 0., -1000.);
                p.tick_facing(
                    &world,
                    input,
                    (0., stride),
                    1. / 60.,
                    &[],
                    Rules::ORIGINAL,
                    Some(face),
                );
            }
            p.distance_walked * 2.
        };
        assert!((walked(Vec2::Y, 1.) - RUN_SPEED).abs() < 1e-3);
        assert!((walked(Vec2::X, 1.) - SIDE_STEP_SPEED).abs() < 1e-3);
        assert!((walked(-Vec2::X, 1.) - SIDE_STEP_SPEED).abs() < 1e-3);
        assert!((walked(-Vec2::Y, 1.) - RUN_SPEED * BACK_STEP_STRIDE).abs() < 1e-3);
        assert!((walked(Vec2::new(1., 1.), 1.) - RUN_SPEED).abs() < 1e-3);
        // Faster gear does not speed a side step; a slowed body is not
        // sped up by one.
        assert!((walked(Vec2::X, 1.5) - SIDE_STEP_SPEED).abs() < 1e-3);
        assert!((walked(Vec2::X, 0.5) - RUN_SPEED * 0.5).abs() < 1e-3);
        const { assert!(SIDE_STEP_SPEED < RUN_SPEED) };
    }
    /// A side step circles the faced point: the distance to it is kept,
    /// either way round, at the side-step speed.
    #[test]
    fn a_side_step_circles_the_faced_point() {
        let world = CollisionWorld::new(ground());
        for side in [1., -1.] {
            let centre = Vec3::new(0., 0., -4.);
            let mut p = Player::new(Vec3::ZERO);
            let start = p.position;
            for _ in 0..120 {
                // The camera looks at the faced point, as a lock does.
                let to = centre - p.position;
                let yaw = (-to.x).atan2(-to.z);
                p.tick_facing(
                    &world,
                    Vec2::new(side, 0.),
                    (yaw, 1.),
                    1. / 60.,
                    &[],
                    Rules::ORIGINAL,
                    Some(centre),
                );
                assert!((p.position.with_y(0.).distance(centre) - 4.).abs() < 1e-3);
            }
            assert!((p.distance_walked - 2. * SIDE_STEP_SPEED).abs() < 0.02);
            assert!(p.position.distance(start) > 3.);
            // It still faces the point.
            let to = (centre - p.position).normalize();
            assert!(Vec3::new(p.heading.sin(), 0., p.heading.cos()).dot(to) > 0.999);
        }
    }
    #[test]
    fn player_follows_original_speed_stick_steps_gravity_and_ground_glue() {
        use crate::falling::Motion;
        // Stick factor: ≤0.05 stops, ≤0.9 walks at a third, longer runs.
        assert_eq!(stick_factor(0.05), 0.);
        assert_eq!(stick_factor(0.06), WALK_FACTOR);
        assert_eq!(stick_factor(0.9), WALK_FACTOR);
        assert_eq!(stick_factor(0.91), 1.);
        let world = CollisionWorld::new(ground());
        for (input, speed) in [(1., RUN_SPEED), (WALK_INPUT, RUN_SPEED / 3.), (0.04, 0.)] {
            let mut p = Player::new(Vec3::ZERO);
            for _ in 0..60 {
                p.tick_with_stride(&world, Vec2::X * input, (0., 1.), 1. / 60., &[]);
            }
            assert!((p.distance_walked - speed).abs() < 1e-3, "{input}");
        }
        // NPC bodies keep the authored 4 units/s.
        let mut npc = Player::new(Vec3::ZERO);
        for _ in 0..60 {
            npc.tick(&world, Vec2::X * WALK_INPUT, 0., 1. / 60.);
        }
        assert!((npc.distance_walked - 4.).abs() < 1e-3);
        // Fall speed grows 0.0408333 units per tick each 1/60 s tick and
        // is capped at 1 unit per tick (the floor 35 below is inside the
        // client's 40-unit ground check, and the fall does not reach it).
        let deep = CollisionWorld::new(ground().into_iter().map(|t| t.map(|p| [p[0], -35., p[2]])));
        let mut p = Player::new(Vec3::ZERO);
        p.motion = Motion::Falling {
            origin: Vec3::ZERO,
            velocity: 0.,
            ticks: 0,
        };
        p.tick_with_stride(&deep, Vec2::ZERO, (0., 1.), 1. / 60., &[]);
        let Motion::Falling { velocity, .. } = p.motion else {
            panic!("landed early");
        };
        assert!((velocity / 60. + 0.040_833_3).abs() < 1e-5);
        for _ in 0..30 {
            p.tick_with_stride(&deep, Vec2::ZERO, (0., 1.), 1. / 60., &[]);
        }
        let Motion::Falling { velocity, .. } = p.motion else {
            panic!("landed early");
        };
        assert_eq!(velocity, -60.);
        // Ground glue: a 0.45 drop is a fall for the player (glue 0.4), an
        // authored NPC body stays glued (1.0).
        let mut ledge: Vec<_> = ground()
            .into_iter()
            .map(|t| t.map(|p| [p[0].min(0.), p[1], p[2]]))
            .collect();
        ledge.extend(
            ground()
                .into_iter()
                .map(|t| t.map(|p| [p[0].max(0.), -0.45, p[2]])),
        );
        let ledge = CollisionWorld::new(ledge);
        let (mut player, mut npc) = (Player::new(Vec3::X * -0.5), Player::new(Vec3::X * -0.5));
        let (mut fell, mut npc_fell) = (false, false);
        for _ in 0..30 {
            player.tick_with_stride(&ledge, Vec2::X, (0., 1.), 1. / 60., &[]);
            npc.tick(&ledge, Vec2::X, 0., 1. / 60.);
            fell |= player.motion.airborne();
            npc_fell |= npc.motion.airborne();
        }
        assert!(fell && !npc_fell);
        assert_eq!(player.motion, Motion::Grounded);
        assert!((player.position.y + 0.45).abs() < 1e-4 && player.position.x > 0.5);
        // A 0.5 riser is stepped up; stepping back down it is a short fall.
        let stairs = CollisionWorld::new(riser_mesh(0., 0.5, true));
        let mut p = Player::new(Vec3::new(-0.5, 0., 0.));
        for _ in 0..20 {
            p.tick_with_stride(&stairs, Vec2::X, (0., 1.), 1. / 60., &[]);
        }
        assert!(p.position.x > 0.8 && (p.position.y - 0.5).abs() < 1e-3);
        for _ in 0..30 {
            p.tick_with_stride(&stairs, Vec2::NEG_X, (0., 1.), 1. / 60., &[]);
        }
        assert!(p.position.x < -0.5 && p.position.y.abs() < 1e-3);
        assert_eq!(p.motion, Motion::Grounded);
    }
    #[test]
    fn accelerated_stride_keeps_gravity_and_refuses_nonfinite_or_unbounded_speed() {
        use crate::falling::Motion;
        let world = drop_world(true);
        let mut p = Player::new(Vec3::new(-0.4, 0., 0.));
        for _ in 0..8 {
            p.tick_with_stride(&world, Vec2::X, (0., 1.5), 1. / 60., &[]);
        }
        assert!(p.motion.airborne() && p.position.y < 0.);
        let before = p;
        let mut normal = p;
        normal.tick_with_stride(&world, Vec2::ZERO, (0., 1.), 1. / 60., &[]);
        p.tick_with_stride(&world, Vec2::ZERO, (0., 1.5), 1. / 60., &[]);
        assert_eq!(p.position, normal.position);
        assert_eq!(p.motion, normal.motion);
        assert!(p.position.y < before.position.y);
        for bad in [f32::NAN, f32::INFINITY, -1., MAX_STATUS_STRIDE + 0.01] {
            let mut rejected = p;
            rejected.tick_with_stride(&world, Vec2::X, (0., bad), 1. / 60., &[]);
            assert_eq!(rejected.position, p.position);
            assert_eq!(rejected.motion, p.motion);
        }
        for _ in 0..120 {
            p.tick_with_stride(&world, Vec2::ZERO, (0., 1.5), 1. / 60., &[]);
        }
        assert_eq!(p.position.y, -4.);
        assert_eq!(p.motion, Motion::Grounded);
    }

    #[test]
    fn movement_normalizes_diagonals_and_blocks_walls() {
        let mut triangles = ground();
        triangles.extend([
            [[1.0, 0.0, -10.0], [1.0, 3.0, -10.0], [1.0, 3.0, 10.0]],
            [[1.0, 0.0, -10.0], [1.0, 3.0, 10.0], [1.0, 0.0, 10.0]],
        ]);
        let world = CollisionWorld::new(triangles);
        let mut player = Player::new(Vec3::ZERO);
        for _ in 0..120 {
            player.tick(&world, Vec2::X, 0.0, 1.0 / 60.0);
        }
        assert!(player.position.x <= 0.701);
        let mut a = Player::new(Vec3::ZERO);
        let mut b = a;
        a.tick(&world, Vec2::new(-1.0, 0.0), 0.0, 0.1);
        b.tick(&world, Vec2::new(-1.0, 1.0), 0.0, 0.1);
        assert!((a.distance_walked - b.distance_walked).abs() < 1e-4);
    }

    #[test]
    fn standing_bodies_block_movement_only_when_heights_overlap() {
        let world = CollisionWorld::new(ground());
        let body = BodyObstacle {
            feet: Vec3::X,
            radius: 0.3,
            height: 1.8,
        };
        let mut player = Player::new(Vec3::ZERO);
        for _ in 0..60 {
            player.tick_with_obstacles(&world, Vec2::X, 0.0, 1.0 / 60.0, &[body]);
        }
        assert!(player.position.x <= 0.401 && player.position.x > 0.3);
        let elevated = BodyObstacle {
            feet: body.feet + Vec3::Y * 3.0,
            ..body
        };
        let mut player = Player::new(Vec3::ZERO);
        for _ in 0..60 {
            player.tick_with_obstacles(&world, Vec2::X, 0.0, 1.0 / 60.0, &[elevated]);
        }
        assert!(player.position.x > 3.9);
    }
    #[test]
    fn sphere_sweep_covers_faces_edges_vertices_and_parallel_motion() {
        let triangle = [[1., 0., 0.], [1., 2., 0.], [1., 0., 2.]];
        for vertices in [triangle, [triangle[2], triangle[1], triangle[0]]] {
            let world = CollisionWorld::new([vertices]);
            for (start, end) in [
                (Vec3::new(0., 0.5, 0.5), Vec3::new(2., 0.5, 0.5)),
                (Vec3::new(2., 0.5, 0.5), Vec3::new(0., 0.5, 0.5)),
            ] {
                assert!((world.swept_sphere_hit(start, end, 0.25).unwrap() - 0.375).abs() < 1e-5);
            }
            let edge_start = Vec3::new(0., 1., -0.1);
            let edge_end = edge_start + Vec3::X * 2.;
            assert!(world.segment_hit(edge_start, edge_end).is_none());
            let expected = (1. - (0.04f32 - 0.01).sqrt()) / 2.;
            assert!(
                (world.swept_sphere_hit(edge_start, edge_end, 0.2).unwrap() - expected).abs()
                    < 1e-5
            );
            let vertex_start = Vec3::new(0., -0.1, -0.1);
            let expected = (1. - 0.02f32.sqrt()) / 2.;
            assert!(
                (world
                    .swept_sphere_hit(vertex_start, vertex_start + Vec3::X * 2., 0.2)
                    .unwrap()
                    - expected)
                    .abs()
                    < 1e-5
            );
            let along = Vec3::new(0.7, 0.5, 0.5);
            assert!(world
                .swept_sphere_hit(along, along + Vec3::Y, 0.2)
                .is_none());
            let overlap = Vec3::new(0.9, 0.5, 0.5);
            assert_eq!(world.swept_sphere_hit(overlap, overlap, 0.2), Some(0.));
            assert_eq!(
                world.swept_sphere_hit(overlap, overlap - Vec3::X, 0.2),
                Some(0.)
            );
        }
    }
    #[test]
    fn sphere_sweep_handles_floors_ceilings_and_translated_slopes() {
        for rotation in [
            glam::Quat::from_rotation_z(std::f32::consts::FRAC_PI_2),
            glam::Quat::from_rotation_y(0.37) * glam::Quat::from_rotation_z(0.2),
        ] {
            for offset in [Vec3::ZERO, Vec3::splat(4096.)] {
                let transform = |p: Vec3| rotation * p + offset;
                let world =
                    CollisionWorld::new([[Vec3::X, Vec3::new(1., 2., 0.), Vec3::new(1., 0., 2.)]
                        .map(|p| transform(p).to_array())]);
                let a = transform(Vec3::new(0., 0.5, 0.5));
                let b = transform(Vec3::new(2., 0.5, 0.5));
                for (start, end) in [(a, b), (b, a)] {
                    assert!(
                        (world.swept_sphere_hit(start, end, 0.25).unwrap() - 0.375).abs() < 0.0005
                    );
                }
            }
        }
    }
    /// The floor columns give what every triangle tried gives: the ground,
    /// the steep floor and any face below, at random points and on the
    /// borders of cells and columns.
    #[test]
    fn floor_columns_agree_with_every_triangle_tried() {
        let mut seed = 11u32;
        let mut next = |span: f32| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            ((seed >> 8) as f32 / (1 << 24) as f32 - 0.5) * span
        };
        let mut triangles = Vec::new();
        for i in 0..900 {
            let size = if i % 40 == 0 { 60. } else { 6. };
            let at = Vec3::new(next(60.), next(20.), next(60.));
            // Some corners on whole metres, some flat, some upright.
            let mut t: [Vec3; 3] =
                std::array::from_fn(|_| at + Vec3::new(next(size), next(size * 0.3), next(size)));
            match i % 4 {
                0 => t = t.map(|v| v.round()),
                1 => t = t.map(|v| v.with_y(at.y)),
                2 if i % 8 == 2 => t = t.map(|v| v.with_x(at.x)),
                _ => {}
            }
            triangles.push(t.map(|v| v.to_array()));
        }
        // One too large for the grid.
        triangles.push([[-9e4, -30., -9e4], [-9e4, -30., 9e4], [9e4, -30., 9e4]]);
        let world = CollisionWorld::new(triangles);
        assert_eq!(world.large.len(), 1);
        let mut found = 0;
        for n in 0..4000 {
            let mut xz = Vec2::new(next(70.), next(70.));
            if n % 3 == 0 {
                xz = xz.round();
            }
            let ceiling = next(24.);
            let heights = |keep: &dyn Fn(&Triangle) -> bool| {
                world
                    .triangles
                    .iter()
                    .filter(|t| keep(t))
                    .filter_map(|t| projected_height(t, xz))
                    .filter(|y| *y <= ceiling + 1e-4)
                    .max_by(f32::total_cmp)
            };
            let ground = heights(&|t| t.walkable);
            assert_eq!(world.ground(xz, ceiling).map(|g| g.height), ground);
            assert_eq!(
                world.steep_floor(xz, ceiling),
                heights(&|t| !t.walkable && t.normal.y > STEEP_FLOOR_LEAN)
            );
            let below = world.triangles.iter().any(|t| {
                projected_height(t, xz)
                    .is_some_and(|y| y <= ceiling + GROUND_ABOVE && y > ceiling - GROUND_REACH)
            });
            assert_eq!(world.ground_below(xz.extend(ceiling).xzy()), below);
            found += usize::from(ground.is_some());
        }
        assert!(found > 1000, "{found}");
    }
    /// Over floor taken for open the body fits at every step, and a wall, a
    /// low ceiling or a ledge beside the way is never taken for open.
    #[test]
    fn open_floor_is_open() {
        let floor = [
            [[-20., 0., -20.], [-20., 0., 20.], [20., 0., -20.]],
            [[20., 0., -20.], [-20., 0., 20.], [20., 0., 20.]],
        ];
        let way = (Vec3::new(-1., 0., 0.), Vec3::new(1., 0., 1.));
        let with = |extra: &[[[f32; 3]; 3]]| {
            CollisionWorld::new(floor.into_iter().chain(extra.iter().copied()))
        };
        assert!(with(&[]).open_floor(way.0, way.1));
        // Far below or above it does not matter; far off to the side neither.
        assert!(with(&[[[-5., -4., -5.], [-5., -4., 5.], [5., -4., 5.]]]).open_floor(way.0, way.1));
        assert!(with(&[[[4., 0., -5.], [4., 3., -5.], [4., 0., 5.]]]).open_floor(way.0, way.1));
        for close in [
            [[0., 0., 0.5], [0., 2., 0.5], [1., 0., 0.5]],
            [[-5., 1.6, -5.], [5., 1.6, 5.], [-5., 1.6, 5.]],
            [[-5., 0.4, -5.], [-5., 0.4, 5.], [5., 0.4, 5.]],
            [[-5., -0.9, -5.], [-5., -0.9, 5.], [5., -0.9, 5.]],
        ] {
            assert!(!with(&[close]).open_floor(way.0, way.1), "{close:?}");
        }
    }
    /// The sweep's own choice of triangles gives what all of them give.
    #[test]
    fn a_sphere_sweep_agrees_with_every_triangle_tried() {
        let mut seed = 7u32;
        let mut next = |span: f32| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            ((seed >> 8) as f32 / (1 << 24) as f32 - 0.5) * span
        };
        let mut triangles = Vec::new();
        for i in 0..600 {
            // Small and large ones, on cell borders too.
            let size = if i % 50 == 0 { 60. } else { 5. };
            let at = Vec3::new(next(80.), next(12.), next(80.));
            triangles.push(std::array::from_fn::<[f32; 3], 3, _>(|_| {
                (at + Vec3::new(next(size), next(size), next(size))).to_array()
            }));
        }
        let world = CollisionWorld::new(triangles);
        let mut hits = 0;
        for _ in 0..2000 {
            let start = Vec3::new(next(90.), next(12.), next(90.));
            let end = start + Vec3::new(next(24.), next(6.), next(24.));
            let radius = 0.2 + next(0.3).abs();
            let every = world
                .triangles
                .iter()
                .filter_map(|t| sphere_triangle_hit(start, end - start, radius, t))
                .min_by(f32::total_cmp);
            assert_eq!(world.swept_sphere_hit(start, end, radius), every);
            hits += usize::from(every.is_some());
        }
        assert!((200..1900).contains(&hits), "{hits}");
    }
    #[test]
    fn sphere_sweep_checks_neighbor_cells_and_bounds_queries() {
        let world = CollisionWorld::new([[[0., 0., 8.05], [2., 0., 8.05], [0., 2., 8.05]]]);
        let start = Vec3::new(0.5, 0.5, 7.9);
        assert!(world.segment_hit(start, start + Vec3::X).is_none());
        assert_eq!(
            world.swept_sphere_hit(start, start + Vec3::X, 0.2),
            Some(0.)
        );
        assert_eq!(
            world.swept_sphere_hit(Vec3::ZERO, Vec3::splat(1e9), 0.2),
            Some(0.)
        );
        assert!(world.swept_sphere_hit(Vec3::NAN, start, 0.2).is_none());
        assert!(world.swept_sphere_hit(start, start, -1.).is_none());
    }

    #[test]
    fn camera_ray_visits_cells_between_endpoints() {
        let world = CollisionWorld::new([
            [[8.01, 0.0, 7.9], [8.01, 3.0, 7.9], [8.01, 3.0, 8.0]],
            [[8.01, 0.0, 7.9], [8.01, 3.0, 8.0], [8.01, 0.0, 8.0]],
        ]);
        assert!(world
            .segment_hit(Vec3::new(7.95, 1.0, 7.85), Vec3::new(8.1, 1.0, 8.05))
            .is_some());
        assert!(world
            .segment_hit(Vec3::new(8.1, 1.0, 8.05), Vec3::new(7.95, 1.0, 7.85))
            .is_some());
        assert!(world.segment_hit(Vec3::ZERO, Vec3::ZERO).is_none());
    }

    #[test]
    fn closest_points_cover_face_edges_and_vertices() {
        let triangle = [Vec3::ZERO, Vec3::X, Vec3::Z];
        assert!(closest_point(Vec3::new(0.2, 1.0, 0.2), triangle)
            .abs_diff_eq(Vec3::new(0.2, 0.0, 0.2), 1e-6));
        assert_eq!(
            closest_point(Vec3::new(-1.0, 0.0, -1.0), triangle),
            Vec3::ZERO
        );
        assert_eq!(
            closest_point(Vec3::new(1.0, 0.0, 1.0), triangle),
            Vec3::new(0.5, 0.0, 0.5)
        );
    }

    /// A floor at 0 for x < 0 meeting a hillside too steep to stand on
    /// (rising 3.7 over 3, normal y 0.63) for 0 < x < 3, a plateau beyond.
    fn steep_hillside() -> Vec<[[f32; 3]; 3]> {
        let mut t = Vec::new();
        t.extend(quad(
            [-6., 0., -50.],
            [-6., 0., 50.],
            [0., 0., 50.],
            [0., 0., -50.],
        ));
        t.extend(quad(
            [0., 0., -50.],
            [0., 0., 50.],
            [3., 3.7, 50.],
            [3., 3.7, -50.],
        ));
        t.extend(quad(
            [3., 3.7, -50.],
            [3., 3.7, 50.],
            [9., 3.7, 50.],
            [9., 3.7, -50.],
        ));
        t
    }
    /// Gustaberg's pit walls and hillsides: walking into a slope too steep
    /// to stand on is not a takeoff. Where such a slope rises across the
    /// heading (its fall line along the floor's edge, its foot a few
    /// centimetres above the floor), the body's lowest sphere cleared it,
    /// so the body stepped off the floor into the slope, hung there on
    /// faces it cannot stand on, and was put back ten seconds later
    /// ("return to safe footing"). Now it stops at the edge, as at a wall.
    #[test]
    fn a_rising_slope_too_steep_to_stand_on_is_not_a_takeoff() {
        use crate::falling::Motion;
        use std::f32::consts::{FRAC_PI_2, PI};
        // Rising 0.25 along x and 1.19 along z (normal y 0.635), a floor
        // 5 below.
        let side = |x: f32, z: f32| [x, 0.25 * x + 1.19 * z, z];
        let mut t = Vec::new();
        t.extend(quad(
            [-6., 0., -6.],
            [-6., 0., 6.],
            [0., 0., 6.],
            [0., 0., -6.],
        ));
        t.extend(quad(
            side(0., -3.),
            side(0., 3.),
            side(3., 3.),
            side(3., -3.),
        ));
        t.extend(quad(
            [-6., -5., -6.],
            [-6., -5., 6.],
            [6., -5., 6.],
            [6., -5., -6.],
        ));
        let world = CollisionWorld::new(t);
        let below = world.ground(Vec2::new(0.1, 0.005), 0.5).unwrap();
        assert_eq!(below.height, -5., "only the floor below is walkable");
        // Where the slope's foot is level with the floor.
        let mut p = Player::new(Vec3::new(-1., 0., 0.005));
        for _ in 0..120 {
            p.tick_with_stride(&world, Vec2::Y, (-FRAC_PI_2, 1.), 1. / 60., &[]);
            assert_eq!(p.motion, Motion::Grounded, "{:?}", p.position);
        }
        assert!(p.position.y == 0. && p.position.x <= 0.001, "{p:?}");
        // A slope this steep rising ahead of the body still stops it at
        // its foot, straight on or slanting.
        let world = CollisionWorld::new(steep_hillside());
        for (yaw, label) in [(-FRAC_PI_2, "straight"), (-FRAC_PI_2 + 0.6, "slanting")] {
            let mut p = Player::new(Vec3::new(-1., 0., 0.));
            for _ in 0..120 {
                p.tick_with_stride(&world, Vec2::Y, (yaw, 1.), 1. / 60., &[]);
                assert_eq!(p.motion, Motion::Grounded, "{label}: {:?}", p.position);
            }
            assert_eq!(p.position.y, 0., "{label}");
            assert!(
                p.position.x <= 0. && p.position.x > -0.2,
                "{label}: {:?}",
                p.position
            );
            for _ in 0..30 {
                p.tick_with_stride(&world, Vec2::Y, (yaw + PI, 1.), 1. / 60., &[]);
            }
            assert!(p.position.x < -0.5, "{label}: {:?}", p.position);
        }
        // A floor's edge over a slope falling away is still a takeoff, and
        // the body slides down to the floor at its foot.
        let mut p = Player::new(Vec3::new(4., 3.7, 0.));
        let mut fell = false;
        for _ in 0..90 {
            p.tick_with_stride(&world, Vec2::Y, (FRAC_PI_2, 1.), 1. / 60., &[]);
            fell |= p.motion.airborne();
            assert_ne!(p.motion, Motion::Recovering, "{:?}", p.position);
        }
        assert!(fell && p.motion == Motion::Grounded, "{p:?}");
        assert!(p.position.y == 0. && p.position.x < 0., "{p:?}");
    }

    /// An edge with nothing under it within the original client's ground
    /// check (no wall in the collision, as on Lower Jeuno's lower
    /// walkways) holds the player's body like a wall; an edge over a floor
    /// within it is still a fall. The authored rules keep walking off it
    /// into the bounded recovery.
    #[test]
    fn the_player_does_not_walk_off_an_edge_over_nothing() {
        use crate::falling::{Motion, MAX_DROP};
        use std::f32::consts::FRAC_PI_2;
        let walk = |world: &CollisionWorld, yaw: f32| {
            let mut p = Player::new(Vec3::new(-0.4, 0., 0.));
            let mut fell = false;
            for _ in 0..120 {
                p.tick_with_stride(world, Vec2::Y, (yaw, 1.), 1. / 60., &[]);
                fell |= p.motion.airborne();
                assert_ne!(p.motion, Motion::Recovering, "{p:?}");
            }
            (p, fell)
        };
        let (p, fell) = walk(&drop_world(false), -FRAC_PI_2);
        assert!(!fell && p.position.y == 0. && p.position.x <= 0., "{p:?}");
        // Along the edge, the body slides on.
        let (p, fell) = walk(&drop_world(false), -FRAC_PI_2 + 0.5);
        assert!(!fell && p.position.z < -1., "{p:?}");
        let (p, fell) = walk(&drop_world(true), -FRAC_PI_2);
        assert!(
            fell && p.position.y == -4. && p.motion == Motion::Grounded,
            "{p:?}"
        );
        // A gap with a floor beyond it (0.6 m on) is still a run and a
        // fall (`navigation`'s gap runs).
        let gap = CollisionWorld::new(
            drop_world(false)
                .triangles
                .iter()
                .map(|t| t.vertices.map(|v| v.to_array()))
                .chain([
                    [[0.6, -4., -4.], [0.6, -4., 4.], [12., -4., -4.]],
                    [[12., -4., -4.], [0.6, -4., 4.], [12., -4., 4.]],
                ]),
        );
        // Over the gap itself there is nothing below, so, as in the
        // original client, it cannot be crossed.
        let (p, fell) = walk(&gap, -FRAC_PI_2);
        assert!(!fell && p.position.y == 0. && p.position.x <= 0., "{p:?}");
        // A floor deeper than the client's 40-unit ground check is nothing
        // to fall to; one just within it is a fall.
        let floor_at = |depth: f32| {
            CollisionWorld::new(
                drop_world(false)
                    .triangles
                    .iter()
                    .map(|t| t.vertices.map(|v| v.to_array()))
                    .chain([
                        [[0., -depth, -4.], [0., -depth, 4.], [12., -depth, -4.]],
                        [[12., -depth, -4.], [0., -depth, 4.], [12., -depth, 4.]],
                    ]),
            )
        };
        for depth in [GROUND_REACH + 1., MAX_DROP + 1.] {
            let (p, fell) = walk(&floor_at(depth), -FRAC_PI_2);
            assert!(!fell && p.position.y == 0., "{depth} {p:?}");
        }
        let (p, fell) = walk(&floor_at(GROUND_REACH - 1.), -FRAC_PI_2);
        assert!(
            fell && p.position.y == 1. - GROUND_REACH && p.motion == Motion::Grounded,
            "{p:?}"
        );
        // The authored rules are unchanged.
        let mut p = Player::new(Vec3::new(-0.4, 0., 0.));
        for _ in 0..30 {
            p.tick(&drop_world(false), Vec2::X, 0., 1. / 60.);
        }
        assert!(p.motion.airborne());
    }

    /// A gully between two faces too steep to stand on (normal y 0.55)
    /// running along z, with a walkable floor beside its end; `wall` closes
    /// the gully off from that floor.
    fn gully(wall: bool) -> Vec<[[f32; 3]; 3]> {
        let mut t = Vec::new();
        // Floors either side of the gully's top.
        t.extend(quad(
            [-6., 0., -5.],
            [-6., 0., 2.],
            [-1., 0., 2.],
            [-1., 0., -5.],
        ));
        t.extend(quad(
            [1., 0., -5.],
            [1., 0., 2.],
            [6., 0., 2.],
            [6., 0., -5.],
        ));
        // The gully's walls, meeting 1.5 below.
        t.extend(quad(
            [-1., 0., -5.],
            [-1., 0., 2.],
            [0., -1.5, 2.],
            [0., -1.5, -5.],
        ));
        t.extend(quad(
            [0., -1.5, -5.],
            [0., -1.5, 2.],
            [1., 0., 2.],
            [1., 0., -5.],
        ));
        // A floor beyond the gully's end, a little below its bottom.
        t.extend(quad(
            [-6., -1.8, 2.],
            [-6., -1.8, 8.],
            [6., -1.8, 8.],
            [6., -1.8, 2.],
        ));
        if wall {
            t.extend(quad(
                [-6., -4., 2.],
                [-6., 4., 2.],
                [6., 4., 2.],
                [6., -4., 2.],
            ));
        }
        t
    }
    /// A body that walks off a floor's edge into a gully too steep to stand
    /// in would wedge between its walls. Where it could only hang there
    /// until the bounded recovery put it back, the edge holds it instead
    /// (the fall could not land); with walkable floor beside the gully it
    /// takes off and settles there, never through a wall.
    #[test]
    fn a_body_hanging_in_a_steep_gully_settles_on_the_floor_beside_it() {
        use crate::falling::{Motion, MAX_TICKS};
        use std::f32::consts::FRAC_PI_2;
        let walk_in = |world: &CollisionWorld| {
            let mut p = Player::new(Vec3::new(-2., 0., 0.));
            let mut fell = false;
            for tick in 0..MAX_TICKS as usize + 60 {
                // Into the gully, then hands off the controls.
                let input = if tick < 40 { Vec2::Y } else { Vec2::ZERO };
                p.tick_with_stride(world, input, (-FRAC_PI_2, 1.), 1. / 60., &[]);
                fell |= p.motion.airborne();
                assert_ne!(p.motion, Motion::Recovering, "{p:?}");
            }
            (p, fell)
        };
        // With a wall between the gully and the floor beyond it, the
        // body stops at the gully's edge.
        let (p, fell) = walk_in(&CollisionWorld::new(gully(true)));
        assert!(!fell && p.position.y == 0. && p.position.x < -0.99, "{p:?}");
        // With the floor in reach, it settles there.
        let world = CollisionWorld::new(gully(false));
        let (p, fell) = walk_in(&world);
        assert!(fell);
        assert_eq!(p.motion, Motion::Grounded, "{p:?}");
        assert!(
            (p.position.y + 1.8).abs() < 0.001 && p.position.z > 2.,
            "{p:?}"
        );
        assert!(world.can_stand(p.position, 0.3));
        let ground = world.ground(p.position.xz(), p.position.y + 0.05).unwrap();
        assert!((ground.height - p.position.y).abs() < 0.001);
    }

    /// ENGINE: steering the player's fall over a place with nothing below
    /// (within the original client's ground check) refuses the steering,
    /// not the fall: the body falls on where it was and lands.
    #[test]
    fn steering_a_fall_over_nothing_falls_on_where_it_was() {
        use crate::falling::Motion;
        // A floor at -4 that ends at x = 2; beyond it nothing.
        let world = CollisionWorld::new(
            drop_world(false)
                .triangles
                .iter()
                .map(|t| t.vertices.map(|v| v.to_array()))
                .chain(quad(
                    [0., -4., -4.],
                    [0., -4., 4.],
                    [2., -4., 4.],
                    [2., -4., -4.],
                )),
        );
        let mut p = Player::new(Vec3::new(1.9, -1., 0.));
        p.motion = Motion::Falling {
            origin: Vec3::new(-0.1, 0., 0.),
            velocity: 0.,
            ticks: 10,
        };
        for _ in 0..60 {
            p.tick_with_stride(
                &world,
                Vec2::Y,
                (-std::f32::consts::FRAC_PI_2, 1.),
                1. / 60.,
                &[],
            );
        }
        assert_eq!(p.motion, Motion::Grounded, "{p:?}");
        assert!(p.position.y == -4. && p.position.x <= 2., "{p:?}");
        assert!(world.ground_below(p.position));
        assert!(!world.ground_below(Vec3::new(2.5, -1., 0.)));
    }
}
