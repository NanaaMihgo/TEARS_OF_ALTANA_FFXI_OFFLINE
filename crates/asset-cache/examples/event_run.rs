//! Headless event check (Gate E1): run one zone event from the private event
//! cache to completion with no renderer, confirming every page as soon as
//! it opens and picking the default option of every choice. Prints the
//! pages, the camera shots, the opcodes executed and the notes, and fails
//! when the event does not end within the frame limit.
//!
//! The zone argument is an event file number: a zone, or a zone's second
//! event table (`formats::event::SECOND_TABLES`; `1000` runs Aht Urhgan
//! Whitegate's second table as Whitegate's events).
//!
//! Gate E2: also prints every event motion a script starts (actor, motion
//! file, routine, whether the cache holds it and the body its clips fit),
//! emotes, area switches and clock/weather overrides. An opening runs with
//! the engine's opening parameters (`world_core::opening::params`).
//!
//! Gate F1: `trace` as a fifth argument also prints the event camera (eye,
//! target) once a second and every actor pose a script sets, so authored
//! placements can be derived from where the camera looks, and the screen
//! fade (a factor per colour) whenever it has come to rest on another colour.
//!
//! Gate N1: keyword arguments after the positional ones: `params=a,b,…`
//! (the eight event parameters, zone work 0x1002..; default: the opening's
//! or zero), `picks=n,m,…` (the option number, among all options, each
//! successive choice picks; default: the highlighted one). The end prints zone work
//! 0x1000/0x1001, which the engine reads as the outcome.
//!
//! re861: `hold=f,g,…` keeps each successive choice open for that many
//! frames (60 Hz) before it is answered (the last value repeats; default
//! 0), as a player who waits at a menu while the event's other threads run
//! (the Regal Pawprints minigames of Beaucedine Glacier [S]).
//!
//! re871: the event is served the engine's event update replies
//! (`world_core::event_updates`); `updates=none` serves none, and
//! `update=<option>:<a>,<b>,…` (repeatable) adds a reply. The end prints the
//! options the script's update requests sent.
//!
//! re907: Western Adoulin's 134 (Boom or Bust) is dealt by the engine's
//! dice game (`world_core::soa::boom_or_bust`), seeded by `seed=<n>`
//! (default 1); at its "Shoot. / Stay." menu the runner stays once its
//! total reaches `boom=<n>` (default 8) and shoots otherwise, and takes
//! "Use a trick up my sleeve." at the move menus `tricks=` names (counted
//! from 0; the trick's own menus follow `picks=`). The end prints the
//! match record.
//!
//! `event_run <events.cache> <zone> <event> [<max seconds>] [trace] [params=…] [picks=…] [hold=…] [updates=none] [update=…] [seed=…] [boom=…] [tricks=…]`
use asset_cache::events;
use engine::event::{Actor, CameraView, Player, Setup};
use formats::event::PLAYER_ACTOR;
use glam::Vec3;
use std::path::Path;

