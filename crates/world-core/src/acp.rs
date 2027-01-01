//! A Crystalline Prophecy (the add-on scenario's mission line): its first
//! nine missions, on their original events.
//!
//! Behaviour reference: LandSandBoat's `scripts/missions/acp/*.lua` (only
//! the first holds steps; the others are stubs), the NPC, zone, battlefield
//! and monster scripts that move the line on
//! (`scripts/zones/Qufim_Island/npcs/qm3.lua`; `qm1.lua` of Batallia Downs,
//! Rolanberry Fields and Sauromugue Champaign; their Goblins' and three
//! notorious monsters' `mobs/*.lua`; `FeiYin/Zone.lua` and
//! `npcs/Seed_Afterglow.lua`, `scripts/effects/mark_of_seed.lua`,
//! `QuBia_Arena/npcs/Burning_Circle.lua`,
//! `scripts/battlefields/QuBia_Arena/those_who_lurk_in_shadows.lua`, the
//! `Zone.lua` of Hall of the Gods and Lower Delkfutt's Tower) and
//! `sql/mob_droplist.sql`, `sql/mob_spawn_points.sql`, `sql/mob_pools.sql`
//! and `sql/npc_list.sql` (GPL-3.0-or-later; read as a reference, no code
//! copied: the mission ids, event ids, key-item numbers, item numbers,
//! rates, spots, levels, looks and time limits below are its data,
//! re-expressed, see docs/research/provenance.md). The ??? and the Seed
//! Afterglows are the owned entity rows that bear LandSandBoat's objects
//! (its ids lie three to seven rows higher for the ???, one row lower for
//! the Afterglows); the Seed monsters' ids are LandSandBoat's and the owned
//! rows of their names. Every event is in the owned banks and runs to its
//! end in `event_run`.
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
//! **Gatherer of Light (II).** LandSandBoat only stubs its confrontation:
//! the ??? sets a mark ("Confrontation Battles are not working yet", the
//! five Seed Mandragoras and a 30-minute Confrontation named in comments),
//! and examining it again plays 34 and completes the mission. The engine
//! stages it as the line's other fights (ENGINE-AUTHORED): the first
//! examination calls up the five Seed Mandragoras (LandSandBoat's spawn
//! rows beside the ???, level 32, its pool's look and notorious type) as
//! quest monsters; they must all fall within 30 minutes, and the fight is
//! lost if the time runs out or the character falls (the ??? calls them
//! again). Their defeat is kept in the record; the next examination plays
//! 34.
//!
//! **Those Who Lurk in Shadows (I).** Arriving in Fei'Yin plays 29 and
//! completes it.
//!
//! **Those Who Lurk in Shadows (II).** The nine Seed Afterglows of Fei'Yin
//! (undrawn markers at LandSandBoat's `npc_list` spots): touching the first
//! sets the Mark of Seed's glow for 30 minutes (LandSandBoat's effect
//! duration); every other Afterglow touched while it glows adds a facet;
//! the ninth plays 28 and gives the Mark of Seed key item. If the glow
//! fades first, the facets are lost (the effect's end resets them) and no
//! Afterglow answers until the character has left the area and come back
//! (LandSandBoat's `needToZone`). Event 28 ends on a choice between the
//! Mark of Seed (option 100) and the Azure Key (200); the engine reads no
//! answer and gives the Mark (ENGINE). The glow is session state: it ends
//! with the area, as the engine's effects do (ENGINE). With the Mark held,
//! Qu'Bia Arena's Burning Circle plays 5 and completes the mission (that
//! step is commented out in LandSandBoat, "pending fixes for the BCNM
//! mobs"; the engine plays it as written there).
//!
//! **Those Who Lurk in Shadows (III).** LandSandBoat's mission battlefield
//! (`those_who_lurk_in_shadows`, marked experimental): with the Mark of Seed
//! held, examining the Burning Circle spends the Mark and enters the fight
//! against the Seed Orc, Seed Quadav, Seed Yagudo and Seed Goblin of its
//! first battlefield area (level 50; ordinary, not notorious, as their
//! pools), with a 30-minute limit. It is staged as an orb battlefield is
//! (`crate::bcnm`; ENGINE-AUTHORED): no entry menu and no entry or win
//! scene (LandSandBoat's generic battlefield events 32000/32001 take
//! parameters the engine does not reproduce), the character is carried in
//! beside them and, once it ends, back to the area's entrance. Losing
//! (time, or the character's fall) leaves the Mark spent: the Afterglows
//! give it again. Winning completes the mission. The level cap (99) is not
//! enforced, trusts are not called.
//!
//! **Remember Me in Your Dreams.** Arriving in the Hall of the Gods from
//! Ro'Maeve plays 5 and completes it. **Born of Her Nightmares.** Arriving
//! in Lower Delkfutt's Tower from Qufim Island plays 34 and completes it.
//!
//! **Where it stops.** Banishing the Echo is then current: LandSandBoat has
//! no step for it or for the two missions after it, so the line waits.
//!
//! **Left out.** The Viridian, Amber, Azure and Ivory Keys of the Tenshodo
//! coffer (and the repeat fights that give them), Squintrox Dryeyes'
//! replacements, and the experience and settings LandSandBoat ties to the
//! line.
//!
//! The record (the current mission, the line's key items and the Seed
//! Mandragoras' defeat) is kept beside the save (`world_host::acp`); a save
//! without it starts at the first mission with no key item.

