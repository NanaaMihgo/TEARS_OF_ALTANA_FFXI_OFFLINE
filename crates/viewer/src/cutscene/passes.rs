//! Event manager passes of one drawn frame (re691).
//!
//! The native client measures each frame's elapsed time in whole 60 Hz
//! ticks, at most 20, and runs one event/motion pass with it
//! (SPEC-gameplay-feel, SPEC-motion-blend §0). The strict named host here
//! is engine-authored: it admits at most [`MAX_PASS_TICKS`] between two
//! consecutive manager passes, so a pass that arrives later than that means
//! a pass was skipped (a step without its service) or the clock regressed.
//!
//! A long frame (a loading hitch, or a slow display) is therefore never
//! handed to the strict host as one jump. It is run as consecutive passes
//! of exactly one fixed-step tick, the pass the certification harness runs
//! on every frame, so the history stays continuous and the event plays as
//! it does at a fixed step. Like the native elapsed value, one frame
//! advances at most [`MAX_FRAME_TICKS`]. A frame within the bound is one
//! pass with its own delta, unchanged.
use std::collections::VecDeque;

/// The most ticks one strict manager pass may follow the previous one by.
pub(crate) const MAX_PASS_TICKS: f32 = 4.;
/// The most ticks one frame advances (the native elapsed cap; the event VM
/// clamps a step to the same value).
pub(crate) const MAX_FRAME_TICKS: f32 = 20.;
/// The fixed-step pass, the certification harness's frame time.
pub(crate) const FIXED_PASS: f32 = 1. / 60.;
/// Below this a split frame's remainder is float noise, not a tick fraction.
const REMAINDER_EPSILON: f32 = 1e-3;

/// The pass deltas (in seconds) that make up a frame of `dt` seconds.
pub(crate) fn frame_passes(dt: f32) -> Vec<f32> {
    let ticks = dt * engine::event::TICKS_PER_SECOND;
    // Not finite, not positive or within the bound: one pass, exactly as
    // before (the VM treats a non-positive or non-finite step as zero).
    if !ticks.is_finite() || ticks <= MAX_PASS_TICKS {
        return vec![dt];
    }
    let ticks = ticks.min(MAX_FRAME_TICKS);
    let whole = (ticks + REMAINDER_EPSILON).floor();
    let mut passes = vec![FIXED_PASS; whole as usize];
    let remainder = ticks - whole;
    if remainder > REMAINDER_EPSILON {
        passes.push(remainder / engine::event::TICKS_PER_SECOND);
    }
    passes
}

/// The check a strict manager pass makes on its clock history: the delta
/// since the previous pass, refused when the clock regressed or skipped.
pub(crate) fn pass_delta(previous: f32, now: f32) -> Result<f32, String> {
    let delta = now - previous;
    if !delta.is_finite() || !(0. ..=MAX_PASS_TICKS).contains(&delta) {
        return Err("Strict event manager lacks continuous body clock history".into());
    }
    Ok(delta)
}

/// A frame's passes beyond its first, run with the frame's manager service.
/// The frame's step runs its first pass; the service then services it and
/// steps and services each queued pass in order.
#[derive(Default)]
pub(crate) struct PassQueue {
    pending: VecDeque<f32>,
}

