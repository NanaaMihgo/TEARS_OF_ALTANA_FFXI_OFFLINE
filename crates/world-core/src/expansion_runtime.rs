//! re796: the Geomancer's and Rune Fencer's runtime (post-75 phase 3, second
//! slice): the request intent, the two jobs' abilities and the session state
//! of auras, the luopan, runes and the timed effects.
//!
//! The state is **session-only**, as re788's Wild Flourish Chainbound: auras,
//! the luopan, runes, wards and recasts are not written to a save and a
//! restored session starts without them (a load, like retail's zoning, sends
//! the luopan away). No save version changes.
use crate::geomancy::{self, Kind};
use crate::jobs::{Career, Job};
use crate::rune_fencer::Rune;
use glam::Vec3;

const SECOND: u64 = geomancy::TICKS_PER_SECOND;

/// The Geomancer's and Rune Fencer's job abilities (LandSandBoat
/// `sql/abilities.sql` levels and recasts; the runes are [`Rune`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Ability {
    Bolster,
    FullCircle,
    LastingEmanation,
    EclipticAttrition,
    LifeCycle,
    BlazeOfGlory,
    Dematerialize,
    TheurgicFocus,
    ConcentricPulse,
    MendingHalation,
    RadialArcana,
    Entrust,
    WidenedCompass,
    ElementalSforzo,
    Vallation,
    Swordplay,
    Swipe,
    Lunge,
    Pflug,
    Valiance,
    Embolden,
    VivaciousPulse,
    Gambit,
    Battuta,
    Rayke,
    Liement,
    OneForAll,
    OdyllicSubterfuge,
}

/// One ability row: owned name, LandSandBoat id (the owned client ability
/// id), job, level and recast in seconds.
pub struct Row {
    pub ability: Ability,
    pub name: &'static str,
    pub client: u16,
    pub job: Job,
    pub level: u8,
    pub recast: u32,
    /// Usable as a support job (the luopan and the special abilities are a
    /// main job's).
    pub support: bool,
}

const fn row(
    ability: Ability,
    name: &'static str,
    client: u16,
    job: Job,
    level: u8,
    recast: u32,
    support: bool,
) -> Row {
    Row {
        ability,
        name,
        client,
        job,
        level,
        recast,
        support,
    }
}

use Ability as A;
const G: Job = Job::Geomancer;
const R: Job = Job::RuneFencer;
pub const ROWS: [Row; 28] = [
    row(A::Bolster, "Bolster", 343, G, 1, 3600, false),
    row(A::FullCircle, "Full Circle", 345, G, 5, 10, false),
    row(
        A::LastingEmanation,
        "Lasting Emanation",
        346,
        G,
        25,
        300,
        false,
    ),
    row(
        A::EclipticAttrition,
        "Ecliptic Attrition",
        347,
        G,
        25,
        300,
        false,
    ),
    row(A::LifeCycle, "Life Cycle", 349, G, 50, 600, false),
    row(A::BlazeOfGlory, "Blaze of Glory", 350, G, 60, 600, false),
    row(A::Dematerialize, "Dematerialize", 351, G, 70, 600, false),
    row(A::TheurgicFocus, "Theurgic Focus", 352, G, 80, 300, false),
    row(
        A::ConcentricPulse,
        "Concentric Pulse",
        353,
        G,
        90,
        300,
        false,
    ),
    row(
        A::MendingHalation,
        "Mending Halation",
        354,
        G,
        75,
        300,
        false,
    ),
    row(A::RadialArcana, "Radial Arcana", 355, G, 75, 300, false),
    row(A::Entrust, "Entrust", 386, G, 75, 600, false),
    row(
        A::WidenedCompass,
        "Widened Compass",
        377,
        G,
        96,
        3600,
        false,
    ),
    row(
        A::ElementalSforzo,
        "Elemental Sforzo",
        356,
        R,
        1,
        3600,
        false,
    ),
    row(A::Vallation, "Vallation", 366, R, 10, 180, true),
    row(A::Swordplay, "Swordplay", 367, R, 20, 300, true),
    row(A::Swipe, "Swipe", 344, R, 25, 90, true),
    row(A::Lunge, "Lunge", 368, R, 25, 180, false),
    row(A::Pflug, "Pflug", 369, R, 40, 180, true),
    row(A::Valiance, "Valiance", 371, R, 50, 300, false),
    row(A::Embolden, "Embolden", 370, R, 60, 600, false),
    row(A::VivaciousPulse, "Vivacious Pulse", 383, R, 65, 60, false),
    row(A::Gambit, "Gambit", 372, R, 70, 300, false),
    row(A::Battuta, "Battuta", 376, R, 75, 300, false),
    row(A::Rayke, "Rayke", 375, R, 75, 300, false),
    row(A::Liement, "Liement", 373, R, 85, 180, false),
    row(A::OneForAll, "One for All", 374, R, 95, 300, false),
    row(
        A::OdyllicSubterfuge,
        "Odyllic Subterfuge",
        378,
        R,
        96,
        3600,
        false,
    ),
];

