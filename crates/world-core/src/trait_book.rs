//! The job traits of all 22 jobs: who learns what at which level, and what
//! it is worth (`content/lsb/job-trait-book.tsv`, LandSandBoat's table;
//! BG-Wiki's job pages agree on names, levels and tiers).
//!
//! A trait is passive: it counts as soon as its level is reached, from the
//! main job and from the support job at the support job's level. Two tiers of
//! one trait never add up, whatever job they come from: the strongest
//! counts. Different traits with the same effect (Max HP Boost and Max HP
//! Boost II, Treasure Hunter's three) do add up, as in the original.
//!
//! Most traits reach the rules as a modifier, the way worn gear does
//! ([`State::trait_bonus`](crate::authority::State)); the few with rules of
//! their own ask [`value`].
use crate::{
    gear_mods::Mod,
    jobs::{Career, Job},
};
use std::sync::OnceLock;

pub const SOURCE: &str = include_str!("../content/lsb/job-trait-book.tsv");
const BLUE: &str = include_str!("../content/lsb/blue-trait-values.tsv");

/// The client's trait ids.
pub mod id {
    pub const ACCURACY_BONUS: u16 = 1;
    pub const EVASION_BONUS: u16 = 2;
    pub const ATTACK_BONUS: u16 = 3;
    pub const DEFENSE_BONUS: u16 = 4;
    pub const MAGIC_ATTACK: u16 = 5;
    pub const MAGIC_DEFENSE: u16 = 6;
    pub const MAX_HP_BOOST: u16 = 7;
    pub const MAX_MP_BOOST: u16 = 8;
    pub const AUTO_REGEN: u16 = 9;
    pub const AUTO_REFRESH: u16 = 10;
    pub const RAPID_SHOT: u16 = 11;
    pub const FAST_CAST: u16 = 12;
    pub const CONSERVE_MP: u16 = 13;
    pub const STORE_TP: u16 = 14;
    pub const DOUBLE_ATTACK: u16 = 15;
    pub const TRIPLE_ATTACK: u16 = 16;
    pub const COUNTER: u16 = 17;
    pub const DUAL_WIELD: u16 = 18;
    pub const TREASURE_HUNTER: u16 = 19;
    pub const GILFINDER: u16 = 20;
    pub const ALERTNESS: u16 = 21;
    pub const STEALTH: u16 = 22;
    pub const MARTIAL_ARTS: u16 = 23;
    pub const CLEAR_MIND: u16 = 24;
    pub const SHIELD_MASTERY: u16 = 25;
    pub const BEAST_KILLER: u16 = 32;
    pub const PLANTOID_KILLER: u16 = 33;
    pub const VERMIN_KILLER: u16 = 34;
    pub const LIZARD_KILLER: u16 = 35;
    pub const BIRD_KILLER: u16 = 36;
    pub const AMORPH_KILLER: u16 = 37;
    pub const AQUAN_KILLER: u16 = 38;
    pub const UNDEAD_KILLER: u16 = 39;
    pub const ARCANA_KILLER: u16 = 41;
    pub const DEMON_KILLER: u16 = 42;
    pub const DRAGON_KILLER: u16 = 43;
    pub const RESIST_SLEEP: u16 = 48;
    pub const RESIST_POISON: u16 = 49;
    pub const RESIST_PARALYZE: u16 = 50;
    pub const RESIST_BLIND: u16 = 51;
    pub const RESIST_SILENCE: u16 = 52;
    pub const RESIST_PETRIFY: u16 = 53;
    pub const RESIST_VIRUS: u16 = 54;
    pub const RESIST_BIND: u16 = 57;
    pub const RESIST_GRAVITY: u16 = 58;
    pub const RESIST_SLOW: u16 = 59;
    pub const RESIST_AMNESIA: u16 = 63;
    pub const TREASURE_HUNTER_II: u16 = 64;
    pub const TREASURE_HUNTER_III: u16 = 65;
    pub const KICK_ATTACKS: u16 = 66;
    pub const SUBTLE_BLOW: u16 = 67;
    pub const ASSASSIN: u16 = 68;
    pub const DIVINE_VEIL: u16 = 69;
    pub const ZANSHIN: u16 = 70;
    pub const DESPERATE_BLOWS: u16 = 80;
    pub const RECYCLE: u16 = 84;
    pub const STRAFE: u16 = 89;
    pub const CRITICAL_ATTACK: u16 = 98;
    pub const CRITICAL_DEFENSE: u16 = 99;
    pub const TACTICAL_PARRY: u16 = 100;
    pub const TACTICAL_GUARD: u16 = 101;
    pub const SHIELD_DEFENSE: u16 = 102;
    pub const STOUT_SERVANT: u16 = 103;
    pub const TRUE_SHOT: u16 = 104;
    pub const BLOOD_BOON: u16 = 105;
    pub const SKILLCHAIN_BONUS: u16 = 106;
    pub const FENCER: u16 = 107;
    pub const CONSERVE_TP: u16 = 108;
    pub const OCCULT_ACUMEN: u16 = 109;
    pub const MAGIC_BURST_BONUS: u16 = 110;
    pub const DIVINE_BENISON: u16 = 111;
    pub const ELEMENTAL_CELERITY: u16 = 112;
    pub const DEAD_AIM: u16 = 113;
    pub const TRANQUIL_HEART: u16 = 114;
    pub const STALWART_SOUL: u16 = 115;
    pub const CARDINAL_CHANT: u16 = 116;
    pub const TENACITY: u16 = 117;
    pub const INQUARTATA: u16 = 118;
    pub const DAKEN: u16 = 123;
    pub const SMITE: u16 = 127;
    pub const DAMAGE_LIMIT: u16 = 129;
    pub const WEAPON_SKILL_BOOST: u16 = 134;
    pub const MAX_HP_BOOST_II: u16 = 135;
    pub const SHIELD_BARRIER: u16 = 136;
    pub const TANDEM_STRIKE: u16 = 137;
    pub const TANDEM_BLOW: u16 = 138;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Row {
    pub job: Job,
    /// The client's trait id.
    pub id: u16,
    pub level: u8,
    pub rank: u8,
    pub value: u16,
    pub second: u16,
}

/// The jobs by the letters the game writes them with, in job order.
pub const CODES: [(Job, &str); 22] = [
    (Job::Warrior, "WAR"),
    (Job::Monk, "MNK"),
    (Job::WhiteMage, "WHM"),
    (Job::BlackMage, "BLM"),
    (Job::RedMage, "RDM"),
    (Job::Thief, "THF"),
    (Job::Paladin, "PLD"),
    (Job::DarkKnight, "DRK"),
    (Job::Beastmaster, "BST"),
    (Job::Bard, "BRD"),
    (Job::Ranger, "RNG"),
    (Job::Samurai, "SAM"),
    (Job::Ninja, "NIN"),
    (Job::Dragoon, "DRG"),
    (Job::Summoner, "SMN"),
    (Job::BlueMage, "BLU"),
    (Job::Corsair, "COR"),
    (Job::Puppetmaster, "PUP"),
    (Job::Dancer, "DNC"),
    (Job::Scholar, "SCH"),
    (Job::Geomancer, "GEO"),
    (Job::RuneFencer, "RUN"),
];
fn job(code: &str) -> Option<Job> {
    CODES.iter().find(|(_, c)| *c == code).map(|(j, _)| *j)
}
pub fn code(job: Job) -> &'static str {
    CODES
        .iter()
        .find(|(j, _)| *j == job)
        .map_or("", |(_, c)| *c)
}

