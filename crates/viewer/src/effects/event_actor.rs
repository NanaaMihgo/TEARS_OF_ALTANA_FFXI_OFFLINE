//! Event-clock particles of actor-owned action schedulers started by an event
//! 2C (for example a Yagudo High Priest's `damg`). Gameplay `Owned` actions
//! run on host ticks and clear while an event plays, so event actors keep
//! their own runs here, sharing the particle simulation and upload path.
//!
//! The baked entry (`FFXI_EVENT_ACTOR_EFFECTS`, `ACTOR_CATEGORY`) must hold
//! the exact program set the event host evaluated. Scheduler sounds and
//! particle sound events play as positional voices through the caller's audio
//! stream; without one they are counted as not played. Reactions are not
//! played by this runtime.
use asset_cache::{
    action_effects::{scheduler as vm, Cache, ACTOR_CATEGORY},
    original_emote_effect::presentation,
    original_emote_particle as px,
};
use glam::{Mat4, Vec3};
use renderer::mesh::MeshRenderer;

/// The semantic points that place one endpoint of an action visual
/// (SPEC-event-action-visual), as gameplay resolves each pose's own table: a
/// PC body's race entry of the same file (the root table when that race is
/// not baked), a creature's own bound semantic points, or the explicit root
/// table (every point on the root bone) for a body with no skeleton points:
/// a creature without bound semantics or a PC body without an original
/// skeleton, which is then posed with no bone frames.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum BodyPoints {
    Race(u8),
    Own(std::sync::Arc<Vec<px::Point>>),
    Root,
}
/// The drawn composition of one event actor at the current event tick.
pub(crate) struct EventActorPose {
    pub entity: u32,
    pub world: Mat4,
    pub bones: Vec<Mat4>,
    pub size: f32,
}
struct Track {
    swapped: bool,
    commands: Vec<px::ActionCommand>,
    /// Linked 3F transfers of this track's work, applied at their tick.
    transfers: Vec<px::ActionTransfer>,
    simulation: px::Simulation,
    pool: crate::particle_pool::ParticlePool,
    /// Screen-overlay draws (create bits 2+3, SPEC-effects-4) of this track.
    overlays: crate::particle_pool::ParticlePool,
    draws: Vec<px::Draw>,
    /// The prepared native queue key of each draw (MMB draws only; 0 else).
    keys: Vec<f32>,
    /// Each draw's §2.2 bias depth offset clip remap (MMB draws only).
    depths: Vec<Option<[f32; 2]>>,
}
struct Run {
    instance: u64,
    /// The routine's name (its program set's entry), for op 0x85 stops.
    name: [u8; 4],
    sounds: Vec<vm::Sound>,
    next_sound: usize,
    entry: usize,
    source: u32,
    target: u32,
    start: f32,
    last_command: u16,
    /// The age this run was last advanced to; `None` before its first frame.
    advanced: Option<u32>,
    tracks: Vec<Track>,
    /// The source's and target's own semantic points when they differ from
    /// the entry's (an action visual's endpoints); `None` uses the entry's.
    points: [Option<Vec<px::Point>>; 2],
    /// Whether the source / target is placed by the root table, so it needs
    /// no bone frames.
    root: [bool; 2],
}
/// Event-started actor action particles.
pub(crate) struct EventActorEffects {
    cache: Cache,
    runs: Vec<Run>,
    launched: usize,
    voices: super::voices::Voices,
    next_instance: u64,
    /// Voice starts and stops awaiting the audio pass: (key, entry, wave,
    /// position, `None` for a non-spatial 60 sound) and (key, total).
    pending_starts: Vec<(super::voices::Key, usize, u32, Option<Vec3>)>,
    pending_stops: Vec<(super::voices::Key, f32)>,
    /// Op 0x85 stops awaiting their tick: (tick, routine, own actor, other
    /// actor, the stopping run's instance), and how many runs they cut.
    routine_stops: Vec<(f32, [u8; 4], u32, u32, u64)>,
    routines_stopped: usize,
    voices_played: usize,
    voices_unplayed: usize,
    /// Event-bank starts with no baked entry (reported unpresented).
    unbaked: usize,
    /// Event-bank starts whose program set presents nothing
    /// (`ProgramSet::presents_effects`): explicit no-ops, never baked.
    no_presentation: usize,
    /// Ordered MMB scenery callbacks of every run (SPEC-event-area-mmb-scenery).
    mmb: super::event_mmb::MmbPool,
    /// The frame's day fraction and host tick for the particles' day
    /// curves, and the local player's entity (the screen flash's actor
    /// scalar); see [`Self::set_frame`].
    day: (f32, u64),
    local: Option<u32>,
}
const MAX_RUNS: usize = 64;
/// The entry kinds an event actor effects cache may hold: monster models'
/// own programs and event-bank / area routines. The one rule for loading and
/// for `--check-event-inputs`.
pub(crate) fn admitted_category(category: u8) -> bool {
    category == ACTOR_CATEGORY || category == asset_cache::action_effects::EVENT_BANK_CATEGORY
}
/// Whether no generator of `particles` takes its frame from an actor point
/// (every anchor type is 0), so the actor's skeleton never places it.
pub(crate) fn skeleton_free(particles: &px::Particles) -> bool {
    particles.generators().iter().all(|g| g.anchor_type() == 0)
}
/// Generator launches of `evaluation` whose particles are screen-space 2D
/// overlays (create flag bits 2 and 3 with bit 0 and orientation mode 0,
/// SPEC-effects-4). They are drawn in camera space under the native 2D
/// projection ([`overlay_draws`]).
pub(crate) fn overlay_launches(particles: &px::Particles, evaluation: &vm::Evaluation) -> usize {
    evaluation
        .tracks
        .iter()
        .flat_map(|t| t.commands.iter())
        .filter_map(|c| match c.op {
            px::ActionOp::Launch { generator, .. } => {
                particles.generators().get(usize::from(generator))
            }
            _ => None,
        })
        .filter(|g| px::screen::projected(g.create().flags()))
        .count()
}
/// The screen-overlay draws of `draws` in native queue order: descending
/// 2D key (SPEC-effects-4 §4), ties in birth order. MMB visuals keep their
/// ordered scenery queue.
pub(crate) fn overlay_draws(particles: &px::Particles, draws: &[px::Draw]) -> Vec<px::Draw> {
    let key = |d: &px::Draw| {
        let flags = particles.generators()[d.generator].create().flags();
        px::screen::sort_key(flags, d.sort, d.overlay.map_or(0., |m| m.w_axis.z))
    };
    let mut out: Vec<_> = draws
        .iter()
        .filter(|d| d.overlay.is_some() && !particles.visuals()[d.visual].kind().is_mmb())
        .copied()
        .collect();
    out.sort_by(|a, b| key(b).total_cmp(&key(a)));
    out
}
/// The linked 3F transfers of scheduler track `track`, in tick order. The
/// event host admits a start only when every 3F that can meet active work is
/// linked and its work lives on the caller's own track
/// (`event_motion::action_start`).
fn track_transfers(evaluation: &vm::Evaluation, track: &vm::Track) -> Vec<px::ActionTransfer> {
    let mut out: Vec<_> = evaluation
        .transitions
        .iter()
        .filter(|t| t.swapped == track.swapped && t.track_target == track.target)
        .filter_map(|t| {
            let (from, to) = t.generators?;
            Some(px::ActionTransfer {
                at: t.at,
                after: t.after,
                from,
                to,
            })
        })
        .collect();
    out.sort_by_key(|t| t.at);
    out
}
/// How long (ticks) after its last command a run may still get its first
/// frame: a slow frame, not a scene that was hidden for a while (ENGINE).
const LATE: u32 = 60;
/// A run retires once its commands are done and no particle is alive, or at
/// the entry's window, whichever comes first. A hit's sparks and sounds are
/// all due at its first tick, and a frame seldom falls on that tick: until
/// the run has been advanced past its last command nothing of it was shown
/// or heard, so it stays (unless it comes more than [`LATE`] too late).
fn retired(run: &Run, entry: &asset_cache::action_effects::Entry, age: u32) -> bool {
    let last = u32::from(run.last_command);
    if run.advanced.is_none_or(|advanced| advanced < last) {
        return age > last.max(u32::from(entry.window)) + LATE;
    }
    age > u32::from(entry.window)
        || (age > last
            && run
                .tracks
                .iter()
                .all(|t| t.simulation.live_particles() == 0))
}
impl EventActorEffects {
    /// `None` without the variable; an unreadable or foreign cache is an error.
    pub(crate) fn load() -> Option<Result<Self, String>> {
        let path = std::env::var_os("FFXI_EVENT_ACTOR_EFFECTS")?;
        Some(Cache::read(std::path::Path::new(&path)).and_then(Self::new))
    }
    /// The runtime over an already read cache; a foreign entry kind refuses.
    fn new(cache: Cache) -> Result<Self, String> {
        if cache
            .entries
            .iter()
            .any(|e| !admitted_category(e.key.category))
        {
            return Err("Event actor effects cache holds non-actor entries".into());
        }
        Ok(Self {
            cache,
            runs: Vec::new(),
            launched: 0,
            voices: Default::default(),
            next_instance: 1,
            pending_starts: Vec::new(),
            pending_stops: Vec::new(),
            routine_stops: Vec::new(),
            routines_stopped: 0,
            voices_played: 0,
            voices_unplayed: 0,
            unbaked: 0,
            no_presentation: 0,
            mmb: Default::default(),
            day: (0., 0),
            local: None,
        })
    }
    /// The field battle runtime (re704) over its own cache of battle
    /// routines (`BATTLE_CATEGORY` only), on the host clock.
    pub(crate) fn battle(cache: Cache) -> Result<Self, String> {
        if cache
            .entries
            .iter()
            .any(|e| e.key.category != asset_cache::action_effects::BATTLE_CATEGORY)
        {
            return Err("Battle effects cache holds non-battle entries".into());
        }
        let mut runtime = Self::new(Cache::default())?;
        runtime.cache = cache;
        Ok(runtime)
    }
    /// The day fraction and host tick the next services read, and the
    /// entity of the local player among the posed actors.
    pub(crate) fn set_frame(&mut self, day_phase: f32, tick: u64, local: Option<u32>) {
        self.day = (day_phase, tick);
        self.local = local;
    }
    /// The screen flashes (update 0x60) of every track's latest update, in
    /// the native view of the serviced camera.
    pub(crate) fn screen_flashes(&self) -> Vec<px::weather::ScreenFlash> {
        self.runs
            .iter()
            .flat_map(|run| &run.tracks)
            .flat_map(|track| track.simulation.screen_flashes().iter().copied())
            .collect()
    }
    pub(crate) fn cache(&self) -> &Cache {
        &self.cache
    }
    /// Start one evaluated routine between two actors, each endpoint placed
    /// by its own body's points (`None` keeps the entry's), `root` marking an
    /// endpoint posed with no bone frames. Used by the field battle runtime.
    #[allow(clippy::too_many_arguments)] // One start's full identity.
    pub(crate) fn start_between(
        &mut self,
        key: asset_cache::action_effects::Key,
        set: &vm::ProgramSet,
        evaluation: &vm::Evaluation,
        [source, target]: [u32; 2],
        points: [Option<Vec<px::Point>>; 2],
        root: [bool; 2],
        tick: f32,
        seed: u64,
    ) -> Result<bool, String> {
        if !self.start(key, set, evaluation, source, target, tick, seed)? {
            return Ok(false);
        }
        if let Some(run) = self.runs.last_mut() {
            run.points = points;
            run.root = root;
            // re708: a battle routine places its hit on the special points
            // 0x31/0x32 (the chest-ring point facing the other actor).
            for track in &mut run.tracks {
                track.simulation.set_hit_points(true);
            }
        }
        Ok(true)
    }
    /// re723: end every live run `source` started from one of `keys` (a
    /// field caster's looping cast glow, at its release or interruption).
    /// Returns how many ended.
    pub(crate) fn stop_runs(
        &mut self,
        source: u32,
        keys: &[asset_cache::action_effects::Key],
    ) -> usize {
        let before = self.runs.len();
        let cache = &self.cache;
        self.runs
            .retain(|r| r.source != source || !keys.contains(&cache.entries[r.entry].key));
        before - self.runs.len()
    }
    /// Op 0x85: a routine stopping another running routine by name on the
    /// same actor pair ends that run's pending work at the stop's tick: its
    /// later commands, transfers and sounds never come due (what it already
    /// launched plays out, as the client's killed scheduler leaves its
    /// particles). Returns how many runs were cut.
    fn apply_routine_stops(&mut self, tick: f32) -> usize {
        let (due, pending): (Vec<_>, Vec<_>) = std::mem::take(&mut self.routine_stops)
            .into_iter()
            .partition(|s| s.0 <= tick);
        self.routine_stops = pending;
        let mut cut = 0;
        for (at, name, source, target, stopper) in due {
            for run in self.runs.iter_mut().filter(|r| {
                r.instance != stopper
                    && r.name == name
                    && r.source == source
                    && r.target == target
                    && r.start <= at
            }) {
                let age = (at - run.start).clamp(0., f32::from(u16::MAX)) as u16;
                for track in &mut run.tracks {
                    track.commands.retain(|c| c.at <= age);
                    track.transfers.retain(|x| x.at <= age);
                }
                run.sounds.retain(|s| s.at <= age);
                run.next_sound = run.next_sound.min(run.sounds.len());
                run.last_command = run.last_command.min(age);
                cut += 1;
            }
        }
        self.routines_stopped += cut;
        cut
    }
    /// Runs cut by op 0x85 stops so far.
    #[allow(dead_code)]
    pub(crate) fn routines_stopped(&self) -> usize {
        self.routines_stopped
    }
    /// Drop every run and voice (a scene change or a new session).
    pub(crate) fn clear(&mut self, audio: Option<&crate::music::Bgm>) {
        self.runs.clear();
        self.pending_starts.clear();
        self.pending_stops.clear();
        self.routine_stops.clear();
        let _ = self.voices.refresh(audio, Vec3::ZERO, &[]);
    }
    /// Generator launches scheduled by every run started so far.
    pub(crate) fn launched(&self) -> usize {
        self.launched
    }
    /// Voices started through an audio stream, and voices that came due with
    /// no stream (or no PCM) and so were not played.
    pub(crate) fn voices(&self) -> (usize, usize) {
        (self.voices_played, self.voices_unplayed)
    }
    pub(crate) fn active(&self) -> usize {
        self.runs.len()
    }
    /// Entities whose poses the live runs need.
    pub(crate) fn actors(&self) -> Vec<u32> {
        let mut out: Vec<u32> = self
            .runs
            .iter()
            .flat_map(|r| [r.source, r.target])
            .collect();
        out.sort_unstable();
        out.dedup();
        out
    }
    /// Start the particles of an event action the host already evaluated.
    #[allow(clippy::too_many_arguments)] // One event start's full identity.
    pub(crate) fn start(
        &mut self,
        key: asset_cache::action_effects::Key,
        set: &vm::ProgramSet,
        evaluation: &vm::Evaluation,
        source: u32,
        target: u32,
        tick: f32,
        seed: u64,
    ) -> Result<bool, String> {
        // A routine with no launch, wave, stop or 3F presents nothing on any
        // path: the bake gives it no entry, and it is counted as a no-op.
        if key.category == asset_cache::action_effects::EVENT_BANK_CATEGORY
            && !set.presents_effects()
        {
            self.no_presentation += 1;
            return Ok(false);
        }
        let Some(entry) = self
            .cache
            .entries
            .iter()
            .position(|e| e.key == key && e.program.as_ref() == Some(set))
        else {
            // An event-bank routine is presented only when its entry was
            // baked; otherwise it stays reported as unpresented. A monster
            // model's entry is required.
            if key.category == asset_cache::action_effects::EVENT_BANK_CATEGORY {
                self.unbaked += 1;
                return Ok(false);
            }
            return Err(format!(
                "Event actor effects entry for model{} absent or differs from the event program",
                key.action
            ));
        };
        let tracks: Vec<_> = evaluation
            .tracks
            .iter()
            .enumerate()
            .map(|(n, t)| Track {
                swapped: t.swapped,
                commands: t.commands.clone(),
                transfers: track_transfers(evaluation, t),
                simulation: px::Simulation::new(seed ^ ((n as u64) << 32)),
                pool: Default::default(),
                overlays: Default::default(),
                draws: Vec::new(),
                keys: Vec::new(),
                depths: Vec::new(),
            })
            .collect();
        // A run lasts until its last track command or sound is due: a
        // sound-only routine (a PC bank's ohh0) must not retire before it.
        let last_command = tracks
            .iter()
            .flat_map(|t| {
                t.commands
                    .iter()
                    .map(|c| c.at)
                    .chain(t.transfers.iter().map(|x| x.at))
            })
            .chain(evaluation.sounds.iter().map(|s| s.at))
            .max()
            .unwrap_or(0);
        self.launched += tracks
            .iter()
            .flat_map(|t| t.commands.iter())
            .filter(|c| matches!(c.op, px::ActionOp::Launch { .. }))
            .count();
        if self.runs.len() >= MAX_RUNS {
            self.runs.remove(0);
        }
        let instance = self.next_instance;
        self.next_instance += 1;
        for stop in &evaluation.stops {
            if self.routine_stops.len() < 1024 {
                self.routine_stops.push((
                    tick + f32::from(stop.at),
                    stop.name,
                    stop.source,
                    stop.target,
                    instance,
                ));
            }
        }
        self.runs.push(Run {
            instance,
            name: set
                .programs
                .get(usize::from(set.entry))
                .map_or(*b"\0\0\0\0", |p| p.name),
            sounds: evaluation.sounds.clone(),
            next_sound: 0,
            entry,
            source,
            target,
            start: tick,
            last_command,
            advanced: None,
            tracks,
            points: [None, None],
            root: [false; 2],
        });
        Ok(true)
    }
    /// Start an op 0x73 / 0xAD action visual (SPEC-event-action-visual) the
    /// caller evaluated from [`Self::event_bank_program`] of `key` (the
    /// action-visual file and the performer's race). Each endpoint is placed
    /// by its own body's points ([`BodyPoints`]), as gameplay places a cast
    /// on each pose's own semantic table; the performer's race entry keeps
    /// the entry's points.
    #[allow(clippy::too_many_arguments)] // One event start's full identity.
    pub(crate) fn start_action_visual(
        &mut self,
        key: asset_cache::action_effects::Key,
        set: &vm::ProgramSet,
        evaluation: &vm::Evaluation,
        [source, target]: [u32; 2],
        bodies: [BodyPoints; 2],
        tick: f32,
        seed: u64,
    ) -> Result<bool, String> {
        let root = [0, 1].map(|n| bodies[n] == BodyPoints::Root);
        let points = bodies.map(|body| match body {
            BodyPoints::Race(race) if race == key.race => None,
            BodyPoints::Race(race) => Some(
                self.cache
                    .entry(asset_cache::action_effects::Key { race, ..key })
                    .map_or_else(px::Point::root_table, |e| e.points.clone()),
            ),
            BodyPoints::Own(points) => Some(points.to_vec()),
            BodyPoints::Root => Some(px::Point::root_table()),
        });
        if !self.start(key, set, evaluation, source, target, tick, seed)? {
            return Ok(false);
        }
        if let Some(run) = self.runs.last_mut() {
            run.points = points;
            run.root = root;
        }
        Ok(true)
    }
    /// The baked program and particles of an event-bank entry, for a start
    /// the event host resolves no program for: an op 0x7D player bank
    /// (SPEC-event-player-bank-7d), whose owned file no runtime cache holds.
    /// The caller evaluates it and starts it with [`Self::start`], so the
    /// presented program is exactly the baked one.
    pub(crate) fn event_bank_program(
        &self,
        key: asset_cache::action_effects::Key,
    ) -> Option<asset_cache::original_emote::event_motion::ActionProgram> {
        if key.category != asset_cache::action_effects::EVENT_BANK_CATEGORY {
            return None;
        }
        let entry = self.cache.entry(key)?;
        Some(asset_cache::original_emote::event_motion::ActionProgram {
            set: entry.program.clone()?,
            particles: entry.particles.clone(),
        })
    }
    /// Whether a live run of `entity` has a generator placed by an actor
    /// point, so that actor needs its skeleton's bone frames. An endpoint
    /// placed by the root table needs none.
    pub(crate) fn needs_skeleton(&self, entity: u32) -> bool {
        self.runs.iter().any(|r| {
            ((r.source == entity && !r.root[0]) || (r.target == entity && !r.root[1]))
                && !skeleton_free(&self.cache.entries[r.entry].particles)
        })
    }
    /// Event-bank starts that had no baked entry.
    pub(crate) fn unbaked(&self) -> usize {
        self.unbaked
    }
    /// Event-bank starts proven from their program to present nothing.
    pub(crate) fn no_presentation(&self) -> usize {
        self.no_presentation
    }
    /// Advance every live run to the event `tick` against the actors' drawn
    /// poses and rebuild draws. Runs whose actors are absent this frame wait.
    /// `view` is the frame's engine view-projection and eye: update 2E fades
    /// by each parent's cached distance from it. Without one, 2E parents stay
    /// invisible (their cached view point keeps its constructor zero).
    pub(crate) fn service(
        &mut self,
        tick: f32,
        poses: &[EventActorPose],
        view: Option<(Mat4, Vec3)>,
    ) -> Result<(), String> {
        let to_source = presentation().inverse();
        let view_projection = view.map(|(view_projection, _)| view_projection);
        let camera = match view {
            Some((view_projection, eye)) => {
                let mut camera = crate::weather::source_camera(view_projection, eye)?;
                // The weather camera reads source world (engine = Y flip of
                // it); these runs simulate in the action source space.
                camera.view =
                    camera.view * Mat4::from_scale(Vec3::new(1., -1., 1.)) * presentation();
                Some(camera)
            }
            None => None,
        };
        // The frame's camera and day for every track (ops_j).
        let path_view = camera.map(|camera| px::ops_j::PathView {
            camera,
            day_phase: self.day.0,
            calendar: px::ops_j::calendar(self.day.1, self.day.0),
        });
        self.apply_routine_stops(tick);
        let local = self.local;
        let cache = &self.cache;
        let voices = &self.voices;
        let pending_starts = &mut self.pending_starts;
        let pending_stops = &mut self.pending_stops;
        let mut failure = None;
        self.runs.retain_mut(|run| {
            let entry = &cache.entries[run.entry];
            let age = (tick - run.start).max(0.) as u32;
            if retired(run, entry, age) && !voices.has_instance(run.instance) {
                return false;
            }
            let (Some(source), Some(target)) = (
                poses.iter().find(|p| p.entity == run.source),
                poses.iter().find(|p| p.entity == run.target),
            ) else {
                return true;
            };
            while let Some(sound) = run
                .sounds
                .get(run.next_sound)
                .filter(|s| u32::from(s.at) <= age)
            {
                let (s, t) = if sound.swapped {
                    (target, source)
                } else {
                    (source, target)
                };
                // The nearest-retained-target selector has only this event's
                // one target; 0B anchors at the target, 0A/others the source.
                // A 60 sound has no spatial source.
                let anchor = match sound.anchor {
                    vm::SoundAnchor::SchedulerSource => Some(s),
                    vm::SoundAnchor::SchedulerTarget | vm::SoundAnchor::NearestRetainedTarget => {
                        Some(t)
                    }
                    vm::SoundAnchor::NonSpatial => None,
                };
                if pending_starts.len() < 4096 {
                    pending_starts.push((
                        (run.instance, usize::MAX, run.next_sound as u32),
                        run.entry,
                        sound.wave,
                        anchor.map(|a| a.world.w_axis.truncate()),
                    ));
                }
                run.next_sound += 1;
            }
            if retired(run, entry, age) {
                return true;
            }
            run.advanced = Some(age);
            for (index, track) in run.tracks.iter_mut().enumerate() {
                let (s, t) = if track.swapped {
                    (target, source)
                } else {
                    (source, target)
                };
                let pose = |p: &EventActorPose| px::Pose {
                    world: to_source * p.world * presentation(),
                    bones: &[],
                    size: p.size,
                    light: None,
                    ground: None,
                };
                let mut source_pose = pose(s);
                source_pose.bones = &s.bones;
                let mut target_pose = pose(t);
                target_pose.bones = &t.bones;
                let [from, to] = [0, 1].map(|n| run.points[n].as_deref().unwrap_or(&entry.points));
                let (source_points, target_points) = if track.swapped {
                    (to, from)
                } else {
                    (from, to)
                };
                track.simulation.set_actor_scope(Some(px::ActorScope {
                    source: Some(s.entity),
                    target: Some(t.entity),
                    local,
                }));
                if let Err(error) = track.simulation.set_path_view(path_view) {
                    failure.get_or_insert(error);
                    return false;
                }
                if let Err(error) = track.simulation.advance_event_actions_between_points(
                    &entry.particles,
                    &track.commands,
                    &track.transfers,
                    age + 1,
                    &source_pose,
                    &target_pose,
                    source_points,
                    target_points,
                    camera,
                ) {
                    failure.get_or_insert(error);
                    return false;
                }
                for event in track.simulation.drain_sound_events() {
                    match event {
                        px::SoundEvent::Start {
                            particle,
                            wave,
                            position,
                            ..
                        } => {
                            if pending_starts.len() < 4096 {
                                pending_starts.push((
                                    (run.instance, index, particle),
                                    run.entry,
                                    wave,
                                    Some(presentation().transform_point3(Vec3::from(position))),
                                ));
                            } else {
                                track.simulation.finish_sound_particle(particle);
                            }
                        }
                        px::SoundEvent::Stop {
                            particle, total, ..
                        } => pending_stops.push(((run.instance, index, particle), total)),
                    }
                }
                track.simulation.drain_haptic_requests();
                track.draws = track.simulation.event_draws(&entry.particles);
                // MMB scenery keys and bias depth offsets from the
                // source-space origin through the native VIEW
                // (SPEC-event-area-mmb-scenery §2.1, §2.2).
                track.keys.clear();
                track.depths.clear();
                for draw in &track.draws {
                    let (key, depth) = if entry.particles.visuals()[draw.visual].kind().is_mmb() {
                        let flags = entry.particles.generators()[draw.generator]
                            .create()
                            .flags();
                        let native_view = camera.map(|c| c.view);
                        match super::event_mmb::prepared_key(flags, draw, native_view).and_then(
                            |key| {
                                super::event_mmb::depth_remap(
                                    flags,
                                    draw,
                                    native_view,
                                    view_projection,
                                )
                                .map(|depth| (key, depth))
                            },
                        ) {
                            Ok(prepared) => prepared,
                            Err(error) => {
                                failure.get_or_insert(error);
                                return false;
                            }
                        }
                    } else {
                        (0., None)
                    };
                    track.keys.push(key);
                    track.depths.push(depth);
                }
                for draw in &mut track.draws {
                    draw.matrix = presentation() * draw.matrix;
                }
            }
            true
        });
        failure.map_or(Ok(()), Err)
    }
    /// The point lights of the runs' light particles, in engine world space
    /// (the draws' presentation transform), for dynamic lighting.
    pub(crate) fn point_lights(&self, out: &mut viewer::particle_lights::ParticleLights) {
        for run in &self.runs {
            let Some(entry) = self.cache.entries.get(run.entry) else {
                continue;
            };
            let generators = entry.particles.generators();
            for track in &run.tracks {
                let lights = track.simulation.lights();
                out.add(
                    lights
                        .iter()
                        .filter_map(|l| Some((generators.get(l.generator)?.name(), l))),
                    presentation(),
                    renderer::lighting::LightKind::Effect,
                );
            }
        }
    }
    /// Start and stop this frame's voices through `audio` at listener `eye`,
    /// then refresh ownership. Without audio every due voice is not played
    /// and its particle owner is released immediately.
    pub(crate) fn service_audio(&mut self, eye: Vec3, audio: Option<&crate::music::Bgm>) {
        let owners: Vec<(u64, usize)> = self
            .runs
            .iter()
            .flat_map(|r| {
                std::iter::once((r.instance, usize::MAX))
                    .chain((0..r.tracks.len()).map(move |t| (r.instance, t)))
            })
            .collect();
        for key in self.voices.refresh(audio, eye, &owners) {
            self.finish_particle(key);
        }
        for (key, entry, wave, position) in std::mem::take(&mut self.pending_starts) {
            let pcm = self.cache.entries[entry]
                .sounds
                .iter()
                .find(|s| s.wave == wave)
                .map(|s| s.pcm.as_ref());
            let started = match position {
                Some(position) => self.voices.start(key, pcm, position, eye, audio),
                None => self.voices.start_nonspatial(key, pcm, audio),
            };
            if started {
                self.voices_played += 1;
            } else {
                log::debug!(
                    "event actor voice wave{wave} not played (pcm {}, audio {})",
                    pcm.is_some(),
                    audio.is_some()
                );
                self.voices_unplayed += 1;
                self.finish_particle(key);
            }
        }
        for (key, total) in std::mem::take(&mut self.pending_stops) {
            self.voices.stop(key, total);
        }
        let finished = self.voices.refresh(audio, eye, &owners);
        self.voices.defer_finished(finished);
    }
    fn finish_particle(&mut self, key: super::voices::Key) {
        if key.1 == usize::MAX {
            return;
        }
        if let Some(track) = self
            .runs
            .iter_mut()
            .find(|r| r.instance == key.0)
            .and_then(|r| r.tracks.get_mut(key.1))
        {
            track.simulation.finish_sound_particle(key.2);
        }
    }
    /// Live particle count across every run (diagnostic and capture notes).
    pub(crate) fn live_particles(&self) -> usize {
        self.runs
            .iter()
            .flat_map(|r| r.tracks.iter())
            .map(|t| t.simulation.live_particles())
            .sum()
    }
    /// Upload the current draws and return their renderers. MMB scenery
    /// draws of every run share one ordered queue lit by `light`; every other
    /// draw keeps its track's ordinary particle pool.
    pub(crate) fn renderers(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        eye: Vec3,
        light: &px::event_mmb::Light,
    ) -> Result<Vec<&mut MeshRenderer>, String> {
        let Self {
            cache, runs, mmb, ..
        } = self;
        let mut out = Vec::new();
        let mut items = Vec::new();
        for run in runs.iter_mut() {
            let entry = &cache.entries[run.entry];
            let visuals = entry.particles.visuals();
            for track in &mut run.tracks {
                let mut ordinary = Vec::with_capacity(track.draws.len());
                for ((draw, key), depth) in track.draws.iter().zip(&track.keys).zip(&track.depths) {
                    if visuals[draw.visual].kind().is_mmb() {
                        items.push(super::event_mmb::Item {
                            owner: run.entry,
                            visual_index: draw.visual,
                            visual: &visuals[draw.visual],
                            draw: *draw,
                            key: *key,
                            lit: px::event_mmb::lit(&entry.particles.generators()[draw.generator]),
                            depth: *depth,
                        });
                    } else if draw.overlay.is_none() {
                        ordinary.push(*draw);
                    }
                }
                let overlays = overlay_draws(&entry.particles, &track.draws);
                out.extend(
                    track
                        .pool
                        .update(device, queue, format, visuals, &ordinary, eye)?,
                );
                out.extend(
                    track
                        .overlays
                        .update_screen(device, queue, format, visuals, &overlays)?,
                );
            }
        }
        out.extend(mmb.update(device, queue, format, &items, eye, light)?);
        Ok(out)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use asset_cache::action_effects::{
        scheduler::{Instruction, Program, ProgramSet},
        Key, EVENT_BANK_CATEGORY,
    };
    fn set(opcode: u8, link: Option<u32>) -> ProgramSet {
        ProgramSet {
            entry: 0,
            programs: vec![Program {
                name: *b"wof2",
                resource: 0,
                commands: vec![Instruction {
                    opcode,
                    delay: 0,
                    duration: 1,
                    args: vec![u32::from_le_bytes(*b"test")],
                    link,
                    issue: None,
                }],
            }],
            installed_content: 1,
        }
    }
    fn key(category: u8) -> Key {
        Key {
            category,
            action: 32753,
            race: 6,
        }
    }
    fn start(effects: &mut EventActorEffects, key: Key, set: &ProgramSet) -> Result<bool, String> {
        effects.start(key, set, &Default::default(), 1, 1, 0., 7)
    }
    #[test]
    fn an_event_bank_routine_presenting_nothing_is_a_counted_no_op() {
        let mut effects = EventActorEffects::new(Cache::default()).unwrap();
        // No launch, wave, stop or 3F (an unlinked op 02): no entry needed.
        assert_eq!(
            start(&mut effects, key(EVENT_BANK_CATEGORY), &set(2, None)),
            Ok(false)
        );
        assert_eq!((effects.no_presentation(), effects.unbaked()), (1, 0));
        // A linked launch with no baked entry stays counted as unbaked.
        assert_eq!(
            start(&mut effects, key(EVENT_BANK_CATEGORY), &set(2, Some(0))),
            Ok(false)
        );
        assert_eq!((effects.no_presentation(), effects.unbaked()), (1, 1));
        assert_eq!(effects.active(), 0);
    }
    #[test]
    fn a_monster_model_entry_is_still_required_when_it_presents_nothing() {
        let mut effects = EventActorEffects::new(Cache::default()).unwrap();
        assert!(start(&mut effects, key(ACTOR_CATEGORY), &set(2, None)).is_err());
        assert_eq!((effects.no_presentation(), effects.unbaked()), (0, 0));
    }
    /// An op 0x7D player bank start (SPEC-event-player-bank-7d): the host
    /// has no program for it, so it takes the baked event-bank entry of
    /// (file, race), whose program then matches exactly; its 60 sound plays
    /// with no spatial source, and a skeleton-free entry needs no bones.
    #[test]
    fn a_player_bank_presents_its_baked_entry_and_a_non_spatial_60_sound() {
        let key = Key {
            category: EVENT_BANK_CATEGORY,
            action: 5114,
            race: 1,
        };
        let entry = asset_cache::action_effects::Entry {
            fire_provenance: None,
            trails: Vec::new(),
            actor_resources: None,
            cast: None,
            sounds: Vec::new(),
            key,
            animation: 5114,
            slot: 5114,
            source: 1,
            window: 3600,
            tracks: Vec::new(),
            program: Some(set(0x60, Some(5042))),
            particles: Default::default(),
            points: Vec::new(),
        };
        let mut effects = EventActorEffects::new(Cache {
            entries: vec![entry],
        })
        .unwrap();
        let program = effects.event_bank_program(key).unwrap();
        assert_eq!(program.set, set(0x60, Some(5042)));
        assert!(skeleton_free(&program.particles));
        for other in [
            Key { race: 2, ..key },
            Key {
                action: 5115,
                ..key
            },
            Key {
                category: ACTOR_CATEGORY,
                ..key
            },
        ] {
            assert!(effects.event_bank_program(other).is_none());
        }
        let player = formats::event::PLAYER_ACTOR;
        let evaluation = vm::Evaluation {
            sounds: vec![vm::Sound {
                at: 0,
                wave: 5042,
                swapped: false,
                target: 0,
                anchor: vm::SoundAnchor::NonSpatial,
            }],
            ..Default::default()
        };
        assert_eq!(
            effects.start(key, &program.set, &evaluation, player, player, 10., 7),
            Ok(true)
        );
        assert!(!effects.needs_skeleton(player));
        assert_eq!(overlay_launches(&program.particles, &evaluation), 0);
        let pose = EventActorPose {
            entity: player,
            world: Mat4::from_translation(Vec3::new(1., 0., -100.)),
            bones: Vec::new(),
            size: 1.,
        };
        effects.service(10., &[pose], None).unwrap();
        assert_eq!(effects.pending_starts.len(), 1);
        assert_eq!(effects.pending_starts[0].3, None, "no spatial source");
        // No audio stream here: due but not played.
        effects.service_audio(Vec3::ZERO, None);
        assert_eq!(effects.voices(), (0, 1));
    }
    /// A hit whose sound is due at its first tick still plays it when the
    /// first frame comes some ticks later (any frame rate below the host's),
    /// once; a run first seen long after that is dropped unheard.
    #[test]
    fn a_hit_first_drawn_late_still_plays_its_sounds() {
        let key = key(EVENT_BANK_CATEGORY);
        let set = set(0x60, Some(7));
        let entry = asset_cache::action_effects::Entry {
            fire_provenance: None,
            trails: Vec::new(),
            actor_resources: None,
            cast: None,
            sounds: Vec::new(),
            key,
            animation: 1,
            slot: 1,
            source: 1,
            window: 3600,
            tracks: Vec::new(),
            program: Some(set.clone()),
            particles: Default::default(),
            points: Vec::new(),
        };
        let evaluation = vm::Evaluation {
            sounds: vec![vm::Sound {
                at: 0,
                wave: 7,
                swapped: false,
                target: 0,
                anchor: vm::SoundAnchor::SchedulerTarget,
            }],
            ..Default::default()
        };
        let pose = EventActorPose {
            entity: 1,
            world: Mat4::IDENTITY,
            bones: Vec::new(),
            size: 1.,
        };
        // Ticks between the hit and its first frame, and the sounds heard.
        let window = 3600 + LATE;
        for (late, heard) in [(0, 1), (1, 1), (2, 1), (5, 1), (window + 1, 0)] {
            let mut effects = EventActorEffects::new(Cache {
                entries: vec![entry.clone()],
            })
            .unwrap();
            assert_eq!(
                effects.start(key, &set, &evaluation, 1, 1, 100., 7),
                Ok(true)
            );
            for frame in 0..4 {
                let tick = 100 + late + frame * 2;
                effects
                    .service(tick as f32, std::slice::from_ref(&pose), None)
                    .unwrap();
            }
            assert_eq!(effects.pending_starts.len(), heard, "{late} ticks late");
            // No audio stream: the sound ends at once and the run with it.
            effects.service_audio(Vec3::ZERO, None);
            effects
                .service((200 + late) as f32, std::slice::from_ref(&pose), None)
                .unwrap();
            assert_eq!(effects.active(), 0);
        }
    }
    /// An owned player bank (file 5117, Hume): `main` evaluated as the event
    /// host does, its particles simulated on the event clock.
    fn owned_player_bank(file: u16) -> Option<(EventActorEffects, vm::Evaluation, Key)> {
        let root = owned_tests::reference()?;
        let (entry, _) = asset_cache::action_effects::bake_event_bank(
            std::path::Path::new(&root),
            file,
            formats::pc_tables::LookRace::HumeMale,
            7072,
            *b"main",
        )
        .unwrap();
        let actor = |entity: u32| vm::Actor {
            entity,
            invocation: Some(vm::Invocation {
                resources: vec![0, 1],
                ranged_class: None,
                selection_suppressed: None,
            }),
            ..Default::default()
        };
        let player = formats::event::PLAYER_ACTOR;
        let context = vm::Context {
            source: actor(player),
            targets: vec![vm::Target {
                actor: actor(player),
                variables: Default::default(),
            }],
            retained: false,
            enabled_content: 1,
            seed: 7,
            ..Default::default()
        };
        let evaluation = entry
            .program
            .as_ref()
            .unwrap()
            .evaluate_operations(&context, 3600);
        let key = entry.key;
        let effects = EventActorEffects::new(Cache {
            entries: vec![entry],
        })
        .unwrap();
        Some((effects, evaluation, key))
    }
    /// SPEC-effects-4 on owned data: bank 5117's rank emblem tiles are 2D
    /// items placed by their raw positions, the death burst's init 0x45
    /// adding the dying particle's position; drawn under the native 2D
    /// projection they light the band just above the screen centre at any
    /// frame camera, and every launch counts as a screen overlay.
    #[test]
    fn owned_player_bank_emblems_draw_as_screen_overlays_above_the_centre() {
        let Some((mut effects, evaluation, key)) = owned_player_bank(5117) else {
            return;
        };
        let player = formats::event::PLAYER_ACTOR;
        let set = effects.cache.entries[0].program.clone().unwrap();
        let particles = effects.cache.entries[0].particles.clone();
        assert_eq!(overlay_launches(&particles, &evaluation), 10);
        effects
            .start(key, &set, &evaluation, player, player, 0., 7)
            .unwrap();
        let eye = Vec3::new(0., 1.5, 5.);
        let view = renderer::perspective(0.9, 16. / 9., 0.1, 2500.)
            * Mat4::look_at_rh(eye, Vec3::ZERO, Vec3::Y);
        let pose = EventActorPose {
            entity: player,
            world: Mat4::from_translation(Vec3::new(4., 0., -7.)),
            bones: Vec::new(),
            size: 1.,
        };
        // Age 100: all five tiles at full alpha.
        for tick in 0..=100 {
            effects
                .service(tick as f32, std::slice::from_ref(&pose), Some((view, eye)))
                .unwrap();
        }
        let draws: Vec<px::Draw> = effects.runs[0]
            .tracks
            .iter()
            .flat_map(|t| t.draws.iter().copied())
            .collect();
        assert!(!draws.is_empty() && draws.iter().all(|d| d.overlay.is_some()));
        let mut tiles: Vec<([u8; 4], Vec3)> = draws
            .iter()
            .map(|d| (particles.visuals()[d.visual].name(), d.overlay.unwrap()))
            .filter(|(name, _)| name.starts_with(b"rk"))
            .map(|(name, raw)| (name, raw.w_axis.truncate()))
            .collect();
        tiles.sort_by(|a, b| a.1.x.total_cmp(&b.1.x));
        let names: Vec<_> = tiles.iter().map(|t| t.0).collect();
        assert_eq!(names, [*b"rk11", *b"rk12", *b"rk13", *b"rk14", *b"rk19"]);
        for ((_, at), x) in tiles.iter().zip([-0.003, -0.0015, 0., 0.0015, 0.0033]) {
            assert!(
                (*at - Vec3::new(x, -0.002, 0.021)).abs().max_element() < 1e-6,
                "{at}"
            );
        }
        // Queue order: descending 2D key B − z, so the nearest first.
        let ordered = overlay_draws(&particles, &draws);
        assert_eq!(ordered.len(), draws.len());
        assert!(ordered
            .windows(2)
            .all(|w| w[0].overlay.unwrap().w_axis.z <= w[1].overlay.unwrap().w_axis.z));
        // GPU capture: the overlay pool alone over an empty scene.
        let Some(gpu) = renderer::Headless::new() else {
            return;
        };
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let mut root = MeshRenderer::new(&gpu.device, format);
        let mut pool = crate::particle_pool::ParticlePool::default();
        let size = (320u32, 180u32);
        let mut capture = |vp: Mat4, eye: Vec3| {
            let mut actors = pool
                .update_screen(
                    &gpu.device,
                    &gpu.queue,
                    format,
                    particles.visuals(),
                    &ordered,
                )
                .unwrap();
            root.render_offscreen_with_actors(
                &gpu.device,
                &gpu.queue,
                (vp, eye),
                size,
                &mut actors,
                None,
            )
        };
        let frame = capture(view, eye);
        let background = frame.pixel(0, 0);
        let lit = |x: u32, y: u32| {
            let p = frame.pixel(x, y);
            p.iter()
                .zip(background)
                .take(3)
                .any(|(a, b)| a.abs_diff(b) > 24)
        };
        let (mut inside, mut outside) = (0, 0);
        let (w, h) = (size.0 as f32, size.1 as f32);
        // Rows of the tiles: centre 0.174 half-heights up, half-size 0.0868.
        let half = 0.021 * 192. / 350.;
        let (top, bottom) = (
            (1. - (0.002 + 0.0011) / half) * h / 2. - 2.,
            (1. - (0.002 - 0.0011) / half) * h / 2. + 2.,
        );
        let (left, right) = (
            (1. - (0.003 + 0.001) / half / (w / h)) * w / 2. - 2.,
            (1. + (0.0033 + 0.0011) / half / (w / h)) * w / 2. + 2.,
        );
        for y in 0..size.1 {
            for x in 0..size.0 {
                if lit(x, y) {
                    let (fx, fy) = (x as f32, y as f32);
                    if fy >= top && fy <= bottom && fx >= left && fx <= right {
                        inside += 1;
                    } else {
                        outside += 1;
                    }
                }
            }
        }
        assert!(inside > 400, "emblem drawn ({inside} px)");
        assert_eq!(outside, 0, "nothing outside the emblem band");
        // Another frame camera draws the same pixels.
        let other_eye = Vec3::new(-3., 4., 2.);
        let other = renderer::perspective(0.5, 16. / 9., 0.1, 2500.)
            * Mat4::look_at_rh(other_eye, Vec3::new(1., 0., -3.), Vec3::Y);
        assert_eq!(capture(other, other_eye).pixels, frame.pixels);
    }
    /// An op 0x73 magic action visual (SPEC-event-action-visual) presents
    /// the baked event-bank entry of (file, the performer's race) with an
    /// exact program match. The performer keeps the entry's points; another
    /// target is placed by its own body's points: its race's entry of the
    /// same file, its own creature points, or the root table.
    #[test]
    fn an_action_visual_places_each_endpoint_by_its_own_body_points() {
        // Distinct point tables by length.
        let table = |n: usize| px::Point::position_only_table()[..n].to_vec();
        let entry = |race: u8, n: usize| asset_cache::action_effects::Entry {
            fire_provenance: None,
            trails: Vec::new(),
            actor_resources: None,
            cast: None,
            sounds: Vec::new(),
            key: Key {
                category: EVENT_BANK_CATEGORY,
                action: 2803,
                race,
            },
            animation: 2803,
            slot: 2803,
            source: 1,
            window: 3600,
            tracks: Vec::new(),
            program: Some(set(2, Some(0))),
            particles: Default::default(),
            points: table(n),
        };
        let mut effects = EventActorEffects::new(Cache {
            entries: vec![entry(1, 1), entry(5, 5)],
        })
        .unwrap();
        let key = Key {
            category: EVENT_BANK_CATEGORY,
            action: 2803,
            race: 5,
        };
        let program = effects.event_bank_program(key).unwrap();
        assert_eq!(program.set, set(2, Some(0)));
        let own = std::sync::Arc::new(table(9));
        let root = Some(px::Point::root_table());
        for (target, body, expected) in [
            (2, BodyPoints::Race(5), None),
            (3, BodyPoints::Race(1), Some(table(1))),
            (4, BodyPoints::Race(3), root.clone()),
            (5, BodyPoints::Own(own.clone()), Some(table(9))),
            (6, BodyPoints::Root, root.clone()),
        ] {
            let is_root = body == BodyPoints::Root;
            assert_eq!(
                effects.start_action_visual(
                    key,
                    &program.set,
                    &Default::default(),
                    [1, target],
                    [BodyPoints::Race(5), body],
                    0.,
                    7,
                ),
                Ok(true)
            );
            let run = effects.runs.last().unwrap();
            assert_eq!(run.entry, 1, "the performer's race entry");
            assert_eq!(run.points, [None, expected], "target {target}");
            assert_eq!(run.root, [false, is_root]);
        }
        // A performer with no original skeleton is placed by the root table.
        assert_eq!(
            effects.start_action_visual(
                key,
                &program.set,
                &Default::default(),
                [7, 8],
                [BodyPoints::Root, BodyPoints::Race(5)],
                0.,
                7,
            ),
            Ok(true)
        );
        let run = effects.runs.last().unwrap();
        assert_eq!(
            (run.points.clone(), run.root),
            ([root, None], [true, false])
        );
        // A program that differs from the baked one is not presented.
        assert_eq!(
            effects.start_action_visual(
                key,
                &set(2, Some(1)),
                &Default::default(),
                [1, 2],
                [BodyPoints::Race(5), BodyPoints::Root],
                0.,
                7,
            ),
            Ok(false)
        );
        assert_eq!(effects.unbaked(), 1);
    }
}
