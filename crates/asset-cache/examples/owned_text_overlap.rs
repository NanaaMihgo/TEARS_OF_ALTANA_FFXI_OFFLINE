//! Finds text in the tree that repeats the player's install: word runs of a
//! source file that equal a run of the install's English text.
//!
//! ```sh
//! FFXI_DATA_DIR="/path/to/FINAL FANTASY XI" cargo run --release -p asset-cache \
//!     --example owned_text_overlap -- [--min WORDS] [--show] PATH...
//! ```
//!
//! The install's text is read at run time: every zone's English event
//! messages, the English item records (name and description) and the
//! English `d_msg` tables (key items, titles, menus and the rest of that
//! file range), the battle-message and skill-name tables and the client
//! message table the log's system rows come from. A PATH is a file or a folder (walked for `.rs`, `.tsv`,
//! `.txt`, `.md`, `.py`, `.json`, `.toml`, `.bakes` and `*-plan` files). Words are
//! lowercased letters, digits and apostrophes; a hit is a run of at least
//! `--min` words (each with a letter) (default 7) that the install also has, reported as
//! `file:line: N words, <source>`, with the tree's run of words. `--show`
//! adds the install's whole line (for a private terminal: never paste it
//! into the tree).
//!
//! A source line's string escapes (`\x7f`, `\u{..}`, `\n` and the rest)
//! count as spaces, so a byte-string fixture that spells an install
//! template between its control codes is found like plain text.
//!
//! This tool holds no install text; it only compares.
use formats::event::text;
use formats::event::{message_file_id_english, text::MessageFile};
use formats::ftable::FileTables;
use formats::item_record::{ItemRecord, Kind, RECORD_SIZE};
use formats::message::MessageTable;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// The English `d_msg` tables scanned (the FTABLE range that holds them).
const DMSG: std::ops::Range<usize> = 55_400..55_900;

fn words(s: &str) -> Vec<String> {
    s.to_ascii_lowercase()
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '\''))
        .map(|w| w.trim_matches('\'').to_owned())
        .filter(|w| !w.is_empty())
        .collect()
}

/// A source line with its string escapes (`\x7f`, `\u{2026}`, `\n`, ...)
/// turned into spaces, as the install's control codes are.
fn unescape(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('x') => {
                for _ in 0..2 {
                    chars.next_if(char::is_ascii_hexdigit);
                }
            }
            Some('u') if chars.peek() == Some(&'{') => {
                for c in chars.by_ref() {
                    if c == '}' {
                        break;
                    }
                }
            }
            Some('n' | 't' | 'r' | '0' | '\\' | '\'' | '"') | None => {}
            Some(other) => out.push(other),
        }
        out.push(' ');
    }
    out
}

/// A run's key, or `None` for a run with a word that has no letter (number
/// columns are not text).
fn key(ws: &[String]) -> Option<u64> {
    use std::hash::{Hash, Hasher};
    if !ws
        .iter()
        .all(|w| w.chars().any(|c| c.is_ascii_alphabetic()))
    {
        return None;
    }
    let mut h = std::collections::hash_map::DefaultHasher::new();
    ws.hash(&mut h);
    Some(h.finish())
}

/// Printable ASCII runs of client-encoded bytes.
fn ascii(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|&b| {
            if (0x20..0x7f).contains(&b) {
                b as char
            } else {
                ' '
            }
        })
        .collect()
}

struct Install {
    root: PathBuf,
    tables: FileTables,
    /// (source name, its text).
    lines: Vec<(String, String)>,
}

