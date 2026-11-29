//! re802: the Crystal War quest log (retail quest log area 7), the gate of
//! the Wings of the Goddess missions, and the Windurst nation quests.
//!
//! Retail (and LandSandBoat's `xi.wotg.helpers`, read as a reference; the
//! quest ids are its `xi.quest.id.crystalWar` data) holds WotG mission 2,
//! "Back to the Beginning", until one of the second nation quests is
//! complete: Claws of the Griffon (San d'Oria), Fires of Discontent
//! (Bastok) or The Tigress Strikes (Windurst). Mission 4, "The Queen of the
//! Dance", waits likewise for Wrath of the Griffon, Burden of Suspicion or A
//! Manifest Problem. The user's decision (2026-11-21) is binding: the
//! engine enforces the retail gate even while the quests are not all
//! served; re800's stand-in that let mission 2 complete without them is
//! gone.
//!
//! The log is a quest's status (available, accepted, completed) by its
//! LandSandBoat id, the campaign allegiance, the Crystal War key items and
//! the served quests' own variables; it rides inside
//! [`crate::wotg::Progress`] and is saved as the CWQ1 record (save161).
//!
//! **The Windurst chain** ([`talk`]; LandSandBoat's quest scripts read as a
//! reference, the event ids and parameters are its data, checked against
//! the owned event banks): Kalsu-Kalasu in Crawlers' Nest [S] hands over
//! the Green Recommendation Letter (event 1); Miah Riyuh in Windurst Waters
//! [S] takes it and starts Snake on the Plains (103, or 105 without a
//! letter once one was spent), handing over Zonpa-Zippa's putty; the three
//! Sealed Entrances of West Sarutabaruta [S] are sealed with it; Miah Riyuh
//! completes the quest (106) and the character joins the Cobra Unit
//! (allegiance 3, the Bronze Ribbon of Service). Dhea Prandoleh starts The
//! Tigress Stirs (128); the ??? of West Sarutabaruta [S] gives the Small
//! Starfruit; the Acolyte Hostel's lower door completes it (129). Dhea
//! Prandoleh starts The Tigress Strikes (133); Rotih Moalghett in Fort
//! Karugo-Narugo [S] (101), its ??? (102), the War Lynx the ??? calls, the
//! ??? again (103) and Dhea Prandoleh (134) complete it. re828: an offer
//! event's answer is read back ([`Offer`], `crate::event_answer`): a declined
//! offer leaves the quest available, a "give up" answer abandons it.
//!
//! **The San d'Oria chain** (re806, LandSandBoat's `WOTG_SAN_0..2`):
//! Randecque in Garlaige Citadel [S] hands over the Red Recommendation
//! Letter (1; 2 and 12 after); Mainchelite in Southern San d'Oria [S] takes
//! it and starts Steamed Rams (7, or 10 for a character already pledged);
//! the three ??? of East Ronfaure [S] give the Charred Propeller, the Piece
//! of Shattered Lumber and the Oxidized Plate (1-3); Mainchelite completes
//! it (12, or 624 when pledged) and the character joins the Royal Army's
//! Iron Rams (allegiance 1). **Gifts of the Griffon**: Louxiard (21, then
//! after a zone 22), Rholont (23: the quest and seven Plumes d'Or), the
//! seven plumes traded to Rongelouts N Distaud, Louxiard, Sabiliont,
//! Machionage, Loillie, Elnonde and Illeuse (25-31), Rholont again (24).
//! **Claws of the Griffon**, from the next Vana'diel day: Rholont (47, then
//! after a zone 48, 50), Jugner Forest [S] entered from East Ronfaure [S]
//! (200), its ??? (201, 202 calls Fingerfilcher Dradzad), the Orc's defeat,
//! the ??? (203) complete it.
//!
//! **The Bastok chain** (re806, `WOTG_BAS_0..2`): Turbulent Storm in The
//! Eldieme Necropolis [S] hands over the Blue Recommendation Letter (7; 8
//! and 9 after); Adelbrecht in Bastok Markets [S] takes it and starts The
//! Fighting Fourth (139), handing over the Battle Rations; Gebhardt (102),
//! Roderich (104) and the Barricade (106) of North Gustaberg [S];
//! Adelbrecht completes it (143) and the character joins the Fighting
//! Fourth (allegiance 2). **Better Part of Valor** starts on entering North
//! Gustaberg [S] from Bastok Markets [S] (1: the Clump of Animal Hair);
//! Engelhart (116), the ??? of North Gustaberg [S] (3), Leadavox in
//! Vunkerl Inlet [S] (101, then 103 for a Gnole Claw: the Xhifhut),
//! Engelhart (118: 10,000 gil and the Warning Letter). **Fires of
//! Discontent**: Engelhart (120), Pagdako (122), Iron Eater in the
//! Metalworks (956), Engelhart (124), the ??? of Grauberg [S] (11),
//! Engelhart (126), Gentle Tiger (160), Engelhart (164: 10,000 gil).
//! A trade is speaking to the NPC while the item is carried (the engine
//! has no trade window); the item is taken as retail's trade takes it.
//!
//! **re842 (user decision 2026-11-23: open the blocked story gates, retail
//! prerequisites kept):** Perils of the Griffon completes: the ??? of
//! Jugner Forest [S] hands over the Orcish Warmachine Body with an
//! ENGINE-AUTHORED text stand-in (its owned event 82/210 is not in the
//! install), Rholont's 633 completes it. **In a Haze of Glory**
//! (LandSandBoat's `WOTG_SAN_6`): Rholont 637, Diordinne in Garlaige Citadel
//! [S] (31: the quest and the Number Eight Shelter Key; 37; 34/35/36 the
//! spare key the next day), the Wooden Crates (32), the Ghoyu's Reverie
//! battle (`crate::instance_battles`, ENGINE-AUTHORED; entering with the
//! key spends it), the return to Garlaige Citadel [S] (33) and Rholont
//! after 18:00 (82 completes it; 81 earlier). WotG mission 8's gate is then
//! met. **Light in the Darkness** runs on through its Ruhotz Silvermines
//! instance (93/4 on entry, LandSandBoat's Sapphirine Quadav: seven of ten
//! defeated), the return to Pashhow Marshlands [S] (902) and Gentle Tiger
//! (27 completes it); a lost instance needs a new key (Blatherix: 1,000
//! gil, 23). re846: the item rewards (Elixir, Fullmetal Bullet, Adaman
//! Ingot) are given and kept beside the save (`world_host::extras`: older
//! builds refuse an unknown inventory item); the titles are earned by the
//! authority (`crate::titles`). CWQ1 never holds what v117/v118 refuse: Perils of the
//! Griffon complete is recorded as accepted, In a Haze of Glory not at
//! all, Light in the Darkness past progress 4 (or complete) as progress 4;
//! the rest rides in the `.coalition` sidecar ([`Log::extension`],
//! `world_host::coalition_desk`).
use glam::Vec3;
/// re870: Songbirds in a Snowstorm and Blood of Heroes (WotG mission 26's
/// gate).
mod heroes;
pub use heroes::*;
/// re906: the Bastok route to WotG mission 26, Knot Quite There and Beans
/// Ahoy.
mod nation;
pub use nation::*;

/// Crystal War quest ids (LandSandBoat's `xi.quest.id.crystalWar`).
pub const THE_FIGHTING_FOURTH: u8 = 7;
pub const SNAKE_ON_THE_PLAINS: u8 = 8;
pub const STEAMED_RAMS: u8 = 9;
pub const BETTER_PART_OF_VALOR: u8 = 12;
pub const FIRES_OF_DISCONTENT: u8 = 13;
pub const GIFTS_OF_THE_GRIFFON: u8 = 15;
pub const CLAWS_OF_THE_GRIFFON: u8 = 16;
/// re807.
pub const BOY_AND_THE_BEAST: u8 = 24;
pub const THE_TIGRESS_STIRS: u8 = 17;
pub const THE_TIGRESS_STRIKES: u8 = 18;
/// re813.
pub const LIGHT_IN_THE_DARKNESS: u8 = 19;
pub const BURDEN_OF_SUSPICION: u8 = 20;
pub const WRATH_OF_THE_GRIFFON: u8 = 25;
pub const A_MANIFEST_PROBLEM: u8 = 28;
/// re814: the fourth nation quests (WotG mission 8's gate) and Perils of
/// the Griffon, which opens San d'Oria's.
pub const FIRE_IN_THE_HOLE: u8 = 36;
pub const PERILS_OF_THE_GRIFFON: u8 = 37;
pub const IN_A_HAZE_OF_GLORY: u8 = 38;
pub const A_FEAST_FOR_GNATS: u8 = 40;
/// re847: WotG mission 15's San d'Oria gate (LandSandBoat's `WOTG_SAN_7`,
/// `WOTG_SAN_8`, read as references). Never in CWQ1 or `.coalition` (every
/// byte of both is checked by v118/v119): their state rides in `.extras`
/// ([`Log::valor_story`]).
pub const THE_PRICE_OF_VALOR: u8 = 44;
pub const BONDS_THAT_NEVER_DIE: u8 = 45;
/// re870: WotG mission 26's gate (LandSandBoat's `meetsMission26Reqs`:
/// the nations' tenth quests, `WOTG_BAS_10`, `WOTG_SAN_10`, Windurst's).
pub const WHAT_PRICE_LOYALTY: u8 = 50;
pub const BLOOD_OF_HEROES: u8 = 52;
pub const HOWL_FROM_THE_HEAVENS: u8 = 54;
pub const MISSION_TWENTY_SIX_GATE: [u8; 3] =
    [WHAT_PRICE_LOYALTY, BLOOD_OF_HEROES, HOWL_FROM_THE_HEAVENS];

/// The quests one of which completes before WotG mission 2 can
/// (LandSandBoat's `meetsMission3Reqs`, named for the mission it unlocks).
pub const MISSION_TWO_GATE: [u8; 3] = [
    CLAWS_OF_THE_GRIFFON,
    FIRES_OF_DISCONTENT,
    THE_TIGRESS_STRIKES,
];
/// The quests one of which completes before WotG mission 4 can
/// (LandSandBoat's `meetsMission4Reqs`).
pub const MISSION_FOUR_GATE: [u8; 3] = [
    WRATH_OF_THE_GRIFFON,
    BURDEN_OF_SUSPICION,
    A_MANIFEST_PROBLEM,
];

/// The quests one of which completes before WotG mission 8 can
/// (LandSandBoat's `meetsMission8Reqs`; re814).
pub const MISSION_EIGHT_GATE: [u8; 3] = [FIRE_IN_THE_HOLE, IN_A_HAZE_OF_GLORY, A_FEAST_FOR_GNATS];

/// The quests the engine serves (re802: the Windurst chain; re806: the San
/// d'Oria and Bastok chains; re813: Light in the Darkness up to its
/// Corroded Door; re814: Perils of the Griffon up to its Jugner Forest [S]
/// ???; re842: both complete, and In a Haze of Glory).
pub const SERVED: [u8; 14] = [
    IN_A_HAZE_OF_GLORY,
    PERILS_OF_THE_GRIFFON,
    LIGHT_IN_THE_DARKNESS,
    SNAKE_ON_THE_PLAINS,
    THE_TIGRESS_STIRS,
    THE_TIGRESS_STRIKES,
    STEAMED_RAMS,
    GIFTS_OF_THE_GRIFFON,
    CLAWS_OF_THE_GRIFFON,
    THE_FIGHTING_FOURTH,
    BETTER_PART_OF_VALOR,
    FIRES_OF_DISCONTENT,
    BOY_AND_THE_BEAST,
    WRATH_OF_THE_GRIFFON,
];

/// The quest names the engine shows (LandSandBoat's quest titles).
pub fn quest_name(id: u8) -> Option<&'static str> {
    Some(match id {
        SNAKE_ON_THE_PLAINS => "Snake on the Plains",
        THE_TIGRESS_STIRS => "The Tigress Stirs",
        THE_TIGRESS_STRIKES => "The Tigress Strikes",
        STEAMED_RAMS => "Steamed Rams",
        GIFTS_OF_THE_GRIFFON => "Gifts of the Griffon",
        THE_FIGHTING_FOURTH => "The Fighting Fourth",
        BETTER_PART_OF_VALOR => "Better Part of Valor",
        CLAWS_OF_THE_GRIFFON => "Claws of the Griffon",
        FIRES_OF_DISCONTENT => "Fires of Discontent",
        BOY_AND_THE_BEAST => "Boy and the Beast",
        WRATH_OF_THE_GRIFFON => "Wrath of the Griffon",
        LIGHT_IN_THE_DARKNESS => "Light in the Darkness",
        PERILS_OF_THE_GRIFFON => "Perils of the Griffon",
        IN_A_HAZE_OF_GLORY => "In a Haze of Glory",
        THE_PRICE_OF_VALOR => "The Price of Valor",
        BONDS_THAT_NEVER_DIE => "Bonds That Never Die",
        SONGBIRDS_IN_A_SNOWSTORM => "Songbirds in a Snowstorm",
        BLOOD_OF_HEROES => "Blood of Heroes",
        // re906.
        BURDEN_OF_SUSPICION => "Burden of Suspicion",
        STORM_ON_THE_HORIZON => "Storm on the Horizon",
        FIRE_IN_THE_HOLE => "Fire in the Hole",
        QUELLING_THE_STORM => "Quelling the Storm",
        HONOR_UNDER_FIRE => "Honor Under Fire",
        BENEATH_THE_MASK => "Beneath the Mask",
        WHAT_PRICE_LOYALTY => "What Price Loyalty",
        KNOT_QUITE_THERE => "Knot Quite There",
        BEANS_AHOY => "Beans Ahoy",
        _ => return None,
    })
}

/// The highest quest id the log holds (ids are below 128).
pub const MAX_ID: u8 = 127;

/// A quest's status in the log.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Available,
    Accepted,
    Completed,
}

/// re802: the Crystal War key items the Windurst chain hands over (retail
/// key items; held in the CWQ1 record, not the KEY2 extent, which has four
/// codes left). re806: the San d'Oria and Bastok chains' nine (bits 4-7 in
/// the record's key byte, 8-12 in its last byte).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Key {
    GreenRecommendationLetter = 0,
    ZonpaZippasAllPurposePutty = 1,
    SmallStarfruit = 2,
    BronzeRibbonOfService = 3,
    RedRecommendationLetter = 4,
    CharredPropeller = 5,
    OxidizedPlate = 6,
    PieceOfShatteredLumber = 7,
    BlueRecommendationLetter = 8,
    BattleRations = 9,
    ClumpOfAnimalHair = 10,
    Xhifhut = 11,
    WarningLetter = 12,
    /// re807: Boy and the Beast's and Wrath of the Griffon's (bits 13-15,
    /// the record's last byte).
    VunkerlHerbMemo = 13,
    VunkerlHerb = 14,
    MilitaryScrip = 15,
}
impl Key {
    pub const ALL: [Self; 16] = [
        Self::GreenRecommendationLetter,
        Self::ZonpaZippasAllPurposePutty,
        Self::SmallStarfruit,
        Self::BronzeRibbonOfService,
        Self::RedRecommendationLetter,
        Self::CharredPropeller,
        Self::OxidizedPlate,
        Self::PieceOfShatteredLumber,
        Self::BlueRecommendationLetter,
        Self::BattleRations,
        Self::ClumpOfAnimalHair,
        Self::Xhifhut,
        Self::WarningLetter,
        Self::VunkerlHerbMemo,
        Self::VunkerlHerb,
        Self::MilitaryScrip,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::GreenRecommendationLetter => "Green Recommendation Letter",
            Self::ZonpaZippasAllPurposePutty => "Zonpa-Zippa's All-Purpose Putty",
            Self::SmallStarfruit => "Small Starfruit",
            Self::BronzeRibbonOfService => "Bronze Ribbon of Service",
            Self::RedRecommendationLetter => "Red Recommendation Letter",
            Self::CharredPropeller => "Charred Propeller",
            Self::OxidizedPlate => "Oxidized Plate",
            Self::PieceOfShatteredLumber => "Piece of Shattered Lumber",
            Self::BlueRecommendationLetter => "Blue Recommendation Letter",
            Self::BattleRations => "Battle Rations",
            Self::ClumpOfAnimalHair => "Clump of Animal Hair",
            Self::Xhifhut => "Xhifhut",
            Self::WarningLetter => "Warning Letter",
            Self::VunkerlHerbMemo => "Vunkerl Herb Memo",
            Self::VunkerlHerb => "Vunkerl Herb",
            Self::MilitaryScrip => "Military Scrip",
        }
    }
    fn bit(self) -> u16 {
        1 << (self as u8)
    }
}

/// Campaign allegiance (LandSandBoat's `getCampaignAllegiance`: 0 none, 1
/// San d'Oria, 2 Bastok, 3 Windurst).
pub const ALLEGIANCE_SAN_DORIA: u8 = 1;
pub const ALLEGIANCE_BASTOK: u8 = 2;
pub const ALLEGIANCE_WINDURST: u8 = 3;

/// The character's Crystal War quest log.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Log {
    accepted: u128,
    completed: u128,
    /// Campaign allegiance (0-3).
    allegiance: u8,
    /// The Crystal War key items held ([`Key`] bits).
    keys: u16,
    /// Snake on the Plains' sealed doors (bits 0-2) and, bit 3, its spent
    /// letter (LandSandBoat's quest vars `Doors`, `LetterUsed`).
    snake: u8,
    /// The Tigress Strikes' progress 0-3 (`Prog`), bit 6 the War Lynx
    /// called by the ???, bit 7 the War Lynx defeated (`LynxKilled`).
    strikes: u8,
    /// re806: the San d'Oria chain's variables, by the state of Gifts of
    /// the Griffon and Claws of the Griffon (they never run together):
    /// before Gifts begins, its `Prog` (bits 0-1) and must-zone (bit 2);
    /// Gifts accepted, the plumes traded (bits 0-6, `Option`) and the
    /// replacement wait (bit 8, `Timer` set); Gifts complete and Claws not
    /// begun, the Vana'diel day Gifts completed (Claws' `Timer`, the day's
    /// low 16 bits); Claws accepted, its `Prog` (bits 0-2), must-zone (bit
    /// 3), `Option` (bit 4) and Fingerfilcher Dradzad called (bit 5).
    /// re807: Claws complete, by the state of Boy and the Beast and Wrath
    /// of the Griffon (they never run together): Boy's `Prog` (bits 0-1,
    /// before and while it runs) and `Option` (bit 2); Wrath's `Prog` (bits
    /// 0-1) and Cobraclaw Buchzvotch called (bit 3).
    san: u16,
    /// re806: The Fighting Fourth's `Prog` (bits 0-1) and Better Part of
    /// Valor's or Fires of Discontent's `Prog` (bits 2-4). re813: Light in
    /// the Darkness's `Prog` (bits 5-7, 0-4 while it runs; zero before
    /// re813, so older builds refuse them).
    bastok: u8,
    /// re833: offer answers the server keeps (LandSandBoat quest vars) that
    /// CWQ1 has no room for: every byte of it is checked by older builds,
    /// so these live beside the save (`world_host::quest_answers`) and never
    /// in the record. [`RAMS_DECLINED`]: Steamed Rams' `Option`.
    answers: u8,
    /// re842 (never in CWQ1; beside the save in `.coalition`,
    /// [`Log::extension`]): In a Haze of Glory's `Prog` (0-3) and `Timer`
    /// day (0: unset), and the [`STORY`] flags.
    haze_prog: u8,
    haze_day: u16,
    story: u8,
    /// re847 (never in CWQ1 or `.coalition`; `.extras`,
    /// [`Log::valor_story`]): The Price of Valor's `Prog` (0-6), Bonds That
    /// Never Die's `Prog` (0-5), their key items ([`V_KEYS`]), the flags
    /// ([`V_FLAGS`]) and The Price of Valor's `Timer` day (set by In a Haze
    /// of Glory's completion; 0 unset).
    valor: [u8; VALOR_SIZE],
    /// re870 (never in CWQ1 or `.coalition`; `.extras`' wings entry,
    /// [`Log::heroes_story`]): Songbirds in a Snowstorm's and Blood of
    /// Heroes' variables (`heroes`).
    later: u16,
    /// re906 (never in CWQ1 or `.coalition`; `.extras`' nation entry,
    /// [`Log::nation_story`]): the Bastok route's, Knot Quite There's and
    /// Beans Ahoy's variables (`nation`).
    nation: [u8; NATION_SIZE],
}

/// re847: [`Log::valor`]'s bytes.
pub const VALOR_SIZE: usize = 6;
/// re847: the `.extras` story bytes of the two quests ([`Log::valor_story`]).
pub const VALOR_STORY_SIZE: usize = 8;
/// re847: the key items of The Price of Valor (Long-Life Biscuits, Flask of
/// Kingdom Water, Ronfaure Maple Syrup, Biscuit a la Rholont) and of Bonds
/// That Never Die (Letter to Count Aurchiat, Length of Jugner Ivy).
const V_BISCUITS: u8 = 0x01;
const V_FLASK: u8 = 0x02;
const V_SYRUP: u8 = 0x04;
const V_ROLONT: u8 = 0x08;
const V_LETTER: u8 = 0x10;
const V_IVY: u8 = 0x20;
const V_KEYS: u8 = V_BISCUITS | V_FLASK | V_SYRUP | V_ROLONT | V_LETTER | V_IVY;
/// re847: The Price of Valor's must-zone and `Timer` set (In a Haze of
/// Glory's completion), Madthrasher Zradbodd called up and defeated (the
/// zone's local variable), Bonds That Never Die's `Option` (Rongelouts N
/// Distaud's 654 owed).
const V_MUST_ZONE: u8 = 0x01;
const V_WAIT: u8 = 0x02;
const V_NM_CALLED: u8 = 0x04;
const V_NM_DEFEATED: u8 = 0x08;
const V_BONDS_OPTION: u8 = 0x10;
const V_FLAGS: u8 = V_MUST_ZONE | V_WAIT | V_NM_CALLED | V_NM_DEFEATED | V_BONDS_OPTION;
pub const LONG_LIFE_BISCUITS: &str = "Long-Life Biscuits";
pub const FLASK_OF_KINGDOM_WATER: &str = "Flask of Kingdom Water";
pub const RONFAURE_MAPLE_SYRUP: &str = "Ronfaure Maple Syrup";
pub const BISCUIT_A_LA_RHOLONT: &str = "Biscuit a la Rholont";
pub const LETTER_TO_COUNT_AURCHIAT: &str = "Letter to Count Aurchiat";
pub const LENGTH_OF_JUGNER_IVY: &str = "Length of Jugner Ivy";
/// re847: The Price of Valor's quest monster (Vunkerl Inlet [S]; the owned
/// row, LandSandBoat's scripted `Madthrasher_Zradbodd`).
pub const MADTHRASHER_ZRADBODD: u32 = 0x0105_3178;
/// re847: LandSandBoat's `setPos(-285.717, 0.5, 88.107, 98)` back into
/// Jugner Forest [S] after Bonds That Never Die's Everbloom Hollow battle.
pub const BONDS_RETURN: ([f32; 3], u8) = ([-285.717, 0.5, 88.107], 98);
/// re847: ENGINE-AUTHORED stand-ins where LandSandBoat gathers (the engine
/// has no logging): a Logging Point gives the key item the quest wants.
pub const SYRUP_STAND_IN: &str =
    "You tap the maple at the Logging Point. Obtained key item: Ronfaure Maple Syrup.";
pub const IVY_STAND_IN: &str =
    "You cut a length of ivy at the Logging Point. Obtained key item: Length of Jugner Ivy.";
/// re847: ENGINE-AUTHORED: the Mossy Stump leads into Everbloom Hollow
/// (LandSandBoat has no script for the way in).
pub const MOSSY_STUMP_PASSAGE: &str =
    "Beneath the Mossy Stump a hollow opens. The way leads onward.";

/// re842: the Orcish Warmachine Body (Perils of the Griffon), the Number
/// Eight Shelter Key (In a Haze of Glory), Diordinne's 37 seen (its
/// `Option`), Light in the Darkness's instance entered with the Mine Shaft
/// Key (spent), and its replacement key held (progress 7).
const WARMACHINE: u8 = 0x01;
const SHELTER_KEY: u8 = 0x02;
const HAZE_OPTION: u8 = 0x04;
const LIGHT_ENTERED: u8 = 0x08;
const LIGHT_KEY_AGAIN: u8 = 0x10;
const STORY: u8 = WARMACHINE | SHELTER_KEY | HAZE_OPTION | LIGHT_ENTERED | LIGHT_KEY_AGAIN;
/// re842: the extension's bytes beside the save.
pub const EXTENSION_SIZE: usize = 6;
const EXT_PERILS_DONE: u8 = 0x01;
const EXT_HAZE_ACCEPTED: u8 = 0x02;
const EXT_HAZE_DONE: u8 = 0x04;
const EXT_LIGHT_DONE: u8 = 0x08;
/// re842: the zones of the instances these quests enter.
pub const RUHOTZ_SILVERMINES: u16 = 93;
pub const GHOYUS_REVERIE: u16 = 129;
/// re842: Light in the Darkness's highest progress (7: the instance lost,
/// a new key wanted; LandSandBoat's `onInstanceFailure`).
pub const LIGHT_MAX: u8 = 7;
/// re842: Blatherix's price for a replacement key (LandSandBoat's 1,000
/// gil).
pub const MINE_SHAFT_KEY_AGAIN_GIL: u32 = 1000;
pub const WARMACHINE_BODY: &str = "Orcish Warmachine Body";
pub const SHELTER_KEY_NAME: &str = "Number Eight Shelter Key";
/// re842: ENGINE-AUTHORED stand-in for Perils of the Griffon's event 82/210
/// (the owned Jugner Forest [S] bank lacks it): the ???'s text and the key
/// item line.
pub const WARMACHINE_STAND_IN: &str = "Half buried in the undergrowth lies the shattered body of an Orcish warmachine. You salvage what you can carry. Obtained key item: Orcish Warmachine Body.";
/// re842: the title Perils of the Griffon awards (LandSandBoat's
/// `quest.reward`; the engine keeps no title list: the completed quest is
/// the record, and the log line names it).
pub const PERILS_TITLE: &str = "Knight of the Swiftwing Griffin";

/// re833: Steamed Rams was declined once (LandSandBoat's `Option` = 1:
/// Mainchelite then plays 8 / 11, Randecque's event 1 is told).
pub const RAMS_DECLINED: u8 = 0x01;
/// The answer bits this build knows.
pub const ANSWERS: u8 = RAMS_DECLINED;

/// The CWQ1 record (save161).
pub const RECORD_SIZE: usize = 48;
const MAGIC: &[u8; 4] = b"CWQ1";
const REVISION: u32 = 1;
const SNAKE_DOORS: u8 = 0x07;
const SNAKE_LETTER: u8 = 0x08;
const STRIKES_PROGRESS: u8 = 0x03;
const LYNX_CALLED: u8 = 0x40;
const LYNX_KILLED: u8 = 0x80;
const GIFTS_PROGRESS: u16 = 0x0003;
const GIFTS_MUST_ZONE: u16 = 0x0004;
const GIFTS_PLUMES: u16 = 0x007f;
const GIFTS_WAIT: u16 = 0x0100;
const CLAWS_PROGRESS: u16 = 0x0007;
const CLAWS_MUST_ZONE: u16 = 0x0008;
const CLAWS_OPTION: u16 = 0x0010;
const CLAWS_CALLED: u16 = 0x0020;
const BOY_PROGRESS: u16 = 0x0003;
const BOY_OPTION: u16 = 0x0004;
const WRATH_PROGRESS: u16 = 0x0003;
const WRATH_CALLED: u16 = 0x0008;
/// re814: Perils of the Griffon before it begins (Boy and the Beast and
/// Wrath of the Griffon complete): its `Prog` (bits 0-1), the must-zone and
/// the day wait Wrath of the Griffon's completion set (LandSandBoat's
/// `setMustZone` and `Timer = VanadielUniqueDay() + 1`: bit 2, and bit 3
/// with the completion day's low twelve bits in 4-15).
const PERILS_PROGRESS: u16 = 0x0003;
const PERILS_MUST_ZONE: u16 = 0x0004;
const PERILS_WAIT: u16 = 0x0008;
const PERILS_DAY_SHIFT: u16 = 4;
const FOURTH_PROGRESS: u8 = 0x03;
const VALOR_PROGRESS: u8 = 0x1c;
/// re813: Light in the Darkness's progress (bits 5-7).
const LIGHT_PROGRESS: u8 = 0xe0;
/// re813: the highest Light in the Darkness progress the engine reaches
/// (4: entered Pashhow Marshlands [S] from Grauberg [S]; 5 and later need
/// the Ruhotz Silvermines instance).
pub const LIGHT_LAST: u8 = 4;
/// re813: Blatherix's price for the Mine Shaft Key (LandSandBoat's gil
/// trade; the 30 Goblin Chocolates are no engine item).
pub const MINE_SHAFT_KEY_GIL: u32 = 5000;
pub const MINE_SHAFT_KEY: &str = "Mine Shaft Key";
/// re813: the Corroded Door's page at Light in the Darkness's progress 4
/// (engine text). re842: the instance behind it is served.
pub const CORRODED_DOOR_INSTANCE: &str =
    "The Mine Shaft Key turns in the Corroded Door's lock. The Ruhotz Silvermines lie beyond.";
/// re842: the door once the key is spent (engine text).
pub const CORRODED_DOOR_NO_KEY: &str =
    "The Corroded Door is locked. Blatherix in Bastok Markets may have another key.";
/// The plumes Gifts of the Griffon asks to be traded.
pub const PLUMES: u16 = 7;
/// re806: Fingerfilcher Dradzad, Claws of the Griffon's Orc (Jugner Forest
/// [S], LandSandBoat's scripted `FINGERFILCHER_DRADZAD`; the owned row).
pub const FINGERFILCHER_DRADZAD: u32 = 0x0105_2176;
/// re807: Cobraclaw Buchzvotch, Wrath of the Griffon's Orc (Jugner Forest
/// [S], LandSandBoat's scripted `COBRACLAW_BUCHZVOTCH`; the owned row).
pub const COBRACLAW_BUCHZVOTCH: u32 = 0x0105_2178;
/// re807: Wyatt's payment for the Military Scrip (LandSandBoat's
/// `npcUtil.giveCurrency(player, 'gil', 20147)`).
pub const SCRIP_GIL: u32 = 20_147;
/// Better Part of Valor's and Fires of Discontent's gil.
pub const VALOR_GIL: u32 = 10_000;

