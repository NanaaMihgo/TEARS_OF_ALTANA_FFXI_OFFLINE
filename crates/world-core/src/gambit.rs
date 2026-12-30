//! re823: the engine's gambit evaluator, the decision layer of Trust
//! alter egos and character companions (`crate::trust`).
//!
//! A gambit is one ordered rule: a target selector, one or more conditions
//! on that target, and a reaction (cast a spell, use an ability, use a TP
//! move or weapon skill). Every decision the evaluator takes the first
//! gambit, in order, whose condition holds for some selected target and
//! whose action the actor can take now; nothing else. The rules are DATA:
//! Trusts read theirs from LandSandBoat's trust scripts
//! (`content/lsb/trusts.tsv`, values only), character companions use the
//! role presets of [`preset`]. This module is engine-native: it knows
//! nothing of how a spell resolves. The caller supplies a [`Context`]
//! (the party and the enemy as seen this tick, and whether an action can be
//! taken), and executes the returned [`Choice`] through its own combat code.

/// A status the engine can observe on a party member or the enemy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Status {
    Sleep = 0,
    Poison = 1,
    Paralysis = 2,
    Blindness = 3,
    Silence = 4,
    Petrification = 5,
    Disease = 6,
    Curse = 7,
    Protect = 8,
    Shell = 9,
    Regen = 10,
    Refresh = 11,
    Haste = 12,
    Stoneskin = 13,
    Slow = 14,
    /// Any ailment Erase removes (the engine's cleanse order).
    Erasable = 15,
    Berserk = 16,
    Defender = 17,
    Aggressor = 18,
    Focus = 19,
    Dodge = 20,
    /// re824: the alter-ego actions (`crate::trust_combat`).
    Sentinel = 21,
    Hasso = 22,
    ThirdEye = 23,
    Meditate = 24,
    Retaliation = 25,
    /// re824: Flash on the enemy (the control field's blind family).
    Flash = 26,
    /// re830: the alter-ego Bards' songs (`crate::trust_combat::Song`).
    March = 27,
    Ballad = 28,
    Madrigal = 29,
    Minuet = 30,
}
impl Status {
    pub fn bit(self) -> u32 {
        1 << self as u8
    }
    /// LandSandBoat's effect (or effect flag) name, as the trust data spells it.
    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "SLEEP_I" | "SLEEP_II" | "LULLABY" => Self::Sleep,
            "POISON" => Self::Poison,
            "PARALYSIS" => Self::Paralysis,
            "BLINDNESS" => Self::Blindness,
            "SILENCE" => Self::Silence,
            "PETRIFICATION" => Self::Petrification,
            "DISEASE" | "PLAGUE" => Self::Disease,
            "CURSE_I" | "CURSE_II" | "DOOM" => Self::Curse,
            "PROTECT" => Self::Protect,
            "SHELL" => Self::Shell,
            "REGEN" => Self::Regen,
            "REFRESH" => Self::Refresh,
            "HASTE" => Self::Haste,
            "STONESKIN" => Self::Stoneskin,
            "SLOW" => Self::Slow,
            "ERASABLE" => Self::Erasable,
            "BERSERK" => Self::Berserk,
            "DEFENDER" => Self::Defender,
            "AGGRESSOR" => Self::Aggressor,
            "FOCUS" => Self::Focus,
            "DODGE" => Self::Dodge,
            "SENTINEL" => Self::Sentinel,
            "HASSO" => Self::Hasso,
            "THIRD_EYE" => Self::ThirdEye,
            "MEDITATE" => Self::Meditate,
            "RETALIATION" => Self::Retaliation,
            "FLASH" => Self::Flash,
            "MARCH" => Self::March,
            "BALLAD" => Self::Ballad,
            "MADRIGAL" => Self::Madrigal,
            "MINUET" => Self::Minuet,
            _ => return None,
        })
    }
}

/// Whom a gambit looks at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// The actor itself.
    Myself,
    /// Every living party member in reach, master first.
    Party,
    /// The battle target (the enemy).
    Enemy,
    /// The player.
    Master,
    /// The party's tank (a member whose role is Tank).
    Tank,
    /// Party members whose role is melee.
    Melee,
    /// Party members whose role is a caster.
    Caster,
    /// The party member holding the enemy's top enmity.
    TopEnmity,
    /// A fallen party member.
    PartyDead,
    /// A selector this engine does not evaluate (Rainemard's CURILLA, the
    /// action-trigger selectors): never selects anyone.
    Unsupported,
}
impl Target {
    fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "SELF" => Self::Myself,
            "PARTY" | "PARTY_MULTI" => Self::Party,
            "TARGET" => Self::Enemy,
            "MASTER" => Self::Master,
            "TANK" => Self::Tank,
            "MELEE" => Self::Melee,
            "CASTER" => Self::Caster,
            "TOP_ENMITY" => Self::TopEnmity,
            "PARTY_DEAD" => Self::PartyDead,
            _ => return None,
        })
    }
}

