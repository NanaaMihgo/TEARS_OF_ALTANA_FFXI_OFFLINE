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
//! Most of Aht Urhgan Whitegate's mission events (Naja Salaheem's, the
//! Imperial Whitegate's and the street scenes) are in Whitegate's second
//! event table, event file 1000 (`formats::event::SECOND_TABLES`; the
//! server names it with the events' text-table argument): Whitegate's own
//! table lists their ids only as empty entries. Their cues name that table
//! ([`SECOND_TABLE`]); they still play in Whitegate, with its entities.
//!
//! Left out because they do not play on the default path:
//! - Knight of Gold's 3026, A Mercenary Life's 3050, Astral Waves' 3052 and
//!   Ghosts of the Past's 3074 (second table) ask a question the default
//!   answer repeats, so they never end.
//! - Playing the Part's 3110 and Bastion of Knowledge's 3112 (sent from
//!   Whitegate's own table) do not end there and are empty in the second.
//! - The Alzadaal Undersea Ruins' 72/1 (Undersea Scouting) does not end.
//!
//! What the engine authors, as the server would: which beat starts which
//! event and the parameters it sends. Behaviour reference: LandSandBoat's
//! `scripts/missions/toau/*.lua` (GPL-3.0-or-later; the event ids, the beat
//! each plays at and their parameters, re-expressed, not copied;
//! docs/research/provenance.md).
use crate::landscapes as l;
use crate::sandoria_events::{cue, table_cue, Cue};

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
/// Whitegate's second event table (event file 1000,
/// `formats::event::SECOND_TABLES`).
pub const SECOND_TABLE: u16 = 1000;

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

/// Event files beyond the zones' own the line reads; a package must bake
/// them too (`scripts/game-recipe/events.zones`).
pub const TABLES: &[u16] = &[SECOND_TABLE];

