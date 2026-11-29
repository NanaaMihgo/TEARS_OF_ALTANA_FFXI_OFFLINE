//! Wings of the Goddess mission 37, Darkness Descends, in the Throne Room
//! [S] (LandSandBoat's `37_Darkness_Descends.lua` read as a reference; its
//! event ids, parameters and `setPos` are its data, both events are in the
//! owned bank).
//!
//! - Any arrival in the Throne Room [S] at status 0 plays 8 (its update
//!   reply for option 5 as the parameters) and sets status 1.
//! - **ENGINE-AUTHORED**: LandSandBoat finishes a battlefield event 32001
//!   whose battlefield it does not have (`TODO: 'battlefieldWin' local var
//!   should be set`; its `mob_groups` list the zone's Shadow Lord without a
//!   pool or a position). At status 1 the hall's own door (the owned row
//!   "Throne Room", one below LandSandBoat's `_4c1`) leads into the first
//!   arena of the zone (a same-area re-entry), where the Shadow Lord stands
//!   at the zone's own first row (`quest_spawns`, the engine's level 75
//!   notorious profile; `instance_battles::Kind::Darkness`). His defeat
//!   wins it: status 2 and LandSandBoat's `setPos` before the door. The
//!   time limit or the character's fall loses it; the door leads in again.
//! - The arrival at status 2 plays 10 and completes the mission.
//!
//! **Mission 38, Adieu, Lilisette**, is then current and stops: its gate
//! (`meetsMission38Reqs`) is one of Face of the Future, Bonds of Mythril
//! and At Journey's End, none of which the engine has yet. The Lion Springs
//! door says so.
//!
//! Progress past Darkness Descends at status 0 rides in `.extras`' dusk
//! entry ([`Progress::dusk_story`]); the nation entry then holds Darkness
//! Descends at status 0, which the builds before this one validate and
//! apply.
use super::*;

/// LandSandBoat's `xi.mission.id.wotg.ADIEU_LILISETTE`.
pub const ADIEU_LILISETTE: u8 = 37;
/// The last mission (at status 0, its variables zero) the nation entry
/// holds for the builds before this one; a later one, or this one past
/// status 0, rides in the dusk entry.
pub const LAST_NATION: u8 = DARKNESS_DESCENDS;
/// Mission 37's events and LandSandBoat's update replies (option 5) as
/// their parameters. ENGINE: 10's reply names the character's face and
/// equipment models; the engine sends the zone and zeros.
pub const DARKNESS_ARRIVAL: u16 = 8;
pub const DARKNESS_ARRIVAL_PARAMS: [i32; 8] = [1, 23, 1756, 470, 470, 848, 0, 0];
pub const DARKNESS_DONE: u16 = 10;
pub const DARKNESS_DONE_PARAMS: [i32; 8] = [156, 0, 0, 0, 0, 0, 0, 0];
/// The hall's door (the owned row, one below LandSandBoat's `_4c1` "Throne
/// Room") at LandSandBoat's spot on the owned floor (engine frame, y up).
pub const THRONE_DOOR: u32 = 0x0109_c053;
pub const THRONE_DOOR_AT: [f32; 3] = [-115.849, 6.1, 0.0];
/// The Shadow Lord (the zone's own first row; LandSandBoat's id).
pub const SHADOW_LORD_S: u32 = 0x0109_c001;
/// ENGINE-AUTHORED: where the door puts the character in the first arena
/// (server frame; inside its Ore Door `_4c2`, on the owned floor).
pub const THRONE_ARENA_ENTRY: Reentry = Reentry {
    at: [-445.0, -167.2, -240.0],
    rot: 128,
};
/// The arenas lie west of this x; the hall east of it.
pub const THRONE_ARENA_X: f32 = -300.0;
/// LandSandBoat's `setPos(-90.854, -5.75, -0.009, 129)` after the battle.
pub const DARKNESS_RETURN: Reentry = Reentry {
    at: [-90.854, -5.75, -0.009],
    rot: 129,
};

/// The Throne Room [S]'s pages (ENGINE text).
pub mod dusk_text {
    pub const THRONE_DOOR: &str = "The great door of the throne room.";
    pub const THRONE_DOOR_OPENS: &str =
        "The door grinds open. The Shadow Lord waits in the darkness beyond.";
    /// Xarcabard [S]'s Rally Point: Red on mission 37.
    pub const THRONE_ROOM_AHEAD: &str =
        "The Allied strike force has broken into Castle Zvahl. The throne room lies beyond the keep.";
    /// The stop: mission 38's gate quests are not in the engine.
    pub const ADIEU_WAITS: &str =
        "(Adieu, Lilisette waits for Face of the Future, Bonds of Mythril or At Journey's End, which are not yet in this world.)";
}

