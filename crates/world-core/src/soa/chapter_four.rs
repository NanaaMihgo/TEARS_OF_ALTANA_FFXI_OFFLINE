//! Seekers of Adoulin 3-6-4 to 4-2-4 (LandSandBoat's mission scripts read
//! as a behaviour reference, no code copied; the actors, events,
//! parameters and rewards are its data, `content/lsb/story-steps.tsv`; the
//! event update replies are `content/lsb/event-updates.tsv`; every event is
//! in the owned banks and plays headless).
//!
//! - **3-6-4 Salvation**: Kamihr Drifts' Crawling Cave plays 33 (its
//!   updates for options 1-3 served); the answer 3 (read back) completes
//!   it, takes the Soul Siphon and sets 3-6-5's `Timer` (the next day);
//!   another answer leaves the record as it was. Levil's 152 meanwhile.
//! - **3-6-5 Glimmer of Portent**: Levil's 154 (256, 0, 255, 0) once the
//!   `Timer` is reached, the answer 1 (read back) completes it; else 152.
//! - **4-1 ...Into the Fire**: Kipligg's 155 (256, 932, 256). Levil's 161
//!   meanwhile (and through 4-1-3).
//! - **4-1-1 Melvien de Malecroix**: Port Storage's 156 completes it (the
//!   five item sets as its parameters, then the set asked for); Kipligg's
//!   162 (256, 1, 256) meanwhile. **ENGINE**: LandSandBoat picks one of the
//!   five sets at random (its own TODO: retail's rule is unknown); of the
//!   five, only the locks of Manticore Hair are items the engine carries,
//!   so that set is always the one asked for.
//! - **4-1-2 Courier Catastrophe**: Port Storage takes the four locks of
//!   Manticore Hair (speaking to it while carrying them is the trade, as
//!   Dances with Luopans' log) and plays 167 (8, 0, 5, 0); without them its
//!   page names the set (ENGINE text). Kipligg's 162 (256) meanwhile.
//! - **4-1-3 Done and Delivered**: Kipligg's 157 (256, 99, 3, 0).
//! - **4-1-4 Ministerial Whispers**: Levil's 158 completes it (500 bayld)
//!   and sets 4-1-5's `Timer` (the next day) and must-zone (status 1);
//!   Kipligg's 163 meanwhile.
//! - **4-1-5 A Day in the Life of a Pioneer**: any arrival clears the
//!   must-zone; Levil's 159 (0, 0, 292, 1) then completes it once the
//!   `Timer` is reached; else 164.
//! - **4-2 Lighting the Way**: Kamihr Drifts' Alpine Trail plays 44; the
//!   answer 1 (read back) makes status 1 and carries the character to
//!   Mount Kamihr (LandSandBoat's `setPos`, a `gate_passages` passage),
//!   whose zone-in 1 (status 2) carries it back; arriving in Kamihr Drifts
//!   then completes it without an event (the title Knower of Untruths,
//!   `content/lsb/title-awards.tsv`). Levil's 165 meanwhile (and through
//!   4-3).
//! - **4-2-1 Sajjaka**: The Celennia Memorial Library's zone-in 5.
//! - **4-2-2 Studying Up**: the Alpine Trail's 45 and Mount Kamihr's
//!   zone-in 2, as 4-2.
//! - **4-2-3 A Vow of Truth**: Woh Gates' zone-in 7.
//! - **4-2-4 Darrcuiln**: Woh Gates' Darkened Crevice plays 8 (the Tuft of
//!   Golden Fur).
//! - **4-3 The Gates**: LandSandBoat completes it on Cirdas Caverns [U]'s
//!   event 1000 (the instance's way out) but has no instance, battlefield or
//!   foes for it. ENGINE-AUTHORED: the Darkened Crevice leads into Cirdas
//!   Caverns [U] (status 1), where one foe stands at an owned row that bears
//!   the name Balamor's Adumbration (`quest_spawns`, caller `soa:82`); its
//!   fall (status 2) carries the character back to Woh Gates, whose zone-in 9
//!   completes the mission. Leaving otherwise, the crevice leads in again.
//! - **4-3-1 Morimar**: the Alpine Trail's 46 and Mount Kamihr's zone-in 3,
//!   which completes it (Sajjaka's Protective Ward) and leads back down.
//! - **4-3-2 A New Force Arises** is then current and stops: it is played in
//!   Outer Ra'Kaznar, an area the engine does not have.
//!
//! A character in Mount Kamihr with no step there (a save left mid-way) is
//! carried back to Kamihr Drifts with no event (ENGINE: the summit has no
//! way out of its own).
//!
//! The state rides in `.extras`' dusk entry ([`Record::dusk_story`]): the
//! mission, its status, the flags (none here) and the `Timer` day of 3-6-5
//! and 4-1-5 in its last two bytes (zero before; older builds refuse such a
//! record and keep 3-6-3 at status 0).
use super::chapter_three_late::{KAMIHR_DRIFTS, LEVIL_DRIFTS, SALVATION, SOUL_SIPHON_KEY};
use super::*;

pub use crate::landscapes::{MOUNT_KAMIHR, WOH_GATES};

