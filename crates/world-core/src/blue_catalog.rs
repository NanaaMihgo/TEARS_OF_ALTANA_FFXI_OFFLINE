//! Blue Magic candidate dictionary (`docs/BLUE_MAGE_CENSUS.md`): the 107
//! retained rows at BLU level 75 or below. Pure data plus validation; no
//! admission. Blue Mage stays gated. Levels, names, set points, MP, elements,
//! target masks, casting and recast are retained native metadata leads, not
//! certified pre-2010 values; the physical flag follows BG-Wiki's type column.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BlueSpell {
    pub native: u16,
    pub level: u8,
    pub name: &'static str,
    /// Set points the spell costs.
    pub points: u8,
    pub mp: u16,
    /// Resource element index (0..=7, or 15 for none).
    pub element: u8,
    /// Resource target mask.
    pub targets: u8,
    /// Retained resource casting time (quarter seconds) and recast (seconds):
    /// modern leads used as authored quotes, not certified pre-2010 values.
    pub casting_quarters: u8,
    pub recast: u16,
    /// A physical spell (slashing/blunt/piercing/H2H/ranged type).
    pub physical: bool,
    /// An elemental damage spell with a live nuke consumer (authored list;
    /// secondary riders are not yet consumed).
    pub magical: bool,
    /// A self-healing spell with a live consumer (authored list).
    pub healing: bool,
}
impl BlueSpell {
    /// A self-buff with a live consumer.
    pub fn buff(&self) -> Option<crate::blue_set::Buff> {
        crate::blue_set::Buff::for_spell(self.name)
    }
}
pub const BLUE_MAGIC: [BlueSpell; 107] = [
    BlueSpell {
        native: 524,
        level: 1,
        name: "Sandspin",
        points: 2,
        mp: 10,
        element: 3,
        targets: 32,
        casting_quarters: 6,
        recast: 9,
        physical: false,

        magical: true,

        healing: false,
    },
    BlueSpell {
        native: 549,
        level: 1,
        name: "Pollen",
        points: 1,
        mp: 8,
        element: 15,
        targets: 1,
        casting_quarters: 8,
        recast: 5,
        physical: false,

        magical: false,

        healing: true,
    },
    BlueSpell {
        native: 577,
        level: 1,
        name: "Foot Kick",
        points: 2,
        mp: 5,
        element: 15,
        targets: 32,
        casting_quarters: 2,
        recast: 6,
        physical: true,

        magical: false,

        healing: false,
    },
    BlueSpell {
        native: 551,
        level: 4,
        name: "Power Attack",
        points: 1,
        mp: 5,
        element: 15,
        targets: 32,
        casting_quarters: 2,
        recast: 7,
        physical: true,

        magical: false,

        healing: false,
    },
    BlueSpell {
        native: 597,
        level: 4,
        name: "Sprout Smack",
        points: 2,
        mp: 6,
        element: 15,
        targets: 32,
        casting_quarters: 2,
        recast: 7,
        physical: true,

        magical: false,

        healing: false,
    },
    BlueSpell {
        native: 603,
        level: 4,
        name: "Wild Oats",
        points: 3,
        mp: 9,
        element: 15,
        targets: 32,
        casting_quarters: 2,
        recast: 7,
        physical: true,

        magical: false,

        healing: false,
    },
    BlueSpell {
        native: 517,
        level: 8,
        name: "Metallic Body",
        points: 1,
        mp: 19,
        element: 15,
        targets: 1,
        casting_quarters: 10,
        recast: 60,
        physical: false,

        magical: false,

        healing: false,
    },
    BlueSpell {
        native: 547,
        level: 8,
        name: "Cocoon",
        points: 1,
        mp: 10,
        element: 15,
        targets: 1,
        casting_quarters: 7,
        recast: 60,
        physical: false,

        magical: false,

        healing: false,
    },
    BlueSpell {
        native: 599,
        level: 8,
        name: "Queasyshroom",
        points: 2,
        mp: 20,
        element: 15,
        targets: 32,
        casting_quarters: 8,
        recast: 15,
        physical: true,

        magical: false,

        healing: false,
    },
    BlueSpell {
        native: 620,
        level: 12,
        name: "Battle Dance",
        points: 3,
        mp: 12,
        element: 15,
        targets: 32,
        casting_quarters: 4,
        recast: 10,
        physical: true,

        magical: false,

        healing: false,
    },
    BlueSpell {
        native: 623,
        level: 12,
        name: "Head Butt",
        points: 3,
        mp: 12,
        element: 15,
        targets: 32,
        casting_quarters: 2,
        recast: 10,
        physical: true,

        magical: false,

        healing: false,
    },
    BlueSpell {
        native: 638,
        level: 12,
        name: "Feather Storm",
        points: 3,
        mp: 12,
        element: 15,
        targets: 32,
        casting_quarters: 2,
        recast: 10,
        physical: true,

        magical: false,

        healing: false,
    },
    BlueSpell {
        native: 567,
        level: 16,
        name: "Helldive",
        points: 2,
        mp: 16,
        element: 15,
        targets: 32,
        casting_quarters: 2,
        recast: 11,
        physical: true,

        magical: false,

        healing: false,
    },
    BlueSpell {
        native: 581,
        level: 16,
        name: "Healing Breeze",
        points: 4,
        mp: 55,
        element: 15,
        targets: 1,
        casting_quarters: 18,
        recast: 15,
        physical: false,

        magical: false,

        healing: true,
    },
    BlueSpell {
        native: 584,
        level: 16,
        name: "Sheep Song",
        points: 2,
        mp: 22,
        element: 6,
        targets: 32,
        casting_quarters: 12,
        recast: 60,
        physical: false,

        magical: false,

        healing: false,
    },
    BlueSpell {
        native: 529,
        level: 18,
        name: "Bludgeon",
        points: 2,
        mp: 16,
        element: 15,
        targets: 32,
        casting_quarters: 2,
        recast: 11,
        physical: true,

        magical: false,

        healing: false,
    },
    BlueSpell {
        native: 544,
        level: 18,
        name: "Cursed Sphere",
        points: 2,
        mp: 36,
        element: 5,
        targets: 32,
        casting_quarters: 12,
        recast: 19,
        physical: false,

        magical: true,

        healing: false,
    },
    BlueSpell {
        native: 618,
        level: 18,
        name: "Blastbomb",
        points: 2,
        mp: 36,
        element: 0,
        targets: 32,
        casting_quarters: 9,
        recast: 15,
        physical: false,

        magical: true,

        healing: false,
    },
    BlueSpell {
        native: 570,
        level: 20,
        name: "Blood Drain",
        points: 2,
        mp: 10,
        element: 7,
        targets: 32,
        casting_quarters: 16,
        recast: 26,
        physical: false,

        magical: false,

        healing: false,
    },
    BlueSpell {
        native: 587,
        level: 20,
        name: "Claw Cyclone",
        points: 2,
        mp: 24,
        element: 15,
        targets: 32,
        casting_quarters: 4,
        recast: 19,
        physical: true,

        magical: false,

        healing: false,
    },
    BlueSpell {
        native: 536,
        level: 22,
        name: "Poison Breath",
        points: 1,
        mp: 22,
        element: 5,
        targets: 32,
        casting_quarters: 12,
        recast: 19,
        physical: false,

        magical: true,

        healing: false,
    },
    BlueSpell {
        native: 598,
        level: 24,
        name: "Soporific",
        points: 4,
        mp: 38,
        element: 7,
        targets: 32,
        casting_quarters: 12,
        recast: 26,
        physical: false,

        magical: false,

        healing: false,
    },
    BlueSpell {
        native: 519,
        level: 26,
        name: "Screwdriver",
        points: 3,
        mp: 21,
        element: 15,
        targets: 32,
        casting_quarters: 2,
        recast: 14,
        physical: true,

        magical: false,

        healing: false,
    },
    BlueSpell {
        native: 626,
        level: 28,
        name: "Bomb Toss",
        points: 3,
        mp: 42,
        element: 0,
        targets: 32,
        casting_quarters: 15,
        recast: 24,
        physical: false,

        magical: true,

        healing: false,
    },
    BlueSpell {
        native: 578,
        level: 30,
        name: "Wild Carrot",
        points: 3,
        mp: 37,
        element: 15,
        targets: 5,
        casting_quarters: 10,
        recast: 6,
        physical: false,

        magical: false,

        healing: true,
    },
    BlueSpell {
        native: 622,
        level: 30,
        name: "Grand Slam",
        points: 2,
        mp: 24,
        element: 15,
        targets: 32,
        casting_quarters: 4,
        recast: 14,
        physical: true,

        magical: false,

        healing: false,
    },
    BlueSpell {
        native: 572,
        level: 32,
        name: "Sound Blast",
        points: 1,
        mp: 25,
        element: 0,
        targets: 32,
        casting_quarters: 16,
        recast: 30,
        physical: false,

        magical: false,

        healing: false,
    },
    BlueSpell {
        native: 582,
        level: 32,
        name: "Chaotic Eye",
        points: 2,
        mp: 13,
        element: 2,
        targets: 32,
        casting_quarters: 12,
        recast: 10,
        physical: false,

        magical: false,

        healing: false,
    },
    BlueSpell {
        native: 522,
        level: 34,
        name: "Death Ray",
        points: 2,
        mp: 49,
        element: 7,
        targets: 32,
        casting_quarters: 18,
        recast: 29,
        physical: false,

        magical: true,

        healing: false,
    },
    BlueSpell {
        native: 527,
        level: 34,
        name: "Smite of Rage",
        points: 3,
        mp: 28,
        element: 15,
        targets: 32,
        casting_quarters: 2,
        recast: 13,
        physical: true,

        magical: false,

        healing: false,
    },
    BlueSpell {
        native: 542,
        level: 36,
        name: "Digest",
        points: 2,
        mp: 20,
        element: 7,
        targets: 32,
        casting_quarters: 16,
        recast: 26,
        physical: false,

        magical: false,

        healing: false,
    },
    BlueSpell {
        native: 596,
        level: 36,
        name: "Pinecone Bomb",
        points: 2,
        mp: 48,
        element: 15,
        targets: 32,
        casting_quarters: 10,
        recast: 26,
        physical: true,

        magical: false,

        healing: false,
    },
    BlueSpell {
        native: 569,
        level: 38,
        name: "Jet Stream",
        points: 4,
        mp: 47,
        element: 15,
        targets: 32,
        casting_quarters: 2,
        recast: 23,
        physical: true,

        magical: false,

        healing: false,
    },
    BlueSpell {
        native: 592,
        level: 38,
        name: "Blank Gaze",
        points: 2,
        mp: 25,
        element: 6,
        targets: 32,
        casting_quarters: 12,
        recast: 10,
        physical: false,

        magical: false,

        healing: false,
    },
    BlueSpell {
        native: 594,
        level: 38,
        name: "Uppercut",
        points: 3,
        mp: 31,
        element: 15,
        targets: 32,
        casting_quarters: 2,
        recast: 17,
        physical: true,

        magical: false,

        healing: false,
    },
    BlueSpell {
        native: 534,
        level: 40,
        name: "Mysterious Light",
        points: 4,
        mp: 73,
        element: 2,
        targets: 32,
        casting_quarters: 15,
        recast: 24,
        physical: false,

        magical: true,

        healing: false,
    },
    BlueSpell {
        native: 539,
        level: 40,
        name: "Terror Touch",
        points: 3,
        mp: 62,
        element: 15,
        targets: 32,
        casting_quarters: 13,
        recast: 21,
        physical: true,

        magical: false,

        healing: false,
    },
    BlueSpell {
        native: 513,
        level: 42,
        name: "Venom Shell",
        points: 3,
        mp: 86,
        element: 5,
        targets: 32,
        casting_quarters: 12,
        recast: 45,
        physical: false,

        magical: false,

        healing: false,
    },
    BlueSpell {
        native: 521,
        level: 42,
        name: "MP Drainkiss",
        points: 4,
        mp: 20,
        element: 7,
        targets: 32,
        casting_quarters: 16,
        recast: 26,
        physical: false,

        magical: false,

        healing: false,
    },
    BlueSpell {
        native: 532,
        level: 44,
        name: "Blitzstrahl",
        points: 4,
        mp: 70,
        element: 4,
        targets: 32,
        casting_quarters: 18,
        recast: 29,
        physical: false,

        magical: true,

        healing: false,
    },
    BlueSpell {
        native: 537,
        level: 44,
        name: "Stinking Gas",
        points: 2,
        mp: 37,
        element: 2,
        targets: 32,
        casting_quarters: 16,
        recast: 60,
        physical: false,

        magical: false,

        healing: false,
    },
    BlueSpell {
        native: 543,
        level: 44,
        name: "Mandibular Bite",
        points: 2,
        mp: 38,
        element: 15,
        targets: 32,
        casting_quarters: 2,
        recast: 19,
        physical: true,

        magical: false,

        healing: false,
    },
    BlueSpell {
        native: 555,
        level: 46,
        name: "Magnetite Cloud",
        points: 3,
        mp: 86,
        element: 3,
        targets: 32,
        casting_quarters: 18,
        recast: 29,
        physical: false,

        magical: true,

        healing: false,
    },
    BlueSpell {
        native: 605,
        level: 46,
        name: "Geist Wall",
        points: 3,
        mp: 35,
        element: 7,
        targets: 32,
        casting_quarters: 12,
        recast: 30,
        physical: false,

        magical: false,

        healing: false,
    },
    BlueSpell {
        native: 606,
        level: 46,
        name: "Awful Eye",
        points: 2,
        mp: 32,
        element: 5,
        targets: 32,
        casting_quarters: 10,
        recast: 60,
        physical: false,

        magical: false,

        healing: false,
    },
    BlueSpell {
        native: 530,
        level: 48,
        name: "Refueling",
        points: 4,
        mp: 29,
        element: 15,
        targets: 1,
        casting_quarters: 6,
        recast: 30,
        physical: false,

        magical: false,

        healing: false,
    },
    BlueSpell {
        native: 541,
        level: 48,
        name: "Blood Saber",
        points: 2,
        mp: 25,
        element: 7,
        targets: 32,
        casting_quarters: 16,
        recast: 26,
        physical: false,

        magical: false,

        healing: false,
    },
    BlueSpell {
        native: 545,
        level: 48,
        name: "Sickle Slash",
        points: 4,
        mp: 41,
        element: 15,
        targets: 32,
        casting_quarters: 2,
        recast: 20,
        physical: true,

        magical: false,

        healing: false,
    },
    BlueSpell {
        native: 575,
        level: 48,
        name: "Jettatura",
        points: 4,
        mp: 37,
        element: 7,
        targets: 32,
        casting_quarters: 2,
        recast: 120,
        physical: false,

        magical: false,

        healing: false,
    },
    BlueSpell {
        native: 531,
        level: 50,
        name: "Ice Break",
        points: 3,
        mp: 142,
        element: 1,
        targets: 32,
        casting_quarters: 21,
        recast: 33,
        physical: false,

        magical: true,

        healing: false,
    },
    BlueSpell {
        native: 533,
        level: 50,
        name: "Self-Destruct",
        points: 3,
        mp: 100,
        element: 0,
        targets: 32,
        casting_quarters: 13,
        recast: 21,
        physical: false,

        magical: false,

        healing: false,
    },
    BlueSpell {
        native: 561,
        level: 50,
        name: "Frightful Roar",
        points: 3,
        mp: 32,
        element: 2,
        targets: 32,
        casting_quarters: 8,
        recast: 20,
        physical: false,

        magical: false,

        healing: false,
    },
    BlueSpell {
        native: 535,
        level: 52,
        name: "Cold Wave",
        points: 1,
        mp: 37,
        element: 1,
        targets: 32,
        casting_quarters: 16,
        recast: 60,
        physical: false,

        magical: false,

        healing: false,
    },
    BlueSpell {
        native: 548,
        level: 52,
        name: "Filamented Hold",
        points: 3,
        mp: 38,
        element: 3,
        targets: 32,
        casting_quarters: 8,
        recast: 20,
        physical: false,

        magical: false,

        healing: false,
    },
    BlueSpell {
        native: 563,
        level: 54,
        name: "Hecatomb Wave",
        points: 3,
        mp: 116,
        element: 2,
        targets: 32,
        casting_quarters: 21,
        recast: 33,
        physical: false,

        magical: true,

        healing: false,
    },
    BlueSpell {
        native: 565,
        level: 54,
        name: "Radiant Breath",
        points: 4,
        mp: 116,
        element: 6,
        targets: 32,
        casting_quarters: 21,
        recast: 33,
        physical: false,

        magical: true,

        healing: false,
    },
    BlueSpell {
        native: 574,
        level: 56,
        name: "Feather Barrier",
        points: 2,
        mp: 29,
        element: 15,
        targets: 1,
        casting_quarters: 8,
        recast: 120,
        physical: false,

        magical: false,

        healing: false,
    },
    BlueSpell {
        native: 593,
        level: 58,
        name: "Magic Fruit",
        points: 3,
        mp: 72,
        element: 15,
        targets: 5,
        casting_quarters: 10,
        recast: 6,
        physical: false,

        magical: false,

        healing: true,
    },
    BlueSpell {
        native: 629,
        level: 58,
        name: "Flying Hip Press",
        points: 3,
        mp: 125,
        element: 2,
        targets: 32,
        casting_quarters: 23,
        recast: 34,
        physical: false,

        magical: true,

        healing: false,
    },
    BlueSpell {
        native: 634,
        level: 58,
        name: "Light of Penance",
        points: 5,
        mp: 53,
        element: 6,
        targets: 32,
        casting_quarters: 12,
        recast: 60,
        physical: false,

        magical: false,

        healing: false,
    },
    BlueSpell {
        native: 554,
        level: 60,
        name: "Death Scissors",
        points: 5,
        mp: 51,
        element: 15,
        targets: 32,
        casting_quarters: 2,
        recast: 24,
        physical: true,

        magical: false,

        healing: false,
    },
    BlueSpell {
        native: 589,
        level: 60,
        name: "Dimensional Death",
        points: 5,
        mp: 48,
        element: 15,
        targets: 32,
        casting_quarters: 2,
        recast: 23,
        physical: true,

        magical: false,

        healing: false,
    },
    BlueSpell {
        native: 652,
        level: 60,
        name: "Spiral Spin",
        points: 3,
        mp: 39,
        element: 15,
        targets: 32,
        casting_quarters: 10,
        recast: 45,
        physical: true,

        magical: false,

        healing: false,
    },
    BlueSpell {
        native: 515,
        level: 61,
        name: "Maelstrom",
        points: 5,
        mp: 162,
        element: 5,
        targets: 32,
        casting_quarters: 24,
        recast: 39,
        physical: false,

        magical: true,

        healing: false,
    },
    BlueSpell {
        native: 557,
        level: 61,
        name: "Eyes On Me",
        points: 4,
        mp: 112,
        element: 7,
        targets: 32,
        casting_quarters: 18,
        recast: 29,
        physical: false,

        magical: true,

        healing: false,
    },
    BlueSpell {
        native: 604,
        level: 61,
        name: "Bad Breath",
        points: 5,
        mp: 212,
        element: 3,
        targets: 32,
        casting_quarters: 35,
        recast: 120,
        physical: false,

        magical: true,

        healing: false,
    },
    BlueSpell {
        native: 650,
        level: 61,
        name: "Seedspray",
        points: 2,
        mp: 61,
        element: 3,
        targets: 32,
        casting_quarters: 10,
        recast: 36,
        physical: true,

        magical: false,

        healing: false,
    },
    BlueSpell {
        native: 538,
        level: 62,
        name: "Memento Mori",
        points: 4,
        mp: 46,
        element: 15,
        targets: 1,
        casting_quarters: 14,
        recast: 120,
        physical: false,

        magical: false,

        healing: false,
    },
    BlueSpell {
        native: 564,
        level: 62,
        name: "Body Slam",
        points: 4,
        mp: 74,
        element: 15,
        targets: 32,
        casting_quarters: 4,
        recast: 27,
        physical: true,

        magical: false,

        healing: false,
    },
    BlueSpell {
        native: 595,
        level: 62,
        name: "1000 Needles",
        points: 5,
        mp: 350,
        element: 6,
        targets: 32,
        casting_quarters: 48,
        recast: 120,
        physical: false,

        magical: false,

        healing: false,
    },
    BlueSpell {
        native: 540,
        level: 63,
        name: "Spinal Cleave",
        points: 4,
        mp: 61,
        element: 15,
        targets: 32,
        casting_quarters: 2,
        recast: 28,
        physical: true,

        magical: false,

        healing: false,
    },
    BlueSpell {
        native: 560,
        level: 63,
        name: "Frenetic Rip",
        points: 3,
        mp: 61,
        element: 15,
        targets: 32,
        casting_quarters: 2,
        recast: 28,
        physical: true,

        magical: false,

        healing: false,
    },
    BlueSpell {
        native: 628,
        level: 63,
        name: "Frypan",
        points: 3,
        mp: 65,
        element: 15,
        targets: 32,
        casting_quarters: 4,
        recast: 26,
        physical: true,

        magical: false,

        healing: false,
    },
    BlueSpell {
        native: 631,
        level: 63,
        name: "Hydro Shot",
        points: 3,
        mp: 55,
        element: 15,
        targets: 32,
        casting_quarters: 2,
        recast: 26,
        physical: true,

        magical: false,

        healing: false,
    },
    BlueSpell {
        native: 573,
        level: 64,
        name: "Feather Tickle",
        points: 3,
        mp: 48,
        element: 2,
        targets: 32,
        casting_quarters: 16,
        recast: 26,
        physical: false,

        magical: false,

        healing: false,
    },
    BlueSpell {
        native: 576,
        level: 64,
        name: "Yawn",
        points: 3,
        mp: 55,
        element: 6,
        targets: 32,
        casting_quarters: 12,
        recast: 60,
        physical: false,

        magical: false,

        healing: false,
    },
    BlueSpell {
        native: 579,
        level: 64,
        name: "Voracious Trunk",
        points: 4,
        mp: 72,
        element: 2,
        targets: 32,
        casting_quarters: 40,
        recast: 120,
        physical: false,

        magical: false,

        healing: false,
    },
    BlueSpell {
        native: 610,
        level: 65,
        name: "Infrasonics",
        points: 4,
        mp: 42,
        element: 1,
        targets: 32,
        casting_quarters: 12,
        recast: 60,
        physical: false,

        magical: false,

        healing: false,
    },
    BlueSpell {
        native: 647,
        level: 65,
        name: "Zephyr Mantle",
        points: 2,
        mp: 31,
        element: 2,
        targets: 1,
        casting_quarters: 14,
        recast: 60,
        physical: false,

        magical: false,

        healing: false,
    },
    BlueSpell {
        native: 608,
        level: 66,
        name: "Frost Breath",
        points: 3,
        mp: 136,
        element: 1,
        targets: 32,
        casting_quarters: 26,
        recast: 42,
        physical: false,

        magical: true,

        healing: false,
    },
    BlueSpell {
        native: 621,
        level: 66,
        name: "Sandspray",
        points: 2,
        mp: 43,
        element: 7,
        targets: 32,
        casting_quarters: 12,
        recast: 26,
        physical: false,

        magical: false,

        healing: false,
    },
    BlueSpell {
        native: 651,
        level: 66,
        name: "Corrosive Ooze",
        points: 4,
        mp: 55,
        element: 5,
        targets: 32,
        casting_quarters: 14,
        recast: 30,
        physical: false,

        magical: true,

        healing: false,
    },
    BlueSpell {
        native: 632,
        level: 67,
        name: "Diamondhide",
        points: 3,
        mp: 99,
        element: 15,
        targets: 1,
        casting_quarters: 28,
        recast: 26,
        physical: false,

        magical: false,

        healing: false,
    },
    BlueSpell {
        native: 633,
        level: 67,
        name: "Enervation",
        points: 5,
        mp: 48,
        element: 7,
        targets: 32,
        casting_quarters: 14,
        recast: 60,
        physical: false,

        magical: false,

        healing: false,
    },
    BlueSpell {
        native: 636,
        level: 68,
        name: "Warm-Up",
        points: 4,
        mp: 59,
        element: 15,
        targets: 1,
        casting_quarters: 10,
        recast: 120,
        physical: false,

        magical: false,

        healing: false,
    },
    BlueSpell {
        native: 637,
        level: 68,
        name: "Firespit",
        points: 5,
        mp: 121,
        element: 0,
        targets: 32,
        casting_quarters: 26,
        recast: 42,
        physical: false,

        magical: true,

        healing: false,
    },
    BlueSpell {
        native: 640,
        level: 69,
        name: "Tail Slap",
        points: 4,
        mp: 77,
        element: 15,
        targets: 32,
        casting_quarters: 4,
        recast: 28,
        physical: true,

        magical: false,

        healing: false,
    },
    BlueSpell {
        native: 641,
        level: 69,
        name: "Hysteric Barrage",
        points: 5,
        mp: 61,
        element: 15,
        targets: 32,
        casting_quarters: 2,
        recast: 28,
        physical: true,

        magical: false,

        healing: false,
    },
    BlueSpell {
        native: 648,
        level: 69,
        name: "Regurgitation",
        points: 1,
        mp: 69,
        element: 5,
        targets: 32,
        casting_quarters: 12,
        recast: 24,
        physical: false,

        magical: true,

        healing: false,
    },
    BlueSpell {
        native: 642,
        level: 70,
        name: "Amplification",
        points: 3,
        mp: 48,
        element: 15,
        targets: 1,
        casting_quarters: 14,
        recast: 120,
        physical: false,

        magical: false,

        healing: false,
    },
    BlueSpell {
        native: 643,
        level: 70,
        name: "Cannonball",
        points: 3,
        mp: 66,
        element: 15,
        targets: 32,
        casting_quarters: 2,
        recast: 28,
        physical: true,

        magical: false,

        healing: false,
    },
    BlueSpell {
        native: 653,
        level: 70,
        name: "Asuran Claws",
        points: 2,
        mp: 81,
        element: 15,
        targets: 32,
        casting_quarters: 8,
        recast: 60,
        physical: true,

        magical: false,

        healing: false,
    },
    BlueSpell {
        native: 588,
        level: 71,
        name: "Lowing",
        points: 2,
        mp: 66,
        element: 0,
        targets: 32,
        casting_quarters: 28,
        recast: 120,
        physical: false,

        magical: false,

        healing: false,
    },
    BlueSpell {
        native: 591,
        level: 71,
        name: "Heat Breath",
        points: 4,
        mp: 169,
        element: 0,
        targets: 32,
        casting_quarters: 30,
        recast: 49,
        physical: false,

        magical: true,

        healing: false,
    },
    BlueSpell {
        native: 655,
        level: 71,
        name: "Triumphant Roar",
        points: 3,
        mp: 24,
        element: 0,
        targets: 1,
        casting_quarters: 2,
        recast: 26,
        physical: false,

        magical: false,

        healing: false,
    },
    BlueSpell {
        native: 611,
        level: 72,
        name: "Disseverment",
        points: 5,
        mp: 74,
        element: 15,
        targets: 32,
        casting_quarters: 2,
        recast: 32,
        physical: true,

        magical: false,

        healing: false,
    },
    BlueSpell {
        native: 614,
        level: 72,
        name: "Saline Coat",
        points: 3,
        mp: 66,
        element: 15,
        targets: 1,
        casting_quarters: 12,
        recast: 60,
        physical: false,

        magical: false,

        healing: false,
    },
    BlueSpell {
        native: 654,
        level: 72,
        name: "Sub-zero Smash",
        points: 4,
        mp: 44,
        element: 15,
        targets: 32,
        casting_quarters: 4,
        recast: 32,
        physical: true,

        magical: false,

        healing: false,
    },
    BlueSpell {
        native: 585,
        level: 73,
        name: "Ram Charge",
        points: 4,
        mp: 79,
        element: 15,
        targets: 32,
        casting_quarters: 2,
        recast: 34,
        physical: true,

        magical: false,

        healing: false,
    },
    BlueSpell {
        native: 616,
        level: 73,
        name: "Temporal Shift",
        points: 5,
        mp: 48,
        element: 4,
        targets: 32,
        casting_quarters: 2,
        recast: 120,
        physical: false,

        magical: false,

        healing: false,
    },
    BlueSpell {
        native: 644,
        level: 73,
        name: "Mind Blast",
        points: 4,
        mp: 82,
        element: 4,
        targets: 32,
        casting_quarters: 12,
        recast: 30,
        physical: false,

        magical: true,

        healing: false,
    },
    BlueSpell {
        native: 612,
        level: 74,
        name: "Actinic Burst",
        points: 4,
        mp: 24,
        element: 6,
        targets: 32,
        casting_quarters: 2,
        recast: 60,
        physical: false,

        magical: false,

        healing: false,
    },
    BlueSpell {
        native: 613,
        level: 74,
        name: "Reactor Cool",
        points: 5,
        mp: 28,
        element: 15,
        targets: 1,
        casting_quarters: 12,
        recast: 60,
        physical: false,

        magical: false,

        healing: false,
    },
    BlueSpell {
        native: 646,
        level: 74,
        name: "Magic Hammer",
        points: 4,
        mp: 40,
        element: 6,
        targets: 32,
        casting_quarters: 16,
        recast: 180,
        physical: false,

        magical: true,

        healing: false,
    },
    BlueSpell {
        native: 615,
        level: 75,
        name: "Plasma Charge",
        points: 5,
        mp: 24,
        element: 15,
        targets: 1,
        casting_quarters: 12,
        recast: 60,
        physical: false,

        magical: false,

        healing: false,
    },
    BlueSpell {
        native: 617,
        level: 75,
        name: "Vertical Cleave",
        points: 3,
        mp: 86,
        element: 15,
        targets: 32,
        casting_quarters: 2,
        recast: 37,
        physical: true,

        magical: false,

        healing: false,
    },
    BlueSpell {
        native: 645,
        level: 75,
        name: "Exuviation",
        points: 4,
        mp: 40,
        element: 0,
        targets: 1,
        casting_quarters: 12,
        recast: 60,
        physical: false,

        magical: false,

        healing: true,
    },
];

