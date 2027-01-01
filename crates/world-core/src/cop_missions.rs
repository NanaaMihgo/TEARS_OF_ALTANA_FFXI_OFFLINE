//! Chains of Promathia (checkpoint 27B onward): the `mission_line::PROMATHIA`
//! steps as authored text stages driven by the ordinary Interact command, on
//! the Rise of the Zilart pattern (`zilart_missions`). Speaking to the current
//! step's speaker in its scene completes the step once, with its key items;
//! repeat talks repeat the text and nothing can be skipped. Speakers, their
//! dialogue and their placements are authored offline policy, not retail
//! script; retail plays these steps as cutscenes.
//!
//! Speakers:
//! - **1-1 The Rites of Life:** Monberaux in Upper Jeuno (owned row 1,
//!   `0x010f4001`). Retail begins this mission with a cutscene on entering
//!   Lower Delkfutt's Tower; that arrival is not staged.
//! - **1-2 Below the Arks:** Pherimociel in Ru'Lude Gardens (owned row 15,
//!   `0x010f300f`).
//! - **1-3 The Mothercrystals (27C):** no speaker. Three real fights
//!   (`battlefield::PROMATHIA`), entered at the Memory Flux of each Promyvion
//!   ([`SPIRE_ENTRANCES`]) and fought in its Spire; the last win completes
//!   the step with the three Lights, and the host carries the player on to
//!   Lufaise Meadows. A catalog without the Spires (`cop-working-r2`) keeps
//!   the 27B stop here ([`SPIRES_ABSENT_NOTE`]).
//! - **2-1 An Invitation West:** Justinius in Tavnazian Safehold.
//! - **2-2 The Lost City:** Despachiaire in Tavnazian Safehold.
//! - **2-3 Distant Beliefs (27D):** an Iron Gate deep in Phomiuna Aqueducts
//!   (owned row 227), a population resident of that zone.
//! - **2-4 An Eternal Melody (27D):** Ulmia on Misareaux Coast (owned row
//!   323), a population resident of that zone.
//! - **2-5 Ancient Vows (27D):** no speaker. A real fight against three
//!   Mammet-19 Epsilon in Monarch Linn (`battlefield::PROMATHIA[3]`), entered
//!   at Riverne - Site #A01's Spatial Displacement ([`LINN_ENTRANCE`], a
//!   population resident of that zone); the win completes the step.
//! - **3-1 The Call of the Wyrmking (27E):** Cid in Metalworks (owned row 43).
//! - **3-2 A Vessel Without a Captain (27E):** Esha'ntarl in Ru'Lude Gardens
//!   (owned row 117).
//! - **3-3 The Road Forks (27E):** no speaker. Two real fights fought in their
//!   own field zones (`battlefield::PROMATHIA[4]` and `[5]`): Overgrown Ivy in
//!   Carpenters' Landing, opened at a "???" ([`IVY_ENTRANCE`]), and Lioumere
//!   in Attohwa Chasm, opened at the Loose Sand ([`LIOUMERE_ENTRANCE`]), both
//!   population residents of those zones; won in any order, the second win
//!   completes the step. Retail's visits to San d'Oria, Windurst and
//!   Metalworks and the Mimeo key items are not staged.
//! - **3-4 Tending Aged Wounds (27E):** Prishe in Lower Jeuno (owned row 4).
//! - **3-5 Darkness Named (27E):** no speaker. A real fight against Diabolos
//!   in The Shrouded Maw (`battlefield::PROMATHIA[6]`), entered at a "???" in
//!   Tahrongi Canyon ([`MAW_ENTRANCE`]); the win completes the step. Retail's
//!   Pso'Xja pass and Pso'Xja cutscene are not staged.
//! - **4-1 Sheltering Doubt (27F):** a Walnut Door of the Tavnazian
//!   Safehold (owned row 19), a session actor drawn as an object.
//! - **4-2 The Savage (27F):** no speaker. A real fight against Ouryu in
//!   Monarch Linn (`battlefield::PROMATHIA[7]`), entered at Misareaux Coast's
//!   Dilapidated Gate ([`SAVAGE_ENTRANCE`], a session actor); the win
//!   completes the step. Retail's Riverne - Site #B01 leg is collapsed: that
//!   zone is the Zilart Storms of Fate arena here.
//! - **4-3 The Secrets of Worship (27F):** no speaker. A real fight in the
//!   Sacrarium (`battlefield::PROMATHIA[8]`) against Old Professor Mariselle
//!   and her two pupils, opened at a classroom "???" ([`WORSHIP_ENTRANCE`], a
//!   population resident); the third defeat completes the step. Retail's
//!   Sacrarium keys are not staged.
//! - **4-4 Slanderous Utterings (27F):** Prishe on an airship deck in
//!   Sealion's Den (owned row 130), a population resident of that zone.
//! - **5-1 The Enduring Tumult of War (27G):** a Stone Door of Pso'Xja
//!   (owned row 357), a session actor drawn as an object. In a catalog
//!   without Pso'Xja's extended shape the fight against the golem Nunyunuwi
//!   there stays an authored outcome (its text). From 27O
//!   (`with_cop_psoxja`) the door opens a real same-zone fight against
//!   Nunyunuwi (`battlefield::PROMATHIA[25]`, on the owned golem rig) and
//!   his defeat completes 5-1. He is a **late battlefield**: a save that
//!   completed 5-1 at the authored outcome stays valid. Retail's visit to
//!   Cid is not staged. Completing it unseals the walk from Pso'Xja into
//!   Promyvion - Vahzl.
//! - **5-2 Desires of Emptiness (27G):** no speaker. A real fight in the
//!   Spire of Vahzl (`battlefield::PROMATHIA[9]`) against Procreator, then
//!   Cumulator, then Agonizer, one at a time, entered at Promyvion - Vahzl's
//!   Memory Flux ([`VAHZL_ENTRANCE`], a population resident); the third
//!   defeat completes the step with the Light of Vahzl. Retail's floor NMs
//!   (Propagator, Solicitor, Ponderer) are not staged.
//! - **5-3 Three Paths (27H, 27H2):** retail needs all three paths, in any
//!   order (`mission_line::THREE_PATHS_DONE`, held open by COP1 branch bits).
//!   Louverance's path (27H): Louverance on Oldton Movalpolos's north bridge
//!   (owned row 210) sets it out ([`PATH_STAGES`]); the Moblin Showman in
//!   Newton Movalpolos (row 204) hands over the shaft's operating lever; then
//!   Oldton's Rusty Lever ([`CENTURY_ENTRANCE`], row 198) opens A Century of
//!   Hardship (`battlefield::PROMATHIA[10]`) in Mine Shaft #2716, and the
//!   fifth defeat walks the path. Tenzen's path (27H2): seven ordered talks
//!   on session actors (a La Theine "???", Pso'Xja's Avatar Gate, Monberaux,
//!   Pherimociel, a Batallia "???", a Lower Delkfutt Cermet Door, the Avatar
//!   Gate again); its gargoyle and Disaster Idol fights are authored outcomes
//!   in their text. Ulmia's path (27H2): Hinaree, Chasalvige and Yoran-Oran
//!   (session actors), then Head Wind at Boneyard Gully's Dark Miasma and
//!   Flames for the Dead at Bearclaw Pinnacle's Wind Pillar
//!   ([`HEAD_WIND_BATTLEFIELD`], [`FLAMES_BATTLEFIELD`], same-zone real
//!   fights); the Flames win walks the path. Whichever action sets the last
//!   path bit completes 5-3; the line then stops at 6-1 For Whom the Verse is
//!   Sung ([`CHAPTER_SIX_NOTE`]). A catalog with Louverance's path only
//!   (`cop-working-r8`) stops at 5-3 once it is walked ([`PATHS_NOTE`], the
//!   27H text); one without it (`cop-working-r7`) keeps the 27G stop
//!   ([`UNAVAILABLE_NOTE`]). Retail's Bibiki Bay and Gusgen Mines legs, its
//!   Kerutoto step (the owned Kerutoto belongs to another feature) and the
//!   paths' key items are not staged.
//!
//! - **Chapters 6 and 7 (27I)**, played in BG-Wiki's order with no new zone
//!   (`with_cop_chapters_six_seven`); the line then stops at 8-1 Garden of
//!   Antiquity ([`CHAPTER_EIGHT_NOTE`]). A catalog without them
//!   (`cop-working-r10`) keeps the 27H2 stop at 6-1 ([`CHAPTER_SIX_NOTE`]).
//!   - **6-1 For Whom the Verse is Sung:** Upper Jeuno's
//!     `Door:"Marble Bridge"` (owned row 99), a session actor drawn as an
//!     object. Retail's Pherimociel and return to Ru'Lude are folded into
//!     its text.
//!   - **6-2 A Place to Return:** no speaker. A real same-zone fight against
//!     Warder Aglaia, Euphrosyne and Thalia on Misareaux Coast
//!     (`battlefield::PROMATHIA[13]`), opened at a Dilapidated Gate (row
//!     313, [`WARDERS_ENTRANCE`]); the third defeat completes the step.
//!   - **6-3 More Questions than Answers:** Mathilde's Son in Selbina (owned
//!     row 27), a session actor: retail's Mathilde (row 26) is already a
//!     population actor of another feature (a Riding on the Clouds clue),
//!     so her son speaks for her. Retail's Pherimociel and Audience Chamber
//!     visits are folded into his text.
//!   - **6-4 One to be Feared:** no speaker. A real fight in Sealion's Den
//!     (`PROMATHIA[14]`), opened at the Airship Door (row 127,
//!     [`FEARED_ENTRANCE`]): five Mammet-22 Zeta, then Omega, then Ultima,
//!     each wave shown once the one before has fallen
//!     ([`promathia_zones::FEARED_WAVES`]); Ultima's defeat completes the
//!     step. Retail's visit to Cid and its rests between the waves are not
//!     staged.
//!   - **7-1 Chains and Bonds:** the Safehold's Walnut Door again (Ulmia's
//!     scene). Retail's Sealion's Den and Phomiuna visits are folded in.
//!   - **7-2 Flames in the Darkness:** the Marble Bridge door again.
//!     Retail's Misareaux gate, Sueleen and Ru'Lude visits are folded in.
//!   - **7-3 Fire in the Eyes of Men:** Cid in Metalworks again. Retail's
//!     Mine Shaft #2716 visit is folded in.
//!   - **7-4 Calm Before the Storm:** no speaker. Two real same-zone fights,
//!     either order (`PROMATHIA[15]` and `[16]`): Boggelmann on Misareaux
//!     Coast at a Storage Compartment (row 316, [`BOGGELMANN_ENTRANCE`])
//!     and the Cryptonberry Executor and three Assassins in Carpenters'
//!     Landing at a "???" (row 320, [`CRYPTONBERRY_ENTRANCE`]); the second
//!     win completes the step in a catalog without Bibiki Bay. Retail's
//!     third fight, Dalham in Bibiki Bay, is played from 27L (below); its
//!     talks with Cid and Sueleen and the Vessel of Light and letters are
//!     folded in.
//!   - **7-5 The Warrior's Path:** no speaker. A real fight against Tenzen in
//!     Sealion's Den (`PROMATHIA[17]`), opened at the Iron Gate (row 126,
//!     [`WARRIORS_PATH_ENTRANCE`]); his defeat completes the step with the
//!     Light of Al'Taieu. Retail's untargetable helpers are not staged.
//!
//! - **Chapter 8 (27J)**, played in BG-Wiki's order in the three chapter 8
//!   zones (`with_cop_chapter_eight`); the line then stops at 8-4 Dawn
//!   ([`DAWN_NOTE`]) in a catalog without the 27K Dawn policy: its
//!   battlefield is in Empyreal Paradox, whose arena floors are not accepted
//!   (26Z). A catalog without the
//!   chapter 8 zones (`cop-working-r11`) keeps the 27I stop at 8-1
//!   ([`CHAPTER_EIGHT_NOTE`]). Every chapter 8 step is fought, so it has no
//!   speaker; retail's cutscene visits are folded into the entrances' text.
//!   - **8-1 Garden of Antiquity:** three real same-zone fights on Al'Taieu,
//!     any order (`battlefield::PROMATHIA[18]` to `[20]`), each a trio of
//!     Ru'aern woken at one of the three Rubious Crystals (rows 509-511,
//!     [`RUBIOUS_CRYSTALS`]); the third win completes the step and opens the
//!     causeway into the palace. Retail's Crystalline Field visits, the
//!     Gate of the Gods reward cutscene and the Particle Gate that ends the
//!     mission are folded into the crystals' text.
//!   - **8-2 A Fate Decided:** a real fight against Ix'ghrah in the Grand
//!     Palace of Hu'Xzoi's entry hall (`PROMATHIA[21]`), opened at the
//!     Cermet Portal (row 383, [`IXGHRAH_ENTRANCE`]); the win completes the
//!     step and unseals the stair into Ru'Hmet. Retail's Quasilumin escort
//!     through the Particle Gates and the basement room are not staged.
//!   - **8-3 When Angels Fall:** a real fight against the Burning Circle's
//!     four Ix'zdei in The Garden of Ru'Hmet's central tower
//!     (`PROMATHIA[22]`), opened at a Particle Gate (row 456,
//!     [`IXZDEI_ENTRANCE`]); the win completes the step. Retail's tower climb,
//!     race Lights, Brands of Dawn and Twilight, Luminous Convergence and
//!     return to Al'Taieu are folded into the gate's text; their key items
//!     are not staged.
//!
//! - **8-4 Dawn (27K)**, with the exact `cop-dawn.rules` policy beside a
//!   chapter 8 catalog (`with_cop_dawn`, from `cop-working-r13`): an
//!   **authored outcome** (`battlefield::PROMATHIA[23]`, no opponents), the
//!   Zilart Apocalypse Nigh pattern. BG-Wiki's structure: from The Garden of
//!   Ru'Hmet through a Cermet Portal to the main Garden elevator, down to
//!   Empyreal Paradox, where the Transcendental Radiance opens the fight
//!   against Promathia (two forms, Prishe and Selh'teus as allies). Here
//!   Empyreal Paradox is not registered and Promathia has no owned rig, so
//!   the first examine of a Ru'Hmet Cermet Portal ([`DAWN_ENTRANCE`], owned
//!   row 486, a session actor beside the central tower's elevator ring)
//!   opens the record and the second settles it as a labelled authored
//!   victory, which completes 8-4 and with it the line
//!   (`PromathiaProgress::finished`). The timer and a knockout still lose
//!   it. Retail's epilogue cutscenes and its rewards (Tear of Altana, the
//!   ring choice) are not staged; no key item is added.
//! - **The Zilart epilogue.** BG-Wiki lists Storms of Fate as the quest
//!   after Dawn and "The Last Verse" as both Zilart Mission 18 and
//!   Promathia 8-5, the cutscene-only finale of both lines after Apocalypse
//!   Nigh. Here those are Rise of the Zilart's steps 18 to 21 (indices
//!   [`ZILART_EPILOGUE`], ending at [`ZILART_LAST_VERSE`]); their gate is the
//!   frozen ZIL1 step table and BCF1 record, which never reference this
//!   line. Dawn therefore neither opens nor blocks them, a Zilart save at
//!   any step keeps working with or without Chains of Promathia, and this
//!   line gets no 8-5 step: The Last Verse stays Zilart's step 21.
//!
//! - **7-4's third fight (27L)**, with Bibiki Bay in the catalog
//!   (`with_cop_bibiki`, from `cop-working-r14`): Dalham, a real same-zone
//!   fight in Bibiki Bay (`battlefield::PROMATHIA[24]`), opened at a "???"
//!   (row 298, [`DALHAM_ENTRANCE`]), as retail needs. There 7-4 completes on
//!   the last of its three wins, any order. Dalham is a **late battlefield**
//!   (`mission_line::Line::LATE`): a save that completed 7-4 on Boggelmann
//!   and the Cryptonberries alone (a working stage before r14; no package
//!   carries Chains of Promathia) stays valid and is never asked for him.
//!   A catalog without Bibiki Bay (`cop-working-r13` and earlier) keeps the
//!   27I rule: 7-4 completes on its two wins (the completion check waives
//!   Dalham, `battlefield::Ledger::waive`), and a save holding a Dalham
//!   record, or both 27I wins with 7-4 still open, is refused there.
//!
//!   These three zones' populations gain an extended shape for the fights
//!   (`promathia_zones::LATE_RESIDENTS`, `late_foes`), so an entrance placed
//!   among them is a resident; the 84-area zones' new speakers (the Marble
//!   Bridge door, Mathilde's Son) are session actors as before.
//!
//! A catalog without the chapter 5 zones (`cop-working-r6`) keeps the 27F
//! stop at 5-1 ([`CHAPTER_FIVE_ABSENT_NOTE`], the 27F text).
//!
//! A catalog without the chapter 4 zones (`cop-working-r5`) keeps the 27E
//! stop at 4-1 ([`CHAPTER_FOUR_ABSENT_NOTE`], the 27E text).
//!
//! A catalog without the chapter 2 zones (`cop-working-r3`) keeps the 27C
//! stop at 2-3 ([`CHAPTER_TWO_ABSENT_NOTE`]), as one without the Spires keeps
//! the 27B stop at 1-3, and one without the chapter 3 zones
//! (`cop-working-r4`) keeps the 27D stop at 3-1
//! ([`CHAPTER_THREE_ABSENT_NOTE`]). Cid, Esha'ntarl, Prishe and the Tahrongi
//! entrance are session actors like Monberaux (their zones are 84-area
//! populations), added only with the chapter 3 capability.
//!
//! Monberaux and Pherimociel are **session actors**: Upper Jeuno and Ru'Lude
//! Gardens are populations of the 84-area catalog that every existing journal
//! has visited, and their population identity is part of each saved visit, so
//! adding them to those populations would refuse every such save (and the
//! successor packager keeps predecessor rows verbatim). Like the other-nation
//! consuls (`other_nations::scene_actors`), the authority adds them to the
//! loaded area's NPCs when the Chains of Promathia policy is on, at authored
//! positions that were sampled on the baked collision floor and are re-checked
//! against it when they are added. The Safehold residents are ordinary
//! population actors (`promathia_zones::SAFEHOLD_RESIDENTS`).
use crate::key_items::KeyItems;
use crate::mission_line::{Line as _, PromathiaProgress, PROMATHIA};
use crate::promathia_zones as p;
use glam::Vec3;

/// An authored actor the authority adds to an 84-area population's NPCs when
/// the policy is on (never part of the saved population identity).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SessionActor {
    pub scene: u64,
    pub area: u16,
    /// Owned identity and row of the zone's own entity-name table.
    pub id: u32,
    pub row: u32,
    pub name: &'static str,
    /// Authored position, sampled on the baked collision floor (not decoded
    /// retail placement); re-grounded within 0.6 m when added.
    pub home: Vec3,
}
pub const UPPER_JEUNO_AREA: u16 = 244;
pub const UPPER_JEUNO_SCENE: u64 = crate::nation_mission::magicite::UPPER_JEUNO;
pub const RULUDE_AREA: u16 = 243;
pub const RULUDE_SCENE: u64 = crate::nation_mission::appointment::RULUDE;
/// Upper Jeuno, on the open floor south of Coumuna and Baudin (5.8 m from
/// the nearest resident, 20 m from the arrival).
pub const MONBERAUX: SessionActor = SessionActor {
    scene: UPPER_JEUNO_SCENE,
    area: UPPER_JEUNO_AREA,
    id: 0x010f4001,
    row: 1,
    name: "Monberaux",
    home: Vec3::new(-90., 0., 171.),
};
/// Ru'Lude Gardens, on the palace terrace east of the embassy doors (7.3 m
/// from the nearest door).
pub const PHERIMOCIEL: SessionActor = SessionActor {
    scene: RULUDE_SCENE,
    area: RULUDE_AREA,
    id: 0x010f300f,
    row: 15,
    name: "Pherimociel",
    home: Vec3::new(-23., -9.0009, -50.),
};
pub const SESSION_ACTORS: [SessionActor; 2] = [MONBERAUX, PHERIMOCIEL];
/// The Spire entrances (27C): the first "Memory Flux" row of each
/// Promyvion's owned name table (Holla row 303, Dem row 328, Mea row 319;
/// their ids run ahead of the row numbers there). Session actors like the
/// speakers, because the Promyvion populations belong to packaged catalogs
/// and saved visits; added only when the catalog carries the Spires.
/// Placements are authored on the baked collision floor of each Promyvion's
/// entry area, clear of its hostiles; retail places the Spire's gate at the
/// end of the maze.
pub const SPIRE_ENTRANCES: [SessionActor; 3] = [
    SessionActor {
        scene: crate::zilart_zones::HOLLA.scene,
        area: crate::zilart_zones::HOLLA.area,
        id: 0x01010136,
        row: 303,
        name: "Memory Flux",
        home: Vec3::new(-118., 0., -36.),
    },
    SessionActor {
        scene: crate::zilart_zones::DEM.scene,
        area: crate::zilart_zones::DEM.area,
        id: 0x0101214f,
        row: 328,
        name: "Memory Flux",
        home: Vec3::new(16., 0., 92.),
    },
    SessionActor {
        scene: crate::zilart_zones::MEA.scene,
        area: crate::zilart_zones::MEA.area,
        id: 0x01014146,
        row: 319,
        name: "Memory Flux",
        home: Vec3::new(-54., 0., 20.),
    },
];
/// The 2-5 Ancient Vows entrance (27D): the first "Spatial Displacement" of
/// Riverne - Site #A01's owned name table that this world places (row 229),
/// a population resident of that zone
/// (`promathia_zones::CHAPTER_TWO_RESIDENTS`), opening
/// `battlefield::PROMATHIA[3]` in Monarch Linn.
pub const LINN_ENTRANCE: crate::norg::Resident = p::CHAPTER_TWO_RESIDENTS[2].1;
/// The `battlefield::PROMATHIA` index of Ancient Vows.
pub const ANCIENT_VOWS_BATTLEFIELD: usize = 3;
pub const METALWORKS_AREA: u16 = 237;
pub const METALWORKS_SCENE: u64 = crate::nation_mission::journey::METALWORKS;
pub const LOWER_JEUNO_AREA: u16 = 245;
pub const LOWER_JEUNO_SCENE: u64 = crate::nation_mission::magicite::LOWER_JEUNO;
/// 3-1 (27E): Cid, Metalworks row 43, on the upper floor south of Grohm.
pub const CID: SessionActor = SessionActor {
    scene: METALWORKS_SCENE,
    area: METALWORKS_AREA,
    id: 0x010ed02b,
    row: 43,
    name: "Cid",
    home: Vec3::new(-24., 10., 12.),
};
/// 3-2 (27E): Esha'ntarl, Ru'Lude Gardens row 117, on the palace terrace
/// east of Pherimociel.
pub const ESHANTARL: SessionActor = SessionActor {
    scene: RULUDE_SCENE,
    area: RULUDE_AREA,
    id: 0x010f3076,
    row: 117,
    name: "Esha'ntarl",
    home: Vec3::new(-16., -9., -50.),
};
/// 3-4 (27E): Prishe, Lower Jeuno row 4, by the merchants' row.
pub const PRISHE: SessionActor = SessionActor {
    scene: LOWER_JEUNO_SCENE,
    area: LOWER_JEUNO_AREA,
    id: 0x010f5004,
    row: 4,
    name: "Prishe",
    home: Vec3::new(-96., 0., -164.),
};
/// The chapter 3 speakers (27E), added with the chapter 3 capability.
pub const CHAPTER_THREE_SPEAKERS: [SessionActor; 3] = [CID, ESHANTARL, PRISHE];
/// The 3-5 Darkness Named entrance (27E): an owned "???" row of Tahrongi
/// Canyon's table (row 641), a session actor on a plateau beside the typed
/// Maw passage. Which retail object opens the Maw is not decoded.
pub const MAW_ENTRANCE: SessionActor = SessionActor {
    scene: p::TAHRONGI_SCENE,
    area: p::TAHRONGI_AREA,
    id: 0x01075288,
    row: 641,
    name: "???",
    home: Vec3::new(-36., 8., -38.),
};
/// 3-3 The Road Forks entrances (27E), population residents of their zones.
pub const IVY_ENTRANCE: crate::norg::Resident = p::CHAPTER_THREE_RESIDENTS[0].1;
pub const LIOUMERE_ENTRANCE: crate::norg::Resident = p::CHAPTER_THREE_RESIDENTS[1].1;
/// The `battlefield::PROMATHIA` indices of The Road Forks (Overgrown Ivy,
/// Lioumere) and of Darkness Named.
pub const ROAD_FORKS_BATTLEFIELDS: [usize; 2] = [4, 5];
pub const DARKNESS_NAMED_BATTLEFIELD: usize = 6;
/// The chapters 6 and 7 battlefields (27I), their entrances and hosts.
pub const WARDERS_BATTLEFIELD: usize = 13;
pub const FEARED_BATTLEFIELD: usize = 14;
pub const BOGGELMANN_BATTLEFIELD: usize = 15;
pub const CRYPTONBERRY_BATTLEFIELD: usize = 16;
pub const WARRIORS_PATH_BATTLEFIELD: usize = 17;
pub const WARDERS_ENTRANCE: crate::norg::Resident = p::LATE_RESIDENTS[0].1;
pub const BOGGELMANN_ENTRANCE: crate::norg::Resident = p::LATE_RESIDENTS[1].1;
pub const CRYPTONBERRY_ENTRANCE: crate::norg::Resident = p::LATE_RESIDENTS[2].1;
pub const FEARED_ENTRANCE: crate::norg::Resident = p::LATE_RESIDENTS[3].1;
pub const WARRIORS_PATH_ENTRANCE: crate::norg::Resident = p::LATE_RESIDENTS[4].1;
pub const CARPENTERS_SCENE: u64 = p::CARPENTERS_LANDING.scene;
/// Each chapter 6 and 7 battlefield with its entrance's scene and resident.
pub const LATE_ENTRANCES: [(usize, u64, crate::norg::Resident); 5] = [
    (WARDERS_BATTLEFIELD, MISAREAUX_SCENE, WARDERS_ENTRANCE),
    (FEARED_BATTLEFIELD, SEALIONS_DEN_SCENE, FEARED_ENTRANCE),
    (BOGGELMANN_BATTLEFIELD, MISAREAUX_SCENE, BOGGELMANN_ENTRANCE),
    (
        CRYPTONBERRY_BATTLEFIELD,
        CARPENTERS_SCENE,
        CRYPTONBERRY_ENTRANCE,
    ),
    (
        WARRIORS_PATH_BATTLEFIELD,
        SEALIONS_DEN_SCENE,
        WARRIORS_PATH_ENTRANCE,
    ),
];
/// The chapter 8 battlefields (27J), their entrances and hosts: the three
/// Ru'aern trios at Al'Taieu's Rubious Crystals (west, south, east),
/// Ix'ghrah at Hu'Xzoi's Cermet Portal and the four Ix'zdei at Ru'Hmet's
/// Particle Gate.
pub const RUAERN_BATTLEFIELDS: [usize; 3] = [18, 19, 20];
pub const IXGHRAH_BATTLEFIELD: usize = 21;
pub const IXZDEI_BATTLEFIELD: usize = 22;
pub const RUBIOUS_CRYSTALS: [crate::norg::Resident; 3] = [
    p::CHAPTER_EIGHT_RESIDENTS[0].1,
    p::CHAPTER_EIGHT_RESIDENTS[1].1,
    p::CHAPTER_EIGHT_RESIDENTS[2].1,
];
pub const IXGHRAH_ENTRANCE: crate::norg::Resident = p::CHAPTER_EIGHT_RESIDENTS[3].1;
pub const IXZDEI_ENTRANCE: crate::norg::Resident = p::CHAPTER_EIGHT_RESIDENTS[4].1;
pub const AL_TAIEU_SCENE: u64 = p::AL_TAIEU.scene;
pub const HU_XZOI_SCENE: u64 = p::GRAND_PALACE_OF_HU_XZOI.scene;
pub const RU_HMET_SCENE: u64 = p::GARDEN_OF_RU_HMET.scene;
/// Each chapter 8 battlefield with its entrance's scene and resident.
pub const CHAPTER_EIGHT_ENTRANCES: [(usize, u64, crate::norg::Resident); 5] = [
    (RUAERN_BATTLEFIELDS[0], AL_TAIEU_SCENE, RUBIOUS_CRYSTALS[0]),
    (RUAERN_BATTLEFIELDS[1], AL_TAIEU_SCENE, RUBIOUS_CRYSTALS[1]),
    (RUAERN_BATTLEFIELDS[2], AL_TAIEU_SCENE, RUBIOUS_CRYSTALS[2]),
    (IXGHRAH_BATTLEFIELD, HU_XZOI_SCENE, IXGHRAH_ENTRANCE),
    (IXZDEI_BATTLEFIELD, RU_HMET_SCENE, IXZDEI_ENTRANCE),
];
/// 8-4 Dawn (27K): the authored-outcome battlefield and its entrance.
pub const DAWN_BATTLEFIELD: usize = 23;
/// 7-4's third fight (27L): Dalham in Bibiki Bay, its "???" entrance (a
/// resident of Bibiki Bay's own population) and that zone's scene.
pub const DALHAM_BATTLEFIELD: usize = 24;
pub const DALHAM_ENTRANCE: crate::norg::Resident = p::BIBIKI_RESIDENTS[0].1;
pub const BIBIKI_SCENE: u64 = p::BIBIKI_BAY.scene;
/// 5-1's fight (27O): Nunyunuwi in Pso'Xja, opened at the Stone Door (the
/// 27G session actor, which keeps speaking for the authored 5-1 stage in a
/// catalog without Pso'Xja's extended shape).
pub const NUNYUNUWI_BATTLEFIELD: usize = 25;
/// 8-4 Dawn's fight (27Q): Promathia in Empyreal Paradox, opened at the same
/// Ru'Hmet Cermet Portal ([`DAWN_ENTRANCE`]) where the catalog carries the
/// arena; the host then carries the player through
/// `promathia_zones::ParadoxPassage`.
pub const PARADOX_BATTLEFIELD: usize = 26;

