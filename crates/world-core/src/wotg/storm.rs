//! re906: Wings of the Goddess missions 31 and 32 in Xarcabard [S]
//! (LandSandBoat's `31_Prelude_to_a_Storm.lua` and `32_Storms_Crescendo.lua`
//! read as references; every event id and parameter is its data, every
//! event is in the owned bank; the owned messages are Xarcabard [S]'s
//! 8272-8277 and 8281, LandSandBoat's `IDs.lua` numbers and comments).
//!
//! - **31, Prelude to a Storm**: Rally Point: Green 21 (status 1, the
//!   Magelight Signal Flare); **ENGINE**: the Spell-worked Snow behind it
//!   leads into Ghoyu's Reverie with the flare (LandSandBoat: "Instance is
//!   triggered at the Spell-Worked Snow", no instance), whose battle spends
//!   it; won, status 2, the reward tier by the minutes left (LandSandBoat's
//!   guess, `floor(minutes / 10) + 1`, 1-3: an Elixir, a Vile Elixir, a
//!   Vile Elixir +1) and LandSandBoat's `setPos` into Xarcabard [S], whose
//!   arrival plays 22 (its update reply served) and completes it once the
//!   reward fits. A lost battle: Rally Point: Green's 25 gives the flare
//!   again. Rally Point: Red says `REQUIRED_TO_DELIVER`.
//! - **32, Storm's Crescendo**: Rally Point: Blue 19 (status 1, the
//!   Alchemical Signal Flare; 26 gives it again); **ENGINE**: the
//!   Excavated Snow leads into Ghoyu's Reverie likewise; won, status 2 and
//!   the `setPos`, whose arrival plays 20 (3); Rally Point: Red 23 (4, a
//!   same-area re-entry), whose arrival plays 39 and completes it. Rally
//!   Point: Green says `FEDERATION_COMPLETE`.
//! - **33, Into the Beast's Maw**, is then current and waits for Castle
//!   Zvahl Baileys [S] (zone 138), which is not in the engine: its every
//!   step (the arrival 1, the Peculiar Glint 2, the Ornate Block 11, the
//!   Ghoyu's Reverie battle) is there. Rally Point: Red says
//!   `JOIN_ALLIED_FORCE`.
//!
//! Progress past Prelude to a Storm at status 0 rides in `.extras`' nation
//! entry ([`Progress::storm_story`]); the wings entry then holds Prelude to
//! a Storm at status 0, which v127-v132 validate and apply.
use super::*;
use crate::inventory::Item;

