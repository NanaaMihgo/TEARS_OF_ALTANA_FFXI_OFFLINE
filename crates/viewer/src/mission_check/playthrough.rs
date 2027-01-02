//! `--playthrough <NEW output> <catalog> <nation> [<line>...]`: one character
//! of a nation goes through that nation's missions, or through the lines
//! named, in a built game, without a window, the
//! way a player does: it asks the rules what is open now, goes to the area
//! over its real border, walks to the person or the place, talks, plays the
//! original event to its end, fights what there is to fight, saves, and loads
//! the save from disk after every step.
//!
//! What it does not claim: the character starts at the rank cap's level with
//! shop gear, its HP is filled during fights and the monsters have the
//! gentlest settings, so nothing here says a fight is fair. An item a step
//! asks for is handed over by the tool. A long way to another region is taken
//! as the map menu takes it, to the area next to the one wanted; the last
//! border is walked through. Where no way on foot is found, the report says so
//! (`PLACED`) and the character is set down beside its target.
use super::*;
use glam::Vec3Swizzles;
use std::collections::BTreeMap;
use std::path::PathBuf;
use world_core::authority::{Checkpoint, State};
use world_core::campaign::Campaign;
use world_core::interaction::Conversation;
use world_core::navigation::Reach;
use world_core::quest_guide as guide;
use world_core::story_beats as sb;
use world_host::connections::{zone_lines::ZoneLine, Exit};

const TICK: f32 = 1. / 60.;
/// Areas kept loaded: the two a border joins and the ones just left.
const KEPT: usize = 5;
/// How many of a line's steps one run takes before it gives up.
const MOST_STEPS: usize = 400;
const CAMERA: world_host::save::Camera = world_host::save::Camera {
    yaw: 0.,
    pitch: 0.35,
    distance: 6.,
};

/// A mission line by the name it is asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Line {
    Nation(Campaign),
    Story(sb::Line),
    /// A line whose next step is its journal page's text, by the name of its
    /// group in the journal.
    Journal(&'static str),
}

const LINES: [(&str, Line); 13] = [
    ("sandoria", Line::Nation(Campaign::SanDoria)),
    ("bastok", Line::Nation(Campaign::Bastok)),
    ("windurst", Line::Nation(Campaign::Windurst)),
    ("zilart", Line::Story(sb::Line::Zilart)),
    ("promathia", Line::Story(sb::Line::Promathia)),
    ("ahturhgan", Line::Story(sb::Line::AhtUrhgan)),
    ("wotg", Line::Journal("Goddess")),
    ("acp", Line::Journal("Crystalline")),
    ("amk", Line::Journal("Kupo")),
    ("asa", Line::Journal("Shantotto")),
    ("abyssea", Line::Journal("Abyssea")),
    ("soa", Line::Journal("Adoulin")),
    ("rov", Line::Journal("Rhapsodies")),
];

/// Something to do in an area.
#[derive(Clone, Debug)]
enum Act {
    /// Arriving is all.
    Arrive,
    Talk(u32),
    /// Walk to the place.
    Spot(Vec3, f32),
    /// Defeat one of this name.
    Defeat(String),
    /// Whoever the text names.
    Named(guide::Hint),
}
#[derive(Clone, Debug)]
struct Goal {
    zone: u16,
    act: Act,
    /// What the rules say about it, for the report.
    text: String,
    /// What the tool hands over first.
    items: Vec<u16>,
    gil: u32,
    /// The nation rank it asks for.
    rank: u8,
}

/// The records a mission moves, as text: any difference is progress.
fn mark(c: &Checkpoint) -> String {
    use world_core::inventory::Item;
    let all = format!(
        "{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}",
        c.nation_mission,
        // What San d'Oria's missions ask their monsters and the mine for.
        [
            Item::OrcishAxe,
            Item::OrcishMailScales,
            Item::MineGravel,
            Item::MythrilSand,
            Item::ParanaShield,
            Item::DelkfuttKey,
            Item::QuadavCharm,
            Item::QuadavAuguryShell,
        ]
        .map(|i| c.inventory.count(i)),
        c.other_nations,
        c.royal_mission,
        c.rank_seven,
        c.finale,
        c.windurst_experiment,
        c.windurst_charge,
        c.zilart,
        c.battlefields,
        c.cop,
        c.cop_battlefields,
        c.aht,
        c.aht_battlefields,
        c.wotg,
        c.soa,
        c.acp,
        c.amk,
        c.asa,
        c.rov,
        c.abyssea,
        c.key_items,
    );
    // A battle's clock is no progress.
    let mut out = String::new();
    let mut rest = all.as_str();
    while let Some((head, tail)) = rest.split_once("active: Some((") {
        let (index, tail) = tail.split_once(',').unwrap_or((tail, ""));
        out += head;
        out += "active: Some((";
        out += index;
        rest = tail.trim_start_matches(|c: char| c == ' ' || c.is_ascii_digit());
    }
    out + rest
}

/// The lines in which two printed values differ.
fn differences(a: &str, b: &str) -> Vec<String> {
    let mut count: BTreeMap<&str, i32> = BTreeMap::new();
    a.lines().for_each(|l| *count.entry(l).or_default() += 1);
    b.lines().for_each(|l| *count.entry(l).or_default() -= 1);
    count
        .into_iter()
        .filter(|(_, n)| *n != 0)
        .map(|(l, n)| format!("{} {}", if n > 0 { '-' } else { '+' }, l.trim()))
        .take(12)
        .collect()
}

/// What the character's scenes have shown so far.
#[derive(Default)]
struct Seen {
    log: u64,
    maw: Option<u64>,
    sandoria: Option<u64>,
    resident: Option<u64>,
}

/// One scene to play.
struct Scene {
    zone: u16,
    file: u16,
    event: u16,
    params: [i32; 8],
    mission: bool,
    receipt: Option<u64>,
}

struct Run<'a> {
    areas: Areas,
    /// Every area of the catalog: number and scene.
    places: Vec<(u16, u64)>,
    events: &'a asset_cache::events::Events,
    root: PathBuf,
    output: PathBuf,
    host: Option<Host>,
    entry: Option<world_host::identity::CharacterEntry>,
    recent: Vec<u16>,
    seen: Seen,
    /// The menus' answers to try, in order, before the usual ones.
    picks: Vec<usize>,
    report: Vec<String>,
    scenes: usize,
    walked: f32,
    faults: usize,
    /// How deep the search for another way to a place is: an area's far side
    /// may be reached through its neighbour's.
    seeking: u8,
    /// Whether the way is followed to its very corners.
    careful: bool,
    /// Spots the character hung at on its way, by area.
    barred: Vec<(u16, world_core::collision::BodyObstacle)>,
    /// What is reached on foot from an area's entrances.
    fills: BTreeMap<(u16, [i32; 3]), Reach>,
}

/// A way inside an area that is taken, not walked.
#[derive(Clone)]
struct Way {
    /// Where it is taken from.
    at: Vec<Vec3>,
    to: Vec3,
    take: Take,
}
#[derive(Clone)]
enum Take {
    /// By stepping there; the row of the menu it may ask with.
    Onto(Vec3, i32),
    /// By examining somebody or something.
    Examine(u32, i32),
    Ride(world_core::lifts::Lift),
}
impl Take {
    fn name(&self) -> String {
        match self {
            Take::Onto(at, _) => format!("the way from {at:.1}"),
            Take::Examine(id, _) => format!("the way of {id:#x}"),
            Take::Ride(_) => "the lift".into(),
        }
    }
}

/// The way `fill` takes to `p` on its own floor, and its metres. A fill
/// itself counts a place as reached from 3 m about it, above and below.
fn way_onto(fill: &Reach, p: Vec3) -> Option<(f32, Vec<Vec3>)> {
    fill.distance_to(p + Vec3::Y * 2.2)?;
    let across = |c: Vec3| (c - p).xz().length();
    let (cell, _) = fill
        .cells()
        .filter(|(c, _)| (c.y - p.y).abs() < 1.2 && across(*c) < 2.)
        .min_by(|a, b| across(a.0).total_cmp(&across(b.0)))?;
    Some((fill.distance_to(cell)? + across(cell), fill.way_to(cell)?))
}

/// Whether `fill` comes to `p` on its own floor.
fn level(fill: &Reach, p: Vec3) -> bool {
    way_onto(fill, p).is_some()
}

/// The directions of a trigger box's own x and z sides.
fn sides(l: &ZoneLine) -> (Vec3, Vec3) {
    let (s, c) = l.yaw.sin_cos();
    (Vec3::new(c, 0., -s), Vec3::new(s, 0., c))
}

fn rules() -> world_core::session_rules::Rules {
    world_core::session_rules::Rules::new(100, 1000, 100, 0, 200, 0, 100).with_hp(0, 0)
}