impl Ability {
    pub fn row(self) -> &'static Row {
        &ROWS[self as usize]
    }
    pub fn label(self) -> &'static str {
        self.row().name
    }
    pub fn code(self) -> u8 {
        self as u8
    }
    pub fn decode(code: u8) -> Option<Self> {
        ROWS.get(usize::from(code)).map(|r| r.ability)
    }
    /// The abilities that need a placed luopan.
    pub fn needs_luopan(self) -> bool {
        matches!(
            self,
            A::FullCircle
                | A::LastingEmanation
                | A::EclipticAttrition
                | A::LifeCycle
                | A::Dematerialize
                | A::ConcentricPulse
                | A::MendingHalation
                | A::RadialArcana
        )
    }
    /// The effusions and Odyllic Subterfuge act on the engaged target.
    pub fn on_target(self) -> bool {
        matches!(
            self,
            A::Swipe | A::Lunge | A::Gambit | A::Rayke | A::OdyllicSubterfuge
        )
    }
    /// The abilities that spend or read the held runes.
    pub fn needs_runes(self) -> bool {
        matches!(
            self,
            A::Vallation
                | A::Valiance
                | A::Pflug
                | A::Battuta
                | A::Liement
                | A::Swipe
                | A::Lunge
                | A::Gambit
                | A::Rayke
        )
    }
    /// The wards and effusions: LandSandBoat's action type 15 (a per-race
    /// body bank the presentation pipeline does not carry).
    pub fn ward_or_effusion(self) -> bool {
        matches!(
            self,
            A::Vallation
                | A::Valiance
                | A::Pflug
                | A::Battuta
                | A::Liement
                | A::Swipe
                | A::Lunge
                | A::Gambit
                | A::Rayke
        )
    }
    /// The recast slot: Swipe and Lunge share one (retail and LandSandBoat).
    fn slot(self) -> usize {
        match self {
            A::Lunge => A::Swipe as usize,
            other => other as usize,
        }
    }
}

/// re796: a Geomancer or Rune Fencer request (one command on the request
/// extension page; three payload bytes).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Intent {
    /// Cast the Geomancy spell at this table index.
    Cast(u8),
    Ability(Ability),
    Rune(Rune),
    /// Rune Fencer's Foil.
    Foil,
}
impl Intent {
    pub fn encode(self) -> [u8; 3] {
        match self {
            Self::Cast(i) => [1, i, 0],
            Self::Ability(a) => [2, a.code(), 0],
            Self::Rune(r) => [3, r.code(), 0],
            Self::Foil => [4, 0, 0],
        }
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() != 3 || b[2] != 0 {
            return Err("Invalid expansion job intent".into());
        }
        let out = match b[0] {
            1 if geomancy::spell(b[1]).is_some() => Self::Cast(b[1]),
            2 => Self::Ability(Ability::decode(b[1]).ok_or("Unknown expansion ability")?),
            3 => Self::Rune(Rune::decode(b[1]).ok_or("Unknown rune")?),
            4 if b[1] == 0 => Self::Foil,
            _ => return Err("Unknown expansion job intent".into()),
        };
        Ok(out)
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Cast(i) => geomancy::spell(i).map_or("Geomancy", |s| s.name),
            Self::Ability(a) => a.label(),
            Self::Rune(r) => r.label(),
            Self::Foil => "Foil",
        }
    }
}

