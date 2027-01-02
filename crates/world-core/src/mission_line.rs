//! Generic append-only mission progress (`docs/ZILART_INVENTORY.md`
//! foundation 1), with the Rise of the Zilart line as its first content. A
//! line advances one step at a time; completing a step checks its required
//! key items, consumes the ones the story spends and grants its rewards,
//! atomically. Persisted; no zone/NPC path drives it yet (areas are absent).
//!
//! The step names are LandSandBoat's mission and quest names
//! (`scripts/missions/rotz`, `scripts/missions/cop`, `scripts/missions/toau`
//! and, for the Zilart epilogue, `scripts/quests/jeuno`).
use crate::key_items::{KeyItem, KeyItems};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Step {
    pub name: &'static str,
    pub requires: &'static [KeyItem],
    pub consumes: &'static [KeyItem],
    pub grants: &'static [KeyItem],
}
const fn step(
    name: &'static str,
    requires: &'static [KeyItem],
    consumes: &'static [KeyItem],
    grants: &'static [KeyItem],
) -> Step {
    Step {
        name,
        requires,
        consumes,
        grants,
    }
}
use KeyItem as K;
const FRAGMENTS: [KeyItem; 8] = [
    K::DarkFragment,
    K::EarthFragment,
    K::FireFragment,
    K::IceFragment,
    K::LightFragment,
    K::LightningFragment,
    K::WaterFragment,
    K::WindFragment,
];
const ELEMENTAL: [KeyItem; 7] = [
    K::EarthFragment,
    K::FireFragment,
    K::IceFragment,
    K::LightFragment,
    K::LightningFragment,
    K::WaterFragment,
    K::WindFragment,
];
const SHARDS: [KeyItem; 5] = [
    K::ShardOfApathy,
    K::ShardOfArrogance,
    K::ShardOfCowardice,
    K::ShardOfEnvy,
    K::ShardOfRage,
];
const SLIVERS: [KeyItem; 3] = [K::DemSliver, K::HollaSliver, K::MeaSliver];

/// Rise of the Zilart: 17 missions, 3 epilogue quests and the finale
/// (BG-Wiki order; key-item flow per the inventory, consumption authored).
pub const ZILART: [Step; 21] = [
    step("The New Frontier", &[], &[], &[K::MapOfNorg]),
    step("Welcome t'Norg", &[K::MapOfNorg], &[], &[]),
    step(
        "Kazham's Chieftainness",
        &[],
        &[],
        &[K::SacrificialChamberKey],
    ),
    step(
        "The Temple of Uggalepih",
        &[K::SacrificialChamberKey],
        &[K::SacrificialChamberKey],
        &[K::DarkFragment],
    ),
    step("Headstone Pilgrimage", &[], &[], &ELEMENTAL),
    step("Through the Quicksand Caves", &[], &[], &[]),
    step(
        "The Chamber of Oracles",
        &FRAGMENTS,
        &FRAGMENTS,
        &[K::PrismaticFragment],
    ),
    step(
        "Return to Delkfutt's Tower",
        &[K::PrismaticFragment],
        &[],
        &[],
    ),
    step("Ro'Maeve", &[], &[], &[]),
    step("The Temple of Desolation", &[], &[], &[]),
    step("The Hall of the Gods", &[], &[], &[]),
    step(
        "The Mithra and the Crystal",
        &[],
        &[],
        &[K::CeruleanCrystal],
    ),
    step("The Gate of the Gods", &[K::CeruleanCrystal], &[], &[]),
    step("Ark Angels", &[], &[], &SHARDS),
    step("The Sealed Shrine", &SHARDS, &[], &[]),
    step("The Celestial Nexus", &[], &[], &[]),
    step("Awakening", &[], &[], &[]),
    step("Storms of Fate", &[], &[], &[K::WhisperOfTheWyrmking]),
    step("Shadows of the Departed", &[], &[], &SLIVERS),
    step("Apocalypse Nigh", &SLIVERS, &SLIVERS, &[]),
    step("The Last Verse", &[], &[], &[]),
];

pub const RECORD_SIZE: usize = 16;
const MAGIC: &[u8; 8] = b"FFXIZIL1";

/// Steps completed on the Zilart line (0..=21); append-only. `beats` holds
/// the beats done in the step in progress (`crate::story_beats`), which a
/// record written before them reads as none; the step's completion clears
/// them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Progress {
    completed: u8,
    beats: u32,
}
impl Progress {
    pub fn used(&self) -> bool {
        self.completed != 0 || self.beats != 0
    }
    /// The beats done in the step in progress, one bit each.
    pub fn beats(&self) -> u32 {
        self.beats
    }
    /// Mark beat `bit` of the step in progress done.
    pub fn mark_beat(&mut self, bit: u8) {
        if !self.finished() && bit < 32 {
            self.beats |= 1 << bit;
        }
    }
    pub fn completed(&self) -> u8 {
        self.completed
    }
    pub fn current(&self) -> Option<&'static Step> {
        ZILART.get(usize::from(self.completed))
    }
    pub fn finished(&self) -> bool {
        usize::from(self.completed) == ZILART.len()
    }
    /// Why the current step cannot complete now, if it cannot. A step gated
    /// by a battlefield also needs that battlefield's recorded win.
    pub fn blocker(
        &self,
        keys: &KeyItems,
        fields: &crate::battlefield::Record,
    ) -> Option<&'static str> {
        let step = self.current()?;
        if step.requires.iter().any(|k| !keys.has(*k)) {
            return Some("A required key item is missing");
        }
        // Step 19 (27R) has two battlefields, the authored outcome and the
        // Empyreal Paradox fight; either win completes it. Every other step
        // has at most one, so this is the old rule for them.
        let gated = crate::battlefield::ZILART
            .iter()
            .any(|b| b.step == self.completed);
        let won = crate::battlefield::ZILART
            .iter()
            .enumerate()
            .any(|(i, b)| b.step == self.completed && fields.won(i));
        (gated && !won).then_some("Win this mission's battlefield first")
    }
    /// Complete the current step: check, consume, grant and advance, all or
    /// nothing. `Ok(false)` when finished or blocked.
    pub fn complete(
        &mut self,
        keys: &mut KeyItems,
        fields: &crate::battlefield::Record,
    ) -> Result<bool, String> {
        let Some(step) = self.current() else {
            return Ok(false);
        };
        if self.blocker(keys, fields).is_some() {
            return Ok(false);
        }
        let mut next = *keys;
        for k in step.consumes {
            if !next.take(*k) {
                return Err("Mission consumption lost its key item".into());
            }
        }
        for k in step.grants {
            next.grant(*k);
        }
        *keys = next;
        self.completed += 1;
        self.beats = 0;
        Ok(true)
    }
    pub fn validate(&self) -> Result<(), String> {
        if usize::from(self.completed) > ZILART.len() || self.finished() && self.beats != 0 {
            return Err("Invalid Zilart mission progress".into());
        }
        Ok(())
    }
    pub fn encode(&self) -> Result<[u8; RECORD_SIZE], String> {
        self.validate()?;
        let mut b = [0; RECORD_SIZE];
        if self.used() {
            b[..8].copy_from_slice(MAGIC);
            b[8] = self.completed;
            b[9..13].copy_from_slice(&self.beats.to_le_bytes());
        }
        Ok(b)
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() != RECORD_SIZE {
            return Err("Invalid mission record extent".into());
        }
        if b.iter().all(|v| *v == 0) {
            return Ok(Self::default());
        }
        if &b[..8] != MAGIC {
            return Err("Invalid mission record header".into());
        }
        let out = Self {
            completed: b[8],
            beats: u32::from_le_bytes([b[9], b[10], b[11], b[12]]),
        };
        if out.encode()? != b {
            return Err("Noncanonical mission record".into());
        }
        Ok(out)
    }
}