impl Run<'_> {
    fn host(&self) -> &Host {
        self.host.as_ref().expect("a session")
    }
    fn host_mut(&mut self) -> &mut Host {
        self.host.as_mut().expect("a session")
    }
    fn state(&self) -> &State {
        self.host().state()
    }
    fn zone(&self) -> u16 {
        guide::here(self.state()).unwrap_or(0)
    }
    fn say(&mut self, line: String) {
        println!("{line}");
        self.report.push(line);
        let _ = std::fs::write(self.output.join("report.txt"), self.report.join("\n"));
    }
    fn fault(&mut self, line: String) {
        self.faults += 1;
        self.say(format!("FAULT {line}"));
    }
    fn scene_of(&self, zone: u16) -> Option<u64> {
        self.places.iter().find(|p| p.0 == zone).map(|p| p.1)
    }
    fn zone_of(&self, scene: u64) -> Option<u16> {
        self.places.iter().find(|p| p.1 == scene).map(|p| p.0)
    }
    /// The rules of `zone`, its area loaded and older ones let go.
    fn authority(&mut self, zone: u16) -> Result<world_core::authority::Authority, String> {
        self.recent.retain(|z| *z != zone);
        self.recent.push(zone);
        let old = self.recent.len().saturating_sub(KEPT);
        self.recent.drain(..old);
        let kept = self.recent.clone();
        self.areas.by_zone.retain(|z, _| kept.contains(z));
        let z = self.areas.zone(zone)?;
        z.content.authority(&z.terrain, z.scene)
    }
    /// A new area or a loaded save: its scenes count from the start.
    fn arrived(&mut self) -> Result<(), String> {
        self.host_mut().set_session_rules(rules());
        self.seen = Seen::default();
        self.settle(30)?;
        self.play_scenes()?;
        Ok(())
    }
    fn settle(&mut self, ticks: u32) -> Result<(), String> {
        for _ in 0..ticks {
            self.host_mut().advance(TICK)?;
        }
        Ok(())
    }

    /// Save, and load the save from disk as the title screen does.
    fn save_and_load(&mut self) -> Result<(), String> {
        let zone = self.zone();
        let scene = self.scene_of(zone).ok_or("no scene")?;
        let store = SaveStore::new(&self.root, scene);
        // Standing still, as saving asks.
        self.stop()?;
        for wait in 0..40 {
            match self.host_mut().save(&store, CAMERA) {
                Ok(()) => break,
                Err(e) if wait == 39 => return Err(format!("the game cannot be saved: {e}")),
                Err(_) => self.settle(30)?,
            }
        }
        let before = self.host().checkpoint();
        self.host = None;
        self.entry = None;
        let root = self.root.clone();
        let (host, entry) = self.areas.continued(&root, zone).map_err(|e| {
            format!(
                "the save does not load: {e} (area {zone}, at {:.2}, {:?})",
                before.position, before.motion
            )
        })?;
        (self.host, self.entry) = (Some(host), Some(entry));
        let after = self.host().checkpoint();
        if mark(&before) != mark(&after) {
            let d = differences(
                &mark(&before).replace('|', "\n"),
                &mark(&after).replace('|', "\n"),
            );
            self.fault(format!(
                "the loaded save differs in its missions: {}",
                d.join(" ;; ")
            ));
        }
        self.arrived()
    }

    fn stop(&mut self) -> Result<(), String> {
        send(
            self.host_mut(),
            Command::Input {
                movement: Vec2::ZERO,
                yaw: 0.,
            },
        )?;
        self.settle(2)
    }

    /// Put the character down at the first of `at` the rules accept.
    fn place(&mut self, at: &[Vec3]) -> Result<(), String> {
        let cp = self.host().checkpoint();
        for p in at {
            let mut c = cp.clone();
            c.position = *p;
            if self.host_mut().restore_checkpoint(c).is_ok() {
                return self.arrived();
            }
        }
        Err("nowhere to stand beside it".into())
    }

    /// The client's own trigger boxes of the way `exit`; none where the way is
    /// the engine's and its plane holds.
    fn lines_of(&self, exit: Exit) -> Vec<ZoneLine> {
        let lines = self.areas.graph.zone_lines();
        lines
            .filter(|(e, _)| {
                !exit.local_portal()
                    && (e.source(), e.destination()) == (exit.source(), exit.destination())
            })
            .map(|(_, l)| *l)
            .collect()
    }

    /// Bodies over the trigger boxes and just past the other borders of the
    /// area: a way to somewhere else in it does not lead over one. A plane
    /// is crossed one way only, so one is no hindrance from outside.
    fn borders(&self, from: Vec3) -> Vec<world_core::collision::BodyObstacle> {
        const RADIUS: f32 = 1.2;
        let here = self.scene_of(self.zone());
        let mut row = Vec::new();
        for (_, l) in self.areas.graph.zone_lines() {
            if Some(l.source) != here {
                continue;
            }
            let (x, z) = sides(l);
            let half = Vec2::new(l.scale.x, l.scale.z) / 2.;
            let r = half.min_element().min(3.);
            let steps = |h: f32| ((h - r) / (0.8 * r)).ceil().max(0.) as i32;
            let at = |h: f32, i: i32| (h - r) * i as f32 / steps(h).max(1) as f32;
            for i in -steps(half.x)..=steps(half.x) {
                for k in -steps(half.y)..=steps(half.y) {
                    let bottom = l.centre.y - l.scale.y / 2.;
                    let on = l.centre + x * at(half.x, i) + z * at(half.y, k);
                    row.push(world_core::collision::BodyObstacle {
                        // A body is in the way of whoever's head reaches it.
                        feet: on.with_y(bottom + 1.8),
                        radius: (r - 0.3).max(0.1),
                        height: (l.scale.y - 1.8).max(0.1),
                    });
                }
            }
        }
        for e in self.areas.graph.edges() {
            if Some(e.source()) != here || !e.walked() || self.areas.graph.owned(*e) {
                continue;
            }
            let ((middle, outward), (ends, band)) = (e.map_hint(), e.plane_ends());
            if (from - middle).dot(outward) >= 0. {
                continue;
            }
            let n = (ends[0].distance(ends[1]) / RADIUS).ceil().clamp(1., 60.) as usize;
            for i in 0..=n {
                let at = ends[0].lerp(ends[1], i as f32 / n as f32) + outward * (RADIUS + 0.4);
                row.push(world_core::collision::BodyObstacle {
                    feet: at.with_y(band[0]),
                    radius: RADIUS,
                    height: band[1] - band[0],
                });
            }
        }
        row
    }

    /// Closed doors that stay shut and the area's borders, as bodies in the
    /// way of somebody at `from`.
    fn shut(&self, from: Vec3) -> Vec<world_core::collision::BodyObstacle> {
        let doors = &self.state().field_doors;
        doors
            .doors()
            .iter()
            .filter(|d| d.locked && !doors.is_open(d.id) && !d.is_lever() && !d.is_lid())
            .flat_map(|d| d.obstacles())
            .chain(self.borders(from))
            .chain(
                (self.barred.iter())
                    .filter(|b| b.0 == self.zone())
                    .map(|b| b.1),
            )
            .collect()
    }

    /// Remember that there is no getting on from here toward `to`: the next
    /// way goes around it, as a player would go around a kerb to its stairs.
    fn bar(&mut self, to: Vec3) {
        let at = self.state().player.position;
        let ahead = (to - at).with_y(0.).normalize_or_zero();
        let spot = world_core::collision::BodyObstacle {
            feet: at + ahead * 0.7,
            radius: 0.3,
            height: 1.,
        };
        self.barred.push((self.zone(), spot));
    }

    /// Walk to one of `goals`, opening the doors on the way. The metres
    /// walked, or why it does not work.
    fn walk_to(&mut self, goals: &[Vec3]) -> Result<f32, String> {
        /// How often a way is looked for around a spot the character hangs at.
        const AROUND: usize = 10;
        match self.walk_by(goals, false) {
            Err(why) if why.starts_with("stuck") || why.starts_with("did not") => {
                let mut last = String::new();
                for _ in 0..AROUND {
                    match self.walk_by(goals, true) {
                        Err(e) if e.starts_with("stuck") => last = e,
                        Err(e) => return Err(format!("{why}; then {e}")),
                        walked => return walked,
                    }
                }
                Err(format!("{why}; then {last}"))
            }
            Err(why) if why.starts_with("no way") && self.seeking < 2 => {
                self.seeking += 1;
                let found = self.another_way(goals);
                self.seeking -= 1;
                found?.ok_or(why)
            }
            other => other,
        }
    }

    /// By the ways inside the area that are taken and not walked (ladders,
    /// teleporters, lifts), or from another of its entrances, or over a spot
    /// the fill does not get across: the metres walked at last.
    fn another_way(&mut self, goals: &[Vec3]) -> Result<Option<f32>, String> {
        let from = self.state().player.position;
        let deep = self.seeking;
        log::debug!(
            "another way in {} from {from:.1}, depth {deep}",
            self.zone()
        );
        if let Some(plan) = self.plan(from, goals) {
            match self.carry_out(plan, goals) {
                Ok(metres) => return Ok(Some(metres)),
                Err(why) => self.say(format!("NOTE a way taken did not work: {why}")),
            }
        }
        if let Some(metres) = self.bridge(goals, 0)? {
            return Ok(Some(metres));
        }
        let zone = self.zone();
        let here = self.scene_of(zone);
        let outside: Vec<Exit> = (self.areas.graph.edges().iter().copied())
            .filter(|e| Some(e.destination()) == here && e.walked())
            .filter(|e| Some(e.source()) != here)
            .collect();
        let mut known = vec![self.fill_from(from)];
        for e in outside {
            let Some(from) = self.zone_of(e.source()) else {
                continue;
            };
            let gates: Vec<Option<ZoneLine>> = match self.lines_of(e) {
                lines if lines.is_empty() => vec![None],
                lines => lines.into_iter().map(Some).collect(),
            };
            for gate in gates {
                let at = gate.map_or(e.arrival_hint().0, |l| l.arrival);
                // Part of a floor looked at already.
                let here = |k: &(u16, [i32; 3])| k.0 == zone && level(&self.fills[k], at);
                if known.iter().any(here) {
                    continue;
                }
                let Some(plan) = self.plan(at, goals) else {
                    known.push(self.fill_from(at));
                    continue;
                };
                log::debug!("area {zone} could be entered at {at:.1} from {from}");
                let crossed = self.cross_at(e, from, gate);
                log::debug!("entered from {from}: {crossed:?}");
                if crossed.is_ok() && self.zone() == zone {
                    if let Ok(metres) = self.carry_out(plan, goals) {
                        self.say(format!("NOTE reached from area {from} only"));
                        return Ok(Some(metres));
                    }
                }
                if self.zone() != zone {
                    self.warp(zone)?;
                }
            }
        }
        Ok(None)
    }

    /// The ways inside the area that are taken and not walked.
    fn ways(&self) -> Vec<Way> {
        let zone = self.zone();
        let here = self.scene_of(zone);
        let mut out = Vec::new();
        for p in sb::passages().iter().filter(|p| p.zone == zone) {
            let (at, take) = if p.actor == 0 {
                (
                    self.within(p.at, p.radius * 0.5),
                    Take::Onto(p.at, p.answer),
                )
            } else {
                (self.within(p.at, 1.8), Take::Examine(p.actor, p.answer))
            };
            out.push(Way { at, to: p.to, take });
        }
        for e in self.areas.graph.edges() {
            if (Some(e.source()), Some(e.destination())) == (here, here) && e.walked() {
                let (on, _) = e.map_hint();
                out.push(Way {
                    at: self.within(on, 1.5),
                    to: e.arrival_hint().0,
                    take: Take::Onto(on, 0),
                });
            }
        }
        for lift in self.state().lifts.lifts() {
            for stop in 0..2 {
                let to = self.landing(lift, 1 - stop);
                out.extend(to.first().map(|to| Way {
                    at: self.landing(lift, stop),
                    to: *to,
                    take: Take::Ride(lift.clone()),
                }));
            }
        }
        out
    }

    /// What the character reaches on foot from `at`, kept for later.
    fn fill_from(&mut self, at: Vec3) -> (u16, [i32; 3]) {
        let key = (self.zone(), at.round().as_ivec3().to_array());
        if !self.fills.contains_key(&key) {
            let world = self.state().collision.clone();
            let floor = world.ground(at.xz(), at.y + 1.5);
            let on = floor.map_or(at, |h| at.with_y(h.height));
            let fill = Reach::by_player(&world, on, &self.shut(on), &[], 1., (6000., 700_000));
            log::debug!("{} cells in {} from {on:.1}", fill.len(), key.0);
            self.fills.insert(key, fill);
        }
        key
    }

    /// The ways to take, in order, to walk from `from` to one of `goals`.
    fn plan(&mut self, from: Vec3, goals: &[Vec3]) -> Option<Vec<Way>> {
        let ways = self.ways();
        let mut taken = vec![false; ways.len()];
        let mut open = std::collections::VecDeque::from([(from, Vec::<usize>::new())]);
        while let Some((at, path)) = open.pop_front() {
            let key = self.fill_from(at);
            let fill = &self.fills[&key];
            if goals.iter().any(|g| level(fill, *g)) {
                return Some(path.into_iter().map(|i| ways[i].clone()).collect());
            }
            for (i, w) in ways.iter().enumerate() {
                if !taken[i] && w.at.iter().any(|p| level(fill, *p)) {
                    taken[i] = true;
                    let path = path.iter().copied().chain([i]).collect();
                    open.push_back((w.to, path));
                }
            }
        }
        None
    }

    fn carry_out(&mut self, plan: Vec<Way>, goals: &[Vec3]) -> Result<f32, String> {
        for way in plan {
            match &way.take {
                Take::Ride(lift) => {
                    if !self.ride(lift)? {
                        return Err("the lift".into());
                    }
                }
                Take::Examine(id, answer) => {
                    self.approach(*id, 1.2)?;
                    self.stop()?;
                    self.picks = vec![*answer as usize];
                    send(self.host_mut(), Command::SelectTarget(Some(*id)))?;
                    send(self.host_mut(), Command::Interact)?;
                    let told = self.scenes_left_open();
                    self.picks.clear();
                    told?;
                }
                Take::Onto(on, answer) => {
                    self.walk_by(&way.at, false)?;
                    self.picks = vec![*answer as usize];
                    self.edge_to(*on)?;
                    self.settle(30)?;
                    let told = self.scenes_left_open();
                    self.picks.clear();
                    told?;
                }
            }
            self.settle(20)?;
            let at = self.state().player.position;
            if at.distance(way.to) > 8. {
                return Err(format!(
                    "{} leads to {at:.1}, not to {:.1}",
                    way.take.name(),
                    way.to
                ));
            }
        }
        self.walk_by(goals, false)
    }

    /// Where the floor walked from here and the floor about the goal come
    /// near each other, the character's own walking decides.
    fn bridge(&mut self, goals: &[Vec3], over: u8) -> Result<Option<f32>, String> {
        let Some(goal) = goals.first().copied() else {
            return Ok(None);
        };
        let from = self.state().player.position;
        let (start, far) = (self.fill_from(from), self.fill_from(goal));
        let near: Vec<Vec3> = self.fills[&start].cells().map(|(p, _)| p).collect();
        let far: Vec<Vec3> = self.fills[&far].cells().map(|(p, _)| p).collect();
        let mut by_place: BTreeMap<[i32; 2], Vec<Vec3>> = BTreeMap::new();
        let place = |p: Vec3| [(p.x / 4.).floor() as i32, (p.z / 4.).floor() as i32];
        for p in &near {
            by_place.entry(place(*p)).or_default().push(*p);
        }
        let mut brinks: Vec<(f32, Vec3, Vec3)> = Vec::new();
        for p in &far {
            let [x, z] = place(*p);
            let about = (-1..=1).flat_map(|i| (-1..=1).map(move |k| [x + i, z + k]));
            let close = about
                .filter_map(|c| by_place.get(&c))
                .flatten()
                .map(|q| (q.distance(*p), *q))
                .min_by(|a, b| a.0.total_cmp(&b.0));
            let (d, q) = close.unwrap_or((f32::MAX, *p));
            brinks.push((d, q, *p));
        }
        // Floor both fills hold is no brink; the one with the most floor
        // beyond it is the way on.
        let beyond: Vec<Vec3> = brinks.iter().filter(|b| b.0 > 1.15).map(|b| b.2).collect();
        brinks.retain(|(d, ..)| *d > 1.15 && *d < 4.5);
        let block = |p: Vec3| (p / 6.).floor().as_ivec3().to_array();
        let mut counted: BTreeMap<[i32; 3], usize> = BTreeMap::new();
        for p in beyond {
            *counted.entry(block(p)).or_default() += 1;
        }
        let much = |p: &Vec3| counted.get(&block(*p)).copied().unwrap_or(0);
        brinks.sort_by_cached_key(|b| (std::cmp::Reverse(much(&b.2) / 8), (b.0 * 10.) as i32));
        let mut tried: Vec<Vec3> = Vec::new();
        for (_, q, p) in brinks {
            if tried.len() >= 12 {
                break;
            }
            if tried.iter().any(|t| t.distance(p) < 2.) {
                continue;
            }
            tried.push(p);
            log::debug!("a brink in {} from {q:.1} to {p:.1}", self.zone());
            if self.walk_by(&[q], false).is_err() {
                continue;
            }
            self.edge_to(q)?;
            let _ = self.step_to(p);
            self.edge_to(p)?;
            self.settle(10)?;
            let at = self.state().player.position;
            log::debug!("walked at it to {at:.1}");
            if at.distance(p) < 1.2 {
                let mut on = self.walk_by(goals, false).ok();
                let known = self.fills[&start].cells().any(|(c, _)| c.distance(at) < 1.);
                if on.is_none() && over < 2 && !known {
                    // A second such spot behind the first.
                    on = self.bridge(goals, over + 1)?;
                }
                if on.is_some() {
                    self.say(format!("NOTE walked over from {q:.1} to {p:.1}"));
                    return Ok(on);
                }
            }
        }
        Ok(None)
    }

    /// Before the gates of `lift` at its stop `stop`.
    fn landing(&self, lift: &world_core::lifts::Lift, stop: usize) -> Vec<Vec3> {
        let world = &self.state().collision;
        let gates = lift.gates.iter().filter(|(_, s)| *s == stop);
        gates
            .flat_map(|(d, _)| {
                let out = (d.centre.xz() - lift.centre.xz()).normalize_or_zero();
                [1.2, 1.8, 2.4].map(|far| d.centre.xz() + out * far)
            })
            .filter_map(|at| {
                let floor = world.ground(at, lift.stops[stop] + 1.)?.height;
                ((floor - lift.stops[stop]).abs() < 0.8).then(|| at.extend(floor).xzy())
            })
            .collect()
    }

    /// Ride `lift` to its other floor; `false` where its landing cannot be
    /// walked to from here.
    fn ride(&mut self, lift: &world_core::lifts::Lift) -> Result<bool, String> {
        use world_core::lifts::{Place, CYCLE_TICKS};
        let y = self.state().player.position.y;
        let near = usize::from((lift.stops[1] - y).abs() < (lift.stops[0] - y).abs());
        let goals = self.landing(lift, near);
        // A railing stands on some sides of the shaft.
        let mut walked = Err("no landing".to_string());
        for goal in &goals {
            walked = self.walk_by(std::slice::from_ref(goal), false);
            if !matches!(&walked, Err(why) if why.starts_with("stuck") || why.starts_with("did not"))
            {
                break;
            }
        }
        if let Err(why) = walked {
            self.say(format!("NOTE no lift: {} landings, {why}", goals.len()));
            return Ok(false);
        }
        let waits = |r: &mut Self, stop: usize| -> Result<bool, String> {
            for _ in 0..3 * CYCLE_TICKS / 20 {
                if lift.place(r.state().clock.ticks()) == Place::At(stop) {
                    return Ok(true);
                }
                r.settle(20)?;
            }
            Ok(false)
        };
        for _ in 0..3 {
            if !waits(self, near)? {
                return Ok(false);
            }
            let middle = lift.centre.with_y(lift.stops[near]);
            self.settle(20)?;
            self.edge_to(middle)?;
            if lift.over(self.state().player.position) {
                break;
            }
        }
        if !lift.over(self.state().player.position) || !waits(self, 1 - near)? {
            return Ok(false);
        }
        self.settle(20)?;
        let middle = self.state().player.position;
        for off in self.landing(lift, 1 - near) {
            self.edge_to(off)?;
            let at = self.state().player.position;
            if !lift.over(at) && (at.y - lift.stops[1 - near]).abs() < 1. {
                return Ok(true);
            }
            self.edge_to(middle)?;
        }
        self.say("NOTE no lift: nowhere to step off".into());
        Ok(false)
    }
    fn walk_by(&mut self, goals: &[Vec3], careful: bool) -> Result<f32, String> {
        let from = self.state().player.position;
        if goals.iter().any(|g| g.distance(from) < 0.6) {
            return Ok(0.);
        }
        let shut = self.shut(from);
        let world = self.state().collision.clone();
        // A fill counts a place as reached from 3 m below it. Asked for 2.2 m
        // higher it has to come to the place's own floor.
        let raised: Vec<Vec3> = goals.iter().map(|g| *g + Vec3::Y * 2.2).collect();
        let near = |r: &Reach| {
            goals
                .iter()
                .filter_map(|g| way_onto(r, *g).map(|(metres, way)| (metres, *g, way)))
                .min_by(|a, b| a.0.total_cmp(&b.0))
        };
        let coarse = if careful {
            Reach::around(&world, from, &shut, &raised, 0., 1)
        } else {
            Reach::around(&world, from, &shut, &raised, 6000., 250_000)
        };
        let (metres, goal, way) = match near(&coarse) {
            Some(found) => found,
            None => {
                let most = (6000., 600_000);
                let fine = Reach::by_player(&world, from, &shut, &raised, 1., most);
                near(&fine).ok_or_else(|| {
                    // How near the floor walked to comes.
                    let to = goals.first().copied().unwrap_or(from);
                    let (end, _) = fine
                        .cells()
                        .min_by(|a, b| a.0.distance(to).total_cmp(&b.0.distance(to)))
                        .unwrap_or((from, 0.));
                    let doors = &self.state().field_doors;
                    let near: Vec<String> = doors
                        .doors()
                        .iter()
                        .filter(|d| d.obstacles().iter().any(|o| o.feet.distance(end) < 9.))
                        .map(|d| format!("{}{}", d.name, if d.locked { " locked" } else { "" }))
                        .collect();
                    format!(
                        "no way on foot from {from:.1} to {to:.1}: {} cells walked, the nearest {end:.1}, doors there: {near:?}",
                        fine.len()
                    )
                })?
            }
        };
        // Only the corners of the way.
        let mut corners: Vec<Vec3> = Vec::new();
        for (i, p) in way.iter().enumerate() {
            let straight = corners.last().is_some_and(|_| {
                i + 1 < way.len() && i > 0 && {
                    let (a, b) = (*p - way[i - 1], way[i + 1] - *p);
                    a.normalize_or_zero().dot(b.normalize_or_zero()) > 0.999
                }
            });
            if !straight {
                corners.push(*p);
            }
        }
        corners.push(goal);
        self.careful = careful;
        for p in corners {
            self.step_to(p)?;
            if self.host().pending_exit().is_some() {
                return Ok(metres);
            }
        }
        self.stop()?;
        self.walked += metres;
        Ok(metres)
    }

    /// Walk straight to `p`, opening a closed door that is in the way.
    fn step_to(&mut self, p: Vec3) -> Result<(), String> {
        // Half a metre cuts a corner of the way, and may step off narrow stairs.
        let (near, pace) = if self.careful { (0.2, 0.5) } else { (0.5, 1.) };
        let (mut last, mut stuck) = (self.state().player.position, 0);
        for _ in 0..1800 {
            let at = self.state().player.position;
            let d = p - at;
            if d.x.hypot(d.z) <= near || self.host().pending_exit().is_some() {
                return Ok(());
            }
            send(
                self.host_mut(),
                Command::Input {
                    movement: Vec2::Y * pace,
                    yaw: (-d.x).atan2(-d.z),
                },
            )?;
            self.host_mut().advance(TICK)?;
            stuck = if at.distance(last) < 0.01 {
                stuck + 1
            } else {
                0
            };
            last = at;
            if stuck == 20 || stuck == 90 {
                // A closed door, or somebody in the way.
                let door = {
                    let doors = &self.state().field_doors;
                    doors
                        .doors()
                        .iter()
                        .filter(|d| !doors.is_open(d.id) && d.in_reach(at))
                        .map(|d| d.id)
                        .next()
                };
                if let Some(id) = door {
                    self.stop()?;
                    send(self.host_mut(), Command::SelectTarget(Some(id)))?;
                    send(self.host_mut(), Command::Interact)?;
                    self.play_scenes()?;
                    self.settle(60)?;
                }
            }
            if stuck > 180 {
                // Below where it should be, it fell off; a kerb is in the way.
                if p.y - at.y < 1.2 {
                    self.bar(p);
                }
                // Back from whatever it hangs at.
                let back = Command::Input {
                    movement: Vec2::Y,
                    yaw: d.x.atan2(d.z),
                };
                for _ in 0..12 {
                    send(self.host_mut(), back)?;
                    self.host_mut().advance(TICK)?;
                }
                self.stop()?;
                let doors = &self.state().field_doors;
                let near: Vec<String> = doors
                    .doors()
                    .iter()
                    .filter(|d| d.centre.distance(at) < 6.)
                    .map(|d| {
                        format!(
                            "{}{}{}",
                            d.name,
                            if d.locked { " locked" } else { "" },
                            if doors.is_open(d.id) { " open" } else { "" }
                        )
                    })
                    .collect();
                return Err(format!(
                    "stuck at {at:.1} on the way to {p:.1}{}",
                    if near.is_empty() {
                        String::new()
                    } else {
                        format!(" (doors near: {})", near.join(", "))
                    }
                ));
            }
            if self.state().health.hp == 0 {
                return Err("the character fell on the way".into());
            }
        }
        Err(format!("did not get to {p:.1}"))
    }

    /// Travel by the map menu.
    fn warp(&mut self, zone: u16) -> Result<(), String> {
        let authority = self.authority(zone)?;
        let scene = self.scene_of(zone).ok_or("no scene")?;
        let store = SaveStore::new(&self.root, scene);
        self.stop()?;
        for wait in 0..20 {
            if self.host().pending_service().is_none() {
                break;
            }
            self.settle(if wait == 19 { 600 } else { 30 })?;
        }
        self.host_mut()
            .travel(authority, store, CAMERA)
            .map_err(|e| format!("travel to area {zone} refused: {e}"))?;
        self.arrived()
    }

    /// Go to `zone`: to the area beside it, and through the border on foot.
    fn go(&mut self, zone: u16) -> Result<(), String> {
        if self.zone() == zone {
            return Ok(());
        }
        let scene = self
            .scene_of(zone)
            .ok_or(format!("area {zone} is not in the game"))?;
        let here = self.scene_of(self.zone());
        let mut ways: Vec<Exit> = self
            .areas
            .graph
            .edges()
            .iter()
            .copied()
            .filter(|e| e.destination() == scene && e.walked() && !e.local_portal())
            .filter(|e| self.zone_of(e.source()).is_some())
            .collect();
        ways.sort_by_key(|e| Some(e.source()) != here);
        ways.truncate(3);
        let mut why = Vec::new();
        for exit in ways {
            let from = self.zone_of(exit.source()).expect("filtered");
            match self.cross(exit, from) {
                Ok(()) => return Ok(()),
                Err(e) => why.push(format!("from area {from}: {e}")),
            }
        }
        // An entrance that is examined or spoken to, by the game's own word.
        let asked = ["is examined", "Speak to"];
        if why.iter().any(|w| asked.iter().any(|a| w.contains(a))) {
            self.say(format!(
                "NOTE area {zone} is not walked into ({})",
                why.join("; ")
            ));
        } else if !why.is_empty() {
            self.fault(format!(
                "area {zone} could not be entered on foot ({})",
                why.join("; ")
            ));
        }
        self.warp(zone)
    }
    fn cross(&mut self, exit: Exit, from: u16) -> Result<(), String> {
        self.cross_at(exit, from, None)
    }
    /// Walk over the border `exit`, through its box `gate` if one is named.
    fn cross_at(&mut self, exit: Exit, from: u16, gate: Option<ZoneLine>) -> Result<(), String> {
        if self.zone() != from {
            self.warp(from)?;
        }
        let (mut middle, mut outward) = exit.map_hint();
        let gates = gate.map_or_else(|| self.lines_of(exit), |g| vec![g]);
        // Where to stand before the border, and the way over it from there.
        let mut before: Vec<(Vec3, Vec3, Vec3)> = Vec::new();
        let world = self.state().collision.clone();
        for l in &gates {
            let (x, z) = sides(l);
            let top = l.centre.y + l.scale.y / 2.;
            let bottom = top - l.scale.y;
            for (over, along, half, wide) in [
                (x, z, l.scale.x / 2., l.scale.z),
                (z, x, l.scale.z / 2., l.scale.x),
            ] {
                // Through a wall of a box, not along it.
                if half * 2. > wide * 1.5 {
                    continue;
                }
                for side in [1., -1.] {
                    for t in [0., 0.15, -0.15, 0.3, -0.3, 0.42, -0.42] {
                        let at = l.centre + along * wide * t + over * side * (half + 0.7);
                        // Every floor between the box's top and bottom: a
                        // roof may lie over the one that is walked.
                        let mut floors: Vec<f32> = Vec::new();
                        let mut look = top;
                        while look > bottom + 0.3 {
                            let floor = world.ground(at.xz(), look).map(|h| h.height);
                            let floor = floor.filter(|y| *y + 1. >= bottom);
                            floors.extend(floor.filter(|y| !floors.contains(y)));
                            look -= 1.5;
                        }
                        for y in floors {
                            let way = -over * side;
                            before.push((at.with_y(y), way, at.with_y(y) + way * half));
                        }
                    }
                }
            }
        }
        if gates.is_empty() {
            let (ends, band) = exit.plane_ends();
            // The floor just inside the border, over its whole width.
            for p in [0.5, 0.35, 0.65, 0.2, 0.8]
                .iter()
                .map(|t| ends[0].lerp(ends[1], *t))
                .chain([middle])
            {
                for back in [1.5, 0.6, 4.] {
                    let at = p - outward * back;
                    let floor = world.ground(at.xz(), band[1]).map(|h| h.height);
                    if let Some(y) = floor.filter(|y| *y >= band[0] - 0.5) {
                        before.push((at.with_y(y), outward, p));
                    }
                }
            }
        }
        if before.is_empty() {
            return Err("no floor before the border".into());
        }
        let told = self.told();
        let stands: Vec<Vec3> = before.iter().map(|b| b.0).collect();
        log::debug!("to the border at {:.1?}", stands);
        self.walk_to(&stands)?;
        let at = self.state().player.position;
        if let Some(b) = before
            .iter()
            .min_by(|a, b| a.0.distance(at).total_cmp(&b.0.distance(at)))
        {
            (_, outward, middle) = *b;
        }
        for deeper in [2.5, 6.] {
            if self.host().pending_exit().is_some() {
                break;
            }
            let at = self.state().player.position;
            let level = (middle - at).dot(outward);
            let _ = self.step_to(at + outward * (level + deeper));
            self.settle(5)?;
        }
        let Some(taken) = self.host().pending_exit() else {
            return Err(format!(
                "walking through the border does nothing (at {:.1}, border {middle:.1} toward {outward}){}",
                self.state().player.position,
                self.heard(told)
            ));
        };
        if taken.destination() != exit.destination() {
            return Err(format!("the border leads to {}", taken.destination_name()));
        }
        self.follow()
    }

    /// Go where the game takes the character: a border walked through, a
    /// warp, a ship, an event that ends in another area.
    fn follow(&mut self) -> Result<(), String> {
        for _ in 0..4 {
            let exit = self.host().pending_exit();
            let scene = exit
                .map(|e| e.destination())
                .or_else(|| self.host().pending_service());
            let Some(scene) = scene else { break };
            let zone = self
                .zone_of(scene)
                .ok_or(format!("the way leads to {scene:#x}, not in the game"))?;
            let authority = self.authority(zone)?;
            let store = SaveStore::new(&self.root, scene);
            let host = self.host.as_mut().expect("a session");
            match exit {
                Some(exit) => host.cross_world(exit, authority, store, CAMERA),
                None => host.service_travel(authority, store, CAMERA),
            }
            .map_err(|e| format!("the way to area {zone}: {e}"))?;
            self.arrived()?;
        }
        Ok(())
    }
    /// The battle log read so far.
    fn told(&self) -> u64 {
        let e = self.state().battle.entries();
        e.back().map_or(0, |e| e.sequence + 1)
    }
    /// What the game has said since, for the report.
    fn heard(&self, from: u64) -> String {
        let mut lines: Vec<String> = self
            .state()
            .battle
            .entries()
            .iter()
            .filter(|e| e.sequence >= from)
            .map(|e| e.kind.line())
            .collect();
        lines.dedup();
        let skip = lines.len().saturating_sub(5);
        let pages: Vec<String> = self
            .state()
            .conversation
            .npc_id()
            .and_then(|id| self.state().npcs.iter().find(|n| n.id == id))
            .map(|n| n.pages.iter().take(1).cloned().collect())
            .unwrap_or_default();
        let all: Vec<String> = lines.into_iter().skip(skip).chain(pages).collect();
        if all.is_empty() {
            String::new()
        } else {
            format!(" [the game says: {}]", all.join(" / "))
        }
    }

    /// The next scene the rules have named and nobody has seen yet.
    fn next_scene(&mut self) -> Option<Scene> {
        let s = self.host.as_ref()?.state();
        let entries = s.battle.entries();
        let next = entries.back().map_or(0, |e| e.sequence + 1);
        if next < self.seen.log {
            self.seen.log = 0;
        }
        let cue = entries
            .iter()
            .filter(|e| e.sequence >= self.seen.log)
            .find_map(|e| match e.kind {
                world_core::battle::Kind::MissionCue {
                    nation,
                    rank,
                    step,
                    npc,
                    advances,
                } => Some((e.sequence, ne::cue(nation, rank, step, npc, advances)?)),
                _ => None,
            });
        if let Some((at, cue)) = cue {
            self.seen.log = at + 1;
            return Some(Scene {
                zone: cue.zone,
                file: cue.zone,
                event: cue.event,
                params: cue.params,
                mission: s.mission_pending == Some(cue),
                receipt: s.windurst_charge_receipt(cue),
            });
        }
        self.seen.log = next;
        if let Some((zone, event, serial, params)) = s.maw_event {
            if self.seen.maw != Some(serial) {
                self.seen.maw = Some(serial);
                return Some(Scene {
                    zone,
                    file: zone,
                    event,
                    params: params.unwrap_or_default(),
                    mission: false,
                    receipt: None,
                });
            }
        }
        if let Some(cue) = s.sandoria_event {
            if self.seen.sandoria != Some(cue.serial) {
                self.seen.sandoria = Some(cue.serial);
                return Some(Scene {
                    zone: cue.zone,
                    file: cue.file(),
                    event: cue.event,
                    params: cue.params,
                    mission: s.sandoria_pending == Some(cue),
                    receipt: None,
                });
            }
        }
        if let Some(cue) = s.resident_talk {
            if self.seen.resident != Some(cue.serial) {
                self.seen.resident = Some(cue.serial);
                use world_core::lsb_talk::Show;
                let (file, event, params) = match cue.show {
                    Show::Event { event, params } => (cue.zone, event, params),
                    Show::TableEvent {
                        table,
                        event,
                        params,
                    } => (table, event, params),
                    _ => return None,
                };
                return Some(Scene {
                    zone: cue.zone,
                    file,
                    event,
                    params,
                    mission: false,
                    receipt: None,
                });
            }
        }
        None
    }

    /// Play every scene waiting, give the rules their results and end the
    /// talk.
    fn play_scenes(&mut self) -> Result<Vec<String>, String> {
        let played = self.scenes_left_open()?;
        if !played.is_empty() || self.state().conversation.is_open() {
            send(self.host_mut(), Command::CloseDialogue)?;
            self.settle(2)?;
        }
        Ok(played)
    }
    fn scenes_left_open(&mut self) -> Result<Vec<String>, String> {
        let mut played = Vec::new();
        for _ in 0..16 {
            let Some(scene) = self.next_scene() else {
                break;
            };
            let name = format!("{}/{}", scene.file, scene.event);
            let pending = self
                .state()
                .event_answer
                .as_ref()
                .filter(|p| p.zone == scene.zone && p.event == scene.event)
                .map(|p| (p.keeps, sb::asks(p.zone, p.event)));
            let result = self.run_scene(&scene, pending);
            let (works, frames, completed) = match result {
                Ok(r) => r,
                Err(e) => {
                    self.fault(format!("scene {name}: {e}"));
                    ([0; 2], 0, false)
                }
            };
            self.scenes += 1;
            let host = self.host_mut();
            send(
                host,
                Command::EndEvent {
                    zone: scene.zone,
                    event: scene.event,
                },
            )?;
            if let Some(receipt) = scene.receipt {
                send(
                    host,
                    Command::MissionSceneResult {
                        receipt,
                        played: completed,
                    },
                )?;
            } else if scene.mission {
                send(
                    host,
                    Command::MissionEventResult {
                        played: completed,
                        work: works[1],
                    },
                )?;
            }
            if let Some((_, asks)) = pending {
                send(
                    host,
                    Command::EventAnswer {
                        zone: scene.zone,
                        event: scene.event,
                        played: completed,
                        option: works[usize::from(!asks)],
                        frames,
                    },
                )?;
            }
            played.push(name);
            self.settle(4)?;
        }
        Ok(played)
    }

    /// Run a scene to its end: the values it leaves, how long it played.
    /// An offer's menus are answered until the answer the rules keep is found.
    fn run_scene(
        &self,
        scene: &Scene,
        offer: Option<(world_core::event_answer::Keeps, bool)>,
    ) -> Result<([i32; 2], u32, bool), String> {
        let mut first = None;
        let mut tries = vec![self.picks.clone()];
        if offer.is_some() {
            tries.extend((0..6).map(|a| vec![a]));
            tries.extend((0..4).flat_map(|a| (0..4).map(move |b| vec![a, b])));
        }
        for picks in tries {
            let r = self.run_once(scene, &picks)?;
            match offer {
                Some((keeps, asks)) if !keeps.holds(r.0[usize::from(!asks)]) => {
                    first.get_or_insert(r);
                }
                _ => return Ok(r),
            }
        }
        // No answer the rules keep was found: the first one goes back.
        first.ok_or_else(|| "no answer".into())
    }

    fn run_once(&self, scene: &Scene, picks: &[usize]) -> Result<([i32; 2], u32, bool), String> {
        use engine::event::{Actor, CameraView, Player, Setup};
        let state = self.state();
        let z = self
            .events
            .zone(scene.file.into())
            .ok_or(format!("area {} is not in the event cache", scene.file))?;
        let at = state.player.position;
        let actors = z
            .data
            .participants(scene.event)
            .into_iter()
            .filter(|id| *id != formats::event::PLAYER_ACTOR)
            .map(|id| {
                let known = state.npcs.iter().find(|n| n.id == id);
                Actor {
                    id,
                    name: z
                        .names
                        .get(&id)
                        .cloned()
                        .or_else(|| known.map(|n| n.name.clone()))
                        .unwrap_or_default(),
                    position: known.map_or(at, |n| n.position),
                    heading: 0.,
                    spawned: known.is_none(),
                }
            })
            .collect();
        let setup = Setup {
            player: Actor {
                id: formats::event::PLAYER_ACTOR,
                name: "Mission".into(),
                position: at,
                heading: state.player.heading,
                spawned: false,
            },
            female: false,
            actors,
            camera: CameraView {
                eye: at + Vec3::new(0., 2., -6.),
                target: at,
                fov: 0.9,
                roll: 0.,
            },
            params: scene.params,
        };
        let mut p = Player::start(z.data.clone(), scene.event, setup)?;
        let collision = state.collision.clone();
        let (mut asked, mut menus, mut frames) = (Vec::<String>::new(), 0usize, 0u32);
        while !p.finished() {
            p.step(TICK, &|at: Vec3| {
                collision
                    .ground(Vec2::new(at.x, at.z), at.y + 2.)
                    .map(|h| h.height)
            });
            frames += 1;
            if p.dialogue().is_some() {
                p.confirm();
            }
            let pick = p.choice().map(|c| {
                let fresh = c.options.iter().position(|o| !asked.contains(o));
                let t = picks
                    .get(menus)
                    .copied()
                    .filter(|t| *t < c.options.len())
                    .unwrap_or_else(|| fresh.unwrap_or(0));
                (c.selected, t, c.options.get(t).cloned())
            });
            if let Some((selected, t, option)) = pick {
                asked.extend(option);
                menus += 1;
                p.choice_move(t as i32 - selected as i32);
                p.choose(true);
            }
            if frames > 60 * 900 {
                return Err("does not end within 15 minutes".into());
            }
        }
        Ok((
            [p.zone_work(0), p.zone_work(1)],
            p.clock().max(0.) as u32,
            p.completed(),
        ))
    }

    /// Stand beside `id`, on foot where there is a way.
    fn approach(&mut self, id: u32, near: f32) -> Result<(), String> {
        let (name, at) = {
            let n = self
                .state()
                .npcs
                .iter()
                .find(|n| n.id == id)
                .ok_or(format!("{id:#x} is not in area {}", self.zone()))?;
            (n.name.clone(), n.position)
        };
        if !at.is_finite() {
            return Err(format!("{name} has no place in area {}", self.zone()));
        }
        let person = !self.hostile(id);
        if person && self.near(id) || !person && self.state().player.position.distance(at) <= 2.5 {
            return Ok(());
        }
        let mut goals = beside(self.state(), at, near);
        if person {
            // Where they can be spoken to from; behind a counter they answer
            // from further away.
            let s = self.state();
            if let Some(n) = s.npcs.iter().find(|n| n.id == id) {
                let reach = world_core::lsb_npcs::talk_reach(id, at);
                if reach > 2.6 {
                    goals.extend(self.within(at, reach));
                }
                // The last step ends up to a hand's breadth short.
                goals.retain(|p| {
                    p.distance(at) < reach - 0.25 && Conversation::near(&s.collision, *p, n)
                });
            }
        }
        let walked = self.walk_to(&goals).and_then(|m| {
            // The last half metre.
            for _ in 0..3 {
                if !person || self.near(id) {
                    return Ok(m);
                }
                let from = self.state().player.position;
                let Some(next) = goals
                    .iter()
                    .min_by(|a, b| a.distance(from).total_cmp(&b.distance(from)))
                else {
                    break;
                };
                self.edge_to(*next)?;
            }
            if person && !self.near(id) {
                let at = self.state().player.position;
                return Err(format!("walked beside them to {at:.1}, but out of reach"));
            }
            Ok(m)
        });
        match walked {
            Ok(_) => Ok(()),
            // Not where it meant to stand, but near enough.
            Err(_) if person && self.near(id) => Ok(()),
            Err(why) => {
                self.say(format!(
                    "PLACED beside {name} at {at:.1} in area {}: {why}",
                    self.zone()
                ));
                self.place(&goals)
            }
        }
    }

    /// Whether `id` can be spoken to from here.
    fn near(&self, id: u32) -> bool {
        let s = self.state();
        s.npcs
            .iter()
            .find(|n| n.id == id)
            .is_some_and(|n| Conversation::near(&s.collision, s.player.position, n))
    }
    /// Right up to `p`, which is a step away.
    fn edge_to(&mut self, p: Vec3) -> Result<(), String> {
        for _ in 0..150 {
            let d = p - self.state().player.position;
            if d.x.hypot(d.z) < 0.12 {
                break;
            }
            let turn = Command::Input {
                movement: Vec2::Y,
                yaw: (-d.x).atan2(-d.z),
            };
            send(self.host_mut(), turn)?;
            self.host_mut().advance(TICK)?;
        }
        self.stop()
    }

    fn hostile(&self, id: u32) -> bool {
        self.state()
            .area
            .as_ref()
            .and_then(|a| a.actor(id))
            .is_some_and(|a| a.role == world_core::area::Role::Hostile)
    }

    /// Opponents about now, nearest first.
    fn foes(&self, name: Option<&str>, within: f32) -> Vec<u32> {
        let s = self.state();
        let at = s.player.position;
        let mut foes: Vec<(f32, u32)> = s
            .npcs
            .iter()
            .filter(|n| name.is_none_or(|w| n.name.contains(w)))
            .filter(|n| n.position.is_finite() && self.hostile(n.id) && s.npc_visible(n.id))
            .filter(|n| s.target_selection_blocker(Some(n.id)).is_none() || name.is_some())
            .map(|n| (n.position.distance(at), n.id))
            .filter(|(d, _)| *d <= within)
            .collect();
        foes.sort_by(|a, b| a.0.total_cmp(&b.0));
        foes.into_iter().map(|(_, id)| id).collect()
    }

    /// The nearest opponent that stands within `within` metres, in sight or
    /// not.
    fn unseen_foe(&self, within: f32) -> Option<u32> {
        let s = self.state();
        let at = s.player.position;
        (s.npcs.iter())
            .filter(|n| n.position.is_finite() && self.hostile(n.id) && s.npc_visible(n.id))
            .map(|n| (n.position.distance(at), n.id))
            .filter(|(d, _)| *d <= within)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, id)| id)
    }

    /// Fight `target` with its HP kept up, until it falls or `done`.
    fn beat(&mut self, target: u32, seconds: f32, before: &str) -> Result<bool, String> {
        let mut spent = 0.;
        while spent < seconds {
            self.host_mut().trusted_vigor();
            let host = self.host.as_mut().expect("a session");
            let f = fight(host, target, 8., |_| false)?;
            spent += f.seconds.max(0.5);
            if f.won || mark(&self.host().checkpoint()) != before {
                return Ok(true);
            }
            if f.seconds <= 0. {
                self.settle(30)?;
            }
        }
        Ok(false)
    }

    /// Whether the character is in a fight, in which nobody can be spoken to.
    fn in_fight(&self) -> bool {
        let s = self.state();
        s.battle_group.active() || s.practice.is_some_and(|r| r.active())
    }
    /// Deal with whatever attacks.
    fn clear(&mut self) -> Result<(), String> {
        for _ in 0..12 {
            if !self.in_fight() {
                break;
            }
            let before = mark(&self.host().checkpoint());
            let target = {
                let s = self.state();
                s.selected_target
                    .filter(|t| self.hostile(*t) && s.auto_attack.is_some())
            }
            .or_else(|| self.foes(None, 30.).first().copied());
            let Some(target) = target else { break };
            self.beat(target, 60., &before)?;
            send(self.host_mut(), Command::Disengage)?;
            self.settle(30)?;
        }
        Ok(())
    }

    /// Every fight that is open here, until the missions move.
    fn fights(&mut self, before: &str) -> Result<(), String> {
        for _ in 0..40 {
            if !self.in_fight()
                && !self.state().battlefield_open()
                && mark(&self.host().checkpoint()) != before
            {
                break;
            }
            let target = {
                let s = self.state();
                s.selected_target
                    .filter(|t| self.hostile(*t))
                    .or_else(|| s.auto_attack.map(|a| a.npc_id()))
            }
            .or_else(|| self.foes(None, 60.).first().copied());
            let Some(target) = target else {
                // Behind a pillar, or across an arena whose fight begins
                // near them: walk over to it.
                let waits = {
                    let s = self.state();
                    s.arena_wait.is_some() || s.orb_battle.is_some()
                };
                let Some(unseen) = self.unseen_foe(if waits { 250. } else { 60. }) else {
                    break;
                };
                let walked = self.approach(unseen, 2.);
                if self.foes(None, 60.).is_empty() {
                    if let Err(why) = walked {
                        return Err(format!("the way to the opponent: {why}"));
                    }
                    break;
                }
                continue;
            };
            if !self.beat(target, 240., before)? {
                break;
            }
            self.settle(120)?;
            self.play_scenes()?;
        }
        Ok(())
    }

    /// What `line` asks for now.
    fn goals(&self, line: Line) -> Vec<Goal> {
        let s = self.state();
        let goal = |zone, act, text: &str| Goal {
            zone,
            act,
            text: text.into(),
            items: Vec::new(),
            gil: 0,
            rank: 0,
        };
        match line {
            Line::Story(line) => s
                .story_open(line)
                .into_iter()
                .filter(|b| !b.extra)
                .map(|b| {
                    // The Shaft Entrance: Tarnotik of Oldton Movalpolos brings
                    // the character there for a Snow Lily.
                    if b.zone == 13 && self.zone() != 13 {
                        return Goal {
                            zone: 11,
                            act: Act::Talk(0x0100_b0d8),
                            text: format!("{} {} bit {}: Tarnotik", line.name(), b.step, b.bit),
                            items: vec![1725],
                            gil: 0,
                            rank: 0,
                        };
                    }
                    Goal {
                        zone: b.zone,
                        act: match b.kind {
                            sb::Kind::Talk | sb::Kind::Fight(_) if b.actor != 0 => {
                                Act::Talk(b.actor)
                            }
                            sb::Kind::Arrive => Act::Arrive,
                            sb::Kind::Walk(radius) => Act::Spot(b.at, radius),
                            _ => Act::Spot(b.at, 1.),
                        },
                        text: format!("{} {} bit {}: {}", line.name(), b.step, b.bit, b.text),
                        items: b.item.into_iter().collect(),
                        gil: b.pay,
                        rank: b.rank,
                    }
                })
                .collect(),
            Line::Nation(Campaign::SanDoria) => guide::open(s)
                .into_iter()
                .filter(|h| h.topic == guide::Topic::Nation)
                .flat_map(|hint| {
                    let spots = guide::san_doria_spots(s);
                    if spots.is_empty() {
                        return hinted(hint);
                    }
                    let each = spots.into_iter().flat_map(|id| {
                        hinted(guide::Hint {
                            zones: vec![world_core::nation_mission::spots::area(id)],
                            who: guide::Who::Id(id),
                            ..hint.clone()
                        })
                    });
                    each.map(|g| match g.act {
                        // (Some of them are monsters.)
                        Act::Talk(id) => Goal {
                            act: Act::Named(guide::Hint {
                                zones: vec![g.zone],
                                who: guide::Who::Id(id),
                                ..hint.clone()
                            }),
                            ..g
                        },
                        _ => g,
                    })
                    .collect()
                })
                .collect(),
            Line::Nation(campaign) => {
                let nation = match campaign {
                    Campaign::Windurst => Nation::Windurst,
                    _ => Nation::Bastok,
                };
                let p = s.other_nations.progress(nation);
                let Some(line) = ne::line(nation, p.rank() + 1) else {
                    return Vec::new();
                };
                // Windurst 1-1 and 1-2 are carried out at the receptacles of
                // the Horutoto Ruins.
                use world_core::{windurst_charge as charge, windurst_experiment as experiment};
                let ruins = |zone: u16, actors: Vec<u32>, text: &str| -> Vec<Goal> {
                    actors
                        .into_iter()
                        .map(|id| goal(zone, Act::Talk(id), text))
                        .collect()
                };
                if nation == Nation::Windurst && p.active() {
                    if p.rank() == 0 && p.stage() == 1 && s.windurst_experiment_capability.is_some()
                    {
                        let gizmos = (0..u32::from(experiment::GIZMOS))
                            .map(|n| experiment::ANCIENT_BASE + n);
                        let all = std::iter::once(experiment::GATE).chain(gizmos).collect();
                        return ruins(192, all, "1-1 The Horutoto Ruins Experiment, the ruins");
                    }
                    let in_ruins = p.rank() == 0
                        && s.windurst_charge.used()
                        && line
                            .step(ne::next_step(line, true, p.stage()).unwrap_or(0))
                            .is_some_and(|t| matches!(t.trigger, Trigger::Arrive(_)));
                    if in_ruins {
                        let text = "1-2 The Heart of the Matter, the ruins";
                        let mut out = ruins(116, vec![charge::PORE_OHRE], text);
                        let all = (0..6)
                            .map(|n| charge::GIZMO_BASE + n)
                            .chain([charge::GATE])
                            .collect();
                        out.extend(ruins(194, all, text));
                        return out;
                    }
                }
                let mut out = Vec::new();
                for i in ne::choices(line, p.active(), p.stage()) {
                    let Some(step) = line.step(i) else { continue };
                    let text = format!("{} {} step {i}", step.mission, step.title);
                    let here = self.zone();
                    match step.trigger {
                        Trigger::Talk(talks) => {
                            let t = talks.iter().find(|t| t.npc.zone == here);
                            let t = t.unwrap_or(&talks[0]);
                            // A door that opens with a key its giants drop.
                            let key = ne::DELKFUTT_DOORS.contains(&t.npc.id)
                                && !s.nation_mission.delkfutt_access();
                            out.push(Goal {
                                items: key
                                    .then_some(world_core::inventory::Item::DelkfuttKey as u16)
                                    .into_iter()
                                    .collect(),
                                ..goal(t.npc.zone, Act::Talk(t.npc.id), &text)
                            });
                        }
                        Trigger::Scene(talks) => {
                            out.push(goal(talks[0].npc.zone, Act::Arrive, &text));
                        }
                        Trigger::Arrive(zone) => out.push(goal(zone, Act::Arrive, &text)),
                        Trigger::Geyser(zone) => {
                            let here = world_core::geysers::GEYSERS.iter();
                            out.extend(here.filter(|g| g.zone == zone).map(|g| {
                                let at = ((g.low + g.high) * 0.5).with_y(g.high.y);
                                goal(zone, Act::Spot(at, 0.), &text)
                            }));
                        }
                        Trigger::Examine(marks) => {
                            out.extend(marks.iter().map(|m| goal(m.zone, Act::Talk(m.id), &text)));
                        }
                        Trigger::Defeat { zone, name } => {
                            let called =
                                ne::encounter(nation, line.rank, p.active(), p.stage(), zone);
                            let act = called
                                .map_or(Act::Defeat(name.into()), |e| Act::Talk(e.entrance.id));
                            out.push(Goal {
                                // (The ore one of the marks asks for.)
                                items: called
                                    .and_then(|e| ne::price(e.formation))
                                    .into_iter()
                                    .collect(),
                                ..goal(zone, act, &text)
                            });
                        }
                        Trigger::Collect { zones, name, items } => {
                            let lure = ne::LURES.iter().find(|l| items == [l.prize]);
                            out.extend(zones.iter().map(|zone| match lure {
                                Some(l) if !s.field_pops.up(l.monster) => Goal {
                                    items: vec![l.item],
                                    ..goal(*zone, Act::Talk(l.mark.id), &text)
                                },
                                // A point that gives it, for a crystal.
                                _ if name == ne::TELEPOINTS[0].name => {
                                    let t = ne::TELEPOINTS.iter().find(|t| t.zone == *zone);
                                    Goal {
                                        items: vec![ne::CRYSTALS[0]],
                                        ..goal(*zone, Act::Talk(t.map_or(0, |t| t.id)), &text)
                                    }
                                }
                                _ => goal(*zone, Act::Defeat(name.into()), &text),
                            }));
                        }
                        Trigger::Battlefield { entrance, .. } | Trigger::Fight { entrance, .. } => {
                            out.push(goal(entrance.zone, Act::Talk(entrance.id), &text));
                        }
                    }
                }
                out
            }
            Line::Journal(name) => {
                use world_core::authority::journal::{missions, Standing};
                let groups = missions(s);
                if !groups.iter().any(|g| g.name.contains(name)) {
                    return begins(name);
                }
                groups
                    .into_iter()
                    .filter(|g| g.name.contains(name))
                    .flat_map(|g| g.entries)
                    .filter(|e| e.standing != Standing::Completed)
                    .take(1)
                    .flat_map(|e| {
                        hinted(guide::Hint {
                            topic: guide::Topic::Rov,
                            title: e.title,
                            zones: guide::zones_in(&e.body),
                            text: e.body,
                            active: true,
                            who: guide::Who::InText,
                        })
                    })
                    .collect()
            }
        }
    }

    /// Do what `goal` asks; whether the missions moved.
    fn attempt(&mut self, goal: &Goal, before: &str) -> Result<bool, String> {
        for (i, item) in goal.items.iter().enumerate() {
            let asked = goal.items[..=i].iter().filter(|o| *o == item).count();
            if usize::from(guide::held(self.state(), *item)) >= asked {
                continue;
            }
            if !self.host_mut().trusted_give(*item, 1) {
                self.fault(format!("no room for item {item}"));
            }
        }
        if goal.rank > 0 {
            self.rank_up(goal.rank)?;
        }
        if goal.gil > 0 {
            self.host_mut().trusted_gil(goal.gil);
        }
        let moved = |r: &Self| mark(&r.host().checkpoint()) != before;
        // A battle is open: it is fought out first.
        if self.state().battlefield_open() {
            self.fights(before)?;
            if moved(self) {
                return Ok(true);
            }
        }
        self.go(goal.zone)?;
        if moved(self) {
            return Ok(true);
        }
        // The scholars of Ranperre's Final Rest take their time.
        if goal.text.contains("120 seconds of unpaused play") {
            self.settle(125 * 60)?;
            if moved(self) {
                return Ok(true);
            }
        }
        // Claidie's ceremony begins a minute on by the clock, on arriving.
        if goal.text.contains("ceremony is about to begin") {
            std::thread::sleep(std::time::Duration::from_secs(65));
            self.settle(60)?;
            if let Some(next) = self.neighbour(goal.zone) {
                self.warp(next)?;
                self.go(goal.zone)?;
            }
            return Ok(moved(self));
        }
        if goal.text.contains("18:00 to 06:00") {
            self.wait_for(20)?;
        }
        match &goal.act {
            Act::Arrive => {
                // Already here: leave and come in again.
                let next = self.neighbour(goal.zone);
                if let Some(next) = next {
                    self.warp(next)?;
                    self.go(goal.zone)?;
                }
            }
            Act::Talk(id) => {
                self.talk(*id, before)?;
                // Tarnotik's way to the Mine Shaft: getting there is the step.
                if (goal.zone, self.zone()) == (11, 13) {
                    return Ok(true);
                }
            }
            Act::Spot(at, radius) => {
                let goals = self.within(*at, *radius);
                if let Err(why) = self.walk_to(&goals) {
                    self.say(format!("PLACED at {at:.1} in area {}: {why}", self.zone()));
                    self.place(&goals)?;
                }
                self.settle(60)?;
                self.play_scenes()?;
            }
            Act::Defeat(name) => self.hunt(name, before)?,
            Act::Named(hint) => {
                let found = self.named(hint);
                if found.is_empty() {
                    self.search(before)?;
                }
                let mut why = Vec::new();
                for (id, name) in found {
                    let done = if self.hostile(id) {
                        self.hunt(&name, before)
                    } else {
                        self.talk(id, before)
                    };
                    why.extend(done.err().map(|e| format!("{name}: {e}")));
                    if moved(self) {
                        return Ok(true);
                    }
                    if self.zone() != goal.zone {
                        break;
                    }
                }
                if !why.is_empty() {
                    return Err(why.join("; "));
                }
            }
        }
        Ok(moved(self))
    }
    /// Everybody here the text names, one of each name: whom the quest
    /// tracker leads to first.
    fn named(&self, hint: &guide::Hint) -> Vec<(u32, String)> {
        let s = self.state();
        let first = guide::nearest(s, hint);
        let mut found: Vec<(u32, String)> = first.iter().map(|n| (n.id, n.name.clone())).collect();
        if !matches!(hint.who, guide::Who::InText) {
            return found;
        }
        for n in &s.npcs {
            if n.name.len() >= 4
                && n.position.is_finite()
                && s.npc_visible(n.id)
                && hint.text.contains(&n.name)
                && !found.iter().any(|(_, name)| *name == n.name)
            {
                found.push((n.id, n.name.clone()));
            }
        }
        found
    }

    /// The text says where, but not at whom: the unnamed points of the area,
    /// nearest first.
    fn search(&mut self, before: &str) -> Result<(), String> {
        let s = self.state();
        let here = s.player.position;
        let mut points: Vec<(f32, u32)> = s
            .npcs
            .iter()
            .filter(|n| n.name == "???" && n.position.is_finite() && s.npc_visible(n.id))
            .filter(|n| !n.pages.is_empty())
            .map(|n| (n.position.distance(here), n.id))
            .collect();
        points.sort_by(|a, b| a.0.total_cmp(&b.0));
        if points.is_empty() {
            return Err("the text names nobody who is here".into());
        }
        let zone = self.zone();
        for (_, id) in points.into_iter().take(12) {
            self.approach(id, 1.2)?;
            self.stop()?;
            send(self.host_mut(), Command::SelectTarget(Some(id)))?;
            send(self.host_mut(), Command::Interact)?;
            self.play_scenes()?;
            self.settle(20)?;
            self.play_scenes()?;
            self.follow()?;
            if mark(&self.host().checkpoint()) != before {
                return Ok(());
            }
            if self.zone() != zone {
                break;
            }
        }
        Err("none of the points here answers it".into())
    }

    /// A line walked without the nation's own missions before it: the rank
    /// it asks for is given.
    fn rank_up(&mut self, rank: u8) -> Result<(), String> {
        let mut cp = self.host().checkpoint();
        let served = cp.other_nations.nation();
        let now = served.map_or(self.state().nation_rank(), |n| {
            cp.other_nations.progress(n).rank() + 1
        });
        if now >= rank {
            return Ok(());
        }
        let Some(nation) = served else {
            return Err(format!("the tool cannot give a San d'Orian rank {rank}"));
        };
        // The record codec's own layout: the ranks completed, none active.
        let mut bytes = cp.other_nations.encode();
        let at = 20 + nation.index() * 4;
        bytes[at..at + 3].copy_from_slice(&[rank - 1, 0, 0]);
        cp.other_nations = world_core::other_nations::State::decode(&bytes)?;
        self.host_mut().restore_checkpoint(cp)?;
        self.say(format!("NOTE rank {rank} was given by the tool"));
        self.arrived()
    }
    /// The rank points the next mission was refused for since `from`.
    fn points_wanted(&self, from: u64) -> Option<u16> {
        use world_core::{battle::Kind, conquest::Event};
        let said = self.state().battle.entries().iter();
        said.filter(|e| e.sequence >= from)
            .filter_map(|e| match e.kind {
                Kind::Conquest(Event::RankWanting { need, .. }) => Some(need),
                _ => None,
            })
            .next_back()
    }
    /// Crystals, which the tool gives, handed to a conquest guard of the
    /// character's nation until `need` rank points are held.
    fn donate(&mut self, need: u16) -> Result<(), String> {
        use world_core::{conquest, field_drops, rank_points, warp_network::Choice};
        let (nation, _) = self.state().citizen_rank().ok_or("no nation")?;
        let crystal = rank_points::crystals().next().ok_or("no crystal")?;
        let guards = field_drops::guards().iter();
        let guard = guards
            .filter(|g| g.nation == nation && !g.foreign)
            .find(|g| self.scene_of(g.zone).is_some())
            .ok_or("no conquest guard")?;
        if self.zone() != guard.zone {
            self.warp(guard.zone)?;
        }
        for _ in 0..40 {
            if self.state().rank_bar() >= need {
                self.say(format!(
                    "NOTE crystals given by the tool and donated to {}: {} rank points",
                    guard.name,
                    self.state().rank_bar()
                ));
                return Ok(());
            }
            self.make_room()?;
            self.host_mut().trusted_give(crystal, 12);
            self.approach(guard.id, 1.5)?;
            send(self.host_mut(), Command::SelectTarget(Some(guard.id)))?;
            send(self.host_mut(), Command::Interact)?;
            let all = Command::Warp(Choice::Conquest(conquest::DONATE_ALL));
            if !send(self.host_mut(), all)? {
                let told = self.heard(self.told().saturating_sub(3));
                return Err(format!("{} takes none{told}", guard.name));
            }
            self.settle(20)?;
            self.play_scenes()?;
        }
        Err(format!(
            "{} rank points, {need} wanted",
            self.state().rank_bar()
        ))
    }

    /// Places to stand within `radius` of `at`, the nearest first.
    fn within(&self, at: Vec3, radius: f32) -> Vec<Vec3> {
        let world = &self.state().collision;
        let rings = [0., 0.2, 0.4, 0.6, 0.8].map(|r| r * radius.max(0.5));
        let mut out: Vec<Vec3> = rings
            .iter()
            .flat_map(|r| {
                (0..12).map(move |k| {
                    at + glam::Quat::from_rotation_y(k as f32 * std::f32::consts::TAU / 12.)
                        * (Vec3::X * *r)
                })
            })
            .filter_map(|p| {
                let floor = world.ground(Vec2::new(p.x, p.z), at.y + 1.5)?.height;
                ((floor - at.y).abs() < 4.).then(|| p.with_y(floor))
            })
            .filter(|p| world.can_stand(*p, 0.3))
            .collect();
        out.dedup();
        if out.is_empty() {
            out.push(at);
        }
        out
    }
    /// Wait until it is `hour` o'clock.
    fn wait_for(&mut self, hour: u32) -> Result<(), String> {
        for _ in 0..1500 {
            if self.state().clock.calendar().game_minute / 60 == hour {
                break;
            }
            self.settle(120)?;
        }
        Ok(())
    }
    fn neighbour(&self, zone: u16) -> Option<u16> {
        let scene = self.scene_of(zone)?;
        self.areas
            .graph
            .edges()
            .iter()
            .filter(|e| e.destination() == scene && e.walked())
            .find_map(|e| self.zone_of(e.source()).filter(|z| *z != zone))
            .or_else(|| self.places.iter().map(|p| p.0).find(|z| *z != zone))
    }

    fn talk(&mut self, id: u32, before: &str) -> Result<(), String> {
        self.approach(id, 1.2)?;
        // Another answer each time nothing happens.
        for picks in [vec![], vec![0], vec![1], vec![2], vec![0, 1], vec![1, 0]] {
            self.clear()?;
            self.approach(id, 1.2)?;
            self.picks = picks;
            self.stop()?;
            let (zone, there) = (self.zone(), self.foes(None, 60.));
            send(self.host_mut(), Command::SelectTarget(Some(id)))?;
            let heard = match ne::lure(id) {
                // What calls its monster is traded to it.
                Some(l) => {
                    let offer = [(l.item, 1), (0, 0), (0, 0), (0, 0)];
                    send(self.host_mut(), Command::Trade { offer })?
                }
                None => send(self.host_mut(), Command::Interact)?,
            };
            let mut scenes = self.scenes_left_open()?;
            // The button of a mission fight's entrance, while its text shows.
            if self.state().conversation.is_open()
                && send(self.host_mut(), Command::EnterBattlefield)?
            {
                self.settle(120)?;
                // Into the arena, where it is another area.
                self.follow()?;
                // Entering is a step of its own: what counts now is the fight.
                let entered = mark(&self.host().checkpoint());
                return self.fights(&entered);
            }
            // What the G key does in a talk.
            for trade in [
                Command::HandInNationMission,
                Command::HandInRescueDrill,
                Command::TradeJourneyAbroad,
                Command::HandInQuest,
            ] {
                if !self.state().conversation.is_open() || mark(&self.host().checkpoint()) != before
                {
                    break;
                }
                send(self.host_mut(), trade)?;
            }
            scenes.extend(self.play_scenes()?);
            self.picks.clear();
            self.settle(20)?;
            self.play_scenes()?;
            self.follow()?;
            // An entrance: the fight is open now.
            let open = {
                let s = self.state();
                // (A mission's battle behind a Burning Circle is an orb's kind.)
                s.battle_group.active()
                    || s.auto_attack.is_some()
                    || s.battlefield_open()
                    || s.orb_battle.is_some()
            };
            if open {
                self.settle(120)?;
                self.follow()?;
                let open = mark(&self.host().checkpoint());
                return self.fights(&open);
            }
            if mark(&self.host().checkpoint()) != before || self.zone() != zone {
                return Ok(());
            }
            // Whom the talk called.
            let mut called = self.foes(None, 60.);
            called.retain(|id| !there.contains(id));
            for foe in called {
                if self.approach(foe, 2.).is_err() {
                    continue;
                }
                self.beat(foe, 240., before)?;
                self.settle(30)?;
                self.play_scenes()?;
                if mark(&self.host().checkpoint()) != before {
                    return Ok(());
                }
            }
            if !heard {
                let s = self.state();
                let n = s.npcs.iter().find(|n| n.id == id);
                let why = format!(
                    "in area {}; held by {:?}; {:?}; near {}; pages {:?}; {:?}; moving {}; ambient {}; {:.1} m away; visible {}; group {}, round {}, resting {}, open {}, busy {}",
                    self.zone(),
                    s.lifecycle_blocker(true),
                    s.target_selection_blocker(Some(id)),
                    self.near(id),
                    n.map(|n| n.pages.len()),
                    s.player.motion,
                    s.moving,
                    s.ambient.has_rounds(),
                    n.map_or(-1., |n| n.position.distance(s.player.position)),
                    s.npc_visible(id),
                    s.battle_group.active(),
                    s.practice.is_some_and(|r| r.active()),
                    s.health.resting.is_some(),
                    s.conversation.is_open(),
                    s.mission_pending.is_some(),
                );
                self.say(format!("NOTE talking to {id:#x} was refused ({why})"));
            }
        }
        Ok(())
    }

    /// Defeat monsters of `name` until the missions move.
    fn hunt(&mut self, name: &str, before: &str) -> Result<(), String> {
        let mut refused: Vec<u32> = Vec::new();
        // The kinds the name fits take turns: not each gives what is asked.
        let mut fallen: BTreeMap<String, u32> = BTreeMap::new();
        for _ in 0..60 {
            let mut waited = 0;
            let target = loop {
                let mut foes = self.foes(Some(name), f32::MAX);
                foes.retain(|id| !refused.contains(id));
                let kind = |id: &u32| {
                    let npc = self.state().npcs.iter().find(|n| n.id == *id);
                    npc.map(|n| n.name.clone()).unwrap_or_default()
                };
                let seldom = |id: &&u32| fallen.get(&kind(id)).copied().unwrap_or(0);
                if let Some(id) = foes.iter().min_by_key(seldom) {
                    let (id, kind) = (*id, kind(id));
                    *fallen.entry(kind).or_default() += 1;
                    break id;
                }
                waited += 1;
                if waited > 20 {
                    return Err(format!("no {name} in area {}", self.zone()));
                }
                self.settle(900)?;
            };
            // Out of the way: another one of its kind.
            if let Err(why) = self.approach(target, 2.) {
                refused.push(target);
                if refused.len() < 12 {
                    continue;
                }
                return Err(format!("{name} could not be reached: {why}"));
            }
            if !self.beat(target, 120., before)? {
                let s = self.state();
                let foe = s.npcs.iter().find(|n| n.id == target);
                let why = format!(
                    "{} {target:#x} at {:.1}, {:.1} m away, {:?}, up and left {:?}",
                    foe.map_or("?", |n| &n.name),
                    foe.map_or(Vec3::NAN, |n| n.position),
                    foe.map_or(-1., |n| n.position.distance(s.player.position)),
                    s.target_selection_blocker(Some(target)),
                    (
                        s.area_combat.available(target),
                        s.area_combat.remaining(target)
                    ),
                );
                refused.push(target);
                if refused.len() < 12 {
                    continue;
                }
                return Err(format!("{name} could not be fought: {why}"));
            }
            self.settle(30)?;
            self.play_scenes()?;
            if mark(&self.host().checkpoint()) != before {
                return Ok(());
            }
            self.make_room()?;
        }
        Err(format!("60 {name} defeated and nothing happened"))
    }

    /// Loot thrown away while the bag is nearly full, as a player would sell
    /// it: nothing a mission asks for goes.
    fn make_room(&mut self) -> Result<(), String> {
        use world_core::crafting::bag_item;
        let asked = |item| {
            let collected = ne::LINES.iter().flat_map(|l| l.steps).any(|t| {
                matches!(t.trigger, Trigger::Collect { items, .. }
                    if items.iter().any(|i| bag_item(*i) == Some(item)))
            });
            collected || ASKED.iter().any(|(_, i, _)| bag_item(*i) == Some(item))
        };
        let bag = &self.state().inventory;
        let held: Vec<_> = bag.stacks.iter().filter_map(|s| s.item).collect();
        for item in held {
            let bag = &self.state().inventory;
            if bag.used() + 5 <= bag.capacity() {
                break;
            }
            let count = bag.count(item);
            if count == 0 || asked(item) || bag.equipped_count(item) > 0 {
                continue;
            }
            let thrown = Command::DiscardItem {
                item,
                count,
                expected: count,
            };
            send(self.host_mut(), thrown)?;
        }
        Ok(())
    }

    /// One whole line.
    fn line(&mut self, name: &str, line: Line) -> Result<(), String> {
        self.say(format!("== {name}"));
        let mut again = (String::new(), 0);
        for n in 1..=MOST_STEPS {
            // What is in the bag may say where the step goes on.
            if matches!(line, Line::Nation(Campaign::SanDoria)) {
                let texts: String = guide::open(self.state())
                    .into_iter()
                    .filter(|h| h.topic == guide::Topic::Nation)
                    .map(|h| h.text)
                    .collect();
                for (name, item, count) in ASKED {
                    if texts.contains(name)
                        && usize::from(guide::held(self.state(), item)) < count
                        && !self.host_mut().trusted_give(item, count as u16)
                    {
                        self.fault(format!("no room for {name}"));
                    }
                }
            }
            // A game saved in a battle goes on in it.
            if self.in_fight() {
                let open = mark(&self.host().checkpoint());
                self.fights(&open)?;
                self.play_scenes()?;
            }
            let goals = self.goals(line);
            if let Some(g) = goals.first() {
                if g.text == again.0 {
                    again.1 += 1;
                } else {
                    again = (g.text.clone(), 1);
                }
                // A count to be defeated, or a talk in several parts.
                let most = if matches!(g.act, Act::Defeat(_)) {
                    40
                } else {
                    16
                };
                if again.1 > most {
                    self.fault(format!("{name} goes round at \"{}\"", again.0));
                    return Err("stopped".into());
                }
            }
            if goals.is_empty() {
                self.say(format!("DONE {name}: nothing left after {} steps", n - 1));
                // What is open without a place to go to would be a gap.
                let open: Vec<String> = guide::open(self.state())
                    .into_iter()
                    .filter(|h| h.active && h.topic == guide::Topic::Nation)
                    .filter(|_| matches!(line, Line::Nation(_)))
                    .map(|h| format!("{}: {}", h.title, h.text))
                    .collect();
                if !open.is_empty() {
                    self.fault(format!(
                        "{name}: no place is named for \"{}\"",
                        open.join("; ")
                    ));
                }
                return Ok(());
            }
            let before = mark(&self.host().checkpoint());
            let (scenes, started) = (self.scenes, std::time::Instant::now());
            let mut why = Vec::new();
            let mut done = None;
            for goal in &goals {
                let told = self.told();
                let mut tried = self.attempt(goal, &before);
                if let (Ok(false), Some(need)) = (&tried, self.points_wanted(told)) {
                    tried = match self.donate(need) {
                        Ok(()) => self.attempt(goal, &before),
                        Err(e) => Err(format!("the crystals: {e}")),
                    };
                }
                match tried {
                    Ok(true) => {
                        done = Some(goal.clone());
                        break;
                    }
                    Ok(false) => why.push(format!(
                        "area {}: nothing happened{}",
                        goal.zone,
                        self.heard(told)
                    )),
                    Err(e) => why.push(format!("area {}: {e}{}", goal.zone, self.heard(told))),
                }
            }
            let Some(goal) = done else {
                let text = goals[0].text.clone();
                self.fault(format!(
                    "{name} stops after {} steps at \"{text}\": {}",
                    n - 1,
                    why.join("; ")
                ));
                return Err("stopped".into());
            };
            self.say(format!(
                "PASS {name} {n} (area {}, {} scenes, {:.0} s) {}",
                goal.zone,
                self.scenes - scenes,
                started.elapsed().as_secs_f32(),
                goal.text
            ));
            self.save_and_load()?;
        }
        Err(format!("{name} does not end within {MOST_STEPS} steps"))
    }
}

