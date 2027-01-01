//! Macros (ENGINE-AUTHORED, written for this project in the manner of the
//! original client's macro palette): the chat-line action commands, the
//! palette's storage and the runner that plays a macro's lines in order.
//!
//! **Commands.** A macro line, or a line typed on the chat line, may be:
//! - `/ma "Name" <t>` (also `/magic`, `/nin`, `/ninjutsu`, `/song`, `/sing`,
//!   `/so`): a spell, song, ninjutsu, summon or Trust from the Magic lists;
//! - `/ja "Name" <t>` (`/jobability`): a job ability;
//! - `/ws "Name" <t>` (`/weaponskill`): a weapon skill;
//! - `/pet "Name" <t>`: a pet command;
//! - `/item "Name" <me>`: an item from the inventory;
//! - `/attack` (`/a`): engage or disengage, as C does (`<bt>` first targets
//!   the battle target);
//! - `/target <bt>` (`/ta`): target the battle target (`<st>`: the next
//!   target, as Tab does);
//! - `/heal`: rest, as H does;
//! - `/lastsynth`: make the last synthesis again;
//! - `/follow [<t>|name]`: run after that actor (the current target when
//!   none is given) until a movement key is pressed or it is lost;
//! - `/assist [<t>|name]` (`/as`): target what that actor is fighting;
//! - `/lockon`: turn the camera lock on the current target on or off;
//! - `/wait N`: wait N seconds (0..60, decimals allowed; macros only), and a
//!   trailing `<wait N>` after any macro line;
//! - `/echo text`: a line in the log for yourself only;
//! - `/p`, `/party`, `/l`, `/linkshell`, `/l2`, `/t`, `/tell`: skipped
//!   (there is no party, linkshell or tell chat offline);
//! - `/s text`, `/say text` (`/sh`, `/shout`, `/y`, `/yell`): said in the
//!   local chat;
//! - `/ra` (`/range`, `/shoot`, `/throw`): one ranged attack;
//! - `/equip SLOT ["Item"] [bag]` ([`equip_slot`]'s names; no item empties
//!   the slot; the bag number is read and not needed, every worn-from bag is
//!   looked through) and `/equipset N` (`play::gear_sets`);
//! - `/recast "Name"`, `/check`, `/checkparam`, `/clock`, `/playtime`,
//!   `/random [N]`, `/itemsearch NAME`, `/targetnpc`, `/targetbnpc`,
//!   `/focustarget`, `/mount`, `/logout`, `/shutdown`, `/screenshot` and the window
//!   commands (`play::text_commands`, `play::books`);
//! - `/macro` or `/macros`: open the macro window.
//!
//! Names may be quoted (`"Name II"`) or bare (`Name II <t>`) and match the
//! names the player's own lists show, ignoring case, spaces and
//! punctuation. Targets: `<t>` (the current target), `<me>`, `<bt>` (the
//! enemy being fought), `<st>` / `<stnpc>` / `<stpc>` / `<stal>` / `<stpt>`
//! (choose with the sub-target cursor), `<lastst>` (the last target chosen
//! with the sub-target cursor), `<ft>` (the target `/focustarget` keeps),
//! `<ht>` (whoever the party fights), `<p0>` (yourself) and `<p1>`..`<p5>`
//! (the party members in the party list's order); no target keeps the menus'
//! own choice. `<stnpc>` offers only enemies and other actors, `<stpc>`,
//! `<stpt>` and `<stal>` only you and your party. `/echo` and said text also
//! replace `<t>`, `<me>`, `<hp>`, `<pos>`, ... with what they stand for
//! (`play::text_commands`). Every other macro line goes through the chat line unchanged
//! (emotes, `/fish`, plain chat).
//!
//! **Storage (viewer-side, per character).** Macros are presentation
//! preference, not progress: they live beside the Modern hotbar file as
//! `character-<id>.macros` (the hotbar's name hash), a small text file
//! written only when the player saves or clears a macro or changes the
//! shown book or set, and only by launches that save settings. No save
//! record reads it. An unreadable or unknown-version file is ignored (and
//! never overwritten); a malformed line is skipped.
use std::collections::{BTreeMap, VecDeque};
use std::path::{Path, PathBuf};
use winit::keyboard::KeyCode;
use world_core::loadout::Slot;

/// Equipment sets (`play::gear_sets`): as many as the original keeps.
pub const GEAR_SETS: usize = 200;

/// Books of macros.
pub const BOOKS: usize = 20;
/// Sets in a book.
pub const SETS: usize = 10;
/// Macros in a row (Ctrl or Alt) of a set.
pub const ROW: usize = 10;
/// Macros in a set: the Ctrl row then the Alt row.
pub const SLOTS: usize = 2 * ROW;
/// Lines in a macro.
pub const LINES: usize = 6;
/// Characters in a macro's title.
pub const TITLE_MAX: usize = 8;
/// Characters in a macro line.
pub const LINE_MAX: usize = 120;
/// The longest `/wait`, in seconds.
pub const WAIT_MAX: f32 = 60.;
/// Host ticks per second (the host's fixed 60 Hz clock).
const TICKS: f32 = 60.;

/// Who an action is aimed at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Token {
    /// No target given: the menus' own choice.
    Default,
    /// `<t>`: the current target.
    Target,
    /// `<me>`.
    Me,
    /// `<bt>`: the enemy being fought.
    Battle,
    /// `<st>`: the sub-target cursor.
    Sub,
    /// `<stnpc>`: that cursor over enemies and other actors only.
    SubNpc,
    /// `<stpc>`, `<stpt>`, `<stal>`: over the player and the party only
    /// (offline there is no other player and no alliance).
    SubParty,
    /// `<ft>`: the target `/focustarget` keeps.
    Focus,
    /// `<ht>`: the party's fight (offline nobody else calls for help).
    Help,
    /// `<lastst>`: the last target chosen with the sub-target cursor.
    LastSub,
    /// `<p0>`..`<p5>`: a party row (0 is the player, then the party list's
    /// members in order).
    Party(u8),
}

/// The actor a `/follow` or `/assist` names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Aim {
    /// A target token (`Token::Default`: the current target).
    Token(Token),
    /// A name: a party member's, else an actor's in view.
    Name(String),
}

/// Which of the player's lists a name is looked up in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Magic,
    Ability,
    WeaponSkill,
    Pet,
}

impl Kind {
    pub fn noun(self) -> &'static str {
        match self {
            Kind::Magic => "spell, song or summon",
            Kind::Ability => "job ability",
            Kind::WeaponSkill => "weapon skill",
            Kind::Pet => "pet command",
        }
    }
}

