//! re757, re769: what a town resident shows when talked to.
//!
//! LandSandBoat names, for each town NPC, the owned event its talk plays
//! (`player:startEvent(n)`) or the owned message line it prints
//! (`showText`, `messageSpecial` and similar, numbered by the zone's
//! `IDs.lua`). `content/lsb/npc-talk-rules.tsv` is that data (GPL-3.0-or-later,
//! source commit in the header; docs/research/provenance.md re757, re769),
//! per NPC:
//!
//! - its **default action** (the zone's `DefaultActions.lua`: what the NPC
//!   says when no quest or mission has anything for the player), and
//! - its **script rules**: every path of its `onTrigger`, written as data:
//!   a condition over named facts and the path's outcome (an owned event or
//!   line, or a fallback marker: the path shows nothing, is a quest event,
//!   changes state...).
//!
//! The engine evaluates the rules itself ([`Facts`], [`choose`]) against
//! the state it has: the character's nation, ranks, San d'Oria missions,
//! job, level, gil, key items and the clock. Every fact the engine does not
//! keep (LandSandBoat's quests, character variables, fame, the other
//! mission logs) reads as a new character's value, so a resident says what
//! it says to someone who has started nothing; a fact the table cannot name
//! (`(unknown ..)`) never decides a path. A path that falls back, or no
//! path, gives the default action. As LandSandBoat's interaction framework
//! does, a resident with both alternates: the default action first, then
//! its script, and so on.
//!
//! The engine keeps its own rules:
//!
//! - **Only residents.** The table is read for the town residents
//!   (`State::town_residents`, re750). Shopkeepers, mission and quest NPCs,
//!   warp sites and maws keep their own engine paths.
//! - **No quest starts.** An event a quest or mission handler acts on is a
//!   `quest` outcome and never plays (the default action plays instead).
//!   Service menus (sell, send, warp) play as dialogue: no option acts.
//! - **Owned content.** The event is played from the package's events cache
//!   by the viewer's ordinary event playback; the line is the owned zone
//!   message of that number, checked against the retail line LandSandBoat's
//!   `IDs.lua` quotes (`content/npc/talk-lines.tsv`, engine-authored, holds
//!   the owned number where this install numbers a line differently). The
//!   world authority never reads owned bytes: it names the event or the
//!   message and presentation resolves it.
//! - **Presentation only.** Talking to a resident changes no saved state.
use std::sync::OnceLock;

/// The LandSandBoat-derived table (data only).
pub const SOURCE: &str = include_str!("../content/lsb/npc-talk-rules.tsv");
/// The engine-authored owned message numbers of lines this install numbers
/// differently from LandSandBoat (checked against the owned text).
pub const LINES: &str = include_str!("../content/npc/talk-lines.tsv");

/// A named fact a condition reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fact {
    /// `(quest LOG ID)`: a quest's status (0 available, 1 accepted, 2 done).
    Quest,
    QuestDone,
    CharVar,
    LocalVar,
    /// `(ki "NAME")`: a key item by LandSandBoat name.
    KeyItem,
    /// `(mission LOG)`: the log's current mission.
    Mission,
    MissionDone,
    MissionStatus,
    /// `(rank NATION)`.
    Rank,
    Nation,
    Fame,
    FamePoints,
    Job,
    Level,
    Gil,
    NeedZone,
    Title,
    /// The NPC's own entity id.
    Npc,
    Hour,
    Minute,
    Weekday,
    UniqueDay,
    VanaTime,
    SystemTime,
    /// `(random LO HI K)`: one roll per K and talk.
    Random,
    /// re783: `(item ID)`: an item (retail number) in the inventory, the
    /// home storage or the Mog Safe.
    Item,
    /// `(spell ID)`: a spell the main job has learned.
    Spell,
    /// `(skill_rank SKILL)`, `(skill_level SKILL)`: a craft's rank and
    /// level (the engine keeps no crafts: 0).
    SkillRank,
    SkillLevel,
    /// `(effect ID)`: a status effect (none of the town services' effects
    /// is one the engine keeps: absent).
    Effect,
    /// `(mog_house)`: inside the Mog House.
    MogHouse,
    /// `(currency NAME)`: a currency other than gil (the engine keeps none:
    /// 0).
    Currency,
    /// `(bag ID)`: an item (retail number) carried in the bag, not one stored.
    Bag,
    /// `(promathia)`: the Chains of Promathia missions completed
    /// (`crate::cop_missions`; 19 while 5-3 Three Paths is in progress).
    Promathia,
    /// A fact the table does not name.
    Unknown,
}

impl Fact {
    fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "quest" => Self::Quest,
            "quest_done" => Self::QuestDone,
            "charvar" => Self::CharVar,
            "localvar" => Self::LocalVar,
            "ki" => Self::KeyItem,
            "mission" => Self::Mission,
            "mission_done" => Self::MissionDone,
            "mission_status" => Self::MissionStatus,
            "rank" => Self::Rank,
            "nation" => Self::Nation,
            "fame" => Self::Fame,
            "fame_points" => Self::FamePoints,
            "job" => Self::Job,
            "level" => Self::Level,
            "gil" => Self::Gil,
            "need_zone" => Self::NeedZone,
            "title" => Self::Title,
            "npc" => Self::Npc,
            "hour" => Self::Hour,
            "minute" => Self::Minute,
            "weekday" => Self::Weekday,
            "uday" => Self::UniqueDay,
            "vtime" => Self::VanaTime,
            "systime" => Self::SystemTime,
            "random" => Self::Random,
            "item" => Self::Item,
            "spell" => Self::Spell,
            "skill_rank" => Self::SkillRank,
            "skill_level" => Self::SkillLevel,
            "effect" => Self::Effect,
            "mog_house" => Self::MogHouse,
            "currency" => Self::Currency,
            "bag" => Self::Bag,
            "promathia" => Self::Promathia,
            "unknown" => Self::Unknown,
            _ => return None,
        })
    }
}

/// An operator of a condition.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    And,
    Or,
    Not,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Neg,
    /// `(bit MASK POS)`: whether bit POS of MASK is set.
    Bit,
    /// `(full MASK LEN)`: whether the low LEN bits of MASK are all set.
    Full,
    /// `(bits MASK LEN)`: how many of the low LEN bits of MASK are set.
    Bits,
    /// re783: `(floor a)` `(ceil a)` `(abs a)` `(min a b)` `(max a b)`,
    /// LandSandBoat's `math` helpers.
    Floor,
    Ceil,
    Abs,
    Min,
    Max,
    /// `(band a b)` `(bor a b)` `(lshift a b)` `(rshift a b)`: its `bit`
    /// helpers on integers.
    Band,
    Bor,
    Lshift,
    Rshift,
    /// `(if c a b)`: `a` when `c` holds, else `b` (a value merged from an
    /// `if` inside a loop).
    If,
}