impl Progress {
    /// Mission 37's and 38's variables: only the arena mark, at status 1.
    pub(super) fn dusk_vars_fit(self, m: u8) -> bool {
        let plain = self.day == 0 && self.petition == 0 && self.option == 0;
        match m {
            DARKNESS_DESCENDS => {
                plain && self.flags & !BUG_SPENT == 0 && (self.flags == 0 || self.status == 1)
            }
            _ => plain && self.flags == 0,
        }
    }
    /// The progress `.extras`' dusk entry holds: a mission past Darkness
    /// Descends, or that one past status 0.
    pub fn dusk_story(self) -> Option<[u8; 4]> {
        let m = self.mission?;
        let used = m > LAST_NATION || (m == LAST_NATION && (self.status != 0 || self.flags != 0));
        used.then_some([m, self.status, self.option, self.flags])
    }
    /// The progress with its dusk entry applied: only onto Darkness
    /// Descends at status 0 with no variables (as the nation entry holds a
    /// later state), and only when valid; else unchanged.
    pub fn with_dusk_story(self, b: [u8; 4], keys: &KeyItems) -> Self {
        if b == [0; 4]
            || self.mission != Some(LAST_NATION)
            || self.status != 0
            || self.option != 0
            || self.flags != 0
            || self.day != 0
        {
            return self;
        }
        let p = Self {
            mission: Some(b[0]),
            status: b[1],
            option: b[2],
            flags: b[3],
            ..self
        };
        if p.dusk_story() != Some(b) || p.validate(keys).is_err() {
            return self;
        }
        p
    }
    /// The Throne Room [S]'s door on mission 37 at status 1: the way into
    /// the arena (ENGINE-AUTHORED). `None`: the door does nothing.
    pub fn throne_door(&mut self, keys: &KeyItems) -> Option<Step> {
        if self.later(keys) != Some(DARKNESS_DESCENDS) || self.status != 1 {
            return None;
        }
        self.flags |= BUG_SPENT;
        Some(Step {
            zone: THRONE_ROOM_S,
            reenter: Some(THRONE_ARENA_ENTRY),
            ..Self::page(dusk_text::THRONE_DOOR_OPENS)
        })
    }
    /// Mission 37's arrivals in the Throne Room [S].
    pub(super) fn dusk_arrival(&mut self, m: u8) -> Option<Step> {
        let z = THRONE_ROOM_S;
        match (m, self.status) {
            (DARKNESS_DESCENDS, 0) => {
                self.status = 1;
                Some(Self::play(
                    z,
                    DARKNESS_ARRIVAL,
                    Some(DARKNESS_ARRIVAL_PARAMS),
                ))
            }
            (DARKNESS_DESCENDS, 2) => {
                Some(self.advance(z, DARKNESS_DONE, Some(DARKNESS_DONE_PARAMS), Vec::new()))
            }
            _ => None,
        }
    }
    /// Whether mission 37's battle is entered (the door taken, not yet won
    /// or lost): it opens on the arrival in the arena and stands again
    /// after a restore there.
    pub fn darkness_battle_entered(self, keys: &KeyItems) -> bool {
        self.later(keys) == Some(DARKNESS_DESCENDS)
            && self.status == 1
            && self.flags & BUG_SPENT != 0
    }
    /// The battle won: status 2.
    pub fn darkness_battle_won(&mut self, keys: &KeyItems) -> bool {
        if !self.darkness_battle_entered(keys) {
            return false;
        }
        self.status = 2;
        self.flags &= !BUG_SPENT;
        true
    }
    /// The battle lost, or the arena left: the door leads in again.
    pub fn darkness_battle_left(&mut self, keys: &KeyItems) {
        if self.darkness_battle_entered(keys) {
            self.flags &= !BUG_SPENT;
        }
    }
}

