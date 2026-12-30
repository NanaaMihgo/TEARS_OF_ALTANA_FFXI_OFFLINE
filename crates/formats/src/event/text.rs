//! The zone event message (dialogue) file and its text control codes.
//!
//! Layout: u32 `(file size − 4) | 0x10000000`; byte 3 = 0x10 marks the body
//! as obfuscated (every byte from offset 4 XOR 0x80). The body starts with
//! a u32 offset table; string i starts at body offset `off[i]` and the
//! table holds `off[0] / 4` entries. Strings are NUL-terminated in the
//! client's multibyte encoding (ASCII plus two-byte Shift-JIS-style
//! sequences) with the control codes decoded by [`tokens`].
use crate::{io, FormatError, FormatResult};

/// Largest accepted message file.
pub const MAX_FILE: usize = 32 * 1024 * 1024;
const MAX_STRINGS: usize = 200_000;

/// A parsed event message file: every string's raw bytes (de-obfuscated,
/// up to the next string; the tokeniser stops at the terminator).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MessageFile {
    strings: Vec<Vec<u8>>,
}

impl MessageFile {
    pub fn parse(bytes: &[u8]) -> FormatResult<Self> {
        let invalid = FormatError::InvalidEvent;
        if bytes.len() < 8 || bytes.len() > MAX_FILE {
            return Err(invalid("message file size"));
        }
        let head = io::u32_at(bytes, 0)?;
        if (head & 0x0FFF_FFFF) as usize != bytes.len() - 4 {
            return Err(invalid("message file declared size"));
        }
        let body: Vec<u8> = if bytes[3] == 0x10 {
            bytes[4..].iter().map(|b| b ^ 0x80).collect()
        } else {
            bytes[4..].to_vec()
        };
        let first = io::u32_at(&body, 0)? as usize;
        if !first.is_multiple_of(4) || first == 0 || first > body.len() || first / 4 > MAX_STRINGS {
            return Err(invalid("message offset table"));
        }
        let count = first / 4;
        let mut starts = Vec::with_capacity(count);
        for i in 0..count {
            let start = io::u32_at(&body, i * 4)? as usize;
            if start < first || start > body.len() {
                return Err(invalid("message offset outside the body"));
            }
            starts.push(start);
        }
        // A string runs to the next string's start (control-code arguments
        // can be zero bytes, so the terminator is found by the tokeniser).
        let mut sorted = starts.clone();
        sorted.sort_unstable();
        sorted.dedup();
        let mut strings = Vec::with_capacity(count);
        for start in starts {
            let next = sorted.partition_point(|s| *s <= start);
            let end = sorted.get(next).copied().unwrap_or(body.len());
            strings.push(body[start..end].to_vec());
        }
        Ok(Self { strings })
    }

    pub fn len(&self) -> usize {
        self.strings.len()
    }

    pub fn is_empty(&self) -> bool {
        self.strings.is_empty()
    }

    /// The raw bytes of message `n`.
    pub fn get(&self, n: usize) -> Option<&[u8]> {
        self.strings.get(n).map(Vec::as_slice)
    }

    /// Rebuild from raw strings (cache round trips).
    pub fn from_strings(strings: Vec<Vec<u8>>) -> Self {
        Self { strings }
    }
}

/// One element of a message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Token {
    /// Printable text (multibyte punctuation mapped to ASCII).
    Text(String),
    /// 0x07: new line (also separates choice options).
    NewLine,
    /// 0x08: the player's name.
    PlayerName,
    /// 0x09: the speaker's / other party's name.
    SpeakerName,
    /// 0x0A n: a decimal number from numeric parameter n.
    Number(u8),
    /// 0x0C n [a/b/…]: the alternative chosen by numeric parameter n.
    Pick {
        slot: u8,
        options: Vec<String>,
    },
    /// 0x7F 0x85 [male/female]: picked by the player's gender.
    Gender(Vec<String>),
    /// 0x0B: the choice options start (the text before is the question).
    ChoiceStart,
    /// 0x7F 0x31: end of page, wait for the confirm key.
    Confirm,
    /// 0x7F 0x34/0x35/0x36 n: auto-advance after n units.
    AutoAdvance {
        code: u8,
        units: u8,
    },
    /// 0x02 / 0x03: message window position.
    WindowX(u16),
    WindowY(u16),
    /// 0x05, 0x10, 0x11, 0x12, 0x13, 0x16, 0x18, 0x19, 0x1A, 0x1C: a name
    /// or number from a parameter slot (one argument byte each; the
    /// client's message parser, see the module notes).
    Parameter {
        code: u8,
        slot: u8,
    },
    /// 0x0D / 0x0E n: a sound from a parameter slot.
    Sound {
        code: u8,
        slot: u8,
    },
    /// 0x14 n: the seconds in numeric parameter n as `h:mm:ss` (the
    /// client's parser reads one argument byte; it was read as none before).
    Elapsed(u8),
    /// 0x17 n: the speaker plays routine n of the client's 21-tag list
    /// (`exp0` .. `daz0`, the Mog House moogle's). No text.
    Routine(u8),
    /// 0x01 L `%` (0x25) and 0x80 + n: the plural name of the item whose id
    /// is numeric parameter n ("Fire crystals are not suitable ..."). Slot
    /// as [`Token::ItemName`]'s.
    ItemPlural {
        slot: u8,
        flags: Vec<u8>,
    },
    /// 0x01 L `)` (0x29) <count> <item>: the item named by the second
    /// operand's parameter, singular when the first operand's parameter is
    /// 1, plural otherwise ("Deliver 3 <bronze swords> to ..."). Operands
    /// as [`Token::TitleName`]'s.
    CountedItem {
        count: Operand,
        item: Operand,
    },
    /// 0x01 L 0x03 <operand>: a count before an item name: the article of
    /// the item that follows when the operand's parameter is 1, otherwise
    /// the number ("You obtain <a> bronze sword" / "<3> bronze swords").
    Count(Operand),
    /// A name the caller has filled in for a name segment (owned lines);
    /// formatted like a name, so a preceding `7F 80` capital applies.
    Name(String),
    /// 0x1E / 0x1F x: colour / style change.
    Style {
        code: u8,
        value: u8,
    },
    /// 0x01 L …: an embedded segment (other than the item forms below).
    Embedded(Vec<u8>),
    /// 0x01 L with `#` (0x23) or `$` (0x24) and 0x80 + n: the name of the
    /// item whose id is numeric parameter n (the remaining segment bytes,
    /// 0x80-based, are kept). Reading of owned opening text: LIKELY.
    ItemName {
        mode: u8,
        slot: u8,
        flags: Vec<u8>,
    },
    /// re781: 0x01 L with `3` (0x33) or `6` (0x36) and 0x80 + n: the name
    /// of the key item whose id is numeric parameter n (the same parameter
    /// reading as [`Token::ItemName`]); `6` names it with its article ("the
    /// Zeruhn report", "a letter to the consuls"). Owned text: "Obtained key
    /// item: <3>", "You should receive <6> from Monarlais Halver". LIKELY.
    KeyItemName {
        article: bool,
        slot: u8,
        flags: Vec<u8>,
    },
    /// re848: 0x01 L 0x12 <operand>: the name of the title whose id is the
    /// numeric parameter the operand names (clean-room reading of the
    /// owned client, `SPEC-event-text-titles-re848.md`). The operand is a
    /// slot number (`literal`, the 4-byte form `0x82 b1 b2 b3`) or, in its
    /// 1-byte form (bit 0x40), a reference slot that holds the slot
    /// number. Slots 0..7 are zone work 0x1002..0x1009, 8..39 zone work
    /// 0x1700..0x171F. The title changers' menu rows (Southern San
    /// d'Oria message 8947: `12 82 NN 80 80`, slot NN - 0x80). CONFIRMED.
    TitleName {
        literal: bool,
        value: u16,
    },
    /// re871: 0x01 L 0x38 <operand>: the name of the area whose number is
    /// the numeric parameter the operand names (the operand as
    /// [`Token::TitleName`]'s). Owned text: Rala Waterways 8003 "... will
    /// be transported to <8>." and 8005 "Now entering <8>." (5511, its
    /// first parameter the zone), Western Adoulin 8306's Home Point menu
    /// rows, "attuned to the enigmatic device in <8>!". LIKELY.
    ZoneName {
        literal: bool,
        value: u16,
    },
    /// 0x01 01 01: the indefinite article of the item name that follows
    /// ("a"/"an" from the item's grammar). Reading of owned text: LIKELY.
    Article,
    /// Other 0x7F codes, passed to the pager, with any alternative list
    /// that follows them. [`format`] expands `7F 80 n` (the next name's
    /// case), `7F 92 n [one/many]` (a plural pair) and `7F 94 n` (two
    /// digits).
    Pager {
        code: u8,
        args: Vec<u8>,
        options: Vec<String>,
    },
    /// An unlisted single control byte.
    Control(u8),
}

