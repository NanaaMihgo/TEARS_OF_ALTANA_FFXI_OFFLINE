//! re907: Seekers of Adoulin 3-4-0 to 3-5-3, re911: to 3-6-2 (LandSandBoat's mission
//! scripts read as a behaviour reference, no code copied; the actors,
//! events, parameters and rewards are its data, `content/lsb/
//! story-steps.tsv`; every event is in the owned banks and plays headless).
//!
//! - **3-4-0 The Man in Black** (Western Adoulin): Masad's 134 (first
//!   parameter 0) is Teodor's dice game, Boom or Bust, dealt by the engine
//!   as the server ([`super::boom_or_bust`]). The event's answer is read
//!   back: 0 (the match won) completes 3-4-0 and 3-4-1 and plays 153;
//!   another (1 declined or folded, 2 lost) completes 3-4-0 with To the
//!   Victor's `Status` the answer. Levil's 142 meanwhile.
//! - **3-4-1 To the Victor**: Masad's 134 again (first parameter the
//!   `Status`); 0 plays 153 and completes it (the title Boomy and Busty);
//!   2 keeps `Status` 2.
//! - **3-4-2 An Extraordinary Gentleman**: Levil's 135 (parameter 256).
//! - **3-4-3 The Order's Treasures**: The Celennia Memorial Library's
//!   zone-in 4. Levil's 143 meanwhile (and through 3-5-1).
//! - **3-4-4 August's Heirloom**: Ploh Trishbahk's 1514 (Eastern Adoulin).
//! - **3-5-0 Beauty and the Beast**: Ceizak Battlegrounds' Signs of a
//!   Struggle, 21 (the Pristine Hair Ribbon); Ploh Trishbahk's 5063 once.
//! - **3-5-1 Wildcat with a Gold Pelt**: Eastern Adoulin's trigger area 1
//!   (the castle gate), 1515.
//! - **3-5-2 In Search of Arciela**: Levil's 137; Ploh Trishbahk's 1516
//!   once.
//! - **3-5-3 Looking for Leads**: Eastern Adoulin's trigger area 3 (round
//!   Wegellion), 1517 (the Tintinnabulum). Levil's 144 meanwhile.
//! - **3-6-0 Drifting Northwest** completes on arriving in Kamihr Drifts
//!   (re911: zone 267 in the engine; its zone-in 29, the Tintinnabulum
//!   taken). Levil's 144 meanwhile.
//! - re911: **3-6-1 Kumhau, the Flashfrost Naakual**: Levil's 145 once (its
//!   `Option`), then 152; Kamihr Drifts' Crawling Cave plays 30 (status 1)
//!   and carries the character to Ceizak Battlegrounds (LandSandBoat's
//!   `setPos`, a `gate_passages` passage), whose zone-in 27 (status 2)
//!   carries it back; Kamihr Drifts' zone-in 31 then completes it (the
//!   Aureate Ball of Fur).
//! - re911: **3-6-2 Soul Siphon**: Hollowed Pathway's 32, its answer 0
//!   read back (status 1), carries the character to Cirdas Caverns, whose
//!   zone-in 29 (status 2) carries it back; arriving in Kamihr Drifts then
//!   completes it without an event.
//! - **3-6-3 Stonewalled**: **ENGINE-AUTHORED** entry and battle
//!   (LandSandBoat finishes Cirdas Caverns [U]'s event 1000 and has no
//!   instance for the zone; its `mob_spawn_points` place the Primogenial
//!   Marolith and its Gargouille Drudges there): Kamihr Drifts' Hollowed
//!   Pathway carries the character into Cirdas Caverns [U] (zone 271),
//!   whose battle (`instance_battles::Kind::Stonewalled`) opens on the
//!   arrival; won, 1000 plays (status 1) and LandSandBoat's `setPos`
//!   carries the character to Cirdas Caverns, whose zone-in 30 (its update
//!   reply for option 1 as the parameters) completes it with the Soul
//!   Siphon and carries the character back to Kamihr Drifts. A lost battle
//!   returns to the Hollowed Pathway, which leads in again. Levil's 152
//!   meanwhile.
//! - **3-6-4 Salvation** is then current: [`super::chapter_four`] serves it
//!   and the missions after it.
//!
//! LandSandBoat's Masad plays 153 at once for a character holding the key
//! item Card: Jailer Teodor; nothing in LandSandBoat (or the engine) gives
//! it, so that branch is not served.
//!
//! The state rides in `.extras`' furthest story entry
//! ([`Record::furthest_story`]): the mission, status (To the Victor's
//! `Status`), the flags below and a zero day. Older builds keep 3-4-0 at
//! status 0 (the further story entry's cap, [`LAST_FURTHER`]). Progress
//! past 3-6-3 at status 0 rides in `.extras`' dusk entry
//! ([`Record::dusk_story`]; its last two bytes hold 3-6-5's and 4-1-5's
//! `Timer` day); the furthest story entry then holds 3-6-3 at status 0
//! ([`LAST_FURTHEST`]).
use super::chapter_three::{CLEAR_SKIES, THE_MAN_IN_BLACK};
use super::*;

/// LandSandBoat's `xi.mission.id.soa`.
pub const TO_THE_VICTOR: u8 = 52;
pub const AN_EXTRAORDINARY_GENTLEMAN: u8 = 53;
pub const THE_ORDERS_TREASURES: u8 = 55;
pub const AUGUSTS_HEIRLOOM: u8 = 56;
pub const BEAUTY_AND_THE_BEAST: u8 = 57;
pub const WILDCAT_WITH_A_GOLD_PELT: u8 = 58;
pub const IN_SEARCH_OF_ARCIELA: u8 = 59;
pub const LOOKING_FOR_LEADS: u8 = 61;
pub const DRIFTING_NORTHWEST: u8 = 62;
/// re911.
pub const KUMHAU_THE_FLASHFROST_NAAKUAL: u8 = 63;
pub const SOUL_SIPHON: u8 = 66;
pub const STONEWALLED: u8 = 67;
pub const SALVATION: u8 = 69;
/// The last mission (at status 0) the builds before the dusk entry read in
/// the furthest story entry: a later record is written there as this one
/// at status 0.
pub const LAST_FURTHEST: u8 = STONEWALLED;
/// 3-6-3: Cirdas Caverns [U] (LandSandBoat zone 271), its completion event
/// and Cirdas Caverns' zone-in with LandSandBoat's update reply (option 1;
/// `utils.MAX_UINT32 - 365347` as the engine's signed word).
pub use crate::landscapes::CIRDAS_CAVERNS_U;
pub const STONEWALL_COMPLETE: u16 = 1000;
pub const STONEWALL_RETURN: u16 = 30;
pub const STONEWALL_RETURN_PARAMS: [i32; 8] = [200, 0, 200, 100, -365_348, 1957, 44_223, 0];
/// 3-6-3's status after the battle (LandSandBoat's `Status` 1).
pub const STONEWALL_WON: u8 = 1;
/// The Primogenial Marolith (the zone's own row; LandSandBoat's id).
pub const PRIMOGENIAL_MAROLITH: u32 = 0x0110_f0eb;
pub const SOUL_SIPHON_KEY: &str = "Soul Siphon";
const GOT_SIPHON: &str = "Obtained key item: Soul Siphon.";
/// The Hollowed Pathway's page on 3-6-3 (ENGINE text).
pub const STONEWALL_PASSAGE: &str =
    "The pathway leads down into the caverns, where something vast stirs behind the stone.";
/// The last mission v127-v133 read in the further story entry: a later
/// record is written there as this one at status 0.
pub const LAST_FURTHER: u8 = THE_MAN_IN_BLACK;

