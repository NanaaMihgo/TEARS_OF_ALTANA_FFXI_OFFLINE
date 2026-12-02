//! re871: Seekers of Adoulin 3-1-2 to 3-3-5 (LandSandBoat's mission
//! scripts read as a behaviour reference, no code copied; the actors,
//! events, parameters and rewards are its data, `content/lsb/
//! story-steps.tsv`; every event is in the owned banks and plays headless).
//!
//! - **3-1-2 A Curse from the Past** (Eastern and Western Adoulin): Ploh
//!   Trishbahk 1519 (his word given; 1520 again), Rigobertine 1521 (the
//!   Eternal Flame, status 1; 1522 again), Behsa Alehgo 1523 while the
//!   flame is held; at status 1 Fontis Xanira and the Sunrise Beacon (Western
//!   Adoulin) give the Vial of Untainted Holy Water and the Piece of a Stone
//!   Wall (no event: LandSandBoat's `mission:keyItem`), the second of the
//!   two making status 2; Ploh 1524 then; Erminold 1525 completes it (the
//!   Weather Vane Wings).
//! - **3-1-3 The Purgation**: Eastern Adoulin's trigger area 1 plays 1510
//!   and completes it (the four key items taken back; 3-1-4's `Timer` the
//!   next day); Erminold 1526.
//! - **3-1-4 The Key**: Levil 131 once the `Timer` is reached.
//! - **3-2-0 The Princess's Dilemma**: The Celennia Memorial Library's
//!   zone-in 2, a conversation its server answers by event updates
//!   (`crate::event_updates`); its answer 2 (read back) completes it.
//! - **3-2-1 Dark Clouds Ahead**: Levil 132 (3-2-2's `Timer`).
//! - **3-2-2 The Smallest of Favors**: Ceizak Battlegrounds' zone-in from
//!   Western Adoulin once the `Timer` is reached: 20.
//! - **3-3-0 Summoned by Spirits**: the library's zone-in 3.
//! - **3-3-1 Evil Entities**: Elmric (Ceizak Battlegrounds) 23; 24 after.
//! - **3-3-2 Adoulin Calling**: Eastern Adoulin's Door: Boarding House 1511.
//! - **3-3-3 The Disappearance of Nyline**: the door's 1512 once; Foret de
//!   Hennetiel's trigger area 1 (the Ergon Locus, a cylinder of 17.69 m)
//!   plays 517.
//! - **3-3-4 Shared Consciousness**: the door's 1513 (1,000 EXP, 1,000
//!   bayld, the title Sunshine Cadet; 3-3-5's `Timer`).
//! - **3-3-5 Clear Skies**: Levil 133 once the `Timer` is reached (100
//!   bayld). Levil's reminders: 138 (3-1-2, 3-1-3), 140, 141, 142.
//! - **3-4-0 The Man in Black** onward: `super::chapter_three_late`
//!   (re907: Masad's dice game, 134, dealt by `super::boom_or_bust`).
//!
//! The state rides in `.extras`' further story entry
//! ([`Record::further_story`]): the mission, status, the flags below and
//! the `Timer` day. Older builds keep 3-1-2 at status 0.
use super::*;

/// LandSandBoat's `xi.mission.id.soa`.
pub const THE_PURGATION: u8 = 40;
pub const THE_KEY: u8 = 41;
pub const THE_PRINCESSS_DILEMMA: u8 = 42;
pub const DARK_CLOUDS_AHEAD: u8 = 43;
pub const THE_SMALLEST_OF_FAVORS: u8 = 44;
pub const SUMMONED_BY_SPIRITS: u8 = 45;
pub const EVIL_ENTITIES: u8 = 46;
pub const ADOULIN_CALLING: u8 = 47;
pub const THE_DISAPPEARANCE_OF_NYLINE: u8 = 48;
pub const SHARED_CONSCIOUSNESS: u8 = 49;
pub const CLEAR_SKIES: u8 = 50;
pub const THE_MAN_IN_BLACK: u8 = 51;
/// The missions whose `Timer` the record keeps (set as the one before
/// completes).
pub const TIMED: [u8; 3] = [THE_KEY, THE_SMALLEST_OF_FAVORS, CLEAR_SKIES];

/// The actors (each zone's own owned row; Adoulin's tables run one below
/// LandSandBoat's ids).
pub const ERMINOLD: u32 = 0x0110_10e4;
pub const RIGOBERTINE: u32 = 0x0110_10f1;
pub const BEHSA_ALEHGO: u32 = 0x0110_10f3;
pub const BOARDING_HOUSE: u32 = 0x0110_108b;
pub const FONTIS_XANIRA: u32 = 0x0110_00a8;
pub const SUNRISE_BEACON: u32 = 0x0110_00a9;
pub const ELMRIC: u32 = 0x0110_521b;
pub const FORET_DE_HENNETIEL: u16 = crate::landscapes::FORET_DE_HENNETIEL;