fn two_byte(lead: u8, trail: u8) -> &'static str {
    match (lead, trail) {
        (0x81, 0x40) => " ",
        (0x81, 0x41 | 0x43) => ",",
        (0x81, 0x42 | 0x44) => ".",
        (0x81, 0x46) => ":",
        (0x81, 0x47) => ";",
        (0x81, 0x48) => "?",
        (0x81, 0x49) => "!",
        (0x81, 0x5B..=0x5D) => "-",
        (0x81, 0x60) => "~",
        (0x81, 0x63) => "...",
        (0x81, 0x65 | 0x66) => "'",
        (0x81, 0x67 | 0x68) => "\"",
        (0x81, 0x69) => "(",
        (0x81, 0x6A) => ")",
        (0x81, 0x6D) => "[",
        (0x81, 0x6E) => "]",
        (0x81, 0x7B) => "+",
        (0x81, 0x7C) => "-",
        (0x81, 0x81) => "=",
        (0x81, 0x83) => "<",
        (0x81, 0x84) => ">",
        (0x81, 0x96) => "*",
        (0x81, 0x75..=0x78) | (0x87, 0xB2 | 0xB3) => "\"",
        _ => "?",
    }
}

/// re841: a two-byte code as text; the client's gaiji (0xEF1F..0xEF2F:
/// element icons, auto-translate brackets) as `text_codes` characters.
///
/// The client's Latin letters `85 9F` .. `85 DE` are Latin-1 0xC0 .. 0xFF
/// (its case routine moves `85 BF..D5` down by 0x20 to the capitals; the
/// German and French tables write é as `85 C8`, ü as `85 DB`, ß as `85 BE`,
/// × as `85 B6`).
fn push_two_byte(s: &mut String, lead: u8, trail: u8) {
    match crate::text_codes::gaiji(u16::from_be_bytes([lead, trail])) {
        Some(c) => s.push(c),
        None if lead == 0x85 && (0x9F..=0xDE).contains(&trail) => s.push(char::from(trail + 0x21)),
        None => s.push_str(two_byte(lead, trail)),
    }
}

fn is_lead(b: u8) -> bool {
    matches!(b, 0x81..=0x9F | 0xE0..=0xFC)
}

/// Read a `[a/b/c]` list starting at `at`; returns options and the index
/// after `]`.
fn bracket_list(raw: &[u8], at: usize) -> FormatResult<(Vec<String>, usize)> {
    if raw.get(at) != Some(&b'[') {
        return Err(FormatError::InvalidEvent("alternative list without '['"));
    }
    let end = raw[at..]
        .iter()
        .position(|b| *b == b']')
        .map(|n| at + n)
        .ok_or(FormatError::InvalidEvent("alternative list without ']'"))?;
    let options = raw[at + 1..end]
        .split(|b| *b == b'/')
        .map(decode_plain)
        .collect();
    Ok((options, end + 1))
}

/// Decode bytes without control codes to text (a Trust line of the
/// client's Trust message table, for one).
pub fn plain(raw: &[u8]) -> String {
    decode_plain(raw)
}

/// Decode bytes without control codes to text.
fn decode_plain(raw: &[u8]) -> String {
    let mut s = String::new();
    let mut i = 0;
    while i < raw.len() {
        let b = raw[i];
        if is_lead(b) && i + 1 < raw.len() {
            push_two_byte(&mut s, b, raw[i + 1]);
            i += 2;
        } else {
            if (0x20..0x7F).contains(&b) {
                s.push(b as char);
            }
            i += 1;
        }
    }
    s
}

