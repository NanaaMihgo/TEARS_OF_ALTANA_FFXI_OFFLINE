//! re763: the town residents' bodies, streamed by distance.
//!
//! Since re763 the authority places every LandSandBoat resident of a town
//! (`world_core::lsb_npcs::MAX_AREA_NPCS` bounds the roster; before, the
//! area's 128-actor bound left 217 rows of the busiest towns out).
//! Presentation holds a body (a [`crate::SceneNpc`]) only for the nearest
//! residents within [`STREAM_IN`] of the player, at most the room the area's
//! actor bound leaves beside the area's other NPCs (the count the bound
//! allowed before, so memory stays that of the bound), and lets a body go
//! beyond [`STREAM_OUT`] (hysteresis: a resident at the edge does not come
//! and go). When the room is full, a nearer resident takes the place of the
//! farthest held one only when it is [`SWAP_MARGIN`] nearer. A few bodies
//! are built per frame ([`PER_FRAME`], within [`STEP_MS`]); the initial set
//! is built with the scene. A resident without a body is neither drawn, animated nor named
//! (`play::resident_far`). Nothing streams while an event plays (the
//! residents it names stand aside, `play::set_aside_event_cast`).
//! Presentation only: the authority's roster, saves and journals are
//! unchanged.
//!
//! re772: the field spawns' bodies stream the same way ([`Hostiles`]). With
//! the area bound at 384 actors (`world_core::area::MAX_ACTORS`) a grown
//! field zone holds up to about 310 hostiles; each body costs about 11 MB
//! (llvmpipe), so presentation holds a body only for the field spawns
//! within [`HOSTILE_IN`] of the player (the target range plus a margin, so
//! every targetable one has its body), at most [`HOSTILE_ROOM`], and lets
//! one go beyond [`HOSTILE_OUT`]. The selected target and every engaged or
//! returning hostile keep their body wherever they are. A field spawn
//! without a body is neither drawn, animated nor named
//! (`play::resident_far`). Other hostiles (authored camps, mission actors)
//! keep their bodies from the scene's start.
use crate::npc_animation::Playback;
use crate::play::{PlayState, RESIDENT_RANGE};
use crate::SceneNpc;
use glam::Vec3;
use renderer::mesh::MeshRenderer;

/// Residents nearer than this get a body (the draw range plus a margin, so
/// a body is ready before it is drawn).
pub const STREAM_IN: f32 = RESIDENT_RANGE + 5.;
/// Residents farther than this let their body go.
pub const STREAM_OUT: f32 = RESIDENT_RANGE + 15.;
/// A resident takes a full room's farthest place only when this much nearer.
pub const SWAP_MARGIN: f32 = 10.;
/// Bodies built per frame while streaming.
pub const PER_FRAME: usize = 3;
/// The headroom the area's actor bound kept under it (re750's cap).
const HEADROOM: usize = 8;

/// The streaming state of one scene's residents.
pub struct Stream {
    looks: Option<crate::npc_body::Bodies>,
    room: usize,
    /// re772: the scene's streamed field spawns.
    hostiles: Hostiles,
    /// re916: the area's own registered rigs of the zone's fishing monsters
    /// (by entity id; the rig and its scale), for a monster fished up.
    fished_rigs:
        std::collections::HashMap<u32, (std::sync::Arc<asset_cache::creature::Creature>, f32)>,
    /// Whether the bodies the scene started with were set whole
    /// ([`Stream::settle`]).
    settled: bool,
}

/// re772: field spawns get a body within this distance of the player.
pub const HOSTILE_IN: f32 = world_core::authority::TARGET_RANGE + 10.;
/// re772: and let it go beyond this one.
pub const HOSTILE_OUT: f32 = HOSTILE_IN + 15.;
/// re772: the most field spawn bodies held at once.
pub const HOSTILE_ROOM: usize = 96;

/// The residents' (inner, outer) streaming ranges for a draw distance
/// (`PlayState::draw_range`): [`STREAM_IN`] and [`STREAM_OUT`] at the
/// original's 50 units, and as far beyond any other.
pub fn resident_ranges(draw: f32) -> (f32, f32) {
    (
        draw + (STREAM_IN - RESIDENT_RANGE),
        draw + (STREAM_OUT - RESIDENT_RANGE),
    )
}

