//! Gate E1: zone event cutscenes in play.
//!
//! The private event cache (`FFXI_EVENTS`, `asset_cache::events`) holds the
//! owned event scripts, messages and camera/fade files; `engine::event`
//! interprets them. This module is the viewer's host side: it builds the
//! participants, locks the player's control while the event runs, poses
//! the actors, puts the event camera and fades on screen, shows the
//! messages in the owned message window (or the authored dialogue panel
//! without the owned HUD), forwards Enter/Escape/arrows, and switches the
//! music.
//!
//! **Engine-authored participants.** The client never creates actors: the
//! server spawns every event NPC. The engine is its own server, so:
//! - an event actor the area's population already has is drawn from that
//!   NPC (its model), posed by the event;
//! - any other actor the event involves (joining blocks and the zone
//!   entities its code names) is spawned for the event only with its own
//!   look (`crate::npc_body::cast_creature`, `Bodies::body`), named from the
//!   zone's owned entity names, placed at the player until a script places
//!   it, and hidden until a script shows it. One whose look is not known is
//!   not drawn.
//!
//! These placements and bodies are engine policy, not retail data.
//!
//! **Gate E2.** Event actors take their bodies from the engine's NPC look
//! table (`crate::npc_body`, the same source as the area NPCs); the event
//! motions the scripts start (ops 0x5B/0x66, from the cache's motion files)
//! play over the actor's pose through the original-clip path, op 0x6E
//! emotes through the body's emote routines; an area switch (ops 0x34/0x35)
//! to an area the viewer has not loaded is drawn under an opaque fade (the
//! text still shows); op 0x77 pins the lighting hour.
//!
//! **Gate F1.** An area switch loads the target area's landscape and ground
//! from the catalog (`SwitchedScene`): while the event's area is the
//! switched one the viewer draws that scene with the event camera (the
//! shots name its coordinates) and the event's own actors, and the ground
//! probe follows it; on op 0x35 or the end the zone's own scene returns.
//! A target the walkable catalog lacks loads from the event-only stage list
//! (`FFXI_EVENT_STAGES`, re712), which never enters the world catalog.
//! Only when the target is in neither (or fails to load) does the
//! old opaque fade remain. In openings whose cast are server-placed town
//! NPCs (`world_core::opening::PRESENT_CAST`, Bastok Markets) the spawned
//! cast is present from the start at the places its script gives it.
//! Normal cutscenes bind the strict typed named-task host. The optional
//! `FFXI_EVENT_MOTIONS` sidecar carries the actual selected PC provider
//! closure; a reached missing/unready/unsupported consumer refuses rather
//! than falling back to an absolute-time body or treating it as absent.
//! Named scheduler completion and actor-owned installed body layers have
//! separate lifetimes. The engine's nonbinding Player API is diagnostic only.
use std::sync::Arc;

use engine::event::{Actor, CameraView, Player, Setup};
use formats::event::PLAYER_ACTOR;
use glam::{Mat4, Quat, Vec2, Vec3};
use winit::keyboard::KeyCode;
pub mod doors;
mod event_motion;
mod passes;
mod skip;
mod staging;
pub mod subareas;

/// The cache, from `FFXI_EVENTS`. Unset: no events, behaviour unchanged.
pub fn load_events() -> Option<Arc<asset_cache::events::Events>> {
    // One cache per process, shared with the authority's event runner.
    viewer::event_placement::shared_events()
}

/// Whether cue `serial` has not been shown yet; it then counts as shown.
/// `seen` must be forgotten (`None`) when the host's numbers begin again: in
/// every new world, and when the state holds no cue.
pub fn unseen(seen: &mut Option<u64>, serial: u64) -> bool {
    seen.replace(serial) != Some(serial)
}

/// An event to start once the player is in its zone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Request {
    pub zone: u32,
    pub event: u16,
    /// The new character's opening: record it as seen when it ends.
    pub opening: bool,
    /// Gate N1: the event parameters the host sends (`None`: the opening
    /// parameters).
    pub params: Option<[i32; 8]>,
    /// Gate N1: a mission cue whose outcome (zone work 0x1001) the host
    /// awaits when it ends.
    pub mission: bool,
    /// Captured with this request, never looked up from a later host scene.
    pub mission_receipt: Option<u64>,
    /// The event file the event is read from when it is not `zone`'s own: a
    /// second event table of `zone` (`formats::event::SECOND_TABLES`). The
    /// event still plays in `zone`, with its entities.
    pub table: Option<u32>,
}

impl Request {
    /// The event file number: `table`, or the zone. The events cache keys
    /// a second table by its file number.
    pub fn file(&self) -> u32 {
        self.table.unwrap_or(self.zone)
    }
}

type RoutineCache = std::collections::HashMap<
    (u32, [u8; 4], usize, bool, Option<u64>),
    Option<Arc<asset_cache::original_emote::EventRoutine>>,
>;

/// One running cutscene.
pub struct Cutscene {
    named_host: Option<event_motion::Host>,
    /// Particles of event-started actor actions (FFXI_EVENT_ACTOR_EFFECTS).
    pub actor_effects: Option<crate::effects::event_actor::EventActorEffects>,
    /// Door status presentation (FFXI_EVENT_DOORS, SPEC-event-door-status).
    pub doors: Option<doors::DoorHost>,
    /// The zone's sub-area slot (FFXI_EVENT_SUBAREAS, op 0x75 sub 0).
    pub subareas: Option<subareas::SubAreaHost>,
    actor_effects_started: usize,
    /// Op 0x7D player bank starts handed to `actor_effects` so far, and of
    /// those the ones presented from a baked event-bank entry and why each
    /// other one was not (SPEC-event-player-bank-7d).
    player_banks_seen: usize,
    player_banks_presented: usize,
    player_banks_unpresented: Vec<String>,
    /// Launches of presented player banks that are 2D screen overlays,
    /// drawn in screen space (SPEC-effects-4).
    player_banks_overlay: usize,
    /// Op 0x73 / 0xAD action visual starts handed to `actor_effects` so
    /// far, those presented from a baked event-bank entry, and why each
    /// other one was not (SPEC-event-action-visual).
    action_visuals_seen: usize,
    action_visuals_presented: usize,
    action_visuals_unpresented: Vec<String>,
    /// The cast release a performer's action visual names (the original's
    /// `main` calls `sh??`), by performer, and its start on the event clock.
    releases: std::collections::HashMap<u32, (asset_cache::original_cast::Family, f32)>,
    /// The races' cast motions, for `releases` (play sets them).
    pub cast_motions: Option<Arc<asset_cache::original_cast::CastMotions>>,
    /// The last drawn camera, for update 2E distance fades.
    effects_view: Option<(Mat4, Vec3)>,
    /// Event action reactions awaiting their event tick: (tick, request).
    event_reactions: Vec<(u64, asset_cache::action_effects::scheduler::ReactionRequest)>,
    reactions_seen: usize,
    /// Reactions played on a recipient's event body, and ones whose
    /// recipient has no owned reaction bank (not played).
    pub event_reactions_played: usize,
    pub event_reactions_unplayed: usize,
    inert: std::collections::HashSet<u32>,
    pub player: Player,
    pub request: Request,
    developer_skipped: bool,
    posed_clock: f32,
    /// Event-only actors the engine spawned.
    pub spawned: Vec<crate::SceneNpc>,
    /// The last HUD canvas, re-composited under fades.
    canvas: Option<ui::hud::Canvas>,
    out: Option<ui::hud::Canvas>,
    composed: Option<[f32; 4]>,
    page: Option<(usize, String)>,
    /// The event changed the zone music.
    pub music_set: bool,
    /// Spawned actors with no body of their own: doors and markers, stage
    /// entities such as 152/44's DIRECTOR, and those whose look or rig this
    /// build lacks. Not drawn, never as a stand-in person. Their body still
    /// places them, so an action visual they perform is still presented.
    pub unrigged: std::collections::HashSet<u32>,
    /// The cache's event motion files.
    motions: asset_cache::events::Motions,
    /// Resolved event routines by (file, name, skeleton bones, creature).
    routines: RoutineCache,
    /// ENGINE: the talk gesture of someone who answers in a plain talk whose
    /// script names none, and the files it is found in (set by the host).
    pub plain_talk: Option<(
        Arc<asset_cache::events::Events>,
        crate::resident_talk::ResidentTalk,
    )>,
    /// Gate F1: the area ordinal the event switched to and its ground, once
    /// the host has loaded that area's scene.
    switched: Option<(u16, Arc<world_core::collision::CollisionWorld>)>,
    /// What the presentation-mode word did to the drawn actors.
    mode_stats: ModeStats,
    /// re691: the rest of a long frame's passes, run by `service_named`, and
    /// the frame's ground (its collision and source area ordinal).
    passes: passes::PassQueue,
    pass_ground: Option<(Arc<world_core::collision::CollisionWorld>, u16)>,
    /// The ground of the latest pass, which the actors are drawn on.
    drawn_ground: Option<Arc<world_core::collision::CollisionWorld>>,
    /// re695 player skip (`skip`): the state, whether this event offers it
    /// (the Interface settings), whether a skip ran, and the running
    /// batch (its wall-clock start and the switched area it began in).
    skip: skip::Skip,
    skip_offered: bool,
    skipped: bool,
    skip_batch: Option<(std::time::Instant, Option<u16>)>,
}

/// What an event's presentation-mode word (op 0x38, SPEC-event-host-state
/// §2) did to the drawn actors the host observed.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ModeStats {
    /// Frames on which the word hid at least one drawn non-participant.
    pub hiding_frames: u32,
    /// The non-participants the word hid on some frame.
    pub hidden: std::collections::BTreeSet<u32>,
    /// The event's actors drawn with their tint reset to neutral.
    pub neutral: std::collections::BTreeSet<u32>,
}

/// Gate F1: the landscape and ground of an area an event switches to.
pub struct SwitchedScene {
    pub ordinal: u16,
    pub name: String,
    pub terrain: engine::mesh::MeshData,
    pub visual: Option<(engine::mesh::MeshData, engine::surface::MeshSurface)>,
    pub collision: Arc<world_core::collision::CollisionWorld>,
}

impl SwitchedScene {
    /// Load the catalog area whose population binds `ordinal` (its baked
    /// bundle: drawn landscape and collision only), else (re712) the
    /// event-only stage that draws it (`FFXI_EVENT_STAGES`,
    /// `viewer::event_stages`). A catalog area always wins.
    /// re828: `ordinal` is the event's client area id; an area from 700 is
    /// the zone 444 below it (`formats::event::area_zone`).
    pub fn load(choices: &[viewer::catalog_choice::Choice], ordinal: u16) -> Result<Self, String> {
        let zone = formats::event::area_zone(u32::from(ordinal))
            .and_then(|z| u16::try_from(z).ok())
            .unwrap_or(ordinal);
        let choice = choices.iter().find(|c| {
            c.area_paths().is_some_and(|p| {
                asset_cache::area::read(std::path::Path::new(&p.population))
                    .is_ok_and(|a| a.binding().area_ordinal == zone)
            })
        });
        let (name, path) = match choice {
            Some(choice) => (choice.name.clone(), std::path::PathBuf::from(&choice.path)),
            None => {
                let stage =
                    viewer::event_stages::find(viewer::event_stages::environment()?, ordinal)
                        .ok_or(format!("area {ordinal} is not in the catalog"))?;
                (format!("{}, event stage", stage.name), stage.bundle.clone())
            }
        };
        Self::from_bundle(ordinal, name, &path)
    }

    /// re775: a baked bundle's drawn landscape and collision (the Mog House
    /// rooms are drawn the same way).
    pub fn from_bundle(ordinal: u16, name: String, path: &std::path::Path) -> Result<Self, String> {
        let bundle = asset_cache::bundle::ExplorationBundle::read(path)?;
        let terrain = bundle.terrain;
        let collision = world_core::collision::CollisionWorld::new(
            terrain
                .indices
                .as_chunks::<3>()
                .0
                .iter()
                .map(|t| t.map(|i| terrain.vertices[i as usize].position)),
        );
        Ok(Self {
            ordinal,
            name,
            terrain,
            visual: bundle.visual,
            collision: Arc::new(collision),
        })
    }

    /// A world renderer for the scene.
    pub fn renderer(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
    ) -> Result<renderer::mesh::MeshRenderer, String> {
        let mut r = renderer::mesh::MeshRenderer::new(device, format);
        match &self.visual {
            Some((mesh, surface)) => {
                r.upload_dynamic(device, queue, mesh);
                r.attach_surface(device, queue, mesh, surface)?;
            }
            None => r.upload(device, queue, &self.terrain),
        }
        Ok(r)
    }
}

/// Gate F1: the members of an opening's present cast
/// (`world_core::opening::present_cast`) that one frame draws. `actors` are
/// the event's actors as (id, name, hidden, alpha); `has_body` says whether
/// a drawn body stands for the id. A member counts whether the event spawned
/// its body or the area's population already draws it (Bastok Markets 0:
/// Mjoll, Cleades, Brygid, Brunhilde, Rabid Wolf and Zhikkom are town NPCs
/// the area stands, the other nine are spawned for the event); a check
/// counting only spawned bodies misses the ones the area draws.
pub fn drawn_cast<'a>(
    zone: u32,
    event: u16,
    actors: impl IntoIterator<Item = (u32, &'a str, bool, f32)>,
    has_body: impl Fn(u32) -> bool,
) -> Vec<u32> {
    actors
        .into_iter()
        .filter(|&(id, name, hidden, alpha)| {
            !hidden
                && alpha > 0.
                && world_core::opening::present_cast(zone, event, name)
                && has_body(id)
        })
        .map(|(id, ..)| id)
        .collect()
}

