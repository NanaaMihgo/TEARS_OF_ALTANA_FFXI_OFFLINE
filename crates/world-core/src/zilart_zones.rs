//! The six remaining Rise of the Zilart areas (Den of Rancor, Chamber of
//! Oracles, Ro'Maeve, Hall of the Gods, Ru'Aun Gardens and The Celestial
//! Nexus), admitted after Norg as landscapes with a supported spawn and typed
//! offline stand-in passages.
//!
//! Populations come in two admitted shapes. The 26Q stage is spawn-only (no
//! actors). From 26R the field/dungeon zones (Den of Rancor, Ro'Maeve, Ru'Aun
//! Gardens) may instead carry exactly the small authored hostile set in
//! [`hostiles`]: owned identities and names from each zone's entity-name
//! table, bound to `content/campaign/zilart-enemies.txt`, with authored
//! placements, levels and stats. Chamber of Oracles, Hall of the Gods and The
//! Celestial Nexus stay empty: Chamber of Oracles is a battlefield chamber for
//! Zilart mission fights, Hall of the Gods is a story hall without field
//! enemies (its Ark Angel fights are battlefields), and The Celestial Nexus is
//! the final Zilart mission battlefield. No roaming enemies are invented for
//! them. Ru'Aun's four gods are battle NMs and are excluded too.
//!
//! From the Zilart mission stage (`zilart-working-r3`) every zone may also
//! carry exactly its small authored [`interactables`] set: owned name-table
//! identities (Moongate, Shimmering Circles, Pedestal of Light, Drop Gate,
//! Celestial Gate, Pincerstone, Ru'Avitau Gate and the Zilart story figures)
//! that speak the remaining mission stages or open their battlefields
//! (`zilart_missions`). Their placements are authored on collision-supported
//! ground near each zone's entry; they are not decoded retail positions.
//!
//! From the battlefield stage (`zilart-working-r4`) the zones that stage a
//! battlefield fight (Den of Rancor, Chamber of Oracles, The Celestial Nexus)
//! must also carry exactly their [`battlefield_foes`], hidden until their
//! battlefield is entered; the r3 mission shape without them is refused
//! there.
//!
//! From `zilart-working-r6` four more areas follow them, spawn-only (no
//! enemies or interactables yet): The Sanctuary of Zi'Tah and the three
//! Promyvion mazes (Holla, Dem, Mea), in [`EXTENDED_ZONES`], reached through
//! the typed [`ExtendedPassage`] stand-ins. Their name-table bindings and
//! spawns follow the same rules; any actor is refused.
//!
//! From `zilart-working-r7` Behemoth's Dominion follows them in
//! [`LATER_ZONES`], reached from Qufim Island (its retail neighbour) through the
//! typed [`LaterPassage`] stand-ins, and the extended zones and Behemoth's
//! Dominion may carry exactly their small authored [`later_hostiles`] sets
//! (owned name-table identities bound to `zilart-enemies.txt`, presented by
//! visually confirmed owned family rigs). The spawn-only shape stays admitted,
//! so the r6 stage remains valid.
//!
//! From `zilart-working-r8` the three battlefield arenas follow them in
//! [`ARENA_ZONES`]: The Stellar Fulcrum, La'Loff Amphitheater and Riverne -
//! Site #B01. Each carries exactly its [`battlefield_foes`] (Kam'lanaut; the
//! five Ark Angels; Bahamut), hidden until their battlefield is open; an
//! arena without them is refused, since its fight could never be won. An
//! arena is reached only through its battlefield: entering the battlefield at
//! its existing entrance (Upper Delkfutt's Elevator, or one of Hall of the
//! Gods' Shimmering Circles) makes the host take the typed [`ArenaPassage`]
//! into the arena ([`battlefield_transfer`]); once that battlefield closes
//! (won, lost or timed out) the host takes the passage back. Walking across
//! those passages on foot is refused ([`arena_passage_blocker`]).
//!
//! Passages are authored offline stand-ins in the same sense as
//! [`crate::norg::Passage`]: pairs of walking exits whose planes and arrival
//! poses were chosen from collision-supported samples of the baked landscapes.
//! They are not decoded retail zone lines. Retail reaches Ro'Maeve from Qufim
//! Island, which this engine does not contain; Upper Delkfutt's Tower stands in
//! for it. Retail Chamber of Oracles and Den of Rancor are reached from deep
//! inside Quicksand Caves and Temple of Uggalepih; the stand-ins use reachable
//! dead ends of those zones instead.
use crate::landscapes as l;
use crate::norg::{Axis, Exit};
use glam::Vec3;
use std::f32::consts::{FRAC_PI_2, PI};

/// One admitted Zilart area.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Zone {
    pub area: u16,
    pub scene: u64,
    /// Catalog/display name, identical to the owned area-name row.
    pub name: &'static str,
    /// Stage file stem (`<stem>.bin`, `.area`, `.presentation`).
    pub stem: &'static str,
    /// FNV-1a fingerprint of the owned entity-name table (slot 6720 + area).
    pub entity_source: u64,
    /// Authored player entry on collision-supported ground.
    pub spawn: Vec3,
}
impl Zone {
    pub fn entity_slot(self) -> u32 {
        6720 + u32::from(self.area)
    }
}

pub const RANCOR: Zone = Zone {
    area: l::DEN_OF_RANCOR,
    scene: l::DEN_OF_RANCOR_SCENE,
    name: "Den of Rancor",
    stem: "rancor",
    entity_source: 0x066dbfb2b090c4dd,
    // The bake's exploration spawn, in the lantern tunnel.
    spawn: Vec3::new(119.333, -16., -19.333),
};
pub const ORACLES: Zone = Zone {
    area: l::CHAMBER_OF_ORACLES,
    scene: l::CHAMBER_OF_ORACLES_SCENE,
    name: "Chamber of Oracles",
    stem: "oracles",
    entity_source: 0x73e77da8566d1e97,
    // Centre of the round sandstone chamber (the bake's own spawn lacks
    // standing clearance for a full footprint).
    spawn: Vec3::new(0., -0.8, 0.),
};
pub const RO_MAEVE: Zone = Zone {
    area: l::RO_MAEVE,
    scene: l::RO_MAEVE_SCENE,
    name: "Ro'Maeve",
    stem: "romaeve",
    entity_source: 0xb8316753eb1579bd,
    // The bake's exploration spawn, in the stone courtyard.
    spawn: Vec3::new(-165.856, -4., 90.061),
};
pub const HALL_OF_THE_GODS: Zone = Zone {
    area: l::HALL_OF_THE_GODS,
    scene: l::HALL_OF_THE_GODS_SCENE,
    name: "Hall of the Gods",
    stem: "hallgods",
    entity_source: 0x82bf55cd8bac86cb,
    // On the pillared walkway near its southern entrance. The bake's default
    // spawn (-2.7, -8, 82.7) is on the enclosing shell floor, not the walkway.
    spawn: Vec3::new(0., 0.1, -194.),
};
pub const RU_AUN_GARDENS: Zone = Zone {
    area: l::RU_AUN_GARDENS,
    scene: l::RU_AUN_GARDENS_SCENE,
    name: "Ru'Aun Gardens",
    stem: "ruaun",
    entity_source: 0xac0fc1ac4dc82fe0,
    // Inside the tower room; the bake's spawn (3.6, 45, -68.6) sits beyond the
    // authored Hall of the Gods exit plane.
    spawn: Vec3::new(0., 45., -84.),
};
pub const CELESTIAL_NEXUS: Zone = Zone {
    area: l::CELESTIAL_NEXUS,
    scene: l::CELESTIAL_NEXUS_SCENE,
    name: "The Celestial Nexus",
    stem: "nexus",
    entity_source: 0xf78d7ebb800ca244,
    // The bake's exploration spawn, on the lower bridge platform.
    spawn: Vec3::new(-89.726, 18.859, -12.43),
};
/// Registry order (`landscapes::VERIFIED` after Norg).
pub const ZONES: [Zone; 6] = [
    RANCOR,
    ORACLES,
    RO_MAEVE,
    HALL_OF_THE_GODS,
    RU_AUN_GARDENS,
    CELESTIAL_NEXUS,
];

/// The Sanctuary of Zi'Tah (`zilart-working-r6`).
pub const ZITAH: Zone = Zone {
    area: l::SANCTUARY_OF_ZITAH,
    scene: l::SANCTUARY_OF_ZITAH_SCENE,
    name: "The Sanctuary of Zi'Tah",
    stem: "zitah",
    entity_source: 0x0d915c78ce6fc75b,
    // The bake's exploration spawn, on the forest floor among the trunks.
    spawn: Vec3::new(54.667, -0.866, 21.333),
};
/// Promyvion - Holla (`zilart-working-r6`).
pub const HOLLA: Zone = Zone {
    area: l::PROMYVION_HOLLA,
    scene: l::PROMYVION_HOLLA_SCENE,
    name: "Promyvion - Holla",
    stem: "holla",
    entity_source: 0x06b05affe3c78d3b,
    // The bake's exploration spawn, beside the ruined pavilion.
    spawn: Vec3::new(-111.333, 0., 9.333),
};
/// Promyvion - Dem (`zilart-working-r6`).
pub const DEM: Zone = Zone {
    area: l::PROMYVION_DEM,
    scene: l::PROMYVION_DEM_SCENE,
    name: "Promyvion - Dem",
    stem: "dem",
    entity_source: 0xc2cc2957a5e4d240,
    // The bake's exploration spawn, on the walkway south of the plaza.
    spawn: Vec3::new(16.667, -0.1, 29.333),
};
/// Promyvion - Mea (`zilart-working-r6`).
pub const MEA: Zone = Zone {
    area: l::PROMYVION_MEA,
    scene: l::PROMYVION_MEA_SCENE,
    name: "Promyvion - Mea",
    stem: "mea",
    entity_source: 0xe76944c9da348f1a,
    // The bake's exploration spawn, on the pavilion island.
    spawn: Vec3::new(-22.667, 0., 12.667),
};
/// Registry order (`landscapes::VERIFIED` after the six Zilart areas). They
/// have no interactables or battlefield opponents; from `zilart-working-r7`
/// they may carry exactly their [`later_hostiles`].
pub const EXTENDED_ZONES: [Zone; 4] = [ZITAH, HOLLA, DEM, MEA];

/// Behemoth's Dominion (`zilart-working-r7`).
pub const BEHEMOTH: Zone = Zone {
    area: l::BEHEMOTHS_DOMINION,
    scene: l::BEHEMOTHS_DOMINION_SCENE,
    name: "Behemoth's Dominion",
    stem: "behemoth",
    entity_source: 0xc8bbe51f022911e9,
    // The bake's exploration spawn, on the snowy corridor floor east of the
    // tiled field.
    spawn: Vec3::new(-0.667, 3.667, 9.333),
};
/// Registry order (`landscapes::VERIFIED` after [`EXTENDED_ZONES`]). Kept
/// apart from them so the r6 bake stays reproducible.
pub const LATER_ZONES: [Zone; 1] = [BEHEMOTH];

/// The Stellar Fulcrum (`zilart-working-r8`), Return to Delkfutt's Tower.
pub const STELLAR_FULCRUM: Zone = Zone {
    area: l::STELLAR_FULCRUM,
    scene: l::STELLAR_FULCRUM_SCENE,
    name: "Stellar Fulcrum",
    stem: "fulcrum",
    entity_source: 0x8f75c35ebfc9a5eb,
    // The bake's exploration spawn, on the domed chamber's floor.
    spawn: Vec3::new(-5.6666665, -2.7666667, 26.666666),
};
/// La'Loff Amphitheater (`zilart-working-r8`), the Ark Angels.
pub const LALOFF_AMPHITHEATER: Zone = Zone {
    area: l::LALOFF_AMPHITHEATER,
    scene: l::LALOFF_AMPHITHEATER_SCENE,
    name: "La'Loff Amphitheater",
    stem: "laloff",
    entity_source: 0x28cbe78691928c8c,
    // The bake's exploration spawn, on the upper landing above the arena.
    spawn: Vec3::new(-3.2455082, 45.515816, -60.4272),
};
/// Riverne - Site #B01 (`zilart-working-r8`), Storms of Fate.
pub const RIVERNE_B01: Zone = Zone {
    area: l::RIVERNE_B01,
    scene: l::RIVERNE_B01_SCENE,
    name: "Riverne - Site #B01",
    stem: "riverne",
    entity_source: 0x787f3ea4b560bb31,
    // The bake's exploration spawn, at the north edge of the cliff-top
    // island.
    spawn: Vec3::new(1.3333079, -1.0666664, -386.6666),
};
/// Registry order (`landscapes::VERIFIED` after [`LATER_ZONES`]). Kept apart
/// so the r1-r7 bakes stay reproducible. Each is the separate battlefield
/// zone of one Zilart battlefield (`battlefield::ZILART[..].arena`).
pub const ARENA_ZONES: [Zone; 3] = [STELLAR_FULCRUM, LALOFF_AMPHITHEATER, RIVERNE_B01];

/// Any admitted zone of this module: [`ZONES`], [`EXTENDED_ZONES`],
/// [`LATER_ZONES`] or [`ARENA_ZONES`].
pub fn zone(area: u16) -> Option<Zone> {
    ZONES
        .into_iter()
        .chain(EXTENDED_ZONES)
        .chain(LATER_ZONES)
        .chain(ARENA_ZONES)
        .find(|z| z.area == area)
}
pub fn zone_by_scene(scene: u64) -> Option<Zone> {
    ZONES
        .into_iter()
        .chain(EXTENDED_ZONES)
        .chain(LATER_ZONES)
        .chain(ARENA_ZONES)
        .find(|z| z.scene == scene)
}
/// Whether `area` is one of the [`ARENA_ZONES`].
pub fn is_arena(area: u16) -> bool {
    ARENA_ZONES.iter().any(|z| z.area == area)
}

/// Already-admitted neighbours that the stand-in passages leave from.
pub const UGGALEPIH_AREA: u16 = 159;
pub const UGGALEPIH_SCENE: u64 = 0xfcd4da5f7e9ee3ec;
pub const QUICKSAND_AREA: u16 = 208;
pub const QUICKSAND_SCENE: u64 = 0x4573d0275e174fe5;
pub const UPPER_DELKFUTT_AREA: u16 = 158;
pub const UPPER_DELKFUTT_SCENE: u64 = 0x8e6ea40c46459e62;
/// Already-admitted field zones holding the retail Hall of Transference
/// spurs (Crags of Holla, Dem and Mea) that the Promyvion stand-ins leave from.
pub const LA_THEINE_AREA: u16 = 102;
pub const LA_THEINE_SCENE: u64 = 0x0665d6aeb5ff364f;
pub const KONSCHTAT_AREA: u16 = 108;
pub const KONSCHTAT_SCENE: u64 = 0xc96bf09b213c4370;
pub const TAHRONGI_AREA: u16 = 117;
pub const TAHRONGI_SCENE: u64 = 0x9985c86aab59fa57;
/// Qufim Island, Behemoth's Dominion's retail neighbour, already admitted.
pub const QUFIM_AREA: u16 = 126;
pub const QUFIM_SCENE: u64 = 0xd7aceceaf2bda572;