/// Mission 37's owned events with the parameters the engine sends (the
/// certification candidates).
pub fn dusk_scenes() -> Vec<(u16, u16, [i32; 8])> {
    vec![
        (THRONE_ROOM_S, DARKNESS_ARRIVAL, DARKNESS_ARRIVAL_PARAMS),
        (THRONE_ROOM_S, DARKNESS_DONE, DARKNESS_DONE_PARAMS),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys() -> KeyItems {
        let mut k = KeyItems::default();
        k.grant(KeyItem::PureWhiteFeather);
        k
    }
    fn at(mission: u8, status: u8) -> Progress {
        Progress {
            mission: Some(mission),
            status,
            ..Progress::default()
        }
    }

    #[test]
    fn mission_thirty_seven_walks_the_throne_room_and_its_battle() {
        let k = keys();
        let mut p = at(DARKNESS_DESCENDS, 0);
        assert!(p.validate(&k).is_ok());
        // The door does nothing before the arrival's scene.
        let mut early = p;
        assert_eq!(early.throne_door(&k), None);
        assert!(p
            .arrive(&k, Some(CASTLE_ZVAHL_BAILEYS_S), CASTLE_ZVAHL_BAILEYS_S)
            .is_none());
        let s = p.arrive(&k, Some(155), THRONE_ROOM_S).unwrap();
        assert_eq!(
            (s.zone, s.event, s.params, s.completed),
            (
                THRONE_ROOM_S,
                DARKNESS_ARRIVAL,
                Some(DARKNESS_ARRIVAL_PARAMS),
                None
            )
        );
        assert_eq!((p.mission, p.status), (Some(DARKNESS_DESCENDS), 1));
        // Another arrival at status 1 plays nothing.
        assert!(p.arrive(&k, Some(155), THRONE_ROOM_S).is_none());
        assert!(!p.darkness_battle_entered(&k));
        // The door leads into the arena (a same-area re-entry, no event).
        let s = p.throne_door(&k).unwrap();
        assert_eq!((s.event, s.reenter), (0, Some(THRONE_ARENA_ENTRY)));
        assert!(p.darkness_battle_entered(&k) && p.validate(&k).is_ok());
        assert_eq!(p.dusk_story(), Some([DARKNESS_DESCENDS, 1, 0, BUG_SPENT]));
        // Lost: the door leads in again.
        let mut lost = p;
        lost.darkness_battle_left(&k);
        assert!(!lost.darkness_battle_entered(&k) && !lost.darkness_battle_won(&k));
        assert!(lost.throne_door(&k).is_some());
        // Won: status 2, and the arrival before the door completes it.
        assert!(p.darkness_battle_won(&k) && !p.darkness_battle_won(&k));
        assert_eq!((p.status, p.flags), (2, 0));
        let mut after = p;
        assert_eq!(after.throne_door(&k), None);
        let s = p.arrive(&k, Some(THRONE_ROOM_S), THRONE_ROOM_S).unwrap();
        assert_eq!(
            (s.event, s.params, s.completed),
            (
                DARKNESS_DONE,
                Some(DARKNESS_DONE_PARAMS),
                Some(DARKNESS_DESCENDS)
            )
        );
        assert_eq!((p.mission, p.status), (Some(ADIEU_LILISETTE), 0));
        assert!(p.validate(&k).is_ok());
        assert_eq!(mission_name(ADIEU_LILISETTE), Some("Adieu, Lilisette"));
        // Mission 38 stops at the Lion Springs door.
        let s = p.lion_springs(&k).unwrap();
        assert_eq!((s.event, s.page.as_str()), (0, dusk_text::ADIEU_WAITS));
        assert_eq!(p.mission, Some(ADIEU_LILISETTE));
    }

    #[test]
    fn the_dusk_story_rides_past_the_nation_entry() {
        let k = keys();
        // At status 0 the nation entry holds it all.
        let p = at(DARKNESS_DESCENDS, 0);
        assert_eq!(p.dusk_story(), None);
        assert_eq!(p.storm_story(), Some([DARKNESS_DESCENDS, 0, 0, 0]));
        for p in [
            at(DARKNESS_DESCENDS, 1),
            Progress {
                flags: BUG_SPENT,
                ..at(DARKNESS_DESCENDS, 1)
            },
            at(DARKNESS_DESCENDS, 2),
            at(ADIEU_LILISETTE, 0),
        ] {
            assert!(p.validate(&k).is_ok());
            let d = p.dusk_story().unwrap();
            // The nation entry holds what the older builds know.
            assert_eq!(p.storm_story(), Some([DARKNESS_DESCENDS, 0, 0, 0]));
            let older = at(DARKNESS_DESCENDS, 0);
            assert_eq!(older.with_dusk_story(d, &k), p);
            // Only onto the state the nation entry left.
            assert_eq!(
                at(FALL_OF_THE_HAWK, 0).with_dusk_story(d, &k),
                at(FALL_OF_THE_HAWK, 0)
            );
            assert_eq!(
                at(DARKNESS_DESCENDS, 1).with_dusk_story(d, &k),
                at(DARKNESS_DESCENDS, 1)
            );
        }
        // Invalid bytes change nothing.
        let older = at(DARKNESS_DESCENDS, 0);
        for bad in [
            [0, 0, 0, 0],
            [DARKNESS_DESCENDS, 0, 0, 0],
            [DARKNESS_DESCENDS, 3, 0, 0],
            [DARKNESS_DESCENDS, 2, 0, BUG_SPENT],
            [ADIEU_LILISETTE, 1, 0, 0],
            [ADIEU_LILISETTE + 1, 0, 0, 0],
            [FALL_OF_THE_HAWK, 0, 0, 0],
        ] {
            assert_eq!(older.with_dusk_story(bad, &k), older, "{bad:?}");
        }
        assert!(at(ADIEU_LILISETTE + 1, 0).validate(&k).is_err());
        assert!(dusk_scenes()
            .iter()
            .all(|(z, _, _)| crate::warp_network::carried(*z)));
    }
}
