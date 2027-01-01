//! Monster TP moves (re717): the engine-authored per-family table of the
//! moves an ordinary field monster uses once its TP reaches the threshold,
//! and the session-only TP book that counts toward it.
//!
//! Names are the owned mob-skill names (slot 55701 row 1792 + id) and each
//! move presents the owned monster TP effect file 3900 + animation; which
//! family uses which move, its strength and frequency are engine-authored
//! server data (`content/campaign/monster-skills.tsv` states the evidence per
//! row). Monster TP is runtime state: it is never encoded in a save or
//! checkpoint record and starts at zero for every new engagement.
use std::collections::BTreeMap;
use std::sync::OnceLock;

pub const SOURCE: &str = include_str!("../content/campaign/monster-skills.tsv");
#[path = "monster_skills_derived.rs"]
pub mod derived;
/// The client action category of a monster TP move (SPEC-presentation-3).
pub const CATEGORY: u8 = 11;
/// Owned monster TP effect files are 3900 + animation (animation < 512).
pub const EFFECT_BASE: u32 = 3900;
/// Owned mob-skill names sit at this row of slot 55701 plus the move id.
pub const NAME_ROW_BASE: usize = 1792;
/// re748: the owned name table of mob skills (slot 55701).
pub const NAME_SLOT: usize = 55701;
/// re748: the owned spell name table (slot 55702, row = spell id). The
/// beastmen's moves have no mob-skill name row; their names are owned only as
/// the blue magic spells of the same name (Goblin Rush 666, Bomb Toss 626 …).
pub const SPELL_NAME_SLOT: usize = 55702;

/// re748: the owned effect file of a monster TP animation: 3900 + id below
/// 0x200, then 49647 + id, 59193 + id from 0x600 and 84743 + id from 0x800
/// (the client's category 11 bases, SPEC-presentation-3 §1.1).
pub fn effect_file(animation: u16) -> u32 {
    let id = u32::from(animation);
    match id {
        0..=0x1ff => EFFECT_BASE + id,
        0x200..=0x5ff => 49647 + id,
        0x600..=0x7ff => 59193 + id,
        _ => 84743 + id,
    }
}