/// The owned events.
pub const MASAD_GAME: u16 = super::boom_or_bust::EVENT;
pub const TEODOR_WON: u16 = super::boom_or_bust::WON_EVENT;
pub const LEVIL_GENTLEMAN: u16 = 135;
pub const LEVIL_GENTLEMAN_PARAMS: [i32; 8] = [256, 0, 0, 0, 0, 0, 0, 0];
pub const LEVIL_TREASURES: u16 = 143;
pub const LIBRARY_TREASURES: u16 = 4;
pub const PLOH_HEIRLOOM: u16 = 1514;
pub const PLOH_BEAUTY: u16 = 5063;
pub const SIGNS_STRUGGLE: u16 = 21;
pub const WILDCAT_EVENT: u16 = 1515;
pub const PLOH_SEARCH: u16 = 1516;
pub const LEVIL_SEARCH: u16 = 137;
pub const LEVIL_LEADS: u16 = 144;
pub const LEADS_EVENT: u16 = 1517;
/// re911: 3-6-0 to 3-6-3's owned events (Kamihr Drifts' zone-ins 29 and
/// 31, Crawling Cave's 30, Hollowed Pathway's 32; Ceizak Battlegrounds'
/// zone-in 27, Cirdas Caverns' 29; Levil's 145 once on 3-6-1, then 152).
pub const KAMIHR_ARRIVAL: u16 = 29;
pub const CRAWLING_CAVE_EVENT: u16 = 30;
pub const KUMHAU_RETURN: u16 = 31;
pub const HOLLOWED_EVENT: u16 = 32;
pub const CEIZAK_KUMHAU: u16 = 27;
pub const CIRDAS_SIPHON: u16 = 29;
pub const LEVIL_KUMHAU: u16 = 145;
pub const LEVIL_DRIFTS: u16 = 152;
/// Hollowed Pathway's answer that goes on to Cirdas Caverns (its
/// `onEventFinish`: `option == 0`).
pub const PATHWAY_GOES: i32 = 0;

/// re911: Kamihr Drifts (LandSandBoat zone 267).
pub use crate::landscapes::KAMIHR_DRIFTS;
/// Kamihr Drifts' Crawling Cave and Hollowed Pathway: the owned rows
/// (LandSandBoat 17871240 and 17871244 are three above: the owned table of
/// this client names "Crawling Cave" at 185 and "Hollowed Pathway" at 189)
/// and their LandSandBoat spots (server x, y, z).
pub const CRAWLING_CAVE: u32 = 0x0110_b185;
pub const HOLLOWED_PATHWAY: u32 = 0x0110_b189;
pub const CRAWLING_SPOT: [f32; 3] = [-349.302, 40.339, -379.790];
pub const HOLLOWED_SPOT: [f32; 3] = [-215.371, 39.025, -446.368];

/// Ceizak Battlegrounds' Signs of a Struggle (LandSandBoat 17846775; the
/// zone's owned table one below).
pub const SIGNS_OF_A_STRUGGLE: u32 = 0x0110_51f6;
/// Its LandSandBoat spot (server x, y, z).
pub const SIGNS_SPOT: [f32; 3] = [196.960, 0.000, 78.949];

/// Eastern Adoulin's trigger area 3 (LandSandBoat's cube of 4 round
/// Wegellion, (-94.478, -0.650, -51.173)): the engine frame (y up), the
/// half side.
pub const LEADS_AREA: ([f32; 3], f32) = ([-94.478, 0.650, -51.173], 4.);

/// The key items (LandSandBoat's `xi.keyItem` names).
pub const PRISTINE_HAIR_RIBBON: &str = "Pristine Hair Ribbon";
pub const TINTINNABULUM: &str = "Tintinnabulum";
const GOT_RIBBON: &str = "Obtained key item: Pristine Hair Ribbon.";
const GOT_TINTINNABULUM: &str = "Obtained key item: Tintinnabulum.";
/// re911: 3-6-0's zone-in takes the Tintinnabulum; 3-6-1 rewards the
/// Aureate Ball of Fur (LandSandBoat's `mission.reward`).
pub const AUREATE_BALL_OF_FUR: &str = "Aureate Ball of Fur";
const LOST_TINTINNABULUM: &str = "Lost key item: Tintinnabulum.";
const GOT_FUR: &str = "Obtained key item: Aureate Ball of Fur.";

/// The flags (`Record::xflags4`, beside chapter 3's): Ploh Trishbahk's
/// 5063 seen (3-5-0) and 1516 seen (3-5-2), LandSandBoat's
/// `importantOnce`; re911: Levil's 145 seen (3-6-1's `Option`).
const PLOH_BEAUTY_SEEN: u8 = 16;
const PLOH_SEARCH_SEEN: u8 = 32;
const LEVIL_KUMHAU_SEEN: u8 = 64;
pub(super) const FLAGS: u8 = PLOH_BEAUTY_SEEN | PLOH_SEARCH_SEEN | LEVIL_KUMHAU_SEEN;
/// re911: 3-6-1's and 3-6-2's statuses (LandSandBoat's `Status`): 1 on the
/// way out (Ceizak Battlegrounds, Cirdas Caverns), 2 on the way back into
/// Kamihr Drifts.
pub const AWAY: u8 = 1;
pub const BACK: u8 = 2;

/// The match's answers ([`super::boom_or_bust::Rules`]: 0 won, 1 declined
/// or folded, 2 lost).
pub const WON: i32 = 0;
pub const AFTER_LOSS: u8 = 2;

fn order(m: u8) -> Option<usize> {
    MISSIONS.iter().position(|x| *x == m)
}

/// What a played match changed (for the authority).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Settled {
    /// 153 follows (the match won).
    pub won: bool,
}