impl Op {
    fn parse(name: &str) -> Option<(Self, usize)> {
        Some(match name {
            "and" => (Self::And, 0),
            "or" => (Self::Or, 0),
            "not" => (Self::Not, 1),
            "==" => (Self::Eq, 2),
            "~=" => (Self::Ne, 2),
            "<" => (Self::Lt, 2),
            "<=" => (Self::Le, 2),
            ">" => (Self::Gt, 2),
            ">=" => (Self::Ge, 2),
            "+" => (Self::Add, 2),
            "-" => (Self::Sub, 2),
            "*" => (Self::Mul, 2),
            "/" => (Self::Div, 2),
            "%" => (Self::Mod, 2),
            "neg" => (Self::Neg, 1),
            "bit" => (Self::Bit, 2),
            "full" => (Self::Full, 2),
            "bits" => (Self::Bits, 2),
            "floor" => (Self::Floor, 1),
            "ceil" => (Self::Ceil, 1),
            "abs" => (Self::Abs, 1),
            "min" => (Self::Min, 2),
            "max" => (Self::Max, 2),
            "band" => (Self::Band, 2),
            "bor" => (Self::Bor, 2),
            "lshift" => (Self::Lshift, 2),
            "rshift" => (Self::Rshift, 2),
            "if" => (Self::If, 3),
            _ => return None,
        })
    }
}

/// A condition or event parameter (data, prefix form in the table).
#[derive(Clone, Debug, PartialEq)]
pub enum Expr {
    Num(f64),
    Bool(bool),
    Nil,
    Str(&'static str),
    Fact(Fact, Vec<Expr>),
    Op(Op, Vec<Expr>),
}

fn tokens(text: &'static str) -> Result<Vec<&'static str>, String> {
    let mut out = Vec::new();
    let b = text.as_bytes();
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b' ' => i += 1,
            b'(' | b')' => {
                out.push(&text[i..i + 1]);
                i += 1;
            }
            b'"' => {
                let end = text[i + 1..]
                    .find('"')
                    .ok_or_else(|| format!("unterminated string: {text}"))?;
                out.push(&text[i..i + end + 2]);
                i += end + 2;
            }
            _ => {
                let end = text[i..].find([' ', '(', ')']).map_or(b.len(), |e| i + e);
                out.push(&text[i..end]);
                i = end;
            }
        }
    }
    Ok(out)
}

fn parse_expr(toks: &[&'static str], at: &mut usize) -> Result<Expr, String> {
    let t = *toks.get(*at).ok_or("expression ends early")?;
    *at += 1;
    match t {
        "(" => {
            let head = *toks.get(*at).ok_or("empty form")?;
            *at += 1;
            let mut args = Vec::new();
            while toks.get(*at) != Some(&")") {
                if *at >= toks.len() {
                    return Err("unclosed form".into());
                }
                args.push(parse_expr(toks, at)?);
            }
            *at += 1;
            if let Some((op, n)) = Op::parse(head) {
                if (n != 0 && args.len() != n) || (n == 0 && args.len() < 2) {
                    return Err(format!("{head} takes {n} arguments"));
                }
                Ok(Expr::Op(op, args))
            } else if let Some(f) = Fact::parse(head) {
                Ok(Expr::Fact(f, args))
            } else {
                Err(format!("unknown form {head}"))
            }
        }
        ")" => Err("unexpected )".into()),
        "#t" => Ok(Expr::Bool(true)),
        "#f" => Ok(Expr::Bool(false)),
        "nil" => Ok(Expr::Nil),
        s if s.starts_with('"') => Ok(Expr::Str(&s[1..s.len() - 1])),
        n => n
            .parse()
            .map(Expr::Num)
            .map_err(|_| format!("bad atom {n}")),
    }
}

/// Parses one prefix-form expression.
pub fn parse(text: &'static str) -> Result<Expr, String> {
    let toks = tokens(text)?;
    let mut at = 0;
    let e = parse_expr(&toks, &mut at)?;
    if at != toks.len() {
        return Err(format!("trailing tokens: {text}"));
    }
    Ok(e)
}

/// What a resident shows.
#[derive(Clone, Debug, PartialEq)]
pub enum Talk {
    /// Owned event `event` of the resident's zone with its parameters.
    Event { event: u16, params: Vec<Expr> },
    /// Owned message `message` of the resident's zone.
    Text { message: u32 },
}

/// A playable outcome.
#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    pub talk: Talk,
    /// The retail line LandSandBoat quotes for a text choice: the line of
    /// LandSandBoat's number less `offset`.
    pub retail: &'static str,
    /// A text choice's offset from its quoted line (`ID.text.X + offset`).
    pub offset: u32,
}

/// A path's outcome.
#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    Play(Choice),
    /// The path shows nothing the engine plays (`none`, `quest`, `state`,
    /// `multi`, `param`, `placeholder`): the default action instead.
    Fallback(&'static str),
}

/// One path of a script.
#[derive(Clone, Debug, PartialEq)]
pub struct Rule {
    pub cond: Expr,
    pub outcome: Outcome,
}

/// re783: one playable action of a quest or mission container section
/// naming the NPC (`scripts/quests`, `scripts/missions`): the section's
/// check and the handler path's condition, and the action's priority
/// (LandSandBoat's `Action.Priority`: messages 50, events 100,
/// `replaceDefault` 20; a progress event, 1000, is a quest step and never
/// in the table).
#[derive(Clone, Debug, PartialEq)]
pub struct QuestRule {
    pub cond: Expr,
    pub choice: Choice,
    pub prio: u16,
}

/// The priority of a zone's default action.
pub const DEFAULT_PRIORITY: u16 = 10;

/// One NPC's talk.
#[derive(Clone, Debug, PartialEq)]
pub struct Script {
    pub lsb_id: u32,
    pub zone: u16,
    pub script: &'static str,
    /// The default action (`DefaultActions.lua`), when playable.
    pub default: Option<Choice>,
    /// re783: the container actions naming the NPC.
    pub quest: Vec<QuestRule>,
    /// The `onTrigger` paths (none when the NPC has no readable script).
    pub rules: Vec<Rule>,
}

impl Script {
    /// Every playable choice (the default first, then the containers', then
    /// the script's).
    pub fn choices(&self) -> impl Iterator<Item = &Choice> {
        self.default
            .iter()
            .chain(self.quest.iter().map(|q| &q.choice))
            .chain(self.rules.iter().filter_map(|r| match &r.outcome {
                Outcome::Play(c) => Some(c),
                Outcome::Fallback(_) => None,
            }))
    }
    /// Whether the resident alternates between its framework action (a
    /// container's or the default) and its script.
    pub fn alternates(&self) -> bool {
        (self.default.is_some() || !self.quest.is_empty()) && !self.rules.is_empty()
    }
}

fn parse_lines(text: &str) -> Result<Vec<(u32, u32)>, String> {
    let mut out = Vec::new();
    for line in text
        .lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty())
    {
        let f: Vec<&str> = line.split('\t').collect();
        let [zone, lsb, owned, ..] = f[..] else {
            return Err(format!("talk-lines row: {line}"));
        };
        let zone: u32 = zone
            .parse()
            .map_err(|_| format!("talk-lines zone: {line}"))?;
        let lsb: u32 = lsb
            .parse()
            .map_err(|_| format!("talk-lines number: {line}"))?;
        let owned: u32 = owned
            .parse()
            .map_err(|_| format!("talk-lines owned: {line}"))?;
        out.push((zone << 16 | lsb, owned));
    }
    Ok(out)
}