fn parse(source: &str) -> Result<Vec<Row>, String> {
    let mut lines = source.lines().filter(|l| !l.starts_with('#'));
    if lines.next() != Some("job\ttrait\tlevel\trank\tvalue\tsecond") {
        return Err("Unknown trait book header".into());
    }
    let mut rows: Vec<Row> = Vec::new();
    for line in lines {
        let bad = || format!("Invalid trait book row: {line}");
        let f: Vec<&str> = line.split('\t').collect();
        let [j, id, level, rank, value, second] = f[..] else {
            return Err(bad());
        };
        let row = Row {
            job: job(j).ok_or_else(bad)?,
            id: id.parse().map_err(|_| bad())?,
            level: level.parse().map_err(|_| bad())?,
            rank: rank.parse().map_err(|_| bad())?,
            value: value.parse().map_err(|_| bad())?,
            second: second.parse().map_err(|_| bad())?,
        };
        let climbs = rows
            .iter()
            .rev()
            .find(|r| (r.job, r.id) == (row.job, row.id))
            .is_none_or(|r| r.level < row.level && r.value <= row.value);
        if !(1..=99).contains(&row.level) || !climbs || label(row.id).is_none() {
            return Err(bad());
        }
        rows.push(row);
    }
    Ok(rows)
}