pub fn by_native(native: u16) -> Option<&'static BlueSpell> {
    BLUE_MAGIC.iter().find(|s| s.native == native)
}

/// What an area spell covers besides its target, in yalms.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Area {
    /// Round the target.
    Around(f32),
    /// In front of the caster, a cone of 45 degrees.
    Cone(f32),
}
/// The spells of [`BLUE_MAGIC`] that strike an area (LandSandBoat data).
pub const AREAS: &str = include_str!("../content/lsb/blue-areas.tsv");
fn parse_areas() -> Result<std::collections::BTreeMap<u16, Area>, String> {
    let mut lines = AREAS.lines().filter(|l| !l.starts_with('#'));
    if lines.next() != Some("native\tname\tshape\tradius") {
        return Err("Blue Magic area header".into());
    }
    let mut out = std::collections::BTreeMap::new();
    for line in lines {
        let bad = || format!("Blue Magic area row: {line}");
        let [native, name, shape, radius] =
            <[&str; 4]>::try_from(line.split('\t').collect::<Vec<_>>()).map_err(|_| bad())?;
        let native = native.parse().map_err(|_| bad())?;
        let radius: u8 = radius.parse().map_err(|_| bad())?;
        let area = match shape {
            "around" => Area::Around(radius.into()),
            "cone" => Area::Cone(radius.into()),
            _ => return Err(bad()),
        };
        if radius == 0
            || by_native(native).is_none_or(|s| s.name != name || s.healing)
            || out.insert(native, area).is_some()
        {
            return Err(bad());
        }
    }
    Ok(out)
}
/// The area `native` strikes (`None`: its target alone).
pub fn area(native: u16) -> Option<Area> {
    static T: std::sync::OnceLock<std::collections::BTreeMap<u16, Area>> =
        std::sync::OnceLock::new();
    T.get_or_init(|| parse_areas().expect("valid Blue Magic areas"))
        .get(&native)
        .copied()
}