fn parse_choice(
    f: &[&'static str],
    zone: u16,
    lines: &[(u32, u32)],
    line: &str,
) -> Result<Outcome, String> {
    let (kind, number, extra, retail) = (f[7], f[8], f[9], f[10]);
    Ok(match kind {
        "event" => {
            let event: u16 = number.parse().map_err(|_| format!("event: {line}"))?;
            let mut params = Vec::new();
            if extra != "-" {
                // Parameters are top-level expressions separated by commas.
                let mut depth = 0i32;
                let mut start = 0;
                for (i, c) in extra.char_indices() {
                    match c {
                        '(' => depth += 1,
                        ')' => depth -= 1,
                        ',' if depth == 0 => {
                            params.push(parse(&extra[start..i])?);
                            start = i + 1;
                        }
                        _ => {}
                    }
                }
                params.push(parse(&extra[start..])?);
            }
            if params.len() > 8 {
                return Err(format!("params: {line}"));
            }
            Outcome::Play(Choice {
                talk: Talk::Event { event, params },
                retail: "",
                offset: 0,
            })
        }
        "text" => {
            let number: u32 = number.parse().map_err(|_| format!("number: {line}"))?;
            let key = u32::from(zone) << 16 | number;
            let message = lines
                .iter()
                .find(|(k, _)| *k == key)
                .map_or(number, |(_, owned)| *owned);
            let offset = match extra.split_once('+') {
                Some((_, k)) => k.parse().map_err(|_| format!("offset: {line}"))?,
                None => 0,
            };
            Outcome::Play(Choice {
                talk: Talk::Text { message },
                retail,
                offset,
            })
        }
        "none" | "quest" | "state" | "multi" | "param" | "placeholder" => Outcome::Fallback(kind),
        _ => return Err(format!("kind: {line}")),
    })
}

fn parse_table(text: &'static str, lines: &[(u32, u32)]) -> Result<Vec<Script>, String> {
    let mut out: Vec<Script> = Vec::new();
    for line in text
        .lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty())
    {
        let f: Vec<&'static str> = line.split('\t').collect();
        if f.len() != 11 {
            return Err(format!("npc-talk-rules row needs 11 columns: {line}"));
        }
        let lsb_id = u32::from_str_radix(f[0], 16).map_err(|_| format!("id: {line}"))?;
        let zone: u16 = f[1].parse().map_err(|_| format!("zone: {line}"))?;
        if lsb_id >> 12 != 0x1000 | u32::from(zone) {
            return Err(format!("npc-talk-rules identity: {line}"));
        }
        if out.last().is_none_or(|s| s.lsb_id != lsb_id) {
            if out.last().is_some_and(|s| s.lsb_id > lsb_id) {
                return Err(format!("npc-talk-rules order: {line}"));
            }
            out.push(Script {
                lsb_id,
                zone,
                script: f[2],
                default: None,
                quest: Vec::new(),
                rules: Vec::new(),
            });
        }
        let script = out.last_mut().expect("pushed");
        let outcome = parse_choice(&f, zone, lines, line)?;
        match f[3] {
            "default" => {
                if script.default.is_some() || !script.rules.is_empty() || !script.quest.is_empty()
                {
                    return Err(format!("default row order: {line}"));
                }
                script.default = match outcome {
                    Outcome::Play(c) => Some(c),
                    Outcome::Fallback(_) => None,
                };
            }
            "script" => {
                let path: usize = f[4].parse().map_err(|_| format!("path: {line}"))?;
                if path != script.rules.len() {
                    return Err(format!("path order: {line}"));
                }
                script.rules.push(Rule {
                    cond: parse(f[6])?,
                    outcome,
                });
            }
            "quest" => {
                let path: usize = f[4].parse().map_err(|_| format!("path: {line}"))?;
                if path != script.quest.len() || !script.rules.is_empty() {
                    return Err(format!("quest row order: {line}"));
                }
                let prio: u16 = f[5].parse().map_err(|_| format!("priority: {line}"))?;
                let Outcome::Play(choice) = outcome else {
                    return Err(format!("quest row not playable: {line}"));
                };
                script.quest.push(QuestRule {
                    cond: parse(f[6])?,
                    choice,
                    prio,
                });
            }
            _ => return Err(format!("source: {line}")),
        }
    }
    Ok(out)
}

/// Every NPC's talk.
pub fn scripts() -> &'static [Script] {
    static ROWS: OnceLock<Vec<Script>> = OnceLock::new();
    ROWS.get_or_init(|| {
        let lines = parse_lines(LINES).expect("valid talk-lines table");
        parse_table(SOURCE, &lines).expect("valid npc-talk-rules table")
    })
}

/// The item numbers (256 and up) among the parameters of the residents'
/// events, those a condition chooses included. A few are other large
/// numbers; the name such a one gets is never shown.
pub fn message_items() -> Vec<u32> {
    fn numbers(e: &Expr, out: &mut Vec<u32>) {
        match e {
            Expr::Num(n) if n.fract() == 0. && (256. ..65536.).contains(n) => out.push(*n as u32),
            Expr::Fact(_, parts) | Expr::Op(_, parts) => {
                parts.iter().for_each(|p| numbers(p, out));
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    for choice in scripts().iter().flat_map(Script::choices) {
        if let Talk::Event { params, .. } = &choice.talk {
            params.iter().for_each(|p| numbers(p, &mut out));
        }
    }
    out
}

/// The talk of LandSandBoat entity `lsb_id`.
pub fn by_lsb_id(lsb_id: u32) -> Option<&'static Script> {
    let rows = scripts();
    rows.binary_search_by_key(&lsb_id, |r| r.lsb_id)
        .ok()
        .map(|i| &rows[i])
}

/// What owned entity `id` (a town NPC of `lsb_npcs`) shows when talked to.
pub fn talk(id: u32) -> Option<&'static Script> {
    by_lsb_id(crate::lsb_npcs::row(id)?.lsb_id)
}

/// The engine's state as LandSandBoat's facts. Every fact not here reads as
/// a new character's value.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Facts {
    /// 0 San d'Oria, 1 Bastok, 2 Windurst.
    pub nation: u8,
    /// Each nation's rank (1-10).
    pub ranks: [u8; 3],
    /// The San d'Oria log's current mission (LandSandBoat number; 65535
    /// none).
    pub sandoria_mission: u16,
    /// The San d'Oria missions completed (bit = LandSandBoat number).
    pub sandoria_done: u32,
    /// Main job (retail number; 0 none) and its level.
    pub job: u8,
    pub level: u8,
    pub gil: u32,
    /// The key items held, by LandSandBoat name.
    pub key_items: Vec<String>,
    /// Vana'diel minutes on the engine clock.
    pub minutes: u64,
    /// The NPC's entity id.
    pub npc: u32,
    /// The seed of this talk's random rolls.
    pub roll: u64,
    /// re783: this talk's serial (LandSandBoat cycles through equal
    /// container actions talk by talk).
    pub talk: u64,
    /// The items held (retail numbers): inventory, home storage, Mog Safe.
    pub items: Vec<u32>,
    /// The items in the bag alone.
    pub bag: Vec<u32>,
    /// The Chains of Promathia missions completed.
    pub promathia: u8,
    /// The main job's learned spells (retail numbers).
    pub spells: Vec<u16>,
    /// Inside the Mog House.
    pub mog_house: bool,
    /// re847: the titles held (`crate::titles::shown`).
    pub titles: crate::titles::Titles,
    /// Fame and quest statuses (`crate::quest_log`).
    pub quest_log: crate::quest_log::Ledger,
}

/// A new character's current mission of a log LandSandBoat keeps and the
/// engine does not (LandSandBoat's character defaults: Aht Urhgan and Wings
/// of the Goddess 0, Chains of Promathia 101, every other log none).
fn fresh_mission(log: i64) -> f64 {
    match log {
        4 | 5 => 0.,
        6 => 101.,
        _ => 65535.,
    }
}