/// The field spawns' streaming ranges for a draw distance: never inside the
/// target range's [`HOSTILE_IN`], so every targetable spawn has its body.
pub fn hostile_ranges(draw: f32) -> (f32, f32) {
    let reach = draw.max(world_core::authority::TARGET_RANGE);
    (
        reach + (HOSTILE_IN - world_core::authority::TARGET_RANGE),
        reach + (HOSTILE_OUT - world_core::authority::TARGET_RANGE),
    )
}

/// A frame that spends longer than this building bodies is logged at info
/// (target `stream`): a likely stutter.
const SLOW_FRAME_MS: f64 = 12.;

/// A frame builds no further body once it has spent this long: the others
/// follow on the next frames, nearest first.
const STEP_MS: f64 = 3.;

fn out_of_time(builds: &[(u32, f32, f64)]) -> bool {
    builds.iter().map(|b| b.2).sum::<f64>() > STEP_MS
}

/// Log what one streaming step built (target `stream`): each body at debug,
/// the step at info when it took longer than [`SLOW_FRAME_MS`].
fn log_builds(kind: &str, builds: &[(u32, f32, f64)]) {
    let total: f64 = builds.iter().map(|b| b.2).sum();
    for (id, distance, ms) in builds {
        log::debug!(target: "stream", "{kind} {id:#010x} body built at {distance:.1} in {ms:.1} ms");
    }
    if total > SLOW_FRAME_MS {
        log::info!(
            target: "stream",
            "{kind}: {} bodies built in one frame, {total:.1} ms",
            builds.len()
        );
    }
}

/// re772: the rig and scene transform of each streamed field spawn, as the
/// scene's start would have built its body (its presentation binding's
/// registered creature, scale and yaw).
#[derive(Default)]
pub struct Hostiles {
    rigs: std::collections::HashMap<
        u32,
        (std::sync::Arc<asset_cache::creature::Creature>, glam::Mat4),
    >,
    /// re871: the quest monsters drawn dressed (a player-race look,
    /// `npc_body::Bodies`) instead of with a rig.
    dressed: std::collections::HashSet<u32>,
}

/// re772: whether field spawn bodies stream (`FFXI_FIELD_STREAM=0` builds
/// every body with the scene, as before re772).
pub fn hostiles_stream() -> bool {
    std::env::var_os("FFXI_FIELD_STREAM").is_none_or(|v| v != "0")
}

/// The residents' room: the area's actor bound less its headroom and the
/// area's other NPCs (population, mission NPCs, shopkeepers, sites).
pub fn room(state: &PlayState) -> usize {
    let others = state
        .npcs
        .iter()
        .filter(|n| !state.town_residents.contains(&n.id))
        .count();
    world_core::area::LEGACY_ACTORS.saturating_sub(HEADROOM + others)
}

/// What `update` changed: residents dropped and added.
#[derive(Default, Debug, PartialEq, Eq)]
pub struct Change {
    pub dropped: Vec<u32>,
    pub added: Vec<u32>,
}

/// The plan of one step over resident distances `(id, distance)` and the
/// held set: which held residents to drop and which to add (nearest first),
/// at most `budget` additions, at the original's 50-unit draw distance.
/// Pure, for the tests.
#[cfg(test)]
pub fn plan(
    residents: &[(u32, f32)],
    held: &std::collections::HashSet<u32>,
    room: usize,
    budget: usize,
    keep: Option<u32>,
) -> (Vec<u32>, Vec<u32>) {
    plan_within(residents, held, room, budget, keep, (STREAM_IN, STREAM_OUT))
}

