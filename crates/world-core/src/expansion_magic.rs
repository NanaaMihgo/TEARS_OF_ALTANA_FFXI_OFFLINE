//! The shared spells past the frozen 208-slot catalog (re801, post-75 phase 3).
//!
//! `Spell::EXTENDED` is frozen: its order is hashed into the Bard tempo
//! channel layout (BTM1) and the Puppetmaster damage catalog (PDM1), and its
//! slots size the saved learned bitsets and cooldown words. Growing it breaks
//! every adopted save. These spells therefore live beside it
//! (`Spell::SHARED` = the 208 slots, then [`SPELLS`]): their knowledge,
//! recasts, timed effects and an in-flight cast are kept in this module's own
//! record ([`RECORD_SIZE`], save162), keyed by spell id. A later spell joins
//! [`SPELLS`] and the table without another migration: the record stores ids,
//! and [`identity`] keeps its predecessors.
//!
//! LandSandBoat's data (`content/lsb/expansion-magic.tsv`) gives the job
//! levels, MP, cast and recast times, element, animation and area; the
//! potencies are the engine's own scale (documented per spell in [`entry`]).
//! Learned from scrolls, as retail; available once additional magic is
//! adopted (the shared catalog's own gate).
//!
//! The level 76-99 tiers of the engine's existing families (Cure VI, Curaga
//! V, Cura II/III, Holy II, the tier V nukes, the -ja spells, Protect V,
//! Regen V and Refresh II) behave as their family's lower tier does, with
//! their own potency: the lower tier's engine potency scaled by
//! LandSandBoat's own rise between the two tiers (the table's `power` /
//! `gapower`). The nukes, Holy II and the -ja spells take the shared damage
//! paths, the cures the shared party healing path; Protect V, Regen V and
//! Refresh II keep their timers in this record's overlay as Shell V does.
//!
//! The record has two revisions. Revision 1 keys up to [`MAX_SPELLS`]
//! learned spells by id and four overlay timers per actor; it is written
//! whenever it can hold the state, so a save without the new tiers keeps its
//! layout. Revision 2 (more than [`MAX_SPELLS`] learned spells, or a Protect
//! V, Regen V or Refresh II timer) keeps knowledge as a bitset and recasts
//! in [`SPELLS`] order, and every overlay timer in three bytes (Crusade's
//! for the caster only). [`MORE`] joined when the record was full: a sidecar
//! beside the save keeps those spells, and a cast of one is not kept.
use crate::{
    campaign_magic::Entry,
    jobs::Job,
    spellbook::{Definition, Effect, Scroll, Spell, TimingSource},
};
use std::sync::OnceLock;

pub const SOURCE: &str = include_str!("../content/lsb/expansion-magic.tsv");
/// Append-only. Revision 1 of the record is keyed by spell id; revision 2
/// stores knowledge and recasts in this order, so it never changes.
pub const SPELLS: [Spell; 60] = [
    Spell::ShellV,
    Spell::Baramnesia,
    Spell::Baramnesra,
    Spell::PoisongaII,
    Spell::AspirII,
    Spell::Crusade,
    Spell::RegenIV,
    Spell::Fira,
    Spell::FiraII,
    Spell::Blizzara,
    Spell::BlizzaraII,
    Spell::Aera,
    Spell::AeraII,
    Spell::Stonera,
    Spell::StoneraII,
    Spell::Thundara,
    Spell::ThundaraII,
    Spell::Watera,
    Spell::WateraII,
    // The level 76-99 tiers of the existing families.
    Spell::CureVI,
    Spell::CuragaV,
    Spell::HolyII,
    Spell::ProtectV,
    Spell::FireV,
    Spell::BlizzardV,
    Spell::AeroV,
    Spell::StoneV,
    Spell::ThunderV,
    Spell::WaterV,
    Spell::RefreshII,
    Spell::CuraII,
    Spell::CuraIII,
    Spell::Firaja,
    Spell::Blizzaja,
    Spell::Aeroja,
    Spell::Stoneja,
    Spell::Thundaja,
    Spell::Waterja,
    Spell::RegenV,
    Spell::Sandstorm,
    Spell::Rainstorm,
    Spell::Windstorm,
    Spell::Firestorm,
    Spell::Hailstorm,
    Spell::Thunderstorm,
    Spell::Voidstorm,
    Spell::Aurorastorm,
    Spell::Klimaform,
    Spell::Distract,
    Spell::Frazzle,
    Spell::Flurry,
    Spell::Addle,
    Spell::GravityII,
    Spell::HasteII,
    Spell::Temper,
    Spell::Enlight,
    Spell::Endark,
    Spell::DistractII,
    Spell::FrazzleII,
    Spell::FlurryII,
];
/// The table of [`MORE`].
pub const MORE_SOURCE: &str = include_str!("../content/lsb/expansion-magic-more.tsv");
/// The spells the record has no room for: `world_host::job_kit`'s sidecar
/// keeps their knowledge and recasts by id ([`Book::more`]). Append-only.
pub const MORE: [Spell; 17] = [
    Spell::Break,
    Spell::AbsorbAttri,
    Spell::Arise,
    Spell::BoostStr,
    Spell::BoostDex,
    Spell::BoostVit,
    Spell::BoostAgi,
    Spell::BoostInt,
    Spell::BoostMnd,
    Spell::BoostChr,
    Spell::GainStr,
    Spell::GainDex,
    Spell::GainVit,
    Spell::GainAgi,
    Spell::GainInt,
    Spell::GainMnd,
    Spell::GainChr,
];
/// Every spell of this module: the record's, then the sidecar's.
pub const EVERY: [Spell; SPELLS.len() + MORE.len()] = {
    let mut v = [Spell::Cure; SPELLS.len() + MORE.len()];
    let mut i = 0;
    while i < v.len() {
        v[i] = if i < SPELLS.len() {
            SPELLS[i]
        } else {
            MORE[i - SPELLS.len()]
        };
        i += 1;
    }
    v
};
const TICKS: u32 = 60;
/// Engine Shell V: 300/1024 magic damage taken off (retail -29%); Shell IV is
/// 224/1024 in `support-magic.txt`.
pub const SHELL_V_POWER: u16 = 300;
/// Engine Regen IV: 30 HP a 3 s pulse (Regen III 20; LandSandBoat's
/// regen_iv/regen_iii base ratio 3:2).
pub const REGEN_IV_POWER: u16 = 30;
/// Crusade: enmity +30% (LandSandBoat's ENMITY_BOOST power 30), 300 s.
pub const CRUSADE_PERCENT: u16 = 30;
/// Theurgic Focus on a -ra spell: +50 magic attack (LandSandBoat's
/// damage_spell rule, before job point ranks) and half the area radius.
pub const THEURGIC_MAB: u16 = 50;
/// The -ra radius around the target (LandSandBoat AOE 1: 10 yalms).
pub const RA_RADIUS: f32 = 10.0;
/// The -ra cast range.
pub const RA_RANGE: f32 = 20.0;

