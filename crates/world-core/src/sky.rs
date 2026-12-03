//! The Sky gods: the ??? of Ru'Aun Gardens, Ve'Lugannon Palace and The
//! Shrine of Ru'Avitau that call the gods and the notorious monsters whose
//! drops call them.
//!
//! Behaviour reference: LandSandBoat's `scripts/zones/RuAun_Gardens`,
//! `VeLugannon_Palace` and `The_Shrine_of_RuAvitau` `npcs/qm*.lua` and their
//! monster scripts (GPL-3.0-or-later; read as a reference, never copied).
//! The data taken from them, re-expressed here: which items each ??? takes,
//! which monster it calls, the ??? ids and spots (`data/zones/*/npcs.yaml`;
//! Seiryu's and Kirin's from `sql/npc_list.sql` at commit 8b86eb22),
//! Curtana's ??? hiding for two or three hours, the eight Detectors that
//! may call Steam Cleaner (`Detector.lua`), their one chance in ten per
//! call and Steam Cleaner's two to four hours of rest. The called monsters'
//! spawn rows are `content/lsb/quest-spawns.tsv` (caller `sky`), their drop
//! lists `content/lsb/mob-drops.tsv` (paid by `crate::field_drops` as any
//! field monster's).
//!
//! The chains the engine carries:
//! - **Genbu** (Ru'Aun Gardens, ??? `qm1`): the Gem of the North and the
//!   Winterstone. The gem drops from Zipacna (Ve'Lugannon Palace's timed
//!   notorious monster, a field spawn); the Winterstone from Olla Grande,
//!   the last of the three Ollas: The Shrine of Ru'Avitau's ??? `qm1` takes
//!   a flask of Ro'Maeve spring water (Aura Pots drop it) and calls Olla
//!   Pequena, whose fall calls Olla Media, whose fall calls Olla Grande.
//! - **Byakko** (`qm3`): the Gem of the West and the Autumnstone. The gem
//!   drops from Despot (Ru'Aun Gardens' lottery notorious monster, a field
//!   spawn on its sixteen placeholder Groundskeepers); the Autumnstone from
//!   Ullikummi, called at the Shrine's ??? `qm3` with Diorite, which Aura
//!   Statues drop.
//! - **Suzaku** (`qm4`): the Gem of the South and the Summerstone. The gem
//!   drops from Brigandish Blade, called at Ve'Lugannon Palace's ??? `qm2`
//!   with Curtana, which the palace's ??? `qm1` gives when Curtana is not
//!   held (then it hides for two or three hours); the Summerstone from Faust
//!   (the Shrine's timed notorious monster, a field spawn).
//!
//! - **Seiryu** (`qm2`): the Gem of the East and the Springstone. The gem
//!   drops from Steam Cleaner, whom eight of Ve'Lugannon Palace's Detectors
//!   ([`DETECTORS`], field spawns) may call; the Springstone from Mother
//!   Globe (the Shrine's timed notorious monster, a field spawn).
//! - **Kirin** (the Shrine's ??? `qm2`): the four gods' seals.
//!
//! ENGINE readings:
//! - There is no trade window: examining a ??? while holding its items
//!   hands them over and calls the monster, as the add-on lines' ??? do.
//! - A called monster stands at the nearest spot that bears its body to
//!   its LandSandBoat spawn row (Olla Media and Olla Grande at theirs, not
//!   where the Olla before fell) until it is defeated or the character
//!   leaves the area; once nothing fights, the fallen leave the population.
//!   LandSandBoat's idle despawn and its ??? reset timers are not carried.
//!   While it stands, its ??? (for the Ollas, the whole chain's) answers
//!   nothing. Its statistics are the engine's notorious level profile at
//!   the top of LandSandBoat's level range, at most 75 (engine policy, as
//!   every quest monster's).
//! - Curtana's ??? stays at its `npcs.yaml` spot (LandSandBoat moves it to
//!   one of sixteen spots each time); its hiding time is session state.
//! - Brigandish Blade can be defeated outright (LandSandBoat's fight makes
//!   it unkillable at 1 % until an added effect lands).
//! - A Detector calls its pets in a fight (up to five, a Caretaker or, one
//!   time in ten for the eight, Steam Cleaner). The engine's Detectors call
//!   their Caretakers in their fights (`crate::monster_pets`), not Steam
//!   Cleaner: the fall of one of the eight draws its five calls at once:
//!   Steam Cleaner comes at its spot when one of them is his (about two
//!   falls in five), unless he stands or rests (two to four hours after
//!   his fall, session state).
//! - Kirin's Astral Flow and the Slave Globes Mother Globe calls are not
//!   carried (Kirin calls his four gods as his pets, `crate::monster_pets`).
//! - The lines the ??? and the calls write are engine text.
use glam::Vec3;

