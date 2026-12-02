//! A Crystalline Prophecy (the add-on scenario's mission line): its first
//! three missions, on their original events.
//!
//! Behaviour reference: LandSandBoat's `scripts/missions/acp/*.lua`, the
//! NPC and monster scripts that move the line on
//! (`scripts/zones/Qufim_Island/npcs/qm3.lua`; `qm1.lua` of Batallia Downs,
//! Rolanberry Fields and Sauromugue Champaign; their Goblins' and three
//! notorious monsters' `mobs/*.lua`) and `sql/mob_droplist.sql` (GPL-3.0-
//! or-later; read as a reference, no code copied: the mission ids, event
//! ids, key-item numbers, item numbers and rates below are its data,
//! re-expressed, see docs/research/provenance.md). The ??? ids are the
//! owned entity rows that bear LandSandBoat's object (its ids lie three to
//! seven rows higher in these zones); every event is in the owned banks
//! and runs to its end in `event_run`.
//!
//! **The way in.** LandSandBoat makes the line's first mission current for
//! every character. Arriving in Lower Jeuno at main level 10 or above plays
//! 10094 (the crystal over Jeuno) and completes it. Its event update
//! (option 1) asks the server whether Verena and the Star Sibyl are away
//! (LandSandBoat: Zilart missions 8 to 16, Windurst's Moon Reading); the
//! engine sends no reply, so the scene plays as for a character with both
//! present (ENGINE).
//!
//! **The Echo Awakens.** Seedspall Lux, Luna and Astrum are field drops
//! (Jugner Forest's Orcs, Pashhow Marshlands' Quadav, Meriphataud
//! Mountains' Yagudo; `content/lsb/mob-drops.tsv`). Examining the ??? of
//! Qufim Island while holding the three (there is no trade window: holding
//! them hands them over, ENGINE) plays 31 and completes the mission.
//!
//! **Gatherer of Light (I).** From The Echo Awakens on, a Goblin of
//! Batallia Downs, Rolanberry Fields or Sauromugue Champaign drops its
//! field's Goblin key item (the salad, the juice, the grub; 15 %, 16 % in
//! Batallia Downs) once. Examining the field's ??? with it, and without the
//! field's Seedspall key item, calls up the field's Goblin (Vegnix
//! Greenthumb, Chuglix Berrypaws, Dribblix Greasemaw: quest monsters,
//! `crate::quest_spawns`), whose defeat gives the Seedspall Roseum,
//! Caerulum or Viridis. The three at Qufim Island's ??? play 32; they are
//! taken and the mission completes.
//!
//! **Where it stops.** Gatherer of Light (II) is then current. Its
//! confrontation at the ??? is with five Seed Mandragoras whose look
//! (LandSandBoat model 2352) has no converted rig in the engine's monster
//! table (LandSandBoat itself only stubs that fight), so the mission waits.
//! The later missions are past it: Those Who Lurk in Shadows (Fei'Yin and
//! Qu'Bia Arena; its battlefield's Seed beastmen have the same kind of
//! look, models 2353-2356), Remember Me in Your Dreams (Hall of the Gods),
//! Born of Her Nightmares (Lower Delkfutt's Tower), and Banishing the Echo
//! to the finale, for which LandSandBoat has no script.
//!
//! **Left out.** The Viridian Key and the other keys of the Tenshodo
//! coffer, Squintrox Dryeyes' replacements, and the experience and
//! settings LandSandBoat ties to the line.
//!
//! The record (the current mission and the line's key items) is kept beside
//! the save (`world_host::acp`); a save without it starts at the first
//! mission with no key item.

/// The areas (zone ids).
pub const LOWER_JEUNO: u16 = 245;
pub const QUFIM_ISLAND: u16 = 126;
pub const BATALLIA_DOWNS: u16 = 105;
pub const ROLANBERRY_FIELDS: u16 = 110;
pub const SAUROMUGUE_CHAMPAIGN: u16 = 120;

/// Zones whose owned events the line plays; a package bakes them into its
/// events cache (`scripts/game-recipe/events.zones`).
pub const ZONES: &[u16] = &[LOWER_JEUNO, QUFIM_ISLAND];

