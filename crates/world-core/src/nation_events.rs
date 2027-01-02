//! Gates N1/N2: Bastok and Windurst nation missions driven by the owned
//! zone event scripts. N1: rank 1 (1-1, 1-2, 1-3). N2: ranks 2 (2-1..2-3,
//! the Emissary / Three Kingdoms journeys through San d'Oria and the other
//! nation) and 3 (3-1..3-3, ending with the Jeuno embassy), every Windurst
//! gatehouse, and the key items the dialogue hands over.
//!
//! ENGINE-AUTHORED TABLE, OWNED STORY. The client's own event scripts and
//! dialogue are the story: every step names the owned event (zone, event id)
//! the engine plays through the cutscene player when the character talks to
//! the step's NPC, and the evidence column records the owned message numbers
//! that show the event is that mission's (read with the `event_survey`
//! example). What the engine authors, as the server would: which NPC starts
//! which event, the event parameters it sends (the gate-guard menu's hide
//! mask, the item a message names), how it reads the outcome (zone work
//! 0x1001 at the end), where an objective that needs a zone outside this
//! world is carried out (a stand-in area named by the owned text), the
//! defeats that stand for an owned objective, which key items a step grants
//! or takes (names from the owned dialogue), the journal/log lines and the
//! NPC placement (spawn-relative, like the other-nation givers). The route
//! of the rank-2 journeys is the player's: both nations may visit San d'Oria
//! or the other nation first, as the owned scripts and LandSandBoat's
//! `2_3_*` mission scripts have it (read as a behaviour reference; no code
//! copied). The second order's steps are a [`Fork`] of the line, counted
//! from [`FORK_STAGE`] in the same stage byte, so an older save's stage
//! keeps its meaning.
//!
//! ENGINE: the journal and log lines are the engine's own short summaries
//! of each step, written fresh in plain words; they name places, people and
//! key items but do not repeat the owned dialogue's phrasing (the owned
//! scenes show that). The mission titles are LandSandBoat's mission names
//! (`scripts/missions/bastok`, `scripts/missions/windurst`).
//!
//! A rank listed here replaces that rank's placeholder row of
//! `other-nations.txt` (giver, travel target, generic pages); the row keeps
//! the rank's reward. The save record is unchanged: `other_nations::Progress`
//! holds rank, stage and active, and for a rank of this table the stage
//! counts the steps done after acceptance (step `stage + 1` is next).
use crate::key_items::KeyItem;
use crate::other_nations::Nation;

mod extras;
#[cfg(test)]
mod route_tests;
pub mod routes;
pub use extras::{Extra, EXTRAS, TALLY};
pub use routes::EXTRA_STAGE;

/// An owned zone entity the engine places for a mission when the area's
/// population does not already hold it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Npc {
    /// Zone (area ordinal).
    pub zone: u16,
    /// Owned entity id `0x01000000 | zone << 12 | index`.
    pub id: u32,
    /// The owned entity name.
    pub name: &'static str,
    /// Engine-authored standing point (world frame), derived from the owned
    /// events: where the NPC's own script places it, or where the shots of
    /// its events point (the camera target, at the floor of the player's
    /// warp). `None`: no owned evidence, the spawn-relative ring.
    pub home: Option<[f32; 3]>,
}
impl Npc {
    const fn at(self, home: [f32; 3]) -> Self {
        Self {
            home: Some(home),
            ..self
        }
    }
}

/// Talking to `npc` plays owned event `event` of the NPC's zone.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Talk {
    pub npc: Npc,
    pub event: u16,
    /// Gate N2: this talk's own event parameters (else the step's).
    pub params: Option<[i32; 8]>,
}

/// What carries out a step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Trigger {
    /// Talking to one of these NPCs (each with its own event).
    Talk(&'static [Talk]),
    /// Arriving in this area (an objective the owned text places in a zone
    /// this world lacks, carried out in the stand-in area it names).
    Arrive(u16),
    /// Arriving in the (one) talk's area, which plays its event. Nobody
    /// stands there to speak to: the event brings its own cast.
    Scene(&'static [Talk]),
    /// Examining one of these marks: only one of them holds what the step
    /// looks for, and which one changes with the Vana'diel day.
    Examine(&'static [Npc]),
    /// Standing on a steam geyser of this area (`crate::geysers`).
    Geyser(u16),
    /// Defeating a hostile whose name contains `name` in area `zone` (an
    /// empty name: any hostile of the area).
    Defeat { zone: u16, name: &'static str },
    /// Holding one more of these items, which the monsters of area `zone`
    /// drop (LandSandBoat's drop lists). The steps of one collection follow
    /// each other, one per item; the stage says how many are held.
    Collect {
        zones: &'static [u16],
        /// Who gives them: part of the monsters' name, or a mark's.
        name: &'static str,
        items: &'static [u16],
    },
    /// Winning the mission battlefield `key` of `crate::bcnm`, entered at
    /// `entrance` (no orb is spent).
    Fight { key: &'static str, entrance: Npc },
    /// Gate N3: winning an owned battlefield formation (`battle_group`,
    /// entered at `entrance`) whose boss is `boss` in area `zone`.
    Battlefield {
        zone: u16,
        formation: u32,
        entrance: Npc,
        boss: u32,
    },
}

impl Trigger {
    /// The owned events that carry the step out.
    pub fn events(self) -> &'static [Talk] {
        match self {
            Self::Talk(talks) | Self::Scene(talks) => talks,
            _ => &[],
        }
    }
    /// Whether arriving in `zone` carries the step out.
    fn arrives(self, zone: u16) -> bool {
        match self {
            Self::Arrive(z) => z == zone,
            Self::Scene(talks) => talks.iter().any(|t| t.npc.zone == zone),
            _ => false,
        }
    }
}

/// How the engine reads an event's outcome (zone work 0x1001 at its end).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The step is done when its event is played.
    Always,
    /// Done only when 0x1001 equals the value (e.g. the mission picked).
    Equals(i32),
    /// Done unless 0x1001 equals the value (31 = declined).
    Not(i32),
}
impl Outcome {
    pub fn accepts(self, work1001: i32) -> bool {
        match self {
            Self::Always => true,
            Self::Equals(v) => work1001 == v,
            Self::Not(v) => work1001 != v,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Step {
    /// The owned mission number ("1-1").
    pub mission: &'static str,
    /// The owned mission name, from the owned mission menu text.
    pub title: &'static str,
    pub trigger: Trigger,
    /// Event parameters (zone work 0x1002..0x1009).
    pub params: [i32; 8],
    pub outcome: Outcome,
    /// Journal line while this step is next (engine-authored summary).
    pub journal: &'static str,
    /// Log line when the step is done (engine-authored).
    pub log: &'static str,
    /// Events an NPC plays while this step is next (no progress).
    pub reminders: &'static [Talk],
    /// Owned evidence: zone, event and message numbers (`zone/event`,
    /// `msgs a-b`), with a short engine-written description. The owned
    /// text itself is never quoted: read it with the `event_survey`
    /// example.
    pub evidence: &'static str,
    /// Gate N2: key items the step hands over when it is done.
    pub grant: &'static [KeyItem],
    /// Gate N2: key items the step takes back when it is done.
    pub take: &'static [KeyItem],
}

/// One nation rank's steps, in order. Step 0 accepts the rank.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line {
    pub nation: Nation,
    pub rank: u8,
    pub steps: &'static [Step],
    /// Gate N2: the engine-authored character level the rank's fights are
    /// balanced for (the walk-through fights at this level). Gate B1, after
    /// the creature melee balance: rank 1 **12** (Fetichism's lv 10 Young
    /// Quadav), rank 2 **20** (lv 8-16 Rock Lizard, Orcish Grunt, Zhuu Buxu,
    /// Tahrongi's lv 11 Canyon Rarab), rank 3 **27** (twenty lv 23 Copper
    /// Quadav in a row; lv 12 Mist Lizard); N2 had 10/30/40.
    pub level: u8,
    /// Gate N3: whether the host serves this line. A staged line (rank 5:
    /// its battlefields are not winnable at the Bastok/Windurst level cap
    /// with the engine's current boss tuning) keeps the rank on its
    /// placeholder row; its events, battlefield admission and key items are
    /// still checked (`mission_events`, and this crate's own unit tests,
    /// which serve staged lines).
    pub wired: bool,
}

impl Line {
    /// Step `i`: one of the line's own, or of its fork (from
    /// [`FORK_STAGE`]).
    pub fn step(&self, i: usize) -> Option<&'static Step> {
        if let Some(k) = i.checked_sub(EXTRA_STAGE) {
            return routes::extras(self).get(k);
        }
        match i.checked_sub(FORK_STAGE) {
            Some(k) if self.fork().is_some() => self.fork()?.steps.get(k),
            _ => self.steps.get(i),
        }
    }
    /// Every step of the line with its number: its own, its fork's and the
    /// ones added later.
    pub fn all_steps(&self) -> impl Iterator<Item = (usize, &'static Step)> {
        let fork = self.fork().map_or(&[][..], |f| f.steps);
        self.steps
            .iter()
            .enumerate()
            .chain((FORK_STAGE..).zip(fork))
            .chain((EXTRA_STAGE..).zip(routes::extras(self)))
    }
    /// The line's other order, if it has one.
    pub fn fork(&self) -> Option<&'static Fork> {
        FORKS
            .iter()
            .find(|f| f.nation == self.nation && f.rank == self.rank)
    }
}

/// The index of a fork's first step: its steps are counted from here in the
/// saved stage, clear of the line's own.
pub const FORK_STAGE: usize = 40;

/// The other order of a journey: at step `at` the player may do this fork's
/// first step instead; after its last one the line goes on at `back`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fork {
    pub nation: Nation,
    pub rank: u8,
    pub at: usize,
    pub back: usize,
    pub steps: &'static [Step],
}

const fn npc(zone: u16, index: u32, name: &'static str) -> Npc {
    Npc {
        zone,
        id: 0x0100_0000 | (zone as u32) << 12 | index,
        name,
        home: None,
    }
}
const fn talk(npc: Npc, event: u16) -> Talk {
    Talk {
        npc,
        event,
        params: None,
    }
}
const fn talk_with(npc: Npc, event: u16, params: [i32; 8]) -> Talk {
    Talk {
        npc,
        event,
        params: Some(params),
    }
}
/// An item a message names through parameter 7 (the owned item-name
/// segments of these events read slot 0x87).
const fn item(id: i32) -> [i32; 8] {
    [0, 0, 0, 0, 0, 0, 0, id]
}
const NONE: [i32; 8] = [0; 8];
const K: &[KeyItem] = &[];

// --- Bastok ----------------------------------------------------------------
/// The gate guards who assign missions (owned events 1000-1007 of each
/// zone): Bastok Mines, Markets, Port Bastok, Metalworks.
pub const RASHID: Npc = npc(234, 0x006, "Rashid");
pub const CLEADES: Npc = npc(235, 0x033, "Cleades");
pub const ARGUS: Npc = npc(236, 0x001, "Argus");
pub const MALDUC: Npc = npc(237, 0x031, "Malduc");
/// The people of the Zeruhn Mines stand where LandSandBoat's npc_list puts
/// them.
pub const MAKARIM: Npc = npc(172, 0x05d, "Makarim").at([-60.9, -8.5, -333.3]);
pub const RASMUS: Npc = npc(172, 0x056, "Rasmus").at([-11.7, 0.0, 70.8]);
pub const NAJI: Npc = npc(237, 0x02d, "Naji");
/// 237/503 and 504: Cid's own script warps him to (-12.6, 11.0, 2.4) at
/// the start (his laboratory); the shots frame him there.
pub const CID: Npc = npc(237, 0x02b, "Cid").at([-12.6, 11.0, 2.4]);
pub const AYAME: Npc = npc(237, 0x02f, "Ayame");
/// The President of Bastok in his office.
pub const KARST: Npc = npc(237, 0x02a, "Karst");
pub const IRON_EATER: Npc = npc(237, 0x030, "Iron Eater");
pub const ALOIS: Npc = npc(237, 0x01d, "Alois");
pub const LUCIUS: Npc = npc(237, 0x018, "Lucius");
pub const PIUS: Npc = npc(237, 0x01a, "Pius");
pub const GROHM: Npc = npc(237, 0x028, "Grohm");
/// The Windurst consul in the Metalworks (Windurst's rank 2).
pub const PATT_POTT: Npc = npc(237, 0x010, "Patt-Pott");
pub const DAVYAD: Npc = npc(234, 0x028, "Davyad");
/// The Bastok consul in Northern San d'Oria (231 events 536-557).
pub const HELAKU: Npc = npc(231, 0x03c, "Helaku");
/// The Windurst consul in Northern San d'Oria (231 events 546-558).
pub const KASARORO: Npc = npc(231, 0x043, "Kasaroro");
/// The monarlais in Chateau d'Oraguille: the same owned entity San
/// d'Oria's Journey Abroad uses (`nation_mission::journey::HALVER`).
pub const HALVER: Npc = npc(233, 0x007, "Halver");
/// The Bastok consul in Port Windurst and her aide (240 events 41-68).
pub const MELEK: Npc = npc(240, 0x029, "Melek");
pub const GOLD_SKULL: Npc = npc(240, 0x02a, "Gold Skull");
/// Heavens Tower's Kupipi: the area's own Kupipi (`journey::KUPIPI`,
/// 0x010f2012). The entity whose block holds her events (0x010f2013) is the
/// same woman at the same spot (`lsb_npcs::DOUBLES`).
pub const KUPIPI: Npc = npc(242, 0x012, "Kupipi");
/// The Musketeers at the Beadeaux rendezvous and in Pashhow (3-1).
pub const AYAME_BEADEAUX: Npc = npc(147, 0x1d4, "Ayame");
pub const AYAME_PASHHOW: Npc = npc(109, 0x26a, "Ayame");
/// The Ru'Lude Gardens embassies and their staff (3-3).
pub const BASTOK_EMBASSY: Npc = npc(243, 0x08b, "Door:Bastokan Emb.");
pub const GOGGEHN: Npc = npc(243, 0x003, "Goggehn");
pub const WINDURST_EMBASSY: Npc = npc(243, 0x091, "Door:Windurstian Emb.");
pub const PAKH_JATALFIH: Npc = npc(243, 0x005, "Pakh Jatalfih");
/// Lower Delkfutt's Tower: the doors behind which the ambassadors wake.
pub const ALTAIR_DOOR: Npc = npc(184, 0x11a, "Cermet Door");
pub const HEIMJI_DOOR: Npc = npc(184, 0x11c, "Cermet Door");
/// The doors of the three ambassadors of 3-3: they open with the Delkfutt key.
pub const DELKFUTT_DOORS: [u32; 3] = [AMBASSADOR_DOOR.id, ALTAIR_DOOR.id, HEIMJI_DOOR.id];
/// What such a door says without the key: LandSandBoat's number of the line in
/// the area's dialogue and the line it quotes there
/// (`THE_DOOR_IS_FIRMLY_SHUT_OPEN_KEY`), to find it on any install.
pub const DELKFUTT_SHUT: (u32, &str) = (
    159,
    "The door is firmly shut. You might be able to open it if you had the key.",
);
const fn guards(event: u16) -> [Talk; 4] {
    [
        talk(RASHID, event),
        talk(CLEADES, event),
        talk(ARGUS, event),
        talk(MALDUC, event),
    ]
}
const BASTOK_FIRST: [Talk; 4] = guards(1000);
const BASTOK_MENU: [Talk; 4] = guards(1001);
const BASTOK_BUSY: [Talk; 4] = guards(1002);
const BASTOK_RANK_UP: [Talk; 4] = guards(1004);
/// Option 31 ("None.") always shows; the menu shows option `m` and hides
/// the rest (hide mask in parameter 0, SPEC-events op 0x24 W@5).
const fn menu(m: u32) -> [i32; 8] {
    [!((1u32 << m) | (1 << 31)) as i32, 0, 0, 0, 0, 0, 0, 0]
}
/// [`menu`] with the item the briefing names in parameter 7.
const fn menu_item(m: u32, id: i32) -> [i32; 8] {
    let mut p = menu(m);
    p[7] = id;
    p
}
/// Owned item ids these events' messages name (parameter 7).
pub const FADED_CRYSTAL: i32 = 613;
pub const LIZARD_EGG: i32 = 4362;
pub const GLOCOLITE: i32 = 563;

/// Fetichism's four parts (LandSandBoat items 606-609: head, torso, arms and
/// legs), dropped by the Quadav of the Palborough Mines.
const FETICH: Trigger = Trigger::Collect {
    zones: &[143],
    name: "Quadav",
    items: &[606, 607, 608, 609],
};
const BASTOK_1: [Step; 13] = [
    Step {
        mission: "1-1",
        title: "The Zeruhn Report",
        trigger: Trigger::Talk(&BASTOK_FIRST),
        params: NONE,
        outcome: Outcome::Equals(0),
        journal: "Speak to a mission gate guard (Rashid, Cleades, Argus or Malduc).",
        log: "Mission accepted: The Zeruhn Report.",
        reminders: &[],
        evidence: "235/1000 (also 234, 236, 237): msgs 6505-6513; 0x1001 = 0 on the yes answer",
        grant: K,
        take: K,
    },
    Step {
        mission: "1-1",
        title: "The Zeruhn Report",
        trigger: Trigger::Talk(&[talk(MAKARIM, 121)]),
        params: NONE,
        outcome: Outcome::Always,
        journal: "Collect the report from Makarim in the Zeruhn Mines.",
        log: "Obtained key item: Zeruhn Report.",
        reminders: &[talk(RASMUS, 120)],
        evidence: "172/121 msgs 7314-7315; 172/120 msg 7313 (Rasmus points to Makarim)",
        grant: &[KeyItem::ZeruhnReport],
        take: K,
    },
    Step {
        mission: "1-1",
        title: "The Zeruhn Report",
        trigger: Trigger::Talk(&[talk(NAJI, 710)]),
        params: NONE,
        outcome: Outcome::Always,
        journal: "Give the Zeruhn Report to Naji at the President's Office in the Metalworks.",
        log: "Mission complete: The Zeruhn Report.",
        reminders: &[talk(MAKARIM, 121)],
        evidence: "237/710 (player block; Naji, Lucius) msgs 7515-7529",
        grant: K,
        take: &[KeyItem::ZeruhnReport],
    },
    Step {
        mission: "1-2",
        title: "A Geological Survey",
        trigger: Trigger::Talk(&BASTOK_MENU),
        params: menu(1),
        outcome: Outcome::Equals(1),
        journal: "Ask a gate guard for your next mission.",
        log: "Mission accepted: A Geological Survey.",
        reminders: &[],
        evidence: "235/1001 msg 6504 option 1; msgs 6514-6516; 0x1001 = picked option",
        grant: K,
        take: K,
    },
    Step {
        mission: "1-2",
        title: "A Geological Survey",
        trigger: Trigger::Talk(&[talk(CID, 503)]),
        params: NONE,
        outcome: Outcome::Always,
        journal: "See Chief Engineer Cid upstairs in the Metalworks.",
        log: "Take the device to the Dangruf Wadi.",
        reminders: &BASTOK_BUSY,
        evidence: "237/503 (player block; Cid, Raibaht) msgs 7530-7543",
        grant: &[KeyItem::BlueAcidityTester],
        take: K,
    },
    Step {
        mission: "1-2",
        title: "A Geological Survey",
        trigger: Trigger::Geyser(191),
        params: NONE,
        outcome: Outcome::Always,
        journal: "Take Cid's device to the wadi near South Gustaberg and find where it changes color.",
        log: "Cid's device reacts: the reading is taken.",
        reminders: &[talk(CID, 502)],
        evidence: "237/503 msg 7540 (zone 191); 191/10-12 (LandSandBoat: a geyser turns the device); 237/504 msg 7544",
        grant: &[KeyItem::RedAcidityTester],
        take: &[KeyItem::BlueAcidityTester],
    },
    Step {
        mission: "1-2",
        title: "A Geological Survey",
        trigger: Trigger::Talk(&[talk(CID, 504)]),
        params: NONE,
        outcome: Outcome::Always,
        journal: "Return to Cid in the Metalworks with the device.",
        log: "Mission complete: A Geological Survey.",
        reminders: &BASTOK_BUSY,
        evidence: "237/504 (player block; Cid, Volker) msgs 7544-7558",
        grant: K,
        take: &[KeyItem::RedAcidityTester],
    },
    Step {
        mission: "1-3",
        title: "Fetichism",
        trigger: Trigger::Talk(&BASTOK_MENU),
        params: menu(2),
        outcome: Outcome::Equals(2),
        journal: "Ask a gate guard for your next mission.",
        log: "Mission accepted: Fetichism.",
        reminders: &[],
        evidence: "235/1001 msg 6504 option 2; msgs 6517-6519 (items 606-609)",
        grant: K,
        take: K,
    },
    Step {
        mission: "1-3",
        title: "Fetichism",
        trigger: FETICH,
        params: NONE,
        outcome: Outcome::Always,
        journal: "Collect the head, torso, arms and legs of a fetich from the Quadav of the Palborough Mines (0 of 4 held).",
        log: "You hold 1 of the fetich's 4 parts.",
        reminders: &BASTOK_BUSY,
        evidence: "235/1001 msgs 6517-6518 (Palborough Mines, Quadav, items 606-609); LandSandBoat's drop lists give them to the Quadav",
        grant: K,
        take: K,
    },
    Step {
        mission: "1-3",
        title: "Fetichism",
        trigger: FETICH,
        params: NONE,
        outcome: Outcome::Always,
        journal: "Collect the head, torso, arms and legs of a fetich from the Quadav of the Palborough Mines (1 of 4 held).",
        log: "You hold 2 of the fetich's 4 parts.",
        reminders: &BASTOK_BUSY,
        evidence: "235/1001 msgs 6517-6518 (Palborough Mines, Quadav, items 606-609); LandSandBoat's drop lists give them to the Quadav",
        grant: K,
        take: K,
    },
    Step {
        mission: "1-3",
        title: "Fetichism",
        trigger: FETICH,
        params: NONE,
        outcome: Outcome::Always,
        journal: "Collect the head, torso, arms and legs of a fetich from the Quadav of the Palborough Mines (2 of 4 held).",
        log: "You hold 3 of the fetich's 4 parts.",
        reminders: &BASTOK_BUSY,
        evidence: "235/1001 msgs 6517-6518 (Palborough Mines, Quadav, items 606-609); LandSandBoat's drop lists give them to the Quadav",
        grant: K,
        take: K,
    },
    Step {
        mission: "1-3",
        title: "Fetichism",
        trigger: FETICH,
        params: NONE,
        outcome: Outcome::Always,
        journal: "Collect the head, torso, arms and legs of a fetich from the Quadav of the Palborough Mines (3 of 4 held).",
        log: "You hold 4 of the fetich's 4 parts.",
        reminders: &BASTOK_BUSY,
        evidence: "235/1001 msgs 6517-6518 (Palborough Mines, Quadav, items 606-609); LandSandBoat's drop lists give them to the Quadav",
        grant: K,
        take: K,
    },
    Step {
        mission: "1-3",
        title: "Fetichism",
        trigger: Trigger::Talk(&BASTOK_RANK_UP),
        params: NONE,
        outcome: Outcome::Always,
        journal: "Present the fetich's head, torso, arms and legs to a gate guard.",
        log: "Mission complete: Fetichism. You are now Bastok rank 2.",
        reminders: &[],
        evidence: "235/1004 (also 234, 236, 237) msgs 6520-6527",
        grant: K,
        take: K,
    },
];

/// Gate N2: Bastok rank 2 (2-1 The Crystal Line, 2-2 Wading Beasts, 2-3
/// The Emissary through San d'Oria first, then Windurst).
const BASTOK_2: [Step; 20] = [
    Step {
        mission: "2-1",
        title: "The Crystal Line",
        trigger: Trigger::Talk(&BASTOK_MENU),
        params: menu(3),
        outcome: Outcome::Equals(3),
        journal: "Ask a gate guard for your next mission.",
        log: "Mission accepted: The Crystal Line.",
        reminders: &[],
        evidence: "235/1001 (also 234, 236, 237) msg 6504 option 3; msgs 6528-6532; 0x1001 = 3",
        grant: K,
        take: K,
    },
    Step {
        mission: "2-1",
        title: "The Crystal Line",
        trigger: Trigger::Talk(&[talk(CID, 505)]),
        params: NONE,
        outcome: Outcome::Always,
        journal: "See Cid in the Metalworks about the Crag of Dem.",
        log: "Cid wants a crystal emptied at the Crag of Dem's Telepoint.",
        reminders: &BASTOK_BUSY,
        evidence: "237/505 msgs 7559-7566",
        grant: K,
        take: K,
    },
    Step {
        mission: "2-1",
        title: "The Crystal Line",
        trigger: Trigger::Collect {
            zones: &[108, 102, 117],
            name: "Telepoint",
            items: &[FADED_CRYSTAL as u16],
        },
        params: NONE,
        outcome: Outcome::Always,
        journal: "Trade a crystal to the Telepoint at the Crag of Dem (Konschtat Highlands), Holla (La Theine Plateau) or Mea (Tahrongi Canyon) for a faded crystal.",
        log: "The Telepoint empties your crystal, leaving a faded crystal.",
        reminders: &[talk(CID, 502)],
        evidence: "237/505 msgs 7564-7566 (the Telepoint trade); LandSandBoat: any of the three crags' Telepoints turns a crystal into item 613",
        grant: K,
        take: K,
    },
    Step {
        mission: "2-1",
        title: "The Crystal Line",
        trigger: Trigger::Talk(&[talk_with(CID, 506, item(FADED_CRYSTAL))]),
        params: NONE,
        outcome: Outcome::Always,
        journal: "Bring the faded crystal back to Cid.",
        log: "Obtained key item: Crystal Line Report.",
        reminders: &BASTOK_BUSY,
        evidence: "237/506 msgs 7567-7574 (item 613)",
        grant: &[KeyItem::CrystalLineReport],
        take: K,
    },
    Step {
        mission: "2-1",
        title: "The Crystal Line",
        trigger: Trigger::Talk(&[talk(AYAME, 712)]),
        params: NONE,
        outcome: Outcome::Always,
        journal: "Deliver Cid's report to a Mythril Musketeer by the President's Office (Ayame).",
        log: "Mission complete: The Crystal Line.",
        reminders: &[talk(NAJI, 711)],
        evidence: "237/712 msgs 7579-7587; 237/711 msgs 7575-7578",
        grant: K,
        take: &[KeyItem::CrystalLineReport],
    },
    Step {
        mission: "2-2",
        title: "Wading Beasts",
        trigger: Trigger::Talk(&BASTOK_MENU),
        params: menu_item(4, LIZARD_EGG),
        outcome: Outcome::Equals(4),
        journal: "Ask a gate guard for your next mission.",
        log: "Mission accepted: Wading Beasts.",
        reminders: &[],
        evidence: "235/1001 msg 6504 option 4; msgs 6533-6534 (the item: parameter 7; for Senator Alois); 0x1001 = 4",
        grant: K,
        take: K,
    },
    Step {
        mission: "2-2",
        title: "Wading Beasts",
        trigger: Trigger::Collect {
            zones: &[191],
            name: "Lizard",
            items: &[LIZARD_EGG as u16],
        },
        params: NONE,
        outcome: Outcome::Always,
        journal: "Get a lizard egg: any will do, from the lizards of the Dangruf Wadi or elsewhere.",
        log: "You find a lizard egg.",
        reminders: &BASTOK_BUSY,
        evidence: "item 4362 (235/1001 msg 8161); LandSandBoat: any Lizard Egg traded to Alois, its drop lists give them to lizards (the Dangruf Wadi's, zone 191, among them)",
        grant: K,
        take: K,
    },
    Step {
        mission: "2-2",
        title: "Wading Beasts",
        trigger: Trigger::Talk(&[talk_with(ALOIS, 372, item(LIZARD_EGG))]),
        params: NONE,
        outcome: Outcome::Always,
        journal: "Take the lizard egg to Senator Alois (President's Office).",
        log: "Mission complete: Wading Beasts.",
        reminders: &BASTOK_BUSY,
        evidence: "237/372 (player block; Alois, Iron Eater) msgs 7588-7601",
        grant: K,
        take: K,
    },
    Step {
        mission: "2-3",
        title: "The Emissary",
        trigger: Trigger::Talk(&BASTOK_MENU),
        params: menu(5),
        outcome: Outcome::Equals(5),
        journal: "Ask a gate guard for your next mission.",
        log: "Mission accepted: The Emissary.",
        reminders: &[],
        evidence: "235/1001 msg 6504 option 5; msgs 6535-6536; 0x1001 = 5",
        grant: K,
        take: K,
    },
    Step {
        mission: "2-3",
        title: "The Emissary",
        trigger: Trigger::Talk(&[talk(NAJI, 713)]),
        params: NONE,
        outcome: Outcome::Always,
        journal: "Speak to Naji at the President's Office.",
        log: "Obtained key item: Letter of Introduction.",
        reminders: &BASTOK_BUSY,
        evidence: "237/713 (player block; Lucius, Karst, Naji) msgs 7602-7636",
        grant: &[KeyItem::LetterOfIntroduction],
        take: K,
    },
    Step {
        mission: "2-3",
        title: "The Emissary",
        trigger: Trigger::Talk(&[talk(HELAKU, 536)]),
        params: NONE,
        outcome: Outcome::Always,
        journal: "Choose which nation to visit first: present the letter at the Consulate of Bastok to Consul Helaku in Northern San d'Oria, or to Consul Melek in Port Windurst.",
        log: "Helaku sends you to Monarlais Halver for your orders.",
        reminders: &[talk(NAJI, 713)],
        evidence: "231/536 msgs 11365-11393",
        grant: K,
        take: K,
    },
    Step {
        mission: "2-3",
        title: "The Emissary",
        trigger: Trigger::Talk(&[talk(HALVER, 501)]),
        params: NONE,
        outcome: Outcome::Always,
        journal: "Speak to Monarlais Halver in Chateau d'Oraguille.",
        log: "Halver's orders: defeat the Orc leader at the Ghelsba highland camp.",
        reminders: &[talk(HELAKU, 541)],
        evidence: "233/501 msgs 7048-7058",
        grant: K,
        take: K,
    },
    Step {
        mission: "2-3",
        title: "The Emissary",
        trigger: Trigger::Defeat {
            zone: 140,
            name: "Warchief Vatgit",
        },
        params: NONE,
        outcome: Outcome::Always,
        journal: "Defeat Warchief Vatgit, the Orc camp head in Ghelsba Outpost.",
        log: "The highland encampment's Orcs fall back.",
        reminders: &[talk(HELAKU, 542)],
        evidence: "233/501 msg 7056; Warchief Vatgit is LandSandBoat's notorious monster of Ghelsba Outpost (140, content/npc/field-spawns.tsv), whom its mission script counts",
        grant: K,
        take: K,
    },
    Step {
        mission: "2-3",
        title: "The Emissary",
        trigger: Trigger::Talk(&[talk(HELAKU, 543)]),
        params: NONE,
        outcome: Outcome::Always,
        journal: "Report back to Consul Helaku in Northern San d'Oria.",
        log: "San d'Oria will vouch for you; Windurst is next.",
        reminders: &[],
        evidence: "231/543 msgs 11396-11401",
        grant: K,
        take: K,
    },
    Step {
        mission: "2-3",
        title: "The Emissary",
        trigger: Trigger::Talk(&[talk(MELEK, 61)]),
        params: NONE,
        outcome: Outcome::Always,
        journal: "Present the letter at the Consulate of Bastok in Port Windurst (Consul Melek).",
        log: "Melek and Gold Skull brief you: get a key in Heavens Tower, then defeat the beast in Giddeus.",
        reminders: &[],
        evidence: "240/61 (Melek, Gold Skull) msgs 3267-3278",
        grant: K,
        take: K,
    },
    Step {
        mission: "2-3",
        title: "The Emissary",
        trigger: Trigger::Talk(&[talk(KUPIPI, 242)]),
        params: NONE,
        outcome: Outcome::Always,
        journal: "Get the Giddeus key from Kupipi in Heavens Tower.",
        log: "Kupipi gives you the key for the inner part of Giddeus.",
        reminders: &[talk(GOLD_SKULL, 62), talk(MELEK, 64)],
        evidence: "242/242 msgs 536-540; 240/62 msg 3279 (Gold Skull)",
        grant: K,
        take: K,
    },
    Step {
        mission: "2-3",
        title: "The Emissary",
        trigger: Trigger::Battlefield {
            zone: 146,
            formation: 3,
            entrance: BALGA_CIRCLE,
            boss: 0x0109_2001,
        },
        params: NONE,
        outcome: Outcome::Always,
        journal: "Go through Giddeus to Balga's Dais and defeat the Black Dragon at the Burning Circle.",
        log: "The Black Dragon of Balga's Dais is defeated.",
        reminders: &[
            talk(KUPIPI, 243),
            talk(GOLD_SKULL, 62),
        ],
        evidence: "240/61 msgs 3271-3273; LandSandBoat's Balga's Dais rank 2 mission battlefield, the one San d'Oria's Journey Abroad enters too (formation 3)",
        grant: K,
        take: K,
    },
    Step {
        mission: "2-3",
        title: "The Emissary",
        trigger: Trigger::Talk(&[talk(KUPIPI, 244)]),
        params: NONE,
        outcome: Outcome::Always,
        journal: "Return to Kupipi in Heavens Tower.",
        log: "Kupipi praises you and sends you back to Melek.",
        reminders: &[],
        evidence: "242/244 msgs 542-545",
        grant: K,
        take: K,
    },
    Step {
        mission: "2-3",
        title: "The Emissary",
        trigger: Trigger::Talk(&[talk(MELEK, 66)]),
        params: NONE,
        outcome: Outcome::Always,
        journal: "Report your success to Consul Melek in Port Windurst.",
        log: "Obtained key item: Kindred Report.",
        reminders: &[talk(KUPIPI, 245)],
        evidence: "240/66 msgs 3285-3288",
        grant: &[KeyItem::KindredReport],
        take: K,
    },
    Step {
        mission: "2-3",
        title: "The Emissary",
        trigger: Trigger::Talk(&[talk(NAJI, 714)]),
        params: NONE,
        outcome: Outcome::Always,
        journal: "Deliver the report to Naji at the President's Office in Bastok.",
        log: "Mission complete: The Emissary. You are now Bastok rank 3.",
        reminders: &[talk(MELEK, 67)],
        evidence: "237/714 (player block; Naji, Karst, Lucius) msgs 7637-7657",
        grant: K,
        take: &[KeyItem::LetterOfIntroduction, KeyItem::KindredReport],
    },
];

/// Aides of the Bastok consulates (240 events 51-70, 231 event 538).
pub const ADA: Npc = npc(240, 0x02b, "Ada");
pub const JOSEF: Npc = npc(240, 0x02c, "Josef");
pub const SHAKIR: Npc = npc(231, 0x03d, "Shakir");
/// The Yagudo of Giddeus who receives the offerings (145 events 40-44).
pub const UU_ZHOUMO: Npc = npc(145, 0x1c7, "Uu Zhoumo");
/// The Burning Circles of the rank 2 mission battlefields.
pub const HORLAIS_CIRCLE: Npc = npc(139, 0x223, "Burning Circle");
pub const WAUGHROON_CIRCLE: Npc = npc(144, 0x2db, "Burning Circle");
pub const BALGA_CIRCLE: Npc = npc(146, 0x241, "Burning Circle");
/// The three crags' Telepoints (Dem, Holla, Mea): the owned rows of the
/// name, at LandSandBoat's npc_list spots (y negated).
pub const TELEPOINTS: [Npc; 3] = [
    npc(108, 0x229, "Telepoint").at([220., -19.104, 300.]),
    npc(102, 0x261, "Telepoint").at([420., -19.104, 20.]),
    npc(117, 0x250, "Telepoint").at([100., -35.15, 340.]),
];
/// The normal crystals a Telepoint empties, Fire to Dark.
pub const CRYSTALS: [u16; 8] = [4096, 4097, 4098, 4099, 4100, 4101, 4102, 4103];
const ASPIR_KNIFE: u16 = 16509;
const MYTHRIL_SAND: u16 = 599;
const PICKAXE: u16 = 605;
/// 242/239 names the visitor's nation through parameter 3 (1 = Bastok).
const BASTOK_NATION: [i32; 8] = [0, 0, 0, 1, 0, 0, 0, 0];
/// Horlais Peak's rank 2 mission battlefield (`content/lsb/bcnm.tsv`).
pub const HORLAIS_KEY: &str = "rank-2-final-mission";
/// Bastok 7-2's battlefield of the Waughroon Shrine (`crate::bcnm`).
pub const ON_MY_WAY_KEY: &str = "on-my-way";
const ON_MY_WAY_FIGHT: Trigger = Trigger::Fight {
    key: ON_MY_WAY_KEY,
    entrance: WAUGHROON_CIRCLE,
};
const HORLAIS_FIGHT: Trigger = Trigger::Fight {
    key: HORLAIS_KEY,
    entrance: HORLAIS_CIRCLE,
};

/// Bastok 2-3 with Windurst first (LandSandBoat's 2_3_2 and 2_3_3). The Sword
/// Offering, the Dull Sword and the Kindred Crest are the stage alone, as the
/// Giddeus key is: the key item record has two codes left.
const BASTOK_2_WINDURST_FIRST: [Step; 11] = [
    Step {
        mission: "2-3",
        title: "The Emissary",
        trigger: Trigger::Talk(&[talk(MELEK, 48)]),
        params: NONE,
        outcome: Outcome::Always,
        journal: "Present the letter at the Consulate of Bastok in Port Windurst (Consul Melek).",
        log: "Melek sends you to Heavens Tower.",
        reminders: &[],
        evidence: "240/48; LandSandBoat's 2_3_0 The Emissary",
        grant: K,
        take: K,
    },
    Step {
        mission: "2-3",
        title: "The Emissary",
        trigger: Trigger::Talk(&[
            talk_with(KUPIPI, 239, BASTOK_NATION),
        ]),
        params: NONE,
        outcome: Outcome::Always,
        journal: "Speak to Kupipi in Heavens Tower.",
        log: "Kupipi gives you the Sword Offering for Gold Skull.",
        reminders: &[talk(MELEK, 49), talk(GOLD_SKULL, 50), talk(ADA, 51), talk(JOSEF, 52)],
        evidence: "242/239 (parameter 3: the visitor's nation); LandSandBoat's 2_3_2",
        grant: K,
        take: K,
    },
    Step {
        mission: "2-3",
        title: "The Emissary",
        trigger: Trigger::Talk(&[talk(GOLD_SKULL, 53)]),
        params: NONE,
        outcome: Outcome::Always,
        journal: "Show the Sword Offering to Gold Skull at the consulate in Port Windurst.",
        log: "Gold Skull swaps the Sword Offering for a Dull Sword.",
        reminders: &[talk(MELEK, 49), talk(ADA, 51), talk(JOSEF, 52)],
        evidence: "240/53; LandSandBoat's 2_3_2",
        grant: K,
        take: K,
    },
    Step {
        mission: "2-3",
        title: "The Emissary",
        trigger: Trigger::Talk(&[talk(UU_ZHOUMO, 40)]),
        params: NONE,
        outcome: Outcome::Always,
        journal: "Deliver the sword to Uu Zhoumo in Giddeus.",
        log: "Uu Zhoumo refuses the sword and wants an Aspir Knife.",
        reminders: &[talk(GOLD_SKULL, 54), talk(MELEK, 49), talk(ADA, 51), talk(JOSEF, 52)],
        evidence: "145/40; LandSandBoat's 2_3_2",
        grant: K,
        take: K,
    },
    Step {
        mission: "2-3",
        title: "The Emissary",
        trigger: Trigger::Collect {
            zones: &[145],
            name: "Eyy Mon",
            items: &[ASPIR_KNIFE],
        },
        params: NONE,
        outcome: Outcome::Always,
        journal: "Get an Aspir Knife: Eyy Mon the Ironbreaker of Giddeus carries one.",
        log: "You hold an Aspir Knife.",
        reminders: &[talk(UU_ZHOUMO, 43), talk(KUPIPI, 240), talk(GOLD_SKULL, 54), talk(MELEK, 49)],
        evidence: "145/40 and 145/43; item 16509 (LandSandBoat's drop list gives it to Eyy Mon the Ironbreaker)",
        grant: K,
        take: K,
    },
    Step {
        mission: "2-3",
        title: "The Emissary",
        trigger: Trigger::Talk(&[talk(UU_ZHOUMO, 41)]),
        params: NONE,
        outcome: Outcome::Always,
        journal: "Trade the Aspir Knife to Uu Zhoumo in Giddeus.",
        log: "Uu Zhoumo takes the knife and the Dull Sword.",
        reminders: &[talk(KUPIPI, 240), talk(GOLD_SKULL, 54), talk(MELEK, 49)],
        evidence: "145/41; LandSandBoat's 2_3_2",
        grant: K,
        take: K,
    },
    Step {
        mission: "2-3",
        title: "The Emissary",
        trigger: Trigger::Talk(&[talk(MELEK, 55)]),
        params: NONE,
        outcome: Outcome::Always,
        journal: "Report to Consul Melek in Port Windurst.",
        log: "Windurst will vouch for you; San d'Oria is next.",
        reminders: &[talk(UU_ZHOUMO, 44), talk(KUPIPI, 241), talk(GOLD_SKULL, 54)],
        evidence: "240/55; LandSandBoat's 2_3_2",
        grant: K,
        take: K,
    },
    Step {
        mission: "2-3",
        title: "The Emissary",
        trigger: Trigger::Talk(&[talk(HELAKU, 537)]),
        params: NONE,
        outcome: Outcome::Always,
        journal: "Present the letter at the Consulate of Bastok in Northern San d'Oria (Consul Helaku).",
        log: "Helaku sends you to Monarlais Halver for your orders.",
        reminders: &[talk(MELEK, 56), talk(GOLD_SKULL, 57), talk(ADA, 58), talk(JOSEF, 59)],
        evidence: "231/537; LandSandBoat's 2_3_0",
        grant: K,
        take: K,
    },
    Step {
        mission: "2-3",
        title: "The Emissary",
        trigger: Trigger::Talk(&[talk(HALVER, 503)]),
        params: NONE,
        outcome: Outcome::Always,
        journal: "Speak to Monarlais Halver in Chateau d'Oraguille.",
        log: "Halver's orders: defeat the dragon of Horlais Peak.",
        reminders: &[talk(SHAKIR, 538)],
        evidence: "233/503; LandSandBoat's 2_3_3",
        grant: K,
        take: K,
    },
    Step {
        mission: "2-3",
        title: "The Emissary",
        trigger: HORLAIS_FIGHT,
        params: NONE,
        outcome: Outcome::Always,
        journal: "Go through Yughott Grotto to Horlais Peak and defeat the Dread Dragon at the Burning Circle.",
        log: "The Dread Dragon falls; you take the Kindred Crest.",
        reminders: &[talk(SHAKIR, 538)],
        evidence: "LandSandBoat's Horlais Peak rank 2 mission battlefield and 2_3_3",
        grant: K,
        take: K,
    },
    Step {
        mission: "2-3",
        title: "The Emissary",
        trigger: Trigger::Talk(&[talk(HELAKU, 545)]),
        params: NONE,
        outcome: Outcome::Always,
        journal: "Report back to Consul Helaku in Northern San d'Oria.",
        log: "Obtained key item: Kindred Report.",
        reminders: &[talk(SHAKIR, 538)],
        evidence: "231/545; LandSandBoat's 2_3_3",
        grant: &[KeyItem::KindredReport],
        take: K,
    },
];
/// Windurst 2-3 with Bastok first (LandSandBoat's 2_3_2 and 2_3_3).
const WINDURST_2_BASTOK_FIRST: [Step; 9] = [
    Step {
        mission: "2-3",
        title: "The Three Kingdoms",
        trigger: Trigger::Talk(&[talk(PATT_POTT, 254)]),
        params: NONE,
        outcome: Outcome::Always,
        journal: "Present the letter at the Consulate of Windurst in the Metalworks (Consul Patt-Pott).",
        log: "Patt-Pott sends you to Sir Pius.",
        reminders: &[],
        evidence: "237/254; LandSandBoat's 2_3_0 The Three Kingdoms",
        grant: K,
        take: K,
    },
    Step {
        mission: "2-3",
        title: "The Three Kingdoms",
        trigger: Trigger::Talk(&[talk(PIUS, 355)]),
        params: [1, 0, 0, 0, 0, 0, 0, 0],
        outcome: Outcome::Always,
        journal: "See Sir Pius at the Department of Industry in the Metalworks.",
        log: "Pius sends you to Grohm at the Craftsmen's Eatery.",
        reminders: &[],
        evidence: "237/355 (parameter 0 = 1); LandSandBoat's 2_3_2",
        grant: K,
        take: K,
    },
    Step {
        mission: "2-3",
        title: "The Three Kingdoms",
        trigger: Trigger::Talk(&[talk(GROHM, 423)]),
        params: NONE,
        outcome: Outcome::Always,
        journal: "Ask Grohm in the Metalworks about the mythril of the Palborough Mines.",
        log: "Grohm gives you pickaxes to mine with.",
        reminders: &[],
        evidence: "237/423; LandSandBoat's 2_3_2 (five pickaxes)",
        grant: K,
        take: K,
    },
    Step {
        mission: "2-3",
        title: "The Three Kingdoms",
        trigger: Trigger::Collect {
            zones: &[143],
            name: "Mythril Seam",
            items: &[MYTHRIL_SAND],
        },
        params: NONE,
        outcome: Outcome::Always,
        journal: "Get Mythril Sand in the Palborough Mines: a Pickaxe at the Mythril Seam gives Mine Gravel; put it in the Refiner Lid and pull the upper, then the lower Refiner Lever.",
        log: "You hold Mythril Sand.",
        reminders: &[talk(GROHM, 424)],
        evidence: "237/423 and 237/424; item 599; LandSandBoat's Palborough Mines refinery",
        grant: K,
        take: K,
    },
    Step {
        mission: "2-3",
        title: "The Three Kingdoms",
        trigger: Trigger::Talk(&[talk(PATT_POTT, 255)]),
        params: NONE,
        outcome: Outcome::Always,
        journal: "Trade the Mythril Sand to Consul Patt-Pott in the Metalworks.",
        log: "Bastok will vouch for you; San d'Oria is next.",
        reminders: &[talk(GROHM, 422)],
        evidence: "237/255; LandSandBoat's 2_3_2",
        grant: K,
        take: K,
    },
    Step {
        mission: "2-3",
        title: "The Three Kingdoms",
        trigger: Trigger::Talk(&[talk(KASARORO, 547)]),
        params: NONE,
        outcome: Outcome::Always,
        journal: "Present the letter at the Consulate of Windurst in Northern San d'Oria (Consul Kasaroro).",
        log: "Kasaroro sends you to Monarlais Halver for official orders.",
        reminders: &[],
        evidence: "231/547; LandSandBoat's 2_3_0",
        grant: K,
        take: K,
    },
    Step {
        mission: "2-3",
        title: "The Three Kingdoms",
        trigger: Trigger::Talk(&[talk(HALVER, 504)]),
        params: NONE,
        outcome: Outcome::Always,
        journal: "Speak to Monarlais Halver in Chateau d'Oraguille.",
        log: "Halver's orders: defeat the dragon of Horlais Peak.",
        reminders: &[],
        evidence: "233/504; LandSandBoat's 2_3_3",
        grant: K,
        take: K,
    },
    Step {
        mission: "2-3",
        title: "The Three Kingdoms",
        trigger: HORLAIS_FIGHT,
        params: NONE,
        outcome: Outcome::Always,
        journal: "Go through Yughott Grotto to Horlais Peak and defeat the Dread Dragon at the Burning Circle.",
        log: "The Dread Dragon falls; you take the Kindred Crest.",
        reminders: &[],
        evidence: "LandSandBoat's Horlais Peak rank 2 mission battlefield and 2_3_3",
        grant: K,
        take: K,
    },
    Step {
        mission: "2-3",
        title: "The Three Kingdoms",
        trigger: Trigger::Talk(&[talk(KASARORO, 551)]),
        params: NONE,
        outcome: Outcome::Always,
        journal: "Report back to Consul Kasaroro in Northern San d'Oria.",
        log: "Kasaroro clears you to go home to Windurst.",
        reminders: &[],
        evidence: "231/551; LandSandBoat's 2_3_3",
        grant: K,
        take: K,
    },
];
/// The lines with two orders.
pub const FORKS: [Fork; 2] = [
    Fork {
        nation: Nation::Bastok,
        rank: 2,
        at: 10,
        back: 19,
        steps: &BASTOK_2_WINDURST_FIRST,
    },
    Fork {
        nation: Nation::Windurst,
        rank: 2,
        at: 17,
        back: 26,
        steps: &WINDURST_2_BASTOK_FIRST,
    },
];

/// The items a step hands over with its event, item and count (LandSandBoat's
/// mission scripts): Cid's crystal (2-1, one of eight by `roll`) and Grohm's
/// pickaxes.
pub fn gifts(nation: Nation, rank: u8, step: u8, roll: u64) -> Option<(u16, u16)> {
    match (nation, rank, step) {
        (Nation::Bastok, 2, 1) => Some((CRYSTALS[(roll % 8) as usize], 1)),
        (Nation::Windurst, 2, 42) => Some((PICKAXE, 5)),
        _ => None,
    }
}

/// Key items of a step by their retail number, for which the record of
/// [`KeyItem`] has no code: kept with the quest log's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RetailKeys {
    pub grant: &'static [u16],
    pub take: &'static [u16],
    /// Gil instead of the first key when it is held already.
    pub gil: u32,
}
const fn keys(grant: &'static [u16], take: &'static [u16]) -> RetailKeys {
    RetailKeys {
        grant,
        take,
        gil: 0,
    }
}
/// Retail key item numbers (LandSandBoat's `enum/key_item.lua`).
pub const AIRSHIP_PASS: u16 = 8;
const ADVENTURERS_CERTIFICATE: u16 = 35;
const LAPIS_MONOCLE: u16 = 88;

