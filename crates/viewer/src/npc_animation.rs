//! Presentation only: separate creature motions from Hume-specific gestures.
mod fire_controller;
use crate::{avatar, play::PlayState};
use asset_cache::{
    character::CharacterError,
    creature::{Creature, Motion},
};
use engine::mesh::MeshData;
fn area_defeat_elapsed(id: u32, remaining: u32) -> u16 {
    world_core::area_combat::respawn_ticks(id)
        .saturating_sub(remaining)
        .min(u32::from(u16::MAX)) as u16
}
/// re708: how long a field monster defeated in area combat lies as a corpse
/// (its owned death clip `ded0`, then its corpse loop `cor0` where the
/// creature cache carries it) before it despawns (ENGINE-AUTHORED: the
/// client's `dead` reaches its corpse loop by tick 100; the server's
/// despawn time is not in the client data).
const FIELD_DEATH_TICKS: u16 = 300;
/// The despawn fade (the system routine `kesu`, which a server starts by
/// name when an actor despawns): the corpse fades to clear over its 90
/// ticks from [`FIELD_DEATH_TICKS`], then leaves the scene.
const VANISH: asset_cache::body_vanish::Vanish = asset_cache::body_vanish::Vanish::STANDARD;
/// re708: the ticks since a field monster fell in area combat, while its
/// death, corpse and despawn fade are presented.
fn field_death_age(state: &PlayState, id: u32) -> Option<u16> {
    field_defeat_age(state, id).filter(|elapsed| *elapsed < FIELD_DEATH_TICKS + VANISH.ticks())
}
/// The ticks since a monster fell in area combat, for as long as it waits
/// to respawn. One that gave up a fight and walks home has not fallen,
/// though it counts down its recovery.
fn field_defeat_age(state: &PlayState, id: u32) -> Option<u16> {
    state
        .area_combat
        .remaining(id)
        .filter(|n| *n > 0 && !state.area_motion.returning(id))
        .map(|n| area_defeat_elapsed(id, n))
}
/// The opacity of a field monster's corpse `age` ticks after its fall: whole
/// until it despawns, then the `kesu` fade.
fn corpse_alpha(age: u16) -> f32 {
    VANISH.alpha(f32::from(age.saturating_sub(FIELD_DEATH_TICKS)))
}
/// The clip and frame of a creature `elapsed` ticks after its fall: the
/// death clip at its own rate, then (a creature cache with the corpse loop)
/// the corpse loop from the tick the death clip ends, as the client's
/// `dead` plays `ded?` then loops `cor?`. Without the loop the death clip
/// holds its last frame.
pub(crate) fn downed_pose(rig: &Creature, elapsed: u16) -> Result<(Motion, f32), CharacterError> {
    let rate = rig.frames_per_tick(Motion::Downed)?;
    let frame = f32::from(elapsed) * rate;
    let period = rig.period(Motion::Downed)?;
    if !rig.has_corpse() || frame < period {
        return Ok((Motion::Downed, frame));
    }
    let after = f32::from(elapsed) - period / rate;
    let corpse = rig.period(Motion::Corpse)?;
    Ok((
        Motion::Corpse,
        (after.max(0.) * rig.frames_per_tick(Motion::Corpse)?).rem_euclid(corpse),
    ))
}
/// The ticks since `id` fell, as shown: a defeat held until its last blow
/// lands (`crate::result_hold`) starts its death clip that much later.
fn downed_age(state: &PlayState, id: u32) -> Option<u16> {
    let age = host_downed_age(state, id)?;
    let lag = state.shown_death_lag(id)?;
    u64::from(age)
        .checked_sub(lag)
        .map(|a| a.min(u64::from(u16::MAX)) as u16)
}
fn host_downed_age(state: &PlayState, id: u32) -> Option<u16> {
    state
        .rival
        .map(|r| r.record)
        .filter(|r| id == world_core::rival::ID && r.phase == world_core::rival::Phase::Defeated)
        .map(|r| 600 - r.timer)
        .or_else(|| {
            state
                .practice
                .filter(|r| {
                    r.opponent == world_core::practice::Opponent::Area(id)
                        && r.outcome == world_core::practice::Outcome::Won
                })
                .and_then(|_| state.area_combat.remaining(id))
                .filter(|n| *n > 0)
                .map(|n| area_defeat_elapsed(id, n))
        })
        .or_else(|| field_death_age(state, id))
}
const FENRIR: u32 = 0x010aa001;
/// Only the first270ticks of the600tick victory timer are unambiguous:
/// loss/stop recovery is at most180. This is saved engine policy, not a native
/// actor death timestamp. Never infer death from an arbitrary recovery record.
fn fenrir_defeat_age(state: &world_core::authority::State, id: u32) -> Option<u16> {
    if id != FENRIR
        || !state.area.as_ref().is_some_and(|a| {
            a.binding().area_ordinal == 170 && a.actor(id).is_some_and(|n| n.name == "Fenrir Prime")
        })
    {
        return None;
    }
    fenrir_population_age(id, state.area_combat.remaining(id)?)
}
fn fenrir_population_age(id: u32, remaining: u32) -> Option<u16> {
    let total = world_core::area_combat::respawn_ticks(id);
    let duration = u32::from(asset_cache::creature_defeat::DURATION);
    if id != FENRIR
        || total != 600
        || total.saturating_sub(duration) < world_core::area_combat::RECOVERY
        || remaining <= world_core::area_combat::RECOVERY
        || remaining > total
    {
        return None;
    }
    let age = total.checked_sub(remaining)?;
    (age < duration).then_some(age as u16)
}

/// Authored foundation markers for two independent pet actor slots. These
/// visuals carry no NPC id, party membership, model admission or gameplay state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PetSlot {
    Player,
    Hostile,
}
impl PetSlot {
    pub const ALL: [Self; 2] = [Self::Player, Self::Hostile];
    pub fn model(self, field: &world_core::pets::Field) -> Option<glam::Mat4> {
        let pet = match self {
            Self::Player => field.player(),
            Self::Hostile => field.hostile(),
        };
        (pet.present() && pet.alive() && pet.placed()).then(|| {
            glam::Mat4::from_rotation_translation(
                glam::Quat::from_rotation_y(pet.heading()),
                pet.position(),
            )
        })
    }
    pub fn mesh(self) -> MeshData {
        let mut mesh = MeshData::new();
        crate::play::add_box(
            &mut mesh,
            glam::Vec3::new(0., 0.25, 0.),
            glam::Vec3::new(0.24, 0.23, 0.3),
            match self {
                Self::Player => [0.1, 0.65, 0.85],
                Self::Hostile => [0.85, 0.22, 0.1],
            },
        );
        crate::play::add_box(
            &mut mesh,
            glam::Vec3::new(0., 0.25, 0.37),
            glam::Vec3::new(0.09, 0.07, 0.14),
            [0.95, 0.9, 0.65],
        );
        mesh
    }
}

/// An alter ego's cast as its body shows it: its model's (else its race's)
/// start routine, held to the end of the casting time, then its release.
/// Every clip plays at its own length on the host clock, however long the
/// cast takes.
#[derive(Clone, Default)]
struct SeatCast {
    seen: avatar::OtherCast,
    shown: Option<(avatar::CastPhase, u16)>,
    /// The routine's clips in order, each from its own start tick; one that
    /// follows another takes over from it without returning to the stance.
    steps: Vec<CreatureAction>,
}
impl SeatCast {
    /// Follow the cast under way (`cast`: its id, the ticks cast and its
    /// casting time) at tick `now`; `motions` finds a spell's motions.
    fn follow(
        &mut self,
        cast: Option<(u16, u16, u16)>,
        now: u64,
        motions: impl FnOnce(u16) -> Option<asset_cache::original_cast::Motions>,
    ) {
        use avatar::CastPhase as Phase;
        let shown = self.seen.show(
            cast.map(|(id, done, total)| (id, total.saturating_sub(done))),
            now,
        );
        if shown == self.shown {
            return;
        }
        self.shown = shown;
        match shown {
            Some((Phase::Casting, id)) => {
                self.steps = motions(id).map_or(Vec::new(), |m| {
                    Self::routine(&m.clips, m.start.steps(), now, true)
                });
            }
            Some((Phase::Released, id)) if !self.steps.is_empty() => {
                self.steps = motions(id).map_or(Vec::new(), |m| {
                    Self::routine(&m.clips, m.release.steps(), now, false)
                });
            }
            Some((Phase::Interrupted, _)) => {
                for step in &mut self.steps {
                    step.cut = Some(now);
                }
            }
            _ => {}
        }
    }
    /// `steps` from tick `now`: a start routine's last clip is held (it
    /// loops) until the cast ends; a release takes over at once.
    fn routine(
        clips: &[formats::motion::Motion],
        steps: &[asset_cache::original_states::Step],
        now: u64,
        hold: bool,
    ) -> Vec<CreatureAction> {
        let last = steps.len().saturating_sub(1);
        steps
            .iter()
            .enumerate()
            .filter_map(|(i, step)| {
                let mut parts = clips
                    .iter()
                    .filter(|c| c.tag[..3] == step.family())
                    .map(|c| std::sync::Arc::new(c.clone()))
                    .collect::<Vec<_>>();
                let clip = parts.pop()?;
                Some(CreatureAction {
                    clip,
                    legs: parts,
                    step: *step,
                    started: now + u64::from(step.start()),
                    own: true,
                    hold: hold && i == last,
                    chained: i > 0 || !hold,
                    until: None,
                    cut: None,
                })
            })
            .collect()
    }
    /// The clip playing at tick `now` and its (frame, weight).
    fn sample(&self, now: u64) -> Option<(&CreatureAction, (f32, f32))> {
        let step = self.steps.iter().rev().find(|s| s.started <= now)?;
        step.sample(now).map(|s| (step, s))
    }
}

/// re823: an alter ego's own rig in a companion seat, posed from the seat's
/// battle state (idle, run, attack, casting, death).
#[derive(Clone)]
pub struct SeatRig {
    pub rig: std::sync::Arc<Creature>,
    pub motion: Motion,
    pub frame: f32,
    /// The player race whose bone tree the rig stands on: its weapon skills
    /// and abilities are that race's (`avatar::Playback::race_of`).
    pub race: Option<formats::pc_tables::LookRace>,
    /// re830: a TP move's op 0x05 body clip (the alter ego's own owned
    /// clip, `npc_body::trust_skill_motions`), and the host tick.
    action: Option<CreatureAction>,
    action_tick: u64,
    cast: SeatCast,
    /// A melee swing's strike clip is playing (through the seat's swing
    /// clock and on to the clip's end), as a monster's does.
    swinging: bool,
}
impl SeatRig {
    pub fn new(rig: std::sync::Arc<Creature>, race: Option<formats::pc_tables::LookRace>) -> Self {
        Self {
            rig,
            race,
            motion: Motion::Idle,
            frame: 0.,
            action: None,
            action_tick: 0,
            cast: SeatCast::default(),
            swinging: false,
        }
    }
    /// re830: the playing TP-move or casting clip and its (frame, weight) now.
    fn action_sample(&self) -> Option<(&CreatureAction, (f32, f32))> {
        self.action
            .as_ref()
            .and_then(|a| a.sample(self.action_tick).map(|s| (a, s)))
            .or_else(|| self.cast.sample(self.action_tick))
    }
    fn posed(&self) -> Result<MeshData, CharacterError> {
        match self.action_sample() {
            Some((a, (clip_frame, weight))) => {
                self.rig
                    .action_mesh(self.motion, self.frame, &a.layers(clip_frame), weight)
            }
            None => self.rig.mesh(self.motion, self.frame),
        }
    }
}

