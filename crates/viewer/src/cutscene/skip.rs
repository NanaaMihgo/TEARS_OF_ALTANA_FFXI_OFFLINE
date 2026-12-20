//! Player cutscene skip (re695, engine-authored policy).
//!
//! Skipping never ends an event early. The event's script runs to its end
//! headless: the same fixed-step event manager passes the certification
//! harness runs, each serviced by the strict named host as usual, with no
//! posing, drawing, door audio or message window. Each open message page is
//! confirmed as soon as it opens. So every flag, zone work value, item,
//! mission outcome, end placement and save effect is the one a watched run
//! reaches: the VM *completes* (`Player::completed`), it is not aborted.
//!
//! A choice is never skipped. When the script asks one, the skip stops there
//! and the choice is shown for the player to answer; the player may skip
//! again afterwards.
//!
//! A skip runs in batches of passes, one batch per drawn frame, bounded by a
//! pass count and a wall-clock budget so the window keeps presenting (a black
//! screen saying the cutscene is being skipped). A batch also stops when the
//! event switches area, so the host can load that area's ground before the
//! next pass, exactly as it does while watching.
use engine::event::Player;

/// Passes one drawn frame may run while skipping (event time: 20 s).
pub(crate) const PASSES_PER_FRAME: usize = 1200;
/// Wall-clock budget of one skip batch.
pub(crate) const FRAME_BUDGET: std::time::Duration = std::time::Duration::from_millis(12);

/// The player-facing skip state of one running cutscene.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Skip {
    /// Watching.
    #[default]
    Off,
    /// "Skip cutscene?" is asked; the event waits. `yes` is highlighted.
    Prompt { yes: bool },
    /// Fast-forwarding headless to the end or the next choice.
    Running,
}

/// Why a skip batch stopped between two passes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Hold {
    /// Keep running passes.
    Continue,
    /// The event ended.
    Finished,
    /// A choice is open: the skip ends and the player answers it.
    Choice,
    /// The event switched area since the batch began: the host loads that
    /// area's ground before the next pass.
    AreaChanged,
}

/// Between two skipped passes: confirm an open message page, and say whether
/// the batch must stop. `area` is the switched area when the batch began.
pub(crate) fn between_passes(player: &mut Player, area: Option<u16>) -> Hold {
    if player.finished() {
        return Hold::Finished;
    }
    if player.choice().is_some() {
        return Hold::Choice;
    }
    if player.dialogue().is_some() {
        player.confirm();
    }
    if player.area() != area {
        return Hold::AreaChanged;
    }
    Hold::Continue
}

/// The prompt's text and options.
pub(crate) const PROMPT: &str = "Skip this cutscene?";
pub(crate) const OPTIONS: [&str; 2] = ["Yes", "No"];
/// The line shown while a skip runs.
pub(crate) const RUNNING: &str = "Skipping the cutscene...";

#[cfg(test)]
mod tests {
    //! Watched and skipped runs of owned events reach the same end. These
    //! need the owned files (`FFXI_DATA_DIR`); without them they return.
    use super::*;
    use engine::event::{Actor, CameraView, Setup};
    use formats::event::PLAYER_ACTOR;
    use glam::{Vec2, Vec3};
    use std::sync::Arc;
    use world_core::collision::CollisionWorld;

    fn floor() -> CollisionWorld {
        CollisionWorld::new([
            [[-400., 0., -400.], [400., 0., 400.], [400., 0., -400.]],
            [[-400., 0., -400.], [-400., 0., 400.], [400., 0., 400.]],
        ])
    }

    fn owned_events(zones: &[u32]) -> Option<asset_cache::events::Events> {
        let root = owned_tests::reference()?;
        let cache = asset_cache::events::bake(std::path::Path::new(&root), zones).unwrap();
        Some(
            asset_cache::events::Cache::decode(&cache.encode())
                .unwrap()
                .load()
                .unwrap(),
        )
    }

