//! The trusted host's event runner for authority-side event-end placement
//! (`world_core::event_placement`, SPEC-event-host-state §2.4-2.6).
//!
//! The authority runs the events it started itself, headless, from its own
//! pre-event pose over its own collision: the private event cache's script
//! through the engine's (non-strict) event player, with the check route's
//! input policy (each page confirmed after 30 frames at 60 frames a second;
//! an opening's choice takes the highlighted option, any other event the
//! first option not yet picked). It never reads a client position.
use asset_cache::events::Events;
use engine::event::{Actor, CameraView, Player, Setup};
use formats::event::PLAYER_ACTOR;
use glam::{Vec2, Vec3};
use std::sync::{Arc, Mutex, OnceLock};
use world_core::{
    authority::Authority,
    collision::CollisionWorld,
    event_placement::{End, NpcEnd, Run, Service},
};

/// Frames at 60 a second before the run gives up (30 minutes of event time).
const MAX_FRAMES: u32 = 60 * 60 * 30;
/// Frames a page stays open before the run confirms it.
const PAGE_FRAMES: u32 = 30;

static EVENTS: OnceLock<Option<Arc<Events>>> = OnceLock::new();
static DEVELOPMENT: Mutex<Option<(u16, u16, [i32; 8])>> = Mutex::new(None);

/// The private event cache `FFXI_EVENTS` names, read once per process.
pub fn shared_events() -> Option<Arc<Events>> {
    EVENTS
        .get_or_init(|| {
            let path = std::env::var_os("FFXI_EVENTS")?;
            match asset_cache::events::read(std::path::Path::new(&path)) {
                Ok(events) => {
                    log::info!(
                        "event cache: {} zones (FFXI_EVENTS={})",
                        events.zones.len(),
                        std::path::Path::new(&path).display()
                    );
                    Some(Arc::new(events))
                }
                Err(error) => {
                    log::warn!("event cache unavailable ({error}); no event cutscenes");
                    None
                }
            }
        })
        .clone()
}

/// The host's owned lines (`world_core::owned_text`), read from the event
/// cache's message files the first time a line is asked for. Without the
/// cache no owned line is shown (one compat line each).
struct OwnedLines;

impl world_core::owned_text::Resolver for OwnedLines {
    fn line(
        &self,
        line: world_core::owned_text::Line,
        fill: &world_core::owned_text::Fill,
    ) -> Option<String> {
        static WARNED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        let Some(events) = shared_events() else {
            if WARNED.swap(true, std::sync::atomic::Ordering::Relaxed) {
                return None;
            }
            eprintln!(
                "{}",
                formats::client_profile::compat_line(
                    "message",
                    &format!("{} {}", line.zone, line.message),
                    formats::client_profile::CompatStatus::Off,
                    "no event cache (FFXI_EVENTS): owned lines not shown",
                )
            );
            return None;
        };
        asset_cache::owned_text::EventsText(events).line(line, fill)
    }
}

/// Let the host show its owned lines (`world_core::owned_text`).
pub fn install_owned_lines() {
    world_core::owned_text::install(Arc::new(OwnedLines));
}

/// Trusted development routes (`--play-event`, `--verify-event <zone>
/// <event>`): the one event no server rule starts that the authority may
/// still run and place, with its parameters.
pub fn set_development_event(zone: u16, event: u16, params: [i32; 8]) {
    *DEVELOPMENT.lock().unwrap_or_else(|e| e.into_inner()) = Some((zone, event, params));
}

/// The host's event runner over a loaded event cache.
pub struct HostEvents {
    events: Arc<Events>,
}

impl HostEvents {
    pub fn new(events: Arc<Events>) -> Self {
        Self { events }
    }
}

impl Service for HostEvents {
    fn run(&self, run: &Run, collision: &CollisionWorld) -> Result<End, String> {
        run_event(&self.events, run, collision)
    }
    fn development_params(&self, zone: u16, event: u16) -> Option<[i32; 8]> {
        DEVELOPMENT
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .filter(|(z, e, _)| (*z, *e) == (zone, event))
            .map(|(_, _, p)| p)
    }
}

