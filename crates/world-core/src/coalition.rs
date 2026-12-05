//! re839: Coalition Assignments, ENGINE-AUTHORED (user decision
//! 2026-11-23: "open the blocked story gates by inventing simple Coalition
//! Assignments that award imprimaturs").
//!
//! Retail's six coalitions of Adoulin hand out assignments at their Task
//! Delegators; Seekers of Adoulin's imprimatur gates (LandSandBoat's
//! `imprimaturGate`, `soa::Record::imprimatur_gate`) count the imprimaturs
//! spent on them. Neither LandSandBoat (`TODO: Pull from DB`) nor any other
//! source available here holds the assignments themselves, so **every
//! assignment, count, place, reward and rule in this module is
//! engine-authored**, retail-flavoured and kept deliberately simple:
//!
//! - **The desks** are the owned Task Delegators of Western and Eastern
//!   Adoulin (LandSandBoat's `npc_list` rows, drawn with their own looks),
//!   each placed by its coalition's building and Waypoint ("in front of the
//!   Pioneers' Coalition", ...): Pioneers' `0x01100038`, Couriers'
//!   `0x01100039` (Platea Triumphus), Inventors' `0x0110003a`, Mummers'
//!   `0x0110003b`; Peacekeepers' `0x01101038`, Scouts' `0x01101039`.
//! - **The text** a desk shows is the owned assignment-desk dialogue of
//!   Western/Eastern Adoulin (event messages 7298-7469: the greeting, the
//!   first-visit explanation, the desk's question and rows, [`lines`], read
//!   from the install at run time with the coalition's pick and the counts
//!   filled in; the assignments' menu labels and objective lines). The
//!   objective details in brackets ("[3 Fiery Wasps]") and the reward
//!   lines are engine text.
//! - **Imprimaturs.** A pioneer (the Pioneer's Badge, mission 1-5) receives
//!   [`STOCK_MAX`] imprimaturs at the first visit to any desk (the owned
//!   line 7328) and holds at most that many. Undertaking an assignment
//!   uses one; cancelling returns it; completing one awards an imprimatur
//!   back with the bayld and the fame (so the stock never runs dry), and
//!   only then counts the one used as *spent* (`Record::imprimaturs_spent`,
//!   the gate's count). One assignment is held at a time.
//! - **The assignments** ([`ASSIGNMENTS`], two per coalition, in Ceizak
//!   Battlegrounds and Yahse Hunting Grounds): Peacekeepers' patrols and
//!   the Pioneers' clearing defeat a number of one species (the engine's
//!   field spawns of that area); the Inventors' and Pioneers' procurement
//!   bring field drops back to the desk; the Couriers' frontline support
//!   reaches a frontier bivouac (its Waypoint, 6 m); the Scouts' land
//!   surveys enter an Ergon Locus area (`soa::LOCUS_AREAS`); the Mummers'
//!   morale boosting is a `/cheer` within 8 m of a Frontier Station.
//! - **Rewards**: [`BAYLD`] bayld, [`FAME`] Adoulin fame (LandSandBoat's
//!   ten-times scale, `soa::FAME_RANKS`), the imprimatur back. With one
//!   imprimatur per assignment, mission 1-6's gate (100 minus fame level x
//!   10 spent) opens after ten completed assignments (fame 750, level 9:
//!   ten spent), and 1-8's (x 20) is then met as well.
//!
//! The record lives in `soa::Record` (never in SOA1 or the re835
//! extension); the imprimaturs spent and the fame ride in re835's
//! `.missions` sidecar (readable by v118), the desk state (stock, held
//! assignment, its progress) in its own `.coalition` sidecar
//! (`world_host::mission_progress`): builds before re839 never open it.
use glam::Vec3;

