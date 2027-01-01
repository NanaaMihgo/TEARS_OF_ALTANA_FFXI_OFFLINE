//! Field doors (re735; private SPEC-field-doors).
//!
//! In the original client a door is a server actor of the zone-object kind
//! whose spawn data carries a four-character tag (`_6ep`). Its parts are the
//! zone placements with that tag and its collision is the zone's region box
//! with the same tag: a solid box built from the record's own transform,
//! entered in the collision grid at zone load. The client never opens a
//! door by itself: the player targets the door and talks to it, the client
//! sends the action to the server, and the server answers with the door's
//! status. Status 8 (or 0x1A/0x1D) runs the door's open routine (it starts
//! the `door/<tag>/open` scheduler on the door and switches the tag's
//! collision off at once); status 9 (or 0x1B/0x1E/0x2E) runs the close
//! routine (`clos`, collision back on at once). The client keeps no hold
//! time: a door stays open until the server sends 9.
//!
//! The engine is the server. Here the authority keeps, per session, which
//! of the zone's doors are open, writes 8/9 status changes for the viewer
//! (which plays the owned schedulers on the drawn door parts), and blocks
//! the player's body with every closed door's box. Door state is session
//! presentation: it is never part of a checkpoint, save or journal record,
//! and a new area (or a restored session) starts with every door closed, as
//! the client does at zone load.
//!
//! Engine policy (server data the client does not carry): the actor → tag
//! binding (baked from the owned entity names in door-entity order), the
//! hold time ([`HOLD_TICKS`]), closing only once every body is clear of the
//! doorway, talk reach ([`REACH`]), and which doors stay locked
//! ([`gated`]).
//!
//! Levers (re744; private SPEC-field-levers-re744). In the client a lever
//! is the same zone-object actor as a door, with its own tag, parts, box and
//! `open`/`clos` programs (the pull), and it holds no link to any door: the
//! server answers the talk by sending the lever's status and the door's.
//! The engine, as the server, links each baked lever to the doors its
//! group opens ([`Door::opens`]): using the lever pulls it (status 8) and
//! opens those doors with the ordinary hold; both close (9) when their
//! holds run out. A door a lever opens is locked to talk.
//!
//! Dungeon gates (`crate::dungeon_gates`). The Eldieme Necropolis' gates
//! stand open or shut until a switch plate moves them (an opening without a
//! hold), some of them from the moment the area is entered; Garlaige
//! Citadel's open a moment after the talk and for their own time
//! ([`Runtime::open_for`], [`Runtime::open_later`], [`Runtime::release`]).
//!
//! Floor slabs (re747). In the client every `_` region box is a solid in
//! the zone's collision grid while its door is closed (SPEC-field-doors §3),
//! so a closed trapdoor (Castle Oztroja's `_47a`, 4 x 0.25 x 4 m) is the
//! floor over its hole (SPEC-field-levers-re744 §1). The bake keeps the flat
//! boxes no door entity joined ([`Catalog::floors`]); no server status ever
//! opens them, so their top faces join the area's collision for good
//! ([`Runtime::floor_triangles`], `Authority::with_field_doors`): ground for
//! the player and every other body, the zone-line crossing and the saved
//! pose alike. A slab hanging 0.5-2 m over the zone's own floor (Oldton
//! Movalpolos' 1.7 m plates) is left out: the client sweeps a body only to
//! about 1 m, so it walks under such a box, while the engine's motor tests
//! up to 1.8 m and would stop at it ([`Floor::hangs_over`]). Standing
//! unjoined boxes stay passable, as before.
//!
//! Lids. A flat box a door entity owns (the Sewer Lid of Bostaunieux
//! Oubliette, the one way down into the lower level) is the floor while it
//! is closed and no floor at all while it is open ([`Door::is_lid`]): it
//! stands in nobody's way, and [`Runtime::collision`] swaps the area's
//! collision between the two as the lifts do. A door cache baked before the
//! lids joined holds them as slabs; [`Catalog::with_lids`] turns those into
//! doors by the name and place of their entity (`content/lsb/area-npcs.tsv`).
//!
//! Other bodies (re744). The client never opens a door for anyone: an NPC
//! or monster position is the server's, and the client only draws it. The
//! engine's policy: closed doors block area NPCs, monsters and party
//! companions as they block the player ([`Runtime::obstacles`] at each
//! body's feet), no door opens for them, and a door does not close while
//! any body stands in its doorway ([`Runtime::settle_bodies`]).
use crate::collision::BodyObstacle;
use glam::{Vec2, Vec3, Vec3Swizzles};
use std::sync::Arc;

/// Status the server sends to open a door (SPEC-event-door-status §2).
pub const OPEN: u8 = 8;
/// Status the server sends to close a door.
pub const CLOSE: u8 = 9;
/// Engine policy: an opened door is held open for 7 s of host ticks
/// (60 per second) before the server closes it.
pub const HOLD_TICKS: u64 = 7 * 60;
/// Engine policy: the door answers talk within the engine's talk reach,
/// measured from the player's feet to the door's doorway (its box footprint).
pub const REACH: f32 = 2.5;
/// The body radius the movement rules use.
const BODY_RADIUS: f32 = 0.3;
/// Engine policy: a door does not close while the player's body is within
/// this distance of its doorway.
pub const CLEARANCE: f32 = 0.5;
/// The body height the movement rules use.
const BODY_HEIGHT: f32 = 1.8;
/// A door box at most this thick and at least this wide on both sides is a
/// lid (the bake's floor slab sizes).
const LID_THICKNESS: f32 = 0.5;
const LID_SIDE: f32 = 1.;
/// Doors held per zone (the owned census peak is 65 tags).
pub const MAX_DOORS: usize = 128;
/// Status writes kept for the viewer (a switch plate of the Eldieme
/// Necropolis writes 28 at once).
const MAX_WRITES: usize = 1024;