/// The level at which a career uses `job`'s abilities: the main job's level,
/// else the support job's effective level.
pub fn job_level(career: Career, job: Job) -> Option<(u8, bool)> {
    let rules = crate::job_content::rules_for(career).ok()?;
    if career.main() == Some(job) {
        return career.progress(job, rules).ok().map(|p| (p.level, true));
    }
    match career.support_level_for_selected(rules) {
        Ok(Some((j, level))) if j == job => Some((level, false)),
        _ => None,
    }
}

/// Why `ability` is not available to this career at all (level, job).
pub fn ability_blocker(career: Career, ability: Ability) -> Option<&'static str> {
    let row = ability.row();
    match job_level(career, row.job) {
        None => Some("Wrong job for this ability"),
        Some((_, false)) if !row.support => Some("Main job only"),
        Some((level, _)) if level < row.level => Some("Level too low"),
        _ => None,
    }
}

/// An active aura: the Geomancy spell (table index) and its potency.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Aura {
    pub spell: u8,
    pub potency_tenths: u16,
    /// The tick it ends (Indi-); a luopan's aura lives with the luopan.
    pub until: u64,
}
impl Aura {
    pub fn spell(self) -> &'static geomancy::Spell {
        geomancy::spell(self.spell).expect("validated aura")
    }
}

/// The placed luopan.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Luopan {
    pub aura: Aura,
    pub hp: u16,
    pub max_hp: u16,
    pub level: u8,
    pub position: Vec3,
    /// HP lost per pulse (LandSandBoat's REGEN_DOWN).
    pub drain: u16,
    pub ecliptic: bool,
    pub lasting: bool,
    pub dematerialized_until: u64,
    /// The Geo- spell's MP cost (Full Circle returns part of it).
    pub mp_cost: u16,
    /// Cast under Bolster: its aura doubles while Bolster lasts.
    pub bolstered: bool,
    /// The scene it was placed in (a luopan stays in its area).
    pub scene: u64,
}
impl Luopan {
    pub fn model(&self) -> u16 {
        self.aura.spell().look
    }
}

/// A held rune.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HeldRune {
    pub rune: Rune,
    pub power: u8,
    pub until: u64,
}

/// A pending Geomancy or Foil cast.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Casting {
    pub intent: Intent,
    pub ready_at: u64,
    /// The engaged target when the cast began (a Geo- debuff's luopan lands
    /// on it).
    pub target: Option<u32>,
    pub mp: u16,
}

