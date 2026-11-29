//! re757, re769: what the towns' residents show when talked to, checked
//! against a package's events cache (read only) and, with FFXI_DATA_DIR, the
//! owned install.
//!
//! For each catalog area of a zone with residents it builds the area as the
//! viewer does (`Authority::new_area`) and checks every playable choice of
//! every placed resident (`State::town_residents`) with a `lsb_talk` script:
//! - `event-cached`: the cache holds the zone and a block joins the event
//!   (`own-block` when the resident's own block joins it);
//! - `event-owned`: the cache lacks it, the owned zone script has it (a
//!   rebake would add it);
//! - `event-missing`: no owned block joins it;
//! - `text-ok`: the owned message of that number is LandSandBoat's quoted
//!   retail line; `text-moved n`: the quoted line is owned message `n` (a
//!   `talk-lines.tsv` row); `text-other`: neither;
//! - `text-uncached`: the cache lacks the zone.
//!
//! A resident **talks** when what it shows a new character (San d'Oria,
//! rank 1, warrior 1, no gil, 08:00; both turns of an alternating resident)
//! resolves (`event-cached` with its own block, or `text-ok`). `before`
//! (optional: an re757 `npc-talk.tsv`) counts the residents that talked
//! with that table, checked the same way.
//!
//! Lines: `R` per resident (zone, id, name, before, after, what it shows
//! first, choices resolved/all, re783: where each talk's choice comes from,
//! `default`, `quest` (a container action) or `script`), `C` per choice,
//! `S` per silent resident, then `==` totals per zone.
//!
//! `resident_talk <package dir> <catalog file name> <events.cache> [before]`
use formats::event::{script, text};
use std::collections::BTreeMap;
use std::path::Path;
use world_core::lsb_talk::{Choice, Facts, Talk};

fn letters(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_ascii_alphabetic())
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

/// The retail line's leading words before any placeholder, and whether a
/// placeholder cut it.
fn quoted_key(retail: &str) -> (String, bool) {
    let at = retail.find(['<', '%', '[', '#']);
    let cut = at.map_or(retail, |i| &retail[..i]);
    let mut k = letters(cut);
    let long = k.len() > 40;
    k.truncate(40);
    (k, at.is_some() || long)
}

fn message(messages: &text::MessageFile, n: u32) -> Option<String> {
    let raw = messages.get(n as usize)?;
    let tokens = text::tokens(raw).ok()?;
    let f = text::format(&tokens, &text::Context::default());
    Some(
        f.pages
            .iter()
            .map(|(p, _)| p.replace('\n', " "))
            .collect::<Vec<_>>()
            .join(" / "),
    )
}

fn matches(owned: &str, (key, cut): &(String, bool)) -> bool {
    let owned = letters(owned);
    // A whole quoted line must be the whole message; a cut one its start.
    key.len() >= 5
        && if *cut {
            owned.starts_with(key.as_str())
        } else {
            owned == *key
        }
}

fn owned_script(zone: u32) -> Option<script::ScriptFile> {
    let root = std::path::PathBuf::from(std::env::var_os("FFXI_DATA_DIR")?);
    let cache = asset_cache::events::bake(&root, &[zone]).ok()?;
    script::ScriptFile::parse(&cache.zones.first()?.script).ok()
}

struct Checker<'a> {
    events: &'a asset_cache::events::Events,
    owned: BTreeMap<u32, Option<script::ScriptFile>>,
}