/// The retail key items a step gives and takes back (LandSandBoat's mission
/// scripts). None of them is asked for by a later step, so a save from
/// before they were given lacks nothing.
pub fn retail_keys(nation: Nation, rank: u8, step: u8) -> Option<RetailKeys> {
    Some(match (nation, rank, step) {
        // 2-1: Nanaa Mihgo lends her monocle for the lapis coral.
        (Nation::Windurst, 2, 2) => keys(&[LAPIS_MONOCLE], &[]),
        (Nation::Windurst, 2, 4) => keys(&[], &[LAPIS_MONOCLE]),
        // 2-3, the end of the journey.
        (Nation::Bastok, 2, 19) | (Nation::Windurst, 2, 26) => {
            keys(&[ADVENTURERS_CERTIFICATE], &[])
        }
        // 4-1: the archduke's pass, or gil for one held already.
        (Nation::Bastok | Nation::Windurst, 4, 6) => RetailKeys {
            grant: &[AIRSHIP_PASS],
            take: &[],
            gil: 20_000,
        },
        _ => return None,
    })
}

/// One of the Four Musketeers' twenty Copper Quadav (3-1), numbered.
macro_rules! musketeer_defeats {
    ($($n:literal $m:literal),*) => {
        [$(Step {
            mission: "3-1",
            title: "The Four Musketeers",
            trigger: Trigger::Defeat { zone: 147, name: "Copper Quadav" },
            params: NONE,
            outcome: Outcome::Always,
            journal: concat!("Defeat twenty Copper Quadav in Beadeaux (", $n, " of 20)."),
            log: concat!("Copper Quadav defeated (", $m, " of 20)."),
            reminders: &[talk(IRON_EATER, 716), talk(NAJI, 717), talk(AYAME, 718)],
            evidence: "147/120 msg 7340; LandSandBoat counts Beadeaux's Copper Quadav",
            grant: K,
            take: K,
        }),*]
    };
}
const MUSKETEER_DEFEATS: [Step; 20] = musketeer_defeats!(
    "0" "1", "1" "2", "2" "3", "3" "4", "4" "5", "5" "6", "6" "7", "7" "8", "8" "9", "9" "10",
    "10" "11", "11" "12", "12" "13", "13" "14", "14" "15", "15" "16", "16" "17", "17" "18",
    "18" "19", "19" "20"
);

/// Gate N2: Bastok rank 3 (3-1 The Four Musketeers, 3-2 To the Forsaken
/// Mines, 3-3 Jeuno).
const BASTOK_3: [Step; 33] = {
    let head: [Step; 3] = [
        Step {
            mission: "3-1",
            title: "The Four Musketeers",
            trigger: Trigger::Talk(&BASTOK_MENU),
            params: menu(10),
            outcome: Outcome::Equals(10),
            journal: "Ask a gate guard for your next mission.",
            log: "Mission accepted: The Four Musketeers.",
            reminders: &[],
            evidence: "235/1001 msg 6504 option 10; msgs 6537-6540; 0x1001 = 10",
            grant: K,
            take: K,
        },
        Step {
            mission: "3-1",
            title: "The Four Musketeers",
            trigger: Trigger::Talk(&[talk(IRON_EATER, 715)]),
            params: NONE,
            outcome: Outcome::Equals(0),
            journal: "Meet Iron Eater by the President's Office for the briefing.",
            log: "The Musketeers brief you: rendezvous inside Beadeaux.",
            reminders: &BASTOK_BUSY,
            evidence: "237/715 msgs 7767-7791; 0x1001 = 0 on accepting",
            grant: K,
            take: K,
        },
        Step {
            mission: "3-1",
            title: "The Four Musketeers",
            trigger: Trigger::Scene(&[talk(AYAME_BEADEAUX, 120)]),
            params: NONE,
            outcome: Outcome::Always,
            journal:
                "Go through the Pashhow Marshlands to the rendezvous point just inside Beadeaux.",
            log: "At the rendezvous Ayame gives the order: twenty Copper Quadav each.",
            reminders: &[talk(IRON_EATER, 716), talk(NAJI, 717), talk(AYAME, 718)],
            evidence: "147/120 (Naji, Ayame, Hani, Dalzakk) msgs 7339-7344; LandSandBoat plays it on entering Beadeaux",
            grant: K,
            take: K,
        },
    ];
    let tail: [Step; 10] = [
        Step {
            mission: "3-1",
            title: "The Four Musketeers",
            trigger: Trigger::Scene(&[talk(AYAME_PASHHOW, 11)]),
            params: NONE,
            outcome: Outcome::Always,
            journal: "Leave Beadeaux for the Pashhow Marshlands, where the Musketeers regroup.",
            log: "Mission complete: The Four Musketeers.",
            reminders: &[],
            evidence: "109/11 msgs 7876-7885; LandSandBoat plays it on entering Pashhow from Beadeaux; ENGINE: from anywhere, so a warp out of Beadeaux does not hold the mission up",
            grant: K,
            take: K,
        },
        Step {
            mission: "3-2",
            title: "To the Forsaken Mines",
            trigger: Trigger::Talk(&BASTOK_MENU),
            params: menu_item(11, GLOCOLITE),
            outcome: Outcome::Equals(11),
            journal: "Ask a gate guard for your next mission.",
            log: "Mission accepted: To the Forsaken Mines.",
            reminders: &[],
            evidence: "235/1001 msg 6504 option 11; msgs 6541-6544 (item 563); 0x1001 = 11",
            grant: K,
            take: K,
        },
        Step {
            mission: "3-2",
            title: "To the Forsaken Mines",
            trigger: Trigger::Talk(&[talk_with(DAVYAD, 54, item(GLOCOLITE))]),
            params: NONE,
            outcome: Outcome::Always,
            journal: "Ask Davyad in the Bastok Mines about the ore of the Gusgen Mines.",
            log: "Davyad says a monster guards the mine's pools.",
            reminders: &BASTOK_BUSY,
            evidence: "234/54 msgs 10710-10714",
            grant: K,
            take: K,
        },
        Step {
            mission: "3-2",
            title: "To the Forsaken Mines",
            trigger: Trigger::Collect {
                zones: &[196],
                name: "Blind Moby",
                items: &[GLOCOLITE as u16],
            },
            params: NONE,
            outcome: Outcome::Always,
            journal: "Trade one Hare Meat to the ??? at the pool deep in the Gusgen Mines, and defeat Blind Moby, who comes for it, for his glocolite. (Hares and rabbits carry the meat: Sand Hares in Valkurm Dunes, Bog Bunnies in Pashhow Marshlands, Wadi Hares in Dangruf Wadi.)",
            log: "You obtain a chunk of glocolite.",
            reminders: &[talk_with(DAVYAD, 54, item(GLOCOLITE))],
            evidence: "235/1001 msg 6541 (the Gusgen Mines, zone 196); LandSandBoat: Blind Moby, called by exactly one Slice of Hare Meat traded to the ??? at the pool (qm2) while no glocolite is held, drops it; the ??? is away while he is about and for 180 seconds after (`LURES`). ENGINE: he stays until he falls or the area is left",
            grant: K,
            take: K,
        },
        Step {
            mission: "3-2",
            title: "To the Forsaken Mines",
            trigger: Trigger::Talk(&guards_with(1010, item(GLOCOLITE))),
            params: NONE,
            outcome: Outcome::Always,
            journal: "Hand the glocolite to a gate guard.",
            log: "Mission complete: To the Forsaken Mines.",
            reminders: &[],
            evidence: "235/1010 (also 234, 236, 237), which LandSandBoat plays for the first glocolite; 1006 (msg 6545) is a repeat's",
            grant: K,
            take: K,
        },
        Step {
            mission: "3-3",
            title: "Jeuno",
            trigger: Trigger::Talk(&BASTOK_MENU),
            params: menu(12),
            outcome: Outcome::Equals(12),
            journal: "Ask a gate guard for your next mission.",
            log: "Mission accepted: Jeuno.",
            reminders: &[],
            evidence: "235/1001 msg 6504 option 12; msgs 6546-6548; 0x1001 = 12",
            grant: K,
            take: K,
        },
        Step {
            mission: "3-3",
            title: "Jeuno",
            trigger: Trigger::Talk(&[talk(LUCIUS, 322)]),
            params: NONE,
            outcome: Outcome::Always,
            journal: "See Sir Lucius at the top of the Metalworks.",
            log: "Obtained key item: Letter to the Ambassador.",
            reminders: &BASTOK_BUSY,
            evidence: "237/322 (Lucius, Hans) msgs 7795-7801",
            grant: &[KeyItem::LetterToTheAmbassador],
            take: K,
        },
        Step {
            mission: "3-3",
            title: "Jeuno",
            trigger: Trigger::Talk(&[talk(GOGGEHN, 41)]),
            params: NONE,
            outcome: Outcome::Always,
            journal: "Present the letter to Goggehn at the Bastokan Embassy in Ru'Lude Gardens.",
            log: "The ambassador is not at the embassy: he went to Delkfutt's Tower.",
            reminders: &BASTOK_BUSY,
            evidence: "243/41 (Goggehn, Wolfgang, Monberaux) msgs 9981-10022",
            grant: K,
            take: &[KeyItem::LetterToTheAmbassador],
        },
        Step {
            mission: "3-3",
            title: "Jeuno",
            trigger: Trigger::Talk(&[talk(ALTAIR_DOOR, 1)]),
            params: NONE,
            outcome: Outcome::Always,
            journal: "Find the ambassador behind his Cermet Door in the basement of Delkfutt's Tower, on Qufim Island. It opens with a Delkfutt Key: Porphyrion on the tenth floor has one.",
            log: "You find Ambassador Altair, who heads back to the embassy.",
            reminders: &[talk(GOGGEHN, 66)],
            evidence: "184/1 (Cermet Door 0x010b811a) msgs 169-174",
            grant: K,
            take: K,
        },
        Step {
            mission: "3-3",
            title: "Jeuno",
            trigger: Trigger::Talk(&[talk(BASTOK_EMBASSY, 38)]),
            params: NONE,
            outcome: Outcome::Always,
            journal: "Return to the door of the Bastokan Embassy in Ru'Lude Gardens.",
            log: "Mission complete: Jeuno. You are now Bastok rank 4 and posted to the Jeuno embassy.",
            reminders: &[talk(GOGGEHN, 139)],
            evidence: "243/38 (Door:Bastokan Emb., Altair) msgs 10034-10049",
            grant: K,
            take: K,
        },
    ];
    let mut out = [head[0]; 33];
    let mut i = 0;
    while i < 3 {
        out[i] = head[i];
        i += 1;
    }
    let mut j = 0;
    while j < 20 {
        out[3 + j] = MUSKETEER_DEFEATS[j];
        j += 1;
    }
    let mut k = 0;
    while k < 10 {
        out[23 + k] = tail[k];
        k += 1;
    }
    out
};
const fn guards_with(event: u16, params: [i32; 8]) -> [Talk; 4] {
    [
        talk_with(RASHID, event, params),
        talk_with(CLEADES, event, params),
        talk_with(ARGUS, event, params),
        talk_with(MALDUC, event, params),
    ]
}

// --- Windurst --------------------------------------------------------------
/// Windurst Woods' eastern gatehouse captain (the start zone's guard).
/// Homes from the event camera (`event_run … trace`): 241/121, 132, 149,
/// 154 warp the player to (107.4, 5.0, -24.3) in the gatehouse and aim the
/// shots at (111.7, 6.4, -24.0); the floor there is a wall (8.4), so the
/// captain stands 1 unit short of it on the gatehouse dais (5.4).
pub const RAKOH_BUUMA: Npc = npc(241, 0x010, "Rakoh Buuma").at([110.7, 5.4, -24.0]);
/// Gate N2: the other three gatehouse captains (owned text 240/83 msg 3321
/// counts four gatehouses in Windurst): Windurst Waters'
/// north gatehouse, Windurst Walls, Port Windurst's western gatehouse.
pub const MOKYOKYO: Npc = npc(238, 0x00c, "Mokyokyo");
pub const ZOKIMA_ROKIMA: Npc = npc(239, 0x00b, "Zokima-Rokima");
pub const JANSHURA_RASHURA: Npc = npc(240, 0x00d, "Janshura-Rashura");
/// 240/90: player at (-112.0, 4.2, 100.1), shots on (-111.9, 4.8, 101.6).
pub const HAKKURU_RINKURU: Npc = npc(240, 0x011, "Hakkuru-Rinkuru").at([-111.9, 4.2, 101.6]);
/// 241/137, 145: player at (-12.0, 2.7, 13.4), shots on (-12.1, 3.4, 15.4).
pub const APURURU: Npc = npc(241, 0x014, "Apururu").at([-12.1, 2.7, 15.4]);
/// 238/140: player at (13.7, 9.8, -197.6), shots on (12.5, 10.7, -197.4).
pub const LEEPE_HOPPE: Npc = npc(238, 0x030, "Leepe-Hoppe").at([12.5, 9.8, -197.4]);
pub const OHBIRU_DOHBIRU: Npc = npc(238, 0x02d, "Ohbiru-Dohbiru");
pub const LAA_MOZI: Npc = npc(145, 0x1c5, "Laa Mozi");
pub const GHOO_PAKYA: Npc = npc(145, 0x1c6, "Ghoo Pakya");
pub const TOSUKA_PORIKA: Npc = npc(238, 0x010, "Tosuka-Porika");
pub const MORENO_TOENO: Npc = npc(238, 0x035, "Moreno-Toeno");
pub const NANAA_MIHGO: Npc = npc(241, 0x072, "Nanaa Mihgo");
pub const SEMIH_LAFIHNA: Npc = npc(242, 0x016, "Semih Lafihna");
/// The Sibyl Guard upstairs in Heavens Tower (LandSandBoat's 3-1).
pub const RHY_EPOCAN: Npc = npc(242, 0x023, "Rhy Epocan");
pub const ZUBABA: Npc = npc(242, 0x026, "Zubaba");
pub const VESTAL_CHAMBER: Npc = npc(242, 0x01c, "Door:Vestal Chamber");
/// The four gatehouse captains, each with its own event for one purpose
/// (Rakoh Buuma, Mokyokyo, Zokima-Rokima, Janshura-Rashura).
const fn gates(r: u16, m: u16, z: u16, j: u16) -> [Talk; 4] {
    [
        talk(RAKOH_BUUMA, r),
        talk(MOKYOKYO, m),
        talk(ZOKIMA_ROKIMA, z),
        talk(JANSHURA_RASHURA, j),
    ]
}
const WINDURST_BUSY: [Talk; 4] = gates(112, 109, 91, 76);
const GATE_1_1: [Talk; 4] = gates(121, 118, 96, 83);
const GATE_1_1_REMIND: [Talk; 4] = gates(127, 123, 99, 89);
const GATE_1_2: [Talk; 4] = gates(132, 130, 106, 104);
const GATE_1_2_REMIND: [Talk; 4] = gates(136, 131, 107, 105);
const GATE_1_3: [Talk; 4] = gates(149, 135, 111, 109);
const GATE_1_3_REMIND: [Talk; 4] = gates(150, 136, 112, 110);
const GATE_RANK_2: [Talk; 4] = gates(154, 148, 116, 114);
const GATE_2_1: [Talk; 4] = gates(159, 155, 121, 119);
const GATE_2_1_REMIND: [Talk; 4] = gates(160, 156, 122, 120);
const GATE_2_2: [Talk; 4] = gates(472, 176, 126, 132);
const GATE_2_2_REMIND: [Talk; 4] = gates(473, 177, 127, 133);
const GATE_2_3: [Talk; 4] = gates(176, 211, 131, 137);
const GATE_2_3_REMIND: [Talk; 4] = gates(177, 215, 134, 138);
const GATE_3_1: [Talk; 4] = gates(181, 216, 136, 142);
const GATE_3_1_REMIND: [Talk; 4] = gates(182, 217, 137, 143);
const GATE_3_2: [Talk; 4] = gates(186, 221, 141, 153);
const GATE_3_2_REMIND: [Talk; 4] = gates(188, 223, 142, 154);
const GATE_3_3: [Talk; 4] = gates(192, 227, 145, 158);
const GATE_3_3_REMIND: [Talk; 4] = gates(193, 228, 146, 159);