/// LandSandBoat's mission ids (`xi.mission.id.acp`).
pub const A_CRYSTALLINE_PROPHECY: u8 = 0;
pub const THE_ECHO_AWAKENS: u8 = 1;
pub const GATHERER_OF_LIGHT_I: u8 = 2;
pub const GATHERER_OF_LIGHT_II: u8 = 3;
/// The last mission the engine can make current (where the line stops).
pub const LAST: u8 = GATHERER_OF_LIGHT_II;

/// The missions' names, by id (LandSandBoat's twelve).
pub const MISSIONS: [&str; 12] = [
    "A Crystalline Prophecy",
    "The Echo Awakens",
    "Gatherer of Light (I)",
    "Gatherer of Light (II)",
    "Those Who Lurk in Shadows (I)",
    "Those Who Lurk in Shadows (II)",
    "Those Who Lurk in Shadows (III)",
    "Remember Me in Your Dreams",
    "Born of Her Nightmares",
    "Banishing the Echo",
    "Ode of Life Bestowing",
    "A Crystalline Prophecy (Fin)",
];

/// The main job level the line begins at.
pub const LEVEL: u8 = 10;

/// The owned events (zone, event).
pub const PROPHECY: (u16, u16) = (LOWER_JEUNO, 10094);
pub const ECHO_AWAKENS: (u16, u16) = (QUFIM_ISLAND, 31);
pub const GATHERER: (u16, u16) = (QUFIM_ISLAND, 32);

/// The items The Echo Awakens hands over (Seedspall Lux, Luna, Astrum).
pub const SEEDSPALL_ITEMS: [u16; 3] = [2740, 2741, 2742];

/// The line's key items (LandSandBoat's numbers, `xi.ki`).
pub const BLAND_GOBLIN_SALAD: u16 = 1085;
pub const GREASY_GOBLIN_JUICE: u16 = 1086;
pub const SMOKED_GOBLIN_GRUB: u16 = 1087;
pub const SEEDSPALL_ROSEUM: u16 = 1088;
pub const SEEDSPALL_CAERULUM: u16 = 1089;
pub const SEEDSPALL_VIRIDIS: u16 = 1090;
/// Every key item of the line, in record bit order.
pub const KEY_ITEMS: [u16; 6] = [
    BLAND_GOBLIN_SALAD,
    GREASY_GOBLIN_JUICE,
    SMOKED_GOBLIN_GRUB,
    SEEDSPALL_ROSEUM,
    SEEDSPALL_CAERULUM,
    SEEDSPALL_VIRIDIS,
];
const SEEDSPALLS: [u16; 3] = [SEEDSPALL_ROSEUM, SEEDSPALL_CAERULUM, SEEDSPALL_VIRIDIS];

/// A key item's name (the owned key-item resource is not retained; the
/// names are the ones the owned dialogue gives them).
pub fn key_item_name(key: u16) -> &'static str {
    match key {
        BLAND_GOBLIN_SALAD => "Bowl of Bland Goblin Salad",
        GREASY_GOBLIN_JUICE => "Jug of Greasy Goblin Juice",
        SMOKED_GOBLIN_GRUB => "Chunk of Smoked Goblin Grub",
        SEEDSPALL_ROSEUM => "Seedspall Roseum",
        SEEDSPALL_CAERULUM => "Seedspall Caerulum",
        SEEDSPALL_VIRIDIS => "Seedspall Viridis",
        _ => "Key item",
    }
}

/// The ??? of Qufim Island (owned row; LandSandBoat's `qm3`, 17293790) and
/// its spot (server frame: y is down).
pub const QUFIM_QM: u32 = 0x0107_e1d7;
pub const QUFIM_QM_AT: [f32; 3] = [-120.342, -19.471, 306.661];

/// One field of Gatherer of Light (I): its ??? (LandSandBoat's `qm1`), the
/// Goblin it calls up, the key item that lures it, the Seedspall it gives
/// and the rate (percent) at which the field's Goblins drop the lure.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Field {
    pub zone: u16,
    pub qm: u32,
    pub qm_at: [f32; 3],
    pub monster: u32,
    pub lure: u16,
    pub seedspall: u16,
    pub percent: u32,
}

