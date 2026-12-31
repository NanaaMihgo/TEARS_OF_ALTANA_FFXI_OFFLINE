//! Fields and Grounds of Valor beyond the pages (`crate::regimes`): the
//! tabs a finished regime pays, the support they buy, repeating a page, and
//! the Grounds' prowesses.
//!
//! **Behaviour** (LandSandBoat's regime script read as a behaviour
//! reference; the few numbers below are its):
//! - A finished regime pays a tab for each ten of its reward, 50,000 at
//!   most. A book sells its support for tabs.
//! - A page begins again when it is finished, unless the player turns that
//!   off in a book (ENGINE: on from the start).
//! - Each finished page of the Grounds gives one prowess at random, stronger
//!   each time it comes up, and four in a hundred more reward for each one
//!   finished before it, to twice the reward. They last until the character
//!   leaves the area.
//!
//! **ENGINE-AUTHORED**: a support that is a spell's effect lasts as long as
//! the spell's; its price is always the full one (LandSandBoat's lower
//! prices are for the holder of a key item the engine has no use for). Three
//! prowesses LandSandBoat names without a rule have the engine's: skill gains
//! come that many percent likelier, a second crystal falls that often, and a
//! weapon skill's first hit is that many percent stronger. Elite training
//! and the way to the home nation are left out: LandSandBoat has no rule for
//! the first.
use crate::gear_mods::Mod;
use crate::spellbook::Spell;

pub const MOST_TABS: u32 = 50_000;

/// What a support does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Does {
    /// To the home point.
    Home,
    /// To the character's nation (ENGINE: its city's first Home Point).
    Nation,
    /// The spell of the level: from each level on, that one.
    Spell(&'static [(u8, Spell)]),
    /// Unseen and unheard.
    Hide,
    /// A ration eaten on the spot (row of `crate::meals::rations`).
    Ration(u8),
    /// An alter ego's cipher.
    Cipher(u16),
    /// Raised again when fallen.
    Reraise(Spell),
}

pub struct Support {
    pub name: &'static str,
    /// Its price in a Field Manual and in a Grounds Tome.
    pub fields: Option<u32>,
    pub grounds: Option<u32>,
    /// Its price in either with the Rhapsody in White.
    pub white: u32,
    pub does: Does,
}
impl Support {
    /// Its price in a book of `kind`; `None` when that book lacks it.
    pub fn price(&self, kind: crate::regimes::Kind, white: bool) -> Option<u32> {
        let whole = match kind {
            crate::regimes::Kind::Fields => self.fields,
            crate::regimes::Kind::Grounds => self.grounds,
        }?;
        Some(if white { self.white } else { whole })
    }
}

const fn both(name: &'static str, tabs: u32, white: u32, does: Does) -> Support {
    Support {
        name,
        fields: Some(tabs),
        grounds: Some(tabs),
        white,
        does,
    }
}
const fn grounds(name: &'static str, tabs: u32, white: u32, does: Does) -> Support {
    Support {
        name,
        fields: None,
        grounds: Some(tabs),
        white,
        does,
    }
}

pub static SUPPORT: [Support; 19] = [
    grounds("Return to the home point", 50, 25, Does::Home),
    both("Reraise", 10, 5, Does::Reraise(Spell::Reraise)),
    grounds("Reraise II", 20, 10, Does::Reraise(Spell::ReraiseII)),
    grounds("Reraise III", 30, 15, Does::Reraise(Spell::ReraiseIII)),
    both("Regen", 20, 10, Does::Spell(&[(1, Spell::Regen)])),
    both("Refresh", 20, 10, Does::Spell(&[(1, Spell::Refresh)])),
    both(
        "Protect",
        15,
        5,
        Does::Spell(&[
            (1, Spell::Protect),
            (27, Spell::ProtectII),
            (47, Spell::ProtectIII),
            (63, Spell::ProtectIV),
            (76, Spell::ProtectV),
        ]),
    ),
    both(
        "Shell",
        15,
        5,
        Does::Spell(&[
            (1, Spell::Shell),
            (37, Spell::ShellII),
            (57, Spell::ShellIII),
            (68, Spell::ShellIV),
            (76, Spell::ShellV),
        ]),
    ),
    grounds("Haste", 20, 10, Does::Spell(&[(1, Spell::Haste)])),
    grounds("Sneak and Invisible", 5, 5, Does::Hide),
    both("Dried Meat", 50, 25, Does::Ration(0)),
    both("Salted Fish", 50, 25, Does::Ration(1)),
    both("Hard Cookie", 50, 25, Does::Ration(2)),
    both("Instant Noodles", 50, 25, Does::Ration(3)),
    grounds("Dried Agaricus", 50, 25, Does::Ration(4)),
    grounds("Instant Rice", 50, 25, Does::Ration(5)),
    both("Cipher: Sakura", 300, 300, Does::Cipher(10123)),
    both("Cipher: Koru-Moru", 300, 300, Does::Cipher(10140)),
    both("Repatriation", 50, 10, Does::Nation),
];

