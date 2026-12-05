//! Escorts and NPC allies: actors that walk with the character in a piece
//! of content and that its outcome can hang on. Session state only (never
//! saved): a reload or a new area starts them again from their content.
//!
//! - **A walker** ([`Walker`]) follows a fixed route ([`Route`]): it waits
//!   until the character comes within [`START`], walks its approach and then
//!   its line toward the goal, halts while the character crowds it (within
//!   [`CROWD`]) and, as [`React::Flee`], runs back along its line when a
//!   monster stands within [`NOTICE`] or when the character has strayed
//!   beyond [`FOLLOW`] for [`STRAY_SECONDS`]; running, it tires after a
//!   while and pants ([`TIRED_SECONDS`]), and the character catching up
//!   (within [`CATCH`]) sets it walking again. Reaching the end of its line
//!   is arriving; running back past the junction to the end of its escape
//!   is escaping. A walker that keeps its course ([`React::Keep`]) waits for
//!   a character beyond [`FOLLOW`] and goes on through monsters.
//! - **A follower** ([`Follower`]) keeps a place around the character and,
//!   while the character fights, goes to the enemy and strikes it on its
//!   delay.
//! - Both have HP ([`Body`]); a monster that is not fighting the character
//!   and stands within [`AGGRO`] of one goes for it and hits it every
//!   [`HIT_SECONDS`] (the authority moves and resolves it,
//!   `authority::escort_actions`). A fallen escort or vital ally fails its
//!   content.
//!
//! The walker's rules follow LandSandBoat's Seagull Grounded instance
//! script (`zones/Periqia/instances/seagull_grounded.lua`, at commit
//! 8b86eb22, read as a behaviour reference; no code copied): the start,
//! follow, crowd and catch distances (10, 10, 4 and 5), the monster
//! distance (12), the stray time (10 s), the run (20 to 40 s) and the pant
//! (15 s), its walking and running speeds.
//!
//! **ENGINE-AUTHORED:** the facing checks of the script are left out (the
//! character's distance alone counts); a monster seen sends the walker back
//! along its line (the script also jumps it back to a room's junction); a
//! speed unit is a tenth of a metre a second (a character's 50 runs
//! `collision::RUN_SPEED`, 5 m/s); actors walk straight from point to point
//! on the floor under them (no navigation mesh), a step that finds no floor
//! within [`STEP_HEIGHT`] is not taken (a seam or a stair the mesh holds no
//! floor on is bridged, [`BRIDGE`]), and a follower left stuck far from
//! the character comes to its side; the monsters' approach, reach
//! ([`REACH`]), cadence and the followers' damage are the engine's.
use glam::{Vec2, Vec3, Vec3Swizzles};

/// The authority clock's rate.
pub const TICKS_PER_SECOND: u32 = 60;
/// A character within this distance starts a waiting walker (metres).
pub const START: f32 = 10.;
/// A walker wants the character within this distance.
pub const FOLLOW: f32 = 10.;
/// A walker halts while the character is within this distance.
pub const CROWD: f32 = 4.;
/// A running walker is caught by a character within this distance.
pub const CATCH: f32 = 5.;
/// A walker that runs from monsters sees one within this distance.
pub const NOTICE: f32 = 12.;
/// How long a walker bears the character away before it runs (seconds).
pub const STRAY_SECONDS: u32 = 10;
/// How long a run lasts before the walker tires (seconds, drawn).
pub const RUN_SECONDS: (u32, u32) = (20, 40);
/// How long a tired walker pants (seconds).
pub const TIRED_SECONDS: u32 = 15;
/// ENGINE: a monster not fighting the character goes for an escort or ally
/// standing within this distance of it.
pub const AGGRO: f32 = 8.;
/// ENGINE: the distance at which a monster hits, and a follower strikes.
pub const REACH: f32 = 2.5;
/// ENGINE: a monster's hits on an escort or ally come this often (seconds).
pub const HIT_SECONDS: u32 = 3;
/// ENGINE: the most a step may climb or drop.
pub const STEP_HEIGHT: f32 = 1.5;
/// ENGINE: the distance of a follower's place from the character.
pub const FORMATION: f32 = 2.5;
/// ENGINE: a follower stuck this long (seconds) farther than [`LOST`] from
/// the character comes to its side.
pub const STUCK_SECONDS: u32 = 3;
pub const LOST: f32 = 20.;
/// ENGINE: a follower's pace (speed units, the character's run).
pub const FOLLOWER_SPEED: u8 = 50;
/// A point is reached within this distance.
const ARRIVE: f32 = 0.35;

