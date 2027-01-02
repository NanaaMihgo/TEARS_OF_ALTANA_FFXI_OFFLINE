//! Instruction execution for [`super::Player`]. Opcode behaviour follows
//! the zone-events spec opcode reference; lengths come from
//! `formats::event::ops`.
use std::f32::consts::TAU;

use formats::event::{effect_family, effect_file_id, ops, text, OWNER_ACTOR, PLAYER_ACTOR};
use glam::Vec3;

use super::{
    Choice, Dialogue, Note, Player, Schedule, Thread, WarpGround, FREE, SLICE_LIMIT, THREADS,
};

enum NamedStart {
    Pending,
    CompletedAfterYield,
    NoActor,
}
enum RequestResult {
    Started,
    AlreadyActive,
    Busy,
    Missing,
}
enum RequestPoll {
    Current,
    Other,
    Absent,
}

/// What an instruction did.
enum Outcome {
    /// Completed: advance by this many bytes and keep running.
    Advance(usize),
    /// Completed: jump.
    Goto(usize),
    /// Completed: advance, then end the slice.
    AdvanceYield(usize),
    /// Not complete: run it again next frame.
    Wait,
    /// End this thread.
    EndThread,
    /// End the event.
    EndEvent,
}

use Outcome::*;

fn angle(units: i32) -> f32 {
    units as f32 * TAU / 4096.
}

fn units(radians: f32) -> i32 {
    (radians.rem_euclid(TAU) * 4096. / TAU).round() as i32 & 0xFFF
}

/// Client heading toward `to` from `from` (both client frame).
fn heading_toward(from: Vec3, to: Vec3) -> f32 {
    (-(to.z - from.z)).atan2(to.x - from.x)
}

impl Player {
    fn code(&self, r: usize) -> &[u8] {
        let block = self.actors[r].block.expect("runner has a block");
        &self.data.script.blocks[block].code
    }

    fn u8_at(&self, r: usize, at: usize) -> u8 {
        self.code(r).get(at).copied().unwrap_or(0)
    }

    fn u16_at(&self, r: usize, at: usize) -> u16 {
        let c = self.code(r);
        match c.get(at..at + 2) {
            Some(b) => u16::from_le_bytes([b[0], b[1]]),
            None => 0,
        }
    }

    fn u32_at(&self, r: usize, at: usize) -> u32 {
        let c = self.code(r);
        match c.get(at..at + 4) {
            Some(b) => u32::from_le_bytes([b[0], b[1], b[2], b[3]]),
            None => 0,
        }
    }

    fn name_at(&self, r: usize, at: usize) -> [u8; 4] {
        self.u32_at(r, at).to_le_bytes()
    }

    /// Read a work operand. Constants come from the running code's block;
    /// local work and owner properties from the acting owner.
    fn read(&self, r: usize, owner: usize, v: u16) -> i32 {
        if v & 0x8000 != 0 {
            let block = self.actors[r].block.expect("runner has a block");
            return self.data.script.blocks[block].constant(v).unwrap_or(0);
        }
        let v = v as usize;
        match v {
            0x50..=0x57 => self.pose_slot(owner, v - 0x50),
            0..=0x57 => self.actors[owner].local[v],
            0x1000..=0x105F => self.zone_work[v - 0x1000],
            0x1100..=0x113F => self.memorize[v - 0x1100],
            0x1700..=0x171F => self.work_1700[v - 0x1700],
            0x7F00..=0x7F7F => self.property(owner, v - 0x7F00),
            0x7F80..=0x7FFF => self.property(0, v - 0x7F80),
            _ => 0,
        }
    }

    fn write(&mut self, owner: usize, v: u16, value: i32) {
        if v & 0x8000 != 0 {
            return;
        }
        let v = v as usize;
        match v {
            0x50..=0x57 => self.set_pose_slot(owner, v - 0x50, value),
            0..=0x57 => self.actors[owner].local[v] = value,
            0x1000..=0x105F => self.zone_work[v - 0x1000] = value,
            0x1100..=0x113F => self.memorize[v - 0x1100] = value,
            0x1700..=0x171F => self.work_1700[v - 0x1700] = value,
            0x7F00..=0x7F7F => self.set_property(owner, v - 0x7F00, value),
            0x7F80..=0x7FFF => self.set_property(0, v - 0x7F80, value),
            _ => {}
        }
    }

    fn pose_slot(&self, a: usize, slot: usize) -> i32 {
        let p = self.actors[a].pose;
        match slot {
            0 => (p.position.x * 1000.) as i32,
            1 => (p.position.y * 1000.) as i32,
            2 => (p.position.z * 1000.) as i32,
            5 => units(p.heading),
            _ => 0,
        }
    }

    fn set_pose_slot(&mut self, a: usize, slot: usize, value: i32) {
        self.actors[a].unplaced = false;
        let p = &mut self.actors[a].pose;
        match slot {
            0 => p.position.x = value as f32 / 1000.,
            1 => p.position.y = value as f32 / 1000.,
            2 => p.position.z = value as f32 / 1000.,
            5 => p.heading = angle(value),
            _ => {}
        }
    }

    /// Actor properties: position X, Z, Y ×1000 and heading (4096ths).
    fn property(&self, a: usize, n: usize) -> i32 {
        let p = self.actors[a].pose;
        match n {
            0 => (p.position.x * 1000.) as i32,
            1 => (p.position.z * 1000.) as i32,
            2 => (p.position.y * 1000.) as i32,
            3 => units(p.heading),
            _ => 0,
        }
    }

    fn set_property(&mut self, a: usize, n: usize, value: i32) {
        self.actors[a].unplaced = false;
        let p = &mut self.actors[a].pose;
        match n {
            0 => p.position.x = value as f32 / 1000.,
            1 => p.position.z = value as f32 / 1000.,
            2 => p.position.y = value as f32 / 1000.,
            3 => p.heading = angle(value),
            _ => {}
        }
    }

    /// Resolve an actor reference.
    fn actor_ref(&mut self, owner: usize, raw: u32) -> Option<usize> {
        let found = match raw {
            PLAYER_ACTOR | 0x7FFF_FFC0 | 0x7FFF_FFF9 => Some(0),
            OWNER_ACTOR => Some(owner),
            v if v < 0x0100_0000 => Some(owner),
            v => self.actors.iter().position(|a| a.id == v),
        };
        if found.is_none() {
            self.note(Note::MissingActor(raw));
        }
        found
    }

    fn rand(&mut self) -> i32 {
        self.rng = self.rng.wrapping_mul(1_103_515_245).wrapping_add(12345);
        ((self.rng >> 16) & 0x7FFF) as i32
    }

    fn string_at(&self, r: usize, at: usize, len: usize) -> String {
        let c = self.code(r);
        let bytes = c.get(at..(at + len).min(c.len())).unwrap_or(&[]);
        let end = bytes.iter().position(|b| *b == 0).unwrap_or(bytes.len());
        String::from_utf8_lossy(&bytes[..end]).into_owned()
    }

    /// Run one thread until it yields.
    pub(super) fn run_slice(
        &mut self,
        r: usize,
        slot: usize,
        warp_ground: Option<&WarpGround<'_>>,
    ) {
        for _ in 0..SLICE_LIMIT {
            if self.finished || self.actors[r].threads[slot].priority == FREE {
                return;
            }
            let ip = self.actors[r].threads[slot].ip;
            let decoded = ops::decode(self.code(r), ip);
            let ins = match decoded {
                Ok(i) => i,
                Err(ops::DecodeError::UnhandledForm { op: 0xB1, sub: 4 }) => {
                    // A rare form without a handler: skip it as length 4.
                    self.note(Note::Undecodable(0xB1, Some(4)));
                    self.actors[r].threads[slot].ip = ip + 4;
                    continue;
                }
                Err(e) => {
                    let (op, sub) = match e {
                        ops::DecodeError::Truncated { op } => (op, None),
                        ops::DecodeError::UnhandledForm { op, sub } => (op, Some(sub)),
                    };
                    self.note(Note::Undecodable(op, sub));
                    self.actors[r].threads[slot] = Thread::free();
                    return;
                }
            };
            self.executed += 1;
            *self.opcodes.entry((ins.op, ins.sub)).or_default() += 1;
            let owner = self.actors[r].threads[slot].act_as.unwrap_or(r);
            let outcome = self.execute(r, slot, ip, ins);
            // The owned 1F/31 handlers ground the current presentation pose
            // before another instruction can observe it, including setup and
            // timeout. 5A deliberately has no such tail.
            if matches!(ins.op, 0x1F | 0x31) && matches!(ins.sub, Some(0 | 1)) {
                let area = self.area;
                let actor = &mut self.actors[owner];
                actor.snap = false;
                actor.warp_snap = false;
                if !actor.floating {
                    if let Some(ground) = warp_ground {
                        if let Some(y) = ground(
                            super::to_world(actor.pose.position),
                            actor.id == PLAYER_ACTOR,
                            area,
                        ) {
                            actor.pose.position.y = -y;
                        }
                    }
                }
            }
            // Native 36/37 ground before publishing the pose. Resolve here,
            // before a later instruction in the same slice reads that pose.
            if matches!(ins.op, 0x36 | 0x37) {
                if let Some(ground) = warp_ground {
                    let actor = &mut self.actors[owner];
                    if std::mem::take(&mut actor.warp_snap) {
                        actor.snap = false;
                        if !actor.warp_floating {
                            if let Some(y) = ground(
                                super::to_world(actor.pose.position),
                                actor.id == PLAYER_ACTOR,
                                actor.warp_area,
                            ) {
                                actor.pose.position.y = -y;
                            }
                        }
                    }
                }
            }
            let t = &mut self.actors[r].threads[slot];
            match outcome {
                Advance(n) => t.ip = ip + n,
                Goto(target) => t.ip = target,
                AdvanceYield(n) => {
                    t.ip = ip + n;
                    return;
                }
                Wait => return,
                EndThread => {
                    *t = Thread::free();
                    return;
                }
                EndEvent => {
                    self.finish();
                    return;
                }
            }
        }
        log::warn!(
            "event {}/{}: thread {slot} of actor {:#010x} ran {SLICE_LIMIT} instructions without waiting",
            self.data.zone,
            self.event,
            self.actors[r].id
        );
    }

