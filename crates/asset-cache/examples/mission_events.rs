//! Gate N1: headless run of every owned event the Bastok/Windurst
//! owned-event missions play (`world_core::nation_events`): each step's
//! talks and reminders and the guards' "one mission at a time" events, with
//! the parameters the engine sends, every page confirmed at once and every
//! choice answered with its first shown option (the accepting answer). An
//! advancing talk passes when the event ends and its outcome (zone work
//! 0x1001) is one the step accepts; a reminder when the event ends.
//!
//! `mission_events <events.cache> [<max seconds>]`
use asset_cache::events;
use engine::event::{Actor, CameraView, Player, Setup};
use formats::event::PLAYER_ACTOR;
use glam::Vec3;
use std::path::Path;
use world_core::nation_events::{self as ne, Talk, Trigger};

fn run(cache: &events::Events, t: &Talk, params: [i32; 8], limit: f32) -> Result<String, String> {
    let zone = u32::from(t.npc.zone);
    let z = cache
        .zone(zone)
        .ok_or(format!("zone {zone} is not in the cache"))?;
    if !z.data.script.blocks.iter().any(|b| b.joins(t.event)) {
        return Err(format!("{zone}/{}: no block joins the event", t.event));
    }
    let home = Vec3::ZERO;
    let actors = z
        .data
        .participants(t.event)
        .into_iter()
        .filter(|id| *id != PLAYER_ACTOR)
        .map(|id| Actor {
            id,
            name: z.names.get(&id).cloned().unwrap_or_default(),
            position: home,
            heading: 0.,
            // The talked-to NPC stands in the area; others are spawned.
            spawned: id != t.npc.id,
        })
        .collect();
    let named = z.names.get(&t.npc.id).map(String::as_str);
    if named != Some(t.npc.name) {
        return Err(format!(
            "{zone}/{}: entity {:#010x} is {named:?}, not {}",
            t.event, t.npc.id, t.npc.name
        ));
    }
    let setup = Setup {
        player: Actor {
            id: PLAYER_ACTOR,
            name: "Traveler".into(),
            position: home,
            heading: 0.,
            spawned: false,
        },
        female: false,
        actors,
        camera: CameraView {
            eye: Vec3::new(0., 2., -6.),
            target: home,
            fov: 0.9,
            roll: 0.,
        },
        params,
    };
    let mut player = Player::start(z.data.clone(), t.event, setup)?;
    let dt = 1. / 60.;
    let (mut frames, mut pages, mut last, mut speakers) = (0u32, 0, String::new(), Vec::new());
    let mut asked: Vec<String> = Vec::new();
    while !player.finished() {
        player.step(dt, &|_| None);
        frames += 1;
        if let Some(d) = player.dialogue() {
            let page = format!("{}|{}", d.speaker.unwrap_or("-"), d.text);
            if page != last {
                pages += 1;
                if let Some(s) = d.speaker {
                    if !speakers.iter().any(|x: &String| x == s) {
                        speakers.push(s.to_string());
                    }
                }
                last = page;
            }
            player.confirm();
        }
        // Gate N6: the first shown option not already picked in this event
        // (a question menu that re-asks with a growing list, e.g. 153/13,
        // walks its questions to the end); else the first shown option.
        if let Some((selected, target)) = player.choice().map(|c| {
            let t = c
                .options
                .iter()
                .position(|o| !asked.contains(o))
                .unwrap_or(0);
            if let Some(o) = c.options.get(t) {
                asked.push(o.clone());
            }
            (c.selected, t)
        }) {
            player.choice_move(target as i32 - selected as i32);
            player.choose(true);
        }
        if frames as f32 * dt > limit {
            return Err(format!("{zone}/{}: not finished after {limit} s", t.event));
        }
    }
    Ok(format!(
        "{zone}/{} ({}) {:.1} s, {pages} pages, speakers [{}], 0x1001 = {}",
        t.event,
        t.npc.name,
        frames as f32 * dt,
        speakers.join(", "),
        player.zone_work(1)
    ))
    .map(|s| format!("{s}|{}", player.zone_work(1)))
}