/// The Sky's areas.
pub const RUAUN_GARDENS: u16 = 130;
pub const VELUGANNON_PALACE: u16 = 177;
pub const SHRINE_OF_RUAVITAU: u16 = 178;

/// The items (LandSandBoat item ids).
pub const ROMAEVE_WATER: u16 = 1195;
pub const SEAL_OF_GENBU: u16 = 1404;
pub const SEAL_OF_SEIRYU: u16 = 1405;
pub const SEAL_OF_BYAKKO: u16 = 1406;
pub const SEAL_OF_SUZAKU: u16 = 1407;
pub const GEM_OF_THE_EAST: u16 = 1418;
pub const SPRINGSTONE: u16 = 1419;
pub const GEM_OF_THE_SOUTH: u16 = 1420;
pub const SUMMERSTONE: u16 = 1421;
pub const GEM_OF_THE_WEST: u16 = 1422;
pub const AUTUMNSTONE: u16 = 1423;
pub const GEM_OF_THE_NORTH: u16 = 1424;
pub const WINTERSTONE: u16 = 1425;
pub const DIORITE: u16 = 2388;
pub const CURTANA: u16 = 16575;

/// The monsters (LandSandBoat spawn ids = owned entity ids).
pub const GENBU: u32 = 17_309_980;
pub const BYAKKO: u32 = 17_309_982;
pub const SUZAKU: u32 = 17_309_983;
pub const SEIRYU: u32 = 17_309_981;
pub const KIRIN: u32 = 17_506_670;
/// Steam Cleaner, whom the Detectors call.
pub const STEAM_CLEANER: u32 = 17_502_569;
/// The eight Detectors that may call Steam Cleaner (LandSandBoat's
/// `detectorPHTable`: `STEAM_CLEANER - 26` to `- 12`, every second id).
pub const DETECTORS: [u32; 8] = [
    17_502_543, 17_502_545, 17_502_547, 17_502_549, 17_502_551, 17_502_553, 17_502_555, 17_502_557,
];
/// A Detector's calls in one fight, and one in this many is Steam Cleaner.
pub const DETECTOR_CALLS: u32 = 5;
pub const STEAM_CLEANER_ODDS: u64 = 10;
/// The Shrine's timed notorious monster that drops the Springstone (a
/// field spawn).
pub const MOTHER_GLOBE: u32 = 17_506_396;
/// Ru'Aun Gardens' lottery notorious monster (a field spawn, revision 22):
/// LandSandBoat's `Despot.lua` draws it from the sixteen placeholder
/// Groundskeepers before it (ids `DESPOT - 16` to `DESPOT - 1`), at
/// [`DESPOT_CHANCE`] percent per placeholder respawn, at most once per
/// [`DESPOT_COOLDOWN`] seconds (`phOnDespawn(mob, DESPOT, 5, 7200)`).
pub const DESPOT: u32 = 17_309_954;
pub const DESPOT_CHANCE: u8 = 5;
pub const DESPOT_COOLDOWN: u32 = 7200;
pub const BRIGANDISH_BLADE: u32 = 17_502_568;
/// Ve'Lugannon Palace's timed notorious monster (a field spawn).
pub const ZIPACNA: u32 = 17_502_570;
pub const ULLIKUMMI: u32 = 17_506_418;
pub const OLLA_PEQUENA: u32 = 17_506_667;
pub const OLLA_MEDIA: u32 = 17_506_668;
pub const OLLA_GRANDE: u32 = 17_506_669;
/// The Shrine of Ru'Avitau's timed notorious monster (a field spawn).
pub const FAUST: u32 = 17_506_370;

/// Every monster a ??? (or an Olla's fall) calls, in [`Session`] bit order.
pub const CALLED: [u32; 11] = [
    GENBU,
    BYAKKO,
    SUZAKU,
    BRIGANDISH_BLADE,
    ULLIKUMMI,
    OLLA_PEQUENA,
    OLLA_MEDIA,
    OLLA_GRANDE,
    SEIRYU,
    KIRIN,
    STEAM_CLEANER,
];

