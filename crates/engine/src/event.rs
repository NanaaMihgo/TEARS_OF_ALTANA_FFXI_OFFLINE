//! Zone event (cutscene) player: an interpreter for the zone event scripts
//! plus the presentation state they drive (actor event poses, the event
//! camera, screen fades, the message window, choice prompts and music).
//!
//! Behaviour follows the zone-events spec (§2 interpreter, §3 actors and
//! camera); the structure is the engine's own. The host (the viewer)
//! supplies the parsed event data, the participating actors and a ground
//! probe, steps the player once per frame, draws what [`Player`] exposes and
//! forwards the confirm key and choice picks.
//!
//! Coordinates: scripts use thousandths of an engine unit in the client's
//! frame (Y down; triples written X, Z, Y). Poses are kept in that frame in
//! engine units and converted at the boundary ([`to_world`]): world =
//! (x, −y, z). Script angles are 4096 per turn with the client's heading 0
//! along +X turning toward −Z (the convention of opcode 0x18); world
//! headings follow the engine's forward = (sin h, 0, cos h), so
//! h = θ + π/2.
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use formats::event::{camera, ops, script, text, PLAYER_ACTOR};
use glam::Vec3;

mod named;
mod vm;
pub use named::{NamedTaskAction, NamedTaskReply, NamedTaskRequest, NamedTaskScope};

/// Resolves the ground height for an event warp in the active area.
pub type WarpGround<'a> = dyn Fn(Vec3, bool, Option<u16>) -> Option<f32> + 'a;

/// Ticks per second.
pub const TICKS_PER_SECOND: f32 = 60.;
/// Thread slots per runner.
pub const THREADS: usize = 16;
/// The seventeenth runner slot is reserved for opcode7A/sub4.
const THREAD_SLOTS: usize = THREADS + 1;
/// Free thread slot priority.
pub const FREE: u8 = 0xFF;
/// Call stack depth.
pub const CALL_DEPTH: usize = 8;
/// Local work slots per runner (0x50..0x57 alias the event pose).
pub const LOCAL_WORK: usize = 0x58;
/// Default event walk speed (units per second).
pub const WALK_SPEED: f32 = 5.0;
/// Instructions one thread may run in one slice before it is forced to
/// yield (a guard against scripts that loop without waiting).
pub const SLICE_LIMIT: usize = 20_000;
/// Vertical FOV for an event camera lens value: the lens feeds the same
/// focal setter as the play camera, FOV = 2·atan(192 / lens).
pub fn lens_fov(lens: f32) -> f32 {
    2. * (192. / lens.clamp(100., 2000.)).atan()
}

/// The parsed data of one zone's events.
#[derive(Debug, Clone)]
pub struct ZoneData {
    pub zone: u32,
    pub script: Arc<script::ScriptFile>,
    pub messages: Arc<text::MessageFile>,
    /// Event effect files by FTABLE slot.
    pub effects: Arc<BTreeMap<u32, camera::EffectFile>>,
    /// Item names for message parameters: item id → (singular log name,
    /// article "an").
    pub items: Arc<BTreeMap<i32, (String, bool)>>,
}

impl ZoneData {
    /// Actor ids that join `event` (the player's block included).
    pub fn joining(&self, event: u16) -> Vec<u32> {
        self.script.joining(event).map(|(_, b)| b.actor).collect()
    }

    /// Every actor `event` involves: the joining blocks plus the zone
    /// entities their reachable code names (an actor that is not in the
    /// event can still be driven by it, e.g. a narration thread on another
    /// NPC). Code started on other blocks by entry index (0x27..0x29) is
    /// followed. Entity ids are recognised as `0x01ZZZnnn` values of this
    /// zone at any byte position of an instruction's operands.
    pub fn participants(&self, event: u16) -> Vec<u32> {
        let zone_tag = 0x0100_0000 | (self.zone << 12);
        let mut out: Vec<u32> = self.joining(event);
        self.visit_reachable(event, |_, bytes| {
            for w in bytes.windows(4).skip(1) {
                let v = u32::from_le_bytes([w[0], w[1], w[2], w[3]]);
                if v & 0xFFFF_F000 == zone_tag && !out.contains(&v) {
                    out.push(v);
                }
            }
        });
        out
    }

    /// Every op 0x38 (the presentation-mode word) the code of `event` can
    /// reach, in the order [`Self::participants`] walks it.
    pub fn presentation_words(&self, event: u16) -> Vec<PresentationWord> {
        let mut out = Vec::new();
        self.visit_reachable(event, |block, bytes| {
            if bytes[0] == 0x38 && bytes.len() >= 3 {
                let b = &self.script.blocks[block];
                let operand = u16::from_le_bytes([bytes[1], bytes[2]]);
                // A constant is the block's; any other operand reads a work
                // variable at run time.
                let word = if operand & 0x8000 == 0 {
                    ModeOperand::Variable
                } else {
                    b.constant(operand)
                        .map_or(ModeOperand::MissingConstant, |c| {
                            ModeOperand::Word(c as u16 | mode::SET_BY_SCRIPT)
                        })
                };
                out.push(PresentationWord {
                    actor: b.actor,
                    operand,
                    word,
                });
            }
        });
        out
    }

    /// Walk the code `event` can reach (each joining block's init routine
    /// and event entry, following branches, calls and the entries ops
    /// 0x27..0x29 start on other blocks), calling `f` with the block index
    /// and the bytes of every instruction once.
    fn visit_reachable(&self, event: u16, mut f: impl FnMut(usize, &[u8])) {
        use formats::event::ops;
        // Each joining block runs its init routine (entry 0) before its
        // event entry (`Player::new`), so both are scanned. The init
        // routines sit at the bottom of the work stack: actors that only
        // they name are appended after every event-entry actor.
        let joining: Vec<_> = self.script.joining(event).collect();
        let mut todo: Vec<(usize, usize)> = joining
            .iter()
            .map(|(i, b)| (*i, b.entries.first().map_or(0, |e| e.offset as usize)))
            .chain(
                joining
                    .iter()
                    .map(|(i, b)| (*i, b.entries[b.entry_for(event).unwrap()].offset as usize)),
            )
            .collect();
        let mut seen = BTreeSet::new();
        while let Some((block, ip)) = todo.pop() {
            if !seen.insert((block, ip)) {
                continue;
            }
            let b = &self.script.blocks[block];
            let Ok(ins) = ops::decode(&b.code, ip) else {
                continue;
            };
            let bytes = &b.code[ip..ip + ins.len];
            f(block, bytes);
            if matches!(ins.op, 0x27..=0x29) {
                let actor = u32::from_le_bytes([bytes[2], bytes[3], bytes[4], bytes[5]]);
                if let Some((i, tb)) = self
                    .script
                    .blocks
                    .iter()
                    .enumerate()
                    .find(|(_, x)| x.actor == actor)
                {
                    if let Some(e) = tb.entries.get(bytes[6] as usize) {
                        todo.push((i, e.offset as usize));
                    }
                }
            }
            match ins.flow {
                ops::Flow::Next | ops::Flow::SwitchCall { .. } => todo.push((block, ip + ins.len)),
                ops::Flow::Jump(t) => todo.push((block, t as usize)),
                ops::Flow::Branch(t) | ops::Flow::Call(t) => {
                    todo.push((block, ip + ins.len));
                    todo.push((block, t as usize));
                }
                _ => {}
            }
        }
    }
}

/// One op 0x38 an event's code can reach ([`ZoneData::presentation_words`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PresentationWord {
    /// The actor of the block holding the op.
    pub actor: u32,
    /// The raw operand W@1.
    pub operand: u16,
    /// What the operand gives.
    pub word: ModeOperand,
}

/// What an op 0x38 operand gives before the event runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModeOperand {
    /// A block constant: the word the op sets (W | 0x2000).
    Word(u16),
    /// A constant index the block does not hold (the VM reads 0).
    MissingConstant,
    /// A work variable, read when the op runs.
    Variable,
}

/// A participating actor as the host knows it.
#[derive(Debug, Clone, PartialEq)]
pub struct Actor {
    /// Server-style entity id, or [`PLAYER_ACTOR`] for the player.
    pub id: u32,
    pub name: String,
    /// World position (engine frame, Y up).
    pub position: Vec3,
    /// World heading (forward = (sin h, 0, cos h)).
    pub heading: f32,
    /// Spawned by the host for this event only: starts hidden until a
    /// script shows it.
    pub spawned: bool,
}

