//! re880: the drawn player between host ticks.
//!
//! The world host runs on its own thread at a fixed 60 Hz
//! (`world_host::transport::Scheduler`), and every frame the viewer reads
//! the state the host has reached by then. Drawn directly, the player then
//! moves by 0, 1, 2 or 3 whole ticks per frame depending on how the two
//! clocks beat (measured in re880: at 5 units/s the drawn speed alternated
//! between 3.5 and 6.6 units/s frame to frame, and the follow camera,
//! chasing those steps, inherited the stutter).
//!
//! Here the viewer estimates when each tick happened on its own clock and
//! draws the player where it was one tick ago, interpolated between the
//! two ticks around that moment. Ticks are numbered by the world clock the
//! host advances once per tick; each tick's wall time is estimated from the
//! earliest recent frame that saw one (frames see a tick at or after it
//! happens, so the earliest sighting is the best estimate), eased so a
//! changed estimate never moves the drawn moment in one frame, and a host
//! that restarts its tick phase (a command resets its scheduler) is
//! followed within a window. Presentation only: nothing here reaches the
//! host, a save or a checkpoint.
//!
//! re891: the other actors the host moves (field monsters, town residents,
//! companions) are drawn the same way, each on its own track against the
//! same tick clock, so they glide at any frame rate instead of stepping
//! once per host tick.
use glam::Vec3;
use std::collections::VecDeque;

/// Seconds per host tick.
pub const TICK: f64 = 1. / 60.;
/// The drawn moment trails the newest tick by this many ticks, so the tick
/// after it has normally arrived (no extrapolation).
pub const DELAY_TICKS: f64 = 1.;
/// The phase estimate is the earliest sighting over this many ticks ...
pub const PHASE_WINDOW: u64 = 30;
/// ... approached by this fraction per tick, so a changed estimate moves
/// the drawn moment gradually rather than in one frame.
pub const PHASE_EASE: f64 = 0.1;
/// A tick seen this many ticks off the estimate restarts it (a pause, a
/// load, a scheduler restart).
pub const PHASE_RESET_TICKS: f64 = 4.;
/// A tick count jump beyond this restarts the history (a pause, a restore).
pub const MAX_TICK_GAP: u64 = 30;
/// A move faster than this per tick is a placement (warp, zone line,
/// recovery), drawn at once.
pub const PLACEMENT_PER_TICK: f32 = 2.;
/// Ticks of history kept.
const HISTORY: usize = 8;

/// re891: the actor key of companion seat `member` (above every world NPC
/// id, which are zone-packed `0x01zzz...` values).
pub fn companion_key(member: world_core::party::Member) -> u32 {
    0xffff_ff00 | member as u32
}

/// The host tick clock as seen from the viewer's frames.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TickClock {
    /// Estimated wall time of tick 0 (seconds), eased.
    offset: Option<f64>,
    /// Recent sightings: (tick, wall time of first sight − tick · TICK).
    sightings: VecDeque<(u64, f64)>,
    last: Option<u64>,
}
impl TickClock {
    /// Note that the host has reached `tick` by wall time `now` (seconds).
    /// Returns whether the history must restart.
    pub fn observe(&mut self, tick: u64, now: f64) -> bool {
        if !now.is_finite() {
            return false;
        }
        let sample = now - tick as f64 * TICK;
        let restart = match (self.last, self.offset) {
            (Some(last), Some(offset)) => {
                tick < last
                    || tick - last > MAX_TICK_GAP
                    || (sample - offset).abs() > PHASE_RESET_TICKS * TICK
            }
            _ => true,
        };
        if restart {
            self.offset = Some(sample);
            self.sightings.clear();
            self.sightings.push_back((tick, sample));
            self.last = Some(tick);
            return true;
        }
        let last = self.last.unwrap_or(tick);
        if tick > last {
            // First sight of a new tick: frames see a tick at or after it
            // happens, so the earliest recent sighting is the best phase.
            self.sightings.push_back((tick, sample));
            while self
                .sightings
                .front()
                .is_some_and(|&(t, _)| t + PHASE_WINDOW < tick)
            {
                self.sightings.pop_front();
            }
            let best = self
                .sightings
                .iter()
                .map(|s| s.1)
                .fold(f64::INFINITY, f64::min);
            let offset = self.offset.unwrap_or(best);
            let k = 1. - (1. - PHASE_EASE).powf((tick - last) as f64);
            self.offset = Some(offset + (best - offset) * k);
            self.last = Some(tick);
        }
        false
    }
    /// The tick (fractional) to draw at wall time `now`.
    pub fn drawn_tick(&self, now: f64) -> Option<f64> {
        let offset = self.offset?;
        Some((now - offset) / TICK - DELAY_TICKS)
    }
}