/// re915: whether an event-only actor is a bodiless scene marker: its owned
/// name is blank or the examine point's "???" (an invisible `qm` point in
/// LandSandBoat) and neither the engine's look table (`engine_look`) nor
/// LandSandBoat's (`lsb_look`) dresses it.
fn unnamed_marker(name: &str, engine_look: bool, lsb_look: impl FnOnce() -> bool) -> bool {
    matches!(name.trim(), "" | "???") && !engine_look && !lsb_look()
}

/// re924: whether an event-only cast member with a LandSandBoat model
/// (`world_core::lsb_npcs::event_model`) takes part without a body: its
/// model is the invisible marker body, or its own rig (`has_rig`: its
/// `entity:` row in the event creature registry) is not in this build. It
/// drew as a copy of the player's own body (Lilisette, the Shadow Lord and
/// the demons of the Peculiar Glint scenes, and their markers "02", "03").
fn bodiless_cast(id: u32, name: &str, has_rig: impl FnOnce() -> bool) -> bool {
    let Some(model) = world_core::lsb_npcs::event_model(id) else {
        return false;
    };
    if world_core::lsb_npcs::event_marker(id) {
        return true;
    }
    if has_rig() {
        return false;
    }
    log::warn!(
        "event actor {id:#010x} {name:?}: its model {model} has no rig in this build's event \
         registry; it takes part without a body"
    );
    true
}

/// The world-frame play camera (eye, target, FOV).
pub fn play_camera(state: &crate::play::PlayState, aspect: f32) -> CameraView {
    let (_, eye) = state.camera(aspect);
    let (target, fov) = state.camera_look();
    CameraView {
        eye,
        target,
        fov,
        roll: 0.,
    }
}

fn drawn_on(
    ground: Option<&world_core::collision::CollisionWorld>,
    view: &engine::event::ActorView,
) -> Vec3 {
    let at = view.position;
    match ground {
        Some(ground) if !view.floating => Vec3::new(at.x, ground.ramp(at), at.z),
        _ => at,
    }
}

/// The original post (LandSandBoat's npc_list row, on this area's ground)
/// of a cast member the area draws more than 1.5 m away from it.
fn original_post(
    collision: &world_core::collision::CollisionWorld,
    id: u32,
    drawn_at: Vec3,
) -> Option<(Vec3, f32)> {
    let post = world_core::lsb_npcs::stand(collision, id)?;
    let away = Vec2::new(post.x, post.z).distance(Vec2::new(drawn_at.x, drawn_at.z));
    (away > 1.5).then(|| {
        (
            post,
            world_core::lsb_npcs::row(id).map_or(0., |r| r.heading),
        )
    })
}

/// Where a cast member already stands when the event starts (feet and
/// heading), if the host has it standing in the area and visible.
///
/// The client gives a joining actor's event context the visibility its
/// entity has in the world: it starts hidden only when the server hid it,
/// and a script that finds its cast standing there never shows it. So the
/// town residents take part from their posts, visible, and only an actor
/// the area does not have waits for a show op. A double
/// (`world_core::lsb_npcs::DOUBLES`) stands where the one shown does.
fn standing(state: &crate::play::PlayState, id: u32) -> Option<(Vec3, f32)> {
    let shown = world_core::lsb_npcs::double_of(id);
    let npc = (state.npcs.iter().find(|n| n.id == id))
        .or_else(|| state.npcs.iter().find(|n| Some(n.id) == shown))?;
    if !state.npc_visible(npc.id) {
        return None;
    }
    Some(drawn_post(state, npc))
}

/// Where a standing cast member plays the event from. An event's cameras
/// and marks are written for the cast's original posts: an actor the area's
/// plan stands somewhere else (an engine-authored placement) plays it at its
/// original post, and returns afterwards.
fn drawn_post(state: &crate::play::PlayState, npc: &world_core::interaction::Npc) -> (Vec3, f32) {
    original_post(&state.collision, npc.id, npc.position).unwrap_or_else(|| {
        let heading = crate::play::npc_model(state, npc)
            .to_scale_rotation_translation()
            .1
            .to_euler(glam::EulerRot::YXZ)
            .0;
        (npc.position, heading)
    })
}

/// The gesture an event actor shows outside the strict protocol.
/// ENGINE-AUTHORED: an actor the event walks walks. A gesture it was given
/// before (Naji's talk as he comes to the President's Office) covers the
/// whole body, legs too, and would have it slide along; it shows again where
/// the walk ends.
fn gesture<T>(strict: bool, moving: bool, routine: Option<T>) -> Option<T> {
    routine.filter(|_| !strict && !moving)
}

impl Cutscene {
    /// Start `request` for the player in `state` (named `name`, female
    /// or not, with the event parameters the engine sends as the server).
    /// `spawn` builds the drawn body of an event-only actor and says whether
    /// it is the actor's own; a stand-in's only marks its place, undrawn.
    #[allow(clippy::too_many_arguments)] // Actual player endpoint joins the existing scene setup.
    pub fn start_with_player(
        events: &asset_cache::events::Events,
        request: Request,
        state: &crate::play::PlayState,
        npcs: &[crate::SceneNpc],
        (name, female, params): (&str, bool, [i32; 8]),
        aspect: f32,
        spawn: &mut dyn FnMut(u32) -> Result<(crate::SceneNpc, bool), String>,
        own_body: Option<&crate::avatar::Playback>,
    ) -> Result<Self, String> {
        let zone = events.zone(request.file()).ok_or(format!(
            "event file {} is not in the event cache",
            request.file()
        ))?;
        // Packaged play certifies scenes individually; an uncertified scene
        // keeps the non-strict path rather than refusing (and aborting) it.
        // A conquest guard's event is never one: it is a talk whose menus run
        // to its end by the player's choices, and the guard's Signet is cast
        // on the non-strict path (`releases`).
        let guard = u16::try_from(request.zone)
            .is_ok_and(|z| world_core::conquest::guard_event(z, request.event));
        let mut certified = !guard && event_motion::strict_scene(request.file(), request.event)?;
        let mut named_host = if certified {
            event_motion::Host::environment()?
        } else {
            log::info!(
                "event {}/{} is not in the certified strict scene list; non-strict named motion",
                request.file(),
                request.event
            );
            None
        };
        if let Some(host) = &named_host {
            host.bind_scene(&zone.data)?;
        }
        let mut inert_actors = std::collections::HashSet::new();
        let mut actors = Vec::new();
        let mut spawned = Vec::new();
        let mut missing_initial_state = std::collections::HashSet::new();
        let mut unrigged = std::collections::HashSet::new();
        for id in zone.data.participants(request.event) {
            if id == PLAYER_ACTOR {
                continue;
            }
            let known = state.npcs.iter().find(|n| n.id == id);
            let standing = standing(state, id);
            // re750: a town resident is a field-only body; an event that
            // names it draws its own body for it, where the resident
            // stands. re757: except the resident whose own talk event this
            // is.
            let drawn = npcs
                .iter()
                .any(|n| n.id == id && !state.resident_set_aside(n.id));
            let name = zone
                .names
                .get(&id)
                .cloned()
                .or_else(|| known.map(|n| n.name.clone()))
                .unwrap_or_default();
            let inert = named_host
                .as_mut()
                .map(|host| host.inert(&zone.data, request.event, id))
                .transpose()?
                .unwrap_or(false);
            if inert {
                inert_actors.insert(id);
            }
            // re915: an actor the owned entity table leaves unnamed, that no
            // area population draws and no look table dresses, is a scene
            // marker (camera or effect point; LandSandBoat's are `blank`
            // invisible models): it takes part without a body. It drew as a
            // copy of the player's own body (the generic fallback).
            let marker = known.is_none()
                && !drawn
                && (unnamed_marker(&name, world_core::npc_look::look(id).is_some(), || {
                    world_core::lsb_npcs::appearance(id).is_some()
                        || world_core::lsb_npcs::cast_model(id).is_some()
                }) || bodiless_cast(id, &name, || {
                    crate::npc_body::cast_creature(id, &name).is_some()
                }));
            if (inert || marker) && !drawn {
                // Exact source-bound joining00 endpoint, not a fabricated body.
                // An already populated actor keeps its ordinary presentation.
                actors.push(Actor {
                    id,
                    name,
                    position: standing.map_or(
                        known.map_or(state.player.position, |n| n.position),
                        |(position, _)| position,
                    ),
                    heading: standing.map_or(0., |(_, heading)| heading),
                    spawned: known.is_none(),
                });
                continue;
            }
            match known {
                Some(npc) if drawn => {
                    let (position, heading) = drawn_post(state, npc);
                    actors.push(Actor {
                        id,
                        name,
                        position,
                        heading,
                        spawned: false,
                    })
                }
                _ => {
                    if known.is_none() && standing.is_none() {
                        missing_initial_state.insert(id);
                    }
                    let (npc, own) = spawn(id)?;
                    if !own {
                        unrigged.insert(id);
                    }
                    spawned.push(npc);
                    // Gate F1: in an opening whose cast are server-placed
                    // town NPCs, the script places them but never shows
                    // them, so they are present from the start.
                    let present =
                        world_core::opening::present_cast(request.zone, request.event, &name);
                    let (position, heading) = standing.unwrap_or((state.player.position, 0.));
                    actors.push(Actor {
                        id,
                        name,
                        position,
                        heading,
                        spawned: standing.is_none() && !present,
                    });
                }
            }
        }
        let setup = Setup {
            player: Actor {
                id: PLAYER_ACTOR,
                name: name.to_string(),
                position: state.player.position,
                heading: state.player.heading,
                spawned: false,
            },
            female,
            actors,
            camera: play_camera(state, aspect),
            params,
        };
        let initial_area = state
            .area
            .as_ref()
            .map_or(0, |area| area.binding().area_ordinal);
        // Normal presentation binds the real task protocol. Engine-authored
        // packaged-play policy: a scene outside a supplied certified list
        // starts the legacy non-strict player, whose actor routines play
        // through the established per-actor resolver instead of being
        // refused for lack of a provider host. Without a list every scene
        // binds the strict protocol, as before.
        // A scene is certified with its event bodies; an NPC the area draws
        // with its own model (Cid, Alois: `npc_body::npc_model`) has no
        // provider in the event cache. Such a scene plays on the same
        // non-strict path as an uncertified one: refused, it did not play
        // at all while the talk's mission step was already carried out.
        let refused = named_host.as_ref().and_then(|host| {
            host.admit_scene(&zone.data, request.event, own_body, npcs, &spawned)
                .err()
        });
        if let Some(why) = refused {
            log::warn!(
                "event {}/{} plays with non-strict named motion: {why}",
                request.file(),
                request.event
            );
            named_host = None;
            certified = false;
        }
        let start = if certified {
            Player::start_strict_with_warp_ground
        } else {
            Player::start_with_warp_ground
        };
        let mut player = start(
            zone.data.clone(),
            request.event,
            setup,
            &|p, player, switched| {
                // Remote collision is not loaded during construction. Never
                // substitute the source area's floor for a switched scene.
                switched
                    .is_none()
                    .then(|| state.collision.event_warp_ground(p, player, initial_area))
                    .flatten()
            },
        )?;
        // Explicit missing-server-state policy, applied once before any stage
        // show/camera/dialogue. Script initialization and later warps win.
        staging::apply(request, &mut player, &missing_initial_state);
        // re871: the event update replies the engine serves as its server
        // (`world_core::event_updates`).
        let updates: Vec<engine::event::EventUpdate> =
            world_core::event_updates::replies(request.zone as u16, request.event)
                .map(|(option, params)| engine::event::EventUpdate { option, params })
                .collect();
        player.set_event_updates(&updates);
        // re699/re702: lip flap follows the client's message rule
        // (SPEC-event-actor-flags §6.6) by default; FFXI_FACE_SPEECH=page
        // selects re688's per-page rule.
        player.set_speech_rule(engine::face::SpeechRule::parse(
            std::env::var("FFXI_FACE_SPEECH").ok().as_deref(),
        )?);
        // re870: the engine answers the quizzes' updates (WotG mission 21).
        if let Some(q) = u16::try_from(request.zone)
            .ok()
            .and_then(|zone| world_core::wotg::quiz_replies(zone, request.event))
        {
            player.set_update_replies(engine::event::UpdateReplies::new(
                q.start,
                q.correct.to_vec(),
                q.last,
            ));
        }
        // Nyzul Isle's Vending Box: each purchase answers with the tokens
        // and the held mask after it, as the host applies it
        // (`world_core::temporary_items::vending_reply`).
        if u16::try_from(request.zone)
            .is_ok_and(|z| world_core::temporary_items::vending_menu(z, request.event))
        {
            let mut shown = params;
            player.set_update_server(engine::event::UpdateServer(Box::new(move |option| {
                shown = world_core::temporary_items::vending_reply(shown, option);
                Some(shown)
            })));
        }
        // A conquest guard's stock: each row asks for its item and whether
        // the points reach (`world_core::conquest::event_reply`).
        if u16::try_from(request.zone)
            .is_ok_and(|z| world_core::conquest::guard_event(z, request.event))
        {
            player.set_update_server(engine::event::UpdateServer(Box::new(move |option| {
                world_core::conquest::event_reply(params, option)
            })));
        }
        // re907: Masad's dice game (Boom or Bust): every move is dealt by
        // the engine's game, seeded per match.
        if u16::try_from(request.zone)
            .is_ok_and(|z| world_core::soa::boom_or_bust::serves(z, request.event))
        {
            let seed = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(1, |d| d.as_nanos() as u64);
            let mut game = world_core::soa::boom_or_bust::Game::new(seed);
            player.set_update_server(engine::event::UpdateServer(Box::new(move |option| {
                game.update(option)
            })));
        }
        log::info!(
            "event {}/{} starts: {} participants, {} spawned for the event",
            request.zone,
            request.event,
            player.actors().count(),
            spawned.len()
        );
        let actor_effects = match crate::effects::event_actor::EventActorEffects::load() {
            Some(Ok(effects)) => Some(effects),
            Some(Err(error)) => return Err(format!("Event actor effects cache: {error}")),
            None => None,
        };
        let doors = match doors::load() {
            Some(Ok(cache)) => Some(doors::DoorHost::new(&cache, request.zone)),
            Some(Err(error)) => return Err(format!("Event door cache: {error}")),
            None => None,
        };
        let subareas = match subareas::load() {
            Some(Ok(cache)) => Some(subareas::SubAreaHost::new(cache, request.zone)),
            Some(Err(error)) => return Err(format!("Event sub-area cache: {error}")),
            None => None,
        };
        Ok(Self {
            named_host,
            actor_effects,
            doors,
            subareas,
            actor_effects_started: 0,
            player_banks_seen: 0,
            player_banks_presented: 0,
            player_banks_unpresented: Vec::new(),
            player_banks_overlay: 0,
            action_visuals_seen: 0,
            action_visuals_presented: 0,
            action_visuals_unpresented: Vec::new(),
            releases: Default::default(),
            cast_motions: None,
            effects_view: None,
            event_reactions: Vec::new(),
            reactions_seen: 0,
            event_reactions_played: 0,
            event_reactions_unplayed: 0,
            developer_skipped: false,
            posed_clock: 0.,
            inert: inert_actors,
            player,
            request,
            spawned,
            canvas: None,
            out: None,
            composed: None,
            page: None,
            music_set: false,
            unrigged,
            motions: events.motions.clone(),
            routines: Default::default(),
            plain_talk: None,
            switched: None,
            mode_stats: ModeStats::default(),
            passes: Default::default(),
            pass_ground: None,
            drawn_ground: None,
            skip: skip::Skip::Off,
            skip_offered: false,
            skipped: false,
            skip_batch: None,
        })
    }

