//! A Shantotto Ascension: the add-on scenario's missions as far as the
//! engine carries them (missions 1 to 5; the line stops at mission 6).
//!
//! Behaviour reference: LandSandBoat's `scripts/missions/asa/*.lua`, its
//! Cloister battlefields `sugar-coated_directive.lua` and the Cloisters'
//! `Prime_ASA` monster scripts (GPL-3.0-or-later; read as a reference,
//! never copied). The data taken from them, re-expressed here: the mission
//! order, each step's zone, the area left, the speaker, the owned event id
//! and its parameters, the key item and item ids, the gil rewards, the
//! fights' monster ids, levels and looks, and the speakers' and
//! protocrystals' spots (`sql/npc_list.sql`, `sql/mob_spawn_points.sql`,
//! `sql/mob_pools.sql`; see NOTICE and docs/research/provenance.md).
//!
//! The steps (mission index = LandSandBoat's `xi.mission.id.asa`; the first
//! is current for every character, as LandSandBoat makes it):
//! - **0 A Shantotto Ascension:** walking into Windurst Walls from Windurst
//!   Waters or Windurst Woods at main job level 10 or more plays 510, then
//!   514.
//! - **1 Burgeoning Dread:** walking into East Sarutabaruta from Windurst
//!   Woods (not riding) plays 71; into West Sarutabaruta from Windurst Waters
//!   62, from Port Windurst 63. The scene names one of the four
//!   Enfeeblement Kits (LandSandBoat draws it at random in the event's
//!   update) as the one to bring.
//! - **2 That Which Curdles Blood:** Kuroido-Moido in Port Windurst (858),
//!   Faulpie in Southern San d'Oria (944) and Abd-al-Raziq in Bastok Mines
//!   (590) tell how the kit is made (synthesis: `crate::crafting`); Qufim
//!   Island's Trodden Snow takes the named kit (44) and gives the six
//!   Domina's seals.
//! - **3 Sugar-Coated Directive:** at each Cloister's protocrystal the
//!   matching seal is first refused; touched again, it calls the Cloister's
//!   prime (LandSandBoat's battlefield monster), whose defeat lets the next
//!   touch play 2 and trade the seal for its counterseal. Three or more
//!   counterseals at Trodden Snow play 45, pay 3,000, 10,000, 30,000 or
//!   50,000 gil (three to six) and take every seal and counterseal.
//! - **4 Enemy of the Empire (I):** Norg's Andrause (237, 238) asks for
//!   pictures of three monsters of the Sea Serpent Grotto, drawn from
//!   LandSandBoat's list; with all three he plays 241 and gives the Black
//!   Book.
//! - **5 Enemy of the Empire (II):** the stop ([`STOP`]): LandSandBoat has no
//!   script for missions 6 to 15.
//!
//! ENGINE readings:
//! - Key items are the retail key items, kept in the quest log's key-item
//!   set (`crate::quest_log`) like A Moogle Kupo d'Etat's; the line's place
//!   is the [`Record`].
//! - The kit is drawn as the arrival plays the scene and kept in the
//!   record; the engine sends no update reply, so the scene reads it from
//!   its first parameter, which the update would have written.
//! - There is no trade window: speaking to Trodden Snow while holding the
//!   named kit (or three counterseals) hands it over.
//! - Each Cloister's fight is its one prime (LandSandBoat's first arena's
//!   monster, level 40), standing while wanted at the spot just inside the
//!   Cloister's entrance where the engine's avatar trials stand theirs, not
//!   inside a battlefield. The battlefield itself (its time limit, party
//!   size, arenas and experience), and the prime's five Astral Flows before
//!   it can fall, are left out.
//! - The engine's pictures are not items (`crate::znm`), so one of a wanted
//!   monster counts as it is taken and is not handed over. Andrause gives the
//!   Soultrapper and twelve blank plates to a character without them, where
//!   the original sells them for 800 gil in the event. His events name the
//!   monsters through a server reply the engine does not send: the journal
//!   and the battle log name them.
//! - The refused seal, the prime's call and its fall are engine lines; the
//!   text of the engine's pages is engine text, not the original's.
use crate::quest_log::Ledger;
use glam::Vec3;

/// The zones of the line.
pub const WEST_SARUTABARUTA: u16 = 115;
pub const EAST_SARUTABARUTA: u16 = 116;
pub const QUFIM_ISLAND: u16 = 126;
pub const SOUTHERN_SAN_DORIA: u16 = 230;
pub const BASTOK_MINES: u16 = 234;
pub const WINDURST_WATERS: u16 = 238;
pub const WINDURST_WALLS: u16 = 239;
pub const PORT_WINDURST: u16 = 240;
pub const WINDURST_WOODS: u16 = 241;
pub const SEA_SERPENT_GROTTO: u16 = 176;
pub const NORG: u16 = 252;
pub const CLOISTER_OF_GALES: u16 = 201;
pub const CLOISTER_OF_STORMS: u16 = 202;
pub const CLOISTER_OF_FROST: u16 = 203;
pub const CLOISTER_OF_FLAMES: u16 = 207;
pub const CLOISTER_OF_TREMORS: u16 = 209;
pub const CLOISTER_OF_TIDES: u16 = 211;

/// The owned rows the line speaks through (the zones' own name tables;
/// Trodden Snow's lies seven rows before LandSandBoat's 0x0107e1cf).
pub const KUROIDO_MOIDO: u32 = 0x010f_0012;
pub const FAULPIE: u32 = 0x010e_6053;
pub const ABD_AL_RAZIQ: u32 = 0x010e_a01e;
pub const TRODDEN_SNOW: u32 = 0x0107_e1c8;
pub const ANDRAUSE: u32 = 0x010f_c076;
/// Where Trodden Snow stands (engine frame: LandSandBoat's x, -y, z).
pub const TRODDEN_SNOW_AT: Vec3 = Vec3::new(-19.775, 17.3, 104.4);