/// Host inputs at event start.
#[derive(Debug, Clone)]
pub struct Setup {
    pub player: Actor,
    pub female: bool,
    /// Every non-player actor the host provides (joining or merely
    /// referenced).
    pub actors: Vec<Actor>,
    /// The play camera at event start (world frame).
    pub camera: CameraView,
    /// The event parameters the server sends with the event (zone work
    /// 0x1002..0x1009, the message formatter's numeric parameters). The
    /// engine is the server: the host chooses them.
    pub params: [i32; 8],
}

/// An event motion a script started on an actor (ops 0x5B, 0x66 and their
/// 0x5F no-yield forms): the motion file, the scheduler name and the event
/// clock (ticks) it started at.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Motion {
    /// FTABLE slot of the motion file.
    pub file: u32,
    pub name: [u8; 4],
    /// Event clock (ticks) at the start.
    pub start: f32,
    /// Loaded through the race-dependent loader (op 0x66).
    pub race: bool,
    /// Resolved event actor this routine is aimed at.
    pub target: u32,
}

/// An emote a script asked an actor to play (op 0x6E): emote id, its
/// parameter and the event clock (ticks) at the start.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Emote {
    pub id: u8,
    pub param: u8,
    pub start: f32,
}

/// Named asynchronous effect lookup, distinct from a body-motion assignment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NamedEffectScope {
    Actor,
    Area,
    /// Event45 uses an indexed provider, including zero-length sound tasks.
    Indexed {
        file: u32,
        repeat_operand: i32,
    },
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NamedEffectRequest {
    pub serial: u64,
    pub tick: f32,
    pub scope: NamedEffectScope,
    pub source: u32,
    pub target: u32,
    pub name: [u8; 4],
}

/// One op 0x7D player bank start (SPEC-event-player-bank-7d): `main` from
/// `file` on the player at event tick `tick`. Recorded so a host can report
/// whether it presented it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlayerBankStart {
    pub tick: f32,
    pub file: u32,
}

/// One event action visual (op 0x73, and op 0xAD kinds 0..9;
/// SPEC-event-action-visual): `source` starts `main` of `file` (the kind's
/// base + `id`; op 0x73 is kind 1, magic, 2800 + id) aimed at `target`, at
/// event tick `tick`. The op never waits; the client loads the file and
/// starts the scheduler when it is ready. Recorded so a host can present it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ActionVisualStart {
    pub tick: f32,
    pub op: u8,
    pub kind: u8,
    pub id: i32,
    pub file: u32,
    pub source: u32,
    pub target: u32,
}

/// One door/zone-object animation-status write (ops 0x4C/0x4D/0x8E/0x8F,
/// SPEC-event-door-status): the owner's event animation status became
/// `status` at event tick `tick`. 8 and 0x2D open the door (0x2D keeps its
/// collision), 9 and 0x2E close it. The write never waits; the host plays
/// the door's own `open`/`clos` scheduler when the status changes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DoorStatus {
    pub tick: f32,
    pub actor: u32,
    pub status: u8,
}

impl DoorStatus {
    /// Whether this status opens the door (8 or 0x2D) rather than closing it.
    pub fn opens(&self) -> bool {
        matches!(self.status, 8 | 0x2D)
    }
}

/// What one event host-state op did (SPEC-event-host-state). These ops have
/// no motion meaning; none of them waits on the engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostOp {
    /// Op 0x20: the global interaction hold became B@1. While it is set the
    /// player cannot start target interactions or open menus. It is cleared
    /// at the end unless op 0x30 ran in the event.
    InteractionHold(u8),
    /// Op 0x38: the event presentation-mode word became W@1 | 0x2000. It is
    /// OR-ed with the mode bits the server sent and cleared at the end.
    PresentationMode(u16),
    /// Ops 0x5D and 0x5C A0/A1: the BGM volume moves to `volume` (0..=127)
    /// over `fade` ticks.
    BgmVolume { volume: u8, fade: u32 },
    /// Op 0x5F sub 0/1: the owner's flag (second flag word, bit 29) = `set`.
    OwnerFlag { actor: u32, set: bool },
    /// Op 0x69: the sound categories in `mask` are muted (`true`) or set
    /// back to full gain.
    SoundMute { muted: bool, mask: u16 },
    /// Op 0x75 sub 0: the sub-area model of area `area` (area file `file`)
    /// was loaded into the zone's sub-area slot and made current.
    SubAreaModel { area: u16, file: u32 },
    /// Op 0x75 sub 1: the sub-area loader barrier (never busy here).
    SubAreaWait,
    /// Op 0x75 sub 2: the sub-area notice the client sends the server.
    SubAreaNotice(i32),
    /// Op 0xC8: the map window opens on map W@1, sub-map W@3 (flag W@5).
    MapOpen { map: u16, sub_map: u16, flag: bool },
    /// Op 0x8B: a labelled marker on map W@1 (slot W@3) at (x, z) / 1000.
    MapMarker { map: u16, slot: u16, x: i32, z: i32 },
    /// Op 0x8A: the map window closes.
    MapClose,
    /// Op 0x9E: the global event flag became `value` (B@1 == 0); it is
    /// cleared at the end and the client has no reader for it.
    EventFlag(bool),
}

/// One recorded host-state op at event tick `tick`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HostWrite {
    pub tick: f32,
    pub op: u8,
    pub what: HostOp,
}

/// The bits of the event presentation-mode word (op 0x38, SPEC-event-host-
/// state §2). The client ORs the script's word with the mode word the server
/// sent with the event; the engine is the server and sends
/// [`mode::SERVER`] (none).
pub mod mode {
    /// At the end the player's event position and facing become its real
    /// ones (otherwise the player is back where it stood).
    pub const KEEP_PLAYER_POSE: u16 = 0x0001;
    /// Player characters that take no part in the event are not drawn.
    pub const HIDE_OTHER_PCS: u16 = 0x0002;
    /// During the event the player's real position follows its event body
    /// every frame (and is reported to the server), so it is kept at the end.
    pub const LIVE_PLAYER_POSITION: u16 = 0x0004;
    /// NPCs (pets, party NPCs and creatures among them) that take no part in
    /// the event are not drawn.
    pub const HIDE_OTHER_NPCS: u16 = 0x0010;
    /// Clear: when the event goes live its participants' model tint is reset
    /// to neutral (0x80808080). Set: they keep their tint.
    pub const KEEP_TINT: u16 = 0x0200;
    /// Marks a word the script set; no reader.
    pub const SET_BY_SCRIPT: u16 = 0x2000;
    /// At the end every actor is put on the ground below it.
    pub const END_GROUND_SNAP: u16 = 0x8000;
    /// The mode word the engine's server sends with every event.
    pub const SERVER: u16 = 0;

    /// Which of the two hide bits applies to an actor. The client tells
    /// them apart by the entity id alone: a zero top byte is a player
    /// character, anything else (NPCs, monsters, pets, Trusts) an NPC.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Class {
        Pc,
        Npc,
    }

    impl Class {
        /// The class of the entity id `id`.
        pub fn of(id: u32) -> Self {
            if id >> 24 == 0 {
                Self::Pc
            } else {
                Self::Npc
            }
        }

        /// The mode-word bit that hides a non-participant of this class.
        pub fn bit(self) -> u16 {
            match self {
                Self::Pc => HIDE_OTHER_PCS,
                Self::Npc => HIDE_OTHER_NPCS,
            }
        }
    }

    /// Who a mode word hides: the non-participating player characters, the
    /// non-participating NPCs, or both. The event's own actors (blocks that
    /// join it) are never hidden by the word.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub struct Hidden {
        pub pcs: bool,
        pub npcs: bool,
    }

    /// The classes `word` hides (bits 0x2 and 0x10; no other bit of the
    /// word decides who is drawn).
    pub fn hidden(word: u16) -> Hidden {
        Hidden {
            pcs: word & HIDE_OTHER_PCS != 0,
            npcs: word & HIDE_OTHER_NPCS != 0,
        }
    }

    /// Whether `word` hides a non-participant of class `class`.
    pub fn hides_class(word: u16, class: Class) -> bool {
        word & class.bit() != 0
    }

    /// Whether the client draws a non-participant whose actor id is `id`
    /// under `word`: ids whose top byte is zero are player characters,
    /// everything else is an NPC.
    pub fn hides(word: u16, id: u32) -> bool {
        hides_class(word, Class::of(id))
    }
}

/// What the event's end did with the presentation mode (SPEC-event-host-
/// state §2): the word in force at teardown and its end effects.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EndPresentation {
    /// The combined mode word at teardown (script | server).
    pub mode: u16,
    /// Bits 0x1/0x4: the player's event pose (world frame), which becomes
    /// its real pose. `None`: the player is back at its pre-event pose.
    pub player_pose: Option<(Vec3, f32)>,
    /// Bit 0x8000: the kept pose was put on the ground (range 50).
    pub grounded: bool,
    /// The pose was in another area (ops 0x34/0x35) when the event ended;
    /// the engine then keeps the pre-event pose (engine policy).
    pub in_other_area: bool,
}