#[derive(Clone)]
pub enum Playback {
    Hume(avatar::Playback),
    BoundHume(avatar::Playback),
    Companion {
        member: world_core::party::Member,
        playback: avatar::Playback,
        /// re823: a Trust alter ego in this seat draws its own owned model
        /// (`npc_body::trust_model`) instead of the companion body.
        rig: Option<SeatRig>,
    },
    AuthoredBook,
    /// re751: the engine's Home Point crystal marker.
    AuthoredCrystal,
    /// The engine's Burning Circle at a battlefield's entrance.
    AuthoredFire,
    Creature {
        rig: std::sync::Arc<Creature>,
        event_body: EventBody,
        motion: Motion,
        frame: f32,
        generation: u64,
        holds: u32,
        mammet: Option<MammetPlayback>,
        reaction: Option<CreatureReaction>,
        fenrir: Option<FenrirPlayback>,
        semantic: Option<(
            u64,
            std::sync::Arc<Vec<asset_cache::original_emote_particle::Point>>,
        )>,
        /// re717: a monster TP move's op 0x05 body clip, and the host tick.
        action: Option<CreatureAction>,
        action_tick: u64,
        /// re765: the drawn ground speed its move clip follows.
        pace: Pace,
        /// A melee swing's strike clip is playing (through the host's
        /// swing window and on to the clip's end).
        swinging: bool,
        /// The TP move it readied or used ([`Special`]).
        special: Special,
        /// The pose the body is leaving when its motion changed, faded
        /// out over [`Fade::SECONDS`].
        fade: Option<Fade>,
        /// The body has shown a pose: a change of motion fades only from a
        /// pose it has shown, not from a new body's default idle.
        posed: bool,
    },
}
/// A monster TP move's body between "readies" and the move played out.
/// The readying clip (`cate`'s `ma0?`) is held until the move resolves; the
/// move then plays its own clip where the model has one. ENGINE-AUTHORED:
/// where it has none, the body plays its strike clip once, so a move that
/// lands is always acted out and never left in the readying pose.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Special {
    /// The playing action clip is the readying one.
    ready: bool,
    /// The host tick a move landed at whose own clip has not started.
    landed: Option<u64>,
    /// The host tick the strike clip playing the move started at.
    strike: Option<u64>,
}
impl Special {
    /// How long a landed move waits for its own clip (ticks).
    pub const WAIT: u64 = 6;
    /// The strike clip's ticks at host tick `now`, starting it once a landed
    /// move has waited [`Self::WAIT`] for a clip of its own.
    fn strike(&mut self, now: u64, period: f32, frames_per_tick: f32) -> Option<f32> {
        if self.landed.is_some_and(|t| now >= t + Self::WAIT) {
            self.landed = None;
            self.strike = Some(now);
        }
        let ticks = now.checked_sub(self.strike?)? as f32;
        if ticks * frames_per_tick >= period {
            self.strike = None;
            return None;
        }
        Some(ticks * frames_per_tick)
    }
}
/// A creature's change of motion (an attack ending in its idle, a stop, a
/// start) is cross-faded rather than cut: the pose it left, held at the
/// frame it left it, gives way to the new motion over a few ticks. ENGINE:
/// the length is the engine's; presentation only, never saved.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fade {
    motion: Motion,
    frame: f32,
    age: f32,
}
impl Fade {
    /// How long the old pose takes to give way (15 ticks).
    pub const SECONDS: f32 = 0.25;
    /// The new motion's share of the pose (0 at the change, 1 at the end),
    /// eased in and out so the body neither jerks off nor snaps onto it.
    fn weight(&self) -> f32 {
        let t = (self.age / Self::SECONDS).clamp(0., 1.);
        t * t * (3. - 2. * t)
    }
    /// The fade after `dt` more seconds, or `None` once it has ended.
    fn advanced(self, dt: f32) -> Option<Self> {
        let age = self.age
            + if dt.is_finite() {
                dt.clamp(0., 0.1)
            } else {
                0.
            };
        (age < Self::SECONDS).then_some(Self { age, ..self })
    }
}
/// re765: a creature's measured ground speed. The client plays an actor's
/// movement motion at its speed over the motion's reference speed
/// (LandSandBoat sends `animationSpeed` beside `speed`); a creature's move
/// clip is the pursuit pace's ([`world_core::area_motion::SPEED`]), so it
/// plays at the drawn speed over that pace. Measured like the PC meter
/// ([`avatar::RateMeter`]): over the span since the host last stepped it,
/// smoothed 25 % per tick. Presentation only, never saved.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pace {
    speed: Option<f32>,
    last: Option<glam::Vec3>,
    held: f32,
}
impl Pace {
    /// A displacement above this in one frame is a placement.
    const PLACEMENT: f32 = 5.;
    /// A position held this long (six host ticks) measures a stop.
    const HELD: f32 = 0.1;
    /// The move clip's rate is held at or below this.
    /// re880: the PC loops' cap ([`crate::avatar::MAX_PLAYBACK`]): a creature
    /// faster than 1.5x its pace stretches its stride.
    pub const MAX_RATE: f32 = crate::avatar::MAX_PLAYBACK;
    pub fn observe(&mut self, position: glam::Vec3, moving: bool, dt: f32) {
        let last = self.last.replace(position);
        if !position.is_finite() {
            self.last = None;
            return;
        }
        if !moving {
            self.speed = None;
            self.held = 0.;
            return;
        }
        let Some(last) = last.filter(|l| l.is_finite()) else {
            self.held = 0.;
            return;
        };
        if !dt.is_finite() || dt <= 0. {
            return;
        }
        let moved = glam::Vec2::new(position.x - last.x, position.z - last.z).length();
        if moved > Self::PLACEMENT {
            self.held = 0.;
            return;
        }
        self.held += dt;
        if moved < 1e-4 && self.held < Self::HELD {
            return;
        }
        let span = std::mem::take(&mut self.held);
        let instant = (moved / span).min(60.);
        let k = 1. - 0.75f32.powf((span * 60.).min(20.));
        self.speed = Some(match self.speed {
            None => instant,
            Some(s) => s + (instant - s) * k,
        });
    }
    /// The measured speed (units per second), once measured.
    #[cfg(test)]
    pub fn speed(&self) -> Option<f32> {
        self.speed
    }
    /// The move clip's rate: the measured speed over the pursuit pace, else
    /// `authored` (the engine's pace for that movement) until measured.
    pub fn rate(&self, authored: f32) -> f32 {
        self.speed.map_or(authored, |s| {
            (s / world_core::area_motion::SPEED).min(Self::MAX_RATE)
        })
    }
}
/// re717: an owned action clip on a creature (a monster TP move's body
/// clip): in over its blend-in, played `loops` x D ticks, then out over its
/// blend-out (at least one tick), mixed over the ordinary pose.
#[derive(Clone)]
pub struct CreatureAction {
    clip: std::sync::Arc<formats::motion::Motion>,
    /// The clip's other parts below it (the legs first), when the family is
    /// kept in parts (an alter ego playing its race's own clip).
    legs: Vec<std::sync::Arc<formats::motion::Motion>>,
    step: asset_cache::original_states::Step,
    started: u64,
    /// The body's own routine clip (the Mog House moogle's job-change
    /// motion), not part of a battle action scene: it plays to its end
    /// whether or not an action scene is open.
    own: bool,
    /// An own clip that loops until it is ended, whatever its loop count.
    hold: bool,
    /// It takes over from the clip before it: at full weight from its start.
    chained: bool,
    /// The host tick an own looping clip (loop count 0) was ended at; it
    /// loops until then, then blends out.
    until: Option<u64>,
    /// The host tick a readying clip was ended at (its move resolved): it
    /// gives way from there over [`Self::CUT`] ticks.
    cut: Option<u64>,
}
impl CreatureAction {
    const CUT: u64 = 8;
    /// The clips drawn at frame `frame` of the main clip; the legs keep the
    /// same share of their own length.
    fn layers(&self, frame: f32) -> Vec<(&formats::motion::Motion, f32)> {
        let last = |c: &formats::motion::Motion| f32::from(c.frame_count.saturating_sub(1).max(1));
        let mut out = Vec::with_capacity(self.legs.len() + 1);
        for legs in &self.legs {
            out.push((&**legs, frame / last(&self.clip) * last(legs)));
        }
        out.push((&*self.clip, frame));
        out
    }
    /// (clip frame, weight) at host tick `now`; None once it has ended.
    fn sample(&self, now: u64) -> Option<(f32, f32)> {
        let cut = match self.cut.map(|c| now.saturating_sub(c)) {
            Some(age) if age >= Self::CUT => return None,
            Some(age) => 1. - age as f32 / Self::CUT as f32,
            None => 1.,
        };
        let t = now.checked_sub(self.started)? as f32;
        let d = f32::from(self.step.duration().max(1));
        let looping = self.own && (self.hold || self.step.loops() == 0);
        let total = if looping {
            self.until
                .map_or(f32::INFINITY, |u| u.saturating_sub(self.started) as f32)
        } else {
            d * f32::from(self.step.loops().max(1))
        };
        let out = f32::from(self.step.blend_out().max(1));
        if t >= total + out {
            return None;
        }
        let fraction = if t < total {
            (t % d) / d
        } else if looping {
            (total % d) / d
        } else {
            1.
        };
        let frame = fraction * f32::from(self.clip.frame_count.saturating_sub(1).max(1));
        let blend_in = f32::from(self.step.blend_in());
        let w_in = if blend_in == 0. || self.chained {
            1.
        } else {
            (t / blend_in).min(1.)
        };
        let w_out = if t > total {
            1. - (t - total) / out
        } else {
            1.
        };
        Some((frame, w_in.min(w_out).min(cut).clamp(0., 1.)))
    }
}
#[derive(Clone, Default)]
pub struct EventBody {
    pub controllers: asset_cache::original_emote::event_motion::BodyControllers,
    service: Option<(u64, f32)>,
    pub controls: Option<(u64, u32)>,
    /// An event 79 ordinary family selection and its clip from the actor's
    /// own resources; later ordinary pose choice samples it as the base.
    pub ordinary: Option<([u8; 4], std::sync::Arc<formats::motion::Motion>)>,
    /// Event A5 (walk) and A4 (run) family selections other than the
    /// default variant 0, with their clips: the base the creature's move
    /// motion samples (the run first: the cache's move slot is its run).
    pub walk: Option<([u8; 4], std::sync::Arc<formats::motion::Motion>)>,
    pub run: Option<([u8; 4], std::sync::Arc<formats::motion::Motion>)>,
    /// Event BA: while set, movement does not replace the motion the body
    /// is playing.
    pub locked: bool,
}
impl EventBody {
    /// The selected family clip the body samples for `motion` in place of
    /// its ordinary clip: a walk or run selection while moving, else the
    /// 79/8C ordinary selection.
    pub fn base(&self, motion: Motion) -> Option<&formats::motion::Motion> {
        let moving = (motion == Motion::Move)
            .then(|| self.run.as_ref().or(self.walk.as_ref()))
            .flatten();
        moving.or(self.ordinary.as_ref()).map(|(_, m)| m.as_ref())
    }
    pub fn service(&mut self, epoch: u64, tick: f32) -> Result<(), String> {
        if !tick.is_finite() || tick < 0. {
            return Err("Invalid non-PC event clock".into());
        }
        if self.service.is_some_and(|(old, _)| old != epoch) {
            return Err("Non-PC event body lifetime changed without retirement".into());
        }
        let previous = self.service.map_or(tick, |(_, previous)| previous);
        self.controllers.advance(tick - previous)?;
        self.service = Some((epoch, tick));
        Ok(())
    }
}
#[derive(Clone)]
pub struct FenrirPlayback {
    binding: asset_cache::creature_defeat::Binding,
    generation: u64,
    age: Option<u16>,
}
#[derive(Clone)]
pub struct MammetPlayback {
    rig: std::sync::Arc<asset_cache::mammet::Mammet>,
    policy: asset_cache::mammet::AuthoredPolicy,
    motion: asset_cache::mammet::Motion,
    frame: f32,
}
#[derive(Clone)]
enum ReactionBinding {
    Creature(asset_cache::creature_reactions::CreatureBinding),
    Mammet(asset_cache::creature_reactions::MammetBinding),
}
impl ReactionBinding {
    fn bank(&self) -> &std::sync::Arc<asset_cache::creature_reactions::Bank> {
        match self {
            Self::Creature(b) => b.bank(),
            Self::Mammet(b) => b.bank(),
        }
    }
}
#[derive(Clone)]
pub struct CreatureReaction {
    binding: ReactionBinding,
    slot: asset_cache::action_effects::reactions::Slot<()>,
    at: Option<u64>,
    tick: u64,
    scene: Option<u64>,
    dirty: bool,
    /// The slot is owned by an event-started action on the event clock.
    event: bool,
}
impl CreatureReaction {
    fn new(binding: ReactionBinding, generation: u64) -> Self {
        let owner = asset_cache::action_effects::reactions::Owner {
            generation,
            model: binding.bank().identity(),
        };
        Self {
            binding,
            slot: asset_cache::action_effects::reactions::Slot::new(owner),
            at: None,
            tick: 0,
            scene: None,
            dirty: false,
            event: false,
        }
    }
    fn clear(&mut self) {
        let changed = !self.slot.is_empty();
        self.slot = asset_cache::action_effects::reactions::Slot::new(self.slot.owner());
        self.at = None;
        self.dirty |= changed;
    }
    fn advance_to(&mut self, target: u64) -> Result<(), String> {
        let Some(at) = self.at else {
            self.at = Some(target);
            return Ok(());
        };
        if target < at {
            return Err("late non-PC reaction history".into());
        }
        if target - at > 8192 {
            self.clear();
            return Err("non-PC reaction replay exceeds fixed60 bound".into());
        }
        for _ in at..target {
            self.slot.advance(1.)?;
        }
        self.at = Some(target);
        if target != at {
            self.dirty = true;
        }
        Ok(())
    }
    /// re708: a field monster's battle flinch bank with no flinch playing:
    /// its body keeps the rig's own pose path, unchanged from before.
    fn idle_battle(&self) -> bool {
        self.binding.bank().owner() == asset_cache::creature_reactions::Owner::Battle
            && self.slot.is_empty()
    }
    fn layers(&self) -> (Vec<asset_cache::creature_reactions::Layer>, f32) {
        self.slot.presentation().map_or_else(
            || (Vec::new(), 0.),
            |p| {
                (
                    p.layers
                        .into_iter()
                        .map(|s| asset_cache::creature_reactions::Layer {
                            tag: s.clip,
                            frame: s.frame,
                            weight: s.pose_weight,
                        })
                        .collect(),
                    p.amplitude,
                )
            },
        )
    }
}
impl Playback {
    pub fn has_mammet(&self) -> bool {
        matches!(
            self,
            Self::Creature {
                mammet: Some(_),
                ..
            }
        )
    }
    /// A load/character epoch must never inherit another session's policy.
    #[cfg(test)]
    pub fn reset_mammet_presentation(&mut self) -> bool {
        if let Self::Creature {
            mammet: Some(m), ..
        } = self
        {
            m.policy = Default::default();
            return true;
        }
        false
    }
    /// Retain only a downed Mammet after its encounter ledger has closed.
    pub fn mammet_corpse_checkpoint(&self, state: &PlayState, id: u32) -> Option<(u32, u32)> {
        if downed_age(state, id).is_none() || state.cop_battlefields.active().is_some() {
            return None;
        }
        match self {
            Self::Creature {
                mammet: Some(m), ..
            } => m.policy.retained_elapsed().map(|elapsed| (id, elapsed)),
            _ => None,
        }
    }
    /// Ignore presentation from any unrelated actor, live encounter or life.
    pub fn restore_mammet_corpse(&mut self, state: &PlayState, id: u32, elapsed: u32) -> bool {
        if downed_age(state, id).is_none() || state.cop_battlefields.active().is_some() {
            return false;
        }
        if let Self::Creature {
            mammet: Some(m), ..
        } = self
        {
            m.policy.sync(id, Some(elapsed));
            return true;
        }
        false
    }
    /// Which event-body admission condition holds, for refusal diagnostics.
    pub(crate) fn event_body_state(&self) -> &'static str {
        match self {
            Self::Creature {
                mammet: Some(_), ..
            } => "mammet form",
            Self::Creature {
                reaction: Some(r), ..
            } if !r.slot.is_empty() => "creature reaction",
            Self::Creature {
                fenrir: Some(f), ..
            } if f.age.is_some() => "fenrir defeat",
            Self::Creature { .. } => "creature",
            Self::Hume(_) | Self::BoundHume(_) | Self::Companion { .. } => "pc body",
            Self::AuthoredBook => "authored book",
            Self::AuthoredCrystal => "authored crystal",
            Self::AuthoredFire => "authored fire",
        }
    }
    pub(crate) fn event_body_ready(&self) -> bool {
        match self {
            Self::Creature {
                mammet,
                reaction,
                fenrir,
                ..
            } => {
                mammet.is_none()
                    && reaction
                        .as_ref()
                        .is_none_or(|r| r.slot.is_empty() || r.event)
                    && fenrir.as_ref().is_none_or(|f| f.age.is_none())
            }
            Self::Hume(_) | Self::BoundHume(_) | Self::Companion { .. } => true,
            Self::AuthoredBook | Self::AuthoredCrystal | Self::AuthoredFire => false,
        }
    }
    pub fn creature(rig: std::sync::Arc<Creature>) -> Self {
        use asset_cache::creature_reactions::{CreatureBinding, Owner};
        let generation = crate::effects::fresh_actor_generation();
        let semantic = crate::npc_body::semantic_banks_available()
            .then(|| rig.identity().ok())
            .flatten()
            .and_then(|identity| {
                let bank = crate::npc_body::semantic_bank(identity)?;
                let points = bank.points_for(&rig).ok()?;
                Some((identity, std::sync::Arc::new(points.to_vec())))
            });
        let reaction = crate::npc_body::reaction_banks_available()
            .then(|| rig.identity().ok())
            .flatten()
            .and_then(|identity| {
                // re708: a field monster's own battle flinch bank serves
                // when no exact event reaction bank names it.
                crate::npc_body::reaction_bank(Owner::Creature, identity)
                    .or_else(|| crate::npc_body::reaction_bank(Owner::Battle, identity))
            })
            .and_then(|bank| CreatureBinding::new(rig.clone(), bank).ok())
            .map(|binding| CreatureReaction::new(ReactionBinding::Creature(binding), generation));
        let fenrir = crate::npc_body::fenrir_defeat_bank()
            .and_then(|bank| asset_cache::creature_defeat::Binding::new(rig.clone(), bank).ok())
            .map(|binding| FenrirPlayback {
                binding,
                generation,
                age: None,
            });
        Self::Creature {
            rig,
            event_body: EventBody::default(),
            motion: Motion::Idle,
            frame: 0.,
            generation,
            holds: 0,
            swinging: false,
            mammet: None,
            reaction,
            fenrir,
            semantic,
            action: None,
            action_tick: 0,
            pace: Pace::default(),
            special: Special::default(),
            fade: None,
            posed: false,
        }
    }
    /// re704: the drawn creature rig and its playback generation (for the
    /// owned battle routines of its model).
    pub fn creature_rig(&self) -> Option<(&std::sync::Arc<Creature>, u64)> {
        match self {
            Self::Creature {
                rig, generation, ..
            } => Some((rig, *generation)),
            _ => None,
        }
    }
    /// Bound once to the selected creature, never inferred from its bone count.
    /// Alternative Mammet or Fenrir defeat rigs require their own binding.
    pub fn creature_semantics(
        &self,
    ) -> Option<(
        u64,
        std::sync::Arc<Vec<asset_cache::original_emote_particle::Point>>,
    )> {
        match self {
            Self::Creature {
                semantic: Some((identity, points)),
                mammet: None,
                fenrir,
                ..
            } if fenrir.as_ref().is_none_or(|f| f.age.is_none()) => {
                Some((*identity, points.clone()))
            }
            _ => None,
        }
    }
    /// Preserve the catalog's creature fallback while installing the optional
    /// independently baked body/companion asset for this encounter actor.
    pub fn attach_mammet(&mut self, rig: std::sync::Arc<asset_cache::mammet::Mammet>) {
        if let Self::Creature {
            mammet,
            reaction,
            generation,
            ..
        } = self
        {
            use asset_cache::creature_reactions::{MammetBinding, Owner};
            *reaction = crate::npc_body::reaction_banks_available()
                .then(|| rig.identity().ok())
                .flatten()
                .and_then(|identity| crate::npc_body::reaction_bank(Owner::Mammet, identity))
                .and_then(|bank| MammetBinding::new(rig.clone(), bank).ok())
                .map(|binding| {
                    CreatureReaction::new(ReactionBinding::Mammet(binding), *generation)
                });
            *mammet = Some(MammetPlayback {
                rig,
                policy: Default::default(),
                motion: asset_cache::mammet::Motion::Idle,
                frame: 0.,
            });
        }
    }
    /// Bone frames of the strict event composition drawn during cutscenes.
    pub fn creature_event_bone_frames(&self) -> Option<Result<Vec<glam::Mat4>, CharacterError>> {
        match self {
            Self::Creature {
                rig,
                motion,
                frame,
                event_body,
                mammet: None,
                reaction,
                ..
            } => Some(
                match reaction.as_ref().filter(|r| r.event && !r.slot.is_empty()) {
                    Some(r) => {
                        let (layers, amplitude) = r.layers();
                        match &r.binding {
                            ReactionBinding::Creature(b) => b.event_bone_frames(
                                *motion,
                                *frame,
                                event_body.base(*motion),
                                &event_body.controllers,
                                &layers,
                                amplitude,
                            ),
                            ReactionBinding::Mammet(_) => Err(CharacterError::Invalid(
                                "event reaction binding changed actor",
                            )),
                        }
                    }
                    None => rig.event_controllers_bone_frames_with_base(
                        *motion,
                        *frame,
                        event_body.base(*motion),
                        &event_body.controllers,
                    ),
                },
            ),
            _ => None,
        }
    }
    /// re830: a seated alter ego's own rig pose (its TP-move clip mixed in),
    /// the source pose its owned TP-move effect is placed on.
    pub fn seat_rig_bone_frames(&self) -> Option<Result<Vec<glam::Mat4>, CharacterError>> {
        match self {
            Self::Companion { rig: Some(r), .. } => Some(match r.action_sample() {
                Some((a, (clip_frame, weight))) => {
                    r.rig
                        .action_bone_frames(r.motion, r.frame, &a.layers(clip_frame), weight)
                }
                None => r.rig.bone_frames(r.motion, r.frame),
            }),
            _ => None,
        }
    }
    pub fn creature_bone_frames(&self) -> Option<Result<Vec<glam::Mat4>, CharacterError>> {
        match self {
            Self::Creature {
                fenrir: Some(f),
                generation,
                ..
            } if f.generation == *generation && f.age.is_some() => {
                Some(f.binding.bone_frames(f.age.unwrap()))
            }
            Self::Creature {
                rig,
                motion,
                frame,
                mammet: None,
                action: Some(a),
                action_tick,
                ..
            } if a.sample(*action_tick).is_some() => {
                let (clip_frame, weight) = a.sample(*action_tick).unwrap();
                Some(rig.action_bone_frames(*motion, *frame, &a.layers(clip_frame), weight))
            }
            Self::Creature {
                reaction: Some(r),
                mammet,
                motion,
                frame,
                ..
            } if !r.idle_battle() => {
                let (layers, amplitude) = r.layers();
                Some(match (&r.binding, mammet) {
                    (ReactionBinding::Mammet(b), Some(m)) => {
                        b.bone_frames(m.policy.state(), m.motion, m.frame, &layers, amplitude)
                    }
                    (ReactionBinding::Creature(b), None) => {
                        b.bone_frames(*motion, *frame, &layers, amplitude)
                    }
                    _ => Err(CharacterError::Invalid("reaction binding changed actor")),
                })
            }
            Self::Creature {
                mammet: Some(m), ..
            } => Some(m.rig.bone_frames(m.policy.state(), m.motion, m.frame)),
            Self::Creature {
                rig, motion, frame, ..
            } => Some(rig.bone_frames(*motion, *frame)),
            _ => None,
        }
    }
    /// Exact-rig opt-in; installing an unrelated sidecar never changes playback.
    #[cfg(test)]
    pub(crate) fn attach_fenrir_defeat(
        &mut self,
        bank: std::sync::Arc<asset_cache::creature_defeat::Bank>,
    ) -> Result<(), String> {
        match self {
            Self::Creature {
                rig,
                generation,
                fenrir,
                mammet: None,
                ..
            } => {
                let binding = asset_cache::creature_defeat::Binding::new(rig.clone(), bank)?;
                *fenrir = Some(FenrirPlayback {
                    binding,
                    generation: *generation,
                    age: None,
                });
                Ok(())
            }
            _ => Err("Fenrir sidecar requires its ordinary owned creature".into()),
        }
    }
    /// Narrow independent-engine contract, not a reconstructed native actor
    /// snapshot. Only a currently living ordinary creature with its own bound
    /// reaction bank is admitted. Mammet form transitions and every other model
    /// remain unknown. Ordinary busy20 is deliberately not a veto.
    pub fn authored_stone_ordinary(&self, state: &PlayState, id: u32) -> bool {
        state.result_presentation_policy
            == world_core::battle::ResultPresentationPolicy::StoneQuarterStrength
            && !state.npc_moving(id)
            && state.practice.is_some_and(|r| {
                r.opponent.npc_id() == id
                    && r.enemy_hp > 0
                    && r.outcome == world_core::practice::Outcome::Active
            })
            && matches!(
                self,
                Self::Creature {
                    motion: Motion::Idle | Motion::Strike,
                    mammet: None,
                    reaction: Some(_),
                    ..
                }
            )
    }
    /// Real Mammet model-controller59 ownership at the current saved host
    /// phase. This pre-animation query uses the same policy clock as update,
    /// preventing a stale one-frame counter at a form-transition boundary.
    pub fn reaction_control_holds(&self, state: &PlayState, id: u32) -> Option<u32> {
        match self {
            Self::Creature {
                mammet: Some(m),
                event_body,
                ..
            } => Some(
                mammet_control_holds_at(&m.policy, id, mammet_policy_clock(state, id))
                    .saturating_add(event_body.controls.map_or(0, |(_, count)| count)),
            ),
            Self::Creature { event_body, .. } => event_body.controls.map(|(_, count)| count),
            Self::Hume(p) | Self::BoundHume(p) | Self::Companion { playback: p, .. } => {
                p.event_controls()
            }
            Self::AuthoredBook | Self::AuthoredCrystal | Self::AuthoredFire => None,
        }
    }
    /// re899: a creature body's clip, frame and period (the clip trace);
    /// `None` for other bodies and mammets.
    pub fn creature_clip(&self) -> Option<(&'static str, f32, f32)> {
        let Self::Creature {
            rig,
            motion,
            frame,
            mammet: None,
            ..
        } = self
        else {
            return None;
        };
        let name = match motion {
            Motion::Idle => "idle",
            Motion::Move => "move",
            Motion::Strike => "strike",
            Motion::Downed => "downed",
            Motion::Corpse => "corpse",
        };
        Some((name, *frame, rig.period(*motion).ok()?))
    }
    pub fn action_generation(&self) -> Option<u64> {
        match self {
            Self::Hume(p) | Self::BoundHume(p) | Self::Companion { playback: p, .. } => {
                Some(p.action_generation())
            }
            Self::Creature { generation, .. } => Some(*generation),
            Self::AuthoredBook | Self::AuthoredCrystal | Self::AuthoredFire => None,
        }
    }
    pub fn set_action_scene(&mut self, scene: Option<u64>) {
        match self {
            Self::Hume(p) | Self::BoundHume(p) | Self::Companion { playback: p, .. } => {
                p.set_action_scene(scene)
            }
            Self::Creature {
                reaction, action, ..
            } => {
                if scene.is_none() && !action.as_ref().is_some_and(|a| a.own) {
                    *action = None;
                }
                if let Some(r) = reaction {
                    if scene.is_none() || scene != r.scene {
                        r.clear();
                    }
                    r.scene = scene;
                }
            }
            _ => {}
        }
    }
    pub fn set_action_tick(&mut self, tick: u64) {
        if let Self::Companion { rig: Some(r), .. } = self {
            if tick < r.action_tick || r.action.as_ref().is_some_and(|a| tick < a.started) {
                r.action = None;
            }
            r.action_tick = tick;
        }
        match self {
            Self::Hume(p) | Self::BoundHume(p) | Self::Companion { playback: p, .. } => {
                p.set_action_tick(tick)
            }
            Self::Creature {
                reaction,
                action,
                action_tick,
                ..
            } => {
                if tick < *action_tick || action.as_ref().is_some_and(|a| tick < a.started) {
                    *action = None;
                }
                *action_tick = tick;
                if let Some(r) = reaction {
                    if tick < r.tick {
                        r.clear();
                    }
                    r.tick = tick;
                }
            }
            _ => {}
        }
    }
    /// Start an event-started action's reaction on this creature at the
    /// event clock `tick`. The slot becomes event-owned; a gameplay reaction
    /// still playing is replaced, never blended with event time.
    pub fn event_react(
        &mut self,
        request: &asset_cache::action_effects::scheduler::ResolvedReaction,
        tick: u64,
    ) -> Result<(), String> {
        // re708: a field monster's battle flinch bank serves field play only;
        // events keep their exact event reaction banks.
        let Self::Creature {
            reaction: Some(r),
            mammet: None,
            ..
        } = self
        else {
            return Err("event reaction recipient has no owned non-PC reaction bank".into());
        };
        if r.binding.bank().owner() == asset_cache::creature_reactions::Owner::Battle {
            return Err("event reaction recipient has no owned non-PC reaction bank".into());
        }
        if !r.event {
            r.clear();
            r.event = true;
        }
        let command = asset_cache::action_effects::reactions::Playback::decode(request)?;
        let clip = r
            .binding
            .bank()
            .clip(command.family)
            .ok_or("reaction family absent from owned non-PC bank")?
            .clone();
        if r.slot.is_empty() {
            r.at = Some(tick);
        }
        r.advance_to(tick)?;
        r.tick = r.tick.max(tick);
        r.slot.start(r.slot.owner(), &clip, command, ())?;
        r.dirty = true;
        Ok(())
    }
    /// Advance an event-owned reaction to the event clock `tick`.
    pub fn event_reaction_advance(&mut self, tick: u64) -> Result<(), String> {
        if let Self::Creature {
            reaction: Some(r), ..
        } = self
        {
            if r.event && r.at.is_some() {
                r.advance_to(tick)?;
                r.tick = r.tick.max(tick);
            }
        }
        Ok(())
    }
    /// Retire event-owned reaction state when the event ends.
    pub fn end_event_reaction(&mut self) {
        if let Self::Creature {
            reaction: Some(r), ..
        } = self
        {
            if r.event {
                r.clear();
                r.event = false;
            }
        }
    }
    /// The strict event composition, with a live event reaction overlaid.
    pub fn creature_event_mesh(&self) -> Option<Result<engine::mesh::MeshData, String>> {
        match self {
            Self::Creature {
                rig,
                motion,
                frame,
                event_body,
                mammet: None,
                reaction,
                ..
            } => Some(
                match reaction.as_ref().filter(|r| r.event && !r.slot.is_empty()) {
                    Some(r) => {
                        let (layers, amplitude) = r.layers();
                        match &r.binding {
                            ReactionBinding::Creature(b) => b
                                .event_mesh(
                                    *motion,
                                    *frame,
                                    event_body.base(*motion),
                                    &event_body.controllers,
                                    &layers,
                                    amplitude,
                                )
                                .map_err(|e| e.to_string()),
                            ReactionBinding::Mammet(_) => {
                                Err("event reaction binding changed actor".into())
                            }
                        }
                    }
                    None => rig
                        .event_controllers_mesh_with_base(
                            *motion,
                            *frame,
                            event_body.base(*motion),
                            &event_body.controllers,
                        )
                        .map_err(|e| e.to_string()),
                },
            ),
            _ => None,
        }
    }
    pub fn native_react(
        &mut self,
        request: &asset_cache::action_effects::scheduler::ResolvedReaction,
        generation: u64,
        started: u64,
    ) -> Result<bool, String> {
        match self {
            Self::Hume(p) | Self::BoundHume(p) | Self::Companion { playback: p, .. } => {
                p.native_react(request, generation, started)
            }
            Self::Creature {
                reaction: Some(r), ..
            } => {
                if r.scene.is_none() || generation != r.slot.owner().generation || started > r.tick
                {
                    return Ok(false);
                }
                let command = asset_cache::action_effects::reactions::Playback::decode(request)?;
                let clip = r
                    .binding
                    .bank()
                    .clip(command.family)
                    .ok_or("reaction family absent from owned non-PC bank")?
                    .clone();
                if r.slot.is_empty() {
                    r.at = Some(started);
                }
                r.advance_to(started)?;
                r.slot.start(r.slot.owner(), &clip, command, ())?;
                r.dirty = true;
                Ok(true)
            }
            _ => Err(
                "native reaction motion resources for this non-PC recipient are not joined".into(),
            ),
        }
    }
    /// The race cast motion cache, for a companion's body and an alter ego
    /// on a player race's bones.
    pub fn install_cast_motions(
        &mut self,
        motions: Option<&std::sync::Arc<asset_cache::original_cast::CastMotions>>,
    ) {
        if let Self::Companion { playback, .. } = self {
            playback.install_cast_motions(motions);
        }
    }
    /// re714: the action clip cache for PC-bodied actors.
    pub fn install_action_motions(
        &mut self,
        motions: Option<&std::sync::Arc<asset_cache::action_motions::ActionMotions>>,
    ) {
        if let Self::Hume(p) | Self::BoundHume(p) | Self::Companion { playback: p, .. } = self {
            p.install_action_motions(motions);
        }
    }
    /// re714: an owned action's op 0x05 body clip. PC bodies play it from
    /// their race's clips; re717: an ordinary creature plays a monster TP
    /// move's clip from the monster skill motion cache (the effect file's
    /// own clips, then its model's), bound by its converted identity.
    pub fn play_action_motion(
        &mut self,
        request: &asset_cache::action_effects::scheduler::MotionRequest,
        file: u32,
        generation: u64,
        started: u64,
    ) -> Result<bool, String> {
        match self {
            // re830: a seated alter ego plays its TP move's clip from its own
            // rig's clips (the trust skill motion cache, by rig identity).
            Self::Companion {
                rig: Some(r),
                playback,
                ..
            } => {
                if started > r.action_tick {
                    return Ok(false);
                }
                let identity = r.rig.identity()?;
                let own = crate::npc_body::trust_skill_motions()
                    .map(|m| {
                        let model = m.model(identity);
                        model.map_or(Vec::new(), |m| m.clips(file, request.tag))
                    })
                    .and_then(|mut parts| Some((parts.pop()?, parts)));
                // A weapon skill or a job ability is the race's: its bank or
                // its movement files hold the clip, in two parts.
                let (legs, clip) = match own {
                    // The model's own clip, in the parts it keeps it in.
                    Some((clip, parts)) => (parts, clip),
                    None => {
                        let [legs, upper] = r
                            .race
                            .and_then(|race| playback.race_action_clips(race, file, request))
                            .ok_or_else(|| {
                                format!(
                                    "alter-ego clip {} absent from file {file} and its race's files",
                                    String::from_utf8_lossy(&request.tag)
                                )
                            })?;
                        (vec![legs], upper)
                    }
                };
                let step = asset_cache::action_motions::step(request)
                    .filter(|s| s.loops() != 0)
                    .ok_or("unsupported op05 clip mode (forever loop or half clip)")?;
                r.action = Some(CreatureAction {
                    clip: std::sync::Arc::new(clip),
                    legs: legs.into_iter().map(std::sync::Arc::new).collect(),
                    hold: false,
                    chained: false,
                    step,
                    started,
                    own: false,
                    until: None,
                    cut: None,
                });
                Ok(true)
            }
            Self::Hume(p) | Self::BoundHume(p) | Self::Companion { playback: p, .. } => {
                p.play_action_motion(request, file, generation, started)
            }
            Self::Creature {
                rig,
                generation: own,
                action,
                action_tick,
                special,
                mammet: None,
                fenrir,
                event_body,
                ..
            } if fenrir.as_ref().is_none_or(|f| f.age.is_none())
                && event_body.controllers.is_empty() =>
            {
                if generation != *own || started > *action_tick {
                    return Ok(false);
                }
                let motions = crate::npc_body::monster_skill_motions()
                    .ok_or("no monster skill motion cache")?;
                let identity = rig.identity()?;
                let model = motions
                    .model(identity)
                    .ok_or("no monster skill clips for this creature")?;
                let clip = model.clip(file, request.tag).ok_or_else(|| {
                    format!(
                        "action clip {} absent from file {file} and the model",
                        String::from_utf8_lossy(&request.tag)
                    )
                })?;
                let step = asset_cache::action_motions::step(request)
                    .filter(|s| s.loops() != 0)
                    .ok_or("unsupported op05 clip mode (forever loop or half clip)")?;
                *action = Some(CreatureAction {
                    clip: std::sync::Arc::new(clip.clone()),
                    legs: Vec::new(),
                    hold: false,
                    chained: false,
                    step,
                    started,
                    own: false,
                    until: None,
                    cut: None,
                });
                *special = Special::default();
                Ok(true)
            }
            _ => Err("action body clips for this non-PC actor are not joined".into()),
        }
    }
    /// Play one of the body's own routine clips over its ordinary pose (the
    /// Mog House moogle's job-change motion, `asset_cache::mog_moogle`),
    /// from host tick `started`. Only an ordinary creature body plays one;
    /// returns whether it started.
    pub fn play_own_clip(
        &mut self,
        clip: &formats::motion::Motion,
        step: asset_cache::original_states::Step,
        started: u64,
    ) -> bool {
        let Self::Creature { action, .. } = self else {
            return false;
        };
        if step.duration() == 0 {
            return false;
        }
        *action = Some(CreatureAction {
            clip: std::sync::Arc::new(clip.clone()),
            legs: Vec::new(),
            hold: false,
            chained: false,
            step,
            started,
            own: true,
            until: None,
            cut: None,
        });
        true
    }
    /// The clip just started is the readying pose of a TP move.
    pub fn mark_readying(&mut self) {
        if let Self::Creature { special, .. } = self {
            special.ready = true;
        }
    }
    /// The readied TP move resolved at host tick `at`: the readying pose
    /// ends, and a move that `landed` is acted out ([`Special`]).
    pub fn resolve_readying(&mut self, landed: bool, at: u64) {
        if let Self::Creature {
            action, special, ..
        } = self
        {
            if std::mem::take(&mut special.ready) {
                if let Some(a) = action {
                    a.cut.get_or_insert(at);
                }
            } else if action.is_some() {
                // The move's own clip is already playing.
                return;
            }
            if landed && special.strike.is_none() {
                special.landed.get_or_insert(at);
            }
        }
    }
    /// End a looping own clip (loop count 0) at host tick `now`: it blends
    /// out from where it is. A one-shot plays on to its end.
    pub fn end_own_loop(&mut self, now: u64) {
        if let Self::Creature {
            action: Some(a), ..
        } = self
        {
            if a.own && a.step.loops() == 0 && a.until.is_none() {
                a.until = Some(now.max(a.started));
            }
        }
    }
    /// Whether an own clip is playing (a one-shot not yet over, or a loop).
    pub fn own_clip_playing(&self) -> bool {
        matches!(self, Self::Creature { action: Some(a), action_tick, .. }
            if a.own && a.sample(*action_tick).is_some())
    }
    pub fn set_action_holds(&mut self, count: u32, forced: bool) {
        match self {
            Self::Hume(p) | Self::BoundHume(p) | Self::Companion { playback: p, .. } => {
                p.set_action_holds(count, forced)
            }
            Self::Creature { holds, .. } => *holds = if forced { 0 } else { count },
            Self::AuthoredBook | Self::AuthoredCrystal | Self::AuthoredFire => {}
        }
    }
    pub fn uses_alternate_hume_head(&self) -> bool {
        matches!(self, Self::Hume(p) | Self::BoundHume(p) | Self::Companion {playback:p,..} if p.head() != asset_cache::character::HumeHead::Default)
    }
    pub fn mesh(&self) -> Result<MeshData, CharacterError> {
        match self {
            Self::Creature {
                fenrir: Some(f),
                generation,
                ..
            } if f.generation == *generation && f.age.is_some() => f.binding.mesh(f.age.unwrap()),
            Self::Creature {
                rig,
                motion,
                frame,
                event_body,
                mammet,
                reaction,
                ..
            } if !event_body.controllers.is_empty() => {
                if mammet.is_some()
                    || reaction
                        .as_ref()
                        .is_some_and(|r| !r.slot.is_empty() && !r.event)
                {
                    Err(CharacterError::Invalid(
                        "Event body requires unsupported concurrent non-PC overlay composition",
                    ))
                } else {
                    // Event-owned reactions and a selected base family compose
                    // exactly as the strict cutscene pass draws them.
                    let _ = (rig, motion, frame);
                    self.creature_event_mesh()
                        .unwrap_or_else(|| Err("event body class changed".into()))
                        .map_err(|_| CharacterError::Invalid("event creature composition failed"))
                }
            }
            Self::AuthoredBook => Ok(crate::area_scene::book()),
            Self::AuthoredCrystal => Ok(crate::area_scene::crystal()),
            Self::AuthoredFire => Ok(crate::area_scene::burning_circle()),
            Self::Companion { rig: Some(r), .. } => r.posed(),
            Self::Hume(p) | Self::BoundHume(p) | Self::Companion { playback: p, .. } => p.mesh(),
            Self::Creature {
                rig,
                motion,
                frame,
                mammet,
                reaction,
                action,
                action_tick,
                fade,
                ..
            } => {
                if let Some((a, (clip_frame, weight))) = action
                    .as_ref()
                    .filter(|_| mammet.is_none())
                    .and_then(|a| a.sample(*action_tick).map(|s| (a, s)))
                {
                    rig.action_mesh(*motion, *frame, &a.layers(clip_frame), weight)
                } else if let Some(r) = reaction.as_ref().filter(|r| !r.idle_battle()) {
                    let (layers, amplitude) = r.layers();
                    match (&r.binding, mammet) {
                        (ReactionBinding::Mammet(b), Some(m)) => {
                            b.mesh(m.policy.state(), m.motion, m.frame, &layers, amplitude)
                        }
                        (ReactionBinding::Creature(b), None) => {
                            b.mesh(*motion, *frame, &layers, amplitude)
                        }
                        _ => Err(CharacterError::Invalid("reaction binding changed actor")),
                    }
                } else {
                    match (mammet, fade) {
                        (Some(m), _) => m.rig.mesh_for(m.policy.state(), m.motion, m.frame),
                        (None, Some(f)) => {
                            rig.blended_mesh((f.motion, f.frame), (*motion, *frame), f.weight())
                        }
                        (None, None) => rig.mesh(*motion, *frame),
                    }
                }
            }
        }
    }
    pub fn surface(&self) -> Result<engine::surface::MeshSurface, CharacterError> {
        match self {
            Self::AuthoredBook => Ok(crate::area_scene::book_surface()),
            Self::AuthoredCrystal => Ok(crate::area_scene::crystal_surface()),
            Self::AuthoredFire => Ok(crate::area_scene::burning_circle_surface()),
            Self::Companion { rig: Some(r), .. } => r.rig.surface(),
            Self::Hume(p) | Self::BoundHume(p) | Self::Companion { playback: p, .. } => p.surface(),
            Self::Creature { rig, mammet, .. } => match mammet {
                Some(m) => m.rig.surface(),
                None => rig.surface(),
            },
        }
    }
    pub fn visible(&self, state: &PlayState, id: u32) -> bool {
        // Out of range and faded out (a streamed actor fades at the edge).
        if !crate::play::actor_drawn(state, id) {
            return false;
        }
        if let Self::Creature {
            fenrir: Some(f),
            generation,
            ..
        } = self
        {
            if f.generation == *generation {
                if let Some(age) = fenrir_defeat_age(state, id) {
                    return f.binding.bank().alpha(age) > 0.;
                }
            }
        }
        if matches!(self, Self::Creature { .. })
            && state
                .npcs
                .iter()
                .find(|n| n.id == id)
                .is_some_and(|n| crate::npc_body::hide_defeated(id, &n.name))
            && !state.area_motion.returning(id)
            && state.area_combat.remaining(id).is_some_and(|n| n > 0)
        {
            return false;
        }
        if let Self::Companion { member, .. } = self {
            return state.party_battle.used()
                && state.career.party().is_active(*member)
                && state.party_battle.actor(*member).placed;
        }
        state.npc_visible(id)
            || (matches!(self, Self::Creature { .. })
                && state.area.is_some()
                && state.practice.is_some_and(|r| {
                    r.opponent == world_core::practice::Opponent::Area(id)
                        && r.outcome == world_core::practice::Outcome::Won
                })
                && state.area_combat.remaining(id).is_some_and(|n| n > 0))
            || (matches!(self, Self::Creature { .. })
                && id == world_core::rival::ID
                && state.rival.is_some())
            || (matches!(self, Self::Creature { .. })
                && state.area.is_some()
                && field_death_age(state, id).is_some())
    }
    /// An event may override this renderer opacity later in the same frame.
    /// re699: the PC-skeleton body whose field face timers this NPC runs
    /// (creature rigs have no face).
    pub fn face_body(&mut self) -> Option<&mut avatar::Playback> {
        match self {
            Self::Hume(p) | Self::BoundHume(p) => Some(p),
            Self::Companion { playback, .. } => Some(playback),
            Self::AuthoredBook
            | Self::AuthoredCrystal
            | Self::AuthoredFire
            | Self::Creature { .. } => None,
        }
    }
    /// The character body drawn for this actor, whose feet sound as it walks.
    pub fn walking_body(&mut self) -> Option<&mut avatar::Playback> {
        match self {
            Self::Companion { rig: Some(_), .. } => None,
            other => other.face_body(),
        }
    }
    pub fn defeat_alpha(&self, state: &PlayState, id: u32) -> Option<f32> {
        match self {
            Self::Creature {
                fenrir: Some(f),
                generation,
                ..
            } if f.generation == *generation => {
                Some(fenrir_defeat_age(state, id).map_or(1., |age| f.binding.bank().alpha(age)))
            }
            // A field monster's corpse fades out as it despawns (`kesu`),
            // in eighths as the draw-distance fade, and stays clear until it
            // respawns (a won practice round keeps the body drawn); whole
            // otherwise, so a fade cut short leaves no faded body behind.
            Self::Creature { mammet: None, .. } if state.area.is_some() => Some(
                field_defeat_age(state, id)
                    .map_or(1., |age| crate::play::fade_opacity(corpse_alpha(age))),
            ),
            _ => None,
        }
    }
    /// [`Self::update`] with the talk gesture laid over the body while it
    /// plays (`resident_talk`).
    pub fn update_talking(
        &mut self,
        state: &PlayState,
        id: u32,
        active: bool,
        dt: f32,
        gesture: Option<(
            std::sync::Arc<asset_cache::original_emote::EventRoutine>,
            f32,
        )>,
    ) -> Result<Option<MeshData>, CharacterError> {
        if let Self::Hume(p) | Self::BoundHume(p) = self {
            // The frame after the gesture draws the body without it.
            let playing = gesture.is_some() || p.event_motion_set();
            p.set_event_motion(gesture);
            return match self.update(state, id, active, dt)? {
                None if playing => match self {
                    Self::Hume(p) | Self::BoundHume(p) => p.mesh().map(Some),
                    _ => Ok(None),
                },
                mesh => Ok(mesh),
            };
        }
        let mesh = self.update(state, id, active, dt)?;
        match (gesture, &*self) {
            (
                Some((routine, ticks)),
                Self::Creature {
                    rig, motion, frame, ..
                },
            ) => rig.event_mesh(*motion, *frame, &routine, ticks).map(Some),
            _ => Ok(mesh),
        }
    }
    pub fn update(
        &mut self,
        state: &PlayState,
        id: u32,
        active: bool,
        dt: f32,
    ) -> Result<Option<MeshData>, CharacterError> {
        // These rigs expose four owned motions. Use the owned strike clip as
        // an explicit casting/windup gesture until dedicated clips are bound.
        let gesture = state
            .fountain
            .presentation_frame(id)
            .or_else(|| state.field_magic.casting(id).map(|(_, n, _)| n % 30))
            .or_else(|| state.secret_weapon.presentation_frame(id));
        // A melee swing: the host's 30-tick swing clock.
        let attack = state
            .round_for_actor(id)
            .filter(|r| r.active())
            .and_then(|r| r.enemy_swing);
        let swing = gesture.or(attack);
        match self {
            Self::AuthoredBook | Self::AuthoredCrystal | Self::AuthoredFire => Ok(None),
            Self::Companion {
                member,
                rig: Some(r),
                playback,
            } => {
                let actor = state.party_battle.actor(*member);
                let identity = r.rig.identity().ok();
                let race = r.race;
                let casting = state.party_battle.casting(*member).filter(|_| actor.hp > 0);
                r.cast.follow(casting, r.action_tick, |id| {
                    let kind = asset_cache::original_cast::kind(id);
                    crate::npc_body::trust_cast_motions()
                        .and_then(|m| m.model(identity?)?.motions(kind).cloned())
                        .or_else(|| {
                            // Its race's own; a song without its instrument.
                            let family = kind.motion_with(Some(0))?;
                            playback.race_cast(race?, family).cloned()
                        })
                });
                if actor.hp == 0 {
                    r.cast.steps.clear();
                }
                let (next, exact) = if state.party_battle.used() && actor.hp == 0 {
                    (Motion::Downed, None)
                } else if actor.swing != u16::MAX {
                    // A melee swing: the strike clip at its own rate, as a
                    // monster's ([`attack_frame`]) ...
                    (
                        Motion::Strike,
                        Some(attack_frame(
                            actor.swing,
                            r.rig.frames_per_tick(Motion::Strike)?,
                        )),
                    )
                } else if r.swinging
                    && casting.is_none()
                    && r.motion == Motion::Strike
                    && r.frame < r.rig.period(Motion::Strike)?
                    && !actor.moving
                {
                    // ... and on to its end once the swing clock stops.
                    (Motion::Strike, None)
                } else if actor.moving {
                    (Motion::Move, None)
                } else {
                    (Motion::Idle, None)
                };
                r.swinging = next == Motion::Strike && (actor.swing != u16::MAX || exact.is_none());
                // re830: a TP move's clip ends at a fall or once played;
                // while it plays the body is redrawn each tick.
                if actor.hp == 0
                    || r.action
                        .as_ref()
                        .is_some_and(|a| a.sample(r.action_tick).is_none())
                {
                    r.action = None;
                }
                if r.cast.sample(r.action_tick).is_none() {
                    r.cast.steps.clear();
                }
                let playing = r.action.is_some() || !r.cast.steps.is_empty();
                let old = (r.motion, r.frame);
                if r.motion != next {
                    r.motion = next;
                    r.frame = 0.;
                }
                let period = r.rig.period(next)?;
                if let Some(f) = exact {
                    r.frame = f.min(period);
                } else if active && dt.is_finite() && dt > 0. {
                    // re891: wall-clock seconds at the clip's own rate.
                    r.frame = advance_clip(
                        r.frame,
                        dt,
                        r.rig.frames_per_tick(next)?,
                        1.,
                        period,
                        matches!(next, Motion::Idle | Motion::Move),
                    );
                }
                if playing || old != (r.motion, r.frame) {
                    r.posed().map(Some)
                } else {
                    Ok(None)
                }
            }
            Self::Companion {
                member, playback, ..
            } => {
                let actor = state.party_battle.actor(*member);
                // The weapon is drawn and stowed with the party's
                // engagement (`combat_presence::companion_engaged`).
                playback.set_engaged(state.companion_engaged(*member));
                playback.set_face_seed(id);
                playback.set_health(world_core::health::Health {
                    hp: if state.party_battle.used() {
                        actor.hp
                    } else {
                        100
                    },
                    ..Default::default()
                });
                // re891: the drawn (tick-interpolated) position, as the PC's.
                playback.observe_position(
                    state.companion_drawn_position(*member),
                    actor.moving,
                    dt,
                );
                // A body with its race's casting routines plays them; the
                // legacy bodies keep their gesture.
                let casts = playback.follow_cast(
                    state.party_battle.casting(*member).filter(|_| actor.hp > 0),
                    state.clock.ticks(),
                );
                playback.update_action(
                    actor.moving,
                    active,
                    dt,
                    None,
                    state
                        .medicine
                        .busy(*member as u8)
                        .then(|| {
                            ((world_core::medicine::ACTIVATION
                                - state.medicine.remaining(*member as u8))
                                * 30
                                / world_core::medicine::ACTIVATION)
                                .min(29)
                        })
                        .or_else(|| {
                            (!casts)
                                .then(|| state.party_battle.casting_pose(*member))
                                .flatten()
                        })
                        .or_else(|| (actor.swing != u16::MAX).then_some(actor.swing)),
                )
            }
            Self::Hume(p) | Self::BoundHume(p) => {
                // re688: each NPC blinks on its own seeded timers.
                p.set_face_seed(id);
                let moving = state.npc_moving(id);
                if let Some(npc) = state.npcs.iter().find(|n| n.id == id) {
                    p.observe_position(state.npc_drawn_position(npc), moving, dt);
                }
                p.update_action(moving, active, dt, None, swing)
            }
            Self::Creature {
                rig,
                motion,
                frame,
                holds,
                mammet,
                reaction,
                fenrir,
                generation,
                action,
                action_tick,
                pace,
                swinging,
                special,
                fade,
                posed,
                event_body,
                ..
            } => {
                // re765: the drawn ground speed, for the move clip's rate.
                // re891: the drawn (tick-interpolated) position, as the PC's.
                if let Some(npc) = state.npcs.iter().find(|n| n.id == id) {
                    pace.observe(state.npc_drawn_position(npc), state.npc_moving(id), dt);
                }
                // re717: a TP move's body clip stops at a fall and once it
                // has played; while it plays the body is redrawn each tick.
                if downed_age(state, id).is_some()
                    || action
                        .as_ref()
                        .is_some_and(|a| a.sample(*action_tick).is_none())
                {
                    *action = None;
                    special.ready = false;
                }
                if downed_age(state, id).is_some() {
                    *special = Special::default();
                }
                let action_dirty = action.is_some();
                let mut defeat_dirty = false;
                if let Some(f) = fenrir {
                    let next = (f.generation == *generation)
                        .then(|| fenrir_defeat_age(state, id))
                        .flatten();
                    defeat_dirty = f.age != next;
                    f.age = next;
                    if let Some(age) = next {
                        return if defeat_dirty {
                            f.binding.mesh(age).map(Some)
                        } else {
                            Ok(None)
                        };
                    }
                }
                let reaction_dirty = if let Some(r) = reaction.as_mut() {
                    if active && r.scene.is_some() && !r.slot.is_empty() {
                        if let Err(error) = r.advance_to(r.tick) {
                            log::debug!("non-PC reaction service: {error}");
                            r.clear();
                        }
                    }
                    std::mem::take(&mut r.dirty)
                } else {
                    false
                };
                let downed = downed_age(state, id);
                if let Some(mammet) = mammet {
                    use asset_cache::mammet::Motion as MammetMotion;
                    let elapsed =
                        state
                            .cop_battlefields
                            .active()
                            .and_then(|(battlefield, remaining)| {
                                battlefield
                                    .opponent(id)
                                    .map(|_| battlefield.limit.saturating_sub(remaining))
                            });
                    // Keep the last selected weapon under the partial death
                    // clip after the battlefield clears; reset when alive and
                    // no longer admitted. Ledger time is saved with gameplay.
                    let changed = mammet_policy_clock(state, id)
                        .is_some_and(|clock| mammet.policy.sync(id, clock));
                    let engaged = state.round_for_actor(id).is_some_and(|r| r.active());
                    let next = if downed.is_some() {
                        MammetMotion::Downed
                    } else if swing.is_some() {
                        MammetMotion::Strike
                    } else if state.npc_moving(id) {
                        MammetMotion::Move
                    } else if engaged {
                        MammetMotion::Battle
                    } else {
                        MammetMotion::Idle
                    };
                    let next_frame = if let Some(tick) = downed {
                        f32::from(tick)
                    } else if let Some(tick) = swing {
                        f32::from(tick)
                    } else {
                        elapsed.unwrap_or(0) as f32 * 0.5
                    };
                    let dirty = reaction_dirty
                        || changed
                        || mammet.motion != next
                        || mammet.frame != next_frame;
                    mammet.motion = next;
                    mammet.frame = next_frame;
                    return if dirty {
                        if let Some(r) = reaction.as_ref() {
                            if let ReactionBinding::Mammet(binding) = &r.binding {
                                let (layers, amplitude) = r.layers();
                                binding
                                    .mesh(
                                        mammet.policy.state(),
                                        next,
                                        next_frame,
                                        &layers,
                                        amplitude,
                                    )
                                    .map(Some)
                            } else {
                                Err(CharacterError::Invalid("reaction binding changed actor"))
                            }
                        } else {
                            mammet
                                .rig
                                .mesh_for(mammet.policy.state(), next, next_frame)
                                .map(Some)
                        }
                    } else {
                        Ok(None)
                    };
                }
                let (mut next, mut exact_frame) = if let Some(elapsed) = downed {
                    // re891: the death clip at its own rate (a rarab's or
                    // a bat's `ded0` at 0.5 reaches its corpse frame by
                    // tick 100, as the client's `dead` does), then the
                    // corpse loop where the cache carries it.
                    let (motion, frame) = downed_pose(rig, elapsed)?;
                    (motion, Some(frame))
                } else if let Some(elapsed) = gesture {
                    // Authored 30-tick windup/impact cycle, independent of retail timing units.
                    (
                        Motion::Strike,
                        Some(swing_frame(elapsed, rig.period(Motion::Strike)?)),
                    )
                } else if let Some(elapsed) = attack {
                    // A melee swing plays the strike clip at the clip's own
                    // rate from the swing's first tick (the host's swing
                    // clock, so the same at any frame rate) ...
                    (
                        Motion::Strike,
                        Some(attack_frame(elapsed, rig.frames_per_tick(Motion::Strike)?)),
                    )
                } else if let Some(f) = special.strike(
                    *action_tick,
                    rig.period(Motion::Strike)?,
                    rig.frames_per_tick(Motion::Strike)?,
                ) {
                    // A TP move without a clip of its own ([`Special`]).
                    (Motion::Strike, Some(f))
                } else if *swinging
                    && *motion == Motion::Strike
                    && *frame < rig.period(Motion::Strike)?
                    && !state.npc_moving(id)
                {
                    // ... and past the host's swing window plays on to its
                    // end, on wall time, before the idle returns.
                    (Motion::Strike, None)
                } else if state.npc_moving(id) {
                    (Motion::Move, None)
                } else {
                    (Motion::Idle, None)
                };
                *swinging = next == Motion::Strike && gesture.is_none();
                // Explicit accepted action/KO clocks are forced consumers;
                // only ordinary idle/movement status replacement is deferred.
                // An event's base-motion lock (op 0xBA) keeps the motion
                // the same way.
                if (*holds > 0 || event_body.locked) && exact_frame.is_none() {
                    next = *motion;
                    exact_frame = None;
                }
                let old = (*motion, *frame);
                // A fade under way runs on; a fall ends it (the death clip
                // is not softened).
                let faded = fade.take();
                *fade = faded.and_then(|f| f.advanced(if active { dt } else { 0. }));
                if *motion != next {
                    // The old pose gives way to the new motion; a change in
                    // the middle of a fade starts from the pose being left.
                    // A paused presentation (a fade could not advance) and a
                    // body that has not shown a pose yet cut to it instead.
                    *fade = (!matches!(next, Motion::Downed | Motion::Corpse) && active && *posed)
                        .then_some(Fade {
                            motion: *motion,
                            frame: *frame,
                            age: 0.,
                        });
                    *motion = next;
                    *frame = 0.;
                } else if matches!(next, Motion::Downed | Motion::Corpse) {
                    *fade = None;
                }
                *posed = true;
                let fade_dirty = faded.is_some() || fade.is_some();
                if let Some(exact) = exact_frame {
                    *frame = exact.min(rig.period(next)?);
                } else if active && dt.is_finite() && dt > 0. {
                    let period = rig.period(next)?;
                    // re749: a roaming walk plays the move clip at the
                    // walk's share of the pursuit pace. re765: once
                    // measured, at the drawn ground speed over that pace.
                    let rate = if next == Motion::Move {
                        pace.rate(if state.roam.moving(id) {
                            world_core::area_motion::ROAM_SPEED / world_core::area_motion::SPEED
                        } else {
                            1.
                        })
                    } else {
                        1.
                    };
                    // re891: wall-clock seconds at the clip's own rate
                    // (its stored timing), never a fixed frame step.
                    *frame = advance_clip(
                        *frame,
                        dt,
                        rig.frames_per_tick(next)?,
                        rate,
                        period,
                        matches!(next, Motion::Idle | Motion::Move),
                    );
                }
                if action_dirty
                    || defeat_dirty
                    || reaction_dirty
                    || fade_dirty
                    || old != (*motion, *frame)
                {
                    self.mesh().map(Some)
                } else {
                    Ok(None)
                }
            }
        }
    }
}