/// The six coalitions (owned names, the desk dialogue's).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Coalition {
    Pioneers = 0,
    Mummers = 1,
    Inventors = 2,
    Couriers = 3,
    Peacekeepers = 4,
    Scouts = 5,
}
impl Coalition {
    pub const ALL: [Self; 6] = [
        Self::Pioneers,
        Self::Mummers,
        Self::Inventors,
        Self::Couriers,
        Self::Peacekeepers,
        Self::Scouts,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Self::Pioneers => "Pioneers' Coalition",
            Self::Mummers => "Mummers' Coalition",
            Self::Inventors => "Inventors' Coalition",
            Self::Couriers => "Couriers' Coalition",
            Self::Peacekeepers => "Peacekeepers' Coalition",
            Self::Scouts => "Scouts' Coalition",
        }
    }
    /// The owned Task Delegator of this coalition's assignment desk.
    pub fn delegator(self) -> u32 {
        match self {
            Self::Pioneers => 0x0110_0038,
            Self::Couriers => 0x0110_0039,
            Self::Inventors => 0x0110_003a,
            Self::Mummers => 0x0110_003b,
            Self::Peacekeepers => 0x0110_1038,
            Self::Scouts => 0x0110_1039,
        }
    }
    /// The coalition's choice in the owned desk lines' picks (their order
    /// of the six).
    pub fn pick(self) -> u8 {
        match self {
            Self::Pioneers => 0,
            Self::Peacekeepers => 1,
            Self::Couriers => 2,
            Self::Scouts => 3,
            Self::Inventors => 4,
            Self::Mummers => 5,
        }
    }
    pub fn zone(self) -> u16 {
        (self.delegator() >> 12 & 0xfff) as u16
    }
    pub fn of_delegator(zone: u16, id: u32) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|c| c.delegator() == id && c.zone() == zone)
    }
}

/// What an assignment asks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Task {
    /// Defeat `count` of the field spawns named `name` in `zone`.
    Defeat {
        zone: u16,
        name: &'static str,
        count: u8,
    },
    /// Bring `count` of `item` to the desk (taken at the report).
    Deliver {
        item: crate::inventory::Item,
        count: u8,
    },
    /// Reach a frontier bivouac: within `radius` of a Waypoint (its unlock
    /// slot) of `zone`.
    Reach {
        zone: u16,
        waypoint: u8,
        radius: f32,
    },
    /// Enter one of `zone`'s Ergon Locus areas (`soa::LOCUS_AREAS`).
    Survey { zone: u16 },
    /// `/cheer` within `radius` of a Waypoint (its unlock slot) of `zone`.
    Cheer {
        zone: u16,
        waypoint: u8,
        radius: f32,
    },
}

/// One assignment (ENGINE-AUTHORED).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Assignment {
    /// Its id (1-based, the held assignment's byte).
    pub id: u8,
    pub coalition: Coalition,
    /// The owned menu row of its type and area.
    pub row: crate::owned_text::Line,
    /// The owned objective line of its type (the area filled in).
    pub goal: crate::owned_text::Line,
    /// The area's pick in the owned desk lines ([`CEIZAK_PICK`],
    /// [`YAHSE_PICK`]).
    pub area: u8,
    /// Engine text: what exactly counts.
    pub detail: &'static str,
    /// Engine text: the menu row's short form of `detail`.
    pub brief: &'static str,
    pub task: Task,
}

impl Assignment {
    /// Its menu label as shown (the engine's `brief` when the install
    /// gives none).
    pub fn label(&self) -> String {
        let l = say(self.coalition, &[self.row], &Default::default());
        if l.is_empty() {
            self.brief.into()
        } else {
            l
        }
    }
    /// Its objective line as shown ("" when hidden).
    pub fn objective(&self) -> String {
        say(
            self.coalition,
            &[self.goal],
            &crate::owned_text::Fill::numbers(&[i32::from(self.area)]),
        )
    }
}

/// The areas' picks in the owned desk lines.
pub const CEIZAK_PICK: u8 = 3;
pub const YAHSE_PICK: u8 = 4;

use crate::inventory::Item;
use crate::soa::{CEIZAK_BATTLEGROUNDS as CEIZAK, YAHSE_HUNTING_GROUNDS as YAHSE};