/// The areas (zone ids).
pub const LOWER_JEUNO: u16 = 245;
pub const QUFIM_ISLAND: u16 = 126;
pub const BATALLIA_DOWNS: u16 = 105;
pub const ROLANBERRY_FIELDS: u16 = 110;
pub const SAUROMUGUE_CHAMPAIGN: u16 = 120;
pub const FEIYIN: u16 = 204;
pub const QUBIA_ARENA: u16 = 206;
pub const RO_MAEVE: u16 = 122;
pub const HALL_OF_THE_GODS: u16 = 251;
pub const LOWER_DELKFUTTS_TOWER: u16 = 184;

/// Zones whose owned events the line plays; a package bakes them into its
/// events cache (`scripts/game-recipe/events.zones`).
pub const ZONES: &[u16] = &[
    LOWER_JEUNO,
    QUFIM_ISLAND,
    FEIYIN,
    QUBIA_ARENA,
    HALL_OF_THE_GODS,
    LOWER_DELKFUTTS_TOWER,
];

/// LandSandBoat's mission ids (`xi.mission.id.acp`).
pub const A_CRYSTALLINE_PROPHECY: u8 = 0;
pub const THE_ECHO_AWAKENS: u8 = 1;
pub const GATHERER_OF_LIGHT_I: u8 = 2;
pub const GATHERER_OF_LIGHT_II: u8 = 3;
pub const THOSE_WHO_LURK_I: u8 = 4;
pub const THOSE_WHO_LURK_II: u8 = 5;
pub const THOSE_WHO_LURK_III: u8 = 6;
pub const REMEMBER_ME: u8 = 7;
pub const BORN_OF_HER_NIGHTMARES: u8 = 8;
pub const BANISHING_THE_ECHO: u8 = 9;
/// The last mission the engine can make current (where the line stops).
pub const LAST: u8 = BANISHING_THE_ECHO;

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
/// Gatherer of Light (II)'s end at the ???.
pub const CONFRONTED: (u16, u16) = (QUFIM_ISLAND, 34);
/// Those Who Lurk in Shadows (I): arriving in Fei'Yin.
pub const LURKERS: (u16, u16) = (FEIYIN, 29);
/// The ninth Seed Afterglow: the Mark of Seed.
pub const MARKED: (u16, u16) = (FEIYIN, 28);
/// Those Who Lurk in Shadows (II)'s end at the Burning Circle.
pub const CIRCLE: (u16, u16) = (QUBIA_ARENA, 5);
/// Remember Me in Your Dreams: the Hall of the Gods from Ro'Maeve.
pub const DREAMS: (u16, u16) = (HALL_OF_THE_GODS, 5);
/// Born of Her Nightmares: Lower Delkfutt's Tower from Qufim Island.
pub const NIGHTMARES: (u16, u16) = (LOWER_DELKFUTTS_TOWER, 34);

/// The items The Echo Awakens hands over (Seedspall Lux, Luna, Astrum).
pub const SEEDSPALL_ITEMS: [u16; 3] = [2740, 2741, 2742];

/// The line's key items (LandSandBoat's numbers, `xi.ki`).
pub const BLAND_GOBLIN_SALAD: u16 = 1085;
pub const GREASY_GOBLIN_JUICE: u16 = 1086;
pub const SMOKED_GOBLIN_GRUB: u16 = 1087;
pub const SEEDSPALL_ROSEUM: u16 = 1088;
pub const SEEDSPALL_CAERULUM: u16 = 1089;
pub const SEEDSPALL_VIRIDIS: u16 = 1090;
pub const MARK_OF_SEED: u16 = 1091;
/// Every key item of the line, in record bit order.
pub const KEY_ITEMS: [u16; 7] = [
    BLAND_GOBLIN_SALAD,
    GREASY_GOBLIN_JUICE,
    SMOKED_GOBLIN_GRUB,
    SEEDSPALL_ROSEUM,
    SEEDSPALL_CAERULUM,
    SEEDSPALL_VIRIDIS,
    MARK_OF_SEED,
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
        MARK_OF_SEED => "Mark of Seed",
        _ => "Key item",
    }
}

/// The ??? of Qufim Island (owned row; LandSandBoat's `qm3`, 17293790) and
/// its spot (server frame: y is down).
pub const QUFIM_QM: u32 = 0x0107_e1d7;
pub const QUFIM_QM_AT: [f32; 3] = [-120.342, -19.471, 306.661];

/// The five Seed Mandragoras of Gatherer of Light (II) (LandSandBoat's
/// spawn ids 17293643-17293647, the owned rows of that name).
pub const MANDRAGORAS: [u32; 5] = [
    0x0107_e14b,
    0x0107_e14c,
    0x0107_e14d,
    0x0107_e14e,
    0x0107_e14f,
];

/// Qu'Bia Arena's Burning Circle: the owned entrance row the area plan
/// places (as the orb battlefields', `crate::bcnm`; LandSandBoat's
/// `BC_Entrance` is 17621587).
pub const BURNING_CIRCLE: u32 = 0x010c_e252;

/// The Seed Orc, Seed Quadav, Seed Yagudo and Seed Goblin of the
/// battlefield's first area (LandSandBoat's ids 17621290-17621293, the
/// owned rows of those names).
pub const SEED_BEASTMEN: [u32; 4] = [0x010c_e12a, 0x010c_e12b, 0x010c_e12c, 0x010c_e12d];

