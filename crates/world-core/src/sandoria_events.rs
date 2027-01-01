//! re777: the San d'Oria nation missions on their owned zone events.
//!
//! ENGINE-AUTHORED TABLE, OWNED STORY. As for Bastok and Windurst
//! (`crate::nation_events`), the client's own event scripts and dialogue are
//! the story: each beat of a served San d'Oria mission names the owned event
//! (zone, event id) presentation plays through the cutscene player. What the
//! engine authors, as the server would: which beat starts which event, the
//! parameters it sends (the gate guard's mission-list hide mask, the item a
//! message names) and how it reads the outcome (zone work 0x1001 at the end).
//! Behaviour reference: LandSandBoat's San d'Oria mission scripts
//! (`scripts/missions/sandoria/1_*.lua` to `5_2_*.lua`, GPL-3.0-or-later;
//! re-expressed, not copied; docs/research/provenance.md).
//!
//! re779: 2-3 Journey Abroad (both of the engine's nation orders), 3-1
//! Infiltrate Davoi (first and repeat), 3-2 The Crystal Spring, 3-3
//! Appointment to Jeuno, 4-1 Magicite, 5-1 The Ruins of Fei'Yin and 5-2
//! The Shadow Lord: each transition of the engine's own route ([`step`])
//! names the owned event of the matching retail beat.
//!
//! re781: 6-1 to 9-2 ([`later`], over their own records `royal`,
//! `rank_seven` and `finale`), the gate guard's list for them (options 16
//! to 23) and key-item names in the events (`MESSAGE_KEY_ITEMS`).
//!
//! Progress stays the San d'Oria record (`crate::nation_mission::Progress`):
//! the beats present its transitions and add no saved field. A gate guard's
//! offer is accepted by the host at once (as before) and the event confirms
//! it: an event that ends on the decline answer withdraws the acceptance
//! (`Progress::withdraw`); an event that cannot play keeps it.
use crate::nation_events::Outcome;
use crate::nation_mission::{finale, rank_seven, royal, Id, Progress};

pub mod later;

/// Southern San d'Oria, Northern San d'Oria, King Ranperre's Tomb, Ghelsba
/// Outpost (area ordinals = zone ids).
pub const SOUTHERN: u16 = 230;
pub const NORTHERN: u16 = 231;
pub const TOMB: u16 = 190;
pub const GHELSBA: u16 = 140;

/// Owned item ids the briefings' messages name (event parameter 2 of the
/// gate guards' events, zone work 0x1004).
pub const ORCISH_AXE: i32 = 16656;
pub const ORCISH_MAIL_SCALES: i32 = 1112;
/// re779: the fish 3-2's briefing asks for (event 1009, parameter 2).
pub const CRYSTAL_BASS: i32 = 4528;
/// Item names the events cache bakes for these messages.
pub const MESSAGE_ITEMS: &[u32] = &[
    ORCISH_AXE as u32,
    ORCISH_MAIL_SCALES as u32,
    CRYSTAL_BASS as u32,
];

/// re781: owned key-item ids (the owned key-item table, slot 55695) the
/// events name through a parameter: the Royal Knights' Davoi report (3-1,
/// 233/553 and 554 parameter 1, as LandSandBoat sends it), the dreamrose
/// (6-1), the ancient San d'Orian book (6-2), the crystal dowser (7-2,
/// 8-2) and the drops of Amnio (8-1).
pub const ROYAL_KNIGHTS_DAVOI_REPORT: i32 = 237;
pub const DREAMROSE: i32 = 268;
pub const BOOK: i32 = 269;
pub const CRYSTAL_DOWSER: i32 = 284;
pub const DROPS_OF_AMNIO: i32 = 288;
/// Key-item names the events cache bakes for these messages.
pub const MESSAGE_KEY_ITEMS: &[u32] = &[
    ROYAL_KNIGHTS_DAVOI_REPORT as u32,
    DREAMROSE as u32,
    BOOK as u32,
    CRYSTAL_DOWSER as u32,
    DROPS_OF_AMNIO as u32,
];
/// 3-1's events with the report in parameter 1.
const DAVOI_REPORT_PARAMS: [i32; 8] = [0, ROYAL_KNIGHTS_DAVOI_REPORT, 0, 0, 0, 0, 0, 0];

/// Zones whose owned events the served San d'Oria missions play; a package
/// must bake them into its events cache.
pub const ZONES: &[u16] = &[
    SOUTHERN,
    NORTHERN,
    TOMB,
    GHELSBA,
    LA_THEINE,
    ORDELLE,
    DAVOI,
    CHATEAU,
    METALWORKS,
    WOODS,
    TOWER,
    GIDDEUS,
    RULUDE,
    LOWER_JEUNO,
    LOWER_DELKFUTT,
    QULUN,
    MONASTIC,
    ALTAR,
    FEIYIN,
    THRONE,
    later::UGGALEPIH,
    later::SORROWS,
    later::XARCABARD,
    later::BATALLIA,
];
/// re779: Chateau d'Oraguille, Metalworks, Windurst Woods, Heavens Tower,
/// Giddeus, Ru'Lude Gardens, Lower Jeuno, Lower Delkfutt's Tower, Qulun
/// Dome, Monastic Cavern, the Altar Room, Fei'Yin and the Throne Room.
pub const CHATEAU: u16 = 233;
pub const METALWORKS: u16 = 237;
pub const WOODS: u16 = 241;
pub const TOWER: u16 = 242;
pub const GIDDEUS: u16 = 145;
pub const RULUDE: u16 = 243;
pub const LOWER_JEUNO: u16 = 245;
pub const LOWER_DELKFUTT: u16 = 184;
pub const QULUN: u16 = 148;
pub const MONASTIC: u16 = 150;
pub const ALTAR: u16 = 152;
pub const FEIYIN: u16 = 204;
pub const THRONE: u16 = 165;
/// La Theine Plateau, Ordelle's Caves, Davoi.
pub const LA_THEINE: u16 = 102;
pub const ORDELLE: u16 = 193;
pub const DAVOI: u16 = 149;

/// The missions this table serves: 1-1 to 5-2 (re777 rank 1 and 2-1, 2-2;
/// re779 2-3 to 5-2). 4-1 Magicite is offered at the embassy in Jeuno, not
/// by the gate guard ([`step`]).
pub fn served(_mission: Id) -> bool {
    true
}

