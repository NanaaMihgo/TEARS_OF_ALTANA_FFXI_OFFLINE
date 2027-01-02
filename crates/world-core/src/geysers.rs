//! The steam geysers of Dangruf Wadi: whoever steps on one is thrown up to
//! the ledge above it.
//!
//! The spots are LandSandBoat's trigger areas (`scripts/zones/Dangruf_Wadi/
//! Zone.lua`, data only; GPL-3.0-or-later, see `NOTICE`), and the landing
//! places and times are where and when the zone's own events 10, 11 and 12
//! leave the player. The steam is the zone file's own effect (`kkj2`,
//! `kkj1`, `kkj3`), drawn by the viewer.
//!
//! ENGINE-AUTHORED: the arc between the two points is a parabola close to
//! the event's own steps, carried by the host rather than played as a
//! cutscene, so the camera stays the player's. A flight is never saved: a
//! save made in the air falls from there, as from any height.
use glam::Vec3;

/// One geyser (engine frame: y up).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Geyser {
    pub zone: u16,
    /// The spot's corners.
    pub low: Vec3,
    pub high: Vec3,
    /// Where the zone's event sets the player down.
    pub landing: Vec3,
    /// Host ticks the throw takes.
    pub ticks: u16,
}

pub const GEYSERS: [Geyser; 3] = [
    Geyser {
        zone: 191,
        low: Vec3::new(-133.5, -4., 132.6),
        high: Vec3::new(-132.7, -2., 133.8),
        landing: Vec3::new(-136.7, 0.5, 137.7),
        ticks: 68,
    },
    Geyser {
        zone: 191,
        low: Vec3::new(-213.5, -4., 92.6),
        high: Vec3::new(-212.7, -2., 94.),
        landing: Vec3::new(-215., 0.4, 95.7),
        ticks: 82,
    },
    Geyser {
        zone: 191,
        low: Vec3::new(-67.3, -4., 532.8),
        high: Vec3::new(-66.3, -2., 534.),
        landing: Vec3::new(-64.2, 0.4, 535.),
        ticks: 82,
    },
];

/// How far above the landing the arc's end would be without the pull down:
/// the events throw the player about two metres over the ledge.
const RISE: f32 = 2.;

impl Geyser {
    fn holds(&self, feet: Vec3) -> bool {
        feet.cmpge(self.low).all() && feet.cmple(self.high).all()
    }
    /// Where a body thrown from `from` is after `tick` ticks: straight up at
    /// first, then over to the landing.
    fn at(&self, from: Vec3, tick: u16) -> Vec3 {
        let t = f32::from(tick.min(self.ticks)) / f32::from(self.ticks);
        let flat = from.lerp(self.landing, t * t);
        let up = from.y + (self.landing.y - from.y) * t + 4. * RISE * t * (1. - t);
        Vec3::new(flat.x, up, flat.z)
    }
}

/// The geyser of `zone` whose spot holds `feet`.
pub fn under(zone: u16, feet: Vec3) -> Option<usize> {
    GEYSERS.iter().position(|g| g.zone == zone && g.holds(feet))
}

/// The geyser of `zone` that throws somebody at `feet` now, as seen from
/// outside: the column of air over its spot. The viewer starts its steam.
pub fn erupting(zone: u16, feet: Vec3) -> Option<usize> {
    GEYSERS.iter().position(|g| {
        let middle = (g.low + g.high) * 0.5;
        g.zone == zone
            && (feet - middle).with_y(0.).length() < 1.
            && (g.low.y..g.landing.y + RISE + 1.).contains(&feet.y)
    })
}

/// Where the geyser that holds somebody at `feet` in the air sets them down:
/// the landing of the throw whose way passes there. A throw is never saved,
/// so a save made in the air goes on from its end.
pub fn landing(zone: u16, feet: Vec3) -> Option<Vec3> {
    let from_way = |g: &Geyser| {
        let (from, to) = (((g.low + g.high) * 0.5).with_y(0.), g.landing.with_y(0.));
        let way = to - from;
        let t = ((feet.with_y(0.) - from).dot(way) / way.length_squared()).clamp(0., 1.);
        feet.with_y(0.).distance(from + way * t)
    };
    GEYSERS
        .iter()
        .find(|g| {
            g.zone == zone
                && (g.low.y..g.landing.y + RISE + 1.).contains(&feet.y)
                && from_way(g) < 1.
        })
        .map(|g| g.landing)
}

/// A throw in progress.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flight {
    geyser: usize,
    from: Vec3,
    tick: u16,
}

impl Flight {
    pub fn start(geyser: usize, from: Vec3) -> Self {
        Self {
            geyser,
            from,
            tick: 0,
        }
    }
    /// The next tick's place, and whether the throw is over with it.
    pub fn step(&mut self) -> (Vec3, bool) {
        let g = &GEYSERS[self.geyser];
        self.tick += 1;
        (g.at(self.from, self.tick), self.tick >= g.ticks)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_geyser_throws_the_player_over_its_ledge() {
        for (i, g) in GEYSERS.iter().enumerate() {
            let feet = (g.low + g.high) * 0.5;
            assert_eq!(under(g.zone, feet), Some(i));
            assert_eq!(erupting(g.zone, feet), Some(i));
            assert_eq!(under(g.zone, g.landing), None, "it does not repeat");
            // The ledges lie north of their shafts.
            assert!(g.landing.z > g.high.z, "{i}");
            assert_eq!(under(g.zone + 1, feet), None);
            let mut flight = Flight::start(i, feet);
            let (mut last, mut top) = (feet, feet.y);
            let mut ticks = 0;
            loop {
                let (at, over) = flight.step();
                assert!(at.distance(last) < 0.3, "{at} from {last}");
                last = at;
                top = top.max(at.y);
                ticks += 1;
                if over {
                    break;
                }
            }
            assert!(last.distance(g.landing) < 1e-3);
            assert_eq!(ticks, g.ticks);
            assert!(top > g.landing.y + 0.5, "{top} clears the ledge");
        }
    }
}
