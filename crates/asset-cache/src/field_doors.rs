//! Field doors baked from the owned install (re735; private SPEC-field-doors).
//!
//! A zone's field doors join three owned tables:
//! - the zone's door objects (`event_doors::bake_zone_with`): tagged
//!   placements with `door/<tag>/open` and `clos` schedulers, tags in order;
//! - the zone's door collision boxes (`formats::sub_area::zone_door_boxes`):
//!   the region records whose tag starts `_`;
//! - the zone's entity names (file 6720 + zone): the door actors
//!   ([`is_door_actor_name`]: `Door…`, `Gate:` and names ending in a door
//!   word, re737), in entity order;
//! - the zone's owned event scripts (re737): each door entity's own events.
//!
//! The entity → tag binding is server spawn data the owned client files do
//! not carry. re737 joins by owned evidence first, then by order
//! ([`Evidence`]): a name that carries its tag (`Door_1g3`, `Door_5`); the
//! door's own event opening it with the camera on its box
//! ([`event_claims`]); then door-entity order between, before and after
//! those proven doors (and, with none, over the zone or its one run of
//! consecutive door entities, re735's rule), only where the counts are
//! equal. Doors with no such join are logged and left out.
//!
//! re744 adds two joins for what is left: same-name door groups against
//! clusters of door objects ([`Evidence::Group`], Port Windurst), and lever
//! groups ([`Evidence::Lever`]): the lever entities that follow a door
//! entity, against the lever-sized objects nearest one door object. A
//! lever is a field door entry whose `opens` lists the doors it opens.
//!
//! re747 adds the zones' closed floor slabs ([`FloorBox`]): in the client
//! every `_` region box is a solid in the collision grid while its door is
//! closed (private SPEC-field-doors §3), so a closed trapdoor (Castle
//! Oztroja's `_47a`, 4 x 0.25 x 4 m) is the floor over its hole. No server
//! status ever opens a box the bake did not join, so the engine keeps each
//! flat one ([`is_floor_box`]) as floor for good. Standing unjoined boxes
//! (doorways, barriers) stay out: nothing in the engine could open them,
//! and closing them would seal the rooms and routes behind.
//!
//! The file (v4) holds an `event_doors::DoorCache` (the bound doors' and
//! levers' parts, programs and sound PCM, its actors their entities)
//! followed by the field table: per zone its owned locked message and, per
//! door, the entity id, owned name, tag, box, evidence, lock flag and the
//! doors it opens (levers only); then (re747) per zone its floor slabs
//! (tag and box). Where a zone's gates have lines of their own
//! (`world_core::dungeon_gates`), a last table holds them: per zone, each
//! line's number and the install's words, a key item's name filled in. A
//! file without that table has no such lines.
use crate::event_doors::{bake_waves, bake_zone_with, DoorCache, ZoneDoors};
use std::path::Path;

const MAGIC: &[u8; 8] = b"FFXIFDRS";
const VERSION: u32 = 4;
const MAX_ZONES: usize = 300;
const MAX_DOORS: usize = 128;
const MAX_TEXT: usize = 256;
/// Doors one lever opens (re744; the owned lever groups open one, a switch
/// plate of the Eldieme Necropolis moves twenty gates).
pub const MAX_OPENS: usize = 32;

/// One field door: an owned door entity joined to its door object and box.
#[derive(Debug, Clone, PartialEq)]
pub struct FieldDoor {
    pub id: u32,
    pub name: String,
    pub tag: [u8; 4],
    /// Engine-frame (Y up) box centre.
    pub centre: [f32; 3],
    /// Full box extents.
    pub extent: [f32; 3],
    pub yaw: f32,
    /// How the entity was joined to its tag (re737).
    pub evidence: Evidence,
    /// Locked by engine policy from owned data (re737): a field door with
    /// its own event, or in a zone with a lever, unless LandSandBoat keeps
    /// nobody out of it (`world_core::door_tags::open_to_all`).
    pub locked: bool,
    /// The door entities this entry opens when used (re744): set only for a
    /// lever; a door opens itself.
    pub opens: Vec<u32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FieldZone {
    pub zone: u16,
    /// The zone's owned locked message (control codes stripped).
    pub locked: Option<String>,
    pub doors: Vec<FieldDoor>,
    /// The owned lines its gates say, by their number
    /// (`world_core::dungeon_gates::Line`), a key item's name filled in.
    pub lines: Vec<(u8, String)>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct FieldDoors {
    /// The bound doors' parts, programs and waves (actors: entity ids).
    pub cache: DoorCache,
    pub zones: Vec<FieldZone>,
    /// re747: per zone, the flat `_` boxes no door entity joined, solid
    /// floor for good (zones in bake order; a zone with none is absent).
    pub floors: Vec<ZoneFloors>,
}

/// One closed floor slab (re747): a flat `_` region box no entity joined.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FloorBox {
    pub tag: [u8; 4],
    /// Engine-frame (Y up) box centre.
    pub centre: [f32; 3],
    /// Full box extents.
    pub extent: [f32; 3],
    pub yaw: f32,
}

/// A zone's closed floor slabs (re747).
#[derive(Debug, Clone, PartialEq)]
pub struct ZoneFloors {
    pub zone: u16,
    pub boxes: Vec<FloorBox>,
}

/// The thickest box that is a floor slab (re747; owned trapdoors and floor
/// plates are 0.10-0.41 m thick, doorways and handles stand 0.33 m or more
/// tall but under 1 m wide or deep).
pub const FLOOR_THICKNESS: f32 = 0.5;
/// The narrowest side of a floor slab (re747; owned slabs are 1.04 m or
/// more; a handle box is 0.32 m).
pub const FLOOR_SIDE: f32 = 1.;
/// Floor slabs kept per zone (the owned census peak is 26, Bostaunieux
/// Oubliette's trapdoors).
pub const MAX_FLOORS: usize = 64;

/// Whether a `_` box is a floor slab (re747): thicker than nothing (a
/// zero-height record is a marker plane, not a solid), no thicker than
/// [`FLOOR_THICKNESS`], both horizontal sides at least [`FLOOR_SIDE`].
pub fn is_floor_box(b: &formats::sub_area::DoorBox) -> bool {
    b.scale[1] > 0. && b.scale[1] <= FLOOR_THICKNESS && b.scale[0].min(b.scale[2]) >= FLOOR_SIDE
}

/// The zone's floor slabs (re747): its flat `_` boxes whose tag no field
/// door entry of `joined` carries, in tag order.
pub fn floor_boxes(boxes: &[formats::sub_area::DoorBox], joined: &[[u8; 4]]) -> Vec<FloorBox> {
    let mut out: Vec<FloorBox> = boxes
        .iter()
        .filter(|b| is_floor_box(b) && !joined.contains(&b.tag))
        .map(|b| FloorBox {
            tag: b.tag,
            centre: b.centre_engine(),
            extent: b.scale,
            yaw: b.yaw,
        })
        .collect();
    out.sort_by_key(|f| f.tag);
    out.dedup_by_key(|f| f.tag);
    out.truncate(MAX_FLOORS);
    out
}

/// Whether an owned entity name names a door actor (`Door`, `Door:…`).
pub fn is_door_name(name: &[u8]) -> bool {
    name.len() >= 4 && name[..4].eq_ignore_ascii_case(b"door")
}

/// Whether an owned entity name names a door-like actor of any kind (re737):
/// a `Door…` name, a `Gate:` name, a tag-carrying `L_door_…` name, or a
/// name whose last word is a door word ("Heavy Stone Door", "Iron Gate",
/// "Gilded Doors", "Portcullis", "Pot Hatch"). The zone's internal helper
/// entities (`DOOR_MASTER`, `TEST_DOOR`, `dummy_door`) are not doors.
pub fn is_door_actor_name(name: &[u8]) -> bool {
    let text = String::from_utf8_lossy(name).to_ascii_lowercase();
    if ["master", "test", "dummy"].iter().any(|w| text.contains(w)) {
        return false;
    }
    if is_door_name(name) || text.starts_with("gate:") || text.starts_with("l_door_") {
        return true;
    }
    text.split(|c: char| !c.is_ascii_alphanumeric())
        .rfind(|w| !w.is_empty())
        .is_some_and(|w| {
            matches!(
                w,
                "door" | "doors" | "gate" | "gates" | "gateway" | "portcullis" | "hatch"
            )
        })
}

/// Whether entity name `n` of `zone` is a door's: by its words, or by a row
/// of `world_core::door_tags` (a passage named for where it leads, such as
/// Zeruhn Mines' "Korroloka Tunnel").
fn names_door(zone: u16, n: &str) -> bool {
    is_door_actor_name(n.as_bytes()) || world_core::door_tags::names(zone, n)
}

/// The tag suffix an owned entity name carries (re737): `Door_1g3`,
/// `door_09p`, `L_door_i9t` and `Door_5` name their own region tag's last
/// one to three characters (`_1g3`, `_09p`, `_i9t`, `_6n5` in a zone whose
/// tags run `_6n…`).
pub fn tag_suffix(name: &str) -> Option<&str> {
    let lower = name.to_ascii_lowercase();
    let at = if lower.starts_with("l_door_") {
        7
    } else if lower.starts_with("door_") {
        5
    } else {
        return None;
    };
    let s = &name[at..];
    (1..=3)
        .contains(&s.len())
        .then_some(s)
        .filter(|s| s.bytes().all(|b| b.is_ascii_alphanumeric()))
}

/// The printable text of an owned message up to its first control code.
fn plain(raw: &[u8]) -> String {
    let end = raw
        .iter()
        .position(|b| *b < 0x20 || *b >= 0x7f)
        .unwrap_or(raw.len());
    String::from_utf8_lossy(&raw[..end]).trim().to_string()
}

/// The zone's owned locked-door message (re737 order): a short "The door is
/// locked…" line, else any "The door is locked…" line, else "The door is
/// firmly shut." / "The door is shut tight(ly)." , else "It is locked.",
/// else "It is a solid stone door." / "This door is made of solid stone.".
pub fn locked_message(messages: &formats::event::text::MessageFile) -> Option<String> {
    let all: Vec<String> = (0..messages.len())
        .filter_map(|n| messages.get(n).map(plain))
        .collect();
    let first = |f: &dyn Fn(&str) -> bool| all.iter().find(|m| f(m)).cloned();
    first(&|m| m.starts_with("The door is locked") && m.len() <= 32)
        .or_else(|| first(&|m| m.starts_with("The door is locked")))
        .or_else(|| {
            first(&|m| {
                matches!(
                    m,
                    "The door is firmly shut."
                        | "The door is shut tight."
                        | "The door is shut tightly."
                )
            })
        })
        .or_else(|| first(&|m| m == "It is locked."))
        .or_else(|| {
            first(&|m| {
                matches!(
                    m,
                    "It is a solid stone door." | "This door is made of solid stone."
                )
            })
        })
}

/// The lines the gates of `zone` say (`world_core::dungeon_gates`), from the
/// zone's message file; `names`: the install's key item names as the text
/// formatter reads them.
pub fn gate_lines(
    zone: u16,
    messages: &formats::event::text::MessageFile,
    names: &std::collections::BTreeMap<i32, (String, bool)>,
) -> Vec<(u8, String)> {
    use formats::event::text;
    use world_core::dungeon_gates::{Line, POUCH};
    let wanted = Line::of(zone);
    if wanted.is_empty() {
        return Vec::new();
    }
    let ctx = text::Context {
        // Every line that names a key item names the pouch.
        numbers: [i32::from(POUCH); 8],
        items: names.clone(),
        ..Default::default()
    };
    let shown: Vec<String> = (0..messages.len())
        .filter_map(|n| text::tokens(messages.get(n)?).ok())
        .map(|t| {
            let f = text::format(&t, &ctx);
            let pages: Vec<&str> = f.pages.iter().map(|(p, _)| p.trim()).collect();
            pages.join(" ").replace('\n', " ")
        })
        .collect();
    wanted
        .iter()
        .filter_map(|line| {
            let text = shown.iter().find(|s| line.is(s))?;
            Some((line.code(), text.trim().to_string()))
        })
        .collect()
}

/// The install's names of the key items the gates' lines name, under the
/// formatter's numbers.
fn key_item_names(table: &[u8]) -> std::collections::BTreeMap<i32, (String, bool)> {
    use formats::event::text::{KEY_ITEM, KEY_ITEM_WITH_ARTICLE};
    let mut out = std::collections::BTreeMap::new();
    for row in formats::key_item::decode(table).unwrap_or_default() {
        if row.id != u32::from(world_core::dungeon_gates::POUCH) || row.name.is_empty() {
            continue;
        }
        let name = String::from_utf8_lossy(&row.name).into_owned();
        let with = match row.article_word() {
            Some(article) => format!("{article} {name}"),
            None => name.clone(),
        };
        out.insert(KEY_ITEM_WITH_ARTICLE + row.id as i32, (with, false));
        out.insert(KEY_ITEM + row.id as i32, (name, false));
    }
    out
}

/// How a door entity was joined to its tag (re737; SPEC-field-doors §7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Evidence {
    /// The owned name carries the tag (`Door_1g3` → `_1g3`, `Door_5` → the
    /// zone's one tag ending `5`).
    Name = 1,
    /// The door's own event opens it (op 0x4C/0x8E on the door) with the
    /// event camera looking at that door's box.
    Event = 2,
    /// Door-entity order between two proven doors (or beside one): the
    /// entities between them take the free tags between theirs, in order,
    /// when the counts are equal.
    Between = 3,
    /// Door-entity order over the zone (re735's rule) or over its one run
    /// of consecutive door entities, when the counts are equal and no
    /// proven door says otherwise.
    Order = 4,
    /// A group of same-name door entities against the one cluster of door
    /// objects of that size (re744), entities in order, tags in order.
    Group = 5,
    /// A lever group (re744): a door entity and the lever entities that
    /// follow it, against a door object and the lever objects nearest it.
    Lever = 6,
    /// LandSandBoat's own binding of the entity to its door model
    /// (`world_core::door_tags`: the zones the owned files do not settle),
    /// by the entity's name and its ordinal among entities of that name.
    Reference = 7,
}

