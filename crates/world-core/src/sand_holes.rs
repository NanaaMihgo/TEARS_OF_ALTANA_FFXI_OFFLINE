//! The holes in the sand of the Quicksand Caves: whoever steps into the
//! middle of one sinks through it and falls to the floor below. They are the
//! only ways to the Fountain of Kings and to some of the desert's exits.
//!
//! The spots and the depths are LandSandBoat's trigger areas 30 to 34
//! (`scripts/zones/Quicksand_Caves/Zone.lua`, data only; GPL-3.0-or-later,
//! see `NOTICE`).
//!
//! ENGINE-AUTHORED: the body is set just under the sand and falls from
//! there as from any height.
use glam::Vec3;

/// One hole (engine frame: y up).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hole {
    pub zone: u16,
    /// The middle of the spot, a metre from each of its sides.
    pub middle: Vec3,
    /// The height a body is let fall from: under the sand.
    pub under: f32,
}

const fn hole(x: f32, y: f32, z: f32, under: f32) -> Hole {
    Hole {
        zone: 208,
        middle: Vec3::new(x, y, z),
        under,
    }
}

pub const HOLES: [Hole; 5] = [
    hole(496., 8., -816., 6.),
    hole(816., 8., -743., 6.),
    hole(216., -7., -16., -9.),
    hole(-296., -7., 416., -9.),
    hole(-136., -7., -176., -9.),
];

/// Where a body at `feet` in `zone` falls from, when a hole takes it.
pub fn taken(zone: u16, feet: Vec3) -> Option<Vec3> {
    HOLES
        .iter()
        .find(|h| h.zone == zone && (feet - h.middle).abs().cmple(Vec3::ONE).all())
        .map(|h| h.middle.with_y(h.under))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hole_takes_who_stands_in_its_middle_and_nobody_else() {
        for h in HOLES {
            let from = taken(h.zone, h.middle + Vec3::new(0.9, 0.5, -0.9)).unwrap();
            assert_eq!(from, h.middle.with_y(h.under));
            // Under the sand, and out of the spot: nobody is taken twice.
            assert!(from.y < h.middle.y - 1.);
            assert_eq!(taken(h.zone, from), None);
            assert_eq!(taken(h.zone, h.middle + Vec3::X * 1.1), None);
            assert_eq!(taken(h.zone + 1, h.middle), None);
        }
    }
}