/// One condition on a candidate target.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Condition {
    Always,
    HpBelow(u8),
    HpAtLeast(u8),
    MpBelow(u8),
    MpAtLeast(u8),
    TpBelow(u16),
    TpAtLeast(u16),
    Has(Status),
    Lacks(Status),
    HasTopEnmity,
    LacksTopEnmity,
    /// A skillchain window is open (a weapon skill just landed).
    SkillchainOpen,
    SkillchainClosed,
    /// A magic burst window is open.
    BurstOpen,
    /// Valaineral's own check for Uriel Blade (`Context::uriel`).
    Uriel,
    /// The enemy is casting a spell (LandSandBoat's CASTING_MA).
    EnemyCasting,
    /// re830: the enemy is readying a TP move (LandSandBoat's READYING_MS:
    /// the mob-skill state between "readies" and the move landing).
    EnemyReadying,
    PartyHasTank,
    PartyLacksTank,
    /// A condition this engine does not observe yet: never holds.
    Unobserved,
}
impl Condition {
    fn parse(s: &str) -> Self {
        let (name, arg) = s.split_once(':').unwrap_or((s, "0"));
        let n = || arg.parse::<u32>().unwrap_or(0);
        let status = || {
            arg.split_once(':')
                .and_then(|(_, v)| Status::from_name(v))
                .or_else(|| Status::from_name(arg))
        };
        match name {
            "ALWAYS" => Self::Always,
            "HPP_LT" => Self::HpBelow(n().min(100) as u8),
            "HPP_GTE" => Self::HpAtLeast(n().min(100) as u8),
            "MPP_LT" => Self::MpBelow(n().min(100) as u8),
            "MPP_GTE" => Self::MpAtLeast(n().min(100) as u8),
            "TP_LT" => Self::TpBelow(n().min(3000) as u16),
            "TP_GTE" => Self::TpAtLeast(n().min(3000) as u16),
            "STATUS" | "STATUS_FLAG" => status().map_or(Self::Unobserved, Self::Has),
            "NOT_STATUS" => status().map_or(Self::Unobserved, Self::Lacks),
            "HAS_TOP_ENMITY" => Self::HasTopEnmity,
            "NOT_HAS_TOP_ENMITY" => Self::LacksTopEnmity,
            "SC_AVAILABLE" => Self::SkillchainOpen,
            "NOT_SC_AVAILABLE" => Self::SkillchainClosed,
            "MB_AVAILABLE" => Self::BurstOpen,
            "VAL_URIEL_CHECK" => Self::Uriel,
            "CASTING_MA" => Self::EnemyCasting,
            // re830: a monster's TP move now readies first (the readying
            // window); READYING_WS (a weapon-skill state) and READYING_JA
            // (an ability state) never hold for this engine's enemies, so
            // they stay unobserved.
            "READYING_MS" => Self::EnemyReadying,
            "PT_HAS_TANK" => Self::PartyHasTank,
            "NOT_PT_HAS_TANK" => Self::PartyLacksTank,
            _ => Self::Unobserved,
        }
    }
}

/// What a gambit does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reaction {
    /// Cast magic.
    Magic,
    /// Use a job ability (LandSandBoat ability id).
    Ability,
    /// Use a weapon skill or TP move (LandSandBoat mob skill id).
    TpMove,
    /// A reaction the engine cannot take (ranged attack, animation string).
    Unsupported,
}