/// The Home Point Repatriation goes to: Southern San d'Oria's, Bastok
/// Mines' or Windurst Waters' first.
pub fn nation_home(nation: u8) -> u8 {
    [0, 9, 17][usize::from(nation.min(2))]
}

/// The spell of `list` for a character of `level`.
pub fn tier(list: &[(u8, Spell)], level: u8) -> Option<Spell> {
    list.iter()
        .rev()
        .find(|(from, _)| level >= *from)
        .map(|(_, s)| *s)
}

pub struct Prowess {
    /// What the log says when it comes up.
    pub said: &'static str,
    base: i32,
    add: i32,
    stack: u8,
    pub mods: &'static [Mod],
}

const fn p(said: &'static str, base: i32, add: i32, stack: u8, mods: &'static [Mod]) -> Prowess {
    Prowess {
        said,
        base,
        add,
        stack,
        mods,
    }
}

pub static PROWESSES: [Prowess; 12] = [
    p("Prowess boosted: casket discovery.", 4, 4, 5, &[]),
    p(
        "Prowess boosted: Treasure Hunter.",
        1,
        1,
        3,
        &[Mod::TreasureHunter],
    ),
    p("Prowess boosted: attack speed.", 400, 400, 4, &[Mod::Haste]),
    p(
        "Prowess boosted: HP and MP.",
        3,
        1,
        11,
        &[Mod::HpPercent, Mod::MpPercent],
    ),
    p(
        "Prowess boosted: accuracy.",
        4,
        4,
        11,
        &[Mod::Accuracy, Mod::RangedAccuracy],
    ),
    p(
        "Prowess boosted: magic.",
        4,
        4,
        10,
        &[Mod::MagicAccuracy, Mod::MagicAttack],
    ),
    p(
        "Prowess boosted: cure potency.",
        4,
        4,
        5,
        &[Mod::CurePotency],
    ),
    p(
        "Prowess boosted: skill gains.",
        4,
        4,
        11,
        &[Mod::CombatSkillUp],
    ),
    p("Prowess boosted: crystal yield.", 4, 4, 5, &[]),
    p("Prowess boosted: attack.", 4, 4, 11, &[]),
    p("Prowess boosted: weapon skills.", 2, 2, 5, &[]),
    p(
        "Prowess boosted: killer effects.",
        4,
        4,
        2,
        &[
            Mod::VerminKiller,
            Mod::BirdKiller,
            Mod::AmorphKiller,
            Mod::LizardKiller,
            Mod::AquanKiller,
            Mod::PlantoidKiller,
            Mod::BeastKiller,
            Mod::UndeadKiller,
            Mod::ArcanaKiller,
            Mod::DragonKiller,
            Mod::DemonKiller,
            Mod::EmptyKiller,
            Mod::LuminianKiller,
            Mod::LuminionKiller,
        ],
    ),
];
const CASKETS: usize = 0;
const CRYSTALS: usize = 8;
const ATTACK: usize = 9;
const WEAPON_SKILLS: usize = 10;

/// What an area's stay has given (never saved).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stay {
    /// The Grounds pages finished.
    clears: u8,
    /// How often each prowess came up.
    stacks: [u8; PROWESSES.len()],
}