const WINDURST_1: [Step; 13] = [
    Step {
        mission: "1-1",
        title: "The Horutoto Ruins Experiment",
        trigger: Trigger::Talk(&GATE_1_1),
        params: NONE,
        outcome: Outcome::Not(31),
        journal: "Speak to a gatehouse captain (Rakoh Buuma, Mokyokyo, Zokima-Rokima or Janshura-Rashura).",
        log: "Mission accepted: The Horutoto Ruins Experiment.",
        reminders: &[],
        evidence: "241/121 msgs 7641-7667 (the gatehouse menu, then Miiri-Wohri on the Horutoto Ruins experiment); 0x1001 = 31 on declining (also 238/118, 239/96, 240/83)",
        grant: K,
        take: K,
    },
    Step {
        mission: "1-1",
        title: "The Horutoto Ruins Experiment",
        trigger: Trigger::Talk(&[talk(HAKKURU_RINKURU, 90)]),
        params: NONE,
        outcome: Outcome::Always,
        journal: "Go to the Orastery in Port Windurst.",
        log: "Hakkuru-Rinkuru sends you to the magic towers.",
        reminders: &GATE_1_1_REMIND,
        evidence: "240/90 msgs 3361-3370 (the eastern magic tower of the Horutoto Ruins); msg 3367 (the towers of East Sarutabaruta)",
        grant: K,
        take: K,
    },
    Step {
        mission: "1-1",
        title: "The Horutoto Ruins Experiment",
        trigger: Trigger::Arrive(116),
        params: NONE,
        outcome: Outcome::Always,
        journal: "Go to the Horutoto Ruins' east tower (East Sarutabaruta).",
        log: "At the tower the minister gives you a spent Mana Orb.",
        reminders: &[talk(HAKKURU_RINKURU, 93)],
        evidence: "with the experiment capability (`windurst_experiment`, a catalog linking East Sarutabaruta and the Inner Horutoto Ruins both ways) carried out at the gate and receptacles of the Inner Horutoto Ruins (192/42, 192/48-59); without it, and for a save that made the arrival before it, a stand-in arrival in East Sarutabaruta (116), where 240/90 msg 3367 places the towers; 240/94 msg 3375",
        grant: K,
        take: K,
    },
    Step {
        mission: "1-1",
        title: "The Horutoto Ruins Experiment",
        trigger: Trigger::Talk(&[talk(HAKKURU_RINKURU, 94)]),
        params: NONE,
        outcome: Outcome::Always,
        journal: "Return to the Orastery in Port Windurst.",
        log: "Mission complete: The Horutoto Ruins Experiment.",
        reminders: &[],
        evidence: "240/94 msgs 3374-3377",
        grant: K,
        take: K,
    },
    Step {
        mission: "1-2",
        title: "The Heart of the Matter",
        trigger: Trigger::Talk(&GATE_1_2),
        params: NONE,
        outcome: Outcome::Not(31),
        journal: "Ask a gatehouse captain for your next mission.",
        log: "Mission accepted: The Heart of the Matter.",
        reminders: &[],
        evidence: "241/132 msgs 7682-7687; 0x1001 = 31 on declining (also 238/130, 239/106, 240/104)",
        grant: K,
        take: K,
    },
    Step {
        mission: "1-2",
        title: "The Heart of the Matter",
        trigger: Trigger::Talk(&[talk(APURURU, 137)]),
        params: NONE,
        outcome: Outcome::Always,
        journal: "Go to the Cardian workshop of the Manustery (Windurst Woods).",
        log: "Obtained key item: Dark Mana Orbs.",
        reminders: &GATE_1_2_REMIND,
        evidence: "241/137 msgs 7696-7709",
        grant: &[KeyItem::DarkManaOrbs],
        take: K,
    },
    Step {
        mission: "1-2",
        title: "The Heart of the Matter",
        trigger: Trigger::Arrive(116),
        params: NONE,
        outcome: Outcome::Always,
        journal: "Charge the Mana Orbs at East Sarutabaruta's southeastern tower.",
        log: "The Mana Orbs are charged.",
        reminders: &[
            talk(APURURU, 138),
            talk(RAKOH_BUUMA, 136),
            talk(MOKYOKYO, 131),
            talk(ZOKIMA_ROKIMA, 107),
            talk(JANSHURA_RASHURA, 105),
        ],
        evidence: "with the orb capability (`windurst_charge`, a catalog holding zones 116, 194 and 241 and linking 116 and 194 both ways) carried out by Pore-Ohre (116/46), the receptacles (194/46-51, 194/58-63) and the gate (194/44); without it, and for a save briefed before it, a stand-in arrival in East Sarutabaruta (116), where 241/137 msg 7706 places the tower",
        grant: &[KeyItem::GlowingManaOrbs],
        take: &[KeyItem::DarkManaOrbs],
    },
    Step {
        mission: "1-2",
        title: "The Heart of the Matter",
        trigger: Trigger::Talk(&[talk(APURURU, 145)]),
        params: NONE,
        outcome: Outcome::Always,
        journal: "Bring the energized Mana Orbs back to Apururu.",
        log: "Mission complete: The Heart of the Matter.",
        reminders: &[],
        evidence: "241/145 msgs 7725-7736",
        grant: K,
        take: &[KeyItem::GlowingManaOrbs],
    },
    Step {
        mission: "1-3",
        title: "The Price of Peace",
        trigger: Trigger::Talk(&GATE_1_3),
        params: NONE,
        outcome: Outcome::Always,
        journal: "Ask a gatehouse captain for your next mission.",
        log: "Mission accepted: The Price of Peace.",
        reminders: &[],
        evidence: "241/149 msgs 7743-7750; sets 0x1001 = 2 (also 238/135, 239/111, 240/109)",
        grant: K,
        take: K,
    },
    Step {
        mission: "1-3",
        title: "The Price of Peace",
        trigger: Trigger::Talk(&[talk(LEEPE_HOPPE, 140)]),
        params: NONE,
        outcome: Outcome::Always,
        journal: "Collect the food offerings from the Rhinostery's laboratory (Windurst Waters).",
        log: "Obtained key item: Food Offerings (two bags).",
        reminders: &[
            talk(OHBIRU_DOHBIRU, 143),
            GATE_1_3_REMIND[0],
            GATE_1_3_REMIND[1],
            GATE_1_3_REMIND[2],
            GATE_1_3_REMIND[3],
        ],
        evidence: "238/140 msgs 7564-7569; 238/143 (Ohbiru-Dohbiru points to him)",
        grant: &[KeyItem::FoodOfferings],
        take: K,
    },
    Step {
        mission: "1-3",
        title: "The Price of Peace",
        trigger: Trigger::Talk(&[talk(LAA_MOZI, 45)]),
        params: NONE,
        outcome: Outcome::Always,
        journal: "Hand the first bag to the Yagudo at an altar of offerings in Giddeus.",
        log: "Laa Mozi takes a food offering.",
        reminders: &[talk(LEEPE_HOPPE, 142)],
        evidence: "145/45 msg 7332",
        grant: K,
        take: K,
    },
    Step {
        mission: "1-3",
        title: "The Price of Peace",
        trigger: Trigger::Talk(&[talk(GHOO_PAKYA, 49)]),
        params: NONE,
        outcome: Outcome::Always,
        journal: "Hand the second bag to the Yagudo at the other altar in Giddeus.",
        log: "Ghoo Pakya takes the other food offering.",
        reminders: &[talk(LEEPE_HOPPE, 142)],
        evidence: "145/49 msg 7339",
        grant: K,
        take: &[KeyItem::FoodOfferings],
    },
    Step {
        mission: "1-3",
        title: "The Price of Peace",
        trigger: Trigger::Talk(&GATE_RANK_2),
        params: NONE,
        outcome: Outcome::Always,
        journal: "Report back to a gatehouse captain.",
        log: "Mission complete: The Price of Peace. You are now Windurst rank 2.",
        reminders: &[],
        evidence: "241/154 msgs 7760-7763 (also 238/148, 239/116, 240/114)",
        grant: K,
        take: K,
    },
];

/// The six Fossil Rocks of the Maze of Shakhrami that may hold the lapis
/// coral (2-1), at LandSandBoat's npc_list spots.
pub const FOSSIL_ROCKS: [Npc; 6] = [
    npc(198, 0x202, "Fossil Rock").at([-85.317, -18.466, -27.883]),
    npc(198, 0x203, "Fossil Rock").at([127.608, -18.585, -127.815]),
    npc(198, 0x204, "Fossil Rock").at([133.568, -18.164, -67.296]),
    npc(198, 0x205, "Fossil Rock").at([-11.161, -19.183, 159.821]),
    npc(198, 0x206, "Fossil Rock").at([17.385, -18.344, 184.692]),
    npc(198, 0x207, "Fossil Rock").at([49.065, -18.86, 152.476]),
];

/// One of the School of Magic's skills-test defeats (2-2), numbered.
/// A save from before the count of thirty ([`routes`]) goes on by these.
macro_rules! testing_defeats {
    ($($n:literal $m:literal),*) => {
        [$(Step {
            mission: "2-2",
            title: "A Testing Time",
            trigger: Trigger::Defeat { zone: 117, name: "" },
            params: NONE,
            outcome: Outcome::Always,
            journal: concat!("Defeat monsters in Tahrongi Canyon with the magic doll (", $n, " of 5)."),
            log: concat!("The magic doll counts a defeat (", $m, " of 5)."),
            reminders: &[talk(MORENO_TOENO, 183)],
            evidence: "238/181 msg 7698; engine-authored count: five defeats (any hostile of Tahrongi Canyon, 117)",
            grant: K,
            take: K,
        }),*]
    };
}
const TESTING_DEFEATS: [Step; 5] = testing_defeats!("0" "1", "1" "2", "2" "3", "3" "4", "4" "5");
/// The magic doll's count Moreno-Toeno reads out (parameter 3, msg 7734).
pub const TESTING_COUNT: i32 = TALLY as i32;

/// Gate N2: Windurst rank 2 (2-1 Lost for Words, 2-2 A Testing Time, 2-3
/// The Three Kingdoms through San d'Oria first, then Bastok).
const WINDURST_2: [Step; 27] = {
    let head: [Step; 9] = [
        Step {
            mission: "2-1",
            title: "Lost for Words",
            trigger: Trigger::Talk(&GATE_2_1),
            params: NONE,
            outcome: Outcome::Not(31),
            journal: "Ask a gatehouse captain for your next mission.",
            log: "Mission accepted: Lost for Words.",
            reminders: &[],
            evidence: "241/159 msgs 7770-7774; 0x1001 = 3, 31 on declining (also 238/155, 239/121, 240/119)",
            grant: K,
            take: K,
        },
        Step {
            mission: "2-1",
            title: "Lost for Words",
            trigger: Trigger::Talk(&[talk(TOSUKA_PORIKA, 160)]),
            params: NONE,
            outcome: Outcome::Always,
            journal: "Go to the Library of Magic in the Optistery (Windurst Waters).",
            log: "Tosuka-Porika suspects the Cat Burglar has a restricted book.",
            reminders: &GATE_2_1_REMIND,
            evidence: "238/160 msgs 7622-7640",
            grant: K,
            take: K,
        },
        Step {
            mission: "2-1",
            title: "Lost for Words",
            trigger: Trigger::Talk(&[talk(NANAA_MIHGO, 165)]),
            params: NONE,
            outcome: Outcome::Equals(1),
            journal: "Find the Mithran Cat Burglar in Windurst Woods.",
            log: "Nanaa Mihgo wants lapis coral from the Maze of Shakhrami.",
            reminders: &[talk(TOSUKA_PORIKA, 161)],
            evidence: "241/165 msgs 7786-7793; 0x1001 = 1 on listening, 2 on refusing",
            grant: K,
            take: K,
        },
        Step {
            mission: "2-1",
            title: "Lost for Words",
            trigger: Trigger::Examine(&FOSSIL_ROCKS),
            params: NONE,
            outcome: Outcome::Always,
            journal: "Search the Fossil Rocks of the Maze of Shakhrami for lapis coral. Only one of the six holds any.",
            log: "You find lapis coral in a fossil rock. Obtained key item: Lapis Coral.",
            reminders: &[talk(NANAA_MIHGO, 166)],
            evidence: "241/165 msg 7792 (the Maze of Shakhrami, zone 198, below the Tahrongi Canyon); LandSandBoat: one of the six Fossil Rocks, drawn for each player; ENGINE: which one changes with the Vana'diel day",
            grant: &[KeyItem::LapisCoral],
            take: K,
        },
        Step {
            mission: "2-1",
            title: "Lost for Words",
            trigger: Trigger::Talk(&[talk(NANAA_MIHGO, 169)]),
            params: NONE,
            outcome: Outcome::Always,
            journal: "Bring the lapis coral to Nanaa Mihgo.",
            log: "Obtained key item: Hideout Key.",
            reminders: &[],
            evidence: "241/169 msgs 7801-7802",
            grant: &[KeyItem::HideoutKey],
            take: &[KeyItem::LapisCoral],
        },
        Step {
            mission: "2-1",
            title: "Lost for Words",
            trigger: Trigger::Talk(&[talk(MAHOGANY_DOOR, 46)]),
            params: NONE,
            outcome: Outcome::Always,
            journal: "Go to the Cat Burglar's hideout deep in the Horutoto Ruins.",
            log: "At the hideout you find the restricted book, the Book of the Gods, its pages empty.",
            reminders: &[talk(NANAA_MIHGO, 170)],
            evidence: "192/46 (the Mahogany Door of the hideout, Inner Horutoto Ruins); 241/169 msg 7802; 238/168 msg 7657",
            grant: K,
            take: &[KeyItem::HideoutKey],
        },
        Step {
            mission: "2-1",
            title: "Lost for Words",
            trigger: Trigger::Talk(&[talk(TOSUKA_PORIKA, 168)]),
            params: NONE,
            outcome: Outcome::Always,
            journal: "Report to Tosuka-Porika at the Library of Magic.",
            log: "Mission complete: Lost for Words.",
            reminders: &[],
            evidence: "238/168 msgs 7655-7662",
            grant: K,
            take: K,
        },
        Step {
            mission: "2-2",
            title: "A Testing Time",
            trigger: Trigger::Talk(&GATE_2_2),
            params: NONE,
            outcome: Outcome::Not(31),
            journal: "Ask a gatehouse captain for your next mission.",
            log: "Mission accepted: A Testing Time.",
            reminders: &[],
            evidence: "238/176 msgs 7675-7680; 0x1001 = 4, 31 on declining (also 241/472, 239/126, 240/132)",
            grant: K,
            take: K,
        },
        Step {
            mission: "2-2",
            title: "A Testing Time",
            trigger: Trigger::Talk(&[talk(MORENO_TOENO, 182)]),
            params: NONE,
            outcome: Outcome::Equals(2),
            journal: "See Moreno-Toeno at the School of Magic in Windurst Waters.",
            log: "You have one Vana'diel day for thirty defeats. Obtained key item: Magic Doll.",
            reminders: &GATE_2_2_REMIND,
            evidence: "238/182; 0x1001 = 2 on accepting (LandSandBoat plays it to a first-time candidate)",
            grant: &[KeyItem::MagicDoll],
            take: K,
        },
    ];
    let tail: [Step; 13] = [
        Step {
            mission: "2-2",
            title: "A Testing Time",
            trigger: Trigger::Talk(&[talk_with(
                MORENO_TOENO,
                200,
                [0, 0, 0, TESTING_COUNT, 0, 0, 0, 0],
            )]),
            params: NONE,
            outcome: Outcome::Always,
            journal: "Return the magic doll to Moreno-Toeno.",
            log: "Mission complete: A Testing Time.",
            reminders: &[],
            evidence: "238/200 msgs 7728, 7734-7736 (parameter 3)",
            grant: K,
            take: &[KeyItem::MagicDoll],
        },
        Step {
            mission: "2-3",
            title: "The Three Kingdoms",
            trigger: Trigger::Talk(&GATE_2_3),
            params: NONE,
            outcome: Outcome::Always,
            journal: "Ask a gatehouse captain for your next mission.",
            log: "Mission accepted: The Three Kingdoms.",
            reminders: &[],
            evidence: "241/176 msgs 7812-7813; sets 0x1001 = 5 (also 238/211, 239/131, 240/137)",
            grant: K,
            take: K,
        },
        Step {
            mission: "2-3",
            title: "The Three Kingdoms",
            trigger: Trigger::Talk(&[talk(KUPIPI, 95)]),
            params: NONE,
            outcome: Outcome::Always,
            journal: "Hear your orders from Kupipi in Heavens Tower.",
            log: "Obtained key item: Letter of Introduction.",
            reminders: &GATE_2_3_REMIND,
            evidence: "242/95 (Kupipi, Semih Lafihna) msgs 97-130; msg 112",
            grant: &[KeyItem::LetterOfIntroduction],
            take: K,
        },
        Step {
            mission: "2-3",
            title: "The Three Kingdoms",
            trigger: Trigger::Talk(&[talk(KASARORO, 546)]),
            params: NONE,
            outcome: Outcome::Always,
            journal: "Choose which nation to visit first: present the letter at the Consulate of Windurst to Consul Kasaroro in Northern San d'Oria, or to Consul Patt-Pott in the Metalworks.",
            log: "Kasaroro sends you to Monarlais Halver for official orders.",
            reminders: &[talk(KUPIPI, 97)],
            evidence: "231/546 msgs 11424-11432",
            grant: K,
            take: K,
        },
        Step {
            mission: "2-3",
            title: "The Three Kingdoms",
            trigger: Trigger::Talk(&[talk(HALVER, 502)]),
            params: NONE,
            outcome: Outcome::Always,
            journal: "Speak to Monarlais Halver in Chateau d'Oraguille.",
            log: "Halver's orders: defeat the Orc leader at the Ghelsba highland camp.",
            reminders: &[talk(KASARORO, 548)],
            evidence: "233/502 msgs 7049-7058",
            grant: K,
            take: K,
        },
        Step {
            mission: "2-3",
            title: "The Three Kingdoms",
            trigger: Trigger::Defeat {
                zone: 140,
                name: "Warchief Vatgit",
            },
            params: NONE,
            outcome: Outcome::Always,
            journal: "Defeat Warchief Vatgit, the Orc camp head in Ghelsba Outpost.",
            log: "The highland encampment's Orcs fall back.",
            reminders: &[talk(KASARORO, 549)],
            evidence: "as for Bastok's 2-3: Warchief Vatgit, LandSandBoat's notorious monster of Ghelsba Outpost (140)",
            grant: K,
            take: K,
        },
        Step {
            mission: "2-3",
            title: "The Three Kingdoms",
            trigger: Trigger::Talk(&[talk(KASARORO, 550)]),
            params: NONE,
            outcome: Outcome::Always,
            journal: "Report back to Consul Kasaroro in Northern San d'Oria.",
            log: "San d'Oria will vouch for you; Bastok is next.",
            reminders: &[],
            evidence: "231/550 msgs 11434-11439",
            grant: K,
            take: K,
        },
        Step {
            mission: "2-3",
            title: "The Three Kingdoms",
            trigger: Trigger::Talk(&[talk(PATT_POTT, 256)]),
            params: NONE,
            outcome: Outcome::Always,
            journal: "Present the letter at the Consulate of Windurst in the Metalworks (Consul Patt-Pott).",
            log: "Patt-Pott sends you to Sir Pius about the Quadav of the Palborough Mines.",
            reminders: &[],
            evidence: "237/256 (Patt-Pott, Topuru-Kuperu, Moyoyo, Mih Ketto) msgs 7691-7718",
            grant: K,
            take: K,
        },
        Step {
            mission: "2-3",
            title: "The Three Kingdoms",
            trigger: Trigger::Talk(&[talk(PIUS, 355)]),
            params: NONE,
            outcome: Outcome::Always,
            journal: "See Sir Pius at the Department of Industry in the Metalworks.",
            log: "Pius sends you to Grohm at the Craftsmen's Eatery.",
            reminders: &[talk(PATT_POTT, 258)],
            evidence: "237/355 msgs 7732-7738",
            grant: K,
            take: K,
        },
        Step {
            mission: "2-3",
            title: "The Three Kingdoms",
            trigger: Trigger::Talk(&[talk(GROHM, 426)]),
            params: NONE,
            outcome: Outcome::Always,
            journal: "Ask Grohm in the Metalworks about the beastmen.",
            log: "Grohm says the Palborough Quadav seem to be working together.",
            reminders: &[talk(PIUS, 356)],
            evidence: "237/426 msgs 7739-7766",
            grant: K,
            take: K,
        },
        Step {
            mission: "2-3",
            title: "The Three Kingdoms",
            trigger: Trigger::Battlefield {
                zone: 144,
                formation: 2,
                entrance: WAUGHROON_CIRCLE,
                boss: 0x0109_0001,
            },
            params: NONE,
            outcome: Outcome::Always,
            journal: "Go through the Palborough Mines to Waughroon Shrine and defeat the Dark Dragon at the Burning Circle.",
            log: "The Dark Dragon of Waughroon Shrine is defeated.",
            reminders: &[talk(GROHM, 427), talk(PATT_POTT, 258)],
            evidence: "237/256 msg 7713; 237/257 msg 7725; LandSandBoat's Waughroon Shrine rank 2 mission battlefield, the one San d'Oria's Journey Abroad enters too (formation 2)",
            grant: K,
            take: K,
        },
        Step {
            mission: "2-3",
            title: "The Three Kingdoms",
            trigger: Trigger::Talk(&[talk(PATT_POTT, 257)]),
            params: NONE,
            outcome: Outcome::Always,
            journal: "Report to Consul Patt-Pott in the Metalworks.",
            log: "Patt-Pott clears you to go home to Windurst.",
            reminders: &[],
            evidence: "237/257 msgs 7722-7731",
            grant: K,
            take: K,
        },
        Step {
            mission: "2-3",
            title: "The Three Kingdoms",
            trigger: Trigger::Talk(&[talk_with(KUPIPI, 101, [0, 0, 35, 0, 0, 0, 0, 0])]),
            params: NONE,
            outcome: Outcome::Always,
            journal: "Return to Kupipi in Heavens Tower.",
            log: "Mission complete: The Three Kingdoms. You are now Windurst rank 3.",
            reminders: &[talk(PATT_POTT, 259)],
            evidence: "242/101 (Kupipi; LandSandBoat's end of 2-3, its third parameter the Adventurer's Certificate, key item 35)",
            grant: K,
            take: &[KeyItem::LetterOfIntroduction],
        },
    ];
    let mut out = [head[0]; 27];
    let mut i = 0;
    while i < 9 {
        out[i] = head[i];
        i += 1;
    }
    let mut j = 0;
    while j < 5 {
        out[9 + j] = TESTING_DEFEATS[j];
        j += 1;
    }
    let mut k = 0;
    while k < 13 {
        out[14 + k] = tail[k];
        k += 1;
    }
    out
};

/// Gate N2: Windurst rank 3 (3-1 To Each His Own Right, 3-2 Written in the
/// Stars, 3-3 A New Journey).
const WINDURST_3: [Step; 13] = [
    Step {
        mission: "3-1",
        title: "To Each His Own Right",
        trigger: Trigger::Talk(&GATE_3_1),
        params: NONE,
        outcome: Outcome::Always,
        journal: "Ask a gatehouse captain for your next mission.",
        log: "Mission accepted: To Each His Own Right.",
        reminders: &[],
        evidence: "241/181 msgs 7820-7822; sets 0x1001 = 10 (also 238/216, 239/136, 240/142)",
        grant: K,
        take: K,
    },
    Step {
        mission: "3-1",
        title: "To Each His Own Right",
        trigger: Trigger::Talk(&[talk(RHY_EPOCAN, 107)]),
        params: NONE,
        outcome: Outcome::Always,
        journal: "Speak with Rhy Epocan upstairs in Heavens Tower.",
        log: "Semih Lafihna orders you to follow Ajido-Marujido.",
        reminders: &GATE_3_1_REMIND,
        evidence: "242/107 (Semih Lafihna, Ajido-Marujido) msgs 149-178",
        grant: K,
        take: K,
    },
    Step {
        mission: "3-1",
        title: "To Each His Own Right",
        trigger: Trigger::Arrive(151),
        params: NONE,
        outcome: Outcome::Always,
        journal: "Follow Ajido-Marujido to Castle Oztroja.",
        log: "In Castle Oztroja you learn that Ajido-Marujido met the Yagudo king.",
        reminders: &[],
        evidence: "242/114 msg 195 (151, in this world); engine-authored: the objective is met on arrival",
        grant: K,
        take: K,
    },
    Step {
        mission: "3-1",
        title: "To Each His Own Right",
        trigger: Trigger::Talk(&[talk(RHY_EPOCAN, 114)]),
        params: NONE,
        outcome: Outcome::Always,
        journal: "Report to Rhy Epocan upstairs in Heavens Tower.",
        log: "Mission complete: To Each His Own Right.",
        reminders: &[],
        evidence: "242/114 msgs 191-199",
        grant: K,
        take: K,
    },
    Step {
        mission: "3-2",
        title: "Written in the Stars",
        trigger: Trigger::Talk(&GATE_3_2),
        params: NONE,
        outcome: Outcome::Always,
        journal: "Ask a gatehouse captain for your next mission.",
        log: "Mission accepted: Written in the Stars.",
        reminders: &[],
        evidence: "241/186 msgs 7831-7833; sets 0x1001 = 11 (also 238/221, 239/141, 240/153)",
        grant: K,
        take: K,
    },
    Step {
        mission: "3-2",
        title: "Written in the Stars",
        trigger: Trigger::Talk(&[talk(ZUBABA, 121)]),
        params: NONE,
        outcome: Outcome::Always,
        journal: "See Zubaba in Heavens Tower.",
        log: "Obtained key item: Zubaba's Charm.",
        reminders: &GATE_3_2_REMIND,
        evidence: "242/121 msgs 213-239",
        grant: &[KeyItem::ZubabasCharm],
        take: K,
    },
    Step {
        mission: "3-2",
        title: "Written in the Stars",
        trigger: Trigger::Talk(&[talk_with(GATE_OF_LIGHT, 41, [0, 66, 0, 0, 0, 0, 0, 0])]),
        params: NONE,
        outcome: Outcome::Always,
        journal: "Enter the sealed room of the Horutoto Ruins' central tower with the charm.",
        log: "The central tower's talisman is unharmed.",
        reminders: &[],
        evidence: "192/41 (the central tower's Gate of Light, Inner Horutoto Ruins; its second parameter is the charm's key item number, 66, as LandSandBoat's mission script passes it); 242/135 msg 270",
        grant: K,
        take: K,
    },
    Step {
        mission: "3-2",
        title: "Written in the Stars",
        trigger: Trigger::Talk(&[talk(ZUBABA, 135)]),
        params: NONE,
        outcome: Outcome::Always,
        journal: "Report to Zubaba in Heavens Tower.",
        log: "Mission complete: Written in the Stars.",
        reminders: &[],
        evidence: "242/135 msgs 267-274",
        grant: K,
        take: &[KeyItem::ZubabasCharm],
    },
    Step {
        mission: "3-3",
        title: "A New Journey",
        trigger: Trigger::Talk(&GATE_3_3),
        params: NONE,
        outcome: Outcome::Always,
        journal: "Ask a gatehouse captain for your next mission.",
        log: "Mission accepted: A New Journey.",
        reminders: &[],
        evidence: "241/192 msgs 7844-7845; sets 0x1001 = 12 (also 238/227, 239/145, 240/158)",
        grant: K,
        take: K,
    },
    Step {
        mission: "3-3",
        title: "A New Journey",
        trigger: Trigger::Talk(&[talk(VESTAL_CHAMBER, 153)]),
        params: NONE,
        outcome: Outcome::Always,
        journal: "Answer the Star Sibyl's summons at the Vestal Chamber of Heavens Tower.",
        log: "The Star Sibyl names you Windurst's envoy to Jeuno.",
        reminders: &GATE_3_3_REMIND,
        evidence: "242/153 (Semih Lafihna, Star Sibyl) msgs 322-346",
        grant: K,
        take: K,
    },
    Step {
        mission: "3-3",
        title: "A New Journey",
        trigger: Trigger::Talk(&[talk(PAKH_JATALFIH, 43)]),
        params: NONE,
        outcome: Outcome::Always,
        journal: "See Pakh Jatalfih at the Windurstian Embassy in Ru'Lude Gardens.",
        log: "The ambassador is not at the embassy: he went to Delkfutt's Tower.",
        reminders: &[],
        evidence: "243/43 (Pakh Jatalfih, Wolfgang, Monberaux) msgs 9982-10023",
        grant: K,
        take: K,
    },
    Step {
        mission: "3-3",
        title: "A New Journey",
        trigger: Trigger::Talk(&[talk(HEIMJI_DOOR, 2)]),
        params: NONE,
        outcome: Outcome::Always,
        journal: "Find the ambassador behind his Cermet Door in the basement of Delkfutt's Tower, on Qufim Island. It opens with a Delkfutt Key: Porphyrion on the tenth floor has one.",
        log: "You find Ambassador Heimji-Keimji, who heads back to the embassy.",
        reminders: &[talk(PAKH_JATALFIH, 68)],
        evidence: "184/2 (Cermet Door 0x010b811c) msgs 175-180",
        grant: K,
        take: K,
    },
    Step {
        mission: "3-3",
        title: "A New Journey",
        trigger: Trigger::Talk(&[talk(WINDURST_EMBASSY, 40)]),
        params: NONE,
        outcome: Outcome::Always,
        journal: "Return to the door of the Windurstian Embassy in Ru'Lude Gardens.",
        log: "Mission complete: A New Journey. You are now Windurst rank 4 and posted to the Jeuno embassy.",
        reminders: &[talk(PAKH_JATALFIH, 141)],
        evidence: "243/40 (Door:Windurstian Emb., Heimji-Keimji) msgs 10035-10050",
        grant: K,
        take: K,
    },
];

// --- Gate N3: ranks 4 and 5 ---------------------------------------------------
/// Compact step constructor for the N3 tables (same fields as [`Step`]).
#[allow(clippy::too_many_arguments)]
const fn st(
    mission: &'static str,
    title: &'static str,
    trigger: Trigger,
    params: [i32; 8],
    outcome: Outcome,
    journal: &'static str,
    log: &'static str,
    reminders: &'static [Talk],
    evidence: &'static str,
    grant: &'static [KeyItem],
    take: &'static [KeyItem],
) -> Step {
    Step {
        mission,
        title,
        trigger,
        params,
        outcome,
        journal,
        log,
        reminders,
        evidence,
        grant,
        take,
    }
}

/// Ru'Lude Gardens: the archduke's audience door (the same owned entity San
/// d'Oria's Magicite uses, `nation_mission::magicite::AUDIENCE`).
pub const AUDIENCE_CHAMBER: Npc = npc(243, 0x092, "Door:Audience Chamber");
/// Lower Jeuno: the head of the Tenshodo (`nation_mission::magicite::ALDO`).
pub const ALDO: Npc = npc(245, 0x007, "Aldo");
/// The three magicites (`nation_mission::magicite::MAGICITES`): Qulun Dome,
/// Monastic Cavern and the Altar Room.
pub const QULUN_MAGICITE: Npc = npc(148, 0x022, "Magicite");
pub const MONASTIC_MAGICITE: Npc = npc(150, 0x0d5, "Magicite");
pub const ALTAR_MAGICITE: Npc = npc(152, 0x01f, "Magicite");
/// The Metalworks door whose block holds the president's events (603).
pub const PRESIDENTS_OFFICE: Npc = npc(237, 0x056, "Door:President's Office");
/// Fei'Yin's Zeid (`nation_mission::feiyin::ZEID`), the Qu'Bia Arena circle
/// (`feiyin::CIRCLE`) and the Throne Room entrance (`shadow_lord::ENTRANCE`).
pub const ZEID: Npc = npc(204, 0x17c, "Zeid");
pub const BURNING_CIRCLE: Npc = npc(206, 0x252, "Burning Circle");
pub const THRONE_ROOM: Npc = npc(165, 0x0d9, "Throne Room");
/// The battlefield bosses whose defeat carries out a battlefield step:
/// Archlich Taber'quoan (`feiyin::ARCHLICH`) and the Shadow Lord's second
/// form (`shadow_lord::SECOND`, the formation's boss).
pub const ARCHLICH: u32 = 0x010c_e001;
pub const SHADOW_LORD: u32 = 0x010a_5002;
/// The owned-formation ids the battlefield steps enter (`formations.txt`):
/// The Rank 5 Mission (Qu'Bia Arena) and The Shadow Lord Battle.
pub const RANK_FIVE_FORMATION: u32 = 4;
pub const SHADOW_LORD_FORMATION: u32 = 5;

const QUBIA_BATTLE: Trigger = Trigger::Battlefield {
    zone: 206,
    formation: RANK_FIVE_FORMATION,
    entrance: BURNING_CIRCLE,
    boss: ARCHLICH,
};
const THRONE_BATTLE: Trigger = Trigger::Battlefield {
    zone: 165,
    formation: SHADOW_LORD_FORMATION,
    entrance: THRONE_ROOM,
    boss: SHADOW_LORD,
};

/// The embassy staff's events for one nation's Magicite (4-1): the
/// embassy door (accept), the staff's pre-accept, post-permit, post-audience,
/// return (the carry-back request) and after-return events.
struct Embassy {
    door: Npc,
    door_event: u16,
    staff: Npc,
    before: u16,
    permit: u16,
    audience: u16,
    back: u16,
    after: u16,
}
const BASTOK_JEUNO: Embassy = Embassy {
    door: BASTOK_EMBASSY,
    door_event: 129,
    staff: GOGGEHN,
    before: 0,
    permit: 132,
    audience: 135,
    back: 35,
    after: 55,
};
const WINDURST_JEUNO: Embassy = Embassy {
    door: WINDURST_EMBASSY,
    door_event: 131,
    staff: PAKH_JATALFIH,
    before: 50,
    permit: 134,
    audience: 137,
    back: 37,
    after: 57,
};

const ARCHDUCAL: &[KeyItem] = &[KeyItem::ArchducalAudiencePermit];
const ALDO_LETTER: &[KeyItem] = &[KeyItem::LetterToAldo];
const BELL: &[KeyItem] = &[KeyItem::SilverBell];
const DISPATCH: &[KeyItem] = &[KeyItem::EmbassyDispatch];
const NEW_SEAL: &[KeyItem] = &[KeyItem::NewFeiYinSeal];
const BURNT_SEAL: &[KeyItem] = &[KeyItem::BurntSeal];

