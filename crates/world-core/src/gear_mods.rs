//! What the `other` column of the kept gear tables (`crate::kept_gear`,
//! `crate::drop_gear`) and the latent bonuses do.
//!
//! A modifier is named as LandSandBoat's `scripts/enum/mod.lua` names it. A
//! name is either a [`Mod`], which some rule of the engine reads, or one of
//! [`IDLE`], which nothing reads; a table that holds any other name does not
//! load.
//!
//! `content/lsb/gear-latents.tsv` holds the bonuses that count only while a
//! [`Condition`] holds. The authority judges it (`State::gear`); what it
//! cannot judge never counts ([`Latent::running`]).
//!
//! Units are LandSandBoat's: haste, damage taken in 1/10000, movement and
//! the chances in percent, Regen and Refresh per three seconds, healing per
//! ten seconds of rest.
use std::{collections::HashMap, sync::OnceLock};

use crate::{inventory::Bag, jobs::Career, kept_gear::Row, loadout::Slot};

pub const LATENT_SOURCE: &str = include_str!("../content/lsb/gear-latents.tsv");

macro_rules! mods {
    ($($variant:ident $name:literal,)*) => {
        /// A modifier some rule reads.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum Mod { $($variant,)* }
        impl Mod {
            pub const ALL: &'static [Self] = &[$(Self::$variant,)*];
            pub fn name(self) -> &'static str {
                match self { $(Self::$variant => $name,)* }
            }
        }
    };
}
mods! {
    Hp "HP", Mp "MP", HpPercent "HPP", MpPercent "MPP",
    HpToMp "CONVHPTOMP", MpToHp "CONVMPTOHP",
    Str "STR", Dex "DEX", Vit "VIT", Agi "AGI", Int "INT", Mnd "MND", Chr "CHR",
    Defense "DEF", DefensePercent "DEFP",
    Accuracy "ACC", RangedAccuracy "RACC", Attack "ATT", RangedAttack "RATT",
    Evasion "EVA", Enmity "ENMITY", Damage "DMG_RATING",
    Haste "HASTE_GEAR", StoreTp "STORETP", SubtleBlow "SUBTLE_BLOW",
    DoubleAttack "DOUBLE_ATTACK", TripleAttack "TRIPLE_ATTACK",
    Zanshin "ZANSHIN", Counter "COUNTER", KickAttack "KICK_ATTACK_RATE",
    Critical "CRITHITRATE", CriticalEvasion "CRITICAL_HIT_EVASION",
    CriticalDamage "CRIT_DMG_INCREASE",
    HandToHand "HTH", Dagger "DAGGER", Sword "SWORD", GreatSword "GSWORD",
    Axe "AXE", GreatAxe "GAXE", Scythe "SCYTHE", Polearm "POLEARM",
    Katana "KATANA", GreatKatana "GKATANA", Club "CLUB", Staff "STAFF",
    Archery "ARCHERY", Marksmanship "MARKSMAN", Throwing "THROW",
    Guard "GUARD", EvasionSkill "EVASION", Shield "SHIELD", Parry "PARRY",
    MagicAccuracy "MACC", MagicAttack "MATT", MagicDefense "MDEF",
    MagicEvasion "MEVA",
    FireEvasion "FIRE_MEVA", IceEvasion "ICE_MEVA", WindEvasion "WIND_MEVA",
    EarthEvasion "EARTH_MEVA", ThunderEvasion "THUNDER_MEVA",
    WaterEvasion "WATER_MEVA", LightEvasion "LIGHT_MEVA", DarkEvasion "DARK_MEVA",
    FireAccuracy "FIRE_MACC", IceAccuracy "ICE_MACC", WindAccuracy "WIND_MACC",
    EarthAccuracy "EARTH_MACC", ThunderAccuracy "THUNDER_MACC",
    WaterAccuracy "WATER_MACC", LightAccuracy "LIGHT_MACC", DarkAccuracy "DARK_MACC",
    Divine "DIVINE", Healing "HEALING", Enhancing "ENHANCE",
    Enfeebling "ENFEEBLE", Elemental "ELEM", Dark "DARK", Ninjutsu "NINJUTSU",
    Blue "BLUE", Summoning "SUMMONING",
    CurePotency "CURE_POTENCY", CureReceived "CURE_POTENCY_RCVD",
    FastCast "FASTCAST", ConserveMp "CONSERVE_MP",
    SpellInterruption "SPELLINTERRUPT",
    BurstBonus "MAGIC_BURST_BONUS_CAPPED", KeptBurstBonus "MAG_BURST_BONUS",
    BurstBonusUncapped "MAGIC_BURST_BONUS_UNCAPPED",
    Perpetuation "PERPETUATION_REDUCTION",
    DamageTaken "DMG", PhysicalTaken "DMGPHYS", MagicTaken "DMGMAGIC",
    RangedTaken "DMGRANGE", BreathTaken "DMGBREATH",
    Regen "REGEN", RegenDown "REGEN_DOWN", Refresh "REFRESH",
    RegainDown "REGAIN_DOWN",
    RestHp "HPHEAL", RestMp "MPHEAL",
    DualWield "DUAL_WIELD", MartialArts "MARTIAL_ARTS",
    MoveSpeed "MOVE_SPEED_GEAR_BONUS", MoveSpeedStacking "MOVE_SPEED_STACKABLE",
    BeastKiller "BEAST_KILLER", PlantoidKiller "PLANTOID_KILLER",
    AquanKiller "AQUAN_KILLER", BirdKiller "BIRD_KILLER",
    UndeadKiller "UNDEAD_KILLER", ArcanaKiller "ARCANA_KILLER",
    DragonKiller "DRAGON_KILLER",
    SleepResist "SLEEPRES", PoisonResist "POISONRES", ParalyzeResist "PARALYZERES",
    BlindResist "BLINDRES", SilenceResist "SILENCERES", PetrifyResist "PETRIFYRES",
    BindResist "BINDRES", StunResist "STUNRES", VirusResist "VIRUSRES",
    OnlyRace "EQUIPMENT_ONLY_RACE",
    EffectType "ITEM_ADDEFFECT_TYPE", EffectChance "ITEM_ADDEFFECT_CHANCE",
    EffectDamage "ITEM_ADDEFFECT_DMG", EffectElement "ITEM_ADDEFFECT_ELEMENT",
    EffectStatus "ITEM_ADDEFFECT_STATUS", EffectPower "ITEM_ADDEFFECT_POWER",
    EffectDuration "ITEM_ADDEFFECT_DURATION",
    AbsorbToMp "ABSORB_DMG_TO_MP",
    ChakraPercent "CHAKRA_MULT",
    ChakraRemoval "CHAKRA_REMOVAL",
    CounterstanceEffect "COUNTERSTANCE_EFFECT",
    CounterDamage "COUNTER_DAMAGE",
    CoverSeconds "COVER_DURATION",
    CoverToMp "COVER_TO_MP",
    CriticalDefense "CRIT_DEF_BONUS",
    CurseResist "CURSERES",
    GravityResist "GRAVITYRES",
    DoubleAttackDamage "DOUBLE_ATTACK_DMG",
    TripleAttackDamage "TRIPLE_ATTACK_DMG",
    EnspellDamage "ENSPELL_DMG_BONUS",
    KickDamage "KICK_DMG",
    MeditateSeconds "MEDITATE_DURATION",
    NullMagic "NULL_MAGICAL_DAMAGE",
    NullPhysical "NULL_PHYSICAL_DAMAGE",
    NullRanged "NULL_RANGED_DAMAGE",
    RampartSeconds "RAMPART_DURATION",
    SentinelEffect "SENTINEL_EFFECT",
    ShieldBash "SHIELD_BASH",
    SpikesDamage "SPIKES_DMG_BONUS",
    EyeCounter "THIRD_EYE_COUNTER_RATE",
    WarcrySeconds "WARCRY_DURATION",
    EarthAbsorb "EARTH_ABSORB",
    IceAbsorb "ICE_ABSORB",
    ThunderAbsorb "LTNG_ABSORB",
    WaterAbsorb "WATER_ABSORB",
    DarkAbsorb "DARK_ABSORB",
    BarspellEvasion "BARSPELL_AMOUNT",
    BarspellDefense "BARSPELL_MDEF_BONUS",
    BloodBoon "BLOOD_BOON",
    PactDelay "BP_DELAY",
    BreathDamage "BREATH_DMG_DEALT",
    CharmTime "CHARM_TIME",
    Cooking "COOK",
    DayDamage "DAY_NUKE_BONUS",
    DayPerpetuation "DAY_REDUCTION",
    WeatherPerpetuation "WEATHER_REDUCTION",
    EarthTp "EARTH_FTP_BONUS",
    FireTp "FIRE_FTP_BONUS",
    ThunderTp "THUNDER_FTP_BONUS",
    AbsorbSeconds "ENHANCES_ABSORB_EFFECTS",
    DrainAspir "ENH_DRAIN_ASPIR",
    FencerCritical "FENCER_CRITHITRATE",
    FencerTp "FENCER_TP_BONUS",
    Finale "FINALE_EFFECT",
    Lullaby "LULLABY_EFFECT",
    Madrigal "MADRIGAL_EFFECT",
    Mambo "MAMBO_EFFECT",
    March "MARCH_EFFECT",
    Paeon "PAEON_EFFECT",
    Prelude "PRELUDE_EFFECT",
    Singing "SINGING",
    StringSkill "STRING",
    WindSkill "WIND",
    SongCast "SONG_SPELLCASTING_TIME",
    SongRecast "SONG_RECAST_DELAY",
    Gilfinder "GILFINDER",
    TreasureHunter "TREASURE_HUNTER",
    GrimoireCast "GRIMOIRE_SPELLCASTING",
    HalfCarbuncle "HALF_PERPETUATION_CARBUNCLE",
    SpiritCast "SPIRIT_CAST_REDUCTION",
    HighJumpEnmity "HIGH_JUMP_ENMITY_REDUCTION",
    JumpTp "JUMP_TP_BONUS",
    WyvernBreath "WYVERN_BREATH",
    WyvernTraits "WYVERN_SUBJOB_TRAITS",
    JigDuration "JIG_DURATION",
    StepAccuracy "STEP_ACCURACY",
    FlourishAccuracy "VFLOURISH_MACC",
    WaltzPotency "WALTZ_POTENCY",
    RandomDeal "RANDOM_DEAL_BONUS",
    JugLevel "JUG_LEVEL_RANGE",
    RewardHp "REWARD_HP_BONUS",
    Tame "TAME",
    MagicCritical "MAGIC_CRITHITRATE",
    MagicCriticalDamage "MAGIC_CRIT_DMG_INCREASE",
    MugEffect "MUG_EFFECT",
    Steal "STEAL",
    NinjaTool "NINJA_TOOL",
    NinjutsuDamage "NIN_NUKE_BONUS_GEAR",
    OccultAcumen "OCCULT_ACUMEN",
    RapidShot "RAPID_SHOT",
    Recycle "RECYCLE",
    Snapshot "SNAPSHOT",
    RegenPotency "REGEN_MULTIPLIER",
    RepairPotency "REPAIR_POTENCY",
    SkillchainDamage "SKILLCHAINDMG",
    WeaponSkillAccuracy "WSACC",
}