/// A mission line after Rise of the Zilart (whose ZIL1 record above stays
/// frozen). A line is pure data: its steps, its record magic, the branch bits
/// its record may carry and the battlefields that gate its steps. Later
/// chapters append steps (and battlefields) to the same line without changing
/// the record format: [`Track`] persists only the number of completed steps
/// and the branch bits, and a decoder refuses anything beyond the line.
pub trait Line: Copy + Clone + Default + PartialEq + Eq + std::fmt::Debug {
    /// Display name, used in refusals and the log.
    const NAME: &'static str;
    /// Progress record magic (16-byte record).
    const MAGIC: [u8; 8];
    /// Battlefield record magic ([`crate::battlefield::Ledger`], narrow
    /// layout).
    const FIELD_MAGIC: [u8; 8];
    /// Battlefield record magic of the wide layout (27H), written only when a
    /// win or the open battlefield lies beyond the narrow layout's 16.
    const WIDE_FIELD_MAGIC: [u8; 8];
    /// Append-only step table.
    const STEPS: &'static [Step];
    /// Branch bits the record may carry (for example, the three paths of
    /// Chains of Promathia 5-3). Zero while no step defines branches.
    const BRANCHES: u16;
    /// Append-only battlefield table; each one gates its `step`.
    const BATTLEFIELDS: &'static [crate::battlefield::Battlefield];
    /// Steps held open after their battlefields until every listed branch bit
    /// is set: (step, required bits). A required bit outside [`Self::BRANCHES`]
    /// belongs to content not in this build, so that step cannot complete.
    const HELD: &'static [(u8, u16)] = &[];
    /// Late battlefields: appended after their step could already be
    /// completed without them. A save that completed such a step earlier is
    /// consistent without the late win; one that has not completed it needs
    /// the win like any other (Chains of Promathia 7-4's Dalham, 27L, and
    /// 5-1's Nunyunuwi, 27O).
    const LATE: &'static [usize] = &[];
    /// The battlefield gating `step`, if any.
    fn battlefield_for(step: u8) -> Option<usize> {
        Self::BATTLEFIELDS.iter().position(|b| b.step == step)
    }
}

/// Chains of Promathia (checkpoint 27B onward). Chapters 1 to 5 (BG-Wiki
/// order; chapter 5 ends at 5-3, BG-Wiki lists no 5-4), from 27I chapters 6
/// and 7 (6-1 to 7-5), from 27J chapter 8's 8-1 to 8-3, and 8-4 Dawn as the
/// documented stop. Later checkpoints append the remaining steps.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Promathia;
const LIGHTS: [KeyItem; 3] = [K::LightOfHolla, K::LightOfDem, K::LightOfMea];
pub const PROMATHIA: [Step; 33] = [
    step("The Rites of Life", &[], &[], &[K::MysteriousAmulet]),
    step("Below the Arks", &[K::MysteriousAmulet], &[], &[]),
    // Completed by the last of the three Spire wins (27C,
    // `battlefield::PROMATHIA`), which grants the three Lights together.
    step("The Mothercrystals", &[], &[], &LIGHTS),
    step("An Invitation West", &LIGHTS, &[], &[]),
    step("The Lost City", &[], &[], &[]),
    // Chapter 2 from 27D, where the catalog carries Phomiuna Aqueducts,
    // Misareaux Coast, Riverne - Site #A01 and Monarch Linn; otherwise the
    // line stops here (`cop_missions::CHAPTER_TWO_ABSENT_NOTE`).
    step("Distant Beliefs", &[], &[], &[]),
    step("An Eternal Melody", &[], &[], &[]),
    // Completed by the Ancient Vows win in Monarch Linn (27D).
    step("Ancient Vows", &[], &[], &[]),
    // Chapter 3 from 27E, where the catalog carries Carpenters' Landing,
    // Attohwa Chasm, Pso'Xja and The Shrouded Maw; otherwise the line stops
    // here (`cop_missions::CHAPTER_THREE_ABSENT_NOTE`).
    step("The Call of the Wyrmking", &[], &[], &[]),
    step("A Vessel Without a Captain", &[], &[], &[]),
    // Completed by the last of the two Road Forks wins (27E).
    step("The Road Forks", &[], &[], &[]),
    step("Tending Aged Wounds", &[], &[], &[]),
    // Completed by the Darkness Named win in The Shrouded Maw (27E).
    step("Darkness Named", &[], &[], &[]),
    // Chapter 4 from 27F, where the catalog carries the Sacrarium, Sealion's
    // Den and Ouryu in Monarch Linn; otherwise the line stops here
    // (`cop_missions::CHAPTER_FOUR_ABSENT_NOTE`).
    step("Sheltering Doubt", &[], &[], &[]),
    // Completed by the Ouryu win in Monarch Linn (27F).
    step("The Savage", &[], &[], &[]),
    // Completed by the win over Mariselle's class in the Sacrarium (27F).
    step("The Secrets of Worship", &[], &[], &[]),
    step("Slanderous Utterings", &[], &[], &[]),
    // Chapter 5 from 27G, where the catalog carries Promyvion - Vahzl and its
    // Spire; otherwise the line stops here
    // (`cop_missions::CHAPTER_FIVE_ABSENT_NOTE`).
    step("The Enduring Tumult of War", &[], &[], &[]),
    // Completed by the Desires of Emptiness win in the Spire of Vahzl (27G).
    step("Desires of Emptiness", &[], &[], &[K::LightOfVahzl]),
    // Three paths (27H, `cop_missions`): held open by [`THREE_PATHS_DONE`]
    // until Louverance's, Tenzen's and Ulmia's paths are all walked, in any
    // order. 27H played Louverance's path (A Century of Hardship in Mine
    // Shaft #2716); 27H2 adds Tenzen's (talks; its Pso'Xja and Delkfutt
    // fights are authored outcomes) and Ulmia's (Head Wind in Boneyard Gully,
    // then Flames for the Dead in Bearclaw Pinnacle). A catalog without the
    // 27H2 zones (`cop-working-r8`) still stops here.
    step("Three Paths", &[], &[], &[]),
    // Chapter 6, appended in 27H2 as the documented stop
    // (`cop_missions::CHAPTER_SIX_NOTE`, which a catalog without the 27I
    // content still shows) and played from 27I with the rest of chapters 6
    // and 7 (`cop_missions`).
    step("For Whom the Verse is Sung", &[], &[], &[]),
    // Completed by the win over the three Warders on Misareaux Coast (27I).
    step("A Place to Return", &[], &[], &[]),
    step("More Questions than Answers", &[], &[], &[]),
    // Completed by the One to be Feared win in Sealion's Den (27I).
    step("One to be Feared", &[], &[], &[]),
    // Chapter 7 (27I).
    step("Chains and Bonds", &[], &[], &[]),
    step("Flames in the Darkness", &[], &[], &[]),
    step("Fire in the Eyes of Men", &[], &[], &[]),
    // Completed by the last of the two Calm Before the Storm field wins
    // (Boggelmann, the Cryptonberries; 27I).
    step("Calm Before the Storm", &[], &[], &[]),
    // Completed by The Warrior's Path win against Tenzen (27I).
    step("The Warrior's Path", &[], &[], &[K::LightOfAltaieu]),
    // Chapter 8, appended in 27I as the documented stop
    // (`cop_missions::CHAPTER_EIGHT_NOTE`, which a catalog without the 27J
    // zones still shows) and played from 27J: completed by the last of the
    // three Ru'aern trios at Al'Taieu's Rubious Crystals.
    step("Garden of Antiquity", &[], &[], &[]),
    // Completed by the Ix'ghrah win in the Grand Palace of Hu'Xzoi (27J).
    step("A Fate Decided", &[], &[], &[]),
    // Completed by the Burning Circle win over the four Ix'zdei in The
    // Garden of Ru'Hmet (27J).
    step("When Angels Fall", &[], &[], &[]),
    // 8-4 (27J): appended as the documented stop
    // (`cop_missions::DAWN_NOTE`); its battlefield is in Empyreal Paradox,
    // whose arena floors are not accepted (26Z).
    step("Dawn", &[], &[], &[]),
];
/// 5-3 Three Paths (27H), branch bits of COP1. Louverance's path: met in
/// Oldton Movalpolos, the operating lever from Newton Movalpolos, and the
/// path walked (set with the A Century of Hardship win).
pub const LOUVERANCE_MET: u16 = 1 << 0;
pub const LOUVERANCE_LEVER: u16 = 1 << 1;
pub const LOUVERANCE_PATH: u16 = 1 << 2;
/// Tenzen's path (27H2; bits 3-5 were reserved for it in 27H, and its four
/// middle talks take bits 9-12): Carbuncle at a La Theine Plateau "???",
/// the Avatar Gate of Pso'Xja (past the Stone Doors' gargoyles, an authored
/// outcome), Monberaux's envelope, Pherimociel, the Delkfutt recognition
/// device from a Batallia Downs "???", the Cermet Door of Lower Delkfutt's
/// Tower (the Disaster Idol, an authored outcome), and the Avatar Gate
/// again, which walks the path. Each talk sets its bit once, in that order.
pub const TENZEN_CARBUNCLE: u16 = 1 << 3;
pub const TENZEN_SPIRAL: u16 = 1 << 4;
pub const TENZEN_ENVELOPE: u16 = 1 << 9;
pub const TENZEN_BRANDED: u16 = 1 << 10;
pub const TENZEN_DEVICE: u16 = 1 << 11;
pub const TENZEN_IDOL: u16 = 1 << 12;
pub const TENZEN_PATH: u16 = 1 << 5;
/// Ulmia's path (27H2; bits 6-8 were reserved for it in 27H, and one more
/// talk takes bit 14; bits 13 and 15 stay unused): Hinaree (Southern San
/// d'Oria), Chasalvige (Northern San d'Oria) and Yoran-Oran (Windurst
/// Walls), in that order (retail's Kerutoto step is collapsed into
/// Chasalvige's); then Head Wind in Boneyard Gully (its win is the
/// battlefield record's) and Flames for the Dead in Bearclaw Pinnacle, whose
/// win walks the path.
pub const ULMIA_HINAREE: u16 = 1 << 6;
pub const ULMIA_CHASALVIGE: u16 = 1 << 7;
pub const ULMIA_YORAN: u16 = 1 << 14;
pub const ULMIA_PATH: u16 = 1 << 8;
/// Every branch bit of Louverance's path (the 27H admission).
pub const LOUVERANCE_BITS: u16 = LOUVERANCE_MET | LOUVERANCE_LEVER | LOUVERANCE_PATH;
/// Every branch bit of Tenzen's path (27H2).
pub const TENZEN_BITS: u16 = TENZEN_CARBUNCLE
    | TENZEN_SPIRAL
    | TENZEN_ENVELOPE
    | TENZEN_BRANDED
    | TENZEN_DEVICE
    | TENZEN_IDOL
    | TENZEN_PATH;