/// The Vana'diel day (the world clock's day count) the San d'Oria chain's
/// wait is measured in.
pub fn vanadiel_day(clock: crate::clock::WorldClock) -> u32 {
    (clock.ticks() / (crate::clock::TICKS_PER_MINUTE * 1440)) as u32
}

impl Log {
    /// Whether anything is recorded (the record must be saved). re833: the
    /// answers kept beside the save do not count.
    pub fn used(self) -> bool {
        Self {
            answers: 0,
            ..self.recorded()
        } != Self::default()
    }
    /// re842: the log as CWQ1 holds it (what v117 and v118 accept): Perils
    /// of the Griffon complete recorded as accepted, In a Haze of Glory
    /// left out, Light in the Darkness past progress 4 or complete as
    /// progress 4, the extension's fields left out.
    pub fn recorded(self) -> Self {
        let mut r = Self {
            haze_prog: 0,
            haze_day: 0,
            story: 0,
            valor: [0; VALOR_SIZE],
            later: 0,
            nation: [0; NATION_SIZE],
            ..self
        };
        // re847: The Price of Valor and Bonds That Never Die (`.extras`;
        // re870: and Songbirds in a Snowstorm and Blood of Heroes; re906:
        // and the nation entry's quests).
        let gate = (1u128 << THE_PRICE_OF_VALOR)
            | (1u128 << BONDS_THAT_NEVER_DIE)
            | (1u128 << SONGBIRDS_IN_A_SNOWSTORM)
            | (1u128 << BLOOD_OF_HEROES);
        r.accepted &= !(gate | NATION_GATE);
        r.completed &= !(gate | NATION_DONE_GATE);
        let perils = 1u128 << PERILS_OF_THE_GRIFFON;
        if r.completed & perils != 0 {
            r.completed &= !perils;
            r.accepted |= perils;
        }
        let haze = 1u128 << IN_A_HAZE_OF_GLORY;
        r.accepted &= !haze;
        r.completed &= !haze;
        let light = 1u128 << LIGHT_IN_THE_DARKNESS;
        if r.completed & light != 0 {
            r.completed &= !light;
            r.accepted |= light;
            r.set_light_progress(LIGHT_LAST);
        } else if r.accepted & light != 0 && r.light_progress() > LIGHT_LAST {
            r.set_light_progress(LIGHT_LAST);
        }
        r
    }
    /// re842: the extension beside the save (`world_host::coalition_desk`),
    /// `None` while CWQ1 holds the whole log.
    pub fn extension(self) -> Option<[u8; EXTENSION_SIZE]> {
        // re847: the two quests in `.extras` do not count.
        let base = self.without_valor();
        if base.recorded() == base {
            return None;
        }
        let mut flags = 0;
        if self.completed(PERILS_OF_THE_GRIFFON) {
            flags |= EXT_PERILS_DONE;
        }
        match self.status(IN_A_HAZE_OF_GLORY) {
            Status::Accepted => flags |= EXT_HAZE_ACCEPTED,
            Status::Completed => flags |= EXT_HAZE_DONE,
            Status::Available => {}
        }
        if self.completed(LIGHT_IN_THE_DARKNESS) {
            flags |= EXT_LIGHT_DONE;
        }
        let d = self.haze_day.to_le_bytes();
        let light = if self.accepted(LIGHT_IN_THE_DARKNESS) {
            self.light_progress()
        } else {
            0
        };
        Some([flags, self.haze_prog, d[0], d[1], self.story, light])
    }
    /// re842: the log with an extension applied, only onto the log as CWQ1
    /// held it (the same recorded fields) and only when valid; else the
    /// log unchanged.
    pub fn with_extension(self, b: [u8; EXTENSION_SIZE]) -> Self {
        if self.recorded() != self
            || b[0] & !(EXT_PERILS_DONE | EXT_HAZE_ACCEPTED | EXT_HAZE_DONE | EXT_LIGHT_DONE) != 0
            || b[5] > LIGHT_MAX
        {
            return self;
        }
        let mut r = self;
        if b[0] & EXT_PERILS_DONE != 0 {
            r.accepted &= !(1 << PERILS_OF_THE_GRIFFON);
            r.completed |= 1 << PERILS_OF_THE_GRIFFON;
        }
        if b[0] & EXT_HAZE_ACCEPTED != 0 {
            r.accepted |= 1 << IN_A_HAZE_OF_GLORY;
        }
        if b[0] & EXT_HAZE_DONE != 0 {
            r.completed |= 1 << IN_A_HAZE_OF_GLORY;
        }
        if b[0] & EXT_LIGHT_DONE != 0 {
            r.accepted &= !(1 << LIGHT_IN_THE_DARKNESS);
            r.completed |= 1 << LIGHT_IN_THE_DARKNESS;
            r.bastok &= !LIGHT_PROGRESS;
        } else if b[5] != 0 {
            r.set_light_progress(b[5]);
        }
        r.haze_prog = b[1];
        r.haze_day = u16::from_le_bytes([b[2], b[3]]);
        r.story = b[4];
        if r.recorded() != self || r.validate().is_err() {
            return self;
        }
        r
    }
    /// re847: the log without The Price of Valor and Bonds That Never Die.
    fn without_valor(self) -> Self {
        let gate = (1u128 << THE_PRICE_OF_VALOR)
            | (1u128 << BONDS_THAT_NEVER_DIE)
            | (1u128 << SONGBIRDS_IN_A_SNOWSTORM)
            | (1u128 << BLOOD_OF_HEROES);
        Self {
            accepted: self.accepted & !(gate | NATION_GATE),
            completed: self.completed & !(gate | NATION_DONE_GATE),
            valor: [0; VALOR_SIZE],
            later: 0,
            nation: [0; NATION_SIZE],
            ..self
        }
    }
    /// re847: The Price of Valor's and Bonds That Never Die's state for
    /// `.extras` (their statuses, 0 available, 1 accepted, 2 complete, in
    /// bits 0-1 and 2-3, then [`Log::valor`]), `None` while untouched.
    pub fn valor_story(self) -> Option<[u8; VALOR_STORY_SIZE]> {
        let s = |q| match self.status(q) {
            Status::Available => 0u8,
            Status::Accepted => 1,
            Status::Completed => 2,
        };
        let v = self.valor;
        let b = [
            s(THE_PRICE_OF_VALOR) | s(BONDS_THAT_NEVER_DIE) << 2,
            v[0],
            v[1],
            v[2],
            v[3],
            v[4],
            v[5],
            0,
        ];
        (b != [0; VALOR_STORY_SIZE]).then_some(b)
    }
    /// re847: the log with its `.extras` story applied (only onto a log
    /// that holds neither quest, and only when valid); else unchanged.
    pub fn with_valor_story(self, b: [u8; VALOR_STORY_SIZE]) -> Self {
        if self.valor != [0; VALOR_SIZE]
            || self.status(THE_PRICE_OF_VALOR) != Status::Available
            || self.status(BONDS_THAT_NEVER_DIE) != Status::Available
            || b[0] & !0x0f != 0
            || b[7] != 0
        {
            return self;
        }
        let mut r = self;
        for (q, st) in [
            (THE_PRICE_OF_VALOR, b[0] & 3),
            (BONDS_THAT_NEVER_DIE, b[0] >> 2),
        ] {
            match st {
                0 => {}
                1 => r.accepted |= 1 << q,
                2 => r.completed |= 1 << q,
                _ => return self,
            }
        }
        r.valor.copy_from_slice(&b[1..7]);
        if r.validate().is_err() {
            return self;
        }
        r
    }
    /// re847: The Price of Valor's `Prog`.
    pub fn valor_quest_progress(self) -> u8 {
        self.valor[0]
    }
    /// re847: Bonds That Never Die's `Prog`.
    pub fn bonds_progress(self) -> u8 {
        self.valor[1]
    }
    fn valor_day(self) -> u16 {
        u16::from_le_bytes([self.valor[4], self.valor[5]])
    }
    /// re847: In a Haze of Glory complete: The Price of Valor's `Timer`
    /// (the next day) and must-zone (LandSandBoat's `onEventFinish` of 82).
    fn set_valor_wait(&mut self, today: u32) {
        let d = ((today.wrapping_add(1)) & 0xffff).max(1) as u16;
        self.valor[3] |= V_WAIT | V_MUST_ZONE;
        self.valor[4..6].copy_from_slice(&d.to_le_bytes());
    }
    /// re847: The Price of Valor's wait spent (LandSandBoat's `not
    /// getMustZone and Timer <= VanadielUniqueDay()`).
    fn valor_wait_over(self, today: u32) -> bool {
        self.valor[3] & V_MUST_ZONE == 0
            && (self.valor[3] & V_WAIT == 0
                || ((today & 0xffff) as u16).wrapping_sub(self.valor_day()) < 0x8000)
    }
    /// re847: whether Madthrasher Zradbodd is called up (The Price of
    /// Valor at `Prog` 5, the Underbrush's 205 played).
    pub fn madthrasher_up(self) -> bool {
        self.accepted(THE_PRICE_OF_VALOR) && self.valor[0] == 5 && self.valor[3] & V_NM_CALLED != 0
    }
    /// re847: Madthrasher Zradbodd defeated (LandSandBoat's `onMobDeath`:
    /// `nmDefeated`). `true` when it counted.
    pub fn madthrasher_defeated(&mut self) -> bool {
        if !self.madthrasher_up() {
            return false;
        }
        self.valor[3] = (self.valor[3] & !V_NM_CALLED) | V_NM_DEFEATED;
        true
    }
    /// re847: Madthrasher Zradbodd left undefeated (dismissed): the
    /// Underbrush calls him again.
    pub fn madthrasher_dismissed(&mut self) {
        self.valor[3] &= !V_NM_CALLED;
    }
    /// re847: whether Bonds That Never Die's Everbloom Hollow battle is
    /// wanted (`Prog` 3, after the Mossy Stump's 214).
    pub fn bonds_battle_wanted(self) -> bool {
        self.accepted(BONDS_THAT_NEVER_DIE) && self.valor[1] == 3
    }
    /// re847: the battle won (LandSandBoat's 10000 finish: `Prog` 4 and the
    /// `setPos` back into Jugner Forest [S], [`BONDS_RETURN`]).
    pub fn bonds_battle_won(&mut self) -> bool {
        if !self.bonds_battle_wanted() {
            return false;
        }
        self.valor[1] = 4;
        true
    }
    /// re847: WotG mission 15's gate (LandSandBoat's `meetsMission15Reqs`):
    /// Bonds That Never Die complete (Honor Under Fire and The Forbidden
    /// Path, the other nations' routes, are not served).
    pub fn mission_fifteen_met(self) -> bool {
        self.completed(BONDS_THAT_NEVER_DIE)
    }
    /// re870: WotG mission 26's gate (LandSandBoat's `meetsMission26Reqs`).
    pub fn mission_twenty_six_met(self) -> bool {
        MISSION_TWENTY_SIX_GATE.iter().any(|q| self.completed(*q))
    }
    /// re847: the two quests' key items held, by name.
    pub fn valor_keys(self) -> Vec<&'static str> {
        [
            (V_BISCUITS, LONG_LIFE_BISCUITS),
            (V_FLASK, FLASK_OF_KINGDOM_WATER),
            (V_SYRUP, RONFAURE_MAPLE_SYRUP),
            (V_ROLONT, BISCUIT_A_LA_RHOLONT),
            (V_LETTER, LETTER_TO_COUNT_AURCHIAT),
            (V_IVY, LENGTH_OF_JUGNER_IVY),
        ]
        .into_iter()
        .filter(|(b, _)| self.valor[2] & b != 0)
        .map(|(_, n)| n)
        .collect()
    }
    /// re833: the offer answers kept beside the save ([`ANSWERS`] bits).
    pub fn answers(self) -> u8 {
        self.answers
    }
    /// re833: this log with the answers a sidecar kept (unknown bits
    /// dropped).
    pub fn with_answers(mut self, answers: u8) -> Self {
        self.answers = answers & ANSWERS;
        self
    }
    /// re833: whether Steamed Rams was declined once.
    pub fn rams_declined(self) -> bool {
        self.answers & RAMS_DECLINED != 0
    }
    pub fn status(self, id: u8) -> Status {
        if id > MAX_ID {
            Status::Available
        } else if self.completed & (1 << id) != 0 {
            Status::Completed
        } else if self.accepted & (1 << id) != 0 {
            Status::Accepted
        } else {
            Status::Available
        }
    }
    pub fn completed(self, id: u8) -> bool {
        self.status(id) == Status::Completed
    }
    pub fn accepted(self, id: u8) -> bool {
        self.status(id) == Status::Accepted
    }
    /// Accept quest `id`; `false` when it is not available.
    pub fn begin(&mut self, id: u8) -> bool {
        if id > MAX_ID || self.status(id) != Status::Available {
            return false;
        }
        // re806: the San d'Oria chain's pre-quest variables end with the
        // quest's start.
        if id == GIFTS_OF_THE_GRIFFON
            || id == CLAWS_OF_THE_GRIFFON
            || id == WRATH_OF_THE_GRIFFON
            || id == PERILS_OF_THE_GRIFFON
        {
            self.san = 0;
        }
        self.accepted |= 1 << id;
        true
    }
    /// Complete accepted quest `id` (its quest variables are cleared, as
    /// LandSandBoat's `quest:complete`); `false` when it is not accepted.
    pub fn complete(&mut self, id: u8) -> bool {
        if self.status(id) != Status::Accepted {
            return false;
        }
        self.accepted &= !(1 << id);
        self.completed |= 1 << id;
        self.clear_vars(id);
        true
    }
    /// Drop accepted quest `id` (retail's `delQuest`: the quest becomes
    /// available again); `false` when it was not accepted.
    pub fn abandon(&mut self, id: u8) -> bool {
        if self.status(id) != Status::Accepted {
            return false;
        }
        self.accepted &= !(1 << id);
        self.clear_vars(id);
        true
    }
    fn clear_vars(&mut self, id: u8) {
        match id {
            SNAKE_ON_THE_PLAINS => self.snake = 0,
            THE_TIGRESS_STRIKES => self.strikes = 0,
            STEAMED_RAMS => self.answers &= !RAMS_DECLINED,
            GIFTS_OF_THE_GRIFFON | CLAWS_OF_THE_GRIFFON => self.san = 0,
            BOY_AND_THE_BEAST | WRATH_OF_THE_GRIFFON => self.san = 0,
            // re842: and the Orcish Warmachine Body.
            PERILS_OF_THE_GRIFFON => {
                self.san = 0;
                self.story &= !WARMACHINE;
            }
            // re842: In a Haze of Glory's variables and key.
            IN_A_HAZE_OF_GLORY => {
                self.haze_prog = 0;
                self.haze_day = 0;
                self.story &= !(SHELTER_KEY | HAZE_OPTION);
            }
            // re847: The Price of Valor's variables and keys (the Biscuit a
            // la Rholont stays, as LandSandBoat keeps it).
            THE_PRICE_OF_VALOR => {
                self.valor[0] = 0;
                self.valor[2] &= !(V_BISCUITS | V_FLASK | V_SYRUP);
                self.valor[3] &= !(V_MUST_ZONE | V_WAIT | V_NM_CALLED | V_NM_DEFEATED);
                self.valor[4] = 0;
                self.valor[5] = 0;
            }
            BONDS_THAT_NEVER_DIE => {
                self.valor[1] = 0;
                self.valor[2] &= !(V_LETTER | V_IVY);
            }
            THE_FIGHTING_FOURTH => self.bastok &= !FOURTH_PROGRESS,
            BETTER_PART_OF_VALOR | FIRES_OF_DISCONTENT => self.bastok &= !VALOR_PROGRESS,
            LIGHT_IN_THE_DARKNESS => {
                self.bastok &= !LIGHT_PROGRESS;
                self.story &= !(LIGHT_ENTERED | LIGHT_KEY_AGAIN);
            }
            _ => {}
        }
    }
    /// Whether WotG mission 2 may complete ([`MISSION_TWO_GATE`]).
    pub fn mission_two_met(self) -> bool {
        MISSION_TWO_GATE.iter().any(|q| self.completed(*q))
    }
    /// Whether WotG mission 4 may complete ([`MISSION_FOUR_GATE`]).
    pub fn mission_four_met(self) -> bool {
        MISSION_FOUR_GATE.iter().any(|q| self.completed(*q))
    }
    /// re814: whether WotG mission 8 may begin ([`MISSION_EIGHT_GATE`]).
    pub fn mission_eight_met(self) -> bool {
        MISSION_EIGHT_GATE.iter().any(|q| self.completed(*q))
    }
    /// LandSandBoat's `hasCompletedFirstQuest`: one of the first nation
    /// quests (Steamed Rams, Snake on the Plains, The Fighting Fourth).
    pub fn first_quest_done(self) -> bool {
        [STEAMED_RAMS, SNAKE_ON_THE_PLAINS, THE_FIGHTING_FOURTH]
            .iter()
            .any(|q| self.completed(*q))
    }
    /// Snake on the Plains' "other nation accepted": Steamed Rams or The
    /// Fighting Fourth in progress.
    fn other_nation_accepted(self) -> bool {
        self.accepted(STEAMED_RAMS) || self.accepted(THE_FIGHTING_FOURTH)
    }
    pub fn allegiance(self) -> u8 {
        self.allegiance
    }
    pub fn has(self, key: Key) -> bool {
        self.keys & key.bit() != 0
    }
    /// `false` when already held.
    pub fn grant(&mut self, key: Key) -> bool {
        let new = !self.has(key);
        self.keys |= key.bit();
        new
    }
    /// `false` when not held.
    pub fn take(&mut self, key: Key) -> bool {
        let held = self.has(key);
        self.keys &= !key.bit();
        held
    }
    /// The Crystal War key items held.
    pub fn keys(self) -> impl Iterator<Item = Key> {
        Key::ALL.into_iter().filter(move |k| self.has(*k))
    }
    /// Snake on the Plains' sealed doors (bits 0-2).
    pub fn sealed_doors(self) -> u8 {
        self.snake & SNAKE_DOORS
    }
    /// The Tigress Strikes' progress (0-3).
    pub fn strikes_progress(self) -> u8 {
        self.strikes & STRIKES_PROGRESS
    }
    pub fn lynx_killed(self) -> bool {
        self.strikes & LYNX_KILLED != 0
    }
    /// Whether the quest War Lynx of Fort Karugo-Narugo [S] is up: The
    /// Tigress Strikes at progress 2, called by the ???, not yet defeated.
    pub fn lynx_up(self) -> bool {
        self.accepted(THE_TIGRESS_STRIKES)
            && self.strikes_progress() == 2
            && self.strikes & LYNX_CALLED != 0
            && !self.lynx_killed()
    }
    /// The quest War Lynx is defeated (LandSandBoat's `onMobDeath`: the
    /// quest variable `LynxKilled`). `true` when it counted.
    pub fn lynx_defeated(&mut self) -> bool {
        if !self.lynx_up() {
            return false;
        }
        self.strikes |= LYNX_KILLED;
        true
    }
    fn set_strikes_progress(&mut self, p: u8) {
        self.strikes = (self.strikes & !STRIKES_PROGRESS) | (p & STRIKES_PROGRESS);
    }
    /// re806: Gifts of the Griffon's progress before it begins (0-2).
    pub fn gifts_progress(self) -> u8 {
        if self.status(GIFTS_OF_THE_GRIFFON) == Status::Available
            && self.status(CLAWS_OF_THE_GRIFFON) == Status::Available
        {
            (self.san & GIFTS_PROGRESS) as u8
        } else {
            0
        }
    }
    /// re806: the plumes traded for Gifts of the Griffon (bits 0-6).
    pub fn plumes_traded(self) -> u16 {
        if self.accepted(GIFTS_OF_THE_GRIFFON) {
            self.san & GIFTS_PLUMES
        } else {
            0
        }
    }
    /// re806: Claws of the Griffon's progress (0-4).
    pub fn claws_progress(self) -> u8 {
        if self.accepted(CLAWS_OF_THE_GRIFFON) {
            (self.san & CLAWS_PROGRESS) as u8
        } else {
            0
        }
    }
    fn set_claws_progress(&mut self, p: u16) {
        self.san = (self.san & !CLAWS_PROGRESS) | (p & CLAWS_PROGRESS);
    }
    /// re806: whether Claws of the Griffon may begin on Vana'diel day
    /// `today`: Gifts of the Griffon complete, on a later day than it was
    /// (LandSandBoat's `Timer = VanadielUniqueDay() + 1`).
    pub fn claws_ready(self, today: u32) -> bool {
        self.completed(GIFTS_OF_THE_GRIFFON)
            && self.status(CLAWS_OF_THE_GRIFFON) == Status::Available
            && (1..0x8000).contains(&(today as u16).wrapping_sub(self.san))
    }
    /// re806: whether Claws of the Griffon's Orc is up: progress 3, called
    /// by the ??? (LandSandBoat's `SpawnMob` at event 202).
    pub fn dradzad_up(self) -> bool {
        self.claws_progress() == 3 && self.san & CLAWS_CALLED != 0
    }
    /// re806: Fingerfilcher Dradzad is defeated (LandSandBoat's
    /// `onMobDeath`: progress 3 -> 4). `true` when it counted.
    pub fn dradzad_defeated(&mut self) -> bool {
        if !self.dradzad_up() {
            return false;
        }
        self.san &= !CLAWS_CALLED;
        self.set_claws_progress(4);
        true
    }
    /// re807: Fingerfilcher Dradzad left undefeated (dismissed before a
    /// save or a departure): the ??? calls him again.
    pub fn dradzad_dismissed(&mut self) {
        if self.claws_progress() == 3 {
            self.san &= !CLAWS_CALLED;
        }
    }
    /// re807: Boy and the Beast's progress (0-3, before and while it runs).
    pub fn boy_progress(self) -> u8 {
        if self.completed(CLAWS_OF_THE_GRIFFON) && !self.completed(BOY_AND_THE_BEAST) {
            (self.san & BOY_PROGRESS) as u8
        } else {
            0
        }
    }
    fn set_boy_progress(&mut self, p: u16) {
        self.san = (self.san & !BOY_PROGRESS) | (p & BOY_PROGRESS);
    }
    /// re807: Wrath of the Griffon's progress (0-3).
    pub fn wrath_progress(self) -> u8 {
        if self.accepted(WRATH_OF_THE_GRIFFON) {
            (self.san & WRATH_PROGRESS) as u8
        } else {
            0
        }
    }
    fn set_wrath_progress(&mut self, p: u16) {
        self.san = (self.san & !WRATH_PROGRESS) | (p & WRATH_PROGRESS);
    }
    /// re807: whether Wrath of the Griffon's Orc is up: progress 1, called
    /// by the ??? (LandSandBoat's `SpawnMob` at event 205).
    pub fn cobraclaw_up(self) -> bool {
        self.wrath_progress() == 1 && self.san & WRATH_CALLED != 0
    }
    /// re807: Cobraclaw Buchzvotch is defeated (LandSandBoat's
    /// `onMobDeath`: progress 1 -> 2). `true` when it counted.
    pub fn cobraclaw_defeated(&mut self) -> bool {
        if !self.cobraclaw_up() {
            return false;
        }
        self.san &= !WRATH_CALLED;
        self.set_wrath_progress(2);
        true
    }
    /// re807: Cobraclaw Buchzvotch left undefeated: the ??? calls him again.
    pub fn cobraclaw_dismissed(&mut self) {
        if self.wrath_progress() == 1 {
            self.san &= !WRATH_CALLED;
        }
    }
    /// re814: whether Perils of the Griffon's pre-quest variables are in
    /// use (Boy and the Beast and Wrath of the Griffon complete, Perils not
    /// begun).
    fn perils_pending(self) -> bool {
        self.completed(BOY_AND_THE_BEAST)
            && self.completed(WRATH_OF_THE_GRIFFON)
            && self.status(PERILS_OF_THE_GRIFFON) == Status::Available
    }
    /// re814: Perils of the Griffon's progress before it begins (0-3).
    pub fn perils_progress(self) -> u8 {
        if self.perils_pending() {
            (self.san & PERILS_PROGRESS) as u8
        } else {
            0
        }
    }
    fn set_perils_progress(&mut self, p: u16) {
        self.san = (self.san & !PERILS_PROGRESS) | (p & PERILS_PROGRESS);
    }
    /// re814: Wrath of the Griffon completed on Vana'diel day `today`:
    /// Perils of the Griffon waits for a zone and the next day.
    fn arm_perils(&mut self, today: u32) {
        self.san = PERILS_MUST_ZONE | PERILS_WAIT | (((today & 0xfff) as u16) << PERILS_DAY_SHIFT);
    }
    /// re814: whether Perils of the Griffon's day wait is over on day
    /// `today` (LandSandBoat's `Timer <= VanadielUniqueDay()`, the timer
    /// the completion day + 1; a log without the wait, such as one that
    /// completed Wrath of the Griffon before re814, reads 0 and waits for
    /// nothing). The day is kept modulo 4096, read within 2048 days.
    pub fn perils_day_passed(self, today: u32) -> bool {
        if self.san & PERILS_WAIT == 0 {
            return true;
        }
        let set = self.san >> PERILS_DAY_SHIFT;
        (1..0x800).contains(&((today as u16 & 0xfff).wrapping_sub(set) & 0xfff))
    }
    /// re814: whether Perils of the Griffon's must-zone mark is set.
    pub fn perils_must_zone(self) -> bool {
        self.perils_pending() && self.san & PERILS_MUST_ZONE != 0
    }
    /// re806: The Fighting Fourth's progress (0-3).
    pub fn fourth_progress(self) -> u8 {
        self.bastok & FOURTH_PROGRESS
    }
    fn set_fourth_progress(&mut self, p: u8) {
        self.bastok = (self.bastok & !FOURTH_PROGRESS) | (p & FOURTH_PROGRESS);
    }
    /// re806: Better Part of Valor's or Fires of Discontent's progress.
    pub fn valor_progress(self) -> u8 {
        (self.bastok & VALOR_PROGRESS) >> 2
    }
    fn set_valor_progress(&mut self, p: u8) {
        self.bastok = (self.bastok & !VALOR_PROGRESS) | ((p << 2) & VALOR_PROGRESS);
    }
    /// re813: Light in the Darkness's progress.
    pub fn light_progress(self) -> u8 {
        (self.bastok & LIGHT_PROGRESS) >> 5
    }
    fn set_light_progress(&mut self, p: u8) {
        self.bastok = (self.bastok & !LIGHT_PROGRESS) | ((p << 5) & LIGHT_PROGRESS);
    }
    /// re813: whether the Mine Shaft Key is held (Blatherix's 23 hands it
    /// over at progress 2 -> 3; the instance behind the Corroded Door, not
    /// served, would take it): the progress, never a separate bit (CWQ1's
    /// sixteen key bits are all in use).
    pub fn mine_shaft_key(self) -> bool {
        // re842: the instance spends it (LandSandBoat's `delKeyItem` at
        // registration); a lost instance's replacement (progress 7).
        self.accepted(LIGHT_IN_THE_DARKNESS)
            && match self.light_progress() {
                3 | 4 => self.story & LIGHT_ENTERED == 0,
                LIGHT_MAX => self.story & LIGHT_KEY_AGAIN != 0,
                _ => false,
            }
    }
    /// re842: In a Haze of Glory's `Prog`.
    pub fn haze_progress(self) -> u8 {
        self.haze_prog
    }
    /// re842: whether the Number Eight Shelter Key is held.
    pub fn shelter_key(self) -> bool {
        self.story & SHELTER_KEY != 0
    }
    /// re842: whether the Orcish Warmachine Body is held.
    pub fn warmachine_body(self) -> bool {
        self.story & WARMACHINE != 0
    }
    /// re842: whether the Ruhotz Silvermines instance was entered with the
    /// key (spent) and not yet won.
    pub fn light_entered(self) -> bool {
        self.story & LIGHT_ENTERED != 0
    }
    /// re842: arriving in Ruhotz Silvermines: with the Mine Shaft Key at
    /// progress 4 (or a replacement at 7) the key is spent and 93/4 plays;
    /// the instance battle then opens (`crate::instance_battles`).
    pub fn enter_light_instance(&mut self) -> Option<Answer> {
        if !self.mine_shaft_key() || !matches!(self.light_progress(), 4 | LIGHT_MAX) {
            return None;
        }
        self.story = (self.story | LIGHT_ENTERED) & !LIGHT_KEY_AGAIN;
        Some(event(4, "You use the Mine Shaft Key."))
    }
    /// re842: the Ruhotz Silvermines battle won (seven Quadav defeated):
    /// progress 5 (LandSandBoat's `onInstanceComplete`).
    pub fn light_instance_won(&mut self) -> bool {
        if !self.accepted(LIGHT_IN_THE_DARKNESS) || self.story & LIGHT_ENTERED == 0 {
            return false;
        }
        self.story &= !LIGHT_ENTERED;
        self.set_light_progress(5);
        true
    }
    /// re842: arriving in Ghoyu's Reverie at In a Haze of Glory's `Prog` 1
    /// with the shelter key: the key is spent and the battle opens.
    pub fn enter_haze_instance(&mut self) -> bool {
        if !self.accepted(IN_A_HAZE_OF_GLORY) || self.haze_prog != 1 || !self.shelter_key() {
            return false;
        }
        self.story &= !SHELTER_KEY;
        true
    }
    /// re842: the Ghoyu's Reverie battle won: `Prog` 2.
    pub fn haze_instance_won(&mut self) -> bool {
        if !self.accepted(IN_A_HAZE_OF_GLORY) || self.haze_prog != 1 {
            return false;
        }
        self.haze_prog = 2;
        true
    }
    /// re806: leaving an area clears the quests' must-zone marks
    /// (LandSandBoat's `getMustZone`).
    fn zoned(&mut self) {
        if self.status(GIFTS_OF_THE_GRIFFON) == Status::Available
            && self.status(CLAWS_OF_THE_GRIFFON) == Status::Available
        {
            self.san &= !GIFTS_MUST_ZONE;
        }
        if self.accepted(CLAWS_OF_THE_GRIFFON) {
            self.san &= !CLAWS_MUST_ZONE;
        }
        // re814: Perils of the Griffon's mark (set by Wrath of the Griffon).
        if self.perils_pending() {
            self.san &= !PERILS_MUST_ZONE;
        }
        // re847: The Price of Valor's mark; Madthrasher Zradbodd's local
        // variable ends with the zone.
        self.valor[3] &= !(V_MUST_ZONE | V_NM_CALLED | V_NM_DEFEATED);
        // re906.
        self.nation_zoned();
    }
    /// Completions only grow; an accepted quest may be abandoned.
    pub fn retains_history(self, previous: Self) -> bool {
        self.completed & previous.completed == previous.completed
    }
    /// The raw bit sets (accepted, completed).
    pub fn bits(self) -> (u128, u128) {
        (self.accepted, self.completed)
    }
    /// A log from raw bit sets; `None` when a quest is both accepted and
    /// completed.
    pub fn from_bits(accepted: u128, completed: u128) -> Option<Self> {
        (accepted & completed == 0).then_some(Self {
            accepted,
            completed,
            ..Self::default()
        })
    }
    /// A test fixture: the log with quest `id` complete.
    pub fn with_completed(id: u8) -> Self {
        let mut log = Self::default();
        log.begin(id);
        log.complete(id);
        log
    }
    /// re807: a trusted verification seed (the viewer's `--verify-areas`
    /// warp seed `claws:N` / `wrath:N`): the San d'Oria chain up to Claws
    /// of the Griffon (or Wrath of the Griffon) accepted at progress `n`,
    /// its predecessors complete. Never a gameplay path.
    pub fn verification_seed(quest: u8, n: u8) -> Result<Self, String> {
        let mut log = Self::default();
        let done: &[u8] = match quest {
            CLAWS_OF_THE_GRIFFON if n <= 4 => &[STEAMED_RAMS, GIFTS_OF_THE_GRIFFON],
            WRATH_OF_THE_GRIFFON if n <= 3 => &[
                STEAMED_RAMS,
                GIFTS_OF_THE_GRIFFON,
                CLAWS_OF_THE_GRIFFON,
                BOY_AND_THE_BEAST,
            ],
            _ => return Err("Unknown Crystal War verification seed".into()),
        };
        for q in done {
            log.begin(*q);
            log.complete(*q);
        }
        log.allegiance = ALLEGIANCE_SAN_DORIA;
        log.begin(quest);
        log.san = u16::from(n);
        log.validate()?;
        Ok(log)
    }
    /// re842: a trusted verification seed (the viewer's warp seeds
    /// `perils:N`, `haze:N`, `light:N`): Wrath of the Griffon complete and
    /// Perils of the Griffon accepted (N 1: the Orcish Warmachine Body
    /// held; 2: complete); Perils complete and In a Haze of Glory at `Prog`
    /// N (the shelter key held at 0-1; 4: complete); Fires of Discontent
    /// complete and Light in the Darkness at progress N. Never a gameplay
    /// path.
    pub fn story_seed(quest: u8, n: u8) -> Result<Self, String> {
        let mut log = Self::verification_seed(WRATH_OF_THE_GRIFFON, 0)?;
        log.complete(WRATH_OF_THE_GRIFFON);
        match quest {
            PERILS_OF_THE_GRIFFON if n <= 2 => {
                log.begin(PERILS_OF_THE_GRIFFON);
                match n {
                    1 => log.story |= WARMACHINE,
                    2 => {
                        log.complete(PERILS_OF_THE_GRIFFON);
                    }
                    _ => {}
                }
            }
            IN_A_HAZE_OF_GLORY if n <= 4 => {
                log.begin(PERILS_OF_THE_GRIFFON);
                log.complete(PERILS_OF_THE_GRIFFON);
                log.begin(IN_A_HAZE_OF_GLORY);
                if n == 4 {
                    log.complete(IN_A_HAZE_OF_GLORY);
                } else {
                    log.haze_prog = n;
                    if n <= 1 {
                        log.story |= SHELTER_KEY;
                    }
                }
            }
            LIGHT_IN_THE_DARKNESS if n <= LIGHT_MAX => {
                log.begin(FIRES_OF_DISCONTENT);
                log.complete(FIRES_OF_DISCONTENT);
                log.begin(LIGHT_IN_THE_DARKNESS);
                log.set_light_progress(n);
            }
            _ => return Err("Unknown Crystal War story seed".into()),
        }
        log.validate()?;
        Ok(log)
    }
    /// re847: a trusted verification seed (the viewer's warp seeds
    /// `valor:N`, `bonds:N`) over In a Haze of Glory complete (its wait
    /// spent): The Price of Valor at `Prog` N (0-2 before the Felled Trees,
    /// the Biscuit a la Rholont held at 2; 12 accepted at 2; 3-6 accepted;
    /// 7 complete); or, The Price of Valor complete, Bonds That Never Die
    /// (0 available; 1 the letter held; 10 + P accepted at `Prog` P, the
    /// ivy held from 2; 9 complete). Never a gameplay path.
    pub fn valor_seed(self, quest: u8, n: u8) -> Result<Self, String> {
        let mut log = self;
        if !log.completed(IN_A_HAZE_OF_GLORY) {
            // Over another seed (`wings:MS`): Perils of the Griffon and In
            // a Haze of Glory complete.
            let both = (1u128 << PERILS_OF_THE_GRIFFON) | (1u128 << IN_A_HAZE_OF_GLORY);
            log.accepted &= !both;
            log.completed |= both;
            log.haze_prog = 0;
            log.haze_day = 0;
            log.story &= !(WARMACHINE | SHELTER_KEY | HAZE_OPTION);
            log.san = 0;
        }
        log.valor = [0; VALOR_SIZE];
        match (quest, n) {
            (THE_PRICE_OF_VALOR, 0..=2) => {
                log.valor[0] = n;
                if n == 2 {
                    log.valor[2] = V_ROLONT;
                }
            }
            (THE_PRICE_OF_VALOR, 12 | 3..=6) => {
                log.begin(THE_PRICE_OF_VALOR);
                log.valor[0] = if n == 12 { 2 } else { n };
                log.valor[2] = V_ROLONT;
            }
            (THE_PRICE_OF_VALOR, 7) => {
                log.completed |= 1 << THE_PRICE_OF_VALOR;
                log.valor[2] = V_ROLONT;
            }
            (BONDS_THAT_NEVER_DIE, _) => {
                log.completed |= 1 << THE_PRICE_OF_VALOR;
                log.valor[2] = V_ROLONT;
                match n {
                    0 => {}
                    1 => log.valor[2] |= V_LETTER,
                    10..=15 => {
                        log.begin(BONDS_THAT_NEVER_DIE);
                        log.valor[1] = n - 10;
                        if n >= 12 {
                            log.valor[2] |= V_IVY;
                        }
                    }
                    9 => log.completed |= 1 << BONDS_THAT_NEVER_DIE,
                    _ => return Err("Unknown Bonds That Never Die seed".into()),
                }
            }
            _ => return Err("Unknown Price of Valor seed".into()),
        }
        log.validate()?;
        Ok(log)
    }
    /// The record's own consistency.
    pub fn validate(self) -> Result<(), String> {
        if self.accepted & self.completed != 0 {
            return Err("Crystal War quest both accepted and complete".into());
        }
        // re870: Songbirds in a Snowstorm's and Blood of Heroes' variables.
        if !self.heroes_valid() {
            return Err("Invalid Songbirds in a Snowstorm or Blood of Heroes state".into());
        }
        // re906: the Bastok route's, Knot Quite There's and Beans Ahoy's.
        if !self.nation_valid() {
            return Err("Invalid Bastok route, Knot Quite There or Beans Ahoy state".into());
        }
        if self.allegiance > ALLEGIANCE_WINDURST {
            return Err("Unknown campaign allegiance".into());
        }
        if u32::from(self.keys) >> Key::ALL.len() != 0 {
            return Err("Unknown Crystal War key item".into());
        }
        if self.snake & !(SNAKE_DOORS | SNAKE_LETTER) != 0
            || self.strikes & !(LYNX_KILLED | LYNX_CALLED | STRIKES_PROGRESS) != 0
        {
            return Err("Invalid Crystal War quest state".into());
        }
        if self.snake & SNAKE_DOORS != 0 && !self.accepted(SNAKE_ON_THE_PLAINS) {
            return Err("Sealed doors without Snake on the Plains".into());
        }
        if self.strikes != 0 && !self.accepted(THE_TIGRESS_STRIKES) {
            return Err("Tigress Strikes progress without the quest".into());
        }
        // re806: the San d'Oria chain's variables, by its quests' state.
        let san_ok = match (
            self.status(GIFTS_OF_THE_GRIFFON),
            self.status(CLAWS_OF_THE_GRIFFON),
        ) {
            // re807: Boy and the Beast's and Wrath of the Griffon's.
            (_, Status::Completed) => match (
                self.status(BOY_AND_THE_BEAST),
                self.status(WRATH_OF_THE_GRIFFON),
            ) {
                (Status::Available, Status::Available) => {
                    self.san & !BOY_PROGRESS == 0 && self.san & BOY_PROGRESS <= 2
                }
                (Status::Accepted, Status::Available) => {
                    self.san & !(BOY_PROGRESS | BOY_OPTION) == 0 && self.san & BOY_PROGRESS >= 2
                }
                (Status::Completed, Status::Accepted) => {
                    self.san & !(WRATH_PROGRESS | WRATH_CALLED) == 0
                        && (self.san & WRATH_CALLED == 0 || self.san & WRATH_PROGRESS == 1)
                }
                (Status::Completed, Status::Available) => self.san == 0,
                // re814: Perils of the Griffon's variables before it begins
                // (every bit is a field; without the wait the day is zero);
                // none while it runs or after.
                (Status::Completed, Status::Completed) => {
                    if self.status(PERILS_OF_THE_GRIFFON) == Status::Available {
                        self.san & PERILS_WAIT != 0 || self.san >> PERILS_DAY_SHIFT == 0
                    } else {
                        self.san == 0
                    }
                }
                _ => false,
            },
            (_, Status::Accepted) => {
                self.san & !(CLAWS_PROGRESS | CLAWS_MUST_ZONE | CLAWS_OPTION | CLAWS_CALLED) == 0
                    && self.san & CLAWS_PROGRESS <= 4
                    && (self.san & CLAWS_CALLED == 0 || self.san & CLAWS_PROGRESS == 3)
            }
            (Status::Completed, Status::Available) => true,
            (Status::Accepted, Status::Available) => self.san & !(GIFTS_PLUMES | GIFTS_WAIT) == 0,
            (Status::Available, Status::Available) => {
                self.san & !(GIFTS_PROGRESS | GIFTS_MUST_ZONE) == 0
                    && self.san & GIFTS_PROGRESS <= 2
                    && (self.san == 0 || self.first_quest_done())
            }
        };
        // re807: Boy and the Beast and Wrath of the Griffon follow Claws;
        // re814: Perils of the Griffon follows Wrath.
        if !san_ok
            || (!self.completed(CLAWS_OF_THE_GRIFFON)
                && (self.status(BOY_AND_THE_BEAST) != Status::Available
                    || self.status(WRATH_OF_THE_GRIFFON) != Status::Available))
            || (!self.completed(WRATH_OF_THE_GRIFFON)
                && self.status(PERILS_OF_THE_GRIFFON) != Status::Available)
        {
            return Err("Invalid San d'Oria Crystal War quest state".into());
        }
        let valor = [BETTER_PART_OF_VALOR, FIRES_OF_DISCONTENT]
            .iter()
            .filter(|q| self.accepted(**q))
            .count();
        let valor_max = if self.accepted(FIRES_OF_DISCONTENT) {
            6
        } else {
            4
        };
        // re813: every bit of the byte is now a field (bits 5-7 Light in the
        // Darkness), so only the fields' own ranges are checked.
        if (self.light_progress() != 0 && !self.accepted(LIGHT_IN_THE_DARKNESS))
            || self.light_progress() > LIGHT_MAX
            || (self.status(LIGHT_IN_THE_DARKNESS) != Status::Available
                && !self.completed(FIRES_OF_DISCONTENT))
            || (self.fourth_progress() != 0 && !self.accepted(THE_FIGHTING_FOURTH))
            || valor > 1
            || (self.valor_progress() != 0 && valor == 0)
            || self.valor_progress() > valor_max
        {
            return Err("Invalid Bastok Crystal War quest state".into());
        }
        // re842: In a Haze of Glory follows Perils of the Griffon; the
        // story flags only where their quest stands.
        let haze = self.status(IN_A_HAZE_OF_GLORY);
        if (haze != Status::Available && !self.completed(PERILS_OF_THE_GRIFFON))
            || (haze != Status::Accepted
                && (self.haze_prog != 0
                    || self.haze_day != 0
                    || self.story & (SHELTER_KEY | HAZE_OPTION) != 0))
            || self.haze_prog > 3
            || self.story & !STORY != 0
            || (self.story & WARMACHINE != 0 && !self.accepted(PERILS_OF_THE_GRIFFON))
            || (self.story & (LIGHT_ENTERED | LIGHT_KEY_AGAIN) != 0
                && !self.accepted(LIGHT_IN_THE_DARKNESS))
            || (self.story & LIGHT_KEY_AGAIN != 0 && self.light_progress() != LIGHT_MAX)
        {
            return Err("Invalid Crystal War story state".into());
        }
        // re847: The Price of Valor follows In a Haze of Glory and Bonds That
        // Never Die follows it; their variables only where they stand.
        let price = self.status(THE_PRICE_OF_VALOR);
        let bonds = self.status(BONDS_THAT_NEVER_DIE);
        let [vp, bp, vk, vf, d0, d1] = self.valor;
        let price_keys = V_BISCUITS | V_FLASK | V_SYRUP;
        if vk & !V_KEYS != 0
            || vf & !V_FLAGS != 0
            || ((price != Status::Available
                || vp != 0
                || vk & (price_keys | V_ROLONT) != 0
                || vf & (V_MUST_ZONE | V_WAIT) != 0)
                && !self.completed(IN_A_HAZE_OF_GLORY))
            || vp > 6
            || (price == Status::Accepted && vp < 2)
            || (price == Status::Completed && (vp != 0 || vk & price_keys != 0))
            || (vf & (V_NM_CALLED | V_NM_DEFEATED) != 0 && (price != Status::Accepted || vp != 5))
            || (vf & V_WAIT == 0 && (d0, d1) != (0, 0))
            || (vf & (V_MUST_ZONE | V_WAIT) != 0 && price != Status::Available)
            || ((bonds != Status::Available
                || bp != 0
                || vk & (V_LETTER | V_IVY) != 0
                || vf & V_BONDS_OPTION != 0)
                && !self.completed(THE_PRICE_OF_VALOR))
            || bp > 5
            || (bonds != Status::Accepted && (bp != 0 || vk & V_IVY != 0))
            || (vf & V_BONDS_OPTION != 0 && bonds != Status::Completed)
        {
            return Err("Invalid WotG mission 15 quest state".into());
        }
        Ok(())
    }
    /// The CWQ1 record (all zero when unused). re806: bytes 44-45 hold the
    /// San d'Oria chain's variables, 46 the Bastok chain's, 47 key items
    /// 8-12 (all zero, as before, when those chains are untouched).
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        let mut out = [0; RECORD_SIZE];
        // re842: the record holds the recorded log ([`Log::recorded`]).
        let used = self.used();
        let r = self.recorded();
        if used {
            out[..4].copy_from_slice(MAGIC);
            out[4..8].copy_from_slice(&REVISION.to_le_bytes());
            out[8..24].copy_from_slice(&r.accepted.to_le_bytes());
            out[24..40].copy_from_slice(&r.completed.to_le_bytes());
            out[40] = r.allegiance;
            out[41] = r.keys as u8;
            out[42] = r.snake;
            out[43] = r.strikes;
            out[44..46].copy_from_slice(&r.san.to_le_bytes());
            out[46] = r.bastok;
            out[47] = (r.keys >> 8) as u8;
        }
        out
    }
    /// Decode a CWQ1 slot (all zero: unused).
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() != RECORD_SIZE {
            return Err("Wrong Crystal War record extent".into());
        }
        if bytes.iter().all(|b| *b == 0) {
            return Ok(Self::default());
        }
        if &bytes[..4] != MAGIC || bytes[4..8] != REVISION.to_le_bytes() {
            return Err("Invalid Crystal War record".into());
        }
        let log = Self {
            accepted: u128::from_le_bytes(bytes[8..24].try_into().unwrap()),
            completed: u128::from_le_bytes(bytes[24..40].try_into().unwrap()),
            allegiance: bytes[40],
            keys: u16::from_le_bytes([bytes[41], bytes[47]]),
            snake: bytes[42],
            strikes: bytes[43],
            san: u16::from_le_bytes([bytes[44], bytes[45]]),
            bastok: bytes[46],
            // re833: never in the record (`world_host::quest_answers`).
            answers: 0,
            // re842: nor these (`.coalition`, [`Log::extension`]).
            haze_prog: 0,
            haze_day: 0,
            story: 0,
            // re847: nor these (`.extras`, [`Log::valor_story`]).
            valor: [0; VALOR_SIZE],
            // re870: nor these (`.extras`' wings entry).
            later: 0,
            // re906: nor these (`.extras`' nation entry).
            nation: [0; NATION_SIZE],
        };
        if !log.used() {
            return Err("Noncanonical empty Crystal War record".into());
        }
        log.validate()?;
        Ok(log)
    }
}