/// The mission's option in the owned mission list (event 1009, msg 7194:
/// options 0-30 in story order, 31 "None.").
pub fn menu_index(mission: Id) -> u32 {
    match mission {
        Id::SmashTheOrcishScouts => 0,
        Id::BatHunt => 1,
        Id::SaveTheChildren => 2,
        Id::RescueDrill => 3,
        Id::DavoiReport => 4,
        Id::JourneyAbroad => 5,
        Id::InfiltrateDavoi => 10,
        Id::CrystalSpring => 11,
        Id::AppointmentToJeuno => 12,
        Id::Magicite => 13,
        Id::RuinsOfFeiYin => 14,
        Id::ShadowLord => 15,
    }
}

/// The list shows option `m` and "None."; parameter 0 is the hide mask
/// (SPEC-events op 0x24 W@5, as the other nations' guards).
pub const fn menu(m: u32) -> [i32; 8] {
    [!((1u32 << m) | (1 << 31)) as i32, 0, 0, 0, 0, 0, 0, 0]
}
const fn with_item(mut p: [i32; 8], item: i32) -> [i32; 8] {
    p[2] = item;
    p
}

/// re781: the acceptance an offer event confirms: a 1-5 mission
/// (`nation_mission::Progress`) or a 6-1..9-2 one (their own records).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Offered {
    Nation(Id),
    Royal(royal::Mission),
    RankSeven(rank_seven::Mission),
    Finale(finale::Mission),
}

/// One owned event to play.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cue {
    pub zone: u16,
    pub event: u16,
    pub params: [i32; 8],
    /// How the host reads the event's outcome (for a confirming cue).
    pub outcome: Outcome,
    /// The acceptance the event confirms (the host withdraws it when the
    /// event ends on the decline answer).
    pub confirms: Option<Offered>,
    /// Presentation plays each serial once.
    pub serial: u64,
    /// The event file the event is in, when it is not `zone`'s own: a
    /// second event table of that zone (`formats::event::SECOND_TABLES`,
    /// Aht Urhgan Whitegate's 1000).
    pub table: Option<u16>,
}

impl Cue {
    /// The event file number the event is read from: `table`, or the zone.
    pub fn file(self) -> u16 {
        self.table.unwrap_or(self.zone)
    }
}

pub(crate) const fn cue(zone: u16, event: u16, params: [i32; 8]) -> Cue {
    Cue {
        zone,
        event,
        params,
        outcome: Outcome::Always,
        confirms: None,
        serial: 0,
        table: None,
    }
}

/// [`cue`] for an event of `zone`'s second event table `table`.
pub(crate) const fn table_cue(zone: u16, table: u16, event: u16, params: [i32; 8]) -> Cue {
    Cue {
        table: Some(table),
        ..cue(zone, event, params)
    }
}

/// `cue` as gate guard `guard` plays it: Endracion's events are numbered
/// 1000 to 1044; Ambrotien's are those and 1000 more up to rank 5, and the
/// next number from 6-2 on; Grilau's are Endracion's numbers in Northern San
/// d'Oria.
pub fn said_by(cue: Cue, guard: u32) -> Cue {
    use crate::nation_mission::{AMBROTIEN, GRILAU};
    if cue.zone != SOUTHERN || !(1000..1045).contains(&cue.event) {
        return cue;
    }
    match guard {
        AMBROTIEN if cue.event < 1032 => Cue {
            event: cue.event + 1000,
            ..cue
        },
        AMBROTIEN => Cue {
            event: cue.event + 1,
            ..cue
        },
        GRILAU => Cue {
            zone: NORTHERN,
            ..cue
        },
        _ => cue,
    }
}

/// A gate guard (Endracion) offers `mission`; `before` is the progress
/// before the host accepted it.
///
/// - The very first mission: event 1000 (msgs 7191-7207: the recruit's
///   briefing, naming the Orcish Axe item), 0x1001 = 0 on the accepting
///   answer.
/// - Any other: the mission list, event 1009 (msg 7194), showing only the
///   offered mission; 0x1001 = 100 + option on a first acceptance
///   (the accepting answer; 1-2 101, 1-3 102, 2-2 104, 3-1 110, 3-2 111), = option
///   for a mission the list offers as repeatable (2-1: 3) and for 2-3 (5),
///   3-3 (12), 5-1 (14) and 5-2 (15); 31 (the list's last entry) declines. Either
///   accepting value confirms ([`confirmed`]).
/// - 4-1 Magicite is not the guard's: the embassy offers it ([`step`]).
pub fn offer(before: Progress, mission: Id) -> Option<Cue> {
    if !served(mission) || mission == Id::Magicite {
        return None;
    }
    if mission == Id::SmashTheOrcishScouts && !before.completed(mission) {
        return Some(Cue {
            outcome: Outcome::Equals(0),
            confirms: Some(Offered::Nation(mission)),
            ..cue(SOUTHERN, 1000, with_item([0; 8], ORCISH_AXE))
        });
    }
    let m = menu_index(mission);
    let item = match mission {
        Id::SmashTheOrcishScouts => ORCISH_AXE,
        Id::BatHunt => ORCISH_MAIL_SCALES,
        Id::CrystalSpring => CRYSTAL_BASS,
        _ => 0,
    };
    let first = !before.completed(mission);
    Some(Cue {
        outcome: Outcome::Equals(if first { 100 + m as i32 } else { m as i32 }),
        confirms: Some(Offered::Nation(mission)),
        ..cue(SOUTHERN, 1009, with_item(menu(m), item))
    })
}

/// Whether an offer event's outcome accepts (see [`offer`]).
pub fn confirmed(cue: Cue, work: i32) -> bool {
    match (cue.event, cue.outcome) {
        (1009 | 2009, Outcome::Equals(v)) => work == v || work == v - 100,
        (_, outcome) => outcome.accepts(work),
    }
}

