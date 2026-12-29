//! re784: the retail weapon skills of the level-75 era, from LandSandBoat's
//! table (`content/lsb/weapon-skills.tsv`, GPL-3.0-or-later data; see its header).
//!
//! Every row keeps its client id (the owned name row of slots 55701/55733,
//! checked by `owned_names_and_skillchain_text_match_the_client` when the owned
//! install is present), the combat-skill level that opens it, LandSandBoat's
//! job list and main-job rule, the per-race category-3 bank the server sends
//! (`animation`), the hit count, the fTP and the stat modifiers at 1000, 2000
//! and 3000 TP, the TP-varying accuracy, critical rate and attack, the element
//! of a magical row, the skillchain properties and the added effect.
//!
//! The formulas that read these numbers are the engine's own, re-expressed
//! from LandSandBoat's behaviour (`docs/research/provenance.md`, re784):
//! - fTP is linear between the three tiers, applied to the first hit only
//!   (the engine's existing physical path).
//! - LandSandBoat's accuracy bonus is in accuracy points; one point is half a
//!   percent of hit rate, so a row's [`Definition::accuracy`] is points / 2.
//! - A magical row never misses: (WSC + level + 2 + fINT) x fTP, with fINT =
//!   clamp(8 + (dSTAT - target INT) / 2, -32, 32), divided by the engine's
//!   own elemental resistance.
//! - The skillchain chart is LandSandBoat's `skillchain_map`
//!   ([`form`]); a chain's burst elements are the retail ones
//!   ([`burst_elements`]).
//!
//! Gates. A `skill` row opens at its level. The fourteen `quest` rows are the
//! weapon-skill quests (Asuran Fists, Evisceration, Savage Blade ...); no
//! quest exists in the engine, so the engine's own earned home-station step
//! stands for each ([`quest`]): ten reuse the WSU1 bit of their family's old
//! quested row, Tachi: Kasha reuses the Samurai station receipt, and Blade:
//! Ku, Empyreal Arrow and Detonator take three new WSU1 bits. A `relic` or
//! `mythic` row needs its relic or mythic weapon; the engine has none, so
//! those rows are listed and refused ("Wield its relic weapon").
use crate::{
    attributes::Attribute,
    jobs::Job,
    melee_skills::Skill,
    skillchains::{Chain, Element},
    weapon_skills::{Definition, Id, TpAxis},
};

pub const SOURCE: &str = include_str!("../content/lsb/weapon-skills.tsv");

