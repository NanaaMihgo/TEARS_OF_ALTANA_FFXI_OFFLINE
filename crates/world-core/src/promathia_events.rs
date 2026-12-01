//! Chains of Promathia on its owned client events.
//!
//! ENGINE-AUTHORED TABLE, OWNED STORY. As for Rise of the Zilart
//! (`crate::zilart_events`), each beat of the engine's Promathia line names
//! the owned event (zone, event id) presentation plays through the cutscene
//! player; the event is presentation only. Progress stays the Promathia
//! record (`crate::mission_line::PromathiaProgress`, `crate::cop_missions`):
//! which speaker or fight completes which step, the key items and the
//! battlefields are unchanged, and no saved field is added.
//!
//! The cutscene player plays an event only in its own zone, so a beat names
//! a retail event only where the engine's step happens in the zone retail
//! plays it in. Retail beats elsewhere name none: the Promyvion arrivals and
//! Lufaise Meadows (1-3, 2-1's walk), the San d'Oria, Bastok and Windurst
//! visits (3-1, 3-3, 5-1), Monberaux's Darkness Named ending in Upper Jeuno
//! (won in The Shrouded Maw here), Justinius's endings of The Savage and
//! The Secrets of Worship, the Three Paths legs, Sueleen's and Cid's endings
//! of Calm Before the Storm, and Dawn's Empyreal Paradox (an authored
//! outcome here). Battlefield-only events (32000-32004) name none.
//!
//! Three retail beats in the right zone are left out because they do not
//! play on the default path: Misareaux Coast 25/8 (The Savage's Dilapidated
//! Gate) and Pso'Xja 9/69 and 9/70 (the Stone Door after Nunyunuwi) end at
//! once with nothing shown, and The Garden of Ru'Hmet 35/204 (the Luminous
//! Convergence after When Angels Fall) does not reach its end.
//!
//! What the engine authors, as the server would: which beat starts which
//! event and the parameters it sends. Behaviour reference: LandSandBoat's
//! `scripts/missions/cop/*.lua` (GPL-3.0-or-later; the event ids, the beat
//! each plays at and their parameters, re-expressed, not copied;
//! docs/research/provenance.md).
use crate::sandoria_events::{cue, Cue};

/// Upper Jeuno, Ru'Lude Gardens, Metalworks, Lower Jeuno and Selbina; the
/// Promathia field zones and their arenas (area ordinals = zone ids).
pub const UPPER_JEUNO: u16 = 244;
pub const RULUDE: u16 = 243;
pub const METALWORKS: u16 = 237;
pub const LOWER_JEUNO: u16 = 245;
pub const SELBINA: u16 = 248;
pub const SAFEHOLD: u16 = crate::landscapes::TAVNAZIAN_SAFEHOLD;
pub const MISAREAUX: u16 = crate::landscapes::MISAREAUX_COAST;
pub const PHOMIUNA: u16 = crate::landscapes::PHOMIUNA_AQUEDUCTS;
pub const RIVERNE_A01: u16 = crate::landscapes::RIVERNE_A01;
pub const CARPENTERS: u16 = crate::landscapes::CARPENTERS_LANDING;
pub const SACRARIUM: u16 = crate::landscapes::SACRARIUM;
pub const SEALIONS_DEN: u16 = crate::landscapes::SEALIONS_DEN;
pub const SPIRE_OF_VAHZL: u16 = crate::landscapes::SPIRE_OF_VAHZL;
pub const AL_TAIEU: u16 = crate::landscapes::AL_TAIEU;
pub const HU_XZOI: u16 = crate::landscapes::GRAND_PALACE_OF_HU_XZOI;
pub const RU_HMET: u16 = crate::landscapes::GARDEN_OF_RU_HMET;
pub const BIBIKI: u16 = crate::landscapes::BIBIKI_BAY;