/// How a spell is chosen from a gambit's candidates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Select {
    /// The one named spell / ability / skill.
    Specific,
    /// The strongest castable candidate.
    Highest,
    /// The weakest castable candidate.
    Lowest,
    /// The strongest castable offensive spell (LandSandBoat's family NONE).
    Damage,
    /// The strongest castable offensive spell of an element the open magic
    /// burst takes (LandSandBoat's MB_ELEMENT).
    Burst,
    /// A selector the engine cannot evaluate yet.
    Unsupported,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Gambit {
    pub min_level: u8,
    pub max_level: u8,
    pub target: Target,
    /// Any one group holds (OR); every condition of a group holds (AND).
    pub any_of: Vec<Condition>,
    pub reaction: Reaction,
    pub select: Select,
    /// Candidate ids: spells (ascending strength), or one ability / skill.
    pub candidates: Vec<u16>,
    /// Minimum seconds between two uses of this gambit (0: none).
    pub retry: u16,
    /// LandSandBoat's argument name (for the census and the docs).
    pub argument: String,
}
impl Gambit {
    /// One `gambit` row of `content/lsb/trusts.tsv` (after the spell column):
    /// order min max target condition reaction select argument ids retry.
    pub fn parse(cols: &[&str]) -> Result<Self, String> {
        let [_, min, max, target, cond, react, select, argument, ids, retry] = cols else {
            return Err(format!("gambit row has {} columns", cols.len()));
        };
        let any_of = match cond.strip_prefix("OR(").and_then(|c| c.strip_suffix(')')) {
            Some(group) => group.split('|').map(Condition::parse).collect(),
            None => vec![Condition::parse(cond)],
        };
        let reaction = match *react {
            "MA" => Reaction::Magic,
            "JA" => Reaction::Ability,
            "WS" | "MS" => Reaction::TpMove,
            _ => Reaction::Unsupported,
        };
        let select = match (*select, *ids) {
            ("MB_ELEMENT", "damage") => Select::Burst,
            (_, "damage") => Select::Damage,
            ("SPECIFIC", _) => Select::Specific,
            ("HIGHEST", _) => Select::Highest,
            ("LOWEST", _) => Select::Lowest,
            _ => Select::Unsupported,
        };
        let candidates = if *ids == "damage" {
            Vec::new()
        } else {
            ids.split(',')
                .map(|v| {
                    v.parse::<u16>()
                        .map_err(|_| format!("gambit argument id {v}"))
                })
                .filter(|v| v.as_ref().map_or(true, |v| *v != 0))
                .collect::<Result<_, _>>()?
        };
        Ok(Self {
            min_level: min.parse().map_err(|_| "gambit min level")?,
            max_level: max.parse::<u16>().map_err(|_| "gambit max level")?.min(255) as u8,
            target: Target::parse(target).unwrap_or(Target::Unsupported),
            any_of,
            reaction,
            select,
            candidates,
            retry: retry.parse().map_err(|_| "gambit retry")?,
            argument: (*argument).into(),
        })
    }
    /// Whether this engine can ever take the gambit's action (the census of
    /// `crate::trust`): every condition observed and the action one the
    /// caller may support.
    pub fn observed(&self) -> bool {
        // re824: an OR group is observed when one of its conditions is (an
        // unobserved one never holds); the action needs its id.
        self.reaction != Reaction::Unsupported
            && self.target != Target::Unsupported
            && self.select != Select::Unsupported
            && self.any_of.iter().any(|c| *c != Condition::Unobserved)
            && (matches!(self.select, Select::Damage | Select::Burst)
                || !self.candidates.is_empty())
    }
}

/// A party member's role, for the TANK / MELEE / CASTER selectors.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Role {
    Tank,
    #[default]
    Melee,
    Healer,
    Caster,
    Support,
}