/// Every retail row, in id order; the source has exactly these ids.
pub const EVERY: [Id; 188] = [
    Id::Combo,
    Id::PupShoulderTackle,
    Id::PupOneInchPunch,
    Id::PupBackhandBlow,
    Id::RagingFists,
    Id::PupSpinningAttack,
    Id::PupHowlingFist,
    Id::PupDragonKick,
    Id::AsuranFists,
    Id::FinalHeaven,
    Id::AsceticsFury,
    Id::PupStringingPummel,
    Id::WaspSting,
    Id::PupViperBite,
    Id::PupShadowstitch,
    Id::PupGustSlash,
    Id::PupCyclone,
    Id::PupEnergySteal,
    Id::PupEnergyDrain,
    Id::DancingEdge,
    Id::SharkBite,
    Id::Evisceration,
    Id::MercyStroke,
    Id::MandalicStab,
    Id::MordantRime,
    Id::PyrrhicKleos,
    Id::FastBlade,
    Id::BurningBlade,
    Id::RedLotusBlade,
    Id::FlatBlade,
    Id::ShiningBlade,
    Id::SeraphBlade,
    Id::CircleBlade,
    Id::SpiritsWithin,
    Id::VorpalBlade,
    Id::SwiftBlade,
    Id::SavageBlade,
    Id::KnightsOfRound,
    Id::DeathBlossom,
    Id::Atonement,
    Id::Expiacion,
    Id::HardSlash,
    Id::PowerSlash,
    Id::Frostbite,
    Id::Freezebite,
    Id::Shockwave,
    Id::CrescentMoon,
    Id::SickleMoon,
    Id::SpinningSlash,
    Id::GroundStrike,
    Id::Scourge,
    Id::RagingAxe,
    Id::SmashAxe,
    Id::GaleAxe,
    Id::AvalancheAxe,
    Id::SpinningAxe,
    Id::Rampage,
    Id::Calamity,
    Id::MistralAxe,
    Id::Decimation,
    Id::Onslaught,
    Id::PrimalRend,
    Id::ShieldBreak,
    Id::IronTempest,
    Id::Sturmwind,
    Id::ArmorBreak,
    Id::KeenEdge,
    Id::WeaponBreak,
    Id::RagingRush,
    Id::FullBreak,
    Id::SteelCyclone,
    Id::MetatronTorment,
    Id::KingsJustice,
    Id::Slice,
    Id::DarkHarvest,
    Id::ShadowOfDeath,
    Id::NightmareScythe,
    Id::SpinningScythe,
    Id::VorpalScythe,
    Id::Guillotine,
    Id::CrossReaper,
    Id::SpiralHell,
    Id::Catastrophe,
    Id::Insurgency,
    Id::DoubleThrust,
    Id::ThunderThrust,
    Id::RaidenThrust,
    Id::LegSweep,
    Id::PentaThrust,
    Id::VorpalThrust,
    Id::Skewer,
    Id::WheelingThrust,
    Id::ImpulseDrive,
    Id::Geirskogul,
    Id::Drakesbane,
    Id::BladeRin,
    Id::BladeRetsu,
    Id::BladeTeki,
    Id::BladeTo,
    Id::BladeChi,
    Id::BladeEi,
    Id::BladeJin,
    Id::BladeTen,
    Id::BladeKu,
    Id::BladeMetsu,
    Id::BladeKamu,
    Id::TachiEnpi,
    Id::TachiHobaku,
    Id::TachiGoten,
    Id::TachiKagero,
    Id::TachiJinpu,
    Id::TachiKoki,
    Id::TachiYukikaze,
    Id::TachiGekko,
    Id::TachiKasha,
    Id::TachiKaiten,
    Id::TachiRana,
    Id::PupShiningStrike,
    Id::PupSeraphStrike,
    Id::PupBrainshaker,
    Id::PupStarlight,
    Id::PupMoonlight,
    Id::PupSkullbreaker,
    Id::TrueStrike,
    Id::PupJudgment,
    Id::HexaStrike,
    Id::BlackHalo,
    Id::Randgrith,
    Id::MysticBoon,
    Id::HeavySwing,
    Id::RockCrusher,
    Id::EarthCrusher,
    Id::Starburst,
    Id::Sunburst,
    Id::ShellCrusher,
    Id::FullSwing,
    Id::SpiritTaker,
    Id::Retribution,
    Id::GateOfTartarus,
    Id::Vidohunir,
    Id::GarlandOfBliss,
    Id::Omniscience,
    Id::FlamingArrow,
    Id::PiercingArrow,
    Id::DullingArrow,
    Id::Sidewinder,
    Id::BlastArrow,
    Id::ArchingArrow,
    Id::EmpyrealArrow,
    Id::NamasArrow,
    Id::HotShot,
    Id::SplitShot,
    Id::SniperShot,
    Id::SlugShot,
    Id::BlastShot,
    Id::HeavyShot,
    Id::Detonator,
    Id::Coronach,
    Id::Trueflight,
    Id::LeadenSalute,
    Id::TornadoKick,
    Id::ShijinSpiral,
    Id::AeolianEdge,
    Id::SanguineBlade,
    Id::HerculeanSlash,
    Id::Resolution,
    Id::BoraAxe,
    Id::Ruinator,
    Id::FellCleave,
    Id::Upheaval,
    Id::InfernalScythe,
    Id::Entropy,
    Id::SonicThrust,
    Id::Stardiver,
    Id::BladeYu,
    Id::BladeShun,
    Id::TachiAgeha,
    Id::TachiShoha,
    Id::FlashNova,
    Id::Realmrazer,
    Id::Cataclysm,
    Id::Shattersoul,
    Id::RefulgentArrow,
    Id::ApexArrow,
    Id::NumbingShot,
    Id::LastStand,
    Id::Exenterator,
    Id::Requiescat,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gate {
    /// Opens at its combat-skill level.
    Skill,
    /// A retail weapon-skill quest; the engine's station step stands for it.
    Quest,
    /// Needs its relic weapon (none in this engine).
    Relic,
    /// A mythic row: opened by its job's Unlocking a Myth or its Vigil weapon
    /// worn with all its weapon skill points (`crate::weapon_points`).
    Mythic,
    /// re791: a retail merit weapon skill (skill 357). The engine opens it by
    /// its skill for the main job; the merit point it costs in retail is
    /// deferred to the merits phase.
    Merit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The physical resolver: hits, fTP on the first, WSC, defense.
    Physical,
    /// An elemental row that never misses (LandSandBoat `doMagicWeaponskill`).
    Magical,
    /// An archery or marksmanship row over the ranged channel.
    Ranged,
    /// Its own resolver: Spirits Within (HP), Energy Steal / Drain (MP),
    /// Starlight / Moonlight (MP restored).
    Special,
}

/// The added effects the engine applies, each onto the existing enemy-status
/// store of the same kind (`control_magic`, the WSE1 evasion field); the rest
/// are carried as data and named "not applied" (no matching enemy status).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Stun,
    Paralysis,
    Bind,
    Poison,
    Silence,
    Blindness,
    AccuracyDown,
    Weight,
    Sleep,
    EvasionDown,
    DefenseDown,
    AttackDown,
    Choke,
    IntDown,
    MagicEvasionDown,
    MagicDefenseDown,
    MagicAttackDown,
    /// re791: Shijin Spiral's and Stardiver's (not applied: no such enemy status).
    Plague,
    CriticalEvasionDown,
}

