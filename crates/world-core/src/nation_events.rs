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
//! of the rank-2 journeys is engine-authored too: both nations visit San
//! d'Oria first and the third nation second (the owned scripts carry both
//! orders; the record holds no route).
//!
//! A rank listed here replaces that rank's placeholder row of
//! `other-nations.txt` (giver, travel target, generic pages); the row keeps
//! the rank's reward. The save record is unchanged: `other_nations::Progress`
//! holds rank, stage and active, and for a rank of this table the stage
//! counts the steps done after acceptance (step `stage + 1` is next).
use crate::key_items::KeyItem;
use crate::other_nations::Nation;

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
    /// Defeating a hostile whose name contains `name` in area `zone` (an
    /// empty name: any hostile of the area).
    Defeat { zone: u16, name: &'static str },
    /// Gate N3: winning an owned battlefield formation (`battle_group`,
    /// entered at `entrance`) whose boss is `boss` in area `zone`.
    Battlefield {
        zone: u16,
        formation: u32,
        entrance: Npc,
        boss: u32,
    },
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
    /// Owned evidence: zone, event and message numbers.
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
/// The gate guards "in charge of assigning missions" (owned text, each zone's
/// events 1000-1007): Bastok Mines, Markets, Port Bastok, Metalworks.
pub const RASHID: Npc = npc(234, 0x006, "Rashid");
pub const CLEADES: Npc = npc(235, 0x033, "Cleades");
pub const ARGUS: Npc = npc(236, 0x001, "Argus");
pub const MALDUC: Npc = npc(237, 0x031, "Malduc");
pub const MAKARIM: Npc = npc(172, 0x05d, "Makarim");
pub const RASMUS: Npc = npc(172, 0x056, "Rasmus");
pub const NAJI: Npc = npc(237, 0x02d, "Naji");
/// 237/503 and 504: Cid's own script warps him to (-12.6, 11.0, 2.4) at
/// the start (his laboratory); the shots frame him there.
pub const CID: Npc = npc(237, 0x02b, "Cid").at([-12.6, 11.0, 2.4]);
pub const AYAME: Npc = npc(237, 0x02f, "Ayame");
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
/// 0x010f2012) and the entity whose block holds her events (0x010f2013),
/// placed where the area's Kupipi stands (both play the same events).
pub const KUPIPI: Npc = npc(242, 0x012, "Kupipi");
pub const KUPIPI_EVENTS: Npc = npc(242, 0x013, "Kupipi").at([-2.0, -0.8, -11.0]);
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

const BASTOK_1: [Step; 13] = [
    Step {
        mission: "1-1",
        title: "The Zeruhn Report",
        trigger: Trigger::Talk(&BASTOK_FIRST),
        params: NONE,
        outcome: Outcome::Equals(0),
        journal: "Speak to a gate guard in charge of missions (Rashid, Cleades, Argus or Malduc).",
        log: "Mission accepted: The Zeruhn Report.",
        reminders: &[],
        evidence: "235/1000 (also 234, 236, 237): msgs 6505-6513 'Your first assignment... collect a report from the overseer'; 0x1001 = 0 on 'Yes, I have.'",
        grant: K,
        take: K,
    },
    Step {
        mission: "1-1",
        title: "The Zeruhn Report",
        trigger: Trigger::Talk(&[talk(MAKARIM, 121)]),
        params: NONE,
        outcome: Outcome::Always,
        journal: "Collect the report from Makarim, the overseer deep in the Zeruhn Mines.",
        log: "Obtained key item: Zeruhn Report.",
        reminders: &[talk(RASMUS, 120)],
        evidence: "172/121 msgs 7314-7315 'My report is ready... give my report to Naji'; 172/120 msg 7313 (Rasmus points to Makarim)",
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
        evidence: "237/710 (player block; Naji, Lucius) msgs 7515-7529 'you've brought the report from the Zeruhn Mines... This was your first mission'",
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
        evidence: "235/1001 msg 6504 option 1 'A Geological Survey.'; msgs 6514-6516 'The Chief Engineer... Cid'; 0x1001 = picked option",
        grant: K,
        take: K,
    },
    Step {
        mission: "1-2",
        title: "A Geological Survey",
        trigger: Trigger::Talk(&[talk(CID, 503)]),
        params: NONE,
        outcome: Outcome::Always,
        journal: "See Chief Engineer Cid on the second floor of the Metalworks.",
        log: "Cid hands you his survey device.",
        reminders: &BASTOK_BUSY,
        evidence: "237/503 (player block; Cid, Raibaht) msgs 7530-7543 'Take this to the Dangruf Wadi near South Gustaberg... find a place where this changes color'",
        grant: K,
        take: K,
    },
    Step {
        mission: "1-2",
        title: "A Geological Survey",
        trigger: Trigger::Arrive(191),
        params: NONE,
        outcome: Outcome::Always,
        journal: "Take Cid's device to the wadi near South Gustaberg and find where it changes color.",
        log: "Cid's device turns red.",
        reminders: &[talk(CID, 502)],
        evidence: "237/503 msg 7540 'the Dangruf Wadi near South Gustaberg' (zone 191; engine-authored: arriving there turns the device); 237/504 msg 7544 'red, as I thought'",
        grant: K,
        take: K,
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
        evidence: "237/504 (player block; Cid, Volker) msgs 7544-7558 'for your second mission, you've done very well'",
        grant: K,
        take: K,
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
        evidence: "235/1001 msg 6504 option 2 'Fetichism.'; msgs 6517-6519 'hunt these beastmen, the Quadav... bring back [items 606-609]'",
        grant: K,
        take: K,
    },
    Step {
        mission: "1-3",
        title: "Fetichism",
        trigger: Trigger::Defeat {
            zone: 107,
            name: "Young Quadav",
        },
        params: NONE,
        outcome: Outcome::Always,
        journal: "Hunt the Quadav near South Gustaberg for the four doll parts (0 of 4).",
        log: "You find a part of a Quadav doll (1 of 4).",
        reminders: &BASTOK_BUSY,
        evidence: "235/1001 msgs 6517-6518 (Palborough Mines, Quadav, items 606-609); engine-authored: one part per Quadav defeated; Gate B1 stand-in: the Palborough Mines' only hostile here is the lv 23 Copper Quadav authored for 3-1 and Kazham (bound by fingerprint), not a rank-1 fight, so the engine's Young Quadav (lv 10) of South Gustaberg (107) stand for the mine's Quadav",
        grant: K,
        take: K,
    },
    Step {
        mission: "1-3",
        title: "Fetichism",
        trigger: Trigger::Defeat {
            zone: 107,
            name: "Young Quadav",
        },
        params: NONE,
        outcome: Outcome::Always,
        journal: "Hunt the Quadav near South Gustaberg for the four doll parts (1 of 4).",
        log: "You find a part of a Quadav doll (2 of 4).",
        reminders: &BASTOK_BUSY,
        evidence: "as above",
        grant: K,
        take: K,
    },
    Step {
        mission: "1-3",
        title: "Fetichism",
        trigger: Trigger::Defeat {
            zone: 107,
            name: "Young Quadav",
        },
        params: NONE,
        outcome: Outcome::Always,
        journal: "Hunt the Quadav near South Gustaberg for the four doll parts (2 of 4).",
        log: "You find a part of a Quadav doll (3 of 4).",
        reminders: &BASTOK_BUSY,
        evidence: "as above",
        grant: K,
        take: K,
    },
    Step {
        mission: "1-3",
        title: "Fetichism",
        trigger: Trigger::Defeat {
            zone: 107,
            name: "Young Quadav",
        },
        params: NONE,
        outcome: Outcome::Always,
        journal: "Hunt the Quadav near South Gustaberg for the four doll parts (3 of 4).",
        log: "You find a part of a Quadav doll (4 of 4).",
        reminders: &BASTOK_BUSY,
        evidence: "as above",
        grant: K,
        take: K,
    },
    Step {
        mission: "1-3",
        title: "Fetichism",
        trigger: Trigger::Talk(&BASTOK_RANK_UP),
        params: NONE,
        outcome: Outcome::Always,
        journal: "Present all four doll parts to a gate guard.",
        log: "Mission complete: Fetichism. You are now Bastok rank 2.",
        reminders: &[],
        evidence: "235/1004 (also 234, 236, 237) msgs 6520-6527 'you've brought all four parts of the doll. I am raising your rank to 2'",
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
        evidence: "235/1001 (also 234, 236, 237) msg 6504 option 3 'The Crystal Line.'; msgs 6528-6532 'the Crag of Dem... Chief Cid... bring back a faded crystal'; 0x1001 = 3",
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
        log: "Cid asks you to drain a crystal on a Telepoint near the Crag of Dem.",
        reminders: &BASTOK_BUSY,
        evidence: "237/505 msgs 7559-7566 'a strong crystal resonance on a straight line between that structure and Jeuno... Place a crystal on a Telepoint... bring back the faded crystal'",
        grant: K,
        take: K,
    },
    Step {
        mission: "2-1",
        title: "The Crystal Line",
        trigger: Trigger::Arrive(108),
        params: NONE,
        outcome: Outcome::Always,
        journal: "Take a crystal to a Telepoint by the Crag of Dem in the Konschtat Highlands.",
        log: "The Telepoint drains your crystal: you obtain a faded crystal.",
        reminders: &[talk(CID, 502)],
        evidence: "stand-in arrival: the Telepoint trade (237/505 msgs 7564-7566) is carried out on arriving in the Konschtat Highlands (108), where 235/1001 msg 6528 places the Crag of Dem",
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
        evidence: "237/506 msgs 7567-7574 'Good, you've brought back [item 613 faded crystal]... deliver this to him... Ayame and Naji should be on guard near the President's Office'",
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
        evidence: "237/712 msgs 7579-7587 'This is a report on the investigation of the Crystal Line. It is addressed to our captain'; 237/711 msgs 7575-7578 (Naji: 'could you give it to Ayame instead?')",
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
        evidence: "235/1001 msg 6504 option 4 'Wading Beasts.'; msgs 6533-6534 'You are to collect [item, parameter 7] from beasts in the Dangruf Wadi. Senator Alois is in need of some'; 0x1001 = 4",
        grant: K,
        take: K,
    },
    Step {
        mission: "2-2",
        title: "Wading Beasts",
        trigger: Trigger::Defeat {
            zone: 191,
            name: "Lizard",
        },
        params: NONE,
        outcome: Outcome::Always,
        journal: "Collect a lizard egg from the beasts of the wadi near South Gustaberg.",
        log: "You find a lizard egg.",
        reminders: &BASTOK_BUSY,
        evidence: "the Dangruf Wadi (zone 191, as for 1-2); engine-authored: one of its lizards (LandSandBoat's Rock and Steam Lizards) holds the egg; item 4362 'lizard egg' (235/1001 msg 8161 'lizard eggs again')",
        grant: K,
        take: K,
    },
    Step {
        mission: "2-2",
        title: "Wading Beasts",
        trigger: Trigger::Talk(&[talk_with(ALOIS, 372, item(LIZARD_EGG))]),
        params: NONE,
        outcome: Outcome::Always,
        journal: "Bring the lizard egg to Senator Alois in the President's Office.",
        log: "Mission complete: Wading Beasts.",
        reminders: &BASTOK_BUSY,
        evidence: "237/372 (player block; Alois, Iron Eater) msgs 7588-7601 'Oooh! You've brought me [item]! I just love these cooked--'",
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
        evidence: "235/1001 msg 6504 option 5 'The Emissary.'; msgs 6535-6536 'speak to Sir Naji of the Mythril Musketeers at the President's Office'; 0x1001 = 5",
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
        evidence: "237/713 (player block; Lucius, Karst, Naji) msgs 7602-7636 'go to San d'Oria and Windurst... This is your letter of introduction. Present it to the consuls'",
        grant: &[KeyItem::LetterOfIntroduction],
        take: K,
    },
    Step {
        mission: "2-3",
        title: "The Emissary",
        trigger: Trigger::Talk(&[talk(HELAKU, 536)]),
        params: NONE,
        outcome: Outcome::Always,
        journal: "Present the letter at the Consulate of Bastok in Northern San d'Oria (Consul Helaku).",
        log: "Helaku sends you to Monarlais Halver for a formal mission order.",
        reminders: &[talk(NAJI, 713)],
        evidence: "231/536 msgs 11365-11393 'the consul from Bastok... go to Chateau d'Oraguille and speak to Monarlais Halver'",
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
        log: "Halver orders you to defeat the camp head of the Ghelsba highland encampment.",
        reminders: &[talk(HELAKU, 541)],
        evidence: "233/501 msgs 7048-7058 'infiltrate Ghelsba Outpost... the highland encampment... defeat the camp head, a \"Warchief Vatgit\"'",
        grant: K,
        take: K,
    },
    Step {
        mission: "2-3",
        title: "The Emissary",
        trigger: Trigger::Defeat {
            zone: 141,
            name: "Orcish",
        },
        params: NONE,
        outcome: Outcome::Always,
        journal: "Defeat the Orc camp head at the highland encampment beyond Ghelsba Outpost.",
        log: "The highland encampment's Orcs fall back.",
        reminders: &[talk(HELAKU, 542)],
        evidence: "stand-in: Warchief Vatgit is not in this world; 233/501 msg 7056 'cross the river... the camps up on a ridge' (Fort Ghelsba, 141); the engine's Orcish Grunt (lv 16) stands for him",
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
        log: "San d'Oria will certify you; your next goal is Windurst.",
        reminders: &[],
        evidence: "231/543 msgs 11396-11401 'you went to defeat Warchief Vatgit... your next goal is Windurst!'",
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
        log: "Melek and Gold Skull brief you: receive a key at Heavens Tower and defeat the beast in Giddeus.",
        reminders: &[],
        evidence: "240/61 (Melek, Gold Skull) msgs 3267-3278 'I heard about your activities in San d'Oria... receive a key from Heavens Tower... defeat the heinous beast'",
        grant: K,
        take: K,
    },
    Step {
        mission: "2-3",
        title: "The Emissary",
        trigger: Trigger::Talk(&[talk(KUPIPI_EVENTS, 242), talk(KUPIPI, 242)]),
        params: NONE,
        outcome: Outcome::Always,
        journal: "Receive the key to the depths of Giddeus from Kupipi in Heavens Tower.",
        log: "Kupipi gives you the key to the Yagudo's deeper dwellings.",
        reminders: &[talk(GOLD_SKULL, 62), talk(MELEK, 64)],
        evidence: "242/242 msgs 536-540 'A terrible monster has appeared deep within their caves... Here is the key'; 240/62 msg 3279 (Gold Skull)",
        grant: K,
        take: K,
    },
    Step {
        mission: "2-3",
        title: "The Emissary",
        trigger: Trigger::Defeat {
            zone: 145,
            name: "Zhuu Buxu",
        },
        params: NONE,
        outcome: Outcome::Always,
        journal: "Defeat the beast that lurks in the innermost part of Giddeus.",
        log: "The beast in the depths of Giddeus is slain.",
        reminders: &[
            talk(KUPIPI_EVENTS, 243),
            talk(KUPIPI, 243),
            talk(GOLD_SKULL, 62),
        ],
        evidence: "240/61 msgs 3271-3273 'a giant monster that appeared in the depths of Giddeus... defeat the heinous beast'; stand-in: no such monster is in this world, the engine's Zhuu Buxu (lv 16) at the depths of Giddeus (145) stands for it",
        grant: K,
        take: K,
    },
    Step {
        mission: "2-3",
        title: "The Emissary",
        trigger: Trigger::Talk(&[talk(KUPIPI_EVENTS, 244), talk(KUPIPI, 244)]),
        params: NONE,
        outcome: Outcome::Always,
        journal: "Return to Kupipi in Heavens Tower.",
        log: "Kupipi congratulates you; tell Melek of your success.",
        reminders: &[],
        evidence: "242/244 msgs 542-545 'You made it back in one piece!... inform Lady Melek in the Consulate of Bastok'",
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
        reminders: &[talk(KUPIPI_EVENTS, 245), talk(KUPIPI, 245)],
        evidence: "240/66 msgs 3285-3288 '...! The Shadow Lord...!? ... Take this report to the President's Office in Bastok'",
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
        evidence: "237/714 (player block; Naji, Karst, Lucius) msgs 7637-7657 'You've been to San d'Oria and Windurst already?... What have you learned... Good work'",
        grant: K,
        take: &[KeyItem::LetterOfIntroduction, KeyItem::KindredReport],
    },
];

/// One of the Four Musketeers' twenty Copper Quadav (3-1), numbered.
macro_rules! musketeer_defeats {
    ($($n:literal $m:literal),*) => {
        [$(Step {
            mission: "3-1",
            title: "The Four Musketeers",
            trigger: Trigger::Defeat { zone: 143, name: "Copper Quadav" },
            params: NONE,
            outcome: Outcome::Always,
            journal: concat!("Defeat twenty Copper Quadav (", $n, " of 20)."),
            log: concat!("Copper Quadav defeated (", $m, " of 20)."),
            reminders: &[talk(AYAME_PASHHOW, 10)],
            evidence: "147/120 msg 7340 'Our mission targets are the Copper Quadav... eliminate twenty of them each'; stand-in: Beadeaux's Copper Quadav are not in this world (its Quadav are lv 36-66), the engine's Copper Quadav (lv 23) stand in the Palborough Mines (143)",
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
            evidence: "235/1001 msg 6504 option 10 'The Four Musketeers.'; msgs 6537-6540 'an offensive on the Quadav stronghold... go meet Iron Eater'; 0x1001 = 10",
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
            evidence: "237/715 msgs 7767-7791 'mount an assault on the Quadav stronghold in Beadeaux... Each of you are to defeat twenty Copper Quadav'; 0x1001 = 0 on 'Right away.'",
            grant: K,
            take: K,
        },
        Step {
            mission: "3-1",
            title: "The Four Musketeers",
            trigger: Trigger::Talk(&[talk(AYAME_BEADEAUX, 120)]),
            params: NONE,
            outcome: Outcome::Always,
            journal: "Go through the Pashhow Marshlands to the rendezvous point just inside Beadeaux.",
            log: "At the rendezvous Ayame gives the order: twenty Copper Quadav each.",
            reminders: &[talk(IRON_EATER, 716), talk(NAJI, 717), talk(AYAME, 718)],
            evidence: "147/120 (Naji, Ayame, Hani, Dalzakk) msgs 7339-7344 'We are in Beadeaux... eliminate twenty of them each, then... regroup in the Pashhow Marshlands'",
            grant: K,
            take: K,
        },
    ];
    let tail: [Step; 10] = [
        Step {
            mission: "3-1",
            title: "The Four Musketeers",
            trigger: Trigger::Talk(&[talk(AYAME_PASHHOW, 11)]),
            params: NONE,
            outcome: Outcome::Always,
            journal: "Regroup with the Musketeers in the Pashhow Marshlands beyond the Beadeaux exit.",
            log: "Mission complete: The Four Musketeers.",
            reminders: &[],
            evidence: "109/11 msgs 7876-7885 'Good. You have all done well. We seem to be only missing Naji...'; 109/10 msg 7874 'Still haven't got your twenty, huh.'",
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
            evidence: "235/1001 msg 6504 option 11 'To the Forsaken Mines.'; msgs 6541-6544 'The Gusgen Mines in the Konschtat Highlands... A Galka adventurer named Davyad... [item 563 glocolite]'; 0x1001 = 11",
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
            log: "Davyad tells you of the monster in the groundwater pools.",
            reminders: &BASTOK_BUSY,
            evidence: "234/54 msgs 10710-10714 'you want to know about glocolite... A special monster lives in one of them... defeat it and you'll get your [item]'",
            grant: K,
            take: K,
        },
        Step {
            mission: "3-2",
            title: "To the Forsaken Mines",
            trigger: Trigger::Defeat {
                zone: 196,
                name: "",
            },
            params: NONE,
            outcome: Outcome::Always,
            journal: "Lure out and defeat the monster of the Gusgen Mines' groundwater for its glocolite.",
            log: "You obtain a chunk of glocolite.",
            reminders: &[talk_with(DAVYAD, 54, item(GLOCOLITE))],
            evidence: "235/1001 msg 6541 (the Gusgen Mines, zone 196); engine-authored stand-in: the pool's lured monster is not placed, so any monster of the mines yields the glocolite",
            grant: K,
            take: K,
        },
        Step {
            mission: "3-2",
            title: "To the Forsaken Mines",
            trigger: Trigger::Talk(&guards_with(1006, item(GLOCOLITE))),
            params: NONE,
            outcome: Outcome::Always,
            journal: "Hand the glocolite to a gate guard.",
            log: "Mission complete: To the Forsaken Mines.",
            reminders: &[],
            evidence: "235/1006 (also 234, 236, 237) msg 6545 'You have succeeded in bringing back [item]... This discovery may help rejuvenate Bastok's economy!'",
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
            evidence: "235/1001 msg 6504 option 12 'Jeuno.'; msgs 6546-6548 'Sir Lucius wishes to see you... his office... at the top of the Metalworks'; 0x1001 = 12",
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
            evidence: "237/322 (Lucius, Hans) msgs 7795-7801 'missions centered around our embassy in Jeuno... a letter of introduction, which you will present at our embassy'",
            grant: &[KeyItem::LetterToTheAmbassador],
            take: K,
        },
        Step {
            mission: "3-3",
            title: "Jeuno",
            trigger: Trigger::Talk(&[talk(BASTOK_EMBASSY, 41)]),
            params: NONE,
            outcome: Outcome::Always,
            journal: "Present the letter at the Bastokan Embassy in Ru'Lude Gardens.",
            log: "The ambassador is away investigating Delkfutt's Tower.",
            reminders: &BASTOK_BUSY,
            evidence: "243/41 (Goggehn, Wolfgang, Monberaux) msgs 9981-10022 'the ambassador isn't in... out investigating Delkfutt's Tower... go to Delkfutt's Tower and tell us how he's doing'",
            grant: K,
            take: &[KeyItem::LetterToTheAmbassador],
        },
        Step {
            mission: "3-3",
            title: "Jeuno",
            trigger: Trigger::Talk(&[talk(ALTAIR_DOOR, 1)]),
            params: NONE,
            outcome: Outcome::Always,
            journal: "Search Delkfutt's Tower on Qufim Island for the ambassador (its lower floors).",
            log: "You find Ambassador Altair; he will meet you at the embassy.",
            reminders: &[talk(GOGGEHN, 66)],
            evidence: "184/1 (Cermet Door 0x010b811a) msgs 169-174 'I am ambassador Altair from Bastok... Come meet me at the embassy'",
            grant: K,
            take: K,
        },
        Step {
            mission: "3-3",
            title: "Jeuno",
            trigger: Trigger::Talk(&[talk(BASTOK_EMBASSY, 38)]),
            params: NONE,
            outcome: Outcome::Always,
            journal: "Return to the Bastokan Embassy in Ru'Lude Gardens.",
            log: "Mission complete: Jeuno. You are now Bastok rank 4, attaché of the Embassy to Jeuno.",
            reminders: &[talk(GOGGEHN, 139)],
            evidence: "243/38 (Door:Bastokan Emb., Altair) msgs 10034-10049 'I hereby assign you... to the post of attaché of the Embassy to Jeuno'",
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
/// 'In total, there are fourrr gatehouses in Windurst'): Windurst Waters'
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
        evidence: "241/121 msgs 7641-7667 (gatehouses, 'Receive a mission?', Miiri-Wohri: 'The Orastery... magic experiment at the Horutoto Ruins'); 0x1001 = 31 on 'Decline.' (also 238/118, 239/96, 240/83)",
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
        evidence: "240/90 msgs 3361-3370 'head out to the eastern magic tower of the Horutoto Ruins'; 3367 'the magic towers in East Sarutabaruta'",
        grant: K,
        take: K,
    },
    Step {
        mission: "1-1",
        title: "The Horutoto Ruins Experiment",
        trigger: Trigger::Arrive(116),
        params: NONE,
        outcome: Outcome::Always,
        journal: "Head for the eastern magic tower of the Horutoto Ruins in East Sarutabaruta.",
        log: "At the magic tower the minister hands you a dead Mana Orb.",
        reminders: &[talk(HAKKURU_RINKURU, 93)],
        evidence: "stand-in: carried out on arriving in East Sarutabaruta (116), where 240/90 msg 3367 places the towers; the Inner Horutoto Ruins (zone 192) are in the world, but the saved experiment capability (`windurst_experiment`) binds this arrival; 240/94 msg 3375 'that's the no-go Mana Orb'",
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
        evidence: "240/94 msgs 3374-3377 'He told us to take the hunk-of-junk off of you. Thanks for your humdrum help today'",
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
        evidence: "241/132 msgs 7682-7687 'The Manustery... Cardian workshop'; 0x1001 = 31 on 'Decline.' (also 238/130, 239/106, 240/104)",
        grant: K,
        take: K,
    },
    Step {
        mission: "1-2",
        title: "The Heart of the Matter",
        trigger: Trigger::Talk(&[talk(APURURU, 137)]),
        params: NONE,
        outcome: Outcome::Always,
        journal: "Ask the staff at the Manustery's Cardian workshop in Windurst Woods.",
        log: "Obtained key item: Dark Mana Orbs.",
        reminders: &GATE_1_2_REMIND,
        evidence: "241/137 msgs 7696-7709 'take these six dark Mana Orbs... the southeastern magic tower of the Horutoto Ruins in East Sarutabaruta'",
        grant: &[KeyItem::DarkManaOrbs],
        take: K,
    },
    Step {
        mission: "1-2",
        title: "The Heart of the Matter",
        trigger: Trigger::Arrive(116),
        params: NONE,
        outcome: Outcome::Always,
        journal: "Energize the Mana Orbs at the southeastern magic tower in East Sarutabaruta.",
        log: "The Mana Orbs glow with magical energy.",
        reminders: &[
            talk(APURURU, 138),
            talk(RAKOH_BUUMA, 136),
            talk(MOKYOKYO, 131),
            talk(ZOKIMA_ROKIMA, 107),
            talk(JANSHURA_RASHURA, 105),
        ],
        evidence: "stand-in: carried out on arriving in East Sarutabaruta (116), where 241/137 msg 7706 places the tower; the Outer Horutoto Ruins (zone 194) are in the world, but the saved orb capability (`windurst_charge`) binds this arrival",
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
        evidence: "241/145 msgs 7725-7736 'you have re-energized all of our Mana Orbs'",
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
        evidence: "241/149 msgs 7743-7750 'pay tribute to the Yagudo with food offerings... the Rhinostery's biological laboratory'; sets 0x1001 = 2 (also 238/135, 239/111, 240/109)",
        grant: K,
        take: K,
    },
    Step {
        mission: "1-3",
        title: "The Price of Peace",
        trigger: Trigger::Talk(&[talk(LEEPE_HOPPE, 140)]),
        params: NONE,
        outcome: Outcome::Always,
        journal: "Pick up the food offerings at the Rhinostery's laboratory in Windurst Waters.",
        log: "Obtained key item: Food Offerings (two bags).",
        reminders: &[
            talk(OHBIRU_DOHBIRU, 143),
            GATE_1_3_REMIND[0],
            GATE_1_3_REMIND[1],
            GATE_1_3_REMIND[2],
            GATE_1_3_REMIND[3],
        ],
        evidence: "238/140 msgs 7564-7569 'Today's offering for the altars of Giddeus... two bags... A Yagudo by each altar stands'; 238/143 (Ohbiru-Dohbiru points to him)",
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
        evidence: "145/45 msg 7332 'We are taking smoothskin's food offering'",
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
        evidence: "145/49 msg 7339 'You be coming long way to deliver this'",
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
        evidence: "241/154 msgs 7760-7763 'So you completed the mission...? Then I shall be recommending you for promotion to rank two' (also 238/148, 239/116, 240/114)",
        grant: K,
        take: K,
    },
];

/// One of the School of Magic's skills-test defeats (2-2), numbered.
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
            evidence: "238/181 msg 7698 'Carry this charmed doll to Tahrongi Canyon... My magic mannequin will memorize how many monsters you maim there'; engine-authored count: five defeats (any hostile of Tahrongi Canyon, 117)",
            grant: K,
            take: K,
        }),*]
    };
}
const TESTING_DEFEATS: [Step; 5] = testing_defeats!("0" "1", "1" "2", "2" "3", "3" "4", "4" "5");
/// The magic doll's count Moreno-Toeno reads out (parameter 3, msg 7734).
pub const TESTING_COUNT: i32 = 5;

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
            evidence: "241/159 msgs 7770-7774 'the Optistery's Library of Magic... urgently asking for any able adventurer'; 0x1001 = 3, 31 on 'Decline.' (also 238/155, 239/121, 240/119)",
            grant: K,
            take: K,
        },
        Step {
            mission: "2-1",
            title: "Lost for Words",
            trigger: Trigger::Talk(&[talk(TOSUKA_PORIKA, 160)]),
            params: NONE,
            outcome: Outcome::Always,
            journal: "Go to the Optistery's Library of Magic in Windurst Waters.",
            log: "Tosuka-Porika asks you to find out whether the Cat Burglar holds a restricted book.",
            reminders: &GATE_2_1_REMIND,
            evidence: "238/160 msgs 7622-7640 'one very important book disappeared... fallen into the dirty paws of that outrageous Mithran Cat Burglar who inhabits Windurst Woods'",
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
            evidence: "241/165 msgs 7786-7793 'a restricted book... the Maze of Shakhrami... you should be able to find [key item]. I want you to brrring me one'; 0x1001 = 1 on 'Listen.', 2 on 'Refuse.'",
            grant: K,
            take: K,
        },
        Step {
            mission: "2-1",
            title: "Lost for Words",
            trigger: Trigger::Arrive(198),
            params: NONE,
            outcome: Outcome::Always,
            journal: "Search the rocks of the Maze of Shakhrami in Tahrongi Canyon for lapis coral.",
            log: "Obtained key item: Lapis Coral.",
            reminders: &[talk(NANAA_MIHGO, 166)],
            evidence: "241/165 msg 7792 (the Maze of Shakhrami, zone 198, 'up in the Tahrongi Canyon'; engine-authored: arriving there finds the coral)",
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
            evidence: "241/169 msgs 7801-7802 'So, you came thrrrough with it? Here, I'll give you this key... my hideout, deep in the Horutoto Ruins'",
            grant: &[KeyItem::HideoutKey],
            take: &[KeyItem::LapisCoral],
        },
        Step {
            mission: "2-1",
            title: "Lost for Words",
            trigger: Trigger::Arrive(192),
            params: NONE,
            outcome: Outcome::Always,
            journal: "Go to the Cat Burglar's hideout deep in the Horutoto Ruins.",
            log: "At the hideout you see the restricted book: the Book of the Gods has gone blank.",
            reminders: &[talk(NANAA_MIHGO, 170)],
            evidence: "241/169 msg 7802 'my hideout, deep in the Horutoto Ruins' (engine-authored: arriving in the Inner Horutoto Ruins, zone 192); 238/168 msg 7657 'The Book of the Gods...!?'",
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
            evidence: "238/168 msgs 7655-7662 'Did that so-called Mithran \"Cat Burglar\" really have her paws on one of our restricted books?... forget this ever happened!'",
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
            evidence: "238/176 msgs 7675-7680 'An interesting mission has just come in from the Aurastery's School of Magic'; 0x1001 = 4, 31 on 'Decline.' (also 241/472, 239/126, 240/132)",
            grant: K,
            take: K,
        },
        Step {
            mission: "2-2",
            title: "A Testing Time",
            trigger: Trigger::Talk(&[talk(MORENO_TOENO, 181)]),
            params: NONE,
            outcome: Outcome::Equals(2),
            journal: "See Moreno-Toeno at the School of Magic in Windurst Waters.",
            log: "Obtained key item: Magic Doll.",
            reminders: &GATE_2_2_REMIND,
            evidence: "238/181 msgs 7690-7703 'a skills test... Carry this charmed doll to Tahrongi Canyon'; 0x1001 = 2 on 'Roger, Roger!', 1 on 'Naysay, nay!'",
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
            evidence: "238/200 msgs 7728, 7734-7736 'Current calculations conclude you conquered [parameter 3] creatures... a passing grade of precisely 85 points'",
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
            evidence: "241/176 msgs 7812-7813 'a rrrequest for help in a large-scale mission from Heavens Tower... The secretary of Heavens Tower will explain'; sets 0x1001 = 5 (also 238/211, 239/131, 240/137)",
            grant: K,
            take: K,
        },
        Step {
            mission: "2-3",
            title: "The Three Kingdoms",
            trigger: Trigger::Talk(&[talk(KUPIPI_EVENTS, 95), talk(KUPIPI, 95)]),
            params: NONE,
            outcome: Outcome::Always,
            journal: "Hear your orders from Kupipi in Heavens Tower.",
            log: "Obtained key item: Letter of Introduction.",
            reminders: &GATE_2_3_REMIND,
            evidence: "242/95 (Kupipi, Semih Lafihna) msgs 97-130 'travel to the consulates in these two countries and gather any information you can'; msg 112 'give him [key item]'",
            grant: &[KeyItem::LetterOfIntroduction],
            take: K,
        },
        Step {
            mission: "2-3",
            title: "The Three Kingdoms",
            trigger: Trigger::Talk(&[talk(KASARORO, 546)]),
            params: NONE,
            outcome: Outcome::Always,
            journal: "Present the letter at the Consulate of Windurst in Northern San d'Oria (Consul Kasaroro).",
            log: "Kasaroro sends you to Monarlais Halver for official orders.",
            reminders: &[talk(KUPIPI_EVENTS, 97), talk(KUPIPI, 97)],
            evidence: "231/546 msgs 11424-11432 'I am Consul Kasaroro... talk to Monarlais Halver in Chateau d'Oraguille. He'll give you official orders'",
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
            log: "Halver orders you to defeat the camp head of the Ghelsba highland encampment.",
            reminders: &[talk(KASARORO, 548)],
            evidence: "233/502 msgs 7049-7058 'An adventurer from Windurst... defeat the camp head, a \"Warchief Vatgit\"'",
            grant: K,
            take: K,
        },
        Step {
            mission: "2-3",
            title: "The Three Kingdoms",
            trigger: Trigger::Defeat {
                zone: 141,
                name: "Orcish",
            },
            params: NONE,
            outcome: Outcome::Always,
            journal: "Defeat the Orc camp head at the highland encampment beyond Ghelsba Outpost.",
            log: "The highland encampment's Orcs fall back.",
            reminders: &[talk(KASARORO, 549)],
            evidence: "stand-in as for Bastok's 2-3: Warchief Vatgit is not in this world; the engine's Orcish Grunt (lv 16) of Fort Ghelsba (141) stands for him",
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
            log: "San d'Oria will certify you; now get recognition from Bastok.",
            reminders: &[],
            evidence: "231/550 msgs 11434-11439 'you went to fight-wight the great Warchief Vatgit!... Now all you have to do is get recognition from Bastok'",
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
            evidence: "237/256 (Patt-Pott, Topuru-Kuperu, Moyoyo, Mih Ketto) msgs 7691-7718 'the adventurer is to go to the Palborough Mines to investigate... But first... meet with Sir Pius'",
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
            evidence: "237/355 msgs 7732-7738 'Go speak to a Galka named Grohm--he was part of the expedition that tried to reclaim the Palborough Mines'",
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
            log: "Grohm tells you the Quadav of Palborough are acting organized.",
            reminders: &[talk(PIUS, 356)],
            evidence: "237/426 msgs 7739-7766 'You wanted to know about the beastmen... I've heard rumors that those dumb Quadav are acting organized'",
            grant: K,
            take: K,
        },
        Step {
            mission: "2-3",
            title: "The Three Kingdoms",
            trigger: Trigger::Arrive(143),
            params: NONE,
            outcome: Outcome::Always,
            journal: "Investigate the Quadav in the Palborough Mines.",
            log: "In the Palborough Mines you see the Quadav acting organized, and a monster among them.",
            reminders: &[talk(GROHM, 427), talk(PATT_POTT, 258)],
            evidence: "237/256 msg 7713 'the adventurer is to go to the Palborough Mines to investigate' (143, in this world); 237/257 msg 7725 'run into such a monster'; engine-authored: the investigation is met on arrival (no fight is ordered)",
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
            log: "Patt-Pott: you may now make your triumphant return to Windurst.",
            reminders: &[],
            evidence: "237/257 msgs 7722-7731 'Tell him what you've seen!... Since you've visited both San d'Oria and Bastok, you may now make your triumphant return to Windurst'",
            grant: K,
            take: K,
        },
        Step {
            mission: "2-3",
            title: "The Three Kingdoms",
            trigger: Trigger::Talk(&[talk(KUPIPI_EVENTS, 235), talk(KUPIPI, 235)]),
            params: NONE,
            outcome: Outcome::Always,
            journal: "Return to Kupipi in Heavens Tower.",
            log: "Mission complete: The Three Kingdoms. You are now Windurst rank 3.",
            reminders: &[talk(PATT_POTT, 259)],
            evidence: "242/235 msgs 521-524 'Kupipi's so happy to see you back... The ladies from upstairs already told me about your adventures!'",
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
        evidence: "241/181 msgs 7820-7822 'Heavens Tower is hailing you!... the head Sibyl Guard herself, Semih Lafihna, came asking for you'; sets 0x1001 = 10 (also 238/216, 239/136, 240/142)",
        grant: K,
        take: K,
    },
    Step {
        mission: "3-1",
        title: "To Each His Own Right",
        trigger: Trigger::Talk(&[talk(SEMIH_LAFIHNA, 107)]),
        params: NONE,
        outcome: Outcome::Always,
        journal: "Meet Semih Lafihna at the Planetarium of Heavens Tower.",
        log: "Semih Lafihna orders you to follow Ajido-Marujido.",
        reminders: &GATE_3_1_REMIND,
        evidence: "242/107 (Semih Lafihna, Ajido-Marujido) msgs 149-178 'The pages... They're all blank... Follow that Tarutaru and find out what he is up to'",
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
        evidence: "242/114 msg 195 'So, Ajido-Marujido went all the way to Castle Oztroja' (151, in this world); engine-authored: the objective is met on arrival",
        grant: K,
        take: K,
    },
    Step {
        mission: "3-1",
        title: "To Each His Own Right",
        trigger: Trigger::Talk(&[talk(SEMIH_LAFIHNA, 114)]),
        params: NONE,
        outcome: Outcome::Always,
        journal: "Report to Semih Lafihna in Heavens Tower.",
        log: "Mission complete: To Each His Own Right.",
        reminders: &[],
        evidence: "242/114 msgs 191-199 'Tell me what you have learrrned... And had an audience with their king!?... I commend you on your fine work'",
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
        evidence: "241/186 msgs 7831-7833 'This mission has been issued by the head lady-in-waiting of Heavens Tower, Zubaba'; sets 0x1001 = 11 (also 238/221, 239/141, 240/153)",
        grant: K,
        take: K,
    },
    Step {
        mission: "3-2",
        title: "Written in the Stars",
        trigger: Trigger::Talk(&[talk(ZUBABA, 121)]),
        params: NONE,
        outcome: Outcome::Always,
        journal: "See Zubaba, the head lady-in-waiting, in Heavens Tower.",
        log: "Obtained key item: Zubaba's Charm.",
        reminders: &GATE_3_2_REMIND,
        evidence: "242/121 msgs 213-239 'something malevolent is stirring in the central tower of the Horutoto Ruins... This is a charm that will allow you to enter that room'",
        grant: &[KeyItem::ZubabasCharm],
        take: K,
    },
    Step {
        mission: "3-2",
        title: "Written in the Stars",
        trigger: Trigger::Arrive(192),
        params: NONE,
        outcome: Outcome::Always,
        journal: "Enter the sealed room of the Horutoto Ruins' central tower with the charm.",
        log: "The talisman in the central tower is intact.",
        reminders: &[],
        evidence: "the Horutoto Ruins' central tower (Inner Horutoto Ruins, zone 192; engine-authored: arriving there); 242/135 msg 270 'So the talisman was intact'",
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
        evidence: "242/135 msgs 267-274 'You're late!... So the talisman was intact. Then the sign must have been...'",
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
        evidence: "241/192 msgs 7844-7845 'a formal writ of summons from Heavens Tower... make yourself present at the Planetarium'; sets 0x1001 = 12 (also 238/227, 239/145, 240/158)",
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
        log: "The Star Sibyl appoints you envoy to the Grand Duchy of Jeuno.",
        reminders: &GATE_3_3_REMIND,
        evidence: "242/153 (Semih Lafihna, Star Sibyl) msgs 322-346 'I, the Star Sibyl, hereby appoint you... ambassadorial envoy in the Grand Duchy of Jeuno... Journey to the Embassy of Windurst'",
        grant: K,
        take: K,
    },
    Step {
        mission: "3-3",
        title: "A New Journey",
        trigger: Trigger::Talk(&[talk(WINDURST_EMBASSY, 43)]),
        params: NONE,
        outcome: Outcome::Always,
        journal: "Go to the Windurstian Embassy in Ru'Lude Gardens.",
        log: "The ambassador is away surveying Delkfutt's Tower.",
        reminders: &[],
        evidence: "243/43 (Pakh Jatalfih, Wolfgang, Monberaux) msgs 9982-10023 'the ambassador's out right now... has left for a survey of Delkfutt's Tower'",
        grant: K,
        take: K,
    },
    Step {
        mission: "3-3",
        title: "A New Journey",
        trigger: Trigger::Talk(&[talk(HEIMJI_DOOR, 2)]),
        params: NONE,
        outcome: Outcome::Always,
        journal: "Search Delkfutt's Tower on Qufim Island for the ambassador (its lower floors).",
        log: "You find Ambassador Heimji-Keimji; he will meet you at the embassy.",
        reminders: &[talk(PAKH_JATALFIH, 68)],
        evidence: "184/2 (Cermet Door 0x010b811c) msgs 175-180 'I'm the Windurstian ambassador to Jeuno, Heimji-Keimji... I'll meet you back at the embassy!'",
        grant: K,
        take: K,
    },
    Step {
        mission: "3-3",
        title: "A New Journey",
        trigger: Trigger::Talk(&[talk(WINDURST_EMBASSY, 40)]),
        params: NONE,
        outcome: Outcome::Always,
        journal: "Return to the Windurstian Embassy in Ru'Lude Gardens.",
        log: "Mission complete: A New Journey. You are now Windurst rank 4, attaché of the Embassy to Jeuno.",
        reminders: &[talk(PAKH_JATALFIH, 141)],
        evidence: "243/40 (Door:Windurstian Emb., Heimji-Keimji) msgs 10035-10050 'I hereby assign you... to the post of attaché of the Embassy to Jeuno'",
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
/// return ("carry this back") and after-return events.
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
/// msg 6504) shows option 13 as "??-."; the mission is offered at the
/// embassy, and Windurst's menu (241/114 msg 7632) names option 13
/// "Magicite.".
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
        "243/129 (Door:Bastokan Emb.; Altair, Goggehn) msgs 10061-10089 'the Court of Jeuno... want someone for a special mission... Proceed to the archduke's palace? [Right away.]... Here's [item]'; 0x1001 = 1 on 'Right away.', 2 on 'Let me think about it.' (event_run picks=0/1); 243/0 msg 10058 (Goggehn: 'Get to the briefing, pronto!')",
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
        "243/128 (Door:Audience Chamber; Kam'lanaut, Eald'narche) msgs 10098-10115 'beastmen in Davoi, Beadeaux, and Castle Oztroja... seize that magicite... This secret dispatch... deliver it to [Aldo]'; 243/132 msg 10092",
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
        "245/152 (player block; Door:Aldo's Room, Aldo, Verena, Fickblix) msgs 7143-7169 'you've got a secret message from the archduke?... Magicite is found deep inside Castle Oztroja, Davoi, and Beadeaux... You'll need this to get inside Beadeaux' (msg 7146); 243/135 msgs 10118-10119",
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
        "You find the magicite of Qulun Dome (1 of 3).",
        &[talk(ALDO, 161)],
        "148/0 (player block; Lion, Shadow of Darkness, Magicite, Raogrimm, Cornelia, Ulrich) msgs 7216-7250 (the Raogrimm flashback, then 'So, that's what magicite looks like... The Shadow Lord!?'); 245/161 msgs 7170-7171",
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
        "You find the magicite of the Monastic Cavern (2 of 3).",
        &[talk(ALDO, 161)],
        "150/1 (Magicite, Lion, Shadow of Darkness) msgs 7268-7277 'So that's what magicite looks like... The beastmen are trying to resurrect the Shadow Lord' (150/0 is the same scene with San d'Oria's Francmage flashback)",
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
        "You find the magicite of the Altar Room (3 of 3).",
        &[talk(ALDO, 161)],
        "152/42 (Magicite, Lion, Shadow of Darkness) msgs 7089-7101 'So, that's what magicite looks like... The beastmen are trying to bring the Shadow Lord back' (152/44 is the same scene with Windurst's Star Sibyl flashback)",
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
        "The leaders of the three nations have been attacked; the archduke sends you back to your embassy.",
        &[talk(ALDO, 161)],
        "243/60 (Door:Audience Chamber) msgs 10122-10139 'Magicite!... the talisman that seals Zvahl's inner depths... The leaders of all three nations have been attacked!... return to your embassy'",
        K,
        BELL,
    ),
    st(
        "4-1",
        "Magicite",
        Trigger::Talk(&[talk(BASTOK_JEUNO.staff, BASTOK_JEUNO.back)]),
        NONE,
        Outcome::Always,
        "Return to the Bastokan Embassy.",
        "Goggehn hands you the embassy's dispatch for the administration. Obtained key item: Embassy Dispatch.",
        &[],
        "243/35 (Goggehn) msgs 10156-10158 'Your country needs you!... you'll have to carry this back to the administration. Take the airship!'",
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
        "237/720 (player block; Lucius, Karst, Cid, Naji, Volker, Ayame, Iron Eater, Cornelia) msgs 7802-7856 'You're back from Jeuno... they took the talisman... I am assigning you a mission' (the next rank's offer; 0x1001 is not read); 235/1007 msg 6553 'Ah, you have returned from Jeuno. Go to the President's Office'; 243/55 msg 10159",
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
        "235/1001 (also 234, 236, 237) msg 6504 option 14 'Darkness Rising.'; msgs 6549-6550 'he wants you to go to Fei'Yin. Go speak to Sir Naji at the President's Office'; 0x1001 = 14",
        K,
        K,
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
        "237/721 (player block; Lucius, Karst, Naji, Volker) msgs 7840-7856 'journey to the cursed Northlands, to the ruins of Fei'Yin... ascertain that the seal in Fei'Yin is still intact. If it is not, replace it with the one we will be providing you'",
        NEW_SEAL,
        K,
    ),
    st(
        "5-1",
        "Darkness Rising",
        Trigger::Talk(&[talk(ZEID, 1)]),
        NONE,
        Outcome::Always,
        "Cross Ranguemont Pass and the Beaucedine Glacier to the ruins of Fei'Yin.",
        "At Fei'Yin's entrance you meet a dark knight and Lion.",
        &[],
        "204/1 (EventDirector; Lion, Zeid) msgs 162-177 'Thirty years ago, the three nations... sent an expedition to investigate this cursed land... We await the awakening of the Warriors of the Crystal'",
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
        "206/32001 msg 7579 'the clear time record for \"The Rank 5 Mission\"'; owned formation 4 (formations.txt, Qu'Bia Arena 206, trigger 0x010ce252, boss 0x010ce001), shared with San d'Oria's The Ruins of Fei'Yin",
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
        "The seal of the Northlands is broken. Obtained key item: Burnt Seal.",
        &[],
        "206/32001 (battlefield end; Zeid) msgs 7584-7591 'You fight well... The seal of the Northlands?... It must have already been broken... You say you have brought another seal? You should not have bothered' (default parameters play this scene, event_run); engine-authored: the spent seal is the Burnt Seal (San d'Oria's name)",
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
        "237/722 (player block; Lucius, Karst, Volker, Naji) msgs 7857-7868 'You made it back from Fei'Yin in one piece!... So...the seal in Fei'Yin was also broken... it is Zeid'",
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
        "235/1001 msg 6504 option 15 'Xarcabard, Land of Truths.'; msgs 6551-6552 'You are to infiltrate the Kindred's main stronghold of Zvahl. The president will brief you himself'; 0x1001 = 15",
        K,
        K,
    ),
    st(
        "5-2",
        "Xarcabard, Land of Truths",
        Trigger::Talk(&[talk(PRESIDENTS_OFFICE, 602)]),
        NONE,
        Outcome::Always,
        "Go to the President's Office for President Karst's briefing.",
        "Karst and Volker send you to Castle Zvahl.",
        &BASTOK_BUSY,
        "237/602 (player block; Galina, Karst, Volker, Door:Presidential Suite) msgs 7906-7923 'the secrecy of this mission is paramount... Cross the Beaucedine Glacier to... Xarcabard. There you will find Castle Zvahl'",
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
        "165/6 (Throne Room, Ore Door, Shadow Lord, Zeid) msgs 7591-7612 'Yes, it is the tomb of the Shadow Lord!... Come, it is the hour of reckoning!'",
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
        "165/32000 msg 7583 'Which battlefield will you enter? [None. | The Shadow Lord Battle. | ...]'; owned formation 5 (formations.txt, Throne Room 165, trigger 0x010a50d9, two forms 0x010a5001/0x010a5002), shared with San d'Oria's The Shadow Lord",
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
        "165/7 (Shadow Lord, Zeid, Raogrimm, Cornelia) msgs 7613-7640 'No...it is not over yet!... Raogrimm, stop!... I am...Rao...Raogrimm!?'",
        K,
        K,
    ),
    st(
        "5-2",
        "Xarcabard, Land of Truths",
        Trigger::Talk(&[talk(PRESIDENTS_OFFICE, 603)]),
        NONE,
        Outcome::Always,
        "Report to the President's Office in the Metalworks.",
        "Mission complete: Xarcabard, Land of Truths. You are now Bastok rank 6.",
        &BASTOK_BUSY,
        "237/603 (Door:President's Office; Karst, Volker, Cid) msgs 7924-7946 'You stopped them from bringing back the Shadow Lord!?... Good work. I am raising your rank'",
        K,
        K,
    ),
];