/// The owned events.
pub const PLOH_CURSE: u16 = 1519;
pub const PLOH_CURSE_AGAIN: u16 = 1520;
pub const RIGOBERTINE_FLAME: u16 = 1521;
pub const RIGOBERTINE_AGAIN: u16 = 1522;
pub const BEHSA_FLAME: u16 = 1523;
pub const PLOH_CURSE_DONE: u16 = 1524;
pub const ERMINOLD_CURSE: u16 = 1525;
pub const ERMINOLD_PURGATION: u16 = 1526;
pub const PURGATION_EVENT: u16 = 1510;
pub const LEVIL_KEY: u16 = 131;
pub const LEVIL_DILEMMA: u16 = 140;
pub const LIBRARY_DILEMMA: u16 = 2;
/// The Princess's Dilemma's answer that completes it.
pub const DILEMMA_ANSWER: i32 = 2;
pub const LEVIL_CLOUDS: u16 = 132;
pub const CEIZAK_FAVORS: u16 = 20;
pub const LEVIL_SPIRITS: u16 = 141;
pub const LIBRARY_SPIRITS: u16 = 3;
pub const ELMRIC_ENTITIES: u16 = 23;
pub const ELMRIC_AGAIN: u16 = 24;
pub const DOOR_CALLING: u16 = 1511;
pub const DOOR_NYLINE: u16 = 1512;
pub const FORET_NYLINE: u16 = 517;
pub const DOOR_SHARED: u16 = 1513;
pub const LEVIL_SKIES: u16 = 133;
pub const LEVIL_MAN_IN_BLACK: u16 = 142;

/// Foret de Hennetiel's trigger area 1 (LandSandBoat's
/// `registerCylindricalTriggerArea(1, 529.946, 157.579, 17.69)`: x, z,
/// radius).
pub const FORET_AREA: (f32, f32, f32) = (529.946, 157.579, 17.69);
/// 3-3-4's and 3-3-5's rewards (LandSandBoat's `mission.reward`).
pub const SHARED_EXP: u32 = 1_000;
pub const SHARED_BAYLD: u32 = 1_000;
pub const SKIES_BAYLD: u32 = 100;
pub const SHARED_EXP_LINE: &str = "Shared Consciousness: you gain experience points.";

/// The key items (LandSandBoat's `xi.keyItem` names).
pub const ETERNAL_FLAME: &str = "Eternal Flame";
pub const HOLY_WATER: &str = "Vial of Untainted Holy Water";
pub const STONE_WALL: &str = "Piece of a Stone Wall";
pub const WEATHER_VANE_WINGS: &str = "Weather Vane Wings";
const GOT_FLAME: &str = "Obtained key item: Eternal Flame.";
const GOT_WATER: &str = "Obtained key item: Vial of Untainted Holy Water.";
const GOT_STONE: &str = "Obtained key item: Piece of a Stone Wall.";
const GOT_WINGS: &str = "Obtained key item: Weather Vane Wings.";

/// The flags (`Record::xflags4`): Ploh Trishbahk's word given (3-1-2's
/// `Option`), the vial and the stone held (3-1-2), the door's 1512 seen
/// (3-3-3's `Option`).
const PLOH_TOLD: u8 = 1;
const WATER: u8 = 2;
const STONE: u8 = 4;
const DOOR_SEEN: u8 = 8;
const FLAGS: u8 = PLOH_TOLD | WATER | STONE | DOOR_SEEN;
/// Both relics (3-1-2 at status 2; a verification seed).
pub(super) const RELICS: u8 = WATER | STONE;

/// ENGINE text: the pages of the frontier actors off their steps.
pub mod text {
    pub const FONTIS: &str = "The fountain's waters sparkle.";
    pub const BEACON: &str = "The beacon stands silent.";
    pub const DOOR: &str = "The door is locked.";
}

fn order(m: u8) -> Option<usize> {
    MISSIONS.iter().position(|x| *x == m)
}