/// One door of a zone: its owned entity, tag and collision box.
#[derive(Clone, Debug, PartialEq)]
pub struct Door {
    /// The door actor's entity id (`0x01000000 | zone << 12 | index`).
    pub id: u32,
    /// Its owned name ("Door:Helbort's Blades").
    pub name: String,
    pub tag: [u8; 4],
    /// Engine-frame (Y up) box centre.
    pub centre: Vec3,
    /// Full box extents (the record's absolute scale).
    pub extent: Vec3,
    /// The record's turn about the vertical axis (radians).
    pub yaw: f32,
    /// Locked by the bake's engine policy from owned data (re737): a lever
    /// or event (mission, key) door the authority does not serve.
    pub locked: bool,
    /// The doors this entry opens when used (re744): set only for a lever.
    pub opens: Vec<u32>,
}

impl Door {
    /// `p` in the box's own frame (the region record's containment rule:
    /// x' = dx cos - dz sin, z' = dx sin + dz cos).
    fn local(&self, p: Vec3) -> Vec3 {
        let d = p - self.centre;
        let (s, c) = self.yaw.sin_cos();
        Vec3::new(d.x * c - d.z * s, d.y, d.x * s + d.z * c)
    }

    /// The horizontal distance from `p` to the box footprint (0 inside).
    pub fn footprint_distance(&self, p: Vec3) -> f32 {
        let l = self.local(p);
        let half = Vec2::new(self.extent.x, self.extent.z) * 0.5;
        let q = Vec2::new(l.x, l.z);
        (q.abs() - half).max(Vec2::ZERO).length()
    }

    /// How far along the ray from `from` (unit direction `way`) the box is
    /// met, each side at least 0.4 m thick so a thin leaf is easily hit.
    pub fn ray(&self, from: Vec3, way: Vec3) -> Option<f32> {
        let (o, d) = (self.local(from), self.local(self.centre + way));
        let half = (self.extent * 0.5).max(Vec3::splat(0.2));
        let (mut near, mut far) = (0f32, f32::MAX);
        for i in 0..3 {
            if d[i].abs() < 1e-6 {
                if o[i].abs() > half[i] {
                    return None;
                }
                continue;
            }
            let (a, b) = ((-half[i] - o[i]) / d[i], (half[i] - o[i]) / d[i]);
            near = near.max(a.min(b));
            far = far.min(a.max(b));
        }
        (near <= far).then_some(near)
    }

    /// Where its name and the target mark stand: over the doorway's sill.
    pub fn sill(&self) -> Vec3 {
        self.centre - Vec3::Y * (self.extent.y * 0.5)
    }

    /// Whether `eye` sees the door: nothing stands before it. Its own leaf,
    /// which a zone's walls may hold too, does not count.
    pub fn in_sight(&self, world: &crate::collision::CollisionWorld, eye: Vec3) -> bool {
        let to = self.centre - eye;
        let way = to.normalize_or_zero();
        let far = self.ray(eye, way).unwrap_or(to.length());
        world
            .segment_hit(eye, eye + way * (far - 0.5).max(0.))
            .is_none()
    }

    /// Whether this is a lid: a flat box whose top is walked on.
    pub fn is_lid(&self) -> bool {
        !self.is_lever()
            && self.extent.y <= LID_THICKNESS
            && self.extent.x.min(self.extent.z) >= LID_SIDE
    }

    /// The box's top face, the floor a closed lid is.
    fn top_face(&self) -> [[[f32; 3]; 3]; 2] {
        Floor {
            tag: self.tag,
            centre: self.centre,
            extent: self.extent,
            yaw: self.yaw,
        }
        .top()
    }

    fn bottom(&self) -> f32 {
        self.centre.y - self.extent.y * 0.5
    }

    fn top(&self) -> f32 {
        self.centre.y + self.extent.y * 0.5
    }

    /// Whether a standing body at `feet` comes within `margin` of the box.
    pub fn touches_body(&self, feet: Vec3, margin: f32) -> bool {
        feet.y < self.top()
            && feet.y + BODY_HEIGHT > self.bottom()
            && self.footprint_distance(feet) < BODY_RADIUS + margin
    }

    /// Whether this entry is a lever (it opens other doors).
    pub fn is_lever(&self) -> bool {
        !self.opens.is_empty()
    }

    /// Whether the door is within talk reach of the player's feet.
    pub fn in_reach(&self, feet: Vec3) -> bool {
        feet.y < self.top() + 1.
            && feet.y + BODY_HEIGHT > self.bottom() - 1.
            && self.footprint_distance(feet) <= REACH
    }