impl Record {
    /// 3-5-0's and 3-5-3's key items held.
    pub fn late_key_items(self) -> Vec<&'static str> {
        let mut out = Vec::new();
        // LandSandBoat takes the ribbon back at 5-5-1 only.
        if order(self.mission) > order(BEAUTY_AND_THE_BEAST) {
            out.push(PRISTINE_HAIR_RIBBON);
        }
        // 3-6-0's zone-in takes it back.
        if self.mission == DRIFTING_NORTHWEST {
            out.push(TINTINNABULUM);
        }
        // re911: 3-6-1's reward (3-6-3's Crawling Cave gives it again to a
        // character without it: here it is always held from 3-6-2 on).
        if order(self.mission) > order(KUMHAU_THE_FLASHFROST_NAAKUAL) {
            out.push(AUREATE_BALL_OF_FUR);
        }
        out
    }
    /// Masad on 3-4-0 and 3-4-1: 134, the dice game (its first parameter 0
    /// on 3-4-0, else To the Victor's `Status`). The talk changes nothing;
    /// the answer settles it ([`Record::settle_boom_or_bust`]).
    pub(super) fn masad_late(self) -> Option<Step> {
        let first = match self.mission {
            THE_MAN_IN_BLACK => super::boom_or_bust::rules().first_time,
            TO_THE_VICTOR => i32::from(self.status),
            _ => return None,
        };
        Some(Step {
            params: [first, 0, 0, 0, 0, 0, 0, 0],
            boom_or_bust: true,
            ..Step::play(MASAD_GAME)
        })
    }
    /// The dice game's answer (`played` false: the event could not play,
    /// nothing changes). 0 won: 3-4-0 (if current) and 3-4-1 complete and
    /// 153 follows; on 3-4-0 another answer completes it with To the
    /// Victor's `Status` the answer; on 3-4-1 the answer 2 keeps `Status`
    /// 2.
    pub fn settle_boom_or_bust(
        &mut self,
        played: bool,
        option: i32,
        log: &mut Vec<Event>,
    ) -> Settled {
        if !played || !matches!(self.mission, THE_MAN_IN_BLACK | TO_THE_VICTOR) {
            return Settled::default();
        }
        if option == WON {
            if self.mission == THE_MAN_IN_BLACK {
                self.complete(TO_THE_VICTOR, log);
            }
            self.complete(AN_EXTRAORDINARY_GENTLEMAN, log);
            return Settled { won: true };
        }
        let status = u8::try_from(option)
            .ok()
            .filter(|s| (1..=AFTER_LOSS).contains(s));
        match (self.mission, status) {
            (THE_MAN_IN_BLACK, Some(s)) => {
                self.complete(TO_THE_VICTOR, log);
                self.status = s;
            }
            (TO_THE_VICTOR, Some(AFTER_LOSS)) => self.status = AFTER_LOSS,
            _ => {}
        }
        Settled::default()
    }
    /// Levil from 3-4-0 to 3-6-0.
    pub(super) fn levil_late(&mut self, log: &mut Vec<Event>) -> Option<Step> {
        match self.mission {
            THE_MAN_IN_BLACK | TO_THE_VICTOR => {
                Some(Step::play(super::chapter_three::LEVIL_MAN_IN_BLACK))
            }
            AN_EXTRAORDINARY_GENTLEMAN => {
                self.complete(THE_ORDERS_TREASURES, log);
                Some(Step {
                    params: LEVIL_GENTLEMAN_PARAMS,
                    ..Step::play(LEVIL_GENTLEMAN)
                })
            }
            THE_ORDERS_TREASURES
            | AUGUSTS_HEIRLOOM
            | BEAUTY_AND_THE_BEAST
            | WILDCAT_WITH_A_GOLD_PELT => Some(Step::play(LEVIL_TREASURES)),
            IN_SEARCH_OF_ARCIELA => {
                self.xflags4 = 0;
                self.complete(LOOKING_FOR_LEADS, log);
                Some(Step::play(LEVIL_SEARCH))
            }
            LOOKING_FOR_LEADS | DRIFTING_NORTHWEST => Some(Step::play(LEVIL_LEADS)),
            // re911: 145 once on 3-6-1 (its `Option`), then 152.
            KUMHAU_THE_FLASHFROST_NAAKUAL if self.xflags4 & LEVIL_KUMHAU_SEEN == 0 => {
                self.xflags4 |= LEVIL_KUMHAU_SEEN;
                Some(Step::play(LEVIL_KUMHAU))
            }
            KUMHAU_THE_FLASHFROST_NAAKUAL | SOUL_SIPHON | STONEWALLED | SALVATION => {
                Some(Step::play(LEVIL_DRIFTS))
            }
            _ => None,
        }
    }
    /// The Celennia Memorial Library's zone-in 4 on 3-4-3; re911: Kamihr
    /// Drifts' zone-ins (29 on 3-6-0, 31 on 3-6-1 back from Ceizak
    /// Battlegrounds, 3-6-2 completed without an event back from Cirdas
    /// Caverns), Ceizak Battlegrounds' 27 (3-6-1) and Cirdas Caverns' 29
    /// (3-6-2) on the way out, each carrying the character back to Kamihr
    /// Drifts (LandSandBoat's `setPos`, [`Step::carry`]).
    pub(super) fn arrive_late(&mut self, zone: u16, log: &mut Vec<Event>) -> Option<Step> {
        use crate::gate_passages as gp;
        match (self.mission, self.status, zone) {
            (THE_ORDERS_TREASURES, _, CELENNIA_MEMORIAL_LIBRARY) => {
                self.complete(AUGUSTS_HEIRLOOM, log);
                Some(Step::play(LIBRARY_TREASURES))
            }
            (DRIFTING_NORTHWEST, _, KAMIHR_DRIFTS) => {
                self.complete(KUMHAU_THE_FLASHFROST_NAAKUAL, log);
                log.push(Event::Note(LOST_TINTINNABULUM));
                Some(Step::play(KAMIHR_ARRIVAL))
            }
            (KUMHAU_THE_FLASHFROST_NAAKUAL, AWAY, CEIZAK_BATTLEGROUNDS) => {
                self.status = BACK;
                Some(Step {
                    carry: Some(gp::KUMHAU_RETURN_INDEX),
                    ..Step::play(CEIZAK_KUMHAU)
                })
            }
            (KUMHAU_THE_FLASHFROST_NAAKUAL, BACK, KAMIHR_DRIFTS) => {
                self.xflags4 = 0;
                self.complete(SOUL_SIPHON, log);
                log.push(Event::Note(GOT_FUR));
                Some(Step::play(KUMHAU_RETURN))
            }
            (SOUL_SIPHON, AWAY, CIRDAS_CAVERNS) => {
                self.status = BACK;
                Some(Step {
                    carry: Some(gp::SIPHON_RETURN_INDEX),
                    ..Step::play(CIRDAS_SIPHON)
                })
            }
            // LandSandBoat completes 3-6-2 on this zone-in without an
            // event: a step with no event (nothing plays).
            (SOUL_SIPHON, BACK, KAMIHR_DRIFTS) => {
                self.complete(STONEWALLED, log);
                Some(Step::play(0))
            }
            // 3-6-3 after the battle: Cirdas Caverns' zone-in 30 completes
            // it (the Soul Siphon) and LandSandBoat's `setPos` carries the
            // character back to Kamihr Drifts.
            (STONEWALLED, STONEWALL_WON, CIRDAS_CAVERNS) => {
                self.complete(SALVATION, log);
                log.push(Event::Note(GOT_SIPHON));
                Some(Step {
                    carry: Some(gp::SIPHON_RETURN_INDEX),
                    params: STONEWALL_RETURN_PARAMS,
                    ..Step::play(STONEWALL_RETURN)
                })
            }
            _ => None,
        }
    }
    /// re911: Kamihr Drifts' Crawling Cave: 30 on 3-6-1 (status 1) carries
    /// the character to Ceizak Battlegrounds (LandSandBoat's `setPos`).
    /// On 3-6-3 LandSandBoat gives the Aureate Ball of Fur to a character
    /// without it and plays nothing: the engine's key items follow from the
    /// mission (always held then), so it answers with its page.
    pub fn crawling_cave(&mut self) -> Option<Step> {
        if self.mission != KUMHAU_THE_FLASHFROST_NAAKUAL {
            return None;
        }
        self.status = AWAY;
        Some(Step {
            carry: Some(crate::gate_passages::KUMHAU_PASSAGE_INDEX),
            ..Step::play(CRAWLING_CAVE_EVENT)
        })
    }
    /// re911: Kamihr Drifts' Hollowed Pathway: 32 on 3-6-2; its answer 0
    /// (read back) makes status 1 and carries the character to Cirdas
    /// Caverns; another leaves the record as it was.
    /// On 3-6-3 (ENGINE-AUTHORED) it carries the character into Cirdas
    /// Caverns [U] before the battle is won, with no event.
    pub fn hollowed_pathway(&mut self) -> Option<Step> {
        if self.stonewall_battle_wanted() {
            return Some(Step {
                carry: Some(crate::gate_passages::STONEWALL_ENTRY_INDEX),
                ..Step::play(0)
            });
        }
        if self.mission != SOUL_SIPHON {
            return None;
        }
        let before = *self;
        self.status = AWAY;
        Some(Step {
            carry: Some(crate::gate_passages::SIPHON_PASSAGE_INDEX),
            carry_unless: Some(before),
            keeps: Some(PATHWAY_GOES),
            ..Step::play(HOLLOWED_EVENT)
        })
    }
    /// Ploh Trishbahk: 1514 completes 3-4-4; 5063 once on 3-5-0; 1516
    /// once on 3-5-2.
    pub(super) fn ploh_late(&mut self, log: &mut Vec<Event>) -> Option<Step> {
        match self.mission {
            AUGUSTS_HEIRLOOM => {
                self.complete(BEAUTY_AND_THE_BEAST, log);
                Some(Step::play(PLOH_HEIRLOOM))
            }
            BEAUTY_AND_THE_BEAST if self.xflags4 & PLOH_BEAUTY_SEEN == 0 => {
                self.xflags4 |= PLOH_BEAUTY_SEEN;
                Some(Step::play(PLOH_BEAUTY))
            }
            IN_SEARCH_OF_ARCIELA if self.xflags4 & PLOH_SEARCH_SEEN == 0 => {
                self.xflags4 |= PLOH_SEARCH_SEEN;
                Some(Step::play(PLOH_SEARCH))
            }
            _ => None,
        }
    }
    /// Ceizak Battlegrounds' Signs of a Struggle on 3-5-0: 21 completes it
    /// (the Pristine Hair Ribbon).
    pub fn signs_of_a_struggle(&mut self, log: &mut Vec<Event>) -> Option<Step> {
        if self.mission != BEAUTY_AND_THE_BEAST {
            return None;
        }
        self.xflags4 = 0;
        self.complete(WILDCAT_WITH_A_GOLD_PELT, log);
        log.push(Event::Note(GOT_RIBBON));
        Some(Step::play(SIGNS_STRUGGLE))
    }
    /// Eastern Adoulin's trigger area 1 on 3-5-1: 1515 completes it.
    pub(super) fn castle_gate_late(&mut self, log: &mut Vec<Event>) -> Option<Step> {
        if self.mission != WILDCAT_WITH_A_GOLD_PELT {
            return None;
        }
        self.complete(IN_SEARCH_OF_ARCIELA, log);
        Some(Step::play(WILDCAT_EVENT))
    }
    /// Eastern Adoulin's trigger area 3 on 3-5-3: 1517 completes it (the
    /// Tintinnabulum).
    pub fn leads_area(&mut self, log: &mut Vec<Event>) -> Option<Step> {
        if self.mission != LOOKING_FOR_LEADS {
            return None;
        }
        self.complete(DRIFTING_NORTHWEST, log);
        log.push(Event::Note(GOT_TINTINNABULUM));
        Some(Step::play(LEADS_EVENT))
    }
    /// `.extras`' furthest story entry (`world_host::extras`): the mission,
    /// its status and the flags, when past what v127-v133 read in the
    /// further story entry (a mission past The Man in Black).
    pub fn furthest_story(self) -> Option<[u8; 5]> {
        // Past what the builds before the dusk entry read here: 3-6-3 at
        // status 0 (the rest in the dusk entry).
        if self.dusk_story().is_some() {
            return Some([LAST_FURTHEST, 0, 0, 0, 0]);
        }
        (order(self.mission) > order(LAST_FURTHER)).then_some([
            self.mission,
            self.status,
            self.xflags4,
            0,
            0,
        ])
    }
    /// `.extras`' dusk entry: the mission, its status and the flags, when
    /// past what the furthest story entry holds for older builds (a
    /// mission past 3-6-3, or that one past status 0).
    /// The last two bytes: 3-6-5's and 4-1-5's `Timer` day
    /// (`chapter_four::TIMED`), else zero.
    pub fn dusk_story(self) -> Option<[u8; 5]> {
        let past = order(self.mission) > order(LAST_FURTHEST)
            || (self.mission == LAST_FURTHEST && self.status != 0);
        let d = if super::chapter_four::TIMED.contains(&self.mission) {
            self.mday
        } else {
            0
        }
        .to_le_bytes();
        past.then_some([self.mission, self.status, self.xflags4, d[0], d[1]])
    }
    /// The record with its dusk story applied: only onto 3-6-3 at status 0
    /// without a flag (as the furthest story entry holds a later state)
    /// and only when valid; else unchanged.
    pub fn with_dusk_story(self, b: [u8; 5]) -> Self {
        if self.mission != LAST_FURTHEST || self.status != 0 || self.xflags4 != 0 || self.mday != 0
        {
            return self;
        }
        let r = Self {
            mission: b[0],
            status: b[1],
            xflags4: b[2],
            mday: u16::from_le_bytes([b[3], b[4]]),
            ..self
        };
        if r.dusk_story() == Some(b) && r.validate().is_ok() {
            r
        } else {
            self
        }
    }
    /// 3-6-3's battle in Cirdas Caverns [U] is wanted (before it is won).
    pub fn stonewall_battle_wanted(self) -> bool {
        self.mission == STONEWALLED && self.status == 0
    }
    /// The battle won: status 1 (LandSandBoat's `onEventFinish` of 1000).
    pub fn stonewall_battle_won(&mut self) -> bool {
        if !self.stonewall_battle_wanted() {
            return false;
        }
        self.status = STONEWALL_WON;
        true
    }
    /// The record with its furthest story applied: only onto The Man in
    /// Black at status 0 without a flag (as the further story entry holds
    /// a later state) and only when valid; else unchanged.
    pub fn with_furthest_story(self, b: [u8; 5]) -> Self {
        if self.mission != LAST_FURTHER || self.status != 0 || self.xflags4 != 0 || self.mday != 0 {
            return self;
        }
        if b[3..] != [0, 0] {
            return self;
        }
        let r = Self {
            mission: b[0],
            status: b[1],
            xflags4: b[2],
            ..self
        };
        // Exactly the bytes this record writes there (a state the dusk
        // entry holds is not the furthest story entry's).
        if r.furthest_story() == Some(b) && r.validate().is_ok() {
            r
        } else {
            self
        }
    }
    /// The late flags' and statuses' rules.
    pub(super) fn validate_late(self) -> Result<(), String> {
        let f = self.xflags4;
        if (f & PLOH_BEAUTY_SEEN != 0 && self.mission != BEAUTY_AND_THE_BEAST)
            || (f & PLOH_SEARCH_SEEN != 0 && self.mission != IN_SEARCH_OF_ARCIELA)
            || (f & LEVIL_KUMHAU_SEEN != 0 && self.mission != KUMHAU_THE_FLASHFROST_NAAKUAL)
        {
            return Err("SOA1 late flags out of range".into());
        }
        if self.status > 0 && order(self.mission) > order(CLEAR_SKIES) {
            // re911: 3-6-1's and 3-6-2's way out and back.
            let ok = (self.mission == TO_THE_VICTOR && self.status <= AFTER_LOSS)
                || (matches!(self.mission, KUMHAU_THE_FLASHFROST_NAAKUAL | SOUL_SIPHON)
                    && self.status <= BACK)
                || (self.mission == STONEWALLED && self.status <= STONEWALL_WON)
                // 4-1-5's must-zone, 4-2's and 4-2-2's way up and back.
                || self.four_status_ok();
            if !ok {
                return Err("SOA1 late status out of range".into());
            }
        }
        Ok(())
    }
}