impl Evidence {
    fn from_u8(v: u8) -> Option<Self> {
        Some(match v {
            1 => Self::Name,
            2 => Self::Event,
            3 => Self::Between,
            4 => Self::Order,
            5 => Self::Group,
            6 => Self::Lever,
            7 => Self::Reference,
            _ => return None,
        })
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Name => "name",
            Self::Event => "event",
            Self::Between => "between",
            Self::Order => "order",
            Self::Group => "group",
            Self::Lever => "lever",
            Self::Reference => "reference",
        }
    }
}

/// Event evidence thresholds: the camera target lies within
/// [`LOOK_NEAR`] of one door box and every other box is at least
/// [`LOOK_FAR`] away, or the other boxes are at least four times as far and
/// [`LOOK_ALONE`] farther (a door with no neighbour).
const LOOK_NEAR: f32 = 1.0;
const LOOK_FAR: f32 = 5.0;
const LOOK_ALONE: f32 = 30.0;
/// Event frames run per door event (40 s at 60 per second).
const EVENT_FRAMES: u32 = 40 * 60;

/// Distance from `p` (engine frame) to a door box: its footprint and its
/// height band (0.5 m of slack above and below).
pub fn box_distance(b: &formats::sub_area::DoorBox, p: [f32; 3]) -> f32 {
    let c = b.centre_engine();
    let (dx, dz) = (p[0] - c[0], p[2] - c[2]);
    let (s, co) = b.yaw.sin_cos();
    let (lx, lz) = (dx * co - dz * s, dx * s + dz * co);
    let fx = (lx.abs() - b.scale[0] * 0.5).max(0.);
    let fz = (lz.abs() - b.scale[2] * 0.5).max(0.);
    let (bottom, top) = (c[1] - b.scale[1] * 0.5, c[1] + b.scale[1] * 0.5);
    let fy = (bottom - 0.5 - p[1]).max(p[1] - top - 0.5).max(0.);
    (fx * fx + fy * fy + fz * fz).sqrt()
}

/// The tag a camera target looks at, by the thresholds above: `Some(Some)`
/// decisive, `Some(None)` near a box but not decisive, `None` nowhere near.
fn looked_at(boxes: &[formats::sub_area::DoorBox], target: [f32; 3]) -> Option<Option<[u8; 4]>> {
    let mut d: Vec<(f32, [u8; 4])> = boxes
        .iter()
        .map(|b| (box_distance(b, target), b.tag))
        .collect();
    d.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    let (d1, t1) = *d.first()?;
    let d2 = d.get(1).map_or(f32::INFINITY, |x| x.0);
    if (d1 <= LOOK_NEAR && d2 >= LOOK_FAR) || (d2 >= 4. * d1 && d2 - d1 >= LOOK_ALONE) {
        Some(Some(t1))
    } else if d1 <= LOOK_NEAR {
        Some(None)
    } else {
        None
    }
}

/// Event evidence (re737): every event of each door entity's own block
/// runs headlessly (pages confirmed, default choices, at most 40 s); at
/// each frame the script opens that door (status 8 or 0x2D on the door
/// itself) the event camera's target is measured against the zone's door
/// boxes. An entity is claimed by a tag when every measured open looks
/// decisively at that one box. Entities whose claims disagree, and tags two
/// entities claim, are dropped. Returns (entity, tag) in entity order.
pub fn event_claims(
    events: &crate::events::Zone,
    boxes: &[formats::sub_area::DoorBox],
    doors: &[(u32, String)],
) -> Vec<(u32, [u8; 4])> {
    door_event_runs(events, boxes, doors).0
}

/// The first place each door entity's own events put the player (re744),
/// one per event that places the player at all.
pub type Placements = Vec<(u32, Vec<[f32; 3]>)>;

/// [`event_claims`] and, from the same runs, [`Placements`].
fn door_event_runs(
    events: &crate::events::Zone,
    boxes: &[formats::sub_area::DoorBox],
    doors: &[(u32, String)],
) -> (Vec<(u32, [u8; 4])>, Placements) {
    use engine::event::{Actor, CameraView, Player, Setup};
    use formats::event::script::{ANY_EVENT, LABEL_ENTRY};
    use formats::event::PLAYER_ACTOR;
    let home = glam::Vec3::from_array(world_core::campaign::INITIAL_HOME);
    let mut claims: Vec<(u32, [u8; 4])> = Vec::new();
    let mut placements: Placements = Vec::new();
    for (id, _) in doors {
        let mut tags: Vec<Option<[u8; 4]>> = Vec::new();
        let mut placed: Vec<[f32; 3]> = Vec::new();
        for block in events.data.script.blocks.iter().filter(|b| b.actor == *id) {
            for entry in &block.entries {
                if entry.id == LABEL_ENTRY || entry.id == ANY_EVENT {
                    continue;
                }
                let actors = events
                    .data
                    .participants(entry.id)
                    .into_iter()
                    .filter(|a| *a != PLAYER_ACTOR)
                    .map(|a| Actor {
                        id: a,
                        spawned: false,
                        name: events.names.get(&a).cloned().unwrap_or_default(),
                        position: home,
                        heading: 0.,
                    })
                    .collect();
                let setup = Setup {
                    player: Actor {
                        id: PLAYER_ACTOR,
                        name: "Traveler".into(),
                        position: home,
                        heading: 0.,
                        spawned: false,
                    },
                    female: false,
                    actors,
                    camera: CameraView {
                        eye: home + glam::Vec3::new(0., 2., -6.),
                        target: home,
                        fov: 0.9,
                        roll: 0.,
                    },
                    params: [0; 8],
                };
                let Ok(mut player) = Player::start(events.data.clone(), entry.id, setup) else {
                    continue;
                };
                let (mut frames, mut seen) = (0u32, 0usize);
                let mut first: Option<[f32; 3]> = None;
                while !player.finished() && frames < EVENT_FRAMES {
                    player.step(1. / 60., &|_| None);
                    frames += 1;
                    if first.is_none() {
                        first = player
                            .actors()
                            .find(|a| a.id == PLAYER_ACTOR && a.position.distance(home) >= 0.01)
                            .map(|a| a.position.to_array());
                    }
                    let statuses = player.door_statuses();
                    let fresh = &statuses[seen.min(statuses.len())..];
                    if fresh.iter().any(|s| s.actor == *id && s.opens()) {
                        if let Some(c) = player.camera() {
                            if let Some(t) = looked_at(boxes, c.target.to_array()) {
                                tags.push(t);
                            }
                        }
                    }
                    seen = statuses.len();
                    if player.dialogue().is_some() {
                        player.confirm();
                    }
                    if player.choice().is_some() {
                        player.choose(true);
                    }
                }
                placed.extend(first);
            }
        }
        if !placed.is_empty() {
            placements.push((*id, placed));
        }
        if let Some(Some(tag)) = tags.first() {
            if tags.iter().all(|t| *t == Some(*tag)) {
                claims.push((*id, *tag));
            }
        }
    }
    let shared: Vec<[u8; 4]> = claims
        .iter()
        .filter(|(_, t)| claims.iter().filter(|(_, u)| u == t).count() > 1)
        .map(|(_, t)| *t)
        .collect();
    claims.retain(|(_, t)| !shared.contains(t));
    (claims, placements)
}

/// Every longest chain of `anchors` (entity index, tag position; sorted by
/// entity) whose tag positions rise with entity order (at most 64; none
/// beyond 24 anchors).
fn spines(anchors: &[(usize, usize)]) -> Vec<Vec<(usize, usize)>> {
    fn grow(
        anchors: &[(usize, usize)],
        from: usize,
        chain: &mut Vec<(usize, usize)>,
        best: &mut Vec<Vec<(usize, usize)>>,
    ) {
        let mut extended = false;
        for i in from..anchors.len() {
            if chain.last().is_none_or(|c| c.1 < anchors[i].1) {
                extended = true;
                chain.push(anchors[i]);
                grow(anchors, i + 1, chain, best);
                chain.pop();
            }
        }
        if !extended {
            let len = best.first().map_or(0, Vec::len);
            if chain.len() > len {
                best.clear();
            }
            if chain.len() >= len && best.len() < 64 && !best.contains(chain) {
                best.push(chain.clone());
            }
        }
    }
    let mut best = Vec::new();
    if anchors.len() <= 24 {
        grow(anchors, 0, &mut Vec::new(), &mut best);
    }
    best
}

