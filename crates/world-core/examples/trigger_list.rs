//! Prints every trigger the game's missions, quests and residents use, one
//! tab-separated row each, for `scripts/compare-triggers.py`:
//!
//! `cargo run -p world-core --example trigger_list`
//!
//! Columns: kind (`step`, `reminder`, `scene`, `talk`), line (`bastok`,
//! `quest:1:28`, ...), place in the line, zone, who, event (`-`: none), what
//! carries it out, items asked for, items and key items given.
//! Identifiers and event numbers only; it reads no install.
use world_core::{nation_events as ne, quest_log as ql, story_beats as sb};

struct Row<'a> {
    kind: &'a str,
    line: String,
    at: String,
    zone: u16,
    who: &'a str,
    event: Option<u16>,
    how: String,
    takes: String,
    gives: String,
}

fn list(items: impl IntoIterator<Item = String>) -> String {
    let all: Vec<String> = items.into_iter().collect();
    if all.is_empty() {
        "-".into()
    } else {
        all.join(",")
    }
}

fn items(pairs: &[(u16, u16)]) -> impl Iterator<Item = String> + '_ {
    pairs.iter().map(|(item, n)| format!("{item}x{n}"))
}

fn put(r: Row) {
    let event = r.event.map_or("-".into(), |e| e.to_string());
    println!(
        "{}\t{}\t{}\t{}\t{}\t{event}\t{}\t{}\t{}",
        r.kind,
        r.line,
        r.at,
        r.zone,
        if r.who.is_empty() { "-" } else { r.who },
        r.how,
        r.takes,
        r.gives
    );
}

fn nations() {
    for line in &ne::LINES {
        for (i, step) in line.all_steps() {
            let base = |kind, zone, who, event, how: &str| Row {
                kind,
                line: line.nation.label().to_lowercase(),
                at: format!("{}#{i}", step.mission),
                zone,
                who,
                event,
                how: how.into(),
                takes: "-".into(),
                gives: "-".into(),
            };
            match step.trigger {
                ne::Trigger::Talk(t) => t.iter().for_each(|t| {
                    put(base("step", t.npc.zone, t.npc.name, Some(t.event), "talk"));
                }),
                ne::Trigger::Scene(t) => t.iter().for_each(|t| {
                    put(base("step", t.npc.zone, "-", Some(t.event), "arrive"));
                }),
                ne::Trigger::Arrive(zone) => put(base("step", zone, "-", None, "arrive")),
                ne::Trigger::Examine(marks) => marks
                    .iter()
                    .for_each(|m| put(base("step", m.zone, m.name, None, "examine"))),
                ne::Trigger::Geyser(zone) => put(base("step", zone, "-", None, "geyser")),
                ne::Trigger::Defeat { zone, name } => put(base("step", zone, name, None, "defeat")),
                ne::Trigger::Collect { zones, name, items } => zones.iter().for_each(|zone| {
                    let mut r = base("step", *zone, name, None, "collect");
                    r.takes = list(items.iter().map(|i| format!("{i}x1")));
                    put(r);
                }),
                ne::Trigger::Fight { entrance, .. } | ne::Trigger::Battlefield { entrance, .. } => {
                    put(base(
                        "step",
                        entrance.zone,
                        entrance.name,
                        None,
                        "battlefield",
                    ));
                }
            }
            for t in step.reminders {
                put(base(
                    "reminder",
                    t.npc.zone,
                    t.npc.name,
                    Some(t.event),
                    "talk",
                ));
            }
        }
    }
    for (nation, talks) in ne::BUSY {
        for t in talks {
            put(Row {
                kind: "reminder",
                line: nation.label().to_lowercase(),
                at: "-".into(),
                zone: t.npc.zone,
                who: t.npc.name,
                event: Some(t.event),
                how: "talk".into(),
                takes: "-".into(),
                gives: "-".into(),
            });
        }
    }
}

fn beats() {
    for b in sb::beats() {
        let how = match b.kind {
            sb::Kind::Talk => "talk".into(),
            sb::Kind::Arrive => "arrive".into(),
            sb::Kind::Walk(r) => format!("walk:{r}"),
            sb::Kind::Fight(f) => format!("battlefield:{f}"),
        };
        let keys = |keys: &[world_core::key_items::KeyItem]| {
            keys.iter().map(|k| format!("{k:?}")).collect::<Vec<_>>()
        };
        put(Row {
            kind: if b.extra { "reminder" } else { "step" },
            line: format!("{:?}", b.line).to_lowercase(),
            at: format!("{}#{}", b.step, b.bit),
            zone: b.zone,
            who: b.name,
            event: b.event,
            how,
            takes: list(
                b.item
                    .iter()
                    .map(|i| format!("{i}x1"))
                    .chain(keys(&b.takes)),
            ),
            gives: list(
                b.gift
                    .iter()
                    .map(|i| format!("{i}x1"))
                    .chain(keys(&b.gives)),
            ),
        });
    }
}