impl Record {
    /// 3-1-2's and 3-1-3's key items held.
    pub fn chapter_three_key_items(self) -> Vec<&'static str> {
        let mut out = Vec::new();
        match self.mission {
            A_CURSE_FROM_THE_PAST => {
                if self.status >= 1 {
                    out.push(ETERNAL_FLAME);
                }
                if self.xflags4 & WATER != 0 {
                    out.push(HOLY_WATER);
                }
                if self.xflags4 & STONE != 0 {
                    out.push(STONE_WALL);
                }
            }
            THE_PURGATION => {
                out.extend([ETERNAL_FLAME, HOLY_WATER, STONE_WALL, WEATHER_VANE_WINGS]);
            }
            _ => {}
        }
        out
    }
    /// Ploh Trishbahk on 3-1-2: 1519 (his word given), 1520 again, 1524
    /// at status 2.
    pub(super) fn ploh_chapter_three(&mut self) -> Option<Step> {
        if self.mission != A_CURSE_FROM_THE_PAST {
            return None;
        }
        if self.status == 2 {
            return Some(Step::play(PLOH_CURSE_DONE));
        }
        if self.xflags4 & PLOH_TOLD == 0 {
            self.xflags4 |= PLOH_TOLD;
            return Some(Step::play(PLOH_CURSE));
        }
        Some(Step::play(PLOH_CURSE_AGAIN))
    }
    /// Rigobertine on 3-1-2: 1521 hands over the Eternal Flame (status
    /// 1); 1522 once it is held.
    pub fn rigobertine(&mut self, log: &mut Vec<Event>) -> Option<Step> {
        if self.mission != A_CURSE_FROM_THE_PAST {
            return None;
        }
        if self.status == 0 {
            self.status = 1;
            log.push(Event::Note(GOT_FLAME));
            return Some(Step::play(RIGOBERTINE_FLAME));
        }
        Some(Step::play(RIGOBERTINE_AGAIN))
    }
    /// Behsa Alehgo on 3-1-2 while the flame is held: 1523.
    pub fn behsa_alehgo(self) -> Option<Step> {
        (self.mission == A_CURSE_FROM_THE_PAST && self.status >= 1).then(|| Step::play(BEHSA_FLAME))
    }
    /// Fontis Xanira (`water`) or the Sunrise Beacon on 3-1-2 at status 1:
    /// its key item, and status 2 once the other is held too. The line,
    /// or `None` (its own page).
    pub fn frontier_relic(&mut self, water: bool, log: &mut Vec<Event>) -> Option<&'static str> {
        let (mine, other, line) = if water {
            (WATER, STONE, GOT_WATER)
        } else {
            (STONE, WATER, GOT_STONE)
        };
        if self.mission != A_CURSE_FROM_THE_PAST || self.status != 1 || self.xflags4 & mine != 0 {
            return None;
        }
        self.xflags4 |= mine;
        if self.xflags4 & other != 0 {
            self.status = 2;
        }
        log.push(Event::Note(line));
        Some(line)
    }
    /// Erminold: 3-1-2 at status 2 plays 1525 and completes it (the
    /// Weather Vane Wings); 3-1-3's 1526.
    pub fn erminold(&mut self, log: &mut Vec<Event>) -> Option<Step> {
        match (self.mission, self.status) {
            (A_CURSE_FROM_THE_PAST, 2) => {
                self.xflags4 = 0;
                self.complete(THE_PURGATION, log);
                log.push(Event::Note(GOT_WINGS));
                Some(Step::play(ERMINOLD_CURSE))
            }
            (THE_PURGATION, _) => Some(Step::play(ERMINOLD_PURGATION)),
            _ => None,
        }
    }
    /// Eastern Adoulin's trigger area 1 on 3-1-3: 1510 completes it, the
    /// four key items taken back, and sets 3-1-4's `Timer`.
    pub fn purgation_area(&mut self, today: u32, log: &mut Vec<Event>) -> Option<Step> {
        if self.mission != THE_PURGATION {
            return None;
        }
        self.complete(THE_KEY, log);
        self.set_mission_day(today);
        Some(Step::play(PURGATION_EVENT))
    }
    /// Levil from 3-1-2 to 3-4-0.
    pub(super) fn levil_chapter_three(&mut self, today: u32, log: &mut Vec<Event>) -> Option<Step> {
        match self.mission {
            A_CURSE_FROM_THE_PAST | THE_PURGATION => Some(Step::play(LEVIL_EXORCIST)),
            THE_KEY if self.mission_day_reached(today) => {
                self.mday = 0;
                self.complete(THE_PRINCESSS_DILEMMA, log);
                Some(Step::play(LEVIL_KEY))
            }
            THE_KEY => Some(Step::play(LEVIL_EXORCIST)),
            THE_PRINCESSS_DILEMMA => Some(Step::play(LEVIL_DILEMMA)),
            DARK_CLOUDS_AHEAD => {
                self.complete(THE_SMALLEST_OF_FAVORS, log);
                self.set_mission_day(today);
                Some(Step::play(LEVIL_CLOUDS))
            }
            THE_SMALLEST_OF_FAVORS
            | SUMMONED_BY_SPIRITS
            | EVIL_ENTITIES
            | ADOULIN_CALLING
            | THE_DISAPPEARANCE_OF_NYLINE
            | SHARED_CONSCIOUSNESS => Some(Step::play(LEVIL_SPIRITS)),
            CLEAR_SKIES if self.mission_day_reached(today) => {
                self.mday = 0;
                self.complete(THE_MAN_IN_BLACK, log);
                self.bayld = self.bayld.saturating_add(SKIES_BAYLD);
                log.push(Event::Bayld(SKIES_BAYLD));
                Some(Step::play(LEVIL_SKIES))
            }
            CLEAR_SKIES => Some(Step::play(LEVIL_SPIRITS)),
            THE_MAN_IN_BLACK => Some(Step::play(LEVIL_MAN_IN_BLACK)),
            // re907: 3-4-1 to 3-6-0.
            _ => self.levil_late(log).or_else(|| self.levil_four(today, log)),
        }
    }
    /// The zone-ins: The Celennia Memorial Library's 2 (3-2-0; its answer
    /// 2, read back, completes it) and 3 (3-3-0), Ceizak Battlegrounds' 20
    /// (3-2-2, from Western Adoulin once its `Timer` is reached).
    pub(super) fn arrive_chapter_three(
        &mut self,
        zone: u16,
        from: Option<u16>,
        today: u32,
        log: &mut Vec<Event>,
    ) -> Option<Step> {
        match (self.mission, zone) {
            (THE_PRINCESSS_DILEMMA, CELENNIA_MEMORIAL_LIBRARY) => {
                let otherwise = *self;
                self.complete(DARK_CLOUDS_AHEAD, log);
                Some(Step {
                    otherwise: Some(otherwise),
                    keeps: Some(DILEMMA_ANSWER),
                    ..Step::play(LIBRARY_DILEMMA)
                })
            }
            (SUMMONED_BY_SPIRITS, CELENNIA_MEMORIAL_LIBRARY) => {
                self.complete(EVIL_ENTITIES, log);
                Some(Step::play(LIBRARY_SPIRITS))
            }
            (THE_SMALLEST_OF_FAVORS, CEIZAK_BATTLEGROUNDS)
                if from == Some(WESTERN_ADOULIN) && self.mission_day_reached(today) =>
            {
                self.mday = 0;
                self.complete(SUMMONED_BY_SPIRITS, log);
                Some(Step::play(CEIZAK_FAVORS))
            }
            // re907: 3-4-3's library zone-in 4.
            _ => self
                .arrive_late(zone, log)
                .or_else(|| self.arrive_four(zone, log)),
        }
    }
    /// Elmric in Ceizak Battlegrounds: 23 completes 3-3-1; 24 on 3-3-2.
    pub fn elmric(&mut self, log: &mut Vec<Event>) -> Option<Step> {
        match self.mission {
            EVIL_ENTITIES => {
                self.complete(ADOULIN_CALLING, log);
                Some(Step::play(ELMRIC_ENTITIES))
            }
            ADOULIN_CALLING => Some(Step::play(ELMRIC_AGAIN)),
            _ => None,
        }
    }
    /// Eastern Adoulin's Door: Boarding House: 1511 completes 3-3-2; 1512
    /// once on 3-3-3; 1513 completes 3-3-4 (its rewards: [`Step::exp`],
    /// the bayld here, the title by `crate::titles`) and sets 3-3-5's
    /// `Timer`.
    pub fn boarding_house(&mut self, today: u32, log: &mut Vec<Event>) -> Option<Step> {
        match self.mission {
            ADOULIN_CALLING => {
                self.complete(THE_DISAPPEARANCE_OF_NYLINE, log);
                Some(Step::play(DOOR_CALLING))
            }
            THE_DISAPPEARANCE_OF_NYLINE if self.xflags4 & DOOR_SEEN == 0 => {
                self.xflags4 |= DOOR_SEEN;
                Some(Step::play(DOOR_NYLINE))
            }
            SHARED_CONSCIOUSNESS => {
                self.complete(CLEAR_SKIES, log);
                self.set_mission_day(today);
                self.bayld = self.bayld.saturating_add(SHARED_BAYLD);
                log.push(Event::Bayld(SHARED_BAYLD));
                Some(Step {
                    exp: SHARED_EXP,
                    exp_line: Some(SHARED_EXP_LINE),
                    ..Step::play(DOOR_SHARED)
                })
            }
            _ => None,
        }
    }
    /// Foret de Hennetiel's trigger area 1 on 3-3-3: 517 completes it.
    pub fn foret_area(&mut self, log: &mut Vec<Event>) -> Option<Step> {
        if self.mission != THE_DISAPPEARANCE_OF_NYLINE {
            return None;
        }
        self.xflags4 = 0;
        self.complete(SHARED_CONSCIOUSNESS, log);
        Some(Step::play(FORET_NYLINE))
    }
    /// `.extras`' further story entry (`world_host::extras`): the mission,
    /// its status, the chapter-3 flags and the `Timer` day, when past what
    /// v124/v125 read in the later-story entry's deeper bytes (a mission
    /// past 3-1-2, or 3-1-2 past status 0 or with a flag).
    pub fn further_story(self) -> Option<[u8; 5]> {
        // re907: past what v127-v133 read here, 3-4-0 at status 0 (the
        // rest in `.extras`' furthest story entry, [`Record::furthest_story`]).
        if self.furthest_story().is_some() {
            return Some([super::chapter_three_late::LAST_FURTHER, 0, 0, 0, 0]);
        }
        let past = order(self.mission) > order(LAST_DEEPER)
            || (self.mission == LAST_DEEPER && (self.status > 0 || self.xflags4 != 0));
        let d = if TIMED.contains(&self.mission) {
            self.mday
        } else {
            0
        }
        .to_le_bytes();
        past.then_some([self.mission, self.status, self.xflags4, d[0], d[1]])
    }
    /// The record with its further story applied: only onto 3-1-2 at
    /// status 0 without a flag or `Timer` (as the deeper bytes hold a later
    /// state) and only when valid; else unchanged.
    pub fn with_further_story(self, b: [u8; 5]) -> Self {
        if self.mission != LAST_DEEPER || self.status != 0 || self.xflags4 != 0 || self.mday != 0 {
            return self;
        }
        let r = Self {
            mission: b[0],
            status: b[1],
            xflags4: b[2],
            mday: u16::from_le_bytes([b[3], b[4]]),
            ..self
        };
        if r.further_story().is_some() && r.validate().is_ok() {
            r
        } else {
            self
        }
    }
    /// The chapter-3 flags' rules.
    pub(super) fn validate_chapter_three(self) -> Result<(), String> {
        let f = self.xflags4;
        let curse = self.mission == A_CURSE_FROM_THE_PAST;
        let relics = f & (WATER | STONE);
        if f & !(FLAGS | super::chapter_three_late::FLAGS) != 0
            || (f & (PLOH_TOLD | WATER | STONE) != 0 && !curse)
            || (relics != 0 && self.status == 0)
            || (curse && (self.status == 2) != (relics == WATER | STONE))
            || (f & DOOR_SEEN != 0 && self.mission != THE_DISAPPEARANCE_OF_NYLINE)
        {
            return Err("SOA1 chapter-three flags out of range".into());
        }
        Ok(())
    }
}

