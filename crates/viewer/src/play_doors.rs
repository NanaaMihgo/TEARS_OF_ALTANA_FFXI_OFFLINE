//! Field door presentation (re735; private SPEC-field-doors): the
//! authority's door status writes (8 open, 9 close) start the door's owned
//! `open`/`clos` scheduler on its drawn parts in the zone mesh, with its
//! 0x0B sounds on the door, through the same door host the cutscenes use.
use crate::cutscene::doors::DoorHost;
use engine::mesh::MeshData;

pub struct PlayDoors {
    zone: u16,
    host: DoorHost,
    writes: Vec<engine::event::DoorStatus>,
    cursor: u64,
    /// The drawn mesh must be uploaded again (an event restored the base).
    pub force: bool,
}

/// Ticks after its time a door sound is no longer played.
const LATE_SOUND: f32 = 60.;
/// Status writes kept per zone visit before the host is rebuilt.
const MAX_WRITES: usize = 4096;

impl PlayDoors {
    fn new(zone: u16, cache: &asset_cache::event_doors::DoorCache) -> Self {
        Self {
            zone,
            host: DoorHost::new(cache, zone.into()),
            writes: Vec::new(),
            cursor: 0,
            force: false,
        }
    }

    /// The drawn mesh with the doors at their current pose, once one moved.
    pub fn live(&self) -> Option<&MeshData> {
        self.host.live()
    }

    pub fn service_audio(&mut self, eye: glam::Vec3, audio: Option<&crate::music::Bgm>) {
        self.host.service_audio(eye, audio);
    }
}

/// The zone mesh to draw: the field doors' live pose, else `base`.
pub fn posed<'a>(doors: &'a Option<PlayDoors>, base: &'a MeshData) -> &'a MeshData {
    doors.as_ref().and_then(|d| d.live()).unwrap_or(base)
}