/// One action a line runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Act {
    /// A row of the player's own action lists, by name.
    List {
        kind: Kind,
        name: String,
        target: Token,
    },
    Item {
        name: String,
        target: Token,
    },
    Attack(Token),
    Target(Token),
    Heal,
    /// `/lastsynth`: make the last synthesis again.
    LastSynth,
    /// `/follow`: run after an actor.
    Follow(Aim),
    /// `/assist`: target what an actor is fighting.
    Assist(Aim),
    /// `/lockon`: toggle the camera lock on the current target.
    LockOn,
    Echo(String),
    /// Said in the local chat.
    Say(String),
    /// A chat channel that does not exist offline.
    Skip,
    /// Any other line: through the chat line unchanged.
    Chat(String),
    /// Opens the macro window.
    OpenWindow,
    /// The Tutorial window (`/tutorial`).
    OpenTutorial,
    /// What the quest tracker follows (`/tracker`).
    OpenTracker,
    /// `/map`: open or close the large map (`crate::area_map`).
    OpenMap,
    /// `/treasure`: the treasure pool window.
    OpenTreasure,
    /// `/satchel`, `/sack`, `/case`, `/wardrobe 1`-`8`: a carried Mog bag.
    OpenBag(u8),
    /// `/craftsatchel`: the crafting satchel.
    OpenCraftingSatchel,
    /// Records of Eminence: the objectives, and the sparks held (`/roe`).
    Eminence,
    /// `/widescan`: the large map with its Wide Scan list.
    OpenWideScan,
    /// `/ra`: a ranged attack.
    Ranged(Token),
    /// `/equip`: an item (or nothing) in a slot.
    Equip {
        slot: Slot,
        item: Option<String>,
    },
    /// `/equipset N` (counted from 0).
    EquipSet(u8),
    /// `/lockstyleset N` (counted from 0).
    LockStyleSet(u8),
    /// `/lockstyle on|off` (`None`: turns it over).
    LockStyle(Option<bool>),
    /// `/recast`: how long an ability or spell still takes.
    Recast(String),
    Check(Token),
    CheckParam,
    /// `/clock`: the time in Vana'diel.
    Clock,
    PlayTime,
    /// `/random [N]`: a roll from 0 to 999, or from 1 to N.
    Random(Option<u32>),
    ItemSearch(String),
    /// `/targetnpc` and (`true`) `/targetbnpc`: the nearest of them.
    TargetNear(bool),
    /// `/focustarget`: keeps the target as `<ft>`, or lets go of it.
    FocusTarget,
    Mount,
    /// `/logout`: back to the title.
    Logout,
    /// `/shutdown`: leave the game.
    Shutdown,
    /// `/screenshot`, as the Print Screen key.
    Screenshot,
    /// A window of `play::books`.
    OpenBook(Book),
    /// The journal at its Missions (0), Quests (1) or Titles (2) tab.
    OpenJournal(u8),
    /// A line that did not parse: its message, shown when it runs.
    Invalid(String),
}

/// The list windows a command opens (`play::books`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Book {
    /// The list of the others.
    Index,
    Currencies,
    KeyItems,
    EquipmentSets,
    Region,
    LogFilters,
    MapMarkers,
}

/// The slot `/equip` names: the original's short names, and the engine's.
pub fn equip_slot(word: &str) -> Option<Slot> {
    Some(match word.to_ascii_lowercase().as_str() {
        "main" => Slot::Main,
        "sub" => Slot::Sub,
        "range" | "ranged" => Slot::Range,
        "ammo" => Slot::Ammo,
        "head" => Slot::Head,
        "body" => Slot::Body,
        "hands" => Slot::Hands,
        "legs" => Slot::Legs,
        "feet" => Slot::Feet,
        "neck" => Slot::Neck,
        "waist" => Slot::Waist,
        "ear1" | "l.ear" | "lear" | "left_ear" => Slot::EarLeft,
        "ear2" | "r.ear" | "rear" | "right_ear" => Slot::EarRight,
        "ring1" | "l.ring" | "lring" | "left_ring" => Slot::RingLeft,
        "ring2" | "r.ring" | "rring" | "right_ring" => Slot::RingRight,
        "back" => Slot::Back,
        _ => return None,
    })
}

/// What follows `/equip`: a slot, then a quoted or bare item name and
/// perhaps a bag number.
fn equip(rest: &str) -> Result<Act, String> {
    const USE: &str = "/equip needs a slot (main, sub, range, ammo, head, body, hands, legs, feet, neck, waist, ear1, ear2, ring1, ring2, back) and an item.";
    let rest = rest.trim();
    let (word, tail) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
    let slot = equip_slot(word).ok_or(USE)?;
    let tail = tail.trim();
    let bag = |text: &str| match text.trim() {
        "" => Ok(()),
        n => match n.parse::<u8>() {
            Ok(0..=16) => Ok(()),
            _ => Err(format!("/equip: \"{n}\" is no bag number (0 to 16).")),
        },
    };
    let name = if let Some(quoted) = tail.strip_prefix('"') {
        let (name, after) = quoted
            .split_once('"')
            .ok_or("/equip: the item's closing quote is missing.")?;
        bag(after)?;
        name.trim()
    } else {
        match tail.rsplit_once(char::is_whitespace) {
            Some((name, n)) if n.parse::<u8>().is_ok() => {
                bag(n)?;
                name.trim()
            }
            _ => tail,
        }
    };
    Ok(Act::Equip {
        slot,
        item: (!name.is_empty()).then(|| name.to_string()),
    })
}

/// `N` of `/equipset N` and `/lockstyleset N`, counted from 0; words after
/// it (`echo`) say nothing here.
fn set_number(command: &str, rest: &str) -> Result<u8, String> {
    rest.split_whitespace()
        .next()
        .and_then(|n| n.parse::<usize>().ok())
        .filter(|n| (1..=GEAR_SETS).contains(n))
        .map(|n| (n - 1) as u8)
        .ok_or_else(|| format!("/{command} needs a set's number, 1 to {GEAR_SETS}."))
}

/// A step of a running macro.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    Act(Act),
    /// Wait this many host ticks.
    Wait(u32),
}