fn parse_blue(source: &str) -> Result<Vec<(u16, u8, u16)>, String> {
    let mut lines = source.lines().filter(|l| !l.starts_with('#'));
    if lines.next() != Some("trait\ttier\tvalue") {
        return Err("Unknown blue trait value header".into());
    }
    lines
        .map(|line| {
            let bad = || format!("Invalid blue trait value: {line}");
            let f: Vec<&str> = line.split('\t').collect();
            let [id, tier, value] = f[..] else {
                return Err(bad());
            };
            Ok((
                id.parse().map_err(|_| bad())?,
                tier.parse().map_err(|_| bad())?,
                value.parse().map_err(|_| bad())?,
            ))
        })
        .collect()
}

/// Every row, by job, trait and level.
pub fn rows() -> &'static [Row] {
    static ROWS: OnceLock<Vec<Row>> = OnceLock::new();
    ROWS.get_or_init(|| parse(SOURCE).expect("content/lsb/job-trait-book.tsv"))
}
/// The rows of one trait.
fn of(id: u16) -> &'static [Row] {
    static BY_ID: OnceLock<Vec<Vec<Row>>> = OnceLock::new();
    BY_ID
        .get_or_init(|| {
            let most = rows().iter().map(|r| r.id).max().unwrap_or(0);
            let mut by = vec![Vec::new(); usize::from(most) + 1];
            for r in rows() {
                by[usize::from(r.id)].push(*r);
            }
            by
        })
        .get(usize::from(id))
        .map_or(&[], Vec::as_slice)
}
/// What `tier` of a Blue Mage's spell-set trait gives.
pub fn blue_value(id: u16, tier: u8) -> u16 {
    static VALUES: OnceLock<Vec<(u16, u8, u16)>> = OnceLock::new();
    VALUES
        .get_or_init(|| parse_blue(BLUE).expect("content/lsb/blue-trait-values.tsv"))
        .iter()
        .filter(|(i, t, _)| *i == id && *t <= tier)
        .map(|(_, _, v)| *v)
        .max()
        .unwrap_or(0)
}

pub fn validate_definition() -> Result<(), String> {
    parse_blue(BLUE)?;
    parse(SOURCE).map(|_| ())
}

/// The jobs a career's traits come from with the level each counts at: the
/// main job, and the support job at its own level.
pub fn sources(c: Career) -> [Option<(Job, u8)>; 2] {
    let Ok(rules) = crate::job_content::rules_for(c) else {
        return [None; 2];
    };
    [
        c.main()
            .and_then(|j| c.progress(j, rules).ok().map(|p| (j, p.level))),
        c.support_level_for_selected(rules).ok().flatten(),
    ]
}

/// The strongest tier of trait `id` that one of `sources` holds.
pub fn best_of(sources: [Option<(Job, u8)>; 2], id: u16) -> Option<&'static Row> {
    of(id)
        .iter()
        .filter(|r| {
            sources
                .iter()
                .flatten()
                .any(|(job, level)| r.job == *job && r.level <= *level)
        })
        // The main job's own where both are as strong.
        .max_by_key(|r| (r.value, sources[0].is_some_and(|(j, _)| j == r.job), r.rank))
}
pub fn best(c: Career, id: u16) -> Option<&'static Row> {
    best_of(sources(c), id)
}
/// What trait `id` is worth to a career; 0 without it.
pub fn value(c: Career, id: u16) -> u16 {
    best(c, id).map_or(0, |r| r.value)
}
/// What trait `id` is worth to one job at a level.
pub fn at(job: Job, level: u8, id: u16) -> u16 {
    best_of([Some((job, level)), None], id).map_or(0, |r| r.value)
}

