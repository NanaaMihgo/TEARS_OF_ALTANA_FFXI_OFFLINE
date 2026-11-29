//! Owned event survey (Gate N1): which dialogue each zone event shows, so
//! mission-giver events can be found in the owned scripts and messages.
//!
//! - `event_survey <events.cache> <zone> list` — every block (actor id, name)
//!   and its event ids, each with the message numbers its reachable code
//!   shows and the first words of the first one;
//! - `event_survey <events.cache> <zone> event <id>` — the participants and
//!   every message the event's reachable code shows, in code order, in full;
//! - `event_survey <events.cache> <zone> grep <text>` — message numbers whose
//!   text contains `text` (case-insensitive) and the events that show them;
//! - `event_survey <events.cache> <zone> text <first> [<last>]` — messages by
//!   number.
//!
//! Message operands read: 0x1D W@1, 0x2B W@5, 0x24 W@1, 0x48 W@1, 0xB0 W@10,
//! 0xD4 sub 0/2 W@2 (SPEC-events §2.6). A work operand (no bit 15) is
//! printed as `var`.
use asset_cache::events;
use formats::event::{ops, text};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

fn u16_at(code: &[u8], at: usize) -> Option<u16> {
    code.get(at..at + 2)
        .map(|b| u16::from_le_bytes([b[0], b[1]]))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Msg {
    Const(i32),
    Var(u16),
}

/// Messages shown by the code reachable from (block, entry offset),
/// following jumps/calls and threads started on other blocks by entry index.
fn messages(
    script: &formats::event::script::ScriptFile,
    start: Vec<(usize, usize)>,
) -> (Vec<(usize, Msg)>, BTreeSet<u32>) {
    let (out, actors, _) = reach(script, start);
    (out, actors)
}

/// Shown messages, named actors and every reached (block, offset).
type Reach = (Vec<(usize, Msg)>, BTreeSet<u32>, BTreeSet<(usize, usize)>);

/// [`messages`] plus every reached (block, offset).
fn reach(script: &formats::event::script::ScriptFile, start: Vec<(usize, usize)>) -> Reach {
    let mut out = Vec::new();
    let mut actors = BTreeSet::new();
    let mut todo = start;
    let mut seen = BTreeSet::new();
    while let Some((block, ip)) = todo.pop() {
        if !seen.insert((block, ip)) {
            continue;
        }
        let b = &script.blocks[block];
        let Ok(ins) = ops::decode(&b.code, ip) else {
            continue;
        };
        let at = match (ins.op, ins.sub) {
            (0x1D | 0x24 | 0x48, _) => Some(1),
            (0x2B, _) => Some(5),
            (0xB0, _) => Some(10),
            (0xD4, Some(0 | 2)) => Some(2),
            _ => None,
        };
        if let Some(at) = at.and_then(|a| u16_at(&b.code, ip + a)) {
            let m = if at & 0x8000 != 0 {
                Msg::Const(b.constant(at).unwrap_or(-1))
            } else {
                Msg::Var(at)
            };
            out.push((block << 16 | ip, m));
        }
        let bytes = &b.code[ip..ip + ins.len];
        if matches!(ins.op, 0x27..=0x29) {
            let actor = u32::from_le_bytes([bytes[2], bytes[3], bytes[4], bytes[5]]);
            actors.insert(actor);
            if let Some((i, tb)) = script
                .blocks
                .iter()
                .enumerate()
                .find(|(_, x)| x.actor == actor)
            {
                if let Some(e) = tb.entries.get(bytes[6] as usize) {
                    todo.push((i, e.offset as usize));
                }
            }
        }
        match ins.flow {
            ops::Flow::Next | ops::Flow::SwitchCall { .. } => todo.push((block, ip + ins.len)),
            ops::Flow::Jump(t) => todo.push((block, t as usize)),
            ops::Flow::Branch(t) | ops::Flow::Call(t) => {
                todo.push((block, ip + ins.len));
                todo.push((block, t as usize));
            }
            _ => {}
        }
    }
    out.sort();
    out.dedup_by(|a, b| a.1 == b.1);
    (out, actors, seen)
}

fn render(z: &events::Zone, n: i32) -> String {
    let Some(raw) = usize::try_from(n).ok().and_then(|n| z.data.messages.get(n)) else {
        return "<none>".into();
    };
    let Ok(tokens) = text::tokens(raw) else {
        return "<bad text>".into();
    };
    let ctx = text::Context {
        player: "<player>".into(),
        speaker: "<speaker>".into(),
        items: (*z.data.items).clone(),
        ..Default::default()
    };
    let f = text::format(&tokens, &ctx);
    let mut s = f
        .pages
        .iter()
        .map(|(p, _)| p.replace('\n', " "))
        .collect::<Vec<_>>()
        .join(" / ");
    if !f.options.is_empty() {
        s.push_str(&format!(" [choice: {}]", f.options.join(" | ")));
    }
    s
}

fn name(z: &events::Zone, actor: u32) -> String {
    if actor == formats::event::PLAYER_ACTOR {
        return "<player block>".into();
    }
    z.names.get(&actor).cloned().unwrap_or_default()
}

fn main() -> Result<(), String> {
    let a: Vec<_> = std::env::args().skip(1).collect();
    // Gate N2: `--items <FINAL FANTASY XI> <text>` lists the owned general
    // items whose name contains `text` (to find the ids a mission's
    // messages name through their parameters).
    if a.first().map(String::as_str) == Some("--items") && a.len() == 3 {
        let want = a[2].to_lowercase();
        let root = Path::new(&a[1]);
        for id in 0..2 * formats::general_item::ROWS as u32 {
            let names = if id < 4096 {
                formats::general_item::GeneralItemRecord::read_owned(root, id)
                    .map(|r| (r.singular_bytes, r.name_bytes))
            } else {
                formats::usable_item::UsableItemRecord::read_owned(root, id)
                    .map(|r| (r.singular_bytes, r.name_bytes))
            };
            let Ok((singular, long)) = names else {
                continue;
            };
            let name = String::from_utf8_lossy(&singular).into_owned();
            let long = String::from_utf8_lossy(&long).into_owned();
            if name.to_lowercase().contains(&want) || long.to_lowercase().contains(&want) {
                println!("item {id}: {name} ({long})");
            }
        }
        return Ok(());
    }
    // Gate N2: `--actors <area file>` lists a catalog area's actors (id,
    // role, name), to bind a mission objective to the area's own hostiles.
    if a.first().map(String::as_str) == Some("--actors") && a.len() == 2 {
        let area = asset_cache::area::read(Path::new(&a[1]))?;
        println!("area ordinal {}", area.binding().area_ordinal);
        for x in area.actors() {
            println!("{:#010x} {:?} {} at {:.1?}", x.id, x.role, x.name, x.home);
        }
        return Ok(());
    }
    // `--op <events.cache> <scenes.txt> <op hex> [<sub>]`: the scenes
    // (`zone/event` lines; `all` = every event of every cached zone) whose
    // reachable code holds that instruction, with each hit's block actor,
    // offset and bytes.
    if a.first().map(String::as_str) == Some("--op") && (a.len() == 4 || a.len() == 5) {
        let cache = events::read(Path::new(&a[1]))?;
        let scenes = if a[2] == "all" {
            let mut all = String::new();
            for (zone, z) in &cache.zones {
                let ids: BTreeSet<u16> = z
                    .data
                    .script
                    .blocks
                    .iter()
                    .flat_map(|b| b.entries.iter().map(|e| e.id))
                    .filter(|id| *id != formats::event::script::LABEL_ENTRY)
                    .collect();
                for id in ids {
                    all.push_str(&format!("{zone}/{id}\n"));
                }
            }
            all
        } else {
            std::fs::read_to_string(&a[2]).map_err(|e| e.to_string())?
        };
        let op = u8::from_str_radix(a[3].trim_start_matches("0x"), 16).map_err(|_| "op")?;
        let sub: Option<u8> = a.get(4).map(|s| s.parse()).transpose().map_err(|_| "sub")?;
        let (mut scanned, mut hits) = (0, 0);
        for line in scenes.lines().filter(|l| !l.trim().is_empty()) {
            let (zone, event) = line.trim().split_once('/').ok_or("scene line")?;
            let zone: u32 = zone.parse().map_err(|_| "scene zone")?;
            let event: u16 = event.parse().map_err(|_| "scene event")?;
            let z = cache
                .zone(zone)
                .ok_or(format!("zone {zone} not in cache"))?;
            let script = &z.data.script;
            let start = script
                .joining(event)
                .filter_map(|(i, b)| Some((i, b.entries[b.entry_for(event)?].offset as usize)))
                .collect();
            scanned += 1;
            let (_, _, seen) = reach(script, start);
            let mut found = Vec::new();
            for (bi, ip) in seen {
                let b = &script.blocks[bi];
                let Ok(ins) = ops::decode(&b.code, ip) else {
                    continue;
                };
                if ins.op == op && sub.is_none_or(|s| ins.sub == Some(s)) {
                    let bytes: Vec<String> = b.code[ip..ip + ins.len]
                        .iter()
                        .map(|x| format!("{x:02x}"))
                        .collect();
                    found.push(format!("{:#010x}@{ip} [{}]", b.actor, bytes.join(" ")));
                }
            }
            if !found.is_empty() {
                hits += 1;
                println!("{zone}/{event}: {}", found.join("; "));
            }
        }
        println!("{hits} of {scanned} scenes reach op {op:02x} sub {sub:?}");
        return Ok(());
    }
    if a.len() < 3 {
        return Err("event_survey <events.cache> <zone> list | event <id> | grep <text> | text <first> [<last>]".into());
    }
    let cache = events::read(Path::new(&a[0]))?;
    let zone: u32 = a[1].parse().map_err(|_| "zone")?;
    let z = cache.zone(zone).ok_or("zone not in cache")?;
    let script = &z.data.script;
    let event_messages = |event: u16| {
        let start = script
            .joining(event)
            .map(|(i, b)| (i, b.entries[b.entry_for(event).unwrap()].offset as usize))
            .collect();
        messages(script, start)
    };
    match a[2].as_str() {
        "list" => {
            for (i, b) in script.blocks.iter().enumerate() {
                let ids: Vec<u16> = b
                    .entries
                    .iter()
                    .map(|e| e.id)
                    .filter(|id| *id != formats::event::script::LABEL_ENTRY)
                    .collect();
                if ids.is_empty() {
                    continue;
                }
                println!("block {i} actor {:#010x} {:?}", b.actor, name(z, b.actor));
                for e in b.entries.iter().filter(|e| e.id != 0xFFFF) {
                    let (m, _) = messages(script, vec![(i, e.offset as usize)]);
                    if m.is_empty() {
                        continue;
                    }
                    let first = m.iter().find_map(|(_, m)| match m {
                        Msg::Const(n) => Some(*n),
                        Msg::Var(_) => None,
                    });
                    let list: Vec<String> = m
                        .iter()
                        .map(|(_, m)| match m {
                            Msg::Const(n) => n.to_string(),
                            Msg::Var(v) => format!("var{v:#x}"),
                        })
                        .collect();
                    let snippet: String = first
                        .map(|n| render(z, n).chars().take(90).collect())
                        .unwrap_or_default();
                    println!("  event {:5} msgs [{}] {snippet}", e.id, list.join(","));
                }
            }
        }
        "event" if a.len() == 4 => {
            let event: u16 = a[3].parse().map_err(|_| "event")?;
            let joining: Vec<String> = script
                .joining(event)
                .map(|(_, b)| format!("{:#010x} {:?}", b.actor, name(z, b.actor)))
                .collect();
            println!("zone {zone} event {event}: joining {}", joining.join("; "));
            let parts: Vec<String> = z
                .data
                .participants(event)
                .into_iter()
                .map(|id| format!("{id:#010x} {:?}", name(z, id)))
                .collect();
            println!("participants {}", parts.join("; "));
            let (m, _) = event_messages(event);
            for (at, m) in m {
                let block = &script.blocks[at >> 16];
                match m {
                    Msg::Const(n) => {
                        println!("  [{:?}] msg {n}: {}", name(z, block.actor), render(z, n))
                    }
                    Msg::Var(v) => println!("  [{:?}] msg var {v:#x}", name(z, block.actor)),
                }
            }
        }
        "grep" if a.len() == 4 => {
            let needle = a[3].to_lowercase();
            let mut hits = BTreeMap::new();
            for n in 0..z.data.messages.len() {
                let t = render(z, n as i32);
                if t.to_lowercase().contains(&needle) {
                    hits.insert(n as i32, t);
                }
            }
            let mut users: BTreeMap<i32, BTreeSet<(u32, u16)>> = BTreeMap::new();
            for (i, b) in script.blocks.iter().enumerate() {
                for e in b.entries.iter().filter(|e| e.id != 0xFFFF) {
                    let (m, _) = messages(script, vec![(i, e.offset as usize)]);
                    for (_, m) in m {
                        if let Msg::Const(n) = m {
                            if hits.contains_key(&n) {
                                users.entry(n).or_default().insert((b.actor, e.id));
                            }
                        }
                    }
                }
            }
            for (n, t) in hits {
                let u: Vec<String> = users
                    .get(&n)
                    .into_iter()
                    .flatten()
                    .map(|(a, e)| format!("{}:{e}", name(z, *a)))
                    .collect();
                println!("msg {n} [{}]: {t}", u.join(", "));
            }
        }
        "tokens" if a.len() == 4 => {
            let n: usize = a[3].parse().map_err(|_| "message")?;
            let raw = z.data.messages.get(n).ok_or("no message")?;
            println!("{:?}", text::tokens(raw));
        }
        "text" if a.len() >= 4 => {
            let first: i32 = a[3].parse().map_err(|_| "first")?;
            let last: i32 = a
                .get(4)
                .map_or(Ok(first), |s| s.parse())
                .map_err(|_| "last")?;
            for n in first..=last {
                println!("msg {n}: {}", render(z, n));
            }
        }
        "dis" if a.len() == 5 => {
            // dis <actor hex> <event>: linear listing of the reachable code
            // of that block's entry (offset, op, sub, bytes; messages shown).
            let actor =
                u32::from_str_radix(a[3].trim_start_matches("0x"), 16).map_err(|_| "actor")?;
            let event: u16 = a[4].parse().map_err(|_| "event")?;
            let (bi, b) = script
                .blocks
                .iter()
                .enumerate()
                .find(|(_, b)| b.actor == actor)
                .ok_or("no block")?;
            let entry = b.entry_for(event).ok_or("no entry")?;
            let mut seen = BTreeSet::new();
            let mut todo = vec![b.entries[entry].offset as usize];
            while let Some(ip) = todo.pop() {
                if !seen.insert(ip) {
                    continue;
                }
                if let Ok(ins) = ops::decode(&b.code, ip) {
                    match ins.flow {
                        ops::Flow::Next | ops::Flow::SwitchCall { .. } => todo.push(ip + ins.len),
                        ops::Flow::Jump(t) => todo.push(t as usize),
                        ops::Flow::Branch(t) | ops::Flow::Call(t) => {
                            todo.push(ip + ins.len);
                            todo.push(t as usize);
                        }
                        _ => {}
                    }
                }
            }
            println!(
                "block {bi} actor {actor:#010x} entry {entry} constants {:?}",
                b.constants
            );
            for ip in seen {
                let Ok(ins) = ops::decode(&b.code, ip) else {
                    println!("{ip:5}: ??");
                    continue;
                };
                let bytes: Vec<String> = b.code[ip..ip + ins.len]
                    .iter()
                    .map(|x| format!("{x:02x}"))
                    .collect();
                let (m, _) = messages(script, vec![(bi, ip)]);
                let note = match (ins.op, m.first()) {
                    (0x1D | 0x24 | 0x48 | 0x2B | 0xB0 | 0xD4, Some((_, Msg::Const(n)))) => {
                        render(z, *n).chars().take(70).collect::<String>()
                    }
                    _ => String::new(),
                };
                println!(
                    "{ip:5}: {:02x} {:?} [{}] {:?} {note}",
                    ins.op,
                    ins.sub,
                    bytes.join(" "),
                    ins.flow
                );
            }
        }
        _ => return Err("unknown mode".into()),
    }
    Ok(())
}