/// One authored hostile placement in a later Zilart zone.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hostile {
    /// Exact owned identity `0x010XXyyy` from the zone's entity-name table.
    pub id: u32,
    /// Owned name-table row (`id & 0xfff`).
    pub row: u32,
    /// Exact owned name-table name.
    pub name: &'static str,
    /// Authored `zilart-enemies.txt` definition (revision 1).
    pub enemy: u32,
    /// Authored, collision-supported placement; conversion re-grounds Y.
    pub home: Vec3,
    /// Identity of the reused owned creature cache that presents it.
    pub model: u64,
}
/// Inspected owned family rigs already cached by earlier stages.
pub const TONBERRY_MODEL: u64 = 0x3b5f5c19ded072fe;
pub const DOLL_MODEL: u64 = 0xd94c35162dd6363e;
pub const BAT_MODEL: u64 = 0xd94f144da7e8f3d9;
/// Owned Greater Bird rig (ROM/5/17.DAT). Flamingos use it as an authored
/// bird-family proxy; it is not a verified retail Flamingo model.
pub const BIRD_MODEL: u64 = 0x664c640cc2403ab5;
/// Owned Vase/Magic-Pot family rig (monster model 412, ROM/5/56.DAT, sha256
/// `1a64e9ed…`; banded clay urn, hovering lid, glowing eye), converted by the
/// owned creature-cache path for `zilart-working-r5`. Visually confirmed as
/// the Vase family; using it for Nightmare Vase is an authored family
/// presentation, not a decoded retail model association.
pub const VASE_MODEL: u64 = 0xe8723431bf35a77d;
/// Owned Treant family rig (monster model 391, `ROM/148/68.DAT`, sha256
/// `7d0d163b…`, prefix `tren`; a walking tree with red-orange foliage),
/// converted by the owned creature-cache path for `zilart-working-r7`.
/// Visually confirmed as the Treant family; using it for Guardian Treant is
/// an authored family presentation, not a decoded retail model association.
pub const TREANT_MODEL: u64 = 0x3da39419d8ba4962;
/// Owned Empty family rig (monster model 1111, `ROM/249/55.DAT`, sha256
/// `5fd7414a…`, prefix `utur`), converted for `zilart-working-r7`. Visually
/// confirmed as the Empty family, but which of the six `utur` variants is
/// which Empty kind is not established: this one rig is a labelled
/// STAND-IN for every Wanderer, Weeper, Thinker, Gorger and Craver.
pub const EMPTY_MODEL: u64 = 0x63004cf522f04253;
/// The owned Coeurl rig already cached for Meriphataud and Xarcabard
/// (`models/coeurl.creature`); reused for Behemoth's Dominion's Master
/// Coeurls as a family presentation.
pub const COEURL_MODEL: u64 = 0xc67d680346547a09;
/// Owned dragon rig (monster model 783, `ROM/172/74.DAT`, sha256
/// `cfb46971…`, prefix `ryu `; a dark, horned dragon among the special/boss
/// models 780-789), converted by the owned creature-cache path for
/// `zilart-working-r8`. Visually inspected, but no model-id association with
/// Bahamut is decoded: it is a labelled STAND-IN body for Bahamut.
pub const BAHAMUT_STANDIN_MODEL: u64 = 0xd94ac9f200cdc407;

const fn hostile(id: u32, name: &'static str, enemy: u32, home: Vec3, model: u64) -> Hostile {
    Hostile {
        id,
        row: id & 0xfff,
        name,
        enemy,
        home,
        model,
    }
}
/// Den of Rancor lantern tunnel and its southern bend, away from the spawn
/// and the Temple passage at x=106.
pub const RANCOR_HOSTILES: [Hostile; 4] = [
    hostile(
        0x010a0008,
        "Tonberry Trailer",
        3101,
        Vec3::new(140., -16.024, -28.),
        TONBERRY_MODEL,
    ),
    hostile(
        0x010a0009,
        "Dire Bat",
        3100,
        Vec3::new(140., -16., -40.),
        BAT_MODEL,
    ),
    hostile(
        0x010a000e,
        "Tonberry Imprecator",
        3102,
        Vec3::new(140., -16.191, -48.),
        TONBERRY_MODEL,
    ),
    hostile(
        0x010a0038,
        "Tonberry Beleaguerer",
        3103,
        Vec3::new(120., -16., -60.),
        TONBERRY_MODEL,
    ),
];
/// Ro'Maeve courtyard corners, clear of both courtyard exits.
pub const RO_MAEVE_HOSTILES: [Hostile; 3] = [
    hostile(
        0x0107a008,
        "Cursed Puppet",
        3110,
        Vec3::new(-175., -4., 70.),
        DOLL_MODEL,
    ),
    hostile(
        0x0107a00b,
        "Cursed Puppet",
        3110,
        Vec3::new(-145., -4., 70.),
        DOLL_MODEL,
    ),
    hostile(
        0x0107a011,
        "Cursed Puppet",
        3110,
        Vec3::new(-160., -3.994, 115.),
        DOLL_MODEL,
    ),
];
/// Ro'Maeve Nightmare Vases (`zilart-working-r5`): the zone's only two owned
/// "Nightmare Vase" rows (54 and 64), on the owned Vase rig, in the
/// courtyard: one between the two low-z Cursed Puppets, one in the high-z,
/// high-x corner clear of the Hall exit.
pub const RO_MAEVE_VASES: [Hostile; 2] = [
    hostile(
        0x0107a036,
        "Nightmare Vase",
        3111,
        Vec3::new(-160., -4., 72.5),
        VASE_MODEL,
    ),
    hostile(
        0x0107a040,
        "Nightmare Vase",
        3111,
        Vec3::new(-145., -4., 110.),
        VASE_MODEL,
    ),
];
/// Ru'Aun tower room, between the spawn and the Nexus passage.
pub const RU_AUN_HOSTILES: [Hostile; 2] = [
    hostile(
        0x01082004,
        "Flamingo",
        3120,
        Vec3::new(-5., 45.013, -100.),
        BIRD_MODEL,
    ),
    hostile(
        0x01082006,
        "Flamingo",
        3120,
        Vec3::new(4., 45.013, -106.),
        BIRD_MODEL,
    ),
];
/// The authored hostile set of a zone; empty for the battlefield/story zones.
pub fn hostiles(area: u16) -> &'static [Hostile] {
    match area {
        l::DEN_OF_RANCOR => &RANCOR_HOSTILES,
        l::RO_MAEVE => &RO_MAEVE_HOSTILES,
        l::RU_AUN_GARDENS => &RU_AUN_HOSTILES,
        _ => &[],
    }
}
/// The Sanctuary of Zi'Tah (`zilart-working-r7`): its only Treant-family row,
/// Guardian Treant (row 6; no ordinary Treant rows exist in the owned table),
/// on the owned Treant rig, on the forest floor south-west of the spawn.
pub const ZITAH_HOSTILES: [Hostile; 1] = [hostile(
    0x01079006,
    "Guardian Treant",
    3160,
    Vec3::new(30., -0.3, 0.),
    TREANT_MODEL,
)];
/// Promyvion - Holla (`zilart-working-r7`): a Wanderer, a Weeper and a
/// Thinker on the Empty stand-in rig, west and south-west of the pavilion.
pub const HOLLA_HOSTILES: [Hostile; 3] = [
    hostile(
        0x01010004,
        "Wanderer",
        3170,
        Vec3::new(-140., 0., 10.),
        EMPTY_MODEL,
    ),
    hostile(
        0x01010006,
        "Weeper",
        3171,
        Vec3::new(-130., 0., -20.),
        EMPTY_MODEL,
    ),
    hostile(
        0x0101001b,
        "Thinker",
        3172,
        Vec3::new(-150., 0., -30.),
        EMPTY_MODEL,
    ),
];
/// Promyvion - Dem (`zilart-working-r7`): two Gorgers on the plaza north of
/// the entry walkway, on the Empty stand-in rig.
pub const DEM_HOSTILES: [Hostile; 2] = [
    hostile(
        0x01012017,
        "Gorger",
        3180,
        Vec3::new(0., 0., 72.),
        EMPTY_MODEL,
    ),
    hostile(
        0x0101204b,
        "Gorger",
        3180,
        Vec3::new(36., 0., 72.),
        EMPTY_MODEL,
    ),
];
/// Promyvion - Mea (`zilart-working-r7`): two Cravers on the north of the
/// pavilion island, on the Empty stand-in rig.
pub const MEA_HOSTILES: [Hostile; 2] = [
    hostile(
        0x0101400d,
        "Craver",
        3190,
        Vec3::new(-60., 0., 40.),
        EMPTY_MODEL,
    ),
    hostile(
        0x0101403a,
        "Craver",
        3190,
        Vec3::new(-30., 0., 50.),
        EMPTY_MODEL,
    ),
];
/// Behemoth's Dominion (`zilart-working-r7`): its two owned "Master Coeurl"
/// rows (24 and 28) on the existing Coeurl rig, in the snowy hollow south of
/// the spawn corridor. No other row has an inspected rig.
pub const BEHEMOTH_HOSTILES: [Hostile; 2] = [
    hostile(
        0x0107f018,
        "Master Coeurl",
        3200,
        Vec3::new(-10., 3.75, -40.),
        COEURL_MODEL,
    ),
    hostile(
        0x0107f01c,
        "Master Coeurl",
        3200,
        Vec3::new(0., 3.75, -50.),
        COEURL_MODEL,
    ),
];
/// Field hostiles added after the battlefield stage. In Ro'Maeve
/// (`zilart-working-r5`) they join the full r4 shape (field hostiles, mission
/// interactables and battlefield opponents); in [`EXTENDED_ZONES`] and
/// [`LATER_ZONES`] (`zilart-working-r7`) they are the whole population. They
/// are optional either way, so r4 and r6 stay admitted.
pub fn later_hostiles(area: u16) -> &'static [Hostile] {
    match area {
        l::RO_MAEVE => &RO_MAEVE_VASES,
        l::SANCTUARY_OF_ZITAH => &ZITAH_HOSTILES,
        l::PROMYVION_HOLLA => &HOLLA_HOSTILES,
        l::PROMYVION_DEM => &DEM_HOSTILES,
        l::PROMYVION_MEA => &MEA_HOSTILES,
        l::BEHEMOTHS_DOMINION => &BEHEMOTH_HOSTILES,
        _ => &[],
    }
}
/// The bundled Hume body (`BundledHumeHostile`), not a creature cache: the
/// explicit humanoid stand-in already used for Maat and other hostiles that
/// have no owned mob rig.
///
/// re789: the Zilart battlefield opponents below keep this catalog binding,
/// but where LandSandBoat records their look (the Antican trio 1297, 1280,
/// 1270; Kam'lanaut 799; Eald'narche 776; the Ark Angels 784 to 788; and
/// Apocalypse Nigh's pair 1309 and 779) an `entity:` row of
/// `asset_cache::monster_models` and its rig in the event creature registry
/// (`FFXI_EVENT_CREATURES`, consulted first) draw them on their own owned
/// models. Bahamut's models (1307, 1473) do not convert, so he keeps the
/// dragon stand-in.
pub const HUME_STANDIN: u64 = 0;

/// Authored battlefield opponents (from the `zilart-working-r4` stage). Each
/// is an exact owned identity and name from its battlefield zone's own
/// entity-name table, bound to an authored `zilart-enemies.txt` definition
/// (no EXP or gil), placed on collision-supported ground inside that zone.
/// They are hidden and inert until their battlefield is entered
/// (`battlefield::ZILART[..].opponents`), and only defeating them through the
/// ordinary combat round wins it. Levels, HP, damage, placements and bodies
/// are authored, not retail.
///
/// Sacrificial Chamber stand-in: Den of Rancor's southern hall, two owned
/// Tonberry rows on the Tonberry rig.
pub const RANCOR_FOES: [Hostile; 2] = [
    hostile(
        0x010a01ab,
        "Tonberry Pontifex",
        3130,
        Vec3::new(144., -16., -102.),
        TONBERRY_MODEL,
    ),
    hostile(
        0x010a01aa,
        "Tonberry Decapitator",
        3131,
        Vec3::new(150., -16., -99.),
        TONBERRY_MODEL,
    ),
];
/// Chamber of Oracles: the owned Antican trio (Centurio, Triarius,
/// Princeps). No Antica rig is cached, so they use the Hume stand-in.
pub const ORACLES_FOES: [Hostile; 3] = [
    hostile(
        0x010a8001,
        "Centurio V-III",
        3140,
        Vec3::new(-5., -0.7, -4.),
        HUME_STANDIN,
    ),
    hostile(
        0x010a8002,
        "Triarius V-VIII",
        3141,
        Vec3::new(5., -0.7, -4.),
        HUME_STANDIN,
    ),
    hostile(
        0x010a8003,
        "Princeps V-XI",
        3142,
        Vec3::new(5., -0.7, 3.),
        HUME_STANDIN,
    ),
];
/// The Celestial Nexus: Eald'narche (owned row 3) on the lower platform, on
/// the Hume stand-in.
pub const NEXUS_FOES: [Hostile; 1] = [hostile(
    0x010b5003,
    "Eald'narche",
    3150,
    Vec3::new(-76., 18.9, -28.),
    HUME_STANDIN,
)];
/// The Stellar Fulcrum (`zilart-working-r8`): Kam'lanaut, the first of the
/// three owned per-arena rows (row 1), on the Hume stand-in, at the north end
/// of the chamber floor.
pub const FULCRUM_FOES: [Hostile; 1] = [hostile(
    0x010b3001,
    "Kam'lanaut",
    3210,
    Vec3::new(4., -2.5, 42.),
    HUME_STANDIN,
)];
/// La'Loff Amphitheater (`zilart-working-r8`): the five Ark Angels, the first
/// row of each owned per-arena triple (HM 1, MR 4, EV 13, TT 16, GK 19), on
/// the Hume stand-in, in a ring on the sunken arena floor. Their pets (tiger,
/// mandragora, wyvern) are left out.
pub const LALOFF_FOES: [Hostile; 5] = [
    hostile(
        0x010b4001,
        "Ark Angel HM",
        3220,
        Vec3::new(-14., 18.717, 21.5),
        HUME_STANDIN,
    ),
    hostile(
        0x010b4004,
        "Ark Angel MR",
        3221,
        Vec3::new(-6.87, 18.717, 16.32),
        HUME_STANDIN,
    ),
    hostile(
        0x010b400d,
        "Ark Angel EV",
        3222,
        Vec3::new(-21.13, 18.717, 16.32),
        HUME_STANDIN,
    ),
    hostile(
        0x010b4010,
        "Ark Angel TT",
        3223,
        Vec3::new(-9.59, 18.717, 7.93),
        HUME_STANDIN,
    ),
    hostile(
        0x010b4013,
        "Ark Angel GK",
        3224,
        Vec3::new(-18.41, 18.717, 7.93),
        HUME_STANDIN,
    ),
];
/// Riverne - Site #B01 (`zilart-working-r8`): Bahamut (owned row 156, the
/// first of its three rows) on the lower terrace of the cliff-top island, on
/// the owned dragon rig as a labelled stand-in body.
pub const RIVERNE_FOES: [Hostile; 1] = [hostile(
    0x0101d09c,
    "Bahamut",
    3230,
    Vec3::new(-4., 0.117, -402.),
    BAHAMUT_STANDIN_MODEL,
)];
/// The authored battlefield opponents staged in a zone.
pub fn battlefield_foes(area: u16) -> &'static [Hostile] {
    match area {
        l::DEN_OF_RANCOR => &RANCOR_FOES,
        l::CHAMBER_OF_ORACLES => &ORACLES_FOES,
        l::CELESTIAL_NEXUS => &NEXUS_FOES,
        l::STELLAR_FULCRUM => &FULCRUM_FOES,
        l::LALOFF_AMPHITHEATER => &LALOFF_FOES,
        l::RIVERNE_B01 => &RIVERNE_FOES,
        // Apocalypse Nigh's pair (27R), staged in Empyreal Paradox only by a
        // `zilart-paradox.rules` catalog (`zilart_paradox::validate`).
        l::EMPYREAL_PARADOX => &crate::zilart_paradox::NIGH_FOES,
        _ => &[],
    }
}

