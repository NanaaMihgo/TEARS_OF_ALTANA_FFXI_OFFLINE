//! Job-ability presentation rows (re711): which client job-ability effect
//! file the engine, as its own server, presents for each ability it
//! implements. Engine abilities join a row by their exact owned name; the
//! row's client id is the owned ability id and its bank is engine-authored
//! (`content/campaign/ability-effects.tsv` states the evidence per row).
//!
//! re748: a row's bank is either a job-ability effect file (category 6,
//! `BANK_BASE + bank`) or, written `body:<n>`, the actor's own per-race
//! motion bank of the weapon-skill category (category 3: the race's bank
//! base + n, SPEC-presentation-3 §1.7). The owned client keeps Steal, Mug,
//! the jumps and the bashes there, next to the weapon skills.
//!
//! re753: rows are checked against LandSandBoat's `abilities` table
//! (`lsb_battle`, GPL-3.0-or-later data): a row whose basis names `lsb` presents the
//! animation LandSandBoat's server sends. A body row may carry weapon
//! variants (`body:186;marksmanship=187`): the bank the server picks from the
//! user's main or ranged weapon (LandSandBoat's scripts: Eagle Eye Shot and
//! Shadowbind with a gun or crossbow, Weapon Bash and Blade Bash by the
//! two-handed weapon's class). Each distinct bank has its own cache key.
use crate::authority::Command;
use crate::melee_skills::Skill;
use std::sync::OnceLock;

pub const SOURCE: &str = include_str!("../content/campaign/ability-effects.tsv");
/// The client's job-ability effect files start at this FTABLE slot.
pub const BANK_BASE: u32 = 4412;
/// The action-effects category of a job-ability result.
pub const CATEGORY: u8 = 6;
/// re748: the action-effects category of a row presented from the actor's
/// own per-race weapon-skill-category motion bank.
pub const BODY_CATEGORY: u8 = 3;
/// re748: cache key action of a body-bank row: this base plus the owned
/// client ability id (outside every weapon-skill id the engine binds).
pub const BODY_ACTION_BASE: u16 = 0x6000;
/// The action-effects category of a dance (LandSandBoat's action type 14):
/// the actor's own per-race dance bank, keyed by the bank.
pub const DANCE_CATEGORY: u8 = 14;
/// The action-effects category of a rune ward or effusion (action type 15):
/// the actor's own per-race bank, keyed by the bank.
pub const WARD_CATEGORY: u8 = 15;
/// re753: a body row's n-th distinct variant bank keys at this stride above
/// its first key (client ids are below 512).
pub const VARIANT_STRIDE: u16 = 0x200;
/// re753: at most this many distinct banks per row.
pub const MAX_BANKS: usize = 4;
/// The most a dance, ward or effusion row takes: one per weapon skill.
pub const MAX_WEAPON_BANKS: usize = 13;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// The user is source and target.
    User,
    /// The user's engaged opponent is the target.
    Enemy,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Row {
    pub name: &'static str,
    /// The owned client ability id (numeric row id; name row 512 + id).
    pub client: u16,
    /// Engine-authored: the effect file `BANK_BASE + bank`, or with `body`
    /// the per-race weapon-skill-category motion bank `bank`.
    pub bank: u16,
    /// re748: the bank is the actor's per-race body bank (category 3).
    pub body: bool,
    /// The bank's action-effects category: [`CATEGORY`], [`BODY_CATEGORY`],
    /// [`DANCE_CATEGORY`] or [`WARD_CATEGORY`].
    pub category: u8,
    /// re753: weapon variants: with this main or ranged weapon skill the
    /// server sends this bank instead of `bank`.
    pub variants: &'static [(Skill, u16)],
    /// re765: the bank the server sends when the ability fails (`fail=<n>`:
    /// Steal 182 and Mug 184 in LandSandBoat's thief scripts).
    pub fail: Option<u16>,
    pub target: Target,
    pub basis: &'static str,
    pub evidence: &'static str,
}