pub const STORMS_CRESCENDO: u8 = 31;
pub const INTO_THE_BEASTS_MAW: u8 = 32;
/// re906 (after re905 baked Castle Zvahl Baileys [S]): missions 34-37.
pub const THE_HUNTER_ENSNARED: u8 = 33;
pub const FLIGHT_OF_THE_LION: u8 = 34;
pub const FALL_OF_THE_HAWK: u8 = 35;
pub const DARKNESS_DESCENDS: u8 = 36;
/// Mission 37's area (LandSandBoat's `THRONE_ROOM_S`; [`super::dusk`]).
pub const THRONE_ROOM_S: u16 = crate::landscapes::THRONE_ROOM_S;
/// The last mission (at status 0, its variables zero) the wings entry
/// holds for v127-v132; a later one, or this one past status 0, rides in
/// the nation entry.
pub const LAST_WINGS: u8 = PRELUDE_TO_A_STORM;
/// Castle Zvahl Baileys [S]: missions 33 and 36 (re905 baked it).
pub const CASTLE_ZVAHL_BAILEYS_S: u16 = 138;
/// Mission 33's markers there (the owned rows, one below LandSandBoat's
/// `Peculiar_Glint` 17343243 and `Ornate_Block` 17343149) at
/// LandSandBoat's spots (engine frame).
pub const PECULIAR_GLINT: u32 = 0x0108_a30a;
pub const PECULIAR_GLINT_AT: [f32; 3] = [179.439, 24.056, 100.032];
pub const ORNATE_BLOCK: u32 = 0x0108_a2ac;
pub const ORNATE_BLOCK_AT: [f32; 3] = [177.834, 25.173, 102.199];
/// Mission 33's events, LandSandBoat's parameters and `setPos` points
/// (server frame and facing).
pub const MAW_ARRIVAL: u16 = 1;
pub const MAW_GLINT: u16 = 2;
pub const MAW_GLINT_PARAMS: [i32; 8] = [53, 23, 1756, 0, 0, 16_384_001, 0, 0];
pub const MAW_SECOND: u16 = 14;
pub const MAW_FLARE: u16 = 15;
pub const MAW_FLARE_AGAIN: u16 = 11;
pub const MAW_FLARE_AGAIN_PARAMS: [i32; 8] = [138, 0, 0, 0, 0, 0, 0, 0];
pub const MAW_DONE: u16 = 3;
pub const MAW_REENTRY: Reentry = Reentry {
    at: [183.405, -24.041, 100.041],
    rot: 126,
};
pub const MAW_RETURN: ([f32; 3], u8) = ([179.987, -24.046, 94.225], 194);
pub const DISTRESS_FLARE: &str = "Distress Signal Flare";
/// Missions 34-36's events.
pub const HUNTER_RALLY: u16 = 24;
pub const HUNTER_RALLY_PARAMS: [i32; 8] = [137, 23, 1756, 0, 65_863_679, 8_553_890, 4095, 0];
pub const LION_GATE: u16 = 10;
pub const LION_GATE_PARAMS: [i32; 8] = [98, 300, 200, 100, 0, 9_240_578, 0, 0];
pub const HAWK_ARRIVAL: u16 = 4;

/// Xarcabard [S]'s rally points and snow (the owned rows, one below
/// LandSandBoat's ids) at LandSandBoat's spots (engine frame, y up).
pub const RALLY_POINT_GREEN: u32 = 0x0108_9354;
pub const RALLY_GREEN_AT: [f32; 3] = [54.013, 23.402, -203.103];
pub const RALLY_POINT_BLUE: u32 = 0x0108_9353;
pub const RALLY_BLUE_AT: [f32; 3] = [135.783, 17.151, -23.819];
pub const SPELL_WORKED_SNOW: u32 = crate::gate_passages::SPELL_WORKED_SNOW;
pub const SPELL_WORKED_AT: [f32; 3] = [75.990, 24.249, -248.090];
pub const EXCAVATED_SNOW: u32 = crate::gate_passages::EXCAVATED_SNOW;
pub const EXCAVATED_AT: [f32; 3] = [147.791, 17.644, -14.919];
/// LandSandBoat's `setPos` into Xarcabard [S] after each instance, and
/// Rally Point: Red's after 23 (server frame and facing).
pub const PRELUDE_RETURN: ([f32; 3], u8) = ([96.77, -23.943, -277.87], 253);
pub const CRESCENDO_RETURN: ([f32; 3], u8) = ([138.527, -16.197, -30.414], 211);
pub const CRESCENDO_REENTRY: Reentry = Reentry {
    at: [-105.798, -25.522, -53.499],
    rot: 176,
};
/// The events and LandSandBoat's parameters.
pub const PRELUDE_GREEN: u16 = 21;
pub const PRELUDE_GREEN_PARAMS: [i32; 8] = [137, 300, 200, 100, 0, 6_553_620, 0, 0];
pub const PRELUDE_FLARE_AGAIN: u16 = 25;
pub const PRELUDE_FLARE_PARAMS: [i32; 8] = [137, 23, 2963, 0, 0, 0, 0, 0];
pub const PRELUDE_DONE: u16 = 22;
pub const CRESCENDO_BLUE: u16 = 19;
pub const CRESCENDO_FLARE_AGAIN: u16 = 26;
pub const CRESCENDO_FLARE_PARAMS: [i32; 8] = [137, 23, 2964, 0, 0, 0, 0, 0];
pub const CRESCENDO_ARRIVAL: u16 = 20;
pub const CRESCENDO_RED: u16 = 23;
pub const CRESCENDO_RED_PARAMS: [i32; 8] = [137, 5, 0, 0, 0, 0, 0, 0];
pub const CRESCENDO_DONE: u16 = 39;
/// Rally Point: Blue's 19 with the allegiance first.
pub fn crescendo_blue_params(allegiance: i32) -> [i32; 8] {
    [allegiance, 23, 1756, 400, 67_108_863, 659_255_957, 4905, 0]
}
/// Prelude to a Storm's rewards by tier (LandSandBoat's `rewardItems`).
pub const PRELUDE_REWARDS: [Item; 3] = [Item::Elixir, Item::VileElixir, Item::VileElixirPlusOne];
pub const MAGELIGHT_FLARE: &str = "Magelight Signal Flare";
pub const ALCHEMICAL_FLARE: &str = "Alchemical Signal Flare";

