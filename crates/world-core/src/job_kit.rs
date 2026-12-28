//! Abilities and effects up to level 75 that no job's own saved record has
//! room for, and the experience chains: one record per character, kept
//! beside the save (`world_host::job_kit`, the `.kit` sidecar) like the level
//! 76-99 abilities' (`crate::post75_abilities`). A save without it loads with
//! nothing on recast, no effect up and no chain running.
//!
//! The numbers are LandSandBoat's (`content/lsb/abilities.tsv` and its
//! scripts, GPL-3.0-or-later, read as a behaviour reference).
//!
//! An ability's and an effect's code is frozen: never reorder or reuse one.
//! A build that meets a code it does not know refuses the sidecar and loads
//! the save without it.
use crate::exp_chain::Chain;
use crate::jobs::Job;
use std::collections::BTreeMap;

/// Ticks a second of every clock here.
pub const TICKS: u32 = 60;

macro_rules! codes {
    ($(#[$doc:meta])* $name:ident { $($(#[$note:meta])* $case:ident = $code:literal,)+ }) => {
        $(#[$doc])*
        #[repr(u8)]
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub enum $name { $($(#[$note])* $case = $code,)+ }
        impl $name {
            pub const ALL: &'static [Self] = &[$(Self::$case,)+];
            pub fn code(self) -> u8 {
                self as u8
            }
            pub fn decode(code: u8) -> Option<Self> {
                Self::ALL.iter().copied().find(|a| a.code() == code)
            }
        }
    };
}

codes! {
    /// An ability whose recast is kept here.
    Ability {
        HasteSamba = 0,
        HealingWaltz = 1,
        SpectralJig = 2,
        StutterStep = 3,
        AnimatedFlourish = 4,
        ReverseFlourish = 5,
        BuildingFlourish = 6,
        Contradance = 7,
        NoFootRise = 8,
        SaberDance = 9,
        FanDance = 10,
        ChocoboJigII = 11,
        AddendumWhite = 12,
        AddendumBlack = 13,
        Celerity = 14,
        Alacrity = 15,
        Accession = 16,
        Manifestation = 17,
        Altruism = 18,
        Focalization = 19,
        Tranquility = 20,
        Equanimity = 21,
        Sublimation = 22,
        Enlightenment = 23,
        ConsumeMana = 24,
        KonzenIttai = 25,
        SpiritBond = 26,
        Majesty = 27,
        Apogee = 28,
        BestialLoyalty = 29,
        Maintenance = 30,
        DeusExAutomata = 31,
        // Level 76 to 99, and Blue Magic's Convergence.
        Restraint = 32,
        ManaWall = 33,
        DoubleShot = 34,
        Presto = 35,
        Impetus = 36,
        Saboteur = 37,
        Hagakure = 38,
        TripleShot = 39,
        Perpetuance = 40,
        Convergence = 41,
    }
}
codes! {
    /// An effect on the player or a companion.
    Effect {
        HasteSamba = 0,
        BuildingFlourish = 1,
        Contradance = 2,
        SaberDance = 3,
        FanDance = 4,
        AddendumWhite = 5,
        AddendumBlack = 6,
        Celerity = 7,
        Alacrity = 8,
        Accession = 9,
        Manifestation = 10,
        Altruism = 11,
        Focalization = 12,
        Tranquility = 13,
        Equanimity = 14,
        /// Charging: the power is the MP stored so far.
        Sublimation = 15,
        /// Complete: the power is the MP it gives back.
        SublimationComplete = 16,
        Enlightenment = 17,
        ConsumeMana = 18,
        SpiritBond = 19,
        Majesty = 20,
        Apogee = 21,
        /// The spells of `authority::kit_spells`.
        Firestorm = 22,
        Hailstorm = 23,
        Windstorm = 24,
        Sandstorm = 25,
        Thunderstorm = 26,
        Rainstorm = 27,
        Aurorastorm = 28,
        Voidstorm = 29,
        Klimaform = 30,
        Flurry = 31,
        HasteII = 32,
        Temper = 33,
        Enlight = 34,
        Endark = 35,
        /// Boost and Gain: one attribute up.
        StrBoost = 36,
        DexBoost = 37,
        VitBoost = 38,
        AgiBoost = 39,
        IntBoost = 40,
        MndBoost = 41,
        ChrBoost = 42,
        /// The power is the bonus so far in hundredths of a percent.
        Restraint = 43,
        /// The power is the damage whose MP is still to pay.
        ManaWall = 44,
        DoubleShot = 45,
        Presto = 46,
        /// The power is the hits landed in a row.
        Impetus = 47,
        Saboteur = 48,
        Hagakure = 49,
        TripleShot = 50,
        Perpetuance = 51,
        Convergence = 52,
    }
}
codes! {
    /// An effect on a monster.
    Mark {
        /// Stutter Step's daze; the power is its level.
        Weakened = 0,
        /// Distract: evasion down.
        Distracted = 1,
        /// Frazzle: magic evasion down.
        Frazzled = 2,
        /// Addle: magic accuracy down.
        Addled = 3,
        /// Break: turned to stone.
        Petrified = 4,
        /// An enfeebling spell under Saboteur (the power is the spell): it
        /// stands still while the mark lasts.
        Sabotaged = 5,
        /// An enhancing spell under Perpetuance, alike; its key is
        /// `perpetuated`.
        Perpetuated = 6,
    }
}

/// One ability's numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Definition {
    pub label: &'static str,
    /// LandSandBoat's (and the client's) ability id.
    pub id: u16,
    pub job: Job,
    pub level: u8,
    /// Recast in seconds.
    pub recast: u16,
    /// TP it takes, of 1000 a full weapon skill.
    pub tp: u16,
    /// The merit that teaches it (`content/lsb/merits.tsv`).
    pub merit: Option<&'static str>,
}

impl Ability {
    pub fn definition(self) -> Definition {
        use Job::{
            Beastmaster, BlackMage, BlueMage, Corsair, Dancer, DarkKnight, Dragoon, Monk, Paladin,
            Puppetmaster, Ranger, RedMage, Samurai, Scholar, Summoner, Warrior,
        };
        let (label, id, job, level, recast, tp, merit) = match self {
            Self::HasteSamba => ("Haste Samba", 189, Dancer, 45, 60, 350, None),
            Self::HealingWaltz => ("Healing Waltz", 194, Dancer, 35, 8, 200, None),
            Self::SpectralJig => ("Spectral Jig", 196, Dancer, 25, 30, 0, None),
            Self::StutterStep => ("Stutter Step", 203, Dancer, 40, 5, 100, None),
            Self::AnimatedFlourish => ("Animated Flourish", 204, Dancer, 20, 30, 0, None),
            Self::ReverseFlourish => ("Reverse Flourish", 206, Dancer, 40, 30, 0, None),
            Self::BuildingFlourish => ("Building Flourish", 208, Dancer, 50, 10, 0, None),
            Self::Contradance => ("Contradance", 384, Dancer, 50, 300, 0, None),
            Self::NoFootRise => (
                "No Foot Rise",
                239,
                Dancer,
                75,
                180,
                0,
                Some("no_foot_rise"),
            ),
            Self::SaberDance => ("Saber Dance", 237, Dancer, 75, 180, 0, Some("saber_dance")),
            Self::FanDance => ("Fan Dance", 238, Dancer, 75, 180, 0, Some("fan_dance")),
            Self::ChocoboJigII => ("Chocobo Jig II", 381, Dancer, 70, 60, 0, None),
            // A stratagem's wait is the charge it takes (`Ability::stratagem`).
            Self::AddendumWhite => ("Addendum: White", 234, Scholar, 10, 1, 0, None),
            Self::AddendumBlack => ("Addendum: Black", 235, Scholar, 30, 1, 0, None),
            Self::Celerity => ("Celerity", 216, Scholar, 25, 1, 0, None),
            Self::Alacrity => ("Alacrity", 220, Scholar, 25, 1, 0, None),
            Self::Accession => ("Accession", 218, Scholar, 40, 1, 0, None),
            Self::Manifestation => ("Manifestation", 222, Scholar, 40, 1, 0, None),
            Self::Altruism => ("Altruism", 240, Scholar, 75, 1, 0, Some("altruism")),
            Self::Focalization => ("Focalization", 241, Scholar, 75, 1, 0, Some("focalization")),
            Self::Tranquility => ("Tranquility", 242, Scholar, 75, 1, 0, Some("tranquility")),
            Self::Equanimity => ("Equanimity", 243, Scholar, 75, 1, 0, Some("equanimity")),
            Self::Sublimation => ("Sublimation", 233, Scholar, 35, 30, 0, None),
            Self::Enlightenment => (
                "Enlightenment",
                244,
                Scholar,
                75,
                300,
                0,
                Some("enlightenment"),
            ),
            Self::ConsumeMana => ("Consume Mana", 389, DarkKnight, 55, 60, 0, None),
            Self::KonzenIttai => ("Konzen-ittai", 320, Samurai, 65, 180, 0, None),
            Self::SpiritBond => ("Spirit Bond", 393, Dragoon, 65, 60, 0, None),
            Self::Majesty => ("Majesty", 394, Paladin, 70, 60, 0, None),
            Self::Apogee => ("Apogee", 385, Summoner, 70, 180, 0, None),
            Self::BestialLoyalty => ("Bestial Loyalty", 387, Beastmaster, 23, 1200, 0, None),
            Self::Maintenance => ("Maintenance", 322, Puppetmaster, 30, 90, 0, None),
            Self::DeusExAutomata => ("Deus Ex Automata", 310, Puppetmaster, 5, 60, 0, None),
            Self::Restraint => ("Restraint", 252, Warrior, 77, 600, 0, None),
            Self::ManaWall => ("Mana Wall", 254, BlackMage, 76, 600, 0, None),
            Self::DoubleShot => ("Double Shot", 257, Ranger, 79, 180, 0, None),
            Self::Presto => ("Presto", 261, Dancer, 77, 15, 0, None),
            Self::Impetus => ("Impetus", 269, Monk, 88, 300, 0, None),
            Self::Saboteur => ("Saboteur", 274, RedMage, 83, 180, 0, None),
            Self::Hagakure => ("Hagakure", 288, Samurai, 95, 180, 0, None),
            Self::TripleShot => ("Triple Shot", 301, Corsair, 87, 300, 0, None),
            Self::Perpetuance => ("Perpetuance", 316, Scholar, 87, 1, 0, None),
            Self::Convergence => (
                "Convergence",
                175,
                BlueMage,
                75,
                600,
                0,
                Some("convergence"),
            ),
        };
        Definition {
            label,
            id,
            job,
            level,
            recast,
            tp,
            merit,
        }
    }
    pub fn label(self) -> &'static str {
        self.definition().label
    }
    /// The Finishing Moves it asks for at least.
    pub fn moves(self) -> u8 {
        match self {
            Self::AnimatedFlourish | Self::ReverseFlourish | Self::BuildingFlourish => 1,
            _ => 0,
        }
    }
    /// The client's battle message for its use (`xi.msg.basic` in
    /// LandSandBoat): the name, and for most a figure.
    pub fn message(self) -> u16 {
        match self {
            Self::SpectralJig => 532,
            Self::StutterStep => 521,
            Self::AnimatedFlourish => 119,
            Self::ReverseFlourish => 452,
            Self::NoFootRise => 560,
            Self::ChocoboJigII => 126,
            Self::KonzenIttai => 529,
            _ => 100,
        }
    }
    /// The message of one use with its figure: a step that missed, and
    /// Sublimation giving its MP back, have their own.
    pub fn message_for(self, amount: u16) -> u16 {
        match self {
            Self::StutterStep if amount == 0 => 324,
            Self::Sublimation if amount > 0 => 451,
            _ => self.message(),
        }
    }
    /// The effect it raises on its user, and for how many seconds.
    pub fn effect(self) -> Option<(Effect, u16)> {
        Some(match self {
            Self::HasteSamba => (Effect::HasteSamba, 120),
            Self::BuildingFlourish => (Effect::BuildingFlourish, 60),
            Self::Contradance => (Effect::Contradance, 60),
            Self::SaberDance => (Effect::SaberDance, 300),
            Self::FanDance => (Effect::FanDance, 300),
            Self::AddendumWhite => (Effect::AddendumWhite, 7200),
            Self::AddendumBlack => (Effect::AddendumBlack, 7200),
            Self::Celerity => (Effect::Celerity, 60),
            Self::Alacrity => (Effect::Alacrity, 60),
            Self::Accession => (Effect::Accession, 60),
            Self::Manifestation => (Effect::Manifestation, 60),
            Self::Altruism => (Effect::Altruism, 60),
            Self::Focalization => (Effect::Focalization, 60),
            Self::Tranquility => (Effect::Tranquility, 60),
            Self::Equanimity => (Effect::Equanimity, 60),
            Self::Sublimation => (Effect::Sublimation, 7200),
            Self::Enlightenment => (Effect::Enlightenment, 60),
            Self::ConsumeMana => (Effect::ConsumeMana, 60),
            Self::SpiritBond => (Effect::SpiritBond, 180),
            Self::Majesty => (Effect::Majesty, 180),
            Self::Apogee => (Effect::Apogee, 60),
            Self::Restraint => (Effect::Restraint, 300),
            Self::ManaWall => (Effect::ManaWall, 300),
            Self::DoubleShot => (Effect::DoubleShot, 90),
            Self::Presto => (Effect::Presto, 30),
            Self::Impetus => (Effect::Impetus, 180),
            Self::Saboteur => (Effect::Saboteur, 60),
            Self::Hagakure => (Effect::Hagakure, 60),
            Self::TripleShot => (Effect::TripleShot, 90),
            Self::Perpetuance => (Effect::Perpetuance, 60),
            Self::Convergence => (Effect::Convergence, 60),
            _ => return None,
        })
    }
    /// A stratagem: it takes one of the grimoire's charges, and the Arts it
    /// is used in.
    pub fn stratagem(self) -> Option<crate::scholar::Arts> {
        use crate::scholar::Arts::{Dark, Light};
        match self {
            Self::AddendumWhite
            | Self::Celerity
            | Self::Accession
            | Self::Altruism
            | Self::Tranquility
            | Self::Perpetuance => Some(Light),
            Self::AddendumBlack
            | Self::Alacrity
            | Self::Manifestation
            | Self::Focalization
            | Self::Equanimity => Some(Dark),
            _ => None,
        }
    }
    /// Whether its use has an effect file of its own (LandSandBoat's action
    /// type 6). The dances (type 14) are the actor's own motion banks, which
    /// the engine presents for no dance yet; Majesty has no effect file in
    /// the reference install (its cache would refuse to bake).
    pub fn presented(self) -> bool {
        !matches!(
            self,
            Self::HasteSamba
                | Self::HealingWaltz
                | Self::SpectralJig
                | Self::StutterStep
                | Self::ChocoboJigII
                | Self::KonzenIttai
                | Self::Majesty
        )
    }
    /// The abilities of `job` in level order.
    pub fn of(job: Job) -> Vec<Self> {
        let mut v: Vec<Self> = Self::ALL
            .iter()
            .copied()
            .filter(|a| a.definition().job == job)
            .collect();
        v.sort_by_key(|a| a.definition().level);
        v
    }
}

impl Effect {
    /// The attribute boosts, Strength first.
    pub const ATTRIBUTES: [Self; 7] = [
        Self::StrBoost,
        Self::DexBoost,
        Self::VitBoost,
        Self::AgiBoost,
        Self::IntBoost,
        Self::MndBoost,
        Self::ChrBoost,
    ];
    /// The name, and the client's status number.
    pub fn status(self) -> (&'static str, u16) {
        match self {
            Self::HasteSamba => ("Haste Samba", 370),
            Self::BuildingFlourish => ("Building Flourish", 375),
            Self::Contradance => ("Contradance", 582),
            Self::SaberDance => ("Saber Dance", 410),
            Self::FanDance => ("Fan Dance", 411),
            Self::AddendumWhite => ("Addendum: White", 401),
            Self::AddendumBlack => ("Addendum: Black", 402),
            Self::Celerity => ("Celerity", 362),
            Self::Alacrity => ("Alacrity", 363),
            Self::Accession => ("Accession", 366),
            Self::Manifestation => ("Manifestation", 367),
            Self::Altruism => ("Altruism", 412),
            Self::Focalization => ("Focalization", 413),
            Self::Tranquility => ("Tranquility", 414),
            Self::Equanimity => ("Equanimity", 415),
            Self::Sublimation => ("Sublimation: Activated", 187),
            Self::SublimationComplete => ("Sublimation: Complete", 188),
            Self::Enlightenment => ("Enlightenment", 416),
            Self::ConsumeMana => ("Consume Mana", 599),
            Self::SpiritBond => ("Spirit Bond", 619),
            Self::Majesty => ("Majesty", 621),
            Self::Apogee => ("Apogee", 583),
            Self::Firestorm => ("Firestorm", 178),
            Self::Hailstorm => ("Hailstorm", 179),
            Self::Windstorm => ("Windstorm", 180),
            Self::Sandstorm => ("Sandstorm", 181),
            Self::Thunderstorm => ("Thunderstorm", 182),
            Self::Rainstorm => ("Rainstorm", 183),
            Self::Aurorastorm => ("Aurorastorm", 184),
            Self::Voidstorm => ("Voidstorm", 185),
            Self::Klimaform => ("Klimaform", 407),
            Self::Flurry => ("Flurry", 581),
            Self::HasteII => ("Haste", 33),
            Self::Temper => ("Multi Strikes", 432),
            Self::Enlight => ("Enlight", 274),
            Self::Endark => ("Endark", 288),
            Self::StrBoost => ("STR Boost", 119),
            Self::DexBoost => ("DEX Boost", 120),
            Self::VitBoost => ("VIT Boost", 121),
            Self::AgiBoost => ("AGI Boost", 122),
            Self::IntBoost => ("INT Boost", 123),
            Self::MndBoost => ("MND Boost", 124),
            Self::ChrBoost => ("CHR Boost", 125),
            Self::Restraint => ("Restraint", 435),
            Self::ManaWall => ("Mana Wall", 437),
            Self::DoubleShot => ("Double Shot", 433),
            Self::Presto => ("Presto", 442),
            Self::Impetus => ("Impetus", 461),
            Self::Saboteur => ("Saboteur", 454),
            Self::Hagakure => ("Hagakure", 483),
            Self::TripleShot => ("Triple Shot", 467),
            Self::Perpetuance => ("Perpetuance", 469),
            Self::Convergence => ("Convergence", 355),
        }
    }
    pub fn label(self) -> &'static str {
        self.status().0
    }
    /// The effect a spell of `authority::kit_spells` gives.
    pub fn of_spell(spell: crate::spellbook::Spell) -> Option<Self> {
        use crate::spellbook::Spell as S;
        if let Some((i, _)) = crate::expansion_magic::attribute(spell) {
            return Some(Self::ATTRIBUTES[i]);
        }
        Some(match spell {
            S::Firestorm => Self::Firestorm,
            S::Hailstorm => Self::Hailstorm,
            S::Windstorm => Self::Windstorm,
            S::Sandstorm => Self::Sandstorm,
            S::Thunderstorm => Self::Thunderstorm,
            S::Rainstorm => Self::Rainstorm,
            S::Aurorastorm => Self::Aurorastorm,
            S::Voidstorm => Self::Voidstorm,
            S::Klimaform => Self::Klimaform,
            S::Flurry | S::FlurryII => Self::Flurry,
            S::HasteII => Self::HasteII,
            S::Temper => Self::Temper,
            S::Enlight => Self::Enlight,
            S::Endark => Self::Endark,
            _ => return None,
        })
    }
}

/// The mark's key for `spell` on party actor `actor` (0 the player): far
/// below any monster's id.
pub fn perpetuated(actor: u8, spell: u16) -> u32 {
    u32::from(actor) << 16 | u32::from(spell)
}

/// The longest any effect or mark lasts, in ticks.
pub const LONGEST: u32 = 2 * 60 * 60 * TICKS;
/// The most effects and marks the record keeps.
const MOST: usize = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Held {
    pub left: u32,
    pub power: u16,
}

/// The recasts, effects, marks and chains. Kept beside the save.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Record {
    recasts: BTreeMap<Ability, u32>,
    effects: BTreeMap<(u8, Effect), Held>,
    marks: BTreeMap<(u32, Mark), Held>,
    /// The experience and limit chain.
    pub chain: Chain,
    /// The capacity chain.
    pub capacity: Chain,
}

impl Record {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
    /// Ticks until `a` is ready.
    pub fn recast(&self, a: Ability) -> u32 {
        self.recasts.get(&a).copied().unwrap_or(0)
    }
    /// Pay `a`'s recast: its own seconds less `less`.
    pub fn pay(&mut self, a: Ability, less: u32) {
        let ticks = (u32::from(a.definition().recast).saturating_sub(less)) * TICKS;
        if ticks > 0 {
            self.recasts.insert(a, ticks);
        }
    }
    /// Clear `a`'s recast (Snake Eye and the like).
    pub fn ready(&mut self, a: Ability) {
        self.recasts.remove(&a);
    }
    pub fn held(&self, actor: u8, e: Effect) -> Option<Held> {
        self.effects.get(&(actor, e)).copied()
    }
    /// The player's own effect: its power while it is up.
    pub fn power(&self, e: Effect) -> Option<u16> {
        self.held(0, e).map(|h| h.power)
    }
    pub fn active(&self, e: Effect) -> bool {
        self.power(e).is_some()
    }
    /// The effects on `actor`.
    pub fn on(&self, actor: u8) -> impl Iterator<Item = (Effect, Held)> + '_ {
        self.effects
            .iter()
            .filter(move |((a, _), _)| *a == actor)
            .map(|((_, e), h)| (*e, *h))
    }
    pub fn raise(&mut self, actor: u8, e: Effect, ticks: u32, power: u16) {
        let left = ticks.min(LONGEST);
        if left > 0 && (self.effects.len() < MOST || self.effects.contains_key(&(actor, e))) {
            self.effects.insert((actor, e), Held { left, power });
        }
    }
    /// Change the power of a running effect.
    pub fn set_power(&mut self, actor: u8, e: Effect, power: u16) {
        if let Some(h) = self.effects.get_mut(&(actor, e)) {
            h.power = power;
        }
    }
    /// End an effect: whether it was up, and its power.
    pub fn end(&mut self, actor: u8, e: Effect) -> Option<u16> {
        self.effects.remove(&(actor, e)).map(|h| h.power)
    }
    /// End every effect on `actor` (death, a job change); recasts go on.
    pub fn clear(&mut self, actor: u8) {
        self.effects.retain(|(a, _), _| *a != actor);
    }
    pub fn mark(&self, target: u32, m: Mark) -> Option<Held> {
        self.marks.get(&(target, m)).copied()
    }
    pub fn set_mark(&mut self, target: u32, m: Mark, ticks: u32, power: u16) {
        let left = ticks.min(LONGEST);
        if left > 0 && (self.marks.len() < MOST || self.marks.contains_key(&(target, m))) {
            self.marks.insert((target, m), Held { left, power });
        }
    }
    /// The monsters `m` is on.
    pub fn marked(&self, m: Mark) -> Vec<u32> {
        self.marks
            .keys()
            .filter(|(_, k)| *k == m)
            .map(|(id, _)| *id)
            .collect()
    }
    /// A monster fell or left: its marks go.
    pub fn forget(&mut self, target: u32) {
        self.marks.retain(|(t, _), _| *t != target);
    }
    /// Every monster is gone; what Perpetuance holds on the party stays.
    pub fn forget_all(&mut self) {
        self.marks.retain(|(_, m), _| *m == Mark::Perpetuated);
    }
    pub fn unmark(&mut self, target: u32, m: Mark) {
        self.marks.remove(&(target, m));
    }
    /// The marks of kind `m` with their powers.
    pub fn marks(&self, m: Mark) -> Vec<(u32, u16)> {
        self.marks
            .iter()
            .filter(|((_, k), _)| *k == m)
            .map(|((id, _), h)| (*id, h.power))
            .collect()
    }
    /// One 60 Hz tick: the effects that wore off on it.
    pub fn tick(&mut self) -> Vec<(u8, Effect)> {
        self.chain.tick();
        self.capacity.tick();
        self.recasts.retain(|_, n| {
            *n -= 1;
            *n > 0
        });
        self.marks.retain(|_, h| {
            h.left -= 1;
            h.left > 0
        });
        let mut off = Vec::new();
        self.effects.retain(|key, h| {
            h.left -= 1;
            if h.left == 0 {
                off.push(*key);
            }
            h.left > 0
        });
        off
    }
    /// The session's ability wait: take `extra` more off the recasts. The
    /// last tick is the clock's own.
    pub fn hasten(&mut self, extra: u32) {
        for n in self.recasts.values_mut() {
            crate::ability_wait::cut(n, extra);
        }
    }
    pub fn validate(&self) -> Result<(), String> {
        let bad = self
            .recasts
            .iter()
            .any(|(a, n)| *n == 0 || *n > u32::from(a.definition().recast) * TICKS)
            || self.effects.len() > MOST
            || self.marks.len() > MOST
            || self
                .effects
                .values()
                .chain(self.marks.values())
                .any(|h| h.left == 0 || h.left > LONGEST)
            || self.marks.keys().any(|(t, _)| *t == 0);
        if bad {
            return Err("Invalid job kit record".into());
        }
        Ok(())
    }
    pub fn encode(&self) -> Vec<u8> {
        let mut b = Vec::new();
        for c in [self.chain, self.capacity] {
            let (next, left) = c.parts();
            b.extend_from_slice(&next.to_le_bytes());
            b.extend_from_slice(&left.to_le_bytes());
        }
        b.push(self.recasts.len() as u8);
        for (a, n) in &self.recasts {
            b.push(a.code());
            b.extend_from_slice(&n.to_le_bytes());
        }
        b.extend_from_slice(&(self.effects.len() as u16).to_le_bytes());
        for ((actor, e), h) in &self.effects {
            b.extend_from_slice(&[*actor, e.code()]);
            b.extend_from_slice(&h.left.to_le_bytes());
            b.extend_from_slice(&h.power.to_le_bytes());
        }
        b.extend_from_slice(&(self.marks.len() as u16).to_le_bytes());
        for ((target, m), h) in &self.marks {
            b.extend_from_slice(&target.to_le_bytes());
            b.push(m.code());
            b.extend_from_slice(&h.left.to_le_bytes());
            b.extend_from_slice(&h.power.to_le_bytes());
        }
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        struct Reader<'a>(&'a [u8]);
        impl Reader<'_> {
            fn take<const N: usize>(&mut self) -> Result<[u8; N], String> {
                let (head, rest) = self.0.split_first_chunk::<N>().ok_or("Job kit extent")?;
                self.0 = rest;
                Ok(*head)
            }
            fn u8(&mut self) -> Result<u8, String> {
                Ok(self.take::<1>()?[0])
            }
            fn u16(&mut self) -> Result<u16, String> {
                Ok(u16::from_le_bytes(self.take()?))
            }
            fn u32(&mut self) -> Result<u32, String> {
                Ok(u32::from_le_bytes(self.take()?))
            }
            fn held(&mut self) -> Result<Held, String> {
                Ok(Held {
                    left: self.u32()?,
                    power: self.u16()?,
                })
            }
        }
        let mut r = Reader(b);
        let mut out = Self {
            chain: Chain::new(r.u16()?, r.u32()?)?,
            capacity: Chain::new(r.u16()?, r.u32()?)?,
            ..Self::default()
        };
        for _ in 0..r.u8()? {
            let a = Ability::decode(r.u8()?).ok_or("Unknown job kit ability")?;
            out.recasts.insert(a, r.u32()?);
        }
        for _ in 0..r.u16()? {
            let actor = r.u8()?;
            let e = Effect::decode(r.u8()?).ok_or("Unknown job kit effect")?;
            out.effects.insert((actor, e), r.held()?);
        }
        for _ in 0..r.u16()? {
            let target = r.u32()?;
            let m = Mark::decode(r.u8()?).ok_or("Unknown job kit mark")?;
            out.marks.insert((target, m), r.held()?);
        }
        if !r.0.is_empty() || out.encode() != b {
            return Err("Job kit extent".into());
        }
        out.validate()?;
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_abilities_are_landsandboats() {
        let lsb = crate::lsb_battle::tables();
        for a in Ability::ALL {
            let d = a.definition();
            let row = lsb.abilities.iter().find(|r| r.id == d.id).unwrap();
            assert_eq!(
                (row.level, u32::from(row.recast)),
                (d.level, u32::from(d.recast)),
                "{}",
                d.label
            );
            if let Some(key) = d.merit {
                assert!(crate::retail_merits::index(key).is_some(), "{key}");
            }
        }
    }

    #[test]
    fn the_record_keeps_its_clocks_and_refuses_damage() {
        let mut r = Record::default();
        assert!(r.is_default());
        r.pay(Ability::HealingWaltz, 0);
        r.pay(Ability::HasteSamba, 10);
        r.raise(0, Effect::HasteSamba, 3, 5);
        r.raise(1, Effect::Majesty, 60, 25);
        r.set_mark(77, Mark::Weakened, 60, 2);
        r.chain.defeat(30, 220);
        assert_eq!(r.recast(Ability::HasteSamba), 50 * TICKS);
        let b = r.encode();
        assert_eq!(Record::decode(&b).unwrap(), r);
        assert!(Record::decode(&b[..b.len() - 1]).is_err());
        let mut long = b.clone();
        long.push(0);
        assert!(Record::decode(&long).is_err());
        assert!(r.tick().is_empty() && r.tick().is_empty());
        assert_eq!(r.tick(), [(0, Effect::HasteSamba)]);
        assert!(!r.active(Effect::HasteSamba));
        r.forget(77);
        assert_eq!(r.mark(77, Mark::Weakened), None);
        r.clear(1);
        assert_eq!(r.on(1).count(), 0);
    }
}