fn main() -> Result<(), String> {
    // re871: area names in the event text, as the viewer's.
    formats::event::text::set_zone_names(|z| {
        world_core::warp_network::area_name(z).map(str::to_owned)
    });
    let all: Vec<_> = std::env::args().skip(1).collect();
    let keyword = |k: &str| {
        all.iter()
            .find_map(|s| s.strip_prefix(k).and_then(|v| v.strip_prefix('=')))
            .map(|v| {
                v.split(',')
                    .filter(|x| !x.is_empty())
                    .map(|x| {
                        x.parse::<i64>()
                            .or_else(|_| i64::from_str_radix(x.trim_start_matches("0x"), 16))
                            .map_err(|_| format!("bad {k} value {x}"))
                    })
                    .collect::<Result<Vec<_>, _>>()
            })
            .transpose()
    };
    let params_arg = keyword("params")?;
    let mut picks = keyword("picks")?.unwrap_or_default().into_iter();
    let holds = keyword("hold")?.unwrap_or_default();
    let mut held = 0usize;
    let mut open_for = 0i64;
    // re871: extra event update replies (`update=<option>:<a>,<b>,…`).
    let mut extra_updates = Vec::new();
    for v in all.iter().filter_map(|s| s.strip_prefix("update=")) {
        let (option, params) = v.split_once(':').ok_or("update=<option>:<params>")?;
        let option: i32 = option.parse().map_err(|_| "update option")?;
        let p: Vec<i32> = params
            .split(',')
            .filter(|x| !x.is_empty())
            .map(|x| x.parse().map_err(|_| format!("bad update value {x}")))
            .collect::<Result<_, _>>()?;
        extra_updates.push(engine::event::EventUpdate {
            option,
            params: std::array::from_fn(|i| p.get(i).copied().unwrap_or(0)),
        });
    }
    let serve_updates = !all.iter().any(|s| s == "updates=none");
    let seed = keyword("seed")?
        .and_then(|v| v.first().copied())
        .unwrap_or(1) as u64;
    let stay_at = keyword("boom")?
        .and_then(|v| v.first().copied())
        .unwrap_or(8) as i32;
    // re907: the move menus (counted from 0) at which the runner takes "Use
    // a trick up my sleeve." (its sub-menus then follow `picks=`).
    let tricks = keyword("tricks")?.unwrap_or_default();
    let mut move_menus = 0i64;
    let a: Vec<_> = all.iter().filter(|s| !s.contains('=')).cloned().collect();
    if a.len() < 3 {
        return Err("event_run <events.cache> <zone> <event> [<max seconds>]".into());
    }
    let cache = events::read(Path::new(&a[0]))?;
    let zone: u32 = a[1].parse().map_err(|_| "zone")?;
    let event: u16 = a[2].parse().map_err(|_| "event")?;
    let limit: f32 = a
        .get(3)
        .map_or(Ok(900.), |s| s.parse())
        .map_err(|_| "seconds")?;
    let z = cache
        .zone(zone)
        .ok_or(format!("zone {zone} is not in the cache"))?;
    let home = Vec3::from_array(world_core::campaign::INITIAL_HOME);
    let actors = z
        .data
        .participants(event)
        .into_iter()
        .filter(|id| *id != PLAYER_ACTOR)
        .map(|id| {
            let name = z.names.get(&id).cloned().unwrap_or_default();
            Actor {
                id,
                // Gate F1: a town NPC the server would have standing in the
                // scene is present from the start (its script places it).
                spawned: !world_core::opening::present_cast(zone, event, &name),
                name,
                position: home,
                heading: 0.,
            }
        })
        .collect();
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
            eye: home + Vec3::new(0., 2., -6.),
            target: home,
            fov: 0.9,
            roll: 0.,
        },
        params: match &params_arg {
            Some(p) => std::array::from_fn(|i| p.get(i).copied().unwrap_or(0) as i32),
            None if world_core::opening::event_for_zone(zone) == Some(event) => {
                world_core::opening::params(world_core::jobs::Job::Warrior)
            }
            None => [0; 8],
        },
    };
    let names = z.names.clone();
    let name = |id: u32| {
        if id == PLAYER_ACTOR {
            "(player)".to_string()
        } else {
            names
                .get(&id)
                .cloned()
                .unwrap_or_else(|| format!("{id:#010x}"))
        }
    };
    let mut seen_motion = std::collections::BTreeMap::new();
    let mut last_area = None;
    let mut last_sky = None;
    let mut visible = std::collections::BTreeSet::new();
    let trace = a.get(4).is_some_and(|s| s == "trace");
    let mut poses = std::collections::BTreeMap::new();
    let (mut fade_before, mut fade_told) = ([1f32; 3], [1f32; 3]);
    let mut player = Player::start(z.data.clone(), event, setup)?;
    // A battlefield scene's cast, where the viewer puts it.
    for (actor, position, heading) in world_core::arenas::cast(zone as u16, event) {
        player.seed_unplaced_actor(actor, position, heading);
    }
    let mut updates: Vec<engine::event::EventUpdate> = if serve_updates {
        world_core::event_updates::replies(zone as u16, event)
            .map(|(option, params)| engine::event::EventUpdate { option, params })
            .collect()
    } else {
        Vec::new()
    };
    updates.splice(0..0, extra_updates);
    player.set_event_updates(&updates);
    // re870: the quizzes' update replies (WotG mission 21), as in play
    // (re871: `updates=none` serves none of either kind).
    if let Some(q) = u16::try_from(zone)
        .ok()
        .filter(|_| serve_updates)
        .and_then(|zone| world_core::wotg::quiz_replies(zone, event))
    {
        player.set_update_replies(engine::event::UpdateReplies::new(
            q.start,
            q.correct.to_vec(),
            q.last,
        ));
    }
    // A conquest guard's stock, as in play.
    if serve_updates && world_core::conquest::guard_event(zone as u16, event) {
        let params: [i32; 8] = std::array::from_fn(|i| player.zone_work(2 + i));
        player.set_update_server(engine::event::UpdateServer(Box::new(move |option| {
            world_core::conquest::event_reply(params, option)
        })));
    }
    // re907: Boom or Bust's moves, dealt by the engine's dice game.
    let dice =
        (serve_updates && world_core::soa::boom_or_bust::serves(zone as u16, event)).then(|| {
            std::sync::Arc::new(std::sync::Mutex::new(
                world_core::soa::boom_or_bust::Game::new(seed),
            ))
        });
    let dealt = std::sync::Arc::new(std::sync::Mutex::new(Vec::<[i32; 8]>::new()));
    if let Some(game) = &dice {
        let (game, dealt) = (game.clone(), dealt.clone());
        player.set_update_server(engine::event::UpdateServer(Box::new(move |option| {
            let reply = game.lock().unwrap().update(option);
            dealt.lock().unwrap().extend(reply);
            reply
        })));
    }
    // re907: `deal=a,b,…` (repeatable) serves these replies in order to
    // whatever the requests send (a probe of the event's own reading).
    let deals: Vec<[i32; 8]> = all
        .iter()
        .filter_map(|s| s.strip_prefix("deal="))
        .map(|v| {
            let p: Vec<i32> = v.split(',').filter_map(|x| x.parse().ok()).collect();
            std::array::from_fn(|i| p.get(i).copied().unwrap_or(0))
        })
        .collect();
    if !deals.is_empty() {
        let dealt = dealt.clone();
        let mut queue = deals.into_iter();
        player.set_update_server(engine::event::UpdateServer(Box::new(move |_| {
            let reply = queue.next();
            dealt.lock().unwrap().extend(reply);
            reply
        })));
    }
    let probing = all.iter().any(|s| s.starts_with("deal="));
    let mut dealt_seen = 0;
    let dt = 1. / 60.;
    let mut frames = 0u32;
    let mut last_page = String::new();
    let mut pages = 0;
    let mut camera_frames = 0u32;
    let mut updates_seen = 0;
    while !player.finished() {
        player.step(dt, &|_| None);
        frames += 1;
        let dealt_now = dealt.lock().unwrap().clone();
        for option in &player.updates_sent()[updates_seen..] {
            let computed = dealt_now
                .get(dealt_seen)
                .filter(|_| dice.is_some() || probing);
            if let Some(p) = computed {
                dealt_seen += 1;
                println!("[{:7.2}s] update {option}: dealt {p:?}", frames as f32 * dt);
                continue;
            }
            let served = updates.iter().find(|u| u.option == *option);
            println!(
                "[{:7.2}s] update {option}: {}",
                frames as f32 * dt,
                served.map_or("no reply".to_string(), |u| format!("{:?}", u.params))
            );
        }
        updates_seen = player.updates_sent().len();
        if let Some(d) = player.dialogue() {
            let page = format!("{}|{}", d.speaker.unwrap_or("-"), d.text);
            if page != last_page {
                pages += 1;
                println!(
                    "[{:7.2}s] {}: {}",
                    frames as f32 * dt,
                    d.speaker.unwrap_or("(narration)"),
                    d.text.replace('\n', " / ")
                );
                if trace {
                    // re871: the event parameters the page was formatted with.
                    let p: Vec<i32> = (2..10).map(|i| player.zone_work(i)).collect();
                    println!("           parameters {p:?}");
                }
                last_page = page;
            }
            player.confirm();
        }
        let hold = holds.get(held).or(holds.last()).copied().unwrap_or(0);
        open_for = if player.choice().is_some() {
            open_for + 1
        } else {
            0
        };
        if let Some(c) = player.choice().filter(|_| open_for > hold) {
            let options = c.options.join(" | ");
            open_for = 0;
            held += 1;
            // re907: Boom or Bust's move menu: stay on a good total.
            let dice_pick = dice
                .as_ref()
                .filter(|_| !probing)
                .filter(|_| c.options.first().is_some_and(|o| o.starts_with("Shoot")))
                .map(|g| {
                    move_menus += 1;
                    if tricks.contains(&(move_menus - 1)) && c.options.len() > 3 {
                        return 2;
                    }
                    let g = g.lock().unwrap();
                    let mine = g.throws().0;
                    let total = world_core::soa::boom_or_bust::Game::total(mine);
                    // `boom=-1`: always the highlighted "Shoot." (a
                    // certification run's default answers).
                    i64::from(stay_at >= 0 && !mine.is_empty() && (total >= stay_at || total == 0))
                });
            match dice_pick.or_else(|| picks.next()) {
                Some(n) if player.choose_number(n as usize) => {
                    println!(
                        "[{:7.2}s] choice [{options}]: picked option {n}",
                        frames as f32 * dt
                    )
                }
                Some(n) => {
                    return Err(format!("FAIL option {n} is not shown in [{options}]"));
                }
                None => {
                    println!("[{:7.2}s] choice [{options}]: default", frames as f32 * dt);
                    player.choose(true);
                }
            }
        }
        if player.camera().is_some() {
            camera_frames += 1;
        }
        let t = frames as f32 * dt;
        if trace && frames.is_multiple_of(60) {
            if let Some(c) = player.camera() {
                println!(
                    "[{t:7.2}s] camera eye {:.1?} target {:.1?} fov {:.2}",
                    c.eye.to_array(),
                    c.target.to_array(),
                    c.fov
                );
            }
        }
        let fade = player.fade();
        if trace && fade == fade_before && fade != fade_told {
            println!("[{t:7.2}s] fade {fade:.2?}");
            fade_told = fade;
        }
        fade_before = fade;
        for a in player.actors().collect::<Vec<_>>() {
            if trace {
                let pose = (
                    a.position.to_array().map(|v| (v * 10.).round() as i32),
                    a.hidden,
                );
                if poses.insert(a.id, pose) != Some(pose) {
                    println!(
                        "[{t:7.2}s] pose {} at {:.1?} heading {:.2} hidden {}",
                        name(a.id),
                        a.position.to_array(),
                        a.heading,
                        a.hidden
                    );
                }
            }
            if !a.hidden && a.alpha > 0. && a.id != PLAYER_ACTOR {
                visible.insert(a.id);
            }
            if let Some(m) = a.routine {
                if seen_motion.insert(a.id, (m.file, m.name, m.start))
                    != Some((m.file, m.name, m.start))
                {
                    let fit = cache
                        .motions
                        .get(&m.file)
                        .map_or("not cached".to_string(), |b| body_of(b, m.name));
                    println!(
                        "[{t:7.2}s] motion {} {} {} file {}{}: {fit}",
                        name(a.id),
                        format_args!("{:#010x}", a.id),
                        String::from_utf8_lossy(&m.name),
                        m.file,
                        if m.race { " (race bank)" } else { "" },
                    );
                }
            }
            if let Some(e) = a.emote {
                if seen_motion.insert(a.id, (0, [e.id, e.param, 0, 0], e.start))
                    != Some((0, [e.id, e.param, 0, 0], e.start))
                {
                    println!(
                        "[{t:7.2}s] emote {} id {} param {}",
                        name(a.id),
                        e.id,
                        e.param
                    );
                }
            }
        }
        if player.area() != last_area {
            last_area = player.area();
            println!("[{t:7.2}s] area switch: {last_area:?}");
        }
        if player.sky() != last_sky {
            last_sky = player.sky();
            println!("[{t:7.2}s] clock/weather override: {last_sky:?}");
        }
        if frames as f32 * dt > limit {
            for thread in player.threads() {
                eprintln!("live thread: {thread:?}");
            }
            for note in player.notes() {
                eprintln!("note: {note:?}");
            }
            return Err(format!(
                "FAIL event {zone}/{event}: not finished after {limit} s ({pages} pages)"
            ));
        }
    }
    if let Some(g) = &dice {
        let [w, l, t] = g.lock().unwrap().record();
        println!("boom or bust record: {w} won, {l} lost, {t} tied");
    }
    println!(
        "shown actors: {}",
        visible
            .iter()
            .map(|id| format!("{}({:03x})", name(*id), id & 0xFFF))
            .collect::<Vec<_>>()
            .join(", ")
    );
    println!("opcodes executed (op/sub: count):");
    for ((op, sub), n) in player.opcodes() {
        match sub {
            Some(s) => print!(" {op:02x}/{s:02x}:{n}"),
            None => print!(" {op:02x}:{n}"),
        }
    }
    println!();
    for v in player.action_visual_starts() {
        println!(
            "action visual: kind {} id {} (file {}) {:#010x} -> {:#010x}",
            v.kind, v.id, v.file, v.source, v.target
        );
    }
    println!("notes:");
    for n in player.notes() {
        match n {
            engine::event::Note::Ignored(op, sub) => println!("  ignored {op:02x} {sub:?}"),
            engine::event::Note::Undecodable(op, sub) => println!("  undecodable {op:02x} {sub:?}"),
            engine::event::Note::MissingActor(id) => println!("  missing actor {id:#010x}"),
            other => println!("  {other:?}"),
        }
    }
    println!(
        "outcome: zone work 0x1000 = {}, 0x1001 = {}",
        player.zone_work(0),
        player.zone_work(1)
    );
    if !player.updates_sent().is_empty() {
        println!("updates sent: {:?}", player.updates_sent());
    }
    println!(
        "PASS event {zone}/{event}: ended after {:.1} s ({frames} frames), {pages} pages, {} instructions, event camera on {:.0}% of frames, {} actors",
        frames as f32 * dt,
        player.executed,
        camera_frames as f32 * 100. / frames.max(1) as f32,
        player.actors().count()
    );
    Ok(())
}