/// LandSandBoat's `xi.mission.id.soa`.
pub const GLIMMER_OF_PORTENT: u8 = 70;
pub const INTO_THE_FIRE: u8 = 71;
pub const MELVIEN_DE_MALECROIX: u8 = 72;
pub const COURIER_CATASTROPHE: u8 = 73;
pub const DONE_AND_DELIVERED: u8 = 74;
pub const MINISTERIAL_WHISPERS: u8 = 75;
pub const A_DAY_IN_THE_LIFE_OF_A_PIONEER: u8 = 76;
pub const LIGHTING_THE_WAY: u8 = 77;
pub const SAJJAKA: u8 = 78;
pub const STUDYING_UP: u8 = 79;
pub const A_VOW_OF_TRUTH: u8 = 80;
pub const DARRCUILN: u8 = 81;
pub const THE_GATES: u8 = 82;
pub const MORIMAR: u8 = 83;
pub const A_NEW_FORCE_ARISES: u8 = 84;
/// The Gates' statuses: in Cirdas Caverns [U], and its foe fallen.
pub const GATES_INSIDE: u8 = 1;
pub const GATES_WON: u8 = 2;
/// Balamor's Adumbration (`quest-spawns.tsv`).
pub const ADUMBRATION: u32 = 0x0110_f18e;
/// The scene points of `level99-areas.tsv` in and out.
pub const GATES_IN: &str = "gates-hollow";
pub const GATES_OUT: &str = "gates-crevice";
pub const WOH_GATES_WON: u16 = 9;
pub const ALPINE_MORIMAR: u16 = 46;
pub const SUMMIT_MORIMAR: u16 = 3;
pub const PROTECTIVE_WARD: &str = "Sajjaka's Protective Ward";
const GOT_WARD: &str = "Obtained key item: Sajjaka's Protective Ward.";

/// The missions that keep a `Timer` day (3-6-5's, 4-1-5's).
pub const TIMED: [u8; 2] = [GLIMMER_OF_PORTENT, A_DAY_IN_THE_LIFE_OF_A_PIONEER];

/// The owned events and their parameters.
pub const SALVATION_EVENT: u16 = 33;
/// The answer of 33 that completes 3-6-4 (its `onEventFinish`: option 3).
pub const SALVATION_ANSWER: i32 = 3;
pub const LEVIL_GLIMMER: u16 = 154;
pub const LEVIL_GLIMMER_PARAMS: [i32; 8] = [256, 0, 255, 0, 0, 0, 0, 0];
pub const LEVIL_FIRE: u16 = 161;
pub const KIPLIGG_FIRE: u16 = 155;
pub const KIPLIGG_FIRE_PARAMS: [i32; 8] = [256, 932, 256, 0, 0, 0, 0, 0];
pub const KIPLIGG_MELVIEN: u16 = 162;
pub const KIPLIGG_MELVIEN_PARAMS: [i32; 8] = [256, 1, 256, 0, 0, 0, 0, 0];
pub const KIPLIGG_COURIER_PARAMS: [i32; 8] = [256, 0, 0, 0, 0, 0, 0, 0];
pub const PORT_STORAGE_MELVIEN: u16 = 156;
pub const PORT_STORAGE_DELIVERY: u16 = 167;
pub const PORT_STORAGE_DELIVERY_PARAMS: [i32; 8] = [8, 0, 5, 0, 0, 0, 0, 0];
pub const KIPLIGG_DELIVERED: u16 = 157;
pub const KIPLIGG_DELIVERED_PARAMS: [i32; 8] = [256, 99, 3, 0, 0, 0, 0, 0];
pub const KIPLIGG_WHISPERS: u16 = 163;
pub const LEVIL_WHISPERS: u16 = 158;
pub const LEVIL_PIONEER: u16 = 159;
pub const LEVIL_PIONEER_PARAMS: [i32; 8] = [0, 0, 292, 1, 0, 0, 0, 0];
pub const LEVIL_PIONEER_WAIT: u16 = 164;
pub const LEVIL_LIGHTING: u16 = 165;
pub const ALPINE_LIGHTING: u16 = 44;
pub const ALPINE_STUDYING: u16 = 45;
/// The Alpine Trail's answer that goes up (its `onEventFinish`: option 1).
pub const ALPINE_GOES: i32 = 1;
pub const SUMMIT_LIGHTING: u16 = 1;
pub const SUMMIT_STUDYING: u16 = 2;
pub const LIBRARY_SAJJAKA: u16 = 5;
pub const WOH_VOW: u16 = 7;
pub const CREVICE_DARRCUILN: u16 = 8;

/// 4-1-4's bayld (LandSandBoat's `mission.reward`).
pub const WHISPERS_BAYLD: u32 = 500;

/// LandSandBoat's item ids of 4-1-1's five sets (`xi.item`): Eft Skin,
/// Lock of Manticore Hair, Buffalo Horn, Square of Manticore Leather,
/// Square of Buffalo Leather; 156 lists them as its first five parameters.
pub const SET_ITEMS: [i32; 5] = [1623, 1163, 1615, 1117, 1629];
/// ENGINE: the set asked for, the second (four locks of Manticore Hair:
/// the only one of the five the engine carries as an item).
pub const HAIR_SET: (crate::inventory::Item, u16) = (crate::inventory::Item::ManticoreHair, 4);
pub const PORT_STORAGE_MELVIEN_PARAMS: [i32; 8] = [
    SET_ITEMS[0],
    SET_ITEMS[1],
    SET_ITEMS[2],
    SET_ITEMS[3],
    SET_ITEMS[4],
    HAIR_SET.0 as i32,
    HAIR_SET.1 as i32,
    0,
];

/// The actors (owned rows; LandSandBoat's ids are one above in Western
/// Adoulin and Woh Gates, three above in Kamihr Drifts) and their
/// LandSandBoat spots (server x, y, z).
pub const KIPLIGG: u32 = 0x0110_0130;
pub const PORT_STORAGE: u32 = 0x0110_00ac;
pub const ALPINE_TRAIL: u32 = 0x0110_b187;
pub const DARKENED_CREVICE: u32 = 0x0111_11dc;
/// The Darkened Crevice's page on 4-3 (ENGINE text).
pub const GATES_PASSAGE: &str =
    "The crevice opens on the depths of the caverns, and something waits below.";
pub const PORT_STORAGE_SPOT: [f32; 3] = [85.578, 30.5, 180.64];
pub const ALPINE_SPOT: [f32; 3] = [-13.48, -1.047, 488.863];
pub const CREVICE_SPOT: [f32; 3] = [185.752, 27.311, 240.72];

