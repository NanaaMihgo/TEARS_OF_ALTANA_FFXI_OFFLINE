//! Zone lifts: the Metalworks elevators.
//!
//! A lift is a platform that rides between two stops in its shaft
//! (`asset_cache::lifts` bakes each one's shaft box, stop heights, ride
//! length, platform and landing gates from the owned zone file). The
//! client moves a lift only when the server sends its state; the engine is
//! the server, and its policy follows LandSandBoat's timed elevators
//! (`setElevator`, read as a behavioural reference): every
//! [`CYCLE_TICKS`] (8 Vana'diel minutes) the platform leaves its stop for
//! the other, and a landing's gate is open only while the platform stands
//! at that landing. The ride itself takes the client's ride length (the
//! `mv01`/`mv10` schedulers: 480 ticks in Metalworks).
//!
//! ENGINE: the lifts run on the host clock (the game's time, as
//! LandSandBoat aligns its elevators to Vana'diel time): a ride starts at
//! every multiple of [`CYCLE_TICKS`], toward the stop the zone file places
//! the platform at in even cycles and toward the other in odd ones, so a
//! zone's lifts move together (Metalworks' pair as a counterweight). The
//! client has no schedule of its own. The engine has no moving
//! collision. While the platforms stand, the area's collision holds their
//! floors at their stops (a flat square over each shaft's footprint;
//! [`Runtime::collision`] swaps between the area's own world and one with
//! the floors at each pair of stops), so bodies walk on and off. While
//! they ride, a body standing on a platform rides it ([`Runtime::carry`]:
//! after each movement step a body over the footprint and near the floor
//! is set on the floor). Like door state, lift state is never saved.
use crate::collision::{BodyObstacle, CollisionWorld};
use crate::field_doors::Door;
use glam::{Vec3, Vec3Swizzles};
use std::sync::Arc;

/// LandSandBoat's elevator interval: a ride starts every 8 Vana'diel
/// minutes (2.4 s each) of host ticks (60 a second).
pub const CYCLE_TICKS: u64 = 8 * 144;
/// A body this far above the platform's floor, or this far below it, is
/// standing on it (metres; the step the movement rules climb and a fall of
/// one tick at the ride's speed with margin).
const ABOVE: f32 = 0.6;
const BELOW: f32 = 1.0;
/// ENGINE: the standing platform's floor reaches this far past the shaft
/// box on every side (metres), over the gap between the box and a
/// landing's floor edge (up to half a metre in Metalworks), so a body walks
/// off without dropping into the pit. Beyond the box's sides it lies in the
/// shaft walls.
const FLOOR_LIP: f32 = 0.6;
/// ENGINE: a body this far past the box still rides (metres); less than
/// the landing gates stand outside the box, so a body on a landing is never
/// carried.
const CARRY_LIP: f32 = 0.25;

/// One lift.
#[derive(Clone, Debug, PartialEq)]
pub struct Lift {
    pub tag: [u8; 4],
    /// The shaft box: engine-frame centre, full extents, yaw.
    pub centre: Vec3,
    pub extent: Vec3,
    pub yaw: f32,
    /// Floor heights of the two stops: where the platform starts, and the
    /// other.
    pub stops: [f32; 2],
    /// Ticks one ride takes.
    pub ride: u64,
    /// Landing gates with the stop each opens onto.
    pub gates: Vec<(Door, usize)>,
}

/// Where a lift is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Place {
    /// Standing at stop 0 or 1.
    At(usize),
    /// Riding toward stop `to`, `done` of the way (0..1).
    Riding { to: usize, done: f32 },
}

impl Lift {
    /// Where the lift is at host tick `tick`: each cycle starts with a
    /// ride, to stop 0 in even cycles and to stop 1 in odd ones.
    pub fn place(&self, tick: u64) -> Place {
        let (k, t) = (tick / CYCLE_TICKS, tick % CYCLE_TICKS);
        let to = (k % 2) as usize;
        if t >= self.ride {
            Place::At(to)
        } else {
            Place::Riding {
                to,
                done: t as f32 / self.ride as f32,
            }
        }
    }

    /// The platform's floor height at `tick`.
    pub fn height(&self, tick: u64) -> f32 {
        match self.place(tick) {
            Place::At(s) => self.stops[s],
            Place::Riding { to, done } => {
                let from = self.stops[1 - to];
                from + (self.stops[to] - from) * done
            }
        }
    }

    /// How far the platform is from where the zone file draws it (stop 0).
    pub fn offset(&self, tick: u64) -> f32 {
        self.height(tick) - self.stops[0]
    }

    /// Whether engine-frame `feet` is over the platform: inside the shaft's
    /// footprint, or [`CARRY_LIP`] past it.
    pub fn over(&self, feet: Vec3) -> bool {
        let (s, c) = self.yaw.sin_cos();
        let d = feet.xz() - self.centre.xz();
        let (lx, lz) = (d.x * c - d.y * s, d.x * s + d.y * c);
        lx.abs() <= self.extent.x / 2. + CARRY_LIP && lz.abs() <= self.extent.z / 2. + CARRY_LIP
    }