/// Tokenise one message.
pub fn tokens(raw: &[u8]) -> FormatResult<Vec<Token>> {
    let mut out = Vec::new();
    let mut text = String::new();
    let mut i = 0;
    let arg = |at: usize| {
        raw.get(at).copied().ok_or(FormatError::InvalidEvent(
            "control code past the end of the message",
        ))
    };
    macro_rules! flush {
        () => {
            if !text.is_empty() {
                out.push(Token::Text(std::mem::take(&mut text)));
            }
        };
    }
    while i < raw.len() {
        let b = raw[i];
        if b >= 0x20 && b != 0x7F {
            if is_lead(b) {
                let t = arg(i + 1)?;
                push_two_byte(&mut text, b, t);
                i += 2;
            } else {
                if b < 0x80 {
                    text.push(b as char);
                }
                i += 1;
            }
            continue;
        }
        flush!();
        match b {
            0x00 => break,
            0x01 => {
                let len = arg(i + 1)? as usize;
                let seg = raw
                    .get(i + 2..i + 2 + len)
                    .ok_or(FormatError::InvalidEvent("embedded segment"))?;
                out.push(match seg {
                    [mode @ (0x23 | 0x24), slot @ 0x80..=0xFF, flags @ ..] => Token::ItemName {
                        mode: *mode,
                        slot: slot & 0x7F,
                        flags: flags.to_vec(),
                    },
                    [0x25, slot @ 0x80..=0xFF, flags @ ..] => Token::ItemPlural {
                        slot: slot & 0x7F,
                        flags: flags.to_vec(),
                    },
                    [0x03, rest @ ..] => match Operand::read(rest) {
                        Some((op, _)) => Token::Count(op),
                        None => Token::Embedded(seg.to_vec()),
                    },
                    [0x29, rest @ ..] => match Operand::read(rest).and_then(|(count, used)| {
                        Operand::read(&rest[used..]).map(|(item, _)| (count, item))
                    }) {
                        Some((count, item)) => Token::CountedItem { count, item },
                        None => Token::Embedded(seg.to_vec()),
                    },
                    [mode @ (0x33 | 0x36), slot @ 0x80..=0xFF, flags @ ..] => Token::KeyItemName {
                        article: *mode == 0x36,
                        slot: slot & 0x7F,
                        flags: flags.to_vec(),
                    },
                    [0x01] => Token::Article,
                    [0x12, operand @ ..] => match operand {
                        [b, ..] if b & 0x40 != 0 => Token::TitleName {
                            literal: false,
                            value: u16::from(b & 0x3F),
                        },
                        [b, b1, b2, b3, ..] if b & 0x3F == 2 => Token::TitleName {
                            literal: true,
                            value: u16::from(b1 & 0x7F)
                                | u16::from(b2 & 0x7F) << 7
                                | u16::from(b3 & 3) << 14,
                        },
                        _ => Token::Embedded(seg.to_vec()),
                    },
                    // re871: `8` (0x38) and the same operand forms: an area
                    // name.
                    [0x38, operand @ ..] => match operand {
                        [b, ..] if b & 0x40 != 0 => Token::ZoneName {
                            literal: false,
                            value: u16::from(b & 0x3F),
                        },
                        [b, b1, b2, b3, ..] if b & 0x3F == 2 => Token::ZoneName {
                            literal: true,
                            value: u16::from(b1 & 0x7F)
                                | u16::from(b2 & 0x7F) << 7
                                | u16::from(b3 & 3) << 14,
                        },
                        _ => Token::Embedded(seg.to_vec()),
                    },
                    _ => Token::Embedded(seg.to_vec()),
                });
                i += 2 + len;
            }
            0x02 | 0x03 => {
                let v = u16::from_le_bytes([arg(i + 1)?, arg(i + 2)?]);
                out.push(if b == 2 {
                    Token::WindowX(v)
                } else {
                    Token::WindowY(v)
                });
                i += 3;
            }
            0x05 | 0x10 | 0x11 | 0x12 | 0x13 | 0x16 | 0x18 | 0x19 | 0x1A | 0x1C => {
                out.push(Token::Parameter {
                    code: b,
                    slot: arg(i + 1)?,
                });
                i += 2;
            }
            0x07 => {
                out.push(Token::NewLine);
                i += 1;
            }
            0x08 => {
                out.push(Token::PlayerName);
                i += 1;
            }
            0x09 => {
                out.push(Token::SpeakerName);
                i += 1;
            }
            0x0A => {
                out.push(Token::Number(arg(i + 1)?));
                i += 2;
            }
            0x0B => {
                out.push(Token::ChoiceStart);
                i += 1;
            }
            0x0C => {
                let slot = arg(i + 1)?;
                if raw.get(i + 2) == Some(&b'[') {
                    let (options, next) = bracket_list(raw, i + 2)?;
                    out.push(Token::Pick { slot, options });
                    i = next;
                } else {
                    // A few owned strings carry no list: print the number.
                    out.push(Token::Number(slot));
                    i += 2;
                }
            }
            0x0D | 0x0E => {
                out.push(Token::Sound {
                    code: b,
                    slot: arg(i + 1)?,
                });
                i += 2;
            }
            0x14 => {
                out.push(Token::Elapsed(arg(i + 1)?));
                i += 2;
            }
            0x17 => {
                out.push(Token::Routine(arg(i + 1)?));
                i += 2;
            }
            0x1E | 0x1F => {
                out.push(Token::Style {
                    code: b,
                    value: arg(i + 1)?,
                });
                i += 2;
            }
            0x7F => {
                let code = arg(i + 1)?;
                match code {
                    0x85 => {
                        let (options, next) = bracket_list(raw, i + 2)?;
                        out.push(Token::Gender(options));
                        i = next;
                    }
                    0x31 => {
                        out.push(Token::Confirm);
                        i += 2;
                    }
                    0x34..=0x36 => {
                        out.push(Token::AutoAdvance {
                            code,
                            units: arg(i + 2)?,
                        });
                        i += 3;
                    }
                    0x38 => {
                        out.push(Token::Pager {
                            code,
                            args: vec![arg(i + 2)?, arg(i + 3)?],
                            options: vec![],
                        });
                        i += 4;
                    }
                    _ => {
                        // Codes from 0x80 up (other than 0x85) carry one
                        // argument byte; any code may be followed by an
                        // alternative list (e.g. 0x92 n [/s], a plural).
                        let args = if code >= 0x80 {
                            vec![arg(i + 2)?]
                        } else {
                            vec![]
                        };
                        i += 2 + args.len();
                        let options = if raw.get(i) == Some(&b'[') {
                            let (options, next) = bracket_list(raw, i)?;
                            i = next;
                            options
                        } else {
                            vec![]
                        };
                        out.push(Token::Pager {
                            code,
                            args,
                            options,
                        });
                    }
                }
            }
            other => {
                out.push(Token::Control(other));
                i += 1;
            }
        }
    }
    flush!();
    Ok(out)
}

/// Values the formatter substitutes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Context {
    pub player: String,
    pub speaker: String,
    pub female: bool,
    /// Numeric parameters (zone work 0x1002..0x1009).
    pub numbers: [i32; 8],
    /// Item names by item id: the singular log name and whether its
    /// article is "an" (owned item data, grammar word 1). re781: key-item
    /// names share the map under [`KEY_ITEM`] + id (the name) and
    /// [`KEY_ITEM_WITH_ARTICLE`] + id (the name after its article).
    pub items: std::collections::BTreeMap<i32, (String, bool)>,
    /// re848: zone work 0x1700..0x171F (parameter slots 8..39 of the
    /// title-name segment).
    pub work_1700: [i32; 32],
}

/// re848: where the formatter finds title names (the owned title table,
/// `ROM/180/78.DAT`, row = title id). Set once by the presenter; unset,
/// a title name formats as nothing.
static TITLE_NAMES: std::sync::OnceLock<fn(u16) -> Option<String>> = std::sync::OnceLock::new();

/// re848: install the title-name lookup (first call wins).
pub fn set_title_names(lookup: fn(u16) -> Option<String>) {
    let _ = TITLE_NAMES.set(lookup);
}

/// re871: where the formatter finds area names (by area number). Set once
/// by the presenter; unset, an area name formats as nothing (as before).
static ZONE_NAMES: std::sync::OnceLock<fn(u16) -> Option<String>> = std::sync::OnceLock::new();

/// re871: install the area-name lookup (first call wins).
pub fn set_zone_names(lookup: fn(u16) -> Option<String>) {
    let _ = ZONE_NAMES.set(lookup);
}