/// Metres per 60 Hz tick of speed `speed` (ENGINE: ten units a metre a
/// second).
pub fn metres_per_tick(speed: u8) -> f32 {
    f32::from(speed) / 10. / TICKS_PER_SECOND as f32
}

/// The floor height under `at` (`None`: no floor there).
pub trait Floor {
    fn floor(&self, at: Vec3) -> Option<f32>;
}
impl<F: Fn(Vec3) -> Option<f32>> Floor for F {
    fn floor(&self, at: Vec3) -> Option<f32> {
        self(at)
    }
}

/// One step of at most `distance` from `from` toward `to` on the floor:
/// the new place, or `None` when no floor bears it within
/// [`STEP_HEIGHT`] of `from`. Where the floor mesh holds no floor under the
/// step (a seam, or a stair too steep for the collision to take as floor)
/// but floor lies within [`BRIDGE`] beyond it, no more than [`DROP`] below
/// or [`STEP_HEIGHT`] above, the step goes on toward that floor (its height
/// taken in proportion).
pub fn step(from: Vec3, to: Vec3, distance: f32, floor: &impl Floor) -> Option<Vec3> {
    let flat = (to - from).xz();
    let len = flat.length();
    if len <= f32::EPSILON {
        return Some(from);
    }
    let dir = flat / len;
    let walk = distance.min(len);
    let next = from.xz() + dir * walk;
    let under = |at: Vec2| floor.floor(Vec3::new(at.x, from.y, at.y));
    if let Some(y) = under(next).filter(|y| (y - from.y).abs() <= STEP_HEIGHT) {
        return Some(Vec3::new(next.x, y, next.y));
    }
    (1..=(BRIDGE * 4.) as u32).find_map(|n| {
        let beyond = n as f32 / 4.;
        let y = under(next + dir * beyond)
            .filter(|y| *y >= from.y - DROP && *y <= from.y + STEP_HEIGHT)?;
        let share = walk / (walk + beyond);
        Some(Vec3::new(next.x, from.y + (y - from.y) * share, next.y))
    })
}

/// ENGINE: the widest stretch without floor a step bridges, and the most it
/// goes down over it (metres).
pub const BRIDGE: f32 = 3.;
pub const DROP: f32 = 6.;

/// The heading (yaw, as the engine's poses) from `from` toward `to`.
pub fn heading(from: Vec3, to: Vec3, otherwise: f32) -> f32 {
    let d = to - from;
    if d.xz().length_squared() <= f32::EPSILON {
        otherwise
    } else {
        d.x.atan2(d.z)
    }
}

fn flat(a: Vec3, b: Vec3) -> f32 {
    Vec2::new(a.x - b.x, a.z - b.z).length()
}

/// An actor's HP.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Body {
    pub hp: u16,
    pub max_hp: u16,
}
impl Body {
    pub fn new(max_hp: u16) -> Self {
        Self { hp: max_hp, max_hp }
    }
    pub fn fallen(self) -> bool {
        self.hp == 0
    }
    /// Take `damage`: `true` when it fells the body.
    pub fn hurt(&mut self, damage: u16) -> bool {
        let was = self.hp;
        self.hp = self.hp.saturating_sub(damage);
        was > 0 && self.hp == 0
    }
}