/// An engine key item's LandSandBoat name (`MapOfNorg` -> `MAP_OF_NORG`).
pub fn key_item_name(k: crate::key_items::KeyItem) -> String {
    let mut out = String::new();
    for (i, c) in format!("{k:?}").chars().enumerate() {
        if c.is_ascii_uppercase() && i > 0 {
            out.push('_');
        }
        out.push(c.to_ascii_uppercase());
    }
    out
}

/// A value of an expression (three-valued: `Unknown` neither holds nor
/// fails).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Value {
    Num(f64),
    Bool(bool),
    Nil,
    Str(&'static str),
    Unknown,
}

impl Value {
    /// Lua truth (nil and false fail; everything else holds); `None`
    /// unknown.
    pub fn truth(self) -> Option<bool> {
        match self {
            Self::Unknown => None,
            Self::Nil | Self::Bool(false) => Some(false),
            _ => Some(true),
        }
    }
    fn num(self) -> Option<f64> {
        match self {
            Self::Num(n) => Some(n),
            _ => None,
        }
    }
}

fn mix(a: u64, b: u64) -> u64 {
    // splitmix64 of the pair.
    let mut z = a ^ b.wrapping_mul(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// Evaluates `e` against `facts`.
pub fn eval(e: &Expr, facts: &Facts) -> Value {
    use Value::*;
    let num = |e: &Expr| eval(e, facts).num();
    let arg = |args: &[Expr], i: usize| args.get(i).and_then(num).map(|n| n as i64);
    match e {
        Expr::Num(n) => Num(*n),
        Expr::Bool(b) => Bool(*b),
        Expr::Nil => Nil,
        Expr::Str(s) => Str(s),
        Expr::Fact(f, args) => match f {
            // The quest ledger (`crate::quest_log`): a quest the engine
            // does not carry reads as a new character's.
            Fact::Quest => match (arg(args, 0), arg(args, 1)) {
                (Some(log), Some(id)) if (0..256).contains(&log) && (0..65536).contains(&id) => {
                    Num(f64::from(facts.quest_log.status(log as u8, id as u16) as u8))
                }
                _ => Num(0.),
            },
            Fact::FamePoints => match arg(args, 0) {
                Some(area) if (0..256).contains(&area) => {
                    Num(f64::from(facts.quest_log.fame_points(area as u8)))
                }
                _ => Num(0.),
            },
            Fact::CharVar | Fact::LocalVar => Num(0.),
            // re783: the San d'Oria log's status inside a mission is not
            // kept in LandSandBoat's terms (unknown); a new character's is 0.
            Fact::MissionStatus => match arg(args, 0) {
                Some(0) if facts.sandoria_mission != u16::MAX => Unknown,
                Some(_) => Num(0.),
                None => Unknown,
            },
            Fact::Item => match arg(args, 0) {
                Some(id) => Bool(facts.items.iter().any(|i| i64::from(*i) == id)),
                None => Unknown,
            },
            Fact::Spell => match arg(args, 0) {
                Some(id) => Bool(facts.spells.iter().any(|i| i64::from(*i) == id)),
                None => Unknown,
            },
            Fact::SkillRank | Fact::SkillLevel | Fact::Currency => Num(0.),
            Fact::Effect => Bool(false),
            Fact::MogHouse => Bool(facts.mog_house),
            Fact::Bag => match arg(args, 0) {
                Some(id) => Bool(facts.bag.iter().any(|i| i64::from(*i) == id)),
                None => Unknown,
            },
            Fact::Promathia => Num(f64::from(facts.promathia)),
            Fact::QuestDone => match (arg(args, 0), arg(args, 1)) {
                (Some(log), Some(id)) if (0..256).contains(&log) && (0..65536).contains(&id) => {
                    Bool(
                        facts.quest_log.status(log as u8, id as u16)
                            == crate::quest_log::Status::Completed,
                    )
                }
                _ => Bool(false),
            },
            Fact::NeedZone => Bool(false),
            // re847: a title held (the title changers' masks).
            Fact::Title => match arg(args, 0) {
                Some(id) => Bool(u16::try_from(id).is_ok_and(|id| facts.titles.has(id))),
                None => Unknown,
            },
            Fact::KeyItem => match args.first() {
                Some(Expr::Str(name)) => Bool(facts.key_items.iter().any(|k| k.as_str() == *name)),
                _ => Unknown,
            },
            Fact::Mission => match arg(args, 0) {
                Some(0) => Num(f64::from(facts.sandoria_mission)),
                Some(log) => Num(fresh_mission(log)),
                None => Unknown,
            },
            Fact::MissionDone => match (arg(args, 0), arg(args, 1)) {
                (Some(0), Some(id)) if (0..32).contains(&id) => {
                    Bool(facts.sandoria_done & (1 << id) != 0)
                }
                (Some(_), Some(_)) => Bool(false),
                _ => Unknown,
            },
            Fact::Rank => match arg(args, 0) {
                Some(n @ 0..=2) => Num(f64::from(facts.ranks[n as usize])),
                _ => Unknown,
            },
            Fact::Nation => Num(f64::from(facts.nation)),
            // The fame level of the area (1 with no fame).
            Fact::Fame => match arg(args, 0) {
                Some(area) if (0..256).contains(&area) => {
                    Num(f64::from(facts.quest_log.fame_level(area as u8)))
                }
                _ => Num(1.),
            },
            Fact::Job => Num(f64::from(facts.job)),
            Fact::Level => Num(f64::from(facts.level)),
            Fact::Gil => Num(f64::from(facts.gil)),
            Fact::Npc => Num(f64::from(facts.npc)),
            Fact::Hour => Num((facts.minutes % 1440 / 60) as f64),
            Fact::Minute => Num((facts.minutes % 60) as f64),
            Fact::Weekday => Num((facts.minutes / 1440 % 8) as f64),
            Fact::UniqueDay => Num((facts.minutes / 1440) as f64),
            Fact::VanaTime | Fact::SystemTime => Num((facts.minutes * 60) as f64),
            Fact::Random => match (arg(args, 0), arg(args, 1), arg(args, 2)) {
                (Some(lo), Some(hi), Some(k)) if hi >= lo => {
                    let span = (hi - lo + 1) as u64;
                    Num((lo + (mix(facts.roll, k as u64) % span) as i64) as f64)
                }
                _ => Unknown,
            },
            Fact::Unknown => Unknown,
        },
        Expr::Op(op, args) => {
            let a = || eval(&args[0], facts);
            let b = || eval(&args[1], facts);
            match op {
                Op::And => {
                    // Lua `and`, three-valued: the first failing operand
                    // ends it; an unknown before a sure failure still fails.
                    let mut unknown = false;
                    let mut last = Bool(true);
                    for x in args {
                        let v = eval(x, facts);
                        match v.truth() {
                            Some(false) => return if unknown { Bool(false) } else { v },
                            Some(true) => last = v,
                            None => unknown = true,
                        }
                    }
                    if unknown {
                        Unknown
                    } else {
                        last
                    }
                }
                Op::Or => {
                    let mut unknown = false;
                    let mut last = Bool(false);
                    for x in args {
                        let v = eval(x, facts);
                        match v.truth() {
                            Some(true) => return if unknown { Bool(true) } else { v },
                            Some(false) => last = v,
                            None => unknown = true,
                        }
                    }
                    if unknown {
                        Unknown
                    } else {
                        last
                    }
                }
                Op::Not => a().truth().map_or(Unknown, |t| Bool(!t)),
                Op::If => match a().truth() {
                    Some(true) => b(),
                    Some(false) => eval(&args[2], facts),
                    None => Unknown,
                },
                Op::Floor | Op::Ceil | Op::Abs => a().num().map_or(Unknown, |x| {
                    Num(match op {
                        Op::Floor => x.floor(),
                        Op::Ceil => x.ceil(),
                        _ => x.abs(),
                    })
                }),
                Op::Min | Op::Max => match (a().num(), b().num()) {
                    (Some(x), Some(y)) => Num(if *op == Op::Min { x.min(y) } else { x.max(y) }),
                    _ => Unknown,
                },
                Op::Band | Op::Bor | Op::Lshift | Op::Rshift => match (a().num(), b().num()) {
                    (Some(x), Some(y)) => {
                        // LuaJIT's `bit`: 32-bit operands, shift counts
                        // modulo 32, a signed 32-bit result.
                        let (x, y) = (x as i64 as u32, y as i64 as u32);
                        Num(f64::from(match op {
                            Op::Band => x & y,
                            Op::Bor => x | y,
                            Op::Lshift => x << (y & 31),
                            _ => x >> (y & 31),
                        } as i32))
                    }
                    _ => Unknown,
                },
                Op::Eq | Op::Ne => {
                    let (x, y) = (a(), b());
                    if x == Unknown || y == Unknown {
                        return Unknown;
                    }
                    let same = x == y;
                    Bool(if *op == Op::Eq { same } else { !same })
                }
                Op::Lt | Op::Le | Op::Gt | Op::Ge => match (a().num(), b().num()) {
                    (Some(x), Some(y)) => Bool(match op {
                        Op::Lt => x < y,
                        Op::Le => x <= y,
                        Op::Gt => x > y,
                        _ => x >= y,
                    }),
                    _ => Unknown,
                },
                Op::Add | Op::Sub | Op::Mul | Op::Div | Op::Mod => match (a().num(), b().num()) {
                    (Some(x), Some(y)) => Num(match op {
                        Op::Add => x + y,
                        Op::Sub => x - y,
                        Op::Mul => x * y,
                        Op::Div => x / y,
                        _ => x - (x / y).floor() * y,
                    }),
                    _ => Unknown,
                },
                Op::Neg => a().num().map_or(Unknown, |x| Num(-x)),
                Op::Bit | Op::Full | Op::Bits => match (a().num(), b().num()) {
                    (Some(m), Some(n)) if (0. ..64.).contains(&n) => {
                        let (m, n) = (m as i64 as u64, n as u32);
                        match op {
                            Op::Bit => Bool(m >> n & 1 != 0),
                            Op::Full => {
                                let full = if n == 0 { 0 } else { u64::MAX >> (64 - n) };
                                Bool(m & full == full)
                            }
                            _ => {
                                let low = if n == 0 {
                                    0
                                } else {
                                    m & (u64::MAX >> (64 - n))
                                };
                                Num(f64::from(low.count_ones()))
                            }
                        }
                    }
                    _ => Unknown,
                },
            }
        }
    }
}

/// The script's path that holds for `facts`, when it plays something.
pub fn script_choice<'a>(script: &'a Script, facts: &Facts) -> Option<&'a Choice> {
    let rule = script
        .rules
        .iter()
        .find(|r| eval(&r.cond, facts).truth() == Some(true))?;
    match &rule.outcome {
        Outcome::Play(c) => Some(c),
        Outcome::Fallback(_) => None,
    }
}

