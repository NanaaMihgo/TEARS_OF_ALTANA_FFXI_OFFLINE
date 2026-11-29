//! re789: Rise of the Zilart on its owned client events.
//!
//! ENGINE-AUTHORED TABLE, OWNED STORY. As for the San d'Oria missions
//! (`crate::sandoria_events`), each beat of the engine's Zilart line names the
//! owned event (zone, event id) presentation plays through the cutscene
//! player; the event is presentation only. Progress stays the Zilart record
//! (`crate::mission_line::Progress`, `crate::zilart_missions::STAGES`): which
//! speaker completes which step, the key items and the battlefields are
//! unchanged, and no saved field is added.
//!
//! The cutscene player plays an event only in its own zone, so a beat names
//! a retail event only where the engine's step happens in the zone retail
//! plays it in. A retail beat in a zone the step does not visit (the
//! Sacrificial Chamber, Norg's Oaken Door for ZM9, ZM11 and ZM15, Rabao,
//! Lower Jeuno, the Shrine of Ru'Avitau, Ru'Lude Gardens) names none.
//!
//! What the engine authors, as the server would: which beat starts which
//! event and the parameters it sends. Behaviour reference: LandSandBoat's
//! `scripts/missions/rotz/*.lua` and `scripts/quests/jeuno/Storms_of_Fate.lua`
//! (GPL-3.0-or-later; the event ids and the beat each plays at, re-expressed, not
//! copied; docs/research/provenance.md).
use crate::sandoria_events::{cue, Cue};
use crate::zilart_missions as zm;

/// Norg, Kazham, the Chamber of Oracles, the Stellar Fulcrum, Hall of the
/// Gods, Ru'Aun Gardens and Riverne - Site #B01 (area ordinals = zone ids).
pub const NORG: u16 = 252;
pub const KAZHAM: u16 = 250;
pub const ORACLES: u16 = 168;
pub const FULCRUM: u16 = 179;
pub const HALL: u16 = 251;
pub const RU_AUN: u16 = 130;
pub const RIVERNE: u16 = 29;

/// Zones whose owned events the Zilart line plays; a package must bake them
/// into its events cache.
pub const ZONES: &[u16] = &[NORG, KAZHAM, ORACLES, FULCRUM, HALL, RU_AUN, RIVERNE];

/// ZM1's arrival event in its full-cutscene form (LandSandBoat starts event
/// 1 with these parameters from the Tales' Beginning; the engine's event
/// updates keep the parameters, so the short notice is not offered).
const NEW_FRONTIER: [i32; 8] = [252, 0, 838927106, 1, 0, 4457218, 292556943, 0];

/// The owned event of a step completed at its speaker or by winning its
/// battlefield (`step`: the `mission_line::ZILART` index just completed):
/// - 0 ZM1 The New Frontier: Norg 252/1 (Lion and Gilgamesh, the Zilart and
///   the Shadow Lord).
/// - 1 ZM2 Welcome t'Norg: the Oaken Door 252/2 (Gilgamesh's welcome;
///   "Yes." enters).
/// - 2 ZM3 Kazham's Chieftainess: Jakoh Wahcondalo 250/114.
/// - 6 ZM7 The Chamber of Oracles: the pedestals 168/1 (the illusory image).
/// - 7 ZM8 Return to Delkfutt's Tower: Kam'lanaut's defeat 179/17, on the
///   win in the Stellar Fulcrum.
/// - 9 ZM10 The Temple of Desolation: the Cermet Grate 251/1.
/// - 12 ZM13 The Gate of the Gods: Ru'Aun Gardens 130/51 (the prophecy,
///   Aldo and Zeid), at the Ru'Avitau Gate.
///
/// The other steps' retail beats play outside the zone the engine completes
/// them in, or are battlefield-only events (32000-32004), and name none.
pub fn completed(step: u8) -> Option<Cue> {
    let (zone, event, params) = match step {
        0 => (NORG, 1, NEW_FRONTIER),
        1 => (NORG, 2, [0; 8]),
        2 => (KAZHAM, 114, [0; 8]),
        6 => (ORACLES, 1, [0; 8]),
        7 => (FULCRUM, 17, [0; 8]),
        9 => (HALL, 1, [0; 8]),
        12 => (RU_AUN, 51, [0; 8]),
        _ => return None,
    };
    Some(cue(zone, event, params))
}

/// The owned event of a battlefield step entered at its entrance; it plays
/// on the arrival in the arena (the cutscene player waits for the zone):
/// - 7 ZM8: the Stellar Fulcrum's pre-battle 179/0 (Kam'lanaut, Zeid, Aldo,
///   Lion and the Crystal Warriors).
/// - 17 Storms of Fate: the Unstable Displacement 29/1 (Bahamut, Prishe and
///   Ulmia).
pub fn entered(step: u8) -> Option<Cue> {
    match step {
        7 => Some(cue(FULCRUM, 0, [0; 8])),
        17 => Some(cue(RIVERNE, 1, [0; 8])),
        _ => None,
    }
}