pub fn validate_definition() -> Result<(), String> {
    parse_areas()?;
    let mut seen = std::collections::BTreeSet::new();
    for (i, s) in BLUE_MAGIC.iter().enumerate() {
        if !seen.insert(s.native)
            || s.level == 0
            || s.level > 75
            || s.points == 0
            || s.points > 8
            || !(s.element <= 7 || s.element == 15)
            || s.name.is_empty()
            || i > 0 && (BLUE_MAGIC[i - 1].level, BLUE_MAGIC[i - 1].native) >= (s.level, s.native)
        {
            return Err(format!("Invalid Blue Magic row {}", s.native));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn blue_magic_dictionary_is_the_census_and_validates() {
        validate_definition().unwrap();
        assert_eq!(BLUE_MAGIC.len(), 107);
        assert_eq!(BLUE_MAGIC.iter().filter(|s| s.level == 1).count(), 3);
        assert!(by_native(513).is_some_and(|s| s.name == "Venom Shell" && s.level == 42));
        assert_eq!(BLUE_MAGIC.iter().filter(|s| s.physical).count(), 37);
        assert_eq!(BLUE_MAGIC.iter().filter(|s| s.magical).count(), 23);
        assert_eq!(BLUE_MAGIC.iter().filter(|s| s.healing).count(), 5);
        assert!(BLUE_MAGIC
            .iter()
            .all(|s| !(s.physical && s.magical) && (!s.magical || s.element <= 7)));
        assert!(BLUE_MAGIC
            .iter()
            .all(|s| s.casting_quarters > 0 && s.recast > 0));
    }
    #[test]
    fn area_spells_say_what_they_cover() {
        let of = |name| area(BLUE_MAGIC.iter().find(|s| s.name == name).unwrap().native);
        assert_eq!(of("Sheep Song"), Some(Area::Around(5.)));
        assert_eq!(of("Poison Breath"), Some(Area::Cone(5.)));
        assert_eq!(of("Foot Kick"), None);
        assert_eq!(parse_areas().unwrap().len(), 43);
    }
}