/// The Windurst chain's actors.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Actor {
    /// Windurst Waters [S]: Snake on the Plains.
    MiahRiyuh,
    /// Windurst Waters [S]: The Tigress Stirs and The Tigress Strikes.
    DheaPrandoleh,
    /// Windurst Waters [S]: the Acolyte Hostel's lower door.
    AcolyteHostelDoor,
    /// West Sarutabaruta [S]: Sealed Entrance 1-3 (door bits 0-2).
    SealedEntrance(u8),
    /// West Sarutabaruta [S]: the ??? of the Small Starfruit.
    StarfruitMarker,
    /// Fort Karugo-Narugo [S]: Rotih Moalghett.
    RotihMoalghett,
    /// Fort Karugo-Narugo [S]: the ??? of the War Lynx.
    LynxMarker,
    /// Crawlers' Nest [S]: Kalsu-Kalasu.
    KalsuKalasu,
    /// re806, Garlaige Citadel [S]: Randecque (the Red Recommendation
    /// Letter).
    Randecque,
    /// Southern San d'Oria [S]: Steamed Rams.
    Mainchelite,
    /// East Ronfaure [S]: the ??? of the Charred Propeller (0), the Piece
    /// of Shattered Lumber (1) and the Oxidized Plate (2).
    RonfaureMarker(u8),
    /// Southern San d'Oria [S]: Gifts of the Griffon (and a plume trade).
    Louxiard,
    /// Southern San d'Oria [S]: Gifts and Claws of the Griffon.
    Rholont,
    /// Southern San d'Oria [S]: a plume trade (bit 0-6 = event 25-31).
    PlumeTrader(u8),
    /// Jugner Forest [S]: the ??? of Claws of the Griffon.
    JugnerMarker,
    /// re807, Southern San d'Oria [S]: Boy and the Beast.
    Raustigne,
    /// Southern San d'Oria [S]: the Military Scrip's payment.
    Wyatt,
    /// Vunkerl Inlet [S]: the ??? and the Leafy Patch of Boy and the Beast.
    VunkerlMarker,
    LeafyPatch,
    /// Jugner Forest [S]: the ??? of Wrath of the Griffon.
    WrathMarker,
    /// re814, Southern San d'Oria [S]: Perils of the Griffon.
    Daigraffeaux,
    /// The Eldieme Necropolis [S]: Turbulent Storm (the Blue
    /// Recommendation Letter).
    TurbulentStorm,
    /// Bastok Markets [S]: The Fighting Fourth.
    Adelbrecht,
    /// North Gustaberg [S]: The Fighting Fourth.
    Gebhardt,
    Roderich,
    Barricade,
    /// North Gustaberg [S]: the ??? of Better Part of Valor.
    GustabergMarker,
    /// Bastok Markets [S]: Better Part of Valor and Fires of Discontent.
    Engelhart,
    /// Vunkerl Inlet [S]: Better Part of Valor (the Gnole Claw trade).
    Leadavox,
    /// Bastok Markets [S]: Fires of Discontent.
    Pagdako,
    GentleTiger,
    /// Metalworks: Fires of Discontent.
    IronEater,
    /// Grauberg [S]: the ??? of Fires of Discontent.
    GraubergMarker,
    /// re813, Bastok Markets [S]: Light in the Darkness (the Mine Shaft
    /// Key).
    Blatherix,
    /// Pashhow Marshlands [S]: the Corroded Door (Light in the Darkness's
    /// instance entrance).
    CorrodedDoor,
    /// re842, Garlaige Citadel [S]: In a Haze of Glory's Diordinne and the
    /// Wooden Crates (the shelter, `gate_passages`' way into Ghoyu's
    /// Reverie).
    Diordinne,
    WoodenCrates,
    /// re847, Southern San d'Oria [S]: The Price of Valor's Tree Hollow and
    /// Well (Bonds That Never Die's Rongelouts N Distaud is the plume
    /// trader `PlumeTrader(0)`).
    TreeHollow,
    Well,
    /// re847: the Logging Points of East Ronfaure [S] (0) and Jugner Forest
    /// [S] (1).
    LoggingPoint(u8),
    /// re847, Jugner Forest [S]: the Felled Trees, Overgrown Mushrooms and
    /// Mossy Stump.
    FelledTrees,
    OvergrownMushrooms,
    MossyStump,
    /// re847, Vunkerl Inlet [S]: the Toppled Cressets (0, 1) and the
    /// Underbrush.
    ToppledCresset(u8),
    Underbrush,
    /// re847, Pashhow Marshlands [S]: the Shimmering Pondweed.
    ShimmeringPondweed,
    /// re870, Beaucedine Glacier [S]: Songbirds in a Snowstorm's markers;
    /// Xarcabard [S]: Blood of Heroes'.
    ColossalFootprint,
    CharredFirewood,
    CompressedSnow,
    RockyPerch,
    AnimalSpoor,
    WheelRut,
    ForbiddingPortal,
    /// re906, Bastok Markets [S]: Quelling the Storm's townsfolk.
    Paul,
    Biggorf,
    Wilhelmina,
    /// The Eldieme Necropolis [S]: Burden of Suspicion's Sarcophagus,
    /// Beneath the Mask's Red Axe.
    Sarcophagus,
    RedAxe,
    /// North Gustaberg [S]: Storm on the Horizon's Monument, Fire in the
    /// Hole's Stonehoused Adit and Solitary Ant.
    Monument,
    StonehousedAdit,
    SolitaryAnt,
    /// Vunkerl Inlet [S]: Quelling the Storm's and Honor Under Fire's ???,
    /// the Beastman Ensign.
    VunkerlQuestMarker,
    BeastmanEnsign,
    /// Beaucedine Glacier [S]: Beneath the Mask's Hoarfang.
    Hoarfang,
    /// Southern San d'Oria [S]: Knot Quite There's Door:House, Beans Ahoy's
    /// Thierride.
    HouseDoor,
    Thierride,
    /// Sauromugue Champaign [S]: Knot Quite There at the Bulwark Gate (a
    /// WotG marker, [`talk_actor`]).
    BulwarkGate,
}

/// An actor's row: its zone, owned entity id and name, and (for a marker
/// the engine places itself) its retail spot in the engine frame.
#[derive(Clone, Copy, Debug)]
pub struct Row {
    pub actor: Actor,
    pub zone: u16,
    pub id: u32,
    pub name: &'static str,
    /// `Some`: an undrawn marker the engine places at this spot
    /// (LandSandBoat's `npcs.yaml` position, `(x, -y, z)`); `None`: a
    /// resident placed by `lsb_npcs`.
    pub marker: Option<[f32; 3]>,
}

pub const WINDURST_WATERS_S: u16 = 94;
pub const WEST_SARUTABARUTA_S: u16 = 95;
pub const FORT_KARUGO_NARUGO_S: u16 = 96;
pub const CRAWLERS_NEST_S: u16 = 171;
/// re806.
pub const SOUTHERN_SAN_DORIA_S: u16 = 80;
pub const EAST_RONFAURE_S: u16 = 81;
pub const JUGNER_FOREST_S: u16 = 82;
pub const VUNKERL_INLET_S: u16 = 83;
pub const BASTOK_MARKETS_S: u16 = 87;
pub const NORTH_GUSTABERG_S: u16 = 88;
pub const GRAUBERG_S: u16 = 89;
pub const GARLAIGE_CITADEL_S: u16 = 164;
pub const ELDIEME_NECROPOLIS_S: u16 = 175;
pub const METALWORKS: u16 = 237;
/// re813.
pub const PASHHOW_MARSHLANDS_S: u16 = 90;