/// The three fields (LandSandBoat's ids: Batallia's `qm1` 17207797, Vegnix
/// Greenthumb 17207710; Rolanberry's 17228320, Chuglix Berrypaws 17228249;
/// Sauromugue's 17269191, Dribblix Greasemaw 17269114).
pub const FIELDS: [Field; 3] = [
    Field {
        zone: BATALLIA_DOWNS,
        qm: 0x0106_91f0,
        qm_at: [-407.526, -23.507, 412.544],
        monster: 0x0106_919e,
        lure: BLAND_GOBLIN_SALAD,
        seedspall: SEEDSPALL_ROSEUM,
        // LandSandBoat's `math.random(1, 100) >= 85`.
        percent: 16,
    },
    Field {
        zone: ROLANBERRY_FIELDS,
        qm: 0x0106_e21d,
        qm_at: [-686.216, -31.556, -369.723],
        monster: 0x0106_e1d9,
        lure: GREASY_GOBLIN_JUICE,
        seedspall: SEEDSPALL_CAERULUM,
        percent: 15,
    },
    Field {
        zone: SAUROMUGUE_CHAMPAIGN,
        qm: 0x0107_81c4,
        qm_at: [203.939, 0.000, -238.811],
        monster: 0x0107_817a,
        lure: SMOKED_GOBLIN_GRUB,
        seedspall: SEEDSPALL_VIRIDIS,
        percent: 15,
    },
];

/// The Goblins whose defeat may drop a field's lure (LandSandBoat's mob
/// scripts of those fields; not every kind lives in every field).
pub const GOBLINS: [&str; 9] = [
    "Goblin Bounty Hunter",
    "Goblin Digger",
    "Goblin Furrier",
    "Goblin Gambler",
    "Goblin Leecher",
    "Goblin Mugger",
    "Goblin Pathfinder",
    "Goblin Shaman",
    "Goblin Smithy",
];

/// The field of `zone`, if it is one of the three.
pub fn field(zone: u16) -> Option<&'static Field> {
    FIELDS.iter().find(|f| f.zone == zone)
}

/// The field whose Goblin `monster` is.
pub fn field_of_monster(monster: u32) -> Option<&'static Field> {
    FIELDS.iter().find(|f| f.monster == monster)
}

/// Whether `id` in `zone` is one of the line's ???.
pub fn actor(zone: u16, id: u32) -> bool {
    (zone == QUFIM_ISLAND && id == QUFIM_QM) || field(zone).is_some_and(|f| f.qm == id)
}

/// What an examined ??? does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Examined {
    /// Play this owned event (zone, event); the mission just completed.
    Completed { event: (u16, u16), mission: u8 },
    /// Call up this field's Goblin.
    Calls(u32),
    /// Nothing happens.
    Nothing,
}

pub const RECORD_SIZE: usize = 16;
const MAGIC: &[u8; 4] = b"ACP1";

/// The line's progress: the current mission (LandSandBoat's id) and the
/// line's key items held (bits in [`KEY_ITEMS`] order).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Record {
    mission: u8,
    keys: u8,
}