fn parse_token(word: &str) -> Result<Token, String> {
    let inner = word
        .strip_prefix('<')
        .and_then(|w| w.strip_suffix('>'))
        .unwrap_or(word);
    Ok(match inner.to_ascii_lowercase().as_str() {
        "t" => Token::Target,
        "me" => Token::Me,
        "bt" => Token::Battle,
        "st" => Token::Sub,
        "stnpc" => Token::SubNpc,
        "stpc" | "stal" | "stpt" => Token::SubParty,
        "ft" => Token::Focus,
        "ht" => Token::Help,
        "lastst" => Token::LastSub,
        "p0" => Token::Party(0),
        "p1" => Token::Party(1),
        "p2" => Token::Party(2),
        "p3" => Token::Party(3),
        "p4" => Token::Party(4),
        "p5" => Token::Party(5),
        _ => {
            if inner.eq_ignore_ascii_case("r") {
                return Err("Nobody has sent you a tell (<r>).".into());
            }
            return Err(format!(
                "Unknown target {word}: use <t>, <me>, <bt>, <st>, <lastst> or <p0> to <p5>."
            ));
        }
    })
}

/// The target a `<word>` names (`word` without its brackets).
pub fn token(word: &str) -> Option<Token> {
    parse_token(word).ok()
}

/// A name (quoted or bare) and an optional target after a command.
fn name_and_target(command: &str, rest: &str) -> Result<(String, Token), String> {
    let rest = rest.trim();
    let usage = || format!("/{command} needs a name: /{command} \"Name\" <t>");
    let (name, tail) = if let Some(quoted) = rest.strip_prefix('"') {
        let (name, tail) = quoted
            .split_once('"')
            .ok_or_else(|| format!("/{command}: the name's closing quote is missing."))?;
        (name.trim().to_string(), tail.trim())
    } else {
        match rest.rfind('<') {
            Some(at) if rest.ends_with('>') => (rest[..at].trim().to_string(), rest[at..].trim()),
            _ => (rest.to_string(), ""),
        }
    };
    if name.is_empty() {
        return Err(usage());
    }
    let target = match tail.split_whitespace().collect::<Vec<_>>().as_slice() {
        [] => Token::Default,
        [one] => parse_token(one)?,
        _ => return Err(format!("/{command}: unexpected text after the target.")),
    };
    Ok((name, target))
}

/// An optional single target after a command with no name.
fn lone_target(command: &str, rest: &str) -> Result<Token, String> {
    match rest.split_whitespace().collect::<Vec<_>>().as_slice() {
        [] => Ok(Token::Default),
        [one] => parse_token(one),
        _ => Err(format!("/{command} takes only a target, e.g. <bt>.")),
    }
}

/// The actor after `/follow` or `/assist`: a target token, a name, or
/// nothing (the current target).
fn aim(command: &str, rest: &str) -> Result<Aim, String> {
    let rest = rest.trim();
    if rest.starts_with('<') {
        return match rest.split_whitespace().collect::<Vec<_>>().as_slice() {
            [one] => parse_token(one).map(Aim::Token),
            _ => Err(format!("/{command} takes one target, e.g. <t> or <p1>.")),
        };
    }
    let name = rest.trim_matches('"').trim();
    Ok(if name.is_empty() {
        Aim::Token(Token::Default)
    } else {
        Aim::Name(name.to_string())
    })
}

/// `/wait`'s seconds in ticks.
fn wait_ticks(text: &str) -> Result<u32, String> {
    let seconds: f32 = text.trim().parse().map_err(|_| {
        format!(
            "/wait needs seconds (0 to {WAIT_MAX}), not \"{}\".",
            text.trim()
        )
    })?;
    if !seconds.is_finite() || !(0. ..=WAIT_MAX).contains(&seconds) {
        return Err(format!("/wait takes 0 to {WAIT_MAX} seconds."));
    }
    Ok((seconds * TICKS).round() as u32)
}