fn quests() {
    for q in ql::table() {
        for (at, (zone, who, event)) in [("begin", &q.begin), ("end", &q.end)] {
            let end = at == "end";
            put(Row {
                kind: "step",
                line: format!("quest:{}:{}", q.log, q.id),
                at: at.into(),
                zone: *zone,
                who,
                event: Some(*event),
                how: "talk".into(),
                takes: list(items(&q.trade).filter(|_| end)),
                gives: list(
                    q.item
                        .iter()
                        .filter(|_| end)
                        .map(|i| format!("{i}x1"))
                        .chain(q.key_item.iter().filter(|_| end).map(|k| format!("key{k}"))),
                ),
            });
        }
    }
    for c in ql::chains() {
        for (i, s) in c.steps.iter().enumerate() {
            let last = i + 1 == c.steps.len();
            let how = if s.arrive {
                "arrive"
            } else if s.kills > 0 || s.fell || s.monster.is_some() {
                "defeat"
            } else {
                "talk"
            };
            let row = |zone, who, event| Row {
                kind: "step",
                line: format!("quest:{}:{}", c.log, c.id),
                at: i.to_string(),
                zone,
                who,
                event,
                how: how.into(),
                takes: list(items(&s.trade)),
                gives: list(
                    items(&s.gifts)
                        .chain(c.item.iter().filter(|_| last).map(|i| format!("{i}x1")))
                        .chain(
                            c.key_item
                                .iter()
                                .filter(|_| last)
                                .map(|k| format!("key{k}")),
                        ),
                ),
            };
            put(row(s.zone, &s.target, s.event));
            for (zone, event) in &s.rainbow {
                put(row(*zone, "-", Some(*event)));
            }
            for v in &s.visits {
                put(row(v.zone, &v.name, v.event));
            }
            for e in &s.either {
                let mut r = row(s.zone, &s.target, e.event);
                r.takes = list(items(&e.trade));
                put(r);
            }
            if let Some(a) = &s.amass {
                put(row(s.zone, &s.target, Some(a.event)));
            }
            if let Some(m) = s.myth {
                for event in m.short.into_iter().chain([m.waiting]) {
                    put(row(s.zone, &s.target, Some(event)));
                }
            }
        }
    }
}

fn scenes() {
    for (line, scenes) in [
        ("sandoria", world_core::sandoria_events::scenes()),
        ("zilart", world_core::zilart_events::scenes()),
        ("promathia", world_core::promathia_events::scenes()),
        ("ahturhgan", world_core::aht_urhgan_events::scenes()),
        ("wotg", world_core::wotg::scenes()),
        ("crystal_war", world_core::crystal_war::scenes()),
        ("acp", world_core::acp::scenes()),
        ("amk", world_core::amk::scenes()),
        ("asa", world_core::asa::scenes()),
        ("soa", world_core::soa::scenes()),
        ("rov", world_core::rov::scenes()),
        ("abyssea", world_core::abyssea::scenes()),
        ("shadowreign", world_core::shadowreign::scenes()),
    ] {
        for (zone, event, _) in scenes {
            put(Row {
                kind: "scene",
                line: line.into(),
                at: "-".into(),
                zone,
                who: "-",
                event: Some(event),
                how: "-".into(),
                takes: "-".into(),
                gives: "-".into(),
            });
        }
    }
}

/// Windurst 1-1 and 1-2, played inside the Horutoto Ruins.
fn experiments() {
    use world_core::{windurst_charge as charge, windurst_experiment as experiment};
    let actors = (0..u32::from(experiment::GIZMOS))
        .map(|n| experiment::ANCIENT_BASE + n)
        .chain([experiment::GATE])
        .chain((0..6).map(|n| charge::GIZMO_BASE + n))
        .chain([charge::GATE, charge::PORE_OHRE]);
    for actor in actors {
        for second in [false, true] {
            for cue in [experiment::cue(actor, second), charge::cue(actor, second)]
                .into_iter()
                .flatten()
            {
                put(Row {
                    kind: "scene",
                    line: "windurst".into(),
                    at: format!("1-{}", cue.rank),
                    zone: cue.zone,
                    who: "-",
                    event: Some(cue.event),
                    how: "talk".into(),
                    takes: "-".into(),
                    gives: "-".into(),
                });
            }
        }
    }
}

fn talks() {
    use world_core::lsb_talk::Talk;
    for s in world_core::lsb_talk::scripts() {
        for c in s.choices() {
            if let Talk::Event { event, .. } = c.talk {
                put(Row {
                    kind: "talk",
                    line: "resident".into(),
                    at: "-".into(),
                    zone: s.zone,
                    who: s.script,
                    event: Some(event),
                    how: "talk".into(),
                    takes: "-".into(),
                    gives: "-".into(),
                });
            }
        }
    }
}

fn main() {
    nations();
    beats();
    quests();
    scenes();
    experiments();
    talks();
}