/// The experience a won battlefield of `battlefield::PROMATHIA` gives
/// (LandSandBoat's value for each of its scripts; none for The Warrior's
/// Path and for the fights it has in the open field).
pub fn win_experience(index: usize) -> u32 {
    match index {
        0..=2 | SAVAGE_BATTLEFIELD | DESIRES_BATTLEFIELD | FEARED_BATTLEFIELD => 1_500,
        ANCIENT_VOWS_BATTLEFIELD
        | DARKNESS_NAMED_BATTLEFIELD
        | CENTURY_BATTLEFIELD
        | HEAD_WIND_BATTLEFIELD
        | FLAMES_BATTLEFIELD
        | IXZDEI_BATTLEFIELD => 1_000,
        DAWN_BATTLEFIELD | PARADOX_BATTLEFIELD => 2_000,
        _ => 0,
    }
}
/// Cid's last 7-3 line where Bibiki Bay is in the catalog (27L); without it
/// he keeps the 27I line that nobody can reach the Sea Monk.
pub const CID_BIBIKI_LINE: &str = "\"Three things want doing first: a monster in a Storage Compartment on Misareaux Coast, the Tonberries hiding by the water in Carpenters' Landing, and a Sea Monk called Dalham in Bibiki Bay. The way there runs south through Buburimu Peninsula.\"";
/// A Cermet Portal of The Garden of Ru'Hmet (owned row 486 of its table,
/// `0x010231ec`), the BG-Wiki way to the main Garden elevator; a session
/// actor (added only with the Dawn policy, so the r12 population and every
/// journal that visited it are unchanged) on the level ring floor just south
/// of the central tower's raised elevator platform, 22 m north of the
/// Particle Gate. Which retail portal is not decoded; the placement is
/// authored on sampled collision floor.
pub const DAWN_ENTRANCE: SessionActor = SessionActor {
    scene: RU_HMET_SCENE,
    area: crate::landscapes::GARDEN_OF_RU_HMET,
    id: 0x010231ec,
    row: 486,
    name: "Cermet Portal",
    home: Vec3::new(-420., 0., 366.),
};
/// Battle-log line of the Dawn completion (27K).
pub const DAWN_LOG: &str = "Authored outcome: Empyreal Paradox and Promathia are not in this world, so the descent and the fight are settled at the Cermet Portal. Chains of Promathia is complete.";
/// Battle-log line of the Empyreal Paradox win that completes Dawn (27Q).
pub const DAWN_FOUGHT_LOG: &str =
    "Promathia is defeated in the Empyreal Paradox. Chains of Promathia is complete.";
/// The chapter 8 teleport devices (27N), session actors added with the
/// `cop-teleports.rules` capability, in [`p::ChapterEightPassage::ALL`]
/// order: examining one carries the player one way through that typed
/// passage (`crate::teleport`). Owned identities and rows of each zone's own
/// entity-name table; retail structure from BG-Wiki ("Sealion's Den",
/// "Garden of Antiquity" and "A Fate Decided", fetched 2026-11-03):
/// Sueleen sends you from the Den to Al'Taieu, the Auroral Updraft back,
/// the Crystalline Field into the palace, and the Gate of the Gods from the
/// palace into Ru'Hmet. The two ways back from the palaces use a Particle
/// Gate of each zone's table (retail returns by warp or home point; which
/// retail gate is not decoded). Each stands by the arrival of the passage
/// that leads back, so a traveller arrives beside the device that returns
/// them. Positions are authored on sampled collision floor (`ground_points`
/// over the r15 bundles), not decoded retail placements.
pub const TELEPORT_DEVICES: [SessionActor; 6] = [
    SessionActor {
        scene: p::SEALIONS_DEN.scene,
        area: p::SEALIONS_DEN.area,
        id: 0x010200a8,
        row: 158,
        name: "Sueleen",
        home: Vec3::new(4., 152.96, 181.),
    },
    SessionActor {
        scene: p::AL_TAIEU.scene,
        area: p::AL_TAIEU.area,
        id: 0x01021206,
        row: 512,
        name: "Auroral Updraft",
        home: Vec3::new(-24., 0., -568.),
    },
    SessionActor {
        scene: p::AL_TAIEU.scene,
        area: p::AL_TAIEU.area,
        id: 0x01021202,
        row: 508,
        name: "Crystalline Field",
        home: Vec3::new(0., 10., -413.),
    },
    SessionActor {
        scene: p::GRAND_PALACE_OF_HU_XZOI.scene,
        area: p::GRAND_PALACE_OF_HU_XZOI.area,
        id: 0x0102215c,
        row: 342,
        name: "Particle Gate",
        home: Vec3::new(-24., -0.5, -384.),
    },
    SessionActor {
        scene: p::GRAND_PALACE_OF_HU_XZOI.scene,
        area: p::GRAND_PALACE_OF_HU_XZOI.area,
        id: 0x0102215b,
        row: 341,
        name: "Gate of the Gods",
        home: Vec3::new(-20., 3.875, -230.),
    },
    SessionActor {
        scene: p::GARDEN_OF_RU_HMET.scene,
        area: p::GARDEN_OF_RU_HMET.area,
        id: 0x010231cf,
        row: 457,
        name: "Particle Gate",
        home: Vec3::new(-420., 0., 212.),
    },
];
/// The device that takes passage `p`.
pub fn teleport_device(passage: p::ChapterEightPassage) -> SessionActor {
    let i = p::ChapterEightPassage::ALL
        .iter()
        .position(|q| *q == passage)
        .expect("every chapter 8 passage is listed");
    TELEPORT_DEVICES[i]
}
/// The passage whose device `actor` of `scene` is.
pub fn teleport_passage(scene: u64, actor: u32) -> Option<p::ChapterEightPassage> {
    p::ChapterEightPassage::ALL
        .into_iter()
        .zip(TELEPORT_DEVICES)
        .find(|(_, d)| d.scene == scene && d.id == actor)
        .map(|(q, _)| q)
}
/// Why device `passage` does not answer yet: the same mission gates as the
/// 27J walking links (the way to Al'Taieu after 7-5, into the palace after
/// 8-1 and into Ru'Hmet after 8-2; the ways back always answer).
pub fn teleport_blocker(passage: p::ChapterEightPassage, completed: u8) -> Option<&'static str> {
    use p::ChapterEightPassage as C;
    match passage {
        C::DenToAltaieu => (completed <= ml::WARRIORS_PATH)
            .then_some("Sueleen: \"The way to Al'Taieu has not opened to you yet.\""),
        C::AltaieuToPalace => (completed <= ml::GARDEN_OF_ANTIQUITY)
            .then_some("The Crystalline Field lies still. It does not answer you yet."),
        C::PalaceToGarden => (completed <= ml::A_FATE_DECIDED)
            .then_some("The Gate of the Gods stays sealed. It does not open to you yet."),
        C::AltaieuToDen | C::PalaceToAltaieu | C::GardenToPalace => None,
    }
}
/// The teleport devices' authored rows, checked whenever the capability is
/// enabled (27N): one per chapter 8 passage, in its source zone, in that
/// zone's owned identity range, apart from every resident and opponent of
/// that zone (identity and 3 m), and clear of the passages' walking planes
/// (so a traveller reaching for one is never turned back first).
pub fn validate_teleports() -> Result<(), String> {
    let names = [
        "Sueleen",
        "Auroral Updraft",
        "Crystalline Field",
        "Particle Gate",
        "Gate of the Gods",
        "Particle Gate",
    ];
    for ((passage, d), name) in p::ChapterEightPassage::ALL
        .into_iter()
        .zip(TELEPORT_DEVICES)
        .zip(names)
    {
        if d.scene != passage.source_scene()
            || d.area != passage.source_area()
            || d.name != name
            || (d.id >> 12) != (0x01000 | u32::from(d.area))
            || teleport_passage(d.scene, d.id) != Some(passage)
            || teleport_device(passage) != d
        {
            return Err(format!(
                "Teleport device {} drifted from its passage",
                d.name
            ));
        }
        let crowded = p::chapter_eight_residents(d.area)
            .chain(p::late_residents(d.area))
            .chain(p::chapter_four_residents(d.area))
            .map(|r| (r.id, r.home))
            .chain(
                p::field_hostiles(d.area)
                    .iter()
                    .chain(p::arena_opponents(d.area))
                    .map(|h| (h.id, h.home)),
            )
            .chain(
                [DAWN_ENTRANCE]
                    .into_iter()
                    .chain(TELEPORT_DEVICES.into_iter().filter(|o| *o != d))
                    .filter(|o| o.scene == d.scene)
                    .map(|o| (o.id, o.home)),
            )
            .any(|(id, home)| id == d.id || home.distance(d.home) < 3.);
        if crowded {
            return Err(format!("Teleport device {} crowds an actor", d.name));
        }
        for q in p::ChapterEightPassage::touching(d.scene).filter(|q| q.source_scene() == d.scene) {
            let e = q.exit();
            let (along, across) = match e.axis {
                crate::norg::Axis::X => (d.home.x, d.home.z),
                crate::norg::Axis::Z => (d.home.z, d.home.x),
            };
            let window = across >= e.lateral[0] - 1. && across <= e.lateral[1] + 1.;
            if window && (along - e.plane).abs() < 4. {
                return Err(format!(
                    "Teleport device {} stands on a walking plane",
                    d.name
                ));
            }
        }
    }
    Ok(())
}
/// What a teleport device says (27N).
fn teleport_pages(cx: Context, passage: p::ChapterEightPassage) -> Vec<String> {
    use p::ChapterEightPassage as C;
    if let Some(blocked) = teleport_blocker(passage, cx.progress.completed()) {
        return vec![blocked.to_owned()];
    }
    let line = match passage {
        C::DenToAltaieu => "Sueleen nods. \"Al'Taieu awaits. I will send you across.\"",
        C::AltaieuToDen => "The Auroral Updraft rises in a red pillar of light. It will carry you back to Sealion's Den.",
        C::AltaieuToPalace => "The Crystalline Field hums. It will carry you into the Grand Palace of Hu'Xzoi.",
        C::PalaceToAltaieu => "The Particle Gate shimmers. It will carry you out to the causeway of Al'Taieu.",
        C::PalaceToGarden => "The Gate of the Gods stands open. It will carry you into The Garden of Ru'Hmet.",
        C::GardenToPalace => "The Particle Gate shimmers. It will carry you back to the Grand Palace of Hu'Xzoi.",
    };
    vec![line.to_owned()]
}
/// Rise of the Zilart's epilogue (27K, documentation and checks only):
/// `mission_line::ZILART` indices of Storms of Fate, Shadows of the
/// Departed, Apocalypse Nigh and The Last Verse (steps 18 to 21). Their gate
/// never references this line.
pub const ZILART_EPILOGUE: [u8; 4] = [17, 18, 19, 20];
/// The Last Verse (Zilart Mission 18 and Promathia 8-5 on BG-Wiki): Rise of
/// the Zilart's step 21, the shared finale; this line has no 8-5 step.
pub const ZILART_LAST_VERSE: u8 = 20;
/// 6-1 and 7-2 (27I): Upper Jeuno's `Door:"Marble Bridge"` (owned row 99),
/// a session actor drawn as an object on the open floor west of Monberaux.
/// Which retail door is not decoded; the placement is authored.
pub const MARBLE_BRIDGE_DOOR: SessionActor = SessionActor {
    scene: UPPER_JEUNO_SCENE,
    area: UPPER_JEUNO_AREA,
    id: 0x010f4063,
    row: 99,
    name: "Door:\"Marble Bridge\"",
    // The door's own place (the client's region record of `_6s1`).
    home: Vec3::new(-97.989, 0.2, 90.756),
};
pub const SELBINA_AREA: u16 = 248;
pub const SELBINA_SCENE: u64 = crate::support_job::SELBINA;
/// 6-3 (27I): Mathilde's Son, Selbina row 27, a session actor beside his
/// mother in the weavers' house, drawn as a figure. Retail's speaker is
/// Mathilde (row 26), but she is already a population actor of another
/// feature here (a Riding on the Clouds clue), so she is left alone and her
/// son speaks for her.
pub const MATHILDES_SON: SessionActor = SessionActor {
    scene: SELBINA_SCENE,
    area: SELBINA_AREA,
    id: 0x010f801c,
    row: 27,
    name: "Mathilde's Son",
    home: Vec3::new(14., 14.712, 92.),
};
/// The session actors the chapters 6 and 7 capability adds (27I).
pub const CHAPTERS_SIX_SEVEN_SESSION_ACTORS: [SessionActor; 2] =
    [MARBLE_BRIDGE_DOOR, MATHILDES_SON];
/// What the battle log calls a battlefield's entrance.
pub fn entrance_name(index: usize) -> &'static str {
    if let Some((_, _, r)) = LATE_ENTRANCES
        .iter()
        .chain(&CHAPTER_EIGHT_ENTRANCES)
        .find(|(i, _, _)| *i == index)
    {
        return r.name;
    }
    match index {
        DAWN_BATTLEFIELD | PARADOX_BATTLEFIELD => DAWN_ENTRANCE.name,
        DALHAM_BATTLEFIELD => DALHAM_ENTRANCE.name,
        NUNYUNUWI_BATTLEFIELD => STONE_DOOR.name,
        CENTURY_BATTLEFIELD => CENTURY_ENTRANCE.name,
        HEAD_WIND_BATTLEFIELD => HEAD_WIND_ENTRANCE.name,
        FLAMES_BATTLEFIELD => FLAMES_ENTRANCE.name,
        ANCIENT_VOWS_BATTLEFIELD => LINN_ENTRANCE.name,
        4 => IVY_ENTRANCE.name,
        5 => LIOUMERE_ENTRANCE.name,
        DARKNESS_NAMED_BATTLEFIELD => MAW_ENTRANCE.name,
        SAVAGE_BATTLEFIELD => SAVAGE_ENTRANCE.name,
        WORSHIP_BATTLEFIELD => WORSHIP_ENTRANCE.name,
        _ => "Memory Flux",
    }
}
/// The `battlefield::PROMATHIA` index whose entrance `actor` is in `scene`.
pub fn entrance_battlefield(scene: u64, actor: u32) -> Option<usize> {
    SPIRE_ENTRANCES
        .iter()
        .position(|a| a.scene == scene && a.id == actor)
        .or((scene == p::RIVERNE_A01.scene && actor == LINN_ENTRANCE.id)
            .then_some(ANCIENT_VOWS_BATTLEFIELD))
        .or(
            (scene == p::CARPENTERS_LANDING.scene && actor == IVY_ENTRANCE.id)
                .then_some(ROAD_FORKS_BATTLEFIELDS[0]),
        )
        .or(
            (scene == p::ATTOHWA_CHASM.scene && actor == LIOUMERE_ENTRANCE.id)
                .then_some(ROAD_FORKS_BATTLEFIELDS[1]),
        )
        .or((scene == MAW_ENTRANCE.scene && actor == MAW_ENTRANCE.id)
            .then_some(DARKNESS_NAMED_BATTLEFIELD))
        .or(
            (scene == SAVAGE_ENTRANCE.scene && actor == SAVAGE_ENTRANCE.id)
                .then_some(SAVAGE_BATTLEFIELD),
        )
        .or((scene == SACRARIUM_SCENE && actor == WORSHIP_ENTRANCE.id)
            .then_some(WORSHIP_BATTLEFIELD))
        .or((scene == VAHZL_SCENE && actor == VAHZL_ENTRANCE.id).then_some(DESIRES_BATTLEFIELD))
        .or((scene == OLDTON_SCENE && actor == CENTURY_ENTRANCE.id).then_some(CENTURY_BATTLEFIELD))
        .or((scene == BONEYARD_SCENE && actor == HEAD_WIND_ENTRANCE.id)
            .then_some(HEAD_WIND_BATTLEFIELD))
        .or((scene == BEARCLAW_SCENE && actor == FLAMES_ENTRANCE.id).then_some(FLAMES_BATTLEFIELD))
        .or((scene == DAWN_ENTRANCE.scene && actor == DAWN_ENTRANCE.id).then_some(DAWN_BATTLEFIELD))
        .or((scene == BIBIKI_SCENE && actor == DALHAM_ENTRANCE.id).then_some(DALHAM_BATTLEFIELD))
        .or((scene == PSOXJA_SCENE && actor == STONE_DOOR.id).then_some(NUNYUNUWI_BATTLEFIELD))
        .or(LATE_ENTRANCES
            .iter()
            .chain(&CHAPTER_EIGHT_ENTRANCES)
            .find(|(_, s, r)| *s == scene && r.id == actor)
            .map(|(i, _, _)| *i))
}
/// 4-1 Sheltering Doubt (27F): a Walnut Door of the Tavnazian Safehold (owned
/// row 19 of its table), a session actor on the upper ring south of the
/// residents. The Safehold population belongs to earlier stages' saved
/// visits, so it is not added there. Which retail door is not decoded.
pub const WALNUT_DOOR: SessionActor = SessionActor {
    scene: SAFEHOLD_SCENE,
    area: p::TAVNAZIAN_SAFEHOLD.area,
    id: 0x0101a014,
    row: 19,
    name: "Walnut Door",
    home: Vec3::new(12., 36., -16.),
};
/// The 4-2 The Savage entrance (27F): Misareaux Coast's Dilapidated Gate
/// (owned row 312), a session actor on the upper terrace beside the typed
/// Savage passage.
pub const SAVAGE_ENTRANCE: SessionActor = SessionActor {
    scene: MISAREAUX_SCENE,
    area: p::MISAREAUX_COAST.area,
    id: 0x0101913f,
    row: 312,
    name: "Dilapidated Gate",
    home: Vec3::new(121., 24., -2.),
};
/// The chapter 4 session actors (27F), added with the chapter 4 capability.
pub const CHAPTER_FOUR_SESSION_ACTORS: [SessionActor; 2] = [WALNUT_DOOR, SAVAGE_ENTRANCE];
/// 4-3 The Secrets of Worship's entrance (27F), a Sacrarium resident.
pub const WORSHIP_ENTRANCE: crate::norg::Resident = p::CHAPTER_FOUR_RESIDENTS[0].1;
/// 4-4 Slanderous Utterings (27F): Prishe, a Sealion's Den resident.
pub const DEN_PRISHE: crate::norg::Resident = p::CHAPTER_FOUR_RESIDENTS[1].1;
pub const SACRARIUM_SCENE: u64 = p::SACRARIUM.scene;
pub const SEALIONS_DEN_SCENE: u64 = p::SEALIONS_DEN.scene;
/// The `battlefield::PROMATHIA` indices of The Savage and The Secrets of
/// Worship.
pub const SAVAGE_BATTLEFIELD: usize = 7;
pub const WORSHIP_BATTLEFIELD: usize = 8;
/// 5-1 The Enduring Tumult of War (27G): a Stone Door of Pso'Xja (owned row
/// 357 of its table), a session actor at the east end of an upper corridor
/// beside the typed passage to Promyvion - Vahzl. The Pso'Xja population
/// belongs to earlier stages' saved visits, so it is not added there. Which
/// retail door Nunyunuwi guards is not decoded.
pub const STONE_DOOR: SessionActor = SessionActor {
    scene: p::PSOXJA.scene,
    area: p::PSOXJA.area,
    id: 0x0100916d,
    row: 357,
    name: "Stone Door",
    home: Vec3::new(20., 0., 72.),
};
/// The chapter 5 session actors (27G), added with the chapter 5 capability.
pub const CHAPTER_FIVE_SESSION_ACTORS: [SessionActor; 1] = [STONE_DOOR];
/// 5-2 Desires of Emptiness' entrance (27G), Promyvion - Vahzl's Memory Flux
/// (a resident of that zone).
pub const VAHZL_ENTRANCE: crate::norg::Resident = p::CHAPTER_FIVE_RESIDENTS[0].1;
pub const VAHZL_SCENE: u64 = p::PROMYVION_VAHZL.scene;
pub const PSOXJA_SCENE: u64 = p::PSOXJA.scene;
/// The `battlefield::PROMATHIA` index of Desires of Emptiness.
pub const DESIRES_BATTLEFIELD: usize = 9;
pub const JUSTINIUS: u32 = p::SAFEHOLD_RESIDENTS[0].id;
pub const DESPACHIAIRE: u32 = p::SAFEHOLD_RESIDENTS[1].id;
pub const SAFEHOLD_SCENE: u64 = p::TAVNAZIAN_SAFEHOLD.scene;
pub const IRON_GATE: u32 = p::CHAPTER_TWO_RESIDENTS[1].1.id;
pub const ULMIA: u32 = p::CHAPTER_TWO_RESIDENTS[0].1.id;
pub const PHOMIUNA_SCENE: u64 = p::PHOMIUNA_AQUEDUCTS.scene;
pub const MISAREAUX_SCENE: u64 = p::MISAREAUX_COAST.scene;