    /// Record one actor-flag write (bounded).
    fn actor_flag(&mut self, a: usize, op: u8, value: i32) {
        if self.actor_flag_writes.len() < 4096 {
            self.actor_flag_writes.push(super::ActorFlagWrite {
                tick: self.clock,
                actor: self.actors[a].id,
                op,
                value,
            });
        }
    }

    /// Record one host-state op (bounded; SPEC-event-host-state).
    fn host(&mut self, op: u8, what: super::HostOp) {
        if self.host_writes.len() < 4096 {
            self.host_writes.push(super::HostWrite {
                tick: self.clock,
                op,
                what,
            });
        }
    }

    /// Ops 0x5D and 0x5C A0/A1: a BGM volume change (target, fade ticks).
    fn set_bgm_volume(&mut self, op: u8, volume: i32, fade: i32) {
        // The client masks the target to 7 bits.
        let volume = (volume & 0x7F) as u8;
        let fade = fade.max(0) as u32;
        let serial = self.bgm_volume.map_or(1, |v| v.serial.wrapping_add(1));
        self.bgm_volume = Some(super::BgmVolume {
            serial,
            tick: self.clock as u32,
            volume,
            fade,
        });
        self.host(op, super::HostOp::BgmVolume { volume, fade });
    }

    fn ignore(&mut self, op: u8, sub: Option<u8>, len: usize) -> Outcome {
        self.note(Note::Ignored(op, sub));
        Advance(len)
    }

    /// A timer wait: arms on first run, counts down by elapsed ticks.
    fn timed(&mut self, r: usize, slot: usize, ticks: i32, len: usize) -> Outcome {
        let elapsed = self.elapsed;
        let t = &mut self.actors[r].threads[slot];
        match t.timer {
            None => {
                t.timer = Some(ticks as f32);
                Wait
            }
            Some(left) => {
                let left = left - elapsed;
                if left < 0. {
                    t.timer = None;
                    Advance(len)
                } else {
                    t.timer = Some(left);
                    Wait
                }
            }
        }
    }

    fn start_thread(
        &mut self,
        target: usize,
        priority: u8,
        entry: u8,
        requester: usize,
    ) -> RequestResult {
        let Some(block) = self.actors[target].block else {
            return RequestResult::Missing;
        };
        let Some(e) = self.data.script.blocks[block].entries.get(entry as usize) else {
            return RequestResult::Missing;
        };
        let ip = e.offset as usize;
        if self.actors[target].threads[..THREADS]
            .iter()
            .any(|t| t.priority != FREE && t.tag == entry)
        {
            return RequestResult::AlreadyActive;
        }
        let Some(free) = self.actors[target].threads[..THREADS]
            .iter()
            .rposition(|t| t.priority == FREE)
        else {
            return RequestResult::Busy;
        };
        self.actors[target].threads[free] = Thread {
            priority,
            ip,
            tag: entry,
            requester: Some(requester),
            ..Thread::free()
        };
        RequestResult::Started
    }

    fn poll_request(&self, target: usize, tag: u8) -> RequestPoll {
        let actor = &self.actors[target];
        if actor
            .current
            .is_some_and(|slot| actor.threads[slot].tag == tag)
        {
            RequestPoll::Current
        } else if actor.threads[..THREADS].iter().any(|t| t.tag == tag) {
            RequestPoll::Other
        } else {
            RequestPoll::Absent
        }
    }

    fn open_message(&mut self, speaker: Option<usize>, msg: i32) {
        let Some(raw) = self.data.messages.get(msg.max(0) as usize) else {
            self.note(Note::MissingMessage(msg as u32));
            self.dialogue = None;
            return;
        };
        let speaker_name = speaker.map(|s| self.actors[s].name.clone());
        let ctx = text::Context {
            player: self.player_name.clone(),
            speaker: speaker_name.clone().unwrap_or_default(),
            female: self.female,
            numbers: std::array::from_fn(|i| self.zone_work[2 + i]),
            items: (*self.data.items).clone(),
            work_1700: self.work_1700,
        };
        let formatted = match text::tokens(raw) {
            Ok(t) => text::format(&t, &ctx),
            Err(_) => {
                self.note(Note::MissingMessage(msg as u32));
                return;
            }
        };
        self.dialogue_serial += 1;
        self.dialogue = Some(Dialogue {
            serial: self.dialogue_serial,
            speaker: speaker_name.filter(|n| !n.is_empty()),
            speaker_actor: speaker,
            pages: formatted.pages,
            page: 0,
            shown: 0.,
            window: (
                formatted.window.0.map(i32::from),
                formatted.window.1.map(i32::from),
            ),
        });
    }

    fn open_choice(&mut self, msg: i32, default: i32, mask: i32) {
        let Some(raw) = self.data.messages.get(msg.max(0) as usize) else {
            self.note(Note::MissingMessage(msg as u32));
            return;
        };
        let ctx = text::Context {
            player: self.player_name.clone(),
            female: self.female,
            numbers: std::array::from_fn(|i| self.zone_work[2 + i]),
            items: (*self.data.items).clone(),
            work_1700: self.work_1700,
            ..Default::default()
        };
        let f = text::tokens(raw)
            .map(|t| text::format(&t, &ctx))
            .unwrap_or_default();
        let question = f.pages.first().map(|p| p.0.clone()).unwrap_or_default();
        let mut options = Vec::new();
        let mut items = Vec::new();
        let mut numbers = Vec::new();
        for (i, (o, item)) in f.options.into_iter().zip(f.option_items).enumerate() {
            if i >= 31 || mask & (1 << i) == 0 {
                options.push(o);
                items.push(item);
                numbers.push(i);
            }
        }
        self.choice = Some(Choice {
            question,
            selected: (default.max(0) as usize).min(options.len().saturating_sub(1)),
            options,
            items,
            numbers,
            result: None,
        });
    }

    /// Step `a` toward a walk target. Returns true on arrival.
    fn walk_step(&mut self, a: usize, three_d: bool) -> bool {
        self.actors[a].moving = true;
        let Some(target) = self.actors[a].walk else {
            return true;
        };
        let elapsed = self.elapsed;
        let actor = &mut self.actors[a];
        let here = actor.pose.position;
        let mut delta = target - here;
        if !three_d {
            delta.y = 0.;
        }
        let distance = delta.length();
        let step = actor.walk_speed * elapsed / 60.;
        if distance > 1e-4 {
            actor.pose.heading = heading_toward(here, target);
        }
        actor.snap = false;
        actor.warp_snap = false;
        if distance <= step || step <= 0. && distance <= 1e-3 {
            actor.pose.position = target;
            actor.walk = None;
            true
        } else {
            actor.pose.position = here + delta / distance * step;
            if !three_d {
                // Toward the target's height as it goes: the ground tail
                // looks for the floor near the walker, so on a long flight
                // of stairs it finds the tread under the feet rather than
                // a floor at the far end's height.
                actor.pose.position.y = here.y + (target.y - here.y) * (step / distance);
            }
            false
        }
    }

    /// ENGINE policy: the pose where actor `a`'s walk in flight stops, for
    /// an event that ends while a thread still waits on it (ops 1F/5A/31
    /// sub 1). An event's end must not depend on how long its pages stayed
    /// open, so the end pose is the one the walk reaches when left to run,
    /// not the frame the event happened to end on: the opcode's target for
    /// ops 1F/5A, and for op 0x31 where its remaining tick budget takes it.
    /// `grounded` when the walk's own steps ground the pose (ops 1F/31 of an
    /// actor that is not floating; 5A never). `None` when no thread waits
    /// on a walk of `a`.
    pub(super) fn walk_end(&self, a: usize) -> Option<(Vec3, f32, bool)> {
        let actor = &self.actors[a];
        let target = actor.walk?;
        let here = actor.pose.position;
        // The waiting op, and op 0x31's remaining budget.
        let (op, budget) = self.actors.iter().enumerate().find_map(|(r, runner)| {
            runner.block?;
            runner.threads.iter().find_map(|t| {
                if t.priority == FREE || t.act_as.unwrap_or(r) != a {
                    return None;
                }
                let ins = ops::decode(self.code(r), t.ip).ok()?;
                match (ins.op, ins.sub) {
                    (0x1F | 0x5A, Some(1)) => Some((ins.op, None)),
                    (0x31, Some(1)) => Some((ins.op, Some(t.timer.unwrap_or(0.)))),
                    _ => None,
                }
            })
        })?;
        let grounded = op != 0x5A && !actor.floating;
        let delta = target - here;
        let distance = delta.length();
        if distance <= 1e-4 {
            return Some((target, actor.pose.heading, grounded));
        }
        let heading = heading_toward(here, target);
        let (position, heading) = match budget {
            None => (target, heading),
            Some(t) if t < 1. => (here, actor.pose.heading),
            Some(t) => {
                let reach = (actor.walk_speed * t / 60.).min(distance);
                (here + delta / distance * reach, heading)
            }
        };
        Some((position, heading, grounded))
    }