/// Follow the authority's field doors for the zone in play. Returns whether
/// the drawn zone mesh must be uploaded again (a door part moved, the doors
/// were dropped, or [`PlayDoors::force`]). `base` is the zone's own drawn
/// visual mesh; `cache` the field door cache's bound door data.
pub fn service(
    slot: &mut Option<PlayDoors>,
    state: &world_core::authority::State,
    base: Option<&MeshData>,
    cache: Option<&asset_cache::event_doors::DoorCache>,
) -> bool {
    let Some(cache) = cache else {
        return slot.take().is_some_and(|d| d.live().is_some());
    };
    let zone = state
        .field_doors
        .zone()
        .filter(|_| state.field_doors.configured() && !state.field_doors.doors().is_empty());
    let Some(zone) = zone else {
        // Leaving the doors' zone: draw the zone's own (closed) mesh.
        return slot.take().is_some_and(|d| d.live().is_some());
    };
    let latest = state
        .field_doors
        .writes_after(0)
        .last()
        .map_or(0, |w| w.serial);
    let stale = slot
        .as_ref()
        .is_some_and(|d| d.zone != zone || latest < d.cursor || d.writes.len() >= MAX_WRITES);
    let mut dropped = false;
    if stale {
        dropped = slot.take().is_some_and(|d| d.live().is_some());
    }
    let doors = slot.get_or_insert_with(|| PlayDoors::new(zone, cache));
    for w in state.field_doors.writes_after(doors.cursor) {
        doors.cursor = w.serial;
        if let Some(door) = state.field_doors.door(w.id) {
            log::info!(
                "field door {:#010x} {} ({}) status {} at tick {}",
                w.id,
                door.name,
                String::from_utf8_lossy(&door.tag),
                w.status,
                w.tick
            );
            doors.writes.push(engine::event::DoorStatus {
                tick: w.tick as f32,
                actor: w.id,
                status: w.status,
            });
        }
    }
    let now = state.clock.ticks() as f32;
    doors.host.service(&doors.writes, now, None, false);
    // A door that opened or closed well before it is drawn (a gate that
    // stands open when the area is entered) is silent.
    doors.host.drop_late_sounds(now - LATE_SOUND);
    let moved = base.is_some_and(|b| doors.host.mesh(b).is_some());
    moved | std::mem::take(&mut doors.force) | dropped
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::{Vec2, Vec3};
    use world_core::authority::{Authority, Command, Request};
    use world_core::collision::CollisionWorld;
    use world_core::field_doors as fd;

    const DOOR: u32 = 0x010ed055;

    /// Metalworks (237) with the door fixture's door bound to DOOR, its box
    /// across the walk at z = 3.
    fn host() -> Authority {
        let area = std::sync::Arc::new(
            world_core::area::Definition::new_with_spawn(
                world_core::area::Binding {
                    scene: world_core::campaign::SOUTHERN_SAN_DORIA,
                    area_ordinal: 237,
                    entity_slot: 6964,
                    entity_source: 91,
                    area_source: 92,
                },
                vec![world_core::area::Actor {
                    id: 0x010ed011,
                    source_row: 16,
                    name: "Guard".into(),
                    home: Vec3::new(40., 0., -40.),
                    radius: 0.3,
                    height: 1.8,
                    role: world_core::area::Role::Interactable,
                }],
                Vec3::new(0., 0., 1.5),
            )
            .unwrap(),
        );
        Authority::new_area(
            CollisionWorld::new([
                [[-50., 0., -50.], [50., 0., 50.], [50., 0., -50.]],
                [[-50., 0., -50.], [-50., 0., 50.], [50., 0., 50.]],
            ]),
            Vec2::new(0., 1.5),
            world_core::campaign::SOUTHERN_SAN_DORIA,
            area,
        )
        .unwrap()
        .with_field_doors(std::sync::Arc::new(fd::Catalog {
            zones: vec![fd::ZoneDoors {
                zone: 237,
                doors: vec![fd::Door {
                    id: DOOR,
                    name: "Door:Cid's Lab".into(),
                    tag: *b"_6lc",
                    centre: Vec3::new(0., 1.5, 3.),
                    extent: Vec3::new(2.4, 3., 0.15),
                    yaw: 0.,
                    locked: false,
                    opens: Vec::new(),
                }],
                locked: None,
                lines: Vec::new(),
            }],
            floors: Vec::new(),
        }))
    }

    fn send(server: &mut Authority, command: Command) -> bool {
        let bytes = Request {
            sequence: server.next_sequence(),
            command,
        }
        .encode()
        .unwrap();
        server.receive(&bytes).unwrap()
    }

    #[test]
    fn an_opened_field_door_swings_its_drawn_part_and_closes_after_the_hold() {
        let (cache, base) = crate::cutscene::doors::tests::fixture();
        let mut server = host();
        let mut slot = None;
        // Nothing written yet: the zone's own mesh stays drawn.
        assert!(!service(
            &mut slot,
            server.state(),
            Some(&base),
            Some(&cache)
        ));
        assert!(slot.as_ref().unwrap().live().is_none());
        assert!(send(&mut server, Command::Interact));
        for _ in 0..35 {
            server.advance(1. / 60.).unwrap();
        }
        assert!(service(
            &mut slot,
            server.state(),
            Some(&base),
            Some(&cache)
        ));
        let drawn = slot.as_ref().unwrap().live().unwrap().clone();
        // The leaf (vertices 3..6) moved, the wall (0..3) did not.
        assert_eq!(drawn.vertices[0].position, base.vertices[0].position);
        assert_ne!(drawn.vertices[4].position, base.vertices[4].position);
        // Past the open program and the hold the server closes it; the
        // `clos` program brings the leaf back.
        for _ in 0..(fd::HOLD_TICKS + 80) {
            server.advance(1. / 60.).unwrap();
            service(&mut slot, server.state(), Some(&base), Some(&cache));
        }
        assert!(!server.state().field_doors.is_open(DOOR));
        let back = slot.as_ref().unwrap().live().unwrap();
        for (a, b) in back.vertices.iter().zip(&base.vertices) {
            for i in 0..3 {
                assert!((a.position[i] - b.position[i]).abs() < 1e-4);
            }
        }
        // Without the cache the doors are dropped and the base drawn again.
        assert!(service(&mut slot, server.state(), Some(&base), None));
        assert!(slot.is_none());
    }

    /// A gate that stands open when the area is entered: its opening is
    /// long past at the first drawn frame, which shows it open and silent.
    #[test]
    fn a_door_that_has_long_stood_open_is_drawn_open_without_its_sound() {
        let (cache, base) = crate::cutscene::doors::tests::fixture();
        let drawn = |from_the_start: bool| {
            let mut server = host();
            assert!(send(&mut server, Command::Interact));
            let mut slot = None;
            for _ in 0..300 {
                if from_the_start {
                    service(&mut slot, server.state(), Some(&base), Some(&cache));
                    slot.as_mut().unwrap().service_audio(Vec3::ZERO, None);
                }
                server.advance(1. / 60.).unwrap();
            }
            service(&mut slot, server.state(), Some(&base), Some(&cache));
            let mut doors = slot.unwrap();
            doors.service_audio(Vec3::ZERO, None);
            let leaf = doors.live().unwrap().vertices[4].position;
            (leaf, doors.host.sounds_unplayed.len())
        };
        let (seen, missed) = (drawn(true), drawn(false));
        assert_eq!(seen.0, missed.0);
        assert_ne!(seen.0, base.vertices[4].position);
        assert_eq!((seen.1, missed.1), (1, 0));
    }
}