/// A gate guard talked to while a served mission is active.
/// Bat Hunt: 1021 (msgs 9184-9185, sending the player to the tomb) until
/// the tomb is investigated, then 1022 (msg 9186, asking whether the tomb
/// was searched). The other rank-1 missions answer with the guard's line.
///
/// re779: 3-1 before Prince Trion's briefing, 1029 (the prince's summons);
/// 3-2 after the fish, 1031 (the bandits at the chateau).
pub fn reminder(progress: Progress) -> Option<Cue> {
    let first = |m| !progress.completed(m);
    match progress.active()? {
        Id::BatHunt if !progress.examined_tombstone() => Some(cue(SOUTHERN, 1021, [0; 8])),
        Id::BatHunt => Some(cue(SOUTHERN, 1022, [0; 8])),
        Id::InfiltrateDavoi if first(Id::InfiltrateDavoi) && progress.stage() == 0 => {
            Some(cue(SOUTHERN, 1029, [0; 8]))
        }
        Id::CrystalSpring if first(Id::CrystalSpring) && progress.stage() == 1 => {
            Some(cue(SOUTHERN, 1031, [0; 8]))
        }
        _ => None,
    }
}

/// A served mission completed at the gate guard.
/// 1-1: 1020 (msgs 9155-9172, the first report).
/// 1-2: 1023 (msgs 9187-9189, the bats' proof handed in).
/// 1-3: 1004 (msgs 7232-7238, 8403-8406: the rank 2 promotion and its
/// emblem).
pub fn completion(mission: Id) -> Option<Cue> {
    let event = match mission {
        Id::SmashTheOrcishScouts => 1020,
        Id::BatHunt => 1023,
        Id::SaveTheChildren => 1004,
        // 2-1: 1005 (msgs 7244-7245, the drill gone wrong).
        Id::RescueDrill => 1005,
        // 2-2 repeat reports: 1006 (msgs 7253-7255, the scouting report); the first report is the Cathedral's 231/695.
        Id::DavoiReport => 1006,
        // re779: 3-1 repeat reports: 1012 (Zantaviat's report);
        // the first report is Prince Trion's 233/554.
        Id::InfiltrateDavoi => 1012,
        // re779: 3-2 repeat fish deliveries: 1013 (a further fish); the first is the gardener's 233/556.
        Id::CrystalSpring => 1013,
        _ => return None,
    };
    Some(cue(SOUTHERN, event, [0; 8]))
}

/// re779: a fish delivered at the gate guard that does not complete 3-2
/// (the first one): 1030 (news of the bandits at the chateau).
pub fn handed_in(before: Progress, after: Progress) -> Option<Cue> {
    (before.active() == Some(Id::CrystalSpring)
        && !before.completed(Id::CrystalSpring)
        && before.stage() == 0
        && after.stage() == 1)
        .then_some(cue(SOUTHERN, 1030, [0; 8]))
}

/// An investigation step of a served mission was carried out.
pub enum Investigation {
    /// 1-2: the tomb's Tombstone (190/4, Rochefogne and Vauderame name bats
    /// as the proof).
    Tombstone,
    /// 1-3: Arnau in the Cathedral (231/693, Pieuje and Arnau on the missing
    /// acolyte).
    Arnau,
    /// 1-3: the Hut Door after the captors' defeat (140/55, Trion frees
    /// Tedimout).
    HutDoor,
}

pub fn investigation(kind: Investigation) -> Cue {
    match kind {
        Investigation::Tombstone => cue(TOMB, 4, [0; 8]),
        Investigation::Arnau => cue(NORTHERN, 693, [0; 8]),
        Investigation::HutDoor => cue(GHELSBA, 55, [0; 8]),
    }
}

/// A rank-2 step carried out (`before` and `after` the transition, `actor`
/// the NPC examined).
///
/// 2-1, on the engine's route (Galaihaurat, Equesobillot, Deaufrain,
/// Vicorpasse, Ruillont, the knight keeping the sword, Ruillont, Vicorpasse):
/// 102/110, 101, 102 and 108 (Vicorpasse, the squad captain),
/// 193/1 (Ruillont, without his sword), the keeper's 102/112
/// (Equesobillot), 113 (Deaufrain) or 114 (Galaihaurat) (the knight who
/// kept the sword), the sword trade 193/2 ([`sword_returned`]) and 102/115 (the Rescue Training
/// Certificate).
/// 2-2: 149/100 (Zantaviat's request), 149/104 (the Temple Knights' Davoi
/// Report) and the first report at the Cathedral door, 231/695.
pub fn rank_two(before: Progress, after: Progress, actor: u32) -> Option<Cue> {
    use crate::nation_mission as nm;
    let mission = before.active()?;
    let (zone, event) = match (mission, before.stage(), actor) {
        (Id::RescueDrill, 0, a) if a == nm::SWORD_KEEPERS[2] => (LA_THEINE, 110),
        (Id::RescueDrill, 6, a) if a == nm::SWORD_KEEPERS[1] => (LA_THEINE, 101),
        (Id::RescueDrill, 7, a) if a == nm::SWORD_KEEPERS[0] => (LA_THEINE, 102),
        (Id::RescueDrill, 8, nm::VICORPASSE) => (LA_THEINE, 108),
        (Id::RescueDrill, 1 | 6..=8, nm::RUILLONT) => (ORDELLE, 1),
        (Id::RescueDrill, 2, a) if a == nm::SWORD_KEEPERS[1] => (LA_THEINE, 112),
        (Id::RescueDrill, 2, a) if a == nm::SWORD_KEEPERS[0] => (LA_THEINE, 113),
        (Id::RescueDrill, 2, a) if a == nm::SWORD_KEEPERS[2] => (LA_THEINE, 114),
        (Id::RescueDrill, 4, nm::VICORPASSE) => (LA_THEINE, 115),
        (Id::DavoiReport, 0, nm::ZANTAVIAT) => (DAVOI, 100),
        (Id::DavoiReport, 2, nm::ZANTAVIAT) => (DAVOI, 104),
        (Id::DavoiReport, 3, nm::PAPAL_CHAMBERS) if !before.completed(Id::DavoiReport) => {
            (NORTHERN, 695)
        }
        _ => return None,
    };
    (after != before).then_some(cue(zone, event, [0; 8]))
}