/// What the journal's texts ask the character to bring (LandSandBoat's item
/// numbers), by a part of its name.
const ASKED: [(&str, u16, usize); 13] = [
    ("Crystal Bass", 4528, 1),
    ("Pickaxe", 605, 1),
    ("Prelate Key", 1137, 1),
    ("Crest of Davoi", 4377, 1),
    ("Seedspall Lux", 2740, 1),
    ("Seedspall Luna", 2741, 1),
    ("Seedspall Astrum", 2742, 1),
    ("Bee Pollen", 9082, 3),
    ("Mandragora Dewdrop", 9083, 3),
    ("Orcish Armor Plate", 2757, 1),
    ("Quadav Backscale", 2758, 1),
    ("Yagudo Caulk", 2759, 1),
    ("Gysahl Greens", 4545, 12),
];

/// Where a line the journal does not show yet begins.
fn begins(name: &str) -> Vec<Goal> {
    let (zone, text) = match name {
        "Goddess" => (105, "Examine the Cavernous Maw in Batallia Downs."),
        "Crystalline" => (245, ""),
        "Kupo" => (244, ""),
        "Shantotto" => (239, ""),
        "Abyssea" => (246, "Speak with Joachim in Port Jeuno."),
        "Adoulin" => (245, "Speak with Darcia in Lower Jeuno."),
        _ => (230, ""),
    };
    hinted(guide::Hint {
        topic: guide::Topic::Rov,
        title: format!("{name} begins"),
        zones: vec![zone],
        text: text.into(),
        active: true,
        who: if text.is_empty() {
            guide::Who::Holding(String::new())
        } else {
            guide::Who::InText
        },
    })
}