    /// re695: whether Esc offers to skip this event (the player's settings).
    pub fn offer_skip(&mut self, offered: bool) {
        self.skip_offered = offered;
    }
    /// Ask "Skip this cutscene?" as Escape does, when the settings offer a
    /// skip and nothing is asked or skipped already.
    /// Whether this event poses and places the drawn actor `id` itself.
    pub fn drives(&self, id: u32) -> bool {
        !self.inert.contains(&id) && self.player.actor(id).is_some()
    }

    pub fn ask_skip(&mut self) {
        if self.skip_offered
            && self.skip == skip::Skip::Off
            && self.player.choice().is_none()
            && !self.player.finished()
        {
            self.skip = skip::Skip::Prompt { yes: true };
        }
    }
    /// re695: a skip is fast-forwarding the event now (nothing is presented).
    pub fn skipping(&self) -> bool {
        self.skip == skip::Skip::Running || self.skip_batch.is_some()
    }
    /// re695: the player skipped some of this event.
    pub fn skipped(&self) -> bool {
        self.skipped
    }
    /// re695: between two skipped passes, whether the batch stops (see
    /// `skip::between_passes`; also the frame's wall-clock budget).
    fn skip_hold(&mut self) -> bool {
        let Some((began, area)) = self.skip_batch else {
            return false;
        };
        if self.player.named_task_failure().is_some() {
            self.skip = skip::Skip::Off;
            return true;
        }
        match skip::between_passes(&mut self.player, area) {
            skip::Hold::Continue => began.elapsed() >= skip::FRAME_BUDGET,
            skip::Hold::AreaChanged => true,
            skip::Hold::Finished => {
                if self.skip == skip::Skip::Running {
                    log::info!(
                        "event {}/{} skipped to its end at tick {:.0}",
                        self.request.zone,
                        self.request.event,
                        self.player.clock()
                    );
                }
                // Stays Running: the screen stays black until teardown.
                true
            }
            skip::Hold::Choice => {
                if self.skip == skip::Skip::Running {
                    log::info!(
                        "event {}/{} skip stopped at a choice at tick {:.0}",
                        self.request.zone,
                        self.request.event,
                        self.player.clock()
                    );
                }
                self.skip = skip::Skip::Off;
                true
            }
        }
    }

    /// One frame of the event, with the zone collision as the ground.
    /// A frame longer than one strict manager pass may span is run as
    /// fixed-step passes: this runs the first and `service_named` the rest,
    /// each after its own manager pass (re691, `passes`).
    pub fn step(&mut self, state: &crate::play::PlayState, dt: f32) {
        if state.paused || matches!(self.skip, skip::Skip::Prompt { .. }) {
            // Paused, or "Skip this cutscene?" is asked: the event waits.
            return;
        }
        let original_area = state
            .area
            .as_ref()
            .map_or(0, |area| area.binding().area_ordinal);
        if self.skip == skip::Skip::Running {
            // re695: a batch of fixed-step passes, this one and the rest run
            // by `service_named`, each after its own manager service.
            if !self.passes.is_empty() {
                return;
            }
            self.skip_batch = Some((std::time::Instant::now(), self.player.area()));
            self.pass_ground = Some((state.collision.clone(), original_area));
            if self.skip_hold() {
                return;
            }
            self.passes.fill_fixed(skip::PASSES_PER_FRAME - 1);
            self.step_pass(&state.collision, original_area, passes::FIXED_PASS);
            return;
        }
        let pass = self.passes.frame(dt);
        if !self.passes.is_empty() {
            self.pass_ground = Some((state.collision.clone(), original_area));
        }
        if let Some(pass) = pass {
            self.step_pass(&state.collision, original_area, pass);
        }
    }
    /// One event VM pass of `dt` seconds.
    fn step_pass(
        &mut self,
        area_collision: &Arc<world_core::collision::CollisionWorld>,
        original_area: u16,
        dt: f32,
    ) {
        let collision = match (&self.switched, self.player.area()) {
            (Some((ordinal, ground)), Some(area)) if *ordinal == area => ground.clone(),
            _ => area_collision.clone(),
        };
        self.drawn_ground = Some(collision.clone());
        self.player.step_with_warp_ground(
            dt,
            &|p: Vec3| {
                collision
                    .ground(Vec2::new(p.x, p.z), p.y + 2.)
                    .map(|h| h.height)
            },
            &|p, player, active_area| match active_area {
                None => area_collision.event_warp_ground(p, player, original_area),
                Some(area) => self
                    .switched
                    .as_ref()
                    .filter(|(ordinal, _)| *ordinal == area)
                    .and_then(|(_, ground)| ground.event_warp_ground(p, player, area)),
            },
        );
    }

    /// Where event actor `view` is drawn: stairs as a ramp, like every other
    /// body ([`world_core::collision::CollisionWorld::ramp`]).
    pub fn drawn_position(&self, view: &engine::event::ActorView) -> Vec3 {
        drawn_on(self.drawn_ground.as_deref(), view)
    }

    /// Preserve the explicit development shortcut for older receipt-less
    /// missions; runtime failure is never treated as played presentation.
    pub fn mission_played(&self) -> bool {
        accepted_presentation(
            &self.player,
            self.developer_skipped,
            self.request.mission_receipt.is_some(),
        )
    }
    /// An intentional development skip still marks an opening as seen.
    pub fn opening_recordable(&self) -> bool {
        accepted_presentation(&self.player, self.developer_skipped, false)
    }
    pub fn finished(&self) -> bool {
        // VM END may precede handoff of an asynchronous final start. Retain
        // this presenter until its real host has consumed/refused that work;
        // receipt completion must not race a not-yet-posed frame.
        self.player.finished()
            && (self.player.pending_named_tasks() == 0
                || self.player.named_task_failure().is_some())
    }