/// Assign the zone's door entities (`ids`, entity order) to its door
/// objects (`objects`, tag order), given the proven pairs (`proven`: entity
/// index, object index, name or event evidence). The proven doors whose
/// tags rise with entity order form the spine (the longest such chain;
/// with several, the one that joins the most doors, and none when two join
/// as many differently); the other entities fill the free tags before,
/// between and after them in order (see [`Evidence`]).
fn assign(
    ids: &[u32],
    objects: usize,
    proven: &[(usize, usize, Evidence)],
) -> Vec<(usize, usize, Evidence)> {
    let mut sorted: Vec<(usize, usize)> = proven.iter().map(|p| (p.0, p.1)).collect();
    sorted.sort();
    let mut results: Vec<Vec<(usize, usize, Evidence)>> = spines(&sorted)
        .iter()
        .map(|chain| fill(ids, objects, proven, chain))
        .collect();
    results.sort_by_key(|r| std::cmp::Reverse(r.len()));
    let mut out = match &results[..] {
        [] => proven.to_vec(),
        [one] => one.clone(),
        [a, b, ..] if a.len() > b.len() || a == b => a.clone(),
        _ => proven.to_vec(),
    };
    out.sort();
    out
}

/// [`assign`] along one spine.
fn fill(
    ids: &[u32],
    objects: usize,
    proven: &[(usize, usize, Evidence)],
    chain: &[(usize, usize)],
) -> Vec<(usize, usize, Evidence)> {
    let mut out: Vec<(usize, usize, Evidence)> = proven.to_vec();
    let taken_entity = |e: usize| proven.iter().any(|p| p.0 == e);
    let taken_tag = |t: usize| proven.iter().any(|p| p.1 == t);
    let index = |e: usize| (ids[e] & 0xfff) as usize;
    // Segments: before the first spine anchor, between neighbours, after
    // the last; with no anchor, one segment over everything.
    type Anchor = Option<(usize, usize)>;
    let mut bounds: Vec<(Anchor, Anchor)> = Vec::new();
    if chain.is_empty() {
        bounds.push((None, None));
    } else {
        bounds.push((None, Some(chain[0])));
        for w in chain.windows(2) {
            bounds.push((Some(w[0]), Some(w[1])));
        }
        bounds.push((chain.last().copied(), None));
    }
    for (lo, hi) in bounds {
        let ents: Vec<usize> = (lo.map_or(0, |a| a.0 + 1)..hi.map_or(ids.len(), |a| a.0))
            .filter(|e| !taken_entity(*e))
            .collect();
        let tags: Vec<usize> = (lo.map_or(0, |a| a.1 + 1)..hi.map_or(objects, |a| a.1))
            .filter(|t| !taken_tag(*t))
            .collect();
        if ents.is_empty() || tags.is_empty() {
            continue;
        }
        let kind = if lo.is_some() || hi.is_some() {
            Evidence::Between
        } else {
            Evidence::Order
        };
        let chosen: Option<Vec<usize>> = if ents.len() == tags.len() {
            Some(ents.clone())
        } else {
            // A run of consecutive entity indices continuing a bounding
            // anchor (or, with none, the zone's one run of that length).
            let run_from = |start: usize, step_up: bool| -> Vec<usize> {
                let mut run = Vec::new();
                let mut want = start;
                let order: Vec<usize> = if step_up {
                    ents.clone()
                } else {
                    ents.iter().rev().copied().collect()
                };
                for e in order {
                    if index(e) != want {
                        break;
                    }
                    run.push(e);
                    want = if step_up {
                        want + 1
                    } else {
                        want.wrapping_sub(1)
                    };
                }
                if !step_up {
                    run.reverse();
                }
                run
            };
            let mut pick = None;
            if let Some(a) = lo {
                let run = run_from(index(a.0) + 1, true);
                if run.len() == tags.len() {
                    pick = Some(run);
                }
            }
            if pick.is_none() {
                if let Some(a) = hi {
                    let run = run_from(index(a.0).wrapping_sub(1), false);
                    if run.len() == tags.len() {
                        pick = Some(run);
                    }
                }
            }
            if pick.is_none() && lo.is_none() && hi.is_none() {
                let mut runs: Vec<Vec<usize>> = Vec::new();
                for &e in &ents {
                    match runs.last_mut() {
                        Some(r) if index(*r.last().unwrap()) + 1 == index(e) => r.push(e),
                        _ => runs.push(vec![e]),
                    }
                }
                let fits: Vec<&Vec<usize>> =
                    runs.iter().filter(|r| r.len() == tags.len()).collect();
                if fits.len() == 1 {
                    pick = Some(fits[0].clone());
                }
            }
            pick
        };
        if let Some(ents) = chosen {
            out.extend(ents.into_iter().zip(tags).map(|(e, t)| (e, t, kind)));
        }
    }
    out.sort();
    out
}

/// Whether an owned entity name names a lever (re744): a word `lever`,
/// `switch` or `handle` ("Lever", "Rusty Lever", "Switch#2", "Handle"),
/// not the zones' internal helpers (`DEBUG_SWITCH`).
pub fn is_lever_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    if ["debug", "test", "dummy", "master"]
        .iter()
        .any(|w| lower.contains(w))
    {
        return false;
    }
    lower
        .split(|c: char| !c.is_ascii_alphanumeric())
        .any(|w| matches!(w, "lever" | "switch" | "handle"))
}

/// A lever object (re744): a door object whose box is no larger than a
/// handle ([`LEVER_SIZE`] on its longest side). Doorways are 2 m or more.
pub fn is_lever_box(b: &formats::sub_area::DoorBox) -> bool {
    b.scale.iter().all(|v| *v <= LEVER_SIZE)
}

/// The longest side of a lever object's box (re744; owned handles and
/// levers measure 0.2–1.2 m, doorways 2 m or more).
pub const LEVER_SIZE: f32 = 1.2;
/// A lever object belongs to the nearest door object within this distance
/// of its box centre (re744; Castle Oztroja's handles stand 3–26 m from
/// their doors).
pub const LEVER_REACH: f32 = 30.;
/// Door objects of one size (every extent within [`CLUSTER_SIZE`]) within
/// this horizontal distance (and [`CLUSTER_RISE`] height) of each other,
/// chained, are one building's doors (re744).
pub const CLUSTER_REACH: f32 = 40.;
pub const CLUSTER_RISE: f32 = 10.;
pub const CLUSTER_SIZE: f32 = 0.15;
/// A lever's door is a doorway at least this tall (re744): trapdoors and
/// floor plates are not.
pub const DOORWAY_HEIGHT: f32 = 2.;

/// Whether a door object is a standing doorway a lever can open (re744).
pub fn is_doorway_box(b: &formats::sub_area::DoorBox) -> bool {
    !is_lever_box(b) && b.scale[1] >= DOORWAY_HEIGHT
}
/// A door entity whose own events put the player at least this far from
/// every door box of its zone is not one of them (re744).
pub const PLACEMENT_FAR: f32 = 40.;

/// Clusters of `members` (indices into `boxes`), chained by
/// [`CLUSTER_REACH`] / [`CLUSTER_RISE`], each in index order.
fn clusters(boxes: &[formats::sub_area::DoorBox], members: &[usize]) -> Vec<Vec<usize>> {
    let near = |a: usize, b: usize| {
        let (p, q) = (boxes[a].centre_engine(), boxes[b].centre_engine());
        let flat = ((p[0] - q[0]).powi(2) + (p[2] - q[2]).powi(2)).sqrt();
        flat <= CLUSTER_REACH
            && (p[1] - q[1]).abs() <= CLUSTER_RISE
            && (0..3).all(|i| (boxes[a].scale[i] - boxes[b].scale[i]).abs() <= CLUSTER_SIZE)
    };
    let mut out: Vec<Vec<usize>> = Vec::new();
    let mut left: Vec<usize> = members.to_vec();
    while let Some(first) = left.first().copied() {
        let mut group = vec![first];
        left.remove(0);
        let mut i = 0;
        while i < group.len() {
            let g = group[i];
            let (take, keep): (Vec<usize>, Vec<usize>) = left.iter().partition(|o| near(g, **o));
            group.extend(take);
            left = keep;
            i += 1;
        }
        group.sort();
        out.push(group);
    }
    out
}

/// re744 same-name groups. Of the door entities and door-sized objects the
/// other rules left (an entity whose own events put the player
/// [`PLACEMENT_FAR`] from every door box is not a door of these objects),
/// each name shared by several entities joins the one object cluster of
/// that size when no other name and no other cluster has that size; then,
/// when one cluster is left and as many entities, they join. Entities in
/// order, tags in order ([`Evidence::Group`]).
fn group_pairs(
    doors: &[(u32, String)],
    objects: &[formats::sub_area::DoorBox],
    taken: &[(usize, usize, Evidence)],
    placements: &Placements,
    boxes: &[formats::sub_area::DoorBox],
    mut log: impl FnMut(String),
) -> Vec<(usize, usize, Evidence)> {
    let far = |id: u32| {
        placements
            .iter()
            .find(|p| p.0 == id)
            .is_some_and(|(_, ps)| {
                ps.iter()
                    .all(|p| boxes.iter().all(|b| box_distance(b, *p) >= PLACEMENT_FAR))
            })
    };
    let mut ents: Vec<usize> = Vec::new();
    for (e, (id, name)) in doors.iter().enumerate() {
        if taken.iter().any(|p| p.0 == e) {
            continue;
        }
        if far(*id) {
            log(format!(
                "{id:#010x} {name}: its events stand the player {PLACEMENT_FAR} m or more from every door box; not a door here"
            ));
            continue;
        }
        ents.push(e);
    }
    let objs: Vec<usize> = (0..objects.len())
        .filter(|t| !taken.iter().any(|p| p.1 == *t) && !is_lever_box(&objects[*t]))
        .collect();
    if ents.is_empty() || objs.is_empty() {
        return Vec::new();
    }
    let mut groups: Vec<Vec<usize>> = Vec::new();
    for &e in &ents {
        match groups.iter_mut().find(|g| doors[g[0]].1 == doors[e].1) {
            Some(g) => g.push(e),
            None => groups.push(vec![e]),
        }
    }
    let mut cl = clusters(objects, &objs);
    let mut out = Vec::new();
    let joined = |out: &mut Vec<(usize, usize, Evidence)>, g: &[usize], c: &[usize]| {
        out.extend(g.iter().zip(c).map(|(e, t)| (*e, *t, Evidence::Group)));
    };
    let mut used: Vec<usize> = Vec::new();
    for (gi, g) in groups.iter().enumerate() {
        if g.len() < 2 {
            continue;
        }
        let same_groups = groups.iter().filter(|o| o.len() == g.len()).count();
        let fits: Vec<usize> = (0..cl.len()).filter(|c| cl[*c].len() == g.len()).collect();
        if same_groups == 1 && fits.len() == 1 {
            joined(&mut out, g, &cl[fits[0]]);
            used.push(gi);
            cl.remove(fits[0]);
        }
    }
    let rest: Vec<usize> = groups
        .iter()
        .enumerate()
        .filter(|(i, _)| !used.contains(i))
        .flat_map(|(_, g)| g.iter().copied())
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect();
    if !out.is_empty() && cl.len() == 1 && cl[0].len() == rest.len() {
        joined(&mut out, &rest, &cl[0]);
    }
    out.sort();
    out
}

/// One lever group (re744): its door entity (index into the door
/// entities), the door's (entity, object) pair when the group binds the
/// door itself, and its levers (entity id, object index).
struct LeverGroup {
    door_entity: usize,
    door: Option<(usize, usize)>,
    levers: Vec<(u32, usize)>,
}

