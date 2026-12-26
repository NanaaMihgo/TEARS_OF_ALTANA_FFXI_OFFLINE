//! A synthesis shown on the player: the kneel, the crystal's effect, the
//! result's effect and the stand.
//!
//! The original runs a synthesis over time: the body kneels, the crystal
//! effect's work scheduler (`frst`) runs through, the result's scheduler
//! follows, and the body stands. The parts come from an owned install
//! (`asset_cache::action_effects::synthesis`, `asset_cache::body_shows`).
//!
//! The client's result scheduler is picked by the result the server sent
//! with the start (`ednn` success, `edmm` break, `edxx` high quality). When
//! the synthesis is interrupted during the work, the client stops `frst`
//! and starts `stcr`, which ends the work's effects; the body stands. The
//! result's
//! message reaches the client from the server after the show has ended
//! (the client reports the end; LandSandBoat sends the result on its own
//! timer): [`SynthShow::result_shown_at`] is when the log shows it.
//!
//! ENGINE: the host resolves a synthesis at once, so the show follows the
//! result instead of leading to it, and the log holds the result's lines
//! until the result scheduler has run (`PlayState::hold_synthesis_result`);
//! a new synthesis replaces a show still running, and moving ends it (the
//! original's server keeps the body kneeling). The work scheduler starts
//! so that its own request for the crafting clip (20 ticks in) falls where
//! the kneel ends.
use asset_cache::action_effects::synthesis::{self, Stage};
use asset_cache::body_shows::{Show as BodyShow, CRAFT_CLIP_DELAY};

/// A synthesis the host has just resolved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Request {
    /// The crystal's element (`world_core::crafting::element`).
    pub element: u8,
    /// The result's scheduler (never [`Stage::Work`]).
    pub result: Stage,
}
impl Request {
    /// The request of a synthesis's log lines, `None` when they hold no
    /// result.
    pub fn of<'a>(
        crystal: u16,
        pushed: impl Iterator<Item = &'a world_core::battle::Kind>,
    ) -> Option<Self> {
        use world_core::battle::Kind;
        let element = world_core::crafting::element(crystal)?;
        let mut result = None;
        for kind in pushed {
            result = match kind {
                Kind::SynthesisFailed => Some(Stage::Failure),
                Kind::Synthesized { quality, .. } | Kind::Desynthesized { quality, .. } => {
                    Some(if *quality > 0 {
                        Stage::HighQuality
                    } else {
                        Stage::Success
                    })
                }
                _ => continue,
            };
            break;
        }
        Some(Self {
            element,
            result: result?,
        })
    }
}

/// The lengths of a show's parts in ticks. `None`: the part is not
/// available (no cache) and is left out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Times {
    /// The kneel before the crafting clip, and the stand (the body cache).
    pub body: Option<(u16, u16)>,
    /// The work scheduler and the result scheduler (the effect cache).
    pub effects: Option<(u16, u16)>,
}

/// ENGINE: a synthesis is quicker than the original's (about ten seconds of
/// work): the longest the work and the result run before the body stands
/// and the result shows. The result's effect still plays to its end.
const QUICK_WORK: u16 = 120;
const QUICK_RESULT: u16 = 80;

/// ENGINE: how long a body without the crystal effects crafts.
const BODY_ONLY_WORK: u16 = 120;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SynthShow {
    effect: u8,
    result: Stage,
    started: u64,
    times: Times,
    work_cued: bool,
    result_cued: bool,
}