/// The key items (LandSandBoat's `xi.keyItem` names).
pub const TUFT_OF_GOLDEN_FUR: &str = "Tuft of Golden Fur";
const LOST_SIPHON: &str = "Lost key item: Soul Siphon.";
const GOT_TUFT: &str = "Obtained key item: Tuft of Golden Fur.";
const HANDED_HAIR: &str = "You hand over four locks of manticore hair.";

/// The statuses: 4-1-5's must-zone; 4-2's and 4-2-2's way up (1) and back
/// (2), as 3-6-1's.
pub const MUST_ZONE: u8 = 1;
pub use super::chapter_three_late::{AWAY, BACK};

fn order(m: u8) -> Option<usize> {
    MISSIONS.iter().position(|x| *x == m)
}

impl Record {
    /// 3-6-4's Soul Siphon (3-6-3's reward, taken by 33) and 4-2-4's Tuft
    /// of Golden Fur (kept: The Gates' Large Animal Track gives it again to
    /// a character without it).
    pub fn four_key_items(self) -> Vec<&'static str> {
        let mut out = Vec::new();
        if self.mission == SALVATION {
            out.push(SOUL_SIPHON_KEY);
        }
        if order(self.mission) > order(DARRCUILN) {
            out.push(TUFT_OF_GOLDEN_FUR);
        }
        if order(self.mission) > order(MORIMAR) {
            out.push(PROTECTIVE_WARD);
        }
        out
    }
    /// Levil from 3-6-5 on (on Vana'diel day `today`).
    pub(super) fn levil_four(&mut self, today: u32, log: &mut Vec<Event>) -> Option<Step> {
        match self.mission {
            GLIMMER_OF_PORTENT if self.mission_day_reached(today) => {
                let otherwise = *self;
                self.mday = 0;
                self.complete(INTO_THE_FIRE, log);
                Some(Step {
                    params: LEVIL_GLIMMER_PARAMS,
                    otherwise: Some(otherwise),
                    ..Step::play(LEVIL_GLIMMER)
                })
            }
            GLIMMER_OF_PORTENT => Some(Step::play(LEVIL_DRIFTS)),
            INTO_THE_FIRE | MELVIEN_DE_MALECROIX | COURIER_CATASTROPHE | DONE_AND_DELIVERED => {
                Some(Step::play(LEVIL_FIRE))
            }
            MINISTERIAL_WHISPERS => {
                self.complete(A_DAY_IN_THE_LIFE_OF_A_PIONEER, log);
                self.bayld = self.bayld.saturating_add(WHISPERS_BAYLD);
                log.push(Event::Bayld(WHISPERS_BAYLD));
                self.set_mission_day(today);
                self.status = MUST_ZONE;
                Some(Step::play(LEVIL_WHISPERS))
            }
            A_DAY_IN_THE_LIFE_OF_A_PIONEER
                if self.status == 0 && self.mission_day_reached(today) =>
            {
                self.mday = 0;
                self.complete(LIGHTING_THE_WAY, log);
                Some(Step {
                    params: LEVIL_PIONEER_PARAMS,
                    ..Step::play(LEVIL_PIONEER)
                })
            }
            A_DAY_IN_THE_LIFE_OF_A_PIONEER => Some(Step::play(LEVIL_PIONEER_WAIT)),
            LIGHTING_THE_WAY | SAJJAKA | STUDYING_UP | A_VOW_OF_TRUTH | DARRCUILN | THE_GATES
            | MORIMAR
            // LandSandBoat's 4-3-2 keeps his reminder.
            | A_NEW_FORCE_ARISES => Some(Step::play(LEVIL_LIGHTING)),
            _ => None,
        }
    }
    /// Kipligg in Western Adoulin: 155 completes 4-1; 162 on 4-1-1 and
    /// 4-1-2; 157 completes 4-1-3; 163 on 4-1-4. `None`: his own talk.
    pub fn kipligg(&mut self, log: &mut Vec<Event>) -> Option<Step> {
        match self.mission {
            INTO_THE_FIRE => {
                self.complete(MELVIEN_DE_MALECROIX, log);
                Some(Step {
                    params: KIPLIGG_FIRE_PARAMS,
                    ..Step::play(KIPLIGG_FIRE)
                })
            }
            MELVIEN_DE_MALECROIX => Some(Step {
                params: KIPLIGG_MELVIEN_PARAMS,
                ..Step::play(KIPLIGG_MELVIEN)
            }),
            COURIER_CATASTROPHE => Some(Step {
                params: KIPLIGG_COURIER_PARAMS,
                ..Step::play(KIPLIGG_MELVIEN)
            }),
            DONE_AND_DELIVERED => {
                self.complete(MINISTERIAL_WHISPERS, log);
                Some(Step {
                    params: KIPLIGG_DELIVERED_PARAMS,
                    ..Step::play(KIPLIGG_DELIVERED)
                })
            }
            MINISTERIAL_WHISPERS => Some(Step::play(KIPLIGG_WHISPERS)),
            _ => None,
        }
    }
    /// Western Adoulin's Port Storage: 156 completes 4-1-1; on 4-1-2 the
    /// four locks of Manticore Hair carried (`hair`) are traded for 167,
    /// which completes it. `Err` the page instead (4-1-2 without them),
    /// `Ok(None)` its own page.
    pub fn port_storage(
        &mut self,
        hair: u16,
        log: &mut Vec<Event>,
    ) -> Result<Option<Step>, &'static str> {
        match self.mission {
            MELVIEN_DE_MALECROIX => {
                self.complete(COURIER_CATASTROPHE, log);
                Ok(Some(Step {
                    params: PORT_STORAGE_MELVIEN_PARAMS,
                    ..Step::play(PORT_STORAGE_MELVIEN)
                }))
            }
            COURIER_CATASTROPHE if hair >= HAIR_SET.1 => {
                self.complete(DONE_AND_DELIVERED, log);
                log.push(Event::Note(HANDED_HAIR));
                Ok(Some(Step {
                    params: PORT_STORAGE_DELIVERY_PARAMS,
                    take: Some(HAIR_SET),
                    ..Step::play(PORT_STORAGE_DELIVERY)
                }))
            }
            COURIER_CATASTROPHE => Err(text::PROCURING),
            _ => Ok(None),
        }
    }
    /// Kamihr Drifts' Crawling Cave on 3-6-4: 33, whose answer 3 (read
    /// back) completes it (the Soul Siphon taken, 3-6-5's `Timer` the next
    /// day); another restores the record.
    pub fn crawling_cave_four(&mut self, today: u32, log: &mut Vec<Event>) -> Option<Step> {
        if self.mission != SALVATION {
            return None;
        }
        let otherwise = *self;
        self.complete(GLIMMER_OF_PORTENT, log);
        log.push(Event::Note(LOST_SIPHON));
        self.set_mission_day(today);
        Some(Step {
            otherwise: Some(otherwise),
            keeps: Some(SALVATION_ANSWER),
            ..Step::play(SALVATION_EVENT)
        })
    }
    /// Kamihr Drifts' Alpine Trail: 44 on 4-2, 45 on 4-2-2; the answer 1
    /// (read back) makes status 1 and carries the character up to Mount
    /// Kamihr; another restores the record and withdraws the passage.
    pub fn alpine_trail(&mut self) -> Option<Step> {
        let event = match self.mission {
            LIGHTING_THE_WAY => ALPINE_LIGHTING,
            STUDYING_UP => ALPINE_STUDYING,
            MORIMAR => ALPINE_MORIMAR,
            _ => return None,
        };
        let before = *self;
        self.status = AWAY;
        Some(Step {
            carry: Some(crate::gate_passages::SUMMIT_PASSAGE_INDEX),
            carry_unless: Some(before),
            keeps: Some(ALPINE_GOES),
            ..Step::play(event)
        })
    }
    /// Woh Gates' Darkened Crevice on 4-2-4: 8 completes it (the Tuft of
    /// Golden Fur).
    pub fn darkened_crevice(&mut self, log: &mut Vec<Event>) -> Option<Step> {
        if self.mission == THE_GATES && self.status <= GATES_INSIDE {
            self.status = GATES_INSIDE;
            return Some(Step {
                scene: Some(GATES_IN),
                ..Step::play(0)
            });
        }
        if self.mission != DARRCUILN {
            return None;
        }
        self.complete(THE_GATES, log);
        log.push(Event::Note(GOT_TUFT));
        Some(Step::play(CREVICE_DARRCUILN))
    }
    /// The zone-ins: Mount Kamihr's 1 (4-2) and 2 (4-2-2) on the way up,
    /// each carrying the character back to Kamihr Drifts, whose arrival
    /// then completes the mission without an event; The Celennia Memorial
    /// Library's 5 (4-2-1); Woh Gates' 7 (4-2-3); any arrival clears
    /// 4-1-5's must-zone.
    pub(super) fn arrive_four(&mut self, zone: u16, log: &mut Vec<Event>) -> Option<Step> {
        let back = crate::gate_passages::SUMMIT_RETURN_INDEX;
        match (self.mission, self.status, zone) {
            (LIGHTING_THE_WAY | STUDYING_UP, AWAY, MOUNT_KAMIHR) => {
                self.status = BACK;
                let event = if self.mission == LIGHTING_THE_WAY {
                    SUMMIT_LIGHTING
                } else {
                    SUMMIT_STUDYING
                };
                Some(Step {
                    carry: Some(back),
                    ..Step::play(event)
                })
            }
            (MORIMAR, AWAY, MOUNT_KAMIHR) => {
                self.complete(A_NEW_FORCE_ARISES, log);
                log.push(Event::Note(GOT_WARD));
                Some(Step {
                    carry: Some(back),
                    ..Step::play(SUMMIT_MORIMAR)
                })
            }
            (THE_GATES, GATES_WON, WOH_GATES) => {
                self.complete(MORIMAR, log);
                Some(Step::play(WOH_GATES_WON))
            }
            // ENGINE: nothing to do on the summit: back down, no event.
            (_, _, MOUNT_KAMIHR) => Some(Step {
                carry: Some(back),
                ..Step::play(0)
            }),
            (LIGHTING_THE_WAY, BACK, KAMIHR_DRIFTS) => {
                self.complete(SAJJAKA, log);
                Some(Step::play(0))
            }
            (STUDYING_UP, BACK, KAMIHR_DRIFTS) => {
                self.complete(A_VOW_OF_TRUTH, log);
                Some(Step::play(0))
            }
            (SAJJAKA, _, CELENNIA_MEMORIAL_LIBRARY) => {
                self.complete(STUDYING_UP, log);
                Some(Step::play(LIBRARY_SAJJAKA))
            }
            (A_VOW_OF_TRUTH, _, WOH_GATES) => {
                self.complete(DARRCUILN, log);
                Some(Step::play(WOH_VOW))
            }
            (A_DAY_IN_THE_LIFE_OF_A_PIONEER, MUST_ZONE, _) => {
                self.status = 0;
                Some(Step::play(0))
            }
            _ => None,
        }
    }
    /// 4-3's fight in Cirdas Caverns [U] is wanted.
    pub fn gates_battle_wanted(self) -> bool {
        (self.mission, self.status) == (THE_GATES, GATES_INSIDE)
    }
    /// Its foe has fallen; `false` when it was not wanted.
    pub fn gates_battle_won(&mut self) -> bool {
        let wanted = self.gates_battle_wanted();
        if wanted {
            self.status = GATES_WON;
        }
        wanted
    }
    /// The statuses of these missions (LandSandBoat's `Status` and
    /// must-zone).
    pub(super) fn four_status_ok(self) -> bool {
        match self.mission {
            A_DAY_IN_THE_LIFE_OF_A_PIONEER => self.status <= MUST_ZONE,
            LIGHTING_THE_WAY | STUDYING_UP => self.status <= BACK,
            THE_GATES => self.status <= GATES_WON,
            MORIMAR => self.status <= AWAY,
            _ => false,
        }
    }
}