fn parse(source: &'static str) -> Result<Vec<Row>, String> {
    let mut rows: Vec<Row> = Vec::new();
    let mut lines = source
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'));
    if lines.next() != Some("name\tclient\tbank\ttarget\tbasis\tevidence") {
        return Err("ability effects header".into());
    }
    for line in lines {
        let f: Vec<_> = line.split('\t').collect();
        let [name, client, bank, target, basis, evidence] = f.as_slice() else {
            return Err(format!("ability effects row: {line}"));
        };
        let (category, bank) = match bank.split_once(':') {
            Some(("body", n)) => (BODY_CATEGORY, n),
            Some(("dance", n)) => (DANCE_CATEGORY, n),
            Some(("ward", n)) => (WARD_CATEGORY, n),
            Some(_) => return Err(format!("ability bank kind: {line}")),
            None => (CATEGORY, *bank),
        };
        let body = category == BODY_CATEGORY;
        let by_bank = matches!(category, DANCE_CATEGORY | WARD_CATEGORY);
        let mut parts = bank.split(';');
        let bank = parts.next().unwrap_or_default();
        let mut variants = Vec::new();
        let mut fail = None;
        for v in parts {
            let (skill, n) = v
                .split_once('=')
                .ok_or_else(|| format!("ability variant: {line}"))?;
            let n: u16 = n.parse().map_err(|_| "ability variant bank")?;
            if skill == "fail" {
                if fail.replace(n).is_some() {
                    return Err(format!("ability variant: {line}"));
                }
                continue;
            }
            let skill = variant_skill(skill).ok_or_else(|| format!("ability variant: {line}"))?;
            if variants.iter().any(|(s, _)| *s == skill) {
                return Err(format!("ability variant: {line}"));
            }
            variants.push((skill, n));
        }
        let row = Row {
            name,
            client: client.parse().map_err(|_| "ability client id")?,
            bank: bank.parse().map_err(|_| "ability bank")?,
            body,
            category,
            variants: Box::leak(variants.into_boxed_slice()),
            fail,
            target: match *target {
                "self" => Target::User,
                "enemy" => Target::Enemy,
                _ => return Err("ability target".into()),
            },
            basis,
            evidence,
        };
        let most = if by_bank { MAX_WEAPON_BANKS } else { MAX_BANKS };
        if row.bank > 4095
            || (category != CATEGORY && row.banks().iter().any(|b| *b > 255))
            || row.banks().len() > most
            || (category == CATEGORY && !row.variants.is_empty())
            || (!body && row.fail.is_some())
            || row.client >= 512
            || evidence.is_empty()
            || basis.is_empty()
        {
            return Err(format!("ability effects row: {line}"));
        }
        // re753: rows may share a bank (LandSandBoat's pet commands all send
        // the "petc" bank 83 or 94; Collaborator sends Accomplice's).
        if rows
            .iter()
            .any(|r| r.name == row.name || r.client == row.client)
        {
            return Err(format!("duplicate ability effects row: {name}"));
        }
        rows.push(row);
    }
    Ok(rows)
}

/// re753: the weapon skill names a variant is written with.
fn variant_skill(name: &str) -> Option<Skill> {
    Some(match name {
        "archery" => Skill::Archery,
        "marksmanship" => Skill::Marksmanship,
        "greatsword" => Skill::GreatSword,
        "greataxe" => Skill::GreatAxe,
        "scythe" => Skill::Scythe,
        "polearm" => Skill::Polearm,
        "greatkatana" => Skill::GreatKatana,
        "staff" => Skill::Staff,
        "handtohand" => Skill::HandToHand,
        "dagger" => Skill::Dagger,
        "sword" => Skill::Sword,
        "axe" => Skill::Axe,
        "club" => Skill::Club,
        "katana" => Skill::Katana,
        _ => return None,
    })
}

/// re753: the user's weapons, as the server reads them to pick a variant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Weapons {
    pub main: Skill,
    pub ranged: Option<Skill>,
}
impl Weapons {
    /// The main weapon's skill and the ranged weapon's (launcher) skill.
    pub fn of(bag: crate::inventory::Bag) -> Self {
        Self {
            main: crate::melee_skills::weapon(bag),
            ranged: bag
                .loadout
                .get(crate::loadout::Slot::Range)
                .and_then(crate::ranged_gear::definition)
                .map(|g| g.kind.skill()),
        }
    }
}