/// An NPC participant's event pose at teardown (SPEC-event-host-state §2.5:
/// the client copies every NPC participant's event position to its real one,
/// whatever the bits). World frame. The engine's player keeps the server's
/// NPC positions; the host may commit these (engine policy decides which).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EndPose {
    pub id: u32,
    pub position: Vec3,
    pub heading: f32,
    /// Hidden (or fully faded) when the event ended.
    pub hidden: bool,
    /// The actor's floating flag: the client does not ground it.
    pub floating: bool,
}

/// The BGM volume an event asked for (ops 0x5D, 0x5C A0/A1): `volume`
/// (0..=127, 127 = the configured volume) reached over `fade` ticks.
/// `serial` counts the requests, so a host applies each one once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BgmVolume {
    pub serial: u32,
    pub tick: u32,
    pub volume: u8,
    pub fade: u32,
}

impl BgmVolume {
    /// The volume as a gain (0..=1).
    pub fn gain(&self) -> f32 {
        f32::from(self.volume) / 127.
    }
}

/// Event-scoped actor presentation flags (ops 0x7C, 0x81, 0x84, 0x86,
/// 0x92, 0x94, 0x95/0x96; SPEC-event-actor-flags). Only `name_hidden` has
/// an engine consequence (overhead nameplates); the rest are kept so a host
/// that gains the concept (automatic blinking, lip flap, turn steps,
/// animation rotation, idle stances) can read them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActorFlags {
    /// Op 0x81: automatic eye blinking (the model's `eye3` face motion).
    pub blink: bool,
    /// Op 0x7C: mouth movements while speaking.
    pub lip_flap: bool,
    /// Op 0x84: one-shot "re-choose the motion now" requests on the owner.
    pub refresh_requests: u16,
    /// Op 0x86: no in-place turn steps on a large heading change.
    pub no_turn_steps: bool,
    /// Op 0x92: the actor's overhead name is hidden for the event.
    pub name_hidden: bool,
    /// Op 0x94: pose evaluated every frame (no animation rotation).
    pub always_animate: bool,
    /// Op 0x95 (set) / 0x96 (clear): the idle-stance override, 0..=3.
    pub stance: Option<u8>,
}

impl Default for ActorFlags {
    fn default() -> Self {
        Self {
            blink: true,
            lip_flap: true,
            refresh_requests: 0,
            no_turn_steps: false,
            name_hidden: false,
            always_animate: false,
            stance: None,
        }
    }
}

/// Face totals of a running event (see [`Player::face_report`]).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FaceReport {
    pub blinks: u32,
    pub blinkers: usize,
    pub mouths: u32,
    pub speakers: usize,
    pub lines: u32,
}

/// One actor-flag write (ops 0x7C/0x81/0x84/0x86/0x92/0x94/0x95/0x96,
/// SPEC-event-actor-flags): opcode `op` set `value` on `actor` at event
/// tick `tick` (0x84: 1; 0x96: -1, the override cleared).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ActorFlagWrite {
    pub tick: f32,
    pub actor: u32,
    pub op: u8,
    pub value: i32,
}

/// A camera in the world frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CameraView {
    pub eye: Vec3,
    pub target: Vec3,
    /// Vertical field of view, radians.
    pub fov: f32,
    pub roll: f32,
}

/// One actor's presentation during the event.
#[derive(Debug, Clone, PartialEq)]
pub struct ActorView {
    pub id: u32,
    pub position: Vec3,
    pub heading: f32,
    pub hidden: bool,
    /// The floating flag (op 0x33): the actor is not kept on the ground.
    pub floating: bool,
    /// 0..1 (op 0x6C).
    pub alpha: f32,
    /// Walking this frame.
    pub moving: bool,
    /// Speaking in the open message window.
    pub talking: bool,
    /// The last named motion a script asked for (motion DATs, emotes,
    /// named routines), recorded for the host.
    pub motion: Option<[u8; 4]>,
    /// The event motion playing (ops 0x5B/0x66), if any.
    pub routine: Option<Motion>,
    /// The emote playing (op 0x6E), if any.
    pub emote: Option<Emote>,
    /// The idle motion name set by op 0x5E/0x6B, if any.
    pub idle: Option<[u8; 4]>,
    pub look_at: Option<u32>,
    /// The actor's light group as this event last set it (op 0x59 sub 7 /
    /// sub 8): `Some(true)` = lit by the world group, `Some(false)` = the
    /// actor group, `None` = not set by this event, so the actor keeps the
    /// group it had (SPEC-world-actor-light-intensity §8: the client field
    /// persists on the actor across events and is reset only when the actor
    /// is created).
    pub world_light: Option<bool>,
    /// Presentation flags this event set (SPEC-event-actor-flags).
    pub flags: ActorFlags,
    /// When the actor's blink and mouth face motions last started, on the
    /// event clock (re688; ops 0x81/0x7C gate them).
    pub face: crate::face::FacePose,
}

/// The open message window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DialogueView<'a> {
    pub speaker: Option<&'a str>,
    pub text: &'a str,
    pub page: usize,
    pub pages: usize,
    /// Window position codes from the message, or op 0x67.
    pub window: (Option<i32>, Option<i32>),
}

/// The open choice prompt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChoiceView<'a> {
    pub question: &'a str,
    /// Visible options (hidden ones removed).
    pub options: &'a [String],
    /// The item each visible option names, if it names one.
    pub items: &'a [Option<u16>],
    pub selected: usize,
}

/// A live interpreter thread for diagnosing an event that has stopped making
/// progress. This is an observation only; it never advances or releases waits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThreadView {
    pub actor: u32,
    pub slot: usize,
    pub priority: u8,
    pub offset: usize,
    pub opcode: Option<(u8, Option<u8>)>,
    pub suspended: bool,
    pub tag: u8,
    pub substate: u8,
    pub requester: Option<u32>,
}

/// Why an opcode did not get its full behaviour.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Note {
    /// Bounded presentation delivery failed; script execution still advances.
    NamedEffectQueueFull,
    /// Accepted as a no-op: a flag/UI/server form with no engine meaning.
    Ignored(u8, Option<u8>),
    /// Not decodable: skipped by length where possible.
    Undecodable(u8, Option<u8>),
    /// A scheduler or effect file not in the cache.
    MissingSchedule(u32, [u8; 4]),
    /// An actor reference that resolves to no participant.
    MissingActor(u32),
    /// A message number past the message file.
    MissingMessage(u32),
}

#[derive(Debug, Clone, Copy, Default)]
struct Thread {
    priority: u8,
    ip: usize,
    tag: u8,
    timer: Option<f32>,
    arg: i32,
    sub: u8,
    requester: Option<usize>,
    /// Runner index this thread currently acts as (op 0x7A sub 2).
    act_as: Option<usize>,
    stack: [usize; CALL_DEPTH],
    depth: usize,
    named_ticket: Option<u64>,
}

impl Thread {
    fn free() -> Self {
        Self {
            priority: FREE,
            ..Default::default()
        }
    }
}

/// Event pose in the client frame (engine units).
#[derive(Debug, Clone, Copy, PartialEq)]
struct Pose {
    position: Vec3,
    /// Client heading, radians.
    heading: f32,
}

#[derive(Debug, Clone)]
struct ActorState {
    id: u32,
    name: String,
    pose: Pose,
    real: Pose,
    hidden: bool,
    alpha: f32,
    alpha_from: f32,
    floating: bool,
    walk_speed: f32,
    walk: Option<Vec3>,
    moving: bool,
    /// Snap the height to the ground after this frame's slices.
    snap: bool,
    /// Warp grounding uses a different bounded query than ordinary movement.
    warp_snap: bool,
    warp_area: Option<u16>,
    warp_floating: bool,
    motion: Option<[u8; 4]>,
    routine: Option<Motion>,
    emote: Option<Emote>,
    idle: Option<[u8; 4]>,
    look_at: Option<u32>,
    /// Light group set by op 0x59 sub 7 / 8 (see [`ActorView::world_light`]).
    world_light: Option<bool>,
    /// Ops 0x7C/0x81/0x84/0x86/0x92/0x94/0x95/0x96.
    flags: ActorFlags,
    /// Blink and lip-flap timers on the event clock (re688).
    face: crate::face::Face,
    /// Block index in the script file when the actor runs scripts.
    block: Option<usize>,
    threads: [Thread; THREAD_SLOTS],
    current: Option<usize>,
    local: [i32; LOCAL_WORK],
    suspended: bool,
    /// Spawned for the event and not yet placed by a script (Gate E2).
    unplaced: bool,
}

