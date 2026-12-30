//! The owned lines the host names by number (`world_core::owned_text`),
//! read from the zones' English event message files of the player's
//! install (the event cache's copy, or the install itself).
//!
//! A line is the message's pages joined into one line, with any choice list
//! left out (or one option of that list, for a line that names one). Its numbers, picks and plurals take the host's fill; its name
//! segments (key item, item) take the host's names in order; a player-name
//! code takes the host's player name. A message whose shape is not the one
//! the host names (another count of values: this install numbers the zone's
//! messages differently) is not shown, and one compat line says so.
use crate::events::Events;
use formats::client_profile::{compat_line, CompatStatus};
use formats::event::text::{self, MessageFile, Token};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};
use world_core::owned_text::{Anchor, Fill, Line, Resolver};

/// The 0x7F pager code of a singular/plural pair (`0x92 n [one/many]`).
const PLURAL: u8 = 0x92;

/// Whether `t` is a name segment the host's names fill.
fn name_segment(t: &Token) -> bool {
    match t {
        // 0x11 names a spell ("You learned Trust: ...").
        Token::ItemName { .. }
        | Token::KeyItemName { .. }
        | Token::Parameter { code: 0x11, .. } => true,
        // The key item's plural form (a `5` segment).
        Token::Embedded(seg) => seg.first() == Some(&0x35),
        _ => false,
    }
}

/// The values a message shows before any choice list: its number, pick,
/// plural, name and player-name segments.
pub fn values(tokens: &[Token]) -> u8 {
    let n = tokens
        .iter()
        .take_while(|t| !matches!(t, Token::ChoiceStart))
        .filter(|t| {
            matches!(t, Token::Number(_) | Token::Pick { .. } | Token::PlayerName)
                || matches!(t, Token::Pager { code: PLURAL, options, .. } if options.len() == 2)
                || name_segment(t)
        })
        .count();
    n.min(usize::from(u8::MAX)) as u8
}

/// Owned message `line` of a zone's message file, filled.
pub fn line(messages: &MessageFile, line: Line, fill: &Fill) -> Result<String, String> {
    let line = anchored(messages, line)?;
    let raw = messages
        .get(line.message as usize)
        .ok_or("no message of that number on this install")?;
    let tokens = text::tokens(raw).map_err(|e| e.to_string())?;
    let found = values(&tokens);
    if found != line.values {
        return Err(format!(
            "the message shows {found} values, not {}: another line on this install",
            line.values
        ));
    }
    let number = |slot: u8| fill.numbers.get(usize::from(slot)).copied().unwrap_or(0);
    let mut names = fill.names.iter();
    let mut labels = fill.labels.iter();
    let tokens: Vec<Token> = tokens
        .into_iter()
        .map(|t| match t {
            Token::Pager {
                code: PLURAL,
                ref args,
                ref options,
            } if options.len() == 2 => {
                let one = args.first().is_some_and(|s| number(*s) == 1);
                Token::Text(options[usize::from(!one)].clone())
            }
            t if name_segment(&t) => match names.next() {
                Some(name) => Token::Name(name.clone()),
                None => t,
            },
            // A segment the formatter cannot name (its type byte's top bit
            // set) takes the host's label, when it gives one.
            Token::Embedded(seg) if seg.first().is_some_and(|b| b & 0x80 != 0) => {
                match labels.next() {
                    Some(label) => Token::Name(label.clone()),
                    None => Token::Embedded(seg),
                }
            }
            t => t,
        })
        .collect();
    let mut ctx = text::Context {
        player: fill.player.clone(),
        ..Default::default()
    };
    ctx.numbers.copy_from_slice(&fill.numbers[..8]);
    ctx.work_1700[..4].copy_from_slice(&fill.numbers[8..12]);
    let formatted = text::format(&tokens, &ctx);
    if let Some(i) = line.option {
        return formatted
            .options
            .get(usize::from(i))
            .map(|o| o.split_whitespace().collect::<Vec<_>>().join(" "))
            .filter(|o| !o.is_empty())
            .ok_or_else(|| "the message has no such choice option".into());
    }
    if let Some(i) = line.part {
        return formatted
            .pages
            .iter()
            .flat_map(|(p, _)| p.split('\n'))
            .map(|l| l.split_whitespace().collect::<Vec<_>>().join(" "))
            .filter(|l| !l.is_empty())
            .nth(usize::from(i))
            .ok_or_else(|| "the message has no such line".into());
    }
    let shown = formatted
        .pages
        .iter()
        .map(|(p, _)| p.replace('\n', " ").trim().to_owned())
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    let shown = shown.split_whitespace().collect::<Vec<_>>().join(" ");
    if shown.is_empty() {
        return Err("the message is empty".into());
    }
    Ok(shown)
}

