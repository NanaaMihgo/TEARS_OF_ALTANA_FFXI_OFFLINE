//! Harvesting, excavation, logging and mining points (LandSandBoat's HELM
//! data, `content/lsb/helm-points.tsv`).
//!
//! Each area (a zone and a kind) has its owned point rows, the spots they
//! stand at and the zone's drop table. Examining a point with its kind's
//! tool (Sickle, Pickaxe, Hatchet) works it, as LandSandBoat's trade does:
//! - the tool's rate (50 %) decides whether anything is found; the drop is
//!   then picked by the zone's weights; a Red Rock becomes the rock of the
//!   day's element;
//! - ENGINE: the tool never breaks, where LandSandBoat uses it up at a
//!   chance of 33 %: the table's break chance is 0;
//! - a found item that does not fit is not given;
//! - after [`USES`] items a point hides for [`HIDDEN_TICKS`] (LandSandBoat's
//!   120 seconds) and comes back at another free spot of its area.
//!
//! Without the tool, examining only says which tool the point wants.
//!
//! ENGINE-AUTHORED: the points' state is transient ([`Field`], never
//! saved): each arrival places them afresh, at spread spots rather than
//! LandSandBoat's random ones; the rolls come from the engine's own
//! deterministic draws; the log lines are the engine's.
//!
//! Left out (the engine has none of it): HELM skills and ranks, the daily
//! fatigue limits, gathering gear and its result and break modifiers, the
//! weather-gated points, the owned gathering cutscenes and emotes, quests
//! and missions that hook a gathering result (Vanishing Act, the Price of
//! Valor, A Moogle Kupo d'Etat), Records of Eminence and seasonal events.
use std::sync::OnceLock;

use glam::Vec3;

pub const SOURCE: &str = include_str!("../content/lsb/helm-points.tsv");

/// Successful uses before a point moves (LandSandBoat's point counter).
pub const USES: u8 = 4;
/// How long a used-up point stays hidden: LandSandBoat's 120 seconds, at
/// the authority's 60 ticks a second.
pub const HIDDEN_TICKS: u64 = 120 * 60;

/// The Red Rock (`xi.item.RED_ROCK`), which becomes the day's rock.
pub const RED_ROCK: u16 = 769;
/// The rock of each weekday's element (0 Firesday .. 7 Darksday):
/// red, yellow, blue, green, translucent, purple, white, black.
pub const DAY_ROCKS: [u16; 8] = [769, 771, 770, 772, 773, 774, 776, 775];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Harvesting,
    Excavation,
    Logging,
    Mining,
}

impl Kind {
    pub const ALL: [Kind; 4] = [
        Kind::Harvesting,
        Kind::Excavation,
        Kind::Logging,
        Kind::Mining,
    ];
    fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "HARVESTING" => Self::Harvesting,
            "EXCAVATION" => Self::Excavation,
            "LOGGING" => Self::Logging,
            "MINING" => Self::Mining,
            _ => return None,
        })
    }
    fn index(self) -> usize {
        self as usize
    }
    /// The points' shown name (the owned rows' name).
    pub fn shown(self) -> &'static str {
        match self {
            Self::Harvesting => "Harvesting Point",
            Self::Excavation => "Excavation Point",
            Self::Logging => "Logging Point",
            Self::Mining => "Mining Point",
        }
    }
    fn work(self) -> &'static str {
        match self {
            Self::Harvesting => "harvest",
            Self::Excavation => "dig up",
            Self::Logging => "log",
            Self::Mining => "mine",
        }
    }
    /// ENGINE: the line a point shows when talked to.
    pub fn page(self) -> String {
        format!(
            "A {}. Examine it holding a {} to work it.",
            self.shown().to_lowercase(),
            item_name(tool(self).item)
        )
    }
}

/// A kind's tool and LandSandBoat's rates (percent).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tool {
    pub item: u16,
    /// The chance a use finds anything.
    pub rate: u8,
    /// The chance the tool breaks (ENGINE: 0 for every one).
    pub breaks: u8,
}