/// The modifier traits a modifier gathers. The traits left out here have
/// readers of their own.
pub fn feeding(m: Mod) -> &'static [u16] {
    use id::*;
    match m {
        Mod::Accuracy | Mod::RangedAccuracy => &[ACCURACY_BONUS],
        Mod::Evasion => &[EVASION_BONUS],
        Mod::Attack | Mod::RangedAttack => &[ATTACK_BONUS],
        Mod::Defense => &[DEFENSE_BONUS],
        Mod::MagicAttack => &[MAGIC_ATTACK],
        Mod::MagicDefense => &[MAGIC_DEFENSE],
        Mod::Regen => &[AUTO_REGEN],
        Mod::RapidShot => &[RAPID_SHOT],
        Mod::FastCast => &[FAST_CAST],
        Mod::ConserveMp => &[CONSERVE_MP],
        Mod::DoubleAttack => &[DOUBLE_ATTACK],
        Mod::TripleAttack => &[TRIPLE_ATTACK],
        Mod::Counter => &[COUNTER],
        Mod::TreasureHunter => &[TREASURE_HUNTER, TREASURE_HUNTER_II, TREASURE_HUNTER_III],
        Mod::Gilfinder => &[GILFINDER],
        Mod::ShieldMasteryTp => &[SHIELD_MASTERY],
        Mod::SleepResist => &[RESIST_SLEEP, TENACITY],
        Mod::PoisonResist => &[RESIST_POISON, TENACITY],
        Mod::ParalyzeResist => &[RESIST_PARALYZE, TENACITY],
        Mod::BlindResist => &[RESIST_BLIND, TENACITY],
        Mod::SilenceResist => &[RESIST_SILENCE, TENACITY],
        Mod::PetrifyResist => &[RESIST_PETRIFY, TENACITY],
        Mod::VirusResist => &[RESIST_VIRUS, TENACITY],
        Mod::BindResist => &[RESIST_BIND, TENACITY],
        Mod::CurseResist => &[TENACITY],
        Mod::GravityResist => &[RESIST_GRAVITY],
        Mod::SlowResist => &[RESIST_SLOW],
        Mod::AmnesiaResist => &[RESIST_AMNESIA],
        Mod::StoreTp => &[STORE_TP],
        Mod::Zanshin => &[ZANSHIN],
        Mod::Refresh => &[AUTO_REFRESH],
        Mod::BeastKiller => &[BEAST_KILLER],
        Mod::PlantoidKiller => &[PLANTOID_KILLER],
        Mod::VerminKiller => &[VERMIN_KILLER],
        Mod::LizardKiller => &[LIZARD_KILLER],
        Mod::BirdKiller => &[BIRD_KILLER],
        Mod::AmorphKiller => &[AMORPH_KILLER],
        Mod::AquanKiller => &[AQUAN_KILLER],
        Mod::UndeadKiller => &[UNDEAD_KILLER],
        Mod::ArcanaKiller => &[ARCANA_KILLER],
        Mod::DemonKiller => &[DEMON_KILLER],
        Mod::DragonKiller => &[DRAGON_KILLER],
        Mod::KickAttack => &[KICK_ATTACKS],
        Mod::SubtleBlow => &[SUBTLE_BLOW],
        Mod::Recycle => &[RECYCLE],
        Mod::CriticalDamage => &[CRITICAL_ATTACK],
        Mod::CriticalDefense => &[CRITICAL_DEFENSE],
        Mod::BloodBoon => &[BLOOD_BOON],
        Mod::FencerTp | Mod::FencerCritical => &[FENCER],
        Mod::OccultAcumen => &[OCCULT_ACUMEN],
        Mod::BurstBonusUncapped => &[MAGIC_BURST_BONUS],
        Mod::SkillchainDamage => &[SKILLCHAIN_BONUS],
        _ => &[],
    }
}
/// What a row gives to modifier `m`.
pub fn given(row: &Row, m: Mod) -> i32 {
    i32::from(match (row.id, m) {
        (id::FENCER, Mod::FencerCritical) => row.second,
        // That modifier counts hundredths of a percent.
        (id::SKILLCHAIN_BONUS, _) => 100 * row.value,
        _ => row.value,
    })
}