/// [`plan`] with its own (inner, outer) ranges.
pub fn plan_within(
    residents: &[(u32, f32)],
    held: &std::collections::HashSet<u32>,
    room: usize,
    budget: usize,
    keep: Option<u32>,
    (stream_in, stream_out): (f32, f32),
) -> (Vec<u32>, Vec<u32>) {
    let mut kept: Vec<(u32, f32)> = Vec::new();
    let mut drop = Vec::new();
    let mut wanted: Vec<(u32, f32)> = Vec::new();
    for &(id, d) in residents {
        if held.contains(&id) {
            if d > stream_out && keep != Some(id) {
                drop.push(id);
            } else {
                kept.push((id, d));
            }
        } else if d <= stream_in {
            wanted.push((id, d));
        }
    }
    wanted.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
    kept.sort_by(|a, b| b.1.total_cmp(&a.1).then(b.0.cmp(&a.0)));
    // Over the room (a smaller room than held): the farthest go, never the
    // talking resident.
    let mut at = 0;
    while kept.len() > room && at < kept.len() {
        if keep == Some(kept[at].0) {
            at += 1;
            continue;
        }
        drop.push(kept.remove(at).0);
    }
    let mut add = Vec::new();
    for (id, d) in wanted {
        if add.len() >= budget {
            break;
        }
        if kept.len() + add.len() < room {
            add.push(id);
            continue;
        }
        // Full: replace the farthest held one if this one is clearly nearer.
        match kept.first().copied() {
            Some((far, fd)) if fd > d + SWAP_MARGIN && keep != Some(far) => {
                kept.remove(0);
                drop.push(far);
                add.push(id);
            }
            _ => break,
        }
    }
    (drop, add)
}

/// The scale of a body that is not drawn: it only marks a place.
const UNSEEN: f32 = 1e-4;

impl Stream {
    pub fn new(state: &PlayState, base: Option<&crate::avatar::Playback>) -> Self {
        Self {
            looks: base
                .filter(|_| crate::npc_looks_enabled())
                .map(crate::npc_body::Bodies::new),
            room: room(state),
            hostiles: Hostiles::default(),
            fished_rigs: Default::default(),
            settled: false,
        }
    }

    /// Once per scene, before its first frame is posed: the actors in range
    /// whose bodies the scene was built with are drawn whole at once (the
    /// area's entry already hides their arrival), so only actors that come
    /// into range later fade in.
    pub fn settle(&mut self, state: &mut PlayState, npcs: &[SceneNpc]) {
        if std::mem::replace(&mut self.settled, true) {
            return;
        }
        state.presence.clear();
        state.appearing.clear();
        state.knockback.clear();
        for npc in npcs {
            if crate::play::is_streamed(state, npc.id) && !crate::play::resident_far(state, npc.id)
            {
                state.presence.insert(npc.id, 1.);
            }
        }
    }
    /// re916: a fishing monster's rig from the area's own registry: its
    /// monster model row by name, else by its look model
    /// (`monster_models::lookup_field`), when this area registers that rig.
    pub fn register_fished_rigs(
        &mut self,
        zone: u16,
        creatures: &asset_cache::creature_registry::Registry,
    ) {
        let rows = crate::npc_body::model_rows();
        for m in world_core::fishing::zone_mobs(zone) {
            let Some(row) = asset_cache::monster_models::lookup_field(rows, &m.name, Some(m.model))
            else {
                continue;
            };
            if let Some(rig) = creatures.get(row.identity) {
                self.fished_rigs.insert(m.id, (rig.clone(), row.scale));
            }
        }
        // A Moogle Kupo d'Etat's Cardians (`world_core::amk`): LandSandBoat's
        // own rows, which the client's name table lacks, take the area's
        // rig of their look (the field Cardians').
        for s in world_core::quest_spawns::zone_spawns(zone)
            .filter(|s| matches!(s.caller, world_core::quest_spawns::Caller::Moogle(_)))
        {
            let found = rows
                .iter()
                .filter(|r| {
                    !r.name.starts_with("entity:") && r.model == Some(s.model) && r.export.hostile()
                })
                .filter_map(|r| Some((r, creatures.get(r.identity)?)))
                .min_by(|a, b| a.0.name.cmp(&b.0.name));
            if let Some((row, rig)) = found {
                self.fished_rigs.insert(s.id, (rig.clone(), row.scale));
            }
        }
    }

    /// re772: stream field spawn `id`'s body (built with `rig` at `local`
    /// when the player comes near) instead of building it with the scene.
    pub fn admit_hostile(
        &mut self,
        state: &mut PlayState,
        id: u32,
        rig: std::sync::Arc<asset_cache::creature::Creature>,
        local: glam::Mat4,
    ) {
        self.hostiles.rigs.insert(id, (rig, local));
        state.field_streaming.insert(id);
    }