/// Zones whose owned events the Promathia line plays; a package must bake
/// them into its events cache (`scripts/game-recipe/events.zones`).
pub const ZONES: &[u16] = &[
    UPPER_JEUNO,
    RULUDE,
    METALWORKS,
    LOWER_JEUNO,
    SELBINA,
    SAFEHOLD,
    MISAREAUX,
    PHOMIUNA,
    RIVERNE_A01,
    CARPENTERS,
    SACRARIUM,
    SEALIONS_DEN,
    SPIRE_OF_VAHZL,
    AL_TAIEU,
    HU_XZOI,
    RU_HMET,
    BIBIKI,
];

/// The item The Calm Before the Storm's Storage Compartment event names
/// (the Ducal Guard's Ring, an owned item id).
const DUCAL_GUARDS_RING: i32 = 14657;
/// Item names the events cache bakes for these events' messages.
pub const MESSAGE_ITEMS: &[u32] = &[DUCAL_GUARDS_RING as u32];

/// What a few events take from the player, as the server sends it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Who {
    /// Retail's nation number: 0 San d'Oria, 1 Bastok, 2 Windurst.
    pub nation: i32,
    /// The nation's The Shadow Lord mission is complete.
    pub shadow_lord: bool,
}

impl Who {
    /// From the character's campaign and nation mission record.
    pub fn of(
        campaign: Option<crate::campaign::Campaign>,
        missions: crate::nation_mission::Progress,
    ) -> Self {
        Self {
            nation: campaign.map_or(0, |c| c as i32 - 1),
            shadow_lord: missions.completed(crate::nation_mission::Id::ShadowLord),
        }
    }
}

/// The owned event of a step completed at its speaker (`step`: the
/// `mission_line::PROMATHIA` index just completed):
/// - 0 1-1 The Rites of Life: Monberaux 244/10.
/// - 1 1-2 Below the Arks: Pherimociel 243/24.
/// - 3 2-1 An Invitation West: the Safehold's arrival 26/101.
/// - 4 2-2 The Lost City: Despachiaire 26/102.
/// - 5 2-3 Distant Beliefs: Phomiuna's Ornate Gate 27/36.
/// - 6 2-4 An Eternal Melody: Ulmia at Misareaux's Dilapidated Gate 25/5.
/// - 8 3-1 The Call of the Wyrmking: Cid 237/845.
/// - 9 3-2 A Vessel Without a Captain: Ru'Lude Gardens 243/65 (nation,
///   The Shadow Lord complete).
/// - 11 3-4 Tending Aged Wounds: Neptune's Spire door 245/22.
/// - 13 4-1 Sheltering Doubt: the Safehold 26/107.
/// - 16 4-4 Slanderous Utterings: Sealion's Den 32/13.
/// - 20 6-1 For Whom the Verse is Sung: the Marble Bridge door 244/10011.
/// - 22 6-3 More Questions than Answers: Mathilde 248/10005.
/// - 24 7-1 Chains and Bonds: the Walnut Door 26/115.
/// - 25 7-2 Flames in the Darkness: the Marble Bridge door 244/10012.
/// - 26 7-3 Fire in the Eyes of Men: Cid 237/890.
///
/// Step 17 (5-1, the Stone Door) names none: its 9/69 and 9/70 show nothing
/// on the default path.
pub fn completed(step: u8, who: Who) -> Option<Cue> {
    let (zone, event, params) = match step {
        0 => (UPPER_JEUNO, 10, [0; 8]),
        1 => (RULUDE, 24, [0; 8]),
        3 => (SAFEHOLD, 101, [0; 8]),
        4 => (SAFEHOLD, 102, [0; 8]),
        5 => (PHOMIUNA, 36, [0; 8]),
        6 => (MISAREAUX, 5, [0; 8]),
        8 => (METALWORKS, 845, [0; 8]),
        9 => (
            RULUDE,
            65,
            [who.nation, i32::from(who.shadow_lord), 0, 0, 0, 0, 0, 0],
        ),
        11 => (LOWER_JEUNO, 22, [0; 8]),
        13 => (SAFEHOLD, 107, [0; 8]),
        16 => (SEALIONS_DEN, 13, [0; 8]),
        20 => (UPPER_JEUNO, 10011, [0; 8]),
        22 => (SELBINA, 10005, [0; 8]),
        24 => (SAFEHOLD, 115, [0; 8]),
        25 => (UPPER_JEUNO, 10012, [0; 8]),
        26 => (METALWORKS, 890, [0; 8]),
        _ => return None,
    };
    Some(cue(zone, event, params))
}