/// The assignments, two per coalition (ENGINE-AUTHORED; labels and
/// objective lines are owned desk lines, by number, with the area filled).
pub const ASSIGNMENTS: [Assignment; 12] = [
    Assignment {
        id: 1,
        coalition: Coalition::Pioneers,
        row: lines::PROCURE.option(CEIZAK_PICK),
        goal: lines::PROCURE_GOAL,
        area: CEIZAK_PICK,
        detail: "Bring back 2 Dryad Roots from the treants there.",
        brief: "2 Dryad Roots",
        task: Task::Deliver {
            item: Item::DryadRoot,
            count: 2,
        },
    },
    Assignment {
        id: 2,
        coalition: Coalition::Pioneers,
        row: lines::CLEAR.option(YAHSE_PICK),
        goal: lines::CLEAR_GOAL,
        area: YAHSE_PICK,
        detail: "Clear the way by vanquishing 3 Verdant Treants.",
        brief: "3 Verdant Treants",
        task: Task::Defeat {
            zone: YAHSE,
            name: "Verdant Treant",
            count: 3,
        },
    },
    Assignment {
        id: 3,
        coalition: Coalition::Mummers,
        row: lines::BOOST.option(CEIZAK_PICK),
        goal: lines::BOOST_GOAL,
        area: CEIZAK_PICK,
        detail: "Raise their spirits with a /cheer at the Frontier Station.",
        brief: "/cheer, Frontier Station",
        task: Task::Cheer {
            zone: CEIZAK,
            waypoint: 18,
            radius: 8.,
        },
    },
    Assignment {
        id: 4,
        coalition: Coalition::Mummers,
        row: lines::BOOST.option(YAHSE_PICK),
        goal: lines::BOOST_GOAL,
        area: YAHSE_PICK,
        detail: "Raise their spirits with a /cheer at the Frontier Station.",
        brief: "/cheer, Frontier Station",
        task: Task::Cheer {
            zone: YAHSE,
            waypoint: 22,
            radius: 8.,
        },
    },
    Assignment {
        id: 5,
        coalition: Coalition::Inventors,
        row: lines::GATHER.option(CEIZAK_PICK),
        goal: lines::GATHER_GOAL,
        area: CEIZAK_PICK,
        detail: "Bring back 2 Beehive Chips.",
        brief: "2 Beehive Chips",
        task: Task::Deliver {
            item: Item::BeehiveChip,
            count: 2,
        },
    },
    Assignment {
        id: 6,
        coalition: Coalition::Inventors,
        row: lines::GATHER.option(CEIZAK_PICK),
        goal: lines::GATHER_GOAL,
        area: CEIZAK_PICK,
        detail: "Bring back 3 Insect Wings.",
        brief: "3 Insect Wings",
        task: Task::Deliver {
            item: Item::InsectWing,
            count: 3,
        },
    },
    Assignment {
        id: 7,
        coalition: Coalition::Couriers,
        row: lines::SUPPORT.option(CEIZAK_PICK),
        goal: lines::SUPPORT_GOAL,
        area: CEIZAK_PICK,
        detail: "Reach Bivouac #1.",
        brief: "Bivouac #1",
        task: Task::Reach {
            zone: CEIZAK,
            waypoint: 19,
            radius: 6.,
        },
    },
    Assignment {
        id: 8,
        coalition: Coalition::Couriers,
        row: lines::SUPPORT.option(YAHSE_PICK),
        goal: lines::SUPPORT_GOAL,
        area: YAHSE_PICK,
        detail: "Reach Bivouac #1.",
        brief: "Bivouac #1",
        task: Task::Reach {
            zone: YAHSE,
            waypoint: 23,
            radius: 6.,
        },
    },
    Assignment {
        id: 9,
        coalition: Coalition::Peacekeepers,
        row: lines::PATROL.option(CEIZAK_PICK),
        goal: lines::PATROL_GOAL,
        area: CEIZAK_PICK,
        detail: "Vanquish 3 Blanched Mandragoras.",
        brief: "3 Blanched Mandragoras",
        task: Task::Defeat {
            zone: CEIZAK,
            name: "Blanched Mandragora",
            count: 3,
        },
    },
    Assignment {
        id: 10,
        coalition: Coalition::Peacekeepers,
        row: lines::PATROL.option(YAHSE_PICK),
        goal: lines::PATROL_GOAL,
        area: YAHSE_PICK,
        detail: "Vanquish 3 Fiery Wasps.",
        brief: "3 Fiery Wasps",
        task: Task::Defeat {
            zone: YAHSE,
            name: "Fiery Wasp",
            count: 3,
        },
    },
    Assignment {
        id: 11,
        coalition: Coalition::Scouts,
        row: lines::SURVEY.option(CEIZAK_PICK),
        goal: lines::SURVEY_GOAL,
        area: CEIZAK_PICK,
        detail: "Survey an ergon locus there.",
        brief: "an ergon locus",
        task: Task::Survey { zone: CEIZAK },
    },
    Assignment {
        id: 12,
        coalition: Coalition::Scouts,
        row: lines::SURVEY.option(YAHSE_PICK),
        goal: lines::SURVEY_GOAL,
        area: YAHSE_PICK,
        detail: "Survey an ergon locus there.",
        brief: "an ergon locus",
        task: Task::Survey { zone: YAHSE },
    },
];