/// The owned events these steps play, with their parameters (where the
/// build carries their areas).
pub fn scenes() -> Vec<(u16, u16, [i32; 8])> {
    let carried = crate::warp_network::carried;
    let mut out = vec![
        (WESTERN_ADOULIN, MASAD_GAME, [0; 8]),
        (WESTERN_ADOULIN, TEODOR_WON, [0; 8]),
        (WESTERN_ADOULIN, LEVIL_GENTLEMAN, LEVIL_GENTLEMAN_PARAMS),
        (WESTERN_ADOULIN, LEVIL_TREASURES, [0; 8]),
        (WESTERN_ADOULIN, LEVIL_SEARCH, [0; 8]),
        (WESTERN_ADOULIN, LEVIL_LEADS, [0; 8]),
    ];
    for e in [
        PLOH_HEIRLOOM,
        PLOH_BEAUTY,
        WILDCAT_EVENT,
        PLOH_SEARCH,
        LEADS_EVENT,
    ] {
        out.push((EASTERN_ADOULIN, e, [0; 8]));
    }
    if carried(CELENNIA_MEMORIAL_LIBRARY) {
        out.push((CELENNIA_MEMORIAL_LIBRARY, LIBRARY_TREASURES, [0; 8]));
    }
    out.push((CEIZAK_BATTLEGROUNDS, SIGNS_STRUGGLE, [0; 8]));
    // re911: 3-6-0 to 3-6-2 (Kamihr Drifts' where the build carries it).
    out.push((WESTERN_ADOULIN, LEVIL_KUMHAU, [0; 8]));
    out.push((WESTERN_ADOULIN, LEVIL_DRIFTS, [0; 8]));
    if carried(KAMIHR_DRIFTS) {
        for e in [
            KAMIHR_ARRIVAL,
            CRAWLING_CAVE_EVENT,
            KUMHAU_RETURN,
            HOLLOWED_EVENT,
        ] {
            out.push((KAMIHR_DRIFTS, e, [0; 8]));
        }
        out.push((CEIZAK_BATTLEGROUNDS, CEIZAK_KUMHAU, [0; 8]));
        if carried(CIRDAS_CAVERNS) {
            out.push((CIRDAS_CAVERNS, CIRDAS_SIPHON, [0; 8]));
            // 3-6-3.
            out.push((CIRDAS_CAVERNS, STONEWALL_RETURN, STONEWALL_RETURN_PARAMS));
            out.push((CIRDAS_CAVERNS_U, STONEWALL_COMPLETE, [0; 8]));
        }
    }
    out
}