/// The line's key items (LandSandBoat's `xi.ki`), kept in the quest log's
/// key-item set.
pub const DOMINAS_SCARLET_SEAL: u16 = 1191;
pub const DOMINAS_CERULEAN_SEAL: u16 = 1192;
pub const DOMINAS_EMERALD_SEAL: u16 = 1193;
pub const DOMINAS_AMBER_SEAL: u16 = 1194;
pub const DOMINAS_VIOLET_SEAL: u16 = 1195;
pub const DOMINAS_AZURE_SEAL: u16 = 1196;
pub const SCARLET_COUNTERSEAL: u16 = 1197;
pub const CERULEAN_COUNTERSEAL: u16 = 1198;
pub const EMERALD_COUNTERSEAL: u16 = 1199;
pub const AMBER_COUNTERSEAL: u16 = 1200;
pub const VIOLET_COUNTERSEAL: u16 = 1201;
pub const AZURE_COUNTERSEAL: u16 = 1202;
pub const BLACK_BOOK: u16 = 1203;
/// Every key item the line gives (the census and the journal).
pub const KEY_ITEMS: [u16; 13] = [
    DOMINAS_SCARLET_SEAL,
    DOMINAS_CERULEAN_SEAL,
    DOMINAS_EMERALD_SEAL,
    DOMINAS_AMBER_SEAL,
    DOMINAS_VIOLET_SEAL,
    DOMINAS_AZURE_SEAL,
    SCARLET_COUNTERSEAL,
    CERULEAN_COUNTERSEAL,
    EMERALD_COUNTERSEAL,
    AMBER_COUNTERSEAL,
    VIOLET_COUNTERSEAL,
    AZURE_COUNTERSEAL,
    BLACK_BOOK,
];

/// The four Enfeeblement Kits (Poison, Blindness, Sleep, Silence) and the
/// potion each is made with.
pub const KITS: [u16; 4] = [2779, 2780, 2781, 2782];
pub const KIT_POTIONS: [u16; 4] = [4157, 4163, 4161, 4162];

/// The missions' names, by index (LandSandBoat's fifteen).
pub const MISSIONS: [&str; 15] = [
    "A Shantotto Ascension",
    "Burgeoning Dread",
    "That Which Curdles Blood",
    "Sugar-Coated Directive",
    "Enemy of the Empire (I)",
    "Enemy of the Empire (II)",
    "Sugar-Coated Subterfuge",
    "Shantotto in Chains",
    "Fountain of Trouble",
    "Battaru Royale",
    "Romancing the Clone",
    "Sisters in Arms",
    "Project: Shantottofication",
    "An Uneasy Peace",
    "A Shantotto Ascension (Fin)",
];
pub const LINE: &str = "A Shantotto Ascension";

/// The mission indices.
pub const ASCENSION: u8 = 0;
pub const BURGEONING_DREAD: u8 = 1;
pub const CURDLES_BLOOD: u8 = 2;
pub const SUGAR_COATED_DIRECTIVE: u8 = 3;
pub const ENEMY_OF_THE_EMPIRE_I: u8 = 4;
pub const ENEMY_OF_THE_EMPIRE_II: u8 = 5;
/// Where the line stops: Enemy of the Empire (I) is current and waits.
pub const STOP: u8 = ENEMY_OF_THE_EMPIRE_II;

/// The main job level the first scene needs.
pub const LEVEL: u8 = 10;
/// The counterseals Trodden Snow asks for at least.
pub const COUNTERSEALS_NEEDED: usize = 3;

/// One Cloister of Sugar-Coated Directive: its protocrystal (LandSandBoat's
/// entry NPC) and spot, its prime (the battlefield's first-arena monster,
/// a quest monster here), the seal it takes and the counterseal it gives.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cloister {
    pub zone: u16,
    pub protocrystal: u32,
    pub protocrystal_name: &'static str,
    /// Engine frame (LandSandBoat's x, -y, z).
    pub at: Vec3,
    pub prime: u32,
    pub prime_name: &'static str,
    pub seal: u16,
    pub counterseal: u16,
}

/// The six Cloisters (LandSandBoat's `*P_Entrance` rows and its
/// `*_Prime_ASA` first ids; the owned name tables carry both ids).
pub const CLOISTERS: [Cloister; 6] = [
    Cloister {
        zone: CLOISTER_OF_FLAMES,
        protocrystal: 0x010c_f02f,
        protocrystal_name: "Fire Protocrystal",
        at: Vec3::new(-722.131, 1.400, -597.955),
        prime: 17_625_110,
        prime_name: "Ifrit Prime",
        seal: DOMINAS_SCARLET_SEAL,
        counterseal: SCARLET_COUNTERSEAL,
    },
    Cloister {
        zone: CLOISTER_OF_TIDES,
        protocrystal: 0x010d_302f,
        protocrystal_name: "Water Protocrystal",
        at: Vec3::new(558.986, -35.099, 562.958),
        prime: 17_641_494,
        prime_name: "Leviathan Prime",
        seal: DOMINAS_CERULEAN_SEAL,
        counterseal: CERULEAN_COUNTERSEAL,
    },
    Cloister {
        zone: CLOISTER_OF_GALES,
        protocrystal: 0x010c_9032,
        protocrystal_name: "Wind Protocrystal",
        at: Vec3::new(-359.050, 0.126, -379.977),
        prime: 17_600_537,
        prime_name: "Garuda Prime",
        seal: DOMINAS_EMERALD_SEAL,
        counterseal: EMERALD_COUNTERSEAL,
    },
    Cloister {
        zone: CLOISTER_OF_TREMORS,
        protocrystal: 0x010d_1032,
        protocrystal_name: "Earth Protocrystal",
        at: Vec3::new(-539.946, -0.455, -493.872),
        prime: 17_633_305,
        prime_name: "Titan Prime",
        seal: DOMINAS_AMBER_SEAL,
        counterseal: AMBER_COUNTERSEAL,
    },
    Cloister {
        zone: CLOISTER_OF_STORMS,
        protocrystal: 0x010c_a035,
        protocrystal_name: "Lightning Protocrystal",
        at: Vec3::new(535.088, 14.931, 493.012),
        prime: 17_604_636,
        prime_name: "Ramuh Prime",
        seal: DOMINAS_VIOLET_SEAL,
        counterseal: VIOLET_COUNTERSEAL,
    },
    Cloister {
        zone: CLOISTER_OF_FROST,
        protocrystal: 0x010c_b041,
        protocrystal_name: "Ice Protocrystal",
        at: Vec3::new(560.011, 0.826, 600.017),
        prime: 17_608_744,
        prime_name: "Shiva Prime",
        seal: DOMINAS_AZURE_SEAL,
        counterseal: AZURE_COUNTERSEAL,
    },
];