    /// Pose the drawn event actors (area NPCs in `npcs` and the spawned
    /// ones): event position and heading, walking/talking animation, alpha.
    /// The actual drawn avatar is the own-player named body endpoint. A
    /// missing endpoint remains a refusal when a scene really requests it.
    pub fn pose_with_player(
        &mut self,
        own_body: Option<&mut crate::avatar::Playback>,
        npcs: &mut [crate::SceneNpc],
        queue: &wgpu::Queue,
        _dt: f32,
    ) {
        let mut own_body = own_body;
        if let Some(body) = own_body.as_deref_mut() {
            // re688: the own player's blinks and lip flap on the event clock.
            body.set_event_face(
                self.player
                    .actor(formats::event::PLAYER_ACTOR)
                    .map(|v| v.face.at(self.player.clock())),
            );
        }
        // re695: a skipped frame is serviced, never presented.
        let skipping = self.skipping();
        self.service_named(own_body, npcs);
        if !skipping {
            self.present(npcs, queue);
        }
    }
    /// The frame's event-manager passes over named body work: install,
    /// advance and reply. Strict named clocks require this on every frame;
    /// it does not skin or upload any body, so checks may present bodies
    /// only when they draw (named state advances here, presentation only
    /// samples it).
    pub fn service_named(
        &mut self,
        mut own_body: Option<&mut crate::avatar::Playback>,
        npcs: &mut [crate::SceneNpc],
    ) {
        self.service_pass(own_body.as_deref_mut(), npcs);
        // The rest of a long frame: each pass is stepped and then serviced,
        // so the strict host sees a continuous fixed-step clock history.
        // A skip batch stops early at a choice, the end, an area switch or
        // its wall-clock budget (re695).
        loop {
            if self.skip_hold() {
                self.passes.clear();
            }
            let Some(pass) = self.passes.next() else {
                break;
            };
            if let Some((collision, area)) = self.pass_ground.clone() {
                self.step_pass(&collision, area, pass);
            }
            self.service_pass(own_body.as_deref_mut(), npcs);
        }
        self.pass_ground = None;
        self.skip_batch = None;
    }
    fn service_pass(
        &mut self,
        mut own_body: Option<&mut crate::avatar::Playback>,
        npcs: &mut [crate::SceneNpc],
    ) {
        if let Some(host) = &mut self.named_host {
            if let Err(error) = host.service(
                &mut self.player,
                own_body.as_deref_mut(),
                npcs,
                &mut self.spawned,
                &self.motions,
            ) {
                log::error!("Strict event named lifecycle refused: {error}");
                self.player.refuse_named_tasks(error);
            }
        }
        let missing_actor_host = self.named_host.is_none();
        for request in self.player.take_named_tasks(|request| {
            missing_actor_host || request.scope == engine::event::NamedTaskScope::Area
        }) {
            let message = format!(
                "No real named provider host consumed {:?} task {} for actor{:08x}",
                request.scope,
                String::from_utf8_lossy(&request.name),
                request.source
            );
            if let Err(error) = self.player.reply_named_task(
                &request,
                engine::event::NamedTaskReply::Unavailable(message),
            ) {
                log::error!("Named provider refusal: {error}");
                self.player.refuse_named_tasks(error);
            }
        }
        if let Err(error) = self.service_event_reactions(npcs) {
            log::error!("Event actor reaction refused: {error}");
            self.player.refuse_named_tasks(error);
        }
        if let Err(error) = self.service_actor_effects(own_body.as_deref(), npcs) {
            if self.named_host.is_some() {
                log::error!("Event actor effects refused: {error}");
                self.player.refuse_named_tasks(error);
            } else {
                // A scene off the strict path goes on without them.
                log::warn!("Event actor effects unavailable: {error}");
                self.actor_effects = None;
            }
        }
    }
    /// Play event action reactions on their recipients' event bodies at the
    /// event clock. Engine-authored presentation policy: an event actor is
    /// presented as a state-backed ordinary actor (no exclusion, suppression
    /// or alternate form), so the scheduler's context-absent category1 applies
    /// (amplitude x0.25, SPEC-action-input-reaction-increment). A self target
    /// takes the native zero-separation rule (dot 0 selects the back family);
    /// another target's automatic facing is not yet admitted.
    fn service_event_reactions(&mut self, npcs: &mut [crate::SceneNpc]) -> Result<(), String> {
        let Some(host) = self.named_host.as_ref() else {
            return Ok(());
        };
        for action in &host.actions()[self.reactions_seen.min(host.actions().len())..] {
            for reaction in &action.evaluation.reactions {
                if self.event_reactions.len() >= 1024 {
                    return Err("Event reaction capacity exceeded".into());
                }
                self.event_reactions.push((
                    action.tick as u64 + u64::from(reaction.at),
                    reaction.clone(),
                ));
            }
        }
        self.reactions_seen = host.actions().len();
        let tick = self.player.clock() as u64;
        let (due, pending): (Vec<_>, Vec<_>) = std::mem::take(&mut self.event_reactions)
            .into_iter()
            .partition(|(at, _)| *at <= tick);
        self.event_reactions = pending;
        for (at, mut request) in due {
            request.actor = Some(asset_cache::action_effects::scheduler::ReactionActor {
                state_backed: true,
                suppressed: false,
                excluded: false,
                alternate: false,
            });
            let front = if request.recipient == request.other {
                Some(0.)
            } else {
                return Err(
                    "Event reaction automatic facing toward another actor is not yet admitted"
                        .into(),
                );
            };
            let Some(resolved) = request.resolve(front)? else {
                continue;
            };
            let Some(npc) = npcs
                .iter_mut()
                .chain(self.spawned.iter_mut())
                .find(|n| n.id == request.recipient)
            else {
                self.event_reactions_unplayed += 1;
                continue;
            };
            match npc.animation.event_react(&resolved, at) {
                Ok(()) => self.event_reactions_played += 1,
                Err(error) if error.contains("no owned non-PC reaction bank") => {
                    self.event_reactions_unplayed += 1
                }
                Err(error) => return Err(error),
            }
        }
        for npc in npcs.iter_mut().chain(self.spawned.iter_mut()) {
            npc.animation.event_reaction_advance(tick)?;
        }
        Ok(())
    }
    /// Start particles for actions the named host started since the last pass
    /// and for op 0x7D player bank starts, and advance every live run against
    /// the actors' drawn event poses (the own player's from `own_body`).
    fn service_actor_effects(
        &mut self,
        own_body: Option<&crate::avatar::Playback>,
        npcs: &[crate::SceneNpc],
    ) -> Result<(), String> {
        let Some(effects) = self.actor_effects.as_mut() else {
            return Ok(());
        };
        let host = self.named_host.as_ref();
        let actions = host.map_or(&[][..], |h| h.actions());
        for action in &actions[self.actor_effects_started.min(actions.len())..] {
            // A start with no effects key stays reported as unpresented.
            let Some(key) = action.key else {
                continue;
            };
            effects.start(
                key,
                &action.program.set,
                &action.evaluation,
                action.source,
                action.target,
                action.tick,
                action.seed,
            )?;
        }
        self.actor_effects_started = actions.len();
        // SPEC-event-player-bank-7d: `main` of file W + 5112 on the player.
        // No runtime cache holds that owned file, so the event host resolves
        // no program for it: the start presents the baked event-bank entry of
        // (file, the player body's race), evaluated here on the event
        // scheduler. A body without an original skeleton may present only an
        // entry no actor point places (`skeleton_free`). Otherwise, or with
        // no entry, the start stays dispatched and not presented, with its
        // reason.
        let banks = self.player.player_bank_starts();
        for start in &banks[self.player_banks_seen.min(banks.len())..] {
            let Some(host) = host else {
                break;
            };
            let unpresented = &mut self.player_banks_unpresented;
            let mut refuse = |reason: String| {
                if unpresented.len() < 4096 {
                    unpresented.push(format!("file {}: {reason}", start.file));
                }
            };
            let Some(body) = own_body else {
                refuse("no drawn player body".into());
                continue;
            };
            let skeleton = body.action_effect_pose().is_ok();
            let race = body.look_race();
            let Ok(file) = u16::try_from(start.file) else {
                refuse("file id outside the event-bank namespace".into());
                continue;
            };
            let key = asset_cache::action_effects::Key {
                category: asset_cache::action_effects::EVENT_BANK_CATEGORY,
                action: file,
                race: race as u8,
            };
            let Some(program) = effects.event_bank_program(key) else {
                refuse(format!("no baked event-bank entry for race {}", race as u8));
                continue;
            };
            if !skeleton && !crate::effects::event_actor::skeleton_free(&program.particles) {
                refuse("its generators need the player body's original skeleton".into());
                continue;
            }
            let started = host.player_bank_start(program, start.tick)?;
            self.player_banks_overlay += crate::effects::event_actor::overlay_launches(
                &started.program.particles,
                &started.evaluation,
            );
            if effects.start(
                key,
                &started.program.set,
                &started.evaluation,
                started.source,
                started.target,
                started.tick,
                started.seed,
            )? {
                self.player_banks_presented += 1;
            } else {
                refuse("its program presents nothing".into());
            }
        }
        self.player_banks_seen = banks.len();
        // SPEC-event-action-visual: the performer starts `main` of the
        // kind's file aimed at the target. No runtime cache holds the
        // action-visual files, so a start presents the baked event-bank
        // entry of (file, the performer's drawn race), evaluated here on the
        // event scheduler. Each endpoint is placed by its own drawn body's
        // points (the root table for a body with no skeleton points). A
        // performer not drawn as a PC body, a target not drawn as a PC or
        // posable creature body, or a missing entry leaves the start recorded
        // and not presented, with its reason.
        let visuals = self.player.action_visual_starts();
        for start in &visuals[self.action_visuals_seen.min(visuals.len())..] {
            let unpresented = &mut self.action_visuals_unpresented;
            let mut refuse = |reason: String| {
                if unpresented.len() < 4096 {
                    unpresented.push(format!("file {}: {reason}", start.file));
                }
            };
            let Ok(file) = u16::try_from(start.file) else {
                refuse("file id outside the event-bank namespace".into());
                continue;
            };
            let body = |id: u32| drawn_body(id, own_body, npcs, &self.spawned);
            let (race, performer) = match body(start.source) {
                Ok(DrawnBody::Creature(_)) => {
                    refuse(format!(
                        "performer {:#010x} is a creature body, which has no race entry",
                        start.source
                    ));
                    continue;
                }
                Ok(performer @ DrawnBody::Pc { race, .. }) => (race, performer.points()),
                Err(why) => {
                    refuse(format!("performer {:#010x} {why}", start.source));
                    continue;
                }
            };
            let target = match body(start.target) {
                Ok(target) => target.points(),
                Err(why) => {
                    refuse(format!("target {:#010x} {why}", start.target));
                    continue;
                }
            };
            let key = asset_cache::action_effects::Key {
                category: asset_cache::action_effects::EVENT_BANK_CATEGORY,
                action: file,
                race,
            };
            let Some(program) = effects.event_bank_program(key) else {
                refuse(format!("no baked event-bank entry for race {race}"));
                continue;
            };
            // Nothing in the event waits on or stops an action visual, so a
            // program the event scheduler refuses stays not presented, with
            // the refusal, and the scene goes on.
            let started = match event_motion::action_visual_start(
                program,
                [start.source, start.target],
                start.tick,
                host.map_or((0, &[]), |h| h.starts()),
            ) {
                Ok(started) => started,
                Err(error) => {
                    refuse(error);
                    continue;
                }
            };
            if let Some((family, at)) = release(&started.evaluation.calls) {
                self.releases
                    .insert(start.source, (family, started.tick + f32::from(at)));
            }
            if effects.start_action_visual(
                key,
                &started.program.set,
                &started.evaluation,
                [started.source, started.target],
                [performer, target],
                started.tick,
                started.seed,
            )? {
                self.action_visuals_presented += 1;
            } else {
                refuse("its program presents nothing".into());
            }
        }
        self.action_visuals_seen = visuals.len();
        if effects.active() == 0 {
            return Ok(());
        }
        let mut poses = Vec::new();
        for id in effects.actors() {
            let Some(view) = self.player.actor(id) else {
                continue;
            };
            if id == formats::event::PLAYER_ACTOR {
                // The own player's drawn body, placed as the event draws it
                // (its event pose, scaled by its presented look size). A body
                // without an original skeleton has no bone frames: it is posed
                // only while none of its runs places a generator by a point.
                let Some(body) = own_body else {
                    continue;
                };
                let (bones, size) = match body.action_effect_pose() {
                    Ok((_, bones, size)) => (bones, size),
                    Err(_) if !effects.needs_skeleton(id) => (Vec::new(), 1.),
                    Err(_) => continue,
                };
                let scale = body.appearance().presented_scale(body.look().size());
                let scale = if scale.is_finite() && (0.5..=2.).contains(&scale) {
                    scale
                } else {
                    1.
                };
                poses.push(crate::effects::event_actor::EventActorPose {
                    entity: id,
                    world: Mat4::from_scale_rotation_translation(
                        Vec3::splat(scale),
                        Quat::from_rotation_y(view.heading),
                        drawn_on(self.drawn_ground.as_deref(), &view),
                    ),
                    bones,
                    size,
                });
                continue;
            }
            let Some(npc) = npcs.iter().chain(self.spawned.iter()).find(|n| n.id == id) else {
                continue;
            };
            let (bones, size) = match npc.animation.creature_event_bone_frames() {
                Some(bones) => (bones.map_err(|e| e.to_string())?, 1.),
                // A PC body (event bank or area routine): its drawn skeleton.
                // A PC body without an original skeleton has no bone frames:
                // it is posed only while no run places it by a point.
                None => match &npc.animation {
                    crate::npc_animation::Playback::Hume(body)
                    | crate::npc_animation::Playback::BoundHume(body)
                    | crate::npc_animation::Playback::Companion { playback: body, .. } => {
                        match body.action_effect_pose() {
                            Ok((_, bones, size)) => (bones, size),
                            Err(_) if !effects.needs_skeleton(id) => (Vec::new(), 1.),
                            Err(error) => return Err(error.to_string()),
                        }
                    }
                    _ => {
                        return Err(format!(
                            "Event actor{id:08x} effect pose needs a creature or PC body"
                        ))
                    }
                },
            };
            let model = Mat4::from_rotation_translation(
                Quat::from_rotation_y(view.heading),
                drawn_on(self.drawn_ground.as_deref(), &view),
            );
            poses.push(crate::effects::event_actor::EventActorPose {
                entity: id,
                world: model * npc.local,
                bones,
                size,
            });
        }
        effects.service(self.player.clock(), &poses, self.effects_view)
    }
    /// The camera last drawn for this event (engine view-projection and eye).
    /// Event effects read it on their next service, as a particle's cached
    /// view point is refreshed after its update program.
    /// The day fraction and host tick the event effects' particles read.
    pub fn set_effects_day(&mut self, day_phase: f32, tick: u64) {
        if let Some(effects) = self.actor_effects.as_mut() {
            effects.set_frame(day_phase, tick, Some(PLAYER_ACTOR));
        }
    }
    /// The event effects' screen flashes (update 0x60) of the latest update.
    pub fn effects_screen_flashes(
        &self,
    ) -> Vec<asset_cache::original_emote_particle::weather::ScreenFlash> {
        self.actor_effects
            .as_ref()
            .map_or_else(Vec::new, |effects| effects.screen_flashes())
    }
    pub fn set_effects_view(&mut self, view_projection: Mat4, eye: Vec3) {
        self.effects_view = Some((view_projection, eye));
    }
    /// Skin and upload every participating body at the current event clock.
    /// Body elapsed time derives from the event clock, so a redraw is not
    /// another event service and paused staging/first submission is exact.
    pub fn present(&mut self, npcs: &mut [crate::SceneNpc], queue: &wgpu::Queue) {
        let dt = (self.player.clock() - self.posed_clock).max(0.) / 60.;
        self.posed_clock = self.player.clock();
        let mut body_failure = None;
        let strict = self.player.named_tasks_strict();
        // Diagnostic only, never set by certification (re688):
        // FFXI_EVENT_CHECK_NO_FACE draws the event actors without their
        // blinks and lip flap (an A/B reference for face captures).
        let faces = std::env::var_os("FFXI_EVENT_CHECK_NO_FACE").is_none();
        let (player, spawned) = (&self.player, &mut self.spawned);
        let ground = self.drawn_ground.clone();
        let clock = player.clock();
        if let Some((events, talk)) = self.plain_talk.as_mut().filter(|_| !strict) {
            // Two people and no event camera: not a scene, just an answer.
            let plain = player.camera().is_none()
                && player.actors().count() == 2
                && player
                    .actors()
                    .all(|a| a.routine.is_none() && a.emote.is_none());
            let line = player.dialogue().filter(|_| plain).and_then(|d| {
                let speaker = player.actors().find(|a| a.talking && !a.moving)?;
                // A script's lines all open on page 0: tell them apart by text.
                let mut hash = std::hash::DefaultHasher::new();
                std::hash::Hash::hash(&(d.page, d.text), &mut hash);
                let key = std::hash::Hasher::finish(&hash) as usize;
                Some((speaker.id, key, d.text))
            });
            talk.observe(line, glam::Vec3::ZERO, dt, Some(events), |id| {
                npcs.iter()
                    .chain(spawned.iter())
                    .find(|n| n.id == id)
                    .map(|n| &n.animation)
            });
        }
        for npc in npcs.iter_mut().chain(spawned.iter_mut()) {
            if self.inert.contains(&npc.id) {
                continue;
            }
            let Some(view) = player.actor(npc.id) else {
                continue;
            };
            let model = Mat4::from_rotation_translation(
                Quat::from_rotation_y(view.heading),
                drawn_on(ground.as_deref(), &view),
            );
            let body = match &npc.animation {
                crate::npc_animation::Playback::Hume(p)
                | crate::npc_animation::Playback::BoundHume(p) => Some((
                    p.bone_count(),
                    false,
                    p.character().canonical_taru_event_rig().ok(),
                )),
                crate::npc_animation::Playback::Creature { rig, .. } => {
                    Some((rig.bone_count(), true, None))
                }
                _ => None,
            };
            let gesture = gesture(strict, view.moving, view.routine);
            let routine = gesture.and_then(|m| {
                let (bones, creature, rig) = body?;
                let rig = rig
                    .filter(|_| asset_cache::original_emote::TaruEventRig::certified_file(m.file));
                let found = self
                    .routines
                    .entry((m.file, m.name, bones, creature, rig.map(|r| r.identity())))
                    .or_insert_with(|| {
                        let bytes = self.motions.get(&m.file)?;
                        let resolved = if let Some(rig) = rig {
                            // Exact canonical93 rig/resource; core0/1 only.
                            // Garment metadata/companions remain unadmitted.
                            asset_cache::original_emote::EventRoutine::resolve_taru_pc_core(
                                bytes, m.file, m.name, &rig,
                            )
                        } else if creature {
                            asset_cache::original_emote::EventRoutine::resolve_creature(
                                bytes, m.name, bones,
                            )
                        } else {
                            asset_cache::original_emote::EventRoutine::resolve(bytes, m.name, bones)
                        };
                        match resolved {
                            Ok(r) => Some(Arc::new(r)),
                            Err(error) => {
                                log::warn!(
                                    "event motion {} {:?}, {bones} bones: {error}",
                                    m.file,
                                    m.name
                                );
                                None
                            }
                        }
                    })
                    .clone()?;
                let ticks = clock - m.start;
                found
                    .window()
                    .is_none_or(|w| ticks < w)
                    .then_some((found, ticks))
            });
            let routine = routine.or_else(|| {
                let (_, talk) = self.plain_talk.as_ref()?;
                talk.gesture(npc.id)
            });
            if let crate::npc_animation::Playback::Hume(p)
            | crate::npc_animation::Playback::BoundHume(p) = &mut npc.animation
            {
                let emote = view.emote.and_then(|e| {
                    let kind = world_core::emote::Kind::ALL
                        .into_iter()
                        .find(|k| k.command_id() == e.id)?;
                    let elapsed = (clock - e.start).max(0.) as u16;
                    (elapsed < kind.ticks()).then_some(world_core::emote::Active { kind, elapsed })
                });
                let cast = self
                    .releases
                    .get(&npc.id)
                    .filter(|(_, start)| !strict && clock >= *start)
                    .map(|(family, start)| (*family, clock - start));
                let casting = p.set_event_release(self.cast_motions.as_ref(), cast);
                let playing = casting || routine.is_some() || strict && p.has_event_bodies();
                // A playing routine is the talk; the frozen dialogue pose
                // is only for speakers without one.
                // Nor for a speaker the event walks while its window waits.
                p.set_dialogue(view.talking && !view.moving && !playing && emote.is_none());
                // re688: blinks and lip flap on the event clock.
                p.set_event_face(Some(if faces {
                    view.face.at(clock)
                } else {
                    Default::default()
                }));
                if !strict {
                    // The cast shows alone, over any gesture under way.
                    p.set_event_motion(routine.filter(|_| !casting));
                }
                p.observe_position(view.position, view.moving, dt);
                let mesh = match p.update_action(view.moving, dt > 0., dt, emote, None) {
                    Ok(None) if playing => p.mesh().map(Some),
                    other => other,
                };
                match mesh {
                    Ok(Some(mesh)) => {
                        if let Err(error) = npc.renderer.update_dynamic(queue, &mesh) {
                            log::warn!("event actor animation: {error}");
                            body_failure.get_or_insert(error);
                        }
                    }
                    Ok(None) => {}
                    Err(error) => {
                        log::warn!("event actor animation: {error}");
                        body_failure.get_or_insert(error.to_string());
                    }
                }
            } else if let crate::npc_animation::Playback::Creature {
                rig, motion, frame, ..
            } = &mut npc.animation
            {
                let selected = if view.moving {
                    asset_cache::creature::Motion::Move
                } else {
                    asset_cache::creature::Motion::Idle
                };
                if *motion != selected {
                    *motion = selected;
                    *frame = 0.;
                }
                // re891: wall-clock seconds at the clip's own rate.
                if let (Ok(per_tick), Ok(period)) =
                    (rig.frames_per_tick(selected), rig.period(selected))
                {
                    *frame =
                        crate::npc_animation::advance_clip(*frame, dt, per_tick, 1., period, true);
                }
                let mesh = if strict {
                    // The strict event composition, with any event-started
                    // reaction overlaid on the event body.
                    match npc.animation.creature_event_mesh() {
                        Some(mesh) => mesh,
                        None => Err("strict creature event body changed class".into()),
                    }
                } else {
                    let crate::npc_animation::Playback::Creature {
                        rig, motion, frame, ..
                    } = &npc.animation
                    else {
                        unreachable!()
                    };
                    match routine {
                        Some((routine, ticks)) => rig.event_mesh(*motion, *frame, &routine, ticks),
                        None => rig.mesh(*motion, *frame),
                    }
                    .map_err(|e| e.to_string())
                };
                match mesh {
                    Ok(mesh) => {
                        if let Err(error) = npc.renderer.update_dynamic(queue, &mesh) {
                            log::warn!("event creature upload: {error}");
                            body_failure.get_or_insert(error);
                        }
                    }
                    Err(error) => {
                        log::warn!("event creature animation: {error}");
                        body_failure.get_or_insert(error.to_string());
                    }
                }
            }
            npc.renderer.set_model(model * npc.local);
            npc.renderer
                .set_layer_opacity(if self.unrigged.contains(&npc.id) {
                    0.
                } else {
                    view.alpha
                });
        }
        if strict {
            if let Some(error) = body_failure {
                self.player
                    .refuse_named_tasks(format!("Event body presentation failed: {error}"));
            }
        }
    }