/// One zone's points of one kind.
#[derive(Clone, Debug, PartialEq)]
pub struct Area {
    pub zone: u16,
    pub kind: Kind,
    /// The owned point rows.
    pub points: Vec<u32>,
    /// The spots (server frame: y is down).
    pub spots: Vec<[f32; 3]>,
    /// (weight, item).
    pub drops: Vec<(u16, u16)>,
}

#[derive(Debug)]
pub struct Table {
    tools: [Option<Tool>; 4],
    areas: Vec<Area>,
}

/// Whether the engine can hold `id` (a catalog, crafting or fishing item).
pub fn known_item(id: u16) -> bool {
    crate::inventory::Item::decode(u32::from(id)).is_ok()
        || crate::crafting::item(id).is_some()
        || crate::fishing::item(id).is_some()
}

/// An item's name for the log.
pub fn item_name(id: u16) -> String {
    if let Some(i) = crate::crafting::item(id) {
        return i.name.clone();
    }
    if let Ok(item) = crate::inventory::Item::decode(u32::from(id)) {
        return item.label().to_owned();
    }
    crate::fishing::item(id).map_or_else(|| format!("item {id}"), |i| i.name.clone())
}

pub fn parse(source: &str) -> Result<Table, String> {
    let mut tools = [None; 4];
    let mut areas: Vec<Area> = Vec::new();
    for (n, line) in source.lines().enumerate() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let bad = |what: &str| format!("helm-points.tsv line {}: {what}", n + 1);
        let f: Vec<&str> = line.split('\t').collect();
        let num = |s: &str| s.parse::<u16>().map_err(|_| bad("number"));
        if f[0] == "tool" {
            let [_, kind, item, rate, breaks] = f[..] else {
                return Err(bad("columns"));
            };
            let kind = Kind::parse(kind).ok_or_else(|| bad("kind"))?;
            let (item, rate, breaks) = (num(item)?, num(rate)?, num(breaks)?);
            if tools[kind.index()].is_some() || rate > 100 || breaks > 100 || !known_item(item) {
                return Err(bad("tool"));
            }
            tools[kind.index()] = Some(Tool {
                item,
                rate: rate as u8,
                breaks: breaks as u8,
            });
            continue;
        }
        if f.len() < 4 {
            return Err(bad("columns"));
        }
        let zone = num(f[1])?;
        let kind = Kind::parse(f[2]).ok_or_else(|| bad("kind"))?;
        if !crate::landscapes::VERIFIED.iter().any(|l| l.area == zone) {
            return Err(bad("a zone the engine does not build"));
        }
        let area = match areas.iter().position(|a| (a.zone, a.kind) == (zone, kind)) {
            Some(i) => &mut areas[i],
            None => {
                areas.push(Area {
                    zone,
                    kind,
                    points: Vec::new(),
                    spots: Vec::new(),
                    drops: Vec::new(),
                });
                areas.last_mut().unwrap()
            }
        };
        match (f[0], f.len()) {
            ("point", 4) => {
                let id = u32::from_str_radix(f[3], 16).map_err(|_| bad("id"))?;
                if (id >> 12) & 0xfff != u32::from(zone) || id >> 24 != 1 {
                    return Err(bad("an id of another zone"));
                }
                area.points.push(id);
            }
            ("spot", 6) => {
                let mut at = [0f32; 3];
                for (v, s) in at.iter_mut().zip(&f[3..6]) {
                    *v = s.parse().map_err(|_| bad("spot"))?;
                    if !v.is_finite() {
                        return Err(bad("spot"));
                    }
                }
                area.spots.push(at);
            }
            ("drop", 6) => {
                let (weight, item) = (num(f[3])?, num(f[4])?);
                if weight == 0 || !known_item(item) || f[5].is_empty() {
                    return Err(bad("drop"));
                }
                area.drops.push((weight, item));
            }
            _ => return Err(bad("line")),
        }
    }
    if tools.iter().any(Option::is_none) {
        return Err("helm-points.tsv: a kind without its tool".into());
    }
    let mut ids = std::collections::HashSet::new();
    for a in &areas {
        if a.points.is_empty() || a.spots.is_empty() || a.drops.is_empty() {
            return Err(format!(
                "helm-points.tsv: zone {} {:?} lacks points, spots or drops",
                a.zone, a.kind
            ));
        }
        if !a.points.iter().all(|id| ids.insert(*id)) {
            return Err(format!("helm-points.tsv: a point twice in zone {}", a.zone));
        }
        if a.points
            .iter()
            .any(|id| crate::quest_log::point(a.zone, *id).is_some())
        {
            return Err(format!("helm-points.tsv: a quest point in zone {}", a.zone));
        }
    }
    Ok(Table { tools, areas })
}