/// What a spell does in the engine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Shell V on the party within 10 m.
    Shell,
    /// Regen IV on the caster's party within 10 m.
    Regen,
    /// Crusade on the caster.
    Crusade,
    /// Baramnesia (self) / Baramnesra (party): amnesia resistance.
    Bar,
    /// Aspir II: drains the target's MP.
    Aspir,
    /// Poisonga II: poisons the target and enemies around it.
    Poison,
    /// A Geomancer -ra spell centred on the target.
    Ra,
    /// Protect V on the party within 10 m.
    Protect,
    /// Refresh II on the caster or one party member.
    Refresh,
    /// Cure VI, Curaga V, Cura II and Cura III: the shared party healing
    /// path, as Cure V, Curaga IV and Cura.
    Heal,
    /// A single-target nuke: the tier V elemental spells and Holy II take
    /// the shared single-target damage path, as their tier IV / Holy.
    Nuke,
    /// A -ja spell: the shared area-damage path around the target, as -ga.
    Ja,
    /// An effect `job_kit` keeps on the caster (or, Haste II, one party
    /// member): the storms, Klimaform, Flurry, Temper, Enlight and Endark.
    Kit,
    /// A mark `job_kit` keeps on the target, or Gravity II.
    Mark,
    /// Arise: a fallen party member stands again, with Reraise.
    Raise,
    /// Absorb-Attri: one of the target's enhancements.
    Steal,
}
pub fn kind(spell: Spell) -> Kind {
    match spell {
        Spell::ShellV => Kind::Shell,
        Spell::RegenIV | Spell::RegenV => Kind::Regen,
        Spell::ProtectV => Kind::Protect,
        Spell::RefreshII => Kind::Refresh,
        Spell::CureVI | Spell::CuragaV | Spell::CuraII | Spell::CuraIII => Kind::Heal,
        Spell::HolyII
        | Spell::FireV
        | Spell::BlizzardV
        | Spell::AeroV
        | Spell::StoneV
        | Spell::ThunderV
        | Spell::WaterV => Kind::Nuke,
        Spell::Firaja
        | Spell::Blizzaja
        | Spell::Aeroja
        | Spell::Stoneja
        | Spell::Thundaja
        | Spell::Waterja => Kind::Ja,
        Spell::Crusade => Kind::Crusade,
        Spell::Baramnesia | Spell::Baramnesra => Kind::Bar,
        Spell::AspirII => Kind::Aspir,
        Spell::PoisongaII => Kind::Poison,
        Spell::Sandstorm
        | Spell::Rainstorm
        | Spell::Windstorm
        | Spell::Firestorm
        | Spell::Hailstorm
        | Spell::Thunderstorm
        | Spell::Voidstorm
        | Spell::Aurorastorm
        | Spell::Klimaform
        | Spell::Flurry
        | Spell::FlurryII
        | Spell::HasteII
        | Spell::Temper
        | Spell::Enlight
        | Spell::Endark
        | Spell::BoostStr
        | Spell::BoostDex
        | Spell::BoostVit
        | Spell::BoostAgi
        | Spell::BoostInt
        | Spell::BoostMnd
        | Spell::BoostChr
        | Spell::GainStr
        | Spell::GainDex
        | Spell::GainVit
        | Spell::GainAgi
        | Spell::GainInt
        | Spell::GainMnd
        | Spell::GainChr => Kind::Kit,
        Spell::Arise => Kind::Raise,
        Spell::AbsorbAttri => Kind::Steal,
        Spell::Distract
        | Spell::DistractII
        | Spell::Frazzle
        | Spell::FrazzleII
        | Spell::Addle
        | Spell::GravityII
        | Spell::Break => Kind::Mark,
        _ => Kind::Ra,
    }
}
pub fn friendly(spell: Spell) -> bool {
    matches!(
        kind(spell),
        Kind::Shell
            | Kind::Regen
            | Kind::Crusade
            | Kind::Bar
            | Kind::Protect
            | Kind::Refresh
            | Kind::Heal
            | Kind::Kit
            | Kind::Raise
    )
}
/// Whether the spell resolves in `authority::expansion_spells` (its own
/// effects); the others take the shared healing and damage paths.
pub fn resolves_itself(spell: Spell) -> bool {
    !matches!(kind(spell), Kind::Ra | Kind::Heal | Kind::Nuke | Kind::Ja)
}
/// A -ja spell (the shared area-damage path, as -ga).
pub fn ja(spell: Spell) -> bool {
    spell.expansion() && kind(spell) == Kind::Ja
}
/// A tier V nuke or Holy II (the shared single-target damage path).
pub fn nuke(spell: Spell) -> bool {
    spell.expansion() && kind(spell) == Kind::Nuke
}
/// Cure VI, Curaga V, Cura II or Cura III (the shared healing path).
pub fn heal(spell: Spell) -> bool {
    spell.expansion() && kind(spell) == Kind::Heal
}
/// Cura, Cura II or Cura III: centred on the caster, with Cura's misery bonus.
pub fn cura(spell: Spell) -> bool {
    matches!(spell, Spell::Cura | Spell::CuraII | Spell::CuraIII)
}
/// The overlay slot in `support_magic::Effects` that holds this spell's
/// timer: Shell V 0, Regen IV 1, Crusade 2, Baramnesia/Baramnesra 3,
/// Protect V 4, Regen V 5, Refresh II 6.
pub fn overlay(spell: Spell) -> Option<usize> {
    match spell {
        Spell::ProtectV => return Some(4),
        Spell::RegenV => return Some(5),
        Spell::RefreshII => return Some(6),
        _ => {}
    }
    match kind(spell) {
        Kind::Shell => Some(0),
        Kind::Regen => Some(1),
        Kind::Crusade => Some(2),
        Kind::Bar => Some(3),
        _ => None,
    }
}
/// The overlay slot only the caster holds (Crusade).
pub const SELF_SLOT: usize = 2;
/// The overlay slots revision 1 of the record holds.
pub const OVERLAY_V1: usize = 4;
/// Duration in ticks of an overlay effect (Protect V as the Protect family,
/// 1800 s; Regen V 60 s and Refresh II 150 s as LandSandBoat's).
pub fn duration(spell: Spell) -> u32 {
    match kind(spell) {
        Kind::Shell | Kind::Protect => 1800 * TICKS,
        Kind::Regen => 60 * TICKS,
        Kind::Crusade => 300 * TICKS,
        Kind::Bar => 480 * TICKS,
        Kind::Refresh => 150 * TICKS,
        _ => 0,
    }
}
/// Whether the spell reaches the caster's party (Shell V, Regen IV,
/// Baramnesra, Protect V and Regen V: LandSandBoat AOE 4 / party target).
pub fn party_area(spell: Spell) -> bool {
    matches!(
        spell,
        Spell::ShellV | Spell::RegenIV | Spell::Baramnesra | Spell::ProtectV | Spell::RegenV
    )
}
/// Whether the spell reaches only the caster (Crusade, Baramnesia); the
/// others outside [`party_area`] take the chosen party member (Refresh II).
pub fn self_only(spell: Spell) -> bool {
    matches!(spell, Spell::Crusade | Spell::Baramnesia)
        || kind(spell) == Kind::Kit && spell != Spell::HasteII && attribute(spell).is_none()
        || attribute(spell).is_some_and(|(_, party)| !party)
}
/// A friendly spell that takes no companion as its target. The rest, Cure VI,
/// Curaga V, Refresh II, Haste II and Arise, take one.
pub fn centred(spell: Spell) -> bool {
    spell.expansion()
        && friendly(spell)
        && (party_area(spell)
            || self_only(spell)
            || cura(spell)
            || attribute(spell).is_some_and(|(_, party)| party))
}
/// The attribute (Strength first) a Boost or Gain spell raises, and whether it
/// reaches the party (Boost).
pub fn attribute(spell: Spell) -> Option<(usize, bool)> {
    let id = spell as usize;
    match id {
        479..=485 => Some((id - 479, true)),
        486..=492 => Some((id - 486, false)),
        _ => None,
    }
}