/// Every branch bit of Ulmia's path (27H2).
pub const ULMIA_BITS: u16 = ULMIA_HINAREE | ULMIA_CHASALVIGE | ULMIA_YORAN | ULMIA_PATH;
/// Every path of 5-3 walked: what completes Three Paths (retail needs all
/// three, in any order).
pub const THREE_PATHS_DONE: u16 = LOUVERANCE_PATH | TENZEN_PATH | ULMIA_PATH;
/// The 5-3 Three Paths step.
pub const THREE_PATHS: u8 = 19;
/// 6-1 For Whom the Verse is Sung (27H2's documented stop; played from 27I).
pub const FOR_WHOM_THE_VERSE: u8 = 20;
/// Chapters 6 and 7 (27I).
pub const A_PLACE_TO_RETURN: u8 = 21;
pub const MORE_QUESTIONS: u8 = 22;
pub const ONE_TO_BE_FEARED: u8 = 23;
pub const CHAINS_AND_BONDS: u8 = 24;
pub const FLAMES_IN_THE_DARKNESS: u8 = 25;
pub const FIRE_IN_THE_EYES: u8 = 26;
pub const CALM_BEFORE_THE_STORM: u8 = 27;
pub const WARRIORS_PATH: u8 = 28;
/// 8-1 Garden of Antiquity (27I's documented stop; played from 27J).
pub const GARDEN_OF_ANTIQUITY: u8 = 29;
/// Chapter 8 (27J).
pub const A_FATE_DECIDED: u8 = 30;
pub const WHEN_ANGELS_FALL: u8 = 31;
/// 8-4 Dawn (27J): the documented stop.
pub const DAWN: u8 = 32;
impl Line for Promathia {
    const NAME: &'static str = "Chains of Promathia";
    const MAGIC: [u8; 8] = *b"FFXICOP1";
    const FIELD_MAGIC: [u8; 8] = *b"FFXIBCF2";
    const WIDE_FIELD_MAGIC: [u8; 8] = *b"FFXIBCF3";
    const STEPS: &'static [Step] = &PROMATHIA;
    const BRANCHES: u16 = LOUVERANCE_BITS | TENZEN_BITS | ULMIA_BITS;
    const BATTLEFIELDS: &'static [crate::battlefield::Battlefield] = &crate::battlefield::PROMATHIA;
    const HELD: &'static [(u8, u16)] = &[(THREE_PATHS, THREE_PATHS_DONE)];
    // 27Q: Dawn's authored outcome and its Empyreal Paradox fight are both
    // late: a completed Dawn holds one of the two wins (checked by
    // `cop_actions::validate_checkpoint`), whichever its catalog played.
    const LATE: &'static [usize] = &[
        crate::cop_missions::DALHAM_BATTLEFIELD,
        crate::cop_missions::NUNYUNUWI_BATTLEFIELD,
        crate::cop_missions::DAWN_BATTLEFIELD,
        crate::cop_missions::PARADOX_BATTLEFIELD,
    ];
}
/// Chains of Promathia progress (COP1).
pub type PromathiaProgress = Track<Promathia>;

