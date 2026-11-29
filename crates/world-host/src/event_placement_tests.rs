//! Event-end placement through the real host and its on-disk saves: the
//! authority's own placement persists through Save/Continue exactly, with
//! no save-format change (it is the ordinary player position), and a
//! refused pose leaves the pre-event position saved.
use crate::{identity, save, Host};
use glam::{Vec2, Vec3};
use std::sync::Arc;
use world_core::{
    area::{Actor, Binding, Definition, Role},
    authority::{Authority, Command, Request},
    collision::CollisionWorld,
    event_placement::{End, Outcome, Refusal, Run, Service},
};

const GUARD: u32 = 0x010e_6010;

struct Temporary(std::path::PathBuf);
impl Temporary {
    fn new() -> Self {
        static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let path = std::env::temp_dir().join(format!(
            "ffxi-event-placement-{}-{}",
            std::process::id(),
            N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        std::fs::create_dir(&path).unwrap();
        Self(path)
    }
}
impl Drop for Temporary {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A runner whose every event keeps the player at `pose` (word 0x2013).
struct Keeps(Vec3, f32);
impl Service for Keeps {
    fn run(&self, _: &Run, _: &CollisionWorld) -> Result<End, String> {
        Ok(End {
            finished: true,
            mode: 0x2013,
            player: Some((self.0, self.1)),
            grounded: false,
            in_other_area: false,
            npcs: Vec::new(),
        })
    }
}

/// Southern San d'Oria (its opening is 230/503) on a flat floor.
fn sandoria(service: Option<Arc<dyn Service>>) -> Authority {
    let scene = world_core::campaign::SOUTHERN_SAN_DORIA;
    let authority = Authority::new_area(
        CollisionWorld::new([
            [[-60., 0., -60.], [60., 0., 60.], [60., 0., -60.]],
            [[-60., 0., -60.], [-60., 0., 60.], [60., 0., 60.]],
        ]),
        Vec2::ZERO,
        scene,
        Arc::new(
            Definition::new_with_spawn(
                Binding {
                    scene,
                    area_ordinal: 230,
                    entity_slot: 6950,
                    entity_source: 91,
                    area_source: 92,
                },
                vec![Actor {
                    id: GUARD,
                    source_row: 16,
                    name: "Guard".into(),
                    home: Vec3::new(10., 0., 10.),
                    radius: 0.3,
                    height: 1.8,
                    role: Role::Interactable,
                }],
                Vec3::ZERO,
            )
            .unwrap(),
        ),
    )
    .unwrap();
    match service {
        Some(service) => authority.with_event_service(service),
        None => authority,
    }
}

fn camera() -> save::Camera {
    save::Camera {
        yaw: 0.5,
        pitch: 0.7,
        distance: 9.,
    }
}

fn end_event(host: &mut Host) -> world_core::event_placement::Report {
    let packet = Request {
        sequence: host.next_sequence(),
        command: Command::EndEvent {
            zone: 230,
            event: 503,
        },
    }
    .encode()
    .unwrap();
    assert!(host.receive(&packet).unwrap());
    host.state().event_placement.unwrap()
}

/// Enter a new character, end the opening with `service`, save, and
/// Continue it in a fresh host with no runner. Returns (report, the pose
/// saved, the pose continued).
fn round_trip(
    service: Arc<dyn Service>,
) -> (
    world_core::event_placement::Report,
    (Vec3, f32),
    (Vec3, f32),
) {
    let root = Temporary::new();
    let store = save::SaveStore::new(&root.0, world_core::campaign::SOUTHERN_SAN_DORIA);
    let mut entry = identity::CharacterEntry::load(&root.0);
    let mut host = Host::new(sandoria(Some(service)), entry.gate(), store.clone());
    entry.enter("Traveler".into()).unwrap();
    host.begin_shared_character(&entry).unwrap();
    let report = end_event(&mut host);
    host.save(&store, camera()).unwrap();
    let saved = (host.state().player.position, host.state().player.heading);
    let checkpoint = host.authority.checkpoint();
    drop(host);
    drop(entry);
    let mut entry = identity::CharacterEntry::load(&root.0);
    let mut resumed = Host::new(sandoria(None), entry.gate(), store);
    resumed.continue_character(&mut entry).unwrap();
    assert_eq!(resumed.authority.checkpoint(), checkpoint);
    let continued = (
        resumed.state().player.position,
        resumed.state().player.heading,
    );
    // The transient report is never saved.
    assert_eq!(resumed.state().event_placement, None);
    (report, saved, continued)
}

#[test]
fn kept_event_pose_survives_save_and_continue_exactly() {
    let (report, saved, continued) =
        round_trip(Arc::new(Keeps(Vec3::new(17.375, 0.25, -8.5), 2.125)));
    assert_eq!(
        report.outcome,
        Outcome::Placed {
            position: Vec3::new(17.375, 0., -8.5),
            heading: 2.125,
            snapped: false,
        }
    );
    assert_ne!(report.before.0, saved.0, "the player moved");
    assert_eq!(saved, (Vec3::new(17.375, 0., -8.5), 2.125));
    assert_eq!(continued, saved);
}

#[test]
fn refused_event_pose_saves_and_continues_the_pre_event_pose() {
    // Inside the guard's body: refused, so the pre-event pose stays.
    let (report, saved, continued) = round_trip(Arc::new(Keeps(Vec3::new(10., 0., 10.), 1.)));
    assert_eq!(report.outcome, Outcome::Refused(Refusal::Blocked));
    assert_eq!(saved, report.before);
    assert_eq!(continued, report.before);
}