/// The timed effects the two jobs place on the player.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Timer {
    Bolster,
    BlazeOfGlory,
    TheurgicFocus,
    WidenedCompass,
    Entrust,
    Swordplay,
    Vallation,
    Valiance,
    Pflug,
    Battuta,
    Liement,
    Embolden,
    OneForAll,
    ElementalSforzo,
    Foil,
}
pub const TIMERS: usize = 15;
impl Timer {
    pub const ALL: [Self; TIMERS] = [
        Self::Bolster,
        Self::BlazeOfGlory,
        Self::TheurgicFocus,
        Self::WidenedCompass,
        Self::Entrust,
        Self::Swordplay,
        Self::Vallation,
        Self::Valiance,
        Self::Pflug,
        Self::Battuta,
        Self::Liement,
        Self::Embolden,
        Self::OneForAll,
        Self::ElementalSforzo,
        Self::Foil,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Bolster => "Bolster",
            Self::BlazeOfGlory => "Blaze of Glory",
            Self::TheurgicFocus => "Theurgic Focus",
            Self::WidenedCompass => "Widened Compass",
            Self::Entrust => "Entrust",
            Self::Swordplay => "Swordplay",
            Self::Vallation => "Vallation",
            Self::Valiance => "Valiance",
            Self::Pflug => "Pflug",
            Self::Battuta => "Battuta",
            Self::Liement => "Liement",
            Self::Embolden => "Embolden",
            Self::OneForAll => "One for All",
            Self::ElementalSforzo => "Elemental Sforzo",
            Self::Foil => "Foil",
        }
    }
    /// LandSandBoat's durations in seconds.
    pub fn seconds(self) -> u64 {
        match self {
            Self::Bolster => 240,
            Self::BlazeOfGlory
            | Self::TheurgicFocus
            | Self::WidenedCompass
            | Self::Entrust
            | Self::Embolden => 60,
            Self::Swordplay | Self::Vallation | Self::Pflug => 120,
            Self::Valiance => 180,
            Self::Battuta => 90,
            Self::Liement => 10,
            Self::OneForAll | Self::ElementalSforzo | Self::Foil => 30,
        }
    }
}

/// A debuff an effusion left on an enemy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mark {
    pub enemy: u32,
    /// Gambit: the elements (bit per [`geomancy::Element`]) and their count.
    pub gambit: [u8; 8],
    pub gambit_until: u64,
    pub rayke: [u8; 8],
    pub rayke_until: u64,
    pub odyllic_until: u64,
}

/// What the battle log reports (`battle::Kind::Expansion`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// A Geomancy or Foil cast began.
    Casting(Intent),
    /// An Indi- aura took hold (on the caster or, entrusted, an ally).
    Indi {
        spell: u8,
        entrusted: bool,
    },
    /// A luopan was placed.
    Luopan {
        spell: u8,
        hp: u16,
    },
    /// The luopan vanished (HP spent, dismissed or knocked out).
    LuopanGone,
    /// An aura's pulse: HP or MP restored, or poison damage dealt.
    Pulse {
        spell: u8,
        amount: u16,
    },
    Ability(Ability),
    Rune(Rune),
    /// An effusion struck the target.
    Effusion {
        ability: Ability,
        damage: u16,
    },
    /// HP or MP restored by an ability.
    Restored {
        ability: Ability,
        hp: u16,
        mp: u16,
    },
    Foil,
    /// A timed effect wore off.
    Wore(Timer),
}
impl Event {
    pub fn line(self) -> String {
        let name = |i: u8| geomancy::spell(i).map_or("Geomancy", |s| s.name);
        match self {
            Self::Casting(intent) => format!("You start casting {}.", intent.label()),
            Self::Indi { spell, entrusted } => {
                if entrusted {
                    format!("{} takes hold on your ally.", name(spell))
                } else {
                    format!("{} surrounds you.", name(spell))
                }
            }
            Self::Luopan { spell, hp } => format!("You place a luopan ({}, {hp} HP).", name(spell)),
            Self::LuopanGone => "The luopan vanishes.".into(),
            Self::Pulse { spell, amount } => format!("{}: {amount}.", name(spell)),
            Self::Ability(a) => format!("You use {}.", a.label()),
            Self::Rune(r) => format!("You use {}.", r.label()),
            Self::Effusion { ability, damage } => {
                format!(
                    "You use {}. The target takes {damage} points of damage.",
                    ability.label()
                )
            }
            Self::Restored { ability, hp, mp } => match (hp, mp) {
                (0, mp) => format!("You use {}. {mp} MP restored.", ability.label()),
                (hp, 0) => format!("You use {}. {hp} HP restored.", ability.label()),
                (hp, mp) => format!("You use {}. {hp} HP and {mp} MP restored.", ability.label()),
            },
            Self::Foil => "You cast Foil.".into(),
            Self::Wore(t) => format!("{} wears off.", t.label()),
        }
    }
}