/// The Cloister of `zone`, with its index in [`CLOISTERS`].
pub fn cloister(zone: u16) -> Option<(usize, &'static Cloister)> {
    CLOISTERS.iter().enumerate().find(|(_, c)| c.zone == zone)
}

/// The Cloister whose prime `monster` is.
pub fn cloister_of_prime(monster: u32) -> Option<(usize, &'static Cloister)> {
    CLOISTERS
        .iter()
        .enumerate()
        .find(|(_, c)| c.prime == monster)
}

/// Whether resident or marker `id` of `zone` speaks for the line.
pub fn actor(zone: u16, id: u32) -> bool {
    matches!(
        (zone, id),
        (PORT_WINDURST, KUROIDO_MOIDO)
            | (SOUTHERN_SAN_DORIA, FAULPIE)
            | (BASTOK_MINES, ABD_AL_RAZIQ)
            | (QUFIM_ISLAND, TRODDEN_SNOW)
            | (NORG, ANDRAUSE)
    ) || cloister(zone).is_some_and(|(_, c)| c.protocrystal == id)
}

/// A line of the battle log.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Log {
    /// A mission completed (its index).
    Completed(u8),
    /// A key item obtained.
    Obtained(u16),
    /// A key item handed over.
    Handed(u16),
    /// An item handed over.
    HandedItem(u16),
    /// Gil obtained.
    Gil(u32),
    /// A protocrystal refuses this seal (engine text).
    Refused(u16),
    /// This Cloister's prime is called (engine text).
    Called(&'static str),
    /// This Cloister's prime has fallen (engine text).
    Fallen(&'static str),
    /// The monsters Andrause still wants a picture of (engine text).
    Wanted([Option<&'static str>; 3]),
    /// A picture Andrause wants was taken (engine text).
    Pictured(&'static str),
    /// Engine text.
    Text(&'static str),
}
impl Log {
    pub fn text(self) -> String {
        match self {
            Self::Completed(m) => format!(
                "{LINE}: {} complete.",
                MISSIONS.get(usize::from(m)).copied().unwrap_or(LINE)
            ),
            Self::Obtained(k) => {
                format!("Obtained key item: {}.", crate::quest_log::key_item_name(k))
            }
            Self::Handed(k) => format!("You hand over the {}.", crate::quest_log::key_item_name(k)),
            Self::HandedItem(i) => format!("You hand over the {}.", crate::quest_log::item_name(i)),
            Self::Gil(g) => format!("Obtained {g} gil."),
            Self::Refused(k) => format!(
                "Something within the protocrystal pushes the {} away.",
                crate::quest_log::key_item_name(k)
            ),
            Self::Called(name) => format!("{name} rises before the protocrystal!"),
            Self::Fallen(name) => {
                format!("{name} falls. The protocrystal will take the seal now.")
            }
            Self::Wanted(names) => format!("Andrause wants pictures of: {}.", list(names)),
            Self::Pictured(name) => format!("Andrause will want this picture of the {name}."),
            Self::Text(t) => t.to_owned(),
        }
    }
}

fn list(names: [Option<&'static str>; 3]) -> String {
    names.into_iter().flatten().collect::<Vec<_>>().join(", ")
}

/// Engine text (ENGINE-AUTHORED).
pub mod text {
    pub const NOTHING: &str = "You find nothing out of the ordinary.";
}

/// What a talk or an arrival does: the owned event (in `zone`; `event` 0
/// plays none), the event that follows it, the battle-log lines and what
/// it takes or gives.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Beat {
    pub zone: u16,
    pub event: u16,
    pub params: Option<[i32; 8]>,
    /// The event the server starts as this one ends.
    pub follow: Option<u16>,
    pub log: Vec<Log>,
    /// The item the talk takes.
    pub takes: Option<u16>,
    /// Gil the talk gives.
    pub gil: u32,
    /// The Cloister prime the talk calls.
    pub calls: Option<u32>,
    /// The talk gives a Soultrapper and plates to a character without them.
    pub supplies: bool,
}
impl Beat {
    fn event(zone: u16, event: u16, params: Option<[i32; 8]>) -> Self {
        Self {
            zone,
            event,
            params,
            ..Self::default()
        }
    }
    fn with(mut self, log: Log) -> Self {
        self.log.push(log);
        self
    }
}

/// Up to eight parameters.
fn params(p: &[i32]) -> Option<[i32; 8]> {
    let mut out = [0; 8];
    out[..p.len()].copy_from_slice(p);
    Some(out)
}

/// The gil Trodden Snow pays for `n` counterseals.
pub fn reward(n: usize) -> u32 {
    match n {
        3 => 3_000,
        4 => 10_000,
        5 => 30_000,
        6 => 50_000,
        _ => 0,
    }
}

pub const RECORD_SIZE: usize = 16;
const MAGIC: &[u8; 4] = b"ASA1";

/// The monsters Andrause asks pictures of (LandSandBoat's list for the
/// mission, by the names of its templates, without Blubber Eyes, which the
/// engine does not place).
pub const SUBJECTS: [&str; 22] = [
    "Bigclaw",
    "Brook Sahagin",
    "Riparian Sahagin",
    "Rivulet Sahagin",
    "Royal Leech",
    "Undead Bats",
    "Grotto Pugil",
    "Sea Bonze",
    "Bog Sahagin",
    "Marsh Sahagin",
    "Rock Crab",
    "Razorjaw Pugil",
    "Sahagin Parasite",
    "Swamp Sahagin",
    "Devil Manta",
    "Dire Bat",
    "Lagoon Sahagin",
    "Delta Sahagin",
    "Coastal Sahagin",
    "Mousse",
    "Robber Crab",
    "Shore Sahagin",
];
/// How many draws of three there are ([`drawn`]).
const DRAWS: u8 = 220;

/// The three monsters of draw `n`, each another one.
fn drawn(n: u8) -> [usize; 3] {
    let n = usize::from(n);
    let first = n % SUBJECTS.len();
    let second = (first + 1 + n / SUBJECTS.len()) % SUBJECTS.len();
    [first, second, (second + 1 + n % 11) % SUBJECTS.len()]
}

/// The rules a saved record was written under.
pub fn identity() -> u64 {
    crate::area::fingerprint(
        b"asa-v2:missions-0-14:stop-5:kit-1-4:cloister-bits-6:flames,tides,gales,tremors,storms,frost:mission-4-draw-1-220,pictures-3:keys-in-quest-log",
    )
}
/// The rules of the builds whose line stopped at mission 5. Their records
/// kept the Cloisters' bytes past Sugar-Coated Directive.
fn old_identity() -> u64 {
    crate::area::fingerprint(
        b"asa-v1:missions-0-14:stop-4:kit-1-4:cloister-bits-6:flames,tides,gales,tremors,storms,frost:keys-in-quest-log",
    )
}

/// The character's place on the line (kept beside the save,
/// `world_host::asa`). A default record has not begun.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Record {
    /// Missions completed: the current mission's index.
    mission: u8,
    /// The kit Burgeoning Dread named: 1 + its index in [`KITS`] (0: none).
    kit: u8,
    /// The Cloisters whose protocrystal has refused its seal once (bits in
    /// [`CLOISTERS`] order; LandSandBoat's per-avatar mission variable).
    refused: u8,
    /// The Cloisters whose prime has fallen (LandSandBoat's battlefield
    /// win).
    won: u8,
    /// Enemy of the Empire (I): 1 + the draw of the three monsters (0: not
    /// asked yet), and which of them are pictured.
    draw: u8,
    pictured: u8,
}

impl Record {
    pub fn is_default(self) -> bool {
        self == Self::default()
    }
    /// The current mission's index (missions completed).
    pub fn mission(self) -> u8 {
        self.mission
    }
    /// The kit Burgeoning Dread named, once drawn.
    pub fn kit(self) -> Option<u16> {
        KITS.get(usize::from(self.kit.checked_sub(1)?)).copied()
    }
    pub fn refused(self, cloister: usize) -> bool {
        self.refused >> cloister & 1 == 1
    }
    pub fn won(self, cloister: usize) -> bool {
        self.won >> cloister & 1 == 1
    }
    fn complete(&mut self) -> Log {
        let done = self.mission;
        self.mission += 1;
        (self.refused, self.won, self.draw, self.pictured) = (0, 0, 0, 0);
        Log::Completed(done)
    }
    pub fn validate(self) -> Result<(), String> {
        let cloisters = (1u8 << CLOISTERS.len()) - 1;
        if self.mission > STOP
            || usize::from(self.kit) > KITS.len()
            || (self.mission > BURGEONING_DREAD && self.kit == 0)
            || self.refused & !cloisters != 0
            || self.won & !cloisters != 0
            || self.won & !self.refused != 0
            || (self.mission != SUGAR_COATED_DIRECTIVE && (self.refused | self.won) != 0)
            || self.draw > DRAWS
            || self.pictured > 0b111
            || (self.draw == 0 && self.pictured != 0)
            || (self.mission != ENEMY_OF_THE_EMPIRE_I && self.draw != 0)
        {
            return Err("Invalid A Shantotto Ascension record".into());
        }
        Ok(())
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        let mut b = [0; RECORD_SIZE];
        b[..4].copy_from_slice(MAGIC);
        b[4..12].copy_from_slice(&identity().to_le_bytes());
        b[12] = self.mission;
        b[13] = self.kit;
        // The Cloisters' bytes hold the pictures in the mission after them.
        (b[14], b[15]) = if self.mission == ENEMY_OF_THE_EMPIRE_I {
            (self.draw, self.pictured)
        } else {
            (self.refused, self.won)
        };
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        let b: &[u8; RECORD_SIZE] = b
            .try_into()
            .map_err(|_| "Invalid A Shantotto Ascension record extent")?;
        let rules = u64::from_le_bytes(b[4..12].try_into().unwrap());
        let old = rules == old_identity();
        if &b[..4] != MAGIC || rules != identity() && !old || old && b[12] > ENEMY_OF_THE_EMPIRE_I {
            return Err("Invalid A Shantotto Ascension record rules/header".into());
        }
        let mut out = Self {
            mission: b[12],
            kit: b[13],
            ..Self::default()
        };
        if out.mission != ENEMY_OF_THE_EMPIRE_I {
            (out.refused, out.won) = (b[14], b[15]);
        } else if !old {
            (out.draw, out.pictured) = (b[14], b[15]);
        }
        out.validate()?;
        Ok(out)
    }

    /// Walking into `zone` from `from` at main job level `level`, `riding`
    /// a chocobo; `roll` draws the kit. The arrival's scene, if any.
    pub fn arrive(
        &mut self,
        zone: u16,
        from: Option<u16>,
        level: u8,
        riding: bool,
        roll: u64,
    ) -> Option<Beat> {
        let from = from?;
        match self.mission {
            ASCENSION
                if zone == WINDURST_WALLS
                    && matches!(from, WINDURST_WATERS | WINDURST_WOODS)
                    && level >= LEVEL =>
            {
                let done = self.complete();
                Some(Beat {
                    follow: Some(514),
                    ..Beat::event(WINDURST_WALLS, 510, None).with(done)
                })
            }
            BURGEONING_DREAD => {
                let event = match (zone, from) {
                    (EAST_SARUTABARUTA, WINDURST_WOODS) if !riding => 71,
                    (WEST_SARUTABARUTA, WINDURST_WATERS) => 62,
                    (WEST_SARUTABARUTA, PORT_WINDURST) => 63,
                    _ => return None,
                };
                let index = (roll % KITS.len() as u64) as usize;
                self.kit = index as u8 + 1;
                let done = self.complete();
                Some(Beat::event(zone, event, params(&[i32::from(KITS[index])])).with(done))
            }
            _ => None,
        }
    }

    /// Speaking to the line's `actor` in `zone`. `holds_kit`: the named kit
    /// is held.
    pub fn talk(
        &mut self,
        keys: &mut Ledger,
        zone: u16,
        actor: u32,
        holds_kit: bool,
    ) -> Option<Beat> {
        if let Some((i, c)) = cloister(zone).filter(|(_, c)| c.protocrystal == actor) {
            return self.protocrystal(keys, i, c);
        }
        let kit = self.kit()?;
        let index = KITS.iter().position(|k| *k == kit)?;
        let kit = i32::from(kit);
        match (self.mission, zone, actor) {
            (CURDLES_BLOOD, PORT_WINDURST, KUROIDO_MOIDO) => Some(Beat::event(
                zone,
                858,
                params(&[kit, 1134, 0, 2778, i32::from(KIT_POTIONS[index]), 4099]),
            )),
            (CURDLES_BLOOD, SOUTHERN_SAN_DORIA, FAULPIE) => Some(Beat::event(
                zone,
                944,
                params(&[kit, 2773, 917, 917, 2776, 4103]),
            )),
            (CURDLES_BLOOD, BASTOK_MINES, ABD_AL_RAZIQ) => Some(Beat::event(
                zone,
                590,
                params(&[kit, 2774, 929, 4103, 2777, 4103]),
            )),
            (CURDLES_BLOOD, QUFIM_ISLAND, TRODDEN_SNOW) if holds_kit => {
                let mut beat = Beat {
                    takes: self.kit(),
                    ..Beat::event(zone, 44, None)
                }
                .with(Log::HandedItem(kit as u16));
                for c in CLOISTERS {
                    if keys.give_key(c.seal) {
                        beat.log.push(Log::Obtained(c.seal));
                    }
                }
                let done = self.complete();
                Some(beat.with(done))
            }
            (SUGAR_COATED_DIRECTIVE, QUFIM_ISLAND, TRODDEN_SNOW) => {
                let held = CLOISTERS
                    .iter()
                    .filter(|c| keys.has_key(c.counterseal))
                    .count();
                if held < COUNTERSEALS_NEEDED {
                    return None;
                }
                let gil = reward(held);
                let mut beat = Beat {
                    gil,
                    ..Beat::event(zone, 45, None)
                };
                for c in CLOISTERS {
                    if keys.spend_key(c.counterseal) {
                        beat.log.push(Log::Handed(c.counterseal));
                    }
                    keys.spend_key(c.seal);
                }
                beat.log.push(Log::Gil(gil));
                let done = self.complete();
                Some(beat.with(done))
            }
            _ => None,
        }
    }

    /// The monsters Andrause still wants a picture of.
    pub fn wanted(self) -> [Option<&'static str>; 3] {
        let Some(n) = self.draw.checked_sub(1) else {
            return [None; 3];
        };
        let mut i = 0;
        drawn(n).map(|s| {
            i += 1;
            (self.pictured >> (i - 1) & 1 == 0).then_some(SUBJECTS[s])
        })
    }

    /// Andrause in Norg (missions 5 and after); `roll` draws the monsters.
    pub fn andrause(&mut self, keys: &mut Ledger, roll: u64) -> Option<Beat> {
        if self.mission > ENEMY_OF_THE_EMPIRE_I {
            return Some(Beat::event(NORG, 240, None));
        }
        if self.mission != ENEMY_OF_THE_EMPIRE_I {
            return None;
        }
        if self.draw == 0 {
            self.draw = 1 + (roll % u64::from(DRAWS)) as u8;
            return Some(
                Beat {
                    supplies: true,
                    ..Beat::event(NORG, 237, None)
                }
                .with(Log::Wanted(self.wanted())),
            );
        }
        let left = self.wanted().iter().flatten().count();
        if left > 0 {
            return Some(
                Beat {
                    supplies: true,
                    ..Beat::event(NORG, 238, params(&[left as i32]))
                }
                .with(Log::Wanted(self.wanted())),
            );
        }
        let mut beat = Beat::event(NORG, 241, params(&[0, 1]));
        if keys.give_key(BLACK_BOOK) {
            beat.log.push(Log::Obtained(BLACK_BOOK));
        }
        let done = self.complete();
        Some(beat.with(done))
    }

    /// A picture of a monster of `zone` with LandSandBoat's `template`
    /// taken: whether it is one Andrause wants.
    pub fn pictured(&mut self, zone: u16, template: &str) -> Option<Log> {
        if zone != SEA_SERPENT_GROTTO {
            return None;
        }
        let (i, name) = self.wanted().into_iter().enumerate().find_map(|(i, n)| {
            let n = n?;
            let own = n.replace(' ', "_");
            let rest = template.strip_prefix(own.as_str())?;
            (rest.is_empty() || rest.starts_with('_')).then_some((i, n))
        })?;
        self.pictured |= 1 << i;
        Some(Log::Pictured(name))
    }

    /// A Cloister's protocrystal (index `i`) touched with its seal: refused
    /// once, then its prime called; after the prime's fall, the seal is
    /// traded for the counterseal (event 2).
    fn protocrystal(&mut self, keys: &mut Ledger, i: usize, c: &Cloister) -> Option<Beat> {
        if self.mission != SUGAR_COATED_DIRECTIVE || !keys.has_key(c.seal) {
            return None;
        }
        if !self.refused(i) {
            self.refused |= 1 << i;
            return Some(Beat {
                zone: c.zone,
                log: vec![Log::Refused(c.seal)],
                ..Beat::default()
            });
        }
        if !self.won(i) {
            return Some(Beat {
                zone: c.zone,
                calls: Some(c.prime),
                log: vec![Log::Called(c.prime_name)],
                ..Beat::default()
            });
        }
        keys.spend_key(c.seal);
        keys.give_key(c.counterseal);
        Some(
            Beat::event(c.zone, 2, None)
                .with(Log::Handed(c.seal))
                .with(Log::Obtained(c.counterseal)),
        )
    }

    /// Whether a Cloister's prime `monster` is still wanted (its seal held,
    /// refused once, the prime not yet fallen).
    pub fn wants(self, keys: &Ledger, monster: u32) -> bool {
        cloister_of_prime(monster).is_some_and(|(i, c)| {
            self.mission == SUGAR_COATED_DIRECTIVE
                && keys.has_key(c.seal)
                && self.refused(i)
                && !self.won(i)
        })
    }

    /// A Cloister's prime `monster` defeated while wanted.
    pub fn defeated(&mut self, keys: &Ledger, monster: u32) -> Option<Log> {
        if !self.wants(keys, monster) {
            return None;
        }
        let (i, c) = cloister_of_prime(monster)?;
        self.won |= 1 << i;
        Some(Log::Fallen(c.prime_name))
    }
}

/// The journal's page of the line (engine text): the missions done and
/// what the current one asks. `None` before it begins.
pub fn journal(r: Record, keys: &Ledger) -> Option<(String, String)> {
    if r.is_default() {
        return None;
    }
    let mut body = String::new();
    for m in 0..r.mission {
        body.push_str(&format!("{} — Completed\n", MISSIONS[usize::from(m)]));
    }
    let kit = r
        .kit()
        .map_or_else(String::new, crate::quest_log::item_name);
    let task = match r.mission {
        BURGEONING_DREAD => "Leave Windurst for East Sarutabaruta (from Windurst Woods) or West Sarutabaruta (from Windurst Waters or Port Windurst).".to_owned(),
        CURDLES_BLOOD => format!(
            "Bring the {kit} to Trodden Snow on Qufim Island. Kuroido-Moido in Port Windurst, Faulpie in Southern San d'Oria and Abd-al-Raziq in Bastok Mines know how it is made."
        ),
        SUGAR_COATED_DIRECTIVE => {
            let held = CLOISTERS
                .iter()
                .filter(|c| keys.has_key(c.counterseal))
                .count();
            format!(
                "Take the Domina's seals to the protocrystals of the six Cloisters and best the avatars there; bring three or more counterseals to Trodden Snow on Qufim Island ({held} held)."
            )
        }
        ENEMY_OF_THE_EMPIRE_I if r.draw == 0 => "Speak to Andrause in Norg.".to_owned(),
        ENEMY_OF_THE_EMPIRE_I => match list(r.wanted()) {
            left if left.is_empty() => "Return to Andrause in Norg.".to_owned(),
            left => format!(
                "Take pictures of these monsters of the Sea Serpent Grotto for Andrause in Norg: {left}. Use a blank soul plate from the Items window while you fight one."
            ),
        },
        _ => format!(
            "{} is not in this world yet: the line stops here.",
            MISSIONS[usize::from(STOP)]
        ),
    };
    body.push_str(&task);
    Some((LINE.to_owned(), body))
}

/// Every owned event of the line (zone, event, parameters), for the census.
pub fn scenes() -> Vec<(u16, u16, [i32; 8])> {
    let p = |v: &[i32]| params(v).unwrap();
    let mut out = vec![
        (WINDURST_WALLS, 510, [0; 8]),
        (WINDURST_WALLS, 514, [0; 8]),
        (EAST_SARUTABARUTA, 71, p(&[2779])),
        (WEST_SARUTABARUTA, 62, p(&[2779])),
        (WEST_SARUTABARUTA, 63, p(&[2779])),
        (PORT_WINDURST, 858, p(&[2779, 1134, 0, 2778, 4157, 4099])),
        (
            SOUTHERN_SAN_DORIA,
            944,
            p(&[2779, 2773, 917, 917, 2776, 4103]),
        ),
        (BASTOK_MINES, 590, p(&[2779, 2774, 929, 4103, 2777, 4103])),
        (QUFIM_ISLAND, 44, [0; 8]),
        (QUFIM_ISLAND, 45, [0; 8]),
        (NORG, 237, [0; 8]),
        (NORG, 238, p(&[3])),
        (NORG, 240, [0; 8]),
        (NORG, 241, p(&[0, 1])),
    ];
    out.extend(CLOISTERS.iter().map(|c| (c.zone, 2, [0; 8])));
    out
}

/// The zones of the line's events; a package bakes them into its events
/// cache (`scripts/game-recipe/events.zones`).
pub const ZONES: [u16; 14] = [
    NORG,
    WINDURST_WALLS,
    EAST_SARUTABARUTA,
    WEST_SARUTABARUTA,
    PORT_WINDURST,
    SOUTHERN_SAN_DORIA,
    BASTOK_MINES,
    QUFIM_ISLAND,
    CLOISTER_OF_FLAMES,
    CLOISTER_OF_TIDES,
    CLOISTER_OF_GALES,
    CLOISTER_OF_TREMORS,
    CLOISTER_OF_STORMS,
    CLOISTER_OF_FROST,
];

#[cfg(test)]
mod tests {
    use super::*;

    /// Walks missions 1 to 4 on the record alone, to the stop.
    #[test]
    fn the_line_walks_to_its_stop() {
        let mut r = Record::default();
        let mut k = Ledger::default();
        // The first scene: from Windurst Waters or Woods, at level 10.
        assert!(r
            .arrive(WINDURST_WALLS, Some(WINDURST_WATERS), 9, false, 0)
            .is_none());
        assert!(r
            .arrive(WINDURST_WALLS, Some(PORT_WINDURST), 10, false, 0)
            .is_none());
        assert!(r.arrive(WINDURST_WALLS, None, 10, false, 0).is_none());
        let b = r
            .arrive(WINDURST_WALLS, Some(WINDURST_WOODS), 10, false, 0)
            .unwrap();
        assert_eq!(
            (b.zone, b.event, b.follow),
            (WINDURST_WALLS, 510, Some(514))
        );
        assert_eq!(b.log, vec![Log::Completed(ASCENSION)]);
        assert!(r
            .arrive(WINDURST_WALLS, Some(WINDURST_WOODS), 10, false, 0)
            .is_none());
        // Burgeoning Dread: not riding into East Sarutabaruta.
        assert!(r
            .arrive(EAST_SARUTABARUTA, Some(WINDURST_WOODS), 10, true, 0)
            .is_none());
        assert!(r
            .arrive(WEST_SARUTABARUTA, Some(WINDURST_WOODS), 10, false, 0)
            .is_none());
        let b = r
            .arrive(WEST_SARUTABARUTA, Some(PORT_WINDURST), 1, true, 6)
            .unwrap();
        assert_eq!((b.event, b.params.unwrap()[0]), (63, 2781));
        assert_eq!(r.kit(), Some(2781));
        assert_eq!(r.mission(), CURDLES_BLOOD);
        // The three who know the recipe, in their own zones.
        let b = r.talk(&mut k, PORT_WINDURST, KUROIDO_MOIDO, false).unwrap();
        assert_eq!(
            (b.event, b.params.unwrap()),
            (858, [2781, 1134, 0, 2778, 4161, 4099, 0, 0])
        );
        assert_eq!(
            r.talk(&mut k, SOUTHERN_SAN_DORIA, FAULPIE, false)
                .unwrap()
                .event,
            944
        );
        assert_eq!(
            r.talk(&mut k, BASTOK_MINES, ABD_AL_RAZIQ, false)
                .unwrap()
                .event,
            590
        );
        assert!(r.talk(&mut k, BASTOK_MINES, FAULPIE, false).is_none());
        // Trodden Snow wants the kit.
        assert!(r.talk(&mut k, QUFIM_ISLAND, TRODDEN_SNOW, false).is_none());
        let b = r.talk(&mut k, QUFIM_ISLAND, TRODDEN_SNOW, true).unwrap();
        assert_eq!((b.event, b.takes), (44, Some(2781)));
        assert!(CLOISTERS.iter().all(|c| k.has_key(c.seal)));
        assert_eq!(r.mission(), SUGAR_COATED_DIRECTIVE);
        assert!(r
            .talk(&mut k, PORT_WINDURST, KUROIDO_MOIDO, false)
            .is_none());
        // Two counterseals are not enough.
        for (i, c) in CLOISTERS.iter().enumerate() {
            assert!(!r.wants(&k, c.prime));
            let b = r.talk(&mut k, c.zone, c.protocrystal, false).unwrap();
            assert_eq!(b.log, vec![Log::Refused(c.seal)]);
            let b = r.talk(&mut k, c.zone, c.protocrystal, false).unwrap();
            assert_eq!(b.calls, Some(c.prime));
            assert!(r.wants(&k, c.prime));
            assert_eq!(r.defeated(&k, c.prime), Some(Log::Fallen(c.prime_name)));
            assert_eq!(r.defeated(&k, c.prime), None);
            let b = r.talk(&mut k, c.zone, c.protocrystal, false).unwrap();
            assert_eq!((b.zone, b.event), (c.zone, 2));
            assert!(!k.has_key(c.seal) && k.has_key(c.counterseal));
            assert!(r.talk(&mut k, c.zone, c.protocrystal, false).is_none());
            if i == 1 {
                assert!(r.talk(&mut k, QUFIM_ISLAND, TRODDEN_SNOW, false).is_none());
            }
            if i == 3 {
                break;
            }
        }
        let b = r.talk(&mut k, QUFIM_ISLAND, TRODDEN_SNOW, false).unwrap();
        assert_eq!((b.event, b.gil), (45, 10_000));
        assert!(KEY_ITEMS.iter().all(|key| !k.has_key(*key)));
        assert_eq!(r.mission(), ENEMY_OF_THE_EMPIRE_I);
        // Andrause's three pictures.
        assert!(r.pictured(SEA_SERPENT_GROTTO, "Bigclaw").is_none());
        let b = r.andrause(&mut k, 0).unwrap();
        assert_eq!((b.zone, b.event, b.supplies), (NORG, 237, true));
        assert_eq!(
            r.wanted(),
            [
                Some("Bigclaw"),
                Some("Brook Sahagin"),
                Some("Riparian Sahagin")
            ]
        );
        assert!(r.pictured(NORG, "Bigclaw").is_none());
        assert!(r.pictured(SEA_SERPENT_GROTTO, "Rivulet_Sahagin").is_none());
        assert_eq!(
            r.pictured(SEA_SERPENT_GROTTO, "Bigclaw_aggro"),
            Some(Log::Pictured("Bigclaw"))
        );
        assert!(r.pictured(SEA_SERPENT_GROTTO, "Bigclaw_aggro").is_none());
        assert_eq!(Record::decode(&r.encode()).unwrap(), r);
        let b = r.andrause(&mut k, 7).unwrap();
        assert_eq!((b.event, b.params.unwrap()[0]), (238, 2));
        for t in ["Brook_Sahagin", "Riparian_Sahagin"] {
            r.pictured(SEA_SERPENT_GROTTO, t).unwrap();
        }
        let b = r.andrause(&mut k, 0).unwrap();
        assert_eq!(b.event, 241);
        assert!(k.has_key(BLACK_BOOK));
        assert_eq!(r.mission(), STOP);
        assert_eq!(r.andrause(&mut k, 0).unwrap().event, 240);
        // The stop: nothing else answers.
        assert!(r.talk(&mut k, QUFIM_ISLAND, TRODDEN_SNOW, true).is_none());
        let c = CLOISTERS[5];
        assert!(r.talk(&mut k, c.zone, c.protocrystal, false).is_none());
        r.validate().unwrap();
        assert!(journal(r, &k).unwrap().1.contains("stops here"));
    }

    /// A save of the builds that stopped at Andrause goes on with him, with
    /// the Cloisters' bytes it still held.
    #[test]
    fn a_record_of_the_old_stop_goes_on() {
        let r = Record {
            mission: SUGAR_COATED_DIRECTIVE,
            kit: 2,
            refused: 0b11_1111,
            won: 0b00_1111,
            ..Record::default()
        };
        let mut old = r.encode();
        old[4..12].copy_from_slice(&old_identity().to_le_bytes());
        assert_eq!(Record::decode(&old).unwrap(), r);
        old[12] = ENEMY_OF_THE_EMPIRE_I;
        let mut now = Record::decode(&old).unwrap();
        assert_eq!(now.mission(), ENEMY_OF_THE_EMPIRE_I);
        assert_eq!(now.wanted(), [None; 3]);
        assert!(now.andrause(&mut Ledger::default(), 99).is_some());
        assert_eq!(Record::decode(&now.encode()).unwrap(), now);
        old[12] = STOP;
        assert!(Record::decode(&old).is_err());
    }

    #[test]
    fn every_draw_names_three_monsters_of_the_grotto() {
        for n in 0..DRAWS {
            let [a, b, c] = drawn(n);
            assert!(a != b && b != c && a != c, "{n}");
        }
        // Each of them is a field monster the engine places there.
        let tables = crate::lsb_mobs::tables().unwrap();
        let placed: Vec<&str> = crate::field_spawns::table()
            .unwrap()
            .iter()
            .filter_map(|s| tables.spawn(s.lsb?))
            .filter(|p| p.zone == SEA_SERPENT_GROTTO)
            .map(|p| p.template.as_str())
            .collect();
        for s in SUBJECTS {
            let own = s.replace(' ', "_");
            assert!(placed.iter().any(|t| t.starts_with(own.as_str())), "{s}");
        }
    }

    #[test]
    fn the_rewards_follow_the_counterseals() {
        assert_eq!(
            (3..=6).map(reward).collect::<Vec<_>>(),
            [3_000, 10_000, 30_000, 50_000]
        );
        assert_eq!(reward(2), 0);
    }

    #[test]
    fn the_record_round_trips_and_refuses_damage() {
        assert!(Record::default().is_default());
        let r = Record {
            mission: SUGAR_COATED_DIRECTIVE,
            kit: 4,
            refused: 0b10_0101,
            won: 0b00_0100,
            ..Record::default()
        };
        assert_eq!(Record::decode(&r.encode()).unwrap(), r);
        for (at, value) in [
            (12, STOP + 1),
            (13, 5),
            (14, 0x40),
            (15, 0b10_0110),
            (13, 0),
        ] {
            let mut bad = r.encode();
            bad[at] = value;
            assert!(Record::decode(&bad).is_err(), "{at} {value}");
        }
        let mut bad = r.encode();
        bad[5] ^= 1;
        assert!(Record::decode(&bad).is_err());
        assert!(Record::decode(&r.encode()[..15]).is_err());
        // Cloisters before their mission are refused too.
        let early = Record {
            mission: CURDLES_BLOOD,
            kit: 1,
            refused: 1,
            ..Record::default()
        };
        assert!(early.validate().is_err());
    }

    #[test]
    fn every_event_zone_is_baked_and_built() {
        let recipe = include_str!("../../../scripts/game-recipe/events.zones");
        let baked: Vec<u16> = recipe
            .lines()
            .filter(|l| !l.starts_with('#'))
            .filter_map(|l| l.trim().parse().ok())
            .collect();
        for (zone, _, _) in scenes() {
            assert!(ZONES.contains(&zone) && baked.contains(&zone), "{zone}");
        }
        for zone in ZONES {
            assert!(
                crate::landscapes::VERIFIED.iter().any(|l| l.area == zone),
                "{zone} is not built"
            );
        }
        for k in KEY_ITEMS {
            assert!(
                !crate::quest_log::key_item_name(k).starts_with("key item"),
                "{k}"
            );
        }
        // Each prime is a quest monster of mission 4 in its own Cloister.
        for c in CLOISTERS {
            let s = crate::quest_spawns::spawn(c.prime).unwrap();
            assert_eq!((s.zone, s.name.as_str()), (c.zone, c.prime_name));
            assert_eq!(
                s.caller,
                crate::quest_spawns::Caller::Shantotto(SUGAR_COATED_DIRECTIVE)
            );
            assert_eq!(s.level(), 40);
        }
    }
}