    /// The closed box as the movement rules' body obstacles: a row of
    /// standing cylinders along the box's long side, its short side their
    /// diameter, 0.1 m apart (the movement step), so a 0.3 m body cannot
    /// enter the box from either face.
    pub fn obstacles(&self) -> Vec<BodyObstacle> {
        let (s, c) = self.yaw.sin_cos();
        // Local x and z axes in the world (the inverse turn).
        let ax = Vec3::new(c, 0., -s);
        let az = Vec3::new(s, 0., c);
        let (along, long, short) = if self.extent.x >= self.extent.z {
            (ax, self.extent.x, self.extent.z)
        } else {
            (az, self.extent.z, self.extent.x)
        };
        let n = ((long / 0.1).ceil() as usize).clamp(1, 200);
        let feet_y = self.bottom();
        (0..=n)
            .map(|i| {
                let t = -0.5 * long + long * i as f32 / n as f32;
                let at = self.centre + along * t;
                BodyObstacle {
                    feet: Vec3::new(at.x, feet_y, at.z),
                    radius: (short * 0.5).max(0.02),
                    height: self.extent.y,
                }
            })
            .collect()
    }
}

/// One zone's doors and the owned message its locked doors give.
#[derive(Clone, Debug, PartialEq)]
pub struct ZoneDoors {
    pub zone: u16,
    pub doors: Vec<Door>,
    /// The zone's owned "locked" message ("The door is locked..."), when
    /// the zone's message file holds one.
    pub locked: Option<&'static str>,
    /// The owned lines its gates say (`crate::dungeon_gates::Line`).
    pub lines: Vec<(crate::dungeon_gates::Line, &'static str)>,
}

/// One closed floor slab (re747): a flat `_` box no door entity joined.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Floor {
    pub tag: [u8; 4],
    /// Engine-frame (Y up) box centre.
    pub centre: Vec3,
    /// Full box extents.
    pub extent: Vec3,
    /// The record's turn about the vertical axis (radians).
    pub yaw: f32,
}

impl Floor {
    /// The box's top face as two up-facing triangles (engine frame): the
    /// floor a body stands on. Its sides lie in the rim of the hole it
    /// closes (or, for a plate on the ground, are under a step high).
    pub fn top(&self) -> [[[f32; 3]; 3]; 2] {
        let (s, c) = self.yaw.sin_cos();
        let (hx, hz) = (self.extent.x * 0.5, self.extent.z * 0.5);
        let y = self.centre.y + self.extent.y * 0.5;
        // Local (x', z') to world: the inverse of `Door::local`'s turn.
        let at = |x: f32, z: f32| {
            [
                self.centre.x + x * c + z * s,
                y,
                self.centre.z - x * s + z * c,
            ]
        };
        let [a, b, cc, d] = [at(-hx, -hz), at(hx, -hz), at(hx, hz), at(-hx, hz)];
        let up = |t: [[f32; 3]; 3]| {
            let [p, q, r] = t.map(Vec3::from);
            if (q - p).cross(r - p).y >= 0. {
                t
            } else {
                [t[0], t[2], t[1]]
            }
        };
        [up([a, b, cc]), up([a, cc, d])]
    }

    /// Whether the slab hangs over a floor of `world` a body walks under
    /// (re747): at its centre or a point a quarter of each side in, the
    /// highest floor under its top lies more than a step (0.5 m) and at
    /// most a body's height (2 m) below it.
    pub fn hangs_over(&self, world: &crate::collision::CollisionWorld) -> bool {
        let top = self.centre.y + self.extent.y * 0.5;
        let (s, c) = self.yaw.sin_cos();
        let (qx, qz) = (self.extent.x * 0.25, self.extent.z * 0.25);
        [(0., 0.), (-qx, -qz), (qx, -qz), (qx, qz), (-qx, qz)]
            .into_iter()
            .any(|(x, z)| {
                let p = Vec2::new(self.centre.x + x * c + z * s, self.centre.z - x * s + z * c);
                world
                    .ground(p, top - 0.5)
                    .is_some_and(|g| top - g.height <= 2.)
            })
    }
}

/// One zone's floor slabs (re747).
#[derive(Clone, Debug, PartialEq)]
pub struct ZoneFloors {
    pub zone: u16,
    pub floors: Vec<Floor>,
}

/// Every zone's doors: session configuration (like the event runner),
/// never progress.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Catalog {
    pub zones: Vec<ZoneDoors>,
    /// re747: the zones' closed floor slabs.
    pub floors: Vec<ZoneFloors>,
}

impl Catalog {
    pub fn zone(&self, zone: u16) -> Option<&ZoneDoors> {
        self.zones.iter().find(|z| z.zone == zone)
    }

    /// The catalog with every slab a lid entity owns as that entity's door.
    pub fn with_lids(mut self) -> Self {
        for z in &mut self.floors {
            let zone = z.zone;
            let mut lids = Vec::new();
            z.floors.retain(|f| {
                let lid = crate::lsb_npcs::area_posts().iter().find(|p| {
                    p.zone == zone && p.name.ends_with("Lid") && p.position.distance(f.centre) < 1.
                });
                if let Some(p) = lid {
                    lids.push(Door {
                        id: p.id,
                        name: p.name.into(),
                        tag: f.tag,
                        centre: f.centre,
                        extent: f.extent,
                        yaw: f.yaw,
                        locked: false,
                        opens: Vec::new(),
                    });
                }
                lid.is_none()
            });
            if lids.is_empty() {
                continue;
            }
            match self.zones.iter_mut().find(|d| d.zone == zone) {
                Some(d) => d.doors.extend(lids),
                None => self.zones.push(ZoneDoors {
                    zone,
                    doors: lids,
                    locked: None,
                    lines: Vec::new(),
                }),
            }
        }
        self
    }

