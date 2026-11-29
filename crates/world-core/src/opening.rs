//! New-character opening cutscenes: which zone event a nation's starting
//! zone plays the first time a new character enters the world (Gate E1).
//!
//! The event ids come from the owned data of each starting zone (the one
//! event per zone that reaches the nation's opening narration). Which of a
//! nation's city zones a character starts in is the engine's choice (the
//! client starts whatever the server names): `Campaign::start()` picks
//! South San d'Oria, Bastok Markets and Windurst Woods.
use crate::campaign::Campaign;

/// One opening: the zone (area ordinal) and its event id.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Opening {
    pub zone: u16,
    pub event: u16,
}

/// Every starting zone's opening event, by zone number.
pub const OPENINGS: [Opening; 9] = [
    Opening {
        zone: 230,
        event: 503,
    }, // South San d'Oria
    Opening {
        zone: 231,
        event: 535,
    }, // North San d'Oria
    Opening {
        zone: 232,
        event: 500,
    }, // Port San d'Oria
    Opening {
        zone: 234,
        event: 1,
    }, // Bastok Mines
    Opening {
        zone: 235,
        event: 0,
    }, // Bastok Markets
    Opening {
        zone: 236,
        event: 1,
    }, // Port Bastok
    Opening {
        zone: 238,
        event: 531,
    }, // Windurst Waters
    Opening {
        zone: 240,
        event: 305,
    }, // Port Windurst
    Opening {
        zone: 241,
        event: 367,
    }, // Windurst Woods
];

/// The opening event of a starting zone (area ordinal), if it is one.
pub fn event_for_zone(zone: u32) -> Option<u16> {
    OPENINGS
        .iter()
        .find(|o| u32::from(o.zone) == zone)
        .map(|o| o.event)
}

/// The opening for the area a new character enters: its scene id and
/// area ordinal (`area::Binding`). The ordinal decides; the scene is
/// checked only where the engine knows the starting scene (South San
/// d'Oria), so a different bundle of another zone with the same ordinal
/// does not play it.
pub fn event_for(scene: u64, area_ordinal: u16) -> Option<Opening> {
    let opening = *OPENINGS.iter().find(|o| o.zone == area_ordinal)?;
    if area_ordinal == 230 && scene != crate::campaign::SOUTHERN_SAN_DORIA {
        return None;
    }
    Some(opening)
}

/// Engine-authored (the engine is the server): the item a new character is
/// handed in the San d'Oria and Bastok openings ("take this <item>"; the
/// owned text names it through numeric message parameter 2). Item 536 is
/// the owned "Adventurer Cpn." (singular "adventurer coupon", described as
/// distributed to promising recruits), which fits every one of those lines
/// (traded to an NPC for money). Confidence: high for the item, LIKELY for
/// the parameter slot (read from the owned message codes).
pub const ADVENTURER_COUPON: u32 = 536;
/// Items whose owned names the event cache carries for message parameters.
pub const MESSAGE_ITEMS: &[u32] = &[ADVENTURER_COUPON];

/// The event parameters (zone work 0x1002..0x1009) the engine sends with an
/// opening: parameter 2 = the coupon's item id; parameter 6 = the
/// character's job number (North San d'Oria's line picks "sword/fists/
/// staff/blade" by it, 1 = Warrior .. 6 = Thief). Engine-authored.
pub fn params(job: crate::jobs::Job) -> [i32; 8] {
    let mut p = [0; 8];
    p[2] = ADVENTURER_COUPON as i32;
    p[6] = job as i32;
    p
}

/// Engine-authored (Gate F1): openings whose cast are town NPCs the server
/// spawns visible. The owned scripts of these events place every named
/// participant at the event's start (entry 0 warps and walks) and point the
/// shots at them, but no op ever shows them: in retail the server has them
/// standing in town already. The engine is the server, so in these openings
/// a named participant the area does not draw is present from the first
/// frame at the place its script gives it, instead of hidden until shown.
/// Bastok Markets 0: Mjoll, Nudara, Cleades, Offa, Lavinia, Brygid,
/// Brunhilde, Teerth, Arawn, Emrys (the Hume shots), Oggodett, Rabid Wolf,
/// Khonzon, Zhikkom, Lame Deer (the Galka shot). Checked against the event
/// camera: each shot's target lies within a few units of the NPCs it frames.
pub const PRESENT_CAST: &[Opening] = &[Opening {
    zone: 235,
    event: 0,
}];

/// Event participants that are script objects, never drawn: unnamed
/// entities, directors, camera markers (`Open1`…), home points.
pub fn event_object(name: &str) -> bool {
    name.is_empty()
        || name.starts_with("Open")
        || name.starts_with("Home Point")
        || matches!(name, "director" | "PRODUCER" | "EVENTER")
}

/// Whether the host spawns participant `name` of `zone`'s `event` present
/// (visible from the start) rather than hidden until a script shows it.
pub fn present_cast(zone: u32, event: u16, name: &str) -> bool {
    PRESENT_CAST
        .iter()
        .any(|o| u32::from(o.zone) == zone && o.event == event)
        && !event_object(name)
}

/// The start zone a campaign's new characters open in.
pub fn start_zone(campaign: Campaign) -> Opening {
    let ordinal = campaign.start().area_ordinal;
    *OPENINGS
        .iter()
        .find(|o| o.zone == ordinal)
        .expect("every campaign starts in a zone with an opening")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bastok_markets_cast_is_present_and_script_objects_are_not() {
        assert!(present_cast(235, 0, "Mjoll"));
        assert!(!present_cast(235, 0, ""));
        assert!(!present_cast(235, 0, "Open1"));
        assert!(!present_cast(230, 503, "Ceraule"));
    }

    #[test]
    fn every_starting_zone_has_one_opening() {
        assert_eq!(event_for_zone(230), Some(503));
        assert_eq!(event_for_zone(235), Some(0));
        assert_eq!(event_for_zone(241), Some(367));
        assert_eq!(event_for_zone(237), None);
        assert_eq!(event_for_zone(239), None);
        let sandoria = event_for(crate::campaign::SOUTHERN_SAN_DORIA, 230).unwrap();
        assert_eq!((sandoria.zone, sandoria.event), (230, 503));
        assert_eq!(event_for(1, 230), None);
        assert_eq!(event_for(1, 236).unwrap().event, 1);
        assert_eq!(start_zone(Campaign::SanDoria), sandoria);
        assert_eq!(start_zone(Campaign::Bastok).event, 0);
        assert_eq!(start_zone(Campaign::Windurst).event, 367);
        let p = params(crate::jobs::Job::Thief);
        assert_eq!((p[2], p[6]), (536, 6));
    }
}