    /// re807: a quest monster an event called up into the live population
    /// (`world_core::quest_spawns`) streams like a field spawn, with its
    /// entity row's rig from the event creature registry
    /// (`npc_body::creature`). Without that rig it stays unbodied.
    pub fn admit_quest_spawns(&mut self, state: &mut PlayState) {
        let called: Vec<(u32, String)> = state
            .npcs
            .iter()
            .filter(|n| {
                world_core::quest_spawns::spawn(n.id).is_some()
                    && !state.field_streaming.contains(&n.id)
                    // A Limbus mimic's disguise (an Armoury Crate object
                    // under the monster's id) streams only once it wakes.
                    && (world_core::limbus_sectors::mob(n.id).is_none()
                        || state.limbus_run.is_some_and(|r| r.up(n.id)))
            })
            .map(|n| (n.id, n.name.clone()))
            .collect();
        for (id, name) in called {
            // re916: a fished monster may take the area's own rig.
            let rig = crate::npc_body::area_creature(id, &name, true)
                .or_else(|| self.fished_rigs.get(&id).cloned())
                .or_else(|| crate::npc_body::creature(id, &name));
            match rig {
                Some((rig, scale)) => self.admit_hostile(
                    state,
                    id,
                    rig,
                    glam::Mat4::from_scale(glam::Vec3::splat(scale)),
                ),
                // re871: a quest monster with a player-race look (the sluice
                // battle's foes) is drawn dressed, as a resident is.
                None if self.looks.is_some() && world_core::lsb_npcs::appearance(id).is_some() => {
                    self.hostiles.dressed.insert(id);
                    state.field_streaming.insert(id);
                }
                None => {
                    log::warn!(
                        "quest monster {id:#010x} {name}: no rig in the event creature registry"
                    );
                    state.field_streaming.insert(id);
                }
            }
        }
    }

    /// re772: one field spawn streaming step (see [`Hostiles`]).
    pub fn update_hostiles(
        &mut self,
        (device, queue, format): (&wgpu::Device, &wgpu::Queue, wgpu::TextureFormat),
        state: &mut PlayState,
        npcs: &mut Vec<SceneNpc>,
        nameplates: Option<&mut crate::nameplates::Nameplates>,
        budget: usize,
    ) -> Change {
        let mut change = Change::default();
        if self.hostiles.rigs.is_empty() && self.hostiles.dressed.is_empty() {
            return change;
        }
        let player = state.player.position;
        let distances: Vec<(u32, f32)> = state
            .npcs
            .iter()
            .filter(|n| {
                self.hostiles.rigs.contains_key(&n.id) || self.hostiles.dressed.contains(&n.id)
            })
            .map(|n| {
                let held = crate::play::field_kept(state, n.id);
                (
                    n.id,
                    if held {
                        0.
                    } else {
                        n.position.distance(player)
                    },
                )
            })
            .collect();
        let (drop, add) = plan_within(
            &distances,
            &state.streamed_field,
            HOSTILE_ROOM,
            budget,
            None,
            hostile_ranges(state.draw_range),
        );
        let mut plates = nameplates;
        for id in drop {
            npcs.retain(|n| n.id != id);
            state.streamed_field.remove(&id);
            state.presence.remove(&id);
            if let Some(p) = plates.as_deref_mut() {
                p.forget_actor(id);
            }
            change.dropped.push(id);
        }
        let mut builds = Vec::new();
        for id in add {
            if budget <= PER_FRAME && out_of_time(&builds) {
                break;
            }
            let Some(npc) = state.npcs.iter().find(|n| n.id == id).cloned() else {
                continue;
            };
            let started = std::time::Instant::now();
            let built = if let Some((rig, local)) = self.hostiles.rigs.get(&id).cloned() {
                build_hostile((device, queue, format), state, &npc, rig, local)
            } else if self.hostiles.dressed.contains(&id) {
                // re871: its retail look, dressed (no fallback body).
                self.build((device, queue, format), state, &npc, None)
            } else {
                continue;
            };
            builds.push((
                id,
                npc.position.distance(player),
                started.elapsed().as_secs_f64() * 1e3,
            ));
            match built {
                Ok(scene) => {
                    if let Some(p) = plates.as_deref_mut() {
                        if let Err(error) = label_height(p, &scene) {
                            log::warn!("field spawn {id:#010x} label: {error}");
                        }
                    }
                    npcs.push(scene);
                }
                Err(error) => {
                    log::warn!(
                        "field spawn {id:#010x} ({}) not presented: {error}",
                        npc.name
                    );
                }
            }
            state.streamed_field.insert(id);
            change.added.push(id);
        }
        log_builds("field spawn", &builds);
        if change != Change::default() {
            log::debug!(
                "field spawns: +{} -{}, {} with a body",
                change.added.len(),
                change.dropped.len(),
                state.streamed_field.len()
            );
        }
        change
    }