/// 5-3 Three Paths, Louverance's path (27H): Louverance (Oldton
/// Movalpolos), the Moblin Showman (Newton Movalpolos) and the Rusty Lever
/// (the A Century of Hardship entrance), residents of those zones.
pub const LOUVERANCE: crate::norg::Resident = p::LOUVERANCE_RESIDENTS[0].1;
pub const CENTURY_ENTRANCE: crate::norg::Resident = p::LOUVERANCE_RESIDENTS[1].1;
pub const MOBLIN_SHOWMAN: crate::norg::Resident = p::LOUVERANCE_RESIDENTS[2].1;
pub const OLDTON_SCENE: u64 = p::OLDTON_MOVALPOLOS.scene;
pub const NEWTON_SCENE: u64 = p::NEWTON_MOVALPOLOS.scene;
/// The `battlefield::PROMATHIA` index of A Century of Hardship.
pub const CENTURY_BATTLEFIELD: usize = 10;
/// The 5-3 Three Paths step.
pub const THREE_PATHS: u8 = crate::mission_line::THREE_PATHS;

/// The three paths of 5-3 (27H, 27H2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PathName {
    Louverance,
    Tenzen,
    Ulmia,
}

/// 27H2 hub zones of Tenzen's and Ulmia's paths (84-area catalog zones).
pub const SOUTHERN_SANDORIA_AREA: u16 = 230;
pub const SOUTHERN_SANDORIA_SCENE: u64 = crate::campaign::SOUTHERN_SAN_DORIA;
pub const NORTHERN_SANDORIA_AREA: u16 = 231;
pub const NORTHERN_SANDORIA_SCENE: u64 = crate::nation_mission::NORTHERN_SCENE;
pub const WINDURST_WALLS_AREA: u16 = 239;
pub const WINDURST_WALLS_SCENE: u64 = 0x3452_d978_469f_9ab1;
pub const LA_THEINE_AREA: u16 = 102;
pub const LA_THEINE_SCENE: u64 = crate::zilart_zones::LA_THEINE_SCENE;
pub const BATALLIA_AREA: u16 = 105;
pub const BATALLIA_SCENE: u64 = crate::nation_mission::finale::rank_ten::BATALLIA;
pub const LOWER_DELKFUTT_AREA: u16 = 184;
pub const LOWER_DELKFUTT_SCENE: u64 = crate::nation_mission::appointment::LOWER;

/// Ulmia's path speakers (27H2): Hinaree (Southern San d'Oria row 95, on
/// the manor floor), Chasalvige (Northern San d'Oria row 24, by the
/// cathedral) and Yoran-Oran (Windurst Walls row 28, on the upper ring),
/// session actors like Monberaux (their zones are 84-area populations),
/// drawn as figures. Retail's Kerutoto (Windurst Waters) step is collapsed
/// into Chasalvige's: the owned Kerutoto (row 47) is already a population
/// actor of another feature there, so she is left alone.
pub const HINAREE: SessionActor = SessionActor {
    scene: SOUTHERN_SANDORIA_SCENE,
    area: SOUTHERN_SANDORIA_AREA,
    id: 0x010e605f,
    row: 95,
    name: "Hinaree",
    home: Vec3::new(-111., -1., -42.),
};
pub const CHASALVIGE: SessionActor = SessionActor {
    scene: NORTHERN_SANDORIA_SCENE,
    area: NORTHERN_SANDORIA_AREA,
    id: 0x010e7018,
    row: 24,
    name: "Chasalvige",
    home: Vec3::new(4., 0., -16.),
};
pub const YORAN_ORAN: SessionActor = SessionActor {
    scene: WINDURST_WALLS_SCENE,
    area: WINDURST_WALLS_AREA,
    id: 0x010ef01c,
    row: 28,
    name: "Yoran-Oran",
    home: Vec3::new(9., 16., 126.),
};
pub const ULMIA_SPEAKERS: [SessionActor; 3] = [HINAREE, CHASALVIGE, YORAN_ORAN];
/// Tenzen's path objects (27H2), session actors drawn as object markers: a
/// "???" of La Theine Plateau (row 570, Carbuncle's), the Avatar Gate of
/// Pso'Xja (row 422), a "???" of Batallia Downs (row 513, the Delkfutt
/// recognition device) and a Cermet Door of Lower Delkfutt's Tower (row 272;
/// row 271 is the nation line's shortcut door there). Which retail objects
/// these are is not decoded; placements are authored.
pub const CARBUNCLE_ROCK: SessionActor = SessionActor {
    scene: LA_THEINE_SCENE,
    area: LA_THEINE_AREA,
    id: 0x0106623d,
    row: 570,
    name: "???",
    home: Vec3::new(-557., -0.1, 674.),
};
pub const AVATAR_GATE: SessionActor = SessionActor {
    scene: p::PSOXJA.scene,
    area: p::PSOXJA.area,
    id: 0x010091ba,
    row: 422,
    name: "Avatar Gate",
    home: Vec3::new(-10., 0., 40.),
};
pub const ACACIA_ROCK: SessionActor = SessionActor {
    scene: BATALLIA_SCENE,
    area: BATALLIA_AREA,
    id: 0x01069209,
    row: 513,
    name: "???",
    home: Vec3::new(-424., 7.2, -238.),
};
pub const CERMET_DOOR: SessionActor = SessionActor {
    scene: LOWER_DELKFUTT_SCENE,
    area: LOWER_DELKFUTT_AREA,
    id: 0x010b8115,
    row: 272,
    name: "Cermet Door",
    home: Vec3::new(420., 0., 28.),
};
pub const TENZEN_OBJECTS: [SessionActor; 4] =
    [CARBUNCLE_ROCK, AVATAR_GATE, ACACIA_ROCK, CERMET_DOOR];
/// Every session actor the three-paths capability adds (27H2).
pub const THREE_PATHS_SESSION_ACTORS: [SessionActor; 7] = [
    HINAREE,
    CHASALVIGE,
    YORAN_ORAN,
    CARBUNCLE_ROCK,
    AVATAR_GATE,
    ACACIA_ROCK,
    CERMET_DOOR,
];

/// 5-3 Ulmia's path battlefields (27H2): Head Wind in Boneyard Gully,
/// opened at its Dark Miasma, then Flames for the Dead in Bearclaw Pinnacle,
/// opened at its Wind Pillar, both residents of those zones.
pub const HEAD_WIND_BATTLEFIELD: usize = 11;
pub const FLAMES_BATTLEFIELD: usize = 12;
pub const FLAMES_ENTRANCE: crate::norg::Resident = p::ULMIA_RESIDENTS[0].1;
pub const HEAD_WIND_ENTRANCE: crate::norg::Resident = p::ULMIA_RESIDENTS[1].1;
pub const BEARCLAW_SCENE: u64 = p::BEARCLAW_PINNACLE.scene;
pub const BONEYARD_SCENE: u64 = p::BONEYARD_GULLY.scene;

/// A talk on one of 5-3's paths (27H): it sets its COP1 branch bit once,
/// after the bits it needs, while 5-3 is current. It completes no step,
/// except that the talk setting the last path bit completes 5-3 (27H2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PathStage {
    pub path: PathName,
    /// The branch bit this talk sets.
    pub bit: u16,
    /// Bits that must already be set.
    pub needs: u16,
    pub scene: u64,
    pub actor: u32,
    /// Spoken while this talk is due.
    pub prompt: &'static str,
    /// Spoken before it is due (5-3 not reached, or an earlier talk open).
    pub early: &'static str,
    /// The authored "cutscene" text, repeated after the talk.
    pub dialogue: &'static [&'static str],
    /// Short battle-log line recorded once, when the bit is set.
    pub log: &'static str,
}
use crate::mission_line as ml;
pub const PATH_STAGES: [PathStage; 12] = [
    PathStage {
        path: PathName::Louverance,
        bit: ml::LOUVERANCE_MET,
        needs: 0,
        scene: OLDTON_SCENE,
        actor: LOUVERANCE.id,
        prompt: "Louverance turns from the rail. \"The light of Vahzl is about you. Then you know the paths have parted.\"",
        early: "Louverance studies the shafts below and does not turn round.",
        dialogue: &[
            "\"Three of us went three ways: Tenzen, Ulmia and I. My road runs through these mines.\"",
            "\"The moblins sealed Mine Shaft #2716. What I seek lies below, and its Rusty Lever will not move without its operating lever.\"",
            "\"The moblins of Newton Movalpolos keep that lever. Their showman trades in such things. Bring it to the Rusty Lever on this bridge.\"",
        ],
        log: "On Oldton Movalpolos's north bridge Louverance sends you to Newton Movalpolos for the shaft's operating lever.",
    },
    PathStage {
        path: PathName::Louverance,
        bit: ml::LOUVERANCE_LEVER,
        needs: ml::LOUVERANCE_MET,
        scene: NEWTON_SCENE,
        actor: MOBLIN_SHOWMAN.id,
        prompt: "The Moblin Showman bows with a flourish. \"Mine Shaft lever? Showman has. Showman gives, you go down, you not come back. Good show!\"",
        early: "The Moblin Showman juggles three rusty bolts and ignores you.",
        dialogue: &[
            "The Moblin Showman hands you a heavy iron handle stamped #2716: the shaft's operating lever.",
            "\"Old ones in the shaft not like visitors. Five of them. Big one too.\"",
            "Take it back to the Rusty Lever on Oldton Movalpolos's north bridge.",
        ],
        log: "In Newton Movalpolos the Moblin Showman hands over the operating lever of Mine Shaft #2716.",
    },
    // Tenzen's path (27H2): BG-Wiki's "The Pursuit of Paradise".
    PathStage {
        path: PathName::Tenzen,
        bit: ml::TENZEN_CARBUNCLE,
        needs: 0,
        scene: LA_THEINE_SCENE,
        actor: CARBUNCLE_ROCK.id,
        prompt: "A small blue light flickers over the rocks: Carbuncle, watching you. \"You carry the light of Vahzl. The man from the far east passed this way.\"",
        early: "Something small and blue darts out of sight behind the rocks.",
        dialogue: &[
            "\"The samurai Tenzen seeks the gate of the avatars. It lies at the bottom of Pso'Xja, past its sixteen Stone Doors.\"",
            "\"The doors are watched by gargoyles. Follow him if you would know what he knows.\"",
            "Go to Pso'Xja by Beaucedine Glacier and seek its Avatar Gate.",
        ],
        log: "At a \"???\" on La Theine Plateau Carbuncle sends you after Tenzen to Pso'Xja's Avatar Gate.",
    },
    PathStage {
        path: PathName::Tenzen,
        bit: ml::TENZEN_SPIRAL,
        needs: ml::TENZEN_CARBUNCLE,
        scene: PSOXJA_SCENE,
        actor: AVATAR_GATE.id,
        prompt: "The Avatar Gate stands at the foot of a long spiral of Stone Doors. The way down is open.",
        early: "A sealed Avatar Gate, carved with the signs of the avatars.",
        dialogue: &[
            "Door after door grinds open on the way down; behind each, a gargoyle wakes. One by one they crumble under your blows.",
            "At the Avatar Gate Tenzen is waiting. \"So the light of Vahzl led you here too. This gate will not open for me.\"",
            "\"In Jeuno a physician named Monberaux knows more of the girl than he says. Ask him.\"",
        ],
        log: "Past Pso'Xja's Stone Doors and their gargoyles you find Tenzen at the Avatar Gate; he points you to Monberaux.",
    },
    PathStage {
        path: PathName::Tenzen,
        bit: ml::TENZEN_ENVELOPE,
        needs: ml::TENZEN_SPIRAL,
        scene: UPPER_JEUNO_SCENE,
        actor: MONBERAUX.id,
        prompt: "Monberaux sighs. \"Tenzen sent you. I thought he might.\"",
        early: "Monberaux is tending his patients.",
        dialogue: &[
            "\"I wrote down what I know of the girl, and what I fear. Take this to Pherimociel in Ru'Lude Gardens.\"",
            "Monberaux hands you a sealed envelope.",
        ],
        log: "In Upper Jeuno Monberaux hands you a sealed envelope for Pherimociel.",
    },
    PathStage {
        path: PathName::Tenzen,
        bit: ml::TENZEN_BRANDED,
        needs: ml::TENZEN_ENVELOPE,
        scene: RULUDE_SCENE,
        actor: PHERIMOCIEL.id,
        prompt: "Pherimociel takes Monberaux's envelope and reads it twice.",
        early: "Pherimociel awaits word from the Spires.",
        dialogue: &[
            "\"So the brand is spreading. The Emptiness marks those who come too close to it.\"",
            "\"Delkfutt's Tower answers to a recognition device, hidden in Batallia Downs near the old acacia. Find it, and open the tower's Cermet Door.\"",
        ],
        log: "In Ru'Lude Gardens Pherimociel reads Monberaux's envelope and sends you to Batallia Downs.",
    },
    PathStage {
        path: PathName::Tenzen,
        bit: ml::TENZEN_DEVICE,
        needs: ml::TENZEN_BRANDED,
        scene: BATALLIA_SCENE,
        actor: ACACIA_ROCK.id,
        prompt: "Something glints in the roots by the acacia.",
        early: "A gnarled root by the acacia. Nothing here.",
        dialogue: &[
            "Buried in the roots is a small device of old metal: the Delkfutt recognition device.",
            "Take it to the Cermet Door of Lower Delkfutt's Tower.",
        ],
        log: "Near the acacia in Batallia Downs you dig up the Delkfutt recognition device.",
    },
    PathStage {
        path: PathName::Tenzen,
        bit: ml::TENZEN_IDOL,
        needs: ml::TENZEN_DEVICE,
        scene: LOWER_DELKFUTT_SCENE,
        actor: CERMET_DOOR.id,
        prompt: "The recognition device hums against the Cermet Door.",
        early: "A Cermet Door. It does not move.",
        dialogue: &[
            "The Cermet Door answers the device, and a Disaster Idol lurches out of the dark, its spells crackling across the hall.",
            "Blow by blow the idol cracks. When it falls the door stands open on a tower record of the Zilart.",
            "The record speaks of the gate below Pso'Xja and of what it keeps. Return to the Avatar Gate.",
        ],
        log: "At the Cermet Door of Lower Delkfutt's Tower you overcome the Disaster Idol.",
    },
    PathStage {
        path: PathName::Tenzen,
        bit: ml::TENZEN_PATH,
        needs: ml::TENZEN_IDOL,
        scene: PSOXJA_SCENE,
        actor: AVATAR_GATE.id,
        prompt: "The Avatar Gate glows faintly as you approach, as if it knows the record you read.",
        early: "A sealed Avatar Gate, carved with the signs of the avatars.",
        dialogue: &[
            "Tenzen bows. \"The compass guides us both, then. My road ends here for now; yours goes on.\"",
            "\"When Louverance and Ulmia have walked theirs too, the three paths will meet again.\"",
        ],
        log: "At Pso'Xja's Avatar Gate Tenzen's path is walked.",
    },
    // Ulmia's path (27H2): BG-Wiki's "Where Messengers Gather".
    PathStage {
        path: PathName::Ulmia,
        bit: ml::ULMIA_HINAREE,
        needs: 0,
        scene: SOUTHERN_SANDORIA_SCENE,
        actor: HINAREE.id,
        prompt: "Hinaree looks up from her papers. \"You know Ulmia? She came through San d'Oria asking after a girl with silver hair.\"",
        early: "Hinaree is busy with the manor's papers.",
        dialogue: &[
            "\"She went to the cathedral first. Chasalvige in the Manuscript Room may know where she went from there.\"",
        ],
        log: "In Southern San d'Oria Hinaree sends you after Ulmia to the cathedral's Manuscript Room.",
    },
    PathStage {
        path: PathName::Ulmia,
        bit: ml::ULMIA_CHASALVIGE,
        needs: ml::ULMIA_HINAREE,
        scene: NORTHERN_SANDORIA_SCENE,
        actor: CHASALVIGE.id,
        prompt: "Chasalvige closes a heavy manuscript. \"The singer from Tavnazia? She read here for days.\"",
        early: "Chasalvige is absorbed in a manuscript.",
        dialogue: &[
            "\"She was looking for the old songs of the Mothercrystals. She left for Windurst with a silver-haired girl.\"",
            "\"The Rhinostery sent them on to the Star Sibyl's minister: Yoran-Oran, in Windurst Walls.\"",
        ],
        log: "In Northern San d'Oria Chasalvige tells you Ulmia left for Windurst and Yoran-Oran.",
    },
    PathStage {
        path: PathName::Ulmia,
        bit: ml::ULMIA_YORAN,
        needs: ml::ULMIA_CHASALVIGE,
        scene: WINDURST_WALLS_SCENE,
        actor: YORAN_ORAN.id,
        prompt: "Yoran-Oran strokes his chin. \"Ulmia? Yes, yes. She asked after the Shikaree hunters.\"",
        early: "Yoran-Oran is lost in thought.",
        dialogue: &[
            "\"Three Mithra hunters, Shikaree X, Y and Z, hunt whoever carries the brand of the Emptiness. Ulmia went to stop them.\"",
            "\"They wait in Boneyard Gully, off Attohwa Chasm. Find the Dark Miasma there.\"",
            "\"And then the snows of Uleguerand: a Wind Pillar in Bearclaw Pinnacle, where something burns that should not.\"",
        ],
        log: "In Windurst Walls Yoran-Oran sends you to Boneyard Gully and Bearclaw Pinnacle.",
    },
];
/// Whether a path's talks and battlefields are in the catalog: Louverance's
/// with its zones (27H), Tenzen's and Ulmia's with the three-paths
/// capability (27H2).
pub fn path_reachable(reach: Reach, path: PathName) -> bool {
    match path {
        PathName::Louverance => reach.louverance,
        PathName::Tenzen | PathName::Ulmia => reach.three_paths,
    }
}
/// The path talk due at `actor` in `scene`, if it is that talk's speaker and
/// the talk is due now.
pub fn path_due(progress: PromathiaProgress, scene: u64, actor: u32) -> Option<&'static PathStage> {
    PATH_STAGES.iter().find(|s| {
        s.scene == scene
            && s.actor == actor
            && progress.completed() == THREE_PATHS
            && progress.has(s.needs)
            && !progress.has(s.bit)
    })
}
/// The path talk an actor speaks for: the one due, else the last one walked,
/// else its first (the Avatar Gate has two).
fn path_stage(progress: PromathiaProgress, scene: u64, actor: u32) -> Option<&'static PathStage> {
    let mine = || {
        PATH_STAGES
            .iter()
            .filter(move |s| s.scene == scene && s.actor == actor)
    };
    path_due(progress, scene, actor)
        .or_else(|| mine().rfind(|s| progress.has(s.bit)))
        .or_else(|| mine().next())
}
/// Whether `bits` hold every branch bit of 5-3's path talks in order (each
/// talk's bit only after those it needs).
pub fn path_bits_in_order(bits: u16) -> bool {
    PATH_STAGES
        .iter()
        .all(|s| bits & s.bit == 0 || bits & s.needs == s.needs)
}

/// Steps whose content is not in this build (the line stops cleanly there).
/// None from 27K: 8-4 Dawn is an authored outcome (27J stopped at Dawn and
/// 27I at 8-1 Garden of Antiquity, which catalogs without the Dawn policy or
/// the chapter 8 zones still do).
pub const UNAVAILABLE: [u8; 0] = [];
/// 8-4 Dawn, the 27J stop, the authored outcome of 27K.
pub const DAWN: u8 = crate::mission_line::DAWN;
/// Said while the line waits at Dawn in a catalog without the Dawn policy
/// (the 27J `cop-working-r12` shape; its text is the 27J stop's).
pub const DAWN_NOTE: &str = "Chains of Promathia continues with Dawn: its battlefield in Empyreal Paradox is not in this world yet.";
/// 6-1 For Whom the Verse is Sung, the 27H2 stop (played from 27I).
pub const FOR_WHOM_THE_VERSE: u8 = crate::mission_line::FOR_WHOM_THE_VERSE;
/// 8-1 Garden of Antiquity, the 27I stop.
pub const GARDEN_OF_ANTIQUITY: u8 = crate::mission_line::GARDEN_OF_ANTIQUITY;
/// Said while the line waits at Garden of Antiquity in a catalog without the
/// chapter 8 zones (the 27I `cop-working-r11` shape; its text is the 27I
/// stop's).
pub const CHAPTER_EIGHT_NOTE: &str =
    "Chains of Promathia continues with Garden of Antiquity: chapter 8 is not in this world yet.";
/// Said while the line waits at For Whom the Verse is Sung in a catalog
/// without chapters 6 and 7 (the 27H2 `cop-working-r10` shape; its text is
/// the 27H2 stop's).
pub const CHAPTER_SIX_NOTE: &str =
    "Chains of Promathia continues with For Whom the Verse is Sung: chapter 6 is not in this world yet.";
/// Said while the line waits at Three Paths in a catalog without Louverance's
/// path (the 27G `cop-working-r7` shape; its text is the 27G stop's).
pub const UNAVAILABLE_NOTE: &str =
    "Chains of Promathia continues with Three Paths: its three paths are not in this world yet.";
/// Said once Louverance's path is walked in a catalog without the other two
/// paths (the 27H `cop-working-r8` shape): retail needs all three paths.
pub const PATHS_NOTE: &str = "Chains of Promathia continues with Three Paths: Louverance's path is walked; Tenzen's and Ulmia's paths are not in this world yet.";
/// Said while the line waits at The Enduring Tumult of War in a catalog
/// without the chapter 5 zones (the 27F `cop-working-r6` shape; its text is
/// the 27F stop's).
pub const CHAPTER_FIVE_ABSENT_NOTE: &str = "Chains of Promathia continues with The Enduring Tumult of War: chapter 5 is not in this world yet.";
/// The first chapter 5 step.
pub const ENDURING_TUMULT: u8 = p::ENDURING_TUMULT;
/// Said while the line waits at Sheltering Doubt in a catalog without the
/// chapter 4 zones (the 27E `cop-working-r5` shape; its text is the 27E
/// stop's).
pub const CHAPTER_FOUR_ABSENT_NOTE: &str =
    "Chains of Promathia continues with Sheltering Doubt: chapter 4 is not in this world yet.";
/// The first chapter 4 step.
pub const SHELTERING_DOUBT: u8 = p::SHELTERING_DOUBT;
/// Said while the line waits at The Call of the Wyrmking in a catalog without
/// the chapter 3 zones (the 27D `cop-working-r4` shape; its text is the 27D
/// stop's).
pub const CHAPTER_THREE_ABSENT_NOTE: &str = "Chains of Promathia continues with The Call of the Wyrmking: chapter 3 is not in this world yet.";
/// The first chapter 3 step.
pub const CALL_OF_THE_WYRMKING: u8 = 8;
/// Said while the line waits at Distant Beliefs in a catalog without the
/// chapter 2 zones (the 27C `cop-working-r3` shape).
pub const CHAPTER_TWO_ABSENT_NOTE: &str = "Chains of Promathia continues with Distant Beliefs: Phomiuna Aqueducts is not in this world yet.";
/// The first step fought or staged in the chapter 2 zones.
pub const DISTANT_BELIEFS: u8 = 5;
/// Said while the line waits at The Mothercrystals in a catalog without the
/// Spires (the 27B `cop-working-r2` shape).
pub const SPIRES_ABSENT_NOTE: &str = "Chains of Promathia continues with The Mothercrystals: the Spires of Holla, Dem and Mea are not in this catalog.";
/// The step completed by the three Spire battlefields.
pub const MOTHERCRYSTALS: u8 = p::MOTHERCRYSTALS;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stage {
    /// `mission_line::PROMATHIA` index this stage completes.
    pub step: u8,
    pub scene: u64,
    pub actor: u32,
    /// Spoken while this is the current step.
    pub prompt: &'static str,
    /// Spoken while an earlier step is still open.
    pub early: &'static str,
    /// The authored "cutscene" text, repeated until the next step completes.
    pub dialogue: &'static [&'static str],
    /// Short battle-log line recorded once, when the step completes.
    pub log: &'static str,
    /// Spoken once a later step has completed.
    pub after: &'static str,
}