/// The nine Seed Afterglows of Fei'Yin: the owned rows (one row above
/// LandSandBoat's ids 17613147-17613155) and LandSandBoat's `npc_list`
/// spots (server frame: y is down).
pub const AFTERGLOWS: [(u32, [f32; 3]); 9] = [
    (0x010c_c15c, [-103.709, -16.113, -101.801]),
    (0x010c_c15d, [-9.346, -16.507, 94.972]),
    (0x010c_c15e, [29.729, -16.126, -48.528]),
    (0x010c_c15f, [38.283, -15.537, 124.999]),
    (0x010c_c160, [-73.061, 0.462, 156.653]),
    (0x010c_c161, [-160.000, -15.425, 162.500]),
    (0x010c_c162, [-192.000, 0.113, 170.000]),
    (0x010c_c163, [-130.000, 0.113, 71.999]),
    (0x010c_c164, [30.000, 0.113, 128.000]),
];

/// The time limit of both fights (LandSandBoat: the battlefield's
/// `timeLimit`, the Confrontation its ??? names) and the Mark of Seed's
/// glow (the effect's duration), in minutes.
pub const FIGHT_MINUTES: u32 = 30;
pub const GLOW_MINUTES: u32 = 30;
const MINUTE: u32 = 60 * 60;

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

/// The index of Seed Afterglow `id` of Fei'Yin.
pub fn afterglow(id: u32) -> Option<usize> {
    AFTERGLOWS.iter().position(|(a, _)| *a == id)
}

/// Whether `id` in `zone` is one of the line's ??? (or the Afterglows, or
/// the Burning Circle).
pub fn actor(zone: u16, id: u32) -> bool {
    (zone == QUFIM_ISLAND && id == QUFIM_QM)
        || field(zone).is_some_and(|f| f.qm == id)
        || (zone == FEIYIN && afterglow(id).is_some())
        || (zone == QUBIA_ARENA && id == BURNING_CIRCLE)
}

/// What an examined ??? (or the Burning Circle) does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Examined {
    /// Play this owned event (zone, event); the mission just completed.
    Completed { event: (u16, u16), mission: u8 },
    /// Call up this field's Goblin.
    Calls(u32),
    /// Call up the five Seed Mandragoras (Gatherer of Light (II)).
    Confronts,
    /// Enter the Seed battlefield (Those Who Lurk in Shadows (III)); the
    /// caller spends the Mark with [`Record::enter`] once it can.
    Enters,
    /// Nothing happens.
    Nothing,
}

/// Who a fight is against.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Foe {
    /// The five Seed Mandragoras at Qufim Island's ???.
    Mandragoras,
    /// The four Seed beastmen of Qu'Bia Arena's battlefield.
    Beastmen,
}

impl Foe {
    pub fn ids(self) -> &'static [u32] {
        match self {
            Self::Mandragoras => &MANDRAGORAS,
            Self::Beastmen => &SEED_BEASTMEN,
        }
    }
    pub fn zone(self) -> u16 {
        match self {
            Self::Mandragoras => QUFIM_ISLAND,
            Self::Beastmen => QUBIA_ARENA,
        }
    }
    /// The fight monster `id` belongs to.
    pub fn of(id: u32) -> Option<Self> {
        [Self::Mandragoras, Self::Beastmen]
            .into_iter()
            .find(|f| f.ids().contains(&id))
    }
}

/// An open fight of the line (session state: never saved; a restore or a
/// departure ends it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fight {
    pub foe: Foe,
    /// One bit per monster defeated (in [`Foe::ids`] order).
    defeated: u8,
    /// Ticks spent.
    spent: u32,
    /// Won or lost: the monsters leave once nothing fights.
    pub ended: bool,
    pub won: bool,
}

impl Fight {
    pub fn new(foe: Foe) -> Self {
        Self {
            foe,
            defeated: 0,
            spent: 0,
            ended: false,
            won: false,
        }
    }
    fn index(self, id: u32) -> Option<usize> {
        self.foe.ids().iter().position(|m| *m == id)
    }
    /// Whether monster `id` stands: one of this fight's, not yet defeated,
    /// while the fight is open.
    pub fn up(self, id: u32) -> bool {
        !self.ended && self.index(id).is_some_and(|i| self.defeated >> i & 1 == 0)
    }
    /// `id` defeated: `true` when it counted; the last one wins.
    pub fn defeat(&mut self, id: u32) -> bool {
        if !self.up(id) {
            return false;
        }
        self.defeated |= 1 << self.index(id).unwrap();
        if self.defeated.count_ones() as usize == self.foe.ids().len() {
            self.ended = true;
            self.won = true;
        }
        true
    }
    pub fn defeats(self) -> usize {
        self.defeated.count_ones() as usize
    }
    /// The fight is lost (the character fell), unless it has ended.
    pub fn lose(&mut self) {
        self.ended = true;
    }
    /// One 60 Hz tick; `true` once, when the time limit runs out (the fight
    /// is then lost).
    pub fn tick(&mut self) -> bool {
        if self.ended {
            return false;
        }
        self.spent = self.spent.saturating_add(1);
        if self.spent >= FIGHT_MINUTES * MINUTE {
            self.ended = true;
            return true;
        }
        false
    }
    /// The ticks left.
    pub fn remaining(self) -> u32 {
        (FIGHT_MINUTES * MINUTE).saturating_sub(self.spent)
    }
}

/// The Mark of Seed's glow while the Afterglows are touched (session
/// state; LandSandBoat's effect and its `needToZone`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Glow {
    /// The Afterglows touched (bit per [`AFTERGLOWS`] index).
    lit: u16,
    /// Ticks the glow has left (0: no glow).
    left: u32,
    /// The glow faded: no Afterglow answers until the area is left.
    faded: bool,
}