/// One actor's recent tick positions.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Track {
    samples: VecDeque<(u64, Vec3)>,
}
impl Track {
    /// Record where the actor stands at `tick`.
    pub fn push(&mut self, tick: u64, position: Vec3) {
        if !position.is_finite() {
            self.samples.clear();
            return;
        }
        if let Some(&(t, p)) = self.samples.back() {
            let ticks = tick.saturating_sub(t).max(1) as f32;
            if tick < t || p.distance(position) > PLACEMENT_PER_TICK * ticks {
                self.samples.clear();
            } else if tick == t {
                self.samples.pop_back();
            }
        }
        self.samples.push_back((tick, position));
        while self.samples.len() > HISTORY {
            self.samples.pop_front();
        }
    }
    pub fn clear(&mut self) {
        self.samples.clear();
    }
    /// The newest recorded position.
    pub fn newest(&self) -> Option<Vec3> {
        self.samples.back().map(|s| s.1)
    }
    /// The position at fractional tick `at`, interpolated between the two
    /// recorded ticks around it (held at the oldest and newest).
    pub fn at(&self, at: f64) -> Option<Vec3> {
        let (&(t0, p0), &(tn, pn)) = (self.samples.front()?, self.samples.back()?);
        if !at.is_finite() || at >= tn as f64 {
            return Some(pn);
        }
        if at <= t0 as f64 {
            return Some(p0);
        }
        let mut before = (t0, p0);
        for &(t, p) in &self.samples {
            if t as f64 >= at {
                let span = (t - before.0) as f64;
                let k = if span > 0. {
                    ((at - before.0 as f64) / span) as f32
                } else {
                    1.
                };
                return Some(before.1.lerp(p, k.clamp(0., 1.)));
            }
            before = (t, p);
        }
        Some(pn)
    }
}

/// One drawn actor: its track and where it is drawn this frame.
#[derive(Clone, Debug, Default, PartialEq)]
struct Drawn {
    track: Track,
    drawn: Option<Vec3>,
}
impl Drawn {
    fn observe(&mut self, clock: &TickClock, tick: u64, position: Vec3, now: f64) {
        self.track.push(tick, position);
        self.drawn = clock
            .drawn_tick(now)
            .and_then(|t| self.track.at(t))
            .or(Some(position));
    }
    /// The interpolated position, unless the host has since placed the
    /// actor elsewhere (then the host's).
    fn position(&self, host: Vec3) -> Vec3 {
        match (self.drawn, self.track.newest()) {
            (Some(drawn), Some(newest))
                if newest.distance(host) < 1e-3
                    && drawn.distance(host) < PLACEMENT_PER_TICK * 3. =>
            {
                drawn
            }
            _ => host,
        }
    }
}

/// A pursuer that went over the edge of a cliff in one tick
/// (`world_core::area_motion`), drawn on its way there.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Leap {
    /// Where it stood, less where it stands.
    from: Vec3,
    start: f64,
    seconds: f32,
    offset: Vec3,
}
/// The longest leap drawn as one; a farther move is a placement.
const LEAP_LIMIT: f32 = 80.;
impl Leap {
    fn new(from: Vec3, now: f64) -> Self {
        // Out over the edge, then down ever faster (up as fast).
        let seconds = (from.y.abs() * 2. / 25.).sqrt().clamp(0.3, 1.8);
        Self {
            from,
            start: now,
            seconds,
            offset: from,
        }
    }
    /// Where it is drawn at `now`, off its place; `None` once there.
    fn at(&self, now: f64) -> Option<Vec3> {
        let t = (now - self.start) as f32 / self.seconds;
        (0. ..1.).contains(&t).then(|| {
            let level = self.from * (1. - t);
            // Down it falls; up it rises first and then goes in over the edge.
            let height = if self.from.y > 0. {
                self.from.y * (1. - t * t)
            } else {
                self.from.y * (1. - t) * (1. - t)
            };
            Vec3::new(level.x, height, level.z)
        })
    }
}