/// Attach the host's event runner when the event cache is available. The
/// same loader applies it again for initial entry, Continue and destination
/// authorities; it is session configuration, not save data.
pub fn configure(authority: Authority) -> Authority {
    match shared_events() {
        Some(events) => authority.with_event_service(Arc::new(HostEvents::new(events))),
        None => authority,
    }
}

/// Run `run` to its end, headless, and read what its teardown kept.
pub fn run_event(events: &Events, run: &Run, collision: &CollisionWorld) -> Result<End, String> {
    let zone = events
        .zone(u32::from(run.zone))
        .ok_or(format!("zone {} is not in the event cache", run.zone))?;
    let (position, heading) = run.player;
    let mut actors = Vec::new();
    for id in zone.data.participants(run.event) {
        if id == PLAYER_ACTOR {
            continue;
        }
        let known = run.npcs.iter().find(|(n, _, _)| *n == id);
        let name = zone
            .names
            .get(&id)
            .cloned()
            .or_else(|| known.map(|(_, name, _)| name.clone()))
            .unwrap_or_default();
        actors.push(match known {
            // A server-placed NPC stands where the server has it.
            Some((_, _, at)) => Actor {
                id,
                name,
                position: *at,
                heading: 0.,
                spawned: false,
            },
            // An event-only actor starts at the player, hidden until shown
            // (an opening's present cast is shown from the start).
            None => {
                let present =
                    world_core::opening::present_cast(u32::from(run.zone), run.event, &name);
                Actor {
                    id,
                    name,
                    position,
                    heading: 0.,
                    spawned: !present,
                }
            }
        });
    }
    let forward = Vec3::new(heading.sin(), 0., heading.cos());
    let setup = Setup {
        player: Actor {
            id: PLAYER_ACTOR,
            name: String::new(),
            position,
            heading,
            spawned: false,
        },
        female: false,
        actors,
        camera: CameraView {
            eye: position - forward * 6. + Vec3::Y * 2.,
            target: position + Vec3::Y * 1.2,
            fov: 0.8,
            roll: 0.,
        },
        params: run.params,
    };
    let area = run.zone;
    let mut player = Player::start_with_warp_ground(
        zone.data.clone(),
        run.event,
        setup,
        &|p, player, switched| {
            switched
                .is_none()
                .then(|| collision.event_warp_ground(p, player, area))
                .flatten()
        },
    )?;
    let ground = |p: Vec3| {
        collision
            .ground(Vec2::new(p.x, p.z), p.y + 2.)
            .map(|h| h.height)
    };
    let warp = |p: Vec3, player: bool, active: Option<u16>| match active {
        None => collision.event_warp_ground(p, player, area),
        // Another area's stage has no collision here.
        Some(_) => None,
    };
    let mut page = None;
    let mut shown = 0u32;
    let mut asked: Vec<String> = Vec::new();
    let mut frames = 0u32;
    while !player.finished() && frames < MAX_FRAMES {
        player.step_with_warp_ground(1. / 60., &ground, &warp);
        frames += 1;
        let key = player
            .dialogue()
            .map(|d| (d.speaker.map(str::to_string), d.text.to_string()));
        if key != page {
            page = key;
            shown = 0;
        }
        shown += 1;
        if page.is_some() && shown >= PAGE_FRAMES {
            player.confirm();
        }
        if let Some((selected, target)) = player.choice().map(|c| {
            let t = c
                .options
                .iter()
                .position(|o| !asked.contains(o))
                .unwrap_or(0);
            if let Some(o) = c.options.get(t) {
                asked.push(o.clone());
            }
            (c.selected, t)
        }) {
            if !run.opening {
                player.choice_move(target as i32 - selected as i32);
            }
            player.choose(true);
        }
    }
    let end = player.end_presentation();
    Ok(End {
        finished: player.finished(),
        mode: end.map_or(0, |e| e.mode),
        player: end.and_then(|e| e.player_pose),
        grounded: end.is_some_and(|e| e.grounded),
        in_other_area: end.is_some_and(|e| e.in_other_area),
        npcs: player
            .npc_end_poses()
            .iter()
            .map(|p| NpcEnd {
                id: p.id,
                position: p.position,
                hidden: p.hidden,
                floating: p.floating,
            })
            .collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine::event::ZoneData;
    use formats::event::{script, text};
    use std::collections::BTreeMap;

    const GUARD: u32 = 0x010e_6010;

    /// Zone 230 whose event 77 sets mode word `word` on the player's block,
    /// warps the player to (5, 0, 6) and the guard to (7, 0, 8), and ends.
    fn events(word: i32) -> Events {
        let block = |actor, constants: Vec<i32>, code: Vec<u8>| script::Block {
            actor,
            entries: vec![
                script::Entry {
                    offset: 0,
                    id: 0xffff,
                },
                script::Entry { offset: 1, id: 77 },
            ],
            constants,
            code,
        };
        let mut player = vec![0, 0x38, 0x00, 0x80, 0x37];
        for v in [0x8001u16, 0x8002, 0x8003, 0x8004] {
            player.extend(v.to_le_bytes());
        }
        // Wait a tick so the guard warps before the end.
        player.extend([0x1c, 0x05, 0x80, 0x21]);
        let mut guard = vec![0, 0x37];
        for v in [0x8000u16, 0x8001, 0x8002, 0x8003] {
            guard.extend(v.to_le_bytes());
        }
        guard.push(0);
        let data = ZoneData {
            zone: 230,
            script: Arc::new(script::ScriptFile {
                blocks: vec![
                    block(PLAYER_ACTOR, vec![word, 5000, 6000, 0, 0, 2], player),
                    block(GUARD, vec![7000, 8000, 0, 0], guard),
                ],
            }),
            messages: Arc::new(text::MessageFile::from_strings(vec![b"\x00".to_vec()])),
            effects: Arc::new(BTreeMap::new()),
            items: Arc::new(BTreeMap::new()),
        };
        Events {
            zones: BTreeMap::from([(
                230,
                asset_cache::events::Zone {
                    data,
                    names: BTreeMap::from([(GUARD, "Guard".to_string())]),
                },
            )]),
            motions: Default::default(),
        }
    }

    fn run(event: u16) -> Run {
        Run {
            zone: 230,
            event,
            params: [0; 8],
            opening: false,
            player: (Vec3::new(1., 0., 2.), 0.),
            npcs: vec![(GUARD, "Guard".into(), Vec3::new(3., 0., 3.))],
        }
    }

    fn floor() -> CollisionWorld {
        CollisionWorld::new([
            [[-50., 0., -50.], [50., 0., 50.], [50., 0., -50.]],
            [[-50., 0., -50.], [-50., 0., 50.], [50., 0., 50.]],
        ])
    }

    #[test]
    fn runner_reads_the_kept_pose_and_npc_end_poses_from_its_own_run() {
        let end = run_event(&events(0x13), &run(77), &floor()).unwrap();
        assert!(end.finished);
        assert_eq!(end.mode, 0x2013);
        let (position, _) = end.player.expect("bit 0x1 keeps the pose");
        assert!(
            (position - Vec3::new(5., 0., 6.)).length() < 1e-3,
            "{position}"
        );
        assert!(!end.grounded && !end.in_other_area);
        assert_eq!(end.npcs.len(), 1);
        assert_eq!(end.npcs[0].id, GUARD);
        assert!((end.npcs[0].position - Vec3::new(7., 0., 8.)).length() < 1e-3);
        assert!(!end.npcs[0].hidden);
        // Without a keep bit nothing is kept.
        let end = run_event(&events(0x12), &run(77), &floor()).unwrap();
        assert_eq!(end.player, None);
        // An event the cache lacks is an error, not a placement.
        assert!(run_event(
            &events(0x13),
            &Run {
                zone: 231,
                ..run(77)
            },
            &floor()
        )
        .is_err());
    }

    #[test]
    fn development_events_take_only_the_configured_event() {
        let host = HostEvents::new(Arc::new(events(0x13)));
        set_development_event(230, 77, [4; 8]);
        assert_eq!(host.development_params(230, 77), Some([4; 8]));
        assert_eq!(host.development_params(230, 78), None);
    }
}