/// The Ollas, each called by the fall of the one before.
pub const OLLAS: [u32; 3] = [OLLA_PEQUENA, OLLA_MEDIA, OLLA_GRANDE];

/// A ??? that calls a monster: the items it takes (all of them held) and
/// the monster.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Altar {
    pub zone: u16,
    /// Its owned entity id (LandSandBoat's npc id).
    pub id: u32,
    /// LandSandBoat's spot (server frame: y is down).
    pub at: [f32; 3],
    pub takes: &'static [u16],
    pub calls: u32,
}

impl Altar {
    /// Its spot in the engine frame (x, -y, z).
    pub fn spot(&self) -> Vec3 {
        Vec3::new(self.at[0], -self.at[1], self.at[2])
    }
    /// The monsters its call brings: the Ollas' chain, else its one.
    pub fn chain(&self) -> &'static [u32] {
        if self.calls == OLLA_PEQUENA {
            &OLLAS
        } else {
            match CALLED.iter().position(|m| *m == self.calls) {
                Some(i) => &CALLED[i..=i],
                None => &[],
            }
        }
    }
}

/// The calling ??? (LandSandBoat's `qm*` npc rows: their spots, items and
/// monsters). Ve'Lugannon Palace's and the Shrine's ids are LandSandBoat's
/// and the owned rows'; Ru'Aun Gardens' four ??? (LandSandBoat's
/// 0x01082130-0x01082133, `qm1` to `qm4`) are the owned table's four ???
/// before its Treasure Caskets, 0x0108212e-0x01082131, taken in the same
/// order (the owned table has no row at LandSandBoat's 0x0108212d).
pub const ALTARS: [Altar; 8] = [
    Altar {
        zone: RUAUN_GARDENS,
        id: 0x0108_212e,
        at: [253.992, -70.019, 517.001],
        takes: &[GEM_OF_THE_NORTH, WINTERSTONE],
        calls: GENBU,
    },
    Altar {
        zone: RUAUN_GARDENS,
        id: 0x0108_2130,
        at: [-411.208, -70.019, 400.170],
        takes: &[GEM_OF_THE_WEST, AUTUMNSTONE],
        calls: BYAKKO,
    },
    Altar {
        zone: RUAUN_GARDENS,
        id: 0x0108_2131,
        at: [-510.641, -70.019, -269.123],
        takes: &[GEM_OF_THE_SOUTH, SUMMERSTONE],
        calls: SUZAKU,
    },
    Altar {
        zone: VELUGANNON_PALACE,
        id: 17_502_582,
        at: [0.003, -1.566, -281.353],
        takes: &[CURTANA],
        calls: BRIGANDISH_BLADE,
    },
    Altar {
        zone: SHRINE_OF_RUAVITAU,
        id: 17_506_692,
        at: [849.743, 0.000, 90.460],
        takes: &[ROMAEVE_WATER],
        calls: OLLA_PEQUENA,
    },
    Altar {
        zone: SHRINE_OF_RUAVITAU,
        id: 17_506_694,
        at: [740.000, -99.924, -580.000],
        takes: &[DIORITE],
        calls: ULLIKUMMI,
    },
    Altar {
        zone: RUAUN_GARDENS,
        id: 0x0108_212f,
        at: [569.416, -70.019, -82.270],
        takes: &[GEM_OF_THE_EAST, SPRINGSTONE],
        calls: SEIRYU,
    },
    Altar {
        zone: SHRINE_OF_RUAVITAU,
        id: 17_506_693,
        at: [-79.066, 32.574, 0.000],
        takes: &[
            SEAL_OF_GENBU,
            SEAL_OF_BYAKKO,
            SEAL_OF_SEIRYU,
            SEAL_OF_SUZAKU,
        ],
        calls: KIRIN,
    },
];

/// Ve'Lugannon Palace's ??? that gives Curtana (`qm1`) and its spot
/// (server frame).
pub const CURTANA_QM: u32 = 17_502_581;
pub const CURTANA_QM_AT: [f32; 3] = [390.017, 16.014, -274.371];
/// One hour in 60 Hz ticks: Curtana's ??? hides for two or three.
pub const HOUR_TICKS: u64 = 60 * 60 * 60;