impl Status {
    fn from_key(key: &str) -> Option<Self> {
        Some(match key {
            "stun" => Self::Stun,
            "paralysis" => Self::Paralysis,
            "bind" => Self::Bind,
            "poison" => Self::Poison,
            "silence" => Self::Silence,
            "blindness" => Self::Blindness,
            "accuracy_down" => Self::AccuracyDown,
            "weight" => Self::Weight,
            "sleep_i" => Self::Sleep,
            "evasion_down" => Self::EvasionDown,
            "defense_down" => Self::DefenseDown,
            "attack_down" => Self::AttackDown,
            "choke" => Self::Choke,
            "int_down" => Self::IntDown,
            "magic_evasion_down" => Self::MagicEvasionDown,
            "magic_def_down" => Self::MagicDefenseDown,
            "magic_atk_down" => Self::MagicAttackDown,
            "plague" => Self::Plague,
            "crit_hit_evasion_down" => Self::CriticalEvasionDown,
            _ => return None,
        })
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Stun => "Stun",
            Self::Paralysis => "Paralysis",
            Self::Bind => "Bind",
            Self::Poison => "Poison",
            Self::Silence => "Silence",
            Self::Blindness => "Blindness",
            Self::AccuracyDown => "Accuracy Down",
            Self::Weight => "Weight",
            Self::Sleep => "Sleep",
            Self::EvasionDown => "Evasion Down",
            Self::DefenseDown => "Defense Down",
            Self::AttackDown => "Attack Down",
            Self::Choke => "Choke",
            Self::IntDown => "INT Down",
            Self::MagicEvasionDown => "Magic Evasion Down",
            Self::MagicDefenseDown => "Magic Defense Down",
            Self::MagicAttackDown => "Magic Attack Down",
            Self::Plague => "Plague",
            Self::CriticalEvasionDown => "Critical Hit Evasion Down",
        }
    }
    /// The engine's enemy status the effect lands as (its control-magic
    /// family); `None` for an effect the engine has no enemy status for.
    /// Accuracy Down shares Blind's accuracy family. Evasion Down is the WSE1
    /// field and is applied by Shield Break's own path.
    pub fn spell(self) -> Option<crate::spellbook::Spell> {
        use crate::spellbook::Spell;
        Some(match self {
            Self::Stun => Spell::Stun,
            Self::Paralysis => Spell::Paralyze,
            Self::Bind => Spell::Bind,
            Self::Poison => Spell::Poison,
            Self::Silence => Spell::Silence,
            Self::Blindness | Self::AccuracyDown => Spell::Blind,
            Self::Weight => Spell::Gravity,
            Self::Sleep => Spell::Sleep,
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Added {
    pub status: Status,
    pub power: u16,
    /// Seconds at 1000/2000/3000 TP.
    pub seconds: [u16; 3],
    /// Percent at 1000/2000/3000 TP; `None`: no chance roll (always tried).
    pub chance: Option<[u8; 3]>,
}

#[derive(Clone, Debug)]
pub struct Row {
    pub id: Id,
    pub name: &'static str,
    pub family: Skill,
    /// Whole combat-skill units (0: weapon-gated).
    pub level: u16,
    jobs: u32,
    pub main_only: bool,
    pub gate: Gate,
    pub unlock: &'static str,
    /// The per-race category-3 bank the server sends for this skill.
    pub animation: u16,
    pub kind: Kind,
    pub definition: Definition,
    /// Critical-hit rate per mille at 1000/2000/3000 TP.
    pub critical: Option<[u16; 3]>,
    /// Attack multiplier in thousandths at 1000/2000/3000 TP.
    pub attack: Option<[u16; 3]>,
    pub element: Option<Element>,
    /// The stat a magical row compares with the target's INT.
    pub dstat: Attribute,
    pub chains: Vec<Chain>,
    /// Area radius in yalms (0: single target).
    pub radius: u8,
    pub added: Option<Added>,
}

impl Row {
    pub fn permits(&self, job: Job) -> bool {
        self.jobs & (1 << (job as u32 - 1)) != 0
    }
    pub fn jobs(&self) -> impl Iterator<Item = Job> + '_ {
        Job::ROSTER.into_iter().filter(|j| self.permits(*j))
    }
}

const JOB_KEYS: [&str; 20] = [
    "war", "mnk", "whm", "blm", "rdm", "thf", "pld", "drk", "bst", "brd", "rng", "sam", "nin",
    "drg", "smn", "blu", "cor", "pup", "dnc", "sch",
];

/// LandSandBoat's job key ("war", "mnk" ...).
pub fn job_code(job: Job) -> &'static str {
    JOB_KEYS[job as usize - 1]
}

fn family(key: &str) -> Option<Skill> {
    Some(match key {
        "hand_to_hand" => Skill::HandToHand,
        "dagger" => Skill::Dagger,
        "sword" => Skill::Sword,
        "great_sword" => Skill::GreatSword,
        "axe" => Skill::Axe,
        "great_axe" => Skill::GreatAxe,
        "scythe" => Skill::Scythe,
        "polearm" => Skill::Polearm,
        "katana" => Skill::Katana,
        "great_katana" => Skill::GreatKatana,
        "club" => Skill::Club,
        "staff" => Skill::Staff,
        "archery" => Skill::Archery,
        "marksmanship" => Skill::Marksmanship,
        _ => return None,
    })
}

fn element(key: &str) -> Option<Option<Element>> {
    Some(match key {
        "-" => None,
        "fire" => Some(Element::Fire),
        "ice" => Some(Element::Ice),
        "wind" => Some(Element::Wind),
        "earth" => Some(Element::Earth),
        "thunder" => Some(Element::Lightning),
        "water" => Some(Element::Water),
        "light" => Some(Element::Light),
        "dark" => Some(Element::Darkness),
        _ => return None,
    })
}

fn chain(key: &str) -> Option<Chain> {
    Chain::EVERY.into_iter().find(|c| c.key() == key)
}

fn tiers<T: std::str::FromStr + Copy>(text: &str) -> Result<Option<[T; 3]>, String> {
    if text == "-" {
        return Ok(None);
    }
    let v = text
        .split('/')
        .map(|t| t.parse::<T>().map_err(|_| format!("bad tier value {text}")))
        .collect::<Result<Vec<_>, _>>()?;
    match v.as_slice() {
        [a, b, c] => Ok(Some([*a, *b, *c])),
        _ => Err(format!("expected three tiers: {text}")),
    }
}

fn parse_row(line: &'static str) -> Result<Row, String> {
    let f: Vec<&'static str> = line.split('\t').collect();
    if f.len() != 24 {
        return Err(format!("weapon-skill row has {} columns", f.len()));
    }
    let raw: u16 = f[0].parse().map_err(|_| "weapon-skill id")?;
    let id = EVERY
        .into_iter()
        .find(|v| v.id() == raw)
        .ok_or_else(|| format!("weapon skill {raw} has no engine id"))?;
    let family = family(f[2]).ok_or_else(|| format!("{raw}: skill {}", f[2]))?;
    let level: u16 = f[3].parse().map_err(|_| "weapon-skill level")?;
    let mut jobs = 0u32;
    for key in f[4].split(',').filter(|k| !k.is_empty()) {
        let i = JOB_KEYS
            .iter()
            .position(|k| *k == key)
            .ok_or_else(|| format!("{raw}: job {key}"))?;
        jobs |= 1 << i;
    }
    let gate = match f[6] {
        "skill" => Gate::Skill,
        "quest" => Gate::Quest,
        "relic" => Gate::Relic,
        "mythic" => Gate::Mythic,
        "merit" => Gate::Merit,
        g => return Err(format!("{raw}: gate {g}")),
    };
    let kind = match f[9] {
        "physical" => Kind::Physical,
        "magical" => Kind::Magical,
        "ranged" => Kind::Ranged,
        "special" => Kind::Special,
        k => return Err(format!("{raw}: kind {k}")),
    };
    let hits: u8 = f[10].parse().map_err(|_| "weapon-skill hits")?;
    let ftp: [u16; 3] = tiers(f[11])?.ok_or("weapon-skill fTP")?;
    let mut wsc = [0u16; 7];
    if f[12] != "none" {
        for part in f[12].split(',') {
            let a = Attribute::ALL
                .into_iter()
                .find(|a| part.starts_with(a.label()))
                .ok_or_else(|| format!("{raw}: wsc {part}"))?;
            wsc[a as usize] = part[3..].parse().map_err(|_| "weapon-skill wsc")?;
        }
    }
    let accuracy_points: Option<[i16; 3]> = tiers(f[13])?;
    let critical = tiers(f[14])?;
    let attack = tiers(f[15])?;
    let element = element(f[16]).ok_or_else(|| format!("{raw}: element {}", f[16]))?;
    let dstat = match f[17] {
        "-" | "int" => Attribute::Intelligence,
        "mnd" => Attribute::Mind,
        "chr" => Attribute::Charisma,
        "agi" => Attribute::Agility,
        s => return Err(format!("{raw}: dstat {s}")),
    };
    let chains = if f[18] == "-" {
        Vec::new()
    } else {
        f[18]
            .split(',')
            .map(|c| chain(c).ok_or_else(|| format!("{raw}: chain {c}")))
            .collect::<Result<Vec<_>, _>>()?
    };
    let radius: u8 = f[19].parse().map_err(|_| "weapon-skill radius")?;
    let added = if f[20] == "-" {
        None
    } else {
        let status = Status::from_key(f[20]).ok_or_else(|| format!("{raw}: effect {}", f[20]))?;
        Some(Added {
            status,
            power: f[21].parse().map_err(|_| "weapon-skill effect power")?,
            seconds: tiers(f[22])?.ok_or("weapon-skill effect duration")?,
            chance: if f[23] == "always" {
                None
            } else {
                tiers(f[23])?
            },
        })
    };
    let accuracy = accuracy_points.map_or([0; 3], |p| p.map(|v| v / 2));
    let tp_axis = if ftp[0] != ftp[2] {
        TpAxis::Damage
    } else if accuracy_points.is_some() {
        TpAxis::Accuracy
    } else if added.is_some_and(|a| a.chance.is_some()) {
        TpAxis::EffectChance
    } else if added.is_some_and(|a| a.seconds[0] != a.seconds[2]) {
        TpAxis::Duration
    } else {
        TpAxis::Damage
    };
    Ok(Row {
        id,
        name: f[1],
        family,
        level,
        jobs,
        main_only: f[5] == "1",
        gate,
        unlock: f[7],
        animation: f[8].parse().map_err(|_| "weapon-skill animation")?,
        kind,
        definition: Definition {
            hits: if kind == Kind::Physical { hits } else { 1 },
            tp_axis,
            effect: None,
            wsc,
            ftp,
            accuracy,
        },
        critical,
        attack,
        element,
        dstat,
        chains,
        radius,
        added,
    })
}

fn parse(text: &'static str) -> Result<Vec<Row>, String> {
    let mut lines = text.lines().filter(|l| !l.starts_with('#'));
    if lines.next()
        != Some("id\tname\tskill\tlevel\tjobs\tmain\tgate\tunlock\tanimation\tkind\thits\tftp\twsc\tacc\tcrit\tatk\telement\tdstat\tchains\tradius\teffect\tpower\tduration\tchance")
    {
        return Err("Unknown retail weapon-skill header".into());
    }
    let mut rows = lines.map(parse_row).collect::<Result<Vec<_>, _>>()?;
    // ENGINE: a Paladin may use Hexa Strike too (a White Mage's alone in the
    // original and in the table, which stays as it is with its identity).
    for r in rows.iter_mut().filter(|r| r.id == Id::HexaStrike) {
        r.jobs |= 1 << (Job::Paladin as u32 - 1);
    }
    if rows.len() != EVERY.len() || rows.iter().zip(EVERY).any(|(r, id)| r.id != id) {
        return Err("Retail weapon-skill rows differ from the engine ids".into());
    }
    for r in &rows {
        let opens = matches!(r.gate, Gate::Skill | Gate::Quest | Gate::Merit);
        if opens != (r.level > 0) || (opens && r.jobs == 0) || r.chains.len() > 3 {
            return Err(format!("{}: gate, level or jobs inconsistent", r.name));
        }
    }
    Ok(rows)
}

fn table() -> &'static [Row] {
    static DATA: std::sync::OnceLock<Vec<Row>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| parse(SOURCE).expect("validated retail weapon-skill table"))
}