/// A Zilart speaker talked to while its own step is not due (`current`:
/// `Progress::completed`, the step in progress): Gilgamesh in Norg answers
/// with retail's line for the mission in progress (ZM3 252/7, ZM4 8, ZM5 9,
/// ZM6 12, ZM8 13, ZM10 10, ZM12 170, ZM15 and ZM16 173, ZM17 177); Kazham's
/// resident during ZM4 with Jakoh Wahcondalo's 250/115. Retail's ZM12 line
/// with the Cerulean Crystal (252/171) names it through a slot the engine
/// does not fill, so ZM13 and ZM14 name none.
pub fn reminder(current: u8, scene: u64, actor: u32) -> Option<Cue> {
    if scene == crate::norg::SCENE && actor == zm::GILGAMESH {
        let event = match current {
            2 => 7,
            3 => 8,
            4 => 9,
            5 => 12,
            7 => 13,
            9 => 10,
            11 => 170,
            14 | 15 => 173,
            16 => 177,
            _ => return None,
        };
        return Some(cue(NORG, event, [0; 8]));
    }
    (scene == zm::KAZHAM_SCENE && actor == zm::KAZHAM_RESIDENT && current == 3)
        .then(|| cue(KAZHAM, 115, [0; 8]))
}

/// Every owned event of the Zilart line (zone, event, parameters), for the
/// census.
pub fn scenes() -> Vec<(u16, u16, [i32; 8])> {
    let mut out = Vec::new();
    let mut push = |c: Option<Cue>| {
        if let Some(c) = c {
            if !out.iter().any(|(z, e, _)| (*z, *e) == (c.zone, c.event)) {
                out.push((c.zone, c.event, c.params));
            }
        }
    };
    for step in 0..crate::mission_line::ZILART.len() as u8 {
        push(completed(step));
        push(entered(step));
        push(reminder(step, crate::norg::SCENE, zm::GILGAMESH));
        push(reminder(step, zm::KAZHAM_SCENE, zm::KAZHAM_RESIDENT));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zilart_steps_name_their_owned_events() {
        let at = |c: Option<Cue>| c.map(|c| (c.zone, c.event));
        assert_eq!(at(completed(0)), Some((NORG, 1)));
        assert_eq!(completed(0).unwrap().params, NEW_FRONTIER);
        assert_eq!(at(completed(1)), Some((NORG, 2)));
        assert_eq!(at(completed(2)), Some((KAZHAM, 114)));
        assert_eq!(at(completed(6)), Some((ORACLES, 1)));
        assert_eq!(at(completed(7)), Some((FULCRUM, 17)));
        assert_eq!(at(completed(9)), Some((HALL, 1)));
        assert_eq!(at(completed(12)), Some((RU_AUN, 51)));
        for step in [3, 4, 5, 8, 10, 11, 13, 14, 15, 16, 17, 18, 19, 20] {
            assert_eq!(completed(step), None, "{step}");
        }
        assert_eq!(at(entered(7)), Some((FULCRUM, 0)));
        assert_eq!(at(entered(17)), Some((RIVERNE, 1)));
        assert_eq!(entered(3), None);
        assert_eq!(entered(13), None);
        // Each beat plays in the zone of the step's own speaker or arena.
        for step in 0..21u8 {
            let stage = zm::stage(step).unwrap();
            if let Some(c) = completed(step).filter(|_| step != 7) {
                let area = crate::zilart_zones::zone_by_scene(stage.scene).map(|z| z.area);
                let zone = match stage.scene {
                    s if s == crate::norg::SCENE => Some(NORG),
                    s if s == zm::KAZHAM_SCENE => Some(KAZHAM),
                    _ => area,
                };
                assert_eq!(zone, Some(c.zone), "{step}");
            }
        }
    }

    #[test]
    fn gilgamesh_and_kazham_remind_of_the_mission_in_progress() {
        let norg = |n| reminder(n, crate::norg::SCENE, zm::GILGAMESH).map(|c| c.event);
        assert_eq!(norg(0), None);
        assert_eq!(norg(1), None, "his own step");
        assert_eq!(norg(2), Some(7));
        assert_eq!(norg(5), Some(12));
        assert_eq!(norg(11), Some(170));
        assert_eq!(norg(12), None);
        assert_eq!(norg(16), Some(177));
        assert_eq!(norg(21), None);
        assert_eq!(reminder(2, crate::norg::SCENE, zm::JAUCRIBAIX), None);
        let kazham = |n| reminder(n, zm::KAZHAM_SCENE, zm::KAZHAM_RESIDENT).map(|c| c.event);
        assert_eq!(kazham(3), Some(115));
        assert_eq!(kazham(2), None);
        let scenes = scenes();
        // Seven completions, two arrivals, nine of Gilgamesh's lines, one of Kazham's.
        assert_eq!(scenes.len(), 19);
        assert!(scenes.iter().all(|(z, _, _)| ZONES.contains(z)));
    }
}
