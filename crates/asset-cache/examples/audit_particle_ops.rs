//! Particle research: a census of the type-5 generator program ops across
//! every file the install's file tables resolve (VTABLE/FTABLE, all ROM
//! folders), to rank the ops the engine cannot play yet. Prints only;
//! nothing is written.
//!
//! Each type-5 chunk is read the way the generator bake reads it
//! (`research_program_ops`); an op is unknown when
//! `research_known(section, code)` refuses it. The per-path admissions the
//! bake adds (weather's update 0x33/0x60 and emitter 0x15, the candidate
//! lightning) are not applied; those ops are marked `weather-admitted`.
//! The bake's conditional refusals of known ops (init 0x32 off a ring,
//! emitter 0x0A outside a scene camera) are not counted.
//!
//! Per (section, op): commands, generators holding it, distinct generator
//! payloads, files, generators for which it is the only unknown op (also
//! with the weather admissions applied), the generators by file group (a
//! guess from the slot range) and examples; then the exact sets of unknown
//! ops of the blocked generators (ops that only occur together are one
//! unit of work).
//!
//! Then, for every fully known generator, the first refusal of each bake
//! path (`research_path_refusals`: the path's bake gates and the runtime
//! gates of its simulation; resource checks such as MMB models are not
//! applied) by reason: what a generator would still lose if that path
//! played it.
//!
//! Then the parity of every op seen (`original_emote_particle::parity`:
//! checked against the client's handler, unchecked, partial, ignored, or
//! skipped by the client too) with its census, and the gaps (partial,
//! ignored, unchecked) ranked by the generators holding them.
//!
//! Usage: `audit_particle_ops <owned-root>`.
use asset_cache::original_emote_particle::{
    ops_j::BAKE_PATHS,
    parity::{parity, Parity},
    research_create, research_known, research_path_refusals, research_program_ops, Section,
};
use formats::ftable::FileTables;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

const SECTIONS: [Section; 4] = [
    Section::Emitter,
    Section::Init,
    Section::Update,
    Section::Death,
];
const SECTION_NAMES: [&str; 4] = ["emitter", "init", "update", "death"];
const EXAMPLES: usize = 4;

#[derive(Default)]
struct OpStat {
    commands: u64,
    generators: u64,
    sole: u64,
    sole_weather: u64,
    unique: HashSet<u64>,
    files: BTreeSet<usize>,
    groups: BTreeMap<&'static str, u64>,
    /// Generators holding the op by create kind.
    kinds: BTreeMap<u8, u64>,
    /// Generators holding the op with the single-file flag (bit 29).
    single: u64,
    examples: Vec<(usize, [u8; 4])>,
}

/// Generators refused for one reason and a few examples (file, tag).
type Refusals = (u64, Vec<(usize, [u8; 4])>);

#[derive(Default)]
struct Census {
    files_read: u64,
    files_unreadable: u64,
    files_not_containers: u64,
    files_with_generators: u64,
    generators: u64,
    unique: HashSet<u64>,
    refused: BTreeMap<String, u64>,
    refused_examples: BTreeMap<String, Vec<(usize, [u8; 4])>>,
    known: u64,
    blocked: u64,
    /// Distinct unknown ops per blocked generator -> generators.
    blockers: BTreeMap<usize, u64>,
    /// Generators blocked only by weather-admitted ops.
    weather_only: u64,
    /// The exact set of unknown ops of a blocked generator -> generators.
    sets: HashMap<Vec<(u8, u8)>, u64>,
    ops: HashMap<(u8, u8), OpStat>,
    /// Generators by create kind.
    kinds: BTreeMap<u8, u64>,
    /// Per bake path: fully known generators admitted, and refusals by reason.
    path_admitted: [u64; 4],
    path_refused: [BTreeMap<String, Refusals>; 4],
}

impl Census {
    fn merge(&mut self, mut o: Census) {
        self.files_read += o.files_read;
        self.files_unreadable += o.files_unreadable;
        self.files_not_containers += o.files_not_containers;
        self.files_with_generators += o.files_with_generators;
        self.generators += o.generators;
        self.unique.extend(o.unique);
        for (k, v) in o.refused {
            *self.refused.entry(k).or_default() += v;
        }
        for (k, v) in o.refused_examples {
            let e = self.refused_examples.entry(k).or_default();
            e.extend(v);
            e.truncate(EXAMPLES);
        }
        self.known += o.known;
        self.blocked += o.blocked;
        for (k, v) in o.blockers {
            *self.blockers.entry(k).or_default() += v;
        }
        self.weather_only += o.weather_only;
        for p in 0..4 {
            self.path_admitted[p] += o.path_admitted[p];
            for (k, (n, ex)) in std::mem::take(&mut o.path_refused[p]) {
                let e = self.path_refused[p].entry(k).or_default();
                e.0 += n;
                e.1.extend(ex);
                e.1.sort();
                e.1.truncate(EXAMPLES);
            }
        }
        for (k, v) in o.kinds {
            *self.kinds.entry(k).or_default() += v;
        }
        for (k, v) in o.sets {
            *self.sets.entry(k).or_default() += v;
        }
        for (k, v) in o.ops {
            let s = self.ops.entry(k).or_default();
            s.commands += v.commands;
            s.generators += v.generators;
            s.sole += v.sole;
            s.sole_weather += v.sole_weather;
            s.single += v.single;
            s.unique.extend(v.unique);
            s.files.extend(v.files);
            for (g, n) in v.groups {
                *s.groups.entry(g).or_default() += n;
            }
            for (g, n) in v.kinds {
                *s.kinds.entry(g).or_default() += n;
            }
            s.examples.extend(v.examples);
            s.examples.sort();
            s.examples.truncate(EXAMPLES);
        }
    }
}

