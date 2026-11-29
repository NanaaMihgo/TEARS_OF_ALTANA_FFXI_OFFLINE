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
use crate::{
    campaign_magic::Entry,
    jobs::Job,
    spellbook::{Definition, Effect, Scroll, Spell, TimingSource},
};
use std::sync::OnceLock;

pub const SOURCE: &str = include_str!("../content/lsb/expansion-magic.tsv");
/// Append-only. The record is keyed by spell id, so the order is not saved.
pub const SPELLS: [Spell; 19] = [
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
];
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
}
pub fn kind(spell: Spell) -> Kind {
    match spell {
        Spell::ShellV => Kind::Shell,
        Spell::RegenIV => Kind::Regen,
        Spell::Crusade => Kind::Crusade,
        Spell::Baramnesia | Spell::Baramnesra => Kind::Bar,
        Spell::AspirII => Kind::Aspir,
        Spell::PoisongaII => Kind::Poison,
        _ => Kind::Ra,
    }
}
pub fn friendly(spell: Spell) -> bool {
    matches!(
        kind(spell),
        Kind::Shell | Kind::Regen | Kind::Crusade | Kind::Bar
    )
}
/// The overlay slot in `support_magic::Effects` that holds this spell's
/// timer (Shell V, Regen IV, Crusade, Baramnesia/Baramnesra).
pub fn overlay(spell: Spell) -> Option<usize> {
    match kind(spell) {
        Kind::Shell => Some(0),
        Kind::Regen => Some(1),
        Kind::Crusade => Some(2),
        Kind::Bar => Some(3),
        _ => None,
    }
}
/// Duration in ticks of an overlay effect.
pub fn duration(spell: Spell) -> u32 {
    match kind(spell) {
        Kind::Shell => 1800 * TICKS,
        Kind::Regen => 60 * TICKS,
        Kind::Crusade => 300 * TICKS,
        Kind::Bar => 480 * TICKS,
        _ => 0,
    }
}
/// Whether the spell reaches the caster's party (Shell V, Regen IV and
/// Baramnesra: LandSandBoat AOE 4 / party target) or only the caster.
pub fn party_area(spell: Spell) -> bool {
    matches!(spell, Spell::ShellV | Spell::RegenIV | Spell::Baramnesra)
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
fn parse() -> Result<Vec<Row>, String> {
    let mut lines = SOURCE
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
    if rows.len() != SPELLS.len() || rows.iter().zip(SPELLS).any(|(r, s)| r.spell != s) {
        return Err("Expansion magic rows differ from the catalog".into());
    }
    Ok(rows)
}
pub fn rows() -> &'static [Row] {
    static DATA: OnceLock<Vec<Row>> = OnceLock::new();
    DATA.get_or_init(|| parse().expect("bundled expansion magic table"))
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
        Kind::Aspir => Effect::AbsorbMp,
        Kind::Crusade | Kind::Bar | Kind::Poison => Effect::Enfeeble,
        Kind::Ra => match row(spell).element {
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
/// -ra spells; Poisonga II has no LandSandBoat vendor: 0).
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
        _ => 0,
    }
}
fn potency(spell: Spell) -> u16 {
    let r = row(spell);
    match kind(spell) {
        Kind::Shell => SHELL_V_POWER,
        Kind::Regen => REGEN_IV_POWER,
        Kind::Crusade => CRUSADE_PERCENT,
        Kind::Bar => 1,
        // Aspir II drains 5/3 of Aspir (LandSandBoat absorb_spell: 0.5 x skill
        // + 30 against 0.3 x skill + 20 below 300 skill).
        Kind::Aspir => crate::control_magic::entry(Spell::Aspir).potency * 5 / 3,
        // Poisonga's tier (LandSandBoat: power 1 for both, 120 s against 90 s).
        Kind::Poison => crate::control_magic::entry(Spell::Poisonga).potency,
        // The engine's same-element, same-tier -ga potency x LandSandBoat's
        // PC_POWER ratio (Fira 240 against Firaga 120 ...).
        Kind::Ra => {
            let ga = Spell::decode(r.ga).expect("-ga reference");
            let base = crate::elemental_area_magic::entry(ga).potency;
            (u32::from(base) * u32::from(r.power) / u32::from(r.ga_power.max(1))) as u16
        }
    }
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
                        recast_ticks: (r.recast_ms * TICKS / 1000) as u16,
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
    &[]
}

/// The saved record: magic `XSP1`, revision, table identity, learned spells
/// with their recasts (keyed by id, up to [`MAX_SPELLS`]), the in-flight
/// cast of an expansion spell, and the effect overlay timers of the party.
pub const RECORD_SIZE: usize = 320;
pub const MAX_SPELLS: usize = 32;
pub const ENTRIES_AT: usize = 32;
pub const CAST_AT: usize = ENTRIES_AT + MAX_SPELLS * 4;
pub const EFFECTS_AT: usize = CAST_AT + 16;
pub const OVERLAY: usize = 4;
pub const ACTORS: usize = 7;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Book {
    learned: u32,
    recasts: [u16; SPELLS.len()],
}
fn slot(spell: Spell) -> Option<usize> {
    SPELLS.iter().position(|s| *s == spell)
}
impl Book {
    pub fn used(self) -> bool {
        self != Self::default()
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
        SPELLS.into_iter().filter(move |s| self.knows(*s))
    }
    pub fn validate(self) -> Result<(), String> {
        if self.learned >> SPELLS.len() != 0 {
            return Err("Unknown expansion spell knowledge".into());
        }
        for (i, s) in SPELLS.iter().enumerate() {
            if self.recasts[i] > definition(*s).recast_ticks
                || self.recasts[i] != 0 && self.learned & (1 << i) == 0
            {
                return Err("Expansion spell recast exceeds its bound or is unlearned".into());
            }
        }
        Ok(())
    }
    /// Writes the header and the learned entries (sorted by id).
    pub(crate) fn encode_into(self, b: &mut [u8; RECORD_SIZE]) {
        b[..4].copy_from_slice(b"XSP1");
        b[4..8].copy_from_slice(&1u32.to_le_bytes());
        b[8..16].copy_from_slice(&identity().to_le_bytes());
        let mut learned: Vec<Spell> = self.learned().collect();
        learned.sort_unstable_by_key(|s| *s as u16);
        b[16..20].copy_from_slice(&(learned.len() as u32).to_le_bytes());
        for (n, s) in learned.into_iter().enumerate() {
            let at = ENTRIES_AT + n * 4;
            b[at..at + 2].copy_from_slice(&(s as u16).to_le_bytes());
            b[at + 2..at + 4].copy_from_slice(&self.remaining(s).to_le_bytes());
        }
    }
    pub(crate) fn decode_from(b: &[u8]) -> Result<Self, String> {
        if b.len() != RECORD_SIZE
            || &b[..4] != b"XSP1"
            || b[4..8] != 1u32.to_le_bytes()
            || {
                let id = u64::from_le_bytes(b[8..16].try_into().unwrap());
                id != identity() && !predecessors().contains(&id)
            }
            || b[20..ENTRIES_AT].iter().any(|v| *v != 0)
        {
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
            if !spell.expansion() || id <= last {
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
    #[test]
    fn the_table_matches_the_catalog_and_landsandboat_levels() {
        assert_eq!(rows().len(), 19);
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
        book.encode_into(&mut b);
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
}
