//! re878: fishing in the viewer: the Fishing menu (the field menu's
//! "Fish", in the passage/warp window style, Classic and Modern) and the
//! cast, the wait and the fight window (`Modal::Fishing`).
//!
//! - Menu (ENGINE layout): Cast; Range (the rods held) and Ammo (the bait
//!   and lures held), the fishing set's gear; Fishing supplies (the zone's
//!   shops and guild, when it has one); the fishing creel (Enter sells one).
//!   `/fish` typed in the chat casts at once.
//! - Casting sends the water within reach of the player: the zone's drawn
//!   water layers (`set_fishing_water`), 1 when a water triangle lies
//!   within [`REACH`] metres and below the feet, 2 when the zone has water
//!   but none is that near, 0 when the zone draws no water (the
//!   LandSandBoat area decides alone).
//! - The wait: the line stays out until the host's check time, then the
//!   check; a bite opens the fight (`world_core::fishing::Fight`, 60 ticks a
//!   second): Left / Right (arrow keys, A / D, the D-pad, or a click on an
//!   arrow) answer the lit arrow; Escape or Give up gives up. The fight's
//!   end goes to the host, whose lines (caught, lost, skill-up) show in the
//!   window and the log.
//! - re882: the body shows the owned fishing routines
//!   (`asset_cache::fishing_motions`, [`FishShow`]): the cast and the line
//!   out (`fsh0`), the bite (`fsh1`), the fight (`fsh7`, and `fsh8`/`fsh9`
//!   while an arrow pulls right or left), then the result: caught (`fsh2`),
//!   the rod breaks (`fsh3`), the line breaks (`fsh4`), or reel in / give
//!   up / lost / nothing (`fsh6`). The equipped rod's own model is drawn in
//!   the hands while a routine plays (the player's `Playback`); walking
//!   away stows it. The player cannot walk while the line is out.
use super::*;
use asset_cache::fishing_motions::Show;
use ui::game::{Hit, Modal, ServiceChoice};
use world_core::authority::FishIntent;
use world_core::fishing::{self as fish, Dir, Fight, FightEnd};