/// How far from its number an anchor's quoted line is looked for.
const ANCHOR_WINDOW: u32 = 200;

/// The letters of a text, lower case (a quote and a line differ in
/// punctuation, spacing and control codes).
fn letters(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_ascii_alphabetic())
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

/// Where the quoted line of `anchor` is in `messages`: the nearest message
/// to its number (within [`ANCHOR_WINDOW`]) whose whole text is the
/// quote's (its start, when the quote has a placeholder), or `None`. The
/// whole quote is compared: a zone may hold lines that differ late (one
/// network's survival guide line and another's).
fn find_anchor(messages: &MessageFile, anchor: Anchor) -> Option<u32> {
    let at = anchor.quote.find(['<', '%', '[', '#']);
    let key = letters(at.map_or(anchor.quote, |i| &anchor.quote[..i]));
    if key.len() < 5 {
        return None;
    }
    let matches = |n: u32| {
        let Some(tokens) = messages
            .get(n as usize)
            .and_then(|raw| text::tokens(raw).ok())
        else {
            return false;
        };
        let f = text::format(&tokens, &text::Context::default());
        let shown = letters(&f.pages.iter().map(|(p, _)| p.as_str()).collect::<String>());
        if at.is_some() {
            shown.starts_with(&key)
        } else {
            shown == key
        }
    };
    let base = anchor.message;
    std::iter::once(Some(base))
        .chain((1..ANCHOR_WINDOW).flat_map(|d| [base.checked_sub(d), base.checked_add(d)]))
        .flatten()
        .find(|&n| matches(n))
}

/// `line` moved by as far as its anchor's quoted line stands from its
/// number on this install (unchanged without an anchor).
fn anchored(messages: &MessageFile, line: Line) -> Result<Line, String> {
    let Some(anchor) = line.anchor else {
        return Ok(line);
    };
    // The search reads up to a few hundred messages: kept per zone (and
    // its file's length) and anchor.
    type Key = (u16, usize, u32, usize);
    static FOUND: Mutex<BTreeMap<Key, Option<u32>>> = Mutex::new(BTreeMap::new());
    let key = (
        line.zone,
        messages.len(),
        anchor.message,
        anchor.quote.as_ptr() as usize,
    );
    let found = *FOUND
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .entry(key)
        .or_insert_with(|| find_anchor(messages, anchor));
    let at = found.ok_or("the line LandSandBoat quotes near it is not on this install")?;
    let message = (i64::from(line.message) + i64::from(at) - i64::from(anchor.message))
        .try_into()
        .map_err(|_| "the line's number moves out of range")?;
    Ok(Line { message, ..line })
}

/// Write the compat line of a line not shown, once per line.
fn hidden(line: Line, why: &str) {
    static SEEN: Mutex<BTreeSet<(u16, u32)>> = Mutex::new(BTreeSet::new());
    if SEEN
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert((line.zone, line.message))
    {
        eprintln!(
            "{}",
            compat_line(
                "message",
                &format!("{} {}", line.zone, line.message),
                CompatStatus::Off,
                &format!("{why}: not shown"),
            )
        );
    }
}

/// The resolver over a loaded event cache.
pub struct EventsText(pub Arc<Events>);