/// How far below its spot a ??? may find its floor (metres): LandSandBoat
/// hangs Brigandish Blade's ??? 2.1 m above the palace floor.
pub const FLOOR_REACH: f32 = 2.5;

/// Every ??? of `zone` the engine places, with its spot (server frame).
pub fn markers(zone: u16) -> impl Iterator<Item = (u32, [f32; 3])> {
    ALTARS
        .iter()
        .filter(move |a| a.zone == zone)
        .map(|a| (a.id, a.at))
        .chain((zone == VELUGANNON_PALACE).then_some((CURTANA_QM, CURTANA_QM_AT)))
}

/// Whether `id` of `zone` is one of the ??? the engine places (an undrawn
/// session object).
pub fn actor(zone: u16, id: u32) -> bool {
    markers(zone).any(|(m, _)| m == id)
}

/// The calling ??? `id` of `zone`.
pub fn altar(zone: u16, id: u32) -> Option<&'static Altar> {
    ALTARS.iter().find(|a| a.zone == zone && a.id == id)
}

/// The called monster's name (its quest spawn row's).
pub fn name(monster: u32) -> String {
    crate::quest_spawns::spawn(monster).map_or_else(|| "Something".into(), |s| s.name.clone())
}

/// A line of the battle log (engine text).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Log {
    /// An item handed over at a ???.
    Handed(u16),
    /// A monster called.
    Called(u32),
    /// Curtana obtained at its ???.
    Obtained(u16),
    /// Curtana is already held.
    AlreadyHeld(u16),
    /// Curtana could not be taken (the bag is full).
    NoRoom(u16),
    /// Items of a called monster's loot the engine does not carry.
    LeftOut(u8),
}

fn label(item: u16) -> &'static str {
    crate::inventory::Item::decode(u32::from(item)).map_or("item", |i| i.label())
}

impl Log {
    pub fn text(self) -> String {
        match self {
            Self::Handed(item) => format!("You hand over the {}.", label(item)),
            Self::Called(monster) => format!("{} appears!", name(monster)),
            Self::Obtained(item) => format!("Obtained: {}.", label(item)),
            Self::AlreadyHeld(item) => {
                format!(
                    "You cannot obtain the {}: you already have one.",
                    label(item)
                )
            }
            Self::NoRoom(item) => format!(
                "You cannot obtain the {}. Come back after sorting your inventory.",
                label(item)
            ),
            Self::LeftOut(1) => "1 item of the loot the engine does not carry is left out.".into(),
            Self::LeftOut(n) => {
                format!("{n} items of the loot the engine does not carry are left out.")
            }
        }
    }
}

/// What examining a ??? does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Examined {
    /// Nothing happens (its items are not all held, its monster stands, or
    /// Curtana's ??? is hidden).
    Nothing,
    /// It takes its items and calls the monster.
    Calls(&'static Altar),
    /// Curtana's ??? gives Curtana and hides until `back` (a tick).
    Gives { item: u16, back: u64 },
    /// Curtana is already held.
    AlreadyHeld(u16),
}

/// The session's calls (never saved: an arrival or a restore clears the
/// called monsters; Curtana's ??? stays hidden and Steam Cleaner rests
/// through an arrival).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Session {
    /// Bits in [`CALLED`] order: called and not yet defeated.
    called: u16,
    /// The tick Curtana's ??? answers again.
    curtana_back: u64,
    /// The tick before which Steam Cleaner cannot come again.
    steam_back: u64,
    /// The Detector that called him.
    steam_from: u32,
}

fn bit(monster: u32) -> Option<u16> {
    CALLED.iter().position(|m| *m == monster).map(|i| 1 << i)
}