/// The trait's name as the game shows it, without its tier.
pub fn label(id: u16) -> Option<&'static str> {
    use id::*;
    Some(match id {
        ACCURACY_BONUS => "Accuracy Bonus",
        EVASION_BONUS => "Evasion Bonus",
        ATTACK_BONUS => "Attack Bonus",
        DEFENSE_BONUS => "Defense Bonus",
        MAGIC_ATTACK => "Magic Atk. Bonus",
        MAGIC_DEFENSE => "Magic Def. Bonus",
        MAX_HP_BOOST => "Max HP Boost",
        MAX_MP_BOOST => "Max MP Boost",
        AUTO_REGEN => "Auto Regen",
        AUTO_REFRESH => "Auto Refresh",
        RAPID_SHOT => "Rapid Shot",
        FAST_CAST => "Fast Cast",
        CONSERVE_MP => "Conserve MP",
        STORE_TP => "Store TP",
        DOUBLE_ATTACK => "Double Attack",
        TRIPLE_ATTACK => "Triple Attack",
        COUNTER => "Counter",
        DUAL_WIELD => "Dual Wield",
        TREASURE_HUNTER => "Treasure Hunter",
        GILFINDER => "Gilfinder",
        ALERTNESS => "Alertness",
        STEALTH => "Stealth",
        MARTIAL_ARTS => "Martial Arts",
        CLEAR_MIND => "Clear Mind",
        SHIELD_MASTERY => "Shield Mastery",
        BEAST_KILLER => "Beast Killer",
        PLANTOID_KILLER => "Plantoid Killer",
        VERMIN_KILLER => "Vermin Killer",
        LIZARD_KILLER => "Lizard Killer",
        BIRD_KILLER => "Bird Killer",
        AMORPH_KILLER => "Amorph Killer",
        AQUAN_KILLER => "Aquan Killer",
        UNDEAD_KILLER => "Undead Killer",
        ARCANA_KILLER => "Arcana Killer",
        DEMON_KILLER => "Demon Killer",
        DRAGON_KILLER => "Dragon Killer",
        RESIST_SLEEP => "Resist Sleep",
        RESIST_POISON => "Resist Poison",
        RESIST_PARALYZE => "Resist Paralyze",
        RESIST_BLIND => "Resist Blind",
        RESIST_SILENCE => "Resist Silence",
        RESIST_PETRIFY => "Resist Petrify",
        RESIST_VIRUS => "Resist Virus",
        RESIST_BIND => "Resist Bind",
        RESIST_GRAVITY => "Resist Gravity",
        RESIST_SLOW => "Resist Slow",
        RESIST_AMNESIA => "Resist Amnesia",
        TREASURE_HUNTER_II => "Treasure Hunter II",
        TREASURE_HUNTER_III => "Treasure Hunter III",
        KICK_ATTACKS => "Kick Attacks",
        SUBTLE_BLOW => "Subtle Blow",
        ASSASSIN => "Assassin",
        DIVINE_VEIL => "Divine Veil",
        ZANSHIN => "Zanshin",
        DESPERATE_BLOWS => "Desperate Blows",
        RECYCLE => "Recycle",
        STRAFE => "Strafe",
        CRITICAL_ATTACK => "Crit. Atk. Bonus",
        CRITICAL_DEFENSE => "Crit. Def. Bonus",
        TACTICAL_PARRY => "Tactical Parry",
        TACTICAL_GUARD => "Tactical Guard",
        SHIELD_DEFENSE => "Shield Def. Bonus",
        STOUT_SERVANT => "Stout Servant",
        TRUE_SHOT => "True Shot",
        BLOOD_BOON => "Blood Boon",
        SKILLCHAIN_BONUS => "Skillchain Bonus",
        FENCER => "Fencer",
        CONSERVE_TP => "Conserve TP",
        OCCULT_ACUMEN => "Occult Acumen",
        MAGIC_BURST_BONUS => "Mag. Burst Bonus",
        DIVINE_BENISON => "Divine Benison",
        ELEMENTAL_CELERITY => "Elemental Celerity",
        DEAD_AIM => "Dead Aim",
        TRANQUIL_HEART => "Tranquil Heart",
        STALWART_SOUL => "Stalwart Soul",
        CARDINAL_CHANT => "Cardinal Chant",
        TENACITY => "Tenacity",
        INQUARTATA => "Inquartata",
        DAKEN => "Daken",
        SMITE => "Smite",
        DAMAGE_LIMIT => "Damage Limit+",
        WEAPON_SKILL_BOOST => "WS Damage Boost",
        MAX_HP_BOOST_II => "Max HP Boost II",
        SHIELD_BARRIER => "Shield Barrier",
        TANDEM_STRIKE => "Tandem Strike",
        TANDEM_BLOW => "Tandem Blow",
        _ => return None,
    })
}

