//! The first Chains of Promathia areas (checkpoint 27A): Tavnazian Safehold
//! and Lufaise Meadows, admitted after the Zilart arenas as landscapes with a
//! supported spawn and typed offline passages (`cop-working-r1`).
//!
//! Lufaise Meadows is spawn-only. Tavnazian Safehold is spawn-only in
//! `cop-working-r1` (27A) and, from `cop-working-r2` (27B), holds exactly the
//! two mission residents [`SAFEHOLD_RESIDENTS`] (Justinius and Despachiaire),
//! Norg-style: owned identities and rows of the Safehold name table at
//! authored placements on collision-supported ground. Both shapes stay valid
//! so the r1 stage keeps passing. Name-table bindings and spawns follow the
//! same rules as [`crate::zilart_zones`]: the population must be bound to the
//! zone's owned landscape and its own entity-name table (slot 6720 +
//! ordinal), with the authored spawn; any other actor is refused.
//!
//! [`Passage`] gives both directions of two links:
//! - Lufaise Meadows ↔ Valkurm Dunes. Retail joins them through a Swirling
//!   Vortex (both owned name tables carry "Swirling Vortex" rows); the exit
//!   planes and arrival poses here are authored on collision-supported
//!   samples of the baked landscapes, not the decoded vortex positions.
//! - Lufaise Meadows ↔ Tavnazian Safehold, the retail neighbour. The Safehold
//!   end is the dead end of its upper northern tunnel; the Lufaise end is the
//!   north edge of the plateau west of its spawn. Also authored stand-ins, not
//!   decoded retail zone lines.
//!
//! From `cop-working-r3` (27C) the three Spires follow them in
//! [`SPIRE_ZONES`]: Spire of Holla, Dem and Mea, the arenas of the three 1-3
//! The Mothercrystals battlefields (`battlefield::PROMATHIA`). Each holds
//! exactly its boss ([`battlefield_foes`]: Wreaker, Progenerator, Delver),
//! hidden until its battlefield is open. A Spire is reached only through its
//! battlefield: examining the Memory Flux in its Promyvion
//! (`cop_missions::SPIRE_ENTRANCES`) opens it, and the host then takes the
//! typed [`ArenaPassage`] into the Spire ([`battlefield_transfer`]). Once the
//! battlefield closes the host takes the passage back to the Promyvion, or,
//! once the last Spire has completed The Mothercrystals, on to Lufaise
//! Meadows (the retail arrival after 1-3). Walking across those passages is
//! refused ([`arena_passage_blocker`]). Planes, arrivals and placements are
//! authored on collision-supported samples of the baked landscapes, not
//! decoded retail positions.
//!
//! From `cop-working-r4` (27D) the four chapter 2 zones follow in
//! [`CHAPTER_TWO_ZONES`]: Misareaux Coast, Phomiuna Aqueducts, Riverne - Site
//! #A01 and Monarch Linn. Each holds exactly its authored population: one
//! mission resident ([`CHAPTER_TWO_RESIDENTS`]: Ulmia, an Iron Gate, the
//! Spatial Displacement to Monarch Linn) plus its field hostiles
//! ([`field_hostiles`], `cop-enemies.txt`), or (Monarch Linn) exactly the
//! three Mammet-19 Epsilon of 2-5 Ancient Vows, hidden until their
//! battlefield opens. [`CoastPassage`] walks Lufaise ↔ Misareaux and
//! Misareaux ↔ Phomiuna / Riverne A01 in both directions; [`LinnPassage`] is
//! Monarch Linn's arena passage, taken only by the host
//! ([`linn_transfer`], [`linn_passage_blocker`]). All planes, arrivals and
//! placements are authored on collision-supported samples of the baked
//! landscapes, not decoded retail positions or zone lines.
//!
//! From `cop-working-r5` (27E) the four chapter 3 zones follow in
//! [`CHAPTER_THREE_ZONES`]: Carpenters' Landing, Attohwa Chasm, Pso'Xja and
//! The Shrouded Maw. Carpenters' Landing and Attohwa Chasm each hold one
//! battlefield entrance resident ([`CHAPTER_THREE_RESIDENTS`]: a "???" and the
//! Loose Sand), their field hostiles and the 3-3 The Road Forks opponent
//! fought in that same zone (Overgrown Ivy, Lioumere), hidden until its
//! battlefield opens; Pso'Xja holds field hostiles only (its Gargoyles are
//! omitted: their rig is blocked); The Shrouded Maw holds exactly Diabolos,
//! the 3-5 Darkness Named opponent. [`ForkPassage`] walks Jugner Forest ↔
//! Carpenters' Landing, Buburimu Peninsula ↔ Attohwa Chasm and Beaucedine
//! Glacier ↔ Pso'Xja in both directions; [`MawPassage`] (Tahrongi Canyon ↔
//! The Shrouded Maw) is taken only by the host ([`maw_transfer`],
//! [`maw_passage_blocker`]). The Maw's upper arena floor is drawn but has no
//! collision (its retail floor panels are entities), so the fight is staged
//! on the static lower hall. All planes, arrivals and placements are
//! authored on collision-supported samples of the baked landscapes, not
//! decoded retail positions or zone lines.
//!
//! From `cop-working-r6` (27F) the two chapter 4 zones follow in
//! [`CHAPTER_FOUR_ZONES`]: the Sacrarium and Sealion's Den. The Sacrarium
//! holds one battlefield entrance resident ([`CHAPTER_FOUR_RESIDENTS`]: a
//! "???" in a classroom), its field hostiles and the 4-3 The Secrets of
//! Worship opponents fought in that same zone (Old Professor Mariselle and
//! her two pupils), hidden until their battlefield opens. Sealion's Den
//! holds exactly its 4-4 speaker (Prishe) on the middle airship's deck: the
//! zone is a sky of airships whose decks are drawn and solid, ringed by
//! undrawn safety planes. Monarch Linn may also hold Ouryu ([`SAVAGE_FOES`],
//! 4-2 The Savage) beside the three Mammets; a catalog with the chapter 4
//! zones must carry him, one without them must not. [`WorshipPassage`] walks
//! Misareaux Coast ↔ Sacrarium and Tavnazian Safehold ↔ Sealion's Den;
//! [`SavagePassage`] (Misareaux Coast ↔ Monarch Linn) is taken only by the
//! host ([`savage_transfer`], [`savage_passage_blocker`]). Retail reaches
//! The Savage through Riverne - Site #B01, which in this world is the Rise
//! of the Zilart Storms of Fate arena (the host carries anyone not fighting
//! there back out), so that leg is collapsed onto Misareaux's Dilapidated
//! Gate. All planes, arrivals and placements are authored on
//! collision-supported samples of the baked landscapes, not decoded retail
//! positions or zone lines.
//!
//! From `cop-working-r7` (27G) the two chapter 5 zones follow in
//! [`CHAPTER_FIVE_ZONES`]: Promyvion - Vahzl and the Spire of Vahzl. The
//! Promyvion holds its Memory Flux ([`CHAPTER_FIVE_RESIDENTS`], the 5-2
//! Desires of Emptiness entrance) and its Empty field hostiles; the Spire
//! holds exactly the three Desires of Emptiness opponents ([`DESIRES_FOES`]:
//! Procreator, Cumulator and Agonizer), hidden until their battlefield opens
//! and then shown one at a time in that order. Its arena floor is drawn
//! static geometry (the one Spire room shared with Holla, Dem and Mea), not
//! effect programs. [`VahzlPassage`] walks Pso'Xja ↔ Promyvion - Vahzl (the
//! retail approach through Pso'Xja's Stone Doors; the way in stays sealed
//! until 5-1 is complete, [`vahzl_passage_blocker`]); [`VahzlSpirePassage`]
//! (Promyvion ↔ Spire) is taken only by the host ([`vahzl_transfer`]).
//! Retail's floors of Promyvion - Vahzl and their Memory Flux warps are not
//! staged: the Spire's Memory Flux stands on the entry island. All planes,
//! arrivals and placements are authored on collision-supported samples of
//! the baked landscapes, not decoded retail positions or zone lines.
//!
//! From `cop-working-r8` (27H) the three zones of Louverance's path of 5-3
//! Three Paths follow in [`LOUVERANCE_ZONES`]: Oldton Movalpolos, Newton
//! Movalpolos and Mine Shaft #2716. Oldton holds Louverance and the Rusty
//! Lever ([`LOUVERANCE_RESIDENTS`], the A Century of Hardship entrance) and
//! its field hostiles; Newton holds the Moblin Showman (who hands over the
//! shaft's operating lever) and its field hostiles; the Mine Shaft holds
//! exactly the five A Century of Hardship opponents ([`CENTURY_FOES`]),
//! hidden until their battlefield opens. [`MovalpolosPassage`] walks
//! Konschtat Highlands ↔ Oldton ↔ Newton (the retail Movalpolos approach
//! from the Bastok region); [`ShaftPassage`] (Oldton ↔ Mine Shaft) is taken
//! only by the host ([`shaft_transfer`]). Every plane, arrival and placement
//! is authored on collision-supported samples of the baked landscapes (the
//! Movalpolos walkways over their mine pits), not decoded retail positions
//! or zone lines.
//!
//! From `cop-working-r9` (27H2) the three zones of Ulmia's path of 5-3
//! follow in [`ULMIA_ZONES`]: Uleguerand Range (a snowfield reached from
//! Xarcabard, with field hostiles), Bearclaw Pinnacle (reached from
//! Uleguerand; retail drops into it through a hole) and Boneyard Gully
//! (reached from Attohwa Chasm). Bearclaw and Boneyard are walk-in
//! battlefield zones: each holds its entrance resident ([`ULMIA_RESIDENTS`],
//! the Wind Pillar and the Dark Miasma) and its battlefield opponents
//! ([`FLAMES_FOES`], [`HEAD_WIND_FOES`]), hidden until the battlefield opens
//! and then fought where they stand (retail moves the party into a separate
//! arena copy; here entrance, arrival and opponents share one authored
//! floor). [`UlmiaPassage`] walks Xarcabard ↔ Uleguerand ↔ Bearclaw and
//! Attohwa ↔ Boneyard. Every plane, arrival and placement is authored on
//! collision-supported samples of the baked landscapes, not decoded retail
//! positions or zone lines.
//!
//! From `cop-working-r11` (27I, chapters 6 and 7, no new zone) three
//! existing populations gain the chapters' same-zone fights in a second,
//! extended shape ([`LATE_RESIDENTS`], [`late_foes`]): Misareaux Coast a
//! Dilapidated Gate and a Storage Compartment with the three Warders (6-2)
//! and Boggelmann (7-4); Carpenters' Landing a "???" with the Cryptonberry
//! Executor and three Assassins (7-4); Sealion's Den the Airship Door and
//! the Iron Gate with five Mammet-22 Zeta, Omega and Ultima (6-4) and
//! Tenzen (7-5) on the middle airship's deck. Every added opponent is
//! hidden until its battlefield opens. Either shape is admitted, but a
//! catalog carries all three extended shapes or none ([`validate_late`]); a
//! journal that visited one of these zones in an earlier stage holds the
//! old population identity and is refused on re-entering it, as Monarch
//! Linn's was in 27F. Placements are authored on collision-supported samples
//! of the baked landscapes, not decoded retail positions; the deck is small,
//! so the Den's hidden opponents stand closer to the spawn and to Prishe
//! than field hostiles would.
//!
//! From `cop-working-r12` (27J) the three chapter 8 zones follow in
//! [`CHAPTER_EIGHT_ZONES`]: Al'Taieu (a ring of floating island round the
//! unreachable palace, reached from Sealion's Den), the Grand Palace of
//! Hu'Xzoi (its entry hall, reached from Al'Taieu's causeway) and The Garden
//! of Ru'Hmet (its central tower's ground floor, reached from the palace
//! hall). Each holds exactly its residents ([`CHAPTER_EIGHT_RESIDENTS`]: the
//! three Rubious Crystals, the Cermet Portal and a Particle Gate), its field
//! hostiles and its battlefield opponents ([`RUAERN_FOES`], [`IXGHRAH_FOES`],
//! [`IXZDEI_FOES`]), hidden until their battlefield opens and fought where
//! they stand. Retail moves between these zones by teleports (Sueleen and the
//! Auroral Updraft, the Crystalline Field, the Gate of the Gods); this world
//! has no talk-triggered host teleport outside a battlefield, so
//! [`ChapterEightPassage`] walks Sealion's Den ↔ Al'Taieu ↔ Hu'Xzoi ↔
//! Ru'Hmet, each way in sealed until the step before it is complete
//! ([`chapter_eight_passage_blocker`]), as Pso'Xja's Stone Door is (27G).
//! Retail's Particle Gate network, escorts and tower floors are not staged:
//! the fights stand in the halls the passages reach. Every plane, arrival and
//! placement is authored on collision-supported samples of the baked
//! landscapes, not decoded retail positions or zone lines.
//!
//! From `cop-working-r14` (27L) Bibiki Bay follows in [`BIBIKI_ZONES`]: the
//! mainland's canyons (its sea, the docks' water and Purgonorgo Isle beyond
//! it are not reachable on foot; the Manaclipper ship, `ROM3/0/2.DAT`, does
//! not parse and is omitted). It holds exactly its resident
//! ([`BIBIKI_RESIDENTS`]: a "???", the 7-4 Calm Before the Storm entrance)
//! and Dalham ([`DALHAM_FOES`], on the cached Sea Monk rig), hidden until
//! his battlefield opens and fought where he stands. [`BibikiPassage`]
//! walks Buburimu Peninsula ↔ Bibiki Bay, the retail neighbour, always open.
//! Retail fights Dalham in a cave at map F-6; which cave is not decoded, so
//! he stands in a palm basin of the mainland's west. Every plane, arrival
//! and placement is authored on collision-supported samples of the baked
//! landscapes, not decoded retail positions or zone lines.
use crate::landscapes as l;
use crate::norg::{Axis, Exit};
pub use crate::zilart_zones::Zone;
use glam::Vec3;
use std::f32::consts::{FRAC_PI_2, PI};

/// Tavnazian Safehold, the Promathia hub.
pub const TAVNAZIAN_SAFEHOLD: Zone = Zone {
    area: l::TAVNAZIAN_SAFEHOLD,
    scene: l::TAVNAZIAN_SAFEHOLD_SCENE,
    name: "Tavnazian Safehold",
    stem: "safehold",
    // FNV-1a of the owned entity-name table (slot 6746, ROM3/3/8.DAT).
    entity_source: 0x983aa563f1aac1f7,
    // The bake's exploration spawn, on the upper cave walkway beside the
    // Tavnazian banners.
    spawn: Vec3::new(11.202727, 36.038937, 20.930895),
};
/// Lufaise Meadows, the field zone joining the Safehold to Valkurm Dunes.
pub const LUFAISE_MEADOWS: Zone = Zone {
    area: l::LUFAISE_MEADOWS,
    scene: l::LUFAISE_MEADOWS_SCENE,
    name: "Lufaise Meadows",
    stem: "lufaise",
    // FNV-1a of the owned entity-name table (slot 6744, ROM3/3/6.DAT).
    entity_source: 0xe6c8e77bbbfb0a5c,
    // The bake's exploration spawn, on the grass rise east of the plateau.
    spawn: Vec3::new(-10.66664, 23.690332, -6.621218),
};
/// Registry order (`landscapes::VERIFIED` after the Zilart arenas).
pub const ZONES: [Zone; 2] = [TAVNAZIAN_SAFEHOLD, LUFAISE_MEADOWS];

/// Valkurm Dunes (84-area working catalog), the far end of the vortex.
pub const VALKURM_AREA: u16 = 103;
pub const VALKURM_SCENE: u64 = 0x687abf25c0e09539;

/// Tavnazian Safehold's Chains of Promathia mission residents (27B). Owned
/// identities and rows of the Safehold name table (slot 6746); placements are
/// authored on the upper cave walkway east of the spawn (collision-supported
/// samples of the baked landscape, not decoded retail positions).
pub const SAFEHOLD_RESIDENTS: [crate::norg::Resident; 2] = [
    crate::norg::Resident {
        id: 0x0101a00a,
        row: 9,
        name: "Justinius",
        home: Vec3::new(16.2, 36., 18.93),
    },
    crate::norg::Resident {
        id: 0x0101a009,
        row: 8,
        name: "Despachiaire",
        home: Vec3::new(16.2, 36., 22.93),
    },
];

/// Spire of Holla (`cop-working-r3`), the 1-3 arena off Promyvion - Holla.
pub const SPIRE_OF_HOLLA: Zone = Zone {
    area: l::SPIRE_OF_HOLLA,
    scene: l::SPIRE_OF_HOLLA_SCENE,
    name: "Spire of Holla",
    stem: "spire-holla",
    // FNV-1a of the owned entity-name table (slot 6737, ROM3/2/127.DAT).
    entity_source: 0xedebd89f3ca5eded,
    // The bake's exploration spawn, on the arena floor south of the dais.
    spawn: Vec3::new(-10.666667, -1.25, 34.666668),
};
/// Spire of Dem (`cop-working-r3`), off Promyvion - Dem.
pub const SPIRE_OF_DEM: Zone = Zone {
    area: l::SPIRE_OF_DEM,
    scene: l::SPIRE_OF_DEM_SCENE,
    name: "Spire of Dem",
    stem: "spire-dem",
    // FNV-1a of the owned entity-name table (slot 6739, ROM3/3/1.DAT).
    entity_source: 0x3c60905c6a2a031c,
    // The bake's exploration spawn (the room is Holla's turned half round).
    spawn: Vec3::new(10.666661, -1.2499063, -34.66667),
};
/// Spire of Mea (`cop-working-r3`), off Promyvion - Mea.
pub const SPIRE_OF_MEA: Zone = Zone {
    area: l::SPIRE_OF_MEA,
    scene: l::SPIRE_OF_MEA_SCENE,
    name: "Spire of Mea",
    stem: "spire-mea",
    // FNV-1a of the owned entity-name table (slot 6741, ROM3/3/3.DAT).
    entity_source: 0x230b350a580a672c,
    spawn: Vec3::new(10.666667, -1.25, -34.666668),
};
/// Registry order (`landscapes::VERIFIED` after [`ZONES`]); kept apart so the
/// r1/r2 bakes stay reproducible. Index `i` is `battlefield::PROMATHIA[i]`'s
/// arena.
pub const SPIRE_ZONES: [Zone; 3] = [SPIRE_OF_HOLLA, SPIRE_OF_DEM, SPIRE_OF_MEA];
/// Whether `area` is one of the [`SPIRE_ZONES`].
pub fn is_spire(area: u16) -> bool {
    SPIRE_ZONES.iter().any(|z| z.area == area)
}

/// The Promyvions (Zilart extended zones) holding each Spire's entrance.
pub const PROMYVIONS: [Zone; 3] = [
    crate::zilart_zones::HOLLA,
    crate::zilart_zones::DEM,
    crate::zilart_zones::MEA,
];

/// Misareaux Coast (`cop-working-r4`), the coast west of Lufaise Meadows.
pub const MISAREAUX_COAST: Zone = Zone {
    area: l::MISAREAUX_COAST,
    scene: l::MISAREAUX_COAST_SCENE,
    name: "Misareaux Coast",
    stem: "misareaux",
    // FNV-1a of the owned entity-name table (slot 6745, ROM3/3/7.DAT).
    entity_source: 0xa8f58d7683c727b4,
    // The bake's exploration spawn, on the grass slope above the meadow.
    spawn: Vec3::new(139.58153, 26.249998, 94.666664),
};
/// Phomiuna Aqueducts (`cop-working-r4`), the 2-3 Distant Beliefs dungeon.
pub const PHOMIUNA_AQUEDUCTS: Zone = Zone {
    area: l::PHOMIUNA_AQUEDUCTS,
    scene: l::PHOMIUNA_AQUEDUCTS_SCENE,
    name: "Phomiuna Aqueducts",
    stem: "phomiuna",
    // FNV-1a of the owned entity-name table (slot 6747, ROM3/3/9.DAT).
    entity_source: 0x515609658ff07039,
    // The bake's exploration spawn, at a corridor crossing.
    spawn: Vec3::new(16.5, 6., -15.166667),
};
/// Riverne - Site #A01 (`cop-working-r4`), the floating islands of 2-5.
pub const RIVERNE_A01: Zone = Zone {
    area: l::RIVERNE_A01,
    scene: l::RIVERNE_A01_SCENE,
    name: "Riverne - Site #A01",
    stem: "riverne-a01",
    // FNV-1a of the owned entity-name table (slot 6750, ROM3/3/12.DAT).
    entity_source: 0x09e970648c72422f,
    // The bake's exploration spawn, on the southern stone platform.
    spawn: Vec3::new(41.333294, -8., 293.33347),
};
/// Monarch Linn (`cop-working-r4`), the 2-5 Ancient Vows arena.
pub const MONARCH_LINN: Zone = Zone {
    area: l::MONARCH_LINN,
    scene: l::MONARCH_LINN_SCENE,
    name: "Monarch Linn",
    stem: "monarch-linn",
    // FNV-1a of the owned entity-name table (slot 6751, ROM3/3/13.DAT).
    entity_source: 0x885fb5182226d47e,
    // The bake's exploration spawn, on the wooded rim above the basin.
    spawn: Vec3::new(-18.666666, 48., 69.333336),
};
/// Registry order (`landscapes::VERIFIED` after [`SPIRE_ZONES`]); kept apart
/// so the r1-r3 bakes stay reproducible.
pub const CHAPTER_TWO_ZONES: [Zone; 4] = [
    MISAREAUX_COAST,
    PHOMIUNA_AQUEDUCTS,
    RIVERNE_A01,
    MONARCH_LINN,
];
/// Whether `area` is one of the [`CHAPTER_TWO_ZONES`].
pub fn is_chapter_two(area: u16) -> bool {
    CHAPTER_TWO_ZONES.iter().any(|z| z.area == area)
}

/// Carpenters' Landing (`cop-working-r5`), the river landing off Jugner
/// Forest, where 3-3 The Road Forks meets Overgrown Ivy.
pub const CARPENTERS_LANDING: Zone = Zone {
    area: l::CARPENTERS_LANDING,
    scene: l::CARPENTERS_LANDING_SCENE,
    name: "Carpenters' Landing",
    stem: "carpenters",
    // FNV-1a of the owned entity-name table (slot 6722, ROM3/2/112.DAT).
    entity_source: 0x8070bb0a6e49732c,
    // The bake's exploration spawn, on the valley trail below the cliffs.
    spawn: Vec3::new(6.6666565, -12.090267, 14.666692),
};
/// Attohwa Chasm (`cop-working-r5`), where 3-3 meets Lioumere.
pub const ATTOHWA_CHASM: Zone = Zone {
    area: l::ATTOHWA_CHASM,
    scene: l::ATTOHWA_CHASM_SCENE,
    name: "Attohwa Chasm",
    stem: "attohwa",
    // FNV-1a of the owned entity-name table (slot 6727, ROM3/2/117.DAT).
    entity_source: 0x3bb9f92fad3f9060,
    // The bake's exploration spawn, at the foot of a narrow cleft.
    spawn: Vec3::new(-34.44446, -40.0, 95.49998),
};
/// Pso'Xja (`cop-working-r5`), the tower dungeon below Beaucedine Glacier.
pub const PSOXJA: Zone = Zone {
    area: l::PSOXJA,
    scene: l::PSOXJA_SCENE,
    name: "Pso'Xja",
    stem: "psoxja",
    // FNV-1a of the owned entity-name table (slot 6729, ROM3/2/119.DAT).
    entity_source: 0x953903a9a2e24ac8,
    // The bake's exploration spawn, in a small chamber of the central tower.
    spawn: Vec3::new(-15.333363, -31.978312, -24.666695),
};
/// The Shrouded Maw (`cop-working-r5`), the 3-5 Darkness Named arena.
pub const SHROUDED_MAW: Zone = Zone {
    area: l::SHROUDED_MAW,
    scene: l::SHROUDED_MAW_SCENE,
    name: "The Shrouded Maw",
    stem: "shrouded-maw",
    // FNV-1a of the owned entity-name table (slot 6730, ROM3/2/120.DAT).
    entity_source: 0x7be526a2ad54c9b2,
    // The bake's exploration spawn, on the walkway rim of the middle arena.
    spawn: Vec3::new(19.170242, 8.0, 5.41489),
};
/// Registry order (`landscapes::VERIFIED` after [`CHAPTER_TWO_ZONES`]); kept
/// apart so the r1-r4 bakes stay reproducible.
pub const CHAPTER_THREE_ZONES: [Zone; 4] =
    [CARPENTERS_LANDING, ATTOHWA_CHASM, PSOXJA, SHROUDED_MAW];
/// Whether `area` is one of the [`CHAPTER_THREE_ZONES`].
pub fn is_chapter_three(area: u16) -> bool {
    CHAPTER_THREE_ZONES.iter().any(|z| z.area == area)
}

/// The Sacrarium (`cop-working-r6`), the temple off Misareaux Coast where
/// 4-3 The Secrets of Worship meets Old Professor Mariselle.
pub const SACRARIUM: Zone = Zone {
    area: l::SACRARIUM,
    scene: l::SACRARIUM_SCENE,
    name: "Sacrarium",
    stem: "sacrarium",
    // FNV-1a of the owned entity-name table (slot 6748, ROM3/3/10.DAT).
    entity_source: 0x2aa129ca1a818b2f,
    // The bake's exploration spawn, in the great hall.
    spawn: Vec3::new(-33.33325, 0.0, -6.666584),
};
/// Sealion's Den (`cop-working-r6`), where 4-4 Slanderous Utterings is told.
pub const SEALIONS_DEN: Zone = Zone {
    area: l::SEALIONS_DEN,
    scene: l::SEALIONS_DEN_SCENE,
    name: "Sealion's Den",
    stem: "sealions-den",
    // FNV-1a of the owned entity-name table (slot 6752, ROM3/3/14.DAT).
    entity_source: 0x7b49f017d74a0fb1,
    // Authored on the middle airship's main deck (drawn and solid). The
    // bake's own spawn stands on the undrawn safety plane beside that ship.
    spawn: Vec3::new(-7., 151.148, 160.),
};
/// Registry order (`landscapes::VERIFIED` after [`CHAPTER_THREE_ZONES`]);
/// kept apart so the r1-r5 bakes stay reproducible.
pub const CHAPTER_FOUR_ZONES: [Zone; 2] = [SACRARIUM, SEALIONS_DEN];
/// Whether `area` is one of the [`CHAPTER_FOUR_ZONES`].
pub fn is_chapter_four(area: u16) -> bool {
    CHAPTER_FOUR_ZONES.iter().any(|z| z.area == area)
}

/// Promyvion - Vahzl (`cop-working-r7`), the Promyvion of 5-1 and 5-2,
/// reached from Pso'Xja.
pub const PROMYVION_VAHZL: Zone = Zone {
    area: l::PROMYVION_VAHZL,
    scene: l::PROMYVION_VAHZL_SCENE,
    name: "Promyvion - Vahzl",
    stem: "promyvion-vahzl",
    // FNV-1a of the owned entity-name table (slot 6742, ROM3/3/4.DAT).
    entity_source: 0x0f7f648619bf8973,
    // The bake's exploration spawn, on the south rim of the entry island.
    spawn: Vec3::new(4.666681, 0.0, -12.666637),
};
/// The Spire of Vahzl (`cop-working-r7`), the 5-2 Desires of Emptiness
/// arena off Promyvion - Vahzl.
pub const SPIRE_OF_VAHZL: Zone = Zone {
    area: l::SPIRE_OF_VAHZL,
    scene: l::SPIRE_OF_VAHZL_SCENE,
    name: "Spire of Vahzl",
    stem: "spire-vahzl",
    // FNV-1a of the owned entity-name table (slot 6743, ROM3/3/5.DAT).
    entity_source: 0xb9a248d14dcd9495,
    // The bake's exploration spawn (the room is Dem's and Mea's).
    spawn: Vec3::new(10.666661, -1.2499063, -34.66667),
};
/// Registry order (`landscapes::VERIFIED` after [`CHAPTER_FOUR_ZONES`]);
/// kept apart so the r1-r6 bakes stay reproducible.
pub const CHAPTER_FIVE_ZONES: [Zone; 2] = [PROMYVION_VAHZL, SPIRE_OF_VAHZL];
/// Whether `area` is one of the [`CHAPTER_FIVE_ZONES`].
pub fn is_chapter_five(area: u16) -> bool {
    CHAPTER_FIVE_ZONES.iter().any(|z| z.area == area)
}

/// Oldton Movalpolos (`cop-working-r8`), Louverance's mining town of 5-3,
/// reached from Konschtat Highlands.
pub const OLDTON_MOVALPOLOS: Zone = Zone {
    area: l::OLDTON_MOVALPOLOS,
    scene: l::OLDTON_MOVALPOLOS_SCENE,
    name: "Oldton Movalpolos",
    stem: "oldton-movalpolos",
    // FNV-1a of the owned entity-name table (slot 6731, ROM3/2/121.DAT).
    entity_source: 0xc951d4694306f35a,
    // On the north bridge (the bake's own spawn is on a pit floor below the
    // walkways, where nobody walks).
    spawn: Vec3::new(-340., 7.9, 428.),
};
/// Newton Movalpolos (`cop-working-r8`), the moblins' workings beyond Oldton.
pub const NEWTON_MOVALPOLOS: Zone = Zone {
    area: l::NEWTON_MOVALPOLOS,
    scene: l::NEWTON_MOVALPOLOS_SCENE,
    name: "Newton Movalpolos",
    stem: "newton-movalpolos",
    // FNV-1a of the owned entity-name table (slot 6732, ROM3/2/122.DAT).
    entity_source: 0x542d7c9da9b0f4f8,
    // On the west walkway (the bake's own spawn is on a pit floor).
    spawn: Vec3::new(-336., -8., -180.),
};
/// Mine Shaft #2716 (`cop-working-r8`), the A Century of Hardship arena off
/// Oldton Movalpolos.
pub const MINE_SHAFT: Zone = Zone {
    area: l::MINE_SHAFT,
    scene: l::MINE_SHAFT_SCENE,
    name: "Mine Shaft #2716",
    stem: "mine-shaft-2716",
    // FNV-1a of the owned entity-name table (slot 6733, ROM3/2/123.DAT).
    entity_source: 0x4e4cb93e98aebf44,
    // On the bridge to the middle arena's platform (the bake's own spawn is
    // on the shaft floor).
    spawn: Vec3::new(20., 0., -40.),
};
/// Registry order (`landscapes::VERIFIED` after [`CHAPTER_FIVE_ZONES`]);
/// kept apart so the r1-r7 bakes stay reproducible.
pub const LOUVERANCE_ZONES: [Zone; 3] = [OLDTON_MOVALPOLOS, NEWTON_MOVALPOLOS, MINE_SHAFT];
/// Whether `area` is one of the [`LOUVERANCE_ZONES`].
pub fn is_louverance(area: u16) -> bool {
    LOUVERANCE_ZONES.iter().any(|z| z.area == area)
}

/// Uleguerand Range (`cop-working-r9`), the snowfield of Ulmia's path,
/// reached from Xarcabard.
pub const ULEGUERAND_RANGE: Zone = Zone {
    area: l::ULEGUERAND_RANGE,
    scene: l::ULEGUERAND_RANGE_SCENE,
    name: "Uleguerand Range",
    stem: "uleguerand-range",
    // FNV-1a of the owned entity-name table (slot 6725, ROM3/2/115.DAT).
    entity_source: 0xe7a83005749ae4b8,
    spawn: ULEGUERAND_SPAWN,
};
/// Bearclaw Pinnacle (`cop-working-r9`), the Flames for the Dead zone below
/// Uleguerand Range.
pub const BEARCLAW_PINNACLE: Zone = Zone {
    area: l::BEARCLAW_PINNACLE,
    scene: l::BEARCLAW_PINNACLE_SCENE,
    name: "Bearclaw Pinnacle",
    stem: "bearclaw-pinnacle",
    // FNV-1a of the owned entity-name table (slot 6726, ROM3/2/116.DAT).
    entity_source: 0x20064f1b7d9ba16d,
    spawn: BEARCLAW_SPAWN,
};
/// Boneyard Gully (`cop-working-r9`), the Head Wind zone off Attohwa Chasm.
pub const BONEYARD_GULLY: Zone = Zone {
    area: l::BONEYARD_GULLY,
    scene: l::BONEYARD_GULLY_SCENE,
    name: "Boneyard Gully",
    stem: "boneyard-gully",
    // FNV-1a of the owned entity-name table (slot 6728, ROM3/2/118.DAT).
    entity_source: 0x7ae3de3bcf89d9a8,
    spawn: BONEYARD_SPAWN,
};
// Authored spawns on sampled collision floor: Uleguerand's bake spawn on
// its terraced snow; Bearclaw's in the corridor of its first ice-cavern arena
// (the bake's own spawn is on an unconnected pinnacle); Boneyard's in the
// centre copy of the gully.
const ULEGUERAND_SPAWN: Vec3 = Vec3::new(-21.33, 175.9, -34.67);
const BEARCLAW_SPAWN: Vec3 = Vec3::new(-220., -0.12, 458.);
const BONEYARD_SPAWN: Vec3 = Vec3::new(-37., 0., -40.);
/// Registry order (`landscapes::VERIFIED` after [`LOUVERANCE_ZONES`]); kept
/// apart so the r1-r8 bakes stay reproducible.
pub const ULMIA_ZONES: [Zone; 3] = [ULEGUERAND_RANGE, BEARCLAW_PINNACLE, BONEYARD_GULLY];
/// Whether `area` is one of the [`ULMIA_ZONES`].
pub fn is_ulmia(area: u16) -> bool {
    ULMIA_ZONES.iter().any(|z| z.area == area)
}

/// Al'Taieu (`cop-working-r12`), the floating island of 8-1, reached from
/// Sealion's Den.
pub const AL_TAIEU: Zone = Zone {
    area: l::AL_TAIEU,
    scene: l::AL_TAIEU_SCENE,
    name: "Al'Taieu",
    stem: "al-taieu",
    // FNV-1a of the owned entity-name table (slot 6753, ROM3/3/15.DAT).
    entity_source: 0xd83ce3dd22b50440,
    spawn: AL_TAIEU_SPAWN,
};
/// The Grand Palace of Hu'Xzoi (`cop-working-r12`), the palace of 8-2,
/// reached from Al'Taieu's causeway.
pub const GRAND_PALACE_OF_HU_XZOI: Zone = Zone {
    area: l::GRAND_PALACE_OF_HU_XZOI,
    scene: l::GRAND_PALACE_OF_HU_XZOI_SCENE,
    name: "Grand Palace of Hu'Xzoi",
    stem: "grand-palace-of-hu-xzoi",
    // FNV-1a of the owned entity-name table (slot 6754, ROM3/3/16.DAT).
    entity_source: 0x5275b458b987da91,
    spawn: HU_XZOI_SPAWN,
};
/// The Garden of Ru'Hmet (`cop-working-r12`), the tower garden of 8-3,
/// reached from the palace hall.
pub const GARDEN_OF_RU_HMET: Zone = Zone {
    area: l::GARDEN_OF_RU_HMET,
    scene: l::GARDEN_OF_RU_HMET_SCENE,
    name: "The Garden of Ru'Hmet",
    stem: "garden-of-ru-hmet",
    // FNV-1a of the owned entity-name table (slot 6755, ROM3/3/17.DAT).
    entity_source: 0x34634de1f8d40279,
    spawn: RU_HMET_SPAWN,
};
// Authored spawns on sampled collision floor: Al'Taieu's on the south
// island below the causeway (the bake's own spawn is in a dip of the
// western rim); Hu'Xzoi's in its entry hall; Ru'Hmet's in the south
// corridor of its central tower (neither palace bake's own spawn reaches a
// Scout route).
const AL_TAIEU_SPAWN: Vec3 = Vec3::new(0., 0., -560.);
const HU_XZOI_SPAWN: Vec3 = Vec3::new(-20., -0.625, -340.);
const RU_HMET_SPAWN: Vec3 = Vec3::new(-420., 0., 224.);
/// Registry order (`landscapes::VERIFIED` after [`ULMIA_ZONES`]); kept apart
/// so the r1-r11 bakes stay reproducible.
pub const CHAPTER_EIGHT_ZONES: [Zone; 3] = [AL_TAIEU, GRAND_PALACE_OF_HU_XZOI, GARDEN_OF_RU_HMET];
/// Whether `area` is one of the [`CHAPTER_EIGHT_ZONES`].
pub fn is_chapter_eight(area: u16) -> bool {
    CHAPTER_EIGHT_ZONES.iter().any(|z| z.area == area)
}

/// Bibiki Bay (`cop-working-r14`), the 7-4 Dalham zone, reached from
/// Buburimu Peninsula.
pub const BIBIKI_BAY: Zone = Zone {
    area: l::BIBIKI_BAY,
    scene: l::BIBIKI_BAY_SCENE,
    name: "Bibiki Bay",
    stem: "bibiki-bay",
    // FNV-1a of the owned entity-name table (slot 6724, ROM3/2/114.DAT).
    entity_source: 0xa76c93c575426172,
    // The bake's own exploration spawn, on the canyon floor of the
    // mainland's south-west (sampled collision floor, drawn).
    spawn: Vec3::new(116.666664, 28.166666, 236.66667),
};
/// Registry order (`landscapes::VERIFIED` after [`CHAPTER_EIGHT_ZONES`]);
/// kept apart so the r1-r13 bakes stay reproducible.
pub const BIBIKI_ZONES: [Zone; 1] = [BIBIKI_BAY];
/// Whether `area` is one of the [`BIBIKI_ZONES`].
pub fn is_bibiki(area: u16) -> bool {
    BIBIKI_ZONES.iter().any(|z| z.area == area)
}

/// Empyreal Paradox (`cop-working-r19`, 27Q), the 8-4 Dawn arena, reached
/// only by the host from The Garden of Ru'Hmet's Cermet Portal. Its three
/// arena floors are type-5 effect programs (drawn by the 27Q opt-in effect
/// bake); the first arena (centre 520, 0, 520) stages the fight.
pub const EMPYREAL_PARADOX: Zone = Zone {
    area: l::EMPYREAL_PARADOX,
    scene: l::EMPYREAL_PARADOX_SCENE,
    name: "Empyreal Paradox",
    stem: "empyreal-paradox",
    // FNV-1a of the owned entity-name table (slot 6756, ROM3/3/18.DAT).
    entity_source: 0xb7f913f39ca25c85,
    // Authored entry on the first arena's collision floor, 25 m south of
    // its centre (the bake's own spawn is on the third arena).
    spawn: Vec3::new(520., 0., 495.),
};
/// Registry order (`landscapes::VERIFIED` after [`BIBIKI_ZONES`]); kept
/// apart so the r1-r18 bakes stay reproducible.
pub const PARADOX_ZONES: [Zone; 1] = [EMPYREAL_PARADOX];
/// Whether `area` is one of the [`PARADOX_ZONES`].
pub fn is_paradox(area: u16) -> bool {
    PARADOX_ZONES.iter().any(|z| z.area == area)
}

/// Any admitted zone of this module: [`ZONES`], [`SPIRE_ZONES`],
/// [`CHAPTER_TWO_ZONES`], [`CHAPTER_THREE_ZONES`], [`CHAPTER_FOUR_ZONES`],
/// [`CHAPTER_FIVE_ZONES`], [`LOUVERANCE_ZONES`], [`ULMIA_ZONES`],
/// [`CHAPTER_EIGHT_ZONES`], [`BIBIKI_ZONES`] or [`PARADOX_ZONES`].
pub fn zone(area: u16) -> Option<Zone> {
    ZONES
        .into_iter()
        .chain(SPIRE_ZONES)
        .chain(CHAPTER_TWO_ZONES)
        .chain(CHAPTER_THREE_ZONES)
        .chain(CHAPTER_FOUR_ZONES)
        .chain(CHAPTER_FIVE_ZONES)
        .chain(LOUVERANCE_ZONES)
        .chain(ULMIA_ZONES)
        .chain(CHAPTER_EIGHT_ZONES)
        .chain(BIBIKI_ZONES)
        .chain(PARADOX_ZONES)
        .find(|z| z.area == area)
}
pub fn zone_by_scene(scene: u64) -> Option<Zone> {
    ZONES
        .into_iter()
        .chain(SPIRE_ZONES)
        .chain(CHAPTER_TWO_ZONES)
        .chain(CHAPTER_THREE_ZONES)
        .chain(CHAPTER_FOUR_ZONES)
        .chain(CHAPTER_FIVE_ZONES)
        .chain(LOUVERANCE_ZONES)
        .chain(ULMIA_ZONES)
        .chain(CHAPTER_EIGHT_ZONES)
        .chain(BIBIKI_ZONES)
        .chain(PARADOX_ZONES)
        .find(|z| z.scene == scene)
}

use crate::zilart_zones::{Hostile, BAT_MODEL, EMPTY_MODEL, HUME_STANDIN};
const fn foe(id: u32, name: &'static str, enemy: u32, home: Vec3) -> Hostile {
    hostile(id, name, enemy, home, EMPTY_MODEL)
}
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
/// The Spire bosses: the first row of each Spire's owned per-arena triple
/// (rows 1-3 of its name table), bound to `cop-enemies.txt` (authored level
/// 70, no EXP or gil), on the owned Empty rig as a labelled stand-in (the
/// Empty variant-to-kind mapping is not decoded), at the centre of each
/// arena's dais. Placements are authored, not retail.
pub const HOLLA_SPIRE_FOES: [Hostile; 1] =
    [foe(0x01011001, "Wreaker", 3300, Vec3::new(0., -0.8, 0.))];
pub const DEM_SPIRE_FOES: [Hostile; 1] = [foe(
    0x01013001,
    "Progenerator",
    3301,
    Vec3::new(0., -0.8, 0.),
)];
pub const MEA_SPIRE_FOES: [Hostile; 1] = [foe(0x01015001, "Delver", 3302, Vec3::new(0., -0.8, 0.))];
/// 2-5 Ancient Vows (27D): the three Mammet-19 Epsilon, rows 1-3 of Monarch
/// Linn's owned name table (its first per-arena triple), bound to
/// `cop-enemies.txt` (authored level 70, no EXP or gil), in the basin at the
/// foot of the cliffs. No Mammet rig is confirmed in owned data (the `mame`
/// prefix models 31/301 are Mandragoras), so they use the Hume stand-in.
pub const LINN_FOES: [Hostile; 3] = [
    hostile(
        0x0101f001,
        "Mammet-19 Epsilon",
        3303,
        Vec3::new(6., -2.2, -6.),
        HUME_STANDIN,
    ),
    hostile(
        0x0101f002,
        "Mammet-19 Epsilon",
        3303,
        Vec3::new(10., -2.4, -2.),
        HUME_STANDIN,
    ),
    hostile(
        0x0101f003,
        "Mammet-19 Epsilon",
        3303,
        Vec3::new(6., -2.4, 2.),
        HUME_STANDIN,
    ),
];
/// Owned Diabolos rig (`diab`, monster model 25, `ROM/159/51.DAT`; model
/// 1145 converts to the identical cache), exported with
/// `creature_cache owned-hidden-defeat` because it has no death clip: the
/// opponent is hidden at defeat, so the aliased Downed slot is never drawn.
pub const DIABOLOS_MODEL: u64 = 0x10ffd558b3119016;
/// 3-3 The Road Forks (27E): Overgrown Ivy, the owned row of Carpenters'
/// Landing's table, fought in that zone once its "???" opens the
/// battlefield, on the cached Treant rig as a family stand-in (its retail
/// model is not decoded).
pub const IVY_FOES: [Hostile; 1] = [hostile(
    0x0100212d,
    "Overgrown Ivy",
    3350,
    Vec3::new(-64., -12., 130.),
    crate::zilart_zones::TREANT_MODEL,
)];
/// 3-3 The Road Forks (27E): Lioumere, the owned row of Attohwa Chasm's
/// table, fought there once the Loose Sand opens the battlefield. No owned
/// Antlion rig is decoded, so it uses the Hume stand-in.
pub const LIOUMERE_FOES: [Hostile; 1] = [hostile(
    0x0100708f,
    "Lioumere",
    3351,
    Vec3::new(-404., 4.488, -8.),
    HUME_STANDIN,
)];
/// 3-5 Darkness Named (27E): Diabolos, row 1 of The Shrouded Maw's owned
/// table (its first per-arena set), on the owned Diabolos rig, on the
/// static lower hall of the middle arena (the upper floor has no
/// collision). Authored level and placement; no EXP or gil.
pub const MAW_FOES: [Hostile; 1] = [hostile(
    0x0100a001,
    "Diabolos",
    3352,
    Vec3::new(5., -40., -15.),
    DIABOLOS_MODEL,
)];
/// Owned Dragon family rig already cached for the 84-area catalog
/// (`models/dragon.creature`, owned `ROM/5/62.DAT`, the Waughroon Shrine and
/// Balga's Dais Dragon): a dark, four-legged, winged and long-tailed wyrm
/// with its own death clip. Ouryu fights on it as a family presentation; no
/// retail model association is decoded.
pub const DRAGON_MODEL: u64 = 0x14b118bcf74157f0;
/// 4-2 The Savage (27F): Ouryu, row 10 of Monarch Linn's owned table (the
/// first Ouryu row), on the cached Dragon rig, in the basin south of the
/// Mammets. Authored level and placement; no EXP or gil. Monarch Linn holds
/// him only in a catalog with the chapter 4 zones ([`LINN_WITH_OURYU`]).
pub const SAVAGE_FOES: [Hostile; 1] = [hostile(
    0x0101f00a,
    "Ouryu",
    3353,
    Vec3::new(10., -2., -15.),
    DRAGON_MODEL,
)];
/// Monarch Linn's chapter 4 population: the Ancient Vows Mammets and Ouryu.
pub const LINN_WITH_OURYU: [Hostile; 4] =
    [LINN_FOES[0], LINN_FOES[1], LINN_FOES[2], SAVAGE_FOES[0]];
/// 4-3 The Secrets of Worship (27F): Old Professor Mariselle and her two
/// pupils, rows 66-68 of the Sacrarium's owned table, fought in their
/// classroom once its "???" opens the battlefield. No owned Fomor rig is
/// decoded, so all three use the Hume stand-in.
pub const MARISELLE_FOES: [Hostile; 3] = [
    hostile(
        0x0101c042,
        "Old Professor Mariselle",
        3354,
        Vec3::new(20., 2., 116.),
        HUME_STANDIN,
    ),
    hostile(
        0x0101c043,
        "Mariselle's Pupil",
        3355,
        Vec3::new(12., 2., 116.),
        HUME_STANDIN,
    ),
    hostile(
        0x0101c044,
        "Mariselle's Pupil",
        3355,
        Vec3::new(28., 2., 116.),
        HUME_STANDIN,
    ),
];
/// 5-2 Desires of Emptiness (27G): Procreator (row 2), Cumulator (row 7) and
/// Agonizer (row 1), the first per-arena set of the Spire of Vahzl's owned
/// table, in the order they are fought (retail: one at a time, Procreator
/// first). On the owned Empty rig as labelled stand-ins (which Empty variant
/// is which boss is not decoded), on the dais. Authored levels and
/// placements; no EXP or gil.
pub const DESIRES_FOES: [Hostile; 3] = [
    foe(0x01017002, "Procreator", 3356, Vec3::new(0., -0.8, 0.)),
    foe(0x01017007, "Cumulator", 3357, Vec3::new(-4., -0.8, 4.)),
    foe(0x01017001, "Agonizer", 3358, Vec3::new(4., -0.8, 4.)),
];
/// The owned Movalpolos moblin rig (`mova`, monster model 982, owned
/// `ROM/146/109.DAT`), exported by `creature_cache owned-attack-variant`
/// (`models/moblin.creature`, 27H): its own death, idle and move tracks, and
/// its one `atm5` attack variant as the strike.
pub const MOBLIN_MODEL: u64 = 0xd8d388d5376d44c2;
/// 5-3 A Century of Hardship (27H): Movamuq, Chekochuk, Trikotrak, Swipostik
/// and Bugbby, the first per-arena set of Mine Shaft #2716's owned table
/// (rows 1-5), on the middle arena's platform. The four moblins stand on the
/// owned moblin rig; Bugbby (a bugbear, no bugbear rig cached) on the Hume
/// stand-in. Authored levels and placements; no EXP or gil.
pub const CENTURY_FOES: [Hostile; 5] = [
    hostile(
        0x0100d001,
        "Movamuq",
        3410,
        Vec3::new(12., -2., 12.),
        MOBLIN_MODEL,
    ),
    hostile(
        0x0100d002,
        "Chekochuk",
        3411,
        Vec3::new(20., -2., 20.),
        MOBLIN_MODEL,
    ),
    hostile(
        0x0100d003,
        "Trikotrak",
        3412,
        Vec3::new(28., -2., 12.),
        MOBLIN_MODEL,
    ),
    hostile(
        0x0100d004,
        "Swipostik",
        3413,
        Vec3::new(12., -2., 28.),
        MOBLIN_MODEL,
    ),
    hostile(
        0x0100d005,
        "Bugbby",
        3414,
        Vec3::new(28., -2., 28.),
        HUME_STANDIN,
    ),
];
/// The owned bomb rig already cached for the 84-area catalog
/// (`models/bomb.creature`, owned `ROM/4/115.DAT`, selected for the Limit
/// Break Bombs), reused as a family STAND-IN for Snoll Tzar and the field
/// Snoll (27H2). No Snoll model is identified here.
pub const BOMB_MODEL: u64 = 0x12a60d5a4188f71d;
/// The owned rabbit rig already cached for the 84-area catalog (the 52-bone
/// candidate of owned `ROM/4/108.DAT`, `models/forest-hare.creature`), reused
/// as a family STAND-IN for Shikaree X's Rabbit and the Variable Hare (27H2).
/// No model of either is identified here.
pub const RABBIT_MODEL: u64 = 0xece9905b1b42a547;
/// 5-3 Flames for the Dead (27H2): Snoll Tzar, the first row of Bearclaw
/// Pinnacle's owned table, on the bomb STAND-IN rig, at the far end of
/// the first arena's cavern. Authored level and placement; no EXP or gil.
/// Retail's Hyperthermal Combustion ejection and Shu'Meyo Salt are not
/// staged.
pub const FLAMES_FOES: [Hostile; 1] = [hostile(
    0x01006001,
    "Snoll Tzar",
    3440,
    Vec3::new(-220., -0.5, 500.),
    BOMB_MODEL,
)];
/// 5-3 Head Wind (27H2): Shikaree Z, Y and X (rows 1-3 of Boneyard Gully's
/// first per-arena set) on the Hume stand-in (retail Mithra hunters; no
/// player-race rig is fought here), Shikaree Z's Wyvern (row 4) on the
/// cached wyvern rig and Shikaree X's Rabbit (row 5) on the cached rabbit
/// rig (both family stand-ins).
/// Authored levels and placements; no EXP or gil. The two pets are their
/// masters' called pets (`crate::monster_pets`, content/lsb/mob-pets.tsv):
/// hidden until Shikaree Z calls her Wyvern as she engages and Shikaree X
/// her Rabbit (again 15 seconds after her last call while it is not up),
/// and no condition of the win, which the three Shikaree's falls make
/// (`battlefield::Battlefield::must_fall`), as LandSandBoat's battlefield
/// has it.
pub const HEAD_WIND_FOES: [Hostile; 5] = [
    hostile(
        0x01008001,
        "Shikaree Z",
        3450,
        Vec3::new(-5., -0.05, -44.),
        HUME_STANDIN,
    ),
    hostile(
        0x01008002,
        "Shikaree Y",
        3451,
        Vec3::new(-1., 0., -40.),
        HUME_STANDIN,
    ),
    hostile(
        0x01008003,
        "Shikaree X",
        3452,
        Vec3::new(-9., -0.25, -40.),
        HUME_STANDIN,
    ),
    hostile(
        0x01008004,
        "Shikaree Z's Wyvern",
        3453,
        Vec3::new(-5., -0.59, -64.),
        WYVERN_MODEL,
    ),
    hostile(
        0x01008005,
        "Shikaree X's Rabbit",
        3454,
        Vec3::new(-1., -0.8, -64.),
        RABBIT_MODEL,
    ),
];
/// The owned Tenzen rig (`tenz`, monster model 1182, owned `ROM/151/126.DAT`,
/// file id 2482 = 1300 + 1182), exported with `creature_cache
/// owned-hidden-defeat` because it has no death clip (27I; previewed as an
/// armoured samurai with a katana): the opponent is hidden at defeat, so
/// the aliased Downed slot is never drawn.
pub const TENZEN_MODEL: u64 = 0x0e856d8019fd8dfe;
/// 6-2 A Place to Return (27I): Warder Aglaia, Euphrosyne and Thalia, rows
/// 277-279 of Misareaux Coast's owned table, on the cached doll rig as a
/// construct-family STAND-IN (no Warder model is identified), in the
/// meadow round the Dilapidated Gate. Authored levels and placements; no
/// EXP or gil.
pub const WARDER_FOES: [Hostile; 3] = [
    hostile(
        0x01019115,
        "Warder Aglaia",
        3474,
        Vec3::new(-48., 14.853, 20.),
        crate::zilart_zones::DOLL_MODEL,
    ),
    hostile(
        0x01019116,
        "Warder Euphrosyne",
        3474,
        Vec3::new(-40., 15.6, 28.),
        crate::zilart_zones::DOLL_MODEL,
    ),
    hostile(
        0x01019117,
        "Warder Thalia",
        3474,
        Vec3::new(-32., 15.184, 20.),
        crate::zilart_zones::DOLL_MODEL,
    ),
];
/// 7-4 Calm Before the Storm (27I): Boggelmann, row 281 of Misareaux
/// Coast's owned table, by the Storage Compartment. No Bugard rig is cached,
/// so it uses the Hume stand-in. Authored level and placement; no EXP or
/// gil.
pub const BOGGELMANN_FOES: [Hostile; 1] = [hostile(
    0x01019119,
    "Boggelmann",
    3475,
    Vec3::new(18., 16.278, -16.),
    HUME_STANDIN,
)];
/// 7-4 Calm Before the Storm (27I): the Cryptonberry Executor and three
/// Cryptonberry Assassins, rows 302-305 of Carpenters' Landing's owned
/// table, on the cached tonberry rig (confirmed family), by a "???" in the
/// valley. Authored levels and placements; no EXP or gil. Retail's Mijin
/// Gakure and the Assassins' later arrival are not staged.
pub const CRYPTONBERRY_FOES: [Hostile; 4] = [
    hostile(
        0x0100212e,
        "Cryptonberry Executor",
        3476,
        Vec3::new(-110., -12., 32.),
        crate::zilart_zones::TONBERRY_MODEL,
    ),
    hostile(
        0x0100212f,
        "Cryptonberry Assassin",
        3477,
        Vec3::new(-117., -12.125, 32.),
        crate::zilart_zones::TONBERRY_MODEL,
    ),
    hostile(
        0x01002130,
        "Cryptonberry Assassin",
        3477,
        Vec3::new(-103., -12.125, 32.),
        crate::zilart_zones::TONBERRY_MODEL,
    ),
    hostile(
        0x01002131,
        "Cryptonberry Assassin",
        3477,
        Vec3::new(-117., -12.8, 25.),
        crate::zilart_zones::TONBERRY_MODEL,
    ),
];
/// Omega's owned rig (27P): monster model 1077 (`ROM3/9/83.DAT`, family tag
/// `infe`), whose owned images are named `p_omega0`-`p_omega2`; the preview
/// is a four-legged mechanical walker. Exported with plain
/// `creature_cache owned` (it has a death clip). Model 1079 (`genu`) carries
/// the same images. Replaces the 27I doll stand-in; presentation only.
pub const OMEGA_MODEL: u64 = 0xc10545797f998107;
/// Ultima's owned rig (27P): monster model 1076 (`ROM3/9/82.DAT`, family tag
/// `genu`), whose owned images are named `ultima01`-`ultima03`; the preview
/// is a crested mechanical construct with long clawed arms and a tail.
/// Exported with plain `creature_cache owned`; model 1075 (`infe`, same
/// images) has no death clip. Replaces the 27I doll stand-in; presentation
/// only.
pub const ULTIMA_MODEL: u64 = 0x8eeaf6acda4d4fff;
/// 6-4 One to be Feared (27I): five Mammet-22 Zeta, then Omega, then Ultima,
/// rows 1-7 of Sealion's Den's owned table (its first per-arena set), on the
/// middle airship's deck. The `mame` candidates are Mandragoras (27D), so
/// the Mammets use the Hume stand-in. Omega and Ultima stood on the cached
/// doll rig until 27P and now use their owned rigs ([`OMEGA_MODEL`],
/// [`ULTIMA_MODEL`]). Authored levels and placements; no EXP or gil.
/// Retail's rest on the deck between the three stages is not staged.
pub const FEARED_FOES: [Hostile; 7] = [
    hostile(
        0x01020001,
        "Mammet-22 Zeta",
        3470,
        Vec3::new(5., 151.148, 148.),
        HUME_STANDIN,
    ),
    hostile(
        0x01020002,
        "Mammet-22 Zeta",
        3470,
        Vec3::new(9., 151.148, 148.),
        HUME_STANDIN,
    ),
    hostile(
        0x01020003,
        "Mammet-22 Zeta",
        3470,
        Vec3::new(0., 151.348, 151.),
        HUME_STANDIN,
    ),
    hostile(
        0x01020004,
        "Mammet-22 Zeta",
        3470,
        Vec3::new(0., 151.348, 155.),
        HUME_STANDIN,
    ),
    hostile(
        0x01020005,
        "Mammet-22 Zeta",
        3470,
        Vec3::new(10., 151.148, 156.),
        HUME_STANDIN,
    ),
    hostile(
        0x01020006,
        "Omega",
        3471,
        Vec3::new(-6., 151.148, 170.),
        OMEGA_MODEL,
    ),
    hostile(
        0x01020007,
        "Ultima",
        3472,
        Vec3::new(6., 151.148, 170.),
        ULTIMA_MODEL,
    ),
];
/// The waves of [`FEARED_FOES`]: the five Mammets together, then Omega,
/// then Ultima (`battlefield::Ledger::in_wave`).
pub const FEARED_WAVES: [usize; 3] = [5, 1, 1];
/// 7-5 The Warrior's Path (27I): Tenzen, row 22 of Sealion's Den's owned
/// table, on his owned rig ([`TENZEN_MODEL`]) in the middle of the deck.
/// Authored level and placement; no EXP or gil. Retail's three untargetable
/// helpers on the platform above are not staged, and he yields where retail
/// has him give up (he leaves the field at his defeat).
pub const TENZEN_FOES: [Hostile; 1] = [hostile(
    0x01020016,
    "Tenzen",
    3473,
    Vec3::new(0., 151.348, 164.),
    TENZEN_MODEL,
)];
/// Misareaux Coast's chapter 6 and 7 opponents: the Warders and Boggelmann.
pub const MISAREAUX_LATE_FOES: [Hostile; 4] = [
    WARDER_FOES[0],
    WARDER_FOES[1],
    WARDER_FOES[2],
    BOGGELMANN_FOES[0],
];
/// Sealion's Den's chapter 6 and 7 opponents: One to be Feared's seven and
/// Tenzen.
pub const DEN_LATE_FOES: [Hostile; 8] = [
    FEARED_FOES[0],
    FEARED_FOES[1],
    FEARED_FOES[2],
    FEARED_FOES[3],
    FEARED_FOES[4],
    FEARED_FOES[5],
    FEARED_FOES[6],
    TENZEN_FOES[0],
];
/// The chapter 6 and 7 opponents (27I) staged beside an earlier chapter's
/// population in the extended shape of its zone.
pub fn late_foes(area: u16) -> &'static [Hostile] {
    match area {
        l::MISAREAUX_COAST => &MISAREAUX_LATE_FOES,
        l::CARPENTERS_LANDING => &CRYPTONBERRY_FOES,
        l::SEALIONS_DEN => &DEN_LATE_FOES,
        _ => &[],
    }
}
/// The chapter 6 and 7 entrances (27I), residents of the extended shapes,
/// exact owned rows: Misareaux's Dilapidated Gate (row 313; row 312 is the
/// 4-2 session gate) opens A Place to Return and its Storage Compartment
/// (row 316) Boggelmann's fight; Carpenters' "???" (row 320; row 319 is the
/// Road Forks entrance) the Cryptonberries'; Sealion's Den's Airship Door
/// (row 127) One to be Feared and its Iron Gate (row 126) The Warrior's
/// Path. Which retail objects these are is not decoded; placements are
/// authored.
pub const LATE_RESIDENTS: [(u16, crate::norg::Resident); 5] = [
    (
        l::MISAREAUX_COAST,
        crate::norg::Resident {
            id: 0x01019140,
            row: 313,
            name: "Dilapidated Gate",
            home: Vec3::new(-40., 15.6, 12.),
        },
    ),
    (
        l::MISAREAUX_COAST,
        crate::norg::Resident {
            id: 0x01019143,
            row: 316,
            name: "Storage Compartment",
            home: Vec3::new(4., 15.75, -18.),
        },
    ),
    (
        l::CARPENTERS_LANDING,
        crate::norg::Resident {
            id: 0x01002142,
            row: 320,
            name: "???",
            home: Vec3::new(-110., -12.25, 18.),
        },
    ),
    (
        l::SEALIONS_DEN,
        crate::norg::Resident {
            id: 0x01020084,
            row: 127,
            name: "Airship Door",
            home: Vec3::new(0., 151.348, 134.),
        },
    ),
    (
        l::SEALIONS_DEN,
        crate::norg::Resident {
            id: 0x01020083,
            row: 126,
            name: "Iron Gate",
            home: Vec3::new(0., 151.348, 170.),
        },
    ),
];
/// The chapter 6 and 7 residents of a zone's extended shape.
pub fn late_residents(area: u16) -> impl Iterator<Item = crate::norg::Resident> {
    LATE_RESIDENTS
        .into_iter()
        .filter(move |(a, _)| *a == area)
        .map(|(_, r)| r)
}
/// The zones whose populations have a chapter 6 and 7 shape (27I).
pub const LATE_ZONES: [Zone; 3] = [MISAREAUX_COAST, CARPENTERS_LANDING, SEALIONS_DEN];
/// The base (pre-27I) residents of a [`LATE_ZONES`] zone.
fn base_residents(area: u16) -> Vec<crate::norg::Resident> {
    chapter_two_residents(area)
        .chain(chapter_three_residents(area))
        .chain(chapter_four_residents(area))
        .collect()
}
/// The base (pre-27I) hostiles of a [`LATE_ZONES`] zone.
fn base_hostiles(area: u16) -> Vec<Hostile> {
    field_hostiles(area)
        .iter()
        .chain(battlefield_foes(area))
        .copied()
        .collect()
}
/// Whether `area` is a [`LATE_ZONES`] zone in its extended (27I) shape.
pub fn is_late_shape(area: &crate::area::Definition) -> bool {
    // Beside the pack's own rows a zone may hold its field spawns.
    let stripped = crate::field_spawns::base(area);
    let area = stripped.as_ref().unwrap_or(area);
    let a = area.binding().area_ordinal;
    LATE_ZONES.iter().any(|z| z.area == a)
        && area.actors().len()
            == base_residents(a).len()
                + base_hostiles(a).len()
                + late_residents(a).count()
                + late_foes(a).len()
}
/// Whether a catalog's populations carry chapters 6 and 7 (27I): `Ok(false)`
/// when no [`LATE_ZONES`] zone is in its extended shape (the
/// `cop-working-r10` shape, where the line stops at 6-1), `Ok(true)` with
/// all three present once each and extended (each validated exactly), an
/// error for anything in between.
pub fn validate_late(areas: &[crate::area::Definition]) -> Result<bool, String> {
    // Beside the pack's own rows a zone may hold its field spawns.
    let areas = &crate::field_spawns::bases(areas)?;
    let mut extended = 0;
    for zone in LATE_ZONES {
        match areas
            .iter()
            .filter(|a| a.binding().area_ordinal == zone.area)
            .collect::<Vec<_>>()
            .as_slice()
        {
            [] => {}
            [area] => {
                validate_population(area)?;
                if is_late_shape(area) {
                    extended += 1;
                }
            }
            _ => return Err(format!("{} is listed more than once", zone.name)),
        }
    }
    match extended {
        0 => Ok(false),
        3 => Ok(true),
        _ => Err(
            "Chains of Promathia chapters 6 and 7 need Misareaux Coast, Carpenters' Landing and Sealion's Den extended together, or none; preserve saves"
                .into(),
        ),
    }
}
/// The owned Ghrah rig (27J): the only convertible file of the `guar`
/// family-tag cluster (owned slot 2460, `ROM3/10/45.DAT`, monster model 1160
/// by file id = 1300 + model id), whose preview is a sphere of hexagonal
/// plates round a glowing core, the Ghrah's ball form. It has no death clip,
/// so it is exported with `creature_cache owned-hidden-defeat`
/// (`models/ghrah.creature`), as Tenzen and Diabolos were; a defeated
/// battlefield opponent is hidden. Ix'ghrah's other forms are not staged.
pub const GHRAH_MODEL: u64 = 0xa5e84c92a7934a73;
const fn on(
    id: u32,
    name: &'static str,
    enemy: u32,
    x: f32,
    y: f32,
    z: f32,
    model: u64,
) -> Hostile {
    hostile(id, name, enemy, Vec3::new(x, y, z), model)
}
/// 8-1 Garden of Antiquity (27J): the nine Ru'aern of Al'Taieu's owned
/// table (rows 445-453), three trios woken at the three Rubious Crystals
/// (west, south, east), on the Hume stand-in (an Aern is a winged humanoid;
/// no Aern rig is identified). Authored levels and placements; no EXP or
/// gil.
pub const RUAERN_WEST: [Hostile; 3] = [
    on(0x010211bd, "Ru'aern", 3480, -484., 0., -150., HUME_STANDIN),
    on(0x010211be, "Ru'aern", 3480, -484., 0., -144., HUME_STANDIN),
    on(0x010211bf, "Ru'aern", 3480, -484., 0., -156., HUME_STANDIN),
];
pub const RUAERN_SOUTH: [Hostile; 3] = [
    on(0x010211c0, "Ru'aern", 3480, -184., 0., -550., HUME_STANDIN),
    on(0x010211c1, "Ru'aern", 3480, -184., 0., -544., HUME_STANDIN),
    on(0x010211c2, "Ru'aern", 3480, -184., 0., -556., HUME_STANDIN),
];
pub const RUAERN_EAST: [Hostile; 3] = [
    on(0x010211c3, "Ru'aern", 3480, 466., 0., -150., HUME_STANDIN),
    on(0x010211c4, "Ru'aern", 3480, 466., 0., -144., HUME_STANDIN),
    on(0x010211c5, "Ru'aern", 3480, 466., 0., -156., HUME_STANDIN),
];
/// Al'Taieu's battlefield opponents: the three trios.
pub const RUAERN_FOES: [Hostile; 9] = [
    RUAERN_WEST[0],
    RUAERN_WEST[1],
    RUAERN_WEST[2],
    RUAERN_SOUTH[0],
    RUAERN_SOUTH[1],
    RUAERN_SOUTH[2],
    RUAERN_EAST[0],
    RUAERN_EAST[1],
    RUAERN_EAST[2],
];
/// 8-2 A Fate Decided (27J): Ix'ghrah, Hu'Xzoi's owned row 333, on the owned
/// Ghrah rig ([`GHRAH_MODEL`], its ball form) in the north of the entry
/// hall. Authored level and placement; no EXP or gil. Retail's escort and
/// its form changes are not staged.
pub const IXGHRAH_FOES: [Hostile; 1] = [on(
    0x0102214d,
    "Ix'ghrah",
    3481,
    -20.,
    -0.625,
    -300.,
    GHRAH_MODEL,
)];
/// 8-3 When Angels Fall (27J): the four Ix'zdei of Ru'Hmet's owned table
/// (rows 435-438), the Burning Circle's two larger and two smaller pots, on
/// the cached doll rig as construct-family STAND-INS (no Zdei rig is
/// identified), in the west hall of the central tower. Authored levels and
/// placements; no EXP or gil.
pub const IXZDEI_FOES: [Hostile; 4] = [
    on(
        0x010231b3,
        "Ix'zdei",
        3482,
        -468.,
        0.,
        376.,
        crate::zilart_zones::DOLL_MODEL,
    ),
    on(
        0x010231b4,
        "Ix'zdei",
        3482,
        -468.,
        0.,
        384.,
        crate::zilart_zones::DOLL_MODEL,
    ),
    on(
        0x010231b5,
        "Ix'zdei",
        3483,
        -460.,
        0.,
        376.,
        crate::zilart_zones::DOLL_MODEL,
    ),
    on(
        0x010231b6,
        "Ix'zdei",
        3483,
        -460.,
        0.,
        384.,
        crate::zilart_zones::DOLL_MODEL,
    ),
];
/// The cached Sea Monk rig (27L): `models/sea-monk-a.creature` of the
/// 84-area catalog (owned `ROM/5/25.DAT`, the Fountain of Kings sea monk,
/// converted and checked in the nation finale staging), a family rig used
/// as Dalham's STAND-IN: Dalham is a Sea Monk in retail, but which owned
/// variant is his is not decoded.
pub const SEA_MONK_MODEL: u64 = 0xa0dbd5fff97f65bb;
/// 7-4 Calm Before the Storm's third fight (27L): Dalham, Bibiki Bay's owned
/// row 258, on the cached Sea Monk rig, in the palm basin of the mainland's
/// west. Authored level and placement; no EXP or gil.
pub const DALHAM_FOES: [Hostile; 1] = [on(
    0x01004102,
    "Dalham",
    3495,
    160.,
    28.,
    478.,
    SEA_MONK_MODEL,
)];
/// The owned `ston` rigs (27O): monster models 1056, 1058, 1060 and 1062
/// (`ROM/130/119`, `121`, `123`, `125.DAT`; file id = 1300 + model id),
/// exported with plain `creature_cache owned` once the texture walker stopped
/// taking their type-5 `rp*` records for images (`formats::texture`). Owned
/// tags: the family tag `ston` and the image names `orkstone`, `kameston`,
/// `yagston` and `gobst`. Previews: four dark, weathered stone statues (a
/// squat tusked figure, a hunched shell-backed one, a bird-headed one with
/// folded wings, an arched one with two ball weights), the stone-statue
/// family that Pso'Xja's owned "Gargoyle" rows name. Which variant is which
/// retail gargoyle is not decoded. Models 1057/1059/1061/1063 carry the same
/// images and are not used.
pub const GARGOYLE_MODELS: [u64; 4] = [
    0x03c8819ffaf422a6,
    0x1885f27cd9fc77d9,
    0xd4a44bfabfcc2cf9,
    0x8dca716e11761145,
];
/// The owned golem rig (27O): `gole` monster model 305 (`ROM/5/2.DAT`),
/// whose only image is named `golem`; its preview is a heavy sandstone
/// construct. Model 304 (`ROM/5/1.DAT`, the same body in dark stone) is the
/// cache already used as the construct-family stand-in
/// ([`crate::zilart_zones::DOLL_MODEL`]). Nunyunuwi is a golem in retail;
/// which owned variant is his is not decoded.
pub const GOLEM_MODEL: u64 = 0xb8029a971da26313;
/// Pso'Xja's field gargoyles (27O): the first four owned "Gargoyle" rows of
/// its table (rows 1-4), one on each `ston` rig, bound to `cop-enemies.txt`
/// at the Zilart field values (authored, not retail), in the hub level's
/// rooms and west corridor, clear of the spawn, the arrivals and the
/// session actors.
pub const PSOXJA_GARGOYLES: [Hostile; 4] = [
    on(
        0x01009001,
        "Gargoyle",
        3496,
        -30.,
        -0.247368,
        70.,
        GARGOYLE_MODELS[0],
    ),
    on(
        0x01009002,
        "Gargoyle",
        3497,
        -10.,
        -0.247368,
        50.,
        GARGOYLE_MODELS[1],
    ),
    on(
        0x01009003,
        "Gargoyle",
        3498,
        -20.,
        0.,
        28.,
        GARGOYLE_MODELS[2],
    ),
    on(
        0x01009004,
        "Gargoyle",
        3499,
        -30.,
        -0.071148,
        44.,
        GARGOYLE_MODELS[3],
    ),
];
/// 5-1 The Enduring Tumult of War's fight (27O): Nunyunuwi, Pso'Xja's owned
/// row 281, on the owned golem rig, in the upper corridor west of the Stone
/// Door, hidden until the door opens his battlefield. Authored level and
/// placement; no EXP or gil.
pub const NUNYUNUWI_FOES: [Hostile; 1] =
    [on(0x01009119, "Nunyunuwi", 3500, 6., 0., 70., GOLEM_MODEL)];
/// The owned Promathia rig (27Q): `prox` monster model 1072
/// (`ROM3/10/31.DAT`; file id = 1300 + model id), exported with
/// `creature_cache owned-hidden-defeat` (neither 1072 nor 1073 carries a
/// death clip, so the body is hidden on defeat). Owned image names `proma1-3`
/// and `pro_att *`; preview: a pale humanoid with eight purple blade wings.
/// 1073 carries the same body with two extra attack images (pink ring
/// effects in its preview); 1072 is the cleaner of the two. Which retail form
/// each is, is not decoded.
pub const PROMATHIA_MODEL: u64 = 0xb5da257619258380;
/// 8-4 Dawn's fight (27Q): Promathia, Empyreal Paradox's owned row 1 (the
/// first arena's), on the owned prox rig, 10 m north of the first arena's
/// centre, hidden until Dawn opens. Authored level and placement; no EXP or
/// gil. Prishe and Selh'teus (rows 75 and 76) are not staged: this engine has
/// no allied-NPC combat, so they are excluded, not allies.
pub const DAWN_FOES: [Hostile; 1] = [on(
    0x01024001,
    "Promathia",
    3501,
    520.,
    0.,
    530.,
    PROMATHIA_MODEL,
)];
/// Whether a catalog's populations carry Empyreal Paradox (27Q): `Ok(false)`
/// without it (`cop-working-r18` and earlier, where Dawn stays authored),
/// `Ok(true)` with it holding exactly Promathia, an error if it is listed
/// twice.
pub fn validate_paradox(areas: &[crate::area::Definition]) -> Result<bool, String> {
    // Beside the pack's own rows a zone may hold its field spawns.
    let areas = &crate::field_spawns::bases(areas)?;
    match areas
        .iter()
        .filter(|a| a.binding().area_ordinal == EMPYREAL_PARADOX.area)
        .collect::<Vec<_>>()
        .as_slice()
    {
        [] => Ok(false),
        [area] => {
            validate_population(area)?;
            Ok(true)
        }
        _ => Err("Empyreal Paradox is listed more than once".into()),
    }
}
/// The hostiles Pso'Xja's extended shape (27O) adds to its 27E population.
pub fn psoxja_foes(area: u16) -> &'static [Hostile] {
    if area == PSOXJA.area {
        &PSOXJA_GARGOYLES
    } else {
        &[]
    }
}
/// Nunyunuwi in Pso'Xja's extended shape, an opponent hidden until opened.
pub fn psoxja_opponents(area: u16) -> &'static [Hostile] {
    if area == PSOXJA.area {
        &NUNYUNUWI_FOES
    } else {
        &[]
    }
}
/// Whether `area` is Pso'Xja in its extended (27O) shape: its 27E field
/// hostiles, the gargoyles and Nunyunuwi.
pub fn is_psoxja_shape(area: &crate::area::Definition) -> bool {
    // Beside the pack's own rows a zone may hold its field spawns.
    let stripped = crate::field_spawns::base(area);
    let area = stripped.as_ref().unwrap_or(area);
    let a = area.binding().area_ordinal;
    a == PSOXJA.area
        && area.actors().len()
            == field_hostiles(a).len() + psoxja_foes(a).len() + psoxja_opponents(a).len()
}
/// Whether a catalog's populations carry Pso'Xja's extended shape (27O):
/// `Ok(false)` without Pso'Xja or with its 27E shape (`cop-working-r16`
/// and earlier, where Nunyunuwi stays an authored outcome), `Ok(true)` with
/// it once and extended (validated exactly), an error if it is listed twice.
pub fn validate_psoxja(areas: &[crate::area::Definition]) -> Result<bool, String> {
    // Beside the pack's own rows a zone may hold its field spawns.
    let areas = &crate::field_spawns::bases(areas)?;
    match areas
        .iter()
        .filter(|a| a.binding().area_ordinal == PSOXJA.area)
        .collect::<Vec<_>>()
        .as_slice()
    {
        [] => Ok(false),
        [area] => {
            validate_population(area)?;
            Ok(is_psoxja_shape(area))
        }
        _ => Err("Pso'Xja is listed more than once".into()),
    }
}
/// The battlefield opponents staged in a zone of this module: a Spire's
/// boss, the Ancient Vows Mammets, a Road Forks opponent, Diabolos,
/// Mariselle's class or the Desires of Emptiness Empty. Ouryu is listed separately ([`savage_foes`]) because
/// Monarch Linn holds him only from chapter 4.
pub fn battlefield_foes(area: u16) -> &'static [Hostile] {
    match area {
        l::SPIRE_OF_HOLLA => &HOLLA_SPIRE_FOES,
        l::SPIRE_OF_DEM => &DEM_SPIRE_FOES,
        l::SPIRE_OF_MEA => &MEA_SPIRE_FOES,
        l::MONARCH_LINN => &LINN_FOES,
        l::CARPENTERS_LANDING => &IVY_FOES,
        l::ATTOHWA_CHASM => &LIOUMERE_FOES,
        l::SHROUDED_MAW => &MAW_FOES,
        l::SACRARIUM => &MARISELLE_FOES,
        l::SPIRE_OF_VAHZL => &DESIRES_FOES,
        l::MINE_SHAFT => &CENTURY_FOES,
        l::BEARCLAW_PINNACLE => &FLAMES_FOES,
        l::BONEYARD_GULLY => &HEAD_WIND_FOES,
        l::AL_TAIEU => &RUAERN_FOES,
        l::GRAND_PALACE_OF_HU_XZOI => &IXGHRAH_FOES,
        l::GARDEN_OF_RU_HMET => &IXZDEI_FOES,
        l::BIBIKI_BAY => &DALHAM_FOES,
        l::EMPYREAL_PARADOX => &DAWN_FOES,
        _ => &[],
    }
}
/// The chapter 4 battlefield opponents staged beside an earlier chapter's:
/// Ouryu in Monarch Linn.
pub fn savage_foes(area: u16) -> &'static [Hostile] {
    if area == l::MONARCH_LINN {
        &SAVAGE_FOES
    } else {
        &[]
    }
}
/// Every battlefield opponent a zone of this module may hold (from 27I also
/// the chapter 6 and 7 opponents of an extended shape).
pub fn arena_opponents(area: u16) -> impl Iterator<Item = &'static Hostile> {
    battlefield_foes(area)
        .iter()
        .chain(savage_foes(area))
        .chain(late_foes(area))
        .chain(psoxja_opponents(area))
}

/// Owned Gigas rig already cached for the 84-area catalog
/// (`models/gigas.creature`), a family presentation.
pub const GIGAS_MODEL: u64 = 0xab5bc096ba9f5da9;
/// Owned Orc rig already cached (`models/rank2-orc.creature`).
pub const ORC_MODEL: u64 = 0x68bb8110a71a54a3;
/// Owned Wyvern rig already cached (`models/wyvern.creature`): the drakes of
/// Riverne stand on it as a family stand-in (no drake rig is decoded).
pub const WYVERN_MODEL: u64 = 0x2d5ab591e3a5b664;
/// Chapter 2 field hostiles (27D). Exact owned identities and names from each
/// zone's own name table, bound to `cop-enemies.txt` (authored levels 65-72
/// with the Zilart field values for EXP and gil, not retail). Fomors and the
/// Minotaur have no owned rig here and use the Hume stand-in; Gigas, Orcs
/// and bats reuse cached family rigs; Firedrakes stand on the wyvern rig.
/// Placements are authored on level, collision-supported ground clear of the
/// spawn, the passages and the mission residents.
pub const MISAREAUX_HOSTILES: [Hostile; 6] = [
    hostile(
        0x01019057,
        "Gigas Braver",
        3320,
        Vec3::new(55., 15.28, 60.),
        GIGAS_MODEL,
    ),
    hostile(
        0x01019058,
        "Gigas Martialist",
        3321,
        Vec3::new(75., 15.83, 50.),
        GIGAS_MODEL,
    ),
    hostile(
        0x0101905a,
        "Orcish Trooper",
        3322,
        Vec3::new(70., 15.76, 75.),
        ORC_MODEL,
    ),
    hostile(
        0x0101905b,
        "Orcish Bowshooter",
        3322,
        Vec3::new(85., 15.88, 30.),
        ORC_MODEL,
    ),
    hostile(
        0x01019034,
        "Fomor Warrior",
        3323,
        Vec3::new(40., 15.7, 50.),
        HUME_STANDIN,
    ),
    hostile(
        0x01019035,
        "Fomor Thief",
        3323,
        Vec3::new(100., 15.05, 45.),
        HUME_STANDIN,
    ),
];
pub const PHOMIUNA_HOSTILES: [Hostile; 4] = [
    hostile(
        0x0101b051,
        "Minotaur",
        3330,
        Vec3::new(36., 5.97, -20.),
        HUME_STANDIN,
    ),
    hostile(
        0x0101b05e,
        "Fomor Monk",
        3331,
        Vec3::new(0., -1., 20.),
        HUME_STANDIN,
    ),
    hostile(
        0x0101b05f,
        "Fomor Samurai",
        3331,
        Vec3::new(30., -1., 20.),
        HUME_STANDIN,
    ),
    hostile(
        0x0101b019,
        "Canal Bats",
        3332,
        Vec3::new(-20., 6., -44.),
        BAT_MODEL,
    ),
];
pub const RIVERNE_A01_HOSTILES: [Hostile; 2] = [
    hostile(
        0x0101e043,
        "Firedrake",
        3340,
        Vec3::new(40., 0., 400.),
        WYVERN_MODEL,
    ),
    hostile(
        0x0101e044,
        "Firedrake",
        3340,
        Vec3::new(70., -0.28, 390.),
        WYVERN_MODEL,
    ),
];
/// Owned family rigs already cached for the 84-area catalog, reused by the
/// chapter 3 field hostiles (27E): `models/funguar.creature`,
/// `models/tiger.creature`, `models/goblin.creature`,
/// `models/valkurm-hill-lizard.creature` and `models/skeleton-warrior.creature`.
pub const FUNGUAR_MODEL: u64 = 0x3ba02367cfcb1da0;
pub const TIGER_MODEL: u64 = 0x67d77cfed3fc4039;
pub const GOBLIN_MODEL: u64 = 0x1cc7cdbc5996a550;
pub const LIZARD_MODEL: u64 = 0xd9053ab8485f8fc8;
pub const SKELETON_MODEL: u64 = 0xa44c6f60d98e31e8;
/// Chapter 3 field hostiles (27E). Exact owned identities and names from each
/// zone's own name table, bound to `cop-enemies.txt` (authored levels with the
/// Zilart field values for EXP and gil, not retail), on cached family rigs:
/// Marsh Funguars, a Forest Tiger, an Attohwa Coeurl, Goblins, a Tomb Warrior
/// (skeleton), a Labyrinth Lizard, a Dire Bat and a Cryptonberry Stalker
/// (tonberry). Pso'Xja's Gargoyles are omitted (their `ston` rig is
/// blocked). Placements are authored on level, collision-supported ground
/// clear of the spawn, the passages and the residents.
pub const CARPENTERS_HOSTILES: [Hostile; 3] = [
    hostile(
        0x0100205b,
        "Marsh Funguar",
        3360,
        Vec3::new(-112., -12.1, 76.),
        FUNGUAR_MODEL,
    ),
    hostile(
        0x0100205c,
        "Marsh Funguar",
        3360,
        Vec3::new(-94., -12., 88.),
        FUNGUAR_MODEL,
    ),
    hostile(
        0x01002066,
        "Forest Tiger",
        3361,
        Vec3::new(-52., -12.5, 52.),
        TIGER_MODEL,
    ),
];
pub const ATTOHWA_HOSTILES: [Hostile; 3] = [
    hostile(
        0x01007015,
        "Attohwa Coeurl",
        3370,
        Vec3::new(-352., 4.1, -4.),
        crate::zilart_zones::COEURL_MODEL,
    ),
    hostile(
        0x01007019,
        "Goblin Smithy",
        3371,
        Vec3::new(-344., 4.5, 8.),
        GOBLIN_MODEL,
    ),
    hostile(
        0x01007103,
        "Tomb Warrior",
        3372,
        Vec3::new(-364., 4., -4.),
        SKELETON_MODEL,
    ),
];
pub const PSOXJA_HOSTILES: [Hostile; 4] = [
    hostile(
        0x01009071,
        "Labyrinth Lizard",
        3380,
        Vec3::new(-30., 0., 36.),
        LIZARD_MODEL,
    ),
    hostile(
        0x01009044,
        "Dire Bat",
        3381,
        Vec3::new(-6., -0.8, 28.),
        BAT_MODEL,
    ),
    hostile(
        0x01009029,
        "Cryptonberry Stalker",
        3382,
        Vec3::new(-30., 0., 52.),
        crate::zilart_zones::TONBERRY_MODEL,
    ),
    hostile(
        0x01009042,
        "Goblin Bandit",
        3383,
        Vec3::new(-10., -0.247, 72.),
        GOBLIN_MODEL,
    ),
];
/// Owned family rigs already cached for the 84-area catalog, reused by the
/// Sacrarium's field hostiles (27F): `models/skeleton-mage.creature` (its
/// Liches) and `models/ahriman.creature` (its Gazer).
pub const SKELETON_MAGE_MODEL: u64 = 0xec6e4b1e3baaff4c;
pub const AHRIMAN_MODEL: u64 = 0x524842d1e6885361;
/// Chapter 4 field hostiles (27F): the Sacrarium's Liches (skeleton-mage
/// rig), a Gazer (ahriman rig) and a Fomor Paladin (Hume stand-in), exact
/// owned identities of its name table, bound to `cop-enemies.txt` (authored
/// levels with the Zilart field values for EXP and gil, not retail), in the
/// great hall clear of the spawn. Its Mummies, Stegotaurs and spiders have no
/// cached rig and are omitted; the Keremet NM is not placed (its role and
/// rig are not decoded). Sealion's Den has no field hostiles.
pub const SACRARIUM_HOSTILES: [Hostile; 4] = [
    hostile(
        0x0101c00b,
        "Lich",
        3390,
        Vec3::new(-90., 0., 20.),
        SKELETON_MAGE_MODEL,
    ),
    hostile(
        0x0101c00d,
        "Lich",
        3390,
        Vec3::new(-90., 0., -20.),
        SKELETON_MAGE_MODEL,
    ),
    hostile(
        0x0101c001,
        "Gazer",
        3391,
        Vec3::new(-60., 0., 26.),
        AHRIMAN_MODEL,
    ),
    hostile(
        0x0101c041,
        "Fomor Paladin",
        3392,
        Vec3::new(-60., 0., -26.),
        HUME_STANDIN,
    ),
];
/// Chapter 5 field hostiles (27G): a Wanderer, a Weeper and a Thinker of
/// Promyvion - Vahzl (owned rows 6, 8 and 47) on the owned Empty rig, bound
/// to `cop-enemies.txt` (authored levels with the Zilart field values for
/// EXP and gil, not retail), on the west of the entry island clear of the
/// spawn, the Memory Flux and the passages. Its floor NMs (Propagator,
/// Solicitor, Ponderer) are not placed. The Spire has no field hostiles.
pub const VAHZL_HOSTILES: [Hostile; 3] = [
    foe(0x01016006, "Wanderer", 3400, Vec3::new(-40., 0., 20.)),
    foe(0x01016008, "Weeper", 3401, Vec3::new(-20., 0., 40.)),
    foe(0x0101602f, "Thinker", 3402, Vec3::new(-48., 0., 40.)),
];
/// Louverance's path field hostiles (27H): a Moblin Pickman (moblin rig), a
/// Goblin Craftsman (goblin rig) and Dark Bats (bat rig) of Oldton
/// Movalpolos (owned rows 9, 7, 6), and a Moblin Workman, a Goblin Foreman
/// and a Dire Bat of Newton Movalpolos (rows 16, 1, 25), bound to
/// `cop-enemies.txt` (authored levels with the Zilart field values for EXP
/// and gil, not retail), on level walkways clear of the spawns, the residents
/// and the passages. Mine Shaft #2716 has no field hostiles.
pub const OLDTON_HOSTILES: [Hostile; 3] = [
    hostile(
        0x0100b009,
        "Moblin Pickman",
        3420,
        Vec3::new(-302., 0., 252.),
        MOBLIN_MODEL,
    ),
    hostile(
        0x0100b007,
        "Goblin Craftsman",
        3421,
        Vec3::new(-302., 0., 204.),
        GOBLIN_MODEL,
    ),
    hostile(
        0x0100b006,
        "Dark Bats",
        3422,
        Vec3::new(-260., 0., 168.),
        BAT_MODEL,
    ),
];
pub const NEWTON_HOSTILES: [Hostile; 3] = [
    hostile(
        0x0100c010,
        "Moblin Workman",
        3430,
        Vec3::new(-252., -8.1, -180.),
        MOBLIN_MODEL,
    ),
    hostile(
        0x0100c001,
        "Goblin Foreman",
        3431,
        Vec3::new(-232., -8.1, -180.),
        GOBLIN_MODEL,
    ),
    hostile(
        0x0100c019,
        "Dire Bat",
        3432,
        Vec3::new(-300., -7.9, -152.),
        BAT_MODEL,
    ),
];
/// Ulmia's path field hostiles (27H2): three Uleguerand Range rows bound to
/// `cop-enemies.txt` (authored levels with the Zilart field values for EXP
/// and gil, not retail): a Variable Hare (row 1) on the cached rabbit rig,
/// an Uleguerand Tiger (row 4) on the cached tiger rig and a Snoll (row 22)
/// on the cached bomb rig (all family stand-ins), on level snow in the valley clear of the spawn and the
/// passages. Bearclaw Pinnacle and Boneyard Gully have none.
pub const ULEGUERAND_HOSTILES: [Hostile; 3] = [
    hostile(
        0x01005001,
        "Variable Hare",
        3460,
        Vec3::new(-88., 175.6, 24.),
        RABBIT_MODEL,
    ),
    hostile(
        0x01005004,
        "Uleguerand Tiger",
        3461,
        Vec3::new(-60., 175., 40.),
        TIGER_MODEL,
    ),
    hostile(
        0x01005016,
        "Snoll",
        3462,
        Vec3::new(-40., 175., 48.),
        BOMB_MODEL,
    ),
];
/// Chapter 8 field hostiles (27J): two Ul'aern of Al'Taieu (owned rows 1
/// and 2) on the Hume stand-in on the north island; an Eo'aern (row 83, Hume
/// stand-in) and an Eo'zdei (row 2, cached doll rig) at the two ends of
/// Hu'Xzoi's hall; an Aw'aern (row 13) and an Aw'zdei (row 93) in Ru'Hmet's
/// side rooms, the same stand-ins. All family STAND-INS (no Aern or Zdei rig
/// is identified), bound to `cop-enemies.txt` with the Zilart field values
/// for EXP and gil (authored, not retail).
pub const AL_TAIEU_HOSTILES: [Hostile; 2] = [
    on(0x01021001, "Ul'aern", 3490, -100., 0., 500., HUME_STANDIN),
    on(0x01021002, "Ul'aern", 3490, 100., 0., 500., HUME_STANDIN),
];
pub const HU_XZOI_HOSTILES: [Hostile; 2] = [
    on(0x01022053, "Eo'aern", 3491, 52., -4.5, -320., HUME_STANDIN),
    on(
        0x01022002,
        "Eo'zdei",
        3492,
        -92.,
        -4.5,
        -320.,
        crate::zilart_zones::DOLL_MODEL,
    ),
];
pub const RU_HMET_HOSTILES: [Hostile; 2] = [
    on(
        0x0102300d,
        "Aw'aern",
        3493,
        -492.,
        0.125,
        264.,
        HUME_STANDIN,
    ),
    on(
        0x0102305d,
        "Aw'zdei",
        3494,
        -348.,
        0.125,
        264.,
        crate::zilart_zones::DOLL_MODEL,
    ),
];
/// The field hostiles of a chapter 2, 3, 4, 5 or 8 zone or of Louverance's
/// or Ulmia's path.
pub fn field_hostiles(area: u16) -> &'static [Hostile] {
    match area {
        l::AL_TAIEU => &AL_TAIEU_HOSTILES,
        l::GRAND_PALACE_OF_HU_XZOI => &HU_XZOI_HOSTILES,
        l::GARDEN_OF_RU_HMET => &RU_HMET_HOSTILES,
        l::ULEGUERAND_RANGE => &ULEGUERAND_HOSTILES,
        l::OLDTON_MOVALPOLOS => &OLDTON_HOSTILES,
        l::NEWTON_MOVALPOLOS => &NEWTON_HOSTILES,
        l::PROMYVION_VAHZL => &VAHZL_HOSTILES,
        l::SACRARIUM => &SACRARIUM_HOSTILES,
        l::MISAREAUX_COAST => &MISAREAUX_HOSTILES,
        l::PHOMIUNA_AQUEDUCTS => &PHOMIUNA_HOSTILES,
        l::RIVERNE_A01 => &RIVERNE_A01_HOSTILES,
        l::CARPENTERS_LANDING => &CARPENTERS_HOSTILES,
        l::ATTOHWA_CHASM => &ATTOHWA_HOSTILES,
        l::PSOXJA => &PSOXJA_HOSTILES,
        _ => &[],
    }
}
/// Chapter 2 mission residents (27D), Norg-style: owned identities and rows
/// of each zone's own name table at authored places on collision-supported
/// ground. Ulmia (Misareaux row 323) speaks for 2-4 An Eternal Melody; an
/// Iron Gate (Phomiuna row 227) closes 2-3 Distant Beliefs; the Spatial
/// Displacement (Riverne A01 row 229) is the entrance to Monarch Linn's 2-5
/// Ancient Vows battlefield.
pub const CHAPTER_TWO_RESIDENTS: [(u16, crate::norg::Resident); 3] = [
    (
        l::MISAREAUX_COAST,
        crate::norg::Resident {
            id: 0x0101914a,
            row: 323,
            name: "Ulmia",
            home: Vec3::new(110., 15.53, 70.),
        },
    ),
    (
        l::PHOMIUNA_AQUEDUCTS,
        crate::norg::Resident {
            id: 0x0101b0e9,
            row: 227,
            name: "Iron Gate",
            home: Vec3::new(56., 6.11, -20.),
        },
    ),
    (
        l::RIVERNE_A01,
        crate::norg::Resident {
            id: 0x0101e0ee,
            row: 229,
            name: "Spatial Displacement",
            home: Vec3::new(116., -8., 368.),
        },
    ),
];
/// The mission residents of a chapter 2 zone.
pub fn chapter_two_residents(area: u16) -> impl Iterator<Item = crate::norg::Resident> {
    CHAPTER_TWO_RESIDENTS
        .into_iter()
        .filter(move |(a, _)| *a == area)
        .map(|(_, r)| r)
}
/// Chapter 3 battlefield entrances (27E), Norg-style residents: owned
/// identities and rows of each zone's own name table at authored places on
/// level, collision-supported ground. A "???" in Carpenters' Landing (row
/// 319) opens the Overgrown Ivy battlefield of 3-3 The Road Forks; the Loose
/// Sand of Attohwa Chasm (row 412) opens the Lioumere one. Which retail
/// object spawns each NM is not decoded.
pub const CHAPTER_THREE_RESIDENTS: [(u16, crate::norg::Resident); 2] = [
    (
        l::CARPENTERS_LANDING,
        crate::norg::Resident {
            id: 0x01002141,
            row: 319,
            name: "???",
            home: Vec3::new(-82., -12.35, 130.),
        },
    ),
    (
        l::ATTOHWA_CHASM,
        crate::norg::Resident {
            id: 0x010071d7,
            row: 412,
            name: "Loose Sand",
            home: Vec3::new(-436., 4., -4.),
        },
    ),
];
/// The battlefield entrance residents of a chapter 3 zone.
pub fn chapter_three_residents(area: u16) -> impl Iterator<Item = crate::norg::Resident> {
    CHAPTER_THREE_RESIDENTS
        .into_iter()
        .filter(move |(a, _)| *a == area)
        .map(|(_, r)| r)
}
/// Chapter 4 residents (27F), Norg-style: owned identities and rows of each
/// zone's own name table at authored places on level, collision-supported
/// ground. A "???" in the Sacrarium's northern classroom (row 237) opens the
/// 4-3 The Secrets of Worship battlefield; Prishe (Sealion's Den row 130)
/// speaks for 4-4 Slanderous Utterings on the middle airship's deck. Which
/// retail object wakes Mariselle is not decoded.
pub const CHAPTER_FOUR_RESIDENTS: [(u16, crate::norg::Resident); 2] = [
    (
        l::SACRARIUM,
        crate::norg::Resident {
            id: 0x0101c0f3,
            row: 237,
            name: "???",
            home: Vec3::new(20., 2., 100.),
        },
    ),
    (
        l::SEALIONS_DEN,
        crate::norg::Resident {
            id: 0x0102008c,
            row: 130,
            name: "Prishe",
            home: Vec3::new(7., 151.148, 160.),
        },
    ),
];
/// The residents of a chapter 4 zone.
pub fn chapter_four_residents(area: u16) -> impl Iterator<Item = crate::norg::Resident> {
    CHAPTER_FOUR_RESIDENTS
        .into_iter()
        .filter(move |(a, _)| *a == area)
        .map(|(_, r)| r)
}
/// Chapter 5 residents (27G), Norg-style: the first "Memory Flux" row of
/// Promyvion - Vahzl's owned table (row 373) on the entry island, the
/// entrance to the Spire of Vahzl's 5-2 Desires of Emptiness battlefield.
/// Retail places it at the top of the Promyvion's floors; those floors and
/// their own Memory Flux warps are not staged.
pub const CHAPTER_FIVE_RESIDENTS: [(u16, crate::norg::Resident); 1] = [(
    l::PROMYVION_VAHZL,
    crate::norg::Resident {
        id: 0x0101617c,
        row: 373,
        name: "Memory Flux",
        home: Vec3::new(36., 0., -4.),
    },
)];
/// The residents of a chapter 5 zone.
pub fn chapter_five_residents(area: u16) -> impl Iterator<Item = crate::norg::Resident> {
    CHAPTER_FIVE_RESIDENTS
        .into_iter()
        .filter(move |(a, _)| *a == area)
        .map(|(_, r)| r)
}
/// Louverance's path residents (27H), Norg-style, exact owned rows of each
/// zone's table: Louverance (Oldton row 210) on the north bridge, the 5-3
/// speaker who sends the player for the lever; the Rusty Lever (Oldton row
/// 198) further along the bridge, the A Century of Hardship entrance; and
/// the Moblin Showman (Newton row 204) on the west walkway, who hands over
/// the shaft's operating lever. Which retail objects these are is not
/// decoded; placements are authored.
pub const LOUVERANCE_RESIDENTS: [(u16, crate::norg::Resident); 3] = [
    (
        l::OLDTON_MOVALPOLOS,
        crate::norg::Resident {
            id: 0x0100b0de,
            row: 210,
            name: "Louverance",
            home: Vec3::new(-340., 8., 404.),
        },
    ),
    (
        l::OLDTON_MOVALPOLOS,
        crate::norg::Resident {
            id: 0x0100b0cd,
            row: 198,
            name: "Rusty Lever",
            home: Vec3::new(-340., 8., 360.),
        },
    ),
    (
        l::NEWTON_MOVALPOLOS,
        crate::norg::Resident {
            id: 0x0100c0cd,
            row: 204,
            name: "Moblin Showman",
            home: Vec3::new(-300., -8., -180.),
        },
    ),
];
/// The residents of a Louverance's path zone.
pub fn louverance_residents(area: u16) -> impl Iterator<Item = crate::norg::Resident> {
    LOUVERANCE_RESIDENTS
        .into_iter()
        .filter(move |(a, _)| *a == area)
        .map(|(_, r)| r)
}
/// Ulmia's path residents (27H2), Norg-style, exact owned rows: Bearclaw
/// Pinnacle's first Wind Pillar (row 87), the Flames for the Dead entrance,
/// and Boneyard Gully's first Dark Miasma (row 213), the Head Wind entrance.
/// Which retail objects these are is not decoded; placements are authored.
pub const ULMIA_RESIDENTS: [(u16, crate::norg::Resident); 2] = [
    (
        l::BEARCLAW_PINNACLE,
        crate::norg::Resident {
            id: 0x01006060,
            row: 87,
            name: "Wind Pillar",
            home: Vec3::new(-220., -0.26, 464.),
        },
    ),
    (
        l::BONEYARD_GULLY,
        crate::norg::Resident {
            id: 0x010080de,
            row: 213,
            name: "Dark Miasma",
            home: Vec3::new(-37., 0., -44.),
        },
    ),
];
/// The residents of an Ulmia's path zone.
pub fn ulmia_residents(area: u16) -> impl Iterator<Item = crate::norg::Resident> {
    ULMIA_RESIDENTS
        .into_iter()
        .filter(move |(a, _)| *a == area)
        .map(|(_, r)| r)
}
/// Chapter 8 residents (27J), Norg-style, exact owned rows: Al'Taieu's three
/// Rubious Crystals (rows 509-511; west, south and east, the 8-1 Garden of
/// Antiquity entrances), Hu'Xzoi's first Cermet Portal (row 383, the 8-2 A
/// Fate Decided entrance) in the west of the hall and Ru'Hmet's first
/// Particle Gate after the Luminous Convergence (row 456, the 8-3 When
/// Angels Fall entrance; retail's Burning Circle gate on the third floor) in
/// the central tower. Which retail objects these are is not decoded;
/// placements are authored.
pub const CHAPTER_EIGHT_RESIDENTS: [(u16, crate::norg::Resident); 5] = [
    (
        l::AL_TAIEU,
        crate::norg::Resident {
            id: 0x01021203,
            row: 509,
            name: "Rubious Crystal",
            home: Vec3::new(-500., 0., -150.),
        },
    ),
    (
        l::AL_TAIEU,
        crate::norg::Resident {
            id: 0x01021204,
            row: 510,
            name: "Rubious Crystal",
            home: Vec3::new(-200., 0., -550.),
        },
    ),
    (
        l::AL_TAIEU,
        crate::norg::Resident {
            id: 0x01021205,
            row: 511,
            name: "Rubious Crystal",
            home: Vec3::new(450., 0., -150.),
        },
    ),
    (
        l::GRAND_PALACE_OF_HU_XZOI,
        crate::norg::Resident {
            id: 0x01022185,
            row: 383,
            name: "Cermet Portal",
            home: Vec3::new(-52., -0.5, -320.),
        },
    ),
    (
        l::GARDEN_OF_RU_HMET,
        crate::norg::Resident {
            id: 0x010231ce,
            row: 456,
            name: "Particle Gate",
            home: Vec3::new(-420., 0., 344.),
        },
    ),
];
/// The residents of a chapter 8 zone.
pub fn chapter_eight_residents(area: u16) -> impl Iterator<Item = crate::norg::Resident> {
    CHAPTER_EIGHT_RESIDENTS
        .into_iter()
        .filter(move |(a, _)| *a == area)
        .map(|(_, r)| r)
}
/// Bibiki Bay's resident (27L), Norg-style, an exact owned row: a "???"
/// (row 298), the 7-4 Calm Before the Storm entrance for Dalham. Retail's
/// "???" stands in a cave at map F-6; which of the table's five "???" rows
/// it is, and which cave, are not decoded. The placement is authored at the
/// west end of the mainland's palm basin.
pub const BIBIKI_RESIDENTS: [(u16, crate::norg::Resident); 1] = [(
    l::BIBIKI_BAY,
    crate::norg::Resident {
        id: 0x0100412c,
        row: 298,
        name: "???",
        home: Vec3::new(124., 28., 480.),
    },
)];
/// The residents of Bibiki Bay.
pub fn bibiki_residents(area: u16) -> impl Iterator<Item = crate::norg::Resident> {
    BIBIKI_RESIDENTS
        .into_iter()
        .filter(move |(a, _)| *a == area)
        .map(|(_, r)| r)
}
const ENEMY_SOURCE: &str = include_str!("../content/campaign/cop-enemies.txt");
/// Authored enemy rows for [`battlefield_foes`], appended to `enemies::builtin`.
pub fn enemy_source() -> &'static str {
    ENEMY_SOURCE
}

/// Whether a catalog's populations carry the Spires: `Ok(false)` without any
/// (the `cop-working-r2` shape, where 1-3 stays unavailable), `Ok(true)` with
/// exactly one of each holding exactly its boss, an error for anything in
/// between (a 1-3 battlefield could then never be won).
pub fn validate_spires(areas: &[crate::area::Definition]) -> Result<bool, String> {
    // Beside the pack's own rows a zone may hold its field spawns.
    let areas = &crate::field_spawns::bases(areas)?;
    let mut present = 0;
    for zone in SPIRE_ZONES {
        match areas
            .iter()
            .filter(|a| a.binding().area_ordinal == zone.area)
            .collect::<Vec<_>>()
            .as_slice()
        {
            [] => {}
            [area] => {
                validate_population(area)?;
                present += 1;
            }
            _ => return Err(format!("{} is listed more than once", zone.name)),
        }
    }
    match present {
        0 => Ok(false),
        3 => Ok(true),
        _ => Err(
            "Chains of Promathia needs all three Spires with their bosses, or none; preserve saves"
                .into(),
        ),
    }
}

/// Whether a catalog's populations carry chapter 2 (27D): `Ok(false)` without
/// any of its zones (the `cop-working-r3` shape, where the line stops at 2-3),
/// `Ok(true)` with exactly one of each holding exactly its authored
/// population, an error for anything in between.
pub fn validate_chapter_two(areas: &[crate::area::Definition]) -> Result<bool, String> {
    // Beside the pack's own rows a zone may hold its field spawns.
    let areas = &crate::field_spawns::bases(areas)?;
    let mut present = 0;
    for zone in CHAPTER_TWO_ZONES {
        match areas
            .iter()
            .filter(|a| a.binding().area_ordinal == zone.area)
            .collect::<Vec<_>>()
            .as_slice()
        {
            [] => {}
            [area] => {
                validate_population(area)?;
                present += 1;
            }
            _ => return Err(format!("{} is listed more than once", zone.name)),
        }
    }
    match present {
        0 => Ok(false),
        4 => Ok(true),
        _ => Err(
            "Chains of Promathia chapter 2 needs Misareaux Coast, Phomiuna Aqueducts, Riverne - Site #A01 and Monarch Linn together, or none; preserve saves"
                .into(),
        ),
    }
}

/// Whether a catalog's populations carry chapter 3 (27E): `Ok(false)` without
/// any of its zones (the `cop-working-r4` shape, where the line stops at 3-1),
/// `Ok(true)` with exactly one of each holding exactly its authored
/// population, an error for anything in between.
pub fn validate_chapter_three(areas: &[crate::area::Definition]) -> Result<bool, String> {
    // Beside the pack's own rows a zone may hold its field spawns.
    let areas = &crate::field_spawns::bases(areas)?;
    let mut present = 0;
    for zone in CHAPTER_THREE_ZONES {
        match areas
            .iter()
            .filter(|a| a.binding().area_ordinal == zone.area)
            .collect::<Vec<_>>()
            .as_slice()
        {
            [] => {}
            [area] => {
                validate_population(area)?;
                present += 1;
            }
            _ => return Err(format!("{} is listed more than once", zone.name)),
        }
    }
    match present {
        0 => Ok(false),
        4 => Ok(true),
        _ => Err(
            "Chains of Promathia chapter 3 needs Carpenters' Landing, Attohwa Chasm, Pso'Xja and The Shrouded Maw together, or none; preserve saves"
                .into(),
        ),
    }
}

/// Whether a catalog's populations carry chapter 4 (27F): `Ok(false)` without
/// the Sacrarium, Sealion's Den and Ouryu (the `cop-working-r5` shape, where
/// the line stops at 4-1), `Ok(true)` with both zones holding exactly their
/// authored populations and Monarch Linn holding Ouryu beside its Mammets,
/// an error for anything in between (The Savage could then never be won).
pub fn validate_chapter_four(areas: &[crate::area::Definition]) -> Result<bool, String> {
    // Beside the pack's own rows a zone may hold its field spawns.
    let areas = &crate::field_spawns::bases(areas)?;
    let mut present = 0;
    for zone in CHAPTER_FOUR_ZONES {
        match areas
            .iter()
            .filter(|a| a.binding().area_ordinal == zone.area)
            .collect::<Vec<_>>()
            .as_slice()
        {
            [] => {}
            [area] => {
                validate_population(area)?;
                present += 1;
            }
            _ => return Err(format!("{} is listed more than once", zone.name)),
        }
    }
    let ouryu = areas
        .iter()
        .filter(|a| a.binding().area_ordinal == MONARCH_LINN.area)
        .any(|a| a.actor(SAVAGE_FOES[0].id).is_some());
    match (present, ouryu) {
        (0, false) => Ok(false),
        (2, true) => Ok(true),
        _ => Err(
            "Chains of Promathia chapter 4 needs the Sacrarium, Sealion's Den and Ouryu in Monarch Linn together, or none; preserve saves"
                .into(),
        ),
    }
}

/// Whether a catalog's populations carry chapter 5 (27G): `Ok(false)` without
/// Promyvion - Vahzl and its Spire (the `cop-working-r6` shape, where the
/// line stops at 5-1), `Ok(true)` with both holding exactly their authored
/// populations, an error for anything in between (Desires of Emptiness could
/// then never be won).
pub fn validate_chapter_five(areas: &[crate::area::Definition]) -> Result<bool, String> {
    // Beside the pack's own rows a zone may hold its field spawns.
    let areas = &crate::field_spawns::bases(areas)?;
    let mut present = 0;
    for zone in CHAPTER_FIVE_ZONES {
        match areas
            .iter()
            .filter(|a| a.binding().area_ordinal == zone.area)
            .collect::<Vec<_>>()
            .as_slice()
        {
            [] => {}
            [area] => {
                validate_population(area)?;
                present += 1;
            }
            _ => return Err(format!("{} is listed more than once", zone.name)),
        }
    }
    match present {
        0 => Ok(false),
        2 => Ok(true),
        _ => Err(
            "Chains of Promathia chapter 5 needs Promyvion - Vahzl and the Spire of Vahzl together, or none; preserve saves"
                .into(),
        ),
    }
}

/// Whether a catalog's populations carry Louverance's path of 5-3 (27H):
/// `Ok(false)` without its three zones (the `cop-working-r7` shape, where the
/// line stops at 5-3), `Ok(true)` with all three holding exactly their
/// authored populations, an error for anything in between (A Century of
/// Hardship could then never be won).
pub fn validate_louverance(areas: &[crate::area::Definition]) -> Result<bool, String> {
    // Beside the pack's own rows a zone may hold its field spawns.
    let areas = &crate::field_spawns::bases(areas)?;
    let mut present = 0;
    for zone in LOUVERANCE_ZONES {
        match areas
            .iter()
            .filter(|a| a.binding().area_ordinal == zone.area)
            .collect::<Vec<_>>()
            .as_slice()
        {
            [] => {}
            [area] => {
                validate_population(area)?;
                present += 1;
            }
            _ => return Err(format!("{} is listed more than once", zone.name)),
        }
    }
    match present {
        0 => Ok(false),
        3 => Ok(true),
        _ => Err(
            "Louverance's path needs Oldton Movalpolos, Newton Movalpolos and Mine Shaft #2716 together, or none; preserve saves"
                .into(),
        ),
    }
}

/// Whether a catalog's populations carry Ulmia's path of 5-3 (27H2):
/// `Ok(false)` without its three zones (the `cop-working-r8` shape, where the
/// line stops at 5-3 once Louverance's path is walked), `Ok(true)` with all
/// three holding exactly their authored populations, an error for anything
/// in between (Head Wind or Flames for the Dead could then never be won).
pub fn validate_ulmia(areas: &[crate::area::Definition]) -> Result<bool, String> {
    // Beside the pack's own rows a zone may hold its field spawns.
    let areas = &crate::field_spawns::bases(areas)?;
    let mut present = 0;
    for zone in ULMIA_ZONES {
        match areas
            .iter()
            .filter(|a| a.binding().area_ordinal == zone.area)
            .collect::<Vec<_>>()
            .as_slice()
        {
            [] => {}
            [area] => {
                validate_population(area)?;
                present += 1;
            }
            _ => return Err(format!("{} is listed more than once", zone.name)),
        }
    }
    match present {
        0 => Ok(false),
        3 => Ok(true),
        _ => Err(
            "Ulmia's path needs Uleguerand Range, Bearclaw Pinnacle and Boneyard Gully together, or none; preserve saves"
                .into(),
        ),
    }
}

/// Whether a catalog's populations carry chapter 8 (27J): `Ok(false)`
/// without its three zones (the `cop-working-r11` shape, where the line
/// stops at 8-1), `Ok(true)` with all three holding exactly their authored
/// populations, an error for anything in between (a chapter 8 fight could
/// then never be won).
pub fn validate_chapter_eight(areas: &[crate::area::Definition]) -> Result<bool, String> {
    // Beside the pack's own rows a zone may hold its field spawns.
    let areas = &crate::field_spawns::bases(areas)?;
    let mut present = 0;
    for zone in CHAPTER_EIGHT_ZONES {
        match areas
            .iter()
            .filter(|a| a.binding().area_ordinal == zone.area)
            .collect::<Vec<_>>()
            .as_slice()
        {
            [] => {}
            [area] => {
                validate_population(area)?;
                present += 1;
            }
            _ => return Err(format!("{} is listed more than once", zone.name)),
        }
    }
    match present {
        0 => Ok(false),
        3 => Ok(true),
        _ => Err(
            "Chains of Promathia chapter 8 needs Al'Taieu, the Grand Palace of Hu'Xzoi and The Garden of Ru'Hmet together, or none; preserve saves"
                .into(),
        ),
    }
}

/// Whether a catalog's populations carry Bibiki Bay (27L): `Ok(false)`
/// without it (the `cop-working-r13` shape, where 7-4 completes on
/// Boggelmann and the Cryptonberries), `Ok(true)` with it holding exactly its
/// authored population, an error if it is listed twice.
pub fn validate_bibiki(areas: &[crate::area::Definition]) -> Result<bool, String> {
    // Beside the pack's own rows a zone may hold its field spawns.
    let areas = &crate::field_spawns::bases(areas)?;
    match areas
        .iter()
        .filter(|a| a.binding().area_ordinal == BIBIKI_BAY.area)
        .collect::<Vec<_>>()
        .as_slice()
    {
        [] => Ok(false),
        [area] => {
            validate_population(area)?;
            Ok(true)
        }
        _ => Err("Bibiki Bay is listed more than once".into()),
    }
}

/// A Promathia area is admitted bound to its verified landscape and its own
/// owned name table, with the authored spawn: spawn-only, or (Tavnazian
/// Safehold only) exactly its mission residents; a Spire or Monarch Linn
/// exactly its battlefield opponents; another chapter 2 zone exactly its
/// mission resident and field hostiles.
pub fn validate_population(area: &crate::area::Definition) -> Result<(), String> {
    // Beside the pack's own rows a zone may hold its field spawns.
    let area = &crate::field_spawns::base(area)?;
    let binding = area.binding();
    let zone = zone(binding.area_ordinal).ok_or("Area is not an admitted Promathia zone")?;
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
    if is_late_shape(area) {
        // The chapter 6 and 7 shape (27I): the base population and the
        // chapters' entrances and opponents.
        let mut residents = base_residents(zone.area);
        residents.extend(late_residents(zone.area));
        let mut hostiles = base_hostiles(zone.area);
        hostiles.extend_from_slice(late_foes(zone.area));
        validate_exact_population(area, zone, residents, &hostiles)?;
    } else if is_psoxja_shape(area) {
        // Pso'Xja's 5-1 shape (27O): the 27E field hostiles, the gargoyles
        // and Nunyunuwi.
        let mut hostiles = field_hostiles(zone.area).to_vec();
        hostiles.extend_from_slice(psoxja_foes(zone.area));
        hostiles.extend_from_slice(psoxja_opponents(zone.area));
        validate_exact_population(
            area,
            zone,
            chapter_three_residents(zone.area).collect(),
            &hostiles,
        )?;
    } else if is_paradox(zone.area) {
        // Exactly Promathia: the arena has no resident (Dawn opens at Ru'Hmet).
        // With Zilart's Apocalypse Nigh (27R, `zilart-paradox.rules`), exactly
        // Promathia and Kam'lanaut and Eald'narche on the second arena.
        if crate::zilart_paradox::holds_nigh(area) {
            let foes = DAWN_FOES
                .iter()
                .chain(&crate::zilart_paradox::NIGH_FOES)
                .copied()
                .collect::<Vec<_>>();
            validate_foes(area, zone, &foes)?;
        } else {
            validate_staged_population(area, zone, Vec::new())?;
        }
    } else if is_bibiki(zone.area) {
        validate_staged_population(area, zone, bibiki_residents(zone.area).collect())?;
    } else if is_chapter_eight(zone.area) {
        validate_staged_population(area, zone, chapter_eight_residents(zone.area).collect())?;
    } else if is_ulmia(zone.area) {
        validate_staged_population(area, zone, ulmia_residents(zone.area).collect())?;
    } else if is_louverance(zone.area) {
        validate_staged_population(area, zone, louverance_residents(zone.area).collect())?;
    } else if is_chapter_five(zone.area) {
        validate_staged_population(area, zone, chapter_five_residents(zone.area).collect())?;
    } else if is_chapter_four(zone.area) {
        validate_staged_population(area, zone, chapter_four_residents(zone.area).collect())?;
    } else if is_chapter_three(zone.area) {
        validate_chapter_three_population(area, zone)?;
    } else if zone.area == MONARCH_LINN.area && area.actors().len() == LINN_WITH_OURYU.len() {
        // The chapter 4 shape (27F): the Mammets and Ouryu.
        validate_foes(area, zone, &LINN_WITH_OURYU)?;
    } else if is_spire(zone.area) || zone.area == MONARCH_LINN.area {
        validate_foes(area, zone, battlefield_foes(zone.area))?;
    } else if is_chapter_two(zone.area) {
        validate_chapter_two_population(area, zone)?;
    } else if !area.actors().is_empty() {
        if zone.area != TAVNAZIAN_SAFEHOLD.area {
            return Err(format!("{} population must be spawn-only", zone.name));
        }
        validate_residents(area, zone)?;
    }
    match area.spawn() {
        Some(s) if s.x == zone.spawn.x && s.z == zone.spawn.z => Ok(()),
        _ => Err(format!(
            "{} spawn differs from its authored entry",
            zone.name
        )),
    }
}

/// A chapter 2 field zone holds exactly its mission resident and its field
/// hostiles.
fn validate_chapter_two_population(
    area: &crate::area::Definition,
    zone: Zone,
) -> Result<(), String> {
    let residents = chapter_two_residents(zone.area).collect::<Vec<_>>();
    let hostiles = field_hostiles(zone.area);
    if area.actors().len() != residents.len() + hostiles.len() {
        return Err(format!(
            "{} population must contain exactly its mission resident and field hostiles",
            zone.name
        ));
    }
    for r in residents {
        let a = area
            .actor(r.id)
            .ok_or(format!("{} mission resident is absent", zone.name))?;
        if a.name != r.name
            || a.role != crate::area::Role::Interactable
            || a.home.x != r.home.x
            || a.home.z != r.home.z
            || (a.home.y - r.home.y).abs() > 0.6
            || area.actor_binding(r.id) != area.binding()
        {
            return Err(format!(
                "{} resident {:#010x} has an unknown owned identity/source/role/placement",
                zone.name, r.id
            ));
        }
    }
    check_hostiles(area, zone, hostiles)
}

/// A chapter 3 zone holds exactly its entrance resident (if any), its field
/// hostiles and its battlefield opponents (The Shrouded Maw: Diabolos only).
fn validate_chapter_three_population(
    area: &crate::area::Definition,
    zone: Zone,
) -> Result<(), String> {
    let residents = chapter_three_residents(zone.area).collect::<Vec<_>>();
    let hostiles = field_hostiles(zone.area)
        .iter()
        .chain(battlefield_foes(zone.area))
        .copied()
        .collect::<Vec<_>>();
    if area.actors().len() != residents.len() + hostiles.len() {
        return Err(format!(
            "{} population must contain exactly its entrance, field hostiles and battlefield opponents",
            zone.name
        ));
    }
    for r in residents {
        let a = area
            .actor(r.id)
            .ok_or(format!("{} battlefield entrance is absent", zone.name))?;
        if a.name != r.name
            || a.role != crate::area::Role::Interactable
            || a.home.x != r.home.x
            || a.home.z != r.home.z
            || (a.home.y - r.home.y).abs() > 0.6
            || area.actor_binding(r.id) != area.binding()
        {
            return Err(format!(
                "{} entrance {:#010x} has an unknown owned identity/source/role/placement",
                zone.name, r.id
            ));
        }
    }
    check_hostiles(area, zone, &hostiles)
}

/// A zone holds exactly `residents` and `hostiles` (the chapter 6 and 7
/// shape, 27I).
fn validate_exact_population(
    area: &crate::area::Definition,
    zone: Zone,
    residents: Vec<crate::norg::Resident>,
    hostiles: &[Hostile],
) -> Result<(), String> {
    if area.actors().len() != residents.len() + hostiles.len() {
        return Err(format!(
            "{} population must contain exactly its residents and hostiles",
            zone.name
        ));
    }
    for r in residents {
        let a = area
            .actor(r.id)
            .ok_or(format!("{} resident is absent", zone.name))?;
        if a.name != r.name
            || a.role != crate::area::Role::Interactable
            || a.home.x != r.home.x
            || a.home.z != r.home.z
            || (a.home.y - r.home.y).abs() > 0.6
            || area.actor_binding(r.id) != area.binding()
        {
            return Err(format!(
                "{} resident {:#010x} has an unknown owned identity/source/role/placement",
                zone.name, r.id
            ));
        }
    }
    check_hostiles(area, zone, hostiles)
}

/// A chapter 4 or 5 zone holds exactly its residents, its field hostiles and
/// its battlefield opponents (Sealion's Den: Prishe only; the Spire of Vahzl:
/// the Desires of Emptiness Empty only).
fn validate_staged_population(
    area: &crate::area::Definition,
    zone: Zone,
    residents: Vec<crate::norg::Resident>,
) -> Result<(), String> {
    let hostiles = field_hostiles(zone.area)
        .iter()
        .chain(battlefield_foes(zone.area))
        .copied()
        .collect::<Vec<_>>();
    if area.actors().len() != residents.len() + hostiles.len() {
        return Err(format!(
            "{} population must contain exactly its residents, field hostiles and battlefield opponents",
            zone.name
        ));
    }
    for r in residents {
        let a = area
            .actor(r.id)
            .ok_or(format!("{} resident is absent", zone.name))?;
        if a.name != r.name
            || a.role != crate::area::Role::Interactable
            || a.home.x != r.home.x
            || a.home.z != r.home.z
            || (a.home.y - r.home.y).abs() > 0.6
            || area.actor_binding(r.id) != area.binding()
        {
            return Err(format!(
                "{} resident {:#010x} has an unknown owned identity/source/role/placement",
                zone.name, r.id
            ));
        }
    }
    check_hostiles(area, zone, &hostiles)
}

/// A Spire or Monarch Linn holds exactly its battlefield opponents: owned
/// identity, row and name, hostile, bound to its authored enemy, at its
/// authored home.
fn validate_foes(
    area: &crate::area::Definition,
    zone: Zone,
    foes: &[Hostile],
) -> Result<(), String> {
    if area.actors().len() != foes.len() {
        return Err(format!(
            "{} population must contain exactly its battlefield opponents",
            zone.name
        ));
    }
    check_hostiles(area, zone, foes)
}
fn check_hostiles(
    area: &crate::area::Definition,
    zone: Zone,
    foes: &[Hostile],
) -> Result<(), String> {
    let enemies = crate::enemies::builtin()?;
    for h in foes {
        let a = area
            .actor(h.id)
            .ok_or(format!("{} hostile {:#010x} is absent", zone.name, h.id))?;
        let enemy = enemies.actor(h.id)?;
        if a.name != h.name
            || a.role != crate::area::Role::Hostile
            || a.home.x != h.home.x
            || a.home.z != h.home.z
            || (a.home.y - h.home.y).abs() > 0.6
            || area.actor_binding(h.id) != area.binding()
            || enemy.reference.id != h.enemy
        {
            return Err(format!(
                "{} opponent {:#010x} has an unknown identity/role/placement/enemy",
                zone.name, h.id
            ));
        }
    }
    Ok(())
}

fn validate_residents(area: &crate::area::Definition, zone: Zone) -> Result<(), String> {
    if area.actors().len() != SAFEHOLD_RESIDENTS.len() {
        return Err(format!(
            "{} population must be spawn-only or exactly its mission residents",
            zone.name
        ));
    }
    for r in SAFEHOLD_RESIDENTS {
        let a = area
            .actor(r.id)
            .ok_or("Tavnazian Safehold resident is absent")?;
        let b = area.actor_binding(r.id);
        if a.name != r.name
            || a.role != crate::area::Role::Interactable
            || a.home.x != r.home.x
            || a.home.z != r.home.z
            || b != area.binding()
        {
            return Err(format!(
                "Tavnazian Safehold resident {:#010x} has an unknown owned identity/source/role/placement",
                r.id
            ));
        }
    }
    Ok(())
}

/// Whether `area` is the Safehold with its mission residents placed (the
/// shape the Chains of Promathia policy requires).
pub fn safehold_residents_placed(area: &crate::area::Definition) -> bool {
    // Beside the pack's own rows a zone may hold its field spawns.
    let stripped = crate::field_spawns::base(area);
    let area = stripped.as_ref().unwrap_or(area);
    area.binding().area_ordinal == TAVNAZIAN_SAFEHOLD.area
        && !area.actors().is_empty()
        && validate_population(area).is_ok()
}

/// Offline typed passages, both directions of two links (see the module
/// documentation): pairs of walking exits whose planes and arrival poses were
/// chosen from collision-supported samples of the baked landscapes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Passage {
    ValkurmToLufaise,
    LufaiseToValkurm,
    LufaiseToSafehold,
    SafeholdToLufaise,
}
impl Passage {
    pub const ALL: [Self; 4] = [
        Self::ValkurmToLufaise,
        Self::LufaiseToValkurm,
        Self::LufaiseToSafehold,
        Self::SafeholdToLufaise,
    ];
    /// (area, scene) at the source end.
    fn source(self) -> (u16, u64) {
        match self {
            Self::ValkurmToLufaise => (VALKURM_AREA, VALKURM_SCENE),
            Self::LufaiseToValkurm | Self::LufaiseToSafehold => {
                (LUFAISE_MEADOWS.area, LUFAISE_MEADOWS.scene)
            }
            Self::SafeholdToLufaise => (TAVNAZIAN_SAFEHOLD.area, TAVNAZIAN_SAFEHOLD.scene),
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
            Self::ValkurmToLufaise => Self::LufaiseToValkurm,
            Self::LufaiseToValkurm => Self::ValkurmToLufaise,
            Self::LufaiseToSafehold => Self::SafeholdToLufaise,
            Self::SafeholdToLufaise => Self::LufaiseToSafehold,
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
            // Open sand flat in Valkurm Dunes (floor y≈8), walking +X, far from
            // its hostiles and its other exits. Arrival on Lufaise's plateau,
            // facing east, away from the return plane.
            Self::ValkurmToLufaise => Exit {
                axis: Axis::X,
                plane: 290.,
                outward: 1.,
                lateral: [126., 134.],
                height: [7., 9.],
                arrival: Vec3::new(-60., 24.404, 30.),
                heading: FRAC_PI_2,
                yaw: -std::f32::consts::FRAC_PI_2,
            },
            // West edge of Lufaise's plateau (floor y≈24.5), walking -X.
            // Arrival back on the Valkurm sand, facing west, away from it.
            Self::LufaiseToValkurm => Exit {
                axis: Axis::X,
                plane: -70.,
                outward: -1.,
                lateral: [26., 34.],
                height: [23.47, 25.47],
                arrival: Vec3::new(280., 7.7, 130.),
                heading: -FRAC_PI_2,
                yaw: std::f32::consts::FRAC_PI_2,
            },
            // North edge of the same plateau (floor y≈23.85), walking +Z.
            // Arrival at the end of the Safehold's upper northern tunnel,
            // facing east into the tunnel.
            Self::LufaiseToSafehold => Exit {
                axis: Axis::Z,
                plane: 38.,
                outward: 1.,
                lateral: [-56., -48.],
                height: [22.85, 24.85],
                arrival: Vec3::new(-58., 31.67, 162.),
                heading: FRAC_PI_2,
                yaw: FRAC_PI_2,
            },
            // Dead end of the Safehold's upper northern tunnel (floor
            // y≈31.7), walking -X. Arrival on Lufaise's plateau, facing south,
            // away from the return plane.
            Self::SafeholdToLufaise => Exit {
                axis: Axis::X,
                plane: -66.,
                outward: -1.,
                lateral: [160., 164.],
                height: [30.7, 32.7],
                arrival: Vec3::new(-52., 24.5, 28.),
                heading: PI,
                yaw: PI,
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

/// The Mothercrystals (1-3), the step the three Spire battlefields complete.
pub const MOTHERCRYSTALS: u8 = 2;
/// re747: the engine's Spire arrivals stand on the drawn platform, not on
/// the -1.25 m collision-only square around it (SPEC-field-levers-re744
/// §4: the client never places a body there). Every Spire room is one
/// cross-shaped platform whose only opening is its entry corridor (floor
/// y=2, walls at |x| = 1.94 m), which runs from the end of one arm (|z| =
/// 25 m) to |z| = 60 m: south of the dais in Holla, north in Dem, Mea and
/// Vahzl (Holla's room turned half round). The arrival stands on that
/// arm's floor (y=0) below the corridor's stair, 16 m from the dais, facing
/// it with the camera behind (re730).
pub const SPIRE_ARRIVAL_SOUTH: Vec3 = Vec3::new(0., 0., -16.);
/// Dem's, Mea's and Vahzl's arrival (see [`SPIRE_ARRIVAL_SOUTH`]).
pub const SPIRE_ARRIVAL_NORTH: Vec3 = Vec3::new(0., 0., 16.);
/// re747: the Spire exits cross the entry corridor, the arena's one way out
/// (no owned zone line leaves the arena room: the Spire's own line is in
/// its entry hall, 296 m away). The way back to the Promyvion is 45 m from
/// the dais, the way on to Lufaise Meadows 52 m.
pub const SPIRE_EXIT_NEAR: f32 = 45.;
pub const SPIRE_EXIT_FAR: f32 = 52.;
/// The corridor's lateral band (its walls stand at |x| = 1.94 m) and the
/// height band about its floor (y=2).
pub const SPIRE_CORRIDOR: [f32; 2] = [-3., 3.];
pub const SPIRE_CORRIDOR_HEIGHT: [f32; 2] = [1., 3.];
/// Engine-authored Holla battlefield admission, inside the same supported
/// component as Wreaker. This is not a recovered retail server spawn. The
/// directed connection row and legacy exploration/Continue poses stay intact.
pub const HOLLA_ADMISSION_ARRIVAL: Vec3 = Vec3::new(0., -0.75, 5.);

/// Typed passages between each Spire and its Promyvion (both directions), and
/// from each Spire to Lufaise Meadows (one way: the arrival after 1-3). Like
/// [`Passage`] they are walking-exit rows whose planes and arrival poses were
/// chosen from collision-supported samples of the baked landscapes, not
/// decoded retail zone lines. They are not walked: the host takes them itself
/// ([`battlefield_transfer`]) and refuses a crossing on foot
/// ([`arena_passage_blocker`]). The inward arrival is the battlefield's entry
/// pose on the arena floor, facing the dais; the way back arrives beside the
/// Memory Flux.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArenaPassage {
    HollaToSpire,
    SpireToHolla,
    DemToSpire,
    SpireToDem,
    MeaToSpire,
    SpireToMea,
    HollaSpireToLufaise,
    DemSpireToLufaise,
    MeaSpireToLufaise,
}
impl ArenaPassage {
    pub const ALL: [Self; 9] = [
        Self::HollaToSpire,
        Self::SpireToHolla,
        Self::DemToSpire,
        Self::SpireToDem,
        Self::MeaToSpire,
        Self::SpireToMea,
        Self::HollaSpireToLufaise,
        Self::DemSpireToLufaise,
        Self::MeaSpireToLufaise,
    ];
    /// Index of the Spire (and of its `battlefield::PROMATHIA` entry).
    pub fn spire(self) -> usize {
        match self {
            Self::HollaToSpire | Self::SpireToHolla | Self::HollaSpireToLufaise => 0,
            Self::DemToSpire | Self::SpireToDem | Self::DemSpireToLufaise => 1,
            Self::MeaToSpire | Self::SpireToMea | Self::MeaSpireToLufaise => 2,
        }
    }
    /// Whether this direction leads from the Promyvion into the Spire.
    pub fn inward(self) -> bool {
        matches!(
            self,
            Self::HollaToSpire | Self::DemToSpire | Self::MeaToSpire
        )
    }
    /// Whether this is the one-way arrival in Lufaise Meadows after 1-3.
    pub fn to_lufaise(self) -> bool {
        matches!(
            self,
            Self::HollaSpireToLufaise | Self::DemSpireToLufaise | Self::MeaSpireToLufaise
        )
    }
    /// The Spire (arena) this passage serves.
    pub fn arena(self) -> u16 {
        SPIRE_ZONES[self.spire()].area
    }
    fn ends(self) -> (Zone, Zone) {
        let (spire, promyvion) = (SPIRE_ZONES[self.spire()], PROMYVIONS[self.spire()]);
        if self.inward() {
            (promyvion, spire)
        } else if self.to_lufaise() {
            (spire, LUFAISE_MEADOWS)
        } else {
            (spire, promyvion)
        }
    }
    pub fn source_area(self) -> u16 {
        self.ends().0.area
    }
    pub fn source_scene(self) -> u64 {
        self.ends().0.scene
    }
    pub fn destination_area(self) -> u16 {
        self.ends().1.area
    }
    pub fn destination_scene(self) -> u64 {
        self.ends().1.scene
    }
    /// The opposite direction; the Lufaise arrivals have none.
    pub fn reverse(self) -> Option<Self> {
        match self {
            Self::HollaToSpire => Some(Self::SpireToHolla),
            Self::SpireToHolla => Some(Self::HollaToSpire),
            Self::DemToSpire => Some(Self::SpireToDem),
            Self::SpireToDem => Some(Self::DemToSpire),
            Self::MeaToSpire => Some(Self::SpireToMea),
            Self::SpireToMea => Some(Self::MeaToSpire),
            _ => None,
        }
    }
    /// Passages touching `scene` at either end.
    pub fn touching(scene: u64) -> impl Iterator<Item = Self> {
        Self::ALL
            .into_iter()
            .filter(move |p| p.source_scene() == scene || p.destination_scene() == scene)
    }
    /// Authored host admission only, never a walking/Continue pose correction.
    /// The host must additionally prove the exact directed graph permit and
    /// actual source/destination identities before using this candidate.
    pub fn admission_arrival(
        self,
        fields: &crate::battlefield::Ledger<crate::mission_line::Promathia>,
        completed: u8,
    ) -> Option<(Vec3, f32, f32)> {
        (self == Self::HollaToSpire
            && completed == MOTHERCRYSTALS
            && fields.active_index() == Some(0))
        .then_some((HOLLA_ADMISSION_ARRIVAL, PI, PI))
    }
    pub fn exit(self) -> Exit {
        match self {
            // South rim of Holla's entry island beside the Memory Flux (floor
            // y=0), walking -Z. Arrival (re747) on the drawn platform: the
            // south arm's floor (y=0) below the stair from the entry
            // corridor, facing north into the arena and its dais, the camera
            // behind (re730).
            Self::HollaToSpire => Exit {
                axis: Axis::Z,
                plane: -40.,
                outward: -1.,
                lateral: [-122., -114.],
                height: [-1., 1.],
                arrival: SPIRE_ARRIVAL_SOUTH,
                heading: 0.,
                yaw: PI,
            },
            // re747: across Holla's entry corridor (floor y=2, |x| < 1.94),
            // 45 m south of the dais, walking -Z (the arena's only way out).
            // Arrival beside Holla's Memory Flux, facing it (-Z).
            Self::SpireToHolla => Exit {
                axis: Axis::Z,
                plane: -SPIRE_EXIT_NEAR,
                outward: -1.,
                lateral: SPIRE_CORRIDOR,
                height: SPIRE_CORRIDOR_HEIGHT,
                arrival: Vec3::new(-118., 0., -32.),
                heading: PI,
                yaw: PI,
            },
            // North end of Dem's plaza beside the Memory Flux (floor y≈-0.1),
            // walking +Z. Arrival (re747) on the drawn platform's north arm
            // below the stair from the entry corridor, facing south into the
            // arena (Dem's room is Holla's turned half round).
            Self::DemToSpire => Exit {
                axis: Axis::Z,
                plane: 98.,
                outward: 1.,
                lateral: [12., 20.],
                height: [-1., 1.],
                arrival: SPIRE_ARRIVAL_NORTH,
                heading: PI,
                yaw: 0.,
            },
            // re747: across the entry corridor north of the dais, walking
            // +Z. Arrival beside Dem's Memory Flux, facing it (+Z).
            Self::SpireToDem => Exit {
                axis: Axis::Z,
                plane: SPIRE_EXIT_NEAR,
                outward: 1.,
                lateral: SPIRE_CORRIDOR,
                height: SPIRE_CORRIDOR_HEIGHT,
                arrival: Vec3::new(20., 0., 88.),
                heading: 0.,
                yaw: 0.,
            },
            // West edge of Mea's pavilion island beside the Memory Flux
            // (floor y=0), walking -X. Arrival as in Dem's Spire.
            Self::MeaToSpire => Exit {
                axis: Axis::X,
                plane: -62.,
                outward: -1.,
                lateral: [16., 24.],
                height: [-1., 1.],
                arrival: SPIRE_ARRIVAL_NORTH,
                heading: PI,
                yaw: 0.,
            },
            // re747: across the entry corridor, as in Dem's Spire. Arrival
            // beside Mea's Memory Flux, facing it (-X).
            Self::SpireToMea => Exit {
                axis: Axis::Z,
                plane: SPIRE_EXIT_NEAR,
                outward: 1.,
                lateral: SPIRE_CORRIDOR,
                height: SPIRE_CORRIDOR_HEIGHT,
                arrival: Vec3::new(-50., 0., 20.),
                heading: -FRAC_PI_2,
                yaw: -FRAC_PI_2,
            },
            // re747: across Holla's entry corridor beyond the way back to
            // the Promyvion, walking -Z. Arrival on Lufaise's grass rise east
            // of its spawn, facing east.
            Self::HollaSpireToLufaise => Exit {
                axis: Axis::Z,
                plane: -SPIRE_EXIT_FAR,
                outward: -1.,
                lateral: SPIRE_CORRIDOR,
                height: SPIRE_CORRIDOR_HEIGHT,
                arrival: Vec3::new(-3., 24.2, -3.),
                heading: FRAC_PI_2,
                yaw: -std::f32::consts::FRAC_PI_2,
            },
            // re747: across Dem's and Mea's entry corridors beyond the way
            // back, walking +Z. Arrivals a few metres apart on the same rise.
            Self::DemSpireToLufaise => Exit {
                axis: Axis::Z,
                plane: SPIRE_EXIT_FAR,
                outward: 1.,
                lateral: SPIRE_CORRIDOR,
                height: SPIRE_CORRIDOR_HEIGHT,
                arrival: Vec3::new(3., 24.3, -3.),
                heading: FRAC_PI_2,
                yaw: -std::f32::consts::FRAC_PI_2,
            },
            Self::MeaSpireToLufaise => Exit {
                axis: Axis::Z,
                plane: SPIRE_EXIT_FAR,
                outward: 1.,
                lateral: SPIRE_CORRIDOR,
                height: SPIRE_CORRIDOR_HEIGHT,
                arrival: Vec3::new(6., 23.7, 3.),
                heading: FRAC_PI_2,
                yaw: -std::f32::consts::FRAC_PI_2,
            },
        }
    }
    /// The exact `FFXI_CONNECTIONS_V1/V2` walking row for this direction.
    pub fn row(self) -> String {
        self.exit()
            .row(self.source_scene(), self.destination_scene())
    }
    /// The arrival must not sit on the source side of any exit leaving the
    /// destination (the reverse one, and for Lufaise its own passages).
    pub fn arrival_clear_of_exits(self) -> bool {
        let scene = self.destination_scene();
        let arrival = self.exit();
        Passage::ALL
            .into_iter()
            .filter(|p| p.source_scene() == scene)
            .map(|p| p.exit())
            .chain(
                Self::ALL
                    .into_iter()
                    .filter(|p| p.source_scene() == scene)
                    .map(|p| p.exit()),
            )
            .all(|e| arrival.arrival_clear_of(e))
    }
}

/// The Spire passage the host takes on its own for the character standing in
/// `area`, given its Chains of Promathia battlefield record and progress:
/// into the open battlefield's Spire from its Promyvion, or out of a Spire
/// whose battlefield is not open (won, lost or timed out): back to its
/// Promyvion while 1-3 is unfinished, to Lufaise Meadows once it has
/// completed. `None` everywhere else.
pub fn battlefield_transfer(
    area: u16,
    fields: &crate::battlefield::Ledger<crate::mission_line::Promathia>,
    completed: u8,
) -> Option<ArenaPassage> {
    let open = fields.active().and_then(|(b, _)| b.arena);
    ArenaPassage::ALL.into_iter().find(|p| {
        p.source_area() == area
            && if p.inward() {
                open == Some(p.destination_area())
            } else {
                open != Some(area) && p.to_lufaise() == (completed > MOTHERCRYSTALS)
            }
    })
}

/// Walking across a Spire passage on foot is refused: a Spire opens only
/// through its Memory Flux, its battlefield keeps the player until it is won
/// or lost, and the way on to Lufaise Meadows opens with 1-3 itself.
pub fn arena_passage_blocker(
    source: u64,
    destination: u64,
    fields: &crate::battlefield::Ledger<crate::mission_line::Promathia>,
    completed: u8,
) -> Option<&'static str> {
    let p = ArenaPassage::ALL
        .into_iter()
        .find(|p| p.source_scene() == source && p.destination_scene() == destination)?;
    if p.inward() {
        Some("The Spire opens only through its Memory Flux; examine it to enter.")
    } else if fields.active().and_then(|(b, _)| b.arena) == Some(p.arena()) {
        Some("The battlefield holds you until it is won or lost.")
    } else if p.to_lufaise() && completed <= MOTHERCRYSTALS {
        Some("The way west opens only with the light of all three Mothercrystals.")
    } else {
        None
    }
}

/// Offline typed walking passages of chapter 2 (27D), both directions of
/// three links: Lufaise Meadows ↔ Misareaux Coast (retail neighbours),
/// Misareaux Coast ↔ Phomiuna Aqueducts and Misareaux Coast ↔ Riverne - Site
/// #A01 (retail reaches Riverne through Misareaux's Dilapidated Gate). The
/// planes and arrival poses were chosen from collision-supported samples of
/// the baked landscapes; they are stand-ins, not decoded retail zone lines.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoastPassage {
    LufaiseToMisareaux,
    MisareauxToLufaise,
    MisareauxToPhomiuna,
    PhomiunaToMisareaux,
    MisareauxToRiverne,
    RiverneToMisareaux,
}
impl CoastPassage {
    pub const ALL: [Self; 6] = [
        Self::LufaiseToMisareaux,
        Self::MisareauxToLufaise,
        Self::MisareauxToPhomiuna,
        Self::PhomiunaToMisareaux,
        Self::MisareauxToRiverne,
        Self::RiverneToMisareaux,
    ];
    fn source(self) -> Zone {
        match self {
            Self::LufaiseToMisareaux => LUFAISE_MEADOWS,
            Self::MisareauxToLufaise | Self::MisareauxToPhomiuna | Self::MisareauxToRiverne => {
                MISAREAUX_COAST
            }
            Self::PhomiunaToMisareaux => PHOMIUNA_AQUEDUCTS,
            Self::RiverneToMisareaux => RIVERNE_A01,
        }
    }
    pub fn source_area(self) -> u16 {
        self.source().area
    }
    pub fn source_scene(self) -> u64 {
        self.source().scene
    }
    pub fn destination_area(self) -> u16 {
        self.reverse().source_area()
    }
    pub fn destination_scene(self) -> u64 {
        self.reverse().source_scene()
    }
    pub fn reverse(self) -> Self {
        match self {
            Self::LufaiseToMisareaux => Self::MisareauxToLufaise,
            Self::MisareauxToLufaise => Self::LufaiseToMisareaux,
            Self::MisareauxToPhomiuna => Self::PhomiunaToMisareaux,
            Self::PhomiunaToMisareaux => Self::MisareauxToPhomiuna,
            Self::MisareauxToRiverne => Self::RiverneToMisareaux,
            Self::RiverneToMisareaux => Self::MisareauxToRiverne,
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
            // South rim of Lufaise's southern plateau (floor y≈23.2), walking
            // -Z. Arrival on Misareaux's western meadow, facing east.
            Self::LufaiseToMisareaux => Exit {
                axis: Axis::Z,
                plane: -66.,
                outward: -1.,
                lateral: [-12., -4.],
                height: [22.2, 24.2],
                arrival: Vec3::new(36., 15.37, 28.),
                heading: FRAC_PI_2,
                yaw: FRAC_PI_2,
            },
            // West edge of Misareaux's meadow (floor y≈15.2), walking -X.
            // Arrival back on Lufaise's plateau, facing north, away from it.
            Self::MisareauxToLufaise => Exit {
                axis: Axis::X,
                plane: 24.,
                outward: -1.,
                lateral: [24., 32.],
                height: [14.2, 16.2],
                arrival: Vec3::new(-5., 24.14, -48.),
                heading: 0.,
                yaw: 0.,
            },
            // South edge of the meadow (floor y≈15.0), walking -Z. Arrival
            // in Phomiuna's southern corridor, facing north to the spawn.
            Self::MisareauxToPhomiuna => Exit {
                axis: Axis::Z,
                plane: 4.,
                outward: -1.,
                lateral: [58., 66.],
                height: [14., 16.],
                arrival: Vec3::new(20., 5.97, -36.),
                heading: 0.,
                yaw: std::f32::consts::PI,
            },
            // South end of that corridor (floor y≈5.9), walking -Z. Arrival
            // on the meadow, facing north.
            Self::PhomiunaToMisareaux => Exit {
                axis: Axis::Z,
                plane: -50.,
                outward: -1.,
                lateral: [18., 22.],
                height: [4.9, 6.9],
                arrival: Vec3::new(62., 15.4, 16.),
                heading: 0.,
                yaw: std::f32::consts::PI,
            },
            // North edge of the meadow (floor y≈15.0), walking +Z. Arrival on
            // Riverne A01's southern platform, facing north.
            Self::MisareauxToRiverne => Exit {
                axis: Axis::Z,
                plane: 116.,
                outward: 1.,
                lateral: [94., 102.],
                height: [14., 16.],
                arrival: Vec3::new(12., -8., 298.),
                heading: 0.,
                yaw: std::f32::consts::PI,
            },
            // South rim of that platform (floor y=-8), walking -Z. Arrival on
            // the meadow, facing south, away from the Riverne plane.
            Self::RiverneToMisareaux => Exit {
                axis: Axis::Z,
                plane: 291.,
                outward: -1.,
                lateral: [0., 8.],
                height: [-9., -7.],
                arrival: Vec3::new(98., 15.32, 104.),
                heading: PI,
                yaw: 0.,
            },
        }
    }
    /// The exact `FFXI_CONNECTIONS_V1/V2` walking row for this direction.
    pub fn row(self) -> String {
        self.exit()
            .row(self.source_scene(), self.destination_scene())
    }
}

/// The step 2-5 Ancient Vows completes (its battlefield's step).
pub const ANCIENT_VOWS: u8 = 7;

/// Monarch Linn's arena passage (27D): Riverne - Site #A01 ↔ Monarch Linn,
/// both directions. Like [`ArenaPassage`] it is a walking-exit row authored
/// on collision-supported samples (not a decoded retail Spatial
/// Displacement); the host takes it itself ([`linn_transfer`]) and refuses
/// it on foot ([`linn_passage_blocker`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinnPassage {
    RiverneToLinn,
    LinnToRiverne,
}
impl LinnPassage {
    pub const ALL: [Self; 2] = [Self::RiverneToLinn, Self::LinnToRiverne];
    pub fn inward(self) -> bool {
        self == Self::RiverneToLinn
    }
    fn ends(self) -> (Zone, Zone) {
        if self.inward() {
            (RIVERNE_A01, MONARCH_LINN)
        } else {
            (MONARCH_LINN, RIVERNE_A01)
        }
    }
    pub fn source_area(self) -> u16 {
        self.ends().0.area
    }
    pub fn source_scene(self) -> u64 {
        self.ends().0.scene
    }
    pub fn destination_area(self) -> u16 {
        self.ends().1.area
    }
    pub fn destination_scene(self) -> u64 {
        self.ends().1.scene
    }
    pub fn reverse(self) -> Self {
        if self.inward() {
            Self::LinnToRiverne
        } else {
            Self::RiverneToLinn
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
            // East rim of Riverne A01's eastern platform beside the Spatial
            // Displacement (floor y=-8), walking +X. Arrival on the Linn's
            // basin floor west of the Mammets, facing away from the Linn's
            // return plane (re730: south-south-east).
            Self::RiverneToLinn => Exit {
                axis: Axis::X,
                plane: 128.,
                outward: 1.,
                lateral: [372., 380.],
                height: [-9., -7.],
                arrival: Vec3::new(-12., -2., 4.),
                heading: 2.8797932,
                yaw: -0.2617994,
            },
            // North rim of the basin (floor y≈-1.8), walking +Z. Arrival beside
            // the Spatial Displacement, facing west, away from the plane.
            Self::LinnToRiverne => Exit {
                axis: Axis::Z,
                plane: 18.,
                outward: 1.,
                lateral: [-10., -2.],
                height: [-2.8, -0.8],
                arrival: Vec3::new(112., -8., 376.),
                heading: -FRAC_PI_2,
                yaw: std::f32::consts::FRAC_PI_2,
            },
        }
    }
    /// The exact `FFXI_CONNECTIONS_V1/V2` walking row for this direction.
    pub fn row(self) -> String {
        self.exit()
            .row(self.source_scene(), self.destination_scene())
    }
}

/// The Monarch Linn passage the host takes on its own for the character
/// standing in `area`: into the Linn from Riverne A01 while Ancient Vows is
/// open, out of the Linn whenever it is not (won, lost or timed out).
pub fn linn_transfer(
    area: u16,
    fields: &crate::battlefield::Ledger<crate::mission_line::Promathia>,
) -> Option<LinnPassage> {
    // From 27F a second battlefield (The Savage) is fought in the Linn: the
    // way in from Riverne A01 serves Ancient Vows only, and nobody is carried
    // out while either is open.
    let vows = fields.active().is_some_and(|(b, _)| b.step == ANCIENT_VOWS);
    let open = fields.active().and_then(|(b, _)| b.arena) == Some(MONARCH_LINN.area);
    LinnPassage::ALL
        .into_iter()
        .find(|p| p.source_area() == area && if p.inward() { vows } else { !open })
}

/// Walking across the Monarch Linn passage is refused: the Linn opens only
/// through the Spatial Displacement's battlefield, which keeps the player
/// until it is won or lost.
pub fn linn_passage_blocker(
    source: u64,
    destination: u64,
    fields: &crate::battlefield::Ledger<crate::mission_line::Promathia>,
) -> Option<&'static str> {
    let p = LinnPassage::ALL
        .into_iter()
        .find(|p| p.source_scene() == source && p.destination_scene() == destination)?;
    if p.inward() {
        Some("Monarch Linn opens only through the Spatial Displacement; examine it to enter.")
    } else if fields.active().and_then(|(b, _)| b.arena) == Some(MONARCH_LINN.area) {
        Some("The battlefield holds you until it is won or lost.")
    } else {
        None
    }
}

/// 84-area catalog neighbours of the chapter 3 zones (27E).
pub const JUGNER_AREA: u16 = 104;
pub const JUGNER_SCENE: u64 = 0xe6fb37a00ae36096;
pub const BUBURIMU_AREA: u16 = 118;
pub const BUBURIMU_SCENE: u64 = 0x80053aa18a0611f2;
pub const BEAUCEDINE_AREA: u16 = 111;
pub const BEAUCEDINE_SCENE: u64 = 0x881614c45baf2645;
pub const TAHRONGI_AREA: u16 = crate::zilart_zones::TAHRONGI_AREA;
pub const TAHRONGI_SCENE: u64 = crate::zilart_zones::TAHRONGI_SCENE;

/// One end of a chapter 3 passage: an admitted zone or an 84-area neighbour.
fn end(area: u16) -> (u16, u64) {
    match area {
        JUGNER_AREA => (JUGNER_AREA, JUGNER_SCENE),
        BUBURIMU_AREA => (BUBURIMU_AREA, BUBURIMU_SCENE),
        BEAUCEDINE_AREA => (BEAUCEDINE_AREA, BEAUCEDINE_SCENE),
        TAHRONGI_AREA => (TAHRONGI_AREA, TAHRONGI_SCENE),
        a => zone(a).map_or((a, 0), |z| (z.area, z.scene)),
    }
}

/// Offline typed walking passages of chapter 3 (27E), both directions of
/// three links to existing 84-area zones, in the retail neighbourhood:
/// Jugner Forest ↔ Carpenters' Landing, Buburimu Peninsula ↔ Attohwa Chasm
/// and Beaucedine Glacier ↔ Pso'Xja. The planes and arrival poses were
/// chosen from collision-supported samples of the baked landscapes, away
/// from those zones' hostiles and exits; they are stand-ins, not decoded
/// retail zone lines (Pso'Xja's retail entrance and its Stone Doors are not
/// decoded either).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ForkPassage {
    JugnerToCarpenters,
    CarpentersToJugner,
    BuburimuToAttohwa,
    AttohwaToBuburimu,
    BeaucedineToPsoxja,
    PsoxjaToBeaucedine,
}
impl ForkPassage {
    pub const ALL: [Self; 6] = [
        Self::JugnerToCarpenters,
        Self::CarpentersToJugner,
        Self::BuburimuToAttohwa,
        Self::AttohwaToBuburimu,
        Self::BeaucedineToPsoxja,
        Self::PsoxjaToBeaucedine,
    ];
    pub fn source_area(self) -> u16 {
        match self {
            Self::JugnerToCarpenters => JUGNER_AREA,
            Self::CarpentersToJugner => CARPENTERS_LANDING.area,
            Self::BuburimuToAttohwa => BUBURIMU_AREA,
            Self::AttohwaToBuburimu => ATTOHWA_CHASM.area,
            Self::BeaucedineToPsoxja => BEAUCEDINE_AREA,
            Self::PsoxjaToBeaucedine => PSOXJA.area,
        }
    }
    pub fn source_scene(self) -> u64 {
        end(self.source_area()).1
    }
    pub fn destination_area(self) -> u16 {
        self.reverse().source_area()
    }
    pub fn destination_scene(self) -> u64 {
        self.reverse().source_scene()
    }
    pub fn reverse(self) -> Self {
        match self {
            Self::JugnerToCarpenters => Self::CarpentersToJugner,
            Self::CarpentersToJugner => Self::JugnerToCarpenters,
            Self::BuburimuToAttohwa => Self::AttohwaToBuburimu,
            Self::AttohwaToBuburimu => Self::BuburimuToAttohwa,
            Self::BeaucedineToPsoxja => Self::PsoxjaToBeaucedine,
            Self::PsoxjaToBeaucedine => Self::BeaucedineToPsoxja,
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
            // Jugner's open forest floor south of the northern cliffs (floor
            // y=0), walking -Z. Arrival on Carpenters' Landing's western
            // valley floor, facing east.
            Self::JugnerToCarpenters => Exit {
                axis: Axis::Z,
                plane: -198.,
                outward: -1.,
                lateral: [0., 8.],
                height: [-1., 1.],
                arrival: Vec3::new(-100., -13.375, 104.),
                heading: FRAC_PI_2,
                yaw: FRAC_PI_2,
            },
            // West side of that valley (floor y≈-12.9), walking -X. Arrival
            // back on the Jugner forest floor, facing north, away from it.
            Self::CarpentersToJugner => Exit {
                axis: Axis::X,
                plane: -126.,
                outward: -1.,
                lateral: [100., 108.],
                height: [-13.94, -11.94],
                arrival: Vec3::new(4., 0., -192.),
                heading: 0.,
                yaw: 0.,
            },
            // Buburimu's grass terrace north-east of the Zu (floor y≈7.8),
            // walking +Z. Arrival on Attohwa Chasm's western plateau, facing
            // east.
            Self::BuburimuToAttohwa => Exit {
                axis: Axis::Z,
                plane: 168.,
                outward: 1.,
                lateral: [236., 244.],
                height: [6.83, 8.83],
                arrival: Vec3::new(-448., 4.423, -8.),
                heading: FRAC_PI_2,
                yaw: -std::f32::consts::FRAC_PI_2,
            },
            // West rim of that plateau (floor y=4), walking -X. Arrival back
            // on the Buburimu terrace, facing south, away from it.
            Self::AttohwaToBuburimu => Exit {
                axis: Axis::X,
                plane: -480.5,
                outward: -1.,
                lateral: [-6., -2.],
                height: [3., 5.],
                arrival: Vec3::new(240., 7.9, 126.),
                heading: PI,
                yaw: 0.,
            },
            // Beaucedine's lower snowfield (floor y≈-0.75), walking +X.
            // Arrival in Pso'Xja's eastern corridor at the tower hub level,
            // facing west into the tower.
            Self::BeaucedineToPsoxja => Exit {
                axis: Axis::X,
                plane: 340.,
                outward: 1.,
                lateral: [-12., -4.],
                height: [-1.75, 0.25],
                arrival: Vec3::new(6., 0., 50.),
                heading: -FRAC_PI_2,
                yaw: -FRAC_PI_2,
            },
            // East end of that corridor (floor y=0), walking +X. Arrival
            // back on the snowfield, facing west, away from it.
            Self::PsoxjaToBeaucedine => Exit {
                axis: Axis::X,
                plane: 28.,
                outward: 1.,
                lateral: [47., 53.],
                height: [-1., 1.],
                arrival: Vec3::new(298., -0.3, -12.),
                heading: -FRAC_PI_2,
                yaw: -FRAC_PI_2,
            },
        }
    }
    /// The exact `FFXI_CONNECTIONS_V1/V2` walking row for this direction.
    pub fn row(self) -> String {
        self.exit()
            .row(self.source_scene(), self.destination_scene())
    }
}

/// The step 3-3 The Road Forks completes (its two battlefields' step).
pub const ROAD_FORKS: u8 = 10;
/// The step 3-5 Darkness Named completes (its battlefield's step).
pub const DARKNESS_NAMED: u8 = 12;

/// The Shrouded Maw's arena passage (27E): Tahrongi Canyon ↔ The Shrouded
/// Maw, both directions. Like [`LinnPassage`] it is a walking-exit row
/// authored on collision-supported samples (not a decoded retail zone line);
/// the host takes it itself ([`maw_transfer`]) and refuses it on foot
/// ([`maw_passage_blocker`]). The Maw end is its static lower hall: the
/// upper arena floor is drawn but carries no collision.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MawPassage {
    TahrongiToMaw,
    MawToTahrongi,
}
impl MawPassage {
    pub const ALL: [Self; 2] = [Self::TahrongiToMaw, Self::MawToTahrongi];
    pub fn inward(self) -> bool {
        self == Self::TahrongiToMaw
    }
    fn ends(self) -> ((u16, u64), (u16, u64)) {
        let (tahrongi, maw) = (end(TAHRONGI_AREA), end(SHROUDED_MAW.area));
        if self.inward() {
            (tahrongi, maw)
        } else {
            (maw, tahrongi)
        }
    }
    pub fn source_area(self) -> u16 {
        self.ends().0 .0
    }
    pub fn source_scene(self) -> u64 {
        self.ends().0 .1
    }
    pub fn destination_area(self) -> u16 {
        self.ends().1 .0
    }
    pub fn destination_scene(self) -> u64 {
        self.ends().1 .1
    }
    pub fn reverse(self) -> Self {
        if self.inward() {
            Self::MawToTahrongi
        } else {
            Self::TahrongiToMaw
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
            // West edge of a Tahrongi plateau beside the Maw's entrance
            // (floor y≈7.8), walking -X. Arrival on the Maw's lower hall
            // north of Diabolos, facing him (-Z).
            Self::TahrongiToMaw => Exit {
                axis: Axis::X,
                plane: -46.,
                outward: -1.,
                lateral: [-42., -34.],
                height: [6.81, 8.81],
                arrival: Vec3::new(5., -40., 25.),
                heading: PI,
                yaw: 0.,
            },
            // North end of the lower hall (floor y=-40), walking +Z. Arrival
            // beside the entrance on the plateau, facing away from it
            // (re730: east-south-east).
            Self::MawToTahrongi => Exit {
                axis: Axis::Z,
                plane: 36.,
                outward: 1.,
                lateral: [-24., -16.],
                height: [-41., -39.],
                arrival: Vec3::new(-28., 7.8, -38.),
                heading: 1.8325957,
                yaw: -1.3089969,
            },
        }
    }
    /// The exact `FFXI_CONNECTIONS_V1/V2` walking row for this direction.
    pub fn row(self) -> String {
        self.exit()
            .row(self.source_scene(), self.destination_scene())
    }
}

/// The Shrouded Maw passage the host takes on its own for the character
/// standing in `area`: into the Maw from Tahrongi Canyon while Darkness
/// Named is open, out of the Maw whenever it is not (won, lost or timed out).
pub fn maw_transfer(
    area: u16,
    fields: &crate::battlefield::Ledger<crate::mission_line::Promathia>,
) -> Option<MawPassage> {
    let open = fields.active().and_then(|(b, _)| b.arena) == Some(SHROUDED_MAW.area);
    MawPassage::ALL
        .into_iter()
        .find(|p| p.source_area() == area && p.inward() == open)
}

/// Walking across the Maw passage is refused: the Maw opens only through its
/// entrance's battlefield, which keeps the player until it is won or lost.
pub fn maw_passage_blocker(
    source: u64,
    destination: u64,
    fields: &crate::battlefield::Ledger<crate::mission_line::Promathia>,
) -> Option<&'static str> {
    let p = MawPassage::ALL
        .into_iter()
        .find(|p| p.source_scene() == source && p.destination_scene() == destination)?;
    if p.inward() {
        Some("The Shrouded Maw opens only through its entrance; examine it to enter.")
    } else if fields.active().and_then(|(b, _)| b.arena) == Some(SHROUDED_MAW.area) {
        Some("The battlefield holds you until it is won or lost.")
    } else {
        None
    }
}

/// The first chapter 4 step, 4-1 Sheltering Doubt (27F).
pub const SHELTERING_DOUBT: u8 = 13;
/// The step 4-2 The Savage completes (its battlefield's step).
pub const THE_SAVAGE: u8 = 14;
/// The step 4-3 The Secrets of Worship completes (its battlefield's step).
pub const SECRETS_OF_WORSHIP: u8 = 15;

/// Offline typed walking passages of chapter 4 (27F), both directions of two
/// links in the retail neighbourhood: Misareaux Coast ↔ Sacrarium and
/// Tavnazian Safehold ↔ Sealion's Den. The planes and arrival poses were
/// chosen from collision-supported samples of the baked landscapes, away from
/// those zones' hostiles, residents and exits; they are stand-ins, not decoded
/// retail zone lines. The Den end is the middle airship's deck.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorshipPassage {
    MisareauxToSacrarium,
    SacrariumToMisareaux,
    SafeholdToDen,
    DenToSafehold,
}
impl WorshipPassage {
    pub const ALL: [Self; 4] = [
        Self::MisareauxToSacrarium,
        Self::SacrariumToMisareaux,
        Self::SafeholdToDen,
        Self::DenToSafehold,
    ];
    fn source(self) -> Zone {
        match self {
            Self::MisareauxToSacrarium => MISAREAUX_COAST,
            Self::SacrariumToMisareaux => SACRARIUM,
            Self::SafeholdToDen => TAVNAZIAN_SAFEHOLD,
            Self::DenToSafehold => SEALIONS_DEN,
        }
    }
    pub fn source_area(self) -> u16 {
        self.source().area
    }
    pub fn source_scene(self) -> u64 {
        self.source().scene
    }
    pub fn destination_area(self) -> u16 {
        self.reverse().source_area()
    }
    pub fn destination_scene(self) -> u64 {
        self.reverse().source_scene()
    }
    pub fn reverse(self) -> Self {
        match self {
            Self::MisareauxToSacrarium => Self::SacrariumToMisareaux,
            Self::SacrariumToMisareaux => Self::MisareauxToSacrarium,
            Self::SafeholdToDen => Self::DenToSafehold,
            Self::DenToSafehold => Self::SafeholdToDen,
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
            // South rim of Misareaux's upper terrace (floor y≈23.3), walking
            // -Z. Arrival at the west end of the Sacrarium's long corridor,
            // facing east into the temple.
            Self::MisareauxToSacrarium => Exit {
                axis: Axis::Z,
                plane: -10.,
                outward: -1.,
                lateral: [104., 112.],
                height: [22.3, 24.3],
                arrival: Vec3::new(-296., 16.071, 100.),
                heading: FRAC_PI_2,
                yaw: FRAC_PI_2,
            },
            // West end of that corridor (floor y≈16.1), walking -X. Arrival
            // on the terrace, facing north, away from the return plane.
            Self::SacrariumToMisareaux => Exit {
                axis: Axis::X,
                plane: -310.,
                outward: -1.,
                lateral: [98., 102.],
                height: [15.1, 17.1],
                arrival: Vec3::new(110., 24.2, 6.),
                heading: 0.,
                yaw: 0.,
            },
            // South side of the Safehold's upper ring (floor y≈36.75), walking
            // -Z. Arrival on the middle airship's deck, facing its bow (+Z).
            Self::SafeholdToDen => Exit {
                axis: Axis::Z,
                plane: -27.,
                outward: -1.,
                lateral: [-4., 2.],
                height: [35.75, 37.75],
                arrival: Vec3::new(-7., 151.148, 156.),
                heading: 0.,
                yaw: 0.,
            },
            // The deck's port quarter (floor y≈151.15), walking -Z. Arrival
            // back on the ring, facing north, away from the return plane.
            Self::DenToSafehold => Exit {
                axis: Axis::Z,
                plane: 149.,
                outward: -1.,
                lateral: [-9., -5.],
                height: [150.15, 152.15],
                arrival: Vec3::new(-4., 36.75, -23.),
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

/// The Savage's arena passage (27F): Misareaux Coast ↔ Monarch Linn, both
/// directions, beside the Dilapidated Gate. Like [`LinnPassage`] it is a
/// walking-exit row authored on collision-supported samples (not a decoded
/// retail zone line); the host takes it itself ([`savage_transfer`]) and
/// refuses it on foot ([`savage_passage_blocker`]). Retail goes through
/// Riverne - Site #B01, which here is the Zilart Storms of Fate arena.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SavagePassage {
    MisareauxToLinn,
    LinnToMisareaux,
}
impl SavagePassage {
    pub const ALL: [Self; 2] = [Self::MisareauxToLinn, Self::LinnToMisareaux];
    pub fn inward(self) -> bool {
        self == Self::MisareauxToLinn
    }
    fn ends(self) -> (Zone, Zone) {
        if self.inward() {
            (MISAREAUX_COAST, MONARCH_LINN)
        } else {
            (MONARCH_LINN, MISAREAUX_COAST)
        }
    }
    pub fn source_area(self) -> u16 {
        self.ends().0.area
    }
    pub fn source_scene(self) -> u64 {
        self.ends().0.scene
    }
    pub fn destination_area(self) -> u16 {
        self.ends().1.area
    }
    pub fn destination_scene(self) -> u64 {
        self.ends().1.scene
    }
    pub fn reverse(self) -> Self {
        if self.inward() {
            Self::LinnToMisareaux
        } else {
            Self::MisareauxToLinn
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
            // East of the Dilapidated Gate on Misareaux's upper terrace (floor
            // y=24), walking +X. Arrival in the Linn's basin west of Ouryu,
            // facing north (re730: away from the Linn's return plane).
            Self::MisareauxToLinn => Exit {
                axis: Axis::X,
                plane: 128.,
                outward: 1.,
                lateral: [0., 8.],
                height: [23., 25.],
                arrival: Vec3::new(-12., -1.8, -15.),
                heading: 0.,
                yaw: std::f32::consts::PI,
            },
            // South rim of the basin (floor y=-1.8), walking -Z. Arrival beside
            // the Dilapidated Gate, facing west, away from the plane.
            Self::LinnToMisareaux => Exit {
                axis: Axis::Z,
                plane: -22.,
                outward: -1.,
                lateral: [-8., -2.],
                height: [-2.8, -0.8],
                arrival: Vec3::new(118., 23.614, 16.),
                heading: -FRAC_PI_2,
                yaw: std::f32::consts::FRAC_PI_2,
            },
        }
    }
    /// The exact `FFXI_CONNECTIONS_V1/V2` walking row for this direction.
    pub fn row(self) -> String {
        self.exit()
            .row(self.source_scene(), self.destination_scene())
    }
}

/// The Savage passage the host takes on its own for the character standing
/// in `area`: into Monarch Linn from Misareaux Coast while The Savage is
/// open; out of the Linn to Misareaux once The Savage is the current or a
/// completed step and no Linn battlefield is open (before that, the way out
/// is Ancient Vows' [`linn_transfer`]).
pub fn savage_transfer(
    area: u16,
    fields: &crate::battlefield::Ledger<crate::mission_line::Promathia>,
    completed: u8,
) -> Option<SavagePassage> {
    let savage = fields.active().is_some_and(|(b, _)| b.step == THE_SAVAGE);
    let open = fields.active().and_then(|(b, _)| b.arena) == Some(MONARCH_LINN.area);
    SavagePassage::ALL.into_iter().find(|p| {
        p.source_area() == area
            && if p.inward() {
                savage
            } else {
                !open && completed >= THE_SAVAGE
            }
    })
}

/// Walking across The Savage's passage is refused: the Linn opens only
/// through the Dilapidated Gate's battlefield, which keeps the player until
/// it is won or lost.
pub fn savage_passage_blocker(
    source: u64,
    destination: u64,
    fields: &crate::battlefield::Ledger<crate::mission_line::Promathia>,
) -> Option<&'static str> {
    let p = SavagePassage::ALL
        .into_iter()
        .find(|p| p.source_scene() == source && p.destination_scene() == destination)?;
    if p.inward() {
        Some("Monarch Linn opens to you only through the Dilapidated Gate; examine it to enter.")
    } else if fields.active().and_then(|(b, _)| b.arena) == Some(MONARCH_LINN.area) {
        Some("The battlefield holds you until it is won or lost.")
    } else {
        None
    }
}

/// The first chapter 5 step, 5-1 The Enduring Tumult of War (27G).
pub const ENDURING_TUMULT: u8 = 17;
/// The step 5-2 Desires of Emptiness completes (its battlefield's step).
pub const DESIRES_OF_EMPTINESS: u8 = 18;

/// Offline typed walking passage of chapter 5 (27G), both directions of the
/// retail link Pso'Xja ↔ Promyvion - Vahzl. The Pso'Xja end is the east end
/// of an upper corridor north of the Beaucedine passage, beside the 5-1
/// Stone Door; the Promyvion end is the south rim of its entry island. The
/// way in stays sealed until 5-1 is complete ([`vahzl_passage_blocker`]).
/// The planes and arrival poses were chosen from collision-supported samples
/// of the baked landscapes, away from those zones' hostiles; they are
/// stand-ins, not decoded retail zone lines.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VahzlPassage {
    PsoxjaToVahzl,
    VahzlToPsoxja,
}
impl VahzlPassage {
    pub const ALL: [Self; 2] = [Self::PsoxjaToVahzl, Self::VahzlToPsoxja];
    fn source(self) -> Zone {
        match self {
            Self::PsoxjaToVahzl => PSOXJA,
            Self::VahzlToPsoxja => PROMYVION_VAHZL,
        }
    }
    pub fn source_area(self) -> u16 {
        self.source().area
    }
    pub fn source_scene(self) -> u64 {
        self.source().scene
    }
    pub fn destination_area(self) -> u16 {
        self.reverse().source_area()
    }
    pub fn destination_scene(self) -> u64 {
        self.reverse().source_scene()
    }
    pub fn reverse(self) -> Self {
        match self {
            Self::PsoxjaToVahzl => Self::VahzlToPsoxja,
            Self::VahzlToPsoxja => Self::PsoxjaToVahzl,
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
            // East along Pso'Xja's upper corridor (floor y=0, z 67..73),
            // walking +X. Arrival on Promyvion - Vahzl's entry island north of
            // its spawn, facing north (+Z), away from the return plane.
            Self::PsoxjaToVahzl => Exit {
                axis: Axis::X,
                plane: 24.,
                outward: 1.,
                lateral: [67., 73.],
                height: [-1., 1.],
                arrival: Vec3::new(4., 0., -8.),
                heading: 0.,
                yaw: std::f32::consts::PI,
            },
            // South rim of the entry island (floor y≈0), walking -Z. Arrival
            // back in the corridor beside the Stone Door, facing west, away
            // from the return plane.
            Self::VahzlToPsoxja => Exit {
                axis: Axis::Z,
                plane: -14.,
                outward: -1.,
                lateral: [-24., -16.],
                height: [-1., 1.],
                arrival: Vec3::new(16., 0., 70.),
                heading: -FRAC_PI_2,
                yaw: std::f32::consts::FRAC_PI_2,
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

/// Desires of Emptiness' arena passage (27G): Promyvion - Vahzl ↔ the Spire of
/// Vahzl, both directions, beside the Promyvion's Memory Flux. Like
/// [`ArenaPassage`] it is a walking-exit row authored on collision-supported
/// samples (not a decoded retail zone line); the host takes it itself
/// ([`vahzl_transfer`]) and refuses it on foot ([`vahzl_passage_blocker`]).
/// After the battlefield closes (won, lost or timed out) the way out leads
/// back to the Memory Flux.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VahzlSpirePassage {
    VahzlToSpire,
    SpireToVahzl,
}
impl VahzlSpirePassage {
    pub const ALL: [Self; 2] = [Self::VahzlToSpire, Self::SpireToVahzl];
    pub fn inward(self) -> bool {
        self == Self::VahzlToSpire
    }
    fn ends(self) -> (Zone, Zone) {
        if self.inward() {
            (PROMYVION_VAHZL, SPIRE_OF_VAHZL)
        } else {
            (SPIRE_OF_VAHZL, PROMYVION_VAHZL)
        }
    }
    pub fn source_area(self) -> u16 {
        self.ends().0.area
    }
    pub fn source_scene(self) -> u64 {
        self.ends().0.scene
    }
    pub fn destination_area(self) -> u16 {
        self.ends().1.area
    }
    pub fn destination_scene(self) -> u64 {
        self.ends().1.scene
    }
    pub fn reverse(self) -> Self {
        if self.inward() {
            Self::SpireToVahzl
        } else {
            Self::VahzlToSpire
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
            // East of the Memory Flux on the entry island (floor y=0), walking
            // +X. Arrival (re747) on the drawn platform's north arm, facing
            // south into the arena (the room is Dem's and Mea's).
            Self::VahzlToSpire => Exit {
                axis: Axis::X,
                plane: 44.,
                outward: 1.,
                lateral: [-8., 0.],
                height: [-1., 1.],
                arrival: SPIRE_ARRIVAL_NORTH,
                heading: PI,
                yaw: 0.,
            },
            // re747: across the entry corridor north of the dais, walking +Z.
            // Arrival beside the Memory Flux, facing east toward it.
            Self::SpireToVahzl => Exit {
                axis: Axis::Z,
                plane: SPIRE_EXIT_NEAR,
                outward: 1.,
                lateral: SPIRE_CORRIDOR,
                height: SPIRE_CORRIDOR_HEIGHT,
                arrival: Vec3::new(32., 0., 0.),
                heading: FRAC_PI_2,
                yaw: FRAC_PI_2,
            },
        }
    }
    /// The exact `FFXI_CONNECTIONS_V1/V2` walking row for this direction.
    pub fn row(self) -> String {
        self.exit()
            .row(self.source_scene(), self.destination_scene())
    }
}

/// The Spire of Vahzl passage the host takes on its own for the character
/// standing in `area`: into the Spire from Promyvion - Vahzl while Desires of
/// Emptiness is open; out of the Spire back to the Memory Flux whenever it is
/// not (won, lost or timed out). `None` everywhere else.
pub fn vahzl_transfer(
    area: u16,
    fields: &crate::battlefield::Ledger<crate::mission_line::Promathia>,
) -> Option<VahzlSpirePassage> {
    let open = fields.active().and_then(|(b, _)| b.arena) == Some(SPIRE_OF_VAHZL.area);
    VahzlSpirePassage::ALL
        .into_iter()
        .find(|p| p.source_area() == area && p.inward() == open)
}

/// Chapter 5 passages refused on foot: the way from Pso'Xja into Promyvion -
/// Vahzl stays sealed until 5-1 The Enduring Tumult of War is complete; the
/// Spire opens only through its Memory Flux, and its battlefield keeps the
/// player until it is won or lost.
pub fn vahzl_passage_blocker(
    source: u64,
    destination: u64,
    fields: &crate::battlefield::Ledger<crate::mission_line::Promathia>,
    completed: u8,
) -> Option<&'static str> {
    if source == VahzlPassage::PsoxjaToVahzl.source_scene()
        && destination == VahzlPassage::PsoxjaToVahzl.destination_scene()
    {
        return (completed <= ENDURING_TUMULT).then_some(
            "The Stone Door is sealed. Its way to Promyvion - Vahzl has not opened to you.",
        );
    }
    let p = VahzlSpirePassage::ALL
        .into_iter()
        .find(|p| p.source_scene() == source && p.destination_scene() == destination)?;
    if p.inward() {
        Some("The Spire of Vahzl opens only through its Memory Flux; examine it to enter.")
    } else if fields.active().and_then(|(b, _)| b.arena) == Some(SPIRE_OF_VAHZL.area) {
        Some("The battlefield holds you until it is won or lost.")
    } else {
        None
    }
}

/// 8-4 Dawn's arena passage (27Q): The Garden of Ru'Hmet ↔ Empyreal
/// Paradox, both directions, beside Ru'Hmet's Cermet Portal (retail descends
/// by the main Garden elevator). Like [`VahzlSpirePassage`] it is a
/// walking-exit row authored on collision-supported samples (not a decoded
/// retail zone line); the host takes it itself ([`paradox_transfer`]) and
/// refuses it on foot ([`paradox_passage_blocker`]). After the battlefield
/// closes (won, lost or timed out) the way out leads back to the portal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParadoxPassage {
    RuHmetToParadox,
    ParadoxToRuHmet,
}
impl ParadoxPassage {
    pub const ALL: [Self; 2] = [Self::RuHmetToParadox, Self::ParadoxToRuHmet];
    pub fn inward(self) -> bool {
        self == Self::RuHmetToParadox
    }
    fn ends(self) -> (Zone, Zone) {
        if self.inward() {
            (GARDEN_OF_RU_HMET, EMPYREAL_PARADOX)
        } else {
            (EMPYREAL_PARADOX, GARDEN_OF_RU_HMET)
        }
    }
    pub fn source_area(self) -> u16 {
        self.ends().0.area
    }
    pub fn source_scene(self) -> u64 {
        self.ends().0.scene
    }
    pub fn destination_area(self) -> u16 {
        self.ends().1.area
    }
    pub fn destination_scene(self) -> u64 {
        self.ends().1.scene
    }
    pub fn reverse(self) -> Self {
        if self.inward() {
            Self::ParadoxToRuHmet
        } else {
            Self::RuHmetToParadox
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
            // East of the Cermet Portal on Ru'Hmet's ring floor (y=0),
            // walking +X. Arrival on the first arena's floor 25 m south of
            // its centre, facing north (+Z) toward Promathia.
            Self::RuHmetToParadox => Exit {
                axis: Axis::X,
                plane: -410.,
                outward: 1.,
                lateral: [362., 370.],
                height: [-1., 1.],
                arrival: EMPYREAL_PARADOX.spawn,
                heading: 0.,
                yaw: std::f32::consts::PI,
            },
            // The first arena's south floor (y≈-0.05), walking -Z. Arrival
            // on Ru'Hmet's ring floor 10 m south of the portal, facing away
            // from it (re730: south).
            Self::ParadoxToRuHmet => Exit {
                axis: Axis::Z,
                plane: 488.,
                outward: -1.,
                lateral: [516., 524.],
                height: [-1., 1.],
                arrival: Vec3::new(-420., 0., 356.),
                heading: std::f32::consts::PI,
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

/// The Empyreal Paradox passage the host takes on its own for the character
/// standing in `area`: into the arena from Ru'Hmet while Dawn's fight is
/// open; out of the arena back to the portal whenever it is not. `None`
/// everywhere else.
pub fn paradox_transfer(
    area: u16,
    fields: &crate::battlefield::Ledger<crate::mission_line::Promathia>,
) -> Option<ParadoxPassage> {
    let open = fields.active().and_then(|(b, _)| b.arena) == Some(EMPYREAL_PARADOX.area);
    ParadoxPassage::ALL
        .into_iter()
        .find(|p| p.source_area() == area && p.inward() == open)
}

/// Empyreal Paradox passages refused on foot: the arena opens only through
/// the Cermet Portal, and its battlefield keeps the player until it is won
/// or lost.
pub fn paradox_passage_blocker(
    source: u64,
    destination: u64,
    fields: &crate::battlefield::Ledger<crate::mission_line::Promathia>,
) -> Option<&'static str> {
    let p = ParadoxPassage::ALL
        .into_iter()
        .find(|p| p.source_scene() == source && p.destination_scene() == destination)?;
    if p.inward() {
        Some("Empyreal Paradox opens only through the Cermet Portal; examine it to enter.")
    } else if fields.active().and_then(|(b, _)| b.arena) == Some(EMPYREAL_PARADOX.area) {
        Some("The battlefield holds you until it is won or lost.")
    } else {
        None
    }
}

/// The Konschtat Highlands end of the Movalpolos passage (an 84-area
/// catalog zone; Promyvion - Dem's crag is its other Promathia link).
pub const KONSCHTAT_AREA: u16 = crate::zilart_zones::KONSCHTAT_AREA;
pub const KONSCHTAT_SCENE: u64 = crate::zilart_zones::KONSCHTAT_SCENE;

/// Offline typed walking passages of Louverance's path (27H), both
/// directions of two links: Konschtat Highlands ↔ Oldton Movalpolos (the
/// retail approach to Movalpolos from the Bastok region) and Oldton ↔ Newton
/// Movalpolos. The Konschtat end is the east rim of a level shelf in the
/// highlands' south-east; the Oldton ends are its north bridge and a south
/// walkway; the Newton end is the west tunnel of its long walkway. Planes and
/// arrival poses were chosen from collision-supported samples of the baked
/// landscapes, away from those zones' hostiles; they are stand-ins, not
/// decoded retail zone lines. None is sealed (retail has no gate here).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MovalpolosPassage {
    KonschtatToOldton,
    OldtonToKonschtat,
    OldtonToNewton,
    NewtonToOldton,
}
impl MovalpolosPassage {
    pub const ALL: [Self; 4] = [
        Self::KonschtatToOldton,
        Self::OldtonToKonschtat,
        Self::OldtonToNewton,
        Self::NewtonToOldton,
    ];
    fn source(self) -> (u16, u64) {
        match self {
            Self::KonschtatToOldton => (KONSCHTAT_AREA, KONSCHTAT_SCENE),
            Self::OldtonToKonschtat | Self::OldtonToNewton => {
                (OLDTON_MOVALPOLOS.area, OLDTON_MOVALPOLOS.scene)
            }
            Self::NewtonToOldton => (NEWTON_MOVALPOLOS.area, NEWTON_MOVALPOLOS.scene),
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
            Self::KonschtatToOldton => Self::OldtonToKonschtat,
            Self::OldtonToKonschtat => Self::KonschtatToOldton,
            Self::OldtonToNewton => Self::NewtonToOldton,
            Self::NewtonToOldton => Self::OldtonToNewton,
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
            // East rim of Konschtat's south-eastern shelf (floor y≈15.6),
            // walking +X. Arrival on Oldton's north bridge (floor y≈8), facing
            // south (-Z), away from the return plane.
            Self::KonschtatToOldton => Exit {
                axis: Axis::X,
                plane: 516.,
                outward: 1.,
                lateral: [-430., -406.],
                height: [14., 17.],
                arrival: Vec3::new(-340., 8., 420.),
                heading: PI,
                yaw: 0.,
            },
            // North end of Oldton's north bridge (floor y≈7.9), walking +Z.
            // Arrival on the Konschtat shelf facing west (-X).
            Self::OldtonToKonschtat => Exit {
                axis: Axis::Z,
                plane: 440.,
                outward: 1.,
                lateral: [-343., -337.],
                height: [7., 9.5],
                arrival: Vec3::new(480., 15.7, -418.),
                heading: -FRAC_PI_2,
                yaw: std::f32::consts::FRAC_PI_2,
            },
            // South walkway of Oldton's west rooms (floor y≈-8), walking -Z.
            // Arrival on Newton's west walkway facing east (+X).
            Self::OldtonToNewton => Exit {
                axis: Axis::Z,
                plane: -54.,
                outward: -1.,
                lateral: [-261., -255.],
                height: [-9., -7.],
                arrival: Vec3::new(-340., -8.1, -180.),
                heading: FRAC_PI_2,
                yaw: FRAC_PI_2,
            },
            // West tunnel of Newton's long walkway (floor y≈-4.3), walking
            // -X. Arrival on Oldton's south walkway facing north (+Z).
            Self::NewtonToOldton => Exit {
                axis: Axis::X,
                plane: -404.,
                outward: -1.,
                lateral: [-182., -178.],
                height: [-5.5, -3.],
                arrival: Vec3::new(-258., -8., -36.),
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

/// A Century of Hardship's arena passage (27H): Oldton Movalpolos ↔ Mine
/// Shaft #2716, both directions. The Oldton end is the east rail of the
/// north bridge beside the Rusty Lever (nobody walks over it); the Mine
/// Shaft end is the bridge to the middle arena's platform. Like
/// [`ArenaPassage`] it is a walking-exit row authored on collision-supported
/// samples (not a decoded retail zone line); the host takes it itself
/// ([`shaft_transfer`]) and refuses it on foot ([`shaft_passage_blocker`]).
/// After the battlefield closes (won, lost or timed out) the way out leads
/// back to the Rusty Lever.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShaftPassage {
    OldtonToShaft,
    ShaftToOldton,
}
impl ShaftPassage {
    pub const ALL: [Self; 2] = [Self::OldtonToShaft, Self::ShaftToOldton];
    pub fn inward(self) -> bool {
        self == Self::OldtonToShaft
    }
    fn ends(self) -> (Zone, Zone) {
        if self.inward() {
            (OLDTON_MOVALPOLOS, MINE_SHAFT)
        } else {
            (MINE_SHAFT, OLDTON_MOVALPOLOS)
        }
    }
    pub fn source_area(self) -> u16 {
        self.ends().0.area
    }
    pub fn source_scene(self) -> u64 {
        self.ends().0.scene
    }
    pub fn destination_area(self) -> u16 {
        self.ends().1.area
    }
    pub fn destination_scene(self) -> u64 {
        self.ends().1.scene
    }
    pub fn reverse(self) -> Self {
        if self.inward() {
            Self::ShaftToOldton
        } else {
            Self::OldtonToShaft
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
            // The north bridge's east rail beside the Rusty Lever (floor
            // y≈8), walking +X. Arrival on the Mine Shaft's bridge facing the
            // platform (+Z).
            Self::OldtonToShaft => Exit {
                axis: Axis::X,
                plane: -338.,
                outward: 1.,
                lateral: [344., 350.],
                height: [7., 9.5],
                arrival: Vec3::new(20., 0., -30.),
                heading: 0.,
                yaw: std::f32::consts::PI,
            },
            // The Mine Shaft's bridge (floor y≈0), walking -Z. Arrival on the
            // north bridge beside the Rusty Lever, facing north-north-west
            // (re730: away from the bridge's return plane).
            Self::ShaftToOldton => Exit {
                axis: Axis::Z,
                plane: -60.,
                outward: -1.,
                lateral: [18., 22.],
                height: [-1., 1.],
                arrival: Vec3::new(-340., 8., 366.),
                heading: -0.2617994,
                yaw: 2.8797932,
            },
        }
    }
    /// The exact `FFXI_CONNECTIONS_V1/V2` walking row for this direction.
    pub fn row(self) -> String {
        self.exit()
            .row(self.source_scene(), self.destination_scene())
    }
}

/// Whether `at` in Mine Shaft #2716 is one of its three arenas. The shaft's
/// two corridors lie far from them (z -620 to -560, and 480 to 520): the way
/// in from Newton Movalpolos to the Shaft Entrance, and the way out to it.
pub fn shaft_arena(at: glam::Vec3) -> bool {
    at.z.abs() < 300.
}

/// The Mine Shaft passage the host takes on its own for the character
/// standing at `at` in `area`: into the Mine Shaft from Oldton while A
/// Century of Hardship is open; out of the Mine Shaft's arenas back to the
/// Rusty Lever whenever it is not (won, lost or timed out). `None` everywhere
/// else: whoever walks the shaft's corridors stays there.
pub fn shaft_transfer(
    area: u16,
    at: glam::Vec3,
    fields: &crate::battlefield::Ledger<crate::mission_line::Promathia>,
) -> Option<ShaftPassage> {
    if area == MINE_SHAFT.area && !shaft_arena(at) {
        return None;
    }
    let open = fields.active().and_then(|(b, _)| b.arena) == Some(MINE_SHAFT.area);
    ShaftPassage::ALL
        .into_iter()
        .find(|p| p.source_area() == area && p.inward() == open)
}

/// Louverance's path passages refused on foot: the Mine Shaft opens only
/// through the Rusty Lever, and its battlefield keeps the player until it is
/// won or lost. The Movalpolos walks are never refused.
pub fn shaft_passage_blocker(
    source: u64,
    destination: u64,
    fields: &crate::battlefield::Ledger<crate::mission_line::Promathia>,
) -> Option<&'static str> {
    let p = ShaftPassage::ALL
        .into_iter()
        .find(|p| p.source_scene() == source && p.destination_scene() == destination)?;
    if p.inward() {
        Some("Mine Shaft #2716 opens only through the Rusty Lever; examine it to enter.")
    } else if fields.active().and_then(|(b, _)| b.arena) == Some(MINE_SHAFT.area) {
        Some("The battlefield holds you until it is won or lost.")
    } else {
        None
    }
}

/// The Xarcabard end of Uleguerand Range (an 84-area catalog zone).
pub const XARCABARD_AREA: u16 = 112;
pub const XARCABARD_SCENE: u64 = crate::nation_mission::shadow_lord::XARCABARD;

/// Offline typed walking passages of Ulmia's path (27H2), both directions of
/// three links: Xarcabard ↔ Uleguerand Range (the retail approach from the
/// north), Uleguerand Range ↔ Bearclaw Pinnacle (retail drops through a
/// hole in the snow; here both ways are walked) and Attohwa Chasm ↔ Boneyard
/// Gully. Planes and arrival poses were chosen from collision-supported
/// samples of the baked landscapes, away from the zones' hostiles; they are
/// stand-ins, not decoded retail zone lines. None is sealed (retail has no
/// gate here).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UlmiaPassage {
    XarcabardToUleguerand,
    UleguerandToXarcabard,
    UleguerandToBearclaw,
    BearclawToUleguerand,
    AttohwaToBoneyard,
    BoneyardToAttohwa,
}
impl UlmiaPassage {
    pub const ALL: [Self; 6] = [
        Self::XarcabardToUleguerand,
        Self::UleguerandToXarcabard,
        Self::UleguerandToBearclaw,
        Self::BearclawToUleguerand,
        Self::AttohwaToBoneyard,
        Self::BoneyardToAttohwa,
    ];
    fn source(self) -> (u16, u64) {
        match self {
            Self::XarcabardToUleguerand => (XARCABARD_AREA, XARCABARD_SCENE),
            Self::UleguerandToXarcabard | Self::UleguerandToBearclaw => {
                (ULEGUERAND_RANGE.area, ULEGUERAND_RANGE.scene)
            }
            Self::BearclawToUleguerand => (BEARCLAW_PINNACLE.area, BEARCLAW_PINNACLE.scene),
            Self::AttohwaToBoneyard => (ATTOHWA_CHASM.area, ATTOHWA_CHASM.scene),
            Self::BoneyardToAttohwa => (BONEYARD_GULLY.area, BONEYARD_GULLY.scene),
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
            Self::XarcabardToUleguerand => Self::UleguerandToXarcabard,
            Self::UleguerandToXarcabard => Self::XarcabardToUleguerand,
            Self::UleguerandToBearclaw => Self::BearclawToUleguerand,
            Self::BearclawToUleguerand => Self::UleguerandToBearclaw,
            Self::AttohwaToBoneyard => Self::BoneyardToAttohwa,
            Self::BoneyardToAttohwa => Self::AttohwaToBoneyard,
        }
    }
    /// Passages touching `scene` at either end.
    pub fn touching(scene: u64) -> impl Iterator<Item = Self> {
        Self::ALL
            .into_iter()
            .filter(move |p| p.source_scene() == scene || p.destination_scene() == scene)
    }
    pub fn exit(self) -> Exit {
        let e = |axis, plane, outward, lateral, height, arrival, heading: f32| Exit {
            axis,
            plane,
            outward,
            lateral,
            height,
            arrival,
            heading,
            yaw: heading,
        };
        match self {
            // A west alcove of Xarcabard (floor y≈0), walking -Z. Arrival in
            // Uleguerand's east canyon facing west (-X).
            Self::XarcabardToUleguerand => e(
                Axis::Z,
                -18.,
                -1.,
                [576.5, 580.5],
                [-1.1, 1.1],
                Vec3::new(18., 176.1, -60.),
                -FRAC_PI_2,
            ),
            // Uleguerand's east canyon (floor y≈177.5), walking +X. Arrival
            // in the Xarcabard alcove facing north (+Z).
            Self::UleguerandToXarcabard => e(
                Axis::X,
                34.,
                1.,
                [-62.5, -58.5],
                [176.3, 178.7],
                Vec3::new(578.5, 1.2, -10.),
                0.,
            ),
            // The north edge of Uleguerand's valley (floor y≈176), walking
            // +Z (retail drops through a hole at J-9). Arrival in Bearclaw's
            // cavern corridor facing the Wind Pillar (+Z).
            Self::UleguerandToBearclaw => e(
                Axis::Z,
                84.,
                1.,
                [-80., -70.],
                [174.8, 177.2],
                Vec3::new(-220., 0., 452.),
                0.,
            ),
            // Bearclaw's cavern corridor (floor y≈0), walking -Z. Arrival on
            // Uleguerand's valley edge facing south (-Z).
            Self::BearclawToUleguerand => e(
                Axis::Z,
                437.,
                -1.,
                [-221.5, -218.5],
                [-1.2, 1.2],
                Vec3::new(-76., 175.8, 72.),
                PI,
            ),
            // Attohwa's south floor (y≈3.1), walking -Z. Arrival in the
            // Boneyard's centre gully facing east (+X).
            Self::AttohwaToBoneyard => e(
                Axis::Z,
                -58.,
                -1.,
                [-446., -438.],
                [2., 4.2],
                Vec3::new(-45., 0.24, -40.),
                FRAC_PI_2,
            ),
            // The Boneyard's west tunnel (floor y≈-3.5), walking -X. Arrival
            // on Attohwa's south floor facing north (+Z).
            Self::BoneyardToAttohwa => e(
                Axis::X,
                -76.,
                -1.,
                [-62., -57.],
                [-4.8, -2.2],
                Vec3::new(-442., 4., -40.),
                0.,
            ),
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

/// Offline typed walking passages of chapter 8 (27J), both directions of
/// three links: Sealion's Den ↔ Al'Taieu (retail: Sueleen in the Den and
/// the Auroral Updraft on the island; here the bow of the middle airship's
/// deck and Al'Taieu's south island), Al'Taieu ↔ the Grand Palace of
/// Hu'Xzoi (retail: the Crystalline Field; here the end of the causeway
/// toward the palace and the south end of the entry hall) and Hu'Xzoi ↔ The
/// Garden of Ru'Hmet (retail: the Gate of the Gods; here the north stair of
/// the hall and the south corridor of the central tower). Retail teleports
/// at all three; these are walking stand-ins, each way in sealed until the
/// step before it is complete ([`chapter_eight_passage_blocker`]). Planes
/// and arrivals were chosen from collision-supported samples of the baked
/// landscapes, away from hostiles; they are not decoded retail zone lines.
/// From 27N, with `cop-teleports.rules`, the same rows are host-only
/// teleports taken at their devices ([`chapter_eight_teleport_blocker`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChapterEightPassage {
    DenToAltaieu,
    AltaieuToDen,
    AltaieuToPalace,
    PalaceToAltaieu,
    PalaceToGarden,
    GardenToPalace,
}
impl ChapterEightPassage {
    pub const ALL: [Self; 6] = [
        Self::DenToAltaieu,
        Self::AltaieuToDen,
        Self::AltaieuToPalace,
        Self::PalaceToAltaieu,
        Self::PalaceToGarden,
        Self::GardenToPalace,
    ];
    fn source(self) -> Zone {
        match self {
            Self::DenToAltaieu => SEALIONS_DEN,
            Self::AltaieuToDen | Self::AltaieuToPalace => AL_TAIEU,
            Self::PalaceToAltaieu | Self::PalaceToGarden => GRAND_PALACE_OF_HU_XZOI,
            Self::GardenToPalace => GARDEN_OF_RU_HMET,
        }
    }
    pub fn source_area(self) -> u16 {
        self.source().area
    }
    pub fn source_scene(self) -> u64 {
        self.source().scene
    }
    pub fn destination_area(self) -> u16 {
        self.reverse().source_area()
    }
    pub fn destination_scene(self) -> u64 {
        self.reverse().source_scene()
    }
    pub fn reverse(self) -> Self {
        match self {
            Self::DenToAltaieu => Self::AltaieuToDen,
            Self::AltaieuToDen => Self::DenToAltaieu,
            Self::AltaieuToPalace => Self::PalaceToAltaieu,
            Self::PalaceToAltaieu => Self::AltaieuToPalace,
            Self::PalaceToGarden => Self::GardenToPalace,
            Self::GardenToPalace => Self::PalaceToGarden,
        }
    }
    /// The way in this direction leads (sealed until a step is complete).
    pub fn inward(self) -> bool {
        matches!(
            self,
            Self::DenToAltaieu | Self::AltaieuToPalace | Self::PalaceToGarden
        )
    }
    /// The client has a zone line of its own here, walked where the missions'
    /// beats are played (the way between Al'Taieu and the palace is also the
    /// Crystalline Field's).
    pub fn walked(self) -> bool {
        matches!(
            self,
            Self::PalaceToAltaieu | Self::PalaceToGarden | Self::GardenToPalace
        )
    }
    /// Passages touching `scene` at either end.
    pub fn touching(scene: u64) -> impl Iterator<Item = Self> {
        Self::ALL
            .into_iter()
            .filter(move |p| p.source_scene() == scene || p.destination_scene() == scene)
    }
    pub fn exit(self) -> Exit {
        let e = |axis, plane, outward, lateral, height, arrival, heading: f32| Exit {
            axis,
            plane,
            outward,
            lateral,
            height,
            arrival,
            heading,
            yaw: heading,
        };
        match self {
            // The bow platform of the Den's middle airship (floor y≈152.96),
            // walking +Z. Arrival on Al'Taieu's south island facing north
            // toward the causeway (+Z).
            Self::DenToAltaieu => e(
                Axis::Z,
                185.,
                1.,
                [-2., 2.],
                [152., 154.],
                Vec3::new(-20., 0., -572.),
                0.,
            )
            .camera_yaw(std::f32::consts::PI),
            // The south island's edge (floor y≈0), walking -Z. Arrival on
            // the bow platform facing south-south-east (re730: away from the
            // return plane and clear of the bow rail).
            Self::AltaieuToDen => e(
                Axis::Z,
                -592.,
                -1.,
                [-24., -16.],
                [-1., 1.],
                Vec3::new(0., 152.96, 182.),
                2.8797932,
            )
            .camera_yaw(-0.2617994),
            // The north end of the causeway (floor y≈10), walking +Z toward
            // the palace. Arrival at the south end of Hu'Xzoi's entry hall
            // facing north (+Z).
            Self::AltaieuToPalace => e(
                Axis::Z,
                -406.,
                1.,
                [-2., 2.],
                [9., 11.],
                Vec3::new(-20., -0.625, -380.),
                0.,
            ),
            // The hall's south corridor (floor y≈-0.625), walking -Z.
            // Arrival on the causeway facing south (-Z).
            Self::PalaceToAltaieu => e(
                Axis::Z,
                -396.,
                -1.,
                [-22., -18.],
                [-1.6, 0.4],
                Vec3::new(0., 10., -420.),
                PI,
            ),
            // The hall's north stair (floor y≈3.88), walking +Z. Arrival in
            // the south corridor of Ru'Hmet's central tower facing north.
            Self::PalaceToGarden => e(
                Axis::Z,
                -220.,
                1.,
                [-22., -18.],
                [2.9, 4.9],
                Vec3::new(-420., 0., 220.),
                0.,
            ),
            // That corridor's south end (floor y≈0), walking -Z. Arrival on
            // the north stair facing south (-Z).
            Self::GardenToPalace => e(
                Axis::Z,
                206.,
                -1.,
                [-422., -418.],
                [-1., 1.2],
                Vec3::new(-20., 3.88, -226.),
                PI,
            ),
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

/// Chapter 8 passages refused on foot (27J): the way from Sealion's Den to
/// Al'Taieu stays sealed until 7-5 The Warrior's Path is complete, the way
/// into the palace until 8-1 Garden of Antiquity is, and the way into
/// Ru'Hmet until 8-2 A Fate Decided is. The ways back are always open.
pub fn chapter_eight_passage_blocker(
    source: u64,
    destination: u64,
    completed: u8,
) -> Option<&'static str> {
    use crate::mission_line as ml;
    let p = ChapterEightPassage::ALL.into_iter().find(|p| {
        p.inward() && p.source_scene() == source && p.destination_scene() == destination
    })?;
    match p {
        ChapterEightPassage::DenToAltaieu => (completed <= ml::WARRIORS_PATH)
            .then_some("The airship's bow looks out over an empty sky. The way to Al'Taieu has not opened to you."),
        ChapterEightPassage::AltaieuToPalace => (completed <= ml::GARDEN_OF_ANTIQUITY)
            .then_some("The causeway ends before the palace. The Crystalline Field does not answer you yet."),
        _ => (completed <= ml::A_FATE_DECIDED)
            .then_some("The stair climbs to a sealed gate. The Gate of the Gods does not open to you yet."),
    }
}

/// With the chapter 8 teleports (27N, `cop-teleports.rules`) every chapter 8
/// passage is host-only, in both directions: the host takes it when its
/// device is examined (`cop_missions::TELEPORT_DEVICES`), and walking across
/// it is refused. Without them (`cop-working-r15`) this never refuses, and
/// [`chapter_eight_passage_blocker`] keeps the 27J walking gates.
///
/// `on_foot` ([`crate::authority::State::sea_on_foot`]): the client's own zone
/// lines into and out of the palace are walked, within the same gates.
pub fn chapter_eight_teleport_blocker(
    source: u64,
    destination: u64,
    teleports: bool,
    on_foot: bool,
) -> Option<&'static str> {
    if !teleports {
        return None;
    }
    let p = ChapterEightPassage::ALL
        .into_iter()
        .find(|p| p.source_scene() == source && p.destination_scene() == destination)?;
    if on_foot && (p.walked() || p == ChapterEightPassage::AltaieuToPalace) {
        return None;
    }
    Some(match p {
        ChapterEightPassage::DenToAltaieu => {
            "No path leads from the airship to Al'Taieu. Speak to Sueleen."
        }
        ChapterEightPassage::AltaieuToDen => {
            "The island ends in open sky. The Auroral Updraft carries travellers back to Sealion's Den."
        }
        ChapterEightPassage::AltaieuToPalace => {
            "The causeway ends before the palace. Examine the Crystalline Field to enter."
        }
        ChapterEightPassage::PalaceToAltaieu => {
            "The corridor is sealed. The Particle Gate carries travellers out to Al'Taieu."
        }
        ChapterEightPassage::PalaceToGarden => {
            "The stair climbs to a sealed gate. Examine the Gate of the Gods."
        }
        ChapterEightPassage::GardenToPalace => {
            "The corridor is sealed. The Particle Gate carries travellers back to the palace."
        }
    })
}

/// The teleport request for examining device `device` (`home`) of chapter 8
/// passage `p` (27N): one way to the passage's typed arrival point.
pub fn chapter_eight_teleport(
    p: ChapterEightPassage,
    device: u32,
    home: Vec3,
) -> crate::teleport::Request {
    crate::teleport::Request {
        scene: p.source_scene(),
        device,
        home,
        destination: p.destination_scene(),
        row: p.row(),
    }
}

/// Offline typed walking passages of Bibiki Bay (27L), both directions of
/// one link to an existing 84-area zone, the retail neighbour: Buburimu
/// Peninsula ↔ Bibiki Bay. The Buburimu end is the southward gully below its
/// south-western terrace; the Bibiki end is the dead end of the mainland's
/// north-western canyon trail, where the drawn rock gives way to open sky at
/// the zone edge. Always open (retail's zone line has no gate). The
/// Manaclipper (Bibiki's ferry to Purgonorgo Isle) is omitted: its ship zone
/// does not parse. Planes and arrivals were chosen from collision-supported
/// samples of the baked landscapes, away from hostiles and the other exits;
/// they are not decoded retail zone lines.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BibikiPassage {
    BuburimuToBibiki,
    BibikiToBuburimu,
}
impl BibikiPassage {
    pub const ALL: [Self; 2] = [Self::BuburimuToBibiki, Self::BibikiToBuburimu];
    pub fn source_area(self) -> u16 {
        match self {
            Self::BuburimuToBibiki => BUBURIMU_AREA,
            Self::BibikiToBuburimu => BIBIKI_BAY.area,
        }
    }
    pub fn source_scene(self) -> u64 {
        end(self.source_area()).1
    }
    pub fn destination_area(self) -> u16 {
        self.reverse().source_area()
    }
    pub fn destination_scene(self) -> u64 {
        self.reverse().source_scene()
    }
    pub fn reverse(self) -> Self {
        match self {
            Self::BuburimuToBibiki => Self::BibikiToBuburimu,
            Self::BibikiToBuburimu => Self::BuburimuToBibiki,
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
            // Buburimu's gully below the south-western terrace (floor
            // y≈4-5), walking -Z. Arrival on Bibiki's north-western canyon
            // trail facing south (-Z), away from its exit.
            Self::BuburimuToBibiki => Exit {
                axis: Axis::Z,
                plane: -262.,
                outward: -1.,
                lateral: [-411., -397.],
                height: [2.75, 5.75],
                arrival: Vec3::new(88., 45.1, 914.),
                heading: PI,
                yaw: PI,
            },
            // The trail's dead end (floor y≈44.5), walking +Z. Arrival on
            // the Buburimu terrace facing north (+Z), away from the gully.
            Self::BibikiToBuburimu => Exit {
                axis: Axis::Z,
                plane: 936.,
                outward: 1.,
                lateral: [93., 101.],
                height: [43.4, 46.],
                arrival: Vec3::new(-422., 7.4, -210.),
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

#[cfg(test)]
mod tests {
    use super::*;

    /// 27P: Omega and Ultima are the only bindings the rig survey changed.
    /// Every other Promathia hostile keeps its model; the table below, with
    /// Omega and Ultima read back as the 27I doll stand-in, is pinned.
    #[test]
    fn rig_survey_swaps_only_omega_and_ultima() {
        assert_eq!(OMEGA_MODEL, 0xc10545797f998107);
        assert_eq!(ULTIMA_MODEL, 0x8eeaf6acda4d4fff);
        assert_eq!(
            (FEARED_FOES[5].name, FEARED_FOES[5].model),
            ("Omega", OMEGA_MODEL)
        );
        assert_eq!(
            (FEARED_FOES[6].name, FEARED_FOES[6].model),
            ("Ultima", ULTIMA_MODEL)
        );
        let lists: [&[Hostile]; 43] = [
            &HOLLA_SPIRE_FOES[..],
            &DEM_SPIRE_FOES[..],
            &MEA_SPIRE_FOES[..],
            &LINN_FOES[..],
            &IVY_FOES[..],
            &LIOUMERE_FOES[..],
            &MAW_FOES[..],
            &SAVAGE_FOES[..],
            &LINN_WITH_OURYU[..],
            &MARISELLE_FOES[..],
            &DESIRES_FOES[..],
            &CENTURY_FOES[..],
            &FLAMES_FOES[..],
            &HEAD_WIND_FOES[..],
            &WARDER_FOES[..],
            &BOGGELMANN_FOES[..],
            &CRYPTONBERRY_FOES[..],
            &FEARED_FOES[..],
            &TENZEN_FOES[..],
            &MISAREAUX_LATE_FOES[..],
            &DEN_LATE_FOES[..],
            &RUAERN_WEST[..],
            &RUAERN_SOUTH[..],
            &RUAERN_EAST[..],
            &RUAERN_FOES[..],
            &IXGHRAH_FOES[..],
            &IXZDEI_FOES[..],
            &DALHAM_FOES[..],
            &PSOXJA_GARGOYLES[..],
            &NUNYUNUWI_FOES[..],
            &MISAREAUX_HOSTILES[..],
            &PHOMIUNA_HOSTILES[..],
            &CARPENTERS_HOSTILES[..],
            &ATTOHWA_HOSTILES[..],
            &PSOXJA_HOSTILES[..],
            &SACRARIUM_HOSTILES[..],
            &VAHZL_HOSTILES[..],
            &OLDTON_HOSTILES[..],
            &NEWTON_HOSTILES[..],
            &ULEGUERAND_HOSTILES[..],
            &AL_TAIEU_HOSTILES[..],
            &HU_XZOI_HOSTILES[..],
            &RU_HMET_HOSTILES[..],
        ];
        let mut table = std::collections::BTreeMap::new();
        for h in lists.iter().flat_map(|l| l.iter()) {
            assert_eq!(*table.entry(h.id).or_insert(h.model), h.model, "{}", h.name);
        }
        let swapped = [FEARED_FOES[5].id, FEARED_FOES[6].id];
        for (id, model) in &table {
            assert_eq!(
                swapped.contains(id),
                [OMEGA_MODEL, ULTIMA_MODEL].contains(model),
                "{id:#010x}"
            );
        }
        // Omega's and Ultima's 27I binding, then the whole table's digest.
        let mut bytes = Vec::new();
        for (id, model) in &table {
            let model = if swapped.contains(id) {
                crate::zilart_zones::DOLL_MODEL
            } else {
                *model
            };
            bytes.extend(id.to_le_bytes());
            bytes.extend(model.to_le_bytes());
        }
        assert_eq!(table.len(), PINNED_HOSTILES);
        assert_eq!(crate::area::fingerprint(&bytes), PINNED_DIGEST);
        // The stand-ins the survey kept.
        assert!(LINN_FOES
            .iter()
            .chain(&FEARED_FOES[..5])
            .all(|f| f.model == HUME_STANDIN));
        assert!(WARDER_FOES
            .iter()
            .chain(&IXZDEI_FOES)
            .all(|f| f.model == crate::zilart_zones::DOLL_MODEL));
        assert!(RUAERN_FOES.iter().all(|f| f.model == HUME_STANDIN));
    }
    const PINNED_HOSTILES: usize = 105;
    const PINNED_DIGEST: u64 = 0x62f1_b6db_6922_38ac;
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
    fn zones_follow_the_zilart_arenas_in_the_verified_registry() {
        let start = crate::landscapes::PROMATHIA_END
            - ZONES.len()
            - SPIRE_ZONES.len()
            - CHAPTER_TWO_ZONES.len()
            - CHAPTER_THREE_ZONES.len()
            - CHAPTER_FOUR_ZONES.len()
            - CHAPTER_FIVE_ZONES.len()
            - LOUVERANCE_ZONES.len()
            - ULMIA_ZONES.len()
            - CHAPTER_EIGHT_ZONES.len()
            - BIBIKI_ZONES.len()
            - PARADOX_ZONES.len();
        assert_eq!(
            crate::landscapes::VERIFIED[start - 1].area,
            crate::landscapes::RIVERNE_B01
        );
        for (i, z) in ZONES.into_iter().enumerate() {
            let v = crate::landscapes::VERIFIED[start + i];
            assert_eq!((z.area, z.scene), (v.area, v.scene), "{}", z.name);
            assert_eq!(zone(z.area), Some(z));
            assert_eq!(zone_by_scene(z.scene), Some(z));
            assert_eq!(crate::zilart_zones::zone(z.area), None);
            assert!(crate::landscapes::working_catalog()
                .iter()
                .all(|w| w.area != z.area));
            assert!(z.spawn.is_finite());
        }
        assert_eq!(
            ZONES.map(|z| (z.area, z.name, z.stem, z.entity_slot())),
            [
                (26, "Tavnazian Safehold", "safehold", 6746),
                (24, "Lufaise Meadows", "lufaise", 6744),
            ]
        );
        assert_ne!(ZONES[0].entity_source, ZONES[1].entity_source);
        // Valkurm Dunes is a field zone of the 84-area catalog.
        assert!(crate::landscapes::working_catalog()
            .iter()
            .any(|v| v.area == VALKURM_AREA && v.scene == VALKURM_SCENE));
        assert_eq!(zone(VALKURM_AREA), None);
    }

    #[test]
    fn population_is_spawn_only_on_its_own_landscape_and_table() {
        for z in ZONES {
            validate_population(&population(z)).unwrap();
            let b = population(z).binding();
            let actor = Actor {
                id: 0x01000000 | (u32::from(z.area) << 12) | 9,
                source_row: 9,
                name: "Despachiaire".into(),
                home: z.spawn + Vec3::X * 3.,
                radius: 0.3,
                height: 1.8,
                role: Role::Interactable,
            };
            assert!(validate_population(
                &Definition::new_with_spawn(b, vec![actor.clone()], z.spawn).unwrap()
            )
            .is_err());
            let mut hostile = actor;
            hostile.role = Role::Hostile;
            assert!(validate_population(
                &Definition::new_with_spawn(b, vec![hostile], z.spawn).unwrap()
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
            let mut slot = b;
            slot.entity_slot += 1;
            assert!(validate_population(
                &Definition::new_with_spawn(slot, vec![], z.spawn).unwrap()
            )
            .is_err());
        }
        // The two zones' bindings are not interchangeable.
        let mut swapped = population(LUFAISE_MEADOWS).binding();
        swapped.scene = TAVNAZIAN_SAFEHOLD.scene;
        assert!(validate_population(
            &Definition::new_with_spawn(swapped, vec![], LUFAISE_MEADOWS.spawn).unwrap()
        )
        .is_err());
        // A Zilart area is not a Promathia one.
        let riverne = crate::zilart_zones::RIVERNE_B01;
        let b = Binding {
            scene: riverne.scene,
            area_ordinal: riverne.area,
            entity_slot: riverne.entity_slot(),
            entity_source: riverne.entity_source,
            area_source: 1,
        };
        assert!(validate_population(
            &Definition::new_with_spawn(b, vec![], riverne.spawn).unwrap()
        )
        .is_err());
    }

    fn resident(r: crate::norg::Resident) -> Actor {
        Actor {
            id: r.id,
            source_row: r.row,
            name: r.name.into(),
            home: r.home,
            radius: 0.3,
            height: 1.8,
            role: Role::Interactable,
        }
    }

    #[test]
    fn the_safehold_admits_exactly_its_mission_residents() {
        let z = TAVNAZIAN_SAFEHOLD;
        let b = population(z).binding();
        let with = |actors: Vec<Actor>| Definition::new_with_spawn(b, actors, z.spawn).unwrap();
        let both = || SAFEHOLD_RESIDENTS.map(resident).to_vec();
        validate_population(&with(both())).unwrap();
        assert!(safehold_residents_placed(&with(both())));
        assert!(!safehold_residents_placed(&population(z)), "27A spawn-only");
        // Owned rows 9 and 8 of the Safehold table (slot 6746); distinct,
        // clear of the spawn and of the passage arrival.
        assert_eq!(
            SAFEHOLD_RESIDENTS.map(|r| (r.id, r.row)),
            [(0x0101a00a, 9), (0x0101a009, 8)]
        );
        for r in SAFEHOLD_RESIDENTS {
            assert!(r.home.distance(z.spawn) >= 3.);
            for p in Passage::touching(z.scene) {
                if p.destination_scene() == z.scene {
                    assert!(r.home.distance(p.exit().arrival) >= 12.);
                }
            }
        }
        assert!(
            SAFEHOLD_RESIDENTS[0]
                .home
                .distance(SAFEHOLD_RESIDENTS[1].home)
                >= 3.
        );
        // One missing, an extra, a moved, renamed or hostile resident refuse.
        assert!(validate_population(&with(both()[..1].to_vec())).is_err());
        let mut extra = both();
        extra.push(Actor {
            id: 0x0101a004,
            source_row: 3,
            name: "Prishe".into(),
            home: z.spawn + Vec3::new(0., 0., 3.),
            ..extra[0].clone()
        });
        assert!(validate_population(&with(extra)).is_err());
        for edit in [
            |a: &mut Actor| a.home.x += 1.,
            |a: &mut Actor| a.name = "Tenzen".into(),
            |a: &mut Actor| a.role = Role::Hostile,
        ] {
            let mut v = both();
            edit(&mut v[1]);
            assert!(validate_population(&with(v)).is_err());
        }
        // Lufaise stays spawn-only even with the Safehold's residents.
        let l = population(LUFAISE_MEADOWS).binding();
        assert!(validate_population(
            &Definition::new_with_spawn(l, both(), LUFAISE_MEADOWS.spawn).unwrap()
        )
        .is_err());
    }

    #[test]
    fn passages_link_lufaise_with_valkurm_and_the_safehold_both_ways() {
        for p in Passage::ALL {
            assert_eq!(p.reverse().reverse(), p);
            assert_ne!(p.reverse(), p);
            assert_eq!(p.source_scene(), p.reverse().destination_scene());
            assert!(p.arrival_clear_of_return(), "{p:?}");
            let e = p.exit();
            assert!(e.lateral[0] < e.lateral[1] && e.height[0] < e.height[1]);
            assert!(e.outward == 1. || e.outward == -1.);
            assert!(e.heading.abs() <= PI && e.yaw.abs() <= PI);
            // The arrival is on the same floor as the destination's return
            // exit (within 1.5 m of its height band), not another level.
            let back = p.reverse().exit();
            assert!(
                e.arrival.y > back.height[0] - 1.5 && e.arrival.y < back.height[1] + 1.5,
                "{p:?}"
            );
            let fields = p.row().split('\t').map(str::to_owned).collect::<Vec<_>>();
            assert_eq!(fields.len(), 14);
            assert_eq!(fields[0], format!("{:016x}", p.source_scene()));
            assert_eq!(fields[1], format!("{:016x}", p.destination_scene()));
        }
        assert_eq!(
            Passage::ALL.map(|p| (p.source_area(), p.destination_area())),
            [(103, 24), (24, 103), (24, 26), (26, 24)]
        );
        assert_eq!(Passage::touching(LUFAISE_MEADOWS.scene).count(), 4);
        assert_eq!(Passage::touching(TAVNAZIAN_SAFEHOLD.scene).count(), 2);
        assert_eq!(Passage::touching(VALKURM_SCENE).count(), 2);
        // Arrivals are clear of each zone's spawn and of each other, and no
        // two exits from one scene share a plane.
        for p in Passage::ALL {
            let destination = zone_by_scene(p.destination_scene());
            if let Some(z) = destination {
                assert!(z.spawn.distance(p.exit().arrival) >= 3., "{p:?}");
            }
            for q in Passage::ALL {
                if p != q && p.destination_scene() == q.destination_scene() {
                    assert!(p.exit().arrival.distance(q.exit().arrival) >= 3.);
                }
                if p != q && p.source_scene() == q.source_scene() {
                    let (e, f) = (p.exit(), q.exit());
                    assert!(e.axis != f.axis || e.plane != f.plane);
                }
            }
        }
        // None of these touch a Zilart zone.
        for z in crate::zilart_zones::ZONES
            .iter()
            .chain(&crate::zilart_zones::EXTENDED_ZONES)
            .chain(&crate::zilart_zones::LATER_ZONES)
            .chain(&crate::zilart_zones::ARENA_ZONES)
        {
            assert_eq!(Passage::touching(z.scene).count(), 0, "{}", z.name);
        }
    }

    fn spire(zone: Zone, actors: Vec<Actor>) -> Definition {
        let b = population(zone).binding();
        Definition::new_with_spawn(b, actors, zone.spawn).unwrap()
    }
    fn boss(h: &Hostile) -> Actor {
        Actor {
            id: h.id,
            source_row: h.row,
            name: h.name.into(),
            home: h.home,
            radius: 0.3,
            height: 1.8,
            role: Role::Hostile,
        }
    }

    #[test]
    fn the_spires_follow_lufaise_and_hold_exactly_their_bosses() {
        let start = crate::landscapes::PROMATHIA_END
            - SPIRE_ZONES.len()
            - CHAPTER_TWO_ZONES.len()
            - CHAPTER_THREE_ZONES.len()
            - CHAPTER_FOUR_ZONES.len()
            - CHAPTER_FIVE_ZONES.len()
            - LOUVERANCE_ZONES.len()
            - ULMIA_ZONES.len()
            - CHAPTER_EIGHT_ZONES.len()
            - BIBIKI_ZONES.len()
            - PARADOX_ZONES.len();
        for (i, z) in SPIRE_ZONES.into_iter().enumerate() {
            let v = crate::landscapes::VERIFIED[start + i];
            assert_eq!((z.area, z.scene), (v.area, v.scene), "{}", z.name);
            assert_eq!(zone(z.area), Some(z));
            assert_eq!(zone_by_scene(z.scene), Some(z));
            assert!(is_spire(z.area) && crate::zilart_zones::zone(z.area).is_none());
            // Each Spire is its Promyvion's next ordinal.
            assert_eq!(PROMYVIONS[i].area + 1, z.area);
            assert_eq!(crate::battlefield::PROMATHIA[i].arena, Some(z.area));
            let foes = battlefield_foes(z.area);
            assert_eq!(foes.len(), 1);
            let f = foes[0];
            assert_eq!(f.id >> 12, 0x01000 | u32::from(z.area), "{}", f.name);
            assert_eq!(f.row, 1, "first row of the owned per-arena triple");
            assert_eq!(f.model, EMPTY_MODEL);
            assert!(f.home.distance(z.spawn) >= 15.);
            let e = crate::enemies::builtin().unwrap().actor(f.id).unwrap();
            assert_eq!((e.reference.id, e.reference.revision), (f.enemy, 1));
            assert!(e.key.starts_with("cop.bf.spire.") && e.base_exp == 0 && e.gil == 0);
            assert_eq!(e.level, 70);
            // Exactly its boss: spawn-only, an extra actor, a moved or
            // renamed boss, or another Spire's boss are refused.
            validate_population(&spire(z, vec![boss(&f)])).unwrap();
            assert!(validate_population(&spire(z, vec![])).is_err());
            let mut moved = boss(&f);
            moved.home.x += 1.;
            assert!(validate_population(&spire(z, vec![moved])).is_err());
            let mut renamed = boss(&f);
            renamed.name = "Wanderer".into();
            assert!(validate_population(&spire(z, vec![renamed])).is_err());
            let mut extra = vec![boss(&f)];
            extra.push(Actor {
                id: f.id + 1,
                source_row: f.row + 1,
                ..boss(&f)
            });
            assert!(validate_population(&spire(z, extra)).is_err());
            let other = battlefield_foes(SPIRE_ZONES[(i + 1) % 3].area)[0];
            assert!(validate_population(&spire(z, vec![boss(&other)])).is_err());
        }
        assert_eq!(
            SPIRE_ZONES.map(|z| (z.area, z.name, z.entity_slot())),
            [
                (17, "Spire of Holla", 6737),
                (19, "Spire of Dem", 6739),
                (21, "Spire of Mea", 6741),
            ]
        );
        // All three or none.
        let full = SPIRE_ZONES
            .map(|z| spire(z, vec![boss(&battlefield_foes(z.area)[0])]))
            .to_vec();
        assert_eq!(validate_spires(&full), Ok(true));
        assert_eq!(validate_spires(&[]), Ok(false));
        assert!(validate_spires(&full[..2]).is_err());
        let mut twice = full.clone();
        twice.push(full[0].clone());
        assert!(validate_spires(&twice).is_err());
        let mut empty = full;
        empty[1] = spire(SPIRE_OF_DEM, vec![]);
        assert!(validate_spires(&empty).is_err());
    }

    #[test]
    fn spire_passages_link_each_promyvion_and_lead_on_to_lufaise() {
        assert_eq!(
            ArenaPassage::ALL.map(|p| (p.source_area(), p.destination_area())),
            [
                (16, 17),
                (17, 16),
                (18, 19),
                (19, 18),
                (20, 21),
                (21, 20),
                (17, 24),
                (19, 24),
                (21, 24)
            ]
        );
        for p in ArenaPassage::ALL {
            assert!(p.arrival_clear_of_exits(), "{p:?}");
            let e = p.exit();
            assert!(e.lateral[0] < e.lateral[1] && e.height[0] < e.height[1]);
            assert!(e.outward == 1. || e.outward == -1.);
            assert_eq!(p.arena(), SPIRE_ZONES[p.spire()].area);
            match p.reverse() {
                Some(r) => {
                    assert_eq!(r.reverse(), Some(p));
                    assert_eq!(r.source_scene(), p.destination_scene());
                    // Same floor as the destination's return exit.
                    let back = r.exit();
                    assert!(
                        e.arrival.y > back.height[0] - 1.5 && e.arrival.y < back.height[1] + 1.5,
                        "{p:?}"
                    );
                }
                None => {
                    assert!(p.to_lufaise());
                    assert_eq!(p.destination_scene(), LUFAISE_MEADOWS.scene);
                }
            }
            let fields = p.row().split('\t').map(str::to_owned).collect::<Vec<_>>();
            assert_eq!(fields.len(), 14);
            assert_eq!(fields[0], format!("{:016x}", p.source_scene()));
            // Arrivals are clear of spawns, of every other arrival in the same
            // zone, and of the Spire boss.
            if let Some(z) = zone_by_scene(p.destination_scene())
                .or_else(|| crate::zilart_zones::zone_by_scene(p.destination_scene()))
            {
                assert!(z.spawn.distance(e.arrival) >= 3., "{p:?}");
                for f in battlefield_foes(z.area) {
                    assert!(f.home.distance(e.arrival) >= 12., "{p:?}");
                }
            }
            for q in ArenaPassage::ALL {
                if p != q && p.destination_scene() == q.destination_scene() && !p.inward() {
                    assert!(p.exit().arrival.distance(q.exit().arrival) >= 3.);
                }
                if p != q && p.source_scene() == q.source_scene() {
                    let f = q.exit();
                    assert!(e.axis != f.axis || e.plane != f.plane, "{p:?} {q:?}");
                }
            }
            for q in Passage::ALL {
                if q.destination_scene() == p.destination_scene() {
                    assert!(q.exit().arrival.distance(e.arrival) >= 3.);
                }
            }
        }
        // Each Spire touches three rows, each Promyvion two, Lufaise three more.
        for z in SPIRE_ZONES {
            assert_eq!(ArenaPassage::touching(z.scene).count(), 3);
        }
        for z in PROMYVIONS {
            assert_eq!(ArenaPassage::touching(z.scene).count(), 2);
        }
        assert_eq!(ArenaPassage::touching(LUFAISE_MEADOWS.scene).count(), 3);
        assert_eq!(ArenaPassage::touching(TAVNAZIAN_SAFEHOLD.scene).count(), 0);
    }

    #[test]
    fn holla_admission_pose_requires_its_live_mothercrystal_and_keeps_legacy_edges() {
        use crate::{battlefield::Ledger, mission_line::Promathia};
        let mut fields = Ledger::<Promathia>::default();
        assert_eq!(
            ArenaPassage::HollaToSpire.admission_arrival(&fields, MOTHERCRYSTALS),
            None
        );
        assert!(fields.enter(0));
        for p in ArenaPassage::ALL {
            assert_eq!(
                p.admission_arrival(&fields, MOTHERCRYSTALS).is_some(),
                p == ArenaPassage::HollaToSpire
            );
        }
        for completed in [0, 1, 3, 4, u8::MAX] {
            assert_eq!(
                ArenaPassage::HollaToSpire.admission_arrival(&fields, completed),
                None
            );
        }
        let mut wrong = Ledger::<Promathia>::default();
        assert!(wrong.enter(1));
        assert_eq!(
            ArenaPassage::HollaToSpire.admission_arrival(&wrong, MOTHERCRYSTALS),
            None
        );
        assert_eq!(
            ArenaPassage::HollaToSpire.exit().arrival,
            SPIRE_ARRIVAL_SOUTH
        );
        assert_eq!(
            ArenaPassage::HollaToSpire.reverse(),
            Some(ArenaPassage::SpireToHolla)
        );
    }

    #[test]
    fn the_host_carries_the_player_in_out_and_on_to_lufaise() {
        use crate::battlefield::{Ledger, Outcome};
        let mut fields = Ledger::<crate::mission_line::Promathia>::default();
        let [holla, dem, _] = PROMYVIONS;
        let [h, d, m] = SPIRE_ZONES;
        // Nothing open: no transfer into a Spire; out of one, home.
        assert_eq!(battlefield_transfer(holla.area, &fields, 2), None);
        assert_eq!(
            battlefield_transfer(h.area, &fields, 2),
            Some(ArenaPassage::SpireToHolla)
        );
        // Holla open: in from its Promyvion only; held in the Spire.
        assert!(fields.enter(0));
        assert_eq!(
            battlefield_transfer(holla.area, &fields, 2),
            Some(ArenaPassage::HollaToSpire)
        );
        assert_eq!(battlefield_transfer(dem.area, &fields, 2), None);
        assert_eq!(battlefield_transfer(h.area, &fields, 2), None);
        assert_eq!(
            battlefield_transfer(d.area, &fields, 2),
            Some(ArenaPassage::SpireToDem),
            "a Spire whose fight is not open lets go"
        );
        // On foot: in refused, out held while open.
        let row = |p: ArenaPassage| (p.source_scene(), p.destination_scene());
        let (s, t) = row(ArenaPassage::HollaToSpire);
        assert!(arena_passage_blocker(s, t, &fields, 2).is_some());
        let (s, t) = row(ArenaPassage::SpireToHolla);
        assert!(arena_passage_blocker(s, t, &fields, 2).is_some());
        let (s, t) = row(ArenaPassage::HollaSpireToLufaise);
        assert!(arena_passage_blocker(s, t, &fields, 2).is_some());
        fields.resolve(Outcome::Won);
        let (s, t) = row(ArenaPassage::SpireToHolla);
        assert_eq!(arena_passage_blocker(s, t, &fields, 2), None);
        let (s, t) = row(ArenaPassage::HollaSpireToLufaise);
        assert!(arena_passage_blocker(s, t, &fields, 2).is_some());
        // Once 1-3 has completed, out of any Spire leads to Lufaise.
        for (z, p) in [
            (h, ArenaPassage::HollaSpireToLufaise),
            (d, ArenaPassage::DemSpireToLufaise),
            (m, ArenaPassage::MeaSpireToLufaise),
        ] {
            assert_eq!(battlefield_transfer(z.area, &fields, 3), Some(p));
            let (s, t) = row(p);
            assert_eq!(arena_passage_blocker(s, t, &fields, 3), None);
        }
        // Unrelated scenes are never blocked or transferred.
        assert_eq!(
            arena_passage_blocker(LUFAISE_MEADOWS.scene, VALKURM_SCENE, &fields, 2),
            None
        );
        assert_eq!(battlefield_transfer(LUFAISE_MEADOWS.area, &fields, 3), None);
    }

    /// Every exit leaving `scene` (all of this module's passage kinds).
    fn exits_from(scene: u64) -> Vec<Exit> {
        Passage::ALL
            .iter()
            .filter(|p| p.source_scene() == scene)
            .map(|p| p.exit())
            .chain(
                ArenaPassage::ALL
                    .iter()
                    .filter(|p| p.source_scene() == scene)
                    .map(|p| p.exit()),
            )
            .chain(
                CoastPassage::ALL
                    .iter()
                    .filter(|p| p.source_scene() == scene)
                    .map(|p| p.exit()),
            )
            .chain(
                LinnPassage::ALL
                    .iter()
                    .filter(|p| p.source_scene() == scene)
                    .map(|p| p.exit()),
            )
            .chain(
                ForkPassage::ALL
                    .iter()
                    .filter(|p| p.source_scene() == scene)
                    .map(|p| p.exit()),
            )
            .chain(
                MawPassage::ALL
                    .iter()
                    .filter(|p| p.source_scene() == scene)
                    .map(|p| p.exit()),
            )
            .chain(
                WorshipPassage::ALL
                    .iter()
                    .filter(|p| p.source_scene() == scene)
                    .map(|p| p.exit()),
            )
            .chain(
                SavagePassage::ALL
                    .iter()
                    .filter(|p| p.source_scene() == scene)
                    .map(|p| p.exit()),
            )
            .chain(
                VahzlPassage::ALL
                    .iter()
                    .filter(|p| p.source_scene() == scene)
                    .map(|p| p.exit()),
            )
            .chain(
                VahzlSpirePassage::ALL
                    .iter()
                    .filter(|p| p.source_scene() == scene)
                    .map(|p| p.exit()),
            )
            .chain(
                MovalpolosPassage::ALL
                    .iter()
                    .filter(|p| p.source_scene() == scene)
                    .map(|p| p.exit()),
            )
            .chain(
                ShaftPassage::ALL
                    .iter()
                    .filter(|p| p.source_scene() == scene)
                    .map(|p| p.exit()),
            )
            .chain(
                UlmiaPassage::ALL
                    .iter()
                    .filter(|p| p.source_scene() == scene)
                    .map(|p| p.exit()),
            )
            .chain(
                ChapterEightPassage::ALL
                    .iter()
                    .filter(|p| p.source_scene() == scene)
                    .map(|p| p.exit()),
            )
            .chain(
                BibikiPassage::ALL
                    .iter()
                    .filter(|p| p.source_scene() == scene)
                    .map(|p| p.exit()),
            )
            .collect()
    }
    /// The exact authored chapter 2 population of `zone`.
    fn chapter_two(zone: Zone) -> Vec<Actor> {
        let mut v = chapter_two_residents(zone.area)
            .map(resident)
            .collect::<Vec<_>>();
        v.extend(
            field_hostiles(zone.area)
                .iter()
                .chain(battlefield_foes(zone.area))
                .map(boss),
        );
        v
    }

    #[test]
    fn chapter_two_follows_the_spires_with_exact_populations() {
        let start = crate::landscapes::PROMATHIA_END
            - CHAPTER_TWO_ZONES.len()
            - CHAPTER_THREE_ZONES.len()
            - CHAPTER_FOUR_ZONES.len()
            - CHAPTER_FIVE_ZONES.len()
            - LOUVERANCE_ZONES.len()
            - ULMIA_ZONES.len()
            - CHAPTER_EIGHT_ZONES.len()
            - BIBIKI_ZONES.len()
            - PARADOX_ZONES.len();
        assert_eq!(
            crate::landscapes::VERIFIED[start - 1].area,
            SPIRE_OF_MEA.area
        );
        for (i, z) in CHAPTER_TWO_ZONES.into_iter().enumerate() {
            let v = crate::landscapes::VERIFIED[start + i];
            assert_eq!((z.area, z.scene), (v.area, v.scene), "{}", z.name);
            assert_eq!(zone(z.area), Some(z));
            assert_eq!(zone_by_scene(z.scene), Some(z));
            assert!(is_chapter_two(z.area) && !is_spire(z.area));
            assert!(crate::zilart_zones::zone(z.area).is_none());
            // Exactly its population; spawn-only, an extra or a moved actor
            // and a foreign hostile are refused.
            let full = chapter_two(z);
            assert!(!full.is_empty());
            validate_population(&spire(z, full.clone())).unwrap();
            assert!(
                validate_population(&spire(z, vec![])).is_err(),
                "{}",
                z.name
            );
            let mut extra = full.clone();
            extra.push(Actor {
                id: extra[0].id + 0x100,
                source_row: extra[0].source_row + 0x100,
                home: z.spawn,
                ..extra[0].clone()
            });
            assert!(validate_population(&spire(z, extra)).is_err());
            for edit in [
                |a: &mut Actor| a.home.x += 1.,
                |a: &mut Actor| a.name = "Wanderer".into(),
                |a: &mut Actor| {
                    a.role = match a.role {
                        Role::Hostile => Role::Interactable,
                        _ => Role::Hostile,
                    }
                },
            ] {
                let mut v = full.clone();
                edit(&mut v[0]);
                assert!(validate_population(&spire(z, v)).is_err(), "{}", z.name);
            }
            // Every hostile is bound to its authored cop-enemies.txt row.
            for h in field_hostiles(z.area)
                .iter()
                .chain(battlefield_foes(z.area))
            {
                assert_eq!(h.id >> 12, 0x01000 | u32::from(z.area), "{}", h.name);
                let e = crate::enemies::builtin().unwrap().actor(h.id).unwrap();
                assert_eq!(e.reference.id, h.enemy);
                assert!(e.key.starts_with("cop."), "{}", e.key);
                assert!(h.home.distance(z.spawn) >= 15., "{}", h.name);
                // Clear of every passage arrival into this zone.
                for p in CoastPassage::ALL {
                    if p.destination_scene() == z.scene {
                        assert!(p.exit().arrival.distance(h.home) >= 12., "{p:?}");
                    }
                }
            }
            for r in chapter_two_residents(z.area) {
                assert_eq!(r.id >> 12, 0x01000 | u32::from(z.area), "{}", r.name);
                assert!(r.home.distance(z.spawn) >= 3.);
                for h in field_hostiles(z.area) {
                    assert!(h.home.distance(r.home) >= 12., "{} {}", r.name, h.name);
                }
            }
        }
        assert_eq!(
            CHAPTER_TWO_ZONES.map(|z| (z.area, z.name, z.entity_slot())),
            [
                (25, "Misareaux Coast", 6745),
                (27, "Phomiuna Aqueducts", 6747),
                (30, "Riverne - Site #A01", 6750),
                (31, "Monarch Linn", 6751),
            ]
        );
        // Battlefield EXP/gil: none for the Mammets; the field rows pay.
        let enemies = crate::enemies::builtin().unwrap();
        for m in LINN_FOES {
            let e = enemies.actor(m.id).unwrap();
            assert!(e.base_exp == 0 && e.gil == 0 && m.model == HUME_STANDIN);
        }
        assert_eq!(LINN_FOES.map(|m| m.row), [1, 2, 3]);
        assert!(enemies.actor(MISAREAUX_HOSTILES[0].id).unwrap().base_exp > 0);
        // Monarch Linn holds no resident; the other three exactly one each.
        assert_eq!(
            CHAPTER_TWO_ZONES.map(|z| chapter_two_residents(z.area).count()),
            [1, 1, 1, 0]
        );
        // All four or none.
        let full = CHAPTER_TWO_ZONES.map(|z| spire(z, chapter_two(z))).to_vec();
        assert_eq!(validate_chapter_two(&full), Ok(true));
        assert_eq!(validate_chapter_two(&[]), Ok(false));
        assert!(validate_chapter_two(&full[..3]).is_err());
        let mut twice = full.clone();
        twice.push(full[3].clone());
        assert!(validate_chapter_two(&twice).is_err());
    }

    #[test]
    fn coast_passages_link_lufaise_misareaux_phomiuna_and_riverne_both_ways() {
        assert_eq!(
            CoastPassage::ALL.map(|p| (p.source_area(), p.destination_area())),
            [(24, 25), (25, 24), (25, 27), (27, 25), (25, 30), (30, 25)]
        );
        for p in CoastPassage::ALL {
            assert_eq!(p.reverse().reverse(), p);
            assert_eq!(p.source_scene(), p.reverse().destination_scene());
            let e = p.exit();
            assert!(e.lateral[0] < e.lateral[1] && e.height[0] < e.height[1]);
            assert!(e.outward == 1. || e.outward == -1.);
            // Same floor as the destination's return exit.
            let back = p.reverse().exit();
            assert!(
                e.arrival.y > back.height[0] - 1.5 && e.arrival.y < back.height[1] + 1.5,
                "{p:?}"
            );
            // Clear of every exit leaving the destination, of its spawn and
            // of every other arrival there.
            for x in exits_from(p.destination_scene()) {
                assert!(e.arrival_clear_of(x), "{p:?}");
            }
            let z = zone_by_scene(p.destination_scene()).unwrap();
            assert!(z.spawn.distance(e.arrival) >= 3.);
            let others = Passage::ALL
                .iter()
                .filter(|q| q.destination_scene() == z.scene)
                .map(|q| q.exit().arrival)
                .chain(
                    ArenaPassage::ALL
                        .iter()
                        .filter(|q| q.destination_scene() == z.scene)
                        .map(|q| q.exit().arrival),
                )
                .chain(
                    CoastPassage::ALL
                        .iter()
                        .filter(|q| **q != p && q.destination_scene() == z.scene)
                        .map(|q| q.exit().arrival),
                );
            for a in others {
                assert!(a.distance(e.arrival) >= 3., "{p:?}");
            }
            let fields = p.row().split('\t').map(str::to_owned).collect::<Vec<_>>();
            assert_eq!(fields.len(), 14);
            assert_eq!(fields[0], format!("{:016x}", p.source_scene()));
            assert_eq!(fields[1], format!("{:016x}", p.destination_scene()));
        }
        // No two exits from one scene share a plane; arrivals into Lufaise
        // from before 27D stay clear of its new southern exit.
        for z in ZONES.iter().chain(&SPIRE_ZONES).chain(&CHAPTER_TWO_ZONES) {
            let exits = exits_from(z.scene);
            for (i, e) in exits.iter().enumerate() {
                for f in &exits[..i] {
                    assert!(e.axis != f.axis || e.plane != f.plane, "{}", z.name);
                }
            }
        }
        for p in ArenaPassage::ALL
            .into_iter()
            .filter(|p| p.destination_scene() == LUFAISE_MEADOWS.scene)
        {
            assert!(p
                .exit()
                .arrival_clear_of(CoastPassage::LufaiseToMisareaux.exit()));
        }
        for p in Passage::ALL
            .into_iter()
            .filter(|p| p.destination_scene() == LUFAISE_MEADOWS.scene)
        {
            assert!(p
                .exit()
                .arrival_clear_of(CoastPassage::LufaiseToMisareaux.exit()));
        }
        assert_eq!(CoastPassage::touching(LUFAISE_MEADOWS.scene).count(), 2);
        assert_eq!(CoastPassage::touching(MISAREAUX_COAST.scene).count(), 6);
        assert_eq!(CoastPassage::touching(PHOMIUNA_AQUEDUCTS.scene).count(), 2);
        assert_eq!(CoastPassage::touching(RIVERNE_A01.scene).count(), 2);
        assert_eq!(CoastPassage::touching(MONARCH_LINN.scene).count(), 0);
        assert_eq!(CoastPassage::touching(TAVNAZIAN_SAFEHOLD.scene).count(), 0);
        // None touch a Zilart zone (Riverne B01 is not Riverne A01).
        for z in crate::zilart_zones::ZONES
            .iter()
            .chain(&crate::zilart_zones::EXTENDED_ZONES)
            .chain(&crate::zilart_zones::LATER_ZONES)
            .chain(&crate::zilart_zones::ARENA_ZONES)
        {
            assert_eq!(CoastPassage::touching(z.scene).count(), 0, "{}", z.name);
            assert_eq!(LinnPassage::touching(z.scene).count(), 0, "{}", z.name);
        }
    }

    #[test]
    fn the_host_carries_the_player_into_monarch_linn_and_back() {
        use crate::battlefield::{Ledger, Outcome};
        assert_eq!(
            LinnPassage::ALL.map(|p| (p.source_area(), p.destination_area())),
            [(30, 31), (31, 30)]
        );
        for p in LinnPassage::ALL {
            assert_eq!(p.reverse().reverse(), p);
            let e = p.exit();
            for x in exits_from(p.destination_scene()) {
                assert!(e.arrival_clear_of(x), "{p:?}");
            }
            let back = p.reverse().exit();
            assert!(e.arrival.y > back.height[0] - 1.5 && e.arrival.y < back.height[1] + 1.5);
        }
        // The arrival in the Linn faces the Mammets from at least 12 m.
        for m in LINN_FOES {
            assert!(m.home.distance(LinnPassage::RiverneToLinn.exit().arrival) >= 12.);
        }
        let mut fields = Ledger::<crate::mission_line::Promathia>::default();
        let row = |p: LinnPassage| (p.source_scene(), p.destination_scene());
        // Nothing open: nothing in; out of the Linn, home.
        assert_eq!(linn_transfer(RIVERNE_A01.area, &fields), None);
        assert_eq!(
            linn_transfer(MONARCH_LINN.area, &fields),
            Some(LinnPassage::LinnToRiverne)
        );
        let (s, t) = row(LinnPassage::RiverneToLinn);
        assert!(
            linn_passage_blocker(s, t, &fields).is_some(),
            "never on foot"
        );
        // A Spire open: still nothing in.
        assert!(fields.enter(0));
        assert_eq!(linn_transfer(RIVERNE_A01.area, &fields), None);
        fields.resolve(Outcome::Lost);
        // Ancient Vows open: in from Riverne A01, held in the Linn.
        assert!(fields.enter(3));
        assert_eq!(
            linn_transfer(RIVERNE_A01.area, &fields),
            Some(LinnPassage::RiverneToLinn)
        );
        assert_eq!(linn_transfer(MONARCH_LINN.area, &fields), None);
        let (s, t) = row(LinnPassage::LinnToRiverne);
        assert!(linn_passage_blocker(s, t, &fields).is_some());
        fields.resolve(Outcome::Won);
        assert_eq!(linn_passage_blocker(s, t, &fields), None);
        assert_eq!(
            linn_transfer(MONARCH_LINN.area, &fields),
            Some(LinnPassage::LinnToRiverne)
        );
        // Unrelated scenes and areas: nothing.
        assert_eq!(linn_transfer(MISAREAUX_COAST.area, &fields), None);
        let (s, t) = (
            CoastPassage::MisareauxToRiverne.source_scene(),
            CoastPassage::MisareauxToRiverne.destination_scene(),
        );
        assert_eq!(linn_passage_blocker(s, t, &fields), None);
        assert_eq!(arena_passage_blocker(s, t, &fields, 9), None);
        assert_eq!(battlefield_transfer(MONARCH_LINN.area, &fields, 9), None);
    }

    /// The exact authored chapter 3 population of `zone`.
    fn chapter_three(zone: Zone) -> Vec<Actor> {
        let mut v = chapter_three_residents(zone.area)
            .map(resident)
            .collect::<Vec<_>>();
        v.extend(
            field_hostiles(zone.area)
                .iter()
                .chain(battlefield_foes(zone.area))
                .map(boss),
        );
        v
    }

    #[test]
    fn chapter_three_follows_chapter_two_with_exact_populations() {
        let start = crate::landscapes::PROMATHIA_END
            - CHAPTER_THREE_ZONES.len()
            - CHAPTER_FOUR_ZONES.len()
            - CHAPTER_FIVE_ZONES.len()
            - LOUVERANCE_ZONES.len()
            - ULMIA_ZONES.len()
            - CHAPTER_EIGHT_ZONES.len()
            - BIBIKI_ZONES.len()
            - PARADOX_ZONES.len();
        assert_eq!(
            crate::landscapes::VERIFIED[start - 1].area,
            MONARCH_LINN.area
        );
        for (i, z) in CHAPTER_THREE_ZONES.into_iter().enumerate() {
            let v = crate::landscapes::VERIFIED[start + i];
            assert_eq!((z.area, z.scene), (v.area, v.scene), "{}", z.name);
            assert_eq!(zone(z.area), Some(z));
            assert_eq!(zone_by_scene(z.scene), Some(z));
            assert!(is_chapter_three(z.area) && !is_chapter_two(z.area) && !is_spire(z.area));
            assert!(crate::zilart_zones::zone(z.area).is_none());
            let full = chapter_three(z);
            assert!(!full.is_empty());
            validate_population(&spire(z, full.clone())).unwrap();
            assert!(
                validate_population(&spire(z, vec![])).is_err(),
                "{}",
                z.name
            );
            let mut extra = full.clone();
            extra.push(Actor {
                id: extra[0].id + 0x100,
                source_row: extra[0].source_row + 0x100,
                home: z.spawn,
                ..extra[0].clone()
            });
            assert!(validate_population(&spire(z, extra)).is_err());
            for edit in [
                |a: &mut Actor| a.home.x += 1.,
                |a: &mut Actor| a.name = "Wanderer".into(),
                |a: &mut Actor| {
                    a.role = match a.role {
                        Role::Hostile => Role::Interactable,
                        _ => Role::Hostile,
                    }
                },
            ] {
                let mut v = full.clone();
                edit(&mut v[0]);
                assert!(validate_population(&spire(z, v)).is_err(), "{}", z.name);
            }
            // A battlefield opponent missing from its zone is refused.
            if !battlefield_foes(z.area).is_empty() {
                let mut v = full.clone();
                v.pop();
                assert!(validate_population(&spire(z, v)).is_err(), "{}", z.name);
            }
            for h in field_hostiles(z.area)
                .iter()
                .chain(battlefield_foes(z.area))
            {
                assert_eq!(h.id >> 12, 0x01000 | u32::from(z.area), "{}", h.name);
                assert_eq!(h.row, h.id & 0xfff);
                let e = crate::enemies::builtin().unwrap().actor(h.id).unwrap();
                assert_eq!(e.reference.id, h.enemy);
                assert!(e.key.starts_with("cop."), "{}", e.key);
                assert!(h.home.distance(z.spawn) >= 15., "{}", h.name);
                for p in ForkPassage::ALL {
                    if p.destination_scene() == z.scene {
                        assert!(p.exit().arrival.distance(h.home) >= 12., "{p:?}");
                    }
                }
                for p in MawPassage::ALL {
                    if p.destination_scene() == z.scene {
                        assert!(p.exit().arrival.distance(h.home) >= 12., "{p:?}");
                    }
                }
            }
            for r in chapter_three_residents(z.area) {
                assert_eq!(r.id >> 12, 0x01000 | u32::from(z.area), "{}", r.name);
                assert!(r.home.distance(z.spawn) >= 3.);
                for h in field_hostiles(z.area)
                    .iter()
                    .chain(battlefield_foes(z.area))
                {
                    assert!(h.home.distance(r.home) >= 12., "{} {}", r.name, h.name);
                }
            }
            // Pso'Xja's hostiles never include its blocked Gargoyles.
            assert!(field_hostiles(z.area).iter().all(|h| h.name != "Gargoyle"));
        }
        assert_eq!(
            CHAPTER_THREE_ZONES.map(|z| (z.area, z.name, z.entity_slot())),
            [
                (2, "Carpenters' Landing", 6722),
                (7, "Attohwa Chasm", 6727),
                (9, "Pso'Xja", 6729),
                (10, "The Shrouded Maw", 6730),
            ]
        );
        // The battlefield opponents pay nothing; the field rows pay.
        let enemies = crate::enemies::builtin().unwrap();
        for f in IVY_FOES.iter().chain(&LIOUMERE_FOES).chain(&MAW_FOES) {
            let e = enemies.actor(f.id).unwrap();
            assert!(e.base_exp == 0 && e.gil == 0 && e.key.starts_with("cop.bf."));
        }
        assert_eq!(MAW_FOES[0].model, DIABOLOS_MODEL);
        assert_eq!(MAW_FOES[0].row, 1, "first row of the Maw's owned table");
        assert!(enemies.actor(PSOXJA_HOSTILES[0].id).unwrap().base_exp > 0);
        assert_eq!(
            CHAPTER_THREE_ZONES.map(|z| (
                chapter_three_residents(z.area).count(),
                field_hostiles(z.area).len(),
                battlefield_foes(z.area).len()
            )),
            [(1, 3, 1), (1, 3, 1), (0, 4, 0), (0, 0, 1)]
        );
        // All four or none.
        let full = CHAPTER_THREE_ZONES
            .map(|z| spire(z, chapter_three(z)))
            .to_vec();
        assert_eq!(validate_chapter_three(&full), Ok(true));
        assert_eq!(validate_chapter_three(&[]), Ok(false));
        for skip in 0..4 {
            let mut partial = full.clone();
            partial.remove(skip);
            assert!(validate_chapter_three(&partial).is_err(), "{skip}");
        }
        let mut twice = full.clone();
        twice.push(full[2].clone());
        assert!(validate_chapter_three(&twice).is_err());
    }

    #[test]
    fn fork_passages_link_jugner_buburimu_and_beaucedine_both_ways() {
        assert_eq!(
            ForkPassage::ALL.map(|p| (p.source_area(), p.destination_area())),
            [(104, 2), (2, 104), (118, 7), (7, 118), (111, 9), (9, 111)]
        );
        // The 84-area neighbours are in the working catalog with these scenes.
        for (area, scene) in [
            (JUGNER_AREA, JUGNER_SCENE),
            (BUBURIMU_AREA, BUBURIMU_SCENE),
            (BEAUCEDINE_AREA, BEAUCEDINE_SCENE),
            (TAHRONGI_AREA, TAHRONGI_SCENE),
        ] {
            assert!(crate::landscapes::working_catalog()
                .iter()
                .any(|w| w.area == area && w.scene == scene));
            assert_eq!(zone(area), None);
        }
        for p in ForkPassage::ALL {
            assert_eq!(p.reverse().reverse(), p);
            assert_eq!(p.source_scene(), p.reverse().destination_scene());
            assert_ne!(p.source_scene(), 0);
            let e = p.exit();
            assert!(e.lateral[0] < e.lateral[1] && e.height[0] < e.height[1]);
            assert!(e.outward == 1. || e.outward == -1.);
            let back = p.reverse().exit();
            assert!(
                e.arrival.y > back.height[0] - 1.5 && e.arrival.y < back.height[1] + 1.5,
                "{p:?}"
            );
            // Clear of the return exit, and (in a chapter 3 zone) of every
            // exit leaving it, its spawn and other arrivals.
            assert!(e.arrival_clear_of(back), "{p:?}");
            if let Some(z) = zone_by_scene(p.destination_scene()) {
                for x in exits_from(z.scene) {
                    assert!(e.arrival_clear_of(x), "{p:?}");
                }
                assert!(z.spawn.distance(e.arrival) >= 3.);
            }
            let fields = p.row().split('\t').map(str::to_owned).collect::<Vec<_>>();
            assert_eq!(fields.len(), 14);
            assert_eq!(fields[0], format!("{:016x}", p.source_scene()));
            assert_eq!(fields[1], format!("{:016x}", p.destination_scene()));
        }
        // No two exits from one chapter 3 scene share a plane.
        for z in CHAPTER_THREE_ZONES {
            let exits = exits_from(z.scene);
            for (i, e) in exits.iter().enumerate() {
                for f in &exits[..i] {
                    assert!(e.axis != f.axis || e.plane != f.plane, "{}", z.name);
                }
            }
        }
        for z in [CARPENTERS_LANDING, ATTOHWA_CHASM, PSOXJA] {
            assert_eq!(ForkPassage::touching(z.scene).count(), 2, "{}", z.name);
        }
        assert_eq!(ForkPassage::touching(SHROUDED_MAW.scene).count(), 0);
        // None touch a Zilart zone or an earlier Promathia zone.
        for z in crate::zilart_zones::ZONES
            .iter()
            .chain(&crate::zilart_zones::EXTENDED_ZONES)
            .chain(&crate::zilart_zones::LATER_ZONES)
            .chain(&crate::zilart_zones::ARENA_ZONES)
            .chain(&ZONES)
            .chain(&SPIRE_ZONES)
            .chain(&CHAPTER_TWO_ZONES)
        {
            assert_eq!(ForkPassage::touching(z.scene).count(), 0, "{}", z.name);
            assert_eq!(MawPassage::touching(z.scene).count(), 0, "{}", z.name);
        }
    }

    #[test]
    fn the_host_carries_the_player_into_the_shrouded_maw_and_back() {
        use crate::battlefield::{Ledger, Outcome};
        assert_eq!(
            MawPassage::ALL.map(|p| (p.source_area(), p.destination_area())),
            [(117, 10), (10, 117)]
        );
        for p in MawPassage::ALL {
            assert_eq!(p.reverse().reverse(), p);
            let e = p.exit();
            assert!(e.arrival_clear_of(p.reverse().exit()), "{p:?}");
            for x in exits_from(p.destination_scene()) {
                assert!(e.arrival_clear_of(x), "{p:?}");
            }
            let back = p.reverse().exit();
            assert!(e.arrival.y > back.height[0] - 1.5 && e.arrival.y < back.height[1] + 1.5);
        }
        // The arrival in the Maw is on the lower hall, 12 m or more from
        // Diabolos; the way back arrives beside the Tahrongi entrance.
        let arrival = MawPassage::TahrongiToMaw.exit().arrival;
        assert!(MAW_FOES[0].home.distance(arrival) >= 12.);
        assert_eq!(arrival.y, MAW_FOES[0].home.y);
        let mut fields = Ledger::<crate::mission_line::Promathia>::default();
        let row = |p: MawPassage| (p.source_scene(), p.destination_scene());
        assert_eq!(maw_transfer(TAHRONGI_AREA, &fields), None);
        assert_eq!(
            maw_transfer(SHROUDED_MAW.area, &fields),
            Some(MawPassage::MawToTahrongi)
        );
        let (s, t) = row(MawPassage::TahrongiToMaw);
        assert!(
            maw_passage_blocker(s, t, &fields).is_some(),
            "never on foot"
        );
        // Ancient Vows or a Road Forks fight open: nothing into the Maw.
        for other in [3, 4] {
            assert!(fields.enter(other));
            assert_eq!(maw_transfer(TAHRONGI_AREA, &fields), None);
            fields.resolve(Outcome::Lost);
        }
        // Darkness Named open: in from Tahrongi, held in the Maw.
        assert!(fields.enter(6));
        assert_eq!(
            maw_transfer(TAHRONGI_AREA, &fields),
            Some(MawPassage::TahrongiToMaw)
        );
        assert_eq!(maw_transfer(SHROUDED_MAW.area, &fields), None);
        let (s, t) = row(MawPassage::MawToTahrongi);
        assert!(maw_passage_blocker(s, t, &fields).is_some());
        // The Linn and the Spires never carry the player for it.
        assert_eq!(linn_transfer(RIVERNE_A01.area, &fields), None);
        assert_eq!(battlefield_transfer(PROMYVIONS[0].area, &fields, 12), None);
        fields.resolve(Outcome::Won);
        assert_eq!(maw_passage_blocker(s, t, &fields), None);
        assert_eq!(
            maw_transfer(SHROUDED_MAW.area, &fields),
            Some(MawPassage::MawToTahrongi)
        );
        // Unrelated scenes: nothing.
        let (s, t) = (
            ForkPassage::BeaucedineToPsoxja.source_scene(),
            ForkPassage::BeaucedineToPsoxja.destination_scene(),
        );
        assert_eq!(maw_passage_blocker(s, t, &fields), None);
        assert_eq!(linn_passage_blocker(s, t, &fields), None);
        assert_eq!(maw_transfer(PSOXJA.area, &fields), None);
    }

    /// The exact authored chapter 4 population of `zone`.
    fn chapter_four(zone: Zone) -> Vec<Actor> {
        let mut v = chapter_four_residents(zone.area)
            .map(resident)
            .collect::<Vec<_>>();
        v.extend(
            field_hostiles(zone.area)
                .iter()
                .chain(battlefield_foes(zone.area))
                .map(boss),
        );
        v
    }

    #[test]
    fn chapter_four_follows_chapter_three_with_exact_populations() {
        let start = crate::landscapes::PROMATHIA_END
            - CHAPTER_FOUR_ZONES.len()
            - CHAPTER_FIVE_ZONES.len()
            - LOUVERANCE_ZONES.len()
            - ULMIA_ZONES.len()
            - CHAPTER_EIGHT_ZONES.len()
            - BIBIKI_ZONES.len()
            - PARADOX_ZONES.len();
        assert_eq!(
            crate::landscapes::VERIFIED[start - 1].area,
            SHROUDED_MAW.area
        );
        for (i, z) in CHAPTER_FOUR_ZONES.into_iter().enumerate() {
            let v = crate::landscapes::VERIFIED[start + i];
            assert_eq!((z.area, z.scene), (v.area, v.scene), "{}", z.name);
            assert_eq!(zone(z.area), Some(z));
            assert_eq!(zone_by_scene(z.scene), Some(z));
            assert!(is_chapter_four(z.area) && !is_chapter_three(z.area));
            assert!(crate::zilart_zones::zone(z.area).is_none());
            let full = chapter_four(z);
            validate_population(&spire(z, full.clone())).unwrap();
            assert!(validate_population(&spire(z, vec![])).is_err());
            let mut extra = full.clone();
            extra.push(Actor {
                id: extra[0].id + 0x100,
                source_row: extra[0].source_row + 0x100,
                home: z.spawn,
                ..extra[0].clone()
            });
            assert!(validate_population(&spire(z, extra)).is_err());
            for edit in [
                |a: &mut Actor| a.home.x += 1.,
                |a: &mut Actor| a.name = "Wanderer".into(),
                |a: &mut Actor| a.role = Role::Hostile,
            ] {
                let mut v = full.clone();
                edit(&mut v[0]);
                assert!(validate_population(&spire(z, v)).is_err(), "{}", z.name);
            }
            for h in field_hostiles(z.area)
                .iter()
                .chain(battlefield_foes(z.area))
            {
                assert_eq!(h.id >> 12, 0x01000 | u32::from(z.area), "{}", h.name);
                assert_eq!(h.row, h.id & 0xfff);
                let e = crate::enemies::builtin().unwrap().actor(h.id).unwrap();
                assert_eq!(e.reference.id, h.enemy);
                assert!(e.key.starts_with("cop."), "{}", e.key);
                assert!(h.home.distance(z.spawn) >= 15., "{}", h.name);
                for p in WorshipPassage::ALL {
                    if p.destination_scene() == z.scene {
                        assert!(p.exit().arrival.distance(h.home) >= 12., "{p:?}");
                    }
                }
            }
            for r in chapter_four_residents(z.area) {
                assert_eq!(r.id >> 12, 0x01000 | u32::from(z.area), "{}", r.name);
                assert!(r.home.distance(z.spawn) >= 3.);
                for h in field_hostiles(z.area)
                    .iter()
                    .chain(battlefield_foes(z.area))
                {
                    assert!(h.home.distance(r.home) >= 12., "{} {}", r.name, h.name);
                }
            }
        }
        assert_eq!(
            CHAPTER_FOUR_ZONES.map(|z| (z.area, z.name, z.entity_slot())),
            [(28, "Sacrarium", 6748), (32, "Sealion's Den", 6752)]
        );
        assert_eq!(
            CHAPTER_FOUR_ZONES.map(|z| (
                chapter_four_residents(z.area).count(),
                field_hostiles(z.area).len(),
                battlefield_foes(z.area).len()
            )),
            [(1, 4, 3), (1, 0, 0)]
        );
        // The battlefield opponents pay nothing; the field rows pay.
        let enemies = crate::enemies::builtin().unwrap();
        for f in SAVAGE_FOES.iter().chain(&MARISELLE_FOES) {
            let e = enemies.actor(f.id).unwrap();
            assert!(e.base_exp == 0 && e.gil == 0 && e.key.starts_with("cop.bf."));
        }
        assert!(enemies.actor(SACRARIUM_HOSTILES[0].id).unwrap().base_exp > 0);
        assert_eq!(SAVAGE_FOES[0].model, DRAGON_MODEL);
        assert_eq!((SAVAGE_FOES[0].row, SAVAGE_FOES[0].name), (10, "Ouryu"));
        // Monarch Linn: the r5 shape (Mammets only) and the chapter 4 shape
        // (with Ouryu) are both admitted; Ouryu alone or misplaced is not.
        let linn = |foes: &[Hostile]| spire(MONARCH_LINN, foes.iter().map(boss).collect());
        validate_population(&linn(&LINN_FOES)).unwrap();
        validate_population(&linn(&LINN_WITH_OURYU)).unwrap();
        assert!(validate_population(&linn(&SAVAGE_FOES)).is_err());
        let mut moved = LINN_WITH_OURYU;
        moved[3].home.x += 1.;
        assert!(validate_population(&linn(&moved)).is_err());
        for m in LINN_FOES {
            assert!(m.home.distance(SAVAGE_FOES[0].home) >= 3.);
        }
        // Both zones and Ouryu, or none of them.
        let zones = CHAPTER_FOUR_ZONES
            .map(|z| spire(z, chapter_four(z)))
            .to_vec();
        let full = [zones.clone(), vec![linn(&LINN_WITH_OURYU)]].concat();
        assert_eq!(validate_chapter_four(&full), Ok(true));
        assert_eq!(validate_chapter_four(&[]), Ok(false));
        assert_eq!(validate_chapter_four(&[linn(&LINN_FOES)]), Ok(false));
        assert!(validate_chapter_four(&[linn(&LINN_WITH_OURYU)]).is_err());
        assert!(validate_chapter_four(&[zones.clone(), vec![linn(&LINN_FOES)]].concat()).is_err());
        for skip in 0..2 {
            let mut partial = full.clone();
            partial.remove(skip);
            assert!(validate_chapter_four(&partial).is_err(), "{skip}");
        }
        let mut twice = full.clone();
        twice.push(full[1].clone());
        assert!(validate_chapter_four(&twice).is_err());
    }

    #[test]
    fn worship_passages_link_misareaux_and_the_safehold_both_ways() {
        assert_eq!(
            WorshipPassage::ALL.map(|p| (p.source_area(), p.destination_area())),
            [(25, 28), (28, 25), (26, 32), (32, 26)]
        );
        for p in WorshipPassage::ALL {
            assert_eq!(p.reverse().reverse(), p);
            assert_eq!(p.source_scene(), p.reverse().destination_scene());
            let e = p.exit();
            assert!(e.lateral[0] < e.lateral[1] && e.height[0] < e.height[1]);
            assert!(e.outward == 1. || e.outward == -1.);
            let back = p.reverse().exit();
            assert!(
                e.arrival.y > back.height[0] - 1.5 && e.arrival.y < back.height[1] + 1.5,
                "{p:?}"
            );
            assert!(p.arrival_clear_of_return(), "{p:?}");
            for x in exits_from(p.destination_scene()) {
                assert!(e.arrival_clear_of(x), "{p:?}");
            }
            let z = zone_by_scene(p.destination_scene()).unwrap();
            assert!(z.spawn.distance(e.arrival) >= 3.);
            let fields = p.row().split('\t').map(str::to_owned).collect::<Vec<_>>();
            assert_eq!(fields.len(), 14);
            assert_eq!(fields[0], format!("{:016x}", p.source_scene()));
        }
        // No two exits from one scene share a plane.
        for z in [MISAREAUX_COAST, TAVNAZIAN_SAFEHOLD, MONARCH_LINN]
            .into_iter()
            .chain(CHAPTER_FOUR_ZONES)
        {
            let exits = exits_from(z.scene);
            for (i, e) in exits.iter().enumerate() {
                for f in &exits[..i] {
                    assert!(e.axis != f.axis || e.plane != f.plane, "{}", z.name);
                }
            }
        }
        for z in CHAPTER_FOUR_ZONES {
            assert_eq!(WorshipPassage::touching(z.scene).count(), 2, "{}", z.name);
            assert_eq!(SavagePassage::touching(z.scene).count(), 0, "{}", z.name);
        }
        // The Den's arrival and spawn are on the drawn deck, far above its
        // undrawn safety plane (y=136).
        let deck = [
            SEALIONS_DEN.spawn.y,
            WorshipPassage::SafeholdToDen.exit().arrival.y,
            chapter_four_residents(SEALIONS_DEN.area)
                .next()
                .unwrap()
                .home
                .y,
        ];
        assert!(deck.iter().all(|y| *y > 150.), "{deck:?}");
    }

    #[test]
    fn the_host_carries_the_player_into_monarch_linn_for_the_savage_and_back() {
        use crate::battlefield::{Ledger, Outcome};
        assert_eq!(
            SavagePassage::ALL.map(|p| (p.source_area(), p.destination_area())),
            [(25, 31), (31, 25)]
        );
        for p in SavagePassage::ALL {
            assert_eq!(p.reverse().reverse(), p);
            let e = p.exit();
            for x in exits_from(p.destination_scene()) {
                assert!(e.arrival_clear_of(x), "{p:?}");
            }
        }
        // The arrival in the Linn faces Ouryu from at least 12 m, away from
        // the Mammets.
        let arrival = SavagePassage::MisareauxToLinn.exit().arrival;
        for m in LINN_WITH_OURYU {
            assert!(m.home.distance(arrival) >= 12.);
        }
        let mut fields = Ledger::<crate::mission_line::Promathia>::default();
        let row = |p: SavagePassage| (p.source_scene(), p.destination_scene());
        // Nothing open before 4-2: nothing in, and out of the Linn the way
        // Ancient Vows leads.
        assert_eq!(savage_transfer(MISAREAUX_COAST.area, &fields, 13), None);
        assert_eq!(savage_transfer(MONARCH_LINN.area, &fields, 13), None);
        assert_eq!(
            linn_transfer(MONARCH_LINN.area, &fields),
            Some(LinnPassage::LinnToRiverne)
        );
        let (s, t) = row(SavagePassage::MisareauxToLinn);
        assert!(savage_passage_blocker(s, t, &fields).is_some());
        // Ancient Vows open: never through Misareaux.
        assert!(fields.enter(3));
        assert_eq!(savage_transfer(MISAREAUX_COAST.area, &fields, 7), None);
        fields.resolve(Outcome::Won);
        for i in 4..7 {
            assert!(fields.enter(i));
            fields.resolve(Outcome::Won);
        }
        // The Savage open: in from Misareaux only, held in the Linn by both
        // ways out.
        assert!(fields.enter(7));
        assert_eq!(
            savage_transfer(MISAREAUX_COAST.area, &fields, 14),
            Some(SavagePassage::MisareauxToLinn)
        );
        assert_eq!(linn_transfer(RIVERNE_A01.area, &fields), None);
        assert_eq!(savage_transfer(MONARCH_LINN.area, &fields, 14), None);
        assert_eq!(linn_transfer(MONARCH_LINN.area, &fields), None);
        let (s, t) = row(SavagePassage::LinnToMisareaux);
        assert!(savage_passage_blocker(s, t, &fields).is_some());
        let back = (
            LinnPassage::LinnToRiverne.source_scene(),
            LinnPassage::LinnToRiverne.destination_scene(),
        );
        assert!(linn_passage_blocker(back.0, back.1, &fields).is_some());
        // Lost or won: out to Misareaux.
        fields.resolve(Outcome::Lost);
        assert_eq!(savage_passage_blocker(s, t, &fields), None);
        assert_eq!(
            savage_transfer(MONARCH_LINN.area, &fields, 14),
            Some(SavagePassage::LinnToMisareaux)
        );
        assert!(fields.enter(7));
        fields.resolve(Outcome::Won);
        assert_eq!(
            savage_transfer(MONARCH_LINN.area, &fields, 15),
            Some(SavagePassage::LinnToMisareaux)
        );
        assert_eq!(savage_transfer(MISAREAUX_COAST.area, &fields, 15), None);
        // The Sacrarium's same-zone fight never carries anyone.
        assert!(fields.enter(8));
        assert_eq!(savage_transfer(SACRARIUM.area, &fields, 15), None);
        assert_eq!(savage_transfer(MISAREAUX_COAST.area, &fields, 15), None);
        // Unrelated scenes: nothing.
        let (s, t) = (
            WorshipPassage::MisareauxToSacrarium.source_scene(),
            WorshipPassage::MisareauxToSacrarium.destination_scene(),
        );
        assert_eq!(savage_passage_blocker(s, t, &fields), None);
        assert_eq!(linn_passage_blocker(s, t, &fields), None);
    }

    fn chapter_five(zone: Zone) -> Vec<Actor> {
        let mut v = chapter_five_residents(zone.area)
            .map(resident)
            .collect::<Vec<_>>();
        v.extend(
            field_hostiles(zone.area)
                .iter()
                .chain(battlefield_foes(zone.area))
                .map(boss),
        );
        v
    }

    #[test]
    fn chapter_five_follows_chapter_four_with_exact_populations() {
        let start = crate::landscapes::PROMATHIA_END
            - CHAPTER_FIVE_ZONES.len()
            - LOUVERANCE_ZONES.len()
            - ULMIA_ZONES.len()
            - CHAPTER_EIGHT_ZONES.len()
            - BIBIKI_ZONES.len()
            - PARADOX_ZONES.len();
        assert_eq!(
            crate::landscapes::VERIFIED[start - 1].area,
            SEALIONS_DEN.area
        );
        for (i, z) in CHAPTER_FIVE_ZONES.into_iter().enumerate() {
            let v = crate::landscapes::VERIFIED[start + i];
            assert_eq!((z.area, z.scene), (v.area, v.scene), "{}", z.name);
            assert_eq!(zone(z.area), Some(z));
            assert_eq!(zone_by_scene(z.scene), Some(z));
            assert!(is_chapter_five(z.area) && !is_chapter_four(z.area) && !is_spire(z.area));
            assert!(crate::zilart_zones::zone(z.area).is_none());
            let full = chapter_five(z);
            validate_population(&spire(z, full.clone())).unwrap();
            assert!(validate_population(&spire(z, vec![])).is_err());
            let mut missing = full.clone();
            missing.pop();
            assert!(validate_population(&spire(z, missing)).is_err());
            for edit in [
                |a: &mut Actor| a.home.x += 1.,
                |a: &mut Actor| a.name = "Craver".into(),
            ] {
                let mut v = full.clone();
                edit(&mut v[0]);
                assert!(validate_population(&spire(z, v)).is_err(), "{}", z.name);
            }
            for h in field_hostiles(z.area)
                .iter()
                .chain(battlefield_foes(z.area))
            {
                assert_eq!(h.id >> 12, 0x01000 | u32::from(z.area), "{}", h.name);
                assert_eq!(h.row, h.id & 0xfff);
                assert_eq!(h.model, EMPTY_MODEL, "the Empty cache");
                let e = crate::enemies::builtin().unwrap().actor(h.id).unwrap();
                assert_eq!(e.reference.id, h.enemy);
                assert!(e.key.starts_with("cop."), "{}", e.key);
                assert!(h.home.distance(z.spawn) >= 15., "{}", h.name);
                for p in VahzlPassage::ALL {
                    if p.destination_scene() == z.scene {
                        assert!(p.exit().arrival.distance(h.home) >= 12., "{p:?}");
                    }
                }
                for p in VahzlSpirePassage::ALL {
                    if p.destination_scene() == z.scene {
                        assert!(p.exit().arrival.distance(h.home) >= 12., "{p:?}");
                    }
                }
            }
            for r in chapter_five_residents(z.area) {
                assert_eq!(r.id >> 12, 0x01000 | u32::from(z.area), "{}", r.name);
                assert!(r.home.distance(z.spawn) >= 3.);
                for h in field_hostiles(z.area) {
                    assert!(h.home.distance(r.home) >= 12., "{} {}", r.name, h.name);
                }
            }
        }
        assert_eq!(
            CHAPTER_FIVE_ZONES.map(|z| (z.area, z.name, z.entity_slot())),
            [
                (22, "Promyvion - Vahzl", 6742),
                (23, "Spire of Vahzl", 6743)
            ]
        );
        assert_eq!(
            CHAPTER_FIVE_ZONES.map(|z| (
                chapter_five_residents(z.area).count(),
                field_hostiles(z.area).len(),
                battlefield_foes(z.area).len()
            )),
            [(1, 3, 0), (0, 0, 3)]
        );
        // The Desires of Emptiness foes are the Spire's first per-arena set,
        // in their fighting order, apart on the dais; they pay nothing.
        assert_eq!(
            DESIRES_FOES.map(|f| (f.row, f.name)),
            [(2, "Procreator"), (7, "Cumulator"), (1, "Agonizer")]
        );
        let enemies = crate::enemies::builtin().unwrap();
        for (i, f) in DESIRES_FOES.iter().enumerate() {
            let e = enemies.actor(f.id).unwrap();
            assert!(e.base_exp == 0 && e.gil == 0 && e.key.starts_with("cop.bf."));
            for o in &DESIRES_FOES[..i] {
                assert!(o.home.distance(f.home) >= 3.);
            }
        }
        for h in VAHZL_HOSTILES {
            let e = enemies.actor(h.id).unwrap();
            assert!(e.base_exp > 0 && e.gil > 0, "{}", h.name);
        }
        // Both zones, or neither.
        let full = CHAPTER_FIVE_ZONES
            .map(|z| spire(z, chapter_five(z)))
            .to_vec();
        assert_eq!(validate_chapter_five(&full), Ok(true));
        assert_eq!(validate_chapter_five(&[]), Ok(false));
        for skip in 0..2 {
            let mut partial = full.clone();
            partial.remove(skip);
            assert!(validate_chapter_five(&partial).is_err(), "{skip}");
        }
        let mut twice = full.clone();
        twice.push(full[1].clone());
        assert!(validate_chapter_five(&twice).is_err());
        // A Spire of Vahzl without its foes, or a Promyvion without its Memory
        // Flux, is refused.
        assert!(validate_chapter_five(&[full[0].clone(), spire(SPIRE_OF_VAHZL, vec![])]).is_err());
    }

    #[test]
    fn vahzl_passages_link_psoxja_and_the_spire() {
        assert_eq!(
            VahzlPassage::ALL.map(|p| (p.source_area(), p.destination_area())),
            [(9, 22), (22, 9)]
        );
        assert_eq!(
            VahzlSpirePassage::ALL.map(|p| (p.source_area(), p.destination_area())),
            [(22, 23), (23, 22)]
        );
        for p in VahzlPassage::ALL {
            assert_eq!(p.reverse().reverse(), p);
            assert_eq!(p.source_scene(), p.reverse().destination_scene());
            let e = p.exit();
            assert!(e.lateral[0] < e.lateral[1] && e.height[0] < e.height[1]);
            let back = p.reverse().exit();
            assert!(
                e.arrival.y > back.height[0] - 1.5 && e.arrival.y < back.height[1] + 1.5,
                "{p:?}"
            );
            assert!(p.arrival_clear_of_return(), "{p:?}");
            let fields = p.row().split('\t').map(str::to_owned).collect::<Vec<_>>();
            assert_eq!(fields.len(), 14);
            assert_eq!(fields[0], format!("{:016x}", p.source_scene()));
        }
        for p in VahzlPassage::ALL
            .map(|p| (p.exit(), p.destination_scene()))
            .into_iter()
            .chain(VahzlSpirePassage::ALL.map(|p| (p.exit(), p.destination_scene())))
        {
            for x in exits_from(p.1) {
                assert!(p.0.arrival_clear_of(x), "{:?}", p.0);
            }
            let z = zone_by_scene(p.1).unwrap();
            assert!(z.spawn.distance(p.0.arrival) >= 3.);
        }
        for p in VahzlSpirePassage::ALL {
            assert_eq!(p.reverse().reverse(), p);
        }
        // No two exits from one scene share a plane.
        for z in [PSOXJA].into_iter().chain(CHAPTER_FIVE_ZONES) {
            let exits = exits_from(z.scene);
            for (i, e) in exits.iter().enumerate() {
                for f in &exits[..i] {
                    assert!(e.axis != f.axis || e.plane != f.plane, "{}", z.name);
                }
            }
        }
        assert_eq!(VahzlPassage::touching(PSOXJA.scene).count(), 2);
        assert_eq!(VahzlSpirePassage::touching(PSOXJA.scene).count(), 0);
        // The Spire arrival faces the dais from at least 12 m.
        let arrival = VahzlSpirePassage::VahzlToSpire.exit().arrival;
        for f in DESIRES_FOES {
            assert!(f.home.distance(arrival) >= 12.);
        }
    }

    #[test]
    fn the_host_carries_the_player_into_the_spire_of_vahzl_and_back() {
        use crate::battlefield::{Ledger, Outcome};
        let mut fields = Ledger::<crate::mission_line::Promathia>::default();
        let row = |p: VahzlSpirePassage| (p.source_scene(), p.destination_scene());
        let walk = (
            VahzlPassage::PsoxjaToVahzl.source_scene(),
            VahzlPassage::PsoxjaToVahzl.destination_scene(),
        );
        // Before 5-1 the Stone Door's way is sealed; after it, open. The way
        // back to Pso'Xja is never sealed.
        for done in [0, 13, ENDURING_TUMULT] {
            assert!(vahzl_passage_blocker(walk.0, walk.1, &fields, done).is_some());
        }
        assert_eq!(
            vahzl_passage_blocker(walk.0, walk.1, &fields, DESIRES_OF_EMPTINESS),
            None
        );
        let out = (
            VahzlPassage::VahzlToPsoxja.source_scene(),
            VahzlPassage::VahzlToPsoxja.destination_scene(),
        );
        assert_eq!(vahzl_passage_blocker(out.0, out.1, &fields, 0), None);
        // Nothing open: nothing in; out of the Spire, back to the Memory Flux.
        assert_eq!(vahzl_transfer(PROMYVION_VAHZL.area, &fields), None);
        assert_eq!(
            vahzl_transfer(SPIRE_OF_VAHZL.area, &fields),
            Some(VahzlSpirePassage::SpireToVahzl)
        );
        assert_eq!(vahzl_transfer(PSOXJA.area, &fields), None);
        let (s, t) = row(VahzlSpirePassage::VahzlToSpire);
        assert!(vahzl_passage_blocker(s, t, &fields, 18).is_some());
        // Another battlefield open (a Spire of 1-3): never into Vahzl.
        assert!(fields.enter(0));
        assert_eq!(vahzl_transfer(PROMYVION_VAHZL.area, &fields), None);
        fields.resolve(Outcome::Won);
        for i in 1..9 {
            assert!(fields.enter(i));
            fields.resolve(Outcome::Won);
        }
        // Desires of Emptiness open: in from the Promyvion, held in the Spire.
        assert!(fields.enter(9));
        assert_eq!(
            vahzl_transfer(PROMYVION_VAHZL.area, &fields),
            Some(VahzlSpirePassage::VahzlToSpire)
        );
        assert_eq!(vahzl_transfer(SPIRE_OF_VAHZL.area, &fields), None);
        let (s, t) = row(VahzlSpirePassage::SpireToVahzl);
        assert!(vahzl_passage_blocker(s, t, &fields, 18).is_some());
        // Lost or won: back out to the Memory Flux.
        fields.resolve(Outcome::Lost);
        assert_eq!(vahzl_passage_blocker(s, t, &fields, 18), None);
        assert_eq!(
            vahzl_transfer(SPIRE_OF_VAHZL.area, &fields),
            Some(VahzlSpirePassage::SpireToVahzl)
        );
        assert!(fields.enter(9));
        fields.resolve(Outcome::Won);
        assert_eq!(
            vahzl_transfer(SPIRE_OF_VAHZL.area, &fields),
            Some(VahzlSpirePassage::SpireToVahzl)
        );
        assert_eq!(vahzl_transfer(PROMYVION_VAHZL.area, &fields), None);
        // Unrelated scenes: nothing.
        let (s, t) = (
            WorshipPassage::MisareauxToSacrarium.source_scene(),
            WorshipPassage::MisareauxToSacrarium.destination_scene(),
        );
        assert_eq!(vahzl_passage_blocker(s, t, &fields, 0), None);
    }

    fn louverance(zone: Zone) -> Vec<Actor> {
        let mut v = louverance_residents(zone.area)
            .map(resident)
            .collect::<Vec<_>>();
        v.extend(
            field_hostiles(zone.area)
                .iter()
                .chain(battlefield_foes(zone.area))
                .map(boss),
        );
        v
    }

    #[test]
    fn louverance_follows_chapter_five_with_exact_populations() {
        let start = crate::landscapes::PROMATHIA_END
            - LOUVERANCE_ZONES.len()
            - ULMIA_ZONES.len()
            - CHAPTER_EIGHT_ZONES.len()
            - BIBIKI_ZONES.len()
            - PARADOX_ZONES.len();
        assert_eq!(
            crate::landscapes::VERIFIED[start - 1].area,
            SPIRE_OF_VAHZL.area
        );
        for (i, z) in LOUVERANCE_ZONES.into_iter().enumerate() {
            let v = crate::landscapes::VERIFIED[start + i];
            assert_eq!((z.area, z.scene), (v.area, v.scene), "{}", z.name);
            assert_eq!(zone(z.area), Some(z));
            assert_eq!(zone_by_scene(z.scene), Some(z));
            assert!(is_louverance(z.area) && !is_chapter_five(z.area));
            assert!(crate::zilart_zones::zone(z.area).is_none());
            let full = louverance(z);
            validate_population(&spire(z, full.clone())).unwrap();
            assert!(validate_population(&spire(z, vec![])).is_err());
            let mut missing = full.clone();
            missing.pop();
            assert!(validate_population(&spire(z, missing)).is_err());
            for edit in [
                |a: &mut Actor| a.home.x += 1.,
                |a: &mut Actor| a.name = "Rakorok".into(),
            ] {
                let mut v = full.clone();
                edit(&mut v[0]);
                assert!(validate_population(&spire(z, v)).is_err(), "{}", z.name);
            }
            for h in field_hostiles(z.area)
                .iter()
                .chain(battlefield_foes(z.area))
            {
                assert_eq!(h.id >> 12, 0x01000 | u32::from(z.area), "{}", h.name);
                assert_eq!(h.row, h.id & 0xfff);
                let e = crate::enemies::builtin().unwrap().actor(h.id).unwrap();
                assert_eq!(e.reference.id, h.enemy);
                assert!(e.key.starts_with("cop."), "{}", e.key);
                assert!(h.home.distance(z.spawn) >= 15., "{}", h.name);
                for p in MovalpolosPassage::ALL {
                    if p.destination_scene() == z.scene {
                        assert!(p.exit().arrival.distance(h.home) >= 12., "{p:?}");
                    }
                }
                for p in ShaftPassage::ALL {
                    if p.destination_scene() == z.scene {
                        assert!(p.exit().arrival.distance(h.home) >= 12., "{p:?}");
                    }
                }
            }
            for r in louverance_residents(z.area) {
                assert_eq!(r.id >> 12, 0x01000 | u32::from(z.area), "{}", r.name);
                assert!(r.home.distance(z.spawn) >= 3.);
                for h in field_hostiles(z.area) {
                    assert!(h.home.distance(r.home) >= 12., "{} {}", r.name, h.name);
                }
            }
        }
        assert_eq!(
            LOUVERANCE_ZONES.map(|z| (z.area, z.name, z.entity_slot())),
            [
                (11, "Oldton Movalpolos", 6731),
                (12, "Newton Movalpolos", 6732),
                (13, "Mine Shaft #2716", 6733)
            ]
        );
        assert_eq!(
            LOUVERANCE_ZONES.map(|z| (
                louverance_residents(z.area).count(),
                field_hostiles(z.area).len(),
                battlefield_foes(z.area).len()
            )),
            [(2, 3, 0), (1, 3, 0), (0, 0, 5)]
        );
        // The A Century of Hardship foes are the Mine Shaft's first per-arena
        // set, apart on the platform; they pay nothing. The moblins stand on
        // the moblin rig, Bugbby on the Hume stand-in.
        assert_eq!(
            CENTURY_FOES.map(|f| (f.row, f.name)),
            [
                (1, "Movamuq"),
                (2, "Chekochuk"),
                (3, "Trikotrak"),
                (4, "Swipostik"),
                (5, "Bugbby")
            ]
        );
        assert_eq!(
            CENTURY_FOES.map(|f| f.model == MOBLIN_MODEL),
            [true, true, true, true, false]
        );
        assert_eq!(CENTURY_FOES[4].model, HUME_STANDIN);
        let enemies = crate::enemies::builtin().unwrap();
        for (i, f) in CENTURY_FOES.iter().enumerate() {
            let e = enemies.actor(f.id).unwrap();
            assert!(e.base_exp == 0 && e.gil == 0 && e.key.starts_with("cop.bf."));
            for o in &CENTURY_FOES[..i] {
                assert!(o.home.distance(f.home) >= 3.);
            }
        }
        for h in OLDTON_HOSTILES.iter().chain(&NEWTON_HOSTILES) {
            let e = enemies.actor(h.id).unwrap();
            assert!(e.base_exp > 0 && e.gil > 0, "{}", h.name);
        }
        // All three zones, or none.
        let full = LOUVERANCE_ZONES.map(|z| spire(z, louverance(z))).to_vec();
        assert_eq!(validate_louverance(&full), Ok(true));
        assert_eq!(validate_louverance(&[]), Ok(false));
        for skip in 0..3 {
            let mut partial = full.clone();
            partial.remove(skip);
            assert!(validate_louverance(&partial).is_err(), "{skip}");
        }
        let mut twice = full.clone();
        twice.push(full[2].clone());
        assert!(validate_louverance(&twice).is_err());
        // A Mine Shaft without its foes, or an Oldton without the Rusty
        // Lever, is refused.
        assert!(validate_louverance(&[
            full[0].clone(),
            full[1].clone(),
            spire(MINE_SHAFT, vec![])
        ])
        .is_err());
        let mut no_lever = louverance(OLDTON_MOVALPOLOS);
        no_lever.remove(1);
        assert!(validate_louverance(&[
            spire(OLDTON_MOVALPOLOS, no_lever),
            full[1].clone(),
            full[2].clone()
        ])
        .is_err());
    }

    #[test]
    fn movalpolos_passages_link_konschtat_oldton_newton_and_the_shaft() {
        assert_eq!(
            MovalpolosPassage::ALL.map(|p| (p.source_area(), p.destination_area())),
            [(108, 11), (11, 108), (11, 12), (12, 11)]
        );
        assert_eq!(
            ShaftPassage::ALL.map(|p| (p.source_area(), p.destination_area())),
            [(11, 13), (13, 11)]
        );
        for p in MovalpolosPassage::ALL {
            assert_eq!(p.reverse().reverse(), p);
            assert_eq!(p.source_scene(), p.reverse().destination_scene());
            let e = p.exit();
            assert!(e.lateral[0] < e.lateral[1] && e.height[0] < e.height[1]);
            assert!(p.arrival_clear_of_return(), "{p:?}");
            let fields = p.row().split('\t').map(str::to_owned).collect::<Vec<_>>();
            assert_eq!(fields.len(), 14);
            assert_eq!(fields[0], format!("{:016x}", p.source_scene()));
            if let Some(z) = zone_by_scene(p.destination_scene()) {
                assert!(z.spawn.distance(e.arrival) >= 3., "{p:?}");
            }
        }
        // No two exits from one scene share a plane.
        for z in LOUVERANCE_ZONES {
            let exits = exits_from(z.scene);
            for (i, e) in exits.iter().enumerate() {
                for f in &exits[..i] {
                    assert!(e.axis != f.axis || e.plane != f.plane, "{}", z.name);
                }
            }
        }
        assert_eq!(MovalpolosPassage::touching(KONSCHTAT_SCENE).count(), 2);
        assert_eq!(
            MovalpolosPassage::touching(OLDTON_MOVALPOLOS.scene).count(),
            4
        );
        assert_eq!(ShaftPassage::touching(NEWTON_MOVALPOLOS.scene).count(), 0);
        // The shaft arrival faces the platform from at least 12 m.
        let arrival = ShaftPassage::OldtonToShaft.exit().arrival;
        for f in CENTURY_FOES {
            assert!(f.home.distance(arrival) >= 12.);
        }
    }

    /// The Shaft Entrance (5-3 Three Paths, and a later mission) stands in the
    /// shaft's corridor: whoever comes in from Newton Movalpolos stays there.
    #[test]
    fn the_mine_shaft_s_corridors_are_not_its_arenas() {
        let fields = crate::battlefield::Ledger::<crate::mission_line::Promathia>::default();
        let shaft = MINE_SHAFT.area;
        for b in crate::story_beats::beats()
            .iter()
            .filter(|b| b.zone == shaft)
        {
            assert_eq!(shaft_transfer(shaft, b.at, &fields), None, "{b:?}");
        }
        for at in [[-116.6, 120., -620.], [-155.3, -180., 500.]] {
            assert_eq!(shaft_transfer(shaft, at.into(), &fields), None);
        }
        let arrival = ShaftPassage::OldtonToShaft.exit().arrival;
        for at in [arrival, glam::Vec3::new(-460., -122., 20.)] {
            assert_eq!(
                shaft_transfer(shaft, at, &fields),
                Some(ShaftPassage::ShaftToOldton)
            );
        }
    }

    #[test]
    fn the_host_carries_the_player_into_the_mine_shaft_and_back() {
        use crate::battlefield::{Ledger, Outcome};
        // (Without a place, the middle arena's.)
        let shaft_transfer =
            |area, fields: &_| super::shaft_transfer(area, glam::Vec3::ZERO, fields);
        let mut fields = Ledger::<crate::mission_line::Promathia>::default();
        let row = |p: ShaftPassage| (p.source_scene(), p.destination_scene());
        // The Movalpolos walks are never refused here.
        for p in MovalpolosPassage::ALL {
            assert_eq!(
                shaft_passage_blocker(p.source_scene(), p.destination_scene(), &fields),
                None
            );
        }
        // Nothing open: nothing in; out of the shaft, back to the Rusty Lever.
        assert_eq!(shaft_transfer(OLDTON_MOVALPOLOS.area, &fields), None);
        assert_eq!(
            shaft_transfer(MINE_SHAFT.area, &fields),
            Some(ShaftPassage::ShaftToOldton)
        );
        let (s, t) = row(ShaftPassage::OldtonToShaft);
        assert!(shaft_passage_blocker(s, t, &fields).is_some());
        let (os, ot) = row(ShaftPassage::ShaftToOldton);
        assert_eq!(shaft_passage_blocker(os, ot, &fields), None);
        // Open: in from Oldton; the way out is held until it closes.
        assert!(fields.enter(crate::cop_missions::CENTURY_BATTLEFIELD));
        assert_eq!(
            shaft_transfer(OLDTON_MOVALPOLOS.area, &fields),
            Some(ShaftPassage::OldtonToShaft)
        );
        assert_eq!(shaft_transfer(MINE_SHAFT.area, &fields), None);
        assert!(shaft_passage_blocker(os, ot, &fields).is_some());
        assert_eq!(shaft_transfer(NEWTON_MOVALPOLOS.area, &fields), None);
        fields.resolve(Outcome::Lost);
        assert_eq!(
            shaft_transfer(MINE_SHAFT.area, &fields),
            Some(ShaftPassage::ShaftToOldton)
        );
        // Another arena's open fight does not carry anyone into the shaft.
        let mut other = Ledger::<crate::mission_line::Promathia>::default();
        assert!(other.enter(crate::cop_missions::DESIRES_BATTLEFIELD));
        assert_eq!(shaft_transfer(OLDTON_MOVALPOLOS.area, &other), None);
    }

    fn ulmia(zone: Zone) -> Vec<Actor> {
        let mut v = ulmia_residents(zone.area).map(resident).collect::<Vec<_>>();
        v.extend(
            field_hostiles(zone.area)
                .iter()
                .chain(battlefield_foes(zone.area))
                .map(boss),
        );
        v
    }

    #[test]
    fn ulmia_follows_louverance_with_exact_populations() {
        let start = crate::landscapes::PROMATHIA_END
            - ULMIA_ZONES.len()
            - CHAPTER_EIGHT_ZONES.len()
            - BIBIKI_ZONES.len()
            - PARADOX_ZONES.len();
        assert_eq!(crate::landscapes::VERIFIED[start - 1].area, MINE_SHAFT.area);
        for (i, z) in ULMIA_ZONES.into_iter().enumerate() {
            let v = crate::landscapes::VERIFIED[start + i];
            assert_eq!((z.area, z.scene), (v.area, v.scene), "{}", z.name);
            assert_eq!(zone(z.area), Some(z));
            assert_eq!(zone_by_scene(z.scene), Some(z));
            assert!(is_ulmia(z.area) && !is_louverance(z.area) && !is_chapter_three(z.area));
            assert!(crate::zilart_zones::zone(z.area).is_none());
            let full = ulmia(z);
            validate_population(&spire(z, full.clone())).unwrap();
            assert!(validate_population(&spire(z, vec![])).is_err());
            let mut missing = full.clone();
            missing.pop();
            assert!(validate_population(&spire(z, missing)).is_err());
            for edit in [
                |a: &mut Actor| a.home.x += 1.,
                |a: &mut Actor| a.name = "Gwyn Ap Knudd".into(),
            ] {
                let mut v = full.clone();
                edit(&mut v[0]);
                assert!(validate_population(&spire(z, v)).is_err(), "{}", z.name);
            }
            for h in field_hostiles(z.area)
                .iter()
                .chain(battlefield_foes(z.area))
            {
                assert_eq!(h.id >> 12, 0x01000 | u32::from(z.area), "{}", h.name);
                assert_eq!(h.row, h.id & 0xfff);
                let e = crate::enemies::builtin().unwrap().actor(h.id).unwrap();
                assert_eq!(e.reference.id, h.enemy);
                assert!(e.key.starts_with("cop."), "{}", e.key);
                assert!(h.home.distance(z.spawn) >= 15., "{}", h.name);
                for p in UlmiaPassage::ALL {
                    if p.destination_scene() == z.scene {
                        assert!(p.exit().arrival.distance(h.home) >= 12., "{p:?}");
                    }
                }
            }
            for r in ulmia_residents(z.area) {
                assert_eq!(r.id >> 12, 0x01000 | u32::from(z.area), "{}", r.name);
                assert!(r.home.distance(z.spawn) >= 3.);
                for h in field_hostiles(z.area)
                    .iter()
                    .chain(battlefield_foes(z.area))
                {
                    assert!(h.home.distance(r.home) >= 12., "{} {}", r.name, h.name);
                }
            }
        }
        assert_eq!(
            ULMIA_ZONES.map(|z| (z.area, z.name, z.entity_slot())),
            [
                (5, "Uleguerand Range", 6725),
                (6, "Bearclaw Pinnacle", 6726),
                (8, "Boneyard Gully", 6728)
            ]
        );
        assert_eq!(
            ULMIA_ZONES.map(|z| (
                ulmia_residents(z.area).count(),
                field_hostiles(z.area).len(),
                battlefield_foes(z.area).len()
            )),
            [(0, 3, 0), (1, 0, 1), (1, 0, 5)]
        );
        // The Head Wind foes are Boneyard's first per-arena set; the hunters
        // stand in as Humes, the pets on cached family rigs; Snoll Tzar on
        // the cached bomb stand-in. Battlefield foes pay nothing, field
        // hostiles do.
        assert_eq!(
            HEAD_WIND_FOES.map(|f| (f.row, f.name)),
            [
                (1, "Shikaree Z"),
                (2, "Shikaree Y"),
                (3, "Shikaree X"),
                (4, "Shikaree Z's Wyvern"),
                (5, "Shikaree X's Rabbit")
            ]
        );
        assert_eq!(
            HEAD_WIND_FOES.map(|f| f.model),
            [
                HUME_STANDIN,
                HUME_STANDIN,
                HUME_STANDIN,
                WYVERN_MODEL,
                RABBIT_MODEL
            ]
        );
        assert_eq!(
            FLAMES_FOES.map(|f| (f.row, f.name, f.model)),
            [(1, "Snoll Tzar", BOMB_MODEL)]
        );
        assert_eq!(
            ULEGUERAND_HOSTILES.map(|h| (h.name, h.model)),
            [
                ("Variable Hare", RABBIT_MODEL),
                ("Uleguerand Tiger", TIGER_MODEL),
                ("Snoll", BOMB_MODEL)
            ]
        );
        // Every Ulmia's path rig is a stand-in cached before 27H2: the Hume
        // stand-in or the 84-area catalog's bomb, rabbit, tiger and wyvern
        // caches (identities fixed by those caches). No new rig is added.
        assert_eq!(
            [BOMB_MODEL, RABBIT_MODEL, TIGER_MODEL, WYVERN_MODEL],
            [
                0x12a60d5a4188f71d,
                0xece9905b1b42a547,
                0x67d77cfed3fc4039,
                0x2d5ab591e3a5b664
            ]
        );
        for f in HEAD_WIND_FOES
            .iter()
            .chain(&FLAMES_FOES)
            .chain(&ULEGUERAND_HOSTILES)
        {
            assert!(
                [
                    HUME_STANDIN,
                    BOMB_MODEL,
                    RABBIT_MODEL,
                    TIGER_MODEL,
                    WYVERN_MODEL
                ]
                .contains(&f.model),
                "{}",
                f.name
            );
        }
        let enemies = crate::enemies::builtin().unwrap();
        for (i, f) in HEAD_WIND_FOES.iter().chain(&FLAMES_FOES).enumerate() {
            let e = enemies.actor(f.id).unwrap();
            assert!(e.base_exp == 0 && e.gil == 0 && e.key.starts_with("cop.bf."));
            for o in HEAD_WIND_FOES.iter().take(i.min(5)) {
                assert!(o.id == f.id || o.home.distance(f.home) >= 3.);
            }
        }
        for h in ULEGUERAND_HOSTILES {
            let e = enemies.actor(h.id).unwrap();
            assert!(e.base_exp > 0 && e.gil > 0, "{}", h.name);
        }
        // All three zones, or none.
        let full = ULMIA_ZONES.map(|z| spire(z, ulmia(z))).to_vec();
        assert_eq!(validate_ulmia(&full), Ok(true));
        assert_eq!(validate_ulmia(&[]), Ok(false));
        for skip in 0..3 {
            let mut partial = full.clone();
            partial.remove(skip);
            assert!(validate_ulmia(&partial).is_err(), "{skip}");
        }
        let mut twice = full.clone();
        twice.push(full[1].clone());
        assert!(validate_ulmia(&twice).is_err());
        // A Bearclaw without the Snoll Tzar or a Boneyard without its Dark
        // Miasma is refused.
        let mut no_tzar = ulmia(BEARCLAW_PINNACLE);
        no_tzar.pop();
        assert!(validate_ulmia(&[
            full[0].clone(),
            spire(BEARCLAW_PINNACLE, no_tzar),
            full[2].clone()
        ])
        .is_err());
        let mut no_miasma = ulmia(BONEYARD_GULLY);
        no_miasma.remove(0);
        assert!(validate_ulmia(&[
            full[0].clone(),
            full[1].clone(),
            spire(BONEYARD_GULLY, no_miasma)
        ])
        .is_err());
    }

    #[test]
    fn ulmia_passages_link_xarcabard_uleguerand_bearclaw_and_attohwa_boneyard() {
        assert_eq!(
            UlmiaPassage::ALL.map(|p| (p.source_area(), p.destination_area())),
            [(112, 5), (5, 112), (5, 6), (6, 5), (7, 8), (8, 7)]
        );
        for p in UlmiaPassage::ALL {
            assert_eq!(p.reverse().reverse(), p);
            assert_eq!(p.source_scene(), p.reverse().destination_scene());
            let e = p.exit();
            assert!(e.lateral[0] < e.lateral[1] && e.height[0] < e.height[1]);
            assert!(p.arrival_clear_of_return(), "{p:?}");
            let fields = p.row().split('\t').map(str::to_owned).collect::<Vec<_>>();
            assert_eq!(fields.len(), 14);
            assert_eq!(fields[0], format!("{:016x}", p.source_scene()));
            if let Some(z) = zone_by_scene(p.destination_scene()) {
                assert!(z.spawn.distance(e.arrival) >= 3., "{p:?}");
            }
        }
        // No two exits from one scene share a plane, Attohwa's Buburimu
        // fork included.
        for scene in ULMIA_ZONES
            .map(|z| z.scene)
            .into_iter()
            .chain([ATTOHWA_CHASM.scene])
        {
            let exits = exits_from(scene);
            for (i, e) in exits.iter().enumerate() {
                for f in &exits[..i] {
                    assert!(e.axis != f.axis || e.plane != f.plane, "{scene:016x}");
                }
            }
        }
        assert_eq!(UlmiaPassage::touching(XARCABARD_SCENE).count(), 2);
        assert_eq!(UlmiaPassage::touching(ULEGUERAND_RANGE.scene).count(), 4);
        assert_eq!(UlmiaPassage::touching(ATTOHWA_CHASM.scene).count(), 2);
        // The Bearclaw and Boneyard arrivals face their entrance across one
        // floor, at least 12 m from every opponent.
        for (p, foes) in [
            (UlmiaPassage::UleguerandToBearclaw, &FLAMES_FOES[..]),
            (UlmiaPassage::AttohwaToBoneyard, &HEAD_WIND_FOES[..]),
        ] {
            let arrival = p.exit().arrival;
            for f in foes {
                assert!(f.home.distance(arrival) >= 12., "{}", f.name);
            }
        }
    }

    fn late(zone: Zone, extended: bool) -> Vec<Actor> {
        let mut v = base_residents(zone.area)
            .into_iter()
            .map(resident)
            .chain(base_hostiles(zone.area).iter().map(boss))
            .collect::<Vec<_>>();
        if extended {
            v.extend(late_residents(zone.area).map(resident));
            v.extend(late_foes(zone.area).iter().map(boss));
        }
        v
    }

    #[test]
    fn chapters_six_and_seven_extend_three_populations_together_or_not_at_all() {
        assert_eq!(
            LATE_ZONES.map(|z| (
                z.name,
                late_residents(z.area).count(),
                late_foes(z.area).len()
            )),
            [
                ("Misareaux Coast", 2, 4),
                ("Carpenters' Landing", 1, 4),
                ("Sealion's Den", 2, 8)
            ]
        );
        let base = LATE_ZONES.map(|z| spire(z, late(z, false))).to_vec();
        let full = LATE_ZONES.map(|z| spire(z, late(z, true))).to_vec();
        for (b, f) in base.iter().zip(&full) {
            // Either shape is admitted; only the extended one is late.
            validate_population(b).unwrap();
            validate_population(f).unwrap();
            assert!(!is_late_shape(b) && is_late_shape(f));
        }
        assert!(!validate_late(&base).unwrap(), "the r10 shape");
        assert!(validate_late(&full).unwrap(), "the r11 shape");
        assert!(!validate_late(&[]).unwrap());
        // A mix, a zone listed twice, or a drifted actor is refused.
        for i in 0..3 {
            let mut mixed = full.clone();
            mixed[i] = base[i].clone();
            assert!(validate_late(&mixed).is_err(), "{i}");
        }
        let mut twice = full.clone();
        twice.push(full[0].clone());
        assert!(validate_late(&twice).is_err());
        for z in LATE_ZONES {
            let ext = late(z, true);
            for edit in [
                |a: &mut Actor| a.home.x += 1.,
                |a: &mut Actor| a.name = "Gwyn Ap Knudd".into(),
            ] {
                let mut v = ext.clone();
                let last = v.len() - 1;
                edit(&mut v[last]);
                assert!(validate_population(&spire(z, v)).is_err(), "{}", z.name);
            }
            // One actor short of the extended shape is neither shape.
            let mut short = ext.clone();
            short.pop();
            assert!(validate_population(&spire(z, short)).is_err(), "{}", z.name);
        }
        // Owned identities: each foe of its zone's table, bound to its
        // cop-enemies row, paying nothing; the entrances' owned rows.
        let enemies = crate::enemies::builtin().unwrap();
        for z in LATE_ZONES {
            for h in late_foes(z.area) {
                assert_eq!(h.id >> 12, 0x01000 | u32::from(z.area), "{}", h.name);
                assert_eq!(h.row, h.id & 0xfff);
                let e = enemies.actor(h.id).unwrap();
                assert_eq!(e.reference.id, h.enemy);
                assert!(e.key.starts_with("cop.bf."), "{}", e.key);
                assert_eq!((e.base_exp, e.gil), (0, 0), "{}", h.name);
                assert!(arena_opponents(z.area).any(|o| o.id == h.id));
            }
            for r in late_residents(z.area) {
                assert_eq!(r.id >> 12, 0x01000 | u32::from(z.area), "{}", r.name);
                // Clear of the base residents and of each other.
                for o in base_residents(z.area)
                    .into_iter()
                    .chain(late_residents(z.area))
                {
                    assert!(o.id == r.id || o.home.distance(r.home) >= 3., "{}", r.name);
                }
            }
            // Opponents at least 3 m apart; the field and the base
            // residents unchanged by the extension.
            let foes = late_foes(z.area);
            for (i, a) in foes.iter().enumerate() {
                for b in &foes[..i] {
                    assert!(a.home.distance(b.home) >= 3., "{} {}", a.name, b.name);
                }
                for h in base_hostiles(z.area) {
                    assert!(a.home.distance(h.home) >= 12., "{} {}", a.name, h.name);
                }
            }
        }
        assert_eq!(
            LATE_RESIDENTS.map(|(_, r)| (r.row, r.name)),
            [
                (313, "Dilapidated Gate"),
                (316, "Storage Compartment"),
                (320, "???"),
                (127, "Airship Door"),
                (126, "Iron Gate")
            ]
        );
        assert_eq!(
            FEARED_FOES.map(|f| (f.row, f.name, f.model)),
            [
                (1, "Mammet-22 Zeta", HUME_STANDIN),
                (2, "Mammet-22 Zeta", HUME_STANDIN),
                (3, "Mammet-22 Zeta", HUME_STANDIN),
                (4, "Mammet-22 Zeta", HUME_STANDIN),
                (5, "Mammet-22 Zeta", HUME_STANDIN),
                (6, "Omega", OMEGA_MODEL),
                (7, "Ultima", ULTIMA_MODEL)
            ]
        );
        assert_eq!(
            TENZEN_FOES.map(|f| (f.id, f.row, f.name, f.model)),
            [(0x01020016, 22, "Tenzen", TENZEN_MODEL)]
        );
        assert_eq!(FEARED_WAVES.iter().sum::<usize>(), FEARED_FOES.len());
        assert!(WARDER_FOES
            .iter()
            .all(|w| w.model == crate::zilart_zones::DOLL_MODEL));
        assert!(CRYPTONBERRY_FOES
            .iter()
            .all(|w| w.model == crate::zilart_zones::TONBERRY_MODEL));
        assert_eq!(BOGGELMANN_FOES[0].model, HUME_STANDIN);
    }

    fn chapter_eight(zone: Zone) -> Vec<Actor> {
        let mut v = chapter_eight_residents(zone.area)
            .map(resident)
            .collect::<Vec<_>>();
        v.extend(
            field_hostiles(zone.area)
                .iter()
                .chain(battlefield_foes(zone.area))
                .map(boss),
        );
        v
    }

    #[test]
    fn chapter_eight_follows_ulmia_with_exact_populations() {
        let start = crate::landscapes::PROMATHIA_END
            - CHAPTER_EIGHT_ZONES.len()
            - BIBIKI_ZONES.len()
            - PARADOX_ZONES.len();
        assert_eq!(
            crate::landscapes::VERIFIED[start - 1].area,
            BONEYARD_GULLY.area
        );
        let mut all = Vec::new();
        for (i, z) in CHAPTER_EIGHT_ZONES.into_iter().enumerate() {
            let v = crate::landscapes::VERIFIED[start + i];
            assert_eq!((z.area, z.scene), (v.area, v.scene), "{}", z.name);
            assert_eq!(zone(z.area), Some(z));
            assert_eq!(zone_by_scene(z.scene), Some(z));
            assert!(is_chapter_eight(z.area) && !is_ulmia(z.area) && !is_spire(z.area));
            let full = chapter_eight(z);
            validate_population(&spire(z, full.clone())).unwrap();
            assert!(validate_population(&spire(z, vec![])).is_err());
            let mut missing = full.clone();
            missing.pop();
            assert!(validate_population(&spire(z, missing)).is_err());
            for edit in [
                |a: &mut Actor| a.home.x += 1.,
                |a: &mut Actor| a.name = "Selh'teus".into(),
            ] {
                let mut v = full.clone();
                edit(&mut v[0]);
                assert!(validate_population(&spire(z, v)).is_err(), "{}", z.name);
            }
            let foes = field_hostiles(z.area)
                .iter()
                .chain(battlefield_foes(z.area))
                .collect::<Vec<_>>();
            for (k, h) in foes.iter().enumerate() {
                assert_eq!(h.id >> 12, 0x01000 | u32::from(z.area), "{}", h.name);
                assert_eq!(h.row, h.id & 0xfff);
                let e = crate::enemies::builtin().unwrap().actor(h.id).unwrap();
                assert_eq!(e.reference.id, h.enemy);
                assert!(e.key.starts_with("cop."), "{}", e.key);
                // Battlefield foes pay nothing; field foes the Zilart values.
                let field = field_hostiles(z.area).contains(h);
                assert_eq!(e.base_exp > 0 && e.gil > 0, field, "{}", h.name);
                assert!(h.home.distance(z.spawn) >= 15., "{}", h.name);
                assert!(foes[..k].iter().all(|o| o.home.distance(h.home) >= 3.));
                for p in ChapterEightPassage::ALL {
                    if p.destination_scene() == z.scene {
                        assert!(p.exit().arrival.distance(h.home) >= 12., "{p:?}");
                    }
                }
            }
            for r in chapter_eight_residents(z.area) {
                assert_eq!(r.id >> 12, 0x01000 | u32::from(z.area), "{}", r.name);
                assert!(r.home.distance(z.spawn) >= 3.);
                for h in &foes {
                    assert!(h.home.distance(r.home) >= 12., "{} {}", r.name, h.name);
                }
            }
            all.push(spire(z, full));
        }
        assert_eq!(
            CHAPTER_EIGHT_ZONES.map(|z| (z.area, z.name, z.entity_slot())),
            [
                (33, "Al'Taieu", 6753),
                (34, "Grand Palace of Hu'Xzoi", 6754),
                (35, "The Garden of Ru'Hmet", 6755)
            ]
        );
        assert_eq!(
            CHAPTER_EIGHT_ZONES.map(|z| (
                chapter_eight_residents(z.area).count(),
                field_hostiles(z.area).len(),
                battlefield_foes(z.area).len()
            )),
            [(3, 2, 9), (1, 2, 1), (1, 2, 4)]
        );
        // Ix'ghrah stands on the owned Ghrah rig; the Aern on the Hume
        // stand-in and the Zdei on the cached doll rig.
        assert_eq!(IXGHRAH_FOES[0].model, GHRAH_MODEL);
        assert!(RUAERN_FOES.iter().all(|f| f.model == HUME_STANDIN));
        assert!(IXZDEI_FOES
            .iter()
            .all(|f| f.model == crate::zilart_zones::DOLL_MODEL));
        // All three together, or none.
        assert!(validate_chapter_eight(&all).unwrap());
        assert!(!validate_chapter_eight(&[]).unwrap());
        for skip in 0..3 {
            let mut partial = all.clone();
            partial.remove(skip);
            assert!(validate_chapter_eight(&partial).is_err());
        }
        let mut twice = all.clone();
        twice.push(all[0].clone());
        assert!(validate_chapter_eight(&twice).is_err());
    }

    #[test]
    fn chapter_eight_passages_link_the_den_al_taieu_hu_xzoi_and_ru_hmet_in_order() {
        assert_eq!(
            ChapterEightPassage::ALL.map(|p| (p.source_area(), p.destination_area())),
            [(32, 33), (33, 32), (33, 34), (34, 33), (34, 35), (35, 34)]
        );
        for p in ChapterEightPassage::ALL {
            assert_eq!(p.reverse().reverse(), p);
            assert_ne!(p.inward(), p.reverse().inward());
            assert_eq!(p.source_scene(), p.reverse().destination_scene());
            let e = p.exit();
            assert!(e.lateral[0] < e.lateral[1] && e.height[0] < e.height[1]);
            assert!(p.arrival_clear_of_return(), "{p:?}");
            let fields = p.row().split('\t').map(str::to_owned).collect::<Vec<_>>();
            assert_eq!(fields.len(), 14);
            assert_eq!(fields[0], format!("{:016x}", p.source_scene()));
            if let Some(z) = zone_by_scene(p.destination_scene()) {
                assert!(z.spawn.distance(e.arrival) >= 3., "{p:?}");
            }
        }
        // No two exits from one scene share a plane, the Den's way back to
        // the Safehold included; the Den's bow arrival is 12 m or more from
        // every hidden chapter 6 and 7 opponent on the deck.
        for scene in CHAPTER_EIGHT_ZONES
            .map(|z| z.scene)
            .into_iter()
            .chain([SEALIONS_DEN.scene])
        {
            let exits = exits_from(scene);
            for (i, e) in exits.iter().enumerate() {
                for f in &exits[..i] {
                    assert!(e.axis != f.axis || e.plane != f.plane, "{scene:016x}");
                }
            }
        }
        let bow = ChapterEightPassage::AltaieuToDen.exit().arrival;
        for f in DEN_LATE_FOES {
            assert!(f.home.distance(bow) >= 12., "{}", f.name);
        }
        assert_eq!(ChapterEightPassage::touching(SEALIONS_DEN.scene).count(), 2);
        assert_eq!(ChapterEightPassage::touching(AL_TAIEU.scene).count(), 4);
        assert_eq!(
            ChapterEightPassage::touching(GRAND_PALACE_OF_HU_XZOI.scene).count(),
            4
        );
        // Each way in is sealed until the step before it is complete; the
        // ways back are never sealed.
        use crate::mission_line as ml;
        for (p, open_from) in [
            (ChapterEightPassage::DenToAltaieu, ml::GARDEN_OF_ANTIQUITY),
            (ChapterEightPassage::AltaieuToPalace, ml::A_FATE_DECIDED),
            (ChapterEightPassage::PalaceToGarden, ml::WHEN_ANGELS_FALL),
        ] {
            let blocked =
                |done| chapter_eight_passage_blocker(p.source_scene(), p.destination_scene(), done);
            assert!(
                blocked(0).is_some() && blocked(open_from - 1).is_some(),
                "{p:?}"
            );
            assert!(
                blocked(open_from).is_none() && blocked(ml::DAWN).is_none(),
                "{p:?}"
            );
            let back = p.reverse();
            for done in [0, open_from - 1, ml::DAWN] {
                assert!(chapter_eight_passage_blocker(
                    back.source_scene(),
                    back.destination_scene(),
                    done
                )
                .is_none());
            }
        }
        // Other links are never this blocker's.
        let w = WorshipPassage::SafeholdToDen;
        assert!(
            chapter_eight_passage_blocker(w.source_scene(), w.destination_scene(), 0).is_none()
        );
    }

    fn bibiki(zone: Zone) -> Vec<Actor> {
        let mut v = bibiki_residents(zone.area)
            .map(resident)
            .collect::<Vec<_>>();
        v.extend(
            field_hostiles(zone.area)
                .iter()
                .chain(battlefield_foes(zone.area))
                .map(boss),
        );
        v
    }

    #[test]
    fn bibiki_bay_follows_chapter_eight_with_its_exact_population() {
        let start = crate::landscapes::PROMATHIA_END - BIBIKI_ZONES.len() - PARADOX_ZONES.len();
        assert_eq!(
            crate::landscapes::VERIFIED[start - 1].area,
            GARDEN_OF_RU_HMET.area
        );
        let z = BIBIKI_BAY;
        let v = crate::landscapes::VERIFIED[start];
        assert_eq!((z.area, z.scene), (v.area, v.scene));
        assert_eq!(zone(z.area), Some(z));
        assert_eq!(zone_by_scene(z.scene), Some(z));
        assert!(
            is_bibiki(z.area) && !is_chapter_eight(z.area) && !is_late_shape(&spire(z, vec![]))
        );
        assert_eq!((z.area, z.entity_slot()), (4, 6724));
        // Exactly the "???" and Dalham; no field hostiles.
        assert!(field_hostiles(z.area).is_empty());
        assert_eq!(battlefield_foes(z.area), &DALHAM_FOES);
        let full = bibiki(z);
        assert_eq!(full.len(), 2);
        validate_population(&spire(z, full.clone())).unwrap();
        assert!(validate_population(&spire(z, vec![])).is_err());
        for skip in 0..full.len() {
            let mut v = full.clone();
            v.remove(skip);
            assert!(validate_population(&spire(z, v)).is_err());
        }
        for edit in [
            |a: &mut Actor| a.home.x += 1.,
            |a: &mut Actor| a.name = "Sueleen".into(),
        ] {
            for i in 0..full.len() {
                let mut v = full.clone();
                edit(&mut v[i]);
                assert!(validate_population(&spire(z, v)).is_err());
            }
        }
        let d = DALHAM_FOES[0];
        assert_eq!((d.id, d.row, d.name), (0x01004102, 258, "Dalham"));
        assert_eq!(d.model, SEA_MONK_MODEL);
        let e = crate::enemies::builtin().unwrap().actor(d.id).unwrap();
        assert_eq!(e.reference.id, d.enemy);
        assert!(e.key.starts_with("cop.bf."), "{}", e.key);
        assert_eq!(
            (e.base_exp, e.gil),
            (0, 0),
            "a battlefield foe pays nothing"
        );
        let r = BIBIKI_RESIDENTS[0].1;
        assert_eq!((r.id, r.row, r.name), (0x0100412c, 298, "???"));
        assert!(d.home.distance(z.spawn) >= 15. && r.home.distance(z.spawn) >= 3.);
        assert!(d.home.distance(r.home) >= 12.);
        for p in BibikiPassage::ALL {
            if p.destination_scene() == z.scene {
                assert!(p.exit().arrival.distance(d.home) >= 12.);
                assert!(p.exit().arrival.distance(r.home) >= 3.);
            }
        }
        // Absent, present once, or refused when listed twice.
        let area = spire(z, full);
        assert!(!validate_bibiki(&[]).unwrap());
        assert!(validate_bibiki(std::slice::from_ref(&area)).unwrap());
        assert!(validate_bibiki(&[area.clone(), area]).is_err());
    }

    #[test]
    fn bibiki_passages_link_buburimu_both_ways_and_stay_open() {
        assert_eq!(
            BibikiPassage::ALL.map(|p| (p.source_area(), p.destination_area())),
            [(BUBURIMU_AREA, 4), (4, BUBURIMU_AREA)]
        );
        for p in BibikiPassage::ALL {
            assert_eq!(p.reverse().reverse(), p);
            assert_eq!(p.source_scene(), p.reverse().destination_scene());
            let e = p.exit();
            assert!(e.lateral[0] < e.lateral[1] && e.height[0] < e.height[1]);
            assert!(p.arrival_clear_of_return(), "{p:?}");
            let fields = p.row().split('\t').map(str::to_owned).collect::<Vec<_>>();
            assert_eq!(fields.len(), 14);
            assert_eq!(fields[0], format!("{:016x}", p.source_scene()));
        }
        assert_eq!(BibikiPassage::touching(BIBIKI_BAY.scene).count(), 2);
        assert_eq!(BibikiPassage::touching(BUBURIMU_SCENE).count(), 2);
        // Buburimu's exits never share a plane, Attohwa's link included.
        let exits = BibikiPassage::ALL
            .iter()
            .filter(|p| p.source_scene() == BUBURIMU_SCENE)
            .map(|p| p.exit())
            .chain(
                ForkPassage::ALL
                    .iter()
                    .filter(|p| p.source_scene() == BUBURIMU_SCENE)
                    .map(|p| p.exit()),
            )
            .collect::<Vec<_>>();
        for (i, e) in exits.iter().enumerate() {
            for f in &exits[..i] {
                assert!(e.axis != f.axis || e.plane != f.plane);
            }
        }
        assert_eq!(exits_from(BIBIKI_BAY.scene).len(), 1);
    }
    #[test]
    fn psoxja_has_its_27e_shape_or_exactly_the_gargoyles_and_nunyunuwi_beside_it() {
        let z = PSOXJA;
        let base = field_hostiles(z.area).iter().map(boss).collect::<Vec<_>>();
        let mut full = base.clone();
        full.extend(
            psoxja_foes(z.area)
                .iter()
                .chain(psoxja_opponents(z.area))
                .map(boss),
        );
        assert_eq!((base.len(), full.len()), (4, 9));
        // The 27E shape stays valid and is not the extended one.
        let old = spire(z, base.clone());
        validate_population(&old).unwrap();
        assert!(!is_psoxja_shape(&old));
        assert!(!validate_psoxja(std::slice::from_ref(&old)).unwrap());
        let next = spire(z, full.clone());
        validate_population(&next).unwrap();
        assert!(is_psoxja_shape(&next));
        assert!(validate_psoxja(std::slice::from_ref(&next)).unwrap());
        assert!(!validate_psoxja(&[]).unwrap());
        assert!(validate_psoxja(&[next.clone(), next]).is_err());
        // Any partial, extra or edited actor is refused.
        for skip in 0..full.len() {
            let mut v = full.clone();
            v.remove(skip);
            assert!(validate_population(&spire(z, v)).is_err(), "skip {skip}");
        }
        let mut extra = full.clone();
        let mut fifth = boss(&PSOXJA_GARGOYLES[0]);
        (fifth.id, fifth.source_row, fifth.home) = (0x01009005, 5, Vec3::new(-30., 0., 36.));
        extra.push(fifth);
        assert!(validate_population(&spire(z, extra)).is_err());
        for edit in [
            |a: &mut Actor| a.home.x += 1.,
            |a: &mut Actor| a.name = "Golem".into(),
            |a: &mut Actor| a.role = Role::Interactable,
        ] {
            for i in base.len()..full.len() {
                let mut v = full.clone();
                edit(&mut v[i]);
                assert!(validate_population(&spire(z, v)).is_err(), "edit {i}");
            }
        }
        // Owned rows and names; one gargoyle per ston rig; Nunyunuwi on the
        // golem rig, an opponent hidden until opened (the gargoyles are not).
        let rows = PSOXJA_GARGOYLES.map(|g| (g.id, g.row, g.name));
        assert_eq!(rows, [1, 2, 3, 4].map(|r| (0x01009000 | r, r, "Gargoyle")));
        assert_eq!(PSOXJA_GARGOYLES.map(|g| g.model), GARGOYLE_MODELS);
        let n = NUNYUNUWI_FOES[0];
        assert_eq!(
            (n.id, n.row, n.name, n.model),
            (0x01009119, 281, "Nunyunuwi", GOLEM_MODEL)
        );
        assert!(arena_opponents(z.area).any(|o| o.id == n.id));
        assert!(!arena_opponents(z.area).any(|o| PSOXJA_GARGOYLES.iter().any(|g| g.id == o.id)));
        assert!(
            psoxja_foes(BIBIKI_BAY.area).is_empty() && psoxja_opponents(BIBIKI_BAY.area).is_empty()
        );
        let enemies = crate::enemies::builtin().unwrap();
        for g in PSOXJA_GARGOYLES {
            let e = enemies.actor(g.id).unwrap();
            assert_eq!(e.reference.id, g.enemy);
            assert!(
                e.base_exp > 0 && e.gil > 0,
                "a field gargoyle pays the field values"
            );
            assert!(g.home.distance(z.spawn) >= 15.);
        }
        let e = enemies.actor(n.id).unwrap();
        assert!(e.key.starts_with("cop.bf."), "{}", e.key);
        assert_eq!(
            (e.base_exp, e.gil),
            (0, 0),
            "a battlefield foe pays nothing"
        );
        // Clear of every passage end touching Pso'Xja and of each other.
        for (i, h) in PSOXJA_GARGOYLES.iter().chain(&NUNYUNUWI_FOES).enumerate() {
            let margin = if h.id == n.id { 6. } else { 12. };
            for p in ForkPassage::ALL
                .iter()
                .filter(|p| p.destination_scene() == z.scene)
                .map(|p| p.exit().arrival)
                .chain(
                    VahzlPassage::ALL
                        .iter()
                        .filter(|p| p.destination_scene() == z.scene)
                        .map(|p| p.exit().arrival),
                )
            {
                assert!(p.distance(h.home) >= margin, "{:#010x}", h.id);
            }
            for other in PSOXJA_GARGOYLES.iter().chain(&NUNYUNUWI_FOES).skip(i + 1) {
                assert!(other.home.distance(h.home) >= 8.);
            }
            for f in field_hostiles(z.area) {
                assert!(f.home.distance(h.home) >= 8.);
            }
        }
    }
}