/// re744 lever groups. In entity order, the lever entities
/// ([`is_lever_name`]) that follow a door entity, before the next door
/// entity, are its group. Each lever object ([`is_lever_box`], not a joined
/// door) belongs to the nearest doorway ([`is_doorway_box`]) within [`LEVER_REACH`].
/// A group of n levers joins the one door object with n lever objects when
/// no other group has n: the door entity takes that door object (unless
/// another rule joined either elsewhere), the levers take its lever
/// objects in tag order.
fn lever_pairs(
    names: &[(u32, String)],
    doors: &[(u32, String)],
    objects: &[formats::sub_area::DoorBox],
    taken: &[(usize, usize, Evidence)],
    mut log: impl FnMut(String),
) -> Vec<LeverGroup> {
    let mut entity_groups: Vec<(usize, Vec<u32>)> = Vec::new();
    let mut current: Option<usize> = None;
    for (id, n) in names.iter().filter(|(id, _)| *id != 0) {
        if let Some(e) = doors.iter().position(|d| d.0 == *id) {
            current = Some(e);
            entity_groups.push((e, Vec::new()));
        } else if is_door_actor_name(n.as_bytes()) {
            current = None;
        } else if is_lever_name(n) {
            if let (Some(_), Some(g)) = (current, entity_groups.last_mut()) {
                g.1.push(*id);
            }
        }
    }
    entity_groups.retain(|g| !g.1.is_empty());
    let mut object_groups: Vec<(usize, Vec<usize>)> = Vec::new();
    for t in 0..objects.len() {
        if !is_lever_box(&objects[t]) || taken.iter().any(|p| p.1 == t) {
            continue;
        }
        let c = objects[t].centre_engine();
        let nearest = (0..objects.len())
            .filter(|d| is_doorway_box(&objects[*d]))
            .map(|d| (box_distance(&objects[d], c), d))
            .filter(|(dist, _)| *dist <= LEVER_REACH)
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, d)) = nearest {
            match object_groups.iter_mut().find(|g| g.0 == d) {
                Some(g) => g.1.push(t),
                None => object_groups.push((d, vec![t])),
            }
        }
    }
    let mut out = Vec::new();
    for (e, levers) in &entity_groups {
        let n = levers.len();
        let same = entity_groups.iter().filter(|g| g.1.len() == n).count();
        let fits: Vec<&(usize, Vec<usize>)> =
            object_groups.iter().filter(|g| g.1.len() == n).collect();
        if same != 1 || fits.len() != 1 {
            log(format!(
                "{:#010x} {}: {n} levers; {same} such groups and {} door objects with {n} lever objects, not joined",
                doors[*e].0,
                doors[*e].1,
                fits.len()
            ));
            continue;
        }
        let (d, objs) = fits[0];
        let door_taken = taken.iter().find(|p| p.0 == *e);
        let tag_taken = taken.iter().find(|p| p.1 == *d);
        let door = match (door_taken, tag_taken) {
            (None, None) => Some((*e, *d)),
            (Some(a), Some(b)) if a == b => None,
            _ => {
                log(format!(
                    "{:#010x} {}: its lever group's door is joined elsewhere, not joined",
                    doors[*e].0, doors[*e].1
                ));
                continue;
            }
        };
        out.push(LeverGroup {
            door_entity: *e,
            door,
            levers: levers.iter().copied().zip(objs.iter().copied()).collect(),
        });
    }
    out
}

/// Whether a zone's door is locked by engine policy from owned data
/// (re737): a field (non-`Door:`) door whose entity has its own event (its
/// talk runs a server event: a mission, key or menu) or that stands in a
/// zone with a lever entity (a lever door). Town `Door:` doors keep re735's
/// rule (only gated or authority-served doors are locked).
fn locked_by_policy(name: &str, has_event: bool, lever_zone: bool) -> bool {
    // A passage (`names_door`'s table names) is open to all: LandSandBoat gives
    // it no script, and its server opens such a door to whoever uses it.
    is_door_actor_name(name.as_bytes()) && !name.starts_with("Door:") && (has_event || lever_zone)
}

/// Join one zone. `names` are the zone's entity rows (id, name) in entity
/// order; `events`, the zone's owned event scripts when they load. Returns
/// the bound door data and the field table, or why nothing joins.
pub fn join_zone(
    zone: u16,
    bytes: &[u8],
    tables: (&[u8], &[u8]),
    names: &[(u32, String)],
    events: Option<&crate::events::Zone>,
    locked: Option<String>,
    log: &mut Vec<String>,
) -> Result<(ZoneDoors, FieldZone), String> {
    let unbound = bake_zone_with(zone, bytes, tables, &[], true, log)?;
    let boxes = formats::sub_area::zone_door_boxes(bytes)?;
    let lever_zone = names.iter().any(|(_, n)| {
        n.split(|c: char| !c.is_ascii_alphanumeric())
            .any(|w| w.eq_ignore_ascii_case("lever"))
    });
    // Door objects with programs and a box, in tag order.
    let mut objects: Vec<[u8; 4]> = Vec::new();
    for d in &unbound.doors {
        if boxes.iter().any(|b| b.tag == d.tag) {
            objects.push(d.tag);
        } else {
            log.push(format!(
                "zone {zone} door {}: no collision box, left out",
                String::from_utf8_lossy(&d.tag)
            ));
        }
    }
    objects.sort();
    let mut doors: Vec<(u32, String)> = Vec::new();
    let mut proven_name: Vec<(u32, [u8; 4])> = Vec::new();
    for (id, n) in names
        .iter()
        .filter(|(id, n)| *id != 0 && names_door(zone, n))
    {
        if let Some(s) = tag_suffix(n) {
            let all: Vec<[u8; 4]> = boxes
                .iter()
                .map(|b| b.tag)
                .chain(objects.iter().copied())
                .collect::<std::collections::BTreeSet<_>>()
                .into_iter()
                .filter(|t| t[4 - s.len()..].eq_ignore_ascii_case(s.as_bytes()))
                .collect();
            if let [tag] = all[..] {
                if objects.contains(&tag) {
                    proven_name.push((*id, tag));
                } else {
                    log.push(format!(
                        "zone {zone} {id:#010x} {n}: names {}, which has no door program",
                        String::from_utf8_lossy(&tag)
                    ));
                    continue;
                }
            }
        }
        doors.push((*id, n.clone()));
    }
    if doors.is_empty() || objects.is_empty() {
        return Err(format!(
            "zone {zone}: {} door entities for {} door objects; nothing to join",
            doors.len(),
            objects.len()
        ));
    }
    let (proven_event, placements) =
        events.map_or_else(Default::default, |e| door_event_runs(e, &boxes, &doors));
    // LandSandBoat's binding, in the zones its table covers: the entity's
    // own model, ahead of what the events and the entity order suggest.
    let reference = world_core::door_tags::bind(zone, names);
    let proven_reference: Vec<(u32, [u8; 4])> = reference
        .iter()
        .filter(|(id, row)| !row.is_lever() && doors.iter().any(|d| d.0 == *id))
        .map(|(id, row)| (*id, row.tag))
        .collect();
    let mut proven: Vec<(usize, usize, Evidence)> = Vec::new();
    for (list, kind) in [
        (&proven_name, Evidence::Name),
        (&proven_reference, Evidence::Reference),
        (&proven_event, Evidence::Event),
    ] {
        for (id, tag) in list {
            let e = doors.iter().position(|d| d.0 == *id).unwrap();
            let Some(t) = objects.iter().position(|o| o == tag) else {
                continue;
            };
            if proven.iter().any(|p| p.0 == e || p.1 == t) {
                continue;
            }
            proven.push((e, t, kind));
        }
    }
    let ids: Vec<u32> = doors.iter().map(|d| d.0).collect();
    let mut pairs = assign(&ids, objects.len(), &proven);
    let object_boxes: Vec<formats::sub_area::DoorBox> = objects
        .iter()
        .map(|t| *boxes.iter().find(|b| b.tag == *t).unwrap())
        .collect();
    // re744: what is left joins by same-name groups against object
    // clusters, then lever groups add their doors and the levers.
    pairs.extend(group_pairs(
        &doors,
        &object_boxes,
        &pairs,
        &placements,
        &boxes,
        |l| log.push(format!("zone {zone} {l}")),
    ));
    pairs.sort();
    let lever_groups = lever_pairs(names, &doors, &object_boxes, &pairs, |l| {
        log.push(format!("zone {zone} {l}"))
    });
    for g in &lever_groups {
        if let Some((e, t)) = g.door {
            pairs.push((e, t, Evidence::Lever));
        }
    }
    pairs.sort();
    if pairs.is_empty() {
        return Err(format!(
            "zone {zone}: {} door entities for {} door objects; no door proven or in order",
            doors.len(),
            objects.len()
        ));
    }
    // The table's levers: each with its own door (a switch plate: with all
    // its gates), where both joined and no lever group already holds the
    // lever.
    let mut reference_levers: Vec<(u32, usize, Vec<usize>)> = Vec::new();
    for (id, row) in reference.iter().filter(|(_, row)| row.is_lever()) {
        let lever = objects.iter().position(|o| *o == row.tag);
        let moved: Vec<usize> = row
            .opens
            .iter()
            .filter_map(|tag| {
                let t = objects.iter().position(|o| o == tag)?;
                pairs.iter().find(|p| p.1 == t).map(|p| p.0)
            })
            .collect();
        let grouped = lever_groups
            .iter()
            .any(|g| g.levers.iter().any(|l| l.0 == *id));
        match lever {
            _ if grouped => {}
            Some(t) if !moved.is_empty() && moved.len() <= MAX_OPENS => {
                reference_levers.push((*id, t, moved))
            }
            _ => log.push(format!(
                "zone {zone} {id:#010x} {}: its lever or door object did not join",
                row.name
            )),
        }
    }
    if pairs.len()
        + lever_groups.iter().map(|g| g.levers.len()).sum::<usize>()
        + reference_levers.len()
        > MAX_DOORS
    {
        return Err(format!("zone {zone}: door limit exceeded"));
    }
    for (e, (id, n)) in doors.iter().enumerate() {
        if !pairs.iter().any(|p| p.0 == e) {
            log.push(format!("zone {zone} {id:#010x} {n}: not joined"));
        }
    }
    for (t, tag) in objects.iter().enumerate() {
        if !pairs.iter().any(|p| p.1 == t)
            && !lever_groups
                .iter()
                .any(|g| g.levers.iter().any(|l| l.1 == t))
            && !reference_levers.iter().any(|l| l.1 == t)
        {
            log.push(format!(
                "zone {zone} door {}: no entity joined",
                String::from_utf8_lossy(tag)
            ));
        }
    }
    let has_event = |id: u32| {
        events.is_some_and(|z| {
            z.data.script.blocks.iter().any(|b| {
                b.actor == id
                    && b.entries.iter().any(|en| {
                        en.id != formats::event::script::LABEL_ENTRY
                            && en.id != formats::event::script::ANY_EVENT
                    })
            })
        })
    };
    let mut actors = Vec::new();
    let mut field = Vec::new();
    for (e, t, evidence) in pairs {
        let (id, name) = &doors[e];
        let tag = objects[t];
        let b = boxes.iter().find(|b| b.tag == tag).unwrap();
        actors.push((*id, tag));
        field.push(FieldDoor {
            id: *id,
            name: name.clone(),
            tag,
            centre: b.centre_engine(),
            extent: b.scale,
            yaw: b.yaw,
            evidence,
            // A door its lever opens does not open to talk (re744).
            locked: (locked_by_policy(name, has_event(*id), lever_zone)
                && !world_core::door_tags::open_to_all(zone, tag))
                || lever_groups.iter().any(|g| g.door_entity == e)
                || reference_levers.iter().any(|l| l.2.contains(&e)),
            opens: Vec::new(),
        });
    }
    for (id, t, moved) in &reference_levers {
        let (id, tag) = (*id, objects[*t]);
        let b = &object_boxes[*t];
        let name = names
            .iter()
            .find(|(i, _)| *i == id)
            .map_or_else(String::new, |(_, n)| n.clone());
        actors.push((id, tag));
        field.push(FieldDoor {
            id,
            name,
            tag,
            centre: b.centre_engine(),
            extent: b.scale,
            yaw: b.yaw,
            evidence: Evidence::Reference,
            locked: false,
            opens: moved.iter().map(|e| doors[*e].0).collect(),
        });
    }
    // The levers: each opens its group's door; a lever is never locked.
    for g in &lever_groups {
        let door = doors[g.door_entity].0;
        if !field.iter().any(|d| d.id == door) {
            continue;
        }
        for &(id, t) in &g.levers {
            let tag = objects[t];
            let b = &object_boxes[t];
            let name = names
                .iter()
                .find(|(i, _)| *i == id)
                .map_or_else(String::new, |(_, n)| n.clone());
            actors.push((id, tag));
            field.push(FieldDoor {
                id,
                name,
                tag,
                centre: b.centre_engine(),
                extent: b.scale,
                yaw: b.yaw,
                evidence: Evidence::Lever,
                locked: false,
                opens: vec![door],
            });
        }
    }
    field.sort_by_key(|d| d.id);
    actors.sort();
    let mut bound = bake_zone_with(zone, bytes, tables, &actors, true, &mut Vec::new())?;
    // Keep only the bound doors' parts and programs.
    bound
        .doors
        .retain(|d| actors.iter().any(|(_, t)| *t == d.tag));
    Ok((
        bound,
        FieldZone {
            zone,
            locked,
            doors: field,
            lines: Vec::new(),
        },
    ))
}

