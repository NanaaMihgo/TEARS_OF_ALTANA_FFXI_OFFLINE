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
    /// 0x05, 0x10, 0x11, 0x12 (and the unlisted 0x18, 0x19, 0x1C, which
    /// carry one argument byte in owned data): name or number from a
    /// parameter slot.
    Parameter {
        code: u8,
        slot: u8,
    },
    /// 0x0D / 0x0E n: a sound from a parameter slot.
    Sound {
        code: u8,
        slot: u8,
    },
    /// 0x14: elapsed time.
    Elapsed,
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
    /// that follows them.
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
fn push_two_byte(s: &mut String, lead: u8, trail: u8) {
    match crate::text_codes::gaiji(u16::from_be_bytes([lead, trail])) {
        Some(c) => s.push(c),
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
            0x05 | 0x10 | 0x11 | 0x12 | 0x18 | 0x19 | 0x1C => {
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
                out.push(Token::Elapsed);
                i += 1;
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

/// re781: where key-item names sit in [`Context::items`] (and the events
/// cache's item table): key item `id` (below 2^24) at `KEY_ITEM + id`, its
/// article form at `KEY_ITEM_WITH_ARTICLE + id`. Item ids stay below 2^16.
pub const KEY_ITEM: i32 = 0x4000_0000;
pub const KEY_ITEM_WITH_ARTICLE: i32 = 0x5000_0000;
/// Largest key-item id the shared map holds.
pub const KEY_ITEM_IDS: i32 = 0x0100_0000;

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
    fn item(&self, slot: u8) -> Option<&(String, bool)> {
        let id = self.number(slot)?;
        self.items.get(&id)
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
            // Parameters 1-7, and 8-32 of a long menu's rows.
            .filter(|f| (0x81..=0xA0).contains(*f))
            .map(|f| f - 0x80)
            .filter(|n| self.key_item(*n, article).is_some())
            .unwrap_or(slot)
    }
    /// Gate N1: the parameter an item-name segment reads. Owned text names
    /// several items in one message with the same second byte and a third
    /// byte 0x80 + n that differs per item (Bastok Markets message 6518: n =
    /// 4..7, the parameters its script sets to the four doll parts), so when
    /// that byte is 0x81..0x87 and parameter n holds a named item, n is read;
    /// otherwise the second byte's slot (the E2 reading). LIKELY.
    fn item_slot(&self, slot: u8, flags: &[u8]) -> u8 {
        flags
            .first()
            .filter(|f| (0x81..=0x87).contains(*f))
            .map(|f| f - 0x80)
            .filter(|n| self.item(*n).is_some())
            .unwrap_or(slot)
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
    pub window: (Option<u16>, Option<u16>),
}

/// Format a tokenised message with the substitution context.
pub fn format(tokens: &[Token], ctx: &Context) -> Formatted {
    let mut out = Formatted::default();
    let mut page = String::new();
    let mut end = PageEnd::default();
    let mut in_choice = false;
    let mut option = String::new();
    let push = |s: &str, page: &mut String, option: &mut String, in_choice: bool| {
        if in_choice {
            option.push_str(s);
        } else {
            page.push_str(s);
        }
    };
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
                if let Some((name, _)) = ctx.item(ctx.item_slot(*slot, flags)) {
                    push(name, &mut page, &mut option, in_choice)
                }
            }
            Token::KeyItemName {
                article,
                slot,
                flags,
            } => {
                let n = ctx.key_item_slot(*slot, flags, *article);
                if let Some((name, _)) = ctx.key_item(n, *article) {
                    push(name, &mut page, &mut option, in_choice)
                }
            }
            Token::TitleName { literal, value } => {
                if let Some(name) = ctx
                    .title(*literal, *value)
                    .and_then(|id| TITLE_NAMES.get().and_then(|f| f(id)))
                {
                    push(&name, &mut page, &mut option, in_choice)
                }
            }
            Token::ZoneName { literal, value } => {
                if let Some(name) = ctx
                    .title(*literal, *value)
                    .and_then(|zone| ZONE_NAMES.get().and_then(|f| f(zone)))
                {
                    push(&name, &mut page, &mut option, in_choice)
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
                        if *an { "an" } else { "a" },
                        &mut page,
                        &mut option,
                        in_choice,
                    )
                }
            }
            Token::Parameter { code: 0x05, slot } => {
                if let Some((name, _)) = ctx.item(*slot) {
                    push(name, &mut page, &mut option, in_choice)
                }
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
                    }
                    option.clear();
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
            Token::Elapsed => push("0:00:00", &mut page, &mut option, in_choice),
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
            | Token::Sound { .. }
            | Token::Embedded(_)
            | Token::Pager { .. }
            | Token::Control(_) => {}
        }
    }
    if in_choice && !option.trim().is_empty() {
        out.options.push(option.trim().to_string());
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

    /// re871: a menu row of spaces is a row (Rala Waterways' 8023: its
    /// fourth row " " keeps Behind the Sluices fifth); an empty line is not.
    #[test]
    fn a_row_of_spaces_keeps_the_rows_after_it_numbered() {
        let raw = b"Enter which battlefield?\x07\x0bNone.\x07Endeavoring.\x07 \x07Behind the Sluices.\x07\x07Stonewalled.\x7f1";
        let f = format(&tokens(raw).unwrap(), &Context::default());
        assert_eq!(
            f.options,
            [
                "None.",
                "Endeavoring.",
                "",
                "Behind the Sluices.",
                "Stonewalled."
            ]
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
}