/// The strike clip's frame `ticks` host ticks into the engine-authored
/// 30-tick windup/impact window (the host's swing clock, so the same at any
/// frame rate; re891: the window, not the clip's stored rate, times it).
pub(crate) fn swing_frame(ticks: u16, period: f32) -> f32 {
    f32::from(ticks) / 30. * period
}

/// A monster's melee strike clip frame `ticks` host ticks into its swing:
/// the clip at its own stored rate (`frames_per_tick`), not fitted to the
/// host's 30-tick swing window. Fitted, a rarab's 1.2 s swing played in
/// half a second. ENGINE: the host still lands the hit on swing tick 15.
pub(crate) fn attack_frame(ticks: u16, frames_per_tick: f32) -> f32 {
    f32::from(ticks) * frames_per_tick
}

/// re891: a creature clip's frame after `dt` wall-clock seconds: the clip
/// advances `frames_per_tick` (its own stored rate,
/// [`Creature::frames_per_tick`]) per 60 Hz tick of elapsed time, times
/// `rate` (the move clip's measured pace); a loop wraps at `period`, a
/// one-shot holds there. The step is seconds, never frames: a body drawn
/// at 240 fps and one drawn at 30 fps reach the same phase together. A
/// frame longer than 0.1 s (a hitch) advances 0.1 s, as the PC body does.
pub(crate) fn advance_clip(
    frame: f32,
    dt: f32,
    frames_per_tick: f32,
    rate: f32,
    period: f32,
    looping: bool,
) -> f32 {
    if !dt.is_finite() || dt <= 0. || !frames_per_tick.is_finite() || !rate.is_finite() {
        return frame;
    }
    let advanced = frame + dt.min(0.1) * 60. * frames_per_tick * rate.max(0.);
    if looping {
        advanced.rem_euclid(period.max(f32::MIN_POSITIVE))
    } else {
        advanced.min(period)
    }
}