/// The names of the tables no rule reads: the engine has no such rule, or
/// the piece only marks something.
pub const IDLE: &[&str] = &[
    // A Vigil weapon's: `crate::weapon_points` opens its skill by its points.
    "ADDS_WEAPONSKILL",
    // The engine has neither Alacrity nor Celerity.
    "ALACRITY_CELERITY_EFFECT",
    // Spends a virtue stone a swing, an item the engine does not have.
    "AMMO_SWING",
    // Nothing charms the player.
    "CHARMRES",
    // Nothing kills the player outright.
    "DEATHRES",
    // The two scripted weapons' effects are `HitEffect`'s, by their ids.
    "ITEM_ADDEFFECT_SCRIPTED",
    // Which burst the client draws.
    "ITEM_SUBEFFECT",
    // Rolls have no bonus for a job in the party.
    "JOB_BONUS_CHANCE",
    // Only counts the piece's latents, which have a table of their own.
    "LATENTS",
    // No one sings a Mazurka here.
    "MAZURKA_EFFECT",
    // Marks a race's set.
    "RSE",
    // Nothing casts Slow on the player.
    "SLOWRES",
    // The engine has no Sublimation.
    "SUBLIMATION_BONUS",
];

impl Mod {
    /// A name of the tables: a modifier, `None` for one nothing reads.
    pub fn decode(name: &str) -> Result<Option<Self>, String> {
        static AT: OnceLock<HashMap<&'static str, Mod>> = OnceLock::new();
        if let Some(m) = AT
            .get_or_init(|| Self::ALL.iter().map(|m| (m.name(), *m)).collect())
            .get(name)
        {
            return Ok(Some(*m));
        }
        if IDLE.contains(&name) {
            return Ok(None);
        }
        Err(format!("Unknown gear modifier {name}"))
    }
    /// Magic evasion against an element (0 fire, ice, wind, earth, thunder,
    /// water, light, 7 dark).
    pub fn element_evasion(element: u8) -> Option<Self> {
        [
            Self::FireEvasion,
            Self::IceEvasion,
            Self::WindEvasion,
            Self::EarthEvasion,
            Self::ThunderEvasion,
            Self::WaterEvasion,
            Self::LightEvasion,
            Self::DarkEvasion,
        ]
        .get(usize::from(element))
        .copied()
    }
    /// The chance to take an element's damage as healing, in the same order;
    /// the pieces hold five.
    pub fn element_absorb(element: u8) -> Option<Self> {
        match element {
            1 => Some(Self::IceAbsorb),
            3 => Some(Self::EarthAbsorb),
            4 => Some(Self::ThunderAbsorb),
            5 => Some(Self::WaterAbsorb),
            7 => Some(Self::DarkAbsorb),
            _ => None,
        }
    }
    /// Magic accuracy of an element's spells, in the same order.
    pub fn element_accuracy(element: u8) -> Option<Self> {
        [
            Self::FireAccuracy,
            Self::IceAccuracy,
            Self::WindAccuracy,
            Self::EarthAccuracy,
            Self::ThunderAccuracy,
            Self::WaterAccuracy,
            Self::LightAccuracy,
            Self::DarkAccuracy,
        ]
        .get(usize::from(element))
        .copied()
    }
    pub fn weapon_skill(skill: crate::melee_skills::Skill) -> Option<Self> {
        use crate::melee_skills::Skill as S;
        Some(match skill {
            S::HandToHand => Self::HandToHand,
            S::Dagger => Self::Dagger,
            S::Sword => Self::Sword,
            S::GreatSword => Self::GreatSword,
            S::Axe => Self::Axe,
            S::GreatAxe => Self::GreatAxe,
            S::Scythe => Self::Scythe,
            S::Polearm => Self::Polearm,
            S::Katana => Self::Katana,
            S::GreatKatana => Self::GreatKatana,
            S::Club => Self::Club,
            S::Staff => Self::Staff,
            S::Archery => Self::Archery,
            S::Marksmanship => Self::Marksmanship,
            S::Throwing => Self::Throwing,
            S::Guard => Self::Guard,
            S::Evasion => Self::EvasionSkill,
            S::Shield => Self::Shield,
            S::Parry => Self::Parry,
        })
    }
    pub fn magic_skill(skill: crate::magic_skills::Skill) -> Option<Self> {
        use crate::magic_skills::Skill as S;
        Some(match skill {
            S::Divine => Self::Divine,
            S::Healing => Self::Healing,
            S::Enhancing => Self::Enhancing,
            S::Enfeebling => Self::Enfeebling,
            S::Elemental => Self::Elemental,
            S::Dark => Self::Dark,
            S::Ninjutsu => Self::Ninjutsu,
            S::Blue => Self::Blue,
            S::Singing => return None,
        })
    }
}