impl Record {
    pub fn is_default(self) -> bool {
        self == Self::default()
    }
    /// The current mission (LandSandBoat's id).
    pub fn mission(self) -> u8 {
        self.mission
    }
    pub fn has_key(self, key: u16) -> bool {
        KEY_ITEMS
            .iter()
            .position(|k| *k == key)
            .is_some_and(|bit| self.keys >> bit & 1 == 1)
    }
    fn set_key(&mut self, key: u16, held: bool) {
        if let Some(bit) = KEY_ITEMS.iter().position(|k| *k == key) {
            if held {
                self.keys |= 1 << bit;
            } else {
                self.keys &= !(1 << bit);
            }
        }
    }
    /// The key items held, in [`KEY_ITEMS`] order.
    pub fn keys(self) -> impl Iterator<Item = u16> {
        KEY_ITEMS.into_iter().filter(move |k| self.has_key(*k))
    }
    /// Arriving in `zone` at main level `level`: the first mission's scene
    /// in Lower Jeuno (it completes the mission).
    pub fn arrive(&mut self, zone: u16, level: u8) -> Option<(u16, u16)> {
        (self.mission == A_CRYSTALLINE_PROPHECY && zone == LOWER_JEUNO && level >= LEVEL).then(
            || {
                self.mission = THE_ECHO_AWAKENS;
                PROPHECY
            },
        )
    }
    /// Examining the ??? `id` of `zone` (`items`: whether the three
    /// Seedspall items are held; the caller takes them on The Echo
    /// Awakens' completion).
    pub fn examine(&mut self, zone: u16, id: u32, items: bool) -> Examined {
        if zone == QUFIM_ISLAND && id == QUFIM_QM {
            return match self.mission {
                THE_ECHO_AWAKENS if items => {
                    self.mission = GATHERER_OF_LIGHT_I;
                    Examined::Completed {
                        event: ECHO_AWAKENS,
                        mission: THE_ECHO_AWAKENS,
                    }
                }
                GATHERER_OF_LIGHT_I if SEEDSPALLS.iter().all(|k| self.has_key(*k)) => {
                    for k in SEEDSPALLS {
                        self.set_key(k, false);
                    }
                    self.mission = GATHERER_OF_LIGHT_II;
                    Examined::Completed {
                        event: GATHERER,
                        mission: GATHERER_OF_LIGHT_I,
                    }
                }
                _ => Examined::Nothing,
            };
        }
        // A field's ???: its lure held and its Seedspall not yet.
        match field(zone).filter(|f| f.qm == id) {
            Some(f) if self.has_key(f.lure) && !self.has_key(f.seedspall) => {
                Examined::Calls(f.monster)
            }
            _ => Examined::Nothing,
        }
    }
    /// Whether a called Goblin of the fields is still wanted (its
    /// Seedspall not yet held).
    pub fn wants(self, monster: u32) -> bool {
        field_of_monster(monster).is_some_and(|f| !self.has_key(f.seedspall))
    }
    /// A field's Goblin `monster` defeated: its Seedspall, when not held.
    pub fn defeated(&mut self, monster: u32) -> Option<u16> {
        let f = field_of_monster(monster)?;
        (!self.has_key(f.seedspall)).then(|| {
            self.set_key(f.seedspall, true);
            f.seedspall
        })
    }
    /// A monster named `name` of `zone` defeated (`roll`: 0-99): a field
    /// Goblin's lure from The Echo Awakens on, once, at the field's rate.
    pub fn goblin(&mut self, zone: u16, name: &str, roll: u32) -> Option<u16> {
        let f = field(zone)?;
        (self.mission >= THE_ECHO_AWAKENS
            && GOBLINS.contains(&name)
            && !self.has_key(f.lure)
            && roll < f.percent)
            .then(|| {
                self.set_key(f.lure, true);
                f.lure
            })
    }
    pub fn validate(self) -> Result<(), String> {
        if self.mission > LAST || u32::from(self.keys) >> KEY_ITEMS.len() != 0 {
            return Err("Invalid Crystalline Prophecy record".into());
        }
        Ok(())
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        let mut b = [0; RECORD_SIZE];
        b[..4].copy_from_slice(MAGIC);
        b[4..12].copy_from_slice(&identity().to_le_bytes());
        b[12] = self.mission;
        b[13] = self.keys;
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        let b: &[u8; RECORD_SIZE] = b
            .try_into()
            .map_err(|_| "Invalid Crystalline Prophecy record extent")?;
        if &b[..4] != MAGIC
            || u64::from_le_bytes(b[4..12].try_into().unwrap()) != identity()
            || b[14..] != [0, 0]
        {
            return Err("Invalid Crystalline Prophecy record rules/header".into());
        }
        let r = Self {
            mission: b[12],
            keys: b[13],
        };
        r.validate()?;
        Ok(r)
    }
    /// The journal's page (F4): the current mission, what it asks for and
    /// the line's key items held.
    pub fn page(self) -> (String, String) {
        let name = MISSIONS[usize::from(self.mission)];
        let ask = match self.mission {
            A_CRYSTALLINE_PROPHECY => "Arrive in Lower Jeuno at main level 10 or above.".to_owned(),
            THE_ECHO_AWAKENS => "Examine the ??? on Qufim Island holding a Seedspall Lux, a \
                Seedspall Luna and a Seedspall Astrum (the Orcs of Jugner Forest, the Quadav of \
                Pashhow Marshlands and the Yagudo of Meriphataud Mountains carry them)."
                .to_owned(),
            GATHERER_OF_LIGHT_I => "Bring the Seedspall Roseum, Caerulum and Viridis to the ??? \
                on Qufim Island. The Goblins of Batallia Downs, Rolanberry Fields and Sauromugue \
                Champaign carry what lures their field's Goblin to its ???."
                .to_owned(),
            _ => "Not yet served: the confrontation with the Seed Mandragoras on Qufim Island \
                (their look has no drawn monster in this engine)."
                .to_owned(),
        };
        let mut body = format!("Current mission: {name}\n\n{ask}");
        if self.mission > 0 {
            body.push_str("\n\nCompleted:");
            for done in &MISSIONS[..usize::from(self.mission)] {
                body.push_str(&format!("\n{done}"));
            }
        }
        let keys: Vec<&str> = self.keys().map(key_item_name).collect();
        if !keys.is_empty() {
            body.push_str(&format!("\n\nKey items: {}", keys.join(", ")));
        }
        ("A Crystalline Prophecy".into(), body)
    }
}