/// Bake the listed zones from the owned install `root` (canonical). Zones
/// that do not join are logged and left out.
pub fn bake(root: &Path, zones: &[u16], log: &mut Vec<String>) -> Result<FieldDoors, String> {
    let tables = formats::ftable::FileTables::open(root).map_err(|e| e.to_string())?;
    let read = |slot: usize| -> Result<Vec<u8>, String> {
        let r = tables
            .resolve(slot)
            .ok_or(format!("file {slot} not in the tables"))?;
        std::fs::read(formats::ftable::FileTables::path_for(root, &r)).map_err(|e| e.to_string())
    };
    let literal = std::fs::read(root.join("ROM/0/75.DAT")).map_err(|e| e.to_string())?;
    let calibration = std::fs::read(root.join("ROM/0/126.DAT")).map_err(|e| e.to_string())?;
    let key_names = key_item_names(&read(formats::key_item::SLOT).unwrap_or_default());
    let mut out = FieldDoors::default();
    for &zone in zones {
        if out.zones.len() >= MAX_ZONES {
            return Err("field door zone limit exceeded".into());
        }
        let tables = (|| -> Result<_, String> {
            let bytes = read(100 + usize::from(zone))?;
            let name_file = read(6720 + usize::from(zone))?;
            let names = formats::entity_names::EntityNames::decode(&name_file)
                .map_err(|e| e.to_string())?
                .rows()
                .iter()
                .map(|r| (r.id, String::from_utf8_lossy(r.name_bytes).to_string()))
                .collect::<Vec<_>>();
            Ok((bytes, names))
        })();
        let (bytes, names) = match tables {
            Ok(t) => t,
            Err(e) => {
                log.push(format!("zone {zone}: {e}; left out"));
                continue;
            }
        };
        // re747: the zone's flat boxes, kept as floor unless a door joins.
        let flat = formats::sub_area::zone_door_boxes(&bytes)
            .map(|b| floor_boxes(&b, &[]))
            .unwrap_or_default();
        let push_floors = |out: &mut FieldDoors, joined: &[[u8; 4]]| {
            let boxes: Vec<FloorBox> = flat
                .iter()
                .filter(|f| !joined.contains(&f.tag))
                .copied()
                .collect();
            if !boxes.is_empty() {
                out.floors.push(ZoneFloors { zone, boxes });
            }
        };
        // No door actor and no door box: nothing to join (skips the event
        // runs).
        if !names.iter().any(|(id, n)| *id != 0 && names_door(zone, n)) {
            push_floors(&mut out, &[]);
            continue;
        }
        let messages = read(formats::event::message_file_id_english(u32::from(zone)) as usize)
            .ok()
            .and_then(|m| formats::event::text::MessageFile::parse(&m).ok());
        let locked = messages.as_ref().and_then(locked_message);
        let lines = messages
            .as_ref()
            .map_or_else(Vec::new, |m| gate_lines(zone, m, &key_names));
        let events = match crate::events::bake(root, &[u32::from(zone)]).and_then(|c| c.load()) {
            Ok(e) => Some(e),
            Err(e) => {
                log.push(format!("zone {zone}: no event evidence ({e})"));
                None
            }
        };
        let events = events.as_ref().and_then(|e| e.zone(u32::from(zone)));
        match join_zone(
            zone,
            &bytes,
            (&literal, &calibration),
            &names,
            events,
            locked,
            log,
        ) {
            Ok((mut bound, mut field)) => {
                field.lines = lines;
                bake_waves(&mut bound, root, log);
                let joined: Vec<[u8; 4]> = field.doors.iter().map(|d| d.tag).collect();
                push_floors(&mut out, &joined);
                out.cache.zones.push(bound);
                out.zones.push(field);
            }
            Err(e) => {
                log.push(e);
                push_floors(&mut out, &[]);
            }
        }
    }
    Ok(out)
}

fn put_text(out: &mut Vec<u8>, s: &str) {
    let b = &s.as_bytes()[..s.len().min(MAX_TEXT)];
    out.extend((b.len() as u16).to_le_bytes());
    out.extend(b);
}

/// The table of the gates' lines at `at`; returns where it ends.
fn decode_lines(bytes: &[u8], mut at: usize, zones: &mut [FieldZone]) -> Result<usize, String> {
    let mut take = |n: usize| -> Result<&[u8], String> {
        let s = bytes.get(at..at + n).ok_or("field door cache truncated")?;
        at += n;
        Ok(s)
    };
    let count = u32::from_le_bytes(take(4)?.try_into().unwrap()) as usize;
    if count == 0 || count > zones.len() {
        return Err("field door line zone count out of range".into());
    }
    for _ in 0..count {
        let zone = u16::from_le_bytes(take(2)?.try_into().unwrap());
        let lines = take(1)?[0];
        let z = zones
            .iter_mut()
            .find(|z| z.zone == zone && z.lines.is_empty())
            .ok_or("field door lines of a zone without doors")?;
        for _ in 0..lines {
            let code = take(1)?[0];
            let n = u16::from_le_bytes(take(2)?.try_into().unwrap()) as usize;
            let text = String::from_utf8(take(n)?.to_vec()).map_err(|e| e.to_string())?;
            if world_core::dungeon_gates::Line::from_code(code).is_none()
                || text.is_empty()
                || z.lines.iter().any(|(c, _)| *c == code)
            {
                return Err("field door line not understood".into());
            }
            z.lines.push((code, text));
        }
        if z.lines.is_empty() {
            return Err("field door lines of a zone are empty".into());
        }
    }
    Ok(at)
}

impl FieldDoors {
    pub fn encode(&self) -> Vec<u8> {
        let mut out = MAGIC.to_vec();
        out.extend(VERSION.to_le_bytes());
        let cache = self.cache.encode();
        out.extend((cache.len() as u32).to_le_bytes());
        out.extend(cache);
        out.extend((self.zones.len() as u32).to_le_bytes());
        for z in &self.zones {
            out.extend(z.zone.to_le_bytes());
            out.push(u8::from(z.locked.is_some()));
            put_text(&mut out, z.locked.as_deref().unwrap_or(""));
            out.extend((z.doors.len() as u32).to_le_bytes());
            for d in &z.doors {
                out.extend(d.id.to_le_bytes());
                out.extend(d.tag);
                put_text(&mut out, &d.name);
                for v in d.centre.iter().chain(&d.extent).chain([&d.yaw]) {
                    out.extend(v.to_le_bytes());
                }
                out.push(d.evidence as u8);
                out.push(u8::from(d.locked));
                out.push(d.opens.len().min(MAX_OPENS) as u8);
                for id in d.opens.iter().take(MAX_OPENS) {
                    out.extend(id.to_le_bytes());
                }
            }
        }
        out.extend((self.floors.len() as u32).to_le_bytes());
        for z in &self.floors {
            out.extend(z.zone.to_le_bytes());
            let boxes = &z.boxes[..z.boxes.len().min(MAX_FLOORS)];
            out.extend((boxes.len() as u32).to_le_bytes());
            for b in boxes {
                out.extend(b.tag);
                for v in b.centre.iter().chain(&b.extent).chain([&b.yaw]) {
                    out.extend(v.to_le_bytes());
                }
            }
        }
        let said: Vec<&FieldZone> = self.zones.iter().filter(|z| !z.lines.is_empty()).collect();
        if !said.is_empty() {
            out.extend((said.len() as u32).to_le_bytes());
            for z in said {
                out.extend(z.zone.to_le_bytes());
                out.push(z.lines.len() as u8);
                for (code, text) in &z.lines {
                    out.push(*code);
                    put_text(&mut out, text);
                }
            }
        }
        out
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        let mut at = 0usize;
        let mut take = |n: usize| -> Result<&[u8], String> {
            let s = bytes.get(at..at + n).ok_or("field door cache truncated")?;
            at += n;
            Ok(s)
        };
        if take(8)? != MAGIC {
            return Err("not a field door cache".into());
        }
        let u32_ = |b: &[u8]| u32::from_le_bytes(b.try_into().unwrap());
        let version = u32_(take(4)?);
        if version != VERSION {
            return Err(format!("field door cache version {version}; rebake"));
        }
        let len = u32_(take(4)?) as usize;
        let cache = DoorCache::decode(take(len)?)?;
        let zones = u32_(take(4)?) as usize;
        if zones > MAX_ZONES {
            return Err("field door zone count out of range".into());
        }
        let mut out = FieldDoors {
            cache,
            zones: Vec::new(),
            floors: Vec::new(),
        };
        for _ in 0..zones {
            let zone = u16::from_le_bytes(take(2)?.try_into().unwrap());
            let has = take(1)?[0] != 0;
            let n = u16::from_le_bytes(take(2)?.try_into().unwrap()) as usize;
            let text = String::from_utf8(take(n)?.to_vec()).map_err(|e| e.to_string())?;
            let count = u32_(take(4)?) as usize;
            if count > MAX_DOORS {
                return Err("field door count out of range".into());
            }
            let mut doors = Vec::new();
            for _ in 0..count {
                let id = u32_(take(4)?);
                let tag: [u8; 4] = take(4)?.try_into().unwrap();
                let n = u16::from_le_bytes(take(2)?.try_into().unwrap()) as usize;
                let name = String::from_utf8(take(n)?.to_vec()).map_err(|e| e.to_string())?;
                let mut v = [0f32; 7];
                for x in &mut v {
                    *x = f32::from_le_bytes(take(4)?.try_into().unwrap());
                    if !x.is_finite() {
                        return Err("field door box is not finite".into());
                    }
                }
                let evidence =
                    Evidence::from_u8(take(1)?[0]).ok_or("field door evidence out of range")?;
                let locked = match take(1)?[0] {
                    0 => false,
                    1 => true,
                    _ => return Err("field door lock flag out of range".into()),
                };
                let n = take(1)?[0] as usize;
                if n > MAX_OPENS {
                    return Err("field lever opens too many doors".into());
                }
                let mut opens = Vec::with_capacity(n);
                for _ in 0..n {
                    opens.push(u32_(take(4)?));
                }
                doors.push(FieldDoor {
                    id,
                    name,
                    tag,
                    centre: [v[0], v[1], v[2]],
                    extent: [v[3], v[4], v[5]],
                    yaw: v[6],
                    evidence,
                    locked,
                    opens,
                });
            }
            if out.cache.zone(zone).is_none_or(|z| {
                doors
                    .iter()
                    .any(|d| z.door_of(d.id).is_none_or(|door| door.tag != d.tag))
            }) {
                return Err(format!(
                    "field door zone {zone} does not match its door data"
                ));
            }
            out.zones.push(FieldZone {
                zone,
                locked: has.then_some(text),
                doors,
                lines: Vec::new(),
            });
        }
        let zones = u32_(take(4)?) as usize;
        if zones > MAX_ZONES {
            return Err("field floor zone count out of range".into());
        }
        for _ in 0..zones {
            let zone = u16::from_le_bytes(take(2)?.try_into().unwrap());
            let count = u32_(take(4)?) as usize;
            if count == 0 || count > MAX_FLOORS {
                return Err("field floor count out of range".into());
            }
            if out.floors.iter().any(|z| z.zone == zone) {
                return Err(format!("field floor zone {zone} repeated"));
            }
            let mut boxes = Vec::with_capacity(count);
            for _ in 0..count {
                let tag: [u8; 4] = take(4)?.try_into().unwrap();
                let mut v = [0f32; 7];
                for x in &mut v {
                    *x = f32::from_le_bytes(take(4)?.try_into().unwrap());
                    if !x.is_finite() {
                        return Err("field floor box is not finite".into());
                    }
                }
                let b = FloorBox {
                    tag,
                    centre: [v[0], v[1], v[2]],
                    extent: [v[3], v[4], v[5]],
                    yaw: v[6],
                };
                if tag[0] != b'_'
                    || b.extent[1] <= 0.
                    || b.extent[1] > FLOOR_THICKNESS
                    || b.extent[0].min(b.extent[2]) < FLOOR_SIDE
                {
                    return Err(format!("field floor zone {zone}: not a floor slab"));
                }
                // A box a door entity joined opens; it is never kept here.
                if out
                    .zones
                    .iter()
                    .any(|z| z.zone == zone && z.doors.iter().any(|d| d.tag == tag))
                {
                    return Err(format!("field floor zone {zone}: a joined door's box"));
                }
                boxes.push(b);
            }
            out.floors.push(ZoneFloors { zone, boxes });
        }
        if at < bytes.len() {
            at = decode_lines(bytes, at, &mut out.zones)?;
        }
        if at != bytes.len() {
            return Err("field door cache has trailing bytes".into());
        }
        Ok(out)
    }