/// One party slot as the evaluator sees it this tick (slot 0: the master).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Member {
    pub slot: u8,
    pub alive: bool,
    /// Within reach of the actor's spells and abilities.
    pub reach: bool,
    pub hp: u16,
    pub hp_max: u16,
    pub mp: u16,
    pub mp_max: u16,
    pub tp: u16,
    pub statuses: u32,
    pub top_enmity: bool,
    pub role: Role,
    /// re824: the member's main job (LandSandBoat's TANK / MELEE / CASTER
    /// selectors and PT_HAS_TANK read jobs); `None`: the role decides.
    pub job: Option<crate::jobs::Job>,
    /// re824: the role was chosen (a character companion's preset), so it
    /// decides over the job.
    pub chosen_role: bool,
}
impl Member {
    /// LandSandBoat's TANK selector: a Paladin or Rune Fencer main.
    pub fn is_tank(&self) -> bool {
        use crate::jobs::Job::*;
        match self.job {
            Some(j) if !self.chosen_role => matches!(j, Paladin | RuneFencer),
            _ => self.role == Role::Tank,
        }
    }
    /// LandSandBoat's PT_HAS_TANK: a Ninja, Paladin or Rune Fencer main.
    pub fn tanks(&self) -> bool {
        use crate::jobs::Job::*;
        match self.job {
            Some(j) if !self.chosen_role => matches!(j, Ninja | Paladin | RuneFencer),
            _ => self.role == Role::Tank,
        }
    }
    /// LandSandBoat's melee jobs.
    pub fn is_melee(&self) -> bool {
        use crate::jobs::Job::*;
        match self.job {
            Some(j) if !self.chosen_role => matches!(
                j,
                Warrior
                    | Monk
                    | Thief
                    | Paladin
                    | DarkKnight
                    | Beastmaster
                    | Samurai
                    | Ninja
                    | Dragoon
                    | BlueMage
                    | Puppetmaster
                    | Dancer
                    | RuneFencer
            ),
            _ => matches!(self.role, Role::Tank | Role::Melee),
        }
    }
    /// LandSandBoat's caster jobs.
    pub fn is_caster(&self) -> bool {
        use crate::jobs::Job::*;
        match self.job {
            Some(j) if !self.chosen_role => matches!(
                j,
                WhiteMage
                    | BlackMage
                    | RedMage
                    | Bard
                    | Summoner
                    | BlueMage
                    | Scholar
                    | Geomancer
                    | RuneFencer
            ),
            _ => matches!(self.role, Role::Healer | Role::Caster | Role::Support),
        }
    }
    fn percent(v: u16, max: u16) -> u32 {
        if max == 0 {
            100
        } else {
            u32::from(v) * 100 / u32::from(max)
        }
    }
    pub fn hp_percent(&self) -> u32 {
        Self::percent(self.hp, self.hp_max)
    }
    pub fn mp_percent(&self) -> u32 {
        Self::percent(self.mp, self.mp_max)
    }
    pub fn has(&self, s: Status) -> bool {
        self.statuses & s.bit() != 0
    }
}

/// The enemy as the evaluator sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Enemy {
    pub hp_percent: u8,
    pub statuses: u32,
    /// The enemy is casting a spell.
    pub casting: bool,
    /// re830: the enemy is readying a TP move.
    pub readying: bool,
    pub reach: bool,
}

/// The evaluator's answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    /// Cast `spell` on party slot `target` (0 master), or on the enemy.
    Cast { spell: u16, target: Option<u8> },
    /// Use ability `ability` (LandSandBoat id) on party slot `target`, or
    /// on the enemy.
    Ability { ability: u16, target: Option<u8> },
    /// Use weapon skill / TP move `skill` (LandSandBoat mob skill id).
    TpMove { skill: u16 },
}

/// What the caller supplies for one decision of one actor.
pub struct Context<'a> {
    /// The deciding actor's party slot.
    pub actor: u8,
    pub level: u8,
    /// Every party slot (living or not), master first.
    pub party: &'a [Member],
    /// The engaged enemy, when fighting.
    pub enemy: Option<Enemy>,
    pub skillchain_open: bool,
    pub burst_open: bool,
    /// Valaineral's Uriel Blade is due (the caller's check).
    pub uriel: bool,
    /// Whether `spell` can be cast now (learned, level, MP, recast, silence).
    pub can_cast: &'a dyn Fn(u16) -> bool,
    /// Whether ability `id` can be used now (job, level, recast).
    pub can_ability: &'a dyn Fn(u16) -> bool,
    /// Whether TP move `id` can be used now.
    pub can_tp_move: &'a dyn Fn(u16) -> bool,
    /// Whether gambit `index` is past its retry time.
    pub ready: &'a dyn Fn(usize) -> bool,
    /// Offensive spells to choose from for [`Select::Damage`], ascending.
    pub damage_spells: &'a [u16],
    /// Those of them the open magic burst takes, for [`Select::Burst`].
    pub burst_spells: &'a [u16],
}