/// Xarcabard [S]'s messages as LandSandBoat quotes them (its `IDs.lua`
/// comments, GPL-3.0-or-later, see NOTICE) and the snow's ENGINE pages.
pub mod storm_text {
    pub const REQUIRED_TO_DELIVER: &str = "You are required to deliver word of Operation Snowstorm's commencement to the Windurstian and Bastokan forces. First, make your way to the Federation encampment.";
    pub const HELP_FEDERATION_PREPARE: &str = "You must help the Federation prepare for the operation. Head to the underground passage without delay!";
    pub const FEDERATION_COMPLETE: &str = "The Federation's preparations are now complete. Next, make your way to the Republic encampment.";
    pub const HELP_REPUBLIC_PREPARE: &str = "You must help the Republic prepare for the operation. Head to the underground passage without delay!";
    pub const COMPLETED_TASKS: &str = "You have completed your tasks with both Windurst and Bastok. Report back to the San d'Orian encampment.";
    pub const JOIN_ALLIED_FORCE: &str =
        "Join the Allied strike force in their storming of Castle Zvahl!";
    pub const RALLY_GREEN: &str = "Rally Point: Green.";
    pub const RALLY_BLUE: &str = "Rally Point: Blue.";
    pub const SNOW: &str = "The snow here has been disturbed.";
    pub const SPELL_WORKED_PASSAGE: &str =
        "The Magelight Signal Flare's glow reveals an underground passage beneath the snow.";
    pub const EXCAVATED_PASSAGE: &str =
        "The Alchemical Signal Flare's glow reveals an underground passage beneath the snow.";
    pub const GLINT_PASSAGE: &str =
        "The Distress Signal Flare lights a way down through the glint in the stones.";
    pub const PECULIAR_GLINT: &str = "Something glints between the stones.";
    pub const ORNATE_BLOCK: &str = "An ornately carved block of stone.";
}