/// The body whose skeleton a motion file's routine clips fit, from the
/// deepest bone index they track (the owned emote files' counts per body).
fn body_of(bytes: &[u8], name: [u8; 4]) -> String {
    for (bones, body) in [
        (83, "Tarutaru"),
        (94, "Hume male"),
        (97, "Hume female"),
        (99, "Elvaan"),
        (107, "Galka"),
        (108, "Mithra"),
    ] {
        if asset_cache::original_emote::EventRoutine::resolve(bytes, name, bones).is_ok() {
            return format!("fits {body}");
        }
    }
    let deepest = formats::motion::collect(bytes).ok().and_then(|clips| {
        clips
            .iter()
            .flat_map(|c| c.bones.iter().map(|b| b.bone_index as usize + 1))
            .max()
    });
    if let Some(bones) = deepest {
        if asset_cache::original_emote::EventRoutine::resolve_creature(bytes, name, bones).is_ok() {
            return format!("compatible single/multi-part non-PC rig ({bones} bones)");
        }
    }
    match asset_cache::original_emote::EventRoutine::resolve(bytes, name, 200) {
        Err(e) if e.contains("fit") => {
            let deepest = formats::motion::collect(bytes)
                .map(|c| {
                    c.iter()
                        .flat_map(|m| m.bones.iter().map(|b| b.bone_index))
                        .max()
                        .unwrap_or(0)
                })
                .unwrap_or(0);
            format!("non-PC skeleton (deepest track {deepest})")
        }
        Err(e) => e,
        Ok(_) => "fits a large skeleton".into(),
    }
}