/// The record's rules: its layout, its missions and its key items.
pub fn identity() -> u64 {
    crate::area::fingerprint(b"acp-v1:mission-lsb-id:last3:keys-bits:1085,1086,1087,1088,1089,1090")
}

/// The line's battle-log line for a completed mission.
pub fn completed_line(mission: u8) -> &'static str {
    match mission {
        A_CRYSTALLINE_PROPHECY => "A Crystalline Prophecy: mission complete (F4).",
        THE_ECHO_AWAKENS => "A Crystalline Prophecy: The Echo Awakens complete (F4).",
        _ => "A Crystalline Prophecy: Gatherer of Light (I) complete (F4).",
    }
}

/// The line's battle-log line for a key item obtained.
pub fn obtained_line(key: u16) -> &'static str {
    match key {
        BLAND_GOBLIN_SALAD => "Obtained key item: Bowl of Bland Goblin Salad.",
        GREASY_GOBLIN_JUICE => "Obtained key item: Jug of Greasy Goblin Juice.",
        SMOKED_GOBLIN_GRUB => "Obtained key item: Chunk of Smoked Goblin Grub.",
        SEEDSPALL_ROSEUM => "Obtained key item: Seedspall Roseum.",
        SEEDSPALL_CAERULUM => "Obtained key item: Seedspall Caerulum.",
        _ => "Obtained key item: Seedspall Viridis.",
    }
}