impl Resolver for EventsText {
    fn line(&self, l: Line, fill: &Fill) -> Option<String> {
        let result = match self.0.zones.get(&u32::from(l.zone)) {
            Some(zone) => line(&zone.data.messages, l, fill),
            None => Err("the event cache holds no messages of this zone".into()),
        };
        result.map_err(|why| hidden(l, &why)).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use formats::event::message_file_id_english;
    use formats::ftable::FileTables;
    use std::path::Path;
    use world_core::abyssea::lines as ab;

    fn zone_messages(root: &Path, zone: u16) -> MessageFile {
        let tables = FileTables::open(root).expect("file tables");
        let file = tables
            .resolve(message_file_id_english(u32::from(zone)) as usize)
            .expect("zone message slot");
        let bytes = std::fs::read(FileTables::path_for(root, &file)).expect("message file");
        MessageFile::parse(&bytes).expect("message file parses")
    }

    #[test]
    fn a_line_takes_its_numbers_plurals_names_and_player() {
        // A synthetic message: "A <number> <plural>, <key item> for <player>."
        let raw: Vec<u8> = [
            &b"A "[..],
            &[0x0A, 0x00],
            b" ",
            &[0x7F, 0x92, 0x00],
            b"[one/many]",
            b", ",
            &[0x01, 0x05, 0x35, 0x82, 0x80, 0x80, 0x80],
            b" for ",
            &[0x08],
            b".",
            &[0x7F, 0x31],
        ]
        .concat();
        let file = MessageFile::from_strings(vec![raw]);
        let fill = Fill::numbers(&[3]).with_name("stones").with_player("Pat");
        let l = Line::new(1, 0, 4);
        assert_eq!(line(&file, l, &fill).unwrap(), "A 3 many, stones for Pat.");
        assert_eq!(
            line(&file, l, &Fill::numbers(&[1]).with_name("stone")).unwrap(),
            "A 1 one, stone for ."
        );
        // Another shape is another line.
        assert!(line(&file, Line::new(1, 0, 2), &fill).is_err());
        // A choice option is its own line.
        let file = MessageFile::from_strings(vec![[
            &b"Go?"[..],
            &[0x07, 0x0B],
            b"Yes.",
            &[0x07],
            b"No.",
            &[0x7F, 0x31],
        ]
        .concat()]);
        let q = Line::new(1, 0, 0);
        assert_eq!(line(&file, q, &fill).unwrap(), "Go?");
        assert_eq!(line(&file, q.option(1), &fill).unwrap(), "No.");
        assert!(line(&file, q.option(2), &fill).is_err());
        let file = MessageFile::from_strings(vec![
            [&b"One."[..], &[0x07], b"Two.", &[0x7F, 0x31]].concat()
        ]);
        assert_eq!(line(&file, q.part(1), &fill).unwrap(), "Two.");
        assert!(line(&file, q.part(2), &fill).is_err());
        // An anchored line follows its anchor: here the quoted line and the
        // owned one after it stand two messages later than numbered.
        let file = MessageFile::from_strings(
            [&b"x"[..], b"y", b"Home sweet home.", b"Owned."]
                .iter()
                .map(|m| [*m, &[0x7F, 0x31][..]].concat())
                .collect(),
        );
        let l = Line::new(1, 1, 0).anchored(0, "Home sweet home.");
        assert_eq!(line(&file, l, &fill).unwrap(), "Owned.");
        assert!(line(
            &file,
            Line::new(1, 1, 0).anchored(0, "Not anywhere here."),
            &fill
        )
        .is_err());
        assert!(line(&file, Line::new(1, 1, 4), &fill).is_err());
    }

    /// Every line of `all` is on the install at `root`, of the shape it
    /// names, and fills to a non-empty line with its numbers shown (no
    /// text is compared).
    fn check(root: &Path, all: Vec<Line>) {
        let fill = Fill::numbers(&[7, 7, 7, 7, 7, 7, 7, 7])
            .with_slot(8, 7)
            .with_name("N")
            .with_player("P");
        let mut files = std::collections::BTreeMap::new();
        for l in all {
            let messages = files
                .entry(l.zone)
                .or_insert_with(|| zone_messages(root, l.zone));
            let shown = line(messages, l, &fill)
                .unwrap_or_else(|e| panic!("{} {}: {e}", l.zone, l.message));
            assert!(!shown.is_empty());
            let sevens = shown.matches('7').count();
            // The numbers of the message the line's anchor moved it to.
            let at = anchored(messages, l).expect("anchored").message;
            let numbers = text::tokens(messages.get(at as usize).unwrap())
                .unwrap()
                .iter()
                .take_while(|t| !matches!(t, Token::ChoiceStart))
                .filter(|t| matches!(t, Token::Number(_)))
                .count();
            // A choice option shows none of the question's numbers.
            let numbers = if l.option.is_some() { 0 } else { numbers };
            // One line of a message shows some of its numbers.
            if l.part.is_some() {
                assert!(sevens <= numbers, "{} {}", l.zone, l.message);
            } else {
                assert_eq!(sevens, numbers, "{} {}", l.zone, l.message);
            }
        }
    }

    /// Reference install: every owned line Abyssea and its atma name is there, of the
    /// shape it names, and fills to a non-empty line with its numbers
    /// shown (no text is compared here).
    #[test]
    fn abyssea_lines_resolve_on_the_reference_install() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = Path::new(&root);
        let mut all = vec![
            ab::WEAR_OFF_ONE,
            ab::WEAR_OFF_MANY,
            ab::WORN_OFF,
            ab::EJECT_WARNING,
            ab::EXITING_ONE,
            ab::EXITING_MANY,
            ab::EXITING_NOW,
            ab::NO_VISITANT_WARD,
            ab::RETURNING_IN,
            ab::RETURNING_NOW,
            ab::NO_VISITANT,
            ab::SURVEYOR,
            ab::SEEK_JOACHIM,
            ab::STORED,
            ab::SET_TO,
            ab::VISITANT_NEEDED,
            ab::OBTAINED_CRUOR,
            ab::CONFLUX_ASK,
            ab::USED_CRUOR,
            ab::NOT_ENOUGH_CRUOR,
            ab::JOACHIM_GREETING,
            ab::JOACHIM_WAIT,
            ab::NOT_EXTENDED,
            ab::PROSPECTOR,
            ab::INFUSIONIST,
        ];
        // The visit's lines are alike in the three areas.
        let alike: Vec<Line> = all
            .iter()
            .filter(|l| l.zone == ab::AREA)
            .flat_map(|l| [l.at(45), l.at(132)])
            .collect();
        all.extend(alike);
        {
            use world_core::abyssea_atma::lines as atma;
            all.extend([
                atma::LUNAR,
                atma::ALREADY,
                atma::TOO_MANY,
                atma::NOT_CLEARED,
            ]);
        }
        all.extend(
            world_core::abyssea::maws()
                .iter()
                .map(|m| ab::maw_draw(m.zone).expect("maw line")),
        );
        check(root, all);
    }

