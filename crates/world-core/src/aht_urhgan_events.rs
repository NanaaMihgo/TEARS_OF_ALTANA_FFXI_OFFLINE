//! Treasures of Aht Urhgan on its owned client events.
//!
//! ENGINE-AUTHORED TABLE, OWNED STORY. As for Rise of the Zilart and Chains
//! of Promathia (`crate::zilart_events`, `crate::promathia_events`), each beat
//! of the engine's Aht Urhgan line names the owned event (zone, event id)
//! presentation plays through the cutscene player; the event is presentation
//! only. Progress stays the Aht Urhgan record
//! (`crate::mission_line::AhtUrhganProgress`, `crate::toau_missions`): which
//! speaker or fight completes which step, the key items, the items and the
//! battlefields are unchanged, and no saved field is added.
//!
//! The cutscene player plays an event only in its own zone, so a beat names
//! a retail event only where the engine's step happens in the zone retail
//! plays it in. Retail beats elsewhere name none: Immortal Sentries'
//! Whitegate ending (completed at Daswil here), The Black Coffin's Nashmau
//! ending, Shades of Vengeance's Caedarva Mire beats (fought in Periqia
//! here), Testing the Waters' Talacca Cove ending, Gaze of the Saboteur's
//! Hazhalm Testing Grounds, and the Alzadaal Undersea Ruins beats of Path of
//! Darkness and Nashmeira's Plea (fought on Nyzul Isle here).
//! Battlefield-only events (32000-32004) name none.
//!
//! Left out because they do not play on the default path:
//! - Most of Aht Urhgan Whitegate's mission events (Naja Salaheem's,
//!   Imperial Whitegate's and the street scenes: 3000, 3020, 3026, 3028,
//!   3050, 3052, 3070, 3072, 3074, 3078, 3090, 3097, 3113, 3130, 3136, 3137,
//!   3138, 3139, 3140, 3144) end at once with nothing shown: retail sends
//!   them a ninth argument that picks Whitegate's second message table,
//!   which the cutscene player does not take.
//! - Whitegate 3110 (Playing the Part) and 3112 (Bastion of Knowledge) and
//!   the Alzadaal Undersea Ruins' 72/1 (Undersea Scouting) do not reach
//!   their end.
//!
//! What the engine authors, as the server would: which beat starts which
//! event and the parameters it sends. Behaviour reference: LandSandBoat's
//! `scripts/missions/toau/*.lua` (GPL-3.0-or-later; the event ids, the beat
//! each plays at and their parameters, re-expressed, not copied;
//! docs/research/provenance.md).
use crate::landscapes as l;
use crate::sandoria_events::{cue, Cue};

/// The zones of the line's events (area ordinals = zone ids).
pub const WHITEGATE: u16 = l::AHT_URHGAN_WHITEGATE;
pub const WAJAOM: u16 = l::WAJAOM_WOODLANDS;
pub const BHAFLAU: u16 = l::BHAFLAU_THICKETS;
pub const NASHMAU: u16 = l::NASHMAU;
pub const ARRAPAGO: u16 = l::ARRAPAGO_REEF;
pub const NAVUKGO: u16 = l::NAVUKGO_EXECUTION_CHAMBER;
pub const JADE_SEPULCHER: u16 = l::JADE_SEPULCHER;
pub const AYDEEWA: u16 = l::AYDEEWA_SUBTERRANE;
pub const CAEDARVA: u16 = l::CAEDARVA_MIRE;
pub const CHATEAU: u16 = crate::sandoria_events::CHATEAU;
pub const RULUDE: u16 = crate::promathia_events::RULUDE;

/// Zones whose owned events the Aht Urhgan line plays; a package must bake
/// them into its events cache (`scripts/game-recipe/events.zones`).
pub const ZONES: &[u16] = &[
    WHITEGATE,
    WAJAOM,
    BHAFLAU,
    NASHMAU,
    ARRAPAGO,
    NAVUKGO,
    JADE_SEPULCHER,
    AYDEEWA,
    CAEDARVA,
    CHATEAU,
    RULUDE,
];