/// The owned events these steps play, with their parameters (where the
/// build carries their areas).
pub fn scenes() -> Vec<(u16, u16, [i32; 8])> {
    let carried = crate::warp_network::carried;
    let mut out = Vec::new();
    for e in [
        PLOH_CURSE,
        PLOH_CURSE_AGAIN,
        RIGOBERTINE_FLAME,
        RIGOBERTINE_AGAIN,
        BEHSA_FLAME,
        PLOH_CURSE_DONE,
        ERMINOLD_CURSE,
        ERMINOLD_PURGATION,
        PURGATION_EVENT,
        DOOR_CALLING,
        DOOR_NYLINE,
        DOOR_SHARED,
    ] {
        out.push((EASTERN_ADOULIN, e, [0; 8]));
    }
    for e in [
        LEVIL_KEY,
        LEVIL_DILEMMA,
        LEVIL_CLOUDS,
        LEVIL_SPIRITS,
        LEVIL_SKIES,
        LEVIL_MAN_IN_BLACK,
    ] {
        out.push((WESTERN_ADOULIN, e, [0; 8]));
    }
    if carried(CELENNIA_MEMORIAL_LIBRARY) {
        out.push((CELENNIA_MEMORIAL_LIBRARY, LIBRARY_DILEMMA, [0; 8]));
        out.push((CELENNIA_MEMORIAL_LIBRARY, LIBRARY_SPIRITS, [0; 8]));
    }
    for e in [CEIZAK_FAVORS, ELMRIC_ENTITIES, ELMRIC_AGAIN] {
        out.push((CEIZAK_BATTLEGROUNDS, e, [0; 8]));
    }
    if carried(FORET_DE_HENNETIEL) {
        out.push((FORET_DE_HENNETIEL, FORET_NYLINE, [0; 8]));
    }
    out
}