    /// Return retained participants to their ordinary host-controlled bodies.
    /// Ending an event must clear its routine, dialogue pose and opacity even
    /// when the next field frame is paused. This does not advance any clock.
    pub fn release_player(&self, body: &mut crate::avatar::Playback) {
        body.clear_event_bodies();
        body.set_dialogue(false);
        body.set_event_face(None);
    }
    pub fn release_actors(
        &self,
        npcs: &mut [crate::SceneNpc],
        state: &crate::play::PlayState,
        queue: &wgpu::Queue,
    ) -> Result<(), String> {
        let mut failure = None;
        for npc in npcs
            .iter_mut()
            .filter(|npc| self.player.actor(npc.id).is_some() && !self.inert.contains(&npc.id))
        {
            if let crate::npc_animation::Playback::Hume(body)
            | crate::npc_animation::Playback::BoundHume(body) = &mut npc.animation
            {
                body.clear_event_bodies();
                body.set_dialogue(false);
                body.set_event_face(None);
            } else if let crate::npc_animation::Playback::Creature { event_body, .. } =
                &mut npc.animation
            {
                *event_body = Default::default();
            }
            npc.animation.end_event_reaction();
            if let Some(actor) = state.npcs.iter().find(|actor| actor.id == npc.id) {
                npc.renderer
                    .set_model(crate::play::npc_model(state, actor) * npc.local);
            }
            npc.renderer
                .set_layer_opacity(npc.animation.defeat_alpha(state, npc.id).unwrap_or(1.));
            if let Err(error) = npc
                .animation
                .mesh()
                .map_err(|error| error.to_string())
                .and_then(|mesh| npc.renderer.update_dynamic(queue, &mesh))
            {
                failure.get_or_insert(error);
            }
        }
        failure.map_or(Ok(()), Err)
    }

    /// The event camera, as the play camera's view-projection and eye.
    pub fn camera(&self, aspect: f32) -> Option<(Mat4, Vec3)> {
        let c = self.player.camera()?;
        let forward = (c.target - c.eye).normalize_or_zero();
        if forward == Vec3::ZERO {
            return None;
        }
        let up = Quat::from_axis_angle(forward, c.roll) * Vec3::Y;
        let aspect = if aspect.is_finite() && aspect > 0. {
            aspect
        } else {
            16. / 9.
        };
        Some((
            renderer::perspective(c.fov, aspect, crate::play::follow_camera::NEAR, 2500.)
                * Mat4::look_at_rh(c.eye, c.target, up),
            c.eye,
        ))
    }

    /// The message window for the owned HUD.
    pub fn window(&self) -> Option<ui::field::EventWindow> {
        match self.skip {
            skip::Skip::Prompt { yes } => {
                return Some(ui::field::EventWindow {
                    lines: vec![skip::PROMPT.into()],
                    options: skip::OPTIONS.map(String::from).to_vec(),
                    selected: usize::from(!yes),
                    ..Default::default()
                })
            }
            skip::Skip::Running => {
                return Some(ui::field::EventWindow {
                    lines: vec![skip::RUNNING.into()],
                    ..Default::default()
                })
            }
            skip::Skip::Off => {}
        }
        let mut lines = Vec::new();
        let mut position = (None, None);
        if let Some(d) = self.player.dialogue() {
            position = d.window;
            let text = match d.speaker {
                Some(name) => format!("{name} : {}", d.text),
                None => d.text.to_string(),
            };
            lines.extend(text.lines().map(str::to_string));
        }
        if let Some(c) = self.player.choice() {
            lines.extend(c.question.lines().map(str::to_string));
            return Some(ui::field::EventWindow {
                lines,
                options: c.options.to_vec(),
                items: c.items.to_vec(),
                selected: c.selected,
                position,
            });
        }
        Some(ui::field::EventWindow {
            lines,
            position,
            ..Default::default()
        })
    }

    /// The authored HUD's modal (no owned HUD).
    pub fn modal(&self) -> Option<ui::game::Modal> {
        match self.skip {
            skip::Skip::Prompt { yes } => {
                return Some(ui::game::Modal::Passage {
                    title: skip::PROMPT.into(),
                    status: Vec::new(),
                    choices: skip::OPTIONS
                        .iter()
                        .enumerate()
                        .map(|(i, label)| ui::game::ServiceChoice {
                            id: i as u8,
                            label: if (i == 0) == yes {
                                format!("> {label}")
                            } else {
                                label.to_string()
                            },
                            blocker: None,
                        })
                        .collect(),
                    close: "Cancel".into(),
                })
            }
            skip::Skip::Running => {
                return Some(ui::game::Modal::Dialogue {
                    actor: 0,
                    speaker: String::new(),
                    body: skip::RUNNING.into(),
                    reward: None,
                    supplies: None,
                    trade: None,
                    battlefield: None,
                    trial: None,
                    transport: None,
                })
            }
            skip::Skip::Off => {}
        }
        if let Some(c) = self.player.choice() {
            return Some(ui::game::Modal::Passage {
                title: c.question.replace('\n', " "),
                status: Vec::new(),
                choices: c
                    .options
                    .iter()
                    .enumerate()
                    .map(|(i, label)| ui::game::ServiceChoice {
                        id: i as u8,
                        label: if i == c.selected {
                            format!("> {label}")
                        } else {
                            label.clone()
                        },
                        blocker: None,
                    })
                    .collect(),
                close: "Cancel".into(),
            });
        }
        let d = self.player.dialogue()?;
        Some(ui::game::Modal::Dialogue {
            actor: 0,
            speaker: d.speaker.unwrap_or("").to_string(),
            body: d.text.replace('\n', " "),
            reward: None,
            supplies: None,
            trade: None,
            battlefield: None,
            trial: None,
            transport: None,
        })
    }

    /// The open page: who speaks, and the words.
    pub fn speech(&self) -> Option<(Option<&str>, &str)> {
        self.player.dialogue().map(|d| (d.speaker, d.text))
    }

    /// True when the open page changed since the last call (the HUD resets
    /// its wrapped-page cursor then).
    pub fn page_changed(&mut self) -> bool {
        let now = self.player.dialogue().map(|d| (d.page, d.text.to_string()));
        if now != self.page {
            self.page = now;
            true
        } else {
            false
        }
    }

    /// A key during the event. Every key is consumed: control is locked.
    /// Enter/E/Numpad Enter confirm or pick; Escape cancels a choice, or
    /// (re695, when the settings allow) asks "Skip this cutscene?";
    /// arrows move the highlight; Shift+Escape ends the event
    /// (development skip).
    pub fn key(&mut self, key: KeyCode, repeat: bool, shift: bool) {
        if !(shift && key == KeyCode::Escape) {
            match self.skip {
                skip::Skip::Running => return,
                skip::Skip::Prompt { yes } => {
                    if repeat {
                        return;
                    }
                    match key {
                        KeyCode::ArrowUp | KeyCode::ArrowDown => {
                            self.skip = skip::Skip::Prompt { yes: !yes };
                        }
                        KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::KeyE if yes => {
                            log::info!(
                                "event {}/{} skip requested at tick {:.0}",
                                self.request.zone,
                                self.request.event,
                                self.player.clock()
                            );
                            self.skip = skip::Skip::Running;
                            self.skipped = true;
                        }
                        KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::KeyE | KeyCode::Escape => {
                            self.skip = skip::Skip::Off;
                        }
                        _ => {}
                    }
                    return;
                }
                skip::Skip::Off => {}
            }
        }
        if repeat {
            if matches!(key, KeyCode::ArrowUp | KeyCode::ArrowDown) {
                self.arrow(key);
            }
            return;
        }
        match key {
            KeyCode::Escape if shift => {
                self.developer_skipped |=
                    !self.player.finished() && self.player.named_task_failure().is_none();
                log::info!(
                    "event {}/{} skipped (Shift+Escape)",
                    self.request.zone,
                    self.request.event
                );
                self.player.abort();
            }
            KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::KeyE => {
                if self.player.choice().is_some() {
                    self.player.choose(true);
                } else {
                    self.player.confirm();
                }
            }
            KeyCode::Escape => {
                if self.player.choice().is_some() {
                    self.player.choose(false);
                } else if self.skip_offered && !self.player.finished() {
                    self.skip = skip::Skip::Prompt { yes: true };
                }
            }
            KeyCode::ArrowUp | KeyCode::ArrowDown => self.arrow(key),
            _ => {}
        }
    }

    fn arrow(&mut self, key: KeyCode) {
        self.player
            .choice_move(if key == KeyCode::ArrowUp { -1 } else { 1 });
    }

    /// The HUD canvas to upload this frame, with the screen fade composed
    /// over it. `fresh` is the HUD's new canvas, if it changed.
    pub fn compose(&mut self, fresh: Option<&ui::hud::Canvas>) -> Option<&ui::hud::Canvas> {
        let fade = self.fade();
        if let Some(c) = fresh {
            self.canvas = Some(c.clone());
        } else if self.composed == Some(fade) {
            return None;
        }
        self.composed = Some(fade);
        let mut out = self.canvas.clone()?;
        fade_canvas(&mut out, fade);
        self.out = Some(out);
        self.out.as_ref()
    }
}

