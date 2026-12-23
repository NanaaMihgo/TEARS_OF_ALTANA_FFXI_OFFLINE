//! Bounded numeric action scheduler. The cache retains all branches; accepted
//! presentation inputs select them once, without rerolling on render or Continue.
//! Task-local stacks and deterministic randomness are offline adaptations.
use super::holds;
use crate::original_emote_particle::{ActionCommand, ActionOp, Launch, Schedule};
use std::collections::BTreeMap;
pub mod canonical;

const MAX_PROGRAMS: usize = 256;
const MAX_COMMANDS: usize = 16384;
const MAX_STEPS: usize = 65536;
const MAX_TASKS: usize = 1024;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Value {
    Signed(i32),
    Unsigned(u32),
    Float(f32),
}
impl Default for Value {
    fn default() -> Self {
        Self::Signed(0)
    }
}
impl Value {
    fn signed(self) -> Result<i32, String> {
        match self {
            Self::Signed(v) => Ok(v),
            Self::Unsigned(v) => Ok(v as i32),
            Self::Float(v) if v.is_finite() && (-2147483648.0..2147483648.0).contains(&v) => {
                Ok(v as i32)
            }
            _ => Err("numeric conversion outside signed32".into()),
        }
    }
    fn unsigned(self) -> Result<u32, String> {
        match self {
            Self::Signed(v) => Ok(v as u32),
            Self::Unsigned(v) => Ok(v),
            // Both native integer getters share signed float truncation and
            // return its low32bits; unsigned reads must not saturate negatives.
            Self::Float(v) if v.is_finite() && (-2147483648.0..2147483648.0).contains(&v) => {
                Ok((v as i32) as u32)
            }
            _ => Err("numeric conversion outside unsigned32".into()),
        }
    }
    fn float(self) -> f32 {
        match self {
            Self::Signed(v) => v as f32,
            Self::Unsigned(v) => v as f32,
            Self::Float(v) => v,
        }
    }
    fn valid(self) -> bool {
        !matches!(self, Self::Float(v) if !v.is_finite())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Instruction {
    pub opcode: u8,
    pub delay: i16,
    pub duration: u16,
    /// Source words beginning at command+8, excluding header and timing word.
    pub args: Vec<u32>,
    /// Resolved program, generator, or wave according to opcode.
    pub link: Option<u32>,
    pub issue: Option<String>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Program {
    pub name: [u8; 4],
    pub resource: u16,
    pub commands: Vec<Instruction>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct ProgramSet {
    pub entry: u16,
    pub programs: Vec<Program>,
    pub installed_content: u32,
}

/// Explicit actor presentation resources. File IDs are local to this baked
/// ProgramSet; the producer admits only resources belonging to this actor.
#[derive(Clone, Debug, PartialEq)]
pub struct Invocation {
    pub resources: Vec<u16>,
    pub ranged_class: Option<i8>,
    /// None means unknown; callers must not guess the native flag's meaning.
    pub selection_suppressed: Option<bool>,
}
/// The native mode transform; no arbitrary instrument or other race fallback.
pub fn ranged_name(release: bool, mode: u32, class: i8) -> Option<[u8; 4]> {
    let class = match mode {
        1 if class < 0 => return None,
        1 => {
            if class > 2 {
                0
            } else {
                class
            }
        }
        2 => {
            if class == 11 {
                11
            } else {
                10
            }
        }
        _ if class < 0 => return None,
        _ => class,
    };
    if class > 99 {
        return None;
    }
    Some([
        b'l',
        if release { b's' } else { b'c' },
        b'0' + class as u8 / 10,
        b'0' + class as u8 % 10,
    ])
}
/// Native reaction predicates supplied independently of gameplay meanings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReactionActor {
    pub state_backed: bool,
    pub suppressed: bool,
    pub excluded: bool,
    pub alternate: bool,
}
/// Recovered numeric presentation predicates. These are intentionally not
/// inferred from host HP/status enums whose native meanings are unproven.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NativeReactionState {
    pub state_backed: bool,
    pub state_code: u16,
    pub suppression_byte: u8,
    /// Separate actor-local59 counter. Not the1F/20/56 busy counter.
    pub extra_control_holds: u32,
    pub busy_holds: u32,
    pub motion_suppressed: bool,
    pub one_shot_finished: bool,
    pub alternate: bool,
}
impl NativeReactionState {
    pub fn actor(self) -> ReactionActor {
        ReactionActor {
            state_backed: self.state_backed,
            suppressed: self.suppression_byte != 0,
            excluded: (self.state_backed && matches!(self.state_code, 2 | 3))
                || matches!(self.state_code, 5 | 85)
                || self.extra_control_holds != 0
                || (self.motion_suppressed && !self.one_shot_finished),
            alternate: self.alternate,
        }
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct ReactionRequest {
    pub at: u16,
    pub recipient: u32,
    pub other: u32,
    pub recipient_life: Option<holds::ActorHandle>,
    pub other_life: Option<holds::ActorHandle>,
    /// Evaluation-time snapshot for isolated callers. Live adapters must
    /// replace it with current generation-bound dispatch-time predicates.
    pub actor: Option<ReactionActor>,
    /// Retained effectB low2 bits. Missing retained host data stays unknown;
    /// no action context supplies native category1.
    pub category: Option<u8>,
    pub slot: u8,
    pub authored_duration: u16,
    /// Amplitude,rate,low signed loop byte,float blend-in/out,direction,
    /// optional unused word. Preserve native fields; do not reinterpret D.
    pub fields: Vec<u32>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct ResolvedReaction {
    pub family: [u8; 4],
    pub slot: u8,
    pub authored_duration: u16,
    pub fields: Vec<u32>,
}
impl ReactionRequest {
    /// Forward the native request once a real motion adapter supplies its
    /// facing dot. Zero-dot automatic direction takes back; forced modes do
    /// not depend on an invented world/model forward axis.
    pub fn resolve(&self, front_dot: Option<f32>) -> Result<Option<ResolvedReaction>, String> {
        let actor = self
            .actor
            .ok_or("reaction actor state/exclusion predicates unavailable")?;
        if actor.suppressed || actor.excluded {
            return Ok(None);
        }
        let category = if actor.state_backed {
            self.category
                .ok_or("retained effectB reaction strength unavailable")?
        } else {
            3
        };
        if category == 0 {
            return Ok(None);
        }
        let multiplier = match category.min(3) {
            1 => 0.25,
            2 => 0.5,
            _ => 1.,
        };
        if self.fields.len() < 6
            || [0, 1, 3, 4]
                .into_iter()
                .any(|i| !f32::from_bits(self.fields[i]).is_finite())
        {
            return Err("invalid native reaction playback fields".into());
        }
        let front = match self.fields[5] {
            0 if actor.alternate => true,
            0 => {
                front_dot
                    .filter(|v| v.is_finite())
                    .ok_or("automatic reaction facing unavailable")?
                    > 0.
            }
            2 => false,
            _ => true,
        };
        let family = match (front, actor.alternate) {
            (true, false) => *b"dfi?",
            (false, false) => *b"dbi?",
            (true, true) => *b"dfm?",
            (false, true) => *b"dbm?",
        };
        let mut fields = self.fields.clone();
        fields[0] = (f32::from_bits(fields[0]) * multiplier).to_bits();
        Ok(Some(ResolvedReaction {
            family,
            slot: self.slot,
            authored_duration: self.authored_duration,
            fields,
        }))
    }
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Actor {
    /// Presentation entity identity; high-byte tests remain distinct after09.
    pub entity: u32,
    /// Explicit host joins for3A..3E. Missing joins diagnose when read.
    pub predicates: [Option<Value>; 5],
    pub state: Option<holds::ActorHandle>,
    pub invocation: Option<Invocation>,
    pub reaction: Option<ReactionActor>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Target {
    pub actor: Actor,
    pub variables: BTreeMap<u32, Value>,
}
/// One already-normalized retained presentation result. Multiple entries may
/// point to the same endpoint; authoritative receipt grouping is a separate
/// producer responsibility.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RetainedResult {
    pub target: usize,
    pub variables: BTreeMap<u32, Value>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Context {
    pub category: u32,
    pub header: [u32; 4],
    pub source: Actor,
    pub targets: Vec<Target>,
    /// Explicit normalized results, or None for the legacy one-per-target
    /// projection. An explicitly empty retained census has no results.
    pub results: Option<Vec<RetainedResult>>,
    pub enabled_content: u32,
    pub seed: u64,
    pub retained: bool,
    pub current_target: Option<Actor>,
    pub scheduler_speed: f32,
    /// Diagnostic trace only: retain proxy commands and originating tasks.
    /// The live renderer does not consume this trace and must leave it false.
    pub trace_target_proxies: bool,
    /// An event actor's mixed root: its 07/08/28 body hold/reset steps are
    /// serviced by the named-motion runtime, so this scheduler passes them.
    /// Gameplay callers leave it false and those ops stay refusals.
    pub body_steps_owned: bool,
    /// Battle hand-off (re704, SPEC-battle-fx): an op 0x09 child runs on the
    /// other actor, whose own resources the client searches by name, and a
    /// battle routine leaves it (and the system `dada`) unlinked. With this
    /// set such an unlinked op 0x03/0x09 child is not run here; it is
    /// recorded in `Evaluation::handoffs` for the caller to start from that
    /// actor's own routine. Every other caller leaves it false.
    pub swap_handoffs: bool,
    /// Field play's gameplay and battle routines record a weapon trail (op
    /// 0x2C) in `Evaluation::trails`, and pass over the other steps that
    /// only move, tint or hide an actor and are not presented (`actor_only`)
    /// with a diagnostic. Without it such a step ends its task there, and
    /// the particles and sounds after it are lost. Event callers leave it
    /// false.
    pub skip_unpresented_2c: bool,
}
impl Default for Context {
    fn default() -> Self {
        Self {
            category: 0,
            header: [0; 4],
            source: Actor::default(),
            targets: Vec::new(),
            results: None,
            enabled_content: 0,
            seed: 0,
            retained: true,
            current_target: None,
            scheduler_speed: 1.,
            trace_target_proxies: false,
            body_steps_owned: false,
            swap_handoffs: false,
            skip_unpresented_2c: false,
        }
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Track {
    pub swapped: bool,
    pub target: usize,
    pub schedule: Schedule,
    pub commands: Vec<ActionCommand>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sound {
    pub at: u16,
    pub wave: u32,
    pub swapped: bool,
    pub target: usize,
    pub anchor: SoundAnchor,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SoundAnchor {
    SchedulerSource,
    SchedulerTarget,
    ///53's nearest original-action target selector. The audio adapter needs
    /// retained accepted positions to resolve it; never substitute the player.
    NearestRetainedTarget,
    /// 60's type-0x3D sound with no spatial source (the same placement the
    /// scene path gives 60, `SoundPlacement::NonSpatial`).
    NonSpatial,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dispatch {
    pub at: u16,
    pub name: [u8; 4],
    pub resource: u16,
    pub swapped: bool,
    pub target: usize,
}
/// Immediate75 request; its source and native status must be resolved by the
/// actual actor consumer before any concrete mesh can change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VisibilityRequest {
    pub at: u16,
    pub source: u32,
    pub source_life: Option<holds::ActorHandle>,
    pub tag: u8,
    pub hide: bool,
    pub status_filter: i16,
}
/// Ordered diagnostic events. `owner` is the evaluator's actual task ID,
/// scoped to this evaluation; callers must pair it with their own instance ID.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProxyTrace {
    pub at: u16,
    pub owner: u16,
    pub target: usize,
    pub swapped: bool,
    pub actor: Option<holds::ActorHandle>,
    pub kind: ProxyTraceKind,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProxyTraceKind {
    Capture,
    Restore,
    Launch {
        generator: u16,
    },
    /// Raw independent actor-color request. This trace does not apply color.
    ColorDrive {
        color: u32,
        parameter: u32,
        duration: i16,
    },
}
/// A raw endpoint captured at dispatch; proxy IDs are scoped to one evaluation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Endpoint {
    Actor(Option<holds::ActorHandle>),
    Proxy {
        serial: u32,
        actual: Option<holds::ActorHandle>,
    },
}
impl Endpoint {
    fn actual(self) -> Self {
        match self {
            Self::Actor(_) => self,
            Self::Proxy { actual, .. } => Self::Actor(actual),
        }
    }
}
/// Dispatch-order events for a live adapter. Instruction links are already
/// resolved by this program set. No event manufactures generator affinity.
#[derive(Clone, Debug, PartialEq)]
pub struct Operation {
    pub at: u16,
    pub task: u16,
    pub source: Endpoint,
    pub target: Endpoint,
    /// Fixed admitted scheduler multiplier for this evaluation.
    pub scheduler_speed: f32,
    pub kind: OperationKind,
}
#[derive(Clone, Debug, PartialEq)]
pub enum OperationKind {
    Begin {
        parent: Option<u16>,
        opcode: u8,
        program: u16,
    },
    Command(Instruction),
    /// `follow`: mode1 (22/23) follows later root translation; mode0
    /// (15/16) is frozen at capture (SPEC-fire-target-proxy-color-distortion).
    Captured {
        serial: u32,
        source: bool,
        follow: bool,
    },
    RestoredTarget,
    RestoredSource,
    PrimaryResult(PrimaryResult),
    End,
    Abort,
}
/// A retained result presentation request, not an authoritative action.
/// Missing message/parameter fields remain absent from `variables`.
#[derive(Clone, Debug, PartialEq)]
pub struct PrimaryResult {
    pub at: u16,
    pub task: u16,
    pub context: u16,
    pub record: u8,
    pub previous_ordinal: u16,
    pub next_ordinal: u16,
    pub category: u32,
    pub header: [u32; 4],
    pub source: Actor,
    pub recipient: Option<Actor>,
    pub variables: BTreeMap<u32, Value>,
}
#[derive(Clone, Debug, Default)]
struct PrimaryState {
    processed: u64,
    next: u16,
    previous: u16,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Evaluation {
    pub tracks: Vec<Track>,
    pub sounds: Vec<Sound>,
    /// Named children selected by accepted guards, including ones whose other
    /// presentation consumers are not implemented yet. Useful owned-byte proof.
    pub calls: Vec<Dispatch>,
    /// Unlinked op 0x03/0x09 children handed off (`Context::swap_handoffs`):
    /// `swapped` is the child's actor orientation (0x09 flips it), `name`
    /// its routine.
    pub handoffs: Vec<Dispatch>,
    pub diagnostics: Vec<String>,
    pub holds: Vec<holds::Event>,
    pub reactions: Vec<ReactionRequest>,
    pub visibility: Vec<VisibilityRequest>,
    pub proxy_trace: Vec<ProxyTrace>,
    pub primary_results: Vec<PrimaryResult>,
    /// Opt-in uncoalesced dispatch stream, not sorted by resource or name.
    pub operations: Vec<Operation>,
    /// 2E/2F source actor control counters (SPEC-shadow152-model-init-closure).
    pub counters: Vec<CounterRequest>,
    /// 79 ordinary motion-family selector changes for the source actor.
    pub families: Vec<FamilyRequest>,
    /// re714: op 0x05 clip requests on the running task's own actor, in
    /// dispatch order. Recorded data only; a live caller plays them.
    pub motions: Vec<MotionRequest>,
    /// op 0x2C weapon trails of the running task's own actor, in dispatch
    /// order (`trail`); recorded only with `skip_unpresented_2c`.
    pub trails: Vec<TrailRequest>,
    /// 3F transitions of matching active generator work into a replacement.
    pub transitions: Vec<TransitionRequest>,
    /// 85: named routines stopped on the task's actor pair. Instances in
    /// this evaluation are destroyed here; a caller stops its own running
    /// instances (another action's aura or cast loop) by these.
    pub stops: Vec<RoutineStop>,
    /// A3: weapon/attachment slot hide or show on the task's own actor.
    pub slots: Vec<SlotRequest>,
    /// BA: base-motion lock or unlock on the task's own actor.
    pub locks: Vec<MotionLock>,
    /// B0: stop the live type-6 objects built from a named chunk.
    pub object_stops: Vec<ObjectStop>,
    /// 5E: knock the other actor back or pull it in.
    pub knockbacks: Vec<KnockbackRequest>,
}
/// 85: stop every running instance of routine `name` on this actor pair.
/// `stopped` counts the instances this evaluation destroyed itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RoutineStop {
    pub at: u16,
    pub name: [u8; 4],
    pub source: u32,
    pub target: u32,
    pub stopped: u16,
}
/// A3: hide (or show) attachment slot `wep<slot>` of `actor`. This is the
/// routine's own hide reason, separate from op 0x75's (the slot is hidden
/// while either holds).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SlotRequest {
    pub at: u16,
    pub actor: u32,
    pub life: Option<holds::ActorHandle>,
    pub slot: u8,
    pub hide: bool,
}
/// BA: while `locked`, movement does not replace the clip `actor` plays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MotionLock {
    pub at: u16,
    pub actor: u32,
    pub life: Option<holds::ActorHandle>,
    pub locked: bool,
}
/// B0: stop the live objects of the type-6 chunk `name` (the engine has no
/// type-6 objects; the request is kept for diagnostics).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ObjectStop {
    pub at: u16,
    pub name: [u8; 4],
}
/// 5E: push `target` away from `source` (or pull it in). `push` is the
/// explicit form's values; `None` takes the action's knockback level for
/// this target, which the caller supplies ([`super::knockback::Push::level`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KnockbackRequest {
    pub at: u16,
    pub source: u32,
    pub target: u32,
    pub source_life: Option<holds::ActorHandle>,
    pub target_life: Option<holds::ActorHandle>,
    pub pull: bool,
    pub push: Option<super::knockback::Push>,
}
/// Which locomotion family a family select sets: 8C idle, A5 walk, A4 run,
/// 79 battle stance.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FamilySlot {
    Idle,
    Walk,
    Run,
    Battle,
}
impl FamilySlot {
    /// The slot an opcode selects.
    pub fn of(opcode: u8) -> Option<Self> {
        Some(match opcode {
            0x8c => Self::Idle,
            0xa5 => Self::Walk,
            0xa4 => Self::Run,
            0x79 => Self::Battle,
            _ => return None,
        })
    }
    /// The client's family name for variant 0..3 (`idl`/`1dl`/`2dl`/`3dl`
    /// and so on: the variant's digit replaces the first letter), padded
    /// with a space; `None` past 3.
    pub fn family(self, variant: u32) -> Option<[u8; 4]> {
        let base = match self {
            Self::Idle => *b"idl ",
            Self::Walk => *b"wlk ",
            Self::Run => *b"run ",
            Self::Battle => *b"btl ",
        };
        match variant {
            0 => Some(base),
            1..=3 => Some([b'0' + variant as u8, base[1], base[2], b' ']),
            _ => None,
        }
    }
}
/// 3F: transfer existing `from` generator work (exact source/target scope)
/// into the `to` program. With no matching active work it transfers nothing;
/// the consumer must prove that registry condition, never assume it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TransitionRequest {
    pub at: u16,
    pub owner: u16,
    pub source: u32,
    pub target: u32,
    pub from: [u8; 4],
    pub to: [u8; 4],
    /// The scheduler track (by `swapped` and target index) the caller's
    /// work occupies, and how many of that track's commands due at `at`
    /// precede this 3F in authored order.
    pub swapped: bool,
    pub track_target: usize,
    pub after: u16,
    /// Resolved (FROM, TO) generator indices; `None` when the resolver could
    /// not build both as cached generators.
    pub generators: Option<(u16, u16)>,
}
/// Pack the resolved 3F FROM and TO generator indices into one link word.
pub fn transition_link(from: u16, to: u16) -> u32 {
    u32::from(from) | (u32::from(to) << 16)
}
/// The (FROM, TO) generator indices of a 3F link word.
pub fn transition_generators(link: u32) -> (u16, u16) {
    (link as u16, (link >> 16) as u16)
}
/// One owned timed contribution to a source actor's signed control counter.
/// 2E (`counter` 0) and 2F (`counter` 1) are distinct counters, separate from
/// state busy and the 07/59 local control. The contribution is released once
/// when `remaining` becomes strictly negative or its owner is destroyed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CounterRequest {
    pub at: u16,
    pub owner: u16,
    pub actor: u32,
    pub life: Option<holds::ActorHandle>,
    pub counter: u8,
    pub remaining: f32,
}
/// 79, 8C, A4, A5: the source's ordinary locomotion family for later pose
/// choice (`slot`: battle stance, idle, run, walk). It installs no clip and
/// changes no gameplay state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FamilyRequest {
    pub at: u16,
    pub actor: u32,
    pub life: Option<holds::ActorHandle>,
    pub family: [u8; 4],
    pub slot: FamilySlot,
}
/// One op 0x2C weapon trail: its record's name, the step's duration and its
/// words (`trail::Run::new`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TrailRequest {
    pub at: u16,
    pub actor: u32,
    pub life: Option<holds::ActorHandle>,
    /// The type-0x54 record's name; its last character matches any.
    pub tag: [u8; 4],
    pub duration: u16,
    pub args: [u32; super::trail::WORDS],
}

/// re714 (SPEC-motion-blend §2.1): one op 0x05 "play clip family" on the
/// actor the task runs on (the source, or the target after an op 0x09
/// swap). `tag` is the 4-char request (`xxx?` takes every part found);
/// `duration` the stretch D, `blend_in`/`blend_out` and `loops` (0 =
/// forever) the command's words 6 and 7, `half` its half mode. `resource`
/// is the requesting program's resource (0 = the action's own file).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MotionRequest {
    pub at: u16,
    pub actor: u32,
    pub life: Option<holds::ActorHandle>,
    pub swapped: bool,
    pub program: [u8; 4],
    pub resource: u16,
    pub tag: [u8; 4],
    pub duration: u16,
    pub blend_in: u16,
    pub blend_out: u16,
    pub loops: u8,
    pub half: u8,
}
impl MotionRequest {
    /// The op 0x05 words of an instruction (`args` begin at word 2).
    pub fn decode(i: &Instruction) -> Option<([u8; 4], u16, u16, u16, u8, u8)> {
        if i.opcode != 5 || i.args.len() < 6 || i.args[4] >> 16 != 0 {
            return None;
        }
        let tag = i.args[0].to_le_bytes();
        let packed = i.args[5];
        Some((
            tag,
            i.duration,
            i.args[4] as u16,
            packed as u16,
            ((packed >> 16) & 0x7f) as u8,
            (packed >> 28) as u8,
        ))
    }
    /// The clip family (first three characters of the tag).
    pub fn family(&self) -> [u8; 3] {
        [self.tag[0], self.tag[1], self.tag[2]]
    }
}