    /// The residents' distances from the player.
    fn distances(state: &PlayState) -> Vec<(u32, f32)> {
        let player = state.player.position;
        state
            .npcs
            .iter()
            .filter(|n| state.town_residents.contains(&n.id))
            .map(|n| (n.id, n.position.distance(player)))
            .collect()
    }

    /// One streaming step: drop the bodies of residents gone out of range
    /// (and their name labels), build up to `budget` bodies of the nearest
    /// residents in range. Returns what changed.
    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        gpu: (&wgpu::Device, &wgpu::Queue, wgpu::TextureFormat),
        state: &mut PlayState,
        npcs: &mut Vec<SceneNpc>,
        base: Option<&crate::avatar::Playback>,
        nameplates: Option<&mut crate::nameplates::Nameplates>,
        budget: usize,
    ) -> Change {
        let mut change = Change::default();
        if state.residents_parked || state.town_residents.is_empty() || base.is_none() {
            return change;
        }
        let residents = Self::distances(state);
        let (drop, add) = plan_within(
            &residents,
            &state.streamed_residents,
            self.room,
            budget,
            state.talking_resident,
            resident_ranges(state.draw_range),
        );
        let mut plates = nameplates;
        for id in drop {
            npcs.retain(|n| n.id != id);
            state.streamed_residents.remove(&id);
            state.presence.remove(&id);
            if let Some(p) = plates.as_deref_mut() {
                p.forget_actor(id);
            }
            change.dropped.push(id);
        }
        if !change.dropped.is_empty() {
            if let Some(looks) = self.looks.as_mut() {
                looks.retain(&state.streamed_residents);
            }
        }
        let mut builds = Vec::new();
        let player = state.player.position;
        for id in add {
            if budget <= PER_FRAME && out_of_time(&builds) {
                break;
            }
            let Some(npc) = state.npcs.iter().find(|n| n.id == id).cloned() else {
                continue;
            };
            let started = std::time::Instant::now();
            let built = self.build(gpu, state, &npc, base);
            builds.push((
                id,
                npc.position.distance(player),
                started.elapsed().as_secs_f64() * 1e3,
            ));
            match built {
                Ok(scene) => {
                    if let Some(p) = plates.as_deref_mut() {
                        if let Err(error) = label_height(p, &scene) {
                            log::warn!("resident {id:#010x} label: {error}");
                        }
                    }
                    npcs.push(scene);
                }
                Err(error) => {
                    // Held without a body: it is not tried again each frame.
                    log::warn!("resident {id:#010x} ({}) not presented: {error}", npc.name);
                }
            }
            state.streamed_residents.insert(id);
            change.added.push(id);
        }
        log_builds("resident", &builds);
        if change != Change::default() {
            log::debug!(
                "town residents: +{} -{}, {} with a body",
                change.added.len(),
                change.dropped.len(),
                state.streamed_residents.len()
            );
        }
        change
    }

    /// A resident's body, as the scene builds an area NPC's: its own owned
    /// model (`npc_body::npc_model`, a creature row), else its retail look
    /// (`npc_body::Bodies`). One whose look or rig is not known keeps its
    /// name plate and place without a drawn body, never a stand-in person's.
    fn build(
        &mut self,
        (device, queue, format): (&wgpu::Device, &wgpu::Queue, wgpu::TextureFormat),
        state: &PlayState,
        npc: &world_core::interaction::Npc,
        base: Option<&crate::avatar::Playback>,
    ) -> Result<SceneNpc, String> {
        let recovered = crate::npc_looks_enabled()
            .then(|| {
                crate::npc_body::area_creature(npc.id, &npc.name, true)
                    .or_else(|| crate::npc_body::npc_model(npc.id))
                    .or_else(|| crate::npc_body::cast_creature(npc.id, &npc.name))
            })
            .flatten();
        let mut scale = recovered.as_ref().map(|(_, s)| *s);
        let mut animation = if let Some((rig, _)) = recovered {
            Playback::creature(rig)
        } else if let Some(Ok(body)) = self.looks.as_mut().map(|l| l.body(npc.id)) {
            Playback::Hume(body)
        } else {
            if self.looks.is_some() {
                log::info!(
                    "resident {:#010x} {}: no look or rig; name plate only",
                    npc.id,
                    npc.name
                );
                scale = Some(UNSEEN);
            }
            let base = base.ok_or("no character body for residents")?;
            Playback::Hume(
                base.npc(asset_cache::character::HumeHead::Default)
                    .map_err(|e| e.to_string())?,
            )
        };
        if let Some(rig) = crate::npc_body::mammet(&npc.name) {
            animation.attach_mammet(rig);
        }
        animation
            .update(state, npc.id, false, 0.)
            .map_err(|e| e.to_string())?;
        let mesh = animation.mesh().map_err(|e| e.to_string())?;
        let surface = animation.surface().map_err(|e| e.to_string())?;
        let mut renderer = MeshRenderer::new(device, format);
        renderer.upload_dynamic(device, queue, &mesh);
        renderer.attach_surface(device, queue, &mesh, &surface)?;
        let local = scale.map_or(glam::Mat4::IDENTITY, |s| {
            glam::Mat4::from_scale(Vec3::splat(s))
        });
        let model = crate::play::npc_model(state, npc) * local;
        renderer.set_model(model);
        let mut arms = crate::npc_arms(device, queue, format, &animation);
        for arm in &mut arms {
            arm.set_model(model);
        }
        Ok(SceneNpc {
            pose: Default::default(),
            id: npc.id,
            renderer,
            animation,
            local,
            weapon: None,
            arms,
        })
    }
}

