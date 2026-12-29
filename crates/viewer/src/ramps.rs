//! The drawn height of a body's spot ([`CollisionWorld::ramp`]), kept.
//!
//! The ramp looks at the ground round a spot at 25 points, and a frame asks
//! for the same body's spot several times (its body, its name, its effects,
//! the map), for every body of the area. Most stand still, so the answer is
//! kept by the spot and asked again only for a new one.
use glam::Vec3;
use std::{cell::RefCell, collections::HashMap, sync::Arc};
use world_core::collision::CollisionWorld;

/// Spots kept before all are let go (a walking body asks for a new one
/// every frame).
const KEPT: usize = 8192;

#[derive(Default)]
pub struct Ramps(RefCell<Kept>);

#[derive(Default)]
struct Kept {
    /// The ground the heights belong to.
    world: Option<Arc<CollisionWorld>>,
    heights: HashMap<[u32; 3], f32>,
}

impl Ramps {
    pub fn height(&self, world: &Arc<CollisionWorld>, at: Vec3) -> f32 {
        let mut kept = self.0.borrow_mut();
        if !kept.world.as_ref().is_some_and(|w| Arc::ptr_eq(w, world)) {
            kept.world = Some(world.clone());
            kept.heights.clear();
        } else if kept.heights.len() >= KEPT {
            kept.heights.clear();
        }
        *kept
            .heights
            .entry(at.to_array().map(f32::to_bits))
            .or_insert_with(|| world.ramp(at))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kept_heights_are_the_grounds_own() {
        let slope = |rise: f32| {
            Arc::new(CollisionWorld::new([
                [[-9., 0., -9.], [-9., 0., 9.], [9., rise, 9.]],
                [[-9., 0., -9.], [9., rise, 9.], [9., rise, -9.]],
            ]))
        };
        let (low, high) = (slope(2.), slope(6.));
        let ramps = Ramps::default();
        for i in 0..KEPT + 50 {
            let x = (i % 97) as f32 * 0.1 - 4.;
            let at = Vec3::new(x, 1. + x / 9., i as f32 * 1e-4);
            for world in [&low, &low, &high] {
                assert_eq!(ramps.height(world, at), world.ramp(at));
            }
        }
        for i in 0..KEPT + 50 {
            ramps.height(&low, Vec3::new(i as f32 * 1e-3, 1., 0.));
        }
        assert!(ramps.0.borrow().heights.len() <= KEPT);
    }
}