/// The owned event of a step completed at its speaker (`step`: the
/// `mission_line::AHT_URHGAN` index just completed, the mission number less
/// one):
/// - 1 Immortal Sentries: Daswil at the staging point 52/5.
/// - 4 Confessions of Royalty: Halver 233/564.
/// - 5 Easterly Winds: the Ru'Lude Gardens palace 243/10094.
/// - 11 Royal Puppeteer: Pyopyoroon 53/279.
/// - 18 Sweets for the Soul: Whitegate 50/3092.
/// - 19 Teahouse Tumult: Aydeewa Subterrane 68/11.
/// - 20 Finders Keepers: Whitegate 50/3093.
/// - 22 Social Graces: Whitegate 50/3095.
/// - 25 Seal of the Serpent: the Imperial Whitegate 50/3111.
/// - 26 Misplaced Nobility: Aydeewa Subterrane 68/12.
/// - 27 is left out (50/3112 does not end).
/// - 29 Prevalence of Pirates: Arrapago Reef 54/14.
/// - 33 Testing the Waters: Arrapago Reef 54/15.
/// - 36 Path of Blood: Whitegate 50/3220.
/// - 38 Allied Rumblings: the Ru'Lude Gardens palace 243/10097.
/// - 39 Unraveling Reason: Wajaom Woodlands 51/22.
pub fn completed(step: u8) -> Option<Cue> {
    let (zone, event, params) = match step {
        1 => (BHAFLAU, 5, [0; 8]),
        4 => (CHATEAU, 564, [0; 8]),
        5 => (RULUDE, 10094, [0; 8]),
        11 => (NASHMAU, 279, [0; 8]),
        18 => (WHITEGATE, 3092, [1, 1, 0, 0, 0, 0, 0, 0]),
        19 => (AYDEEWA, 11, [0; 8]),
        20 => (WHITEGATE, 3093, [1, 1, 0, 0, 0, 0, 0, 0]),
        22 => (WHITEGATE, 3095, [0, 1, 0, 0, 0, 0, 0, 4]),
        25 => (WHITEGATE, 3111, [0, 1, 1, 0, 0, 0, 0, 128]),
        26 => (AYDEEWA, 12, [0, 4, 0, 0, 0, 0, 0, 0]),
        29 => (ARRAPAGO, 14, [0, 4, 0, 0, 0, 0, 0, 0]),
        33 => (ARRAPAGO, 15, [0; 8]),
        36 => (WHITEGATE, 3220, [0; 8]),
        38 => (RULUDE, 10097, [0; 8]),
        39 => (WAJAOM, 22, [0; 8]),
        _ => return None,
    };
    Some(cue(zone, event, params))
}

/// The owned event of an Aht Urhgan battlefield opened at its device
/// (`index`: `battlefield::AHT_URHGAN`):
/// - 0 Lost Kingdom: Jazaraat's Headstone 79/8.
/// - 1 The Black Coffin: the Cutter 54/8.
/// - 2 Shield of Diplomacy: Navukgo's gate 64/2.
/// - 3 Puppet in Peril: the Jade Sepulcher's door 67/4.
pub fn entered(index: usize) -> Option<Cue> {
    let (zone, event, params) = match index {
        0 => (CAEDARVA, 8, [0; 8]),
        1 => (ARRAPAGO, 8, [0; 8]),
        2 => (NAVUKGO, 2, [0; 8]),
        3 => (JADE_SEPULCHER, 4, [0, 4, 0, 0, 0, 0, 0, 0]),
        _ => return None,
    };
    Some(cue(zone, event, params))
}

/// The owned event of an Aht Urhgan battlefield won (`index`:
/// `battlefield::AHT_URHGAN`):
/// - 0 Lost Kingdom: Jazaraat's Headstone 79/9.
/// - 1 The Black Coffin: Arrapago Reef 54/9.
pub fn won(index: usize) -> Option<Cue> {
    match index {
        0 => Some(cue(CAEDARVA, 9, [0; 8])),
        1 => Some(cue(ARRAPAGO, 9, [0; 8])),
        _ => None,
    }
}