pub fn assignment(id: u8) -> Option<&'static Assignment> {
    ASSIGNMENTS.iter().find(|a| a.id == id)
}
pub fn assignments(c: Coalition) -> impl Iterator<Item = &'static Assignment> {
    ASSIGNMENTS.iter().filter(move |a| a.coalition == c)
}

/// The most imprimaturs held (ENGINE-AUTHORED).
pub const STOCK_MAX: u8 = 10;
/// A completed assignment's bayld and Adoulin fame (ENGINE-AUTHORED).
pub const BAYLD: u32 = 300;
pub const FAME: u16 = 75;
/// The menu rows' codes (`warp_network::Choice::Coalition`): an
/// assignment's id undertakes it; these report and cancel.
pub const REPORT: u8 = 0x40;
pub const CANCEL: u8 = 0x41;

/// The owned desk lines, by number (`crate::owned_text`): the install
/// gives their text at run time. Western and Eastern Adoulin number the
/// desk's messages alike; a desk reads its own zone's ([`say`]).
pub mod lines {
    use crate::owned_text::Line;
    /// The zone the numbers are given for (Western Adoulin).
    pub const ZONE: u16 = 256;
    /// The greeting (slot 0: the coalition's pick, [`super::Coalition::pick`],
    /// for the greeting and the coalition's name).
    pub const GREETING: Line = Line::new(ZONE, 7298, 2);
    /// Not a registered pioneer (two lines).
    pub const NOT_REGISTERED: [Line; 2] = [Line::new(ZONE, 7306, 0), Line::new(ZONE, 7307, 0)];
    pub const FIRST_VISIT: Line = Line::new(ZONE, 7309, 0);
    /// The imprimaturs explained (two lines; slot 0 of the second: the
    /// most held, [`super::STOCK_MAX`]).
    pub const SYSTEM: [Line; 2] = [Line::new(ZONE, 7315, 0), Line::new(ZONE, 7316, 1)];
    /// The first visit's stock (slot 0).
    pub const FIRST_STOCK: Line = Line::new(ZONE, 7328, 1);
    /// The desk's question (slot 0: the stock; its rows left out).
    pub const WHAT: Line = Line::new(ZONE, 7329, 2);
    /// The question's rows: report, cancel.
    pub const ROW_REPORT: Line = WHAT.option(1);
    pub const ROW_CANCEL: Line = WHAT.option(2);
    /// The report question (slot 0: the coalition's pick).
    pub const WELCOME_BACK: Line = Line::new(ZONE, 7302, 1);
    pub const OFFER: Line = Line::new(ZONE, 7338, 0);
    /// Imprimaturs used (slot 0) and the stock left (slot 1).
    pub const USED: Line = Line::new(ZONE, 7343, 3);
    pub const REWARD: Line = Line::new(ZONE, 7351, 0);
    pub const CANCELLED: Line = Line::new(ZONE, 7333, 0);
    pub const GOODBYE: Line = Line::new(ZONE, 7337, 0);
    /// The assignments' menus (a row per area, [`super::Assignment::row`])
    /// and their objectives' first lines (slot 0: the area's pick).
    pub const PROCURE: Line = Line::new(ZONE, 7354, 1);
    pub const PROCURE_GOAL: Line = Line::new(ZONE, 7356, 3).part(0);
    pub const CLEAR: Line = Line::new(ZONE, 7355, 1);
    pub const CLEAR_GOAL: Line = Line::new(ZONE, 7359, 2).part(0);
    pub const BOOST: Line = Line::new(ZONE, 7392, 1);
    pub const BOOST_GOAL: Line = Line::new(ZONE, 7398, 1).part(0);
    pub const GATHER: Line = Line::new(ZONE, 7386, 1);
    pub const GATHER_GOAL: Line = Line::new(ZONE, 7387, 2).part(0);
    pub const SUPPORT: Line = Line::new(ZONE, 7371, 1);
    pub const SUPPORT_GOAL: Line = Line::new(ZONE, 7374, 2).part(0);
    pub const PATROL: Line = Line::new(ZONE, 7363, 1);
    pub const PATROL_GOAL: Line = Line::new(ZONE, 7366, 3).part(0);
    pub const SURVEY: Line = Line::new(ZONE, 7378, 1);
    pub const SURVEY_GOAL: Line = Line::new(ZONE, 7380, 1).part(0);
    /// The assignment lines of the areas the engine offers.
    pub fn assignments() -> Vec<Line> {
        super::ASSIGNMENTS
            .iter()
            .flat_map(|a| [a.row, a.goal])
            .collect()
    }
    /// Every line above (the reference test's list).
    pub const ALL: [Line; 16] = [
        GREETING,
        NOT_REGISTERED[0],
        NOT_REGISTERED[1],
        FIRST_VISIT,
        SYSTEM[0],
        SYSTEM[1],
        FIRST_STOCK,
        WHAT,
        ROW_REPORT,
        ROW_CANCEL,
        WELCOME_BACK,
        OFFER,
        USED,
        REWARD,
        CANCELLED,
        GOODBYE,
    ];
}