const ENEMY_SOURCE: &str = include_str!("../content/campaign/zilart-enemies.txt");
/// Authored enemy rows for [`hostiles`], appended to `enemies::builtin`.
pub fn enemy_source() -> &'static str {
    ENEMY_SOURCE
}

/// One authored mission interactable (a story figure or zone object) in a
/// later Zilart zone. Identity, row and name come from the zone's owned
/// entity-name table; the placement is authored.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Interactable {
    /// Exact owned identity `0x010XXyyy` from the zone's entity-name table.
    pub id: u32,
    /// Owned name-table row (not always `id & 0xfff` past the first rows).
    pub row: u32,
    /// Exact owned name-table name.
    pub name: &'static str,
    /// Authored, collision-supported placement; conversion re-grounds Y.
    pub home: Vec3,
}
const fn interactable(id: u32, row: u32, name: &'static str, home: Vec3) -> Interactable {
    Interactable {
        id,
        row,
        name,
        home,
    }
}
/// Den of Rancor: the lantern tunnel's Drop Gate stands in for the way into
/// the Sacrificial Chamber (absent).
pub const RANCOR_INTERACTABLES: [Interactable; 1] = [interactable(
    0x010a01ea,
    484,
    "Drop Gate",
    Vec3::new(132., -15.998718, -20.),
)];
/// Chamber of Oracles: one Shimmering Circle (battlefield entrance) and the
/// Pedestal of Light, north of the chamber centre.
pub const ORACLES_INTERACTABLES: [Interactable; 2] = [
    interactable(
        0x010a80b3,
        175,
        "Shimmering Circle",
        Vec3::new(0., -0.6822164, 6.),
    ),
    interactable(
        0x010a80ce,
        202,
        "Pedestal of Light",
        Vec3::new(-6., -0.5923709, 4.),
    ),
];
/// Ro'Maeve: a Moongate on the courtyard's north side.
pub const RO_MAEVE_INTERACTABLES: [Interactable; 1] = [interactable(
    0x0107a10b,
    261,
    "Moongate",
    Vec3::new(-160., -4., 100.),
)];
/// Hall of the Gods: the Cermet Grate and Esha'ntarl on the walkway, and
/// both Shimmering Circles on the upper platform (Ark Angels; and the
/// Storms of Fate stand-in, since Riverne is absent).
pub const HALL_INTERACTABLES: [Interactable; 4] = [
    interactable(
        0x010fb006,
        6,
        "Cermet Grate",
        Vec3::new(0., 0.083298996, -185.),
    ),
    interactable(
        0x010fb027,
        38,
        "Esha'ntarl",
        Vec3::new(0., 0.083298996, -175.),
    ),
    interactable(
        0x010fb007,
        7,
        "Shimmering Circle",
        Vec3::new(-4., 18.900578, 140.),
    ),
    interactable(
        0x010fb008,
        8,
        "Shimmering Circle",
        Vec3::new(4., 18.900578, 140.),
    ),
];
/// Ru'Aun Gardens tower room: Aldo and the Ru'Avitau Gate by the entry,
/// Zeid and a Pincerstone (the Sealed Shrine stand-in) by the Nexus side.
pub const RU_AUN_INTERACTABLES: [Interactable; 4] = [
    interactable(0x01082175, 341, "Aldo", Vec3::new(-6., 45.012974, -86.)),
    interactable(
        0x0108214b,
        325,
        "Ru'Avitau Gate",
        Vec3::new(6., 45.012974, -86.),
    ),
    interactable(0x01082174, 340, "Zeid", Vec3::new(-6., 45.013, -118.)),
    interactable(0x0108214f, 326, "Pincerstone", Vec3::new(6., 45.013, -118.)),
];
/// The Celestial Nexus lower bridge platform, around the entry.
pub const NEXUS_INTERACTABLES: [Interactable; 3] = [
    interactable(
        0x010b5063,
        95,
        "Celestial Gate",
        Vec3::new(-86., 18.94046, -8.),
    ),
    interactable(0x010b506c, 100, "Zeid", Vec3::new(-93., 18.94046, -8.)),
    interactable(0x010b506d, 101, "Aldo", Vec3::new(-85., 18.859268, -12.4)),
];
/// The authored mission interactables of a zone.
pub fn interactables(area: u16) -> &'static [Interactable] {
    match area {
        l::DEN_OF_RANCOR => &RANCOR_INTERACTABLES,
        l::CHAMBER_OF_ORACLES => &ORACLES_INTERACTABLES,
        l::RO_MAEVE => &RO_MAEVE_INTERACTABLES,
        l::HALL_OF_THE_GODS => &HALL_INTERACTABLES,
        l::RU_AUN_GARDENS => &RU_AUN_INTERACTABLES,
        l::CELESTIAL_NEXUS => &NEXUS_INTERACTABLES,
        _ => &[],
    }
}
/// The interactable `actor` of the zone shown in `scene`, if authored.
pub fn interactable_in(scene: u64, actor: u32) -> Option<&'static Interactable> {
    let zone = zone_by_scene(scene)?;
    interactables(zone.area).iter().find(|i| i.id == actor)
}

/// One of the admitted shapes, on the verified landscape and bound to the
/// zone's owned name table: the 26Q spawn-only population; exactly the
/// zone's authored [`hostiles`] (26R; field zones only); or exactly those
/// hostiles plus its authored [`interactables`] and its
/// [`battlefield_foes`] (the battlefield stage, `zilart-working-r4`); or
/// that full shape plus exactly its [`later_hostiles`] (`zilart-working-r5`).
/// The 26S mission shape without the opponents is refused wherever the zone
/// stages a battlefield fight, since that fight could then never be won.
/// [`EXTENDED_ZONES`] and [`LATER_ZONES`] have no interactables or
/// opponents, so the spawn-only shape or exactly their [`later_hostiles`]
/// (`zilart-working-r7`) is admitted there.
pub fn validate_population(area: &crate::area::Definition) -> Result<(), String> {
    let binding = area.binding();
    let zone = zone(binding.area_ordinal).ok_or("Area is not an admitted Zilart zone")?;
    if binding.scene != zone.scene
        || binding.entity_slot != zone.entity_slot()
        || binding.entity_source != zone.entity_source
    {
        return Err(format!(
            "{} population is bound to another landscape or name table",
            zone.name
        ));
    }
    crate::landscapes::validate(area)?;
    if is_arena(zone.area) && area.actors().len() != battlefield_foes(zone.area).len() {
        return Err(format!(
            "{} population must contain exactly its battlefield opponents",
            zone.name
        ));
    }
    // re764: beside an admitted shape, only the zone's field spawns
    // (`field_spawns`, Ro'Maeve's LandSandBoat monsters), never one of the
    // authored rows.
    let authored = |id: u32| {
        hostiles(zone.area)
            .iter()
            .chain(battlefield_foes(zone.area))
            .chain(later_hostiles(zone.area))
            .any(|h| h.id == id)
            || interactables(zone.area).iter().any(|i| i.id == id)
    };
    let field = area
        .actors()
        .iter()
        .filter(|a| !authored(a.id) && crate::field_spawns::is_field_spawn(area, a.id))
        .count();
    if field > 0 && is_arena(zone.area) {
        return Err(format!("{} arena holds field spawns", zone.name));
    }
    if area.actors().len() > field {
        let expected = hostiles(zone.area);
        let mission = interactables(zone.area);
        let foes = battlefield_foes(zone.area);
        let count = area.actors().len() - field;
        let later = later_hostiles(zone.area);
        let full = expected.len() + mission.len() + foes.len();
        let extended = !later.is_empty() && count == full + later.len();
        let full = if extended { count } else { full };
        if count != full && (expected.is_empty() || count != expected.len()) {
            return Err(format!(
                "{} population must contain exactly its authored hostiles (and mission interactables with battlefield opponents)",
                zone.name
            ));
        }
        if count == full {
            for i in mission {
                let a = area
                    .actor(i.id)
                    .ok_or("Authored Zilart interactable is absent")?;
                if a.source_row != i.row
                    || a.name != i.name
                    || a.role != crate::area::Role::Interactable
                    || a.home.x != i.home.x
                    || a.home.z != i.home.z
                    || (a.home.y - i.home.y).abs() > 0.6
                    || area.actor_binding(i.id) != binding
                {
                    return Err(format!(
                        "{} interactable {:#010x} has an unknown identity/role/placement",
                        zone.name, i.id
                    ));
                }
            }
        }
        let enemies = crate::enemies::builtin()?;
        let staged = if count == full { foes } else { &[][..] };
        let added = if extended { later } else { &[][..] };
        for h in expected.iter().chain(staged).chain(added) {
            let a = area
                .actor(h.id)
                .ok_or("Authored Zilart hostile is absent")?;
            let b = area.actor_binding(h.id);
            let enemy = enemies.actor(h.id)?;
            if a.source_row != h.row
                || a.name != h.name
                || a.role != crate::area::Role::Hostile
                || a.home.x != h.home.x
                || a.home.z != h.home.z
                || (a.home.y - h.home.y).abs() > 0.6
                || b != binding
                || enemy.reference.id != h.enemy
                || !(60..=75).contains(&enemy.level)
            {
                return Err(format!(
                    "{} hostile {:#010x} has an unknown identity/role/placement/enemy",
                    zone.name, h.id
                ));
            }
        }
    }
    match area.spawn() {
        Some(s) if s.x == zone.spawn.x && s.z == zone.spawn.z => Ok(()),
        _ => Err(format!(
            "{} spawn differs from its authored entry",
            zone.name
        )),
    }
}

/// The Zilart policy needs every battlefield arena: from `zilart-working-r8`
/// the Stellar Fulcrum, Ark Angels and Storms of Fate battlefields are won
/// only by defeating their opponents in their arenas, so a catalog without
/// any one of them (with exactly its opponents) could never finish the line.
pub fn validate_arenas(areas: &[crate::area::Definition]) -> Result<(), String> {
    for zone in ARENA_ZONES {
        match areas
            .iter()
            .filter(|a| a.binding().area_ordinal == zone.area)
            .collect::<Vec<_>>()
            .as_slice()
        {
            [area] => validate_population(area)?,
            _ => {
                return Err(format!(
                    "Rise of the Zilart requires one {} battlefield arena with its opponents; preserve saves",
                    zone.name
                ))
            }
        }
    }
    Ok(())
}