/// The session state of both jobs.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Runtime {
    pub indi: Option<Aura>,
    /// Entrust's aura on a party member (its code), centred on that member.
    pub entrusted: Option<(u8, Aura)>,
    pub luopan: Option<Luopan>,
    pub casting: Option<Casting>,
    /// The tick each Geomancy spell is ready again (table order).
    pub spell_ready: Vec<u64>,
    pub ability_ready: [u64; ROWS.len()],
    pub rune_ready: u64,
    pub foil_ready: u64,
    pub timers: [u64; TIMERS],
    pub runes: Vec<HeldRune>,
    /// The runes a ward was used with (Vallation, Valiance, Pflug, Battuta,
    /// Liement read the runes held at use).
    pub ward_runes: Vec<Rune>,
    pub ward_support: bool,
    pub swordplay: u16,
    pub one_for_all: u16,
    pub foil: u16,
    pub marks: Vec<Mark>,
    pub next_pulse: u64,
    /// One for All's shield spent by magic damage since the last tick
    /// (damage hooks read the state immutably; the tick settles it).
    pub shield_spent: Meter,
    /// Liement's absorbed damage since the last tick (healed by the tick).
    pub absorbed: Meter,
    /// re801: the party members (bit = member code) a Valiance or Liement
    /// reached at use (within 10 m, LandSandBoat's party area).
    pub ward_party: u8,
    /// re801: Liement's absorbed damage per member since the last tick.
    pub member_absorbed: [Meter; 6],
}

/// A counter the immutable damage hooks add to and the tick drains. The
/// authority is single-threaded; the atomic only keeps `State` shareable.
#[derive(Debug, Default)]
pub struct Meter(std::sync::atomic::AtomicU32);
impl Meter {
    pub fn add(&self, n: u32) {
        let v = self.get().saturating_add(n);
        self.0.store(v, std::sync::atomic::Ordering::Relaxed);
    }
    pub fn get(&self) -> u32 {
        self.0.load(std::sync::atomic::Ordering::Relaxed)
    }
    pub fn take(&mut self) -> u32 {
        std::mem::take(self.0.get_mut())
    }
}
impl Clone for Meter {
    fn clone(&self) -> Self {
        Self(std::sync::atomic::AtomicU32::new(self.get()))
    }
}
impl PartialEq for Meter {
    fn eq(&self, other: &Self) -> bool {
        self.get() == other.get()
    }
}