    fn face(&mut self, a: usize, target: usize) {
        let to = self.actors[target].pose.position;
        let from = self.actors[a].pose.position;
        if (to - from).length_squared() > 1e-8 {
            self.actors[a].pose.heading = heading_toward(from, to);
        }
        self.actors[a].look_at = Some(self.actors[target].id);
    }

    /// Engine policy (Gate E2): an actor the engine spawned for the event
    /// would stand where the server placed it, which the client data does
    /// not hold. While shown but not yet placed by a script it stands 1.6
    /// units in front of the player, facing the player (kept there every
    /// frame, so it follows the player's warps); a walk starts from there.
    pub(super) fn place_unplaced(&mut self, a: usize) {
        if !self.actors[a].unplaced || a == 0 {
            return;
        }
        let player = self.actors[0].pose;
        let forward = Vec3::new(player.heading.cos(), 0., -player.heading.sin());
        let right = Vec3::new(forward.z, 0., -forward.x);
        // Several such actors stand side by side (by actor order).
        let rank = (1..a)
            .filter(|&b| self.actors[b].unplaced && !self.actors[b].hidden)
            .count();
        let side = if rank % 2 == 0 { 1. } else { -1. };
        let at = player.position + forward * 1.6 + right * side * 0.9 * rank.div_ceil(2) as f32;
        self.actors[a].pose.position = at;
        self.actors[a].pose.heading = heading_toward(at, player.position);
        self.actors[a].snap = true;
        self.actors[a].warp_snap = false;
    }

    fn warp(&mut self, a: usize, x: i32, z: i32, y: i32, heading: Option<i32>) {
        self.actors[a].unplaced = false;
        let area = self.area;
        let actor = &mut self.actors[a];
        actor.pose.position = Vec3::new(x as f32, y as f32, z as f32) / 1000.;
        if let Some(h) = heading {
            actor.pose.heading = angle(h);
        }
        actor.walk = None;
        actor.snap = true;
        actor.warp_snap = true;
        actor.warp_area = area;
        actor.warp_floating = actor.floating;
    }

    fn play_schedule(&mut self, op: u8, r: usize, owner: usize, ip: usize) -> Outcome {
        let family = effect_family(op).expect("scheduler opcode");
        let index = self.read(r, owner, self.u16_at(r, ip + 1));
        let file = effect_file_id(family, index.max(0) as u32);
        let caster_raw = self.u32_at(r, ip + 3);
        let target_raw = self.u32_at(r, ip + 7);
        let name = self.name_at(r, ip + 11);
        let (Some(caster), Some(target)) = (
            self.actor_ref(owner, caster_raw),
            self.actor_ref(owner, target_raw),
        ) else {
            return Advance(if op == family.play { 17 } else { 15 });
        };
        let schedule = self
            .data
            .effects
            .get(&file)
            .and_then(|f| f.schedule(name))
            .map(|s| s.length() as f32);
        if op == family.play {
            if op == 0x45 {
                if self.named_effects.len() >= 4096 || self.named_effect_serial == u64::MAX {
                    self.note(Note::NamedEffectQueueFull);
                } else {
                    let repeat_operand = self.read(r, owner, self.u16_at(r, ip + 15));
                    self.named_effect_serial += 1;
                    self.named_effects.push(super::NamedEffectRequest {
                        serial: self.named_effect_serial,
                        tick: self.clock,
                        scope: super::NamedEffectScope::Indexed {
                            file,
                            repeat_operand,
                        },
                        source: self.actors[caster].id,
                        target: self.actors[target].id,
                        name,
                    });
                }
            }
            match schedule {
                Some(length) => {
                    self.schedules.retain(|s| {
                        !(s.file == file
                            && s.name == name
                            && s.caster == caster
                            && s.target == target)
                    });
                    self.schedules.push(Schedule {
                        file,
                        name,
                        caster,
                        target,
                        start: self.clock,
                        length,
                    });
                }
                None => self.note(Note::MissingSchedule(file, name)),
            }
            Advance(17)
        } else if op == family.stop {
            self.schedules
                .retain(|s| !(s.file == file && s.name == name && s.caster == caster));
            Advance(15)
        } else {
            let clock = self.clock;
            let running = self.schedules.iter().any(|s| {
                s.file == file && s.name == name && s.caster == caster && clock < s.start + s.length
            });
            if running {
                Wait
            } else {
                Advance(15)
            }
        }
    }

    /// Op 0x7D: one indexed `main` start on the player when the player is a
    /// participant and the file slot is valid.
    fn player_bank(&mut self, index: i32) {
        let Some(file) = formats::event::player_bank_file(index) else {
            return;
        };
        if !self.actors.first().is_some_and(|a| a.id == PLAYER_ACTOR) {
            return;
        }
        if self.named_effects.len() >= 4096 || self.named_effect_serial == u64::MAX {
            self.note(Note::NamedEffectQueueFull);
            return;
        }
        self.named_effect_serial += 1;
        self.named_effects.push(super::NamedEffectRequest {
            serial: self.named_effect_serial,
            tick: self.clock,
            scope: super::NamedEffectScope::Indexed {
                file,
                repeat_operand: 0,
            },
            source: PLAYER_ACTOR,
            target: PLAYER_ACTOR,
            name: *b"main",
        });
        if self.player_banks.len() < 4096 {
            self.player_banks.push(super::PlayerBankStart {
                tick: self.clock,
                file,
            });
        }
    }

    /// Ops 0x5B/0x66 (and 0x5F sub 3-6): operands from `at` are actor,
    /// target and name (the id was read by the caller). A zero or `xxxx`
    /// name only loads the file.
    fn strict_start_motion(
        &mut self,
        r: usize,
        owner: usize,
        waiter: (usize, usize),
        at: usize,
        race: bool,
        id: i32,
    ) -> Option<NamedStart> {
        let (slot, ip) = waiter;
        if !self.named_tasks_strict() {
            return None;
        }
        let name = self.name_at(r, at + 10);
        let Some(source) = self.actor_ref(owner, self.u32_at(r, at + 2)) else {
            return Some(NamedStart::NoActor);
        };
        let load_only = name == [0; 4] || name == *b"xxxx";
        let target = if load_only {
            source
        } else {
            let Some(target) = self.actor_ref(owner, self.u32_at(r, at + 6)) else {
                return Some(NamedStart::NoActor);
            };
            target
        };
        let file = u32::try_from(id).ok().and_then(|id| {
            if race {
                formats::event::race_motion_file(id)
            } else {
                Some(formats::event::event_motion_file(id))
            }
        });
        let Some(file) = file else {
            self.named_task_failure = Some("Invalid named-motion file operand".into());
            self.abort();
            return Some(NamedStart::Pending);
        };
        let action = super::NamedTaskAction::LoadStart {
            file,
            race,
            load_only,
        };
        let answer = self.named_request(
            Some((r, slot, ip)),
            super::NamedTaskScope::Actor,
            action,
            self.actors[source].id,
            self.actors[target].id,
            name,
        );
        match answer {
            Some(super::NamedTaskReply::Ready | super::NamedTaskReply::ReadyMissing) => {
                self.start_motion(r, owner, at, race, id);
                Some(NamedStart::CompletedAfterYield)
            }
            _ => Some(NamedStart::Pending),
        }
    }
    fn start_motion(&mut self, r: usize, owner: usize, at: usize, race: bool, id: i32) {
        let raw = self.u32_at(r, at + 2);
        let target = self.u32_at(r, at + 6);
        let name = self.name_at(r, at + 10);
        let Some(a) = self.actor_ref(owner, raw) else {
            return;
        };
        if name == [0; 4] || &name == b"xxxx" {
            return;
        }
        let Some(target) = self.actor_ref(owner, target) else {
            return;
        };
        let Ok(id) = u32::try_from(id) else {
            self.note(Note::MissingSchedule(id as u32, name));
            return;
        };
        let file = if race {
            formats::event::race_motion_file(id)
        } else {
            Some(formats::event::event_motion_file(id))
        };
        self.actors[a].motion = Some(name);
        self.actors[a].emote = None;
        match file {
            Some(file) => {
                self.actors[a].routine = Some(super::Motion {
                    file,
                    name,
                    start: self.clock,
                    race,
                    target: self.actors[target].id,
                });
            }
            None => self.note(Note::MissingSchedule(id | 0x8000_0000, name)),
        }
    }