    /// The platform's floor at `height`: a flat square over the shaft's
    /// footprint and [`FLOOR_LIP`] past it, facing up.
    pub fn floor(&self, height: f32) -> [[[f32; 3]; 3]; 2] {
        let (s, c) = self.yaw.sin_cos();
        let (hx, hz) = (
            self.extent.x / 2. + FLOOR_LIP,
            self.extent.z / 2. + FLOOR_LIP,
        );
        // The box's corners in the world (the inverse of `over`'s turn).
        let corner = |lx: f32, lz: f32| {
            [
                self.centre.x + lx * c + lz * s,
                height,
                self.centre.z - lx * s + lz * c,
            ]
        };
        let (a, b, cc, d) = (
            corner(-hx, -hz),
            corner(hx, -hz),
            corner(hx, hz),
            corner(-hx, hz),
        );
        [[a, cc, b], [a, d, cc]]
    }

    /// Whether a body at `feet` stands on the platform at `tick`.
    pub fn carries(&self, feet: Vec3, tick: u64) -> bool {
        let h = self.height(tick);
        self.over(feet) && feet.y <= h + ABOVE && feet.y >= h - BELOW
    }

    /// The gates closed at `tick`: every gate but the one at the stop the
    /// platform stands at.
    pub fn closed_gates(&self, tick: u64) -> impl Iterator<Item = &Door> {
        let place = self.place(tick);
        self.gates
            .iter()
            .filter(move |(_, stop)| place != Place::At(*stop))
            .map(|(d, _)| d)
    }
}

/// One zone's lifts.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct ZoneLifts {
    pub zone: u16,
    pub lifts: Vec<Lift>,
}

/// Every baked zone's lifts.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Catalog {
    pub zones: Vec<ZoneLifts>,
}

/// The area's collision with and without the platforms' floors.
#[derive(Clone)]
struct Worlds {
    zone: u16,
    /// The area's own world, and it with every platform's floor at stop 0
    /// and at stop 1.
    base: Arc<CollisionWorld>,
    stood: [Arc<CollisionWorld>; 2],
}

/// The lifts of the area in play (session state, never saved).
#[derive(Clone, Default)]
pub struct Runtime {
    catalog: Option<Arc<Catalog>>,
    zone: Option<u16>,
    worlds: Option<Worlds>,
}

impl std::fmt::Debug for Runtime {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Runtime")
            .field("configured", &self.catalog.is_some())
            .field("zone", &self.zone)
            .finish()
    }
}

impl PartialEq for Runtime {
    fn eq(&self, other: &Self) -> bool {
        self.zone == other.zone
            && match (&self.catalog, &other.catalog) {
                (Some(a), Some(b)) => Arc::ptr_eq(a, b),
                (None, None) => true,
                _ => false,
            }
    }
}

impl Runtime {
    pub fn configure(&mut self, catalog: Arc<Catalog>) {
        self.catalog = Some(catalog);
    }
    pub fn configured(&self) -> bool {
        self.catalog.is_some()
    }
    /// Follow the area in play.
    pub fn enter(&mut self, zone: Option<u16>) {
        self.zone = zone;
    }
    pub fn zone(&self) -> Option<u16> {
        self.zone
    }
    /// The lifts of the area in play.
    pub fn lifts(&self) -> &[Lift] {
        let (Some(catalog), Some(zone)) = (&self.catalog, self.zone) else {
            return &[];
        };
        catalog
            .zones
            .iter()
            .find(|z| z.zone == zone)
            .map_or(&[], |z| &z.lifts[..])
    }

    /// The closed gates near `feet` as body obstacles (a body already
    /// inside a gate's box is not held by it).
    pub fn obstacles(&self, feet: Vec3, tick: u64) -> Vec<BodyObstacle> {
        self.lifts()
            .iter()
            .filter(|l| l.centre.xz().distance(feet.xz()) < 16.)
            .flat_map(|l| l.closed_gates(tick))
            .filter(|d| !d.touches_body(feet, 0.))
            .flat_map(Door::obstacles)
            .collect()
    }

    /// The collision the area should use at `tick`, when it is not
    /// `current`: while every platform stands at the same stop, the area's
    /// own world with their floors there; while any rides, the area's own.
    /// A `current` world this runtime did not make is the area's own (a new
    /// area, or floors another system joined), and the floored worlds are
    /// built again from it.
    pub fn collision(
        &mut self,
        current: &Arc<CollisionWorld>,
        scene: u64,
        tick: u64,
    ) -> Option<Arc<CollisionWorld>> {
        let (lifts, zone) = (self.lifts().to_vec(), self.zone?);
        if lifts.is_empty() {
            self.worlds = None;
            return None;
        }
        let known = self.worlds.as_ref().is_some_and(|w| {
            w.zone == zone
                && (Arc::ptr_eq(current, &w.base)
                    || w.stood.iter().any(|s| Arc::ptr_eq(current, s)))
        });
        if !known {
            let base = current.clone();
            let stood = [0, 1].map(|stop| {
                Arc::new(
                    base.with_triangles(lifts.iter().flat_map(|l| l.floor(l.stops[stop])), scene),
                )
            });
            self.worlds = Some(Worlds { zone, base, stood });
        }
        let w = self.worlds.as_ref()?;
        let places: Vec<Place> = lifts.iter().map(|l| l.place(tick)).collect();
        let want = match places[..] {
            [Place::At(s), ..] if places.iter().all(|p| *p == Place::At(s)) => &w.stood[s],
            _ => &w.base,
        };
        (!Arc::ptr_eq(current, want)).then(|| want.clone())
    }