#[derive(Clone)]
struct Task {
    id: usize,
    program: usize,
    pc: usize,
    at: u32,
    swapped: bool,
    target: usize,
    raw_source: Endpoint,
    raw_target: Endpoint,
    scheduler_speed: f32,
    /// Index of the separately owned retained-context cursor.
    result_context: usize,
    locals: [Value; 16],
    stack: Vec<Value>,
    loop_start: Option<usize>,
    /// First continuation is dispatched recursively by the native conditional.
    suppress_delay: bool,
}
#[derive(Default)]
struct Control {
    alive: bool,
    own_done: bool,
    clone_parent: Option<usize>,
    clones: Vec<usize>,
    waiting_parent: Option<(usize, u32)>,
    suspended: u16,
    paused_at: u32,
    shift: u32,
    not_before: u32,
    program: Option<usize>,
}
#[derive(Default)]
struct Registry {
    nodes: Vec<Control>,
    diagnostics: Vec<String>,
    holds: Vec<holds::Event>,
}
impl Registry {
    fn add(
        &mut self,
        clone_parent: Option<usize>,
        waiting_parent: Option<(usize, u32)>,
    ) -> Result<usize, String> {
        if self.nodes.len() >= MAX_TASKS {
            return Err("scheduler task bound exceeded".into());
        }
        let id = self.nodes.len();
        let suspended = clone_parent.map_or(0, |p| self.nodes[p].suspended);
        let paused_at = clone_parent.map_or(0, |p| self.nodes[p].paused_at);
        let program = clone_parent.and_then(|p| self.nodes[p].program);
        self.nodes.push(Control {
            alive: true,
            clone_parent,
            waiting_parent,
            suspended,
            paused_at,
            program,
            ..Default::default()
        });
        if let Some(parent) = clone_parent {
            self.nodes[parent].clones.push(id);
        }
        Ok(id)
    }
    fn tree(&self, id: usize) -> Vec<usize> {
        let mut out = Vec::new();
        let mut todo = vec![id];
        while let Some(id) = todo.pop() {
            if self.nodes[id].alive {
                out.push(id);
                todo.extend(self.nodes[id].clones.iter().copied());
            }
        }
        out
    }
    fn suspend(&mut self, id: usize, now: u32) -> Result<(), String> {
        let tree = self.tree(id);
        if tree.iter().any(|id| self.nodes[*id].suspended == u16::MAX) {
            return Err("scheduler suspension count overflow".into());
        }
        for id in tree {
            let n = &mut self.nodes[id];
            if n.suspended == 0 {
                n.paused_at = now;
            }
            n.suspended += 1;
            self.holds.push(holds::Event {
                at: now,
                owner: id as u16,
                kind: holds::Kind::Suspend,
            });
        }
        Ok(())
    }
    fn release(&mut self, id: usize, now: u32) {
        for id in self.tree(id) {
            let n = &mut self.nodes[id];
            if n.suspended > 0 {
                n.suspended -= 1;
                self.holds.push(holds::Event {
                    at: now,
                    owner: id as u16,
                    kind: holds::Kind::Resume,
                });
                if n.suspended == 0 {
                    n.shift = n.shift.saturating_add(now.saturating_sub(n.paused_at));
                }
            }
        }
    }
    fn ready(&self, t: &Task) -> Option<u32> {
        let n = &self.nodes[t.id];
        (n.alive && n.suspended == 0).then(|| t.at.saturating_add(n.shift).max(n.not_before))
    }
    fn finish(&mut self, id: usize, now: u32) {
        if !self.nodes[id].alive {
            return;
        }
        self.nodes[id].own_done = true;
        // A conditional body's timeline may outlive the invoking instruction
        // stream. Keep its structural owner until that work drains; explicit
        // destruction below instead retires the whole registered clone tree.
        if self.nodes[id].clones.iter().any(|c| self.nodes[*c].alive) {
            return;
        }
        self.nodes[id].alive = false;
        self.holds.push(holds::Event {
            at: now,
            owner: id as u16,
            kind: holds::Kind::Destroy,
        });
        if let Some((parent, start)) = self.nodes[id].waiting_parent.take() {
            if self.nodes[parent].alive {
                self.release(parent, now);
                if now == start {
                    self.diagnostics.push("3B child retired during its initial update; empty-child ordering is unverified, caller yields to next manager pass".into());
                }
            }
        }
        if let Some(parent) = self.nodes[id].clone_parent.take() {
            self.nodes[parent].clones.retain(|c| *c != id);
            if self.nodes[parent].alive && self.nodes[parent].own_done {
                self.finish(parent, now);
            }
        }
        for node in &mut self.nodes {
            if node.waiting_parent.is_some_and(|(p, _)| p == id) {
                node.waiting_parent = None;
            }
        }
    }
    fn destroy(&mut self, id: usize, now: u32) {
        let tree = self.tree(id);
        let mut parents = Vec::new();
        for id in &tree {
            self.nodes[*id].alive = false;
            self.nodes[*id].own_done = true;
            self.holds.push(holds::Event {
                at: now,
                owner: *id as u16,
                kind: holds::Kind::Destroy,
            });
        }
        for &id in tree.iter().rev() {
            if let Some((parent, _)) = self.nodes[id].waiting_parent.take() {
                if self.nodes[parent].alive {
                    self.release(parent, now);
                }
            }
            if let Some(parent) = self.nodes[id].clone_parent.take() {
                self.nodes[parent].clones.retain(|c| *c != id);
                parents.push(parent);
            }
        }
        for node in &mut self.nodes {
            if node.waiting_parent.is_some_and(|(p, _)| tree.contains(&p)) {
                node.waiting_parent = None;
            }
        }
        for parent in parents {
            if self.nodes[parent].alive && self.nodes[parent].own_done {
                self.finish(parent, now);
            }
        }
    }
}
fn random(state: &mut u64) -> u32 {
    *state = state.wrapping_add(0x9e3779b97f4a7c15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
    (z ^ (z >> 31)) as u32
}
fn result_count(c: &Context) -> usize {
    c.results.as_ref().map_or(c.targets.len(), Vec::len)
}
fn result_variables(c: &Context, cursor: usize) -> Option<&BTreeMap<u32, Value>> {
    let last = result_count(c).checked_sub(1)?;
    let index = cursor.min(last);
    match &c.results {
        Some(results) => results.get(index).map(|r| &r.variables),
        None => c.targets.get(index).map(|r| &r.variables),
    }
}
fn result_target(c: &Context, index: usize) -> Option<usize> {
    match &c.results {
        Some(results) => results.get(index).map(|r| r.target),
        None => (index < c.targets.len()).then_some(index),
    }
}
fn consume_primary(c: &Context, state: &mut PrimaryState, task: &Task) -> Option<PrimaryResult> {
    if !c.retained {
        return None;
    }
    let index = (!state.processed).trailing_zeros() as usize;
    if index >= 64 || index >= result_count(c) {
        return None;
    }
    let target = result_target(c, index)?;
    state.previous = state.next;
    state.next += 1;
    let result = PrimaryResult {
        at: task.at as u16,
        task: task.id as u16,
        context: task.result_context as u16,
        record: index as u8,
        previous_ordinal: state.previous,
        next_ordinal: state.next,
        category: c.category,
        header: c.header,
        source: c.source.clone(),
        recipient: c.targets.get(target).map(|t| t.actor.clone()),
        variables: result_variables(c, index).cloned().unwrap_or_default(),
    };
    state.processed |= 1u64 << index;
    Some(result)
}
fn variable(id: u32, t: &Task, c: &Context, cursor: usize, rng: &mut u64) -> Result<Value, String> {
    if !c.retained && matches!(id, 4 | 0x21..=0x38) {
        return Ok(Value::default());
    }
    Ok(match id {
        4 => Value::Signed((random(rng) % 10) as i32 - 5),
        0x11..=0x20 => t.locals[(id - 0x11) as usize],
        0x21 => Value::Unsigned(c.category),
        0x22..=0x25 => Value::Unsigned(c.header[(id - 0x22) as usize]),
        0x27 => Value::Signed(c.targets.len() as i32),
        0x28..=0x36 => {
            let value = result_variables(c, cursor)
                .and_then(|variables| variables.get(&id))
                .copied();
            if let Some(value) = value {
                if matches!(value, Value::Float(_)) {
                    return Err(format!("retained result {id:02x} must be an integer"));
                }
                if matches!(id, 0x28 | 0x2d | 0x2e | 0x31) {
                    Value::Unsigned(value.unsigned()?)
                } else {
                    Value::Signed(i32::from(value.unsigned()? as u16))
                }
            } else {
                Value::default()
            }
        }
        0x38 => Value::Signed(i32::from(c.source.entity >> 24 == 0)),
        0x39 => Value::Signed(i32::from(
            source_actor(t, c).is_some_and(|a| a.entity >> 24 == 1),
        )),
        0x3a..=0x3e => {
            let actor = source_actor(t, c).ok_or("current source actor is unavailable")?;
            actor.predicates[(id - 0x3a) as usize]
                .ok_or_else(|| format!("actor predicate {id:02x} has no explicit host join"))?
        }
        _ => Value::default(),
    })
}
fn target_actor<'a>(t: &Task, c: &'a Context) -> Option<&'a Actor> {
    if t.swapped {
        Some(&c.source)
    } else {
        c.targets
            .get(t.target)
            .map(|r| &r.actor)
            .or(c.current_target.as_ref())
    }
}
/// Whether an op 0x2C step carries all the words a weapon trail needs.
fn trail_step(i: &Instruction) -> bool {
    i.opcode == 0x2c && i.args.len() >= super::trail::WORDS
}
/// Record a weapon trail on the actor the task runs on.
fn request_trail(t: &Task, i: &Instruction, context: &Context, out: &mut Evaluation) {
    if out.trails.len() >= 1024 {
        return;
    }
    if let Some(actor) = source_actor(t, context) {
        out.trails.push(TrailRequest {
            at: t.at as u16,
            actor: actor.entity,
            life: actor.state,
            tag: i.args[0].to_le_bytes(),
            duration: i.duration,
            args: i.args[..super::trail::WORDS]
                .try_into()
                .expect("counted words"),
        });
    }
}
fn source_actor<'a>(t: &Task, c: &'a Context) -> Option<&'a Actor> {
    if t.swapped {
        c.targets
            .get(t.target)
            .map(|r| &r.actor)
            .or(c.current_target.as_ref())
    } else {
        Some(&c.source)
    }
}
fn endpoint(actor: Option<&Actor>) -> Endpoint {
    Endpoint::Actor(actor.and_then(|a| {
        a.state
            .filter(|h| h.entity == a.entity && h.generation != 0)
    }))
}
fn operation(
    out: &mut Evaluation,
    enabled: bool,
    task: &Task,
    kind: OperationKind,
) -> Result<(), String> {
    if enabled {
        if out.operations.len() >= MAX_STEPS {
            return Err("scheduler operation bound exceeded".into());
        }
        out.operations.push(Operation {
            at: task.at as u16,
            task: task.id as u16,
            source: task.raw_source,
            target: task.raw_target,
            scheduler_speed: task.scheduler_speed,
            kind,
        });
    }
    Ok(())
}
fn arithmetic(op: u16, l: Value, r: Value) -> Result<Value, String> {
    let result = if matches!(l, Value::Float(_)) || matches!(r, Value::Float(_)) {
        let (a, b) = (l.float(), r.float());
        if op == 6 && b == 0. {
            return Err("float division by zero".into());
        }
        Value::Float(match op {
            5 => a * b,
            6 => a / b,
            7 => a + b,
            8 => a - b,
            _ => return Err("invalid arithmetic operator".into()),
        })
    } else if matches!((l, r), (Value::Unsigned(_), Value::Unsigned(_))) {
        let (a, b) = (l.unsigned()?, r.unsigned()?);
        Value::Unsigned(match op {
            5 => a.wrapping_mul(b),
            6 => a.checked_div(b).ok_or("unsigned division by zero")?,
            7 => a.wrapping_add(b),
            8 => a.wrapping_sub(b),
            _ => return Err("invalid arithmetic operator".into()),
        })
    } else {
        let (a, b) = (l.signed()?, r.signed()?);
        Value::Signed(match op {
            5 => a.wrapping_mul(b),
            6 => {
                if matches!(l, Value::Unsigned(_)) || matches!(r, Value::Unsigned(_)) {
                    l.unsigned()?
                        .checked_div(r.unsigned()?)
                        .ok_or("mixed division by zero")? as i32
                } else {
                    a.checked_div(b)
                        .ok_or("signed division by zero or overflow")?
                }
            }
            7 => a.wrapping_add(b),
            8 => a.wrapping_sub(b),
            _ => return Err("invalid arithmetic operator".into()),
        })
    };
    if !result.valid() {
        return Err("nonfinite numeric result".into());
    }
    Ok(result)
}
fn expression(
    i: &Instruction,
    t: &mut Task,
    c: &Context,
    cursor: usize,
    rng: &mut u64,
) -> Result<(), String> {
    let word = *i.args.first().ok_or("truncated numeric operator")?;
    let (op, mode) = (word as u16, (word >> 16) as u16);
    let value = if op == 0x1c {
        let payload = *i.args.get(1).ok_or("truncated numeric push")?;
        match mode {
            1 => Value::Signed(payload as i32),
            2 => Value::Float(f32::from_bits(payload)),
            3 => variable(payload, t, c, cursor, rng)?,
            _ => return Err(format!("unsupported numeric push mode {mode}")),
        }
    } else {
        let r = t.stack.pop().ok_or("numeric stack underflow")?;
        let l = t.stack.pop().ok_or("numeric stack underflow")?;
        match op {
            5..=8 => arithmetic(op, l, r)?,
            9 => Value::Signed(l.signed()?.wrapping_shl(r.unsigned()? & 31)),
            10 => Value::Signed(l.signed()?.wrapping_shr(r.unsigned()? & 31)),
            0x0b..=0x10 => {
                macro_rules! compare {
                    ($a:expr,$b:expr) => {
                        match op {
                            0x0b => $a != $b,
                            0x0c => $a == $b,
                            0x0d => $a >= $b,
                            0x0e => $a <= $b,
                            0x0f => $a > $b,
                            _ => $a < $b,
                        }
                    };
                }
                let yes = match l {
                    Value::Signed(_) => compare!(l.signed()?, r.signed()?),
                    Value::Unsigned(_) => compare!(l.unsigned()?, r.unsigned()?),
                    Value::Float(_) => compare!(l.float(), r.float()),
                };
                Value::Signed(i32::from(yes))
            }
            0x11 => Value::Unsigned(l.unsigned()? & r.unsigned()?),
            0x12 => Value::Unsigned(l.unsigned()? | r.unsigned()?),
            0x14..=0x18 => {
                let id = l.unsigned()?;
                let v = if op == 0x14 {
                    r
                } else {
                    arithmetic(
                        match op {
                            0x15 => 7,
                            0x16 => 8,
                            0x17 => 5,
                            _ => 6,
                        },
                        variable(id, t, c, cursor, rng)?,
                        r,
                    )?
                };
                if (0x11..=0x20).contains(&id) {
                    t.locals[(id - 0x11) as usize] = v;
                }
                v
            }
            0x1d => {
                t.stack.clear();
                r
            }
            _ => return Err(format!("unsupported numeric operator {op:02x}")),
        }
    };
    if !value.valid() {
        return Err("nonfinite numeric input".into());
    }
    if t.stack.len() == 64 {
        return Err("numeric stack exceeds64".into());
    }
    t.stack.push(value);
    Ok(())
}
fn block_end(commands: &[Instruction], open: usize) -> Result<usize, String> {
    if commands.get(open).map(|i| i.opcode) != Some(0x69) {
        return Err("conditional lacks block-open69".into());
    }
    let mut depth = 0usize;
    for (n, i) in commands.iter().enumerate().skip(open) {
        if i.opcode == 0x69 {
            depth += 1;
        } else if i.opcode == 0x6a {
            depth -= 1;
            if depth == 0 {
                return Ok(n + 1);
            }
        }
    }
    Err("unclosed conditional block".into())
}
impl ProgramSet {
    /// Whether any program of the set can reach an actor-effects consumer:
    /// a linked op 02 (generator launch or wave), a linked 0A/0B/53/60 wave, a
    /// linked 1E/2D generator stop, or any 3F transfer. These are the only
    /// operations that put track commands, sounds or transitions into an
    /// `Evaluation`, so a set with none presents nothing on any path, seed or
    /// context. The bake gives such a set no entry (`bake_event_bank`
    /// refuses it) and the event runtime counts its start as an explicit
    /// no-op; both decide from this one program-set test.
    pub fn presents_effects(&self) -> bool {
        self.programs
            .iter()
            .flat_map(|p| p.commands.iter())
            .any(|i| match i.opcode {
                2 | 0x0a | 0x0b | 0x53 | 0x60 | 0x1e | 0x2d => i.link.is_some(),
                0x3f => true,
                _ => false,
            })
    }
    pub fn validate(&self, generators: usize) -> Result<(), String> {
        if self.programs.is_empty()
            || self.programs.len() > MAX_PROGRAMS
            || usize::from(self.entry) >= self.programs.len()
        {
            return Err("invalid scheduler program count or entry".into());
        }
        let mut count = 0;
        for p in &self.programs {
            count += p.commands.len();
            if count > MAX_COMMANDS || p.commands.len() > 4096 {
                return Err("scheduler command bound exceeded".into());
            }
            for i in &p.commands {
                if i.args.len() > 30 || i.issue.as_ref().is_some_and(|s| s.len() > 512) {
                    return Err("scheduler argument or diagnostic bound exceeded".into());
                }
                if let Some(link) = i.link {
                    match i.opcode {
                        3 | 9 | 0x3b | 0x3c | 0x57 | 0x5f
                            if link as usize >= self.programs.len() =>
                        {
                            return Err("scheduler child link outside cache".into())
                        }
                        2 if i.args.first().is_some_and(|v| !numeric_name(*v))
                            && link as usize >= generators =>
                        {
                            return Err("scheduler generator link outside cache".into())
                        }
                        0x1e | 0x2d if link as usize >= generators => {
                            return Err("scheduler cleanup generator link outside cache".into())
                        }
                        0x3f if {
                            let (from, to) = transition_generators(link);
                            usize::from(from.max(to)) >= generators
                        } =>
                        {
                            return Err("scheduler transition generator link outside cache".into())
                        }
                        _ => {}
                    }
                }
            }
        }
        Ok(())
    }
    fn actor_program(&self, actor: &Actor, name: [u8; 4]) -> Option<usize> {
        actor
            .invocation
            .as_ref()?
            .resources
            .iter()
            .find_map(|resource| {
                self.programs
                    .iter()
                    .position(|p| p.resource == *resource && p.name == name)
            })
    }
    pub fn evaluate(&self, context: &Context, window: u16) -> Evaluation {
        self.evaluate_inner(context, window, false)
    }
    /// Evaluate with ordered task/endpoint operations for live consumers.
    pub fn evaluate_operations(&self, context: &Context, window: u16) -> Evaluation {
        self.evaluate_inner(context, window, true)
    }
    fn evaluate_inner(&self, context: &Context, window: u16, operations: bool) -> Evaluation {
        let mut out = Evaluation::default();
        if context
            .source
            .invocation
            .as_ref()
            .is_some_and(|i| i.resources.len() > 64)
            || context.targets.iter().any(|t| {
                t.actor
                    .invocation
                    .as_ref()
                    .is_some_and(|i| i.resources.len() > 64)
            })
            || context.targets.len() > 256
            || context.results.as_ref().is_some_and(|results| {
                results.len() > 256
                    || (context.retained && results.first().is_some_and(|r| r.target != 0))
                    || results
                        .iter()
                        .any(|r| r.target >= context.targets.len() || r.variables.len() > 64)
            })
            || window == 0
            || window > 3600
            || self.programs.len() > MAX_PROGRAMS
            || usize::from(self.entry) >= self.programs.len()
            || !context.scheduler_speed.is_finite()
            || !(0. ..=16.).contains(&context.scheduler_speed)
        {
            out.diagnostics
                .push("invalid scheduler evaluation context".into());
            return out;
        }
        let mut rng = context.seed;
        let mut result_cursors = vec![0usize];
        let mut primary_states = vec![PrimaryState::default()];
        let mut registry = Registry::default();
        let root = registry.add(None, None).expect("bounded root task");
        registry.nodes[root].program = Some(self.entry as usize);
        let mut tasks = vec![Task {
            id: root,
            program: self.entry as usize,
            pc: 0,
            at: 0,
            swapped: false,
            target: 0,
            raw_source: endpoint(Some(&context.source)),
            raw_target: endpoint(
                context
                    .targets
                    .first()
                    .map(|t| &t.actor)
                    .or(context.current_target.as_ref()),
            ),
            scheduler_speed: context.scheduler_speed,
            result_context: 0,
            locals: Default::default(),
            stack: Vec::new(),
            loop_start: None,
            suppress_delay: false,
        }];
        let _ = operation(
            &mut out,
            operations,
            &tasks[0],
            OperationKind::Begin {
                parent: None,
                opcode: 0,
                program: self.programs[self.entry as usize].resource,
            },
        );
        let mut capture_serial = 0u32;
        let mut steps = 0;
        while !tasks.is_empty() {
            tasks.retain(|t| registry.nodes[t.id].alive);
            if tasks.is_empty() {
                break;
            }
            let pick = tasks
                .iter()
                .enumerate()
                .filter_map(|(n, t)| registry.ready(t).map(|at| (n, at)))
                .min_by_key(|(n, at)| (*at, *n));
            let Some((pick, at)) = pick else {
                out.diagnostics
                    .push("scheduler has no runnable task; unresolved suspension ownership".into());
                break;
            };
            let mut t = tasks.remove(pick);
            t.at = at;
            registry.nodes[t.id].shift = 0;
            let mut rescheduled = false;
            let result = (|| -> Result<(), String> {
                loop {
                    if !registry.nodes[t.id].alive {
                        return Ok(());
                    }
                    if t.at >= u32::from(window) {
                        return Ok(());
                    }
                    steps += 1;
                    if steps > MAX_STEPS {
                        return Err("scheduler execution step bound exceeded".into());
                    }
                    let p = self
                        .programs
                        .get(t.program)
                        .ok_or("scheduler child out of range")?;
                    let Some(i) = p.commands.get(t.pc) else {
                        return Ok(());
                    };
                    let proxy_trace_command = (context.trace_target_proxies || operations)
                        && matches!(i.opcode, 0x15..=0x18 | 0x22 | 0x23 | 0x2a);
                    let owned_body_step = (context.body_steps_owned
                        && matches!(i.opcode, 7 | 8 | 0x28))
                        || (context.skip_unpresented_2c && actor_only(i.opcode));
                    // re753: a job ability's (category 6) actor tint and
                    // texture ops 0x43, 0x46 and 0x54 (Convert's `main` dims
                    // the user with them before its launches) are not
                    // presented; the timeline goes on past them.
                    let ability_tint =
                        context.category == 6 && matches!(i.opcode, 0x43 | 0x46 | 0x54);
                    if let Some(issue) = &i.issue {
                        if !resource_consumer(i.opcode)
                            && !late_presented(i.opcode)
                            && !proxy_trace_command
                            && !owned_body_step
                            && !ability_tint
                        {
                            return Err(issue.clone());
                        }
                    }
                    if i.delay < 0 {
                        return Err("negative scheduler delay unresolved".into());
                    }
                    let mut delay = u32::from(i.delay as u16);
                    if t.suppress_delay {
                        delay = 0;
                        t.suppress_delay = false;
                    }
                    let mut selected = None;
                    match i.opcode {
                        0x64 | 0x65 => {
                            operation(&mut out, operations, &t, OperationKind::Command(i.clone()))?;
                            if i.delay != 0 {
                                return Err("nonzero conditional delay unresolved".into());
                            }
                            let yes = t
                                .stack
                                .pop()
                                .ok_or("conditional stack underflow")?
                                .signed()?
                                != 0;
                            let then = t.pc + 1;
                            let after_then = block_end(&p.commands, then)?;
                            let has_else =
                                p.commands.get(after_then).is_some_and(|c| c.opcode == 0x67);
                            let (branch, after) = if has_else {
                                let other = after_then + 1;
                                let after = block_end(&p.commands, other)?;
                                (if yes { Some(then + 1) } else { Some(other + 1) }, after)
                            } else {
                                (yes.then_some(then + 1), after_then)
                            };
                            if let Some(pc) = branch {
                                let mut child = t.clone();
                                child.id = registry.add(Some(t.id), None)?;
                                child.pc = pc;
                                child.stack.clear();
                                child.suppress_delay = false;
                                operation(
                                    &mut out,
                                    operations,
                                    &child,
                                    OperationKind::Begin {
                                        parent: Some(t.id as u16),
                                        opcode: i.opcode,
                                        program: self.programs[child.program].resource,
                                    },
                                )?;
                                tasks.push(child);
                            }
                            t.pc = after;
                            // Native recursively dispatches the continuation without
                            // charging its own delay; the following node resumes normally.
                            t.suppress_delay = true;
                            continue;
                        }
                        0x67 | 0x6a => return Ok(()),
                        0x3d | 0xaf => {
                            let end = (t.pc + 1..p.commands.len())
                                .find(|n| p.commands[*n].opcode == 0x3e)
                                .ok_or("unterminated random block")?;
                            if p.commands[t.pc + 1..end]
                                .iter()
                                .any(|c| matches!(c.opcode, 0x3d | 0xaf))
                            {
                                return Err("nested random block unsupported".into());
                            }
                            let bit = if i.opcode == 0x3d {
                                0
                            } else {
                                *i.args.first().ok_or("truncated random permission bit")? & 31
                            };
                            if context.enabled_content & self.installed_content & (1u32 << bit) != 0
                                && end > t.pc + 1
                            {
                                let n = t.pc + 1 + (random(&mut rng) as usize % (end - t.pc - 1));
                                let chosen = &p.commands[n];
                                if matches!(
                                    chosen.opcode,
                                    0x31 | 0x32
                                        | 0x3b
                                        | 0x3d
                                        | 0x3e
                                        | 0x64
                                        | 0x65
                                        | 0x67
                                        | 0x69
                                        | 0x6a
                                        | 0xaf
                                ) {
                                    return Err(
                                        "selected random control command unsupported".into()
                                    );
                                }
                                selected = Some(chosen);
                            }
                            let stop = &p.commands[end];
                            if stop.delay < 0 {
                                return Err("negative random terminator delay unresolved".into());
                            }
                            delay = u32::from(stop.delay as u16);
                            t.pc = end;
                        }
                        0x31 => {
                            operation(&mut out, operations, &t, OperationKind::Command(i.clone()))?;
                            if t.loop_start.is_some() {
                                return Err("nested target loop unsupported".into());
                            }
                            t.loop_start = Some(t.pc + 1);
                        }
                        0x32 => {
                            operation(&mut out, operations, &t, OperationKind::Command(i.clone()))?;
                            let start = t.loop_start.ok_or("target loop close without opener")?;
                            let next = if context.retained {
                                let cursor = &mut result_cursors[t.result_context];
                                *cursor = (*cursor).saturating_add(1);
                                *cursor
                            } else {
                                t.target.saturating_add(1)
                            };
                            if let Some(target) = result_target(context, next) {
                                t.target = target;
                                if t.swapped {
                                    t.raw_source = endpoint(source_actor(&t, context));
                                } else {
                                    t.raw_target = endpoint(target_actor(&t, context));
                                }
                                t.pc = start;
                                // Intermediate32 replaces its closing delay with
                                // the matching31 opener delay (Cure:3+1=4).
                                let repeat = p.commands[start - 1].delay;
                                if repeat < 0 {
                                    return Err(
                                        "negative target-loop opener delay unresolved".into()
                                    );
                                }
                                if repeat != 0 {
                                    t.at += u32::from(repeat as u16);
                                    t.stack.clear();
                                    tasks.push(t.clone());
                                    rescheduled = true;
                                    return Ok(());
                                }
                                continue;
                            } else {
                                t.loop_start = None;
                            }
                        }
                        _ => selected = Some(i),
                    }
                    if let Some(i) = selected {
                        operation(&mut out, operations, &t, OperationKind::Command(i.clone()))?;
                        if i.opcode == 0x3b && i.delay != 0 {
                            return Err(
                                "nonzero3B residual countdown timing is not yet verified".into()
                            );
                        }
                        if let Some(issue) = i.issue.as_ref().filter(|_| {
                            !matches!(i.opcode, 0x1f | 0x21 | 0x25 | 0x59)
                                && !late_presented(i.opcode)
                                && !ability_tint
                                && !proxy_trace_command
                                && !(context.body_steps_owned && matches!(i.opcode, 7 | 8 | 0x28))
                        }) {
                            if context.skip_unpresented_2c && trail_step(i) {
                                request_trail(&t, i, context, &mut out);
                            } else if context.skip_unpresented_2c && actor_only(i.opcode) {
                                out.diagnostics.push(format!("{} pc{} tick{}: independent actor consumer op{:02x} skipped: {issue}; caller continues",String::from_utf8_lossy(&p.name),t.pc,t.at,i.opcode));
                            } else {
                                if !resource_consumer(i.opcode) {
                                    return Err(issue.clone());
                                }
                                out.diagnostics.push(format!("{} pc{} tick{}: independent resource consumer op{:02x} skipped: {issue}; caller continues",String::from_utf8_lossy(&p.name),t.pc,t.at,i.opcode));
                                if i.opcode == 0x3b {
                                    // A missing synchronous child still yields the
                                    // dispatch pass, without creating a suspension.
                                    registry.nodes[t.id].not_before = t.at.saturating_add(1);
                                    t.at = t.at.saturating_add(delay);
                                    t.pc += 1;
                                    t.stack.clear();
                                    tasks.push(t.clone());
                                    rescheduled = true;
                                    return Ok(());
                                }
                            }
                        } else {
                            match i.opcode {
                                0x6b => {
                                    let cursor = result_cursors[t.result_context];
                                    expression(i, &mut t, context, cursor, &mut rng)?;
                                },
                                3 | 9 if context.swap_handoffs && i.link.is_none() => {
                                    let name=i.args.first().map(|v|v.to_le_bytes()).ok_or("truncated battle hand-off")?;
                                    if out.handoffs.len()>=64 {return Err("battle hand-off capacity exceeded".into());}
                                    out.handoffs.push(Dispatch{at:t.at as u16,name,resource:u16::MAX,swapped:t.swapped != (i.opcode==9),target:t.target});
                                }
                                3 | 9 | 0x3b | 0x3c | 0x57 | 0x76 | 0x77 => {
                                    let selected=if matches!(i.opcode,0x76|0x77) {
                                        let mode=*i.args.first().ok_or("truncated ranged-class mode")?;
                                        if target_actor(&t,context).is_none() {None} else if let Some(actor)=source_actor(&t,context) {
                                            if let Some(invocation)=&actor.invocation {
                                                match (invocation.selection_suppressed,invocation.ranged_class) {
                                                    (Some(false),Some(class))=>ranged_name(i.opcode==0x77,mode,class).and_then(|name|self.actor_program(actor,name)),
                                                    (Some(true),_)=>None,
                                                    _=>{out.diagnostics.push("independent ranged-class child requires explicit equipment/suppression context; caller continues".into());None},
                                                }
                                            }else{out.diagnostics.push("independent ranged-class child has no actor invocation resources; caller continues".into());None}
                                        }else{None}
                                    }else if i.opcode==0x57 {
                                        let name=i.args.first().map(|v|v.to_le_bytes()).ok_or("truncated actor hook")?;
                                        source_actor(&t,context).and_then(|actor|self.actor_program(actor,name).or_else(||i.link.map(|p|p as usize).filter(|index|self.programs.get(*index).is_some_and(|p|p.resource==0 || p.resource==u16::MAX || actor.invocation.as_ref().is_some_and(|i|i.resources.contains(&p.resource))))))
                                    }else{i.link.map(|p|p as usize)};
                                    if selected.is_none() && !matches!(i.opcode,0x57|0x76|0x77) {return Err("unresolved child scheduler".into());}
                                    if let Some(selected)=selected {
                                    let mut child = t.clone();
                                    child.id = registry
                                        .add(None, (i.opcode == 0x3b).then_some((t.id, t.at)))?;
                                    if i.opcode != 3 {
                                        if result_cursors.len() >= MAX_TASKS { return Err("retained cursor capacity exceeded".into()); }
                                        child.result_context = result_cursors.len();
                                        result_cursors.push(t.target);
                                        primary_states.push(PrimaryState::default());
                                    }
                                    child.program = selected;
                                    registry.nodes[child.id].program=Some(child.program);
                                    child.pc = 0;
                                    child.stack.clear();
                                    child.locals = Default::default();
                                    child.loop_start = None;
                                    child.suppress_delay = false;
                                    if i.opcode == 3 {
                                        child.raw_source = child.raw_source.actual();
                                        child.raw_target = child.raw_target.actual();
                                    }
                                    if i.opcode == 9 {
                                        child.swapped = !child.swapped;
                                        std::mem::swap(&mut child.raw_source, &mut child.raw_target);
                                    }
                                    let program = self
                                        .programs
                                        .get(child.program)
                                        .ok_or("scheduler child out of range")?;
                                    out.calls.push(Dispatch {
                                        at: t.at as u16,
                                        name: program.name,
                                        resource: program.resource,
                                        swapped: child.swapped,
                                        target: child.target,
                                    });
                                    operation(&mut out, operations, &child, OperationKind::Begin { parent: Some(t.id as u16), opcode: i.opcode, program: program.resource })?;
                                    if i.opcode == 0x3b {
                                        registry.suspend(t.id, t.at)?;
                                        // Empty-child initial-update ordering
                                        // remains diagnosed; do not claim a
                                        // same-frame caller redispatch.
                                        registry.nodes[t.id].not_before = t.at.saturating_add(1);
                                        t.pc += 1;
                                        t.at = t.at.saturating_add(delay);
                                        t.stack.clear();
                                        tasks.push(t.clone());
                                        rescheduled = true;
                                        tasks.insert(0, child);
                                        return Ok(());
                                    } else {
                                        // Ordinary constructors perform their
                                        // initial update before returning to
                                        // the invoking zero-delay sequence.
                                        t.pc+=1;t.at=t.at.saturating_add(delay);
                                        if delay!=0 {t.stack.clear();}
                                        tasks.insert(0,t.clone());tasks.insert(0,child);rescheduled=true;return Ok(());
                                    }
                                    }
                                }
                                2 if i.args.first().is_some_and(|v| !numeric_name(*v)) => {
                                    let generator =
                                        i.link.ok_or("unresolved action generator")? as u16;
                                    if context.trace_target_proxies {
                                        out.proxy_trace.push(ProxyTrace { at: t.at as u16, owner: t.id as u16, target: t.target, swapped: t.swapped, actor: target_actor(&t, context).and_then(|a| a.state.filter(|h| h.entity == a.entity)), kind: ProxyTraceKind::Launch { generator } });
                                    }
                                    let track = track(&mut out, t.swapped, t.target);
                                    if track.schedule.launches.len() >= 96 {
                                        return Err("action launch bound exceeded".into());
                                    }
                                    track.schedule.launches.push(Launch {
                                        at: t.at as u16,
                                        duration: i.duration,
                                        generator,
                                    });
                                    track.commands.push(ActionCommand{at:t.at as u16,op:ActionOp::Launch{generator,duration:i.duration}});
                                }
                                2 | 0x0a | 0x0b | 0x53 | 0x60 => {
                                    if let Some(wave) = i.link {
                                        out.sounds.push(Sound {
                                            at: t.at as u16,
                                            wave,
                                            swapped: t.swapped,
                                            target: t.target,
                                            anchor: match i.opcode {
                                                0x0b => SoundAnchor::SchedulerTarget,
                                                0x53 => SoundAnchor::NearestRetainedTarget,
                                                0x60 => SoundAnchor::NonSpatial,
                                                _ => SoundAnchor::SchedulerSource,
                                            },
                                        });
                                    }
                                }

                                0x1e | 0x2d => {
                                    if let Some(g) = i.link {
                                        let track = track(&mut out, t.swapped, t.target);
                                        if track.schedule.stops.len() >= 96 {
                                            return Err("action stop bound exceeded".into());
                                        }
                                        if i.opcode==0x2d {track.schedule.stops.push((t.at as u16,g as u16));}
                                        track.commands.push(ActionCommand{at:t.at as u16,op:if i.opcode==0x1e{ActionOp::HardStop(g as u16)}else{ActionOp::SoftStop(g as u16)}});
                                    }
                                }
                                0x5f=>{
                                    if let Some(resource)=i.link {
                                        let matched=registry.nodes.iter().enumerate().filter_map(|(id,n)|(n.alive&&n.program==Some(resource as usize)).then_some(id)).collect::<Vec<_>>();
                                        for id in matched {registry.destroy(id,t.at);}
                                    }
                                    out.diagnostics.push("5F exact-resource stop is scoped to this accepted action; native global resource-instance registry remains pending".into());
                                }
                                0x1f | 0x20 | 0x56 | 0x59 => {
                                    let actors=if matches!(i.opcode,0x1f|0x59) { source_actor(&t,context).into_iter().collect() }else if i.opcode==0x56 && context.retained {context.targets.iter().map(|r|&r.actor).collect::<Vec<_>>()}else{target_actor(&t,context).into_iter().collect()};
                                    for actor in actors {
                                        if let Some(handle)=actor.state.filter(|h|h.entity==actor.entity) {
                                            out.holds.push(holds::Event{at:t.at,owner:t.id as u16,kind:if i.opcode==0x59 {holds::Kind::BeginControl{actor:handle,remaining:holds::duration(i.duration as i16,context.scheduler_speed)?}}else{holds::Kind::Begin{actor:handle,remaining:holds::duration(i.duration as i16,context.scheduler_speed)?}}});
                                        }else{out.diagnostics.push(format!("independent {} actor hold op{:02x} has no bound actor-state handle; scheduler continues",if matches!(i.opcode,0x1f|0x59){"source"}else{"target"},i.opcode));}
                                    }
                                }
                                0x21|0x25=>{
                                    if let (Some(source),Some(target))=(source_actor(&t,context),target_actor(&t,context)) {
                                        let (recipient,other)=if i.opcode==0x25 {(target,source)}else{(source,target)};
                                        if i.args.len()<6 || [0,1,3,4].into_iter().any(|n|!f32::from_bits(i.args[n]).is_finite()) {
                                            out.diagnostics.push("independent reaction consumer has invalid playback fields; caller continues".into());
                                        }else{
                                            let category=if context.retained {result_variables(context,result_cursors[t.result_context]).and_then(|r|r.get(&0x2c)).map(|v|v.unsigned().map(|v|(v&3)as u8)).transpose()?}else{Some(1)};
                                            // Actor predicates can change before this scheduled
                                            // command executes. Retain the request; the runtime
                                            // must supply the current actor state at dispatch.
                                            if out.reactions.len()<1024 {out.reactions.push(ReactionRequest{at:t.at as u16,recipient:recipient.entity,other:other.entity,recipient_life:recipient.state,other_life:other.state,actor:recipient.reaction,category,slot:5,authored_duration:i.duration,fields:i.args.clone()});}
                                            else {out.diagnostics.push("independent reaction request capacity exhausted; caller continues".into());}
                                            if recipient.reaction.is_none() || category.is_none() {out.diagnostics.push("independent target/source reaction retains typed request; native actor predicates/effectB or motion adapter unavailable; caller continues".into());}
                                        }
                                    }
                                }
                                0x2b => {
                                    if let Some(primary) = consume_primary(context, &mut primary_states[t.result_context], &t) {
                                        operation(&mut out, operations, &t, OperationKind::PrimaryResult(primary.clone()))?;
                                        out.primary_results.push(primary);
                                    }
                                }
                                0x89=>out.diagnostics.push("independent source head-look suppression89 not rendered (no automatic head tracking); scheduler timeline continues".into()),
                                0x15..=0x18 | 0x22 | 0x23 if proxy_trace_command => {
                                    if context.trace_target_proxies && matches!(i.opcode, 0x16 | 0x18 | 0x23) {
                                        out.proxy_trace.push(ProxyTrace { at: t.at as u16, owner: t.id as u16, target: t.target, swapped: t.swapped, actor: target_actor(&t, context).and_then(|a| a.state.filter(|h| h.entity == a.entity)), kind: if i.opcode == 0x18 { ProxyTraceKind::Restore } else { ProxyTraceKind::Capture } });
                                    }
                                    if operations {
                                        if i.opcode == 0x17 {
                                            t.raw_source = t.raw_source.actual();
                                            operation(&mut out, true, &t, OperationKind::RestoredSource)?;
                                        } else if i.opcode == 0x18 {
                                            t.raw_target = t.raw_target.actual();
                                            operation(&mut out, true, &t, OperationKind::RestoredTarget)?;
                                        } else {
                                            capture_serial = capture_serial.checked_add(1).ok_or("proxy serial exhausted")?;
                                            let source = matches!(i.opcode, 0x15 | 0x22);
                                            let prior = if source { t.raw_source } else { t.raw_target };
                                            let actual = match prior.actual() { Endpoint::Actor(actor) => actor, Endpoint::Proxy { .. } => unreachable!() };
                                            let captured = Endpoint::Proxy { serial: capture_serial, actual };
                                            if source { t.raw_source = captured; } else { t.raw_target = captured; }
                                            operation(&mut out, true, &t, OperationKind::Captured { serial: capture_serial, source, follow: matches!(i.opcode, 0x22 | 0x23) })?;
                                        }
                                    }
                                },
                                0x2a if proxy_trace_command => {
                                    if i.args.len() != 2 { return Err("actor color trace requires two payload words".into()); }
                                    if context.trace_target_proxies { out.proxy_trace.push(ProxyTrace { at: t.at as u16, owner: t.id as u16, target: t.target, swapped: t.swapped, actor: target_actor(&t, context).and_then(|a| a.state.filter(|h| h.entity == a.entity)), kind: ProxyTraceKind::ColorDrive { color: i.args[0], parameter: i.args[1], duration: i.duration as i16 } }); }
                                },
                                0x22=>out.diagnostics.push("independent source proxy22/rebinding remains pending; scheduler timeline continues".into()),
                                0x75=>{
                                    if i.args.len()==2 && f32::from(i.duration as i16)*context.scheduler_speed==0. {
                                        let tag=(i.args[1]&0xffff) as i16;
                                        if (0..=2).contains(&tag) && out.visibility.len()<1024 {
                                            if let Some(source)=source_actor(&t,context) {
                                                out.visibility.push(VisibilityRequest{at:t.at as u16,source:source.entity,source_life:source.state,tag:tag as u8,hide:i.args[0]!=0,status_filter:(i.args[1]>>16) as i16});
                                            }
                                        }
                                    }
                                    // Rendering/proxy/timed cases remain explicit pending consumers.
                                    out.diagnostics.push("independent actor control/visibility consumer op75 remains pending; scheduler timeline continues".into());
                                },
                                0x2e | 0x2f => {
                                    if let Some(actor) = source_actor(&t, context) {
                                        if out.counters.len() < 1024 {
                                            out.counters.push(CounterRequest { at: t.at as u16, owner: t.id as u16, actor: actor.entity, life: actor.state, counter: i.opcode - 0x2e, remaining: holds::duration(i.duration as i16, context.scheduler_speed)? });
                                        } else {
                                            out.diagnostics.push("independent control counter capacity exhausted; caller continues".into());
                                        }
                                    }
                                }
                                0x3f => {
                                    let (Some(from), Some(to)) = (i.args.first(), i.args.get(2)) else { return Err("truncated generator transition3F".into()) };
                                    if out.transitions.len() < 1024 {
                                        let after = out.tracks.iter().find(|k| k.swapped == t.swapped && k.target == t.target).map_or(0, |k| k.commands.iter().filter(|c| c.at == t.at as u16).count()) as u16;
                                        out.transitions.push(TransitionRequest { at: t.at as u16, owner: t.id as u16, source: source_actor(&t, context).map_or(0, |a| a.entity), target: target_actor(&t, context).map_or(0, |a| a.entity), from: from.to_le_bytes(), to: to.to_le_bytes(), swapped: t.swapped, track_target: t.target, after, generators: i.link.map(transition_generators) });
                                    } else {
                                        out.diagnostics.push("independent generator transition capacity exhausted; caller continues".into());
                                    }
                                }
                                0x79 | 0x8c | 0xa4 | 0xa5 => {
                                    // The client's four-entry tables: variant
                                    // 0..3 -> `btl`/`1tl`/`2tl`/`3tl` (79),
                                    // `idl`.. (8C), `run`/`1un`.. (A4),
                                    // `wlk`/`1lk`.. (A5).
                                    let slot = FamilySlot::of(i.opcode).expect("family opcode");
                                    match (i.args.first().and_then(|v| slot.family(*v)), source_actor(&t, context)) {
                                        (Some(family), Some(actor)) if out.families.len() < 1024 => out.families.push(FamilyRequest { at: t.at as u16, actor: actor.entity, life: actor.state, family, slot }),
                                        (Some(_), None) => {}
                                        _ => out.diagnostics.push(format!("motion-family select op{:02x} has a variant past the client's table or capacity; caller continues", i.opcode)),
                                    }
                                }
                                0x85 => {
                                    // Stop every instance of the named routine
                                    // on this actor pair (not this task).
                                    let name = i.args.first().ok_or("truncated routine stop")?.to_le_bytes();
                                    let victims: Vec<usize> = tasks
                                        .iter()
                                        .filter(|o| o.id != t.id && o.swapped == t.swapped && o.target == t.target && registry.nodes[o.id].alive && self.programs.get(o.program).is_some_and(|p| p.name == name))
                                        .map(|o| o.id)
                                        .collect();
                                    for id in &victims {
                                        registry.destroy(*id, t.at);
                                    }
                                    if out.stops.len() < 1024 {
                                        out.stops.push(RoutineStop { at: t.at as u16, name, source: source_actor(&t, context).map_or(0, |a| a.entity), target: target_actor(&t, context).map_or(0, |a| a.entity), stopped: victims.len() as u16 });
                                    }
                                }
                                0xa3 => {
                                    let hide = *i.args.first().ok_or("truncated slot visibility")? != 0;
                                    let slot = i.args.get(1).map_or(0, |v| *v as u16 as i16);
                                    match (u8::try_from(slot).ok().filter(|s| *s <= 9), source_actor(&t, context)) {
                                        (Some(slot), Some(actor)) if out.slots.len() < 1024 => out.slots.push(SlotRequest { at: t.at as u16, actor: actor.entity, life: actor.state, slot, hide }),
                                        (Some(_), None) => {}
                                        _ => out.diagnostics.push("slot visibility opa3 names a slot past wep9 or capacity; caller continues".into()),
                                    }
                                }
                                0xba => {
                                    let locked = *i.args.first().ok_or("truncated motion lock")? != 0;
                                    if let Some(actor) = source_actor(&t, context) {
                                        if out.locks.len() < 1024 {
                                            out.locks.push(MotionLock { at: t.at as u16, actor: actor.entity, life: actor.state, locked });
                                        }
                                    }
                                }
                                0xb0 => {
                                    let name = i.args.first().ok_or("truncated object stop")?.to_le_bytes();
                                    if out.object_stops.len() < 1024 {
                                        out.object_stops.push(ObjectStop { at: t.at as u16, name });
                                    }
                                }
                                0x5e => {
                                    let mode = *i.args.first().ok_or("truncated knockback")?;
                                    let push = if mode & 0xffff == 0 {
                                        None
                                    } else {
                                        let word = |n: usize| i.args.get(n).map_or(0., |v| f32::from_bits(*v));
                                        Some(super::knockback::Push::explicit(word(1), word(2), word(3)).ok_or("invalid explicit knockback values")?)
                                    };
                                    if let (Some(own), Some(other)) = (source_actor(&t, context), target_actor(&t, context)) {
                                        if out.knockbacks.len() < 1024 {
                                            out.knockbacks.push(KnockbackRequest { at: t.at as u16, source: own.entity, target: other.entity, source_life: own.state, target_life: other.state, pull: mode >> 16 != 0, push });
                                        }
                                    }
                                }
                                5 => {
                                    // re714: record the clip request on the task's own actor.
                                    match (MotionRequest::decode(i), source_actor(&t, context)) {
                                        (Some((tag, duration, blend_in, blend_out, loops, half)), Some(actor)) if out.motions.len() < 1024 => out.motions.push(MotionRequest { at: t.at as u16, actor: actor.entity, life: actor.state, swapped: t.swapped, program: p.name, resource: p.resource, tag, duration, blend_in, blend_out, loops, half }),
                                        (_, None) => {}
                                        _ => out.diagnostics.push("op05 clip request malformed or capacity exhausted; caller continues".into()),
                                    }
                                }
                                0 | 1 | 0x29 | 0x50 | 0x69 | 0xb3 | 0xb4 => {}
                                7 | 8 | 0x28 if context.body_steps_owned => {}
                                0x43 | 0x46 | 0x54 if ability_tint => out.diagnostics.push(format!(
                                    "{} pc{} tick{}: job-ability actor tint op{:02x} not presented; caller continues",
                                    String::from_utf8_lossy(&p.name),
                                    t.pc,
                                    t.at,
                                    i.opcode
                                )),
0x2c if context.skip_unpresented_2c && trail_step(i) => {
request_trail(&t, i, context, &mut out)
}
                                opcode if context.skip_unpresented_2c && actor_only(opcode) => {}
                                opcode => {
                                    return Err(format!(
                                        "action scheduler op {opcode:02x} is not yet presented"
                                    ))
                                }
                            }
                        }
                    }
                    t.pc += 1;
                    if delay != 0 {
                        t.at = t.at.checked_add(delay).ok_or("scheduler time overflow")?;
                        t.stack.clear();
                        tasks.push(t.clone());
                        rescheduled = true;
                        return Ok(());
                    }
                }
            })();
            if let Err(error) = result {
                let _ = operation(&mut out, operations, &t, OperationKind::Abort);
                let name = self.programs.get(t.program).map_or(*b"????", |p| p.name);
                out.diagnostics.push(format!(
                    "{} pc{} tick{}: {error}",
                    String::from_utf8_lossy(&name),
                    t.pc,
                    t.at
                ));
                registry.destroy(t.id, t.at);
                if steps > MAX_STEPS {
                    break;
                }
            } else if !rescheduled {
                if t.at < u32::from(window) {
                    let _ = operation(&mut out, operations, &t, OperationKind::End);
                }
                registry.finish(t.id, t.at);
            }
        }
        out.diagnostics.extend(registry.diagnostics);
        out.holds.extend(registry.holds);
        out.holds.sort_by_key(|e| e.at);
        for t in &mut out.tracks {
            t.schedule.launches.sort_by_key(|l| l.at);
            t.schedule.stops.sort_by_key(|s| s.0);
            t.commands.sort_by_key(|c| c.at);
        }
        out.sounds.sort_by_key(|s| s.at);
        out.visibility.sort_by_key(|event| event.at);
        out
    }
}