/// The chance to land (`control_magic::resist_threshold`, in percent) of a
/// spell against a target with `evasion` more magic evasion: LandSandBoat's
/// slope, a point each above even odds and half a point below them.
pub fn evaded(threshold: u8, evasion: i32) -> u8 {
    let from = i32::from(threshold);
    let whole = evasion.min((from - 50).max(0));
    (from - whole - (evasion - whole) / 2).clamp(5, 95) as u8
}

/// Parse an `other` column: the modifiers some rule reads.
pub(crate) fn parse(other: &str) -> Result<Vec<(Mod, i32)>, String> {
    // The kept table's two rows with their latent written out.
    if other == "-" || other.starts_with("latent ") {
        return Ok(Vec::new());
    }
    let mut out: Vec<(Mod, i32)> = Vec::new();
    for part in other.split(", ") {
        let (name, value) = part
            .rsplit_once(' ')
            .ok_or_else(|| format!("Invalid gear modifier {part}"))?;
        let value: i32 = value
            .parse()
            .map_err(|_| format!("Invalid gear modifier {part}"))?;
        if let Some(m) = Mod::decode(name)? {
            if out.iter().any(|(have, _)| *have == m) {
                return Err(format!("Repeated gear modifier {part}"));
            }
            out.push((m, value));
        }
    }
    Ok(out)
}