/// The Windurst chain's actors (owned entity ids; LandSandBoat's names and
/// spots).
pub const ROWS: [Row; 77] = [
    Row {
        actor: Actor::MiahRiyuh,
        zone: WINDURST_WATERS_S,
        id: 0x0105_e1fd,
        name: "Miah Riyuh",
        marker: None,
    },
    Row {
        actor: Actor::DheaPrandoleh,
        zone: WINDURST_WATERS_S,
        id: 0x0105_e1fe,
        name: "Dhea Prandoleh",
        marker: None,
    },
    Row {
        actor: Actor::AcolyteHostelDoor,
        zone: WINDURST_WATERS_S,
        id: 0x0105_e1d0,
        name: "Door:Acolyte Hostel",
        marker: Some([124.0, 3.0, 222.215]),
    },
    Row {
        actor: Actor::SealedEntrance(0),
        zone: WEST_SARUTABARUTA_S,
        id: 0x0105_f34b,
        name: "Sealed Entrance",
        marker: Some([-245.0, 18.1, 660.0]),
    },
    Row {
        actor: Actor::SealedEntrance(1),
        zone: WEST_SARUTABARUTA_S,
        id: 0x0105_f34c,
        name: "Sealed Entrance",
        marker: Some([263.6, 6.512, 40.0]),
    },
    Row {
        actor: Actor::SealedEntrance(2),
        zone: WEST_SARUTABARUTA_S,
        id: 0x0105_f34d,
        name: "Sealed Entrance",
        marker: Some([-340.0, -1.825, -364.825]),
    },
    Row {
        actor: Actor::StarfruitMarker,
        zone: WEST_SARUTABARUTA_S,
        id: 0x0105_f34e,
        name: "???",
        marker: Some([154.47, 40.157, 332.064]),
    },
    Row {
        actor: Actor::RotihMoalghett,
        zone: FORT_KARUGO_NARUGO_S,
        id: 0x0106_02cd,
        name: "Rotih Moalghett",
        marker: None,
    },
    Row {
        actor: Actor::LynxMarker,
        zone: FORT_KARUGO_NARUGO_S,
        id: 0x0106_02cc,
        name: "???",
        marker: Some([207.748, 30.19, 54.052]),
    },
    Row {
        actor: Actor::KalsuKalasu,
        zone: CRAWLERS_NEST_S,
        id: 0x010a_b1f3,
        name: "Kalsu-Kalasu",
        marker: None,
    },
    // re806: the San d'Oria and Bastok chains.
    Row {
        actor: Actor::Randecque,
        zone: GARLAIGE_CITADEL_S,
        id: 0x010a_4212,
        name: "Randecque",
        marker: None,
    },
    Row {
        actor: Actor::Mainchelite,
        zone: SOUTHERN_SAN_DORIA_S,
        id: 0x0105_01e6,
        name: "Mainchelite",
        marker: None,
    },
    Row {
        actor: Actor::RonfaureMarker(0),
        zone: EAST_RONFAURE_S,
        id: 0x0105_131e,
        name: "???",
        marker: Some([312.821, 30.495, -67.15]),
    },
    Row {
        actor: Actor::RonfaureMarker(1),
        zone: EAST_RONFAURE_S,
        id: 0x0105_131f,
        name: "???",
        marker: Some([541.425, 49.83, 178.563]),
    },
    Row {
        actor: Actor::RonfaureMarker(2),
        zone: EAST_RONFAURE_S,
        id: 0x0105_1320,
        name: "???",
        marker: Some([380.015, 26.5, -22.525]),
    },
    Row {
        actor: Actor::Louxiard,
        zone: SOUTHERN_SAN_DORIA_S,
        id: 0x0105_01fb,
        name: "Louxiard",
        marker: None,
    },
    Row {
        actor: Actor::Rholont,
        zone: SOUTHERN_SAN_DORIA_S,
        id: 0x0105_0206,
        name: "Rholont",
        // re806: the resident table does not place him; he stands at his
        // retail spot. re828: drawn with his LandSandBoat look's owned
        // model 2260 (`lsb_npcs::RHOLONT_LOOK`).
        marker: Some([-168.543, 2.0, 55.484]),
    },
    Row {
        actor: Actor::PlumeTrader(0),
        zone: SOUTHERN_SAN_DORIA_S,
        id: 0x0105_01ec,
        name: "Rongelouts N Distaud",
        marker: None,
    },
    Row {
        actor: Actor::PlumeTrader(2),
        zone: SOUTHERN_SAN_DORIA_S,
        id: 0x0105_01f4,
        name: "Sabiliont",
        marker: None,
    },
    Row {
        actor: Actor::PlumeTrader(3),
        zone: SOUTHERN_SAN_DORIA_S,
        id: 0x0105_01ff,
        name: "Machionage",
        marker: None,
    },
    Row {
        actor: Actor::PlumeTrader(4),
        zone: SOUTHERN_SAN_DORIA_S,
        id: 0x0105_0200,
        name: "Loillie",
        marker: None,
    },
    Row {
        actor: Actor::PlumeTrader(5),
        zone: SOUTHERN_SAN_DORIA_S,
        id: 0x0105_0202,
        name: "Elnonde",
        marker: None,
    },
    Row {
        actor: Actor::PlumeTrader(6),
        zone: SOUTHERN_SAN_DORIA_S,
        id: 0x0105_0203,
        name: "Illeuse",
        marker: None,
    },
    Row {
        actor: Actor::JugnerMarker,
        zone: JUGNER_FOREST_S,
        id: 0x0105_2334,
        name: "???",
        marker: Some([68.011, 0.677, 323.781]),
    },
    // re807: Boy and the Beast and Wrath of the Griffon (owned ids: one
    // below LandSandBoat's, by the zones' entity-name tables).
    Row {
        actor: Actor::Raustigne,
        zone: SOUTHERN_SAN_DORIA_S,
        id: 0x0105_01ee,
        name: "Raustigne",
        marker: None,
    },
    Row {
        actor: Actor::Wyatt,
        zone: SOUTHERN_SAN_DORIA_S,
        id: 0x0105_01e5,
        name: "Wyatt",
        // His LandSandBoat look (race 0) is not drawable, so the resident
        // table does not place him; he stands undrawn at his retail spot.
        marker: Some([124.017, 0.0, 84.169]),
    },
    Row {
        actor: Actor::VunkerlMarker,
        zone: VUNKERL_INLET_S,
        id: 0x0105_3322,
        name: "???",
        marker: Some([-26.275, 32.004, 366.937]),
    },
    Row {
        actor: Actor::LeafyPatch,
        zone: VUNKERL_INLET_S,
        id: 0x0105_3323,
        name: "Leafy Patch",
        marker: Some([-427.064, 31.019, 581.825]),
    },
    Row {
        actor: Actor::WrathMarker,
        zone: JUGNER_FOREST_S,
        id: 0x0105_2351,
        name: "???",
        marker: Some([-6.1, -0.23, -294.975]),
    },
    // re814: Perils of the Griffon (a resident; the owned id one below
    // LandSandBoat's, by the zone's entity-name table).
    Row {
        actor: Actor::Daigraffeaux,
        zone: SOUTHERN_SAN_DORIA_S,
        id: 0x0105_0201,
        name: "Daigraffeaux",
        marker: None,
    },
    Row {
        actor: Actor::TurbulentStorm,
        zone: ELDIEME_NECROPOLIS_S,
        id: 0x010a_f2c4,
        name: "Turbulent Storm",
        marker: None,
    },
    Row {
        actor: Actor::Adelbrecht,
        zone: BASTOK_MARKETS_S,
        id: 0x0105_71ce,
        name: "Adelbrecht",
        marker: None,
    },
    Row {
        actor: Actor::Gebhardt,
        zone: NORTH_GUSTABERG_S,
        id: 0x0105_8328,
        name: "Gebhardt",
        marker: None,
    },
    Row {
        actor: Actor::Roderich,
        zone: NORTH_GUSTABERG_S,
        id: 0x0105_8329,
        name: "Roderich",
        marker: None,
    },
    Row {
        actor: Actor::Barricade,
        zone: NORTH_GUSTABERG_S,
        id: 0x0105_8326,
        name: "Barricade",
        marker: Some([-514.96, -37.979, 583.287]),
    },
    Row {
        actor: Actor::GustabergMarker,
        zone: NORTH_GUSTABERG_S,
        id: 0x0105_8339,
        name: "???",
        marker: Some([-228.73, -43.197, 425.983]),
    },
    Row {
        actor: Actor::Engelhart,
        zone: BASTOK_MARKETS_S,
        id: 0x0105_71d0,
        name: "Engelhart",
        marker: None,
    },
    Row {
        actor: Actor::Leadavox,
        zone: VUNKERL_INLET_S,
        id: 0x0105_3302,
        name: "Leadavox",
        marker: None,
    },
    Row {
        actor: Actor::Pagdako,
        zone: BASTOK_MARKETS_S,
        id: 0x0105_71d3,
        name: "Pagdako",
        marker: None,
    },
    Row {
        actor: Actor::GentleTiger,
        zone: BASTOK_MARKETS_S,
        id: 0x0105_71d6,
        name: "Gentle Tiger",
        marker: None,
    },
    Row {
        actor: Actor::IronEater,
        zone: METALWORKS,
        id: 0x010e_d030,
        name: "Iron Eater",
        marker: None,
    },
    Row {
        actor: Actor::GraubergMarker,
        zone: GRAUBERG_S,
        id: 0x0105_92fb,
        name: "???",
        marker: Some([259.793, -33.192, 515.257]),
    },
    // re813: Light in the Darkness.
    Row {
        actor: Actor::Blatherix,
        zone: BASTOK_MARKETS_S,
        id: 0x0105_723d,
        name: "Blatherix",
        marker: None,
    },
    Row {
        actor: Actor::CorrodedDoor,
        zone: PASHHOW_MARSHLANDS_S,
        id: 0x0105_a2ec,
        name: "Corroded Door",
        // ENGINE-AUTHORED from the owned collision: LandSandBoat's spot
        // (-385.602, 21.970, 456.359) sits in the door's wall, 2 m above
        // the floor below it; the marker stands on the approach floor in
        // front of it (-21.48 at z 454.6), 1.8 m south.
        marker: Some([-385.602, -21.5, 454.6]),
    },
    // re842: In a Haze of Glory (the owned ids one below LandSandBoat's,
    // by the zone's entity-name table; Diordinne a resident, the crates
    // placed by `gate_passages`).
    Row {
        actor: Actor::Diordinne,
        zone: GARLAIGE_CITADEL_S,
        id: 0x010a_4219,
        name: "Diordinne",
        marker: None,
    },
    Row {
        actor: Actor::WoodenCrates,
        zone: GARLAIGE_CITADEL_S,
        id: 0x010a_4259,
        name: "Wooden Crates",
        marker: None,
    },
    // re847: The Price of Valor and Bonds That Never Die (the owned ids one
    // below LandSandBoat's, by each zone's entity-name table; the markers at
    // LandSandBoat's `npcs.yaml` spots; Rongelouts N Distaud a resident).
    Row {
        actor: Actor::TreeHollow,
        zone: SOUTHERN_SAN_DORIA_S,
        id: 0x0105_021c,
        name: "Tree Hollow",
        marker: Some([-167.040, 4.332, 55.652]),
    },
    Row {
        actor: Actor::Well,
        zone: SOUTHERN_SAN_DORIA_S,
        id: 0x0105_021d,
        name: "Well",
        marker: Some([-153.176, 4.789, 57.370]),
    },
    Row {
        actor: Actor::LoggingPoint(0),
        zone: EAST_RONFAURE_S,
        id: 0x0105_1316,
        name: "Logging Point",
        marker: Some([443.466, 20.400, -182.392]),
    },
    Row {
        actor: Actor::LoggingPoint(1),
        zone: JUGNER_FOREST_S,
        id: 0x0105_232e,
        name: "Logging Point",
        marker: Some([-354.290, 1.097, 250.329]),
    },
    Row {
        actor: Actor::FelledTrees,
        zone: JUGNER_FOREST_S,
        id: 0x0105_2373,
        name: "Felled Trees",
        marker: Some([-263.844, -5.713, 151.392]),
    },
    Row {
        actor: Actor::OvergrownMushrooms,
        zone: JUGNER_FOREST_S,
        id: 0x0105_2374,
        name: "Overgrown Mushrooms",
        marker: Some([-362.932, -4.908, -332.018]),
    },
    Row {
        actor: Actor::MossyStump,
        zone: JUGNER_FOREST_S,
        id: 0x0105_23b0,
        name: "Mossy Stump",
        marker: Some([-289.636, 0.147, 86.352]),
    },
    Row {
        actor: Actor::ToppledCresset(0),
        zone: VUNKERL_INLET_S,
        id: 0x0105_3335,
        name: "Toppled Cresset",
        marker: Some([138.877, 31.939, 107.459]),
    },
    Row {
        actor: Actor::ToppledCresset(1),
        zone: VUNKERL_INLET_S,
        id: 0x0105_3336,
        name: "Toppled Cresset",
        marker: Some([-392.886, 32.396, -45.692]),
    },
    Row {
        actor: Actor::Underbrush,
        zone: VUNKERL_INLET_S,
        id: 0x0105_3337,
        name: "Underbrush",
        marker: Some([-331.661, 39.570, -696.664]),
    },
    Row {
        actor: Actor::ShimmeringPondweed,
        zone: PASHHOW_MARSHLANDS_S,
        id: 0x0105_a308,
        name: "Shimmering Pondweed",
        marker: Some([-198.355, -24.999, 407.678]),
    },
    // re870: LandSandBoat's npcs.yaml spots (the owned rows one below its
    // ids).
    Row {
        actor: Actor::CompressedSnow,
        zone: BEAUCEDINE_GLACIER_S,
        id: 0x0108_8347,
        name: "Compressed Snow",
        marker: Some([46.437, 0.762, -370.178]),
    },
    Row {
        actor: Actor::ColossalFootprint,
        zone: BEAUCEDINE_GLACIER_S,
        id: 0x0108_8348,
        name: "Colossal Footprint",
        marker: Some([82.144, 19.038, 139.249]),
    },
    Row {
        actor: Actor::CharredFirewood,
        zone: BEAUCEDINE_GLACIER_S,
        id: 0x0108_8349,
        name: "Charred Firewood",
        marker: Some([83.296, 58.472, 175.200]),
    },
    Row {
        actor: Actor::RockyPerch,
        zone: BEAUCEDINE_GLACIER_S,
        id: 0x0108_834a,
        name: "Rocky Perch",
        marker: Some([-106.321, -0.282, -365.035]),
    },
    Row {
        actor: Actor::ForbiddingPortal,
        zone: XARCABARD_S,
        id: 0x0108_928c,
        name: "Forbidding Portal",
        marker: Some([320.0, 10.835, 158.699]),
    },
    Row {
        actor: Actor::AnimalSpoor,
        zone: XARCABARD_S,
        id: 0x0108_92dd,
        name: "Animal Spoor",
        marker: Some([543.954, 0.522, -290.313]),
    },
    Row {
        actor: Actor::WheelRut,
        zone: XARCABARD_S,
        id: 0x0108_92de,
        name: "Wheel Rut",
        marker: Some([345.162, 0.743, -309.162]),
    },
    // re906: the owned rows (each zone's own name table; LandSandBoat's
    // ids are one above them, seven in The Eldieme Necropolis [S]) and
    // LandSandBoat's npcs.yaml spots. Paul, Biggorf, Wilhelmina, Thierride
    // and the Door:House are residents; the others are not in the resident
    // table and stand as undrawn markers (ENGINE).
    Row {
        actor: Actor::Paul,
        zone: BASTOK_MARKETS_S,
        id: 0x0105_71e5,
        name: "Paul",
        marker: None,
    },
    Row {
        actor: Actor::Biggorf,
        zone: BASTOK_MARKETS_S,
        id: 0x0105_71d5,
        name: "Biggorf",
        marker: None,
    },
    Row {
        actor: Actor::Wilhelmina,
        zone: BASTOK_MARKETS_S,
        id: 0x0105_71dd,
        name: "Wilhelmina",
        marker: None,
    },
    Row {
        actor: Actor::Sarcophagus,
        zone: ELDIEME_NECROPOLIS_S,
        id: 0x010a_f2e2,
        name: "Sarcophagus",
        marker: Some([346.867, 32.407, -125.985]),
    },
    Row {
        actor: Actor::RedAxe,
        zone: ELDIEME_NECROPOLIS_S,
        id: 0x010a_f2bc,
        name: "Red Axe",
        marker: Some([304.628, 27.5, 13.955]),
    },
    Row {
        actor: Actor::Monument,
        zone: NORTH_GUSTABERG_S,
        id: 0x0105_8372,
        name: "Monument",
        marker: Some([299.929, 62.8, 497.289]),
    },
    Row {
        actor: Actor::StonehousedAdit,
        zone: NORTH_GUSTABERG_S,
        id: 0x0105_83aa,
        name: "Stonehoused Adit",
        // ENGINE-AUTHORED from the owned collision (as the Corroded
        // Door's): LandSandBoat's spot (-434.655, 36.708, 279.983) is in
        // the rock 4.3 m below the approach floor (-32.38 at z 281.05, the
        // re906 walk); the marker stands on that floor, 1.4 m north.
        marker: Some([-434.655, -32.4, 281.4]),
    },
    Row {
        actor: Actor::SolitaryAnt,
        zone: NORTH_GUSTABERG_S,
        id: 0x0105_8335,
        name: "Solitary Ant",
        marker: Some([375.032, -0.865, 151.645]),
    },
    Row {
        actor: Actor::VunkerlQuestMarker,
        zone: VUNKERL_INLET_S,
        id: 0x0105_333a,
        name: "???",
        marker: Some([-356.528, 32.084, 286.333]),
    },
    Row {
        actor: Actor::BeastmanEnsign,
        zone: VUNKERL_INLET_S,
        id: 0x0105_3301,
        name: "Beastman Ensign",
        marker: Some([241.0, 31.995, 242.999]),
    },
    Row {
        actor: Actor::Hoarfang,
        zone: BEAUCEDINE_GLACIER_S,
        id: 0x0108_82db,
        name: "Hoarfang",
        marker: Some([-263.577, 39.622, -329.347]),
    },
    Row {
        actor: Actor::HouseDoor,
        zone: SOUTHERN_SAN_DORIA_S,
        id: 0x0105_0259,
        name: "Door:House",
        marker: None,
    },
    Row {
        actor: Actor::Thierride,
        zone: SOUTHERN_SAN_DORIA_S,
        id: 0x0105_01ab,
        name: "Thierride",
        marker: None,
    },
];

/// re906: the actor `id` stands for in `zone` when spoken to: a row's, or
/// an actor another module places (the Bulwark Gate, a WotG marker; Knot
/// Quite There answers there only when no mission step does).
pub fn talk_actor(zone: u16, id: u32) -> Option<Actor> {
    actor(zone, id)
        .or(((zone, id) == (SAUROMUGUE_CHAMPAIGN_S, BULWARK_GATE)).then_some(Actor::BulwarkGate))
}

/// The actor `id` stands for in `zone`.
pub fn actor(zone: u16, id: u32) -> Option<Actor> {
    ROWS.iter()
        .find(|r| r.zone == zone && r.id == id)
        .map(|r| r.actor)
}

/// The markers the engine places in `zone` (undrawn, at their retail
/// spots).
pub fn markers(zone: u16) -> impl Iterator<Item = (&'static Row, Vec3)> {
    ROWS.iter()
        .filter(move |r| r.zone == zone)
        .filter_map(|r| Some((r, Vec3::from(r.marker?))))
}

/// A marker's page when no quest step answers.
pub fn idle_page(actor: Actor) -> &'static str {
    match actor {
        Actor::SealedEntrance(_) => DOOR_SEALED_SHUT,
        Actor::AcolyteHostelDoor => "The door is firmly shut.",
        // re905: LandSandBoat's Xarcabard [S] `DefaultActions.lua`:
        // `NO_RESPONSE` for the portal.
        Actor::ForbiddingPortal => crate::xarcabard_s::NO_RESPONSE,
        _ => NOTHING,
    }
}

/// What an actor does when the character speaks to it or examines it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Answer {
    /// The owned event to play in the actor's zone, with its parameters
    /// (`None`: all zero).
    pub event: Option<(u16, Option<[i32; 8]>)>,
    /// The page the engine shows.
    pub page: String,
    /// A quest just completed.
    pub completed: Option<u8>,
    /// re806: the item the character hands over (a trade), and the item
    /// and gil the step gives.
    pub take: Option<(Item, u16)>,
    pub give: Option<(Item, u16)>,
    pub gil: u32,
    /// re813: the gil the character hands over (a gil trade).
    pub cost: u32,
    /// re906: the crafting-satchel items handed over (LandSandBoat ids,
    /// counts) and the satchel item given.
    pub take_satchel: Vec<(u16, u16)>,
    pub give_satchel: Option<(u16, u16)>,
    /// re906: an event the server starts as this one ends (LandSandBoat's
    /// `player:startEvent` in `onEventFinish`: Fire in the Hole's 60, then
    /// 77).
    pub follow: Option<(u16, Option<[i32; 8]>)>,
    /// re828: how the event's answer settles the step ([`offer`]); `None`
    /// when the server reads no answer.
    pub offer: Option<Offer>,
    /// re847: the step leads through a gate passage (its Waypoint
    /// destination index, `gate_passages`).
    pub passage: Option<u8>,
}

/// re828: an offer event's answer (`crate::event_answer`): the log the
/// step applied stands for `keeps`; an exact option of `options` leaves
/// its own log, any other answer `otherwise`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offer {
    pub keeps: crate::event_answer::Keeps,
    pub options: Vec<(i32, Log)>,
    pub otherwise: Log,
    pub page: String,
}

impl Offer {
    /// The log `option` leaves, or `None` when the applied one stands.
    pub fn settle(&self, option: i32) -> Option<Log> {
        if self.keeps.holds(option) {
            return None;
        }
        Some(
            self.options
                .iter()
                .find(|(o, _)| *o == option)
                .map_or(self.otherwise, |(_, log)| *log),
        )
    }
}

fn event(id: u16, page: impl Into<String>) -> Answer {
    Answer {
        event: Some((id, None)),
        page: page.into(),
        completed: None,
        take: None,
        give: None,
        gil: 0,
        cost: 0,
        take_satchel: Vec::new(),
        give_satchel: None,
        follow: None,
        offer: None,
        passage: None,
    }
}
fn event_with(id: u16, params: [i32; 8], page: impl Into<String>) -> Answer {
    Answer {
        event: Some((id, Some(params))),
        ..event(id, page)
    }
}
fn page(text: impl Into<String>) -> Answer {
    Answer {
        event: None,
        ..event(0, text)
    }
}
fn completes(mut a: Answer, id: u8) -> Answer {
    a.completed = Some(id);
    a
}

/// re806: what a step reads besides the log: the items carried and the
/// Vana'diel day.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Held {
    pub plumes: u16,
    pub gnole_claws: u16,
    pub day: u32,
    /// re807: Fingerfilcher Dradzad stands in the live population
    /// (LandSandBoat's `isSpawned`).
    pub dradzad_present: bool,
    /// re807: and Cobraclaw Buchzvotch.
    pub cobraclaw_present: bool,
    /// re807: WotG mission 2, "Back to the Beginning", is complete (Boy and
    /// the Beast's mission requirement).
    pub mission_two_done: bool,
    /// re807: the Vana'diel hour (0-23; the Leafy Patch's parameter).
    pub hour: u8,
    /// re813: the gil carried (Blatherix's gil trade).
    pub gil: u32,
    /// re814: WotG mission 7, "Purple, the New Black", is complete (Perils
    /// of the Griffon's mission requirement).
    pub mission_seven_done: bool,
    /// re847: Madthrasher Zradbodd stands in the live population.
    pub madthrasher_present: bool,
    /// re870: WotG mission 25 is complete (Songbirds in a Snowstorm's
    /// mission requirement); a Goliath Worm and a Flint Stone are carried;
    /// the Orcish Bloodletter stands in the live population.
    pub mission_twenty_five_done: bool,
    pub goliath_worm: bool,
    pub flint_stone: bool,
    pub bloodletter_present: bool,
    /// re906: what the nation entry's quests read.
    pub nation: NationHeld,
}

use crate::inventory::Item;
fn obtained(key: Key) -> String {
    format!("Obtained key item: {}.", key.label())
}

/// The page of an examined ??? with nothing to give.
pub const NOTHING: &str = "There is nothing out of the ordinary here.";
/// A Sealed Entrance's own text (LandSandBoat's `DOOR_OFFSET` messages).
const DOOR_SEALED_SHUT: &str = "The door is sealed shut...";

/// Speaking to (or examining) `actor`: the quest step it serves for this
/// log, the log updated. `None`: the actor does what it does without the
/// quests (a resident's own talk).
pub fn talk(actor: Actor, log: &mut Log) -> Option<Answer> {
    talk_with(actor, log, Held::default())
}

/// [`talk`] with the items carried and the day (re806: the San d'Oria and
/// Bastok chains read them). re828: an offer step's answer carries its
/// [`Offer`]; the log holds the outcome of the answer that takes it.
pub fn talk_with(actor: Actor, log: &mut Log, held: Held) -> Option<Answer> {
    // re906: the Bastok route, Knot Quite There and Beans Ahoy first.
    if let Some(a) = nation(actor, log, held) {
        return Some(a);
    }
    // re870: WotG mission 26's gate quests answer first.
    if let Some(a) = heroes(actor, log, held) {
        return Some(a);
    }
    // re847: WotG mission 15's San d'Oria gate quests answer first.
    if let Some(a) = valor(actor, log, held) {
        return Some(a);
    }
    talk_chain(actor, log, held)
}

fn talk_chain(actor: Actor, log: &mut Log, held: Held) -> Option<Answer> {
    let before = *log;
    let mut answer = steps(actor, log, held)?;
    if let Some((event, _)) = answer.event {
        answer.offer = offer(actor, event, before, *log);
    }
    Some(answer)
}

/// re828: the offers whose answer LandSandBoat's quest scripts read
/// (`onEventFinish` option; data read as a reference, checked on the owned
/// events: Mainchelite 7, Adelbrecht 139/140, Miah Riyuh 104/105):
/// `before` is the log before the talk, `after` the one it applied.
fn offer(actor: Actor, event: u16, before: Log, after: Log) -> Option<Offer> {
    use crate::event_answer::Keeps::{Is, IsNot};
    use Actor::*;
    let with = |f: &dyn Fn(&mut Log)| {
        let mut log = before;
        f(&mut log);
        log
    };
    let (keeps, options, otherwise, page) = match (actor, event) {
        // Snake on the Plains: 0 joins; 1 spends the letter without joining.
        (MiahRiyuh, 103) => (
            Is(0),
            vec![(
                1,
                with(&|l| {
                    l.snake |= SNAKE_LETTER;
                    l.take(Key::GreenRecommendationLetter);
                }),
            )],
            before,
            "You decline the offer. Miah Riyuh keeps your letter.",
        ),
        (MiahRiyuh, 105) => (Is(0), vec![], before, "You decline the offer."),
        // 1 gives up: the quest and the putty are taken back.
        (MiahRiyuh, 104) => (
            IsNot(1),
            vec![],
            with(&|l| {
                l.abandon(SNAKE_ON_THE_PLAINS);
                l.take(Key::ZonpaZippasAllPurposePutty);
            }),
            "You give up on Snake on the Plains.",
        ),
        // Steamed Rams: 0 enlists (the letter stays when declined). re833:
        // a first decline (7, 10) is kept (`Option` = 1), so 8 / 11 follow.
        (Mainchelite, 7 | 10) => (
            Is(0),
            vec![],
            with(&|l| l.answers |= RAMS_DECLINED),
            "You decline the offer.",
        ),
        (Mainchelite, 8 | 11) => (Is(0), vec![], before, "You decline the offer."),
        // re833: the three letters' events: 0 takes the letter (Randecque's
        // also clears `Option`; Kalsu-Kalasu's script and Turbulent Storm's
        // `onEventFinish` read the same option).
        (Randecque | KalsuKalasu, 1) | (TurbulentStorm, 7) => {
            (Is(0), vec![], before, "You leave the letter.")
        }
        // 1 gives up (13 hands the letter back).
        (Mainchelite, 13 | 14) => (
            IsNot(1),
            vec![],
            with(&|l| {
                l.abandon(STEAMED_RAMS);
                if event == 13 {
                    l.grant(Key::RedRecommendationLetter);
                }
            }),
            "You give up on Steamed Rams.",
        ),
        // The Fighting Fourth: 1 enlists, letter or not (the rations).
        (Adelbrecht, 139) if after.accepted(THE_FIGHTING_FOURTH) => {
            (Is(1), vec![], before, "You decline the offer.")
        }
        (Adelbrecht, 139) => (
            IsNot(1),
            vec![],
            with(&|l| {
                l.take(Key::BlueRecommendationLetter);
                l.grant(Key::BattleRations);
                l.begin(THE_FIGHTING_FOURTH);
            }),
            "Quest accepted: The Fighting Fourth. Obtained key item: Battle Rations.",
        ),
        // 1 quits: the letter comes back (140 takes the rations).
        (Adelbrecht, 140..=142) => (
            IsNot(1),
            vec![],
            with(&|l| {
                if event == 140 {
                    l.take(Key::BattleRations);
                }
                l.grant(Key::BlueRecommendationLetter);
                l.abandon(THE_FIGHTING_FOURTH);
            }),
            "You give up on The Fighting Fourth.",
        ),
        // Boy and the Beast: 1 is the right herb, 0 a wrong one; 2 is "Do
        // not gather." (the owned event's own answer; LandSandBoat hands
        // the herb over for any answer).
        (LeafyPatch, 107) => (
            Is(1),
            vec![(2, before)],
            with(&|l| {
                l.grant(Key::VunkerlHerb);
            }),
            "Obtained key item: Vunkerl Herb.",
        ),
        _ => return None,
    };
    Some(Offer {
        keeps,
        options,
        otherwise,
        page: page.into(),
    })
}

fn steps(actor: Actor, log: &mut Log, held: Held) -> Option<Answer> {
    use Actor::*;
    Some(match actor {
        KalsuKalasu => {
            if log.allegiance() > 0 {
                event(3, "Kalsu-Kalasu has nothing more for you.")
            } else if log.has(Key::GreenRecommendationLetter) {
                event(2, "Take the letter to Miah Riyuh in Windurst Waters.")
            } else {
                log.grant(Key::GreenRecommendationLetter);
                event(1, obtained(Key::GreenRecommendationLetter))
            }
        }
        MiahRiyuh => match log.status(SNAKE_ON_THE_PLAINS) {
            _ if log.other_nation_accepted() => event(122, "Miah Riyuh will not take you on."),
            Status::Available => {
                if log.take(Key::GreenRecommendationLetter) {
                    log.begin(SNAKE_ON_THE_PLAINS);
                    log.snake |= SNAKE_LETTER;
                    log.grant(Key::ZonpaZippasAllPurposePutty);
                    event(
                        103,
                        format!(
                            "Quest accepted: Snake on the Plains. {}",
                            obtained(Key::ZonpaZippasAllPurposePutty)
                        ),
                    )
                } else if log.snake & SNAKE_LETTER != 0 || log.allegiance() > 0 {
                    log.begin(SNAKE_ON_THE_PLAINS);
                    log.grant(Key::ZonpaZippasAllPurposePutty);
                    event(
                        105,
                        format!(
                            "Quest accepted: Snake on the Plains. {}",
                            obtained(Key::ZonpaZippasAllPurposePutty)
                        ),
                    )
                } else {
                    event(121, "Miah Riyuh asks for a letter of recommendation.")
                }
            }
            Status::Accepted => {
                if log.sealed_doors() == SNAKE_DOORS {
                    let fresh = log.allegiance() == 0;
                    log.complete(SNAKE_ON_THE_PLAINS);
                    let mut text = String::from("Quest complete: Snake on the Plains.");
                    if fresh {
                        log.grant(Key::BronzeRibbonOfService);
                        text.push(' ');
                        text.push_str(&obtained(Key::BronzeRibbonOfService));
                    }
                    log.allegiance = ALLEGIANCE_WINDURST;
                    text.push_str(" You are now a member of the Cobra Unit!");
                    let mut a = event(106, text);
                    a.completed = Some(SNAKE_ON_THE_PLAINS);
                    a
                } else if log.has(Key::ZonpaZippasAllPurposePutty) {
                    let used = i32::from(log.sealed_doors().count_ones() as u8);
                    event_with(
                        104,
                        [0, 0, 0, 0, 0, 0, 0, used],
                        "Seal the three entrances in West Sarutabaruta with the putty.",
                    )
                } else {
                    event(121, "Miah Riyuh has nothing for you.")
                }
            }
            Status::Completed => {
                if log.allegiance() == ALLEGIANCE_WINDURST {
                    event(107, "Miah Riyuh greets a member of the Cobra Unit.")
                } else {
                    event(121, "Miah Riyuh has nothing for you.")
                }
            }
        },
        SealedEntrance(bit) => {
            let bit = bit.min(2);
            match log.status(SNAKE_ON_THE_PLAINS) {
                Status::Accepted if log.has(Key::ZonpaZippasAllPurposePutty) => {
                    if log.snake & (1 << bit) != 0 {
                        page("This entrance is already sealed with Zonpa-Zippa's putty.")
                    } else {
                        log.snake |= 1 << bit;
                        if log.sealed_doors() == SNAKE_DOORS {
                            log.take(Key::ZonpaZippasAllPurposePutty);
                            page("You seal the entrance with Zonpa-Zippa's putty. You have used up the putty.")
                        } else {
                            page("You seal the entrance with Zonpa-Zippa's putty.")
                        }
                    }
                }
                Status::Completed => {
                    page("This entrance is already sealed with Zonpa-Zippa's putty.")
                }
                _ => page(DOOR_SEALED_SHUT),
            }
        }
        DheaPrandoleh => match (
            log.status(THE_TIGRESS_STIRS),
            log.status(THE_TIGRESS_STRIKES),
        ) {
            (Status::Available, _) if log.first_quest_done() => {
                log.begin(THE_TIGRESS_STIRS);
                event(128, "Quest accepted: The Tigress Stirs.")
            }
            (Status::Accepted, _) => event(131, "Find the starfruit in West Sarutabaruta."),
            (Status::Completed, Status::Available) => {
                log.begin(THE_TIGRESS_STRIKES);
                event(133, "Quest accepted: The Tigress Strikes.")
            }
            (Status::Completed, Status::Accepted) => {
                if log.strikes_progress() == 3 {
                    log.complete(THE_TIGRESS_STRIKES);
                    let mut a = event(134, "Quest complete: The Tigress Strikes.");
                    a.completed = Some(THE_TIGRESS_STRIKES);
                    a
                } else {
                    event(135, "Find Rotih Moalghett in Fort Karugo-Narugo.")
                }
            }
            _ => return None,
        },
        AcolyteHostelDoor => {
            if log.accepted(THE_TIGRESS_STIRS) && log.has(Key::SmallStarfruit) {
                log.complete(THE_TIGRESS_STIRS);
                log.take(Key::SmallStarfruit);
                let mut a = event(129, "Quest complete: The Tigress Stirs.");
                a.completed = Some(THE_TIGRESS_STIRS);
                a
            } else {
                return None;
            }
        }
        StarfruitMarker => {
            if log.accepted(THE_TIGRESS_STIRS) && log.grant(Key::SmallStarfruit) {
                page(obtained(Key::SmallStarfruit))
            } else {
                page(NOTHING)
            }
        }
        RotihMoalghett => {
            if !log.accepted(THE_TIGRESS_STRIKES) {
                return None;
            }
            if log.strikes_progress() == 0 {
                log.set_strikes_progress(1);
                event(101, "Rotih Moalghett tells you of the ??? to the east.")
            } else {
                event(104, "Rotih Moalghett waits for news.")
            }
        }
        LynxMarker => {
            if !log.accepted(THE_TIGRESS_STRIKES) {
                return Some(page(NOTHING));
            }
            match log.strikes_progress() {
                1 => {
                    log.set_strikes_progress(2);
                    event(102, "Something has passed this way...")
                }
                _ if log.lynx_killed() => {
                    log.set_strikes_progress(3);
                    log.strikes &= !(LYNX_CALLED | LYNX_KILLED);
                    event(103, "Report to Dhea Prandoleh in Windurst Waters.")
                }
                2 if log.strikes & LYNX_CALLED == 0 => {
                    log.strikes |= LYNX_CALLED;
                    page("A War Lynx leaps out!")
                }
                _ => page(NOTHING),
            }
        }
        Randecque | Mainchelite | RonfaureMarker(_) | Louxiard | Rholont | PlumeTrader(_)
        | JugnerMarker => return san_doria(actor, log, held),
        Raustigne | Wyatt | VunkerlMarker | LeafyPatch | WrathMarker | Daigraffeaux => {
            return griffon(actor, log, held)
        }
        TurbulentStorm | Adelbrecht | Gebhardt | Roderich | Barricade | GustabergMarker
        | Engelhart | Leadavox | Pagdako | GentleTiger | IronEater | GraubergMarker => {
            // re813: Light in the Darkness answers first at its actors.
            if let Some(a) = light(actor, log, held) {
                return Some(a);
            }
            return bastok(actor, log, held);
        }
        Blatherix | CorrodedDoor => return light(actor, log, held),
        Diordinne | WoodenCrates => return haze(actor, log, held),
        TreeHollow | Well | LoggingPoint(_) | FelledTrees | OvergrownMushrooms | MossyStump
        | ToppledCresset(_) | Underbrush | ShimmeringPondweed => return None,
        // re870: answered by `heroes` only.
        ColossalFootprint | CharredFirewood | CompressedSnow | RockyPerch | AnimalSpoor
        | WheelRut | ForbiddingPortal => return None,
        // re906: answered by `nation` only.
        Paul | Biggorf | Wilhelmina | Sarcophagus | RedAxe | Monument | StonehousedAdit
        | SolitaryAnt | VunkerlQuestMarker | BeastmanEnsign | Hoarfang | HouseDoor | Thierride
        | BulwarkGate => return None,
    })
}