/// The owned events these steps play, with their parameters (where the
/// build carries their areas).
pub fn scenes() -> Vec<(u16, u16, [i32; 8])> {
    let carried = crate::warp_network::carried;
    let mut out = vec![
        (WESTERN_ADOULIN, LEVIL_GLIMMER, LEVIL_GLIMMER_PARAMS),
        (WESTERN_ADOULIN, LEVIL_FIRE, [0; 8]),
        (WESTERN_ADOULIN, KIPLIGG_FIRE, KIPLIGG_FIRE_PARAMS),
        (WESTERN_ADOULIN, KIPLIGG_MELVIEN, KIPLIGG_MELVIEN_PARAMS),
        (
            WESTERN_ADOULIN,
            PORT_STORAGE_MELVIEN,
            PORT_STORAGE_MELVIEN_PARAMS,
        ),
        (
            WESTERN_ADOULIN,
            PORT_STORAGE_DELIVERY,
            PORT_STORAGE_DELIVERY_PARAMS,
        ),
        (WESTERN_ADOULIN, KIPLIGG_DELIVERED, KIPLIGG_DELIVERED_PARAMS),
        (WESTERN_ADOULIN, KIPLIGG_WHISPERS, [0; 8]),
        (WESTERN_ADOULIN, LEVIL_WHISPERS, [0; 8]),
        (WESTERN_ADOULIN, LEVIL_PIONEER, LEVIL_PIONEER_PARAMS),
        (WESTERN_ADOULIN, LEVIL_PIONEER_WAIT, [0; 8]),
        (WESTERN_ADOULIN, LEVIL_LIGHTING, [0; 8]),
    ];
    if carried(KAMIHR_DRIFTS) {
        out.push((KAMIHR_DRIFTS, SALVATION_EVENT, [0; 8]));
        out.push((KAMIHR_DRIFTS, ALPINE_LIGHTING, [0; 8]));
        out.push((KAMIHR_DRIFTS, ALPINE_STUDYING, [0; 8]));
        out.push((KAMIHR_DRIFTS, ALPINE_MORIMAR, [0; 8]));
        if carried(MOUNT_KAMIHR) {
            out.push((MOUNT_KAMIHR, SUMMIT_LIGHTING, [0; 8]));
            out.push((MOUNT_KAMIHR, SUMMIT_STUDYING, [0; 8]));
            out.push((MOUNT_KAMIHR, SUMMIT_MORIMAR, [0; 8]));
        }
    }
    if carried(CELENNIA_MEMORIAL_LIBRARY) {
        out.push((CELENNIA_MEMORIAL_LIBRARY, LIBRARY_SAJJAKA, [0; 8]));
    }
    if carried(WOH_GATES) {
        out.push((WOH_GATES, WOH_VOW, [0; 8]));
        out.push((WOH_GATES, CREVICE_DARRCUILN, [0; 8]));
        out.push((WOH_GATES, WOH_GATES_WON, [0; 8]));
    }
    out
}