/// re748: which owned table holds a move's name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NameSource {
    /// Slot 55701 row `NAME_ROW_BASE + id` (the mob-skill names).
    MobSkill,
    /// Slot 55702 row `id` (a spell of the same name).
    Spell,
    /// re753: no owned name row; the name is LandSandBoat's mob skill `id`
    /// (`lsb_battle`, content/lsb/mob-skills.tsv), written as the client's
    /// English name.
    Lsb,
}
/// Engine rule: a monster uses a move at the player's weapon-skill threshold.
pub const THRESHOLD: u16 = 1000;
/// The engine's TP cap (`tactical::MAX_TP`).
pub const MAX_TP: u16 = crate::tactical::MAX_TP;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Physical,
    Magical,
    Heal,
    /// re753: a move the monster uses on itself. re765/re768: its effect
    /// (Defense Boost, Warcry, Evasion Boost) raises its own defense, attack
    /// or evasion.
    Buff,
    /// re753: a move that deals no damage and only afflicts its targets.
    Enfeeble,
    /// re768: the move's damage is the user's remaining HP over three (the
    /// creature's magical damage rules, scaled by percent) and the user dies
    /// (LandSandBoat's self-destructing Bomb Toss).
    SelfDestruct,
    /// re778: a breath (LandSandBoat's `mobBreathMove`): the user's remaining
    /// HP times `percent` basis points (1/10000), at most [`Move::cap`]; it
    /// always lands and takes no level correction.
    Breath,
}
/// re778: what a move's `potency` is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Potency {
    /// The table's value.
    Fixed,
    /// LandSandBoat's `math.max(1, mob:getMainLvl() / 10)` (Plague Breath's
    /// Poison): a tenth of the user's level, at least 1.
    LevelTenth,
}
impl Potency {
    /// The potency of a move whose table value is `fixed`, used by a
    /// monster of `level`.
    pub fn of(self, fixed: u16, level: u8) -> u16 {
        match self {
            Self::Fixed => fixed,
            Self::LevelTenth => (u16::from(level) / 10).max(1),
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    None,
    Affliction(crate::friendly_afflictions::Effect),
    Drain,
    /// re765/re768: a session-only status ([`Statuses`]) on the move's
    /// targets, or on the user for a buff move.
    Status(Status),
}
/// re768: a status a monster TP move gives, by its owned status id
/// ([`Status::id`]: the client's status icon record, its status name row in
/// slot 55725 and LandSandBoat's `xi.effect` value).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Status {
    Sleep,
    Poison,
    Paralysis,
    Blindness,
    Silence,
    /// re778: Baleful Gaze's (the trait pack's petrification when adopted).
    Petrification,
    Disease,
    Stun,
    Bind,
    StrDown,
    DexDown,
    VitDown,
    AgiDown,
    IntDown,
    MndDown,
    ChrDown,
    AttackDown,
    EvasionDown,
    DefenseDown,
    Warcry,
    EvasionBoost,
    DefenseBoost,
    /// re778: Bubble Curtain's Shell (magic damage taken down potency %).
    Shell,
    /// re778: Metallic Body's Stoneskin (absorbs potency points of damage).
    Stoneskin,
    /// What these do: `authority::ailment_actions`.
    Slow,
    Weight,
    Plague,
    Curse,
    Terror,
    Amnesia,
    Charm,
    MaxHpDown,
}
impl Status {
    pub const ALL: [Self; 32] = [
        Self::Sleep,
        Self::Poison,
        Self::Paralysis,
        Self::Blindness,
        Self::Silence,
        Self::Petrification,
        Self::Disease,
        Self::Stun,
        Self::Bind,
        Self::StrDown,
        Self::DexDown,
        Self::VitDown,
        Self::AgiDown,
        Self::IntDown,
        Self::MndDown,
        Self::ChrDown,
        Self::AttackDown,
        Self::EvasionDown,
        Self::DefenseDown,
        Self::Warcry,
        Self::EvasionBoost,
        Self::DefenseBoost,
        Self::Shell,
        Self::Stoneskin,
        Self::Slow,
        Self::Weight,
        Self::Plague,
        Self::Curse,
        Self::Terror,
        Self::Amnesia,
        Self::Charm,
        Self::MaxHpDown,
    ];
    /// The owned status id (icon record, status name row).
    pub fn id(self) -> u16 {
        match self {
            Self::Sleep => 2,
            Self::Poison => 3,
            Self::Paralysis => 4,
            Self::Blindness => 5,
            Self::Silence => 6,
            Self::Petrification => 7,
            Self::Disease => 8,
            Self::Stun => 10,
            Self::Bind => 11,
            Self::StrDown => 136,
            Self::DexDown => 137,
            Self::VitDown => 138,
            Self::AgiDown => 139,
            Self::IntDown => 140,
            Self::MndDown => 141,
            Self::ChrDown => 142,
            Self::AttackDown => 147,
            Self::EvasionDown => 148,
            Self::DefenseDown => 149,
            Self::Warcry => 68,
            Self::EvasionBoost => 92,
            Self::DefenseBoost => 93,
            Self::Slow => 13,
            Self::Weight => 12,
            Self::Plague => 31,
            Self::Curse => 9,
            Self::Terror => 28,
            Self::Amnesia => 16,
            Self::Charm => 14,
            Self::MaxHpDown => 144,
            Self::Stoneskin => 37,
            Self::Shell => 41,
        }
    }
    /// A buff a monster gives itself.
    pub fn on_user(self) -> bool {
        matches!(
            self,
            Self::Warcry | Self::EvasionBoost | Self::DefenseBoost | Self::Shell | Self::Stoneskin
        )
    }
    /// Kept in [`Statuses`] (the four afflictions are the engine's
    /// `friendly_afflictions`).
    pub fn session(self) -> bool {
        !matches!(
            self,
            Self::Poison | Self::Paralysis | Self::Blindness | Self::Silence
        )
    }
    /// The attribute a stat down lowers.
    pub fn attribute(self) -> Option<crate::attributes::Attribute> {
        use crate::attributes::Attribute as A;
        Some(match self {
            Self::StrDown => A::Strength,
            Self::DexDown => A::Dexterity,
            Self::VitDown => A::Vitality,
            Self::AgiDown => A::Agility,
            Self::IntDown => A::Intelligence,
            Self::MndDown => A::Mind,
            Self::ChrDown => A::Charisma,
            _ => return None,
        })
    }
    /// The engine's own label (the log's authored text, without the owned
    /// status names).
    pub fn label(self) -> &'static str {
        match self {
            Self::Sleep => "Sleep",
            Self::Poison => "Poison",
            Self::Paralysis => "Paralysis",
            Self::Blindness => "Blindness",
            Self::Silence => "Silence",
            Self::Petrification => "Petrification",
            Self::Disease => "Disease",
            Self::Stun => "Stun",
            Self::Bind => "Bind",
            Self::StrDown => "STR Down",
            Self::DexDown => "DEX Down",
            Self::VitDown => "VIT Down",
            Self::AgiDown => "AGI Down",
            Self::IntDown => "INT Down",
            Self::MndDown => "MND Down",
            Self::ChrDown => "CHR Down",
            Self::AttackDown => "Attack Down",
            Self::EvasionDown => "Evasion Down",
            Self::DefenseDown => "Defense Down",
            Self::Warcry => "Warcry",
            Self::EvasionBoost => "Evasion Boost",
            Self::DefenseBoost => "Defense Boost",
            Self::Shell => "Shell",
            Self::Stoneskin => "Stoneskin",
            Self::Slow => "Slow",
            Self::Weight => "Weight",
            Self::Plague => "Plague",
            Self::Curse => "Curse",
            Self::Terror => "Terror",
            Self::Amnesia => "Amnesia",
            Self::Charm => "Charm",
            Self::MaxHpDown => "Max HP Down",
        }
    }
    /// The table token and LandSandBoat's `xi.effect` name.
    fn names(self) -> (&'static str, &'static str) {
        match self {
            Self::Sleep => ("sleep", "sleep_i"),
            Self::Poison => ("poison", "poison"),
            Self::Paralysis => ("paralyze", "paralysis"),
            Self::Blindness => ("blind", "blindness"),
            Self::Silence => ("silence", "silence"),
            Self::Petrification => ("petrify", "petrification"),
            Self::Disease => ("disease", "disease"),
            Self::Stun => ("stun", "stun"),
            Self::Bind => ("bind", "bind"),
            Self::StrDown => ("strdown", "str_down"),
            Self::DexDown => ("dexdown", "dex_down"),
            Self::VitDown => ("vitdown", "vit_down"),
            Self::AgiDown => ("agidown", "agi_down"),
            Self::IntDown => ("intdown", "int_down"),
            Self::MndDown => ("mnddown", "mnd_down"),
            Self::ChrDown => ("chrdown", "chr_down"),
            Self::AttackDown => ("attackdown", "attack_down"),
            Self::EvasionDown => ("evasiondown", "evasion_down"),
            Self::DefenseDown => ("defensedown", "defense_down"),
            Self::Warcry => ("warcry", "warcry"),
            Self::EvasionBoost => ("evasion", "evasion_boost"),
            Self::DefenseBoost => ("defense", "defense_boost"),
            Self::Shell => ("shell", "shell"),
            Self::Stoneskin => ("stoneskin", "stoneskin"),
            Self::Slow => ("slow", "slow"),
            Self::Weight => ("weight", "weight"),
            Self::Plague => ("plague", "plague"),
            Self::Curse => ("curse", "curse_i"),
            Self::Terror => ("terror", "terror"),
            Self::Amnesia => ("amnesia", "amnesia"),
            Self::Charm => ("charm", "charm_i"),
            Self::MaxHpDown => ("maxhpdown", "max_hp_down"),
        }
    }
    /// LandSandBoat's `xi.effect` name (lower case), as
    /// content/lsb/mob-skill-effects.tsv writes it.
    pub fn lsb_name(self) -> &'static str {
        self.names().1
    }
    /// A status with a potency (stat points or percent).
    pub fn potent(self) -> bool {
        self.attribute().is_some()
            || matches!(
                self,
                Self::AttackDown
                    | Self::EvasionDown
                    | Self::DefenseDown
                    | Self::Warcry
                    | Self::EvasionBoost
                    | Self::DefenseBoost
                    | Self::Shell
                    | Self::Stoneskin
                    | Self::Slow
                    | Self::Weight
                    | Self::Plague
                    | Self::Curse
                    | Self::MaxHpDown
            )
    }
}
impl Effect {
    /// re765: an effect on the move's targets (it needs a duration).
    pub fn on_target(self) -> bool {
        match self {
            Self::Affliction(_) => true,
            Self::Status(s) => !s.on_user(),
            _ => false,
        }
    }
    /// re765: an effect the monster gives itself (a buff move's).
    pub fn on_user(self) -> bool {
        matches!(self, Self::Status(s) if s.on_user())
    }
    /// re768: the status the effect gives, for the log and the HUD.
    pub fn status(self) -> Option<Status> {
        use crate::friendly_afflictions::Effect as A;
        match self {
            Self::Affliction(A::Poison) => Some(Status::Poison),
            Self::Affliction(A::Paralyze) => Some(Status::Paralysis),
            Self::Affliction(A::Blind) => Some(Status::Blindness),
            Self::Affliction(A::Silence) => Some(Status::Silence),
            Self::Status(s) => Some(s),
            _ => None,
        }
    }
    fn parse(token: &str) -> Option<Self> {
        use crate::friendly_afflictions::Effect as A;
        Some(match token {
            "none" => Self::None,
            "poison" => Self::Affliction(A::Poison),
            "paralyze" => Self::Affliction(A::Paralyze),
            "blind" => Self::Affliction(A::Blind),
            "silence" => Self::Affliction(A::Silence),
            "drain" => Self::Drain,
            t => Self::Status(
                *Status::ALL
                    .iter()
                    .find(|s| s.session() && s.names().0 == t)?,
            ),
        })
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Family {
    pub name: &'static str,
    /// The representative owned monster model (file 1300 + model).
    pub model: u16,
    pub skeleton: &'static str,
    pub bones: u16,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Move {
    pub family: &'static str,
    /// Owned mob-skill id (name row `NAME_ROW_BASE + id`), or with
    /// `NameSource::Spell` the owned spell id whose name the move carries.
    pub id: u16,
    /// re748: the owned table that holds the name.
    pub names: NameSource,
    /// Engine-authored effect file [`effect_file`] of the animation.
    pub animation: u16,
    pub kind: Kind,
    pub percent: u16,
    pub effect: Effect,
    /// Affliction duration in ticks (60 per second).
    pub ticks: u16,
    pub potency: u16,
    /// Party members within this many yalms of the monster are hit too.
    pub area: u8,
    /// The area is round the target instead of the monster (LandSandBoat's
    /// aoe 2: Bomb Toss, Fireball).
    pub around_target: bool,
    /// re778: the area is a cone in front of the monster (90 degrees, as
    /// LandSandBoat's conal skills: aoe 4), not a circle.
    pub cone: bool,
    /// re778: a gaze (LandSandBoat's `mobGazeMove`): its effect lands only
    /// on a target facing the monster that the monster faces.
    pub gaze: bool,
    /// re778: a breath's damage cap (0: none).
    pub cap: u16,
    /// re778: how `potency` is read.
    pub potency_rule: Potency,
    pub weight: u8,
    pub basis: &'static str,
    pub name: &'static str,
    pub lore: &'static str,
}
/// Who a move's non-player feed entry names (the player's result is an
/// ordinary incoming `Kind::Hit` with `Source::MonsterSkill`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Recipient {
    Companion(crate::party::Member),
    /// A move the monster uses on itself (a heal).
    Itself,
}
/// re830: a monster readying a TP move (session-only, like the TP book):
/// the move lands when `left` reaches zero, unless the monster is stunned,
/// slept or terrorised first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Readying {
    pub id: u32,
    pub skill: Skill,
    pub left: u16,
    pub total: u16,
}
/// A table row, by index (stable for one build; never persisted).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Skill(u16);
impl Skill {
    pub fn definition(self) -> &'static Move {
        let t = table();
        let i = usize::from(self.0);
        // Past the authored moves: the derived families' (`derived`).
        t.moves
            .get(i)
            .unwrap_or_else(|| &t.derived.moves[i - t.moves.len()])
    }
    pub fn name(self) -> &'static str {
        self.definition().name
    }
}
impl Move {
    /// re748: the owned (slot, row) that holds the move's name.
    pub fn name_row(&self) -> (usize, usize) {
        match self.names {
            NameSource::MobSkill => (NAME_SLOT, NAME_ROW_BASE + usize::from(self.id)),
            NameSource::Spell => (SPELL_NAME_SLOT, usize::from(self.id)),
            // re753: not owned (LandSandBoat's name); slot 0 is no table.
            NameSource::Lsb => (0, usize::from(self.id)),
        }
    }
}
/// Whether LandSandBoat's snake-case skill name is the move's (exactly or
/// with a family suffix). re778: the owned "Plaguebreath" is
/// LandSandBoat's `plague_breath`, so underscores are not compared.
pub(crate) fn lsb_named(lsb: &str, name: &str) -> bool {
    let key = crate::lsb_battle::snake(name).replace('_', "");
    let mut parts = lsb.split('_');
    let mut joined = String::new();
    loop {
        if joined == key {
            return true;
        }
        match parts.next() {
            Some(p) => joined.push_str(p),
            None => return false,
        }
    }
}
impl Move {
    /// re830: the LandSandBoat mob skill this move is (same animation and
    /// name): first in the family's own LandSandBoat list, else the lowest
    /// id of any skill that matches.
    pub fn lsb_skill(&self) -> Option<&'static crate::lsb_battle::MobSkill> {
        let lsb = crate::lsb_battle::tables();
        let named = |s: &&crate::lsb_battle::MobSkill| {
            s.animation == self.animation && lsb_named(s.name, self.name)
        };
        table()
            .lsb_lists
            .iter()
            .find(|(f, _)| *f == self.family)
            .and_then(|(_, list)| lsb.list(*list).into_iter().find(named))
            .or_else(|| lsb.mob_skills.values().find(named))
    }
    /// re830: the readying window in host ticks (LandSandBoat's
    /// `mob_prepare_time`: "readies" to the move landing), at least
    /// [`READY_TICKS`].
    pub fn prepare_ticks(&self) -> u16 {
        self.lsb_skill()
            .map_or(0, |s| (u32::from(s.prepare_ms) * 60 / 1000) as u16)
            .max(READY_TICKS)
    }
    /// The knockback level LandSandBoat gives the move (0 when it has none
    /// or no LandSandBoat skill matches); presentation only: the host moves
    /// no one.
    pub fn knockback(&self) -> u8 {
        self.lsb_skill().map_or(0, |s| s.knockback)
    }
    /// re830: whether its readying shows the "readies" line (LandSandBoat's
    /// `SKILLFLAG_NO_START_MSG` unset).
    pub fn readies_message(&self) -> bool {
        self.lsb_skill()
            .is_none_or(|s| s.flag & crate::lsb_battle::NO_START_MSG == 0)
    }
}