/// re772: a field spawn's body, exactly as the scene's start builds an area
/// hostile bound to a registered creature (its rig, the binding's scale and
/// yaw in `local`).
fn build_hostile(
    (device, queue, format): (&wgpu::Device, &wgpu::Queue, wgpu::TextureFormat),
    state: &PlayState,
    npc: &world_core::interaction::Npc,
    rig: std::sync::Arc<asset_cache::creature::Creature>,
    local: glam::Mat4,
) -> Result<SceneNpc, String> {
    let mut animation = Playback::creature(rig);
    if let Some(rig) = crate::npc_body::mammet(&npc.name) {
        animation.attach_mammet(rig);
    }
    animation
        .update(state, npc.id, false, 0.)
        .map_err(|e| e.to_string())?;
    let mesh = animation.mesh().map_err(|e| e.to_string())?;
    let surface = animation.surface().map_err(|e| e.to_string())?;
    let mut renderer = MeshRenderer::new(device, format);
    renderer.upload_dynamic(device, queue, &mesh);
    renderer.attach_surface(device, queue, &mesh, &surface)?;
    let model = crate::play::npc_model(state, npc) * local;
    renderer.set_model(model);
    let mut arms = crate::npc_arms(device, queue, format, &animation);
    for arm in &mut arms {
        arm.set_model(model);
    }
    Ok(SceneNpc {
        pose: Default::default(),
        id: npc.id,
        renderer,
        animation,
        local,
        weapon: None,
        arms,
    })
}

