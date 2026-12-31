//! Closed earned physical WS. Names/hit counts/TP axes use audited resources;
//! numerical selections are explicitly authored offline approximations.
//!
//! The WSK1 record is at revision 2 (JAB9): the JAB8-era source policy line
//! described tokens that no longer hold, so the line was rewritten and the
//! record identity moved with it. The revision is in place — same 64-byte
//! extent, same three dependency identities, revision 1 bytes still decoded —
//! so no save or journal version moves and no second backup is minted: the
//! exact predecessor copy written when save104/journal r90 was adopted already
//! holds the revision 1 bytes.
use crate::{
    attributes::Attribute as A,
    inventory::Bag,
    jobs::{Career, Job},
    melee_skills::{self, Skill},
    physical,
};
pub const SOURCE: &str = include_str!("../content/campaign/weapon-skills.txt");
pub const RECORD_SIZE: usize = 64;
/// The revision [`Context::encode`] writes.
const REVISION: u32 = 2;
/// The record identity of revision 1, i.e. the hash of the revision 1 source and
/// row table at commit `c6044ac`. It is frozen: recomputing it from the current
/// source would yield revision 2's identity and orphan every earlier save, so it
/// must never be recomputed.
pub const REVISION1_IDENTITY: u64 = 0xf9834d2bb8a13f52;
const LINES: [&str;18] = [
    "FFXI_WEAPON_SKILLS 1",
    "record WSK1 revision2 fixed64 requires-campaign-MEL1-SKX1 no-grants preserve-old-identities-and-rng",
    "record WSE1 revision1 fixed128 header32 targets12 entry8 scene-population-bound player-source-only",
    "ws 5 RagingFists h2h125 hits5 damageTP STR200 DEX200 fTP1000-1500-2000 MNK-main-support",
    "ws 23 DancingEdge dagger200 hits5 accuracyTP DEX300 CHR400 fTP1000 bonus0,10,20 THF-main-only",
    "ws 48 HardSlash greatsword5 hits1 damageTP STR300 fTP1500-1750-2000 WAR-main-support",
    "ws 64 RagingAxe axe5 hits2 damageTP STR300 fTP1000-1500-2000 WAR-main-support",
    "ws 80 ShieldBreak greataxe5 hits1 durationTP STR200 VIT200 fTP1000 WAR-main-support IceEvasionDown40",
    "ws 96 Slice scythe5 hits1 damageTP STR300 fTP1500-1750-2000 WAR-BLM-main-support",
    "ws 112 DoubleThrust polearm5 hits2 damageTP STR300 fTP1000-1500-2000 WAR-main-support",
    "ws 166 TrueStrike club175 hits1 accuracyTP STR500 fTP1000 bonus-30,-15,0 all-native-club always-critical-if-hit",
    "policy coefficients-authored-offline-selected-not-exact-retail2010 WSC-per-stat-floor-alpha1000 all-hits-WSC first-hit-only-fTP-linear1000-through3000",
    "policy base-max0-DMG-plus-fSTR-plus-WSC-before-fTP-before-pDIF normal-MEL1-ratio-fuzz DEF1-actual-recipient noncritical-unless-TrueStrike-or-forced",
    "policy accuracy-shared-relative-level-plus-TP-bonus-clamp20-through95 no-hit-or-damage-draw-on-immunity no-defense-or-damage-draw-on-miss stop-caller-after-KO",
    "policy TP-all-spent-at-accept first-landed-hit-index0-normal-delay-return later-landed-hits10 no-return-on-zero no-ordinary-skill-gain",
    "policy ShieldBreak-Ice-EVAminus40-full10800-14400-18000ticks TP-linear half-resist authored-resistance1-plus-positive-foe-level-gap proc19percent-divided-by-max1-resistance successful-half-if-resistance-above1-or-coin50 no-draw-on-immune",
    "policy effects-actual-landed-living-target-only no-fake-element-weakness existing-profile-resistance-is-authored-proxy no-overwrite-shorter no-eviction expire-death-retreat-remove travel-local-reset pause-freeze",
    "policy no-rangedWS companion-or-Maat-producer-permission no-resource-refill old-commands-shared-derived-rows",
];
pub fn validate_definition() -> Result<(), String> {
    if !SOURCE.lines().eq(LINES) {
        return Err("Unknown weapon skill policy".into());
    }
    for (id, line) in Id::ALL.into_iter().zip(SOURCE.lines().skip(3).take(8)) {
        validate_row(id, line)?;
    }
    physical::validate_definition()?;
    crate::extra_skills::validate_definition()?;
    crate::weapon_skill_unlocks::validate_definition()?;
    crate::legacy_weapon_skills::validate_definition()?;
    crate::merit_weapon_skills::validate_definition()?;
    crate::master_weapon_skills::validate_runtime()?;
    crate::ranged_weapon_skills::validate_definition()?;
    crate::retail_weapon_skills::validate_definition()?;
    crate::blade_skills::validate_definition()
}
fn runtime_bytes() -> Vec<u8> {
    let mut bytes = Vec::new();
    for id in Id::ALL {
        bytes.extend(id.id().to_le_bytes());
        bytes.extend((id.family() as u16).to_le_bytes());
        bytes.extend(id.required_skill().to_le_bytes());
        bytes.extend((id.name().len() as u16).to_le_bytes());
        bytes.extend(id.name().as_bytes());
        let d = source_definition(id);
        bytes.extend([
            d.hits,
            d.tp_axis as u8,
            d.effect.is_some() as u8,
            forced_critical(id) as u8,
            main_only(id) as u8,
        ]);
        for v in d.wsc.into_iter().chain(d.ftp) {
            bytes.extend(v.to_le_bytes());
        }
        for v in d.accuracy {
            bytes.extend(v.to_le_bytes());
        }
        for job in Job::ALL {
            bytes.push(job_permitted(id, job) as u8);
        }
    }
    bytes
}
pub fn identity() -> u64 {
    crate::area::fingerprint(
        &[
            b"ffxi-earned-weapon-skills-v1\0".as_slice(),
            SOURCE.as_bytes(),
            runtime_bytes().as_slice(),
            &physical::identity().to_le_bytes(),
            &crate::extra_skills::identity().to_le_bytes(),
            &melee_skills::identity().to_le_bytes(),
        ]
        .concat(),
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u16)]
pub enum Id {
    PupShoulderTackle = 2,
    PupOneInchPunch = 3,
    PupBackhandBlow = 4,
    PupSpinningAttack = 6,
    PupHowlingFist = 7,
    PupDragonKick = 8,
    PupStringingPummel = 12,
    PupViperBite = 17,
    PupShadowstitch = 18,
    PupGustSlash = 19,
    PupCyclone = 20,
    PupEnergySteal = 21,
    PupEnergyDrain = 22,
    PupShiningStrike = 160,
    PupSeraphStrike = 161,
    PupBrainshaker = 162,
    PupStarlight = 163,
    PupMoonlight = 164,
    PupSkullbreaker = 165,
    PupJudgment = 167,
    RagingFists = 5,
    DancingEdge = 23,
    HardSlash = 48,
    RagingAxe = 64,
    ShieldBreak = 80,
    Slice = 96,
    DoubleThrust = 112,
    TrueStrike = 166,
    // re784: the LandSandBoat level-75-era rows the enum did not have yet
    // (crate::retail_weapon_skills, content/lsb/weapon-skills.tsv). Each
    // value is the client's weapon-skill id, the owned name row.
    Combo = 1,
    AsuranFists = 9,
    FinalHeaven = 10,
    AsceticsFury = 11,
    WaspSting = 16,
    SharkBite = 24,
    Evisceration = 25,
    MercyStroke = 26,
    MandalicStab = 27,
    MordantRime = 28,
    PyrrhicKleos = 29,
    FastBlade = 32,
    BurningBlade = 33,
    RedLotusBlade = 34,
    FlatBlade = 35,
    ShiningBlade = 36,
    SeraphBlade = 37,
    CircleBlade = 38,
    SpiritsWithin = 39,
    VorpalBlade = 40,
    SwiftBlade = 41,
    SavageBlade = 42,
    KnightsOfRound = 43,
    DeathBlossom = 44,
    Atonement = 45,
    Expiacion = 46,
    PowerSlash = 49,
    Frostbite = 50,
    Freezebite = 51,
    Shockwave = 52,
    CrescentMoon = 53,
    SickleMoon = 54,
    SpinningSlash = 55,
    GroundStrike = 56,
    Scourge = 57,
    SmashAxe = 65,
    GaleAxe = 66,
    AvalancheAxe = 67,
    SpinningAxe = 68,
    Rampage = 69,
    Calamity = 70,
    MistralAxe = 71,
    Decimation = 72,
    Onslaught = 73,
    PrimalRend = 74,
    IronTempest = 81,
    Sturmwind = 82,
    ArmorBreak = 83,
    KeenEdge = 84,
    WeaponBreak = 85,
    RagingRush = 86,
    FullBreak = 87,
    SteelCyclone = 88,
    MetatronTorment = 89,
    KingsJustice = 90,
    DarkHarvest = 97,
    ShadowOfDeath = 98,
    NightmareScythe = 99,
    SpinningScythe = 100,
    VorpalScythe = 101,
    Guillotine = 102,
    CrossReaper = 103,
    SpiralHell = 104,
    Catastrophe = 105,
    Insurgency = 106,
    ThunderThrust = 113,
    RaidenThrust = 114,
    LegSweep = 115,
    PentaThrust = 116,
    VorpalThrust = 117,
    Skewer = 118,
    WheelingThrust = 119,
    ImpulseDrive = 120,
    Geirskogul = 121,
    Drakesbane = 122,
    BladeRin = 128,
    BladeRetsu = 129,
    BladeTeki = 130,
    BladeTo = 131,
    BladeChi = 132,
    BladeEi = 133,
    BladeJin = 134,
    BladeTen = 135,
    BladeKu = 136,
    BladeMetsu = 137,
    BladeKamu = 138,
    TachiEnpi = 144,
    TachiHobaku = 145,
    TachiGoten = 146,
    TachiKagero = 147,
    TachiJinpu = 148,
    TachiKoki = 149,
    TachiYukikaze = 150,
    TachiGekko = 151,
    TachiKasha = 152,
    TachiKaiten = 153,
    TachiRana = 154,
    HexaStrike = 168,
    BlackHalo = 169,
    Randgrith = 170,
    MysticBoon = 171,
    HeavySwing = 176,
    RockCrusher = 177,
    EarthCrusher = 178,
    Starburst = 179,
    Sunburst = 180,
    ShellCrusher = 181,
    FullSwing = 182,
    SpiritTaker = 183,
    Retribution = 184,
    GateOfTartarus = 185,
    Vidohunir = 186,
    GarlandOfBliss = 187,
    Omniscience = 188,
    FlamingArrow = 192,
    PiercingArrow = 193,
    DullingArrow = 194,
    Sidewinder = 196,
    BlastArrow = 197,
    ArchingArrow = 198,
    EmpyrealArrow = 199,
    NamasArrow = 200,
    HotShot = 208,
    SplitShot = 209,
    SniperShot = 210,
    SlugShot = 212,
    BlastShot = 213,
    HeavyShot = 214,
    Detonator = 215,
    Coronach = 216,
    Trueflight = 217,
    LeadenSalute = 218,
    // re791: the retail rows at combat skill 290-357 (Abyssea's 290/300 rows
    // and the 357 merit rows), in id order.
    TornadoKick = 13,
    ShijinSpiral = 15,
    AeolianEdge = 30,
    SanguineBlade = 47,
    HerculeanSlash = 58,
    Resolution = 60,
    BoraAxe = 75,
    Ruinator = 77,
    FellCleave = 91,
    Upheaval = 93,
    InfernalScythe = 107,
    Entropy = 109,
    SonicThrust = 123,
    Stardiver = 125,
    BladeYu = 139,
    BladeShun = 141,
    TachiAgeha = 155,
    TachiShoha = 157,
    FlashNova = 172,
    Realmrazer = 174,
    Cataclysm = 189,
    Shattersoul = 191,
    RefulgentArrow = 201,
    ApexArrow = 203,
    NumbingShot = 219,
    LastStand = 221,
    Exenterator = 224,
    Requiescat = 226,
    // Authored ordinary second-tier rows in the reserved own-skill block; their
    // tables live in crate::weapon_skill_unlocks.
    SecondHandToHand = 42_000,
    SecondDagger,
    SecondSword,
    SecondGreatSword,
    SecondAxe,
    SecondGreatAxe,
    SecondScythe,
    SecondPolearm,
    SecondClub,
    SecondStaff,
    // Authored quested rows, one per family, in the same family order.
    QuestedHandToHand = 42_010,
    QuestedDagger,
    QuestedSword,
    QuestedGreatSword,
    QuestedAxe,
    QuestedGreatAxe,
    QuestedScythe,
    QuestedPolearm,
    QuestedClub,
    QuestedStaff,
    // Authored earned merit rows, one per job in job order; their tables live
    // in crate::merit_weapon_skills.
    MeritWarrior = 42_030,
    MeritMonk,
    MeritWhiteMage,
    MeritBlackMage,
    MeritRedMage,
    MeritThief,
    // The four legacy commands as derived rows in the same reserved block;
    // their table lives in crate::legacy_weapon_skills.
    LegacyCombo = 42_040,
    LegacyWaspSting,
    LegacyFastBlade,
    LegacyHeavySwing,
    // Authored derived cap-tier rows, one per family; their table lives in
    // crate::master_weapon_skills and holds no state.
    MasterHandToHand = 42_050,
    MasterDagger,
    MasterSword,
    MasterGreatSword,
    MasterAxe,
    MasterGreatAxe,
    MasterScythe,
    MasterPolearm,
    MasterClub,
    MasterStaff,
    // Appended derived ranged rows; RWS1 owns paid aiming mode only.
    BowInitiate = 42_060,
    BowAdept,
    BowPrecision,
    BowVeteran,
    BowMaster,
    ShotInitiate,
    ShotAdept,
    ShotPrecision,
    ShotVeteran,
    ShotMaster,
    // Appended blade-family rows from BSK1; no frozen learned/unlock bits.
    KatanaInitiate = 42_070,
    KatanaAdept,
    GreatKatanaInitiate,
    GreatKatanaAdept,
    GreatKatanaVeteran = 42_074,
    GreatKatanaMaster,
    GreatKatanaQuested,
}
impl Id {
    /// The eight source-bound WSK1 rows. The twenty authored unlock rows are
    /// listed in [`crate::weapon_skill_unlocks::EVERY`], the six authored merit
    /// rows in [`crate::merit_weapon_skills::EVERY`] and the four authored legacy
    /// rows in [`crate::legacy_weapon_skills::EVERY`] so this record's extent,
    /// identity and codec stay exactly as shipped.
    pub const ALL: [Self; 8] = [
        Self::RagingFists,
        Self::DancingEdge,
        Self::HardSlash,
        Self::RagingAxe,
        Self::ShieldBreak,
        Self::Slice,
        Self::DoubleThrust,
        Self::TrueStrike,
    ];
    pub fn from_id(id: u16) -> Result<Self, String> {
        Self::ALL
            .into_iter()
            .find(|v| v.id() == id)
            .or_else(|| crate::weapon_skill_unlocks::from_id(id))
            .or_else(|| crate::legacy_weapon_skills::from_id(id))
            .or_else(|| crate::merit_weapon_skills::from_id(id))
            .or_else(|| crate::master_weapon_skills::from_id(id))
            .or_else(|| crate::ranged_weapon_skills::from_id(id))
            .or_else(|| crate::blade_skills::ws_from_id(id))
            .or_else(|| crate::samurai_weapon_skills::from_id(id))
            .or_else(|| crate::puppetmaster_toolkit_master::from_id(id))
            .or_else(|| {
                crate::puppetmaster_auxiliary::EVERY
                    .into_iter()
                    .find(|v| v.id() == id)
            })
            .or_else(|| crate::retail_weapon_skills::from_id(id))
            .ok_or_else(|| "Unknown weapon skill ID".into())
    }
    pub fn id(self) -> u16 {
        self as u16
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::RagingFists => "Raging Fists",
            Self::DancingEdge => "Dancing Edge",
            Self::HardSlash => "Hard Slash",
            Self::RagingAxe => "Raging Axe",
            Self::ShieldBreak => "Shield Break",
            Self::Slice => "Slice",
            Self::DoubleThrust => "Double Thrust",
            Self::TrueStrike => "True Strike",
            _ => authored_label(self),
        }
    }
    pub fn family(self) -> Skill {
        if let Some(row) = crate::retail_weapon_skills::row(self) {
            return row.family;
        }
        if let Some(row) = crate::puppetmaster_auxiliary::row(self) {
            return row.family;
        }
        if crate::puppetmaster_toolkit_master::native_row(self).is_some() {
            return Skill::HandToHand;
        }
        if crate::samurai_weapon_skills::index(self).is_some() {
            return crate::samurai_weapon_skills::family(self);
        }
        if crate::ranged_weapon_skills::index(self).is_some() {
            return crate::ranged_weapon_skills::family(self);
        }
        if crate::blade_skills::ws_index(self).is_some() {
            return crate::blade_skills::ws_family(self);
        }
        match self {
            Self::RagingFists => Skill::HandToHand,
            Self::DancingEdge => Skill::Dagger,
            Self::HardSlash => Skill::GreatSword,
            Self::RagingAxe => Skill::Axe,
            Self::ShieldBreak => Skill::GreatAxe,
            Self::Slice => Skill::Scythe,
            Self::DoubleThrust => Skill::Polearm,
            Self::TrueStrike => Skill::Club,
            _ => match crate::weapon_skill_unlocks::index(self) {
                Some(_) => crate::weapon_skill_unlocks::family(self),
                None => match crate::legacy_weapon_skills::index(self) {
                    Some(_) => crate::legacy_weapon_skills::family(self),
                    None => match crate::merit_weapon_skills::index(self) {
                        Some(_) => crate::merit_weapon_skills::family(self),
                        None => crate::master_weapon_skills::family(self),
                    },
                },
            },
        }
    }
    /// Whole skill units, matching State::effective; raw skill uses tenths. A
    /// merit row's own gate is its earned allocation, not a family-skill tier.
    pub fn required_skill(self) -> u16 {
        if let Some(row) = crate::puppetmaster_auxiliary::row(self) {
            return row.threshold;
        }
        if crate::puppetmaster_toolkit_master::native_row(self).is_some() {
            return crate::puppetmaster_toolkit_master::threshold(self);
        }
        if crate::samurai_weapon_skills::index(self).is_some() {
            return crate::samurai_weapon_skills::threshold(self);
        }
        if crate::ranged_weapon_skills::index(self).is_some() {
            return crate::ranged_weapon_skills::threshold(self);
        }
        if crate::blade_skills::ws_index(self).is_some() {
            return crate::blade_skills::ws_threshold(self);
        }
        if let Some(row) = crate::retail_weapon_skills::row(self) {
            return row.level;
        }
        match self {
            Self::RagingFists => 125,
            Self::DancingEdge => 200,
            Self::TrueStrike => 175,
            Self::HardSlash
            | Self::RagingAxe
            | Self::ShieldBreak
            | Self::Slice
            | Self::DoubleThrust => 5,
            _ => match crate::weapon_skill_unlocks::index(self) {
                Some(_) => crate::weapon_skill_unlocks::threshold(self),
                None => match crate::legacy_weapon_skills::index(self) {
                    Some(_) => crate::legacy_weapon_skills::REQUIRED_SKILL,
                    None => match crate::merit_weapon_skills::index(self) {
                        Some(_) => 0,
                        None => crate::master_weapon_skills::threshold(self),
                    },
                },
            },
        }
    }
}
/// The authored label of a row that lives outside the frozen WSK1 table.
fn authored_label(id: Id) -> &'static str {
    if let Some(row) = crate::retail_weapon_skills::row(id) {
        return row.name;
    }
    if let Some(row) = crate::puppetmaster_auxiliary::row(id) {
        return row.name;
    }
    if crate::puppetmaster_toolkit_master::native_row(id).is_some() {
        return crate::puppetmaster_toolkit_master::name(id);
    }
    if crate::samurai_weapon_skills::index(id).is_some() {
        return crate::samurai_weapon_skills::label(id);
    }
    if crate::ranged_weapon_skills::index(id).is_some() {
        return crate::ranged_weapon_skills::label(id);
    }
    if crate::blade_skills::ws_index(id).is_some() {
        return crate::blade_skills::ws_label(id);
    }
    if crate::weapon_skill_unlocks::index(id).is_some() {
        return crate::weapon_skill_unlocks::label(id);
    }
    if crate::legacy_weapon_skills::index(id).is_some() {
        return crate::legacy_weapon_skills::label(id);
    }
    if crate::merit_weapon_skills::index(id).is_some() {
        return crate::merit_weapon_skills::label(id);
    }
    crate::master_weapon_skills::label(id)
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TpAxis {
    Damage,
    Accuracy,
    Duration,
    EffectChance,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    IceEvasionDown,
}
#[derive(Clone, Copy, Debug)]
pub struct Definition {
    pub hits: u8,
    pub tp_axis: TpAxis,
    pub effect: Option<Effect>,
    pub wsc: [u16; 7],
    pub ftp: [u16; 3],
    pub accuracy: [i16; 3],
}
const DEFINITIONS: [Definition; 8] = [
    Definition {
        hits: 5,
        tp_axis: TpAxis::Damage,
        effect: None,
        wsc: [200, 200, 0, 0, 0, 0, 0],
        ftp: [1000, 1500, 2000],
        accuracy: [0; 3],
    },
    Definition {
        hits: 5,
        tp_axis: TpAxis::Accuracy,
        effect: None,
        wsc: [0, 300, 0, 0, 0, 0, 400],
        ftp: [1000; 3],
        accuracy: [0, 10, 20],
    },
    Definition {
        hits: 1,
        tp_axis: TpAxis::Damage,
        effect: None,
        wsc: [300, 0, 0, 0, 0, 0, 0],
        ftp: [1500, 1750, 2000],
        accuracy: [0; 3],
    },
    Definition {
        hits: 2,
        tp_axis: TpAxis::Damage,
        effect: None,
        wsc: [300, 0, 0, 0, 0, 0, 0],
        ftp: [1000, 1500, 2000],
        accuracy: [0; 3],
    },
    Definition {
        hits: 1,
        tp_axis: TpAxis::Duration,
        effect: Some(Effect::IceEvasionDown),
        wsc: [200, 0, 200, 0, 0, 0, 0],
        ftp: [1000; 3],
        accuracy: [0; 3],
    },
    Definition {
        hits: 1,
        tp_axis: TpAxis::Damage,
        effect: None,
        wsc: [300, 0, 0, 0, 0, 0, 0],
        ftp: [1500, 1750, 2000],
        accuracy: [0; 3],
    },
    Definition {
        hits: 2,
        tp_axis: TpAxis::Damage,
        effect: None,
        wsc: [300, 0, 0, 0, 0, 0, 0],
        ftp: [1000, 1500, 2000],
        accuracy: [0; 3],
    },
    Definition {
        hits: 1,
        tp_axis: TpAxis::Accuracy,
        effect: None,
        wsc: [500, 0, 0, 0, 0, 0, 0],
        ftp: [1000; 3],
        accuracy: [-30, -15, 0],
    },
];
pub fn definition(id: Id) -> &'static Definition {
    if crate::puppetmaster_auxiliary::requires_policy(id) {
        return crate::puppetmaster_auxiliary::definition(id);
    }
    if crate::puppetmaster_toolkit_master::native_row(id).is_some() {
        return crate::puppetmaster_toolkit_master::definition(id);
    }
    if crate::samurai_weapon_skills::index(id).is_some() {
        return crate::samurai_weapon_skills::definition(id);
    }
    if crate::ranged_weapon_skills::index(id).is_some() {
        return crate::ranged_weapon_skills::definition(id);
    }
    if crate::blade_skills::ws_index(id).is_some() {
        return crate::blade_skills::ws_definition(id);
    }
    if let Some(row) = crate::retail_weapon_skills::row(id) {
        return &row.definition;
    }
    source_definition(id)
}
/// The frozen WSK1 source rows (the record's identity binds these, not the
/// retail runtime values) and the older authored tables.
fn source_definition(id: Id) -> &'static Definition {
    Id::ALL
        .iter()
        .position(|v| *v == id)
        .map(|i| &DEFINITIONS[i])
        .unwrap_or_else(|| {
            if crate::weapon_skill_unlocks::index(id).is_some() {
                crate::weapon_skill_unlocks::definition(id)
            } else if crate::legacy_weapon_skills::index(id).is_some() {
                crate::legacy_weapon_skills::definition(id)
            } else if crate::merit_weapon_skills::index(id).is_some() {
                crate::merit_weapon_skills::definition(id)
            } else {
                crate::master_weapon_skills::definition(id)
            }
        })
}
pub fn first_for_family(family: Skill) -> Option<Id> {
    // re784: the family's first retail row (by skill level), which replaces
    // the authored rows in every player-facing list.
    if let Some(row) = crate::retail_weapon_skills::usable(family).min_by_key(|r| r.level) {
        return Some(row.id);
    }
    if let Some(id) = crate::ranged_weapon_skills::EVERY
        .into_iter()
        .find(|id| id.family() == family)
    {
        return Some(id);
    }
    if let Some(id) = crate::blade_skills::WEAPON_SKILLS
        .into_iter()
        .find(|id| id.family() == family)
    {
        return Some(id);
    }
    [
        Id::HardSlash,
        Id::RagingAxe,
        Id::ShieldBreak,
        Id::Slice,
        Id::DoubleThrust,
    ]
    .into_iter()
    .find(|id| id.family() == family)
}
pub(crate) fn main_only(id: Id) -> bool {
    if let Some(row) = crate::retail_weapon_skills::row(id) {
        return row.main_only;
    }
    crate::puppetmaster_auxiliary::requires_policy(id)
        || id == Id::DancingEdge
        || crate::merit_weapon_skills::index(id).is_some()
        || crate::samurai_weapon_skills::main_only(id)
}
fn forced_critical(id: Id) -> bool {
    id == Id::TrueStrike
}
fn family_key(skill: Skill) -> &'static str {
    match skill {
        Skill::HandToHand => "h2h",
        Skill::Dagger => "dagger",
        Skill::GreatSword => "greatsword",
        Skill::Axe => "axe",
        Skill::GreatAxe => "greataxe",
        Skill::Scythe => "scythe",
        Skill::Polearm => "polearm",
        Skill::Club => "club",
        _ => "unsupported",
    }
}
/// Cross-check the human policy against actual runtime definitions. Numeric
/// values are parsed independently; runtime_bytes additionally binds permissions.
fn validate_row(id: Id, line: &str) -> Result<(), String> {
    let words = line.split_whitespace().collect::<Vec<_>>();
    let d = source_definition(id);
    if words.len() < 8
        || words[0] != "ws"
        || words[1].parse::<u16>().ok() != Some(id.id())
        || words[2] != id.name().replace(' ', "")
        || words[3] != format!("{}{}", family_key(id.family()), id.required_skill())
        || words[4]
            .strip_prefix("hits")
            .and_then(|v| v.parse::<u8>().ok())
            != Some(d.hits)
        || words[5]
            != match d.tp_axis {
                TpAxis::Damage => "damageTP",
                TpAxis::Accuracy => "accuracyTP",
                TpAxis::Duration => "durationTP",
                TpAxis::EffectChance => "effectChanceTP",
            }
    {
        return Err("Weapon skill runtime metadata differs from source".into());
    }
    for (i, attribute) in A::ALL.into_iter().enumerate() {
        let value = words
            .iter()
            .find_map(|word| word.strip_prefix(attribute.label()))
            .map(|v| v.parse::<u16>())
            .transpose()
            .map_err(|_| "Invalid WSC source")?
            .unwrap_or(0);
        if value != d.wsc[i] {
            return Err("Runtime WSC differs from source".into());
        }
    }
    let ftp = words
        .iter()
        .find_map(|v| v.strip_prefix("fTP"))
        .ok_or("Missing fTP source")?
        .split('-')
        .map(str::parse::<u16>)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| "Invalid fTP source")?;
    let ftp = match ftp.as_slice() {
        [a] => [*a; 3],
        [a, b, c] => [*a, *b, *c],
        _ => return Err("Invalid fTP count".into()),
    };
    let accuracy = words
        .iter()
        .find_map(|v| v.strip_prefix("bonus"))
        .map(|v| {
            v.split(',')
                .map(str::parse::<i16>)
                .collect::<Result<Vec<_>, _>>()
        })
        .transpose()
        .map_err(|_| "Invalid TP accuracy source")?
        .unwrap_or(vec![0; 3]);
    if ftp != d.ftp
        || accuracy.as_slice() != d.accuracy
        || words.contains(&"always-critical-if-hit") != forced_critical(id)
        || words.contains(&"IceEvasionDown40") != d.effect.is_some()
    {
        return Err("Runtime TP/effect rule differs from source".into());
    }
    let permission = *words
        .iter()
        .find(|v| {
            v.ends_with("main-support") || v.ends_with("main-only") || **v == "all-native-club"
        })
        .ok_or("Missing permission source")?;
    let native = permission == "all-native-club";
    if (!native && permission.ends_with("main-only")) != main_only(id) {
        return Err("Runtime main-only rule differs from source".into());
    }
    for (job, name) in [
        (Job::Warrior, "WAR"),
        (Job::Monk, "MNK"),
        (Job::WhiteMage, "WHM"),
        (Job::BlackMage, "BLM"),
        (Job::RedMage, "RDM"),
        (Job::Thief, "THF"),
    ] {
        if job_permitted(id, job) != (native || permission.split('-').any(|v| v == name)) {
            return Err("Runtime job permission differs from source".into());
        }
    }
    Ok(())
}
pub(crate) fn job_permitted(id: Id, job: Job) -> bool {
    // re784: a Puppetmaster keeps the auxiliary and toolkit rows that share a
    // retail id; every other job takes the retail row's own job list.
    if job == Job::Puppetmaster && crate::puppetmaster_auxiliary::requires_policy(id) {
        return true;
    }
    if job == Job::Puppetmaster && crate::puppetmaster_toolkit_master::native_row(id).is_some() {
        return false;
    }
    if let Some(row) = crate::retail_weapon_skills::row(id) {
        return row.permits(job);
    }
    if crate::puppetmaster_auxiliary::requires_policy(id) {
        return job == Job::Puppetmaster;
    }
    if crate::puppetmaster_toolkit_master::native_row(id).is_some() {
        return false;
    }
    if crate::samurai_weapon_skills::index(id).is_some() {
        return crate::samurai_weapon_skills::permitted(id, job);
    }
    // Additive DRK permission follows its own earned native family. The frozen
    // six-job source checks below and every stored WS identity remain exact.
    if matches!(job, Job::Samurai | Job::Dragoon) && id == Id::DoubleThrust {
        return melee_skills::cap(job, 75, Skill::Polearm) > 0;
    }
    if matches!(job, Job::DarkKnight | Job::Ranger | Job::Beastmaster)
        && matches!(
            id,
            Id::Slice | Id::HardSlash | Id::RagingAxe | Id::ShieldBreak
        )
    {
        return melee_skills::cap(job, 75, id.family()) > 0;
    }
    // Legacy commands are derived from the job's weapon-family skill, just
    // like their dedicated authority blockers. They have no master-table row.
    if crate::legacy_weapon_skills::index(id).is_some() {
        return melee_skills::cap(job, 75, id.family()) > 0;
    }
    if crate::ranged_weapon_skills::index(id).is_some() {
        return crate::ranged_weapon_skills::permitted(id, job);
    }
    if crate::blade_skills::ws_index(id).is_some() {
        return crate::blade_skills::ws_permitted(id, job);
    }
    match id {
        Id::RagingFists => job == Job::Monk,
        Id::DancingEdge => job == Job::Thief,
        Id::Slice => matches!(job, Job::Warrior | Job::BlackMage),
        Id::TrueStrike => true,
        Id::HardSlash | Id::RagingAxe | Id::ShieldBreak | Id::DoubleThrust => job == Job::Warrior,
        _ => match crate::weapon_skill_unlocks::index(id) {
            Some(_) => crate::weapon_skill_unlocks::permitted(id, job),
            None => match crate::merit_weapon_skills::index(id) {
                Some(_) => crate::merit_weapon_skills::permitted(id, job),
                None => crate::master_weapon_skills::permitted(id, job),
            },
        },
    }
}
pub fn eligibility(
    id: Id,
    c: Career,
    bag: Bag,
    skills: melee_skills::State,
) -> Option<&'static str> {
    eligibility_with(id, c, bag, skills, false)
}
/// [`eligibility`], with a mythic row opened (`mythic`: the authority's
/// reading of Unlocking a Myth and the worn Vigil weapon,
/// `crate::weapon_points`). The rest of the rules still apply.
pub fn eligibility_with(
    id: Id,
    c: Career,
    bag: Bag,
    skills: melee_skills::State,
    mythic: bool,
) -> Option<&'static str> {
    if let Some(reason) = retail_gate(id, mythic) {
        return Some(reason);
    }
    if crate::ranged_weapon_skills::is_ranged(id) {
        return crate::ranged_weapon_skills::eligibility(id, c, bag, skills);
    }
    let Ok(rules) = crate::job_content::rules_for(c) else {
        return Some("Invalid career rules");
    };
    if c.validate(rules).is_err() || c.main().is_none() {
        return Some("Earned campaign job required");
    }
    if !skills.enabled() || !skills.extension_enabled() {
        return Some("Starts by itself once you are out of combat");
    }
    if melee_skills::weapon(bag) != id.family() {
        return Some("Equip the matching weapon family");
    }
    if !bag.loadout.enabled() || bag.loadout.validate(bag, c).is_err() {
        return Some("Legal owned equipment required");
    }
    let permitted = c.main().is_some_and(|j| job_permitted(id, j))
        || (!main_only(id)
            && c.support_level_for_selected(rules)
                .ok()
                .flatten()
                .is_some_and(|(j, _)| job_permitted(id, j)));
    if !permitted || melee_skills::active_cap(c, id.family()) == 0 {
        return Some("Job does not permit this weapon skill");
    }
    if skills.effective(c, id.family()) < id.required_skill() {
        return Some("Earn the required combat skill");
    }
    None
}
/// re784: a relic row needs its weapon, which the engine does not have; a
/// mythic row is opened by Unlocking a Myth or its unlocked Vigil weapon
/// worn (`mythic`). (An old authored 420xx row stays legal for a saved
/// command; it is only left out of every list.)
pub fn retail_gate(id: Id, mythic: bool) -> Option<&'static str> {
    use crate::retail_weapon_skills::{self as retail, Gate};
    match retail::row(id).map(|r| r.gate) {
        Some(Gate::Relic) => Some("Wield its relic weapon"),
        Some(Gate::Mythic) if !mythic => {
            Some("Learn it in Unlocking a Myth, or wear its unlocked Vigil weapon")
        }
        _ => None,
    }
}
/// The physical shape `career` uses for `id`: a Puppetmaster's auxiliary or
/// toolkit row keeps its own; everyone else takes the retail row.
pub fn shape(id: Id, career: Career) -> &'static Definition {
    if career.main() != Some(Job::Puppetmaster) {
        if let Some(row) = crate::retail_weapon_skills::row(id) {
            return &row.definition;
        }
    }
    definition(id)
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Context {
    enabled: bool,
}
impl Context {
    pub fn enabled(self) -> bool {
        self.enabled
    }
    pub fn adopt(
        &mut self,
        c: Career,
        p: physical::Context,
        s: melee_skills::State,
        ready: bool,
    ) -> Result<bool, String> {
        validate_definition()?;
        if !ready
            || !p.enabled()
            || !s.enabled()
            || !s.extension_enabled()
            || c.main().is_none()
            || !crate::campaign::nation_play(c.campaign())
        {
            return Err(
                "Weapon skills require the complete earned campaign physical/skill extension pack"
                    .into(),
            );
        }
        s.validate(c)?;
        let changed = !self.enabled;
        self.enabled = true;
        Ok(changed)
    }
    pub fn validate(
        self,
        c: Career,
        p: physical::Context,
        s: melee_skills::State,
    ) -> Result<(), String> {
        if self.enabled {
            let mut next = Self::default();
            next.adopt(c, p, s, true)?;
        }
        Ok(())
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        if self.enabled {
            Self::record(REVISION, identity())
        } else {
            [0; RECORD_SIZE]
        }
    }
    /// The one 64-byte layout both revisions share: the tag, the revision, the
    /// source identity and the three dependency identities. Padding stays zero.
    fn record(revision: u32, source: u64) -> [u8; RECORD_SIZE] {
        let mut b = [0; RECORD_SIZE];
        b[..4].copy_from_slice(b"WSK1");
        b[4..8].copy_from_slice(&revision.to_le_bytes());
        b[8..16].copy_from_slice(&source.to_le_bytes());
        b[16..24].copy_from_slice(&physical::identity().to_le_bytes());
        b[24..32].copy_from_slice(&crate::extra_skills::identity().to_le_bytes());
        b[32..40].copy_from_slice(&melee_skills::identity().to_le_bytes());
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() != RECORD_SIZE {
            return Err("Unknown weapon skill context extent".into());
        }
        if b.iter().all(|v| *v == 0) {
            return Ok(Self::default());
        }
        validate_definition()?;
        let current = Self { enabled: true }.encode();
        let revision1 = Self::record(1, REVISION1_IDENTITY);
        if b != current && b != revision1 {
            return Err(
                "Unknown weapon skill context revision/source/dependency/padding; preserve save"
                    .into(),
            );
        }
        Ok(Self { enabled: true })
    }
}
fn interpolate(values: [i32; 3], tp: u16) -> i32 {
    let tp = i32::from(tp.clamp(1000, 3000)) - 1000;
    let i = (tp / 1000).min(1) as usize;
    values[i] + (values[i + 1] - values[i]) * (tp - i as i32 * 1000) / 1000
}
pub fn hit_chance(id: Id, tp: u16, a: physical::Fighter, d: physical::Fighter) -> u8 {
    shape_hit_chance(definition(id), tp, a, d)
}
fn shape_hit_chance(def: &Definition, tp: u16, a: physical::Fighter, d: physical::Fighter) -> u8 {
    (i32::from(melee_skills::hit_rate(
        a.accuracy, d.evasion, a.level, d.level,
    )) + interpolate(def.accuracy.map(i32::from), tp))
    .clamp(20, 95) as u8
}
pub fn base_damage(id: Id, hit: u8, tp: u16, a: physical::Fighter, d: physical::Fighter) -> u32 {
    shape_base_damage(definition(id), hit, tp, a, d)
}
fn shape_base_damage(
    def: &Definition,
    hit: u8,
    tp: u16,
    a: physical::Fighter,
    d: physical::Fighter,
) -> u32 {
    let wsc: u32 = def
        .wsc
        .iter()
        .zip(a.stats.0)
        .map(|(ratio, v)| u32::from(*ratio) * u32::from(v) / 1000)
        .sum();
    let base = (i64::from(a.damage)
        + i64::from(physical::fstr(
            a.stats.get(A::Strength),
            d.stats.get(A::Vitality),
            a.rank,
        ))
        + i64::from(wsc))
    .max(0) as u32;
    let ftp = if hit == 0 {
        interpolate(def.ftp.map(i32::from), tp) as u32
    } else {
        1000
    };
    base * ftp / 1000
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Outcome {
    pub landed: bool,
    pub defense: physical::DefenseOutcome,
}
impl Outcome {
    /// re784: a result no defense reads (a magical row, Spirits Within).
    pub fn unblocked(damage: u16) -> Self {
        Self {
            landed: damage > 0,
            defense: physical::DefenseOutcome {
                damage,
                defense: None,
                shield_blocked: 0,
            },
        }
    }
}
/// re784: one hit of `id` as `career` resolves it. A Puppetmaster's own
/// shared rows (and every authored row) take [`resolve_hit`]; a retail row
/// takes its own shape, its TP-varying critical rate (one more draw, after
/// the hit draw, only for a row that has one) and its TP-varying attack.
#[allow(clippy::too_many_arguments)]
pub fn resolve_hit_for(
    id: Id,
    career: Career,
    hit: u8,
    tp: u16,
    a: physical::Fighter,
    d: physical::Fighter,
    defense: physical::DefenseProfile,
    rng: &mut melee_skills::State,
) -> Outcome {
    let row = crate::retail_weapon_skills::row(id).filter(|_| {
        career.main() != Some(Job::Puppetmaster)
            || (!crate::puppetmaster_auxiliary::requires_policy(id)
                && crate::puppetmaster_toolkit_master::native_row(id).is_none())
    });
    let Some(row) = row else {
        return resolve_hit(id, hit, tp, a, d, defense, rng);
    };
    let def = &row.definition;
    let zero = Outcome::unblocked(0);
    if hit >= def.hits || !(1000..=3000).contains(&tp) || d.immune {
        return zero;
    }
    if !rng.roll(shape_hit_chance(def, tp, a, d)) {
        return zero;
    }
    let mut a = a;
    let attack = crate::retail_weapon_skills::attack_permille(id, tp);
    a.attack = (u32::from(a.attack) * attack / 1000).min(u32::from(u16::MAX)) as u16;
    let critical = forced_critical(id)
        || a.critical
        || crate::retail_weapon_skills::critical_percent(id, tp).is_some_and(|p| rng.roll(p));
    let defense = physical::resolve_weapon_skill(
        a,
        d,
        defense,
        shape_base_damage(def, hit, tp, a, d),
        critical,
        rng,
    );
    Outcome {
        landed: defense.defense != Some(Skill::Parry),
        defense,
    }
}
/// The fTP (in 1000) of the first hit of `id` at `tp`.
pub fn ftp(id: Id, career: Career, tp: u16) -> u32 {
    interpolate(shape(id, career).ftp.map(i32::from), tp).max(0) as u32
}
pub fn resolve_hit(
    id: Id,
    hit: u8,
    tp: u16,
    a: physical::Fighter,
    d: physical::Fighter,
    defense: physical::DefenseProfile,
    rng: &mut melee_skills::State,
) -> Outcome {
    if crate::puppetmaster_toolkit_master::native_row(id).is_some() {
        return crate::puppetmaster_toolkit_master::resolve_hit(id, hit, tp, a, d, defense, rng);
    }
    let zero = Outcome {
        landed: false,
        defense: physical::DefenseOutcome {
            damage: 0,
            defense: None,
            shield_blocked: 0,
        },
    };
    if hit >= definition(id).hits || !(1000..=3000).contains(&tp) || d.immune {
        return zero;
    }
    if !rng.roll(hit_chance(id, tp, a, d)) {
        return zero;
    }
    let defense = physical::resolve_weapon_skill(
        a,
        d,
        defense,
        base_damage(id, hit, tp, a, d),
        forced_critical(id) || a.critical,
        rng,
    );
    Outcome {
        landed: defense.defense != Some(Skill::Parry),
        defense,
    }
}
/// Only the landed live Shield Break caller may request this authored proxy.
/// Resistance is the authored 1+positive foe-level gap divisor, never a
/// claimed retail elemental weakness. Default1 still has only19% admission.
pub fn resolve_effect(
    tp: u16,
    immune: bool,
    resistance: u16,
    rng: &mut melee_skills::State,
) -> Option<u16> {
    if immune || !(1000..=3000).contains(&tp) {
        return None;
    }
    let resistance = resistance.max(1);
    if !rng.roll((19 / resistance).max(1) as u8) {
        return None;
    }
    let ticks = 10800 + u32::from(tp - 1000) * 7200 / 2000;
    let half = resistance > 1 || rng.roll(50);
    Some((if half { ticks / 2 } else { ticks }) as u16)
}
pub fn tp_return(hit: u8, delay: u16) -> u16 {
    if hit == 0 {
        melee_skills::tp_for_delay(delay)
    } else {
        10
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        attributes::{self, Values},
        journey::Journey,
    };
    fn career(job: Job) -> Career {
        let mut c =
            Career::start_campaign_encounters(job, crate::campaign::Campaign::SanDoria).unwrap();
        c.unlock_first_limit_break().unwrap();
        c.unlock_mountains().unwrap();
        c.unlock_crests().unwrap();
        c.unlock_clouds().unwrap();
        c.unlock_stars().unwrap();
        c.award(
            crate::campaign::progression()
                .unwrap()
                .threshold(75)
                .unwrap(),
            crate::job_content::rules_for(c).unwrap(),
        )
        .unwrap();
        c
    }
    fn skills(c: Career, family: Skill, value: u16) -> melee_skills::State {
        let mut s = melee_skills::State::default();
        s.adopt(c, [0; 4]).unwrap();
        if Skill::ALL.contains(&family) {
            let mut b = s.encode();
            b[24..26].copy_from_slice(&1u16.to_le_bytes());
            b[32..34].copy_from_slice(&(family as u16).to_le_bytes());
            b[34..36].copy_from_slice(&(value * 10).to_le_bytes());
            s = melee_skills::State::decode(&b, c).unwrap();
        }
        s.adopt_extension(c, true).unwrap();
        if Skill::EXTENDED.contains(&family) {
            let mut b = s.encode_extension();
            b[16..18].copy_from_slice(&1u16.to_le_bytes());
            b[32..34].copy_from_slice(&(family as u16).to_le_bytes());
            b[34..36].copy_from_slice(&(value * 10).to_le_bytes());
            s.restore_extension(&b, c).unwrap();
        }
        s
    }
    fn bag(c: Career, family: Skill) -> Bag {
        let mut b = Bag::default();
        b.enable_loadout(c, Journey::Available).unwrap();
        if family == Skill::HandToHand {
            return b;
        }
        let item = crate::equipment::all_weapons()
            .find(|w| {
                let mut test = Bag::default();
                test.weapon = Some(w.item);
                melee_skills::weapon(test) == family && crate::equipment::allowed(c, w.item)
            })
            .unwrap()
            .item;
        b.add(item, 1);
        assert!(b.equip(Some(item), c));
        b
    }
    fn fighter() -> physical::Fighter {
        physical::Fighter {
            level: 50,
            stats: Values([100, 50, 80, 50, 50, 50, 40]),
            damage: 40,
            rank: 4,
            attack: 100,
            defense: 100,
            accuracy: 100,
            evasion: 100,
            staff: false,
            critical: false,
            critical_bonus: 0,
            critical_evasion: 0,
            critical_damage: 0,
            critical_defense: 0,
            damage_limit: 0,
            immune: false,
        }
    }
    fn rng(c: Career, seed: u64) -> melee_skills::State {
        let mut s = melee_skills::State::default();
        s.adopt(c, [0; 4]).unwrap();
        let mut b = s.encode();
        b[16..24].copy_from_slice(&seed.to_le_bytes());
        melee_skills::State::decode(&b, c).unwrap()
    }
    #[test]
    fn dark_knight_native_families_open_existing_skills_without_changing_six_job_permissions() {
        let c = career(Job::DarkKnight);
        for (id, family) in [
            (Id::Slice, Skill::Scythe),
            (Id::HardSlash, Skill::GreatSword),
            (Id::RagingAxe, Skill::Axe),
            (Id::ShieldBreak, Skill::GreatAxe),
        ] {
            assert!(job_permitted(id, Job::DarkKnight));
            let owned = bag(c, family);
            assert_eq!(
                eligibility(id, c, owned, skills(c, family, id.required_skill())),
                None,
                "{id:?}"
            );
            assert!(
                eligibility(id, c, owned, skills(c, family, id.required_skill() - 1)).is_some()
            );
        }
        for id in [
            Id::SecondScythe,
            Id::QuestedScythe,
            Id::MasterScythe,
            Id::SecondGreatSword,
            Id::QuestedGreatSword,
            Id::MasterGreatSword,
        ] {
            assert!(job_permitted(id, Job::DarkKnight), "{id:?}");
        }
        assert!(!job_permitted(Id::DancingEdge, Job::DarkKnight));
        assert!(!job_permitted(Id::HardSlash, Job::BlackMage));
        assert!(job_permitted(Id::Slice, Job::BlackMage));
    }
    #[test]
    fn legacy_rows_use_their_family_job_cap_and_earned_skill() {
        for (id, job) in [
            (Id::LegacyCombo, Job::Monk),
            (Id::LegacyWaspSting, Job::Thief),
            (Id::LegacyFastBlade, Job::Warrior),
            (Id::LegacyHeavySwing, Job::BlackMage),
        ] {
            let family = id.family();
            for candidate in Job::ALL {
                assert_eq!(
                    job_permitted(id, candidate),
                    melee_skills::cap(candidate, 75, family) > 0,
                    "{id:?} {candidate:?}"
                );
            }
            let c = career(job);
            let owned = bag(c, family);
            assert_eq!(
                eligibility(id, c, owned, skills(c, family, 4)),
                Some("Earn the required combat skill"),
                "{id:?}"
            );
            assert_eq!(
                eligibility(id, c, owned, skills(c, family, 5)),
                None,
                "{id:?}"
            );
        }
        let c = career(Job::Warrior);
        assert_eq!(
            eligibility(
                Id::LegacyFastBlade,
                c,
                bag(c, Skill::HandToHand),
                skills(c, Skill::Sword, 5),
            ),
            Some("Equip the matching weapon family")
        );
    }
    #[test]
    fn weapon_skills_earned_thresholds_owned_families_and_explicit_job_permissions() {
        validate_definition().unwrap();
        for id in Id::ALL {
            let job = match id {
                Id::RagingFists => Job::Monk,
                Id::DancingEdge => Job::Thief,
                Id::TrueStrike => Job::WhiteMage,
                _ => Job::Warrior,
            };
            let c = career(job);
            let b = bag(c, id.family());
            assert_eq!(
                eligibility(id, c, b, skills(c, id.family(), id.required_skill() - 1)),
                Some("Earn the required combat skill"),
                "{}",
                id.name()
            );
            assert_eq!(
                eligibility(id, c, b, skills(c, id.family(), id.required_skill())),
                None,
                "{}",
                id.name()
            );
            assert_eq!(Id::from_id(id.id()).unwrap(), id);
        }
        // re784: 1, 16, 32 and 176 are retail rows now (Combo, Wasp Sting,
        // Fast Blade, Heavy Swing); these ids have no row at all.
        // re791: 13, 30, 47 and 219 are the 290-357 rows now.
        for bad in [0, 195, 211, 227, u16::MAX] {
            assert!(Id::from_id(bad).is_err());
        }
        assert!(job_permitted(Id::TrueStrike, Job::RedMage));
        assert!(!job_permitted(Id::DancingEdge, Job::RedMage));
        assert!(!job_permitted(Id::RagingFists, Job::Warrior));
        let c = career(Job::BlackMage);
        let b = bag(c, Skill::Scythe);
        assert_eq!(b.weapon, Some(crate::inventory::Item::MandibularSickle));
        assert_eq!(
            eligibility(Id::Slice, c, b, skills(c, Skill::Scythe, 5)),
            None
        );
        let mut wrong = b;
        wrong.weapon = Some(crate::inventory::Item::OnionStaff);
        assert_eq!(
            eligibility(Id::Slice, c, wrong, skills(c, Skill::Scythe, 5)),
            Some("Equip the matching weapon family")
        );
        // re784: each family's first retail row.
        for (family, first) in [
            (Skill::Club, Id::PupShiningStrike),
            (Skill::HandToHand, Id::Combo),
            (Skill::Dagger, Id::WaspSting),
            (Skill::Staff, Id::HeavySwing),
            (Skill::Sword, Id::FastBlade),
            (Skill::GreatSword, Id::HardSlash),
            (Skill::Katana, Id::BladeRin),
            (Skill::Archery, Id::FlamingArrow),
        ] {
            assert_eq!(first_for_family(family), Some(first))
        }
    }
    #[test]
    fn weapon_skills_unlock_rows_are_earned_by_their_family_skill_and_their_quested_twin_stays_locked(
    ) {
        validate_definition().unwrap();
        for (id, job) in [
            (Id::SecondHandToHand, Job::Monk),
            (Id::SecondDagger, Job::Thief),
            (Id::SecondSword, Job::Warrior),
            (Id::SecondGreatSword, Job::Warrior),
            (Id::SecondAxe, Job::Warrior),
            (Id::SecondGreatAxe, Job::Warrior),
            (Id::SecondScythe, Job::Warrior),
            (Id::SecondPolearm, Job::Warrior),
            (Id::SecondClub, Job::WhiteMage),
            (Id::SecondStaff, Job::BlackMage),
        ] {
            let c = career(job);
            let b = bag(c, id.family());
            assert_eq!(
                eligibility(id, c, b, skills(c, id.family(), id.required_skill() - 1)),
                Some("Earn the required combat skill"),
                "{}",
                id.name()
            );
            assert_eq!(
                eligibility(id, c, b, skills(c, id.family(), id.required_skill())),
                None,
                "{}",
                id.name()
            );
            assert_eq!(Id::from_id(id.id()).unwrap(), id);
        }
        // The quested twin passes the shared family/job/skill gate once its tier
        // is earned and is still refused until its own earned station step.
        let c = career(Job::Warrior);
        let b = bag(c, Skill::Sword);
        let s = skills(c, Skill::Sword, Id::QuestedSword.required_skill());
        assert_eq!(eligibility(Id::QuestedSword, c, b, s), None);
        assert_eq!(
            crate::weapon_skill_unlocks::unlock_blocker(Default::default(), Id::QuestedSword),
            Some("Awaken this weapon skill at your home job station first")
        );
        // Permissions stay on the frozen job ranks; no new job table is authored.
        assert!(job_permitted(Id::SecondHandToHand, Job::Monk));
        assert!(!job_permitted(Id::SecondHandToHand, Job::WhiteMage));
        assert!(!job_permitted(Id::QuestedStaff, Job::RedMage));
        assert!(job_permitted(Id::QuestedStaff, Job::BlackMage));
    }
    #[test]
    fn weapon_skills_legacy_rows_resolve_without_widening_the_source_record() {
        // The four legacy commands are derived rows: they resolve through this
        // catalogue but never join the eight source-bound WSK1 rows.
        assert_eq!(Id::ALL.len(), 8);
        for (id, family, hits) in [
            (Id::LegacyCombo, Skill::HandToHand, 3),
            (Id::LegacyWaspSting, Skill::Dagger, 1),
            (Id::LegacyFastBlade, Skill::Sword, 2),
            (Id::LegacyHeavySwing, Skill::Staff, 1),
        ] {
            assert_eq!(Id::from_id(id.id()).unwrap(), id);
            assert_eq!(id.family(), family);
            assert_eq!(id.required_skill(), 5);
            assert_eq!(definition(id).hits, hits);
            assert!(!Id::ALL.contains(&id));
        }
        assert!(Id::from_id(42_044).is_err());
    }
    #[test]
    fn weapon_skills_source_rows_reject_runtime_coefficient_and_permission_mismatch() {
        for (id, line) in Id::ALL.into_iter().zip(SOURCE.lines().skip(3).take(8)) {
            validate_row(id, line).unwrap();
            let changed = line.replace("hits", "hits9");
            assert!(validate_row(id, &changed).is_err());
            let changed = line.replacen("fTP", "fTP9", 1);
            assert!(validate_row(id, &changed).is_err());
            let changed = line.replace("STR", "STR9").replace("DEX", "DEX9");
            assert!(validate_row(id, &changed).is_err());
            let changed = if line.contains("all-native-club") {
                line.replace("all-native-club", "WAR-main-support")
            } else {
                line.replace("-main-", "-RDM-main-")
            };
            assert!(validate_row(id, &changed).is_err());
        }
        let hard = SOURCE.lines().find(|l| l.starts_with("ws 48 ")).unwrap();
        assert!(validate_row(Id::HardSlash, &hard.replace("damageTP", "accuracyTP")).is_err());
        let true_strike = SOURCE.lines().find(|l| l.starts_with("ws 166 ")).unwrap();
        assert!(validate_row(
            Id::TrueStrike,
            &true_strike.replace("bonus-30,-15,0", "bonus0,0,0")
        )
        .is_err());
        assert!(validate_row(
            Id::TrueStrike,
            &true_strike.replace(" always-critical-if-hit", "")
        )
        .is_err());
    }
    #[test]
    fn weapon_skills_context_strict_codec_adoption_preserves_old_records_and_rng() {
        let c = career(Job::Warrior);
        let b = bag(c, Skill::GreatSword);
        let s = skills(c, Skill::GreatSword, 5);
        let mut attrs = attributes::Context::default();
        attrs.adopt(c, b, true).unwrap();
        let mut p = physical::Context::default();
        p.adopt(c, attrs, s, true).unwrap();
        let old = (s.encode(), s.encode_extension(), p.encode(), attrs.encode());
        let mut context = Context::default();
        assert!(context.adopt(c, p, s, false).is_err());
        assert_eq!(context.encode(), [0; 64]);
        assert!(context.adopt(c, p, s, true).unwrap());
        assert!(!context.adopt(c, p, s, true).unwrap());
        context.validate(c, p, s).unwrap();
        assert_eq!(
            old,
            (s.encode(), s.encode_extension(), p.encode(), attrs.encode())
        );
        let bytes = context.encode();
        assert_eq!(Context::decode(&bytes).unwrap(), context);
        for at in [0, 4, 8, 16, 24, 32, 40, 63] {
            let mut bad = bytes;
            bad[at] ^= 1;
            assert!(Context::decode(&bad).is_err());
        }
        assert!(Context::decode(&bytes[..63]).is_err());
        assert!(context
            .validate(c, physical::Context::default(), s)
            .is_err());
        assert!(context
            .validate(c, p, melee_skills::State::default())
            .is_err());
        let mut effects = crate::weapon_skill_effects::Field::default();
        effects.apply(111, 10800, 7, 9).unwrap();
        effects.validate(context, 7, 9, &[111]).unwrap();
        assert!(effects.validate(context, 8, 9, &[111]).is_err());
        assert!(effects.validate(context, 7, 8, &[111]).is_err());
        assert!(effects.validate(context, 7, 9, &[112]).is_err());
        effects.tick();
        assert_eq!(effects.remaining(111), 10799);
    }
    #[test]
    fn weapon_skills_context_revision2_encodes_and_revision1_record_still_loads() {
        let c = career(Job::Warrior);
        let b = bag(c, Skill::GreatSword);
        let s = skills(c, Skill::GreatSword, 5);
        let mut attrs = attributes::Context::default();
        attrs.adopt(c, b, true).unwrap();
        let mut p = physical::Context::default();
        p.adopt(c, attrs, s, true).unwrap();
        let mut context = Context::default();
        assert!(context.adopt(c, p, s, true).unwrap());
        let bytes = context.encode();
        // The written record is revision 2 over the current source, with the
        // same three dependencies and zero padding.
        assert_eq!(&bytes[..4], b"WSK1");
        assert_eq!(u32::from_le_bytes(bytes[4..8].try_into().unwrap()), 2);
        assert_eq!(
            u64::from_le_bytes(bytes[8..16].try_into().unwrap()),
            identity()
        );
        assert_eq!(
            u64::from_le_bytes(bytes[16..24].try_into().unwrap()),
            physical::identity()
        );
        assert_eq!(
            u64::from_le_bytes(bytes[24..32].try_into().unwrap()),
            crate::extra_skills::identity()
        );
        assert_eq!(
            u64::from_le_bytes(bytes[32..40].try_into().unwrap()),
            melee_skills::identity()
        );
        assert!(bytes[40..].iter().all(|v| *v == 0));
        assert_eq!(Context::decode(&bytes).unwrap(), context);
        // A revision 1 record, built by hand from the frozen identity, still
        // loads and re-encodes as revision 2 in place.
        let mut revision1 = bytes;
        revision1[4..8].copy_from_slice(&1u32.to_le_bytes());
        revision1[8..16].copy_from_slice(&REVISION1_IDENTITY.to_le_bytes());
        assert_ne!(REVISION1_IDENTITY, identity());
        let loaded = Context::decode(&revision1).unwrap();
        assert!(loaded.enabled());
        assert_eq!(loaded.encode(), bytes);
        // Everything outside the two revisions is refused.
        for revision in [0u32, 3, 4, u32::MAX] {
            let mut bad = bytes;
            bad[4..8].copy_from_slice(&revision.to_le_bytes());
            assert!(Context::decode(&bad).is_err(), "revision {revision}");
        }
        // The current identity under revision 1 and the old identity under
        // revision 2 are both mismatches, not aliases.
        let mut bad = bytes;
        bad[4..8].copy_from_slice(&1u32.to_le_bytes());
        assert!(Context::decode(&bad).is_err());
        let mut bad = revision1;
        bad[4..8].copy_from_slice(&2u32.to_le_bytes());
        assert!(Context::decode(&bad).is_err());
        for at in [8, 16, 24, 32] {
            for record in [bytes, revision1] {
                let mut bad = record;
                bad[at] ^= 1;
                assert!(Context::decode(&bad).is_err(), "dependency {at}");
            }
        }
        for at in [40, 48, 56, 63] {
            let mut bad = revision1;
            bad[at] = 1;
            assert!(Context::decode(&bad).is_err(), "padding {at}");
        }
        assert_eq!(Context::decode(&[0; 64]).unwrap(), Context::default());
    }
    #[test]
    fn weapon_skills_revision2_record_and_replaced_policy_line_hold() {
        validate_definition().unwrap();
        assert_eq!(SOURCE.lines().count(), 18);
        assert!(SOURCE.lines().eq(LINES));
        let record = SOURCE.lines().nth(1).unwrap();
        assert!(
            record.starts_with("record WSK1 revision2 fixed64 "),
            "{record}"
        );
        assert!(record.contains("requires-campaign-MEL1-SKX1"));
        assert!(record.contains("no-grants"));
        assert!(record.contains("preserve-old-identities-and-rng"));
        let policy = SOURCE.lines().nth(17).unwrap();
        assert_eq!(
            policy,
            "policy no-rangedWS companion-or-Maat-producer-permission no-resource-refill old-commands-shared-derived-rows"
        );
        assert!(!policy.contains("no-old-command-rewrite"));
        assert!(!policy.contains("skillchain"));
        assert!(policy.contains("no-rangedWS"));
        // The eight source-bound rows stay the whole frozen table; the four
        // legacy commands resolve through their derived table instead of a
        // ninth source row.
        assert_eq!(Id::ALL.len(), 8);
        for (id, line) in Id::ALL.into_iter().zip(SOURCE.lines().skip(3).take(8)) {
            assert_eq!(Id::from_id(id.id()).unwrap(), id);
            assert!(line.starts_with(&format!("ws {} ", id.id())));
        }
        for id in crate::legacy_weapon_skills::EVERY {
            assert_eq!(Id::from_id(id.id()).unwrap(), id);
            assert!(!Id::ALL.contains(&id));
        }
    }
    #[test]
    fn weapon_skills_numeric_base_ftp_tp_axis_forced_critical_and_tp_return() {
        let a = fighter();
        let d = fighter();
        assert_eq!(physical::fstr(100, 80, 4), 6);
        assert_eq!(base_damage(Id::HardSlash, 0, 1000, a, d), 114);
        assert_eq!(base_damage(Id::HardSlash, 0, 2000, a, d), 133);
        assert_eq!(base_damage(Id::HardSlash, 0, 3000, a, d), 152);
        assert_eq!(base_damage(Id::RagingAxe, 0, 3000, a, d), 152);
        assert_eq!(base_damage(Id::RagingAxe, 1, 3000, a, d), 76);
        assert_eq!(base_damage(Id::RagingFists, 0, 3000, a, d), 152);
        // re784: the retail Dancing Edge (fTP 1.1875, accuracy 0/40/100
        // points = 0/20/50%) and True Strike (-50/10/50 points); the hit rate
        // stays clamped at 95.
        assert_eq!(base_damage(Id::DancingEdge, 0, 1000, a, d), 91);
        assert_eq!(base_damage(Id::DancingEdge, 0, 3000, a, d), 91);
        assert_eq!(hit_chance(Id::DancingEdge, 1000, a, d), 75);
        assert_eq!(hit_chance(Id::DancingEdge, 2000, a, d), 95);
        assert_eq!(hit_chance(Id::TrueStrike, 1000, a, d), 50);
        assert_eq!(hit_chance(Id::TrueStrike, 2000, a, d), 80);
        assert_eq!(hit_chance(Id::TrueStrike, 3000, a, d), 95);
        assert_eq!(
            physical::weapon_skill_damage_with_draws(a, d, 114, false, 0, 0, false),
            79
        );
        assert_eq!(
            physical::weapon_skill_damage_with_draws(a, d, 114, true, 0, 0, false),
            193
        );
        assert_eq!(
            physical::weapon_skill_damage_with_draws(a, d, 114, false, 0, 0, true),
            0
        );
        assert_eq!(physical::damage_with_draws(a, d, false, 0, 0), 32);
        assert_eq!(
            (tp_return(0, 240), tp_return(1, 240), tp_return(4, 600)),
            (64, 10, 10)
        );
    }
    #[test]
    fn weapon_skills_per_hit_rng_misses_immunity_critical_and_defense_cancel() {
        let c = career(Job::Warrior);
        let a = fighter();
        let d = fighter();
        let p = physical::DefenseProfile::default();
        let mut saw_hit = false;
        let mut saw_miss = false;
        for seed in (1..400u64).map(|s| s.wrapping_mul(0x9e37_79b9_7f4a_7c15)) {
            let mut actual = rng(c, seed);
            let mut expected = actual;
            let hit = expected.roll(hit_chance(Id::TrueStrike, 1000, a, d));
            let out = resolve_hit(Id::TrueStrike, 0, 1000, a, d, p, &mut actual);
            if hit {
                saw_hit = true;
                assert!(out.landed);
                let manual = physical::resolve_weapon_skill(a, d, p, 96, true, &mut expected);
                assert_eq!(out.defense, manual);
            } else {
                saw_miss = true;
                assert!(!out.landed);
                assert_eq!(out.defense.damage, 0);
            }
            assert_eq!(actual.encode(), expected.encode());
            if saw_hit && saw_miss {
                break;
            }
        }
        assert!(saw_hit && saw_miss);
        let mut state = rng(c, 42);
        let before = state;
        let mut immune = d;
        immune.immune = true;
        assert!(!resolve_hit(Id::RagingFists, 0, 1000, a, immune, p, &mut state).landed);
        assert!(!resolve_hit(Id::RagingFists, 5, 1000, a, d, p, &mut state).landed);
        assert_eq!(state, before);
        let parry = Skill::DEFENSIVE
            .iter()
            .position(|s| *s == Skill::Parry)
            .unwrap();
        let mut p = p;
        p.eligible[parry] = true;
        p.skills[parry] = 250;
        let cancelled = (1..2000)
            .find_map(|seed| {
                let mut s = rng(c, seed);
                let outcome = resolve_hit(Id::HardSlash, 0, 1000, a, d, p, &mut s);
                (outcome.defense.defense == Some(Skill::Parry)).then_some(outcome)
            })
            .unwrap();
        assert_eq!(cancelled.defense.damage, 0);
        assert!(!cancelled.landed);
    }
    #[test]
    fn weapon_skills_one_two_five_hit_shapes_have_independent_saved_draws() {
        let c = career(Job::Warrior);
        let a = fighter();
        let d = fighter();
        let p = physical::DefenseProfile::default();
        for (id, count) in [
            (Id::HardSlash, 1),
            (Id::RagingAxe, 2),
            (Id::DancingEdge, 5),
            (Id::RagingFists, 5),
        ] {
            assert_eq!(definition(id).hits, count);
            let mut actual = rng(c, 500);
            let mut manual = actual;
            for hit in 0..count {
                let hit_check = manual.roll(hit_chance(id, 2000, a, d));
                let result = resolve_hit(id, hit, 2000, a, d, p, &mut actual);
                assert_eq!(result.landed, hit_check);
                if hit_check {
                    assert_eq!(
                        result.defense,
                        physical::resolve_weapon_skill(
                            a,
                            d,
                            p,
                            base_damage(id, hit, 2000, a, d),
                            false,
                            &mut manual
                        )
                    );
                }
                assert_eq!(actual, manual);
            }
            let before = actual;
            assert!(!resolve_hit(id, count, 2000, a, d, p, &mut actual).landed);
            assert_eq!(actual, before);
        }
    }
    #[test]
    fn weapon_skills_shield_break_real_duration_resistance_and_no_immunity_draw() {
        let c = career(Job::Warrior);
        let mut s = rng(c, 14);
        let before = s;
        assert_eq!(resolve_effect(1000, true, 1, &mut s), None);
        assert_eq!(s, before);
        let mut full = [false; 3];
        let mut half = false;
        let mut failed = false;
        for seed in 1..2000 {
            for (i, tp) in [1000, 2000, 3000].into_iter().enumerate() {
                let mut s = rng(c, seed);
                match resolve_effect(tp, false, 1, &mut s) {
                    Some(n) if n == [10800, 14400, 18000][i] => full[i] = true,
                    Some(n) => {
                        assert_eq!(n, [5400, 7200, 9000][i]);
                        half = true
                    }
                    None => failed = true,
                }
            }
            if full.iter().all(|v| *v) && half && failed {
                break;
            }
        }
        assert!(full.iter().all(|v| *v) && half && failed);
        let mut successful = false;
        for seed in 1..2000 {
            let mut s = rng(c, seed);
            if let Some(n) = resolve_effect(3000, false, 2, &mut s) {
                assert_eq!(n, 9000);
                successful = true;
                break;
            }
        }
        assert!(successful);
    }
}