impl Checker<'_> {
    /// (status, note) of one choice of resident `id` in `zone`.
    fn check(&mut self, zone: u16, id: u32, c: &Choice) -> (&'static str, String) {
        let cached = self.events.zone(u32::from(zone));
        match &c.talk {
            Talk::Event { event, .. } => {
                let event = *event;
                if let Some(z) = cached.filter(|z| z.data.script.joining(event).next().is_some()) {
                    let own = z.data.joining(event).contains(&id);
                    (
                        if own {
                            "event-cached"
                        } else {
                            "event-other-block"
                        },
                        format!(
                            "joins {:?}",
                            z.data
                                .joining(event)
                                .iter()
                                .map(|a| format!("{a:#x}"))
                                .collect::<Vec<_>>()
                        ),
                    )
                } else {
                    let owned = self
                        .owned
                        .entry(u32::from(zone))
                        .or_insert_with(|| owned_script(u32::from(zone)));
                    match owned {
                        Some(s) if s.joining(event).next().is_some() => {
                            ("event-owned", String::new())
                        }
                        Some(_) => ("event-missing", String::new()),
                        None => ("event-unchecked", String::new()),
                    }
                }
            }
            Talk::Text { message: n } => match cached {
                None => ("text-uncached", String::new()),
                Some(z) => {
                    // LandSandBoat's number is the quoted line's plus the
                    // choice's offset; the quoted line is checked and the
                    // offset kept.
                    let key = quoted_key(c.retail);
                    let base = n - c.offset;
                    let quoted = message(&z.data.messages, base).unwrap_or_default();
                    let owned = message(&z.data.messages, *n).unwrap_or_default();
                    if matches(&quoted, &key) {
                        ("text-ok", owned)
                    } else {
                        let found = (1..200u32)
                            .flat_map(|d| [base.checked_sub(d), Some(base + d)])
                            .flatten()
                            .find(|k| {
                                message(&z.data.messages, *k).is_some_and(|m| matches(&m, &key))
                            });
                        match found {
                            Some(k) => (
                                "text-moved",
                                format!(
                                    "{}\t{}\t{}",
                                    k + c.offset,
                                    message(&z.data.messages, k + c.offset).unwrap_or_default(),
                                    c.retail
                                ),
                            ),
                            None => ("text-other", format!("{owned}\t| {}", c.retail)),
                        }
                    }
                }
            },
        }
    }
}

/// re783: which part of the script a choice is.
fn source(script: &world_core::lsb_talk::Script, c: &Choice) -> &'static str {
    if script.default.as_ref().is_some_and(|d| std::ptr::eq(d, c)) {
        "default"
    } else if script.quest.iter().any(|q| std::ptr::eq(&q.choice, c)) {
        "quest"
    } else {
        "script"
    }
}

fn resolves(status: &str) -> bool {
    status == "event-cached" || status == "text-ok"
}