    /// The zone's closed floor slabs (re747).
    pub fn floors(&self, zone: u16) -> &[Floor] {
        self.floors
            .iter()
            .find(|z| z.zone == zone)
            .map_or(&[], |z| &z.floors[..])
    }
}

/// Engine text for a locked door in a zone whose message file has none.
pub const LOCKED: &str = "The door is locked.";

/// Mission doors the authority gates (re702 notes: rooms the engine already
/// keeps behind mission state). At the door itself they stay locked; their
/// missions are still served by the authority's own actors.
pub fn gated(id: u32) -> bool {
    use crate::nation_events as e;
    [
        e::BASTOK_EMBASSY.id,
        e::WINDURST_EMBASSY.id,
        e::AUDIENCE_CHAMBER.id,
        e::VESTAL_CHAMBER.id,
        e::PRESIDENTS_OFFICE.id,
        crate::nation_mission::rank_three::PRINCE_DOOR,
        crate::nation_mission::PAPAL_CHAMBERS,
        crate::nation_mission::royal::STONE_DOOR,
    ]
    .contains(&id)
}

/// One status change for the viewer (8 open, 9 close) at a host tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Write {
    /// Increases by one per write in the session (the viewer's cursor).
    pub serial: u64,
    pub tick: u64,
    pub id: u32,
    pub status: u8,
}

/// What a talk to a door did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    Opened,
    /// Already open: the hold restarts.
    Held,
    Locked(&'static str),
}

/// A door that stands open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Opened {
    id: u32,
    /// The tick it opened at or was last held.
    since: u64,
    /// Ticks it is held; `None`: until [`Runtime::release`] lets it go.
    hold: Option<u64>,
}

/// A door that opens at a tick to come.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Opening {
    id: u32,
    at: u64,
    hold: u64,
}

/// The session's door state for the current zone.
#[derive(Clone, Debug, Default)]
pub struct Runtime {
    catalog: Option<Arc<Catalog>>,
    zone: Option<u16>,
    open: Vec<Opened>,
    later: Vec<Opening>,
    writes: Vec<Write>,
    serial: u64,
    /// The area's collision with its lids open (no floor there) and closed.
    worlds: Option<LidWorlds>,
}

/// The area's own collision, and it with the lids' tops.
#[derive(Clone)]
struct LidWorlds {
    zone: u16,
    open: Arc<crate::collision::CollisionWorld>,
    closed: Arc<crate::collision::CollisionWorld>,
}

impl std::fmt::Debug for LidWorlds {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "LidWorlds({})", self.zone)
    }
}

impl Runtime {
    pub fn configured(&self) -> bool {
        self.catalog.is_some()
    }

    pub fn configure(&mut self, catalog: Arc<Catalog>) {
        self.catalog = Some(catalog);
        self.zone = None;
        self.open.clear();
        self.later.clear();
    }

    /// The doors of the zone in play, if any.
    pub fn doors(&self) -> &[Door] {
        self.zone_doors().map_or(&[], |z| &z.doors[..])
    }

    fn zone_doors(&self) -> Option<&ZoneDoors> {
        self.catalog.as_ref()?.zone(self.zone?)
    }

    pub fn zone(&self) -> Option<u16> {
        self.zone
    }

    pub fn door(&self, id: u32) -> Option<&Door> {
        self.doors().iter().find(|d| d.id == id)
    }

    pub fn is_open(&self, id: u32) -> bool {
        self.open.iter().any(|o| o.id == id)
    }

    /// Whether the door is open or about to be.
    pub fn opens(&self, id: u32) -> bool {
        self.is_open(id) || self.later.iter().any(|o| o.id == id)
    }