/// The undrawn talk targets (zone, owned row, name, LandSandBoat's spot,
/// server x, y, z; LandSandBoat's standard look 52).
pub const ACTORS: [(u16, u32, &str, [f32; 3]); 3] = [
    (
        WESTERN_ADOULIN,
        PORT_STORAGE,
        "Port Storage",
        PORT_STORAGE_SPOT,
    ),
    (KAMIHR_DRIFTS, ALPINE_TRAIL, "Alpine Trail", ALPINE_SPOT),
    (
        WOH_GATES,
        DARKENED_CREVICE,
        "Darkened Crevice",
        CREVICE_SPOT,
    ),
];

/// An undrawn actor's page off its step.
pub fn page(id: u32) -> Option<&'static str> {
    match id {
        PORT_STORAGE => Some(text::WAREHOUSE),
        ALPINE_TRAIL | DARKENED_CREVICE => Some(super::text::NOTHING_OUT_OF_ORDINARY),
        _ => None,
    }
}

/// ENGINE text.
pub mod text {
    /// Port Storage off its steps.
    pub const WAREHOUSE: &str = "A warehouse of the Couriers' Coalition.";
    /// 4-1-2's Port Storage without the set (LandSandBoat names it with
    /// its own message).
    pub const PROCURING: &str = "You are tasked with procuring four locks of manticore hair.";
}

#[cfg(test)]
pub(super) mod tests {
    use super::super::chapter_three_late::CRAWLING_CAVE;
    use super::*;