/// Every owned event of the Aht Urhgan line (zone, event, parameters), for
/// the census.
pub fn scenes() -> Vec<(u16, u16, [i32; 8])> {
    let mut out = Vec::new();
    let mut push = |c: Option<Cue>| {
        if let Some(c) = c {
            if !out.iter().any(|(z, e, _)| (*z, *e) == (c.zone, c.event)) {
                out.push((c.zone, c.event, c.params));
            }
        }
    };
    for step in 0..crate::mission_line::AHT_URHGAN.len() as u8 {
        push(completed(step));
    }
    for index in 0..crate::battlefield::AHT_URHGAN.len() {
        push(entered(index));
        push(won(index));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::toau_missions as tm;

    fn zone_of(scene: u64) -> Option<u16> {
        [
            (tm::WHITEGATE_SCENE, WHITEGATE),
            (tm::WAJAOM_SCENE, WAJAOM),
            (tm::BHAFLAU_SCENE, BHAFLAU),
            (tm::NASHMAU_SCENE, NASHMAU),
            (tm::ARRAPAGO_SCENE, ARRAPAGO),
            (tm::NAVUKGO_SCENE, NAVUKGO),
            (tm::JADE_SCENE, JADE_SEPULCHER),
            (tm::AYDEEWA_SCENE, AYDEEWA),
            (tm::CAEDARVA_SCENE, CAEDARVA),
            (tm::CHATEAU_SCENE, CHATEAU),
            (crate::cop_missions::RULUDE_SCENE, RULUDE),
        ]
        .iter()
        .find(|(s, _)| *s == scene)
        .map(|(_, z)| *z)
    }

    #[test]
    fn aht_urhgan_steps_name_their_owned_events() {
        let at = |c: Option<Cue>| c.map(|c| (c.zone, c.event));
        let named: Vec<u8> = (0..48).filter(|s| completed(*s).is_some()).collect();
        assert_eq!(
            named,
            [1, 4, 5, 11, 18, 19, 20, 22, 25, 26, 29, 33, 36, 38, 39]
        );
        assert_eq!(at(completed(1)), Some((BHAFLAU, 5)));
        assert_eq!(completed(25).unwrap().params[7], 128);
        assert_eq!(completed(0), None, "Whitegate's 3000 shows nothing");
        assert_eq!(completed(27), None, "3112 does not end");
        // Each talk beat plays in the zone of the step's own speaker.
        for step in named {
            let c = completed(step).unwrap();
            let stage = tm::stage(step).unwrap();
            assert_eq!(zone_of(stage.scene), Some(c.zone), "{step}");
        }
        // Each battlefield beat plays in its battlefield's zone.
        for (index, b) in crate::battlefield::AHT_URHGAN.iter().enumerate() {
            for c in [entered(index), won(index)].into_iter().flatten() {
                let name = match c.zone {
                    CAEDARVA => "Caedarva Mire",
                    ARRAPAGO => "Arrapago Reef",
                    NAVUKGO => "Navukgo Execution Chamber",
                    JADE_SEPULCHER => "Jade Sepulcher",
                    _ => "?",
                };
                assert!(b.name.starts_with(name), "{index}");
                assert_eq!(b.arena, None, "{index}");
            }
        }
        assert_eq!(at(entered(1)), Some((ARRAPAGO, 8)));
        assert_eq!(at(won(0)), Some((CAEDARVA, 9)));
        assert_eq!(entered(4), None);
        assert_eq!(won(2), None);
    }

    #[test]
    fn every_aht_urhgan_event_zone_is_baked() {
        let scenes = scenes();
        // Fifteen talks, four entries, two wins.
        assert_eq!(scenes.len(), 21);
        assert!(scenes.iter().all(|(z, _, _)| ZONES.contains(z)));
        assert!(ZONES.iter().all(|z| scenes.iter().any(|(s, _, _)| s == z)));
        let recipe = include_str!("../../../scripts/game-recipe/events.zones");
        let baked: Vec<u16> = recipe
            .lines()
            .filter(|l| !l.starts_with('#'))
            .filter_map(|l| l.trim().parse().ok())
            .collect();
        for zone in ZONES {
            assert!(baked.contains(zone), "events.zones lacks {zone}");
        }
    }
}