/// When a latent bonus counts, with LandSandBoat's reading of the parameter.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Condition {
    HpUnderPercent,
    HpOverPercent,
    MpUnderPercent,
    MpOver,
    TpUnder,
    TpOver,
    Subjob,
    /// The avatar or spirit called (`summoner::Summon`'s order).
    Pet,
    WeaponDrawn,
    WeaponSheathed,
    /// A status, by its number.
    Status,
    PartyMembers,
    PartyMembersInZone,
    JobInParty,
    SongOrRoll,
    /// 0 from 6 to 18, 1 from 18 to 6, 2 from 17 to 7.
    TimeOfDay,
    Firesday,
    Darksday,
    MoonPhase,
    EquippedInSlot,
    Weather,
    WeatherElement,
    Food,
    JobLevel,
    /// 0 a region of the own nation, 1 any other, with Signet.
    NationControl,
    Ecosystem,
}
impl Condition {
    fn decode(name: &str) -> Result<Self, String> {
        Ok(match name {
            "hp_under_percent" => Self::HpUnderPercent,
            "hp_over_percent" => Self::HpOverPercent,
            "mp_under_percent" => Self::MpUnderPercent,
            "mp_over" => Self::MpOver,
            "tp_under" => Self::TpUnder,
            "tp_over" => Self::TpOver,
            "subjob" => Self::Subjob,
            "pet_id" => Self::Pet,
            "weapon_drawn" => Self::WeaponDrawn,
            "weapon_sheathed" => Self::WeaponSheathed,
            "status_effect_active" => Self::Status,
            "party_members" => Self::PartyMembers,
            "party_members_in_zone" => Self::PartyMembersInZone,
            "job_in_party" => Self::JobInParty,
            "song_roll_active" => Self::SongOrRoll,
            "time_of_day" => Self::TimeOfDay,
            "firesday" => Self::Firesday,
            "darksday" => Self::Darksday,
            "moon_phase" => Self::MoonPhase,
            "equipped_in_slot" => Self::EquippedInSlot,
            "weather_condition" => Self::Weather,
            "weather_element" => Self::WeatherElement,
            "food_active" => Self::Food,
            "job_level_above" => Self::JobLevel,
            "nation_control" => Self::NationControl,
            "vs_ecosystem" => Self::Ecosystem,
            _ => return Err(format!("Unknown latent condition {name}")),
        })
    }
}