/// One command line: `None` when it is not one of the macro commands (the
/// chat line keeps it: emotes, `/fish`, plain text).
pub fn parse_command(text: &str) -> Option<Result<Step, String>> {
    let text = text.trim();
    let command = text.strip_prefix('/')?;
    let (head, rest) = command
        .split_once(char::is_whitespace)
        .unwrap_or((command, ""));
    let head = head.to_ascii_lowercase();
    let list = |kind| {
        name_and_target(&head, rest)
            .map(|(name, target)| Step::Act(Act::List { kind, name, target }))
    };
    Some(match head.as_str() {
        "ma" | "magic" | "nin" | "ninjutsu" | "song" | "sing" | "so" => list(Kind::Magic),
        "ja" | "jobability" => list(Kind::Ability),
        "ws" | "weaponskill" => list(Kind::WeaponSkill),
        "pet" => list(Kind::Pet),
        "item" => {
            name_and_target(&head, rest).map(|(name, target)| Step::Act(Act::Item { name, target }))
        }
        "attack" | "a" => lone_target(&head, rest).map(|t| Step::Act(Act::Attack(t))),
        "target" | "ta" => match lone_target(&head, rest) {
            Ok(Token::Default) => Err(format!("/{head} needs a target: <t>, <bt> or <st>.")),
            other => other.map(|t| Step::Act(Act::Target(t))),
        },
        "heal" => Ok(Step::Act(Act::Heal)),
        "ra" | "range" | "shoot" | "throw" => {
            lone_target(&head, rest).map(|t| Step::Act(Act::Ranged(t)))
        }
        "equip" => equip(rest).map(Step::Act),
        "equipset" => set_number(&head, rest).map(|n| Step::Act(Act::EquipSet(n))),
        "lockstyleset" => set_number(&head, rest).map(|n| Step::Act(Act::LockStyleSet(n))),
        "lockstyle" => match rest.trim().to_ascii_lowercase().as_str() {
            "" => Ok(Step::Act(Act::LockStyle(None))),
            "on" => Ok(Step::Act(Act::LockStyle(Some(true)))),
            "off" => Ok(Step::Act(Act::LockStyle(Some(false)))),
            _ => Err("Use /lockstyle on or /lockstyle off.".into()),
        },
        "recast" => match rest.trim().trim_matches('"').trim() {
            "" => Err("/recast needs an ability or spell: /recast \"Name\"".into()),
            name => Ok(Step::Act(Act::Recast(name.into()))),
        },
        "check" | "c" => lone_target(&head, rest).map(|t| Step::Act(Act::Check(t))),
        "checkparam" => Ok(Step::Act(Act::CheckParam)),
        "clock" => Ok(Step::Act(Act::Clock)),
        "playtime" => Ok(Step::Act(Act::PlayTime)),
        "random" | "dice" => match rest.trim() {
            "" => Ok(Step::Act(Act::Random(None))),
            n => match n.parse::<u32>() {
                Ok(n @ 2..=999_999) => Ok(Step::Act(Act::Random(Some(n)))),
                _ => Err("/random takes a number from 2 to 999999, or none.".into()),
            },
        },
        "itemsearch" | "isearch" => match rest.trim().trim_matches('"').trim() {
            "" => Err("/itemsearch needs a part of an item's name.".into()),
            name => Ok(Step::Act(Act::ItemSearch(name.into()))),
        },
        "targetnpc" => Ok(Step::Act(Act::TargetNear(false))),
        "targetbnpc" => Ok(Step::Act(Act::TargetNear(true))),
        "focustarget" | "focus" => Ok(Step::Act(Act::FocusTarget)),
        "mount" => Ok(Step::Act(Act::Mount)),
        "logout" => Ok(Step::Act(Act::Logout)),
        "shutdown" => Ok(Step::Act(Act::Shutdown)),
        "screenshot" => Ok(Step::Act(Act::Screenshot)),
        "currencies" | "currency" => Ok(Step::Act(Act::OpenBook(Book::Currencies))),
        "keyitems" | "keyitem" => Ok(Step::Act(Act::OpenBook(Book::KeyItems))),
        "journal" | "missions" | "mission" => Ok(Step::Act(Act::OpenJournal(0))),
        "quests" | "quest" => Ok(Step::Act(Act::OpenJournal(1))),
        "titles" | "title" => Ok(Step::Act(Act::OpenJournal(2))),
        "equipsets" => Ok(Step::Act(Act::OpenBook(Book::EquipmentSets))),
        "helpdesk" | "books" => Ok(Step::Act(Act::OpenBook(Book::Index))),
        "region" | "regioninfo" => Ok(Step::Act(Act::OpenBook(Book::Region))),
        "chatfilter" | "filters" => Ok(Step::Act(Act::OpenBook(Book::LogFilters))),
        "marker" | "markers" => Ok(Step::Act(Act::OpenBook(Book::MapMarkers))),
        "lastsynth" => Ok(Step::Act(Act::LastSynth)),
        "follow" => aim(&head, rest).map(|a| Step::Act(Act::Follow(a))),
        "assist" | "as" => aim(&head, rest).map(|a| Step::Act(Act::Assist(a))),
        "lockon" => {
            if rest.trim().is_empty() {
                Ok(Step::Act(Act::LockOn))
            } else {
                Err("/lockon takes no target: it locks onto the current target.".into())
            }
        }
        "wait" => wait_ticks(rest).map(Step::Wait),
        "echo" => Ok(Step::Act(Act::Echo(rest.trim().to_string()))),
        "s" | "say" | "sh" | "shout" | "y" | "yell" => {
            if rest.trim().is_empty() {
                Err(format!("/{head} needs something to say."))
            } else {
                Ok(Step::Act(Act::Say(rest.trim().to_string())))
            }
        }
        "p" | "party" | "l" | "linkshell" | "l2" | "linkshell2" | "t" | "tell" => {
            Ok(Step::Act(Act::Skip))
        }
        "macro" | "macros" => Ok(Step::Act(Act::OpenWindow)),
        "tutorial" => Ok(Step::Act(Act::OpenTutorial)),
        "tracker" => Ok(Step::Act(Act::OpenTracker)),
        "map" => Ok(Step::Act(Act::OpenMap)),
        "treasure" | "lootpool" => Ok(Step::Act(Act::OpenTreasure)),
        "satchel" => Ok(Step::Act(Act::OpenBag(0))),
        "craftsatchel" | "craftingsatchel" => Ok(Step::Act(Act::OpenCraftingSatchel)),
        "sack" => Ok(Step::Act(Act::OpenBag(1))),
        "case" => Ok(Step::Act(Act::OpenBag(2))),
        "wardrobe" => match rest.trim() {
            "" => Ok(Step::Act(Act::OpenBag(3))),
            n => match n.parse::<u8>() {
                Ok(n @ 1..=8) => Ok(Step::Act(Act::OpenBag(2 + n))),
                _ => Err("Use /wardrobe with a number from 1 to 8".into()),
            },
        },
        "roe" | "eminence" | "objectives" => Ok(Step::Act(Act::Eminence)),
        "widescan" | "wide" => Ok(Step::Act(Act::OpenWideScan)),
        _ => return None,
    })
}

/// A line typed on the chat line: `None` leaves it to the chat line's other
/// commands; `/wait` belongs to macros only.
pub fn parse_chat(text: &str) -> Option<Result<Act, String>> {
    Some(match parse_command(text)? {
        Ok(Step::Act(Act::Skip)) => {
            Err("There is no party, linkshell or tell chat offline.".into())
        }
        Ok(Step::Act(act)) => Ok(act),
        Ok(Step::Wait(_)) => Err("/wait works only in macros.".into()),
        Err(e) => Err(e),
    })
}

/// The steps of one macro line (a trailing `<wait N>` adds a wait; an empty
/// line has none).
pub fn line_steps(line: &str) -> Vec<Step> {
    let mut text = line.trim();
    if text.is_empty() {
        return Vec::new();
    }
    let mut wait = None;
    let lower = text.to_ascii_lowercase();
    if let Some(at) = lower.rfind("<wait") {
        if text.ends_with('>') {
            let seconds = &text[at + "<wait".len()..text.len() - 1];
            match wait_ticks(seconds) {
                Ok(t) => wait = Some(t),
                Err(e) => return vec![Step::Act(Act::Invalid(e))],
            }
            text = text[..at].trim_end();
        }
    }
    let mut steps = match parse_command(text) {
        Some(Ok(step)) => vec![step],
        Some(Err(e)) => vec![Step::Act(Act::Invalid(e))],
        None if text.is_empty() => Vec::new(),
        None => vec![Step::Act(Act::Chat(text.to_string()))],
    };
    steps.extend(wait.map(Step::Wait));
    steps
}

/// The steps of a whole macro.
pub fn macro_steps(m: &Macro) -> Vec<Step> {
    m.lines.iter().flat_map(|l| line_steps(l)).collect()
}

/// One macro: a short title and up to [`LINES`] lines.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Macro {
    pub title: String,
    pub lines: [String; LINES],
}

impl Macro {
    pub fn is_empty(&self) -> bool {
        self.title.trim().is_empty() && self.lines.iter().all(|l| l.trim().is_empty())
    }
}

/// Text kept to the characters a file line can hold.
pub fn clean(text: &str, max: usize) -> String {
    text.chars()
        .filter(|c| !c.is_control())
        .take(max)
        .collect::<String>()
        .trim()
        .to_string()
}