/// re783: the interaction framework's action for `facts`: of the holding
/// container actions, those of the highest priority (one per talk in turn),
/// else the default action.
pub fn framework_choice<'a>(script: &'a Script, facts: &Facts) -> Option<&'a Choice> {
    let holding: Vec<&QuestRule> = script
        .quest
        .iter()
        .filter(|q| eval(&q.cond, facts).truth() == Some(true))
        .collect();
    match holding.iter().map(|q| q.prio).max() {
        Some(top) => {
            let ties: Vec<&QuestRule> = holding.into_iter().filter(|q| q.prio == top).collect();
            Some(&ties[(facts.talk % ties.len() as u64) as usize].choice)
        }
        None => script.default.as_ref(),
    }
}

/// What the resident shows for `facts`. `script_turn`: this talk is the
/// script's turn of an alternating resident (`Script::alternates`); a
/// script that plays nothing gives the framework action (a container's or
/// the default).
pub fn choose<'a>(script: &'a Script, facts: &Facts, script_turn: bool) -> Option<&'a Choice> {
    let framework = framework_choice(script, facts);
    if framework.is_some() && !(script_turn && script.alternates()) {
        return framework;
    }
    script_choice(script, facts).or(framework)
}

/// The event parameters of `talk` for `facts`.
pub fn params(talk: &Talk, facts: &Facts) -> [i32; 8] {
    let mut out = [0; 8];
    if let Talk::Event { params, .. } = talk {
        for (o, p) in out.iter_mut().zip(params) {
            *o = match eval(p, facts) {
                Value::Num(n) => n.clamp(f64::from(i32::MIN), f64::from(i32::MAX)) as i32,
                Value::Bool(b) => i32::from(b),
                _ => 0,
            };
        }
    }
    out
}

/// What presentation shows for one talk.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Show {
    /// Play owned event `event` with these parameters.
    Event { event: u16, params: [i32; 8] },
    /// Play owned event `event` of the zone's second event table `table`
    /// (Aht Urhgan Whitegate's 1000: LandSandBoat's `text_table = 0`).
    TableEvent {
        table: u16,
        event: u16,
        params: [i32; 8],
    },
    /// Show owned message `message` as the resident's line.
    Text { message: u32 },
}

/// One talk to a resident (`State::resident_talk`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cue {
    pub zone: u16,
    pub actor: u32,
    pub show: Show,
    /// Presentation shows each serial once.
    pub serial: u64,
}

/// The cue for talking to `actor` of `zone` with `choice` and the host's
/// facts.
pub fn cue(choice: &Choice, zone: u16, actor: u32, facts: &Facts, serial: u64) -> Cue {
    let show = match &choice.talk {
        Talk::Event { event, .. } => Show::Event {
            event: *event,
            params: params(&choice.talk, facts),
        },
        Talk::Text { message } => Show::Text { message: *message },
    };
    Cue {
        zone,
        actor,
        show,
        serial,
    }
}

/// The retail line LandSandBoat quotes for owned message `message` of
/// resident `actor`'s talk, and the choice's offset from it: the text
/// [`resolve_line`] checks the owned line against. `None` when the actor
/// has no such text choice or LandSandBoat quotes nothing for it.
pub fn quote(actor: u32, message: u32) -> Option<(&'static str, u32)> {
    let said = talk(actor).and_then(|t| {
        t.choices().find_map(|c| match c.talk {
            Talk::Text { message: m } if m == message && !c.retail.trim().is_empty() => {
                Some((c.retail, c.offset))
            }
            _ => None,
        })
    });
    // An object that calls a quest's monsters.
    said.or_else(|| crate::quest_log::call_quote(actor, message))
        .or_else(|| {
            use crate::nation_events::{DELKFUTT_DOORS, DELKFUTT_SHUT};
            (DELKFUTT_DOORS.contains(&actor) && message == DELKFUTT_SHUT.0)
                .then_some((DELKFUTT_SHUT.1, 0))
        })
}