fn track(out: &mut Evaluation, swapped: bool, target: usize) -> &mut Track {
    let n = out
        .tracks
        .iter()
        .position(|t| t.swapped == swapped && t.target == target)
        .unwrap_or_else(|| {
            out.tracks.push(Track {
                swapped,
                target,
                schedule: Schedule::default(),
                commands: Vec::new(),
            });
            out.tracks.len() - 1
        });
    &mut out.tracks[n]
}
fn numeric_name(word: u32) -> bool {
    word.to_le_bytes().iter().all(u8::is_ascii_digit)
}
/// A missing resource prevents that independent launch, not the caller's next
/// instruction. This never permits an unknown control/guard to fall through.
/// Steps that act on an actor alone: position proxies (15-18, 23), body
/// clip and tint drives (28, 2A, 40-47, 54, 88), body holds (07, 08) and the
/// weapon trail (2C). The client's handlers of all of them return to the
/// routine and none ends it, so field play passes the ones it does not
/// present and runs the rest of the timeline (its particles, sounds and
/// clips) instead of ending there.
fn actor_only(opcode: u8) -> bool {
    matches!(
        opcode,
        7 | 8 | 0x15..=0x18 | 0x23 | 0x28 | 0x2a | 0x2c | 0x40..=0x47 | 0x54 | 0x55 | 0x71 | 0x7a | 0x86 | 0x88
    )
}
/// Ops a cache baked before they were presented marks with an issue
/// although their words are whole: they are presented from those words.
fn late_presented(opcode: u8) -> bool {
    matches!(
        opcode,
        0x5e | 0x85 | 0x8c | 0xa3 | 0xa4 | 0xa5 | 0xb0 | 0xba
    )
}
fn resource_consumer(opcode: u8) -> bool {
    matches!(
        opcode,
        2 | 3
            | 9
            | 0x0a
            | 0x0b
            | 0x1e
            | 0x1f
            | 0x21
            | 0x22
            | 0x25
            | 0x2d
            | 0x3b
            | 0x3c
            | 0x53
            | 0x57
            | 0x59
            | 0x5f
            | 0x76
            | 0x77
            | 0x89
    )
}