/// The drawn player and (re891) the other host-moved actors: the tick
/// clock and one track each.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Presenter {
    clock: TickClock,
    player: Drawn,
    /// re891: by actor key; an actor missing from a frame's list is dropped.
    actors: std::collections::HashMap<u32, Drawn>,
    leaps: std::collections::HashMap<u32, Leap>,
}
impl Presenter {
    /// Feed this frame's host state (`tick`, the player's position) seen at
    /// wall time `now` (seconds); the drawn position follows.
    #[cfg(test)]
    pub fn observe(&mut self, tick: u64, position: Vec3, now: f64) {
        self.observe_all(tick, position, std::iter::empty(), now);
    }
    /// re891: [`Self::observe`] with every other host-moved actor this
    /// frame, as (key, host position).
    pub fn observe_all(
        &mut self,
        tick: u64,
        position: Vec3,
        actors: impl IntoIterator<Item = (u32, Vec3)>,
        now: f64,
    ) {
        if self.clock.observe(tick, now) {
            self.player.track.clear();
            self.actors.clear();
        }
        self.player.observe(&self.clock, tick, position, now);
        let mut seen = std::collections::HashSet::with_capacity(self.actors.len());
        for (key, host) in actors {
            self.actors
                .entry(key)
                .or_default()
                .observe(&self.clock, tick, host, now);
            seen.insert(key);
        }
        self.actors.retain(|key, _| seen.contains(key));
        self.leaps.retain(|key, leap| {
            leap.offset = leap.at(now).unwrap_or(Vec3::ZERO);
            seen.contains(key) && leap.at(now).is_some()
        });
    }
    /// Actor `key`, in a fight, stands at `host` at `now`: a move too far for
    /// one tick is drawn as a leap from where it was seen last.
    pub fn observe_leap(&mut self, key: u32, host: Vec3, now: f64) {
        let Some(last) = self.actors.get(&key).and_then(|a| a.track.newest()) else {
            return;
        };
        let apart = last.distance(host);
        if apart > PLACEMENT_PER_TICK && apart < LEAP_LIMIT && (last.y - host.y).abs() > 1. {
            self.leaps.insert(key, Leap::new(last - host, now));
        }
    }
    /// Where to draw the player whose host position is `host`: the
    /// interpolated position, unless the host has since placed the player
    /// elsewhere (then the host's).
    pub fn position(&self, host: Vec3) -> Vec3 {
        self.player.position(host)
    }
    /// re891: where to draw actor `key` whose host position is `host`, by
    /// the player's rule; the host's for an actor not observed.
    pub fn actor_position(&self, key: u32, host: Vec3) -> Vec3 {
        let at = self.actors.get(&key).map_or(host, |a| a.position(host));
        at + self.leaps.get(&key).map_or(Vec3::ZERO, |l| l.offset)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A host ticking at exactly 60 Hz from `phase` seconds, read by frames
    /// at `hz` with `jitter` seconds of present noise; an actor running at
    /// `speed` along +x. Returns (frame time, drawn x, host x) per frame.
    fn run(hz: f64, phase: f64, jitter: f64, speed: f32, frames: usize) -> Vec<(f64, f32, f32)> {
        let mut p = Presenter::default();
        let mut out = Vec::new();
        let mut seed = 7u64;
        for i in 0..frames {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let noise = ((seed >> 33) as f64 / (1u64 << 31) as f64 - 0.5) * jitter;
            let now = 10. + i as f64 / hz + noise;
            let tick = ((now - phase) / TICK).floor() as u64;
            let host = Vec3::new(speed * tick as f32 / 60., 0., 0.);
            p.observe(tick, host, now);
            out.push((now, p.position(host).x, host.x));
        }
        out
    }

    fn speeds(run: &[(f64, f32, f32)], drawn: bool) -> Vec<f32> {
        run.windows(2)
            .skip(60)
            .map(|w| {
                let (a, b) = if drawn {
                    (w[0].1, w[1].1)
                } else {
                    (w[0].2, w[1].2)
                };
                (b - a) / (w[1].0 - w[0].0) as f32
            })
            .collect()
    }

    #[test]
    fn drawn_speed_is_steady_at_any_frame_rate_where_host_ticks_beat() {
        for hz in [30., 50., 60., 75., 120., 144., 240.] {
            for phase in [0., 0.004, 0.011] {
                let r = run(hz, phase, 0.0015, 5., 900);
                let host = speeds(&r, false);
                let drawn = speeds(&r, true);
                let spread = |v: &[f32]| {
                    let lo = v.iter().cloned().fold(f32::MAX, f32::min);
                    let hi = v.iter().cloned().fold(f32::MIN, f32::max);
                    hi - lo
                };
                // Host positions step by whole ticks (at 144 Hz a frame
                // moves 0 or 1 tick: 0 or 12 units/s); drawn ones stay near
                // the 5 units/s run.
                // (At whole multiples or divisors of 60 Hz the two clocks
                // only beat through jitter.)
                assert!(
                    [30., 60., 120., 240.].contains(&hz) || spread(&host) > 2.,
                    "{hz} Hz host spread {}",
                    spread(&host)
                );
                assert!(
                    drawn.iter().all(|v| (v - 5.).abs() < 1.),
                    "{hz} Hz phase {phase}: drawn speeds {:?}",
                    drawn
                        .iter()
                        .filter(|v| (*v - 5.).abs() >= 1.)
                        .take(10)
                        .collect::<Vec<_>>()
                );
                let mean = drawn.iter().sum::<f32>() / drawn.len() as f32;
                assert!((mean - 5.).abs() < 0.05, "{hz} Hz mean {mean}");
            }
        }
    }

    #[test]
    fn drawn_position_trails_the_host_by_about_one_tick_and_settles_on_it() {
        let r = run(144., 0.003, 0., 5., 400);
        for &(_, drawn, host) in &r[100..] {
            let lag = host - drawn;
            // One tick plus the observation delay: at most two ticks.
            assert!((-1e-4..=2. * 5. / 60. + 1e-3).contains(&lag), "lag {lag}");
        }
        // Standing still: the drawn position reaches the host's exactly.
        let mut p = Presenter::default();
        let at = Vec3::new(3., 1., 4.);
        for i in 0..20 {
            let now = 5. + i as f64 / 144.;
            p.observe((now * 60.) as u64, at, now);
        }
        assert_eq!(p.position(at), at);
    }

    /// re891: every other actor rides the same clock on its own track: a
    /// monster running beside the player glides at any frame rate, one the
    /// host warps is drawn at once, and one gone from the frame is dropped.
    #[test]
    fn actors_are_drawn_between_ticks_at_any_frame_rate() {
        const MONSTER: u32 = 0x0100_0042;
        for hz in [30., 60., 144., 240.] {
            let mut p = Presenter::default();
            let mut last: Option<(f64, f32)> = None;
            for i in 0..(hz as usize * 3) {
                let now = 10. + i as f64 / hz;
                let tick = ((now - 0.004) / TICK).floor() as u64;
                let host = Vec3::new(0., 0., 4. * tick as f32 / 60.);
                p.observe_all(tick, Vec3::ZERO, [(MONSTER, host)], now);
                let z = p.actor_position(MONSTER, host).z;
                assert!(
                    host.z - z <= 2. * 4. / 60. + 1e-3,
                    "{hz}: lag {}",
                    host.z - z
                );
                if let Some((t, before)) = last.filter(|_| i > 60) {
                    let v = (z - before) / (now - t) as f32;
                    assert!((v - 4.).abs() < 1., "{hz} Hz: drawn speed {v}");
                }
                last = Some((now, z));
            }
            // Not observed: the host's own position.
            let other = Vec3::new(7., 0., 7.);
            assert_eq!(p.actor_position(MONSTER + 1, other), other);
        }
        let mut p = Presenter::default();
        for i in 0..10u64 {
            let at = Vec3::new(i as f32 * 0.05, 0., 0.);
            p.observe_all(i, Vec3::ZERO, [(1, at), (2, at)], i as f64 * TICK);
        }
        let warp = Vec3::new(90., 0., 0.);
        p.observe_all(10, Vec3::ZERO, [(1, warp)], 10. * TICK);
        assert_eq!(p.actor_position(1, warp), warp);
        assert!(!p.actors.contains_key(&2));
        assert_ne!(
            companion_key(world_core::party::Member::SanDoriaVanguard),
            companion_key(world_core::party::Member::SanDoriaSupport)
        );
    }

    #[test]
    fn placements_draw_at_once_and_pauses_restart_the_clock() {
        let mut p = Presenter::default();
        for i in 0..30 {
            let now = i as f64 / 60.;
            p.observe(i, Vec3::new(i as f32 * 0.08, 0., 0.), now);
        }
        // A warp: 40 units in one tick is drawn where the host put it.
        let warp = Vec3::new(40., 0., 0.);
        p.observe(30, warp, 30. / 60.);
        assert_eq!(p.position(warp), warp);
        // A host position the presenter has not seen yet (a command between
        // frames) is drawn as the host's.
        let moved = Vec3::new(41., 0., 0.);
        assert_eq!(p.position(moved), moved);
        // A long pause: the tick count barely moves while wall time runs;
        // the clock restarts and the position stays exact.
        p.observe(31, warp, 10.);
        assert_eq!(p.position(warp), warp);
        // A tick count that goes backwards (a restore) restarts too, as
        // does a jump of many ticks.
        let mut clock = TickClock::default();
        assert!(clock.observe(100, 1.));
        assert!(!clock.observe(101, 1. + TICK));
        assert!(clock.observe(50, 1. + 2. * TICK));
        assert!(clock.observe(
            50 + MAX_TICK_GAP + 1,
            1. + (MAX_TICK_GAP as f64 + 3.) * TICK
        ));
    }

    #[test]
    fn a_leap_over_a_cliff_is_drawn_on_its_way() {
        let mut p = Presenter::default();
        let (top, foot) = (Vec3::new(0., 20., 0.), Vec3::new(4., 0., 0.));
        for i in 0..10 {
            p.observe_all(i, Vec3::ZERO, [(1, top)], i as f64 * TICK);
        }
        let mut last = top.y;
        for i in 10..200 {
            let now = i as f64 * TICK;
            p.observe_leap(1, foot, now);
            p.observe_all(i, Vec3::ZERO, [(1, foot)], now);
            let at = p.actor_position(1, foot);
            assert!(at.y <= last + 1e-3 && last - at.y < 1., "{i}: {last} {at}");
            last = at.y;
        }
        assert_eq!(p.actor_position(1, foot), foot);
        assert!(p.leaps.is_empty());
    }
    #[test]
    fn the_phase_estimate_keeps_the_earliest_sighting_and_follows_a_later_phase() {
        let mut c = TickClock::default();
        c.observe(60, 1.010);
        // Seen earlier relative to its tick: the estimate moves toward it.
        c.observe(61, 1.002 + TICK);
        for k in 62..90u64 {
            c.observe(k, 1. + (k - 60) as f64 * TICK + 0.009);
        }
        let early = c.drawn_tick(2.).unwrap();
        let expected = (2. - (1.002 - 60. * TICK)) / TICK - DELAY_TICKS;
        assert!((expected - early).abs() < 0.05, "{expected} vs {early}");
        // A host whose ticks now land 12 ms later (its scheduler restarted):
        // once the window has passed, the estimate follows over a few
        // ticks, never in one frame.
        let mut last = early;
        for k in 90..170u64 {
            let now = 1. + (k - 60) as f64 * TICK + 0.014;
            c.observe(k, now);
            let d = c.drawn_tick(2.).unwrap();
            assert!(d <= last + 0.01 && last - d < 0.2, "{k}: {last} -> {d}");
            last = d;
        }
        let shift = (early - last) * TICK;
        assert!((shift - 0.012).abs() < 0.001, "shift {shift}");
        // The interpolation itself.
        let mut t = Track::default();
        t.push(10, Vec3::ZERO);
        t.push(12, Vec3::new(2., 0., 0.));
        assert_eq!(t.at(11.).unwrap().x, 1.);
        assert_eq!(t.at(11.5).unwrap().x, 1.5);
        assert_eq!(t.at(9.).unwrap().x, 0.);
        assert_eq!(t.at(13.).unwrap().x, 2.);
        assert_eq!(t.at(f64::NAN).unwrap().x, 2.);
        // The same tick seen twice keeps the newest position.
        t.push(12, Vec3::new(2.5, 0., 0.));
        assert_eq!(t.newest().unwrap().x, 2.5);
    }
}