/// The name label height of a body (as the scene sets its NPCs').
pub fn label_height(
    plates: &mut crate::nameplates::Nameplates,
    npc: &SceneNpc,
) -> Result<(), String> {
    let mesh = npc.animation.mesh().map_err(|e| e.to_string())?;
    let bound = mesh.bounds().ok_or("resident mesh is empty")?;
    let height = npc.local.transform_point3(Vec3::from(bound.max)).y;
    plates.set_actor_height(npc.id, height);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn the_nearest_residents_in_range_are_held_within_the_room() {
        let residents: Vec<(u32, f32)> = (0..10).map(|i| (i, 10. * i as f32)).collect();
        let held = HashSet::new();
        // Room 3, budget 8: the three nearest in range.
        let (drop, add) = plan(&residents, &held, 3, 8, None);
        assert!(drop.is_empty());
        assert_eq!(add, [0, 1, 2]);
        // Budget 2: the two nearest this step.
        assert_eq!(plan(&residents, &held, 3, 2, None).1, [0, 1]);
        // A large room: every one within STREAM_IN (0..=50 m: ids 0-5).
        assert_eq!(plan(&residents, &held, 64, 64, None).1, [0, 1, 2, 3, 4, 5]);
    }

    #[test]
    fn bodies_go_only_past_the_outer_range_and_swaps_need_a_margin() {
        let held: HashSet<u32> = [1, 2].into_iter().collect();
        // 1 at 60 m (between the ranges) stays; 2 at 70 m goes.
        let (drop, add) = plan(&[(1, 60.), (2, 70.)], &held, 8, 8, None);
        assert_eq!((drop, add), (vec![2], vec![]));
        // Full room: 3 at 52 m is not 10 m nearer than 1 at 60 m.
        let held: HashSet<u32> = [1].into_iter().collect();
        let (drop, add) = plan(&[(1, 60.), (3, 52.)], &held, 1, 8, None);
        assert!(drop.is_empty() && add.is_empty());
        // 4 at 20 m is: it takes 1's place.
        let (drop, add) = plan(&[(1, 60.), (4, 20.)], &held, 1, 8, None);
        assert_eq!((drop, add), (vec![1], vec![4]));
        // The talking resident is never let go, not even over the room.
        let (drop, _) = plan(&[(1, 90.)], &held, 0, 8, Some(1));
        assert!(drop.is_empty());
        let held: HashSet<u32> = [1, 2].into_iter().collect();
        let (drop, _) = plan(&[(1, 30.), (2, 20.)], &held, 1, 8, Some(1));
        assert_eq!(drop, [2]);
    }

    /// re772: field spawns stream with their own ranges and room; a held
    /// (selected or fighting) one is planned at distance 0, so it is never
    /// let go and comes first.
    /// The streaming ranges follow the draw distance: the old constants at
    /// the original's 50 units, as far beyond any other, and field spawns
    /// never stream in later than the target range allows.
    #[test]
    fn streaming_ranges_follow_the_draw_distance() {
        assert_eq!(resident_ranges(RESIDENT_RANGE), (STREAM_IN, STREAM_OUT));
        assert_eq!(
            hostile_ranges(world_core::authority::TARGET_RANGE),
            (HOSTILE_IN, HOSTILE_OUT)
        );
        assert_eq!(hostile_ranges(20.), (HOSTILE_IN, HOSTILE_OUT));
        for draw in [80., 120.] {
            let (inner, outer) = resident_ranges(draw);
            assert!(inner > draw && outer > inner);
            let (inner, outer) = hostile_ranges(draw);
            assert!(inner > draw && outer > inner);
        }
    }

    #[test]
    fn field_spawns_stream_within_the_target_range_and_keep_fighters() {
        let ranges = (HOSTILE_IN, HOSTILE_OUT);
        const { assert!(HOSTILE_IN > world_core::authority::TARGET_RANGE) };
        let near: Vec<(u32, f32)> = vec![(1, 10.), (2, 55.), (3, 70.), (4, 0.)];
        let (drop, add) = plan_within(&near, &HashSet::new(), HOSTILE_ROOM, 8, None, ranges);
        assert!(drop.is_empty());
        assert_eq!(add, [4, 1, 2]);
        let held: HashSet<u32> = [1, 3].into_iter().collect();
        let (drop, _) = plan_within(&[(1, 80.), (3, 0.)], &held, HOSTILE_ROOM, 8, None, ranges);
        assert_eq!(drop, [1]);
    }

    #[test]
    fn a_smaller_room_lets_the_farthest_go() {
        let held: HashSet<u32> = [1, 2, 3].into_iter().collect();
        let (drop, add) = plan(&[(1, 5.), (2, 40.), (3, 20.)], &held, 2, 8, None);
        assert_eq!((drop, add), (vec![2], vec![]));
    }
}