/// How near the water must be to cast (metres, horizontally).
pub(super) const REACH: f32 = 6.0;
/// How far below the feet the water may lie (metres).
const DEPTH: f32 = 12.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum FishPage {
    Main,
    Rods,
    Baits,
    Supplies,
    Creel,
    /// re916: the attire slots.
    Attire,
    /// re916: the pieces for one attire slot (`fishing::Slot` index).
    AttireSlot(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct FishingMenu {
    pub page: FishPage,
    pub selected: u16,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum FishPhase {
    Waiting,
    Fight(Fight),
    /// The result shows for this many seconds more.
    Done(f32),
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct FishView {
    pub phase: FishPhase,
    pub press: Option<Dir>,
    /// The battle-feed sequence before the cast.
    pub since: Option<u64>,
    /// Fight ticks owed (60 a second).
    pub owed: f32,
}

/// re882: the fishing routine the body shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct FishShow {
    pub show: Show,
    /// One play of the routine (the world tick it began).
    pub play: u64,
    /// Ticks since it began (its own clock, 60 a second).
    pub ticks: f32,
    /// The equipped rod's model.
    pub rod: Option<u16>,
    /// Metres from the feet down to the water.
    pub drop: f32,
    /// Where the angler stands; moving away ends the show.
    pub at: glam::Vec3,
    /// re922: where the float lands (the drawn water the cast found, else
    /// the ground before the angler): the angler faces it.
    pub spot: CastSpot,
}

/// re922: where a cast's float lands, from the angler's feet: the heading
/// the angler faces, the horizontal metres to the float and the metres
/// down to it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct CastSpot {
    pub heading: f32,
    pub reach: f32,
    pub drop: f32,
}

/// re922: the float lands at least this far before the feet (past the
/// rod's tip) when the water allows it.
const FLOAT_MIN: f32 = 3.0;
/// re922: how far the float may land (the cast's reach plus the float's
/// own minimum).
const FLOAT_MAX: f32 = REACH + FLOAT_MIN;
/// re922: the float's distance on ground with no drawn water.
const FLOAT_GROUND: f32 = 4.5;

/// How long a result routine is kept (ticks; the longest owned one, the
/// catch, plays 292).
const RESULT_TICKS: f32 = 420.;
/// The float's height below the feet when no drawn water is near.
const DEFAULT_DROP: f32 = 1.;

/// re882: the routine a fight's end shows (the outcome rolled at the bite;
/// LandSandBoat's animations: caught, rod break, line break, stop).
pub(super) fn result_show(end: FightEnd, hook: Option<fish::Hook>) -> Show {
    let outcome = hook.map(|h| h.outcome);
    match (end, outcome) {
        // re916: a monster comes up (`fsh5`).
        (FightEnd::Landed, Some(fish::Outcome::Lands))
            if hook.is_some_and(|h| h.catch.monster().is_some()) =>
        {
            Show::Monster
        }
        (FightEnd::Landed, Some(fish::Outcome::Lands)) => Show::Caught,
        (FightEnd::Landed, Some(fish::Outcome::RodBreaks)) => Show::RodBreaks,
        (FightEnd::Landed, Some(fish::Outcome::LineSnaps)) => Show::LineBreaks,
        _ => Show::Stop,
    }
}

/// re882: the fight's routine: a lit arrow pulls the rod toward its side;
/// otherwise the bite's hold until the first arrow, then the fight.
pub(super) fn fight_show(arrow: Option<Dir>, pulled: bool) -> Show {
    match arrow {
        Some(Dir::Left) => Show::PullLeft,
        Some(Dir::Right) => Show::PullRight,
        None if pulled => Show::Fight,
        None => Show::Bite,
    }
}

/// re922: whether water triangle `t` counts for a cast from `feet` (below
/// the feet and not too deep; the same test as [`water_report`]).
fn castable(t: &[glam::Vec3; 3], feet: glam::Vec3) -> bool {
    let top = t.iter().map(|v| v.y).fold(f32::MIN, f32::max);
    top <= feet.y + 1.0 && top >= feet.y - DEPTH
}

/// re922: the water's height at `p` (x, z): the highest castable triangle
/// over it (`None`: no water there).
fn water_height(water: &[&[glam::Vec3; 3]], p: glam::Vec2) -> Option<f32> {
    water
        .iter()
        .filter_map(|t| {
            let a = t.map(|v| glam::Vec2::new(v.x, v.z));
            let d = (a[1] - a[0]).perp_dot(a[2] - a[0]);
            if d.abs() < 1e-6 {
                return None;
            }
            let u = (p - a[0]).perp_dot(a[2] - a[0]) / d;
            let v = (a[1] - a[0]).perp_dot(p - a[0]) / d;
            let e = -1e-4;
            (u >= e && v >= e && u + v <= 1. - e)
                .then(|| t[0].y + (t[1].y - t[0].y) * u + (t[2].y - t[0].y) * v)
        })
        .max_by(f32::total_cmp)
}

/// re922 (v135: in Port San d'Oria the float landed on the pavement
/// beside the angler): where a cast from `feet` facing `heading` lands on
/// the drawn water that allowed it. Only open water counts (`open(p, y)`:
/// nothing stands over the water at `p`, height `y`; Port San d'Oria's
/// water runs on under the quay). The facing direction when open water
/// lies along it at least [`FLOAT_MIN`] out; otherwise the direction (in
/// 5 degree steps) whose open water is nearest, the float on its first
/// water at least [`FLOAT_MIN`] out (else the farthest nearer). Without
/// open water, the same over all the water. `None`: no castable water
/// within reach.
pub(super) fn cast_spot(
    water: &[[glam::Vec3; 3]],
    feet: glam::Vec3,
    heading: f32,
    open: &dyn Fn(glam::Vec2, f32) -> bool,
) -> Option<CastSpot> {
    let p = glam::Vec2::new(feet.x, feet.z);
    let near: Vec<&[glam::Vec3; 3]> = water
        .iter()
        .filter(|t| castable(t, feet) && reach(p, t) <= FLOAT_MAX)
        .collect();
    if !near.iter().any(|t| reach(p, t) <= REACH) {
        return None;
    }
    // Every water hit along `h` (5 cm steps): (distance, height).
    let along = |h: f32, open: &dyn Fn(glam::Vec2, f32) -> bool| -> Vec<(f32, f32)> {
        let dir = glam::Vec2::new(h.sin(), h.cos());
        (1..=(FLOAT_MAX / 0.05) as usize)
            .map(|i| i as f32 * 0.05)
            .filter_map(|d| {
                let q = p + dir * d;
                water_height(&near, q)
                    .filter(|y| open(q, *y))
                    .map(|y| (d, y))
            })
            .collect()
    };
    let far = |hits: &[(f32, f32)]| hits.iter().copied().find(|(d, _)| *d >= FLOAT_MIN);
    let anywhere = |_: glam::Vec2, _: f32| true;
    for open in [open, &anywhere as &dyn Fn(glam::Vec2, f32) -> bool] {
        let facing = along(heading, open);
        if let Some(hit) = far(&facing) {
            return Some(spot(heading, hit, feet));
        }
        // The other directions, nearest first; then nearest the facing.
        // (has a hit past the minimum, edge distance, turn), heading, hit.
        let mut best: Option<(Rank, f32, (f32, f32))> = None;
        for k in 0..72 {
            let turn = (k as f32 * 5.).to_radians();
            let h = heading + turn;
            let hits = along(h, open);
            let Some(first) = hits.first() else {
                continue;
            };
            let (has_far, hit) = match far(&hits) {
                Some(hit) => (true, hit),
                None => (false, *hits.last().unwrap_or(first)),
            };
            let off = turn.min(std::f32::consts::TAU - turn);
            // The water's edge along `h` to a millimetre (the steps alone
            // tie neighbouring directions).
            let dir = glam::Vec2::new(h.sin(), h.cos());
            let wet = |d: f32| {
                let q = p + dir * d;
                water_height(&near, q).is_some_and(|y| open(q, y))
            };
            let (mut dry, mut edge) = (first.0 - 0.05, first.0);
            for _ in 0..6 {
                let mid = (dry + edge) / 2.;
                if wet(mid) {
                    edge = mid;
                } else {
                    dry = mid;
                }
            }
            let key = (has_far, edge, off);
            let better = best.is_none_or(|((f, d, o), ..)| {
                (key.0 && !f)
                    || (key.0 == f && (key.1 < d - 1e-3 || (key.1 <= d + 1e-3 && key.2 < o)))
            });
            if better {
                best = Some((key, h, hit));
            }
        }
        if let Some((_, h, hit)) = best {
            return Some(spot(h, hit, feet));
        }
    }
    // Water nearer than the first step only: under the feet.
    let y = water_height(&near, p).unwrap_or(feet.y - DEFAULT_DROP);
    Some(spot(heading, (0., y), feet))
}

/// re922: a direction's rank in [`cast_spot`]: whether its water reaches
/// past the minimum, how far its open water's edge is, how far it turns.
type Rank = (bool, f32, f32);

fn spot(heading: f32, (reach, y): (f32, f32), feet: glam::Vec3) -> CastSpot {
    CastSpot {
        heading: heading.rem_euclid(std::f32::consts::TAU),
        reach,
        drop: (feet.y - y).max(0.),
    }
}

/// re882: how far below `feet` the nearest drawn water within reach lies.
pub(super) fn water_drop(water: &[[glam::Vec3; 3]], feet: glam::Vec3) -> f32 {
    let p = glam::Vec2::new(feet.x, feet.z);
    water
        .iter()
        .filter_map(|t| {
            let top = t.iter().map(|v| v.y).fold(f32::MIN, f32::max);
            let near = reach(p, t);
            (top <= feet.y + 1.0 && top >= feet.y - DEPTH && near <= REACH)
                .then_some((near, feet.y - top))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map_or(DEFAULT_DROP, |(_, drop)| drop.max(0.))
}

const CAST_ROW: usize = 0;
const ROD_ROW: usize = 1;
const BAIT_ROW: usize = 2;
const SUPPLY_ROW: usize = 3;
const CREEL_ROW: usize = 4;
const ATTIRE_ROW: usize = 5;
const LIST_MAX: usize = 200;

fn name(id: u16) -> String {
    fish::item_name(id)
}

/// Horizontal distance from `p` to the triangle `t` (x, z).
fn reach(p: glam::Vec2, t: &[glam::Vec3; 3]) -> f32 {
    let a = t.map(|v| glam::Vec2::new(v.x, v.z));
    let cross = |o: glam::Vec2, u: glam::Vec2, v: glam::Vec2| (u - o).perp_dot(v - o);
    let d = [
        cross(a[0], a[1], p),
        cross(a[1], a[2], p),
        cross(a[2], a[0], p),
    ];
    if d.iter().all(|v| *v >= 0.) || d.iter().all(|v| *v <= 0.) {
        return 0.;
    }
    let seg = |u: glam::Vec2, v: glam::Vec2| {
        let e = v - u;
        let t = ((p - u).dot(e) / e.length_squared().max(1e-6)).clamp(0., 1.);
        (u + e * t).distance(p)
    };
    seg(a[0], a[1]).min(seg(a[1], a[2])).min(seg(a[2], a[0]))
}

/// The water report of [`FishIntent::Cast`] for `feet` over `water`.
pub(super) fn water_report(water: &[[glam::Vec3; 3]], feet: glam::Vec3) -> u8 {
    if water.is_empty() {
        return 0;
    }
    let p = glam::Vec2::new(feet.x, feet.z);
    let near = water.iter().any(|t| {
        let top = t.iter().map(|v| v.y).fold(f32::MIN, f32::max);
        top <= feet.y + 1.0 && top >= feet.y - DEPTH && reach(p, t) <= REACH
    });
    if near {
        1
    } else {
        2
    }
}

impl PlayState {
    /// The zone's drawn water as triangles (world, upward-Y).
    pub fn set_fishing_water(&mut self, layers: &[engine::water::WaterLayer]) {
        let mut out = Vec::new();
        for layer in layers {
            let v = &layer.mesh.vertices;
            for t in layer.mesh.indices.as_chunks::<3>().0 {
                let at = |i: u32| v.get(i as usize).map(|m| glam::Vec3::from(m.position));
                if let (Some(a), Some(b), Some(c)) = (at(t[0]), at(t[1]), at(t[2])) {
                    out.push([a, b, c]);
                }
            }
        }
        self.fishing_water = out;
    }
    fn fishing_water_report(&self) -> u8 {
        water_report(&self.fishing_water, self.player.position)
    }
    pub(super) fn open_fishing(&mut self) {
        self.notice = None;
        self.fishing_said = None;
        self.fishing_menu = Some(FishingMenu {
            page: FishPage::Main,
            selected: 0,
        });
    }
    pub(super) fn fishing_active(&self) -> bool {
        self.fishing_view.is_some()
    }
    /// re882: show `show` on the body (a new play unless it already shows).
    fn show_fishing(&mut self, show: Show) {
        if self.fishing_show.is_some_and(|s| s.show == show) {
            return;
        }
        let rod = self.fishing_gear().0.and_then(|r| fish::rod_model(r.id));
        let at = self.player.position;
        // re922: one spot for the whole cast (the angler cannot move).
        let spot = self
            .fishing_show
            .filter(|s| s.at == at)
            .map_or_else(|| self.fishing_cast_spot(at), |s| s.spot);
        self.fishing_show = Some(FishShow {
            show,
            play: self.clock.ticks(),
            ticks: 0.,
            rod: rod.or(self.fishing_show.and_then(|s| s.rod)),
            drop: spot.drop,
            at,
            spot,
        });
    }
    /// re922: where a cast from `at` lands: on the drawn water (see
    /// [`cast_spot`]); in a zone that draws no water near (the LandSandBoat
    /// area alone allowed the cast), on the ground before the angler.
    fn fishing_cast_spot(&self, at: glam::Vec3) -> CastSpot {
        let heading = self.player.heading;
        // Open water: no floor of the zone over it (a quay, a bridge).
        let open = |q: glam::Vec2, y: f32| {
            self.collision
                .ground(q, at.y + 1.0)
                .is_none_or(|g| g.height <= y + 0.3)
        };
        if let Some(spot) = cast_spot(&self.fishing_water, at, heading, &open) {
            return spot;
        }
        let ahead = glam::Vec2::new(at.x, at.z)
            + glam::Vec2::new(heading.sin(), heading.cos()) * FLOAT_GROUND;
        let drop = self
            .collision
            .ground(ahead, at.y + 1.0)
            .map(|g| at.y - g.height)
            .filter(|d| d.is_finite() && (-1.0..=DEPTH).contains(d))
            .unwrap_or_else(|| water_drop(&self.fishing_water, at));
        CastSpot {
            heading,
            reach: FLOAT_GROUND,
            drop,
        }
    }
    /// re882: advance the shown routine; a result ends after its play,
    /// and walking away (or leaving play) ends any.
    fn fishing_show_tick(&mut self, dt: f32) {
        let Some(mut show) = self.fishing_show else {
            return;
        };
        show.ticks += dt.clamp(0., 0.5) * 60.;
        let moved = self.player.position.distance(show.at) > 0.3;
        if moved || !self.online() || (show.show.ends() && show.ticks > RESULT_TICKS) {
            self.fishing_show = None;
            return;
        }
        self.fishing_show = Some(show);
    }
    /// re882 (verification walks): cast here, as the menu's Cast does.
    pub(crate) fn verification_fish_cast(&mut self) -> bool {
        self.fishing_menu = None;
        self.fish_cast()
    }
    /// re882 (verification walks): the line's phase ("waiting", "fight",
    /// "done", "none") and the lit arrow (-1 left, 1 right, 0 none).
    pub(crate) fn verification_fish_phase(&self) -> (&'static str, i8) {
        match self.fishing_view.as_ref().map(|v| v.phase) {
            Some(FishPhase::Waiting) => ("waiting", 0),
            Some(FishPhase::Fight(f)) => (
                "fight",
                match f.arrow {
                    Some((Dir::Left, _)) => -1,
                    Some((Dir::Right, _)) => 1,
                    None => 0,
                },
            ),
            Some(FishPhase::Done(_)) => ("done", 0),
            None => ("none", 0),
        }
    }
    /// re882 (verification walks): answer the lit arrow.
    pub(crate) fn verification_fish_answer(&mut self) {
        match self.verification_fish_phase().1 {
            -1 => self.fish_press(Dir::Left),
            1 => self.fish_press(Dir::Right),
            _ => {}
        }
    }
    /// re882 (verification walks): the shown routine and the lines.
    pub(crate) fn verification_fish_note(&self) -> String {
        let lines = self
            .fishing_view
            .as_ref()
            .map(|v| self.fish_lines(v.since))
            .unwrap_or_default();
        // re916: where the nearest drawn water is (a walk that finds no
        // water to cast at says where to go).
        let feet = self.player.position;
        let water = self
            .fishing_water
            .iter()
            .map(|t| (t[0] + t[1] + t[2]) / 3.)
            .min_by(|a, b| a.distance(feet).total_cmp(&b.distance(feet)));
        format!(
            "fishing {:?}, show {:?}, lines {lines:?}, notice {:?}, nearest water {water:?}",
            self.verification_fish_phase(),
            self.fishing_show,
            self.notice
        )
    }
    /// re922: the heading the angler's body faces while a cast shows (the
    /// float's spot; the host's own heading is unchanged).
    pub(super) fn fishing_heading(&self) -> Option<f32> {
        self.fishing_show.map(|s| s.spot.heading)
    }
    /// re882: the routine the player's body shows (`None`: not fishing).
    pub fn fishing_pose(&self) -> Option<crate::avatar::FishPose> {
        self.fishing_show.map(|s| crate::avatar::FishPose {
            show: s.show,
            started: s.play,
            ticks: s.ticks,
            rod: s.rod,
            // re922: actor space (the drawn size scales the body).
            drop: s.drop / self.player_scale.max(0.01),
            reach: Some(s.spot.reach / self.player_scale.max(0.01)),
        })
    }
    /// The lines the host pushed after `seen`, as the log shows them
    /// (re922: the opponents by name, never a raw entity id).
    pub(super) fn fish_lines(&self, seen: Option<u64>) -> Vec<String> {
        let pushed: Vec<_> = self
            .battle
            .entries()
            .iter()
            .filter(|e| seen.is_none_or(|s| e.sequence > s))
            .collect();
        self.render_battle(&pushed)
    }
    /// re922: a fishing intent. Its lines go to the log only, each its own
    /// row (re916 also set them, joined, as the field notice, which then
    /// passed into the log as one more run-together row); an open Fishing
    /// menu shows the last as its status.
    fn fish_command(&mut self, intent: FishIntent) -> bool {
        let seen = self.battle.entries().back().map(|e| e.sequence);
        let done = self.command(Command::Fish(intent));
        if self.fishing_menu.is_some() {
            if let Some(last) = self.fish_lines(seen).pop() {
                self.notice = None;
                self.fishing_said = Some(last);
            }
        }
        done
    }
    /// Cast here (the menu's Cast, the field menu's Fish, `/fish`).
    pub(super) fn fish_cast(&mut self) -> bool {
        if self.fishing_view.is_some() {
            return false;
        }
        let since = self.battle.entries().back().map(|e| e.sequence);
        let water = self.fishing_water_report();
        if self.fish_command(FishIntent::Cast { water }) {
            self.fishing_menu = None;
            self.stop_auto_attack();
            self.fishing_show = None;
            self.show_fishing(Show::Cast);
            self.fishing_view = Some(FishView {
                phase: FishPhase::Waiting,
                press: None,
                since,
                owed: 0.,
            });
            return true;
        }
        // No gear: the menu chooses it.
        let (rod, bait) = self.fishing_gear();
        if (rod.is_none() || bait.is_none()) && self.fishing_menu.is_none() {
            let notice = self.notice.clone();
            let said = self.fish_lines(since).pop();
            self.open_fishing();
            self.notice = notice;
            self.fishing_said = said;
        }
        false
    }
    /// One frame of the line and the fight.
    pub(super) fn fishing_tick(&mut self, dt: f32) {
        // A paused game holds the line: the fight must not run on unseen.
        if self.paused {
            return;
        }
        self.fishing_show_tick(dt);
        let Some(mut view) = self.fishing_view.clone() else {
            return;
        };
        // re920: knocked out, the line and the rod are gone at once (the
        // host reeled the line in; the fallen body plays no fishing routine).
        if self.health.hp == 0 {
            self.fishing_view = None;
            self.fishing_show = None;
            return;
        }
        match view.phase {
            // re920: a fight ended the line (the host reeled it in).
            FishPhase::Fight(_)
                if self.fishing_session.phase != world_core::authority::FishPhase::Hooked =>
            {
                view.phase = FishPhase::Done(2.5);
                self.show_fishing(Show::Stop);
            }
            FishPhase::Waiting => {
                let session = self.fishing_session;
                if session.phase != world_core::authority::FishPhase::Waiting {
                    view.phase = FishPhase::Done(2.5);
                    self.show_fishing(Show::Stop);
                } else if self.clock.ticks() >= session.ready_at {
                    self.fish_command(FishIntent::Check);
                    view.phase = match self.fishing_session.hook {
                        Some(hook) => {
                            self.show_fishing(Show::Bite);
                            FishPhase::Fight(Fight::new(
                                hook,
                                self.fishing_session.cast_at ^ 0x9e37_79b9,
                            ))
                        }
                        None => {
                            self.show_fishing(Show::Stop);
                            FishPhase::Done(2.5)
                        }
                    };
                }
            }
            FishPhase::Fight(mut fight) => {
                view.owed += dt.clamp(0., 0.5) * fish::TICKS_PER_SECOND as f32;
                let mut end = None;
                while view.owed >= 1. && end.is_none() {
                    view.owed -= 1.;
                    end = fight.tick(view.press.take());
                    if fight.take_warning() {
                        self.fish_command(FishIntent::Warn);
                    }
                }
                view.phase = match end {
                    Some(e) => {
                        let hook = self.fishing_session.hook;
                        self.fish_command(FishIntent::End(e));
                        self.show_fishing(result_show(e, hook));
                        FishPhase::Done(3.5)
                    }
                    None => {
                        let pulled = self.fishing_show.is_some_and(|s| {
                            matches!(s.show, Show::Fight | Show::PullLeft | Show::PullRight)
                        });
                        self.show_fishing(fight_show(fight.arrow.map(|(d, _)| d), pulled));
                        FishPhase::Fight(fight)
                    }
                };
            }
            FishPhase::Done(left) => {
                let left = left - dt;
                if left <= 0. {
                    self.fishing_view = None;
                    return;
                }
                view.phase = FishPhase::Done(left);
            }
        }
        self.fishing_view = Some(view);
    }
    /// Give up: reel in the waiting line or end the fight.
    fn fish_give_up(&mut self) {
        let Some(view) = self.fishing_view.clone() else {
            return;
        };
        match view.phase {
            FishPhase::Waiting => {
                self.fish_command(FishIntent::Stop);
                self.show_fishing(Show::Stop);
            }
            FishPhase::Fight(_) => {
                self.fish_command(FishIntent::End(FightEnd::GaveUp));
                self.show_fishing(result_show(FightEnd::GaveUp, None));
            }
            FishPhase::Done(_) => {
                self.fishing_view = None;
                return;
            }
        }
        self.fishing_view = Some(FishView {
            phase: FishPhase::Done(2.5),
            ..view
        });
    }
    fn fish_press(&mut self, dir: Dir) {
        if let Some(view) = &mut self.fishing_view {
            if matches!(view.phase, FishPhase::Fight(_)) {
                view.press = Some(dir);
            }
        }
    }
    /// Keys while the line is out.
    pub(super) fn fishing_key(&mut self, key: KeyCode) -> KeyAction {
        match key {
            KeyCode::ArrowLeft | KeyCode::KeyA | KeyCode::Numpad4 => self.fish_press(Dir::Left),
            KeyCode::ArrowRight | KeyCode::KeyD | KeyCode::Numpad6 => self.fish_press(Dir::Right),
            KeyCode::Escape | KeyCode::Backspace => self.fish_give_up(),
            KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Space => {
                if matches!(
                    self.fishing_view.as_ref().map(|v| v.phase),
                    Some(FishPhase::Done(_))
                ) {
                    self.fishing_view = None;
                }
            }
            _ => {}
        }
        KeyAction::Handled
    }
    pub(super) fn fishing_hit(&mut self, hit: Hit) -> bool {
        match hit {
            Hit::FishArrow(right) => {
                self.fish_press(if right { Dir::Right } else { Dir::Left });
                true
            }
            Hit::FishGiveUp => {
                self.fish_give_up();
                true
            }
            _ => false,
        }
    }
    fn fishing_view_modal(&self, view: &FishView) -> Modal {
        let mut lines = self.fish_lines(view.since);
        lines.retain(|l| !l.starts_with("You cast your line"));
        let (stamina, max, seconds, limit, arrow, gold, help) = match view.phase {
            FishPhase::Waiting => (
                0,
                0,
                0,
                0,
                0,
                false,
                "Waiting for a bite... | Esc: reel in".to_string(),
            ),
            FishPhase::Fight(f) => {
                let (arrow, gold) = match f.arrow {
                    Some((Dir::Left, g)) => (-1, g),
                    Some((Dir::Right, g)) => (1, g),
                    None => (0, false),
                };
                (
                    f.stamina.ceil() as u32,
                    f.max as u32,
                    f.seconds_left() as u32,
                    (f.limit / fish::TICKS_PER_SECOND) as u32,
                    arrow,
                    gold,
                    "Left / Right: follow the arrow | Esc: give up".to_string(),
                )
            }
            FishPhase::Done(_) => (0, 0, 0, 0, 0, false, "Enter: close".to_string()),
        };
        if lines.is_empty() {
            lines.push("You cast your line.".into());
        }
        Modal::Fishing {
            title: "Fishing".into(),
            lines,
            stamina,
            max,
            seconds,
            limit,
            arrow,
            gold,
            help,
            button: if matches!(view.phase, FishPhase::Done(_)) {
                "Close".into()
            } else {
                "Give up".into()
            },
        }
    }

    // ---- the Fishing menu
    fn fishing_rows(&self, menu: &FishingMenu) -> Vec<ServiceChoice> {
        let row = |id: usize, label: String, blocker: Option<String>| ServiceChoice {
            item: None,
            id: id as u8,
            label,
            blocker,
        };
        let zone = self.fishing_zone().unwrap_or(0);
        match menu.page {
            FishPage::Main => {
                let (rod, bait) = self.fishing_gear();
                let water = self.fishing_water_report();
                vec![
                    row(
                        CAST_ROW,
                        match self.fishing_area() {
                            Some(a) if a.name != "Whole Zone" => format!("Cast ({})", a.name),
                            _ => "Cast".into(),
                        },
                        self.fishing_blocker(water).map(|e| e.line()),
                    ),
                    row(
                        ROD_ROW,
                        format!(
                            "Range: {}",
                            rod.map_or("(none)".into(), |r| r.info.name.clone())
                        ),
                        None,
                    ),
                    row(
                        BAIT_ROW,
                        format!(
                            "Ammo: {}",
                            bait.map_or("(none)".into(), |b| format!(
                                "{} ({} held)",
                                b.info.name,
                                self.fish_held(b.id)
                            ))
                        ),
                        None,
                    ),
                    row(
                        SUPPLY_ROW,
                        "Fishing supplies".into(),
                        fish::shops(zone)
                            .is_empty()
                            .then(|| "No fishing shop in this area".to_string()),
                    ),
                    row(
                        CREEL_ROW,
                        format!("Fishing creel ({} kinds)", self.fishing.creel.held().len()),
                        None,
                    ),
                    row(
                        ATTIRE_ROW,
                        format!(
                            "Fishing attire ({} worn)",
                            self.fishing_attire().0.iter().filter(|i| **i != 0).count()
                        ),
                        None,
                    ),
                ]
            }
            FishPage::Attire => fish::Slot::ALL
                .into_iter()
                .map(|slot| {
                    let id = self.fishing_attire().get(slot);
                    row(
                        slot as usize,
                        format!(
                            "{}: {}",
                            slot.name(),
                            if id == 0 {
                                "(none)".to_string()
                            } else {
                                name(id)
                            }
                        ),
                        None,
                    )
                })
                .collect(),
            FishPage::AttireSlot(slot) => {
                let mut v = vec![row(0, "(none)".into(), None)];
                for (i, g) in self.attire_pieces(slot).into_iter().enumerate() {
                    v.push(row(
                        i + 1,
                        format!(
                            "{}{}{}",
                            g.info.name,
                            if g.fish > 0 {
                                format!("  (Fishing +{})", g.fish)
                            } else {
                                String::new()
                            },
                            if self.fishing_attire().0.contains(&g.id) {
                                "  (worn)"
                            } else {
                                ""
                            }
                        ),
                        None,
                    ));
                }
                v
            }
            FishPage::Rods => {
                let mut v = vec![row(0, "(no rod)".into(), None)];
                for (i, r) in self.fish_rods().into_iter().enumerate() {
                    v.push(row(
                        i + 1,
                        format!(
                            "{}{}",
                            r.info.name,
                            if r.id == self.fishing.rod {
                                "  (equipped)"
                            } else {
                                ""
                            }
                        ),
                        None,
                    ));
                }
                v
            }
            FishPage::Baits => {
                let mut v = vec![row(0, "(no bait)".into(), None)];
                for (i, b) in self.fish_baits().into_iter().enumerate() {
                    v.push(row(
                        i + 1,
                        format!(
                            "{}{} x{}{}",
                            b.info.name,
                            if b.lure() { " (lure)" } else { "" },
                            self.fish_held(b.id),
                            if b.id == self.fishing.bait {
                                "  (equipped)"
                            } else {
                                ""
                            }
                        ),
                        None,
                    ));
                }
                v
            }
            FishPage::Supplies => fish::shops(zone)
                .into_iter()
                .take(LIST_MAX)
                .enumerate()
                .map(|(i, s)| {
                    let n = Self::supply_count(s.item);
                    row(
                        i,
                        format!(
                            "{} x{n}  {} gil  ({}{})",
                            name(s.item),
                            s.price * u32::from(n),
                            s.npc,
                            if s.guild { ", guild" } else { "" }
                        ),
                        self.fishing_buy_blocker(s.item, n).map(str::to_string),
                    )
                })
                .collect(),
            FishPage::Creel => self
                .fishing
                .creel
                .held()
                .into_iter()
                .take(LIST_MAX)
                .enumerate()
                .map(|(i, (id, n))| {
                    let price = fish::item(id).and_then(|i| i.sell_price());
                    row(
                        i,
                        format!(
                            "{} x{n}{}",
                            name(id),
                            price.map_or_else(String::new, |p| format!("  (sells {p} gil)"))
                        ),
                        price.is_none().then(|| "Cannot be sold".to_string()),
                    )
                })
                .collect(),
        }
    }
    /// One rod, or a stack of bait (at most 12).
    fn supply_count(item: u16) -> u16 {
        fish::bait(item).map_or(1, |b| b.info.stack.clamp(1, 12))
    }
    fn fish_rods(&self) -> Vec<&'static fish::Rod> {
        fish::rods().filter(|r| self.fish_held(r.id) > 0).collect()
    }
    fn fish_baits(&self) -> Vec<&'static fish::Bait> {
        fish::baits().filter(|b| self.fish_held(b.id) > 0).collect()
    }
    /// re916: the held fishing gear for an attire slot.
    fn attire_pieces(&self, slot: u8) -> Vec<&'static fish::Gear> {
        let Some(slot) = fish::Slot::from_index(slot) else {
            return Vec::new();
        };
        fish::all_gear()
            .filter(|g| slot.fits(g) && self.fish_held(g.id) > 0)
            .collect()
    }
    fn fishing_summary(&self) -> String {
        let c = world_core::crafting::Craft::Fishing;
        let sky = fish::Sky::from_clock(self.clock);
        let area = self
            .fishing_area()
            .map_or("no fishing here".to_string(), |a| a.name.clone());
        let mut line = format!(
            "Fishing {} | {area} | {} {:02}:00 | {} gil",
            self.crafts.summary(c),
            sky.phase_name(),
            sky.hour,
            self.wallet.gil()
        );
        // re916: the retail daily limit's count.
        if self.session_rules.fishing_limit().is_retail() {
            let (n, _) = self.fishing_today();
            line.push_str(&format!(" | today {n}/{}", fish::extras::DAILY_CATCHES));
        }
        line
    }
    pub(super) fn fishing_modal(&self) -> Option<Modal> {
        if let Some(view) = &self.fishing_view {
            return Some(self.fishing_view_modal(view));
        }
        let menu = self.fishing_menu?;
        let rows = self.fishing_rows(&menu);
        let selected = menu.selected.min(rows.len().saturating_sub(1) as u16);
        let (title, help) = match menu.page {
            FishPage::Main => (
                "Fishing",
                "Enter: choose | stand at the water's edge with a rod and bait",
            ),
            FishPage::Rods => ("Range (rods)", "Enter: equip the rod"),
            FishPage::Baits => ("Ammo (bait and lures)", "Enter: equip it"),
            FishPage::Supplies => ("Fishing supplies", "Enter: buy"),
            FishPage::Creel => ("Fishing creel", "Enter: sell one"),
            FishPage::Attire => ("Fishing attire", "Enter: choose a piece for the slot"),
            FishPage::AttireSlot(_) => ("Fishing attire", "Enter: wear it"),
        };
        let mut lines = vec![self.fishing_summary(), help.to_string()];
        if let Some(notice) = self.notice.as_ref().or(self.fishing_said.as_ref()) {
            lines.insert(0, notice.clone());
        }
        Some(Modal::Warp {
            title: title.into(),
            lines,
            selected,
            rows,
        })
    }
    fn fish_go(&mut self, page: FishPage, selected: u16) {
        if let Some(menu) = &mut self.fishing_menu {
            menu.page = page;
            menu.selected = selected;
        }
    }
    fn fishing_action(&mut self, index: usize) -> bool {
        let Some(menu) = self.fishing_menu else {
            return false;
        };
        let zone = self.fishing_zone().unwrap_or(0);
        match menu.page {
            FishPage::Main => match index {
                CAST_ROW => self.fish_cast(),
                ROD_ROW => {
                    self.fish_go(FishPage::Rods, 0);
                    true
                }
                BAIT_ROW => {
                    self.fish_go(FishPage::Baits, 0);
                    true
                }
                SUPPLY_ROW => {
                    self.fish_go(FishPage::Supplies, 0);
                    true
                }
                CREEL_ROW => {
                    self.fish_go(FishPage::Creel, 0);
                    true
                }
                ATTIRE_ROW => {
                    self.fish_go(FishPage::Attire, 0);
                    true
                }
                _ => false,
            },
            FishPage::Attire => {
                let Ok(slot) = u8::try_from(index) else {
                    return false;
                };
                if fish::Slot::from_index(slot).is_none() {
                    return false;
                }
                self.fish_go(FishPage::AttireSlot(slot), 0);
                true
            }
            FishPage::AttireSlot(slot) => {
                let item = match index {
                    0 => 0,
                    i => match self.attire_pieces(slot).get(i - 1) {
                        Some(g) => g.id,
                        None => return false,
                    },
                };
                let done = self.fish_command(FishIntent::Wear { slot, item });
                self.fish_go(FishPage::Attire, u16::from(slot));
                done
            }
            FishPage::Rods => {
                let rod = match index {
                    0 => 0,
                    i => match self.fish_rods().get(i - 1) {
                        Some(r) => r.id,
                        None => return false,
                    },
                };
                let bait = self.fishing_gear().1.map_or(0, |b| b.id);
                let done = self.fish_command(FishIntent::Gear { rod, bait });
                self.fish_go(FishPage::Main, ROD_ROW as u16);
                done
            }
            FishPage::Baits => {
                let bait = match index {
                    0 => 0,
                    i => match self.fish_baits().get(i - 1) {
                        Some(b) => b.id,
                        None => return false,
                    },
                };
                let rod = self.fishing_gear().0.map_or(0, |r| r.id);
                let done = self.fish_command(FishIntent::Gear { rod, bait });
                self.fish_go(FishPage::Main, BAIT_ROW as u16);
                done
            }
            FishPage::Supplies => {
                let Some(s) = fish::shops(zone).get(index).copied() else {
                    return false;
                };
                let count = Self::supply_count(s.item);
                if let Some(why) = self.fishing_buy_blocker(s.item, count) {
                    self.set_notice(Some(why.into()));
                    return false;
                }
                self.fish_command(FishIntent::Buy {
                    item: s.item,
                    count,
                })
            }
            FishPage::Creel => {
                let Some((id, _)) = self.fishing.creel.held().get(index).copied() else {
                    return false;
                };
                self.fish_command(FishIntent::Sell { item: id, count: 1 })
            }
        }
    }
    pub(super) fn fishing_menu_key(&mut self, key: KeyCode) -> KeyAction {
        let Some(menu) = self.fishing_menu else {
            return KeyAction::Handled;
        };
        let last = self.fishing_rows(&menu).len().saturating_sub(1) as u16;
        match key {
            KeyCode::Escape => {
                self.notice = None;
                self.fishing_said = None;
                match menu.page {
                    FishPage::Main => self.fishing_menu = None,
                    FishPage::Rods => self.fish_go(FishPage::Main, ROD_ROW as u16),
                    FishPage::Baits => self.fish_go(FishPage::Main, BAIT_ROW as u16),
                    FishPage::Supplies => self.fish_go(FishPage::Main, SUPPLY_ROW as u16),
                    FishPage::Creel => self.fish_go(FishPage::Main, CREEL_ROW as u16),
                    FishPage::Attire => self.fish_go(FishPage::Main, ATTIRE_ROW as u16),
                    FishPage::AttireSlot(slot) => self.fish_go(FishPage::Attire, u16::from(slot)),
                }
            }
            KeyCode::ArrowUp | KeyCode::KeyW => {
                self.fish_go(menu.page, menu.selected.min(last).saturating_sub(1));
            }
            KeyCode::ArrowDown | KeyCode::KeyS => {
                self.fish_go(menu.page, (menu.selected + 1).min(last));
            }
            KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Space => {
                let rows = self.fishing_rows(&menu);
                if let Some(r) = rows.get(usize::from(menu.selected.min(last))) {
                    if r.blocker.is_none() {
                        self.fishing_action(usize::from(r.id));
                    } else {
                        self.set_notice(r.blocker.clone());
                    }
                }
            }
            _ => {}
        }
        KeyAction::Handled
    }
    pub(super) fn fishing_menu_hit(&mut self, shown: &Modal, hit: Hit) -> bool {
        match hit {
            Hit::PassageAction(id)
                if matches!(shown, Modal::Warp { rows, .. }
                    if rows.iter().any(|r| r.id == id && r.blocker.is_none())) =>
            {
                if let Some(menu) = self.fishing_menu {
                    let rows = self.fishing_rows(&menu);
                    if let Some(at) = rows.iter().position(|r| r.id == id) {
                        self.fish_go(menu.page, at as u16);
                    }
                }
                self.fishing_action(usize::from(id))
            }
            Hit::PassageClose => self.fishing_menu_key(KeyCode::Escape) == KeyAction::Handled,
            _ => false,
        }
    }
}

#[cfg(test)]
#[path = "fishing_tests.rs"]
mod tests;