/// The undrawn talk targets of chapter 3 (zone, owned row, name,
/// LandSandBoat's spot, server x, y, z): Fontis Xanira and the Sunrise
/// Beacon (LandSandBoat's standard look 50), the Door: Boarding House
/// (look 52) and Elmric (Ceizak Battlegrounds, whose residents
/// LandSandBoat's npc list has none of).
pub const ACTORS: [(u16, u32, &str, [f32; 3]); 4] = [
    (
        WESTERN_ADOULIN,
        FONTIS_XANIRA,
        "Fontis Xanira",
        [17.350, 1.000, -21.248],
    ),
    (
        WESTERN_ADOULIN,
        SUNRISE_BEACON,
        "Sunrise Beacon",
        [115.167, 32.000, 177.887],
    ),
    (
        EASTERN_ADOULIN,
        BOARDING_HOUSE,
        "Door: Boarding House",
        [-38.944, -1.950, -37.994],
    ),
    (
        CEIZAK_BATTLEGROUNDS,
        ELMRIC,
        "Elmric",
        [355.703, 0.539, 184.263],
    ),
];

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// re871: `content/lsb/story-steps.tsv`'s row `r` checked against the
    /// served constants when it is one of re871's (2-7-1's instance, 3-1-2
    /// on); `false` for the others.
    pub(in crate::soa) fn story_row(r: &[&str]) -> bool {
        let mission: u8 = r[1].parse().unwrap();
        let zone: u16 = r[2].parse().unwrap();
        let event: u16 = r[5].parse().unwrap_or(0);
        let owned = (r[4] != "-").then(|| u32::from_str_radix(&r[4][2..], 16).unwrap());
        let next: Option<u8> = r[8].parse().ok();
        let at = order(mission).unwrap();
        let expect = match (mission, r[3], event) {
            (BEHIND_THE_SLUICES, "Antiquated_Sluice_Gate", SLUICE_INSTANCE) => {
                assert_eq!(r[6], "258,8");
                assert_eq!(SLUICE_INSTANCE_PARAMS[..2], [258, 8]);
                assert_eq!(r[7].parse::<i32>().unwrap(), SLUICE_ENTERED);
                assert!(r[10].contains("-153 -5.7 -380 0"));
                let p = crate::gate_passages::by_index(crate::gate_passages::SLUICE_ENTRY_INDEX);
                assert_eq!(p.unwrap().arrival.zone, RALA_WATERWAYS_U);
                (RALA_WATERWAYS, Some(ANTIQUATED_SLUICE_GATE))
            }
            (BEHIND_THE_SLUICES, "zone-in", 0) => {
                for id in [
                    THE_KEEPER_U,
                    MISTDAGGER,
                    THE_BRIARS_ELVAAN,
                    THE_BRIARS_GALKA,
                ] {
                    assert!(r[10].contains(&(id).to_string()), "{id}");
                }
                assert!(r[10].contains(&ARCIELA_BTS.to_string()));
                (RALA_WATERWAYS_U, None)
            }
            (BEHIND_THE_SLUICES, "instance-complete", SLUICE_COMPLETE) => {
                assert!(r[10].contains("-530.6 -5.7 59.9 128"));
                assert!(r[10].contains("-529.361 -7.000 59.988 0"));
                assert_eq!(SLUICE_RETURN_AT, ([-530.6, -5.7, 59.9], 128));
                // ENGINE: the lost battle takes the won way back.
                assert_eq!(
                    crate::gate_passages::SLUICE_LOST_INDEX,
                    crate::gate_passages::SLUICE_WON_INDEX
                );
                (RALA_WATERWAYS_U, None)
            }
            (
                A_CURSE_FROM_THE_PAST,
                "Ploh_Trishbahk",
                PLOH_CURSE | PLOH_CURSE_AGAIN | PLOH_CURSE_DONE,
            ) => (EASTERN_ADOULIN, Some(PLOH_TRISHBAHK)),
            (A_CURSE_FROM_THE_PAST, "Rigobertine", RIGOBERTINE_FLAME | RIGOBERTINE_AGAIN) => {
                (EASTERN_ADOULIN, Some(RIGOBERTINE))
            }
            (A_CURSE_FROM_THE_PAST, "Behsa_Alehgo", BEHSA_FLAME) => {
                (EASTERN_ADOULIN, Some(BEHSA_ALEHGO))
            }
            (A_CURSE_FROM_THE_PAST, "Fontis_Xanira", 0) => {
                assert_eq!(r[9], HOLY_WATER);
                (WESTERN_ADOULIN, Some(FONTIS_XANIRA))
            }
            (A_CURSE_FROM_THE_PAST, "Sunrise_Beacon", 0) => {
                assert_eq!(r[9], STONE_WALL);
                (WESTERN_ADOULIN, Some(SUNRISE_BEACON))
            }
            (A_CURSE_FROM_THE_PAST, "Erminold", ERMINOLD_CURSE) => {
                assert_eq!(r[9], WEATHER_VANE_WINGS);
                (EASTERN_ADOULIN, Some(ERMINOLD))
            }
            (THE_PURGATION, "Erminold", ERMINOLD_PURGATION) => (EASTERN_ADOULIN, Some(ERMINOLD)),
            (THE_PURGATION, "trigger-area-1", PURGATION_EVENT) => (EASTERN_ADOULIN, None),
            (_, "Levil", LEVIL_EXORCIST) if mission <= THE_PURGATION => {
                (WESTERN_ADOULIN, Some(LEVIL))
            }
            (THE_KEY, "Levil", LEVIL_KEY)
            | (THE_PRINCESSS_DILEMMA, "Levil", LEVIL_DILEMMA)
            | (DARK_CLOUDS_AHEAD, "Levil", LEVIL_CLOUDS)
            | (THE_SMALLEST_OF_FAVORS, "Levil", LEVIL_SPIRITS)
            | (CLEAR_SKIES, "Levil", LEVIL_SKIES)
            | (THE_MAN_IN_BLACK, "Levil", LEVIL_MAN_IN_BLACK) => (WESTERN_ADOULIN, Some(LEVIL)),
            (THE_PRINCESSS_DILEMMA, "zone-in", LIBRARY_DILEMMA) => {
                assert_eq!(r[7].parse::<i32>().unwrap(), DILEMMA_ANSWER);
                assert_eq!(
                    crate::event_updates::replies(CELENNIA_MEMORIAL_LIBRARY, LIBRARY_DILEMMA)
                        .count(),
                    4
                );
                (CELENNIA_MEMORIAL_LIBRARY, None)
            }
            (THE_SMALLEST_OF_FAVORS, "zone-in", CEIZAK_FAVORS) => (CEIZAK_BATTLEGROUNDS, None),
            (SUMMONED_BY_SPIRITS, "zone-in", LIBRARY_SPIRITS) => (CELENNIA_MEMORIAL_LIBRARY, None),
            (EVIL_ENTITIES, "Elmric", ELMRIC_ENTITIES)
            | (ADOULIN_CALLING, "Elmric", ELMRIC_AGAIN) => (CEIZAK_BATTLEGROUNDS, Some(ELMRIC)),
            (ADOULIN_CALLING, "Door_Boarding_House", DOOR_CALLING)
            | (THE_DISAPPEARANCE_OF_NYLINE, "Door_Boarding_House", DOOR_NYLINE) => {
                (EASTERN_ADOULIN, Some(BOARDING_HOUSE))
            }
            (SHARED_CONSCIOUSNESS, "Door_Boarding_House", DOOR_SHARED) => {
                assert!(r[9].contains("1000 EXP, 1000 bayld, Sunshine Cadet"));
                assert_eq!((SHARED_EXP, SHARED_BAYLD), (1000, 1000));
                (EASTERN_ADOULIN, Some(BOARDING_HOUSE))
            }
            (THE_DISAPPEARANCE_OF_NYLINE, "trigger-area-1", FORET_NYLINE) => {
                assert!(r[10].contains("529.946, 157.579, 17.69"));
                assert_eq!(FORET_AREA, (529.946, 157.579, 17.69));
                (FORET_DE_HENNETIEL, None)
            }
            _ if mission < A_CURSE_FROM_THE_PAST => return false,
            // re907: 3-4-0's Masad on.
            _ if super::super::chapter_three_late::tests::story_row(r) => return true,
            other => panic!("unserved row {other:?}"),
        };
        assert_eq!((zone, owned), expect, "{r:?}");
        if let Some(n) = next {
            assert_eq!(MISSIONS[at + 1], n, "{r:?}");
        }
        true
    }

    fn at(m: u8) -> Record {
        Record::verification_seed(LIFE_ON_THE_FRONTIER)
            .unwrap()
            .mission_step_seed(m)
            .unwrap()
    }

    /// 3-1-2 to 3-4-0 walked on their actors, areas and days, each state
    /// valid and riding in the further story bytes over 3-1-2 at status 0.
    #[test]
    fn chapter_three_walks_from_a_curse_from_the_past_to_the_man_in_black() {
        let mut r = at(A_CURSE_FROM_THE_PAST);
        let mut log = Vec::new();
        assert_eq!(r.further_story(), None);
        assert_eq!(r.deepest_story(), Some([39, 0, 0, 0, 0]));
        // Nothing before Rigobertine's flame.
        assert!(r.behsa_alehgo().is_none());
        assert_eq!(r.frontier_relic(true, &mut log), None);
        assert_eq!(r.ploh_chapter_three().unwrap().event, PLOH_CURSE);
        assert_eq!(r.ploh_chapter_three().unwrap().event, PLOH_CURSE_AGAIN);
        assert_eq!(r.further_story(), Some([39, 0, 1, 0, 0]));
        assert_eq!(r.deepest_story(), Some([39, 0, 0, 0, 0]));
        assert_eq!(r.rigobertine(&mut log).unwrap().event, RIGOBERTINE_FLAME);
        assert_eq!(r.rigobertine(&mut log).unwrap().event, RIGOBERTINE_AGAIN);
        assert_eq!(r.behsa_alehgo().unwrap().event, BEHSA_FLAME);
        assert!(r.erminold(&mut log).is_none());
        assert_eq!(r.frontier_relic(true, &mut log), Some(GOT_WATER));
        assert_eq!(r.frontier_relic(true, &mut log), None);
        assert_eq!(r.status(), 1);
        assert_eq!(r.frontier_relic(false, &mut log), Some(GOT_STONE));
        assert_eq!(r.status(), 2);
        assert_eq!(
            r.chapter_three_key_items(),
            [ETERNAL_FLAME, HOLY_WATER, STONE_WALL]
        );
        r.validate().unwrap();
        assert_eq!(r.ploh_chapter_three().unwrap().event, PLOH_CURSE_DONE);
        assert_eq!(r.erminold(&mut log).unwrap().event, ERMINOLD_CURSE);
        assert_eq!(r.mission(), THE_PURGATION);
        assert_eq!(r.chapter_three_key_items().len(), 4);
        assert_eq!(r.erminold(&mut log).unwrap().event, ERMINOLD_PURGATION);
        let day = 7000;
        assert_eq!(
            r.purgation_area(day, &mut log).unwrap().event,
            PURGATION_EVENT
        );
        assert!(r.chapter_three_key_items().is_empty());
        // 3-1-4 waits for the next day.
        assert_eq!(
            r.levil_chapter_three(day, &mut log).unwrap().event,
            LEVIL_EXORCIST
        );
        assert_eq!(r.further_story().unwrap()[..3], [THE_KEY, 0, 0]);
        r.validate().unwrap();
        assert_eq!(
            r.levil_chapter_three(day + 1, &mut log).unwrap().event,
            LEVIL_KEY
        );
        // 3-2-0: the library's zone-in, kept by answer 2.
        let s = r
            .arrive_chapter_three(CELENNIA_MEMORIAL_LIBRARY, None, day, &mut log)
            .unwrap();
        assert_eq!((s.event, s.keeps), (LIBRARY_DILEMMA, Some(2)));
        assert_eq!(s.otherwise.unwrap().mission(), THE_PRINCESSS_DILEMMA);
        assert_eq!(r.mission(), DARK_CLOUDS_AHEAD);
        assert_eq!(
            r.levil_chapter_three(day, &mut log).unwrap().event,
            LEVIL_CLOUDS
        );
        // 3-2-2: Ceizak from Western Adoulin on the next day only.
        assert!(r
            .arrive_chapter_three(CEIZAK_BATTLEGROUNDS, Some(WESTERN_ADOULIN), day, &mut log)
            .is_none());
        assert!(r
            .arrive_chapter_three(
                CEIZAK_BATTLEGROUNDS,
                Some(YAHSE_HUNTING_GROUNDS),
                day + 1,
                &mut log
            )
            .is_none());
        assert_eq!(
            r.arrive_chapter_three(
                CEIZAK_BATTLEGROUNDS,
                Some(WESTERN_ADOULIN),
                day + 1,
                &mut log
            )
            .unwrap()
            .event,
            CEIZAK_FAVORS
        );
        assert_eq!(
            r.arrive_chapter_three(CELENNIA_MEMORIAL_LIBRARY, None, day, &mut log)
                .unwrap()
                .event,
            LIBRARY_SPIRITS
        );
        assert_eq!(r.elmric(&mut log).unwrap().event, ELMRIC_ENTITIES);
        assert_eq!(r.elmric(&mut log).unwrap().event, ELMRIC_AGAIN);
        assert_eq!(r.boarding_house(day, &mut log).unwrap().event, DOOR_CALLING);
        assert_eq!(r.boarding_house(day, &mut log).unwrap().event, DOOR_NYLINE);
        assert!(r.boarding_house(day, &mut log).is_none());
        r.validate().unwrap();
        assert_eq!(r.foret_area(&mut log).unwrap().event, FORET_NYLINE);
        let bayld = r.bayld();
        let s = r.boarding_house(day, &mut log).unwrap();
        assert_eq!((s.event, s.exp), (DOOR_SHARED, SHARED_EXP));
        assert_eq!(r.bayld(), bayld + SHARED_BAYLD);
        assert_eq!(
            r.levil_chapter_three(day, &mut log).unwrap().event,
            LEVIL_SPIRITS
        );
        assert_eq!(
            r.levil_chapter_three(day + 1, &mut log).unwrap().event,
            LEVIL_SKIES
        );
        assert_eq!(r.mission(), THE_MAN_IN_BLACK);
        assert_eq!(r.bayld(), bayld + SHARED_BAYLD + SKIES_BAYLD);
        assert_eq!(
            r.levil_chapter_three(day, &mut log).unwrap().event,
            LEVIL_MAN_IN_BLACK
        );
        r.validate().unwrap();
        assert_eq!(r.further_story(), Some([THE_MAN_IN_BLACK, 0, 0, 0, 0]));
        assert_eq!(r.deepest_story(), Some([39, 0, 0, 0, 0]));
        assert_eq!(
            log.iter()
                .filter(|e| matches!(e, Event::Mission(_)))
                .count(),
            12
        );
    }

    /// The further story applies only onto 3-1-2 at status 0 as the
    /// deeper bytes leave it, and only when valid; v124/v125's view of a
    /// later record is that 3-1-2.
    #[test]
    fn the_further_story_applies_only_onto_the_capped_record() {
        let base = at(A_CURSE_FROM_THE_PAST);
        let mut r = base;
        let mut log = Vec::new();
        r.rigobertine(&mut log);
        let b = r.further_story().unwrap();
        assert_eq!(base.with_further_story(b), r);
        // Not onto a later or an earlier record.
        assert_eq!(r.with_further_story(b), r);
        let earlier = at(THE_MERCILESS_ONE);
        assert_eq!(earlier.with_further_story(b), earlier);
        // Invalid bytes leave the record.
        assert_eq!(base.with_further_story([39, 2, 0, 0, 0]), base);
        assert_eq!(base.with_further_story([99, 0, 0, 0, 0]), base);
        assert_eq!(base.with_further_story([40, 0, 8, 0, 0]), base);
        // A Timer only where kept.
        assert_eq!(base.with_further_story([40, 0, 0, 5, 0]), base);
        let keyed = base.with_further_story([THE_KEY, 0, 0, 5, 0]);
        assert_eq!(keyed.further_story(), Some([THE_KEY, 0, 0, 5, 0]));
    }
}