/// re779: a step of 2-3 to 5-2 carried out (`before` and `after` the
/// transition, `actor` the NPC examined, traded with or defeated), on the
/// engine's route (`nation_mission::{journey, rank_three, crystal_spring,
/// appointment, magicite, feiyin, shadow_lord}`), else the rank-2 steps
/// ([`rank_two`]). Each names the owned event of the retail beat it
/// stands for; a transition retail has no event for names none.
///
/// - 2-3, both orders: Halver's Letter to the Consuls 233/505; the first
///   consul, Savae E Paleade 237/204 (Bastok first) or Mourices 241/448
///   (Windurst first). Bastok leg: Pius 237/355, Grohm's pickaxes 237/423
///   (first leg) or 426 (second), the Mythril Sand 237/205, the second
///   leg's Savae 237/206 and the Kindred Report 237/207. Windurst leg:
///   Kupipi's Shield Offering 242/238, Uu Zhoumo 145/42, the Parana
///   Shields 241/457, the second leg's Mourices 241/462, Kupipi's Dark Key
///   242/242 and the Kindred Report 241/467. Halver's rank 3 233/507.
/// - 3-1: Prince Trion's briefing 233/553, Quemaricond 149/117, the report
///   233/554; repeat: Zantaviat 149/102 and 105.
/// - 3-2: Halver (retail: the chateau's entry scene) 233/555, the gardener
///   Chalvatot 233/556.
/// - 3-3: Halver 233/508, the Great Hall door 233/537, Nelcabrit 243/42,
///   the basement door 184/0 (Ambassador Jima freed), the embassy 243/39.
/// - 4-1: Nelcabrit's offer 243/45, the embassy door 243/130 (the
///   Archducal Audience Permit), the audience 243/128, Aldo 245/152, the
///   three magicites (re781: each altar's own flashback, as LandSandBoat's
///   San d'Oria 4-1 plays them: Monastic Cavern 150/0, Qulun Dome 148/0,
///   the Altar Room 152/44, the last with Lion's ending; re779 played the
///   pickup scenes 150/1 and 152/42), the archduke's report 243/60 and
///   Nelcabrit's rank 5 243/36.
/// - re781: 3-1's briefing and report name the Royal Knights' Davoi report
///   (parameter 1).
/// - 5-1: Halver's New Fei'Yin Seal 233/533, Zeid and Lion at Fei'Yin
///   204/1, Halver's report 233/534.
/// - 5-2: Halver 233/546, Prince Trion 233/547, the Throne Room door
///   165/6, the Shadow Lord's defeat 165/7, Halver's rank 6 233/548 and
///   the Great Hall epilogue 233/61.
pub fn step(before: Progress, after: Progress, actor: u32) -> Option<Cue> {
    use crate::nation_mission::{
        appointment as ap, crystal_spring as cs, feiyin as fy, journey as j, magicite as mg,
        rank_three as r3, shadow_lord as sl, ZANTAVIAT,
    };
    if after == before {
        return None;
    }
    let (s0, s1) = (before.stage(), after.stage());
    let done = |m| after.active().is_none() && after.completed(m);
    let at = |zone, event| Some(cue(zone, event, [0; 8]));
    let Some(mission) = before.active() else {
        // 4-1 is accepted from Nelcabrit; 5-2's epilogue follows it.
        return if after.active() == Some(Id::Magicite) && actor == ap::NELCABRIT {
            at(RULUDE, 45)
        } else if !before.shadow_epilogue_seen()
            && after.shadow_epilogue_seen()
            && sl::GREAT_HALL.contains(&actor)
        {
            at(CHATEAU, 61)
        } else {
            None
        };
    };
    match mission {
        Id::JourneyAbroad => {
            let route = after.journey_route();
            match (s0, s1, route, actor) {
                (0, 1, _, j::HALVER) => at(CHATEAU, 505),
                (1, 2, 1, j::SAVAE) => at(METALWORKS, 204),
                (1, 2, 2, j::MOURICES) => at(WOODS, 448),
                (2, 3, 1, j::PIUS) | (8, 9, 2, j::PIUS) => at(METALWORKS, 355),
                (3, 4, 1, j::GROHM) => at(METALWORKS, 423),
                (4, 7, 1, j::SAVAE) => at(METALWORKS, 205),
                (7, 8, 1, j::MOURICES) => at(WOODS, 462),
                (8, 10, 1, j::KUPIPI) => at(TOWER, 242),
                (14, 15, 1, j::MOURICES) => at(WOODS, 467),
                (2, 3, 2, j::KUPIPI) => at(TOWER, 238),
                (3, 4, 2, j::UU_ZHOUMO) => at(GIDDEUS, 42),
                (4, 7, 2, j::MOURICES) => at(WOODS, 457),
                (7, 8, 2, j::SAVAE) => at(METALWORKS, 206),
                (9, 10, 2, j::GROHM) => at(METALWORKS, 426),
                (14, 15, 2, j::SAVAE) => at(METALWORKS, 207),
                (15, _, _, j::HALVER) if done(Id::JourneyAbroad) => at(CHATEAU, 507),
                _ => None,
            }
        }
        Id::InfiltrateDavoi if !before.completed(Id::InfiltrateDavoi) => match (s0, s1, actor) {
            (0, 1, r3::PRINCE_DOOR) => Some(cue(CHATEAU, 553, DAVOI_REPORT_PARAMS)),
            (1, 2, r3::QUEMARICOND) => at(DAVOI, 117),
            (2, _, r3::PRINCE_DOOR) if done(Id::InfiltrateDavoi) => {
                Some(cue(CHATEAU, 554, DAVOI_REPORT_PARAMS))
            }
            _ => None,
        },
        Id::InfiltrateDavoi => match (s0, s1, actor) {
            (0, 1, ZANTAVIAT) => at(DAVOI, 102),
            (8, 9, ZANTAVIAT) => at(DAVOI, 105),
            _ => None,
        },
        Id::CrystalSpring => match (s0, s1, actor) {
            (1, 2, j::HALVER) => at(CHATEAU, 555),
            (2, _, cs::CHALVATOT) if done(Id::CrystalSpring) => at(CHATEAU, 556),
            _ => None,
        },
        Id::AppointmentToJeuno => match (s0, s1, actor) {
            (0, 1, j::HALVER) => at(CHATEAU, 508),
            (1, 2, ap::GREAT_HALL) => at(CHATEAU, 537),
            (2, 3, ap::NELCABRIT) => at(RULUDE, 42),
            // The key exchange alone (no stage change) names nothing.
            (3, 4, ap::BASEMENT_DOOR) => at(LOWER_DELKFUTT, 0),
            (4, _, ap::EMBASSY) if done(Id::AppointmentToJeuno) => at(RULUDE, 39),
            _ => None,
        },
        Id::Magicite => {
            let found = after.collected_magicites() & !before.collected_magicites();
            match (s0, s1, actor) {
                (0, 1, ap::EMBASSY) => at(RULUDE, 130),
                (1, 2, mg::AUDIENCE) => at(RULUDE, 128),
                (2, 3, mg::ALDO) => Some(cue(LOWER_JEUNO, 152, ALDO_PARAMS)),
                (3, 4, mg::AUDIENCE) => Some(cue(
                    RULUDE,
                    60,
                    [i32::from(before.has_airship_pass()), 0, 0, 0, 0, 0, 0, 0],
                )),
                (4, _, ap::NELCABRIT) if done(Id::Magicite) => at(RULUDE, 36),
                // `magicite::MAGICITES`: Monastic Cavern, Qulun Dome, the
                // Altar Room. re781: each altar's own flashback (San
                // d'Oria's Francmage 150/0, Bastok's Raogrimm 148/0,
                // Windurst's Star Sibyl 152/44), with Lion's ending when it
                // is the last of the three.
                (3, 3, _) => {
                    let last = after.collected_magicites() == 7;
                    match found {
                        1 => Some(cue(MONASTIC, 0, monastic(last))),
                        2 => Some(cue(QULUN, 0, qulun(last))),
                        4 => Some(cue(ALTAR, 44, altar(last))),
                        _ => None,
                    }
                }
                _ => None,
            }
        }
        Id::RuinsOfFeiYin => match (s0, s1, actor) {
            (0, 1, j::HALVER) => at(CHATEAU, 533),
            (1, 2, fy::ZEID) => at(FEIYIN, 1),
            (4, _, j::HALVER) if done(Id::RuinsOfFeiYin) => at(CHATEAU, 534),
            _ => None,
        },
        Id::ShadowLord => match (s0, s1, actor) {
            (0, 1, j::HALVER) => at(CHATEAU, 546),
            (1, 2, r3::PRINCE_DOOR) => at(CHATEAU, 547),
            (2, 3, sl::ENTRANCE) => at(THRONE, 6),
            (4, 5, sl::SECOND) => at(THRONE, 7),
            (5, _, j::HALVER) if done(Id::ShadowLord) => at(CHATEAU, 548),
            _ => None,
        },
        _ => rank_two(before, after, actor),
    }
}