/// Gate N3: Bastok rank 4 (Magicite, 4-1). The owned guard menu (235/1001
/// msg 6504) shows option 13 unnamed; the mission is offered at the
/// embassy, and Windurst's menu (241/114 msg 7632) names option 13 after
/// the mission.
const BASTOK_4: [Step; 9] = [
    st(
        "4-1",
        "Magicite",
        Trigger::Talk(&[talk(BASTOK_JEUNO.door, BASTOK_JEUNO.door_event)]),
        NONE,
        Outcome::Equals(1),
        "Report to the Bastokan Embassy in Ru'Lude Gardens for a special mission.",
        "Mission accepted: Magicite. Obtained key item: Archducal Audience Permit.",
        &[talk(BASTOK_JEUNO.staff, BASTOK_JEUNO.before)],
        "243/129 (Door:Bastokan Emb.; Altair, Goggehn) msgs 10061-10089; 0x1001 = 1 on accepting, 2 on putting it off (event_run picks=0/1); 243/0 msg 10058",
        ARCHDUCAL,
        K,
    ),
    st(
        "4-1",
        "Magicite",
        Trigger::Talk(&[talk(AUDIENCE_CHAMBER, 128)]),
        NONE,
        Outcome::Always,
        "Present the permit at the Audience Chamber in Ru'Lude Gardens.",
        "The archduke asks for the three magicites. Obtained key item: Letter to Aldo.",
        &[talk(BASTOK_JEUNO.staff, BASTOK_JEUNO.permit)],
        "243/128 (Door:Audience Chamber; Kam'lanaut, Eald'narche) msgs 10098-10115; 243/132 msg 10092",
        ALDO_LETTER,
        ARCHDUCAL,
    ),
    st(
        "4-1",
        "Magicite",
        Trigger::Talk(&[talk(ALDO, 152)]),
        NONE,
        Outcome::Always,
        "Deliver the archduke's dispatch to Aldo of the Tenshodo in Lower Jeuno.",
        "Aldo tells you where the magicite lies. Obtained key item: Silver Bell.",
        &[talk(BASTOK_JEUNO.staff, BASTOK_JEUNO.audience)],
        "245/152 (player block; Door:Aldo's Room, Aldo, Verena, Fickblix) msgs 7143-7169 (msg 7146); 243/135 msgs 10118-10119",
        BELL,
        ALDO_LETTER,
    ),
    st(
        "4-1",
        "Magicite",
        Trigger::Talk(&[talk(QULUN_MAGICITE, 0)]),
        NONE,
        Outcome::Always,
        "Find the magicite in the Quadav's Qulun Dome beyond Beadeaux.",
        "You find the magicite of Qulun Dome.",
        &[talk(ALDO, 161)],
        "148/0 (player block; Lion, Shadow of Darkness, Magicite, Raogrimm, Cornelia, Ulrich) msgs 7216-7250 (the Raogrimm flashback, then the Shadow Lord named); 245/161 msgs 7170-7171",
        K,
        K,
    ),
    st(
        "4-1",
        "Magicite",
        Trigger::Talk(&[talk(MONASTIC_MAGICITE, 1)]),
        NONE,
        Outcome::Always,
        "Find the magicite in the Orcs' Monastic Cavern beyond Davoi.",
        "You find the magicite of the Monastic Cavern.",
        &[talk(ALDO, 161)],
        "150/1 (Magicite, Lion, Shadow of Darkness) msgs 7268-7277 (150/0 is the same scene with San d'Oria's Francmage flashback)",
        K,
        K,
    ),
    st(
        "4-1",
        "Magicite",
        Trigger::Talk(&[talk(ALTAR_MAGICITE, 42)]),
        NONE,
        Outcome::Always,
        "Find the magicite in the Yagudo's Altar Room in Castle Oztroja.",
        "You find the magicite of the Altar Room.",
        &[talk(ALDO, 161)],
        "152/42 (Magicite, Lion, Shadow of Darkness) msgs 7089-7101 (152/44 is the same scene with Windurst's Star Sibyl flashback)",
        K,
        K,
    ),
    st(
        "4-1",
        "Magicite",
        Trigger::Talk(&[talk(AUDIENCE_CHAMBER, 60)]),
        NONE,
        Outcome::Always,
        "Report the three magicites to the archduke in Ru'Lude Gardens.",
        "Word comes that each nation's leader was attacked; the archduke sends you back to your embassy.",
        &[talk(ALDO, 161)],
        "243/60 (Door:Audience Chamber) msgs 10122-10139",
        K,
        BELL,
    ),
    st(
        "4-1",
        "Magicite",
        Trigger::Talk(&[talk(BASTOK_JEUNO.staff, BASTOK_JEUNO.back)]),
        NONE,
        Outcome::Always,
        "Return to Goggehn at the Bastokan Embassy.",
        "Mission complete: Magicite. You are now Bastok rank 5. Obtained key item: Embassy Dispatch.",
        &[],
        "243/35 (Goggehn) msgs 10156-10158",
        DISPATCH,
        K,
    ),
    st(
        "4-1",
        "Magicite",
        Trigger::Talk(&[talk(NAJI, 720)]),
        NONE,
        Outcome::Always,
        "Take the dispatch to the President's Office in the Metalworks.",
        "Mission complete: Magicite. You are now Bastok rank 5.",
        &[
            talk(BASTOK_JEUNO.staff, BASTOK_JEUNO.after),
            talk(RASHID, 1007),
            talk(CLEADES, 1007),
            talk(ARGUS, 1007),
            talk(MALDUC, 1007),
        ],
        "237/720 (player block; Lucius, Karst, Cid, Naji, Volker, Ayame, Iron Eater, Cornelia) msgs 7802-7856 (the next rank's offer; 0x1001 is not read); 235/1007 msg 6553; 243/55 msg 10159",
        K,
        DISPATCH,
    ),
];

/// Gate N3: Bastok rank 5 (5-1 Darkness Rising, 5-2 Xarcabard, Land of
/// Truths): the Fei'Yin seal and the Archlich in Qu'Bia Arena (formation 4,
/// shared with San d'Oria's Ruins of Fei'Yin), then the Shadow Lord in the
/// Throne Room (formation 5, shared with San d'Oria's Shadow Lord).
const BASTOK_5: [Step; 12] = [
    st(
        "5-1",
        "Darkness Rising",
        Trigger::Talk(&BASTOK_MENU),
        menu(14),
        Outcome::Equals(14),
        "Ask a gate guard for your next mission.",
        "Mission accepted: Darkness Rising.",
        &[],
        "235/1001 (also 234, 236, 237) msg 6504 option 14; msgs 6549-6550; 0x1001 = 14",
        K,
        DISPATCH,
    ),
    st(
        "5-1",
        "Darkness Rising",
        Trigger::Talk(&[talk(NAJI, 721)]),
        NONE,
        Outcome::Always,
        "See Naji at the President's Office for the briefing.",
        "Karst and Volker brief you on Fei'Yin. Obtained key item: New Fei'Yin Seal.",
        &BASTOK_BUSY,
        "237/721 (player block; Lucius, Karst, Naji, Volker) msgs 7840-7856",
        NEW_SEAL,
        K,
    ),
    st(
        "5-1",
        "Darkness Rising",
        Trigger::Scene(&[talk(ZEID, 1)]),
        NONE,
        Outcome::Always,
        "Cross Ranguemont Pass and the Beaucedine Glacier to the ruins of Fei'Yin.",
        "At Fei'Yin's entrance you meet a dark knight and Lion.",
        &[],
        "204/1 (EventDirector; Lion, Zeid) msgs 162-177",
        K,
        K,
    ),
    st(
        "5-1",
        "Darkness Rising",
        QUBIA_BATTLE,
        NONE,
        Outcome::Always,
        "Enter The Rank 5 Mission at the Burning Circle of Qu'Bia Arena and defeat the Archlich.",
        "Archlich Taber'quoan is defeated.",
        &[],
        "206/32001 msg 7579; owned formation 4 (formations.txt, Qu'Bia Arena 206, trigger 0x010ce252, boss 0x010ce001), shared with San d'Oria's The Ruins of Fei'Yin",
        K,
        K,
    ),
    st(
        "5-1",
        "Darkness Rising",
        Trigger::Talk(&[talk(BURNING_CIRCLE, 32001)]),
        NONE,
        Outcome::Always,
        "Speak at the Burning Circle.",
        "The northern seal is broken. Obtained key item: Burnt Seal.",
        &[],
        "206/32001 (battlefield end; Zeid) msgs 7584-7591 (default parameters play this scene, event_run); engine-authored: the spent seal is the Burnt Seal (San d'Oria's name)",
        BURNT_SEAL,
        NEW_SEAL,
    ),
    st(
        "5-1",
        "Darkness Rising",
        Trigger::Talk(&[talk(NAJI, 722)]),
        NONE,
        Outcome::Always,
        "Report to Naji at the President's Office.",
        "Mission complete: Darkness Rising.",
        &BASTOK_BUSY,
        "237/722 (player block; Lucius, Karst, Volker, Naji) msgs 7857-7868",
        K,
        BURNT_SEAL,
    ),
    st(
        "5-2",
        "Xarcabard, Land of Truths",
        Trigger::Talk(&BASTOK_MENU),
        menu(15),
        Outcome::Equals(15),
        "Ask a gate guard for your next mission.",
        "Mission accepted: Xarcabard, Land of Truths.",
        &[],
        "235/1001 msg 6504 option 15; msgs 6551-6552; 0x1001 = 15",
        K,
        K,
    ),
    st(
        "5-2",
        "Xarcabard, Land of Truths",
        Trigger::Talk(&[talk(PRESIDENTS_OFFICE, 602), talk(KARST, 602)]),
        NONE,
        Outcome::Always,
        "Go to the President's Office for President Karst's briefing.",
        "Karst and Volker send you to Castle Zvahl.",
        &BASTOK_BUSY,
        "237/602 (player block; Galina, Karst, Volker, Door:Presidential Suite) msgs 7906-7923",
        K,
        K,
    ),
    st(
        "5-2",
        "Xarcabard, Land of Truths",
        Trigger::Talk(&[talk(THRONE_ROOM, 6)]),
        NONE,
        Outcome::Always,
        "Go through Xarcabard and Castle Zvahl to the Throne Room.",
        "The Shadow Lord awakens before you.",
        &[],
        "165/6 (Throne Room, Ore Door, Shadow Lord, Zeid) msgs 7591-7612",
        K,
        K,
    ),
    st(
        "5-2",
        "Xarcabard, Land of Truths",
        THRONE_BATTLE,
        NONE,
        Outcome::Always,
        "Enter The Shadow Lord Battle at the Throne Room and defeat the Shadow Lord.",
        "The Shadow Lord is defeated.",
        &[],
        "165/32000 msg 7583; owned formation 5 (formations.txt, Throne Room 165, trigger 0x010a50d9, two forms 0x010a5001/0x010a5002), shared with San d'Oria's The Shadow Lord",
        K,
        K,
    ),
    st(
        "5-2",
        "Xarcabard, Land of Truths",
        Trigger::Talk(&[talk(THRONE_ROOM, 7)]),
        NONE,
        Outcome::Always,
        "Speak at the Throne Room.",
        "The Shadow Lord was Raogrimm.",
        &[],
        "165/7 (Shadow Lord, Zeid, Raogrimm, Cornelia) msgs 7613-7640",
        K,
        K,
    ),
    st(
        "5-2",
        "Xarcabard, Land of Truths",
        Trigger::Talk(&[talk(PRESIDENTS_OFFICE, 603), talk(KARST, 603)]),
        NONE,
        Outcome::Always,
        "Report to the President's Office in the Metalworks.",
        "Mission complete: Xarcabard, Land of Truths. You are now Bastok rank 6.",
        &BASTOK_BUSY,
        "237/603 (Door:President's Office; Karst, Volker, Cid) msgs 7924-7946",
        K,
        K,
    ),
];

const GATE_4_BUSY: [Talk; 4] = gates(197, 232, 150, 163);
const GATE_5_1: [Talk; 4] = gates(205, 236, 153, 168);
const GATE_5_1_REMIND: [Talk; 4] = gates(206, 237, 154, 169);
const GATE_5_2: [Talk; 4] = gates(210, 241, 157, 173);
const GATE_5_2_REMIND: [Talk; 4] = gates(211, 242, 158, 174);

/// Gate N3: Windurst rank 4 (Magicite, 4-1; menu option 13).
const WINDURST_4: [Step; 9] = [
    st(
        "4-1",
        "Magicite",
        Trigger::Talk(&[talk(WINDURST_JEUNO.door, WINDURST_JEUNO.door_event)]),
        NONE,
        Outcome::Equals(1),
        "Report to the Windurstian Embassy in Ru'Lude Gardens for a special mission.",
        "Mission accepted: Magicite. Obtained key item: Archducal Audience Permit.",
        &[talk(WINDURST_JEUNO.staff, WINDURST_JEUNO.before)],
        "243/131 (Door:Windurstian Emb.; Heimji-Keimji, Pakh Jatalfih) msgs 10062-10090; 0x1001 = 1 on accepting (event_run); 241/114 msg 7632 option 13; 243/50 msg 10059",
        ARCHDUCAL,
        K,
    ),
    st(
        "4-1",
        "Magicite",
        Trigger::Talk(&[talk(AUDIENCE_CHAMBER, 128)]),
        NONE,
        Outcome::Always,
        "Present the permit at the Audience Chamber in Ru'Lude Gardens.",
        "The archduke asks for the three magicites. Obtained key item: Letter to Aldo.",
        &[talk(WINDURST_JEUNO.staff, WINDURST_JEUNO.permit)],
        "243/128 msgs 10098-10115 (as Bastok 4-1); 243/134 msg 10093",
        ALDO_LETTER,
        ARCHDUCAL,
    ),
    st(
        "4-1",
        "Magicite",
        Trigger::Talk(&[talk(ALDO, 152)]),
        NONE,
        Outcome::Always,
        "Deliver the archduke's dispatch to Aldo of the Tenshodo in Lower Jeuno.",
        "Aldo tells you where the magicite lies. Obtained key item: Silver Bell.",
        &[talk(WINDURST_JEUNO.staff, WINDURST_JEUNO.audience)],
        "245/152 msgs 7143-7169 (as Bastok 4-1); 243/137 msgs 10120-10121",
        BELL,
        ALDO_LETTER,
    ),
    st(
        "4-1",
        "Magicite",
        Trigger::Talk(&[talk(ALTAR_MAGICITE, 44)]),
        [0, 3, 0, 0, 0, 0, 0, 0],
        Outcome::Always,
        "Find the magicite in the Yagudo's Altar Room in Castle Oztroja.",
        "You find the magicite of the Altar Room.",
        &[talk(ALDO, 161)],
        "152/44: Windurst's Star Sibyl and Karaha-Baruha flashback, with Toraimarai Canal169, Castle Oztroja151 and Heavens Tower242 scene switches. Parameter 1 = 3 selects the shared 152/42 pickup ending. The zero-parameter graphical fixture reached teardown after 33 flashback pages; full-branch capture, actor placement and motion fidelity remain to verify; 245/161 reminder",
        K,
        K,
    ),
    st(
        "4-1",
        "Magicite",
        Trigger::Talk(&[talk(MONASTIC_MAGICITE, 1)]),
        NONE,
        Outcome::Always,
        "Find the magicite in the Orcs' Monastic Cavern beyond Davoi.",
        "You find the magicite of the Monastic Cavern.",
        &[talk(ALDO, 161)],
        "150/1 msgs 7268-7277 (as Bastok 4-1)",
        K,
        K,
    ),
    st(
        "4-1",
        "Magicite",
        Trigger::Talk(&[talk(QULUN_MAGICITE, 0)]),
        NONE,
        Outcome::Always,
        "Find the magicite in the Quadav's Qulun Dome beyond Beadeaux.",
        "You find the magicite of Qulun Dome.",
        &[talk(ALDO, 161)],
        "148/0 msgs 7216-7250 (Qulun Dome's only magicite event; it holds the Raogrimm flashback)",
        K,
        K,
    ),
    st(
        "4-1",
        "Magicite",
        Trigger::Talk(&[talk(AUDIENCE_CHAMBER, 60)]),
        NONE,
        Outcome::Always,
        "Report the three magicites to the archduke in Ru'Lude Gardens.",
        "Word comes that each nation's leader was attacked; the archduke sends you back to your embassy.",
        &[talk(ALDO, 161)],
        "243/60 msgs 10122-10139 (as Bastok 4-1)",
        K,
        BELL,
    ),
    st(
        "4-1",
        "Magicite",
        Trigger::Talk(&[talk(WINDURST_JEUNO.staff, WINDURST_JEUNO.back)]),
        NONE,
        Outcome::Always,
        "Return to Pakh Jatalfih at the Windurstian Embassy.",
        "Mission complete: Magicite. You are now Windurst rank 5. Obtained key item: Embassy Dispatch.",
        &[],
        "243/37 (Pakh Jatalfih) msgs 10161-10163",
        DISPATCH,
        K,
    ),
    st(
        "4-1",
        "Magicite",
        Trigger::Talk(&[talk(VESTAL_CHAMBER, 166)]),
        NONE,
        Outcome::Always,
        "Take the dispatch to the Star Sibyl in Heavens Tower.",
        "Mission complete: Magicite. You are now Windurst rank 5.",
        &[
            talk(WINDURST_JEUNO.staff, WINDURST_JEUNO.after),
            GATE_4_BUSY[0],
            GATE_4_BUSY[1],
            GATE_4_BUSY[2],
            GATE_4_BUSY[3],
        ],
        "242/166 (Door:Vestal Chamber; Semih Lafihna, Star Sibyl, Rukususu) msgs 389-414 (the next rank's offer; 0x1001 is not read); 241/197 msg 7855; 243/57 msg 10164",
        K,
        DISPATCH,
    ),
];

/// Gate N3: Windurst rank 5 (5-1 The Final Seal, 5-2 The Shadow Awaits),
/// the same two shared battlefields as Bastok's rank 5.
const WINDURST_5: [Step; 12] = [
    st(
        "5-1",
        "The Final Seal",
        Trigger::Talk(&GATE_5_1),
        NONE,
        Outcome::Always,
        "Ask a gatehouse captain for your next mission.",
        "Mission accepted: The Final Seal.",
        &[],
        "241/205 msgs 7867-7869; 241/114 msg 7632 option 14 (also 238/236, 239/153, 240/168)",
        K,
        DISPATCH,
    ),
    st(
        "5-1",
        "The Final Seal",
        Trigger::Talk(&[talk(VESTAL_CHAMBER, 191)]),
        NONE,
        Outcome::Always,
        "Receive your orders from the Star Sibyl in Heavens Tower.",
        "The Star Sibyl sends you to Fei'Yin. Obtained key item: New Fei'Yin Seal.",
        &GATE_5_1_REMIND,
        "242/191 (Door:Vestal Chamber; Star Sibyl) msgs 420-425",
        NEW_SEAL,
        K,
    ),
    st(
        "5-1",
        "The Final Seal",
        Trigger::Scene(&[talk(ZEID, 1)]),
        NONE,
        Outcome::Always,
        "Cross Ranguemont Pass and the Beaucedine Glacier to the ruins of Fei'Yin.",
        "At Fei'Yin's entrance you meet a dark knight and Lion.",
        &[],
        "204/1 msgs 162-177 (as Bastok 5-1)",
        K,
        K,
    ),
    st(
        "5-1",
        "The Final Seal",
        QUBIA_BATTLE,
        NONE,
        Outcome::Always,
        "Enter The Rank 5 Mission at the Burning Circle of Qu'Bia Arena and defeat the Archlich.",
        "Archlich Taber'quoan is defeated.",
        &[],
        "206/32001 msg 7579; owned formation 4 (as Bastok 5-1)",
        K,
        K,
    ),
    st(
        "5-1",
        "The Final Seal",
        Trigger::Talk(&[talk(BURNING_CIRCLE, 32001)]),
        NONE,
        Outcome::Always,
        "Speak at the Burning Circle.",
        "The northern seal is broken. Obtained key item: Burnt Seal.",
        &[],
        "206/32001 msgs 7584-7591 (as Bastok 5-1)",
        BURNT_SEAL,
        NEW_SEAL,
    ),
    st(
        "5-1",
        "The Final Seal",
        Trigger::Talk(&[talk(VESTAL_CHAMBER, 192)]),
        NONE,
        Outcome::Always,
        "Report to the Star Sibyl in Heavens Tower.",
        "Mission complete: The Final Seal.",
        &GATE_5_1_REMIND,
        "242/192 (Door:Vestal Chamber; Semih Lafihna, Star Sibyl) msgs 426-433",
        K,
        BURNT_SEAL,
    ),
    st(
        "5-2",
        "The Shadow Awaits",
        Trigger::Talk(&GATE_5_2),
        NONE,
        Outcome::Always,
        "Ask a gatehouse captain for your next mission.",
        "Mission accepted: The Shadow Awaits.",
        &[],
        "241/210 msgs 7878-7879; 241/114 msg 7632 option 15 (also 238/241, 239/157, 240/173)",
        K,
        K,
    ),
    st(
        "5-2",
        "The Shadow Awaits",
        Trigger::Talk(&[talk(VESTAL_CHAMBER, 214)]),
        NONE,
        Outcome::Always,
        "Receive your orders from the Star Sibyl in Heavens Tower.",
        "The Star Sibyl sends you to Castle Zvahl.",
        &GATE_5_2_REMIND,
        "242/214 (Door:Vestal Chamber; Star Sibyl, Semih Lafihna) msgs 474-480",
        K,
        K,
    ),
    st(
        "5-2",
        "The Shadow Awaits",
        Trigger::Talk(&[talk(THRONE_ROOM, 6)]),
        NONE,
        Outcome::Always,
        "Go through Xarcabard and Castle Zvahl to the Throne Room.",
        "The Shadow Lord awakens before you.",
        &[],
        "165/6 msgs 7591-7612 (as Bastok 5-2)",
        K,
        K,
    ),
    st(
        "5-2",
        "The Shadow Awaits",
        THRONE_BATTLE,
        NONE,
        Outcome::Always,
        "Enter The Shadow Lord Battle at the Throne Room and defeat the Shadow Lord.",
        "The Shadow Lord is defeated.",
        &[],
        "165/32000 msg 7583; owned formation 5 (as Bastok 5-2)",
        K,
        K,
    ),
    st(
        "5-2",
        "The Shadow Awaits",
        Trigger::Talk(&[talk(THRONE_ROOM, 7)]),
        NONE,
        Outcome::Always,
        "Speak at the Throne Room.",
        "The Shadow Lord was Raogrimm.",
        &[],
        "165/7 msgs 7613-7640 (as Bastok 5-2)",
        K,
        K,
    ),
    st(
        "5-2",
        "The Shadow Awaits",
        Trigger::Talk(&[talk(VESTAL_CHAMBER, 216)]),
        NONE,
        Outcome::Always,
        "Report to the Star Sibyl in Heavens Tower.",
        "Mission complete: The Shadow Awaits. You are now Windurst rank 6.",
        &GATE_5_2_REMIND,
        "242/216 (Door:Vestal Chamber; Star Sibyl) msgs 483-485",
        K,
        K,
    ),
];

// --- Gate N5: ranks 6 and 7 --------------------------------------------------
/// Bastok Mines (234): Ore Street's Medicine Eagle, the off-limits area's
/// guard Tall Mountain, and Gumbah (Werei's friend).
pub const MEDICINE_EAGLE: Npc = npc(234, 0x00f, "Medicine Eagle");
pub const TALL_MOUNTAIN: Npc = npc(234, 0x029, "Tall Mountain");
pub const GUMBAH: Npc = npc(234, 0x004, "Gumbah");
/// Zeruhn Mines (172): the foreman Drake Fang.
pub const DRAKE_FANG: Npc = npc(172, 0x058, "Drake Fang").at([-77.0, 0.0, 59.1]);
/// Norg (252): Gilgamesh.
pub const GILGAMESH: Npc = npc(252, 0x003, "Gilgamesh");
/// Port Bastok (236): Hilda of the Steaming Sheep.
pub const HILDA: Npc = npc(236, 0x040, "Hilda");
/// Full Moon Fountain (170): Ajido-Marujido (the speaker of the area's
/// DIRECTOR event 50). ENGINE: he stands beside the [`FOUNTAIN_SPIRAL`].
pub const AJIDO_FOUNTAIN: Npc = npc(170, 0x09c, "Ajido-Marujido").at([-300.257, -9.5, -260.069]);
/// Full Moon Fountain: the Moon Spiral that leads to its battlefield
/// (LandSandBoat's MS_Entrance and its npc_list spot).
pub const FOUNTAIN_SPIRAL: Npc = npc(170, 0x08e, "Moon Spiral").at([-303.257, -9.5, -260.069]);

/// Gate N5: the engine-authored character level of rank 6's fights (the
/// monsters of Ifrit's Cauldron, the four Cardian aces lv 58-60 and the
/// four Yagudo champions lv 58-61, fought with the five campaign companions)
/// and rank 7 (no fight is ordered; the level sizes the walk's character).
pub const RANK_SIX_LEVEL: u8 = 60;
pub const RANK_SEVEN_LEVEL: u8 = 65;

const MOONPEBBLE: &[KeyItem] = &[KeyItem::AltepaMoonpebble];
const WEREI_LETTER: &[KeyItem] = &[KeyItem::LetterFromWerei];
const LAB_KEY: &[KeyItem] = &[KeyItem::LaboratoryKey];

/// Gate N5: Bastok rank 6 (6-1 Return of the Talekeeper, 6-2 The Pirates'
/// Cove). Guard menu options 16 and 17 (235/1001 msg 6504).
const BASTOK_6: [Step; 11] = [
    st(
        "6-1",
        "Return of the Talekeeper",
        Trigger::Talk(&BASTOK_MENU),
        menu(16),
        Outcome::Equals(16),
        "Ask a gate guard for your next mission.",
        "Mission accepted: Return of the Talekeeper.",
        &[],
        "235/1001 (also 234, 236, 237) msg 6504 option 16; msgs 8144-8146; 0x1001 = 16",
        K,
        K,
    ),
    st(
        "6-1",
        "Return of the Talekeeper",
        Trigger::Talk(&[talk(MEDICINE_EAGLE, 180)]),
        NONE,
        Outcome::Always,
        "Talk to Medicine Eagle on Ore Street in the Bastok Mines.",
        "Medicine Eagle tells you how the new Talekeeper arrived.",
        &BASTOK_BUSY,
        "234/180 (player block; Medicine Eagle, Deidogg, Echo Hawk, Gerbaum, Detzo) msgs 11474-11498",
        K,
        K,
    ),
    st(
        "6-1",
        "Return of the Talekeeper",
        Trigger::Talk(&[talk(DRAKE_FANG, 200)]),
        NONE,
        Outcome::Always,
        "See Drake Fang in the Zeruhn Mines about the Altepa expedition.",
        "Iron Eater sends you to the Altepa Desert to test the Talekeeper's story.",
        &[talk(MEDICINE_EAGLE, 181)],
        "172/200 (player block; Drake Fang, Iron Eater) msgs 7356-7367; 234/181 msg 11498",
        K,
        K,
    ),
    st(
        "6-1",
        "Return of the Talekeeper",
        Trigger::Defeat {
            zone: 125,
            name: "Sphinx",
        },
        NONE,
        Outcome::Always,
        "Examine the ??? by the Revelation Rock of the western Altepa Desert and defeat the two Sphinxes it calls.",
        "The Sphinxes fall, and you find a genuine moonpebble by the Revelation Rock. Obtained key item: Altepa Moonpebble.",
        &[talk(DRAKE_FANG, 201)],
        "172/200 msgs 7362-7363; 234/180 msg 11482; LandSandBoat: the ??? at (-325, 0, -111) calls the Eastern and the Western Sphinx and gives the moonpebble once both have fallen; ENGINE: their fall gives it (formation 22); 172/201 msg 7367",
        MOONPEBBLE,
        K,
    ),
    st(
        "6-1",
        "Return of the Talekeeper",
        Trigger::Talk(&[talk(TALL_MOUNTAIN, 182)]),
        NONE,
        Outcome::Always,
        "Take the moonpebble to Tall Mountain in the Mines District's off-limits area.",
        "Mission complete: Return of the Talekeeper. The false Talekeeper flees Bastok.",
        &[talk(DRAKE_FANG, 201)],
        "234/182 (player block; Gumbah, Tall Mountain, Iron Eater, Gabbot, Povall) msgs 11499-11540",
        K,
        MOONPEBBLE,
    ),
    st(
        "6-2",
        "The Pirates' Cove",
        Trigger::Talk(&BASTOK_MENU),
        menu(17),
        Outcome::Equals(17),
        "Ask a gate guard for your next mission.",
        "Mission accepted: The Pirates' Cove.",
        &[],
        "235/1001 msg 6504 option 17; msgs 8147-8149 (the Norg posting; see Naji); 0x1001 = 17",
        K,
        K,
    ),
    st(
        "6-2",
        "The Pirates' Cove",
        Trigger::Talk(&[talk(NAJI, 761)]),
        NONE,
        Outcome::Always,
        "See Naji at the President's Office for the Norg briefing.",
        "Naji and Ayame send you to Norg as a trade emissary.",
        &BASTOK_BUSY,
        "237/761 (player block; Naji, Ayame) msgs 8618-8636",
        K,
        K,
    ),
    st(
        "6-2",
        "The Pirates' Cove",
        Trigger::Talk(&[talk(GILGAMESH, 98)]),
        NONE,
        Outcome::Always,
        "Travel to Norg and meet with its leader, Gilgamesh.",
        "Gilgamesh asks for the prize of a beast from the lava falls.",
        &[],
        "252/98 (player block; Gilgamesh) msgs 10368-10375 (an item thrown into the lava falls of Ifrit's Cauldron calls a monster that holds the prize)",
        K,
        K,
    ),
    st(
        "6-2",
        "The Pirates' Cove",
        Trigger::Defeat {
            zone: 205,
            name: "Salamander",
        },
        NONE,
        Outcome::Always,
        "Examine the ??? at the lava falls of Ifrit's Cauldron with an Adaman Ore in hand, and defeat Salamander and Magma for their prize.",
        "The beast falls; you take its prize for Gilgamesh.",
        &[],
        "252/98 msgs 10373-10374 (the beast of Ifrit's Cauldron, zone 205); LandSandBoat: Adaman Ore traded to the ??? at (171, 0, -25) calls Salamander and Magma, which drop the Frag Rock; ENGINE: the ore is taken with the victory, and their fall gives the prize itself (formation 23)",
        K,
        K,
    ),
    st(
        "6-2",
        "The Pirates' Cove",
        Trigger::Talk(&[talk(GILGAMESH, 99)]),
        NONE,
        Outcome::Always,
        "Bring the beast's prize to Gilgamesh in Norg.",
        "Ayame hands over the president's document, and the Norg errand is done.",
        &[],
        "252/99 (player block; Gilgamesh, Ayame) msgs 10376-10395 (the prize handed over; the assignment in Norg ends; report to Naji)",
        K,
        K,
    ),
    st(
        "6-2",
        "The Pirates' Cove",
        Trigger::Talk(&[talk(NAJI, 762)]),
        NONE,
        Outcome::Always,
        "Report to Naji at the President's Office.",
        "Mission complete: The Pirates' Cove. You are now Bastok rank 7.",
        &BASTOK_BUSY,
        "237/762 (player block; Naji, Ayame) msgs 8637-8646",
        K,
        K,
    ),
];

/// Gate N5: Bastok rank 7 (7-1 The Final Image, 7-2 On My Way). Guard menu
/// options 18 and 19.
const BASTOK_7: [Step; 10] = [
    st(
        "7-1",
        "The Final Image",
        Trigger::Talk(&BASTOK_MENU),
        menu(18),
        Outcome::Equals(18),
        "Ask a gate guard for your next mission.",
        "Mission accepted: The Final Image.",
        &[],
        "235/1001 msg 6504 option 18; msgs 8150-8151; 0x1001 = 18",
        K,
        K,
    ),
    st(
        "7-1",
        "The Final Image",
        Trigger::Talk(&[talk(CID, 763)]),
        NONE,
        Outcome::Always,
        "See Cid in the Metalworks for your orders.",
        "Cid sends you to Ro'Maeve for ancient cermet.",
        &BASTOK_BUSY,
        "237/763 (player block; Cid) msgs 8647-8652",
        K,
        K,
    ),
    st(
        "7-1",
        "The Final Image",
        Trigger::Defeat {
            zone: 122,
            name: "Mokkurkalfi",
        },
        NONE,
        Outcome::Always,
        "Go through the Sanctuary of Zi'Tah to Ro'Maeve, examine the ??? among its ruins and defeat the two Mokkurkalfi it calls.",
        "The Mokkurkalfi fall, and you gather cermet from the ruins of Ro'Maeve.",
        &[],
        "237/763 msg 8651 (the cermet is a message item; Ro'Maeve 122's owned events order no fight and hold no client event for it); LandSandBoat: the ??? at (102, -4, -114) calls two Mokkurkalfi and gives the cermet once they have fallen; ENGINE: their fall gives it (formation 24)",
        K,
        K,
    ),
    st(
        "7-1",
        "The Final Image",
        Trigger::Talk(&[talk(CID, 764)]),
        NONE,
        Outcome::Always,
        "Bring the cermet to Cid in the Metalworks.",
        "Mission complete: The Final Image. Cornelia and Gumbah ask about Werei.",
        &BASTOK_BUSY,
        "237/764 (player block; Cid, Raibaht, Cornelia, Gumbah) msgs 8653-8699",
        K,
        K,
    ),
    st(
        "7-2",
        "On My Way",
        Trigger::Talk(&BASTOK_MENU),
        menu(19),
        Outcome::Equals(19),
        "Ask a gate guard for your next mission.",
        "Mission accepted: On My Way.",
        &[],
        "235/1001 msg 6504 option 19; msgs 8152-8153; 0x1001 = 19",
        K,
        K,
    ),
    st(
        "7-2",
        "On My Way",
        Trigger::Talk(&[talk(PRESIDENTS_OFFICE, 765), talk(KARST, 765)]),
        NONE,
        Outcome::Always,
        "Go to the President's Office for President Karst's orders.",
        "Karst and Cornelia send you to Hilda at the Steaming Sheep.",
        &BASTOK_BUSY,
        "237/765 (player block; Franziska, Karst, Cornelia, Door:Cornelia's Room) msgs 8700-8728",
        K,
        K,
    ),
    st(
        "7-2",
        "On My Way",
        Trigger::Talk(&[talk(HILDA, 255)]),
        NONE,
        Outcome::Always,
        "Ask Hilda at the Steaming Sheep in Port Bastok about Hani.",
        "Hilda says Hani left for the Palborough Mines.",
        &BASTOK_BUSY,
        "236/255 (player block; Hilda) msgs 8432-8435",
        K,
        K,
    ),
    st(
        "7-2",
        "On My Way",
        ON_MY_WAY_FIGHT,
        NONE,
        Outcome::Always,
        "Follow Hani through the Palborough Mines to the Waughroon Shrine, and win the battle On My Way at its Burning Circle.",
        "The Quadav hold Hani; you take his letter from Werei to deliver. Obtained key item: Letter from Werei.",
        &[talk(HILDA, 255)],
        "236/255 msg 8434; 237/766 msg 8730, msg 8732; LandSandBoat: the prize of the Waughroon Shrine's battlefield On My Way (`bcnm`)",
        WEREI_LETTER,
        K,
    ),
    st(
        "7-2",
        "On My Way",
        Trigger::Talk(&[talk(GUMBAH, 177)]),
        NONE,
        Outcome::Always,
        "Deliver Werei's letter to Gumbah (Bastok Mines).",
        "Gumbah reads Werei's letter.",
        &BASTOK_BUSY,
        "234/177 (player block; Gumbah, Werei, Cornelia) msgs 11541-11565; 237/766 msgs 8732-8733",
        K,
        WEREI_LETTER,
    ),
    st(
        "7-2",
        "On My Way",
        Trigger::Talk(&[talk(PRESIDENTS_OFFICE, 766), talk(KARST, 766)]),
        NONE,
        Outcome::Always,
        "Report to President Karst at the President's Office.",
        "Mission complete: On My Way. You are now Bastok rank 8.",
        &BASTOK_BUSY,
        "237/766 (player block; Karst) msgs 8730-8733",
        K,
        WEREI_LETTER,
    ),
];