    /// Set a body standing on a platform on its floor at `tick`. Returns
    /// whether it rides one.
    pub fn carry(&self, feet: &mut Vec3, tick: u64) -> bool {
        match self.lifts().iter().find(|l| l.carries(*feet, tick)) {
            Some(l) => {
                feet.y = l.height(tick);
                true
            }
            None => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(crate) fn lift() -> Lift {
        let gate = |x: f32, y: f32, tag: &[u8; 4]| Door {
            id: 0,
            name: String::new(),
            tag: *tag,
            centre: Vec3::new(x, y, 0.),
            extent: Vec3::new(0.5, 2.8, 6.),
            yaw: 0.,
            locked: false,
            opens: Vec::new(),
        };
        Lift {
            tag: *b"@6l0",
            centre: Vec3::new(0., 13., 0.),
            extent: Vec3::new(5., 31., 5.),
            yaw: 0.,
            stops: [10., -2.],
            ride: 480,
            gates: vec![(gate(2.8, 11., b"_6ls"), 0), (gate(-2.8, -1., b"_6lt"), 1)],
        }
    }

    #[test]
    fn a_lift_waits_then_rides_between_its_stops_each_cycle() {
        let l = lift();
        // The even cycle: a ride up to stop 0, then standing there.
        assert!((l.height(240) - 4.).abs() < 1e-4);
        assert_eq!(l.place(480), Place::At(0));
        assert_eq!(l.height(CYCLE_TICKS - 1), 10.);
        // The first ride: down to stop 1 over the ride's 480 ticks.
        assert_eq!(l.height(CYCLE_TICKS), 10.);
        assert!((l.height(CYCLE_TICKS + 240) - 4.).abs() < 1e-4);
        assert_eq!(l.place(CYCLE_TICKS + 480), Place::At(1));
        assert_eq!(l.height(2 * CYCLE_TICKS - 1), -2.);
        // The next: back up.
        assert!((l.height(2 * CYCLE_TICKS + 120) - 1.).abs() < 1e-4);
        assert_eq!(l.place(2 * CYCLE_TICKS + 480), Place::At(0));
        assert_eq!(l.offset(2 * CYCLE_TICKS + 480), 0.);
        assert_eq!(l.offset(CYCLE_TICKS + 480), -12.);
    }

    #[test]
    fn only_the_gate_at_the_standing_stop_is_open() {
        let l = lift();
        let closed = |t| l.closed_gates(t).map(|d| d.tag).collect::<Vec<_>>();
        assert_eq!(closed(10), [*b"_6ls", *b"_6lt"]);
        assert_eq!(closed(500), [*b"_6lt"]);
        assert_eq!(closed(CYCLE_TICKS + 10), [*b"_6ls", *b"_6lt"]);
        assert_eq!(closed(CYCLE_TICKS + 480), [*b"_6ls"]);
    }

    #[test]
    fn a_body_on_the_platform_rides_it_and_one_beside_it_does_not() {
        let mut runtime = Runtime::default();
        runtime.configure(Arc::new(Catalog {
            zones: vec![ZoneLifts {
                zone: 237,
                lifts: vec![lift()],
            }],
        }));
        assert!(runtime.lifts().is_empty());
        runtime.enter(Some(237));
        let mut feet = Vec3::new(0.5, 10., 0.5);
        // Riding down: one tick's step below the floor is taken back up.
        let t = CYCLE_TICKS + 240;
        feet.y = runtime.lifts()[0].height(t) - 0.1;
        assert!(runtime.carry(&mut feet, t));
        assert!((feet.y - 4.).abs() < 1e-4);
        // Off the footprint, or far below the floor: not carried.
        let mut beside = Vec3::new(4., 4., 0.);
        assert!(!runtime.carry(&mut beside, t));
        let mut under = Vec3::new(0., -2.5, 0.);
        assert!(!runtime.carry(&mut under, t));
        // Standing at the top: the bottom gate holds a body at the bottom
        // landing out of the empty shaft.
        let at_bottom = Vec3::new(-3.5, -2., 0.);
        let walls = runtime.obstacles(at_bottom, 500);
        assert!(!walls.is_empty());
        assert!(walls.iter().any(|b| b.blocks(Vec3::new(-2.8, -2., 0.))));
        // At the bottom stop, that gate is open.
        assert!(runtime
            .obstacles(at_bottom, CYCLE_TICKS + 480)
            .iter()
            .all(|b| !b.blocks(Vec3::new(-2.8, -2., 0.))));
    }
}