impl Row {
    /// re753: the row's distinct banks, the default first (re765: the
    /// failure bank last).
    pub fn banks(&self) -> Vec<u16> {
        let mut out = vec![self.bank];
        for b in self.variants.iter().map(|(_, b)| b).chain(&self.fail) {
            if !out.contains(b) {
                out.push(*b);
            }
        }
        out
    }
    /// Whether the row is baked in the extra cache
    /// (`FFXI_ACTION_EFFECTS_EXTRA`) instead of the main one, which is near
    /// the size its reader takes.
    pub fn extra(&self) -> bool {
        self.basis.split(' ').any(|b| b == "extra")
    }
    /// The cache key (category, action) of the row's n-th distinct bank (0:
    /// the default bank). Dances and wards key by the bank itself: several
    /// abilities send one bank.
    fn key_at(&self, n: usize) -> (u8, u16) {
        if matches!(self.category, DANCE_CATEGORY | WARD_CATEGORY) {
            (self.category, self.banks()[n])
        } else if self.body {
            (
                BODY_CATEGORY,
                BODY_ACTION_BASE + VARIANT_STRIDE * n as u16 + self.client,
            )
        } else {
            (CATEGORY, self.client)
        }
    }
    /// The action-effects cache key (category, action) the row presents.
    pub fn key(&self) -> (u8, u16) {
        self.key_at(0)
    }
    /// The baked binding: the key and its animation (the bank).
    pub fn binding(&self) -> (u8, u16, u16) {
        let (category, action) = self.key();
        (category, action, self.bank)
    }
    /// re753: every baked binding of the row (one per distinct bank).
    pub fn bindings(&self) -> Vec<(u8, u16, u16)> {
        self.banks()
            .into_iter()
            .enumerate()
            .map(|(n, bank)| {
                let (category, action) = self.key_at(n);
                (category, action, bank)
            })
            .collect()
    }
    /// re753: the bank the server sends for a user with these weapons.
    pub fn bank_for(&self, weapons: Weapons) -> u16 {
        self.variants
            .iter()
            .find(|(skill, _)| *skill == weapons.main || Some(*skill) == weapons.ranged)
            .map_or(self.bank, |(_, b)| *b)
    }
    /// re753: the cache key the row presents for a user with these weapons.
    pub fn key_for(&self, weapons: Weapons) -> (u8, u16) {
        self.key_of_bank(self.bank_for(weapons))
    }
    /// re765: the bank the server sends for this outcome: a failed use
    /// sends the row's failure bank, if it has one.
    pub fn bank_for_outcome(&self, weapons: Weapons, failed: bool) -> u16 {
        match self.fail {
            Some(b) if failed => b,
            _ => self.bank_for(weapons),
        }
    }
    /// re765: the cache key of [`Self::bank_for_outcome`].
    pub fn key_for_outcome(&self, weapons: Weapons, failed: bool) -> (u8, u16) {
        self.key_of_bank(self.bank_for_outcome(weapons, failed))
    }
    fn key_of_bank(&self, bank: u16) -> (u8, u16) {
        let n = self.banks().iter().position(|b| *b == bank).unwrap_or(0);
        self.key_at(n)
    }
}

/// re748: whether an action-effects key is a job ability's (a category 6
/// key, a body-bank row's category 3 key, or a dance's or ward's).
pub fn is_ability_key(category: u8, action: u16) -> bool {
    matches!(category, CATEGORY | DANCE_CATEGORY | WARD_CATEGORY)
        || (category == BODY_CATEGORY && action >= BODY_ACTION_BASE)
}

/// re748: the cache key (category, action) of the row of an owned client
/// ability id, if the table has one.
pub fn key_of_client(client: u16) -> Option<(u8, u16)> {
    rows().iter().find(|r| r.client == client).map(Row::key)
}

pub fn rows() -> &'static [Row] {
    static ROWS: OnceLock<Vec<Row>> = OnceLock::new();
    ROWS.get_or_init(|| parse(SOURCE).expect("valid ability effects table"))
}