/// Where the owned line of a talk is on this install ([`resolve_line`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Line {
    /// The line of that number is the quoted one.
    Verified(u32),
    /// The quoted line is another number's (a later client renumbered the
    /// zone's messages): this number, the quote's line plus the offset.
    Moved(u32),
    /// Nothing to check it against (no quote, or one too short), or the
    /// quoted line stands as near on either side: shown as numbered.
    Unchecked(u32),
    /// The quoted line is not near that number: not shown.
    Missing,
}

/// How far from its number a quoted line is looked for.
pub const LINE_WINDOW: u32 = 200;

/// The letters of a text, lower case: what a quote and a line are compared
/// by (punctuation, spacing and control codes differ between the two).
fn letters(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_ascii_alphabetic())
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

/// A quote's letters split at its placeholders (`<player>`, `[item]`,
/// `%s`, `#`): the pieces a line must hold in order, any text standing
/// where a placeholder does.
fn pieces(quote: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    let mut chars = quote.chars().peekable();
    while let Some(c) = chars.next() {
        let close = match c {
            '<' => Some('>'),
            '[' => Some(']'),
            '%' | '#' => None,
            c => {
                if c.is_ascii_alphabetic() {
                    out.last_mut().expect("one").push(c.to_ascii_lowercase());
                }
                continue;
            }
        };
        match close {
            Some(close) => {
                for c in chars.by_ref() {
                    if c == close {
                        break;
                    }
                }
            }
            None => while chars.next_if(|c| c.is_ascii_alphanumeric()).is_some() {},
        }
        out.push(String::new());
    }
    out
}

/// Whether a line's letters are a quote's [`pieces`]: the first piece
/// starts it, the last ends it, the others stand between in order.
fn whole_match(pieces: &[String], line: &str) -> bool {
    let (first, last) = (&pieces[0], &pieces[pieces.len() - 1]);
    if pieces.len() == 1 {
        return line == first.as_str();
    }
    let Some(mut rest) = line.strip_prefix(first.as_str()) else {
        return false;
    };
    for piece in &pieces[1..pieces.len() - 1] {
        let Some(at) = rest.find(piece.as_str()) else {
            return false;
        };
        rest = &rest[at + piece.len()..];
    }
    rest.ends_with(last.as_str())
}

/// Where owned message `message` (LandSandBoat's quoted line plus `offset`,
/// [`quote`]) is on this install: `line(n)` gives owned message `n` as
/// shown (`None` past the zone's last). The whole quote is compared, by its
/// letters, any text standing for a placeholder: a zone may hold lines that
/// differ only late (Northern San d'Oria's two guide lines). The line of
/// that number is kept when it is the quoted one; else the nearest line
/// within [`LINE_WINDOW`] that is gives the number. When the nearest two
/// stand as far on either side the number is kept, unchecked; when none is
/// near, the line is [`Line::Missing`].
pub fn resolve_line(
    message: u32,
    quote: Option<(&str, u32)>,
    line: &dyn Fn(u32) -> Option<String>,
) -> Line {
    let Some((retail, offset)) = quote else {
        return Line::Unchecked(message);
    };
    let pieces = pieces(retail);
    let known = pieces.iter().map(String::len).sum::<usize>();
    let Some(base) = message.checked_sub(offset).filter(|_| known >= 5) else {
        return Line::Unchecked(message);
    };
    let matches = |n: Option<u32>| {
        n.and_then(line)
            .is_some_and(|text| whole_match(&pieces, &letters(&text)))
    };
    if matches(Some(base)) {
        return Line::Verified(message);
    }
    for d in 1..LINE_WINDOW {
        let (below, above) = (base.checked_sub(d), base.checked_add(d));
        match (matches(below), matches(above)) {
            (true, true) => return Line::Unchecked(message),
            (true, false) => return Line::Moved(below.expect("matched") + offset),
            (false, true) => return Line::Moved(above.expect("matched") + offset),
            (false, false) => {}
        }
    }
    Line::Missing
}

