//! Strict actor named-task bridge. Provider readiness, named schedulers and
//! actor-owned clip controllers are separate; observer-only mode is explicit.
use super::*;
use asset_cache::original_emote::event_motion as motion;
use engine::event::{NamedTaskAction as Action, NamedTaskReply as Reply, NamedTaskScope};
use std::collections::BTreeMap;
use std::sync::Arc;
fn record_missing(
    out: &mut Vec<motion::MissingDiagnostic>,
    actor: u32,
    name: [u8; 4],
    providers: &[motion::ProviderIdentity],
) -> Result<(), String> {
    if let Some(old) = out.iter_mut().find(|(id, n, _)| *id == actor && *n == name) {
        old.2 = providers.to_vec();
    } else {
        if out.len() >= 4096 {
            return Err("Event ready-missing diagnostic census exceeded".into());
        }
        out.push((actor, name, providers.to_vec()));
    }
    Ok(())
}
fn record_start(
    out: &mut std::collections::BTreeSet<motion::Resource>,
    resource: &motion::Resource,
) -> Result<(), String> {
    if !out.contains(resource) && out.len() >= 4096 {
        return Err("Event started-program census exceeded".into());
    }
    out.insert(resource.clone());
    Ok(())
}
struct ActorHost {
    key: motion::ProviderKey,
    generation: u64,
    providers: motion::ActorProviders,
}
pub(super) struct Host {
    cache: motion::ProviderCache,
    inert: std::collections::BTreeSet<u32>,
    actors: BTreeMap<u32, ActorHost>,
    runtime: motion::Runtime,
    started: std::collections::BTreeSet<motion::Resource>,
    epoch: Option<u64>,
    clock: f32,
    ready_missing: Vec<motion::MissingDiagnostic>,
    /// Actor-owned action schedulers started in this scene and what they
    /// requested that no presentation consumer has drawn or played yet.
    actions: Vec<ActionStart>,
    /// Live 2E/2F contributions: (start tick, actor, counter, remaining).
    counters: Vec<(f32, u32, u8, f32)>,
    /// 79/8C/A4/A5 family selections awaiting their tick: (tick, actor,
    /// family, slot).
    families: Vec<(f32, u32, [u8; 4], FamilySlot)>,
    /// BA base-motion locks awaiting their tick: (tick, actor, locked), and
    /// A3 slot requests: (tick, request).
    locks: Vec<(f32, u32, bool)>,
    slots: Vec<(f32, asset_cache::action_effects::scheduler::SlotRequest)>,
    /// (BA locks and A3 slot requests applied, not applied for lack of a
    /// body that presents them), and B0 type-6 stops seen (the engine has
    /// no type-6 objects).
    lock_slot_stats: (usize, usize),
    object_stops: usize,
    families_applied: usize,
    families_unapplied: usize,
    /// Area-task starts: (index into `actions`, area id).
    area_starts: Vec<(usize, u32)>,
    area_noops: usize,
    /// 75 weapon-visibility requests awaiting their tick: (tick, request).
    visibility: Vec<(
        f32,
        asset_cache::action_effects::scheduler::VisibilityRequest,
    )>,
    /// (75 requests applied to a bound weapon assembly, not applied because
    /// the body has none).
    visibility_stats: (usize, usize),
    /// Peak simultaneous live 2E/2F contributions on any one actor.
    counter_peak: [u32; 2],
    /// re700: each creature body's selected provider key, with the rig it
    /// was computed from. The key is a pure function of the actor id, this
    /// host's immutable provider cache and the rig's contents. A `Creature`
    /// has no mutation, and holding the `Arc` keeps that rig alive and
    /// shared, so the same pointer always means the same contents.
    /// Recomputing it fingerprinted the whole posed rig on every pass
    /// (97% of 152/44's check time).
    creature_keys: RigKeys<asset_cache::creature::Creature, motion::CreatureKey>,
}
/// Keys computed once per (actor, rig `Arc`): a lookup with the same actor
/// and the same shared rig returns the kept key; another rig recomputes it.
/// A refusal is never kept, so it is computed (and returned) again.
struct RigKeys<R, K>(std::cell::RefCell<BTreeMap<u32, (Arc<R>, K)>>);
impl<R, K: Clone> Default for RigKeys<R, K> {
    fn default() -> Self {
        Self(Default::default())
    }
}
impl<R, K: Clone> RigKeys<R, K> {
    fn get(
        &self,
        id: u32,
        rig: &Arc<R>,
        compute: impl FnOnce() -> Result<K, String>,
    ) -> Result<K, String> {
        if let Some((held, key)) = self.0.borrow().get(&id) {
            if Arc::ptr_eq(held, rig) {
                return Ok(key.clone());
            }
        }
        let key = compute()?;
        self.0.borrow_mut().insert(id, (rig.clone(), key.clone()));
        Ok(key)
    }
}
/// Native idle/battle/corpse/rx1 family names that survive a 2E destruction's
/// motion-family re-evaluation (SPEC-shadow152-model-init-closure).
use asset_cache::action_effects::scheduler::FamilySlot;
const KEPT_FAMILIES: [&[u8; 3]; 10] = [
    b"idl", b"1dl", b"2dl", b"3dl", b"btl", b"1tl", b"2tl", b"3tl", b"cor", b"rx1",
];
/// One event-started actor action scheduler (for example a priest's damg),
/// evaluated with no retained action-result context.
#[derive(Clone, Debug)]
pub(crate) struct ActionStart {
    pub source: u32,
    pub target: u32,
    pub name: [u8; 4],
    pub tick: f32,
    /// Owned monster model id (the provider file minus 1300) and seed, so a
    /// presentation consumer can bind the same baked program and particles.
    /// `None` for a PC event bank, which has no baked actor-effects entry.
    pub model: Option<u16>,
    /// The actor-effects entry that presents this start: a monster model's
    /// `ACTOR_CATEGORY` entry, or an `EVENT_BANK_CATEGORY` entry for a PC
    /// event bank or area routine (file id and skeleton race).
    pub key: Option<asset_cache::action_effects::Key>,
    /// Generator launches the scheduler skipped for lack of a presentation
    /// context (no-consumer starts only).
    pub skipped_launches: usize,
    pub seed: u64,
    pub program: Arc<motion::ActionProgram>,
    pub evaluation: asset_cache::action_effects::scheduler::Evaluation,
    /// (evaluation tick, generator name) of every launch this start made.
    pub launched: Vec<(u16, [u8; 4])>,
}
impl ActionStart {
    /// The last tick any evaluated operation is due.
    fn evaluation_end(&self) -> u16 {
        self.evaluation
            .operations
            .iter()
            .map(|op| op.at)
            .max()
            .unwrap_or(0)
    }
    /// The presentation this scene requested but did not present: sounds,
    /// generator launches and reactions (no live effects/audio consumer is
    /// attached to event actors yet).
    pub(crate) fn unpresented(&self) -> String {
        let launches = self
            .evaluation
            .tracks
            .iter()
            .flat_map(|t| t.commands.iter())
            .filter(|c| {
                matches!(
                    c.op,
                    asset_cache::original_emote_particle::ActionOp::Launch { .. }
                )
            })
            .count();
        format!(
            "{:08x}->{:08x} {} at tick {:.0}: {} sounds {:?}, {launches} generator launches, {} reactions, {} control counters, {} family selects, {} weapon visibility requests, {} empty-registry transitions, {} skipped launches{}",
            self.source,
            self.target,
            String::from_utf8_lossy(&self.name),
            self.tick,
            self.evaluation.sounds.len(),
            self.evaluation
                .sounds
                .iter()
                .map(|s| (s.at, s.wave))
                .collect::<Vec<_>>(),
            self.evaluation.reactions.len(),
            self.evaluation.counters.len(),
            self.evaluation.families.len(),
            self.evaluation.visibility.len(),
            self.evaluation.transitions.len(),
            self.skipped_launches,
            match (self.model, self.key) {
                (None, Some(key)) => format!(
                    " (PC event bank or area routine, file {} race {}: {})",
                    key.action,
                    key.race,
                    if self.program.set.presents_effects() {
                        "presented only with a baked event-bank entry"
                    } else {
                        "its program presents nothing, so no entry is needed"
                    }
                ),
                (None, None) => {
                    " (PC event bank or area routine: presented only with a baked event-bank entry)"
                        .into()
                }
                (Some(_), _) => String::new(),
            }
        )
    }
}
/// The source actor's body decides how a start is presented: a creature's
/// program comes from its own model (`ACTOR_CATEGORY`, model id), a PC
/// body's from an event bank (`EVENT_BANK_CATEGORY`, file and race). File
/// arithmetic never decides it: an event bank id is not a model.
fn start_action(
    install: &motion::Install,
    source: Option<&motion::ProviderKey>,
    epoch: u64,
    prior: &[ActionStart],
) -> Result<ActionStart, String> {
    let action = install
        .program
        .action
        .as_ref()
        .ok_or("Named action install has no action scheduler")?;
    use asset_cache::action_effects::{Key, ACTOR_CATEGORY, EVENT_BANK_CATEGORY};
    let (model, key) = match source {
        Some(motion::ProviderKey::Creature(creature)) => {
            if install.program.resource.file != 1300 + u32::from(creature.model) {
                return Err("Creature action program is not from its own model".into());
            }
            (
                Some(creature.model),
                Some(Key {
                    category: ACTOR_CATEGORY,
                    action: creature.model,
                    race: formats::pc_tables::LookRace::HumeMale as u8,
                }),
            )
        }
        Some(motion::ProviderKey::Pc(pc)) => (
            None,
            u16::try_from(install.program.resource.file)
                .ok()
                .map(|file| Key {
                    category: EVENT_BANK_CATEGORY,
                    action: file,
                    race: pc.race,
                }),
        ),
        None => (None, None),
    };
    let mut started = start_program(
        action,
        [install.source.entity, install.target.entity],
        install.program.resource.name,
        install.tick,
        model,
        true,
        false,
        epoch,
        prior,
    )?;
    started.key = key;
    Ok(started)
}
/// Evaluate one op 0x73 / 0xAD action visual start
/// (SPEC-event-action-visual): `main` of `program` (the baked entry of
/// the action-visual file for the performer's body) on `source` aimed at
/// `target` at `tick`, with no retained action-result context. Like a
/// player bank it is not added to the host's actions: nothing in the
/// event waits on or stops it, so a scene without a host starts it too
/// (`epoch` 0 and no `prior` starts).
pub(super) fn action_visual_start(
    program: motion::ActionProgram,
    [source, target]: [u32; 2],
    tick: f32,
    (epoch, prior): (u64, &[ActionStart]),
) -> Result<ActionStart, String> {
    start_program(
        &Arc::new(program),
        [source, target],
        *b"main",
        tick,
        None,
        false,
        true,
        epoch,
        prior,
    )
}
/// Evaluate one actor-owned or area routine on the action scheduler with no
/// retained action-result context. `body_steps_owned` is set for an actor
/// body whose 07/08/28 steps run on the named runtime. `scoped_stops`
/// admits 5F exact-resource stops, which the scheduler applies to this
/// start's own resource instances only (an action visual's spell file, as a
/// gameplay cast does).
#[allow(clippy::too_many_arguments)] // One start's identity and policy.
fn start_program(
    action: &Arc<motion::ActionProgram>,
    [source, target]: [u32; 2],
    name: [u8; 4],
    tick: f32,
    model: Option<u16>,
    body_steps_owned: bool,
    scoped_stops: bool,
    epoch: u64,
    prior: &[ActionStart],
) -> Result<ActionStart, String> {
    use asset_cache::action_effects::scheduler::{Actor, Context, Invocation, Target};
    let actor = |entity: u32| Actor {
        entity,
        // The actor's own model resources (resolver files0/1); the resident
        // system bank is always admitted by the scheduler.
        invocation: Some(Invocation {
            resources: vec![0, 1],
            ranged_class: None,
            selection_suppressed: None,
        }),
        ..Default::default()
    };
    // Deterministic per start, so a redraw or a cold restore of the same
    // event start never rerolls its random alternatives.
    let seed = epoch ^ (u64::from(source) << 32) ^ u64::from(tick.to_bits());
    let context = Context {
        source: actor(source),
        targets: vec![Target {
            actor: actor(target),
            variables: Default::default(),
        }],
        // Event 2C/2D supply no retained action-result context.
        retained: false,
        enabled_content: 1,
        body_steps_owned,
        seed,
        ..Default::default()
    };
    let evaluation = action.set.evaluate_operations(&context, 3600);
    let generators = action.particles.generators();
    use asset_cache::original_emote_particle as px;
    // (tick, generator name, track) of every launch here.
    let launches: Vec<(u16, [u8; 4], usize)> = evaluation
        .tracks
        .iter()
        .enumerate()
        .flat_map(|(n, t)| t.commands.iter().map(move |c| (n, c)))
        .filter_map(|(n, c)| match c.op {
            px::ActionOp::Launch { generator, .. } => generators
                .get(usize::from(generator))
                .map(|g| (c.at, g.name(), n)),
            _ => None,
        })
        .collect();
    let launched: Vec<(u16, [u8; 4])> = launches.iter().map(|&(at, n, _)| (at, n)).collect();
    let earlier_start = |name: [u8; 4], any_source: bool| {
        prior
            .iter()
            .filter(|a| any_source || a.source == source)
            .flat_map(|a| a.launched.iter())
            .any(|(_, n)| *n == name)
    };
    // A stop whose target could not be linked is admitted only for a
    // proven-empty registry: neither an earlier start by this actor nor an
    // earlier launch here produced that generator.
    let active = |name: [u8; 4], at: u16| {
        earlier_start(name, false) || launched.iter().any(|(t, n)| *n == name && *t <= at)
    };
    let mut unlinked_stops = 0;
    for op in &evaluation.operations {
        if let asset_cache::action_effects::scheduler::OperationKind::Command(c) = &op.kind {
            if matches!(c.opcode, 0x1e | 0x2d) && c.link.is_none() {
                let name = c
                    .args
                    .first()
                    .ok_or("Truncated actor action stop")?
                    .to_le_bytes();
                if active(name, op.at) {
                    return Err(format!(
                        "Actor action stop of active unlinked generator {} is unsupported",
                        String::from_utf8_lossy(&name)
                    ));
                }
                unlinked_stops += 1;
            }
        }
    }
    // A 3F transfers active FROM work at its tick in the caller track's
    // own simulation (SPEC-action-3f-active-transfer). Each run and track
    // simulates separately, so FROM work the selector could also reach in
    // another simulation (an earlier start, or for shared non-attached FROM
    // work any other track) is refused rather than missed. An unlinked 3F is
    // admitted only for a proven-empty registry.
    for transition in &evaluation.transitions {
        let pair = format!(
            "{}->{}",
            String::from_utf8_lossy(&transition.from),
            String::from_utf8_lossy(&transition.to)
        );
        let Some((from, _)) = transition.generators else {
            if active(transition.from, transition.at) {
                return Err(format!(
                    "Active generator transition {pair} is unlinked (a generator is not presentable); transfer is unsupported"
                ));
            }
            continue;
        };
        let shared = generators
            .get(usize::from(from))
            .ok_or("Actor action transition generator outside the particle set")?
            .transfer_branch()
            == px::TransferBranch::Shared;
        if earlier_start(transition.from, shared) {
            return Err(format!(
                "Active generator transition {pair} may meet FROM work of an earlier action start; cross-run transfer is unsupported"
            ));
        }
        let own = evaluation
            .tracks
            .iter()
            .position(|t| t.swapped == transition.swapped && t.target == transition.track_target);
        if shared
            && launches.iter().any(|&(at, n, track)| {
                n == transition.from && at <= transition.at && Some(track) != own
            })
        {
            return Err(format!(
                "Active generator transition {pair} of shared FROM work launched on another scheduler track is unsupported"
            ));
        }
    }
    let skipped_stops = evaluation
        .diagnostics
        .iter()
        .filter(|d| {
            d.contains("independent resource consumer op2d skipped")
                || d.contains("independent resource consumer op1e skipped")
        })
        .count();
    if skipped_stops != unlinked_stops {
        return Err("Actor action stop census differs from scheduler diagnostics".into());
    }
    // With no presentation consumer (a PC event bank or an area routine), a
    // generator launch the scheduler skipped and continued past is reported
    // as unpresented, not refused. Baked actor-effects programs keep the
    // refusal.
    let unpresented_launch =
        |d: &str| model.is_none() && d.contains("independent resource consumer op02 skipped");
    let skipped_launches = evaluation
        .diagnostics
        .iter()
        .filter(|d| unpresented_launch(d))
        .count();
    let scoped_stop = |d: &str| scoped_stops && d.starts_with("5F exact-resource stop is scoped");
    if let Some(error) = evaluation.diagnostics.iter().find(|d| {
        !d.starts_with("independent")
            && !d.contains("independent resource consumer op2d skipped")
            && !d.contains("independent resource consumer op1e skipped")
            && !unpresented_launch(d)
            && !scoped_stop(d)
    }) {
        return Err(format!("Actor action scheduler failed: {error}"));
    }
    Ok(ActionStart {
        source,
        target,
        name,
        tick,
        model,
        key: None,
        skipped_launches,
        seed,
        program: action.clone(),
        evaluation,
        launched,
    })
}
/// Per-scene strict coverage gate (`FFXI_EVENT_STRICT_SCENES`): a file of
/// `<zone>/<event>` lines naming the scenes the supplied provider cache was
/// certified for. With the list, only listed scenes run under the strict named
/// host and every other scene keeps the established non-strict path. Without
/// it, every scene is strict whenever `FFXI_EVENT_MOTIONS` is supplied (the
/// checks' mode). A malformed list is an error, never a silent fallback. A
/// list named but not there yet (a build whose certification is pending)
/// certifies no scene: every scene keeps the non-strict path, never the
/// strict one. The list is read once, at the first scene of a run.
/// The parsed list, or None when no list is supplied.
type StrictScenes = Result<Option<std::collections::BTreeSet<(u32, u16)>>, String>;
pub(super) fn strict_scene(zone: u32, event: u16) -> Result<bool, String> {
    static LIST: std::sync::OnceLock<StrictScenes> = std::sync::OnceLock::new();
    let list = LIST.get_or_init(|| {
        let Some(path) = std::env::var_os("FFXI_EVENT_STRICT_SCENES") else {
            return Ok(None);
        };
        read_strict_scenes(std::path::Path::new(&path)).map(Some)
    });
    match list {
        Ok(None) => Ok(true),
        Ok(Some(scenes)) => Ok(scenes.contains(&(zone, event))),
        Err(error) => Err(error.clone()),
    }
}
/// The list at `path`; an absent file is an empty list (no scene certified).
fn read_strict_scenes(
    path: &std::path::Path,
) -> Result<std::collections::BTreeSet<(u32, u16)>, String> {
    match std::fs::read_to_string(path) {
        Ok(text) => parse_strict_scenes(&text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            log::warn!(
                "strict scene list {} is not there (certification pending?): every scene plays on the non-strict path",
                path.display()
            );
            Ok(Default::default())
        }
        Err(e) => Err(format!("Strict scene list unreadable: {e}")),
    }
}
fn parse_strict_scenes(text: &str) -> Result<std::collections::BTreeSet<(u32, u16)>, String> {
    let mut scenes = std::collections::BTreeSet::new();
    for line in text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        let parsed = line
            .split_once('/')
            .and_then(|(z, e)| Some((z.parse::<u32>().ok()?, e.parse::<u16>().ok()?)));
        let Some(scene) = parsed else {
            return Err(format!("Malformed strict scene line {line:?}"));
        };
        if scenes.len() >= 65536 || !scenes.insert(scene) {
            return Err(format!("Duplicate or excessive strict scene {line:?}"));
        }
    }
    Ok(scenes)
}
impl Host {
    pub(super) fn environment() -> Result<Option<Self>, String> {
        let Some(path) = std::env::var_os("FFXI_EVENT_MOTIONS") else {
            return Ok(None);
        };
        let cache = motion::ProviderCache::read(std::path::Path::new(&path))?;
        Ok(Some(Self {
            cache,
            inert: Default::default(),
            actors: BTreeMap::new(),
            runtime: Default::default(),
            started: Default::default(),
            epoch: None,
            clock: 0.,
            ready_missing: vec![],
            actions: vec![],
            counters: vec![],
            families: vec![],
            locks: vec![],
            slots: vec![],
            lock_slot_stats: (0, 0),
            object_stops: 0,
            families_applied: 0,
            families_unapplied: 0,
            visibility: vec![],
            visibility_stats: (0, 0),
            area_starts: vec![],
            area_noops: 0,
            counter_peak: [0; 2],
            creature_keys: Default::default(),
        }))
    }
    pub(super) fn bind_scene(&self, data: &engine::event::ZoneData) -> Result<(), String> {
        self.cache.validate_event_source(data)
    }
    pub(super) fn admit_scene(
        &self,
        data: &engine::event::ZoneData,
        event: u16,
        own_body: Option<&crate::avatar::Playback>,
        npcs: &[crate::SceneNpc],
        spawned: &[crate::SceneNpc],
    ) -> Result<(), String> {
        let census = motion::catalog::Census::scene(data, event);
        if !census.incomplete.is_empty() {
            return Err(format!(
                "Strict scene {}/{event} lacks complete named endpoint census: {:?}",
                data.zone, census.incomplete
            ));
        }
        let participants = data.participants(event);
        let mut checked = std::collections::BTreeSet::new();
        for request in census.requirements.iter().filter(|r| r.actor_owned()) {
            if [request.source, request.target]
                .into_iter()
                .any(|id| id != formats::event::PLAYER_ACTOR && !participants.contains(&id))
            {
                continue;
            }
            if !checked.insert(request.source) {
                continue;
            }
            let (key, _, _) = if request.source == formats::event::PLAYER_ACTOR {
                let body=own_body.ok_or("Scene reaches own-player named motion; real avatar endpoint required before entry")?;
                (
                    motion::ProviderKey::Pc(body.event_provider_key()?),
                    body.action_generation(),
                    body.character(),
                )
            } else {
                let npc = npcs
                    .iter()
                    .chain(spawned)
                    .find(|n| n.id == request.source)
                    .ok_or_else(|| {
                        format!(
                            "Scene named source{:08x} has no actual selected body",
                            request.source
                        )
                    })?;
                // The census is conservative. An engine-authored prop never
                // hosts a body, so entry does not pre-admit it; if one of its
                // requests is actually serviced, `service` still refuses it.
                if matches!(
                    npc.animation,
                    crate::npc_animation::Playback::AuthoredBook
                        | crate::npc_animation::Playback::AuthoredCrystal
                        | crate::npc_animation::Playback::AuthoredFire
                ) {
                    continue;
                }
                self.actual(npc)?
            };
            self.bind(request.source, &key)?;
        }
        Ok(())
    }
    pub(super) fn inert(
        &mut self,
        data: &engine::event::ZoneData,
        event: u16,
        id: u32,
    ) -> Result<bool, String> {
        let admitted = self.cache.inert_participant(data, event, id)?;
        if admitted {
            self.inert.insert(id);
        }
        Ok(admitted)
    }
    fn actual<'a>(
        &self,
        npc: &'a crate::SceneNpc,
    ) -> Result<
        (
            motion::ProviderKey,
            u64,
            &'a asset_cache::character::AnimatedCharacter,
        ),
        String,
    > {
        if !npc.animation.event_body_ready() {
            return Err(format!(
                "Named event body {:08x} has an unsupported concurrent form/overlay ({})",
                npc.id,
                npc.animation.event_body_state()
            ));
        }
        match &npc.animation {
            crate::npc_animation::Playback::Hume(body)
            | crate::npc_animation::Playback::BoundHume(body)
            | crate::npc_animation::Playback::Companion { playback: body, .. } => Ok((
                motion::ProviderKey::Pc(body.event_provider_key()?),
                body.action_generation(),
                body.character(),
            )),
            crate::npc_animation::Playback::Creature {
                rig,
                generation,
                mammet: None,
                ..
            } => Ok((
                motion::ProviderKey::Creature(self.creature_key(npc.id, rig)?),
                *generation,
                rig.event_character(),
            )),
            _ => Err("Actual event source body class has no provider routing".into()),
        }
    }
    /// The provider cache's selected key for a creature body, computed once
    /// per (actor, rig) (see `creature_keys`).
    fn creature_key(
        &self,
        id: u32,
        rig: &Arc<asset_cache::creature::Creature>,
    ) -> Result<motion::CreatureKey, String> {
        self.creature_keys
            .get(id, rig, || self.cache.selected_creature(id, rig))
    }
    fn bind(&self, id: u32, key: &motion::ProviderKey) -> Result<motion::ActorProviders, String> {
        match key {
            motion::ProviderKey::Pc(key) => self.cache.bind(id, key),
            motion::ProviderKey::Creature(key) => self.cache.bind_creature(id, key),
        }
    }
    pub(super) fn service(
        &mut self,
        player: &mut Player,
        mut own_body: Option<&mut crate::avatar::Playback>,
        npcs: &mut [crate::SceneNpc],
        spawned: &mut [crate::SceneNpc],
        motions: &asset_cache::events::Motions,
    ) -> Result<(), String> {
        let epoch = player
            .named_task_epoch()
            .ok_or("Strict motion host has no typed player epoch")?;
        if self.epoch.is_some_and(|prior| prior != epoch) {
            return Err("Motion host rebound to a different event lifetime".into());
        }
        self.epoch = Some(epoch);
        let time = player.clock();
        // A long frame arrives as fixed-step passes (`super::passes`); a
        // larger delta is a skipped pass or a regressed clock.
        let delta = super::passes::pass_delta(self.clock, time)?;
        for npc in npcs
            .iter()
            .chain(spawned.iter())
            .filter(|n| player.actor(n.id).is_some() && self.actors.contains_key(&n.id))
        {
            let (key, generation, _) = self.actual(npc)?;
            if let Some(old) = self.actors.get(&npc.id) {
                if old.key != key || old.generation != generation {
                    return Err(format!(
                        "Event actor{:08x} appearance/generation changed",
                        npc.id
                    ));
                }
            }
        }
        if let Some(old) = self.actors.get(&formats::event::PLAYER_ACTOR) {
            let body = own_body
                .as_deref()
                .ok_or("Own-player named body endpoint unavailable")?;
            if old.key != motion::ProviderKey::Pc(body.event_provider_key()?)
                || old.generation != body.action_generation()
            {
                return Err("Own-player actual body/generation changed".into());
            }
        }
        let mut endpoints = npcs
            .iter()
            .chain(spawned.iter())
            .filter(|npc| player.actor(npc.id).is_some())
            .filter_map(|npc| {
                npc.animation.action_generation().map(|generation| {
                    (
                        npc.id,
                        motion::Endpoint {
                            entity: npc.id,
                            generation,
                        },
                    )
                })
            })
            .collect::<Vec<_>>();
        if let Some(body) = own_body.as_deref() {
            endpoints.push((
                formats::event::PLAYER_ACTOR,
                motion::Endpoint {
                    entity: formats::event::PLAYER_ACTOR,
                    generation: body.action_generation(),
                },
            ));
        }
        self.runtime.control_endpoints(endpoints)?;
        // Fresh event stop/start requests precede this manager pass. A stop
        // at the next command's due tick must prevent that future command;
        // already installed controller output remains independent.
        // Area tasks (event 2D/51/54) run on the current area's file, not on
        // an actor (SPEC-event-area-task).
        for request in player.take_named_tasks(|r| r.scope == NamedTaskScope::Area) {
            let answer = self.area_task(player, &request);
            player.reply_named_task(&request, answer.unwrap_or_else(Reply::Unavailable))?;
        }
        let requests = player.take_named_tasks(|r| r.scope == NamedTaskScope::Actor);
        for request in requests {
            if self.epoch.is_some_and(|epoch| epoch != request.epoch) {
                return Err("Event named bridge epoch changed".into());
            }
            self.epoch = Some(request.epoch);
            let source = motion::Endpoint {
                entity: request.source,
                generation: request.epoch,
            };
            let target = motion::Endpoint {
                entity: request.target,
                generation: request.epoch,
            };
            if player.actor(target.entity).is_none() {
                return Err("Event target endpoint no longer participating".into());
            }
            let (key, generation, character) = if source.entity == formats::event::PLAYER_ACTOR {
                let body = own_body
                    .as_deref()
                    .ok_or("Reached own-player named request lacks actual avatar endpoint")?;
                (
                    motion::ProviderKey::Pc(body.event_provider_key()?),
                    body.action_generation(),
                    body.character(),
                )
            } else {
                let npc = npcs
                    .iter()
                    .chain(spawned.iter())
                    .find(|n| n.id == source.entity)
                    .ok_or("Event source actual body no longer available")?;
                self.actual(npc)?
            };
            if self.inert.contains(&source.entity) {
                return Err("Certified inert endpoint received active named work".into());
            }
            if !self.actors.contains_key(&source.entity) {
                let providers = self.bind(source.entity, &key).map_err(|error| {
                    format!(
                        "Event source{:08x} actual provider assembly unavailable: {error}",
                        source.entity
                    )
                })?;
                self.actors.insert(
                    source.entity,
                    ActorHost {
                        providers,
                        key,
                        generation,
                    },
                );
            }
            let actor = self.actors.get_mut(&source.entity).unwrap();
            let answer = (|| -> Result<Reply, String> {
                if let Action::LoadStart {
                    file,
                    race,
                    load_only,
                } = request.action
                {
                    actor
                        .providers
                        .load_event(file, race, motions.get(&file).cloned())?;
                    if load_only {
                        return Ok(Reply::Ready);
                    }
                }
                match request.action {
                    Action::LoadStart { .. } => {
                        let old = self
                            .runtime
                            .remembered(source)
                            .map(|(name, _)| actor.providers.identity(name, character));
                        let old = match old {
                            Some(motion::IdentityLookup::Present(r)) => Some(r),
                            Some(motion::IdentityLookup::Pending) => return Ok(Reply::Busy),
                            Some(motion::IdentityLookup::Unavailable(e)) => return Err(e),
                            _ => None,
                        };
                        let found = actor.providers.lookup(request.name, character);
                        if let motion::Lookup::Present(program) = &found {
                            record_start(&mut self.started, &program.resource)?;
                        }
                        let missing = match &found {
                            motion::Lookup::ReadyMissing(proof) => {
                                record_missing(
                                    &mut self.ready_missing,
                                    source.entity,
                                    request.name,
                                    proof.providers(),
                                )?;
                                true
                            }
                            _ => false,
                        };
                        if !self.runtime.replace_at(
                            old.as_ref(),
                            found,
                            request.name,
                            source,
                            target,
                            time,
                        )? {
                            return Ok(Reply::Busy);
                        }
                        Ok(if missing {
                            Reply::ReadyMissing
                        } else {
                            Reply::Ready
                        })
                    }
                    Action::Start => match actor.providers.lookup(request.name, character) {
                        motion::Lookup::Present(program) => {
                            record_start(&mut self.started, &program.resource)?;
                            self.runtime.start_at(program, source, target, time)?;
                            Ok(Reply::Ready)
                        }
                        motion::Lookup::ReadyMissing(proof) => {
                            record_missing(
                                &mut self.ready_missing,
                                source.entity,
                                request.name,
                                proof.providers(),
                            )?;
                            Ok(Reply::ReadyMissing)
                        }
                        motion::Lookup::Pending => Ok(Reply::Busy),
                        motion::Lookup::Unavailable(e) => Err(e),
                    },
                    Action::Stop | Action::Query => {
                        match actor.providers.identity(request.name, character) {
                            motion::IdentityLookup::Present(resource) => {
                                if request.action == Action::Stop {
                                    self.runtime.stop(&resource, source, target);
                                    Ok(Reply::Ready)
                                } else {
                                    Ok(if self.runtime.active(&resource, source, target) {
                                        Reply::Busy
                                    } else {
                                        Reply::Ready
                                    })
                                }
                            }
                            motion::IdentityLookup::ReadyMissing(proof) => {
                                record_missing(
                                    &mut self.ready_missing,
                                    source.entity,
                                    request.name,
                                    proof.providers(),
                                )?;
                                Ok(Reply::ReadyMissing)
                            }
                            motion::IdentityLookup::Pending => Ok(Reply::Busy),
                            motion::IdentityLookup::Unavailable(e) => Err(e),
                        }
                    }
                }
            })();
            player.reply_named_task(&request, answer.unwrap_or_else(Reply::Unavailable))?;
        }
        self.runtime.advance(delta)?;
        self.clock = time;
        let installs = self.runtime.take_installs();
        let epoch = self.epoch.unwrap_or(1);
        // Publish only this event manager's contribution. Gameplay busy and
        // existing59 ownership keep their separate clocks and counters.
        for npc in npcs
            .iter_mut()
            .chain(spawned.iter_mut())
            .filter(|npc| player.actor(npc.id).is_some())
        {
            let Some(generation) = npc.animation.action_generation() else {
                continue;
            };
            let count = self.runtime.control_count(motion::Endpoint {
                entity: npc.id,
                generation,
            });
            match &mut npc.animation {
                crate::npc_animation::Playback::Hume(body)
                | crate::npc_animation::Playback::BoundHume(body)
                | crate::npc_animation::Playback::Companion { playback: body, .. } => {
                    body.set_event_controls(epoch, count)
                }
                crate::npc_animation::Playback::Creature { event_body, .. } => {
                    event_body.controls = Some((epoch, count))
                }
                _ => (),
            }
        }
        if let Some(body) = own_body.as_deref_mut() {
            body.set_event_controls(
                epoch,
                self.runtime.control_count(motion::Endpoint {
                    entity: formats::event::PLAYER_ACTOR,
                    generation: body.action_generation(),
                }),
            );
        }
        let mut serviced = Vec::new();
        for npc in npcs
            .iter_mut()
            .chain(spawned.iter_mut())
            .filter(|n| player.actor(n.id).is_some() && self.actors.contains_key(&n.id))
        {
            let actor = self
                .actors
                .get(&npc.id)
                .ok_or("Named actor retired during body service")?;
            match &mut npc.animation {
                crate::npc_animation::Playback::Hume(body)
                | crate::npc_animation::Playback::BoundHume(body)
                | crate::npc_animation::Playback::Companion { playback: body, .. } => {
                    Self::install_avatar(body, &actor.providers, &installs, npc.id, epoch, time)?;
                }
                crate::npc_animation::Playback::Creature {
                    rig,
                    event_body,
                    mammet: None,
                    ..
                } => {
                    event_body.service(epoch, time)?;
                    for install in installs.iter().filter(|i| i.source.entity == npc.id) {
                        if install.program.rig != rig.event_character().semantic_rig_identity() {
                            return Err("Non-PC body request rig changed".into());
                        }
                        match install.action {
                            motion::InstallAction::Body(step) => {
                                event_body.controllers.install(&install.program, step)?
                            }
                            motion::InstallAction::Ordinary { .. } => {
                                return Err(
                                    "Non-PC scheduler28 state selector is not yet admitted".into()
                                )
                            }
                            motion::InstallAction::Action => (),
                        }
                    }
                }
                _ => return Err("Named actor body class changed".into()),
            }
            serviced.push(npc.id);
        }
        self.start_actions(&installs, &serviced, epoch)?;
        self.service_actor_state(npcs, spawned, time)?;
        if let Some(actor) = self.actors.get(&formats::event::PLAYER_ACTOR) {
            let body = own_body
                .as_deref_mut()
                .ok_or("Own-player body retired during named service")?;
            Self::install_avatar(
                body,
                &actor.providers,
                &installs,
                formats::event::PLAYER_ACTOR,
                epoch,
                time,
            )?;
            self.start_actions(&installs, &[formats::event::PLAYER_ACTOR], epoch)?;
        }
        self.service_visibility(npcs, spawned, own_body, time)
    }
    /// One area task. Start resolves the name in the current area's file (the
    /// area set by event 34/35, else the zone), then ROM/0/0.DAT, and starts it
    /// on the scheduler with no owner actor. A missing name or endpoint is a
    /// no-op. Stop has no live area task to stop in this host; Query waits
    /// while a matching start in the same area is still running.
    fn area_task(
        &mut self,
        player: &Player,
        request: &engine::event::NamedTaskRequest,
    ) -> Result<Reply, String> {
        if self.epoch.is_some_and(|epoch| epoch != request.epoch) {
            return Err("Event named bridge epoch changed".into());
        }
        // re828: the zone's own area is its client area id (444 above a
        // zone from 256).
        let area = player
            .area()
            .map_or(formats::event::zone_area(player.zone()), u32::from);
        let bytes = self.cache.area_source(area)?;
        let resident = self.cache.resident();
        let present = formats::rom::walk_chunks(bytes)
            .map_err(|e| e.to_string())?
            .iter()
            .any(|r| r.declared & 0x7f == 7 && r.tag == request.name);
        let endpoints = [request.source, request.target]
            .iter()
            .all(|id| player.actor(*id).is_some());
        match request.action {
            Action::Start => {
                if !present || !endpoints {
                    self.area_noops += 1;
                    return Ok(Reply::Ready);
                }
                if self.actions.len() >= 1024 {
                    return Err("Event actor action capacity exceeded".into());
                }
                // Generators place relative to the caster, so its semantic
                // points come from the caster's own skeleton.
                let skeleton = self.cache.skeleton_source(request.source).ok_or_else(|| {
                    format!(
                        "Area task caster{:08x} has no bound skeleton source",
                        request.source
                    )
                })?;
                let (set, particles, _) =
                    asset_cache::original_emote::resolve_event_action_program(
                        bytes,
                        resident.map(<[u8]>::to_vec),
                        skeleton,
                        request.name,
                    )?;
                let program = Arc::new(motion::ActionProgram { set, particles });
                let mut started = start_program(
                    &program,
                    [request.source, request.target],
                    request.name,
                    request.tick,
                    None,
                    false,
                    false,
                    request.epoch,
                    &self.actions,
                )?;
                started.key = self
                    .cache
                    .actor_race(request.source)
                    .zip(
                        u16::try_from(
                            asset_cache::original_emote::event_motion::catalog::area_file(area),
                        )
                        .ok(),
                    )
                    .map(|(race, file)| asset_cache::action_effects::Key {
                        category: asset_cache::action_effects::EVENT_BANK_CATEGORY,
                        action: file,
                        race,
                    });
                self.area_starts.push((self.actions.len(), area));
                self.actions.push(started);
                Ok(Reply::Ready)
            }
            Action::Stop => Ok(Reply::Ready),
            Action::Query => {
                let running = self.area_starts.iter().any(|(index, at)| {
                    let a = &self.actions[*index];
                    *at == area
                        && a.name == request.name
                        && a.source == request.source
                        && a.target == request.target
                        && player.clock() < a.tick + f32::from(a.evaluation_end())
                });
                Ok(if running { Reply::Busy } else { Reply::Ready })
            }
            Action::LoadStart { .. } => Err("Area task cannot load an actor bank".into()),
        }
    }
    /// Evaluate one op 0x7D player bank start (SPEC-event-player-bank-7d):
    /// `main` of `program` (the baked event-bank program of the player's
    /// file and race) on the player toward itself at `tick`, with no
    /// retained action-result context. It is not added to the host's
    /// actions: nothing in the event waits on it, and it owns no body step,
    /// counter, family select or reaction.
    pub(super) fn player_bank_start(
        &self,
        program: motion::ActionProgram,
        tick: f32,
    ) -> Result<ActionStart, String> {
        let player = formats::event::PLAYER_ACTOR;
        start_program(
            &Arc::new(program),
            [player, player],
            *b"main",
            tick,
            None,
            false,
            false,
            self.epoch.unwrap_or(0),
            &self.actions,
        )
    }
    /// What a start of its own ([`action_visual_start`]) reads of the host:
    /// its epoch and the starts before it.
    pub(super) fn starts(&self) -> (u64, &[ActionStart]) {
        (self.epoch.unwrap_or(0), &self.actions)
    }
    /// Area starts presented as no-ops (name absent in the current area's
    /// file, or an endpoint not participating).
    pub(super) fn area_noops(&self) -> usize {
        self.area_noops
    }
    /// Start the actor-owned action schedulers `installs` requested for the
    /// serviced bodies and queue their 2E/2F counters, 79 family selects and
    /// 75 weapon-visibility requests at their ticks.
    fn start_actions(
        &mut self,
        installs: &[motion::Install],
        serviced: &[u32],
        epoch: u64,
    ) -> Result<(), String> {
        for install in installs.iter().filter(|i| {
            matches!(i.action, motion::InstallAction::Action) && serviced.contains(&i.source.entity)
        }) {
            if self.actions.len() >= 1024 {
                return Err("Event actor action capacity exceeded".into());
            }
            let source = self.actors.get(&install.source.entity).map(|a| &a.key);
            let started = start_action(install, source, epoch, &self.actions)?;
            for c in &started.evaluation.counters {
                if self.counters.len() >= 1024 {
                    return Err("Event control counter capacity exceeded".into());
                }
                self.counters.push((
                    started.tick + f32::from(c.at),
                    c.actor,
                    c.counter,
                    c.remaining,
                ));
            }
            for f in &started.evaluation.families {
                if self.families.len() >= 1024 {
                    return Err("Event family select capacity exceeded".into());
                }
                self.families
                    .push((started.tick + f32::from(f.at), f.actor, f.family, f.slot));
            }
            for l in &started.evaluation.locks {
                if self.locks.len() >= 1024 {
                    return Err("Event motion lock capacity exceeded".into());
                }
                self.locks
                    .push((started.tick + f32::from(l.at), l.actor, l.locked));
            }
            for r in &started.evaluation.slots {
                if self.slots.len() >= 1024 {
                    return Err("Event slot visibility capacity exceeded".into());
                }
                self.slots.push((started.tick + f32::from(r.at), *r));
            }
            self.object_stops += started.evaluation.object_stops.len();
            for v in &started.evaluation.visibility {
                if self.visibility.len() >= 1024 {
                    return Err("Event weapon visibility capacity exceeded".into());
                }
                self.visibility.push((started.tick + f32::from(v.at), *v));
            }
            self.actions.push(started);
        }
        Ok(())
    }
    /// Apply due 75 requests to the source PC body's weapon assembly. An
    /// event actor has no gameplay status, so it presents as native status 1
    /// (engine-authored event policy: a status-filtered request applies). A
    /// body with no weapon assembly cannot present the request; it is counted.
    fn service_visibility(
        &mut self,
        npcs: &mut [crate::SceneNpc],
        spawned: &mut [crate::SceneNpc],
        own_body: Option<&mut crate::avatar::Playback>,
        time: f32,
    ) -> Result<(), String> {
        // A3 hides or shows a slot for the routine's own reason. A PC
        // body's weapon slots 0..2 are presented through the same weapon
        // assembly as 75 (ENGINE: one hide flag serves both reasons); a
        // creature's props (slots 3..9) have no separate meshes in its
        // cache and are counted, not presented.
        let (due, pending): (Vec<_>, Vec<_>) = std::mem::take(&mut self.slots)
            .into_iter()
            .partition(|(at, _)| *at <= time);
        self.slots = pending;
        for (_, r) in due {
            if r.slot > 2 {
                self.lock_slot_stats.1 += 1;
                continue;
            }
            self.visibility.push((
                time,
                asset_cache::action_effects::scheduler::VisibilityRequest {
                    at: r.at,
                    source: r.actor,
                    source_life: r.life,
                    tag: r.slot,
                    hide: r.hide,
                    status_filter: 0,
                },
            ));
            self.lock_slot_stats.0 += 1;
        }
        if self.visibility.is_empty() {
            return Ok(());
        }
        let (due, pending): (Vec<_>, Vec<_>) = std::mem::take(&mut self.visibility)
            .into_iter()
            .partition(|(at, _)| *at <= time);
        self.visibility = pending;
        let mut own_body = own_body;
        for (_, request) in due {
            let body = if request.source == formats::event::PLAYER_ACTOR {
                own_body.as_deref_mut()
            } else {
                npcs.iter_mut()
                    .chain(spawned.iter_mut())
                    .find(|n| n.id == request.source)
                    .and_then(|n| match &mut n.animation {
                        crate::npc_animation::Playback::Hume(body)
                        | crate::npc_animation::Playback::BoundHume(body)
                        | crate::npc_animation::Playback::Companion { playback: body, .. } => {
                            Some(body)
                        }
                        _ => None,
                    })
            };
            let Some(body) = body else {
                self.visibility_stats.1 += 1;
                continue;
            };
            let handle = asset_cache::action_effects::holds::ActorHandle {
                entity: request.source,
                generation: body.action_generation(),
            };
            let Ok(revision) = body.bind_weapon_visibility(handle) else {
                self.visibility_stats.1 += 1;
                continue;
            };
            body.apply_weapon_visibility(
                asset_cache::action_effects::scheduler::VisibilityRequest {
                    source_life: Some(handle),
                    ..request
                },
                Some(1),
                handle,
                revision,
            )?;
            self.visibility_stats.0 += 1;
        }
        Ok(())
    }
    /// (75 requests applied, not applied for lack of a weapon assembly).
    pub(super) fn visibility_stats(&self) -> (usize, usize) {
        self.visibility_stats
    }
    fn install_avatar(
        body: &mut crate::avatar::Playback,
        providers: &motion::ActorProviders,
        installs: &[motion::Install],
        id: u32,
        epoch: u64,
        time: f32,
    ) -> Result<(), String> {
        body.service_event_body(epoch, time)?;
        for install in installs.iter().filter(|i| i.source.entity == id) {
            match install.action {
                motion::InstallAction::Body(step) => {
                    body.install_event_body(&install.program, step)?
                }
                motion::InstallAction::Ordinary { blend_in } => {
                    let family =
                        providers.ordinary(body.ordinary_event_state(), body.character())?;
                    body.install_event_ordinary(&family, blend_in)?;
                }
                // Started by the host once the body is serviced.
                motion::InstallAction::Action => (),
            }
        }
        Ok(())
    }
    /// Advance 2E/2F contributions and apply due 79 family selects. Each
    /// contribution is destroyed once its remaining time is strictly negative
    /// (exactly 0 stays alive). Destroying a 2E contribution re-evaluates the
    /// actor's selected family and clears it unless it is a kept native family.
    fn service_actor_state(
        &mut self,
        npcs: &mut [crate::SceneNpc],
        spawned: &mut [crate::SceneNpc],
        time: f32,
    ) -> Result<(), String> {
        let mut reevaluate = Vec::new();
        self.counters.retain(|(start, actor, counter, remaining)| {
            let alive = time < *start || remaining - (time - start) >= 0.;
            if !alive && *counter == 0 {
                reevaluate.push(*actor);
            }
            alive
        });
        let mut actors: Vec<u32> = self.counters.iter().map(|c| c.1).collect();
        actors.dedup();
        for actor in actors {
            let live = self.counters(actor);
            self.counter_peak = [
                self.counter_peak[0].max(live[0]),
                self.counter_peak[1].max(live[1]),
            ];
        }
        let (due, pending): (Vec<_>, Vec<_>) = std::mem::take(&mut self.families)
            .into_iter()
            .partition(|(at, _, _, _)| *at <= time);
        self.families = pending;
        for (_, actor, family, slot) in due {
            let host = self
                .actors
                .get(&actor)
                .ok_or("Event family select source has no provider assembly")?;
            let Some(npc) = npcs
                .iter_mut()
                .chain(spawned.iter_mut())
                .find(|n| n.id == actor)
            else {
                self.families_unapplied += 1;
                continue;
            };
            let crate::npc_animation::Playback::Creature {
                rig, event_body, ..
            } = &mut npc.animation
            else {
                self.families_unapplied += 1;
                continue;
            };
            let moving = match slot {
                FamilySlot::Walk => Some(&mut event_body.walk),
                FamilySlot::Run => Some(&mut event_body.run),
                FamilySlot::Idle | FamilySlot::Battle => None,
            };
            // Walk and run variant 0 is the body's own default: the
            // selection is cleared.
            if let Some(selection) = moving.filter(|_| !family[0].is_ascii_digit()) {
                *selection = None;
                self.families_applied += 1;
                continue;
            }
            let short = [family[0], family[1], family[2]];
            match host
                .providers
                .ordinary_family_clip(short, rig.event_character())?
            {
                Some(clip) => {
                    let clip = Some((family, Arc::new(clip)));
                    match slot {
                        FamilySlot::Walk => event_body.walk = clip,
                        FamilySlot::Run => event_body.run = clip,
                        FamilySlot::Idle | FamilySlot::Battle => event_body.ordinary = clip,
                    }
                    self.families_applied += 1;
                }
                None => self.families_unapplied += 1,
            }
        }
        let (due, pending): (Vec<_>, Vec<_>) = std::mem::take(&mut self.locks)
            .into_iter()
            .partition(|(at, _, _)| *at <= time);
        self.locks = pending;
        for (_, actor, locked) in due {
            match npcs
                .iter_mut()
                .chain(spawned.iter_mut())
                .find(|n| n.id == actor)
                .map(|n| &mut n.animation)
            {
                Some(crate::npc_animation::Playback::Creature { event_body, .. }) => {
                    event_body.locked = locked;
                    self.lock_slot_stats.0 += 1;
                }
                // A PC body's own locomotion is not driven by its event
                // motion here; the lock is counted, not presented.
                _ => self.lock_slot_stats.1 += 1,
            }
        }
        for actor in reevaluate {
            if let Some(crate::npc_animation::Playback::Creature { event_body, .. }) = npcs
                .iter_mut()
                .chain(spawned.iter_mut())
                .find(|n| n.id == actor)
                .map(|n| &mut n.animation)
            {
                if event_body
                    .ordinary
                    .as_ref()
                    .is_some_and(|(f, _)| !KEPT_FAMILIES.iter().any(|k| f[..3] == k[..]))
                {
                    event_body.ordinary = None;
                }
            }
        }
        Ok(())
    }
    /// Live 2E (A) and 2F (B) contributions on `actor`.
    pub(super) fn counters(&self, actor: u32) -> [u32; 2] {
        let mut out = [0; 2];
        for (_, a, counter, _) in &self.counters {
            if *a == actor {
                out[usize::from(*counter).min(1)] += 1;
            }
        }
        out
    }
    /// (BA locks and A3 slot requests applied, not applied) and B0 stops
    /// seen.
    #[allow(dead_code)]
    pub(super) fn lock_slot_stats(&self) -> ((usize, usize), usize) {
        (self.lock_slot_stats, self.object_stops)
    }
    /// (79 selects applied, not applied for lack of the family's clip).
    pub(super) fn family_stats(&self) -> (usize, usize) {
        (self.families_applied, self.families_unapplied)
    }
    pub(super) fn counter_peak(&self) -> [u32; 2] {
        self.counter_peak
    }
    pub(super) fn live_counters(&self) -> usize {
        self.counters.len()
    }
    pub(super) fn actions(&self) -> &[ActionStart] {
        &self.actions
    }
    pub(super) fn report(&self) -> (usize, usize) {
        (self.started.len(), 0)
    }
    pub(super) fn ready_missing(&self) -> &[motion::MissingDiagnostic] {
        &self.ready_missing
    }
}
#[cfg(test)]
mod strict_scene_tests {
    #[test]
    fn strict_scene_list_parses_comments_and_refuses_malformed_or_duplicate_lines() {
        let scenes = super::parse_strict_scenes("# certified\n152/44\n\n241/367\n").unwrap();
        assert!(scenes.contains(&(152, 44)) && scenes.contains(&(241, 367)));
        assert_eq!(scenes.len(), 2);
        assert!(super::parse_strict_scenes("152-44\n").is_err());
        assert!(super::parse_strict_scenes("152/44\n152/44\n").is_err());
        assert!(super::parse_strict_scenes("152/x\n").is_err());
    }
    #[test]
    fn a_pending_or_absent_list_certifies_no_scene() {
        // The builder's stand-in while certification is pending: comments only.
        let pending = "# Scene certification has not finished for this build\n# ...\n";
        assert!(super::parse_strict_scenes(pending).unwrap().is_empty());
        let absent = std::env::temp_dir().join(format!(
            "strict-scenes-absent-{}/strict-scenes.txt",
            std::process::id()
        ));
        assert!(super::read_strict_scenes(&absent).unwrap().is_empty());
        // Unreadable for another reason (a folder) stays an error.
        let folder = absent.parent().unwrap();
        std::fs::create_dir_all(folder).unwrap();
        let unreadable = super::read_strict_scenes(folder);
        std::fs::remove_dir(folder).unwrap();
        assert!(unreadable.is_err());
    }
}
#[cfg(test)]
mod rig_key_tests {
    use super::RigKeys;
    use std::{cell::Cell, sync::Arc};
    #[test]
    fn rig_keys_compute_once_per_actor_and_shared_rig_and_never_keep_a_refusal() {
        let keys = RigKeys::<u8, u64>::default();
        let calls = Cell::new(0);
        let compute = |value: u64| {
            calls.set(calls.get() + 1);
            Ok(value)
        };
        let rig = Arc::new(1u8);
        assert_eq!(keys.get(7, &rig, || compute(70)), Ok(70));
        assert_eq!(keys.get(7, &rig.clone(), || compute(71)), Ok(70));
        assert_eq!(calls.get(), 1, "the same actor and rig reuse the key");
        // Equal contents in another allocation are another rig.
        let other = Arc::new(1u8);
        assert_eq!(keys.get(7, &other, || compute(72)), Ok(72));
        assert_eq!(keys.get(8, &other, || compute(80)), Ok(80));
        assert_eq!(calls.get(), 3);
        let refused = Arc::new(2u8);
        assert!(keys.get(9, &refused, || Err("refused".into())).is_err());
        assert_eq!(keys.get(9, &refused, || compute(90)), Ok(90));
        assert_eq!(calls.get(), 4, "a refusal is computed again");
    }
}