/// What a walker does when a monster comes near.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum React {
    /// It runs back along its line (Seagull Grounded's Excaliace).
    Flee,
    /// It keeps its course (monsters go for it).
    Keep,
}

/// A walker's route: the approach from its spot, then its line. The line
/// runs from the end of its escape (index 0) through the junction
/// (`junction`, where the approach joins it) to the goal (its last point).
#[derive(Clone, Debug, PartialEq)]
pub struct Route {
    pub approach: Vec<Vec3>,
    pub line: Vec<Vec3>,
    pub junction: usize,
}
impl Route {
    /// A route from its approach, its walk from the junction to the goal,
    /// and its escape from the junction outward (empty: no escape).
    pub fn new(approach: Vec<Vec3>, walk: Vec<Vec3>, escape: Vec<Vec3>) -> Self {
        let junction = escape.len();
        let mut line: Vec<Vec3> = escape.into_iter().rev().collect();
        line.extend(walk);
        Self {
            approach,
            line,
            junction,
        }
    }
    pub fn escapes(&self) -> bool {
        self.junction > 0
    }
}

/// A walker's phase.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// At its spot until the character comes.
    Waiting,
    /// On its approach to the junction.
    Approach,
    Walking,
    Fleeing,
    Tired,
    Arrived,
    Escaped,
    Fallen,
}
impl Phase {
    pub fn ended(self) -> bool {
        matches!(self, Self::Arrived | Self::Escaped | Self::Fallen)
    }
}

/// Why a walker runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cause {
    Monster,
    Stray,
}

/// What a walker did this tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Started,
    /// The character crowds it: it halts.
    Crowded,
    Fled(Cause),
    Tired,
    Caught,
    Arrived,
    Escaped,
    Fallen,
}

/// An escort that walks a route.
#[derive(Clone, Debug, PartialEq)]
pub struct Walker {
    pub id: u32,
    pub position: Vec3,
    pub heading: f32,
    pub body: Body,
    pub phase: Phase,
    pub react: React,
    /// Its walking and running speeds (speed units).
    pub speed: (u8, u8),
    /// The point it heads for: an approach index while approaching, else a
    /// line index.
    target: usize,
    /// Ticks the character has been away; ticks left of a run or a pant.
    stray: u32,
    timer: u32,
    /// Whether it halted for a crowding character (the event once a halt).
    halted: bool,
    seed: u64,
}