    fn compare(cond: u8, a: i32, b: i32) -> bool {
        match cond & 0xF {
            0 => a == b,
            1 | 7 => a != b,
            2 => a > b,
            3 => a < b,
            4 => a >= b,
            5 => a <= b,
            6 | 9 => a & b != 0,
            8 => a != 0 || b != 0,
            10 => b & !a != 0,
            _ => false,
        }
    }

    fn execute(&mut self, r: usize, slot: usize, ip: usize, ins: ops::Instruction) -> Outcome {
        let owner = self.actors[r].threads[slot].act_as.unwrap_or(r);
        let op = ins.op;
        let sub = ins.sub;
        let len = ins.len;
        // Operand helpers (offsets from the opcode byte).
        macro_rules! w {
            ($at:expr) => {
                self.read(r, owner, self.u16_at(r, ip + $at))
            };
        }
        macro_rules! wraw {
            ($at:expr) => {
                self.u16_at(r, ip + $at)
            };
        }
        macro_rules! set {
            ($at:expr, $v:expr) => {{
                let v = $v;
                let dst = self.u16_at(r, ip + $at);
                self.write(owner, dst, v)
            }};
        }
        macro_rules! actor {
            ($at:expr) => {{
                let raw = self.u32_at(r, ip + $at);
                self.actor_ref(owner, raw)
            }};
        }
        macro_rules! binop {
            ($f:expr) => {{
                let a = w!(1);
                let b = w!(3);
                let f: fn(i32, i32) -> i32 = $f;
                set!(1, f(a, b));
                Advance(len)
            }};
        }
        match (op, sub) {
            (0x00 | 0xCA | 0xCB, _) => EndThread,
            (0xD9..=0xFF, _) => {
                // No handler: the dispatcher ends the thread.
                self.note(Note::Undecodable(op, None));
                EndThread
            }
            (0x01, _) => Goto(wraw!(1) as usize),
            (0x02, _) => {
                let (a, b) = (w!(1), w!(3));
                if Self::compare(self.u8_at(r, ip + 5), a, b) {
                    Advance(8)
                } else {
                    Goto(wraw!(6) as usize)
                }
            }
            (0x03, _) => {
                let v = w!(3);
                set!(1, v);
                Advance(5)
            }
            (0x04, _) => Advance(3),
            (0x05, _) => {
                set!(1, 1);
                Advance(3)
            }
            (0x06, _) => {
                set!(1, 0);
                Advance(3)
            }
            (0x07, _) => binop!(|a, b| a.wrapping_add(b)),
            (0x08, _) => binop!(|a, b| a.wrapping_sub(b)),
            (0x09, _) => binop!(|a, b| a | 1i32.wrapping_shl(b as u32)),
            (0x0A, _) => binop!(|a, b| a & !1i32.wrapping_shl(b as u32)),
            (0x0B, _) => {
                let v = w!(1).wrapping_add(1);
                set!(1, v);
                Advance(3)
            }
            (0x0C, _) => {
                let v = w!(1).wrapping_sub(1);
                set!(1, v);
                Advance(3)
            }
            (0x0D, _) => binop!(|a, b| a & b),
            (0x0E, _) => binop!(|a, b| a | b),
            (0x0F, _) => binop!(|a, b| a ^ b),
            (0x10, _) => binop!(|a, b| a.wrapping_shl(b as u32)),
            (0x11, _) => binop!(|a, b| a.wrapping_shr(b as u32)),
            (0x12, _) => {
                let v = self.rand();
                set!(1, v);
                Advance(3)
            }
            (0x13, _) => {
                let n = w!(3);
                let v = if n.wrapping_add(1) == 0 {
                    0
                } else {
                    self.rand().rem_euclid(n.wrapping_add(1))
                };
                set!(1, v);
                Advance(5)
            }
            (0x14, _) => binop!(|a, b| a.wrapping_mul(b)),
            (0x15, _) => binop!(|a, b| if a == 0 || b == 0 {
                0
            } else {
                a.wrapping_div(b)
            }),
            // A step along a heading in the (x, z) plane: the client negates
            // the sine, as a heading's direction is (cos, -sin).
            (0x16 | 0x17, _) => {
                let (a, radius) = (w!(3), w!(5));
                let f = if op == 0x16 {
                    -angle(a).sin()
                } else {
                    angle(a).cos()
                };
                set!(1, (f * radius as f32) as i32);
                Advance(7)
            }
            (0x18, _) => {
                let (dz, dx) = (w!(3), w!(5));
                set!(1, units((-(dz as f32)).atan2(dx as f32)));
                Advance(7)
            }
            (0x19, _) => {
                let (a, b) = (w!(1), w!(3));
                set!(1, b);
                set!(3, a);
                Advance(5)
            }
            (0x1A, _) => {
                let t = &mut self.actors[r].threads[slot];
                if t.depth >= super::CALL_DEPTH {
                    log::warn!("event script gosub overflow");
                    return Wait;
                }
                t.stack[t.depth] = ip + 3;
                t.depth += 1;
                Goto(wraw!(1) as usize)
            }
            (0x1B, _) => {
                let t = &mut self.actors[r].threads[slot];
                if t.depth == 0 {
                    EndThread
                } else {
                    t.depth -= 1;
                    Goto(t.stack[t.depth])
                }
            }
            (0x1C, _) => {
                let n = w!(1);
                self.timed(r, slot, n, 3)
            }
            (0x1D, _) => {
                let msg = w!(1);
                self.open_message(Some(owner), msg);
                Advance(3)
            }
            (0x1E, _) => {
                if let Some(t) = actor!(1) {
                    self.face(owner, t);
                }
                Advance(5)
            }
            (0x1F | 0x5A, Some(0)) => {
                self.place_unplaced(owner);
                self.actors[owner].unplaced = false;
                if op == 0x5A {
                    self.actors[owner].snap = false;
                }
                let (x, z, y) = (w!(2), w!(4), w!(6));
                self.actors[owner].walk = Some(Vec3::new(x as f32, y as f32, z as f32) / 1000.);
                Advance(8)
            }
            (0x1F | 0x5A, Some(1)) => {
                if self.walk_step(owner, op == 0x5A) {
                    AdvanceYield(2)
                } else {
                    Wait
                }
            }
            (0x20, _) => {
                // A raw byte, not a work operand.
                let hold = self.u8_at(r, ip + 1);
                self.interaction_hold = hold;
                self.host(op, super::HostOp::InteractionHold(hold));
                Advance(2)
            }
            (0x21, _) => EndEvent,
            (0x22, _) => {
                self.actors[owner].hidden = self.u8_at(r, ip + 1) != 0;
                if !self.actors[owner].hidden {
                    self.place_unplaced(owner);
                }
                Advance(2)
            }
            (0x23, _) => {
                if self.dialogue.is_none() {
                    Advance(1)
                } else {
                    Wait
                }
            }
            (0x24, _) => {
                let (msg, default, mask) = (w!(1), w!(3), w!(5));
                self.open_choice(msg, default, mask);
                Advance(7)
            }
            (0x25 | 0x7F, _) => match self.choice.as_ref().map(|c| c.result) {
                None => Advance(1),
                Some(None) => Wait,
                Some(Some(pick)) => {
                    self.choice = None;
                    match pick {
                        Some(k) => {
                            self.zone_work[0] = k as i32;
                            Advance(1)
                        }
                        None if op == 0x25 => {
                            self.zone_work[0] = 0xFE;
                            EndEvent
                        }
                        None => {
                            self.zone_work[0] = 0xFF;
                            Advance(1)
                        }
                    }
                }
            },
            (0x26, _) => Wait,
            (0x27..=0x29, _) => {
                let priority = self.u8_at(r, ip + 1);
                let entry = self.u8_at(r, ip + 6);
                let Some(target) = actor!(2) else {
                    self.actors[r].threads[slot].sub = 0;
                    return Advance(7);
                };
                let t = self.actors[r].threads[slot];
                match (op, t.sub) {
                    (0x27, _) => match self.start_thread(target, priority, entry, r) {
                        RequestResult::Busy => Wait,
                        _ => Advance(7),
                    },
                    (_, 0) => match self.start_thread(target, priority, entry, r) {
                        RequestResult::Started => {
                            self.actors[r].threads[slot].sub = 1;
                            Wait
                        }
                        RequestResult::Busy => Wait,
                        _ => Advance(7),
                    },
                    (0x28, _) => match self.poll_request(target, entry) {
                        RequestPoll::Other => Wait,
                        _ => {
                            self.actors[r].threads[slot].sub = 0;
                            Advance(7)
                        }
                    },
                    (0x29, 1) => {
                        if !matches!(self.poll_request(target, entry), RequestPoll::Other) {
                            self.actors[r].threads[slot].sub = 2;
                        }
                        Wait
                    }
                    _ => match self.poll_request(target, entry) {
                        RequestPoll::Absent => {
                            self.actors[r].threads[slot].sub = 0;
                            Advance(7)
                        }
                        _ => Wait,
                    },
                }
            }
            (0x2A, _) => {
                let p = self.u8_at(r, ip + 1);
                let Some(target) = actor!(2) else {
                    return Advance(6);
                };
                let busy = self.actors[target]
                    .threads
                    .iter()
                    .enumerate()
                    .any(|(i, t)| {
                        t.priority != FREE && t.priority <= p && !(target == r && i == slot)
                    });
                if busy {
                    Wait
                } else {
                    Advance(6)
                }
            }
            (0x2B | 0x49, _) => {
                let speaker = actor!(1);
                let msg = w!(5);
                self.open_message(speaker, msg);
                Advance(7)
            }
            (0x2C | 0x2D, _) => {
                if let (Some(source), Some(target)) = (actor!(1), actor!(5)) {
                    if self.named_tasks_strict() {
                        self.named_request(
                            None,
                            if op == 0x2C {
                                super::NamedTaskScope::Actor
                            } else {
                                super::NamedTaskScope::Area
                            },
                            super::NamedTaskAction::Start,
                            self.actors[source].id,
                            self.actors[target].id,
                            self.name_at(r, ip + 9),
                        );
                    } else if self.named_effects.len() >= 4096
                        || self.named_effect_serial == u64::MAX
                    {
                        self.note(Note::NamedEffectQueueFull);
                    } else {
                        let name = self.name_at(r, ip + 9);
                        self.named_effect_serial += 1;
                        self.named_effects.push(super::NamedEffectRequest {
                            serial: self.named_effect_serial,
                            tick: self.clock,
                            scope: if op == 0x2C {
                                super::NamedEffectScope::Actor
                            } else {
                                super::NamedEffectScope::Area
                            },
                            source: self.actors[source].id,
                            target: self.actors[target].id,
                            name,
                        });
                    }
                }
                Advance(13)
            }
            (0x2E, _) => {
                self.skip_allowed = true;
                Advance(1)
            }
            (0x42, _) => {
                self.skip_allowed = false;
                Advance(1)
            }
            (0x2F, _) => {
                let on = self.u8_at(r, ip + 1) != 0;
                if let Some(a) = actor!(2) {
                    self.actors[a].suspended = on;
                }
                Advance(6)
            }
            (0x30, _) => {
                // The interaction hold (op 0x20) survives the end.
                self.hold_kept = true;
                Advance(1)
            }
            (0x31, Some(0)) => {
                self.place_unplaced(owner);
                self.actors[owner].unplaced = false;
                let (x, z, y, ticks) = (w!(2), w!(4), w!(6), w!(8));
                self.actors[owner].walk = Some(Vec3::new(x as f32, y as f32, z as f32) / 1000.);
                self.actors[r].threads[slot].timer = Some(ticks as i16 as f32);
                Advance(10)
            }
            (0x31, Some(1)) => {
                let elapsed = self.elapsed;
                let budget = self.actors[r].threads[slot].timer.unwrap_or(0.);
                let arrived = budget >= 1. && self.walk_step(owner, true);
                self.actors[owner].moving = true;
                // The budget keeps its fraction: a display faster than the
                // event clock passes less than a tick per frame, and
                // truncating took a whole tick each time, ending the walk
                // well short of its target.
                self.actors[r].threads[slot].timer = Some(budget - elapsed);
                if arrived || budget < 1. {
                    self.actors[owner].walk = None;
                    self.actors[r].threads[slot].timer = None;
                    AdvanceYield(2)
                } else {
                    Wait
                }
            }
            (0x32, _) => {
                self.actors[owner].walk_speed = w!(1) as f32 * 0.1;
                Advance(3)
            }
            (0x33, _) => {
                self.actors[owner].floating = self.u8_at(r, ip + 1) & 1 != 0;
                Advance(2)
            }
            // Area switch: the scene shows area W@1 (the host loads it or
            // degrades). Both forms complete here; the engine has no
            // loader to wait on.
            (0x34 | 0x35, _) => {
                let area = w!(1);
                let away = self.area().is_some();
                // re828: the zone's own area (its client area id, 444 above
                // a zone from 256) is no switch: warps keep its ground.
                let own = formats::event::zone_area(self.data.zone);
                self.area = u16::try_from(area).ok().filter(|a| u32::from(*a) != own);
                let player = self
                    .actors
                    .iter()
                    .find(|a| a.id == PLAYER_ACTOR)
                    .map(|a| a.pose);
                if !away && self.area().is_some() {
                    self.left_pose = player;
                } else if away && self.area().is_none() {
                    // Only a pose the other stage gave the player.
                    self.returned_pose = player.filter(|p| Some(*p) != self.left_pose);
                }
                AdvanceYield(3)
            }
            (0x36, _) => {
                let (x, z, y) = (w!(1), w!(3), w!(5));
                self.warp(owner, x, z, y, None);
                Advance(7)
            }
            (0x37, _) => {
                let (x, z, y, h) = (w!(1), w!(3), w!(5), w!(7));
                self.warp(owner, x, z, y, Some(h));
                Advance(9)
            }
            (0x38, _) => {
                let mode = (w!(1) as u16) | 0x2000;
                self.presentation_mode = mode;
                self.host(op, super::HostOp::PresentationMode(mode));
                Advance(3)
            }
            (0x39, _) => {
                self.actors[owner].pose.heading = angle(w!(1));
                Advance(3)
            }
            (0x3A, _) => {
                let v = actor!(1).map_or(0, |a| units(self.actors[a].pose.heading));
                set!(5, v);
                Advance(7)
            }
            (0x3B, _) => {
                if let Some(a) = actor!(1) {
                    let p = self.actors[a].pose.position * 1000.;
                    set!(5, p.x as i32);
                    set!(7, p.z as i32);
                    set!(9, p.y as i32);
                }
                Advance(11)
            }
            (0x3C..=0x3E, _) => {
                let base = wraw!(1);
                let bit = w!(3);
                let word = base.wrapping_add((bit.max(0) / 32) as u16);
                let mask = 1i32 << (bit.max(0) % 32);
                let value = self.read(r, owner, word);
                match op {
                    0x3C => {
                        self.write(owner, word, value | mask);
                        Advance(7)
                    }
                    0x3D => {
                        self.write(owner, word, value & !mask);
                        Advance(7)
                    }
                    _ => {
                        if value & mask != 0 {
                            Advance(7)
                        } else {
                            Goto(wraw!(5) as usize)
                        }
                    }
                }
            }
            (0x3F, _) => {
                let (a, b) = (w!(3), w!(5));
                set!(
                    1,
                    if a == 0 || b == 0 {
                        0
                    } else {
                        a.wrapping_rem(b)
                    }
                );
                Advance(7)
            }
            (0x40, _) => {
                let (lo, hi) = (w!(1).clamp(0, 31) as u32, w!(3).clamp(0, 31) as u32);
                let width = hi.saturating_sub(lo) + 1;
                let mask = if width >= 32 {
                    u32::MAX
                } else {
                    (1u32 << width) - 1
                } << lo;
                let dst = w!(5) as u32;
                let val = (w!(7) as u32) << lo;
                set!(5, ((dst & !mask) | (val & mask)) as i32);
                Advance(9)
            }
            (0x41, _) => {
                let (lo, hi) = (w!(1).clamp(0, 31) as u32, w!(3).clamp(0, 31) as u32);
                let width = hi.saturating_sub(lo) + 1;
                let mask = if width >= 32 {
                    u32::MAX
                } else {
                    (1u32 << width) - 1
                };
                let src = w!(5) as u32;
                set!(7, ((src >> lo) & mask) as i32);
                Advance(9)
            }
            // The engine is its own server: event updates complete at once.
            // Sub 0 sends the update request with zone work 0x1001 as its
            // option; the host's replies (one mechanism, two kinds of rule)
            // answer it: re870's tally (`UpdateReplies`, the quizzes:
            // counted on every request, its reply the first parameter, zone
            // work 0x1002) first, else re871's fixed reply for that option
            // (`EventUpdate`: all eight parameters, zone work
            // 0x1002..0x1009); without one the parameters stay as they are.
            // Sub 1 (the wait for the reply) is complete at once.
            (0x43, Some(0)) => {
                let option = self.zone_work[1];
                self.updates_sent.push(option);
                if let Some(reply) = self.update_replies.as_mut().and_then(|r| r.update(option)) {
                    self.zone_work[2] = reply;
                } else if let Some(params) = self.update_server.as_mut().and_then(|s| (s.0)(option))
                {
                    // re907: a reply the host's server computes.
                    self.zone_work[2..10].copy_from_slice(&params);
                } else if let Some(u) = self.updates.iter().find(|u| u.option == option) {
                    self.zone_work[2..10].copy_from_slice(&u.params);
                }
                Advance(2)
            }
            (0x43, _) => Advance(2),
            (0x44, _) => {
                let id = w!(1) as u32;
                let exists = self
                    .actors
                    .iter()
                    .any(|a| a.id == id || (a.id >> 24 == 1 && a.id & 0xFFF == id & 0xFFF));
                if exists {
                    Advance(5)
                } else {
                    Goto(wraw!(3) as usize)
                }
            }
            // Event camera. The owned openings start with sub 1 and end
            // with sub 0 before op 0x21, so sub 1 turns the event camera on
            // and sub 0 restores the play camera here.
            (0x46, Some(1)) => {
                self.camera_on = true;
                Advance(2)
            }
            (0x46, Some(0)) => {
                self.camera_on = false;
                Advance(2)
            }
            (0x46, Some(2)) => {
                set!(2, i32::from(self.camera_on));
                Advance(4)
            }
            (0x46, _) => Advance(2),
            (0x47, Some(0)) => {
                let (x, z, y, h) = (w!(2), w!(4), w!(6), w!(8));
                self.warp(0, x, z, y, Some(h));
                self.player_commit = Some(self.actors[0].pose);
                Advance(10)
            }
            (0x47, _) => Advance(2),
            (0x48, _) => {
                let msg = w!(1);
                self.open_message(None, msg);
                Advance(3)
            }
            (0x4A, _) => {
                if let (Some(a), Some(t)) = (actor!(1), actor!(5)) {
                    self.face(a, t);
                }
                Advance(9)
            }
            (0x4B, _) => {
                let h = w!(5);
                if let Some(a) = actor!(1) {
                    self.actors[a].pose.heading = angle(h);
                }
                Advance(7)
            }
            (0x4E, _) => {
                let hidden = self.u8_at(r, ip + 1) & 1 != 0;
                if let Some(a) = actor!(2) {
                    self.actors[a].hidden = hidden;
                    if !hidden {
                        self.place_unplaced(a);
                    }
                }
                Advance(6)
            }
            (0x50 | 0x51 | 0x53 | 0x54, _) => {
                if !self.named_tasks_strict() {
                    return self.ignore(op, None, 13);
                }
                let (Some(source), Some(target)) = (actor!(1), actor!(5)) else {
                    return Advance(13);
                };
                let waiting = matches!(op, 0x53 | 0x54);
                let scope = if matches!(op, 0x50 | 0x53) {
                    super::NamedTaskScope::Actor
                } else {
                    super::NamedTaskScope::Area
                };
                let action = if waiting {
                    super::NamedTaskAction::Query
                } else {
                    super::NamedTaskAction::Stop
                };
                let reply = self.named_request(
                    waiting.then_some((r, slot, ip)),
                    scope,
                    action,
                    self.actors[source].id,
                    self.actors[target].id,
                    self.name_at(r, ip + 9),
                );
                if !waiting
                    || matches!(
                        reply,
                        Some(super::NamedTaskReply::Ready | super::NamedTaskReply::ReadyMissing)
                    )
                {
                    Advance(13)
                } else {
                    Wait
                }
            }
            (0x56, _) => AdvanceYield(5),
            (0x57, _) => {
                let v = w!(1).wrapping_add(self.elapsed.round() as i32);
                set!(1, v);
                Advance(3)
            }
            (0x58, _) => AdvanceYield(1),
            (0x59, Some(4)) => {
                let speed = w!(6) as f32 * 0.1;
                if let Some(a) = actor!(2) {
                    self.actors[a].walk_speed = speed;
                }
                Advance(8)
            }
            (0x59, Some(5)) => {
                let on = self.u8_at(r, ip + 6) != 0;
                if let Some(a) = actor!(2) {
                    self.actors[a].floating = on;
                }
                Advance(7)
            }
            // Light-group switch (SPEC-world-actor-light-intensity §8): the
            // value is stored as is and tested for non-zero, which selects
            // the world group. Sub 7 sets the owner, sub 8 actor A@2; a
            // missing actor is a no-op. Neither waits.
            (0x59, Some(7)) => {
                let world = w!(2) != 0;
                self.actors[owner].world_light = Some(world);
                Advance(4)
            }
            (0x59, Some(8)) => {
                let world = w!(6) != 0;
                if let Some(a) = actor!(2) {
                    self.actors[a].world_light = Some(world);
                }
                Advance(8)
            }
            (0x59, s) => self.ignore(op, s, len),
            (0x5B | 0x66, _) => {
                let id = w!(1);
                if let Some(ready) =
                    self.strict_start_motion(r, owner, (slot, ip), ip + 1, op == 0x66, id)
                {
                    match ready {
                        // The external ready/start service already consumed
                        // this instruction's yield. Do not add a second one.
                        NamedStart::CompletedAfterYield => Advance(15),
                        NamedStart::NoActor => AdvanceYield(15),
                        NamedStart::Pending => Wait,
                    }
                } else {
                    self.start_motion(r, owner, ip + 1, op == 0x66, id);
                    AdvanceYield(15)
                }
            }
            (0x5C, Some(s @ 0x00..=0x07)) | (0x5C, Some(s @ 0x80..=0x87)) => {
                let song = w!(2);
                if s & 0x7F <= 1 && (s & 0x7F == 0 || self.music.is_none()) {
                    self.music = u16::try_from(song).ok();
                }
                Advance(len)
            }
            (0x5C, Some(0xA0 | 0xA1)) => {
                let (volume, fade) = (w!(2), w!(4));
                self.set_bgm_volume(op, volume, fade);
                Advance(6)
            }
            (0x5C, s) => self.ignore(op, s, len),
            (0x5D, _) => {
                let (volume, fade) = (w!(1), w!(3));
                self.set_bgm_volume(op, volume, fade);
                Advance(5)
            }
            (0x5E, _) => {
                let name = self.name_at(r, ip + 1);
                self.actors[owner].idle = Some(name);
                Advance(5)
            }
            (0x5F, Some(s @ 3..=6)) => {
                let id = w!(2);
                if let Some(ready) =
                    self.strict_start_motion(r, owner, (slot, ip), ip + 2, s % 2 == 0, id)
                {
                    match ready {
                        NamedStart::CompletedAfterYield | NamedStart::NoActor => Advance(len),
                        NamedStart::Pending => Wait,
                    }
                } else {
                    self.start_motion(r, owner, ip + 2, s % 2 == 0, id);
                    Advance(len)
                }
            }
            (0x5F, Some(s @ (0 | 1))) => {
                let actor = self.actors[owner].id;
                self.host(op, super::HostOp::OwnerFlag { actor, set: s == 1 });
                Advance(2)
            }
            (0x5F, s) => self.ignore(op, s, len),
            (0x69, _) => {
                let muted = self.u8_at(r, ip + 1) != 0;
                let mask = w!(2) as u16;
                self.host(op, super::HostOp::SoundMute { muted, mask });
                Advance(4)
            }
            // The client waits while an asynchronous sub-area load is in
            // flight; the engine has no such load, so it is never busy.
            (0x75, Some(0)) => {
                let area = w!(2);
                let area = u16::try_from(area).unwrap_or(0);
                let file = formats::event::sub_area_file(area);
                self.sub_area = Some(area);
                self.host(op, super::HostOp::SubAreaModel { area, file });
                Advance(4)
            }
            (0x75, Some(1)) => {
                self.host(op, super::HostOp::SubAreaWait);
                Advance(2)
            }
            (0x75, Some(2)) => {
                // The client reads its operand four bytes before the op.
                let value = match ip.checked_sub(4) {
                    Some(at) => self.read(r, owner, self.u16_at(r, at)),
                    None => 0,
                };
                self.host(op, super::HostOp::SubAreaNotice(value));
                Advance(2)
            }
            (0x64, _) => {
                let (x1, z1, x2, z2) = (w!(3), w!(5), w!(7), w!(9));
                let d = ((x2 - x1) as f64).hypot((z2 - z1) as f64);
                set!(1, d as i32);
                Advance(11)
            }
            (0x65, _) => {
                let v = match (actor!(3), actor!(7)) {
                    (Some(a), Some(b)) => {
                        (self.actors[a].pose.position - self.actors[b].pose.position).length()
                            * 1000.
                    }
                    _ => 0.,
                };
                set!(1, v as i32);
                Advance(11)
            }
            (0x67, _) => {
                self.window = (Some(i32::from(w!(1) as i16)), Some(i32::from(w!(3) as i16)));
                Advance(5)
            }
            (0x68, _) => {
                self.window = (None, None);
                Advance(1)
            }
            (0x6B, _) => {
                let name = self.name_at(r, ip + 1);
                if let Some(a) = actor!(5) {
                    self.actors[a].idle = Some(name);
                }
                Advance(9)
            }
            (0x6C, _) => {
                // The client writes the operand as the alpha of the actor's
                // colour, whose neutral level is 0x80 (the owned scripts
                // fade to 0, 127 and 128): 0x80 is solid.
                let (target, ticks) = ((w!(5).max(0) as f32 / 128.).min(1.), w!(7).max(1) as f32);
                let Some(a) = actor!(1) else {
                    return Advance(9);
                };
                let elapsed = self.elapsed;
                let t = &mut self.actors[r].threads[slot];
                let left = match t.timer {
                    None => {
                        let from = self.actors[a].alpha;
                        self.actors[a].alpha_from = from;
                        ticks
                    }
                    Some(left) => left - elapsed,
                };
                let actor = &mut self.actors[a];
                if left <= 0. {
                    actor.alpha = target;
                    self.actors[r].threads[slot].timer = None;
                    Advance(9)
                } else {
                    let k = 1. - left / ticks;
                    actor.alpha = actor.alpha_from + (target - actor.alpha_from) * k;
                    self.actors[r].threads[slot].timer = Some(left);
                    Wait
                }
            }
            (0x6E, _) => {
                let v = w!(5);
                if let Some(a) = actor!(1) {
                    let id = (v & 0xFF) as u8;
                    self.actors[a].motion = Some([b'e', b'm', b'o', id]);
                    self.actors[a].routine = None;
                    self.actors[a].emote = Some(super::Emote {
                        id,
                        param: ((v >> 8) & 0xFF) as u8,
                        start: self.clock,
                    });
                }
                Advance(7)
            }
            (0x6F, _) => self.timed(r, slot, 16, 1),
            (0x70, _) => Advance(1),
            (0x76, _) => Advance(5),
            (0x72, Some(1)) => {
                self.zone_work[2..5].fill(0);
                self.note(Note::Ignored(op, sub));
                Advance(6)
            }
            (0x79, Some(0 | 1)) => {
                if let (Some(a), Some(t)) = (actor!(2), actor!(6)) {
                    self.actors[a].look_at = Some(self.actors[t].id);
                }
                Advance(len)
            }
            (0x79, Some(2)) => {
                if let Some(a) = actor!(2) {
                    self.actors[a].look_at = None;
                }
                Advance(10)
            }
            (0x7A, Some(0)) => {
                if let Some(a) = actor!(2) {
                    for (i, t) in self.actors[a].threads.iter_mut().enumerate() {
                        if !(a == r && i == slot) {
                            *t = Thread::free();
                        }
                    }
                    if a == r {
                        return EndThread;
                    }
                }
                Advance(6)
            }
            (0x7A, Some(1)) => {
                let tag = self.u8_at(r, ip + 6);
                if let Some(a) = actor!(2) {
                    for (i, t) in self.actors[a].threads.iter_mut().enumerate() {
                        if t.priority != FREE && t.tag == tag && !(a == r && i == slot) {
                            *t = Thread::free();
                        }
                    }
                }
                Advance(7)
            }
            (0x7A, Some(2)) => {
                let Some(a) = actor!(2) else {
                    return AdvanceYield(6);
                };
                self.actors[r].threads[slot].act_as = Some(a);
                AdvanceYield(6)
            }
            (0x7A, Some(3)) => {
                self.actors[r].threads[slot].act_as = None;
                AdvanceYield(2)
            }
            (0x7A, Some(4)) => {
                let priority = self.u8_at(r, ip + 2);
                let entry = self.u8_at(r, ip + 7);
                let Some(target) = actor!(3) else {
                    return Advance(8);
                };
                let Some(block) = self.actors[target].block else {
                    return Advance(8);
                };
                let Some(e) = self.data.script.blocks[block].entries.get(entry as usize) else {
                    return Advance(8);
                };
                if self.actors[target].threads[THREADS].priority != FREE {
                    return Wait;
                }
                self.actors[target].threads[THREADS] = Thread {
                    priority,
                    ip: e.offset as usize,
                    tag: entry,
                    requester: Some(r),
                    ..Thread::free()
                };
                Advance(8)
            }
            (0x7A, Some(5)) => {
                if let Some(target) = actor!(2) {
                    self.actors[target].threads[THREADS].priority = FREE;
                }
                Advance(6)
            }
            (0x7B, _) => {
                if let Some(a) = actor!(1) {
                    self.actors[a].look_at = None;
                }
                Advance(5)
            }
            // Player bank start (SPEC-event-player-bank-7d): `main` from
            // file W@1 + 5112 on the player toward itself, through the op
            // 0x45 presentation channel. Never waits or yields; nothing
            // waits on it, so no completion-delaying schedule is kept.
            (0x7D, _) => {
                let index = w!(1);
                self.player_bank(index);
                Advance(3)
            }
            // Action visuals (SPEC-event-action-visual): the performer
            // starts `main` of the kind's base + W aimed at the target.
            // 0x73 (W@1, A@3, A@7) is kind 1, magic (2800 + W); 0xAD
            // (kind = low nibble of B@1, W@2, A@4, A@8) starts nothing when
            // the high nibble is set. Neither waits nor yields.
            (0x73 | 0xAD, _) => {
                let (kind, at) = if op == 0x73 {
                    (Some(1), 1)
                } else {
                    let b = self.u8_at(r, ip + 1);
                    ((b & 0xF0 == 0).then_some(b & 0x0F), 2)
                };
                if let Some(kind) = kind {
                    let id = w!(at);
                    if let (Some(source), Some(target), Some(file)) = (
                        actor!(at + 2),
                        actor!(at + 6),
                        formats::event::action_visual_file(kind, id),
                    ) {
                        if self.action_visuals.len() < 4096 {
                            self.action_visuals.push(super::ActionVisualStart {
                                tick: self.clock,
                                op,
                                kind,
                                id,
                                file,
                                source: self.actors[source].id,
                                target: self.actors[target].id,
                            });
                        }
                    }
                }
                Advance(len)
            }
            // Door/zone-object animation status (SPEC-event-door-status):
            // the owner's event status becomes 8 (0x4C open), 9 (0x4D
            // close), 0x2D (0x8E open, collision kept) or 0x2E (0x8F
            // close). It never waits; the host animates the door.
            (0x4C | 0x4D | 0x8E | 0x8F, _) => {
                let status = match op {
                    0x4C => 8,
                    0x4D => 9,
                    0x8E => 0x2D,
                    _ => 0x2E,
                };
                if self.door_statuses.len() < 4096 {
                    self.door_statuses.push(super::DoorStatus {
                        tick: self.clock,
                        actor: self.actors[owner].id,
                        status,
                    });
                }
                Advance(1)
            }
            // Actor presentation flags (SPEC-event-actor-flags): B@1 and
            // actor A@2. 0x81 blink, 0x7C lip flap, 0x86 no turn steps,
            // 0x92 name hidden, 0x94 always animate. None waits or yields.
            (0x7C | 0x81 | 0x86 | 0x92 | 0x94, _) => {
                let b = self.u8_at(r, ip + 1);
                if let Some(a) = actor!(2) {
                    let on = if matches!(op, 0x7C | 0x81) {
                        b != 0
                    } else {
                        b & 1 != 0
                    };
                    let flags = &mut self.actors[a].flags;
                    match op {
                        0x7C => flags.lip_flap = on,
                        0x81 => flags.blink = on,
                        0x86 => flags.no_turn_steps = on,
                        0x92 => flags.name_hidden = on,
                        _ => flags.always_animate = on,
                    }
                    self.actor_flag(a, op, i32::from(on));
                }
                Advance(6)
            }
            // 0x84: the owner re-chooses its motion on its next update.
            (0x84, _) => {
                let flags = &mut self.actors[owner].flags;
                flags.refresh_requests = flags.refresh_requests.saturating_add(1);
                self.actor_flag(owner, op, 1);
                Advance(1)
            }
            // 0x95 W@1 / 0x96: the owner's idle-stance override.
            (0x95, _) => {
                let stance = (w!(1) & 3) as u8;
                self.actors[owner].flags.stance = Some(stance);
                self.actor_flag(owner, op, i32::from(stance));
                Advance(3)
            }
            (0x96, _) => {
                self.actors[owner].flags.stance = None;
                self.actor_flag(owner, op, -1);
                Advance(1)
            }
            (0x80, _) => {
                let _ = actor!(1);
                Advance(5)
            }
            (0x82, _) => {
                // Region tests have no engine regions: treat as inside.
                self.note(Note::Ignored(op, None));
                Advance(7)
            }
            (0x83, _) => {
                set!(1, (self.clock / TICKS) as i32);
                Advance(3)
            }
            (0x99 | 0x9B, _) => Advance(len),
            (0x9A, _) => {
                let f = &self.fade;
                if f.duration > 0. && self.clock < f.start + f.duration {
                    Wait
                } else {
                    AdvanceYield(1)
                }
            }
            (0x8A, _) => {
                self.host(op, super::HostOp::MapClose);
                Advance(1)
            }
            (0x8B, _) => {
                let (map, slot, x, z) = (w!(1), w!(3), w!(5), w!(7));
                self.host(
                    op,
                    super::HostOp::MapMarker {
                        map: map as u16,
                        slot: slot as u16,
                        x,
                        z,
                    },
                );
                Advance(25)
            }
            (0xC8, _) => {
                let (map, sub_map, flag) = (w!(1), w!(3), w!(5));
                self.host(
                    op,
                    super::HostOp::MapOpen {
                        map: map as u16,
                        sub_map: sub_map as u16,
                        flag: flag != 0,
                    },
                );
                Advance(7)
            }
            (0x9E, _) => {
                let value = self.u8_at(r, ip + 1) == 0;
                self.host(op, super::HostOp::EventFlag(value));
                Advance(2)
            }
            (0x9C, _) => {
                set!(1, 2);
                Advance(3)
            }
            (0x9D, s) => self.tables(r, slot, owner, ip, s.unwrap_or(0xFF), len),
            (
                0x45
                | 0x52
                | 0x55
                | 0x62
                | 0x9F
                | 0xA0..=0xA3
                | 0xBB..=0xBD
                | 0xC5..=0xC7
                | 0xCD..=0xCF
                | 0xD0..=0xD2
                | 0xD5..=0xD7,
                _,
            ) => self.play_schedule(op, r, owner, ip),
            (0xA6, Some(2)) => {
                set!(2, 0);
                Advance(4)
            }
            (0xA7, Some(1)) => {
                set!(2, 0);
                Advance(4)
            }
            (0xAC, Some(s @ (2 | 3))) => {
                // Sub 2 marks the actor A@2 as drawn whatever the mode
                // word's hide bits (and, in the client, has its event pose
                // kept at the end); sub 3 clears the mark. Any entity can
                // be marked, taking part or not.
                let raw = self.u32_at(r, ip + 2);
                let id = match raw {
                    OWNER_ACTOR => self.actors[owner].id,
                    v if v < 0x0100_0000 => self.actors[owner].id,
                    v => v,
                };
                if s == 2 {
                    self.kept_drawn.insert(id);
                } else {
                    self.kept_drawn.remove(&id);
                }
                Advance(6)
            }
            (0xAF, Some(s)) => {
                let v = if s == 0 {
                    self.camera.target
                } else {
                    self.camera.eye
                };
                let c = super::to_client(v);
                set!(2, c.x as i32);
                set!(4, c.z as i32);
                set!(6, c.y as i32);
                Advance(8)
            }
            (0xB0, Some(0)) => {
                let speaker = actor!(2);
                let msg = w!(10);
                self.open_message(speaker, msg);
                Advance(12)
            }
            (0xB1, Some(s)) => {
                set!(2, i32::from(s == 2));
                Advance(4)
            }
            (0xB2, Some(0)) => {
                let n = self.read(r, owner, self.u16_at(r, ip + 1));
                self.timed(r, slot, n, 4)
            }
            (0xB2, Some(1)) => Advance(2),
            (0xB4, Some(0 | 19)) => {
                let mut s = self.string_at(r, ip + 4, 15);
                if sub == Some(19) {
                    s = s.replace('@', " ");
                }
                self.strings.insert(wraw!(2), s);
                AdvanceYield(20)
            }
            (0xB4, s) => {
                self.note(Note::Ignored(op, s));
                AdvanceYield(len)
            }
            (0xB5, Some(0)) => {
                if let Some(name) = self.strings.get(&wraw!(2)).cloned() {
                    self.actors[owner].name = name;
                }
                AdvanceYield(4)
            }
            (0xB6, Some(16)) => Advance(2),
            (0xB6, s) => {
                self.note(Note::Ignored(op, s));
                AdvanceYield(len)
            }
            (0xB7, Some(1)) => {
                if let Some(a) = actor!(4) {
                    let name = self.actors[a].name.clone();
                    self.strings.insert(wraw!(2), name);
                }
                Advance(8)
            }
            (0xB7, Some(2 | 3)) => {
                let v = match actor!(4) {
                    Some(a) if sub == Some(2) => self.actors[a].id as i32,
                    Some(a) => (self.actors[a].id & 0x3FF) as i32,
                    None if sub == Some(2) => 0,
                    None => 0xFFFF,
                };
                set!(2, v);
                Advance(8)
            }
            (0xBA, _) => {
                let (x, z, y, h) = (w!(5), w!(7), w!(9), w!(11));
                if let Some(a) = actor!(1) {
                    self.warp(a, x, z, y, Some(h));
                }
                Advance(13)
            }
            (0xBE, _) => {
                let arg = self.actors[r].threads[slot].arg;
                set!(1, arg);
                Advance(3)
            }
            (0xC1, _) => {
                if let Some(a) = actor!(1) {
                    self.actors[a].motion = None;
                    self.actors[a].routine = None;
                    self.actors[a].emote = None;
                }
                AdvanceYield(5)
            }
            // Clock and weather override (0xFF = unchanged), restored by
            // 0x78 and at the end.
            (0x77, _) => {
                let (hour, weather) = (w!(1), w!(3));
                self.sky = Some((hour, weather));
                Advance(5)
            }
            (0x78, _) => {
                self.sky = None;
                Advance(1)
            }
            (0xC2, Some(1)) => {
                set!(2, 0);
                Advance(4)
            }
            (0xC2, Some(2)) => {
                set!(4, 0);
                Advance(6)
            }
            (0xC3, _) => {
                let slot_n = w!(1);
                if (0..8).contains(&slot_n) {
                    self.params[slot_n as usize] = w!(5);
                }
                Advance(7)
            }
            (0xD4, Some(0 | 2)) => {
                let (msg, default, mask) = (w!(2), w!(4), w!(6));
                if self.choice.is_none() {
                    self.open_choice(msg, default, mask);
                }
                match self.choice.as_ref().and_then(|c| c.result) {
                    None => Wait,
                    Some(pick) => {
                        self.choice = None;
                        self.zone_work[0] = pick.map_or(0xFF, |k| k as i32);
                        Advance(8)
                    }
                }
            }
            (0xD8, s) => {
                let Some(a) = actor!(2) else {
                    return Advance(6);
                };
                match s {
                    Some(2) => self.actors[a].pose.heading = angle(w!(6)),
                    Some(4) => self.actors[a].pose.heading = angle(w!(8)),
                    _ => {}
                }
                Advance(len)
            }
            (op, s) => {
                // Flags, UI windows, server round trips and other forms
                // with no engine meaning: skipped by length.
                self.ignore(op, s, len)
            }
        }
    }