pub fn table() -> &'static Table {
    static TABLE: OnceLock<Table> = OnceLock::new();
    TABLE.get_or_init(|| parse(SOURCE).expect("content/lsb/helm-points.tsv"))
}

pub fn areas() -> &'static [Area] {
    &table().areas
}

pub fn tool(kind: Kind) -> Tool {
    table().tools[kind.index()].expect("validated tools")
}

pub fn area(zone: u16, kind: Kind) -> Option<&'static Area> {
    areas().iter().find(|a| (a.zone, a.kind) == (zone, kind))
}

/// The area whose point `id` of `zone` is.
pub fn area_of(zone: u16, id: u32) -> Option<&'static Area> {
    areas()
        .iter()
        .find(|a| a.zone == zone && a.points.contains(&id))
}

/// Whether `id` is a gathering point of its own zone.
pub fn is_point(id: u32) -> bool {
    area_of(((id >> 12) & 0xfff) as u16, id).is_some()
}

/// Where `spot` (server frame) stands on `collision`: the quest points'
/// rule, floor within 2 m of the spot.
pub fn floor(collision: &crate::collision::CollisionWorld, spot: [f32; 3]) -> Option<Vec3> {
    let at = Vec3::new(spot[0], -spot[1], spot[2]);
    collision
        .ground(glam::Vec2::new(at.x, at.z), at.y + 2.)
        .filter(|g| (g.height - at.y).abs() <= 2.)
        .map(|g| Vec3::new(at.x, g.height, at.z))
}

/// A splitmix step: the engine's draws.
fn mix(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// What one use finds (LandSandBoat's order): nothing unless `found` (a
/// draw) is within the tool's rate, else the item `pick` (a draw) lands
/// on by the zone's weights; a Red Rock is the day's rock (`weekday` 0
/// Firesday .. 7 Darksday).
pub fn pick(area: &Area, found: u64, pick: u64, weekday: u8) -> Option<u16> {
    if found % 100 >= u64::from(tool(area.kind).rate) {
        return None;
    }
    let total: u64 = area.drops.iter().map(|(w, _)| u64::from(*w)).sum();
    let mut left = pick % total;
    let item = area.drops.iter().find_map(|(w, item)| {
        if left < u64::from(*w) {
            Some(*item)
        } else {
            left -= u64::from(*w);
            None
        }
    })?;
    Some(if item == RED_ROCK {
        DAY_ROCKS[usize::from(weekday % 8)]
    } else {
        item
    })
}

/// Whether a use breaks the tool (`draw` within its break chance).
pub fn breaks(kind: Kind, draw: u64) -> bool {
    draw < u64::from(tool(kind).breaks)
}

/// One placed point.
#[derive(Clone, Debug, PartialEq)]
pub struct Live {
    pub id: u32,
    pub kind: Kind,
    /// Where it stands now.
    pub at: Vec3,
    spot: usize,
    uses: u8,
    /// Hidden until this tick.
    back: u64,
}

/// The current zone's points (transient, never saved).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Field {
    pub zone: u16,
    points: Vec<Live>,
    /// Each placed area's standable spots.
    stands: Vec<(Kind, Vec<Vec3>)>,
    draws: u64,
}