impl Progress {
    /// re906: missions 31-33's variables where they are used.
    pub(super) fn storm_vars_fit(self, m: u8) -> bool {
        let plain = self.day == 0 && self.petition == 0;
        match m {
            PRELUDE_TO_A_STORM => {
                plain
                    && self.flags & !BUG_SPENT == 0
                    && (self.flags == 0 || self.status == 1)
                    && if self.status == 2 {
                        (1..=3).contains(&self.option)
                    } else {
                        self.option == 0
                    }
            }
            STORMS_CRESCENDO => {
                plain
                    && self.option == 0
                    && self.flags & !BUG_SPENT == 0
                    && (self.flags == 0 || self.status == 1)
            }
            // re906: mission 33's flare spent only at status 4.
            INTO_THE_BEASTS_MAW => {
                plain
                    && self.option == 0
                    && self.flags & !BUG_SPENT == 0
                    && (self.flags == 0 || self.status == 4)
            }
            // Missions 37 and 38 ([`super::dusk`]).
            m if m >= DARKNESS_DESCENDS => self.dusk_vars_fit(m),
            _ => plain && self.option == 0 && self.flags == 0,
        }
    }
    /// re906: the progress `.extras`' nation entry holds (bytes 0-3): a
    /// mission past Prelude to a Storm, or that one past status 0.
    pub fn storm_story(self) -> Option<[u8; 4]> {
        let m = self.mission?;
        let used = m > LAST_WINGS
            || (m == LAST_WINGS && (self.status != 0 || self.option != 0 || self.flags != 0));
        // Past what the builds before the dusk entry read here: Darkness
        // Descends at status 0 (the rest in the dusk entry).
        if self.dusk_story().is_some() {
            return Some([LAST_NATION, 0, 0, 0]);
        }
        used.then_some([m, self.status, self.option, self.flags])
    }
    /// re906: the nation entry's bytes (`world_host::extras`): the WotG
    /// part ([`Progress::storm_story`]) and the Crystal War quests'
    /// (`crystal_war::Log::nation_story`); `None` when neither is used.
    pub fn nation_story(self) -> Option<[u8; 12]> {
        let storm = self.storm_story();
        if storm.is_none() && !self.quests.nation_used() {
            return None;
        }
        let mut b = [0; 12];
        if let Some(s) = storm {
            b[..4].copy_from_slice(&s);
        }
        b[4..].copy_from_slice(&self.quests.nation_story());
        Some(b)
    }
    /// re906: the progress with its nation entry applied: the WotG part
    /// only onto Prelude to a Storm at status 0 with no variables (as the
    /// wings entry holds a later state), the quests' only onto a log
    /// holding none of them; each only when valid, else unchanged.
    pub fn with_nation_story(self, b: [u8; 12], keys: &KeyItems) -> Self {
        let mut p = self;
        if b[..4] != [0; 4] {
            if self.mission != Some(LAST_WINGS)
                || self.status != 0
                || self.option != 0
                || self.flags != 0
                || self.day != 0
            {
                return self;
            }
            p = Self {
                mission: Some(b[0]),
                status: b[1],
                option: b[2],
                flags: b[3],
                ..p
            };
            if p.storm_story() != Some([b[0], b[1], b[2], b[3]]) || p.validate(keys).is_err() {
                return self;
            }
        }
        let quests = p.quests.with_nation_story(b[4..].try_into().unwrap());
        if quests.nation_story()[..] != b[4..] && b[4..] != [0; 8] {
            return self;
        }
        let r = Self { quests, ..p };
        if r.validate(keys).is_err() {
            return self;
        }
        r
    }
    /// re906: the rally points and snow of Xarcabard [S] on missions 31-33
    /// (`actor` the owned row). `None`: nothing (LandSandBoat's sections
    /// inactive).
    pub fn storm_rally(&mut self, keys: &KeyItems, actor: u32) -> Option<Step> {
        let m = self.later(keys)?;
        let z = XARCABARD_S;
        let a = i32::from(self.quests.allegiance());
        let spent = self.flags & BUG_SPENT != 0;
        Some(match (m, actor) {
            (PRELUDE_TO_A_STORM, RALLY_POINT_GREEN) => match self.status {
                0 => {
                    self.status = 1;
                    Step {
                        notes: vec!["Obtained key item: Magelight Signal Flare."],
                        ..Self::play(z, PRELUDE_GREEN, Some(PRELUDE_GREEN_PARAMS))
                    }
                }
                1 if spent => {
                    self.flags &= !BUG_SPENT;
                    Step {
                        notes: vec!["Obtained key item: Magelight Signal Flare."],
                        ..Self::play(z, PRELUDE_FLARE_AGAIN, Some(PRELUDE_FLARE_PARAMS))
                    }
                }
                1 => Self::page(storm_text::HELP_FEDERATION_PREPARE),
                _ => return None,
            },
            (PRELUDE_TO_A_STORM, RALLY_POINT_RED) => Self::page(storm_text::REQUIRED_TO_DELIVER),
            // ENGINE-AUTHORED: the way into Ghoyu's Reverie.
            (PRELUDE_TO_A_STORM, SPELL_WORKED_SNOW) if self.status == 1 && !spent => Step {
                passage: Some(crate::gate_passages::PRELUDE_SNOW_INDEX),
                ..Self::page(storm_text::SPELL_WORKED_PASSAGE)
            },
            (STORMS_CRESCENDO, RALLY_POINT_GREEN) => Self::page(storm_text::FEDERATION_COMPLETE),
            (STORMS_CRESCENDO, RALLY_POINT_BLUE) => match self.status {
                0 => {
                    self.status = 1;
                    Step {
                        notes: vec!["Obtained key item: Alchemical Signal Flare."],
                        ..Self::play(z, CRESCENDO_BLUE, Some(crescendo_blue_params(a)))
                    }
                }
                // LandSandBoat's `Timer` is never set: the flare at once.
                1 if spent => {
                    self.flags &= !BUG_SPENT;
                    Step {
                        notes: vec!["Obtained key item: Alchemical Signal Flare."],
                        ..Self::play(z, CRESCENDO_FLARE_AGAIN, Some(CRESCENDO_FLARE_PARAMS))
                    }
                }
                1 => Self::page(storm_text::HELP_REPUBLIC_PREPARE),
                3 => Self::page(storm_text::COMPLETED_TASKS),
                _ => return None,
            },
            (STORMS_CRESCENDO, RALLY_POINT_RED) if self.status == 3 => {
                self.status = 4;
                Step {
                    reenter: Some(CRESCENDO_REENTRY),
                    ..Self::play(z, CRESCENDO_RED, Some(CRESCENDO_RED_PARAMS))
                }
            }
            // ENGINE-AUTHORED: the way into Ghoyu's Reverie.
            (STORMS_CRESCENDO, EXCAVATED_SNOW) if self.status == 1 && !spent => Step {
                passage: Some(crate::gate_passages::CRESCENDO_SNOW_INDEX),
                ..Self::page(storm_text::EXCAVATED_PASSAGE)
            },
            (INTO_THE_BEASTS_MAW, RALLY_POINT_RED) => Self::page(storm_text::JOIN_ALLIED_FORCE),
            // re906: mission 33 in Castle Zvahl Baileys [S].
            (INTO_THE_BEASTS_MAW, PECULIAR_GLINT) if self.status == 1 => {
                self.status = 2;
                Step {
                    reenter: Some(MAW_REENTRY),
                    ..Self::play(CASTLE_ZVAHL_BAILEYS_S, MAW_GLINT, Some(MAW_GLINT_PARAMS))
                }
            }
            // ENGINE-AUTHORED: the way into Ghoyu's Reverie (LandSandBoat's
            // note: "Entry Event 6 ... sent to Ghoyu's Reverie").
            (INTO_THE_BEASTS_MAW, PECULIAR_GLINT) if self.status == 4 && !spent => Step {
                passage: Some(crate::gate_passages::MAW_GLINT_INDEX),
                ..Self::page(storm_text::GLINT_PASSAGE)
            },
            // LandSandBoat's `Timer` is never set: the flare at once.
            (INTO_THE_BEASTS_MAW, ORNATE_BLOCK) if self.status == 4 && spent => {
                self.flags &= !BUG_SPENT;
                Step {
                    notes: vec!["Obtained key item: Distress Signal Flare."],
                    ..Self::play(
                        CASTLE_ZVAHL_BAILEYS_S,
                        MAW_FLARE_AGAIN,
                        Some(MAW_FLARE_AGAIN_PARAMS),
                    )
                }
            }
            // Mission 34: Rally Point: Red's 24 completes it.
            (THE_HUNTER_ENSNARED, RALLY_POINT_RED) => {
                self.advance(z, HUNTER_RALLY, Some(HUNTER_RALLY_PARAMS), Vec::new())
            }
            // ENGINE text: mission 37 is in the Throne Room [S].
            (DARKNESS_DESCENDS, RALLY_POINT_RED) => Self::page(dusk_text::THRONE_ROOM_AHEAD),
            _ => return None,
        })
    }
    /// re906: the arrivals of missions 31 and 32 in Xarcabard [S].
    pub(super) fn storm_arrival(&mut self, m: u8, zone: u16) -> Option<Step> {
        // Mission 37 in the Throne Room [S].
        if zone == THRONE_ROOM_S {
            return self.dusk_arrival(m);
        }
        // re906: missions 33 and 36 in Castle Zvahl Baileys [S].
        if zone == CASTLE_ZVAHL_BAILEYS_S {
            let z = zone;
            return match (m, self.status) {
                (INTO_THE_BEASTS_MAW, 0) => {
                    self.status = 1;
                    Some(Self::play(z, MAW_ARRIVAL, None))
                }
                (INTO_THE_BEASTS_MAW, 2) => {
                    self.status = 3;
                    Some(Step {
                        reenter: Some(MAW_REENTRY),
                        ..Self::play(z, MAW_SECOND, None)
                    })
                }
                (INTO_THE_BEASTS_MAW, 3) => {
                    self.status = 4;
                    Some(Step {
                        notes: vec!["Obtained key item: Distress Signal Flare."],
                        ..Self::play(z, MAW_FLARE, None)
                    })
                }
                (INTO_THE_BEASTS_MAW, 5) => Some(self.advance(z, MAW_DONE, None, Vec::new())),
                (FALL_OF_THE_HAWK, _) => Some(self.advance(z, HAWK_ARRIVAL, None, Vec::new())),
                _ => None,
            };
        }
        if zone != XARCABARD_S {
            return None;
        }
        match (m, self.status) {
            (PRELUDE_TO_A_STORM, 2) => {
                let item = PRELUDE_REWARDS
                    .get(usize::from(self.option).wrapping_sub(1))
                    .copied()?;
                let mut step = self.advance(zone, PRELUDE_DONE, None, Vec::new());
                step.give = Some(item);
                step.page = format!("Obtained: {}.", item.label());
                Some(step)
            }
            (STORMS_CRESCENDO, 2) => {
                self.status = 3;
                Some(Self::play(zone, CRESCENDO_ARRIVAL, None))
            }
            (STORMS_CRESCENDO, 4) => Some(self.advance(zone, CRESCENDO_DONE, None, Vec::new())),
            _ => None,
        }
    }
    /// re906: whether mission 31's or 32's Ghoyu's Reverie battle opens on
    /// arrival (status 1, the flare held).
    pub fn storm_battle_wanted(self, keys: &KeyItems, mission: u8) -> bool {
        battle_status(mission).is_some_and(|s| self.status == s)
            && self.later(keys) == Some(mission)
            && self.flags & BUG_SPENT == 0
    }
    /// re906: whether that battle was entered (the flare spent, not won).
    pub fn storm_battle_entered(self, keys: &KeyItems, mission: u8) -> bool {
        battle_status(mission).is_some_and(|s| self.status == s)
            && self.later(keys) == Some(mission)
            && self.flags & BUG_SPENT != 0
    }
    /// re906: entering it spends the flare.
    pub fn spend_flare(&mut self) {
        self.flags |= BUG_SPENT;
    }
    /// re906: that battle won with `minutes` of its time left: status 2
    /// (mission 31 with its reward tier).
    pub fn storm_battle_won(&mut self, keys: &KeyItems, mission: u8, minutes: u32) -> bool {
        if !self.storm_battle_entered(keys, mission) {
            return false;
        }
        self.status += 1;
        self.flags &= !BUG_SPENT;
        if mission == PRELUDE_TO_A_STORM {
            self.option = (minutes / 10 + 1).clamp(1, 3) as u8;
        }
        true
    }
    /// re906: missions 31 and 32's flares held.
    pub(super) fn storm_key_items(self, m: u8, out: &mut Vec<&'static str>) {
        let held = self.status == 1 && self.flags & BUG_SPENT == 0;
        if m == PRELUDE_TO_A_STORM && held {
            out.push(MAGELIGHT_FLARE);
        }
        if m == STORMS_CRESCENDO && held {
            out.push(ALCHEMICAL_FLARE);
        }
        // re906: mission 33's (given at status 4, spent entering).
        if m == INTO_THE_BEASTS_MAW && self.status == 4 && self.flags & BUG_SPENT == 0 {
            out.push(DISTRESS_FLARE);
        }
    }
    /// re906: the Bulwark Gate on mission 35 (10 completes it).
    pub(super) fn lion_gate(&mut self) -> Step {
        self.advance(
            SAUROMUGUE_CHAMPAIGN_S,
            LION_GATE,
            Some(LION_GATE_PARAMS),
            Vec::new(),
        )
    }
}