#[derive(Clone, Debug)]
pub struct Row {
    pub spell: Spell,
    pub name: &'static str,
    pub scroll: u32,
    pub levels: Vec<(Job, u8)>,
    pub element: u8,
    pub skill: u8,
    pub mp: u16,
    pub cast_ms: u32,
    pub recast_ms: u32,
    pub animation: u16,
    pub aoe: u8,
    pub power: u16,
    pub ga: u16,
    pub ga_power: u16,
}
const JOB_KEYS: [&str; 22] = [
    "war", "mnk", "whm", "blm", "rdm", "thf", "pld", "drk", "bst", "brd", "rng", "sam", "nin",
    "drg", "smn", "blu", "cor", "pup", "dnc", "sch", "geo", "run",
];
fn parse(source: &'static str, spells: &[Spell]) -> Result<Vec<Row>, String> {
    let mut lines = source
        .lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty());
    if lines.next()
        != Some("id\tname\tscroll\tlevels\telement\tskill\tmp\tcast\trecast\tanimation\taoe\ttargets\tpower\tga\tgapower")
    {
        return Err("Invalid expansion magic header".into());
    }
    let mut rows = Vec::new();
    for line in lines {
        let f: Vec<_> = line.split('\t').collect();
        if f.len() != 15 {
            return Err("Invalid expansion magic row".into());
        }
        let n = |i: usize| {
            f[i].parse::<u32>()
                .map_err(|_| format!("Invalid expansion magic number: {line}"))
        };
        let spell = Spell::decode(n(0)? as u16)?;
        let mut levels = Vec::new();
        for pair in f[3].split(',') {
            let (key, level) = pair
                .split_once(':')
                .ok_or("Invalid expansion magic level")?;
            let job = JOB_KEYS
                .iter()
                .position(|k| *k == key)
                .map(|i| Job::ROSTER[i])
                .ok_or("Unknown expansion magic job")?;
            let level = level
                .parse::<u8>()
                .ok()
                .filter(|l| (1..=99).contains(l))
                .ok_or("Invalid expansion magic level")?;
            levels.push((job, level));
        }
        rows.push(Row {
            spell,
            name: f[1],
            scroll: n(2)?,
            levels,
            element: n(4)? as u8,
            skill: n(5)? as u8,
            mp: n(6)? as u16,
            cast_ms: n(7)?,
            recast_ms: n(8)?,
            animation: n(9)? as u16,
            aoe: n(10)? as u8,
            power: n(12)? as u16,
            ga: n(13)? as u16,
            ga_power: n(14)? as u16,
        });
    }
    if rows.len() != spells.len() || rows.iter().zip(spells).any(|(r, s)| r.spell != *s) {
        return Err("Expansion magic rows differ from the catalog".into());
    }
    Ok(rows)
}
pub fn rows() -> &'static [Row] {
    static DATA: OnceLock<Vec<Row>> = OnceLock::new();
    DATA.get_or_init(|| {
        let mut rows = parse(SOURCE, &SPELLS).expect("bundled expansion magic table");
        rows.extend(parse(MORE_SOURCE, &MORE).expect("bundled expansion magic table"));
        rows
    })
}
pub fn row(spell: Spell) -> &'static Row {
    rows()
        .iter()
        .find(|r| r.spell == spell)
        .expect("expansion spell")
}
/// LandSandBoat's job level for the spell, if the job learns it.
pub fn level(spell: Spell, job: Job) -> Option<u8> {
    row(spell)
        .levels
        .iter()
        .find(|(j, _)| *j == job)
        .map(|(_, l)| *l)
}
fn effect(spell: Spell) -> Effect {
    match kind(spell) {
        Kind::Shell => Effect::MagicDefense,
        Kind::Regen => Effect::Regeneration,
        Kind::Protect => Effect::Defense,
        Kind::Refresh => Effect::Refresh,
        Kind::Heal if spell == Spell::CureVI => Effect::RestoreHp,
        Kind::Heal => Effect::RestorePartyHp,
        Kind::Aspir => Effect::AbsorbMp,
        Kind::Crusade
        | Kind::Bar
        | Kind::Poison
        | Kind::Kit
        | Kind::Mark
        | Kind::Raise
        | Kind::Steal => Effect::Enfeeble,
        Kind::Nuke if row(spell).element == 7 => Effect::LightDamage,
        Kind::Ra | Kind::Nuke | Kind::Ja => match row(spell).element {
            1 => Effect::FireDamage,
            2 => Effect::IceDamage,
            3 => Effect::WindDamage,
            4 => Effect::EarthDamage,
            5 => Effect::LightningDamage,
            _ => Effect::WaterDamage,
        },
    }
}
/// Gil at the LandSandBoat shop that stocks the scroll (Ledericus for the
/// -ra spells; Poisonga II and the level 76-99 tiers have no LandSandBoat
/// vendor: 0).
pub fn price(spell: Spell) -> u32 {
    match spell {
        Spell::ShellV => 135_945,
        Spell::Baramnesia | Spell::Baramnesra => 30_240,
        Spell::AspirII => 79_800,
        Spell::Crusade => 155_925,
        Spell::RegenIV => 50_400,
        Spell::Fira => 34_000,
        Spell::FiraII => 604_800,
        Spell::Blizzara => 46_440,
        Spell::BlizzaraII => 652_800,
        Spell::Aera => 26_600,
        Spell::AeraII => 556_800,
        Spell::Stonera => 7_476,
        Spell::StoneraII => 504_000,
        Spell::Thundara => 54_600,
        Spell::ThundaraII => 722_700,
        Spell::Watera => 21_000,
        Spell::WateraII => 530_265,
        // LandSandBoat's shops of these: Layton's storm schemas (the engine
        // does not place him), Falgima, Tya Padolih, Nilerouche, Hasim and
        // Mamaroon.
        Spell::Firestorm => 8_060,
        Spell::Rainstorm => 6_318,
        Spell::Thunderstorm => 9_100,
        Spell::Hailstorm => 8_580,
        Spell::Sandstorm => 5_200,
        Spell::Windstorm => 6_786,
        Spell::Aurorastorm => 11_440,
        Spell::Voidstorm => 10_725,
        Spell::Flurry => 34_320,
        Spell::Distract => 20_384,
        Spell::Frazzle => 28_304,
        Spell::DistractII => 175_827,
        Spell::FrazzleII => 217_000,
        Spell::Addle => 130_378,
        Spell::Enlight | Spell::Endark => 100_800,
        Spell::Break => 126_000,
        Spell::BoostStr | Spell::GainStr => 89_804,
        Spell::BoostDex | Spell::GainDex => 99_613,
        Spell::BoostVit | Spell::GainVit => 73_740,
        Spell::BoostAgi | Spell::GainAgi => 85_680,
        Spell::BoostInt | Spell::GainInt => 94_461,
        Spell::BoostMnd | Spell::GainMnd => 77_500,
        Spell::BoostChr | Spell::GainChr => 81_900,
        _ => 0,
    }
}
/// The spells that joined the table last, whose scrolls the Auction House
/// sells at any level when no shop in play does (`lsb_shops`).
pub fn newest() -> &'static [Spell] {
    &EVERY[39..]
}
fn potency(spell: Spell) -> u16 {
    let r = row(spell);
    if r.ga != 0 && kind(spell) != Kind::Ra {
        // A level 76-99 tier: the engine's lower tier x LandSandBoat's rise.
        let lower = Spell::decode(r.ga).expect("lower tier reference");
        let base = if lower.expansion() {
            potency(lower)
        } else if lower.support() {
            crate::support_magic::entry(lower).potency
        } else if crate::party_magic::catalog()
            .iter()
            .any(|e| e.definition.spell == lower)
        {
            crate::party_magic::potency(lower)
        } else {
            crate::campaign_magic::entry(lower).potency
        };
        return (u32::from(base) * u32::from(r.power) / u32::from(r.ga_power.max(1))) as u16;
    }
    match kind(spell) {
        Kind::Shell => SHELL_V_POWER,
        Kind::Regen => REGEN_IV_POWER,
        Kind::Crusade => CRUSADE_PERCENT,
        Kind::Bar | Kind::Kit | Kind::Mark | Kind::Raise | Kind::Steal => 1,
        // Aspir II drains 5/3 of Aspir (LandSandBoat absorb_spell: 0.5 x skill
        // + 30 against 0.3 x skill + 20 below 300 skill).
        Kind::Aspir => crate::control_magic::entry(Spell::Aspir).potency * 5 / 3,
        // Poisonga's tier (LandSandBoat: power 1 for both, 120 s against 90 s).
        Kind::Poison => crate::control_magic::entry(Spell::Poisonga).potency,
        // Every level 76-99 tier names its lower tier (above).
        Kind::Protect | Kind::Refresh | Kind::Heal | Kind::Nuke | Kind::Ja => 0,
        // The engine's same-element, same-tier -ga potency x LandSandBoat's
        // PC_POWER ratio (Fira 240 against Firaga 120 ...).
        Kind::Ra => {
            let ga = Spell::decode(r.ga).expect("-ga reference");
            let base = crate::elemental_area_magic::entry(ga).potency;
            (u32::from(base) * u32::from(r.power) / u32::from(r.ga_power.max(1))) as u16
        }
    }
}
/// The table's skill column for Elemental Magic.
const ELEMENTAL: u8 = 36;
fn table_ticks(r: &Row) -> u16 {
    (r.recast_ms * TICKS / 1000) as u16
}
/// The table's own recast of the Elemental Magic spell with this retail id.
pub(crate) fn table_recast(spell: u16) -> Option<u16> {
    rows()
        .iter()
        .find(|r| r.skill == ELEMENTAL && r.spell as u16 == spell)
        .map(table_ticks)
}
fn entries() -> &'static [Entry] {
    static DATA: OnceLock<Vec<Entry>> = OnceLock::new();
    DATA.get_or_init(|| {
        rows()
            .iter()
            .map(|r| {
                let mut initial = [0u8; 6];
                for (j, l) in &r.levels {
                    if let Some(slot) = j.frozen() {
                        initial[slot] = *l;
                    }
                }
                Entry {
                    key: r.name,
                    definition: Definition {
                        spell: r.spell,
                        scroll: Scroll::decode(r.scroll).expect("expansion scroll"),
                        label: crate::inventory::Item::decode(r.scroll)
                            .expect("expansion scroll item")
                            .label()
                            .trim_start_matches("Scroll of "),
                        mp: r.mp,
                        casting_ticks: (r.cast_ms * TICKS / 1000) as u16,
                        recast_ticks: if r.skill == ELEMENTAL {
                            crate::spell_power::lengthened(table_ticks(r))
                        } else {
                            table_ticks(r)
                        },
                        initial_job_levels: initial,
                        roster_job_levels: [0; crate::jobs::ROSTER_EXTRA],
                        effect: effect(r.spell),
                        timing_source: TimingSource::WindowerResource,
                    },
                    potency: potency(r.spell),
                    buy: price(r.spell),
                }
            })
            .collect()
    })
}
pub fn entry(spell: Spell) -> &'static Entry {
    entries()
        .iter()
        .find(|e| e.definition.spell == spell)
        .expect("expansion spell entry")
}
pub fn definition(spell: Spell) -> &'static Definition {
    &entry(spell).definition
}
/// Whether the career's main or support job may learn (or cast) the spell.
pub fn eligible(career: crate::jobs::Career, spell: Spell, _cast: bool) -> bool {
    let Ok(rules) = crate::job_content::rules_for(career) else {
        return false;
    };
    let main = career
        .main()
        .and_then(|j| career.progress(j, rules).ok().map(|p| (j, p.level)));
    let support = career.support_level_for_selected(rules).ok().flatten();
    [main, support]
        .into_iter()
        .flatten()
        .any(|(job, level)| level_of(spell, job).is_some_and(|need| level >= need))
}
fn level_of(spell: Spell, job: Job) -> Option<u8> {
    level(spell, job)
}