pub const STAGES: [Stage; 17] = [
    Stage {
        step: 0,
        scene: UPPER_JEUNO_SCENE,
        actor: MONBERAUX.id,
        prompt: "Monberaux looks up from his patients. \"You came down from Delkfutt's Tower? Sit. Let me look at you.\"",
        early: "Monberaux is tending his patients.",
        dialogue: &[
            "\"Strange dreams, and a light below the tower... You are not the first to come to me with that story.\"",
            "\"A girl left this behind in my infirmary. I think it was meant for someone like you.\"",
            "\"The Archduke's people will want to hear of it. Speak with Pherimociel in Ru'Lude Gardens.\"",
            "Key item obtained: Mysterious Amulet.",
        ],
        log: "Monberaux entrusts you with an amulet left in his infirmary.",
        after: "Monberaux nods. \"Keep that amulet close.\"",
    },
    Stage {
        step: 1,
        scene: RULUDE_SCENE,
        actor: PHERIMOCIEL.id,
        prompt: "Pherimociel eyes the amulet you carry. \"Monberaux sent you. Very well, listen.\"",
        early: "Pherimociel is not expecting you.",
        dialogue: &[
            "\"Below the Arks of the Crags lie the Promyvions, and within them the Spires.\"",
            "\"The Mothercrystals are fading. His Grace wishes to know why.\"",
            "\"Go through the Crags to the Promyvions and climb their Spires.\"",
            "\"At the heart of each Promyvion a Memory Flux leads to its Spire. Bring back the light of all three.\"",
        ],
        log: "Pherimociel sends you below the Arks to the Promyvions.",
        after: "Pherimociel awaits word from the Spires.",
    },
    Stage {
        step: 3,
        scene: SAFEHOLD_SCENE,
        actor: JUSTINIUS,
        prompt: "Justinius steps forward. \"You came through the Meadows with the light of the Mothercrystals about you.\"",
        early: "Justinius bars the way. \"Tavnazia does not open its gates to strangers.\"",
        dialogue: &[
            "\"So the Mothercrystals sent you west. The Marquisate has waited a long time for word from the other side.\"",
            "\"This is all that is left of Tavnazia. Speak with Despachiaire; he keeps what the city remembers.\"",
        ],
        log: "Justinius admits you to the Tavnazian Safehold.",
        after: "Justinius keeps watch over the Safehold.",
    },
    Stage {
        step: 4,
        scene: SAFEHOLD_SCENE,
        actor: DESPACHIAIRE,
        prompt: "Despachiaire looks up. \"Justinius vouches for you? Then hear what became of the city.\"",
        early: "Despachiaire is busy with his records.",
        dialogue: &[
            "\"Tavnazia fell to the beastmen. Those of us who lived came down into these cliffs.\"",
            "\"The old city lies beneath us still, past the aqueducts. Few who go down return.\"",
            "\"If the Mothercrystals brought you here, the answers may be there.\"",
        ],
        log: "Despachiaire tells you of the lost city beneath the Safehold.",
        after: "Despachiaire returns to his records.",
    },
    Stage {
        step: DISTANT_BELIEFS,
        scene: PHOMIUNA_SCENE,
        actor: IRON_GATE,
        prompt: "Beyond the Iron Gate, voices carry up the aqueduct: a girl's laughter, and a harp.",
        early: "The Iron Gate is shut fast.",
        dialogue: &[
            "Beyond the bars a silver-haired girl and a young woman with a harp turn to look at you.",
            "\"More of them, come west with the Mothercrystals' light,\" the girl says, and the pair slip away into the dark.",
            "The singer, the Tavnazians say, walks the cliffs of Misareaux Coast.",
        ],
        log: "Beyond the Iron Gate in Phomiuna Aqueducts you glimpse Prishe and Ulmia.",
        after: "The Iron Gate is shut fast. The voices are gone.",
    },
    Stage {
        step: 6,
        scene: MISAREAUX_SCENE,
        actor: ULMIA,
        prompt: "Ulmia lowers her harp. \"You were in the aqueducts. Will you hear a song before you go on?\"",
        early: "Ulmia hums a melody into the sea wind.",
        dialogue: &[
            "\"This hymn is older than Tavnazia. The sea remembers it, and so does Riverne.\"",
            "\"Past this coast the land breaks into floating stone. Something there answers the song.\"",
            "\"Go on to Riverne - Site #A01. A Spatial Displacement there leads to Monarch Linn.\"",
        ],
        log: "Ulmia's song opens the way into Riverne - Site #A01.",
        after: "Ulmia plays softly, watching the sea.",
    },
    Stage {
        step: CALL_OF_THE_WYRMKING,
        scene: METALWORKS_SCENE,
        actor: CID.id,
        prompt: "Cid sets down his tools. \"Back from Tavnazia? Then you heard it too, out at Riverne.\"",
        early: "Cid is bent over a schematic and does not look up.",
        dialogue: &[
            "\"Something roared over the floating isles. The old texts call it the Wyrmking.\"",
            "\"If the dragons are stirring, Jeuno should know. The palace is in no state to listen, mind.\"",
            "\"Take word to Ru'Lude Gardens. Esha'ntarl may hear you out.\"",
        ],
        log: "Cid hears your account of Riverne and sends you to Ru'Lude Gardens.",
        after: "Cid is deep in his schematics again.",
    },
    Stage {
        step: 9,
        scene: RULUDE_SCENE,
        actor: ESHANTARL.id,
        prompt: "Esha'ntarl regards you gravely. \"Cid's messenger. Jeuno has no Archduke to receive you.\"",
        early: "Esha'ntarl is occupied with the palace's affairs.",
        dialogue: &[
            "\"With the Archduke gone, this palace is a vessel without a captain.\"",
            "\"The girl who came west with you has gone looking for answers. Her trail divides.\"",
            "\"One road runs past Jugner Forest into Carpenters' Landing; the other past Buburimu into Attohwa Chasm.\"",
            "\"Something waits at the end of each. Walk both roads.\"",
        ],
        log: "Esha'ntarl sends you down both forks of the road: Carpenters' Landing and Attohwa Chasm.",
        after: "Esha'ntarl waits for word from the two roads.",
    },
    Stage {
        step: 11,
        scene: LOWER_JEUNO_SCENE,
        actor: PRISHE.id,
        prompt: "Prishe looks you up and down. \"You walked both roads? Then you've earned a straight answer.\"",
        early: "Prishe is arguing with a merchant and waves you off.",
        dialogue: &[
            "\"Ulmia is resting. The road wore her down more than she lets on.\"",
            "\"What we're chasing has a name now. It hides in The Shrouded Maw, off Tahrongi Canyon.\"",
            "\"There's a cleft on a plateau there. Examine it, and you'll find out what Darkness is called.\"",
        ],
        log: "Prishe points you to The Shrouded Maw in Tahrongi Canyon.",
        after: "Prishe grins. \"Still standing? Good.\"",
    },
    Stage {
        step: SHELTERING_DOUBT,
        scene: SAFEHOLD_SCENE,
        actor: WALNUT_DOOR.id,
        prompt: "Behind the Walnut Door, raised voices fall silent as you knock.",
        early: "The Walnut Door is shut. Voices murmur behind it.",
        dialogue: &[
            "\"The council doubts the girl who came west with you,\" Despachiaire says. \"They say she is no Tavnazian at all.\"",
            "Prishe laughs from the corner. \"Doubt all you like. Something over the floating isles is still roaring, and it won't wait for your council.\"",
            "\"Ulmia heard it from Misareaux. Past the Dilapidated Gate the way runs through Riverne to Monarch Linn.\"",
            "\"Go to the Dilapidated Gate on Misareaux Coast. Whatever waits in the Linn, face it there.\"",
        ],
        log: "Behind a Walnut Door in the Safehold you hear the council's doubts, and of a wyrm roaring over Monarch Linn.",
        after: "The Walnut Door is shut. The council has nothing more to say to you.",
    },
    Stage {
        step: 16,
        scene: SEALIONS_DEN_SCENE,
        actor: DEN_PRISHE.id,
        prompt: "Prishe leans on the airship's rail. \"You read what they found in the Sacrarium? Then you've heard what they say about me.\"",
        early: "Prishe stares out over the sea of clouds and does not turn round.",
        dialogue: &[
            "\"Mariselle's old notes call me a heretic and worse. Half the Safehold believes it already.\"",
            "\"Let them talk. I know what I am, and I know what's waiting at the bottom of all this.\"",
            "\"Whatever comes next starts back on the mainland. Keep your blade sharp.\"",
        ],
        log: "On an airship's deck in Sealion's Den, Prishe shrugs off the slander from the Sacrarium.",
        after: "Prishe watches the clouds. \"Still here? Good.\"",
    },
    Stage {
        step: ENDURING_TUMULT,
        scene: PSOXJA_SCENE,
        actor: STONE_DOOR.id,
        prompt: "The Stone Door is scored with deep gouges. Behind it something vast and stony shifts its weight.",
        early: "A heavy Stone Door. It does not move.",
        dialogue: &[
            "The Stone Door grinds aside, and Nunyunuwi, the stone guardian of Pso'Xja's deep ways, lurches out of the dark.",
            "Blow by blow the golem cracks and slows. When the dust settles it lies in pieces across the threshold.",
            "Beyond the door a pale, drifting light waits: the way to Promyvion - Vahzl.",
            "Walk on east along the corridor into Promyvion - Vahzl, and seek its Memory Flux.",
        ],
        log: "At a Stone Door deep in Pso'Xja you overcome Nunyunuwi, and the way to Promyvion - Vahzl opens.",
        after: "The Stone Door stands open on Promyvion - Vahzl's pale light.",
    },
    // Chapters 6 and 7 (27I), BG-Wiki's order.
    Stage {
        step: FOR_WHOM_THE_VERSE,
        scene: UPPER_JEUNO_SCENE,
        actor: MARBLE_BRIDGE_DOOR.id,
        prompt: "Music drifts from behind the Marble Bridge's door: a harp, and a voice you know.",
        early: "The Marble Bridge's door is shut. The tavern is quiet.",
        dialogue: &[
            "Pherimociel's word brought you back to Jeuno: the girl was seen at the Marble Bridge.",
            "Inside, Ulmia sings the old hymn to an empty room. \"Prishe left in a hurry. Something called her back to Tavnazia.\"",
            "\"Pherimociel will want to know. Go back to Ru'Lude Gardens, and then home to the Safehold.\"",
            "Take the road to Misareaux Coast; a Dilapidated Gate there keeps something of hers.",
        ],
        log: "At the Marble Bridge in Upper Jeuno, Ulmia's song sends you back toward Tavnazia.",
        after: "The Marble Bridge's door is shut. The tavern is quiet.",
    },
    Stage {
        step: crate::mission_line::MORE_QUESTIONS,
        scene: SELBINA_SCENE,
        actor: MATHILDES_SON.id,
        prompt: "Mathilde's son sets down a bolt of cloth. \"You've come from Jeuno? Mother said someone would, about the girl.\"",
        early: "Mathilde's son is carrying cloth for his mother.",
        dialogue: &[
            "Pherimociel had more questions than answers, and in the Audience Chamber nobody would give you either.",
            "\"A silver-haired girl sailed through here with a Galka, bound for Bastok,\" he says. \"Mother remembers she asked after an airship.\"",
            "\"If it's airships she wants, the engineer Cid in the Metalworks is the man to ask.\"",
        ],
        log: "In Selbina Mathilde's son tells you the girl went on to Bastok asking after an airship.",
        after: "Mathilde's son is folding cloth by the loom.",
    },
    Stage {
        step: crate::mission_line::CHAINS_AND_BONDS,
        scene: SAFEHOLD_SCENE,
        actor: WALNUT_DOOR.id,
        prompt: "Behind the Walnut Door, a harp falls silent as you knock.",
        early: "The Walnut Door is shut. Voices murmur behind it.",
        dialogue: &[
            "The Safehold is uneasy since the deck of Sealion's Den went quiet, and in the aqueducts Louverance watches you pass without a word.",
            "Ulmia sets down her harp. \"Prishe is bound to something old: chains, and bonds she never chose.\"",
            "\"Whatever burns in the dark ahead, she will not face it alone. Go to Misareaux Coast, to the gate on the north cliffs.\"",
        ],
        log: "Behind a Walnut Door in the Safehold, Ulmia tells you of the chains that bind Prishe.",
        after: "The Walnut Door is shut. Ulmia's harp plays softly behind it.",
    },
    Stage {
        step: crate::mission_line::FLAMES_IN_THE_DARKNESS,
        scene: UPPER_JEUNO_SCENE,
        actor: MARBLE_BRIDGE_DOOR.id,
        prompt: "The Marble Bridge's door stands ajar. Someone waits inside who has been looking for you.",
        early: "The Marble Bridge's door is shut. The tavern is quiet.",
        dialogue: &[
            "From Misareaux's north gate the trail led back through Sealion's Den, where Sueleen pointed you to Jeuno, and on to the palace.",
            "In the tavern, Tenzen sets down his cup. \"The flames in the darkness are kindling. I go where the compass points.\"",
            "\"If you would follow, the trail runs through the Movalpolos mines. Ask Cid what his miners found there.\"",
        ],
        log: "At the Marble Bridge in Upper Jeuno you find Tenzen at last.",
        after: "The Marble Bridge's door is shut. Tenzen's cup stands empty on the bar.",
    },
    Stage {
        step: crate::mission_line::FIRE_IN_THE_EYES,
        scene: METALWORKS_SCENE,
        actor: CID.id,
        prompt: "Cid wipes his hands. \"You've been to Mine Shaft #2716? Then you saw it too.\"",
        early: "Cid is bent over a schematic and does not look up.",
        dialogue: &[
            "At the shaft's entrance the mine lay silent, and something had burned in the eyes of the men who worked it.",
            "\"Whatever's down there, it's waking. We need to be ready before it does.\"",
            "\"Three things want doing first: a monster in a Storage Compartment on Misareaux Coast, the Tonberries hiding by the water in Carpenters' Landing, and a Sea Monk in a cave of Bibiki Bay, which nobody can reach from here.\"",
        ],
        log: "In the Metalworks, Cid hears what you found in Mine Shaft #2716 and asks for your help.",
        after: "Cid is deep in his schematics again.",
    },
];

/// Whether battlefield `index` is fought in the chapter 2 zones (its
/// entrance and arena need that capability rather than the Spires).
pub fn needs_chapter_two(index: usize) -> bool {
    index == ANCIENT_VOWS_BATTLEFIELD
}
/// Whether battlefield `index` is fought in the chapter 3 zones (27E).
pub fn needs_chapter_three(index: usize) -> bool {
    ROAD_FORKS_BATTLEFIELDS.contains(&index) || index == DARKNESS_NAMED_BATTLEFIELD
}

/// Whether battlefield `index` is fought in the chapter 4 zones (27F).
pub fn needs_chapter_four(index: usize) -> bool {
    index == SAVAGE_BATTLEFIELD || index == WORSHIP_BATTLEFIELD
}

/// Whether battlefield `index` is fought in the chapter 5 zones (27G).
pub fn needs_chapter_five(index: usize) -> bool {
    index == DESIRES_BATTLEFIELD
}

/// Whether battlefield `index` is fought on Louverance's path (27H).
pub fn needs_louverance(index: usize) -> bool {
    index == CENTURY_BATTLEFIELD
}

/// Whether battlefield `index` is fought on Ulmia's path (27H2).
pub fn needs_ulmia(index: usize) -> bool {
    index == HEAD_WIND_BATTLEFIELD || index == FLAMES_BATTLEFIELD
}

/// Whether battlefield `index` is a chapter 6 or 7 fight (27I).
pub fn needs_chapters_six_seven(index: usize) -> bool {
    LATE_ENTRANCES.iter().any(|(i, _, _)| *i == index)
}

/// Whether battlefield `index` is a chapter 8 fight (27J).
pub fn needs_chapter_eight(index: usize) -> bool {
    CHAPTER_EIGHT_ENTRANCES.iter().any(|(i, _, _)| *i == index)
}

/// Whether battlefield `index` is 8-4 Dawn's authored outcome (27K).
pub fn needs_dawn(index: usize) -> bool {
    index == DAWN_BATTLEFIELD
}

/// Whether battlefield `index` is 8-4 Dawn's Empyreal Paradox fight (27Q).
pub fn needs_paradox(index: usize) -> bool {
    index == PARADOX_BATTLEFIELD
}

/// The Dawn battlefield the Cermet Portal opens or settles (27Q): the
/// Empyreal Paradox fight where the catalog carries it, unless the save
/// already holds the authored record open (an earlier stage's), which the
/// portal still settles; otherwise the 27K authored outcome.
pub fn dawn_index(reach: Reach, active: Option<usize>) -> usize {
    if reach.paradox() && active != Some(DAWN_BATTLEFIELD) {
        PARADOX_BATTLEFIELD
    } else {
        DAWN_BATTLEFIELD
    }
}

/// Whether battlefield `index` is fought in Bibiki Bay (27L: Dalham).
pub fn needs_bibiki(index: usize) -> bool {
    index == DALHAM_BATTLEFIELD
}

/// Whether battlefield `index` is fought in Pso'Xja's extended shape (27O:
/// Nunyunuwi).
pub fn needs_psoxja(index: usize) -> bool {
    index == NUNYUNUWI_BATTLEFIELD
}

/// Whether a stage's speaker is in the catalog: the chapter 2 stages need
/// the chapter 2 zones, the chapter 3, 4 and 5 stages their capabilities.
pub fn stage_reachable(reach: Reach, stage: &Stage) -> bool {
    if stage.step >= FOR_WHOM_THE_VERSE {
        reach.chapters_six_seven()
    } else if stage.step >= ENDURING_TUMULT {
        reach.chapter_five
    } else if stage.step >= SHELTERING_DOUBT {
        reach.chapter_four
    } else if stage.step >= CALL_OF_THE_WYRMKING {
        reach.chapter_three
    } else {
        stage.step < DISTANT_BELIEFS || reach.chapter_two
    }
}

pub fn stage(step: u8) -> Option<&'static Stage> {
    STAGES.iter().find(|s| s.step == step)
}
/// The first stage this speaker speaks for, if any.
pub fn for_actor(scene: u64, actor: u32) -> Option<&'static Stage> {
    STAGES.iter().find(|s| s.scene == scene && s.actor == actor)
}
/// Whether `actor` is one of the line's speakers (and no way into a fight and
/// no teleporter).
pub fn speaks(scene: u64, actor: u32) -> bool {
    teleport_passage(scene, actor).is_none()
        && entrance_battlefield(scene, actor).is_none()
        && (for_actor(scene, actor).is_some()
            || PATH_STAGES
                .iter()
                .any(|s| s.scene == scene && s.actor == actor))
}
/// The stage a speaker with several stages (from 27I: Cid, the Walnut Door,
/// the Marble Bridge door) speaks for now, among those the catalog
/// reaches: the one due, else the last one completed, else its first.
pub fn stage_for(
    progress: PromathiaProgress,
    reach: Reach,
    scene: u64,
    actor: u32,
) -> Option<&'static Stage> {
    let done = progress.completed();
    let mine = || {
        STAGES
            .iter()
            .filter(move |s| s.scene == scene && s.actor == actor && stage_reachable(reach, s))
    };
    mine()
        .find(|s| s.step == done)
        .or_else(|| mine().rfind(|s| s.step < done))
        .or_else(|| mine().next())
}
/// The stage the next talk would complete, if this speaker is its speaker.
pub fn due(progress: PromathiaProgress, scene: u64, actor: u32) -> Option<&'static Stage> {
    STAGES
        .iter()
        .find(|s| s.scene == scene && s.actor == actor && s.step == progress.completed())
}
/// What the catalog carries for the line (trusted capabilities).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Reach {
    /// The three Spires (27C).
    pub spires: bool,
    /// The chapter 2 zones (27D).
    pub chapter_two: bool,
    /// The chapter 3 zones and speakers (27E).
    pub chapter_three: bool,
    /// The chapter 4 zones, speakers and Ouryu (27F).
    pub chapter_four: bool,
    /// The chapter 5 zones and speaker (27G).
    pub chapter_five: bool,
    /// Louverance's path of 5-3: Oldton and Newton Movalpolos and Mine Shaft
    /// #2716 (27H).
    pub louverance: bool,
    /// Tenzen's and Ulmia's paths of 5-3: Uleguerand Range, Bearclaw
    /// Pinnacle and Boneyard Gully and the paths' session actors (27H2).
    pub three_paths: bool,
    /// Chapters 6 and 7: the extended Misareaux Coast, Carpenters' Landing
    /// and Sealion's Den populations, the Marble Bridge door and Mathilde
    /// (27I).
    pub chapters_six_seven: bool,
    /// Chapter 8: Al'Taieu, the Grand Palace of Hu'Xzoi and The Garden of
    /// Ru'Hmet (27J).
    pub chapter_eight: bool,
    /// 8-4 Dawn's authored outcome: the exact `cop-dawn.rules` policy
    /// (27K).
    pub dawn: bool,
    /// Bibiki Bay with its exact population and Buburimu Peninsula, so 7-4
    /// also needs Dalham (27L).
    pub bibiki: bool,
    /// The chapter 8 passages are talk-triggered host teleports: the exact
    /// `cop-teleports.rules` policy (27N).
    pub teleports: bool,
    /// Pso'Xja in its extended shape (field gargoyles and Nunyunuwi), so
    /// 5-1 is fought at the Stone Door (27O).
    pub psoxja: bool,
    /// Empyreal Paradox with Promathia and the exact `cop-paradox.rules`
    /// policy, so 8-4 Dawn is fought there (27Q).
    pub paradox: bool,
}
impl Reach {
    pub const ALL: Self = Self {
        spires: true,
        chapter_two: true,
        chapter_three: true,
        chapter_four: true,
        chapter_five: true,
        louverance: true,
        three_paths: true,
        chapters_six_seven: true,
        chapter_eight: true,
        dawn: true,
        bibiki: true,
        teleports: true,
        psoxja: true,
        paradox: true,
    };
    /// Whether chapters 6 and 7 are played: their capability with every
    /// earlier one (27I).
    pub fn chapters_six_seven(self) -> bool {
        self.chapters_six_seven
            && self.spires
            && self.chapter_two
            && self.chapter_three
            && self.chapter_four
            && self.chapter_five
            && self.louverance
            && self.three_paths
    }
    /// Whether chapter 8 is played: its capability with every earlier one
    /// (27J).
    pub fn chapter_eight(self) -> bool {
        self.chapter_eight && self.chapters_six_seven()
    }
    /// Whether 8-4 Dawn's authored outcome is played: its policy with
    /// chapter 8 (27K).
    pub fn dawn(self) -> bool {
        self.dawn && self.chapter_eight()
    }
    /// Whether Dalham is fought and 7-4 needs him: Bibiki Bay with chapters
    /// 6 and 7 (27L).
    pub fn bibiki(self) -> bool {
        self.bibiki && self.chapters_six_seven()
    }
    /// Whether the chapter 8 passages are teleports: their policy with
    /// chapter 8 (27N).
    pub fn teleports(self) -> bool {
        self.teleports && self.chapter_eight()
    }
    /// Whether Nunyunuwi is fought and 5-1 needs him: Pso'Xja's extended
    /// shape with chapter 5 (27O).
    pub fn psoxja(self) -> bool {
        self.psoxja && self.chapter_five
    }
    /// Whether 8-4 Dawn is fought in Empyreal Paradox: its policy and the
    /// arena with Dawn's (27Q).
    pub fn paradox(self) -> bool {
        self.paradox && self.dawn()
    }
    /// Whether battlefield `index`'s entrance and arena are in the catalog.
    pub fn battlefield(self, index: usize) -> bool {
        if needs_paradox(index) {
            self.paradox()
        } else if needs_psoxja(index) {
            self.psoxja()
        } else if needs_bibiki(index) {
            self.bibiki()
        } else if needs_dawn(index) {
            self.dawn()
        } else if needs_chapter_eight(index) {
            self.chapter_eight()
        } else if needs_chapters_six_seven(index) {
            self.chapters_six_seven()
        } else if needs_ulmia(index) {
            self.three_paths
        } else if needs_louverance(index) {
            self.louverance
        } else if needs_chapter_five(index) {
            self.chapter_five
        } else if needs_chapter_four(index) {
            self.chapter_four
        } else if needs_chapter_three(index) {
            self.chapter_three
        } else if needs_chapter_two(index) {
            self.chapter_two
        } else {
            self.spires
        }
    }
}
/// Whether the line waits at a step whose content is not in this build (or,
/// without the Spires, at The Mothercrystals; without chapter 2, at Distant
/// Beliefs).
pub fn waiting(progress: PromathiaProgress, reach: Reach) -> bool {
    note(progress, reach).is_some()
}
/// Why the line waits, if it does.
pub fn note(progress: PromathiaProgress, reach: Reach) -> Option<&'static str> {
    let done = progress.completed();
    if done == THREE_PATHS && !reach.louverance {
        Some(UNAVAILABLE_NOTE)
    } else if done == THREE_PATHS
        && !reach.three_paths
        && progress.has(crate::mission_line::LOUVERANCE_PATH)
    {
        Some(PATHS_NOTE)
    } else if done == FOR_WHOM_THE_VERSE && !reach.chapters_six_seven() {
        Some(CHAPTER_SIX_NOTE)
    } else if done == GARDEN_OF_ANTIQUITY && !reach.chapter_eight() {
        Some(CHAPTER_EIGHT_NOTE)
    } else if (done == DAWN && !reach.dawn()) || UNAVAILABLE.contains(&done) {
        Some(DAWN_NOTE)
    } else if done == MOTHERCRYSTALS && !reach.spires {
        Some(SPIRES_ABSENT_NOTE)
    } else if done == DISTANT_BELIEFS && !reach.chapter_two {
        Some(CHAPTER_TWO_ABSENT_NOTE)
    } else if done == CALL_OF_THE_WYRMKING && !reach.chapter_three {
        Some(CHAPTER_THREE_ABSENT_NOTE)
    } else if done == SHELTERING_DOUBT && !reach.chapter_four {
        Some(CHAPTER_FOUR_ABSENT_NOTE)
    } else if done == ENDURING_TUMULT && !reach.chapter_five {
        Some(CHAPTER_FIVE_ABSENT_NOTE)
    } else {
        None
    }
}
/// The current step's journal line: its name, or why the line waits.
pub fn status(progress: PromathiaProgress, reach: Reach) -> String {
    match (progress.current(), note(progress, reach)) {
        (None, _) if reach.paradox() => "Chains of Promathia: every mission is complete.".into(),
        (None, _) => {
            "Chains of Promathia: every mission is complete (Dawn was an authored outcome).".into()
        }
        (Some(step), Some(note)) => {
            format!("Chains of Promathia: {} (unavailable). {note}", step.name)
        }
        (Some(step), None) => format!("Chains of Promathia: {}.", step.name),
    }
}