const GATE_6_1: [Talk; 4] = gates(557, 700, 350, 451);
const GATE_6_1_REMIND: [Talk; 4] = gates(558, 701, 351, 452);
const GATE_6_2: [Talk; 4] = gates(562, 705, 355, 463);
const GATE_6_2_REMIND: [Talk; 4] = gates(563, 706, 356, 464);

/// Gate N5: the owned battlefield opponents fought as Defeat steps (area
/// hostiles of the N5 catalog overlay, `nation-enemies.txt`).
/// Full Moon Fountain's four Cardian aces (rows 4-7 of slot 6890) and Balga's
/// Dais' four Yagudo champions (rows 7-10 of slot 6866).
pub const FOUNTAIN_ACES: [&str; 4] = [
    "Ace of Cups",
    "Ace of Batons",
    "Ace of Swords",
    "Ace of Coins",
];
pub const BALGA_CHAMPIONS: [&str; 4] = [
    "Buu Xolo the Bloodfaced",
    "Nuu Kofu the Gentle",
    "Juu Zeni the Poisonmist",
    "Chaa Paqa the Profound",
];

macro_rules! ace {
    ($name:literal, $log:literal) => {
        st(
            "6-1",
            "Full Moon Fountain",
            Trigger::Defeat {
                zone: 170,
                name: $name,
            },
            NONE,
            Outcome::Always,
            "Enter the battlefield at the Moon Spiral of Full Moon Fountain and defeat the Cardian aces.",
            $log,
            &[talk(HAKKURU_RINKURU, 459)],
            "Full Moon Fountain (170) owned entity rows 4-7 (slot 6890): Ace of Cups/Batons/Swords/Coins; 194/71 (the Cardians guard their territory); engine-authored: the owned battlefield's four aces as area hostiles of the baked Full Moon Fountain, one Defeat step each",
            K,
            K,
        )
    };
}
macro_rules! champion {
    ($name:literal, $log:literal) => {
        st(
            "6-2",
            "Saintly Invitation",
            Trigger::Defeat {
                zone: 146,
                name: $name,
            },
            NONE,
            Outcome::Always,
            "Win the contest at Balga's Dais against the Yagudo champions.",
            $log,
            &GATE_6_2_REMIND,
            "242/310 msg 8161; Balga's Dais (146) owned entity rows 7-10 (slot 6866); engine-authored: the four champions as area hostiles of the N5 Balga's Dais, one Defeat step each",
            K,
            K,
        )
    };
}

/// Gate N5: Windurst rank 6 (6-1 Full Moon Fountain, 6-2 Saintly
/// Invitation). Gatehouse menu options 16 and 17 (241/114 msg 7632).
const WINDURST_6: [Step; 17] = [
    st(
        "6-1",
        "Full Moon Fountain",
        Trigger::Talk(&GATE_6_1),
        NONE,
        Outcome::Always,
        "Ask a gatehouse captain for your next mission.",
        "Mission accepted: Full Moon Fountain.",
        &[],
        "241/557 msgs 9379-9380; 241/114 msg 7632 option 16 (also 238/700, 239/350, 240/451)",
        K,
        K,
    ),
    st(
        "6-1",
        "Full Moon Fountain",
        Trigger::Talk(&[talk(HAKKURU_RINKURU, 456)]),
        NONE,
        Outcome::Always,
        "Go to the Orastery in Port Windurst.",
        "Ajido-Marujido sends you to the laboratory below the southwest tower. Obtained key item: Laboratory Key.",
        &GATE_6_1_REMIND,
        "240/456 (Hakkuru-Rinkuru, Kuroido-Moido, Ajido-Marujido and the Orastery mages) msgs 12241-12247",
        LAB_KEY,
        K,
    ),
    st(
        "6-1",
        "Full Moon Fountain",
        Trigger::Talk(&[talk(LABORATORY_GATE, 68)]),
        NONE,
        Outcome::Always,
        "Find the laboratory below West Sarutabaruta's southwest tower and work its switch.",
        "You work the laboratory switch, and the magic towers come to life.",
        &[talk(HAKKURU_RINKURU, 457)],
        "194/68 (the laboratory gate, Outer Horutoto Ruins); 240/456 msgs 12243-12244; the four Jacks at the gate are fought first (the step before, formation 26)",
        K,
        LAB_KEY,
    ),
    st(
        "6-1",
        "Full Moon Fountain",
        Trigger::Talk(&[talk(HAKKURU_RINKURU, 459)]),
        NONE,
        Outcome::Always,
        "Report to the Orastery in Port Windurst.",
        "Ajido-Marujido has left for the central tower; find him.",
        &[talk(HAKKURU_RINKURU, 457)],
        "240/459 (Hakkuru-Rinkuru) msgs 12252-12253",
        K,
        K,
    ),
    ace!("Ace of Cups", "The Ace of Cups is defeated (1 of 4)."),
    ace!("Ace of Batons", "The Ace of Batons is defeated (2 of 4)."),
    ace!("Ace of Swords", "The Ace of Swords is defeated (3 of 4)."),
    ace!("Ace of Coins", "The Ace of Coins is defeated (4 of 4)."),
    st(
        "6-1",
        "Full Moon Fountain",
        Trigger::Talk(&[talk(AJIDO_FOUNTAIN, 50)]),
        NONE,
        Outcome::Always,
        "Find Ajido-Marujido at Full Moon Fountain.",
        "At the fountain, Semih Lafihna takes Ajido-Marujido into custody.",
        &[],
        "170/50 (DIRECTOR; Ajido-Marujido, Semih Lafihna, the Sibyl Guards) msgs 7208-7219",
        K,
        K,
    ),
    st(
        "6-1",
        "Full Moon Fountain",
        Trigger::Talk(&[talk(HAKKURU_RINKURU, 461)]),
        NONE,
        Outcome::Always,
        "Return to the Orastery in Port Windurst.",
        "Mission complete: Full Moon Fountain. The Orastery's minister is in custody.",
        &[],
        "240/461 (Hakkuru-Rinkuru) msgs 12256-12257",
        K,
        K,
    ),
    st(
        "6-2",
        "Saintly Invitation",
        Trigger::Talk(&GATE_6_2),
        NONE,
        Outcome::Always,
        "Ask a gatehouse captain for your next mission.",
        "Mission accepted: Saintly Invitation.",
        &[],
        "241/562 msgs 9390-9391; 241/114 msg 7632 option 17 (also 238/705, 239/355, 240/463)",
        K,
        K,
    ),
    st(
        "6-2",
        "Saintly Invitation",
        Trigger::Talk(&[talk(VESTAL_CHAMBER, 310)]),
        NONE,
        Outcome::Always,
        "Answer the Star Sibyl's summons in Heavens Tower.",
        "The Star Sibyl sends you to the Yagudo's contest at Balga's Dais.",
        &GATE_6_2_REMIND,
        "242/310 (Door:Vestal Chamber; Star Sibyl, Apururu) msgs 8143-8165 (either answer continues; 0x1001 is not read)",
        K,
        K,
    ),
    champion!("Buu Xolo the Bloodfaced", "Buu Xolo the Bloodfaced is defeated (1 of 4)."),
    champion!("Nuu Kofu the Gentle", "Nuu Kofu the Gentle is defeated (2 of 4)."),
    champion!("Juu Zeni the Poisonmist", "Juu Zeni the Poisonmist is defeated (3 of 4)."),
    champion!("Chaa Paqa the Profound", "Chaa Paqa the Profound is defeated (4 of 4)."),
    st(
        "6-2",
        "Saintly Invitation",
        Trigger::Talk(&[talk(VESTAL_CHAMBER, 312)]),
        NONE,
        Outcome::Always,
        "Report to the Star Sibyl in Heavens Tower.",
        "Mission complete: Saintly Invitation. You are now Windurst rank 7.",
        &GATE_6_2_REMIND,
        "242/312 (Door:Vestal Chamber; Star Sibyl) msgs 8171-8174",
        K,
        K,
    ),
];

/// Quicksand Caves (208): the statue of the Talekeeper (the '???' of event
/// 11, where its script poses it) and Zeid at the mural (event 10's pose).
pub const TALEKEEPER_STATUE: Npc = npc(208, 0x22a, "???").at([-470.1, 1.0, 619.9]);
pub const ZEID_MURAL: Npc = npc(208, 0x21d, "Zeid").at([-539.0, 0.0, -418.3]);
/// Kuftal Tunnel (174): the '???' over the buried piece of wood (event 12;
/// event 13's player pose).
pub const KUFTAL_WOOD: Npc = npc(174, 0x174, "???").at([-27.7, 9.8, -183.3]);
/// Toraimarai Canal (169): the Animastery's Tome of Magic (event 69's
/// player pose).
pub const ANIMASTERY_TOME: Npc = npc(169, 0x188, "Tome of Magic").at([142.0, -13.0, -14.1]);
/// Windurst Waters (238): Kerutoto of the Rhinostery; Kazham (250): Vanono
/// and Romaa Mihgo; the Temple of Uggalepih (159): Rukususu (event 23's
/// pose).
pub const KERUTOTO: Npc = npc(238, 0x02f, "Kerutoto");
pub const VANONO: Npc = npc(250, 0x017, "Vanono");
pub const ROMAA_MIHGO: Npc = npc(250, 0x03b, "Romaa Mihgo");
/// The Cermet Door of Delkfutt's basement the San d'Orian ambassador is behind
/// (San d'Oria 3-3, `nation_mission::appointment`).
pub const AMBASSADOR_DOOR: Npc = npc(184, 0x118, "Cermet Door");
/// The Granite Door of the room Rukususu reads in (`_4fx`).
pub const UGGALEPIH_DOOR: Npc = npc(159, 0x1ae, "Granite Door").at([340.0, 0.0, 329.0]);
/// Whether locked door `id` lets out someone who stands behind it: Windurst
/// 7-2's scene may set the player down in Rukususu's room (LandSandBoat's
/// door has an exit event north of z 332).
pub fn opens_from_inside(id: u32, feet: glam::Vec3) -> bool {
    id == UGGALEPIH_DOOR.id && feet.z > 332.0 && (feet.x - 340.0).abs() < 12.0
}
pub const RUKUSUSU_TEMPLE: Npc = npc(159, 0x1b1, "Rukususu").at([339.1, 0.0, 334.1]);

/// Gate N5: rank 8's fights (the three Antica of 8-1, lv 62-64, with the five
/// campaign companions).
pub const RANK_EIGHT_LEVEL: u8 = 65;
/// Gate N5: Quicksand Caves' three Antica (rows 3-5 of slot 6928).
pub const QUICKSAND_ANTICA: [&str; 3] = ["Centurio IV-VII", "Triarius IV-XIV", "Princeps IV-XLV"];

macro_rules! antica {
    ($name:literal, $log:literal) => {
        st(
            "8-1",
            "The Chains That Bind Us",
            Trigger::Defeat {
                zone: 208,
                name: $name,
            },
            NONE,
            Outcome::Always,
            "Defeat the Antica at the Talekeeper's statue (Quicksand Caves).",
            $log,
            &BASTOK_BUSY,
            "Quicksand Caves (208) owned entity rows 3-5 (slot 6928): Centurio IV-VII, Triarius IV-XIV, Princeps IV-XLV; 208/11 at the statue; 208/10 msgs 7336-7337 (the Antica); engine-authored: the three as area hostiles of the N5 Quicksand Caves beside the statue, one Defeat step each",
            K,
            K,
        )
    };
}

/// Gate N5: Bastok rank 8 (8-1 The Chains That Bind Us, 8-2 Enter the
/// Talekeeper). Guard menu options 20 and 21.
const BASTOK_8: [Step; 14] = [
    st(
        "8-1",
        "The Chains That Bind Us",
        Trigger::Talk(&BASTOK_MENU),
        menu(20),
        Outcome::Equals(20),
        "Ask a gate guard for your next mission.",
        "Mission accepted: The Chains That Bind Us.",
        &[talk(GUMBAH, 177)],
        "235/1001 msg 6504 option 20; msgs 8155-8156; 0x1001 = 20",
        K,
        K,
    ),
    st(
        "8-1",
        "The Chains That Bind Us",
        Trigger::Talk(&[talk(IRON_EATER, 767)]),
        NONE,
        Outcome::Always,
        "See Iron Eater at the President's Office for the briefing.",
        "Volker sends you to the Talekeeper's statue (Quicksand Caves).",
        &BASTOK_BUSY,
        "237/767 (player block; Alois, Mukunda, Volker, Iron Eater) msgs 8734-8743",
        K,
        K,
    ),
    antica!("Centurio IV-VII", "Centurio IV-VII is defeated (1 of 3)."),
    antica!("Triarius IV-XIV", "Triarius IV-XIV is defeated (2 of 3)."),
    antica!("Princeps IV-XLV", "Princeps IV-XLV is defeated (3 of 3)."),
    st(
        "8-1",
        "The Chains That Bind Us",
        Trigger::Talk(&[talk(TALEKEEPER_STATUE, 11)]),
        NONE,
        Outcome::Always,
        "Examine the Talekeeper's statue.",
        "Zeid meets you at the Talekeeper's statue.",
        &[],
        "208/11 (player block; Zeid, an unnamed actor) msgs 7324-7331",
        K,
        K,
    ),
    st(
        "8-1",
        "The Chains That Bind Us",
        Trigger::Talk(&[talk(ZEID_MURAL, 10)]),
        NONE,
        Outcome::Always,
        "Find Zeid at the mural of the Quicksand Caves.",
        "Zeid reads Altepa's past from the mural.",
        &[],
        "208/10 (player block; Zeid) msgs 7332-7352",
        K,
        K,
    ),
    st(
        "8-1",
        "The Chains That Bind Us",
        Trigger::Talk(&[talk(IRON_EATER, 768)]),
        NONE,
        Outcome::Always,
        "Report to Iron Eater at the President's Office.",
        "Mission complete: The Chains That Bind Us.",
        &BASTOK_BUSY,
        "237/768 (player block; Iron Eater) msgs 8744-8749",
        K,
        K,
    ),
    st(
        "8-2",
        "Enter the Talekeeper",
        Trigger::Talk(&BASTOK_MENU),
        menu(21),
        Outcome::Equals(21),
        "Ask a gate guard for your next mission.",
        "Mission accepted: Enter the Talekeeper.",
        &[],
        "235/1001 msg 6504 option 21; msgs 8157-8158; 0x1001 = 21",
        K,
        K,
    ),
    st(
        "8-2",
        "Enter the Talekeeper",
        Trigger::Talk(&[talk(DRAKE_FANG, 202)]),
        NONE,
        Outcome::Always,
        "See Drake Fang in the Zeruhn Mines.",
        "Iron Eater sends you to the Kuftal Tunnel after Werei.",
        &BASTOK_BUSY,
        "172/202 (player block; Drake Fang, Iron Eater) msgs 7368-7377",
        K,
        K,
    ),
    st(
        "8-2",
        "Enter the Talekeeper",
        Trigger::Talk(&[talk(KUFTAL_WOOD, 13)]),
        NONE,
        Outcome::Always,
        "Search the Kuftal Tunnel for a sign that Werei passed.",
        "You find wood carved with Werei's writing.",
        &[talk(DRAKE_FANG, 203)],
        "174/13 (player block; an unnamed actor, Werei) msgs 7335-7343; 174/12 msgs 7331-7332; 172/203 msg 7378",
        K,
        K,
    ),
    st(
        "8-2",
        "Enter the Talekeeper",
        Trigger::Talk(&[talk(DRAKE_FANG, 204)]),
        NONE,
        Outcome::Always,
        "Bring the carved wood to Drake Fang (Zeruhn Mines).",
        "The Mines District's Galka crowd the mine entrance.",
        &[],
        "172/204 (player block; Rasmus, Lasthenes, Makarim, Drake Fang) msgs 7379-7382",
        K,
        K,
    ),
    st(
        "8-2",
        "Enter the Talekeeper",
        Trigger::Scene(&[talk(GUMBAH, 176)]),
        NONE,
        Outcome::Always,
        "Walk from the Zeruhn Mines into the Bastok Mines, where the Galka have gathered.",
        "Gumbah, now the Talekeeper, calms the Mines District's Galka. Mission complete: Enter the Talekeeper. You are now Bastok rank 9.",
        &[],
        "234/176 (player block; Gumbah, Deidogg, Echo Hawk, Medicine Eagle and the Galka of the Mines) msgs 11566-11604",
        K,
        K,
    ),
    st(
        "8-2",
        "Enter the Talekeeper",
        Trigger::Talk(&[talk(IRON_EATER, 769)]),
        NONE,
        Outcome::Always,
        "Report to Iron Eater at the President's Office.",
        "Mission complete: Enter the Talekeeper. You are now Bastok rank 9.",
        &BASTOK_BUSY,
        "237/769 (player block; Iron Eater) msgs 8750-8752",
        K,
        K,
    ),
];

const GATE_7_1: [Talk; 4] = gates(568, 710, 360, 468);
const GATE_7_1_REMIND: [Talk; 4] = gates(569, 711, 361, 469);
const GATE_7_2: [Talk; 4] = gates(573, 729, 365, 473);
const GATE_7_2_REMIND: [Talk; 4] = gates(574, 730, 366, 474);

/// Gate N5: Windurst rank 7 (7-1 The Sixth Ministry, 7-2 Awakening of the
/// Gods). Gatehouse menu options 18 and 19. No fight is ordered.
const WINDURST_7: [Step; 10] = [
    st(
        "7-1",
        "The Sixth Ministry",
        Trigger::Talk(&GATE_7_1),
        NONE,
        Outcome::Always,
        "Ask a gatehouse captain for your next mission.",
        "Mission accepted: The Sixth Ministry.",
        &[],
        "241/568 msgs 9400-9403; 241/114 msg 7632 option 18 (also 238/710, 239/360, 240/468)",
        K,
        K,
    ),
    st(
        "7-1",
        "The Sixth Ministry",
        Trigger::Talk(&[talk(TOSUKA_PORIKA, 715)]),
        NONE,
        Outcome::Always,
        "See Minister Tosuka-Porika at the Optistery in Windurst Waters.",
        "Tosuka-Porika sends you to find the Animastery, lending you Karaha-Baruha's ring.",
        &GATE_7_1_REMIND,
        "238/715 (Tosuka-Porika; Star Sibyl, Karaha-Baruha) msgs 9616-9640",
        K,
        K,
    ),
    st(
        "7-1",
        "The Sixth Ministry",
        Trigger::Talk(&[talk(ANIMASTERY_TOME, 69)]),
        NONE,
        Outcome::Always,
        "Find the Animastery in the Toraimarai Canal.",
        "In the Animastery the Star Sibyl explains Karaha-Baruha's work.",
        &[talk(TOSUKA_PORIKA, 716)],
        "169/69 (Tome of Magic; Star Sibyl, Marble Doors) msgs 7451-7467; 238/716 msgs 9641-9642",
        K,
        K,
    ),
    st(
        "7-1",
        "The Sixth Ministry",
        Trigger::Talk(&[talk(TOSUKA_PORIKA, 724)]),
        NONE,
        Outcome::Always,
        "Report to Tosuka-Porika at the Optistery.",
        "Mission complete: The Sixth Ministry.",
        &[],
        "238/724 (Tosuka-Porika) msgs 9655-9662",
        K,
        K,
    ),
    st(
        "7-2",
        "Awakening of the Gods",
        Trigger::Talk(&GATE_7_2),
        NONE,
        Outcome::Always,
        "Ask a gatehouse captain for your next mission.",
        "Mission accepted: Awakening of the Gods.",
        &[],
        "241/573 msgs 9411-9413; 241/114 msg 7632 option 19 (also 238/729, 239/365, 240/473)",
        K,
        K,
    ),
    st(
        "7-2",
        "Awakening of the Gods",
        Trigger::Talk(&[talk(LEEPE_HOPPE, 734)]),
        NONE,
        Outcome::Always,
        "See Leepe-Hoppe upstairs in the Rhinostery.",
        "Leepe-Hoppe asks you to bring back Minister Rukususu.",
        &GATE_7_2_REMIND,
        "238/734 (Leepe-Hoppe) msgs 9681-9683",
        K,
        K,
    ),
    st(
        "7-2",
        "Awakening of the Gods",
        Trigger::Talk(&[talk(KERUTOTO, 736)]),
        NONE,
        Outcome::Always,
        "Ask Kerutoto downstairs in the Rhinostery.",
        "Kerutoto senses Iru-Kuiru's spirit far to the south.",
        &[talk(LEEPE_HOPPE, 735)],
        "238/736 (Kerutoto) msgs 9686-9694; 238/735 msgs 9684-9685",
        K,
        K,
    ),
    st(
        "7-2",
        "Awakening of the Gods",
        Trigger::Talk(&[talk(VANONO, 264)]),
        NONE,
        Outcome::Always,
        "Travel to Kazham and ask after Rukususu.",
        "Vanono says Rukususu headed into the jungle by himself.",
        &[talk(KERUTOTO, 737), talk(LEEPE_HOPPE, 739)],
        "250/264 (Vanono) msgs 10456-10458; 238/739",
        K,
        K,
    ),
    st(
        "7-2",
        "Awakening of the Gods",
        Trigger::Talk(&[talk(UGGALEPIH_DOOR, 23), talk(RUKUSUSU_TEMPLE, 23)]),
        NONE,
        Outcome::Always,
        "Find Minister Rukususu in the Temple of Uggalepih: examine the Granite Door of the room he is reading in.",
        "In the Temple of Uggalepih, Rukususu reads Iru-Kuiru's books.",
        &[talk(ROMAA_MIHGO, 267)],
        "159/23 (EVENTER; Rukususu, Grav'iton) msgs 7385-7418; 250/267 msg 10464; 159/24 is the following step's nonadvancing reminder; LandSandBoat plays 23 at the Granite Door (340, 0, 331) for a Cursed Key and sets the player down inside; ENGINE: no key is asked for",
        K,
        K,
    ),
    st(
        "7-2",
        "Awakening of the Gods",
        Trigger::Talk(&[talk(LEEPE_HOPPE, 742)]),
        NONE,
        Outcome::Always,
        "Report to Leepe-Hoppe at the Rhinostery.",
        "Mission complete: Awakening of the Gods. You are now Windurst rank 8.",
        &[talk(RUKUSUSU_TEMPLE, 24)],
        "238/742 (Leepe-Hoppe, Rukususu) msgs 9703-9712",
        K,
        K,
    ),
];

// --- Gate N6: Bastok ranks 9 and 10 ------------------------------------------
/// Rabao (247): Dancing Wolf, the Bastok investigator (event 102's speaker,
/// placed beside the player's pose (9.5, -8.0, 83.1) where the shots of 102
/// and 104 look).
pub const DANCING_WOLF: Npc = npc(247, 0x03d, "Dancing Wolf").at([8.0, -8.0, 81.0]);

/// Gate N6: the engine-authored character level of rank 9 and rank 10's
/// fights (Bastok 9-2: Zeid and the Shadows of Rage in the Throne Room, owned
/// rows 7-10 of slot 6885), fought with the five campaign companions: 70, the
/// fourth limit break (Riding on the Clouds), the highest cap the trusted
/// walk fixture grants (cap 75 also needs Maat's Shattering Stars record).
pub const RANK_NINE_LEVEL: u8 = 70;
pub const RANK_TEN_LEVEL: u8 = 70;
/// Gate N6: the Throne Room's 9-2 opponents (rows 7-10 of slot 6885).
pub const THRONE_ZEID: [&str; 2] = ["Zeid", "Shadow of Rage"];

/// Gate N6: Bastok rank 9 (9-1 The Salt of the Earth). Guard menu option 22
/// (235/1001 msg 6504). The table's rank 9 is the owned mission 9-1; its
/// rank 10 is 9-2, whose last event confers the owned "rank 10" (237/782 msg
/// 8930), so the record's rank 10 (the chain's citation) is that moment.
const BASTOK_9: [Step; 6] = [
    st(
        "9-1",
        "The Salt of the Earth",
        Trigger::Talk(&BASTOK_MENU),
        menu(22),
        Outcome::Equals(22),
        "Ask a gate guard for your next mission.",
        "Mission accepted: The Salt of the Earth.",
        &[talk(IRON_EATER, 769)],
        "235/1001 (also 234, 236, 237) msg 6504 option 22; msgs 8159-8161; 0x1001 = 22",
        K,
        K,
    ),
    st(
        "9-1",
        "The Salt of the Earth",
        Trigger::Talk(&[talk(ALOIS, 773)]),
        NONE,
        Outcome::Always,
        "See Senator Alois at the President's Office in the Metalworks.",
        "Alois sends you to Rabao for a rare salt; Gumbah and Iron Eater join the expedition.",
        &BASTOK_BUSY,
        "237/773 (player block; Alois, Mukunda, Iron Eater, Gumbah) msgs 8801-8828",
        K,
        K,
    ),
    st(
        "9-1",
        "The Salt of the Earth",
        Trigger::Talk(&[talk(DANCING_WOLF, 102)]),
        NONE,
        Outcome::Always,
        "Travel to Rabao in the Altepa Desert and see Dancing Wolf.",
        "Dancing Wolf says only the Gustav Tunnel has the salt.",
        &[talk(ALOIS, 774)],
        "247/102 (player block; Dancing Wolf, Iron Eater, Gumbah) msgs 10323-10343; 237/774 msg 8824",
        K,
        K,
    ),
    st(
        "9-1",
        "The Salt of the Earth",
        Trigger::Defeat {
            zone: 212,
            name: "Gigaplasm",
        },
        NONE,
        Outcome::Always,
        "Examine the ??? deep in the Gustav Tunnel and defeat the Gigaplasm it calls.",
        "The Gigaplasm falls, and you find the senator's salt in the Gustav Tunnel.",
        &[talk(DANCING_WOLF, 103)],
        "247/102 msgs 10340-10341; the salt is a message item (237/773 msg 8814 names it through a parameter) and the Gustav Tunnel's owned events (212) hold no client event for it (its 0x010d414c has none); LandSandBoat: the ??? at (-130, 1.3, 252.7) calls the Gigaplasm and gives the salt once it has fallen; ENGINE: its fall gives it (formation 25); 247/103 msg 10343 reminder",
        K,
        K,
    ),
    st(
        "9-1",
        "The Salt of the Earth",
        Trigger::Talk(&[talk(DANCING_WOLF, 104)]),
        NONE,
        Outcome::Always,
        "Bring the salt to Dancing Wolf in Rabao.",
        "Gumbah meets a Galka child named Werei.",
        &[talk(ALOIS, 775)],
        "247/104 (player block; Dancing Wolf, Iron Eater, Gumbah, an unnamed actor) msgs 10344-10384; 237/775 msg 8829",
        K,
        K,
    ),
    st(
        "9-1",
        "The Salt of the Earth",
        Trigger::Talk(&[talk(ALOIS, 776)]),
        NONE,
        Outcome::Always,
        "Take the salt to Senator Alois at the President's Office.",
        "Mission complete: The Salt of the Earth.",
        &[talk(DANCING_WOLF, 105)],
        "237/776 (player block; Lucius, Alois, Mukunda, Iron Eater) msgs 8830-8847; 247/105 msg 10385",
        K,
        K,
    ),
];

macro_rules! throne {
    ($name:literal, $journal:literal, $log:literal) => {
        st(
            "9-2",
            "Where Two Paths Converge",
            Trigger::Defeat {
                zone: 165,
                name: $name,
            },
            NONE,
            Outcome::Always,
            $journal,
            $log,
            &BASTOK_BUSY,
            "165/32000 msg 7583 option 2 (the Throne Room battlefield); Throne Room (165) owned entity rows 7-10 (slot 6885): Zeid, Zeid, Shadow of Rage, Shadow of Rage; 165/11 msg 7646; engine-authored: the four as area hostiles of the N6 Throne Room, one Defeat step each",
            K,
            K,
        )
    };
}

/// Gate N6: Bastok rank 10 (9-2 Where Two Paths Converge). Guard menu option
/// 23. The owned battlefield's fight is four Defeat steps around Volker's
/// arrival (165/12): Zeid alone, then the Shadows of Rage and Zeid again.
const BASTOK_10: [Step; 10] = [
    st(
        "9-2",
        "Where Two Paths Converge",
        Trigger::Talk(&BASTOK_MENU),
        menu(23),
        Outcome::Equals(23),
        "Ask a gate guard for your next mission.",
        "Mission accepted: Where Two Paths Converge.",
        &[],
        "235/1001 msg 6504 option 23; msgs 8162-8165; 0x1001 = 23",
        K,
        K,
    ),
    st(
        "9-2",
        "Where Two Paths Converge",
        Trigger::Talk(&[talk(IRON_EATER, 780)]),
        NONE,
        Outcome::Always,
        "See Iron Eater by the President's Office.",
        "Karst dismisses Volker and sends you to Castle Zvahl after Zeid.",
        &BASTOK_BUSY,
        "237/780 (player block; Karst, Cid, Volker, Iron Eater, Door:President's Office, Raogrimm, Cornelia, Ulrich) msgs 8868-8911",
        K,
        K,
    ),
    st(
        "9-2",
        "Where Two Paths Converge",
        Trigger::Talk(&[talk(THRONE_ROOM, 11)]),
        NONE,
        Outcome::Always,
        "Go through Castle Zvahl to the Throne Room and face Zeid.",
        "Zeid is waiting in the Throne Room, ready to fight.",
        &BASTOK_BUSY,
        "165/11 (player block; Zeid) msgs 7643-7648",
        K,
        K,
    ),
    throne!(
        "Zeid",
        "Cross blades with Zeid in the Throne Room.",
        "Zeid falls back (1 of 4)."
    ),
    st(
        "9-2",
        "Where Two Paths Converge",
        Trigger::Talk(&[talk(THRONE_ROOM, 12)]),
        NONE,
        Outcome::Always,
        "Return to the Throne Room's entrance.",
        "Volker arrives to face Zeid at your side.",
        &BASTOK_BUSY,
        "165/12 (player block; Ore Door, Zeid, Volker) msgs 7650-7666 (also the battlefield's 165/32004)",
        K,
        K,
    ),
    throne!(
        "Shadow of Rage",
        "Defeat the Shadows of Rage beside Zeid.",
        "A Shadow of Rage is defeated (2 of 4)."
    ),
    throne!(
        "Shadow of Rage",
        "Defeat the Shadows of Rage beside Zeid.",
        "A Shadow of Rage is defeated (3 of 4)."
    ),
    throne!(
        "Zeid",
        "Defeat Zeid with Volker.",
        "Zeid is defeated (4 of 4)."
    ),
    st(
        "9-2",
        "Where Two Paths Converge",
        Trigger::Talk(&[talk(THRONE_ROOM, 13)]),
        NONE,
        Outcome::Always,
        "Return to the Throne Room's entrance.",
        "Zeid vanishes; Volker returns to the President's Office.",
        &BASTOK_BUSY,
        "165/13 (player block; Zeid, Volker, Ayame, Naji, Iron Eater) msgs 7667-7696 (also the battlefield's end 165/32001)",
        K,
        K,
    ),
    st(
        "9-2",
        "Where Two Paths Converge",
        Trigger::Talk(&[talk(IRON_EATER, 782)]),
        NONE,
        Outcome::Always,
        "Report to Iron Eater by the President's Office.",
        "Mission complete: Where Two Paths Converge. You are now Bastok rank 10.",
        &BASTOK_BUSY,
        "237/782 (player block; Lucius, Karst, Cid, Naji, Volker, Ayame, Iron Eater, Cornelia, Door:President's Office...) msgs 8912-8983",
        K,
        K,
    ),
];

// --- Gate N6: Windurst ranks 8, 9 and 10 ----------------------------------------
const GATE_8_1: [Talk; 4] = gates(578, 747, 370, 478);
const GATE_8_1_REMIND: [Talk; 4] = gates(579, 748, 371, 479);
const GATE_8_2: [Talk; 4] = gates(583, 763, 375, 483);
const GATE_8_2_REMIND: [Talk; 4] = gates(584, 764, 376, 484);
const GATE_9_1: [Talk; 4] = gates(613, 824, 422, 554);
const GATE_9_1_REMIND: [Talk; 4] = gates(614, 825, 423, 555);
const GATE_9_2: [Talk; 4] = gates(624, 829, 427, 559);
const GATE_9_2_REMIND: [Talk; 4] = gates(625, 830, 428, 560);