/// Every owned event of the line (zone, event, parameters), for the census.
pub fn scenes() -> Vec<(u16, u16, [i32; 8])> {
    [PROPHECY, ECHO_AWAKENS, GATHERER]
        .into_iter()
        .map(|(z, e)| (z, e, [0; 8]))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The line as far as it goes: arrival, the items, the lures, the
    /// Goblins and the Seedspalls, then it waits at Gatherer of Light (II).
    #[test]
    fn the_line_runs_to_gatherer_of_light_two() {
        let mut r = Record::default();
        assert!(r.is_default());
        // Below level 10, or elsewhere, nothing.
        assert_eq!(r.arrive(LOWER_JEUNO, 9), None);
        assert_eq!(r.arrive(QUFIM_ISLAND, 50), None);
        assert_eq!(r.arrive(LOWER_JEUNO, 10), Some(PROPHECY));
        assert_eq!(r.mission(), THE_ECHO_AWAKENS);
        // Plays once.
        assert_eq!(r.arrive(LOWER_JEUNO, 10), None);
        // No lure before The Echo Awakens... and none without the items.
        assert_eq!(r.examine(QUFIM_ISLAND, QUFIM_QM, false), Examined::Nothing);
        assert_eq!(
            r.examine(QUFIM_ISLAND, QUFIM_QM, true),
            Examined::Completed {
                event: ECHO_AWAKENS,
                mission: THE_ECHO_AWAKENS
            }
        );
        assert_eq!(r.mission(), GATHERER_OF_LIGHT_I);
        for f in FIELDS {
            // Not a Goblin, a miss: nothing.
            assert_eq!(r.goblin(f.zone, "Wild Rabbit", 0), None);
            assert_eq!(r.goblin(f.zone, "Goblin Gambler", f.percent), None);
            assert_eq!(r.examine(f.zone, f.qm, false), Examined::Nothing);
            assert_eq!(r.goblin(f.zone, "Goblin Gambler", 0), Some(f.lure));
            assert_eq!(r.goblin(f.zone, "Goblin Gambler", 0), None);
            assert_eq!(r.examine(f.zone, f.qm, false), Examined::Calls(f.monster));
            assert!(r.wants(f.monster));
            // Not before all three.
            assert_eq!(r.examine(QUFIM_ISLAND, QUFIM_QM, true), Examined::Nothing);
            assert_eq!(r.defeated(f.monster), Some(f.seedspall));
            assert_eq!(r.defeated(f.monster), None);
            assert!(!r.wants(f.monster));
            assert_eq!(r.examine(f.zone, f.qm, false), Examined::Nothing);
        }
        assert_eq!(r.keys().count(), 6);
        assert_eq!(
            r.examine(QUFIM_ISLAND, QUFIM_QM, false),
            Examined::Completed {
                event: GATHERER,
                mission: GATHERER_OF_LIGHT_I
            }
        );
        // The Seedspalls are taken; the lures stay.
        assert_eq!(
            r.keys().collect::<Vec<_>>(),
            vec![BLAND_GOBLIN_SALAD, GREASY_GOBLIN_JUICE, SMOKED_GOBLIN_GRUB]
        );
        assert_eq!(r.mission(), LAST);
        // It waits there.
        assert_eq!(r.examine(QUFIM_ISLAND, QUFIM_QM, true), Examined::Nothing);
        assert!(r.page().1.contains("Gatherer of Light (II)"));
    }

    #[test]
    fn the_record_round_trips_and_refuses_what_it_does_not_know() {
        let mut r = Record::default();
        r.arrive(LOWER_JEUNO, 30);
        r.goblin(BATALLIA_DOWNS, "Goblin Smithy", 0);
        let b = r.encode();
        assert_eq!(Record::decode(&b), Ok(r));
        for i in 0..RECORD_SIZE {
            let mut bad = b;
            bad[i] ^= 0x80;
            assert!(Record::decode(&bad).is_err(), "byte {i}");
        }
        let mut later = b;
        later[12] = LAST + 1;
        assert!(Record::decode(&later).is_err());
        let mut unknown = b;
        unknown[13] = 1 << KEY_ITEMS.len();
        assert!(Record::decode(&unknown).is_err());
        assert!(Record::decode(&b[..RECORD_SIZE - 1]).is_err());
        // The identity is the rules': it changes only with them.
        assert_eq!(identity(), identity());
    }

    #[test]
    fn every_event_plays_in_a_baked_zone_once_per_step() {
        let scenes = scenes();
        assert_eq!(scenes.len(), 3);
        assert!(scenes.iter().all(|(z, _, _)| ZONES.contains(z)));
        let recipe = include_str!("../../../scripts/game-recipe/events.zones");
        let baked: Vec<u16> = recipe
            .lines()
            .filter(|l| !l.starts_with('#'))
            .filter_map(|l| l.trim().parse().ok())
            .collect();
        for zone in ZONES {
            assert!(baked.contains(zone), "events.zones lacks {zone}");
        }
        // Each ??? stands in its own zone, and the Goblins are quest
        // monsters of the line there.
        for f in FIELDS {
            assert!(actor(f.zone, f.qm));
            let s = crate::quest_spawns::spawn(f.monster).unwrap();
            assert_eq!(s.zone, f.zone);
            assert_eq!(
                s.caller,
                crate::quest_spawns::Caller::Crystalline(GATHERER_OF_LIGHT_I)
            );
        }
        assert!(actor(QUFIM_ISLAND, QUFIM_QM));
    }
}