impl Runtime {
    pub fn active(&self, t: Timer, now: u64) -> bool {
        self.timers[t as usize] > now
    }
    pub fn remaining(&self, t: Timer, now: u64) -> u64 {
        self.timers[t as usize].saturating_sub(now)
    }
    pub fn start(&mut self, t: Timer, now: u64) {
        self.timers[t as usize] = now + t.seconds() * SECOND;
    }
    pub fn end(&mut self, t: Timer) {
        self.timers[t as usize] = 0;
    }
    pub fn ability_recast(&self, a: Ability, now: u64) -> u64 {
        self.ability_ready[a.slot()].saturating_sub(now)
    }
    /// The session's ability wait: `extra` ticks off every ability not ready
    /// yet, but the one-hour ones.
    pub fn hasten(&mut self, extra: u32, now: u64) {
        for (at, row) in self.ability_ready.iter_mut().zip(&ROWS) {
            if *at > now + 1 && row.recast < 3600 {
                *at = at.saturating_sub(u64::from(extra)).max(now + 1);
            }
        }
    }
    /// A merit's cut of a recast that has just begun.
    pub(crate) fn rest_special(&mut self, less: u32, now: u64) {
        for a in [Ability::Bolster, Ability::ElementalSforzo] {
            let at = &mut self.ability_ready[a.slot()];
            let left = u32::try_from(at.saturating_sub(now)).unwrap_or(u32::MAX);
            let mut rest = left;
            crate::ability_wait::rest(&mut rest, a.row().recast * SECOND as u32, less);
            *at -= u64::from(left - rest);
        }
    }
    pub(crate) fn shorten(&mut self, a: Ability, less: u32, now: u64) {
        let full = now + u64::from(a.row().recast) * SECOND;
        let at = &mut self.ability_ready[a.slot()];
        if less > 0 && *at + 2 >= full {
            *at = at.saturating_sub(less.into()).max(now + 1);
        }
    }
    /// Worn haste and Fast Cast (`crate::ability_wait::tick_spells`).
    pub(crate) fn hasten_spells(&mut self, extra: u32, now: u64) {
        for at in &mut self.spell_ready {
            if *at > now + 1 {
                *at = at.saturating_sub(u64::from(extra)).max(now + 1);
            }
        }
    }
    pub fn spend_ability(&mut self, a: Ability, now: u64) {
        self.ability_ready[a.slot()] = now + u64::from(a.row().recast) * SECOND;
    }
    pub fn spell_recast(&self, index: u8, now: u64) -> u64 {
        self.spell_ready
            .get(usize::from(index))
            .map_or(0, |t| t.saturating_sub(now))
    }
    pub fn spend_spell(&mut self, index: u8, now: u64) {
        let spell = geomancy::spell(index).expect("validated spell");
        if self.spell_ready.len() < geomancy::spells().len() {
            self.spell_ready.resize(geomancy::spells().len(), 0);
        }
        self.spell_ready[usize::from(index)] = now + spell.recast_ticks();
    }
    /// The runes held now, oldest first.
    pub fn runes(&self, now: u64) -> Vec<HeldRune> {
        self.runes
            .iter()
            .copied()
            .filter(|r| r.until > now)
            .collect()
    }
    /// Add a rune; past `max` the one with the least time left goes.
    pub fn add_rune(&mut self, rune: Rune, power: u8, max: usize, now: u64) {
        self.runes.retain(|r| r.until > now);
        while self.runes.len() >= max.max(1) {
            let i = self
                .runes
                .iter()
                .enumerate()
                .min_by_key(|(_, r)| r.until)
                .map(|(i, _)| i)
                .unwrap_or(0);
            self.runes.remove(i);
        }
        self.runes.push(HeldRune {
            rune,
            power,
            until: now + crate::rune_fencer::RUNE_TICKS,
        });
    }
    /// Spend the newest rune (Swipe; Lunge spends them one by one).
    pub fn take_newest_rune(&mut self, now: u64) -> Option<HeldRune> {
        self.runes.retain(|r| r.until > now);
        let i = self
            .runes
            .iter()
            .enumerate()
            .max_by_key(|(_, r)| r.until)
            .map(|(i, _)| i)?;
        Some(self.runes.remove(i))
    }
    pub fn clear_runes(&mut self) {
        self.runes.clear();
    }
    pub fn mark(&mut self, enemy: u32) -> &mut Mark {
        if let Some(i) = self.marks.iter().position(|m| m.enemy == enemy) {
            return &mut self.marks[i];
        }
        self.marks.push(Mark {
            enemy,
            gambit: [0; 8],
            gambit_until: 0,
            rayke: [0; 8],
            rayke_until: 0,
            odyllic_until: 0,
        });
        self.marks.last_mut().unwrap()
    }
    pub fn mark_of(&self, enemy: u32) -> Option<&Mark> {
        self.marks.iter().find(|m| m.enemy == enemy)
    }
    /// The aura radius now (Widened Compass).
    pub fn radius(&self, now: u64) -> f32 {
        if self.active(Timer::WidenedCompass, now) {
            geomancy::WIDENED_RADIUS
        } else {
            geomancy::AURA_RADIUS
        }
    }
    /// Expire what has ended; returns the timers that wore off.
    pub fn expire(&mut self, now: u64) -> Vec<Timer> {
        let mut out = Vec::new();
        for t in Timer::ALL {
            let at = self.timers[t as usize];
            if at != 0 && at <= now {
                self.timers[t as usize] = 0;
                out.push(t);
            }
        }
        if !self.active(Timer::OneForAll, now) {
            self.one_for_all = 0;
        }
        if !self.active(Timer::Swordplay, now) {
            self.swordplay = 0;
        }
        if !self.active(Timer::Foil, now) {
            self.foil = 0;
        }
        if self.indi.is_some_and(|a| a.until <= now) {
            self.indi = None;
        }
        if self.entrusted.is_some_and(|(_, a)| a.until <= now) {
            self.entrusted = None;
        }
        self.runes.retain(|r| r.until > now);
        self.marks
            .retain(|m| m.gambit_until > now || m.rayke_until > now || m.odyllic_until > now);
        out
    }
}

