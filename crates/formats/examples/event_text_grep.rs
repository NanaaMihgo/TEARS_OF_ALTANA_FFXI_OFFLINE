//! Print the owned English event messages of a zone that contain a text
//! (case-insensitive), or the messages of an index range (re751 research tool).
//!
//! `cargo run -p formats --example event_text_grep -- <FINAL FANTASY XI> <zone> <text | first-last>`
use formats::event::{message_file_id_english, text};
use formats::ftable::FileTables;
use std::path::Path;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [root, zone, pattern] = &args[..] else {
        eprintln!("event_text_grep <FINAL FANTASY XI> <zone> <text | first-last>");
        std::process::exit(2);
    };
    let root = Path::new(root);
    let zone: u32 = zone.parse().expect("zone number");
    let tables = FileTables::open(root).expect("owned file tables");
    let file = tables
        .resolve(message_file_id_english(zone) as usize)
        .expect("zone message slot");
    let bytes = std::fs::read(FileTables::path_for(root, &file)).expect("zone message file");
    let messages = text::MessageFile::parse(&bytes).expect("message file");
    let range = pattern
        .split_once('-')
        .and_then(|(a, b)| Some((a.parse::<usize>().ok()?, b.parse::<usize>().ok()?)));
    let needle = pattern.to_lowercase();
    for n in 0..messages.len() {
        let Some(raw) = messages.get(n) else { continue };
        let Ok(tokens) = text::tokens(raw) else {
            continue;
        };
        let page = text::format(&tokens, &text::Context::default());
        let joined = page
            .pages
            .iter()
            .map(|p| p.0.as_str())
            .collect::<Vec<_>>()
            .join(" / ");
        let hit = match range {
            Some((a, b)) => (a..=b).contains(&n),
            None => joined.to_lowercase().contains(&needle),
        };
        if hit {
            // re871: FFXI_TEXT_TOKENS=1 also prints the decoded tokens.
            if std::env::var_os("FFXI_TEXT_TOKENS").is_some() {
                println!("{n}\t{tokens:?}");
            }
            if page.options.is_empty() {
                println!("{n}\t{joined}");
            } else {
                println!("{n}\t{joined}\toptions: {}", page.options.join(" | "));
            }
        }
    }
}