impl Cutscene {
    /// The screen fade, opaque while the scene is switched to an area the
    /// viewer has not loaded (ops 0x34/0x35: the camera shots name that
    /// area's coordinates, so drawing this zone would show the wrong place).
    pub fn fade(&self) -> [f32; 4] {
        // re695: a skip presents nothing of the event, only black.
        if self.skip == skip::Skip::Running
            || self.player.area().is_some() && self.switched_area().is_none()
        {
            [0., 0., 0., 1.]
        } else {
            self.player.fade()
        }
    }

    /// Gate F1: the area the event has switched to (ops 0x34/0x35), if any.
    pub fn area_switch(&self) -> Option<u16> {
        self.player.area()
    }

    /// Gate F1: the host loaded the switched area's scene (its ground).
    pub fn set_switched(
        &mut self,
        ordinal: u16,
        ground: Arc<world_core::collision::CollisionWorld>,
    ) {
        self.switched = Some((ordinal, ground));
    }

    /// The switched area while its scene is loaded and current: the host
    /// draws that scene (and only the event's actors) instead of the zone.
    pub fn switched_area(&self) -> Option<u16> {
        let (ordinal, _) = self.switched.as_ref()?;
        (self.player.area() == Some(*ordinal)).then_some(*ordinal)
    }

    /// Event routines resolved so far: (playable on the actor's body, not
    /// playable: missing, or clips for another skeleton).
    pub fn strict_named_motion(&self) -> bool {
        self.player.named_tasks_strict() && self.named_host.is_some()
    }
    /// Whether this scene runs under the strict named host when a provider
    /// cache is supplied (the `FFXI_EVENT_STRICT_SCENES` coverage gate).
    pub fn scene_certified(zone: u32, event: u16) -> Result<bool, String> {
        event_motion::strict_scene(zone, event)
    }
    /// (79 family selects applied, not applied), peak live 2E/2F
    /// contributions on one actor, and contributions still live now.
    pub fn actor_state_report(&self) -> ((usize, usize), [u32; 2], usize) {
        self.named_host.as_ref().map_or(((0, 0), [0; 2], 0), |h| {
            (h.family_stats(), h.counter_peak(), h.live_counters())
        })
    }
    /// Area-task starts that were no-ops (name absent from the current
    /// area's file, or an endpoint not participating).
    pub fn area_task_noops(&self) -> usize {
        self.named_host.as_ref().map_or(0, |h| h.area_noops())
    }
    /// The strict report's actor-flag line (SPEC-event-actor-flags): every
    /// 7C/81/84/86/92/94/95/96 write, and the names hidden at the end.
    /// re688: the face line (blinks and lip flap on the event clock).
    pub fn face_report(&self) -> String {
        face_line(&self.player.face_report())
    }
    pub fn actor_flag_report(&self) -> String {
        actor_flag_line(self.player.actor_flag_writes())
    }
    /// The event host-state ops (SPEC-event-host-state).
    pub fn host_state_report(&self) -> String {
        host_state_line(
            self.player.host_writes(),
            self.player.interaction_hold(),
            self.player.sub_area(),
            self.subareas.is_some(),
        )
    }
    /// Op 0x38's hide bits (SPEC-event-host-state §2): whether the drawn
    /// actor `id` is a non-participant the event's mode word hides this
    /// frame; its class (PC or NPC) is `play::presentation_class`'s. The
    /// host skips drawing it (and its name).
    pub fn hides_in(&self, state: &crate::play::PlayState, id: u32) -> bool {
        self.player
            .hides_as(id, crate::play::presentation_class(state, id))
    }
    /// Whether the event draws actor `id` with a neutral tint (bit 0x200
    /// clear when the event went live).
    pub fn neutral_tint(&self, id: u32) -> bool {
        self.player.neutral_tint(id)
    }
    /// Count this frame's hidden non-participants and neutral-tinted event
    /// actors among the drawable actors `ids`.
    pub fn observe_presentation(&mut self, ids: impl IntoIterator<Item = u32>) {
        let mut hid = false;
        for id in ids {
            if self.player.hides_non_participant(id) {
                hid = true;
                self.mode_stats.hidden.insert(id);
            } else if self.player.neutral_tint(id) {
                self.mode_stats.neutral.insert(id);
            }
        }
        self.mode_stats.hiding_frames += u32::from(hid);
    }
    /// The strict report's presentation-mode line.
    pub fn presentation_report(&self) -> String {
        presentation_line(
            self.player.host_writes(),
            &self.mode_stats,
            self.player.end_presentation(),
        )
    }
    /// Ops 0x73/0xAD action visual starts (SPEC-event-action-visual).
    pub fn action_visual_report(&self) -> String {
        action_visual_line(
            self.player.action_visual_starts(),
            self.actor_effects.is_some(),
            self.action_visuals_presented,
            &self.action_visuals_unpresented,
        )
    }
    /// (75 weapon-visibility requests applied, not applied because the
    /// source body has no weapon assembly).
    pub fn weapon_visibility_report(&self) -> (usize, usize) {
        self.named_host
            .as_ref()
            .map_or((0, 0), |h| h.visibility_stats())
    }
    /// Op 0x7D player bank starts presented from a baked event-bank entry,
    /// the reason each other handed start was not presented, and the
    /// presented launches that are 2D screen overlays (drawn in screen space).
    pub fn player_bank_report(&self) -> (usize, &[String], usize) {
        (
            self.player_banks_presented,
            &self.player_banks_unpresented,
            self.player_banks_overlay,
        )
    }
    /// Advance door status presentation to the event clock and return the
    /// zone mesh with the doors posed, when a door part moved this frame.
    /// `base` is the drawn zone visual mesh (`None`: doors are counted, not
    /// drawn).
    pub fn service_doors(
        &mut self,
        base: Option<&engine::mesh::MeshData>,
    ) -> Option<&engine::mesh::MeshData> {
        let host = self.doors.as_mut()?;
        let target = self.player.camera().map(|c| c.target);
        host.service(
            self.player.door_statuses(),
            self.player.clock(),
            target,
            self.player.area().is_some(),
        );
        host.mesh(base?)
    }
    /// Apply this step's sub-area writes (op 0x75 sub 0): whether the drawn
    /// sub-area model changed. Call after each step.
    pub fn service_subareas(&mut self) -> bool {
        let area = self.player.area();
        match self.subareas.as_mut() {
            Some(host) => {
                host.service(self.player.host_writes(), area);
                host.take_model_changed()
            }
            None => false,
        }
    }

    /// The sub-area model drawn now, with the zone mesh.
    pub fn sub_area_model(&self) -> Option<&Arc<asset_cache::event_subareas::SubAreaModel>> {
        self.subareas.as_ref()?.drawn()
    }

    /// The zone's drawn visual mesh, when it must be uploaded again: a door
    /// part moved ([`Cutscene::service_doors`]) or the sub-area slot changed
    /// the stand-ins it hides. `base` is the zone's own drawn visual mesh.
    pub fn service_world_mesh<'a>(
        &'a mut self,
        base: Option<&'a engine::mesh::MeshData>,
    ) -> Option<std::borrow::Cow<'a, engine::mesh::MeshData>> {
        let doors_moved = self.service_doors(base).is_some();
        let hide_changed = self
            .subareas
            .as_mut()
            .is_some_and(|h| h.take_zone_changed());
        if !doors_moved && !hide_changed {
            return None;
        }
        let base = base?;
        let posed = self.doors.as_ref().and_then(|d| d.live()).unwrap_or(base);
        match self.subareas.as_mut().and_then(|h| h.hidden_vertices(base)) {
            Some(hidden) => Some(std::borrow::Cow::Owned(subareas::collapse(posed, hidden))),
            None => Some(std::borrow::Cow::Borrowed(posed)),
        }
    }

    /// The report line for the zone's sub-area slot (op 0x75 sub 0).
    pub fn sub_area_report(&self) -> String {
        let swaps = self
            .player
            .host_writes()
            .iter()
            .filter(|w| matches!(w.what, engine::event::HostOp::SubAreaModel { .. }))
            .count();
        if swaps == 0 {
            return "none".into();
        }
        let Some(host) = &self.subareas else {
            return format!("{swaps} swaps; not drawn (FFXI_EVENT_SUBAREAS not supplied)");
        };
        let notes = host.stand_in_notes();
        format!(
            "{swaps} swaps [{}]; drawn with the zone mesh and {}, collision unchanged; zone stand-ins [{}]; released by an area switch {}; drawn at the end {}",
            host.swaps.join(", "),
            if host.environment_swaps == 0 {
                "the world light".to_string()
            } else {
                format!(
                    "the area's ev10 environment ({} swaps), else the world light",
                    host.environment_swaps
                )
            },
            if notes.is_empty() {
                "none".into()
            } else {
                notes.join(", ")
            },
            host.released,
            host.drawn()
                .map_or("none".into(), |m| m.area.to_string())
        )
    }
    /// Start due door sounds (0x0B) through `audio` at listener `eye`.
    pub fn service_door_audio(&mut self, eye: Vec3, audio: Option<&crate::music::Bgm>) {
        if let Some(host) = self.doors.as_mut() {
            host.service_audio(eye, audio);
        }
    }
    /// The report line for door animation-status writes.
    pub fn door_report(&self) -> String {
        let writes = self.player.door_statuses();
        if writes.is_empty() {
            return "none".into();
        }
        let list = writes
            .iter()
            .map(|w| {
                let tag = self
                    .doors
                    .as_ref()
                    .and_then(|d| d.tag(w.actor))
                    .map_or(String::new(), |t| {
                        format!(" ({})", String::from_utf8_lossy(&t))
                    });
                format!(
                    "{:#010x}{tag} status {} at tick {:.0}",
                    w.actor, w.status, w.tick
                )
            })
            .collect::<Vec<_>>()
            .join(", ");
        let Some(doors) = &self.doors else {
            return format!(
                "{} writes [{list}]; not animated (FFXI_EVENT_DOORS not supplied)",
                writes.len()
            );
        };
        let (drawn, reasons) = doors.presented();
        let mut out = format!(
            "{} writes [{list}]; programs started {}; doors drawn moving {drawn} ({} frames moved)",
            writes.len(),
            doors.started,
            doors.moved_frames,
        );
        if !doors.zone_baked() {
            out += "; zone has no baked doors";
        }
        if doors.switched > 0 {
            out += &format!("; {} in a switched area (not applied)", doors.switched);
        }
        if !doors.unbound.is_empty() {
            let unbound: Vec<String> = doors
                .unbound
                .iter()
                .map(|(a, n)| format!("{a:#010x} x{n}"))
                .collect();
            out += &format!("; no baked door for {}", unbound.join(", "));
        }
        if !reasons.is_empty() {
            out += &format!("; not drawn: {}", reasons.join("; "));
        }
        out.push_str(&format!(
            "; sounds played {} [{}]",
            doors.sounds_played.len(),
            doors.sounds_played.join(", ")
        ));
        if !doors.sounds_unplayed.is_empty() {
            out.push_str(&format!(
                "; sounds not played {} [{}]",
                doors.sounds_unplayed.len(),
                doors.sounds_unplayed.join(", ")
            ));
        }
        out.push_str(&format!("; checks [{}]", doors.checks.join("; ")));
        out
    }
    /// Actor action schedulers this scene started, with the presentation
    /// they requested that is not drawn or played yet.
    pub fn unpresented_actions(&self) -> Vec<String> {
        self.named_host.as_ref().map_or_else(Vec::new, |host| {
            host.actions().iter().map(|a| a.unpresented()).collect()
        })
    }
    pub fn ready_missing_motions(
        &self,
    ) -> Vec<asset_cache::original_emote::event_motion::MissingDiagnostic> {
        self.named_host
            .as_ref()
            .map_or_else(Vec::new, |host| host.ready_missing().to_vec())
    }
    pub fn routine_report(&self) -> (usize, usize) {
        if let Some(host) = &self.named_host {
            return host.report();
        }
        let ok = self.routines.values().filter(|r| r.is_some()).count();
        (ok, self.routines.len() - ok)
    }

    /// Op 0x77: the lighting (phase, daylight) of the pinned hour.
    pub fn sky_lighting(&self) -> Option<(f32, f32)> {
        let hour = self.player.sky()?.0?;
        Some(hour_lighting(hour))
    }
}

/// The world clock's phase and daylight at a whole Vana'diel hour (the
/// same curve as `world_core::clock`).
pub fn hour_lighting(hour: u8) -> (f32, f32) {
    let phase = f32::from(hour % 24) / 24.;
    let sun = (std::f32::consts::TAU * (phase - 0.25)).sin();
    let t = ((sun + 0.15) / 1.15).clamp(0., 1.);
    (phase, t * t * (3. - 2. * t))
}

/// Composite a straight-alpha fade colour over (under, in screen terms:
/// the HUD canvas is drawn over the scene, so the fade fills the canvas'
/// transparent pixels and blends over its opaque ones).
pub fn fade_canvas(canvas: &mut ui::hud::Canvas, fade: [f32; 4]) {
    let a = fade[3].clamp(0., 1.);
    if a <= 0. {
        return;
    }
    let colour = [fade[0], fade[1], fade[2]].map(|c| c.clamp(0., 1.) * 255.);
    for px in canvas.pixels.as_chunks_mut::<4>().0 {
        let pa = px[3] as f32 / 255.;
        // The fade sits between the scene and the HUD: out = hud over fade.
        let out_a = pa + a * (1. - pa);
        for i in 0..3 {
            let c = (px[i] as f32 * pa + colour[i] * a * (1. - pa)) / out_a.max(1e-6);
            px[i] = c.round().clamp(0., 255.) as u8;
        }
        px[3] = (out_a * 255.).round() as u8;
    }
}