impl Context<'_> {
    fn me(&self) -> Option<&Member> {
        self.party.iter().find(|m| m.slot == self.actor)
    }
    fn holds(&self, c: Condition, who: Option<&Member>) -> bool {
        let enemy = self.enemy;
        match c {
            Condition::Always => true,
            Condition::HpBelow(n) => match who {
                Some(m) => m.hp_percent() < u32::from(n),
                None => enemy.is_some_and(|e| e.hp_percent < n),
            },
            Condition::HpAtLeast(n) => match who {
                Some(m) => m.hp_percent() >= u32::from(n),
                None => enemy.is_some_and(|e| e.hp_percent >= n),
            },
            Condition::MpBelow(n) => {
                who.is_some_and(|m| m.mp_max > 0 && m.mp_percent() < u32::from(n))
            }
            Condition::MpAtLeast(n) => who.is_some_and(|m| m.mp_percent() >= u32::from(n)),
            Condition::TpBelow(n) => who.is_some_and(|m| m.tp < n),
            Condition::TpAtLeast(n) => who.is_some_and(|m| m.tp >= n),
            Condition::Has(s) => match who {
                Some(m) => m.has(s),
                None => enemy.is_some_and(|e| e.statuses & s.bit() != 0),
            },
            Condition::Lacks(s) => match who {
                Some(m) => !m.has(s),
                None => enemy.is_some_and(|e| e.statuses & s.bit() == 0),
            },
            Condition::HasTopEnmity => who.is_some_and(|m| m.top_enmity),
            Condition::LacksTopEnmity => who.is_some_and(|m| !m.top_enmity),
            Condition::SkillchainOpen => self.skillchain_open,
            Condition::SkillchainClosed => !self.skillchain_open,
            Condition::BurstOpen => self.burst_open,
            Condition::Uriel => self.uriel,
            Condition::EnemyCasting => enemy.is_some_and(|e| e.casting),
            Condition::EnemyReadying => enemy.is_some_and(|e| e.readying),
            Condition::PartyHasTank => self.party.iter().any(|m| m.alive && m.tanks()),
            Condition::PartyLacksTank => !self.party.iter().any(|m| m.alive && m.tanks()),
            Condition::Unobserved => false,
        }
    }
    /// Candidate targets of a selector: `Some(slot)` a party member, `None`
    /// the enemy.
    fn targets(&self, t: Target) -> Vec<Option<&Member>> {
        let living = |m: &&Member| m.alive && m.reach;
        match t {
            Target::Myself => self
                .me()
                .filter(|m| m.alive)
                .into_iter()
                .map(Some)
                .collect(),
            Target::Enemy => {
                if self.enemy.is_some_and(|e| e.reach) {
                    vec![None]
                } else {
                    vec![]
                }
            }
            Target::Master => self
                .party
                .iter()
                .filter(|m| m.slot == 0)
                .filter(living)
                .map(Some)
                .collect(),
            Target::Party => self.party.iter().filter(living).map(Some).collect(),
            Target::Tank => self
                .party
                .iter()
                .filter(living)
                .filter(|m| m.is_tank())
                .map(Some)
                .collect(),
            Target::Melee => self
                .party
                .iter()
                .filter(living)
                .filter(|m| m.is_melee())
                .map(Some)
                .collect(),
            Target::Caster => self
                .party
                .iter()
                .filter(living)
                .filter(|m| m.is_caster())
                .map(Some)
                .collect(),
            Target::TopEnmity => self
                .party
                .iter()
                .filter(living)
                .filter(|m| m.top_enmity)
                .map(Some)
                .collect(),
            Target::PartyDead => self
                .party
                .iter()
                .filter(|m| !m.alive && m.reach && m.slot != self.actor)
                .map(Some)
                .collect(),
            Target::Unsupported => Vec::new(),
        }
    }
    fn pick_spell(&self, g: &Gambit) -> Option<u16> {
        let pool: &[u16] = match g.select {
            Select::Damage => self.damage_spells,
            Select::Burst => self.burst_spells,
            _ => &g.candidates,
        };
        let mut castable = pool.iter().copied().filter(|s| (self.can_cast)(*s));
        match g.select {
            Select::Specific => castable.next(),
            Select::Highest | Select::Damage | Select::Burst => castable.last(),
            Select::Lowest => castable.next(),
            Select::Unsupported => None,
        }
    }
}

/// The first gambit (in order) whose condition holds for one of its
/// targets and whose action can be taken now: its index and choice.
pub fn evaluate(gambits: &[Gambit], ctx: &Context<'_>) -> Option<(usize, Choice)> {
    for (index, g) in gambits.iter().enumerate() {
        if ctx.level < g.min_level
            || ctx.level > g.max_level
            || !g.observed()
            || !(ctx.ready)(index)
        {
            continue;
        }
        for who in ctx.targets(g.target) {
            if !g.any_of.iter().any(|c| ctx.holds(*c, who)) {
                continue;
            }
            let target = who.map(|m| m.slot);
            let choice = match g.reaction {
                Reaction::Magic => ctx
                    .pick_spell(g)
                    .map(|spell| Choice::Cast { spell, target }),
                Reaction::Ability => g
                    .candidates
                    .first()
                    .copied()
                    .filter(|a| (ctx.can_ability)(*a))
                    .map(|ability| Choice::Ability { ability, target }),
                Reaction::TpMove => g
                    .candidates
                    .first()
                    .copied()
                    .filter(|s| (ctx.can_tp_move)(*s))
                    .map(|skill| Choice::TpMove { skill }),
                Reaction::Unsupported => None,
            };
            if let Some(choice) = choice {
                return Some((index, choice));
            }
        }
    }
    None
}