/// None freezes a retained corpse; Some(None) resets an alive, unadmitted
/// actor. Both control query and body update use this exact distinction.
fn mammet_policy_clock(state: &PlayState, id: u32) -> Option<Option<u32>> {
    let elapsed = state
        .cop_battlefields
        .active()
        .and_then(|(battlefield, remaining)| {
            battlefield
                .opponent(id)
                .map(|_| battlefield.limit.saturating_sub(remaining))
        });
    match (downed_age(state, id), elapsed) {
        (Some(death), Some(battle)) => Some(Some(battle.saturating_sub(u32::from(death)))),
        (Some(_), None) => None,
        (None, elapsed) => Some(elapsed),
    }
}
fn mammet_control_holds_at(
    policy: &asset_cache::mammet::AuthoredPolicy,
    id: u32,
    clock: Option<Option<u32>>,
) -> u32 {
    let mut policy = policy.clone();
    if let Some(clock) = clock {
        policy.sync(id, clock);
    }
    u32::from(policy.state().holds().1)
}

#[cfg(test)]
mod tests {
    /// re891: the frame rates the clip clocks are proven at.
    const RATES: [u32; 4] = [30, 60, 144, 240];
    /// re891: frames at `hz` for `seconds` (a whole number of frames at
    /// every rate in [`RATES`]); `frame` gets (dt, wall time, host tick).
    /// The host ticks on its own 60 Hz clock, as the runtime one does.
    fn frames(hz: u32, seconds: f64, mut frame: impl FnMut(f32, f64, u64)) {
        let n = (seconds * f64::from(hz)).round() as u64;
        assert!((n as f64 / f64::from(hz) - seconds).abs() < 1e-9);
        for i in 1..=n {
            let now = i as f64 / f64::from(hz);
            frame(1. / hz as f32, now, i * 60 / u64::from(hz));
        }
    }
    /// A landed TP move without a clip of its own plays the strike clip once,
    /// from its first frame to its last.
    #[test]
    fn a_landed_special_without_its_own_clip_strikes_once() {
        let mut s = super::Special {
            landed: Some(100),
            ..Default::default()
        };
        let mut played = Vec::new();
        for now in 100..200 {
            played.extend(s.strike(now, 10., 0.5).map(|f| (now, f)));
        }
        assert_eq!(played.first(), Some(&(106, 0.)));
        assert_eq!(played.last(), Some(&(125, 9.5)));
        assert_eq!(played.len(), 20);
        assert_eq!(s, super::Special::default());
    }
    /// re891 (user report: monsters and NPCs animate too fast): an idle
    /// monster's clip reaches the same phase after N seconds at 30, 60, 144
    /// and 240 fps, and that phase is the clip's own rate times wall time
    /// (a lion's `idl0`, timing 0.25: 0.125 frames per tick), not a fixed
    /// 30 frames per second.
    #[test]
    fn an_own_looping_clip_plays_until_it_is_ended_then_blends_out() {
        let track = |constant: f32| formats::motion::Track {
            reference: 0,
            constant,
            samples: Vec::new(),
        };
        let clip = std::sync::Arc::new(formats::motion::Motion {
            tag: *b"tlk0",
            record_offset: 0,
            header_word: 0,
            frame_count: 11,
            timing: 1.,
            bones: vec![formats::motion::BoneTracks {
                bone_index: 1,
                rotation: [track(0.), track(0.), track(0.), track(1.)],
                translation: [track(0.), track(0.), track(0.)],
                scale: [track(1.), track(1.), track(1.)],
            }]
            .into(),
        });
        // A 20-tick clip, 4 ticks in and out. `Step`'s fields are the
        // cache's; a monster TP move's request builds one the same way.
        let step = |loops: u8| {
            asset_cache::action_motions::step(
                &asset_cache::action_effects::scheduler::MotionRequest {
                    at: 0,
                    actor: 0,
                    life: None,
                    swapped: false,
                    program: *b"main",
                    resource: 0,
                    tag: *b"tlk?",
                    duration: 20,
                    blend_in: 4,
                    blend_out: 4,
                    loops,
                    half: 0,
                },
            )
            .unwrap()
        };
        let mut talk = CreatureAction {
            clip: clip.clone(),
            legs: Vec::new(),
            hold: false,
            chained: false,
            step: step(0),
            started: 100,
            own: true,
            until: None,
            cut: None,
        };
        // It loops for as long as it is not ended.
        assert_eq!(talk.sample(100).unwrap().1, 0.);
        assert_eq!(talk.sample(104).unwrap().1, 1.);
        let (frame, weight) = talk.sample(100 + 20 * 50 + 10).unwrap();
        assert_eq!((frame, weight), (5., 1.));
        // Ended: it holds its frame and blends out over the blend-out.
        talk.until = Some(130);
        assert_eq!(talk.sample(129).unwrap(), (4.5, 1.));
        let (frame, weight) = talk.sample(132).unwrap();
        assert_eq!(frame, 5.);
        assert!((weight - 0.5).abs() < 1e-6);
        assert!(talk.sample(134).is_none());
        // A one-shot own clip ends by itself.
        let job = CreatureAction {
            clip,
            legs: Vec::new(),
            hold: false,
            chained: false,
            step: step(1),
            started: 100,
            own: true,
            until: None,
            cut: None,
        };
        assert!(job.sample(119).is_some());
        assert_eq!(job.sample(120).unwrap().0, 10.);
        // A readying clip gives way once its move resolves.
        let mut ready = job.clone();
        ready.cut = Some(106);
        assert_eq!(ready.sample(106).unwrap().1, 1.);
        assert!((ready.sample(110).unwrap().1 - 0.5).abs() < 1e-6);
        assert!(ready.sample(114).is_none());
        assert!(job.sample(124).is_none());
    }
    /// An alter ego's own model stands on its race's bones, so it plays that
    /// race's clip of a weapon skill (Ayame: the Hume female bank of Tachi:
    /// Enpi) and of a job ability. `FFXI_ARMORY_TEST_REGISTRY`,
    /// `FFXI_TRUST_MODELS` and `FFXI_ACTION_MOTIONS` name the built caches.
    #[test]
    fn an_alter_ego_plays_its_races_weapon_skill_clip() {
        use asset_cache::action_effects::{resource_slot, scheduler::MotionRequest};
        use formats::pc_tables::LookRace;
        let (Some(registry), Some(motions), Some(_)) = (
            std::env::var_os("FFXI_ARMORY_TEST_REGISTRY"),
            std::env::var_os("FFXI_ACTION_MOTIONS"),
            std::env::var_os("FFXI_TRUST_MODELS"),
        ) else {
            return;
        };
        let registry = std::sync::Arc::new(
            asset_cache::avatar::Registry::read(std::path::Path::new(&registry)).unwrap(),
        );
        let motions = std::sync::Arc::new(
            asset_cache::action_motions::read(std::path::Path::new(&motions)).unwrap(),
        );
        let base = avatar::Playback::owned_fixture(
            registry
                .presentation(world_core::appearance::BodyKey::HumeMale)
                .unwrap(),
            registry.clone(),
            world_core::appearance::Appearance::Default,
        );
        // Shantotto, Naji, Ayame, Curilla, Nanaa Mihgo, Iron Eater; a moogle
        // stands on no race's bones.
        for (model, race) in [
            (3000, Some(LookRace::TarutaruMale)),
            (3001, Some(LookRace::HumeMale)),
            (3004, Some(LookRace::HumeFemale)),
            (3006, Some(LookRace::ElvaanFemale)),
            (3005, Some(LookRace::Mithra)),
            (3021, Some(LookRace::Galka)),
            (3035, None),
        ] {
            let rig = crate::npc_body::trust_model(model).unwrap();
            assert_eq!(base.race_of(&rig), race, "{model}");
        }
        let rig = crate::npc_body::trust_model(3004).unwrap();
        let race = base.race_of(&rig);
        let mut body = Playback::Companion {
            member: world_core::party::Member::SanDoriaGuardian,
            playback: base,
            rig: Some(SeatRig::new(rig, race)),
        };
        body.install_action_motions(Some(&motions));
        let still = body.seat_rig_bone_frames().unwrap().unwrap();
        for (file, tag) in [
            (
                resource_slot(3, 166, LookRace::HumeFemale, true).unwrap(),
                *b"c30?",
            ),
            (4412 + 3, *b"cm0?"),
        ] {
            body.set_action_tick(100);
            let request = MotionRequest {
                at: 0,
                actor: 0,
                life: None,
                swapped: false,
                program: *b"main",
                resource: 0,
                tag,
                duration: 60,
                blend_in: 1,
                blend_out: 10,
                loops: 1,
                half: 0,
            };
            assert_eq!(body.play_action_motion(&request, file, 0, 100), Ok(true));
            body.set_action_tick(140);
            let moved = body.seat_rig_bone_frames().unwrap().unwrap();
            assert!(moved.iter().all(|m| m.is_finite()));
            assert_ne!(moved, still, "{file}");
            assert!(body.mesh().is_ok());
        }
    }
    /// An alter ego's cast plays its start clip at the clip's own length and
    /// holds it, an eight second song as a two second cure, then its release;
    /// an interrupted one gives way.
    #[test]
    fn an_alter_ego_casts_at_the_clips_own_rate() {
        use asset_cache::original_cast::{kind, CastMotions, Family, Motions};
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = std::path::Path::new(&root);
        // Joachim's own song and healing motions, Shantotto II's black magic,
        // and a player race's, which an alter ego without its own takes.
        let model = |id| {
            asset_cache::trust_cast_motions::bake(root, id, 1)
                .unwrap()
                .0
        };
        let race = CastMotions {
            entries: asset_cache::original_cast::load(root, formats::pc_tables::LookRace::Galka)
                .unwrap()
                .into_iter()
                .map(|m| (formats::pc_tables::LookRace::Galka, m))
                .collect(),
        };
        let galka = race.get(formats::pc_tables::LookRace::Galka, Family::White);
        let cases: [(u16, u16, Motions); 4] = [
            (419, 480, model(3015).motions(kind(419)).unwrap().clone()),
            (1, 120, model(3015).motions(kind(1)).unwrap().clone()),
            (144, 30, model(3110).motions(kind(144)).unwrap().clone()),
            (1, 120, galka.unwrap().clone()),
        ];
        for (spell, total, motions) in cases {
            let mut cast = super::SeatCast::default();
            let mut before: Option<([u8; 4], f32)> = None;
            let mut steady = 0;
            for t in 0..total {
                cast.follow(Some((spell, t, total)), 100 + u64::from(t), |_| {
                    Some(motions.clone())
                });
                let now = 100 + u64::from(t);
                let (step, (frame, weight)) = cast.sample(now).expect("casting");
                assert!((0. ..=1.).contains(&weight));
                assert!(motions
                    .start
                    .steps()
                    .iter()
                    .any(|s| s.family() == step.clip.tag[..3]));
                // A tick moves the clip by its own share, or starts it again.
                let rate = f32::from(step.clip.frame_count - 1) / f32::from(step.step.duration());
                if let Some((tag, at)) = before {
                    if tag == step.clip.tag && frame > at {
                        assert!(
                            (frame - at - rate).abs() < 1e-2,
                            "{spell} {t}: {at} {frame}"
                        );
                        steady += 1;
                    }
                }
                before = Some((step.clip.tag, frame));
            }
            assert!(steady > total / 2, "{spell}: {steady}");
            let end = 100 + u64::from(total);
            cast.follow(None, end, |_| Some(motions.clone()));
            let (step, (_, weight)) = cast.sample(end).expect("the release");
            assert_eq!(step.clip.tag[..3], motions.release.steps()[0].family());
            assert_eq!(weight, 1., "it takes over from the held clip");
            let mut now = end;
            while cast.sample(now).is_some() {
                now += 1;
                cast.follow(None, now, |_| Some(motions.clone()));
                assert!(now < end + 600, "{spell}: the release ends");
            }
        }
        let motions = race.entries[0].1.clone();
        let mut cast = super::SeatCast::default();
        for t in 0..30 {
            cast.follow(Some((1, t, 120)), u64::from(t), |_| Some(motions.clone()));
        }
        cast.follow(None, 30, |_| Some(motions.clone()));
        assert!(cast.sample(32).is_some());
        assert!(cast.sample(30 + super::CreatureAction::CUT).is_none());
    }
    #[test]
    fn a_change_of_motion_fades_in_smoothly_and_ends() {
        let start = super::Fade {
            motion: Motion::Strike,
            frame: 30.,
            age: 0.,
        };
        assert_eq!(start.weight(), 0.);
        // Eased: slow at both ends, half way at half time, never back.
        let mut fade = Some(start);
        let mut last = 0.;
        let mut steps = 0;
        while let Some(f) = fade {
            assert!(f.weight() >= last);
            last = f.weight();
            fade = f.advanced(1. / 60.);
            steps += 1;
        }
        assert_eq!(steps, 15, "a quarter second at 60 Hz");
        let half = super::Fade {
            age: super::Fade::SECONDS / 2.,
            ..start
        };
        assert!((half.weight() - 0.5).abs() < 1e-6);
        // A hitch advances at most 0.1 s; a bad step does not advance it.
        assert!(start.advanced(5.).is_some());
        assert_eq!(start.advanced(f32::NAN), Some(start));
    }
    #[test]
    fn idle_monster_clip_phase_is_the_same_at_every_frame_rate() {
        let (per_tick, period) = (0.25 * 0.5, 14.);
        let seconds = 5.;
        let want = (seconds as f32 * 60. * per_tick) % period;
        for hz in RATES {
            let mut frame = 0.;
            frames(hz, seconds, |dt, _, _| {
                frame = super::advance_clip(frame, dt, per_tick, 1., period, true);
            });
            assert!((frame - want).abs() < 1e-2, "{hz} fps: {frame} vs {want}");
        }
        // One second is 7.5 of its frames, a quarter of the old fixed step.
        let one = super::advance_clip(0., 0.05, per_tick, 1., 1e9, true) * 20.;
        assert!((one - 7.5).abs() < 1e-4, "{one}");
        // A hitch advances 0.1 s; a one-shot holds at its end.
        assert_eq!(super::advance_clip(0., 5., 0.5, 1., 1e9, true), 3.);
        assert_eq!(super::advance_clip(24., 0.1, 0.5, 1., 25., false), 25.);
        assert_eq!(super::advance_clip(2., f32::NAN, 0.5, 1., 25., true), 2.);
    }
    /// re891: a walking actor drawn between host ticks (re880's tick
    /// interpolation, now for every actor): its move clip, at the measured
    /// pace over the pursuit pace and capped at the PC loops' 1.5x, reaches
    /// the same phase after N seconds at every frame rate.
    #[test]
    fn walking_actor_clip_phase_is_the_same_at_every_frame_rate() {
        use crate::play::tick_lerp::Presenter;
        use world_core::area_motion::SPEED;
        const ID: u32 = 0x0100_0001;
        // A rarab's `run0` (timing 1).
        let (per_tick, seconds) = (0.5, 4.);
        for (speed, rate) in [(0.8 * SPEED, 0.8), (1.3 * SPEED, 1.3), (2.5 * SPEED, 1.5)] {
            let mut phases = Vec::new();
            for hz in RATES {
                let mut drawn = Presenter::default();
                let mut pace = super::Pace::default();
                let mut frame = 0.;
                frames(hz, seconds, |dt, now, tick| {
                    let host = glam::Vec3::new(0., 0., speed * tick as f32 / 60.);
                    drawn.observe_all(tick, glam::Vec3::ZERO, [(ID, host)], now);
                    let at = drawn.actor_position(ID, host);
                    assert!(at.distance(host) <= 2. * speed / 60. + 1e-3);
                    pace.observe(at, true, dt);
                    let r = pace.rate(1.);
                    assert!(r <= super::Pace::MAX_RATE);
                    frame = super::advance_clip(frame, dt, per_tick, r, 1e9, true);
                });
                // Unwrapped: N seconds at the measured rate, less the first
                // frames before the pace is measured.
                let want = seconds as f32 * 60. * per_tick * rate;
                assert!(
                    (frame - want).abs() < 0.03 * want,
                    "{hz} fps {speed}: {frame} vs {want}"
                );
                phases.push(frame);
            }
            let lo = phases.iter().cloned().fold(f32::MAX, f32::min);
            let hi = phases.iter().cloned().fold(f32::MIN, f32::max);
            assert!(hi - lo < 1., "{speed}: phases {phases:?}");
        }
    }
    /// re891: an attacking monster: its strike follows the host's swing
    /// clock and its idle between swings wall time, so at N seconds (mid
    /// swing, and between swings) every frame rate draws the same frame.
    /// The strike plays at its own rate: through the host's 30-tick window
    /// on the swing clock, then on wall time to the clip's end.
    #[test]
    fn attacking_monster_clip_phase_is_the_same_at_every_frame_rate() {
        use asset_cache::creature::Motion;
        // A rarab: `at00` 38 frames at timing 1, its `btl0` stance at 0.4.
        let (strike_period, strike_per_tick) = (37., 0.5);
        let (idle_period, idle_per_tick) = (11., 0.4 * 0.5);
        // The whole swing takes the clip's own 74 ticks, not the window's 30.
        assert_eq!(strike_period / strike_per_tick, 74.);
        assert_eq!(super::attack_frame(15, strike_per_tick), 7.5);
        // A swing every 180 ticks (3 s), its host window 30 ticks long.
        let swing = |tick: u64| (tick % 180 < 30).then_some((tick % 180) as u16);
        for (seconds, want) in [
            // In the window: the swing clock.
            (
                19. / 6.,
                (Motion::Strike, super::attack_frame(10, strike_per_tick)),
            ),
            // One second in, past the window: still the strike, 60 ticks in.
            (1., (Motion::Strike, 60. * strike_per_tick)),
            // 2.5 s: 76 ticks after the strike clip ended (tick 74).
            (2.5, (Motion::Idle, (76. * idle_per_tick) % idle_period)),
        ] {
            for hz in RATES {
                let (mut motion, mut frame, mut swinging) = (Motion::Idle, 0., false);
                frames(hz, seconds, |dt, _, tick| {
                    let (next, exact) = match swing(tick) {
                        Some(t) => (
                            Motion::Strike,
                            Some(super::attack_frame(t, strike_per_tick)),
                        ),
                        None if swinging && motion == Motion::Strike && frame < strike_period => {
                            (Motion::Strike, None)
                        }
                        None => (Motion::Idle, None),
                    };
                    swinging = next == Motion::Strike;
                    if motion != next {
                        motion = next;
                        frame = 0.;
                    }
                    frame = match (exact, motion) {
                        (Some(f), _) => f.min(strike_period),
                        (None, Motion::Strike) => super::advance_clip(
                            frame,
                            dt,
                            strike_per_tick,
                            1.,
                            strike_period,
                            false,
                        ),
                        (None, _) => {
                            super::advance_clip(frame, dt, idle_per_tick, 1., idle_period, true)
                        }
                    };
                });
                assert_eq!(motion, want.0, "{hz} fps at {seconds}");
                // Past the window the strike (and then the idle) count
                // whole frames: at most two 30 fps frames apart.
                let tolerance = match (motion, seconds < 0.5 || seconds > 3.) {
                    (Motion::Strike, true) => 1e-4,
                    (Motion::Strike, false) => 60. * strike_per_tick / 30. + 1e-3,
                    _ => 2. * 60. * idle_per_tick / 30. + 1e-3,
                };
                assert!(
                    (frame - want.1).abs() <= tolerance,
                    "{hz} fps at {seconds}: {frame} vs {}",
                    want.1
                );
            }
        }
    }
    /// re765: a creature's move clip plays at its drawn ground speed over
    /// the pursuit pace, measured over host steps at any frame rate; before
    /// a measurement (and once stopped) the engine's authored pace holds.
    #[test]
    fn creature_pace_follows_the_drawn_ground_speed() {
        use world_core::area_motion::{ROAM_SPEED, SPEED};
        let run = |hz: f64, speed: f32| {
            let mut pace = super::Pace::default();
            let mut p = glam::Vec3::ZERO;
            assert_eq!(pace.rate(0.5), 0.5);
            pace.observe(p, true, 1. / hz as f32);
            assert_eq!(pace.rate(0.5), 0.5);
            let (mut ticks, mut sum, mut n) = (0u64, 0., 0);
            for frame in 1..=(hz as usize * 2) {
                let due = (frame as f64 * 60. / hz).floor() as u64;
                while ticks < due {
                    ticks += 1;
                    p.z += speed / 60.;
                }
                pace.observe(p, true, 1. / hz as f32);
                if frame > hz as usize {
                    sum += pace.rate(1.);
                    n += 1;
                }
            }
            (pace, sum / n as f32)
        };
        for hz in [30., 60., 144.] {
            for speed in [ROAM_SPEED, SPEED, 2.5 * SPEED] {
                let (pace, rate) = run(hz, speed);
                let want = (speed / SPEED).min(super::Pace::MAX_RATE);
                assert!((rate / want - 1.).abs() < 0.03, "{hz} {speed} {rate}");
                assert!(pace.speed().is_some());
            }
        }
        let (mut pace, _) = run(60., SPEED);
        pace.observe(glam::Vec3::ZERO, false, 1. / 60.);
        assert_eq!(pace.rate(0.5), 0.5);
        // A placement is not movement.
        let mut pace = super::Pace::default();
        pace.observe(glam::Vec3::ZERO, true, 1. / 60.);
        pace.observe(glam::Vec3::splat(40.), true, 1. / 60.);
        assert_eq!(pace.speed(), None);
    }
    #[test]
    fn owned_action_mammet59_query_uses_current_phase_without_mutating_body_or_ordinary_busy() {
        use asset_cache::mammet::AuthoredPolicy;
        let id = 1;
        let first = 900 + (id % 3) * 180;
        let mut policy = AuthoredPolicy::default();
        policy.sync(id, Some(first - 1));
        let before = policy.clone();
        assert_eq!(
            super::mammet_control_holds_at(&policy, id, Some(Some(first))),
            1,
            "pre-body phase query must see ini59 at its exact launch, without a one-frame lag"
        );
        assert_eq!(
            policy, before,
            "read-only query cannot advance body/attachments"
        );
        assert_eq!(
            super::mammet_control_holds_at(&policy, id, Some(Some(first + 180))),
            1
        );
        assert_eq!(
            super::mammet_control_holds_at(&policy, id, Some(Some(first + 181))),
            0
        );
        policy.sync(id, Some(first));
        assert_eq!(
            policy.state().holds(),
            (2, 1),
            "source busy and extra control are distinct native counts"
        );
        assert_eq!(
            super::mammet_control_holds_at(&policy, id, None),
            1,
            "retained corpse clock freeze"
        );
        assert_eq!(
            super::mammet_control_holds_at(&policy, id, Some(None)),
            0,
            "alive actor outside admission resets controller"
        );
        for _ in 0..4 {
            assert_eq!(
                super::mammet_control_holds_at(&policy, id, Some(Some(first))),
                1
            );
        }
        assert_eq!(
            policy.state().holds(),
            (2, 1),
            "paused query cannot acquire additional holds"
        );
    }
    use super::*;
    include!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/src/npc_reaction_owned_tests.rs"
    ));
    #[test]
    fn typed_pet_markers_follow_authority_pose_and_hide_absent_dead_or_unplaced() {
        use world_core::pets::{Admission, Field, Owner};
        let mut field = Field::default();
        assert!(PetSlot::Player.model(&field).is_none());
        assert!(PetSlot::Hostile.model(&field).is_none());
        let pet = field.player_mut();
        assert!(pet
            .admit(Admission::called(Owner::Player, 2, 1, 42, 43).unwrap())
            .unwrap());
        assert!(PetSlot::Player.model(&field).is_none());
        let position = glam::Vec3::new(2., 3., 4.);
        assert!(field
            .player_mut()
            .place(42, 43, position, std::f32::consts::FRAC_PI_2));
        let model = PetSlot::Player.model(&field).unwrap();
        assert_eq!(model.transform_point3(glam::Vec3::ZERO), position);
        assert!((model.transform_vector3(glam::Vec3::Z) - glam::Vec3::X).length() < 0.0001);
        assert!(PetSlot::Hostile.model(&field).is_none());
        let bounds = PetSlot::Player.mesh().bounds().unwrap();
        assert!(bounds.min[1] >= 0. && bounds.max[1] < 0.6);
        assert!(bounds.max[2] > bounds.max[0]);
        assert_ne!(PetSlot::Player.mesh(), PetSlot::Hostile.mesh());
        field.player_mut().receive_damage(u16::MAX);
        assert!(PetSlot::Player.model(&field).is_none());
        field.player_mut().retire();
        assert!(PetSlot::Player.model(&field).is_none());
    }
    #[test]
    fn native_pet_marker_frames_follow_the_real_slot_pose_without_npc_ids() {
        let Some(output) = std::env::var_os("FFXI_VERIFY_PET_PROXY_OUTPUT") else {
            return;
        };
        use world_core::{
            area::{Actor, Binding, Definition, Role},
            pets::{Admission, Field, Owner},
        };
        let output = std::path::PathBuf::from(output);
        let parent = output.parent().unwrap().canonicalize().unwrap();
        let repo = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .canonicalize()
            .unwrap();
        assert!(
            !output.exists()
                && (parent.starts_with("/tmp") || parent.starts_with(repo.join("target")))
        );
        let owner = world_core::field_magic::ACTORS[0];
        let area = Definition::new_with_spawn(
            Binding {
                scene: 42,
                area_ordinal: 120,
                entity_slot: 6840,
                entity_source: 91,
                area_source: 92,
            },
            vec![Actor {
                id: owner,
                source_row: 29,
                name: "Yagudo Theologist".into(),
                role: Role::Hostile,
                home: glam::Vec3::new(0., 0., 2.),
                radius: 0.3,
                height: 1.,
            }],
            glam::Vec3::ZERO,
        )
        .unwrap();
        world_core::enemies::builtin()
            .unwrap()
            .validate_area(&area)
            .unwrap();
        let mut field = Field::default();
        assert!(field
            .hostile_mut()
            .admit(Admission::called(Owner::Hostile(owner), 4, 1, 42, area.identity()).unwrap())
            .unwrap());
        assert!(field
            .hostile_mut()
            .place(42, area.identity(), glam::Vec3::ZERO, 0.));
        field
            .validate(
                world_core::jobs::Career::start_campaign_encounters(
                    world_core::jobs::Job::Warrior,
                    world_core::campaign::Campaign::SanDoria,
                )
                .unwrap(),
                true,
            )
            .unwrap();
        let gpu = renderer::Headless::new().expect("pet proxy verification requires a GPU");
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let mut scene = renderer::mesh::MeshRenderer::new(&gpu.device, format);
        let mut ground = MeshData::new();
        crate::play::add_box(
            &mut ground,
            glam::Vec3::new(0., -0.05, 0.),
            glam::Vec3::new(3., 0.05, 3.),
            [0.28, 0.3, 0.28],
        );
        scene.upload(&gpu.device, &gpu.queue, &ground);
        let mut marker = renderer::mesh::MeshRenderer::new(&gpu.device, format);
        marker.upload(&gpu.device, &gpu.queue, &PetSlot::Hostile.mesh());
        std::fs::create_dir(&output).unwrap();
        for size in [(640, 480), (1280, 720)] {
            let eye = glam::Vec3::new(2., 2.5, 4.);
            let vp = renderer::perspective(0.7, size.0 as f32 / size.1 as f32, 0.05, 100.)
                * glam::Mat4::look_at_rh(eye, glam::Vec3::new(0., 0.25, 0.), glam::Vec3::Y);
            let baseline = scene.render_offscreen_with_actors(
                &gpu.device,
                &gpu.queue,
                (vp, eye),
                size,
                &mut [],
                None,
            );
            let mut projected = field;
            let model = PetSlot::Hostile.model(&projected).unwrap();
            marker.set_model(model);
            let frame = scene.render_offscreen_with_actors(
                &gpu.device,
                &gpu.queue,
                (vp, eye),
                size,
                &mut [&mut marker],
                None,
            );
            assert_ne!(frame.pixels, baseline.pixels);
            frame
                .write_png(&output.join(format!("pet-proxy-live-{}x{}.png", size.0, size.1)))
                .unwrap();
            assert!(projected
                .hostile_mut()
                .set_position(glam::Vec3::new(1.2, 0., 0.), std::f32::consts::FRAC_PI_2));
            let model = PetSlot::Hostile.model(&projected).unwrap();
            let ndc = vp.project_point3(model.transform_point3(glam::Vec3::new(0., 0.25, 0.)));
            assert!(ndc.x.abs() < 1. && ndc.y.abs() < 1. && (0. ..1.).contains(&ndc.z));
            marker.set_model(model);
            let moved = scene.render_offscreen_with_actors(
                &gpu.device,
                &gpu.queue,
                (vp, eye),
                size,
                &mut [&mut marker],
                None,
            );
            assert_ne!(moved.pixels, frame.pixels);
            moved
                .write_png(&output.join(format!("pet-proxy-moved-{}x{}.png", size.0, size.1)))
                .unwrap();
            projected.hostile_mut().receive_damage(u16::MAX);
            assert!(PetSlot::Hostile.model(&projected).is_none());
            let hidden = scene.render_offscreen_with_actors(
                &gpu.device,
                &gpu.queue,
                (vp, eye),
                size,
                &mut [],
                None,
            );
            assert_eq!(hidden.pixels, baseline.pixels);
            hidden
                .write_png(&output.join(format!("pet-proxy-hidden-{}x{}.png", size.0, size.1)))
                .unwrap();
        }
    }
    #[test]
    fn long_respawn_does_not_underflow_or_skip_the_death_animation() {
        let zhuu = world_core::nation_mission::journey::ZHUU_BUXU;
        assert_eq!(area_defeat_elapsed(zhuu, 18000), 0);
        assert_eq!(area_defeat_elapsed(zhuu, 17980), 20);
        assert_eq!(area_defeat_elapsed(zhuu, 1), 17999);
        assert_eq!(area_defeat_elapsed(0x0106e00b, 580), 20);
    }
    #[test]
    fn fenrir_defeat_age_never_reinterprets_recovery_or_other_actor_timers() {
        assert_eq!(fenrir_population_age(FENRIR, 600), Some(0));
        assert_eq!(fenrir_population_age(FENRIR, 469), Some(131));
        assert_eq!(fenrir_population_age(FENRIR, 331), Some(269));
        for remaining in [0, 1, 180, 181, 330, 601, u32::MAX] {
            assert_eq!(fenrir_population_age(FENRIR, remaining), None);
        }
        assert_eq!(fenrir_population_age(FENRIR + 1, 600), None);
    }
    /// re891: an owned monster body through the frame update itself: after
    /// N seconds its idle clip is at the same phase at 30, 60, 144 and 240
    /// fps, the phase its own stored rate gives.
    #[test]
    fn owned_creature_idle_phase_is_the_same_at_every_frame_rate() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = std::path::Path::new(&root);
        let rig = std::sync::Arc::new(Creature::load_bat(root).unwrap());
        let bytes = std::fs::read(root.join("ROM/0/126.DAT")).unwrap();
        let terrain = asset_cache::zone::terrain_mesh(&bytes).unwrap();
        let state = PlayState::new(&terrain).unwrap();
        // An actor the world neither moves, engages nor fells: idle.
        const IDLE: u32 = 0x0100_7777;
        let (per_tick, period) = (
            rig.frames_per_tick(Motion::Idle).unwrap(),
            rig.period(Motion::Idle).unwrap(),
        );
        let seconds = 5.;
        let want = (seconds as f32 * 60. * per_tick).rem_euclid(period);
        for hz in RATES {
            let mut playback = Playback::creature(rig.clone());
            frames(hz, seconds, |dt, _, _| {
                playback.update(&state, IDLE, true, dt).unwrap();
            });
            let Playback::Creature { motion, frame, .. } = &playback else {
                unreachable!()
            };
            assert_eq!(*motion, Motion::Idle);
            assert!((frame - want).abs() < 1e-2, "{hz} fps: {frame} vs {want}");
            assert_eq!(
                playback.mesh().unwrap(),
                rig.mesh(Motion::Idle, *frame).unwrap()
            );
        }
    }
    #[test]
    fn owned_creature_restored_strike_and_death_follow_authority_without_advancing_pause() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = std::path::Path::new(&root);
        let rig = std::sync::Arc::new(Creature::load_bat(root).unwrap());
        let bytes = std::fs::read(root.join("ROM/0/126.DAT")).unwrap();
        let terrain = asset_cache::zone::terrain_mesh(&bytes).unwrap();
        let mut state = PlayState::new(&terrain).unwrap();
        let mut saved = state.snapshot(456);
        let mut record = saved.rival.unwrap();
        record.phase = world_core::rival::Phase::Engaged;
        saved.rival = Some(record);
        let mut round =
            world_core::practice::Round::for_opponent(world_core::practice::Opponent::Rival, 100);
        for _ in 0..60 {
            round.tick(true);
        }
        for _ in 0..15 {
            round.tick(false);
        }
        assert_eq!(round.enemy_swing, Some(15));
        saved.practice = Some(round);
        state.restore(saved.clone(), 456).unwrap();
        let mut playback = Playback::creature(rig.clone());
        playback
            .update(&state, world_core::rival::ID, false, 0.)
            .unwrap();
        let strike = playback.mesh().unwrap();
        // Fifteen ticks into the swing at the strike clip's own rate.
        assert_eq!(
            strike,
            rig.mesh(
                Motion::Strike,
                attack_frame(15, rig.frames_per_tick(Motion::Strike).unwrap())
                    .min(rig.period(Motion::Strike).unwrap())
            )
            .unwrap()
        );
        assert!(playback
            .update(&state, world_core::rival::ID, false, 100.)
            .unwrap()
            .is_none());
        assert_eq!(playback.mesh().unwrap(), strike);
        record.phase = world_core::rival::Phase::Defeated;
        record.timer = 580;
        saved.rival = Some(record);
        saved.practice = None;
        state.restore(saved.clone(), 456).unwrap();
        playback
            .update(&state, world_core::rival::ID, false, 0.)
            .unwrap();
        assert_eq!(
            playback.mesh().unwrap(),
            // re891: twenty ticks into the fall at `ded0`'s own rate.
            {
                let (motion, frame) = downed_pose(&rig, 20).unwrap();
                rig.mesh(motion, frame).unwrap()
            }
        );
        assert!(!state.npc_visible(world_core::rival::ID));
        assert!(playback.visible(&state, world_core::rival::ID));
        assert!(state.rival.unwrap().record.body().is_none());
        let mut fresh = Playback::creature(rig.clone());
        fresh
            .update(&state, world_core::rival::ID, false, 0.)
            .unwrap();
        assert_eq!(playback.mesh().unwrap(), fresh.mesh().unwrap());
        record.timer = 1;
        saved.rival = Some(record);
        state.restore(saved.clone(), 456).unwrap();
        playback
            .update(&state, world_core::rival::ID, false, 0.)
            .unwrap();
        assert_eq!(playback.mesh().unwrap(), {
            // 599 ticks after the fall: the death clip's last frame, or the
            // corpse loop where the rig carries it.
            let (motion, frame) = downed_pose(&rig, 599).unwrap();
            rig.mesh(motion, frame.min(rig.period(motion).unwrap()))
                .unwrap()
        });
        record.phase = world_core::rival::Phase::Patrol;
        record.timer = 0;
        saved.rival = Some(record);
        state.restore(saved.clone(), 456).unwrap();
        playback
            .update(&state, world_core::rival::ID, false, 0.)
            .unwrap();
        assert_eq!(
            playback.mesh().unwrap(),
            rig.mesh(Motion::Idle, 0.).unwrap()
        );
    }
}