impl Walker {
    pub fn new(id: u32, at: Vec3, max_hp: u16, react: React, speed: (u8, u8), seed: u64) -> Self {
        Self {
            id,
            position: at,
            heading: 0.,
            body: Body::new(max_hp),
            phase: Phase::Waiting,
            react,
            speed,
            target: 0,
            stray: 0,
            timer: 0,
            halted: false,
            seed,
        }
    }
    /// Whether it moved toward the goal or away this tick (presentation).
    pub fn walking(&self) -> bool {
        matches!(self.phase, Phase::Approach | Phase::Fleeing)
            || (self.phase == Phase::Walking && !self.halted)
    }
    fn draw_run(&mut self) -> u32 {
        self.seed = self
            .seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        let span = RUN_SECONDS.1 - RUN_SECONDS.0 + 1;
        (RUN_SECONDS.0 + (self.seed >> 33) as u32 % span) * TICKS_PER_SECOND
    }
    /// Take `damage`; a fall ends the walk.
    pub fn hurt(&mut self, damage: u16) -> Option<Event> {
        if self.phase.ended() {
            return None;
        }
        self.body.hurt(damage).then(|| {
            self.phase = Phase::Fallen;
            Event::Fallen
        })
    }
    fn flee(&mut self, cause: Cause) -> Event {
        self.phase = Phase::Fleeing;
        self.timer = self.draw_run();
        self.stray = 0;
        self.halted = false;
        // Back toward the point behind it.
        self.target = self.target.saturating_sub(1);
        Event::Fled(cause)
    }
    fn catch(&mut self, route: &Route) -> Event {
        self.phase = Phase::Walking;
        self.stray = 0;
        self.target = (self.target + 1).min(route.line.len() - 1);
        Event::Caught
    }
    /// Move toward `to` at speed `speed`: whether it reached it.
    fn walk(&mut self, to: Vec3, speed: u8, floor: &impl Floor) -> bool {
        let goal = Vec3::new(to.x, self.position.y, to.z);
        self.heading = heading(self.position, goal, self.heading);
        if let Some(next) = step(self.position, goal, metres_per_tick(speed), floor) {
            self.position = next;
        }
        flat(self.position, to) <= ARRIVE
    }
    /// One 60 Hz tick with the character at `character` and a monster
    /// standing within [`NOTICE`] or not.
    pub fn tick(
        &mut self,
        route: &Route,
        character: Vec3,
        monster: bool,
        floor: &impl Floor,
    ) -> Vec<Event> {
        let mut out = Vec::new();
        if route.line.is_empty() {
            return out;
        }
        let near = flat(self.position, character);
        match self.phase {
            Phase::Arrived | Phase::Escaped | Phase::Fallen => {}
            Phase::Waiting => {
                if near <= START {
                    out.push(Event::Started);
                    if route.approach.is_empty() {
                        self.phase = Phase::Walking;
                        self.target = route.junction;
                    } else {
                        self.phase = Phase::Approach;
                        self.target = 0;
                    }
                }
            }
            Phase::Approach => {
                if self.walk(route.approach[self.target], self.speed.0, floor) {
                    self.target += 1;
                    if self.target == route.approach.len() {
                        self.phase = Phase::Walking;
                        self.target = route.junction;
                    }
                }
            }
            Phase::Walking => {
                if self.react == React::Flee && monster {
                    out.push(self.flee(Cause::Monster));
                    return out;
                }
                if near > FOLLOW {
                    self.stray += 1;
                    if self.react == React::Flee && self.stray >= STRAY_SECONDS * TICKS_PER_SECOND {
                        out.push(self.flee(Cause::Stray));
                    }
                    // A walker that keeps its course waits for the character.
                    return out;
                }
                self.stray = 0;
                if near <= CROWD {
                    if !self.halted {
                        self.halted = true;
                        out.push(Event::Crowded);
                    }
                    return out;
                }
                self.halted = false;
                if self.walk(route.line[self.target], self.speed.0, floor) {
                    if self.target + 1 == route.line.len() {
                        self.phase = Phase::Arrived;
                        out.push(Event::Arrived);
                    } else {
                        self.target += 1;
                    }
                }
            }
            Phase::Fleeing => {
                if near <= CATCH {
                    out.push(self.catch(route));
                    return out;
                }
                if self.walk(route.line[self.target], self.speed.1, floor) {
                    if self.target == 0 {
                        if route.escapes() {
                            self.phase = Phase::Escaped;
                            out.push(Event::Escaped);
                            return out;
                        }
                        // Nowhere farther: it pants at the end of its line.
                        self.phase = Phase::Tired;
                        self.timer = TIRED_SECONDS * TICKS_PER_SECOND;
                        out.push(Event::Tired);
                        return out;
                    }
                    self.target -= 1;
                }
                self.timer = self.timer.saturating_sub(1);
                if self.timer == 0 {
                    self.phase = Phase::Tired;
                    self.timer = TIRED_SECONDS * TICKS_PER_SECOND;
                    out.push(Event::Tired);
                }
            }
            Phase::Tired => {
                if near <= CATCH {
                    out.push(self.catch(route));
                    return out;
                }
                self.timer = self.timer.saturating_sub(1);
                if self.timer == 0 {
                    self.phase = Phase::Fleeing;
                    self.timer = self.draw_run();
                }
            }
        }
        out
    }
}