pub fn validate_definition() -> Result<(), String> {
    parse(SOURCE).map(|_| ())
}

pub fn identity() -> u64 {
    // The text before its licence comments changed (crate::licence_text).
    crate::area::fingerprint(
        &[
            b"lsb-weapon-skills-75-v1\0".as_slice(),
            &crate::licence_text::as_identified(SOURCE),
        ]
        .concat(),
    )
}

pub fn rows() -> &'static [Row] {
    table()
}

pub fn row(id: Id) -> Option<&'static Row> {
    table().iter().find(|r| r.id == id)
}

pub fn from_id(id: u16) -> Option<Id> {
    EVERY.into_iter().find(|v| v.id() == id)
}

/// The rows a player can open by skill or by its station step, per family.
pub fn usable(family: Skill) -> impl Iterator<Item = &'static Row> {
    table()
        .iter()
        .filter(move |r| r.family == family && matches!(r.gate, Gate::Skill | Gate::Quest))
}

fn interpolate(values: [i32; 3], tp: u16) -> i32 {
    let tp = i32::from(tp.clamp(1000, 3000)) - 1000;
    let i = (tp / 1000).min(1) as usize;
    values[i] + (values[i + 1] - values[i]) * (tp - i as i32 * 1000) / 1000
}

/// The row's critical-hit chance in percent at `tp`, if it varies with TP.
pub fn critical_percent(id: Id, tp: u16) -> Option<u8> {
    let c = row(id)?.critical?;
    Some((interpolate(c.map(i32::from), tp) / 10).clamp(0, 100) as u8)
}