// Explicit little-endian bounded IR codec; no original pointers or raw DAT bytes.
impl ProgramSet {
    pub(super) fn encode(&self) -> Result<Vec<u8>, String> {
        let mut b = Vec::new();
        b.extend(self.entry.to_le_bytes());
        b.extend(self.installed_content.to_le_bytes());
        b.extend((self.programs.len() as u16).to_le_bytes());
        for p in &self.programs {
            b.extend(p.name);
            b.extend(p.resource.to_le_bytes());
            b.extend((p.commands.len() as u16).to_le_bytes());
            for i in &p.commands {
                b.push(i.opcode);
                b.extend(i.delay.to_le_bytes());
                b.extend(i.duration.to_le_bytes());
                b.push(i.args.len() as u8);
                for a in &i.args {
                    b.extend(a.to_le_bytes());
                }
                b.extend(i.link.unwrap_or(u32::MAX).to_le_bytes());
                let issue = i.issue.as_deref().unwrap_or("").as_bytes();
                b.extend((issue.len() as u16).to_le_bytes());
                b.extend(issue);
            }
        }
        Ok(b)
    }
    pub(super) fn decode(bytes: &[u8]) -> Result<Self, String> {
        struct R<'a> {
            b: &'a [u8],
            at: usize,
        }
        impl<'a> R<'a> {
            fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
                let end = self.at.checked_add(n).ok_or("scheduler offset overflow")?;
                let v = self
                    .b
                    .get(self.at..end)
                    .ok_or("truncated scheduler cache")?;
                self.at = end;
                Ok(v)
            }
            fn u16(&mut self) -> Result<u16, String> {
                Ok(u16::from_le_bytes(self.take(2)?.try_into().unwrap()))
            }
            fn u32(&mut self) -> Result<u32, String> {
                Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
            }
        }
        let mut r = R { b: bytes, at: 0 };
        let entry = r.u16()?;
        let installed_content = r.u32()?;
        let count = usize::from(r.u16()?);
        if count > MAX_PROGRAMS {
            return Err("scheduler program limit exceeded".into());
        }
        let mut programs = Vec::new();
        let mut total = 0;
        for _ in 0..count {
            let name = r.take(4)?.try_into().unwrap();
            let resource = r.u16()?;
            let n = usize::from(r.u16()?);
            total += n;
            if n > 4096 || total > MAX_COMMANDS {
                return Err("scheduler command limit exceeded".into());
            }
            let mut commands = Vec::new();
            for _ in 0..n {
                let opcode = r.take(1)?[0];
                let delay = r.u16()? as i16;
                let duration = r.u16()?;
                let n = r.take(1)?[0];
                if n > 30 {
                    return Err("scheduler argument limit exceeded".into());
                }
                let mut args = Vec::new();
                for _ in 0..n {
                    args.push(r.u32()?);
                }
                let link = r.u32()?;
                let n = usize::from(r.u16()?);
                if n > 512 {
                    return Err("scheduler diagnostic limit exceeded".into());
                }
                let issue = std::str::from_utf8(r.take(n)?)
                    .map_err(|e| e.to_string())?
                    .to_owned();
                commands.push(Instruction {
                    opcode,
                    delay,
                    duration,
                    args,
                    link: (link != u32::MAX).then_some(link),
                    issue: (!issue.is_empty()).then_some(issue),
                });
            }
            programs.push(Program {
                name,
                resource,
                commands,
            });
        }
        if r.at != r.b.len() {
            return Err("trailing scheduler cache bytes".into());
        }
        Ok(Self {
            entry,
            installed_content,
            programs,
        })
    }
}