/// ENGINE: the least time a monster readies a move, 1.5 seconds. LandSandBoat
/// gives most moves that and some less or none; here every move leaves the
/// player time to answer it.
pub const READY_TICKS: u16 = 90;

#[derive(Debug)]
pub struct Table {
    pub families: Vec<Family>,
    pub species: Vec<(&'static str, &'static str)>,
    pub moves: Vec<Move>,
    /// re753: (family, LandSandBoat skill list): the list LandSandBoat gives
    /// the family's species (`lsb_battle`), checked by test.
    pub lsb_lists: Vec<(&'static str, u16)>,
    /// The families the table does not author, from LandSandBoat's skill
    /// lists ([`derived`]). `families`, `species` and `moves` stay the
    /// authored ones (the bakes and checks read them).
    derived: derived::Derived,
}
impl Table {
    pub fn family_of(&self, species: &str) -> Option<&'static str> {
        self.species
            .iter()
            .find(|(name, _)| *name == species)
            .map(|(_, family)| *family)
            .or_else(|| self.derived.species.get(species).copied())
            // LandSandBoat's own names leave the apostrophes out.
            .or_else(|| {
                let plain = species.contains('\'').then(|| species.replace('\'', ""))?;
                self.derived.species.get(plain.as_str()).copied()
            })
    }
    /// The family of `species`, else of its first per-job template
    /// (LandSandBoat keeps some monsters only as `<name>_<job>` templates,
    /// as Mamool Ja Warder bst, nin and whm): the first, by name, of the
    /// derived species `<species> <suffix>`.
    pub fn family_of_variant(&self, species: &str) -> Option<&'static str> {
        self.family_of(species).or_else(|| {
            let prefix = format!("{species} ");
            self.derived
                .species
                .range(prefix.as_str()..)
                .take_while(|(n, _)| n.starts_with(&prefix))
                .map(|(_, f)| *f)
                .next()
        })
    }
    /// The family's moves, as skills.
    pub fn skills(&self, family: &str) -> Vec<Skill> {
        self.moves
            .iter()
            .chain(&self.derived.moves)
            .enumerate()
            .filter(|(_, m)| m.family == family)
            .map(|(i, _)| Skill(i as u16))
            .collect()
    }
    /// The derived moves (LandSandBoat's lists of the families the table
    /// does not author).
    pub fn derived_moves(&self) -> &[Move] {
        &self.derived.moves
    }
    /// The derived species and their families, by name.
    pub fn derived_species(&self) -> impl Iterator<Item = (&'static str, &'static str)> + '_ {
        self.derived.species.iter().map(|(s, f)| (*s, *f))
    }
    /// The derived families' names.
    pub fn derived_families(&self) -> Vec<&'static str> {
        let mut out: Vec<&'static str> = self.derived.moves.iter().map(|m| m.family).collect();
        out.dedup();
        out
    }
}