/// The engine's page for a resident while presentation resolves the owned
/// content (and where it cannot: no events cache).
pub fn page(name: &str) -> String {
    format!("{name} looks at you.")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fresh(npc: u32) -> Facts {
        Facts {
            ranks: [1; 3],
            sandoria_mission: 65535,
            job: 1,
            level: 1,
            minutes: 480,
            npc,
            ..Facts::default()
        }
    }

    #[test]
    fn table_parses_sorted_with_town_identities() {
        let rows = scripts();
        assert!(rows.len() > 1000, "{}", rows.len());
        assert!(rows.windows(2).all(|w| w[0].lsb_id < w[1].lsb_id));
        for r in rows {
            // Every row is an npc-list row (the id map may leave it unplaced),
            // and every NPC has something to play.
            let id = format!("\n{:08x}\t", r.lsb_id);
            assert!(crate::lsb_npcs::SOURCE.contains(&id), "{}", r.script);
            assert!(r.choices().next().is_some(), "{}", r.script);
        }
        // Southern San d'Oria: Ailevia's event 615 (the guide who knows the
        // city's streets).
        let ailevia = rows
            .iter()
            .find(|r| r.zone == 230 && r.script == "Ailevia")
            .unwrap();
        let c = choose(ailevia, &fresh(0x010e_607e), false).unwrap();
        assert_eq!(
            c.talk,
            Talk::Event {
                event: 615,
                params: vec![]
            }
        );
    }

    #[test]
    fn expressions_parse_and_evaluate_three_valued() {
        let f = fresh(7);
        let v = |s: &'static str| eval(&parse(s).unwrap(), &f);
        assert_eq!(v("(== (quest 0 12) 0)"), Value::Bool(true));
        assert_eq!(v("(not (ki \"MAP_OF_NORG\"))"), Value::Bool(true));
        assert_eq!(v("(>= (mission 6) 358)"), Value::Bool(false));
        assert_eq!(v("(and (unknown \"x\") #f)"), Value::Bool(false));
        assert_eq!(v("(and (unknown \"x\") #t)"), Value::Unknown);
        assert_eq!(v("(or (unknown \"x\") #t)"), Value::Bool(true));
        assert_eq!(v("(not (unknown \"x\"))"), Value::Unknown);
        assert_eq!(v("(+ (npc) 3)"), Value::Num(10.));
        assert_eq!(v("(bit 5 2)"), Value::Bool(true));
        assert_eq!(v("(full 7 3)"), Value::Bool(true));
        assert_eq!(v("(bits 7 2)"), Value::Num(2.));
        assert_eq!(v("(% -1 8)"), Value::Num(7.));
        assert_eq!(v("(hour)"), Value::Num(8.));
        // Lua truth: 0 holds.
        assert_eq!(v("(charvar \"A b\")").truth(), Some(true));
        // One roll per key within a talk.
        let r = v("(random 1 3 1)");
        assert_eq!(v("(random 1 3 1)"), r);
        assert!(parse("(== 1)").is_err());
        assert!(parse("(frob 1)").is_err());
    }

    #[test]
    fn rules_pick_the_holding_path_and_fall_back_to_the_default() {
        let lines: [(u32, u32); 0] = [];
        let table = "\
0100e001\t14\tA\tdefault\t0\t-\t-\tevent\t10\t-\t\n\
0100e001\t14\tA\tscript\t0\t-\t(>= (level) 30)\tevent\t11\t(gil),5\t\n\
0100e001\t14\tA\tscript\t1\t-\t(not (>= (level) 30))\tquest\t12\t-\t\n\
0100e002\t14\tB\tscript\t0\t-\t(== (nation) 1)\ttext\t300\tshowText+2\tHello.\n\
0100e002\t14\tB\tscript\t1\t-\t(not (== (nation) 1))\tevent\t13\t-\t\n";
        let s = parse_table(table, &lines).unwrap();
        let mut f = fresh(1);
        let ev = |c: Option<&Choice>| match c.map(|c| &c.talk) {
            Some(Talk::Event { event, .. }) => *event,
            Some(Talk::Text { message }) => *message as u16,
            None => 0,
        };
        // Alternation: default, then the script (a quest path: default).
        assert!(s[0].alternates());
        assert_eq!(ev(choose(&s[0], &f, false)), 10);
        assert_eq!(ev(choose(&s[0], &f, true)), 10);
        f.level = 30;
        f.gil = 77;
        let c = choose(&s[0], &f, true).unwrap();
        assert_eq!(ev(Some(c)), 11);
        assert_eq!(params(&c.talk, &f), [77, 5, 0, 0, 0, 0, 0, 0]);
        // No default: the script alone.
        assert!(!s[1].alternates());
        assert_eq!(ev(choose(&s[1], &f, false)), 13);
        f.nation = 1;
        let c = choose(&s[1], &f, false).unwrap();
        assert_eq!((ev(Some(c)), c.offset, c.retail), (300, 2, "Hello."));
    }

    #[test]
    fn container_actions_outrank_the_default_by_priority() {
        let lines: [(u32, u32); 0] = [];
        // A default (10), two container events (100) for a new character
        // and one message (50); a quest-accepted event never holds.
        let table = "\
0100e003\t14\tC\tdefault\t0\t-\t-\tevent\t10\t-\t\n\
0100e003\t14\tC\tquest\t0\t100\t(== (quest 0 29) 0)\tevent\t20\t-\t\n\
0100e003\t14\tC\tquest\t1\t50\t#t\ttext\t400\tshowText\tA line.\n\
0100e003\t14\tC\tquest\t2\t100\t(and (== (quest 0 30) 0) (ki \"MAP_OF_NORG\"))\tevent\t21\t-\t\n\
0100e003\t14\tC\tquest\t3\t100\t(== (quest 0 31) 1)\tevent\t22\t-\t\n\
0100e003\t14\tC\tscript\t0\t-\t(>= (level) 99)\tevent\t30\t-\t\n\
0100e004\t14\tD\tquest\t0\t20\t(< (rank 0) 2)\ttext\t401\tshowText\tAnother line.\n";
        let s = parse_table(table, &lines).unwrap();
        let mut f = fresh(1);
        let ev = |c: Option<&Choice>| match c.map(|c| &c.talk) {
            Some(Talk::Event { event, .. }) => u32::from(*event),
            Some(Talk::Text { message }) => *message,
            None => 0,
        };
        assert_eq!(s[0].quest.len(), 4);
        assert!(s[0].alternates());
        // The event outranks the message and the default.
        assert_eq!(ev(choose(&s[0], &f, false)), 20);
        // A key item held adds a second event of the same priority: the
        // talks take them in turn.
        f.key_items = vec!["MAP_OF_NORG".into()];
        f.talk = 1;
        assert_eq!(ev(choose(&s[0], &f, false)), 21);
        f.talk = 2;
        assert_eq!(ev(choose(&s[0], &f, false)), 20);
        // The script's turn: its path does not hold, so the framework's.
        assert_eq!(ev(choose(&s[0], &f, true)), 20);
        f.level = 99;
        assert_eq!(ev(choose(&s[0], &f, true)), 30);
        // No default, no script: the container message alone, by rank.
        assert!(!s[1].alternates());
        assert_eq!(ev(choose(&s[1], &f, false)), 401);
        f.ranks[0] = 3;
        assert_eq!(choose(&s[1], &f, false), None);
        // A quest row must be playable and come before the script.
        assert!(parse_table(
            "0100e005\t14\tE\tquest\t0\t100\t#t\tquest\t9\t-\t\n",
            &lines
        )
        .is_err());
    }

    #[test]
    fn new_facts_and_helpers_evaluate() {
        let mut f = fresh(7);
        f.items = vec![4096];
        f.spells = vec![1];
        let v = |s: &'static str, f: &Facts| eval(&parse(s).unwrap(), f);
        assert_eq!(v("(item 4096)", &f), Value::Bool(true));
        assert_eq!(v("(item 4097)", &f), Value::Bool(false));
        assert_eq!(v("(spell 1)", &f), Value::Bool(true));
        assert_eq!(v("(skill_rank 49)", &f), Value::Num(0.));
        assert_eq!(v("(effect 235)", &f), Value::Bool(false));
        assert_eq!(v("(floor 2.5)", &f), Value::Num(2.));
        assert_eq!(v("(bor 1 (lshift 1 3))", &f), Value::Num(9.));
        // 32-bit, as LuaJIT: the shift count is taken modulo 32.
        assert_eq!(v("(lshift 1 33)", &f), Value::Num(2.));
        assert_eq!(v("(lshift 1 31)", &f), Value::Num(f64::from(i32::MIN)));
        assert_eq!(v("(if (ki \"X\") 1 2)", &f), Value::Num(2.));
        assert_eq!(v("(if (unknown \"x\") 1 2)", &f), Value::Unknown);
        // San d'Oria's mission status is a new character's 0, unknown once
        // a mission is under way.
        assert_eq!(v("(mission_status 0)", &f), Value::Num(0.));
        f.sandoria_mission = 3;
        assert_eq!(v("(mission_status 0)", &f), Value::Unknown);
        assert_eq!(v("(mission_status 6)", &f), Value::Num(0.));
    }

    #[test]
    fn key_item_names_follow_landsandboat() {
        assert_eq!(
            key_item_name(crate::key_items::KeyItem::MapOfNorg),
            "MAP_OF_NORG"
        );
    }

    #[test]
    fn a_quoted_line_is_found_again_near_its_number() {
        // Synthetic message files (no owned text): line n is "Line n.",
        // and two quoted lines.
        let file = |shift: u32| {
            move |n: u32| -> Option<String> {
                match n.checked_sub(shift) {
                    Some(100) => Some("Welcome to the shop, adventurer!".into()),
                    Some(101) => Some("Welcome to the shop. Have a look.".into()),
                    _ if n < 400 => Some(format!("Line {n}.")),
                    _ => None,
                }
            }
        };
        let quote = Some(("Welcome to the shop, adventurer!", 0));
        assert_eq!(resolve_line(100, quote, &file(0)), Line::Verified(100));
        // A later client renumbered the zone's lines: the quote is found
        // three lines on, the nearest that matches.
        assert_eq!(resolve_line(100, quote, &file(3)), Line::Moved(103));
        // The offset is kept: the quote is the line LandSandBoat's number
        // less the offset names.
        assert_eq!(
            resolve_line(102, Some(("Welcome to the shop, adventurer!", 2)), &file(5)),
            Line::Moved(107)
        );
        // A quote cut at a placeholder matches a line's start.
        let cut = Some(("Welcome to the shop. Have a look. <item>", 0));
        assert_eq!(resolve_line(101, cut, &file(0)), Line::Verified(101));
        assert_eq!(resolve_line(101, cut, &file(1)), Line::Moved(102));
        // Not near its number, or the file is shorter: not shown.
        assert_eq!(resolve_line(100, quote, &file(300)), Line::Missing);
        assert_eq!(
            resolve_line(100, Some(("Something else entirely.", 0)), &file(0)),
            Line::Missing
        );
        // Nothing to check against: shown as numbered.
        assert_eq!(resolve_line(100, None, &file(3)), Line::Unchecked(100));
        assert_eq!(
            resolve_line(100, Some(("Hm.", 0)), &file(3)),
            Line::Unchecked(100)
        );
        assert_eq!(
            resolve_line(1, Some(("Welcome!!", 2)), &file(0)),
            Line::Unchecked(1)
        );
    }

    #[test]
    fn the_whole_quote_picks_between_lines_that_differ_late() {
        // Synthetic lines (no owned text): two that share their first 40
        // letters and more, differing only in the last words.
        let long_a = "Adventurers looking for work should ask the guide by the gate.";
        let long_b = "Adventurers looking for work should ask the guide by the docks.";
        let file = |a: u32, b: u32| {
            move |n: u32| -> Option<String> {
                if n == a {
                    Some(long_a.into())
                } else if n == b {
                    Some(long_b.into())
                } else if n < 400 {
                    Some(format!("Line {n}."))
                } else {
                    None
                }
            }
        };
        // The nearer line shares the start only: the farther one whose
        // whole text is the quote is taken.
        assert_eq!(
            resolve_line(100, Some((long_b, 0)), &file(101, 103)),
            Line::Moved(103)
        );
        // The number names the other line: moved to the quoted one.
        assert_eq!(
            resolve_line(101, Some((long_a, 0)), &file(100, 101)),
            Line::Moved(100)
        );
        assert_eq!(
            resolve_line(101, Some((long_b, 0)), &file(100, 101)),
            Line::Verified(101)
        );
        // A quote longer than the line is not it.
        assert_eq!(
            resolve_line(100, Some((long_a, 0)), &|n| {
                (n < 400).then(|| "Adventurers looking for work should ask.".to_string())
            }),
            Line::Missing
        );
    }

    #[test]
    fn placeholders_in_a_quote_stand_for_any_text() {
        let file = |n: u32| -> Option<String> {
            match n {
                100 => Some("Bring me 3 Pebbles, Hero, and I will pay you.".into()),
                101 => Some("Bring me 3 Pebbles, Hero, and I will pay you well.".into()),
                _ if n < 400 => Some(format!("Line {n}.")),
                _ => None,
            }
        };
        let q = "Bring me <number> <item>, <player>, and I will pay you.";
        assert_eq!(resolve_line(100, Some((q, 0)), &file), Line::Verified(100));
        assert_eq!(resolve_line(101, Some((q, 0)), &file), Line::Moved(100));
        let q = "Bring me %d [item], #, and I will pay you well.";
        assert_eq!(resolve_line(100, Some((q, 0)), &file), Line::Moved(101));
        // The words after a placeholder must end the line.
        let q = "Bring me <number> <item>, <player>, and I will pay you twice.";
        assert_eq!(resolve_line(100, Some((q, 0)), &file), Line::Missing);
        // A quote ending at a placeholder holds the line's start.
        let q = "Bring me <number> <item>, <player>, and I will pay you <amount>";
        assert_eq!(resolve_line(101, Some((q, 0)), &file), Line::Verified(101));
    }

    #[test]
    fn the_nearest_whole_match_wins_and_an_even_tie_keeps_the_number() {
        let file = |hits: &'static [u32]| {
            move |n: u32| -> Option<String> {
                if hits.contains(&n) {
                    Some("The quoted line.".into())
                } else {
                    (n < 400).then(|| format!("Line {n}."))
                }
            }
        };
        let q = Some(("The quoted line.", 0));
        // The exact number first, then the nearest either side.
        assert_eq!(resolve_line(100, q, &file(&[100, 99])), Line::Verified(100));
        assert_eq!(resolve_line(100, q, &file(&[97, 102])), Line::Moved(102));
        assert_eq!(resolve_line(100, q, &file(&[98, 103])), Line::Moved(98));
        // As near on either side: which one is meant is not known, so the
        // number is kept unchecked.
        assert_eq!(
            resolve_line(100, q, &file(&[98, 102])),
            Line::Unchecked(100)
        );
        // With an offset the number moves by as far.
        assert_eq!(
            resolve_line(102, Some(("The quoted line.", 2)), &file(&[105])),
            Line::Moved(107)
        );
    }

    /// On the owned install, which resident lines resolve where: a line
    /// whose number shows LandSandBoat's quote keeps its number; one whose
    /// number shows another line takes the quoted line's number (the owned
    /// client numbers some zones' messages differently from the retail
    /// client LandSandBoat follows); one whose quote is nowhere near is not
    /// shown. Reads the install's zone message files; returns early without
    /// FFXI_DATA_DIR.
    #[test]
    fn owned_resident_lines_resolve_to_their_quoted_lines() {
        use formats::event::text;
        let Some(root) = owned_tests::install() else {
            return;
        };
        let root = std::path::Path::new(&root);
        let tables = formats::ftable::FileTables::open(root).unwrap();
        let mut files = std::collections::BTreeMap::new();
        let (mut verified, mut unchecked, mut moved, mut missing) = (0, 0, 0, Vec::new());
        for script in scripts() {
            let Some(row) = crate::lsb_npcs::rows()
                .iter()
                .find(|r| r.lsb_id == script.lsb_id)
            else {
                continue;
            };
            let zone = u32::from(script.zone);
            let file = files.entry(zone).or_insert_with(|| {
                let slot = formats::event::message_file_id_english(zone) as usize;
                let bytes = tables.resolve(slot).and_then(|r| {
                    std::fs::read(formats::ftable::FileTables::path_for(root, &r)).ok()
                })?;
                text::MessageFile::parse(&bytes).ok()
            });
            let Some(file) = file.as_ref() else {
                continue;
            };
            let line = |n: u32| -> Option<String> {
                let tokens = text::tokens(file.get(n as usize)?).ok()?;
                let f = text::format(&tokens, &text::Context::default());
                Some(
                    f.pages
                        .iter()
                        .map(|(p, _)| p.replace('\n', " "))
                        .collect::<Vec<_>>()
                        .join(" "),
                )
            };
            for c in script.choices() {
                let Talk::Text { message } = c.talk else {
                    continue;
                };
                match resolve_line(message, quote(row.id, message), &line) {
                    Line::Verified(n) => {
                        assert_eq!(n, message);
                        verified += 1;
                    }
                    Line::Unchecked(n) => {
                        assert_eq!(n, message);
                        unchecked += 1;
                    }
                    Line::Moved(n) => {
                        // The line shown is the quoted one.
                        let (retail, offset) = quote(row.id, message).unwrap();
                        assert_eq!(
                            resolve_line(n, Some((retail, offset)), &line),
                            Line::Verified(n)
                        );
                        moved += 1;
                    }
                    Line::Missing => missing.push(format!("{:#x} {message}", row.id)),
                }
            }
        }
        eprintln!(
            "resident lines: {verified} verified, {unchecked} unchecked, {moved} moved, {} not shown",
            missing.len()
        );
        assert!(verified > 300, "{verified}");
        // A handful of quotes (the Jeuno lift signs, one shop line) are not
        // near their number on this install: those lines are not shown.
        assert!(missing.len() < 10, "{missing:#?}");
    }
}