/// Davoi (149): Sedal-Godjal (the area's own entity, placed by its
/// population). Windurst Walls (239): Professor Shantotto.
pub const SEDAL_GODJAL: Npc = npc(149, 0x1d3, "Sedal-Godjal");
pub const SHANTOTTO: Npc = npc(239, 0x01a, "Shantotto");
/// Fei'Yin (204): Minister Rukususu (event 22's pose).
pub const RUKUSUSU_FEIYIN: Npc = npc(204, 0x1b8, "Rukususu").at([-194.2, 0.0, 189.9]);
/// The Cermet Door (`_no4`) of the room they work in, where Windurst 8-2's
/// scene begins.
pub const RUKUSUSU_DOOR: Npc = npc(204, 0x1a5, "Cermet Door").at([-184.5, 0.0, 190.0]);
/// Outer Horutoto Ruins (194): the Cracked Wall of the northwest tower;
/// Inner Horutoto Ruins (192): the Dark Dungeon's Gate of Darkness; the
/// Boyahda Tree (153): the Mandragora Warden that holds Zonpa-Zippa. Each
/// placed 1.5-3 units ahead of its event's player pose (194/71 (-422.8, 0,
/// 620), 192/75 (-228, 0, 98), 153/13 (86.7, -8.5, 139.8)).
pub const CRACKED_WALL: Npc = npc(194, 0x1a4, "Cracked Wall").at([-422.8, 0.0, 617.0]);
pub const GATE_OF_DARKNESS: Npc = npc(192, 0x0f8, "Gate of Darkness").at([-231.0, 0.0, 98.0]);
pub const MANDRAGORA_WARDEN: Npc = npc(153, 0x1dc, "Mandragora Warden").at([89.7, -8.6, 139.8]);
/// Inner Horutoto Ruins (192): the Mahogany Door of the Cat Burglar's
/// hideout (Windurst 2-1) and the central tower's Gate of Light (3-2);
/// Outer Horutoto Ruins (194): the gate of the laboratory under the
/// southwest tower (6-1). Each the entity that owns its event, placed 1 unit
/// ahead of that event's first player pose (192/46 (-16.1, 0.05, 19.8)
/// heading -1.54; 192/41 (-332.0, 0, 145.2) heading 0.06; 194/68 (-291.9,
/// 0, -660.2) heading 1.43).
pub const MAHOGANY_DOOR: Npc = npc(192, 0x0e4, "Mahogany Door").at([-16.07, 0.05, 18.81]);
pub const GATE_OF_LIGHT: Npc = npc(192, 0x0eb, "Gate of Light").at([-331.03, 0.0, 145.25]);
pub const LABORATORY_GATE: Npc = npc(194, 0x1aa, "Gate: Magical Gizmo").at([-291.78, 0.0, -659.16]);
/// The three verses of 9-2: Ro'Maeve's Qu'Hau Spring (event 4's player pose
/// (0.3, 29.3, 64.4)), the Chamber of Oracles' event entity (its DIRECTOR
/// row; the staged chamber is not at the event's pose, so it stands on the
/// spawn ring) and the Temple of Uggalepih's '???' under the rubble (event 68).
pub const QUHAU_SPRING: Npc = npc(122, 0x113, "Qu'Hau Spring").at([1.8, 29.3, 64.1]);
pub const ORACLES_DIRECTOR: Npc = npc(168, 0x0f6, "DIRECTOR");
pub const UGGALEPIH_RUBBLE: Npc = npc(159, 0x1b8, "???").at([-239.442, 1.0, -18.87]);

/// Gate N6: Windurst 8-1's opponent (the owned text names only an Orc
/// carrying the Curse Wand: LandSandBoat's drop table gives it to this
/// notorious Orc of Davoi alone, one of the area's field spawns) and 9-2's
/// Moon Reading opponents (Full Moon Fountain rows 1 and 4-7, the
/// battlefield's first instance).
pub const DAVOI_ORC: &str = "Dirtyhanded Gochakzuk";
pub const MOON_READING: [&str; 5] = [
    "Ace of Cups",
    "Ace of Batons",
    "Ace of Swords",
    "Ace of Coins",
    "Fenrir Prime",
];

const STAR_SEEKER: &[KeyItem] = &[KeyItem::StarSeeker];
const MANUSTERY_RING: &[KeyItem] = &[KeyItem::ManusteryRing];
const ORASTERY_RING: &[KeyItem] = &[KeyItem::OrasteryRing];
const OPTISTERY_RING: &[KeyItem] = &[KeyItem::OptisteryRing];
const RHINOSTERY_RING: &[KeyItem] = &[KeyItem::RhinosteryRing];
const AURASTERY_RING: &[KeyItem] = &[KeyItem::AurasteryRing];
const FIVE_RINGS: &[KeyItem] = &[
    KeyItem::ManusteryRing,
    KeyItem::OrasteryRing,
    KeyItem::OptisteryRing,
    KeyItem::RhinosteryRing,
    KeyItem::AurasteryRing,
];
const GLOVE: &[KeyItem] = &[KeyItem::ForbiddenGlove];
const ZONPA_LETTER: &[KeyItem] = &[KeyItem::LetterFromZonpaZippa];
const VERSE_ROMAEVE: &[KeyItem] = &[KeyItem::VerseOfRoMaeve];
const VERSE_ORACLES: &[KeyItem] = &[KeyItem::VerseOfTheOracles];
const VERSE_UGGALEPIH: &[KeyItem] = &[KeyItem::VerseOfUggalepih];
const VERSES: &[KeyItem] = &[
    KeyItem::VerseOfRoMaeve,
    KeyItem::VerseOfTheOracles,
    KeyItem::VerseOfUggalepih,
];

/// Gate N6: Windurst rank 8 (8-1 Vain, 8-2 The Jester Who'd Be King).
/// Gatehouse menu options 20 and 21 (241/114 msg 7632).
const WINDURST_8: [Step; 17] = [
    st(
        "8-1",
        "Vain",
        Trigger::Talk(&GATE_8_1),
        NONE,
        Outcome::Always,
        "Ask a gatehouse captain for your next mission.",
        "Mission accepted: Vain.",
        &[],
        "241/578 msgs 9422-9424; 241/114 msg 7632 option 20 (also 238/747, 239/370, 240/478)",
        K,
        K,
    ),
    st(
        "8-1",
        "Vain",
        Trigger::Talk(&[talk(MORENO_TOENO, 752)]),
        NONE,
        Outcome::Always,
        "See Moreno-Toeno at the Aurastery in Windurst Waters.",
        "Moreno-Toeno sends you after Sedal-Godjal with a magic doll. Obtained key item: Star Seeker.",
        &GATE_8_1_REMIND,
        "238/752 (Moreno-Toeno, Talking Doll) msgs 9731-9745 (either answer of msg 9733 continues; 0x1001 is not read)",
        STAR_SEEKER,
        K,
    ),
    st(
        "8-1",
        "Vain",
        Trigger::Talk(&[talk(SEDAL_GODJAL, 118)]),
        NONE,
        Outcome::Always,
        "Follow the Star Seeker north to Davoi and find Sedal-Godjal.",
        "An Orc is cursing Sedal-Godjal from a distance.",
        &[talk(MORENO_TOENO, 753)],
        "149/118 (Sedal-Godjal, Talking Doll) msgs 7501-7508; 238/753",
        K,
        K,
    ),
    st(
        "8-1",
        "Vain",
        Trigger::Defeat {
            zone: 149,
            name: DAVOI_ORC,
        },
        NONE,
        Outcome::Always,
        "Defeat Dirtyhanded Gochakzuk in Davoi, the Orc that is enspelling Sedal-Godjal.",
        "The cursing Orc is defeated.",
        &[talk(SEDAL_GODJAL, 119)],
        "149/118 msg 7506, 149/119 msg 7512, 149/120 msg 7513; the owned text does not name the Orc: Davoi's Dirtyhanded Gochakzuk (0x010951a9, slot 6869), the one LandSandBoat's drop table gives the Curse Wand; engine-authored: his defeat itself is the step, the wand is not handed over",
        K,
        K,
    ),
    st(
        "8-1",
        "Vain",
        Trigger::Talk(&[talk(SEDAL_GODJAL, 120)]),
        NONE,
        Outcome::Always,
        "Speak with Sedal-Godjal in Davoi.",
        "Sedal-Godjal admits writing the letters and sends you back to the Aurastery.",
        &[],
        "149/120 (Sedal-Godjal) msgs 7513-7525",
        K,
        K,
    ),
    st(
        "8-1",
        "Vain",
        Trigger::Talk(&[talk(MORENO_TOENO, 758)]),
        NONE,
        Outcome::Always,
        "Report to Moreno-Toeno at the Aurastery.",
        "Mission complete: Vain. You return the Star Seeker.",
        &[talk(SEDAL_GODJAL, 121)],
        "238/758 (Moreno-Toeno) msgs 9756-9759; 149/121 (Sedal-Godjal's after-line)",
        K,
        STAR_SEEKER,
    ),
    st(
        "8-2",
        "The Jester Who'd Be King",
        Trigger::Talk(&GATE_8_2),
        NONE,
        Outcome::Always,
        "Ask a gatehouse captain for your next mission.",
        "Mission accepted: The Jester Who'd Be King.",
        &[],
        "241/583 msgs 9435-9437; 241/114 msg 7632 option 21 (also 238/763, 239/375, 240/483)",
        K,
        K,
    ),
    st(
        "8-2",
        "The Jester Who'd Be King",
        Trigger::Talk(&[talk(APURURU, 588)]),
        NONE,
        Outcome::Equals(1),
        "See Minister Apururu at the Manustery in Windurst Woods.",
        "Apururu asks you to gather the five ministers' rings for Shantotto. Obtained key item: Manustery Ring.",
        &GATE_8_2_REMIND,
        "241/588 (Apururu, Kororo, Shantotto, the Cardians) msgs 9447-9481; msg 9450 (two answers): 0x1001 = 1 accepts, 2 refuses (event_run picks)",
        MANUSTERY_RING,
        K,
    ),
    st(
        "8-2",
        "The Jester Who'd Be King",
        Trigger::Talk(&[talk(KUPIPI, 326)]),
        NONE,
        Outcome::Always,
        "Ask Kupipi in Heavens Tower about the Orastery's confiscated ring.",
        "Kupipi says Semih Lafihna took the ring to the Horutoto Ruins' northwest tower.",
        &[talk(APURURU, 589), talk(APURURU, 601)],
        "242/326 (Kupipi) msgs 8183 ff. (every answer of msg 8183 reaches the hint; 0x1001 is not read); 241/601; 241/589",
        K,
        K,
    ),
    st(
        "8-2",
        "The Jester Who'd Be King",
        Trigger::Talk(&[talk(CRACKED_WALL, 71)]),
        NONE,
        Outcome::Always,
        "Find Semih Lafihna at the Horutoto Ruins' northwest tower.",
        "The Cardians' Joker makes Semih Lafihna hand you the Orastery's ring. Obtained key item: Orastery Ring.",
        &[talk(KUPIPI, 327)],
        "194/71 (Cracked Wall; Semih Lafihna, Joker, the Cardians) (Outer Horutoto Ruins 194, baked from the owned landscape, N6 overlay; no fight is ordered); 242/327 reminder",
        ORASTERY_RING,
        K,
    ),
    st(
        "8-2",
        "The Jester Who'd Be King",
        Trigger::Talk(&[talk(TOSUKA_PORIKA, 801)]),
        NONE,
        Outcome::Always,
        "Borrow Minister Tosuka-Porika's ring at the Optistery.",
        "Tosuka-Porika lends you the Optistery's ring. Obtained key item: Optistery Ring.",
        &[talk(APURURU, 589)],
        "238/801 (Tosuka-Porika); 239/396 msg 8807 names the Optistery's ring",
        OPTISTERY_RING,
        K,
    ),
    st(
        "8-2",
        "The Jester Who'd Be King",
        Trigger::Talk(&[talk(RUKUSUSU_DOOR, 22), talk(RUKUSUSU_FEIYIN, 22)]),
        NONE,
        Outcome::Always,
        "Find Minister Rukususu in Fei'Yin for the Rhinostery's ring.",
        "Rukususu gives you the Rhinostery's ring. Obtained key item: Rhinostery Ring.",
        &[talk(TOSUKA_PORIKA, 802)],
        "204/22 (Rukususu, Cermet Door); 238/802 reminder",
        RHINOSTERY_RING,
        K,
    ),
    st(
        "8-2",
        "The Jester Who'd Be King",
        Trigger::Talk(&[talk(SEDAL_GODJAL, 122)]),
        NONE,
        Outcome::Always,
        "Ask Sedal-Godjal in Davoi for the Aurastery's ring.",
        "Sedal-Godjal gives you the Aurastery's ring for safekeeping. Obtained key item: Aurastery Ring.",
        &[talk(APURURU, 589)],
        "149/122 (Sedal-Godjal)",
        AURASTERY_RING,
        K,
    ),
    st(
        "8-2",
        "The Jester Who'd Be King",
        Trigger::Talk(&[talk(SHANTOTTO, 397)]),
        NONE,
        Outcome::Always,
        "Take the five rings to Shantotto (Windurst Walls).",
        "Shantotto forges the five rings into the forbidden glove. Obtained key item: Forbidden Glove.",
        &[talk(SEDAL_GODJAL, 123)],
        "239/397 (Shantotto, Door:Shantotto's Manor); 239/399 msg 8823; 149/123 reminder",
        GLOVE,
        FIVE_RINGS,
    ),
    st(
        "8-2",
        "The Jester Who'd Be King",
        Trigger::Talk(&[talk(APURURU, 592)]),
        NONE,
        Outcome::Always,
        "Take the glove to Apururu at the Manustery.",
        "Apururu goes ahead to the Dark Dungeon's door.",
        &[talk(SHANTOTTO, 398)],
        "241/592 (Apururu) msgs 9500-9502; 239/398 reminder",
        K,
        K,
    ),
    st(
        "8-2",
        "The Jester Who'd Be King",
        Trigger::Talk(&[talk(GATE_OF_DARKNESS, 75)]),
        NONE,
        Outcome::Always,
        "Unseal the Dark Dungeon beneath the Horutoto Ruins' central tower.",
        "Past the Gate of Darkness, Ajido-Marujido collapses and does not wake.",
        &[talk(APURURU, 593)],
        "192/75 (Gate of Darkness; Ajido-Marujido, Apururu) (Inner Horutoto Ruins 192, baked from the owned landscape, N6 overlay); 241/593",
        K,
        K,
    ),
    st(
        "8-2",
        "The Jester Who'd Be King",
        Trigger::Talk(&[talk(APURURU, 609)]),
        NONE,
        Outcome::Always,
        "Return to Apururu at the Manustery.",
        "Mission complete: The Jester Who'd Be King. You are now Windurst rank 9.",
        &[],
        "241/609 (Apururu) msgs 9505-9510; 239/399 (Shantotto keeps the fused glove and rings: engine-authored, the glove is taken here)",
        K,
        GLOVE,
    ),
];

/// Gate N6: Windurst rank 9 (9-1 Doll of the Dead). Gatehouse option 22.
const WINDURST_9: [Step; 8] = [
    st(
        "9-1",
        "Doll of the Dead",
        Trigger::Talk(&GATE_9_1),
        NONE,
        Outcome::Always,
        "Ask a gatehouse captain for your next mission.",
        "Mission accepted: Doll of the Dead.",
        &[],
        "241/613 msgs 9533-9534; 241/114 msg 7632 option 22 (also 238/824, 239/422, 240/554)",
        K,
        K,
    ),
    st(
        "9-1",
        "Doll of the Dead",
        Trigger::Talk(&[talk(APURURU, 619)]),
        NONE,
        Outcome::Always,
        "See Apururu at the Manustery.",
        "Ajido-Marujido wakes and warns of a returning evil.",
        &GATE_9_1_REMIND,
        "241/619 (Apururu, Ajido-Marujido, Semih Lafihna, Boizo-Naizo, Kopuro-Popuro, Kororo) msgs 9543-9553",
        K,
        K,
    ),
    st(
        "9-1",
        "Doll of the Dead",
        Trigger::Talk(&[talk(VESTAL_CHAMBER, 335)]),
        NONE,
        Outcome::Always,
        "Go to the Vestal Chamber of Heavens Tower.",
        "The Star Sibyl meets the Diza Star's bearers.",
        &[talk(APURURU, 618)],
        "242/335 (Door:Vestal Chamber; Semih Lafihna, Ajido-Marujido, Star Sibyl); 241/618 reminder",
        K,
        K,
    ),
    st(
        "9-1",
        "Doll of the Dead",
        Trigger::Talk(&[talk(VESTAL_CHAMBER, 362)]),
        NONE,
        Outcome::Always,
        "Hear the Star Sibyl out in the Vestal Chamber.",
        "The Star Sibyl pardons Ajido-Marujido and recounts what happened at Full Moon Fountain long ago.",
        &[talk(APURURU, 618)],
        "242/362 (Door:Vestal Chamber; the Full Moon Fountain flashback)",
        K,
        K,
    ),
    st(
        "9-1",
        "Doll of the Dead",
        Trigger::Talk(&[talk(APURURU, 620)]),
        NONE,
        Outcome::Always,
        "Tell Apururu what happened in Heavens Tower.",
        "Apururu sends you to find her father, Zonpa-Zippa, in the Boyahda Tree.",
        &[],
        "241/620 (Apururu, Yoran-Oran) msgs 9556-9577 (the answers of msgs 9569/9574 loop until accepted; 0x1001 is not read)",
        K,
        K,
    ),
    st(
        "9-1",
        "Doll of the Dead",
        Trigger::Talk(&[talk(MANDRAGORA_WARDEN, 13)]),
        NONE,
        Outcome::Always,
        "Find Zonpa-Zippa in the Boyahda Tree.",
        "Zonpa-Zippa tells of the Joker and Karaha-Baruha. Obtained key item: Letter from Zonpa-Zippa.",
        &[talk(APURURU, 622)],
        "153/13 (Mandragora Warden; Zonpa-Zippa, Karaha-Baruha) msgs 7349 ff. (the Boyahda Tree 153, baked from the owned landscape, N6 overlay); 241/622 reminder",
        ZONPA_LETTER,
        K,
    ),
    st(
        "9-1",
        "Doll of the Dead",
        Trigger::Talk(&[talk(APURURU, 621)]),
        NONE,
        Outcome::Always,
        "Bring Zonpa-Zippa's letter to Apururu.",
        "From the letter, Apururu learns the Star Sibyl is heading to Full Moon Fountain.",
        &[],
        "241/621 (Apururu, Ajido-Marujido) msgs 9580-9599",
        K,
        ZONPA_LETTER,
    ),
    st(
        "9-1",
        "Doll of the Dead",
        Trigger::Scene(&[talk(AJIDO_FOUNTAIN, 61)]),
        NONE,
        Outcome::Always,
        "Hurry to Full Moon Fountain after the Star Sibyl.",
        "Mission complete: Doll of the Dead. The Joker brings the lost soul home.",
        &[talk(APURURU, 623)],
        "170/61 (DIRECTOR; the Sibyl Guards, Star Sibyl, Ajido-Marujido, Semih Lafihna, Joker, the Cardians) (no fight: the fountain's battlefield menu has no 9-1 entry); LandSandBoat plays it on entering the fountain; 241/623",
        K,
        K,
    ),
];

macro_rules! moon {
    ($name:literal, $log:literal) => {
        st(
            "9-2",
            "Moon Reading",
            Trigger::Defeat {
                zone: 170,
                name: $name,
            },
            NONE,
            Outcome::Always,
            "Fight the dark servants through the Moon Spiral of Full Moon Fountain.",
            $log,
            &[talk(APURURU, 652), talk(AJIDO_FOUNTAIN, 62)],
            "170/32000 msg 7750 (the Moon Reading entry); Full Moon Fountain (170) owned rows 1 and 4-7 (slot 6890): Fenrir Prime and the four aces. Engine-authored formation admission completes the remaining sequential objectives atomically. Talking to Ajido-Marujido plays the owned 170/62 pre-fight scene without advancing the objective; 170/32004",
            K,
            K,
        )
    };
}

/// Gate N6: Windurst rank 10 (9-2 Moon Reading). Gatehouse option 23. The
/// owned "rank ten" is Kupipi's 242/408, after the Star Sibyl's 242/407.
const WINDURST_10: [Step; 16] = [
    st(
        "9-2",
        "Moon Reading",
        Trigger::Talk(&GATE_9_2),
        NONE,
        Outcome::Always,
        "Ask a gatehouse captain for your next mission.",
        "Mission accepted: Moon Reading.",
        &[],
        "241/624 msgs 9612-9615; 241/114 msg 7632 option 23 (also 238/829, 239/427, 240/559)",
        K,
        K,
    ),
    st(
        "9-2",
        "Moon Reading",
        Trigger::Talk(&[talk(VESTAL_CHAMBER, 384)]),
        NONE,
        Outcome::Always,
        "Answer the summons to Heavens Tower.",
        "Ajido-Marujido sends you to collect the Moon Reading's three verses.",
        &GATE_9_2_REMIND,
        "242/384 (Door:Vestal Chamber; Semih Lafihna, Ajido-Marujido, Apururu; the Animastery, 169)",
        K,
        K,
    ),
    st(
        "9-2",
        "Moon Reading",
        Trigger::Talk(&[talk(QUHAU_SPRING, 4)]),
        NONE,
        Outcome::Always,
        "Collect the verse at Ro'Maeve's Qu'Hau Spring.",
        "You hear a verse at Ro'Maeve. Obtained key item: Verse of Ro'Maeve.",
        &[talk(APURURU, 636)],
        "122/4 (Qu'Hau Spring); 241/636",
        VERSE_ROMAEVE,
        K,
    ),
    st(
        "9-2",
        "Moon Reading",
        Trigger::Scene(&[talk(ORACLES_DIRECTOR, 3)]),
        NONE,
        Outcome::Always,
        "Collect the verse in the Chamber of Oracles, beyond the Quicksand Caves.",
        "You hear a verse in the Chamber of Oracles. Obtained key item: Verse of the Oracles.",
        &[talk(APURURU, 636)],
        "168/3 (DIRECTOR 0x010a80f6); 242/384 names the Chamber of Oracles; LandSandBoat plays it on entering the Chamber",
        VERSE_ORACLES,
        K,
    ),
    st(
        "9-2",
        "Moon Reading",
        Trigger::Talk(&[talk(UGGALEPIH_RUBBLE, 68)]),
        NONE,
        Outcome::Always,
        "Collect the verse in the Temple of Uggalepih.",
        "You hear a verse in the Temple of Uggalepih. Obtained key item: Verse of Uggalepih.",
        &[talk(APURURU, 636)],
        "159/68; 242/384 names the Temple of Uggalepih",
        VERSE_UGGALEPIH,
        K,
    ),
    st(
        "9-2",
        "Moon Reading",
        Trigger::Talk(&[talk(APURURU, 637)]),
        NONE,
        Outcome::Always,
        "Bring the three verses to Apururu at the Manustery.",
        "Apururu sends you on to her brother in Heavens Tower.",
        &[],
        "241/637 (Apururu)",
        K,
        K,
    ),
    st(
        "9-2",
        "Moon Reading",
        Trigger::Talk(&[talk(VESTAL_CHAMBER, 385)]),
        NONE,
        Outcome::Always,
        "Bring the verses to Ajido-Marujido in Heavens Tower.",
        "The Moon Reading's song is complete; head for Full Moon Fountain.",
        &[],
        "242/385 (Door:Vestal Chamber)",
        K,
        VERSES,
    ),
    moon!("Ace of Cups", "The Ace of Cups is defeated (1 of 5)."),
    moon!("Ace of Batons", "The Ace of Batons is defeated (2 of 5)."),
    moon!("Ace of Swords", "The Ace of Swords is defeated (3 of 5)."),
    moon!("Ace of Coins", "The Ace of Coins is defeated (4 of 5)."),
    moon!("Fenrir Prime", "Fenrir Prime is subdued (5 of 5)."),
    st(
        "9-2",
        "Moon Reading",
        Trigger::Talk(&[talk(AJIDO_FOUNTAIN, 32001)]),
        NONE,
        Outcome::Always,
        "Speak with Ajido-Marujido at Full Moon Fountain.",
        "The dark foe is weakened, and Fenrir now guards the fountain.",
        &[],
        "170/32001 (the battlefield's win scene) msgs 7284-7296; engine-authored: played by talking to Ajido-Marujido",
        K,
        K,
    ),
    st(
        "9-2",
        "Moon Reading",
        Trigger::Talk(&[talk(VESTAL_CHAMBER, 386)]),
        NONE,
        Outcome::Always,
        "Return to Heavens Tower.",
        "With the Moon Reading done, Windurst is safe once more.",
        &[],
        "242/386 (Door:Vestal Chamber; Semih Lafihna, Ajido-Marujido, Apururu, Rhy Epocan, Ufu Koromoa)",
        K,
        K,
    ),
    st(
        "9-2",
        "Moon Reading",
        Trigger::Talk(&[talk(VESTAL_CHAMBER, 407)]),
        NONE,
        Outcome::Always,
        "Visit the Star Sibyl in the Vestal Chamber.",
        "The Star Sibyl thanks you.",
        &[],
        "242/407 (Door:Vestal Chamber; Star Sibyl)",
        K,
        K,
    ),
    st(
        "9-2",
        "Moon Reading",
        Trigger::Talk(&[talk(KUPIPI, 408)]),
        NONE,
        Outcome::Always,
        "Speak with Kupipi in Heavens Tower.",
        "Mission complete: Moon Reading. You are now Windurst rank 10.",
        &[],
        "242/408 (Kupipi) msgs 8528-8532",
        K,
        K,
    ),
];

/// Gate N5: the authored encounters of the N5 Defeat steps' new area
/// hostiles (Full Moon Fountain's aces, Balga's Dais' champions, the
/// Quicksand Caves' Antica).
pub fn enemy_source() -> &'static str {
    include_str!("../content/campaign/nation-enemies.txt")
}

/// Every owned-event rank (the rest of each chain stays on its placeholder
/// rows).
pub const LINES: [Line; 20] = [
    Line {
        nation: Nation::Bastok,
        rank: 1,
        steps: &BASTOK_1,
        level: 12,
        wired: WIRED,
    },
    Line {
        nation: Nation::Windurst,
        rank: 1,
        steps: &WINDURST_1,
        level: 12,
        wired: WIRED,
    },
    Line {
        nation: Nation::Bastok,
        rank: 2,
        steps: &BASTOK_2,
        level: 20,
        wired: WIRED,
    },
    Line {
        nation: Nation::Windurst,
        rank: 2,
        steps: &WINDURST_2,
        level: 20,
        wired: WIRED,
    },
    Line {
        nation: Nation::Bastok,
        rank: 3,
        steps: &BASTOK_3,
        level: 27,
        wired: WIRED,
    },
    Line {
        nation: Nation::Windurst,
        rank: 3,
        steps: &WINDURST_3,
        level: 27,
        wired: WIRED,
    },
    Line {
        nation: Nation::Bastok,
        rank: 4,
        steps: &BASTOK_4,
        level: RANK_FOUR_LEVEL,
        wired: WIRED,
    },
    Line {
        nation: Nation::Windurst,
        rank: 4,
        steps: &WINDURST_4,
        level: RANK_FOUR_LEVEL,
        wired: WIRED,
    },
    Line {
        nation: Nation::Bastok,
        rank: 5,
        steps: &BASTOK_5,
        level: RANK_FIVE_LEVEL,
        wired: RANK_FIVE_WIRED,
    },
    Line {
        nation: Nation::Windurst,
        rank: 5,
        steps: &WINDURST_5,
        level: RANK_FIVE_LEVEL,
        wired: RANK_FIVE_WIRED,
    },
    Line {
        nation: Nation::Bastok,
        rank: 6,
        steps: &BASTOK_6,
        level: RANK_SIX_LEVEL,
        wired: WIRED,
    },
    Line {
        nation: Nation::Windurst,
        rank: 6,
        steps: &WINDURST_6,
        level: RANK_SIX_LEVEL,
        wired: WIRED,
    },
    Line {
        nation: Nation::Bastok,
        rank: 7,
        steps: &BASTOK_7,
        level: RANK_SEVEN_LEVEL,
        wired: WIRED,
    },
    Line {
        nation: Nation::Windurst,
        rank: 7,
        steps: &WINDURST_7,
        level: RANK_SEVEN_LEVEL,
        wired: WIRED,
    },
    Line {
        nation: Nation::Bastok,
        rank: 8,
        steps: &BASTOK_8,
        level: RANK_EIGHT_LEVEL,
        wired: WIRED,
    },
    Line {
        nation: Nation::Bastok,
        rank: 9,
        steps: &BASTOK_9,
        level: RANK_NINE_LEVEL,
        wired: WIRED,
    },
    Line {
        nation: Nation::Bastok,
        rank: 10,
        steps: &BASTOK_10,
        level: RANK_TEN_LEVEL,
        wired: WIRED,
    },
    Line {
        nation: Nation::Windurst,
        rank: 8,
        steps: &WINDURST_8,
        level: RANK_EIGHT_LEVEL,
        wired: WIRED,
    },
    Line {
        nation: Nation::Windurst,
        rank: 9,
        steps: &WINDURST_9,
        level: RANK_NINE_LEVEL,
        wired: WIRED,
    },
    Line {
        nation: Nation::Windurst,
        rank: 10,
        steps: &WINDURST_10,
        level: RANK_TEN_LEVEL,
        wired: WIRED,
    },
];
/// Gate N3: rank 4 orders no fight (the level only sizes the walk's
/// character); rank 5's two battlefields (see [`Line::level`]). Gate N4:
/// rank 5 is balanced for a party of about level 55 (the first limit break,
/// In Defiant Challenge, which every nation's character earns from Maat at
/// 50) with the five campaign companions; N3 had 50.
pub const RANK_FOUR_LEVEL: u8 = 40;
pub const RANK_FIVE_LEVEL: u8 = 55;
const WIRED: bool = true;
/// Gate N3: rank 5 was staged (see [`Line::wired`]) until its shared
/// battlefields were winnable; Gate N4 serves it (limit breaks for every
/// nation, the rank-5 battlefield balance).
pub const RANK_FIVE_WIRED: bool = true;

/// Talks while any step of a line is pending that answer "one mission at a
/// time" from the guards (played when the step names no reminder for them).
pub const BUSY: [(Nation, &[Talk]); 2] = [
    (Nation::Bastok, &BASTOK_BUSY),
    (Nation::Windurst, &WINDURST_BUSY),
];

/// The owned-event line of a nation's rank, if this table has one.
pub fn line(nation: Nation, rank: u8) -> Option<&'static Line> {
    LINES
        .iter()
        .find(|l| l.nation == nation && l.rank == rank && served(l))
}

/// Gate N3: whether the host serves `line` (a staged line is served only in
/// this crate's unit tests, which exercise its machinery).
pub fn served(line: &Line) -> bool {
    line.wired || cfg!(test)
}

/// Gate N3: any line of the table, staged or wired (tools).
pub fn line_any(nation: Nation, rank: u8) -> Option<&'static Line> {
    LINES.iter().find(|l| l.nation == nation && l.rank == rank)
}

/// One playable cue: which owned event a talk plays and what it does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cue {
    pub nation: Nation,
    pub rank: u8,
    /// The step this cue belongs to (the next step for a reminder).
    pub step: u8,
    /// Whether playing it carries out the step (else a reminder).
    pub advances: bool,
    pub zone: u16,
    pub event: u16,
    pub params: [i32; 8],
    pub outcome: Outcome,
}

/// The step that comes next for a nation's rank (`active` and `stage` from
/// the saved progress): step 0 (accept) while not active, else the one that
/// follows the last one done ([`routes`]).
pub fn next_step(line: &Line, active: bool, stage: u8) -> Option<usize> {
    routes::open(line, active, stage).first().copied()
}

/// Whether step `i` accepts a mission (the first step of its number).
pub fn accepts(line: &Line, i: usize) -> bool {
    let of = |i: usize| line.steps.get(i).map(|s| s.mission);
    i == 0 || routes::opening(line, i) || i < line.steps.len() && of(i - 1) != of(i)
}

/// The steps that may come next: [`next_step`], where the line forks the
/// other order's first step, and what else is left of a set.
pub fn choices(line: &Line, active: bool, stage: u8) -> impl Iterator<Item = usize> {
    routes::open(line, active, stage).into_iter()
}

/// What to do next, in words: the next step's journal line, or for a set
/// done in any order the lines of everything left of it.
pub fn journal(line: &Line, active: bool, stage: u8) -> Option<String> {
    let first = line.step(next_step(line, active, stage)?)?;
    let set = routes::left_of_set(line, active, stage);
    if set.len() < 2 {
        return Some(first.journal.to_owned());
    }
    let mut out = "In any order:".to_owned();
    for step in set.into_iter().filter_map(|i| line.step(i)) {
        out.push(' ');
        out.push_str(step.journal);
    }
    Some(out)
}

fn make_cue(line: &Line, i: usize, t: &Talk, advances: bool) -> Cue {
    let step = line.step(i).expect("a step of the line");
    Cue {
        nation: line.nation,
        rank: line.rank,
        step: i as u8,
        advances,
        zone: t.npc.zone,
        event: t.event,
        params: t
            .params
            .unwrap_or(if advances { step.params } else { NONE }),
        outcome: if advances {
            step.outcome
        } else {
            Outcome::Always
        },
    }
}

/// What talking to `npc` does for a nation's rank in its current state.
pub fn talk_cue(nation: Nation, rank: u8, active: bool, stage: u8, npc: u32) -> Option<Cue> {
    let line = line(nation, rank)?;
    let i = next_step(line, active, stage)?;
    for i in choices(line, active, stage) {
        if let Trigger::Talk(talks) = line.step(i)?.trigger {
            if let Some(t) = talks.iter().find(|t| t.npc.id == npc) {
                return Some(make_cue(line, i, t, true));
            }
        }
    }
    if let Some(t) = line.step(i)?.reminders.iter().find(|t| t.npc.id == npc) {
        return Some(make_cue(line, i, t, false));
    }
    if active {
        let busy = BUSY.iter().find(|(n, _)| *n == nation).map(|(_, t)| *t)?;
        if let Some(t) = busy.iter().find(|t| t.npc.id == npc) {
            return Some(make_cue(line, i, t, false));
        }
    }
    None
}

/// The cue a battle-log entry names (`Kind::MissionCue`), for presentation.
pub fn cue(nation: Nation, rank: u8, step: u8, npc: u32, advances: bool) -> Option<Cue> {
    if nation == Nation::Windurst && rank == 1 && step == 6 {
        if let Some(cue) = crate::windurst_charge::cue(npc, advances) {
            return Some(cue);
        }
    }
    if nation == Nation::Windurst && rank == 1 && step == 2 {
        if let Some(cue) = crate::windurst_experiment::cue(npc, advances) {
            return Some(cue);
        }
    }
    let line = line(nation, rank)?;
    let i = usize::from(step);
    let s = line.step(i)?;
    let pick = |talks: &[Talk]| talks.iter().find(|t| t.npc.id == npc).copied();
    let t = if advances {
        match s.trigger {
            Trigger::Talk(talks) => pick(talks)?,
            _ => return None,
        }
    } else {
        pick(s.reminders).or_else(|| {
            BUSY.iter()
                .find(|(n, _)| *n == nation)
                .and_then(|(_, t)| pick(t))
        })?
    };
    Some(make_cue(line, i, &t, advances))
}