/// An NPC ally that keeps a place around the character and strikes the
/// character's enemy.
#[derive(Clone, Debug, PartialEq)]
pub struct Follower {
    pub id: u32,
    pub position: Vec3,
    pub heading: f32,
    pub body: Body,
    /// Its place around the character (of `of`).
    pub place: (u8, u8),
    /// Its strike's damage and delay (ticks).
    pub damage: u16,
    pub delay: u32,
    /// Its fall fails the content.
    pub vital: bool,
    swing: u32,
    stuck: u32,
    moving: bool,
}

impl Follower {
    pub fn new(id: u32, at: Vec3, body: Body, place: (u8, u8), damage: u16, delay: u32) -> Self {
        Self {
            id,
            position: at,
            heading: 0.,
            body,
            place,
            damage,
            delay: delay.max(1),
            vital: false,
            swing: 0,
            stuck: 0,
            moving: false,
        }
    }
    pub fn moving(&self) -> bool {
        self.moving
    }
    /// Its place beside the character facing `facing`.
    pub fn post(&self, character: Vec3, facing: f32) -> Vec3 {
        let (n, of) = (f32::from(self.place.0), f32::from(self.place.1.max(1)));
        // Behind the character, spread over a half ring.
        let angle = facing + std::f32::consts::PI + (n + 0.5) / of * std::f32::consts::PI
            - std::f32::consts::FRAC_PI_2;
        character + Vec3::new(angle.sin(), 0., angle.cos()) * FORMATION
    }
    /// One tick: toward its place beside the character, or (while the
    /// character fights the enemy at `enemy`) to the enemy; `true` when it
    /// strikes the enemy this tick.
    pub fn tick(
        &mut self,
        character: Vec3,
        facing: f32,
        enemy: Option<Vec3>,
        floor: &impl Floor,
    ) -> bool {
        self.moving = false;
        if self.body.fallen() {
            return false;
        }
        let (goal, stop) = match enemy {
            Some(e) => (e, REACH * 0.8),
            None => (self.post(character, facing), ARRIVE),
        };
        let away = flat(self.position, goal);
        if away > stop {
            let to = Vec3::new(goal.x, self.position.y, goal.z);
            self.heading = heading(self.position, to, self.heading);
            let speed = metres_per_tick(FOLLOWER_SPEED);
            match step(self.position, to, (away - stop).min(speed), floor) {
                Some(next) if next != self.position => {
                    self.position = next;
                    self.moving = true;
                    self.stuck = 0;
                }
                _ => self.stuck += 1,
            }
            if self.stuck >= STUCK_SECONDS * TICKS_PER_SECOND
                && flat(self.position, character) > LOST
            {
                // ENGINE: a follower left behind comes to the character.
                self.position = self.post(character, facing);
                self.position.y = character.y;
                self.stuck = 0;
            }
        } else if let Some(e) = enemy {
            self.heading = heading(self.position, e, self.heading);
        }
        let Some(e) = enemy else {
            self.swing = 0;
            return false;
        };
        if flat(self.position, e) > REACH {
            return false;
        }
        self.swing += 1;
        if self.swing >= self.delay {
            self.swing = 0;
            return true;
        }
        false
    }
}

/// A monster going for an escort or ally: which, and its hit timer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chase {
    pub monster: u32,
    pub prey: u32,
    pub timer: u32,
}

/// The session's escort and allies.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Session {
    /// The content they belong to (an Assault mission's number).
    pub mission: u8,
    pub walker: Option<Walker>,
    pub route: Option<Route>,
    pub allies: Vec<Follower>,
    pub chases: Vec<Chase>,
    /// The monster (area id) whose fight the allies' blow ended, until its
    /// defeat is counted (a race mission's supply is theirs).
    pub ally_felled: Option<u32>,
}