fn main() -> Result<(), String> {
    let a: Vec<_> = std::env::args().skip(1).collect();
    let cache = events::read(Path::new(a.first().ok_or("mission_events <events.cache>")?))?;
    let limit: f32 = a
        .get(1)
        .map_or(Ok(600.), |s| s.parse())
        .map_err(|_| "seconds")?;
    let (mut ok, mut failed) = (0, 0);
    let mut seen = std::collections::BTreeSet::new();
    for line in &ne::LINES {
        let fork = line.fork().map_or(&[][..], |f| f.steps);
        for (i, step) in (line.steps.iter().enumerate()).chain(
            fork.iter()
                .enumerate()
                .map(|(i, s)| (ne::FORK_STAGE + i, s)),
        ) {
            let mut cues: Vec<(Talk, bool)> = Vec::new();
            if let Trigger::Talk(talks) = step.trigger {
                cues.extend(talks.iter().map(|t| (*t, true)));
            }
            cues.extend(step.reminders.iter().map(|t| (*t, false)));
            for (t, advances) in cues {
                // Gate N2: a talk may carry its own parameters.
                let params = t
                    .params
                    .unwrap_or(if advances { step.params } else { [0; 8] });
                if !seen.insert((t.npc.id, t.event, params)) {
                    continue;
                }
                let label = format!(
                    "{} rank {} step {i} ({} {}) {}{}",
                    line.nation.label(),
                    line.rank,
                    step.mission,
                    step.title,
                    if advances { "talk" } else { "reminder" },
                    // Gate N3: a staged line's events are run too.
                    if ne::served(line) { "" } else { " [staged]" }
                );
                match run(&cache, &t, params, limit) {
                    Ok(s) => {
                        let (s, work) = s.rsplit_once('|').unwrap();
                        let work: i32 = work.parse().unwrap();
                        if advances && !step.outcome.accepts(work) {
                            failed += 1;
                            println!("FAIL {label}: {s} (outcome {:?} refuses it)", step.outcome);
                        } else {
                            ok += 1;
                            println!("PASS {label}: {s}");
                        }
                    }
                    Err(e) => {
                        failed += 1;
                        println!("FAIL {label}: {e}");
                    }
                }
            }
        }
    }
    // The guards' "one mission at a time" events.
    // Gate N2: all four Windurst gatehouses.
    for t in (234..=241).flat_map(ne::area_npcs) {
        for (nation, event) in [
            (world_core::other_nations::Nation::Bastok, 1002),
            (world_core::other_nations::Nation::Windurst, 112),
            (world_core::other_nations::Nation::Windurst, 109),
            (world_core::other_nations::Nation::Windurst, 91),
            (world_core::other_nations::Nation::Windurst, 76),
        ] {
            // A stage whose next step names no talk or reminder for the
            // guards (Bastok: Makarim; Windurst: the 1-1 report), so they
            // answer "busy".
            let stage = match nation {
                world_core::other_nations::Nation::Bastok => 0,
                world_core::other_nations::Nation::Windurst => 2,
            };
            let Some(c) = ne::talk_cue(nation, 1, true, stage, t.id).filter(|c| c.event == event)
            else {
                continue;
            };
            let talk = Talk {
                npc: t,
                event: c.event,
                params: None,
            };
            if !seen.insert((t.id, c.event, [0; 8])) {
                continue;
            }
            match run(&cache, &talk, [0; 8], limit) {
                Ok(s) => {
                    ok += 1;
                    println!(
                        "PASS {} busy: {}",
                        nation.label(),
                        s.rsplit_once('|').unwrap().0
                    );
                }
                Err(e) => {
                    failed += 1;
                    println!("FAIL {} busy: {e}", nation.label());
                }
            }
        }
    }
    println!(
        "{} mission events: {ok} PASS, {failed} FAIL",
        if failed == 0 { "PASS" } else { "FAIL" }
    );
    if failed > 0 {
        return Err(format!("{failed} mission events failed"));
    }
    Ok(())
}