impl Install {
    fn read(&self, slot: usize) -> Option<Vec<u8>> {
        let file = self.tables.resolve(slot)?;
        std::fs::read(FileTables::path_for(&self.root, &file)).ok()
    }
    fn load(&mut self) {
        for zone in 0..1000u32 {
            let Some(bytes) = self.read(message_file_id_english(zone) as usize) else {
                continue;
            };
            let Ok(file) = MessageFile::parse(&bytes) else {
                continue;
            };
            for n in 0..file.len() {
                let raw = file.get(n).unwrap();
                let shown = match text::tokens(raw) {
                    Ok(t) => {
                        let f = text::format(&t, &text::Context::default());
                        let mut s: Vec<String> = f.pages.into_iter().map(|(p, _)| p).collect();
                        s.extend(f.options);
                        s.join(" ")
                    }
                    Err(_) => ascii(raw),
                };
                self.lines.push((format!("zone {zone} message {n}"), shown));
            }
        }
        for kind in Kind::ALL.into_iter().chain(Kind::LATER) {
            let (first, count, slot) = kind.table();
            let Some(bytes) = self.read(slot as usize) else {
                continue;
            };
            for (i, rec) in bytes
                .as_chunks::<RECORD_SIZE>()
                .0
                .iter()
                .enumerate()
                .take(count as usize)
            {
                let id = first + i as u32;
                if let Ok(r) = ItemRecord::decode(rec, id) {
                    self.lines.push((format!("item {id} name"), ascii(&r.name)));
                    self.lines
                        .push((format!("item {id} description"), ascii(&r.description)));
                }
            }
        }
        use asset_cache::ui_combat::{MESSAGES_SLOT, RESULT_SLOT, SKILL_SLOT};
        for slot in [MESSAGES_SLOT, SKILL_SLOT] {
            let Some(entries) = self
                .read(slot)
                .and_then(|b| formats::battle_message::decode_any(&b).ok())
            else {
                continue;
            };
            for (n, e) in entries.iter().enumerate() {
                self.lines
                    .push((format!("battle table slot {slot} entry {n}"), ascii(e)));
            }
        }
        if let Some(file) = self
            .read(RESULT_SLOT)
            .and_then(|b| MessageFile::parse(&b).ok())
        {
            for n in 0..file.len() {
                let raw = file.get(n).unwrap();
                self.lines
                    .push((format!("system slot {RESULT_SLOT} row {n}"), ascii(raw)));
            }
        }
        for slot in DMSG {
            let Some(bytes) = self.read(slot) else {
                continue;
            };
            let Ok(table) = MessageTable::decode(&bytes) else {
                continue;
            };
            for row in 0..table.len() {
                if let Some(r) = table.row(row) {
                    self.lines
                        .push((format!("d_msg slot {slot} row {row}"), ascii(r)));
                }
            }
        }
    }
}

fn walk(path: &Path, out: &mut Vec<PathBuf>) {
    if path.is_dir() {
        let Ok(dir) = std::fs::read_dir(path) else {
            return;
        };
        let mut entries: Vec<PathBuf> = dir.flatten().map(|e| e.path()).collect();
        entries.sort();
        for p in entries {
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if name.starts_with('.') || name == "target" {
                continue;
            }
            walk(&p, out);
        }
    } else {
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
        if matches!(
            ext,
            "rs" | "tsv" | "txt" | "md" | "py" | "json" | "toml" | "bakes"
        ) || name.ends_with("-plan")
        {
            out.push(path.to_owned());
        }
    }
}

fn main() {
    let mut min = 7usize;
    let mut show = false;
    let mut paths = Vec::new();
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--min" => {
                min = args
                    .next()
                    .and_then(|v| v.parse().ok())
                    .expect("--min WORDS")
            }
            "--show" => show = true,
            _ => paths.push(PathBuf::from(a)),
        }
    }
    let root = PathBuf::from(std::env::var_os("FFXI_DATA_DIR").expect("set FFXI_DATA_DIR"));
    let tables = FileTables::open(&root).expect("the install's file tables");
    let mut install = Install {
        root,
        tables,
        lines: Vec::new(),
    };
    install.load();
    // Every `min`-word run of the install, to the first line that has it.
    let mut runs: HashMap<u64, u32> = HashMap::new();
    for (i, (_, line)) in install.lines.iter().enumerate() {
        let ws = words(line);
        for w in ws.windows(min).filter_map(key) {
            runs.entry(w).or_insert(i as u32);
        }
    }
    eprintln!(
        "{} install lines, {} runs of {min} words",
        install.lines.len(),
        runs.len()
    );
    let mut files = Vec::new();
    for p in &paths {
        walk(p, &mut files);
    }
    let mut hits = 0usize;
    for file in files {
        let Ok(body) = std::fs::read_to_string(&file) else {
            continue;
        };
        // The file's words with their line numbers.
        let mut ws = Vec::new();
        let mut at = Vec::new();
        for (n, line) in body.lines().enumerate() {
            for w in words(&unescape(line)) {
                ws.push(w);
                at.push(n + 1);
            }
        }
        let mut i = 0;
        while i + min <= ws.len() {
            let Some(&source) = key(&ws[i..i + min]).and_then(|k| runs.get(&k)) else {
                i += 1;
                continue;
            };
            let mut end = i + min;
            while end < ws.len()
                && key(&ws[end + 1 - min..=end]).is_some_and(|k| runs.contains_key(&k))
            {
                end += 1;
            }
            let (name, line) = &install.lines[source as usize];
            println!(
                "{}:{}: {} words, {name}: {}",
                file.display(),
                at[i],
                end - i,
                ws[i..end].join(" ")
            );
            if show {
                println!(
                    "    install: {}",
                    line.split_whitespace().collect::<Vec<_>>().join(" ")
                );
            }
            hits += 1;
            i = end;
        }
    }
    eprintln!("{hits} hits");
}