/// re823: the role presets of a character companion (`trust::Seat`):
/// engine-authored gambits in LandSandBoat's vocabulary, over the spells
/// and abilities of the companion's own job and level (the caller's
/// `can_cast` decides which it may use).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum Preset {
    /// By job: WHM healer, PLD/WAR/RUN tank, BLM/SCH/GEO caster, RDM/BRD/COR support, else melee.
    #[default]
    Auto = 0,
    Healer = 1,
    Tank = 2,
    Melee = 3,
    Caster = 4,
    Support = 5,
}
impl Preset {
    pub const ALL: [Self; 6] = [
        Self::Auto,
        Self::Healer,
        Self::Tank,
        Self::Melee,
        Self::Caster,
        Self::Support,
    ];
    pub fn decode(v: u8) -> Result<Self, String> {
        Self::ALL
            .into_iter()
            .find(|p| *p as u8 == v)
            .ok_or_else(|| "Unknown companion role preset".into())
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "Auto",
            Self::Healer => "Healer",
            Self::Tank => "Tank",
            Self::Melee => "Melee",
            Self::Caster => "Caster",
            Self::Support => "Support",
        }
    }
    /// The preset `Auto` resolves to for `job`.
    pub fn for_job(self, job: crate::jobs::Job) -> Self {
        use crate::jobs::Job::*;
        if self != Self::Auto {
            return self;
        }
        match job {
            WhiteMage => Self::Healer,
            Paladin | Warrior | RuneFencer => Self::Tank,
            BlackMage | Scholar | Geomancer | Summoner => Self::Caster,
            RedMage | Bard | Corsair => Self::Support,
            _ => Self::Melee,
        }
    }
    pub fn role(self) -> Role {
        match self {
            Self::Tank => Role::Tank,
            Self::Healer => Role::Healer,
            Self::Caster => Role::Caster,
            Self::Support => Role::Support,
            Self::Melee | Self::Auto => Role::Melee,
        }
    }
}

const CURES: &str = "1,2,3,4,5,6";
/// The preset's rows, in the trust data's own row syntax.
fn preset_rows(p: Preset) -> &'static [&'static str] {
    match p {
        Preset::Healer => &[
            "0|0|255|PARTY_DEAD|ALWAYS:0|MA|HIGHEST|spell:RAISE|12,13|0",
            "0|0|255|PARTY|HPP_LT:40|MA|HIGHEST|family:CURE|CURES|0",
            "0|0|255|PARTY|STATUS:effect:SLEEP_I|MA|SPECIFIC|spell:CURE|1|0",
            "0|0|255|PARTY|HPP_LT:70|MA|HIGHEST|family:CURE|CURES|0",
            "0|0|255|PARTY|STATUS:effect:PARALYSIS|MA|SPECIFIC|spell:PARALYNA|15|0",
            "0|0|255|PARTY|STATUS:effect:SILENCE|MA|SPECIFIC|spell:SILENA|17|0",
            "0|0|255|PARTY|STATUS:effect:POISON|MA|SPECIFIC|spell:POISONA|14|0",
            "0|0|255|PARTY|STATUS:effect:BLINDNESS|MA|SPECIFIC|spell:BLINDNA|16|0",
            "0|0|255|PARTY|NOT_STATUS:effect:PROTECT|MA|HIGHEST|family:PROTECT|43,44,45,46,47|0",
            "0|0|255|PARTY|NOT_STATUS:effect:SHELL|MA|HIGHEST|family:SHELL|48,49,50,51,52|0",
        ],
        Preset::Tank => &[
            "0|0|255|SELF|NOT_HAS_TOP_ENMITY:0|JA|SPECIFIC|ja:PROVOKE|35|0",
            "0|0|255|SELF|NOT_STATUS:effect:DEFENDER|JA|SPECIFIC|ja:DEFENDER|33|0",
            "0|0|255|PARTY|HPP_LT:50|MA|HIGHEST|family:CURE|CURES|0",
            "0|0|255|SELF|TP_GTE:1000|WS|SPECIFIC|ws:ANY|0|0",
        ],
        Preset::Melee | Preset::Auto => &[
            "0|0|255|SELF|NOT_STATUS:effect:BERSERK|JA|SPECIFIC|ja:BERSERK|31|0",
            "0|0|255|SELF|NOT_STATUS:effect:FOCUS|JA|SPECIFIC|ja:FOCUS|36|0",
            "0|0|255|SELF|TP_GTE:1000|WS|SPECIFIC|ws:ANY|0|0",
        ],
        Preset::Caster => &[
            "0|0|255|TARGET|MB_AVAILABLE:0|MA|MB_ELEMENT|family:NONE|damage|0",
            "0|0|255|SELF|MPP_GTE:30|MA|HIGHEST|family:NONE|damage|0",
        ],
        Preset::Support => &[
            "0|0|255|PARTY|HPP_LT:50|MA|HIGHEST|family:CURE|CURES|0",
            "0|0|255|PARTY|NOT_STATUS:effect:HASTE|MA|SPECIFIC|spell:HASTE|57|0",
            "0|0|255|PARTY|NOT_STATUS:effect:REFRESH|MA|SPECIFIC|spell:REFRESH|109|0",
            "0|0|255|PARTY|NOT_STATUS:effect:PROTECT|MA|HIGHEST|family:PROTECT|43,44,45,46,47|0",
            "0|0|255|PARTY|NOT_STATUS:effect:SHELL|MA|HIGHEST|family:SHELL|48,49,50,51,52|0",
            "0|0|255|SELF|MPP_GTE:50|MA|HIGHEST|family:NONE|damage|0",
            "0|0|255|SELF|TP_GTE:1000|WS|SPECIFIC|ws:ANY|0|0",
        ],
    }
}