    /// `content/lsb/story-steps.tsv`'s row `r` checked against the served
    /// constants when it is one of these steps; `false` for the others.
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
            (SALVATION, "Crawling_Cave", SALVATION_EVENT) => {
                assert_eq!(r[7].parse::<i32>().unwrap(), SALVATION_ANSWER);
                assert_eq!(r[9], SOUL_SIPHON_KEY);
                (KAMIHR_DRIFTS, Some(CRAWLING_CAVE))
            }
            (GLIMMER_OF_PORTENT, "Levil", LEVIL_GLIMMER) => {
                assert_eq!(r[6], "256,0,255,0");
                assert_eq!(r[7], "1");
                (WESTERN_ADOULIN, Some(LEVIL))
            }
            (GLIMMER_OF_PORTENT, "Levil", LEVIL_DRIFTS)
            | (
                INTO_THE_FIRE | MELVIEN_DE_MALECROIX | COURIER_CATASTROPHE | DONE_AND_DELIVERED,
                "Levil",
                LEVIL_FIRE,
            )
            | (A_DAY_IN_THE_LIFE_OF_A_PIONEER, "Levil", LEVIL_PIONEER_WAIT)
            | (
                LIGHTING_THE_WAY | SAJJAKA | STUDYING_UP | A_VOW_OF_TRUTH | DARRCUILN | THE_GATES,
                "Levil",
                LEVIL_LIGHTING,
            ) => (WESTERN_ADOULIN, Some(LEVIL)),
            (MINISTERIAL_WHISPERS, "Levil", LEVIL_WHISPERS) => {
                assert_eq!(r[9], "500 bayld");
                (WESTERN_ADOULIN, Some(LEVIL))
            }
            (A_DAY_IN_THE_LIFE_OF_A_PIONEER, "Levil", LEVIL_PIONEER) => {
                assert_eq!(r[6], "0,0,292,1");
                (WESTERN_ADOULIN, Some(LEVIL))
            }
            (INTO_THE_FIRE, "Kipligg", KIPLIGG_FIRE) => {
                assert_eq!(r[6], "256,932,256");
                (WESTERN_ADOULIN, Some(KIPLIGG))
            }
            (MELVIEN_DE_MALECROIX | COURIER_CATASTROPHE, "Kipligg", KIPLIGG_MELVIEN) => {
                (WESTERN_ADOULIN, Some(KIPLIGG))
            }
            (DONE_AND_DELIVERED, "Kipligg", KIPLIGG_DELIVERED) => {
                assert_eq!(r[6], "256,99,3,0");
                (WESTERN_ADOULIN, Some(KIPLIGG))
            }
            (MINISTERIAL_WHISPERS, "Kipligg", KIPLIGG_WHISPERS) => (WESTERN_ADOULIN, Some(KIPLIGG)),
            (MELVIEN_DE_MALECROIX, "Port_Storage", PORT_STORAGE_MELVIEN) => {
                assert_eq!(r[6], "1623,1163,1615,1117,1629,1163,4");
                assert!(r[10].contains("85.578 30.5 180.64"));
                (WESTERN_ADOULIN, Some(PORT_STORAGE))
            }
            (COURIER_CATASTROPHE, "Port_Storage", PORT_STORAGE_DELIVERY) => {
                assert_eq!(r[6], "8,0,5,0");
                (WESTERN_ADOULIN, Some(PORT_STORAGE))
            }
            (LIGHTING_THE_WAY | STUDYING_UP, "Alpine_Trail", ALPINE_LIGHTING | ALPINE_STUDYING) => {
                assert_eq!(r[7].parse::<i32>().unwrap(), ALPINE_GOES);
                assert!(r[10].contains("306.42 -0.051 -24.974 199"));
                assert!(r[10].contains("-13.48 -1.047 488.863"));
                assert_eq!(
                    crate::gate_passages::SUMMIT_ARRIVAL,
                    ([306.42, -0.051, -24.974], 199)
                );
                (KAMIHR_DRIFTS, Some(ALPINE_TRAIL))
            }
            (LIGHTING_THE_WAY | STUDYING_UP, "zone-in", SUMMIT_LIGHTING | SUMMIT_STUDYING) => {
                assert!(r[10].contains("-8.495 0.454 487.467 12"));
                assert_eq!(crate::gate_passages::SUMMIT_BACK.1, 12);
                (MOUNT_KAMIHR, None)
            }
            (LIGHTING_THE_WAY | STUDYING_UP, "zone-in", 0) => (KAMIHR_DRIFTS, None),
            (SAJJAKA, "zone-in", LIBRARY_SAJJAKA) => (CELENNIA_MEMORIAL_LIBRARY, None),
            (A_VOW_OF_TRUTH, "zone-in", WOH_VOW) => (WOH_GATES, None),
            (DARRCUILN, "Darkened_Crevice", CREVICE_DARRCUILN) => {
                assert_eq!(r[9], TUFT_OF_GOLDEN_FUR);
                assert!(r[10].contains("185.752 27.311 240.72"));
                (WOH_GATES, Some(DARKENED_CREVICE))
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

    fn done(log: &[Event]) -> Vec<u8> {
        log.iter()
            .filter_map(|e| match e {
                Event::Mission(m) => Some(*m),
                _ => None,
            })
            .collect()
    }

    /// 3-6-4 to 4-1-5 walked on their actors, days and answers, each state
    /// valid and riding in the dusk entry.
    #[test]
    fn salvation_to_a_day_in_the_life_of_a_pioneer() {
        let mut r = at(SALVATION);
        let mut log = Vec::new();
        assert_eq!(r.four_key_items(), [SOUL_SIPHON_KEY]);
        assert!(r.mission_key_items().contains(&SOUL_SIPHON_KEY));
        let today = 1000;
        // Crawling Cave: 33, the answer 3 kept.
        let s = r.crawling_cave_four(today, &mut log).unwrap();
        assert_eq!(
            (s.event, s.keeps, s.otherwise.map(|o| o.mission())),
            (SALVATION_EVENT, Some(SALVATION_ANSWER), Some(SALVATION))
        );
        assert_eq!(r.mission(), GLIMMER_OF_PORTENT);
        assert!(log.contains(&Event::Note(LOST_SIPHON)));
        assert!(r.four_key_items().is_empty());
        r.validate().unwrap();
        let glimmer = r;
        assert_eq!(r.dusk_story(), Some([GLIMMER_OF_PORTENT, 0, 0, 0xe9, 0x03]));
        assert_eq!(
            r.furthest_story(),
            Some([super::super::chapter_three_late::LAST_FURTHEST, 0, 0, 0, 0])
        );
        // The same day: Levil's 152.
        assert_eq!(r.levil_four(today, &mut log).unwrap().event, LEVIL_DRIFTS);
        assert!(r.crawling_cave_four(today, &mut log).is_none());
        // The next: 154, the answer 1 kept.
        let s = r.levil_four(today + 1, &mut log).unwrap();
        assert_eq!(
            (s.event, s.params, s.otherwise),
            (LEVIL_GLIMMER, LEVIL_GLIMMER_PARAMS, Some(glimmer))
        );
        assert_eq!((r.mission(), r.mday), (INTO_THE_FIRE, 0));
        assert_eq!(r.levil_four(today, &mut log).unwrap().event, LEVIL_FIRE);
        // Kipligg: 155, then 162.
        let s = r.kipligg(&mut log).unwrap();
        assert_eq!((s.event, s.params), (KIPLIGG_FIRE, KIPLIGG_FIRE_PARAMS));
        assert_eq!(r.mission(), MELVIEN_DE_MALECROIX);
        assert_eq!(r.kipligg(&mut log).unwrap().params, KIPLIGG_MELVIEN_PARAMS);
        // Port Storage: 156, the hair asked for.
        let s = r.port_storage(0, &mut log).unwrap().unwrap();
        assert_eq!(
            (s.event, s.params[5], s.params[6]),
            (PORT_STORAGE_MELVIEN, 1163, 4)
        );
        assert_eq!(r.mission(), COURIER_CATASTROPHE);
        assert_eq!(r.kipligg(&mut log).unwrap().event, KIPLIGG_MELVIEN);
        // Without four locks: the page.
        assert_eq!(r.port_storage(3, &mut log), Err(text::PROCURING));
        let s = r.port_storage(5, &mut log).unwrap().unwrap();
        assert_eq!((s.event, s.take), (PORT_STORAGE_DELIVERY, Some(HAIR_SET)));
        assert_eq!(r.mission(), DONE_AND_DELIVERED);
        assert_eq!(r.port_storage(4, &mut log), Ok(None));
        assert_eq!(r.kipligg(&mut log).unwrap().event, KIPLIGG_DELIVERED);
        assert_eq!(r.mission(), MINISTERIAL_WHISPERS);
        assert_eq!(r.kipligg(&mut log).unwrap().event, KIPLIGG_WHISPERS);
        // Levil's 158: 500 bayld, the next day's `Timer`, must-zone.
        let bayld = r.bayld();
        assert_eq!(r.levil_four(today, &mut log).unwrap().event, LEVIL_WHISPERS);
        assert_eq!(r.bayld(), bayld + WHISPERS_BAYLD);
        assert_eq!(
            (r.mission(), r.status()),
            (A_DAY_IN_THE_LIFE_OF_A_PIONEER, MUST_ZONE)
        );
        r.validate().unwrap();
        assert!(r.kipligg(&mut log).is_none());
        // Not before the zone and the day.
        assert_eq!(
            r.levil_four(today + 5, &mut log).unwrap().event,
            LEVIL_PIONEER_WAIT
        );
        let s = r.arrive_four(EASTERN_ADOULIN, &mut log).unwrap();
        assert_eq!(s.event, 0);
        assert_eq!(r.status(), 0);
        assert!(r.arrive_four(WESTERN_ADOULIN, &mut log).is_none());
        assert_eq!(
            r.levil_four(today, &mut log).unwrap().event,
            LEVIL_PIONEER_WAIT
        );
        let s = r.levil_four(today + 1, &mut log).unwrap();
        assert_eq!((s.event, s.params), (LEVIL_PIONEER, LEVIL_PIONEER_PARAMS));
        assert_eq!((r.mission(), r.mday), (LIGHTING_THE_WAY, 0));
        r.validate().unwrap();
        assert_eq!(
            done(&log),
            [
                SALVATION,
                GLIMMER_OF_PORTENT,
                INTO_THE_FIRE,
                MELVIEN_DE_MALECROIX,
                COURIER_CATASTROPHE,
                DONE_AND_DELIVERED,
                MINISTERIAL_WHISPERS,
                A_DAY_IN_THE_LIFE_OF_A_PIONEER
            ]
        );
    }

    /// 4-2 to 4-2-4: the Alpine Trail up to Mount Kamihr and back, the
    /// library, Woh Gates and its Darkened Crevice; 4-3 stops.
    #[test]
    fn lighting_the_way_to_the_gates() {
        use crate::gate_passages as gp;
        let mut r = at(LIGHTING_THE_WAY);
        let mut log = Vec::new();
        assert!(r.arrive_four(KAMIHR_DRIFTS, &mut log).is_none());
        let before = r;
        let s = r.alpine_trail().unwrap();
        assert_eq!(
            (s.event, s.carry, s.carry_unless, s.keeps),
            (
                ALPINE_LIGHTING,
                Some(gp::SUMMIT_PASSAGE_INDEX),
                Some(before),
                Some(ALPINE_GOES)
            )
        );
        assert_eq!(r.status(), AWAY);
        r.validate().unwrap();
        let up = gp::by_index(gp::SUMMIT_PASSAGE_INDEX).unwrap();
        assert_eq!(
            (up.zone, up.id, up.arrival.zone),
            (KAMIHR_DRIFTS, ALPINE_TRAIL, MOUNT_KAMIHR)
        );
        assert!(r.arrive_four(KAMIHR_DRIFTS, &mut log).is_none());
        let s = r.arrive_four(MOUNT_KAMIHR, &mut log).unwrap();
        assert_eq!(
            (s.event, s.carry),
            (SUMMIT_LIGHTING, Some(gp::SUMMIT_RETURN_INDEX))
        );
        assert_eq!(
            gp::by_index(gp::SUMMIT_RETURN_INDEX).unwrap().arrival.zone,
            KAMIHR_DRIFTS
        );
        assert_eq!(r.status(), BACK);
        assert_eq!(r.dusk_story(), Some([LIGHTING_THE_WAY, BACK, 0, 0, 0]));
        // Back on the summit with nothing to do: carried down, no event.
        let mut stray = r;
        let s = stray.arrive_four(MOUNT_KAMIHR, &mut log).unwrap();
        assert_eq!((s.event, s.carry), (0, Some(gp::SUMMIT_RETURN_INDEX)));
        assert_eq!(stray, r);
        let s = r.arrive_four(KAMIHR_DRIFTS, &mut log).unwrap();
        assert_eq!(s.event, 0);
        assert_eq!((r.mission(), r.status()), (SAJJAKA, 0));
        assert!(r.alpine_trail().is_none());
        assert_eq!(r.levil_four(0, &mut log).unwrap().event, LEVIL_LIGHTING);
        assert!(r.arrive_four(KAMIHR_DRIFTS, &mut log).is_none());
        assert_eq!(
            r.arrive_four(CELENNIA_MEMORIAL_LIBRARY, &mut log)
                .unwrap()
                .event,
            LIBRARY_SAJJAKA
        );
        assert_eq!(r.mission(), STUDYING_UP);
        let s = r.alpine_trail().unwrap();
        assert_eq!(s.event, ALPINE_STUDYING);
        assert_eq!(
            r.arrive_four(MOUNT_KAMIHR, &mut log).unwrap().event,
            SUMMIT_STUDYING
        );
        r.arrive_four(KAMIHR_DRIFTS, &mut log).unwrap();
        assert_eq!(r.mission(), A_VOW_OF_TRUTH);
        assert!(r.darkened_crevice(&mut log).is_none());
        assert_eq!(r.arrive_four(WOH_GATES, &mut log).unwrap().event, WOH_VOW);
        assert_eq!(r.mission(), DARRCUILN);
        assert!(r.four_key_items().is_empty());
        assert_eq!(
            r.darkened_crevice(&mut log).unwrap().event,
            CREVICE_DARRCUILN
        );
        assert!(log.contains(&Event::Note(GOT_TUFT)));
        assert_eq!(r.mission(), THE_GATES);
        assert_eq!(r.four_key_items(), [TUFT_OF_GOLDEN_FUR]);
        assert!(r.mission_key_items().contains(&TUFT_OF_GOLDEN_FUR));
        assert_eq!(r.levil_four(0, &mut log).unwrap().event, LEVIL_LIGHTING);
        assert!(r.arrive_four(WOH_GATES, &mut log).is_none());
        // 4-3: in, out without a win and in again, then the win.
        assert!(!r.gates_battle_won());
        for _ in 0..2 {
            let step = r.darkened_crevice(&mut log).unwrap();
            assert_eq!((step.event, step.scene), (0, Some(GATES_IN)));
            assert!(r.arrive_four(WOH_GATES, &mut log).is_none());
            r.validate().unwrap();
        }
        assert!(r.gates_battle_won() && !r.gates_battle_wanted());
        r.validate().unwrap();
        assert!(r.darkened_crevice(&mut log).is_none());
        assert_eq!(
            r.arrive_four(WOH_GATES, &mut log).unwrap().event,
            WOH_GATES_WON
        );
        // 4-3-1.
        assert_eq!(r.mission(), MORIMAR);
        assert_eq!(r.alpine_trail().unwrap().event, ALPINE_MORIMAR);
        r.validate().unwrap();
        assert_eq!(
            r.arrive_four(MOUNT_KAMIHR, &mut log).unwrap().event,
            SUMMIT_MORIMAR
        );
        assert_eq!(r.mission(), A_NEW_FORCE_ARISES);
        assert_eq!(r.four_key_items(), [TUFT_OF_GOLDEN_FUR, PROTECTIVE_WARD]);
        assert!(r.alpine_trail().is_none());
        r.validate().unwrap();
        assert_eq!(crate::soa::mission_name(THE_GATES), Some("The Gates"));
        assert_eq!(
            done(&log),
            [
                LIGHTING_THE_WAY,
                SAJJAKA,
                STUDYING_UP,
                A_VOW_OF_TRUTH,
                DARRCUILN,
                THE_GATES,
                MORIMAR
            ]
        );
    }

    /// The dusk entry carries these missions (and 3-6-5's and 4-1-5's
    /// `Timer`) onto the capped record; bad bytes change nothing.
    #[test]
    fn the_dusk_entry_carries_chapter_four() {
        let capped = at(super::super::chapter_three_late::LAST_FURTHEST);
        for b in [
            [GLIMMER_OF_PORTENT, 0, 0, 0xe9, 0x03],
            [A_DAY_IN_THE_LIFE_OF_A_PIONEER, MUST_ZONE, 0, 2, 0],
            [LIGHTING_THE_WAY, BACK, 0, 0, 0],
            [THE_GATES, 0, 0, 0, 0],
            [THE_GATES, GATES_WON, 0, 0, 0],
            [MORIMAR, AWAY, 0, 0, 0],
            [COURIER_CATASTROPHE, 0, 0, 0, 0],
        ] {
            let r = capped.with_dusk_story(b);
            assert_eq!(r.dusk_story(), Some(b), "{b:?}");
            assert_eq!(r.mission(), b[0]);
        }
        for bad in [
            [INTO_THE_FIRE, 0, 0, 1, 0],
            [THE_GATES, 3, 0, 0, 0],
            [A_DAY_IN_THE_LIFE_OF_A_PIONEER, 2, 0, 0, 0],
            [LIGHTING_THE_WAY, 3, 0, 0, 0],
            [GLIMMER_OF_PORTENT, 0, 64, 0, 0],
            [A_NEW_FORCE_ARISES + 1, 0, 0, 0, 0],
        ] {
            assert_eq!(capped.with_dusk_story(bad), capped, "{bad:?}");
        }
    }

    /// The scenes are served where their areas are carried; the actors'
    /// rows are below LandSandBoat's.
    #[test]
    fn the_scenes_and_actors() {
        let s = scenes();
        assert_eq!(s.len(), 23);
        assert!(s.contains(&(MOUNT_KAMIHR, SUMMIT_LIGHTING, [0; 8])));
        assert!(s.contains(&(KAMIHR_DRIFTS, SALVATION_EVENT, [0; 8])));
        assert_eq!(PORT_STORAGE + 1, 17_825_965);
        assert_eq!(KIPLIGG + 1, 17_826_097);
        assert_eq!(ALPINE_TRAIL + 3, 17_871_242);
        assert_eq!(DARKENED_CREVICE + 1, 17_895_901);
        for (zone, id, _, _) in ACTORS {
            assert!(page(id).is_some());
            assert!(crate::soa::later_actor(zone, id), "{id:x}");
        }
    }
}