/// What a tier does, in a sentence. ENGINE wording.
pub fn effect(row: &Row) -> String {
    use id::*;
    let n = row.value;
    match row.id {
        ACCURACY_BONUS => format!("Accuracy and ranged accuracy +{n}."),
        EVASION_BONUS => format!("Evasion +{n}."),
        ATTACK_BONUS => format!("Attack and ranged attack +{n}."),
        DEFENSE_BONUS => format!("Defense +{n}."),
        MAGIC_ATTACK => format!("Magic attack +{n}."),
        MAGIC_DEFENSE => format!("Magic defense +{n}."),
        MAX_HP_BOOST | MAX_HP_BOOST_II => format!("Maximum HP +{n}."),
        MAX_MP_BOOST => format!("Maximum MP +{n}."),
        AUTO_REGEN => format!("Recovers {n} HP every 3 seconds."),
        AUTO_REFRESH => format!("Recovers {n} MP every 3 seconds."),
        RAPID_SHOT => format!("{n}% chance of a faster ranged attack."),
        FAST_CAST => format!("Casts {n}% faster; recasts {}% shorter.", n / 2),
        CONSERVE_MP => format!("{n}% chance that a spell costs less MP."),
        STORE_TP => format!("TP gained from hits +{n}%."),
        DOUBLE_ATTACK => format!("{n}% chance to strike twice."),
        TRIPLE_ATTACK => format!("{n}% chance to strike three times."),
        COUNTER => format!("{n}% chance to counter a melee attack."),
        DUAL_WIELD => format!("Wields two one-handed weapons, with {n}% less delay."),
        TREASURE_HUNTER | TREASURE_HUNTER_II | TREASURE_HUNTER_III => {
            "Monsters drop items more often.".into()
        }
        GILFINDER => "Monsters drop more gil.".into(),
        ALERTNESS => "Monsters notice you from less far. No effect yet.".into(),
        STEALTH => "Monsters hear you from less far.".into(),
        MARTIAL_ARTS => format!("Hand-to-hand delay -{n}."),
        CLEAR_MIND => format!("Recovers {n} more MP a tick while resting."),
        SHIELD_MASTERY => format!("A shield block gives {n} TP."),
        BEAST_KILLER | PLANTOID_KILLER | VERMIN_KILLER | LIZARD_KILLER | BIRD_KILLER
        | AMORPH_KILLER | AQUAN_KILLER | UNDEAD_KILLER | ARCANA_KILLER | DEMON_KILLER
        | DRAGON_KILLER => {
            let kind = label(row.id).unwrap_or("").trim_end_matches(" Killer");
            format!(
                "{n}% chance to intimidate {} monsters.",
                kind.to_lowercase()
            )
        }
        TENACITY => format!("{n}% chance to resist most status ailments."),
        48..=63 => {
            let ailment = label(row.id).unwrap_or("").trim_start_matches("Resist ");
            format!("{n}% chance to resist {}.", ailment.to_lowercase())
        }
        KICK_ATTACKS => format!("{n}% chance of a kick in a hand-to-hand round."),
        SUBTLE_BLOW => format!("Your hits give their target {n}% less TP."),
        ASSASSIN => "Trick Attack lets Sneak Attack count from beside an ally.".into(),
        DIVINE_VEIL => "Divine Seal spreads your status cures over the party.".into(),
        ZANSHIN => format!("{n}% chance to strike again after a miss."),
        DESPERATE_BLOWS => format!("Last Resort speeds two-handed weapons by {}%.", n / 100),
        RECYCLE => format!("{n}% chance to keep the ammunition of a shot."),
        STRAFE => format!("Wyvern breath accuracy +{n}."),
        CRITICAL_ATTACK => format!("Critical hits deal {n}% more damage."),
        CRITICAL_DEFENSE => format!("Critical hits on you deal {n}% less damage."),
        TACTICAL_PARRY => format!("A parry gives {n} TP."),
        TACTICAL_GUARD => format!("A guard gives {n} TP."),
        SHIELD_DEFENSE => format!("A shield block takes {n} more damage off."),
        STOUT_SERVANT => format!("Your pet takes {n}% less damage."),
        TRUE_SHOT => format!("Shots from the best distance deal {n}% more damage."),
        BLOOD_BOON => format!("{n}% chance that a blood pact costs less MP."),
        SKILLCHAIN_BONUS => format!("Skillchains deal {n}% more damage."),
        FENCER => format!(
            "With a one-handed weapon and no second one: TP bonus +{n}, critical hits +{}%.",
            row.second
        ),
        CONSERVE_TP => format!("{n}% chance that a weapon skill leaves some TP."),
        OCCULT_ACUMEN => format!("Damaging elemental and dark magic gives TP ({n}% of its MP)."),
        MAGIC_BURST_BONUS => format!("Magic bursts deal {n}% more damage."),
        DIVINE_BENISON => format!("Status cures cast {n}% faster."),
        ELEMENTAL_CELERITY => format!("Elemental magic casts {n}% faster."),
        DEAD_AIM => format!("Ranged critical hits deal {n}% more damage."),
        TRANQUIL_HEART => "Healing magic draws less enmity as your skill grows.".into(),
        STALWART_SOUL => format!("Souleater costs {n}% less HP."),
        CARDINAL_CHANT => "Elemental magic is stronger by where you stand. No effect yet.".into(),
        INQUARTATA => format!("Parry chance +{n}%."),
        DAKEN => format!("{n}% chance to throw your shuriken as you strike. No effect yet."),
        SMITE => format!("Attack +{}% with a two-handed weapon.", n * 100 / 256),
        DAMAGE_LIMIT => format!("Your physical damage may rise {n}% higher over the defense."),
        WEAPON_SKILL_BOOST => format!("Weapon skills deal {n}% more damage."),
        SHIELD_BARRIER => "Protect is stronger by your shield's defense.".into(),
        TANDEM_STRIKE => format!("Accuracy +{n} for you and your pet on the same target."),
        TANDEM_BLOW => format!("Subtle Blow +{n} for you and your pet on the same target."),
        _ => String::new(),
    }
}
/// The traits the engine lists but has no rule for yet. ENGINE.
///
/// Alertness: neither source says by how much a monster notices less. Daken:
/// a melee round has no thrown weapon of its own. Cardinal Chant: the bonus
/// by the caster's place about the enemy is not published.
pub const IDLE: &[u16] = &[id::ALERTNESS, id::DAKEN, id::CARDINAL_CHANT];