impl SynthShow {
    /// A show starting at host tick `now`; `None` when nothing of it can be
    /// shown.
    pub fn new(request: Request, now: u64, times: Times) -> Option<Self> {
        if times.body.is_none() && times.effects.is_none() {
            return None;
        }
        Some(Self {
            effect: synthesis::effect(request.element)?,
            result: request.result,
            started: now,
            times: Times {
                effects: times
                    .effects
                    .map(|(work, end)| (work.min(QUICK_WORK), end.min(QUICK_RESULT))),
                ..times
            },
            work_cued: false,
            result_cued: false,
        })
    }
    fn work_at(&self) -> u64 {
        u64::from(
            self.times
                .body
                .map_or(0, |(kneel, _)| kneel.saturating_sub(CRAFT_CLIP_DELAY)),
        )
    }
    fn result_at(&self) -> u64 {
        self.work_at() + u64::from(self.times.effects.map_or(BODY_ONLY_WORK, |(work, _)| work))
    }
    fn rise_at(&self) -> u64 {
        self.result_at() + u64::from(self.times.effects.map_or(0, |(_, result)| result))
    }
    fn end(&self) -> u64 {
        self.rise_at() + u64::from(self.times.body.map_or(0, |(_, rise)| rise))
    }
    fn elapsed(&self, now: u64) -> Option<u64> {
        now.checked_sub(self.started)
    }
    /// The show is over (or the clock went back under it).
    pub fn done(&self, now: u64) -> bool {
        self.elapsed(now).is_none_or(|t| t >= self.end())
    }
    /// The host tick from which the result's message shows: when the
    /// result scheduler has run and the body stands.
    pub fn result_shown_at(&self) -> u64 {
        self.started + self.rise_at()
    }
    /// The result is due and not yet cued: the work's effects end now.
    pub fn work_over(&self, now: u64) -> bool {
        !self.result_cued && self.elapsed(now).is_some_and(|t| t >= self.result_at())
    }
    /// The effect entries (`synthesis::action`) due at `now`, each once.
    pub fn cues(&mut self, now: u64) -> Vec<u16> {
        let (Some(t), Some(_)) = (self.elapsed(now), self.times.effects) else {
            return Vec::new();
        };
        let mut due = Vec::new();
        if !self.work_cued && t >= self.work_at() {
            self.work_cued = true;
            due.extend(synthesis::action(self.effect, Stage::Work));
        }
        if !self.result_cued && t >= self.result_at() {
            self.result_cued = true;
            due.extend(synthesis::action(self.effect, self.result));
        }
        due
    }
    /// The body's routine and the ticks into it at `now`.
    pub fn body(&self, now: u64) -> Option<(BodyShow, f32)> {
        let t = self.elapsed(now)?;
        self.times.body?;
        if t < self.rise_at() {
            Some((BodyShow::Craft, t as f32))
        } else if t < self.end() {
            Some((BodyShow::Rise, (t - self.rise_at()) as f32))
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use world_core::battle::Kind;

    fn request(result: Stage) -> Request {
        Request { element: 0, result }
    }

    #[test]
    fn a_request_takes_the_crystal_and_the_result_line() {
        let fire = 4096;
        let made = [Kind::Synthesized {
            item: 1,
            count: 1,
            quality: 0,
        }];
        assert_eq!(
            Request::of(fire, made.iter()),
            Some(request(Stage::Success))
        );
        let fine = [Kind::Desynthesized {
            item: 1,
            count: 1,
            quality: 2,
        }];
        assert_eq!(
            Request::of(fire, fine.iter()),
            Some(request(Stage::HighQuality))
        );
        assert_eq!(
            Request::of(fire, [Kind::SynthesisFailed].iter()),
            Some(request(Stage::Failure))
        );
        // A cancelled synthesis pushes no result; an item that is no
        // crystal has no effect.
        assert_eq!(Request::of(fire, [].iter()), None);
        assert_eq!(Request::of(1, made.iter()), None);
    }

    #[test]
    fn the_show_kneels_works_shows_the_result_and_stands() {
        let times = Times {
            body: Some((52, 56)),
            effects: Some((630, 200)),
        };
        let mut show = SynthShow::new(request(Stage::HighQuality), 1000, times).unwrap();
        // Fire is the third crystal effect.
        let work = synthesis::action(2, Stage::Work).unwrap();
        let result = synthesis::action(2, Stage::HighQuality).unwrap();
        assert_eq!(show.cues(1000), Vec::<u16>::new());
        assert_eq!(show.body(1000), Some((BodyShow::Craft, 0.)));
        // The work starts 20 ticks before the kneel ends, once.
        assert_eq!(show.cues(1031), Vec::<u16>::new());
        assert_eq!(show.cues(1032), vec![work]);
        assert_eq!(show.cues(1033), Vec::<u16>::new());
        // The result follows the shortened work; the body stands soon after.
        assert_eq!(show.cues(1151), Vec::<u16>::new());
        assert!(!show.work_over(1151) && show.work_over(1152));
        assert_eq!(show.cues(1152), vec![result]);
        assert_eq!(show.body(1231), Some((BodyShow::Craft, 231.)));
        assert_eq!(show.body(1232), Some((BodyShow::Rise, 0.)));
        assert!(!show.done(1287));
        assert!(show.done(1288));
        assert_eq!(show.body(1288), None);
        // A clock that went back ends the show.
        assert!(show.done(999));
        assert_eq!(show.body(999), None);
    }

    #[test]
    fn the_result_shows_when_the_body_stands() {
        let show = SynthShow::new(
            request(Stage::HighQuality),
            1000,
            Times {
                body: Some((52, 56)),
                effects: Some((630, 200)),
            },
        )
        .unwrap();
        // 32 ticks to the work, 630 of work, 200 of the result.
        assert_eq!(show.result_shown_at(), 1232);
        assert_eq!(show.body(1232), Some((BodyShow::Rise, 0.)));
        let fx = SynthShow::new(
            request(Stage::Failure),
            0,
            Times {
                body: None,
                effects: Some((630, 100)),
            },
        )
        .unwrap();
        assert_eq!(fx.result_shown_at(), 200);
    }

    #[test]
    fn a_show_plays_the_parts_it_has() {
        // Effects alone start at once and leave the body alone.
        let mut fx = SynthShow::new(
            request(Stage::Failure),
            0,
            Times {
                body: None,
                effects: Some((630, 100)),
            },
        )
        .unwrap();
        assert_eq!(fx.cues(0).len(), 1);
        assert_eq!(fx.body(10), None);
        assert!(fx.done(200));
        // A body alone crafts for the engine's window and cues nothing.
        let mut body = SynthShow::new(
            request(Stage::Success),
            0,
            Times {
                body: Some((52, 56)),
                effects: None,
            },
        )
        .unwrap();
        assert!(body.cues(500).is_empty());
        assert_eq!(body.body(151), Some((BodyShow::Craft, 151.)));
        assert_eq!(body.body(152), Some((BodyShow::Rise, 0.)));
        assert!(body.done(208));
        assert!(SynthShow::new(request(Stage::Success), 0, Times::default()).is_none());
    }
}