/// Where the formatter finds the name of an item [`Context::items`] does not
/// hold: the name and whether it takes "an". Set once by the presenter from
/// the install's item records, so an events cache baked before an event's
/// items were listed still names them; unset, such a name is nothing.
static ITEM_NAMES: std::sync::OnceLock<ItemLookup> = std::sync::OnceLock::new();
type ItemLookup = fn(u16) -> Option<(String, bool)>;

/// Install the item-name lookup (first call wins).
pub fn set_item_names(lookup: ItemLookup) {
    let _ = ITEM_NAMES.set(lookup);
}

/// Item `id`'s name from the presenter's lookup.
fn looked_up(id: i32) -> Option<(String, bool)> {
    let id = u16::try_from(id).ok().filter(|id| *id != 0)?;
    ITEM_NAMES.get().and_then(|f| f(id))
}

/// re781: where key-item names sit in [`Context::items`] (and the events
/// cache's item table): key item `id` (below 2^24) at `KEY_ITEM + id`, its
/// article form at `KEY_ITEM_WITH_ARTICLE + id`. Item ids stay below 2^16.
pub const KEY_ITEM: i32 = 0x4000_0000;
pub const KEY_ITEM_WITH_ARTICLE: i32 = 0x5000_0000;
/// Largest key-item id the shared map holds.
pub const KEY_ITEM_IDS: i32 = 0x0100_0000;
/// Where item plural names sit in [`Context::items`] (and the events
/// cache's item table): item `id` (below [`ITEM_IDS`]) at `ITEM_PLURAL + id`.
pub const ITEM_PLURAL: i32 = 0x6000_0000;
/// Item ids stay below this.
pub const ITEM_IDS: i32 = 0x0001_0000;

/// `s` with its first letter's case set by a `7F 80` mode: 1 and 2 upper,
/// 3 lower, anything else as it is.
fn with_case(s: &str, mode: u8) -> String {
    let mut chars = s.chars();
    match (mode, chars.next()) {
        (1 | 2, Some(c)) => c.to_uppercase().chain(chars).collect(),
        (3, Some(c)) => c.to_lowercase().chain(chars).collect(),
        _ => s.to_string(),
    }
}

impl Context {
    /// re848: numeric parameter slot `n` (0..7: 0x1002..0x1009, 8..39:
    /// 0x1700..0x171F); `None` past slot 39.
    fn slot(&self, n: u16) -> Option<i32> {
        let n = usize::from(n);
        if n < 8 {
            Some(self.numbers[n])
        } else {
            self.work_1700.get(n - 8).copied()
        }
    }
    /// re848: the title a title-name segment names.
    fn title(&self, literal: bool, value: u16) -> Option<u16> {
        let n = if literal {
            value
        } else {
            u16::try_from(self.slot(value)?).ok()?
        };
        u16::try_from(self.slot(n)?).ok()
    }
    /// Numeric parameter `n` of a number, item or key-item segment: the
    /// same slots as a title's ([`Self::slot`]). A long menu's rows name
    /// their key items and prices through slots 8 and up (the map vendors'
    /// sixteen rows a page: owned Port San d'Oria 567).
    fn number(&self, n: u8) -> Option<i32> {
        self.slot(u16::from(n))
    }
    /// The parameter an operand names (a reference operand reads its
    /// slot number from the parameter it names first).
    fn operand(&self, op: Operand) -> Option<i32> {
        let n = if op.literal {
            op.value
        } else {
            u16::try_from(self.slot(op.value)?).ok()?
        };
        self.slot(n)
    }
    /// Item `id`'s singular log name, or with `plural` its plural (the
    /// singular when the table holds no plural for it).
    fn item_form(&self, id: i32, plural: bool) -> Option<String> {
        if !(0..ITEM_IDS).contains(&id) {
            return None;
        }
        plural
            .then(|| self.items.get(&(ITEM_PLURAL + id)))
            .flatten()
            .or_else(|| self.items.get(&id))
            .cloned()
            .or_else(|| looked_up(id))
            .map(|(name, _)| name)
    }
    /// Item `id`'s name: the events cache's, else the presenter's.
    fn item_id(&self, id: i32) -> Option<(String, bool)> {
        self.items.get(&id).cloned().or_else(|| looked_up(id))
    }
    fn item(&self, slot: u8) -> Option<(String, bool)> {
        self.item_id(self.number(slot)?)
    }
    /// Whether the events cache itself names the item of parameter `slot`.
    fn baked_item(&self, slot: u8) -> bool {
        self.number(slot)
            .is_some_and(|id| self.items.contains_key(&id))
    }
    /// re781: the key item named through parameter `slot`.
    fn key_item(&self, slot: u8, article: bool) -> Option<&(String, bool)> {
        let id = self.number(slot)?;
        if !(0..KEY_ITEM_IDS).contains(&id) {
            return None;
        }
        let base = if article {
            KEY_ITEM_WITH_ARTICLE
        } else {
            KEY_ITEM
        };
        self.items.get(&(base + id))
    }
    /// re781: [`Self::item_slot`] for a key-item segment.
    fn key_item_slot(&self, slot: u8, flags: &[u8], article: bool) -> u8 {
        flags
            .first()
            // Parameters 0-7, and 8-32 of a long menu's rows.
            .filter(|f| (0x80..=0xA0).contains(*f))
            .map(|f| f - 0x80)
            .filter(|n| self.key_item(*n, article).is_some())
            .unwrap_or(slot)
    }
    /// Gate N1: the parameter an item-name segment reads. Owned text names
    /// several items in one message with the same second byte and a third
    /// byte 0x80 + n that differs per item (Bastok Markets message 6518: n =
    /// 4..7, the parameters its script sets to the four doll parts), so when
    /// parameter n holds a named item, n is read (the literal [`Operand`]
    /// form: Selbina's Isacio names parameter 0); otherwise the second byte's
    /// slot, where some of the engine's own events put their item. A name
    /// the events cache holds decides before one only the presenter knows.
    fn item_slot(&self, slot: u8, flags: &[u8]) -> u8 {
        let Some(n) = flags
            .first()
            .filter(|f| (0x80..=0xA0).contains(*f))
            .map(|f| f - 0x80)
        else {
            return slot;
        };
        if self.baked_item(n) || !self.baked_item(slot) && self.item(n).is_some() {
            n
        } else {
            slot
        }
    }
}

/// A segment operand (the client's 16-bit operand form): a literal slot
/// number (`0x82 b1 b2 b3`, 7 bits a byte) or, with bit 0x40, a reference
/// slot whose parameter holds the slot number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Operand {
    pub literal: bool,
    pub value: u16,
}

impl Operand {
    /// Read one operand at the start of `b`: the operand and its length.
    pub fn read(b: &[u8]) -> Option<(Operand, usize)> {
        match b {
            [x, ..] if x & 0x40 != 0 => Some((
                Operand {
                    literal: false,
                    value: u16::from(x & 0x3F),
                },
                1,
            )),
            [x, b1, b2, b3, ..] if x & 0x3F == 2 => Some((
                Operand {
                    literal: true,
                    value: u16::from(b1 & 0x7F)
                        | u16::from(b2 & 0x7F) << 7
                        | u16::from(b3 & 3) << 14,
                },
                4,
            )),
            _ => None,
        }
    }
}