/// Offline stand-in passages, both directions of six links.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Passage {
    UggalepihToRancor,
    RancorToUggalepih,
    QuicksandToOracles,
    OraclesToQuicksand,
    DelkfuttToRoMaeve,
    RoMaeveToDelkfutt,
    RoMaeveToHall,
    HallToRoMaeve,
    HallToRuAun,
    RuAunToHall,
    RuAunToNexus,
    NexusToRuAun,
}
impl Passage {
    pub const ALL: [Self; 12] = [
        Self::UggalepihToRancor,
        Self::RancorToUggalepih,
        Self::QuicksandToOracles,
        Self::OraclesToQuicksand,
        Self::DelkfuttToRoMaeve,
        Self::RoMaeveToDelkfutt,
        Self::RoMaeveToHall,
        Self::HallToRoMaeve,
        Self::HallToRuAun,
        Self::RuAunToHall,
        Self::RuAunToNexus,
        Self::NexusToRuAun,
    ];
    /// (area, scene) at the source end.
    fn source(self) -> (u16, u64) {
        match self {
            Self::UggalepihToRancor => (UGGALEPIH_AREA, UGGALEPIH_SCENE),
            Self::QuicksandToOracles => (QUICKSAND_AREA, QUICKSAND_SCENE),
            Self::DelkfuttToRoMaeve => (UPPER_DELKFUTT_AREA, UPPER_DELKFUTT_SCENE),
            Self::RancorToUggalepih => (RANCOR.area, RANCOR.scene),
            Self::OraclesToQuicksand => (ORACLES.area, ORACLES.scene),
            Self::RoMaeveToDelkfutt | Self::RoMaeveToHall => (RO_MAEVE.area, RO_MAEVE.scene),
            Self::HallToRoMaeve | Self::HallToRuAun => {
                (HALL_OF_THE_GODS.area, HALL_OF_THE_GODS.scene)
            }
            Self::RuAunToHall | Self::RuAunToNexus => (RU_AUN_GARDENS.area, RU_AUN_GARDENS.scene),
            Self::NexusToRuAun => (CELESTIAL_NEXUS.area, CELESTIAL_NEXUS.scene),
        }
    }
    pub fn source_area(self) -> u16 {
        self.source().0
    }
    pub fn source_scene(self) -> u64 {
        self.source().1
    }
    pub fn destination_area(self) -> u16 {
        self.reverse().source_area()
    }
    pub fn destination_scene(self) -> u64 {
        self.reverse().source_scene()
    }
    pub fn reverse(self) -> Self {
        match self {
            Self::UggalepihToRancor => Self::RancorToUggalepih,
            Self::RancorToUggalepih => Self::UggalepihToRancor,
            Self::QuicksandToOracles => Self::OraclesToQuicksand,
            Self::OraclesToQuicksand => Self::QuicksandToOracles,
            Self::DelkfuttToRoMaeve => Self::RoMaeveToDelkfutt,
            Self::RoMaeveToDelkfutt => Self::DelkfuttToRoMaeve,
            Self::RoMaeveToHall => Self::HallToRoMaeve,
            Self::HallToRoMaeve => Self::RoMaeveToHall,
            Self::HallToRuAun => Self::RuAunToHall,
            Self::RuAunToHall => Self::HallToRuAun,
            Self::RuAunToNexus => Self::NexusToRuAun,
            Self::NexusToRuAun => Self::RuAunToNexus,
        }
    }
    /// Passages touching `scene` at either end.
    pub fn touching(scene: u64) -> impl Iterator<Item = Self> {
        Self::ALL
            .into_iter()
            .filter(move |p| p.source_scene() == scene || p.destination_scene() == scene)
    }
    pub fn exit(self) -> Exit {
        match self {
            // Southern dead-end room of the temple corridor at x≈220 (floor
            // y=0), walking -Z. Arrival in Rancor's lantern tunnel, facing +X.
            Self::UggalepihToRancor => Exit {
                axis: Axis::Z,
                plane: -26.,
                outward: -1.,
                lateral: [216., 224.],
                height: [-1., 1.],
                arrival: Vec3::new(123., -16.1, -20.),
                heading: FRAC_PI_2,
                yaw: FRAC_PI_2,
            },
            // West end of Rancor's lantern tunnel (floor y≈-15.4), walking -X.
            // Arrival back in the temple corridor, facing north (+Z).
            Self::RancorToUggalepih => Exit {
                axis: Axis::X,
                plane: 106.,
                outward: -1.,
                lateral: [-24., -16.],
                height: [-17.5, -13.5],
                arrival: Vec3::new(220., 0., -12.),
                heading: 0.,
                yaw: 0.,
            },
            // Northern dead end of the entry tunnel at x≈580 (floor y=8),
            // walking +Z. Arrival in the oracle chamber, facing the dais (+Z).
            Self::QuicksandToOracles => Exit {
                axis: Axis::Z,
                plane: -360.5,
                outward: 1.,
                lateral: [576., 584.],
                height: [7., 9.],
                arrival: Vec3::new(0., 0., -12.),
                heading: 0.,
                yaw: 0.,
            },
            // Top of the chamber's ramp to the carved doorway (floor y=2.5),
            // walking -Z. Arrival back in the Quicksand tunnel, facing -Z.
            Self::OraclesToQuicksand => Exit {
                axis: Axis::Z,
                plane: -38.,
                outward: -1.,
                lateral: [-3., 3.],
                height: [1.5, 3.5],
                arrival: Vec3::new(580., 8., -370.),
                heading: PI,
                yaw: PI,
            },
            // Northern corridor end off the top-floor hall (floor y=144),
            // walking -Z. Arrival in Ro'Maeve's courtyard, facing +X.
            Self::DelkfuttToRoMaeve => Exit {
                axis: Axis::Z,
                plane: -25.,
                outward: -1.,
                lateral: [-306., -290.],
                height: [143., 145.],
                arrival: Vec3::new(-170., -4., 90.),
                heading: FRAC_PI_2,
                yaw: -std::f32::consts::FRAC_PI_2,
            },
            // West side of the courtyard (floor y=-4), walking -X. Arrival
            // back in the tower's top-floor corridor, facing the hall (+Z).
            Self::RoMaeveToDelkfutt => Exit {
                axis: Axis::X,
                plane: -178.,
                outward: -1.,
                lateral: [86., 94.],
                height: [-5., -3.],
                arrival: Vec3::new(-299., 144., -12.),
                heading: 0.,
                yaw: std::f32::consts::PI,
            },
            // East side of the courtyard (floor y=-4), walking +X. Arrival on
            // the Hall of the Gods walkway, facing up the walkway (+Z).
            Self::RoMaeveToHall => Exit {
                axis: Axis::X,
                plane: -140.,
                outward: 1.,
                lateral: [88., 96.],
                height: [-5., -3.],
                arrival: Vec3::new(0., 0.1, -199.),
                heading: 0.,
                yaw: 0.,
            },
            // Southern entrance corridor of the walkway (floor y=0.1), walking
            // -Z. Arrival back in the Ro'Maeve courtyard, facing -X.
            Self::HallToRoMaeve => Exit {
                axis: Axis::Z,
                plane: -221.,
                outward: -1.,
                lateral: [-3.5, 3.5],
                height: [-0.9, 1.1],
                arrival: Vec3::new(-148., -4., 92.),
                heading: -FRAC_PI_2,
                yaw: -FRAC_PI_2,
            },
            // Northern end of the upper platform (floor y=18.6), walking +Z.
            // Arrival in the Ru'Aun tower room, facing south (-Z).
            Self::HallToRuAun => Exit {
                axis: Axis::Z,
                plane: 163.,
                outward: 1.,
                lateral: [-6., 6.],
                height: [17.6, 19.6],
                arrival: Vec3::new(0., 45., -80.),
                heading: PI,
                yaw: PI,
            },
            // North wall of the tower room (floor y=45), walking +Z. Arrival
            // back on the Hall's upper platform, facing the walkway (-Z).
            Self::RuAunToHall => Exit {
                axis: Axis::Z,
                plane: -69.,
                outward: 1.,
                lateral: [-9., 9.],
                height: [44., 46.],
                arrival: Vec3::new(0., 18.9, 130.),
                heading: PI,
                yaw: PI,
            },
            // Southern hall of the tower (floor y=44), walking -Z. Arrival on
            // the Nexus upper bridge, facing east (+X).
            Self::RuAunToNexus => Exit {
                axis: Axis::Z,
                plane: -150.,
                outward: -1.,
                lateral: [-9., 9.],
                height: [43., 45.],
                arrival: Vec3::new(-110., 25.5, -26.),
                heading: FRAC_PI_2,
                yaw: -std::f32::consts::FRAC_PI_2,
            },
            // Western run of the upper bridge (floor y=25.5), walking -X.
            // Arrival back in the Ru'Aun tower, facing the room (+Z).
            Self::NexusToRuAun => Exit {
                axis: Axis::X,
                plane: -120.,
                outward: -1.,
                lateral: [-28.5, -23.5],
                height: [24.5, 26.5],
                arrival: Vec3::new(0., 45., -124.),
                heading: 0.,
                yaw: std::f32::consts::PI,
            },
        }
    }
    /// The exact `FFXI_CONNECTIONS_V1/V2` walking row for this direction.
    pub fn row(self) -> String {
        self.exit()
            .row(self.source_scene(), self.destination_scene())
    }
    /// The arrival must not sit on the source side of the reverse exit, so an
    /// arriving player cannot be bounced straight back.
    pub fn arrival_clear_of_return(self) -> bool {
        self.exit().arrival_clear_of(self.reverse().exit())
    }
}

/// Offline stand-in passages for [`EXTENDED_ZONES`], both directions of four
/// links. Like [`Passage`] they are pairs of walking exits whose planes and
/// arrival poses were chosen from collision-supported samples of the baked
/// landscapes, not decoded retail zone lines:
/// - Ro'Maeve ↔ The Sanctuary of Zi'Tah is the retail neighbour pair; the
///   Ro'Maeve end is the low pocket north of the courtyard and the Zi'Tah end
///   is open forest floor north of the spawn.
/// - Retail enters each Promyvion from the Hall of Transference behind a Crag
///   (Holla in La Theine Plateau, Dem in Konschtat Highlands, Mea in Tahrongi
///   Canyon), and none of those is in this engine. The stand-ins leave from
///   open, level ground of those three field zones, away from their authored
///   actors and existing exits, and arrive beside each maze's entry spawn; the
///   return exits are island edges or a walkway's dead end near that spawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExtendedPassage {
    RoMaeveToZitah,
    ZitahToRoMaeve,
    LaTheineToHolla,
    HollaToLaTheine,
    KonschtatToDem,
    DemToKonschtat,
    TahrongiToMea,
    MeaToTahrongi,
}
impl ExtendedPassage {
    pub const ALL: [Self; 8] = [
        Self::RoMaeveToZitah,
        Self::ZitahToRoMaeve,
        Self::LaTheineToHolla,
        Self::HollaToLaTheine,
        Self::KonschtatToDem,
        Self::DemToKonschtat,
        Self::TahrongiToMea,
        Self::MeaToTahrongi,
    ];
    /// (area, scene) at the source end.
    fn source(self) -> (u16, u64) {
        match self {
            Self::RoMaeveToZitah => (RO_MAEVE.area, RO_MAEVE.scene),
            Self::ZitahToRoMaeve => (ZITAH.area, ZITAH.scene),
            Self::LaTheineToHolla => (LA_THEINE_AREA, LA_THEINE_SCENE),
            Self::HollaToLaTheine => (HOLLA.area, HOLLA.scene),
            Self::KonschtatToDem => (KONSCHTAT_AREA, KONSCHTAT_SCENE),
            Self::DemToKonschtat => (DEM.area, DEM.scene),
            Self::TahrongiToMea => (TAHRONGI_AREA, TAHRONGI_SCENE),
            Self::MeaToTahrongi => (MEA.area, MEA.scene),
        }
    }
    pub fn source_area(self) -> u16 {
        self.source().0
    }
    pub fn source_scene(self) -> u64 {
        self.source().1
    }
    pub fn destination_area(self) -> u16 {
        self.reverse().source_area()
    }
    pub fn destination_scene(self) -> u64 {
        self.reverse().source_scene()
    }
    pub fn reverse(self) -> Self {
        match self {
            Self::RoMaeveToZitah => Self::ZitahToRoMaeve,
            Self::ZitahToRoMaeve => Self::RoMaeveToZitah,
            Self::LaTheineToHolla => Self::HollaToLaTheine,
            Self::HollaToLaTheine => Self::LaTheineToHolla,
            Self::KonschtatToDem => Self::DemToKonschtat,
            Self::DemToKonschtat => Self::KonschtatToDem,
            Self::TahrongiToMea => Self::MeaToTahrongi,
            Self::MeaToTahrongi => Self::TahrongiToMea,
        }
    }
    /// Passages touching `scene` at either end.
    pub fn touching(scene: u64) -> impl Iterator<Item = Self> {
        Self::ALL
            .into_iter()
            .filter(move |p| p.source_scene() == scene || p.destination_scene() == scene)
    }
    pub fn exit(self) -> Exit {
        match self {
            // Low pocket north of the courtyard (floor y=-4.8), walking +Z.
            // Arrival on the Zi'Tah forest floor, facing south (-Z).
            Self::RoMaeveToZitah => Exit {
                axis: Axis::Z,
                plane: 129.,
                outward: 1.,
                lateral: [-162., -152.],
                height: [-5.8, -3.8],
                arrival: Vec3::new(54., -0.46, 34.),
                heading: PI,
                yaw: PI,
            },
            // Forest floor north of the spawn (floor y≈-0.4), walking +Z.
            // Arrival back in Ro'Maeve's northern pocket, facing the
            // courtyard (-Z).
            Self::ZitahToRoMaeve => Exit {
                axis: Axis::Z,
                plane: 44.,
                outward: 1.,
                lateral: [46., 58.],
                height: [-1.4, 0.6],
                arrival: Vec3::new(-154., -4.8, 126.),
                heading: PI,
                yaw: PI,
            },
            // Open meadow south of the corridor below the Ronfaure gate
            // (floor y≈1), walking -Z. Arrival on Holla's entry island,
            // facing away from its edge (-X).
            Self::LaTheineToHolla => Exit {
                axis: Axis::Z,
                plane: 560.,
                outward: -1.,
                lateral: [-630., -620.],
                height: [0., 2.],
                arrival: Vec3::new(-113., 0., 12.),
                heading: -FRAC_PI_2,
                yaw: std::f32::consts::FRAC_PI_2,
            },
            // East edge of the entry island (floor y=0), walking +X. Arrival
            // back on the La Theine meadow, facing north (+Z).
            Self::HollaToLaTheine => Exit {
                axis: Axis::X,
                plane: -106.,
                outward: 1.,
                lateral: [4., 14.],
                height: [-1., 1.],
                arrival: Vec3::new(-625., 0.65, 572.),
                heading: 0.,
                yaw: std::f32::consts::PI,
            },
            // Southern valley floor (y≈-73), walking -Z. Arrival on Dem's
            // entry walkway, facing the plaza (+Z).
            Self::KonschtatToDem => Exit {
                axis: Axis::Z,
                plane: 660.,
                outward: -1.,
                lateral: [-206., -194.],
                height: [-74., -72.],
                arrival: Vec3::new(19., 0., 27.),
                heading: 0.,
                yaw: std::f32::consts::PI,
            },
            // South dead end of the entry walkway (floor y=0), walking -Z.
            // Arrival back on the Konschtat valley floor, facing north (+Z).
            Self::DemToKonschtat => Exit {
                axis: Axis::Z,
                plane: 21.,
                outward: -1.,
                lateral: [13., 25.],
                height: [-1., 1.],
                arrival: Vec3::new(-200., -72.2, 672.),
                heading: 0.,
                yaw: std::f32::consts::PI,
            },
            // Level canyon floor south-west of the spawn ravine (y≈-24.9),
            // walking -Z. Arrival on Mea's pavilion island, facing north-north-east
            // (re730: away from the return plane, clear of the pavilion's wall).
            Self::TahrongiToMea => Exit {
                axis: Axis::Z,
                plane: 436.,
                outward: -1.,
                lateral: [-344., -332.],
                height: [-25.9, -23.9],
                arrival: Vec3::new(-44., 0., -8.),
                heading: 0.2617994,
                yaw: -2.8797932,
            },
            // South edge of the pavilion island (floor y=0), walking -Z.
            // Arrival back on the Tahrongi canyon floor, facing north (+Z).
            Self::MeaToTahrongi => Exit {
                axis: Axis::Z,
                plane: -16.,
                outward: -1.,
                lateral: [-48., -36.],
                height: [-1., 1.],
                arrival: Vec3::new(-338., -23.875, 452.),
                heading: 0.,
                yaw: std::f32::consts::PI,
            },
        }
    }
    /// The exact `FFXI_CONNECTIONS_V1/V2` walking row for this direction.
    pub fn row(self) -> String {
        self.exit()
            .row(self.source_scene(), self.destination_scene())
    }
    /// The arrival must not sit on the source side of the reverse exit.
    pub fn arrival_clear_of_return(self) -> bool {
        self.exit().arrival_clear_of(self.reverse().exit())
    }
}

/// Offline stand-in passages for [`LATER_ZONES`], both directions of one
/// link: Qufim Island ↔ Behemoth's Dominion, the retail neighbour pair. Like
/// [`Passage`] they are pairs of walking exits whose planes and arrival poses
/// were chosen from collision-supported samples of the baked landscapes, not
/// decoded retail zone lines. The Qufim end is the narrow northbound
/// passage off the level hollow north of the Jeuno canyon; the Behemoth end is
/// the snowy corridor west of the spawn, short of the tiled field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LaterPassage {
    QufimToBehemoth,
    BehemothToQufim,
}
impl LaterPassage {
    pub const ALL: [Self; 2] = [Self::QufimToBehemoth, Self::BehemothToQufim];
    /// (area, scene) at the source end.
    fn source(self) -> (u16, u64) {
        match self {
            Self::QufimToBehemoth => (QUFIM_AREA, QUFIM_SCENE),
            Self::BehemothToQufim => (BEHEMOTH.area, BEHEMOTH.scene),
        }
    }
    pub fn source_area(self) -> u16 {
        self.source().0
    }
    pub fn source_scene(self) -> u64 {
        self.source().1
    }
    pub fn destination_area(self) -> u16 {
        self.reverse().source_area()
    }
    pub fn destination_scene(self) -> u64 {
        self.reverse().source_scene()
    }
    pub fn reverse(self) -> Self {
        match self {
            Self::QufimToBehemoth => Self::BehemothToQufim,
            Self::BehemothToQufim => Self::QufimToBehemoth,
        }
    }
    /// Passages touching `scene` at either end.
    pub fn touching(scene: u64) -> impl Iterator<Item = Self> {
        Self::ALL
            .into_iter()
            .filter(move |p| p.source_scene() == scene || p.destination_scene() == scene)
    }
    pub fn exit(self) -> Exit {
        match self {
            // Narrow northbound passage off Qufim's level hollow (floor
            // y≈-18.5), walking +Z. Arrival on Behemoth's spawn corridor,
            // facing east toward the spawn (+X).
            Self::QufimToBehemoth => Exit {
                axis: Axis::Z,
                plane: -118.,
                outward: 1.,
                lateral: [216., 224.],
                height: [-19.5, -17.5],
                arrival: Vec3::new(-30., 3.69, 8.),
                heading: FRAC_PI_2,
                yaw: FRAC_PI_2,
            },
            // Spawn corridor west of the spawn (floor y≈3.6), walking -X.
            // Arrival back in the Qufim hollow, facing the passage (+Z).
            Self::BehemothToQufim => Exit {
                axis: Axis::X,
                plane: -40.,
                outward: -1.,
                lateral: [2., 12.],
                height: [2.6, 4.6],
                arrival: Vec3::new(204., -20., -162.),
                heading: 0.,
                yaw: 0.,
            },
        }
    }
    /// The exact `FFXI_CONNECTIONS_V1/V2` walking row for this direction.
    pub fn row(self) -> String {
        self.exit()
            .row(self.source_scene(), self.destination_scene())
    }
    /// The arrival must not sit on the source side of the reverse exit.
    pub fn arrival_clear_of_return(self) -> bool {
        self.exit().arrival_clear_of(self.reverse().exit())
    }
}

