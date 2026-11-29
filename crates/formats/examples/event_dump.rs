//! Summarise one zone event from the owned data: the joining blocks, the
//! opcodes reachable from their entries (and from the entries the event
//! starts as threads), and optionally an instruction listing of one block.
//!
//! `cargo run -p formats --example event_dump -- <FINAL FANTASY XI> <zone> <event> [<actor hex> [<entry index>]]`
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use formats::event::{ops, script, script_file_id};
use formats::ftable::FileTables;

fn reachable(block: &script::Block, starts: &[usize]) -> BTreeSet<usize> {
    let mut seen = BTreeSet::new();
    let mut todo = starts.to_vec();
    while let Some(ip) = todo.pop() {
        if !seen.insert(ip) {
            continue;
        }
        let Ok(ins) = ops::decode(&block.code, ip) else {
            continue;
        };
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
    seen
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let root = Path::new(&args[0]);
    let zone: u32 = args[1].parse()?;
    let event: u16 = args[2].parse()?;
    let list = args
        .get(3)
        .map(|a| u32::from_str_radix(a, 16))
        .transpose()?;
    let list_entry: Option<usize> = args.get(4).map(|a| a.parse()).transpose()?;
    let tables = FileTables::open(root)?;
    let r = tables
        .resolve(script_file_id(zone) as usize)
        .ok_or("no script file")?;
    let file = script::ScriptFile::parse(&std::fs::read(FileTables::path_for(root, &r))?)?;
    let mut hist: BTreeMap<(u8, Option<u8>), usize> = BTreeMap::new();
    for (_, block) in file.joining(event) {
        let entry = block.entry_for(event).unwrap();
        // The event entry plus every entry (index) any block could start.
        let mut starts = vec![block.entries[entry].offset as usize];
        starts.extend(block.entries.iter().map(|e| e.offset as usize));
        let main = reachable(block, &starts[..1]);
        let all = reachable(block, &starts);
        println!(
            "block {:#010x}: entry {entry} at {} — {} instructions from the event entry, {} from all entries",
            block.actor,
            starts[0],
            main.len(),
            all.len()
        );
        for ip in &all {
            if let Ok(i) = ops::decode(&block.code, *ip) {
                *hist.entry((i.op, i.sub)).or_default() += 1;
            }
        }
        if list == Some(block.actor) {
            let main = match list_entry {
                Some(e) => reachable(block, &[block.entries[e].offset as usize]),
                None => main,
            };
            for ip in &main {
                let i = ops::decode(&block.code, *ip);
                let len = i.map(|i| i.len).unwrap_or(1);
                let bytes = &block.code[*ip..(*ip + len).min(block.code.len())];
                let hex: Vec<String> = bytes.iter().map(|b| format!("{b:02x}")).collect();
                println!("  {ip:6}: {}", hex.join(" "));
            }
        }
    }
    println!("opcode histogram (op, sub): count");
    for ((op, sub), n) in hist {
        match sub {
            Some(s) => println!("  {op:02x}/{s:02x}: {n}"),
            None => println!("  {op:02x}: {n}"),
        }
    }
    Ok(())
}