/// How a page ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PageEnd {
    /// Wait for the confirm key (0x7F 0x31).
    pub confirm: bool,
    /// Auto-advance after this many units (0x7F 0x34..0x36), if any.
    pub auto_units: Option<u8>,
}

/// A formatted message: its pages, an optional choice, and any window
/// position it sets.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Formatted {
    /// Page text, lines separated by '\n'.
    pub pages: Vec<(String, PageEnd)>,
    /// The choice options after 0x0B (the last page holds the question).
    pub options: Vec<String>,
    /// The item each option names (its id), beside `options`.
    pub option_items: Vec<Option<u16>>,
    pub window: (Option<u16>, Option<u16>),
}

/// Format a tokenised message with the substitution context.
pub fn format(tokens: &[Token], ctx: &Context) -> Formatted {
    let mut out = Formatted::default();
    let mut page = String::new();
    let mut end = PageEnd::default();
    let mut in_choice = false;
    let mut option = String::new();
    let mut option_item = None;
    let push = |s: &str, page: &mut String, option: &mut String, in_choice: bool| {
        if in_choice {
            option.push_str(s);
        } else {
            page.push_str(s);
        }
    };
    // `7F 80 n`: the case of the next name's first letter (the client
    // applies it to the next name or segment phrase it writes, then
    // clears it).
    let case = std::cell::Cell::new(0u8);
    let cased = |s: &str| -> String { with_case(s, case.take()) };
    for (at, t) in tokens.iter().enumerate() {
        match t {
            Token::Text(s) => {
                // An article left without a following name leaves no
                // doubled space.
                let s = if page.ends_with(' ') && !in_choice {
                    s.strip_prefix(' ').unwrap_or(s)
                } else {
                    s
                };
                push(s, &mut page, &mut option, in_choice)
            }
            Token::ItemName { slot, flags, .. } => {
                let n = ctx.item_slot(*slot, flags);
                if let Some((name, _)) = ctx.item(n) {
                    if in_choice {
                        option_item = ctx.number(n).and_then(|id| u16::try_from(id).ok());
                    }
                    push(&cased(&name), &mut page, &mut option, in_choice)
                }
            }
            Token::ItemPlural { slot, flags } => {
                let n = ctx.item_slot(*slot, flags);
                if let Some(name) = ctx.number(n).and_then(|id| ctx.item_form(id, true)) {
                    push(&cased(&name), &mut page, &mut option, in_choice)
                }
            }
            Token::CountedItem { count, item } => {
                let many = ctx.operand(*count).is_some_and(|c| c != 1);
                if let Some(name) = ctx.operand(*item).and_then(|id| ctx.item_form(id, many)) {
                    push(&cased(&name), &mut page, &mut option, in_choice)
                }
            }
            Token::Name(name) => push(&cased(name), &mut page, &mut option, in_choice),
            Token::Count(op) => {
                let v = ctx.operand(*op).unwrap_or(0);
                if v == 1 {
                    // The article of the item that follows.
                    let an = tokens[at + 1..].iter().find_map(|t| match t {
                        Token::CountedItem { item, .. } => Some(
                            ctx.operand(*item)
                                .and_then(|id| ctx.item_id(id))
                                .is_some_and(|(_, an)| an),
                        ),
                        Token::ItemName { slot, flags, .. } => Some(
                            ctx.item(ctx.item_slot(*slot, flags))
                                .is_some_and(|(_, an)| an),
                        ),
                        Token::Text(s) if s.trim().is_empty() => None,
                        _ => Some(false),
                    });
                    let word = if an == Some(true) { "an" } else { "a" };
                    push(&cased(word), &mut page, &mut option, in_choice)
                } else {
                    push(&cased(&v.to_string()), &mut page, &mut option, in_choice)
                }
            }
            Token::KeyItemName {
                article,
                slot,
                flags,
            } => {
                let n = ctx.key_item_slot(*slot, flags, *article);
                if let Some((name, _)) = ctx.key_item(n, *article) {
                    push(&cased(name), &mut page, &mut option, in_choice)
                }
            }
            Token::TitleName { literal, value } => {
                if let Some(name) = ctx
                    .title(*literal, *value)
                    .and_then(|id| TITLE_NAMES.get().and_then(|f| f(id)))
                {
                    push(&cased(&name), &mut page, &mut option, in_choice)
                }
            }
            Token::ZoneName { literal, value } => {
                if let Some(name) = ctx
                    .title(*literal, *value)
                    .and_then(|zone| ZONE_NAMES.get().and_then(|f| f(zone)))
                {
                    push(&cased(&name), &mut page, &mut option, in_choice)
                }
            }
            Token::Article => {
                let next = tokens[at + 1..].iter().find_map(|t| match t {
                    Token::ItemName { slot, flags, .. } => Some(ctx.item_slot(*slot, flags)),
                    Token::Text(s) if s.trim().is_empty() => None,
                    _ => Some(u8::MAX),
                });
                if let Some((_, an)) = next.and_then(|slot| ctx.item(slot)) {
                    push(
                        &cased(if an { "an" } else { "a" }),
                        &mut page,
                        &mut option,
                        in_choice,
                    )
                }
            }
            Token::Parameter { code: 0x05, slot } => {
                if let Some((name, _)) = ctx.item(*slot) {
                    push(&cased(&name), &mut page, &mut option, in_choice)
                }
            }
            // `7F 80 n`: the next name's case.
            Token::Pager {
                code: 0x80, args, ..
            } => case.set(args.first().copied().unwrap_or(0)),
            // `7F 92 n [one/many]`: the English client takes the second
            // form unless numeric parameter n is exactly 1 ("0 minutes").
            Token::Pager {
                code: 0x92,
                args,
                options,
            } if options.len() == 2 => {
                let one = args.first().and_then(|n| ctx.number(*n)) == Some(1);
                push(
                    &options[usize::from(!one)],
                    &mut page,
                    &mut option,
                    in_choice,
                )
            }
            // `7F 94 n`: numeric parameter n with two digits at least.
            Token::Pager {
                code: 0x94, args, ..
            } => {
                let v = args.first().and_then(|n| ctx.number(*n)).unwrap_or(0);
                push(&format!("{v:02}"), &mut page, &mut option, in_choice)
            }
            Token::NewLine => {
                if in_choice {
                    // re871: a row whose text is only spaces is a row (an
                    // unused slot the script never shows): kept, so the
                    // rows after it keep their numbers (Rala Waterways
                    // 8023, the instance menu: row 3 is " ", Behind the
                    // Sluices row 4). An empty line is not a row.
                    if !option.is_empty() {
                        out.options
                            .push(std::mem::take(&mut option).trim().to_string());
                        out.option_items.push(option_item);
                    }
                    option.clear();
                    option_item = None;
                } else if end.confirm || end.auto_units.is_some() {
                    // A trailing new line after the page end belongs to the
                    // next page (if any); drop it.
                } else {
                    page.push('\n');
                }
            }
            Token::PlayerName => push(&ctx.player, &mut page, &mut option, in_choice),
            Token::SpeakerName => push(&ctx.speaker, &mut page, &mut option, in_choice),
            Token::Number(n) => {
                let v = ctx.number(*n).unwrap_or(0);
                push(&v.to_string(), &mut page, &mut option, in_choice)
            }
            Token::Pick { slot, options } => {
                let v = ctx.number(*slot).unwrap_or(0);
                let s = options
                    .get(v.max(0) as usize)
                    .or(options.first())
                    .cloned()
                    .unwrap_or_default();
                push(&s, &mut page, &mut option, in_choice)
            }
            Token::Gender(options) => {
                let s = options
                    .get(usize::from(ctx.female))
                    .or(options.first())
                    .cloned()
                    .unwrap_or_default();
                push(&s, &mut page, &mut option, in_choice)
            }
            Token::ChoiceStart => in_choice = true,
            Token::Confirm => {
                end.confirm = true;
                out.pages.push((std::mem::take(&mut page), end));
                end = PageEnd::default();
            }
            Token::AutoAdvance { units, .. } => end.auto_units = Some(*units),
            Token::WindowX(x) => out.window.0 = Some(*x),
            Token::WindowY(y) => out.window.1 = Some(*y),
            Token::Elapsed(n) => {
                let v = ctx.number(*n).unwrap_or(0).max(0);
                let hms = format!("{}:{:02}:{:02}", v / 3600, v % 3600 / 60, v % 60);
                push(&hms, &mut page, &mut option, in_choice)
            }
            // re841: the client's colour switches, kept for the painters.
            Token::Style { code, value } => {
                if let Some(c) = crate::text_codes::colour(*code, *value) {
                    push(
                        c.encode_utf8(&mut [0; 4]),
                        &mut page,
                        &mut option,
                        in_choice,
                    )
                }
            }
            Token::Parameter { .. }
            | Token::Routine(_)
            | Token::Sound { .. }
            | Token::Embedded(_)
            | Token::Pager { .. }
            | Token::Control(_) => {}
        }
    }
    if in_choice && !option.trim().is_empty() {
        out.options.push(option.trim().to_string());
        out.option_items.push(option_item);
    }
    let page = page.trim_end_matches('\n').to_string();
    if !page.trim().is_empty() || out.pages.is_empty() {
        out.pages.push((page, end));
    } else if let (Some(units), Some(last)) = (end.auto_units, out.pages.last_mut()) {
        last.1.auto_units = Some(units);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(strings: &[&[u8]]) -> Vec<u8> {
        let mut body = Vec::new();
        let table = strings.len() * 4;
        let mut data = Vec::new();
        for s in strings {
            body.extend(((table + data.len()) as u32).to_le_bytes());
            data.extend(*s);
            data.push(0);
        }
        body.extend(data);
        let mut f = ((body.len() as u32) | 0x1000_0000).to_le_bytes().to_vec();
        f.extend(body.iter().map(|b| b ^ 0x80));
        f
    }

    #[test]
    fn deobfuscates_and_splits_strings() {
        let m = MessageFile::parse(&file(&[b"Hello\x7f1", b"\x81@"])).unwrap();
        assert_eq!(m.len(), 2);
        assert_eq!(m.get(0).unwrap(), b"Hello\x7f1\0");
        assert_eq!(m.get(1).unwrap(), b"\x81@\0");
        assert_eq!(
            tokens(m.get(1).unwrap()).unwrap(),
            [Token::Text(" ".into())]
        );
        let mut bad = file(&[b"x"]);
        bad[0] ^= 1;
        assert!(MessageFile::parse(&bad).is_err());
    }

    #[test]
    fn tokenises_and_formats_narration() {
        let raw = b"\x02P\x00\x03T\x01On this day a new\x07adventurer, \x08, readies \x7f\x85[himself/herself].\x7f4\t\x7f1\x00\x07";
        let t = tokens(raw).unwrap();
        assert_eq!(t[0], Token::WindowX(80));
        assert_eq!(t[1], Token::WindowY(0x154));
        assert!(t.contains(&Token::AutoAdvance {
            code: 0x34,
            units: 9
        }));
        let ctx = Context {
            player: "Ayame".into(),
            female: true,
            ..Default::default()
        };
        let f = format(&t, &ctx);
        assert_eq!(f.window, (Some(80), Some(0x154)));
        assert_eq!(f.pages.len(), 1);
        assert_eq!(
            f.pages[0].0,
            "On this day a new\nadventurer, Ayame, readies herself."
        );
        assert_eq!(
            f.pages[0].1,
            PageEnd {
                confirm: true,
                auto_units: Some(9)
            }
        );
    }

    /// re841: colour switches and gaiji stay in the page as text-code
    /// characters; `strip` gives the plain wording.
    #[test]
    fn keeps_colour_switches_and_gaiji_as_text_codes() {
        let raw = b"Go to \x1e\x03Ronfaure\x1e\x01. Say \xef\x27Hello!\xef\x28\x7f1";
        let page = &format(&tokens(raw).unwrap(), &Context::default()).pages[0].0;
        assert_eq!(
            page,
            "Go to \u{E103}Ronfaure\u{E101}. Say \u{E027}Hello!\u{E028}"
        );
        assert_eq!(crate::text_codes::strip(page), "Go to Ronfaure. Say Hello!");
    }

    #[test]
    fn formats_choices_picks_and_numbers() {
        let raw = b"Go to \x0c\x01[north/south]? \x0a\x02 gil.\x0bYes\x07No\x07\x7f1";
        let t = tokens(raw).unwrap();
        let mut ctx = Context::default();
        ctx.numbers[1] = 1;
        ctx.numbers[2] = 30;
        let f = format(&t, &ctx);
        assert_eq!(f.options, ["Yes", "No"]);
        assert_eq!(f.pages[0].0, "Go to south? 30 gil.");
        assert!(tokens(b"\x0c\x01[open").is_err());
        assert!(tokens(b"\x02P").is_err());
    }

    /// An item the events cache does not name gets the presenter's name; a
    /// name the cache holds stays first.
    #[test]
    fn an_item_the_cache_lacks_is_named_by_the_presenters_records() {
        // Only this test's own id: the lookup is the process's.
        const ONLY_HERE: i32 = 59_999;
        super::set_item_names(|id| {
            (i32::from(id) == ONLY_HERE).then(|| ("iron test ring".into(), true))
        });
        let t = tokens(b"Buy \x01\x01\x01 \x01\x05\x24\x82\x82\x80\x80?").unwrap();
        let mut ctx = Context::default();
        ctx.numbers[2] = ONLY_HERE;
        assert_eq!(format(&t, &ctx).pages[0].0, "Buy an iron test ring?");
        ctx.items
            .insert(ONLY_HERE, ("copper test ring".into(), false));
        assert_eq!(format(&t, &ctx).pages[0].0, "Buy a copper test ring?");
        // A menu's row says which item it names.
        let menu =
            tokens(b"Buy?\x07\x0b\x01\x05\x24\x82\x82\x80\x80...7 pts.\x07Back.\x7f1").unwrap();
        let menu = format(&menu, &ctx);
        assert_eq!(menu.options, ["copper test ring...7 pts.", "Back."]);
        assert_eq!(menu.option_items, [Some(ONLY_HERE as u16), None]);
        // An id nobody names is still nothing.
        ctx.numbers[2] = ONLY_HERE - 1;
        assert_eq!(format(&t, &ctx).pages[0].0, "Buy ?");
    }
    #[test]
    fn formats_item_names_and_articles_from_parameters() {
        let raw = b"Take this \x01\x05\x23\x82\x80\x80\x80. It's \x01\x01\x01 \x01\x05\x24\x82\x87\x80\x80.\x7f1";
        let t = tokens(raw).unwrap();
        assert!(t.contains(&Token::Article));
        assert!(t.contains(&Token::ItemName {
            mode: 0x24,
            slot: 2,
            flags: vec![0x87, 0x80, 0x80]
        }));
        let mut ctx = Context::default();
        ctx.numbers[2] = 536;
        ctx.items.insert(536, ("adventurer coupon".into(), true));
        let f = format(&t, &ctx);
        assert_eq!(
            f.pages[0].0,
            "Take this adventurer coupon. It's an adventurer coupon."
        );

        // Without the item data nothing is printed and no space doubles.
        let f = format(&t, &Context::default());
        assert_eq!(f.pages[0].0, "Take this . It's .");
        // Parameter 0 is read where it holds the item, before the older 2.
        let zero = tokens(b"Bring \x01\x01\x01 \x01\x05\x24\x82\x80\x80\x80.").unwrap();
        let mut asked = Context::default();
        asked.items.insert(538, ("magicked skull".into(), false));
        asked.items.insert(536, ("adventurer coupon".into(), true));
        asked.numbers[2] = 536;
        assert_eq!(
            format(&zero, &asked).pages[0].0,
            "Bring an adventurer coupon."
        );
        asked.numbers[0] = 538;
        assert_eq!(format(&zero, &asked).pages[0].0, "Bring a magicked skull.");
        // Gate N1: one message naming four items by the third byte.
        let raw4 = b"Bring \x01\x01\x01 \x01\x05\x24\x82\x84\x80\x80 and \x01\x01\x01 \x01\x05\x24\x82\x85\x80\x80.";
        let four = tokens(raw4).unwrap();
        let mut parts = Context::default();
        parts.numbers[4] = 606;
        parts.numbers[5] = 607;
        parts.items.insert(606, ("doll head".into(), false));
        parts.items.insert(607, ("arm".into(), true));
        assert_eq!(
            format(&four, &parts).pages[0].0,
            "Bring a doll head and an arm."
        );
    }

    /// re781: key-item names (Chateau d'Oraguille message 7598, the shape
    /// of Southern San d'Oria's "You should receive <6> from ...").
    /// re848: the title changers' rows (Southern San d'Oria message 8947's
    /// form): each names the title in its own parameter slot, 1..7 from
    /// zone work 0x1003.., 8.. from 0x1700..; a reference operand reads
    /// the slot number from a slot.
    #[test]
    fn formats_title_names_from_parameter_slots() {
        fn names(id: u16) -> Option<String> {
            match id {
                0 => Some("N/A".into()),
                207 => Some("Certified Adventurer".into()),
                45 => Some("Bean Cuisine Salter".into()),
                _ => None,
            }
        }
        set_title_names(names);
        let raw = b"Which title?\x07\x0bNone.\x07\x01\x05\x12\x82\x81\x80\x80.\x07\x01\x05\x12\x82\x89\x80\x80.\x07\x01\x02\x12\x42.\x7f1";
        let t = tokens(raw).unwrap();
        assert!(t.contains(&Token::TitleName {
            literal: true,
            value: 9
        }));
        assert!(t.contains(&Token::TitleName {
            literal: false,
            value: 2
        }));
        let mut ctx = Context::default();
        ctx.numbers[1] = 45;
        ctx.numbers[2] = 1;
        ctx.work_1700[1] = 207;
        let f = format(&t, &ctx);
        assert_eq!(
            f.options,
            [
                "None.",
                "Bean Cuisine Salter.",
                "Certified Adventurer.",
                "Bean Cuisine Salter."
            ]
        );
    }

    /// re871: a menu row of spaces is a row (as in Rala Waterways' 8023,
    /// whose fourth row " " keeps the fifth numbered); an empty line is not.
    /// ENGINE-AUTHORED wording with the menu's codes.
    #[test]
    fn a_row_of_spaces_keeps_the_rows_after_it_numbered() {
        let raw = b"Pick a test arena?\x07\x0bNone.\x07Red arena.\x07 \x07Blue arena.\x07\x07Gold arena.\x7f1";
        let f = format(&tokens(raw).unwrap(), &Context::default());
        assert_eq!(
            f.options,
            ["None.", "Red arena.", "", "Blue arena.", "Gold arena."]
        );
    }

    /// re871: an area-name segment (`8`, Rala Waterways' 8005 "Now entering
    /// <8>.") names the area its operand's parameter holds.
    #[test]
    fn formats_zone_names_from_parameter_slots() {
        fn names(zone: u16) -> Option<String> {
            (zone == 258).then(|| "Rala Waterways".into())
        }
        set_zone_names(names);
        let raw = b"Now entering \x01\x05\x38\x82\x80\x80\x80.";
        let t = tokens(raw).unwrap();
        assert!(t.contains(&Token::ZoneName {
            literal: true,
            value: 0
        }));
        let mut ctx = Context::default();
        ctx.numbers[0] = 258;
        assert_eq!(format(&t, &ctx).pages[0].0, "Now entering Rala Waterways.");
        ctx.numbers[0] = 1;
        assert_eq!(format(&t, &ctx).pages[0].0, "Now entering .");
    }

    #[test]
    fn formats_key_item_names_from_parameters() {
        let raw =
            b"Quick, show me the \x01\x053\x82\x81\x80\x80. Take \x01\x056\x82\x80\x80\x80.\x7f1";
        let t = tokens(raw).unwrap();
        assert!(t.contains(&Token::KeyItemName {
            article: false,
            slot: 2,
            flags: vec![0x81, 0x80, 0x80]
        }));
        let mut ctx = Context::default();
        ctx.numbers[1] = 237;
        ctx.numbers[2] = 5;
        ctx.items.insert(
            KEY_ITEM + 237,
            ("Royal Knights' Davoi report".into(), false),
        );
        ctx.items.insert(
            KEY_ITEM_WITH_ARTICLE + 5,
            ("a letter to the consuls".into(), false),
        );
        assert_eq!(
            format(&t, &ctx).pages[0].0,
            "Quick, show me the Royal Knights' Davoi report. Take a letter to the consuls."
        );
        // The same ids as items name nothing, and nothing baked prints
        // nothing (as before re781).
        let mut items = Context::default();
        items.numbers[1] = 237;
        items.items.insert(237, ("item".into(), false));
        assert_eq!(format(&t, &items).pages[0].0, "Quick, show me the . Take .");
        ctx.numbers[1] = -1;
        ctx.numbers[2] = KEY_ITEM_IDS;
        assert_eq!(format(&t, &ctx).pages[0].0, "Quick, show me the . Take .");
    }

    /// `7F 92 n [one/many]`: the English client's plural rule (the second
    /// form unless parameter n is exactly 1, so "0 minutes").
    #[test]
    fn plural_pairs_follow_their_parameter() {
        let raw = b"within \x0a\x01 minute\x7f\x92\x01[/s].\x7f1\x00";
        let t = tokens(raw).unwrap();
        let mut ctx = Context::default();
        for (n, want) in [
            (1, "within 1 minute."),
            (5, "within 5 minutes."),
            (0, "within 0 minutes."),
        ] {
            ctx.numbers[1] = n;
            assert_eq!(format(&t, &ctx).pages[0].0, want);
        }
        // Slots past 7 read zone work 0x1700.. as the number codes do.
        let t = tokens(b"\x7f\x92\x09[portion/portions]").unwrap();
        ctx.work_1700[1] = 1;
        assert_eq!(format(&t, &ctx).pages[0].0, "portion");
    }

    /// `7F 80 n`: the case of the next name's first letter (1 and 2 upper,
    /// 3 lower), cleared once a name took it; plain text keeps it waiting.
    #[test]
    fn a_case_code_capitalises_the_next_name_only() {
        let raw =
            b"\x7f\x80\x01\x01\x05\x24\x82\x87\x80\x80 set. Use \x01\x05\x24\x82\x87\x80\x80.";
        let mut ctx = Context::default();
        ctx.numbers[7] = 4096;
        ctx.items.insert(4096, ("fire crystal".into(), false));
        let f = format(&tokens(raw).unwrap(), &ctx);
        assert_eq!(f.pages[0].0, "Fire crystal set. Use fire crystal.");
        // The article takes it when it comes first ("A fire crystal").
        let raw = b"\x7f\x80\x01\x01\x01\x01 \x01\x05\x24\x82\x87\x80\x80 is here.";
        let f = format(&tokens(raw).unwrap(), &ctx);
        assert_eq!(f.pages[0].0, "A fire crystal is here.");
        // A name the caller filled in takes it too.
        let t = [
            Token::Pager {
                code: 0x80,
                args: vec![1],
                options: vec![],
            },
            Token::Text("".into()),
            Token::Name("zeruhn report".into()),
        ];
        assert_eq!(format(&t, &ctx).pages[0].0, "Zeruhn report");
        assert_eq!(with_case("Fire", 3), "fire");
        assert_eq!(with_case("fire", 0), "fire");
        assert_eq!(with_case("", 1), "");
    }

    /// `01 L %`: the plural name; `01 L )` <count> <item>: singular or
    /// plural by the count's parameter. Without a plural the singular shows.
    #[test]
    fn plural_and_counted_item_names() {
        let raw = b"\x01\x05\x25\x82\x84\x80\x80 are not suitable. Deliver \x0a\x01 \x01\x09\x29\x82\x81\x80\x80\x82\x80\x80\x80.";
        let t = tokens(raw).unwrap();
        assert!(t.contains(&Token::CountedItem {
            count: Operand {
                literal: true,
                value: 1
            },
            item: Operand {
                literal: true,
                value: 0
            },
        }));
        let mut ctx = Context::default();
        ctx.numbers[0] = 16535;
        ctx.numbers[1] = 3;
        ctx.numbers[4] = 16535;
        ctx.items.insert(16535, ("bronze sword".into(), false));
        ctx.items
            .insert(ITEM_PLURAL + 16535, ("bronze swords".into(), false));
        assert_eq!(
            format(&t, &ctx).pages[0].0,
            "bronze swords are not suitable. Deliver 3 bronze swords."
        );
        ctx.numbers[1] = 1;
        assert_eq!(
            format(&t, &ctx).pages[0].0,
            "bronze swords are not suitable. Deliver 1 bronze sword."
        );
        // `01 L 03`: the count's article or number.
        let obtain = tokens(b"You obtain \x01\x05\x03\x82\x81\x80\x80 \x01\x09\x29\x82\x81\x80\x80\x82\x80\x80\x80!").unwrap();
        assert_eq!(
            format(&obtain, &ctx).pages[0].0,
            "You obtain a bronze sword!"
        );
        ctx.items.insert(16535, ("iron sword".into(), true));
        assert_eq!(
            format(&obtain, &ctx).pages[0].0,
            "You obtain an iron sword!"
        );
        ctx.items.insert(16535, ("bronze sword".into(), false));
        ctx.numbers[1] = 12;
        assert_eq!(
            format(&obtain, &ctx).pages[0].0,
            "You obtain 12 bronze swords!"
        );
        ctx.numbers[1] = 2;
        ctx.items.remove(&(ITEM_PLURAL + 16535));
        assert!(format(&t, &ctx).pages[0]
            .0
            .ends_with("Deliver 2 bronze sword."));
        // A reference operand reads the slot number from a slot.
        assert_eq!(
            Operand::read(&[0x41]),
            Some((
                Operand {
                    literal: false,
                    value: 1
                },
                1
            ))
        );
        assert_eq!(Operand::read(&[0x80, 0, 0, 0]), None);
    }

    /// The one-argument codes the client's parser reads (0x13, 0x14, 0x16,
    /// 0x17, 0x1A): their argument is never read as text or as a code of
    /// its own (0x17 0x08 is not the player's name).
    #[test]
    fn one_argument_codes_consume_their_argument() {
        let t =
            tokens(b"\x1f\x8d\x17\x08You have new deliveries!\x13\x01\x16\x00\x1a\x00").unwrap();
        assert_eq!(t[1], Token::Routine(8));
        assert_eq!(t[2], Token::Text("You have new deliveries!".into()));
        let mut ctx = Context {
            player: "Ayame".into(),
            ..Default::default()
        };
        let f = format(&t, &ctx);
        assert_eq!(
            crate::text_codes::strip(&f.pages[0].0),
            "You have new deliveries!"
        );
        // 0x14 n: the seconds in parameter n as h:mm:ss.
        let t = tokens(b"Time left: (\x14\x00)\x7f1\x00").unwrap();
        ctx.numbers[0] = 3 * 3600 + 4 * 60 + 5;
        assert_eq!(format(&t, &ctx).pages[0].0, "Time left: (3:04:05)");
        // 7F 94 n: two digits at least.
        let t = tokens(b"\xef\x1f\x7f\x94\x00").unwrap();
        ctx.numbers[0] = 7;
        assert_eq!(format(&t, &ctx).pages[0].0, "\u{E01F}07");
    }

    /// The client's Latin letters (`85 xx`) read as Latin-1.
    #[test]
    fn latin_letters_decode() {
        let t = tokens(b"caf\x85\xc8, \x85\xbe, 3 \x85\xb6 2, \x85\xa8").unwrap();
        assert_eq!(t[0], Token::Text("café, ß, 3 × 2, É".into()));
    }
}