/// Statuses the engine's player never has: Amnesia (no monster's move gives
/// it) and Allied Tags (no Campaign).
pub const ABSENT_STATUSES: [i32; 2] = [16, 267];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Latent {
    pub item: u32,
    /// `None`: nothing reads the modifier.
    pub modifier: Option<Mod>,
    pub value: i32,
    pub condition: Condition,
    pub parameter: i32,
}
impl Latent {
    /// Whether the bonus can ever count.
    pub fn running(&self) -> bool {
        let Some(m) = self.modifier else {
            return false;
        };
        if self.condition == Condition::Status && ABSENT_STATUSES.contains(&self.parameter) {
            return false;
        }
        // The maximum cannot hang on the share of itself that is left.
        !(MAXIMUM.contains(&m)
            && matches!(
                self.condition,
                Condition::HpUnderPercent
                    | Condition::HpOverPercent
                    | Condition::MpUnderPercent
                    | Condition::MpOver
            ))
    }
    fn of_career(&self) -> bool {
        matches!(self.condition, Condition::JobLevel | Condition::Subjob)
    }
    /// The conditions the career alone answers.
    fn career_holds(&self, career: Career) -> bool {
        match self.condition {
            Condition::JobLevel => {
                i32::from(crate::melee_skills::career_level(career)) >= self.parameter
            }
            Condition::Subjob => career
                .support()
                .selected()
                .is_some_and(|j| j as i32 == self.parameter),
            _ => false,
        }
    }
}