impl Session {
    pub fn is_empty(&self) -> bool {
        self.walker.is_none() && self.allies.is_empty()
    }
    /// Where actor `id` (the walker or an ally) stands and faces.
    pub fn pose(&self, id: u32) -> Option<(Vec3, f32)> {
        self.walker
            .iter()
            .filter(|w| w.id == id)
            .map(|w| (w.position, w.heading))
            .chain(
                self.allies
                    .iter()
                    .filter(|a| a.id == id && !a.body.fallen())
                    .map(|a| (a.position, a.heading)),
            )
            .next()
    }
    /// Whether actor `id` (the walker or an ally) walked this tick.
    pub fn moving(&self, id: u32) -> bool {
        self.walker
            .as_ref()
            .is_some_and(|w| w.id == id && w.walking())
            || self.allies.iter().any(|a| a.id == id && a.moving())
    }
    /// The standing actors monsters may go for (id, place): a walker that
    /// keeps its course and the allies.
    pub fn prey(&self) -> Vec<(u32, Vec3)> {
        self.walker
            .iter()
            .filter(|w| w.react == React::Keep && !w.phase.ended())
            .map(|w| (w.id, w.position))
            .chain(
                self.allies
                    .iter()
                    .filter(|a| !a.body.fallen())
                    .map(|a| (a.id, a.position)),
            )
            .collect()
    }
    /// Hurt actor `id` by `damage`: `Some(vital)` when it falls (a walker
    /// is vital).
    pub fn hurt(&mut self, id: u32, damage: u16) -> Option<bool> {
        if let Some(w) = self.walker.as_mut().filter(|w| w.id == id) {
            return w.hurt(damage).map(|_| true);
        }
        let a = self
            .allies
            .iter_mut()
            .find(|a| a.id == id && !a.body.fallen())?;
        a.body.hurt(damage).then_some(a.vital)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn level(_: Vec3) -> Option<f32> {
        Some(1.)
    }

    fn line(n: usize, z0: f32, dz: f32) -> Vec<Vec3> {
        (0..n)
            .map(|i| Vec3::new(0., 1., z0 + dz * i as f32))
            .collect()
    }

    /// A route along +z: approach from z 0 to 5, walk 5..=50, escape from
    /// the junction back along -z to -20 (beside the approach's start).
    fn route() -> Route {
        Route::new(
            vec![Vec3::new(0., 1., 5.)],
            line(10, 5., 5.),
            vec![Vec3::new(3., 1., 0.), Vec3::new(3., 1., -20.)],
        )
    }

    fn run(
        w: &mut Walker,
        r: &Route,
        mut character: impl FnMut(&Walker) -> Vec3,
        ticks: u32,
    ) -> Vec<Event> {
        let mut out = Vec::new();
        for _ in 0..ticks {
            let c = character(w);
            out.extend(w.tick(r, c, false, &level));
            if w.phase.ended() {
                break;
            }
        }
        out
    }

    #[test]
    fn a_route_runs_from_the_escape_end_through_the_junction_to_the_goal() {
        let r = route();
        assert_eq!(r.junction, 2);
        assert_eq!(r.line[0], Vec3::new(3., 1., -20.));
        assert_eq!(r.line[2], Vec3::new(0., 1., 5.));
        assert_eq!(*r.line.last().unwrap(), Vec3::new(0., 1., 50.));
        assert!(r.escapes());
        assert!(!Route::new(Vec::new(), line(3, 0., 1.), Vec::new()).escapes());
    }

    /// The walker waits for the character, then walks to the goal while
    /// the character follows 6 m behind.
    #[test]
    fn a_followed_walker_arrives() {
        let r = route();
        let mut w = Walker::new(1, Vec3::new(0., 1., 0.), 100, React::Flee, (40, 100), 7);
        // Far away: it waits.
        let far = run(&mut w, &r, |_| Vec3::new(0., 1., -40.), 600);
        assert!(far.is_empty());
        assert_eq!(w.phase, Phase::Waiting);
        let events = run(&mut w, &r, |w| w.position - Vec3::new(0., 0., 6.), 60 * 60);
        assert_eq!(events.first(), Some(&Event::Started));
        assert_eq!(events.last(), Some(&Event::Arrived));
        assert_eq!(w.phase, Phase::Arrived);
        assert!(w.position.distance(Vec3::new(0., 1., 50.)) < 0.5);
        // 50 m at 4 m/s is about 12.5 s.
        assert!(!events.contains(&Event::Fled(Cause::Stray)));
    }

    /// A crowding character halts it (once a halt); stepping back lets it
    /// walk on.
    #[test]
    fn a_crowded_walker_halts() {
        let r = route();
        let mut w = Walker::new(1, Vec3::new(0., 1., 5.), 100, React::Flee, (40, 100), 7);
        let start = run(&mut w, &r, |w| w.position + Vec3::new(0., 0., 2.), 120);
        assert_eq!(start, [Event::Started, Event::Crowded]);
        let at = w.position;
        run(&mut w, &r, |w| w.position + Vec3::new(0., 0., 2.), 120);
        assert_eq!(w.position, at);
        run(&mut w, &r, |w| w.position - Vec3::new(0., 0., 7.), 60);
        assert!(w.position.z > at.z + 3.);
    }

    /// Left alone for 10 s it runs back along its line, past the junction
    /// and down its escape: escaped.
    #[test]
    fn an_unfollowed_walker_escapes() {
        let r = route();
        let mut w = Walker::new(1, Vec3::new(0., 1., 0.), 100, React::Flee, (40, 100), 7);
        // Started and walked a little.
        run(&mut w, &r, |w| w.position - Vec3::new(0., 0., 6.), 6 * 60);
        assert_eq!(w.phase, Phase::Walking);
        let events = run(&mut w, &r, |_| Vec3::new(500., 1., 500.), 200 * 60);
        assert_eq!(events.first(), Some(&Event::Fled(Cause::Stray)));
        assert_eq!(events.last(), Some(&Event::Escaped));
        assert!(w.position.distance(Vec3::new(3., 1., -20.)) < 0.5);
        // A run of 20-40 s at 10 m/s took it there, perhaps after a pant.
        assert!(events
            .iter()
            .all(|e| matches!(e, Event::Fled(_) | Event::Tired | Event::Escaped)));
    }

    /// A monster seen sends it running; catching it sets it walking again.
    #[test]
    fn a_walker_flees_monsters_and_is_caught() {
        let r = route();
        let mut w = Walker::new(1, Vec3::new(0., 1., 0.), 100, React::Flee, (40, 100), 3);
        run(&mut w, &r, |w| w.position - Vec3::new(0., 0., 6.), 8 * 60);
        let before = w.position;
        assert_eq!(
            w.tick(&r, before - Vec3::new(0., 0., 6.), true, &level),
            [Event::Fled(Cause::Monster)]
        );
        // Running back toward the character and past it.
        for _ in 0..30 {
            w.tick(&r, Vec3::new(500., 1., 500.), false, &level);
        }
        assert!(w.position.z < before.z);
        let events = w.tick(&r, w.position + Vec3::new(0., 0., 3.), false, &level);
        assert_eq!(events, [Event::Caught]);
        assert_eq!(w.phase, Phase::Walking);
        // It walks forward again.
        let at = w.position;
        run(&mut w, &r, |w| w.position - Vec3::new(0., 0., 6.), 60);
        assert!(w.position.z > at.z);
    }

    /// A walker that keeps its course waits for the character and does not
    /// run from monsters; hurt to nothing, it falls.
    #[test]
    fn a_keeping_walker_waits_and_falls() {
        let r = route();
        let mut w = Walker::new(1, Vec3::new(0., 1., 5.), 30, React::Keep, (40, 100), 3);
        run(&mut w, &r, |w| w.position - Vec3::new(0., 0., 6.), 60);
        assert!(w
            .tick(&r, w.position - Vec3::new(0., 0., 6.), true, &level)
            .is_empty());
        assert_eq!(w.phase, Phase::Walking);
        let at = w.position;
        let events = run(&mut w, &r, |_| Vec3::new(500., 1., 500.), 60 * 60);
        assert!(events.is_empty());
        assert_eq!(w.position, at);
        assert_eq!(w.hurt(20), None);
        assert_eq!(w.hurt(20), Some(Event::Fallen));
        assert_eq!(w.phase, Phase::Fallen);
        assert_eq!(w.hurt(20), None);
    }

    /// No floor within a step's height: the step is not taken.
    #[test]
    fn a_step_needs_floor() {
        let wall = |at: Vec3| (at.z < 2.).then_some(0.).or(Some(5.));
        let from = Vec3::ZERO;
        let to = Vec3::new(0., 0., 10.);
        assert_eq!(step(from, to, 1., &wall), Some(Vec3::new(0., 0., 1.)));
        assert_eq!(step(Vec3::new(0., 0., 1.9), to, 1., &wall), None);
        let hole = |_: Vec3| None;
        assert_eq!(step(from, to, 1., &hole), None);
        // A seam a few centimetres wide is stepped over; a gap is not.
        let seam = |at: Vec3| (!(0.95..1.05).contains(&at.z)).then_some(0.);
        assert_eq!(step(from, to, 1., &seam), Some(Vec3::new(0., 0., 1.)));
        let gap = |at: Vec3| (!(0.95..5.).contains(&at.z)).then_some(0.);
        assert_eq!(step(from, to, 1., &gap), None);
        // A steep stair the mesh holds no floor on: down toward the floor
        // beyond.
        let stair = |at: Vec3| match at.z {
            z if z < 0.9 => Some(0.),
            z if z > 2.9 => Some(-4.),
            _ => None,
        };
        let s = step(from, to, 1., &stair).unwrap();
        assert!(s.y < 0. && s.y > -4., "{s}");
        let cliff = |at: Vec3| (at.z < 0.9).then_some(0.).or(Some(-20.));
        assert_eq!(step(from, to, 1., &cliff), None);
    }

    /// A follower keeps its place behind the character and strikes the
    /// enemy on its delay once within reach.
    #[test]
    fn a_follower_follows_and_strikes() {
        let mut a = Follower::new(9, Vec3::new(10., 1., 0.), Body::new(50), (0, 1), 12, 120);
        let c = Vec3::new(0., 1., 0.);
        for _ in 0..600 {
            assert!(!a.tick(c, 0., None, &level));
        }
        assert!(a.position.distance(a.post(c, 0.)) < 0.5);
        // Behind the character facing +z.
        assert!(a.position.z < -1.);
        let enemy = Vec3::new(0., 1., 15.);
        let strikes: usize = (0..20 * 60)
            .filter(|_| a.tick(c, 0., Some(enemy), &level))
            .count();
        assert!(flat(a.position, enemy) <= REACH);
        // Some 14 s within reach at one strike every 2 s.
        assert!((5..=10).contains(&strikes), "{strikes}");
    }

    #[test]
    fn a_session_hurts_its_actors() {
        let mut s = Session {
            mission: 9,
            ..Default::default()
        };
        let mut lead = Follower::new(1, Vec3::ZERO, Body::new(10), (0, 2), 5, 60);
        lead.vital = true;
        s.allies.push(lead);
        s.allies
            .push(Follower::new(2, Vec3::ONE, Body::new(10), (1, 2), 5, 60));
        assert_eq!(s.prey().len(), 2);
        assert_eq!(s.hurt(2, 4), None);
        assert_eq!(s.hurt(2, 6), Some(false));
        assert_eq!(s.hurt(2, 6), None);
        assert_eq!(s.prey(), [(1, Vec3::ZERO)]);
        assert_eq!(s.pose(2), None);
        assert_eq!(s.hurt(1, 10), Some(true));
        assert!(s.prey().is_empty());
    }
}