    /// The zone's owned line `line`, when its message file holds it.
    pub fn line(&self, line: crate::dungeon_gates::Line) -> Option<&'static str> {
        let lines = &self.zone_doors()?.lines;
        lines
            .iter()
            .find(|(l, _)| *l == line)
            .map(|(_, text)| *text)
    }

    /// The zone's owned "locked" message, else the engine's.
    pub fn locked_line(&self) -> &'static str {
        self.zone_doors().and_then(|z| z.locked).unwrap_or(LOCKED)
    }

    /// Enter `zone` (or none): every door starts closed, as at zone load,
    /// but the gates that stand open until they are moved
    /// (`crate::dungeon_gates::open_at_first`).
    pub fn enter(&mut self, zone: Option<u16>) {
        if self.zone != zone {
            self.zone = zone;
            self.open.clear();
            self.later.clear();
            // The writes are the last zone's: the viewer starts over.
            self.writes.clear();
            let standing: Vec<u32> = match zone {
                Some(z) => self
                    .doors()
                    .iter()
                    .filter(|d| crate::dungeon_gates::open_at_first(z, d.tag))
                    .map(|d| d.id)
                    .collect(),
                None => Vec::new(),
            };
            for id in standing {
                // Long open when the player arrives (tick 0).
                self.open_for(id, 0, None);
            }
        }
    }

    fn write(&mut self, tick: u64, id: u32, status: u8) {
        self.serial += 1;
        if self.writes.len() == MAX_WRITES {
            self.writes.remove(0);
        }
        self.writes.push(Write {
            serial: self.serial,
            tick,
            id,
            status,
        });
    }

    /// Status writes after `serial` (the viewer's cursor).
    pub fn writes_after(&self, serial: u64) -> impl Iterator<Item = &Write> {
        self.writes.iter().filter(move |w| w.serial > serial)
    }

    /// The nearest door within talk reach of `feet`, preferring `target`.
    pub fn reachable(&self, feet: Vec3, target: Option<u32>) -> Option<&Door> {
        if let Some(d) = target.and_then(|t| self.door(t)) {
            if d.in_reach(feet) {
                return Some(d);
            }
        }
        self.doors()
            .iter()
            .filter(|d| d.in_reach(feet))
            .min_by(|a, b| {
                a.footprint_distance(feet)
                    .total_cmp(&b.footprint_distance(feet))
            })
    }

    /// The player talks to door `id` at `tick`. A locked door gives its
    /// zone's message and stays shut; otherwise it opens (status 8) or, if
    /// already open, its hold restarts. A lever (re744) is pulled (status 8
    /// on the lever) and opens its doors the same way, mission-gated doors
    /// excepted; using it again restarts every hold.
    pub fn talk(&mut self, id: u32, tick: u64, locked: bool) -> Option<Answer> {
        let opens = self.door(id)?.opens.clone();
        if locked {
            return Some(Answer::Locked(self.locked_line()));
        }
        let answer = self.open_one(id, tick);
        for door in opens {
            if self.door(door).is_some() && !gated(door) {
                self.open_one(door, tick);
            }
        }
        Some(answer)
    }

    fn open_one(&mut self, id: u32, tick: u64) -> Answer {
        self.open_for(id, tick, Some(HOLD_TICKS))
    }

    /// Open door `id` at `tick` and hold it `hold` ticks (`None`: until
    /// [`Self::release`]); one that is open already is held anew.
    pub fn open_for(&mut self, id: u32, tick: u64, hold: Option<u64>) -> Answer {
        self.later.retain(|o| o.id != id);
        if let Some(open) = self.open.iter_mut().find(|o| o.id == id) {
            (open.since, open.hold) = (tick, hold);
            return Answer::Held;
        }
        self.open.push(Opened {
            id,
            since: tick,
            hold,
        });
        self.write(tick, id, OPEN);
        Answer::Opened
    }

    /// Open door `id` at the later tick `at`, held `hold` ticks from then.
    pub fn open_later(&mut self, id: u32, at: u64, hold: u64) {
        if !self.opens(id) {
            self.later.push(Opening { id, at, hold });
        }
    }

    /// Let door `id` go: it closes as soon as its doorway is clear.
    pub fn release(&mut self, id: u32, tick: u64) {
        self.later.retain(|o| o.id != id);
        if let Some(open) = self.open.iter_mut().find(|o| o.id == id) {
            (open.since, open.hold) = (tick, Some(0));
        }
    }

    /// Close door `id` at once (a switch plate, which stands in nobody's
    /// way).
    pub fn shut(&mut self, id: u32, tick: u64) {
        self.later.retain(|o| o.id != id);
        if self.is_open(id) {
            self.open.retain(|o| o.id != id);
            self.write(tick, id, CLOSE);
        }
    }

    /// Close every door whose hold has run out and whose doorway the
    /// player's body is clear of (status 9). Returns how many closed.
    pub fn settle(&mut self, tick: u64, feet: Vec3) -> usize {
        self.settle_bodies(tick, &[feet]).len()
    }

    /// [`Self::settle`] with every body that can stand in a doorway (re744:
    /// the player, area NPCs and monsters, party companions): a door does
    /// not close while any of them is in it. Opens what was to open by now
    /// ([`Self::open_later`]) and returns the doors that closed.
    pub fn settle_bodies(&mut self, tick: u64, bodies: &[Vec3]) -> Vec<u32> {
        let due: Vec<Opening> = self
            .later
            .iter()
            .filter(|o| tick >= o.at)
            .copied()
            .collect();
        for o in due {
            self.open_for(o.id, tick, Some(o.hold));
        }
        let mut closing = Vec::new();
        for o in &self.open {
            let Some(door) = self.door(o.id) else {
                closing.push(o.id);
                continue;
            };
            if o.hold
                .is_some_and(|hold| tick.saturating_sub(o.since) >= hold)
                && !bodies.iter().any(|f| door.touches_body(*f, CLEARANCE))
            {
                closing.push(o.id);
            }
        }
        for id in &closing {
            self.open.retain(|o| o.id != *id);
            if self.door(*id).is_some() {
                self.write(tick, *id, CLOSE);
            }
        }
        closing
    }

    /// The collision the area should use now, when it is not `current`: its
    /// own world with the lids' tops while they are closed, without them
    /// while one is open. A `current` this runtime did not make is the
    /// area's own (as `lifts::Runtime::collision`).
    pub fn collision(
        &mut self,
        current: &Arc<crate::collision::CollisionWorld>,
        scene: u64,
    ) -> Option<Arc<crate::collision::CollisionWorld>> {
        let zone = self.zone?;
        let lids: Vec<Door> = self
            .doors()
            .iter()
            .filter(|d| d.is_lid())
            .cloned()
            .collect();
        if lids.is_empty() {
            self.worlds = None;
            return None;
        }
        if !self.worlds.as_ref().is_some_and(|w| {
            w.zone == zone && (Arc::ptr_eq(current, &w.open) || Arc::ptr_eq(current, &w.closed))
        }) {
            let tops = lids.iter().flat_map(Door::top_face);
            self.worlds = Some(LidWorlds {
                zone,
                open: current.clone(),
                closed: Arc::new(current.with_triangles(tops, scene)),
            });
        }
        let any_open = lids.iter().any(|d| self.is_open(d.id));
        let w = self.worlds.as_ref()?;
        let want = if any_open { &w.open } else { &w.closed };
        (!Arc::ptr_eq(current, want)).then(|| want.clone())
    }

    /// The top faces of the floor slabs of the zone in play (re747), to
    /// join its collision `world`: empty without a catalog, a zone or
    /// slabs; a slab that hangs over `world`'s floor is left out.
    pub fn floor_triangles(&self, world: &crate::collision::CollisionWorld) -> Vec<[[f32; 3]; 3]> {
        match (self.catalog.as_ref(), self.zone) {
            (Some(c), Some(zone)) => c
                .floors(zone)
                .iter()
                .filter(|f| !f.hangs_over(world))
                .flat_map(Floor::top)
                .collect(),
            _ => Vec::new(),
        }
    }

    /// The closed doors near `feet` as body obstacles. A door the body
    /// already overlaps (a restored or event-placed pose) does not block,
    /// so the player can always step out of a doorway. Any body's feet may
    /// be given (re744: NPCs, monsters and companions use it too). A lever
    /// never blocks: its box hangs above the 1 m the client sweeps a body
    /// through (SPEC-field-levers-re744).
    pub fn obstacles(&self, feet: Vec3) -> Vec<BodyObstacle> {
        self.doors()
            .iter()
            .filter(|d| !self.is_open(d.id) && !d.is_lever() && !d.is_lid())
            .filter(|d| d.centre.xz().distance(feet.xz()) < 12.)
            .filter(|d| !d.touches_body(feet, 0.))
            .flat_map(Door::obstacles)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::collision::{CollisionWorld, Player};

    fn floor() -> CollisionWorld {
        CollisionWorld::new([
            [[-20., 0., -20.], [20., 0., 20.], [20., 0., -20.]],
            [[-20., 0., -20.], [-20., 0., 20.], [20., 0., 20.]],
        ])
    }

    /// A doorway at z = 0, 2.4 m wide along x, 0.15 m thick, 3 m tall.
    fn door(yaw: f32) -> Door {
        Door {
            id: 0x010e60aa,
            name: "Door:Helbort's Blades".into(),
            tag: *b"_6ep",
            centre: Vec3::new(0., 1.5, 0.),
            extent: Vec3::new(2.4, 3., 0.15),
            yaw,
            locked: false,
            opens: Vec::new(),
        }
    }

    #[test]
    fn a_ray_meets_the_door_it_points_at() {
        for yaw in [0., 0.7, std::f32::consts::FRAC_PI_2] {
            let d = door(yaw);
            let from = Vec3::new(3., 2., 5.);
            let hit = d.ray(from, (d.centre - from).normalize()).unwrap();
            assert!(hit > 0. && hit < from.distance(d.centre), "{hit}");
            assert!(d.ray(from, Vec3::Y).is_none());
            assert!(d.ray(from, (from - d.centre).normalize()).is_none());
        }
    }

    /// A handle 3 m before the doorway that opens it, the door itself
    /// locked to talk (Castle Oztroja's Brass Door and its Handle).
    fn lever_runtime() -> Runtime {
        let mut locked_door = door(0.);
        locked_door.locked = true;
        let lever = Door {
            id: 0x010e60ab,
            name: "Handle".into(),
            tag: *b"_6eq",
            centre: Vec3::new(2., 1.1, -3.),
            extent: Vec3::new(0.32, 0.33, 0.73),
            yaw: 0.,
            locked: false,
            opens: vec![0x010e60aa],
        };
        let mut r = Runtime::default();
        r.configure(Arc::new(Catalog {
            zones: vec![ZoneDoors {
                zone: 230,
                doors: vec![locked_door, lever],
                locked: Some("The door is firmly shut."),
                lines: Vec::new(),
            }],
            ..Default::default()
        }));
        r.enter(Some(230));
        r
    }

    fn runtime(locked: Option<&'static str>) -> Runtime {
        let mut r = Runtime::default();
        r.configure(Arc::new(Catalog {
            zones: vec![ZoneDoors {
                zone: 230,
                doors: vec![door(0.)],
                locked,
                lines: Vec::new(),
            }],
            ..Default::default()
        }));
        r.enter(Some(230));
        r
    }

    fn walk(r: &Runtime, from: Vec3, frames: usize) -> Vec3 {
        let world = floor();
        let mut p = Player::new(from);
        for _ in 0..frames {
            let bodies = r.obstacles(p.position);
            // Walk toward +z (camera yaw pi faces +z).
            p.tick_with_stride(
                &world,
                Vec2::Y,
                (std::f32::consts::PI, 1.),
                1. / 60.,
                &bodies,
            );
        }
        p.position
    }

    #[test]
    fn a_closed_door_blocks_and_an_open_door_lets_the_body_through() {
        let mut r = runtime(None);
        let start = Vec3::new(0., 0., -2.);
        let stopped = walk(&r, start, 120);
        assert!(stopped.z < -0.3 && stopped.z > -0.6, "{stopped:?}");
        assert_eq!(r.talk(0x010e60aa, 10, false), Some(Answer::Opened));
        let through = walk(&r, start, 120);
        assert!(through.z > 2., "{through:?}");
        // Beside the doorway the zone's own walls (none here) decide.
        let beside = walk(&runtime(None), Vec3::new(3., 0., -2.), 120);
        assert!(beside.z > 2.);
    }

    #[test]
    fn the_door_holds_then_closes_only_once_the_doorway_is_clear() {
        let mut r = runtime(None);
        assert_eq!(r.talk(0x010e60aa, 100, false), Some(Answer::Opened));
        assert_eq!(r.writes_after(0).count(), 1);
        let w = *r.writes_after(0).next().unwrap();
        assert_eq!((w.status, w.tick, w.id), (OPEN, 100, 0x010e60aa));
        let away = Vec3::new(0., 0., 5.);
        assert_eq!(r.settle(100 + HOLD_TICKS - 1, away), 0);
        // Standing in the doorway keeps it open past the hold.
        assert_eq!(r.settle(100 + HOLD_TICKS, Vec3::new(0.5, 0., 0.3)), 0);
        assert!(r.is_open(0x010e60aa));
        // Talking again restarts the hold and writes nothing.
        assert_eq!(r.talk(0x010e60aa, 600, false), Some(Answer::Held));
        assert_eq!(r.settle(600 + HOLD_TICKS - 1, away), 0);
        assert_eq!(r.settle(600 + HOLD_TICKS, away), 1);
        assert!(!r.is_open(0x010e60aa));
        let last: Vec<_> = r.writes_after(w.serial).collect();
        assert_eq!(last.len(), 1);
        assert_eq!((last[0].status, last[0].tick), (CLOSE, 600 + HOLD_TICKS));
    }

    #[test]
    fn a_locked_door_gives_the_zone_message_and_stays_shut() {
        let mut r = runtime(Some("The door is locked..."));
        assert_eq!(
            r.talk(0x010e60aa, 5, true),
            Some(Answer::Locked("The door is locked..."))
        );
        assert!(!r.is_open(0x010e60aa));
        assert_eq!(r.writes_after(0).count(), 0);
        assert_eq!(
            runtime(None).talk(0x010e60aa, 5, true),
            Some(Answer::Locked(LOCKED))
        );
        assert!(gated(crate::nation_mission::royal::STONE_DOOR));
        assert!(gated(crate::nation_events::AUDIENCE_CHAMBER.id));
        assert!(!gated(0x010e60aa));
    }

    #[test]
    fn reach_obstacles_and_zone_entry_follow_the_box() {
        let mut r = runtime(None);
        // A turned door (a quarter turn) runs along z.
        let d = door(std::f32::consts::FRAC_PI_2);
        assert!(d.footprint_distance(Vec3::new(0., 0., 1.1)) < 1e-4);
        assert!((d.footprint_distance(Vec3::new(1., 0., 0.)) - 0.925).abs() < 1e-3);
        assert!(door(0.).in_reach(Vec3::new(0., 0., -2.4)));
        assert!(!door(0.).in_reach(Vec3::new(0., 0., -2.7)));
        assert!(r.reachable(Vec3::new(0., 0., -2.), None).is_some());
        assert!(r.reachable(Vec3::new(0., 0., -6.), None).is_none());
        // A body already in the doorway is never trapped by it.
        assert!(r.obstacles(Vec3::new(0., 0., 0.)).is_empty());
        assert!(!r.obstacles(Vec3::new(0., 0., -2.)).is_empty());
        r.talk(0x010e60aa, 1, false);
        assert!(r.obstacles(Vec3::new(0., 0., -2.)).is_empty());
        // Entering another zone (or the same zone again after a change)
        // starts every door closed.
        r.enter(Some(231));
        assert!(r.doors().is_empty());
        r.enter(Some(230));
        assert!(!r.is_open(0x010e60aa));
        assert_eq!(r.talk(0x0bad, 1, false), None);
    }

    #[test]
    fn a_lever_opens_its_door_which_stays_shut_to_talk() {
        let mut r = lever_runtime();
        let lever = r.door(0x010e60ab).unwrap().clone();
        assert!(lever.is_lever() && !r.door(0x010e60aa).unwrap().is_lever());
        // Talking to the door itself gives the zone's message.
        assert_eq!(
            r.talk(0x010e60aa, 1, true),
            Some(Answer::Locked("The door is firmly shut."))
        );
        assert!(!r.is_open(0x010e60aa));
        // From beside the handle the handle is the nearer entry.
        let feet = Vec3::new(2., 0., -4.5);
        assert_eq!(r.reachable(feet, None).map(|d| d.id), Some(0x010e60ab));
        assert_eq!(r.talk(0x010e60ab, 10, false), Some(Answer::Opened));
        assert!(r.is_open(0x010e60ab) && r.is_open(0x010e60aa));
        let w: Vec<_> = r
            .writes_after(0)
            .map(|w| (w.id, w.status, w.tick))
            .collect();
        assert_eq!(w, vec![(0x010e60ab, OPEN, 10), (0x010e60aa, OPEN, 10)]);
        // The open door lets the body through.
        let through = walk(&r, Vec3::new(0., 0., -2.), 120);
        assert!(through.z > 2., "{through:?}");
        // Pulling again restarts both holds; both close together after.
        assert_eq!(r.talk(0x010e60ab, 100, false), Some(Answer::Held));
        assert_eq!(r.settle(100 + HOLD_TICKS - 1, Vec3::new(0., 0., 5.)), 0);
        assert_eq!(r.settle(100 + HOLD_TICKS, Vec3::new(0., 0., 5.)), 2);
        assert!(!r.is_open(0x010e60aa) && !r.is_open(0x010e60ab));
    }

    /// re747: a closed trapdoor (Castle Oztroja's `_47a`: 4 x 0.25 x 4 m,
    /// turned half round) over a hole in the floor is ground: a body walks
    /// across the hole on it, and without it stops at the hole's rim.
    #[test]
    fn a_closed_trapdoor_is_the_floor_over_its_hole() {
        // Floor at y 0 with a 4 m hole from z 2 to 6 (x -2..2).
        let quad = |x0: f32, z0: f32, x1: f32, z1: f32| {
            [
                [[x0, 0., z0], [x1, 0., z1], [x1, 0., z0]],
                [[x0, 0., z0], [x0, 0., z1], [x1, 0., z1]],
            ]
        };
        let ground: Vec<[[f32; 3]; 3]> = [
            quad(-20., -20., 20., 2.),
            quad(-20., 6., 20., 20.),
            quad(-20., 2., -2., 6.),
            quad(2., 2., 20., 6.),
        ]
        .into_iter()
        .flatten()
        .collect();
        let trap = Floor {
            tag: *b"_47a",
            centre: Vec3::new(0., -0.125, 4.),
            extent: Vec3::new(4., 0.25, 4.),
            yaw: std::f32::consts::PI,
        };
        let top = trap.top();
        for t in top {
            let [p, q, r] = t.map(Vec3::from);
            assert!((q - p).cross(r - p).y > 0.);
            assert!(t.iter().all(|v| v[1].abs() < 1e-6));
        }
        let mut r = Runtime::default();
        r.configure(Arc::new(Catalog {
            floors: vec![ZoneFloors {
                zone: 151,
                floors: vec![trap],
            }],
            ..Default::default()
        }));
        let holed = CollisionWorld::new(ground.clone());
        assert!(r.floor_triangles(&holed).is_empty());
        r.enter(Some(151));
        assert_eq!(r.floor_triangles(&holed).len(), 2);
        let cross = |world: &CollisionWorld| {
            let mut p = Player::new(Vec3::new(0., 0., -2.));
            for _ in 0..240 {
                p.tick_with_stride(world, Vec2::Y, (std::f32::consts::PI, 1.), 1. / 60., &[]);
            }
            p.position
        };
        let stopped = cross(&holed);
        assert!(stopped.z < 2.5 && stopped.y.abs() < 1e-3, "{stopped:?}");
        let sealed = CollisionWorld::new(ground.iter().copied().chain(r.floor_triangles(&holed)));
        let over = cross(&sealed);
        assert!(over.z > 8. && over.y.abs() < 1e-3, "{over:?}");
        // A slab hanging 1.7 m over a floor is a ceiling a body walks
        // under: it is left out; one 0.2 m over the floor is a plate.
        let hung = Floor {
            centre: Vec3::new(0., 1.6, -10.),
            extent: Vec3::new(1.16, 0.16, 1.04),
            ..trap
        };
        assert!(hung.hangs_over(&holed));
        let plate = Floor {
            centre: Vec3::new(0., 0.1, -10.),
            ..hung
        };
        assert!(!plate.hangs_over(&holed) && !trap.hangs_over(&holed));
        r.enter(Some(230));
        assert!(r.floor_triangles(&holed).is_empty());
    }

    #[test]
    fn a_closed_door_blocks_other_bodies_and_waits_for_them_to_clear() {
        let mut r = runtime(None);
        // An NPC walking at the closed door stops at it, as the player does.
        let world = floor();
        let mut npc = Player::new(Vec3::new(0.5, 0., -2.));
        for _ in 0..120 {
            let bodies = r.obstacles(npc.position);
            npc.tick_grounded_with_obstacles(
                &world,
                Vec2::Y,
                std::f32::consts::PI,
                1. / 60.,
                &bodies,
            );
        }
        assert!(npc.position.z < -0.3, "{:?}", npc.position);
        // Nothing opens it for the NPC; the player's talk does.
        assert!(!r.is_open(0x010e60aa));
        r.talk(0x010e60aa, 10, false);
        // The hold runs out with the player away but an NPC in the
        // doorway: the door waits for it.
        let player = Vec3::new(0., 0., 8.);
        let in_doorway = Vec3::new(0.4, 0., 0.1);
        assert!(r
            .settle_bodies(10 + HOLD_TICKS, &[player, in_doorway])
            .is_empty());
        assert!(r.is_open(0x010e60aa));
        assert_eq!(r.settle_bodies(10 + HOLD_TICKS, &[player]).len(), 1);
    }
}