/// The row's attack multiplier in thousandths at `tp` (1000: none).
pub fn attack_permille(id: Id, tp: u16) -> u32 {
    row(id)
        .and_then(|r| r.attack)
        .map_or(1000, |a| interpolate(a.map(i32::from), tp).max(0) as u32)
}

/// The added effect's chance (percent) and duration (60 Hz ticks) at `tp`.
pub fn added_quote(id: Id, tp: u16) -> Option<(Added, u8, u16)> {
    let a = row(id)?.added?;
    let chance = a.chance.map_or(100, |c| {
        interpolate(c.map(i32::from), tp).clamp(0, 100) as u8
    });
    let seconds = interpolate(a.seconds.map(i32::from), tp).max(0) as u32;
    Some((a, chance, (seconds * 60).min(u32::from(u16::MAX)) as u16))
}

/// A magical row's damage before resistance: (WSC + level + 2 + fINT) x fTP.
/// `stats` are the attacker's attributes, `target_int` the target's INT.
pub fn magical_damage(id: Id, tp: u16, level: u8, stats: [u16; 7], target_int: u16) -> u32 {
    let Some(r) = row(id) else { return 0 };
    let wsc: u32 = r
        .definition
        .wsc
        .iter()
        .zip(stats)
        .map(|(ratio, v)| u32::from(*ratio) * u32::from(v) / 1000)
        .sum();
    let dstat = i32::from(stats[r.dstat as usize]) - i32::from(target_int);
    let fint = (8 + dstat.div_euclid(2)).clamp(-32, 32);
    let base = (wsc as i32 + i32::from(level) + 2 + fint).max(0) as u32;
    base * interpolate(r.definition.ftp.map(i32::from), tp) as u32 / 1000
}

/// Spirits Within: the user's current HP x fTP (1/8, 3/16, 15/32).
pub fn spirits_within_damage(tp: u16, hp: u16) -> u32 {
    let r = row(Id::SpiritsWithin).expect("Spirits Within row");
    u32::from(hp) * interpolate(r.definition.ftp.map(i32::from), tp) as u32 / 1000
}