impl PassQueue {
    /// The pass the frame's step runs now, if any. When earlier passes are
    /// still queued (a step with no service since), the whole frame queues
    /// behind them so passes never run out of order.
    pub(crate) fn frame(&mut self, dt: f32) -> Option<f32> {
        let mut passes = frame_passes(dt).into_iter();
        if self.pending.is_empty() {
            let first = passes.next();
            self.pending.extend(passes);
            first
        } else {
            self.pending.extend(passes);
            None
        }
    }
    /// The next queued pass of this frame.
    pub(crate) fn next(&mut self) -> Option<f32> {
        self.pending.pop_front()
    }
    pub(crate) fn is_empty(&self) -> bool {
        self.pending.is_empty()
    }
    /// re695 skip: queue `n` fixed-step passes (the certification pass).
    pub(crate) fn fill_fixed(&mut self, n: usize) {
        self.pending.extend(std::iter::repeat_n(FIXED_PASS, n));
    }
    /// re695 skip: drop the passes still queued (the batch stopped).
    pub(crate) fn clear(&mut self) {
        self.pending.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine::event::{
        Actor, CameraView, NamedTaskAction, NamedTaskReply, Player, Setup, ZoneData,
    };
    use formats::event::{script, text, OWNER_ACTOR, PLAYER_ACTOR};
    use glam::Vec3;
    use std::{collections::BTreeMap, sync::Arc};

    const NPC: u32 = 0x010e_6001;

    #[test]
    fn frames_within_the_bound_are_one_unchanged_pass() {
        for dt in [FIXED_PASS, 1. / 30., 1. / 15., 0., -1., f32::NAN] {
            let passes = frame_passes(dt);
            assert_eq!(passes.len(), 1);
            assert!(passes[0] == dt || (dt.is_nan() && passes[0].is_nan()));
        }
    }

    #[test]
    fn long_frames_split_into_fixed_ticks_capped_at_the_native_elapsed() {
        assert_eq!(frame_passes(0.1), vec![FIXED_PASS; 6]);
        assert_eq!(frame_passes(0.25), vec![FIXED_PASS; 15]);
        // A 2 s stall advances the native cap, as one VM step would.
        assert_eq!(frame_passes(2.), vec![FIXED_PASS; 20]);
        assert_eq!(frame_passes(f32::INFINITY), vec![f32::INFINITY]);
        let odd = frame_passes(5.5 / 60.);
        assert_eq!(odd.len(), 6);
        assert!(odd[..5].iter().all(|p| *p == FIXED_PASS));
        assert!((odd[5] * 60. - 0.5).abs() < 1e-4);
        for dt in [0.07, 0.1, 0.25, 0.33, 2.] {
            let ticks: f32 = frame_passes(dt).iter().map(|p| p * 60.).sum();
            assert!((ticks - (dt * 60.).min(MAX_FRAME_TICKS)).abs() < 1e-3);
        }
    }

    #[test]
    fn queue_keeps_pass_order_across_an_unserviced_step() {
        let mut q = PassQueue::default();
        assert_eq!(q.frame(FIXED_PASS), Some(FIXED_PASS));
        assert!(q.is_empty());
        assert_eq!(q.frame(0.1), Some(FIXED_PASS));
        // A second step before the service queues behind the first frame.
        assert_eq!(q.frame(2. / 60.), None);
        let rest: Vec<_> = std::iter::from_fn(|| q.next()).collect();
        assert_eq!(rest.len(), 6);
        assert_eq!(rest[5], 2. / 60.);
    }

    #[test]
    fn history_check_admits_continuous_passes_and_refuses_skips_and_regression() {
        assert_eq!(pass_delta(10., 10.), Ok(0.));
        assert_eq!(pass_delta(10., 14.), Ok(4.));
        let refused = "Strict event manager lacks continuous body clock history";
        // A frame handed over whole (the re690 refusal), a skipped pass and a
        // regressed or invalid clock are all genuine discontinuities.
        assert_eq!(pass_delta(10., 16.).unwrap_err(), refused);
        assert_eq!(pass_delta(10., 9.).unwrap_err(), refused);
        assert_eq!(pass_delta(10., f32::NAN).unwrap_err(), refused);
    }

    /// A strict event: load-start `poi1`, wait 7 ticks, wait for `poi1` to
    /// finish, start `tlk0`, wait 13 ticks and end.
    fn strict_event() -> Player {
        let named = |op: u8, name: &[u8; 4]| {
            let mut c = vec![op];
            c.extend(OWNER_ACTOR.to_le_bytes());
            c.extend(OWNER_ACTOR.to_le_bytes());
            c.extend(name);
            c
        };
        // Constants: the load-start file, then the two wait lengths.
        let wait = |constant: u16| {
            let mut c = vec![0x1c];
            c.extend((0x8000 | constant).to_le_bytes());
            c
        };
        let mut code = vec![0, 0x5b];
        code.extend(0x8000u16.to_le_bytes());
        code.extend(OWNER_ACTOR.to_le_bytes());
        code.extend(OWNER_ACTOR.to_le_bytes());
        code.extend(*b"poi1");
        code.extend(wait(1));
        code.extend(named(0x53, b"poi1"));
        code.extend(named(0x2c, b"tlk0"));
        code.extend(wait(2));
        code.push(0);
        let data = ZoneData {
            zone: 230,
            script: Arc::new(script::ScriptFile {
                blocks: vec![script::Block {
                    actor: NPC,
                    entries: vec![
                        script::Entry {
                            offset: 0,
                            id: 0xffff,
                        },
                        script::Entry { offset: 1, id: 503 },
                    ],
                    constants: vec![360, 7, 13],
                    code,
                }],
            }),
            messages: Arc::new(text::MessageFile::from_strings(vec![])),
            effects: Arc::new(BTreeMap::new()),
            items: Arc::new(BTreeMap::new()),
        };
        let actor = |id, name: &str| Actor {
            id,
            name: name.into(),
            position: Vec3::ZERO,
            heading: 0.,
            spawned: false,
        };
        let setup = Setup {
            player: actor(PLAYER_ACTOR, "Player"),
            female: false,
            actors: vec![actor(NPC, "Actual")],
            camera: CameraView {
                eye: Vec3::new(0., 2., -5.),
                target: Vec3::ZERO,
                fov: 0.8,
                roll: 0.,
            },
            params: [0; 8],
        };
        Player::start_strict_with_warp_ground(data, 503, setup, &|_, _, _| Some(0.)).unwrap()
    }

    /// A strict manager host on the event clock: the history check of the
    /// real host, and a named program that stays active for 30 ticks.
    #[derive(Default)]
    struct Host {
        clock: f32,
        started: BTreeMap<[u8; 4], f32>,
        log: Vec<(u32, String, NamedTaskReply)>,
    }

    impl Host {
        fn service(&mut self, player: &mut Player) -> Result<(), String> {
            pass_delta(self.clock, player.clock())?;
            let time = player.clock();
            for request in player.take_named_tasks(|_| true) {
                let reply = match request.action {
                    NamedTaskAction::Start | NamedTaskAction::LoadStart { .. } => {
                        self.started.insert(request.name, time);
                        NamedTaskReply::Ready
                    }
                    NamedTaskAction::Query => {
                        if self
                            .started
                            .get(&request.name)
                            .is_some_and(|s| time < s + 30.)
                        {
                            NamedTaskReply::Busy
                        } else {
                            NamedTaskReply::Ready
                        }
                    }
                    NamedTaskAction::Stop => NamedTaskReply::Ready,
                };
                self.log.push((
                    time.round() as u32,
                    format!(
                        "{:?} {}",
                        request.action,
                        String::from_utf8_lossy(&request.name)
                    ),
                    reply.clone(),
                ));
                player.reply_named_task(&request, reply)?;
            }
            self.clock = time;
            Ok(())
        }
    }

    /// Drive a strict event by frames the way `Cutscene` does: the step runs
    /// the frame's first pass, the service services it and then steps and
    /// services the rest.
    fn drive(frames: impl Iterator<Item = f32>) -> (Player, Host, u32) {
        let mut player = strict_event();
        let mut host = Host::default();
        let mut queue = PassQueue::default();
        let mut count = 0;
        for dt in frames {
            if player.finished() {
                break;
            }
            count += 1;
            if let Some(pass) = queue.frame(dt) {
                player.step(pass, &|_| Some(0.));
            }
            if let Err(error) = host.service(&mut player) {
                player.refuse_named_tasks(error);
            }
            while let Some(pass) = queue.next() {
                player.step(pass, &|_| Some(0.));
                if let Err(error) = host.service(&mut player) {
                    player.refuse_named_tasks(error);
                }
            }
        }
        (player, host, count)
    }

    #[test]
    fn strict_event_with_irregular_long_frames_completes_like_the_fixed_step() {
        let (fixed, fixed_host, fixed_frames) = drive(std::iter::repeat_n(FIXED_PASS, 1000));
        assert!(fixed.completed(), "{:?}", fixed.named_task_failure());
        assert!(fixed_frames > 40, "{fixed_frames} {:?}", fixed_host.log);
        let irregular = [0.1, 0.25, FIXED_PASS, 2., 0.1, 0.25];
        let (player, host, frames) = drive(irregular.into_iter().cycle().take(1000));
        assert!(player.completed(), "{:?}", player.named_task_failure());
        assert!(frames < fixed_frames);
        assert_eq!(host.log, fixed_host.log);
        assert_eq!(player.executed, fixed.executed);
        assert_eq!(player.clock(), fixed.clock());
        assert!(host.log.iter().any(|l| l.2 == NamedTaskReply::Busy));
    }

    #[test]
    fn strict_event_handed_a_long_frame_whole_is_refused_by_the_history_check() {
        // The re690 failure: a 0.1 s frame stepped as one 6-tick pass.
        let mut player = strict_event();
        let mut host = Host::default();
        player.step(FIXED_PASS, &|_| Some(0.));
        host.service(&mut player).unwrap();
        player.step(0.1, &|_| Some(0.));
        let error = host.service(&mut player).unwrap_err();
        assert!(error.contains("continuous body clock history"));
        // A skipped service (two steps, one pass) is a discontinuity too.
        let mut player = strict_event();
        let mut host = Host::default();
        for _ in 0..3 {
            player.step(2. / 60., &|_| Some(0.));
        }
        assert!(host.service(&mut player).is_err());
    }
}