/// The gambits of a role preset (the weapon-skill row's id 0 means "the
/// companion's own weapon skill", which the caller resolves).
pub fn preset(p: Preset) -> Vec<Gambit> {
    preset_rows(p)
        .iter()
        .map(|row| {
            let row = row.replace("CURES", CURES);
            let cols: Vec<&str> = row.split('|').collect();
            let mut g = Gambit::parse(&cols).expect("authored preset gambit");
            if g.argument == "ws:ANY" {
                g.candidates = vec![0];
            }
            g
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn member(slot: u8, hp: u16, statuses: u32) -> Member {
        Member {
            slot,
            alive: true,
            reach: true,
            hp,
            hp_max: 100,
            mp: 50,
            mp_max: 100,
            tp: 0,
            statuses,
            top_enmity: false,
            role: Role::Melee,
            job: None,
            chosen_role: false,
        }
    }

    fn rows(lines: &[&str]) -> Vec<Gambit> {
        lines
            .iter()
            .map(|l| Gambit::parse(&l.split('\t').collect::<Vec<_>>()).unwrap())
            .collect()
    }

    #[test]
    fn first_holding_gambit_with_a_castable_action_wins() {
        let gambits = rows(&[
            "0\t0\t255\tPARTY\tHPP_LT:25\tMA\tHIGHEST\tfamily:CURE\t1,2,3,4\t0",
            "1\t0\t255\tPARTY\tSTATUS:effect:POISON\tMA\tSPECIFIC\tspell:POISONA\t14\t0",
            "2\t0\t255\tPARTY\tHPP_LT:75\tMA\tHIGHEST\tfamily:CURE\t1,2,3,4\t0",
            "3\t0\t255\tTARGET\tNOT_STATUS:effect:FLASH\tMA\tSPECIFIC\tspell:FLASH\t112\t60",
        ]);
        let party = [member(0, 90, 0), member(3, 60, Status::Poison.bit())];
        let can = |s: u16| matches!(s, 1 | 2 | 14);
        let no = |_: u16| false;
        let ready = |_: usize| true;
        let ctx = Context {
            actor: 3,
            level: 20,
            party: &party,
            enemy: Some(Enemy {
                hp_percent: 80,
                statuses: 0,
                casting: false,
                readying: false,
                reach: true,
            }),
            skillchain_open: false,
            burst_open: false,
            uriel: false,
            can_cast: &can,
            can_ability: &no,
            can_tp_move: &no,
            ready: &ready,
            damage_spells: &[],
            burst_spells: &[],
        };
        // Poisona (row 1) before the 75 % cure (row 2): the order is the rule.
        assert_eq!(
            evaluate(&gambits, &ctx),
            Some((
                1,
                Choice::Cast {
                    spell: 14,
                    target: Some(3)
                }
            ))
        );
        let party = [member(0, 20, 0), member(3, 60, Status::Poison.bit())];
        let ctx = Context {
            party: &party,
            ..ctx
        };
        // The highest castable cure for the master under 25 %.
        assert_eq!(
            evaluate(&gambits, &ctx),
            Some((
                0,
                Choice::Cast {
                    spell: 2,
                    target: Some(0)
                }
            ))
        );
        // re824: Flash's status is observed (the control field's Flash).
        assert!(gambits[3].observed());
        assert!(
            !rows(&["0\t0\t255\tTARGET\tREADYING_WS:0\tWS\tSPECIFIC\tms:X\t3198\t0"])[0].observed()
        );
        // re830: a monster's readying (READYING_MS) is observed.
        assert!(
            rows(&["0\t0\t255\tTARGET\tREADYING_MS:0\tWS\tSPECIFIC\tms:X\t3198\t0"])[0].observed()
        );
    }

    #[test]
    fn or_groups_level_gates_and_retry() {
        let gambits = rows(&[
            "0\t15\t255\tTARGET\tOR(CASTING_MA:0|READYING_WS:0)\tJA\tSPECIFIC\tja:PROVOKE\t35\t60",
            "1\t5\t255\tSELF\tALWAYS:0\tJA\tSPECIFIC\tja:PROVOKE\t35\t0",
        ]);
        let party = [member(0, 100, 0), member(2, 100, 0)];
        let yes = |_: u16| true;
        let ready = |i: usize| i != 1;
        let ctx = Context {
            actor: 2,
            level: 10,
            party: &party,
            enemy: Some(Enemy {
                hp_percent: 100,
                statuses: 0,
                casting: true,
                readying: false,
                reach: true,
            }),
            skillchain_open: false,
            burst_open: false,
            uriel: false,
            can_cast: &yes,
            can_ability: &yes,
            can_tp_move: &yes,
            ready: &ready,
            damage_spells: &[],
            burst_spells: &[],
        };
        // Level 10: the first gambit is gated (15+), the second is retrying.
        assert_eq!(evaluate(&gambits, &ctx), None);
        let ctx = Context { level: 20, ..ctx };
        assert_eq!(
            evaluate(&gambits, &ctx),
            Some((
                0,
                Choice::Ability {
                    ability: 35,
                    target: None
                }
            ))
        );
    }

    #[test]
    fn a_burst_takes_its_own_elements_and_uriel_blade_waits_for_its_check() {
        let gambits = rows(&[
            "0\t1\t255\tTARGET\tVAL_URIEL_CHECK:0\tMS\tSPECIFIC\tms:URIEL\t238\t0",
            "1\t0\t255\tTARGET\tMB_AVAILABLE:0\tMA\tMB_ELEMENT\tfamily:NONE\tdamage\t0",
            "2\t0\t255\tTARGET\tALWAYS:0\tMA\tHIGHEST\tfamily:NONE\tdamage\t0",
        ]);
        let party = [member(0, 100, 0), member(2, 100, 0)];
        let yes = |_: u16| true;
        let ready = |_: usize| true;
        let ctx = Context {
            actor: 2,
            level: 50,
            party: &party,
            enemy: Some(Enemy {
                hp_percent: 100,
                reach: true,
                ..Default::default()
            }),
            skillchain_open: false,
            burst_open: true,
            uriel: true,
            can_cast: &yes,
            can_ability: &yes,
            can_tp_move: &yes,
            ready: &ready,
            damage_spells: &[159, 144, 164],
            burst_spells: &[144],
        };
        let pick = |ctx: &Context| evaluate(&gambits, ctx).map(|(i, _)| i);
        assert_eq!(pick(&ctx), Some(0));
        let ctx = Context {
            uriel: false,
            ..ctx
        };
        let burst = Choice::Cast {
            spell: 144,
            target: None,
        };
        assert_eq!(evaluate(&gambits, &ctx), Some((1, burst)));
        // A burst none of its spells fits is an ordinary cast.
        let ctx = Context {
            burst_spells: &[],
            ..ctx
        };
        assert_eq!(pick(&ctx), Some(2));
    }

    #[test]
    fn presets_parse_and_resolve_by_job() {
        for p in Preset::ALL {
            assert!(!preset(p).is_empty());
        }
        assert_eq!(
            Preset::Auto.for_job(crate::jobs::Job::WhiteMage),
            Preset::Healer
        );
        assert_eq!(
            Preset::Caster.for_job(crate::jobs::Job::Warrior),
            Preset::Caster
        );
    }
}