    fn start(
        events: &asset_cache::events::Events,
        zone: u32,
        event: u16,
        params: [i32; 8],
    ) -> Player {
        let z = events.zone(zone).unwrap();
        let at = Vec3::new(1., 0., 2.);
        let actors = z
            .data
            .participants(event)
            .into_iter()
            .filter(|id| *id != PLAYER_ACTOR)
            .map(|id| Actor {
                id,
                name: z.names.get(&id).cloned().unwrap_or_default(),
                position: at,
                heading: 0.,
                // The town residents stand in the area (`standing`).
                spawned: !world_core::lsb_npcs::is_town_npc(id)
                    && !world_core::opening::present_cast(
                        zone,
                        event,
                        z.names.get(&id).map_or("", String::as_str),
                    ),
            })
            .collect();
        let setup = Setup {
            player: Actor {
                id: PLAYER_ACTOR,
                name: "Traveler".into(),
                position: at,
                heading: 0.5,
                spawned: false,
            },
            female: false,
            actors,
            camera: CameraView {
                eye: at + Vec3::new(0., 2., -6.),
                target: at,
                fov: 0.9,
                roll: 0.,
            },
            params,
        };
        Player::start(z.data.clone(), event, setup).unwrap()
    }

    fn pass(player: &mut Player, ground: &CollisionWorld) {
        player.step(super::super::passes::FIXED_PASS, &|p: Vec3| {
            ground
                .ground(Vec2::new(p.x, p.z), p.y + 2.)
                .map(|h| h.height)
        });
    }

    /// The player's answer to a choice: the first option not yet picked in
    /// this event (a re-asking menu walks its questions), as the mission
    /// check answers. Watched and skipped runs answer alike.
    fn answer(player: &mut Player, asked: &mut Vec<String>) {
        let Some((selected, target)) = player.choice().map(|c| {
            let t = c
                .options
                .iter()
                .position(|o| !asked.contains(o))
                .unwrap_or(0);
            if let Some(o) = c.options.get(t) {
                asked.push(o.clone());
            }
            (c.selected, t)
        }) else {
            return;
        };
        player.choice_move(target as i32 - selected as i32);
        player.choose(true);
    }

    /// Watching: one fixed-step pass a frame; each page read for 90 frames,
    /// each choice considered for 120 frames.
    fn watched(mut player: Player, ground: &CollisionWorld) -> (Player, u32) {
        let (mut page, mut shown, mut asked, mut choices) = (None, 0u32, Vec::new(), 0);
        let mut frames = 0u32;
        while !player.finished() && frames < 60 * 1800 {
            pass(&mut player, ground);
            frames += 1;
            let key = player.dialogue().map(|d| (d.page, d.text.to_string()));
            if key != page {
                page = key;
                shown = 0;
            }
            shown += 1;
            if page.is_some() && shown >= 90 {
                player.confirm();
            }
            if player.choice().is_some() {
                shown += 1;
                if shown >= 120 {
                    answer(&mut player, &mut asked);
                    choices += 1;
                    shown = 0;
                }
            }
        }
        (player, choices)
    }