/// Every owned NPC a line needs in an area (by area ordinal), first
/// occurrence order, deduplicated.
pub fn area_npcs(zone: u16) -> Vec<Npc> {
    let mut out: Vec<Npc> = Vec::new();
    let mut add = |t: &Talk| {
        if t.npc.zone == zone && !out.iter().any(|n| n.id == t.npc.id) {
            out.push(t.npc);
        }
    };
    for line in LINES.iter().filter(|l| served(l)) {
        for (_, step) in line.all_steps() {
            match step.trigger {
                Trigger::Examine(marks) => marks.iter().for_each(|m| add(&talk(*m, 0))),
                Trigger::Talk(talks) => talks.iter().for_each(&mut add),
                // Gate N3: a battlefield's entrance speaks while it is next.
                Trigger::Battlefield { entrance, .. } | Trigger::Fight { entrance, .. } => {
                    add(&talk(entrance, 0));
                }
                _ => {}
            }
            step.reminders.iter().for_each(&mut add);
        }
    }
    for (_, busy) in BUSY {
        busy.iter().for_each(&mut add);
    }
    for t in TELEPOINTS {
        add(&talk(t, 0));
    }
    // The marks that call an opponent.
    for e in &ENCOUNTERS {
        add(&talk(e.entrance, 0));
    }
    for l in &LURES {
        add(&talk(l.mark, 0));
    }
    // San d'Oria's own door no area plan holds.
    add(&talk(AMBASSADOR_DOOR, 0));
    out
}

/// Whether mission NPC `id` is a door, a gate, a statue or a mark rather
/// than a person: the zone draws it, or nothing does.
pub fn object(id: u32) -> bool {
    npc_name(id).is_some_and(|name| {
        name == "???"
            || name == "Fossil Rock"
            || name == "DIRECTOR"
            || name == "Telepoint"
            || name.starts_with("Door:")
            || name.starts_with("Gate")
            || [
                " Door",
                " Wall",
                " Spring",
                " Spiral",
                "Tome of Magic",
                "Burning Circle",
                "Throne Room",
            ]
            .iter()
            .any(|end| name.ends_with(end))
    })
}

/// The owned name of a mission NPC.
pub fn npc_name(id: u32) -> Option<&'static str> {
    let zone = ((id >> 12) & 0xfff) as u16;
    area_npcs(zone)
        .into_iter()
        .find(|n| n.id == id)
        .map(|n| n.name)
}

/// Where a mission NPC stands relative to the area's spawn (engine policy,
/// like `other_nations::spawn_offset`): a ring 3.5 units out, so it never
/// shares a slot with the other-nation givers (2-3.5 units).
pub fn spawn_offset(slot: usize) -> glam::Vec3 {
    let a = std::f32::consts::TAU * (slot % 10) as f32 / 10. + 0.3;
    glam::Vec3::new(4.5 * a.cos(), 0., 4.5 * a.sin())
}

/// Where mission NPC `slot` stands in a loaded area: the first point on the
/// spawn-relative rings (4.5, 3.5 and 2.5 units, starting at the slot's own
/// bearing) that stands on walkable ground within 1 unit of the spawn's
/// height, is in sight of the spawn and keeps 1.2 units from every NPC
/// already placed; grounded on the floor. `None` when no point qualifies.
pub fn placement(
    collision: &crate::collision::CollisionWorld,
    spawn: glam::Vec3,
    slot: usize,
    taken: &[glam::Vec3],
) -> Option<glam::Vec3> {
    placement_for(collision, spawn, slot, taken, None)
}

/// Where an NPC's `home` stands on the area's floor: the floor within 0.5
/// units of its height, else (a mark's spot is its middle, or sunk in the
/// ground) the floor up to 1.2 units over it or 2.5 under it.
pub fn home_stand(
    collision: &crate::collision::CollisionWorld,
    [x, y, z]: [f32; 3],
) -> Option<glam::Vec3> {
    [(0.5, 0.5), (1.2, 2.5)].into_iter().find_map(|(up, down)| {
        collision
            .ground(glam::Vec2::new(x, z), y + up)
            .filter(|hit| hit.height >= y - down)
            .map(|hit| glam::Vec3::new(x, hit.height, z))
    })
}

/// [`placement`], preferring an NPC's owned-evidence `home` when the area's
/// floor holds it ([`home_stand`]).
pub fn placement_for(
    collision: &crate::collision::CollisionWorld,
    spawn: glam::Vec3,
    slot: usize,
    taken: &[glam::Vec3],
    home: Option<[f32; 3]>,
) -> Option<glam::Vec3> {
    if let Some(at) = home.and_then(|home| home_stand(collision, home)) {
        return Some(at);
    }
    for radius in [4.5f32, 3.5, 2.5] {
        for k in 0..20 {
            let a = std::f32::consts::TAU * ((slot % 10) as f32 / 10. + k as f32 / 20.) + 0.3;
            let xz = glam::Vec2::new(spawn.x + radius * a.cos(), spawn.z + radius * a.sin());
            let Some(hit) = collision.ground(xz, spawn.y + 1.0) else {
                continue;
            };
            if (hit.height - spawn.y).abs() > 1.0 {
                continue;
            }
            let p = glam::Vec3::new(xz.x, hit.height, xz.y);
            let up = glam::Vec3::Y;
            if collision.segment_hit(spawn + up, p + up).is_some()
                || taken.iter().any(|t| t.distance(p) < 1.2)
            {
                continue;
            }
            return Some(p);
        }
    }
    None
}

/// Whether the next step is a reading taken on a geyser of `zone`.
pub fn reading(nation: Nation, rank: u8, active: bool, stage: u8, zone: u16) -> bool {
    active
        && line(nation, rank).is_some_and(|line| {
            next_step(line, active, stage)
                .and_then(|i| line.step(i))
                .is_some_and(|s| s.trigger == Trigger::Geyser(zone))
        })
}

/// The step an arrival in `zone` carries out, if one that may come next is
/// one. `from` is the area the character left for it, when that is known
/// ([`routes::from`]).
pub fn arrival(
    nation: Nation,
    rank: u8,
    active: bool,
    stage: u8,
    from: Option<u16>,
    zone: u16,
) -> Option<usize> {
    let line = line(nation, rank).filter(|_| active)?;
    choices(line, active, stage).find(|i| {
        line.step(*i).is_some_and(|s| s.trigger.arrives(zone))
            && routes::from(line, *i).is_none_or(|f| from == Some(f))
    })
}

/// The marks the next step searches, if it is such a step, and the one that
/// holds the find on Vana'diel day `day`.
pub fn search(
    nation: Nation,
    rank: u8,
    active: bool,
    stage: u8,
    day: u32,
) -> Option<(&'static [Npc], Npc)> {
    let line = line(nation, rank).filter(|_| active)?;
    match line.step(next_step(line, active, stage)?)?.trigger {
        Trigger::Examine(marks) => Some((marks, marks[day as usize % marks.len()])),
        _ => None,
    }
}

/// The step before the School of Magic's count of defeats (Windurst 2-2),
/// when the next step is one of it with something counted already.
pub fn tally_start(nation: Nation, rank: u8, active: bool, stage: u8) -> Option<u8> {
    let counted = usize::from(stage)
        .checked_sub(EXTRA_STAGE)
        .is_some_and(|k| k + 1 < TALLY);
    (active && nation == Nation::Windurst && rank == 2 && counted).then_some(TALLY_START)
}
/// Moreno-Toeno hands the magic doll over.
const TALLY_START: u8 = 8;

/// Leaving Beadeaux for the Pashhow Marshlands with Copper Quadav still to
/// defeat (Bastok 3-1), where Naji asks how it goes.
pub const MUSKETEER_REMINDER: Talk = talk(AYAME_PASHHOW, 10);

/// Kupipi's welcome on entering Heavens Tower (Bastok 2-3 through Windurst
/// first, LandSandBoat's `2_3_2`).
const TOWER_WELCOME: Talk = talk(KUPIPI, 42);

/// The event a nation's mission plays on going from area `from` to `zone`
/// that carries nothing out.
pub fn arrival_reminder(
    nation: Nation,
    rank: u8,
    active: bool,
    stage: u8,
    from: u16,
    zone: u16,
) -> Option<Talk> {
    if (nation, rank, active, usize::from(stage), zone)
        == (Nation::Bastok, 2, true, FORK_STAGE, TOWER_WELCOME.npc.zone)
    {
        return Some(TOWER_WELCOME);
    }
    let waits = from == AYAME_BEADEAUX.zone
        && zone == MUSKETEER_REMINDER.npc.zone
        && defeat(
            nation,
            rank,
            active,
            stage,
            AYAME_BEADEAUX.zone,
            "Copper Quadav",
        )
        .is_some();
    waits.then_some(MUSKETEER_REMINDER)
}

/// The step defeating `name` in `zone` carries out, if the next step is one.
pub fn defeat(
    nation: Nation,
    rank: u8,
    active: bool,
    stage: u8,
    zone: u16,
    name: &str,
) -> Option<usize> {
    let line = line(nation, rank)?;
    let i = next_step(line, active, stage)?;
    match line.step(i)?.trigger {
        Trigger::Defeat { zone: z, name: n } if active && z == zone && name.contains(n) => Some(i),
        _ => None,
    }
}

/// The collection the served rank is at: the stage it begins at (nothing
/// held) and its items. It lasts until the step after it is carried out, so
/// a part lost before it is handed over is asked for again.
pub fn collection(
    nation: Nation,
    rank: u8,
    active: bool,
    stage: u8,
) -> Option<(u8, &'static [u16])> {
    let line = line(nation, rank).filter(|_| active)?;
    let items = |i: usize| match line.step(i)?.trigger {
        Trigger::Collect { items, .. } => Some(items),
        _ => None,
    };
    // The next step collects, or the last one done did.
    let next = next_step(line, active, stage)?;
    let mut first = if items(next).is_some() {
        next
    } else {
        usize::from(stage)
    };
    let of = items(first)?;
    while first > 0 && items(first - 1) == Some(of) {
        first -= 1;
    }
    Some(((first - 1) as u8, of))
}

/// The mission battlefield (`crate::bcnm` key) the next step fights in
/// `zone`, and its entrance.
pub fn fight(
    nation: Nation,
    rank: u8,
    active: bool,
    stage: u8,
    zone: u16,
) -> Option<(&'static str, Npc)> {
    let line = line(nation, rank).filter(|_| active)?;
    match line.step(next_step(line, active, stage)?)?.trigger {
        Trigger::Fight { key, entrance } if entrance.zone == zone => Some((key, entrance)),
        _ => None,
    }
}

/// An admitted later-nation encounter. The inclusive stage range preserves the
/// older sequential-defeat record: a character saved part-way through retries
/// the complete linked encounter and advances only its remaining objective steps.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Encounter {
    pub nation: Nation,
    pub rank: u8,
    pub first_stage: u8,
    pub last_stage: u8,
    pub formation: u32,
    pub entrance: Npc,
}

/// The marks that call a mission's opponents, at LandSandBoat's npc_list
/// spots (its mission scripts name them).
pub const ALTEPA_MARK: Npc = npc(125, 0x21d, "???").at([-328.479, -0.068, -112.932]);
pub const CAULDRON_MARK: Npc = npc(205, 0x13e, "???").at([172.558, 0.552, -27.431]);
pub const ROMAEVE_MARK: Npc = npc(122, 0x117, "???").at([105.196, 4.134, -117.103]);
pub const GUSTAV_MARK: Npc = npc(212, 0x13c, "???").at([-130.734, -1.256, 252.696]);

const fn call(nation: Nation, rank: u8, stage: u8, formation: u32, entrance: Npc) -> Encounter {
    Encounter {
        nation,
        rank,
        first_stage: stage,
        last_stage: stage,
        formation,
        entrance,
    }
}

/// A chunk of Adaman Ore, which the ??? of Ifrit's Cauldron asks for.
pub const ADAMAN_ORE: u16 = 646;
/// The item a called fight costs (Bastok 6-2). ENGINE: it is taken with the
/// victory, so a lost attempt costs nothing.
pub fn price(formation: u32) -> Option<u16> {
    (formation == 23).then_some(ADAMAN_ORE)
}

/// A mark that calls one monster for an item traded to it, while the served
/// rank is at the collection of what that monster drops. The monster is a
/// field spawn of the released area: it stays there unseen, whoever passes,
/// until it is called (`authority::nation_event_actions`), so no area and no
/// saved population changes for it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lure {
    pub nation: Nation,
    pub rank: u8,
    /// The stage before the collection.
    pub stage: u8,
    pub mark: Npc,
    /// What the mark takes, exactly one.
    pub item: u16,
    pub monster: u32,
    /// What the monster drops.
    pub prize: u16,
    /// Seconds the mark stays away after the monster is gone.
    pub rest: u32,
}

/// The pool of the Gusgen Mines (LandSandBoat's qm2 and its npc_list spot;
/// the quest Blade of Death ends at the same mark, `quest_log::points`).
pub const GUSGEN_POOL: Npc = npc(196, 0x152, "???").at([210.118, 59.223, -101.762]);

pub const LURES: [Lure; 1] = [Lure {
    nation: Nation::Bastok,
    rank: 3,
    stage: 25,
    mark: GUSGEN_POOL,
    item: 4358,
    monster: 0x010c_4006,
    prize: GLOCOLITE as u16,
    rest: 180,
}];

/// The lure of mark `npc`.
pub fn lure(npc: u32) -> Option<&'static Lure> {
    LURES.iter().find(|l| l.mark.id == npc)
}

/// The lure that calls monster `id`: it is in the field only while called.
pub fn lured(id: u32) -> Option<&'static Lure> {
    LURES.iter().find(|l| l.monster == id)
}

/// The lure whose prize the served rank collects at `stage`, or has collected
/// and not handed over yet.
pub fn lure_at(nation: Nation, rank: u8, active: bool, stage: u8) -> Option<&'static Lure> {
    LURES.iter().find(|l| {
        active && (l.nation, l.rank) == (nation, rank) && (l.stage..=l.stage + 1).contains(&stage)
    })
}

pub const ENCOUNTERS: [Encounter; 12] = [
    call(Nation::Bastok, 6, 2, 22, ALTEPA_MARK),
    call(Nation::Bastok, 6, 7, 23, CAULDRON_MARK),
    call(Nation::Bastok, 7, 1, 24, ROMAEVE_MARK),
    call(Nation::Bastok, 9, 2, 25, GUSTAV_MARK),
    call(Nation::Windurst, 6, 1, 26, LABORATORY_GATE),
    call(
        Nation::Windurst,
        8,
        (EXTRA_STAGE + 4) as u8,
        27,
        CRACKED_WALL,
    ),
    Encounter {
        nation: Nation::Windurst,
        rank: 6,
        first_stage: 3,
        last_stage: 6,
        formation: 16,
        entrance: FOUNTAIN_SPIRAL,
    },
    Encounter {
        nation: Nation::Windurst,
        rank: 6,
        first_stage: 11,
        last_stage: 14,
        formation: 17,
        entrance: npc(146, 0x241, "Burning Circle"),
    },
    Encounter {
        nation: Nation::Bastok,
        rank: 8,
        first_stage: 1,
        last_stage: 3,
        formation: 18,
        entrance: TALEKEEPER_STATUE,
    },
    Encounter {
        nation: Nation::Bastok,
        rank: 10,
        first_stage: 2,
        last_stage: 2,
        formation: 19,
        entrance: THRONE_ROOM,
    },
    Encounter {
        nation: Nation::Bastok,
        rank: 10,
        first_stage: 4,
        last_stage: 6,
        formation: 20,
        entrance: THRONE_ROOM,
    },
    Encounter {
        nation: Nation::Windurst,
        rank: 10,
        first_stage: 6,
        last_stage: 10,
        formation: 21,
        entrance: FOUNTAIN_SPIRAL,
    },
];

pub fn encounter(
    nation: Nation,
    rank: u8,
    active: bool,
    stage: u8,
    zone: u16,
) -> Option<&'static Encounter> {
    active
        .then(|| {
            ENCOUNTERS.iter().find(|e| {
                e.nation == nation
                    && e.rank == rank
                    && e.entrance.zone == zone
                    && (e.first_stage..=e.last_stage).contains(&stage)
            })
        })
        .flatten()
}

/// Gate N3: the battlefield formation the next step enters, when it is a
/// battlefield step of area `zone`: (formation, entrance, boss).
pub fn battlefield(
    nation: Nation,
    rank: u8,
    active: bool,
    stage: u8,
    zone: u16,
) -> Option<(u32, u32, u32)> {
    if let Some(e) = encounter(nation, rank, active, stage, zone) {
        let f = crate::battle_group::builtin()
            .ok()?
            .current(e.formation)
            .ok()?;
        return Some((e.formation, e.entrance.id, *f.members.last()?));
    }
    let line = line(nation, rank)?;
    let i = next_step(line, active, stage)?;
    match line.step(i)?.trigger {
        Trigger::Battlefield {
            zone: z,
            formation,
            entrance,
            boss,
        } if active && z == zone => Some((formation, entrance.id, boss)),
        _ => None,
    }
}

/// The battlefield formation the served nation's next step fights, wherever
/// the character is.
pub fn step_formation(state: crate::other_nations::State) -> Option<u32> {
    let (line, p) = state.line()?;
    match line.step(next_step(line, p.active(), p.stage())?)?.trigger {
        Trigger::Battlefield { formation, .. } if p.active() => Some(formation),
        _ => None,
    }
}

/// Gate N3: the step defeating battlefield boss `npc` in `zone` carries out.
pub fn battlefield_victory(
    nation: Nation,
    rank: u8,
    active: bool,
    stage: u8,
    zone: u16,
    npc: u32,
) -> Option<usize> {
    let line = line(nation, rank)?;
    let i = next_step(line, active, stage)?;
    battlefield(nation, rank, active, stage, zone)
        .filter(|(_, _, boss)| *boss == npc)
        .map(|_| i)
}