/// The row an ability joins by its exact owned name.
pub fn by_name(name: &str) -> Option<&'static Row> {
    rows().iter().find(|r| r.name == name)
}

/// The name of the job ability a player command uses, if it uses one.
pub fn used_ability(command: &Command) -> Option<&'static str> {
    Some(match *command {
        Command::UseJobAbility(a) => a.definition().label,
        Command::UsePartyAbility { ability, .. } => ability.name(),
        Command::UseThfAbility(a) => a.label(),
        Command::UseSupportAbility(a) => a.label(),
        Command::UseMnkToolkitAbility(a) => a.label(),
        Command::UseSpecial(a) => a.label(),
        Command::UsePaladinAbility(a) => a.label(),
        Command::UseRangerAbility(a) => a.label(),
        Command::UseBeastmasterAbility(a) => a.label(),
        Command::UseDragoonAbility(a) => a.label(),
        Command::UseSamuraiAbility(a) => a.label(),
        Command::UseDarkKnightAbility(a) => a.label(),
        Command::UseSummonerAbility(a) => a.label(),
        Command::UseMijinGakure => "Mijin Gakure",
        // re788: the rolls and the Scholar abilities re788 presents.
        Command::PhantomRoll(i) => crate::corsair_rolls::ROLLS.get(usize::from(i))?.name,
        Command::UseStratagem(s) => s.label(),
        Command::UseArts(crate::scholar::Arts::Light) => "Light Arts",
        Command::UseArts(crate::scholar::Arts::Dark) => "Dark Arts",
        Command::DoubleUp => "Double-Up",
        Command::QuickDraw(card) => SHOTS.get(usize::from(card))?,
        Command::UseBardAbility(a) => a.label(),
        Command::UseBlueAbility(a) => blue_label(a),
        Command::UsePuppetmasterAbility(a) => a.label(),
        Command::UseMeritAbility(a) => a.label(),
        Command::PetOrder(a) => a.label(),
        Command::UseWaltz(a) => a.label(),
        Command::UseSamba(a) => a.label(),
        Command::UseStep(a) => step_label(a),
        Command::UseFlourish(a) => flourish_label(a),
        Command::UseChocoboJig => "Chocobo Jig",
        Command::UseScholarAbility(a) => a.label(),
        // re796: the Geomancer's and Rune Fencer's abilities and the runes.
        Command::ExpansionJob(crate::expansion_runtime::Intent::Rune(r)) => r.label(),
        Command::ExpansionJob(crate::expansion_runtime::Intent::Ability(a)) => a.label(),
        Command::Steal => "Steal",
        Command::Benediction => "Benediction",
        Command::Manafont => "Manafont",
        // The level 76-99 abilities of existing families.
        Command::Post75Ability(a) => a.label(),
        Command::JobKit(a) => a.label(),
        _ => return None,
    })
}

/// The Quick Draw shots in the order of the cards (`corsair_cards::CARDS`).
const SHOTS: [&str; 8] = [
    "Fire Shot",
    "Ice Shot",
    "Wind Shot",
    "Earth Shot",
    "Thunder Shot",
    "Water Shot",
    "Light Shot",
    "Dark Shot",
];
fn blue_label(a: crate::blue_set::Ability) -> &'static str {
    match a {
        crate::blue_set::Ability::ChainAffinity => "Chain Affinity",
        crate::blue_set::Ability::BurstAffinity => "Burst Affinity",
        crate::blue_set::Ability::AzureLore => "Azure Lore",
    }
}
fn step_label(a: crate::dancer::Step) -> &'static str {
    match a {
        crate::dancer::Step::Quickstep => "Quickstep",
        crate::dancer::Step::BoxStep => "Box Step",
    }
}
fn flourish_label(a: crate::dancer::Flourish) -> &'static str {
    match a {
        crate::dancer::Flourish::DesperateFlourish => "Desperate Flourish",
        crate::dancer::Flourish::ViolentFlourish => "Violent Flourish",
        crate::dancer::Flourish::WildFlourish => "Wild Flourish",
    }
}