/// re847: The Price of Valor and Bonds That Never Die (LandSandBoat's
/// `WOTG_SAN_7`, `WOTG_SAN_8`, read as references; every event in the owned
/// banks). The Price of Valor: Rholont 638 once In a Haze of Glory's wait
/// is spent (`Prog` 1), the Tree Hollow 640 and the Well 641 (Long-Life
/// Biscuits, Flask of Kingdom Water), East Ronfaure [S]'s Logging Point
/// (Ronfaure Maple Syrup: ENGINE-AUTHORED, the engine has no logging),
/// Rholont 642 with all three (Biscuit a la Rholont, `Prog` 2; 643
/// without, 645 after), Jugner Forest [S]'s Felled Trees 211 (the quest),
/// Vunkerl Inlet [S]'s Toppled Cressets 202, 203 and Underbrush 204 (`Prog`
/// 3-5), 205 calling Madthrasher Zradbodd and 206 once he is defeated
/// (`Prog` 6), Pashhow Marshlands [S]'s Shimmering Pondweed 105 (complete:
/// a Peiste Skin). Bonds That Never Die: Rholont 649 (the letter; 651
/// after), the Pondweed 107 (the quest, the letter handed over), Jugner
/// Forest [S]'s Overgrown Mushrooms 212 (a Hatchet), Logging Point (Length
/// of Jugner Ivy, ENGINE-AUTHORED), Mushrooms 213, Mossy Stump 214 (`Prog`
/// 2-3), the Mossy Stump into Everbloom Hollow (ENGINE-AUTHORED) and its
/// battle (`instance_battles`, `Prog` 4 and the way back), the arrival's
/// 215 (`Prog` 5), Rongelouts N Distaud's 650 (complete: a Behemoth Horn;
/// 654 after). `None`: not these quests' step.
fn valor(actor: Actor, log: &mut Log, held: Held) -> Option<Answer> {
    use Actor::*;
    if !log.completed(IN_A_HAZE_OF_GLORY) {
        return None;
    }
    let price = log.status(THE_PRICE_OF_VALOR);
    let bonds = log.status(BONDS_THAT_NEVER_DIE);
    let vp = log.valor[0];
    let bp = log.valor[1];
    let keys = log.valor[2];
    let key = |k: u8| keys & k != 0;
    Some(match (actor, price) {
        (Rholont, Status::Available) if !log.valor_wait_over(held.day) => {
            event(49, "The War Council will take place here on the morrow!")
        }
        (Rholont, Status::Available) => match vp {
            0 => {
                log.valor[0] = 1;
                log.valor[3] &= !V_WAIT;
                log.valor[4] = 0;
                log.valor[5] = 0;
                event(638, "Rholont asks for provisions for the men of the front.")
            }
            1 if key(V_BISCUITS) && key(V_FLASK) && key(V_SYRUP) => {
                log.valor[0] = 2;
                log.valor[2] = (keys & !(V_BISCUITS | V_FLASK | V_SYRUP)) | V_ROLONT;
                event(
                    642,
                    format!(
                        "You hand over the {LONG_LIFE_BISCUITS}, the {FLASK_OF_KINGDOM_WATER} and the {RONFAURE_MAPLE_SYRUP}. Obtained key item: {BISCUIT_A_LA_RHOLONT}."
                    ),
                )
            }
            1 => event(643, "Bring the biscuits, the water and the maple syrup."),
            _ => event(645, "Take the biscuits to the front in Jugner Forest."),
        },
        (TreeHollow, Status::Available) if vp == 1 && !key(V_BISCUITS) => {
            log.valor[2] |= V_BISCUITS;
            event(640, format!("Obtained key item: {LONG_LIFE_BISCUITS}."))
        }
        (Well, Status::Available) if vp == 1 && !key(V_FLASK) => {
            log.valor[2] |= V_FLASK;
            event(641, format!("Obtained key item: {FLASK_OF_KINGDOM_WATER}."))
        }
        (LoggingPoint(0), Status::Available) if vp == 1 && !key(V_SYRUP) => {
            log.valor[2] |= V_SYRUP;
            page(SYRUP_STAND_IN)
        }
        (FelledTrees, Status::Available) if vp == 2 => {
            log.begin(THE_PRICE_OF_VALOR);
            event(211, "Quest accepted: The Price of Valor.")
        }
        (ToppledCresset(0), Status::Accepted) if vp == 2 => {
            log.valor[0] = 3;
            event(202, "The fallen cresset still smoulders.")
        }
        (ToppledCresset(1), Status::Accepted) if vp == 3 => {
            log.valor[0] = 4;
            event(203, "Another cresset lies toppled.")
        }
        (Underbrush, Status::Accepted) if vp == 4 => {
            log.valor[0] = 5;
            event(204, "Something stirs in the underbrush.")
        }
        (Underbrush, Status::Accepted) if vp == 5 => {
            if log.valor[3] & V_NM_DEFEATED != 0 {
                log.valor[0] = 6;
                log.valor[3] &= !V_NM_DEFEATED;
                event(206, "Make for the Pashhow Marshlands.")
            } else if log.valor[3] & V_NM_CALLED != 0 || held.madthrasher_present {
                page("Now is not the time.")
            } else {
                log.valor[3] |= V_NM_CALLED;
                event(205, "Madthrasher Zradbodd bursts from the underbrush!")
            }
        }
        (ShimmeringPondweed, Status::Accepted) if vp == 6 => {
            log.complete(THE_PRICE_OF_VALOR);
            let mut a = completes(
                event(
                    105,
                    "Quest complete: The Price of Valor. Obtained: Peiste Skin.",
                ),
                THE_PRICE_OF_VALOR,
            );
            a.give = Some((Item::PeisteSkin, 1));
            a
        }
        (_, Status::Completed) => return bonds_step(actor, log, bonds, bp, key),
        _ => return None,
    })
}

/// re847: Bonds That Never Die's steps ([`valor`]).
fn bonds_step(
    actor: Actor,
    log: &mut Log,
    bonds: Status,
    bp: u8,
    key: impl Fn(u8) -> bool,
) -> Option<Answer> {
    use Actor::*;
    Some(match (actor, bonds) {
        (Rholont, Status::Available) if !key(V_LETTER) => {
            log.valor[2] |= V_LETTER;
            event(
                649,
                format!("Obtained key item: {LETTER_TO_COUNT_AURCHIAT}."),
            )
        }
        (Rholont, Status::Available | Status::Accepted) => {
            event(651, "Rholont awaits word of Count Aurchiat.")
        }
        (ShimmeringPondweed, Status::Available) if key(V_LETTER) => {
            log.begin(BONDS_THAT_NEVER_DIE);
            log.valor[2] &= !V_LETTER;
            event(
                107,
                format!(
                    "You hand over the {LETTER_TO_COUNT_AURCHIAT}. Quest accepted: Bonds That Never Die."
                ),
            )
        }
        (OvergrownMushrooms, Status::Accepted) if bp == 0 => {
            log.valor[1] = 1;
            let mut a = event(212, "Obtained: Hatchet.");
            a.give = Some((Item::Hatchet, 1));
            a
        }
        (LoggingPoint(1), Status::Accepted) if bp == 1 && !key(V_IVY) => {
            log.valor[2] |= V_IVY;
            page(IVY_STAND_IN)
        }
        (OvergrownMushrooms, Status::Accepted) if bp == 1 && key(V_IVY) => {
            log.valor[1] = 2;
            event(213, "The ivy binds the mushrooms back.")
        }
        (MossyStump, Status::Accepted) if bp == 2 => {
            log.valor[1] = 3;
            event(214, "The Mossy Stump hides a way below.")
        }
        // ENGINE-AUTHORED: the way into Everbloom Hollow.
        (MossyStump, Status::Accepted) if bp == 3 => {
            let mut a = page(MOSSY_STUMP_PASSAGE);
            a.passage = Some(crate::gate_passages::MOSSY_STUMP_INDEX);
            a
        }
        (PlumeTrader(0), Status::Accepted) if bp == 5 => {
            log.complete(BONDS_THAT_NEVER_DIE);
            log.valor[3] |= V_BONDS_OPTION;
            let mut a = completes(
                event(
                    650,
                    "Quest complete: Bonds That Never Die. Obtained: Behemoth Horn.",
                ),
                BONDS_THAT_NEVER_DIE,
            );
            a.give = Some((Item::BehemothHorn, 1));
            a
        }
        (PlumeTrader(0), Status::Completed) if log.valor[3] & V_BONDS_OPTION != 0 => {
            log.valor[3] &= !V_BONDS_OPTION;
            event(654, "Rongelouts N Distaud thanks you once more.")
        }
        _ => return None,
    })
}

/// re842: In a Haze of Glory at Garlaige Citadel [S] (LandSandBoat's
/// `WOTG_SAN_6`, read as a reference): Diordinne 31 (the quest and the
/// Number Eight Shelter Key) once Perils of the Griffon is complete; with
/// the key 37 once (`Option`); without it 34 (the spare key's `Timer`, the
/// next day), 35 while it waits, 36 (the key again); the Wooden Crates 32
/// at `Prog` 0 (`Prog` 1; the crates then lead into Ghoyu's Reverie,
/// `gate_passages`). `None`: the step is not this quest's.
fn haze(actor: Actor, log: &mut Log, held: Held) -> Option<Answer> {
    use Actor::*;
    let today = (held.day & 0xffff) as u16;
    Some(match (actor, log.status(IN_A_HAZE_OF_GLORY)) {
        (Diordinne, Status::Available) if log.completed(PERILS_OF_THE_GRIFFON) => {
            log.begin(IN_A_HAZE_OF_GLORY);
            log.story |= SHELTER_KEY;
            event(
                31,
                format!(
                    "Quest accepted: In a Haze of Glory. Obtained key item: {SHELTER_KEY_NAME}."
                ),
            )
        }
        (Diordinne, Status::Accepted) if log.shelter_key() => {
            if log.story & HAZE_OPTION != 0 {
                return None;
            }
            log.story |= HAZE_OPTION;
            event(
                37,
                "The number eight shelter is accessible via a secret entrance at H-9 on your map.",
            )
        }
        (Diordinne, Status::Accepted) if log.haze_day == 0 => {
            // LandSandBoat's `Timer = VanadielUniqueDay() + 1` (0 is unset).
            log.haze_day = today.wrapping_add(1).max(1);
            event(34, "Diordinne will have a spare key brought here.")
        }
        (Diordinne, Status::Accepted) if today.wrapping_sub(log.haze_day) < 0x8000 => {
            log.haze_day = 0;
            log.story |= SHELTER_KEY;
            event(36, format!("Obtained key item: {SHELTER_KEY_NAME}."))
        }
        (Diordinne, Status::Accepted) => event(35, "The spare key has not arrived yet."),
        (WoodenCrates, Status::Accepted) if log.haze_prog == 0 => {
            log.haze_prog = 1;
            event(32, "You find the number eight shelter.")
        }
        _ => return None,
    })
}

/// re813: Light in the Darkness (LandSandBoat's `WOTG_BAS_3`, read as a
/// reference): after WotG mission 2 and Fires of Discontent, Gentle Tiger
/// (16), Pagdako (19), Blatherix (21; 5,000 gil for 23 and the Mine Shaft
/// Key; 22 without it), entering Pashhow Marshlands [S] from Grauberg [S]
/// (901, [`arrive`]); the Corroded Door of Pashhow Marshlands [S] then
/// leads into a Ruhotz Silvermines instance, which the engine does not
/// serve, so the quest stops there (retail's gate kept: Burden of
/// Suspicion needs it complete). The reminders: Gentle Tiger 17, Engelhart
/// 18, Pagdako 20, Blatherix 24. `None`: the step is not this quest's.
fn light(actor: Actor, log: &mut Log, held: Held) -> Option<Answer> {
    use Actor::*;
    let status = log.status(LIGHT_IN_THE_DARKNESS);
    let prog = log.light_progress();
    if status == Status::Available {
        if actor == GentleTiger && log.completed(FIRES_OF_DISCONTENT) && held.mission_two_done {
            log.begin(LIGHT_IN_THE_DARKNESS);
            return Some(event(16, "Quest accepted: Light in the Darkness."));
        }
        return None;
    }
    if status != Status::Accepted {
        return None;
    }
    Some(match actor {
        // re842: after the instance and Pashhow Marshlands [S]'s 902.
        GentleTiger if prog == 6 => {
            log.complete(LIGHT_IN_THE_DARKNESS);
            // re906: Burden of Suspicion's wait (LandSandBoat's `Timer` and
            // `setMustZone` at 27).
            log.set_bastok_wait(held.day);
            // re846: the Adaman Ingot (kept beside the save).
            let mut a = completes(
                event(
                    27,
                    "Quest complete: Light in the Darkness. Obtained: Adaman Ingot.",
                ),
                LIGHT_IN_THE_DARKNESS,
            );
            a.give = Some((Item::AdamanIngot, 1));
            a
        }
        GentleTiger => event(17, "Gentle Tiger keeps her eyes on the door."),
        Engelhart => event(18, "Engelhart has news of Senator Werner."),
        Pagdako if prog == 0 => {
            log.set_light_progress(1);
            event(19, "Pagdako sends you to Blatherix.")
        }
        Pagdako => event(20, "Pagdako has nothing more to say."),
        Blatherix => match prog {
            0 => return None,
            1 => {
                log.set_light_progress(2);
                event(21, "Blatherix wants something to trade.")
            }
            2 if held.gil >= MINE_SHAFT_KEY_GIL => {
                log.set_light_progress(3);
                let mut a = event(
                    23,
                    format!(
                        "You hand over {MINE_SHAFT_KEY_GIL} gil. Obtained key item: {MINE_SHAFT_KEY}."
                    ),
                );
                a.cost = MINE_SHAFT_KEY_GIL;
                a
            }
            2 => event(
                22,
                format!("Blatherix wants {MINE_SHAFT_KEY_GIL} gil for the way into the mine."),
            ),
            // re842: a lost instance: a replacement key for 1,000 gil.
            LIGHT_MAX
                if log.story & LIGHT_KEY_AGAIN == 0 && held.gil >= MINE_SHAFT_KEY_AGAIN_GIL =>
            {
                log.story |= LIGHT_KEY_AGAIN;
                let mut a = event(
                    23,
                    format!(
                        "You hand over {MINE_SHAFT_KEY_AGAIN_GIL} gil. Obtained key item: {MINE_SHAFT_KEY}."
                    ),
                );
                a.cost = MINE_SHAFT_KEY_AGAIN_GIL;
                a
            }
            LIGHT_MAX if log.story & LIGHT_KEY_AGAIN == 0 => event(
                25,
                format!("Blatherix wants {MINE_SHAFT_KEY_AGAIN_GIL} gil for another key."),
            ),
            _ => event(24, "The mine shaft is in the Pashhow Marshlands."),
        },
        CorrodedDoor if log.mine_shaft_key() && prog >= 4 => page(CORRODED_DOOR_INSTANCE),
        CorrodedDoor if prog >= 4 => page(CORRODED_DOOR_NO_KEY),
        CorrodedDoor => page(NOTHING),
        _ => return None,
    })
}

/// re806: the San d'Oria chain (Steamed Rams, Gifts and Claws of the
/// Griffon; LandSandBoat's `WOTG_SAN_0..2` read as a reference).
fn san_doria(actor: Actor, log: &mut Log, held: Held) -> Option<Answer> {
    use Actor::*;
    let pledged = log.allegiance() > 0;
    Some(match actor {
        Randecque => {
            if log.status(STEAMED_RAMS) != Status::Available {
                return None;
            }
            if pledged {
                event(12, "Randecque has nothing for you.")
            } else if log.has(Key::RedRecommendationLetter) {
                event(2, "Take the letter to Mainchelite in Southern San d'Oria.")
            } else {
                // re833: parameter 7 tells the event of a decline.
                let declined = i32::from(log.rams_declined());
                log.grant(Key::RedRecommendationLetter);
                log.answers &= !RAMS_DECLINED;
                event_with(
                    1,
                    [0, 0, 0, 0, 0, 0, 0, declined],
                    obtained(Key::RedRecommendationLetter),
                )
            }
        }
        Mainchelite => match log.status(STEAMED_RAMS) {
            Status::Available => {
                if log.accepted(THE_FIGHTING_FOURTH) || log.accepted(SNAKE_ON_THE_PLAINS) {
                    event(9, "Mainchelite will not take you on.")
                } else if log.has(Key::RedRecommendationLetter) || pledged {
                    // re833: LandSandBoat's 7 + 3 x pledged + `Option`.
                    let declined = u16::from(log.rams_declined());
                    let id = if pledged {
                        10 + declined
                    } else {
                        log.take(Key::RedRecommendationLetter);
                        7 + declined
                    };
                    log.begin(STEAMED_RAMS);
                    event(id, "Quest accepted: Steamed Rams.")
                } else {
                    event(15, "Mainchelite asks for a letter of recommendation.")
                }
            }
            Status::Accepted => {
                let parts = [
                    Key::CharredPropeller,
                    Key::OxidizedPlate,
                    Key::PieceOfShatteredLumber,
                ];
                if parts.iter().all(|k| log.has(*k)) {
                    log.complete(STEAMED_RAMS);
                    for k in parts {
                        log.take(k);
                    }
                    let mut text = String::from("Quest complete: Steamed Rams.");
                    let id = if pledged {
                        624
                    } else {
                        log.grant(Key::BronzeRibbonOfService);
                        text.push(' ');
                        text.push_str(&obtained(Key::BronzeRibbonOfService));
                        12
                    };
                    log.allegiance = ALLEGIANCE_SAN_DORIA;
                    text.push_str(" You are now a member of the Iron Rams!");
                    completes(event(id, text), STEAMED_RAMS)
                } else {
                    event(
                        13 + u16::from(pledged),
                        "Search East Ronfaure for the airship's remains.",
                    )
                }
            }
            Status::Completed => event(5, "Mainchelite greets a member of the Iron Rams."),
        },
        RonfaureMarker(i) => {
            let (key, id) = match i {
                0 => (Key::CharredPropeller, 1),
                1 => (Key::PieceOfShatteredLumber, 2),
                _ => (Key::OxidizedPlate, 3),
            };
            if log.accepted(STEAMED_RAMS) && log.grant(key) {
                event(id, obtained(key))
            } else {
                page(NOTHING)
            }
        }
        Louxiard => {
            if let Some(a) = plume_trade(log, held, 1) {
                return Some(a);
            }
            if log.status(GIFTS_OF_THE_GRIFFON) != Status::Available
                || log.status(CLAWS_OF_THE_GRIFFON) != Status::Available
                || !log.first_quest_done()
            {
                return None;
            }
            match log.gifts_progress() {
                0 => {
                    log.san = 1 | GIFTS_MUST_ZONE;
                    event(21, "Louxiard tells you of the Griffons.")
                }
                1 if log.san & GIFTS_MUST_ZONE == 0 => {
                    log.san = 2;
                    event(22, "Louxiard sends you to Rholont.")
                }
                _ => return None,
            }
        }
        // re807: after Claws of the Griffon, Boy and the Beast and Wrath of
        // the Griffon.
        Rholont if log.completed(CLAWS_OF_THE_GRIFFON) => return griffon(actor, log, held),
        Rholont => match (
            log.status(GIFTS_OF_THE_GRIFFON),
            log.status(CLAWS_OF_THE_GRIFFON),
        ) {
            (Status::Available, Status::Available)
                if log.first_quest_done() && log.gifts_progress() == 2 =>
            {
                log.begin(GIFTS_OF_THE_GRIFFON);
                let mut a = event(
                    23,
                    "Quest accepted: Gifts of the Griffon. Obtained: Plume d'Or x7.",
                );
                a.give = Some((Item::PlumeDor, PLUMES));
                a
            }
            (Status::Accepted, _) => {
                let traded = log.plumes_traded().count_ones() as u16;
                if traded == PLUMES {
                    log.complete(GIFTS_OF_THE_GRIFFON);
                    // Claws of the Griffon waits for the next Vana'diel day.
                    log.san = held.day as u16;
                    // re807: the quest's reward (LandSandBoat's
                    // `quest.reward`).
                    let mut a = completes(
                        event(
                            24,
                            "Quest complete: Gifts of the Griffon. Obtained: Deathstone.",
                        ),
                        GIFTS_OF_THE_GRIFFON,
                    );
                    a.give = Some((Item::Deathstone, 1));
                    a
                } else if held.plumes == 0 {
                    // The replacement plumes wait for the conquest tally,
                    // which needs a real-time epoch the engine does not
                    // trust (re806 gap): Rholont asks you to wait.
                    if log.san & GIFTS_WAIT == 0 {
                        log.san |= GIFTS_WAIT;
                        event(
                            34,
                            "Rholont will have more plumes after the conquest tally.",
                        )
                    } else {
                        event(46, "Rholont has no plumes for you yet.")
                    }
                } else {
                    event(33, "Deliver the plumes to the Griffons.")
                }
            }
            (Status::Completed, Status::Available) if log.claws_ready(held.day) => {
                log.begin(CLAWS_OF_THE_GRIFFON);
                log.san = CLAWS_MUST_ZONE;
                event(47, "Quest accepted: Claws of the Griffon.")
            }
            (Status::Completed, Status::Accepted) => {
                if log.san & CLAWS_MUST_ZONE == 0 && log.claws_progress() == 0 {
                    log.set_claws_progress(1);
                    event(
                        48,
                        "Rholont sends you to Jugner Forest by way of East Ronfaure.",
                    )
                } else if log.san & CLAWS_OPTION == 0 {
                    log.san |= CLAWS_OPTION;
                    event(50, "Rholont awaits your report.")
                } else {
                    event(49, "Rholont awaits your report.")
                }
            }
            _ => return None,
        },
        PlumeTrader(bit) => return plume_trade(log, held, bit.min(6)),
        JugnerMarker => {
            // re842: Perils of the Griffon's ??? (LandSandBoat's `qm6`, the
            // same marker): its event 82/210 is not in the owned bank, so
            // an ENGINE-AUTHORED text stand-in hands the body over.
            if log.accepted(PERILS_OF_THE_GRIFFON) && !log.warmachine_body() {
                log.story |= WARMACHINE;
                return Some(page(WARMACHINE_STAND_IN));
            }
            if !log.accepted(CLAWS_OF_THE_GRIFFON) {
                return Some(page(NOTHING));
            }
            match log.claws_progress() {
                2 => {
                    log.set_claws_progress(3);
                    event(201, "Something has been dropped here...")
                }
                // re807: the Orc is called while he is not up (LandSandBoat's
                // `not isSpawned()`; the authority adds him).
                3 if !held.dradzad_present => {
                    log.san |= CLAWS_CALLED;
                    event(202, "Fingerfilcher Dradzad appears!")
                }
                4 => {
                    log.complete(CLAWS_OF_THE_GRIFFON);
                    // re807: the quest's reward (LandSandBoat's
                    // `quest.reward`); the quest waits while it does not fit.
                    let mut a = completes(
                        event(
                            203,
                            "Quest complete: Claws of the Griffon. Obtained: Angelstone.",
                        ),
                        CLAWS_OF_THE_GRIFFON,
                    );
                    a.give = Some((Item::Angelstone, 1));
                    a
                }
                _ => page(NOTHING),
            }
        }
        _ => return None,
    })
}

/// re807: Boy and the Beast and Wrath of the Griffon (LandSandBoat's
/// `WOTG_SAN_3` and `WOTG_SAN_4` read as a reference): Raustigne (55),
/// Rholont (56, 57), the ??? of Vunkerl Inlet [S] (105: the quest and the
/// Vunkerl Herb Memo), the Leafy Patch (107 with the Vana'diel hour's
/// parameter: the Vunkerl Herb), the ??? (108 completes it; 109 without
/// the right herb; 110/111 without one); Rholont (59: Wrath of the
/// Griffon), the ??? of Jugner Forest [S] (204, 205 calls Cobraclaw
/// Buchzvotch, 206 after his defeat), Rholont (61; 60 completes it: the
/// Military Scrip), Wyatt (66: 20,147 gil for the scrip).
fn griffon(actor: Actor, log: &mut Log, held: Held) -> Option<Answer> {
    use Actor::*;
    if !log.completed(CLAWS_OF_THE_GRIFFON) {
        return match actor {
            VunkerlMarker | LeafyPatch | WrathMarker => Some(page(NOTHING)),
            _ => None,
        };
    }
    let boy = log.status(BOY_AND_THE_BEAST);
    let wrath = log.status(WRATH_OF_THE_GRIFFON);
    Some(match actor {
        Raustigne
            if boy == Status::Available && held.mission_two_done && log.boy_progress() == 0 =>
        {
            log.set_boy_progress(1);
            event(55, "Raustigne asks after Rholont's son.")
        }
        Rholont => match (boy, wrath) {
            (Status::Available, _) if held.mission_two_done && log.boy_progress() == 1 => {
                log.set_boy_progress(2);
                event(56, "Rholont sends you to Vunkerl Inlet.")
            }
            (Status::Available, _) if held.mission_two_done && log.boy_progress() == 2 => {
                event(57, "Rholont awaits word from Vunkerl Inlet.")
            }
            (Status::Completed, Status::Available) => {
                log.begin(WRATH_OF_THE_GRIFFON);
                event(59, "Quest accepted: Wrath of the Griffon.")
            }
            (Status::Completed, Status::Accepted) if log.wrath_progress() < 3 => {
                event(61, "Rholont awaits your report from Jugner Forest.")
            }
            (Status::Completed, Status::Accepted) => {
                log.complete(WRATH_OF_THE_GRIFFON);
                // re814: LandSandBoat's completion sets Perils of the
                // Griffon's day wait and must-zone.
                log.arm_perils(held.day);
                log.grant(Key::MilitaryScrip);
                completes(
                    event(
                        60,
                        format!(
                            "Quest complete: Wrath of the Griffon. {}",
                            obtained(Key::MilitaryScrip)
                        ),
                    ),
                    WRATH_OF_THE_GRIFFON,
                )
            }
            (Status::Completed, Status::Completed) => return perils(actor, log, held),
            _ => return None,
        },
        Daigraffeaux => return perils(actor, log, held),
        Wyatt if wrath == Status::Completed && log.has(Key::MilitaryScrip) => {
            log.take(Key::MilitaryScrip);
            let mut a = event(66, "Wyatt pays you for the Military Scrip.");
            a.gil = SCRIP_GIL;
            a
        }
        VunkerlMarker => match boy {
            Status::Available if held.mission_two_done && log.boy_progress() == 2 => {
                log.accepted |= 1 << BOY_AND_THE_BEAST;
                log.grant(Key::VunkerlHerbMemo);
                event(
                    105,
                    format!(
                        "Quest accepted: Boy and the Beast. {}",
                        obtained(Key::VunkerlHerbMemo)
                    ),
                )
            }
            Status::Accepted if log.has(Key::VunkerlHerb) => {
                log.san &= !BOY_OPTION;
                if log.boy_progress() == 3 {
                    log.complete(BOY_AND_THE_BEAST);
                    log.take(Key::VunkerlHerb);
                    log.take(Key::VunkerlHerbMemo);
                    completes(
                        event(108, "Quest complete: Boy and the Beast."),
                        BOY_AND_THE_BEAST,
                    )
                } else {
                    log.take(Key::VunkerlHerb);
                    event(109, "That is not the herb the memo describes.")
                }
            }
            Status::Accepted if log.san & BOY_OPTION == 0 => {
                log.san |= BOY_OPTION;
                event(110, NOTHING)
            }
            Status::Accepted => event(111, NOTHING),
            _ => page(NOTHING),
        },
        LeafyPatch if boy == Status::Accepted && !log.has(Key::VunkerlHerb) => {
            let hour = match held.hour {
                16.. => 2,
                8.. => 1,
                _ => 0,
            };
            // The right herb (LandSandBoat's option 1); re828: another
            // answer keeps the herb without the progress ([`offer`]).
            log.set_boy_progress(3);
            log.san &= !BOY_OPTION;
            log.grant(Key::VunkerlHerb);
            let mut a = event(107, obtained(Key::VunkerlHerb));
            a.event = Some((107, Some([hour, 0, 0, 0, 0, 0, 0, 0])));
            a
        }
        LeafyPatch => page(NOTHING),
        WrathMarker if wrath == Status::Accepted => match log.wrath_progress() {
            0 => {
                log.set_wrath_progress(1);
                event(204, "Something has been dropped here...")
            }
            1 if !held.cobraclaw_present => {
                log.san |= WRATH_CALLED;
                event(205, "Cobraclaw Buchzvotch appears!")
            }
            2 => {
                log.set_wrath_progress(3);
                event(206, "Report to Rholont in Southern San d'Oria.")
            }
            _ => page(NOTHING),
        },
        WrathMarker => page(NOTHING),
        _ => return None,
    })
}