/// A rough guess at what reads the file, from its slot (the ranges the
/// bakes use; `action_effects::resource_slot`, `ftable::zone_slot`,
/// `ftable::model_slot`). Overlaps resolve to the first match.
fn group(slot: usize) -> &'static str {
    match slot {
        100..=355 | 83_891..=84_634 => "zone",
        1300..=2799 | 51_795..=53_294 | 99_907..=100_406 | 101_739..=110_000 => "model",
        2800..=3399 => "action4/8(magic)",
        3400..=3899 => "action3(ws)",
        3900..=4411 | 50_159..=51_182 | 60_729..=61_240 | 86_791..=90_000 => "action7/11(tp-move)",
        4412..=4911 => "action6/10(ability)",
        4912..=5011 | 56_585..=57_600 => "action5/9(item)",
        49_391..=50_158 => "action13(pet)",
        7072..=29_528 => "pc-body",
        33_227..=38_602 | 61_451..=61_786 => "pc-ws",
        _ => "other",
    }
}

fn hash(bytes: &[u8]) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    bytes.hash(&mut h);
    h.finish()
}

fn scan(index: usize, slot: usize, path: &Path, c: &mut Census) {
    let Ok(bytes) = std::fs::read(path) else {
        c.files_unreadable += 1;
        return;
    };
    c.files_read += 1;
    let records = match formats::rom::walk_chunks(&bytes)
        .or_else(|_| formats::rom::walk_chunks_raw_tags(&bytes))
    {
        Ok(r) => r,
        Err(_) => {
            c.files_not_containers += 1;
            return;
        }
    };
    let mut any = false;
    for r in records.iter().filter(|r| r.declared & 0x7f == 5) {
        any = true;
        c.generators += 1;
        let end = r.offset + r.region();
        let Some(payload) = bytes.get(r.payload_at()..end) else {
            *c.refused.entry("record span".into()).or_default() += 1;
            continue;
        };
        let h = hash(payload);
        c.unique.insert(h);
        let ops = match research_program_ops(payload) {
            Ok(ops) => ops,
            Err(e) => {
                let ex = c.refused_examples.entry(e.clone()).or_default();
                if ex.len() < EXAMPLES {
                    ex.push((index, r.tag));
                }
                *c.refused.entry(e).or_default() += 1;
                continue;
            }
        };
        let kind = research_create(payload).map_or(0, |(k, _)| k);
        let single = payload
            .get(0x68..0x6c)
            .is_some_and(|w| u32::from_le_bytes(w.try_into().unwrap()) & (1 << 29) != 0);
        *c.kinds.entry(kind).or_default() += 1;
        let mut seen: BTreeSet<(u8, u8)> = BTreeSet::new();
        let mut unknown: BTreeSet<(u8, u8)> = BTreeSet::new();
        for (s, list) in ops.iter().enumerate() {
            for &code in list {
                let key = (s as u8, code);
                c.ops.entry(key).or_default().commands += 1;
                seen.insert(key);
                if !research_known(SECTIONS[s], code) {
                    unknown.insert(key);
                }
            }
        }
        for key in &seen {
            let s = c.ops.get_mut(key).unwrap();
            s.generators += 1;
            s.unique.insert(h);
            s.files.insert(index);
            *s.groups.entry(group(slot)).or_default() += 1;
            *s.kinds.entry(kind).or_default() += 1;
            s.single += u64::from(single);
            if s.examples.len() < EXAMPLES {
                s.examples.push((index, r.tag));
            }
        }
        if unknown.is_empty() {
            c.known += 1;
            if let Ok(paths) = research_path_refusals(payload, r.tag) {
                for (p, refusal) in paths.into_iter().enumerate() {
                    match refusal {
                        None => c.path_admitted[p] += 1,
                        Some(reason) => {
                            let e = c.path_refused[p].entry(reason).or_default();
                            e.0 += 1;
                            if e.1.len() < EXAMPLES {
                                e.1.push((index, r.tag));
                            }
                        }
                    }
                }
            }
            continue;
        }
        c.blocked += 1;
        *c.blockers.entry(unknown.len()).or_default() += 1;
        let list: Vec<_> = unknown.iter().copied().collect();
        if let [only] = list[..] {
            c.ops.get_mut(&only).unwrap().sole += 1;
        }
        let rest: Vec<_> = unknown
            .iter()
            .copied()
            .filter(|k| !weather_admitted(*k))
            .collect();
        match rest[..] {
            [] => c.weather_only += 1,
            [only] => c.ops.get_mut(&only).unwrap().sole_weather += 1,
            _ => (),
        }
        *c.sets.entry(list).or_default() += 1;
    }
    if any {
        c.files_with_generators += 1;
    }
}