    fn tables(
        &mut self,
        r: usize,
        slot: usize,
        owner: usize,
        ip: usize,
        sub: u8,
        len: usize,
    ) -> Outcome {
        let read = |p: &Self, at: usize| p.read(r, owner, p.u16_at(r, ip + at));
        let limited = |p: &Self, index: i32, at: Option<usize>| -> usize {
            let limit = at.map_or(0, |at| read(p, at));
            if limit != 0 && index >= limit || index < 0 {
                0
            } else {
                index as usize
            }
        };
        match sub {
            0 | 10 => {
                let table = self.u16_at(r, ip + 2) as usize;
                let index = limited(self, read(self, 6), (sub == 10).then_some(8));
                let operand = self.u16_at(r, table + index * 2);
                let v = self.read(r, owner, operand);
                let dst = self.u16_at(r, ip + 4);
                self.write(owner, dst, v);
                Advance(len)
            }
            1 | 11 => {
                let table = self.u16_at(r, ip + 2) as usize;
                let index = limited(self, read(self, 6), (sub == 11).then_some(8));
                let s = self.string_at(r, table + index * 16, 15);
                self.strings.insert(self.u16_at(r, ip + 4), s);
                Advance(len)
            }
            2 | 12 => {
                let table = self.u16_at(r, ip + 2) as usize;
                let pointer = read(self, 4);
                self.pointers.insert(pointer, (r, table));
                Advance(len)
            }
            3 | 13 => {
                let pointer = read(self, 2);
                let index = limited(self, read(self, 6), (sub == 13).then_some(8));
                let v = match self.pointers.get(&pointer).copied() {
                    Some((pr, table)) => {
                        let operand = self.u16_at(pr, table + index * 2);
                        self.read(pr, pr, operand)
                    }
                    None => 0,
                };
                let dst = self.u16_at(r, ip + 4);
                self.write(owner, dst, v);
                Advance(len)
            }
            4 | 14 => {
                let pointer = read(self, 2);
                let index = limited(self, read(self, 6), (sub == 14).then_some(8));
                let s = match self.pointers.get(&pointer).copied() {
                    Some((pr, table)) => self.string_at(pr, table + index * 16, 15),
                    None => String::new(),
                };
                self.strings.insert(self.u16_at(r, ip + 4), s);
                Advance(len)
            }
            5 | 15 => {
                let table = self.u16_at(r, ip + 2) as usize;
                let value = read(self, 4);
                let index = limited(self, read(self, 6), (sub == 15).then_some(8));
                let operand = self.u16_at(r, table + index * 2);
                self.write(owner, operand, value);
                Advance(len)
            }
            7 => {
                let table = self.u16_at(r, ip + 2) as usize;
                let index = read(self, 4).max(0) as usize;
                let target = self.u16_at(r, table + index * 2) as usize;
                let t = &mut self.actors[r].threads[slot];
                if t.depth >= super::CALL_DEPTH {
                    return Wait;
                }
                t.stack[t.depth] = ip + 6;
                t.depth += 1;
                Goto(target)
            }
            8 => {
                let a = self
                    .strings
                    .get(&self.u16_at(r, ip + 2))
                    .cloned()
                    .unwrap_or_default();
                let literal = self.string_at(r, ip + 5, 16);
                let mode = self.u8_at(r, ip + 4);
                let pass = match mode {
                    0 => a == literal,
                    1 => a != literal,
                    _ => false,
                };
                if pass {
                    Advance(23)
                } else {
                    Goto(self.u16_at(r, ip + 0x15) as usize)
                }
            }
            9 => {
                let a = self
                    .strings
                    .get(&self.u16_at(r, ip + 2))
                    .cloned()
                    .unwrap_or_default();
                let b = self
                    .strings
                    .get(&self.u16_at(r, ip + 4))
                    .cloned()
                    .unwrap_or_default();
                let pass = match self.u8_at(r, ip + 6) {
                    0 => a == b,
                    1 => a != b,
                    _ => false,
                };
                if pass {
                    Advance(9)
                } else {
                    Goto(self.u16_at(r, ip + 7) as usize)
                }
            }
            _ => self.ignore(0x9D, Some(sub), len),
        }
    }
}

const TICKS: f32 = super::TICKS_PER_SECOND;