/// LandSandBoat's `skillchain_map` keyed (opening resonance, closing
/// property): the chain that forms.
const CHART: [(Chain, Chain, Chain); 29] = {
    use Chain::*;
    [
        (Light, Light, Light),
        (Darkness, Darkness, Darkness),
        (Gravitation, Distortion, Darkness),
        (Gravitation, Fragmentation, Fragmentation),
        (Distortion, Gravitation, Darkness),
        (Distortion, Fusion, Fusion),
        (Fusion, Gravitation, Gravitation),
        (Fusion, Fragmentation, Light),
        (Fragmentation, Distortion, Distortion),
        (Fragmentation, Fusion, Light),
        (Transfixion, Scission, Distortion),
        (Liquefaction, Impaction, Fusion),
        (Detonation, Compression, Gravitation),
        (Induration, Reverberation, Fragmentation),
        (Transfixion, Compression, Compression),
        (Transfixion, Reverberation, Reverberation),
        (Compression, Transfixion, Transfixion),
        (Compression, Detonation, Detonation),
        (Liquefaction, Scission, Scission),
        (Scission, Liquefaction, Liquefaction),
        (Scission, Reverberation, Reverberation),
        (Scission, Detonation, Detonation),
        (Reverberation, Induration, Induration),
        (Reverberation, Impaction, Impaction),
        (Detonation, Scission, Scission),
        (Induration, Compression, Compression),
        (Induration, Impaction, Impaction),
        (Impaction, Liquefaction, Liquefaction),
        (Impaction, Detonation, Detonation),
    ]
};

/// The chain the opening resonance and the closing properties form, in
/// LandSandBoat's order: each resonance property in turn, against each
/// closing property in turn; the first match wins.
pub fn form(resonance: &[Chain], closing: &[Chain]) -> Option<Chain> {
    resonance.iter().find_map(|open| {
        closing.iter().find_map(|close| {
            CHART
                .iter()
                .find(|(o, c, _)| o == open && c == close)
                .map(|(_, _, chain)| *chain)
        })
    })
}

/// The retail elements a magic burst on `chain` takes.
pub fn burst_elements(chain: Chain) -> &'static [Element] {
    use Element::*;
    match chain {
        Chain::Transfixion => &[Light],
        Chain::Compression => &[Darkness],
        Chain::Liquefaction => &[Fire],
        Chain::Scission => &[Earth],
        Chain::Reverberation => &[Water],
        Chain::Detonation => &[Wind],
        Chain::Induration => &[Ice],
        Chain::Impaction => &[Lightning],
        Chain::Gravitation => &[Earth, Darkness],
        Chain::Distortion => &[Water, Ice],
        Chain::Fusion => &[Fire, Light],
        Chain::Fragmentation => &[Wind, Lightning],
        Chain::Light => &[Fire, Wind, Lightning, Light],
        Chain::Darkness => &[Earth, Water, Ice, Darkness],
    }
}

/// LandSandBoat's skillchain damage multiplier in percent of the closing
/// skill's damage (`chainMultipliers`, the first step of each level; a chain
/// continued from a closed chain takes the second step).
pub fn chain_damage_percent(level: u8, continued: bool) -> u16 {
    match (level, continued) {
        (1, false) => 50,
        (1, true) => 60,
        (2, false) => 60,
        (2, true) => 75,
        (_, false) => 100,
        (_, true) => 150,
    }
}

/// How the engine's station step stands for a quest row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quest {
    /// The WSU1 bit of the family's old quested row (and that row's step).
    Placeholder(Id),
    /// The Samurai station receipt (`samurai_rewards`).
    Samurai,
    /// A WSU1 bit of its own (bits 10-12).
    Own(u8),
}

/// The station step a quest row's gate is, by LandSandBoat's unlock key.
pub fn quest(id: Id) -> Option<Quest> {
    Some(match id {
        Id::AsuranFists => Quest::Placeholder(Id::QuestedHandToHand),
        Id::Evisceration => Quest::Placeholder(Id::QuestedDagger),
        Id::SavageBlade => Quest::Placeholder(Id::QuestedSword),
        Id::GroundStrike => Quest::Placeholder(Id::QuestedGreatSword),
        Id::Decimation => Quest::Placeholder(Id::QuestedAxe),
        Id::SteelCyclone => Quest::Placeholder(Id::QuestedGreatAxe),
        Id::SpiralHell => Quest::Placeholder(Id::QuestedScythe),
        Id::ImpulseDrive => Quest::Placeholder(Id::QuestedPolearm),
        Id::BlackHalo => Quest::Placeholder(Id::QuestedClub),
        Id::Retribution => Quest::Placeholder(Id::QuestedStaff),
        Id::TachiKasha => Quest::Samurai,
        Id::BladeKu => Quest::Own(10),
        Id::EmpyrealArrow => Quest::Own(11),
        Id::Detonator => Quest::Own(12),
        _ => return None,
    })
}