/// `none`, or `N writes [actor op=value at tick T, …]; nameplates hidden
/// for K actors (op 92)`. 7C/81/84/86/94/95/96 have no engine presentation
/// and are recorded only (SPEC-event-actor-flags §5).
fn face_line(r: &engine::event::FaceReport) -> String {
    format!(
        "face (ops 81/7c, eye3/mou4): {} blinks by {} actors; {} lines spoken, {} mouth movements by {} actors",
        r.blinks, r.blinkers, r.lines, r.mouths, r.speakers
    )
}

fn actor_flag_line(writes: &[engine::event::ActorFlagWrite]) -> String {
    if writes.is_empty() {
        return "none".into();
    }
    let list = writes
        .iter()
        .map(|w| {
            format!(
                "{:#010x} {:02x}={} at tick {:.0}",
                w.actor, w.op, w.value, w.tick
            )
        })
        .collect::<Vec<_>>()
        .join(", ");
    let hidden = writes
        .iter()
        .filter(|w| w.op == 0x92 && w.value != 0)
        .map(|w| w.actor)
        .collect::<std::collections::BTreeSet<_>>()
        .len();
    format!(
        "{} writes [{list}]; nameplates hidden for {hidden} actors (op 92); 81/7c drive the face; the rest recorded only",
        writes.len()
    )
}

/// `none`, or `N writes [op what at tick T, …]` and what each has in the
/// engine (SPEC-event-host-state): the BGM volume moves the play path's
/// music gain; op 0x38's word is presented on its own line
/// ([`presentation_line`]); the rest are recorded only, because the engine
/// has no interaction hold, sound categories or map window (the sub-area
/// slot has its own line).
fn host_state_line(
    writes: &[engine::event::HostWrite],
    hold_after_end: bool,
    sub_area: Option<u16>,
    sub_area_drawn: bool,
) -> String {
    use engine::event::HostOp;
    if writes.is_empty() {
        return "none".into();
    }
    let list = writes
        .iter()
        .map(|w| {
            let what = match w.what {
                HostOp::InteractionHold(b) => format!("hold={b}"),
                HostOp::PresentationMode(m) => format!("mode={m:#06x}"),
                HostOp::BgmVolume { volume, fade } => format!("bgm volume {volume} fade {fade}"),
                HostOp::OwnerFlag { actor, set } => {
                    format!("owner {actor:#010x} flag={}", u8::from(set))
                }
                HostOp::SoundMute { muted, mask } => {
                    format!(
                        "sound mask {mask:#04x} {}",
                        if muted { "muted" } else { "restored" }
                    )
                }
                HostOp::SubAreaModel { area, file } => format!("sub-area {area} (file {file})"),
                HostOp::SubAreaWait => "sub-area wait".into(),
                HostOp::SubAreaNotice(v) => format!("sub-area notice {v}"),
                HostOp::MapOpen { map, sub_map, flag } => {
                    format!("map {map}/{sub_map} open (flag {})", u8::from(flag))
                }
                HostOp::MapMarker { map, slot, x, z } => {
                    format!("map {map} marker {slot} at ({x}, {z})")
                }
                HostOp::MapClose => "map close".into(),
                HostOp::EventFlag(v) => format!("event flag={}", u8::from(v)),
            };
            format!("{:02x} {what} at tick {:.0}", w.op, w.tick)
        })
        .collect::<Vec<_>>()
        .join(", ");
    let volumes = writes
        .iter()
        .filter(|w| matches!(w.what, HostOp::BgmVolume { .. }))
        .count();
    format!(
        "{} writes [{list}]; bgm volume changes {volumes} (the play path fades the music gain; fast checks have no music stream); hold after the end {}; sub-area model {} ({}); the rest recorded only",
        writes.len(),
        if hold_after_end { "kept (op 30)" } else { "cleared" },
        sub_area.map_or("none".into(), |a| a.to_string()),
        match (sub_area_drawn, sub_area) {
            (true, Some(_)) => "drawn in the sub-area slot: see the sub-area line",
            (true, None) => "none loaded: the zone mesh alone is drawn",
            (false, _) => {
                "recorded: the engine has no sub-area model slot, so the zone mesh is drawn"
            }
        },
    )
}

/// The presentation-mode line (SPEC-event-host-state §2): each op 0x38
/// word, the drawn non-participants the hide bits (0x2 PCs, 0x10 NPCs)
/// hid, the event actors drawn with the neutral tint (bit 0x200 clear when
/// the event went live) and what the end did with the player's pose (bits
/// 0x1/0x4 keep it, 0x8000 grounds it).
fn presentation_line(
    writes: &[engine::event::HostWrite],
    stats: &ModeStats,
    end: Option<engine::event::EndPresentation>,
) -> String {
    let words = writes
        .iter()
        .filter_map(|w| match w.what {
            engine::event::HostOp::PresentationMode(m) => {
                Some(format!("{m:#06x} at tick {:.0}", w.tick))
            }
            _ => None,
        })
        .collect::<Vec<_>>();
    let ids = |set: &std::collections::BTreeSet<u32>| {
        set.iter()
            .map(|id| format!("{id:#010x}"))
            .collect::<Vec<_>>()
            .join(" ")
    };
    // Rounded to a tenth, with no negative zero.
    let tenth = |v: f32| (v * 10.).round() / 10. + 0.;
    let end = match end {
        None => "not ended".to_string(),
        Some(e) => match e.player_pose {
            Some((p, _)) => format!(
                "player event pose kept at ({:.1}, {:.1}, {:.1}){} (the play authority places the player from its own run)",
                tenth(p.x),
                tenth(p.y),
                tenth(p.z),
                if e.grounded { ", grounded" } else { "" }
            ),
            None if e.in_other_area => {
                "player pose not kept (it was in another area)".to_string()
            }
            None => "player back at its pre-event pose".to_string(),
        },
    };
    format!(
        "words [{}]; non-participants hidden on {} frames [{}]; neutral tint on {} event actors [{}]; end: {end}",
        words.join(", "),
        stats.hiding_frames,
        ids(&stats.hidden),
        stats.neutral.len(),
        ids(&stats.neutral),
    )
}

/// The drawn body of an event actor, as the event actor effects runtime
/// poses it: a PC body's race, and whether it has an original skeleton (one
/// without is posed with no bone frames), or a creature body with its bound
/// semantic points, if any.
enum DrawnBody {
    Pc { race: u8, skeleton: bool },
    Creature(Option<Arc<Vec<asset_cache::original_emote_particle::Point>>>),
}
impl DrawnBody {
    /// The points that place this body as an action visual endpoint.
    fn points(self) -> crate::effects::event_actor::BodyPoints {
        use crate::effects::event_actor::BodyPoints;
        match self {
            Self::Pc {
                race,
                skeleton: true,
            } => BodyPoints::Race(race),
            Self::Creature(Some(points)) => BodyPoints::Own(points),
            Self::Pc {
                skeleton: false, ..
            }
            | Self::Creature(None) => BodyPoints::Root,
        }
    }
}
/// The posable drawn body of event actor `id`: the own player's `own_body`,
/// or the scene NPC or event-spawned actor with that id. Why not, for an
/// actor that is not drawn or whose body the runtime cannot pose.
fn drawn_body(
    id: u32,
    own_body: Option<&crate::avatar::Playback>,
    npcs: &[crate::SceneNpc],
    spawned: &[crate::SceneNpc],
) -> Result<DrawnBody, String> {
    let pc = |body: &crate::avatar::Playback| DrawnBody::Pc {
        race: body.look_race() as u8,
        skeleton: body.action_effect_pose().is_ok(),
    };
    if id == PLAYER_ACTOR {
        return own_body.map(pc).ok_or_else(|| "is not drawn".into());
    }
    let Some(npc) = npcs.iter().chain(spawned).find(|n| n.id == id) else {
        return Err("is not drawn".into());
    };
    match &npc.animation {
        crate::npc_animation::Playback::Hume(body)
        | crate::npc_animation::Playback::BoundHume(body)
        | crate::npc_animation::Playback::Companion { playback: body, .. } => Ok(pc(body)),
        crate::npc_animation::Playback::AuthoredBook
        | crate::npc_animation::Playback::AuthoredCrystal
        | crate::npc_animation::Playback::AuthoredFire => {
            Err("is drawn as an authored book, not a PC or creature body".into())
        }
        animation => match animation.creature_event_bone_frames() {
            Some(_) => Ok(DrawnBody::Creature(
                animation.creature_semantics().map(|(_, p)| p),
            )),
            None => Err("is drawn as an alternative creature rig with no event pose".into()),
        },
    }
}
/// The action visual starts of an event and their presentation: each is
/// presented from the baked event-bank entry of (file, the performer's race)
/// on the event actor effects runtime (its launches and sounds are counted in
/// the event actor particles line), or not presented with its reason.
/// The cast release a started action visual runs on its performer (the
/// original's effect file calls the finish routine of its magic type,
/// `sh??`), and the tick of the call.
fn release(
    calls: &[asset_cache::action_effects::scheduler::Dispatch],
) -> Option<(asset_cache::original_cast::Family, u16)> {
    calls.iter().filter(|c| !c.swapped).find_map(|c| {
        let family = asset_cache::original_cast::Family::ALL
            .into_iter()
            .find(|f| f.routines().1 == c.name)?;
        Some((family, c.at))
    })
}
fn action_visual_line(
    starts: &[engine::event::ActionVisualStart],
    runtime: bool,
    presented: usize,
    reasons: &[String],
) -> String {
    if starts.is_empty() {
        return "none".into();
    }
    let kind = |k: u8| match k {
        0 => "item",
        1 => "magic",
        2 => "job ability",
        _ => "bank",
    };
    let list = starts
        .iter()
        .map(|s| {
            format!(
                "op {:02x} {} {} file {} {:#010x} -> {:#010x} at tick {:.0}",
                s.op,
                kind(s.kind),
                s.id,
                s.file,
                s.source,
                s.target,
                s.tick
            )
        })
        .collect::<Vec<_>>()
        .join(", ");
    let why = if !runtime {
        " (FFXI_EVENT_ACTOR_EFFECTS not supplied)".to_string()
    } else if reasons.is_empty() {
        String::new()
    } else {
        format!(" ({})", reasons.join("; "))
    };
    format!(
        "{} started [{list}]; presented {presented} from a baked event-bank entry of the performer's race; not presented {}{why}",
        starts.len(),
        starts.len().saturating_sub(presented),
    )
}

fn accepted_presentation(player: &Player, developer_skipped: bool, requires_receipt: bool) -> bool {
    player.named_task_failure().is_none()
        && (player.completed() || developer_skipped && !requires_receipt)
}

/// The actors an event switched to the world light group (op 0x59 sub 7 /
/// 8). The client stores the switch on the actor, resets it only when the
/// actor is created and never at an event's start or end
/// (SPEC-world-actor-light-intensity §8.3). So the set lives with the zone's
/// drawn actors and is dropped with them, and an event that does not switch
/// an actor leaves its group as it was.
#[derive(Debug, Default)]
pub struct WorldLit(std::collections::BTreeSet<u32>);

impl WorldLit {
    /// Take the switches an event made: `(actor id, Some(world))` sets the
    /// group, `None` keeps it.
    pub fn observe(&mut self, switches: impl IntoIterator<Item = (u32, Option<bool>)>) {
        for (id, world) in switches {
            match world {
                Some(true) => {
                    self.0.insert(id);
                }
                Some(false) => {
                    self.0.remove(&id);
                }
                None => {}
            }
        }
    }

    /// Take the switches of a running (or just ended) event.
    pub fn observe_event(&mut self, player: &Player) {
        self.observe(player.actors().map(|a| (a.id, a.world_light)));
    }