    pub fn read(path: &Path) -> Result<Self, String> {
        let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Self::decode(&bytes)
    }

    /// The zone's closed floor slabs (re747).
    pub fn floors(&self, zone: u16) -> &[FloorBox] {
        self.floors
            .iter()
            .find(|z| z.zone == zone)
            .map_or(&[], |z| &z.boxes[..])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event_doors::{Door, Part, Program};

    fn sample() -> FieldDoors {
        let door = Door {
            tag: *b"_6ep",
            parts: vec![Part {
                translation: [1., 2., 3.],
                rotation: [0.; 3],
                scale: [1.; 3],
                corners: vec![[0.; 3], [1., 0., 0.], [0., 1., 0.]],
            }],
            open: Program::default(),
            close: Program::default(),
        };
        FieldDoors {
            cache: DoorCache {
                zones: vec![ZoneDoors {
                    zone: 230,
                    source: [7; 32],
                    actors: vec![(0x010e60aa, *b"_6ep")],
                    doors: vec![door],
                    waves: vec![],
                }],
            },
            zones: vec![FieldZone {
                zone: 230,
                locked: Some("The door is locked...".into()),
                doors: vec![FieldDoor {
                    id: 0x010e60aa,
                    name: "Door:Helbort's Blades".into(),
                    tag: *b"_6ep",
                    centre: [90.6, -1.5, 57.],
                    extent: [2.39, 3., 0.15],
                    yaw: 4.71,
                    evidence: Evidence::Order,
                    locked: false,
                    opens: Vec::new(),
                }],
                lines: Vec::new(),
            }],
            floors: vec![ZoneFloors {
                zone: 151,
                boxes: vec![FloorBox {
                    tag: *b"_47a",
                    centre: [20., -0.4, -14.],
                    extent: [4., 0.25, 4.],
                    yaw: std::f32::consts::PI,
                }],
            }],
        }
    }

    #[test]
    fn the_field_door_cache_round_trips_and_refuses_damage() {
        let f = sample();
        let bytes = f.encode();
        assert_eq!(FieldDoors::decode(&bytes).unwrap(), f);
        assert!(FieldDoors::decode(&bytes[..bytes.len() - 1]).is_err());
        let mut extra = bytes.clone();
        extra.push(0);
        assert!(FieldDoors::decode(&extra).is_err());
        // re735's v1, re737's v2 and re744's v3 caches are refused (no
        // lever links, no floor slabs).
        for old in [1u8, 2, 3] {
            let mut v = bytes.clone();
            v[8] = old;
            assert!(FieldDoors::decode(&v).unwrap_err().contains("rebake"));
        }
        // A field door must name its bound door data.
        let mut wrong = sample();
        wrong.zones[0].doors[0].tag = *b"_6eq";
        assert!(FieldDoors::decode(&wrong.encode()).is_err());
        // re747: floor slabs round trip; a slab must be flat, and a joined
        // door's box is never one.
        assert_eq!(f.floors(151).len(), 1);
        assert!(f.floors(230).is_empty());
        let mut thick = sample();
        thick.floors[0].boxes[0].extent[1] = 0.6;
        assert!(FieldDoors::decode(&thick.encode()).is_err());
        let mut joined = sample();
        joined.floors[0].zone = 230;
        joined.floors[0].boxes[0].tag = *b"_6ep";
        assert!(FieldDoors::decode(&joined.encode())
            .unwrap_err()
            .contains("joined"));
        let mut empty = sample();
        empty.floors[0].boxes.clear();
        assert!(FieldDoors::decode(&empty.encode()).is_err());
        let mut none = sample();
        none.floors.clear();
        assert_eq!(FieldDoors::decode(&none.encode()).unwrap(), none);
        // The evidence and lock bytes, then the lever links, close each
        // door record.
        let mut locked = sample();
        locked.floors.clear();
        locked.zones[0].doors[0].locked = true;
        locked.zones[0].doors[0].evidence = Evidence::Event;
        let b = locked.encode();
        assert_eq!(FieldDoors::decode(&b).unwrap(), locked);
        // The last four bytes are the (empty) floor table's count.
        let n = b.len() - 4;
        let mut flag = b.clone();
        flag[n - 2] = 2;
        assert!(FieldDoors::decode(&flag).is_err());
        let mut kind = b.clone();
        kind[n - 3] = 9;
        assert!(FieldDoors::decode(&kind).is_err());
        let mut links = b.clone();
        links[n - 1] = (MAX_OPENS + 1) as u8;
        assert!(FieldDoors::decode(&links).is_err());
        // re744: a lever's links round trip.
        let mut lever = sample();
        lever.floors.clear();
        lever.zones[0].doors[0].evidence = Evidence::Lever;
        lever.zones[0].doors[0].opens = vec![0x010e60ab, 0x010e60ac];
        assert_eq!(FieldDoors::decode(&lever.encode()).unwrap(), lever);
        // The gates' own lines round trip; a file without them (one baked
        // before they were kept) has none, and damage is refused.
        let mut said = sample();
        said.zones[0].lines = vec![(0, "If only...".into()), (4, "It opens.".into())];
        let b = said.encode();
        assert_eq!(FieldDoors::decode(&b).unwrap(), said);
        assert!(FieldDoors::decode(&b[..b.len() - 1]).is_err());
        assert!(b.starts_with(&bytes));
        for bad in [
            vec![(99, "No such line.".to_string())],
            vec![(0, String::new())],
            vec![(0, "Twice.".into()), (0, "Twice.".into())],
        ] {
            said.zones[0].lines = bad;
            assert!(FieldDoors::decode(&said.encode()).is_err());
        }
    }

    /// re744: lever names and boxes, lever groups and same-name groups.
    #[test]
    fn levers_and_name_groups_join_only_where_one_group_fits() {
        for n in [
            "Lever",
            "Rusty Lever",
            "Handle",
            "Switch#2",
            "Bridge Switch",
        ] {
            assert!(is_lever_name(n), "{n}");
        }
        for n in [
            "DEBUG_SWITCH",
            "Brass Door",
            "Strange Apparatus",
            "Leverage",
        ] {
            assert!(!is_lever_name(n), "{n}");
        }
        let b = |tag: &[u8; 4], at: [f32; 3], scale: [f32; 3]| formats::sub_area::DoorBox {
            tag: *tag,
            position: [at[0], -at[1], at[2]],
            yaw: 0.,
            scale,
        };
        let door = |x: f32| b(b"_470", [x, 2.5, 0.], [5., 5.7, 0.45]);
        let handle = |x: f32, z: f32| b(b"_47b", [x, 1.1, z], [0.32, 0.33, 0.73]);
        let trap = b(b"_47a", [20., -0.4, -2.7], [4., 0.25, 4.]);
        assert!(is_lever_box(&handle(0., 0.)) && !is_lever_box(&door(0.)));
        assert!(is_doorway_box(&door(0.)) && !is_doorway_box(&trap) && !is_lever_box(&trap));
        // Castle Oztroja's pattern: a door entity followed by its handles.
        // Objects: door A (x 20) with three handles (and a trapdoor nearer
        // to them than the door), door B (x 120) with one handle.
        let objects = vec![
            door(20.),
            door(120.),
            trap,
            handle(22.3, -3.),
            handle(17.7, -3.),
            handle(22.9, 3.3),
            handle(117., -3.),
        ];
        let id = |i: u32| 0x01097000 | i;
        let names: Vec<(u32, String)> = [
            (0x1ba, "Brass Door"),
            (0x1bc, "Handle"),
            (0x1bd, "Handle"),
            (0x1be, "Handle"),
            (0x1c0, "Brass Door"),
            (0x1c1, "Handle"),
            (0x1c6, "Brass Door"),
            (0x1c7, "Handle"),
        ]
        .iter()
        .map(|(i, n)| (id(*i), n.to_string()))
        .collect();
        let doors: Vec<(u32, String)> = names
            .iter()
            .filter(|(_, n)| is_door_actor_name(n.as_bytes()))
            .cloned()
            .collect();
        let mut log = Vec::new();
        let groups = lever_pairs(&names, &doors, &objects, &[], |l| log.push(l));
        // The three-handle group is the only one of three: door 0x1ba takes
        // door A, its handles A's three handles in tag order. The two
        // one-handle groups are two for one object group: not joined.
        assert_eq!(groups.len(), 1, "{log:?}");
        assert_eq!(groups[0].door, Some((0, 0)));
        assert_eq!(
            groups[0].levers,
            vec![(id(0x1bc), 3), (id(0x1bd), 4), (id(0x1be), 5)]
        );
        assert_eq!(log.len(), 2);
        // A door another rule joined elsewhere is not taken by its levers.
        let taken = [(0, 1, Evidence::Order)];
        assert!(lever_pairs(&names, &doors, &objects, &taken, |_| ()).is_empty());
        // Port Windurst's pattern: three same-name doors and two same-name
        // doors join the one cluster of each size; the four left join the
        // one cluster left; an entity whose events stand the player far
        // from every door box is not a door here.
        let pw = |x: f32, z: f32, w: f32| b(b"_6o0", [x, 4.7, z], [w, 2.93, 0.17]);
        let objects = vec![
            pw(-124.8, 119.1, 2.15),
            pw(-99.2, 119.1, 2.15),
            pw(-112., 83.3, 2.15),
            pw(-91.2, 160.8, 2.5),
            pw(-85.5, 158.3, 2.5),
            pw(205.2, 126.8, 2.16),
            pw(220.3, 111.7, 2.16),
            pw(210., 99.3, 2.16),
            pw(194.8, 114.5, 2.16),
        ];
        let doors: Vec<(u32, String)> = [
            (0x04e, "Door:Departures Exit"),
            (0x04f, "Door:Arrivals Entrance"),
            (0x05c, "Door:Doctor's Residence"),
            (0x09c, "Door:Orastery"),
            (0x09d, "Door:Orastery"),
            (0x09e, "Door:Orastery"),
            (0x09f, "Door:Bastokan Consul"),
            (0x0a0, "Door:Bastokan Consul"),
            (0x0a1, "Door:Departures Entrance"),
            (0x0a2, "Door:Arrivals Exit"),
        ]
        .iter()
        .map(|(i, n)| (id(*i), n.to_string()))
        .collect();
        let placements: Placements = vec![(id(0x05c), vec![[-26., 13., 260.6]])];
        let pairs = group_pairs(&doors, &objects, &[], &placements, &objects, |_| ());
        let by: Vec<(usize, usize)> = pairs.iter().map(|p| (p.0, p.1)).collect();
        assert_eq!(
            by,
            vec![
                (0, 5),
                (1, 6),
                (3, 0),
                (4, 1),
                (5, 2),
                (6, 3),
                (7, 4),
                (8, 7),
                (9, 8)
            ]
        );
        assert!(pairs.iter().all(|p| p.2 == Evidence::Group));
        // Without the placement the five left do not match four objects.
        let pairs = group_pairs(&doors, &objects, &[], &Vec::new(), &objects, |_| ());
        assert_eq!(pairs.len(), 5);
    }

    #[test]
    fn door_actor_names_and_tag_suffixes_are_recognised() {
        for n in [
            "Door:House",
            "Door_1g3",
            "door_09p",
            "L_door_i9t",
            "Heavy Stone Door",
            "Cermet Door",
            "Iron Gate",
            "Gilded Doors",
            "Portcullis",
            "Pot Hatch",
            "Gate: Chocobo Circuit",
            "Door: Inner Sanctum",
        ] {
            assert!(is_door_actor_name(n.as_bytes()), "{n}");
        }
        for n in [
            "DOOR_MASTER",
            "door_master",
            "TEST_DOOR",
            "dummy_door",
            "Gate Sentry",
            "Goblin Doorman",
            "Operating Lever",
            "Gates of Halvung",
            "Tombstone",
        ] {
            assert!(!is_door_actor_name(n.as_bytes()), "{n}");
        }
        assert_eq!(tag_suffix("Door_1g3"), Some("1g3"));
        assert_eq!(tag_suffix("Door_5"), Some("5"));
        assert_eq!(tag_suffix("L_door_i9t"), Some("i9t"));
        assert_eq!(tag_suffix("door_09p"), Some("09p"));
        assert_eq!(tag_suffix("Door:House"), None);
        assert_eq!(tag_suffix("door_master"), None);
        assert!(locked_by_policy("Heavy Stone Door", true, false));
        assert!(locked_by_policy("Brass Door", false, true));
        assert!(!locked_by_policy("Cermet Door", false, false));
        assert!(!locked_by_policy("Door:Cid's Lab", true, true));
        assert!(!locked_by_policy("Korroloka Tunnel", true, false));
    }

    fn ids(indices: &[u32]) -> Vec<u32> {
        indices.iter().map(|i| 0x010f5000 | i).collect()
    }

    #[test]
    fn order_fills_around_proven_doors_only_where_counts_match() {
        use Evidence::*;
        // No proven door: the whole list when the counts match (re735)...
        let a = assign(&ids(&[1, 2, 3]), 3, &[]);
        assert_eq!(a, vec![(0, 0, Order), (1, 1, Order), (2, 2, Order)]);
        // ...else the zone's one run of consecutive entities of that
        // length (Metalworks: 19 in a run, one far beyond it).
        let a = assign(&ids(&[0x49, 0x4a, 0x4b, 0x9e]), 3, &[]);
        assert_eq!(a.len(), 3);
        assert!(a.iter().all(|p| p.0 < 3 && p.0 == p.1));
        assert!(assign(&ids(&[1, 2, 5, 6]), 3, &[]).is_empty());
        // Lower Jeuno: the last entity's own event pins it to the second
        // tag, the others' to tags one later than their order; the rest
        // fill between them.
        let e: Vec<u32> = (0x56..=0x68).collect();
        let proven = [
            (10, 11, Event),
            (11, 12, Event),
            (13, 14, Event),
            (17, 18, Event),
            (18, 1, Event),
        ];
        let a = assign(&ids(&e), 19, &proven);
        assert_eq!(a.len(), 19);
        assert!(a.contains(&(0, 0, Between)));
        assert!(a.contains(&(1, 2, Between)));
        assert!(a.contains(&(9, 10, Between)));
        assert!(a.contains(&(12, 13, Between)));
        assert!(a.contains(&(16, 17, Between)));
        assert!(a.contains(&(18, 1, Event)));
        // Windurst Walls: two spines of two; the one that joins the run
        // after it wins (House of the Hero and Door_5 stay as proven).
        let e = ids(&[0x0f, 0x1f, 0x72, 0x73, 0x74, 0x75, 0x76, 0x77, 0x78]);
        let proven = [(0, 2, Event), (1, 5, Name), (2, 0, Event), (3, 1, Event)];
        let a = assign(&e, 9, &proven);
        assert_eq!(a.len(), 9);
        assert!(a.contains(&(4, 3, Between)) && a.contains(&(8, 8, Between)));
        assert!(a.contains(&(6, 6, Between)) && a.contains(&(7, 7, Between)));
        // A segment whose counts differ joins only the run continuing its
        // anchor (Bastok Mines: 0a7 lies beyond the run).
        let e = ids(&[0x4c, 0x4d, 0x4e, 0x4f, 0xa7]);
        let a = assign(&e, 4, &[(1, 1, Event)]);
        assert_eq!(
            a,
            vec![
                (0, 0, Between),
                (1, 1, Event),
                (2, 2, Between),
                (3, 3, Between)
            ]
        );
        // Two spines that join the same doors: joined.
        let e = ids(&[1, 2, 3, 4]);
        let a = assign(&e, 4, &[(0, 1, Event), (1, 0, Event)]);
        assert_eq!(
            a,
            vec![
                (0, 1, Event),
                (1, 0, Event),
                (2, 2, Between),
                (3, 3, Between)
            ]
        );
        // The spine that joins more wins: (1, 0) lets the last two fill
        // the tags between.
        let e = ids(&[1, 2, 5, 6]);
        let a = assign(&e, 4, &[(0, 3, Event), (1, 0, Event)]);
        assert_eq!(
            a,
            vec![
                (0, 3, Event),
                (1, 0, Event),
                (2, 1, Between),
                (3, 2, Between)
            ]
        );
    }

    #[test]
    fn a_camera_on_one_box_is_decisive_and_one_between_boxes_is_not() {
        let b = |tag: &[u8; 4], x: f32| formats::sub_area::DoorBox {
            tag: *tag,
            position: [x, -1.5, 0.],
            yaw: 0.,
            scale: [2.4, 3., 0.15],
        };
        let boxes = [b(b"_6t2", 0.), b(b"_6t3", 20.)];
        assert_eq!(looked_at(&boxes, [0.5, 1.5, 0.4]), Some(Some(*b"_6t2")));
        let close = [b(b"_6t2", 0.), b(b"_6t3", 4.)];
        assert_eq!(looked_at(&close, [0.5, 1.5, 0.4]), Some(None));
        assert_eq!(looked_at(&boxes, [10., 1.5, 3.]), None);
        // A box one storey up is not the doorway.
        assert!(box_distance(&boxes[0], [0., 8., 0.]) > 4.);
    }

    #[test]
    fn door_names_and_locked_messages_are_recognised() {
        assert!(is_door_name(b"Door:House"));
        assert!(is_door_name(b"DOOR_MASTER"));
        assert!(!is_door_name(b"Heavy Stone Door"));
        assert!(!is_door_name(b"Gate: Chocobo Circuit"));
        let m = formats::event::text::MessageFile::from_strings(vec![
            // ENGINE-AUTHORED tail: a long line that opens with the key.
            b"The door is locked. A longer test line follows the key.\x7f1\x00\x07".to_vec(),
            b"The door is locked.\x7f1\x00\x07".to_vec(),
        ]);
        assert_eq!(locked_message(&m).as_deref(), Some("The door is locked."));
        let m = formats::event::text::MessageFile::from_strings(vec![
            b"It is a solid stone door.\x7f1\x00\x07".to_vec(),
        ]);
        assert_eq!(
            locked_message(&m).as_deref(),
            Some("It is a solid stone door.")
        );
        let m = formats::event::text::MessageFile::from_strings(vec![
            b"It is locked.\x07".to_vec(),
            b"The door is firmly shut.\x7f1\x00\x07".to_vec(),
        ]);
        assert_eq!(
            locked_message(&m).as_deref(),
            Some("The door is firmly shut.")
        );
        let m = formats::event::text::MessageFile::from_strings(vec![
            b"It is locked.\x7f1\x00\x07".to_vec(),
            b"The door is locked...\x7f1\x00\x07".to_vec(),
        ]);
        assert_eq!(locked_message(&m).as_deref(), Some("The door is locked..."));
        let m =
            formats::event::text::MessageFile::from_strings(vec![b"It is locked.\x07".to_vec()]);
        assert_eq!(locked_message(&m).as_deref(), Some("It is locked."));
        let m = formats::event::text::MessageFile::from_strings(vec![b"Hello.".to_vec()]);
        assert_eq!(locked_message(&m), None);
    }

    /// Owned Southern San d'Oria: the 34 `Door` entities join the 34 door
    /// objects in order, each with its box; Metalworks joins its run of 19
    /// and leaves the Audience Chamber entity; Kazham's `Door_7` names its
    /// tag; Bhaflau Thickets' `Door_1g3`/`Door_1g4` name barrier boxes, so
    /// its two door objects stay unjoined (FFXI_DATA_DIR).
    #[test]
    fn owned_doors_join_by_evidence_then_order() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = std::path::PathBuf::from(root).canonicalize().unwrap();
        let mut log = Vec::new();
        let f = bake(&root, &[52, 230, 237, 250], &mut log).unwrap();
        assert_eq!(
            f.zones.iter().map(|z| z.zone).collect::<Vec<_>>(),
            [230, 237, 250],
            "{log:?}"
        );
        let tag = |zone: u16, id: u32| {
            let z = f.zones.iter().find(|z| z.zone == zone).unwrap();
            z.doors
                .iter()
                .find(|d| d.id == id)
                .map(|d| (d.tag, d.evidence))
        };
        let mw = f.zones.iter().find(|z| z.zone == 237).unwrap();
        assert_eq!(mw.doors.len(), 19);
        assert_eq!(tag(237, 0x010ed04e).unwrap().0, *b"_6l5"); // Cid's Lab
        assert_eq!(tag(237, 0x010ed09e), None); // Audience Chamber
        assert!(log
            .iter()
            .any(|l| l.contains("0x010ed09e") && l.contains("not joined")));
        assert_eq!(tag(250, 0x010fa065), Some((*b"_6y7", Evidence::Name)));
        assert_eq!(tag(250, 0x010fa061).unwrap().0, *b"_6y3"); // Posbei's Gear
        assert!(log
            .iter()
            .any(|l| l.contains("0x0103417f") && l.contains("_1g3")));
        let z = f.zones.iter().find(|z| z.zone == 230).unwrap();
        assert_eq!(z.doors.len(), 34);
        assert_eq!(z.locked.as_deref(), Some("The door is locked..."));
        let helbort = z.doors.iter().find(|d| d.id == 0x010e60aa).unwrap();
        assert_eq!(&helbort.tag, b"_6ep");
        assert_eq!(helbort.name, "Door:Helbort's Blades");
        assert!((helbort.centre[0] - 90.6).abs() < 0.1 && (helbort.centre[2] - 57.).abs() < 0.1);
        assert_eq!(
            z.doors.iter().find(|d| d.id == 0x010e60b3).unwrap().tag,
            *b"_6ey"
        );
        let door = f.cache.zone(230).unwrap().door_of(0x010e60aa).unwrap();
        assert_eq!(door.open.length, 70);
        assert!(!f.cache.zone(230).unwrap().waves.is_empty());
        let bytes = f.encode();
        assert_eq!(FieldDoors::decode(&bytes).unwrap(), f);
    }