/// What a speaker's pages depend on.
#[derive(Clone, Copy, Debug)]
pub struct Context {
    pub progress: PromathiaProgress,
    pub keys: KeyItems,
    /// Whether the character may take the line at all.
    pub eligible: bool,
    /// The Promathia battlefields' record.
    pub fields: crate::battlefield::Ledger<crate::mission_line::Promathia>,
    /// What the catalog carries.
    pub reach: Reach,
}

/// What the Spatial Displacement to Monarch Linn says.
fn linn_pages(cx: Context) -> Vec<String> {
    let index = ANCIENT_VOWS_BATTLEFIELD;
    let done = cx.progress.completed();
    let vows = p::ANCIENT_VOWS;
    let foes = "three Mammet-19 Epsilon";
    let line = |l: String| vec![l];
    if !cx.eligible {
        return line(
            "Only a sworn adventurer with a nation's campaign may take this mission.".into(),
        );
    }
    if done < vows {
        return line(
            "The Spatial Displacement ripples, but leads nowhere you can follow yet.".into(),
        );
    }
    if done > vows || cx.fields.won(index) {
        let mut out =
            line("The Spatial Displacement is still. Your vows at Monarch Linn are kept.".into());
        out.extend(note(cx.progress, cx.reach).map(str::to_owned));
        return out;
    }
    match cx.fields.active() {
        Some((b, _)) if b.arena == Some(p::MONARCH_LINN.area) => line(format!(
            "The Spatial Displacement draws you into Monarch Linn, where {foes} wait."
        )),
        Some(_) => line("Another battlefield holds you; finish it first.".into()),
        None => line(format!(
            "The Spatial Displacement leads to Monarch Linn. Examine it to enter the battlefield (Ancient Vows) against {foes}."
        )),
    }
}

/// What a chapter 3 battlefield entrance says (27E): the Road Forks "???"
/// and Loose Sand, and the Tahrongi entrance to The Shrouded Maw.
fn chapter_three_pages(cx: Context, index: usize) -> Vec<String> {
    let b = &crate::battlefield::PROMATHIA[index];
    let foe = b.opponents[0].name;
    let done = cx.progress.completed();
    let line = |l: String| vec![l];
    let (dormant, stilled, mission) = match index {
        4 => (
            "Ivy-choked roots knot together here. Nothing stirs yet.",
            "The roots lie still. Overgrown Ivy is gone.",
            "The Road Forks",
        ),
        5 => (
            "The Loose Sand shifts faintly. Nothing stirs beneath it yet.",
            "The sand lies still. Lioumere is gone.",
            "The Road Forks",
        ),
        _ => (
            "A cold draught breathes from a cleft in the rock. It leads nowhere you can follow yet.",
            "The draught from The Shrouded Maw has stilled. Darkness has been named and beaten.",
            "Darkness Named",
        ),
    };
    if !cx.eligible {
        return line(
            "Only a sworn adventurer with a nation's campaign may take this mission.".into(),
        );
    }
    if done < b.step {
        return line(dormant.into());
    }
    if done > b.step || cx.fields.won(index) {
        let mut out = line(stilled.into());
        out.extend(note(cx.progress, cx.reach).map(str::to_owned));
        return out;
    }
    match cx.fields.active() {
        Some(_) if cx.fields.active_index() == Some(index) => line(if b.remote() {
            format!("The cleft draws you into The Shrouded Maw, where {foe} waits.")
        } else {
            format!("{foe} has broken loose here. Defeat it.")
        }),
        Some(_) => line("Another battlefield holds you; finish it first.".into()),
        None => line(format!(
            "Examine it to enter the battlefield ({mission}) against {foe}."
        )),
    }
}

/// What a chapter 4 battlefield entrance says (27F): Misareaux's Dilapidated
/// Gate (The Savage) and the Sacrarium classroom's "???" (The Secrets of
/// Worship).
fn chapter_four_pages(cx: Context, index: usize) -> Vec<String> {
    let b = &crate::battlefield::PROMATHIA[index];
    let foe = b.opponents[0].name;
    let done = cx.progress.completed();
    let line = |l: String| vec![l];
    let (dormant, stilled, mission, inside) = if index == SAVAGE_BATTLEFIELD {
        (
            "The Dilapidated Gate is barred. Beyond it the land breaks toward Riverne; nothing calls you through yet.",
            "The Dilapidated Gate stands open on a quiet sky. Ouryu has fallen; the way south from this terrace leads down into the Sacrarium.",
            "The Savage",
            format!("The gate draws you through Riverne into Monarch Linn, where {foe} waits."),
        )
    } else {
        (
            "A dusty lectern stands here. Nothing stirs in the classroom yet.",
            "The classroom is silent. Old Professor Mariselle has been dismissed; her notes speak of Prishe, and of Sealion's Den below the Safehold.",
            "The Secrets of Worship",
            format!("{foe} and her pupils have risen here. Defeat them."),
        )
    };
    if !cx.eligible {
        return line(
            "Only a sworn adventurer with a nation's campaign may take this mission.".into(),
        );
    }
    if done < b.step {
        return line(dormant.into());
    }
    if done > b.step || cx.fields.won(index) {
        let mut out = line(stilled.into());
        out.extend(note(cx.progress, cx.reach).map(str::to_owned));
        return out;
    }
    match cx.fields.active() {
        Some(_) if cx.fields.active_index() == Some(index) => line(inside),
        Some(_) => line("Another battlefield holds you; finish it first.".into()),
        None => line(format!(
            "Examine it to enter the battlefield ({mission}) against {foe}."
        )),
    }
}

/// What Promyvion - Vahzl's Memory Flux says (27G): the entrance to Desires
/// of Emptiness in the Spire of Vahzl.
fn desires_pages(cx: Context) -> Vec<String> {
    let index = DESIRES_BATTLEFIELD;
    let b = &crate::battlefield::PROMATHIA[index];
    let names = b.opponents.iter().map(|o| o.name).collect::<Vec<_>>();
    let done = cx.progress.completed();
    let line = |l: String| vec![l];
    if !cx.eligible {
        return line(
            "Only a sworn adventurer with a nation's campaign may take this mission.".into(),
        );
    }
    if done < b.step {
        return line("A Memory Flux drifts here, still and silent.".into());
    }
    if done > b.step || cx.fields.won(index) {
        let mut out = line(
            "The Memory Flux is quiet. The light of the Spire of Vahzl is already yours.".into(),
        );
        out.extend(note(cx.progress, cx.reach).map(str::to_owned));
        return out;
    }
    match cx.fields.active() {
        Some(_) if cx.fields.active_index() == Some(index) => line(format!(
            "The Memory Flux draws you into the Spire of Vahzl, where {} wait, one after another.",
            names.join(", ")
        )),
        Some(_) => line("Another battlefield holds you; finish it first.".into()),
        None => line(format!(
            "The Memory Flux leads to the Spire of Vahzl. Examine it to enter the battlefield (Desires of Emptiness) against {}, {} and {}, one at a time.",
            names[0], names[1], names[2]
        )),
    }
}

/// What Oldton Movalpolos's Rusty Lever says (27H): the entrance to A
/// Century of Hardship in Mine Shaft #2716, once the operating lever is in
/// hand.
fn century_pages(cx: Context) -> Vec<String> {
    let index = CENTURY_BATTLEFIELD;
    let b = &crate::battlefield::PROMATHIA[index];
    let names = b.opponents.iter().map(|o| o.name).collect::<Vec<_>>();
    let done = cx.progress.completed();
    let line = |l: String| vec![l];
    if !cx.eligible {
        return line(
            "Only a sworn adventurer with a nation's campaign may take this mission.".into(),
        );
    }
    if done < b.step {
        return line("A Rusty Lever, seized fast in its housing.".into());
    }
    if done > b.step || cx.fields.won(index) {
        let mut out = line(
            "The Rusty Lever hangs slack. Mine Shaft #2716 is quiet; Louverance's path is walked."
                .into(),
        );
        out.extend(note(cx.progress, cx.reach).map(str::to_owned));
        return out;
    }
    if !cx.progress.has(crate::mission_line::LOUVERANCE_LEVER) {
        return line(
            "The Rusty Lever is seized fast in its housing. It needs its operating lever.".into(),
        );
    }
    match cx.fields.active() {
        Some(_) if cx.fields.active_index() == Some(index) => line(format!(
            "The shaft's cage carries you down into Mine Shaft #2716, where {} wait.",
            names.join(", ")
        )),
        Some(_) => line("Another battlefield holds you; finish it first.".into()),
        None => line(format!(
            "The operating lever fits the Rusty Lever. Examine it to descend into Mine Shaft #2716 and enter the battlefield (A Century of Hardship) against {}.",
            names.join(", ")
        )),
    }
}

/// Whether battlefield `index` may open now, beyond its step being current:
/// A Century of Hardship needs the shaft's operating lever (27H), Head Wind
/// needs Yoran-Oran's word and Flames for the Dead the Head Wind win (27H2).
pub fn battlefield_ready(
    progress: PromathiaProgress,
    fields: &crate::battlefield::Ledger<crate::mission_line::Promathia>,
    index: usize,
) -> bool {
    match index {
        CENTURY_BATTLEFIELD => progress.has(crate::mission_line::LOUVERANCE_LEVER),
        HEAD_WIND_BATTLEFIELD => progress.has(crate::mission_line::ULMIA_YORAN),
        FLAMES_BATTLEFIELD => fields.won(HEAD_WIND_BATTLEFIELD),
        _ => true,
    }
}

/// What Boneyard Gully's Dark Miasma (Head Wind) and Bearclaw Pinnacle's
/// Wind Pillar (Flames for the Dead) say (27H2).
fn ulmia_pages(cx: Context, index: usize) -> Vec<String> {
    let b = &crate::battlefield::PROMATHIA[index];
    let names = b.opponents.iter().map(|o| o.name).collect::<Vec<_>>();
    let (thing, quiet, waiting, inside, mission) = if index == HEAD_WIND_BATTLEFIELD {
        (
            "A Dark Miasma hangs in the gully, thick and still.",
            "The Dark Miasma has thinned. The Shikaree hunters have been met.",
            "A Dark Miasma hangs in the gully. Nothing in it calls to you yet.",
            "The Dark Miasma closes round you. Waiting in it:",
            "Head Wind",
        )
    } else {
        (
            "A Wind Pillar whistles over the snow.",
            "The Wind Pillar is quiet. Nothing burns in Bearclaw Pinnacle now.",
            "A Wind Pillar whistles over the snow. Something beyond it must be faced first.",
            "The Wind Pillar's gale holds you. Burning in it:",
            "Flames for the Dead",
        )
    };
    let done = cx.progress.completed();
    let line = |l: String| vec![l];
    if !cx.eligible {
        return line(
            "Only a sworn adventurer with a nation's campaign may take this mission.".into(),
        );
    }
    if done < b.step {
        return line(thing.into());
    }
    if done > b.step || cx.fields.won(index) {
        let mut out = line(quiet.into());
        out.extend(note(cx.progress, cx.reach).map(str::to_owned));
        return out;
    }
    if !battlefield_ready(cx.progress, &cx.fields, index) {
        return line(waiting.into());
    }
    match cx.fields.active() {
        Some(_) if cx.fields.active_index() == Some(index) => {
            line(format!("{inside} {}.", names.join(", ")))
        }
        Some(_) => line("Another battlefield holds you; finish it first.".into()),
        None => line(format!(
            "Examine it to enter the battlefield ({mission}) against {}.",
            names.join(", ")
        )),
    }
}

/// What a chapter 6 or 7 entrance says (27I): Misareaux's Dilapidated Gate
/// (A Place to Return) and Storage Compartment (Boggelmann), Carpenters'
/// "???" (the Cryptonberries), and Sealion's Den's Airship Door (One to be
/// Feared) and Iron Gate (The Warrior's Path).
fn late_pages(cx: Context, index: usize) -> Vec<String> {
    let b = &crate::battlefield::PROMATHIA[index];
    let (dormant, quiet, mission, inside, foes) = match index {
        WARDERS_BATTLEFIELD => (
            "A Dilapidated Gate, overgrown and still.",
            "The Dilapidated Gate is quiet. The three Warders are gone.",
            "A Place to Return",
            "The Warders have risen round the gate. Defeat them.",
            "Warder Aglaia, Warder Euphrosyne and Warder Thalia".to_owned(),
        ),
        FEARED_BATTLEFIELD => (
            "The Airship Door is shut. Nobody waits on this deck yet.",
            "The Airship Door stands open on an empty deck. Ultima has fallen.",
            "One to be Feared",
            "On the deck the battle goes on. Strike down each wave in turn.",
            "five Mammet-22 Zeta, then Omega, then Ultima".to_owned(),
        ),
        BOGGELMANN_BATTLEFIELD => (
            "A Storage Compartment, its lid rusted shut.",
            "The Storage Compartment lies open and empty. Boggelmann is gone.",
            "Calm Before the Storm",
            "Boggelmann has burst out of the compartment. Defeat it.",
            "Boggelmann".to_owned(),
        ),
        DALHAM_BATTLEFIELD => (
            "A \"???\" among the palms. Something large has dragged itself out of the sea here.",
            "The sand is still. Dalham is gone.",
            "Calm Before the Storm",
            "Dalham rises from among the palms. Defeat it.",
            "Dalham".to_owned(),
        ),
        CRYPTONBERRY_BATTLEFIELD => (
            "Something small has trampled the reeds here.",
            "The reeds lie still. The Cryptonberries are gone.",
            "Calm Before the Storm",
            "The Cryptonberries close in. Defeat them.",
            "the Cryptonberry Executor and three Cryptonberry Assassins".to_owned(),
        ),
        _ => (
            "The Iron Gate is shut. Beyond it the airship's deck is empty.",
            "The Iron Gate stands open. Tenzen has laid down his blade, and the way to Al'Taieu lies open.",
            "The Warrior's Path",
            "Tenzen faces you on the deck, blade drawn.",
            "Tenzen".to_owned(),
        ),
    };
    let done = cx.progress.completed();
    let line = |l: String| vec![l];
    if !cx.eligible {
        return line(
            "Only a sworn adventurer with a nation's campaign may take this mission.".into(),
        );
    }
    if done < b.step {
        return line(dormant.into());
    }
    if done > b.step || cx.fields.won(index) {
        let mut out = line(quiet.into());
        out.extend(note(cx.progress, cx.reach).map(str::to_owned));
        return out;
    }
    match cx.fields.active() {
        Some(_) if cx.fields.active_index() == Some(index) => line(inside.into()),
        Some(_) => line("Another battlefield holds you; finish it first.".into()),
        None => line(format!(
            "Examine it to enter the battlefield ({mission}) against {foes}."
        )),
    }
}

/// What a chapter 8 entrance says (27J): Al'Taieu's three Rubious Crystals
/// (Garden of Antiquity), Hu'Xzoi's Cermet Portal (A Fate Decided) and
/// Ru'Hmet's Particle Gate (When Angels Fall). Retail's cutscene visits are
/// folded into these lines.
fn eight_pages(cx: Context, index: usize) -> Vec<String> {
    let b = &crate::battlefield::PROMATHIA[index];
    let (dormant, quiet, mission, inside, foes) = match index {
        IXGHRAH_BATTLEFIELD => (
            "A Cermet Portal, dark and cold.",
            "The Cermet Portal is still. Ix'ghrah has fallen, and the stair to the Garden of Ru'Hmet stands open.",
            "A Fate Decided",
            "Ix'ghrah turns in the hall, shifting its shape. Defeat it.",
            "Ix'ghrah",
        ),
        IXZDEI_BATTLEFIELD => (
            "A Particle Gate hums faintly. It leads nowhere you may go yet.",
            "The Particle Gate is quiet. The Burning Circle is broken, and the way to the Empyreal Paradox has shown itself.",
            "When Angels Fall",
            "The four Ix'zdei spin round the hall. Defeat them.",
            "four Ix'zdei",
        ),
        _ => (
            "A Rubious Crystal glows red in the grass.",
            "The Rubious Crystal has dimmed. The Ru'aern that guarded it are gone.",
            "Garden of Antiquity",
            "Three Ru'aern have descended round the crystal. Defeat them.",
            "three Ru'aern",
        ),
    };
    let done = cx.progress.completed();
    let line = |l: String| vec![l];
    if !cx.eligible {
        return line(
            "Only a sworn adventurer with a nation's campaign may take this mission.".into(),
        );
    }
    if done < b.step {
        return line(dormant.into());
    }
    if done > b.step || cx.fields.won(index) {
        let mut out = line(quiet.into());
        out.extend(note(cx.progress, cx.reach).map(str::to_owned));
        if index == IXZDEI_BATTLEFIELD && done == DAWN && cx.reach.dawn() {
            out.push(DAWN_POINTER.into());
        }
        return out;
    }
    match cx.fields.active() {
        Some(_) if cx.fields.active_index() == Some(index) => line(inside.into()),
        Some(_) => line("Another battlefield holds you; finish it first.".into()),
        None => line(format!(
            "Examine it to enter the battlefield ({mission}) against {foes}."
        )),
    }
}

/// What Pso'Xja's Stone Door says where Nunyunuwi is fought (27O). Without
/// Pso'Xja's extended shape the door keeps its 27G stage (an authored
/// outcome).
fn tumult_pages(cx: Context) -> Vec<String> {
    let index = NUNYUNUWI_BATTLEFIELD;
    let done = cx.progress.completed();
    let line = |l: &str| vec![l.to_owned()];
    if !cx.eligible {
        return line("Only a sworn adventurer with a nation's campaign may take this mission.");
    }
    if done < ENDURING_TUMULT {
        let mut out = line("A heavy Stone Door. It does not move.");
        out.extend(note(cx.progress, cx.reach).map(str::to_owned));
        return out;
    }
    if done > ENDURING_TUMULT || cx.fields.won(index) {
        let mut out = line("The Stone Door stands open on Promyvion - Vahzl's pale light.");
        if done == ENDURING_TUMULT + 1 {
            out.push(
                "Walk on east along the corridor into Promyvion - Vahzl, and seek its Memory Flux."
                    .into(),
            );
        }
        out.extend(note(cx.progress, cx.reach).map(str::to_owned));
        return out;
    }
    if PROMATHIA[usize::from(ENDURING_TUMULT)]
        .requires
        .iter()
        .any(|k| !cx.keys.has(*k))
    {
        return line("You lack what this mission requires. A required key item is missing.");
    }
    match cx.fields.active() {
        Some(_) if cx.fields.active_index() == Some(index) => line(
            "The Stone Door has ground aside, and Nunyunuwi, the stone guardian of Pso'Xja's deep ways, lurches out of the dark. Defeat it.",
        ),
        Some(_) => line("Another battlefield holds you; finish it first."),
        None => vec![
            "The Stone Door is scored with deep gouges. Behind it something vast and stony shifts its weight.".into(),
            "Examine it to enter the battlefield (The Enduring Tumult of War) against Nunyunuwi.".into(),
        ],
    }
}

/// The Particle Gate's pointer to Dawn once 8-3 is won (27K).
pub const DAWN_POINTER: &str =
    "A Cermet Portal by the central tower's elevator ring has begun to glow.";
/// What 8-4 Dawn's Cermet Portal says (27K). Its outcome is authored, and
/// every page says so.
fn dawn_pages(cx: Context) -> Vec<String> {
    let done = cx.progress.completed();
    let line = |l: &str| vec![l.to_owned()];
    if !cx.eligible {
        return line("Only a sworn adventurer with a nation's campaign may take this mission.");
    }
    if done < DAWN {
        return line("A Cermet Portal, dark and cold, beside the elevator ring.");
    }
    if cx.fields.won(PARADOX_BATTLEFIELD) {
        return vec![
            "The Cermet Portal is still. Promathia fell in the Empyreal Paradox, and Dawn has broken over Al'Taieu.".into(),
            "Chains of Promathia is complete. The Last Verse is sung with Rise of the Zilart's finale.".into(),
        ];
    }
    let index = dawn_index(cx.reach, cx.fields.active_index());
    if index == PARADOX_BATTLEFIELD && done == DAWN && !cx.fields.won(DAWN_BATTLEFIELD) {
        return match cx.fields.active() {
            Some(_) if cx.fields.active_index() == Some(index) => vec![
                "The Cermet Portal hums: the elevator descends to the Empyreal Paradox, where Promathia waits.".into(),
            ],
            Some(_) => line("Another battlefield holds you; finish it first."),
            None => vec![
                "Examine it to enter the battlefield (Dawn): the Cermet Portal opens on the main Garden elevator, which descends to the Empyreal Paradox.".into(),
                "Promathia waits on the first arena's floor. Prishe and Selh'teus are not staged; you fight alone.".into(),
            ],
        };
    }
    let index = DAWN_BATTLEFIELD;
    if done > DAWN || cx.fields.won(index) {
        return vec![
            "The Cermet Portal is still. Dawn has broken over Al'Taieu (an authored outcome).".into(),
            "Chains of Promathia is complete. The Last Verse is sung with Rise of the Zilart's finale.".into(),
        ];
    }
    match cx.fields.active() {
        Some(_) if cx.fields.active_index() == Some(index) => vec![
            "You stand at the elevator to the Empyreal Paradox (stand-in battlefield: Empyreal Paradox and Promathia are not in this world).".into(),
            "Examine the Cermet Portal again to settle the fight: the victory is an authored outcome, not a simulated battle.".into(),
        ],
        Some(_) => line("Another battlefield holds you; finish it first."),
        None => vec![
            "Examine it to enter the battlefield (Dawn): the Cermet Portal opens on the main Garden elevator, which descends toward the Empyreal Paradox.".into(),
            "Its outcome is authored: Empyreal Paradox and Promathia are not staged.".into(),
        ],
    }
}

/// What a 5-3 path speaker says (27H).
fn path_pages(cx: Context, s: &PathStage) -> Vec<String> {
    let line = |l: &str| vec![l.to_owned()];
    let done = cx.progress.completed();
    if done < THREE_PATHS {
        return line(s.early);
    }
    if done == THREE_PATHS && !cx.progress.has(s.bit) {
        if !cx.eligible {
            return line("Only a sworn adventurer with a nation's campaign may take this mission.");
        }
        return if cx.progress.has(s.needs) {
            line(s.prompt)
        } else {
            line(s.early)
        };
    }
    let mut out = s
        .dialogue
        .iter()
        .map(|l| (*l).to_owned())
        .collect::<Vec<_>>();
    out.extend(note(cx.progress, cx.reach).map(str::to_owned));
    out
}