/// The typed passages between each battlefield arena ([`ARENA_ZONES`]) and
/// the zone holding its existing entrance, both directions: Upper Delkfutt's
/// Tower (the Elevator) ↔ The Stellar Fulcrum, and Hall of the Gods (its two
/// Shimmering Circles) ↔ La'Loff Amphitheater and ↔ Riverne - Site #B01.
/// Like [`Passage`] they are walking-exit rows whose planes and arrival poses
/// were chosen from collision-supported samples of the baked landscapes, not
/// decoded retail zone lines; they also give each arena its outward and return
/// catalog connection. They are not walked: the host takes them itself for an
/// open battlefield ([`battlefield_transfer`]) through its ordinary
/// live-exit crossing, and refuses a crossing on foot
/// ([`arena_passage_blocker`]). The arrivals are the battlefield's entry pose
/// and, on the way back, a pose beside the entrance.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArenaPassage {
    DelkfuttToFulcrum,
    FulcrumToDelkfutt,
    HallToLaLoff,
    LaLoffToHall,
    HallToRiverne,
    RiverneToHall,
}
impl ArenaPassage {
    pub const ALL: [Self; 6] = [
        Self::DelkfuttToFulcrum,
        Self::FulcrumToDelkfutt,
        Self::HallToLaLoff,
        Self::LaLoffToHall,
        Self::HallToRiverne,
        Self::RiverneToHall,
    ];
    /// (area, scene) at the source end.
    fn source(self) -> (u16, u64) {
        match self {
            Self::DelkfuttToFulcrum => (UPPER_DELKFUTT_AREA, UPPER_DELKFUTT_SCENE),
            Self::HallToLaLoff | Self::HallToRiverne => {
                (HALL_OF_THE_GODS.area, HALL_OF_THE_GODS.scene)
            }
            Self::FulcrumToDelkfutt => (STELLAR_FULCRUM.area, STELLAR_FULCRUM.scene),
            Self::LaLoffToHall => (LALOFF_AMPHITHEATER.area, LALOFF_AMPHITHEATER.scene),
            Self::RiverneToHall => (RIVERNE_B01.area, RIVERNE_B01.scene),
        }
    }
    pub fn source_area(self) -> u16 {
        self.source().0
    }
    pub fn source_scene(self) -> u64 {
        self.source().1
    }
    pub fn destination_area(self) -> u16 {
        self.reverse().source_area()
    }
    pub fn destination_scene(self) -> u64 {
        self.reverse().source_scene()
    }
    pub fn reverse(self) -> Self {
        match self {
            Self::DelkfuttToFulcrum => Self::FulcrumToDelkfutt,
            Self::FulcrumToDelkfutt => Self::DelkfuttToFulcrum,
            Self::HallToLaLoff => Self::LaLoffToHall,
            Self::LaLoffToHall => Self::HallToLaLoff,
            Self::HallToRiverne => Self::RiverneToHall,
            Self::RiverneToHall => Self::HallToRiverne,
        }
    }
    /// Whether this direction leads from the entrance zone into the arena.
    pub fn inward(self) -> bool {
        is_arena(self.destination_area())
    }
    /// The arena this passage serves.
    pub fn arena(self) -> u16 {
        if self.inward() {
            self.destination_area()
        } else {
            self.source_area()
        }
    }
    /// Passages touching `scene` at either end.
    pub fn touching(scene: u64) -> impl Iterator<Item = Self> {
        Self::ALL
            .into_iter()
            .filter(move |p| p.source_scene() == scene || p.destination_scene() == scene)
    }
    pub fn exit(self) -> Exit {
        match self {
            // The Elevator's ledge (floor y=144) north of the Elevator, walking
            // +Z. Arrival on the Fulcrum's chamber floor, facing Kam'lanaut
            // (+Z).
            Self::DelkfuttToFulcrum => Exit {
                axis: Axis::Z,
                plane: 24.,
                outward: 1.,
                lateral: [-309., -305.],
                height: [143., 145.],
                arrival: Vec3::new(0., -2.5, 30.),
                heading: 0.,
                yaw: std::f32::consts::PI,
            },
            // The entry walkway south of the chamber (floor y=0), walking -Z.
            // Arrival in the tower corridor south of the Elevator, facing
            // away from it (re730: south-south-west, down the corridor).
            Self::FulcrumToDelkfutt => Exit {
                axis: Axis::Z,
                plane: 12.,
                outward: -1.,
                lateral: [-2., 2.],
                height: [-1., 1.],
                arrival: Vec3::new(-312., 144.027, 12.),
                heading: -2.8797932,
                yaw: 0.2617994,
            },
            // West edge of the Hall's upper platform beside the first circle
            // (floor y=18.65), walking -X. Arrival on the ring above the
            // amphitheater floor, facing the Ark Angels (+Z).
            Self::HallToLaLoff => Exit {
                axis: Axis::X,
                plane: -14.,
                outward: -1.,
                lateral: [139., 147.],
                height: [17.6, 19.6],
                arrival: Vec3::new(-12., 20.164, -4.),
                heading: 0.,
                yaw: std::f32::consts::PI,
            },
            // South edge of the upper landing (floor y=45.5), walking -Z.
            // Arrival beside the first Shimmering Circle, facing away from it
            // (re730: east-south-east, along the ring).
            Self::LaLoffToHall => Exit {
                axis: Axis::Z,
                plane: -62.,
                outward: -1.,
                lateral: [-4., 2.],
                height: [44.5, 46.5],
                arrival: Vec3::new(-4., 18.897, 134.),
                heading: 1.8325957,
                yaw: -1.3089969,
            },
            // East edge of the Hall's upper platform beside the second circle
            // (floor y=18.65), walking +X. Arrival on the island's lower
            // terrace near its spawn, facing away from the Hall's plane
            // (re730: west-north-west).
            Self::HallToRiverne => Exit {
                axis: Axis::X,
                plane: 14.,
                outward: 1.,
                lateral: [139., 147.],
                height: [17.6, 19.6],
                arrival: Vec3::new(4., -0.625, -391.),
                heading: -std::f32::consts::FRAC_PI_3,
                yaw: 2.0943952,
            },
            // East edge of the island's lower terrace (floor y≈-1), walking
            // +X. Arrival beside the second Shimmering Circle, facing away
            // from it (re730: west-south-west, along the ring).
            Self::RiverneToHall => Exit {
                axis: Axis::X,
                plane: 14.,
                outward: 1.,
                lateral: [-404., -396.],
                height: [-2., 0.],
                arrival: Vec3::new(4., 18.897, 134.),
                heading: -1.8325957,
                yaw: 1.3089969,
            },
        }
    }
    /// The exact `FFXI_CONNECTIONS_V1/V2` walking row for this direction.
    pub fn row(self) -> String {
        self.exit()
            .row(self.source_scene(), self.destination_scene())
    }
    /// The arrival must not sit on the source side of the reverse exit.
    pub fn arrival_clear_of_return(self) -> bool {
        self.exit().arrival_clear_of(self.reverse().exit())
    }
}

/// The arena passage the host takes on its own for the character standing in
/// `area`, given its battlefield record: into the open battlefield's arena
/// from that battlefield's entrance zone, or back out of an arena whose
/// battlefield is not open (won, lost or timed out). `None` everywhere else.
/// The host only takes it while a crossing is otherwise allowed (standing,
/// not in combat, conversation closed), so a knocked-out player stays until
/// raised or returned home.
pub fn battlefield_transfer(
    area: u16,
    fields: &crate::battlefield::Record,
) -> Option<ArenaPassage> {
    let open = fields.active().and_then(|(b, _)| b.arena);
    ArenaPassage::ALL.into_iter().find(|p| {
        if p.inward() {
            p.source_area() == area && open == Some(p.destination_area())
        } else {
            p.source_area() == area && open != Some(area)
        }
    })
}