#[derive(Debug, Clone)]
struct Schedule {
    file: u32,
    name: [u8; 4],
    caster: usize,
    target: usize,
    start: f32,
    length: f32,
}

#[derive(Debug, Clone)]
struct Dialogue {
    /// Distinguishes successive messages (lip flap queues once per page).
    serial: u64,
    speaker: Option<String>,
    speaker_actor: Option<usize>,
    pages: Vec<(String, text::PageEnd)>,
    page: usize,
    shown: f32,
    window: (Option<i32>, Option<i32>),
}

#[derive(Debug, Clone)]
struct Choice {
    question: String,
    options: Vec<String>,
    items: Vec<Option<u16>>,
    /// Option numbers (0-based in the message) of the visible options.
    numbers: Vec<usize>,
    selected: usize,
    result: Option<Option<usize>>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Fade {
    from: [f32; 4],
    to: [f32; 4],
    start: f32,
    duration: f32,
}

/// re870: a tally the engine, as the server, answers an event's updates
/// with (op 0x43; the event sends its answer in zone work 0x1001): it
/// starts at `start`; an update whose option equals the current round's
/// `correct` option adds one and moves to the next round; the update whose
/// option is `last` is answered with the tally in the first event
/// parameter (zone work 0x1002), as a server's update reply. Other updates
/// leave the parameters as they are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateReplies {
    pub start: i32,
    pub correct: Vec<i32>,
    pub last: i32,
    round: usize,
    tally: i32,
}
impl UpdateReplies {
    pub fn new(start: i32, correct: Vec<i32>, last: i32) -> Self {
        Self {
            start,
            correct,
            last,
            round: 0,
            tally: start,
        }
    }
    /// One update sent with `option`: the reply's first parameter, if any.
    pub fn update(&mut self, option: i32) -> Option<i32> {
        if option == self.last {
            return Some(self.tally);
        }
        if self.correct.get(self.round) == Some(&option) {
            self.tally += 1;
            self.round += 1;
        }
        None
    }
}

/// re907: a server that computes each update's reply as the event runs
/// (a minigame whose rounds the server deals: Seekers of Adoulin's Boom or
/// Bust, `world_core::soa::boom_or_bust`): the option the script sent in,
/// the eight parameters the reply writes out (`None`: no reply, the
/// parameters stay).
pub struct UpdateServer(pub Box<dyn FnMut(i32) -> Option<[i32; 8]> + Send>);
impl std::fmt::Debug for UpdateServer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("UpdateServer")
    }
}

/// One running event.
#[derive(Debug)]
pub struct Player {
    data: ZoneData,
    event: u16,
    actors: Vec<ActorState>,
    zone_work: [i32; 0x60],
    memorize: [i32; 0x40],
    work_1700: [i32; 0x20],
    params: [i32; 8],
    clock: f32,
    elapsed: f32,
    finished: bool,
    aborted: bool,
    camera_on: bool,
    camera: CameraView,
    camera_start: CameraView,
    schedules: Vec<Schedule>,
    fade: Fade,
    dialogue: Option<Dialogue>,
    choice: Option<Choice>,
    window: (Option<i32>, Option<i32>),
    music: Option<u16>,
    /// Op 0x34/0x35: the area the scene switched to (`None`: the event's
    /// own zone).
    area: Option<u16>,
    /// The player's event pose when op 0x34/0x35 switched the scene back
    /// from another area's stage to the event's own zone. While the player
    /// still holds it, its pose is the other stage's, not this zone's.
    returned_pose: Option<Pose>,
    /// The player's event pose when the scene left for another area.
    left_pose: Option<Pose>,
    /// Op 0x77: the pinned hour and forced weather (0xFF = unchanged).
    sky: Option<(i32, i32)>,
    skip_allowed: bool,
    female: bool,
    player_name: String,
    player_commit: Option<Pose>,
    notes: BTreeSet<Note>,
    named_effects: Vec<NamedEffectRequest>,
    named_effect_serial: u64,
    player_banks: Vec<PlayerBankStart>,
    action_visuals: Vec<ActionVisualStart>,
    door_statuses: Vec<DoorStatus>,
    actor_flag_writes: Vec<ActorFlagWrite>,
    /// Messages opened so far, and the (message, page) whose speaker last
    /// queued lip flap.
    dialogue_serial: u64,
    spoken: Option<(u64, usize)>,
    speech_rule: crate::face::SpeechRule,
    /// re870: the update replies the host installed.
    pub(crate) update_replies: Option<UpdateReplies>,
    /// re907: the computed update replies the host installed.
    pub(crate) update_server: Option<UpdateServer>,
    host_writes: Vec<HostWrite>,
    /// Op 0x20's interaction hold, and whether op 0x30 kept it past the end.
    interaction_hold: u8,
    hold_kept: bool,
    /// Op 0x38's presentation-mode word (0: none).
    presentation_mode: u16,
    /// Op 0xAC sub 2: actors the mode word does not hide (sub 3 removes
    /// one). The client keeps this as an entity flag until sub 3 or the
    /// entity is reset; the engine drops it with the event (ENGINE).
    kept_drawn: BTreeSet<u32>,
    /// The combined mode word when the event went live (after the entry-0
    /// initializers), which decides the one-shot tint reset.
    live_mode: u16,
    /// What the end did with the mode word (set at teardown).
    end_presentation: Option<EndPresentation>,
    /// The NPC participants' event poses at teardown.
    npc_end_poses: Vec<EndPose>,
    /// End poses a walk in flight set that its steps would have grounded
    /// (`walk_end`), grounded by the step that ended the event.
    end_walk_ground: Vec<u32>,
    bgm_volume: Option<BgmVolume>,
    /// Op 0x75 sub 0: the sub-area the scene's model slot holds.
    sub_area: Option<u16>,
    named_tasks: Option<named::NamedTasks>,
    named_task_failure: Option<String>,
    strings: BTreeMap<u16, String>,
    pointers: BTreeMap<i32, (usize, usize)>,
    rng: u32,
    /// Instructions run so far (for checks).
    pub executed: u64,
    opcodes: BTreeMap<(u8, Option<u8>), u64>,
    /// re871: the event update replies the host serves (op 0x43): the
    /// option the script sends (zone work 0x1001) and the eight parameters
    /// the reply writes over zone work 0x1002..0x1009.
    updates: Vec<EventUpdate>,
    /// re871: the options the script sent, in order (for checks).
    updates_sent: Vec<i32>,
}

/// re871: one event update reply the host serves (the server's
/// `updateEvent` answer to the client's update request, op 0x43 sub 0).
/// `option`: the value the script sends (zone work 0x1001 at the request);
/// `params`: what the reply writes over the event parameters (zone work
/// 0x1002..0x1009). An option without a reply leaves the parameters as
/// they are (the engine as its own server, as before re871).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EventUpdate {
    pub option: i32,
    pub params: [i32; 8],
}

/// Convert a client-frame position to the world frame.
pub fn to_world(p: Vec3) -> Vec3 {
    Vec3::new(p.x, -p.y, p.z)
}

/// Convert a world position to the client frame.
pub fn to_client(p: Vec3) -> Vec3 {
    Vec3::new(p.x, -p.y, p.z)
}

/// Client heading (radians) to world heading.
pub fn heading_to_world(theta: f32) -> f32 {
    wrap(theta + std::f32::consts::FRAC_PI_2)
}

/// World heading to client heading (radians).
pub fn heading_to_client(h: f32) -> f32 {
    wrap(h - std::f32::consts::FRAC_PI_2)
}

fn wrap(a: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    let mut a = a % TAU;
    if a > PI {
        a -= TAU;
    }
    if a < -PI {
        a += TAU;
    }
    a
}

impl Player {
    /// Start `event` in `data`'s zone. Fails when no block joins it.
    pub fn start(data: ZoneData, event: u16, setup: Setup) -> Result<Self, String> {
        Self::start_inner(data, event, setup, None, false)
    }

    /// Like `start`, with event-warp collision available during initialization.
    pub fn start_with_warp_ground(
        data: ZoneData,
        event: u16,
        setup: Setup,
        warp_ground: &WarpGround<'_>,
    ) -> Result<Self, String> {
        Self::start_inner(data, event, setup, Some(warp_ground), false)
    }

    /// A real host must drain/reply to typed actor/area tasks. This is bound
    /// before initialization, unlike the observer-only legacy trace API.
    pub fn start_strict_with_warp_ground(
        data: ZoneData,
        event: u16,
        setup: Setup,
        warp_ground: &WarpGround<'_>,
    ) -> Result<Self, String> {
        Self::start_inner(data, event, setup, Some(warp_ground), true)
    }