/// The bytes a frozen record identity hashes: `source` with each
/// re-levelled trait line written back as it read before re788. A trait
/// tier is derived from the career's level and never saved, so moving a
/// tier changes no saved record's meaning; the records that bind their
/// content's identity (PLD1, RNG1, SAM1) keep loading in both directions.
pub fn frozen_source(source: &str, lines: &[(&str, &str)]) -> Vec<u8> {
    let mut out = source.to_owned();
    for (now, before) in lines {
        debug_assert!(out.contains(now), "re788 frozen line {now}");
        out = out.replacen(now, before, 1);
    }
    out.into_bytes()
}

/// A campaign career of `job` at `target` (1-99), every level cap below it
/// earned (Maat's five, then the Nomad Moogle's), for the trait tests.
#[cfg(test)]
pub(crate) fn career_at(job: Job, target: u8) -> crate::jobs::Career {
    use crate::campaign;
    let mut c =
        crate::jobs::Career::start_campaign_encounters(job, campaign::Campaign::SanDoria).unwrap();
    type Unlock = fn(&mut crate::jobs::Career) -> Result<(), String>;
    let maat: [(u8, Unlock); 5] = [
        (55, crate::jobs::Career::unlock_first_limit_break),
        (60, crate::jobs::Career::unlock_mountains),
        (65, crate::jobs::Career::unlock_crests),
        (70, crate::jobs::Career::unlock_clouds),
        (75, crate::jobs::Career::unlock_stars),
    ];
    for (cap, unlock) in maat {
        if target > cap - 5 {
            unlock(&mut c).unwrap();
        }
    }
    let mut from = 75;
    for cap in campaign::POST_75_CAPS {
        if target > from {
            c.unlock_beyond(cap).unwrap();
        }
        from = cap;
    }
    let xp = campaign::progression_99()
        .unwrap()
        .threshold(target)
        .unwrap();
    let rules = crate::job_content::rules_for(c).unwrap();
    c.award(xp, rules).unwrap();
    assert_eq!(crate::melee_skills::career_level(c), target);
    c
}