#[cfg(test)]
// Decimal fixtures retain the source-reported float values.
#[allow(clippy::excessive_precision)]
mod tests {
    use super::*;
    fn node(opcode: u8) -> Instruction {
        Instruction {
            opcode,
            delay: 0,
            duration: 1,
            args: Vec::new(),
            link: None,
            issue: None,
        }
    }
    fn push(mode: u16, value: u32) -> Instruction {
        let mut i = node(0x6b);
        i.args = vec![0x1c | ((mode as u32) << 16), value];
        i
    }
    fn op(value: u16) -> Instruction {
        let mut i = node(0x6b);
        i.args = vec![u32::from(value)];
        i
    }
    fn emit(generator: u32) -> Instruction {
        let mut i = node(2);
        i.args = vec![u32::from_le_bytes(*b"test")];
        i.link = Some(generator);
        i
    }
    fn call(opcode: u8, program: u32) -> Instruction {
        let mut i = node(opcode);
        i.link = Some(program);
        if opcode == 0x57 {
            i.args = vec![u32::from_le_bytes(*b"test")];
        }
        i
    }
    fn set(commands: Vec<Instruction>) -> ProgramSet {
        ProgramSet {
            entry: 0,
            programs: vec![Program {
                name: *b"main",
                resource: 0,
                commands,
            }],
            installed_content: 1,
        }
    }
    /// re714: an op 0x05 "play clip family" with its words 2-9.
    fn clip(tag: &[u8; 4], delay: i16, duration: u16, blend_in: u32, packed: u32) -> Instruction {
        let mut i = node(5);
        i.delay = delay;
        i.duration = duration;
        i.args = vec![
            u32::from_le_bytes(*tag),
            0,
            1f32.to_bits(),
            1f32.to_bits(),
            blend_in,
            packed,
            0,
            0,
        ];
        i
    }
    #[test]
    fn op05_clip_requests_are_recorded_on_the_tasks_own_actor() {
        // Berserk's shape: `cm0?` (D 60, one loop), then after 60 ticks
        // `cm1?` (D 128, blend-out 20, one loop).
        let program = set(vec![
            clip(b"cm0?", 60, 60, 0, 0x0001_0000),
            clip(b"cm1?", 0, 128, 10, 0x0001_0014),
        ]);
        let mut c = context();
        c.source.entity = 7;
        let out = program.evaluate(&c, 1800);
        assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
        let got: Vec<_> = out
            .motions
            .iter()
            .map(|m| {
                (
                    m.at,
                    m.actor,
                    m.tag,
                    m.duration,
                    m.blend_in,
                    m.blend_out,
                    m.loops,
                )
            })
            .collect();
        assert_eq!(
            got,
            [
                (0, 7, *b"cm0?", 60, 0, 0, 1),
                (60, 7, *b"cm1?", 128, 10, 20, 1)
            ]
        );
        assert_eq!(out.motions[1].family(), *b"cm1");
        assert_eq!(
            (out.motions[0].program, out.motions[0].resource),
            (*b"main", 0)
        );
        // Half mode and loop count come from word 7.
        let half = set(vec![clip(b"b10?", 0, 30, 10, 0x2003_000a)]).evaluate(&c, 1800);
        assert_eq!((half.motions[0].half, half.motions[0].loops), (2, 3));
        // A malformed request (blend-in high half set) is diagnosed, not played.
        let bad = set(vec![clip(b"cm0?", 0, 60, 0x0001_0000, 0)]).evaluate(&c, 1800);
        assert!(bad.motions.is_empty());
        assert!(bad.diagnostics[0].contains("op05"));
    }
    /// A step that only acts on an actor does not end a field routine: what
    /// follows it still runs. A weapon trail is handed out. Event callers
    /// still stop there.
    #[test]
    fn an_unpresented_actor_step_does_not_end_a_field_routine() {
        for opcode in (0..=255).filter(|op| actor_only(*op)) {
            let mut step = node(opcode);
            step.duration = 40;
            step.args = vec![0x3f61_3062; crate::action_effects::trail::WORDS];
            let program = set(vec![step, emit(0)]);
            let mut c = context();
            let launches = |e: &Evaluation| -> usize {
                e.tracks.iter().map(|t| t.schedule.launches().len()).sum()
            };
            c.skip_unpresented_2c = true;
            let out = program.evaluate(&c, 1800);
            assert_eq!(launches(&out), 1, "op {opcode:02x}");
            assert_eq!(out.trails.len(), usize::from(opcode == 0x2c));
            if opcode == 0x2c {
                assert_eq!((out.trails[0].tag, out.trails[0].duration), (*b"b0a?", 40));
                c.skip_unpresented_2c = false;
                assert_eq!(launches(&program.evaluate(&c, 1800)), 0);
            }
        }
    }
    #[test]
    fn presents_effects_is_decided_from_the_program_set() {
        // No-op ops and an unlinked wave: nothing on any path.
        let mut wave = node(0x0a);
        wave.link = None;
        let quiet = set(vec![node(0), node(1), wave.clone(), node(0x29)]);
        assert!(!quiet.presents_effects());
        let evaluation = quiet.evaluate_operations(&context(), 3600);
        assert!(evaluation.sounds.is_empty() && evaluation.transitions.is_empty());
        assert!(evaluation.tracks.iter().all(|t| t.commands.is_empty()));
        // Any linked launch, wave or stop, or any 3F, presents.
        assert!(set(vec![node(0), emit(0)]).presents_effects());
        for opcode in [0x0a, 0x0b, 0x53, 0x1e, 0x2d] {
            let mut i = node(opcode);
            i.link = Some(1);
            assert!(set(vec![i]).presents_effects(), "op{opcode:02x}");
        }
        assert!(set(vec![node(0x3f)]).presents_effects());
        // A linked launch behind a guard still presents: the test is the
        // program's, not one evaluation's.
        let guarded = set(vec![push(1, 0), node(0x64), emit(0), node(0x6a)]);
        assert!(guarded.presents_effects());
        // A child program's launch counts too.
        let mut parent = set(vec![call(0x3c, 1)]);
        parent.programs.push(Program {
            name: *b"kid ",
            resource: 0,
            commands: vec![emit(0)],
        });
        assert!(parent.presents_effects());
    }
    #[test]
    fn a_linked_60_plays_a_non_spatial_sound_and_an_unlinked_one_stays_silent() {
        // SPEC-event-player-bank-7d: `main` plays `5042` through op 60.
        let mut sound = node(0x60);
        sound.args = vec![u32::from_le_bytes(*b"5042"), 0, 0, 0, 0, 0];
        sound.delay = 4;
        let silent = set(vec![sound.clone(), emit(0)]);
        sound.link = Some(5042);
        let audible = set(vec![sound, emit(0)]);
        assert!(audible.presents_effects());
        assert!(!set(vec![node(0x60)]).presents_effects());
        let out = audible.evaluate_operations(&context(), 3600);
        assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
        assert_eq!(
            out.sounds,
            [Sound {
                at: 0,
                wave: 5042,
                swapped: false,
                target: 0,
                anchor: SoundAnchor::NonSpatial,
            }]
        );
        // The launch after it keeps its timeline: 60 never waits.
        assert_eq!(
            out.tracks[0].commands[0].at,
            silent.evaluate_operations(&context(), 3600).tracks[0].commands[0].at
        );
        assert!(silent
            .evaluate_operations(&context(), 3600)
            .sounds
            .is_empty());
    }
    #[test]
    fn operations_preserve_conditional_raw_proxy_and_parent_continuation_order() {
        let s = set(vec![
            node(0x23),
            emit(1),
            push(1, 1),
            node(0x64),
            node(0x69),
            emit(2),
            node(0x6a),
            node(0x18),
            emit(3),
        ]);
        let mut c = context();
        let target = holds::ActorHandle {
            entity: c.targets[0].actor.entity,
            generation: 3,
        };
        c.targets[0].actor.state = Some(target);
        let out = s.evaluate_operations(&c, 100);
        assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
        let launches: Vec<_> = out
            .operations
            .iter()
            .filter_map(|e| match &e.kind {
                OperationKind::Command(i) if i.opcode == 2 => {
                    Some((i.link.unwrap(), e.task, e.target))
                }
                _ => None,
            })
            .collect();
        assert_eq!(launches.len(), 3);
        assert_eq!(launches[0].0, 1);
        assert_eq!(launches[1].0, 3);
        assert_eq!(launches[2].0, 2);
        assert_eq!(
            launches[0].2,
            Endpoint::Proxy {
                serial: 1,
                actual: Some(target)
            }
        );
        assert_eq!(launches[1].2, Endpoint::Actor(Some(target)));
        assert_eq!(launches[2].2, launches[0].2);
        assert_ne!(launches[2].1, launches[0].1);
        assert!(out
            .operations
            .iter()
            .any(|e| e.task == launches[0].1 && matches!(e.kind, OperationKind::End)));
    }
    #[test]
    fn operations_child_actual_raw_and_swapped_endpoints_do_not_follow_parent() {
        let mut s = set(vec![
            node(0x23),
            call(3, 1),
            call(0x3c, 1),
            call(9, 1),
            node(0x18),
        ]);
        s.programs.push(Program {
            name: *b"chld",
            resource: 9,
            commands: vec![emit(7)],
        });
        let mut c = context();
        c.source.entity = 10;
        c.source.state = Some(holds::ActorHandle {
            entity: 10,
            generation: 1,
        });
        c.targets[0].actor.state = Some(holds::ActorHandle {
            entity: c.targets[0].actor.entity,
            generation: 2,
        });
        let out = s.evaluate_operations(&c, 100);
        assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
        let children: Vec<_> = out
            .operations
            .iter()
            .filter(|e| {
                matches!(
                    e.kind,
                    OperationKind::Begin {
                        parent: Some(_),
                        ..
                    }
                )
            })
            .collect();
        assert_eq!(children.len(), 3);
        assert!(matches!(children[0].target, Endpoint::Actor(Some(_))));
        assert!(matches!(children[1].target, Endpoint::Proxy { .. }));
        assert!(matches!(children[2].source, Endpoint::Proxy { .. }));
        assert!(matches!(children[2].target, Endpoint::Actor(Some(_))));
        assert!(s.evaluate(&c, 100).operations.is_empty());
    }
    #[test]
    fn owned_action_independent_proxy_instrument_consumers_never_retire_timeline() {
        let mut start = node(0x76);
        start.args = vec![1];
        let mut release = node(0x77);
        release.args = vec![1];
        let s = set(vec![node(0x22), start, release, emit(9)]);
        let out = s.evaluate(&context(), 300);
        assert_eq!(launches(&out), [(false, 0, 0, 9)]);
        assert_eq!(out.diagnostics.len(), 3);
        assert!(out
            .diagnostics
            .iter()
            .all(|d| d.contains("independent") && d.contains("continues")));
    }
    #[test]
    fn target_proxy_trace_retains_task_identity_and_is_opt_in() {
        let mut capture = node(0x23);
        capture.issue = Some("target proxy consumer unavailable".into());
        capture.delay = 5;
        let mut restore = node(0x18);
        restore.issue = Some("target proxy restore unavailable".into());
        let mut program = set(vec![capture, emit(7), call(3, 1), restore, emit(8)]);
        program.programs.push(Program {
            name: *b"chld",
            resource: 0,
            commands: vec![emit(9)],
        });
        let mut input = context();
        let actor = holds::ActorHandle {
            entity: 0x01000001,
            generation: 3,
        };
        input.targets[0].actor.state = Some(actor);

        let normal = program.evaluate(&input, 300);
        assert!(normal.proxy_trace.is_empty());
        assert!(normal
            .diagnostics
            .iter()
            .any(|d| d.contains("target proxy consumer unavailable")));
        assert!(launches(&normal).is_empty());

        input.trace_target_proxies = true;
        let trace = program.evaluate(&input, 300);
        assert_eq!(trace.proxy_trace.len(), 5);
        let events = &trace.proxy_trace;
        assert_eq!(
            (events[0].at, events[0].kind, events[0].actor),
            (0, ProxyTraceKind::Capture, Some(actor))
        );
        assert_eq!(
            (events[1].at, events[1].kind),
            (5, ProxyTraceKind::Launch { generator: 7 })
        );
        assert_eq!(
            (events[2].at, events[2].kind),
            (5, ProxyTraceKind::Launch { generator: 9 })
        );
        assert_ne!(events[2].owner, events[0].owner);
        assert_eq!((events[3].at, events[3].kind), (5, ProxyTraceKind::Restore));
        assert_eq!(
            (events[4].at, events[4].kind),
            (5, ProxyTraceKind::Launch { generator: 8 })
        );
        assert!(events.iter().all(|e| e.actor == Some(actor)));
        assert!(events
            .iter()
            .enumerate()
            .all(|(i, e)| i == 2 || e.owner == events[0].owner));
    }
    #[test]
    fn diagnostic_color_trace_is_bounded_and_keeps_raw_timing() {
        let mut color = node(0x2a);
        color.args = vec![0x8000_80ff, 0];
        color.duration = 30;
        color.delay = 7;
        color.issue = Some("actor color consumer unavailable".into());
        let program = set(vec![color.clone(), emit(4)]);
        let mut input = context();
        assert!(program.evaluate(&input, 300).proxy_trace.is_empty());
        input.trace_target_proxies = true;
        let traced = program.evaluate(&input, 300);
        assert_eq!(
            traced.proxy_trace[0].kind,
            ProxyTraceKind::ColorDrive {
                color: 0x8000_80ff,
                parameter: 0,
                duration: 30,
            }
        );
        assert_eq!((traced.proxy_trace[0].at, traced.proxy_trace[1].at), (0, 7));
        color.args.pop();
        let malformed = set(vec![color, emit(4)]).evaluate(&input, 300);
        assert!(malformed.proxy_trace.is_empty());
        assert!(launches(&malformed).is_empty());
        assert!(malformed
            .diagnostics
            .iter()
            .any(|d| d.contains("two payload words")));
    }
    #[test]
    fn owned_action_ranged_mode_matrix_and_missing_selection_keep_caller_timing() {
        for (class, mode, expected) in [
            (6, 1, Some(*b"lc00")),
            (6, 0, Some(*b"lc06")),
            (6, 2, Some(*b"lc10")),
            (1, 1, Some(*b"lc01")),
            (11, 2, Some(*b"lc11")),
            (-1, 1, None),
            (-1, 0, None),
            (-1, 2, Some(*b"lc10")),
        ] {
            assert_eq!(ranged_name(false, mode, class), expected);
        }
        assert_eq!(ranged_name(true, 1, 2), Some(*b"ls02"));
        let mut dynamic = node(0x76);
        dynamic.args = vec![1];
        let mut s = set(vec![push(1, 0x11), push(1, 7), op(0x14), dynamic, emit(9)]);
        s.programs.push(Program {
            name: *b"lc00",
            resource: 1,
            commands: vec![
                push(3, 0x11),
                node(0x64),
                node(0x69),
                emit(7),
                node(0x6a),
                node(0x67),
                node(0x69),
                emit(0),
                node(0x6a),
            ],
        });
        let mut c = context();
        c.source.invocation = Some(Invocation {
            resources: vec![1],
            ranged_class: Some(6),
            selection_suppressed: Some(false),
        });
        let out = s.evaluate(&c, 300);
        assert_eq!(out.calls[0].name, *b"lc00");
        assert!(launches(&out).contains(&(false, 0, 0, 0)));
        assert!(launches(&out).contains(&(false, 0, 0, 9)));
        assert!(!launches(&out).iter().any(|l| l.3 == 7));
        c.source.invocation.as_mut().unwrap().resources.clear();
        assert_eq!(launches(&s.evaluate(&c, 300)), [(false, 0, 0, 9)]);
        c.source.invocation.as_mut().unwrap().resources.push(1);
        c.source.invocation.as_mut().unwrap().selection_suppressed = Some(true);
        assert_eq!(launches(&s.evaluate(&c, 300)), [(false, 0, 0, 9)]);
    }
    #[test]
    fn owned_action_actor_hook_uses_selected_head_not_other_same_named_resource() {
        let mut hook = node(0x57);
        hook.args = vec![u32::from_le_bytes(*b"vsng")];
        hook.link = Some(1);
        let mut s = set(vec![hook, emit(9)]);
        s.programs.push(Program {
            name: *b"vsng",
            resource: 3,
            commands: vec![emit(1)],
        });
        s.programs.push(Program {
            name: *b"vsng",
            resource: 4,
            commands: vec![emit(2)],
        });
        let mut c = context();
        c.source.invocation = Some(Invocation {
            resources: vec![4, 1, u16::MAX],
            ranged_class: None,
            selection_suppressed: Some(false),
        });
        let out = s.evaluate(&c, 300);
        assert_eq!(out.calls[0].resource, 4);
        assert!(launches(&out).contains(&(false, 0, 0, 2)));
        assert!(!launches(&out).iter().any(|l| l.3 == 1));
        c.source.invocation.as_mut().unwrap().resources = vec![5, 1, u16::MAX];
        assert_eq!(
            launches(&s.evaluate(&c, 300)),
            [(false, 0, 0, 9)],
            "absent selected head must not use another head fallback"
        );
    }
    #[test]
    fn owned_action_song89_preserves_instrument_birth_after_sixty_ticks() {
        let mut head = node(0x89);
        head.duration = 800;
        head.args = vec![0];
        let mut draw = node(5);
        draw.duration = 60;
        draw.delay = 60;
        let mut s = set(vec![head, draw, emit(1)]);
        let out = s.evaluate(&context(), 900);
        assert_eq!(launches(&out), [(false, 0, 60, 1)]);
        assert!(out
            .diagnostics
            .iter()
            .any(|d| d.contains("head-look") && d.contains("continues")));
        s.programs[0].commands[0].issue = Some("legacy cache unsupported89".into());
        assert_eq!(
            launches(&s.evaluate(&context(), 900)),
            [(false, 0, 60, 1)],
            "old cache independent-consumer diagnostic must not retire instrument"
        );
    }
    fn reaction(opcode: u8, duration: u16, delay: i16, scale: f32, direction: u32) -> Instruction {
        let mut i = node(opcode);
        i.duration = duration;
        i.delay = delay;
        i.args = vec![
            scale.to_bits(),
            1f32.to_bits(),
            2,
            1f32.to_bits(),
            36f32.to_bits(),
            direction,
            0,
        ];
        i
    }
    fn reaction_context(category: Option<u32>) -> Context {
        let mut c = context();
        c.source.entity = 101;
        c.targets[0].actor.entity = 202;
        let flags = ReactionActor {
            state_backed: true,
            suppressed: false,
            excluded: false,
            alternate: false,
        };
        c.source.reaction = Some(flags);
        c.targets[0].actor.reaction = Some(flags);
        if let Some(category) = category {
            c.targets[0]
                .variables
                .insert(0x2c, Value::Unsigned(category));
        }
        c
    }
    fn shared_cursor_fixture(child_delay: i16, same_target: bool) -> (ProgramSet, Context) {
        let mut c = reaction_context(None);
        let mut second = c.targets[0].clone();
        second.actor.entity = 303;
        if !same_target {
            c.targets.push(second);
        }
        c.results = Some(vec![
            RetainedResult {
                target: 0,
                variables: BTreeMap::from([(0x2c, Value::Unsigned(1))]),
            },
            RetainedResult {
                target: usize::from(!same_target),
                variables: BTreeMap::from([(0x2c, Value::Unsigned(7))]),
            },
        ]);
        let mut s = set(vec![node(0x31), call(3, 1), node(0x32)]);
        let mut wait = node(0);
        wait.delay = child_delay;
        s.programs.push(Program {
            name: *b"chld",
            resource: 0,
            commands: vec![wait, reaction(0x25, 1, 0, 1., 1)],
        });
        (s, c)
    }
    #[test]
    fn primary_result_two_children_share_flags_and_do_not_advance_vm_cursor() {
        let (_, c) = shared_cursor_fixture(0, false);
        let mut s = set(vec![
            call(3, 1),
            call(3, 1),
            call(3, 1),
            reaction(0x25, 1, 0, 1., 1),
        ]);
        s.programs.push(Program {
            name: *b"mdam",
            resource: 0,
            commands: vec![node(0x2b), node(0)],
        });
        let out = s.evaluate_operations(&c, 100);
        assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
        assert_eq!(
            out.primary_results
                .iter()
                .map(|r| r.record)
                .collect::<Vec<_>>(),
            [0, 1]
        );
        assert_eq!(
            out.primary_results[0].recipient.as_ref().unwrap().entity,
            202
        );
        assert_eq!(
            out.primary_results[1].recipient.as_ref().unwrap().entity,
            303
        );
        assert_eq!(
            out.reactions[0].category,
            Some(1),
            "2B must not advance VM cursor"
        );
        assert_eq!(
            out.operations
                .iter()
                .filter(|e| matches!(e.kind, OperationKind::PrimaryResult(_)))
                .count(),
            2
        );
        let mut no_context = c.clone();
        no_context.retained = false;
        assert!(s
            .evaluate_operations(&no_context, 100)
            .primary_results
            .is_empty());
    }
    #[test]
    fn empty_retained_results_continue_past_2b_without_output_or_abort() {
        let mut c = context();
        c.results = Some(Vec::new());
        let s = set(vec![node(0x2b), emit(17)]);
        let out = s.evaluate_operations(&c, 100);
        assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
        assert!(out.primary_results.is_empty());
        assert_eq!(launches(&out), [(false, 0, 0, 17)]);
        assert!(!out.operations.iter().any(|op| matches!(
            op.kind,
            OperationKind::Abort | OperationKind::PrimaryResult(_)
        )));
    }
    #[test]
    fn primary_result_holes_use_separate_presentation_ordinals() {
        let (_, c) = shared_cursor_fixture(0, false);
        let mut c = c;
        c.results.as_mut().unwrap().push(RetainedResult {
            target: 1,
            variables: BTreeMap::new(),
        });
        let t = Task {
            id: 1,
            program: 0,
            pc: 0,
            at: 7,
            swapped: false,
            target: 0,
            raw_source: Endpoint::Actor(None),
            raw_target: Endpoint::Actor(None),
            scheduler_speed: 1.,
            result_context: 0,
            locals: Default::default(),
            stack: Vec::new(),
            loop_start: None,
            suppress_delay: false,
        };
        let mut state = PrimaryState {
            processed: 3,
            next: 0,
            previous: 0,
        };
        let result = consume_primary(&c, &mut state, &t).unwrap();
        assert_eq!(
            (result.record, result.previous_ordinal, result.next_ordinal),
            (2, 0, 1)
        );
        assert_eq!((state.processed, state.previous, state.next), (7, 0, 1));
        assert!(consume_primary(&c, &mut state, &t).is_none());
        state.processed = u64::MAX;
        assert!(consume_primary(&c, &mut state, &t).is_none());
    }
    #[test]
    fn conditional_clone_shares_retained_cursor_but_keeps_its_endpoint() {
        let (_, c) = shared_cursor_fixture(0, false);
        let mut wait = node(0);
        wait.delay = 5;
        let s = set(vec![
            push(1, 1),
            node(0x64),
            node(0x69),
            wait,
            reaction(0x25, 1, 0, 1., 1),
            node(0x6a),
            node(0x31),
            node(0x32),
        ]);
        let out = s.evaluate_operations(&c, 100);
        assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
        assert_eq!(out.reactions.len(), 1);
        assert_eq!(
            (out.reactions[0].recipient, out.reactions[0].category),
            (202, Some(3))
        );
    }
    #[test]
    fn ordinary03_shares_result_cursor_but_retains_its_endpoint() {
        let (s, c) = shared_cursor_fixture(5, false);
        let out = s.evaluate(&c, 100);
        assert_eq!(
            out.reactions
                .iter()
                .map(|r| (r.at, r.recipient, r.category))
                .collect::<Vec<_>>(),
            vec![(5, 202, Some(3)), (5, 303, Some(3))]
        );
        assert_eq!(
            result_variables(&c, usize::MAX).unwrap()[&0x2c],
            Value::Unsigned(7),
            "exhausted positive cursor clamps to the final full-width result"
        );
        let (s, c) = shared_cursor_fixture(0, false);
        let out = s.evaluate(&c, 100);
        assert_eq!(
            out.reactions
                .iter()
                .map(|r| (r.recipient, r.category))
                .collect::<Vec<_>>(),
            vec![(202, Some(1)), (303, Some(3))],
            "the initial child update precedes parent 32 advancement"
        );
    }
    #[test]
    fn marker31_does_not_reset_child_endpoint_or_shared_cursor() {
        let (mut s, c) = shared_cursor_fixture(0, false);
        s.programs[1].commands.insert(0, node(0x31));
        let out = s.evaluate(&c, 100);
        assert_eq!(
            out.reactions
                .iter()
                .map(|r| (r.recipient, r.category))
                .collect::<Vec<_>>(),
            vec![(202, Some(1)), (303, Some(3))]
        );
    }
    #[test]
    fn normalized_single_target_results_advance_without_replacing_endpoint() {
        let (s, c) = shared_cursor_fixture(0, true);
        let out = s.evaluate(&c, 100);
        assert_eq!(
            out.reactions
                .iter()
                .map(|r| (r.recipient, r.category))
                .collect::<Vec<_>>(),
            vec![(202, Some(1)), (202, Some(3))]
        );
        let mut empty = c.clone();
        empty.results = Some(Vec::new());
        assert!(!s
            .evaluate(&empty, 100)
            .diagnostics
            .iter()
            .any(|d| d.contains("invalid scheduler evaluation context")));
        let (_, mut wrong_first) = shared_cursor_fixture(0, false);
        wrong_first.results.as_mut().unwrap()[0].target = 1;
        assert!(
            s.evaluate(&wrong_first, 100)
                .diagnostics
                .iter()
                .any(|d| d.contains("invalid scheduler evaluation context")),
            "an explicit first result cannot claim a different initial endpoint"
        );
        let (_, mut oversized) = shared_cursor_fixture(0, false);
        oversized.results.as_mut().unwrap()[0].variables =
            (0..65).map(|id| (id, Value::Unsigned(id))).collect();
        assert!(
            s.evaluate(&oversized, 100)
                .diagnostics
                .iter()
                .any(|d| d.contains("invalid scheduler evaluation context")),
            "an explicit result cannot exceed its bounded field census"
        );
        let mut unknown = c;
        unknown.results.as_mut().unwrap()[1].variables.clear();
        let out = s.evaluate(&unknown, 100);
        assert_eq!(
            out.reactions[1].category, None,
            "unknown effectB must not become absent-context category1"
        );
    }
    #[test]
    fn owned_action_stone25_retains_exact_reaction_ticks_and_nonblocking_delays() {
        let mut begin = node(0);
        begin.delay = 37;
        let mut hit = emit(0);
        hit.delay = 23;
        let mut late = emit(1);
        late.delay = 44;
        let mut mdam = call(3, 1);
        mdam.delay = 32;
        let mut end = node(0);
        end.delay = 14;
        let mut s = set(vec![
            begin,
            reaction(0x25, 27, 7, 0.8000000715, 1),
            hit,
            reaction(0x25, 23, 71, 0.7000001073, 2),
            reaction(0x25, 19, 16, 1., 1),
            late,
            mdam,
            call(3, 2),
            end,
        ]);
        s.programs.push(Program {
            name: *b"mdam",
            resource: 0,
            commands: Vec::new(),
        });
        s.programs.push(Program {
            name: *b"proc",
            resource: 0,
            commands: Vec::new(),
        });
        let mut c = reaction_context(Some(1));
        c.targets[0].variables.insert(0x28, Value::Unsigned(3));
        let out = s.evaluate(&c, 300);
        assert_eq!(
            out.reactions.iter().map(|r| r.at).collect::<Vec<_>>(),
            [37, 67, 138]
        );
        assert_eq!(launches(&out), [(false, 0, 44, 0), (false, 0, 154, 1)]);
        assert_eq!(
            out.calls.iter().map(|c| (c.at, c.name)).collect::<Vec<_>>(),
            [(198, *b"mdam"), (230, *b"proc")]
        );
        assert_eq!(
            out.reactions
                .iter()
                .map(|r| r.recipient)
                .collect::<Vec<_>>(),
            [202; 3]
        );
        assert!(out
            .holds
            .iter()
            .any(|h| h.owner == 0 && h.at == 244 && h.kind == holds::Kind::Destroy));
        for (request, (duration, family, scale)) in out.reactions.iter().zip([
            (27, *b"dfi?", 0.20),
            (23, *b"dbi?", 0.175),
            (19, *b"dfi?", 0.25),
        ]) {
            let resolved = request.resolve(None).unwrap().unwrap();
            assert_eq!(resolved.slot, 5);
            assert_eq!(resolved.authored_duration, duration);
            assert_eq!(resolved.family, family);
            assert!((f32::from_bits(resolved.fields[0]) - scale).abs() < 1e-6);
            assert_eq!(resolved.fields[1..], request.fields[1..]);
        }
        c.targets[0].variables.insert(0x2c, Value::Unsigned(3));
        let strongest = s.evaluate(&c, 300);
        assert!(
            (f32::from_bits(
                strongest.reactions[0]
                    .resolve(None)
                    .unwrap()
                    .unwrap()
                    .fields[0]
            ) - 0.8000000715)
                .abs()
                < 1e-6
        );
        s.programs[0].commands[1].issue = Some("legacy unsupported25".into());
        assert_eq!(s.evaluate(&c, 300).reactions.len(), 3);
    }
    #[test]
    fn owned_action_reaction_roles_flags_and_missing_context_do_not_guess_damage() {
        let mut s = set(vec![
            reaction(0x21, 27, 0, 0.8, 1),
            reaction(0x25, 27, 0, 0.8, 1),
            call(9, 1),
            emit(9),
        ]);
        s.programs.push(Program {
            name: *b"tgt0",
            resource: 0,
            commands: vec![reaction(0x25, 27, 0, 0.8, 2)],
        });
        let mut c = reaction_context(Some(1));
        let out = s.evaluate(&c, 300);
        assert_eq!(
            out.reactions
                .iter()
                .map(|r| (r.recipient, r.other))
                .collect::<Vec<_>>(),
            [(101, 202), (202, 101), (101, 202)]
        );
        c.targets[0].variables.insert(0x2c, Value::Unsigned(0));
        assert!(s
            .evaluate(&c, 300)
            .reactions
            .iter()
            .all(|r| r.resolve(None).unwrap().is_none()));
        c.retained = false;
        assert_eq!(s.evaluate(&c, 300).reactions[0].category, Some(1));
        c.retained = true;
        c.targets[0].variables.remove(&0x2c);
        let unknown = s.evaluate(&c, 300);
        assert_eq!(unknown.reactions[0].category, None);
        assert!(unknown.reactions[0].resolve(None).is_err());
        c.source.reaction.as_mut().unwrap().state_backed = false;
        let unbacked = s.evaluate(&c, 300);
        assert_eq!(
            f32::from_bits(unbacked.reactions[0].resolve(None).unwrap().unwrap().fields[0]),
            0.8
        );
        c.source.reaction.as_mut().unwrap().suppressed = true;
        let scheduled = s.evaluate(&c, 300);
        assert!(
            scheduled.reactions.iter().any(|r| r.recipient == 101),
            "a temporary evaluation-time veto must not discard future requests"
        );
        assert!(scheduled
            .reactions
            .iter()
            .filter(|r| r.recipient == 101)
            .all(|r| r.resolve(None).unwrap().is_none()));
        c.targets.clear();
        assert!(s.evaluate(&c, 300).reactions.is_empty());
        assert!(launches(&s.evaluate(&c, 300)).contains(&(false, 0, 0, 9)));
    }
    #[test]
    fn owned_action_reaction_auto_direction_zero_boundary_and_alternate_are_explicit() {
        let mut c = reaction_context(Some(1));
        c.targets[0].actor.reaction.as_mut().unwrap().alternate = true;
        let s = set(vec![reaction(0x25, 27, 0, 0.8, 0)]);
        let out = s.evaluate(&c, 300);
        let r = &out.reactions[0];
        assert_eq!(r.resolve(Some(1.)).unwrap().unwrap().family, *b"dfm?");
        assert_eq!(r.resolve(Some(0.)).unwrap().unwrap().family, *b"dfm?");
        assert_eq!(r.resolve(Some(-1.)).unwrap().unwrap().family, *b"dfm?");
        assert_eq!(r.resolve(None).unwrap().unwrap().family, *b"dfm?");
        c.targets[0].actor.reaction.as_mut().unwrap().alternate = false;
        let out = s.evaluate(&c, 300);
        let ordinary = &out.reactions[0];
        assert_eq!(
            ordinary.resolve(Some(0.)).unwrap().unwrap().family,
            *b"dbi?"
        );
        assert_eq!(
            ordinary.resolve(Some(1.)).unwrap().unwrap().family,
            *b"dfi?"
        );
        assert!(ordinary.resolve(None).is_err());
    }
    #[test]
    fn owned_action_native_reaction_numeric_suppressions_do_not_alias_busy20() {
        let state = NativeReactionState {
            state_backed: true,
            state_code: 0,
            suppression_byte: 0,
            extra_control_holds: 0,
            busy_holds: 99,
            motion_suppressed: false,
            one_shot_finished: false,
            alternate: false,
        };
        assert!(
            !state.actor().excluded,
            "20 busy counter must not suppress reaction"
        );
        for code in [2, 3, 5, 85] {
            assert!(
                NativeReactionState {
                    state_code: code,
                    ..state
                }
                .actor()
                .excluded
            );
        }
        for code in [2, 3] {
            assert!(
                !NativeReactionState {
                    state_code: code,
                    state_backed: false,
                    ..state
                }
                .actor()
                .excluded
            );
        }
        for code in [5, 85] {
            assert!(
                NativeReactionState {
                    state_code: code,
                    state_backed: false,
                    ..state
                }
                .actor()
                .excluded
            );
        }
        assert!(
            NativeReactionState {
                extra_control_holds: 1,
                ..state
            }
            .actor()
            .excluded
        );
        assert!(
            NativeReactionState {
                suppression_byte: 1,
                ..state
            }
            .actor()
            .suppressed
        );
        assert!(
            NativeReactionState {
                motion_suppressed: true,
                ..state
            }
            .actor()
            .excluded
        );
        assert!(
            !NativeReactionState {
                motion_suppressed: true,
                one_shot_finished: true,
                ..state
            }
            .actor()
            .excluded
        );
    }
    fn context() -> Context {
        Context {
            targets: vec![Target {
                actor: Actor {
                    entity: 0x01000001,
                    ..Default::default()
                },
                ..Default::default()
            }],
            enabled_content: 1,
            seed: 71,
            ..Default::default()
        }
    }
    fn launches(out: &Evaluation) -> Vec<(bool, usize, u16, usize)> {
        let mut events = out
            .tracks
            .iter()
            .flat_map(|t| {
                t.schedule
                    .launches()
                    .iter()
                    .map(move |l| (t.swapped, t.target, l.at(), l.generator()))
            })
            .collect::<Vec<_>>();
        events.sort();
        events
    }
    #[test]
    fn owned_action_guarded_crtl_arms_and_false_without_else() {
        // Resident crtl behavior: effectA&2, then original source PC ->hi14,
        // otherwise hi29. This is a forked nested guard, not flattened arms.
        let s = set(vec![
            push(3, 0x2b),
            push(1, 2),
            op(0x11),
            node(0x64),
            node(0x69),
            push(3, 0x38),
            node(0x65),
            node(0x69),
            emit(14),
            node(0x6a),
            node(0x67),
            node(0x69),
            emit(29),
            node(0x6a),
            node(0x6a),
        ]);
        let mut c = context();
        c.targets[0].variables.insert(0x2b, Value::Signed(2));
        let pc = s.evaluate(&c, 300);
        assert!(pc.diagnostics.is_empty(), "{:?}", pc.diagnostics);
        assert_eq!(launches(&pc), [(false, 0, 0, 14)]);
        c.source.entity = 0x01000002;
        assert_eq!(launches(&s.evaluate(&c, 300)), [(false, 0, 0, 29)]);
        c.targets[0].variables.insert(0x2b, Value::Signed(0));
        assert!(s.evaluate(&c, 300).tracks.is_empty());
    }
    #[test]
    fn owned_action_guarded_nested_else_if_and_delays_after_launch() {
        // atpr's else-if nesting. A selected launch precedes its15tick delay.
        let mut first = emit(3);
        first.delay = 15;
        let s = set(vec![
            push(3, 0x2f),
            push(1, 1),
            op(0x0c),
            node(0x64),
            node(0x69),
            first,
            node(0x6a),
            node(0x67),
            node(0x69),
            push(3, 0x2f),
            push(1, 2),
            op(0x0c),
            node(0x64),
            node(0x69),
            emit(5),
            node(0x6a),
            node(0x67),
            node(0x69),
            emit(9),
            node(0x6a),
            node(0x6a),
        ]);
        for (value, generator) in [(1, 3), (2, 5), (3, 9)] {
            let mut c = context();
            c.targets[0].variables.insert(0x2f, Value::Signed(value));
            let out = s.evaluate(&c, 300);
            assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
            assert_eq!(launches(&out), [(false, 0, 0, generator)]);
        }
    }
    #[test]
    fn owned_action_guarded_children_run_concurrently_and_outlive_parent() {
        let mut wait = node(0);
        wait.delay = 40;
        let mut recursive_continuation = emit(2);
        recursive_continuation.delay = 12;
        let s = set(vec![
            push(1, 1),
            node(0x64),
            node(0x69),
            wait,
            emit(1),
            node(0x6a),
            recursive_continuation,
            emit(3),
        ]);
        let out = s.evaluate(&context(), 300);
        assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
        assert_eq!(
            launches(&out),
            [(false, 0, 0, 2), (false, 0, 0, 3), (false, 0, 40, 1)]
        );
    }
    #[test]
    fn owned_action_guarded_locals_copy_but_stack_does_not_survive_wait() {
        // Store local11=7. Child changes its copy to8; parent's guard keeps7.
        let s = set(vec![
            push(1, 0x11),
            push(1, 7),
            op(0x14),
            node(0x64),
            node(0x69),
            push(1, 0x11),
            push(1, 8),
            op(0x14),
            node(0x6a),
            push(3, 0x11),
            push(1, 7),
            op(0x0c),
            node(0x64),
            node(0x69),
            emit(7),
            node(0x6a),
        ]);
        let out = s.evaluate(&context(), 300);
        assert!(out.diagnostics.is_empty());
        assert_eq!(launches(&out), [(false, 0, 0, 7)]);
        let mut wait = push(1, 5);
        wait.delay = 1;
        let out = set(vec![wait, push(1, 2), op(7), emit(99)]).evaluate(&context(), 300);
        assert!(out.tracks.is_empty());
        assert!(out.diagnostics[0].contains("underflow"));
    }
    #[test]
    fn owned_action_guarded_types_wrapping_comparisons_and_division_guards() {
        assert_eq!(Value::Float(-1.9).unsigned().unwrap(), u32::MAX);
        assert_eq!(Value::Float(1.9).unsigned().unwrap(), 1);
        assert!(Value::Float(f32::INFINITY).unsigned().is_err());
        let floats = set(vec![
            push(1, u32::MAX),
            push(1, 0),
            op(0x12),
            push(2, (-1.9f32).to_bits()),
            op(0x0c),
            node(0x64),
            node(0x69),
            emit(31),
            node(0x6a),
        ])
        .evaluate(&context(), 300);
        assert!(floats.diagnostics.is_empty());
        assert_eq!(launches(&floats), [(false, 0, 0, 31)]);
        assert_eq!(
            arithmetic(7, Value::Signed(i32::MAX), Value::Signed(1)).unwrap(),
            Value::Signed(i32::MIN)
        );
        assert_eq!(
            arithmetic(6, Value::Signed(-2), Value::Unsigned(2)).unwrap(),
            Value::Signed(i32::MAX)
        );
        assert!(arithmetic(6, Value::Signed(i32::MIN), Value::Signed(-1)).is_err());
        assert!(arithmetic(6, Value::Float(1.), Value::Signed(0)).is_err());
        let s = set(vec![
            push(1, 0x11),
            push(1, u32::MAX),
            push(1, 0),
            op(0x12),
            op(0x14),
            push(1, u32::MAX),
            op(0x0c),
            node(0x64),
            node(0x69),
            emit(1),
            node(0x6a),
        ]);
        let out = s.evaluate(&context(), 300);
        assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
        assert_eq!(launches(&out), [(false, 0, 0, 1)]);
        let out = set(vec![push(2, f32::NAN.to_bits())]).evaluate(&context(), 300);
        assert!(out.diagnostics[0].contains("nonfinite"));
    }
    #[test]
    fn owned_action_guarded_target_results_and_swapped_actor_context_are_frozen() {
        let mut s = set(vec![node(0x31), call(9, 1), node(0x32)]);
        s.programs.push(Program {
            name: *b"hit0",
            resource: 0,
            commands: vec![
                push(3, 0x28),
                push(1, 0),
                op(0x0c),
                node(0x64),
                node(0x69),
                push(3, 0x38),
                push(3, 0x39),
                op(0x11),
                node(0x64),
                node(0x69),
                emit(10),
                node(0x6a),
                node(0x6a),
                node(0x67),
                node(0x69),
                emit(20),
                node(0x6a),
            ],
        });
        let mut c = context();
        c.targets.push(Target {
            actor: Actor {
                entity: 0x01000002,
                ..Default::default()
            },
            ..Default::default()
        });
        c.targets[0].variables.insert(0x28, Value::Unsigned(0));
        c.targets[1].variables.insert(0x28, Value::Unsigned(1));
        let out = s.evaluate(&c, 300);
        assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
        assert_eq!(launches(&out), [(true, 0, 0, 10), (true, 1, 0, 20)]);
    }
    #[test]
    fn owned_action_guarded_actor_predicates_require_explicit_host_joins() {
        let s = set(vec![
            push(3, 0x3d),
            node(0x64),
            node(0x69),
            emit(1),
            node(0x6a),
        ]);
        let out = s.evaluate(&context(), 300);
        assert!(out.tracks.is_empty());
        assert!(out.diagnostics[0].contains("explicit host join"));
        let mut c = context();
        c.source.predicates[3] = Some(Value::Signed(1));
        assert_eq!(launches(&s.evaluate(&c, 300)), [(false, 0, 0, 1)]);
        let out = set(vec![
            push(3, 0xffff),
            node(0x64),
            node(0x69),
            emit(1),
            node(0x6a),
        ])
        .evaluate(&c, 300);
        assert!(out.tracks.is_empty());
        assert!(out.diagnostics.is_empty());
    }
    #[test]
    fn owned_action_random_one_physical_alternative_preserves_weights_and_terminator_clock() {
        let mut sounds = vec![node(0x3d), node(0x50)];
        for wave in [3003, 3002, 3001] {
            let mut i = node(0x0a);
            i.link = Some(wave);
            sounds.push(i);
        }
        sounds.last_mut().unwrap().delay = 1;
        sounds.push(node(0x3e));
        sounds.push(emit(5));
        let s = set(sounds);
        let mut silent = false;
        let mut audible = false;
        for seed in 0..64 {
            let mut c = context();
            c.seed = seed;
            let out = s.evaluate(&c, 300);
            assert!(out.diagnostics.is_empty());
            assert!(out.sounds.len() <= 1);
            silent |= out.sounds.is_empty();
            audible |= !out.sounds.is_empty();
            assert_eq!(launches(&out), [(false, 0, 0, 5)]);
            assert_eq!(out, s.evaluate(&c, 300));
        }
        assert!(silent && audible, "NOP remains a real selection weight");
        let mut c = context();
        c.enabled_content = 0;
        assert!(s.evaluate(&c, 300).sounds.is_empty());
        c.enabled_content = 1;
        let mut absent = s.clone();
        absent.installed_content = 0;
        assert!(absent.evaluate(&c, 300).sounds.is_empty());
    }
    #[test]
    fn owned_action_random_af_uses_global_content_bit_mod32() {
        let mut opener = node(0xaf);
        opener.args = vec![35];
        let mut sound = node(0x0a);
        sound.link = Some(19);
        let mut s = set(vec![opener, sound, node(0x3e)]);
        let mut c = context();
        s.installed_content = 8;
        c.enabled_content = 8;
        assert_eq!(s.evaluate(&c, 300).sounds.len(), 1);
        c.enabled_content = 1;
        assert!(s.evaluate(&c, 300).sounds.is_empty());
    }
    #[test]
    fn owned_action_guarded_malformed_blocks_and_unsupported_control_are_diagnosed() {
        for commands in [
            vec![node(0x64)],
            vec![push(1, 1), node(0x64), node(0x69), emit(1)],
            vec![node(0x3d), emit(1)],
            vec![node(0x3d), node(0xaf), node(0x3e)],
            vec![node(0x3d), node(0x64), node(0x3e)],
        ] {
            let out = set(commands).evaluate(&context(), 300);
            assert!(!out.diagnostics.is_empty());
            assert!(out.tracks.is_empty());
        }
        let mut unknown = node(0x6b);
        unknown.args = vec![0x1c | (4 << 16), 5];
        assert!(set(vec![unknown]).evaluate(&context(), 300).diagnostics[0]
            .contains("unsupported numeric push mode"));
    }
    #[test]
    fn owned_action_numeric_cleanup_is_a_generator_resource_not_a_wave() {
        let mut i = node(0x2d);
        i.args = vec![u32::from_le_bytes(*b"5017")];
        i.link = Some(0);
        let out = set(vec![i]).evaluate(&context(), 300);
        assert!(out.sounds.is_empty());
        assert_eq!(out.tracks[0].commands[0].op, ActionOp::SoftStop(0));
        let mut invalid = set(vec![node(0x2d)]);
        invalid.programs[0].commands[0].link = Some(5017);
        assert!(invalid.validate(1).is_err());
    }
    #[test]
    fn owned_action_hold59_source_roles_release_and_old_cache_continue() {
        let source = holds::ActorHandle {
            entity: 101,
            generation: 1,
        };
        let target = holds::ActorHandle {
            entity: 202,
            generation: 2,
        };
        let mut c = context();
        c.source = Actor {
            entity: source.entity,
            state: Some(source),
            ..Default::default()
        };
        c.targets[0].actor = Actor {
            entity: target.entity,
            state: Some(target),
            ..Default::default()
        };
        let mut plain = node(0x1f);
        plain.duration = 10;
        plain.issue = Some("Action scheduler op1f is not yet presented".into());
        let mut control = node(0x59);
        control.duration = 2;
        let mut wait = node(0);
        wait.delay = 8;
        let out = set(vec![plain, control, wait, emit(9)]).evaluate(&c, 30);
        assert_eq!(launches(&out), [(false, 0, 8, 9)]);
        let mut book = holds::Book::default();
        book.register_instance(1);
        book.reconcile_actors([source, target]);
        for e in out.holds.iter().filter(|e| e.at == 0) {
            book.apply(1, *e);
        }
        assert_eq!(
            (book.state(source).count, book.state(source).control_count),
            (2, 1)
        );
        assert_eq!(
            book.state(target).count,
            0,
            "1F/59 bind current source, not target"
        );
        book.advance(2.).unwrap();
        assert_eq!(book.state(source).control_count, 1);
        book.advance(1.).unwrap();
        assert_eq!(
            (book.state(source).count, book.state(source).control_count),
            (1, 0)
        );
        book.advance(5.).unwrap();
        for e in out.holds.iter().filter(|e| e.at == 8) {
            book.apply(1, *e);
        }
        assert_eq!(
            (book.state(source).count, book.state(source).control_count),
            (0, 0),
            "parent retirement releases owned source tasks once"
        );
    }
    #[test]
    fn owned_action_actor_holds_do_not_retire_or_block_particle_timeline() {
        let mut stone_hold = node(0x20);
        stone_hold.duration = 196;
        let mut wait = node(0);
        wait.delay = 2;
        let mut cure_hold = node(0x56);
        cure_hold.duration = 30;
        let out =
            set(vec![stone_hold, wait, emit(1), cure_hold, emit(2)]).evaluate(&context(), 300);
        assert_eq!(launches(&out), [(false, 0, 2, 1), (false, 0, 2, 2)]);
        assert_eq!(out.diagnostics.len(), 2);
        assert!(out
            .diagnostics
            .iter()
            .all(|d| d.contains("independent target actor hold")));
        let unknown = set(vec![node(0x66), emit(9)]).evaluate(&context(), 300);
        assert!(unknown.tracks.is_empty());
        assert!(unknown.diagnostics[0].contains("not yet presented"));
    }
    #[test]
    fn owned_action_missing_independent_resources_do_not_retire_caller() {
        let mut missing_generator = emit(1);
        missing_generator.link = None;
        missing_generator.issue = Some("unsupported particle op2/29".into());
        missing_generator.delay = 10;
        let mut missing_child = call(3, 99);
        missing_child.link = None;
        missing_child.issue = Some("named actor resource absent".into());
        missing_child.delay = 4;
        let out =
            set(vec![missing_generator, emit(2), missing_child, emit(3)]).evaluate(&context(), 300);
        assert_eq!(launches(&out), [(false, 0, 10, 2), (false, 0, 14, 3)]);
        assert_eq!(out.diagnostics.len(), 2);
        assert!(out
            .diagnostics
            .iter()
            .all(|d| d.contains("caller continues")));
        let mut unknown = node(0x66);
        unknown.issue = Some("unknown VM control".into());
        let out = set(vec![unknown, emit(9)]).evaluate(&context(), 300);
        assert!(out.tracks.is_empty());
        assert!(out.diagnostics[0].contains("unknown VM control"));
    }
    #[test]
    fn owned_action_cure_positional_sound_reaches_target_child_at_tick4() {
        let mut release = node(0);
        release.delay = 2;
        let mut positional = node(0x53);
        positional.args = vec![u32::from_le_bytes(*b"0303")];
        positional.link = Some(3037);
        let mut target_sound = positional.clone();
        target_sound.opcode = 0x0b;
        target_sound.delay = 1;
        let mut begin = node(0x31);
        begin.delay = 1;
        let mut child = call(3, 1);
        child.delay = 3;
        let mut end = node(0x32);
        end.delay = 193;
        let mut s = set(vec![release, positional, target_sound, begin, child, end]);
        s.programs.push(Program {
            name: *b"tgt0",
            resource: 0,
            commands: vec![emit(11)],
        });
        let out = s.evaluate(&context(), 300);
        assert_eq!(launches(&out), [(false, 0, 4, 11)]);
        assert_eq!(out.calls[0].at, 4);
        assert_eq!(
            out.sounds
                .iter()
                .map(|s| (s.at, s.wave, s.anchor))
                .collect::<Vec<_>>(),
            [
                (2, 3037, SoundAnchor::NearestRetainedTarget),
                (2, 3037, SoundAnchor::SchedulerTarget)
            ]
        );
        assert!(out.diagnostics.is_empty());
    }
    #[test]
    fn owned_action_cure_target_loop_uses_opener_delay_between_valid_targets() {
        let mut opening = node(0);
        opening.delay = 3;
        let mut begin = node(0x31);
        begin.delay = 1;
        let mut child = call(3, 1);
        child.delay = 3;
        let mut end = node(0x32);
        end.delay = 193;
        let mut s = set(vec![opening, begin, child, end, emit(99)]);
        let mut first = emit(11);
        first.delay = 239;
        s.programs.push(Program {
            name: *b"tgt0",
            resource: 0,
            commands: vec![first, emit(12)],
        });
        let mut c = context();
        c.targets.push(c.targets[0].clone());
        c.targets.push(c.targets[0].clone());
        let out = s.evaluate(&c, 400);
        assert!(out.diagnostics.is_empty());
        assert_eq!(
            out.calls
                .iter()
                .map(|c| (c.target, c.at))
                .collect::<Vec<_>>(),
            [(0, 4), (1, 8), (2, 12)]
        );
        assert_eq!(
            launches(&out),
            [
                (false, 0, 4, 11),
                (false, 0, 243, 12),
                (false, 1, 8, 11),
                (false, 1, 247, 12),
                (false, 2, 12, 11),
                (false, 2, 208, 99),
                (false, 2, 251, 12)
            ]
        );
    }
    fn word(opcode: u8, delay: i16, args: Vec<u32>) -> Instruction {
        let mut i = node(opcode);
        i.delay = delay;
        i.args = args;
        i
    }
    #[test]
    fn op85_stops_the_named_routine_on_the_same_actor_pair() {
        // `main` starts the loop `lop0` (op 0x57), waits 20 ticks and stops
        // it: the loop's launch at tick 10 plays, the one at tick 50 not.
        let mut stop = word(0x85, 0, vec![u32::from_le_bytes(*b"lop0"), 0]);
        // A cache baked before 85 was presented carries an issue; its words
        // are whole, so it is presented all the same.
        stop.issue = Some("Action scheduler op 85 is not yet presented".into());
        let mut start = call(0x57, 1);
        start.args = vec![u32::from_le_bytes(*b"lop0")];
        let mut s = set(vec![start, word(0, 20, vec![]), stop]);
        let mut first = emit(0);
        first.delay = 40;
        s.programs.push(Program {
            name: *b"lop0",
            resource: 0,
            commands: vec![word(0, 10, vec![]), first, emit(1)],
        });
        let out = s.evaluate(&context(), 300);
        assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
        assert_eq!(launches(&out).len(), 1, "{:?}", launches(&out));
        assert_eq!(launches(&out)[0].2, 10);
        assert_eq!(
            out.stops,
            [RoutineStop {
                at: 20,
                name: *b"lop0",
                source: 0,
                target: 0x01000001,
                stopped: 1
            }]
        );
        // Without the stop both launches play.
        let mut s2 = s.clone();
        s2.programs[0].commands.pop();
        assert_eq!(launches(&s2.evaluate(&context(), 300)).len(), 2);
    }
    #[test]
    fn opa3_hides_or_shows_a_slot_on_the_own_actor() {
        let mut c = context();
        c.source.entity = 9;
        let out = set(vec![
            word(0xa3, 1, vec![1, 3]),
            word(0xa3, 0, vec![0, 3]),
            word(0xa3, 0, vec![1, 12]),
        ])
        .evaluate(&c, 300);
        let got: Vec<_> = out
            .slots
            .iter()
            .map(|r| (r.at, r.actor, r.slot, r.hide))
            .collect();
        assert_eq!(got, [(0, 9, 3, true), (1, 9, 3, false)]);
        assert_eq!(out.diagnostics.len(), 1, "a slot past wep9 is diagnosed");
    }
    #[test]
    fn opba_locks_and_unlocks_the_base_motion() {
        let out =
            set(vec![word(0xba, 30, vec![1]), word(0xba, 0, vec![0])]).evaluate(&context(), 300);
        assert!(out.diagnostics.is_empty());
        let got: Vec<_> = out
            .locks
            .iter()
            .map(|l| (l.at, l.actor, l.locked))
            .collect();
        assert_eq!(got, [(0, 0, true), (30, 0, false)]);
    }
    #[test]
    fn opb0_records_the_type6_stop() {
        let out = set(vec![word(
            0xb0,
            0,
            vec![u32::from_le_bytes(*b"c083"), 0, 0, 0],
        )])
        .evaluate(&context(), 300);
        assert!(out.diagnostics.is_empty());
        assert_eq!(
            out.object_stops,
            [ObjectStop {
                at: 0,
                name: *b"c083"
            }]
        );
    }
    #[test]
    fn family_selects_follow_the_client_tables() {
        // A monster form routine (`ids1`): idle, battle, run and walk
        // variant 1 together.
        let out = set(vec![
            word(0x8c, 0, vec![1]),
            word(0x79, 0, vec![1]),
            word(0xa4, 0, vec![1]),
            word(0xa5, 0, vec![1]),
            word(0xa5, 0, vec![0]),
            word(0xa5, 0, vec![4]),
        ])
        .evaluate(&context(), 300);
        let got: Vec<_> = out.families.iter().map(|f| (f.slot, f.family)).collect();
        assert_eq!(
            got,
            [
                (FamilySlot::Idle, *b"1dl "),
                (FamilySlot::Battle, *b"1tl "),
                (FamilySlot::Run, *b"1un "),
                (FamilySlot::Walk, *b"1lk "),
                (FamilySlot::Walk, *b"wlk "),
            ]
        );
        assert_eq!(out.diagnostics.len(), 1, "variant 4 is past the table");
        assert_eq!(FamilySlot::Battle.family(0), Some(*b"btl "));
        assert_eq!(FamilySlot::Idle.family(3), Some(*b"3dl "));
    }
    #[test]
    fn op5e_pushes_the_other_actor_from_the_own_actor() {
        let f = |v: f32| v.to_bits();
        let mut action = word(0x5e, 0, vec![0, 0, 0, 0]);
        action.issue = Some("Action scheduler op 5e is not yet presented".into());
        let out = set(vec![
            action,
            word(0x5e, 0, vec![1, f(12.), f(0.125), f(0.)]),
            word(0x5e, 0, vec![1 | (1 << 16), f(12.), f(0.125), f(0.)]),
        ])
        .evaluate(&context(), 300);
        assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
        assert_eq!(out.knockbacks.len(), 3);
        let k = &out.knockbacks;
        assert_eq!(
            (k[0].source, k[0].target, k[0].pull, k[0].push),
            (0, 0x01000001, false, None)
        );
        let explicit = super::super::knockback::Push::explicit(12., 0.125, 0.);
        assert_eq!((k[1].pull, k[1].push), (false, explicit));
        assert_eq!((k[2].pull, k[2].push), (true, explicit));
        // A task swapped onto the target pushes the source.
        let mut swapped = set(vec![call(9, 1)]);
        swapped.programs.push(Program {
            name: *b"tgt0",
            resource: 0,
            commands: vec![word(0x5e, 0, vec![0, 0, 0, 0])],
        });
        let out = swapped.evaluate(&context(), 300);
        assert_eq!(
            (out.knockbacks[0].source, out.knockbacks[0].target),
            (0x01000001, 0)
        );
    }
    #[test]
    fn owned_action_ordinary_calls_get_fresh_locals_while_conditional_forks_copy() {
        let mut s = set(vec![
            push(1, 0x11),
            push(1, 7),
            op(0x14),
            call(3, 1),
            call(9, 1),
            call(0x3c, 1),
            call(0x57, 1),
        ]);
        s.programs.push(Program {
            name: *b"test",
            resource: 0,
            commands: vec![
                push(3, 0x11),
                node(0x64),
                node(0x69),
                emit(7),
                node(0x6a),
                node(0x67),
                node(0x69),
                emit(0),
                node(0x6a),
            ],
        });
        let out = s.evaluate(&context(), 300);
        assert!(out.diagnostics.is_empty());
        let events = launches(&out);
        assert_eq!(events.len(), 4);
        assert!(events.iter().all(|e| e.3 == 0));
        assert_eq!(events.iter().filter(|e| e.0).count(), 1);
        let s = set(vec![
            push(1, 0x11),
            push(1, 7),
            op(0x14),
            node(0x64),
            node(0x69),
            push(3, 0x11),
            push(1, 7),
            op(0x0c),
            node(0x64),
            node(0x69),
            emit(7),
            node(0x6a),
            node(0x6a),
        ]);
        let out = s.evaluate(&context(), 300);
        assert!(out.diagnostics.is_empty());
        assert_eq!(launches(&out), [(false, 0, 0, 7)]);
    }
    #[test]
    fn owned_action_synchronous_child_waits_without_blocking_independent_ancestor() {
        let mut s = set(vec![call(3, 1), emit(2)]);
        s.programs.push(Program {
            name: *b"sync",
            resource: 0,
            commands: vec![call(0x3b, 2), emit(3)],
        });
        let mut wait = node(0);
        wait.delay = 40;
        s.programs.push(Program {
            name: *b"wash",
            resource: 0,
            commands: vec![wait, emit(4)],
        });
        let out = s.evaluate(&context(), 300);
        assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
        assert_eq!(
            launches(&out),
            [(false, 0, 0, 2), (false, 0, 40, 3), (false, 0, 40, 4)]
        );
    }
    #[test]
    fn owned_action_synchronous_child_freezes_structural_clones_but_not_named_siblings() {
        let mut clone_wait = node(0);
        clone_wait.delay = 10;
        let mut s = set(vec![
            call(3, 2),
            push(1, 1),
            node(0x64),
            node(0x69),
            clone_wait,
            emit(10),
            node(0x6a),
            call(0x3b, 1),
            emit(20),
        ]);
        let mut wait = node(0);
        wait.delay = 40;
        s.programs.push(Program {
            name: *b"wash",
            resource: 0,
            commands: vec![wait, emit(40)],
        });
        let mut wait = node(0);
        wait.delay = 15;
        s.programs.push(Program {
            name: *b"asyn",
            resource: 0,
            commands: vec![wait, emit(30)],
        });
        let out = s.evaluate(&context(), 300);
        assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
        assert_eq!(
            launches(&out),
            [
                (false, 0, 15, 30),
                (false, 0, 40, 20),
                (false, 0, 40, 40),
                (false, 0, 50, 10)
            ]
        );
    }
    #[test]
    fn owned_action_synchronous_nested_child_failure_releases_waiters_once() {
        let mut s = set(vec![call(0x3b, 1), emit(10)]);
        s.programs.push(Program {
            name: *b"sync",
            resource: 0,
            commands: vec![call(0x3b, 2), emit(20)],
        });
        let mut wait = node(0);
        wait.delay = 5;
        s.programs.push(Program {
            name: *b"fail",
            resource: 0,
            commands: vec![wait, node(0x66), emit(99)],
        });
        let out = s.evaluate(&context(), 300);
        assert_eq!(launches(&out), [(false, 0, 5, 10), (false, 0, 5, 20)]);
        assert_eq!(out.diagnostics.len(), 1);
        assert!(out.diagnostics[0].contains("66"));
    }
    #[test]
    fn owned_action_synchronous_suspensions_are_nested_and_structural() {
        let mut r = Registry::default();
        let root = r.add(None, None).unwrap();
        let child = r.add(Some(root), None).unwrap();
        let nested = r.add(Some(child), None).unwrap();
        let named = r.add(None, None).unwrap();
        let first = r.add(None, Some((root, 2))).unwrap();
        let second = r.add(None, Some((child, 3))).unwrap();
        r.suspend(root, 2).unwrap();
        r.suspend(child, 3).unwrap();
        assert_eq!(
            (
                r.nodes[root].suspended,
                r.nodes[child].suspended,
                r.nodes[nested].suspended,
                r.nodes[named].suspended
            ),
            (1, 2, 2, 0)
        );
        r.finish(first, 12);
        assert_eq!((r.nodes[root].suspended, r.nodes[child].suspended), (0, 1));
        assert_eq!(r.nodes[root].shift, 10);
        r.finish(second, 23);
        assert_eq!(
            (r.nodes[child].suspended, r.nodes[nested].suspended),
            (0, 0)
        );
        assert_eq!(r.nodes[child].shift, 21);
        r.finish(first, 30);
        assert_eq!(r.nodes[root].shift, 10, "retirement cannot release twice");
    }
    #[test]
    fn owned_action_synchronous_parent_destruction_retires_clones_and_clears_backlinks() {
        let mut r = Registry::default();
        let root = r.add(None, None).unwrap();
        let child = r.add(Some(root), None).unwrap();
        let nested = r.add(Some(child), None).unwrap();
        let named = r.add(None, None).unwrap();
        let awaited = r.add(None, Some((root, 0))).unwrap();
        r.suspend(root, 0).unwrap();
        r.destroy(root, 10);
        assert!(!r.nodes[root].alive && !r.nodes[child].alive && !r.nodes[nested].alive);
        assert!(r.nodes[named].alive && r.nodes[awaited].alive);
        assert_eq!(r.nodes[awaited].waiting_parent, None);
        r.finish(awaited, 40);
        assert!(!r.nodes[root].alive);
        assert_eq!(r.nodes[root].shift, 0);
    }
    #[test]
    fn owned_action_synchronous_missing_child_yields_without_stuck_suspension() {
        let mut missing = call(0x3b, 99);
        missing.link = None;
        missing.issue = Some("named wash resource absent".into());
        let out = set(vec![missing, emit(7)]).evaluate(&context(), 300);
        assert_eq!(
            launches(&out),
            [(false, 0, 1, 7)],
            "unit-tick manager revisits after a missing-child yield"
        );
        assert_eq!(out.diagnostics.len(), 1);
        assert!(out.diagnostics[0].contains("resource"));
        let mut nonzero = call(0x3b, 1);
        nonzero.delay = 5;
        let mut s = set(vec![nonzero, emit(9)]);
        s.programs.push(Program {
            name: *b"wash",
            resource: 0,
            commands: vec![node(0)],
        });
        let out = s.evaluate(&context(), 300);
        assert!(out.tracks.is_empty());
        assert!(out.diagnostics[0].contains("nonzero3B"));
    }
    #[test]
    fn owned_action_synchronous_child_locals_are_fresh_and_parent_values_survive() {
        let mut s = set(vec![
            push(1, 0x11),
            push(1, 7),
            op(0x14),
            call(0x3b, 1),
            push(3, 0x11),
            push(1, 7),
            op(0x0c),
            node(0x64),
            node(0x69),
            emit(7),
            node(0x6a),
        ]);
        let mut wait = node(0);
        wait.delay = 5;
        s.programs.push(Program {
            name: *b"wash",
            resource: 0,
            commands: vec![
                wait,
                push(3, 0x11),
                push(1, 0),
                op(0x0c),
                node(0x64),
                node(0x69),
                emit(0),
                node(0x6a),
            ],
        });
        let out = s.evaluate(&context(), 300);
        assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
        assert_eq!(launches(&out), [(false, 0, 5, 0), (false, 0, 5, 7)]);
    }
    #[test]
    fn owned_action_hold56_retains_duplicate_targets_and_empty_vs_absent_context() {
        let a = holds::ActorHandle {
            entity: 0x01000001,
            generation: 1,
        };
        let b = holds::ActorHandle {
            entity: 0x01000002,
            generation: 2,
        };
        let actor = |h: holds::ActorHandle| Actor {
            entity: h.entity,
            state: Some(h),
            ..Default::default()
        };
        let mut command = node(0x56);
        command.duration = 2;
        command.delay = 10;
        let s = set(vec![command, emit(1)]);
        let mut c = context();
        c.targets = vec![
            Target {
                actor: actor(a),
                ..Default::default()
            },
            Target {
                actor: actor(b),
                ..Default::default()
            },
            Target {
                actor: actor(a),
                ..Default::default()
            },
        ];
        let out = s.evaluate(&c, 300);
        assert!(out.diagnostics.is_empty());
        let births = out
            .holds
            .iter()
            .filter_map(|e| {
                if let holds::Kind::Begin { actor, .. } = e.kind {
                    Some(actor)
                } else {
                    None
                }
            })
            .collect::<Vec<_>>();
        assert_eq!(births, [a, b, a]);
        let mut book = holds::Book::default();
        book.register_instance(1);
        book.reconcile_actors([a, b]);
        for e in out.holds.iter().filter(|e| e.at == 0) {
            book.apply(1, *e);
        }
        assert_eq!((book.state(a).count, book.state(b).count), (2, 1));
        book.advance(2.).unwrap();
        assert_eq!(book.state(a).count, 2);
        book.advance(1.).unwrap();
        assert_eq!(book.state(a).count, 0);
        c.targets.clear();
        c.current_target = Some(actor(a));
        assert!(
            !s.evaluate(&c, 300)
                .holds
                .iter()
                .any(|e| matches!(e.kind, holds::Kind::Begin { .. })),
            "retained empty is not fallback"
        );
        c.retained = false;
        assert!(s
            .evaluate(&c, 300)
            .holds
            .iter()
            .any(|e| matches!(e.kind,holds::Kind::Begin{actor,..} if actor==a)));
        c.retained = true;
        c.targets = vec![
            Target {
                actor: actor(a),
                ..Default::default()
            },
            Target {
                actor: Actor {
                    entity: b.entity,
                    ..Default::default()
                },
                ..Default::default()
            },
            Target {
                actor: actor(a),
                ..Default::default()
            },
        ];
        let out = s.evaluate(&c, 300);
        assert_eq!(
            out.holds
                .iter()
                .filter(|e| matches!(e.kind, holds::Kind::Begin { .. }))
                .count(),
            2
        );
        assert_eq!(out.diagnostics.len(), 1, "missingB skipsB only");
    }
    #[test]
    fn owned_action_hold20_captures_swapped_target_and_owner_teardown() {
        let source = holds::ActorHandle {
            entity: 0,
            generation: 1,
        };
        let target = holds::ActorHandle {
            entity: 0x01000001,
            generation: 2,
        };
        let mut c = context();
        c.source.state = Some(source);
        c.targets[0].actor.state = Some(target);
        let mut hold = node(0x20);
        hold.duration = 30;
        hold.delay = 10;
        let mut s = set(vec![hold.clone(), call(9, 1)]);
        s.programs.push(Program {
            name: *b"swap",
            resource: 0,
            commands: vec![hold],
        });
        let out = s.evaluate(&c, 300);
        assert!(out.diagnostics.is_empty());
        assert_eq!(
            out.holds
                .iter()
                .filter_map(|e| if let holds::Kind::Begin { actor, .. } = e.kind {
                    Some((e.at, e.owner, actor))
                } else {
                    None
                })
                .collect::<Vec<_>>(),
            [(0, 0, target), (10, 1, source)]
        );
        let mut book = holds::Book::default();
        book.register_instance(1);
        book.reconcile_actors([source, target]);
        for e in out.holds.iter().filter(|e| e.at == 0) {
            book.apply(1, *e);
        }
        assert_eq!(book.state(target).count, 1);
        book.advance(10.).unwrap();
        for e in out.holds.iter().filter(|e| e.at == 10) {
            book.apply(1, *e);
        }
        assert_eq!(
            book.state(target).count,
            0,
            "main destruction releases its own hold"
        );
        assert_eq!(
            book.state(source).count,
            1,
            "separate named child survives main"
        );
        book.advance(10.).unwrap();
        for e in out.holds.iter().filter(|e| e.at == 20) {
            book.apply(1, *e);
        }
        assert_eq!(book.state(source).count, 0);
    }
    #[test]
    fn owned_action_hold_tasks_pause_with_synchronous_owner_and_do_not_delay_particles() {
        let handle = holds::ActorHandle {
            entity: 0x01000001,
            generation: 7,
        };
        let mut c = context();
        c.targets[0].actor.state = Some(handle);
        let mut hold = node(0x20);
        hold.duration = 2;
        let mut s = set(vec![hold, call(0x3b, 1), emit(2)]);
        let mut wait = node(0);
        wait.delay = 10;
        s.programs.push(Program {
            name: *b"wash",
            resource: 0,
            commands: vec![wait, emit(3)],
        });
        let out = s.evaluate(&c, 300);
        assert!(out.diagnostics.is_empty());
        assert_eq!(launches(&out), [(false, 0, 10, 2), (false, 0, 10, 3)]);
        let mut b = holds::Book::default();
        b.register_instance(1);
        b.reconcile_actors([handle]);
        for e in out.holds.iter().filter(|e| e.at == 0) {
            b.apply(1, *e);
        }
        b.advance(10.).unwrap();
        assert_eq!(
            b.state(handle).count,
            1,
            "suspended registered hold does not count down"
        );
        for e in out.holds.iter().filter(|e| e.at == 10) {
            b.apply(1, *e);
        }
        assert_eq!(
            b.state(handle).count,
            0,
            "owner retires hold once after resume"
        );
    }
    #[test]
    fn owned_action_missing_hard_cleanup_continues_to_ordered_soft_stops() {
        let mut hard = node(0x1e);
        hard.args = vec![u32::from_le_bytes(*b"gn2s")];
        hard.issue = Some("missing optional generator".into());
        let mut soft = node(0x2d);
        soft.link = Some(0);
        soft.args = vec![u32::from_le_bytes(*b"gn20")];
        let out = set(vec![hard, soft, emit(1)]).evaluate(&context(), 300);
        assert_eq!(
            out.tracks[0]
                .commands
                .iter()
                .map(|c| c.op)
                .collect::<Vec<_>>(),
            [
                ActionOp::SoftStop(0),
                ActionOp::Launch {
                    generator: 1,
                    duration: 1
                }
            ]
        );
        assert_eq!(out.diagnostics.len(), 1);
    }
    #[test]
    fn transition3f_carries_linked_generators_track_and_same_tick_order() {
        let mut transition = node(0x3f);
        transition.args = vec![
            u32::from_le_bytes(*b"fe00"),
            0,
            u32::from_le_bytes(*b"fe10"),
            0,
            0,
        ];
        transition.link = Some(transition_link(0, 1));
        let mut unlinked = transition.clone();
        unlinked.link = None;
        let out = set(vec![emit(0), transition, emit(1), unlinked]).evaluate(&context(), 300);
        assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
        let got: Vec<_> = out
            .transitions
            .iter()
            .map(|t| (t.at, t.swapped, t.track_target, t.after, t.generators))
            .collect();
        assert_eq!(
            got,
            [(0, false, 0, 1, Some((0, 1))), (0, false, 0, 2, None)]
        );
        assert_eq!(transition_generators(transition_link(7, 300)), (7, 300));
    }
    #[test]
    fn owned_action_child_initial_launch_precedes_callers_same_tick_hard_cleanup() {
        let mut hard = node(0x1e);
        hard.link = Some(0);
        let mut s = set(vec![call(3, 1), hard]);
        s.programs.push(Program {
            name: *b"ner2",
            resource: 0,
            commands: vec![emit(0)],
        });
        let out = s.evaluate(&context(), 300);
        assert!(out.diagnostics.is_empty());
        assert_eq!(
            out.tracks[0]
                .commands
                .iter()
                .map(|c| c.op)
                .collect::<Vec<_>>(),
            [
                ActionOp::Launch {
                    generator: 0,
                    duration: 1
                },
                ActionOp::HardStop(0)
            ]
        );
    }
    #[test]
    fn owned_action_stop5f_retires_exact_resource_work_but_not_its_independent_children() {
        let mut stop = node(0x5f);
        stop.link = Some(1);
        let mut s = set(vec![call(3, 1), stop, emit(9)]);
        let mut future = emit(2);
        future.delay = 10;
        s.programs.push(Program {
            name: *b"ner2",
            resource: 0,
            commands: vec![call(3, 2), future, emit(3)],
        });
        let mut wait = node(0);
        wait.delay = 20;
        s.programs.push(Program {
            name: *b"tail",
            resource: 0,
            commands: vec![wait, emit(4)],
        });
        let out = s.evaluate(&context(), 300);
        assert_eq!(
            launches(&out),
            [(false, 0, 0, 2), (false, 0, 0, 9), (false, 0, 20, 4)]
        );
        assert_eq!(out.diagnostics.len(), 1);
        assert!(out.diagnostics[0].contains("native global"));
    }
    #[test]
    fn owned_action_scheduler_ir_codec_is_bounded_and_preserves_all_branches() {
        let s = set(vec![
            push(1, 1),
            node(0x64),
            node(0x69),
            emit(1),
            node(0x6a),
            node(0x67),
            node(0x69),
            emit(2),
            node(0x6a),
        ]);
        s.validate(3).unwrap();
        let bytes = s.encode().unwrap();
        assert_eq!(ProgramSet::decode(&bytes).unwrap(), s);
        for n in 0..bytes.len() {
            assert!(ProgramSet::decode(&bytes[..n]).is_err());
        }
        let mut bad = s.clone();
        bad.programs[0].commands[3].link = Some(999);
        assert!(bad.validate(3).is_err());
    }
    #[test]
    fn immediate_weapon75_retains_source_life_and_operands_without_changing_timeline() {
        let life = holds::ActorHandle {
            entity: 7,
            generation: 8,
        };
        let mut c = context();
        c.source.entity = 7;
        c.source.state = Some(life);
        let mut main = node(0x75);
        main.duration = 0;
        main.args = vec![1, 1 << 16];
        let mut ranged = main.clone();
        ranged.args = vec![1, 2];
        let mut timed = main.clone();
        timed.duration = 2;
        let s = set(vec![main, ranged, timed, emit(9)]);
        let out = s.evaluate(&c, 300);
        assert_eq!(out.visibility.len(), 2);
        assert_eq!(
            out.visibility[0],
            VisibilityRequest {
                at: 0,
                source: 7,
                source_life: Some(life),
                tag: 0,
                hide: true,
                status_filter: 1
            }
        );
        assert_eq!(out.visibility[1].tag, 2);
        assert_eq!(out.visibility[1].status_filter, 0);
        assert_eq!(launches(&out), [(false, 0, 0, 9)]);
        assert_eq!(out.diagnostics.len(), 3);
        c.scheduler_speed = 0.;
        assert_eq!(
            s.evaluate(&c, 300).visibility.len(),
            3,
            "scaled zero is immediate"
        );
    }
    /// re753: a job ability's tint ops (Convert's 0x46/0x43/0x54) pass with a
    /// diagnostic; every other category keeps the refusal.
    #[test]
    fn job_ability_tint_ops_pass_only_in_category_six() {
        let steps = || {
            let mut tint = node(0x46);
            tint.issue = Some("Action scheduler op 46 is not yet presented".into());
            let mut scale = node(0x43);
            scale.issue = Some("Action scheduler op 43 is not yet presented".into());
            scale.delay = 2;
            set(vec![tint, scale, emit(4)])
        };
        let other = steps().evaluate(&context(), 30);
        assert!(launches(&other).is_empty());
        let mut ability = context();
        ability.category = 6;
        let owned = steps().evaluate(&ability, 30);
        assert_eq!(launches(&owned), [(false, 0, 2, 4)]);
        assert_eq!(owned.diagnostics.len(), 2, "{:?}", owned.diagnostics);
    }
    #[test]
    fn event_owned_body_steps_pass_only_when_the_caller_owns_them() {
        let steps = || {
            let mut hold = node(7);
            hold.issue = Some("Action scheduler op 07 is not yet presented".into());
            let mut reset = node(8);
            reset.issue = Some("Action scheduler op 08 is not yet presented".into());
            let mut wait = node(0);
            wait.delay = 3;
            set(vec![hold, reset, wait, emit(4)])
        };
        let gameplay = steps().evaluate(&context(), 30);
        assert!(
            launches(&gameplay).is_empty(),
            "gameplay keeps 07/08 refusals"
        );
        assert!(gameplay
            .diagnostics
            .iter()
            .any(|d| d.contains("op 07 is not yet presented")));
        let mut event = context();
        event.body_steps_owned = true;
        let owned = steps().evaluate(&event, 30);
        assert_eq!(launches(&owned), [(false, 0, 3, 4)]);
        assert!(owned.diagnostics.is_empty(), "{:?}", owned.diagnostics);
    }
}