/// re814: Perils of the Griffon (LandSandBoat's `WOTG_SAN_5`, read as a
/// reference), after Wrath of the Griffon and WotG mission 7: Rholont (629
/// once Wrath's day wait and must-zone are over, else 49; 630, else 634
/// with the mark; 635), Daigraffeaux (631), Rholont (632: the quest), then
/// 636 while the Orcish Warmachine Body is missing. **Blocked there
/// (retail's step kept):** the ??? of Jugner Forest [S] (`qm6`) hands it
/// over with event 210, which the owned Jugner Forest [S] event bank does
/// not hold, so the quest stays accepted and In a Haze of Glory, which
/// needs it complete, stays closed.
fn perils(actor: Actor, log: &mut Log, held: Held) -> Option<Answer> {
    use Actor::*;
    if !log.completed(WRATH_OF_THE_GRIFFON) || !held.mission_seven_done {
        return None;
    }
    Some(match (actor, log.status(PERILS_OF_THE_GRIFFON)) {
        (Rholont, Status::Available) => match log.perils_progress() {
            0 if log.perils_day_passed(held.day) && !log.perils_must_zone() => {
                // The wait is spent (LandSandBoat keeps the timer; the
                // engine needs it no more once 629 has played).
                log.san &= PERILS_PROGRESS;
                log.set_perils_progress(1);
                event(629, "Rholont tells of the Young Griffons.")
            }
            0 => event(49, "The War Council will take place here on the morrow!"),
            1 if !log.perils_must_zone() => {
                log.set_perils_progress(2);
                event(630, "Rholont sends you to Daigraffeaux.")
            }
            1 => event(
                634,
                "This is the lowest point in the proud history of the Young Griffons.",
            ),
            2 => event(635, "Rholont awaits word from Daigraffeaux."),
            _ => {
                log.begin(PERILS_OF_THE_GRIFFON);
                event(632, "Quest accepted: Perils of the Griffon.")
            }
        },
        // re842: the body brought back: 633 completes it.
        (Rholont, Status::Accepted) if log.warmachine_body() => {
            log.complete(PERILS_OF_THE_GRIFFON);
            // re846: the Elixir (kept beside the save); the title is
            // earned by the authority (`crate::titles`).
            let mut a = completes(
                event(
                    633,
                    format!(
                        "You hand over the {WARMACHINE_BODY}. Quest complete: Perils of the Griffon. Obtained: Elixir."
                    ),
                ),
                PERILS_OF_THE_GRIFFON,
            );
            a.give = Some((Item::Elixir, 1));
            a
        }
        (Rholont, Status::Accepted) => event(
            636,
            "Your mission requires you to travel to Jugner Forest and procure the Orcish warmachine.",
        ),
        // re842: In a Haze of Glory at Rholont: 637 before it begins; at
        // `Prog` 3, 82 from 18:00 completes it (81 earlier).
        (Rholont, Status::Completed) => match log.status(IN_A_HAZE_OF_GLORY) {
            Status::Available => event(
                637,
                "Rholont sends you to Diordinne in Garlaige Citadel.",
            ),
            Status::Accepted if log.haze_prog == 3 && held.hour >= 18 => {
                log.complete(IN_A_HAZE_OF_GLORY);
                // re847: The Price of Valor waits a day and a zoning.
                log.set_valor_wait(held.day);
                // re846: the Fullmetal Bullet (kept beside the save).
                let mut a = completes(
                    event(
                        82,
                        "Quest complete: In a Haze of Glory. Obtained: Fullmetal Bullet.",
                    ),
                    IN_A_HAZE_OF_GLORY,
                );
                a.give = Some((Item::FullmetalBullet, 1));
                a
            }
            Status::Accepted if log.haze_prog == 3 => event(
                81,
                "I bear a message from Captain Rahal. Return after nightfall.",
            ),
            _ => return None,
        },
        (Daigraffeaux, Status::Available) if log.perils_progress() == 2 => {
            log.set_perils_progress(3);
            event(631, "Daigraffeaux tells of the former captain.")
        }
        _ => return None,
    })
}

/// re806: a Plume d'Or traded to the Griffon whose trade bit is `bit`
/// (event 25 + bit), while Gifts of the Griffon is under way.
fn plume_trade(log: &mut Log, held: Held, bit: u8) -> Option<Answer> {
    if !log.accepted(GIFTS_OF_THE_GRIFFON) || held.plumes == 0 || log.san & (1 << bit) != 0 {
        return None;
    }
    log.san |= 1 << bit;
    let mut a = event(25 + u16::from(bit), "You hand over a Plume d'Or.");
    a.take = Some((Item::PlumeDor, 1));
    Some(a)
}

/// re806: the Bastok chain (The Fighting Fourth, Better Part of Valor,
/// Fires of Discontent; LandSandBoat's `WOTG_BAS_0..2` read as a reference).
fn bastok(actor: Actor, log: &mut Log, held: Held) -> Option<Answer> {
    use Actor::*;
    let fourth = log.status(THE_FIGHTING_FOURTH);
    let valor = log.status(BETTER_PART_OF_VALOR);
    let fires = log.status(FIRES_OF_DISCONTENT);
    Some(match actor {
        TurbulentStorm => match fourth {
            Status::Available => {
                if log.has(Key::BlueRecommendationLetter) || log.has(Key::BattleRations) {
                    event(8, "Take the letter to Adelbrecht in Bastok Markets.")
                } else {
                    log.grant(Key::BlueRecommendationLetter);
                    event(7, obtained(Key::BlueRecommendationLetter))
                }
            }
            Status::Completed => event(9, "Turbulent Storm has heard the news."),
            Status::Accepted => return None,
        },
        Adelbrecht => match fourth {
            Status::Available => {
                if log.take(Key::BlueRecommendationLetter) {
                    log.grant(Key::BattleRations);
                    log.begin(THE_FIGHTING_FOURTH);
                    event_with(
                        139,
                        [0; 8],
                        format!(
                            "Quest accepted: The Fighting Fourth. {}",
                            obtained(Key::BattleRations)
                        ),
                    )
                } else {
                    event_with(
                        139,
                        [1, 23, 0, 0, 0, 0, 0, 0],
                        "The Fighting Fourth is recruiting.",
                    )
                }
            }
            Status::Accepted => match log.fourth_progress() {
                0 => event(140, "Deliver the rations to Gebhardt in North Gustaberg."),
                1 => event(141, "Adelbrecht awaits word from the front."),
                2 => event(142, "Adelbrecht has heard of the ambush."),
                _ => {
                    let fresh = log.allegiance() == 0;
                    log.complete(THE_FIGHTING_FOURTH);
                    let mut text = String::from("Quest complete: The Fighting Fourth.");
                    if fresh {
                        log.grant(Key::BronzeRibbonOfService);
                        text.push(' ');
                        text.push_str(&obtained(Key::BronzeRibbonOfService));
                    }
                    log.allegiance = ALLEGIANCE_BASTOK;
                    text.push_str(" You are now a member of the Fighting Fourth!");
                    completes(event(143, text), THE_FIGHTING_FOURTH)
                }
            },
            Status::Completed => event(162, "Adelbrecht salutes a soldier of the Fourth."),
        },
        Gebhardt => match (fourth, log.fourth_progress()) {
            (Status::Accepted, 0) => {
                log.take(Key::BattleRations);
                log.set_fourth_progress(1);
                event(102, "You hand over the Battle Rations.")
            }
            (Status::Accepted, 1) => event(103, "Gebhardt sends you to Roderich."),
            (Status::Accepted, 2) => event(107, "The communication was intercepted!"),
            (Status::Accepted, _) | (Status::Completed, _) => {
                event(108, "The Republic is safe for another day.")
            }
            _ => return None,
        },
        Roderich => match (fourth, log.fourth_progress()) {
            (Status::Accepted, 1) => {
                log.set_fourth_progress(2);
                event(104, "Roderich tells you of the barricade.")
            }
            (Status::Accepted, 2) => event(105, "Find the barricade."),
            (Status::Accepted, 3) | (Status::Completed, _) => {
                event(109, "Roderich has heard the report.")
            }
            _ => return None,
        },
        Barricade => {
            if fourth == Status::Accepted && log.fourth_progress() == 2 {
                log.set_fourth_progress(3);
                event(106, "Report to Adelbrecht in Bastok Markets.")
            } else {
                page(NOTHING)
            }
        }
        Engelhart => match (valor, fires) {
            (Status::Accepted, _) => match log.valor_progress() {
                0 => {
                    log.take(Key::ClumpOfAnimalHair);
                    log.set_valor_progress(1);
                    event(116, "You hand over the Clump of Animal Hair.")
                }
                4 => {
                    log.complete(BETTER_PART_OF_VALOR);
                    log.take(Key::Xhifhut);
                    log.grant(Key::WarningLetter);
                    let mut a = event(
                        118,
                        format!(
                            "Quest complete: Better Part of Valor. Obtained {VALOR_GIL} gil. {}",
                            obtained(Key::WarningLetter)
                        ),
                    );
                    a.gil = VALOR_GIL;
                    completes(a, BETTER_PART_OF_VALOR)
                }
                _ => event(117, "Engelhart awaits your report."),
            },
            (Status::Completed, Status::Available) => {
                log.begin(FIRES_OF_DISCONTENT);
                event(120, "Quest accepted: Fires of Discontent.")
            }
            (_, Status::Accepted) => match log.valor_progress() {
                2 => {
                    log.set_valor_progress(3);
                    event(124, "Engelhart sends you to Grauberg.")
                }
                3 => event(125, "Search Grauberg."),
                4 => {
                    log.set_valor_progress(5);
                    event(126, "Engelhart sends you to Gentle Tiger.")
                }
                5 => event(127, "Speak with Gentle Tiger."),
                6 => {
                    log.complete(FIRES_OF_DISCONTENT);
                    let mut a = event(
                        164,
                        format!("Quest complete: Fires of Discontent. Obtained {VALOR_GIL} gil."),
                    );
                    a.gil = VALOR_GIL;
                    completes(a, FIRES_OF_DISCONTENT)
                }
                _ => event(121, "Speak with Pagdako."),
            },
            (_, Status::Completed) => event(165, "Engelhart thanks you for your service."),
            _ => return None,
        },
        GustabergMarker => {
            if valor == Status::Accepted && log.valor_progress() == 1 {
                log.set_valor_progress(2);
                let soldier = i32::from(log.allegiance() == ALLEGIANCE_BASTOK);
                event_with(
                    3,
                    [soldier, 0, 0, 0, 0, 0, 0, 0],
                    "Werner tells you of the beastmen's scout.",
                )
            } else {
                page(NOTHING)
            }
        }
        Leadavox => match (valor, log.valor_progress()) {
            (Status::Accepted, 2) => {
                log.set_valor_progress(3);
                event(101, "Leadavox wants a Gnole Claw.")
            }
            (Status::Accepted, 3) if held.gnole_claws > 0 => {
                log.set_valor_progress(4);
                log.grant(Key::Xhifhut);
                let mut a = event(
                    103,
                    format!("You hand over a Gnole Claw. {}", obtained(Key::Xhifhut)),
                );
                a.take = Some((Item::GnoleClaw, 1));
                a
            }
            (Status::Accepted, 3) => event(102, "Leadavox wants a Gnole Claw."),
            _ => return None,
        },
        Pagdako => {
            if fires != Status::Accepted {
                return None;
            }
            if log.valor_progress() == 0 {
                log.set_valor_progress(1);
                event(122, "Pagdako sends you to Iron Eater in the Metalworks.")
            } else {
                event(123, "Pagdako has nothing more to say.")
            }
        }
        IronEater => {
            if fires != Status::Accepted {
                return None;
            }
            if log.valor_progress() == 1 {
                log.set_valor_progress(2);
                event(956, "Iron Eater sends you back to Engelhart.")
            } else {
                event(957, "Iron Eater has nothing more to say.")
            }
        }
        GraubergMarker => {
            if fires == Status::Accepted && log.valor_progress() == 3 {
                log.set_valor_progress(4);
                event(11, "Report to Engelhart in Bastok Markets.")
            } else {
                page(NOTHING)
            }
        }
        GentleTiger => {
            if fires != Status::Accepted {
                return None;
            }
            if log.valor_progress() == 5 {
                log.set_valor_progress(6);
                event(160, "Gentle Tiger tells you what she knows.")
            } else {
                event(161, "Gentle Tiger has nothing to say.")
            }
        }
        _ => return None,
    })
}

/// re806: entering `zone` from `from`: the quests' must-zone marks clear,
/// and the chains' arrival events play (Claws of the Griffon in Jugner
/// Forest [S] from East Ronfaure [S], 200; Better Part of Valor in North
/// Gustaberg [S] from Bastok Markets [S], 1).
pub fn arrive(log: &mut Log, from: Option<u16>, zone: u16) -> Option<Answer> {
    arrive_in(log, from, zone, 0, 0)
}

/// re906: [`arrive`] with the current WotG mission (Fire in the Hole and
/// Quelling the Storm wait for missions 8 and 15) and the Vana'diel day.
pub fn arrive_in(
    log: &mut Log,
    from: Option<u16>,
    zone: u16,
    mission: u8,
    today: u32,
) -> Option<Answer> {
    if from.is_some_and(|f| f != zone) {
        log.zoned();
    }
    // re842: leaving Ruhotz Silvermines with its battle not won loses it
    // (LandSandBoat's `onInstanceFailure`: progress 7, a new key wanted).
    if zone != RUHOTZ_SILVERMINES && log.light_entered() {
        log.story &= !LIGHT_ENTERED;
        log.set_light_progress(LIGHT_MAX);
    }
    // re870: Songbirds in a Snowstorm's and Blood of Heroes' arrivals.
    if let Some(a) = log.heroes_arrival(zone) {
        return Some(a);
    }
    // re906: the Bastok route's and Knot Quite There's.
    if let Some(a) = log.nation_arrival(from, zone, mission, today) {
        return Some(a);
    }
    match (from, zone) {
        // re842: Light in the Darkness after the instance (902, any
        // arrival: LandSandBoat's `onZoneIn` reads no previous zone).
        (_, PASHHOW_MARSHLANDS_S)
            if log.accepted(LIGHT_IN_THE_DARKNESS) && log.light_progress() == 5 =>
        {
            log.set_light_progress(6);
            Some(event(902, "Report to Gentle Tiger in Bastok Markets."))
        }
        // re847: Bonds That Never Die after the Everbloom Hollow battle
        // (215, any arrival: LandSandBoat's `onZoneIn`).
        (_, JUGNER_FOREST_S) if log.accepted(BONDS_THAT_NEVER_DIE) && log.valor[1] == 4 => {
            log.valor[1] = 5;
            Some(event(
                215,
                "Report to Rongelouts N Distaud in Southern San d'Oria.",
            ))
        }
        // re842: In a Haze of Glory after the Ghoyu's Reverie battle (33).
        (_, GARLAIGE_CITADEL_S) if log.accepted(IN_A_HAZE_OF_GLORY) && log.haze_prog == 2 => {
            log.haze_prog = 3;
            Some(event(33, "Report to Rholont in Southern San d'Oria."))
        }
        // re813: Light in the Darkness, Pashhow Marshlands [S] from
        // Grauberg [S] with the Mine Shaft Key.
        (Some(GRAUBERG_S), PASHHOW_MARSHLANDS_S)
            if log.accepted(LIGHT_IN_THE_DARKNESS) && log.light_progress() == 3 =>
        {
            log.set_light_progress(4);
            Some(event(901, "Find the Quadav mine shaft."))
        }
        (Some(EAST_RONFAURE_S), JUGNER_FOREST_S) if log.claws_progress() == 1 => {
            log.set_claws_progress(2);
            Some(event(200, "The plan has gone awry!"))
        }
        (Some(BASTOK_MARKETS_S), NORTH_GUSTABERG_S)
            if log.status(BETTER_PART_OF_VALOR) == Status::Available && log.first_quest_done() =>
        {
            log.begin(BETTER_PART_OF_VALOR);
            log.grant(Key::ClumpOfAnimalHair);
            Some(event(
                1,
                format!(
                    "Quest accepted: Better Part of Valor. {}",
                    obtained(Key::ClumpOfAnimalHair)
                ),
            ))
        }
        _ => None,
    }
}