#[cfg(test)]
mod tests {
    use super::*;
    use id::*;

    #[test]
    fn the_book_reads_and_refuses_what_it_does_not_know() {
        validate_definition().unwrap();
        for (job, code) in CODES {
            // A Blue Mage's traits come from the spells it sets.
            let none = job == crate::jobs::Job::BlueMage;
            assert_eq!(rows().iter().any(|r| r.job == job), !none, "{code}");
        }
        for r in rows() {
            assert!(!effect(r).is_empty(), "{r:?}");
        }
        let head = "job\ttrait\tlevel\trank\tvalue\tsecond\n";
        assert!(parse("job\n").is_err());
        for bad in [
            "XXX\t1\t10\t1\t10\t0",
            "WAR\t999\t10\t1\t10\t0",
            "WAR\t1\t100\t1\t10\t0",
            "WAR\t1\t10\t1\t10",
            // A second tier below the first.
            "WAR\t1\t10\t1\t10\t0\nWAR\t1\t20\t2\t9\t0",
        ] {
            assert!(parse(&format!("{head}{bad}\n")).is_err(), "{bad}");
        }
    }

    /// The tiers BG-Wiki's job pages give, at and just below their levels.
    #[test]
    fn tiers_and_values_are_the_games() {
        for (job, trait_, level, before, value) in [
            (Job::Warrior, DOUBLE_ATTACK, 25, 0, 10),
            (Job::Monk, MAX_HP_BOOST, 15, 0, 30),
            (Job::WhiteMage, CLEAR_MIND, 20, 0, 3),
            (Job::BlackMage, MAGIC_ATTACK, 50, 24, 28),
            (Job::RedMage, FAST_CAST, 15, 0, 10),
            (Job::Thief, TRIPLE_ATTACK, 55, 0, 5),
            (Job::Samurai, STORE_TP, 10, 0, 10),
            (Job::Ninja, DUAL_WIELD, 25, 10, 15),
            (Job::Scholar, MAX_MP_BOOST, 30, 0, 10),
        ] {
            assert_eq!(at(job, level - 1, trait_), before, "{job:?} {trait_}");
            assert_eq!(at(job, level, trait_), value, "{job:?} {trait_}");
        }
    }

    #[test]
    fn the_stronger_job_counts_alone() {
        let sources = |a, b| [Some(a), Some(b)];
        let blm = (Job::BlackMage, 50);
        let rdm = (Job::RedMage, 50);
        for s in [sources(blm, rdm), sources(rdm, blm)] {
            let row = best_of(s, MAGIC_ATTACK).unwrap();
            assert_eq!((row.job, row.value), (Job::BlackMage, 28));
        }
        // As strong: the main job's.
        let war = (Job::Warrior, 10);
        let drk = (Job::DarkKnight, 10);
        let row = best_of(sources(drk, war), ATTACK_BONUS);
        assert!(row.is_none_or(|r| r.job == Job::DarkKnight));
    }
}
