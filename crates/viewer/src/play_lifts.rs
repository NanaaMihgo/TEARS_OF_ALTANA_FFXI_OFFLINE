//! Lift presentation: each lift's platform (`asset_cache::lifts`: its
//! triangles at the stop the zone file draws it at) is found in the drawn
//! zone mesh, as door parts are (`crate::cutscene::doors::bind_door`), and
//! raised or lowered to the height the authority gives
//! (`world_core::lifts::Lift::offset`).
use engine::mesh::MeshData;
use std::borrow::Cow;

pub struct PlayLifts {
    zone: u16,
    /// Per authority lift: its platform's mesh vertices (or why none).
    bound: Vec<Result<Vec<u32>, String>>,
    /// The offsets last drawn.
    offsets: Vec<f32>,
}

impl PlayLifts {
    /// For verification notes: each platform's drawn offset, or why it is
    /// not drawn moving.
    pub fn note(&self) -> String {
        let parts: Vec<String> = self
            .bound
            .iter()
            .zip(&self.offsets)
            .map(|(b, o)| match b {
                Ok(v) => format!("{o:.2} ({} vertices)", v.len()),
                Err(e) => format!("not found: {e}"),
            })
            .collect();
        format!("[{}]", parts.join(", "))
    }

    /// The drawn mesh with each platform at its last offset (`drawn` holds
    /// the same vertices as the base the platforms were found in).
    pub fn apply<'a>(&self, drawn: &'a MeshData) -> Cow<'a, MeshData> {
        if self.offsets.iter().all(|o| *o == 0.) {
            return Cow::Borrowed(drawn);
        }
        let mut mesh = drawn.clone();
        for (bound, offset) in self.bound.iter().zip(&self.offsets) {
            let Ok(vertices) = bound else { continue };
            for &v in vertices {
                if let Some(vertex) = mesh.vertices.get_mut(v as usize) {
                    vertex.position[1] += offset;
                }
            }
        }
        Cow::Owned(mesh)
    }
}

/// The drawn mesh with the platforms moved, when lifts are followed.
pub fn apply<'a>(lifts: &Option<PlayLifts>, drawn: &'a MeshData) -> Cow<'a, MeshData> {
    match lifts {
        Some(l) => l.apply(drawn),
        None => Cow::Borrowed(drawn),
    }
}

/// Follow the authority's lifts for the zone in play. Returns whether the
/// drawn zone mesh must be uploaded again (a platform moved, or the lifts
/// were dropped while one stood away from its drawn stop).
pub fn service(
    slot: &mut Option<PlayLifts>,
    state: &world_core::authority::State,
    base: Option<&MeshData>,
) -> bool {
    let drop = |slot: &mut Option<PlayLifts>| {
        slot.take()
            .is_some_and(|l| l.offsets.iter().any(|o| *o != 0.))
    };
    let (Some(base), Some(loaded), Some(zone)) =
        (base, viewer::lifts::loaded(), state.lifts.zone())
    else {
        return drop(slot);
    };
    let lifts = state.lifts.lifts();
    if lifts.is_empty() {
        return drop(slot);
    }
    let mut dropped = false;
    if slot.as_ref().is_some_and(|l| l.zone != zone) {
        dropped = drop(slot);
    }
    let follow = slot.get_or_insert_with(|| {
        let baked = loaded.lifts.zone(zone);
        let bound = lifts
            .iter()
            .map(|l| {
                let lift = baked
                    .iter()
                    .find(|b| b.tag == l.tag)
                    .ok_or("not in the lift cache")?;
                let door = asset_cache::event_doors::Door {
                    tag: lift.tag,
                    parts: lift
                        .parts
                        .iter()
                        .map(|corners| asset_cache::event_doors::Part {
                            translation: [0.; 3],
                            rotation: [0.; 3],
                            scale: [1.; 3],
                            corners: corners.clone(),
                        })
                        .collect(),
                    open: Default::default(),
                    close: Default::default(),
                };
                let parts = crate::cutscene::doors::bind_door(base, &door)?;
                Ok(parts.into_iter().flat_map(|p| p.vertices).collect())
            })
            .collect::<Vec<Result<Vec<u32>, String>>>();
        for (l, b) in lifts.iter().zip(&bound) {
            if let Err(e) = b {
                log::warn!(
                    "lift {} is not drawn moving: {e}",
                    String::from_utf8_lossy(&l.tag)
                );
            }
        }
        PlayLifts {
            zone,
            bound,
            offsets: vec![0.; lifts.len()],
        }
    });
    let tick = state.clock.ticks();
    let offsets: Vec<f32> = lifts.iter().map(|l| l.offset(tick)).collect();
    let moved = offsets != follow.offsets;
    follow.offsets = offsets;
    moved | dropped
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_platform_is_drawn_at_its_offset_and_the_rest_stays() {
        let mut base = MeshData::default();
        for y in [0., 1., 2., 3.] {
            base.vertices.push(engine::mesh::MeshVertex {
                position: [0., y, 0.],
                ..Default::default()
            });
        }
        let mut lifts = PlayLifts {
            zone: 237,
            bound: vec![Ok(vec![1, 2]), Err("not found".into())],
            offsets: vec![0., 0.],
        };
        assert!(matches!(lifts.apply(&base), Cow::Borrowed(_)));
        lifts.offsets = vec![-12., 5.];
        let drawn = lifts.apply(&base);
        let ys: Vec<f32> = drawn.vertices.iter().map(|v| v.position[1]).collect();
        assert_eq!(ys, [0., -11., -10., 3.]);
    }
}