    /// Whether actor `id` is lit by the world group (else the actor group).
    pub fn world(&self, id: u32) -> bool {
        self.0.contains(&id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An NPC the area stands takes part from its post, visible; an actor the
    /// area does not have waits for a show op.
    /// A talk in one area and the first one in the next carry the same
    /// number: both play, each once.
    #[test]
    fn the_first_cue_of_a_new_world_is_unseen() {
        let mut seen = None;
        assert!(unseen(&mut seen, 1));
        assert!(!unseen(&mut seen, 1), "shown once");
        assert!(unseen(&mut seen, 2));
        // Arrived elsewhere: forgotten, and counted from 1 again.
        seen = None;
        assert!(unseen(&mut seen, 1));
    }

    #[test]
    fn a_standing_npc_takes_part_from_its_post() {
        let mut mesh = engine::mesh::MeshData::new();
        for t in [
            [[-50., 0., -50.], [50., 0., 50.], [50., 0., -50.]],
            [[-50., 0., -50.], [-50., 0., 50.], [50., 0., 50.]],
        ] {
            mesh.push_triangle(t[0], t[1], t[2], [0., 1., 0.], [1.; 3]);
        }
        let play = crate::play::PlayState::new(&mesh).unwrap();
        let npc = play
            .npcs
            .iter()
            .find(|n| play.npc_visible(n.id))
            .expect("the diagnostic area stands an NPC");
        assert_eq!(standing(&play, npc.id).map(|(p, _)| p), Some(npc.position));
        assert_eq!(standing(&play, 0x010e_6fff), None);
    }

    /// The Bastok opening's cast is partly drawn by the area (town NPCs it
    /// stands) and partly spawned for the event; both count, while script
    /// objects, hidden or faded actors and actors without a body do not.
    /// The event check counted only spawned bodies and failed with nine of
    /// fifteen ("the present cast is drawn").
    #[test]
    fn present_cast_counts_area_drawn_and_spawned_members() {
        let spawned: Vec<u32> = (1..=9).collect();
        let area: Vec<u32> = (10..=15).collect();
        let names: Vec<String> = (1..=15).map(|i| format!("Cast {i}")).collect();
        let mut actors: Vec<(u32, &str, bool, f32)> = (1..=15u32)
            .map(|id| (id, names[id as usize - 1].as_str(), false, 1.))
            .collect();
        actors.extend([
            (20, "", false, 1.),        // an unnamed script object
            (21, "Open1", false, 1.),   // a camera marker
            (22, "Hidden", true, 1.),   // hidden by the script
            (23, "Faded", false, 0.),   // faded out
            (24, "No body", false, 1.), // no drawn body
        ]);
        let body = |id: u32| spawned.contains(&id) || area.contains(&id) || id < 24;
        let drawn = drawn_cast(235, 0, actors.iter().copied(), body);
        assert_eq!(drawn, (1..=15).collect::<Vec<u32>>());
        // Counting only the spawned bodies (the old check) finds nine.
        let only_spawned = drawn_cast(235, 0, actors.iter().copied(), |id| spawned.contains(&id));
        assert_eq!(only_spawned.len(), 9);
        // Not an opening with a present cast: nothing counts.
        assert!(drawn_cast(230, 503, actors.iter().copied(), body).is_empty());
    }

    #[test]
    fn unnamed_lookless_event_actors_are_bodiless_markers() {
        assert!(unnamed_marker("", false, || false));
        assert!(unnamed_marker("   ", false, || false));
        assert!(unnamed_marker("???", false, || false));
        assert!(!unnamed_marker("Ragelise", false, || false));
        assert!(!unnamed_marker("", true, || false));
        assert!(!unnamed_marker("", false, || true));
        // re915: the Peculiar Glint scenes' Elvaan knights wear their
        // LandSandBoat looks (owned ids one below LandSandBoat's).
        assert!(world_core::lsb_npcs::appearance(0x0108_a2af).is_some());
        assert!(world_core::lsb_npcs::appearance(0x0108_a2ea).is_some());
        assert!(world_core::lsb_npcs::appearance(0x0108_a2c7).is_none());
    }

    /// re924: the Peculiar Glint cast with a LandSandBoat model draws with
    /// its own rig when this build's event registry holds it, else (and for
    /// the invisible marker models of "02" and "03") without a body; never
    /// as a copy of the player. Actors without such a model are untouched.
    #[test]
    fn event_cast_with_a_model_never_draws_as_the_player() {
        const LILISETTE: u32 = 0x0108_a2ae;
        const SHADOW_LORD: u32 = 0x0108_a2c0;
        const MARKER_02: u32 = 0x0108_a2f5;
        assert!(!bodiless_cast(LILISETTE, "Lilisette", || true));
        assert!(bodiless_cast(LILISETTE, "Lilisette", || false));
        assert!(!bodiless_cast(SHADOW_LORD, "Shadow Lord", || true));
        assert!(bodiless_cast(MARKER_02, "02", || true));
        // Ragelise wears his equipped look; a field resident is not cast.
        assert!(!bodiless_cast(0x0108_a2af, "Ragelise", || false));
        assert!(!bodiless_cast(0x0100_0001, "Somebody", || false));
    }

    #[test]
    fn an_action_visual_names_its_performers_cast_release() {
        use asset_cache::{action_effects::scheduler::Dispatch, original_cast::Family};
        let call = |name: &[u8; 4], at, swapped| Dispatch {
            at,
            name: *name,
            resource: 1,
            swapped,
            target: 0,
        };
        // Signet's `main` (file 3297) calls the white magic finish.
        let calls = [call(b"shwh", 1, false), call(b"tgt0", 40, false)];
        assert_eq!(super::release(&calls), Some((Family::White, 1)));
        assert_eq!(super::release(&calls[1..]), None);
        assert_eq!(super::release(&[call(b"shbk", 1, true)]), None);
    }
    #[test]
    fn action_visual_line_lists_each_start() {
        use engine::event::ActionVisualStart;
        assert_eq!(action_visual_line(&[], true, 0, &[]), "none");
        let start = ActionVisualStart {
            tick: 12.4,
            op: 0x73,
            kind: 1,
            id: 7,
            file: 2807,
            source: 0x0109_8001,
            target: 0x7FFF_FFF0,
        };
        let list = "1 started [op 73 magic 7 file 2807 0x01098001 -> 0x7ffffff0 at tick 12]";
        assert_eq!(
            action_visual_line(&[start], true, 1, &[]),
            format!(
                "{list}; presented 1 from a baked event-bank entry of the performer's race; \
                 not presented 0"
            )
        );
        assert_eq!(
            action_visual_line(&[start], true, 0, &["file 2807: no baked entry".into()]),
            format!(
                "{list}; presented 0 from a baked event-bank entry of the performer's race; \
                 not presented 1 (file 2807: no baked entry)"
            )
        );
        assert!(action_visual_line(&[start], false, 0, &[])
            .ends_with("not presented 1 (FFXI_EVENT_ACTOR_EFFECTS not supplied)"));
    }

    #[test]
    fn presentation_line_lists_words_hidden_actors_tint_and_the_end() {
        use engine::event::{EndPresentation, HostOp, HostWrite};
        let w = |tick, what| HostWrite {
            tick,
            op: 0x38,
            what,
        };
        let mut stats = ModeStats::default();
        assert_eq!(
            presentation_line(&[], &stats, None),
            "words []; non-participants hidden on 0 frames []; neutral tint on 0 event actors []; end: not ended"
        );
        stats.hiding_frames = 40;
        stats.hidden.extend([0x0107_0002, 0x0107_0001]);
        stats.neutral.insert(0x0107_0003);
        let end = EndPresentation {
            mode: 0x2003,
            player_pose: Some((Vec3::new(1.24, -0.04, 30.), 0.)),
            grounded: false,
            in_other_area: false,
        };
        assert_eq!(
            presentation_line(
                &[
                    w(1., HostOp::InteractionHold(1)),
                    w(1., HostOp::PresentationMode(0x2013)),
                    w(5320., HostOp::PresentationMode(0x2003)),
                ],
                &stats,
                Some(end),
            ),
            "words [0x2013 at tick 1, 0x2003 at tick 5320]; non-participants hidden on 40 frames [0x01070001 0x01070002]; neutral tint on 1 event actors [0x01070003]; end: player event pose kept at (1.2, 0.0, 30.0) (the play authority places the player from its own run)"
        );
        let back = EndPresentation {
            player_pose: None,
            ..end
        };
        assert!(presentation_line(&[], &stats, Some(back))
            .ends_with("end: player back at its pre-event pose"));
        let away = EndPresentation {
            in_other_area: true,
            ..back
        };
        assert!(presentation_line(&[], &stats, Some(away))
            .ends_with("end: player pose not kept (it was in another area)"));
    }

    #[test]
    fn host_state_line_lists_each_op_and_the_end_state() {
        use engine::event::{HostOp, HostWrite};
        assert_eq!(host_state_line(&[], false, None, false), "none");
        let w = |op, what| HostWrite {
            tick: 12.,
            op,
            what,
        };
        let line = host_state_line(
            &[
                w(0x20, HostOp::InteractionHold(1)),
                w(0x38, HostOp::PresentationMode(0x2013)),
                w(
                    0x5D,
                    HostOp::BgmVolume {
                        volume: 0,
                        fade: 120,
                    },
                ),
                w(
                    0x75,
                    HostOp::SubAreaModel {
                        area: 328,
                        file: 428,
                    },
                ),
            ],
            false,
            Some(328),
            false,
        );
        assert_eq!(
            line,
            "4 writes [20 hold=1 at tick 12, 38 mode=0x2013 at tick 12, 5d bgm volume 0 fade 120 at tick 12, 75 sub-area 328 (file 428) at tick 12]; bgm volume changes 1 (the play path fades the music gain; fast checks have no music stream); hold after the end cleared; sub-area model 328 (recorded: the engine has no sub-area model slot, so the zone mesh is drawn); the rest recorded only"
        );
        // With the sub-area cache the slot is drawn (the sub-area line).
        let drawn = host_state_line(
            &[w(
                0x75,
                HostOp::SubAreaModel {
                    area: 427,
                    file: 527,
                },
            )],
            false,
            Some(427),
            true,
        );
        assert!(drawn.ends_with(
            "sub-area model 427 (drawn in the sub-area slot: see the sub-area line); the rest recorded only"
        ));
        let unloaded = host_state_line(&[w(0x20, HostOp::InteractionHold(1))], false, None, true);
        assert!(unloaded.ends_with(
            "sub-area model none (none loaded: the zone mesh alone is drawn); the rest recorded only"
        ));
    }
    #[test]
    fn actor_flag_line_lists_writes_and_counts_hidden_names() {
        use engine::event::ActorFlagWrite;
        assert_eq!(actor_flag_line(&[]), "none");
        let w = |actor, op, value, tick| ActorFlagWrite {
            tick,
            actor,
            op,
            value,
        };
        assert_eq!(
            actor_flag_line(&[
                w(0x0107_a11a, 0x92, 1, 3.),
                w(0x0107_a11a, 0x92, 1, 4.),
                w(0x0107_a11b, 0x81, 0, 20.),
            ]),
            "3 writes [0x0107a11a 92=1 at tick 3, 0x0107a11a 92=1 at tick 4, \
             0x0107a11b 81=0 at tick 20]; nameplates hidden for 1 actors (op 92); \
             81/7c drive the face; the rest recorded only"
        );
    }

    /// rc19 testers' report: people slid through cutscenes.
    #[test]
    fn a_walking_actor_shows_its_walk_and_not_a_gesture() {
        assert_eq!(gesture(false, true, Some("tlk0")), None);
        assert_eq!(gesture(false, false, Some("tlk0")), Some("tlk0"));
        assert_eq!(gesture(true, false, Some("tlk0")), None);
    }

    #[test]
    fn world_lit_follows_event_switches_and_persists_past_quiet_events() {
        let mut lit = WorldLit::default();
        assert!(!lit.world(PLAYER_ACTOR), "actor group by default");
        lit.observe([(PLAYER_ACTOR, Some(true)), (7, Some(false)), (9, None)]);
        assert!(lit.world(PLAYER_ACTOR));
        assert!(!lit.world(7) && !lit.world(9));
        // A later event that does not switch keeps the group.
        lit.observe([(PLAYER_ACTOR, None)]);
        assert!(lit.world(PLAYER_ACTOR));
        lit.observe([(PLAYER_ACTOR, Some(false))]);
        assert!(!lit.world(PLAYER_ACTOR));
        // A real event view reports only what it set.
        let mut quiet = WorldLit::default();
        quiet.observe_event(&result_player());
        assert!(!quiet.world(PLAYER_ACTOR));
    }

    #[test]
    fn fades_fill_transparent_pixels_and_keep_the_hud_over_them() {
        let mut c = ui::hud::Canvas {
            width: 2,
            height: 1,
            pixels: vec![0, 0, 0, 0, 255, 255, 255, 255],
        };
        fade_canvas(&mut c, [0., 0., 0., 1.]);
        assert_eq!(c.pixels, [0, 0, 0, 255, 255, 255, 255, 255]);
        let mut c = ui::hud::Canvas {
            width: 1,
            height: 1,
            pixels: vec![10, 20, 30, 0],
        };
        fade_canvas(&mut c, [0., 0., 0., 0.]);
        assert_eq!(c.pixels, [10, 20, 30, 0]);
        fade_canvas(&mut c, [1., 1., 1., 0.5]);
        assert_eq!(c.pixels, [255, 255, 255, 128]);
    }
    fn result_player() -> Player {
        use formats::event::{script, text, PLAYER_ACTOR};
        let data = engine::event::ZoneData {
            zone: 230,
            script: Arc::new(script::ScriptFile {
                blocks: vec![script::Block {
                    actor: PLAYER_ACTOR,
                    entries: vec![
                        script::Entry {
                            offset: 0,
                            id: 0xffff,
                        },
                        script::Entry { offset: 1, id: 77 },
                    ],
                    constants: vec![],
                    code: vec![0, 0x26],
                }],
            }),
            messages: Arc::new(text::MessageFile::from_strings(vec![])),
            effects: Arc::new(Default::default()),
            items: Arc::new(Default::default()),
        };
        Player::start_strict_with_warp_ground(
            data,
            77,
            engine::event::Setup {
                player: engine::event::Actor {
                    id: PLAYER_ACTOR,
                    name: "Player".into(),
                    position: Vec3::ZERO,
                    heading: 0.,
                    spawned: false,
                },
                female: false,
                actors: vec![],
                camera: engine::event::CameraView {
                    eye: Vec3::new(0., 2., -5.),
                    target: Vec3::ZERO,
                    fov: 0.8,
                    roll: 0.,
                },
                params: [0; 8],
            },
            &|_, _, _| Some(0.),
        )
        .unwrap()
    }
    #[test]
    fn refused_named_presentation_never_commits_or_marks_opening_seen() {
        let mut player = result_player();
        assert!(!player.finished());
        player.refuse_named_tasks("actual source provider unavailable");
        assert!(player.finished());
        assert!(!player.completed());
        for receipt in [false, true] {
            for skipped in [false, true] {
                assert!(!accepted_presentation(&player, skipped, receipt));
            }
        }
    }
    #[test]
    fn explicit_development_skip_retains_only_existing_unreceipted_policy() {
        let mut player = result_player();
        assert!(!player.finished());
        player.abort();
        assert!(!player.completed());
        assert!(
            !accepted_presentation(&player, false, false),
            "an unlabelled abort is not a successful presentation"
        );
        assert!(
            accepted_presentation(&player, true, false),
            "explicit dev skip remains accepted for opening/legacy mission"
        );
        assert!(
            !accepted_presentation(&player, true, true),
            "receipt-backed mission still requires completed presentation"
        );
    }
}