/// What a Spire entrance (Memory Flux) says.
fn entrance_pages(cx: Context, index: usize) -> Vec<String> {
    if index == ANCIENT_VOWS_BATTLEFIELD {
        return linn_pages(cx);
    }
    if needs_dawn(index) || needs_paradox(index) {
        return dawn_pages(cx);
    }
    if needs_chapter_eight(index) {
        return eight_pages(cx, index);
    }
    if needs_chapters_six_seven(index) || needs_bibiki(index) {
        return late_pages(cx, index);
    }
    if needs_psoxja(index) {
        return tumult_pages(cx);
    }
    if needs_ulmia(index) {
        return ulmia_pages(cx, index);
    }
    if needs_louverance(index) {
        return century_pages(cx);
    }
    if needs_chapter_five(index) {
        return desires_pages(cx);
    }
    if needs_chapter_four(index) {
        return chapter_four_pages(cx, index);
    }
    if needs_chapter_three(index) {
        return chapter_three_pages(cx, index);
    }
    let spire = p::SPIRE_ZONES[index].name;
    let boss = crate::battlefield::PROMATHIA[index].opponents[0].name;
    let done = cx.progress.completed();
    let line = |l: String| vec![l];
    if !cx.eligible {
        return line(
            "Only a sworn adventurer with a nation's campaign may take this mission.".into(),
        );
    }
    if done < MOTHERCRYSTALS {
        return line("A Memory Flux drifts here, still and silent.".into());
    }
    if done > MOTHERCRYSTALS || cx.fields.won(index) {
        return line(format!(
            "The Memory Flux is quiet. The light of the {spire} is already yours."
        ));
    }
    match cx.fields.active() {
        Some((b, _)) if b.arena == Some(p::SPIRE_ZONES[index].area) => line(format!(
            "The Memory Flux draws you into the {spire}, where {boss} waits."
        )),
        Some(_) => line("Another Spire's battlefield holds you; finish it first.".into()),
        None => line(format!(
            "The Memory Flux leads to the {spire}. Examine it to enter the battlefield (Ancient Flames Beckon) against {boss}."
        )),
    }
}

/// Pages this speaker says for the line, if any. Every speaker always speaks,
/// so session actors (which have no other pages) can always be addressed.
pub fn pages(cx: Context, scene: u64, actor: u32) -> Option<Vec<String>> {
    if let Some(p) = teleport_passage(scene, actor).filter(|_| cx.reach.teleports()) {
        return Some(teleport_pages(cx, p));
    }
    if let Some(index) = entrance_battlefield(scene, actor).filter(|i| cx.reach.battlefield(*i)) {
        return Some(entrance_pages(cx, index));
    }
    // A path talk on a stage speaker (Monberaux, Pherimociel) speaks only
    // from 5-3 on; before it the speaker keeps its own stage.
    if let Some(s) = path_stage(cx.progress, scene, actor)
        .filter(|s| path_reachable(cx.reach, s.path))
        .filter(|_| for_actor(scene, actor).is_none() || cx.progress.completed() >= THREE_PATHS)
    {
        return Some(path_pages(cx, s));
    }
    let s = stage_for(cx.progress, cx.reach, scene, actor)?;
    let done = cx.progress.completed();
    let line = |l: &str| Some(vec![l.to_owned()]);
    if done == s.step {
        if !cx.eligible {
            return line("Only a sworn adventurer with a nation's campaign may take this mission.");
        }
        if PROMATHIA[usize::from(s.step)]
            .requires
            .iter()
            .any(|k| !cx.keys.has(*k))
        {
            return line("You lack what this mission requires. A required key item is missing.");
        }
        return line(s.prompt);
    }
    if done < s.step {
        if let Some(note) = note(cx.progress, cx.reach) {
            return Some(vec![s.early.to_owned(), note.to_owned()]);
        }
        return line(s.early);
    }
    if done == s.step + 1 {
        // The speaker of the last step before a wait names it.
        let mut out = s
            .dialogue
            .iter()
            .map(|l| (*l).to_owned())
            .collect::<Vec<_>>();
        // Where Bibiki Bay is in the catalog Cid names Dalham's way (27L).
        if s.step == crate::mission_line::FIRE_IN_THE_EYES && cx.reach.bibiki() {
            if let Some(last) = out.last_mut() {
                *last = CID_BIBIKI_LINE.to_owned();
            }
        }
        out.extend(note(cx.progress, cx.reach).map(str::to_owned));
        return Some(out);
    }
    line(s.after)
}

/// Whether `actor` is an admitted speaker of `scene`.
fn admitted_speaker(scene: u64, actor: u32) -> bool {
    SESSION_ACTORS
        .iter()
        .chain(&CHAPTER_THREE_SPEAKERS)
        .chain([&WALNUT_DOOR, &STONE_DOOR])
        .chain(&CHAPTERS_SIX_SEVEN_SESSION_ACTORS)
        .any(|a| a.scene == scene && a.id == actor)
        || scene == SEALIONS_DEN_SCENE && actor == DEN_PRISHE.id
        || scene == SAFEHOLD_SCENE && p::SAFEHOLD_RESIDENTS.iter().any(|r| r.id == actor)
        || p::CHAPTER_TWO_RESIDENTS.iter().any(|(area, r)| {
            r.id == actor
                && r.id != LINN_ENTRANCE.id
                && p::zone(*area).is_some_and(|z| z.scene == scene)
        })
}