/// re781: the magicite flashbacks' parameters (LandSandBoat's San d'Oria
/// 4-1: Monastic Cavern 0 with all eight set to 1 for the last magicite,
/// Qulun Dome 0 with 0/1 then 46, 47, the Altar Room 44 with 3 in parameter
/// 1 for the last). LandSandBoat also sends the zone number in parameter 0
/// of 150/0 and 152/44; the scripts do not read it (headless runs with and
/// without it execute the same instructions), so it is left 0 and 152/44
/// keeps the parameters it is certified with.
const fn monastic(last: bool) -> [i32; 8] {
    if last {
        [1; 8]
    } else {
        [0; 8]
    }
}
const fn qulun(last: bool) -> [i32; 8] {
    [last as i32, 46, 47, 0, 0, 0, 0, 0]
}
const fn altar(last: bool) -> [i32; 8] {
    [0, if last { 3 } else { 0 }, 0, 0, 0, 0, 0, 0]
}

/// Aldo's 245/152 with the parameters Bastok's 4-1 sends (the scene is
/// certified in v105 that way; the Silver Bell is handed over either way).
const ALDO_PARAMS: [i32; 8] = [0; 8];

/// 2-1: Ruillont takes back his sword (193/2).
pub fn sword_returned() -> Cue {
    cue(ORDELLE, 2, [0; 8])
}

/// Every owned event this table can play (zone, event, parameters), for the
/// events census and the headless checks.
pub fn scenes() -> Vec<(u16, u16, [i32; 8])> {
    let mut out = Vec::new();
    let fresh = Progress::default();
    let mut push = |c: Cue| {
        if !out.iter().any(|(z, e, _)| (*z, *e) == (c.zone, c.event)) {
            out.push((c.zone, c.event, c.params));
        }
    };
    for mission in [
        Id::SmashTheOrcishScouts,
        Id::BatHunt,
        Id::SaveTheChildren,
        Id::RescueDrill,
        Id::DavoiReport,
    ] {
        push(offer(fresh, mission).expect("served"));
        push(completion(mission).expect("served"));
    }
    push(cue(SOUTHERN, 1021, [0; 8]));
    push(cue(SOUTHERN, 1022, [0; 8]));
    // re779: 2-3 to 5-2 (the list 1009 is already in; its later options
    // run with the first mission's parameters in the census).
    for event in [1012, 1013, 1029, 1030, 1031] {
        push(cue(SOUTHERN, event, [0; 8]));
    }
    for (zone, event, params) in RANK_THREE_TO_SIX.iter().chain(later::SCENES) {
        push(cue(*zone, *event, *params));
    }
    for kind in [
        Investigation::Tombstone,
        Investigation::Arnau,
        Investigation::HutDoor,
    ] {
        push(investigation(kind));
    }
    // The first visits' scenes of Heavens Tower and Davoi.
    push(cue(TOWER, 42, [0; 8]));
    push(cue(DAVOI, 116, [0; 8]));
    for (zone, event) in [
        (LA_THEINE, 110),
        (LA_THEINE, 101),
        (LA_THEINE, 102),
        (LA_THEINE, 108),
        (ORDELLE, 1),
        (LA_THEINE, 112),
        (LA_THEINE, 113),
        (LA_THEINE, 114),
        (ORDELLE, 2),
        (LA_THEINE, 115),
        (DAVOI, 100),
        (DAVOI, 104),
        (NORTHERN, 695),
    ] {
        push(cue(zone, event, [0; 8]));
    }
    // The same of the other two gate guards.
    for (zone, event, params) in out.clone() {
        for guard in [
            crate::nation_mission::AMBROTIEN,
            crate::nation_mission::GRILAU,
        ] {
            let c = said_by(cue(zone, event, params), guard);
            if !out.iter().any(|(z, e, _)| (*z, *e) == (c.zone, c.event)) {
                out.push((c.zone, c.event, c.params));
            }
        }
    }
    out
}

