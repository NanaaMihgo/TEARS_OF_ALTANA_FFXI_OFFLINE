//! re731: weather sound and thunder schedule records from the owned zone
//! file (clean-room rules in docs/RE_COMPLETION_PROGRAM.md, re731).
//!
//! * **Ambient loops.** A weather folder holds sound descriptors (type 0x3D,
//!   `SeSep`) named by a time of day `HHMM`. The client keeps one ambient
//!   loop per area: the selected weather's descriptor whose label is the
//!   latest one strictly before the current time of day (first in source
//!   order on a tie); when none is earlier, the last eligible descriptor in
//!   source order. A label is eligible when its four bytes are digits, the
//!   first is `0` or `1`, the third at most `5`, and its folder is not named
//!   `extr`. Descriptors inside the folder's `indo` sub-folder play only
//!   indoors, and indoors (when such a folder exists) only they play.
//! * **Schedulers.** Type-7 programs in the selected folder start when the
//!   weather is selected if their third section holds op 0x01 or their main
//!   section op 0x52, and their main section has no op 0xA2. The weather
//!   thunder programs use op 0x52 (a time-of-day window that re-runs the
//!   rest of the program once per period), 0x02 (launch a generator), 0x03
//!   (start another program) and 0x60 (play a sound descriptor). Each
//!   command's first halfword is the wait after it.
//!
//! Waves are kept as the owned `.spw` bytes (no decode at bake).
use std::collections::BTreeMap;

/// Game clock units per Vana'diel day (one game minute is 3,600 units).
pub const DAY: u32 = 5_184_000;
/// Clock units the normal game clock advances per 60 Hz frame.
pub const UNITS_PER_TICK: u32 = 25;
const MAX_WAVE_BYTES: usize = 16 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ambient {
    /// Raw four-byte label (e.g. `*b"1800"`), source order kept by position.
    pub label: [u8; 4],
    pub wave: u32,
    /// Inside the folder's `indo` sub-folder.
    pub indoor: bool,
}
impl Ambient {
    /// The label's time of day in clock units, `None` when the client's
    /// label predicate rejects it (its `extr` test is applied at bake).
    pub fn time(&self) -> Option<u32> {
        label_time(self.label)
    }
}

/// The client's time-label predicate and value (hour and minute digits).
pub fn label_time(label: [u8; 4]) -> Option<u32> {
    if !label.iter().all(u8::is_ascii_digit) || label[0] > b'1' || label[2] > b'5' {
        return None;
    }
    let d = |i: usize| u32::from(label[i] - b'0');
    Some((d(0) * 10 + d(1)) * 216_000 + (d(2) * 10 + d(3)) * 3_600)
}