fn parse(source: &'static str) -> Result<Table, String> {
    let mut lines = source
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'));
    if lines.next() != Some("FFXI_MONSTER_SKILLS 1") {
        return Err("monster skills header".into());
    }
    let mut table = Table {
        families: Vec::new(),
        species: Vec::new(),
        moves: Vec::new(),
        lsb_lists: Vec::new(),
        derived: derived::Derived {
            species: std::collections::BTreeMap::new(),
            moves: Vec::new(),
        },
    };
    for line in lines {
        let f: Vec<&'static str> = line.split('\t').collect();
        let bad = || format!("monster skills row: {line}");
        match f.as_slice() {
            ["family", name, model, skeleton, bones] => {
                if table.families.iter().any(|x| x.name == *name) {
                    return Err(bad());
                }
                table.families.push(Family {
                    name,
                    model: model.parse().map_err(|_| bad())?,
                    skeleton,
                    bones: bones.parse().map_err(|_| bad())?,
                });
            }
            ["lsb", family, list] => {
                if !table.families.iter().any(|x| x.name == *family)
                    || table.lsb_lists.iter().any(|(f, _)| f == family)
                {
                    return Err(bad());
                }
                table
                    .lsb_lists
                    .push((family, list.parse().map_err(|_| bad())?));
            }
            ["species", name, family] => {
                if !table.families.iter().any(|x| x.name == *family)
                    || table.species.iter().any(|(n, _)| n == name)
                {
                    return Err(bad());
                }
                table.species.push((name, family));
            }
            ["move", family, id, animation, kind, percent, effect, seconds, potency, area, weight, basis, name, lore] =>
            {
                let seconds: u16 = seconds.parse().map_err(|_| bad())?;
                let (names, id) = match (id.strip_prefix("spell:"), id.strip_prefix("lsb:")) {
                    (Some(id), _) => (NameSource::Spell, id),
                    (_, Some(id)) => (NameSource::Lsb, id),
                    _ => (NameSource::MobSkill, *id),
                };
                // re778: `breath:<cap>`, `gaze` (an enfeeble that needs
                // facing), `c<n>` (a cone of n yalms), `lvl10` (a tenth of
                // the user's level).
                let (kind, cap, gaze) = match kind.split_once(':') {
                    Some(("breath", cap)) => (Kind::Breath, cap.parse().map_err(|_| bad())?, false),
                    Some(_) => return Err(bad()),
                    None => match *kind {
                        "physical" => (Kind::Physical, 0, false),
                        "magical" => (Kind::Magical, 0, false),
                        "heal" => (Kind::Heal, 0, false),
                        "buff" => (Kind::Buff, 0, false),
                        "enfeeble" => (Kind::Enfeeble, 0, false),
                        "gaze" => (Kind::Enfeeble, 0, true),
                        "selfdestruct" => (Kind::SelfDestruct, 0, false),
                        _ => return Err(bad()),
                    },
                };
                let (cone, around_target, area) =
                    match (area.strip_prefix('c'), area.strip_prefix('t')) {
                        (Some(n), _) => (true, false, n),
                        (_, Some(n)) => (false, true, n),
                        _ => (false, false, *area),
                    };
                let (potency_rule, potency) = match *potency {
                    "lvl10" => (Potency::LevelTenth, 0),
                    p => (Potency::Fixed, p.parse().map_err(|_| bad())?),
                };
                let row = Move {
                    family,
                    id: id.parse().map_err(|_| bad())?,
                    names,
                    animation: animation.parse().map_err(|_| bad())?,
                    kind,
                    percent: percent.parse().map_err(|_| bad())?,
                    effect: Effect::parse(effect).ok_or_else(bad)?,
                    ticks: seconds.checked_mul(60).ok_or_else(bad)?,
                    potency,
                    area: area.parse().map_err(|_| bad())?,
                    around_target,
                    cone,
                    gaze,
                    cap,
                    potency_rule,
                    weight: weight.parse().map_err(|_| bad())?,
                    basis,
                    name,
                    lore,
                };
                let afflicts = row.effect.on_target();
                let timed = afflicts || row.effect.on_user();
                // re753: weight 0 names and joins a move LandSandBoat gives
                // only other lists of the family's kind (its notorious
                // monsters): presented if used, never picked.
                if !table.families.iter().any(|x| x.name == row.family)
                    || row.id == 0
                    || row.animation >= 0x800
                    || row.percent == 0
                    // re778: a breath's percent is basis points.
                    || row.percent > if row.kind == Kind::Breath { 10_000 } else { 400 }
                    || (row.kind == Kind::Breath) != (row.cap > 0)
                    || (row.cone || row.around_target) && row.area == 0
                    || row.potency_rule != Potency::Fixed
                        && !matches!(row.effect, Effect::Affliction(_))
                    || timed != (row.ticks > 0)
                    || (row.kind == Kind::Heal && row.effect != Effect::None)
                    || (row.kind == Kind::Buff && row.effect != Effect::None && !row.effect.on_user())
                    || (row.kind != Kind::Buff && row.effect.on_user())
                    || (matches!(row.effect, Effect::Status(s) if s.potent())
                        && !(1..=100).contains(&row.potency))
                    || (row.kind == Kind::Enfeeble && !afflicts)
                    // re768: a self-destruct deals damage only.
                    || (row.kind == Kind::SelfDestruct && row.effect != Effect::None)
                    || !lore.starts_with("lore: ")
                    || name.is_empty()
                    || basis.is_empty()
                    // re768: one name may be two moves of different kinds
                    // (Bomb Toss and its self-destructing form).
                    || table.moves.iter().any(|m| {
                        m.family == row.family
                            && ((m.id, m.names) == (row.id, row.names)
                                || m.name == row.name && m.kind == row.kind)
                    })
                    // re753: families may share a move (the beastmen's Howl,
                    // animation 354), never an animation under two names.
                    || table
                        .moves
                        .iter()
                        .any(|m| m.animation == row.animation && m.name != row.name)
                {
                    return Err(bad());
                }
                table.moves.push(row);
            }
            _ => return Err(bad()),
        }
    }
    if table.families.iter().any(|f| {
        !table
            .moves
            .iter()
            .any(|m| m.family == f.name && m.weight > 0)
    }) {
        return Err("monster skills family without moves".into());
    }
    table.derived = derived::build(&table.species)?;
    if table.moves.len() + table.derived.moves.len() > usize::from(u16::MAX) {
        return Err("too many monster skills".into());
    }
    Ok(table)
}

/// The knockback level of the move presented by `animation`
/// ([`Move::knockback`]; an animation names one move).
pub fn knockback_of_animation(animation: u16) -> u8 {
    let t = table();
    t.moves
        .iter()
        .chain(&t.derived.moves)
        .find(|m| m.animation == animation)
        .map_or(0, Move::knockback)
}
pub fn table() -> &'static Table {
    static TABLE: OnceLock<Table> = OnceLock::new();
    TABLE.get_or_init(|| parse(SOURCE).expect("validated monster skill table"))
}
pub fn validate_definition() -> Result<(), String> {
    parse(SOURCE).map(|_| ())
}

/// Engine rule (re717): the move a monster with `uses` earlier moves picks,
/// from its family's weights. Deterministic in the actor, its use count and
/// the host tick, and independent of every saved random stream.
pub fn pick(family: &str, actor: u32, uses: u32, tick: u64) -> Option<Skill> {
    let skills = table().skills(family);
    let total: u32 = skills
        .iter()
        .map(|s| u32::from(s.definition().weight))
        .sum();
    if total == 0 {
        return None;
    }
    let mut bytes = actor.to_le_bytes().to_vec();
    bytes.extend(uses.to_le_bytes());
    bytes.extend(tick.to_le_bytes());
    let mut roll = (crate::area::fingerprint(&bytes) % u64::from(total)) as u32;
    for skill in skills {
        let weight = u32::from(skill.definition().weight);
        if roll < weight {
            return Some(skill);
        }
        roll -= weight;
    }
    None
}

/// re768: who holds a monster TP move's status.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Holder {
    /// A friendly actor: 0 the player, 1..=6 the companions.
    Friendly(u8),
    /// A monster's own buff (by area actor id).
    Monster(u32),
}