/// The retail quest whose engine step a quest row stands for.
pub fn quest_name(id: Id) -> Option<&'static str> {
    Some(match id {
        Id::AsuranFists => "The Walls of Your Mind",
        Id::Evisceration => "Cloak and Dagger",
        Id::SavageBlade => "Old Wounds",
        Id::GroundStrike => "Inheritance",
        Id::Decimation => "Axe the Competition",
        Id::SteelCyclone => "The Weight of Your Limits",
        Id::SpiralHell => "Souls in Shadow",
        Id::ImpulseDrive => "Methods Create Madness",
        Id::BlackHalo => "Orastery Woes",
        Id::Retribution => "Blood and Glory",
        Id::TachiKasha => "The Potential Within",
        Id::BladeKu => "Bugi Soden",
        Id::EmpyrealArrow => "From Saplings Grow",
        Id::Detonator => "Shoot First, Ask Questions Later",
        _ => return None,
    })
}

/// The old authored rows (the 420xx block) a retail row replaces in every
/// player-facing list. They stay decodable for saves (SCB1, PET, SMW1, RWS1,
/// journals) but are no longer offered.
pub fn retired(id: Id) -> bool {
    (42_000..42_100).contains(&id.id())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_paladin_may_use_hexa_strike_but_no_other_job_beside_the_white_mage() {
        let row = row(Id::HexaStrike).unwrap();
        for job in Job::ROSTER {
            assert_eq!(
                row.permits(job),
                matches!(job, Job::WhiteMage | Job::Paladin),
                "{job:?}"
            );
        }
        assert!(crate::weapon_skills::job_permitted(
            Id::HexaStrike,
            Job::Paladin
        ));
    }

    #[test]
    fn table_parses_every_engine_row_with_lsb_values() {
        validate_definition().unwrap();
        assert_eq!(rows().len(), 188);
        let savage = row(Id::SavageBlade).unwrap();
        assert_eq!(
            (savage.name, savage.family, savage.level, savage.gate),
            ("Savage Blade", Skill::Sword, 240, Gate::Quest)
        );
        assert_eq!(savage.definition.hits, 2);
        assert_eq!(savage.definition.ftp, [1000, 1750, 3500]);
        assert_eq!(savage.definition.wsc[0], 300);
        assert_eq!(savage.definition.wsc[5], 500);
        assert_eq!(savage.chains, [Chain::Fragmentation, Chain::Scission]);
        assert!(savage.main_only && savage.permits(Job::Paladin) && !savage.permits(Job::Thief));
        assert_eq!(savage.animation, 11);
        let evis = row(Id::Evisceration).unwrap();
        assert_eq!(evis.critical, Some([100, 240, 480]));
        assert_eq!(critical_percent(Id::Evisceration, 2000), Some(24));
        let red = row(Id::RedLotusBlade).unwrap();
        assert_eq!(
            (red.kind, red.element),
            (Kind::Magical, Some(Element::Fire))
        );
        let stitch = row(Id::PupShadowstitch).unwrap().added.unwrap();
        assert_eq!(stitch.status, Status::Bind);
        assert_eq!(added_quote(Id::PupShadowstitch, 3000).unwrap().1, 100);
        assert_eq!(added_quote(Id::PupShadowstitch, 1000).unwrap().2, 600);
        assert_eq!(row(Id::KnightsOfRound).unwrap().gate, Gate::Relic);
        assert_eq!(row(Id::Expiacion).unwrap().gate, Gate::Mythic);
        // True Strike: LandSandBoat's -50/10/50 accuracy points.
        assert_eq!(
            row(Id::TrueStrike).unwrap().definition.accuracy,
            [-25, 5, 25]
        );
        assert_eq!(attack_permille(Id::TrueStrike, 1000), 2000);
        for id in EVERY {
            assert_eq!(from_id(id.id()), Some(id));
            assert!(!retired(id));
        }
    }

    #[test]
    fn counts_per_family_and_gate() {
        // re784's rows (re791's 290-357 rows are counted below).
        let count = |f: Skill| {
            rows()
                .iter()
                .filter(|r| r.family == f && r.level <= 250)
                .count()
        };
        assert_eq!(count(Skill::HandToHand), 12);
        assert_eq!(count(Skill::Dagger), 14);
        assert_eq!(count(Skill::Sword), 15);
        assert_eq!(count(Skill::GreatSword), 10);
        assert_eq!(count(Skill::Axe), 11);
        assert_eq!(count(Skill::GreatAxe), 11);
        assert_eq!(count(Skill::Scythe), 11);
        assert_eq!(count(Skill::Polearm), 11);
        assert_eq!(count(Skill::Katana), 11);
        assert_eq!(count(Skill::GreatKatana), 11);
        assert_eq!(count(Skill::Club), 12);
        assert_eq!(count(Skill::Staff), 13);
        assert_eq!(count(Skill::Archery), 8);
        assert_eq!(count(Skill::Marksmanship), 10);
        let gate = |g: Gate| {
            rows()
                .iter()
                .filter(|r| r.gate == g && r.level <= 250)
                .count()
        };
        assert_eq!(
            (
                gate(Gate::Skill),
                gate(Gate::Quest),
                gate(Gate::Relic),
                gate(Gate::Mythic)
            ),
            (112, 14, 14, 20)
        );
        for r in rows().iter().filter(|r| r.gate == Gate::Quest) {
            assert!(
                quest(r.id).is_some() && quest_name(r.id).is_some(),
                "{}",
                r.name
            );
        }
    }

    #[test]
    fn the_rows_above_two_hundred_fifty_add_two_per_family_for_levels_76_to_99() {
        let high: Vec<_> = rows().iter().filter(|r| r.level > 250).collect();
        assert_eq!(high.len(), 28);
        for f in [
            Skill::HandToHand,
            Skill::Dagger,
            Skill::Sword,
            Skill::GreatSword,
            Skill::Axe,
            Skill::GreatAxe,
            Skill::Scythe,
            Skill::Polearm,
            Skill::Katana,
            Skill::GreatKatana,
            Skill::Club,
            Skill::Staff,
            Skill::Archery,
            Skill::Marksmanship,
        ] {
            let rows: Vec<_> = high.iter().filter(|r| r.family == f).collect();
            assert_eq!(rows.len(), 2, "{f:?}");
            // One Abyssea row at 290/300 (skill-gated), one merit row at 357.
            assert!(rows
                .iter()
                .any(|r| matches!(r.level, 290 | 300) && r.gate == Gate::Skill));
            assert!(rows
                .iter()
                .any(|r| r.level == 357 && r.gate == Gate::Merit && r.main_only));
        }
        let resolution = row(Id::Resolution).unwrap();
        assert_eq!(resolution.name, "Resolution");
        assert_eq!(resolution.definition.hits, 5);
        // One merit's WSC: STR 17%.
        assert_eq!(resolution.definition.wsc[0], 170);
        assert_eq!(resolution.chains, [Chain::Fragmentation, Chain::Scission]);
        // A level-99 A+ (424) reaches 357; a level-75 one (276) does not.
        assert!(crate::melee_skills::grade_cap("A+", 99) >= 357);
        assert!(crate::melee_skills::grade_cap("A+", 75) < 290);
    }

    #[test]
    fn chart_forms_retail_chains_in_lsb_order() {
        use Chain::*;
        assert_eq!(form(&[Scission], &[Transfixion]), None);
        assert_eq!(form(&[Transfixion], &[Scission]), Some(Distortion));
        // Fast Blade (Scission) then Burning Blade (Liquefaction).
        assert_eq!(form(&[Scission], &[Liquefaction]), Some(Liquefaction));
        // Savage Blade (Fragmentation, Scission) then a Fusion closer: Light.
        assert_eq!(form(&[Fragmentation, Scission], &[Fusion]), Some(Light));
        assert_eq!(form(&[Light], &[Light, Fusion]), Some(Light));
        assert_eq!(burst_elements(Compression), [Element::Darkness]);
        assert!(burst_elements(Light).contains(&Element::Lightning));
        assert_eq!(chain_damage_percent(3, false), 100);
    }

    #[test]
    fn magical_and_spirits_within_formulas() {
        // Red Lotus Blade at 1000 TP: STR 30% + INT 20%, level 50, dINT 0.
        let stats = [100, 50, 80, 50, 60, 50, 40];
        assert_eq!(
            magical_damage(Id::RedLotusBlade, 1000, 50, stats, 60),
            30 + 12 + 50 + 2 + 8
        );
        assert_eq!(
            magical_damage(Id::RedLotusBlade, 2000, 50, stats, 60),
            102 * 2380 / 1000
        );
        assert_eq!(spirits_within_damage(1000, 800), 100);
        assert_eq!(spirits_within_damage(3000, 800), 375);
    }

    /// The owned client's name row for each id is the table's name, and the
    /// owned description's skillchain attributes are the table's properties.
    #[test]
    fn owned_names_and_skillchain_text_match_the_client() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = std::path::Path::new(&root);
        let tables = formats::ftable::FileTables::open(root).unwrap();
        let read = |slot: usize| {
            std::fs::read(formats::ftable::FileTables::path_for(
                root,
                &tables.resolve(slot).unwrap(),
            ))
            .unwrap()
        };
        let resources = formats::weapon_skill_catalog::decode(
            &read(formats::weapon_skill_catalog::NUMERIC_SLOT),
            &read(formats::weapon_skill_catalog::NAME_SLOT),
            &read(formats::weapon_skill_catalog::DESCRIPTION_SLOT),
        )
        .unwrap();
        for r in rows() {
            let owned = &resources[usize::from(r.id.id())];
            assert_eq!(owned.name_bytes, r.name.as_bytes(), "{}", r.name);
            let text = String::from_utf8_lossy(&owned.description_bytes).to_lowercase();
            if let Some((_, list)) = text.split_once("skillchain attribute") {
                let list = list.trim_start_matches('s').trim_start_matches(':');
                // re793: a merit row's text goes on to name its relic or
                // mythic weapon's aftermath chains in a second sentence, and
                // shortens some attributes ("frag", "grav"): the row's own
                // list is the first sentence.
                let list = list.split(". ").next().unwrap_or(list);
                let owned: Vec<&str> = list
                    .split(',')
                    .map(|s| s.trim().trim_end_matches('.'))
                    .map(|s| match s {
                        "dark" => "darkness",
                        "frag" => "fragmentation",
                        "grav" => "gravitation",
                        _ => s,
                    })
                    .collect();
                let table: Vec<&str> = r.chains.iter().map(|c| c.key()).collect();
                assert_eq!(owned, table, "{}", r.name);
            }
        }
    }
}