/// Owned desk `lines` of coalition `c`'s desk as shown, joined ("" when the
/// install gives none of them).
pub fn say(
    c: Coalition,
    lines: &[crate::owned_text::Line],
    fill: &crate::owned_text::Fill,
) -> String {
    let at: Vec<_> = lines.iter().map(|l| l.at(c.zone())).collect();
    crate::owned_text::joined(&at, fill)
}

/// The greeting of coalition `c`'s desk.
pub fn greeting(c: Coalition) -> String {
    say(
        c,
        &[lines::GREETING],
        &crate::owned_text::Fill::numbers(&[i32::from(c.pick())]),
    )
}

/// Engine text the desk shows (ENGINE).
pub mod text {
    pub const NO_STOCK: &str = "You have no imprimaturs.";
    pub const HELD_ELSEWHERE: &str = "You already hold an assignment from the {c}.";
    pub const HELD: &str = "You already hold an assignment.";
    pub const NOT_DONE: &str = "Your assignment is not yet complete.";
    pub const NOTHING_HELD: &str = "You hold no assignment from this coalition.";
    pub const PROGRESS: &str = "Assignment: {a} ({n}/{m})";
    /// A menu row's label when the install gives none.
    pub const ROW_REPORT: &str = "Report";
    pub const ROW_CANCEL: &str = "Cancel";
}

/// The desk record (kept in `soa::Record`; its `.coalition` sidecar bytes).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Desk {
    /// The held assignment's id (0: none).
    pub held: u8,
    /// Its progress (defeats counted; for the other tasks 1 = done).
    pub progress: u8,
    /// Bit 0: the first visit's imprimaturs were given.
    pub flags: u8,
    /// Imprimaturs held.
    pub stock: u8,
}
pub const SIZE: usize = 4;
const VISITED: u8 = 1;