/// The palette: every book's sets of macros, and the book and set shown.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Palette {
    macros: BTreeMap<(u8, u8, u8), Macro>,
    pub book: usize,
    pub set: usize,
}

impl Palette {
    pub fn get(&self, book: usize, set: usize, slot: usize) -> Option<&Macro> {
        self.macros.get(&(book as u8, set as u8, slot as u8))
    }
    /// The macro of the shown set's `slot`.
    pub fn shown(&self, slot: usize) -> Option<&Macro> {
        self.get(self.book, self.set, slot)
    }
    /// Stores (or, when empty, removes) a macro; out-of-range places are
    /// ignored.
    pub fn put(&mut self, book: usize, set: usize, slot: usize, m: Macro) {
        if book >= BOOKS || set >= SETS || slot >= SLOTS {
            return;
        }
        let key = (book as u8, set as u8, slot as u8);
        let m = Macro {
            title: clean(&m.title, TITLE_MAX),
            lines: m.lines.map(|l| clean(&l, LINE_MAX)),
        };
        if m.is_empty() {
            self.macros.remove(&key);
        } else {
            self.macros.insert(key, m);
        }
    }
    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.macros.len()
    }
}

/// The slot a digit key stands for in a row (1..9, then 0 as the tenth).
pub fn digit_index(key: KeyCode) -> Option<usize> {
    Some(match key {
        KeyCode::Digit1 => 0,
        KeyCode::Digit2 => 1,
        KeyCode::Digit3 => 2,
        KeyCode::Digit4 => 3,
        KeyCode::Digit5 => 4,
        KeyCode::Digit6 => 5,
        KeyCode::Digit7 => 6,
        KeyCode::Digit8 => 7,
        KeyCode::Digit9 => 8,
        KeyCode::Digit0 => 9,
        _ => return None,
    })
}

/// "Ctrl+1" .. "Alt+0" for a slot of a set.
pub fn slot_name(slot: usize) -> String {
    let row = if slot < ROW { "Ctrl" } else { "Alt" };
    format!("{row}+{}", (slot % ROW + 1) % 10)
}

/// The macro file of a character in a save root (beside its hotbar file).
pub fn store_path(root: &Path, name: &str) -> PathBuf {
    crate::play::hotbar_store_path(root, name).with_extension("macros")
}

const HEADER: &str =
    "# Tears of Altana Offline macros: presentation preference, never part of a save.\n";

/// The file's text for a palette (version 1).
pub fn serialize(p: &Palette) -> String {
    let mut out = String::from(HEADER);
    out.push_str("version = 1\n");
    out.push_str(&format!("book = {}\n", p.book.min(BOOKS - 1) + 1));
    out.push_str(&format!("set = {}\n", p.set.min(SETS - 1) + 1));
    for (&(book, set, slot), m) in &p.macros {
        let row = if usize::from(slot) < ROW { 'c' } else { 'a' };
        let key = format!(
            "{}.{}.{row}{}",
            book + 1,
            set + 1,
            usize::from(slot) % ROW + 1
        );
        let title = clean(&m.title, TITLE_MAX);
        if !title.is_empty() {
            out.push_str(&format!("{key}.title = {title}\n"));
        }
        for (i, line) in m.lines.iter().enumerate() {
            let line = clean(line, LINE_MAX);
            if !line.is_empty() {
                out.push_str(&format!("{key}.{} = {line}\n", i + 1));
            }
        }
    }
    out
}

/// A palette from a file's text. An unknown or missing version refuses the
/// whole file (`Err`); a malformed line is skipped and named in the
/// warnings.
pub fn parse(text: &str) -> Result<(Palette, Vec<String>), String> {
    let mut palette = Palette::default();
    let mut warnings = Vec::new();
    let mut version = None;
    let mut entries = Vec::new();
    for (n, line) in text.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let Some((key, value)) = trimmed.split_once('=') else {
            warnings.push(format!("line {}: no '='", n + 1));
            continue;
        };
        let (key, value) = (key.trim(), value.trim());
        if key == "version" {
            if value != "1" {
                return Err(format!("version {value} is not supported"));
            }
            version = Some(());
        } else {
            entries.push((n + 1, key.to_string(), value.to_string()));
        }
    }
    if version.is_none() {
        return Err("no version line".into());
    }
    let number = |v: &str, max: usize| v.parse::<usize>().ok().filter(|n| (1..=max).contains(n));
    for (n, key, value) in entries {
        let bad = |what: &str| format!("line {n}: {what}");
        match key.as_str() {
            "book" => match number(&value, BOOKS) {
                Some(b) => palette.book = b - 1,
                None => warnings.push(bad("book out of range")),
            },
            "set" => match number(&value, SETS) {
                Some(s) => palette.set = s - 1,
                None => warnings.push(bad("set out of range")),
            },
            _ => {
                let parts: Vec<&str> = key.split('.').collect();
                let [book, set, slot, field] = parts.as_slice() else {
                    warnings.push(bad("unknown key"));
                    continue;
                };
                let (Some(book), Some(set)) = (number(book, BOOKS), number(set, SETS)) else {
                    warnings.push(bad("book or set out of range"));
                    continue;
                };
                let row = match slot.chars().next() {
                    Some('c') => 0,
                    Some('a') => ROW,
                    _ => {
                        warnings.push(bad("slot must be c1..c10 or a1..a10"));
                        continue;
                    }
                };
                let Some(index) = number(&slot[1..], ROW) else {
                    warnings.push(bad("slot must be c1..c10 or a1..a10"));
                    continue;
                };
                let place = (book as u8 - 1, set as u8 - 1, (row + index - 1) as u8);
                let mut m = palette.macros.get(&place).cloned().unwrap_or_default();
                if *field == "title" {
                    m.title = clean(&value, TITLE_MAX);
                } else if let Some(line) = number(field, LINES) {
                    m.lines[line - 1] = clean(&value, LINE_MAX);
                } else {
                    warnings.push(bad("field must be title or 1..6"));
                    continue;
                }
                palette.put(
                    usize::from(place.0),
                    usize::from(place.1),
                    usize::from(place.2),
                    m,
                );
            }
        }
    }
    Ok((palette, warnings))
}

/// The running macro: its steps left and the tick the next may run.
#[derive(Clone, Debug, Default)]
pub struct Runner {
    steps: VecDeque<Step>,
    resume_at: u64,
    label: String,
}