/// Owned item ids the cache must name for these events' messages: the four
/// doll parts the Bastok guards' Fetichism briefing names (235/1001 msg 6518
/// through parameters set by the script itself), and (Gate N2) the items the
/// engine names through parameter 7: the faded crystal (237/506), the
/// lizard egg (235/1001 msg 6533, 237/372) and glocolite (235/1001 msg
/// 6544, 234/54, 235/1010).
pub const MESSAGE_ITEMS: &[u32] = &[
    606,
    607,
    608,
    609,
    FADED_CRYSTAL as u32,
    LIZARD_EGG as u32,
    GLOCOLITE as u32,
    ASPIR_KNIFE as u32,
    MYTHRIL_SAND as u32,
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_line_starts_with_an_accept_talk_and_ends_with_a_talk_or_a_scene() {
        for line in &LINES {
            assert!(matches!(line.steps[0].trigger, Trigger::Talk(_)));
            let last = *routes::walk(line).last().unwrap();
            assert!(routes::ends(line, last), "{:?} {}", line.nation, line.rank);
            assert!(matches!(
                line.step(last).unwrap().trigger,
                Trigger::Talk(_) | Trigger::Scene(_)
            ));
            for (i, step) in line.all_steps() {
                assert!(
                    i <= usize::from(crate::other_nations::MAX_STAGE),
                    "stage fits the saved byte"
                );
                assert!(!step.evidence.is_empty() && !step.journal.is_empty());
                assert!(!step.mission.is_empty() && !step.title.is_empty());
            }
            assert!(crate::other_nations::mission(line.nation, line.rank).is_some());
            assert!(line.level > 0);
        }
    }

    #[test]
    fn each_line_returns_every_key_item_it_hands_over() {
        for line in &LINES {
            let mut held = crate::key_items::KeyItems::default();
            // The embassy's dispatch opens the next rank.
            if line.rank == 5 {
                held.grant(KeyItem::EmbassyDispatch);
            }
            for i in routes::walk(line) {
                let step = line.step(i).unwrap();
                for k in step.grant {
                    assert!(k.nation());
                    assert!(
                        held.grant(*k),
                        "{:?} {} step {i} grants {k:?} twice",
                        line.nation,
                        line.rank
                    );
                }
                for k in step.take {
                    assert!(
                        held.take(*k),
                        "{:?} {} step {i} takes {k:?} not held",
                        line.nation,
                        line.rank
                    );
                }
            }
            if line.rank == 4 {
                assert!(held.take(KeyItem::EmbassyDispatch));
            }
            assert!(
                !held.used(),
                "{:?} rank {} ends holding keys",
                line.nation,
                line.rank
            );
        }
    }

    #[test]
    fn ids_are_owned_entity_ids_of_their_zone() {
        for zone in [
            109, 122, 125, 145, 147, 148, 149, 150, 152, 153, 159, 165, 168, 169, 170, 172, 174,
            184, 192, 194, 198, 204, 205, 206, 208, 212, 231, 233, 234, 235, 236, 237, 238, 239,
            240, 241, 242, 243, 245, 247, 250, 252,
        ] {
            for n in area_npcs(zone) {
                assert_eq!(n.id >> 24, 1);
                assert_eq!((n.id >> 12) & 0xfff, u32::from(zone), "{}", n.name);
            }
        }
        assert_eq!(CLEADES.id, 0x010e_b033);
        assert_eq!(RAKOH_BUUMA.id, 0x010f_1010);
        assert_eq!(LAA_MOZI.id, 0x0109_11c5);
        assert_eq!(npc_name(0x010e_d02b), Some("Cid"));
        // One Kupipi (testers saw two plates and a body inside the other).
        let kupipi = area_npcs(242);
        let kupipi = kupipi.iter().filter(|n| n.name == "Kupipi");
        assert_eq!(kupipi.map(|n| n.id).collect::<Vec<_>>(), [KUPIPI.id]);
        // Shared with San d'Oria's Journey Abroad.
        assert_eq!(HALVER.id, crate::nation_mission::journey::HALVER);
        assert_eq!(KUPIPI.id, crate::nation_mission::journey::KUPIPI);
        assert_eq!(PIUS.id, crate::nation_mission::journey::PIUS);
        assert_eq!(GROHM.id, crate::nation_mission::journey::GROHM);
    }

    #[test]
    fn bastok_rank_one_walks_through_the_owned_events() {
        let n = Nation::Bastok;
        // Not active: only the guards' first-mission event accepts.
        assert_eq!(talk_cue(n, 1, false, 0, MAKARIM.id), None);
        let c = talk_cue(n, 1, false, 0, CLEADES.id).unwrap();
        assert_eq!((c.zone, c.event, c.advances), (235, 1000, true));
        assert!(c.outcome.accepts(0) && !c.outcome.accepts(1));
        // Active stage 0: Makarim gives the report; a guard answers with
        // the owned event refusing a second mission.
        let c = talk_cue(n, 1, true, 0, MAKARIM.id).unwrap();
        assert_eq!((c.zone, c.event, c.advances), (172, 121, true));
        let r = talk_cue(n, 1, true, 0, RASMUS.id).unwrap();
        assert_eq!((r.event, r.advances), (120, false));
        let b = talk_cue(n, 1, true, 0, MALDUC.id).unwrap();
        assert_eq!((b.zone, b.event, b.advances), (237, 1002, false));
        assert_eq!(talk_cue(n, 1, true, 1, NAJI.id).unwrap().event, 710);
        // The menu offers option 1 only (and "None.").
        let m = talk_cue(n, 1, true, 2, ARGUS.id).unwrap();
        assert_eq!((m.zone, m.event), (236, 1001));
        assert_eq!(m.params[0] as u32, !(0b10 | 1 << 31));
        assert!(m.outcome.accepts(1) && !m.outcome.accepts(31));
        assert_eq!(talk_cue(n, 1, true, 3, CID.id).unwrap().event, 503);
        // The reading is a geyser's, not the arrival's.
        assert_eq!(arrival(n, 1, true, 4, None, 191), None);
        assert!(reading(n, 1, true, 4, 191));
        assert!(!reading(n, 1, true, 4, 107));
        assert_eq!(arrival(n, 1, true, 4, None, 107), None);
        assert_eq!(talk_cue(n, 1, true, 4, CID.id).unwrap().event, 502);
        assert_eq!(talk_cue(n, 1, true, 5, CID.id).unwrap().event, 504);
        assert_eq!(
            talk_cue(n, 1, true, 6, RASHID.id).unwrap().params[0] as u32 & 0b100,
            0
        );
        // Fetichism's parts are items the Quadav drop, not kills.
        assert_eq!(collection(n, 1, true, 6), None);
        for stage in 7..=11 {
            assert!(defeat(n, 1, true, stage, 107, "Young Quadav").is_none());
            assert_eq!(
                collection(n, 1, true, stage),
                Some((7, &[606, 607, 608, 609][..]))
            );
        }
        let done = talk_cue(n, 1, true, 11, CLEADES.id).unwrap();
        assert_eq!((done.event, done.advances), (1004, true));
        assert_eq!(next_step(line(n, 1).unwrap(), true, 12), None);
        // The cue a log entry names resolves to the same event.
        assert_eq!(cue(n, 1, 12, CLEADES.id, true), Some(done));
        assert_eq!(cue(n, 1, 1, RASMUS.id, false).unwrap().event, 120);
    }

    #[test]
    fn windurst_rank_one_walks_through_the_owned_events() {
        let n = Nation::Windurst;
        let c = talk_cue(n, 1, false, 0, RAKOH_BUUMA.id).unwrap();
        assert_eq!((c.zone, c.event), (241, 121));
        assert!(c.outcome.accepts(1) && !c.outcome.accepts(31));
        assert_eq!(
            talk_cue(n, 1, true, 0, HAKKURU_RINKURU.id).unwrap().event,
            90
        );
        assert_eq!(talk_cue(n, 1, true, 0, RAKOH_BUUMA.id).unwrap().event, 127);
        assert_eq!(arrival(n, 1, true, 1, None, 116), Some(2));
        assert_eq!(
            talk_cue(n, 1, true, 2, HAKKURU_RINKURU.id).unwrap().event,
            94
        );
        assert_eq!(talk_cue(n, 1, true, 3, RAKOH_BUUMA.id).unwrap().event, 132);
        assert_eq!(talk_cue(n, 1, true, 4, APURURU.id).unwrap().event, 137);
        assert_eq!(arrival(n, 1, true, 5, None, 116), Some(6));
        assert_eq!(talk_cue(n, 1, true, 6, APURURU.id).unwrap().event, 145);
        assert_eq!(talk_cue(n, 1, true, 7, RAKOH_BUUMA.id).unwrap().event, 149);
        assert_eq!(talk_cue(n, 1, true, 8, LEEPE_HOPPE.id).unwrap().event, 140);
        assert_eq!(talk_cue(n, 1, true, 9, LAA_MOZI.id).unwrap().event, 45);
        assert_eq!(talk_cue(n, 1, true, 10, GHOO_PAKYA.id).unwrap().event, 49);
        assert_eq!(talk_cue(n, 1, true, 11, RAKOH_BUUMA.id).unwrap().event, 154);
        assert_eq!(talk_cue(n, 1, true, 9, RAKOH_BUUMA.id).unwrap().event, 112);
    }

    #[test]
    fn every_windurst_gatehouse_serves_rank_one() {
        let n = Nation::Windurst;
        // Each captain accepts 1-1 with its own event...
        for (captain, event) in [(MOKYOKYO, 118), (ZOKIMA_ROKIMA, 96), (JANSHURA_RASHURA, 83)] {
            let c = talk_cue(n, 1, false, 0, captain.id).unwrap();
            assert_eq!((c.zone, c.event, c.advances), (captain.zone, event, true));
        }
        // ...refuses a second mission while one is active...
        assert_eq!(talk_cue(n, 1, true, 2, MOKYOKYO.id).unwrap().event, 109);
        assert_eq!(talk_cue(n, 1, true, 2, ZOKIMA_ROKIMA.id).unwrap().event, 91);
        assert_eq!(
            talk_cue(n, 1, true, 2, JANSHURA_RASHURA.id).unwrap().event,
            76
        );
        // ...and completes the rank with its own event.
        let done = talk_cue(n, 1, true, 11, JANSHURA_RASHURA.id).unwrap();
        assert_eq!((done.zone, done.event, done.advances), (240, 114, true));
        assert_eq!(talk_cue(n, 1, true, 11, MOKYOKYO.id).unwrap().event, 148);
        assert_eq!(
            talk_cue(n, 1, true, 11, ZOKIMA_ROKIMA.id).unwrap().event,
            116
        );
    }

    #[test]
    fn bastok_ranks_two_and_three_walk_through_the_owned_events() {
        let n = Nation::Bastok;
        let m = talk_cue(n, 2, false, 0, MALDUC.id).unwrap();
        assert_eq!((m.zone, m.event), (237, 1001));
        assert!(m.outcome.accepts(3) && !m.outcome.accepts(31));
        // Cid names the faded crystal through parameter 7.
        let cid = talk_cue(n, 2, true, 2, CID.id).unwrap();
        assert_eq!((cid.event, cid.params[7]), (506, FADED_CRYSTAL));
        // The crystal and the egg are items; no arrival or kill stands in.
        assert_eq!(arrival(n, 2, true, 1, None, 108), None);
        assert_eq!(
            collection(n, 2, true, 1),
            Some((1, &[FADED_CRYSTAL as u16][..]))
        );
        assert_eq!(
            collection(n, 2, true, 5),
            Some((5, &[LIZARD_EGG as u16][..]))
        );
        assert!(defeat(n, 2, true, 5, 191, "Rock Lizard").is_none());
        assert_eq!(
            talk_cue(n, 2, true, 6, ALOIS.id).unwrap().params[7],
            LIZARD_EGG
        );
        // The Emissary: either consul next, each with his own event.
        let l2 = line(n, 2).unwrap();
        assert_eq!(choices(l2, true, 9).collect::<Vec<_>>(), vec![10, 40]);
        let melek = talk_cue(n, 2, true, 9, MELEK.id).unwrap();
        assert_eq!((melek.step, melek.event), (40, 48));
        assert_eq!(talk_cue(n, 2, true, 46, HELAKU.id).unwrap().event, 537);
        assert_eq!(next_step(l2, true, 50), Some(19));
        assert_eq!(talk_cue(n, 2, true, 50, NAJI.id).unwrap().event, 714);
        // The other order's first consul is closed once one is chosen.
        assert_eq!(choices(l2, true, 10).collect::<Vec<_>>(), vec![11]);
        // San d'Oria first, then Windurst.
        assert_eq!(talk_cue(n, 2, true, 9, HELAKU.id).unwrap().event, 536);
        assert_eq!(talk_cue(n, 2, true, 10, HALVER.id).unwrap().event, 501);
        assert!(defeat(n, 2, true, 11, 140, "Warchief Vatgit").is_some());
        assert!(defeat(n, 2, true, 11, 141, "Orcish Grunt").is_none());
        assert_eq!(talk_cue(n, 2, true, 13, MELEK.id).unwrap().event, 61);
        assert_eq!(talk_cue(n, 2, true, 14, KUPIPI.id).unwrap().event, 242);
        assert!(battlefield(n, 2, true, 15, 146).is_some());
        // Windurst first: Kupipi's welcome on entering Heavens Tower.
        let welcome = arrival_reminder(n, 2, true, 40, 241, 242).unwrap();
        assert_eq!((welcome.npc.zone, welcome.event), (242, 42));
        assert_eq!(arrival_reminder(n, 2, true, 41, 241, 242), None);
        let done = talk_cue(n, 2, true, 18, NAJI.id).unwrap();
        assert_eq!((done.event, done.advances), (714, true));
        assert_eq!(next_step(line(n, 2).unwrap(), true, 19), None);
        // Rank 3: twenty Copper Quadav between the rendezvous and Pashhow.
        let l3 = line(n, 3).unwrap();
        let defeats = l3
            .steps
            .iter()
            .filter(|s| {
                s.trigger
                    == Trigger::Defeat {
                        zone: 147,
                        name: "Copper Quadav",
                    }
            })
            .count();
        assert_eq!(defeats, 20);
        // The rendezvous and the regrouping play on arriving; no musketeer
        // stands in either area to be looked for.
        let scene = |stage: u8, zone: u16| {
            let i = arrival(n, 3, true, stage, None, zone)?;
            Some((i, l3.steps[i].trigger.events()[0].event))
        };
        assert_eq!(scene(1, 147), Some((2, 120)));
        assert_eq!(scene(1, 109), None);
        assert_eq!(scene(2, 147), None, "once");
        assert_eq!(scene(22, 109), Some((23, 11)));
        assert!(!area_npcs(147).contains(&AYAME_BEADEAUX));
        assert!(!area_npcs(109).contains(&AYAME_PASHHOW));
        // Leaving the fight early only plays Naji's reminder.
        let naji = |stage, from| arrival_reminder(n, 3, true, stage, from, 109).map(|t| t.event);
        assert_eq!(naji(2, 147), Some(10));
        assert_eq!(naji(21, 147), Some(10));
        assert_eq!(naji(2, 110), None);
        assert_eq!(naji(22, 147), None);
        // No defeat counts by itself: the glocolite does.
        assert!(defeat(n, 3, true, 25, 196, "Blind Moby").is_none());
        assert!(defeat(n, 3, true, 25, 196, "Ghoul").is_none());
        for stage in [25, 26] {
            let of: &[u16] = &[GLOCOLITE as u16];
            assert_eq!(collection(n, 3, true, stage), Some((25, of)));
            assert_eq!(lure_at(n, 3, true, stage), Some(&LURES[0]));
        }
        assert_eq!(lure_at(n, 3, true, 24), None);
        assert_eq!(lure_at(n, 3, true, 27), None);
        let moby = crate::field_spawns::spawn(LURES[0].monster).unwrap();
        assert_eq!((moby.zone, moby.name.as_str()), (196, "Blind Moby"));
        let g = talk_cue(n, 3, true, 26, RASHID.id).unwrap();
        assert_eq!((g.event, g.params[7]), (1010, GLOCOLITE));
        assert_eq!(talk_cue(n, 3, true, 29, GOGGEHN.id).unwrap().event, 41);
        // The ambassador is found behind his door (no fight: the owned
        // events order none).
        assert_eq!(talk_cue(n, 3, true, 30, ALTAIR_DOOR.id).unwrap().event, 1);
        let end = talk_cue(n, 3, true, 31, BASTOK_EMBASSY.id).unwrap();
        assert_eq!(end.event, 38);
        assert_eq!(talk_cue(n, 3, true, 31, GOGGEHN.id).unwrap().event, 139);
        assert_eq!(next_step(l3, true, 32), None);
    }

    #[test]
    fn windurst_ranks_two_and_three_walk_through_the_owned_events() {
        let n = Nation::Windurst;
        let c = talk_cue(n, 2, false, 0, ZOKIMA_ROKIMA.id).unwrap();
        assert_eq!((c.zone, c.event), (239, 121));
        assert_eq!(
            talk_cue(n, 2, true, 0, TOSUKA_PORIKA.id).unwrap().event,
            160
        );
        let nanaa = talk_cue(n, 2, true, 1, NANAA_MIHGO.id).unwrap();
        assert!(nanaa.outcome.accepts(1) && !nanaa.outcome.accepts(2));
        // One of the six Fossil Rocks, another one each day.
        assert_eq!(arrival(n, 2, true, 2, None, 198), None);
        let holders: Vec<u32> = (0..6)
            .map(|day| search(n, 2, true, 2, day).unwrap().1.id)
            .collect();
        assert_eq!(holders, FOSSIL_ROCKS.map(|r| r.id));
        assert_eq!(search(n, 2, true, 3, 0), None);
        assert_eq!(search(n, 2, false, 2, 0), None);
        // Thirty defeats after the doll; an older save's five go on.
        assert_eq!(talk_cue(n, 2, true, 7, MORENO_TOENO.id).unwrap().event, 182);
        assert_eq!(
            defeat(n, 2, true, 8, 117, "Canyon Rarab"),
            Some(EXTRA_STAGE)
        );
        for stage in 9..13 {
            assert_eq!(
                defeat(n, 2, true, stage, 117, "Canyon Rarab"),
                Some(usize::from(stage) + 1)
            );
        }
        let tally = EXTRA_STAGE as u8;
        for k in 0..TALLY as u8 - 1 {
            assert_eq!(
                defeat(n, 2, true, tally + k, 117, "Canyon Rarab"),
                Some(usize::from(tally + k) + 1)
            );
            assert_eq!(tally_start(n, 2, true, tally + k), Some(8));
        }
        let last = tally + TALLY as u8 - 1;
        assert_eq!(tally_start(n, 2, true, last), None, "counted out");
        assert_eq!(defeat(n, 2, true, last, 117, "Canyon Rarab"), None);
        let result = talk_cue(n, 2, true, last, MORENO_TOENO.id).unwrap();
        assert_eq!((result.step, result.event), (14, 200));
        let result = talk_cue(n, 2, true, 13, MORENO_TOENO.id).unwrap();
        assert_eq!((result.event, result.params[3]), (200, TESTING_COUNT));
        assert_eq!(talk_cue(n, 2, true, 16, KASARORO.id).unwrap().event, 546);
        assert_eq!(talk_cue(n, 2, true, 17, HALVER.id).unwrap().event, 502);
        assert_eq!(talk_cue(n, 2, true, 20, PATT_POTT.id).unwrap().event, 256);
        assert_eq!(talk_cue(n, 2, true, 22, GROHM.id).unwrap().event, 426);
        let done = talk_cue(n, 2, true, 25, KUPIPI.id).unwrap();
        assert_eq!((done.event, done.advances, done.params[2]), (101, true, 35));
        // Rank 3 ends at the Windurstian Embassy in Jeuno.
        assert_eq!(
            talk_cue(n, 3, false, 0, JANSHURA_RASHURA.id).unwrap().event,
            142
        );
        assert_eq!(talk_cue(n, 3, true, 0, RHY_EPOCAN.id).unwrap().event, 107);
        assert_eq!(arrival(n, 3, true, 1, None, 151), Some(2));
        assert_eq!(talk_cue(n, 3, true, 2, RHY_EPOCAN.id).unwrap().event, 114);
        assert_eq!(
            talk_cue(n, 3, true, 8, VESTAL_CHAMBER.id).unwrap().event,
            153
        );
        assert_eq!(talk_cue(n, 3, true, 10, HEIMJI_DOOR.id).unwrap().event, 2);
        assert_eq!(talk_cue(n, 3, true, 9, PAKH_JATALFIH.id).unwrap().event, 43);
        let back = talk_cue(n, 3, true, 11, PAKH_JATALFIH.id).unwrap();
        assert_eq!((back.zone, back.event), (243, 141));
        let last = talk_cue(n, 3, true, 11, WINDURST_EMBASSY.id).unwrap();
        assert_eq!((last.zone, last.event), (243, 40));
        assert_eq!(next_step(line(n, 3).unwrap(), true, 12), None);
        // Windurst 2-3: San d'Oria first ends in Waughroon Shrine; Bastok
        // first asks for real Mythril Sand and ends in Horlais Peak.
        assert_eq!(arrival(n, 2, true, 23, None, 143), None);
        assert!(battlefield(n, 2, true, 23, 144).is_some());
        let l2 = line(n, 2).unwrap();
        assert_eq!(choices(l2, true, 16).collect::<Vec<_>>(), vec![17, 40]);
        assert_eq!(talk_cue(n, 2, true, 16, PATT_POTT.id).unwrap().event, 254);
        assert_eq!(collection(n, 2, true, 42), Some((42, &[MYTHRIL_SAND][..])));
        assert_eq!(fight(n, 2, true, 46, 139).unwrap().0, HORLAIS_KEY);
        assert_eq!(next_step(l2, true, 48), Some(26));
    }

    #[test]
    fn ranks_four_and_five_walk_through_the_owned_events() {
        // Gate N3: Magicite (4-1), then the two shared battlefields.
        for (n, door, door_event) in [
            (Nation::Bastok, BASTOK_EMBASSY, 129),
            (Nation::Windurst, WINDURST_EMBASSY, 131),
        ] {
            let c = talk_cue(n, 4, false, 0, door.id).unwrap();
            assert_eq!((c.zone, c.event, c.advances), (243, door_event, true));
            assert!(c.outcome.accepts(1) && !c.outcome.accepts(2));
            assert_eq!(
                talk_cue(n, 4, true, 0, AUDIENCE_CHAMBER.id).unwrap().event,
                128
            );
            assert_eq!(talk_cue(n, 4, true, 1, ALDO.id).unwrap().event, 152);
            assert_eq!(talk_cue(n, 4, true, 2, ALDO.id).unwrap().event, 161);
            assert_eq!(
                talk_cue(n, 4, true, 5, AUDIENCE_CHAMBER.id).unwrap().event,
                60
            );
            let l4 = line(n, 4).unwrap();
            let magicites: Vec<u32> = l4.steps[3..6]
                .iter()
                .map(|s| match s.trigger {
                    Trigger::Talk(t) => t[0].npc.id,
                    _ => 0,
                })
                .collect();
            for m in [QULUN_MAGICITE, MONASTIC_MAGICITE, ALTAR_MAGICITE] {
                assert!(magicites.contains(&m.id), "{} is visited", m.name);
            }
            let altar_stage = if n == Nation::Windurst { 2 } else { 4 };
            let altar = talk_cue(n, 4, true, altar_stage, ALTAR_MAGICITE.id).unwrap();
            if n == Nation::Windurst {
                assert_eq!((altar.event, altar.params), (44, [0, 3, 0, 0, 0, 0, 0, 0]));
            } else {
                assert_eq!((altar.event, altar.params), (42, NONE));
            }
            // Rank 5: the Fei'Yin seal, the Archlich, the Shadow Lord.
            assert_eq!(arrival(n, 5, true, 1, None, 204), Some(2));
            assert_eq!(talk_cue(n, 5, true, 1, ZEID.id), None);
            assert_eq!(
                battlefield(n, 5, true, 2, 206),
                Some((RANK_FIVE_FORMATION, BURNING_CIRCLE.id, ARCHLICH))
            );
            assert_eq!(battlefield(n, 5, true, 2, 165), None);
            assert_eq!(battlefield(n, 5, false, 2, 206), None);
            assert_eq!(battlefield_victory(n, 5, true, 2, 206, ARCHLICH), Some(3));
            assert_eq!(battlefield_victory(n, 5, true, 2, 206, 0x010c_e002), None);
            assert_eq!(
                talk_cue(n, 5, true, 3, BURNING_CIRCLE.id).unwrap().event,
                32001
            );
            assert_eq!(talk_cue(n, 5, true, 7, THRONE_ROOM.id).unwrap().event, 6);
            assert_eq!(
                battlefield(n, 5, true, 8, 165),
                Some((SHADOW_LORD_FORMATION, THRONE_ROOM.id, SHADOW_LORD))
            );
            assert_eq!(talk_cue(n, 5, true, 9, THRONE_ROOM.id).unwrap().event, 7);
            assert_eq!(next_step(line(n, 5).unwrap(), true, 11), None);
            // The entrances are mission NPCs of their areas.
            assert!(area_npcs(206).iter().any(|x| x.id == BURNING_CIRCLE.id));
            assert!(area_npcs(165).iter().any(|x| x.id == THRONE_ROOM.id));
        }
        // The embassy's staff end 4-1 and send the character home, where the
        // dispatch opens 5-1 as well as the gate guards do.
        let n = Nation::Bastok;
        for (n, staff, event, home, opening) in [
            (n, GOGGEHN, 35, NAJI, 720),
            (Nation::Windurst, PAKH_JATALFIH, 37, VESTAL_CHAMBER, 166),
        ] {
            let done = talk_cue(n, 4, true, 6, staff.id).unwrap();
            assert_eq!((done.event, done.advances), (event, true));
            assert!(routes::ends(line(n, 4).unwrap(), usize::from(done.step)));
            let open = talk_cue(n, 5, false, 0, home.id).unwrap();
            assert_eq!((open.event, open.advances), (opening, true));
            assert!(accepts(line(n, 5).unwrap(), usize::from(open.step)));
            assert_eq!(arrival(n, 5, true, open.step, None, 204), Some(2));
        }
        // An older save past the embassy still reports home.
        assert_eq!(talk_cue(n, 4, true, 7, NAJI.id).unwrap().event, 720);
        assert_eq!(talk_cue(n, 4, true, 7, MALDUC.id).unwrap().event, 1007);
        let m = talk_cue(n, 5, false, 0, CLEADES.id).unwrap();
        assert!(m.outcome.accepts(14) && !m.outcome.accepts(31));
        assert_eq!(talk_cue(n, 5, true, 0, NAJI.id).unwrap().event, 721);
        assert_eq!(talk_cue(n, 5, true, 4, NAJI.id).unwrap().event, 722);
        assert!(talk_cue(n, 5, true, 5, ARGUS.id)
            .unwrap()
            .outcome
            .accepts(15));
        assert_eq!(
            talk_cue(n, 5, true, 6, PRESIDENTS_OFFICE.id).unwrap().event,
            602
        );
        assert_eq!(
            talk_cue(n, 5, true, 10, PRESIDENTS_OFFICE.id)
                .unwrap()
                .event,
            603
        );
        let w = Nation::Windurst;
        assert_eq!(
            talk_cue(w, 4, true, 7, VESTAL_CHAMBER.id).unwrap().event,
            166
        );
        assert_eq!(
            talk_cue(w, 4, true, 7, ZOKIMA_ROKIMA.id).unwrap().event,
            150
        );
        assert_eq!(
            talk_cue(w, 5, false, 0, JANSHURA_RASHURA.id).unwrap().event,
            168
        );
        assert_eq!(
            talk_cue(w, 5, true, 0, VESTAL_CHAMBER.id).unwrap().event,
            191
        );
        assert_eq!(talk_cue(w, 5, true, 0, MOKYOKYO.id).unwrap().event, 237);
        assert_eq!(
            talk_cue(w, 5, true, 4, VESTAL_CHAMBER.id).unwrap().event,
            192
        );
        assert_eq!(talk_cue(w, 5, true, 5, RAKOH_BUUMA.id).unwrap().event, 210);
        assert_eq!(
            talk_cue(w, 5, true, 10, VESTAL_CHAMBER.id).unwrap().event,
            216
        );
        // The shared owned identities.
        assert_eq!(
            AUDIENCE_CHAMBER.id,
            crate::nation_mission::magicite::AUDIENCE
        );
        assert_eq!(ALDO.id, crate::nation_mission::magicite::ALDO);
        assert_eq!(ZEID.id, crate::nation_mission::feiyin::ZEID);
        assert_eq!(BURNING_CIRCLE.id, crate::nation_mission::feiyin::CIRCLE);
        assert_eq!(ARCHLICH, crate::nation_mission::feiyin::ARCHLICH);
        assert_eq!(THRONE_ROOM.id, crate::nation_mission::shadow_lord::ENTRANCE);
        assert_eq!(SHADOW_LORD, crate::nation_mission::shadow_lord::SECOND);
        let mags: Vec<u32> = crate::nation_mission::magicite::MAGICITES
            .iter()
            .map(|(_, a)| *a)
            .collect();
        for m in [QULUN_MAGICITE, MONASTIC_MAGICITE, ALTAR_MAGICITE] {
            assert!(mags.contains(&m.id));
        }
    }

    #[test]
    fn ranks_six_and_seven_walk_through_the_owned_events() {
        // Gate N5: Bastok 6-1/6-2.
        let n = Nation::Bastok;
        let a = talk_cue(n, 6, false, 0, RASHID.id).unwrap();
        assert!(a.advances && a.outcome.accepts(16) && !a.outcome.accepts(31));
        assert_eq!(a.params, menu(16));
        assert_eq!(
            talk_cue(n, 6, true, 0, MEDICINE_EAGLE.id).unwrap().event,
            180
        );
        assert_eq!(talk_cue(n, 6, true, 1, DRAKE_FANG.id).unwrap().event, 200);
        // The ??? of Western Altepa and its two Sphinxes.
        assert_eq!(arrival(n, 6, true, 2, None, 125), None);
        assert_eq!(
            battlefield(n, 6, true, 2, 125).map(|(f, mark, _)| (f, mark)),
            Some((22, ALTEPA_MARK.id))
        );
        assert_eq!(defeat(n, 6, true, 2, 125, "Eastern Sphinx"), Some(3));
        let r = talk_cue(n, 6, true, 2, DRAKE_FANG.id).unwrap();
        assert_eq!((r.event, r.advances), (201, false));
        assert_eq!(
            talk_cue(n, 6, true, 3, TALL_MOUNTAIN.id).unwrap().event,
            182
        );
        assert!(talk_cue(n, 6, true, 4, CLEADES.id)
            .unwrap()
            .outcome
            .accepts(17));
        assert_eq!(talk_cue(n, 6, true, 5, NAJI.id).unwrap().event, 761);
        assert_eq!(talk_cue(n, 6, true, 6, GILGAMESH.id).unwrap().event, 98);
        // Salamander and Magma at the lava falls.
        assert_eq!(defeat(n, 6, true, 7, 205, "Salamander"), Some(8));
        assert_eq!(defeat(n, 6, true, 7, 205, "Volcanic Bomb"), None);
        assert_eq!(
            battlefield(n, 6, true, 7, 205).map(|(f, mark, _)| (f, mark)),
            Some((23, CAULDRON_MARK.id))
        );
        assert_eq!(defeat(n, 6, true, 7, 159, "Tonberry Stabber"), None);
        assert_eq!(talk_cue(n, 6, true, 8, GILGAMESH.id).unwrap().event, 99);
        assert_eq!(talk_cue(n, 6, true, 9, NAJI.id).unwrap().event, 762);
        assert_eq!(next_step(line(n, 6).unwrap(), true, 10), None);
        // Bastok 7-1/7-2.
        assert!(talk_cue(n, 7, false, 0, ARGUS.id)
            .unwrap()
            .outcome
            .accepts(18));
        assert_eq!(talk_cue(n, 7, true, 0, CID.id).unwrap().event, 763);
        assert_eq!(
            battlefield(n, 7, true, 1, 122).map(|(f, mark, _)| (f, mark)),
            Some((24, ROMAEVE_MARK.id))
        );
        assert_eq!(talk_cue(n, 7, true, 2, CID.id).unwrap().event, 764);
        assert!(talk_cue(n, 7, true, 3, MALDUC.id)
            .unwrap()
            .outcome
            .accepts(19));
        assert_eq!(
            talk_cue(n, 7, true, 4, PRESIDENTS_OFFICE.id).unwrap().event,
            765
        );
        assert_eq!(talk_cue(n, 7, true, 5, HILDA.id).unwrap().event, 255);
        // The letter is the prize of On My Way; Karst then, and Gumbah's
        // scene afterwards, or for a save on its way to him.
        assert_eq!(arrival(n, 7, true, 6, None, 143), None);
        assert_eq!(fight(n, 7, true, 6, 144).unwrap().0, ON_MY_WAY_KEY);
        assert_eq!(talk_cue(n, 7, true, 7, KARST.id).unwrap().event, 766);
        assert_eq!(talk_cue(n, 8, false, 0, GUMBAH.id).unwrap().event, 177);
        assert_eq!(
            talk_cue(n, 7, true, 8, PRESIDENTS_OFFICE.id).unwrap().event,
            766
        );
        // Windurst 2-1 and 3-2: the hideout's door and the central tower's
        // gate, not an arrival in the Inner Horutoto Ruins.
        let w = Nation::Windurst;
        let find = |id: u32| {
            (1..=9u8)
                .find_map(|rank| {
                    line(w, rank)?
                        .steps
                        .iter()
                        .position(|s| matches!(s.trigger, Trigger::Talk(t) if t[0].npc.id == id))
                        .map(|i| (i as u8 - 1, rank))
                })
                .unwrap()
        };
        let (step, rank) = find(MAHOGANY_DOOR.id);
        assert_eq!(
            talk_cue(w, rank, true, step, MAHOGANY_DOOR.id)
                .unwrap()
                .event,
            46
        );
        assert_eq!(arrival(w, rank, true, step, None, 192), None);
        let (step, rank) = find(GATE_OF_LIGHT.id);
        let c = talk_cue(w, rank, true, step, GATE_OF_LIGHT.id).unwrap();
        assert_eq!((c.zone, c.event, c.params[1]), (192, 41, 66));
        // Windurst 6-1/6-2.
        for (npc, event) in [
            (RAKOH_BUUMA, 557),
            (MOKYOKYO, 700),
            (ZOKIMA_ROKIMA, 350),
            (JANSHURA_RASHURA, 451),
        ] {
            let c = talk_cue(w, 6, false, 0, npc.id).unwrap();
            assert_eq!((c.zone, c.event, c.advances), (npc.zone, event, true));
        }
        assert_eq!(
            talk_cue(w, 6, true, 0, HAKKURU_RINKURU.id).unwrap().event,
            456
        );
        // The Jacks at the gate, the gate, and the fountain's scene, which
        // ends 6-1. An older save past the gate does the old steps.
        assert_eq!(arrival(w, 6, true, 1, None, 194), None);
        assert_eq!(
            battlefield(w, 6, true, 1, 194).map(|(f, gate, _)| (f, gate)),
            Some((26, LABORATORY_GATE.id))
        );
        let jacks = EXTRA_STAGE as u8;
        assert_eq!(
            talk_cue(w, 6, true, jacks, LABORATORY_GATE.id)
                .unwrap()
                .event,
            68
        );
        assert_eq!(arrival(w, 6, true, 2, None, 170), Some(EXTRA_STAGE + 1));
        assert_eq!(
            talk_cue(w, 6, true, jacks + 1, MOKYOKYO.id).unwrap().event,
            705
        );
        let after = talk_cue(w, 6, true, 2, HAKKURU_RINKURU.id).unwrap();
        assert_eq!((after.event, after.advances), (459, false));
        for (k, name) in FOUNTAIN_ACES.iter().enumerate() {
            let stage = 3 + k as u8;
            assert_eq!(
                defeat(w, 6, true, stage, 170, name),
                Some(usize::from(stage) + 1)
            );
            assert_eq!(defeat(w, 6, true, stage, 146, name), None);
        }
        assert_eq!(
            talk_cue(w, 6, true, 7, AJIDO_FOUNTAIN.id).unwrap().event,
            50
        );
        assert_eq!(
            talk_cue(w, 6, true, 8, HAKKURU_RINKURU.id).unwrap().event,
            461
        );
        assert_eq!(talk_cue(w, 6, true, 9, MOKYOKYO.id).unwrap().event, 705);
        assert_eq!(
            talk_cue(w, 6, true, 10, VESTAL_CHAMBER.id).unwrap().event,
            310
        );
        for (k, name) in BALGA_CHAMPIONS.iter().enumerate() {
            let stage = 11 + k as u8;
            assert_eq!(
                defeat(w, 6, true, stage, 146, name),
                Some(usize::from(stage) + 1)
            );
        }
        assert_eq!(
            talk_cue(w, 6, true, 15, VESTAL_CHAMBER.id).unwrap().event,
            312
        );
        assert_eq!(next_step(line(w, 6).unwrap(), true, 16), None);
        // Bastok 8-1/8-2.
        assert!(talk_cue(n, 8, false, 0, RASHID.id)
            .unwrap()
            .outcome
            .accepts(20));
        assert_eq!(talk_cue(n, 8, true, 0, IRON_EATER.id).unwrap().event, 767);
        for (k, name) in QUICKSAND_ANTICA.iter().enumerate() {
            let stage = 1 + k as u8;
            assert_eq!(
                defeat(n, 8, true, stage, 208, name),
                Some(usize::from(stage) + 1)
            );
        }
        assert_eq!(
            talk_cue(n, 8, true, 4, TALEKEEPER_STATUE.id).unwrap().event,
            11
        );
        assert_eq!(talk_cue(n, 8, true, 5, ZEID_MURAL.id).unwrap().event, 10);
        assert_eq!(talk_cue(n, 8, true, 6, IRON_EATER.id).unwrap().event, 768);
        assert!(talk_cue(n, 8, true, 7, CLEADES.id)
            .unwrap()
            .outcome
            .accepts(21));
        assert_eq!(talk_cue(n, 8, true, 8, DRAKE_FANG.id).unwrap().event, 202);
        assert_eq!(talk_cue(n, 8, true, 9, KUFTAL_WOOD.id).unwrap().event, 13);
        assert_eq!(talk_cue(n, 8, true, 10, DRAKE_FANG.id).unwrap().event, 204);
        // The Galka's gathering plays on the way out of the Zeruhn Mines and
        // ends 8-2; Iron Eater's word about it comes afterwards.
        assert_eq!(talk_cue(n, 8, true, 11, GUMBAH.id), None);
        assert_eq!(arrival(n, 8, true, 11, None, 234), None);
        assert_eq!(arrival(n, 8, true, 11, Some(235), 234), None);
        assert_eq!(arrival(n, 8, true, 11, Some(172), 234), Some(12));
        assert!(routes::ends(line(n, 8).unwrap(), 12));
        let after = talk_cue(n, 9, false, 0, IRON_EATER.id).unwrap();
        assert_eq!((after.event, after.advances), (769, false));
        assert_eq!(talk_cue(n, 8, true, 12, IRON_EATER.id).unwrap().event, 769);
        assert_eq!(next_step(line(n, 8).unwrap(), true, 13), None);
        // Windurst 7-1/7-2.
        assert_eq!(
            talk_cue(w, 7, false, 0, ZOKIMA_ROKIMA.id).unwrap().event,
            360
        );
        assert_eq!(
            talk_cue(w, 7, true, 0, TOSUKA_PORIKA.id).unwrap().event,
            715
        );
        assert_eq!(
            talk_cue(w, 7, true, 1, ANIMASTERY_TOME.id).unwrap().event,
            69
        );
        assert_eq!(
            talk_cue(w, 7, true, 2, TOSUKA_PORIKA.id).unwrap().event,
            724
        );
        assert_eq!(
            talk_cue(w, 7, true, 3, JANSHURA_RASHURA.id).unwrap().event,
            473
        );
        assert_eq!(talk_cue(w, 7, true, 4, LEEPE_HOPPE.id).unwrap().event, 734);
        assert_eq!(talk_cue(w, 7, true, 5, KERUTOTO.id).unwrap().event, 736);
        assert_eq!(talk_cue(w, 7, true, 6, VANONO.id).unwrap().event, 264);
        assert_eq!(
            talk_cue(w, 7, true, 7, RUKUSUSU_TEMPLE.id).unwrap().event,
            23
        );
        // At the door of the room she reads in, which lets out again.
        assert_eq!(
            talk_cue(w, 7, true, 7, UGGALEPIH_DOOR.id).unwrap().event,
            23
        );
        let at = |z| glam::Vec3::new(340., 0., z);
        assert!(opens_from_inside(UGGALEPIH_DOOR.id, at(333.)));
        assert!(!opens_from_inside(UGGALEPIH_DOOR.id, at(329.)));
        assert!(!opens_from_inside(CRACKED_WALL.id, at(333.)));
        assert_eq!(talk_cue(w, 7, true, 8, LEEPE_HOPPE.id).unwrap().event, 742);
        assert_eq!(next_step(line(w, 7).unwrap(), true, 9), None);
        // Mission NPCs of the new areas.
        assert!(area_npcs(169).iter().any(|x| x.id == ANIMASTERY_TOME.id));
        assert!(area_npcs(208).iter().any(|x| x.id == TALEKEEPER_STATUE.id));
        assert!(area_npcs(170).iter().any(|x| x.id == AJIDO_FOUNTAIN.id));
        assert!(area_npcs(252).iter().any(|x| x.id == GILGAMESH.id));
    }

    #[test]
    fn rank_six_defeat_opponents_are_bound_owned_hostiles() {
        // Gate N5: every Defeat step's opponent has an authored encounter
        // on its owned row (the N5 Defeat steps of the new area hostiles).
        let catalog = crate::enemies::builtin().unwrap();
        for (id, level) in [
            (0x010a_a004, 58),
            (0x010a_a005, 58),
            (0x010a_a006, 59),
            (0x010a_a007, 60),
            (0x0109_2007, 59),
            (0x0109_2008, 58),
            (0x0109_2009, 59),
            (0x0109_200a, 61),
            (0x010d_0003, 62),
            (0x010d_0004, 63),
            (0x010d_0005, 64),
        ] {
            let d = catalog.actor(id).unwrap();
            assert_eq!((d.level, d.base_exp, d.gil), (level, 0, 0));
        }
        assert!(catalog.actor(0x0109_f0c0).unwrap().level <= RANK_SIX_LEVEL);
    }

    #[test]
    fn bastok_ranks_nine_and_ten_walk_through_the_owned_events() {
        // Gate N6: Bastok 9-1 (the table's rank 9) and 9-2 (rank 10, the
        // owned "rank 10" of 237/782 closes the chain).
        let n = Nation::Bastok;
        let a = talk_cue(n, 9, false, 0, MALDUC.id).unwrap();
        assert!(a.advances && a.outcome.accepts(22) && !a.outcome.accepts(31));
        assert_eq!(a.params, menu(22));
        assert_eq!(talk_cue(n, 9, true, 0, ALOIS.id).unwrap().event, 773);
        assert_eq!(talk_cue(n, 9, true, 0, MALDUC.id).unwrap().event, 1002);
        assert_eq!(talk_cue(n, 9, true, 1, DANCING_WOLF.id).unwrap().event, 102);
        let r = talk_cue(n, 9, true, 1, ALOIS.id).unwrap();
        assert_eq!((r.event, r.advances), (774, false));
        assert_eq!(
            battlefield(n, 9, true, 2, 212).map(|(f, mark, _)| (f, mark)),
            Some((25, GUSTAV_MARK.id))
        );
        assert_eq!(talk_cue(n, 9, true, 2, DANCING_WOLF.id).unwrap().event, 103);
        assert_eq!(talk_cue(n, 9, true, 3, DANCING_WOLF.id).unwrap().event, 104);
        assert_eq!(talk_cue(n, 9, true, 3, ALOIS.id).unwrap().event, 775);
        let done = talk_cue(n, 9, true, 4, ALOIS.id).unwrap();
        assert_eq!((done.event, done.advances), (776, true));
        assert_eq!(next_step(line(n, 9).unwrap(), true, 5), None);
        let a = talk_cue(n, 10, false, 0, RASHID.id).unwrap();
        assert!(a.outcome.accepts(23) && a.params == menu(23));
        assert_eq!(talk_cue(n, 10, true, 0, IRON_EATER.id).unwrap().event, 780);
        assert_eq!(talk_cue(n, 10, true, 1, THRONE_ROOM.id).unwrap().event, 11);
        assert!(defeat(n, 10, true, 2, 165, "Zeid").is_some());
        assert!(defeat(n, 10, true, 2, 165, "Shadow of Rage").is_none());
        assert_eq!(talk_cue(n, 10, true, 3, THRONE_ROOM.id).unwrap().event, 12);
        for stage in [4, 5] {
            assert!(defeat(n, 10, true, stage, 165, "Shadow of Rage").is_some());
        }
        assert!(defeat(n, 10, true, 6, 165, "Zeid").is_some());
        assert_eq!(talk_cue(n, 10, true, 7, THRONE_ROOM.id).unwrap().event, 13);
        let end = talk_cue(n, 10, true, 8, IRON_EATER.id).unwrap();
        assert_eq!((end.event, end.advances), (782, true));
        // The Throne Room's 9-2 opponents are bound owned hostiles (rows 7-10).
        let catalog = crate::enemies::builtin().unwrap();
        for (id, level) in [
            (0x010a_5007, 68),
            (0x010a_5008, 70),
            (0x010a_5009, 66),
            (0x010a_500a, 66),
        ] {
            let d = catalog.actor(id).unwrap();
            assert_eq!((d.level, d.base_exp, d.gil), (level, 0, 0));
            assert!(d.level <= RANK_TEN_LEVEL);
        }
        // The chain closes: rank 10 completes the record and titles it.
        let mut state = crate::other_nations::State::default();
        state.adopt(n).unwrap();
        for rank in 1..=10u8 {
            let line = line(n, rank).unwrap();
            for _ in routes::walk(line) {
                state.perform_step(n).unwrap();
            }
            assert_eq!(state.progress(n).rank(), rank);
        }
        assert!(state.progress(n).titled());
        assert_eq!(state.line(), None);
    }

    #[test]
    fn windurst_ranks_eight_to_ten_walk_through_the_owned_events() {
        // Gate N6: Windurst 8-1/8-2 (rank 8), 9-1 (rank 9), 9-2 (rank 10).
        let n = Nation::Windurst;
        let a = talk_cue(n, 8, false, 0, RAKOH_BUUMA.id).unwrap();
        assert_eq!((a.zone, a.event), (241, 578));
        assert_eq!(talk_cue(n, 8, true, 0, MORENO_TOENO.id).unwrap().event, 752);
        assert_eq!(talk_cue(n, 8, true, 1, SEDAL_GODJAL.id).unwrap().event, 118);
        assert!(defeat(n, 8, true, 2, 149, DAVOI_ORC).is_some());
        assert!(defeat(n, 8, true, 2, 149, "Orcish Fighter").is_none());
        assert_eq!(talk_cue(n, 8, true, 3, SEDAL_GODJAL.id).unwrap().event, 120);
        assert_eq!(talk_cue(n, 8, true, 4, MORENO_TOENO.id).unwrap().event, 758);
        let accept = talk_cue(n, 8, true, 6, APURURU.id).unwrap();
        assert_eq!(accept.event, 588);
        assert!(accept.outcome.accepts(1) && !accept.outcome.accepts(2));
        assert_eq!(
            talk_cue(n, 8, true, 9, TOSUKA_PORIKA.id).unwrap().event,
            801
        );
        assert_eq!(talk_cue(n, 8, true, 8, CRACKED_WALL.id).unwrap().event, 71);
        assert_eq!(talk_cue(n, 8, true, 12, SHANTOTTO.id).unwrap().event, 397);
        assert_eq!(
            talk_cue(n, 8, true, 14, GATE_OF_DARKNESS.id).unwrap().event,
            75
        );
        let done = talk_cue(n, 8, true, 15, APURURU.id).unwrap();
        assert_eq!((done.event, done.advances), (609, true));
        assert_eq!(
            talk_cue(n, 9, true, 4, MANDRAGORA_WARDEN.id).unwrap().event,
            13
        );
        assert_eq!(arrival(n, 9, true, 6, None, 170), Some(7));
        assert_eq!(talk_cue(n, 10, true, 1, QUHAU_SPRING.id).unwrap().event, 4);
        assert_eq!(arrival(n, 10, true, 2, None, 168), Some(3));
        assert_eq!(
            talk_cue(n, 10, true, 3, UGGALEPIH_RUBBLE.id).unwrap().event,
            68
        );
        for (stage, name) in (6u8..).zip(MOON_READING) {
            assert!(defeat(n, 10, true, stage, 170, name).is_some(), "{name}");
        }
        // Walking into Windurst Walls ends the story.
        assert_eq!(arrival(n, 10, true, 14, None, 239), Some(EXTRA_STAGE));
        let word = talk_cue(n, 10, true, 14, KUPIPI.id).unwrap();
        assert_eq!((word.event, word.advances), (408, false));
        assert_eq!(next_step(line(n, 10).unwrap(), true, 15), None);
        // The new opponents are bound owned hostiles.
        let catalog = crate::enemies::builtin().unwrap();
        let fenrir = catalog.actor(0x010a_a001).unwrap();
        assert_eq!((fenrir.level, fenrir.base_exp, fenrir.gil), (70, 0, 0));
        // Davoi's own Orc, an ordinary notorious monster of the field.
        assert_eq!(catalog.actor(0x0109_51a9).unwrap().level, 71);
        // Rank 8 holds codes above 63 (the KEY2 record) and returns them all.
        let mut held = crate::key_items::KeyItems::default();
        let mut wide = false;
        let eight = line(n, 8).unwrap();
        for step in routes::walk(eight)
            .into_iter()
            .map(|i| eight.step(i).unwrap())
        {
            step.take.iter().for_each(|k| assert!(held.take(*k)));
            step.grant.iter().for_each(|k| assert!(held.grant(*k)));
            let bytes = held.encode().unwrap();
            wide |= &bytes[..4] == b"FKY2";
            assert_eq!(crate::key_items::KeyItems::decode(&bytes).unwrap(), held);
        }
        assert!(wide && !held.used());
        // The chain closes at rank 10.
        let mut state = crate::other_nations::State::default();
        state.adopt(n).unwrap();
        for rank in 1..=10u8 {
            for _ in routes::walk(line(n, rank).unwrap()) {
                state.perform_step(n).unwrap();
            }
        }
        assert!(state.progress(n).titled());
    }
}