const GATE_4_BUSY: [Talk; 4] = gates(197, 232, 150, 163);
const GATE_5_1: [Talk; 4] = gates(205, 236, 153, 168);
const GATE_5_1_REMIND: [Talk; 4] = gates(206, 237, 154, 169);
const GATE_5_2: [Talk; 4] = gates(210, 241, 157, 173);
const GATE_5_2_REMIND: [Talk; 4] = gates(211, 242, 158, 174);

/// Gate N3: Windurst rank 4 (Magicite, 4-1; menu option 13 'Magicite.').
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
        "243/131 (Door:Windurstian Emb.; Heimji-Keimji, Pakh Jatalfih) msgs 10062-10090 'We received a request from the Archduke of Jeuno... Proceed to the archduke's palace? [Right away.]... Here is your [item]'; 0x1001 = 1 on 'Right away.' (event_run); 241/114 msg 7632 option 13 'Magicite.'; 243/50 msg 10059",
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
        "You find the magicite of the Altar Room (1 of 3).",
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
        "You find the magicite of the Monastic Cavern (2 of 3).",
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
        "You find the magicite of Qulun Dome (3 of 3).",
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
        "The leaders of the three nations have been attacked; the archduke sends you back to your embassy.",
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
        "Return to the Windurstian Embassy.",
        "Pakh Jatalfih hands you the embassy's dispatch for Windurst. Obtained key item: Embassy Dispatch.",
        &[],
        "243/37 (Pakh Jatalfih) msgs 10161-10163 'Our beloved Windurst is in grave danger!... I want you to take this back to the motherland. Take the airship'",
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
        "242/166 (Door:Vestal Chamber; Semih Lafihna, Star Sibyl, Rukususu) msgs 389-414 'I have awaited your return. While you were stationed in Jeuno, a great tragedy befell us... the talisman stolen... I wish for you to travel to the Fei'Yin ruins' (the next rank's offer; 0x1001 is not read); 241/197 msg 7855 'The issuance of missions has been halted'; 243/57 msg 10164",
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
        "241/205 msgs 7867-7869 'An emergency mission addressed to you has been issued once again from Heavens Tower... The ancient rrruins of Fei'Yin'; 241/114 msg 7632 option 14 'The Final Seal.' (also 238/236, 239/153, 240/168)",
        K,
        K,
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
        "242/191 (Door:Vestal Chamber; Star Sibyl) msgs 420-425 'You are truly ready to take on this dangerous mission to the cursed Northlands?... use this new seal in place of the old'",
        NEW_SEAL,
        K,
    ),
    st(
        "5-1",
        "The Final Seal",
        Trigger::Talk(&[talk(ZEID, 1)]),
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
        "206/32001 msg 7579 'The Rank 5 Mission'; owned formation 4 (as Bastok 5-1)",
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
        "The seal of the Northlands is broken. Obtained key item: Burnt Seal.",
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
        "242/192 (Door:Vestal Chamber; Semih Lafihna, Star Sibyl) msgs 426-433 'What did you find in Fei'Yin? Was the seal... So the seal is no more... You will be summoned when your next mission has been decided'",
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
        "241/210 msgs 7878-7879 'the conference of ministers has ended... You had better rrrush on over to Heavens Tower again'; 241/114 msg 7632 option 15 'The Shadow Awaits.' (also 238/241, 239/157, 240/173)",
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
        "242/214 (Door:Vestal Chamber; Star Sibyl, Semih Lafihna) msgs 474-480 'Windurst will not take any military action... I would like you to travel to Castle Zvahl and prevent the resurrection of the Shadow Lord'",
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
        "165/32000 msg 7583 'The Shadow Lord Battle'; owned formation 5 (as Bastok 5-2)",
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
        "242/216 (Door:Vestal Chamber; Star Sibyl) msgs 483-485 'I am pleased to witness your safe return... For now, your duty is done'",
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
pub const DRAKE_FANG: Npc = npc(172, 0x058, "Drake Fang");
/// Norg (252): Gilgamesh.
pub const GILGAMESH: Npc = npc(252, 0x003, "Gilgamesh");
/// Port Bastok (236): Hilda of the Steaming Sheep.
pub const HILDA: Npc = npc(236, 0x040, "Hilda");
/// Full Moon Fountain (170): Ajido-Marujido (the speaker of the area's
/// DIRECTOR event 50).
pub const AJIDO_FOUNTAIN: Npc = npc(170, 0x09c, "Ajido-Marujido");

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
        "235/1001 (also 234, 236, 237) msg 6504 option 16 'Return of the Talekeeper.'; msgs 8144-8146 'People are saying that a new Talekeeper has appeared... Go to Ore Street and talk to Medicine Eagle'; 0x1001 = 16",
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
        "234/180 (player block; Medicine Eagle, Deidogg, Echo Hawk, Gerbaum, Detzo) msgs 11474-11498 'So you're the adventurer the guards sent... He is our new Talekeeper!... I set out on my journey of rebirth to the far western edge of the Altepa Desert... talk to Drake Fang in the Zeruhn Mines'",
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
        "172/200 (player block; Drake Fang, Iron Eater) msgs 7356-7367 'journey to the Altepa Desert and see if the so-called Talekeeper's story is true. He is saying that he found [item] near the Revelation Rock... take it to Tall Mountain'; 234/181 msg 11498 (Medicine Eagle: 'talk to Drake Fang')",
        K,
        K,
    ),
    st(
        "6-1",
        "Return of the Talekeeper",
        Trigger::Arrive(125),
        NONE,
        Outcome::Always,
        "Search the far west of the Altepa Desert for the Revelation Rock.",
        "Near the Revelation Rock you find a real moonpebble. Obtained key item: Altepa Moonpebble.",
        &[talk(DRAKE_FANG, 201)],
        "172/200 msgs 7362-7363 'journey to the Altepa Desert... near the Revelation Rock'; 234/180 msg 11482 'the far western edge of the Altepa Desert'; Western Altepa's '???' 0x0107d243 has no client event (engine-authored: arriving in Western Altepa 125 finds it); 172/201 msg 7367",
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
        "234/182 (player block; Gumbah, Tall Mountain, Iron Eater, Gabbot, Povall) msgs 11499-11540 'You were told by Sir Iron Eater to bring this back from the Altepa Desert?... The moonpebble is a thing of Altepan legend... This adventurer has succeeded in bringing back a real [item]... Just a hoax'",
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
        "235/1001 msg 6504 option 17 'The Pirates' Cove.'; msgs 8147-8149 'I assume an adventurer of your caliber has heard of Norg... we want you to travel there as an emissary. Report to Sir Naji in the President's Office'; 0x1001 = 17",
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
        "237/761 (player block; Naji, Ayame) msgs 8618-8636 'I've heard that you're traveling to Norg this time... Your mission to Norg is that of a trade emissary... Travel to Norg and meet with their leader, Gilgamesh'",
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
        "Gilgamesh wants the prize of a beast of the molten lava falls.",
        &[],
        "252/98 (player block; Gilgamesh) msgs 10368-10375 'so you're the landlubbin' adventurer that they sent from Bastok... Travel to one of them molten lava falls in Ifrit's Cauldron. If you throw in [item], a monster will appear. Bring back the [item] that the beast has on it'",
        K,
        K,
    ),
    st(
        "6-2",
        "The Pirates' Cove",
        Trigger::Defeat {
            zone: 205,
            name: "",
        },
        NONE,
        Outcome::Always,
        "Defeat the beast Gilgamesh named and take its prize.",
        "The beast falls; you take its prize for Gilgamesh.",
        &[],
        "252/98 msgs 10373-10374 (the beast of Ifrit's Cauldron, zone 205); engine-authored stand-in: the beast that appears at the lava falls is not placed, so any monster of the cauldron holds the prize",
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
        "Ayame delivers the president's document; your assignment in Norg is complete.",
        &[],
        "252/99 (player block; Gilgamesh, Ayame) msgs 10376-10395 'Me landlubbin' adventurer brought back [item]... I have brought with me a document from the president himself... Your assignment in Norg is complete... report to Naji upon your arrival'",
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
        "237/762 (player block; Naji, Ayame) msgs 8637-8646 'You're finally back from Norg. So, did you see Ayame?... she went to Norg to reconfirm what she already knew'",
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
        "235/1001 msg 6504 option 18 'The Final Image.'; msgs 8150-8151 'Chief Engineer Cid is conducting research on the architecture in Ro'Maeve near the Sanctuary of Zi'Tah... Report to the Chief Engineer in the Metalworks'; 0x1001 = 18",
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
        "237/763 (player block; Cid) msgs 8647-8652 'The Zilart used a material called cermet... Deep within the Sanctuary of Zi'Tah you will find the entrance to Ro'Maeve. I want you to bring me some [item] from there'",
        K,
        K,
    ),
    st(
        "7-1",
        "The Final Image",
        Trigger::Arrive(122),
        NONE,
        Outcome::Always,
        "Go through the Sanctuary of Zi'Tah to Ro'Maeve and gather the cermet.",
        "You gather cermet from the ruins of Ro'Maeve.",
        &[],
        "237/763 msg 8651 (the cermet is a message item; Ro'Maeve 122's owned events order no fight and hold no client event for it); engine-authored: arriving in Ro'Maeve gathers it",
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
        "237/764 (player block; Cid, Raibaht, Cornelia, Gumbah) msgs 8653-8699 'You got your hands on [item]! Now I can continue my cermet research... I want you to search for Werei for me'",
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
        "235/1001 msg 6504 option 19 'On My Way.'; msgs 8152-8153 'We are searching for an adventurer holding vital information dealing with a certain national investigation... Proceed to the President's Office'; 0x1001 = 19",
        K,
        K,
    ),
    st(
        "7-2",
        "On My Way",
        Trigger::Talk(&[talk(PRESIDENTS_OFFICE, 765)]),
        NONE,
        Outcome::Always,
        "Go to the President's Office for President Karst's orders.",
        "Karst and Cornelia send you to Hilda at the Steaming Sheep.",
        &BASTOK_BUSY,
        "237/765 (player block; Franziska, Karst, Cornelia, Door:Cornelia's Room) msgs 8700-8728 'we are investigating the whereabouts of a certain Galka named Werei... An adventurer named Hani... received a letter from him... Speak with Hilda at the Steaming Sheep Restaurant'",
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
        "Hilda says Hani set off for the Palborough Mines.",
        &BASTOK_BUSY,
        "236/255 (player block; Hilda) msgs 8432-8435 'A Mister Hani?... He was talking about a letter he received from some Galka... he was setting off for the Mines the next day'",
        K,
        K,
    ),
    st(
        "7-2",
        "On My Way",
        Trigger::Arrive(143),
        NONE,
        Outcome::Always,
        "Look for Hani in the Palborough Mines.",
        "Hani has been caught by the Quadav; his letter from Werei is yours to deliver. Obtained key item: Letter from Werei.",
        &[talk(HILDA, 255)],
        "236/255 msg 8434 'he was setting off for the Mines'; 237/766 msg 8730 'The Hani in question got himself caught by the Quadav?', msg 8732 'The letter you carry'; the Palborough Mines' owned events hold no Hani event (engine-authored: arriving in the Palborough Mines 143 finds the letter)",
        WEREI_LETTER,
        K,
    ),
    st(
        "7-2",
        "On My Way",
        Trigger::Talk(&[talk(GUMBAH, 177)]),
        NONE,
        Outcome::Always,
        "Deliver Werei's letter to its proper recipient, Gumbah, in the Bastok Mines.",
        "Gumbah reads Werei's letter.",
        &BASTOK_BUSY,
        "234/177 (player block; Gumbah, Werei, Cornelia) msgs 11541-11565 'This...this is a letter from Werei! You say some adventurer had it?... Gumbah. You have always embraced your freedom'; 237/766 msgs 8732-8733 'deliver it to the proper recipient'",
        K,
        WEREI_LETTER,
    ),
    st(
        "7-2",
        "On My Way",
        Trigger::Talk(&[talk(PRESIDENTS_OFFICE, 766)]),
        NONE,
        Outcome::Always,
        "Report to President Karst at the President's Office.",
        "Mission complete: On My Way. You are now Bastok rank 8.",
        &BASTOK_BUSY,
        "237/766 (player block; Karst) msgs 8730-8733 'We can now be certain that Werei set out on his journey of his own free will. Let me reward you for your service and raise your rank... I see that you already delivered the letter to its proper recipient'",
        K,
        K,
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
            "Defeat the Cardian aces guarding Full Moon Fountain.",
            $log,
            &[talk(HAKKURU_RINKURU, 459)],
            "Full Moon Fountain (170) owned entity rows 4-7 (slot 6890): Ace of Cups/Batons/Swords/Coins; 194/71 (the Cardians guard their territory: 'Who goes there!? Seize him!'); engine-authored: the owned battlefield's four aces as area hostiles of the baked Full Moon Fountain, one Defeat step each",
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
            "242/310 msg 8161 'an invitation to participate in the contest held at Balga's Dais in Giddeus. It is a tournament that pits the warriors of Windurst against the champions'; Balga's Dais (146) owned entity rows 7-10 (slot 6866); engine-authored: the four champions as area hostiles of the N5 Balga's Dais, one Defeat step each",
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
        "241/557 msgs 9379-9380 'Ajido-Marujido... Minister of the Orastery... head to the Orastery right away'; 241/114 msg 7632 option 16 'Full Moon Fountain.' (also 238/700, 239/350, 240/451)",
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
        "Ajido-Marujido sends you to the laboratory under the southwestern tower. Obtained key item: Laboratory Key.",
        &GATE_6_1_REMIND,
        "240/456 (Hakkuru-Rinkuru, Kuroido-Moido, Ajido-Marujido and the Orastery mages) msgs 12241-12247 'The minister has been antsy-wantsy waiting for you!... head to the southwestern tower in West Sarutabaruta and entaru the laboratory. This is the key to the laboratory... press the switch'",
        LAB_KEY,
        K,
    ),
    st(
        "6-1",
        "Full Moon Fountain",
        Trigger::Arrive(194),
        NONE,
        Outcome::Always,
        "Enter the laboratory under the southwestern tower of West Sarutabaruta and press the switch.",
        "You press the switch in the laboratory; the magic towers stir.",
        &[talk(HAKKURU_RINKURU, 457)],
        "240/456 msgs 12243-12244 'go under the southwestern tower in West Sarutabaruta and press the switch in the laboratory. That's the lastaru one'; the laboratory is under the tower (Outer Horutoto Ruins, zone 194; engine-authored: arriving there presses the switch)",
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
        "Ajido-Marujido has gone to the central tower; you are to find him.",
        &[talk(HAKKURU_RINKURU, 457)],
        "240/459 (Hakkuru-Rinkuru) msgs 12252-12253 'Minister Ajido-Marujido said he was heading for the central tower of the Horutoto Ruins. Could you go and find him in the underground complex... Tell him the Sibyl Guards really have their hackles up this time'",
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
        "Semih Lafihna arrests Ajido-Marujido at the darkened fountain.",
        &[],
        "170/50 (DIRECTOR; Ajido-Marujido, Semih Lafihna, the Sibyl Guards) msgs 7208-7219 'It can't be...! This is... Ordinarily, Full Moon Fountain is brimming with celestial radiance... Ajido-Marujido, I hereby arrest you for crrrimes committed against Heavens Tower!... Come and behold the truth'",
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
        "Mission complete: Full Moon Fountain. The Orastery's minister has been arrested.",
        &[],
        "240/461 (Hakkuru-Rinkuru) msgs 12256-12257 'Heeber-jeebers! What are we going to do! The minister has been caughtaru red-handed!'",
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
        "241/562 msgs 9390-9391 'You have been summoned to Heavens Tower by order of the Star Sibyl. Could this be rrrelated to the arrest of Minister Ajido-Marujido'; 241/114 msg 7632 option 17 'Saintly Invitation.' (also 238/705, 239/355, 240/463)",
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
        "242/310 (Door:Vestal Chamber; Star Sibyl, Apururu) msgs 8143-8165 'Do you believe that Windurst should join the battle against the beastmen? [Yes. | No.]... your transgression at the behest of the Orastery minister is more serious than you think... accept the invitation that arrived a few days ago from the Yagudo Holy One' (either answer continues; 0x1001 is not read)",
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
        "242/312 (Door:Vestal Chamber; Star Sibyl) msgs 8171-8174 'The Yagudo Holy One appears to be satisfied with the outcome of the contest. I now declare your crimes to be forgiven... do not speak of what you witnessed at the Full Moon Fountain'",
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
            "Defeat the Antica at the statue of the Talekeeper in the Quicksand Caves.",
            $log,
            &BASTOK_BUSY,
            "Quicksand Caves (208) owned entity rows 3-5 (slot 6928): Centurio IV-VII, Triarius IV-XIV, Princeps IV-XLV; 208/11 'Well done, <player>' at the statue; 208/10 msgs 7336-7337 (the Antica); engine-authored: the three as area hostiles of the N5 Quicksand Caves beside the statue, one Defeat step each",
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
        &[],
        "235/1001 msg 6504 option 20 'The Chains That Bind Us.'; msgs 8155-8156 'Bastok is really going to begin an investigation of the Galka homeland of Altepa... traveling to the Quicksand Caves. Get the details of this mission from Iron Eater in the President's Office'; 0x1001 = 20",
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
        "Volker sends you to the statue of the Talekeeper in the Quicksand Caves.",
        &BASTOK_BUSY,
        "237/767 (player block; Alois, Mukunda, Volker, Iron Eater) msgs 8734-8743 'Captain Volker is awaiting your arrival in the Conference Room... travel to the Altepa Desert to investigate the Quicksand Caves... I await the adventurer near the statue of the Talekeeper... Zeid'",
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
        "Examine the statue of the Talekeeper.",
        "Zeid meets you at the statue of the Talekeeper.",
        &[],
        "208/11 (player block; Zeid, '???') msgs 7324-7331 'Well done, <player>. The statue that stands before us is that of a Talekeeper who lived centuries ago... we Galka must search out the truth that the Talekeeper holds within'",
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
        "Zeid reads the history of Altepa from the mural.",
        &[],
        "208/10 (player block; Zeid) msgs 7332-7352 'Ancient letters are carved here... This mural softly whispers the history of Altepa... the only one that can break these chains is the Talekeeper... as I must face my old comrade, Volker'",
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
        "237/768 (player block; Iron Eater) msgs 8744-8749 'What did you find in the Quicksand Caves?... why would Zeid suddenly want to see Volker?... we may require your future services for an investigation of Zepwell Island'",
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
        "235/1001 msg 6504 option 21 'Enter the Talekeeper.'; msgs 8157-8158 'this time you will be traveling to Zepwell Island... the Kuftal Tunnel... Report to Drake Fang in the Zeruhn Mines'; 0x1001 = 21",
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
        "172/202 (player block; Drake Fang, Iron Eater) msgs 7368-7377 'Ah, you are the one we sent to Zepwell Island... we have heard that Werei had set off for the Kuftal Tunnel... find proof that he had been there, and bring it back to Drake Fang'",
        K,
        K,
    ),
    st(
        "8-2",
        "Enter the Talekeeper",
        Trigger::Talk(&[talk(KUFTAL_WOOD, 13)]),
        NONE,
        Outcome::Always,
        "Search the Kuftal Tunnel for proof of Werei's journey.",
        "You find a piece of wood with Werei's writing.",
        &[talk(DRAKE_FANG, 203)],
        "174/13 (player block; '???', Werei) msgs 7335-7343 'You find the piece of wood. There is some writing on it... \"To whoever may find this... Werei\"'; 174/12 msgs 7331-7332 ('There is a piece of wood buried in the sand'); 172/203 msg 7378 (Drake Fang: 'When you find proof of Werei's journey, bring it here')",
        K,
        K,
    ),
    st(
        "8-2",
        "Enter the Talekeeper",
        Trigger::Talk(&[talk(DRAKE_FANG, 204)]),
        NONE,
        Outcome::Always,
        "Bring the piece of wood to Drake Fang in the Zeruhn Mines.",
        "The Galka of the Mines District storm the mine entrance.",
        &[],
        "172/204 (player block; Rasmus, Lasthenes, Makarim, Drake Fang) msgs 7379-7382 'Werei left a message on this piece of wood... The Galka from the Mines District have forced their way up to the entrance of the mine!'",
        K,
        K,
    ),
    st(
        "8-2",
        "Enter the Talekeeper",
        Trigger::Talk(&[talk(GUMBAH, 176)]),
        NONE,
        Outcome::Always,
        "Go to the Galka gathered in the Bastok Mines.",
        "Gumbah, the new Talekeeper, calms the Galka of the Mines District.",
        &[],
        "234/176 (player block; Gumbah, Deidogg, Echo Hawk, Medicine Eagle and the Galka of the Mines) msgs 11566-11604 'Why are only adventurers allowed in the Korroloka Tunnel!?... Oh! It's Gumbah!... we no longer need a Talekeeper to remember our past... Now you can rest in peace...Werei...Raogrimm'",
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
        "237/769 (player block; Iron Eater) msgs 8750-8752 'I never thought that Gumbah... It is time to call forth an end to the era of one Galka holding on to ancient history'",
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
        "241/568 msgs 9400-9403 'your next mission comes from the Optistery. They are rrrequesting assistance with tidying up the book vault... Go to the Optistery and talk to the minister'; 241/114 msg 7632 option 18 'The Sixth Ministry.' (also 238/710, 239/360, 240/468)",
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
        "238/715 (Tosuka-Porika; Star Sibyl, Karaha-Baruha) msgs 9616-9640 'the mission I issued to the gatehouse was justaru a cover-up... Karaha-Baruha carried outaru his research in a laboratory hidden within Toraimarai Canal... The Animastery... You should be able to enter the Animastery using this ring'",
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
        "In the Animastery the Star Sibyl tells you of Karaha-Baruha's research.",
        &[talk(TOSUKA_PORIKA, 716)],
        "169/69 (Tome of Magic; Star Sibyl, Marble Doors) msgs 7451-7467 'You mustn't touch that!... Have you found Karaha-Baruha's ring?... This is the Animastery. It is the hidden sixth ministry'; 238/716 msgs 9641-9642 'Go to Toraimarai Canal and find the Animastery'",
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
        "238/724 (Tosuka-Porika) msgs 9655-9662 'Oh, you finally made it back... The Star Sibyl was there!?... My life is in your hands. Take this and keep it safe'",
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
        "241/573 msgs 9411-9413 'This is a mission issued by the Rrrhinostery... Speak with the rrresearcher Leepe-Hoppe'; 241/114 msg 7632 option 19 'Awakening of the Gods.' (also 238/729, 239/365, 240/473)",
        K,
        K,
    ),
    st(
        "7-2",
        "Awakening of the Gods",
        Trigger::Talk(&[talk(LEEPE_HOPPE, 734)]),
        NONE,
        Outcome::Always,
        "See Leepe-Hoppe on the second floor of the Rhinostery.",
        "Leepe-Hoppe asks you to bring back Minister Rukususu.",
        &GATE_7_2_REMIND,
        "238/734 (Leepe-Hoppe) msgs 9681-9683 'I want you to stop Minister Rukususu! She's run off on the trail of Mr. Iru-Kuiru, All the way to the southern continent... Ask Kerutoto for greater detail'",
        K,
        K,
    ),
    st(
        "7-2",
        "Awakening of the Gods",
        Trigger::Talk(&[talk(KERUTOTO, 736)]),
        NONE,
        Outcome::Always,
        "Ask Kerutoto on the first floor of the Rhinostery.",
        "Kerutoto senses Iru-Kuiru's spirit on the southern continent.",
        &[talk(LEEPE_HOPPE, 735)],
        "238/736 (Kerutoto) msgs 9686-9694 'Minister Rukususu made an importantaru discovery in Fei'Yin... Do you know of Iru-Kuiru?... He seemed to be somewhere on the southern continent'; 238/735 msgs 9684-9685",
        K,
        K,
    ),
    st(
        "7-2",
        "Awakening of the Gods",
        Trigger::Talk(&[talk(VANONO, 264)]),
        NONE,
        Outcome::Always,
        "Travel to Kazham on the southern continent and ask after Rukususu.",
        "Vanono says Rukususu went into the jungle alone.",
        &[talk(KERUTOTO, 737), talk(LEEPE_HOPPE, 739)],
        "250/264 (Vanono) msgs 10456-10458 'I wasn't expecting minister Rukususu to come-ity here and begin her research on Elshimo so soon... All alone in the jungle with those Tonberries'; 238/739 'Go to the southern continent right away'",
        K,
        K,
    ),
    st(
        "7-2",
        "Awakening of the Gods",
        Trigger::Talk(&[talk(RUKUSUSU_TEMPLE, 23)]),
        NONE,
        Outcome::Always,
        "Find Minister Rukususu in the Temple of Uggalepih.",
        "In the Temple of Uggalepih, Rukususu reads Iru-Kuiru's books.",
        &[talk(ROMAA_MIHGO, 267)],
        "159/23 (EVENTER; Rukususu, Grav'iton) msgs 7385-7418 'Zee members of zee Rhinosterie, however, were not happy with his research... Is the \"Diza Star\" given to the first Star Sibyl yet within thy possession?'; 250/267 msg 10464 (Romaa Mihgo: 'If you want to find Rukususu, go to the Temple of Uggalepih'); 159/24 is the following step's nonadvancing reminder",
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
        "238/742 (Leepe-Hoppe, Rukususu) msgs 9703-9712 'You're back! Is the minister safe and sound?... If it's moi you are looking for, I'm right here... Zee matter you heard about at zee Temple of Uggalepih'",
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
        &[],
        "235/1001 (also 234, 236, 237) msg 6504 option 22 'The Salt of the Earth.'; msgs 8159-8161 'Senator Alois has asked for your assistance. It is something about an expedition to Vollbow...'; 0x1001 = 22",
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
        "237/773 (player block; Alois, Mukunda, Iron Eater, Gumbah) msgs 8801-8828 'There is a rare type of salt that can only be found in the Vollbow Region... you are to travel to Rabao and obtain further details on your task from Dancing Wolf'",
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
        "Dancing Wolf says the salt appears only in the Gustav Tunnel.",
        &[talk(ALOIS, 774)],
        "247/102 (player block; Dancing Wolf, Iron Eater, Gumbah) msgs 10323-10343 'the [salt] that the senator requires is only found in one place. And that would be the Gustav Tunnel... where freshwater and saltwater mix... bring it to me before you return to Bastok'; 237/774 msg 8824 (Alois: 'travel to Rabao')",
        K,
        K,
    ),
    st(
        "9-1",
        "The Salt of the Earth",
        Trigger::Arrive(212),
        NONE,
        Outcome::Always,
        "Find the salt in the Gustav Tunnel, where freshwater and saltwater mix.",
        "Deep in the Gustav Tunnel you find the salt the senator wants.",
        &[talk(DANCING_WOLF, 103)],
        "247/102 msgs 10340-10341 'only appears in the Gustav Tunnel where freshwater and saltwater mix. However, that cave is filled with hideous beasts'; the salt is a message item (237/773 msg 8814 names it through a parameter) and the Gustav Tunnel's owned events (212) hold no client event for it (its '???' 0x010d414c has none); engine-authored: arriving in the Gustav Tunnel (baked from the owned landscape, N6 overlay) finds it; 247/103 msg 10343 reminder",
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
        "Gumbah meets a Galkan child who answers to the name Werei.",
        &[talk(ALOIS, 775)],
        "247/104 (player block; Dancing Wolf, Iron Eater, Gumbah, '???') msgs 10344-10384 'So this is the [salt]?... Werei!... Werei? Did you just call me Werei?... Take the [salt] back to the senator'; 237/775 msg 8829 (Alois: 'Did you have this salt inspected by Dancing Wolf...? Back to Rabao with you!')",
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
        "237/776 (player block; Lucius, Alois, Mukunda, Iron Eater) msgs 8830-8847 'I've already read the report from the guard in Rabao... I commend you on the completion of this mission... one of our adventurers was attacked while on an investigation in the Northlands'; 247/105 msg 10385 (Dancing Wolf: 'Hurry the [salt] back to the senator')",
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
            "165/32000 msg 7583 option 2 'Where Two Paths Converge.' (the Throne Room battlefield); Throne Room (165) owned entity rows 7-10 (slot 6885): Zeid, Zeid, Shadow of Rage, Shadow of Rage; 165/11 msg 7646 'Take up your weapon'; engine-authored: the four as area hostiles of the N6 Throne Room, one Defeat step each",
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
        "235/1001 msg 6504 option 23 'Where Two Paths Converge.'; msgs 8162-8165 'an adventurer who was sent to investigate the Northlands has been attacked... the attacker resembled the dark knight Zeid... report directly to President Karst'; 0x1001 = 23",
        K,
        K,
    ),
    st(
        "9-2",
        "Where Two Paths Converge",
        Trigger::Talk(&[talk(PRESIDENTS_OFFICE, 780)]),
        NONE,
        Outcome::Always,
        "Report to President Karst at the President's Office.",
        "Karst dismisses Volker and sends you to Castle Zvahl after Zeid.",
        &BASTOK_BUSY,
        "237/780 (player block; Karst, Cid, Volker, Iron Eater, Door:President's Office, Raogrimm, Cornelia, Ulrich) msgs 8868-8911 'the dark knight Zeid attacked one of our adventurers in the Northlands, and forced her to deliver a letter addressed to Captain Volker... I'm asking you to go capture the dark knight and bring him here... Your destination is Castle Zvahl!'",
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
        "Zeid waits in the Throne Room and draws his blade.",
        &BASTOK_BUSY,
        "165/11 (player block; Zeid) msgs 7643-7648 'So, Volker is not with you... Take up your weapon... Let the sound of our blades ring forth to Gustaberg...and to Volker's ears'",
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
        "165/12 (player block; Ore Door, Zeid, Volker) msgs 7650-7666 'Is this the extent of your power? Why do you hesitate?... Volker... I apologize for making you wait... From this point, twenty years ago, our lives took different paths... And this is where those paths are to end!' (also the battlefield's 165/32004)",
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
        "Zeid returns to the shadows; Volker heads back to the President's Office.",
        &BASTOK_BUSY,
        "165/13 (player block; Zeid, Volker, Ayame, Naji, Iron Eater) msgs 7667-7696 'Ugh... You have become quite...a warrior, Volker... I will now return to the shadows... We will be waiting for you as well, <player>' (also the battlefield's end 165/32001)",
        K,
        K,
    ),
    st(
        "9-2",
        "Where Two Paths Converge",
        Trigger::Talk(&[talk(PRESIDENTS_OFFICE, 782)]),
        NONE,
        Outcome::Always,
        "Report to President Karst at the President's Office.",
        "Mission complete: Where Two Paths Converge. You are now Bastok rank 10.",
        &BASTOK_BUSY,
        "237/782 (player block; Lucius, Karst, Cid, Naji, Volker, Ayame, Iron Eater, Cornelia, Door:President's Office...) msgs 8912-8983 'Welcome back from Castle Zvahl... This is your reward, <player>. And with it I present to you our nation's highest honor: rank 10... Until we meet again, <player>... Cornelia'",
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
/// Outer Horutoto Ruins (194): the Cracked Wall of the northwest tower;
/// Inner Horutoto Ruins (192): the Dark Dungeon's Gate of Darkness; the
/// Boyahda Tree (153): the Mandragora Warden that holds Zonpa-Zippa. Each
/// placed 1.5-3 units ahead of its event's player pose (194/71 (-422.8, 0,
/// 620), 192/75 (-228, 0, 98), 153/13 (86.7, -8.5, 139.8)).
pub const CRACKED_WALL: Npc = npc(194, 0x1a4, "Cracked Wall").at([-422.8, 0.0, 617.0]);
pub const GATE_OF_DARKNESS: Npc = npc(192, 0x0f8, "Gate of Darkness").at([-231.0, 0.0, 98.0]);
pub const MANDRAGORA_WARDEN: Npc = npc(153, 0x1dc, "Mandragora Warden").at([89.7, -8.6, 139.8]);
/// The three verses of 9-2: Ro'Maeve's Qu'Hau Spring (event 4's player pose
/// (0.3, 29.3, 64.4)), the Chamber of Oracles' event entity (its DIRECTOR
/// row; the staged chamber is not at the event's pose, so it stands on the
/// spawn ring) and the Temple of Uggalepih's '???' under the rubble (event 68).
pub const QUHAU_SPRING: Npc = npc(122, 0x113, "Qu'Hau Spring").at([1.8, 29.3, 64.1]);
pub const ORACLES_DIRECTOR: Npc = npc(168, 0x0f6, "DIRECTOR");
pub const UGGALEPIH_RUBBLE: Npc = npc(159, 0x1b8, "???").at([-220.1, 0.0, -20.0]);

/// Gate N6: Windurst 8-1's opponent (an engine-authored choice: the owned
/// text names only "an Orc carrying [item]"; Davoi's unique Orc rows) and
/// 9-2's Moon Reading opponents (Full Moon Fountain rows 1 and 4-7, the
/// battlefield's first instance).
pub const DAVOI_ORC: &str = "Purpleflash Brukdok";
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
        "241/578 msgs 9422-9424 'Well done on rrreaching rrrank eight... Your next mission is from the Aurastery. You can get the details from the teachers at the School of Magic'; 241/114 msg 7632 option 20 'Vain.' (also 238/747, 239/370, 240/478)",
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
        "238/752 (Moreno-Toeno, Talking Doll) msgs 9731-9745 'search the span of Vana'diel, and bring back Sedal-Godjal... This \"Star Seeker\" should come in handy... Start heading north!' (either answer of msg 9733 continues; 0x1001 is not read)",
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
        "Sedal-Godjal is being enspelled from afar by an Orc.",
        &[talk(MORENO_TOENO, 753)],
        "149/118 (Sedal-Godjal, Talking Doll) msgs 7501-7508 'There it is! It's on that Tarutaru!... I'm waiting for reinforcements from San d'Oria... An Orc carrying [item] has been enspelling me from afar'; 238/753 'Use the magic doll... track down our wayward Mr. Sedal-Godjal'",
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
        "Defeat the Orc that is enspelling Sedal-Godjal.",
        "The curse-flinging Orc is defeated.",
        &[talk(SEDAL_GODJAL, 119)],
        "149/118 msg 7506 'An Orc carrying [item] has been enspelling me from afar', 149/119 msg 7512, 149/120 msg 7513 'You trouncy-wounced that nasty, curse-flinging Orc'; the owned text does not name the Orc: engine-authored choice of Davoi's unique Orc row Purpleflash Brukdok (0x010951c1, slot 6869) as an area hostile of the N6 Davoi beside Sedal-Godjal",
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
        "Sedal-Godjal confesses he wrote the letters and sends you back to the Aurastery.",
        &[],
        "149/120 (Sedal-Godjal) msgs 7513-7525 'You trouncy-wounced that nasty, curse-flinging Orc... the person writing those letters was me... You can go back to the Aurastery and report that to Moreno-Toeno'",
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
        "238/758 (Moreno-Toeno) msgs 9756-9759 'Have you sniffed out the slippery Sedal-Godjal?... Now, please return the magic doll'; 149/121 (Sedal-Godjal's after-line)",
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
        "241/583 msgs 9435-9437 'This mission has not been officially approved... Go to the Manustery and assist Minister Apururu'; 241/114 msg 7632 option 21 'The Jester Who'd Be King.' (also 238/763, 239/375, 240/483)",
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
        "241/588 (Apururu, Kororo, Shantotto, the Cardians) msgs 9447-9481 'my brother... spent a considerable amountaru of time in the Dark Dungeon... You must gather the rings of the five ministers... Bring the five rings to my house in Windurst Walls... This is my [ring]'; msg 9450 [Leave it to me! | It's too risky.]: 0x1001 = 1 accepts, 2 refuses (event_run picks)",
        MANUSTERY_RING,
        K,
    ),
    st(
        "8-2",
        "The Jester Who'd Be King",
        Trigger::Talk(&[talk(KUPIPI_EVENTS, 326), talk(KUPIPI, 326)]),
        NONE,
        Outcome::Always,
        "Ask Kupipi in Heavens Tower about the Orastery's confiscated ring.",
        "Kupipi says Semih Lafihna carries the ring to the northwest tower of the Horutoto Ruins.",
        &[talk(APURURU, 589), talk(APURURU, 601)],
        "242/326 (Kupipi) msgs 8183 ff. 'The [ring] is being carried by Semih Lafihna... off at the northwest tower of the Horutoto Ruins' (every answer of msg 8183 reaches the hint; 0x1001 is not read); 241/601 'confiscated by Heavens Tower... try talking with Kupipi'; 241/589 'gather all five rings'",
        K,
        K,
    ),
    st(
        "8-2",
        "The Jester Who'd Be King",
        Trigger::Talk(&[talk(CRACKED_WALL, 71)]),
        NONE,
        Outcome::Always,
        "Find Semih Lafihna at the northwest tower of the Horutoto Ruins.",
        "The Cardians' Joker makes Semih Lafihna hand you the Orastery's ring. Obtained key item: Orastery Ring.",
        &[talk(KUPIPI_EVENTS, 327), talk(KUPIPI, 327)],
        "194/71 (Cracked Wall; Semih Lafihna, Joker, the Cardians) 'You have chosen a king!?... The Mithra... hand over the ring she carries to <player>' (Outer Horutoto Ruins 194, baked from the owned landscape, N6 overlay; no fight is ordered); 242/327 reminder",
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
        "238/801 (Tosuka-Porika) 'You want me to lend you my [ring] again?... The magic has returned to the blank tome!... Here, take my [ring]. Return it to me as soon as your task is complete!'; 239/396 msg 8807 names the Optistery's ring",
        OPTISTERY_RING,
        K,
    ),
    st(
        "8-2",
        "The Jester Who'd Be King",
        Trigger::Talk(&[talk(RUKUSUSU_FEIYIN, 22)]),
        NONE,
        Outcome::Always,
        "Find Minister Rukususu in Fei'Yin for the Rhinostery's ring.",
        "Rukususu gives you the Rhinostery's ring. Obtained key item: Rhinostery Ring.",
        &[talk(TOSUKA_PORIKA, 802)],
        "204/22 (Rukususu, Cermet Door) 'what has become of zee Book of zee Gods?... You must take my [ring] and return to Windurst. Please help our dear Apururu'; 238/802 reminder",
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
        "149/122 (Sedal-Godjal) 'How did you use that malevolent magic doll to track me down? The [ring]!? So this ring is what broughtaru about my discovery... I'll give it to you for safekeeping'",
        AURASTERY_RING,
        K,
    ),
    st(
        "8-2",
        "The Jester Who'd Be King",
        Trigger::Talk(&[talk(SHANTOTTO, 397)]),
        NONE,
        Outcome::Always,
        "Bring the five rings to Professor Shantotto in Windurst Walls.",
        "Shantotto forges the five rings into the forbidden glove. Obtained key item: Forbidden Glove.",
        &[talk(SEDAL_GODJAL, 123)],
        "239/397 (Shantotto, Door:Shantotto's Manor) 'You've collected all five of the minister rings!?... Hocus-pocus circularum-focus! Behold, the forbidden [item]! Now all that's left is for you to take this to Apururu'; 239/399 msg 8823 'the glove'; 149/123 reminder",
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
        "Apururu will meet you at the Dark Dungeon's door.",
        &[talk(SHANTOTTO, 398)],
        "241/592 (Apururu) msgs 9500-9502 'You've completed the preparations for opening the Dark Dungeon!? Wonderful!... We'll rendezvous by the door'; 239/398 reminder",
        K,
        K,
    ),
    st(
        "8-2",
        "The Jester Who'd Be King",
        Trigger::Talk(&[talk(GATE_OF_DARKNESS, 75)]),
        NONE,
        Outcome::Always,
        "Open the Dark Dungeon under the central tower of the Horutoto Ruins.",
        "Behind the Gate of Darkness, Ajido-Marujido falls into a deep sleep.",
        &[talk(APURURU, 593)],
        "192/75 (Gate of Darkness; Ajido-Marujido, Apururu) 'Okay, here goes... My dear brother!... What is that you're carrying? One of the ancients returned the magic to this tome?... Ajido-Marujido, no!' (Inner Horutoto Ruins 192, baked from the owned landscape, N6 overlay); 241/593 'Now, to the Dark Dungeon we go!'",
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
        "241/609 (Apururu) msgs 9505-9510 'My brother has yet to open his eyes... I will never forget what you have done to help my dear brother. Oh, and about the [glove]... perhaps you should go and ask the professor'; 239/399 (Shantotto keeps the fused glove and rings: engine-authored, the glove is taken here)",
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
        "241/613 msgs 9533-9534 'Have you heard? Ajido-Marujido has rrregained consciousness... keep up the charade on your way to the Manustery'; 241/114 msg 7632 option 22 'Doll of the Dead.' (also 238/824, 239/422, 240/554)",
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
        "Ajido-Marujido wakes; the bearer of darkness has returned.",
        &GATE_9_1_REMIND,
        "241/619 (Apururu, Ajido-Marujido, Semih Lafihna, Boizo-Naizo, Kopuro-Popuro, Kororo) msgs 9543-9553 'my dear brother has finally woken from his coma!... I was able to see all that was written in the Book of the Gods... The bearer of darkness has returned!'",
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
        "242/335 (Door:Vestal Chamber; Semih Lafihna, Ajido-Marujido, Star Sibyl) 'Don't come any closer...! The Diza Star... Star Sibyl!'; 241/618 reminder",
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
        "The Star Sibyl pardons Ajido-Marujido and tells of Full Moon Fountain twenty years ago.",
        &[talk(APURURU, 618)],
        "242/362 (Door:Vestal Chamber; the Full Moon Fountain flashback) 'What happened at the Full Moon Fountain twenty years ago?... Karaha-Baruha... I grant you leave to use all that remains of Karaha-Baruha's research, and pardon you for the crimes you have committed... Let Apururu know what has transpired here'",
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
        "241/620 (Apururu, Yoran-Oran) msgs 9556-9577 'He's being held-ethy prisoner somewhere in the Boyahda Tree... go to the Boyahda Tree and find my father...Zonpa-Zippa' (the answers of msgs 9569/9574 loop until accepted; 0x1001 is not read)",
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
        "153/13 (Mandragora Warden; Zonpa-Zippa, Karaha-Baruha) msgs 7349 ff. 'I am the illustrious-wustrious Zonpa-Zippa... Joker was a creation of the Optistery minister, Karaha-Baruha... let me write it in a letter for you to give to Apururu' (the Boyahda Tree 153, baked from the owned landscape, N6 overlay); 241/622 reminder",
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
        "Apururu reads the letter: the Star Sibyl is bound for Full Moon Fountain.",
        &[],
        "241/621 (Apururu, Ajido-Marujido) msgs 9580-9599 'You have a letter from him?... Joker was created by the famous Karaha-Baruha...!?... <player>! The Full Moon Fountain! We mustaru stop the Star Sibyl!'",
        K,
        ZONPA_LETTER,
    ),
    st(
        "9-1",
        "Doll of the Dead",
        Trigger::Talk(&[talk(AJIDO_FOUNTAIN, 61)]),
        NONE,
        Outcome::Always,
        "Hurry to Full Moon Fountain after the Star Sibyl.",
        "Mission complete: Doll of the Dead. The Joker brings back the darkened soul.",
        &[talk(APURURU, 623)],
        "170/61 (DIRECTOR; the Sibyl Guards, Star Sibyl, Ajido-Marujido, Semih Lafihna, Joker, the Cardians) 'So cold and dark... Joker!?... I have been waiting, Star Sibyl... Lead the darkened soul to this place of the Stars and the Moon once more...!' (no fight: the fountain's battlefield menu has no 9-1 entry); engine-authored: played by talking to Ajido-Marujido, as N5's 170/50; 241/623 'please go after my brother!'",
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
            "Fight the bearer of darkness's servants at Full Moon Fountain.",
            $log,
            &[talk(APURURU, 652), talk(AJIDO_FOUNTAIN, 62)],
            "170/32000 msg 7750 option 'Moon Reading.'; Full Moon Fountain (170) owned rows 1 and 4-7 (slot 6890): Fenrir Prime and the four aces. Engine-authored formation admission completes the remaining sequential objectives atomically. Talking to Ajido-Marujido plays the owned 170/62 pre-fight scene without advancing the objective; 170/32004 'Enough! You will cease this...! Be still, my children!'",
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
        "241/624 msgs 9612-9615 'Ajido-Marujido has been pardoned for his crimes... According to the mission statement, the Yagudo have proposed a rrrevision to the peace treaty'; 241/114 msg 7632 option 23 'Moon Reading.' (also 238/829, 239/427, 240/559)",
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
        "Ajido-Marujido sends you for the three verses of the Moon Reading.",
        &GATE_9_2_REMIND,
        "242/384 (Door:Vestal Chamber; Semih Lafihna, Ajido-Marujido, Apururu; the Animastery, 169) 'The bearer of darkness is mostaru likely the resurrected Karaha-Baruha... we need you to travel to Ro'Maeve, the Chamber of Oracles, and the Temple of Uggalepih to collect those verses'",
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
        "A haunting song echoes through Ro'Maeve. Obtained key item: Verse of Ro'Maeve.",
        &[talk(APURURU, 636)],
        "122/4 (Qu'Hau Spring) 'A haunting song suddenly echoes throughout the ruins...'; 241/636 'gathering the three verses... Ro'Maeve, the Chamber of Oracles, and The Temple of Uggalepih'",
        VERSE_ROMAEVE,
        K,
    ),
    st(
        "9-2",
        "Moon Reading",
        Trigger::Talk(&[talk(ORACLES_DIRECTOR, 3)]),
        NONE,
        Outcome::Always,
        "Collect the verse in the Chamber of Oracles.",
        "A haunting song echoes through the Chamber of Oracles. Obtained key item: Verse of the Oracles.",
        &[talk(APURURU, 636)],
        "168/3 (DIRECTOR 0x010a80f6) 'A haunting song suddenly echoes throughout the ruins...'; 242/384 names the Chamber of Oracles",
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
        "Under the rubble a haunting song echoes. Obtained key item: Verse of Uggalepih.",
        &[talk(APURURU, 636)],
        "159/68 ('???') 'Something lies under the rubble... A haunting song suddenly echoes...'; 242/384 names the Temple of Uggalepih",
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
        "241/637 (Apururu) 'Oh, adventurer! You've brought all three verses!?... My brother should be waiting in Heavens Tower'",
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
        "The song of the Moon Reading is ready: to Full Moon Fountain!",
        &[],
        "242/385 (Door:Vestal Chamber) 'We were slightaruly worried you wouldn't be able to gather all the verses... It's ready at lastaru!... The momentaru has come! To the Full Moon Fountain!'",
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
        "The bearer of darkness is weakened; the fountain is blessed with Fenrir's protection.",
        &[],
        "170/32001 (the battlefield's win scene) msgs 7284-7296 '<player>, we've done it! He's been weakened enough... the Cardians are waking up!... Stars and the Moon, heed my wish... Bless this land with the protection of Fenrir'; engine-authored: played by talking to Ajido-Marujido",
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
        "That is the Moon Reading: Windurst has regained the protection of the Stars and the Moon.",
        &[],
        "242/386 (Door:Vestal Chamber; Semih Lafihna, Ajido-Marujido, Apururu, Rhy Epocan, Ufu Koromoa) 'The Star Sibyl is resting... That is the Moon Reading... Windurst has regained the protection of the Stars and the Moon... Don't forget to visit the Star Sibyl before you leave'",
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
        "242/407 (Door:Vestal Chamber; Star Sibyl) 'Let us walk that path together... We will lead Windurst onwards to a new future'",
        K,
        K,
    ),
    st(
        "9-2",
        "Moon Reading",
        Trigger::Talk(&[talk(KUPIPI_EVENTS, 408), talk(KUPIPI, 408)]),
        NONE,
        Outcome::Always,
        "Speak with Kupipi in Heavens Tower.",
        "Mission complete: Moon Reading. You are now Windurst rank 10.",
        &[],
        "242/408 (Kupipi) msgs 8528-8532 'Rank ten... This is uncha~rted territory... Congratula~tions! To commemorate the occasion, your deeds are to be put in a book and kept in the library!'",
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
const BUSY: [(Nation, &[Talk]); 2] = [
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
/// the saved progress): step 0 (accept) while not active, else `stage + 1`.
pub fn next_step(line: &Line, active: bool, stage: u8) -> Option<usize> {
    let i = if active { usize::from(stage) + 1 } else { 0 };
    (i < line.steps.len()).then_some(i)
}

fn make_cue(line: &Line, i: usize, t: &Talk, advances: bool) -> Cue {
    let step = &line.steps[i];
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
    let step = &line.steps[i];
    if let Trigger::Talk(talks) = step.trigger {
        if let Some(t) = talks.iter().find(|t| t.npc.id == npc) {
            return Some(make_cue(line, i, t, true));
        }
    }
    if let Some(t) = step.reminders.iter().find(|t| t.npc.id == npc) {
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
    let s = line.steps.get(i)?;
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
        for step in line.steps {
            match step.trigger {
                Trigger::Talk(talks) => talks.iter().for_each(&mut add),
                // Gate N3: a battlefield's entrance speaks while it is next.
                Trigger::Battlefield { entrance, .. } => add(&talk(entrance, 0)),
                _ => {}
            }
            step.reminders.iter().for_each(&mut add);
        }
    }
    for (_, busy) in BUSY {
        busy.iter().for_each(&mut add);
    }
    out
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

/// [`placement`], preferring an NPC's owned-evidence `home` when the area's
/// floor holds it (the floor within 0.5 units of its height).
pub fn placement_for(
    collision: &crate::collision::CollisionWorld,
    spawn: glam::Vec3,
    slot: usize,
    taken: &[glam::Vec3],
    home: Option<[f32; 3]>,
) -> Option<glam::Vec3> {
    if let Some([x, y, z]) = home {
        if let Some(hit) = collision.ground(glam::Vec2::new(x, z), y + 0.5) {
            if (hit.height - y).abs() <= 0.5 {
                return Some(glam::Vec3::new(x, hit.height, z));
            }
        }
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

/// The step an arrival in `zone` carries out, if the next step is one.
pub fn arrival(nation: Nation, rank: u8, active: bool, stage: u8, zone: u16) -> Option<usize> {
    let line = line(nation, rank)?;
    let i = next_step(line, active, stage)?;
    (active && line.steps[i].trigger == Trigger::Arrive(zone)).then_some(i)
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
    match line.steps[i].trigger {
        Trigger::Defeat { zone: z, name: n } if active && z == zone && name.contains(n) => Some(i),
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

pub const ENCOUNTERS: [Encounter; 6] = [
    Encounter {
        nation: Nation::Windurst,
        rank: 6,
        first_stage: 3,
        last_stage: 6,
        formation: 16,
        entrance: AJIDO_FOUNTAIN,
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
        entrance: AJIDO_FOUNTAIN,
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
    match line.steps[i].trigger {
        Trigger::Battlefield {
            zone: z,
            formation,
            entrance,
            boss,
        } if active && z == zone => Some((formation, entrance.id, boss)),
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
/// 6544, 234/54, 235/1006).
pub const MESSAGE_ITEMS: &[u32] = &[
    606,
    607,
    608,
    609,
    FADED_CRYSTAL as u32,
    LIZARD_EGG as u32,
    GLOCOLITE as u32,
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_line_starts_with_an_accept_talk_and_ends_with_a_talk() {
        for line in &LINES {
            assert!(matches!(line.steps[0].trigger, Trigger::Talk(_)));
            assert!(matches!(
                line.steps.last().unwrap().trigger,
                Trigger::Talk(_)
            ));
            assert!(
                line.steps.len() <= usize::from(crate::other_nations::MAX_STAGE) + 1,
                "stage fits the saved byte"
            );
            for step in line.steps {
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
            for (i, step) in line.steps.iter().enumerate() {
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
            109, 122, 143, 145, 147, 148, 149, 150, 152, 153, 159, 165, 168, 169, 170, 172, 174,
            184, 192, 194, 204, 206, 208, 231, 233, 234, 235, 236, 237, 238, 239, 240, 241, 242,
            243, 245, 247, 250, 252,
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
        // the owned "one mission at a time" event.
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
        assert_eq!(arrival(n, 1, true, 4, 191), Some(5));
        assert_eq!(arrival(n, 1, true, 4, 107), None);
        assert_eq!(talk_cue(n, 1, true, 4, CID.id).unwrap().event, 502);
        assert_eq!(talk_cue(n, 1, true, 5, CID.id).unwrap().event, 504);
        assert_eq!(
            talk_cue(n, 1, true, 6, RASHID.id).unwrap().params[0] as u32 & 0b100,
            0
        );
        // Gate B1: Fetichism's Quadav are South Gustaberg's Young Quadav.
        for stage in 7..11 {
            assert!(defeat(n, 1, true, stage, 107, "Young Quadav").is_some());
            assert!(defeat(n, 1, true, stage, 143, "Copper Quadav").is_none());
            assert!(defeat(n, 1, true, stage, 107, "Rock Lizard").is_none());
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
        assert_eq!(arrival(n, 1, true, 1, 116), Some(2));
        assert_eq!(
            talk_cue(n, 1, true, 2, HAKKURU_RINKURU.id).unwrap().event,
            94
        );
        assert_eq!(talk_cue(n, 1, true, 3, RAKOH_BUUMA.id).unwrap().event, 132);
        assert_eq!(talk_cue(n, 1, true, 4, APURURU.id).unwrap().event, 137);
        assert_eq!(arrival(n, 1, true, 5, 116), Some(6));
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
        // ...answers "one mission at a time" while one is active...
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
        assert_eq!(arrival(n, 2, true, 1, 108), Some(2));
        assert!(defeat(n, 2, true, 5, 191, "Rock Lizard").is_some());
        assert!(defeat(n, 2, true, 5, 107, "Rock Lizard").is_none());
        assert_eq!(
            talk_cue(n, 2, true, 6, ALOIS.id).unwrap().params[7],
            LIZARD_EGG
        );
        // The Emissary: San d'Oria first, then Windurst.
        assert_eq!(talk_cue(n, 2, true, 9, HELAKU.id).unwrap().event, 536);
        assert_eq!(talk_cue(n, 2, true, 10, HALVER.id).unwrap().event, 501);
        assert!(defeat(n, 2, true, 11, 141, "Orcish Grunt").is_some());
        assert_eq!(talk_cue(n, 2, true, 13, MELEK.id).unwrap().event, 61);
        assert_eq!(talk_cue(n, 2, true, 14, KUPIPI.id).unwrap().event, 242);
        assert_eq!(
            talk_cue(n, 2, true, 14, KUPIPI_EVENTS.id).unwrap().event,
            242
        );
        assert!(defeat(n, 2, true, 15, 145, "Zhuu Buxu the Silent").is_some());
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
                        zone: 143,
                        name: "Copper Quadav",
                    }
            })
            .count();
        assert_eq!(defeats, 20);
        assert_eq!(
            talk_cue(n, 3, true, 1, AYAME_BEADEAUX.id).unwrap().event,
            120
        );
        assert_eq!(talk_cue(n, 3, true, 2, AYAME_PASHHOW.id).unwrap().event, 10);
        assert_eq!(
            talk_cue(n, 3, true, 22, AYAME_PASHHOW.id).unwrap().event,
            11
        );
        let g = talk_cue(n, 3, true, 26, RASHID.id).unwrap();
        assert_eq!((g.event, g.params[7]), (1006, GLOCOLITE));
        assert_eq!(
            talk_cue(n, 3, true, 29, BASTOK_EMBASSY.id).unwrap().event,
            41
        );
        // The ambassador is found behind his door (no fight: the owned
        // events order none).
        assert_eq!(talk_cue(n, 3, true, 30, ALTAIR_DOOR.id).unwrap().event, 1);
        assert_eq!(
            talk_cue(n, 3, true, 31, BASTOK_EMBASSY.id).unwrap().event,
            38
        );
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
        assert_eq!(arrival(n, 2, true, 2, 198), Some(3));
        assert_eq!(arrival(n, 2, true, 2, 117), None);
        for stage in 8..13 {
            assert!(defeat(n, 2, true, stage, 117, "Canyon Rarab").is_some());
        }
        let result = talk_cue(n, 2, true, 13, MORENO_TOENO.id).unwrap();
        assert_eq!((result.event, result.params[3]), (200, TESTING_COUNT));
        assert_eq!(talk_cue(n, 2, true, 16, KASARORO.id).unwrap().event, 546);
        assert_eq!(talk_cue(n, 2, true, 17, HALVER.id).unwrap().event, 502);
        assert_eq!(talk_cue(n, 2, true, 20, PATT_POTT.id).unwrap().event, 256);
        assert_eq!(talk_cue(n, 2, true, 22, GROHM.id).unwrap().event, 426);
        let done = talk_cue(n, 2, true, 25, KUPIPI.id).unwrap();
        assert_eq!((done.event, done.advances), (235, true));
        // Rank 3 ends at the Windurstian Embassy in Jeuno.
        assert_eq!(
            talk_cue(n, 3, false, 0, JANSHURA_RASHURA.id).unwrap().event,
            142
        );
        assert_eq!(arrival(n, 3, true, 1, 151), Some(2));
        assert_eq!(
            talk_cue(n, 3, true, 8, VESTAL_CHAMBER.id).unwrap().event,
            153
        );
        assert_eq!(talk_cue(n, 3, true, 10, HEIMJI_DOOR.id).unwrap().event, 2);
        let last = talk_cue(n, 3, true, 11, WINDURST_EMBASSY.id).unwrap();
        assert_eq!((last.zone, last.event), (243, 40));
        assert_eq!(next_step(line(n, 3).unwrap(), true, 12), None);
        // Windurst 2-3's Palborough investigation is met on arrival.
        assert_eq!(arrival(n, 2, true, 23, 143), Some(24));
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
            assert_eq!(talk_cue(n, 5, true, 1, ZEID.id).unwrap().event, 1);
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
        let n = Nation::Bastok;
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
        assert_eq!(arrival(n, 6, true, 2, 125), Some(3));
        assert_eq!(arrival(n, 6, true, 2, 114), None);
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
        // Any monster of Ifrit's Cauldron stands for the beast of the falls.
        assert_eq!(defeat(n, 6, true, 7, 205, "Volcanic Bomb"), Some(8));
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
        assert_eq!(arrival(n, 7, true, 1, 122), Some(2));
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
        assert_eq!(arrival(n, 7, true, 6, 143), Some(7));
        assert_eq!(talk_cue(n, 7, true, 7, GUMBAH.id).unwrap().event, 177);
        assert_eq!(
            talk_cue(n, 7, true, 8, PRESIDENTS_OFFICE.id).unwrap().event,
            766
        );
        // Windurst 6-1/6-2.
        let w = Nation::Windurst;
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
        assert_eq!(arrival(w, 6, true, 1, 194), Some(2));
        assert_eq!(
            talk_cue(w, 6, true, 2, HAKKURU_RINKURU.id).unwrap().event,
            459
        );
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
        assert_eq!(talk_cue(n, 8, true, 11, GUMBAH.id).unwrap().event, 176);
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
        assert_eq!(arrival(n, 9, true, 2, 212), Some(3));
        assert_eq!(talk_cue(n, 9, true, 2, DANCING_WOLF.id).unwrap().event, 103);
        assert_eq!(talk_cue(n, 9, true, 3, DANCING_WOLF.id).unwrap().event, 104);
        assert_eq!(talk_cue(n, 9, true, 3, ALOIS.id).unwrap().event, 775);
        let done = talk_cue(n, 9, true, 4, ALOIS.id).unwrap();
        assert_eq!((done.event, done.advances), (776, true));
        assert_eq!(next_step(line(n, 9).unwrap(), true, 5), None);
        let a = talk_cue(n, 10, false, 0, RASHID.id).unwrap();
        assert!(a.outcome.accepts(23) && a.params == menu(23));
        assert_eq!(
            talk_cue(n, 10, true, 0, PRESIDENTS_OFFICE.id)
                .unwrap()
                .event,
            780
        );
        assert_eq!(talk_cue(n, 10, true, 1, THRONE_ROOM.id).unwrap().event, 11);
        assert!(defeat(n, 10, true, 2, 165, "Zeid").is_some());
        assert!(defeat(n, 10, true, 2, 165, "Shadow of Rage").is_none());
        assert_eq!(talk_cue(n, 10, true, 3, THRONE_ROOM.id).unwrap().event, 12);
        for stage in [4, 5] {
            assert!(defeat(n, 10, true, stage, 165, "Shadow of Rage").is_some());
        }
        assert!(defeat(n, 10, true, 6, 165, "Zeid").is_some());
        assert_eq!(talk_cue(n, 10, true, 7, THRONE_ROOM.id).unwrap().event, 13);
        let end = talk_cue(n, 10, true, 8, PRESIDENTS_OFFICE.id).unwrap();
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
            for _ in line.steps {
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
        assert_eq!(
            talk_cue(n, 9, true, 6, AJIDO_FOUNTAIN.id).unwrap().event,
            61
        );
        assert_eq!(talk_cue(n, 10, true, 1, QUHAU_SPRING.id).unwrap().event, 4);
        assert_eq!(
            talk_cue(n, 10, true, 2, ORACLES_DIRECTOR.id).unwrap().event,
            3
        );
        assert_eq!(
            talk_cue(n, 10, true, 3, UGGALEPIH_RUBBLE.id).unwrap().event,
            68
        );
        for (stage, name) in (6u8..).zip(MOON_READING) {
            assert!(defeat(n, 10, true, stage, 170, name).is_some(), "{name}");
        }
        let end = talk_cue(n, 10, true, 14, KUPIPI_EVENTS.id).unwrap();
        assert_eq!((end.event, end.advances), (408, true));
        assert_eq!(next_step(line(n, 10).unwrap(), true, 15), None);
        // The new opponents are bound owned hostiles.
        let catalog = crate::enemies::builtin().unwrap();
        for (id, level) in [(0x0109_51c1, 62), (0x010a_a001, 70)] {
            let d = catalog.actor(id).unwrap();
            assert_eq!((d.level, d.base_exp, d.gil), (level, 0, 0));
        }
        // Rank 8 holds codes above 63 (the KEY2 record) and returns them all.
        let mut held = crate::key_items::KeyItems::default();
        let mut wide = false;
        for step in line(n, 8).unwrap().steps {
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
            for _ in line(n, rank).unwrap().steps {
                state.perform_step(n).unwrap();
            }
        }
        assert!(state.progress(n).titled());
    }
}