impl Runner {
    /// Starts `steps` (a running macro is cancelled).
    pub fn start(&mut self, steps: Vec<Step>, now: u64, label: String) {
        self.steps = steps.into();
        self.resume_at = now;
        self.label = label;
    }
    pub fn running(&self) -> bool {
        !self.steps.is_empty()
    }
    pub fn label(&self) -> &str {
        &self.label
    }
    pub fn cancel(&mut self) {
        self.steps.clear();
    }
    /// The action due at tick `now`, if any: at most one per tick, waits
    /// counted from the tick their line ran.
    pub fn next(&mut self, now: u64) -> Option<Act> {
        if now < self.resume_at {
            return None;
        }
        loop {
            match self.steps.pop_front()? {
                Step::Wait(t) => {
                    self.resume_at = now + u64::from(t);
                    if t > 0 {
                        return None;
                    }
                }
                Step::Act(act) => {
                    self.resume_at = now + 1;
                    // A wait right after this line counts from now.
                    while let Some(Step::Wait(t)) = self.steps.front() {
                        self.resume_at = now + u64::from(*t).max(1);
                        self.steps.pop_front();
                    }
                    return Some(act);
                }
            }
        }
    }
}

/// The key a name is matched on: lower case letters and digits only.
pub fn name_key(text: &str) -> String {
    text.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// Whether a list row's label names `wanted` (a [`name_key`]): the whole
/// label, or the label before a parenthesis, bar or bracket note. A pet
/// row's heading ("Pet: ", "Ready: ") is no part of its name.
pub fn label_matches(label: &str, wanted: &str) -> bool {
    if wanted.is_empty() {
        return false;
    }
    // A row's own heading or verb ("Sing Valor Minuet") is not the name.
    let label = ["Pet: ", "Ready: ", "Sing ", "Summon "]
        .iter()
        .find_map(|h| label.strip_prefix(h))
        .unwrap_or(label);
    if name_key(label) == wanted {
        return true;
    }
    let head = label.split(['(', '|', '[']).next().unwrap_or(label);
    name_key(head) == wanted
}

#[cfg(test)]
mod tests {
    use super::*;

    fn act(text: &str) -> Act {
        match parse_command(text) {
            Some(Ok(Step::Act(a))) => a,
            other => panic!("{text}: {other:?}"),
        }
    }
    fn list(kind: Kind, name: &str, target: Token) -> Act {
        Act::List {
            kind,
            name: name.into(),
            target,
        }
    }

    #[test]
    fn magic_and_ability_commands_take_quoted_or_bare_names_and_targets() {
        assert_eq!(
            act("/ma \"Spell Two\" <me>"),
            list(Kind::Magic, "Spell Two", Token::Me)
        );
        assert_eq!(
            act("/MA Spell Two <T>"),
            list(Kind::Magic, "Spell Two", Token::Target)
        );
        assert_eq!(
            act("/magic Spark"),
            list(Kind::Magic, "Spark", Token::Default)
        );
        for head in ["nin", "ninjutsu", "song", "sing", "so"] {
            assert_eq!(
                act(&format!("/{head} \"X\" <bt>")),
                list(Kind::Magic, "X", Token::Battle)
            );
        }
        assert_eq!(
            act("/ja \"Some Ability\" <me>"),
            list(Kind::Ability, "Some Ability", Token::Me)
        );
        assert_eq!(
            act("/jobability Thing"),
            list(Kind::Ability, "Thing", Token::Default)
        );
        assert_eq!(
            act("/ws \"Blade Name\" <t>"),
            list(Kind::WeaponSkill, "Blade Name", Token::Target)
        );
        assert_eq!(
            act("/weaponskill \"Blade\" <bt>"),
            list(Kind::WeaponSkill, "Blade", Token::Battle)
        );
        assert_eq!(
            act("/pet \"Fight\" <t>"),
            list(Kind::Pet, "Fight", Token::Target)
        );
        for (st, token) in [
            ("<st>", Token::Sub),
            ("<stnpc>", Token::SubNpc),
            ("<stpc>", Token::SubParty),
            ("<stal>", Token::SubParty),
            ("<stpt>", Token::SubParty),
            ("<ft>", Token::Focus),
            ("<ht>", Token::Help),
        ] {
            assert_eq!(
                act(&format!("/ma \"X\" {st}")),
                list(Kind::Magic, "X", token)
            );
        }
        assert!(matches!(parse_command("/ma X <r>"), Some(Err(_))));
    }

    #[test]
    fn equipment_and_information_commands_parse() {
        for head in ["/ra", "/range", "/shoot", "/throw"] {
            assert_eq!(act(&format!("{head} <t>")), Act::Ranged(Token::Target));
        }
        let worn = |slot, item: Option<&str>| Act::Equip {
            slot,
            item: item.map(Into::into),
        };
        assert_eq!(
            act("/equip head \"Some Cap\""),
            worn(Slot::Head, Some("Some Cap"))
        );
        assert_eq!(
            act("/equip Ring2 \"Some Ring\" 10"),
            worn(Slot::RingRight, Some("Some Ring"))
        );
        assert_eq!(
            act("/equip L.ear Some Earring +1 8"),
            worn(Slot::EarLeft, Some("Some Earring +1"))
        );
        assert_eq!(act("/equip ammo"), worn(Slot::Ammo, None));
        for bad in [
            "/equip",
            "/equip hat X",
            "/equip head \"X",
            "/equip head \"X\" 40",
            "/equipset",
            "/equipset 0",
            "/equipset 201",
            "/recast",
            "/random one",
        ] {
            assert!(matches!(parse_command(bad), Some(Err(_))), "{bad}");
        }
        assert_eq!(act("/equipset 200 echo"), Act::EquipSet(199));
        assert_eq!(act("/recast \"Some Art\""), Act::Recast("Some Art".into()));
        assert_eq!(act("/random"), Act::Random(None));
        assert_eq!(act("/random 6"), Act::Random(Some(6)));
        assert_eq!(act("/targetbnpc"), Act::TargetNear(true));
        assert_eq!(act("/currency"), Act::OpenBook(Book::Currencies));
    }

    #[test]
    fn item_attack_target_heal_echo_and_chat_commands() {
        assert_eq!(
            act("/item \"Some Potion\" <me>"),
            Act::Item {
                name: "Some Potion".into(),
                target: Token::Me
            }
        );
        assert_eq!(act("/attack"), Act::Attack(Token::Default));
        assert_eq!(act("/a <bt>"), Act::Attack(Token::Battle));
        assert_eq!(act("/target <bt>"), Act::Target(Token::Battle));
        assert_eq!(act("/ta <st>"), Act::Target(Token::Sub));
        assert_eq!(act("/heal"), Act::Heal);
        assert_eq!(act("/lastsynth"), Act::LastSynth);
        assert_eq!(act("/echo Ready to go!"), Act::Echo("Ready to go!".into()));
        assert_eq!(act("/echo"), Act::Echo(String::new()));
        assert_eq!(act("/s hello there"), Act::Say("hello there".into()));
        for p in ["/p hi", "/party hi", "/l x", "/linkshell x", "/t Name hi"] {
            assert_eq!(act(p), Act::Skip, "{p}");
        }
        assert_eq!(act("/macros"), Act::OpenWindow);
        assert_eq!(act("/tutorial"), Act::OpenTutorial);
        assert_eq!(act("/objectives"), Act::Eminence);
        assert_eq!(act("/tracker"), Act::OpenTracker);
        assert_eq!(act("/map"), Act::OpenMap);
        assert_eq!(act("/missions"), Act::OpenJournal(0));
        assert_eq!(act("/quests"), Act::OpenJournal(1));
        assert_eq!(act("/titles"), Act::OpenJournal(2));
        assert_eq!(act("/treasure"), Act::OpenTreasure);
        assert_eq!(act("/sack"), Act::OpenBag(1));
        assert_eq!(act("/craftsatchel"), Act::OpenCraftingSatchel);
        assert_eq!(act("/wardrobe 8"), Act::OpenBag(10));
        assert_eq!(act("/roe"), Act::Eminence);
        assert_eq!(act("/widescan"), Act::OpenWideScan);
        assert_eq!(parse_command("/wait 2"), Some(Ok(Step::Wait(120))));
        assert_eq!(parse_command("/wait 0.5"), Some(Ok(Step::Wait(30))));
        // Not ours: emotes, /fish and plain text stay with the chat line.
        for other in ["/wave", "/fish", "/temp", "hello", "/debug warp x"] {
            assert_eq!(parse_command(other), None, "{other}");
        }
    }

    #[test]
    fn follow_assist_lockon_and_the_party_and_last_sub_target_tokens() {
        assert_eq!(act("/follow"), Act::Follow(Aim::Token(Token::Default)));
        assert_eq!(act("/follow <t>"), Act::Follow(Aim::Token(Token::Target)));
        assert_eq!(
            act("/FOLLOW <P2>"),
            Act::Follow(Aim::Token(Token::Party(2)))
        );
        assert_eq!(
            act("/follow Some Name"),
            Act::Follow(Aim::Name("Some Name".into()))
        );
        assert_eq!(
            act("/follow \"Quoted\""),
            Act::Follow(Aim::Name("Quoted".into()))
        );
        assert_eq!(act("/assist"), Act::Assist(Aim::Token(Token::Default)));
        assert_eq!(act("/as <p1>"), Act::Assist(Aim::Token(Token::Party(1))));
        assert_eq!(act("/assist <me>"), Act::Assist(Aim::Token(Token::Me)));
        assert_eq!(act("/assist Name"), Act::Assist(Aim::Name("Name".into())));
        assert_eq!(act("/lockon"), Act::LockOn);
        for (word, token) in [
            ("<lastst>", Token::LastSub),
            ("<p0>", Token::Party(0)),
            ("<p1>", Token::Party(1)),
            ("<p5>", Token::Party(5)),
        ] {
            assert_eq!(
                act(&format!("/ma \"X\" {word}")),
                list(Kind::Magic, "X", token)
            );
            assert_eq!(act(&format!("/ta {word}")), Act::Target(token));
        }
        let err = |t: &str| match parse_command(t) {
            Some(Err(e)) => e,
            other => panic!("{t}: {other:?}"),
        };
        assert!(err("/ma \"X\" <p6>").contains("Unknown target <p6>"));
        assert!(err("/follow <t> <me>").contains("one target"));
        assert!(err("/follow <zz>").contains("Unknown target"));
        assert!(err("/lockon <t>").contains("no target"));
        // The chat line takes them too.
        assert_eq!(parse_chat("/lockon"), Some(Ok(Act::LockOn)));
        assert_eq!(
            parse_chat("/follow <p1>"),
            Some(Ok(Act::Follow(Aim::Token(Token::Party(1)))))
        );
        // A macro line with a trailing wait.
        assert_eq!(
            line_steps("/assist <p1> <wait 1>"),
            vec![
                Step::Act(Act::Assist(Aim::Token(Token::Party(1)))),
                Step::Wait(60)
            ]
        );
    }

    #[test]
    fn malformed_commands_give_clear_errors() {
        let err = |t: &str| match parse_command(t) {
            Some(Err(e)) => e,
            other => panic!("{t}: {other:?}"),
        };
        assert!(err("/ma").contains("needs a name"));
        assert!(err("/ma \"Unclosed <t>").contains("closing quote"));
        assert!(err("/ma \"X\" <zz>").contains("Unknown target <zz>"));
        assert!(err("/ma \"X\" <t> extra").contains("unexpected text"));
        assert!(err("/ws <t>").contains("needs a name"));
        assert!(err("/item").contains("needs a name"));
        assert!(err("/ta").contains("needs a target"));
        assert!(err("/attack <bt> <t>").contains("only a target"));
        assert!(err("/wait").contains("needs seconds"));
        assert!(err("/wait 61").contains("0 to 60"));
        assert!(err("/wait -1").contains("0 to 60"));
        assert!(err("/s").contains("say"));
        // The chat line refuses /wait and the absent channels.
        assert!(parse_chat("/wait 1")
            .unwrap()
            .unwrap_err()
            .contains("macros"));
        assert!(parse_chat("/p hi").unwrap().is_err());
        assert_eq!(parse_chat("/heal"), Some(Ok(Act::Heal)));
        assert_eq!(parse_chat("/wave"), None);
    }

    #[test]
    fn command_heads_do_not_shadow_emotes() {
        for head in [
            "ma",
            "magic",
            "nin",
            "ninjutsu",
            "song",
            "sing",
            "so",
            "ja",
            "jobability",
            "ws",
            "weaponskill",
            "pet",
            "item",
            "attack",
            "a",
            "target",
            "ta",
            "heal",
            "wait",
            "echo",
            "s",
            "say",
            "sh",
            "shout",
            "y",
            "yell",
            "p",
            "party",
            "l",
            "linkshell",
            "l2",
            "linkshell2",
            "t",
            "tell",
            "macro",
            "macros",
            "tutorial",
            "journal",
            "missions",
            "mission",
            "quests",
            "quest",
            "titles",
            "title",
            "objectives",
            "roe",
            "tracker",
            "follow",
            "assist",
            "as",
            "lockon",
        ] {
            assert!(
                world_core::emote::Request::from_chat(&format!("/{head}")).is_none(),
                "/{head} is an emote"
            );
        }
    }

    #[test]
    fn macro_lines_become_steps_with_trailing_waits() {
        assert_eq!(
            line_steps("/ma \"X\" <me> <wait 3>"),
            [
                Step::Act(list(Kind::Magic, "X", Token::Me)),
                Step::Wait(180)
            ]
        );
        assert_eq!(line_steps("   "), []);
        assert_eq!(line_steps("/wave"), [Step::Act(Act::Chat("/wave".into()))]);
        assert_eq!(line_steps("hello"), [Step::Act(Act::Chat("hello".into()))]);
        assert!(matches!(
            line_steps("/ma").as_slice(),
            [Step::Act(Act::Invalid(_))]
        ));
        assert!(matches!(
            line_steps("/heal <wait 99>").as_slice(),
            [Step::Act(Act::Invalid(_))]
        ));
    }

    #[test]
    fn the_runner_plays_one_line_a_tick_and_honours_waits() {
        let m = Macro {
            title: "Test".into(),
            lines: [
                "/echo one".into(),
                "/wait 2".into(),
                "/echo two".into(),
                "/echo three <wait 1>".into(),
                String::new(),
                "/echo four".into(),
            ],
        };
        let mut runner = Runner::default();
        runner.start(macro_steps(&m), 100, "Test".into());
        let mut seen = Vec::new();
        for tick in 100..400u64 {
            if let Some(Act::Echo(text)) = runner.next(tick) {
                seen.push((text, tick));
            }
        }
        assert_eq!(
            seen,
            [
                ("one".to_string(), 100),
                ("two".to_string(), 220),
                ("three".to_string(), 221),
                ("four".to_string(), 281),
            ]
        );
        assert!(!runner.running());
        // A new macro replaces the running one.
        runner.start(macro_steps(&m), 0, "A".into());
        assert_eq!(runner.next(0), Some(Act::Echo("one".into())));
        runner.start(vec![Step::Act(Act::Heal)], 1, "B".into());
        assert_eq!(runner.next(1), Some(Act::Heal));
        assert_eq!(runner.next(500), None);
        assert_eq!(runner.label(), "B");
    }

    #[test]
    fn files_round_trip() {
        let mut p = Palette {
            book: 3,
            set: 9,
            ..Default::default()
        };
        let mut m = Macro {
            title: "A very long title".into(),
            ..Default::default()
        };
        m.lines[0] = "/ma \"X\" <me>".into();
        m.lines[5] = "/echo = equals = kept".into();
        p.put(0, 0, 0, m.clone());
        p.put(19, 9, 19, m.clone());
        p.put(
            2,
            4,
            10,
            Macro {
                title: "Only".into(),
                ..Default::default()
            },
        );
        p.put(1, 1, 1, Macro::default());
        assert_eq!(p.len(), 3, "an empty macro is not stored");
        let text = serialize(&p);
        assert!(text.contains("version = 1"));
        assert!(text.contains("1.1.c1.title = A very l\n"), "{text}");
        assert!(text.contains("20.10.a10.6 = /echo = equals = kept\n"));
        assert!(text.contains("3.5.a1.title = Only\n"));
        let (back, warnings) = parse(&text).unwrap();
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(back, p);
        assert_eq!(back.book, 3);
        assert_eq!(back.set, 9);
        assert_eq!(back.get(0, 0, 0).unwrap().title, "A very l");
        assert_eq!(
            back.get(19, 9, 19).unwrap().lines[5],
            "/echo = equals = kept"
        );
    }

    #[test]
    fn damaged_files_skip_bad_lines_or_are_refused() {
        assert!(parse("1.1.c1.title = X\n").is_err(), "no version");
        assert!(parse("version = 2\n").is_err(), "newer version");
        let text = "version = 1\n\
                    book = 99\n\
                    set = 0\n\
                    garbage line\n\
                    1.1.c1.title = Good\n\
                    1.1.c1.1 = /heal\n\
                    1.1.x1.1 = /heal\n\
                    1.1.c11.1 = /heal\n\
                    21.1.c1.1 = /heal\n\
                    1.1.c2.7 = /heal\n\
                    1.1.c2 = /heal\n\
                    1.1.cz.1 = /heal\n\
                    \u{1}1.1.c3.1 = /heal\n";
        let (p, warnings) = parse(text).unwrap();
        assert_eq!(warnings.len(), 10, "{warnings:?}");
        assert_eq!((p.book, p.set), (0, 0));
        assert_eq!(p.len(), 1);
        let m = p.get(0, 0, 0).unwrap();
        assert_eq!((m.title.as_str(), m.lines[0].as_str()), ("Good", "/heal"));
        // Control characters never reach a stored line.
        let (p, _) = parse("version = 1\n1.1.c1.1 = a\u{7}b\n").unwrap();
        assert_eq!(p.get(0, 0, 0).unwrap().lines[0], "ab");
    }

    #[test]
    fn names_digits_and_paths() {
        assert!(label_matches("Spell II", &name_key("spell ii")));
        assert!(label_matches("Some-Thing's", &name_key("somethings")));
        assert!(label_matches("Helper (in party)", &name_key("Helper")));
        assert!(!label_matches("Spell II", &name_key("Spell")));
        assert!(!label_matches("Spell", ""));
        assert!(label_matches("Pet: Fight", &name_key("Fight")));
        assert!(label_matches(
            "Sing Valor Minuet",
            &name_key("Valor Minuet")
        ));
        assert!(label_matches("Summon Ifrit", &name_key("Ifrit")));
        assert!(label_matches("Ready: Foot Kick", &name_key("foot kick")));
        assert_eq!(digit_index(KeyCode::Digit1), Some(0));
        assert_eq!(digit_index(KeyCode::Digit0), Some(9));
        assert_eq!(digit_index(KeyCode::KeyA), None);
        assert_eq!(slot_name(0), "Ctrl+1");
        assert_eq!(slot_name(9), "Ctrl+0");
        assert_eq!(slot_name(10), "Alt+1");
        let root = Path::new("/saves");
        let path = store_path(root, "Traveler");
        assert!(path.to_string_lossy().ends_with(".macros"));
        assert_eq!(
            path.with_extension("hotbar"),
            crate::play::hotbar_store_path(root, "Traveler")
        );
    }
}