    /// re744 on owned data (FFXI_DATA_DIR): Port Windurst joins its nine
    /// door objects by same-name groups (the Doctor's Residence entity's
    /// events stand the player far from every door box); Castle Oztroja's
    /// first two Brass Doors join with their handles, each handle opening
    /// its door, the doors locked to talk.
    #[test]
    fn owned_port_windurst_and_oztroja_levers_join() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = std::path::PathBuf::from(root).canonicalize().unwrap();
        let mut log = Vec::new();
        let f = bake(&root, &[151, 240], &mut log).unwrap();
        let pw = f.zones.iter().find(|z| z.zone == 240).unwrap();
        assert_eq!(pw.doors.len(), 9, "{log:?}");
        let tag = |z: &FieldZone, id: u32| z.doors.iter().find(|d| d.id == id).map(|d| d.tag);
        assert_eq!(tag(pw, 0x010f009c), Some(*b"_6o0")); // Orastery
        assert_eq!(tag(pw, 0x010f00a0), Some(*b"_6o4")); // Bastokan Consul
        assert_eq!(tag(pw, 0x010f004e), Some(*b"_6o5")); // Departures Exit
        assert_eq!(tag(pw, 0x010f005c), None); // Doctor's Residence
        assert!(pw.doors.iter().all(|d| d.evidence == Evidence::Group));
        let oz = f.zones.iter().find(|z| z.zone == 151).unwrap();
        let door = |id: u32| oz.doors.iter().find(|d| d.id == id).unwrap();
        assert_eq!(door(0x010971ba).tag, *b"_470");
        assert!(door(0x010971ba).locked && door(0x010971c0).locked);
        assert_eq!(door(0x010971c0).tag, *b"_471");
        assert_eq!(door(0x010971bc).tag, *b"_47b");
        assert_eq!(door(0x010971bc).opens, vec![0x010971ba]);
        assert_eq!(door(0x010971c5).tag, *b"_47p");
        assert_eq!(door(0x010971c5).opens, vec![0x010971c0]);
        assert_eq!(oz.doors.iter().filter(|d| !d.opens.is_empty()).count(), 8);
        let bound = f.cache.zone(151).unwrap();
        assert!(bound
            .door_of(0x010971bc)
            .is_some_and(|d| !d.parts.is_empty()));
        // re747: Oztroja's closed trapdoors are floor: `_47a` before the
        // Brass Door `_470` (4 x 0.25 x 4 m, its top at y -0.275), `_478`
        // and `_47d`; no door, handle or barrier box is.
        let floors = f.floors(151);
        let tags: Vec<[u8; 4]> = floors.iter().map(|b| b.tag).collect();
        assert_eq!(tags, vec![*b"_478", *b"_47a", *b"_47d"]);
        let trap = floors[1];
        assert!((trap.centre[0] - 20.).abs() < 0.1 && (trap.centre[2] + 14.).abs() < 0.1);
        assert_eq!(trap.extent.map(|v| (v * 100.).round()), [400., 25., 400.]);
        assert!(f.floors(240).is_empty());
        assert_eq!(FieldDoors::decode(&f.encode()).unwrap(), f);
    }

    /// The dungeons whose doors the owned files do not settle join by
    /// LandSandBoat's table (`world_core::door_tags`): Gusgen Mines' six oak
    /// doors, each locked to talk and opened by its own lever; the Outer
    /// Horutoto Ruins' sixteen Stone Doors; and the Maze of Shakhrami's two
    /// doors, which entity order alone joined the wrong way round.
    #[test]
    fn owned_dungeon_doors_join_by_the_reference_table() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = std::path::PathBuf::from(root).canonicalize().unwrap();
        let mut log = Vec::new();
        let f = bake(&root, &[191, 194, 196, 198], &mut log).unwrap();
        let zone = |z: u16| f.zones.iter().find(|f| f.zone == z).unwrap();
        let door = |z: u16, id: u32| zone(z).doors.iter().find(|d| d.id == id).unwrap();
        assert_eq!(door(191, 0x010bf16b).tag, *b"_5b0");
        let stone: Vec<_> = zone(194)
            .doors
            .iter()
            .filter(|d| d.name == "Stone Door")
            .collect();
        assert_eq!(stone.len(), 14, "{log:?}");
        assert!(stone
            .iter()
            .all(|d| d.evidence == Evidence::Reference && !d.locked));
        assert_eq!(door(194, 0x010c21ab).tag, *b"_5ek");
        // The mission gate keeps the join its own event gives it.
        assert_eq!(door(194, 0x010c21aa).evidence, Evidence::Event);
        let mines = zone(196);
        assert_eq!(mines.doors.len(), 13, "{log:?}");
        for k in 0..6 {
            let oak = door(196, 0x010c4153 + k);
            let lever = door(196, 0x010c4159 + k);
            assert_eq!(oak.tag, [b'_', b'5', b'g', b'0' + k as u8]);
            assert!(oak.locked && oak.opens.is_empty());
            assert_eq!(lever.tag, [b'_', b'5', b'g', b'a' + k as u8]);
            assert_eq!(lever.opens, vec![oak.id]);
            assert!(!lever.locked && lever.evidence == Evidence::Reference);
        }
        assert_eq!(door(198, 0x010c61fe).tag, *b"_5i1");
        assert_eq!(door(198, 0x010c6216).tag, *b"_5i0");
        assert_eq!(FieldDoors::decode(&f.encode()).unwrap(), f);
    }

    /// The Eldieme Necropolis' twenty gates and eight switch plates and
    /// Garlaige Citadel's three Banishing Gates join by the same table, each
    /// with what moves it, and the gates' own lines are the install's.
    #[test]
    fn owned_dungeon_gates_join_with_their_plates_and_lines() {
        use world_core::dungeon_gates::{self as dg, Line, Part};
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = std::path::PathBuf::from(root).canonicalize().unwrap();
        let mut log = Vec::new();
        let f = bake(&root, &[dg::ELDIEME, dg::GARLAIGE], &mut log).unwrap();
        let zone = |z: u16| f.zones.iter().find(|f| f.zone == z).unwrap();
        let necropolis = zone(dg::ELDIEME);
        assert_eq!(necropolis.doors.len(), 29, "{log:?}");
        let of = |plate: bool| {
            let part = |d: &&FieldDoor| match dg::part(dg::ELDIEME, d.tag) {
                Some(Part::Plate) => plate,
                Some(_) => !plate,
                None => false,
            };
            necropolis.doors.iter().filter(part).collect::<Vec<_>>()
        };
        let (gates, plates) = (of(false), of(true));
        assert_eq!((gates.len(), plates.len()), (20, 8));
        assert!(gates.iter().all(|d| d.locked && d.name.ends_with("Gate")));
        for plate in plates {
            assert!(!plate.locked && plate.name.ends_with("Plate"));
            assert!(gates.iter().all(|g| plate.opens.contains(&g.id)));
        }
        assert!(necropolis
            .locked
            .as_deref()
            .unwrap()
            .contains("solid stone"));
        let citadel = zone(dg::GARLAIGE);
        for n in 1..=3 {
            let gate = citadel
                .doors
                .iter()
                .find(|d| dg::part(dg::GARLAIGE, d.tag) == Some(Part::Banishing(n)))
                .unwrap();
            assert_eq!(gate.name, format!("Banishing Gate #{n}"));
        }
        assert_eq!(citadel.lines.len(), Line::ALL.len());
        for (code, text) in &citadel.lines {
            assert!(Line::from_code(*code).unwrap().is(text), "{text}");
            // The key item is named, and nothing unprintable is left.
            assert!(*code > 1 || text.contains("pouch of weighted stones"));
            assert!(text.bytes().all(|b| (0x20..0x7f).contains(&b)), "{text}");
        }
        assert_eq!(FieldDoors::decode(&f.encode()).unwrap(), f);
    }

    /// re747: which boxes are floor slabs, and that a joined box never is.
    #[test]
    fn flat_unjoined_boxes_are_floor_slabs() {
        let b = |tag: &[u8; 4], scale: [f32; 3]| formats::sub_area::DoorBox {
            tag: *tag,
            position: [0., 0., 0.],
            yaw: 0.,
            scale,
        };
        assert!(is_floor_box(&b(b"_47a", [4., 0.25, 4.])));
        assert!(is_floor_box(&b(b"_0b0", [1.16, 0.16, 1.04])));
        // A doorway, a handle and a barrier cube are not.
        assert!(!is_floor_box(&b(b"_470", [5., 5.7, 0.45])));
        assert!(!is_floor_box(&b(b"_47b", [0.32, 0.33, 0.73])));
        assert!(!is_floor_box(&b(b"_47j", [0.69, 0.61, 0.69])));
        // A zero-height marker plane (Temenos' 1 x 0 x 1 m pads) is not.
        assert!(!is_floor_box(&b(b"_11q", [1., 0., 1.])));
        // A narrow floor strip (Halvung's 1.15 x 0.10 x 5 m) is a slab.
        assert!(is_floor_box(&b(b"_1qg", [1.15, 0.1, 5.])));
        let boxes = [
            b(b"_47d", [2.59, 0.15, 2.59]),
            b(b"_47a", [4., 0.25, 4.]),
            b(b"_470", [5., 5.7, 0.45]),
        ];
        let all = floor_boxes(&boxes, &[]);
        assert_eq!(
            all.iter().map(|f| f.tag).collect::<Vec<_>>(),
            vec![*b"_47a", *b"_47d"]
        );
        let left = floor_boxes(&boxes, &[*b"_47a"]);
        assert_eq!(
            left.iter().map(|f| f.tag).collect::<Vec<_>>(),
            vec![*b"_47d"]
        );
    }
}