fn parse_latents(source: &str) -> Result<HashMap<u32, Vec<Latent>>, String> {
    let mut lines = source
        .lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty());
    if lines.next() != Some("id\tmodifier\tvalue\tcondition\tparameter") {
        return Err("Invalid gear latent header".into());
    }
    let mut out: HashMap<u32, Vec<Latent>> = HashMap::new();
    for line in lines {
        let f: Vec<&str> = line.split('\t').collect();
        let [id, modifier, value, condition, parameter] = f[..] else {
            return Err(format!("Invalid gear latent {line}"));
        };
        let n = |s: &str| {
            s.parse::<i32>()
                .map_err(|_| format!("Invalid gear latent {line}"))
        };
        let item = crate::inventory::Item::decode(n(id)? as u32)?;
        if !item.kept_beside() {
            return Err(format!("A latent of no kept gear: {line}"));
        }
        out.entry(item as u32).or_default().push(Latent {
            item: item as u32,
            modifier: Mod::decode(modifier)?,
            value: n(value)?,
            condition: Condition::decode(condition)?,
            parameter: n(parameter)?,
        });
    }
    Ok(out)
}
fn latent_table() -> &'static HashMap<u32, Vec<Latent>> {
    static DATA: OnceLock<HashMap<u32, Vec<Latent>>> = OnceLock::new();
    DATA.get_or_init(|| parse_latents(LATENT_SOURCE).expect("bundled gear latent table"))
}
/// A piece's latent bonuses.
pub fn latents(row: &Row) -> &'static [Latent] {
    latent_table()
        .get(&(row.item as u32))
        .map_or(&[], Vec::as_slice)
}