impl Desk {
    pub fn visited(self) -> bool {
        self.flags & VISITED != 0
    }
    pub fn held(self) -> Option<&'static Assignment> {
        assignment(self.held)
    }
    /// How many the held assignment asks (defeats; 1 for the others; a
    /// delivery is checked at the report).
    pub fn wanted(a: &Assignment) -> u8 {
        match a.task {
            Task::Defeat { count, .. } => count,
            Task::Deliver { .. } => 0,
            _ => 1,
        }
    }
    /// Whether the held objective in the field is met (a delivery's items
    /// are counted at the desk).
    pub fn done(self) -> bool {
        self.held()
            .is_some_and(|a| self.progress >= Self::wanted(a))
    }
    /// The first visit: the stock is given once.
    pub fn visit(&mut self) -> bool {
        if self.visited() {
            return false;
        }
        self.flags |= VISITED;
        self.stock = STOCK_MAX;
        true
    }
    pub fn encode(self) -> [u8; SIZE] {
        [self.held, self.progress, self.flags, self.stock]
    }
    pub fn decode(b: [u8; SIZE]) -> Result<Self, String> {
        let d = Self {
            held: b[0],
            progress: b[1],
            flags: b[2],
            stock: b[3],
        };
        d.validate()?;
        Ok(d)
    }
    pub fn validate(self) -> Result<(), String> {
        let bad = self.flags & !VISITED != 0
            || self.stock > STOCK_MAX
            || (!self.visited() && (self.stock != 0 || self.held != 0))
            || (self.held == 0 && self.progress != 0)
            || self
                .held()
                .map_or(self.held != 0, |a| self.progress > Self::wanted(a))
            || (self.held != 0 && self.stock >= STOCK_MAX);
        if bad {
            return Err("Coalition desk record out of range".into());
        }
        Ok(())
    }
}

/// Whether `p` (engine frame) stands within `radius` (horizontal) of the
/// Waypoint with unlock slot `waypoint`.
pub fn near_waypoint(zone: u16, waypoint: u8, radius: f32, p: Vec3) -> bool {
    crate::soa::waypoint(waypoint).is_some_and(|w| {
        w.zone == zone && glam::Vec2::new(p.x - w.at.x, p.z - w.at.z).length() <= radius
    })
}