    /// Reference install: the warp networks' owned lines.
    #[test]
    fn warp_network_lines_resolve_on_the_reference_install() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = Path::new(&root);
        check(root, world_core::warp_network::lines::ALL.to_vec());
        // The anchored lines' quoted lines stand at the numbers they name.
        for l in world_core::warp_network::lines::ALL {
            if let Some(a) = l.anchor {
                let messages = zone_messages(root, l.zone);
                assert_eq!(find_anchor(&messages, a), Some(a.message), "{}", l.message);
            }
        }
        // Numbered as LandSandBoat's later client numbers Northern San
        // d'Oria (its quoted line 18526, 111 later), a guide line still
        // finds its own line here.
        use world_core::warp_network::lines::GUIDE_INFO;
        let anchor = GUIDE_INFO.anchor.unwrap();
        let later = Line {
            message: GUIDE_INFO.message + 111,
            anchor: Some(Anchor {
                message: 18526,
                ..anchor
            }),
            ..GUIDE_INFO
        };
        let messages = zone_messages(root, GUIDE_INFO.zone);
        let fill = Fill::default();
        assert_eq!(
            line(&messages, later, &fill),
            line(&messages, GUIDE_INFO, &fill)
        );
    }

    /// Reference install: the coalition desks' owned lines, in both of
    /// Adoulin's zones.
    #[test]
    fn coalition_desk_lines_resolve_on_the_reference_install() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let mut all = world_core::coalition::lines::ALL.to_vec();
        all.extend(world_core::coalition::lines::assignments());
        check(
            Path::new(&root),
            all.iter()
                .chain(all.iter().map(|l| l.at(257)).collect::<Vec<_>>().iter())
                .copied()
                .collect(),
        );
    }

    /// A segment the formatter cannot name takes the host's label; without
    /// one it shows nothing, and the line's shape is unchanged.
    #[test]
    fn an_unnamed_segment_takes_the_hosts_label() {
        // A synthetic message: "Begin <segment>!" (own wording).
        let raw: Vec<u8> = [
            &b"Begin "[..],
            &[0x01, 0x08, 0x83, 0x81, 0x85, 0x80, 0x82, 0x80, 0x80, 0x80],
            b"!",
            &[0x7F, 0x31],
        ]
        .concat();
        let file = MessageFile::from_strings(vec![raw]);
        let l = Line::new(1, 0, 0);
        let fill = Fill::default();
        assert_eq!(line(&file, l, &fill).unwrap(), "Begin !");
        assert_eq!(
            line(&file, l, &fill.with_label("the drill")).unwrap(),
            "Begin the drill!"
        );
    }

    /// Any install: every activity line (`world_core::activity_lines`) is
    /// found near its number through its anchor, of the shape the table
    /// names, and fills to a non-empty line with its numbers shown.
    #[test]
    fn activity_lines_resolve_on_any_install() {
        let Some(root) = owned_tests::install() else {
            return;
        };
        let all: Vec<Line> = world_core::activity_lines::table().lines().collect();
        assert!(all.len() > 100);
        check(Path::new(&root), all);
    }

    /// Reference install: the Waypoints' owned lines.
    #[test]
    fn waypoint_lines_resolve_on_the_reference_install() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        check(Path::new(&root), world_core::soa::lines::ALL.to_vec());
    }
}