impl Glow {
    /// How many Afterglows are lit.
    pub fn lit(self) -> u32 {
        self.lit.count_ones()
    }
    pub fn glowing(self) -> bool {
        self.left > 0
    }
    pub fn faded(self) -> bool {
        self.faded
    }
    /// One 60 Hz tick; `true` once, when the glow fades (its facets are
    /// lost).
    pub fn tick(&mut self) -> bool {
        if self.left == 0 {
            return false;
        }
        self.left -= 1;
        if self.left == 0 {
            self.lit = 0;
            self.faded = true;
            return true;
        }
        false
    }
}

/// What touching a Seed Afterglow does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Touched {
    /// A facet appears (how many are lit now); the first sets the glow.
    Lit(u32),
    /// The ninth: play [`MARKED`]; the Mark of Seed key item is given.
    Marked,
    /// The glow faded: nothing until the area is left.
    Faded,
    /// Nothing happens (not the line's time, already lit, or the Mark
    /// held).
    Shimmers,
}

pub const RECORD_SIZE: usize = 16;
const MAGIC: &[u8; 4] = b"ACP2";
/// The first layout (missions 1-4, six key items), still read.
const MAGIC_V1: &[u8; 4] = b"ACP1";
/// The record's flags: the Seed Mandragoras defeated.
const MANDRAGORAS_DEFEATED: u8 = 1;

/// The line's progress: the current mission (LandSandBoat's id), the
/// line's key items held (bits in [`KEY_ITEMS`] order) and whether
/// Gatherer of Light (II)'s Seed Mandragoras have fallen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Record {
    mission: u8,
    keys: u8,
    flags: u8,
}