    /// Skipping from the first frame: batches of passes through
    /// [`between_passes`]; at each choice the skip stops, the player answers
    /// and skips again. Returns the player and the choices it stopped at.
    fn skipped(mut player: Player, ground: &CollisionWorld) -> (Player, u32) {
        let (mut asked, mut stops) = (Vec::new(), 0);
        let mut passes = 0u32;
        'run: while passes < 60 * 1800 {
            let area = player.area();
            for _ in 0..PASSES_PER_FRAME {
                match between_passes(&mut player, area) {
                    Hold::Finished => break 'run,
                    Hold::Choice => {
                        // The skip ends here: the choice waits for the player.
                        assert!(player.choice().is_some() && !player.finished());
                        stops += 1;
                        answer(&mut player, &mut asked);
                        continue 'run;
                    }
                    Hold::AreaChanged => continue 'run,
                    Hold::Continue => {}
                }
                pass(&mut player, ground);
                passes += 1;
            }
        }
        (player, stops)
    }

    /// Everything an event's end hands the host and the authority.
    fn end_state(p: &Player) -> String {
        let writes: Vec<_> = p.host_writes().iter().map(|w| (w.op, &w.what)).collect();
        let doors: Vec<_> = p
            .door_statuses()
            .iter()
            .map(|d| (d.actor, d.status))
            .collect();
        let light: Vec<_> = p.actors().map(|a| (a.id, a.world_light)).collect();
        format!(
            "finished {} completed {} work {:?} end {:?} npcs {:?} commit {:?} sub-area {:?} writes {writes:?} doors {doors:?} light {light:?} music {:?}",
            p.finished(),
            p.completed(),
            (0..16).map(|i| p.zone_work(i)).collect::<Vec<_>>(),
            p.end_presentation(),
            p.npc_end_poses(),
            p.player_commit(),
            p.sub_area(),
            p.music(),
        )
    }

    fn same_end(
        events: &asset_cache::events::Events,
        zone: u32,
        event: u16,
        params: [i32; 8],
    ) -> (Player, u32, u32) {
        let ground = floor();
        let (watched, asked) = watched(start(events, zone, event, params), &ground);
        let (skipped, stops) = skipped(start(events, zone, event, params), &ground);
        assert!(watched.completed(), "{zone}/{event} watched run completes");
        assert!(
            skipped.completed(),
            "{zone}/{event} skipped run completes, not aborted"
        );
        assert_eq!(
            end_state(&skipped),
            end_state(&watched),
            "{zone}/{event}: a skipped run ends exactly as a watched one"
        );
        assert_eq!(
            stops, asked,
            "{zone}/{event}: the skip stopped at every choice"
        );
        (skipped, stops, asked)
    }

    #[test]
    fn skipped_owned_events_end_exactly_as_watched_and_stop_at_every_choice() {
        let Some(events) = owned_events(&[230, 235]) else {
            eprintln!("SKIPPING: FFXI_DATA_DIR unset");
            return;
        };
        use world_core::nation_events::{self as ne};
        use world_core::other_nations::Nation;
        // The San d'Oria opening.
        let opening = world_core::opening::params(world_core::jobs::Job::Warrior);
        let (_, stops, _) = same_end(&events, 230, 503, opening);
        eprintln!("230/503: {stops} choices");
        // Bastok mission 1-1's briefing (a mission cue whose outcome is zone
        // work 0x1001) and 1-2's mission menu (a choice that picks it).
        for step in [0, 3] {
            let cue = ne::cue(Nation::Bastok, 1, step, ne::CLEADES.id, true).unwrap();
            let (end, stops, _) = same_end(&events, cue.zone.into(), cue.event, cue.params);
            assert!(cue.outcome.accepts(end.zone_work(1)), "{cue:?}");
            if step == 3 {
                assert!(stops > 0, "the mission menu is a choice the skip stops at");
            }
        }
    }

    /// The Bastok opening (235/0) plays to its end, and every named member of its present cast (`world_core::opening`) is
    /// shown at some frame of the watched run. The event check failed here
    /// ("the present cast is drawn") because it counted only the bodies the
    /// event spawned, not the town NPCs the area already draws.
    #[test]
    fn bastok_opening_plays_to_its_end_with_its_present_cast_shown() {
        let Some(events) = owned_events(&[235]) else {
            eprintln!("SKIPPING: FFXI_DATA_DIR unset or not the reference install");
            return;
        };
        let params = world_core::opening::params(world_core::jobs::Job::Warrior);
        let names = &events.zone(235).unwrap().names;
        let name = |id: u32| names.get(&id).map_or("", String::as_str);
        let ground = floor();
        let mut player = start(&events, 235, 0, params);
        let cast: std::collections::BTreeSet<u32> = player
            .actors()
            .filter(|a| world_core::opening::present_cast(235, 0, name(a.id)))
            .map(|a| a.id)
            .collect();
        assert!(cast.len() >= 10, "the opening's present cast: {cast:?}");
        let mut shown = std::collections::BTreeSet::new();
        let (mut page, mut held, mut frames) = (None, 0u32, 0u32);
        while !player.finished() && frames < 60 * 1800 {
            pass(&mut player, &ground);
            frames += 1;
            shown.extend(super::super::drawn_cast(
                235,
                0,
                player
                    .actors()
                    .map(|a| (a.id, name(a.id), a.hidden, a.alpha)),
                |_| true,
            ));
            let key = player.dialogue().map(|d| (d.page, d.text.to_string()));
            if key != page {
                page = key;
                held = 0;
            }
            held += 1;
            if page.is_some() && held >= 90 {
                player.confirm();
            }
        }
        assert!(player.completed(), "235/0 plays to its end");
        assert_eq!(shown, cast, "every cast member is shown");
    }

    /// Who a watched run of `zone`/`event` draws, frame by frame, as the
    /// viewer decides it: an event actor is drawn when its view is shown and
    /// the mode word (op 0x38) does not hide it. Returns (frames, the event
    /// actors drawn at some frame, those hidden by the mode word at some
    /// frame, the frames a party seat or a field monster would be hidden,
    /// named actors that ran code).
    fn visibility_probe(
        events: &asset_cache::events::Events,
        zone: u32,
        event: u16,
    ) -> (
        u32,
        std::collections::BTreeSet<u32>,
        std::collections::BTreeSet<u32>,
        u32,
        std::collections::BTreeSet<u32>,
    ) {
        use std::collections::BTreeSet;
        // Ids the event never names: a party seat (engine id) and a field
        // monster of another zone.
        const SEAT: u32 = 0xfff0_0001;
        const MONSTER: u32 = 0x0106_4001;
        let params = world_core::opening::params(world_core::jobs::Job::Warrior);
        let ground = floor();
        let mut player = start(events, zone, event, params);
        let (mut drawn, mut hidden, mut ran) = (BTreeSet::new(), BTreeSet::new(), BTreeSet::new());
        let (mut frames, mut bystanders_hidden) = (0u32, 0u32);
        let (mut page, mut held) = (None, 0u32);
        while !player.finished() && frames < 60 * 1800 {
            pass(&mut player, &ground);
            frames += 1;
            for a in player.actors() {
                if player.hides_non_participant(a.id) {
                    hidden.insert(a.id);
                } else if !a.hidden && a.alpha > 0. {
                    drawn.insert(a.id);
                }
            }
            ran.extend(
                player
                    .threads()
                    .iter()
                    .map(|t| t.actor)
                    .filter(|id| !player.takes_part(*id)),
            );
            if player.hides_non_participant(SEAT) && player.hides_non_participant(MONSTER) {
                bystanders_hidden += 1;
            }
            let key = player.dialogue().map(|d| (d.page, d.text.to_string()));
            if key != page {
                page = key;
                held = 0;
            }
            held += 1;
            if page.is_some() && held >= 90 {
                player.confirm();
            }
            if player.choice().is_some() && held >= 120 {
                player.choose(true);
                held = 0;
            }
        }
        assert!(player.finished(), "{zone}/{event} ends");
        // The end shows everyone again.
        assert!(player.actors().all(|a| !player.hides_non_participant(a.id)));
        assert!(!player.hides_non_participant(SEAT) && !player.hides_non_participant(MONSTER));
        (frames, drawn, hidden, bystanders_hidden, ran)
    }

    /// The townspeople an event names take part from their posts: the client
    /// starts a joining actor as visible as its entity is in the world, so
    /// these scripts never show them. Every resident of three crowd scenes
    /// is drawn from the first frame.
    #[test]
    fn town_residents_are_drawn_from_the_start_of_the_scenes_that_name_them() {
        let Some(events) = owned_events(&[230, 232, 244]) else {
            eprintln!("SKIPPING: FFXI_DATA_DIR unset or not the reference install");
            return;
        };
        for (zone, event, at_least) in [(230, 0, 10), (232, 4, 10), (244, 10, 8)] {
            let mut player = start(&events, zone, event, [0; 8]);
            pass(&mut player, &floor());
            let residents: Vec<_> = player
                .actors()
                .filter(|a| world_core::lsb_npcs::is_town_npc(a.id))
                .collect();
            assert!(residents.len() >= at_least, "{zone}/{event}");
            assert!(
                residents.iter().all(|a| !a.hidden && a.alpha > 0.),
                "{zone}/{event}"
            );
        }
    }

    /// A headless visibility probe on two San d'Oria scenes (reference
    /// install). Both set mode word 0x13 (hide other PCs and NPCs): a
    /// party seat and a field monster are hidden while it holds, the
    /// actors whose blocks join the event never are, and the actors the
    /// event only names are, as in the client, which marks only joining
    /// entities as taking part. The opening (230/503) names one such actor
    /// (Avandale); the court scene 230/757 names eight.
    #[test]
    fn san_doria_scenes_draw_only_the_actors_that_join_them() {
        let Some(events) = owned_events(&[230]) else {
            eprintln!("SKIPPING: FFXI_DATA_DIR unset or not the reference install");
            return;
        };
        let z = events.zone(230).unwrap();
        for (event, named_only) in [(503u16, 1usize), (757, 8)] {
            let joining = z.data.joining(event);
            let named: Vec<u32> = z
                .data
                .participants(event)
                .into_iter()
                .filter(|id| !joining.contains(id))
                .collect();
            assert_eq!(
                named.len(),
                named_only,
                "230/{event} named only: {named:x?}"
            );
            let (frames, drawn, hidden, bystanders, ran) = visibility_probe(&events, 230, event);
            let name = |id: &u32| z.names.get(id).cloned().unwrap_or_default();
            eprintln!(
                "230/{event}: {frames} frames; drawn {:?}; hidden by the mode word {:?}; \
                 party seat and monster hidden {bystanders} frames; named actors that ran code {:?}",
                drawn.iter().map(name).collect::<Vec<_>>(),
                hidden.iter().map(name).collect::<Vec<_>>(),
                ran.iter().map(name).collect::<Vec<_>>(),
            );
            assert!(bystanders > 0, "230/{event} hides bystanders");
            assert!(
                hidden.iter().all(|id| named.contains(id)),
                "only non-joining actors hide"
            );
            assert!(
                named.iter().all(|id| hidden.contains(id)),
                "every named-only actor hides"
            );
            assert!(!drawn.is_empty() && drawn.iter().all(|id| joining.contains(id)));
        }
    }

    /// Every NPC participant's end pose of `player` (world frame).
    fn end_poses(p: &Player) -> Vec<(u32, Vec3, f32, bool, bool)> {
        p.npc_end_poses()
            .iter()
            .map(|e| (e.id, e.position, e.heading, e.hidden, e.floating))
            .collect()
    }

    /// Where a watched run and a skipped one of `zone`/`event` disagree on
    /// an NPC's end pose (beyond 1 cm or 0.01 rad), as lines.
    fn end_pose_differences(watched: &Player, skipped: &Player) -> Vec<String> {
        let (w, s) = (end_poses(watched), end_poses(skipped));
        if w.len() != s.len() {
            return vec![format!(
                "{} watched end poses, {} skipped",
                w.len(),
                s.len()
            )];
        }
        w.iter()
            .zip(&s)
            .filter(|(a, b)| {
                a.0 != b.0
                    || (a.1 - b.1).length() > 0.01
                    || (a.2 - b.2).abs() > 0.01
                    || (a.3, a.4) != (b.3, b.4)
            })
            .map(|(a, b)| format!("{:#010x}: watched {a:?} skipped {b:?}", a.0))
            .collect()
    }

    /// The three nations' openings end with every NPC where a watched run
    /// leaves it. Bastok's (235/0) did not: one floating NPC rises along a
    /// long walk (op 5A) the event's end does not wait for, so a skip, which
    /// confirms each page at once, recorded it partway along the walk.
    #[test]
    fn the_openings_end_every_npc_alike_watched_or_skipped() {
        let Some(events) = owned_events(&[230, 235, 241]) else {
            eprintln!("SKIPPING: FFXI_DATA_DIR unset or not the reference install");
            return;
        };
        let params = world_core::opening::params(world_core::jobs::Job::Warrior);
        let ground = floor();
        for (zone, event) in [(235, 0), (230, 503), (241, 367)] {
            let (watched, _) = watched(start(&events, zone, event, params), &ground);
            let (skipped, _) = skipped(start(&events, zone, event, params), &ground);
            assert!(watched.completed() && skipped.completed(), "{zone}/{event}");
            assert!(!end_poses(&watched).is_empty(), "{zone}/{event}");
            let differences = end_pose_differences(&watched, &skipped);
            assert!(differences.is_empty(), "{zone}/{event}: {differences:#?}");
        }
    }

    /// What ending `player`'s run of 230/503 does to a new character's save
    /// root, the way play's teardown does it: the authority's event-end
    /// placement (its own headless run of the owned script), the seen
    /// records when the event completed, then a save. Returns every file's
    /// bytes and the placement report line.
    fn ended_opening_saves(
        events: &Arc<asset_cache::events::Events>,
        player: &Player,
        tag: &str,
    ) -> (std::collections::BTreeMap<String, Vec<u8>>, String) {
        use world_core::area::{Binding, Definition};
        use world_core::authority::{Authority, Command, Request};
        let scene = world_core::campaign::SOUTHERN_SAN_DORIA;
        let authority = Authority::new_area(
            floor(),
            Vec2::ZERO,
            scene,
            Arc::new(
                Definition::new_with_spawn(
                    Binding {
                        scene,
                        area_ordinal: 230,
                        entity_slot: 6950,
                        entity_source: 91,
                        area_source: 92,
                    },
                    Vec::new(),
                    Vec3::ZERO,
                )
                .unwrap(),
            ),
        )
        .unwrap()
        .with_event_service(Arc::new(viewer::event_placement::HostEvents::new(
            events.clone(),
        )));
        let root =
            std::env::temp_dir().join(format!("ffxi-skip-saves-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let store = world_host::save::SaveStore::new(&root, scene);
        let mut entry = world_host::identity::CharacterEntry::load(&root);
        let mut host = world_host::Host::new(authority, entry.gate(), store.clone());
        entry.enter("Traveler".into()).unwrap();
        host.begin_shared_character(&entry).unwrap();
        let packet = Request {
            sequence: host.next_sequence(),
            command: Command::EndEvent {
                zone: 230,
                event: 503,
            },
        }
        .encode()
        .unwrap();
        host.receive(&packet).unwrap();
        let report = host
            .state()
            .event_placement
            .map_or("no report".into(), |r| r.line());
        let profile = world_host::identity::Profile::new("Traveler".into()).unwrap();
        if player.completed() {
            world_host::events_seen::mark(&root, &profile, 230, 503).unwrap();
            world_host::openings::mark(&root, &profile, 230, 503).unwrap();
        }
        host.save(
            &store,
            world_host::save::Camera {
                yaw: 0.5,
                pitch: 0.7,
                distance: 9.,
            },
        )
        .unwrap();
        let mut files = std::collections::BTreeMap::new();
        let mut dirs = vec![root.clone()];
        while let Some(dir) = dirs.pop() {
            for e in std::fs::read_dir(&dir).unwrap() {
                let path = e.unwrap().path();
                if path.is_dir() {
                    dirs.push(path);
                } else {
                    let name = path.strip_prefix(&root).unwrap().display().to_string();
                    files.insert(name, std::fs::read(&path).unwrap());
                }
            }
        }
        let _ = std::fs::remove_dir_all(&root);
        (files, report)
    }

    #[test]
    fn a_skipped_opening_saves_the_same_bytes_and_placement_as_a_watched_one() {
        let Some(events) = owned_events(&[230]) else {
            eprintln!("SKIPPING: FFXI_DATA_DIR unset");
            return;
        };
        let events = Arc::new(events);
        let opening = world_core::opening::params(world_core::jobs::Job::Warrior);
        let ground = floor();
        let (watched, _) = watched(start(&events, 230, 503, opening), &ground);
        let (skipped, _) = skipped(start(&events, 230, 503, opening), &ground);
        let (watched_files, watched_report) = ended_opening_saves(&events, &watched, "watched");
        let (skipped_files, skipped_report) = ended_opening_saves(&events, &skipped, "skipped");
        assert!(watched_report.contains("placed"), "{watched_report}");
        assert_eq!(skipped_report, watched_report);
        assert!(skipped_files.contains_key(world_host::openings::FILE));
        assert!(skipped_files.contains_key(world_host::events_seen::FILE));
        assert!(skipped_files.len() > 2, "{:?}", skipped_files.keys());
        assert_eq!(
            skipped_files, watched_files,
            "the save root is byte-identical"
        );
    }

    #[test]
    fn a_skip_batch_runs_a_script_to_completion_and_never_aborts_it() {
        // Zone 230's event 77 on the player's block: wait 5 ticks, end.
        use formats::event::{script, text};
        use std::collections::BTreeMap;
        let mut code = vec![0];
        code.extend([0x1c, 0x00, 0x80, 0x00]);
        let data = engine::event::ZoneData {
            zone: 230,
            script: Arc::new(script::ScriptFile {
                blocks: vec![script::Block {
                    actor: PLAYER_ACTOR,
                    entries: vec![
                        script::Entry {
                            offset: 0,
                            id: 0xffff,
                        },
                        script::Entry { offset: 1, id: 77 },
                    ],
                    constants: vec![5],
                    code,
                }],
            }),
            messages: Arc::new(text::MessageFile::from_strings(vec![])),
            effects: Arc::new(BTreeMap::new()),
            items: Arc::new(BTreeMap::new()),
        };
        let at = Vec3::ZERO;
        let setup = Setup {
            player: Actor {
                id: PLAYER_ACTOR,
                name: "Traveler".into(),
                position: at,
                heading: 0.,
                spawned: false,
            },
            female: false,
            actors: Vec::new(),
            camera: CameraView {
                eye: Vec3::new(0., 2., -6.),
                target: at,
                fov: 0.9,
                roll: 0.,
            },
            params: [0; 8],
        };
        let mut player = Player::start(data.clone(), 77, setup.clone()).unwrap();
        let ground = floor();
        let mut holds = Vec::new();
        for _ in 0..PASSES_PER_FRAME {
            let hold = between_passes(&mut player, None);
            holds.push(hold);
            if hold != Hold::Continue {
                break;
            }
            pass(&mut player, &ground);
        }
        assert_eq!(holds.last(), Some(&Hold::Finished));
        assert!(holds.len() > 2 && holds.len() < 20, "{holds:?}");
        assert!(player.completed(), "a skipped run completes, never aborts");
        // A finished event holds at once; the skip never touches it again.
        assert_eq!(between_passes(&mut player, None), Hold::Finished);
        // A batch that began in another area stops before its next pass.
        let mut other = Player::start(data, 77, setup).unwrap();
        assert_eq!(between_passes(&mut other, Some(231)), Hold::AreaChanged);
        assert_eq!(Skip::default(), Skip::Off);
    }
}