/// re765/re768: the session-only statuses of monster TP moves, by host
/// tick: the player's (actor 0) and each companion's (1..=6) Sleep, Disease
/// (when the trait pack's Virus is not adopted), Stun, Bind and stat downs,
/// and each monster's Defense Boost, Warcry and Evasion Boost. Never encoded
/// in a save, journal or checkpoint record (the moves' seconds-long effects
/// end with the session, as the monster's TP does). A new effect of a kind
/// already running keeps the later end and the stronger potency.
///
/// re768: `watched` names the statuses a move landed that another system
/// holds (the four afflictions, the trait pack's Virus), so their end can be
/// announced as these statuses' are.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Statuses {
    timed: BTreeMap<(Holder, Status), Timed>,
    watched: std::collections::BTreeSet<(u8, Status)>,
    /// The battle-feed sequence of each friendly sleeper's Sleep (damage
    /// after it wakes the sleeper).
    slept: BTreeMap<u8, u64>,
    /// The first battle-feed sequence not yet read for damage.
    next: u64,
    /// re778: the first battle-feed sequence not yet read for the monsters'
    /// Shell and Stoneskin.
    warded: u64,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Timed {
    until: u64,
    potency: u16,
}
/// Friendly actors (the player and six companions).
pub const FRIENDLY: u8 = 7;
impl Statuses {
    fn raise(&mut self, holder: Holder, status: Status, now: u64, ticks: u16, potency: u16) {
        let end = now.saturating_add(u64::from(ticks));
        let t = self.timed.entry((holder, status)).or_default();
        if t.until <= now {
            *t = Timed::default();
        }
        t.until = t.until.max(end);
        t.potency = t.potency.max(potency);
        if t.until <= now {
            self.timed.remove(&(holder, status));
        }
    }
    /// A target effect of a move on friendly actor `actor` from host tick
    /// `now` for `ticks` (only the session statuses are kept here).
    pub fn afflict(&mut self, actor: u8, effect: Effect, now: u64, ticks: u16, potency: u16) {
        match effect.status() {
            Some(s) if actor < FRIENDLY && s.session() && !s.on_user() => {
                self.raise(Holder::Friendly(actor), s, now, ticks, potency)
            }
            _ => {}
        }
    }
    /// A buff move's effect on monster `id` itself.
    pub fn buff(&mut self, id: u32, effect: Effect, now: u64, ticks: u16, potency: u16) {
        match effect.status() {
            Some(s) if s.on_user() => self.raise(Holder::Monster(id), s, now, ticks, potency),
            _ => {}
        }
    }
    fn running(&self, holder: Holder, status: Status, now: u64) -> Option<Timed> {
        self.timed
            .get(&(holder, status))
            .copied()
            .filter(|t| t.until > now)
    }
    /// Whether friendly `actor` holds `status` at `now`.
    pub fn has(&self, actor: u8, status: Status, now: u64) -> bool {
        self.running(Holder::Friendly(actor), status, now).is_some()
    }
    /// The ticks left of friendly `actor`'s `status` (0: none).
    pub fn remaining(&self, actor: u8, status: Status, now: u64) -> u64 {
        self.running(Holder::Friendly(actor), status, now)
            .map_or(0, |t| t.until - now)
    }
    pub fn stunned(&self, actor: u8, now: u64) -> bool {
        self.has(actor, Status::Stun, now)
    }
    pub fn bound(&self, actor: u8, now: u64) -> bool {
        self.has(actor, Status::Bind, now)
    }
    /// re768: Sleep (it breaks on damage: [`Self::wake`]).
    pub fn asleep(&self, actor: u8, now: u64) -> bool {
        self.has(actor, Status::Sleep, now)
    }
    /// re768: wake friendly `actor` (damage taken); whether it slept.
    pub fn wake(&mut self, actor: u8, now: u64) -> bool {
        let slept = self.asleep(actor, now);
        self.timed.remove(&(Holder::Friendly(actor), Status::Sleep));
        self.slept.remove(&actor);
        slept
    }
    /// re768: friendly `actor`'s Sleep took hold at feed sequence `at`.
    pub fn slept_at(&mut self, actor: u8, at: u64) {
        self.slept.insert(actor, at);
    }
    /// re768: whether `actor` sleeps since before feed sequence `at`.
    pub fn slept_before(&self, actor: u8, at: u64) -> bool {
        self.timed
            .contains_key(&(Holder::Friendly(actor), Status::Sleep))
            && self.slept.get(&actor).is_some_and(|s| *s < at)
    }
    /// The first feed sequence to read, given the feed's newest sequence (a
    /// feed that restarted below the mark is read from its start).
    pub fn next_entry(&self, newest: u64) -> u64 {
        if newest.checked_add(1).is_some_and(|n| n < self.next) {
            0
        } else {
            self.next
        }
    }
    pub fn read_to(&mut self, newest: u64) {
        self.next = newest.saturating_add(1);
    }
    /// re778: the first feed sequence to read for Shell and Stoneskin (as
    /// [`Self::next_entry`]).
    pub fn next_ward(&self, newest: u64) -> u64 {
        if newest.checked_add(1).is_some_and(|n| n < self.warded) {
            0
        } else {
            self.warded
        }
    }
    pub fn ward_to(&mut self, newest: u64) {
        self.warded = newest.saturating_add(1);
    }
    /// re778: end `holder`'s `status` now (cured elsewhere).
    pub fn end(&mut self, holder: Holder, status: Status) {
        self.timed.remove(&(holder, status));
    }
    /// The points (stat downs, Evasion Down) or percent (Attack and Defense
    /// Down) a running `status` takes off `actor` (0: none).
    pub fn down(&self, actor: u8, status: Status, now: u64) -> u16 {
        self.running(Holder::Friendly(actor), status, now)
            .map_or(0, |t| t.potency)
    }
    /// The DEX points a running DEX Down takes off `actor` (0: none).
    pub fn dex_down(&self, actor: u8, now: u64) -> u16 {
        self.down(actor, Status::DexDown, now)
    }
    fn monster(&self, id: u32, status: Status, now: u64) -> u16 {
        self.running(Holder::Monster(id), status, now)
            .map_or(0, |t| t.potency)
    }
    /// A down the player's weapon puts on monster `id`.
    pub fn weaken(&mut self, id: u32, status: Status, now: u64, ticks: u16, potency: u16) {
        self.raise(Holder::Monster(id), status, now, ticks, potency);
    }
    /// The points a running `status` takes off monster `id` (0: none).
    pub fn monster_down(&self, id: u32, status: Status, now: u64) -> u16 {
        self.monster(id, status, now)
    }
    /// Take one of monster `id`'s own boosts away (Dispel).
    pub fn dispel(&mut self, id: u32, now: u64) -> Option<Status> {
        let status = Status::ALL
            .into_iter()
            .filter(|s| s.on_user())
            .find(|s| self.running(Holder::Monster(id), *s, now).is_some())?;
        self.timed.remove(&(Holder::Monster(id), status));
        Some(status)
    }
    /// Monster `id`'s running Defense Boost, in percent (0: none).
    pub fn defense_percent(&self, id: u32, now: u64) -> u16 {
        self.monster(id, Status::DefenseBoost, now)
    }
    /// Monster `id`'s running Warcry, in percent (0: none).
    pub fn attack_percent(&self, id: u32, now: u64) -> u16 {
        self.monster(id, Status::Warcry, now)
    }
    /// re768: monster `id`'s running Evasion Boost, in evasion points.
    pub fn evasion_points(&self, id: u32, now: u64) -> u16 {
        self.monster(id, Status::EvasionBoost, now)
    }
    /// re778: monster `id`'s running Shell, in percent of magic damage
    /// taken off (0: none).
    pub fn shell_percent(&self, id: u32, now: u64) -> u16 {
        self.monster(id, Status::Shell, now)
    }
    /// re778: monster `id`'s Stoneskin points left (0: none).
    pub fn stoneskin(&self, id: u32, now: u64) -> u16 {
        self.monster(id, Status::Stoneskin, now)
    }
    /// re778: monster `id`'s Stoneskin takes up to `amount` points of damage
    /// it was dealt: (the points absorbed, whether it is used up; a used-up
    /// Stoneskin is removed).
    pub fn absorb(&mut self, id: u32, amount: u16, now: u64) -> (u16, bool) {
        let key = (Holder::Monster(id), Status::Stoneskin);
        let Some(t) = self.timed.get_mut(&key).filter(|t| t.until > now) else {
            return (0, false);
        };
        let absorbed = t.potency.min(amount);
        t.potency -= absorbed;
        let gone = t.potency == 0;
        if gone {
            self.timed.remove(&key);
        }
        (absorbed, gone)
    }
    /// re778: Baleful Gaze's session petrification (friendly `actor` cannot
    /// act).
    pub fn petrified(&self, actor: u8, now: u64) -> bool {
        self.has(actor, Status::Petrification, now)
    }
    /// re768: monster `id`'s Defense Boost and Warcry on the older melee
    /// path (careers without the physical pack, whose strikes are the
    /// authored flat damage `n`): a strike at the monster (`outgoing`) is
    /// divided by its raised defense, its own strike multiplied by its raised
    /// attack. A landed strike keeps at least 1.
    pub fn legacy_melee(&self, id: u32, now: u64, outgoing: bool, n: u16) -> u16 {
        if n == 0 {
            return 0;
        }
        let scaled = if outgoing {
            u32::from(n) * 100 / (100 + u32::from(self.defense_percent(id, now)))
        } else {
            u32::from(n) * (100 + u32::from(self.attack_percent(id, now))) / 100
        };
        scaled.clamp(1, u32::from(u16::MAX)) as u16
    }
    /// Keep only the buffs of monsters `keep` names (still fighting).
    pub fn retain(&mut self, keep: impl Fn(u32) -> bool) {
        self.timed.retain(|(h, _), _| match h {
            Holder::Monster(id) => keep(*id),
            Holder::Friendly(_) => true,
        });
    }
    /// Take one ailment a Healing Waltz can remove off friendly `actor`.
    pub fn remove_waltzable(&mut self, actor: u8, now: u64) -> bool {
        const WALTZABLE: [Status; 12] = [
            Status::Paralysis,
            Status::Silence,
            Status::Blindness,
            Status::Poison,
            Status::Disease,
            Status::Bind,
            Status::AttackDown,
            Status::DefenseDown,
            Status::EvasionDown,
            Status::StrDown,
            Status::DexDown,
            Status::VitDown,
        ];
        let holder = Holder::Friendly(actor);
        WALTZABLE.into_iter().any(|s| {
            self.timed.get(&(holder, s)).is_some_and(|t| t.until > now)
                && self.timed.remove(&(holder, s)).is_some()
        })
    }
    /// re768: forget friendly `actor`'s statuses (it was knocked out).
    pub fn clear_friendly(&mut self, actor: u8) {
        self.timed.retain(|(h, _), _| *h != Holder::Friendly(actor));
        self.watched.retain(|(a, _)| *a != actor);
        self.slept.remove(&actor);
    }
    /// re768: the statuses that ended by `now`, removed (in holder order).
    pub fn expire(&mut self, now: u64) -> Vec<(Holder, Status)> {
        let ended: Vec<_> = self
            .timed
            .iter()
            .filter(|(_, t)| t.until <= now)
            .map(|(k, _)| *k)
            .collect();
        for k in &ended {
            self.timed.remove(k);
        }
        ended
    }
    /// re768: announce the end of a status another system holds.
    pub fn watch(&mut self, actor: u8, status: Status) {
        if actor < FRIENDLY {
            self.watched.insert((actor, status));
        }
    }
    /// re768: the watched statuses, in order.
    pub fn watched(&self) -> Vec<(u8, Status)> {
        self.watched.iter().copied().collect()
    }
    /// re768: the watched statuses that `active` no longer reports, removed.
    pub fn unwatch_ended(&mut self, active: impl Fn(u8, Status) -> bool) -> Vec<(u8, Status)> {
        let ended: Vec<_> = self
            .watched()
            .into_iter()
            .filter(|(a, s)| !active(*a, *s))
            .collect();
        self.unwatch(&ended);
        ended
    }
    pub fn unwatch(&mut self, ended: &[(u8, Status)]) {
        for k in ended {
            self.watched.remove(k);
        }
    }
    /// The friendly actors' running session statuses with their remaining
    /// ticks (the HUD's buff row), in [`Status`] order.
    pub fn friendly(&self, actor: u8, now: u64) -> Vec<(Status, u64)> {
        self.timed
            .iter()
            .filter(|((h, _), t)| *h == Holder::Friendly(actor) && t.until > now)
            .map(|((_, s), t)| (*s, t.until - now))
            .collect()
    }
}