impl Stay {
    fn power(self, i: usize) -> i32 {
        let p = &PROWESSES[i];
        match self.stacks[i] {
            0 => 0,
            n => p.base + p.add * i32::from(n - 1),
        }
    }
    pub fn modifier(self, m: Mod) -> i32 {
        (0..PROWESSES.len())
            .filter(|i| PROWESSES[*i].mods.contains(&m))
            .map(|i| self.power(i))
            .sum()
    }
    /// How much likelier a casket is, in percent.
    pub fn caskets(self) -> u64 {
        self.power(CASKETS) as u64
    }
    /// How often a second crystal falls, in percent.
    pub fn crystals(self) -> u64 {
        self.power(CRYSTALS) as u64
    }
    /// The percent more attack, ranged attack too.
    pub fn attack(self) -> u16 {
        self.power(ATTACK) as u16
    }
    /// The percent more damage of a weapon skill's first hit.
    pub fn weapon_skills(self) -> u32 {
        self.power(WEAPON_SKILLS) as u32
    }
    /// A finished page of the Grounds: its reward, and the prowess given.
    pub fn finish(&mut self, reward: u32, draw: u64) -> (u32, Option<&'static Prowess>) {
        let more = (100 + 4 * u32::from(self.clears)).min(200);
        self.clears = self.clears.saturating_add(1);
        let open: Vec<usize> = (0..PROWESSES.len())
            .filter(|i| self.stacks[*i] < PROWESSES[*i].stack)
            .collect();
        let given = (!open.is_empty()).then(|| open[(draw % open.len() as u64) as usize]);
        if let Some(i) = given {
            self.stacks[i] += 1;
        }
        (reward * more / 100, given.map(|i| &PROWESSES[i]))
    }
}

/// The tabs and the page's repeating, kept with the character.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tabs {
    pub held: u32,
    /// ENGINE: on until the player turns it off in a book.
    pub repeat: bool,
}

impl Default for Tabs {
    fn default() -> Self {
        Self {
            held: 0,
            repeat: true,
        }
    }
}

impl Tabs {
    /// A regime's reward in tabs; what was added.
    pub fn earn(&mut self, reward: u32) -> u32 {
        let n = (reward / 10).min(MOST_TABS.saturating_sub(self.held));
        self.held += n;
        n
    }
    pub fn validate(&self) -> Result<(), String> {
        (self.held <= MOST_TABS)
            .then_some(())
            .ok_or_else(|| "valor tabs".into())
    }
    pub fn encode(self) -> Vec<u8> {
        let mut out = self.held.to_le_bytes().to_vec();
        // 0 is an older save's "off", which was the start and not a choice.
        out.push(if self.repeat { 1 } else { 2 });
        out
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        match b {
            [a, b, c, d, r @ 0..=2] => Ok(Self {
                held: u32::from_le_bytes([*a, *b, *c, *d]),
                repeat: *r != 2,
            }),
            _ => Err("valor section".into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prowesses_stack_to_their_most() {
        let mut s = Stay::default();
        assert_eq!(s.modifier(Mod::Accuracy), 0);
        assert_eq!(s.finish(1000, 0).0, 1000);
        assert_eq!(s.finish(1000, 1).0, 1040);
        for n in 0..400 {
            s.finish(1000, n);
        }
        let (reward, more) = s.finish(1000, 5);
        assert_eq!((reward, more.is_none()), (2000, true));
        assert_eq!(s.modifier(Mod::Accuracy), 44);
        assert_eq!(s.modifier(Mod::TreasureHunter), 3);
        assert_eq!(s.modifier(Mod::Haste), 1600);
        assert_eq!(s.caskets(), 20);
        assert_eq!((s.crystals(), s.attack(), s.weapon_skills()), (20, 44, 10));
        assert_eq!(s.modifier(Mod::CombatSkillUp), 44);
        assert_eq!(s.modifier(Mod::DragonKiller), 8);
    }

    #[test]
    fn tabs_stop_at_their_most() {
        let mut t = Tabs::default();
        assert_eq!(t.earn(275), 27);
        assert_eq!(t.earn(9_999_999), MOST_TABS - 27);
        assert!(t.repeat, "a regime repeats unless told not to");
        assert_eq!(Tabs::decode(&t.encode()).unwrap(), t);
        t.repeat = false;
        assert_eq!(Tabs::decode(&t.encode()).unwrap(), t);
        assert!(Tabs::decode(&[0; 5]).unwrap().repeat, "an older save");
        t.validate().unwrap();
    }

    #[test]
    fn a_support_follows_the_level() {
        let Does::Spell(list) = SUPPORT[6].does else {
            panic!()
        };
        assert_eq!(tier(list, 1), Some(Spell::Protect));
        assert_eq!(tier(list, 62), Some(Spell::ProtectIII));
        assert_eq!(tier(list, 99), Some(Spell::ProtectV));
    }
}