/// The owned events of the chain the engine plays, by zone, with the
/// parameters it sends (the certification candidates and captures).
pub fn scenes() -> Vec<(u16, u16, [i32; 8])> {
    let z = [0; 8];
    let mut out = vec![
        (CRAWLERS_NEST_S, 1, z),
        (CRAWLERS_NEST_S, 2, z),
        (CRAWLERS_NEST_S, 3, z),
    ];
    for e in [103, 105, 106, 107, 121, 122, 128, 129, 131, 133, 134, 135] {
        out.push((WINDURST_WATERS_S, e, z));
    }
    for used in 0..3 {
        out.push((WINDURST_WATERS_S, 104, [0, 0, 0, 0, 0, 0, 0, used]));
    }
    for e in [101, 102, 103, 104] {
        out.push((FORT_KARUGO_NARUGO_S, e, z));
    }
    // re806: the San d'Oria chain.
    for e in [1, 2, 12] {
        out.push((GARLAIGE_CITADEL_S, e, z));
    }
    for e in [
        5, 7, 9, 10, 12, 13, 14, 15, 624, 21, 22, 23, 24, 33, 34, 46, 47, 48, 49, 50,
    ] {
        out.push((SOUTHERN_SAN_DORIA_S, e, z));
    }
    for e in 25..=31 {
        out.push((SOUTHERN_SAN_DORIA_S, e, z));
    }
    for e in [1, 2, 3] {
        out.push((EAST_RONFAURE_S, e, z));
    }
    for e in [200, 201, 202, 203] {
        out.push((JUGNER_FOREST_S, e, z));
    }
    // re807: Boy and the Beast and Wrath of the Griffon.
    for e in [55, 56, 57, 59, 60, 61, 66] {
        out.push((SOUTHERN_SAN_DORIA_S, e, z));
    }
    for e in [105, 108, 109, 110, 111] {
        out.push((VUNKERL_INLET_S, e, z));
    }
    for hour in 0..3 {
        out.push((VUNKERL_INLET_S, 107, [hour, 0, 0, 0, 0, 0, 0, 0]));
    }
    for e in [204, 205, 206] {
        out.push((JUGNER_FOREST_S, e, z));
    }
    // re814: Perils of the Griffon (to its acceptance and reminder).
    for e in [629, 630, 631, 632, 634, 635, 636] {
        out.push((SOUTHERN_SAN_DORIA_S, e, z));
    }
    // re842: Perils of the Griffon's completion and In a Haze of Glory.
    for e in [633, 637, 81, 82] {
        out.push((SOUTHERN_SAN_DORIA_S, e, z));
    }
    for e in 31..=37 {
        out.push((GARLAIGE_CITADEL_S, e, z));
    }
    // re806: the Bastok chain.
    for e in [7, 8, 9] {
        out.push((ELDIEME_NECROPOLIS_S, e, z));
    }
    out.push((BASTOK_MARKETS_S, 139, z));
    out.push((BASTOK_MARKETS_S, 139, [1, 23, 0, 0, 0, 0, 0, 0]));
    for e in [
        140, 141, 142, 143, 162, 116, 117, 118, 120, 121, 124, 125, 126, 127, 164, 165, 122, 123,
        160, 161,
    ] {
        out.push((BASTOK_MARKETS_S, e, z));
    }
    for e in [1, 102, 103, 104, 105, 106, 107, 108, 109] {
        out.push((NORTH_GUSTABERG_S, e, z));
    }
    for soldier in 0..2 {
        out.push((NORTH_GUSTABERG_S, 3, [soldier, 0, 0, 0, 0, 0, 0, 0]));
    }
    for e in [101, 102, 103] {
        out.push((VUNKERL_INLET_S, e, z));
    }
    for e in [956, 957] {
        out.push((METALWORKS, e, z));
    }
    out.push((GRAUBERG_S, 11, z));
    // re813: Light in the Darkness up to its Corroded Door.
    for e in 16..=24 {
        out.push((BASTOK_MARKETS_S, e, z));
    }
    out.push((PASHHOW_MARSHLANDS_S, 901, z));
    // re842: Light in the Darkness through its instance.
    out.push((BASTOK_MARKETS_S, 25, z));
    out.push((BASTOK_MARKETS_S, 27, z));
    out.push((RUHOTZ_SILVERMINES, 4, z));
    out.push((PASHHOW_MARSHLANDS_S, 902, z));
    // re870: Songbirds in a Snowstorm and Blood of Heroes (one row per
    // event).
    for s in heroes_scenes() {
        if !out.iter().any(|o| (o.0, o.1) == (s.0, s.1)) {
            out.push(s);
        }
    }
    // re906: the Bastok route, Knot Quite There and Beans Ahoy.
    for s in nation_scenes() {
        if !out.iter().any(|o| (o.0, o.1) == (s.0, s.1)) {
            out.push(s);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quests_move_from_available_to_accepted_to_completed() {
        let mut log = Log::default();
        assert!(!log.used());
        assert_eq!(log.status(CLAWS_OF_THE_GRIFFON), Status::Available);
        assert!(!log.complete(CLAWS_OF_THE_GRIFFON));
        assert!(log.begin(CLAWS_OF_THE_GRIFFON) && !log.begin(CLAWS_OF_THE_GRIFFON));
        assert!(log.accepted(CLAWS_OF_THE_GRIFFON) && log.used());
        assert!(!log.mission_two_met());
        let before = log;
        assert!(log.abandon(CLAWS_OF_THE_GRIFFON));
        assert!(log.retains_history(before));
        assert!(log.begin(CLAWS_OF_THE_GRIFFON) && log.complete(CLAWS_OF_THE_GRIFFON));
        assert!(!log.begin(CLAWS_OF_THE_GRIFFON) && !log.abandon(CLAWS_OF_THE_GRIFFON));
        assert!(log.mission_two_met() && !log.mission_four_met());
        assert!(!Log::default().retains_history(log));
        assert!(!log.begin(MAX_ID + 1));
        let (a, c) = log.bits();
        assert_eq!(Log::from_bits(a, c), Some(log));
        assert_eq!(Log::from_bits(1, 1), None);
    }

    #[test]
    fn each_second_nation_quest_opens_mission_two_and_only_those() {
        for q in MISSION_TWO_GATE {
            assert!(Log::with_completed(q).mission_two_met());
        }
        for q in [
            THE_FIGHTING_FOURTH,
            SNAKE_ON_THE_PLAINS,
            STEAMED_RAMS,
            BETTER_PART_OF_VALOR,
            GIFTS_OF_THE_GRIFFON,
            THE_TIGRESS_STIRS,
        ] {
            assert!(!Log::with_completed(q).mission_two_met(), "{q}");
        }
        for q in MISSION_FOUR_GATE {
            let log = Log::with_completed(q);
            assert!(log.mission_four_met() && !log.mission_two_met());
        }
    }

    fn played(a: &Option<Answer>) -> Option<u16> {
        a.as_ref().and_then(|a| a.event.map(|(e, _)| e))
    }

    #[test]
    fn the_windurst_chain_runs_from_the_letter_to_the_tigress_strikes() {
        use Actor::*;
        let mut log = Log::default();
        // Nothing before the letter: Miah Riyuh asks for one.
        assert_eq!(played(&talk(MiahRiyuh, &mut log)), Some(121));
        assert!(!log.used());
        // Dhea Prandoleh waits for a first nation quest.
        assert_eq!(talk(DheaPrandoleh, &mut log), None);
        // The sealed doors are shut.
        assert_eq!(
            talk(SealedEntrance(0), &mut log).unwrap().page,
            DOOR_SEALED_SHUT
        );
        // Kalsu-Kalasu's letter.
        assert_eq!(played(&talk(KalsuKalasu, &mut log)), Some(1));
        assert!(log.has(Key::GreenRecommendationLetter));
        assert_eq!(played(&talk(KalsuKalasu, &mut log)), Some(2));
        // Snake on the Plains.
        assert_eq!(played(&talk(MiahRiyuh, &mut log)), Some(103));
        assert!(log.accepted(SNAKE_ON_THE_PLAINS));
        assert!(!log.has(Key::GreenRecommendationLetter));
        assert!(log.has(Key::ZonpaZippasAllPurposePutty));
        let a = talk(MiahRiyuh, &mut log).unwrap();
        assert_eq!(a.event, Some((104, Some([0; 8]))));
        talk(SealedEntrance(1), &mut log).unwrap();
        let a = talk(MiahRiyuh, &mut log).unwrap();
        assert_eq!(a.event, Some((104, Some([0, 0, 0, 0, 0, 0, 0, 1]))));
        // Sealing one twice changes nothing.
        talk(SealedEntrance(1), &mut log).unwrap();
        assert_eq!(log.sealed_doors(), 0b010);
        talk(SealedEntrance(0), &mut log).unwrap();
        talk(SealedEntrance(2), &mut log).unwrap();
        assert!(!log.has(Key::ZonpaZippasAllPurposePutty));
        log.validate().unwrap();
        assert_eq!(Log::decode(&log.encode()).unwrap(), log);
        let a = talk(MiahRiyuh, &mut log).unwrap();
        assert_eq!(
            (a.event, a.completed),
            (Some((106, None)), Some(SNAKE_ON_THE_PLAINS))
        );
        assert!(log.completed(SNAKE_ON_THE_PLAINS) && log.first_quest_done());
        assert_eq!(log.allegiance(), ALLEGIANCE_WINDURST);
        assert!(log.has(Key::BronzeRibbonOfService));
        assert_eq!(log.sealed_doors(), 0);
        assert_eq!(played(&talk(MiahRiyuh, &mut log)), Some(107));
        assert_eq!(played(&talk(KalsuKalasu, &mut log)), Some(3));
        // The Tigress Stirs.
        assert_eq!(talk(AcolyteHostelDoor, &mut log), None);
        assert_eq!(played(&talk(DheaPrandoleh, &mut log)), Some(128));
        assert_eq!(played(&talk(DheaPrandoleh, &mut log)), Some(131));
        assert!(talk(StarfruitMarker, &mut log)
            .unwrap()
            .page
            .contains("Small Starfruit"));
        assert_eq!(talk(StarfruitMarker, &mut log).unwrap().page, NOTHING);
        let a = talk(AcolyteHostelDoor, &mut log).unwrap();
        assert_eq!(
            (a.event, a.completed),
            (Some((129, None)), Some(THE_TIGRESS_STIRS))
        );
        assert!(!log.has(Key::SmallStarfruit));
        // The Tigress Strikes.
        assert!(!log.mission_two_met());
        assert_eq!(talk(RotihMoalghett, &mut log), None);
        assert_eq!(played(&talk(DheaPrandoleh, &mut log)), Some(133));
        assert_eq!(played(&talk(DheaPrandoleh, &mut log)), Some(135));
        assert_eq!(talk(LynxMarker, &mut log).unwrap().page, NOTHING);
        assert_eq!(played(&talk(RotihMoalghett, &mut log)), Some(101));
        assert_eq!(played(&talk(RotihMoalghett, &mut log)), Some(104));
        assert_eq!(played(&talk(LynxMarker, &mut log)), Some(102));
        assert!(!log.lynx_up() && !log.lynx_defeated());
        assert!(talk(LynxMarker, &mut log)
            .unwrap()
            .page
            .contains("War Lynx"));
        assert!(log.lynx_up());
        assert_eq!(talk(LynxMarker, &mut log).unwrap().page, NOTHING);
        assert_eq!(Log::decode(&log.encode()).unwrap(), log);
        assert!(log.lynx_defeated() && !log.lynx_up() && !log.lynx_defeated());
        assert_eq!(played(&talk(LynxMarker, &mut log)), Some(103));
        assert_eq!(log.strikes_progress(), 3);
        let a = talk(DheaPrandoleh, &mut log).unwrap();
        assert_eq!(
            (a.event, a.completed),
            (Some((134, None)), Some(THE_TIGRESS_STRIKES))
        );
        assert!(log.completed(THE_TIGRESS_STRIKES) && log.mission_two_met());
        assert_eq!(talk(DheaPrandoleh, &mut log), None);
        log.validate().unwrap();
        assert_eq!(Log::decode(&log.encode()).unwrap(), log);
        // Every event the chain plays is a scene.
        let scenes = scenes();
        assert!(scenes.contains(&(WINDURST_WATERS_S, 104, [0, 0, 0, 0, 0, 0, 0, 1])));
        assert!(scenes.contains(&(FORT_KARUGO_NARUGO_S, 103, [0; 8])));
    }

    fn held(plumes: u16, gnole_claws: u16, day: u32) -> Held {
        Held {
            plumes,
            gnole_claws,
            day,
            ..Held::default()
        }
    }

    /// re807: Boy and the Beast (after mission 2 and Claws of the Griffon)
    /// and Wrath of the Griffon, which meets mission 4's gate.
    #[test]
    fn boy_and_the_beast_and_wrath_of_the_griffon_open_mission_four() {
        use Actor::*;
        let done = Held {
            mission_two_done: true,
            hour: 17,
            ..Held::default()
        };
        // Neither runs before Claws of the Griffon.
        let mut log = Log::default();
        assert_eq!(talk_with(Raustigne, &mut log, done), None);
        assert_eq!(
            talk_with(VunkerlMarker, &mut log, done).unwrap().page,
            NOTHING
        );
        let mut log = Log::with_completed(CLAWS_OF_THE_GRIFFON);
        // Retail's mission requirement: nothing until mission 2 is done.
        assert_eq!(talk_with(Raustigne, &mut log, Held::default()), None);
        assert_eq!(played(&talk_with(Raustigne, &mut log, done)), Some(55));
        assert_eq!(talk_with(Raustigne, &mut log, done), None);
        assert_eq!(played(&talk_with(Rholont, &mut log, done)), Some(56));
        assert_eq!(played(&talk_with(Rholont, &mut log, done)), Some(57));
        log.validate().unwrap();
        // The Leafy Patch has nothing before the quest.
        assert_eq!(talk_with(LeafyPatch, &mut log, done).unwrap().page, NOTHING);
        let a = talk_with(VunkerlMarker, &mut log, done).unwrap();
        assert_eq!(a.event, Some((105, None)));
        assert!(log.accepted(BOY_AND_THE_BEAST) && log.has(Key::VunkerlHerbMemo));
        assert_eq!(played(&talk_with(VunkerlMarker, &mut log, done)), Some(110));
        assert_eq!(played(&talk_with(VunkerlMarker, &mut log, done)), Some(111));
        let a = talk_with(LeafyPatch, &mut log, done).unwrap();
        assert_eq!(a.event, Some((107, Some([2, 0, 0, 0, 0, 0, 0, 0]))));
        assert!(log.has(Key::VunkerlHerb) && log.boy_progress() == 3);
        assert_eq!(talk_with(LeafyPatch, &mut log, done).unwrap().page, NOTHING);
        assert_eq!(Log::decode(&log.encode()).unwrap(), log);
        let a = talk_with(VunkerlMarker, &mut log, done).unwrap();
        assert_eq!(
            (a.event, a.completed),
            (Some((108, None)), Some(BOY_AND_THE_BEAST))
        );
        assert!(!log.has(Key::VunkerlHerb) && !log.has(Key::VunkerlHerbMemo));
        log.validate().unwrap();
        // The Leafy Patch's parameter follows the Vana'diel hour.
        let mut morning = Log::with_completed(CLAWS_OF_THE_GRIFFON);
        morning.accepted |= 1 << BOY_AND_THE_BEAST;
        morning.san = 2;
        for (hour, p) in [(0, 0), (7, 0), (8, 1), (15, 1), (16, 2), (23, 2)] {
            let mut l = morning;
            let a = talk_with(LeafyPatch, &mut l, Held { hour, ..done }).unwrap();
            assert_eq!(
                a.event,
                Some((107, Some([p, 0, 0, 0, 0, 0, 0, 0]))),
                "{hour}"
            );
        }
        // Wrath of the Griffon.
        assert!(!log.mission_four_met());
        assert_eq!(played(&talk_with(Rholont, &mut log, done)), Some(59));
        assert!(log.accepted(WRATH_OF_THE_GRIFFON));
        assert_eq!(played(&talk_with(Rholont, &mut log, done)), Some(61));
        assert_eq!(played(&talk_with(WrathMarker, &mut log, done)), Some(204));
        assert!(!log.cobraclaw_up() && !log.cobraclaw_defeated());
        assert_eq!(played(&talk_with(WrathMarker, &mut log, done)), Some(205));
        assert!(log.cobraclaw_up());
        let up = Held {
            cobraclaw_present: true,
            ..done
        };
        assert_eq!(talk_with(WrathMarker, &mut log, up).unwrap().event, None);
        let mut left = log;
        left.cobraclaw_dismissed();
        assert_eq!(played(&talk_with(WrathMarker, &mut left, done)), Some(205));
        assert_eq!(Log::decode(&log.encode()).unwrap(), log);
        assert!(log.cobraclaw_defeated() && !log.cobraclaw_up());
        assert_eq!(played(&talk_with(WrathMarker, &mut log, done)), Some(206));
        assert_eq!(played(&talk_with(Rholont, &mut log, done)), Some(60));
        assert!(log.completed(WRATH_OF_THE_GRIFFON) && log.has(Key::MilitaryScrip));
        assert!(log.mission_four_met());
        // Wyatt pays for the scrip once.
        let a = talk_with(Wyatt, &mut log, done).unwrap();
        assert_eq!((a.event, a.gil), (Some((66, None)), SCRIP_GIL));
        assert!(!log.has(Key::MilitaryScrip));
        assert_eq!(talk_with(Wyatt, &mut log, done), None);
        log.validate().unwrap();
        assert_eq!(Log::decode(&log.encode()).unwrap(), log);
        for (zone, e) in [(80, 55), (83, 105), (82, 205), (80, 66)] {
            assert!(scenes().iter().any(|(z, ev, _)| (*z, *ev) == (zone, e)));
        }
        // The trusted verification seeds.
        let mut seed = Log::verification_seed(CLAWS_OF_THE_GRIFFON, 2).unwrap();
        assert_eq!(seed.claws_progress(), 2);
        assert_eq!(played(&talk_with(JugnerMarker, &mut seed, done)), Some(201));
        let mut seed = Log::verification_seed(WRATH_OF_THE_GRIFFON, 1).unwrap();
        assert_eq!(played(&talk_with(WrathMarker, &mut seed, done)), Some(205));
        assert!(Log::verification_seed(CLAWS_OF_THE_GRIFFON, 5).is_err());
        assert!(Log::verification_seed(STEAMED_RAMS, 0).is_err());
    }

    /// re814: Perils of the Griffon after Wrath of the Griffon and WotG
    /// mission 7, up to its acceptance; the ??? of Jugner Forest [S] it
    /// sends the character to has no owned event (210), so it stops there.
    #[test]
    fn perils_of_the_griffon_runs_to_its_acceptance_after_mission_seven() {
        use Actor::*;
        let day = 500;
        let done = Held {
            mission_two_done: true,
            day,
            ..Held::default()
        };
        let mut log = Log::verification_seed(WRATH_OF_THE_GRIFFON, 3).unwrap();
        log.complete(BOY_AND_THE_BEAST);
        // Wrath's completion sets the day wait and the must-zone.
        assert_eq!(played(&talk_with(Rholont, &mut log, done)), Some(60));
        assert!(log.perils_must_zone() && !log.perils_day_passed(day));
        log.validate().unwrap();
        assert_eq!(Log::decode(&log.encode()).unwrap(), log);
        let seven = Held {
            mission_seven_done: true,
            ..done
        };
        // Retail's requirement: nothing before mission 7 is complete.
        assert_eq!(talk_with(Rholont, &mut log, done), None);
        assert_eq!(talk_with(Daigraffeaux, &mut log, seven), None);
        // The same day, or before a zone: 49.
        assert_eq!(played(&talk_with(Rholont, &mut log, seven)), Some(49));
        let next = Held {
            day: day + 1,
            ..seven
        };
        assert_eq!(played(&talk_with(Rholont, &mut log, next)), Some(49));
        assert!(arrive(&mut log, Some(82), 80).is_none());
        assert!(!log.perils_must_zone() && log.perils_day_passed(day + 1));
        assert_eq!(played(&talk_with(Rholont, &mut log, seven)), Some(49));
        assert_eq!(played(&talk_with(Rholont, &mut log, next)), Some(629));
        assert_eq!(log.perils_progress(), 1);
        assert_eq!(played(&talk_with(Rholont, &mut log, next)), Some(630));
        assert_eq!(played(&talk_with(Rholont, &mut log, next)), Some(635));
        assert_eq!(played(&talk_with(Daigraffeaux, &mut log, next)), Some(631));
        assert_eq!(talk_with(Daigraffeaux, &mut log, next), None);
        log.validate().unwrap();
        assert_eq!(Log::decode(&log.encode()).unwrap(), log);
        let a = talk_with(Rholont, &mut log, next).unwrap();
        assert_eq!(a.event, Some((632, None)));
        assert!(log.accepted(PERILS_OF_THE_GRIFFON));
        assert_eq!(played(&talk_with(Rholont, &mut log, next)), Some(636));
        log.validate().unwrap();
        assert_eq!(Log::decode(&log.encode()).unwrap(), log);
        // Blocked: the Jugner Forest [S] ??? has no Perils step (no owned
        // 210); In a Haze of Glory and mission 8's gate stay closed.
        assert_eq!(played(&talk_with(JugnerMarker, &mut log, next)), None);
        assert!(log.accepted(PERILS_OF_THE_GRIFFON) && !log.mission_eight_met());
        // A log that completed Wrath before re814 has no wait recorded.
        let mut old = Log::verification_seed(WRATH_OF_THE_GRIFFON, 3).unwrap();
        old.complete(BOY_AND_THE_BEAST);
        old.complete(WRATH_OF_THE_GRIFFON);
        assert!(old.perils_day_passed(0) && !old.perils_must_zone());
        assert_eq!(played(&talk_with(Rholont, &mut old, seven)), Some(629));
        // The day is kept modulo 4096.
        let mut wrap = log;
        wrap.accepted &= !(1 << PERILS_OF_THE_GRIFFON);
        wrap.arm_perils(4095);
        assert!(!wrap.perils_day_passed(4095) && wrap.perils_day_passed(4096));
        for (zone, e) in [(80, 629), (80, 632), (80, 636)] {
            assert!(scenes().iter().any(|(z, ev, _)| (*z, *ev) == (zone, e)));
        }
        assert_eq!(
            quest_name(PERILS_OF_THE_GRIFFON),
            Some("Perils of the Griffon")
        );
    }

    /// re828: each offer's answer as LandSandBoat's quest scripts read it
    /// (zone work 0x1001 on the owned events).
    #[test]
    fn offers_settle_on_the_events_answer() {
        use Actor::*;
        let take = |a: &Answer| a.offer.clone().unwrap();
        // Steamed Rams: 0 enlists; "No." (1) keeps the letter, no quest.
        let mut log = Log::default();
        log.grant(Key::RedRecommendationLetter);
        let before = log;
        let offer = take(&talk(Mainchelite, &mut log).unwrap());
        assert!(log.accepted(STEAMED_RAMS));
        assert_eq!(offer.settle(0), None);
        // re833: the first decline is kept (`Option`).
        let declined = offer.settle(1).unwrap();
        assert_eq!(declined, before.with_answers(RAMS_DECLINED));
        // 13 while the parts are missing: 1 gives up and the letter returns.
        let accepted = log;
        let offer = take(&talk(Mainchelite, &mut log).unwrap());
        assert_eq!(offer.settle(0), None);
        let quit = offer.settle(1).unwrap();
        assert_eq!(quit.status(STEAMED_RAMS), Status::Available);
        assert!(quit.has(Key::RedRecommendationLetter));
        assert_eq!(log, accepted);
        // The Fighting Fourth: 1 ("I'm your man.") enlists.
        let mut log = Log::default();
        log.grant(Key::BlueRecommendationLetter);
        let before = log;
        let offer = take(&talk(Adelbrecht, &mut log).unwrap());
        assert!(log.accepted(THE_FIGHTING_FOURTH));
        assert_eq!(offer.settle(1), None);
        assert_eq!(offer.settle(0), Some(before));
        // Without a letter the recruit may still enlist with 1.
        let mut log = Log::default();
        let offer = take(&talk(Adelbrecht, &mut log).unwrap());
        assert!(!log.accepted(THE_FIGHTING_FOURTH));
        assert_eq!(offer.settle(0), None);
        let joined = offer.settle(1).unwrap();
        assert!(joined.accepted(THE_FIGHTING_FOURTH) && joined.has(Key::BattleRations));
        // 140: 1 quits, the rations go and the letter comes back.
        let mut log = joined;
        let offer = take(&talk(Adelbrecht, &mut log).unwrap());
        let quit = offer.settle(1).unwrap();
        assert_eq!(quit.status(THE_FIGHTING_FOURTH), Status::Available);
        assert!(!quit.has(Key::BattleRations) && quit.has(Key::BlueRecommendationLetter));
        // Snake on the Plains: 0 joins; 1 spends the letter; 2 nothing.
        let mut log = Log::default();
        log.grant(Key::GreenRecommendationLetter);
        let before = log;
        let offer = take(&talk(MiahRiyuh, &mut log).unwrap());
        assert_eq!(offer.settle(0), None);
        let spent = offer.settle(1).unwrap();
        assert_eq!(spent.status(SNAKE_ON_THE_PLAINS), Status::Available);
        assert!(!spent.has(Key::GreenRecommendationLetter) && spent.snake & SNAKE_LETTER != 0);
        assert_eq!(offer.settle(2), Some(before));
        // Its 104: 1 gives up and the putty is taken back.
        let offer = take(&talk(MiahRiyuh, &mut log).unwrap());
        let quit = offer.settle(1).unwrap();
        assert_eq!(quit.status(SNAKE_ON_THE_PLAINS), Status::Available);
        assert!(!quit.has(Key::ZonpaZippasAllPurposePutty));
        assert_eq!(offer.settle(0), None);
        // The Leafy Patch (107): 1 the right herb, 0 a wrong one, 2 none.
        let mut log = Log::with_completed(CLAWS_OF_THE_GRIFFON);
        log.begin(BOY_AND_THE_BEAST);
        let before = log;
        let offer = take(&talk(LeafyPatch, &mut log).unwrap());
        assert_eq!(log.boy_progress(), 3);
        assert_eq!(offer.settle(1), None);
        let wrong = offer.settle(0).unwrap();
        assert!(wrong.has(Key::VunkerlHerb) && wrong.boy_progress() == before.boy_progress());
        assert_eq!(offer.settle(2), Some(before));
        // Steps that ask nothing carry no offer.
        let mut log = Log::default();
        log.grant(Key::RedRecommendationLetter);
        assert!(talk(Randecque, &mut log).unwrap().offer.is_none());
        // re833: Randecque's letter (event 1): 0 takes it.
        let mut log = Log::default();
        let offer = take(&talk(Randecque, &mut log).unwrap());
        assert!(log.has(Key::RedRecommendationLetter));
        assert_eq!(offer.settle(0), None);
        assert_eq!(offer.settle(1), Some(Log::default()));
        // And Kalsu-Kalasu's (1) and Turbulent Storm's (7).
        for (actor, id) in [(KalsuKalasu, 1), (TurbulentStorm, 7)] {
            let mut log = Log::default();
            let a = talk(actor, &mut log).unwrap();
            assert_eq!(a.event.unwrap().0, id);
            assert!(log.used(), "{actor:?} hands its letter");
            let offer = take(&a);
            assert_eq!(offer.settle(0), None);
            assert_eq!(offer.settle(1), Some(Log::default()));
        }
    }

    /// re833: Steamed Rams' `Option`: a decline of 7 (or 10) makes
    /// Mainchelite play 8 (11) next; Randecque's event 1 is told (parameter
    /// 7) and taking his letter clears it; the bit is never in CWQ1 and a
    /// log holding only it is not used.
    #[test]
    fn a_declined_steamed_rams_plays_its_second_offer() {
        use Actor::*;
        let event = |a: &Answer| a.event.unwrap();
        let mut log = Log::default();
        log.grant(Key::RedRecommendationLetter);
        let a = talk(Mainchelite, &mut log).unwrap();
        assert_eq!(event(&a).0, 7);
        let mut log = a.offer.unwrap().settle(1).unwrap();
        assert!(log.rams_declined() && log.has(Key::RedRecommendationLetter));
        let encoded = log.encode();
        assert_eq!(encoded, log.with_answers(0).encode(), "not in CWQ1");
        assert_eq!(Log::decode(&encoded).unwrap(), log.with_answers(0));
        assert!(!Log::default().with_answers(RAMS_DECLINED).used());
        assert_eq!(Log::default().with_answers(0xff).answers(), RAMS_DECLINED);
        // Declined: 8; declined again stays declined; accepted with 0.
        let before = log;
        let a = talk(Mainchelite, &mut log).unwrap();
        assert_eq!(event(&a).0, 8);
        let offer = a.offer.unwrap();
        assert_eq!(offer.settle(1), Some(before));
        assert_eq!(offer.settle(0), None);
        assert!(log.accepted(STEAMED_RAMS) && !log.has(Key::RedRecommendationLetter));
        // Giving up (13, answer 1) clears the quest's variables.
        let quit = take_offer(&talk(Mainchelite, &mut log).unwrap(), 1);
        assert!(!quit.rams_declined() && quit.has(Key::RedRecommendationLetter));
        // Pledged: 10, then 11 after a decline.
        let mut pledged = Log {
            allegiance: ALLEGIANCE_SAN_DORIA,
            ..Log::default()
        };
        let a = talk(Mainchelite, &mut pledged).unwrap();
        assert_eq!(event(&a).0, 10);
        let mut pledged = a.offer.unwrap().settle(1).unwrap();
        assert_eq!(event(&talk(Mainchelite, &mut pledged).unwrap()).0, 11);
        // Randecque tells his event 1 of the decline and clears it.
        let mut letterless = Log::default().with_answers(RAMS_DECLINED);
        let a = talk(Randecque, &mut letterless).unwrap();
        assert_eq!(a.event, Some((1, Some([0, 0, 0, 0, 0, 0, 0, 1]))));
        assert!(!letterless.rams_declined() && letterless.has(Key::RedRecommendationLetter));
        let mut fresh = Log::default();
        let a = talk(Randecque, &mut fresh).unwrap();
        assert_eq!(a.event, Some((1, Some([0; 8]))));
    }
    fn take_offer(a: &Answer, option: i32) -> Log {
        a.offer.as_ref().unwrap().settle(option).unwrap()
    }

    #[test]
    fn the_san_doria_chain_runs_from_the_letter_to_claws_of_the_griffon() {
        use Actor::*;
        let mut log = Log::default();
        let h = Held::default();
        // Nothing before the letter.
        assert_eq!(played(&talk(Mainchelite, &mut log)), Some(15));
        assert_eq!(talk(Louxiard, &mut log), None);
        assert_eq!(talk(RonfaureMarker(0), &mut log).unwrap().page, NOTHING);
        assert!(!log.used());
        // Randecque's letter (Garlaige Citadel [S]).
        assert_eq!(played(&talk(Randecque, &mut log)), Some(1));
        assert!(log.has(Key::RedRecommendationLetter));
        assert_eq!(played(&talk(Randecque, &mut log)), Some(2));
        // Steamed Rams: Mainchelite takes the letter (7).
        assert_eq!(played(&talk(Mainchelite, &mut log)), Some(7));
        assert!(log.accepted(STEAMED_RAMS) && !log.has(Key::RedRecommendationLetter));
        assert_eq!(played(&talk(Mainchelite, &mut log)), Some(13));
        // Snake on the Plains is refused while Steamed Rams runs.
        assert_eq!(played(&talk(MiahRiyuh, &mut log)), Some(122));
        // The three ??? of East Ronfaure [S].
        for (i, e) in [(0, 1), (1, 2), (2, 3)] {
            assert_eq!(played(&talk(RonfaureMarker(i), &mut log)), Some(e));
            assert_eq!(talk(RonfaureMarker(i), &mut log).unwrap().page, NOTHING);
        }
        assert_eq!(Log::decode(&log.encode()).unwrap(), log);
        let a = talk(Mainchelite, &mut log).unwrap();
        assert_eq!(
            (a.event, a.completed),
            (Some((12, None)), Some(STEAMED_RAMS))
        );
        assert_eq!(log.allegiance(), ALLEGIANCE_SAN_DORIA);
        assert!(log.has(Key::BronzeRibbonOfService) && log.first_quest_done());
        assert!(!log.has(Key::CharredPropeller) && !log.has(Key::OxidizedPlate));
        assert_eq!(played(&talk(Mainchelite, &mut log)), Some(5));
        assert_eq!(talk(Randecque, &mut log), None);
        // Gifts of the Griffon: Louxiard 21, a zone, 22; Rholont 23.
        assert_eq!(played(&talk(Louxiard, &mut log)), Some(21));
        assert_eq!(talk(Louxiard, &mut log), None);
        assert_eq!(talk(Rholont, &mut log), None);
        assert_eq!(arrive(&mut log, Some(80), 81), None);
        assert_eq!(played(&talk(Louxiard, &mut log)), Some(22));
        log.validate().unwrap();
        let a = talk_with(Rholont, &mut log, h).unwrap();
        assert_eq!(a.event, Some((23, None)));
        assert_eq!(a.give, Some((Item::PlumeDor, PLUMES)));
        assert!(log.accepted(GIFTS_OF_THE_GRIFFON));
        // Without a plume a trader does nothing; Rholont asks for patience
        // (the conquest tally's replacement is not served).
        assert_eq!(talk_with(PlumeTrader(0), &mut log, h), None);
        let mut lost = log;
        assert_eq!(played(&talk_with(Rholont, &mut lost, h)), Some(34));
        assert_eq!(played(&talk_with(Rholont, &mut lost, h)), Some(46));
        lost.validate().unwrap();
        // The seven trades (25-31); each Griffon takes one plume once.
        let mut plumes = PLUMES;
        assert_eq!(
            played(&talk_with(Rholont, &mut log, held(plumes, 0, 0))),
            Some(33)
        );
        for bit in [0u8, 1, 2, 3, 4, 5, 6] {
            let who = if bit == 1 { Louxiard } else { PlumeTrader(bit) };
            let a = talk_with(who, &mut log, held(plumes, 0, 0)).unwrap();
            assert_eq!(a.event, Some((25 + u16::from(bit), None)));
            assert_eq!(a.take, Some((Item::PlumeDor, 1)));
            plumes -= 1;
            if bit != 1 {
                assert_eq!(talk_with(who, &mut log, held(plumes.max(1), 0, 0)), None);
            }
        }
        assert_eq!(log.plumes_traded(), 0x7f);
        assert_eq!(Log::decode(&log.encode()).unwrap(), log);
        let a = talk_with(Rholont, &mut log, held(0, 0, 41)).unwrap();
        assert_eq!(
            (a.event, a.completed),
            (Some((24, None)), Some(GIFTS_OF_THE_GRIFFON))
        );
        log.validate().unwrap();
        // Claws of the Griffon waits for the next Vana'diel day.
        assert!(!log.claws_ready(41));
        assert_eq!(talk_with(Rholont, &mut log, held(0, 0, 41)), None);
        assert!(log.claws_ready(42));
        assert_eq!(
            played(&talk_with(Rholont, &mut log, held(0, 0, 42))),
            Some(47)
        );
        assert!(log.accepted(CLAWS_OF_THE_GRIFFON));
        assert_eq!(played(&talk(Rholont, &mut log)), Some(50));
        assert_eq!(played(&talk(Rholont, &mut log)), Some(49));
        assert_eq!(arrive(&mut log, Some(80), 230), None);
        assert_eq!(played(&talk(Rholont, &mut log)), Some(48));
        assert_eq!(log.claws_progress(), 1);
        // Jugner Forest [S] from anywhere but East Ronfaure [S]: nothing.
        assert_eq!(arrive(&mut log, Some(84), 82), None);
        assert_eq!(
            arrive(&mut log, Some(81), 82).unwrap().event,
            Some((200, None))
        );
        assert_eq!(played(&talk(JugnerMarker, &mut log)), Some(201));
        assert!(!log.dradzad_up() && !log.dradzad_defeated());
        assert_eq!(played(&talk(JugnerMarker, &mut log)), Some(202));
        assert!(log.dradzad_up());
        // re807: while he is up the ??? has nothing; dismissed, it calls
        // him again.
        let up = Held {
            dradzad_present: true,
            ..Held::default()
        };
        assert_eq!(talk_with(JugnerMarker, &mut log, up).unwrap().page, NOTHING);
        let mut left = log;
        left.dradzad_dismissed();
        assert!(!left.dradzad_up());
        assert_eq!(played(&talk(JugnerMarker, &mut left)), Some(202));
        assert_eq!(left, log);
        assert_eq!(Log::decode(&log.encode()).unwrap(), log);
        assert!(log.dradzad_defeated() && !log.dradzad_up() && !log.dradzad_defeated());
        assert!(!log.mission_two_met());
        let a = talk(JugnerMarker, &mut log).unwrap();
        assert_eq!(
            (a.event, a.completed),
            (Some((203, None)), Some(CLAWS_OF_THE_GRIFFON))
        );
        assert!(log.mission_two_met());
        log.validate().unwrap();
        assert_eq!(Log::decode(&log.encode()).unwrap(), log);
        for (zone, e, _) in [
            (GARLAIGE_CITADEL_S, 1, ()),
            (SOUTHERN_SAN_DORIA_S, 624, ()),
            (SOUTHERN_SAN_DORIA_S, 31, ()),
            (JUGNER_FOREST_S, 202, ()),
        ] {
            assert!(scenes().iter().any(|s| (s.0, s.1) == (zone, e)));
        }
    }

    #[test]
    fn a_pledged_character_takes_steamed_rams_without_the_letter() {
        use Actor::*;
        let mut log = Log::with_completed(SNAKE_ON_THE_PLAINS);
        log.allegiance = ALLEGIANCE_WINDURST;
        assert_eq!(played(&talk(Randecque, &mut log)), Some(12));
        assert_eq!(played(&talk(Mainchelite, &mut log)), Some(10));
        assert_eq!(played(&talk(Mainchelite, &mut log)), Some(14));
        for i in 0..3 {
            talk(RonfaureMarker(i), &mut log).unwrap();
        }
        assert_eq!(played(&talk(Mainchelite, &mut log)), Some(624));
        assert_eq!(log.allegiance(), ALLEGIANCE_SAN_DORIA);
        assert!(!log.has(Key::BronzeRibbonOfService));
    }

    #[test]
    fn the_bastok_chain_runs_from_the_letter_to_fires_of_discontent() {
        use Actor::*;
        let mut log = Log::default();
        assert_eq!(talk(Engelhart, &mut log), None);
        assert_eq!(talk(Barricade, &mut log).unwrap().page, NOTHING);
        assert_eq!(
            talk(Adelbrecht, &mut log).unwrap().event,
            Some((139, Some([1, 23, 0, 0, 0, 0, 0, 0])))
        );
        assert!(!log.used());
        // Turbulent Storm's letter (The Eldieme Necropolis [S]).
        assert_eq!(played(&talk(TurbulentStorm, &mut log)), Some(7));
        assert_eq!(played(&talk(TurbulentStorm, &mut log)), Some(8));
        // Better Part of Valor waits for a first nation quest.
        assert_eq!(arrive(&mut log, Some(87), 88), None);
        // The Fighting Fourth.
        assert_eq!(
            talk(Adelbrecht, &mut log).unwrap().event,
            Some((139, Some([0; 8])))
        );
        assert!(log.accepted(THE_FIGHTING_FOURTH) && log.has(Key::BattleRations));
        assert_eq!(played(&talk(Adelbrecht, &mut log)), Some(140));
        assert_eq!(talk(Roderich, &mut log), None);
        assert_eq!(played(&talk(Gebhardt, &mut log)), Some(102));
        assert!(!log.has(Key::BattleRations));
        assert_eq!(played(&talk(Gebhardt, &mut log)), Some(103));
        assert_eq!(played(&talk(Roderich, &mut log)), Some(104));
        assert_eq!(played(&talk(Roderich, &mut log)), Some(105));
        assert_eq!(played(&talk(Gebhardt, &mut log)), Some(107));
        assert_eq!(played(&talk(Barricade, &mut log)), Some(106));
        assert_eq!(Log::decode(&log.encode()).unwrap(), log);
        let a = talk(Adelbrecht, &mut log).unwrap();
        assert_eq!(
            (a.event, a.completed),
            (Some((143, None)), Some(THE_FIGHTING_FOURTH))
        );
        assert_eq!(log.allegiance(), ALLEGIANCE_BASTOK);
        assert!(log.has(Key::BronzeRibbonOfService));
        assert_eq!(played(&talk(Adelbrecht, &mut log)), Some(162));
        assert_eq!(played(&talk(TurbulentStorm, &mut log)), Some(9));
        assert_eq!(played(&talk(Gebhardt, &mut log)), Some(108));
        assert_eq!(played(&talk(Roderich, &mut log)), Some(109));
        // Better Part of Valor: North Gustaberg [S] from Bastok Markets [S].
        assert_eq!(arrive(&mut log, Some(88), 88), None);
        assert_eq!(
            arrive(&mut log, Some(87), 88).unwrap().event,
            Some((1, None))
        );
        assert!(log.accepted(BETTER_PART_OF_VALOR) && log.has(Key::ClumpOfAnimalHair));
        assert_eq!(arrive(&mut log, Some(87), 88), None);
        assert_eq!(played(&talk(Engelhart, &mut log)), Some(116));
        assert_eq!(played(&talk(Engelhart, &mut log)), Some(117));
        assert_eq!(
            talk(GustabergMarker, &mut log).unwrap().event,
            Some((3, Some([1, 0, 0, 0, 0, 0, 0, 0])))
        );
        assert_eq!(played(&talk(Leadavox, &mut log)), Some(101));
        assert_eq!(played(&talk(Leadavox, &mut log)), Some(102));
        let a = talk_with(Leadavox, &mut log, held(0, 1, 0)).unwrap();
        assert_eq!(a.event, Some((103, None)));
        assert_eq!(a.take, Some((Item::GnoleClaw, 1)));
        assert!(log.has(Key::Xhifhut));
        assert_eq!(Log::decode(&log.encode()).unwrap(), log);
        let a = talk(Engelhart, &mut log).unwrap();
        assert_eq!(
            (a.event, a.completed, a.gil),
            (Some((118, None)), Some(BETTER_PART_OF_VALOR), VALOR_GIL)
        );
        assert!(log.has(Key::WarningLetter) && !log.has(Key::Xhifhut));
        // Fires of Discontent.
        assert_eq!(played(&talk(Engelhart, &mut log)), Some(120));
        assert_eq!(
            talk(IronEater, &mut log).map(|a| a.event),
            Some(Some((957, None)))
        );
        assert_eq!(played(&talk(Engelhart, &mut log)), Some(121));
        assert_eq!(played(&talk(Pagdako, &mut log)), Some(122));
        assert_eq!(played(&talk(Pagdako, &mut log)), Some(123));
        assert_eq!(played(&talk(IronEater, &mut log)), Some(956));
        assert_eq!(played(&talk(Engelhart, &mut log)), Some(124));
        assert_eq!(played(&talk(Engelhart, &mut log)), Some(125));
        assert_eq!(played(&talk(GraubergMarker, &mut log)), Some(11));
        assert_eq!(played(&talk(Engelhart, &mut log)), Some(126));
        assert_eq!(played(&talk(GentleTiger, &mut log)), Some(160));
        assert_eq!(played(&talk(GentleTiger, &mut log)), Some(161));
        assert!(!log.mission_two_met());
        assert_eq!(Log::decode(&log.encode()).unwrap(), log);
        let a = talk(Engelhart, &mut log).unwrap();
        assert_eq!(
            (a.event, a.completed, a.gil),
            (Some((164, None)), Some(FIRES_OF_DISCONTENT), VALOR_GIL)
        );
        assert!(log.mission_two_met());
        assert_eq!(played(&talk(Engelhart, &mut log)), Some(165));
        assert_eq!(talk(IronEater, &mut log), None);
        log.validate().unwrap();
        assert_eq!(Log::decode(&log.encode()).unwrap(), log);
    }

    /// re813: Light in the Darkness up to its Corroded Door (the Ruhotz
    /// Silvermines instance behind it is not served).
    #[test]
    fn light_in_the_darkness_runs_to_the_corroded_door() {
        use Actor::*;
        let mut log = Log::with_completed(THE_FIGHTING_FOURTH);
        log.begin(FIRES_OF_DISCONTENT);
        log.complete(FIRES_OF_DISCONTENT);
        log.allegiance = ALLEGIANCE_BASTOK;
        let mission_two = Held {
            mission_two_done: true,
            ..Held::default()
        };
        let with = |gil| Held { gil, ..mission_two };
        // Retail's requirements: WotG mission 2 complete.
        assert_eq!(talk(GentleTiger, &mut log), None);
        assert_eq!(log.status(LIGHT_IN_THE_DARKNESS), Status::Available);
        let a = talk_with(GentleTiger, &mut log, mission_two).unwrap();
        assert_eq!(a.event, Some((16, None)));
        assert!(log.accepted(LIGHT_IN_THE_DARKNESS));
        assert_eq!(played(&talk(GentleTiger, &mut log)), Some(17));
        assert_eq!(played(&talk(Engelhart, &mut log)), Some(18));
        assert_eq!(talk(Blatherix, &mut log), None);
        assert_eq!(played(&talk(Pagdako, &mut log)), Some(19));
        assert_eq!(played(&talk(Pagdako, &mut log)), Some(20));
        assert_eq!(played(&talk(Blatherix, &mut log)), Some(21));
        // The gil trade: 22 without 5,000 gil, 23 with it (paid).
        let a = talk_with(Blatherix, &mut log, with(4999)).unwrap();
        assert_eq!((a.event, a.cost), (Some((22, None)), 0));
        assert!(!log.mine_shaft_key());
        let a = talk_with(Blatherix, &mut log, with(6000)).unwrap();
        assert_eq!((a.event, a.cost), (Some((23, None)), MINE_SHAFT_KEY_GIL));
        assert!(log.mine_shaft_key());
        assert_eq!(played(&talk(Blatherix, &mut log)), Some(24));
        // The Corroded Door before the mine-shaft scene: nothing.
        assert_eq!(talk(CorrodedDoor, &mut log).unwrap().page, NOTHING);
        // Pashhow Marshlands [S] from Grauberg [S] only.
        assert_eq!(
            arrive(&mut log, Some(NORTH_GUSTABERG_S), PASHHOW_MARSHLANDS_S),
            None
        );
        let a = arrive(&mut log, Some(GRAUBERG_S), PASHHOW_MARSHLANDS_S).unwrap();
        assert_eq!(a.event, Some((901, None)));
        assert_eq!(log.light_progress(), LIGHT_LAST);
        assert_eq!(
            arrive(&mut log, Some(GRAUBERG_S), PASHHOW_MARSHLANDS_S),
            None
        );
        // The door now leads into the instance the engine does not serve:
        // the quest stays accepted and Burden of Suspicion closed.
        let a = talk(CorrodedDoor, &mut log).unwrap();
        assert_eq!((a.event, a.page.as_str()), (None, CORRODED_DOOR_INSTANCE));
        assert!(log.accepted(LIGHT_IN_THE_DARKNESS) && !log.mission_four_met());
        log.validate().unwrap();
        let bytes = log.encode();
        assert_eq!(bytes[46] >> 5, LIGHT_LAST);
        assert_eq!(Log::decode(&bytes).unwrap(), log);
        // Progress past 4 (re842: the instance's 5-7) decodes in this
        // build, but the record never holds it (v118 refuses it: the
        // extension keeps it, [`Log::recorded`]); without the quest it is
        // refused.
        let mut t = bytes;
        t[46] = (t[46] & 0x1f) | (5 << 5);
        let past = Log::decode(&t).unwrap();
        assert_eq!(past.light_progress(), 5);
        assert_eq!(past.encode()[46] >> 5, LIGHT_LAST);
        let mut fresh = Log::with_completed(FIRES_OF_DISCONTENT);
        fresh.bastok = 1 << 5;
        assert!(fresh.validate().is_err());
        assert!(crate::crystal_war::scenes().contains(&(PASHHOW_MARSHLANDS_S, 901, [0; 8])));
    }

    #[test]
    fn the_gnole_claw_is_on_the_auction_and_the_plumes_are_not() {
        // re806: LandSandBoat's item_basic rows: the Gnole Claw is an
        // auction item (the engine's Auction House stands in for the other
        // players who sell it), the Plume d'Or is EX (Rholont's only).
        let claw = crate::lsb_shops::value(Item::GnoleClaw).unwrap();
        assert!(claw.auctionable() && claw.stack == 12);
        let plume = crate::lsb_shops::value(Item::PlumeDor).unwrap();
        assert!(!plume.auctionable() && plume.stack == 12);
        let mut bag = crate::inventory::Bag::default();
        assert!(bag.add(Item::PlumeDor, PLUMES) && !bag.add(Item::PlumeDor, 6));
    }

    #[test]
    fn the_extended_record_refuses_inconsistent_chain_state() {
        // A Fighting Fourth progress with Better Part of Valor's beside it
        // round-trips; the two Bastok quests of one field may not overlap.
        let mut log = Log::with_completed(SNAKE_ON_THE_PLAINS);
        log.begin(THE_FIGHTING_FOURTH);
        log.set_fourth_progress(2);
        log.begin(BETTER_PART_OF_VALOR);
        log.set_valor_progress(3);
        log.grant(Key::WarningLetter);
        let bytes = log.encode();
        assert_eq!((bytes[46], bytes[47]), (0x0e, 0x10));
        assert_eq!(Log::decode(&bytes).unwrap(), log);
        let mut both = log;
        both.accepted |= 1 << FIRES_OF_DISCONTENT;
        assert!(both.validate().is_err());
        let mut over = log;
        over.set_valor_progress(5);
        assert!(over.validate().is_err());
        // Claws of the Griffon's Orc called only at progress 3.
        let mut claws = Log::with_completed(GIFTS_OF_THE_GRIFFON);
        claws.begin(CLAWS_OF_THE_GRIFFON);
        claws.san = CLAWS_CALLED | 2;
        assert!(claws.validate().is_err());
        claws.san = CLAWS_CALLED | 3;
        claws.validate().unwrap();
        claws.san = 5;
        assert!(claws.validate().is_err());
        // Gifts' pre-quest progress needs a first nation quest.
        let mut gifts = Log {
            san: 1,
            ..Log::default()
        };
        assert!(gifts.validate().is_err());
        gifts.completed |= 1 << THE_FIGHTING_FOURTH;
        gifts.validate().unwrap();
        gifts.san = 3;
        assert!(gifts.validate().is_err());
        // The day stamp wraps: a later day within half the range is ready.
        let mut stamp = Log::with_completed(GIFTS_OF_THE_GRIFFON);
        stamp.san = 0xffff;
        assert!(stamp.claws_ready(0x1_0000) && !stamp.claws_ready(0xffff));
        stamp.validate().unwrap();
        // re807: a completed Claws of the Griffon holds only Boy and the
        // Beast's pre-quest progress (0-2), then Boy's and Wrath of the
        // Griffon's variables while they run.
        let mut done = Log::with_completed(CLAWS_OF_THE_GRIFFON);
        done.san = 2;
        done.validate().unwrap();
        for bad in [3, 4, 8] {
            done.san = bad;
            assert!(done.validate().is_err(), "{bad}");
        }
        let mut boy = Log::with_completed(CLAWS_OF_THE_GRIFFON);
        boy.accepted |= 1 << BOY_AND_THE_BEAST;
        assert!(boy.validate().is_err());
        boy.san = 2 | BOY_OPTION;
        boy.validate().unwrap();
        // Boy and the Beast and Wrath of the Griffon follow Claws.
        let mut early = Log::default();
        early.accepted |= 1 << BOY_AND_THE_BEAST;
        early.san = 2;
        assert!(early.validate().is_err());
        let mut wrath = Log::with_completed(CLAWS_OF_THE_GRIFFON);
        wrath.completed |= 1 << BOY_AND_THE_BEAST;
        wrath.accepted |= 1 << WRATH_OF_THE_GRIFFON;
        wrath.san = 2 | WRATH_CALLED;
        assert!(wrath.validate().is_err());
        wrath.san = 1 | WRATH_CALLED;
        wrath.validate().unwrap();
        wrath.completed |= 1 << WRATH_OF_THE_GRIFFON;
        wrath.accepted = 0;
        // re814: after Wrath of the Griffon the bits are Perils of the
        // Griffon's (its progress, must-zone, wait and day); a day without
        // the wait is refused, as are variables once Perils has begun.
        wrath.san = 1 | WRATH_CALLED;
        wrath.validate().unwrap();
        wrath.san = 0x0010;
        assert!(wrath.validate().is_err());
        wrath.san = 0;
        wrath.validate().unwrap();
        let mut perils = wrath;
        perils.accepted |= 1 << PERILS_OF_THE_GRIFFON;
        perils.validate().unwrap();
        perils.san = 1;
        assert!(perils.validate().is_err());
        // Perils before Wrath is refused; re842: complete it is valid here
        // but never recorded as such (v118 refuses it).
        let mut early = Log::with_completed(CLAWS_OF_THE_GRIFFON);
        early.accepted |= 1 << PERILS_OF_THE_GRIFFON;
        assert!(early.validate().is_err());
        let mut done = wrath;
        done.completed |= 1 << PERILS_OF_THE_GRIFFON;
        done.validate().unwrap();
        assert!(done.recorded().accepted(PERILS_OF_THE_GRIFFON));
        // In a Haze of Glory needs Perils complete.
        let mut haze = perils;
        haze.san = 0;
        haze.accepted |= 1 << IN_A_HAZE_OF_GLORY;
        assert!(haze.validate().is_err());
    }

    #[test]
    fn the_record_is_canonical_and_refuses_tampering() {
        assert_eq!(Log::default().encode(), [0; RECORD_SIZE]);
        assert_eq!(Log::decode(&[0; RECORD_SIZE]).unwrap(), Log::default());
        let mut log = Log::default();
        log.grant(Key::GreenRecommendationLetter);
        let bytes = log.encode();
        assert_eq!(&bytes[..4], b"CWQ1");
        assert_eq!(Log::decode(&bytes).unwrap(), log);
        for (at, v) in [
            (0, b'X'),
            (4, 2),
            (40, 4),
            (42, 0x01),
            (43, 0x01),
            // re806: the San d'Oria and Bastok chains' variables without
            // their quests (re807: key bits 13-15 are Boy and the Beast's
            // and Wrath of the Griffon's key items; no key bit is unknown).
            (44, 0x01),
            (46, 0x01),
            (46, 0x04),
            (46, 0x20),
        ] {
            let mut t = bytes;
            t[at] = v;
            assert!(Log::decode(&t).is_err(), "{at}");
        }
        // Both accepted and complete.
        let mut t = Log::with_completed(SNAKE_ON_THE_PLAINS).encode();
        t[8 + 1] |= 1; // accepted bit 8
        assert!(Log::decode(&t).is_err());
        let mut empty = [0; RECORD_SIZE];
        empty[..4].copy_from_slice(b"CWQ1");
        empty[4] = 1;
        assert!(Log::decode(&empty).is_err());
        assert!(Log::decode(&[0; RECORD_SIZE - 1]).is_err());
        assert_eq!(markers(WINDURST_WATERS_S).count(), 1);
        assert_eq!(markers(WEST_SARUTABARUTA_S).count(), 4);
        assert_eq!(markers(FORT_KARUGO_NARUGO_S).count(), 1);
        assert_eq!(markers(CRAWLERS_NEST_S).count(), 0);
        // re847: and East Ronfaure [S]'s Logging Point.
        assert_eq!(markers(EAST_RONFAURE_S).count(), 4);
        // re807: and the ??? of Wrath of the Griffon; Vunkerl Inlet [S]'s two.
        // re847: Jugner's Logging Point, Felled Trees, Overgrown Mushrooms and
        // Mossy Stump; Vunkerl's Toppled Cressets and Underbrush.
        assert_eq!(markers(JUGNER_FOREST_S).count(), 6);
        // re906: Vunkerl's ??? and Beastman Ensign; North Gustaberg's
        // Monument, Stonehoused Adit and Solitary Ant; The Eldieme
        // Necropolis's Sarcophagus and Red Axe.
        assert_eq!(markers(VUNKERL_INLET_S).count(), 7);
        assert_eq!(markers(NORTH_GUSTABERG_S).count(), 5);
        assert_eq!(markers(ELDIEME_NECROPOLIS_S).count(), 2);
        assert_eq!(markers(GRAUBERG_S).count(), 1);
        // re847: and the Tree Hollow and the Well.
        assert_eq!(markers(SOUTHERN_SAN_DORIA_S).count(), 4);
        // Each actor's row is unique and in its zone.
        for (i, r) in ROWS.iter().enumerate() {
            assert!(ROWS[..i].iter().all(|o| o.id != r.id));
            assert_eq!(((r.id >> 12) & 0xfff) as u16, r.zone);
            assert_eq!(actor(r.zone, r.id), Some(r.actor));
        }
    }

    /// What v117 and v118 check of CWQ1 (their `validate`, which this
    /// build's tightened only where re842 adds state): the recorded log
    /// never holds Perils of the Griffon complete, In a Haze of Glory, a
    /// Light in the Darkness progress past 4, or any re842 field.
    fn v118_reads(log: Log) {
        let r = Log::decode(&log.encode()).unwrap();
        assert!(!r.completed(PERILS_OF_THE_GRIFFON));
        assert_eq!(r.status(IN_A_HAZE_OF_GLORY), Status::Available);
        assert!(r.light_progress() <= LIGHT_LAST);
        assert!(!r.completed(LIGHT_IN_THE_DARKNESS));
        assert_eq!((r.haze_prog, r.haze_day, r.story), (0, 0, 0));
        assert_eq!(r, log.recorded());
        // The extension gives the log back, onto exactly that record
        // (re847: but The Price of Valor's wait, which `.extras` keeps).
        let back = match log.extension() {
            Some(ext) => r.with_extension(ext),
            None => r,
        };
        assert_eq!(back, log.without_valor());
    }

    /// re842: Perils of the Griffon completes (the ???'s ENGINE-AUTHORED
    /// stand-in for 82/210, Rholont's 633), then In a Haze of Glory to its
    /// completion opens WotG mission 8's gate; every step stays readable
    /// by v118.
    #[test]
    fn perils_and_in_a_haze_of_glory_open_mission_eights_gate() {
        use Actor::*;
        let mut log = Log::story_seed(PERILS_OF_THE_GRIFFON, 0).unwrap();
        let held = Held {
            mission_seven_done: true,
            hour: 10,
            day: 200,
            ..Held::default()
        };
        v118_reads(log);
        let a = talk_with(Rholont, &mut log, held).unwrap();
        assert_eq!(a.event, Some((636, None)));
        let a = talk_with(JugnerMarker, &mut log, held).unwrap();
        assert_eq!((a.event, a.page.as_str()), (None, WARMACHINE_STAND_IN));
        assert!(log.warmachine_body());
        v118_reads(log);
        // The ??? has nothing more for Perils (Claws is long done).
        assert_eq!(
            talk_with(JugnerMarker, &mut log, held).unwrap().page,
            NOTHING
        );
        let a = talk_with(Rholont, &mut log, held).unwrap();
        assert_eq!(
            (a.event, a.completed),
            (Some((633, None)), Some(PERILS_OF_THE_GRIFFON))
        );
        assert!(a.page.contains("Obtained: Elixir."));
        assert_eq!(a.give, Some((Item::Elixir, 1)));
        assert!(log.completed(PERILS_OF_THE_GRIFFON) && !log.warmachine_body());
        v118_reads(log);
        assert!(!log.mission_eight_met());
        // In a Haze of Glory.
        assert_eq!(
            talk_with(Rholont, &mut log, held).unwrap().event,
            Some((637, None))
        );
        assert_eq!(talk_with(WoodenCrates, &mut log, held), None);
        let a = talk_with(Diordinne, &mut log, held).unwrap();
        assert_eq!(a.event, Some((31, None)));
        assert!(log.accepted(IN_A_HAZE_OF_GLORY) && log.shelter_key());
        v118_reads(log);
        assert_eq!(
            talk_with(Diordinne, &mut log, held).unwrap().event,
            Some((37, None))
        );
        assert_eq!(talk_with(Diordinne, &mut log, held), None);
        assert_eq!(
            talk_with(WoodenCrates, &mut log, held).unwrap().event,
            Some((32, None))
        );
        assert_eq!(log.haze_progress(), 1);
        assert_eq!(talk_with(WoodenCrates, &mut log, held), None);
        // The battle lost once: the key spent, the spare the next day.
        let mut lost = log;
        assert!(lost.enter_haze_instance() && !lost.shelter_key());
        assert!(!lost.enter_haze_instance());
        assert_eq!(
            talk_with(Diordinne, &mut lost, held).unwrap().event,
            Some((34, None))
        );
        v118_reads(lost);
        assert_eq!(
            talk_with(Diordinne, &mut lost, held).unwrap().event,
            Some((35, None))
        );
        let next = Held { day: 201, ..held };
        assert_eq!(
            talk_with(Diordinne, &mut lost, next).unwrap().event,
            Some((36, None))
        );
        assert!(lost.shelter_key());
        // Won: `Prog` 2, the citadel's 33 (`Prog` 3), Rholont after 18:00.
        assert!(log.enter_haze_instance() && log.haze_instance_won());
        assert_eq!(log.haze_progress(), 2);
        assert_eq!(
            arrive(&mut log, Some(GHOYUS_REVERIE), GARLAIGE_CITADEL_S)
                .unwrap()
                .event,
            Some((33, None))
        );
        v118_reads(log);
        assert_eq!(
            talk_with(Rholont, &mut log, held).unwrap().event,
            Some((81, None))
        );
        let night = Held { hour: 19, ..held };
        let a = talk_with(Rholont, &mut log, night).unwrap();
        assert_eq!(
            (a.event, a.completed),
            (Some((82, None)), Some(IN_A_HAZE_OF_GLORY))
        );
        assert!(log.mission_eight_met());
        log.validate().unwrap();
        v118_reads(log);
        // re847: then The Price of Valor's wait (49).
        assert_eq!(
            talk_with(Rholont, &mut log, night).unwrap().event,
            Some((49, None))
        );
        // The extension refuses damage and foreign records.
        let ext = log.extension().unwrap();
        let r = log.recorded();
        let mut bad = ext;
        bad[0] |= 0x80;
        assert_eq!(r.with_extension(bad), r);
        assert_eq!(log.with_extension(ext), log);
        assert_eq!(Log::default().with_extension(ext), Log::default());
    }

    /// re842: Light in the Darkness through its instance to Gentle Tiger,
    /// and the replacement key after a lost instance.
    #[test]
    fn light_in_the_darkness_completes_after_its_instance() {
        use Actor::*;
        let mut log = Log::story_seed(LIGHT_IN_THE_DARKNESS, 4).unwrap();
        let held = Held {
            mission_two_done: true,
            ..Held::default()
        };
        assert!(log.mine_shaft_key());
        assert_eq!(
            talk(CorrodedDoor, &mut log).unwrap().page,
            CORRODED_DOOR_INSTANCE
        );
        // Entered and left without the win: progress 7, no key.
        let mut lost = log;
        assert_eq!(lost.enter_light_instance().unwrap().event, Some((4, None)));
        assert!(lost.light_entered() && !lost.mine_shaft_key());
        v118_reads(lost);
        assert!(arrive(&mut lost, Some(RUHOTZ_SILVERMINES), PASHHOW_MARSHLANDS_S).is_none());
        assert_eq!(lost.light_progress(), LIGHT_MAX);
        assert_eq!(
            talk(CorrodedDoor, &mut lost).unwrap().page,
            CORRODED_DOOR_NO_KEY
        );
        v118_reads(lost);
        assert_eq!(
            talk_with(Blatherix, &mut lost, held).unwrap().event,
            Some((25, None))
        );
        let rich = Held { gil: 1000, ..held };
        let a = talk_with(Blatherix, &mut lost, rich).unwrap();
        assert_eq!(
            (a.event, a.cost),
            (Some((23, None)), MINE_SHAFT_KEY_AGAIN_GIL)
        );
        assert!(lost.mine_shaft_key());
        assert!(lost.enter_light_instance().is_some() && lost.light_instance_won());
        assert_eq!(lost.light_progress(), 5);
        // Won: 902 back in the marshlands (progress 6), Gentle Tiger's 27.
        assert!(log.enter_light_instance().is_some() && log.light_instance_won());
        v118_reads(log);
        assert_eq!(
            arrive(&mut log, Some(RUHOTZ_SILVERMINES), PASHHOW_MARSHLANDS_S)
                .unwrap()
                .event,
            Some((902, None))
        );
        assert_eq!(log.light_progress(), 6);
        let a = talk_with(GentleTiger, &mut log, held).unwrap();
        assert_eq!(
            (a.event, a.completed),
            (Some((27, None)), Some(LIGHT_IN_THE_DARKNESS))
        );
        assert!(log.completed(LIGHT_IN_THE_DARKNESS));
        v118_reads(log);
    }

    /// re847: what v118/v119 read of a log with the two quests (CWQ1 and
    /// the `.coalition` extension never hold them), and the log back with
    /// the `.extras` story.
    fn v119_reads(log: Log) {
        let r = Log::decode(&log.encode()).unwrap();
        assert_eq!(r.status(THE_PRICE_OF_VALOR), Status::Available);
        assert_eq!(r.status(BONDS_THAT_NEVER_DIE), Status::Available);
        assert_eq!(r.valor, [0; VALOR_SIZE]);
        assert_eq!(r, log.recorded());
        let older = match log.extension() {
            Some(ext) => r.with_extension(ext),
            None => r,
        };
        assert_eq!(older.valor_story(), None);
        let back = match log.valor_story() {
            Some(b) => older.with_valor_story(b),
            None => older,
        };
        assert_eq!(back, log);
    }

    /// re847: The Price of Valor and Bonds That Never Die from In a Haze of
    /// Glory's completion to WotG mission 15's gate, every step readable by
    /// v118/v119 and given back by `.extras`.
    #[test]
    fn the_price_of_valor_and_bonds_that_never_die_meet_mission_fifteens_gate() {
        use Actor::*;
        let mut log = Log::story_seed(IN_A_HAZE_OF_GLORY, 3).unwrap();
        let mut held = Held {
            mission_seven_done: true,
            hour: 19,
            day: 300,
            ..Held::default()
        };
        // In a Haze of Glory completes: The Price of Valor waits a day and a
        // zoning (49).
        let a = talk_with(Rholont, &mut log, held).unwrap();
        assert_eq!(a.completed, Some(IN_A_HAZE_OF_GLORY));
        v119_reads(log);
        assert_eq!(
            talk_with(Rholont, &mut log, held).unwrap().event,
            Some((49, None))
        );
        log.zoned();
        assert_eq!(
            talk_with(Rholont, &mut log, held).unwrap().event,
            Some((49, None))
        );
        held.day = 301;
        assert_eq!(
            talk_with(Rholont, &mut log, held).unwrap().event,
            Some((638, None))
        );
        assert_eq!(log.valor_quest_progress(), 1);
        v119_reads(log);
        // The provisions: 643 without them, then the Tree Hollow, the Well
        // and East Ronfaure [S]'s Logging Point (ENGINE-AUTHORED), 642.
        assert_eq!(
            talk_with(Rholont, &mut log, held).unwrap().event,
            Some((643, None))
        );
        assert_eq!(
            talk_with(TreeHollow, &mut log, held).unwrap().event,
            Some((640, None))
        );
        assert!(talk_with(TreeHollow, &mut log, held).is_none());
        assert_eq!(
            talk_with(Well, &mut log, held).unwrap().event,
            Some((641, None))
        );
        let a = talk_with(LoggingPoint(0), &mut log, held).unwrap();
        assert_eq!((a.event, a.page.as_str()), (None, SYRUP_STAND_IN));
        assert!(talk_with(LoggingPoint(1), &mut log, held).is_none());
        assert_eq!(
            talk_with(Rholont, &mut log, held).unwrap().event,
            Some((642, None))
        );
        assert_eq!(log.valor_keys(), vec![BISCUIT_A_LA_RHOLONT]);
        assert_eq!(
            talk_with(Rholont, &mut log, held).unwrap().event,
            Some((645, None))
        );
        v119_reads(log);
        // Jugner Forest [S]'s Felled Trees: the quest; Vunkerl Inlet [S].
        let a = talk_with(FelledTrees, &mut log, held).unwrap();
        assert_eq!(a.event, Some((211, None)));
        assert!(log.accepted(THE_PRICE_OF_VALOR));
        assert!(talk_with(ToppledCresset(1), &mut log, held).is_none());
        assert_eq!(
            talk_with(ToppledCresset(0), &mut log, held).unwrap().event,
            Some((202, None))
        );
        assert_eq!(
            talk_with(ToppledCresset(1), &mut log, held).unwrap().event,
            Some((203, None))
        );
        assert_eq!(
            talk_with(Underbrush, &mut log, held).unwrap().event,
            Some((204, None))
        );
        assert_eq!(
            talk_with(Underbrush, &mut log, held).unwrap().event,
            Some((205, None))
        );
        assert!(log.madthrasher_up());
        v119_reads(log);
        assert_eq!(
            talk_with(Underbrush, &mut log, held).unwrap().page,
            "Now is not the time."
        );
        // Left undefeated: called again; defeated: 206.
        log.madthrasher_dismissed();
        assert!(!log.madthrasher_up());
        assert_eq!(
            talk_with(Underbrush, &mut log, held).unwrap().event,
            Some((205, None))
        );
        assert!(log.madthrasher_defeated() && !log.madthrasher_defeated());
        assert_eq!(
            talk_with(Underbrush, &mut log, held).unwrap().event,
            Some((206, None))
        );
        assert_eq!(log.valor_quest_progress(), 6);
        let a = talk_with(ShimmeringPondweed, &mut log, held).unwrap();
        assert_eq!(
            (a.event, a.completed, a.give),
            (
                Some((105, None)),
                Some(THE_PRICE_OF_VALOR),
                Some((Item::PeisteSkin, 1))
            )
        );
        v119_reads(log);
        // Bonds That Never Die.
        assert!(!log.mission_fifteen_met());
        assert!(talk_with(ShimmeringPondweed, &mut log, held).is_none());
        assert_eq!(
            talk_with(Rholont, &mut log, held).unwrap().event,
            Some((649, None))
        );
        assert_eq!(
            talk_with(Rholont, &mut log, held).unwrap().event,
            Some((651, None))
        );
        assert_eq!(
            talk_with(ShimmeringPondweed, &mut log, held).unwrap().event,
            Some((107, None))
        );
        assert!(log.accepted(BONDS_THAT_NEVER_DIE));
        let a = talk_with(OvergrownMushrooms, &mut log, held).unwrap();
        assert_eq!(
            (a.event, a.give),
            (Some((212, None)), Some((Item::Hatchet, 1)))
        );
        assert_eq!(
            talk_with(LoggingPoint(1), &mut log, held).unwrap().page,
            IVY_STAND_IN
        );
        assert_eq!(
            talk_with(OvergrownMushrooms, &mut log, held).unwrap().event,
            Some((213, None))
        );
        assert_eq!(
            talk_with(MossyStump, &mut log, held).unwrap().event,
            Some((214, None))
        );
        assert!(log.bonds_battle_wanted());
        let a = talk_with(MossyStump, &mut log, held).unwrap();
        assert_eq!(a.passage, Some(crate::gate_passages::MOSSY_STUMP_INDEX));
        v119_reads(log);
        assert!(log.bonds_battle_won() && !log.bonds_battle_won());
        let a = arrive(&mut log, Some(86), JUGNER_FOREST_S).unwrap();
        assert_eq!(a.event, Some((215, None)));
        let a = talk_with(PlumeTrader(0), &mut log, held).unwrap();
        assert_eq!(
            (a.event, a.completed, a.give),
            (
                Some((650, None)),
                Some(BONDS_THAT_NEVER_DIE),
                Some((Item::BehemothHorn, 1))
            )
        );
        assert!(log.mission_fifteen_met());
        v119_reads(log);
        assert_eq!(
            talk_with(PlumeTrader(0), &mut log, held).unwrap().event,
            Some((654, None))
        );
        assert!(talk_with(PlumeTrader(0), &mut log, held).is_none());
        v119_reads(log);
        // A sidecar that does not fit the record (or is damaged) is ignored.
        let r = Log::decode(&log.encode()).unwrap();
        let mut bad = log.valor_story().unwrap();
        bad[0] = 0xff;
        assert_eq!(r.with_valor_story(bad), r);
        bad = log.valor_story().unwrap();
        bad[7] = 1;
        assert_eq!(r.with_valor_story(bad), r);
        assert_eq!(log.with_valor_story(log.valor_story().unwrap()), log);
    }
}