fn tag(t: [u8; 4]) -> String {
    t.iter()
        .map(|&b| {
            if (0x21..0x7f).contains(&b) {
                (b as char).to_string()
            } else {
                format!("\\x{b:02x}")
            }
        })
        .collect()
}

fn weather_admitted(key: (u8, u8)) -> bool {
    matches!(key, (2, 0x33) | (2, 0x60) | (0, 0x15))
}

fn op_name(key: (u8, u8)) -> String {
    format!("{}/{:02x}", SECTION_NAMES[key.0 as usize], key.1)
}

fn main() -> Result<(), String> {
    let root: PathBuf = std::env::args_os()
        .nth(1)
        .ok_or("audit_particle_ops <owned-root>")?
        .into();
    let tables = FileTables::open(&root).map_err(|e| e.to_string())?;
    // Every distinct physical file once, with its first slot.
    let mut files: Vec<(usize, String)> = Vec::new();
    let mut paths = HashSet::new();
    for (slot, r) in tables.inventory() {
        let rel = r.relative_path();
        if paths.insert(rel.clone()) {
            files.push((slot, rel));
        }
    }
    let next = AtomicUsize::new(0);
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let mut census = Census::default();
    std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads)
            .map(|_| {
                scope.spawn(|| {
                    let mut c = Census::default();
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        let Some((slot, rel)) = files.get(i) else {
                            break;
                        };
                        scan(i, *slot, &root.join(rel), &mut c);
                    }
                    c
                })
            })
            .collect();
        for w in workers {
            census.merge(w.join().expect("worker"));
        }
    });
    let c = census;
    let pct = |n: u64| 100. * n as f64 / c.generators.max(1) as f64;
    println!("FILES\tresolved={}", files.len());
    println!(
        "FILES\tread={}\tunreadable={}\tnot-containers={}\twith-generators={}",
        c.files_read, c.files_unreadable, c.files_not_containers, c.files_with_generators
    );
    let refused: u64 = c.refused.values().sum();
    println!(
        "GENERATORS\ttotal={}\tdistinct-payloads={}\tfully-known={} ({:.1}%)\tblocked-by-unknown-op={} ({:.1}%)\trefused-structurally={} ({:.1}%)",
        c.generators,
        c.unique.len(),
        c.known,
        pct(c.known),
        c.blocked,
        pct(c.blocked),
        refused,
        pct(refused)
    );
    println!(
        "GENERATORS\tblocked-only-by-weather-admitted-ops={} (playable on the weather path)",
        c.weather_only
    );
    let kinds: Vec<String> = c
        .kinds
        .iter()
        .map(|(k, n)| format!("{k:02x}={n}"))
        .collect();
    println!("KINDS\t{}", kinds.join(","));
    for (n, g) in &c.blockers {
        println!("BLOCKERS\t{n} distinct unknown op(s)\tgenerators={g}");
    }
    for (e, n) in &c.refused {
        let ex: Vec<String> = c.refused_examples[e]
            .iter()
            .map(|(i, t)| format!("{}:{}", files[*i].1, tag(*t)))
            .collect();
        println!("REFUSED\t{e}\t{n}\t{}", ex.join(" "));
    }
    let print = |title: &str, keys: &[(u8, u8)]| {
        println!();
        println!("{title}");
        println!(
            "op\tknown\tcommands\tgenerators\tdistinct\tfiles\tsole-blocker\tsole-with-weather-admitted\tsingle-file\tgroups\tkinds\texamples"
        );
        for key in keys {
            let s = &c.ops[key];
            let known = if research_known(SECTIONS[key.0 as usize], key.1) {
                "yes"
            } else if weather_admitted(*key) {
                "weather-admitted"
            } else {
                "no"
            };
            let groups: Vec<String> = s.groups.iter().map(|(g, n)| format!("{g}={n}")).collect();
            let kinds: Vec<String> = s
                .kinds
                .iter()
                .map(|(k, n)| format!("{k:02x}={n}"))
                .collect();
            let ex: Vec<String> = s
                .examples
                .iter()
                .map(|(i, t)| format!("{}:{}", files[*i].1, tag(*t)))
                .collect();
            println!(
                "{}\t{known}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                op_name(*key),
                s.commands,
                s.generators,
                s.unique.len(),
                s.files.len(),
                s.sole,
                s.sole_weather,
                s.single,
                groups.join(","),
                kinds.join(","),
                ex.join(" ")
            );
        }
    };
    let is_unknown = |k: &(u8, u8)| !research_known(SECTIONS[k.0 as usize], k.1);
    let mut unknown: Vec<(u8, u8)> = c.ops.keys().copied().filter(is_unknown).collect();
    unknown.sort_by_key(|k| (std::cmp::Reverse(c.ops[k].generators), *k));
    print("UNKNOWN OPS BY GENERATORS BLOCKED", &unknown);
    unknown.sort_by_key(|k| {
        (
            std::cmp::Reverse(c.ops[k].sole),
            std::cmp::Reverse(c.ops[k].generators),
            *k,
        )
    });
    print("UNKNOWN OPS BY SOLE-BLOCKER COUNT", &unknown);
    // Ops that only ever occur together are one unit of work: rank the
    // exact unknown sets of the blocked generators.
    let mut sets: Vec<_> = c.sets.iter().collect();
    sets.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
    println!();
    println!("BLOCKING SETS (generators whose unknown ops are exactly this set)");
    for (set, n) in sets.iter().take(40) {
        let names: Vec<String> = set.iter().map(|k| op_name(*k)).collect();
        println!("{}\t{n}", names.join("+"));
    }
    // Every fully known generator as if baked on each path: what the
    // path's own gates (bake and runtime) still refuse.
    println!();
    println!("PATH GATES (fully known generators, as if baked on each path)");
    for (p, path) in BAKE_PATHS.iter().enumerate() {
        let refused: u64 = c.path_refused[p].values().map(|v| v.0).sum();
        println!(
            "PATH\t{path:?}\tadmitted={}\trefused={refused}",
            c.path_admitted[p]
        );
        for (reason, (n, ex)) in &c.path_refused[p] {
            let ex: Vec<String> = ex
                .iter()
                .map(|(i, t)| format!("{}:{}", files[*i].1, tag(*t)))
                .collect();
            println!("PATH\t{path:?}\t{reason}\t{n}\t{}", ex.join(" "));
        }
    }
    let mut all: Vec<(u8, u8)> = c.ops.keys().copied().collect();
    all.sort();
    print("EVERY OP SEEN", &all);
    // Parity with the client's handlers, joined with the census.
    let parity_of = |k: &(u8, u8)| parity(SECTIONS[k.0 as usize], k.1);
    let line = |k: &(u8, u8)| {
        let s = &c.ops[k];
        let (p, why) = parity_of(k).map_or(("refused", ""), |(p, w)| (p.name(), w));
        let groups: Vec<String> = s.groups.iter().map(|(g, n)| format!("{g}={n}")).collect();
        let kinds: Vec<String> = s
            .kinds
            .iter()
            .map(|(k, n)| format!("{k:02x}={n}"))
            .collect();
        println!(
            "{}\t{p}\t{}\t{}\t{}\t{}\t{}\t{why}",
            op_name(*k),
            s.commands,
            s.generators,
            s.files.len(),
            groups.join(","),
            kinds.join(",")
        );
    };
    println!();
    println!("PARITY (every op seen)");
    println!("op\tparity\tcommands\tgenerators\tfiles\tgroups\tkinds\treason");
    for k in &all {
        line(k);
    }
    let mut totals: BTreeMap<&str, (u64, u64)> = BTreeMap::new();
    for k in &all {
        let name = parity_of(k).map_or("refused", |(p, _)| p.name());
        let t = totals.entry(name).or_default();
        t.0 += 1;
        t.1 += c.ops[k].commands;
    }
    println!();
    for (name, (ops, commands)) in &totals {
        println!("PARITY-TOTAL\t{name}\tops={ops}\tcommands={commands}");
    }
    let mut gaps: Vec<(u8, u8)> = all
        .iter()
        .copied()
        .filter(|k| {
            parity_of(k).is_none_or(|(p, _)| {
                matches!(p, Parity::Partial | Parity::Ignored | Parity::Unchecked)
            })
        })
        .collect();
    gaps.sort_by_key(|k| (std::cmp::Reverse(c.ops[k].generators), *k));
    println!();
    println!("GAPS BY GENERATORS (partial, ignored, unchecked, refused)");
    println!("op\tparity\tcommands\tgenerators\tfiles\tgroups\tkinds\treason");
    for k in &gaps {
        line(k);
    }
    Ok(())
}