/// Session-only monster TP, by actor. Never encoded.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Book {
    tp: BTreeMap<u32, u16>,
    uses: BTreeMap<u32, u32>,
    /// The first battle-feed sequence not yet credited.
    next: u64,
}
impl Book {
    /// The first feed sequence to read, given the feed's newest sequence (a
    /// feed that restarted below the mark is read from its start).
    pub fn next_entry(&self, newest: u64) -> u64 {
        if newest.checked_add(1).is_some_and(|n| n < self.next) {
            0
        } else {
            self.next
        }
    }
    pub fn read_to(&mut self, newest: u64) {
        self.next = newest.saturating_add(1);
    }
    pub fn amount(&self, actor: u32) -> u16 {
        self.tp.get(&actor).copied().unwrap_or(0)
    }
    pub fn uses(&self, actor: u32) -> u32 {
        self.uses.get(&actor).copied().unwrap_or(0)
    }
    pub fn credit(&mut self, actor: u32, amount: u16) {
        if amount == 0 {
            return;
        }
        let tp = self.tp.entry(actor).or_default();
        *tp = tp.saturating_add(amount).min(MAX_TP);
    }
    /// Take up to `most` of an actor's TP; what it had to give.
    pub fn drain(&mut self, actor: u32, most: u16) -> u16 {
        let Some(tp) = self.tp.get_mut(&actor) else {
            return 0;
        };
        let taken = most.min(*tp);
        *tp -= taken;
        taken
    }
    /// Spend all of an actor's TP for one move.
    pub fn spend(&mut self, actor: u32) -> u16 {
        *self.uses.entry(actor).or_default() += 1;
        self.tp.remove(&actor).unwrap_or(0)
    }
    /// Forget actors that no longer fight (defeated, disengaged, left).
    pub fn retain(&mut self, live: impl Fn(u32) -> bool) {
        self.tp.retain(|id, _| live(*id));
        self.uses.retain(|id, _| live(*id));
    }
    pub fn is_empty(&self) -> bool {
        self.tp.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knockback_levels_come_from_landsandboat() {
        let lsb = crate::lsb_battle::tables();
        assert!(lsb.mob_skills.values().all(|s| s.knockback <= 7));
        assert!(lsb.mob_skills.values().any(|s| s.knockback > 0));
        let t = table();
        let pushing = t
            .moves
            .iter()
            .chain(&t.derived.moves)
            .filter(|m| m.knockback() > 0)
            .collect::<Vec<_>>();
        assert!(!pushing.is_empty());
        for m in pushing.iter().take(8) {
            assert_eq!(knockback_of_animation(m.animation), m.knockback());
        }
        assert_eq!(knockback_of_animation(u16::MAX), 0);
    }
    #[test]
    fn the_table_parses_and_every_family_has_moves() {
        let t = table();
        assert_eq!(t.families.len(), 13);
        assert_eq!(t.family_of("Wild Rabbit"), Some("rabbit"));
        assert_eq!(t.family_of("Orcish Fodder"), Some("orc"));
        assert_eq!(t.family_of("Muckvix"), None);
        let rabbit: Vec<_> = t.skills("rabbit").iter().map(|s| s.name()).collect();
        assert_eq!(rabbit, ["Foot Kick", "Dust Cloud", "Whirl Claws"]);
        let foot = t.skills("rabbit")[0].definition();
        assert_eq!((foot.id, foot.animation, foot.kind), (1, 1, Kind::Physical));
        assert_eq!(foot.name_row(), (NAME_SLOT, 1793));
        // re748: beastman moves carry the owned spell name rows and may sit
        // in the second effect-file range.
        // re753: LandSandBoat's goblin list 133, then its notorious
        // monsters' moves (weight 0).
        let goblin: Vec<_> = t.skills("goblin").iter().map(|s| s.name()).collect();
        assert_eq!(
            goblin,
            [
                "Goblin Rush",
                "Bomb Toss",
                "Frypan",
                "Smokebomb",
                "Crispy Candle",
                "Paralysis Shower",
                "Bomb Toss"
            ]
        );
        let frypan = t.skills("goblin")[2].definition();
        assert_eq!(frypan.name_row(), (SPELL_NAME_SLOT, 628));
        assert_eq!(effect_file(frypan.animation), 50390);
        assert_eq!(effect_file(1), 3901);
        assert_eq!(effect_file(0x600), 59193 + 0x600);
        for m in &t.moves {
            assert!(m.lore.starts_with("lore: "), "{}", m.name);
        }
    }

    #[test]
    fn picks_are_deterministic_and_follow_the_family() {
        let a = pick("rabbit", 0x01064006, 0, 600).unwrap();
        assert_eq!(a, pick("rabbit", 0x01064006, 0, 600).unwrap());
        assert_eq!(a.definition().family, "rabbit");
        let mut seen = std::collections::BTreeSet::new();
        for uses in 0..64 {
            seen.insert(pick("rabbit", 0x01064006, uses, 600).unwrap().name());
        }
        assert_eq!(seen.len(), 3, "every rabbit move is picked: {seen:?}");
        assert!(pick("sheep", 1, 0, 0).is_none());
        // re753: a weight-0 move is never picked.
        for uses in 0..256 {
            let m = pick("goblin", 0x0106_4001, uses, 900).unwrap();
            assert!(m.definition().weight > 0, "{}", m.name());
        }
    }

    /// re753: every family with a LandSandBoat list: each of its species
    /// that LandSandBoat names has that list, and each picked move is a skill
    /// of the list with LandSandBoat's animation and (snake-case) name; each
    /// weight-0 move is a skill of another list with its animation and name.
    #[test]
    fn families_follow_landsandboats_skill_lists() {
        let t = table();
        let lsb = crate::lsb_battle::tables();
        let named = |m: &Move, s: &crate::lsb_battle::MobSkill| {
            s.animation == m.animation && lsb_named(s.name, m.name)
        };
        assert_eq!(t.lsb_lists.len(), 12);
        let mut species = 0;
        for (family, list) in &t.lsb_lists {
            for (name, f) in &t.species {
                if f != family {
                    continue;
                }
                // LandSandBoat gives the Variable Hare its own list 405
                // (Wild Carrot, Snow Cloud): not expressed.
                if *name == "Variable Hare" {
                    continue;
                }
                // A species list may extend the family's (the Orcish
                // Grunt's 713 adds a jump): it holds every skill of it.
                if let Some(lists) = lsb.lists_of(name) {
                    let own: Vec<u16> = lists
                        .iter()
                        .flat_map(|l| lsb.lists.get(l).into_iter().flatten().copied())
                        .collect();
                    assert!(
                        lsb.lists[list].iter().all(|s| own.contains(s)),
                        "{name}: {lists:?}"
                    );
                    species += 1;
                }
            }
            let skills = lsb.list(*list);
            for skill in t.skills(family) {
                let m = skill.definition();
                if m.weight > 0 {
                    assert!(
                        skills.iter().any(|s| named(m, s)),
                        "{family}: {} ({})",
                        m.name,
                        m.animation
                    );
                } else {
                    assert!(
                        lsb.lists
                            .values()
                            .flatten()
                            .any(|id| lsb.mob_skills.get(id).is_some_and(|s| named(m, s))),
                        "{}",
                        m.name
                    );
                }
                if m.names == NameSource::Lsb {
                    let s = lsb.mob_skills[&m.id];
                    assert!(named(m, &s), "{}: LandSandBoat {}", m.name, s.name);
                }
            }
        }
        assert!(species >= 80, "{species}");
        // The beastmen's lists are covered (re768: the goblin's too, its
        // self-destructing Bomb Toss included).
        for (family, list) in [
            ("goblin", 133),
            ("orc", 189),
            ("quadav", 202),
            ("yagudo", 270),
        ] {
            let picked: Vec<_> = t
                .skills(family)
                .iter()
                .map(|s| s.definition().animation)
                .collect();
            for s in lsb.list(list) {
                assert!(picked.contains(&s.animation), "{family}: {}", s.name);
            }
        }
        let quadav: Vec<_> = t.skills("quadav").iter().map(|s| s.name()).collect();
        assert_eq!(
            quadav,
            ["Ore Toss", "Head Butt", "Shell Bash", "Shell Guard", "Howl"]
        );
        let orc = t.skills("orc");
        assert_eq!(orc[4].name(), "Battle Dance");
        assert_eq!(effect_file(orc[4].definition().animation), 4253);
        assert_eq!(orc[5].definition().kind, Kind::Buff);
    }

    /// re765/re768: every `lsb-effect` row expresses the effect LandSandBoat's
    /// script of that move gives (content/lsb/mob-skill-effects.tsv, GPL-3.0-or-later
    /// data): its kind, its effect, its shortest duration and, for a stat or
    /// percent effect, its power. The skill is LandSandBoat's of the same
    /// animation whose name starts with the move's.
    #[test]
    fn lsb_effect_rows_take_landsandboats_script_values() {
        const EFFECTS: &str = include_str!("../content/lsb/mob-skill-effects.tsv");
        let mut lines = EFFECTS
            .lines()
            .filter(|l| !l.is_empty() && !l.starts_with('#'));
        assert_eq!(
            lines.next(),
            Some("script\tkind\teffect\tpower\ttick\tmin\tmax")
        );
        let effects: Vec<Vec<&str>> = lines.map(|l| l.split('\t').collect()).collect();
        assert!(effects.iter().all(|r| r.len() == 7));
        let lsb = crate::lsb_battle::tables();
        let mut checked = Vec::new();
        for m in &table().moves {
            if !m.basis.split(' ').any(|b| b == "lsb-effect") {
                assert!(!matches!(m.effect, Effect::Status(_)), "{}", m.name);
                continue;
            }
            let script = lsb
                .mob_skills
                .values()
                .find(|s| s.animation == m.animation && lsb_named(s.name, m.name))
                .unwrap_or_else(|| panic!("{}: no LandSandBoat skill", m.name))
                .name;
            let row = effects
                .iter()
                .find(|r| r[0] == script)
                .unwrap_or_else(|| panic!("{}: no effect of {script}", m.name));
            let status = m
                .effect
                .status()
                .unwrap_or_else(|| panic!("{}: {:?}", m.name, m.effect));
            // re778: a gaze is LandSandBoat's mobGazeMove.
            let kind = if status.on_user() {
                "buff"
            } else if m.gaze {
                "gaze"
            } else {
                "status"
            };
            assert_eq!((row[1], row[2]), (kind, status.lsb_name()), "{}", m.name);
            assert_eq!(
                u32::from(m.ticks),
                row[5].parse::<u32>().unwrap() * 60,
                "{}",
                m.name
            );
            if status == Status::Shell {
                // re778: LandSandBoat's Shell power is out of 10000.
                assert_eq!(u32::from(m.potency) * 100, row[3].parse::<u32>().unwrap());
            } else if status.potent() {
                assert_eq!(m.potency.to_string(), row[3], "{}", m.name);
            }
            // re778: Plague Breath's computed power.
            assert_eq!(
                m.potency_rule == Potency::LevelTenth,
                row[3] == "lvl/10",
                "{}",
                m.name
            );
            if m.potency_rule == Potency::Fixed && m.potency > 0 && !status.potent() {
                assert_eq!(m.potency.to_string(), row[3], "{}", m.name);
            }
            checked.push((m.family, m.name));
        }
        assert_eq!(checked.len(), 34, "{checked:?}");
        // Every picked move LandSandBoat's scripts give a status now has it
        // (re768: every family's; re778: the gazes, Shell and the breaths
        // too).
        for m in table().moves.iter().filter(|m| m.weight > 0) {
            let has = effects.iter().any(|r| {
                lsb.mob_skills.values().any(|l| {
                    l.animation == m.animation && l.name == r[0] && lsb_named(l.name, m.name)
                })
            });
            if has {
                assert_ne!(m.effect, Effect::None, "{}", m.name);
            }
        }
    }

    /// re778: every breath row takes LandSandBoat's mobBreathMove params
    /// (content/lsb/mob-skill-breaths.tsv): its multiplier as basis points
    /// and its cap; it is conal (LandSandBoat's aoe 4) over the skill's
    /// distance; and every gaze is LandSandBoat's mobGazeMove.
    #[test]
    fn breaths_and_gazes_take_landsandboats_values() {
        const BREATHS: &str = include_str!("../content/lsb/mob-skill-breaths.tsv");
        let rows: Vec<Vec<&str>> = BREATHS
            .lines()
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .skip(1)
            .map(|l| l.split('\t').collect())
            .collect();
        let lsb = crate::lsb_battle::tables();
        let mut breaths = Vec::new();
        for m in &table().moves {
            let skill = lsb
                .mob_skills
                .values()
                .find(|s| s.animation == m.animation && lsb_named(s.name, m.name));
            if m.kind == Kind::Breath {
                let skill = skill.unwrap();
                let row = rows.iter().find(|r| r[0] == skill.name).unwrap();
                let multiplier: f64 = row[1].parse().unwrap();
                assert_eq!(u32::from(m.percent), (multiplier * 10_000.).round() as u32);
                assert_eq!(m.cap.to_string(), row[2]);
                assert_eq!(skill.aoe, 4, "{}", m.name);
                assert!(
                    m.cone && skill.distance.parse::<f32>().unwrap() == f32::from(m.area),
                    "{}",
                    m.name
                );
                breaths.push(m.name);
            } else {
                assert_eq!(m.cap, 0);
            }
            assert_eq!(m.gaze, m.name == "Baleful Gaze");
        }
        assert_eq!(breaths, ["Silence Gas", "Dark Spore", "Plaguebreath"]);
        assert_eq!(Potency::LevelTenth.of(0, 9), 1);
        assert_eq!(Potency::LevelTenth.of(0, 34), 3);
        assert_eq!(Potency::Fixed.of(7, 34), 7);
    }

    /// re765/re768: statuses keep the later end and the stronger potency,
    /// end on the host clock (announced once by `expire`) and a monster's
    /// buffs leave with its fight; Sleep ends on a wake.
    #[test]
    fn statuses_run_on_the_host_clock() {
        let st = Effect::Status;
        let mut s = Statuses::default();
        s.afflict(0, st(Status::Stun), 100, 300, 0);
        s.afflict(0, st(Status::Stun), 150, 60, 0);
        assert!(s.stunned(0, 399) && !s.stunned(0, 400));
        assert!(!s.stunned(1, 200) && !s.bound(0, 200));
        s.afflict(3, st(Status::Bind), 0, 60, 0);
        assert!(s.bound(3, 59) && !s.bound(3, 60));
        s.afflict(0, st(Status::DexDown), 0, 600, 10);
        s.afflict(0, st(Status::DexDown), 10, 60, 5);
        assert_eq!((s.dex_down(0, 599), s.dex_down(0, 600)), (10, 0));
        assert_eq!(
            s.expire(600),
            [
                (Holder::Friendly(0), Status::Stun),
                (Holder::Friendly(0), Status::DexDown),
                (Holder::Friendly(3), Status::Bind),
            ]
        );
        assert!(s.expire(601).is_empty());
        // A new DEX Down after one ended takes its own potency.
        s.afflict(0, st(Status::DexDown), 700, 60, 4);
        assert_eq!(s.dex_down(0, 701), 4);
        assert_eq!(s.friendly(0, 701), [(Status::DexDown, 59)]);
        // Out-of-range actors, afflictions and target effects on a monster
        // are ignored.
        s.afflict(9, st(Status::Stun), 0, 60, 0);
        s.afflict(
            0,
            Effect::Affliction(crate::friendly_afflictions::Effect::Poison),
            0,
            60,
            0,
        );
        s.buff(7, st(Status::Stun), 0, 60, 0);
        assert_eq!(s.defense_percent(7, 1), 0);
        assert_eq!(s.friendly(0, 701).len(), 1);
        s.buff(7, st(Status::DefenseBoost), 0, 600, 25);
        s.buff(7, st(Status::Warcry), 0, 60, 25);
        s.buff(7, st(Status::EvasionBoost), 0, 600, 25);
        assert_eq!(
            (
                s.defense_percent(7, 100),
                s.attack_percent(7, 100),
                s.evasion_points(7, 100)
            ),
            (25, 0, 25)
        );
        s.retain(|id| id != 7);
        assert_eq!(s.defense_percent(7, 100), 0);
        assert_eq!(s.dex_down(0, 701), 4);
        // re768: Sleep breaks on a wake, the other statuses stay.
        s.afflict(2, st(Status::Sleep), 800, 900, 0);
        s.afflict(2, st(Status::MndDown), 800, 900, 10);
        assert!(s.asleep(2, 801));
        assert!(s.wake(2, 801) && !s.wake(2, 802));
        assert!(!s.asleep(2, 803));
        assert_eq!(s.down(2, Status::MndDown, 803), 10);
        s.clear_friendly(2);
        assert_eq!(s.down(2, Status::MndDown, 803), 0);
        // Watched statuses are announced when their holder no longer reports
        // them.
        s.watch(1, Status::Poison);
        s.watch(1, Status::Disease);
        assert!(s.unwatch_ended(|_, _| true).is_empty());
        assert_eq!(
            s.unwatch_ended(|_, st| st == Status::Disease),
            [(1, Status::Poison)]
        );
        assert_eq!(s.unwatch_ended(|_, _| false), [(1, Status::Disease)]);
    }

    /// re768: the status ids are the owned ones (each checked against its
    /// owned status name row, slot 55725, by the asset-cache owned test) and
    /// the table tokens parse.
    #[test]
    fn statuses_have_owned_ids_and_table_tokens() {
        let ids: std::collections::BTreeSet<u16> = Status::ALL.iter().map(|s| s.id()).collect();
        assert_eq!(ids.len(), Status::ALL.len());
        for s in Status::ALL {
            let parsed = Effect::parse(s.names().0).unwrap();
            assert_eq!(parsed.status(), Some(s), "{s:?}");
            assert_eq!(parsed.on_user(), s.on_user());
        }
        assert_eq!(Effect::parse("nothing"), None);
        assert_eq!(
            Status::VitDown.attribute(),
            Some(crate::attributes::Attribute::Vitality)
        );
    }
    #[test]
    fn the_book_caps_spends_and_forgets() {
        let mut b = Book::default();
        b.credit(7, 600);
        b.credit(7, 600);
        assert_eq!(b.amount(7), 1200);
        b.credit(7, 5000);
        assert_eq!(b.amount(7), MAX_TP);
        assert_eq!(b.spend(7), MAX_TP);
        assert_eq!((b.amount(7), b.uses(7)), (0, 1));
        b.credit(8, 100);
        b.retain(|id| id != 8);
        assert!(b.is_empty());
    }
}