impl Field {
    /// Place `zone`'s points: `stand` turns a spot (server frame) into the
    /// floor it stands on, `None` where it does not. An area's points take
    /// spread standable spots; points beyond its standable spots are not
    /// placed.
    pub fn new(zone: u16, stand: impl Fn([f32; 3]) -> Option<Vec3>) -> Self {
        let mut field = Self {
            zone,
            ..Self::default()
        };
        for a in areas().iter().filter(|a| a.zone == zone) {
            let spots: Vec<Vec3> = a.spots.iter().filter_map(|s| stand(*s)).collect();
            let (n, m) = (spots.len(), a.points.len());
            for (j, id) in a.points.iter().enumerate().take(n) {
                let spot = j * n / m.min(n);
                field.points.push(Live {
                    id: *id,
                    kind: a.kind,
                    at: spots[spot],
                    spot,
                    uses: 0,
                    back: 0,
                });
            }
            field.stands.push((a.kind, spots));
        }
        field
    }
    pub fn points(&self) -> &[Live] {
        &self.points
    }
    pub fn live(&self, id: u32) -> Option<&Live> {
        self.points.iter().find(|p| p.id == id)
    }
    /// Whether point `id` shows at `now` (`None`: not a point here).
    pub fn visible(&self, id: u32, now: u64) -> Option<bool> {
        self.live(id).map(|p| now >= p.back)
    }
    /// The next draw.
    pub fn draw(&mut self, seed: u64) -> u64 {
        self.draws = self.draws.wrapping_add(1);
        mix(seed ^ mix(self.draws))
    }
    /// A use of point `id` gave an item: after [`USES`] of them the point
    /// hides until `now + HIDDEN_TICKS` and moves to another free spot of
    /// its area (`draw` chooses which). Returns its new place when it
    /// moved.
    pub fn used(&mut self, id: u32, now: u64, draw: u64) -> Option<Vec3> {
        let i = self.points.iter().position(|p| p.id == id)?;
        self.points[i].uses += 1;
        if self.points[i].uses < USES {
            return None;
        }
        let kind = self.points[i].kind;
        let spots = &self.stands.iter().find(|(k, _)| *k == kind)?.1;
        let taken: Vec<usize> = self
            .points
            .iter()
            .filter(|p| p.kind == kind && p.id != id)
            .map(|p| p.spot)
            .collect();
        let free: Vec<usize> = (0..spots.len())
            .filter(|s| !taken.contains(s) && *s != self.points[i].spot)
            .collect();
        let p = &mut self.points[i];
        p.uses = 0;
        p.back = now + HIDDEN_TICKS;
        if !free.is_empty() {
            p.spot = free[(draw % free.len() as u64) as usize];
            p.at = spots[p.spot];
        }
        Some(p.at)
    }
}

/// A gathering line of the log.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// Examined without the tool.
    NoTool(Kind),
    Found(Kind, u16),
    Nothing(Kind),
    /// Found, but the bag had no room.
    Full(u16),
    /// The tool broke.
    Broke(u16),
}