/// The re757 table's talk of each LandSandBoat id: (kind, number, offset,
/// retail line), numbers mapped through `talk-lines.tsv` as re757 did.
fn before_table(path: &Path) -> BTreeMap<u32, Choice> {
    let lines: Vec<(u32, u32)> = world_core::lsb_talk::LINES
        .lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty())
        .filter_map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            Some((
                f[0].parse::<u32>().ok()? << 16 | f[1].parse::<u32>().ok()?,
                f[2].parse().ok()?,
            ))
        })
        .collect();
    let text: &'static str = Box::leak(std::fs::read_to_string(path).unwrap().into_boxed_str());
    let mut out = BTreeMap::new();
    for l in text
        .lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty())
    {
        let f: Vec<&'static str> = l.split('\t').collect();
        let id = u32::from_str_radix(f[0], 16).unwrap();
        let zone: u32 = f[1].parse().unwrap();
        let n: u32 = f[4].parse().unwrap();
        let talk = if f[3] == "event" {
            Talk::Event {
                event: n as u16,
                params: Vec::new(),
            }
        } else {
            Talk::Text {
                message: lines
                    .iter()
                    .find(|(k, _)| *k == (zone << 16 | n))
                    .map_or(n, |(_, o)| *o),
            }
        };
        let offset = f[5].split_once('+').map_or(0, |(_, k)| k.parse().unwrap());
        out.insert(
            id,
            Choice {
                talk,
                retail: f[7],
                offset,
            },
        );
    }
    out
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let dir = Path::new(&args[0]);
    let catalog = std::fs::read_to_string(dir.join(&args[1])).unwrap();
    let events = asset_cache::events::read(Path::new(&args[2])).unwrap();
    let before = args.get(3).map(|p| before_table(Path::new(p)));
    let mut checker = Checker {
        events: &events,
        owned: BTreeMap::new(),
    };
    let mut seen = std::collections::HashSet::new();
    let mut totals = BTreeMap::<String, usize>::new();
    for line in catalog.lines().skip(1) {
        let f: Vec<&str> = line.split('\t').collect();
        let [name, bin, area_file, ..] = f[..] else {
            continue;
        };
        if bin == "-" {
            continue;
        }
        let area = asset_cache::area::read(&dir.join(area_file)).unwrap();
        let zone = area.binding().area_ordinal;
        if world_core::lsb_npcs::area_npcs(zone).next().is_none() || !seen.insert(zone) {
            continue;
        }
        let bundle = asset_cache::bundle::ExplorationBundle::read(&dir.join(bin)).unwrap();
        let mesh = &bundle.terrain;
        let collision = world_core::collision::CollisionWorld::new(
            mesh.indices
                .as_chunks::<3>()
                .0
                .iter()
                .map(|t| t.map(|i| mesh.vertices[i as usize].position)),
        );
        let b = mesh.bounds().unwrap().center();
        let scene = area.binding().scene;
        let authority = world_core::authority::Authority::new_area(
            collision,
            glam::Vec2::new(b[0], b[2]),
            scene,
            std::sync::Arc::new(area),
        )
        .unwrap();
        let state = authority.state();
        let mut counts = BTreeMap::<&str, usize>::new();
        for &id in &state.town_residents {
            let npc = state.npcs.iter().find(|n| n.id == id).unwrap();
            *counts.entry("residents").or_default() += 1;
            let lsb = world_core::lsb_npcs::row(id).map_or(0, |r| r.lsb_id);
            let was = before.as_ref().map(|t| {
                t.get(&lsb)
                    .is_some_and(|c| resolves(checker.check(zone, id, c).0))
            });
            if was == Some(true) {
                *counts.entry("talk-before").or_default() += 1;
            }
            let Some(script) = world_core::lsb_talk::talk(id) else {
                println!("S\t{name}\t{zone}\t{id:#010x}\t{lsb:08x}\t{}", npc.name);
                continue;
            };
            let facts = Facts {
                ranks: [1; 3],
                sandoria_mission: u16::MAX,
                job: 1,
                level: 1,
                minutes: 480,
                npc: id,
                roll: 1,
                ..Facts::default()
            };
            let mut shown = Vec::new();
            for turn in [false, true] {
                if let Some(c) = world_core::lsb_talk::choose(script, &facts, turn) {
                    shown.push(c);
                }
            }
            let talks = shown.iter().any(|c| resolves(checker.check(zone, id, c).0));
            let sources = shown
                .iter()
                .map(|c| {
                    format!(
                        "{}:{}",
                        source(script, c),
                        resolves(checker.check(zone, id, c).0)
                    )
                })
                .collect::<Vec<_>>()
                .join(",");
            let mut ok = 0;
            let mut all = 0;
            for c in script.choices() {
                let (status, note) = checker.check(zone, id, c);
                all += 1;
                ok += usize::from(resolves(status));
                *counts.entry(status).or_default() += 1;
                println!(
                    "C\t{name}\t{zone}\t{id:#010x}\t{}\t{status}\t{:?}\t{note}",
                    npc.name, c.talk
                );
            }
            if talks {
                *counts.entry("talk-after").or_default() += 1;
            }
            if script.rules.is_empty() {
                *counts.entry("default-only").or_default() += 1;
            } else if script.default.is_none() {
                *counts.entry("script-only").or_default() += 1;
            } else {
                *counts.entry("alternating").or_default() += 1;
            }
            println!(
                "R\t{name}\t{zone}\t{id:#010x}\t{}\t{}\t{talks}\t{:?}\t{ok}/{all}\t{sources}",
                npc.name,
                was.map_or("-".into(), |w| w.to_string()),
                shown.first().map(|c| &c.talk)
            );
        }
        for (k, v) in &counts {
            *totals.entry((*k).to_owned()).or_default() += v;
        }
        println!(
            "== {name} zone {zone} cache {} {counts:?}",
            events.zone(u32::from(zone)).is_some()
        );
    }
    println!("== totals {totals:?}");
}