    fn start_inner(
        data: ZoneData,
        event: u16,
        setup: Setup,
        warp_ground: Option<&WarpGround<'_>>,
        strict_named: bool,
    ) -> Result<Self, String> {
        let joining: Vec<(usize, u32)> = data
            .script
            .joining(event)
            .map(|(i, b)| (i, b.actor))
            .collect();
        if joining.is_empty() {
            return Err(format!(
                "no block of zone {} joins event {event}",
                data.zone
            ));
        }
        let state = |a: &Actor| ActorState {
            id: a.id,
            name: a.name.clone(),
            pose: Pose {
                position: to_client(a.position),
                heading: heading_to_client(a.heading),
            },
            real: Pose {
                position: to_client(a.position),
                heading: heading_to_client(a.heading),
            },
            hidden: a.spawned,
            alpha: 1.,
            alpha_from: 1.,
            floating: false,
            walk_speed: WALK_SPEED,
            walk: None,
            moving: false,
            snap: false,
            warp_snap: false,
            warp_area: None,
            warp_floating: false,
            motion: None,
            routine: None,
            emote: None,
            idle: None,
            look_at: None,
            world_light: None,
            flags: ActorFlags::default(),
            face: crate::face::Face::new(a.id),
            block: None,
            threads: [Thread::free(); THREAD_SLOTS],
            current: None,
            local: [0; LOCAL_WORK],
            suspended: false,
            unplaced: a.spawned,
        };
        let mut actors = vec![state(&Actor {
            id: PLAYER_ACTOR,
            ..setup.player.clone()
        })];
        for a in &setup.actors {
            if a.id != PLAYER_ACTOR && !actors.iter().any(|s| s.id == a.id) {
                actors.push(state(a));
            }
        }
        let mut notes = BTreeSet::new();
        for (block, id) in &joining {
            match actors.iter_mut().find(|a| a.id == *id) {
                Some(a) => a.block = Some(*block),
                None => {
                    notes.insert(Note::MissingActor(*id));
                }
            }
        }
        // Provided actors that do not join still carry their block, so
        // threads started on them run (they get no event entry thread).
        for a in &mut actors {
            if a.block.is_none() {
                a.block = data.script.blocks.iter().position(|b| b.actor == a.id);
            }
        }
        let mut player = Self {
            data,
            event,
            actors,
            zone_work: [0; 0x60],
            memorize: [0; 0x40],
            work_1700: [0; 0x20],
            params: [0; 8],
            clock: 0.,
            elapsed: 1.,
            finished: false,
            aborted: false,
            camera_on: false,
            camera: setup.camera,
            camera_start: setup.camera,
            schedules: Vec::new(),
            fade: Fade {
                from: [0.; 4],
                to: [0.; 4],
                start: 0.,
                duration: 0.,
            },
            dialogue: None,
            choice: None,
            window: (None, None),
            music: None,
            area: None,
            returned_pose: None,
            left_pose: None,
            sky: None,
            skip_allowed: false,
            female: setup.female,
            player_name: setup.player.name.clone(),
            player_commit: None,
            notes,
            named_effects: Vec::new(),
            named_effect_serial: 0,
            player_banks: Vec::new(),
            action_visuals: Vec::new(),
            door_statuses: Vec::new(),
            actor_flag_writes: Vec::new(),
            dialogue_serial: 0,
            spoken: None,
            speech_rule: crate::face::SpeechRule::default(),
            update_replies: None,
            update_server: None,
            host_writes: Vec::new(),
            interaction_hold: 0,
            hold_kept: false,
            presentation_mode: 0,
            kept_drawn: BTreeSet::new(),
            live_mode: mode::SERVER,
            end_presentation: None,
            npc_end_poses: Vec::new(),
            end_walk_ground: Vec::new(),
            bgm_volume: None,
            sub_area: None,
            named_tasks: if strict_named {
                Some(named::NamedTasks::new()?)
            } else {
                None
            },
            named_task_failure: None,
            strings: BTreeMap::new(),
            pointers: BTreeMap::new(),
            rng: 0x2545_F491,
            executed: 0,
            opcodes: BTreeMap::new(),
            updates: Vec::new(),
            updates_sent: Vec::new(),
        };
        player.zone_work[2..10].copy_from_slice(&setup.params);
        // Each runner: entry 0 runs at priority 0x80 until it yields, then
        // thread 0 becomes the event entry at priority 0x10.
        for r in 0..player.actors.len() {
            let Some(block) = player.actors[r].block else {
                continue;
            };
            let b = &player.data.script.blocks[block];
            let Some(entry) = b.entry_for(event) else {
                continue;
            };
            let main_ip = b.entries[entry].offset as usize;
            let init_ip = b.entries.first().map_or(0, |e| e.offset as usize);
            player.actors[r].threads[0] = Thread {
                priority: 0x80,
                ip: init_ip,
                tag: 0,
                ..Thread::free()
            };
            player.run_slice(r, 0, warp_ground);
            if player.actors[r].threads[0].named_ticket.is_some() {
                return Err(
                    "Strict event initializer needs a named load continuation not yet admitted"
                        .into(),
                );
            }
            player.actors[r].threads[0] = Thread {
                priority: 0x10,
                ip: main_ip,
                tag: entry as u8,
                ..Thread::free()
            };
        }
        // The event goes live once every runner's initializer has yielded
        // (an op 0x38 there is already in force).
        player.live_mode = player.presentation_mode | mode::SERVER;
        Ok(player)
    }

    pub fn zone(&self) -> u32 {
        self.data.zone
    }

    pub fn event(&self) -> u16 {
        self.event
    }
    /// Drain each actual2C/2D start once. The consumer must additionally bind
    /// current actor generations and the active area's resource provider.
    pub fn drain_named_effects(&mut self) -> Vec<NamedEffectRequest> {
        std::mem::take(&mut self.named_effects)
    }

    /// Every op 0x7D player bank start so far, oldest first (bounded).
    pub fn player_bank_starts(&self) -> &[PlayerBankStart] {
        &self.player_banks
    }

    /// Every op 0x73 / 0xAD action visual start so far, oldest first
    /// (bounded).
    pub fn action_visual_starts(&self) -> &[ActionVisualStart] {
        &self.action_visuals
    }

    /// Every door animation-status write so far (ops 0x4C/0x4D/0x8E/0x8F),
    /// oldest first (bounded).
    pub fn door_statuses(&self) -> &[DoorStatus] {
        &self.door_statuses
    }

    /// Face totals so far (re688): blinks started and the actors that
    /// blinked, mouth movements started and the actors that moved their
    /// mouths, and the lines spoken by an actor.
    pub fn face_report(&self) -> FaceReport {
        let mut r = FaceReport::default();
        for a in &self.actors {
            r.blinks += a.face.blinks;
            r.blinkers += usize::from(a.face.blinks > 0);
            r.mouths += a.face.mouths;
            r.speakers += usize::from(a.face.mouths > 0);
            r.lines += a.face.lines;
        }
        r
    }

    /// Every actor-flag write so far (ops 0x7C/0x81/0x84/0x86/0x92/0x94/
    /// 0x95/0x96), oldest first (bounded).
    pub fn actor_flag_writes(&self) -> &[ActorFlagWrite] {
        &self.actor_flag_writes
    }

    /// Every host-state op so far (SPEC-event-host-state: ops 0x20, 0x38,
    /// 0x5C A0/A1, 0x5D, 0x5F 0/1, 0x69, 0x75, 0x8A, 0x8B, 0x9E, 0xC8),
    /// oldest first (bounded).
    pub fn host_writes(&self) -> &[HostWrite] {
        &self.host_writes
    }

    /// Op 0x20: whether the interaction hold is set. After the end it is
    /// set only when op 0x30 ran in the event.
    pub fn interaction_hold(&self) -> bool {
        self.interaction_hold != 0
    }

    /// Op 0x38: the event presentation-mode word (W | 0x2000), 0 when the
    /// event set none or has ended.
    pub fn presentation_mode(&self) -> u16 {
        self.presentation_mode
    }

    /// Whether the event's mode word hides the actor `id` this frame: it
    /// takes no part in the event and the word's PC (0x2) or NPC (0x10) bit
    /// is set. The class follows the id ([`mode::Class::of`]).
    pub fn hides_non_participant(&self, id: u32) -> bool {
        self.hides_as(id, mode::Class::of(id))
    }