impl Event {
    /// ENGINE: the log's wording.
    pub fn line(self) -> String {
        match self {
            Self::NoTool(kind) => format!(
                "You need a {} to work this {}.",
                item_name(tool(kind).item),
                kind.shown().to_lowercase()
            ),
            Self::Found(kind, item) => format!("You {} {}.", kind.work(), item_name(item)),
            Self::Nothing(kind) => format!("You {} nothing.", kind.work()),
            Self::Full(item) => format!("You find {}, but have no room for it.", item_name(item)),
            Self::Broke(item) => format!("Your {} breaks.", item_name(item)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_parses_and_keeps_its_counts() {
        let t = parse(SOURCE).unwrap();
        assert_eq!(t.areas.len(), 34);
        assert_eq!(t.areas.iter().map(|a| a.points.len()).sum::<usize>(), 197);
        assert_eq!(t.areas.iter().map(|a| a.spots.len()).sum::<usize>(), 492);
        assert_eq!(t.areas.iter().map(|a| a.drops.len()).sum::<usize>(), 347);
        for kind in Kind::ALL {
            assert!(t.areas.iter().any(|a| a.kind == kind), "{kind:?}");
        }
        assert_eq!(tool(Kind::Mining).item, 605);
        assert_eq!(tool(Kind::Excavation).item, 605);
        assert_eq!(tool(Kind::Logging).item, 1021);
        assert_eq!(tool(Kind::Harvesting).item, 1020);
        assert_eq!(
            (tool(Kind::Mining).rate, tool(Kind::Mining).breaks),
            (50, 0)
        );
        // Every tool and drop is an item the engine holds.
        for a in areas() {
            assert!(a.drops.iter().all(|(_, i)| known_item(*i)));
            assert!(a.points.iter().all(|id| area_of(a.zone, *id) == Some(a)));
        }
        // Zeruhn Mines mines; Yuhtunga Jungle logs but does not harvest.
        assert!(area(172, Kind::Mining).is_some());
        assert!(area(123, Kind::Logging).is_some());
        assert!(area(123, Kind::Harvesting).is_none());
    }

    #[test]
    fn the_parser_refuses_what_it_does_not_understand() {
        let tools = "tool\tHARVESTING\t1020\t50\t33\ntool\tEXCAVATION\t605\t50\t33\n\
                     tool\tLOGGING\t1021\t50\t33\ntool\tMINING\t605\t50\t33\n";
        let ok = format!(
            "{tools}point\t172\tMINING\t010ac06e\nspot\t172\tMINING\t1.0\t2.0\t3.0\n\
             drop\t172\tMINING\t10\t640\tCHUNK_OF_COPPER_ORE\n"
        );
        assert_eq!(parse(&ok).unwrap().areas.len(), 1);
        for bad in [
            // An id of another zone.
            ok.replace("010ac06e", "010ad06e"),
            // A kind it does not know.
            ok.replace("172\tMINING\t10", "172\tFISHING\t10"),
            // An item the engine does not hold.
            ok.replace("\t640\t", "\t568\t"),
            // A zone the engine does not build.
            ok.replace("172", "999"),
            // A tool missing.
            ok.replace("tool\tMINING\t605\t50\t33\n", ""),
            // A stray column.
            ok.replace("3.0\n", "3.0\t4\n"),
            // A quest's point.
            ok.replace("172", "198").replace("010ac06e", "010c6226"),
        ] {
            assert!(parse(&bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_use_finds_by_rate_and_weight_and_the_red_rock_follows_the_day() {
        let a = area(205, Kind::Mining).unwrap();
        // Outside the rate: nothing.
        assert_eq!(pick(a, 50, 0, 0), None);
        assert_eq!(pick(a, 99, 0, 0), None);
        // Within it: the first drop at the bottom of the weights.
        assert_eq!(pick(a, 49, 0, 0), Some(a.drops[0].1));
        // The last weight is Ifrit's Cauldron's Red Rock: the day's rock.
        let total: u64 = a.drops.iter().map(|(w, _)| u64::from(*w)).sum();
        assert_eq!(a.drops.last().unwrap().1, RED_ROCK);
        assert_eq!(pick(a, 0, total - 1, 0), Some(RED_ROCK));
        assert_eq!(pick(a, 0, total - 1, 2), Some(770));
        assert_eq!(pick(a, 0, total - 1, 7), Some(775));
        // ENGINE: no tool ever breaks.
        for kind in Kind::ALL {
            assert!((0..100).all(|draw| !breaks(kind, draw)), "{kind:?}");
        }
    }

    #[test]
    fn a_used_up_point_hides_and_moves_to_a_free_spot() {
        let a = area(172, Kind::Mining).unwrap();
        let mut f = Field::new(172, |s| Some(Vec3::new(s[0], -s[1], s[2])));
        assert_eq!(f.points().len(), a.points.len());
        // Spread spots: no two points share one.
        let mut spots: Vec<usize> = f.points().iter().map(|p| p.spot).collect();
        spots.dedup();
        assert_eq!(spots.len(), a.points.len());
        let id = a.points[0];
        let before = f.live(id).unwrap().at;
        for _ in 1..USES {
            assert_eq!(f.used(id, 100, 7), None);
        }
        let moved = f.used(id, 100, 7).unwrap();
        assert_ne!(moved, before);
        assert!(f
            .points()
            .iter()
            .filter(|p| p.id != id)
            .all(|p| p.at != moved));
        assert_eq!(f.visible(id, 100), Some(false));
        assert_eq!(f.visible(id, 100 + HIDDEN_TICKS - 1), Some(false));
        assert_eq!(f.visible(id, 100 + HIDDEN_TICKS), Some(true));
        assert_eq!(f.visible(0x0100_0001, 0), None);
        // Spots off the floor place no point.
        assert!(Field::new(172, |_| None).points().is_empty());
    }
}
