//! The owned battle-message table (`ROM/27/72.DAT` in the English install).
//!
//! Layout: a u32 header holding the body size with flag `0x10000000`, which
//! marks every following byte as XOR `0x80`. The decoded body starts with a
//! table of u32 offsets (first offset / 4 = entry count), then the strings.
//!
//! Inside a string, the codes used by the engine's chat log are:
//! `01 01 10` / `01 01 11` actor / target name; `7F 88 n [The /]` article for
//! entity n; `7F 87 n [a/b]` verb form for entity n (singular / plural);
//! `7F 86 n [/s]` suffix by number parameter n; `12 n` number parameter;
//! `10 n` spell name, `16 n` ability or weapon-skill name, re876: `05 n`
//! skill name, and `7F 8F n`
//! job-ability name from parameter n; `7F 84 0` multi-target continuation;
//! `7F 91 [his/her]` (re721, no entity byte) the target's pronoun, as in the
//! parry and shield-block lines 70 / 69 whose subject is the target;
//! `7F 31 0` end-of-message prompt; `07` newline; `1F c` / `1E c` colour
//! change (re841: kept as `text_codes` characters, `strip` removes them);
//! re768: `01 05 13 82 (80+n) 80 80` / `01 05 14 …` the noun / predicate
//! name of the status in parameter n (the owned status names, slot 55725).
//! Any other code makes [`render`] refuse the entry, so callers keep their
//! own text for it.
use crate::{FormatError, FormatResult};

/// Entries in the reference client's English table: the fewest a table may
/// have (a later client may append more).
pub const ENTRIES: usize = 1024;
/// The most entries a table may have.
pub const MAX_ENTRIES: usize = 8192;
/// The encoded-body flag in the header word.
pub const ENCODED: u32 = 0x1000_0000;
const MAX_BYTES: usize = 1024 * 1024;

fn bad(why: &'static str) -> FormatError {
    FormatError::InvalidMessage(why)
}

/// Decode the table into its entries' raw (decoded) bytes: at least
/// [`ENTRIES`] of them.
pub fn decode(bytes: &[u8]) -> FormatResult<Vec<Vec<u8>>> {
    decode_entries(bytes, Some(ENTRIES))
}

/// re919: a table in the same envelope with any entry count, such as the
/// owned skill names (`ROM/27/66.DAT`, 128 entries: skill id n is entry n,
/// "woodworking" 49 .. "cooking" 56, "leatherworking" 53).
pub fn decode_any(bytes: &[u8]) -> FormatResult<Vec<Vec<u8>>> {
    decode_entries(bytes, None)
}

fn decode_entries(bytes: &[u8], count: Option<usize>) -> FormatResult<Vec<Vec<u8>>> {
    if bytes.len() < 8 || bytes.len() > MAX_BYTES {
        return Err(bad("battle messages: file size outside bounded envelope"));
    }
    let header = u32::from_le_bytes(bytes[..4].try_into().unwrap());
    let size = (header & !ENCODED) as usize;
    if header & ENCODED == 0 || size != bytes.len() - 4 {
        return Err(bad("battle messages: header size/flag"));
    }
    let body: Vec<u8> = bytes[4..].iter().map(|b| b ^ 0x80).collect();
    let word = |i: usize| -> FormatResult<usize> {
        body.get(4 * i..4 * i + 4)
            .map(|w| u32::from_le_bytes(w.try_into().unwrap()) as usize)
            .ok_or(bad("battle messages: offset table truncated"))
    };
    let first = word(0)?;
    let entries_count = first / 4;
    if first % 4 != 0
        || first == 0
        || count.is_some_and(|least| entries_count < least)
        || entries_count > MAX_ENTRIES
        || first > body.len()
    {
        return Err(bad("battle messages: entry count"));
    }
    let mut entries = Vec::with_capacity(entries_count);
    for i in 0..entries_count {
        let start = word(i)?;
        let end = if i + 1 < entries_count {
            word(i + 1)?
        } else {
            body.len()
        };
        if start < first || end < start || end > body.len() {
            return Err(bad("battle messages: offsets out of order"));
        }
        entries.push(body[start..end].to_vec());
    }
    Ok(entries)
}