/// The owned event of a Promathia battlefield entered at its entrance
/// (`index`: `battlefield::PROMATHIA`). An arena's plays on the arrival
/// there; one in the entrance's own zone before the crossing:
/// - 3 Ancient Vows: Riverne - Site #A01 30/100 (at the Spatial
///   Displacement, before Monarch Linn).
/// - 9 Desires of Emptiness: the Spire of Vahzl 23/20.
/// - 14 One to be Feared: Sealion's Den's Iron Gate 32/31.
/// - 17 The Warrior's Path: Sealion's Den's Iron Gate 32/32.
/// - 22 When Angels Fall: Ru'Hmet's Particle Gate 35/203.
pub fn entered(index: usize) -> Option<Cue> {
    let (zone, event) = match index {
        3 => (RIVERNE_A01, 100),
        9 => (SPIRE_OF_VAHZL, 20),
        14 => (SEALIONS_DEN, 31),
        17 => (SEALIONS_DEN, 32),
        22 => (RU_HMET, 203),
        _ => return None,
    };
    Some(cue(zone, event, [0; 8]))
}

/// The owned event of a Promathia battlefield won (`index`:
/// `battlefield::PROMATHIA`; `completes`: the win completes its step):
/// - 4 The Road Forks, Overgrown Ivy: Carpenters' Landing 2/0 (a San
///   d'Orian or not).
/// - 8 The Secrets of Worship: the Sacrarium's Wooden Gate 28/5.
/// - 13 A Place to Return: Misareaux's Dilapidated Gate 25/10.
/// - 14 One to be Feared: Sealion's Den 32/33.
/// - 15 Calm Before the Storm, Boggelmann: the Storage Compartment 25/13
///   (the Ducal Guard's Ring).
/// - 16 Calm Before the Storm, the Cryptonberries: Carpenters' Landing 2/37.
/// - 17 The Warrior's Path: Sealion's Den 32/34.
/// - 18 to 20 Garden of Antiquity: Al'Taieu 33/163 on the third trio (the
///   first two crystals' 161 and 162 name a tower the engine does not
///   track).
/// - 21 A Fate Decided: Hu'Xzoi's Cermet Portal 34/3.
/// - 24 Calm Before the Storm, Dalham: Bibiki Bay 4/41.
pub fn won(index: usize, completes: bool, who: Who) -> Option<Cue> {
    let (zone, event, params) = match index {
        4 => (
            CARPENTERS,
            0,
            [i32::from(who.nation == 0), 0, 0, 0, 0, 0, 0, 0],
        ),
        8 => (SACRARIUM, 5, [0; 8]),
        13 => (MISAREAUX, 10, [0; 8]),
        14 => (SEALIONS_DEN, 33, [0; 8]),
        15 => (MISAREAUX, 13, [0, DUCAL_GUARDS_RING, 0, 0, 0, 0, 0, 0]),
        16 => (CARPENTERS, 37, [0; 8]),
        17 => (SEALIONS_DEN, 34, [0; 8]),
        18..=20 if completes => (AL_TAIEU, 163, [0; 8]),
        21 => (HU_XZOI, 3, [0; 8]),
        24 => (BIBIKI, 41, [0; 8]),
        _ => return None,
    };
    Some(cue(zone, event, params))
}