fn table_identity(source: &str) -> u64 {
    crate::area::fingerprint(
        &[
            b"expansion-magic-v1:keyed-by-spell-id:append-only:shared-after-208".as_slice(),
            source
                .lines()
                .filter(|l| !l.starts_with('#') && !l.is_empty())
                .collect::<Vec<_>>()
                .join("\n")
                .as_bytes(),
        ]
        .concat(),
    )
}
/// The table identity bound into the record. A record of any listed identity
/// decodes; a later table appends to [`predecessors`].
pub fn identity() -> u64 {
    static ID: OnceLock<u64> = OnceLock::new();
    *ID.get_or_init(|| table_identity(SOURCE))
}
pub fn predecessors() -> &'static [u64] {
    // re801's nineteen-spell table, before the level 76-99 tiers joined.
    // Then the thirty-nine, before the storms and their company joined; then
    // the table with Temper at Red Mage 95 only.
    &[
        0xa541_1af5_2c1b_8a1e,
        0x5eca_1a9a_f381_b873,
        0x7139_317a_8b91_724f,
    ]
}

/// The saved record: magic `XSP1`, revision, table identity, learned spells
/// with their recasts, the in-flight cast of an expansion spell, and the
/// effect overlay timers of the party.
///
/// Revision 1: the learned spells keyed by id (up to [`MAX_SPELLS`], sorted)
/// and four `u32` overlay timers per actor. Revision 2: a `u64` knowledge
/// bitset in [`SPELLS`] order at byte 16, one `u16` recast per [`SPELLS`]
/// slot from [`ENTRIES_AT`] (up to [`SLOTS`]), and the [`OVERLAY`] timers in
/// three bytes each (slot by slot, every actor, but only the caster's for
/// [`SELF_SLOT`]). The cast fields sit at [`CAST_AT`] in both.
pub const RECORD_SIZE: usize = 320;
pub const MAX_SPELLS: usize = 32;
pub const ENTRIES_AT: usize = 32;
pub const CAST_AT: usize = ENTRIES_AT + MAX_SPELLS * 4;
pub const EFFECTS_AT: usize = CAST_AT + 16;
/// The overlay slots (Shell V, Regen IV, Crusade, Baramnesia/Baramnesra,
/// Protect V, Regen V, Refresh II).
pub const OVERLAY: usize = 7;
pub const ACTORS: usize = 7;
/// Revision 2's knowledge capacity (the bitset and the recast words).
pub const SLOTS: usize = 64;
const _: () = assert!(SPELLS.len() <= SLOTS && ENTRIES_AT + SLOTS * 2 <= CAST_AT);
/// The end of revision 1's overlay (every byte after it is zero).
pub const EFFECTS_V1_END: usize = EFFECTS_AT + ACTORS * OVERLAY_V1 * 4;
/// The end of revision 2's overlay (every byte after it is zero).
pub const EFFECTS_V2_END: usize = EFFECTS_AT + ((OVERLAY - 1) * ACTORS + 1) * 3;
const _: () = assert!(EFFECTS_V2_END <= RECORD_SIZE);
/// The largest overlay timer revision 2 holds.
pub const TIMER_V2_MAX: u32 = 0x00ff_ffff;