    /// [`Self::hides_non_participant`] for an actor whose class the host
    /// decides (an engine party member that stands for another player's
    /// character has an NPC-style id but is a PC).
    ///
    /// The client marks as taking part only the entities whose script block
    /// joins the event (its exact id or the wildcard entry) and the player;
    /// an actor the event merely names (a speaker, a look or camera target,
    /// a block it starts code on) without joining is hidden like any other
    /// entity. Op 0xAC sub 2 exempts an actor (sub 3 takes that back). The
    /// client recomputes this every frame, so it ends with the event (or a
    /// later op 0x38 without the bit).
    pub fn hides_as(&self, id: u32, class: mode::Class) -> bool {
        !self.finished
            && id != PLAYER_ACTOR
            && mode::hides_class(self.presentation_mode | mode::SERVER, class)
            && !self.takes_part(id)
            && !self.kept_drawn.contains(&id)
    }

    /// Whether `id` takes part in the event: its block joins the event.
    pub fn takes_part(&self, id: u32) -> bool {
        id == PLAYER_ACTOR
            || self.actors.iter().any(|a| {
                a.id == id
                    && a.block
                        .is_some_and(|b| self.data.script.blocks[b].joins(self.event))
            })
    }

    /// Whether the event hides non-participant NPCs (pets, party NPCs and
    /// creatures, which have NPC ids) this frame.
    pub fn hides_other_npcs(&self) -> bool {
        !self.finished && (self.presentation_mode | mode::SERVER) & mode::HIDE_OTHER_NPCS != 0
    }

    /// Whether the actor `id` had its model tint reset to neutral when the
    /// event went live (bit 0x200 clear then) and the event is still
    /// running. Only the actors that run the event (a block joining it)
    /// take part.
    pub fn neutral_tint(&self, id: u32) -> bool {
        !self.finished
            && self.live_mode & mode::KEEP_TINT == 0
            && self.actors.iter().any(|a| {
                a.id == id
                    && a.block
                        .is_some_and(|b| self.data.script.blocks[b].joins(self.event))
            })
    }

    /// The end's presentation (SPEC-event-host-state §2), once ended.
    pub fn end_presentation(&self) -> Option<EndPresentation> {
        self.end_presentation
    }

    /// The NPC participants' (joining actors') event poses at teardown, once
    /// ended (SPEC-event-host-state §2.5). Actors never placed are left out.
    pub fn npc_end_poses(&self) -> &[EndPose] {
        &self.npc_end_poses
    }

    /// Ops 0x5D / 0x5C A0/A1: the latest BGM volume request. It outlives the
    /// end, as in the client, until the next track starts.
    pub fn bgm_volume(&self) -> Option<BgmVolume> {
        self.bgm_volume
    }

    /// Op 0x75 sub 0: the sub-area whose model the scene loaded, if any.
    pub fn sub_area(&self) -> Option<u16> {
        self.sub_area
    }