/// Authored policy rows checked whenever the capability is enabled.
pub fn validate_definition() -> Result<(), String> {
    for (i, step) in PROMATHIA.iter().enumerate() {
        let staged = stage(i as u8).is_some();
        let unavailable = UNAVAILABLE.contains(&(i as u8));
        // A late battlefield (27L, 27O) does not decide how its step is
        // played: 5-1 stays a stage where Nunyunuwi cannot be fought. Dawn's
        // two battlefields are both late (27Q), and Dawn is still fought (or
        // settled) at one of them.
        let fought = crate::battlefield::PROMATHIA
            .iter()
            .enumerate()
            .any(|(j, b)| {
                usize::from(b.step) == i
                    && (!crate::mission_line::Promathia::LATE.contains(&j) || j == DAWN_BATTLEFIELD)
            });
        if [staged, unavailable, fought].iter().filter(|x| **x).count() != 1 {
            return Err(format!(
                "Promathia step {} must be staged, fought or unavailable",
                step.name
            ));
        }
    }
    // One entrance per Spire battlefield, each in its own Promyvion, naming
    // an owned Memory Flux row of that zone.
    for (i, (e, b)) in SPIRE_ENTRANCES
        .iter()
        .zip(&crate::battlefield::PROMATHIA)
        .enumerate()
    {
        let promyvion = p::PROMYVIONS[i];
        if e.scene != promyvion.scene
            || e.area != promyvion.area
            || e.name != "Memory Flux"
            || (e.id >> 12) != (0x01000 | u32::from(e.area))
            || b.arena != Some(p::SPIRE_ZONES[i].area)
            || usize::from(b.step) != usize::from(MOTHERCRYSTALS)
        {
            return Err("Promathia Spire entrance drifted from its battlefield".into());
        }
    }
    // Ancient Vows: Riverne A01's Spatial Displacement resident opens
    // Monarch Linn's battlefield, which completes 2-5.
    let vows = crate::battlefield::PROMATHIA
        .get(ANCIENT_VOWS_BATTLEFIELD)
        .ok_or("Ancient Vows battlefield is missing")?;
    if crate::battlefield::PROMATHIA.len() != SPIRE_ENTRANCES.len() + 24
        || vows.arena != Some(p::MONARCH_LINN.area)
        || vows.step != p::ANCIENT_VOWS
        || vows.opponents != p::LINN_FOES
        || LINN_ENTRANCE.name != "Spatial Displacement"
        || (LINN_ENTRANCE.id >> 12) != (0x01000 | u32::from(p::RIVERNE_A01.area))
        || p::CHAPTER_TWO_RESIDENTS[2].0 != p::RIVERNE_A01.area
        || entrance_battlefield(p::RIVERNE_A01.scene, LINN_ENTRANCE.id)
            != Some(ANCIENT_VOWS_BATTLEFIELD)
    {
        return Err("Every Promathia battlefield needs its entrance".into());
    }
    // Chapter 3 (27E): the two Road Forks fights in their own field zones,
    // each opened by that zone's entrance resident, on one step; Darkness
    // Named in The Shrouded Maw, opened by the Tahrongi entrance.
    let fields = &crate::battlefield::PROMATHIA;
    for (index, entrance, zone, foes) in [
        (4, IVY_ENTRANCE, p::CARPENTERS_LANDING, &p::IVY_FOES[..]),
        (
            5,
            LIOUMERE_ENTRANCE,
            p::ATTOHWA_CHASM,
            &p::LIOUMERE_FOES[..],
        ),
    ] {
        let b = &fields[index];
        if b.arena.is_some()
            || b.step != p::ROAD_FORKS
            || b.opponents != foes
            || (entrance.id >> 12) != (0x01000 | u32::from(zone.area))
            || p::chapter_three_residents(zone.area).collect::<Vec<_>>() != [entrance]
            || p::battlefield_foes(zone.area) != foes
            || entrance_battlefield(zone.scene, entrance.id) != Some(index)
        {
            return Err("Every Road Forks battlefield needs its entrance in its zone".into());
        }
    }
    let maw = &fields[DARKNESS_NAMED_BATTLEFIELD];
    if maw.arena != Some(p::SHROUDED_MAW.area)
        || maw.step != p::DARKNESS_NAMED
        || maw.opponents != p::MAW_FOES
        || MAW_ENTRANCE.area != p::TAHRONGI_AREA
        || (MAW_ENTRANCE.id >> 12) != (0x01000 | u32::from(MAW_ENTRANCE.area))
        || entrance_battlefield(MAW_ENTRANCE.scene, MAW_ENTRANCE.id)
            != Some(DARKNESS_NAMED_BATTLEFIELD)
    {
        return Err("Darkness Named needs its Tahrongi entrance".into());
    }
    // Chapter 4 (27F): The Savage in Monarch Linn, opened by Misareaux's
    // Dilapidated Gate; The Secrets of Worship in the Sacrarium, opened by
    // its classroom resident.
    let savage = &fields[SAVAGE_BATTLEFIELD];
    if savage.arena != Some(p::MONARCH_LINN.area)
        || savage.step != p::THE_SAVAGE
        || savage.opponents != p::SAVAGE_FOES
        || p::savage_foes(p::MONARCH_LINN.area) != p::SAVAGE_FOES
        || SAVAGE_ENTRANCE.area != p::MISAREAUX_COAST.area
        || SAVAGE_ENTRANCE.name != "Dilapidated Gate"
        || entrance_battlefield(SAVAGE_ENTRANCE.scene, SAVAGE_ENTRANCE.id)
            != Some(SAVAGE_BATTLEFIELD)
    {
        return Err("The Savage needs its Misareaux entrance".into());
    }
    let worship = &fields[WORSHIP_BATTLEFIELD];
    if worship.arena.is_some()
        || worship.step != p::SECRETS_OF_WORSHIP
        || worship.opponents != p::MARISELLE_FOES
        || p::battlefield_foes(p::SACRARIUM.area) != p::MARISELLE_FOES
        || (WORSHIP_ENTRANCE.id >> 12) != (0x01000 | u32::from(p::SACRARIUM.area))
        || p::CHAPTER_FOUR_RESIDENTS[0].0 != p::SACRARIUM.area
        || entrance_battlefield(SACRARIUM_SCENE, WORSHIP_ENTRANCE.id) != Some(WORSHIP_BATTLEFIELD)
    {
        return Err("The Secrets of Worship needs its Sacrarium entrance".into());
    }
    if CHAPTER_FOUR_SESSION_ACTORS
        .iter()
        .any(|a| (a.id >> 12) != (0x01000 | u32::from(a.area)))
        || WALNUT_DOOR.name != "Walnut Door"
        || p::CHAPTER_FOUR_RESIDENTS[1].0 != p::SEALIONS_DEN.area
        || DEN_PRISHE.name != "Prishe"
        || (DEN_PRISHE.id >> 12) != (0x01000 | u32::from(p::SEALIONS_DEN.area))
    {
        return Err("Promathia chapter 4 speakers drifted from their owned tables".into());
    }
    // Chapter 5 (27G): Desires of Emptiness in the Spire of Vahzl, opened by
    // Promyvion - Vahzl's Memory Flux resident; 5-1 at Pso'Xja's Stone Door.
    let desires = &fields[DESIRES_BATTLEFIELD];
    if desires.arena != Some(p::SPIRE_OF_VAHZL.area)
        || desires.step != p::DESIRES_OF_EMPTINESS
        || desires.opponents != p::DESIRES_FOES
        || p::battlefield_foes(p::SPIRE_OF_VAHZL.area) != p::DESIRES_FOES
        || VAHZL_ENTRANCE.name != "Memory Flux"
        || (VAHZL_ENTRANCE.id >> 12) != (0x01000 | u32::from(p::PROMYVION_VAHZL.area))
        || p::CHAPTER_FIVE_RESIDENTS[0].0 != p::PROMYVION_VAHZL.area
        || entrance_battlefield(VAHZL_SCENE, VAHZL_ENTRANCE.id) != Some(DESIRES_BATTLEFIELD)
        || !PROMATHIA[usize::from(p::DESIRES_OF_EMPTINESS)]
            .grants
            .contains(&crate::key_items::KeyItem::LightOfVahzl)
    {
        return Err("Desires of Emptiness needs its Promyvion - Vahzl entrance".into());
    }
    if CHAPTER_FIVE_SESSION_ACTORS
        .iter()
        .any(|a| (a.id >> 12) != (0x01000 | u32::from(a.area)))
        || STONE_DOOR.name != "Stone Door"
        || STONE_DOOR.area != p::PSOXJA.area
    {
        return Err("Promathia chapter 5 speakers drifted from their owned tables".into());
    }
    // 5-3 Louverance's path (27H): A Century of Hardship in Mine Shaft
    // #2716, opened by Oldton's Rusty Lever resident, on the held Three
    // Paths step; its two talks set their own branch bits in order.
    let century = &fields[CENTURY_BATTLEFIELD];
    let oldton = p::OLDTON_MOVALPOLOS.area;
    let newton = p::NEWTON_MOVALPOLOS.area;
    if century.arena != Some(p::MINE_SHAFT.area)
        || century.step != THREE_PATHS
        || century.opponents != p::CENTURY_FOES
        || p::battlefield_foes(p::MINE_SHAFT.area) != p::CENTURY_FOES
        || CENTURY_ENTRANCE.name != "Rusty Lever"
        || LOUVERANCE.name != "Louverance"
        || MOBLIN_SHOWMAN.name != "Moblin Showman"
        || p::LOUVERANCE_RESIDENTS.map(|(a, _)| a) != [oldton, oldton, newton]
        || p::LOUVERANCE_RESIDENTS
            .iter()
            .any(|(a, r)| (r.id >> 12) != (0x01000 | u32::from(*a)))
        || entrance_battlefield(OLDTON_SCENE, CENTURY_ENTRANCE.id) != Some(CENTURY_BATTLEFIELD)
        || PATH_STAGES[..2]
            .iter()
            .map(|s| (s.path, s.actor, s.bit, s.needs))
            .collect::<Vec<_>>()
            != [
                (
                    PathName::Louverance,
                    LOUVERANCE.id,
                    crate::mission_line::LOUVERANCE_MET,
                    0,
                ),
                (
                    PathName::Louverance,
                    MOBLIN_SHOWMAN.id,
                    crate::mission_line::LOUVERANCE_LEVER,
                    crate::mission_line::LOUVERANCE_MET,
                ),
            ]
        || PATH_STAGES.iter().any(|s| {
            s.dialogue.is_empty() || [s.prompt, s.early, s.log].iter().any(|t| t.is_empty())
        })
    {
        return Err("Louverance's path drifted from its residents and battlefield".into());
    }
    // 5-3 Tenzen's and Ulmia's paths (27H2): each path's talks chain in
    // order through its own bits, each on a session actor of this module (or
    // Monberaux and Pherimociel), and every bit is admitted once.
    for (path, bits, last) in [
        (PathName::Tenzen, ml::TENZEN_BITS, ml::TENZEN_PATH),
        (
            PathName::Ulmia,
            ml::ULMIA_BITS & !ml::ULMIA_PATH,
            ml::ULMIA_YORAN,
        ),
    ] {
        let talks = PATH_STAGES
            .iter()
            .filter(|s| s.path == path)
            .collect::<Vec<_>>();
        let mut seen = 0;
        for (i, t) in talks.iter().enumerate() {
            let speaker = THREE_PATHS_SESSION_ACTORS
                .iter()
                .chain(&SESSION_ACTORS)
                .any(|a| a.scene == t.scene && a.id == t.actor);
            if !speaker
                || t.bit & bits != t.bit
                || t.bit.count_ones() != 1
                || seen & t.bit != 0
                || t.needs != if i == 0 { 0 } else { talks[i - 1].bit }
                || t.dialogue.is_empty()
                || [t.prompt, t.early, t.log].iter().any(|x| x.is_empty())
            {
                return Err("Promathia path talks drifted from their order".into());
            }
            seen |= t.bit;
        }
        if seen != bits || talks.last().map(|t| t.bit) != Some(last) {
            return Err("Promathia path talks drifted from their bits".into());
        }
    }
    if PATH_STAGES.len() != 12
        || ml::LOUVERANCE_BITS & ml::TENZEN_BITS != 0
        || (ml::LOUVERANCE_BITS | ml::TENZEN_BITS) & ml::ULMIA_BITS != 0
        || THREE_PATHS_SESSION_ACTORS
            .iter()
            .any(|a| (a.id >> 12) != (0x01000 | u32::from(a.area)))
    {
        return Err("Promathia path bits or session actors drifted".into());
    }
    // Ulmia's battlefields: same-zone fights in Boneyard Gully, then
    // Bearclaw Pinnacle, each opened by its entrance resident.
    for (index, entrance, zone, foes, name) in [
        (
            HEAD_WIND_BATTLEFIELD,
            HEAD_WIND_ENTRANCE,
            p::BONEYARD_GULLY,
            &p::HEAD_WIND_FOES[..],
            "Dark Miasma",
        ),
        (
            FLAMES_BATTLEFIELD,
            FLAMES_ENTRANCE,
            p::BEARCLAW_PINNACLE,
            &p::FLAMES_FOES[..],
            "Wind Pillar",
        ),
    ] {
        let b = &fields[index];
        if b.arena.is_some()
            || b.step != THREE_PATHS
            || b.opponents != foes
            || p::battlefield_foes(zone.area) != foes
            || entrance.name != name
            || (entrance.id >> 12) != (0x01000 | u32::from(zone.area))
            || p::ulmia_residents(zone.area).collect::<Vec<_>>() != [entrance]
            || entrance_battlefield(zone.scene, entrance.id) != Some(index)
        {
            return Err("Ulmia's path battlefields drifted from their entrances".into());
        }
    }
    // Chapters 6 and 7 (27I): same-zone fights, each opened by its own
    // resident of the extended shape of its zone; The Warrior's Path grants
    // the Light of Al'Taieu; the new speakers are owned rows.
    for (index, scene, entrance) in LATE_ENTRANCES {
        let b = &fields[index];
        let zone = p::zone_by_scene(scene).ok_or("Late entrance zone")?;
        if b.arena.is_some()
            || !b.fought()
            || !p::late_foes(zone.area)
                .iter()
                .any(|f| f.id == b.opponents[0].id)
            || !p::late_residents(zone.area).any(|r| r == entrance)
            || (entrance.id >> 12) != (0x01000 | u32::from(zone.area))
            || entrance_battlefield(scene, entrance.id) != Some(index)
        {
            return Err(
                "Promathia chapter 6 and 7 battlefields drifted from their entrances".into(),
            );
        }
    }
    if fields[WARDERS_BATTLEFIELD].step != crate::mission_line::A_PLACE_TO_RETURN
        || fields[FEARED_BATTLEFIELD].step != crate::mission_line::ONE_TO_BE_FEARED
        || fields[FEARED_BATTLEFIELD].opponents.len() != p::FEARED_WAVES.iter().sum::<usize>()
        || [BOGGELMANN_BATTLEFIELD, CRYPTONBERRY_BATTLEFIELD]
            .iter()
            .any(|i| fields[*i].step != crate::mission_line::CALM_BEFORE_THE_STORM)
        || fields[WARRIORS_PATH_BATTLEFIELD].step != crate::mission_line::WARRIORS_PATH
        || !PROMATHIA[usize::from(crate::mission_line::WARRIORS_PATH)]
            .grants
            .contains(&crate::key_items::KeyItem::LightOfAltaieu)
        || p::LATE_RESIDENTS.len() != LATE_ENTRANCES.len()
        || CHAPTERS_SIX_SEVEN_SESSION_ACTORS
            .iter()
            .any(|a| (a.id >> 12) != (0x01000 | u32::from(a.area)))
        || (MARBLE_BRIDGE_DOOR.id & 0xfff) != MARBLE_BRIDGE_DOOR.row
    {
        return Err("Promathia chapters 6 and 7 drifted from their steps or owned rows".into());
    }
    // Chapter 8 (27J): same-zone fights, each opened by its own resident of
    // its chapter 8 zone, on 8-1 (the three trios), 8-2 and 8-3.
    for (index, scene, entrance) in CHAPTER_EIGHT_ENTRANCES {
        let b = &fields[index];
        let zone = p::zone_by_scene(scene).ok_or("Chapter 8 entrance zone")?;
        if b.arena.is_some()
            || !b.fought()
            || !p::is_chapter_eight(zone.area)
            || !b
                .opponents
                .iter()
                .all(|o| p::battlefield_foes(zone.area).contains(o))
            || !p::chapter_eight_residents(zone.area).any(|r| r == entrance)
            || (entrance.id >> 12) != (0x01000 | u32::from(zone.area))
            || entrance_battlefield(scene, entrance.id) != Some(index)
        {
            return Err("Promathia chapter 8 battlefields drifted from their entrances".into());
        }
    }
    if RUAERN_BATTLEFIELDS
        .iter()
        .any(|i| fields[*i].step != crate::mission_line::GARDEN_OF_ANTIQUITY)
        || fields[IXGHRAH_BATTLEFIELD].step != crate::mission_line::A_FATE_DECIDED
        || fields[IXZDEI_BATTLEFIELD].step != crate::mission_line::WHEN_ANGELS_FALL
        || p::CHAPTER_EIGHT_RESIDENTS.len() != CHAPTER_EIGHT_ENTRANCES.len()
        || RUBIOUS_CRYSTALS.iter().any(|r| r.name != "Rubious Crystal")
        || IXGHRAH_ENTRANCE.name != "Cermet Portal"
        || IXZDEI_ENTRANCE.name != "Particle Gate"
        || RUAERN_BATTLEFIELDS
            .iter()
            .map(|i| fields[*i].opponents.len())
            .sum::<usize>()
            != p::RUAERN_FOES.len()
    {
        return Err("Promathia chapter 8 drifted from its steps or owned rows".into());
    }
    // 8-4 Dawn (27K): the last battlefield, an authored outcome with no
    // opponents or arena, opened by a Ru'Hmet Cermet Portal session actor
    // that is not a population resident.
    let dawn = &fields[DAWN_BATTLEFIELD];
    if fields.len() != PARADOX_BATTLEFIELD + 1
        || NUNYUNUWI_BATTLEFIELD + 1 != PARADOX_BATTLEFIELD
        || DAWN_BATTLEFIELD + 1 != DALHAM_BATTLEFIELD
        || DALHAM_BATTLEFIELD + 1 != NUNYUNUWI_BATTLEFIELD
        || dawn.step != DAWN
        || dawn.fought()
        || dawn.remote()
        || usize::from(DAWN) + 1 != PROMATHIA.len()
        || DAWN_ENTRANCE.name != "Cermet Portal"
        || DAWN_ENTRANCE.scene != p::GARDEN_OF_RU_HMET.scene
        || DAWN_ENTRANCE.area != p::GARDEN_OF_RU_HMET.area
        || (DAWN_ENTRANCE.id >> 12) != (0x01000 | u32::from(DAWN_ENTRANCE.area))
        || p::chapter_eight_residents(DAWN_ENTRANCE.area).any(|r| r.id == DAWN_ENTRANCE.id)
        || entrance_battlefield(DAWN_ENTRANCE.scene, DAWN_ENTRANCE.id) != Some(DAWN_BATTLEFIELD)
    {
        return Err("Promathia 8-4 Dawn drifted from its authored outcome".into());
    }
    // 7-4's Dalham (27L): the last battlefield, a late one of 7-4, a
    // same-zone fight opened by Bibiki Bay's "???" resident.
    let dalham = &fields[DALHAM_BATTLEFIELD];
    if dalham.step != crate::mission_line::CALM_BEFORE_THE_STORM
        || dalham.arena.is_some()
        || dalham.opponents != p::DALHAM_FOES
        || crate::mission_line::Promathia::LATE
            != [
                DALHAM_BATTLEFIELD,
                NUNYUNUWI_BATTLEFIELD,
                DAWN_BATTLEFIELD,
                PARADOX_BATTLEFIELD,
            ]
        || !p::bibiki_residents(p::BIBIKI_BAY.area).any(|r| r == DALHAM_ENTRANCE)
        || DALHAM_ENTRANCE.name != "???"
        || (DALHAM_ENTRANCE.id >> 12) != (0x01000 | u32::from(p::BIBIKI_BAY.area))
        || entrance_battlefield(BIBIKI_SCENE, DALHAM_ENTRANCE.id) != Some(DALHAM_BATTLEFIELD)
    {
        return Err("Promathia 7-4's Dalham drifted from Bibiki Bay".into());
    }
    // 5-1's Nunyunuwi (27O): the last battlefield, a late one of the 5-1
    // stage, a same-zone fight opened by the Stone Door session actor (not
    // a population resident), against Pso'Xja's owned row 281.
    let tumult = &fields[NUNYUNUWI_BATTLEFIELD];
    if tumult.step != ENDURING_TUMULT
        || tumult.arena.is_some()
        || tumult.opponents != p::NUNYUNUWI_FOES
        || stage(ENDURING_TUMULT).map(|s| s.actor) != Some(STONE_DOOR.id)
        || p::NUNYUNUWI_FOES[0].row != 281
        || p::NUNYUNUWI_FOES[0].name != "Nunyunuwi"
        || (p::NUNYUNUWI_FOES[0].id >> 12) != (0x01000 | u32::from(p::PSOXJA.area))
        || p::PSOXJA_GARGOYLES
            .iter()
            .any(|g| g.name != "Gargoyle" || (g.id >> 12) != (0x01000 | u32::from(p::PSOXJA.area)))
        || p::chapter_three_residents(p::PSOXJA.area).any(|r| r.id == STONE_DOOR.id)
        || p::PSOXJA_GARGOYLES
            .iter()
            .chain(&p::NUNYUNUWI_FOES)
            .any(|h| h.home.distance(STONE_DOOR.home) < 3.)
        || entrance_battlefield(PSOXJA_SCENE, STONE_DOOR.id) != Some(NUNYUNUWI_BATTLEFIELD)
    {
        return Err("Promathia 5-1's Nunyunuwi drifted from Pso'Xja".into());
    }
    // 8-4 Dawn's fight (27Q): the last battlefield, a late one of Dawn, an
    // arena fight in Empyreal Paradox against its owned row 1, opened at the
    // Cermet Portal like the authored outcome.
    let paradox = &fields[PARADOX_BATTLEFIELD];
    if paradox.step != DAWN
        || paradox.arena != Some(p::EMPYREAL_PARADOX.area)
        || paradox.opponents != p::DAWN_FOES
        || p::DAWN_FOES[0].row != 1
        || p::DAWN_FOES[0].name != "Promathia"
        || (p::DAWN_FOES[0].id >> 12) != (0x01000 | u32::from(p::EMPYREAL_PARADOX.area))
        || dawn_index(Reach::ALL, None) != PARADOX_BATTLEFIELD
        || dawn_index(Reach::ALL, Some(DAWN_BATTLEFIELD)) != DAWN_BATTLEFIELD
        || dawn_index(
            Reach {
                paradox: false,
                ..Reach::ALL
            },
            None,
        ) != DAWN_BATTLEFIELD
    {
        return Err("Promathia 8-4 Dawn's fight drifted from Empyreal Paradox".into());
    }
    // The Zilart epilogue it precedes in retail (steps 18 to 21) is the
    // frozen ZIL1 table; none of its steps needs anything this line grants.
    let zilart = &crate::mission_line::ZILART;
    let granted = PROMATHIA
        .iter()
        .flat_map(|s| s.grants.iter())
        .collect::<Vec<_>>();
    if zilart.len() != usize::from(ZILART_LAST_VERSE) + 1
        || ZILART_EPILOGUE.map(|i| zilart[usize::from(i)].name)
            != [
                "Storms of Fate",
                "Shadows of the Departed",
                "Apocalypse Nigh",
                "The Last Verse",
            ]
        || zilart
            .iter()
            .any(|s| s.requires.iter().any(|k| granted.contains(&k)))
    {
        return Err("The Zilart epilogue drifted from its documented gate".into());
    }
    if CHAPTER_THREE_SPEAKERS
        .iter()
        .any(|a| (a.id >> 12) != (0x01000 | u32::from(a.area)))
        || [CID.name, ESHANTARL.name, PRISHE.name] != ["Cid", "Esha'ntarl", "Prishe"]
    {
        return Err("Promathia chapter 3 speakers drifted from their owned tables".into());
    }
    for (i, s) in STAGES.iter().enumerate() {
        let step = PROMATHIA
            .get(usize::from(s.step))
            .ok_or("Promathia stage beyond the mission line")?;
        if s.dialogue.is_empty()
            || [s.prompt, s.early, s.log, s.after]
                .iter()
                .any(|t| t.is_empty())
            || !admitted_speaker(s.scene, s.actor)
            // Only a late battlefield (27O: 5-1's Nunyunuwi) may share a
            // stage's step.
            || crate::battlefield::PROMATHIA
                .iter()
                .enumerate()
                .any(|(j, b)| {
                    b.step == s.step && !crate::mission_line::Promathia::LATE.contains(&j)
                })
            || STAGES[..i].iter().any(|o| o.step >= s.step)
        {
            return Err(format!("Invalid Promathia stage for {}", step.name));
        }
        for k in step.grants {
            let line = format!("Key item obtained: {}.", k.label());
            if !s.dialogue.contains(&line.as_str()) {
                return Err(format!("{} does not announce its key item", step.name));
            }
        }
    }
    // The step before an unavailable one is staged (its speaker names the
    // wait) or fought (its entrance does).
    for u in UNAVAILABLE {
        if u == 0
            || stage(u - 1).is_none()
                && crate::mission_line::Promathia::battlefield_for(u - 1).is_none()
        {
            return Err("Promathia wait is not announced".into());
        }
    }
    let r = p::SAFEHOLD_RESIDENTS;
    if r[0].name != "Justinius"
        || r[1].name != "Despachiaire"
        || MONBERAUX.name != "Monberaux"
        || PHERIMOCIEL.name != "Pherimociel"
        || SESSION_ACTORS
            .iter()
            .any(|a| (a.id >> 12) != (0x01000 | u32::from(a.area)) || (a.id & 0xfff) != a.row)
    {
        return Err("Promathia stage speakers drifted from their owned rows".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::key_items::KeyItem;
    fn cx(completed: u8) -> Context {
        let mut progress = PromathiaProgress::default();
        let mut keys = KeyItems::default();
        let mut fields = crate::battlefield::Ledger::default();
        while progress.completed() < completed {
            if progress.completed() == MOTHERCRYSTALS {
                for i in 0..3 {
                    assert!(fields.enter(i));
                    fields.resolve(crate::battlefield::Outcome::Won);
                }
            }
            if progress.completed() == p::ANCIENT_VOWS {
                assert!(fields.enter(ANCIENT_VOWS_BATTLEFIELD));
                fields.resolve(crate::battlefield::Outcome::Won);
            }
            if progress.completed() == p::ROAD_FORKS {
                for i in ROAD_FORKS_BATTLEFIELDS {
                    assert!(fields.enter(i));
                    fields.resolve(crate::battlefield::Outcome::Won);
                }
            }
            if progress.completed() == p::DARKNESS_NAMED {
                assert!(fields.enter(DARKNESS_NAMED_BATTLEFIELD));
                fields.resolve(crate::battlefield::Outcome::Won);
            }
            for (step, index) in [
                (p::THE_SAVAGE, SAVAGE_BATTLEFIELD),
                (p::SECRETS_OF_WORSHIP, WORSHIP_BATTLEFIELD),
            ] {
                if progress.completed() == step {
                    assert!(fields.enter(index));
                    fields.resolve(crate::battlefield::Outcome::Won);
                }
            }
            if progress.completed() == p::DESIRES_OF_EMPTINESS {
                assert!(fields.enter(DESIRES_BATTLEFIELD));
                fields.resolve(crate::battlefield::Outcome::Won);
            }
            if progress.completed() == THREE_PATHS {
                for i in [
                    CENTURY_BATTLEFIELD,
                    HEAD_WIND_BATTLEFIELD,
                    FLAMES_BATTLEFIELD,
                ] {
                    assert!(fields.enter(i));
                    fields.resolve(crate::battlefield::Outcome::Won);
                }
                assert!(progress
                    .mark(ml::LOUVERANCE_BITS | ml::TENZEN_BITS | ml::ULMIA_BITS)
                    .unwrap());
            }
            for (step, index) in LATE_ENTRANCES
                .iter()
                .chain(&CHAPTER_EIGHT_ENTRANCES)
                .map(|(i, _, _)| *i)
                .chain([DALHAM_BATTLEFIELD, NUNYUNUWI_BATTLEFIELD])
                .map(|i| (crate::battlefield::PROMATHIA[i].step, i))
            {
                if progress.completed() == step {
                    assert!(fields.enter(index));
                    fields.resolve(crate::battlefield::Outcome::Won);
                }
            }
            assert!(progress.complete(&mut keys, &fields).unwrap());
        }
        Context {
            progress,
            keys,
            eligible: true,
            fields,
            reach: Reach::ALL,
        }
    }
    #[test]
    fn the_zilart_epilogue_gate_never_references_this_line() {
        // 27K: Rise of the Zilart's steps 18-21 (Storms of Fate, Shadows of
        // the Departed, Apocalypse Nigh, The Last Verse) are walked to the
        // finale with no Chains of Promathia state at all: their gate is the
        // ZIL1 step table and the BCF1 record. Retail's dependency (Storms of
        // Fate after Dawn) is documented, not enforced, so Zilart-only saves
        // and packages keep working.
        use crate::mission_line::{Progress, ZILART};
        let mut zilart = Progress::default();
        let mut keys = KeyItems::default();
        let mut record = crate::battlefield::Record::default();
        let mut seen = Vec::new();
        while let Some(step) = zilart.current() {
            if ZILART_EPILOGUE.contains(&zilart.completed()) {
                seen.push(step.name);
            }
            if let Some(i) = crate::battlefield::for_step(zilart.completed()) {
                assert_eq!(
                    zilart.blocker(&keys, &record),
                    Some("Win this mission's battlefield first")
                );
                assert!(record.enter(i));
                record.resolve(crate::battlefield::Outcome::Won);
            }
            assert_eq!(zilart.blocker(&keys, &record), None, "{}", step.name);
            assert!(zilart.complete(&mut keys, &record).unwrap());
        }
        assert!(zilart.finished());
        assert_eq!(
            seen,
            [
                "Storms of Fate",
                "Shadows of the Departed",
                "Apocalypse Nigh",
                "The Last Verse"
            ]
        );
        assert_eq!(
            ZILART[usize::from(ZILART_LAST_VERSE)].name,
            "The Last Verse"
        );
        assert!(!keys.promathia_used(), "no Promathia key item involved");
        // This line ends at Dawn: no 8-5 step duplicates The Last Verse.
        assert_eq!(PROMATHIA.last().unwrap().name, "Dawn");
        assert!(PROMATHIA.iter().all(|s| s.name != "The Last Verse"));
    }
    #[test]
    fn stages_cover_every_available_step_and_stop_at_three_paths() {
        validate_definition().unwrap();
        assert_eq!(
            STAGES.map(|s| s.step),
            [0, 1, 3, 4, 5, 6, 8, 9, 11, 13, 16, 17, 20, 22, 24, 25, 26]
        );
        assert!(
            UNAVAILABLE.is_empty(),
            "27K: no step waits on missing content"
        );
        assert_eq!(PROMATHIA[usize::from(DAWN)].name, "Dawn");
        assert_eq!(
            PROMATHIA[usize::from(GARDEN_OF_ANTIQUITY)].name,
            "Garden of Antiquity"
        );
        // 27I: the line runs to 8-1 with every chapter 6 and 7 fight won and
        // the Light of Al'Taieu; a catalog without chapters 6 and 7 keeps
        // the 27H2 stop at 6-1 with its text.
        let end = cx(GARDEN_OF_ANTIQUITY);
        assert!(end.keys.has(KeyItem::LightOfAltaieu));
        assert!(!cx(crate::mission_line::WARRIORS_PATH)
            .keys
            .has(KeyItem::LightOfAltaieu));
        // 27J: without the chapter 8 zones (r11) the line keeps the 27I
        // stop at 8-1; with them it is played and waits at 8-4 Dawn.
        let r11 = Reach {
            chapter_eight: false,
            ..Reach::ALL
        };
        assert!(status(end.progress, r11).contains(CHAPTER_EIGHT_NOTE));
        assert!(!waiting(end.progress, Reach::ALL));
        assert_eq!(
            status(end.progress, Reach::ALL),
            "Chains of Promathia: Garden of Antiquity."
        );
        // 27K: without the Dawn policy (r12) the line keeps the 27J stop at
        // Dawn with its text; with it Dawn is played (an authored outcome).
        let r12 = Reach {
            dawn: false,
            ..Reach::ALL
        };
        let dawn = cx(DAWN);
        assert!(status(dawn.progress, r12).contains("Dawn (unavailable)"));
        assert!(status(dawn.progress, r12).contains(DAWN_NOTE));
        assert_eq!(
            status(dawn.progress, Reach::ALL),
            "Chains of Promathia: Dawn."
        );
        assert!(!r12.battlefield(DAWN_BATTLEFIELD) && Reach::ALL.battlefield(DAWN_BATTLEFIELD));
        assert!(!Reach {
            chapter_eight: false,
            ..Reach::ALL
        }
        .dawn());
        assert_eq!(entrance_name(DAWN_BATTLEFIELD), "Cermet Portal");
        assert_eq!(
            entrance_battlefield(RU_HMET_SCENE, DAWN_ENTRANCE.id),
            Some(DAWN_BATTLEFIELD)
        );
        // The Dawn portal's pages in r13-r18 (no Empyreal Paradox): dormant
        // before 8-4, the authored entry, the authored settle, then the
        // completed line.
        let r18 = Reach {
            paradox: false,
            ..Reach::ALL
        };
        let mut at = dawn;
        at.reach = r18;
        let page = |cx: Context| pages(cx, RU_HMET_SCENE, DAWN_ENTRANCE.id).unwrap();
        assert!(page(at)[1].contains("Its outcome is authored"));
        // 27Q: with Empyreal Paradox the same portal names the real fight.
        let fought = Context {
            reach: Reach::ALL,
            ..at
        };
        assert!(page(fought)[1].contains("Promathia waits"));
        assert_eq!(dawn_index(Reach::ALL, None), PARADOX_BATTLEFIELD);
        assert_eq!(dawn_index(r18, None), DAWN_BATTLEFIELD);
        assert!(
            !r18.battlefield(PARADOX_BATTLEFIELD) && Reach::ALL.battlefield(PARADOX_BATTLEFIELD)
        );
        assert!(page(cx(crate::mission_line::WHEN_ANGELS_FALL))[0].contains("dark and cold"));
        assert!(at.fields.enter(DAWN_BATTLEFIELD));
        assert!(page(at)[1].contains("authored outcome, not a simulated battle"));
        at.fields.resolve(crate::battlefield::Outcome::Won);
        assert!(at
            .progress
            .complete(&mut at.keys, &at.fields.waive(PARADOX_BATTLEFIELD))
            .unwrap());
        assert!(at.progress.finished());
        assert!(page(at)[1].contains("Chains of Promathia is complete"));
        assert_eq!(
            status(at.progress, r18),
            "Chains of Promathia: every mission is complete (Dawn was an authored outcome)."
        );
        assert_eq!(
            status(at.progress, Reach::ALL),
            "Chains of Promathia: every mission is complete."
        );
        assert!(at.fields.consistent_with(at.progress.completed()).is_ok());
        // In r12 the portal is not part of the catalog: it never speaks.
        at.reach = r12;
        assert!(pages(at, RU_HMET_SCENE, DAWN_ENTRANCE.id).is_none());
        assert!(
            !r11.battlefield(IXGHRAH_BATTLEFIELD) && Reach::ALL.battlefield(IXGHRAH_BATTLEFIELD)
        );
        assert!(!Reach {
            chapters_six_seven: false,
            ..Reach::ALL
        }
        .chapter_eight());
        let r10 = Reach {
            chapters_six_seven: false,
            ..Reach::ALL
        };
        let six = cx(FOR_WHOM_THE_VERSE).progress;
        assert!(waiting(six, r10) && !waiting(six, Reach::ALL));
        assert_eq!(
            status(six, r10),
            format!(
                "Chains of Promathia: For Whom the Verse is Sung (unavailable). {CHAPTER_SIX_NOTE}"
            )
        );
        assert!(due(six, UPPER_JEUNO_SCENE, MARBLE_BRIDGE_DOOR.id).is_some());
        // Speakers with two stages speak for the right one.
        let walnut = |done| {
            stage_for(
                cx(done).progress,
                Reach::ALL,
                SAFEHOLD_SCENE,
                WALNUT_DOOR.id,
            )
            .unwrap()
            .step
        };
        assert_eq!(walnut(10), SHELTERING_DOUBT);
        assert_eq!(walnut(SHELTERING_DOUBT), SHELTERING_DOUBT);
        assert_eq!(walnut(20), SHELTERING_DOUBT);
        assert_eq!(
            walnut(crate::mission_line::CHAINS_AND_BONDS),
            crate::mission_line::CHAINS_AND_BONDS
        );
        assert_eq!(
            walnut(GARDEN_OF_ANTIQUITY),
            crate::mission_line::CHAINS_AND_BONDS
        );
        assert_eq!(
            stage_for(
                cx(GARDEN_OF_ANTIQUITY).progress,
                r10,
                METALWORKS_SCENE,
                CID.id
            )
            .unwrap()
            .step,
            CALL_OF_THE_WYRMKING,
            "r10 never reaches Cid's 7-3 stage"
        );
        assert_eq!(PROMATHIA[usize::from(THREE_PATHS)].name, "Three Paths");
        assert_eq!(
            PROMATHIA[usize::from(FOR_WHOM_THE_VERSE)].name,
            "For Whom the Verse is Sung"
        );
        assert_eq!(
            PROMATHIA[usize::from(ENDURING_TUMULT)].name,
            "The Enduring Tumult of War"
        );
        assert_eq!(
            PROMATHIA[usize::from(p::DESIRES_OF_EMPTINESS)].name,
            "Desires of Emptiness"
        );
        assert_eq!(
            PROMATHIA[usize::from(SHELTERING_DOUBT)].name,
            "Sheltering Doubt"
        );
        assert_eq!(
            PROMATHIA[usize::from(CALL_OF_THE_WYRMKING)].name,
            "The Call of the Wyrmking"
        );
        assert_eq!(
            PROMATHIA[usize::from(DISTANT_BELIEFS)].name,
            "Distant Beliefs"
        );
        assert_eq!(PROMATHIA[usize::from(p::ANCIENT_VOWS)].name, "Ancient Vows");
        assert_eq!(
            PROMATHIA[usize::from(MOTHERCRYSTALS)].name,
            "The Mothercrystals"
        );
        let p = PromathiaProgress::default();
        assert!(due(p, UPPER_JEUNO_SCENE, MONBERAUX.id).is_some());
        assert!(due(p, RULUDE_SCENE, PHERIMOCIEL.id).is_none());
        // Owned identities: Upper Jeuno 244 row 1, Ru'Lude 243 row 15.
        assert_eq!(MONBERAUX.id, 0x010f4001);
        assert_eq!(PHERIMOCIEL.id, 0x010f300f);
        assert_eq!(JUSTINIUS, 0x0101a00a);
        assert_eq!(DESPACHIAIRE, 0x0101a009);
        // The Memory Flux rows of each Promyvion's own table.
        assert_eq!(
            SPIRE_ENTRANCES.map(|e| (e.area, e.id, e.row)),
            [
                (16, 0x01010136, 303),
                (18, 0x0101214f, 328),
                (20, 0x01014146, 319)
            ]
        );
        // At 1-3 no speaker's talk is due; with the Spires it is not a wait.
        let at = cx(2).progress;
        let r3 = Reach {
            spires: true,
            chapter_two: false,
            chapter_three: false,
            chapter_four: false,
            chapter_five: false,
            louverance: false,
            three_paths: false,
            chapters_six_seven: false,
            chapter_eight: false,
            dawn: false,
            bibiki: false,
            teleports: false,
            psoxja: false,
            paradox: false,
        };
        assert!(!waiting(at, Reach::ALL) && waiting(at, Reach::default()));
        for s in STAGES {
            assert!(due(at, s.scene, s.actor).is_none());
        }
        assert_eq!(
            status(at, Reach::ALL),
            "Chains of Promathia: The Mothercrystals."
        );
        assert!(status(at, Reach::default()).contains(SPIRES_ABSENT_NOTE));
        // After 2-2 the line stops at 2-3 without the chapter 2 zones only.
        let two = cx(5).progress;
        assert!(waiting(two, r3) && !waiting(two, Reach::ALL));
        assert!(status(two, r3).contains("Distant Beliefs (unavailable)"));
        assert!(status(two, r3).contains(CHAPTER_TWO_ABSENT_NOTE));
        assert_eq!(
            status(two, Reach::ALL),
            "Chains of Promathia: Distant Beliefs."
        );
        assert!(due(two, PHOMIUNA_SCENE, IRON_GATE).is_some());
        // At 2-5 no speaker is due: it is fought.
        let vows = cx(7).progress;
        assert!(!waiting(vows, Reach::ALL));
        for s in STAGES {
            assert!(due(vows, s.scene, s.actor).is_none());
        }
        // After 2-5 the line stops at 3-1 without the chapter 3 zones only
        // (the 27D text), and continues with them.
        let r4 = Reach {
            chapter_three: false,
            chapter_four: false,
            chapter_five: false,
            ..Reach::ALL
        };
        let three = cx(8).progress;
        assert!(waiting(three, r4) && !waiting(three, Reach::ALL));
        assert!(status(three, r4).contains("The Call of the Wyrmking (unavailable)"));
        assert!(status(three, r4).contains(CHAPTER_THREE_ABSENT_NOTE));
        assert_eq!(
            status(three, Reach::ALL),
            "Chains of Promathia: The Call of the Wyrmking."
        );
        assert!(due(three, METALWORKS_SCENE, CID.id).is_some());
        // At 3-3 and 3-5 no speaker is due: they are fought.
        for at in [p::ROAD_FORKS, p::DARKNESS_NAMED] {
            let fought = cx(at).progress;
            assert!(!waiting(fought, Reach::ALL));
            for s in STAGES {
                assert!(due(fought, s.scene, s.actor).is_none());
            }
        }
        // After 3-5 the line stops at 4-1 without the chapter 4 zones only
        // (the 27E text), and continues with them.
        let r5 = Reach {
            chapter_four: false,
            chapter_five: false,
            ..Reach::ALL
        };
        let four = cx(13).progress;
        assert!(waiting(four, r5) && !waiting(four, Reach::ALL));
        assert!(status(four, r5).contains("Sheltering Doubt (unavailable)"));
        assert!(status(four, r5).contains(CHAPTER_FOUR_ABSENT_NOTE));
        assert_eq!(
            status(four, Reach::ALL),
            "Chains of Promathia: Sheltering Doubt."
        );
        assert!(due(four, SAFEHOLD_SCENE, WALNUT_DOOR.id).is_some());
        // At 4-2 and 4-3 no speaker is due: they are fought.
        for at in [p::THE_SAVAGE, p::SECRETS_OF_WORSHIP] {
            let fought = cx(at).progress;
            assert!(!waiting(fought, Reach::ALL));
            for s in STAGES {
                assert!(due(fought, s.scene, s.actor).is_none());
            }
        }
        assert!(due(cx(16).progress, SEALIONS_DEN_SCENE, DEN_PRISHE.id).is_some());
        // After 4-4 the line stops at 5-1 without the chapter 5 zones only
        // (the 27F text), and continues with them.
        let r6 = Reach {
            chapter_five: false,
            ..Reach::ALL
        };
        let five = cx(17).progress;
        assert!(waiting(five, r6) && !waiting(five, Reach::ALL));
        assert!(status(five, r6).contains("The Enduring Tumult of War (unavailable)"));
        assert!(status(five, r6).contains(CHAPTER_FIVE_ABSENT_NOTE));
        assert_eq!(
            status(five, Reach::ALL),
            "Chains of Promathia: The Enduring Tumult of War."
        );
        assert!(due(five, PSOXJA_SCENE, STONE_DOOR.id).is_some());
        assert!(due(five, VAHZL_SCENE, STONE_DOOR.id).is_none());
        // At 5-2 no speaker is due: it is fought.
        let fought = cx(p::DESIRES_OF_EMPTINESS).progress;
        assert!(!waiting(fought, Reach::ALL));
        for s in STAGES {
            assert!(due(fought, s.scene, s.actor).is_none());
        }
        // After 5-2 the line stops at 5-3 in a catalog without Louverance's
        // path (the r7 shape, its 27G text); with it 5-3 is played (27H)
        // until that path is walked.
        let end = cx(19).progress;
        let r7 = Reach {
            louverance: false,
            ..Reach::ALL
        };
        assert!(waiting(end, r7));
        assert!(status(end, r7).contains("Three Paths (unavailable)"));
        assert!(status(end, r7).contains(UNAVAILABLE_NOTE));
        assert!(!waiting(end, Reach::ALL));
        assert_eq!(status(end, Reach::ALL), "Chains of Promathia: Three Paths.");
        assert!(cx(19).keys.has(KeyItem::LightOfVahzl));
        assert!(!cx(18).keys.has(KeyItem::LightOfVahzl));
        assert_eq!(
            status(cx(1).progress, Reach::ALL),
            "Chains of Promathia: Below the Arks."
        );
    }
    #[test]
    fn speakers_always_speak_and_name_the_wait() {
        // Before, current, just after and long after each step.
        let early = pages(cx(0), SAFEHOLD_SCENE, JUSTINIUS).unwrap();
        assert!(early[0].contains("bars the way"));
        assert_eq!(early.len(), 1);
        // At 1-3 with the Spires nobody names a wait; without them, they do.
        assert_eq!(pages(cx(2), SAFEHOLD_SCENE, JUSTINIUS).unwrap().len(), 1);
        let mut absent = cx(2);
        absent.reach = Reach::default();
        assert_eq!(
            pages(absent, SAFEHOLD_SCENE, JUSTINIUS).unwrap()[1],
            SPIRES_ABSENT_NOTE
        );
        assert!(!pages(cx(2), RULUDE_SCENE, PHERIMOCIEL.id)
            .unwrap()
            .iter()
            .any(|l| l.contains("not in this")));
        assert!(pages(cx(2), RULUDE_SCENE, PHERIMOCIEL.id)
            .unwrap()
            .last()
            .unwrap()
            .contains("Memory Flux"));
        // After 2-2 without the chapter 2 zones Despachiaire names the stop
        // at 2-3; with them he does not, and the Iron Gate is due.
        let mut r3 = cx(5);
        r3.reach.chapter_two = false;
        assert_eq!(
            pages(r3, SAFEHOLD_SCENE, DESPACHIAIRE)
                .unwrap()
                .last()
                .unwrap(),
            CHAPTER_TWO_ABSENT_NOTE
        );
        assert!(!pages(cx(5), SAFEHOLD_SCENE, DESPACHIAIRE)
            .unwrap()
            .iter()
            .any(|l| l.contains("not in this")));
        assert!(pages(cx(5), PHOMIUNA_SCENE, IRON_GATE).unwrap()[0].contains("Iron Gate"));
        assert!(
            pages(r3, PHOMIUNA_SCENE, IRON_GATE).is_none(),
            "chapter 2 speakers need its zones"
        );
        assert!(pages(cx(4), MISAREAUX_SCENE, ULMIA).unwrap()[0].contains("hums"));
        assert!(pages(cx(6), MISAREAUX_SCENE, ULMIA).unwrap()[0].contains("harp"));
        assert!(pages(cx(7), MISAREAUX_SCENE, ULMIA)
            .unwrap()
            .last()
            .unwrap()
            .contains("Monarch Linn"));
        assert!(pages(cx(8), MISAREAUX_SCENE, ULMIA).unwrap()[0].contains("plays softly"));
        assert!(pages(cx(0), UPPER_JEUNO_SCENE, MONBERAUX.id).unwrap()[0].contains("Delkfutt"));
        assert_eq!(
            pages(cx(1), UPPER_JEUNO_SCENE, MONBERAUX.id)
                .unwrap()
                .last()
                .unwrap(),
            "Key item obtained: Mysterious Amulet."
        );
        assert!(pages(cx(2), UPPER_JEUNO_SCENE, MONBERAUX.id).unwrap()[0].contains("amulet close"));
        // A missing amulet or lights is named; ineligible characters are told so.
        let mut c = cx(1);
        assert!(c.keys.take(KeyItem::MysteriousAmulet));
        assert!(pages(c, RULUDE_SCENE, PHERIMOCIEL.id).unwrap()[0].contains("key item is missing"));
        let mut c = cx(3);
        assert!(c.keys.take(KeyItem::LightOfDem));
        assert!(pages(c, SAFEHOLD_SCENE, JUSTINIUS).unwrap()[0].contains("key item is missing"));
        let mut c = cx(4);
        c.eligible = false;
        assert!(pages(c, SAFEHOLD_SCENE, DESPACHIAIRE).unwrap()[0].contains("sworn adventurer"));
        // Foreign scene or actor: nothing.
        assert!(pages(cx(0), RULUDE_SCENE, MONBERAUX.id).is_none());
        assert!(pages(cx(0), SAFEHOLD_SCENE, 0x0101a004).is_none());
    }
    #[test]
    fn memory_flux_entrances_speak_for_their_spire() {
        let [holla, dem, _] = SPIRE_ENTRANCES;
        let say = |c: Context, e: &SessionActor| pages(c, e.scene, e.id).unwrap()[0].clone();
        assert!(say(cx(1), &holla).contains("still and silent"));
        assert!(say(cx(2), &holla).contains("Examine it to enter"));
        assert!(say(cx(2), &holla).contains("Wreaker"));
        let mut open = cx(2);
        assert!(open.fields.enter(0));
        assert!(say(open, &holla).contains("draws you into the Spire of Holla"));
        assert!(say(open, &dem).contains("Another Spire"));
        open.fields.resolve(crate::battlefield::Outcome::Won);
        assert!(say(open, &holla).contains("already yours"));
        assert!(say(open, &dem).contains("Progenerator"));
        assert!(say(cx(3), &dem).contains("already yours"));
        let mut ineligible = cx(2);
        ineligible.eligible = false;
        assert!(say(ineligible, &holla).contains("sworn adventurer"));
        // Without the Spires the entrances have no pages (and are not added).
        let mut absent = cx(2);
        absent.reach.spires = false;
        assert!(pages(absent, holla.scene, holla.id).is_none());
        // An entrance identity in another scene is nothing.
        assert!(pages(cx(2), dem.scene, holla.id).is_none());
        assert_eq!(entrance_battlefield(dem.scene, dem.id), Some(1));
        assert_eq!(entrance_battlefield(holla.scene, dem.id), None);
    }
    #[test]
    fn the_spatial_displacement_speaks_for_monarch_linn() {
        let e = LINN_ENTRANCE;
        let scene = p::RIVERNE_A01.scene;
        let say = |c: Context| pages(c, scene, e.id).unwrap();
        assert_eq!(
            entrance_battlefield(scene, e.id),
            Some(ANCIENT_VOWS_BATTLEFIELD)
        );
        assert_eq!(entrance_battlefield(MISAREAUX_SCENE, e.id), None);
        assert_eq!(
            entrance_name(ANCIENT_VOWS_BATTLEFIELD),
            "Spatial Displacement"
        );
        assert_eq!(entrance_name(0), "Memory Flux");
        assert!(say(cx(6))[0].contains("nowhere you can follow"));
        assert!(say(cx(7))[0].contains("Examine it to enter"));
        assert!(say(cx(7))[0].contains("Mammet-19 Epsilon"));
        let mut open = cx(7);
        assert!(open.fields.enter(ANCIENT_VOWS_BATTLEFIELD));
        assert!(say(open)[0].contains("draws you into Monarch Linn"));
        // Won: still, and without the chapter 3 zones it names the stop at
        // 3-1; with them it names nothing.
        let mut r4 = cx(8);
        r4.reach.chapter_three = false;
        let done = say(r4);
        assert!(done[0].contains("vows at Monarch Linn are kept"));
        assert_eq!(done.last().unwrap(), CHAPTER_THREE_ABSENT_NOTE);
        assert_eq!(say(cx(8)).len(), 1);
        let mut ineligible = cx(7);
        ineligible.eligible = false;
        assert!(say(ineligible)[0].contains("sworn adventurer"));
        // Without the chapter 2 zones it has no pages; the Spires do not
        // need them.
        let mut r3 = cx(7);
        r3.reach.chapter_two = false;
        assert!(pages(r3, scene, e.id).is_none());
        assert!(pages(r3, SPIRE_ENTRANCES[0].scene, SPIRE_ENTRANCES[0].id).is_some());
        assert!(!Reach::default().battlefield(ANCIENT_VOWS_BATTLEFIELD));
        assert!(r3.reach.battlefield(0) && !r3.reach.battlefield(ANCIENT_VOWS_BATTLEFIELD));
    }
    #[test]
    fn chapter_three_entrances_speak_for_their_fights() {
        let ivy = (p::CARPENTERS_LANDING.scene, IVY_ENTRANCE.id);
        let sand = (p::ATTOHWA_CHASM.scene, LIOUMERE_ENTRANCE.id);
        let maw = (MAW_ENTRANCE.scene, MAW_ENTRANCE.id);
        let say = |c: Context, (scene, id): (u64, u32)| pages(c, scene, id).unwrap();
        assert_eq!(entrance_battlefield(ivy.0, ivy.1), Some(4));
        assert_eq!(entrance_battlefield(sand.0, sand.1), Some(5));
        assert_eq!(entrance_battlefield(maw.0, maw.1), Some(6));
        assert_eq!(entrance_battlefield(sand.0, ivy.1), None);
        assert_eq!(
            (entrance_name(4), entrance_name(5), entrance_name(6)),
            ("???", "Loose Sand", "???")
        );
        // Before 3-3 / 3-5: dormant.
        assert!(say(cx(9), ivy)[0].contains("Nothing stirs yet"));
        assert!(say(cx(11), maw)[0].contains("nowhere you can follow"));
        // At 3-3 both open, in either order; one won leaves the other open.
        assert!(say(cx(10), ivy)[0].contains("Examine it to enter"));
        assert!(say(cx(10), sand)[0].contains("Lioumere"));
        let mut open = cx(10);
        assert!(open.fields.enter(5));
        assert!(say(open, sand)[0].contains("broken loose"));
        assert!(say(open, ivy)[0].contains("Another battlefield"));
        open.fields.resolve(crate::battlefield::Outcome::Won);
        assert!(say(open, sand)[0].contains("Lioumere is gone"));
        assert!(say(open, ivy)[0].contains("Overgrown Ivy"));
        // At 3-5 the Maw opens; won, it names the stop at 4-1.
        assert!(say(cx(12), maw)[0].contains("Diabolos"));
        let mut inside = cx(12);
        assert!(inside.fields.enter(DARKNESS_NAMED_BATTLEFIELD));
        assert!(say(inside, maw)[0].contains("draws you into The Shrouded Maw"));
        let mut r5 = cx(13);
        r5.reach.chapter_four = false;
        let done = say(r5, maw);
        assert!(done[0].contains("Darkness has been named"));
        assert_eq!(done.last().unwrap(), CHAPTER_FOUR_ABSENT_NOTE);
        assert_eq!(say(cx(13), maw).len(), 1);
        // Without the chapter 3 capability none of them has pages.
        let mut r4 = cx(12);
        r4.reach.chapter_three = false;
        r4.reach.chapter_four = false;
        for (scene, id) in [ivy, sand, maw] {
            assert!(pages(r4, scene, id).is_none());
        }
        assert!(pages(r4, METALWORKS_SCENE, CID.id).is_none());
        assert!(!r4.reach.battlefield(6) && r4.reach.battlefield(3));
        let mut ineligible = cx(10);
        ineligible.eligible = false;
        assert!(say(ineligible, ivy)[0].contains("sworn adventurer"));
        // The speakers: Cid, Esha'ntarl and Prishe in order.
        assert!(pages(cx(8), METALWORKS_SCENE, CID.id).unwrap()[0].contains("Riverne"));
        assert!(pages(cx(8), RULUDE_SCENE, ESHANTARL.id).unwrap()[0].contains("occupied"));
        assert!(pages(cx(10), RULUDE_SCENE, ESHANTARL.id)
            .unwrap()
            .iter()
            .any(|l| l.contains("Carpenters' Landing")));
        assert!(pages(cx(11), LOWER_JEUNO_SCENE, PRISHE.id).unwrap()[0].contains("both roads"));
        assert!(pages(cx(12), LOWER_JEUNO_SCENE, PRISHE.id)
            .unwrap()
            .iter()
            .any(|l| l.contains("Tahrongi")));
    }
    #[test]
    fn chapter_four_speakers_and_entrances_speak_in_order() {
        let door = (SAFEHOLD_SCENE, WALNUT_DOOR.id);
        let gate = (MISAREAUX_SCENE, SAVAGE_ENTRANCE.id);
        let lectern = (SACRARIUM_SCENE, WORSHIP_ENTRANCE.id);
        let prishe = (SEALIONS_DEN_SCENE, DEN_PRISHE.id);
        let say = |c: Context, (scene, id): (u64, u32)| pages(c, scene, id).unwrap();
        assert_eq!(
            entrance_battlefield(gate.0, gate.1),
            Some(SAVAGE_BATTLEFIELD)
        );
        assert_eq!(
            entrance_battlefield(lectern.0, lectern.1),
            Some(WORSHIP_BATTLEFIELD)
        );
        assert_eq!(entrance_battlefield(door.0, door.1), None);
        assert_eq!(entrance_battlefield(SAFEHOLD_SCENE, gate.1), None);
        assert_eq!(
            (entrance_name(7), entrance_name(8)),
            ("Dilapidated Gate", "???")
        );
        // 4-1: the Walnut Door is shut before, speaks when due, then names
        // the gate.
        assert!(say(cx(12), door)[0].contains("Voices murmur"));
        assert!(say(cx(13), door)[0].contains("raised voices"));
        assert!(say(cx(14), door)
            .iter()
            .any(|l| l.contains("Dilapidated Gate on Misareaux Coast")));
        assert!(say(cx(15), door)[0].contains("nothing more"));
        // 4-2: the gate opens Ouryu's fight at 4-2 only.
        assert!(say(cx(13), gate)[0].contains("barred"));
        assert!(say(cx(14), gate)[0].contains("Examine it to enter"));
        assert!(say(cx(14), gate)[0].contains("Ouryu"));
        let mut inside = cx(14);
        assert!(inside.fields.enter(SAVAGE_BATTLEFIELD));
        assert!(say(inside, gate)[0].contains("into Monarch Linn"));
        assert!(say(inside, lectern)[0].contains("Nothing stirs"));
        assert!(say(cx(15), gate)[0].contains("Sacrarium"));
        // 4-3: the classroom opens Mariselle's.
        assert!(say(cx(15), lectern)[0].contains("Old Professor Mariselle"));
        let mut class = cx(15);
        assert!(class.fields.enter(WORSHIP_BATTLEFIELD));
        assert!(say(class, lectern)[0].contains("Defeat them"));
        assert!(say(class, gate)[0].contains("Sacrarium"));
        assert!(say(cx(16), lectern)[0].contains("Sealion's Den"));
        // 4-4: Prishe on the deck, then the stop at 5-1.
        assert!(say(cx(15), prishe)[0].contains("clouds"));
        assert!(say(cx(16), prishe)[0].contains("Sacrarium"));
        let after = say(cx(17), prishe);
        assert!(after.iter().any(|l| l.contains("heretic")));
        assert!(after.last().unwrap().contains("Keep your blade sharp"));
        let mut r6 = cx(17);
        r6.reach.chapter_five = false;
        assert_eq!(say(r6, prishe).last().unwrap(), CHAPTER_FIVE_ABSENT_NOTE);
        // Without the chapter 4 capability none of them has pages.
        let mut r5 = cx(14);
        r5.reach.chapter_four = false;
        for (scene, id) in [door, gate, lectern, prishe] {
            assert!(pages(r5, scene, id).is_none());
        }
        assert!(!r5.reach.battlefield(SAVAGE_BATTLEFIELD) && r5.reach.battlefield(6));
        let mut ineligible = cx(14);
        ineligible.eligible = false;
        assert!(say(ineligible, gate)[0].contains("sworn adventurer"));
    }
    #[test]
    fn chapter_five_door_and_memory_flux_speak_in_order() {
        let door = (PSOXJA_SCENE, STONE_DOOR.id);
        let flux = (VAHZL_SCENE, VAHZL_ENTRANCE.id);
        let say = |c: Context, (scene, id): (u64, u32)| pages(c, scene, id).unwrap();
        assert_eq!(
            entrance_battlefield(flux.0, flux.1),
            Some(DESIRES_BATTLEFIELD)
        );
        // From 27O the door is Nunyunuwi's entrance, reached only with
        // Pso'Xja's extended shape.
        assert_eq!(
            entrance_battlefield(door.0, door.1),
            Some(NUNYUNUWI_BATTLEFIELD)
        );
        assert_eq!(entrance_battlefield(PSOXJA_SCENE, flux.1), None);
        assert_eq!(entrance_name(DESIRES_BATTLEFIELD), "Memory Flux");
        assert_eq!(
            (
                STONE_DOOR.id,
                STONE_DOOR.row,
                VAHZL_ENTRANCE.id,
                VAHZL_ENTRANCE.row
            ),
            (0x0100916d, 357, 0x0101617c, 373)
        );
        // 5-1 in the r16 shape (no extended Pso'Xja): the Stone Door is shut
        // before, speaks when due (the authored Nunyunuwi outcome), then
        // names the Promyvion.
        let r16 = |mut c: Context| {
            c.reach.psoxja = false;
            c
        };
        assert!(!r16(cx(17)).reach.battlefield(NUNYUNUWI_BATTLEFIELD));
        assert!(say(r16(cx(16)), door)[0].contains("does not move"));
        assert!(say(r16(cx(17)), door)[0].contains("gouges"));
        let told = say(r16(cx(18)), door);
        assert!(told.iter().any(|l| l.contains("Nunyunuwi")));
        assert!(told.iter().any(|l| l.contains("Promyvion - Vahzl")));
        assert!(say(r16(cx(19)), door)[0].contains("stands open"));
        // 27O: with Pso'Xja's extended shape the door is Nunyunuwi's
        // entrance: shut before 5-1, then offers the fight, holds it while
        // open, and stands open after his defeat (naming the Promyvion once).
        assert!(cx(17).reach.battlefield(NUNYUNUWI_BATTLEFIELD));
        assert_eq!(entrance_name(NUNYUNUWI_BATTLEFIELD), "Stone Door");
        assert!(say(cx(16), door)[0].contains("does not move"));
        let offer = say(cx(17), door);
        assert!(offer[0].contains("gouges"));
        assert!(offer[1].contains("Examine it to enter the battlefield"));
        assert!(offer[1].contains("Nunyunuwi"));
        let mut fighting = cx(17);
        assert!(fighting.fields.enter(NUNYUNUWI_BATTLEFIELD));
        assert!(say(fighting, door)[0].contains("Defeat it"));
        let mut elsewhere = cx(17);
        assert!(elsewhere.fields.enter(DESIRES_BATTLEFIELD));
        assert!(say(elsewhere, door)[0].contains("Another battlefield"));
        let after = say(cx(18), door);
        assert!(after[0].contains("stands open"));
        assert!(after.iter().any(|l| l.contains("Memory Flux")));
        assert_eq!(say(cx(19), door).len(), 1);
        // 5-2: the Memory Flux opens Desires of Emptiness at 5-2 only.
        assert!(say(cx(17), flux)[0].contains("still and silent"));
        let open = say(cx(18), flux);
        assert!(open[0].contains("Examine it to enter"));
        assert!(open[0].contains("Procreator, Cumulator and Agonizer"));
        let mut inside = cx(18);
        assert!(inside.fields.enter(DESIRES_BATTLEFIELD));
        assert!(say(inside, flux)[0].contains("into the Spire of Vahzl"));
        let mut r7 = cx(19);
        r7.reach.louverance = false;
        let done = say(r7, flux);
        assert!(done[0].contains("already yours"));
        assert_eq!(done.last().unwrap(), UNAVAILABLE_NOTE);
        assert_eq!(say(cx(19), flux).len(), 1, "5-3 is played: no wait");
        // Without the chapter 5 capability neither has pages.
        let mut r6 = cx(18);
        r6.reach.chapter_five = false;
        for (scene, id) in [door, flux] {
            assert!(pages(r6, scene, id).is_none());
        }
        assert!(!r6.reach.battlefield(DESIRES_BATTLEFIELD) && r6.reach.battlefield(8));
        let mut ineligible = cx(18);
        ineligible.eligible = false;
        assert!(say(ineligible, flux)[0].contains("sworn adventurer"));
    }
    #[test]
    fn louverance_path_speaks_in_order() {
        use crate::mission_line::{LOUVERANCE_LEVER, LOUVERANCE_MET, LOUVERANCE_PATH};
        let say = |cx: Context, (scene, id): (u64, u32)| pages(cx, scene, id).unwrap();
        let lv = (OLDTON_SCENE, LOUVERANCE.id);
        let sm = (NEWTON_SCENE, MOBLIN_SHOWMAN.id);
        let rusty = (OLDTON_SCENE, CENTURY_ENTRANCE.id);
        // The r8 shape: Louverance's path without the other two (27H).
        let r8 = |mut c: Context| {
            c.reach.three_paths = false;
            c
        };
        // Before 5-3 everyone on the path waits and nothing is due.
        let before = r8(cx(18));
        assert!(say(before, lv)[0].contains("does not turn round"));
        assert!(say(before, sm)[0].contains("ignores you"));
        assert!(say(before, rusty)[0].contains("seized fast in its housing."));
        assert!(path_due(before.progress, lv.0, lv.1).is_none());
        // At 5-3: Louverance first; the Showman and the lever wait.
        let at = r8(cx(19));
        assert!(say(at, lv)[0].contains("light of Vahzl"));
        assert!(say(at, sm)[0].contains("ignores you"));
        assert!(say(at, rusty)[0].contains("needs its operating lever"));
        assert_eq!(
            path_due(at.progress, lv.0, lv.1).map(|s| s.bit),
            Some(LOUVERANCE_MET)
        );
        assert!(path_due(at.progress, sm.0, sm.1).is_none());
        assert!(path_due(at.progress, lv.0, MOBLIN_SHOWMAN.id).is_none());
        let mut met = at;
        met.progress.mark(LOUVERANCE_MET).unwrap();
        assert!(say(met, lv).iter().any(|l| l.contains("Newton Movalpolos")));
        assert!(path_due(met.progress, lv.0, lv.1).is_none(), "once");
        assert!(say(met, sm)[0].contains("Showman has"));
        assert_eq!(
            path_due(met.progress, sm.0, sm.1).map(|s| s.bit),
            Some(LOUVERANCE_LEVER)
        );
        let mut lever = met;
        lever.progress.mark(LOUVERANCE_LEVER).unwrap();
        assert!(say(lever, sm).iter().any(|l| l.contains("#2716")));
        let open = say(lever, rusty);
        assert!(open[0].contains("Examine it to descend"), "{open:?}");
        assert!(open[0].contains("Movamuq, Chekochuk, Trikotrak, Swipostik, Bugbby"));
        let mut inside = lever;
        assert!(inside.fields.enter(CENTURY_BATTLEFIELD));
        assert!(say(inside, rusty)[0].contains("carries you down"));
        // Walked: the stop is named by the lever and by Louverance.
        let mut walked = lever;
        assert!(walked.fields.enter(CENTURY_BATTLEFIELD));
        walked.fields.resolve(crate::battlefield::Outcome::Won);
        walked.progress.mark(LOUVERANCE_PATH).unwrap();
        let done = say(walked, rusty);
        assert!(done[0].contains("hangs slack"));
        assert_eq!(done.last().unwrap(), PATHS_NOTE);
        assert_eq!(say(walked, lv).last().unwrap(), PATHS_NOTE);
        assert!(waiting(walked.progress, walked.reach));
        assert_eq!(
            status(walked.progress, walked.reach),
            format!("Chains of Promathia: Three Paths (unavailable). {PATHS_NOTE}")
        );
        // With the other two paths in the catalog (27H2) nothing waits yet.
        assert!(!waiting(walked.progress, Reach::ALL));
        // A character without a campaign may not take it.
        let mut no = at;
        no.eligible = false;
        assert!(say(no, lv)[0].contains("sworn adventurer"));
        assert!(say(no, rusty)[0].contains("sworn adventurer"));
        // Without the Louverance capability nobody on the path speaks.
        let mut r7 = at;
        r7.reach.louverance = false;
        for (scene, id) in [lv, sm, rusty] {
            assert!(pages(r7, scene, id).is_none());
        }
        // The lever is the only entrance of A Century of Hardship.
        assert_eq!(
            entrance_battlefield(OLDTON_SCENE, CENTURY_ENTRANCE.id),
            Some(CENTURY_BATTLEFIELD)
        );
        assert_eq!(entrance_battlefield(OLDTON_SCENE, LOUVERANCE.id), None);
        assert_eq!(entrance_name(CENTURY_BATTLEFIELD), "Rusty Lever");
    }
}