impl Record {
    pub fn is_default(self) -> bool {
        self == Self::default()
    }
    /// Every key item held (tests of the held list).
    #[cfg(test)]
    pub(crate) fn with_every_key() -> Self {
        Self {
            keys: !0,
            ..Self::default()
        }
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
    /// Whether the Seed Mandragoras have fallen (Gatherer of Light (II)).
    pub fn mandragoras_defeated(self) -> bool {
        self.flags & MANDRAGORAS_DEFEATED != 0
    }
    /// Arriving in `zone` from the area `from` (when known) at main level
    /// `level`: the scene that plays and the mission it completes. Lower
    /// Jeuno (the first mission) and Fei'Yin (Those Who Lurk in Shadows
    /// (I)) from anywhere; the Hall of the Gods from Ro'Maeve; Lower
    /// Delkfutt's Tower from Qufim Island.
    pub fn arrive(&mut self, zone: u16, from: Option<u16>, level: u8) -> Option<((u16, u16), u8)> {
        let (event, next) = match (self.mission, zone) {
            (A_CRYSTALLINE_PROPHECY, LOWER_JEUNO) if level >= LEVEL => (PROPHECY, THE_ECHO_AWAKENS),
            (THOSE_WHO_LURK_I, FEIYIN) => (LURKERS, THOSE_WHO_LURK_II),
            (REMEMBER_ME, HALL_OF_THE_GODS) if from == Some(RO_MAEVE) => {
                (DREAMS, BORN_OF_HER_NIGHTMARES)
            }
            (BORN_OF_HER_NIGHTMARES, LOWER_DELKFUTTS_TOWER) if from == Some(QUFIM_ISLAND) => {
                (NIGHTMARES, BANISHING_THE_ECHO)
            }
            _ => return None,
        };
        let done = self.mission;
        self.mission = next;
        Some((event, done))
    }
    /// Examining the ??? (or the Burning Circle) `id` of `zone` (`items`:
    /// whether the three Seedspall items are held; the caller takes them
    /// on The Echo Awakens' completion).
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
                GATHERER_OF_LIGHT_II if self.mandragoras_defeated() => {
                    self.flags &= !MANDRAGORAS_DEFEATED;
                    self.mission = THOSE_WHO_LURK_I;
                    Examined::Completed {
                        event: CONFRONTED,
                        mission: GATHERER_OF_LIGHT_II,
                    }
                }
                GATHERER_OF_LIGHT_II => Examined::Confronts,
                _ => Examined::Nothing,
            };
        }
        if zone == QUBIA_ARENA && id == BURNING_CIRCLE {
            return match self.mission {
                THOSE_WHO_LURK_II if self.has_key(MARK_OF_SEED) => {
                    self.mission = THOSE_WHO_LURK_III;
                    Examined::Completed {
                        event: CIRCLE,
                        mission: THOSE_WHO_LURK_II,
                    }
                }
                THOSE_WHO_LURK_III if self.has_key(MARK_OF_SEED) => Examined::Enters,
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
    /// Entering the Seed battlefield spends the Mark of Seed. `false` when
    /// it cannot be entered.
    pub fn enter(&mut self) -> bool {
        if self.mission != THOSE_WHO_LURK_III || !self.has_key(MARK_OF_SEED) {
            return false;
        }
        self.set_key(MARK_OF_SEED, false);
        true
    }
    /// A fight against `foe` won: the Seed Mandragoras' defeat is kept (the
    /// ??? then completes the mission); the battlefield completes Those Who
    /// Lurk in Shadows (III) (returned).
    pub fn won(&mut self, foe: Foe) -> Option<u8> {
        match (foe, self.mission) {
            (Foe::Mandragoras, GATHERER_OF_LIGHT_II) => {
                self.flags |= MANDRAGORAS_DEFEATED;
                None
            }
            (Foe::Beastmen, THOSE_WHO_LURK_III) => {
                self.mission = REMEMBER_ME;
                Some(THOSE_WHO_LURK_III)
            }
            _ => None,
        }
    }
    /// Whether a fight against `foe` is still wanted.
    pub fn wants_fight(self, foe: Foe) -> bool {
        match foe {
            Foe::Mandragoras => {
                self.mission == GATHERER_OF_LIGHT_II && !self.mandragoras_defeated()
            }
            Foe::Beastmen => self.mission == THOSE_WHO_LURK_III,
        }
    }
    /// Touching Seed Afterglow `id` with the session's `glow`.
    pub fn touch(&mut self, glow: &mut Glow, id: u32) -> Touched {
        let Some(index) = afterglow(id) else {
            return Touched::Shimmers;
        };
        if !(THOSE_WHO_LURK_II..=THOSE_WHO_LURK_III).contains(&self.mission)
            || self.has_key(MARK_OF_SEED)
        {
            return Touched::Shimmers;
        }
        if glow.faded {
            return Touched::Faded;
        }
        if glow.lit >> index & 1 == 1 {
            return Touched::Shimmers;
        }
        glow.lit |= 1 << index;
        if glow.left == 0 {
            glow.left = GLOW_MINUTES * MINUTE;
        }
        if glow.lit() as usize == AFTERGLOWS.len() {
            *glow = Glow::default();
            self.set_key(MARK_OF_SEED, true);
            return Touched::Marked;
        }
        Touched::Lit(glow.lit())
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
        let mark = self.has_key(MARK_OF_SEED);
        if self.mission > LAST
            || u32::from(self.keys) >> KEY_ITEMS.len() != 0
            || self.flags & !MANDRAGORAS_DEFEATED != 0
            || (self.mandragoras_defeated() && self.mission != GATHERER_OF_LIGHT_II)
            || (mark && !(THOSE_WHO_LURK_II..=THOSE_WHO_LURK_III).contains(&self.mission))
        {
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
        b[14] = self.flags;
        b
    }
    /// The record's bytes; a record of the first layout (`ACP1`: missions
    /// 1 to 4, six key items, no flags) reads as the same progress.
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        let b: &[u8; RECORD_SIZE] = b
            .try_into()
            .map_err(|_| "Invalid Crystalline Prophecy record extent")?;
        let rules = u64::from_le_bytes(b[4..12].try_into().unwrap());
        let r = Self {
            mission: b[12],
            keys: b[13],
            flags: b[14],
        };
        if &b[..4] == MAGIC && rules == identity() && b[15] == 0 {
            r.validate()?;
            return Ok(r);
        }
        if &b[..4] == MAGIC_V1
            && rules == identity_v1()
            && b[14..] == [0, 0]
            && r.mission <= GATHERER_OF_LIGHT_II
            && r.keys >> 6 == 0
        {
            r.validate()?;
            return Ok(r);
        }
        Err("Invalid Crystalline Prophecy record rules/header".into())
    }
    /// The journal's page (F4): the current mission, what it asks for and
    /// the line's key items held.
    pub fn page(self) -> (String, String) {
        let name = MISSIONS[usize::from(self.mission)];
        let ask = match self.mission {
            A_CRYSTALLINE_PROPHECY => "Arrive in Lower Jeuno at main level 10 or above.",
            THE_ECHO_AWAKENS => {
                "Examine the ??? on Qufim Island holding a Seedspall Lux, a \
                Seedspall Luna and a Seedspall Astrum (the Orcs of Jugner Forest, the Quadav of \
                Pashhow Marshlands and the Yagudo of Meriphataud Mountains carry them)."
            }
            GATHERER_OF_LIGHT_I => {
                "Bring the Seedspall Roseum, Caerulum and Viridis to the ??? \
                on Qufim Island. The Goblins of Batallia Downs, Rolanberry Fields and Sauromugue \
                Champaign carry what lures their field's Goblin to its ???."
            }
            GATHERER_OF_LIGHT_II if self.mandragoras_defeated() => {
                "The Seed Mandragoras have fallen. Examine the ??? on Qufim Island again."
            }
            GATHERER_OF_LIGHT_II => {
                "Examine the ??? on Qufim Island and defeat the five Seed \
                Mandragoras it calls within 30 minutes."
            }
            THOSE_WHO_LURK_I => "Go to the Ruins of Fei'Yin.",
            THOSE_WHO_LURK_II if self.has_key(MARK_OF_SEED) => {
                "Take the Mark of Seed to the Burning Circle of Qu'Bia Arena."
            }
            THOSE_WHO_LURK_II => {
                "Touch the nine Seed Afterglows of Fei'Yin within 30 minutes \
                of the first to complete the Mark of Seed."
            }
            THOSE_WHO_LURK_III if self.has_key(MARK_OF_SEED) => {
                "Enter the Burning Circle of \
                Qu'Bia Arena (the Mark of Seed is spent) and defeat the four Seed beastmen within \
                30 minutes."
            }
            THOSE_WHO_LURK_III => {
                "The Mark of Seed is spent. Touch the nine Seed Afterglows of \
                Fei'Yin again for a new one, then return to Qu'Bia Arena's Burning Circle."
            }
            REMEMBER_ME => "Enter the Hall of the Gods from Ro'Maeve.",
            BORN_OF_HER_NIGHTMARES => "Enter Lower Delkfutt's Tower from Qufim Island.",
            _ => {
                "Not yet served: the line's later missions have no steps in this engine's \
                reference."
            }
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

/// The record's rules: its layout, its missions, its key items and flags.
pub fn identity() -> u64 {
    crate::area::fingerprint(
        b"acp-v2:mission-lsb-id:last9:keys-bits:1085,1086,1087,1088,1089,1090,1091:flags:seed-mandragoras",
    )
}

/// The first layout's rules (records magic `ACP1`, which still decode).
pub fn identity_v1() -> u64 {
    crate::area::fingerprint(b"acp-v1:mission-lsb-id:last3:keys-bits:1085,1086,1087,1088,1089,1090")
}

/// The line's battle-log line for a completed mission.
pub fn completed_line(mission: u8) -> &'static str {
    match mission {
        A_CRYSTALLINE_PROPHECY => "A Crystalline Prophecy: mission complete (F4).",
        THE_ECHO_AWAKENS => "A Crystalline Prophecy: The Echo Awakens complete (F4).",
        GATHERER_OF_LIGHT_I => "A Crystalline Prophecy: Gatherer of Light (I) complete (F4).",
        GATHERER_OF_LIGHT_II => "A Crystalline Prophecy: Gatherer of Light (II) complete (F4).",
        THOSE_WHO_LURK_I => "A Crystalline Prophecy: Those Who Lurk in Shadows (I) complete (F4).",
        THOSE_WHO_LURK_II => {
            "A Crystalline Prophecy: Those Who Lurk in Shadows (II) complete (F4)."
        }
        THOSE_WHO_LURK_III => {
            "A Crystalline Prophecy: Those Who Lurk in Shadows (III) complete (F4)."
        }
        REMEMBER_ME => "A Crystalline Prophecy: Remember Me in Your Dreams complete (F4).",
        _ => "A Crystalline Prophecy: Born of Her Nightmares complete (F4).",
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
        SEEDSPALL_VIRIDIS => "Obtained key item: Seedspall Viridis.",
        _ => "Obtained key item: Mark of Seed.",
    }
}

/// Engine text (ENGINE-AUTHORED; not the original's messages).
pub mod text {
    pub const MANDRAGORAS: &str = "Seed Mandragoras spring up around the ???!";
    pub const MANDRAGORAS_WON: &str =
        "The last Seed Mandragora withers away. Examine the ??? once more.";
    pub const MANDRAGORAS_LOST: &str = "The Seed Mandragoras sink back into the ground.";
    pub const ENTERED: &str = "The Mark of Seed is spent. Those Who Lurk in Shadows (III): \
        defeat the four Seed beastmen within 30 minutes (level cap 99, not enforced).";
    pub const BEASTMEN_LOST: &str = "The Seed beastmen fade away. The battlefield is lost.";
    pub const BUSY: &str = "This cannot be done now.";
    pub const NO_FLOOR: &str = "The battlefield cannot be fought here; the Mark of Seed is kept.";
    pub const FACET: &str =
        "One facet of a seed-shaped emblem appears on the back of your hand and begins to glow.";
    pub const FACETS: &str = "The emblem on your hand glows with greater intensity.";
    pub const FADED: &str = "The Mark of Seed has faded away.";
    pub const FADING: &str =
        "You reach for the light, but nothing happens. Leave and return to try again.";
}

/// Every owned event of the line (zone, event, parameters), for the census.
pub fn scenes() -> Vec<(u16, u16, [i32; 8])> {
    [
        PROPHECY,
        ECHO_AWAKENS,
        GATHERER,
        CONFRONTED,
        LURKERS,
        MARKED,
        CIRCLE,
        DREAMS,
        NIGHTMARES,
    ]
    .into_iter()
    .map(|(z, e)| (z, e, [0; 8]))
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The line as far as it goes: arrival, the items, the lures, the
    /// Goblins and the Seedspalls, the Seed Mandragoras, Fei'Yin, the
    /// Afterglows, the Burning Circle and its battlefield, the Hall of the
    /// Gods and Lower Delkfutt's Tower; then it waits at Banishing the Echo.
    #[test]
    fn the_line_runs_to_banishing_the_echo() {
        let mut r = Record::default();
        assert!(r.is_default());
        // Below level 10, or elsewhere, nothing.
        assert_eq!(r.arrive(LOWER_JEUNO, None, 9), None);
        assert_eq!(r.arrive(QUFIM_ISLAND, None, 50), None);
        assert_eq!(r.arrive(FEIYIN, None, 50), None);
        assert_eq!(
            r.arrive(LOWER_JEUNO, None, 10),
            Some((PROPHECY, A_CRYSTALLINE_PROPHECY))
        );
        assert_eq!(r.mission(), THE_ECHO_AWAKENS);
        // Plays once.
        assert_eq!(r.arrive(LOWER_JEUNO, None, 10), None);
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
        assert_eq!(r.mission(), GATHERER_OF_LIGHT_II);

        // Gatherer of Light (II): the ??? calls the Seed Mandragoras until
        // they have fallen, then plays 34.
        assert!(r.page().1.contains("Gatherer of Light (II)"));
        assert!(r.wants_fight(Foe::Mandragoras));
        assert_eq!(r.examine(QUFIM_ISLAND, QUFIM_QM, true), Examined::Confronts);
        assert_eq!(r.examine(QUFIM_ISLAND, QUFIM_QM, true), Examined::Confronts);
        // The battlefield's win means nothing here.
        assert_eq!(r.won(Foe::Beastmen), None);
        assert_eq!(r.won(Foe::Mandragoras), None);
        assert!(r.mandragoras_defeated());
        assert!(!r.wants_fight(Foe::Mandragoras));
        assert_eq!(Record::decode(&r.encode()), Ok(r));
        assert_eq!(
            r.examine(QUFIM_ISLAND, QUFIM_QM, false),
            Examined::Completed {
                event: CONFRONTED,
                mission: GATHERER_OF_LIGHT_II
            }
        );
        assert!(!r.mandragoras_defeated());
        assert_eq!(r.mission(), THOSE_WHO_LURK_I);
        assert_eq!(r.examine(QUFIM_ISLAND, QUFIM_QM, true), Examined::Nothing);

        // Those Who Lurk in Shadows (I): Fei'Yin, from anywhere.
        assert_eq!(r.arrive(QUBIA_ARENA, None, 50), None);
        assert_eq!(
            r.arrive(FEIYIN, Some(QUFIM_ISLAND), 50),
            Some((LURKERS, THOSE_WHO_LURK_I))
        );
        assert_eq!(r.mission(), THOSE_WHO_LURK_II);
        assert_eq!(r.arrive(FEIYIN, None, 50), None);

        // (II): the Burning Circle waits for the Mark; the nine Afterglows
        // give it.
        assert_eq!(
            r.examine(QUBIA_ARENA, BURNING_CIRCLE, false),
            Examined::Nothing
        );
        let mut glow = Glow::default();
        for (i, (id, _)) in AFTERGLOWS.iter().enumerate().take(8) {
            assert_eq!(r.touch(&mut glow, *id), Touched::Lit(i as u32 + 1));
            // Touched again: nothing more.
            assert_eq!(r.touch(&mut glow, *id), Touched::Shimmers);
        }
        assert!(glow.glowing());
        assert_eq!(r.touch(&mut glow, AFTERGLOWS[8].0), Touched::Marked);
        assert_eq!(glow, Glow::default());
        assert!(r.has_key(MARK_OF_SEED));
        assert_eq!(r.touch(&mut glow, AFTERGLOWS[0].0), Touched::Shimmers);
        assert_eq!(
            r.examine(QUBIA_ARENA, BURNING_CIRCLE, false),
            Examined::Completed {
                event: CIRCLE,
                mission: THOSE_WHO_LURK_II
            }
        );
        assert_eq!(r.mission(), THOSE_WHO_LURK_III);

        // (III): the battlefield spends the Mark; a loss needs a new one.
        assert_eq!(
            r.examine(QUBIA_ARENA, BURNING_CIRCLE, false),
            Examined::Enters
        );
        assert!(r.enter());
        assert!(!r.has_key(MARK_OF_SEED));
        assert!(!r.enter());
        assert_eq!(
            r.examine(QUBIA_ARENA, BURNING_CIRCLE, false),
            Examined::Nothing
        );
        assert!(r.page().1.contains("Afterglows"));
        for (id, _) in AFTERGLOWS {
            r.touch(&mut glow, id);
        }
        assert!(r.has_key(MARK_OF_SEED));
        assert_eq!(
            r.examine(QUBIA_ARENA, BURNING_CIRCLE, false),
            Examined::Enters
        );
        assert!(r.enter());
        assert_eq!(r.won(Foe::Mandragoras), None);
        assert_eq!(r.won(Foe::Beastmen), Some(THOSE_WHO_LURK_III));
        assert_eq!(r.mission(), REMEMBER_ME);
        assert!(!r.wants_fight(Foe::Beastmen));

        // Remember Me in Your Dreams: the Hall of the Gods from Ro'Maeve.
        assert_eq!(r.arrive(HALL_OF_THE_GODS, None, 50), None);
        assert_eq!(r.arrive(HALL_OF_THE_GODS, Some(QUFIM_ISLAND), 50), None);
        assert_eq!(
            r.arrive(HALL_OF_THE_GODS, Some(RO_MAEVE), 50),
            Some((DREAMS, REMEMBER_ME))
        );
        // Born of Her Nightmares: Lower Delkfutt's Tower from Qufim Island.
        assert_eq!(r.arrive(LOWER_DELKFUTTS_TOWER, None, 50), None);
        assert_eq!(
            r.arrive(LOWER_DELKFUTTS_TOWER, Some(QUFIM_ISLAND), 50),
            Some((NIGHTMARES, BORN_OF_HER_NIGHTMARES))
        );
        assert_eq!(r.mission(), LAST);
        // It waits there.
        for zone in ZONES {
            assert_eq!(r.arrive(*zone, Some(QUFIM_ISLAND), 99), None);
            assert_eq!(r.arrive(*zone, Some(RO_MAEVE), 99), None);
        }
        assert_eq!(r.examine(QUFIM_ISLAND, QUFIM_QM, true), Examined::Nothing);
        assert!(r.page().1.contains("Banishing the Echo"));
        assert_eq!(Record::decode(&r.encode()), Ok(r));
    }

    /// The Mark of Seed's glow lasts 30 minutes from the first Afterglow;
    /// when it fades the facets are lost and nothing answers until the
    /// area is left (a new glow).
    #[test]
    fn the_afterglows_fade_after_thirty_minutes() {
        let mut r = Record {
            mission: THOSE_WHO_LURK_II,
            ..Default::default()
        };
        let mut glow = Glow::default();
        assert_eq!(r.touch(&mut glow, AFTERGLOWS[0].0), Touched::Lit(1));
        for _ in 1..GLOW_MINUTES * MINUTE {
            assert!(!glow.tick());
        }
        assert_eq!(r.touch(&mut glow, AFTERGLOWS[1].0), Touched::Lit(2));
        assert!(glow.tick());
        assert!(glow.faded() && !glow.glowing() && glow.lit() == 0);
        assert!(!glow.tick());
        assert_eq!(r.touch(&mut glow, AFTERGLOWS[2].0), Touched::Faded);
        // Not a Seed Afterglow, or before the mission: nothing.
        let mut fresh = Glow::default();
        assert_eq!(r.touch(&mut fresh, QUFIM_QM), Touched::Shimmers);
        let mut early = Record::default();
        assert_eq!(early.touch(&mut fresh, AFTERGLOWS[0].0), Touched::Shimmers);
        assert_eq!(fresh, Glow::default());
        // A new area: a new glow.
        assert_eq!(r.touch(&mut fresh, AFTERGLOWS[2].0), Touched::Lit(1));
    }

    #[test]
    fn a_fight_is_won_by_every_defeat_and_lost_by_the_clock() {
        let mut f = Fight::new(Foe::Mandragoras);
        assert!(MANDRAGORAS.iter().all(|m| f.up(*m)));
        assert!(!f.up(SEED_BEASTMEN[0]));
        assert!(!f.defeat(SEED_BEASTMEN[0]));
        for m in &MANDRAGORAS[..4] {
            assert!(f.defeat(*m));
            assert!(!f.defeat(*m));
            assert!(!f.won);
        }
        assert!(f.defeat(MANDRAGORAS[4]));
        assert!(f.won && f.ended && f.defeats() == 5);
        assert!(!f.tick());
        let mut b = Fight::new(Foe::Beastmen);
        for _ in 1..FIGHT_MINUTES * MINUTE {
            assert!(!b.tick());
        }
        assert_eq!(b.remaining(), 1);
        assert!(b.tick());
        assert!(b.ended && !b.won);
        assert!(!b.up(SEED_BEASTMEN[0]));
        assert_eq!(Foe::of(SEED_BEASTMEN[3]), Some(Foe::Beastmen));
        assert_eq!(Foe::of(MANDRAGORAS[0]), Some(Foe::Mandragoras));
        assert_eq!(Foe::of(QUFIM_QM), None);
    }

    #[test]
    fn the_record_round_trips_and_refuses_what_it_does_not_know() {
        let mut r = Record::default();
        r.arrive(LOWER_JEUNO, None, 30);
        r.goblin(BATALLIA_DOWNS, "Goblin Smithy", 0);
        let b = r.encode();
        assert_eq!(&b[..4], b"ACP2");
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
        // The Mark of Seed only on its missions; the Mandragoras' flag only
        // on theirs.
        let mut mark = b;
        mark[13] |= 1 << 6;
        assert!(Record::decode(&mark).is_err());
        mark[12] = THOSE_WHO_LURK_III;
        assert!(Record::decode(&mark).is_ok());
        let mut flag = b;
        flag[14] = 1;
        assert!(Record::decode(&flag).is_err());
        flag[12] = GATHERER_OF_LIGHT_II;
        assert!(Record::decode(&flag).is_ok());
        assert!(Record::decode(&b[..RECORD_SIZE - 1]).is_err());
        // The identity is the rules': it changes only with them.
        assert_eq!(identity(), identity());
        assert_ne!(identity(), identity_v1());
    }

    /// A record of the first layout (written before the line went past
    /// Gatherer of Light (II)) reads as the same progress, and is written
    /// back in the new one.
    #[test]
    fn a_first_layout_record_still_reads() {
        let old = |mission: u8, keys: u8| {
            let mut b = [0u8; RECORD_SIZE];
            b[..4].copy_from_slice(b"ACP1");
            b[4..12].copy_from_slice(&identity_v1().to_le_bytes());
            b[12] = mission;
            b[13] = keys;
            b
        };
        let r = Record::decode(&old(GATHERER_OF_LIGHT_II, 0b111)).unwrap();
        assert_eq!(r.mission(), GATHERER_OF_LIGHT_II);
        assert_eq!(r.keys().count(), 3);
        assert!(!r.mandragoras_defeated());
        assert_eq!(&r.encode()[..4], b"ACP2");
        assert_eq!(Record::decode(&r.encode()), Ok(r));
        assert_eq!(
            Record::decode(&old(THE_ECHO_AWAKENS, 1)).unwrap().mission(),
            THE_ECHO_AWAKENS
        );
        // The first layout knew neither the later missions, nor the Mark,
        // nor the flags, nor the new rules.
        assert!(Record::decode(&old(THOSE_WHO_LURK_I, 0)).is_err());
        assert!(Record::decode(&old(GATHERER_OF_LIGHT_II, 1 << 6)).is_err());
        let mut flagged = old(GATHERER_OF_LIGHT_II, 0);
        flagged[14] = 1;
        assert!(Record::decode(&flagged).is_err());
        let mut mixed = old(GATHERER_OF_LIGHT_II, 0);
        mixed[4..12].copy_from_slice(&identity().to_le_bytes());
        assert!(Record::decode(&mixed).is_err());
    }

    #[test]
    fn every_event_plays_in_a_baked_zone_once_per_step() {
        let scenes = scenes();
        assert_eq!(scenes.len(), 9);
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
        assert!(actor(QUBIA_ARENA, BURNING_CIRCLE));
        assert!(!actor(FEIYIN, BURNING_CIRCLE));
        assert!(AFTERGLOWS.iter().all(|(id, _)| actor(FEIYIN, *id)));
        // The fights' monsters are quest monsters of their mission and zone:
        // the Mandragoras notorious, the beastmen ordinary (their pools).
        for (foe, mission, troop) in [
            (Foe::Mandragoras, GATHERER_OF_LIGHT_II, false),
            (Foe::Beastmen, THOSE_WHO_LURK_III, true),
        ] {
            for id in foe.ids() {
                let s = crate::quest_spawns::spawn(*id).unwrap();
                assert_eq!(s.zone, foe.zone());
                assert_eq!(s.caller, crate::quest_spawns::Caller::Crystalline(mission));
                assert_eq!(s.troop, troop);
                assert!((2352..=2356).contains(&s.model));
            }
        }
        // The battlefield is fought where the orb fights of the arena are.
        assert!(crate::bcnm::table()
            .iter()
            .any(|f| f.zone == QUBIA_ARENA && f.circle == BURNING_CIRCLE));
    }
}