/// The owned event of a step completed at its speaker (`step`: the
/// `mission_line::AHT_URHGAN` index just completed, the mission number less
/// one). `50/1000/n` is Whitegate event `n` of the second table:
/// - 0 Land of Sacred Serpents: Whitegate 50/1000/3000.
/// - 1 Immortal Sentries: Daswil at the staging point 52/5.
/// - 2 President Salaheem: Naja Salaheem 50/1000/3020.
/// - 4 Confessions of Royalty: Halver 233/564.
/// - 5 Easterly Winds: the Ru'Lude Gardens palace 243/10094.
/// - 6 Westerly Winds: Naja Salaheem 50/1000/3028 (mercenary rank 1).
/// - 10 Imperial Schemes: Whitegate 50/1000/3070.
/// - 11 Royal Puppeteer: Pyopyoroon 53/279.
/// - 13 The Dolphin Crest: Naja Salaheem 50/1000/3072 (rank 1).
/// - 16 Guests of the Empire: the Imperial Whitegate 50/1000/3078.
/// - 17 Passing Glory: Whitegate 50/1000/3090.
/// - 18 Sweets for the Soul: Whitegate 50/3092.
/// - 19 Teahouse Tumult: Aydeewa Subterrane 68/11.
/// - 20 Finders Keepers: Whitegate 50/3093.
/// - 22 Social Graces: Whitegate 50/3095.
/// - 23 Foiled Ambition: Whitegate 50/1000/3097.
/// - 25 Seal of the Serpent: the Imperial Whitegate 50/3111.
/// - 26 Misplaced Nobility: Aydeewa Subterrane 68/12.
/// - 29 Prevalence of Pirates: Arrapago Reef 54/14.
/// - 31 In the Blood: Naja Salaheem 50/1000/3113 (rank 1).
/// - 32 Sentinels' Honor: Naja Salaheem 50/1000/3130 (rank 1).
/// - 33 Testing the Waters: Arrapago Reef 54/15.
/// - 36 Path of Blood: Whitegate 50/3220.
/// - 37 Stirrings of War: Whitegate 50/1000/3136.
/// - 38 Allied Rumblings: the Ru'Lude Gardens palace 243/10097.
/// - 39 Unraveling Reason: Wajaom Woodlands 51/22.
/// - 40 Light of Judgment: Rodin-Comidin 50/1000/3137.
/// - 42 Fangs of the Lion: Whitegate 50/1000/3138 (rank 1).
/// - 44 Ragnarok: Whitegate 50/1000/3139.
/// - 45 Imperial Coronation: the Imperial Whitegate 50/1000/3140.
/// - 46 The Empress Crowned: Whitegate 50/1000/3144 (rank 1), with the
///   ring choice.
///
/// ENGINE-AUTHORED parameters: the mercenary rank is 1 (the engine grants
/// the first badge, the PSC Wildcat Badge, at Immortal Sentries and no
/// promotion); the Imperial Whitegate's audiences (3078, 3140) take the
/// player as properly dressed, and Imperial Coronation's title as none.
pub fn completed(step: u8) -> Option<Cue> {
    let second = |event: u16, params: [i32; 8]| table_cue(WHITEGATE, SECOND_TABLE, event, params);
    const RANK: [i32; 8] = [1, 1, 0, 0, 0, 0, 0, 0];
    let table = match step {
        0 => Some(second(3000, [0; 8])),
        2 => Some(second(3020, [0; 8])),
        6 => Some(second(3028, RANK)),
        10 => Some(second(3070, [0; 8])),
        13 => Some(second(3072, RANK)),
        16 => Some(second(3078, [0, 1, 0, 0, 0, 0, 0, 1])),
        17 => Some(second(3090, [0; 8])),
        23 => Some(second(3097, [0; 8])),
        31 => Some(second(3113, RANK)),
        32 => Some(second(3130, [1, 1, 0, 0, 0, 0, 0, 2])),
        37 => Some(second(3136, [0; 8])),
        40 => Some(second(3137, [0; 8])),
        42 => Some(second(3138, RANK)),
        44 => Some(second(3139, [0, 1, 0, 0, 0, 0, 0, 0])),
        45 => Some(second(3140, [0, 0, 0, 0, 0, 0, 0, 1])),
        46 => Some(second(3144, RANK)),
        _ => None,
    };
    if table.is_some() {
        return table;
    }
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

/// Every owned event of the Aht Urhgan line (event file, event,
/// parameters), for the census: the file is the zone, or the second table.
pub fn scenes() -> Vec<(u16, u16, [i32; 8])> {
    let mut out = Vec::new();
    let mut push = |c: Option<Cue>| {
        if let Some(c) = c {
            // A second table's event is keyed by its event file number.
            if !out.iter().any(|(z, e, _)| (*z, *e) == (c.file(), c.event)) {
                out.push((c.file(), c.event, c.params));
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
            [
                0, 1, 2, 4, 5, 6, 10, 11, 13, 16, 17, 18, 19, 20, 22, 23, 25, 26, 29, 31, 32, 33,
                36, 37, 38, 39, 40, 42, 44, 45, 46
            ]
        );
        assert_eq!(at(completed(1)), Some((BHAFLAU, 5)));
        assert_eq!(completed(25).unwrap().params[7], 128);
        // Naja Salaheem's events read Whitegate's second table; the
        // Whitegate events sent without a table argument read its own.
        let naja = completed(0).unwrap();
        assert_eq!(
            (naja.zone, naja.table, naja.event),
            (WHITEGATE, Some(1000), 3000)
        );
        assert_eq!(naja.file(), 1000);
        assert_eq!(completed(18).unwrap().table, None);
        assert_eq!(
            formats::event::table_zone(u32::from(SECOND_TABLE)),
            u32::from(WHITEGATE),
            "the second table is Whitegate's"
        );
        for step in [3, 7, 9, 15, 24, 27] {
            assert_eq!(completed(step), None, "{step}: does not end");
        }
        // Each talk beat plays in the zone of the step's own speaker (The
        // Empress Crowned's at the ring choice, in Whitegate).
        for step in named {
            let c = completed(step).unwrap();
            let zone = tm::stage(step).map_or(Some(WHITEGATE), |s| zone_of(s.scene));
            assert_eq!(zone, Some(c.zone), "{step}");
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
        // Thirty-one talks, four entries, two wins.
        assert_eq!(scenes.len(), 37);
        let files: Vec<u16> = ZONES.iter().chain(TABLES).copied().collect();
        assert!(scenes.iter().all(|(z, _, _)| files.contains(z)));
        assert!(files.iter().all(|z| scenes.iter().any(|(s, _, _)| s == z)));
        let recipe = include_str!("../../../scripts/game-recipe/events.zones");
        let baked: Vec<u16> = recipe
            .lines()
            .filter(|l| !l.starts_with('#'))
            .filter_map(|l| l.trim().parse().ok())
            .collect();
        for zone in &files {
            assert!(baked.contains(zone), "events.zones lacks {zone}");
        }
    }
}
