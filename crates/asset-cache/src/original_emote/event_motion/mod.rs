//! Bounded actor named-program registry. Requested names, live schedulers and
//! actor-owned installed body controllers have separate lifetimes.
use super::{EventRoutine, Scoped};
use crate::{character::AnimatedCharacter, external_decode::sha256};
use std::{collections::BTreeMap, sync::Arc};
mod body;
mod cache;
pub mod catalog;
mod control;
mod creature;
pub use creature::{event_creature_rig, CreatureKey, ProviderKey};
mod ordinary;
mod plans;
pub use body::{BodyControllers, BodySample};
pub use cache::{ActorKey, ProviderCache};
pub use ordinary::{OrdinaryFamily, OrdinarySelection, OrdinaryState};
#[cfg(test)]
mod tests;
pub type ProviderIdentity = (u32, [u8; 32]);
pub type MissingDiagnostic = (u32, [u8; 4], Vec<ProviderIdentity>);
pub type BodyDiagnostic = (usize, [u8; 4], f32, i8, f32);
const MAX_TASKS: usize = 512;
const MAX_OPS: usize = 4096;
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Endpoint {
    pub entity: u32,
    pub generation: u64,
}
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Resource {
    pub file: u32,
    pub source: [u8; 32],
    pub record: u32,
    pub name: [u8; 4],
}
#[derive(Clone, Debug)]
pub enum Instruction {
    Marker,
    Body(usize),
    Ordinary {
        blend_in: f32,
    },
    ControlHold {
        target: bool,
        duration: i16,
    },
    /// Start this actor-owned program's action scheduler (event 2C with no
    /// action-result context). Emitted once at the program's start tick.
    Action,
    End,
}
#[derive(Clone, Debug)]
pub struct Command {
    pub delay: f32,
    pub op: Instruction,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BodyPolicy {
    Pc,
    NonPc,
}
#[derive(Clone, Debug)]
pub struct Program {
    pub body: BodyPolicy,
    pub rig: [u8; 32],
    pub resource: Resource,
    pub routine: Arc<EventRoutine>,
    pub commands: Vec<Command>,
    /// An actor-owned action scheduler (for example a creature's `damg`):
    /// its linked children, generators and sounds resolved from the actor's
    /// model and the resident system bank.
    pub action: Option<Arc<ActionProgram>>,
}
#[derive(Clone, Debug)]
pub struct ActionProgram {
    pub set: crate::action_effects::scheduler::ProgramSet,
    pub particles: crate::original_emote_particle::Particles,
}
/// Scheduler ops of a named actor program that are body/control work handled
/// by this runtime; any other op makes the program an action scheduler.
fn body_op(opcode: u8) -> bool {
    matches!(opcode, 0 | 1 | 5 | 7 | 8 | 0x28)
}
#[derive(Clone, Copy)]
struct ParsePolicy {
    body: BodyPolicy,
    garment: bool,
    bound_event: bool,
}
impl Program {
    /// Parse one explicit already-selected file. None is a local miss only;
    /// complete ready-missing admission is private to ActorProviders.
    pub fn resolve(
        file: u32,
        bytes: &[u8],
        name: [u8; 4],
        character: &AnimatedCharacter,
    ) -> Result<Option<Arc<Self>>, String> {
        Self::parse(
            file,
            bytes,
            name,
            character,
            &[],
            None,
            ParsePolicy {
                body: BodyPolicy::Pc,
                garment: false,
                bound_event: false,
            },
        )
    }
    /// A non-PC actor-owned action scheduler (SPEC-event-openings-mixed-closure,
    /// Yagudo damg). Only a linear root of pure action work is admitted: its
    /// own delays define the named task's lifetime, and children, generators,
    /// sounds and reactions are the action scheduler's. Bodies, holds, random
    /// blocks and branches in the root remain typed refusals.
    #[allow(clippy::too_many_arguments)] // Actor sources supply a PC skeleton.
    fn parse_action(
        file: u32,
        bytes: &[u8],
        name: [u8; 4],
        character: &AnimatedCharacter,
        resident: Option<&[u8]>,
        actor_sources: &[&[u8]],
        body: BodyPolicy,
        program: &formats::effect::Type7Program<'_>,
    ) -> Result<Self, String> {
        if [0, 2]
            .into_iter()
            .any(|s| program.sections[s].commands.iter().any(|c| c.opcode() != 0))
        {
            return Err("Actor action initializer/destructor consumer unsupported".into());
        }
        let mut commands = vec![Command {
            delay: 0.,
            op: Instruction::Action,
        }];
        let mut ended = false;
        for c in &program.sections[1].commands {
            let opcode = c.opcode();
            if matches!(opcode, 5 | 7 | 8 | 0x28)
                || matches!(
                    opcode,
                    0x31 | 0x32 | 0x3b | 0x3d | 0x3e | 0x64 | 0x65 | 0x67 | 0x69 | 0x6a | 0xaf
                )
            {
                return Err(format!(
                    "Actor action root op{opcode:02x} is not a linear action command"
                ));
            }
            let delay = c
                .data
                .get(..2)
                .map_or(0, |d| i16::from_le_bytes([d[0], d[1]]));
            if delay < 0 {
                return Err("Negative actor action delay not admitted".into());
            }
            commands.push(Command {
                delay: f32::from(delay),
                op: if opcode == 0 {
                    ended = true;
                    Instruction::End
                } else {
                    Instruction::Marker
                },
            });
            if ended {
                break;
            }
        }
        if !ended || commands.len() > MAX_OPS {
            return Err("Actor action root lacks its END or exceeds the bound".into());
        }
        let action = Self::resolve_action(bytes, name, resident, actor_sources, program)?;
        let scoped = Scoped::new(bytes)?;
        let record = scoped
            .records
            .iter()
            .find(|r| r.declared & 0x7f == 7 && r.tag == name)
            .ok_or("Actor action root record absent")?;
        Ok(Self {
            body,
            rig: character.semantic_rig_identity(),
            resource: Resource {
                file,
                source: sha256(bytes),
                record: u32::try_from(record.offset).map_err(|_| "Record overflow")?,
                name,
            },
            routine: Arc::new(EventRoutine {
                steps: vec![],
                clips: vec![],
                selectors: vec![],
                unresolved: vec![],
                taru_core_only: false,
            }),
            commands,
            action: Some(Arc::new(action)),
        })
    }
    /// Resolve an actor-owned root on the action scheduler: the program's own
    /// bank first, then the resident system bank, with semantic points from
    /// the actor's skeleton (a creature model is its own; a PC event bank
    /// takes its race movement source). Linear roots only.
    fn resolve_action(
        bytes: &[u8],
        name: [u8; 4],
        resident: Option<&[u8]>,
        actor_sources: &[&[u8]],
        program: &formats::effect::Type7Program<'_>,
    ) -> Result<ActionProgram, String> {
        if let Some(c) = program.sections[1].commands.iter().find(|c| {
            matches!(
                c.opcode(),
                0x31 | 0x32 | 0x3b | 0x3d | 0x3e | 0x64 | 0x65 | 0x67 | 0x69 | 0x6a | 0xaf
            )
        }) {
            return Err(format!(
                "Actor action root op{:02x} is not a linear action command",
                c.opcode()
            ));
        }
        let resident = resident.ok_or("Actor action scheduler needs the resident system bank")?;
        let has_skeleton = |b: &[u8]| {
            formats::rom::walk_chunks(b)
                .is_ok_and(|records| records.iter().any(|r| r.declared & 0x7f == 0x29))
        };
        let movement = if has_skeleton(bytes) {
            bytes
        } else {
            actor_sources
                .iter()
                .copied()
                .find(|b| has_skeleton(b))
                .ok_or("Actor action scheduler has no skeleton source for semantic points")?
        };
        let (set, particles, _) = crate::original_emote::resolve_event_action_program(
            bytes,
            Some(resident.to_vec()),
            movement,
            name,
        )?;
        Ok(ActionProgram { set, particles })
    }
    #[allow(clippy::too_many_arguments)] // The resident bank joins the actor's own sources.
    fn parse(
        file: u32,
        bytes: &[u8],
        name: [u8; 4],
        character: &AnimatedCharacter,
        actor_sources: &[&[u8]],
        resident: Option<&[u8]>,
        policy: ParsePolicy,
    ) -> Result<Option<Arc<Self>>, String> {
        let ParsePolicy {
            body,
            garment,
            bound_event,
        } = policy;
        let scoped = Scoped::new(bytes)?;
        let roots = scoped
            .records
            .iter()
            .enumerate()
            .filter(|(_, r)| r.declared & 0x7f == 7 && r.tag == name)
            .map(|(i, _)| i)
            .collect::<Vec<_>>();
        let root = match roots.as_slice() {
            [] => return Ok(None),
            [r] => *r,
            _ => return Err("Ambiguous named actor program; not ready-missing".into()),
        };
        let program = scoped.program(root)?;
        let has_action = program.sections[1]
            .commands
            .iter()
            .any(|c| !body_op(c.opcode()));
        let has_body = program.sections[1]
            .commands
            .iter()
            .any(|c| matches!(c.opcode(), 5 | 7 | 8 | 0x28));
        if has_action && !has_body {
            return Self::parse_action(
                file,
                bytes,
                name,
                character,
                resident,
                actor_sources,
                body,
                program,
            )
            .map(|p| Some(Arc::new(p)));
        }
        // A mixed root keeps its body/hold/reset steps on this runtime; the
        // action scheduler evaluates the same root for everything else (it
        // treats 05 as a no-op), so no command is serviced twice.
        let action = if has_action {
            Some(Arc::new(Self::resolve_action(
                bytes,
                name,
                resident,
                actor_sources,
                program,
            )?))
        } else {
            None
        };
        for section in [0, 2] {
            if program.sections[section]
                .commands
                .iter()
                .any(|c| c.opcode() != 0)
            {
                return Err(
                    "Actor named-program initializer/destructor consumer unsupported".into(),
                );
            }
        }
        let mut routine = if !program.sections[1]
            .commands
            .iter()
            .any(|command| command.opcode() == 5)
        {
            EventRoutine {
                steps: vec![],
                clips: vec![],
                selectors: vec![],
                unresolved: vec![],
                taru_core_only: false,
            }
        } else if let Some(proof) = character
            .canonical_taru_event_rig()
            .ok()
            .filter(|_| body == BodyPolicy::Pc && super::TaruEventRig::certified_file(file))
        {
            proof.require_source(file, bytes)?;
            EventRoutine::resolve_parts_policy(
                bytes,
                actor_sources,
                name,
                93,
                true,
                true,
                bound_event,
            )?
        } else {
            match EventRoutine::resolve_parts_policy(
                bytes,
                actor_sources,
                name,
                character.bone_count(),
                body == BodyPolicy::Pc,
                false,
                bound_event,
            ) {
                Ok(routine) => routine,
                // This sentinel is emitted only after complete scoped lookup
                // found no playable steps. The bound named path has a real
                // complete source closure; eligible exact misses are no-ops.
                Err(error) if bound_event && error == "Event routine has no playable clip step" => {
                    let mut unresolved = vec![];
                    let mut at = 0u16;
                    for command in &program.sections[1].commands {
                        if command.opcode() == 5 {
                            let selector = command
                                .data
                                .get(4..8)
                                .ok_or("Truncated named selector")?
                                .try_into()
                                .unwrap();
                            unresolved.push(super::MissingEventClip { at, selector });
                        }
                        let delay = command
                            .data
                            .get(..2)
                            .map_or(0, |d| u16::from_le_bytes([d[0], d[1]]));
                        at = at
                            .checked_add(delay)
                            .ok_or("Named routine timeline overflow")?;
                    }
                    EventRoutine {
                        steps: vec![],
                        clips: vec![],
                        selectors: vec![],
                        unresolved,
                        taru_core_only: false,
                    }
                }
                Err(error) => return Err(error),
            }
        };
        let mandatory: Vec<String> = routine
            .unresolved_clips()
            .iter()
            // A bound op05 whose family no attached scope holds plays nothing
            // and its timeline continues (SPEC-event-clip-scope, not found).
            .filter(|_| !bound_event)
            .map(|missing| {
                format!(
                    "{} at {}",
                    String::from_utf8_lossy(&missing.selector),
                    missing.at
                )
            })
            .collect();
        if body == BodyPolicy::Pc && !mandatory.is_empty() {
            return Err(format!(
                "Named PC wildcard program {} (file {file}) has unresolved mandatory clip {}, not ready-missing",
                String::from_utf8_lossy(&name),
                mandatory.join(", ")
            ));
        }
        for clip in routine.clips.iter().flatten() {
            ordinary::validate_clip(clip, character.bone_count())?;
        }
        if garment {
            let sources = actor_sources
                .iter()
                .map(|bytes| Scoped::new(bytes))
                .collect::<Result<Vec<_>, _>>()?;
            for (clips, selector) in routine.clips.iter_mut().zip(&routine.selectors) {
                if selector[3] != b'?' {
                    continue; // exact selectors do not acquire an implicit garment part
                }
                let tag = [selector[0], selector[1], selector[2], b'2'];
                let found = scoped
                    .find(0x2b, tag, &scoped.folders[root])
                    .map(|i| (&scoped, i))
                    .or_else(|| {
                        sources
                            .iter()
                            .find_map(|s| s.find(0x2b, tag, &[]).map(|i| (s, i)))
                    });
                if let Some((source, index)) = found {
                    let clip = formats::motion::parse_record(source.bytes, &source.records[index])
                        .map_err(|e| e.to_string())?;
                    ordinary::validate_clip(&clip, character.bone_count())?;
                    if routine.taru_core_only
                        && clip
                            .bones
                            .iter()
                            .map(|b| b.bone_index)
                            .collect::<std::collections::BTreeSet<_>>()
                            != (83..93).collect()
                    {
                        return Err("Certified Tarutaru garment partition differs".into());
                    }
                    clips.push(clip);
                }
            }
        }
        let mut step = 0;
        let mut at = 0u16;
        let mut commands = vec![];
        if action.is_some() {
            commands.push(Command {
                delay: 0.,
                op: Instruction::Action,
            });
        }
        for c in &program.sections[1].commands {
            let delay = if c.data.len() >= 2 {
                i16::from_le_bytes([c.data[0], c.data[1]])
            } else {
                0
            };
            if delay < 0 {
                return Err("Negative actor-program delay not admitted".into());
            }
            let op = match c.opcode() {
                0 => Instruction::End,
                1 => Instruction::Marker,
                5 => {
                    let selector: [u8; 4] = c
                        .data
                        .get(4..8)
                        .ok_or("Truncated body selector")?
                        .try_into()
                        .unwrap();
                    if bound_event
                        && routine
                            .unresolved_clips()
                            .iter()
                            .any(|missing| missing.at == at && missing.selector == selector)
                    {
                        Instruction::Marker // genuine ready miss preserves existing layers and delay
                    } else {
                        let n = step;
                        step += 1;
                        Instruction::Body(n)
                    }
                }
                0x07 | 0x08 => {
                    if c.header != (0x0300 | u32::from(c.opcode())) || c.data.len() != 8 {
                        return Err("Malformed scheduler07/08 record".into());
                    }
                    Instruction::ControlHold {
                        target: c.opcode() == 8,
                        duration: i16::from_le_bytes(c.data[2..4].try_into().unwrap()),
                    }
                }
                0x28 => {
                    if c.header != 0x0328 || c.data.len() != 8 {
                        return Err("Malformed scheduler28 float payload".into());
                    }
                    let blend_in = f32::from_le_bytes(c.data[4..8].try_into().unwrap());
                    crate::original_playback::Blend::new(blend_in).map_err(str::to_string)?;
                    Instruction::Ordinary { blend_in }
                }
                _ if action.is_some() => Instruction::Marker,
                _ => {
                    return Err(format!(
                        "Unsupported named actor opcode{:02x}; not ready-missing",
                        c.opcode()
                    ))
                }
            };
            commands.push(Command {
                delay: f32::from(delay),
                op,
            });
            at = at
                .checked_add(delay as u16)
                .ok_or("Named actor command timeline overflow")?;
        }
        if commands.len() > MAX_OPS || step != routine.steps().len() {
            return Err("Actor named-program/clip census differs".into());
        }
        Ok(Some(Arc::new(Self {
            body,
            rig: character.semantic_rig_identity(),
            resource: Resource {
                file,
                source: sha256(bytes),
                record: u32::try_from(scoped.records[root].offset)
                    .map_err(|_| "Record overflow")?,
                name,
            },
            routine: Arc::new(routine),
            action,
            commands,
        })))
    }
}
#[derive(Clone, Debug)]
pub struct Absent {
    name: [u8; 4],
    providers: Vec<(u32, [u8; 32])>,
}
impl Absent {
    pub fn name(&self) -> [u8; 4] {
        self.name
    }
    pub fn providers(&self) -> &[(u32, [u8; 32])] {
        &self.providers
    }
}
#[derive(Clone, Debug)]
pub enum IdentityLookup {
    Present(Resource),
    ReadyMissing(Absent),
    Pending,
    Unavailable(String),
}
#[derive(Clone, Debug)]
pub enum Lookup {
    Present(Arc<Program>),
    ReadyMissing(Absent),
    Pending,
    Unavailable(String),
}
#[derive(Clone, Debug)]
pub struct ActorProviders {
    key: ProviderKey,
    base: Vec<(u32, Arc<[u8]>)>,
    attached: Vec<(u32, Arc<[u8]>)>,
    allowed: BTreeMap<u32, [u8; 32]>,
    garment: u8,
    companions: BTreeMap<u32, Arc<[u8]>>,
    ready: bool,
    /// Resident system bank for actor-owned action children (hit2 et al.).
    resident: Option<Arc<[u8]>>,
}
impl ActorProviders {
    pub fn load(&mut self, file: u32, bytes: Option<Arc<[u8]>>) -> Result<(), String> {
        let expected = self
            .allowed
            .get(&file)
            .ok_or("Event bank omitted from certified provider manifest")?;
        let bytes = bytes.ok_or("Required event bank bytes unavailable")?;
        if sha256(&bytes) != *expected {
            return Err("Loaded event bank source differs from provider cache".into());
        }
        Scoped::new(&bytes)?;
        if !self.attached.iter().any(|(id, _)| *id == file)
            && self.attached.len() + self.base.len() >= 64
        {
            return Err("Actor provider closure exceeds supported ordered lookup bound".into());
        }
        self.attached.retain(|(id, _)| *id != file);
        self.attached.insert(0, (file, bytes));
        Ok(())
    }
    pub fn set_pending(&mut self, pending: bool) {
        self.ready = !pending;
    }
    pub fn lookup(&self, name: [u8; 4], character: &AnimatedCharacter) -> Lookup {
        if !self.ready {
            return Lookup::Pending;
        }
        // Native skeleton init routing searches attached sets by the original
        // name, then an auxiliary bank under ini0, then the main model's literal
        // init. A creature binding has no auxiliary bank, so this ordinary
        // attached-then-model order is that routing (SPEC-shadow152). PC
        // auxiliary-skeleton routing stays unadmitted.
        if name == *b"init" && !matches!(self.key, ProviderKey::Creature(_)) {
            return Lookup::Unavailable(
                "Special native init routing requires explicit consumer admission".into(),
            );
        }
        if character.semantic_rig_identity() != self.key.rig() {
            return Lookup::Unavailable("Provider rig changed".into());
        }
        let mut identity = vec![];
        for (file, bytes) in self.attached.iter().chain(&self.base) {
            identity.push((*file, sha256(bytes)));
            let sources = self
                .attached
                .iter()
                .chain(&self.base)
                .filter(|(id, _)| id != file)
                .map(|(_, bytes)| bytes.as_ref())
                .collect::<Vec<_>>();
            match Program::parse(
                *file,
                bytes,
                name,
                character,
                &sources,
                self.resident.as_deref(),
                ParsePolicy {
                    garment: self.garment != 0,
                    body: self.key.body_policy(),
                    bound_event: true,
                },
            ) {
                Ok(Some(p)) => return Lookup::Present(p),
                Ok(None) => (),
                Err(e) => return Lookup::Unavailable(e),
            }
        }
        Lookup::ReadyMissing(Absent {
            name,
            providers: identity,
        })
    }
    pub fn identity(&self, name: [u8; 4], character: &AnimatedCharacter) -> IdentityLookup {
        if !self.ready {
            return IdentityLookup::Pending;
        }
        if name == *b"init" && !matches!(self.key, ProviderKey::Creature(_)) {
            return IdentityLookup::Unavailable(
                "Special native init routing requires explicit consumer admission".into(),
            );
        }
        if character.semantic_rig_identity() != self.key.rig() {
            return IdentityLookup::Unavailable("Provider rig changed".into());
        }
        let mut providers = vec![];
        for (file, bytes) in self.attached.iter().chain(&self.base) {
            let scoped = match Scoped::new(bytes) {
                Ok(s) => s,
                Err(e) => return IdentityLookup::Unavailable(e),
            };
            let records = scoped
                .records
                .iter()
                .filter(|r| r.declared & 0x7f == 7 && r.tag == name)
                .collect::<Vec<_>>();
            providers.push((*file, sha256(bytes)));
            match records.as_slice() {
                [] => (),
                [record] => {
                    return match u32::try_from(record.offset) {
                        Ok(record) => IdentityLookup::Present(Resource {
                            file: *file,
                            source: sha256(bytes),
                            record,
                            name,
                        }),
                        Err(_) => {
                            IdentityLookup::Unavailable("Provider record offset overflow".into())
                        }
                    }
                }
                _ => return IdentityLookup::Unavailable("Ambiguous named actor identity".into()),
            }
        }
        IdentityLookup::ReadyMissing(Absent { name, providers })
    }
    pub fn key(&self) -> &ProviderKey {
        &self.key
    }
    /// The single-part clip of an ordinary motion family (`btl` -> `btl0`)
    /// from this actor's own attached and model resources, newest first, for
    /// an event 79 selector. None when the actor's resources lack it.
    pub fn ordinary_family_clip(
        &self,
        family: [u8; 3],
        character: &AnimatedCharacter,
    ) -> Result<Option<formats::motion::Motion>, String> {
        if character.semantic_rig_identity() != self.key.rig() {
            return Err("Provider rig changed".into());
        }
        let tag = [family[0], family[1], family[2], b'0'];
        for (_, bytes) in self.attached.iter().chain(&self.base) {
            let scoped = Scoped::new(bytes)?;
            if let Some(index) = scoped.find(0x2b, tag, &[]) {
                let clip = formats::motion::parse_record(bytes, &scoped.records[index])
                    .map_err(|e| e.to_string())?;
                ordinary::validate_clip(&clip, character.bone_count())?;
                return Ok(Some(clip));
            }
        }
        Ok(None)
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum InstallAction {
    Body(usize),
    Ordinary {
        blend_in: f32,
    },
    /// Start `program.action` for this source/target at `tick`.
    Action,
}
#[derive(Clone, Debug)]
pub struct Install {
    pub source: Endpoint,
    pub target: Endpoint,
    pub program: Arc<Program>,
    pub action: InstallAction,
    pub tick: f32,
}
#[derive(Clone, Debug)]
struct Task {
    program: Arc<Program>,
    source: Endpoint,
    target: Endpoint,
    ip: usize,
    left: f32,
    last_tick: f32,
    ended: bool,
    pending_delete: bool,
    suspended: bool,
    controls: Vec<control::Hold>,
}
#[derive(Clone, Debug, Default)]
pub struct Runtime {
    tasks: Vec<Task>,
    remembered: BTreeMap<Endpoint, ([u8; 4], Endpoint)>,
    tick: f32,
    output: Vec<Install>,
    control_endpoints: BTreeMap<u32, Endpoint>,
}
impl Runtime {
    pub fn tick(&self) -> f32 {
        self.tick
    }
    pub fn active(&self, resource: &Resource, source: Endpoint, target: Endpoint) -> bool {
        self.tasks
            .iter()
            .any(|t| t.program.resource == *resource && t.source == source && t.target == target)
    }
    pub fn stop(&mut self, resource: &Resource, source: Endpoint, target: Endpoint) {
        self.tasks.retain(|t| {
            !(t.program.resource == *resource && t.source == source && t.target == target)
        });
    }
    pub fn remembered(&self, source: Endpoint) -> Option<([u8; 4], Endpoint)> {
        self.remembered.get(&source).copied()
    }
    pub fn start(
        &mut self,
        program: Arc<Program>,
        source: Endpoint,
        target: Endpoint,
    ) -> Result<(), String> {
        self.start_at(program, source, target, self.tick)
    }
    /// Construct at this manager pass's actual clock. Starts are processed
    /// before old tasks advance so a stop at a due tick still wins, but the
    /// new task must not inherit elapsed time from before its construction.
    pub fn start_at(
        &mut self,
        program: Arc<Program>,
        source: Endpoint,
        target: Endpoint,
        tick: f32,
    ) -> Result<(), String> {
        if !tick.is_finite() || !(0. ..=4.).contains(&(tick - self.tick)) {
            return Err("Named constructor clock outside current manager pass".into());
        }
        let mut staged = self.clone();
        staged.start_inner(program, source, target, tick)?;
        *self = staged;
        Ok(())
    }
    fn start_inner(
        &mut self,
        program: Arc<Program>,
        source: Endpoint,
        target: Endpoint,
        tick: f32,
    ) -> Result<(), String> {
        if source.generation == 0 || target.generation == 0 || self.tasks.len() >= MAX_TASKS {
            return Err("Actor named task capacity/lifetime invalid".into());
        }
        let mut task = Task {
            program,
            source,
            target,
            ip: 0,
            left: 0.,
            last_tick: tick,
            ended: false,
            pending_delete: false,
            suspended: false,
            controls: vec![],
        };
        Self::service(
            &mut task,
            0.,
            tick,
            &mut self.output,
            &self.control_endpoints,
        )?;
        self.tasks.push(task);
        Ok(())
    }
    /// Caller resolves old and new names through this actual ready provider
    /// registry. Stop precedes remembered-name replacement even on a miss;
    /// output already installed on a body is deliberately not retracted.
    pub fn replace(
        &mut self,
        old: Option<&Resource>,
        lookup: Lookup,
        name: [u8; 4],
        source: Endpoint,
        target: Endpoint,
    ) -> Result<bool, String> {
        self.replace_at(old, lookup, name, source, target, self.tick)
    }
    pub fn replace_at(
        &mut self,
        old: Option<&Resource>,
        lookup: Lookup,
        name: [u8; 4],
        source: Endpoint,
        target: Endpoint,
        tick: f32,
    ) -> Result<bool, String> {
        if !tick.is_finite() || !(0. ..=4.).contains(&(tick - self.tick)) {
            return Err("Named replacement clock outside current manager pass".into());
        }
        match lookup {
            Lookup::Pending => return Ok(false),
            Lookup::Unavailable(e) => return Err(e),
            _ => (),
        }
        let mut next = self.clone();
        if let (Some(resource), Some((_, old_target))) = (old, next.remembered(source)) {
            next.stop(resource, source, old_target);
        }
        next.remembered.insert(source, (name, target));
        match lookup {
            Lookup::Present(program) => next.start_at(program, source, target, tick)?,
            Lookup::ReadyMissing(proof) if proof.name == name && !proof.providers.is_empty() => (),
            _ => return Err("Invalid actor lookup replacement proof".into()),
        }
        *self = next;
        Ok(true)
    }
    fn service(
        task: &mut Task,
        delta: f32,
        tick: f32,
        out: &mut Vec<Install>,
        control_endpoints: &BTreeMap<u32, Endpoint>,
    ) -> Result<(), String> {
        task.left -= delta;
        if task.left > 0. {
            return Ok(());
        }
        if task.ended {
            task.pending_delete = true;
            return Ok(());
        }
        let mut services = 0;
        while task.left <= 0. {
            let c = task
                .program
                .commands
                .get(task.ip)
                .ok_or("Named program missing final END")?;
            task.ip += 1;
            task.left += c.delay;
            match c.op {
                Instruction::Marker => (),
                Instruction::Body(step) => {
                    if out.len() >= MAX_OPS {
                        return Err("Named body output capacity exceeded".into());
                    }
                    out.push(Install {
                        source: task.source,
                        target: task.target,
                        program: task.program.clone(),
                        action: InstallAction::Body(step),
                        tick,
                    });
                }
                Instruction::Ordinary { blend_in } => {
                    if task.source.entity == 0 {
                        continue;
                    }
                    if out.len() >= MAX_OPS {
                        return Err("Named body output capacity exceeded".into());
                    }
                    out.push(Install {
                        source: task.source,
                        target: task.target,
                        program: task.program.clone(),
                        action: InstallAction::Ordinary { blend_in },
                        tick,
                    });
                }
                Instruction::ControlHold { target, duration } => {
                    // Missing actual actor/allocation refusal is an ordinary
                    // no-op for this child; it does not retire the scheduler.
                    let endpoint = if target { task.target } else { task.source };
                    if let Some(&actor) = control_endpoints.get(&endpoint.entity) {
                        if task.controls.len() < MAX_OPS {
                            task.controls.push(control::Hold::new(actor, duration, 1.)?);
                        }
                    }
                }
                Instruction::Action => {
                    if out.len() >= MAX_OPS {
                        return Err("Named action output capacity exceeded".into());
                    }
                    out.push(Install {
                        source: task.source,
                        target: task.target,
                        program: task.program.clone(),
                        action: InstallAction::Action,
                        tick,
                    });
                }
                Instruction::End => {
                    task.ended = true;
                    return Ok(());
                }
            }
            services += 1;
            if services > MAX_OPS {
                return Err("Named program service bound exceeded".into());
            }
        }
        Ok(())
    }
    pub fn advance(&mut self, delta: f32) -> Result<(), String> {
        if !delta.is_finite() || !(0. ..=4.).contains(&delta) {
            return Err("Invalid named actor service delta".into());
        }
        if delta == 0. {
            return Ok(());
        }
        let mut next = self.clone();
        next.tick += delta;
        next.tasks.retain(|t| !t.pending_delete || t.suspended);
        for task in &mut next.tasks {
            if task.suspended {
                // No catch-up interval is accrued by a suspended owner/child.
                task.last_tick = next.tick;
                continue;
            }
            if next.tick > task.last_tick {
                let elapsed = next.tick - task.last_tick;
                Self::service(
                    task,
                    elapsed,
                    next.tick,
                    &mut next.output,
                    &next.control_endpoints,
                )?;
                task.last_tick = next.tick;
            }
            // The synchronous constructor already serviced a fresh parent.
            // Registered07/08 children are inserted after that parent and may
            // still receive this enclosing manager pass's one actual delta.
            // They never inherit the parent's accumulated pre-birth interval.
            for hold in &mut task.controls {
                hold.advance(delta);
            }
            task.controls.retain(|hold| hold.alive());
        }
        *self = next;
        Ok(())
    }
    pub fn take_installs(&mut self) -> Vec<Install> {
        std::mem::take(&mut self.output)
    }
    pub fn retire(&mut self, source: Endpoint) {
        self.tasks
            .retain(|t| t.source != source && t.target != source);
        self.remembered.remove(&source);
        self.output
            .retain(|i| i.source != source && i.target != source);
    }
}