/// One named participant of a message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entity<'a> {
    pub name: &'a str,
    /// Takes the article ("The Wild Rabbit"), as monsters do.
    pub article: bool,
    /// Plural verb forms.
    pub plural: bool,
    /// re721: takes the feminine pronoun (`7F 91 [his/her]`).
    pub female: bool,
}

/// re867: whether `name` already begins with its own article ("The
/// Keeper", "the Briars"), so a template's `[The /]` must not add another.
pub fn has_own_article(name: &str) -> bool {
    name.get(..4)
        .is_some_and(|w| w.eq_ignore_ascii_case("the ") && name.len() > 4)
}

/// re867: `article` ("The" / "the") and `name`, unless the name carries its
/// own article ("the Wild Rabbit", but "The Keeper" as it is).
pub fn with_article(article: &str, name: &str) -> String {
    if has_own_article(name) {
        name.to_owned()
    } else {
        format!("{article} {name}")
    }
}

/// A numbered message parameter.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Param<'a> {
    #[default]
    None,
    Number(u32),
    Name(&'a str),
    /// re768: a status, by its two owned names (slot 55725): the noun
    /// ("sleep") and the predicate ("asleep").
    Status(&'a str, &'a str),
    /// An item: its singular and plural names and whether its article is
    /// "an" (`01 01 01` before the name).
    Item {
        singular: &'a str,
        plural: &'a str,
        an: bool,
    },
    /// Accepts either use; [`supported`] renders with it.
    Any,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Context<'a> {
    pub actor: Entity<'a>,
    pub target: Entity<'a>,
    pub params: [Param<'a>; 4],
}

/// `[a/b]` immediately after a code: the two alternatives.
fn choice(s: &[u8]) -> Option<(&[u8], &[u8], usize)> {
    if s.first() != Some(&b'[') {
        return None;
    }
    let close = s.iter().position(|c| *c == b']')?;
    let inner = &s[1..close];
    let slash = inner.iter().position(|c| *c == b'/')?;
    Some((&inner[..slash], &inner[slash + 1..], close + 1))
}

/// Push `w`: a waiting article ("a" / "an", written where its segment
/// stood, capitalised if a capital waited for it) goes in first; else a
/// waiting capital applies to `w`.
fn word(
    line: &mut String,
    article: &mut Option<(usize, bool)>,
    capital: &mut bool,
    w: &str,
    an: bool,
) {
    if let Some((at, cap)) = article.take() {
        let a = match (an, cap) {
            (true, true) => "An",
            (true, false) => "an",
            (false, true) => "A",
            (false, false) => "a",
        };
        if at <= line.len() && line.is_char_boundary(at) {
            line.insert_str(at, a);
        }
    } else if std::mem::take(capital) {
        let mut c = w.chars();
        if let Some(f) = c.next() {
            line.extend(f.to_uppercase());
            line.push_str(c.as_str());
        }
        return;
    }
    line.push_str(w);
}

/// Expand one entry into its display lines, or `None` when it uses a code
/// this decoder does not handle or a parameter the caller did not supply.
pub fn render(entry: &[u8], cx: &Context) -> Option<Vec<String>> {
    let entity = |n: u8| match n {
        0 => Some(cx.actor),
        1 => Some(cx.target),
        _ => None,
    };
    let param = |n: u8| cx.params.get(n as usize).copied();
    let mut lines = Vec::new();
    let mut line = String::new();
    let mut i = 0;
    // `01 01 01` (an article before the next item) and `7F 80 1`
    // (capitalise the next word), waiting for their word.
    let mut article: Option<(usize, bool)> = None;
    let mut capital = false;
    let push = |line: &mut String, bytes: &[u8]| {
        line.extend(bytes.iter().map(|b| *b as char));
    };
    while i < entry.len() {
        let c = entry[i];
        match c {
            0x7f if entry.get(i + 1) == Some(&0x91) => {
                // re721: `7F 91 [his/her]`, the target's pronoun.
                i += 2;
                let (a, b, used) = choice(&entry[i..])?;
                i += used;
                push(&mut line, if cx.target.female { b } else { a });
            }
            0x7f => {
                let (op, n) = (*entry.get(i + 1)?, *entry.get(i + 2)?);
                i += 3;
                match op {
                    0x86..=0x88 => {
                        let (a, b, used) = choice(&entry[i..])?;
                        i += used;
                        let first = match op {
                            // re867: a name with its own article ("The
                            // Keeper") takes no second one.
                            0x88 => {
                                let e = entity(n)?;
                                e.article && !has_own_article(e.name)
                            }
                            0x87 => !entity(n)?.plural,
                            _ => match param(n)? {
                                Param::Number(v) => v == 1,
                                Param::Any => false,
                                _ => return None,
                            },
                        };
                        push(&mut line, if first { a } else { b });
                    }
                    0x8f => match param(n)? {
                        Param::Name(s) => line.push_str(s),
                        Param::Any => line.push('?'),
                        _ => return None,
                    },
                    // `7F 80 n`: the next word's case (1 and 2 capitalise
                    // its first letter).
                    0x80 => capital = matches!(n, 1 | 2),
                    // `7F 9B n`: parameter n in tenths ("0.3"). Later
                    // clients word message 38 "rises 7F 9B 01 points"
                    // where earlier ones have "rises 0.<12 01> points";
                    // LIKELY (read from the two rows, not the client code).
                    0x9b => match param(n)? {
                        Param::Number(v) => line.push_str(&format!("{}.{}", v / 10, v % 10)),
                        Param::Any => line.push('?'),
                        _ => return None,
                    },
                    0x84 | 0x31 => {}
                    _ => return None,
                }
            }
            0x01 => {
                // `01 len segment`: a noun-phrase segment (the client's
                // English phrase builder; message-control-codes notes).
                let len = usize::from(*entry.get(i + 1)?);
                let seg = entry.get(i + 2..i + 2 + len)?;
                i += 2 + len;
                // An operand `82 (80+n) 80 80`: parameter slot n.
                let slot = |b: &[u8]| match b {
                    [0x82, n @ 0x80..=0xff, 0x80, 0x80] => Some(n - 0x80),
                    _ => None,
                };
                let item = |n: u8| match param(n)? {
                    Param::Item {
                        singular,
                        plural,
                        an,
                    } => Some((singular, plural, an)),
                    Param::Any => Some(("?", "?", false)),
                    _ => None,
                };
                match seg {
                    [0x10] => word(&mut line, &mut article, &mut capital, cx.actor.name, false),
                    [0x11] => word(&mut line, &mut article, &mut capital, cx.target.name, false),
                    // The article of the next item name.
                    [0x01] => article = Some((line.len(), std::mem::take(&mut capital))),
                    // re768: `01 05 13|14 82 (80+n) 80 80`, the name of the
                    // status in parameter n: 0x13 its noun ("sleep"), 0x14
                    // its predicate ("asleep").
                    [mode @ (0x13 | 0x14), op @ ..] => match param(slot(op)?)? {
                        Param::Status(noun, predicate) => {
                            line.push_str(if *mode == 0x13 { noun } else { predicate })
                        }
                        Param::Any => line.push('?'),
                        _ => return None,
                    },
                    // A count (parameter n); a count of one is the next
                    // noun's article ("You throw away an Antidote.").
                    [0x04, op @ ..] => match param(slot(op)?)? {
                        Param::Number(1) => {
                            article = Some((line.len(), std::mem::take(&mut capital)))
                        }
                        Param::Number(v) => line.push_str(&v.to_string()),
                        Param::Any => line.push('?'),
                        _ => return None,
                    },
                    // An item's name (0x26), singular (0x27) or plural (0x28).
                    [form @ (0x26..=0x28), op @ ..] => {
                        let (one, many, an) = item(slot(op)?)?;
                        word(
                            &mut line,
                            &mut article,
                            &mut capital,
                            if *form == 0x28 { many } else { one },
                            an,
                        );
                    }
                    // `01 05 88 82 (80+n) 80 80`: a line of the client's
                    // Trust message table, the row in parameter n (message
                    // 711, "(<alter ego>) <line>"); the caller looks the
                    // row up and passes its text as a name.
                    // 0x41: the name of a Records of Eminence objective.
                    [0x88 | 0x41, op @ ..] => match param(slot(op)?)? {
                        Param::Name(s) => line.push_str(s),
                        Param::Any => line.push('?'),
                        _ => return None,
                    },
                    // An item by a count: singular for one, else plural.
                    [0x2a, count @ .., _, _, _, _] => {
                        let count = param(slot(count)?)?;
                        let (one, many, an) = item(slot(&seg[seg.len() - 4..])?)?;
                        let single = match count {
                            Param::Number(v) => v == 1,
                            Param::Any => true,
                            _ => return None,
                        };
                        word(
                            &mut line,
                            &mut article,
                            &mut capital,
                            if single { one } else { many },
                            an,
                        );
                    }
                    _ => return None,
                }
            }
            // `1C n`: a string slot (a name in parameter n).
            0x1c => {
                let n = *entry.get(i + 1)?;
                i += 2;
                match param(n)? {
                    Param::Name(s) => line.push_str(s),
                    Param::Any => line.push('?'),
                    _ => return None,
                }
            }
            // The end of the message.
            0x00 => break,
            0x12 | 0x10 | 0x16 | 0x05 => {
                let n = *entry.get(i + 1)?;
                i += 2;
                match (c, param(n)?) {
                    (0x12, Param::Number(v)) => line.push_str(&v.to_string()),
                    // re876: `05 n` a skill's name (the craft skill-up
                    // lines 38, 53, 310).
                    (0x10 | 0x16 | 0x05, Param::Name(s)) => line.push_str(s),
                    (_, Param::Any) => line.push('?'),
                    _ => return None,
                }
            }
            // re841: the colour switch, kept for the log painters.
            0x1e | 0x1f => {
                if let Some(k) = crate::text_codes::colour(c, *entry.get(i + 1)?) {
                    line.push(k);
                }
                i += 2;
            }
            0x07 => {
                lines.push(std::mem::take(&mut line));
                i += 1;
            }
            0x20..=0x7e => {
                line.push(c as char);
                i += 1;
            }
            _ => return None,
        }
    }
    if !line.is_empty() {
        lines.push(line);
    }
    (!lines.is_empty()).then_some(lines)
}

/// Whether every code in `entry` is one [`render`] handles.
pub fn supported(entry: &[u8]) -> bool {
    let any = Entity {
        name: "?",
        article: true,
        plural: false,
        female: false,
    };
    render(
        entry,
        &Context {
            actor: any,
            target: any,
            params: [Param::Any; 4],
        },
    )
    .is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(entries: &[&[u8]]) -> Vec<u8> {
        let mut body = Vec::new();
        let mut at = 4 * ENTRIES;
        for i in 0..ENTRIES {
            body.extend((at as u32).to_le_bytes());
            at += entries.get(i).map_or(0, |e| e.len());
        }
        for e in entries {
            body.extend(*e);
        }
        let mut b = ((body.len() as u32) | ENCODED).to_le_bytes().to_vec();
        b.extend(body.iter().map(|c| c ^ 0x80));
        b
    }

    // The templates below are ENGINE-AUTHORED fixtures: the control codes
    // of the client's entries with this project's own wording, never the
    // install's text.
    const HIT: &[u8] = b"\x7f\x88\x00[The /]\x01\x01\x10 \x7f\x87\x00[strikes/strike] \x7f\x88\x01[the /]\x01\x01\x11: \x12\x01 dmg pt\x7f\x86\x01[/s].\x7f\x31\x00\x07";

    /// re841: a colour switch is kept as a text-code character.
    #[test]
    fn colour_switches_stay_in_the_line() {
        let e = |name| Entity {
            name,
            article: false,
            plural: false,
            female: false,
        };
        let cx = Context {
            actor: e("Ayame"),
            target: e("Kupipi"),
            params: [Param::None; 4],
        };
        let line = render(b"\x1f\x79\x01\x01\x10 waves.\x07", &cx).unwrap();
        assert_eq!(line, ["\u{E279}Ayame waves."]);
        assert_eq!(crate::text_codes::strip(&line[0]), "Ayame waves.");
    }

    /// re768: the status-name codes read the status parameter's noun (0x13)
    /// or predicate (0x14), with the codes of templates 242 and 206.
    #[test]
    fn status_codes_take_the_status_names() {
        const ENFEEB: &[u8] = b"\x7f\x84\x00\x7f\x88\x00[The /]\x01\x01\x10 \x7f\x87\x00[performs/perform] \x16\x00.\x07\x7f\x88\x01[The /]\x01\x01\x11 \x7f\x87\x01[is/are] now \x01\x05\x14\x82\x81\x80\x80.\x7f1\x00\x07";
        const WEARS: &[u8] = b"\x7f\x88\x01[The /]\x01\x01\x11\x7f\x87\x01['s/'] \x01\x05\x13\x82\x80\x80\x80 ends.\x7f1\x00\x07";
        let e = |name, article| Entity {
            name,
            article,
            plural: false,
            female: false,
        };
        let sleep = Param::Status("sleep", "asleep");
        let cx = Context {
            actor: e("Mandragora", true),
            target: e("Aldric", false),
            params: [Param::Name("Dream Flower"), sleep, Param::None, Param::None],
        };
        assert_eq!(
            render(ENFEEB, &cx).unwrap(),
            [
                "The Mandragora performs Dream Flower.",
                "Aldric is now asleep."
            ]
        );
        let cx = Context {
            params: [sleep, Param::None, Param::None, Param::None],
            ..cx
        };
        assert_eq!(render(WEARS, &cx).unwrap(), ["Aldric's sleep ends."]);
        assert!(supported(ENFEEB) && supported(WEARS));
        // A status code without its status parameter, or malformed, refuses.
        assert!(render(
            WEARS,
            &Context {
                params: [Param::Name("x"); 4],
                ..cx
            }
        )
        .is_none());
        assert!(!supported(b"\x01\x05\x13\x82\x80\x81\x80"));
    }

    /// re721: the parry line's `7F 91 [his/her]` reads the target's pronoun.
    #[test]
    fn the_pronoun_code_takes_the_targets_gender() {
        const PARRY: &[u8] = b"\x7f\x84\x00\x7f\x88\x01[The /]\x01\x01\x11 deflects \x7f\x88\x00[the /]\x01\x01\x10\x7f\x87\x00['s/'] blow using \x7f\x91[his/her] gear.\x7f1\x00\x07";
        let entity = |name, article, female| Entity {
            name,
            article,
            plural: false,
            female,
        };
        let mut cx = Context {
            actor: entity("Wild Rabbit", true, false),
            target: entity("Ayame", false, true),
            params: [Param::None; 4],
        };
        assert_eq!(
            render(PARRY, &cx).unwrap(),
            ["Ayame deflects the Wild Rabbit's blow using her gear."]
        );
        std::mem::swap(&mut cx.actor, &mut cx.target);
        cx.actor.female = false;
        assert_eq!(
            render(PARRY, &cx).unwrap(),
            ["The Wild Rabbit deflects Ayame's blow using his gear."]
        );
        assert!(supported(PARRY));
        assert!(!supported(b"\x7f\x91his"), "a pronoun needs its choice");
    }

    #[test]
    fn decodes_the_xor_table_and_expands_the_hit_template() {
        let entries = decode(&table(&[b"x\x07", HIT])).unwrap();
        assert_eq!(entries.len(), ENTRIES);
        assert_eq!(entries[1], HIT);
        assert!(entries[2].is_empty());
        let mut cx = Context {
            actor: Entity {
                name: "Aldric",
                article: false,
                plural: false,
                female: false,
            },
            target: Entity {
                name: "Wild Rabbit",
                article: true,
                plural: false,
                female: false,
            },
            params: [Param::None, Param::Number(12), Param::None, Param::None],
        };
        assert_eq!(
            render(HIT, &cx).unwrap(),
            ["Aldric strikes the Wild Rabbit: 12 dmg pts."]
        );
        cx.params[1] = Param::Number(1);
        std::mem::swap(&mut cx.actor, &mut cx.target);
        assert_eq!(
            render(HIT, &cx).unwrap(),
            ["The Wild Rabbit strikes Aldric: 1 dmg pt."]
        );
        cx.params[1] = Param::Name("Fire");
        assert!(render(HIT, &cx).is_none(), "a name is not a number");
        assert!(render(b"\x01\x05\x00", &cx).is_none(), "unhandled code");
        assert!(render(b"\x7f\x88\x00[The ", &cx).is_none(), "open choice");
        assert!(supported(HIT) && !supported(b"\x01\x05\x00") && !supported(b"\x80"));
    }

    /// re867: "The Keeper strikes Aldric", never "The The Keeper".
    #[test]
    fn names_with_their_own_article_take_no_second_one() {
        assert!(has_own_article("The Keeper") && has_own_article("the Briars"));
        assert!(has_own_article("THE Shadow"));
        assert!(!has_own_article("Theodor") && !has_own_article("Thexx"));
        assert!(!has_own_article("The") && !has_own_article("The ") && !has_own_article(""));
        assert!(!has_own_article("Wild Rabbit") && !has_own_article("Thé x"));
        assert_eq!(with_article("The", "Wild Rabbit"), "The Wild Rabbit");
        assert_eq!(with_article("the", "The Keeper"), "The Keeper");
        assert_eq!(with_article("The", "Theodor"), "The Theodor");
        let e = |name, article| Entity {
            name,
            article,
            plural: false,
            female: false,
        };
        let mut cx = Context {
            actor: e("The Keeper", true),
            target: e("Aldric", false),
            params: [Param::None, Param::Number(3), Param::None, Param::None],
        };
        assert_eq!(
            render(HIT, &cx).unwrap(),
            ["The Keeper strikes Aldric: 3 dmg pts."]
        );
        std::mem::swap(&mut cx.actor, &mut cx.target);
        cx.target.name = "the Briars";
        assert_eq!(
            render(HIT, &cx).unwrap(),
            ["Aldric strikes the Briars: 3 dmg pts."]
        );
        cx.target.name = "Theodor";
        assert_eq!(
            render(HIT, &cx).unwrap(),
            ["Aldric strikes the Theodor: 3 dmg pts."]
        );
    }

    #[test]
    fn rejects_bad_headers_counts_and_offsets() {
        let good = table(&[HIT]);
        assert!(decode(&good[..good.len() - 1]).is_err());
        let mut plain = good.clone();
        plain[3] = 0;
        assert!(decode(&plain).is_err());
        let mut count = good.clone();
        count[4] ^= 4;
        assert!(decode(&count).is_err());
        let mut order = good;
        order[4 + 4 * 5] ^= 0x7f;
        assert!(decode(&order).is_err());
        assert!(decode(&[]).is_err());
    }

    /// The owned hit template has the control codes and choice marks of
    /// the synthetic [`HIT`] in the same order (its wording stays out of
    /// the tree).
    #[test]
    fn owned_table_holds_the_engine_templates() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let b = std::fs::read(std::path::Path::new(&root).join("ROM/27/72.DAT")).unwrap();
        let entries = decode(&b).unwrap();
        let codes = |e: &[u8]| -> Vec<u8> {
            e.iter()
                .copied()
                .filter(|c| *c < 0x20 || *c >= 0x7f || b"[/]".contains(c))
                .collect()
        };
        assert_eq!(codes(&entries[1]), codes(HIT));
        assert!(supported(&entries[1]));
    }

    /// The noun-phrase segments the system and item lines use: an item by
    /// parameter (singular, plural, by a count), its article written where
    /// the article segment stood, a count of one read as the article, a
    /// capital for the next word, a string slot and the end code.
    #[test]
    fn item_segments_articles_counts_and_slots() {
        let one = Entity {
            name: "Kit",
            article: false,
            plural: false,
            female: false,
        };
        let item = Param::Item {
            singular: "Onion",
            plural: "Onions",
            an: true,
        };
        let cx = |params| Context {
            actor: one,
            target: one,
            params,
        };
        let none = Param::None;
        // `01 01 01` then the singular (0x27) of parameter 1.
        let used = b"\x01\x01\x10 took \x01\x01\x01 \x01\x05\x27\x82\x81\x80\x80.\x07";
        assert_eq!(
            render(used, &cx([none, item, none, none])).unwrap(),
            ["Kit took an Onion."]
        );
        // A capital waiting before the article.
        let lost = b"\x7f\x80\x01\x01\x01\x01 \x01\x05\x27\x82\x80\x80\x80 left.\x00\x07";
        assert_eq!(
            render(lost, &cx([item, none, none, none])).unwrap(),
            ["An Onion left."]
        );
        // A count (0x04) and the item by that count (0x2A): one is the
        // article, more is the number and the plural.
        let thrown = b"\x1fyKept \x01\x05\x04\x82\x81\x80\x80 \x01\x09\x2a\x82\x81\x80\x80\x82\x80\x80\x80.\x00\x07";
        let shown = |count| {
            render(thrown, &cx([item, Param::Number(count), none, none])).map(|l| {
                l.iter()
                    .map(|l| crate::text_codes::strip(l))
                    .collect::<Vec<_>>()
            })
        };
        assert_eq!(shown(1).unwrap(), ["Kept an Onion."]);
        assert_eq!(shown(3).unwrap(), ["Kept 3 Onions."]);
        // The plural form (0x28) and a capital on a name.
        let many = b"\x7f\x80\x01\x01\x01\x10: \x01\x05\x28\x82\x80\x80\x80\x07";
        let lower = Entity { name: "kit", ..one };
        assert_eq!(
            render(
                many,
                &Context {
                    actor: lower,
                    target: lower,
                    params: [item, none, none, none]
                }
            )
            .unwrap(),
            ["Kit: Onions"]
        );
        // `1C n`: the name in parameter n; `00` ends the message.
        let slot = b"\x1c\x02 waved.\x00 not shown";
        assert_eq!(
            render(slot, &cx([none, none, Param::Name("Ada"), none])).unwrap(),
            ["Ada waved."]
        );
        // `7F 9B n`: tenths.
        assert_eq!(
            render(
                b"up \x7f\x9b\x01.",
                &cx([none, Param::Number(3), none, none])
            )
            .unwrap(),
            ["up 0.3."]
        );
        // A wrong parameter kind leaves the template unrendered.
        assert!(render(used, &cx([none, Param::Number(2), none, none])).is_none());
        assert!(supported(thrown) && supported(used) && supported(slot));
    }

    /// `01 05 88 <slot n>`: the Trust message table's line passed in
    /// parameter n, after the speaker's name (the shape of message 711;
    /// ENGINE-AUTHORED fixture text).
    #[test]
    fn the_trust_line_segment_takes_its_text() {
        let ego = Entity {
            name: "Ally",
            article: false,
            plural: false,
            female: false,
        };
        let party = b"(\x01\x01\x10) \x01\x05\x88\x82\x80\x80\x80\x7f\x31\x00\x07";
        let cx = |p| Context {
            actor: ego,
            target: ego,
            params: [p, Param::None, Param::None, Param::None],
        };
        assert_eq!(
            render(party, &cx(Param::Name("Ready."))).unwrap(),
            ["(Ally) Ready."]
        );
        assert!(render(party, &cx(Param::Number(101))).is_none());
        assert!(supported(party));
    }
}