/// Where revision 2 keeps actor `t`'s timer of overlay `slot` (`None` for a
/// companion's [`SELF_SLOT`]).
pub fn overlay_v2_at(t: usize, slot: usize) -> Option<usize> {
    if slot == SELF_SLOT && t != 0 {
        return None;
    }
    let before = (0..slot)
        .map(|s| if s == SELF_SLOT { 1 } else { ACTORS })
        .sum::<usize>();
    let within = if slot == SELF_SLOT { 0 } else { t };
    Some(EFFECTS_AT + (before + within) * 3)
}

/// The record revision a learned book needs (1 when revision 1 holds it).
pub fn revision_for(book: Book, overlay: &[[u32; OVERLAY]; ACTORS]) -> u32 {
    if book.recorded().learned().count() <= MAX_SPELLS
        && overlay
            .iter()
            .all(|row| row[OVERLAY_V1..].iter().all(|t| *t == 0))
    {
        1
    } else {
        2
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Book {
    learned: u128,
    recasts: [u16; EVERY.len()],
}
/// The spells the record holds, as [`Book`]'s bits.
const RECORDED: u128 = (1 << SPELLS.len()) - 1;
/// The spells of [`MORE`] a book knows, with their recasts.
pub type More = Vec<(Spell, u16)>;
impl Default for Book {
    fn default() -> Self {
        Self {
            learned: 0,
            recasts: [0; EVERY.len()],
        }
    }
}
fn slot(spell: Spell) -> Option<usize> {
    EVERY.iter().position(|s| *s == spell)
}
impl Book {
    /// Whether the record has something to hold.
    pub fn used(self) -> bool {
        self.recorded() != Self::default()
    }
    /// The book as the record holds it.
    fn recorded(mut self) -> Self {
        self.learned &= RECORDED;
        self.recasts[SPELLS.len()..].fill(0);
        self
    }
    /// What the sidecar keeps.
    pub fn more(self) -> More {
        MORE.into_iter()
            .filter(|s| self.knows(*s))
            .map(|s| (s, self.remaining(s)))
            .collect()
    }
    /// Put back what the sidecar kept.
    pub fn restore_more(&mut self, more: &[(Spell, u16)]) -> Result<(), String> {
        let mut next = self.recorded();
        for (spell, recast) in more {
            if !MORE.contains(spell) || !next.learn(*spell) {
                return Err("Unknown or repeated spell".into());
            }
            next.set_recast(*spell, *recast);
        }
        next.validate()?;
        *self = next;
        Ok(())
    }
    pub fn knows(self, spell: Spell) -> bool {
        slot(spell).is_some_and(|i| self.learned & (1 << i) != 0)
    }
    pub fn learn(&mut self, spell: Spell) -> bool {
        let Some(i) = slot(spell) else {
            return false;
        };
        let changed = self.learned & (1 << i) == 0;
        self.learned |= 1 << i;
        changed
    }
    pub fn remaining(self, spell: Spell) -> u16 {
        slot(spell).map_or(0, |i| self.recasts[i])
    }
    pub(crate) fn set_recast(&mut self, spell: Spell, ticks: u16) {
        if let Some(i) = slot(spell) {
            self.recasts[i] = ticks;
        }
    }
    pub(crate) fn tick(&mut self) {
        for r in &mut self.recasts {
            *r = r.saturating_sub(1);
        }
    }
    pub fn learned(self) -> impl Iterator<Item = Spell> {
        EVERY.into_iter().filter(move |s| self.knows(*s))
    }
    pub fn validate(self) -> Result<(), String> {
        if self.learned >> EVERY.len() != 0 {
            return Err("Unknown expansion spell knowledge".into());
        }
        for (i, s) in EVERY.iter().enumerate() {
            if self.recasts[i] > definition(*s).recast_ticks
                || self.recasts[i] != 0 && self.learned & (1 << i) == 0
            {
                return Err("Expansion spell recast exceeds its bound or is unlearned".into());
            }
        }
        Ok(())
    }
    /// Writes the header and the learned spells in `revision`'s layout
    /// (revision 1: entries sorted by id; revision 2: bitset and recasts in
    /// [`SPELLS`] order).
    pub(crate) fn encode_into(self, b: &mut [u8; RECORD_SIZE], revision: u32) {
        b[..4].copy_from_slice(b"XSP1");
        b[4..8].copy_from_slice(&revision.to_le_bytes());
        b[8..16].copy_from_slice(&identity().to_le_bytes());
        if revision == 2 {
            b[16..24].copy_from_slice(&((self.learned & RECORDED) as u64).to_le_bytes());
            for (i, r) in self.recasts.into_iter().take(SPELLS.len()).enumerate() {
                let at = ENTRIES_AT + i * 2;
                b[at..at + 2].copy_from_slice(&r.to_le_bytes());
            }
            return;
        }
        let mut learned: Vec<Spell> = self.recorded().learned().collect();
        learned.sort_unstable_by_key(|s| *s as u16);
        b[16..20].copy_from_slice(&(learned.len() as u32).to_le_bytes());
        for (n, s) in learned.into_iter().enumerate() {
            let at = ENTRIES_AT + n * 4;
            b[at..at + 2].copy_from_slice(&(s as u16).to_le_bytes());
            b[at + 2..at + 4].copy_from_slice(&self.remaining(s).to_le_bytes());
        }
    }
    /// The record's revision (1 or 2), or an error for any other.
    pub fn revision(b: &[u8]) -> Result<u32, String> {
        if b.len() != RECORD_SIZE || &b[..4] != b"XSP1" {
            return Err("Unknown expansion spell record revision; preserve save".into());
        }
        match u32::from_le_bytes(b[4..8].try_into().unwrap()) {
            r @ (1 | 2) => Ok(r),
            _ => Err("Unknown expansion spell record revision; preserve save".into()),
        }
    }
    pub(crate) fn decode_from(b: &[u8]) -> Result<Self, String> {
        let revision = Self::revision(b)?;
        let id = u64::from_le_bytes(b[8..16].try_into().unwrap());
        if id != identity() && !predecessors().contains(&id) {
            return Err("Unknown expansion spell record revision; preserve save".into());
        }
        if revision == 2 {
            if b[24..ENTRIES_AT].iter().any(|v| *v != 0)
                || b[ENTRIES_AT + SPELLS.len() * 2..CAST_AT]
                    .iter()
                    .any(|v| *v != 0)
            {
                return Err("Unknown expansion spell record revision; preserve save".into());
            }
            let learned = u64::from_le_bytes(b[16..24].try_into().unwrap()).into();
            if learned & !RECORDED != 0 {
                return Err("Unknown expansion spell knowledge".into());
            }
            let mut book = Self {
                learned,
                ..Self::default()
            };
            for (i, r) in book.recasts.iter_mut().take(SPELLS.len()).enumerate() {
                let at = ENTRIES_AT + i * 2;
                *r = u16::from_le_bytes(b[at..at + 2].try_into().unwrap());
            }
            book.validate()?;
            return Ok(book);
        }
        if b[20..ENTRIES_AT].iter().any(|v| *v != 0) {
            return Err("Unknown expansion spell record revision; preserve save".into());
        }
        let count = u32::from_le_bytes(b[16..20].try_into().unwrap()) as usize;
        if count > MAX_SPELLS {
            return Err("Expansion spell record exceeds its capacity".into());
        }
        let mut book = Self::default();
        let mut last = 0u16;
        for n in 0..MAX_SPELLS {
            let at = ENTRIES_AT + n * 4;
            let id = u16::from_le_bytes(b[at..at + 2].try_into().unwrap());
            let recast = u16::from_le_bytes(b[at + 2..at + 4].try_into().unwrap());
            if n >= count {
                if id != 0 || recast != 0 {
                    return Err("Expansion spell record has trailing entries".into());
                }
                continue;
            }
            let spell = Spell::decode(id)?;
            if !SPELLS.contains(&spell) || id <= last {
                return Err("Expansion spell record holds an unknown or unsorted spell".into());
            }
            last = id;
            book.learn(spell);
            book.set_recast(spell, recast);
        }
        book.validate()?;
        Ok(book)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// The testers' choice, not LandSandBoat's Red Mage 95.
    #[test]
    fn temper_is_a_red_mages_at_fifty_and_a_paladins_at_seventy_five() {
        for (job, level) in [(Job::RedMage, 50), (Job::Paladin, 75)] {
            let temper = Spell::Temper.definition();
            assert_eq!(temper.required_level(job), Some(level));
            assert!(temper.eligible(job, level) && !temper.eligible(job, level - 1));
        }
        assert_eq!(level(Spell::Temper, Job::WhiteMage), None);
    }
    #[test]
    fn the_table_matches_the_catalog_and_landsandboat_levels() {
        assert_eq!(rows().len(), 77);
        assert_eq!(Job::ROSTER[20], Job::Geomancer);
        assert_eq!(Job::ROSTER[21], Job::RuneFencer);
        assert_eq!(level(Spell::ShellV, Job::RuneFencer), Some(90));
        assert_eq!(level(Spell::ShellV, Job::WhiteMage), Some(76));
        assert_eq!(level(Spell::Fira, Job::Geomancer), Some(40));
        assert_eq!(level(Spell::StoneraII, Job::Geomancer), Some(70));
        assert_eq!(level(Spell::PoisongaII, Job::BlackMage), Some(64));
        assert_eq!(level(Spell::Crusade, Job::RuneFencer), Some(88));
        assert_eq!(level(Spell::Fira, Job::BlackMage), None);
        // Engine scale: Fira = Firaga x 240/120.
        let firaga = crate::elemental_area_magic::entry(Spell::Firaga).potency;
        assert_eq!(entry(Spell::Fira).potency, firaga * 2);
        assert_eq!(definition(Spell::Fira).casting_ticks, 90);
        assert_eq!(definition(Spell::ShellV).label, "Shell V");
        for s in SPELLS {
            assert!(s.expansion() && !s.additional() && !Spell::EXTENDED.contains(&s));
            assert_eq!(Spell::decode(s as u16).unwrap(), s);
            assert_eq!(definition(s).scroll.spell(), s);
            assert_eq!(s.definition().spell, s);
            assert!(s.index() >= 208);
        }
        assert_eq!(Spell::SHARED[..208], Spell::EXTENDED[..]);
    }
    #[test]
    fn the_record_is_keyed_by_id_and_refuses_corruption() {
        let mut book = Book::default();
        assert!(!book.used());
        assert!(book.learn(Spell::Watera));
        assert!(book.learn(Spell::ShellV));
        book.set_recast(Spell::Watera, 12);
        let mut b = [0u8; RECORD_SIZE];
        book.encode_into(&mut b, 1);
        assert_eq!(u16::from_le_bytes([b[32], b[33]]), 52);
        assert_eq!(u16::from_le_bytes([b[36], b[37]]), 838);
        assert_eq!(Book::decode_from(&b).unwrap(), book);
        let mut bad = b;
        bad[8] ^= 1;
        assert!(Book::decode_from(&bad).is_err());
        let mut bad = b;
        bad[32..34].copy_from_slice(&1u16.to_le_bytes()); // Cure is not an expansion spell
        assert!(Book::decode_from(&bad).is_err());
        let mut bad = b;
        bad[38..40].copy_from_slice(&u16::MAX.to_le_bytes());
        assert!(Book::decode_from(&bad).is_err());
        let mut bad = b;
        bad[16] = 1; // a trailing entry
        assert!(Book::decode_from(&bad).is_err());
    }
    #[test]
    fn revision_two_holds_every_spell_and_the_new_overlay() {
        let mut book = Book::default();
        for s in SPELLS {
            book.learn(s);
        }
        book.set_recast(Spell::RegenV, 7);
        let mut overlay = [[0u32; OVERLAY]; ACTORS];
        assert_eq!(revision_for(book, &overlay), 2, "39 spells > 32 entries");
        let mut b = [0u8; RECORD_SIZE];
        book.encode_into(&mut b, 2);
        assert_eq!(Book::revision(&b), Ok(2));
        assert_eq!(Book::decode_from(&b).unwrap(), book);
        let mut bad = b;
        bad[16 + 7] |= 0x80; // knowledge past the table
        assert!(Book::decode_from(&bad).is_err());
        let mut bad = b;
        bad[4] = 3;
        assert!(Book::revision(&bad).is_err());
        // A Protect V timer alone needs revision 2; Shell V does not.
        let mut few = Book::default();
        few.learn(Spell::ShellV);
        overlay[0][0] = duration(Spell::ShellV);
        assert_eq!(revision_for(few, &overlay), 1);
        overlay[3][4] = duration(Spell::ProtectV);
        assert_eq!(revision_for(few, &overlay), 2);
        // The revision 2 overlay slots never overlap and fit the record.
        let mut seen = std::collections::BTreeSet::new();
        for t in 0..ACTORS {
            for slot in 0..OVERLAY {
                if let Some(at) = overlay_v2_at(t, slot) {
                    assert!(seen.insert(at) && at + 3 <= EFFECTS_V2_END);
                }
            }
        }
        assert_eq!(seen.len(), (OVERLAY - 1) * ACTORS + 1);
        assert!(SPELLS.iter().all(|s| duration(*s) <= TIMER_V2_MAX));
    }
    #[test]
    fn the_level_76_99_tiers_scale_their_lower_tier_by_landsandboats_rise() {
        let scaled = |lower: u16, power: u32, from: u32| (u32::from(lower) * power / from) as u16;
        let campaign = |s| crate::campaign_magic::entry(s).potency;
        assert_eq!(
            entry(Spell::FireV).potency,
            scaled(campaign(Spell::FireIV), 785, 472)
        );
        assert_eq!(
            entry(Spell::CureVI).potency,
            scaled(campaign(Spell::CureV), 1010, 780)
        );
        assert_eq!(
            entry(Spell::CuragaV).potency,
            scaled(crate::party_magic::potency(Spell::CuragaIV), 600, 450)
        );
        assert_eq!(
            entry(Spell::CuraIII).potency,
            scaled(crate::party_magic::potency(Spell::Cura), 340, 65)
        );
        assert_eq!(entry(Spell::HolyII).potency, campaign(Spell::Holy) * 2);
        assert_eq!(
            entry(Spell::Firaja).potency,
            scaled(campaign(Spell::FiragaIII), 902, 589)
        );
        assert_eq!(
            entry(Spell::ProtectV).potency,
            scaled(
                crate::support_magic::entry(Spell::ProtectIV).potency,
                220,
                140
            )
        );
        assert_eq!(entry(Spell::RefreshII).potency, 6);
        assert_eq!(entry(Spell::RegenV).potency, 40);
        // Each tier is stronger than the one below it, and its family's.
        for (high, low) in [
            (Spell::BlizzardV, Spell::BlizzardIV),
            (Spell::AeroV, Spell::AeroIV),
            (Spell::StoneV, Spell::StoneIV),
            (Spell::ThunderV, Spell::ThunderIV),
            (Spell::WaterV, Spell::WaterIV),
            (Spell::Thundaja, Spell::ThundagaIII),
            (Spell::Waterja, Spell::WatergaIII),
        ] {
            assert!(entry(high).potency > campaign(low), "{high:?}");
            assert_eq!(
                definition(high).effect,
                campaign_def(low).effect,
                "{high:?}"
            );
        }
        assert!(Spell::Waterja.area_damage() && !friendly(Spell::FireV));
        assert!(friendly(Spell::CureVI) && !resolves_itself(Spell::CureVI));
        assert!(resolves_itself(Spell::ProtectV) && party_area(Spell::ProtectV));
        assert!(!party_area(Spell::RefreshII) && !self_only(Spell::RefreshII));
    }
    fn campaign_def(s: Spell) -> &'static Definition {
        crate::campaign_magic::definition(s)
    }
}