/// re906: the status at which mission `m`'s Ghoyu's Reverie battle is
/// fought (31 and 32: 1; 33: 4).
fn battle_status(m: u8) -> Option<u8> {
    match m {
        PRELUDE_TO_A_STORM | STORMS_CRESCENDO => Some(1),
        INTO_THE_BEASTS_MAW => Some(4),
        _ => None,
    }
}

/// re906: missions 31 and 32's owned events with the parameters the engine
/// sends (San d'Oria allegiance; the certification candidates).
pub fn storm_scenes() -> Vec<(u16, u16, [i32; 8])> {
    let x = XARCABARD_S;
    [
        (x, PRELUDE_GREEN, PRELUDE_GREEN_PARAMS),
        (x, PRELUDE_FLARE_AGAIN, PRELUDE_FLARE_PARAMS),
        (x, PRELUDE_DONE, [0; 8]),
        (x, CRESCENDO_BLUE, crescendo_blue_params(1)),
        (x, CRESCENDO_FLARE_AGAIN, CRESCENDO_FLARE_PARAMS),
        (x, CRESCENDO_ARRIVAL, [0; 8]),
        (x, CRESCENDO_RED, CRESCENDO_RED_PARAMS),
        (x, CRESCENDO_DONE, [0; 8]),
        // re906: missions 33-36.
        (CASTLE_ZVAHL_BAILEYS_S, MAW_ARRIVAL, [0; 8]),
        (CASTLE_ZVAHL_BAILEYS_S, MAW_GLINT, MAW_GLINT_PARAMS),
        (CASTLE_ZVAHL_BAILEYS_S, MAW_SECOND, [0; 8]),
        (CASTLE_ZVAHL_BAILEYS_S, MAW_FLARE, [0; 8]),
        (
            CASTLE_ZVAHL_BAILEYS_S,
            MAW_FLARE_AGAIN,
            MAW_FLARE_AGAIN_PARAMS,
        ),
        (CASTLE_ZVAHL_BAILEYS_S, MAW_DONE, [0; 8]),
        (x, HUNTER_RALLY, HUNTER_RALLY_PARAMS),
        (SAUROMUGUE_CHAMPAIGN_S, LION_GATE, LION_GATE_PARAMS),
        (CASTLE_ZVAHL_BAILEYS_S, HAWK_ARRIVAL, [0; 8]),
    ]
    .into_iter()
    // Mission 37.
    .chain(dusk_scenes())
    .chain(epilogue_scenes())
    .collect()
}

#[cfg(test)]
#[path = "storm_tests.rs"]
mod tests;