impl Session {
    /// Whether `monster` is called and not yet defeated.
    pub fn up(self, monster: u32) -> bool {
        bit(monster).is_some_and(|b| self.called & b != 0)
    }
    /// The called monsters still standing.
    pub fn called(self) -> impl Iterator<Item = u32> {
        CALLED.into_iter().filter(move |m| self.up(*m))
    }
    /// An arrival sends every called monster away (Steam Cleaner's rest and
    /// Curtana's hiding hold).
    pub fn arrive(&mut self) {
        self.called = 0;
    }
    /// Examining ??? `id` of `zone` at tick `now`; `held` counts an item
    /// the character holds; `draw` picks Curtana's ??? hiding (two hours
    /// when even, three when odd). The session records a call.
    pub fn examine(
        &mut self,
        zone: u16,
        id: u32,
        held: impl Fn(u16) -> u16,
        now: u64,
        draw: u64,
    ) -> Examined {
        if zone == VELUGANNON_PALACE && id == CURTANA_QM {
            if now < self.curtana_back {
                return Examined::Nothing;
            }
            if held(CURTANA) > 0 {
                return Examined::AlreadyHeld(CURTANA);
            }
            let back = now + HOUR_TICKS * (2 + draw % 2);
            return Examined::Gives {
                item: CURTANA,
                back,
            };
        }
        let Some(altar) = altar(zone, id) else {
            return Examined::Nothing;
        };
        if altar.chain().iter().any(|m| self.up(*m)) || altar.takes.iter().any(|i| held(*i) == 0) {
            return Examined::Nothing;
        }
        self.called |= bit(altar.calls).unwrap_or(0);
        Examined::Calls(altar)
    }
    /// A call that cannot stand (no owned floor bears the monster) is
    /// dropped.
    pub fn forget(&mut self, monster: u32) {
        if let Some(b) = bit(monster) {
            self.called &= !b;
        }
    }
    /// Curtana was given: its ??? hides until `back`.
    pub fn hide_curtana(&mut self, back: u64) {
        self.curtana_back = back;
    }
    /// A field monster `monster` of `zone` fell at tick `now` (uniform draw
    /// `draw`): one of the eight [`DETECTORS`] calls Steam Cleaner (returned)
    /// when one of its [`DETECTOR_CALLS`] calls, each one time in
    /// [`STEAM_CLEANER_ODDS`], is his, unless he stands or rests.
    pub fn rose(&mut self, zone: u16, monster: u32, now: u64, draw: u64) -> Option<u32> {
        if zone != VELUGANNON_PALACE
            || !DETECTORS.contains(&monster)
            || self.up(STEAM_CLEANER)
            || now < self.steam_back
            || !(0..DETECTOR_CALLS).any(|k| (draw >> (12 * k)).is_multiple_of(STEAM_CLEANER_ODDS))
        {
            return None;
        }
        self.steam_from = monster;
        self.called |= bit(STEAM_CLEANER)?;
        Some(STEAM_CLEANER)
    }
    /// Where a monster a fall called stands (engine frame): Steam Cleaner at
    /// the Detector's spot; `None` for the others (their quest spawn rows).
    pub fn spot(self, monster: u32) -> Option<Vec3> {
        (monster == STEAM_CLEANER)
            .then(|| crate::field_spawns::spawn(self.steam_from).map(|s| s.home))
            .flatten()
    }
    /// A defeated monster at tick `now` (uniform draw `draw`): no longer
    /// called; an Olla's fall calls the next (returned); Steam Cleaner rests
    /// two to four hours.
    pub fn defeated(&mut self, monster: u32, now: u64, draw: u64) -> Option<u32> {
        let b = bit(monster)?;
        if self.called & b == 0 {
            return None;
        }
        self.called &= !b;
        if monster == STEAM_CLEANER {
            self.steam_back = now + 2 * HOUR_TICKS + draw % (2 * HOUR_TICKS + 1);
        }
        let next = OLLAS
            .iter()
            .position(|m| *m == monster)
            .and_then(|i| OLLAS.get(i + 1))
            .copied()?;
        self.called |= bit(next)?;
        Some(next)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn holding(items: &'static [u16]) -> impl Fn(u16) -> u16 {
        move |i| u16::from(items.contains(&i))
    }

    #[test]
    fn every_called_monster_is_a_sky_quest_spawn_of_its_zone() {
        use crate::quest_spawns::{spawn, Caller};
        for a in ALTARS {
            for m in a.chain() {
                let s = spawn(*m).unwrap_or_else(|| panic!("{m}"));
                assert_eq!(s.caller, Caller::Sky);
                assert_eq!(s.zone, a.zone, "{}", s.name);
                assert_eq!(s.id >> 12, 0x0100_0000 >> 12 | u32::from(a.zone));
            }
            assert_eq!(a.id >> 12, 0x0100_0000 >> 12 | u32::from(a.zone));
        }
        let names: Vec<String> = CALLED.iter().map(|m| name(*m)).collect();
        assert_eq!(
            names,
            [
                "Genbu",
                "Byakko",
                "Suzaku",
                "Brigandish Blade",
                "Ullikummi",
                "Olla Pequena",
                "Olla Media",
                "Olla Grande",
                "Seiryu",
                "Kirin",
                "Steam Cleaner"
            ]
        );
        // The gods at the top of LandSandBoat's range, bound at 75.
        assert_eq!(spawn(GENBU).unwrap().level(), 75);
        assert_eq!(spawn(GENBU).unwrap().model, 407);
        assert_eq!(spawn(BYAKKO).unwrap().model, 309);
        assert_eq!(spawn(SUZAKU).unwrap().model, 337);
        assert_eq!(spawn(SEIRYU).unwrap().model, 399);
        assert_eq!(spawn(KIRIN).unwrap().model, 403);
        assert_eq!(spawn(STEAM_CLEANER).unwrap().model, 412);
        assert_eq!(spawn(STEAM_CLEANER).unwrap().caller, Caller::Sky);
        // The field notorious monsters that drop the gems and stones.
        for nm in [ZIPACNA, FAUST, DESPOT, MOTHER_GLOBE] {
            assert!(crate::field_spawns::spawn(nm).is_some(), "{nm}");
        }
        // The eight Detectors are field spawns of the palace.
        for id in DETECTORS {
            let s = crate::field_spawns::spawn(id).unwrap();
            assert_eq!((s.zone, s.name.as_str()), (VELUGANNON_PALACE, "Detector"));
        }
    }

    #[test]
    fn every_item_the_chains_use_is_carried_in_the_bag() {
        use crate::inventory::Item;
        for item in [
            ROMAEVE_WATER,
            SEAL_OF_GENBU,
            SEAL_OF_BYAKKO,
            SEAL_OF_SUZAKU,
            GEM_OF_THE_SOUTH,
            SUMMERSTONE,
            GEM_OF_THE_WEST,
            AUTUMNSTONE,
            GEM_OF_THE_NORTH,
            WINTERSTONE,
            DIORITE,
            CURTANA,
            SEAL_OF_SEIRYU,
            GEM_OF_THE_EAST,
            SPRINGSTONE,
        ] {
            let i = Item::decode(u32::from(item)).unwrap();
            let d = crate::inventory::drop_item(i).unwrap();
            assert!(d.rare && d.stack == 1, "{item}");
            assert!(crate::crafting::item(item).is_none(), "{item}");
            assert!(crate::lsb_shops::value(i).is_some(), "{item}");
            assert!(crate::lsb_shops::auction_row(i).is_some(), "{item}");
        }
        assert_eq!(Item::GemOfTheNorth.label(), "Gem of the North");
        assert_eq!(Item::RoMaeveWater.label(), "Ro'Maeve Water");
    }

    /// The LandSandBoat drop rolls that supply each chain.
    #[test]
    fn the_drop_lists_supply_every_chain() {
        use crate::field_drops::rolls;
        let gives = |zone: u16, template: &str, item: u16| {
            rolls(zone, template)
                .iter()
                .filter(|r| r.items.iter().any(|(i, _)| *i == item))
                .map(|r| r.rate)
                .max()
        };
        assert_eq!(gives(177, "Zipacna", GEM_OF_THE_NORTH), Some(1000));
        assert_eq!(gives(178, "Olla_Grande", WINTERSTONE), Some(1000));
        assert_eq!(gives(178, "Aura_Pot", ROMAEVE_WATER), Some(50));
        assert_eq!(gives(130, "Despot", GEM_OF_THE_WEST), Some(1000));
        assert_eq!(gives(178, "Ullikummi", AUTUMNSTONE), Some(1000));
        assert_eq!(gives(178, "Aura_Statue", DIORITE), Some(10));
        assert_eq!(gives(177, "Brigandish_Blade", GEM_OF_THE_SOUTH), Some(1000));
        assert_eq!(gives(178, "Faust", SUMMERSTONE), Some(1000));
        assert_eq!(gives(130, "Genbu", SEAL_OF_GENBU), Some(1000));
        assert_eq!(gives(130, "Byakko", SEAL_OF_BYAKKO), Some(1000));
        assert_eq!(gives(130, "Suzaku", SEAL_OF_SUZAKU), Some(1000));
        assert_eq!(gives(177, "Steam_Cleaner", GEM_OF_THE_EAST), Some(1000));
        assert_eq!(gives(178, "Mother_Globe", SPRINGSTONE), Some(1000));
        assert_eq!(gives(130, "Seiryu", SEAL_OF_SEIRYU), Some(1000));
        assert!(!rolls(178, "Kirin").is_empty());
        // Olla Pequena and Olla Media drop nothing.
        assert!(rolls(178, "Olla_Pequena").is_empty());
        assert!(rolls(178, "Olla_Media").is_empty());
    }

    #[test]
    fn a_marker_calls_only_with_all_its_items_and_once_while_up() {
        let mut s = Session::default();
        let genbu = ALTARS[0];
        assert_eq!(
            s.examine(RUAUN_GARDENS, genbu.id, holding(&[GEM_OF_THE_NORTH]), 0, 0),
            Examined::Nothing
        );
        let both = holding(&[GEM_OF_THE_NORTH, WINTERSTONE]);
        assert_eq!(
            s.examine(RUAUN_GARDENS, genbu.id, &both, 0, 0),
            Examined::Calls(&ALTARS[0])
        );
        assert!(s.up(GENBU));
        assert_eq!(
            s.examine(RUAUN_GARDENS, genbu.id, &both, 0, 0),
            Examined::Nothing
        );
        // Not another zone's ???.
        assert_eq!(
            s.examine(VELUGANNON_PALACE, genbu.id, &both, 0, 0),
            Examined::Nothing
        );
        assert_eq!(s.defeated(GENBU, 0, 0), None);
        assert!(!s.up(GENBU));
        assert_eq!(
            s.examine(RUAUN_GARDENS, genbu.id, &both, 0, 0),
            Examined::Calls(&ALTARS[0])
        );
        s.arrive();
        assert_eq!(s.called().count(), 0);
    }

    #[test]
    fn each_olla_calls_the_next() {
        let mut s = Session::default();
        let qm = ALTARS[4];
        let water = holding(&[ROMAEVE_WATER]);
        assert_eq!(
            s.examine(SHRINE_OF_RUAVITAU, qm.id, &water, 0, 0),
            Examined::Calls(&ALTARS[4])
        );
        assert_eq!(s.called().collect::<Vec<_>>(), [OLLA_PEQUENA]);
        assert_eq!(s.defeated(OLLA_PEQUENA, 0, 0), Some(OLLA_MEDIA));
        // While the chain stands the ??? answers nothing.
        assert_eq!(
            s.examine(SHRINE_OF_RUAVITAU, qm.id, &water, 0, 0),
            Examined::Nothing
        );
        assert_eq!(s.defeated(OLLA_MEDIA, 0, 0), Some(OLLA_GRANDE));
        assert_eq!(s.defeated(OLLA_GRANDE, 0, 0), None);
        assert_eq!(s.called().count(), 0);
        // A monster never called is not "defeated".
        assert_eq!(s.defeated(OLLA_MEDIA, 0, 0), None);
    }

    #[test]
    fn curtanas_marker_gives_it_and_hides_two_or_three_hours() {
        let mut s = Session::default();
        let none = holding(&[]);
        let Examined::Gives { item, back } = s.examine(VELUGANNON_PALACE, CURTANA_QM, &none, 10, 0)
        else {
            panic!()
        };
        assert_eq!((item, back), (CURTANA, 10 + 2 * HOUR_TICKS));
        assert_eq!(
            s.examine(VELUGANNON_PALACE, CURTANA_QM, &none, 10, 1),
            Examined::Gives {
                item: CURTANA,
                back: 10 + 3 * HOUR_TICKS
            }
        );
        s.hide_curtana(back);
        assert_eq!(
            s.examine(VELUGANNON_PALACE, CURTANA_QM, &none, back - 1, 0),
            Examined::Nothing
        );
        assert_eq!(
            s.examine(VELUGANNON_PALACE, CURTANA_QM, holding(&[CURTANA]), back, 0),
            Examined::AlreadyHeld(CURTANA)
        );
        // An arrival keeps it hidden.
        s.hide_curtana(back + 100);
        s.arrive();
        assert_eq!(
            s.examine(VELUGANNON_PALACE, CURTANA_QM, &none, back, 0),
            Examined::Nothing
        );
    }

    #[test]
    fn the_placed_markers_are_the_altars_and_curtanas() {
        assert_eq!(markers(RUAUN_GARDENS).count(), 4);
        assert_eq!(markers(VELUGANNON_PALACE).count(), 2);
        assert_eq!(markers(SHRINE_OF_RUAVITAU).count(), 3);
        assert_eq!(markers(126).count(), 0);
        assert!(actor(VELUGANNON_PALACE, CURTANA_QM));
        assert!(!actor(RUAUN_GARDENS, CURTANA_QM));
        // Seiryu's (0x0108212f) and Kirin's (17506693) ???.
        assert!(actor(RUAUN_GARDENS, 0x0108_212f));
        assert!(actor(SHRINE_OF_RUAVITAU, 17_506_693));
    }

    #[test]
    fn seiryu_takes_the_gem_and_the_stone_and_kirin_the_four_seals() {
        let mut s = Session::default();
        let seiryu = ALTARS[6];
        assert_eq!(
            s.examine(RUAUN_GARDENS, seiryu.id, holding(&[GEM_OF_THE_EAST]), 0, 0),
            Examined::Nothing
        );
        let both = holding(&[GEM_OF_THE_EAST, SPRINGSTONE]);
        assert_eq!(
            s.examine(RUAUN_GARDENS, seiryu.id, &both, 0, 0),
            Examined::Calls(&ALTARS[6])
        );
        assert!(s.up(SEIRYU));
        let kirin = ALTARS[7];
        let three = holding(&[SEAL_OF_GENBU, SEAL_OF_BYAKKO, SEAL_OF_SUZAKU]);
        assert_eq!(
            s.examine(SHRINE_OF_RUAVITAU, kirin.id, &three, 0, 0),
            Examined::Nothing
        );
        let four = holding(&[
            SEAL_OF_GENBU,
            SEAL_OF_BYAKKO,
            SEAL_OF_SEIRYU,
            SEAL_OF_SUZAKU,
        ]);
        assert_eq!(
            s.examine(SHRINE_OF_RUAVITAU, kirin.id, &four, 0, 0),
            Examined::Calls(&ALTARS[7])
        );
        assert!(s.up(KIRIN));
    }

    #[test]
    fn eight_detectors_may_call_steam_cleaner_who_then_rests() {
        // About two falls in five call him (1 - 0.9^5).
        let calls = (0..10_000u64)
            .filter(|n| {
                let mut s = Session::default();
                let draw = n.wrapping_mul(0x9e37_79b9_7f4a_7c15);
                s.rose(VELUGANNON_PALACE, DETECTORS[0], 0, draw).is_some()
            })
            .count();
        assert!(calls.abs_diff(4095) < 300, "{calls}");
        let mut s = Session::default();
        // Another Detector, or another zone, never calls him.
        assert_eq!(s.rose(VELUGANNON_PALACE, DETECTORS[0] + 1, 0, 0), None);
        assert_eq!(s.rose(SHRINE_OF_RUAVITAU, DETECTORS[0], 0, 0), None);
        assert_eq!(
            s.rose(VELUGANNON_PALACE, DETECTORS[3], 0, 0),
            Some(STEAM_CLEANER)
        );
        let home = crate::field_spawns::spawn(DETECTORS[3]).unwrap().home;
        assert_eq!(s.spot(STEAM_CLEANER), Some(home));
        assert_eq!(s.rose(VELUGANNON_PALACE, DETECTORS[4], 0, 0), None);
        // He rests two hours at least, four at most.
        s.defeated(STEAM_CLEANER, 100, 0);
        assert_eq!(
            s.rose(VELUGANNON_PALACE, DETECTORS[4], 99 + 2 * HOUR_TICKS, 0),
            None
        );
        s.arrive();
        assert_eq!(
            s.rose(VELUGANNON_PALACE, DETECTORS[4], 100 + 2 * HOUR_TICKS, 0),
            Some(STEAM_CLEANER)
        );
        s.defeated(STEAM_CLEANER, 0, 2 * HOUR_TICKS);
        assert_eq!(
            s.rose(VELUGANNON_PALACE, DETECTORS[4], 4 * HOUR_TICKS - 1, 0),
            None
        );
    }
}