/// Walking across an arena passage on foot is refused: the arena opens only
/// through its battlefield's entrance, and its battlefield keeps the player
/// until it is won or lost (the host then takes the passage back itself).
pub fn arena_passage_blocker(
    source: u64,
    destination: u64,
    fields: &crate::battlefield::Record,
) -> Option<&'static str> {
    let p = ArenaPassage::ALL
        .into_iter()
        .find(|p| p.source_scene() == source && p.destination_scene() == destination)?;
    if p.inward() {
        Some("This battlefield opens only through its entrance; examine it to enter.")
    } else if fields.active().and_then(|(b, _)| b.arena) == Some(p.arena()) {
        Some("The battlefield holds you until it is won or lost.")
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::area::{Actor, Binding, Definition, Role};

    fn population(zone: Zone) -> Definition {
        let binding = Binding {
            scene: zone.scene,
            area_ordinal: zone.area,
            entity_slot: zone.entity_slot(),
            entity_source: zone.entity_source,
            area_source: 1,
        };
        Definition::new_with_spawn(binding, vec![], zone.spawn).unwrap()
    }

    #[test]
    fn zones_match_the_verified_registry_after_norg() {
        let start = crate::landscapes::WORKING_CATALOG_AREAS + 1;
        for (i, z) in ZONES.into_iter().enumerate() {
            let v = crate::landscapes::VERIFIED[start + i];
            assert_eq!((z.area, z.scene), (v.area, v.scene), "{}", z.name);
            assert_eq!(zone(z.area), Some(z));
            assert_eq!(zone_by_scene(z.scene), Some(z));
            assert!(z.spawn.is_finite());
            assert!(ZONES.iter().filter(|o| o.stem == z.stem).count() == 1);
            validate_population(&population(z)).unwrap();
        }
        for (area, scene) in [
            (UGGALEPIH_AREA, UGGALEPIH_SCENE),
            (QUICKSAND_AREA, QUICKSAND_SCENE),
            (UPPER_DELKFUTT_AREA, UPPER_DELKFUTT_SCENE),
        ] {
            assert!(crate::landscapes::working_catalog()
                .iter()
                .any(|v| v.area == area && v.scene == scene));
        }
        assert_eq!(zone(crate::norg::AREA), None);
    }

    #[test]
    fn population_rejects_actors_foreign_bindings_or_moved_spawns() {
        let good = population(RU_AUN_GARDENS);
        let mut b = good.binding();
        b.scene = HALL_OF_THE_GODS.scene;
        assert!(validate_population(
            &Definition::new_with_spawn(b, vec![], RU_AUN_GARDENS.spawn).unwrap()
        )
        .is_err());
        let mut b = good.binding();
        b.entity_source ^= 1;
        assert!(validate_population(
            &Definition::new_with_spawn(b, vec![], RU_AUN_GARDENS.spawn).unwrap()
        )
        .is_err());
        let moved = RU_AUN_GARDENS.spawn + Vec3::X;
        assert!(validate_population(
            &Definition::new_with_spawn(good.binding(), vec![], moved).unwrap()
        )
        .is_err());
        let hostile = Actor {
            id: 0x01082000 | 284,
            source_row: 284,
            name: "Genbu".into(),
            home: RU_AUN_GARDENS.spawn,
            radius: 0.3,
            height: 1.8,
            role: Role::Hostile,
        };
        assert!(validate_population(
            &Definition::new_with_spawn(good.binding(), vec![hostile], RU_AUN_GARDENS.spawn)
                .unwrap()
        )
        .is_err());
    }

    fn populated(zone: Zone, edit: &dyn Fn(&mut Vec<Actor>)) -> Result<(), String> {
        let mut actors = hostiles(zone.area)
            .iter()
            .map(|h| Actor {
                id: h.id,
                source_row: h.row,
                name: h.name.into(),
                home: h.home,
                radius: 0.3,
                height: 1.8,
                role: Role::Hostile,
            })
            .collect::<Vec<_>>();
        edit(&mut actors);
        validate_population(&Definition::new_with_spawn(
            population(zone).binding(),
            actors,
            zone.spawn,
        )?)
    }

    /// re764: Ro'Maeve's LandSandBoat field spawns go beside its admitted
    /// shapes (spawn-only and the authored hostiles); a foreign actor, or an
    /// authored row missing, is still refused.
    #[test]
    fn ro_maeve_admits_its_field_spawns_beside_an_admitted_shape() {
        let fields: Vec<Actor> = crate::field_spawns::zone_spawns(RO_MAEVE.area)
            .map(|s| Actor {
                id: s.id,
                source_row: s.source_row,
                name: s.name.clone(),
                home: s.home,
                radius: s.radius,
                height: s.height,
                role: Role::Hostile,
            })
            .collect();
        assert!(fields.len() > 90, "{}", fields.len());
        populated(RO_MAEVE, &|a| a.extend(fields.iter().cloned())).unwrap();
        let spawn_only = population(RO_MAEVE);
        let grown = crate::field_spawns::extend(&spawn_only).unwrap().unwrap();
        validate_population(&grown).unwrap();
        assert!(populated(RO_MAEVE, &|a| {
            a.extend(fields.iter().cloned());
            a.remove(0);
        })
        .is_err());
        assert!(populated(RO_MAEVE, &|a| {
            a.extend(fields.iter().cloned());
            a.last_mut().unwrap().name = "Mimic".into();
        })
        .is_err());
    }

    #[test]
    fn authored_hostiles_are_owned_rows_bound_to_zilart_enemies() {
        let enemies = crate::enemies::builtin().unwrap();
        let mut ids = std::collections::BTreeSet::new();
        for z in ZONES {
            let list = hostiles(z.area);
            let field = matches!(z.area, l::DEN_OF_RANCOR | l::RO_MAEVE | l::RU_AUN_GARDENS);
            assert_eq!(!list.is_empty(), field, "{}", z.name);
            assert!(list.len() <= 6, "{}", z.name);
            let later = later_hostiles(z.area);
            assert_eq!(!later.is_empty(), z.area == l::RO_MAEVE, "{}", z.name);
            for (n, h) in later.iter().enumerate() {
                // Same spacing rules as the 26R field hostiles.
                for other in list.iter().chain(&later[..n]) {
                    assert!(
                        h.home.distance(other.home) >= 8.,
                        "{} by {}",
                        h.name,
                        other.name
                    );
                }
                for i in interactables(z.area) {
                    assert!(h.home.distance(i.home) >= 8., "{} by {}", h.name, i.name);
                }
                for o in battlefield_foes(z.area) {
                    assert!(h.home.distance(o.home) >= 12., "{} by {}", h.name, o.name);
                }
                for p in Passage::touching(z.scene) {
                    let e = p.exit();
                    if p.destination_scene() == z.scene {
                        assert!(e.arrival.distance(h.home) >= 12., "{} {p:?}", h.name);
                    }
                    if p.source_scene() == z.scene {
                        let (along, across) = match e.axis {
                            Axis::X => (h.home.x, h.home.z),
                            Axis::Z => (h.home.z, h.home.x),
                        };
                        assert!(
                            (along - e.plane).abs() >= 8.
                                || across < e.lateral[0] - 8.
                                || across > e.lateral[1] + 8.,
                            "{} {p:?}",
                            h.name
                        );
                    }
                }
                assert_eq!(h.name, "Nightmare Vase");
                assert_eq!(h.model, VASE_MODEL);
            }
            for h in list.iter().chain(later) {
                assert!(ids.insert(h.id), "{:#010x}", h.id);
                assert_eq!(h.id >> 12, 0x01000 | u32::from(z.area), "{}", h.name);
                assert_eq!(h.row, h.id & 0xfff);
                assert!(h.row > 3 && h.home.is_finite());
                // Away from the authored entry so arrival is not an ambush.
                assert!(h.home.distance(z.spawn) >= 15., "{}", h.name);
                let e = enemies.actor(h.id).unwrap();
                assert_eq!(e.reference.id, h.enemy);
                assert_eq!(e.reference.revision, 1);
                assert!((60..=75).contains(&e.level), "{}", h.name);
                assert!(
                    e.key.starts_with("zilart.")
                        && e.base_exp > 0
                        && e.gil == 40 * u32::from(e.level)
                );
                assert!(
                    [
                        TONBERRY_MODEL,
                        DOLL_MODEL,
                        BAT_MODEL,
                        BIRD_MODEL,
                        VASE_MODEL
                    ]
                    .contains(&h.model),
                    "{}",
                    h.name
                );
            }
        }
        assert_eq!(ids.len(), 11);
        // The r7 field hostiles of the extended zones and Behemoth's Dominion.
        for z in EXTENDED_ZONES.into_iter().chain(LATER_ZONES) {
            for h in later_hostiles(z.area) {
                assert!(ids.insert(h.id), "{:#010x}", h.id);
                assert_eq!(h.id >> 12, 0x01000 | u32::from(z.area), "{}", h.name);
                assert_eq!(h.row, h.id & 0xfff);
                assert!(h.row > 3 && h.home.is_finite());
                let e = enemies.actor(h.id).unwrap();
                assert_eq!((e.reference.id, e.reference.revision), (h.enemy, 1));
                assert!((65..=75).contains(&e.level), "{}", h.name);
                assert!(
                    e.key.starts_with("zilart.")
                        && e.base_exp > 0
                        && e.gil == 40 * u32::from(e.level)
                );
                assert!([TREANT_MODEL, EMPTY_MODEL, COEURL_MODEL].contains(&h.model));
            }
        }
        assert_eq!(ids.len(), 21);
        // Every authored spawn row belongs to one listed hostile, and no
        // other packet binds these actors.
        let spawns = enemy_source()
            .lines()
            .filter(|l| l.starts_with("spawn "))
            .map(|l| {
                let f = l.split_whitespace().collect::<Vec<_>>();
                (
                    f[1].parse::<u16>().unwrap(),
                    u32::from_str_radix(f[2].trim_start_matches("0x"), 16).unwrap(),
                    f[3].parse::<u32>().unwrap(),
                )
            })
            .collect::<Vec<_>>();
        let foes = ZONES
            .iter()
            .chain(&ARENA_ZONES)
            .map(|z| battlefield_foes(z.area).len())
            .sum::<usize>();
        // 27R: Apocalypse Nigh's pair in Empyreal Paradox (a Promathia zone).
        assert_eq!(
            battlefield_foes(l::EMPYREAL_PARADOX),
            crate::zilart_paradox::NIGH_FOES
        );
        let foes = foes + crate::zilart_paradox::NIGH_FOES.len();
        assert_eq!(spawns.len(), ids.len() + foes);
        for (area, id, enemy) in spawns {
            assert!(hostiles(area)
                .iter()
                .chain(battlefield_foes(area))
                .chain(later_hostiles(area))
                .any(|h| h.id == id && h.enemy == enemy));
        }
        assert!(crate::enemies::Catalog::parse(enemy_source()).is_ok());
    }

    #[test]
    fn battlefield_foes_are_owned_rows_bound_to_their_battlefields() {
        let enemies = crate::enemies::builtin().unwrap();
        let mut ids = std::collections::BTreeSet::new();
        for z in ZONES.into_iter().chain(ARENA_ZONES) {
            let list = battlefield_foes(z.area);
            for (n, o) in list.iter().enumerate() {
                assert!(ids.insert(o.id), "{:#010x}", o.id);
                assert_eq!(o.id >> 12, 0x01000 | u32::from(z.area), "{}", o.name);
                assert_eq!(o.row, o.id & 0xfff);
                assert!(o.row > 0 && o.home.is_finite());
                assert!(o.home.distance(z.spawn) >= 5., "{}", o.name);
                for h in hostiles(z.area) {
                    assert!(o.home.distance(h.home) >= 12., "{} by {}", o.name, h.name);
                }
                for i in interactables(z.area) {
                    assert!(o.home.distance(i.home) >= 4., "{} by {}", o.name, i.name);
                }
                for other in &list[..n] {
                    assert!(o.home.distance(other.home) >= 4., "{}", o.name);
                }
                let e = enemies.actor(o.id).unwrap();
                assert_eq!((e.reference.id, e.reference.revision), (o.enemy, 1));
                assert!((60..=75).contains(&e.level), "{}", o.name);
                // Battlefield foes pay no ordinary EXP or gil.
                assert!(e.key.starts_with("zilart.bf.") && e.base_exp == 0 && e.gil == 0);
                assert!([TONBERRY_MODEL, HUME_STANDIN, BAHAMUT_STANDIN_MODEL].contains(&o.model));
                // Each belongs to exactly one fought battlefield, entered in
                // this zone or staged in this arena.
                let fields = crate::battlefield::ZILART
                    .iter()
                    .filter(|b| b.opponents.iter().any(|x| x == o))
                    .collect::<Vec<_>>();
                assert_eq!(fields.len(), 1, "{}", o.name);
                let stage = crate::zilart_missions::stage(fields[0].step).unwrap();
                if is_arena(z.area) {
                    assert_eq!(fields[0].arena, Some(z.area), "{}", o.name);
                    assert_ne!(stage.scene, z.scene, "{}", o.name);
                    // Arena opponents keep clear of its spawn and passages,
                    // and of each other, as field hostiles do.
                    assert!(o.home.distance(z.spawn) >= 15., "{}", o.name);
                    for other in &list[..n] {
                        assert!(o.home.distance(other.home) >= 8., "{}", o.name);
                    }
                    for p in ArenaPassage::touching(z.scene) {
                        let e = p.exit();
                        if p.destination_scene() == z.scene {
                            assert!(e.arrival.distance(o.home) >= 12., "{} {p:?}", o.name);
                        } else {
                            let (along, across) = match e.axis {
                                Axis::X => (o.home.x, o.home.z),
                                Axis::Z => (o.home.z, o.home.x),
                            };
                            assert!(
                                (along - e.plane).abs() >= 8.
                                    || across < e.lateral[0] - 8.
                                    || across > e.lateral[1] + 8.,
                                "{} {p:?}",
                                o.name
                            );
                        }
                    }
                } else {
                    assert_eq!(fields[0].arena, None, "{}", o.name);
                    assert_eq!(stage.scene, z.scene, "{}", o.name);
                }
            }
        }
        assert_eq!(ids.len(), 13);
        // The owned per-arena rows: the first of each (Kam'lanaut row 1;
        // Ark Angel HM 1, MR 4, EV 13, TT 16, GK 19; Bahamut row 156).
        assert_eq!(FULCRUM_FOES.map(|o| o.row), [1]);
        assert_eq!(LALOFF_FOES.map(|o| o.row), [1, 4, 13, 16, 19]);
        assert_eq!(RIVERNE_FOES.map(|o| o.row), [156]);
        let fought = crate::battlefield::ZILART
            .iter()
            .filter(|b| b.fought())
            .map(|b| b.step)
            .collect::<Vec<_>>();
        // 27R: Apocalypse Nigh's Empyreal Paradox fight (step 19) is last.
        assert_eq!(fought, [3, 5, 7, 13, 15, 17, 19]);
        let remote = crate::battlefield::ZILART
            .iter()
            .filter_map(|b| b.arena)
            .collect::<Vec<_>>();
        let mut arenas = ARENA_ZONES.map(|z| z.area).to_vec();
        arenas.push(l::EMPYREAL_PARADOX);
        assert_eq!(remote, arenas);
        for b in crate::battlefield::ZILART {
            assert!(b.opponents.len() <= 8);
        }
    }

    #[test]
    fn population_accepts_exactly_the_authored_hostiles() {
        for z in [RANCOR, RO_MAEVE, RU_AUN_GARDENS] {
            populated(z, &|_| {}).unwrap();
            assert!(populated(z, &|a| a[0].home.x += 1.).is_err());
            assert!(populated(z, &|a| a[0].home.y += 2.).is_err());
            assert!(populated(z, &|a| a[0].role = Role::Interactable).is_err());
            assert!(populated(z, &|a| a[0].name = "Mimic".into()).is_err());
            assert!(populated(z, &|a| {
                a.pop();
            })
            .is_err());
            assert!(populated(z, &|a| {
                let mut extra = a[0].clone();
                extra.id = (extra.id & !0xfff) | 0x1ab;
                extra.source_row = 0x1ab;
                a.push(extra);
            })
            .is_err());
        }
        // The battlefield/story zones admit no actors at all.
        for z in [ORACLES, HALL_OF_THE_GODS, CELESTIAL_NEXUS] {
            populated(z, &|_| {}).unwrap();
            let foreign = Actor {
                id: RANCOR_HOSTILES[0].id,
                source_row: RANCOR_HOSTILES[0].row,
                name: RANCOR_HOSTILES[0].name.into(),
                home: z.spawn + Vec3::X * 20.,
                radius: 0.3,
                height: 1.8,
                role: Role::Hostile,
            };
            assert!(populated(z, &|a| a.push(foreign.clone())).is_err());
        }
    }

    fn with_mission(zone: Zone, edit: &dyn Fn(&mut Vec<Actor>)) -> Result<(), String> {
        let mut actors = hostiles(zone.area)
            .iter()
            .map(|h| Actor {
                id: h.id,
                source_row: h.row,
                name: h.name.into(),
                home: h.home,
                radius: 0.3,
                height: 1.8,
                role: Role::Hostile,
            })
            .chain(interactables(zone.area).iter().map(|i| Actor {
                id: i.id,
                source_row: i.row,
                name: i.name.into(),
                home: i.home,
                radius: 0.3,
                height: 1.8,
                role: Role::Interactable,
            }))
            .chain(battlefield_foes(zone.area).iter().map(|o| Actor {
                id: o.id,
                source_row: o.row,
                name: o.name.into(),
                home: o.home,
                radius: 0.3,
                height: 1.8,
                role: Role::Hostile,
            }))
            .collect::<Vec<_>>();
        edit(&mut actors);
        validate_population(&Definition::new_with_spawn(
            population(zone).binding(),
            actors,
            zone.spawn,
        )?)
    }

    #[test]
    fn mission_interactables_are_owned_rows_clear_of_routes_and_hostiles() {
        let mut ids = std::collections::BTreeSet::new();
        for z in ZONES {
            let list = interactables(z.area);
            assert!(!list.is_empty(), "{}", z.name);
            for i in list {
                assert!(ids.insert(i.id), "{:#010x}", i.id);
                assert_eq!(i.id >> 12, 0x01000 | u32::from(z.area), "{}", i.name);
                assert!(i.row > 0 && i.row <= i.id & 0xfff, "{}", i.name);
                assert!(i.home.is_finite() && !i.name.is_empty());
                assert!(i.home.distance(z.spawn) >= 3., "{}", i.name);
                assert_eq!(interactable_in(z.scene, i.id), Some(i));
                for h in hostiles(z.area) {
                    assert!(i.home.distance(h.home) >= 8., "{} by {}", i.name, h.name);
                }
                for o in list.iter().filter(|o| o.id != i.id) {
                    assert!(o.home.distance(i.home) >= 4., "{}", i.name);
                }
                for p in Passage::touching(z.scene) {
                    let e = p.exit();
                    if p.destination_scene() == z.scene {
                        assert!(e.arrival.distance(i.home) >= 3., "{} {p:?}", i.name);
                    }
                    if p.source_scene() == z.scene {
                        let (along, across) = match e.axis {
                            Axis::X => (i.home.x, i.home.z),
                            Axis::Z => (i.home.z, i.home.x),
                        };
                        assert!(
                            (along - e.plane).abs() >= 4.
                                || across < e.lateral[0] - 4.
                                || across > e.lateral[1] + 4.,
                            "{} {p:?}",
                            i.name
                        );
                    }
                }
            }
            // Battlefield shape: hostiles, interactables and opponents.
            with_mission(z, &|_| {}).unwrap();
            // The r5 shape adds exactly the later field hostiles; r4 stays
            // admitted without them, but a partial or moved set is refused.
            let later = later_hostiles(z.area);
            let add = |a: &mut Vec<Actor>| {
                a.extend(later.iter().map(|h| Actor {
                    id: h.id,
                    source_row: h.row,
                    name: h.name.into(),
                    home: h.home,
                    radius: 0.3,
                    height: 1.8,
                    role: Role::Hostile,
                }))
            };
            if later.is_empty() {
                // Elsewhere a vase row is foreign.
                assert!(with_mission(z, &|a| {
                    let v = RO_MAEVE_VASES[0];
                    a.push(Actor {
                        id: v.id,
                        source_row: v.row,
                        name: v.name.into(),
                        home: z.spawn + Vec3::X * 20.,
                        radius: 0.3,
                        height: 1.8,
                        role: Role::Hostile,
                    })
                })
                .is_err());
            } else {
                with_mission(z, &add).unwrap();
                assert!(with_mission(z, &|a| {
                    add(a);
                    a.pop();
                })
                .is_err());
                assert!(with_mission(z, &|a| {
                    add(a);
                    a.last_mut().unwrap().home.x += 1.;
                })
                .is_err());
                assert!(with_mission(z, &|a| {
                    add(a);
                    a.last_mut().unwrap().name = "Cursed Puppet".into();
                })
                .is_err());
                // The 26R field-only shape does not take them either.
                assert!(populated(z, &add).is_err());
            }
            let foes = battlefield_foes(z.area);
            if !foes.is_empty() {
                // The 26S shape without the opponents is refused here, and
                // a moved, renamed or non-hostile opponent too.
                assert!(
                    with_mission(z, &|a| a.retain(|x| !foes.iter().any(|o| o.id == x.id))).is_err()
                );
                let first = |a: &mut Vec<Actor>| a.iter().position(|x| x.id == foes[0].id).unwrap();
                assert!(with_mission(z, &|a| {
                    let n = first(a);
                    a[n].home.z += 1.;
                })
                .is_err());
                assert!(with_mission(z, &|a| {
                    let n = first(a);
                    a[n].name = "Maat".into();
                })
                .is_err());
                assert!(with_mission(z, &|a| {
                    let n = first(a);
                    a[n].role = Role::Interactable;
                })
                .is_err());
            }
            assert!(with_mission(z, &|a| {
                a.remove(0);
            })
            .is_err());
            let last = |a: &mut Vec<Actor>| {
                a.iter()
                    .rposition(|x| x.role == Role::Interactable)
                    .unwrap()
            };
            assert!(with_mission(z, &|a| {
                let n = last(a);
                a[n].home.x += 1.;
            })
            .is_err());
            assert!(with_mission(z, &|a| {
                let n = last(a);
                a[n].role = Role::Hostile;
            })
            .is_err());
            assert!(with_mission(z, &|a| {
                let n = last(a);
                a[n].source_row += 1;
            })
            .is_err());
            assert!(with_mission(z, &|a| {
                let n = last(a);
                a[n].name = "Moogle".into();
            })
            .is_err());
        }
        assert_eq!(ids.len(), 15);
        assert_eq!(interactable_in(crate::norg::SCENE, 0x010fc003), None);
    }

    #[test]
    fn passages_link_each_zone_in_both_directions() {
        for p in Passage::ALL {
            assert_eq!(p.reverse().reverse(), p);
            assert_ne!(p.reverse(), p);
            assert_eq!(p.source_scene(), p.reverse().destination_scene());
            assert_ne!(p.source_scene(), p.destination_scene());
            assert!(p.arrival_clear_of_return(), "{p:?}");
            let e = p.exit();
            assert!(e.lateral[0] < e.lateral[1] && e.height[0] < e.height[1]);
            assert!(e.outward == 1. || e.outward == -1.);
            assert!(e.heading.abs() <= PI && e.yaw.abs() <= PI);
            assert!(e.arrival.is_finite());
            let fields = p.row().split('\t').map(str::to_owned).collect::<Vec<_>>();
            assert_eq!(fields.len(), 14);
            assert_eq!(fields[0], format!("{:016x}", p.source_scene()));
            assert_eq!(fields[1], format!("{:016x}", p.destination_scene()));
            assert!(
                zone_by_scene(p.source_scene()).is_some()
                    || zone_by_scene(p.destination_scene()).is_some()
            );
        }
        // Every zone is reachable: the links form one chain per entry.
        let links = [
            (UGGALEPIH_AREA, RANCOR.area),
            (QUICKSAND_AREA, ORACLES.area),
            (UPPER_DELKFUTT_AREA, RO_MAEVE.area),
            (RO_MAEVE.area, HALL_OF_THE_GODS.area),
            (HALL_OF_THE_GODS.area, RU_AUN_GARDENS.area),
            (RU_AUN_GARDENS.area, CELESTIAL_NEXUS.area),
        ];
        for (a, b) in links {
            assert_eq!(
                Passage::ALL
                    .iter()
                    .filter(|p| (p.source_area(), p.destination_area()) == (a, b)
                        || (p.source_area(), p.destination_area()) == (b, a))
                    .count(),
                2,
                "{a}<->{b}"
            );
        }
        let counts = ZONES.map(|z| Passage::touching(z.scene).count());
        assert_eq!(counts, [2, 2, 4, 4, 4, 2]);
        // Exits sharing a source never share a plane.
        for p in Passage::ALL {
            for q in Passage::ALL {
                if p != q && p.source_scene() == q.source_scene() {
                    assert!(p.exit().axis != q.exit().axis || p.exit().plane != q.exit().plane);
                }
            }
        }
    }

    #[test]
    fn extended_zones_are_spawn_only_and_follow_the_zilart_registry() {
        let start = crate::landscapes::WORKING_CATALOG_AREAS + 1 + ZONES.len();
        assert_eq!(
            crate::landscapes::PROMATHIA_END,
            start
                + EXTENDED_ZONES.len()
                + LATER_ZONES.len()
                + ARENA_ZONES.len()
                + crate::promathia_zones::ZONES.len()
                + crate::promathia_zones::SPIRE_ZONES.len()
                + crate::promathia_zones::CHAPTER_TWO_ZONES.len()
                + crate::promathia_zones::CHAPTER_THREE_ZONES.len()
                + crate::promathia_zones::CHAPTER_FOUR_ZONES.len()
                + crate::promathia_zones::CHAPTER_FIVE_ZONES.len()
                + crate::promathia_zones::LOUVERANCE_ZONES.len()
                + crate::promathia_zones::ULMIA_ZONES.len()
                + crate::promathia_zones::CHAPTER_EIGHT_ZONES.len()
                + crate::promathia_zones::BIBIKI_ZONES.len()
                + crate::promathia_zones::PARADOX_ZONES.len()
        );
        for (i, z) in EXTENDED_ZONES.into_iter().chain(LATER_ZONES).enumerate() {
            let v = crate::landscapes::VERIFIED[start + i];
            assert_eq!((z.area, z.scene), (v.area, v.scene), "{}", z.name);
            assert_eq!(zone(z.area), Some(z));
            assert_eq!(zone_by_scene(z.scene), Some(z));
            assert!(z.spawn.is_finite());
            assert!(ZONES
                .iter()
                .chain(&EXTENDED_ZONES)
                .chain(&LATER_ZONES)
                .all(|o| o.stem != z.stem || o.area == z.area));
            assert!(hostiles(z.area).is_empty());
            // r7 field hostiles; the spawn-only (r6) shape stays admitted.
            assert!(!later_hostiles(z.area).is_empty());
            assert!(interactables(z.area).is_empty());
            assert!(battlefield_foes(z.area).is_empty());
            validate_population(&population(z)).unwrap();
            // Any actor, a moved spawn or a foreign binding is refused (a
            // name no field spawn of these zones carries: the Promyvions'
            // own first row is a Wanderer).
            let actor = Actor {
                id: 0x01000000 | (u32::from(z.area) << 12) | 1,
                source_row: 1,
                name: "Stranger".into(),
                home: z.spawn + Vec3::X * 20.,
                radius: 0.3,
                height: 1.8,
                role: Role::Hostile,
            };
            let b = population(z).binding();
            assert!(validate_population(
                &Definition::new_with_spawn(b, vec![actor.clone()], z.spawn).unwrap()
            )
            .is_err());
            let mut interactable = actor;
            interactable.role = Role::Interactable;
            assert!(validate_population(
                &Definition::new_with_spawn(b, vec![interactable], z.spawn).unwrap()
            )
            .is_err());
            assert!(validate_population(
                &Definition::new_with_spawn(b, vec![], z.spawn + Vec3::Z).unwrap()
            )
            .is_err());
            let mut foreign = b;
            foreign.entity_source ^= 1;
            assert!(validate_population(
                &Definition::new_with_spawn(foreign, vec![], z.spawn).unwrap()
            )
            .is_err());
        }
        assert_eq!(
            EXTENDED_ZONES.map(|z| (z.area, z.name)),
            [
                (121, "The Sanctuary of Zi'Tah"),
                (16, "Promyvion - Holla"),
                (18, "Promyvion - Dem"),
                (20, "Promyvion - Mea"),
            ]
        );
        assert_eq!(
            LATER_ZONES.map(|z| (z.area, z.name)),
            [(127, "Behemoth's Dominion")]
        );
    }

    #[test]
    fn extended_passages_link_each_zone_in_both_directions() {
        for p in ExtendedPassage::ALL {
            assert_eq!(p.reverse().reverse(), p);
            assert_ne!(p.reverse(), p);
            assert_eq!(p.source_scene(), p.reverse().destination_scene());
            assert_eq!(p.source_area(), p.reverse().destination_area());
            assert_ne!(p.source_scene(), p.destination_scene());
            assert!(p.arrival_clear_of_return(), "{p:?}");
            let e = p.exit();
            assert!(e.lateral[0] < e.lateral[1] && e.height[0] < e.height[1]);
            assert!(e.outward == 1. || e.outward == -1.);
            assert!(e.heading.abs() <= PI && e.yaw.abs() <= PI);
            assert!(e.arrival.is_finite());
            let fields = p.row().split('\t').map(str::to_owned).collect::<Vec<_>>();
            assert_eq!(fields.len(), 14);
            assert_eq!(fields[0], format!("{:016x}", p.source_scene()));
            assert_eq!(fields[1], format!("{:016x}", p.destination_scene()));
            // One end is a new zone; the other is already admitted.
            let new = EXTENDED_ZONES
                .iter()
                .filter(|z| z.scene == p.source_scene() || z.scene == p.destination_scene())
                .count();
            assert_eq!(new, 1, "{p:?}");
        }
        let links = [
            (RO_MAEVE.area, ZITAH.area),
            (LA_THEINE_AREA, HOLLA.area),
            (KONSCHTAT_AREA, DEM.area),
            (TAHRONGI_AREA, MEA.area),
        ];
        for (a, b) in links {
            assert_eq!(
                ExtendedPassage::ALL
                    .iter()
                    .filter(|p| [(a, b), (b, a)].contains(&(p.source_area(), p.destination_area())))
                    .count(),
                2,
                "{a}<->{b}"
            );
        }
        assert_eq!(
            EXTENDED_ZONES.map(|z| ExtendedPassage::touching(z.scene).count()),
            [2; 4]
        );
        assert_eq!(ExtendedPassage::touching(RO_MAEVE.scene).count(), 2);
        // The Promyvion sources are field zones of the 84-area catalog.
        for (area, scene) in [
            (LA_THEINE_AREA, LA_THEINE_SCENE),
            (KONSCHTAT_AREA, KONSCHTAT_SCENE),
            (TAHRONGI_AREA, TAHRONGI_SCENE),
        ] {
            assert!(crate::landscapes::working_catalog()
                .iter()
                .any(|v| v.area == area && v.scene == scene));
        }
        // No exit shares a plane with another exit from the same scene.
        let exits = ExtendedPassage::ALL
            .iter()
            .map(|p| (p.source_scene(), p.exit()))
            .chain(Passage::ALL.iter().map(|p| (p.source_scene(), p.exit())))
            .collect::<Vec<_>>();
        for (i, (s, e)) in exits.iter().enumerate() {
            for (t, f) in &exits[i + 1..] {
                if s == t {
                    assert!(e.axis != f.axis || e.plane != f.plane);
                }
            }
        }
        // The new Ro'Maeve exit and arrival keep the spacing rules of its
        // existing actors and passages.
        let p = ExtendedPassage::RoMaeveToZitah;
        let e = p.exit();
        let arrival = p.reverse().exit().arrival;
        let hostile_homes = hostiles(RO_MAEVE.area)
            .iter()
            .chain(later_hostiles(RO_MAEVE.area))
            .chain(battlefield_foes(RO_MAEVE.area))
            .map(|h| h.home);
        let interactable_homes = interactables(RO_MAEVE.area).iter().map(|i| i.home);
        for (home, margin, near) in hostile_homes
            .map(|h| (h, 8., 12.))
            .chain(interactable_homes.map(|h| (h, 4., 3.)))
        {
            let (along, across) = match e.axis {
                Axis::X => (home.x, home.z),
                Axis::Z => (home.z, home.x),
            };
            assert!(
                (along - e.plane).abs() >= margin
                    || across < e.lateral[0] - margin
                    || across > e.lateral[1] + margin,
                "{home:?}"
            );
            assert!(arrival.distance(home) >= near, "{home:?}");
        }
        for q in Passage::touching(RO_MAEVE.scene) {
            if q.source_scene() == RO_MAEVE.scene {
                assert!(arrival.distance(q.reverse().exit().arrival) >= 3.);
                let back = q.exit();
                let c = match back.axis {
                    Axis::X => arrival.x,
                    Axis::Z => arrival.z,
                };
                assert!((c - back.plane) * back.outward < -1., "{q:?}");
            }
            if q.destination_scene() == RO_MAEVE.scene {
                let a = q.exit().arrival;
                let c = match e.axis {
                    Axis::X => a.x,
                    Axis::Z => a.z,
                };
                assert!((c - e.plane) * e.outward < -1., "{q:?}");
            }
        }
        assert!(RO_MAEVE.spawn.distance(arrival) >= 3.);
    }

    fn later_population(zone: Zone, edit: &dyn Fn(&mut Vec<Actor>)) -> Result<(), String> {
        let mut actors = later_hostiles(zone.area)
            .iter()
            .map(|h| Actor {
                id: h.id,
                source_row: h.row,
                name: h.name.into(),
                home: h.home,
                radius: 0.3,
                height: 1.8,
                role: Role::Hostile,
            })
            .collect::<Vec<_>>();
        edit(&mut actors);
        validate_population(&Definition::new_with_spawn(
            population(zone).binding(),
            actors,
            zone.spawn,
        )?)
    }

    #[test]
    fn r7_field_hostiles_keep_spacing_families_and_exact_shape() {
        let names: [(Zone, &[&str], u64); 5] = [
            (ZITAH, &["Guardian Treant"], TREANT_MODEL),
            (HOLLA, &["Wanderer", "Weeper", "Thinker"], EMPTY_MODEL),
            (DEM, &["Gorger"], EMPTY_MODEL),
            (MEA, &["Craver"], EMPTY_MODEL),
            (BEHEMOTH, &["Master Coeurl"], COEURL_MODEL),
        ];
        for (z, allowed, model) in names {
            let list = later_hostiles(z.area);
            assert!((1..=4).contains(&list.len()), "{}", z.name);
            for (n, h) in list.iter().enumerate() {
                assert!(allowed.contains(&h.name), "{}", h.name);
                assert_eq!(h.model, model, "{}", h.name);
                assert!(h.home.distance(z.spawn) >= 15., "{}", h.name);
                for other in &list[..n] {
                    assert!(h.home.distance(other.home) >= 8., "{}", h.name);
                }
                let exits = ExtendedPassage::touching(z.scene)
                    .map(|p| (p.source_scene(), p.destination_scene(), p.exit()))
                    .chain(
                        LaterPassage::touching(z.scene)
                            .map(|p| (p.source_scene(), p.destination_scene(), p.exit())),
                    )
                    .collect::<Vec<_>>();
                assert!(!exits.is_empty(), "{}", z.name);
                for (source, destination, e) in exits {
                    if destination == z.scene {
                        assert!(e.arrival.distance(h.home) >= 12., "{}", h.name);
                    }
                    if source == z.scene {
                        let (along, across) = match e.axis {
                            Axis::X => (h.home.x, h.home.z),
                            Axis::Z => (h.home.z, h.home.x),
                        };
                        assert!(
                            (along - e.plane).abs() >= 8.
                                || across < e.lateral[0] - 8.
                                || across > e.lateral[1] + 8.,
                            "{}",
                            h.name
                        );
                    }
                }
            }
            // Exactly the authored set, or none (the r6 shape).
            later_population(z, &|_| {}).unwrap();
            later_population(z, &|a| a.clear()).unwrap();
            assert!(later_population(z, &|a| a[0].home.x += 1.).is_err());
            assert!(later_population(z, &|a| a[0].home.y += 2.).is_err());
            assert!(later_population(z, &|a| a[0].name = "Seether".into()).is_err());
            assert!(later_population(z, &|a| a[0].role = Role::Interactable).is_err());
            assert!(later_population(z, &|a| {
                let mut extra = a[0].clone();
                extra.id = (extra.id & !0xfff) | 0x1ab;
                extra.source_row = 0x1ab;
                a.push(extra);
            })
            .is_err());
            if list.len() > 1 {
                assert!(later_population(z, &|a| {
                    a.pop();
                })
                .is_err());
            }
        }
        // The r7 sets belong to their own zone only.
        assert!(later_population(HOLLA, &|a| {
            let t = ZITAH_HOSTILES[0];
            a.push(Actor {
                id: t.id,
                source_row: t.row,
                name: t.name.into(),
                home: HOLLA.spawn + Vec3::X * 20.,
                radius: 0.3,
                height: 1.8,
                role: Role::Hostile,
            })
        })
        .is_err());
    }

    #[test]
    fn later_passages_link_behemoth_with_qufim_both_ways() {
        for p in LaterPassage::ALL {
            assert_eq!(p.reverse().reverse(), p);
            assert_ne!(p.reverse(), p);
            assert_eq!(p.source_scene(), p.reverse().destination_scene());
            assert!(p.arrival_clear_of_return(), "{p:?}");
            let e = p.exit();
            assert!(e.lateral[0] < e.lateral[1] && e.height[0] < e.height[1]);
            assert!(e.outward == 1. || e.outward == -1.);
            assert!(e.heading.abs() <= PI && e.yaw.abs() <= PI);
            let fields = p.row().split('\t').map(str::to_owned).collect::<Vec<_>>();
            assert_eq!(fields.len(), 14);
            assert_eq!(fields[0], format!("{:016x}", p.source_scene()));
            assert_eq!(fields[1], format!("{:016x}", p.destination_scene()));
        }
        assert_eq!(
            LaterPassage::ALL.map(|p| (p.source_area(), p.destination_area())),
            [(126, 127), (127, 126)]
        );
        assert_eq!(LaterPassage::touching(BEHEMOTH.scene).count(), 2);
        assert_eq!(LaterPassage::touching(QUFIM_SCENE).count(), 2);
        assert_eq!(ExtendedPassage::touching(BEHEMOTH.scene).count(), 0);
        assert_eq!(Passage::touching(BEHEMOTH.scene).count(), 0);
        // Qufim is a field zone of the 84-area catalog.
        assert!(crate::landscapes::working_catalog()
            .iter()
            .any(|v| v.area == QUFIM_AREA && v.scene == QUFIM_SCENE));
        // The arrival is clear of the spawn, and no exit shares a plane with
        // another exit from the same scene.
        let arrival = LaterPassage::QufimToBehemoth.exit().arrival;
        assert!(BEHEMOTH.spawn.distance(arrival) >= 3.);
        let exits = LaterPassage::ALL
            .iter()
            .map(|p| (p.source_scene(), p.exit()))
            .chain(
                ExtendedPassage::ALL
                    .iter()
                    .map(|p| (p.source_scene(), p.exit())),
            )
            .chain(Passage::ALL.iter().map(|p| (p.source_scene(), p.exit())))
            .collect::<Vec<_>>();
        for (i, (s, e)) in exits.iter().enumerate() {
            for (t, f) in &exits[i + 1..] {
                if s == t {
                    assert!(e.axis != f.axis || e.plane != f.plane);
                }
            }
        }
    }

    fn arena_population(zone: Zone, edit: &dyn Fn(&mut Vec<Actor>)) -> Result<Definition, String> {
        let mut actors = battlefield_foes(zone.area)
            .iter()
            .map(|h| Actor {
                id: h.id,
                source_row: h.row,
                name: h.name.into(),
                home: h.home,
                radius: 0.3,
                height: 1.8,
                role: Role::Hostile,
            })
            .collect::<Vec<_>>();
        edit(&mut actors);
        Definition::new_with_spawn(population(zone).binding(), actors, zone.spawn)
    }
    fn arena_shape(zone: Zone, edit: &dyn Fn(&mut Vec<Actor>)) -> Result<(), String> {
        validate_population(&arena_population(zone, edit)?)
    }

    #[test]
    fn arenas_follow_behemoth_and_hold_exactly_their_opponents() {
        let start = crate::landscapes::WORKING_CATALOG_AREAS
            + 1
            + ZONES.len()
            + EXTENDED_ZONES.len()
            + LATER_ZONES.len();
        assert_eq!(
            crate::landscapes::PROMATHIA_END,
            start
                + ARENA_ZONES.len()
                + crate::promathia_zones::ZONES.len()
                + crate::promathia_zones::SPIRE_ZONES.len()
                + crate::promathia_zones::CHAPTER_TWO_ZONES.len()
                + crate::promathia_zones::CHAPTER_THREE_ZONES.len()
                + crate::promathia_zones::CHAPTER_FOUR_ZONES.len()
                + crate::promathia_zones::CHAPTER_FIVE_ZONES.len()
                + crate::promathia_zones::LOUVERANCE_ZONES.len()
                + crate::promathia_zones::ULMIA_ZONES.len()
                + crate::promathia_zones::CHAPTER_EIGHT_ZONES.len()
                + crate::promathia_zones::BIBIKI_ZONES.len()
                + crate::promathia_zones::PARADOX_ZONES.len()
        );
        for (i, z) in ARENA_ZONES.into_iter().enumerate() {
            let v = crate::landscapes::VERIFIED[start + i];
            assert_eq!((z.area, z.scene), (v.area, v.scene), "{}", z.name);
            assert_eq!(zone(z.area), Some(z));
            assert_eq!(zone_by_scene(z.scene), Some(z));
            assert!(is_arena(z.area));
            assert!(ZONES
                .iter()
                .chain(&EXTENDED_ZONES)
                .chain(&LATER_ZONES)
                .chain(&ARENA_ZONES)
                .all(|o| o.stem != z.stem || o.area == z.area));
            assert!(hostiles(z.area).is_empty() && later_hostiles(z.area).is_empty());
            assert!(interactables(z.area).is_empty());
            assert!(!battlefield_foes(z.area).is_empty());
            // Exactly its opponents; the spawn-only shape is refused, since
            // its fight could never be won.
            arena_shape(z, &|_| {}).unwrap();
            assert!(validate_population(&population(z))
                .unwrap_err()
                .contains("opponents"));
            assert!(arena_shape(z, &|a| a[0].home.x += 1.).is_err());
            assert!(arena_shape(z, &|a| a[0].name = "Maat".into()).is_err());
            assert!(arena_shape(z, &|a| a[0].role = Role::Interactable).is_err());
            assert!(arena_shape(z, &|a| {
                let mut extra = a[0].clone();
                extra.id = (extra.id & !0xfff) | 0x0a0;
                extra.source_row = 0x0a0;
                extra.home.z += 20.;
                a.push(extra);
            })
            .is_err());
            assert!(validate_population(
                &Definition::new_with_spawn(
                    population(z).binding(),
                    arena_population(z, &|_| {}).unwrap().actors().to_vec(),
                    z.spawn + Vec3::X
                )
                .unwrap()
            )
            .is_err());
        }
        // One arena's opponents never stand in another arena.
        assert!(arena_shape(LALOFF_AMPHITHEATER, &|a| {
            let k = FULCRUM_FOES[0];
            a[0] = Actor {
                id: k.id,
                source_row: k.row,
                name: k.name.into(),
                home: k.home,
                radius: 0.3,
                height: 1.8,
                role: Role::Hostile,
            };
        })
        .is_err());
        // The Zilart policy needs all three arenas, each with its opponents.
        let all = ARENA_ZONES.map(|z| arena_population(z, &|_| {}).unwrap());
        validate_arenas(&all).unwrap();
        for i in 0..3 {
            let mut fewer = all.to_vec();
            fewer.remove(i);
            assert!(validate_arenas(&fewer)
                .unwrap_err()
                .contains(ARENA_ZONES[i].name));
            let mut empty = all.to_vec();
            empty[i] = population(ARENA_ZONES[i]);
            assert!(validate_arenas(&empty).is_err());
        }
        let mut twice = all.to_vec();
        twice.push(all[0].clone());
        assert!(validate_arenas(&twice).is_err());
    }

    #[test]
    fn arena_passages_link_each_arena_with_its_entrance_both_ways() {
        for p in ArenaPassage::ALL {
            assert_eq!(p.reverse().reverse(), p);
            assert_ne!(p.reverse(), p);
            assert_eq!(p.source_scene(), p.reverse().destination_scene());
            assert_ne!(p.inward(), p.reverse().inward());
            assert_eq!(p.arena(), p.reverse().arena());
            assert!(is_arena(p.arena()));
            assert!(p.arrival_clear_of_return(), "{p:?}");
            let e = p.exit();
            assert!(e.lateral[0] < e.lateral[1] && e.height[0] < e.height[1]);
            assert!(e.outward == 1. || e.outward == -1.);
            assert!(e.heading.abs() <= PI && e.yaw.abs() <= PI);
            let fields = p.row().split('\t').map(str::to_owned).collect::<Vec<_>>();
            assert_eq!(fields.len(), 14);
            assert_eq!(fields[0], format!("{:016x}", p.source_scene()));
            assert_eq!(fields[1], format!("{:016x}", p.destination_scene()));
        }
        assert_eq!(
            ArenaPassage::ALL.map(|p| (p.source_area(), p.destination_area())),
            [
                (158, 179),
                (179, 158),
                (251, 180),
                (180, 251),
                (251, 29),
                (29, 251)
            ]
        );
        // Each arena's entrance zone is its battlefield's entrance scene.
        // (Apocalypse Nigh's Empyreal Paradox fight, 27R, has its own
        // `zilart_paradox::NighPassage`.)
        for b in crate::battlefield::ZILART
            .iter()
            .filter(|b| b.remote() && b.arena != Some(l::EMPYREAL_PARADOX))
        {
            let stage = crate::zilart_missions::stage(b.step).unwrap();
            let inward = ArenaPassage::ALL
                .into_iter()
                .filter(|p| p.inward() && Some(p.arena()) == b.arena)
                .collect::<Vec<_>>();
            assert_eq!(inward.len(), 1, "{}", b.name);
            assert_eq!(inward[0].source_scene(), stage.scene, "{}", b.name);
        }
        for z in ARENA_ZONES {
            assert_eq!(ArenaPassage::touching(z.scene).count(), 2);
            assert!(
                z.spawn.distance(
                    ArenaPassage::ALL
                        .into_iter()
                        .find(|p| p.destination_scene() == z.scene)
                        .unwrap()
                        .exit()
                        .arrival
                ) >= 3.
            );
        }
        assert_eq!(ArenaPassage::touching(HALL_OF_THE_GODS.scene).count(), 4);
        assert_eq!(ArenaPassage::touching(UPPER_DELKFUTT_SCENE).count(), 2);
        // Returns arrive clear of the entrances' interactables.
        for p in ArenaPassage::ALL.into_iter().filter(|p| !p.inward()) {
            for i in interactables(p.destination_area()) {
                assert!(p.exit().arrival.distance(i.home) >= 3., "{p:?} {}", i.name);
            }
        }
        for i in interactables(HALL_OF_THE_GODS.area) {
            for p in [ArenaPassage::HallToLaLoff, ArenaPassage::HallToRiverne] {
                let e = p.exit();
                assert!((i.home.x - e.plane).abs() >= 4., "{p:?} {}", i.name);
            }
        }
        // No exit shares a plane with another exit from the same scene.
        let exits = ArenaPassage::ALL
            .iter()
            .map(|p| (p.source_scene(), p.exit()))
            .chain(
                LaterPassage::ALL
                    .iter()
                    .map(|p| (p.source_scene(), p.exit())),
            )
            .chain(
                ExtendedPassage::ALL
                    .iter()
                    .map(|p| (p.source_scene(), p.exit())),
            )
            .chain(Passage::ALL.iter().map(|p| (p.source_scene(), p.exit())))
            .collect::<Vec<_>>();
        for (i, (s, e)) in exits.iter().enumerate() {
            for (t, f) in &exits[i + 1..] {
                if s == t {
                    assert!(e.axis != f.axis || e.plane != f.plane);
                }
            }
        }
    }

    #[test]
    fn battlefield_transfer_enters_and_leaves_only_the_open_arena() {
        use crate::battlefield::{for_step, Outcome, Record, ZILART};
        let hall = HALL_OF_THE_GODS.area;
        let delkfutt = UPPER_DELKFUTT_AREA;
        let none = Record::default();
        // Nothing open: nothing to take from an entrance; out of an arena.
        assert_eq!(battlefield_transfer(hall, &none), None);
        assert_eq!(battlefield_transfer(delkfutt, &none), None);
        assert_eq!(
            battlefield_transfer(STELLAR_FULCRUM.area, &none),
            Some(ArenaPassage::FulcrumToDelkfutt)
        );
        assert_eq!(
            battlefield_transfer(RIVERNE_B01.area, &none),
            Some(ArenaPassage::RiverneToHall)
        );
        for (step, inward, outward) in [
            (
                7,
                ArenaPassage::DelkfuttToFulcrum,
                ArenaPassage::FulcrumToDelkfutt,
            ),
            (13, ArenaPassage::HallToLaLoff, ArenaPassage::LaLoffToHall),
            (17, ArenaPassage::HallToRiverne, ArenaPassage::RiverneToHall),
        ] {
            let index = for_step(step).unwrap();
            let mut open = Record::default();
            assert!(open.enter(index));
            let entrance = inward.source_area();
            let arena = inward.destination_area();
            assert_eq!(ZILART[index].arena, Some(arena));
            assert_eq!(battlefield_transfer(entrance, &open), Some(inward));
            // Inside its own arena the open battlefield keeps the player.
            assert_eq!(battlefield_transfer(arena, &open), None);
            // Any other arena still sends the player out; other zones stay.
            for other in ARENA_ZONES.iter().filter(|z| z.area != arena) {
                assert!(battlefield_transfer(other.area, &open).is_some_and(|p| !p.inward()));
            }
            assert_eq!(battlefield_transfer(RANCOR.area, &open), None);
            // Walking either way is refused while it is open.
            assert!(arena_passage_blocker(
                inward.source_scene(),
                inward.destination_scene(),
                &open
            )
            .is_some());
            assert!(arena_passage_blocker(
                outward.source_scene(),
                outward.destination_scene(),
                &open
            )
            .is_some());
            // Closed by a win or a loss: back to the entrance zone.
            for outcome in [Outcome::Won, Outcome::Lost] {
                let mut closed = open;
                closed.resolve(outcome);
                assert_eq!(battlefield_transfer(arena, &closed), Some(outward));
                assert_eq!(battlefield_transfer(entrance, &closed), None);
                assert!(arena_passage_blocker(
                    inward.source_scene(),
                    inward.destination_scene(),
                    &closed
                )
                .is_some());
                assert_eq!(
                    arena_passage_blocker(
                        outward.source_scene(),
                        outward.destination_scene(),
                        &closed
                    ),
                    None
                );
            }
        }
        // Same-zone battlefields never transfer.
        let mut nexus = Record::default();
        assert!(nexus.enter(4));
        assert_eq!(battlefield_transfer(CELESTIAL_NEXUS.area, &nexus), None);
        assert_eq!(battlefield_transfer(hall, &nexus), None);
        assert_eq!(
            arena_passage_blocker(RO_MAEVE.scene, HALL_OF_THE_GODS.scene, &nexus),
            None
        );
    }
}