/// Treasures of Aht Urhgan (checkpoint 28B onward), in BG-Wiki order
/// ("Treasures of Aht Urhgan Missions" and the mission pages, structure
/// only): missions 1 to 4 (28B), 5 to 8 (28C), 9 to 14 and the stop at 15
/// The Black Coffin (28D), 15 to 21 and the stop at 22 Shield of Diplomacy
/// (28E), 22 to 28 and the stop at 29 Puppet in Peril (28F), 29 to 37 and
/// the stop at 38 Stirrings of War (28G), 38 to 44 and the stop at 45
/// Ragnarok (28H). Later
/// checkpoints append the remaining steps (and battlefields) without a format
/// change.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AhtUrhgan;
pub const AHT_URHGAN: [Step; 48] = [
    // Naja Salaheem's welcome hands over the Supplies package (BG-Wiki lists
    // it as obtained in "Land of Sacred Serpents"), which starts mission 2.
    step("Land of Sacred Serpents", &[], &[], &[K::SuppliesPackage]),
    // Delivered at a Staging Point: 28B's stop, played from 28C at the Mamool
    // Ja Staging Point in Bhaflau Thickets (`toau_missions::stop`).
    step(
        "Immortal Sentries",
        &[K::SuppliesPackage],
        &[K::SuppliesPackage],
        &[K::PscWildcatBadge],
    ),
    step("President Salaheem", &[], &[], &[]),
    step("Knight of Gold", &[], &[], &[K::RaillefalsLetter]),
    // Raillefal's letter is delivered to Halver in Chateau d'Oraguille.
    step(
        "Confessions of Royalty",
        &[K::RaillefalsLetter],
        &[K::RaillefalsLetter],
        &[],
    ),
    // BG-Wiki's reward (Imperial Bronze Pieces) is an item, not a gate; it
    // is not granted.
    step("Easterly Winds", &[], &[], &[]),
    // Raillefal's note (key item); the Imperial Silver Pieces are not granted.
    step("Westerly Winds", &[], &[], &[K::RaillefalsNote]),
    step("A Mercenary Life", &[], &[], &[]),
    // 28C's stop (`toau_missions::stop`). From 28D: reached through the
    // Remnants stand-in route into the Alzadaal Undersea Ruins, where the
    // patrol grants the Astral compass (BG-Wiki "Undersea Scouting").
    step("Undersea Scouting", &[], &[], &[K::AstralCompass]),
    // Missions 10 and 11 are Naja Salaheem's cutscenes; BG-Wiki's "zone and
    // day" waits are not modelled.
    step("Astral Waves", &[], &[], &[]),
    step("Imperial Schemes", &[], &[], &[]),
    // Pyopyoroon in Nashmau takes Jody's acid (a field drop of the Great
    // Ameretats, a key item here standing in for the retail tradeable item)
    // for the vial of spectral scent.
    step(
        "Royal Puppeteer",
        &[K::JodysAcid],
        &[K::JodysAcid],
        &[K::VialOfSpectralScent],
    ),
    // Jazaraat's Headstone in Caedarva Mire: the fight
    // (`battlefield::AHT_URHGAN[0]`) gates it; the win grants the coin. The
    // vial is kept (BG-Wiki names no consumption).
    step(
        "Lost Kingdom",
        &[K::VialOfSpectralScent],
        &[],
        &[K::EphramadianGoldCoin],
    ),
    step("The Dolphin Crest", &[], &[], &[]),
    // 28D's stop (`toau_missions::stop`). From 28E: the Cutter in Arrapago
    // Reef opens the fight (`battlefield::AHT_URHGAN[1]`, fought on the reef
    // because the Ashu Talif does not parse); the coin is shown, not spent
    // (BG-Wiki's "item" is a key item here).
    step("The Black Coffin", &[K::EphramadianGoldCoin], &[], &[]),
    // Missions 16 to 21 (28E) are cutscenes and one quest step; BG-Wiki lists
    // no key items for them. Guests of the Empire's palace attire, its
    // Imperial Mythril Piece and the zone-and-day waits are not modelled.
    step("Ghosts of the Past", &[], &[], &[]),
    step("Guests of the Empire", &[], &[], &[]),
    step("Passing Glory", &[], &[], &[]),
    step("Sweets for the Soul", &[], &[], &[]),
    step("Teahouse Tumult", &[], &[], &[]),
    step("Finders Keepers", &[], &[], &[]),
    // 28E's stop (`toau_missions::stop`). From 28F: the Decorative Bronze
    // Gate in the Navukgo Execution Chamber opens the fight
    // (`battlefield::AHT_URHGAN[2]`, Khimaira 13); BG-Wiki lists no key item.
    step("Shield of Diplomacy", &[], &[], &[]),
    // Missions 23 to 28 (28F) are cutscenes and one quest step; BG-Wiki lists
    // no key items for them. The zone-and-day waits, the Imperial Gold Pieces
    // of Foiled Ambition, Playing the Part's choice and the unequipped weapon
    // of Seal of the Serpent are not modelled.
    step("Social Graces", &[], &[], &[]),
    step("Foiled Ambition", &[], &[], &[]),
    step("Playing the Part", &[], &[], &[]),
    step("Seal of the Serpent", &[], &[], &[]),
    step("Misplaced Nobility", &[], &[], &[]),
    step("Bastion of Knowledge", &[], &[], &[]),
    // 28F's stop (`toau_missions::stop`). From 28G: the Ornamental Door in
    // the Jade Sepulcher opens the fight (`battlefield::AHT_URHGAN[3]`,
    // Lancelord Gaheel Ja); BG-Wiki lists no key item.
    step("Puppet in Peril", &[], &[], &[]),
    // Missions 30 to 37 (28G). BG-Wiki ("Aht Urhgan Mission 30" to "Aht
    // Urhgan Mission 37", structure only): the Cutter's cutscene grants the
    // Periqia Assault area entry permit; Shades of Vengeance is fought in
    // Periqia (`battlefield::AHT_URHGAN[4]`) and spends the permit on its
    // win (a lost fight keeps it, standing in for Nahshib's replacement);
    // Testing the Waters shows the Cutter the coin (the second coin from the
    // Headstone is not modelled: the coin is kept since Lost Kingdom) for
    // the percipient eye; Legacy of the Lost is fought at Talacca Cove's
    // Rock Slab (`battlefield::AHT_URHGAN[5]`); Gaze of the Saboteur grants
    // the Luminian dagger. The waits and Imperial pieces are not modelled.
    step("Prevalence of Pirates", &[], &[], &[K::PeriqiaPermit]),
    step(
        "Shades of Vengeance",
        &[K::PeriqiaPermit],
        &[K::PeriqiaPermit],
        &[],
    ),
    step("In the Blood", &[], &[], &[]),
    step("Sentinels' Honor", &[], &[], &[]),
    step(
        "Testing the Waters",
        &[K::EphramadianGoldCoin],
        &[],
        &[K::PercipientEye],
    ),
    step("Legacy of the Lost", &[], &[], &[]),
    step("Gaze of the Saboteur", &[], &[], &[K::LuminianDagger]),
    step("Path of Blood", &[], &[], &[]),
    // 28G's stop (`toau_missions::stop`). From 28H: Naja Salaheem hands
    // over the Allied Council Summons (BG-Wiki "Aht Urhgan Mission 38"; the
    // Shararat Teahouse cutscene is folded into her text).
    step("Stirrings of War", &[], &[], &[K::AlliedCouncilSummons]),
    // Missions 39 to 44 (28H). BG-Wiki ("Aht Urhgan Mission 39" to "Aht
    // Urhgan Mission 44", "Path of Darkness", "Nashmeira's Plea", structure
    // only): the summons is presented at the palace doors of Ru'Lude Gardens
    // (spent there: authored, BG-Wiki names no use); Unraveling Reason ends
    // at the Leypoint in Wajaom Woodlands; Rodin-Comidin grants the Nyzul
    // Isle route; Path of Darkness is fought on Nyzul Isle
    // (`battlefield::AHT_URHGAN[6]`) and spends the route on its win (a lost
    // fight keeps it, standing in for the retry key item); Fangs of the Lion
    // grants the mythril mirror; Nashmeira's Plea is fought on Nyzul Isle
    // (`battlefield::AHT_URHGAN[7]`). The waits are not modelled.
    step(
        "Allied Rumblings",
        &[K::AlliedCouncilSummons],
        &[K::AlliedCouncilSummons],
        &[],
    ),
    step("Unraveling Reason", &[], &[], &[]),
    step("Light of Judgment", &[], &[], &[K::NyzulIsleRoute]),
    step(
        "Path of Darkness",
        &[K::NyzulIsleRoute],
        &[K::NyzulIsleRoute],
        &[],
    ),
    step("Fangs of the Lion", &[], &[], &[K::MythrilMirror]),
    step("Nashmeira's Plea", &[], &[], &[]),
    // 28H's stop (`toau_missions::stop`). From 28I (the `toau-finale.rules`
    // policy), the finale, BG-Wiki "Aht Urhgan Mission 45" to "Aht Urhgan
    // Mission 48" (structure only): Ragnarok is reported to Naja Salaheem;
    // Imperial Coronation ends at the Imperial Whitegate (the attire and
    // unarmed checks are not modelled); The Empress Crowned is completed by
    // choosing one of three rings there, with the Imperial Standard (owned
    // items, `inventory::Item`, not key items); Eternal Mercenary ends the
    // line at Naja Salaheem with the Glory Crown.
    step("Ragnarok", &[], &[], &[]),
    step("Imperial Coronation", &[], &[], &[]),
    step("The Empress Crowned", &[], &[], &[]),
    step("Eternal Mercenary", &[], &[], &[]),
];
/// Mission 1 Land of Sacred Serpents.
pub const LAND_OF_SACRED_SERPENTS: u8 = 0;
/// Mission 2 Immortal Sentries (28B's documented stop).
pub const IMMORTAL_SENTRIES: u8 = 1;
pub const PRESIDENT_SALAHEEM: u8 = 2;
pub const KNIGHT_OF_GOLD: u8 = 3;
pub const CONFESSIONS_OF_ROYALTY: u8 = 4;
pub const EASTERLY_WINDS: u8 = 5;
pub const WESTERLY_WINDS: u8 = 6;
pub const A_MERCENARY_LIFE: u8 = 7;
/// Mission 9 Undersea Scouting (28C's documented stop).
pub const UNDERSEA_SCOUTING: u8 = 8;
pub const ASTRAL_WAVES: u8 = 9;
pub const IMPERIAL_SCHEMES: u8 = 10;
pub const ROYAL_PUPPETEER: u8 = 11;
/// Mission 13 Lost Kingdom, won at Jazaraat's Headstone (28D).
pub const LOST_KINGDOM: u8 = 12;
pub const THE_DOLPHIN_CREST: u8 = 13;
/// Mission 15 The Black Coffin (28D's documented stop; won at the Cutter
/// from 28E).
pub const THE_BLACK_COFFIN: u8 = 14;
pub const GHOSTS_OF_THE_PAST: u8 = 15;
pub const GUESTS_OF_THE_EMPIRE: u8 = 16;
pub const PASSING_GLORY: u8 = 17;
pub const SWEETS_FOR_THE_SOUL: u8 = 18;
pub const TEAHOUSE_TUMULT: u8 = 19;
pub const FINDERS_KEEPERS: u8 = 20;
/// Mission 22 Shield of Diplomacy (28E's documented stop; won at the
/// Decorative Bronze Gate from 28F).
pub const SHIELD_OF_DIPLOMACY: u8 = 21;
pub const SOCIAL_GRACES: u8 = 22;
pub const FOILED_AMBITION: u8 = 23;
pub const PLAYING_THE_PART: u8 = 24;
pub const SEAL_OF_THE_SERPENT: u8 = 25;
pub const MISPLACED_NOBILITY: u8 = 26;
pub const BASTION_OF_KNOWLEDGE: u8 = 27;
/// Mission 29 Puppet in Peril (28F's documented stop; won at the Ornamental
/// Door from 28G).
pub const PUPPET_IN_PERIL: u8 = 28;
pub const PREVALENCE_OF_PIRATES: u8 = 29;
pub const SHADES_OF_VENGEANCE: u8 = 30;
pub const IN_THE_BLOOD: u8 = 31;
pub const SENTINELS_HONOR: u8 = 32;
pub const TESTING_THE_WATERS: u8 = 33;
pub const LEGACY_OF_THE_LOST: u8 = 34;
pub const GAZE_OF_THE_SABOTEUR: u8 = 35;
pub const PATH_OF_BLOOD: u8 = 36;
/// Mission 38 Stirrings of War (28G's documented stop; staged at Naja
/// Salaheem from 28H).
pub const STIRRINGS_OF_WAR: u8 = 37;
pub const ALLIED_RUMBLINGS: u8 = 38;
pub const UNRAVELING_REASON: u8 = 39;
pub const LIGHT_OF_JUDGMENT: u8 = 40;
pub const PATH_OF_DARKNESS: u8 = 41;
pub const FANGS_OF_THE_LION: u8 = 42;
pub const NASHMEIRAS_PLEA: u8 = 43;
/// Mission 45 Ragnarok (28H's documented stop; staged at Naja Salaheem from
/// 28I).
pub const RAGNAROK: u8 = 44;
/// Missions 46 to 48, the finale (28I).
pub const IMPERIAL_CORONATION: u8 = 45;
pub const THE_EMPRESS_CROWNED: u8 = 46;
pub const ETERNAL_MERCENARY: u8 = 47;
impl Line for AhtUrhgan {
    const NAME: &'static str = "Treasures of Aht Urhgan";
    const MAGIC: [u8; 8] = *b"FFXIAHT1";
    const FIELD_MAGIC: [u8; 8] = *b"FFXIBCF4";
    const WIDE_FIELD_MAGIC: [u8; 8] = *b"FFXIBCF5";
    const STEPS: &'static [Step] = &AHT_URHGAN;
    const BRANCHES: u16 = 0;
    const BATTLEFIELDS: &'static [crate::battlefield::Battlefield] =
        &crate::battlefield::AHT_URHGAN;
}
/// Treasures of Aht Urhgan progress (AHT1).
pub type AhtUrhganProgress = Track<AhtUrhgan>;