/// The undrawn talk targets of 3-5-0 and (re911) 3-6-1/3-6-2 (zone, owned
/// row, name, LandSandBoat's spot, server x, y, z; LandSandBoat's standard
/// look 52).
pub const ACTORS: [(u16, u32, &str, [f32; 3]); 3] = [
    (
        CEIZAK_BATTLEGROUNDS,
        SIGNS_OF_A_STRUGGLE,
        "Signs of a Struggle",
        SIGNS_SPOT,
    ),
    (KAMIHR_DRIFTS, CRAWLING_CAVE, "Crawling Cave", CRAWLING_SPOT),
    (
        KAMIHR_DRIFTS,
        HOLLOWED_PATHWAY,
        "Hollowed Pathway",
        HOLLOWED_SPOT,
    ),
];

/// ENGINE text: Signs of a Struggle's page off its step.
pub mod text {
    pub const SIGNS: &str = "There are signs of a struggle here.";
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// `content/lsb/story-steps.tsv`'s row `r` checked against the served
    /// constants when it is one of re907's (3-4-0's Masad on); `false` for
    /// the others.
    pub(in crate::soa) fn story_row(r: &[&str]) -> bool {
        let mission: u8 = r[1].parse().unwrap();
        let zone: u16 = r[2].parse().unwrap();
        let event: u16 = r[5].parse().unwrap_or(0);
        let owned = (r[4] != "-").then(|| u32::from_str_radix(&r[4][2..], 16).unwrap());
        let next: Option<u8> = r[8].parse().ok();
        let Some(at) = order(mission) else {
            return false;
        };
        let expect = match (mission, r[3], event) {
            (THE_MAN_IN_BLACK | TO_THE_VICTOR, "Masad", MASAD_GAME) => {
                assert_eq!(r[7], "0");
                (WESTERN_ADOULIN, Some(MASAD))
            }
            (THE_MAN_IN_BLACK | TO_THE_VICTOR, "Masad", TEODOR_WON) => {
                (WESTERN_ADOULIN, Some(MASAD))
            }
            (TO_THE_VICTOR, "Levil", super::super::chapter_three::LEVIL_MAN_IN_BLACK) => {
                (WESTERN_ADOULIN, Some(LEVIL))
            }
            (AN_EXTRAORDINARY_GENTLEMAN, "Levil", LEVIL_GENTLEMAN) => {
                assert_eq!(r[6], "256");
                (WESTERN_ADOULIN, Some(LEVIL))
            }
            (
                THE_ORDERS_TREASURES
                | AUGUSTS_HEIRLOOM
                | BEAUTY_AND_THE_BEAST
                | WILDCAT_WITH_A_GOLD_PELT,
                "Levil",
                LEVIL_TREASURES,
            )
            | (IN_SEARCH_OF_ARCIELA, "Levil", LEVIL_SEARCH)
            | (LOOKING_FOR_LEADS | DRIFTING_NORTHWEST, "Levil", LEVIL_LEADS) => {
                (WESTERN_ADOULIN, Some(LEVIL))
            }
            (THE_ORDERS_TREASURES, "zone-in", LIBRARY_TREASURES) => {
                (CELENNIA_MEMORIAL_LIBRARY, None)
            }
            (AUGUSTS_HEIRLOOM, "Ploh_Trishbahk", PLOH_HEIRLOOM)
            | (BEAUTY_AND_THE_BEAST, "Ploh_Trishbahk", PLOH_BEAUTY)
            | (IN_SEARCH_OF_ARCIELA, "Ploh_Trishbahk", PLOH_SEARCH) => {
                (EASTERN_ADOULIN, Some(PLOH_TRISHBAHK))
            }
            (BEAUTY_AND_THE_BEAST, "Signs_of_a_Struggle", SIGNS_STRUGGLE) => {
                assert_eq!(r[9], PRISTINE_HAIR_RIBBON);
                assert!(r[10].contains("196.960 0.000 78.949"));
                (CEIZAK_BATTLEGROUNDS, Some(SIGNS_OF_A_STRUGGLE))
            }
            (WILDCAT_WITH_A_GOLD_PELT, "trigger-area-1", WILDCAT_EVENT) => (EASTERN_ADOULIN, None),
            (LOOKING_FOR_LEADS, "trigger-area-3", LEADS_EVENT) => {
                assert_eq!(r[9], TINTINNABULUM);
                assert!(r[10].contains("-94.478 -0.650 -51.173 4"));
                assert_eq!(LEADS_AREA, ([-94.478, 0.650, -51.173], 4.));
                (EASTERN_ADOULIN, None)
            }
            // re911: served now that Kamihr Drifts is carried.
            (DRIFTING_NORTHWEST, "zone-in", KAMIHR_ARRIVAL) => (KAMIHR_DRIFTS, None),
            (KUMHAU_THE_FLASHFROST_NAAKUAL, "Levil", LEVIL_KUMHAU | LEVIL_DRIFTS) => {
                (WESTERN_ADOULIN, Some(LEVIL))
            }
            (KUMHAU_THE_FLASHFROST_NAAKUAL, "Crawling_Cave", CRAWLING_CAVE_EVENT) => {
                assert!(r[10].contains("429.938 0.412 176.818 128"));
                assert!(r[10].contains("-349.302 40.339 -379.790"));
                assert_eq!(
                    crate::gate_passages::KUMHAU_CEIZAK.0,
                    [429.938, 0.412, 176.818]
                );
                (KAMIHR_DRIFTS, Some(CRAWLING_CAVE))
            }
            (KUMHAU_THE_FLASHFROST_NAAKUAL, "zone-in", CEIZAK_KUMHAU) => {
                assert!(r[10].contains("-344.003 40.676 -381.140 12"));
                assert_eq!(crate::gate_passages::KUMHAU_BACK.1, 12);
                (CEIZAK_BATTLEGROUNDS, None)
            }
            (KUMHAU_THE_FLASHFROST_NAAKUAL, "zone-in", KUMHAU_RETURN) => {
                assert_eq!(r[9], AUREATE_BALL_OF_FUR);
                (KAMIHR_DRIFTS, None)
            }
            (SOUL_SIPHON, "Hollowed_Pathway", HOLLOWED_EVENT) => {
                assert_eq!(r[7].parse::<i32>().unwrap(), PATHWAY_GOES);
                assert!(r[10].contains("495.312 29.905 379.563 112"));
                assert!(r[10].contains("-215.371 39.025 -446.368"));
                (KAMIHR_DRIFTS, Some(HOLLOWED_PATHWAY))
            }
            (SOUL_SIPHON, "zone-in", CIRDAS_SIPHON) if zone == CIRDAS_CAVERNS => {
                assert!(r[10].contains("-210.208 40.218 -447.346 243"));
                assert_eq!(crate::gate_passages::SIPHON_BACK.1, 243);
                (CIRDAS_CAVERNS, None)
            }
            (SOUL_SIPHON, "zone-in", 0) => (KAMIHR_DRIFTS, None),
            // 3-6-3 completes after Cirdas Caverns [U]'s battle.
            (STONEWALLED, "zone-in", STONEWALL_RETURN) => {
                assert_eq!(r[9], SOUL_SIPHON_KEY);
                assert!(crate::warp_network::carried(CIRDAS_CAVERNS_U));
                (CIRDAS_CAVERNS, None)
            }
            _ => return false,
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

    /// 3-4-0 to 3-6-0 walked on their actors, areas and answers, each state
    /// valid and riding in the furthest story bytes over 3-4-0 at status 0.
    #[test]
    fn the_late_chapter_walks_from_the_man_in_black_to_drifting_northwest() {
        let mut r = at(THE_MAN_IN_BLACK);
        let mut log = Vec::new();
        assert_eq!(r.furthest_story(), None);
        assert_eq!(r.further_story(), Some([THE_MAN_IN_BLACK, 0, 0, 0, 0]));
        // Masad's game: its first parameter 0 on 3-4-0; the talk alone
        // changes nothing.
        let s = r.masad_late().unwrap();
        assert_eq!((s.event, s.params[0], s.boom_or_bust), (134, 0, true));
        assert_eq!(r.mission(), THE_MAN_IN_BLACK);
        // Not played: nothing.
        assert_eq!(
            r.settle_boom_or_bust(false, 0, &mut log),
            Settled::default()
        );
        assert_eq!(r.mission(), THE_MAN_IN_BLACK);
        // Declined (1): 3-4-0 completes, To the Victor's Status 1.
        r.settle_boom_or_bust(true, 1, &mut log);
        assert_eq!((r.mission(), r.status()), (TO_THE_VICTOR, 1));
        r.validate().unwrap();
        assert_eq!(r.further_story(), Some([THE_MAN_IN_BLACK, 0, 0, 0, 0]));
        assert_eq!(r.furthest_story(), Some([TO_THE_VICTOR, 1, 0, 0, 0]));
        assert_eq!(r.masad_late().unwrap().params[0], 1);
        // Lost (2): Status 2; declined again keeps it.
        r.settle_boom_or_bust(true, 2, &mut log);
        assert_eq!(r.status(), 2);
        r.settle_boom_or_bust(true, 1, &mut log);
        assert_eq!(r.status(), 2);
        assert_eq!(r.masad_late().unwrap().params[0], 2);
        assert_eq!(
            r.levil_late(&mut log).unwrap().event,
            super::super::chapter_three::LEVIL_MAN_IN_BLACK
        );
        // Won: 3-4-1 completes and 153 follows.
        assert_eq!(
            r.settle_boom_or_bust(true, 0, &mut log),
            Settled { won: true }
        );
        assert_eq!((r.mission(), r.status()), (AN_EXTRAORDINARY_GENTLEMAN, 0));
        assert!(r.masad_late().is_none());
        let s = r.levil_late(&mut log).unwrap();
        assert_eq!((s.event, s.params[0]), (LEVIL_GENTLEMAN, 256));
        assert_eq!(r.mission(), THE_ORDERS_TREASURES);
        assert_eq!(r.levil_late(&mut log).unwrap().event, LEVIL_TREASURES);
        assert!(r.arrive_late(WESTERN_ADOULIN, &mut log).is_none());
        assert_eq!(
            r.arrive_late(CELENNIA_MEMORIAL_LIBRARY, &mut log)
                .unwrap()
                .event,
            LIBRARY_TREASURES
        );
        assert_eq!(r.ploh_late(&mut log).unwrap().event, PLOH_HEIRLOOM);
        assert_eq!(r.mission(), BEAUTY_AND_THE_BEAST);
        assert_eq!(r.ploh_late(&mut log).unwrap().event, PLOH_BEAUTY);
        assert!(r.ploh_late(&mut log).is_none());
        r.validate().unwrap();
        assert_eq!(
            r.furthest_story(),
            Some([BEAUTY_AND_THE_BEAST, 0, 16, 0, 0])
        );
        assert!(r.late_key_items().is_empty());
        assert!(r.castle_gate_late(&mut log).is_none());
        assert_eq!(
            r.signs_of_a_struggle(&mut log).unwrap().event,
            SIGNS_STRUGGLE
        );
        assert!(r.signs_of_a_struggle(&mut log).is_none());
        assert_eq!(r.late_key_items(), [PRISTINE_HAIR_RIBBON]);
        assert_eq!(r.castle_gate_late(&mut log).unwrap().event, WILDCAT_EVENT);
        assert_eq!(r.mission(), IN_SEARCH_OF_ARCIELA);
        assert_eq!(r.ploh_late(&mut log).unwrap().event, PLOH_SEARCH);
        assert!(r.ploh_late(&mut log).is_none());
        assert!(r.leads_area(&mut log).is_none());
        assert_eq!(r.levil_late(&mut log).unwrap().event, LEVIL_SEARCH);
        assert_eq!(r.mission(), LOOKING_FOR_LEADS);
        assert_eq!(r.levil_late(&mut log).unwrap().event, LEVIL_LEADS);
        assert_eq!(r.leads_area(&mut log).unwrap().event, LEADS_EVENT);
        assert_eq!(r.mission(), DRIFTING_NORTHWEST);
        assert_eq!(r.late_key_items(), [PRISTINE_HAIR_RIBBON, TINTINNABULUM]);
        assert_eq!(r.levil_late(&mut log).unwrap().event, LEVIL_LEADS);
        r.validate().unwrap();
        assert_eq!(r.furthest_story(), Some([DRIFTING_NORTHWEST, 0, 0, 0, 0]));
        assert_eq!(r.further_story(), Some([THE_MAN_IN_BLACK, 0, 0, 0, 0]));
        assert_eq!(r.deepest_story(), Some([39, 0, 0, 0, 0]));
        // 3-4-0, 3-4-1 (twice counted once each), 3-4-2 .. 3-5-3.
        let done: Vec<u8> = log
            .iter()
            .filter_map(|e| match e {
                Event::Mission(m) => Some(*m),
                _ => None,
            })
            .collect();
        assert_eq!(
            done,
            [
                THE_MAN_IN_BLACK,
                TO_THE_VICTOR,
                AN_EXTRAORDINARY_GENTLEMAN,
                THE_ORDERS_TREASURES,
                AUGUSTS_HEIRLOOM,
                BEAUTY_AND_THE_BEAST,
                WILDCAT_WITH_A_GOLD_PELT,
                IN_SEARCH_OF_ARCIELA,
                LOOKING_FOR_LEADS
            ]
        );
    }

    /// A won first match completes 3-4-0 and 3-4-1 at once.
    #[test]
    fn a_first_match_won_completes_both_missions() {
        let mut r = at(THE_MAN_IN_BLACK);
        let mut log = Vec::new();
        assert!(r.settle_boom_or_bust(true, WON, &mut log).won);
        assert_eq!(r.mission(), AN_EXTRAORDINARY_GENTLEMAN);
        assert_eq!(
            log,
            [
                Event::Mission(THE_MAN_IN_BLACK),
                Event::Mission(TO_THE_VICTOR)
            ]
        );
        // An unknown answer on 3-4-0 changes nothing.
        let mut r = at(THE_MAN_IN_BLACK);
        r.settle_boom_or_bust(true, 7, &mut log);
        assert_eq!(r.mission(), THE_MAN_IN_BLACK);
    }

    /// The furthest story applies only onto 3-4-0 at status 0 as the
    /// further story entry leaves it, and only when valid.
    #[test]
    fn the_furthest_story_applies_only_onto_the_capped_record() {
        let base = at(THE_MAN_IN_BLACK);
        let mut r = base;
        let mut log = Vec::new();
        r.settle_boom_or_bust(true, 2, &mut log);
        let b = r.furthest_story().unwrap();
        assert_eq!(base.with_furthest_story(b), r);
        assert_eq!(r.with_furthest_story(b), r);
        let earlier = at(CLEAR_SKIES);
        assert_eq!(earlier.with_furthest_story(b), earlier);
        // Invalid bytes leave the record.
        assert_eq!(base.with_furthest_story([TO_THE_VICTOR, 3, 0, 0, 0]), base);
        assert_eq!(
            base.with_furthest_story([THE_ORDERS_TREASURES, 1, 0, 0, 0]),
            base
        );
        assert_eq!(base.with_furthest_story([99, 0, 0, 0, 0]), base);
        assert_eq!(
            base.with_furthest_story([BEAUTY_AND_THE_BEAST, 0, 32, 0, 0]),
            base
        );
        assert_eq!(
            base.with_furthest_story([BEAUTY_AND_THE_BEAST, 0, 0, 1, 0]),
            base
        );
        assert_eq!(
            base.with_furthest_story([THE_MAN_IN_BLACK, 0, 0, 0, 0]),
            base
        );
        let beauty = base.with_furthest_story([BEAUTY_AND_THE_BEAST, 0, 16, 0, 0]);
        assert_eq!(beauty.mission(), BEAUTY_AND_THE_BEAST);
        // The older readers' view: 3-4-0 at status 0 in the further story
        // entry, 3-1-2 at status 0 in the deeper bytes.
        let further = beauty.further_story().unwrap();
        assert_eq!(further, [THE_MAN_IN_BLACK, 0, 0, 0, 0]);
        let capped = at(super::super::A_CURSE_FROM_THE_PAST).with_further_story(further);
        assert_eq!(capped, base);
    }

    /// The scenes are served where their areas are carried; Signs of a
    /// Struggle's row is one below LandSandBoat's.
    #[test]
    fn the_late_scenes_and_actor() {
        let s = scenes();
        assert!(s.contains(&(WESTERN_ADOULIN, MASAD_GAME, [0; 8])));
        assert!(s.contains(&(WESTERN_ADOULIN, LEVIL_GENTLEMAN, [256, 0, 0, 0, 0, 0, 0, 0])));
        assert_eq!(SIGNS_OF_A_STRUGGLE + 1, 17_846_775);
        // re911: Kamihr Drifts' (three below LandSandBoat's rows).
        assert_eq!(CRAWLING_CAVE + 3, 0x0100_0000 + 17_871_240 - 0x0100_0000);
        assert_eq!(HOLLOWED_PATHWAY + 3, 17_871_244);
        for e in [29, 30, 31, 32] {
            assert!(s.contains(&(KAMIHR_DRIFTS, e, [0; 8])), "{e}");
        }
        assert!(s.contains(&(CEIZAK_BATTLEGROUNDS, CEIZAK_KUMHAU, [0; 8])));
        assert!(s.contains(&(CIRDAS_CAVERNS, CIRDAS_SIPHON, [0; 8])));
        assert!(s.contains(&(WESTERN_ADOULIN, LEVIL_KUMHAU, [0; 8])));
        assert!(s.contains(&(WESTERN_ADOULIN, LEVIL_DRIFTS, [0; 8])));
    }

    /// re911: 3-6-0 to 3-6-3 walked on their areas, actors and answers:
    /// Kamihr Drifts' zone-in 29 takes the Tintinnabulum; Crawling Cave's 30
    /// carries the character to Ceizak Battlegrounds, whose 27 carries it
    /// back for 31; Hollowed Pathway's 32 (answer 0) to Cirdas Caverns,
    /// whose 29 carries it back to complete 3-6-2 without an event. 3-6-3
    /// waits for Cirdas Caverns [U]'s battle. Each state rides in the
    /// furthest story bytes.
    #[test]
    fn the_kamihr_steps_walk_from_drifting_northwest_to_stonewalled() {
        use crate::gate_passages as gp;
        let mut r = at(DRIFTING_NORTHWEST);
        let mut log = Vec::new();
        assert_eq!(r.late_key_items(), [PRISTINE_HAIR_RIBBON, TINTINNABULUM]);
        // Not from another area.
        assert!(r.arrive_late(CEIZAK_BATTLEGROUNDS, &mut log).is_none());
        let s = r.arrive_late(KAMIHR_DRIFTS, &mut log).unwrap();
        assert_eq!((s.event, s.carry), (KAMIHR_ARRIVAL, None));
        assert_eq!(r.mission(), KUMHAU_THE_FLASHFROST_NAAKUAL);
        assert_eq!(r.late_key_items(), [PRISTINE_HAIR_RIBBON]);
        assert!(log.contains(&Event::Note(LOST_TINTINNABULUM)));
        // Levil: 145 once, then 152.
        assert_eq!(r.levil_late(&mut log).unwrap().event, LEVIL_KUMHAU);
        r.validate().unwrap();
        assert_eq!(
            r.furthest_story(),
            Some([KUMHAU_THE_FLASHFROST_NAAKUAL, 0, 64, 0, 0])
        );
        assert_eq!(r.levil_late(&mut log).unwrap().event, LEVIL_DRIFTS);
        // A zone-in at status 0 plays nothing; Hollowed Pathway waits.
        assert!(r.arrive_late(KAMIHR_DRIFTS, &mut log).is_none());
        assert!(r.hollowed_pathway().is_none());
        // Crawling Cave: 30, out to Ceizak Battlegrounds.
        let s = r.crawling_cave().unwrap();
        assert_eq!(
            (s.event, s.carry, s.carry_unless),
            (CRAWLING_CAVE_EVENT, Some(gp::KUMHAU_PASSAGE_INDEX), None)
        );
        assert_eq!(r.status(), AWAY);
        let p = gp::by_index(gp::KUMHAU_PASSAGE_INDEX).unwrap();
        assert_eq!(
            (p.zone, p.id, p.arrival.zone),
            (KAMIHR_DRIFTS, CRAWLING_CAVE, CEIZAK_BATTLEGROUNDS)
        );
        r.validate().unwrap();
        // Back in Kamihr Drifts too early: nothing.
        assert!(r.arrive_late(KAMIHR_DRIFTS, &mut log).is_none());
        let s = r.arrive_late(CEIZAK_BATTLEGROUNDS, &mut log).unwrap();
        assert_eq!(
            (s.event, s.carry),
            (CEIZAK_KUMHAU, Some(gp::KUMHAU_RETURN_INDEX))
        );
        assert_eq!(
            gp::by_index(gp::KUMHAU_RETURN_INDEX).unwrap().arrival.zone,
            KAMIHR_DRIFTS
        );
        assert_eq!(r.status(), BACK);
        r.validate().unwrap();
        let s = r.arrive_late(KAMIHR_DRIFTS, &mut log).unwrap();
        assert_eq!(s.event, KUMHAU_RETURN);
        assert_eq!((r.mission(), r.status()), (SOUL_SIPHON, 0));
        assert_eq!(
            r.late_key_items(),
            [PRISTINE_HAIR_RIBBON, AUREATE_BALL_OF_FUR]
        );
        // 3-6-2: the Crawling Cave no longer answers; Hollowed Pathway's
        // 32 keeps answer 0 and restores the record on another.
        assert!(r.crawling_cave().is_none());
        assert_eq!(r.levil_late(&mut log).unwrap().event, LEVIL_DRIFTS);
        let before = r;
        let s = r.hollowed_pathway().unwrap();
        assert_eq!(
            (s.event, s.carry, s.carry_unless, s.keeps),
            (
                HOLLOWED_EVENT,
                Some(gp::SIPHON_PASSAGE_INDEX),
                Some(before),
                Some(PATHWAY_GOES)
            )
        );
        assert_eq!(r.status(), AWAY);
        assert_eq!(
            gp::by_index(gp::SIPHON_PASSAGE_INDEX).unwrap().arrival.zone,
            CIRDAS_CAVERNS
        );
        let s = r.arrive_late(CIRDAS_CAVERNS, &mut log).unwrap();
        assert_eq!(
            (s.event, s.carry),
            (CIRDAS_SIPHON, Some(gp::SIPHON_RETURN_INDEX))
        );
        assert_eq!(r.status(), BACK);
        assert_eq!(r.furthest_story(), Some([SOUL_SIPHON, BACK, 0, 0, 0]));
        let s = r.arrive_late(KAMIHR_DRIFTS, &mut log).unwrap();
        assert_eq!(s.event, 0);
        assert_eq!((r.mission(), r.status()), (STONEWALLED, 0));
        r.validate().unwrap();
        // 3-6-3: Levil's 152; the Crawling Cave does nothing.
        assert_eq!(r.levil_late(&mut log).unwrap().event, LEVIL_DRIFTS);
        assert!(r.crawling_cave().is_none());
        for z in [KAMIHR_DRIFTS, CIRDAS_CAVERNS, CEIZAK_BATTLEGROUNDS] {
            assert!(r.arrive_late(z, &mut log).is_none());
        }
        assert_eq!(r.furthest_story(), Some([STONEWALLED, 0, 0, 0, 0]));
        assert_eq!(r.further_story(), Some([THE_MAN_IN_BLACK, 0, 0, 0, 0]));
        assert_eq!(r.dusk_story(), None);
        // The furthest story applies back onto the capped record.
        assert_eq!(
            at(THE_MAN_IN_BLACK).with_furthest_story([STONEWALLED, 0, 0, 0, 0]),
            r
        );
        let stonewalled = r;
        // ENGINE: the Hollowed Pathway leads into Cirdas Caverns [U], with
        // no event, while the battle is wanted.
        assert!(r.stonewall_battle_wanted());
        let s = r.hollowed_pathway().unwrap();
        assert_eq!((s.event, s.carry), (0, Some(gp::STONEWALL_ENTRY_INDEX)));
        assert_eq!((r.mission(), r.status()), (STONEWALLED, 0));
        let entry = gp::by_index(gp::STONEWALL_ENTRY_INDEX).unwrap();
        assert_eq!(
            (entry.zone, entry.arrival.zone),
            (KAMIHR_DRIFTS, CIRDAS_CAVERNS_U)
        );
        // Won: status 1; the way out leads to Cirdas Caverns, whose
        // zone-in 30 completes it and carries the character back.
        assert!(r.stonewall_battle_won() && !r.stonewall_battle_won());
        assert_eq!(r.status(), STONEWALL_WON);
        r.validate().unwrap();
        assert!(r.hollowed_pathway().is_none());
        assert_eq!(
            gp::by_index(gp::STONEWALL_WON_INDEX).unwrap().arrival.zone,
            CIRDAS_CAVERNS
        );
        assert_eq!(
            gp::by_index(gp::STONEWALL_LOST_INDEX).unwrap().arrival.zone,
            KAMIHR_DRIFTS
        );
        assert_eq!(r.dusk_story(), Some([STONEWALLED, STONEWALL_WON, 0, 0, 0]));
        assert_eq!(r.furthest_story(), Some([STONEWALLED, 0, 0, 0, 0]));
        assert_eq!(
            stonewalled.with_dusk_story([STONEWALLED, STONEWALL_WON, 0, 0, 0]),
            r
        );
        assert!(r.arrive_late(KAMIHR_DRIFTS, &mut log).is_none());
        let s = r.arrive_late(CIRDAS_CAVERNS, &mut log).unwrap();
        assert_eq!(
            (s.event, s.params, s.carry),
            (
                STONEWALL_RETURN,
                STONEWALL_RETURN_PARAMS,
                Some(gp::SIPHON_RETURN_INDEX)
            )
        );
        assert!(log.contains(&Event::Note(GOT_SIPHON)));
        // 3-6-4 is current and stops (Levil's 152).
        assert_eq!((r.mission(), r.status()), (SALVATION, 0));
        r.validate().unwrap();
        assert_eq!(crate::soa::mission_name(SALVATION), Some("Salvation"));
        assert_eq!(r.levil_late(&mut log).unwrap().event, LEVIL_DRIFTS);
        assert!(r.hollowed_pathway().is_none() && r.crawling_cave().is_none());
        assert_eq!(r.dusk_story(), Some([SALVATION, 0, 0, 0, 0]));
        assert_eq!(stonewalled.with_dusk_story([SALVATION, 0, 0, 0, 0]), r);
        // Invalid dusk bytes change nothing; nor does a record the furthest
        // story entry did not leave at 3-6-3.
        for bad in [
            [STONEWALLED, 0, 0, 0, 0],
            [STONEWALLED, 2, 0, 0, 0],
            [SALVATION, 1, 0, 0, 0],
            [SALVATION, 0, 64, 0, 0],
            [SALVATION, 0, 0, 1, 0],
            [SOUL_SIPHON, 1, 0, 0, 0],
        ] {
            assert_eq!(stonewalled.with_dusk_story(bad), stonewalled, "{bad:?}");
        }
        assert_eq!(
            at(SOUL_SIPHON).with_dusk_story([SALVATION, 0, 0, 0, 0]),
            at(SOUL_SIPHON)
        );
        let done: Vec<u8> = log
            .iter()
            .filter_map(|e| match e {
                Event::Mission(m) => Some(*m),
                _ => None,
            })
            .collect();
        assert_eq!(
            done,
            [
                DRIFTING_NORTHWEST,
                KUMHAU_THE_FLASHFROST_NAAKUAL,
                SOUL_SIPHON,
                STONEWALLED
            ]
        );
    }

    /// re911: the Kamihr statuses and Levil's flag are valid only on their
    /// missions.
    #[test]
    fn the_kamihr_statuses_are_bounded() {
        let base = at(THE_MAN_IN_BLACK);
        for (b, valid) in [
            ([KUMHAU_THE_FLASHFROST_NAAKUAL, 2, 64, 0, 0], true),
            ([KUMHAU_THE_FLASHFROST_NAAKUAL, 3, 0, 0, 0], false),
            ([SOUL_SIPHON, 2, 0, 0, 0], true),
            ([SOUL_SIPHON, 1, 64, 0, 0], false),
            ([STONEWALLED, 1, 0, 0, 0], false),
            ([DRIFTING_NORTHWEST, 1, 0, 0, 0], false),
        ] {
            let r = base.with_furthest_story(b);
            assert_eq!(r != base, valid, "{b:?}");
        }
    }
}