/// What the worn kept gear gives of a modifier, with the latents the career
/// alone answers.
pub fn total(career: Career, bag: Bag, m: Mod) -> i32 {
    crate::kept_gear::worn(career, bag)
        .map(|r| {
            r.modifier(m)
                + latents(r)
                    .iter()
                    .filter(|l| l.modifier == Some(m) && l.career_holds(career))
                    .map(|l| l.value)
                    .sum::<i32>()
        })
        .sum()
}
/// The latents of the worn kept gear only the world answers.
pub fn worn_latents(career: Career, bag: Bag, m: Mod) -> impl Iterator<Item = &'static Latent> {
    crate::kept_gear::worn(career, bag)
        .flat_map(latents)
        .filter(move |l| l.modifier == Some(m) && !l.of_career() && l.running())
}

/// The most a piece lengthens Cover, Rampart and Warcry, in ticks: a timer of
/// a state may run so much past its own duration.
pub const LONGEST_COVER: u16 = 10 * 60;
pub const LONGEST_RAMPART: u16 = 15 * 60;
pub const LONGEST_WARCRY: u16 = 10 * 60;
/// The same for an Absorb spell's effect and for a jig.
pub const LONGEST_ABSORB: u16 = 10 * 60;

/// Whether a race may wear a piece: LandSandBoat's bits for the two Humes, two
/// Elvaan, two Tarutaru, Mithra and Galka. A character without a race record
/// is held by none.
pub fn race_allows(item: crate::inventory::Item, race: Option<crate::attributes::Race>) -> bool {
    use crate::attributes::Race;
    let only = crate::kept_gear::row(item).map_or(0, |r| r.modifier(Mod::OnlyRace));
    let bits = match race {
        None => return true,
        Some(Race::Hume) => 0b11,
        Some(Race::Elvaan) => 0b1100,
        Some(Race::Tarutaru) => 0b11_0000,
        Some(Race::Mithra) => 0b100_0000,
        Some(Race::Galka) => 0b1000_0000,
    };
    only == 0 || only & bits != 0
}

/// LandSandBoat's most a gear haste shortens a swing's delay (1/10000).
pub const MOST_HASTE: i32 = 2500;
/// A swing's interval under a gear haste.
pub fn hasted(cycle: u16, haste: i32) -> u16 {
    let left = 10_000 - haste.clamp(-MOST_HASTE, MOST_HASTE);
    (i64::from(cycle) * i64::from(left) / 10_000).clamp(1, i64::from(u16::MAX)) as u16
}
/// STR to CHR. The tables have columns for them, so the modifiers are the
/// latent bonuses'.
pub const ATTRIBUTES: [Mod; 7] = [
    Mod::Str,
    Mod::Dex,
    Mod::Vit,
    Mod::Agi,
    Mod::Int,
    Mod::Mnd,
    Mod::Chr,
];
/// The modifiers of the most HP and MP. The world's own conditions raise
/// them for the living character only (`State::conditional_caps`): a save
/// knows the career and the bag, and holds no more than they allow.
pub const MAXIMUM: [Mod; 6] = [
    Mod::Hp,
    Mod::Mp,
    Mod::HpPercent,
    Mod::MpPercent,
    Mod::HpToMp,
    Mod::MpToHp,
];
/// The modifiers that change a swing's interval.
pub const SWING: [Mod; 3] = [Mod::Haste, Mod::DualWield, Mod::MartialArts];
/// Whether a worn piece may change a swing's interval at any time. The
/// equipped pieces only: a save's check knows no more.
pub fn wears_haste(bag: Bag) -> bool {
    let swings = |m: Mod| SWING.contains(&m);
    Slot::ALL
        .into_iter()
        .filter_map(|slot| bag.equipped(slot).filter(|i| bag.count(*i) > 0))
        .filter_map(crate::kept_gear::row)
        .any(|r| {
            r.mods.iter().any(|(m, _)| swings(*m))
                || latents(r).iter().any(|l| l.modifier.is_some_and(swings))
        })
}
/// Whether the round `swing` of a bag may be one its save, which keeps the
/// worn kept gear apart, does not allow: a kept weapon in the main hand, or a
/// swing under way with a kept weapon in Sub or worn haste gear.
pub fn round_of_kept_gear(bag: Bag, swinging: bool) -> bool {
    bag.beside_weapon().is_some()
        || swinging
            && (wears_haste(bag)
                || bag
                    .equipped(Slot::Sub)
                    .is_some_and(|i| crate::kept_gear::family(i).is_some()))
}