    /// Actors whose overhead name the running event hid (op 0x92).
    pub fn hidden_names(&self) -> impl Iterator<Item = u32> + '_ {
        self.actors
            .iter()
            .filter(|a| a.flags.name_hidden)
            .map(|a| a.id)
    }

    /// Supply an explicitly authored initial pose for a missing event-only
    /// actor, before event time advances. Already provided actors and script
    /// initialization warps/walks take precedence. This changes only this
    /// event runner; it never commits a host player or population position.
    /// The actor stays hidden until an owned show instruction requests it.
    pub fn seed_unplaced_actor(&mut self, id: u32, position: Vec3, heading: f32) -> bool {
        if self.clock != 0. || id == PLAYER_ACTOR || !position.is_finite() || !heading.is_finite() {
            return false;
        }
        let Some(actor) = self.actors.iter_mut().find(|a| a.id == id && a.unplaced) else {
            return false;
        };
        let pose = Pose {
            position: to_client(position),
            heading: heading_to_client(heading),
        };
        actor.pose = pose;
        actor.real = pose;
        actor.unplaced = false;
        // The supplied height belongs to its authored remote scene. Do not
        // snap it to the source area's floor before that scene has loaded.
        actor.snap = false;
        actor.warp_snap = false;
        true
    }

    /// Advance by `dt` seconds. `ground` returns the world height of the
    /// floor below a world point, if any.
    pub fn step(&mut self, dt: f32, ground: &dyn Fn(Vec3) -> Option<f32>) {
        self.step_with_warp_ground(dt, ground, &|point, _, _| ground(point));
    }

    /// Ground scripted warps and explicit 1F/31 walks with the supplied
    /// actor/active-area-aware query; unplaced-actor fallback uses `ground`.
    pub fn step_with_warp_ground(
        &mut self,
        dt: f32,
        ground: &dyn Fn(Vec3) -> Option<f32>,
        warp_ground: &WarpGround<'_>,
    ) {
        if self.finished {
            return;
        }
        let ticks = if dt.is_finite() && dt > 0. {
            (dt * TICKS_PER_SECOND).min(20.)
        } else {
            0.
        };
        self.elapsed = ticks;
        self.clock += ticks;
        for a in &mut self.actors {
            a.moving = false;
        }
        // Auto-advance pages that ask for it.
        if let Some(d) = &mut self.dialogue {
            d.shown += ticks;
            if let Some(units) = d.pages[d.page].1.auto_units {
                if d.shown >= units as f32 * TICKS_PER_SECOND {
                    self.confirm();
                }
            }
        }
        for r in 0..self.actors.len() {
            if self.finished {
                break;
            }
            if self.actors[r].block.is_none() || self.actors[r].suspended {
                continue;
            }
            // The lowest priority value runs; ties go to the later slot.
            let mut best: Option<usize> = None;
            for (i, t) in self.actors[r].threads.iter().enumerate() {
                if t.priority != FREE
                    && best.is_none_or(|b| t.priority <= self.actors[r].threads[b].priority)
                {
                    best = Some(i);
                }
            }
            self.actors[r].current = best;
            if let Some(slot) = best {
                self.run_slice(r, slot, Some(warp_ground));
            }
        }
        for a in 1..self.actors.len() {
            if !self.actors[a].hidden {
                self.place_unplaced(a);
            }
        }
        self.apply_walks(ground, warp_ground);
        self.update_presentation();
        self.advance_faces(ticks);
        // Engine host policy: some owned scene entries return from every
        // runner without an explicit end-event instruction. Complete only
        // after their work and visible prompts have drained. A parked or
        // suspended live runner still owns the event, regardless of age.
        if self.dialogue.is_none()
            && self.choice.is_none()
            && self.schedules.is_empty()
            && !self
                .notes
                .iter()
                .any(|n| matches!(n, Note::Undecodable(_, _)))
            && self
                .actors
                .iter()
                .all(|a| a.threads.iter().all(|t| t.priority == FREE))
        {
            self.finish();
        }
        if self.finished {
            self.ground_end(ground);
            self.ground_end_walks(warp_ground);
        }
    }

    /// Confirm the open page (Enter). Closes the window after its last page.
    pub fn confirm(&mut self) {
        if let Some(d) = &mut self.dialogue {
            if d.page + 1 < d.pages.len() {
                d.page += 1;
                d.shown = 0.;
            } else {
                // re699 (SPEC-event-actor-flags §6.6): under the client's
                // rule the closed window ends its speaker's line (op 0x23).
                let speaker = d.speaker_actor;
                self.dialogue = None;
                if self.speech_rule == crate::face::SpeechRule::Message {
                    let clock = self.clock;
                    if let Some(actor) = speaker.and_then(|s| self.actors.get_mut(s)) {
                        actor.face.hush(clock);
                    }
                }
            }
        }
    }

    /// re699: how message windows drive their speaker's lip flap. The
    /// default (re702) is the client's [`crate::face::SpeechRule::Message`];
    /// [`crate::face::SpeechRule::Page`] is re688's.
    pub fn set_speech_rule(&mut self, rule: crate::face::SpeechRule) {
        self.speech_rule = rule;
    }

    /// re870: answer this event's updates with `replies` ([`UpdateReplies`]).
    pub fn set_update_replies(&mut self, replies: UpdateReplies) {
        self.update_replies = Some(replies);
    }

    /// re907: answer this event's updates with `server` ([`UpdateServer`];
    /// after re870's tally, before re871's fixed replies).
    pub fn set_update_server(&mut self, server: UpdateServer) {
        self.update_server = Some(server);
    }

    /// Move the choice highlight.
    pub fn choice_move(&mut self, delta: i32) {
        if let Some(c) = &mut self.choice {
            let n = c.options.len().max(1) as i32;
            c.selected = (c.selected as i32 + delta).rem_euclid(n) as usize;
        }
    }

    /// Pick the highlighted option (`Some`) or cancel (`None`).
    pub fn choose(&mut self, pick: bool) {
        if let Some(c) = &mut self.choice {
            if c.result.is_none() {
                c.result = Some(pick.then(|| c.numbers.get(c.selected).copied().unwrap_or(0)));
            }
        }
    }

    /// Gate N1: pick the open choice's option whose message number (its
    /// index among all options, hidden ones included) is `number`, if it is
    /// shown; returns whether it was picked.
    pub fn choose_number(&mut self, number: usize) -> bool {
        if let Some(c) = &mut self.choice {
            if c.result.is_none() {
                if let Some(at) = c.numbers.iter().position(|n| *n == number) {
                    c.selected = at;
                    c.result = Some(Some(number));
                    return true;
                }
            }
        }
        false
    }

    pub fn finished(&self) -> bool {
        self.finished
    }

    /// Finished through the interpreter without an abort or undecodable form.
    /// This is an execution receipt, not a claim of complete visual fidelity.
    pub fn completed(&self) -> bool {
        self.finished
            && self.pending_named_tasks() == 0
            && self.named_task_failure.is_none()
            && !self.aborted
            && !self
                .notes
                .iter()
                .any(|n| matches!(n, Note::Undecodable(_, _)))
    }

    /// End the event now (debug skip, or a host abort).
    pub fn abort(&mut self) {
        if !self.finished {
            self.aborted = true;
        }
        self.finish();
    }

    pub fn skip_allowed(&self) -> bool {
        self.skip_allowed
    }

    /// The event camera, while it is on.
    pub fn camera(&self) -> Option<CameraView> {
        self.camera_on.then_some(self.camera)
    }

    /// Screen fade colour (straight RGBA, alpha 0 = clear).
    pub fn fade(&self) -> [f32; 4] {
        self.fade_at(self.clock)
    }

    pub fn dialogue(&self) -> Option<DialogueView<'_>> {
        let d = self.dialogue.as_ref()?;
        Some(DialogueView {
            speaker: d.speaker.as_deref(),
            text: &d.pages[d.page].0,
            page: d.page,
            pages: d.pages.len(),
            window: (d.window.0.or(self.window.0), d.window.1.or(self.window.1)),
        })
    }

    pub fn choice(&self) -> Option<ChoiceView<'_>> {
        let c = self.choice.as_ref()?;
        (c.result.is_none()).then_some(ChoiceView {
            question: &c.question,
            options: &c.options,
            items: &c.items,
            selected: c.selected,
        })
    }

    /// The event clock, in ticks since the start (the time base of
    /// [`Motion::start`] and [`Emote::start`]).
    pub fn clock(&self) -> f32 {
        self.clock
    }

    /// Op 0x34/0x35: the area the scene is switched to, when it is not the
    /// event's own zone. The host loads it, or degrades (it keeps drawing
    /// its own zone under a covering fade). re828: the operand is a client
    /// area id, so a zone from 256 is its own area 444 higher
    /// (`formats::event::zone_area`: Western Adoulin's scripts switch to
    /// 700, which is not another stage).
    pub fn area(&self) -> Option<u16> {
        self.area
            .filter(|a| u32::from(*a) != formats::event::zone_area(self.data.zone))
    }

    /// Op 0x77: the pinned Vana'diel hour (0..23) and forced weather
    /// (`None` for each when unchanged), until op 0x78 or the end.
    pub fn sky(&self) -> Option<(Option<u8>, Option<u8>)> {
        let (hour, weather) = self.sky?;
        let pick = |v: i32| (v != 0xFF).then(|| v.clamp(0, 255) as u8);
        Some((pick(hour).map(|h| h % 24), pick(weather)))
    }

    /// The BGM the event selected (op 0x5C slot 0), if any.
    pub fn music(&self) -> Option<u16> {
        self.music
    }

    /// The player's pose the event moved through the server (op 0x47),
    /// which the host should keep after the event.
    pub fn player_commit(&self) -> Option<(Vec3, f32)> {
        self.player_commit
            .map(|p| (to_world(p.position), heading_to_world(p.heading)))
    }

    /// re871: the event update replies this event is served (see
    /// [`EventUpdate`]); set before the first step.
    pub fn set_event_updates(&mut self, updates: &[EventUpdate]) {
        self.updates = updates.to_vec();
    }

    /// re871: the options the script's update requests sent, in order.
    pub fn updates_sent(&self) -> &[i32] {
        &self.updates_sent
    }

    /// Choice result (zone work 0x1000).
    pub fn result(&self) -> i32 {
        self.zone_work[0]
    }

    /// Gate N1: zone work `0x1000 + index` (0 when out of range). The
    /// engine, as the server, reads an event's outcome from it at the end
    /// (e.g. the mission a gate guard's menu left in 0x1001).
    pub fn zone_work(&self, index: usize) -> i32 {
        self.zone_work.get(index).copied().unwrap_or(0)
    }

    pub fn actors(&self) -> impl Iterator<Item = ActorView> + '_ {
        let speaker = self.dialogue.as_ref().and_then(|d| d.speaker_actor);
        self.actors.iter().enumerate().map(move |(i, a)| ActorView {
            id: a.id,
            position: to_world(a.pose.position),
            heading: heading_to_world(a.pose.heading),
            hidden: a.hidden,
            floating: a.floating,
            alpha: a.alpha,
            moving: a.moving,
            talking: speaker == Some(i),
            motion: a.motion,
            routine: a.routine,
            emote: a.emote,
            idle: a.idle,
            look_at: a.look_at,
            world_light: a.world_light,
            flags: a.flags,
            face: a.face.pose(),
        })
    }

    /// One actor's view.
    pub fn actor(&self, id: u32) -> Option<ActorView> {
        self.actors().find(|a| a.id == id)
    }

    /// Live instruction positions, including intentionally parked threads.
    pub fn threads(&self) -> Vec<ThreadView> {
        self.actors
            .iter()
            .flat_map(|actor| {
                actor.threads.iter().enumerate().filter_map(|(slot, t)| {
                    if t.priority == FREE {
                        return None;
                    }
                    let opcode = actor
                        .block
                        .and_then(|b| ops::decode(&self.data.script.blocks[b].code, t.ip).ok())
                        .map(|i| (i.op, i.sub));
                    Some(ThreadView {
                        actor: actor.id,
                        slot,
                        priority: t.priority,
                        offset: t.ip,
                        opcode,
                        suspended: actor.suspended,
                        tag: t.tag,
                        substate: t.sub,
                        requester: t.requester.map(|r| self.actors[r].id),
                    })
                })
            })
            .collect()
    }

    /// Everything the run noted (unknown or ignored forms, missing data).
    pub fn notes(&self) -> &BTreeSet<Note> {
        &self.notes
    }

    /// Opcodes executed so far, by (opcode, sub-op), with counts.
    pub fn opcodes(&self) -> &BTreeMap<(u8, Option<u8>), u64> {
        &self.opcodes
    }

    fn note(&mut self, note: Note) {
        if self.notes.insert(note) {
            log::info!("event {}/{}: {note:?}", self.data.zone, self.event);
        }
    }

    /// One frame of each actor's face timers (SPEC-event-actor-flags §6):
    /// a newly shown page queues its speaker's mouth movements (under
    /// [`Player::set_speech_rule`]), then every actor's blink and lip-flap
    /// countdowns run under ops 0x81/0x7C.
    fn advance_faces(&mut self, ticks: f32) {
        let shown = self.dialogue.as_ref().map(|d| (d.serial, d.page));
        if shown.is_some() && shown != self.spoken {
            self.spoken = shown;
            if let Some(d) = &self.dialogue {
                let text = crate::face::voiced_text(
                    self.speech_rule,
                    d.pages.iter().map(|p| p.0.as_str()),
                    d.page,
                );
                if let (Some(actor), Some(text)) =
                    (d.speaker_actor.and_then(|s| self.actors.get_mut(s)), text)
                {
                    actor.face.speak(&text);
                }
            }
        }
        let clock = self.clock;
        for a in &mut self.actors {
            let (blink, lip) = (a.flags.blink, a.flags.lip_flap);
            a.face.advance(clock, ticks, blink, lip);
        }
    }

    fn finish(&mut self) {
        if self.finished {
            return;
        }
        self.finished = true;
        self.dialogue = None;
        self.choice = None;
        self.camera_on = false;
        self.schedules.clear();
        if let Some(tasks) = &mut self.named_tasks {
            tasks.finish(!self.aborted);
        }
        // Teardown reads the mode word before clearing it (SPEC-event-host-
        // state §2): bit 0x1 commits the player's event pose as its real
        // one, and bit 0x4 has kept the real pose on the event body all
        // along. A pose in another area is not kept (engine policy: the
        // player stays in its own zone).
        let word = self.presentation_mode | mode::SERVER;
        // A pose last set on another area's stage and carried back by the
        // switch home (no op placed the player since) is that stage's too.
        let carried_back = self.returned_pose.is_some_and(|pose| {
            self.actors
                .iter()
                .find(|a| a.id == PLAYER_ACTOR)
                .is_some_and(|a| a.pose == pose)
        });
        let on_other_stage = self.area().is_some();
        let in_other_area = on_other_stage || carried_back;
        let keep =
            word & (mode::KEEP_PLAYER_POSE | mode::LIVE_PLAYER_POSITION) != 0 && !in_other_area;
        if keep {
            if let Some(player) = self.actors.iter_mut().find(|a| a.id == PLAYER_ACTOR) {
                player.real = player.pose;
            }
        }
        self.end_presentation = Some(EndPresentation {
            mode: word,
            player_pose: None,
            grounded: false,
            in_other_area: in_other_area
                && word & (mode::KEEP_PLAYER_POSE | mode::LIVE_PLAYER_POSITION) != 0,
        });
        // Every NPC participant's event pose, read before teardown returns
        // the engine's actors to their real (server) poses. Poses on another
        // area's stage (ops 0x34/0x35) are not this zone's (engine policy).
        // A walk still in flight ends where it stops (ENGINE policy,
        // `walk_end`), so the end does not depend on how long the pages
        // stayed open: a watched run and a skipped one end alike.
        let walk_ends: Vec<_> = (0..self.actors.len()).map(|a| self.walk_end(a)).collect();
        let mut end_walk_ground = Vec::new();
        self.npc_end_poses = self
            .actors
            .iter()
            .zip(walk_ends)
            .filter(|(a, _)| {
                !on_other_stage
                    && a.id != PLAYER_ACTOR
                    && !a.unplaced
                    && a.block
                        .is_some_and(|b| self.data.script.blocks[b].joins(self.event))
            })
            .map(|(a, walk_end)| {
                let (position, heading, grounded) =
                    walk_end.unwrap_or((a.pose.position, a.pose.heading, false));
                if grounded {
                    end_walk_ground.push(a.id);
                }
                EndPose {
                    id: a.id,
                    position: to_world(position),
                    heading: heading_to_world(heading),
                    hidden: a.hidden || a.alpha <= 0.,
                    floating: a.floating,
                }
            })
            .collect();
        self.end_walk_ground = end_walk_ground;
        self.area = None;
        self.sky = None;
        // Teardown clears the presentation mode and, unless op 0x30 ran,
        // the interaction hold (SPEC-event-host-state).
        self.presentation_mode = 0;
        self.kept_drawn.clear();
        if !self.hold_kept {
            self.interaction_hold = 0;
        }
        for a in &mut self.actors {
            a.pose = a.real;
            a.walk = None;
            a.look_at = None;
            a.routine = None;
            a.emote = None;
            a.idle = None;
        }
        if keep {
            let pose = self
                .actors
                .iter()
                .find(|a| a.id == PLAYER_ACTOR)
                .map(|p| (to_world(p.real.position), heading_to_world(p.real.heading)));
            if let Some(end) = &mut self.end_presentation {
                end.player_pose = pose;
            }
        }
    }

    /// Bit 0x8000 at the end: the kept player pose goes on the ground below
    /// it (the client probes 50 units). Runs once, when the end happens in a
    /// step that has a ground query.
    fn ground_end(&mut self, ground: &dyn Fn(Vec3) -> Option<f32>) {
        let Some(end) = &mut self.end_presentation else {
            return;
        };
        if end.grounded || end.mode & mode::END_GROUND_SNAP == 0 {
            return;
        }
        let Some((position, heading)) = end.player_pose else {
            return;
        };
        if let Some(y) = ground(position).filter(|y| (y - position.y).abs() <= 50.) {
            let position = Vec3::new(position.x, y, position.z);
            end.player_pose = Some((position, heading));
            end.grounded = true;
            if let Some(p) = self.actors.iter_mut().find(|a| a.id == PLAYER_ACTOR) {
                p.real.position = to_client(position);
                p.pose = p.real;
            }
        }
    }

    /// Ground the end poses of walks the event ended in flight as their
    /// own steps (the op 1F/31 tail) ground them.
    fn ground_end_walks(&mut self, warp_ground: &WarpGround<'_>) {
        for id in std::mem::take(&mut self.end_walk_ground) {
            if let Some(end) = self.npc_end_poses.iter_mut().find(|e| e.id == id) {
                if let Some(y) = warp_ground(end.position, false, None) {
                    end.position.y = y;
                }
            }
        }
    }

    fn apply_walks(&mut self, ground: &dyn Fn(Vec3) -> Option<f32>, warp_ground: &WarpGround<'_>) {
        for a in &mut self.actors {
            let warp = std::mem::take(&mut a.warp_snap);
            if std::mem::take(&mut a.snap) && !(if warp { a.warp_floating } else { a.floating }) {
                let point = to_world(a.pose.position);
                let hit = if warp {
                    warp_ground(point, a.id == PLAYER_ACTOR, a.warp_area)
                } else {
                    ground(point)
                };
                if let Some(y) = hit {
                    a.pose.position.y = -y;
                }
            }
        }
    }

    fn update_presentation(&mut self) {
        // Camera: the latest started shot that has a camera command.
        let mut shot: Option<CameraView> = None;
        let mut fade: Option<Fade> = None;
        for s in &self.schedules {
            let Some(file) = self.data.effects.get(&s.file) else {
                continue;
            };
            let Some(schedule) = file.schedule(s.name) else {
                continue;
            };
            for (command, start) in schedule.commands.iter().zip(schedule.starts()) {
                let begin = s.start + start as f32;
                if self.clock < begin {
                    continue;
                }
                match command.action {
                    camera::Action::Camera(name) => {
                        if let Some(path) = file.path(name) {
                            let d = (command.duration as f32).max(1.);
                            let t = ((self.clock - begin) / d).clamp(0., 1.);
                            let current = camera::Sample {
                                eye: to_client(self.camera_start.eye).to_array(),
                                target: to_client(self.camera_start.target).to_array(),
                                lens: 192. / (self.camera_start.fov * 0.5).tan(),
                                roll: self.camera_start.roll,
                            };
                            let sample = path.sample(t, Some(current));
                            shot = Some(CameraView {
                                eye: to_world(Vec3::from(sample.eye)),
                                target: to_world(Vec3::from(sample.target)),
                                fov: lens_fov(sample.lens),
                                roll: sample.roll,
                            });
                        }
                    }
                    camera::Action::Fade(colour) => {
                        let to = fade_colour(colour);
                        let candidate = Fade {
                            from: [0.; 4],
                            to,
                            start: begin,
                            duration: command.duration as f32,
                        };
                        if fade.is_none_or(|f| f.start <= begin) {
                            fade = Some(candidate);
                        }
                    }
                    _ => {}
                }
            }
        }
        if let Some(view) = shot {
            if self.camera_on {
                self.camera = view;
            }
        }
        if let Some(f) = fade {
            if f.start != self.fade.start || f.to != self.fade.to {
                let current = self.fade_at(f.start);
                self.fade = Fade { from: current, ..f };
            }
        }
        // Drop finished schedules but keep the last camera shot and fade
        // (their end state holds).
        let clock = self.clock;
        self.schedules.retain(|s| clock < s.start + s.length + 1.);
    }

    /// The fade at `clock`: interpolated with premultiplied colour, so a
    /// fade from clear to black darkens without passing through the clear
    /// colour's tint.
    fn fade_at(&self, clock: f32) -> [f32; 4] {
        let f = &self.fade;
        if f.duration <= 0. || clock >= f.start + f.duration {
            return f.to;
        }
        let t = ((clock - f.start) / f.duration).clamp(0., 1.);
        let a = f.from[3] + (f.to[3] - f.from[3]) * t;
        if a <= 1e-6 {
            return [0.; 4];
        }
        let premul = |c: &[f32; 4], i: usize| c[i] * c[3];
        let mut out = [0., 0., 0., a];
        for (i, v) in out.iter_mut().take(3).enumerate() {
            *v = ((premul(&f.from, i) + (premul(&f.to, i) - premul(&f.from, i)) * t) / a)
                .clamp(0., 1.);
        }
        out
    }
}

/// Fade colour word 0xAABBGGRR (0x80 = 1.0) to straight RGBA.
fn fade_colour(word: u32) -> [f32; 4] {
    let b = word.to_le_bytes();
    std::array::from_fn(|i| (b[i] as f32 / 128.).min(1.))
}

#[cfg(test)]
mod tests;

#[cfg(test)]
#[path = "event/named_tests.rs"]
mod named_tests;