/// The goals of a step known by its text: each area it names.
fn hinted(hint: guide::Hint) -> Vec<Goal> {
    hint.zones
        .iter()
        .map(|zone| Goal {
            zone: *zone,
            act: match &hint.who {
                guide::Who::Id(id) => Act::Talk(*id),
                guide::Who::Holding(name) if name.is_empty() => Act::Arrive,
                _ => Act::Named(hint.clone()),
            },
            text: format!("{}: {}", hint.title, hint.text),
            items: ASKED
                .iter()
                .filter(|(name, ..)| hint.text.contains(name))
                .flat_map(|(_, item, count)| vec![*item; *count])
                .collect(),
            gil: if hint.text.contains("5,000 gil") {
                5000
            } else {
                0
            },
            rank: 0,
        })
        .collect()
}

/// Run the lines `names` (a nation first) one after the other with one
/// character. `Ok(false)`: something did not work; the report says what.
pub fn playthrough(
    output: PathBuf,
    catalog: PathBuf,
    graph: Arc<world_host::connections::Graph>,
    names: &[String],
) -> Result<bool, String> {
    let lines = names
        .iter()
        .map(|n| {
            LINES
                .iter()
                .find(|(name, _)| name == n)
                .copied()
                .ok_or(format!(
                    "{n}: not one of {}",
                    LINES.map(|(name, _)| name).join(", ")
                ))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let Some((_, Line::Nation(campaign))) = lines.first().copied() else {
        return Err("name the nation first".into());
    };
    // Lines named after the nation are all that is walked.
    let lines = if lines.len() > 1 {
        lines[1..].to_vec()
    } else {
        lines
    };
    let events = crate::cutscene::load_events().ok_or("FFXI_EVENTS names no valid event cache")?;
    std::fs::create_dir(&output).map_err(|e| format!("{}: {e}", output.display()))?;
    let choices = crate::area_catalog::read(&catalog)?;
    let places = choices
        .iter()
        .filter_map(|c| c.area_paths())
        .filter_map(|p| {
            let a = asset_cache::area::read(std::path::Path::new(&p.population)).ok()?;
            Some((a.binding().area_ordinal, a.binding().scene))
        })
        .collect();
    let root = output.join("profile");
    std::fs::create_dir_all(&root).map_err(|e| e.to_string())?;
    let mut run = Run {
        areas: Areas {
            choices,
            by_zone: HashMap::new(),
            graph: graph.clone(),
            outfit: false,
        },
        places,
        events: &events,
        root: root.clone(),
        output,
        host: None,
        entry: None,
        recent: Vec::new(),
        seen: Seen::default(),
        picks: Vec::new(),
        report: Vec::new(),
        scenes: 0,
        walked: 0.,
        faults: 0,
        seeking: 0,
        careful: false,
        barred: Vec::new(),
        fills: BTreeMap::new(),
    };
    let start = campaign.start();
    let authority = run.authority(start.area_ordinal)?;
    let scene = run.scene_of(start.area_ordinal).ok_or("no start area")?;
    let mut entry = world_host::identity::CharacterEntry::load(&root);
    let mut host =
        Host::with_connections(authority, entry.gate(), SaveStore::new(&root, scene), graph);
    entry.create_with_nation(
        "Mission".into(),
        Appearance::Default,
        Appearance::Default.implied_look(),
        Some(world_core::jobs::Job::Warrior),
        campaign,
    )?;
    entry.enter(String::new())?;
    host.begin_campaign_character(&entry, Some(Campaign::SanDoria))?;
    let mut cp = host.checkpoint();
    let level = raise_to(&mut cp, 70)?;
    let career = cp.career;
    outfit(&mut cp.inventory, career);
    world_core::melee_skills::project_studies(&mut cp);
    host.restore_checkpoint(cp)?;
    (run.host, run.entry) = (Some(host), Some(entry));
    run.arrived()?;
    run.say(format!(
        "A new character of {} at level {level} (given by the tool), {} areas",
        campaign.label(),
        run.places.len()
    ));
    for (name, line) in lines {
        if let Err(e) = run.line(name, line) {
            if e != "stopped" {
                run.fault(format!("{name}: {e}"));
            }
        }
        if run.host.is_none() {
            break;
        }
    }
    let (scenes, walked, faults) = (run.scenes, run.walked, run.faults);
    run.say(format!(
        "{} scenes played, {walked:.0} m walked, {faults} faults",
        scenes
    ));
    Ok(faults == 0)
}