/// Every owned event of the Promathia line (zone, event, parameters), for
/// the census (a San d'Orian's parameters where they differ).
pub fn scenes() -> Vec<(u16, u16, [i32; 8])> {
    let mut out = Vec::new();
    let mut push = |c: Option<Cue>| {
        if let Some(c) = c {
            if !out.iter().any(|(z, e, _)| (*z, *e) == (c.zone, c.event)) {
                out.push((c.zone, c.event, c.params));
            }
        }
    };
    let who = Who::default();
    for step in 0..crate::mission_line::PROMATHIA.len() as u8 {
        push(completed(step, who));
    }
    for index in 0..crate::battlefield::PROMATHIA.len() {
        push(entered(index));
        push(won(index, true, who));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn promathia_steps_name_their_owned_events() {
        let who = Who::default();
        let at = |c: Option<Cue>| c.map(|c| (c.zone, c.event));
        assert_eq!(at(completed(0, who)), Some((UPPER_JEUNO, 10)));
        assert_eq!(at(completed(1, who)), Some((RULUDE, 24)));
        assert_eq!(at(completed(5, who)), Some((PHOMIUNA, 36)));
        assert_eq!(at(completed(26, who)), Some((METALWORKS, 890)));
        let named: Vec<u8> = (0..33).filter(|s| completed(*s, who).is_some()).collect();
        assert_eq!(
            named,
            [0, 1, 3, 4, 5, 6, 8, 9, 11, 13, 16, 20, 22, 24, 25, 26]
        );
        // 3-2's Ru'Lude event takes the nation and The Shadow Lord.
        let bastok = Who {
            nation: 1,
            shadow_lord: true,
        };
        assert_eq!(completed(9, bastok).unwrap().params[..2], [1, 1]);
        assert_eq!(won(4, false, who).unwrap().params[0], 1, "San d'Orian");
        assert_eq!(won(4, false, bastok).unwrap().params[0], 0);
        assert_eq!(won(15, false, who).unwrap().params[1], DUCAL_GUARDS_RING);
        // Garden of Antiquity's crystal names its event on the third trio.
        assert_eq!(won(18, false, who), None);
        assert_eq!(at(won(19, true, who)), Some((AL_TAIEU, 163)));
        assert_eq!(at(entered(3)), Some((RIVERNE_A01, 100)));
        assert_eq!(entered(4), None);
        // Each talk beat plays in the zone of the step's own speaker.
        for step in 0..33u8 {
            let Some(c) = completed(step, who) else {
                continue;
            };
            let stage = crate::cop_missions::stage(step).unwrap();
            let area = crate::promathia_zones::zone_by_scene(stage.scene)
                .map(|z| z.area)
                .or(match stage.scene {
                    s if s == crate::cop_missions::UPPER_JEUNO_SCENE => Some(UPPER_JEUNO),
                    s if s == crate::cop_missions::RULUDE_SCENE => Some(RULUDE),
                    s if s == crate::cop_missions::METALWORKS_SCENE => Some(METALWORKS),
                    s if s == crate::cop_missions::LOWER_JEUNO_SCENE => Some(LOWER_JEUNO),
                    s if s == crate::cop_missions::SELBINA_SCENE => Some(SELBINA),
                    _ => None,
                });
            assert_eq!(area, Some(c.zone), "{step}");
        }
        // Each battlefield beat plays in its arena, or in the entrance's zone.
        for (index, b) in crate::battlefield::PROMATHIA.iter().enumerate() {
            if let Some(c) = won(index, true, who) {
                let zone = b.arena.unwrap_or(c.zone);
                assert_eq!(zone, c.zone, "{index}");
                assert!(b.name.starts_with(zone_name(c.zone)), "{index}");
            }
        }
    }

    fn zone_name(zone: u16) -> &'static str {
        match zone {
            CARPENTERS => "Carpenters' Landing",
            SACRARIUM => "Sacrarium",
            MISAREAUX => "Misareaux Coast",
            SEALIONS_DEN => "Sealion's Den",
            AL_TAIEU => "Al'Taieu",
            HU_XZOI => "Grand Palace of Hu'Xzoi",
            BIBIKI => "Bibiki Bay",
            _ => "?",
        }
    }

    #[test]
    fn every_promathia_event_zone_is_baked() {
        let scenes = scenes();
        // Sixteen talks, five arrivals, ten wins.
        assert_eq!(scenes.len(), 31);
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
