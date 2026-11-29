//! One loaded-area registry. Named children are independent; light timers
//! belong to their invoking task. External event/manager frame phase remains
//! an explicit host scheduling boundary; service-order mechanics are retained.
use super::*;
use crate::original_emote_particle::ActionOp;
use std::{
    collections::BTreeMap,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    },
};
static NEXT_OWNER: AtomicU64 = AtomicU64::new(1);
fn next_owner() -> Result<u64, String> {
    // Explicit CAS keeps the checked-counter behavior on the declared1.87
    // MSRV without a deprecated fetch_update or the newer try_update rename.
    let mut current = NEXT_OWNER.load(Ordering::Relaxed);
    loop {
        let next = current
            .checked_add(1)
            .ok_or("Scene owner identity exhausted")?;
        match NEXT_OWNER.compare_exchange_weak(current, next, Ordering::Relaxed, Ordering::Relaxed)
        {
            Ok(_) => return Ok(current),
            Err(actual) => current = actual,
        }
    }
}
const MAX_TASKS: usize = 2048;
const MAX_SERVICES: usize = 65536;
const MAX_OUTPUT: usize = 16384;
const MAX_DEPTH: usize = 32;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Scope {
    /// Exact `world_core::area::Binding.scene` terrain/coordinate key, never
    /// native ordinal194/241 or provider slot294/30905.
    pub scene: u64,
    /// Current checked `world_core::area::Definition::identity()`.
    pub population: u64,
    /// Current host presentation lifetime; replaced by fresh Host/Continue.
    pub epoch: u64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Endpoint {
    pub entity: u32,
    pub generation: u64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Token(pub u64);
#[derive(Clone, Debug, PartialEq)]
pub enum AudioEvent {
    Play {
        owner: Token,
        serial: u64,
        wave: u32,
        source: Endpoint,
        target: Endpoint,
        placement: SoundPlacement,
    },
}
#[derive(Clone, Debug, PartialEq)]
pub struct ParticleEvent {
    pub owner: Token,
    pub source: Endpoint,
    pub target: Endpoint,
    pub op: ActionOp,
}
#[derive(Clone, Debug, PartialEq)]
pub struct LightState {
    pub resource: u16,
    pub position: [f32; 3],
    pub other_multiplier: f32,
    pub strength_multiplier: f32,
    pub color: u32,
    /// Per-update V is distinct from packed alpha and persistent opacity.
    pub visibility: f32,
    cached_view: [f32; 3],
    registered: bool,
    pub destroyed: bool,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LightSubmission {
    pub resource: u16,
    pub position: [f32; 3],
    pub other: f32,
    pub strength: f32,
    pub rgb: [f32; 3],
    pub first_registration: bool,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Output {
    pub particles: Vec<ParticleEvent>,
    pub audio: Vec<AudioEvent>,
    pub diagnostics: Vec<String>,
}
#[derive(Clone, Debug)]
struct Scheduler {
    program: u16,
    init: bool,
    pc: Option<usize>,
    remaining: f32,
    pending_delete: bool,
    repeat: bool,
    owner: Token,
    source: Endpoint,
    target: Endpoint,
}
#[derive(Clone, Debug)]
struct Timer {
    parent: u64,
    light: u16,
    initial: f32,
    target: f32,
    total: f32,
    remaining: f32,
}
#[derive(Clone, Debug)]
enum Task {
    Scheduler(Scheduler),
    Timer(Timer),
}
#[derive(Clone, Debug)]
struct Node {
    previous: Option<u64>,
    next: Option<u64>,
    task: Task,
}
#[derive(Clone)]
pub struct Runtime {
    cache: Arc<Cache>,
    scope: Scope,
    nodes: BTreeMap<u64, Node>,
    head: Option<u64>,
    tail: Option<u64>,
    current: Option<u64>,
    next: Option<u64>,
    counter: u64,
    audio_counter: u64,
    owners: std::collections::BTreeSet<Token>,
    lights: Vec<LightState>,
    output: Output,
    services: usize,
    depth: usize,
}
impl Runtime {
    pub fn new(cache: Arc<Cache>, scope: Scope) -> Result<Self, String> {
        cache.validate()?;
        if scope.scene == 0 || scope.population == 0 || scope.epoch == 0 {
            return Err("Scene effects require current world/epoch identity".into());
        }
        if ![
            world_core::windurst_charge::OUTER_SCENE,
            world_core::windurst_charge::WOODS_SCENE,
        ]
        .contains(&scope.scene)
        {
            return Err("Scene effects have no certified provider for this terrain key".into());
        }
        let lights = cache
            .lights
            .iter()
            .enumerate()
            .filter(|_| scope.scene == world_core::windurst_charge::OUTER_SCENE)
            .map(|(i, l)| LightState {
                resource: i as u16,
                position: l.position,
                other_multiplier: f32::from_bits(l.init58[2]) + 1.,
                strength_multiplier: f32::from_bits(l.init58[3]) + 1.,
                color: l.color,
                visibility: 1.,
                cached_view: [0.; 3],
                registered: false,
                destroyed: false,
            })
            .collect();
        Ok(Self {
            cache,
            scope,
            nodes: BTreeMap::new(),
            head: None,
            tail: None,
            current: None,
            next: None,
            counter: 0,
            audio_counter: 0,
            owners: Default::default(),
            lights,
            output: Default::default(),
            services: 0,
            depth: 0,
        })
    }
    pub fn scope(&self) -> Scope {
        self.scope
    }
    pub fn begin_scene(&mut self) -> Result<Token, String> {
        let id = next_owner()?;
        let token = Token(id);
        self.owners.insert(token);
        Ok(token)
    }
    pub fn cache(&self) -> &Arc<Cache> {
        &self.cache
    }
    pub fn lights(&self) -> &[LightState] {
        &self.lights
    }
    /// One eligible light update, using the previously cached native VIEW
    /// point. Unlike generic weather particles, kind47 never vetoes positive Z.
    /// The caller owns event/manager/render phase and must not service redraws.
    pub fn update_lights(&mut self, view: glam::Mat4) -> Result<(), String> {
        if !view.is_finite()
            || view.x_axis.w != 0.
            || view.y_axis.w != 0.
            || view.z_axis.w != 0.
            || view.w_axis.w != 1.
            || !view.determinant().is_finite()
            || view.determinant().abs() < 1e-12
        {
            return Err("Retained light requires finite affine native VIEW".into());
        }
        let mut staged = self.lights.clone();
        for state in &mut staged {
            if state.destroyed {
                continue;
            }
            let source = &self.cache.lights[usize::from(state.resource)];
            let distance = glam::Vec3::from(state.cached_view).length();
            let mut visibility = 1.;
            for (header, args) in &source.update {
                if *header as u8 != 0x2e {
                    continue;
                }
                let near = f32::from_bits(args[0]);
                let far = f32::from_bits(args[1]);
                let factor = if distance == 0. || !distance.is_finite() || distance > far {
                    0.
                } else if distance < near {
                    1.
                } else {
                    1. - (distance - near) / (far - near)
                };
                visibility *= factor;
            }
            let point = view.transform_point3(glam::Vec3::from(state.position));
            if !point.is_finite() {
                return Err("Retained light VIEW overflow".into());
            }
            state.cached_view = point.to_array();
            state.visibility = visibility;
        }
        self.lights = staged;
        Ok(())
    }
    /// Read the actual callback inputs without claiming renderer acceptance.
    /// A retained object registers with zero once; caller must acknowledge only
    /// after its renderer has accepted that same area-owned light identity.
    pub fn light_submission(&self, index: usize) -> Option<LightSubmission> {
        let state = self.lights.get(index).filter(|l| !l.destroyed)?;
        let source = &self.cache.lights[index];
        let strength = if state.registered {
            (f32::from_bits(source.init58[1]).max(0.)
                * state.strength_multiplier
                * state.visibility)
                .max(0.)
        } else {
            0.
        };
        Some(LightSubmission {
            resource: state.resource,
            position: state.position,
            other: f32::from_bits(source.init58[0]) * state.other_multiplier,
            strength,
            rgb: if strength > 0. {
                [16, 8, 0].map(|shift| ((state.color >> shift) & 255) as f32 / 128.)
            } else {
                [0.; 3]
            },
            first_registration: !state.registered,
        })
    }
    pub fn acknowledge_light(&mut self, index: usize) -> Result<(), String> {
        let state = self
            .lights
            .get_mut(index)
            .filter(|l| !l.destroyed)
            .ok_or("Retained light absent")?;
        state.registered = true;
        Ok(())
    }
    pub fn live_tasks(&self) -> usize {
        self.nodes.len()
    }
    pub fn active(&self, program: u16, source: Endpoint, target: Endpoint) -> bool {
        self.nodes.values().any(|n|matches!(&n.task,Task::Scheduler(s) if s.program==program&&s.source==source&&s.target==target))
    }
    /// Event 50/51 and 53/54 identify the resolved named resource AND its
    /// actual endpoint pair. Missing cache coverage is unavailable, never a
    /// fabricated ready-missing certificate for an uninspected provider.
    pub fn named_active(
        &self,
        lookup: Lookup,
        source: Endpoint,
        target: Endpoint,
        name: [u8; 4],
    ) -> Result<bool, String> {
        let program = self.named_program(lookup, source, target, name)?;
        Ok(self.active(program, source, target))
    }
    fn named_program(
        &self,
        lookup: Lookup,
        source: Endpoint,
        target: Endpoint,
        name: [u8; 4],
    ) -> Result<u16, String> {
        if source.generation != self.scope.epoch || target.generation != self.scope.epoch {
            return Err("Stale scene named-task endpoint".into());
        }
        if !self.cache.bindings.iter().any(|b| b.actor == source.entity)
            || !self.cache.bindings.iter().any(|b| b.actor == target.entity)
        {
            return Err("Scene named-task endpoint lacks provider binding".into());
        }
        if self.scope.scene != world_core::windurst_charge::OUTER_SCENE
            || !matches!(lookup, Lookup::Actor | Lookup::Area)
        {
            return Err("Scene named-task lookup belongs to another provider world".into());
        }
        self.cache
            .resolve(lookup, source.entity, name)
            .ok_or_else(|| {
                "Scene named-task root omitted/unsupported; absence not certified".into()
            })
    }
    pub fn stop_named(
        &mut self,
        lookup: Lookup,
        source: Endpoint,
        target: Endpoint,
        name: [u8; 4],
    ) -> Result<(), String> {
        let program = self.named_program(lookup, source, target, name)?;
        let doomed=self.nodes.iter().filter_map(|(id,n)|matches!(&n.task,Task::Scheduler(t) if t.program==program&&t.source==source&&t.target==target).then_some(*id)).collect::<Vec<_>>();
        for id in doomed {
            self.destroy(id);
        }
        Ok(())
    }
    pub fn take_output(&mut self) -> Output {
        std::mem::take(&mut self.output)
    }
    fn note(&mut self, text: String) {
        if self.output.diagnostics.len() < 2048 {
            self.output.diagnostics.push(text);
        }
    }
    fn insert(&mut self, task: Task, before: Option<u64>) -> Result<u64, String> {
        if self.nodes.len() >= MAX_TASKS {
            return Err("Scene task capacity exhausted".into());
        }
        self.counter = self
            .counter
            .checked_add(1)
            .ok_or("Scene task identity exhausted")?;
        let id = self.counter;
        let previous = before
            .and_then(|p| self.nodes.get(&p).and_then(|n| n.previous))
            .or_else(|| before.is_none().then_some(self.tail).flatten());
        self.nodes.insert(
            id,
            Node {
                previous,
                next: before,
                task,
            },
        );
        if let Some(p) = previous {
            self.nodes.get_mut(&p).unwrap().next = Some(id);
        } else {
            self.head = Some(id);
        }
        if let Some(n) = before {
            self.nodes.get_mut(&n).unwrap().previous = Some(id);
        } else {
            self.tail = Some(id);
        }
        Ok(id)
    }
    fn destroy(&mut self, id: u64) {
        let children = self
            .nodes
            .iter()
            .filter_map(|(i, n)| matches!(&n.task,Task::Timer(t) if t.parent==id).then_some(*i))
            .collect::<Vec<_>>();
        for child in children {
            self.destroy(child);
        }
        let Some(node) = self.nodes.remove(&id) else {
            return;
        };
        if let Task::Timer(t) = &node.task {
            if let Some(light) = self.lights.get_mut(usize::from(t.light)) {
                light.strength_multiplier = t.target;
            }
        }
        if self.next == Some(id) {
            self.next = node.next;
        }
        if let Some(p) = node.previous {
            if let Some(p) = self.nodes.get_mut(&p) {
                p.next = node.next;
            }
        } else {
            self.head = node.next;
        }
        if let Some(n) = node.next {
            if let Some(n) = self.nodes.get_mut(&n) {
                n.previous = node.previous;
            }
        } else {
            self.tail = node.previous;
        }
    }
    fn start(
        &mut self,
        program: u16,
        source: Endpoint,
        target: Endpoint,
        owner: Token,
        repeat: bool,
        delta: f32,
    ) -> Result<u64, String> {
        if usize::from(program) >= self.cache.programs.len() {
            return Err("Scene program absent".into());
        }
        let id = self.insert(
            Task::Scheduler(Scheduler {
                program,
                init: true,
                pc: Some(0),
                remaining: 0.,
                pending_delete: false,
                repeat,
                owner,
                source,
                target,
            }),
            self.current.or(self.head),
        )?;
        let current = self.current;
        self.current = Some(id);
        if self.depth >= MAX_DEPTH {
            return Err("Scene named-call depth bound exceeded".into());
        }
        self.depth += 1;
        let result = self.service(id, delta);
        self.depth -= 1;
        self.current = current;
        result?;
        Ok(id)
    }
    pub fn dispatch(
        &mut self,
        owner: Token,
        lookup: Lookup,
        source: Endpoint,
        target: Endpoint,
        name: [u8; 4],
    ) -> Result<(), String> {
        let mut staged = self.clone();
        staged.dispatch_inner(owner, lookup, source, target, name)?;
        *self = staged;
        Ok(())
    }
    fn dispatch_inner(
        &mut self,
        owner: Token,
        lookup: Lookup,
        source: Endpoint,
        target: Endpoint,
        name: [u8; 4],
    ) -> Result<(), String> {
        if !self.owners.contains(&owner) || source.generation == 0 || target.generation == 0 {
            return Err("Scene dispatch has stale/unbound endpoint lifetime".into());
        }
        if matches!(lookup, Lookup::Actor | Lookup::Area)
            && self.scope.scene != world_core::windurst_charge::OUTER_SCENE
            || matches!(lookup, Lookup::Indexed(QSTC_SLOT))
                && self.scope.scene != world_core::windurst_charge::WOODS_SCENE
        {
            return Err("Scene effect provider belongs to another active world".into());
        }
        let Some(program) = self.cache.resolve(lookup, source.entity, name) else {
            self.note(format!(
                "unresolved ready scene resource {lookup:?} actor{:08x} {}",
                source.entity,
                String::from_utf8_lossy(&name)
            ));
            return Ok(());
        };
        self.services = 0;
        self.start(program, source, target, owner, false, 1.)?;
        Ok(())
    }
    /// One eligible manager pass. The mutable next cursor intentionally is
    /// not replaced by a snapshot/sorted census of tasks born at frame start.
    pub fn step(&mut self, delta: f32) -> Result<(), String> {
        let mut staged = self.clone();
        staged.step_inner(delta)?;
        *self = staged;
        Ok(())
    }
    fn step_inner(&mut self, delta: f32) -> Result<(), String> {
        if !delta.is_finite() || !(0. ..=4.).contains(&delta) {
            return Err("Invalid scene service delta".into());
        }
        self.services = 0;
        self.next = self.head;
        while let Some(id) = self.next {
            self.current = Some(id);
            self.next = self.nodes.get(&id).and_then(|n| n.next);
            self.service(id, delta)?;
        }
        self.current = None;
        Ok(())
    }
    fn service(&mut self, id: u64, delta: f32) -> Result<(), String> {
        if self.output.particles.len() + self.output.audio.len() >= MAX_OUTPUT {
            return Err("Scene output queue bound exceeded; drain before service".into());
        }
        self.services += 1;
        if self.services > MAX_SERVICES {
            return Err("Scene manager service bound exceeded".into());
        }
        let Some(task) = self.nodes.get(&id).map(|n| n.task.clone()) else {
            return Ok(());
        };
        match task {
            Task::Timer(mut t) => {
                t.remaining -= delta;
                if t.remaining < 0. {
                    self.destroy(id);
                } else {
                    if let Some(l) = self.lights.get_mut(usize::from(t.light)) {
                        l.strength_multiplier = if t.remaining == 0. || t.total <= 0. {
                            t.target
                        } else {
                            t.initial + (t.target - t.initial) * (1. - t.remaining / t.total)
                        };
                    }
                    if let Some(n) = self.nodes.get_mut(&id) {
                        n.task = Task::Timer(t);
                    }
                }
            }
            Task::Scheduler(mut s) => {
                if s.pending_delete {
                    self.destroy(id);
                    return Ok(());
                }
                s.remaining -= delta;
                if s.remaining > 0. {
                    self.nodes.get_mut(&id).unwrap().task = Task::Scheduler(s);
                    return Ok(());
                }
                if s.pc.is_none() {
                    if s.repeat {
                        s.init = true;
                        s.pc = Some(0);
                        s.remaining = 0.;
                    } else {
                        s.pending_delete = true;
                    }
                    self.nodes.get_mut(&id).unwrap().task = Task::Scheduler(s);
                    return Ok(());
                }
                for _ in 0..MAX_COMMANDS {
                    if self.output.particles.len() + self.output.audio.len() >= MAX_OUTPUT {
                        return Err("Scene output queue bound exceeded".into());
                    }
                    let p = &self.cache.programs[usize::from(s.program)];
                    let code = if s.init { &p.init } else { &p.main };
                    let Some(c) = s.pc.and_then(|pc| code.get(pc)).cloned() else {
                        if s.init {
                            s.init = false;
                            s.pc = Some(0);
                            continue;
                        } else {
                            s.pc = None;
                            break;
                        }
                    };
                    s.pc = s.pc.map(|pc| pc + 1);
                    s.remaining += f32::from(c.delay);
                    // Publish the next IP before synchronous child creation;
                    // a nested timer insertion may later revisit this caller.
                    if let Some(n) = self.nodes.get_mut(&id) {
                        n.task = Task::Scheduler(s.clone());
                    } else {
                        return Ok(());
                    }
                    match c.op {
                        Op::Nop => {}
                        Op::End => {
                            if s.init {
                                s.init = false;
                                s.pc = Some(0);
                            } else {
                                s.pc = None;
                                break;
                            }
                        }
                        Op::Child { program, repeat } => {
                            self.start(program, s.source, s.target, s.owner, repeat, delta)?;
                        }
                        Op::Emit(g) | Op::Cleanup { generator: g, .. } => {
                            let generator = &self.cache.generators[usize::from(g)];
                            if let Some(index) = generator.particle {
                                let op = match c.op {
                                    Op::Emit(_) => ActionOp::Launch {
                                        generator: index,
                                        duration: c.duration as u16,
                                    },
                                    Op::Cleanup { hard: true, .. } => ActionOp::HardStop(index),
                                    _ => ActionOp::SoftStop(index),
                                };
                                self.output.particles.push(ParticleEvent {
                                    owner: s.owner,
                                    source: s.source,
                                    target: s.target,
                                    op,
                                });
                            } else {
                                self.note(format!(
                                    "scene generator {} unavailable: {:?}",
                                    String::from_utf8_lossy(&generator.resource.name),
                                    generator.unavailable
                                ));
                            }
                        }
                        Op::Stop(program) => {
                            let doomed = self
                                .nodes
                                .iter()
                                .filter_map(|(i, n)| {
                                    matches!(&n.task,Task::Scheduler(t) if t.program==program)
                                        .then_some(*i)
                                })
                                .collect::<Vec<_>>();
                            for id in doomed {
                                self.destroy(id);
                            }
                            if !self.nodes.contains_key(&id) {
                                return Ok(());
                            }
                        }
                        Op::Sound { wave, placement } => {
                            self.audio_counter = self
                                .audio_counter
                                .checked_add(1)
                                .ok_or("Scene sound identity exhausted")?;
                            self.output.audio.push(AudioEvent::Play {
                                owner: s.owner,
                                serial: self.audio_counter,
                                wave,
                                source: s.source,
                                target: s.target,
                                placement,
                            });
                        }
                        Op::Light { light, target_bits } => {
                            let initial = self.lights[usize::from(light)].strength_multiplier;
                            let timer = Task::Timer(Timer {
                                parent: id,
                                light,
                                initial,
                                target: f32::from_bits(target_bits),
                                total: f32::from(c.duration),
                                remaining: f32::from(c.duration),
                            });
                            let after = self.nodes.get(&id).and_then(|n| n.next);
                            let timer = self.insert(timer, after)?;
                            self.next = Some(timer);
                        }
                        Op::Unsupported { opcode, .. } => {
                            self.note(format!("unsupported scene scheduler{opcode:02x}; task retired, no fabricated branch"));
                            self.destroy(id);
                            return Ok(());
                        }
                    }
                    if s.remaining > 0. {
                        break;
                    }
                }
                if let Some(n) = self.nodes.get_mut(&id) {
                    n.task = Task::Scheduler(s);
                }
            }
        }
        Ok(())
    }
    /// Normal completion does not destroy independent named work/particles or
    /// finite sounds. A later authored5F/1E or area teardown owns those.
    pub fn normal_scene_end(&mut self, owner: Token) {
        self.owners.remove(&owner);
    }
    /// Explicit engine scene-cancellation policy; distinct from native normal
    /// scheduler destruction, which keeps independent named children alive.
    pub fn cancel_scene(&mut self, owner: Token) {
        self.owners.remove(&owner);
        // These outputs have not been handed to the presenter yet. Never
        // launch them after cancellation. Already-drained finite voices are a
        // separate presenter-owned lifetime, not retroactively erased here.
        self.output.particles.retain(|event| event.owner != owner);
        self.output
            .audio
            .retain(|event| !matches!(event,AudioEvent::Play{owner:origin,..} if *origin==owner));
        let doomed = self
            .nodes
            .iter()
            .filter_map(|(i, n)| {
                matches!(&n.task,Task::Scheduler(s) if s.owner==owner).then_some(*i)
            })
            .collect::<Vec<_>>();
        for id in doomed {
            self.destroy(id);
        }
    }
    pub fn retire_endpoint(&mut self, endpoint: Endpoint) {
        self.output
            .particles
            .retain(|event| event.source != endpoint && event.target != endpoint);
        self.output.audio.retain(|event|!matches!(event,AudioEvent::Play{source,target,..} if *source==endpoint||*target==endpoint));
        let doomed = self
            .nodes
            .iter()
            .filter_map(|(i, n)| {
                matches!(&n.task,Task::Scheduler(s) if s.source==endpoint||s.target==endpoint)
                    .then_some(*i)
            })
            .collect::<Vec<_>>();
        for id in doomed {
            self.destroy(id);
        }
    }
    pub fn unload(&mut self) {
        self.output.particles.clear();
        self.output.audio.clear();
        let all = self.nodes.keys().copied().collect::<Vec<_>>();
        for id in all {
            self.destroy(id);
        }
        for l in &mut self.lights {
            l.strength_multiplier = 0.;
            l.destroyed = true;
        }
        self.owners.clear();
    }
}

#[cfg(test)]
#[path = "runtime/named_tests.rs"]
mod named_tests;