/// The presented row of an accepted player command.
pub fn presented(command: &Command) -> Option<&'static Row> {
    used_ability(command).and_then(by_name)
}

/// Every job-ability name the engine implements (one command each).
pub fn engine_names() -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    out.extend(
        crate::job_abilities::Ability::EVERY
            .iter()
            .map(|a| a.definition().label),
    );
    out.extend(
        crate::party_abilities::Ability::ALL
            .iter()
            .map(|a| a.name()),
    );
    out.extend(crate::thf_toolkit::Thf::ABILITY.iter().map(|a| a.label()));
    out.extend(
        crate::support_abilities::Ability::EVERY
            .iter()
            .map(|a| a.label()),
    );
    out.extend(crate::mnk_toolkit::Ability::EVERY.iter().map(|a| a.label()));
    out.extend(
        crate::special_abilities::Ability::ALL
            .iter()
            .map(|a| a.label()),
    );
    out.extend(
        crate::job_kit::Ability::ALL
            .iter()
            .filter(|a| a.presented())
            .map(|a| a.label()),
    );
    out.extend(crate::paladin::Ability::EVERY.iter().map(|a| a.label()));
    out.extend(crate::ranger::Ability::EVERY.iter().map(|a| a.label()));
    out.extend(crate::beastmaster::Ability::EVERY.iter().map(|a| a.label()));
    out.extend(crate::dragoon::Ability::EVERY.iter().map(|a| a.label()));
    out.extend(crate::samurai::Ability::EVERY.iter().map(|a| a.label()));
    out.extend(crate::dark_knight::Ability::EVERY.iter().map(|a| a.label()));
    out.extend(crate::summoner::Ability::EVERY.iter().map(|a| a.label()));
    out.extend(["Mijin Gakure", "Steal"]);
    // re788: the Phantom Rolls, Rapture, Ebullience and Modus Veritas.
    out.extend(crate::corsair_rolls::ROLLS.iter().map(|r| r.name));
    out.extend(crate::scholar::Stratagem::ALL.iter().map(|s| s.label()));
    out.extend(["Light Arts", "Dark Arts", "Double-Up", "Chocobo Jig"]);
    out.extend(SHOTS);
    out.extend(crate::bard_music::Ability::ALL.iter().map(|a| a.label()));
    out.extend(
        [
            crate::blue_set::Ability::ChainAffinity,
            crate::blue_set::Ability::BurstAffinity,
            crate::blue_set::Ability::AzureLore,
        ]
        .map(blue_label),
    );
    out.extend(crate::puppetmaster::Ability::ALL.iter().map(|a| a.label()));
    // The group 2 merits that are used (the others are traits or spells).
    out.extend(
        crate::merits::Group2::EVERY
            .iter()
            .filter(|m| m.used())
            .map(|m| m.label()),
    );
    out.extend(
        [
            crate::pets::Command::Attack,
            crate::pets::Command::Follow,
            crate::pets::Command::Stay,
        ]
        .map(|c| c.label()),
    );
    out.extend(crate::dancer::Waltz::ALL.iter().map(|a| a.label()));
    out.extend(crate::dancer::Samba::ALL.iter().map(|a| a.label()));
    out.extend(crate::dancer::Step::ALL.map(step_label));
    out.extend(crate::dancer::Flourish::ALL.map(flourish_label));
    out.extend(crate::scholar::Ability::ALL.iter().map(|a| a.label()));
    // re796: the two expansion jobs' abilities and runes.
    out.extend(crate::expansion_runtime::ROWS.iter().map(|r| r.name));
    out.extend(crate::rune_fencer::Rune::ALL.iter().map(|r| r.label()));
    out.extend(
        crate::post75_abilities::Ability::ALL
            .iter()
            .map(|a| a.label()),
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_row_is_an_engine_ability_and_parses() {
        let names = engine_names();
        assert!(rows().len() >= 40);
        for row in rows() {
            assert!(
                names.contains(&row.name),
                "{} is not an engine ability",
                row.name
            );
        }
    }

    #[test]
    fn accepted_ability_commands_join_their_rows_by_name() {
        use crate::job_abilities::Ability;
        let berserk = presented(&Command::UseJobAbility(Ability::Berserk)).unwrap();
        assert_eq!(
            (berserk.client, berserk.bank, berserk.target),
            (31, 0, Target::User)
        );
        let provoke = presented(&Command::UsePartyAbility {
            ability: crate::party_abilities::Ability::Provoke,
            member: None,
        })
        .unwrap();
        assert_eq!(
            (provoke.client, provoke.bank, provoke.target),
            (35, 3, Target::Enemy)
        );
        let circle = presented(&Command::UsePaladinAbility(
            crate::paladin::Ability::HolyCircle,
        ))
        .unwrap();
        assert_eq!((circle.client, circle.bank), (47, 29));
        // re718: Footwork's bank ("keri_up", kicks up).
        let footwork = presented(&Command::UseMnkToolkitAbility(
            crate::mnk_toolkit::Ability::Footwork,
        ))
        .unwrap();
        assert_eq!((footwork.client, footwork.bank), (227, 197));
        // re748: Steal presents the actor's own body bank 181 ("nusu",
        // nusumu) of the weapon-skill category, keyed apart from every
        // weapon skill.
        let steal = presented(&Command::Steal).unwrap();
        assert_eq!((steal.client, steal.bank, steal.body), (41, 181, true));
        assert_eq!(steal.binding(), (3, BODY_ACTION_BASE + 41, 181));
        assert_eq!(key_of_client(41), Some((3, BODY_ACTION_BASE + 41)));
        // re765: a failed Steal sends 182, a failed Mug 184 (LandSandBoat's
        // thief scripts), each under its own baked key.
        let weapons = Weapons {
            main: Skill::Dagger,
            ranged: None,
        };
        let fail = BODY_ACTION_BASE + VARIANT_STRIDE + 41;
        assert_eq!(steal.fail, Some(182));
        assert_eq!(
            steal.bindings(),
            [(3, BODY_ACTION_BASE + 41, 181), (3, fail, 182)]
        );
        assert_eq!(steal.bank_for_outcome(weapons, false), 181);
        assert_eq!(steal.bank_for_outcome(weapons, true), 182);
        assert_eq!(steal.key_for_outcome(weapons, true), (3, fail));
        assert_eq!(steal.key_for_outcome(weapons, false), steal.key());
        let mug = by_name("Mug").unwrap();
        assert_eq!((mug.bank, mug.fail), (183, Some(184)));
        assert_eq!(
            mug.key_for_outcome(weapons, true),
            (3, BODY_ACTION_BASE + VARIANT_STRIDE + 45)
        );
        // Rows without a failure bank present their own bank either way.
        let jump = by_name("Jump").unwrap();
        assert_eq!(jump.fail, None);
        assert_eq!(jump.key_for_outcome(weapons, true), jump.key());
        assert!(parse(
            "name\tclient\tbank\ttarget\tbasis\tevidence\nX\t1\t3;fail=4\tenemy\tlsb\te\n"
        )
        .is_err());
        assert_eq!(key_of_client(31), Some((6, 31)));
        // re748: Sentinel and Invincible take their own banks.
        assert_eq!(by_name("Sentinel").unwrap().bank, 11);
        assert_eq!(by_name("Invincible").unwrap().bank, 18);
        assert!(presented(&Command::Attack).is_none());
        assert!(presented(&Command::CancelJobAbility(Ability::Berserk)).is_none());
    }

    /// re753: every row whose basis names `lsb` presents what LandSandBoat's
    /// server sends for the ability (its `animation` and `actionType`: 6 a
    /// job-ability effect file, 3 the user's body bank); every row is an
    /// ability LandSandBoat knows under the same id.
    #[test]
    fn lsb_rows_present_landsandboats_animation() {
        let lsb = crate::lsb_battle::tables();
        let mut checked = 0;
        for row in rows() {
            let a = lsb
                .ability(row.name)
                .unwrap_or_else(|| panic!("{} is not a LandSandBoat ability", row.name));
            assert_eq!(a.id, row.client, "{}", row.name);
            if !row.basis.split(' ').any(|b| b == "lsb") {
                continue;
            }
            assert_eq!(
                (row.category, row.bank),
                (a.action_type, a.animation),
                "{}",
                row.name
            );
            checked += 1;
        }
        assert!(checked >= 90, "{checked}");
        // The thirteen abilities re748 left without a bank, and the four it
        // dropped, all present.
        for name in [
            "Trick Attack",
            "Collaborator",
            "Scavenge",
            "Barrage",
            "Velocity Shot",
            "Call Beast",
            "Dismiss",
            "Snarl",
            "Spirit Link",
            "Astral Flow",
            "Assault",
            "Retreat",
            "Avatar's Favor",
            "Release",
            "Rampart",
            "Stealth Shot",
            "Flashy Shot",
        ] {
            assert!(by_name(name).is_some(), "{name}");
        }
        assert_eq!(
            engine_names()
                .iter()
                .filter(|n| by_name(n).is_none())
                .count(),
            0
        );
    }

    /// re753: weapon variants pick LandSandBoat's bank and key apart.
    #[test]
    fn weapon_variants_pick_their_banks() {
        let gun = Weapons {
            main: Skill::Dagger,
            ranged: Some(Skill::Marksmanship),
        };
        let bow = Weapons {
            main: Skill::Dagger,
            ranged: Some(Skill::Archery),
        };
        let eagle = by_name("Eagle Eye Shot").unwrap();
        assert_eq!((eagle.bank_for(bow), eagle.bank_for(gun)), (186, 187));
        assert_eq!(eagle.key_for(bow), (3, BODY_ACTION_BASE + 26));
        assert_eq!(
            eagle.key_for(gun),
            (3, BODY_ACTION_BASE + VARIANT_STRIDE + 26)
        );
        let bind = by_name("Shadowbind").unwrap();
        assert_eq!((bind.bank_for(bow), bind.bank_for(gun)), (188, 189));
        let bash = by_name("Weapon Bash").unwrap();
        let main = |main| Weapons { main, ranged: None };
        assert_eq!(bash.bank_for(main(Skill::GreatSword)), 201);
        assert_eq!(bash.bank_for(main(Skill::Scythe)), 202);
        assert_eq!(bash.bank_for(main(Skill::Polearm)), 203);
        let blade = by_name("Blade Bash").unwrap();
        assert_eq!(blade.bank_for(main(Skill::GreatKatana)), 201);
        assert_eq!(blade.bindings().len(), 3);
        // Every key names one bank and is an ability key; only the dances
        // and wards share keys, as they share banks.
        let mut keys = std::collections::BTreeMap::new();
        for row in rows() {
            for (c, a, bank) in row.bindings() {
                assert!(is_ability_key(c, a), "{}", row.name);
                let held = keys.insert((c, a), bank);
                assert!(
                    held.is_none() || (c >= DANCE_CATEGORY && held == Some(bank)),
                    "{}",
                    row.name
                );
            }
        }
        // A Step is danced with the weapon in hand (LandSandBoat's dancer
        // scripts), a Flourish ten banks on; an effusion likewise.
        let main = |main| Weapons { main, ranged: None };
        for (name, dagger, gkatana) in [
            ("Quickstep", (14, 16), (14, 22)),
            ("Violent Flourish", (14, 26), (14, 32)),
            ("Lunge", (15, 7), (15, 13)),
            ("Gambit", (15, 17), (15, 23)),
            ("Rayke", (15, 27), (15, 33)),
        ] {
            let row = by_name(name).unwrap();
            assert_eq!(row.key_for(main(Skill::Dagger)), dagger, "{name}");
            assert_eq!(row.key_for(main(Skill::GreatKatana)), gkatana, "{name}");
        }
        // Jumps: LandSandBoat sends the first bank of each group of five.
        for (name, bank) in [("Jump", 204), ("High Jump", 209), ("Super Jump", 214)] {
            let row = by_name(name).unwrap();
            assert_eq!((row.bank, row.variants.len()), (bank, 0), "{name}");
        }
    }
}