/// Append-only progress on a [`Line`]: completed steps plus branch bits.
/// Record: magic, completed (u8), branches (u16 LE), the beats done in the
/// step in progress (u32 LE, `crate::story_beats`; zero in a record written
/// before them), zero padding; all zero until the first step.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Track<L: Line> {
    completed: u8,
    branches: u16,
    beats: u32,
    line: std::marker::PhantomData<L>,
}
impl<L: Line> Track<L> {
    /// Progress with that many steps completed, for tests of other rules.
    #[cfg(test)]
    pub(crate) fn at(completed: u8) -> Self {
        Self {
            completed,
            ..Default::default()
        }
    }
    pub fn used(&self) -> bool {
        self.completed != 0 || self.branches != 0 || self.beats != 0
    }
    /// The beats done in the step in progress, one bit each.
    pub fn beats(&self) -> u32 {
        self.beats
    }
    /// Mark beat `bit` of the step in progress done.
    pub fn mark_beat(&mut self, bit: u8) {
        if !self.finished() && bit < 32 {
            self.beats |= 1 << bit;
        }
    }
    pub fn completed(&self) -> u8 {
        self.completed
    }
    pub fn branches(&self) -> u16 {
        self.branches
    }
    /// Whether every bit of `bits` is set.
    pub fn has(&self, bits: u16) -> bool {
        self.branches & bits == bits
    }
    /// Set branch bits of the current held step (5-3's paths). `Ok(false)`
    /// when they are already set; refused for bits the line does not admit
    /// or outside a held step.
    pub fn mark(&mut self, bits: u16) -> Result<bool, String> {
        if bits == 0
            || bits & !L::BRANCHES != 0
            || !L::HELD.iter().any(|(step, _)| *step == self.completed)
        {
            return Err(format!("Invalid {} branch", L::NAME));
        }
        let changed = !self.has(bits);
        self.branches |= bits;
        Ok(changed)
    }
    pub fn current(&self) -> Option<&'static Step> {
        L::STEPS.get(usize::from(self.completed))
    }
    pub fn finished(&self) -> bool {
        usize::from(self.completed) == L::STEPS.len()
    }
    /// Why the current step cannot complete now, if it cannot.
    pub fn blocker(
        &self,
        keys: &KeyItems,
        fields: &crate::battlefield::Ledger<L>,
    ) -> Option<&'static str> {
        let step = self.current()?;
        if step.requires.iter().any(|k| !keys.has(*k)) {
            return Some("A required key item is missing");
        }
        if !fields.step_won(self.completed) {
            return Some("Win this mission's battlefields first");
        }
        L::HELD
            .iter()
            .any(|(s, need)| *s == self.completed && !self.has(*need))
            .then_some("Walk every path of this mission first")
    }
    /// Complete the current step: check, consume, grant and advance, all or
    /// nothing. `Ok(false)` when finished or blocked.
    pub fn complete(
        &mut self,
        keys: &mut KeyItems,
        fields: &crate::battlefield::Ledger<L>,
    ) -> Result<bool, String> {
        let Some(step) = self.current() else {
            return Ok(false);
        };
        if self.blocker(keys, fields).is_some() {
            return Ok(false);
        }
        let mut next = *keys;
        for k in step.consumes {
            if !next.take(*k) {
                return Err("Mission consumption lost its key item".into());
            }
        }
        for k in step.grants {
            next.grant(*k);
        }
        *keys = next;
        self.completed += 1;
        self.beats = 0;
        Ok(true)
    }
    /// Branch bits exist only from their held step on (a line's earliest
    /// held step), and never beyond what the line admits; a held step is
    /// passed only with all of its bits.
    pub fn validate(&self) -> Result<(), String> {
        let first_held = L::HELD.iter().map(|(s, _)| *s).min();
        if usize::from(self.completed) > L::STEPS.len()
            || self.branches & !L::BRANCHES != 0
            || self.finished() && self.beats != 0
            || (self.branches != 0 && first_held.is_none_or(|s| self.completed < s))
            || L::HELD
                .iter()
                .any(|(s, need)| self.completed > *s && !self.has(*need))
        {
            return Err(format!("Invalid {} mission progress", L::NAME));
        }
        Ok(())
    }
    pub fn encode(&self) -> Result<[u8; RECORD_SIZE], String> {
        self.validate()?;
        let mut b = [0; RECORD_SIZE];
        if self.used() {
            b[..8].copy_from_slice(&L::MAGIC);
            b[8] = self.completed;
            b[9..11].copy_from_slice(&self.branches.to_le_bytes());
            b[11..15].copy_from_slice(&self.beats.to_le_bytes());
        }
        Ok(b)
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() != RECORD_SIZE {
            return Err("Invalid mission record extent".into());
        }
        if b.iter().all(|v| *v == 0) {
            return Ok(Self::default());
        }
        if b[..8] != L::MAGIC {
            return Err("Invalid mission record header".into());
        }
        let out = Self {
            completed: b[8],
            branches: u16::from_le_bytes([b[9], b[10]]),
            beats: u32::from_le_bytes([b[11], b[12], b[13], b[14]]),
            line: std::marker::PhantomData,
        };
        if out.encode()? != b {
            return Err("Noncanonical mission record".into());
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_zilart_line_runs_end_to_end_with_its_key_item_flow() {
        let mut p = Progress::default();
        let mut keys = KeyItems::default();
        let mut fields = crate::battlefield::Record::default();
        assert_eq!(p.current().unwrap().name, "The New Frontier");
        while !p.finished() {
            // A battlefield step waits for its win, then proceeds.
            if let Some(i) = crate::battlefield::for_step(p.completed()) {
                assert!(p.blocker(&keys, &fields).is_some());
                assert!(fields.enter(i));
                fields.resolve(crate::battlefield::Outcome::Won);
            }
            // Each blocked step needs exactly the items earlier steps granted.
            assert_eq!(
                p.blocker(&keys, &fields),
                None,
                "{}",
                p.current().unwrap().name
            );
            assert!(p.complete(&mut keys, &fields).unwrap());
            assert_eq!(Progress::decode(&p.encode().unwrap()).unwrap(), p);
        }
        assert_eq!(p.completed(), 21);
        assert!(!p.complete(&mut keys, &fields).unwrap());
        // The fragments were spent for the Prismatic Fragment; slivers spent.
        assert!(!keys.has(K::DarkFragment) && keys.has(K::PrismaticFragment));
        assert!(!keys.has(K::MeaSliver) && keys.has(K::WhisperOfTheWyrmking));
    }
    #[test]
    fn a_step_without_its_key_items_is_refused_atomically() {
        let mut p = Progress::default();
        let mut keys = KeyItems::default();
        let fields = crate::battlefield::Record::default();
        assert!(p.complete(&mut keys, &fields).unwrap());
        assert!(keys.take(K::MapOfNorg));
        let before = (p, keys);
        assert!(!p.complete(&mut keys, &fields).unwrap());
        assert_eq!((p, keys), before);
        let mut bad = Progress {
            completed: 3,
            ..Default::default()
        }
        .encode()
        .unwrap();
        bad[8] = 22;
        assert!(Progress::decode(&bad).is_err());
    }
    #[test]
    fn the_promathia_track_is_a_generic_append_only_record() {
        let mut p = PromathiaProgress::default();
        let mut keys = KeyItems::default();
        let fields = crate::battlefield::Ledger::<Promathia>::default();
        assert_eq!(p.encode().unwrap(), [0; RECORD_SIZE]);
        assert_eq!(p.current().unwrap().name, "The Rites of Life");
        assert!(p.complete(&mut keys, &fields).unwrap());
        assert!(keys.has(K::MysteriousAmulet));
        let bytes = p.encode().unwrap();
        assert_eq!(&bytes[..8], b"FFXICOP1");
        assert_eq!(bytes[8], 1);
        assert_eq!(PromathiaProgress::decode(&bytes).unwrap(), p);
        // Without the amulet, Below the Arks is refused atomically.
        let mut bare = KeyItems::default();
        let before = (p, bare);
        assert_eq!(
            p.blocker(&bare, &fields),
            Some("A required key item is missing")
        );
        assert!(!p.complete(&mut bare, &fields).unwrap());
        assert_eq!((p, bare), before);
        // The whole present line runs with its own grants; 1-3 waits for all
        // three Spire wins, in any order.
        let mut fields = fields;
        while p.completed() < THREE_PATHS {
            for (step, indices) in [
                (7, &[3][..]),
                (10, &[5, 4][..]),
                (12, &[6][..]),
                (14, &[7][..]),
                (15, &[8][..]),
                // 5-1's Nunyunuwi (27O), a late battlefield.
                (17, &[25][..]),
                (18, &[9][..]),
            ] {
                if p.completed() == step {
                    for i in indices {
                        assert_eq!(
                            p.blocker(&keys, &fields),
                            Some("Win this mission's battlefields first")
                        );
                        assert!(fields.enter(*i));
                        fields.resolve(crate::battlefield::Outcome::Won);
                    }
                }
            }
            if p.completed() == 2 {
                for i in [1, 2, 0] {
                    assert_eq!(
                        p.blocker(&keys, &fields),
                        Some("Win this mission's battlefields first")
                    );
                    assert!(!p.complete(&mut keys, &fields).unwrap());
                    assert!(fields.enter(i));
                    fields.resolve(crate::battlefield::Outcome::Won);
                }
            }
            assert!(p.complete(&mut keys, &fields).unwrap());
            assert_eq!(PromathiaProgress::decode(&p.encode().unwrap()).unwrap(), p);
            assert!(fields.consistent_with(p.completed()).is_ok());
        }
        assert!(LIGHTS.iter().all(|k| keys.has(*k)));
        assert!(keys.has(K::LightOfVahzl));
        // 5-3 Three Paths (27H) is held open beyond its battlefields: the
        // Century of Hardship win walks Louverance's path only; from 27H2
        // Tenzen's and Ulmia's paths (and Head Wind and Flames for the Dead)
        // are admitted, and the step completes only once all three are walked.
        assert_eq!(p.completed(), THREE_PATHS);
        assert!(fields.consistent_with(THREE_PATHS).is_ok());
        assert_eq!(
            p.blocker(&keys, &fields),
            Some("Win this mission's battlefields first")
        );
        for i in [10, 12, 11] {
            assert!(!fields.step_won(THREE_PATHS));
            assert!(fields.enter(i));
            fields.resolve(crate::battlefield::Outcome::Won);
        }
        assert!(fields.step_won(THREE_PATHS));
        assert!(
            fields.consistent_with(THREE_PATHS).is_ok(),
            "a held step may hold all its wins"
        );
        assert_eq!(
            p.blocker(&keys, &fields),
            Some("Walk every path of this mission first")
        );
        assert!(p.mark(LOUVERANCE_MET).unwrap());
        assert!(!p.mark(LOUVERANCE_MET).unwrap(), "already set");
        assert!(p.mark(LOUVERANCE_LEVER | LOUVERANCE_PATH).unwrap());
        assert!(p.has(LOUVERANCE_MET | LOUVERANCE_LEVER | LOUVERANCE_PATH));
        let before = p;
        for not_here in [1 << 13, 1 << 15, 0] {
            assert!(p.mark(not_here).is_err(), "{not_here:#x}");
            assert_eq!(p, before);
        }
        assert_eq!(
            p.blocker(&keys, &fields),
            Some("Walk every path of this mission first")
        );
        assert!(!p.complete(&mut keys, &fields).unwrap());
        assert_eq!(p, before);
        let held = p.encode().unwrap();
        assert_eq!((held[8], held[9], held[10]), (THREE_PATHS, 0b111, 0));
        assert_eq!(PromathiaProgress::decode(&held).unwrap(), p);
        // Two of three paths still hold the step; the third completes it.
        let mut two = p;
        assert!(two.mark(TENZEN_BITS).unwrap());
        let mut k = keys;
        assert!(!two.complete(&mut k, &fields).unwrap());
        let mut three = two;
        assert!(three.mark(ULMIA_BITS).unwrap());
        let walked = three.encode().unwrap();
        assert_eq!(
            u16::from_le_bytes([walked[9], walked[10]]),
            0x5fff,
            "fourteen path bits"
        );
        assert!(three.complete(&mut k, &fields).unwrap());
        assert_eq!(three.completed(), FOR_WHOM_THE_VERSE);
        assert_eq!(three.current().unwrap().name, "For Whom the Verse is Sung");
        assert_eq!(
            PromathiaProgress::decode(&three.encode().unwrap()).unwrap(),
            three
        );
        assert!(three.mark(TENZEN_PATH).is_err(), "no branches after 5-3");
        // Chapters 6 and 7 (27I): talks and wins in order, the line's last
        // five battlefields (two beyond the narrow layout), up to the stop at
        // 8-1; The Warrior's Path grants the Light of Al'Taieu.
        let mut late = fields;
        for (step, wins) in [
            (A_PLACE_TO_RETURN, &[13][..]),
            (ONE_TO_BE_FEARED, &[14][..]),
            (CALM_BEFORE_THE_STORM, &[16, 24, 15][..]),
            (WARRIORS_PATH, &[17][..]),
        ] {
            while three.completed() < step {
                assert!(three.complete(&mut k, &late).unwrap());
            }
            for i in wins {
                assert_eq!(
                    three.blocker(&k, &late),
                    Some("Win this mission's battlefields first")
                );
                assert!(late.enter(*i));
                late.resolve(crate::battlefield::Outcome::Won);
            }
            assert!(three.complete(&mut k, &late).unwrap());
            assert!(late.consistent_with(three.completed()).is_ok());
        }
        assert_eq!(three.completed(), GARDEN_OF_ANTIQUITY);
        assert_eq!(three.current().unwrap().name, "Garden of Antiquity");
        // 7-4's Dalham (27L) is a late battlefield: a ledger that completed
        // 7-4 on the two 27I wins alone stays consistent past it, while one
        // still at 7-4 needs it; a waived view completes it without Dalham.
        let ledger = |wins: &mut dyn Iterator<Item = usize>| {
            let mut l = crate::battlefield::Ledger::<Promathia>::default();
            for i in wins {
                assert!(l.enter(i));
                l.resolve(crate::battlefield::Outcome::Won);
            }
            l
        };
        let at_seven_five = ledger(&mut (0..17));
        let past = ledger(&mut (0..18));
        assert!(at_seven_five.consistent_with(WARRIORS_PATH).is_ok());
        assert!(past.consistent_with(GARDEN_OF_ANTIQUITY).is_ok());
        assert!(late.consistent_with(GARDEN_OF_ANTIQUITY).is_ok());
        assert!(late.won(24) && !past.won(24));
        assert_eq!(Promathia::LATE, &[24, 25, 23, 26]);
        let at_calm = PromathiaProgress {
            completed: CALM_BEFORE_THE_STORM,
            ..Default::default()
        };
        let both = ledger(&mut (0..17));
        assert!(both.consistent_with(CALM_BEFORE_THE_STORM).is_ok());
        assert_eq!(
            at_calm.blocker(&k, &both),
            Some("Win this mission's battlefields first")
        );
        assert!(both
            .waive(24)
            .consistent_with(CALM_BEFORE_THE_STORM)
            .is_ok());
        assert_eq!(at_calm.blocker(&k, &both.waive(24)), None);
        assert!(k.has(K::LightOfAltaieu));
        assert!(!late.narrow(), "wins 16 and 17 are wide");
        assert_eq!(
            PromathiaProgress::decode(&three.encode().unwrap()).unwrap(),
            three
        );
        // Chapter 8 (27J): 8-1 needs all three Ru'aern trios, 8-2 Ix'ghrah
        // and 8-3 the Burning Circle; the line then waits at 8-4 Dawn.
        let mut eight = three;
        let mut ch8 = late;
        for (step, wins) in [
            (GARDEN_OF_ANTIQUITY, &[19, 18, 20][..]),
            (A_FATE_DECIDED, &[21][..]),
            (WHEN_ANGELS_FALL, &[22][..]),
        ] {
            assert_eq!(eight.completed(), step);
            for i in wins {
                assert_eq!(
                    eight.blocker(&k, &ch8),
                    Some("Win this mission's battlefields first")
                );
                assert!(ch8.enter(*i));
                ch8.resolve(crate::battlefield::Outcome::Won);
            }
            assert!(eight.complete(&mut k, &ch8).unwrap());
            assert!(ch8.consistent_with(eight.completed()).is_ok());
        }
        assert_eq!(eight.completed(), DAWN);
        assert_eq!(eight.current().unwrap().name, "Dawn");
        assert_eq!(usize::from(DAWN) + 1, PROMATHIA.len());
        assert_eq!(
            PromathiaProgress::decode(&eight.encode().unwrap()).unwrap(),
            eight
        );
        // Passing 5-3 without every path is refused.
        let mut short = walked;
        short[8] = FOR_WHOM_THE_VERSE;
        short[10] &= !(ULMIA_PATH >> 8) as u8;
        assert!(PromathiaProgress::decode(&short).is_err());
        // Branch bits before their held step are refused, and so is marking
        // them there.
        let mut early = held;
        early[8] = THREE_PATHS - 1;
        assert!(PromathiaProgress::decode(&early).is_err());
        let mut fresh = PromathiaProgress::default();
        assert!(fresh.mark(LOUVERANCE_MET).is_err());
        // Beyond the line, unknown branch bits, a ZIL1 header or a foreign
        // padding byte are refused.
        let mut beyond = p.encode().unwrap();
        beyond[8] = PROMATHIA.len() as u8 + 1;
        assert!(PromathiaProgress::decode(&beyond).is_err());
        for unused in [0x20, 0x80] {
            let mut branch = p.encode().unwrap();
            branch[10] |= unused;
            assert!(PromathiaProgress::decode(&branch).is_err(), "bit 13 or 15");
        }
        let mut zil = p.encode().unwrap();
        zil[..8].copy_from_slice(MAGIC);
        assert!(PromathiaProgress::decode(&zil).is_err());
        let mut pad = p.encode().unwrap();
        pad[15] = 1;
        assert!(PromathiaProgress::decode(&pad).is_err());
        // A Zilart record is not a Promathia one.
        let z = Progress {
            completed: 2,
            ..Default::default()
        }
        .encode()
        .unwrap();
        assert!(PromathiaProgress::decode(&z).is_err());
    }
    #[test]
    fn the_aht_urhgan_track_is_its_own_generic_record_with_its_key_item_flow() {
        let mut p = AhtUrhganProgress::default();
        let mut keys = KeyItems::default();
        let fields = crate::battlefield::Ledger::<AhtUrhgan>::default();
        assert_eq!(p.encode().unwrap(), [0; RECORD_SIZE]);
        assert_eq!(fields.encode().unwrap(), [0; RECORD_SIZE]);
        assert_eq!(p.current().unwrap().name, "Land of Sacred Serpents");
        assert!(p.complete(&mut keys, &fields).unwrap());
        assert!(keys.has(K::SuppliesPackage));
        let bytes = p.encode().unwrap();
        assert_eq!(&bytes[..8], b"FFXIAHT1");
        assert_eq!((bytes[8], bytes[9], bytes[10]), (1, 0, 0));
        assert_eq!(AhtUrhganProgress::decode(&bytes).unwrap(), p);
        // Immortal Sentries needs the package and spends it for the badge.
        let mut bare = KeyItems::default();
        let before = (p, bare);
        assert!(!p.complete(&mut bare, &fields).unwrap());
        assert_eq!((p, bare), before);
        let mut q = p;
        let mut k = keys;
        assert!(q.complete(&mut k, &fields).unwrap());
        assert!(!k.has(K::SuppliesPackage) && k.has(K::PscWildcatBadge));
        while q.completed() < ROYAL_PUPPETEER {
            assert!(q.complete(&mut k, &fields).unwrap());
        }
        assert!(!k.has(K::RaillefalsLetter) && k.has(K::RaillefalsNote));
        assert!(k.has(K::AstralCompass));
        // 28D: Royal Puppeteer needs Jody's acid (a field drop, never a step
        // grant) and trades it for the vial.
        assert!(!q.complete(&mut k, &fields).unwrap());
        k.grant(K::JodysAcid);
        assert!(q.complete(&mut k, &fields).unwrap());
        assert!(!k.has(K::JodysAcid) && k.has(K::VialOfSpectralScent));
        // Lost Kingdom is gated by Jazaraat's battlefield; its win grants the
        // coin, and the line ends at The Black Coffin.
        assert_eq!(q.completed(), LOST_KINGDOM);
        assert_eq!(AhtUrhgan::battlefield_for(LOST_KINGDOM), Some(0));
        assert!(!q.complete(&mut k, &fields).unwrap());
        let mut won = crate::battlefield::Ledger::<AhtUrhgan>::default();
        assert!(won.enter(0));
        won.resolve(crate::battlefield::Outcome::Won);
        // The win may rest beside the step while more is asked
        // (`crate::story_beats`), never beside an earlier one.
        assert!(won.consistent_with(LOST_KINGDOM).is_ok());
        assert!(won.consistent_with(LOST_KINGDOM - 1).is_err());
        assert!(q.complete(&mut k, &won).unwrap());
        assert!(k.has(K::EphramadianGoldCoin) && k.has(K::VialOfSpectralScent));
        assert!(won.consistent_with(THE_DOLPHIN_CREST).is_ok());
        assert!(fields.consistent_with(THE_DOLPHIN_CREST).is_err());
        assert!(q.complete(&mut k, &won).unwrap());
        assert_eq!(q.completed(), THE_BLACK_COFFIN);
        // 28E: The Black Coffin is gated by the Cutter's battlefield (index
        // 1) and keeps the coin; the line ends at Shield of Diplomacy.
        assert_eq!(AhtUrhgan::battlefield_for(THE_BLACK_COFFIN), Some(1));
        assert!(!q.complete(&mut k, &won).unwrap());
        assert!(won.enter(1));
        won.resolve(crate::battlefield::Outcome::Won);
        assert!(won.consistent_with(THE_BLACK_COFFIN).is_ok());
        assert!(won.consistent_with(THE_BLACK_COFFIN - 1).is_err());
        assert!(q.complete(&mut k, &won).unwrap());
        assert!(k.has(K::EphramadianGoldCoin));
        assert!(won.consistent_with(GHOSTS_OF_THE_PAST).is_ok());
        while q.completed() < SHIELD_OF_DIPLOMACY {
            assert!(q.complete(&mut k, &won).unwrap());
        }
        // 28F: Shield of Diplomacy is gated by the Decorative Bronze Gate's
        // battlefield (index 2); the line ends at Puppet in Peril.
        assert_eq!(AhtUrhgan::battlefield_for(SHIELD_OF_DIPLOMACY), Some(2));
        assert!(!q.complete(&mut k, &won).unwrap());
        assert!(won.enter(2));
        won.resolve(crate::battlefield::Outcome::Won);
        assert!(won.consistent_with(SHIELD_OF_DIPLOMACY).is_ok());
        assert!(won.consistent_with(SHIELD_OF_DIPLOMACY - 1).is_err());
        assert!(q.complete(&mut k, &won).unwrap());
        assert!(won.consistent_with(SOCIAL_GRACES).is_ok());
        while q.completed() < PUPPET_IN_PERIL {
            assert!(q.complete(&mut k, &won).unwrap());
        }
        // 28G: Puppet in Peril (index 3), Shades of Vengeance (index 4, the
        // permit spent on its win) and Legacy of the Lost (index 5) are
        // gated by their battlefields; the line ends at Stirrings of War.
        for (step, index) in [
            (PUPPET_IN_PERIL, 3),
            (SHADES_OF_VENGEANCE, 4),
            (LEGACY_OF_THE_LOST, 5),
        ] {
            while q.completed() < step {
                assert!(q.complete(&mut k, &won).unwrap());
            }
            assert_eq!(AhtUrhgan::battlefield_for(step), Some(index));
            assert!(!q.complete(&mut k, &won).unwrap());
            if step == SHADES_OF_VENGEANCE {
                assert!(k.has(K::PeriqiaPermit));
            }
            assert!(won.enter(index));
            won.resolve(crate::battlefield::Outcome::Won);
            assert!(won.consistent_with(step).is_ok());
            assert!(won.consistent_with(step - 1).is_err());
            assert!(q.complete(&mut k, &won).unwrap());
        }
        assert!(!k.has(K::PeriqiaPermit) && k.has(K::PercipientEye));
        while q.completed() < STIRRINGS_OF_WAR {
            assert!(q.complete(&mut k, &won).unwrap());
        }
        assert!(k.has(K::LuminianDagger));
        // 28H: Stirrings of War grants the summons, Allied Rumblings spends
        // it; Path of Darkness (index 6, the route spent on its win) and
        // Nashmeira's Plea (index 7) are gated by their battlefields; the
        // line ends at Ragnarok.
        assert!(q.complete(&mut k, &won).unwrap());
        assert!(k.has(K::AlliedCouncilSummons));
        for (step, index) in [(PATH_OF_DARKNESS, 6), (NASHMEIRAS_PLEA, 7)] {
            while q.completed() < step {
                assert!(q.complete(&mut k, &won).unwrap());
            }
            assert!(!k.has(K::AlliedCouncilSummons));
            assert_eq!(AhtUrhgan::battlefield_for(step), Some(index));
            assert!(!q.complete(&mut k, &won).unwrap());
            if step == PATH_OF_DARKNESS {
                assert!(k.has(K::NyzulIsleRoute));
            }
            assert!(won.enter(index));
            won.resolve(crate::battlefield::Outcome::Won);
            assert!(won.consistent_with(step).is_ok());
            assert!(won.consistent_with(step - 1).is_err());
            assert!(q.complete(&mut k, &won).unwrap());
        }
        assert!(!k.has(K::NyzulIsleRoute) && k.has(K::MythrilMirror));
        assert_eq!(q.completed(), RAGNAROK);
        // 28I: the finale's four steps carry no key items; the line ends at
        // Eternal Mercenary.
        assert_eq!(usize::from(ETERNAL_MERCENARY) + 1, AHT_URHGAN.len());
        for step in RAGNAROK..=ETERNAL_MERCENARY {
            let s = &AHT_URHGAN[usize::from(step)];
            assert!(s.requires.is_empty() && s.consumes.is_empty() && s.grants.is_empty());
            assert_eq!(AhtUrhgan::battlefield_for(step), None);
            assert!(!q.finished());
            assert!(q.complete(&mut k, &won).unwrap());
        }
        assert!(q.finished());
        assert!(!q.complete(&mut k, &won).unwrap());
        // No branch bits, nothing beyond the line, no foreign headers.
        let mut branch = bytes;
        branch[9] = 1;
        assert!(AhtUrhganProgress::decode(&branch).is_err());
        let mut beyond = bytes;
        beyond[8] = AHT_URHGAN.len() as u8 + 1;
        assert!(AhtUrhganProgress::decode(&beyond).is_err());
        let mut pad = bytes;
        pad[15] = 1;
        assert!(AhtUrhganProgress::decode(&pad).is_err());
        let mut cop = bytes;
        cop[..8].copy_from_slice(b"FFXICOP1");
        assert!(AhtUrhganProgress::decode(&cop).is_err());
        assert!(PromathiaProgress::decode(&bytes).is_err());
        assert!(p.mark(1).is_err(), "no held step");
        // The empty ledger refuses every non-zero record, including bare
        // headers of either layout and a Promathia ledger.
        let mut none = crate::battlefield::Ledger::<AhtUrhgan>::default();
        assert!(!none.enter(8) && !none.used());
        for magic in [b"FFXIBCF4", b"FFXIBCF5", b"FFXIBCF2", b"FFXIBCF3"] {
            let mut raw = [0u8; RECORD_SIZE];
            raw[..8].copy_from_slice(magic);
            assert!(crate::battlefield::Ledger::<AhtUrhgan>::decode(&raw).is_err());
            // 28D: win 0 is Lost Kingdom; 28E: win 1 is The Black Coffin;
            // 28F: win 2 is Shield of Diplomacy; 28G: wins 3 to 5; 28H: wins
            // 6 and 7; win 8 is beyond the table.
            raw[15] = 0x01;
            assert!(crate::battlefield::Ledger::<AhtUrhgan>::decode(&raw).is_err());
        }
    }
}