/// The most a gear changes the damage taken (1/10000).
pub const MOST_TAKEN: i32 = 5000;
/// What Sentinel lets through (half, `paladin::State::incoming_physical`)
/// with `points` more taken off the whole.
pub fn sentinel(damage: u16, points: i32) -> u16 {
    (u32::from(damage) * (50 - points.clamp(0, 50)) as u32 / 50) as u16
}
/// `damage` under the sum of its damage taken modifiers (negative: less).
pub fn taken(damage: u16, sum: i32) -> u16 {
    let sum = sum.clamp(-MOST_TAKEN, MOST_TAKEN);
    if sum == 0 || damage == 0 {
        return damage;
    }
    // Never to nothing: other rules read 0 as a miss.
    (i64::from(damage) * i64::from(10_000 + sum) / 10_000).clamp(1, i64::from(u16::MAX)) as u16
}

/// A signed gear value on an unsigned sum.
pub fn add(sum: u16, gear: i32) -> u16 {
    (i32::from(sum) + gear).clamp(0, i32::from(u16::MAX)) as u16
}
/// A signed gear chance on a chance in percent.
pub fn chance(sum: u8, gear: i32) -> u8 {
    (i32::from(sum) + gear).clamp(0, 100) as u8
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Every name of the tables is read by a rule or listed as idle, and no
    /// list holds a name the tables lack.
    #[test]
    fn every_modifier_of_the_tables_is_read_or_listed_as_idle() {
        let mut names: Vec<&str> = crate::kept_gear::rows()
            .iter()
            .filter(|r| r.other != "-" && !r.other.starts_with("latent "))
            .flat_map(|r| r.other.split(','))
            .filter_map(|m| m.split_whitespace().next())
            .collect();
        names.extend(
            LATENT_SOURCE
                .lines()
                .filter(|l| !l.starts_with('#') && !l.starts_with("id\t"))
                .filter_map(|l| l.split('\t').nth(1)),
        );
        for n in &names {
            Mod::decode(n).unwrap();
        }
        for n in IDLE {
            assert!(names.contains(n), "{n}");
            assert!(!Mod::ALL.iter().any(|m| m.name() == *n), "{n}");
        }
        assert!(Mod::decode("NO_SUCH_MODIFIER").is_err());
    }
    #[test]
    fn a_table_with_an_unknown_row_does_not_load() {
        let head = "id\tmodifier\tvalue\tcondition\tparameter\n";
        assert!(parse_latents(&format!("{head}15543\tHP\t1\tjob_level_above\t30\n")).is_ok());
        for bad in [
            "15543\tHPX\t1\tjob_level_above\t30",
            "15543\tHP\t1\tno_condition\t30",
            "15543\tHP\tx\tjob_level_above\t30",
            "15543\tHP\t1\tjob_level_above",
            "1\tHP\t1\tjob_level_above\t30",
        ] {
            assert!(parse_latents(&format!("{head}{bad}\n")).is_err(), "{bad}");
        }
        assert!(parse_latents("id\n").is_err());
        assert!(parse("ACC 1, ACC 2").is_err());
    }
    #[test]
    fn the_latents_that_run_are_counted() {
        let all: Vec<&Latent> = latent_table().values().flatten().collect();
        assert_eq!(all.len(), 317);
        // Not running: a modifier nothing reads, a status the player never has
        // (Allied Tags above all).
        assert_eq!(all.iter().filter(|l| !l.running()).count(), 19);
        let absent = |l: &&&Latent| l.condition == Condition::Status && !l.running();
        assert_eq!(all.iter().filter(absent).count(), 19);
    }
}