/// The ambient wave for `now` (clock units within the day), following the
/// client's rule above. `has_indoor` is whether the folder has an `indo`
/// sub-folder; `indoor` the listener's indoor state.
pub fn select_ambient(
    ambient: &[Ambient],
    now: u32,
    indoor: bool,
    has_indoor: bool,
) -> Option<u32> {
    let mut best: Option<(u32, u32)> = None;
    let mut last = None;
    for a in ambient {
        if a.indoor && !indoor || indoor && has_indoor && !a.indoor {
            continue;
        }
        let Some(t) = a.time() else { continue };
        last = Some(a.wave);
        if t < now {
            let distance = now - t;
            if best.is_none_or(|(d, _)| distance < d) {
                best = Some((distance, a.wave));
            }
        }
    }
    best.map(|(_, wave)| wave).or(last)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    /// Wait only (op 0x01 header, op 0x00 end).
    Wait,
    /// Op 0x52: run the rest of the program once per `period` while the time
    /// of day is in `[start, end)` (a full day when equal), within the first
    /// `window` units of each period measured from `start`.
    Window {
        start: u32,
        end: u32,
        period: u32,
        window: u32,
    },
    /// Op 0x02: launch the folder's baked generator.
    Launch(u16),
    /// Op 0x03: start the folder's program at this index.
    Start(u16),
    /// Op 0x60: play the wave once (non-positional).
    Sound(u32),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Command {
    pub op: Op,
    /// The wait after this command, clock units.
    pub wait: u16,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Program {
    pub name: [u8; 4],
    /// Starts when its weather is selected.
    pub auto: bool,
    pub commands: Vec<Command>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FolderAudio {
    pub ambient: Vec<Ambient>,
    pub has_indoor: bool,
    pub programs: Vec<Program>,
}
impl FolderAudio {
    pub fn is_empty(&self) -> bool {
        self.ambient.is_empty() && self.programs.is_empty()
    }
    pub fn validate(&self, generators: usize) -> Result<(), String> {
        if self.ambient.len() > 64 || self.programs.len() > 64 {
            return Err("too many weather sounds/programs".into());
        }
        for p in &self.programs {
            if p.commands.is_empty() || p.commands.len() > 64 {
                return Err("invalid weather program length".into());
            }
            for c in &p.commands {
                match c.op {
                    Op::Launch(g) if usize::from(g) >= generators => {
                        return Err("weather program launches an absent generator".into())
                    }
                    Op::Start(s) if usize::from(s) >= self.programs.len() => {
                        return Err("weather program starts an absent program".into())
                    }
                    Op::Window { period: 0, .. } => {
                        return Err("weather window has no period".into())
                    }
                    Op::Window { start, end, .. } if start >= DAY || end >= DAY => {
                        return Err("weather window outside the day".into())
                    }
                    _ => {}
                }
            }
        }
        Ok(())
    }
}

/// One running program (a native task): its program, next command and the
/// remaining wait in clock units.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Task {
    program: u16,
    next: u16,
    wait: u32,
}
/// What a scheduler step asks the presenter to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Launch(u16),
    Sound(u32),
}
/// The selected weather's running programs. Deterministic: a pure function
/// of the programs, the start time of day and the elapsed ticks.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Scheduler {
    tasks: Vec<Task>,
}
impl Scheduler {
    pub fn start(folder: &FolderAudio) -> Self {
        Self {
            tasks: folder
                .programs
                .iter()
                .enumerate()
                .filter(|(_, p)| p.auto)
                .map(|(i, _)| Task {
                    program: i as u16,
                    next: 0,
                    wait: 0,
                })
                .collect(),
        }
    }
    pub fn tasks(&self) -> usize {
        self.tasks.len()
    }
    /// Advance one 60 Hz tick at time of day `now` (clock units).
    pub fn tick(&mut self, folder: &FolderAudio, now: u32, out: &mut Vec<Action>) {
        let mut spawned = Vec::new();
        for task in &mut self.tasks {
            // A wait shorter than the tick carries its overshoot into the
            // following commands' waits, as the client's task update does.
            let overshoot = UNITS_PER_TICK.saturating_sub(task.wait);
            task.wait = task.wait.saturating_sub(UNITS_PER_TICK);
            Self::run(folder, task, now % DAY, overshoot, out, &mut spawned);
        }
        // A spawned task runs its first commands on the tick it is made.
        let mut guard = 0;
        while let Some(mut task) = spawned.pop() {
            guard += 1;
            if guard > 256 || self.tasks.len() >= 256 {
                break;
            }
            Self::run(folder, &mut task, now % DAY, 0, out, &mut spawned);
            self.tasks.push(task);
        }
        self.tasks.retain(|t| {
            usize::from(t.next) < folder.programs[usize::from(t.program)].commands.len()
        });
    }
    fn run(
        folder: &FolderAudio,
        task: &mut Task,
        now: u32,
        mut overshoot: u32,
        out: &mut Vec<Action>,
        spawned: &mut Vec<Task>,
    ) {
        let commands = &folder.programs[usize::from(task.program)].commands;
        while task.wait == 0 {
            let Some(c) = commands.get(usize::from(task.next)) else {
                return;
            };
            match c.op {
                Op::Window {
                    start,
                    end,
                    period,
                    window,
                } => {
                    let len = (end + DAY - start) % DAY;
                    let len = if len == 0 { DAY } else { len };
                    let rel = (now + DAY - start) % DAY;
                    if rel >= len {
                        // Sleep until the window opens again; stay on 0x52.
                        task.wait = DAY - rel;
                        return;
                    }
                    let phase = rel % period;
                    if phase < window {
                        spawned.push(Task {
                            program: task.program,
                            next: task.next + 1,
                            wait: 0,
                        });
                    }
                    task.wait = period - phase;
                    return;
                }
                Op::Launch(g) => out.push(Action::Launch(g)),
                Op::Sound(w) => out.push(Action::Sound(w)),
                Op::Start(p) => spawned.push(Task {
                    program: p,
                    next: 0,
                    wait: 0,
                }),
                Op::Wait => {}
            }
            task.next += 1;
            task.wait = u32::from(c.wait);
            let carried = task.wait.min(overshoot);
            task.wait -= carried;
            overshoot -= carried;
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Audio {
    /// Owned `.spw` bytes by wave id.
    pub waves: BTreeMap<u32, Vec<u8>>,
    pub folders: BTreeMap<u16, BTreeMap<[u8; 4], FolderAudio>>,
}
impl Audio {
    pub fn is_empty(&self) -> bool {
        self.folders.is_empty() && self.waves.is_empty()
    }
    pub fn pcm(&self, wave: u32) -> Option<formats::bgw::Music> {
        formats::sewave::decode(self.waves.get(&wave)?).ok()
    }
    pub(crate) fn encode(&self, out: &mut Vec<u8>) -> Result<(), String> {
        let u32s = |out: &mut Vec<u8>, v: usize| out.extend((v as u32).to_le_bytes());
        u32s(out, self.waves.len());
        for (id, bytes) in &self.waves {
            if bytes.len() > MAX_WAVE_BYTES {
                return Err("weather wave too large".into());
            }
            out.extend(id.to_le_bytes());
            u32s(out, bytes.len());
            out.extend(world_core::area::fingerprint(bytes).to_le_bytes());
            out.extend(bytes);
        }
        u32s(out, self.folders.len());
        for (area, folders) in &self.folders {
            out.extend(area.to_le_bytes());
            u32s(out, folders.len());
            for (tag, f) in folders {
                out.extend(tag);
                out.push(u8::from(f.has_indoor));
                u32s(out, f.ambient.len());
                for a in &f.ambient {
                    out.extend(a.label);
                    out.extend(a.wave.to_le_bytes());
                    out.push(u8::from(a.indoor));
                }
                u32s(out, f.programs.len());
                for p in &f.programs {
                    out.extend(p.name);
                    out.push(u8::from(p.auto));
                    u32s(out, p.commands.len());
                    for c in &p.commands {
                        out.extend(c.wait.to_le_bytes());
                        let (code, a, b, cc, d) = match c.op {
                            Op::Wait => (0u8, 0, 0, 0, 0),
                            Op::Window {
                                start,
                                end,
                                period,
                                window,
                            } => (1, start, end, period, window),
                            Op::Launch(g) => (2, u32::from(g), 0, 0, 0),
                            Op::Start(s) => (3, u32::from(s), 0, 0, 0),
                            Op::Sound(w) => (4, w, 0, 0, 0),
                        };
                        out.push(code);
                        for v in [a, b, cc, d] {
                            out.extend(v.to_le_bytes());
                        }
                    }
                }
            }
        }
        Ok(())
    }
    /// Decode the audio section; with `lazy`, waves are skipped and their
    /// extents (offset, length, fingerprint) returned instead.
    #[allow(clippy::type_complexity)]
    pub(crate) fn decode(
        input: &mut dyn super::Input,
        lazy: bool,
        generators: impl Fn(u16, [u8; 4]) -> Option<usize>,
    ) -> Result<(Self, BTreeMap<u32, (u64, u32, u64)>), String> {
        let mut extents = BTreeMap::new();
        let mut out = Self::default();
        let u32v = |b: Vec<u8>| u32::from_le_bytes(b.try_into().unwrap());
        let waves = u32v(input.take(4)?);
        if waves > 4096 {
            return Err("too many weather waves".into());
        }
        for _ in 0..waves {
            let id = u32v(input.take(4)?);
            let len = u32v(input.take(4)?) as usize;
            if len > MAX_WAVE_BYTES {
                return Err("weather wave too large".into());
            }
            let fingerprint = u64::from_le_bytes(input.take(8)?.try_into().unwrap());
            let duplicate = if lazy {
                let offset = input.skip(len)?;
                extents
                    .insert(id, (offset, len as u32, fingerprint))
                    .is_some()
            } else {
                let bytes = input.take(len)?;
                if world_core::area::fingerprint(&bytes) != fingerprint {
                    return Err("weather wave fingerprint mismatch".into());
                }
                out.waves.insert(id, bytes).is_some()
            };
            if duplicate {
                return Err("duplicate weather wave".into());
            }
        }
        let mut take = |n: usize| input.take(n);
        let areas = u32v(take(4)?);
        if areas > 1000 {
            return Err("too many weather audio areas".into());
        }
        for _ in 0..areas {
            let area = u16::from_le_bytes(take(2)?.try_into().unwrap());
            let count = u32v(take(4)?);
            if count > 40 {
                return Err("too many weather audio folders".into());
            }
            let mut folders = BTreeMap::new();
            for _ in 0..count {
                let tag: [u8; 4] = take(4)?.try_into().unwrap();
                let mut f = FolderAudio {
                    has_indoor: take(1)?[0] != 0,
                    ..Default::default()
                };
                let n = u32v(take(4)?);
                if n > 64 {
                    return Err("too many weather ambient sounds".into());
                }
                for _ in 0..n {
                    let label: [u8; 4] = take(4)?.try_into().unwrap();
                    let wave = u32v(take(4)?);
                    let indoor = take(1)?[0] != 0;
                    f.ambient.push(Ambient {
                        label,
                        wave,
                        indoor,
                    });
                }
                let n = u32v(take(4)?);
                if n > 64 {
                    return Err("too many weather programs".into());
                }
                for _ in 0..n {
                    let name: [u8; 4] = take(4)?.try_into().unwrap();
                    let auto = take(1)?[0] != 0;
                    let m = u32v(take(4)?);
                    if m > 64 {
                        return Err("weather program too long".into());
                    }
                    let mut commands = Vec::new();
                    for _ in 0..m {
                        let wait = u16::from_le_bytes(take(2)?.try_into().unwrap());
                        let code = take(1)?[0];
                        let v: Vec<u32> = (0..4)
                            .map(|_| take(4).map(u32v))
                            .collect::<Result<_, _>>()?;
                        let small = |x: u32| u16::try_from(x).map_err(|_| "weather program index");
                        let op = match code {
                            0 => Op::Wait,
                            1 => Op::Window {
                                start: v[0],
                                end: v[1],
                                period: v[2],
                                window: v[3],
                            },
                            2 => Op::Launch(small(v[0])?),
                            3 => Op::Start(small(v[0])?),
                            4 => Op::Sound(v[0]),
                            _ => return Err("unknown weather program op".into()),
                        };
                        commands.push(Command { op, wait });
                    }
                    f.programs.push(Program {
                        name,
                        auto,
                        commands,
                    });
                }
                f.validate(generators(area, tag).unwrap_or(0))?;
                if folders.insert(tag, f).is_some() {
                    return Err("duplicate weather audio folder".into());
                }
            }
            if out.folders.insert(area, folders).is_some() {
                return Err("duplicate weather audio area".into());
            }
        }
        Ok((out, extents))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn a(label: &[u8; 4], wave: u32, indoor: bool) -> Ambient {
        Ambient {
            label: *label,
            wave,
            indoor,
        }
    }
    const H: u32 = 216_000;
    #[test]
    fn weather_ambient_selection_follows_the_client_time_label_rule() {
        // Owned Jugner suny order: 1800 then 0600, plus an indoor 0000.
        let suny = [
            a(b"1800", 1007, false),
            a(b"0600", 1005, false),
            a(b"0000", 1056, true),
        ];
        assert_eq!(select_ambient(&suny, 10 * H, false, true), Some(1005));
        assert_eq!(select_ambient(&suny, 19 * H, false, true), Some(1007));
        assert_eq!(select_ambient(&suny, 23 * H, false, true), Some(1007));
        // Strictly earlier only: at exactly 18:00 the 06:00 loop still plays.
        assert_eq!(select_ambient(&suny, 18 * H, false, true), Some(1005));
        // Before every label: the last eligible descriptor in source order.
        assert_eq!(select_ambient(&suny, 3 * H, false, true), Some(1005));
        // Indoors only the indo folder's descriptor plays.
        assert_eq!(select_ambient(&suny, 10 * H, true, true), Some(1056));
        // Rain plays one loop all day.
        let rain = [a(b"0000", 1042, false), a(b"0000", 1045, true)];
        assert_eq!(select_ambient(&rain, 0, false, true), Some(1042));
        assert_eq!(select_ambient(&rain, 12 * H, false, true), Some(1042));
        // Non-time names (wave-named descriptors) are never ambient loops.
        assert_eq!(label_time(*b"2020"), None);
        assert_eq!(label_time(*b"2201"), None);
        assert_eq!(label_time(*b"1960"), None);
        assert_eq!(label_time(*b"1959"), Some(19 * H + 59 * 3600));
        assert_eq!(
            select_ambient(&[a(b"2020", 2020, false)], H, false, false),
            None
        );
    }
    fn thunder() -> FolderAudio {
        FolderAudio {
            programs: vec![
                Program {
                    name: *b"s000",
                    auto: true,
                    commands: vec![
                        Command {
                            op: Op::Wait,
                            wait: 0,
                        },
                        Command {
                            op: Op::Window {
                                start: 9 * H,
                                end: 15 * H,
                                period: 108_000,
                                window: 3_600,
                            },
                            wait: 0,
                        },
                        Command {
                            op: Op::Launch(0),
                            wait: 10,
                        },
                        Command {
                            op: Op::Launch(1),
                            wait: 40,
                        },
                        Command {
                            op: Op::Start(1),
                            wait: 0,
                        },
                        Command {
                            op: Op::Wait,
                            wait: 0,
                        },
                    ],
                },
                Program {
                    name: *b"test",
                    auto: false,
                    commands: vec![
                        Command {
                            op: Op::Wait,
                            wait: 0,
                        },
                        Command {
                            op: Op::Sound(2269),
                            wait: 0,
                        },
                        Command {
                            op: Op::Wait,
                            wait: 0,
                        },
                    ],
                },
            ],
            ..Default::default()
        }
    }
    fn run(start: u32, ticks: u32) -> Vec<(u32, Action)> {
        let folder = thunder();
        folder.validate(2).unwrap();
        let mut s = Scheduler::start(&folder);
        let mut out = Vec::new();
        for t in 0..ticks {
            let mut actions = Vec::new();
            s.tick(&folder, start + t * UNITS_PER_TICK, &mut actions);
            out.extend(actions.into_iter().map(|a| (t, a)));
        }
        out
    }
    #[test]
    fn weather_thunder_scheduler_is_deterministic_and_follows_its_window() {
        // Inside the window at the start of a period: strike, flash, thunder.
        let at = run(9 * H, 10);
        assert_eq!(
            at,
            vec![
                (0, Action::Launch(0)),
                (1, Action::Launch(1)),
                (2, Action::Sound(2269))
            ]
        );
        // One strike per 30-minute period (4,320 ticks), aligned to the window.
        let hour = run(9 * H, 2 * 108_000 / UNITS_PER_TICK);
        assert_eq!(
            hour.iter()
                .filter(|(_, a)| *a == Action::Sound(2269))
                .count(),
            2
        );
        assert_eq!(
            hour,
            run(9 * H, 2 * 108_000 / UNITS_PER_TICK),
            "same start, same strikes"
        );
        // Outside the window: nothing until it opens.
        assert!(run(16 * H, 1000).is_empty());
        let before = run(9 * H - 100 * UNITS_PER_TICK, 110);
        assert_eq!(before.first(), Some(&(100, Action::Launch(0))));
        // Late in a period (past the 1-minute window): wait for the next one.
        let late = run(9 * H + 5_000, 4_400);
        assert_eq!(
            late.first().map(|(t, _)| *t),
            Some((108_000 - 5_000) / UNITS_PER_TICK)
        );
    }
    #[test]
    fn weather_audio_round_trips_and_rejects_damage() {
        let audio = Audio {
            waves: BTreeMap::from([(2269, vec![1, 2, 3])]),
            folders: BTreeMap::from([(24, BTreeMap::from([(*b"thdr", thunder())]))]),
        };
        let mut bytes = Vec::new();
        audio.encode(&mut bytes).unwrap();
        let decode = |bytes: &[u8], generators: usize| {
            let mut input = super::super::SliceInput { body: bytes, at: 0 };
            Audio::decode(&mut input, false, |_, _| Some(generators)).map(|(a, _)| (a, input.at))
        };
        assert_eq!(decode(&bytes, 2).unwrap(), (audio, bytes.len()));
        assert!(decode(&bytes, 1).is_err(), "absent generator");
        assert!(decode(&bytes[..bytes.len() - 1], 2).is_err());
        let mut damaged = bytes.clone();
        damaged[30] ^= 1;
        assert!(decode(&damaged, 2).is_err(), "wave fingerprint");
    }
}