/// Whether `p` stands in one of `zone`'s Ergon Locus areas.
pub fn in_locus(zone: u16, p: Vec3) -> bool {
    crate::soa::LOCUS_AREAS
        .iter()
        .any(|(z, x, zz, r)| *z == zone && glam::Vec2::new(p.x - x, p.z - zz).length() <= *r)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_desks_and_assignments_are_consistent() {
        for (i, a) in ASSIGNMENTS.iter().enumerate() {
            assert_eq!(usize::from(a.id), i + 1);
            assert!(a.id < REPORT);
            match a.task {
                Task::Reach { zone, waypoint, .. } | Task::Cheer { zone, waypoint, .. } => {
                    let w = crate::soa::waypoint(waypoint).unwrap();
                    assert_eq!(w.zone, zone, "{}", a.id);
                    assert!(!w.city());
                }
                Task::Survey { zone } => {
                    assert!(crate::soa::LOCUS_AREAS.iter().any(|l| l.0 == zone))
                }
                Task::Defeat { zone, name, count } => {
                    assert!(count > 0);
                    assert!(
                        crate::field_spawns::zone_spawns(zone).any(|s| s.name == name),
                        "{name}"
                    );
                }
                Task::Deliver { count, .. } => assert!(count > 0),
            }
        }
        for c in Coalition::ALL {
            assert_eq!(assignments(c).count(), 2);
            assert_eq!(Coalition::of_delegator(c.zone(), c.delegator()), Some(c));
            let row = crate::lsb_npcs::row(c.delegator()).unwrap();
            assert_eq!(row.name, "Task Delegator");
            assert_eq!(row.zone, c.zone());
        }
        assert_eq!(crate::soa::waypoint(18).unwrap().label, "Frontier Station");
        assert_eq!(crate::soa::waypoint(22).unwrap().label, "Frontier Station");
        assert_eq!(crate::soa::waypoint(19).unwrap().label, "Bivouac #1");
        assert_eq!(crate::soa::waypoint(23).unwrap().label, "Bivouac #1");
    }

    #[test]
    fn the_desk_shows_its_owned_lines_by_number_from_its_own_zone() {
        use crate::soa::Record;
        crate::owned_text::numbered();
        let c = Coalition::Peacekeepers;
        assert_eq!(c.zone(), 257);
        let mut r = Record::coalition_seed(0).unwrap();
        assert_eq!(r.desk_pages(c), vec!["[257:7298 1]", "[257:7338]"]);
        assert_eq!(greeting(Coalition::Mummers), "[256:7298 5]");
        // An assignment's row and objective: its type's lines, its area's
        // pick (Yahse Hunting Grounds, 4; at the Peacekeepers' desk, 257).
        let a = assignment(1).unwrap();
        assert_eq!(
            (a.label(), a.objective()),
            ("[256:7354#3]".into(), "[256:7356/0 3]".into())
        );
        let a = assignment(10).unwrap();
        assert_eq!(a.coalition, c);
        assert_eq!(a.label(), "[257:7363#4]");
        let mut log = Vec::new();
        let (pages, _) = r.desk_choose(c, 9, 0, &mut log).unwrap();
        assert_eq!(pages[1], format!("[257:7343 1,{}]", STOCK_MAX - 1));
        assert_eq!(r.desk_question(), format!("[256:7329 {}]", STOCK_MAX - 1));
        let (pages, _) = r.desk_choose(c, CANCEL, 0, &mut log).unwrap();
        assert_eq!(pages, vec!["[257:7333]"]);
        // Not yet a pioneer: two lines in one page.
        let mut fresh = Record::default();
        assert_eq!(
            fresh.desk_pages(Coalition::Pioneers),
            vec!["[256:7298]", "[256:7306] [256:7307]"]
        );
    }

    #[test]
    fn ten_assignments_open_mission_one_six_and_the_desk_rides_its_own_sidecar() {
        use crate::soa::{Event, Record};
        let mut r = Record::coalition_seed(0).unwrap();
        // The seed has visited; a fresh pioneer's first visit gives 10.
        assert_eq!(r.desk().stock, STOCK_MAX);
        assert!(!r.imprimatur_gate(crate::soa::FRONTIER_GATE));
        let mut log = Vec::new();
        let c = Coalition::Peacekeepers;
        // A delivery desk refuses another coalition's assignment.
        assert!(r.desk_blocker(c, 1, 0).is_some());
        assert!(r.desk_blocker(c, REPORT, 0).is_some());
        // The Peacekeepers' patrol of Ceizak Battlegrounds, three Blanched
        // Mandragoras.
        r.desk_choose(c, 9, 0, &mut log).unwrap();
        assert_eq!(r.desk().stock, STOCK_MAX - 1);
        assert_eq!(log, vec![Event::Undertook(9)]);
        // One held at a time, anywhere.
        assert!(r
            .desk_blocker(Coalition::Scouts, 11, 0)
            .is_some_and(|b| b.contains("Peacekeepers'")));
        assert!(r.desk_blocker(c, REPORT, 0).is_some());
        assert!(!r.desk_defeat(CEIZAK, "Fluffy Sheep", &mut log));
        assert!(!r.desk_defeat(YAHSE, "Blanched Mandragora", &mut log));
        for n in 1..=3 {
            assert!(r.desk_defeat(CEIZAK, "Blanched Mandragora", &mut log));
            assert_eq!(r.desk().progress, n);
        }
        assert!(!r.desk_defeat(CEIZAK, "Blanched Mandragora", &mut log));
        assert_eq!(log.last(), Some(&Event::Objective(9)));
        // The extension (`.missions`) does not carry the desk; its own
        // sidecar bytes do, and apply only onto a desk-less record.
        let ext = r.extension();
        assert_eq!(Record::default().extension(), None);
        let bytes = r.coalition_extension().unwrap();
        let bare = Record::adoulin_seed(crate::soa::LIFE_ON_THE_FRONTIER).unwrap();
        assert_eq!(bare.with_coalition(bytes).desk(), r.desk());
        assert_eq!(Record::default().with_coalition(bytes), Record::default());
        log.clear();
        r.desk_choose(c, REPORT, 0, &mut log).unwrap();
        assert_eq!(r.imprimaturs_spent(), 1);
        assert_eq!(r.desk().stock, STOCK_MAX);
        assert_eq!(r.desk().held, 0);
        assert!(log.contains(&Event::Bayld(BAYLD)));
        assert!(log.contains(&Event::Fame(4, FAME, FAME)));
        assert_ne!(r.extension(), ext);
        // Cancelling returns the imprimatur and spends nothing.
        r.desk_choose(Coalition::Scouts, 12, 0, &mut log).unwrap();
        r.desk_choose(Coalition::Scouts, CANCEL, 0, &mut log)
            .unwrap();
        assert_eq!((r.desk().stock, r.imprimaturs_spent()), (STOCK_MAX, 1));
        // A survey, a bivouac, a morale boost (only by /cheer), a delivery.
        r.desk_choose(Coalition::Scouts, 12, 0, &mut log).unwrap();
        let locus = crate::soa::LOCUS_AREAS[2];
        assert!(!r.desk_place(YAHSE, Vec3::new(0., 0., 0.), false, &mut log));
        assert!(r.desk_place(YAHSE, Vec3::new(locus.1, 0., locus.2), false, &mut log));
        r.desk_choose(Coalition::Scouts, REPORT, 0, &mut log)
            .unwrap();
        r.desk_choose(Coalition::Couriers, 7, 0, &mut log).unwrap();
        let bivouac = crate::soa::waypoint(19).unwrap().at;
        assert!(r.desk_place(CEIZAK, bivouac, false, &mut log));
        r.desk_choose(Coalition::Couriers, REPORT, 0, &mut log)
            .unwrap();
        r.desk_choose(Coalition::Mummers, 3, 0, &mut log).unwrap();
        let station = crate::soa::waypoint(18).unwrap().at;
        assert!(!r.desk_place(CEIZAK, station, false, &mut log));
        assert!(r.desk_place(CEIZAK, station, true, &mut log));
        r.desk_choose(Coalition::Mummers, REPORT, 0, &mut log)
            .unwrap();
        r.desk_choose(Coalition::Inventors, 5, 0, &mut log).unwrap();
        assert!(r.desk_blocker(Coalition::Inventors, REPORT, 1).is_some());
        let (_, take) = r
            .desk_choose(Coalition::Inventors, REPORT, 2, &mut log)
            .unwrap();
        assert_eq!(take, Some((Item::BeehiveChip, 2)));
        assert_eq!(r.imprimaturs_spent(), 5);
        // Five more open mission 1-6 (ten spent, fame 750: level 9) and
        // 1-8's gate with it.
        for _ in 0..5 {
            assert!(!r.imprimatur_gate(crate::soa::FRONTIER_GATE));
            r.desk_choose(Coalition::Couriers, 8, 0, &mut log).unwrap();
            assert!(r.desk_place(YAHSE, crate::soa::waypoint(23).unwrap().at, false, &mut log));
            r.desk_choose(Coalition::Couriers, REPORT, 0, &mut log)
                .unwrap();
        }
        assert_eq!((r.imprimaturs_spent(), r.fame_level()), (10, 9));
        assert!(r.imprimatur_gate(crate::soa::FRONTIER_GATE));
        assert!(r.imprimatur_gate(crate::soa::ARCIELA_GATE));
        assert_eq!(r.bayld(), crate::soa::REGISTRATION_BAYLD + 10 * BAYLD);
        let mut log = Vec::new();
        assert!(r
            .brenton(&mut log)
            .is_some_and(|s| s.event == crate::soa::BRENTON_FRONTIER));
        assert!(r.validate().is_ok());
    }

    #[test]
    fn the_desk_record_refuses_values_out_of_range() {
        let mut d = Desk::default();
        assert!(d.validate().is_ok());
        assert!(d.visit());
        assert!(!d.visit());
        assert_eq!(d.stock, STOCK_MAX);
        assert_eq!(Desk::decode(d.encode()), Ok(d));
        for bad in [
            [1, 0, 0, 0],
            [0, 1, 1, 9],
            [13, 0, 1, 9],
            [9, 4, 1, 9],
            [9, 0, 1, 10],
            [0, 0, 2, 0],
            [0, 0, 1, 11],
        ] {
            assert!(Desk::decode(bad).is_err(), "{bad:?}");
        }
        assert!(Desk::decode([9, 3, 1, 9]).is_ok());
    }
}