/// re779: the field events [`step`] names (zone, event, parameters).
const RANK_THREE_TO_SIX: &[(u16, u16, [i32; 8])] = &[
    (CHATEAU, 505, [0; 8]),
    (METALWORKS, 204, [0; 8]),
    (WOODS, 448, [0; 8]),
    (METALWORKS, 355, [0; 8]),
    (METALWORKS, 423, [0; 8]),
    (METALWORKS, 205, [0; 8]),
    (WOODS, 462, [0; 8]),
    (TOWER, 242, [0; 8]),
    (WOODS, 467, [0; 8]),
    (TOWER, 238, [0; 8]),
    (GIDDEUS, 42, [0; 8]),
    (WOODS, 457, [0; 8]),
    (METALWORKS, 206, [0; 8]),
    (METALWORKS, 426, [0; 8]),
    (METALWORKS, 207, [0; 8]),
    (CHATEAU, 507, [0; 8]),
    (CHATEAU, 553, DAVOI_REPORT_PARAMS),
    (DAVOI, 117, [0; 8]),
    (CHATEAU, 554, DAVOI_REPORT_PARAMS),
    (DAVOI, 102, [0; 8]),
    (DAVOI, 105, [0; 8]),
    (CHATEAU, 555, [0; 8]),
    (CHATEAU, 556, [0; 8]),
    (CHATEAU, 508, [0; 8]),
    (CHATEAU, 537, [0; 8]),
    (RULUDE, 42, [0; 8]),
    (LOWER_DELKFUTT, 0, [0; 8]),
    (RULUDE, 39, [0; 8]),
    (RULUDE, 45, [0; 8]),
    (RULUDE, 130, [0; 8]),
    (RULUDE, 128, [0; 8]),
    (LOWER_JEUNO, 152, ALDO_PARAMS),
    (QULUN, 0, qulun(false)),
    (MONASTIC, 0, monastic(false)),
    (ALTAR, 44, altar(true)),
    (RULUDE, 60, [0; 8]),
    (RULUDE, 36, [0; 8]),
    (CHATEAU, 533, [0; 8]),
    (FEIYIN, 1, [0; 8]),
    (CHATEAU, 534, [0; 8]),
    (CHATEAU, 546, [0; 8]),
    (CHATEAU, 547, [0; 8]),
    (THRONE, 6, [0; 8]),
    (THRONE, 7, [0; 8]),
    (CHATEAU, 548, [0; 8]),
    (CHATEAU, 61, [0; 8]),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_mission_plays_the_recruit_event_and_later_ones_the_list() {
        let fresh = Progress::default();
        let first = offer(fresh, Id::SmashTheOrcishScouts).unwrap();
        assert_eq!((first.zone, first.event), (230, 1000));
        assert_eq!(first.params[2], ORCISH_AXE);
        assert_eq!(first.outcome, Outcome::Equals(0));
        let bat = offer(fresh, Id::BatHunt).unwrap();
        assert_eq!(bat.event, 1009);
        // Only option 1 and "None." are shown.
        assert_eq!(bat.params[0] as u32, !(2 | 1 << 31));
        assert_eq!(bat.outcome, Outcome::Equals(101));
        assert!(!bat.outcome.accepts(31));
        assert_eq!(
            offer(fresh, Id::SaveTheChildren).unwrap().outcome,
            Outcome::Equals(102)
        );
        let drill = offer(fresh, Id::RescueDrill).unwrap();
        assert!(confirmed(drill, 3) && confirmed(drill, 103) && !confirmed(drill, 31));
        assert!(!confirmed(first, 2) && confirmed(first, 0));
        // re779: 2-3 accepts on 5, 3-1 on 110 (the list's own values).
        let journey = offer(fresh, Id::JourneyAbroad).unwrap();
        assert!(confirmed(journey, 5) && !confirmed(journey, 31));
        assert!(confirmed(offer(fresh, Id::InfiltrateDavoi).unwrap(), 110));
        assert_eq!(
            offer(fresh, Id::CrystalSpring).unwrap().params[2],
            CRYSTAL_BASS
        );
        assert!(offer(fresh, Id::Magicite).is_none());
    }

    /// re779: the whole engine route from 2-3 (Bastok first) to the end of
    /// 5-2, each transition naming its owned event once; steps retail has
    /// no event for (mining, battles, side quests) name none.
    #[test]
    fn rank_three_to_six_steps_name_their_owned_events() {
        use crate::currency::Wallet;
        use crate::inventory::{Bag, Item};
        use crate::nation_mission::{
            appointment as ap, crystal_spring as cs, feiyin as fy, journey as j, magicite as mg,
            rank_three as r3, shadow_lord as sl, DAVOI_SCENE, ZANTAVIAT,
        };
        // 1-1 to 2-2 complete (schema 4), rank 2, five rank points.
        let mut record = vec![0u8; crate::nation_mission::RECORD_SIZE];
        record[..8].copy_from_slice(b"FFXIMISS");
        record[8..12].copy_from_slice(&4u32.to_le_bytes());
        record[12..16].copy_from_slice(&31u32.to_le_bytes());
        record[18..20].copy_from_slice(&5u16.to_le_bytes());
        let mut p = Progress::decode(&record).unwrap();
        let mut bag = Bag::default();
        let mut wallet = Wallet::default().prepare();
        let mut seen = Vec::new();
        macro_rules! go {
            ($actor:expr, $change:expr) => {{
                let before = p;
                assert!($change, "step with {:#010x}", $actor);
                seen.push(step(before, p, $actor).map(|c| (c.zone, c.event)));
            }};
        }
        let offered = |p: Progress, m| offer(p, m).map(|c| (c.event, c.outcome));
        assert_eq!(
            offered(p, Id::JourneyAbroad),
            Some((1009, Outcome::Equals(105)))
        );
        assert!(p.accept(Id::JourneyAbroad));
        go!(j::HALVER, p.visit_journey(j::CHATEAU, j::HALVER, &mut bag));
        go!(j::SAVAE, p.visit_journey(j::METALWORKS, j::SAVAE, &mut bag));
        go!(j::PIUS, p.visit_journey(j::METALWORKS, j::PIUS, &mut bag));
        go!(j::GROHM, p.visit_journey(j::METALWORKS, j::GROHM, &mut bag));
        go!(
            j::SEAM,
            p.trade_journey(j::PALBOROUGH, j::SEAM, &mut bag, &mut wallet)
        );
        go!(
            j::LID,
            p.trade_journey(j::PALBOROUGH, j::LID, &mut bag, &mut wallet)
        );
        go!(
            j::UPPER_LEVER,
            p.visit_journey(j::PALBOROUGH, j::UPPER_LEVER, &mut bag)
        );
        go!(
            j::LOWER_LEVER,
            p.visit_journey(j::PALBOROUGH, j::LOWER_LEVER, &mut bag)
        );
        go!(
            j::SAVAE,
            p.trade_journey(j::METALWORKS, j::SAVAE, &mut bag, &mut wallet)
        );
        go!(
            j::MOURICES,
            p.visit_journey(j::WOODS, j::MOURICES, &mut bag)
        );
        go!(j::KUPIPI, p.visit_journey(j::TOWER, j::KUPIPI, &mut bag));
        go!(j::BLACK_CIRCLE, p.enter_journey_battle());
        go!(j::BLACK_ENEMIES[0], p.journey_victory(j::BLACK_ENEMIES[0]));
        go!(j::BLACK_ENEMIES[1], p.journey_victory(j::BLACK_ENEMIES[1]));
        go!(
            j::MOURICES,
            p.visit_journey(j::WOODS, j::MOURICES, &mut bag)
        );
        go!(
            j::HALVER,
            p.trade_journey(j::CHATEAU, j::HALVER, &mut bag, &mut wallet)
        );
        assert_eq!(p.rank(), 3);
        // 3-1, first time; the guard reminds before Trion's briefing.
        assert!(p.accept(Id::InfiltrateDavoi));
        assert_eq!(reminder(p).map(|c| c.event), Some(1029));
        go!(
            r3::PRINCE_DOOR,
            p.visit_rank_three(j::CHATEAU, r3::PRINCE_DOOR).is_some()
        );
        go!(
            r3::QUEMARICOND,
            p.visit_rank_three(DAVOI_SCENE, r3::QUEMARICOND).is_some()
        );
        go!(
            r3::PRINCE_DOOR,
            p.visit_rank_three(j::CHATEAU, r3::PRINCE_DOOR).is_some()
        );
        // 3-2: the first fish at the guard, then the chateau.
        assert!(p.accept(Id::CrystalSpring));
        assert!(bag.add(Item::CrystalBass, 1));
        let before = p;
        assert_eq!(p.report(&mut bag, &mut wallet), Some(Id::CrystalSpring));
        assert_eq!(handed_in(before, p).map(|c| c.event), Some(1030));
        assert_eq!(reminder(p).map(|c| c.event), Some(1031));
        go!(j::HALVER, p.visit_crystal(j::CHATEAU, j::HALVER).is_some());
        go!(
            cs::CHALVATOT,
            p.visit_crystal(j::CHATEAU, cs::CHALVATOT).is_some()
        );
        // 3-3, with the Delkfutt key exchanged at the basement door.
        assert!(p.accept(Id::AppointmentToJeuno));
        go!(
            j::HALVER,
            p.visit_appointment(j::CHATEAU, j::HALVER, &mut wallet)
                .is_some()
        );
        go!(
            ap::GREAT_HALL,
            p.visit_appointment(j::CHATEAU, ap::GREAT_HALL, &mut wallet)
                .is_some()
        );
        go!(
            ap::NELCABRIT,
            p.visit_appointment(ap::RULUDE, ap::NELCABRIT, &mut wallet)
                .is_some()
        );
        assert!(bag.add(Item::DelkfuttKey, 1));
        go!(
            ap::BASEMENT_DOOR,
            p.exchange_delkfutt_key(ap::LOWER, ap::BASEMENT_DOOR, &mut bag)
        );
        go!(
            ap::BASEMENT_DOOR,
            p.visit_appointment(ap::LOWER, ap::BASEMENT_DOOR, &mut wallet)
                .is_some()
        );
        go!(
            ap::EMBASSY,
            p.visit_appointment(ap::RULUDE, ap::EMBASSY, &mut wallet)
                .is_some()
        );
        assert_eq!(p.rank(), 4);
        // 4-1: the access quests name nothing; the embassy offers it.
        assert!(bag.add(Item::CoeurlMeat, 1));
        for (scene, actor) in [
            (mg::UPPER_JEUNO, mg::BAUDIN),
            (mg::UPPER_JEUNO, mg::BAUDIN),
            (mg::UPPER_JEUNO, mg::PAYA),
            (mg::LOWER_JEUNO, mg::MUCKVIX),
            (mg::LOWER_JEUNO, mg::GHEBI),
            (mg::PORT_BASTOK, mg::SILVER_OWL),
            (mg::LOWER_JEUNO, mg::GHEBI),
            (ap::RULUDE, ap::NELCABRIT),
            (ap::RULUDE, ap::EMBASSY),
            (ap::RULUDE, mg::AUDIENCE),
            (mg::LOWER_JEUNO, mg::ALDO),
            (mg::LOWER_JEUNO, mg::SATTAL),
        ] {
            go!(
                actor,
                p.visit_magicite(scene, actor, &mut bag, &mut wallet)
                    .is_some()
            );
        }
        assert!(bag.add(Item::QuadavCharm, 1) && bag.add(Item::QuadavAuguryShell, 1));
        go!(
            mg::SATTAL,
            p.visit_magicite(mg::LOWER_JEUNO, mg::SATTAL, &mut bag, &mut wallet)
                .is_some()
        );
        go!(
            mg::SATTAL,
            p.visit_magicite(mg::LOWER_JEUNO, mg::SATTAL, &mut bag, &mut wallet)
                .is_some()
        );
        for (scene, actor) in mg::MAGICITES {
            go!(
                actor,
                p.visit_magicite(scene, actor, &mut bag, &mut wallet)
                    .is_some()
            );
        }
        for (scene, actor) in [(ap::RULUDE, mg::AUDIENCE), (ap::RULUDE, ap::NELCABRIT)] {
            go!(
                actor,
                p.visit_magicite(scene, actor, &mut bag, &mut wallet)
                    .is_some()
            );
        }
        assert_eq!(p.rank(), 5);
        // 5-1 and 5-2, with their battles and the epilogue.
        assert!(p.accept(Id::RuinsOfFeiYin));
        go!(j::HALVER, p.visit_feiyin(j::CHATEAU, j::HALVER).is_some());
        go!(fy::ZEID, p.visit_feiyin(fy::FEIYIN, fy::ZEID).is_some());
        go!(fy::CIRCLE, p.enter_feiyin_battle());
        go!(fy::ARCHLICH, p.feiyin_victory(fy::ARCHLICH));
        go!(j::HALVER, p.visit_feiyin(j::CHATEAU, j::HALVER).is_some());
        assert!(p.accept(Id::ShadowLord));
        go!(
            j::HALVER,
            p.visit_shadow(j::CHATEAU, j::HALVER, &mut wallet).is_some()
        );
        go!(
            r3::PRINCE_DOOR,
            p.visit_shadow(j::CHATEAU, r3::PRINCE_DOOR, &mut wallet)
                .is_some()
        );
        go!(
            sl::ENTRANCE,
            p.visit_shadow(sl::THRONE, sl::ENTRANCE, &mut wallet)
                .is_some()
        );
        go!(sl::ENTRANCE, p.enter_shadow_battle());
        go!(sl::SECOND, p.shadow_victory(sl::SECOND));
        go!(
            j::HALVER,
            p.visit_shadow(j::CHATEAU, j::HALVER, &mut wallet).is_some()
        );
        go!(
            sl::GREAT_HALL[0],
            p.visit_shadow(j::CHATEAU, sl::GREAT_HALL[0], &mut wallet)
                .is_some()
        );
        assert_eq!(p.rank(), 6);
        let named: Vec<_> = seen.iter().flatten().copied().collect();
        assert_eq!(
            named,
            [
                (233, 505),
                (237, 204),
                (237, 355),
                (237, 423),
                (237, 205),
                (241, 462),
                (242, 242),
                (241, 467),
                (233, 507),
                (233, 553),
                (149, 117),
                (233, 554),
                (233, 555),
                (233, 556),
                (233, 508),
                (233, 537),
                (243, 42),
                (184, 0),
                (243, 39),
                (243, 45),
                (243, 130),
                (243, 128),
                (245, 152),
                (150, 0),
                (148, 0),
                (152, 44),
                (243, 60),
                (243, 36),
                (233, 533),
                (204, 1),
                (233, 534),
                (233, 546),
                (233, 547),
                (165, 6),
                (165, 7),
                (233, 548),
                (233, 61),
            ]
        );
        // Every named event is one this table lists for the census.
        let listed = scenes();
        assert!(named
            .iter()
            .all(|(z, e)| listed.iter().any(|(lz, le, _)| (lz, le) == (z, e))));
        // 3-1's repeat: Zantaviat's briefing and the three codes.
        assert!(p.accept(Id::InfiltrateDavoi));
        assert_eq!(
            offered(p, Id::InfiltrateDavoi),
            Some((1009, Outcome::Equals(10)))
        );
        assert_eq!(reminder(p), None);
        let before = p;
        assert!(p.visit_rank_three(DAVOI_SCENE, ZANTAVIAT).is_some());
        assert_eq!(step(before, p, ZANTAVIAT).map(|c| c.event), Some(102));
        for code in r3::BLOCK_CODES {
            let before = p;
            assert!(p.visit_rank_three(DAVOI_SCENE, code).is_some());
            assert_eq!(step(before, p, code), None);
        }
        let before = p;
        assert!(p.visit_rank_three(DAVOI_SCENE, ZANTAVIAT).is_some());
        assert_eq!(step(before, p, ZANTAVIAT).map(|c| c.event), Some(105));
        assert_eq!(completion(Id::InfiltrateDavoi).map(|c| c.event), Some(1012));
    }

    #[test]
    fn every_scene_is_in_a_listed_zone_once() {
        let scenes = scenes();
        // Rank 1: 1000, the shared list 1009, 1020-1023, 1004, 190/4,
        // 231/693, 140/55; rank 2: 1005, 1006 and ten field events;
        // re779: five guard events and 46 field events.
        assert_eq!(RANK_THREE_TO_SIX.len(), 46);
        // re781: 37 events of 6-1..9-2.
        assert_eq!(later::SCENES.len(), 37);
        // The scenes on entering Heavens Tower and Davoi, and the three
        // briefings of the Rescue Drill before Vicorpasse's.
        let own = 22 + 2 + 3 + 5 + RANK_THREE_TO_SIX.len() + later::SCENES.len();
        // Every gate guard event again, as Ambrotien and as Grilau play it.
        let guards = scenes
            .iter()
            .filter(|(zone, event, _)| *zone == NORTHERN && (1000..1045).contains(event))
            .count();
        assert_eq!(guards, 18);
        assert_eq!(scenes.len(), own + 2 * guards);
        let once: std::collections::BTreeSet<_> = scenes.iter().map(|s| (s.0, s.1)).collect();
        assert_eq!(once.len(), scenes.len());
        for (zone, _, _) in &scenes {
            assert!(ZONES.contains(zone), "zone {zone}");
        }
    }

    /// re781: the key items and the magicite flashbacks' parameters; the
    /// 6-1..9-2 offers.
    #[test]
    fn events_name_key_items_and_flashbacks_take_their_parameters() {
        let listed = |z, e| {
            scenes()
                .into_iter()
                .find(|s| (s.0, s.1) == (z, e))
                .unwrap()
                .2
        };
        assert_eq!(listed(233, 553)[1], ROYAL_KNIGHTS_DAVOI_REPORT);
        assert_eq!(listed(233, 554)[1], ROYAL_KNIGHTS_DAVOI_REPORT);
        // 152/44 keeps the parameters it is certified with.
        assert_eq!(listed(152, 44), [0, 3, 0, 0, 0, 0, 0, 0]);
        assert_eq!(listed(148, 0), [0, 46, 47, 0, 0, 0, 0, 0]);
        assert_eq!(monastic(true), [1; 8]);
        assert_eq!(qulun(true)[0], 1);
        assert_eq!(altar(false), [0; 8]);
        for key in [
            ROYAL_KNIGHTS_DAVOI_REPORT,
            DREAMROSE,
            BOOK,
            CRYSTAL_DOWSER,
            DROPS_OF_AMNIO,
        ] {
            assert!(MESSAGE_KEY_ITEMS.contains(&(key as u32)));
        }
        let leaute = later::offer(Offered::Royal(royal::Mission::LeautesLastWishes)).unwrap();
        assert_eq!((leaute.zone, leaute.event), (230, 1009));
        assert_eq!(leaute.params[0] as u32, !(1 << 16 | 1 << 31));
        assert!(confirmed(leaute, 16) && confirmed(leaute, 116) && !confirmed(leaute, 31));
        let heir = later::offer(Offered::Finale(finale::Mission::HeirToTheLight)).unwrap();
        assert!(confirmed(heir, 23) && !confirmed(heir, 22));
        assert_eq!(later::offer(Offered::Nation(Id::BatHunt)), None);
    }
}