/// A Geomancy spell's potency for this caster now: the skill rule over the
/// combined Geomancy + Handbell skill (re801: trained skills and gear,
/// `expansion_gear`), plus "Geomancy +N" times LandSandBoat's per-effect
/// multiplier, Bolster doubling it, Blaze of Glory raising a Geo- spell by half.
pub fn potency(
    spell: &geomancy::Spell,
    combined_skill: u16,
    geomancy_bonus: u16,
    bolster: bool,
    blaze: bool,
) -> u16 {
    let base = spell
        .potency_tenths(combined_skill)
        .saturating_add(geomancy_bonus.saturating_mul(spell.effect.bonus_multiplier_tenths()));
    if bolster {
        base.saturating_mul(2)
    } else if blaze && spell.kind == Kind::Geo {
        base.saturating_add(base / 2)
    } else {
        base
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn intents_round_trip_and_refuse_unknown_bytes() {
        for intent in [
            Intent::Cast(0),
            Intent::Cast(59),
            Intent::Ability(Ability::Bolster),
            Intent::Ability(Ability::OdyllicSubterfuge),
            Intent::Rune(Rune::Tenebrae),
            Intent::Foil,
        ] {
            assert_eq!(Intent::decode(&intent.encode()), Ok(intent));
        }
        assert!(Intent::decode(&[1, 60, 0]).is_err());
        assert!(Intent::decode(&[2, 28, 0]).is_err());
        assert!(Intent::decode(&[3, 8, 0]).is_err());
        assert!(Intent::decode(&[4, 1, 0]).is_err());
        assert!(Intent::decode(&[5, 0, 0]).is_err());
        assert!(Intent::decode(&[1, 0, 1]).is_err());
        for (i, r) in ROWS.iter().enumerate() {
            assert_eq!(r.ability as usize, i);
        }
    }

    #[test]
    fn runes_hold_the_level_limit_and_the_oldest_goes() {
        let mut rt = Runtime::default();
        rt.add_rune(Rune::Ignis, 54, 3, 0);
        rt.add_rune(Rune::Gelus, 54, 3, 60);
        rt.add_rune(Rune::Lux, 54, 3, 120);
        rt.add_rune(Rune::Unda, 54, 3, 180);
        let held: Vec<_> = rt.runes(200).iter().map(|r| r.rune).collect();
        assert_eq!(held, [Rune::Gelus, Rune::Lux, Rune::Unda]);
        assert_eq!(rt.take_newest_rune(200).map(|r| r.rune), Some(Rune::Unda));
        rt.add_rune(Rune::Tenebrae, 20, 1, 300);
        assert_eq!(rt.runes(300).len(), 1);
        assert!(rt.runes(300 + crate::rune_fencer::RUNE_TICKS).is_empty());
        // Swipe and Lunge share a recast.
        rt.spend_ability(Ability::Swipe, 0);
        assert_eq!(rt.ability_recast(Ability::Lunge, 0), 90 * SECOND);
        rt.start(Timer::Liement, 0);
        assert!(rt.active(Timer::Liement, 599));
        assert_eq!(rt.expire(600), [Timer::Liement]);
    }
}
