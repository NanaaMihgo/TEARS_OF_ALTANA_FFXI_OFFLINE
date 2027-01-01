//! Native sub-area interior walk (re682, SPEC-event-host-state §6.3): one
//! trusted save placement outside a sub-area box of the catalog's first
//! area, then the ordinary Continue path and ordinary walking (held W)
//! through the box, with a capture before the player enters it and one at
//! the end of the walk. It proves what ordinary play shows; whether the
//! slot follows depends only on `FFXI_EVENT_SUBAREAS`, so a run without it
//! is the before frame.
//!
//! `FFXI_VERIFY_INTERIOR=<file>` with `--verify-areas`. The file:
//! `FFXI_INTERIOR_WALK_V1`, then `start_x,start_z`, one or more
//! `x,z` waypoints and a final `yaw,pitch,distance` line (the camera at
//! the start and at the end), engine frame. Each height is the highest
//! walkable ground at or below engine height 30 at that
//! point (`CollisionWorld::ground` with a ceiling of 30), or below a third
//! value `x,z,ceiling` where a roof or an upper floor stands over it
//! (re710: walks into shop rooms and up their stairs).
//!
//! re735 (field doors): between the waypoints a line may also be an action,
//! `interact` (press E: talk to the targeted or nearest actor or door),
//! `tab` (cycle the target), `camera,<yaw>,<pitch>,<distance>`,
//! `wait,<frames>` (stand still) or
//! `shot,<name>` (capture `<name>.png`, e.g. a door opening behind the
//! player). A walk leg toward a closed door stops at it.
//!
//! re751 (warps): `key,<Enter|Up|Down|Escape>` presses that key (a menu
//! row), and `FFXI_VERIFY_WARP_SEED` (a comma list of `hp:N`, `sg:N`,
//! `op:N`, `gil:N` and `level:N`) seeds registered Home Points, Survival
//! Guides and outposts, gil and the main level into the trusted saved
//! placement, as the position is; the menus, the warp and its arrival are
//! ordinary play.

//! re757: `key,C` attacks the target, and the warp seed's `difficulty:N`
//! sets the session Difficulty percent (enemy damage and HP) for the run.
//! re774: `aggression:1` turns Monster aggression on for the run.
//! re804: `past:1` grants the Pure White Feather, so the walk stays in an
//! [S] area (without it Continue carries the character to the present).

//! re819 (a won fight's drop): `key,I` and `key,O` open the equipment
//! window and its items (the bag); the warp seed's `drops:N` sets the
//! session's Item drop rate percent (as Settings > Gameplay does) and
//! `bagfree:N` fills the bag with distinct field drop items until N slots
//! stay free (the treasure pool then takes the rest). Each shot notes the
//! battle log's field drop lines, the bag's fill and the pool. The walk's
//! character is this fixture's own ("InteriorWalker", below): its name
//! plate and battle log name it, as a real save's show its own name.
//! re828: `key,Insert` switches the interface style (Classic, Modern);
//! re900: pressed as Ctrl+Insert, the default switch key.

//! re882 (fishing): `fish` casts (the Fishing menu's Cast), `fishwait,<n>`
//! waits (at most n frames) for the line to come back (a bite or nothing),
//! `fishpull,<n>` waits for a lit arrow in the fight, `fishfight,<n>`
//! answers every arrow until the fight ends; the warp seed's `fish:<rod>`
//! gives the rod and 99 Little Worms and equips them, and
//! `FFXI_VERIFY_INTERIOR_BODY=<0-8>` walks as that appearance
//! (`Appearance::ALL` order: 0 Hume male .. 5 Tarutaru male, 6 Tarutaru
//! female, 7 Mithra, 8 Galka). Each shot notes the fishing state.
//! re916: `fishtry` casts like `fish` but a refused cast (a monster up
//! and fighting) is only noted, so a walk may cast again and again until a
//! monster comes up.

//! `FFXI_VERIFY_INTERIOR_NATION` (sandoria, bastok, windurst) and
//! `FFXI_VERIFY_INTERIOR_JOB` (a job's name) make the walker a new
//! character of that nation and job (San d'Oria and Warrior by default);
//! the report notes what it wears and carries.

//! re880: `hold,<keys>,<frames>` holds W/A/S/D and the arrows (`W+Left`)
//! for that many frames; the warp seed's `movement:N` sets the session's
//! movement speed percent.

//! re907: `dice,<frames>,<stay at>` plays an owned event as `event` does,
//! but at Boom or Bust's move menu ("Shoot. / Stay. / ...", Masad's 134) it
//! takes "Stay." once the total the last page showed ("for a total of N",
//! "your total is now N") reaches `<stay at>`, as a player reading the
//! screen; every other choice takes the highlighted option. `<frames>` may
//! be up to 60000 (a match runs minutes).

//! Lifts: `lift,<index>,<stop>,<frames>` stands still until the area's lift
//! `<index>` (`world_core::lifts`, the order of `FFXI_LIFTS`) stands at
//! stop `<stop>` (0: where the zone file draws it; 2: until it rides),
//! waiting at most `<frames>`. Each shot notes every lift's height, its drawn offset and
//! whether its platform was found in the drawn mesh.

//! re750: `push,<x>,<z>,<frames>` walks toward a point for that many frames
//! whether or not it is reached (a refused crossing pushes the player back;
//! the walk goes on from wherever the player then stands).
use super::*;

/// One step of the walk.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Step {
    Walk([f32; 3]),
    Interact,
    Tab,
    Wait(u64),
    Shot(String),
    Camera([f32; 3]),
    Key(KeyCode),

    /// re750: walk toward (x, z) for this many frames.
    Push([f32; 2], u64),
    /// Wait (at most this many frames) until a lift stands at a stop.
    Lift(usize, usize, u64),
    /// re839: `emote,<name>` uses an emote (`/cheer`: a coalition morale
    /// boost).
    Emote(world_core::emote::Kind),
    /// re882: cast, wait for the line, wait for an arrow, fight.
    Fish,
    /// re916: cast when the host allows it (a refusal is noted only).
    FishTry,
    FishWait(u64),
    FishPull(u64),
    FishFight(u64),
    /// re880: `hold,<keys>,<frames>` holds keys (`W+A`, `Left`, ...) for
    /// that many frames through the ordinary input path: the camera and
    /// locomotion measurements (turning, strafing, the arrows).
    Hold(Vec<KeyCode>, u64),
    /// re813: wait (at most this many frames) for an owned event to start,
    /// then confirm its messages (Enter every 30 frames, the first choice)
    /// until it ends: an event chain across a same-area re-entry.
    Event(u64),
    /// re907: `event` with Boom or Bust's moves read from the screen.
    Dice(u64, u32),
}

pub(super) struct Interior {
    stage: u8,
    start: Vec3,
    waypoints: Vec<Vec3>,
    steps: Vec<Step>,
    step: usize,
    next: usize,
    camera: [f32; 3],
    frame: u64,
    began: Option<Instant>,
    /// re813: an `event` step saw its event start.
    event_seen: bool,
    /// re907: the total Boom or Bust's last page showed.
    dice_total: u32,
}

impl Interior {
    /// re907: whether the walk plays Boom or Bust (`dice` steps).
    pub(super) fn plays_dice(&self) -> bool {
        self.steps.iter().any(|s| matches!(s, Step::Dice(..)))
    }
    /// re813: whether the walk plays owned events (`event` steps).
    pub(super) fn plays_events(&self) -> bool {
        self.steps
            .iter()
            .any(|s| matches!(s, Step::Event(_) | Step::Dice(..)))
    }
}

/// The ground ceiling used for every point.
const CEILING: f32 = 30.;
const MAX_POINTS: usize = 32;

type Walk = ([f32; 3], Vec<[f32; 3]>, [f32; 3]);

fn action(line: &str) -> Result<Option<Step>, String> {
    let line = line.trim();
    Ok(Some(match line.split_once(',') {
        _ if line == "interact" => Step::Interact,
        _ if line == "tab" => Step::Tab,
        _ if line == "fish" => Step::Fish,
        _ if line == "fishtry" => Step::FishTry,
        Some((kind @ ("fishwait" | "fishpull" | "fishfight"), n)) => {
            let n = n
                .trim()
                .parse::<u64>()
                .ok()
                .filter(|n| (1..=7200).contains(n))
                .ok_or("Interior fishing waits are 1..7200 frames.")?;
            match kind {
                "fishwait" => Step::FishWait(n),
                "fishpull" => Step::FishPull(n),
                _ => Step::FishFight(n),
            }
        }
        Some(("key", name)) => Step::Key(match name.trim() {
            "Enter" => KeyCode::Enter,
            "Up" => KeyCode::ArrowUp,
            "Down" => KeyCode::ArrowDown,
            "Escape" => KeyCode::Escape,
            // re757: C attacks the target (a fight's capture).
            "C" => KeyCode::KeyC,
            // re775: V opens a talked-to supplier's shop; Left/Right switch
            // its buy/sell page.
            "V" => KeyCode::KeyV,
            "Left" => KeyCode::ArrowLeft,
            "Right" => KeyCode::ArrowRight,
            // re784: F12 opens the weapon-skill window; 5 uses the
            // equipped family's first weapon skill (the action bar).
            "F12" => KeyCode::F12,
            "5" => KeyCode::Digit5,
            // re811: PageUp/PageDown browse the Auction House's categories.
            "PageUp" => KeyCode::PageUp,
            "PageDown" => KeyCode::PageDown,
            // re819: I opens the equipment window, O its items (the bag).
            "I" => KeyCode::KeyI,
            "O" => KeyCode::KeyO,
            // re828: Insert switches the interface style (Classic/Modern).
            "Insert" => KeyCode::Insert,
            // re846: F4 opens the journal (Right: its next tab), K the
            // Character & Magic (status) window.
            "F4" => KeyCode::F4,
            "K" => KeyCode::KeyK,
            // re880: / toggles walk and run (the locomotion captures).
            "/" => KeyCode::Slash,
            _ => {
                return Err(
                    "Interior keys are Enter, Up, Down, Left, Right, Escape, C, V, F12, 5, I, O, Insert, F4, K, /, PageUp or PageDown."
                        .into(),
                )
            }
        }),
        Some(("emote", name)) => Step::Emote(
            world_core::emote::Kind::from_chat(&format!("/{}", name.trim()))
                .ok_or("Interior emote names a chat emote (cheer, wave, ...).")?,
        ),
        Some(("wait", n)) => Step::Wait(
            n.trim()
                .parse::<u64>()
                .ok()
                .filter(|n| (1..=3600).contains(n))
                .ok_or("Interior wait must be 1..3600 frames.")?,
        ),
        Some(("event", n)) => Step::Event(
            n.trim()
                .parse::<u64>()
                .ok()
                .filter(|n| (1..=3600).contains(n))
                .ok_or("Interior event must be 1..3600 frames.")?,
        ),
        Some(("dice", rest)) => {
            let (n, at) = rest
                .split_once(',')
                .ok_or("Interior dice needs <frames>,<stay at>.")?;
            Step::Dice(
                n.trim()
                    .parse::<u64>()
                    .ok()
                    .filter(|n| (1..=60000).contains(n))
                    .ok_or("Interior dice must be 1..60000 frames.")?,
                at.trim()
                    .parse::<u32>()
                    .map_err(|_| "Interior dice stay total.")?,
            )
        }
        Some(("hold", rest)) => {
            let (keys, n) = rest
                .rsplit_once(',')
                .ok_or("Interior hold steps are hold,keys,frames.")?;
            let keys = keys
                .split('+')
                .map(|k| {
                    Ok(match k.trim() {
                        "W" => KeyCode::KeyW,
                        "A" => KeyCode::KeyA,
                        "S" => KeyCode::KeyS,
                        "D" => KeyCode::KeyD,
                        "Left" => KeyCode::ArrowLeft,
                        "Right" => KeyCode::ArrowRight,
                        "Up" => KeyCode::ArrowUp,
                        "Down" => KeyCode::ArrowDown,
                        _ => return Err("Interior hold keys are W, A, S, D and the arrows."),
                    })
                })
                .collect::<Result<Vec<_>, _>>()?;
            let n = n
                .trim()
                .parse::<u64>()
                .ok()
                .filter(|n| (1..=3600).contains(n))
                .ok_or("Interior hold must be 1..3600 frames.")?;
            Step::Hold(keys, n)
        }
        Some(("push", rest)) => {
            let v: Vec<&str> = rest.split(',').map(str::trim).collect();
            let [x, z, n] = v[..] else {
                return Err("Interior push steps are push,x,z,frames.".into());
            };
            let (x, z) = (
                x.parse::<f32>().map_err(|e| e.to_string())?,
                z.parse::<f32>().map_err(|e| e.to_string())?,
            );
            let n = n
                .parse::<u64>()
                .ok()
                .filter(|n| (1..=3600).contains(n))
                .ok_or("Interior push must be 1..3600 frames.")?;
            if !x.is_finite() || !z.is_finite() {
                return Err("Interior push point must be finite.".into());
            }
            Step::Push([x, z], n)
        }
        Some(("camera", rest)) => {
            let v = rest
                .split(',')
                .map(|x| x.trim().parse::<f32>().map_err(|e| e.to_string()))
                .collect::<Result<Vec<_>, _>>()?;
            if v.len() != 3 || !v.iter().all(|x| x.is_finite()) || !(0.5..=30.).contains(&v[2]) {
                return Err("Interior camera steps are camera,yaw,pitch,distance.".into());
            }
            Step::Camera([v[0], v[1], v[2]])
        }
        Some(("lift", rest)) => {
            let v = rest
                .split(',')
                .map(|x| x.trim().parse::<u64>().map_err(|e| e.to_string()))
                .collect::<Result<Vec<_>, _>>()?;
            match v[..] {
                [lift, stop @ 0..=2, n @ 1..=60000] => Step::Lift(lift as usize, stop as usize, n),
                _ => return Err("Interior lift steps are lift,<index>,<0|1|2>,<1..60000 frames>.".into()),
            }
        }
        Some(("shot", name)) => {
            let name = name.trim();
            if name.is_empty()
                || name.len() > 48
                || !name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
            {
                return Err("Interior shot names are 1..48 letters, digits, - or _.".into());
            }
            Step::Shot(name.into())
        }
        _ => return Ok(None),
    }))
}

/// The walk with its actions: the start, every step in order (walk
/// points and actions) and the camera.
type Steps = ([f32; 3], Vec<Step>, [f32; 3]);

fn parse_steps(text: &str) -> Result<Steps, String> {
    let mut walk_lines = Vec::new();
    // Each action follows the walk point before it.
    let mut actions: Vec<(usize, Step)> = Vec::new();
    for (i, line) in text.lines().enumerate() {
        match action(line)? {
            Some(a) if i > 1 => actions.push((walk_lines.len(), a)),
            Some(_) => return Err("An interior walk starts with a point.".into()),
            None => walk_lines.push(line),
        }
    }
    if actions.len() > 4 * MAX_POINTS {
        return Err("Too many interior walk actions.".into());
    }
    let (start, points, camera) = parse(&walk_lines.join("\n"))?;
    let mut steps = Vec::new();
    // walk_lines[0] is the header and [1] the start: point k is line k + 2.
    for (k, p) in points.iter().enumerate() {
        steps.extend(
            actions
                .iter()
                .filter(|(at, _)| *at == k + 2)
                .map(|(_, a)| a.clone()),
        );
        steps.push(Step::Walk(*p));
    }
    steps.extend(
        actions
            .iter()
            .filter(|(at, _)| *at >= points.len() + 2)
            .map(|(_, a)| a.clone()),
    );
    Ok((start, steps, camera))
}

fn parse(text: &str) -> Result<Walk, String> {
    let mut lines = text.lines();
    if lines.next() != Some("FFXI_INTERIOR_WALK_V1") {
        return Err("Expected FFXI_INTERIOR_WALK_V1.".into());
    }
    let rows = lines
        .map(|line| {
            line.split(',')
                .map(|s| s.trim().parse::<f32>().map_err(|e| e.to_string()))
                .collect::<Result<Vec<_>, _>>()
        })
        .collect::<Result<Vec<_>, _>>()?;
    if rows.len() < 3 || rows.len() > MAX_POINTS + 2 {
        return Err("Interior walk needs a start, 1..32 waypoints and a camera.".into());
    }
    if rows
        .iter()
        .flatten()
        .any(|x| !x.is_finite() || x.abs() > 100_000.)
    {
        return Err("Interior walk values must be finite and bounded.".into());
    }
    let (camera, points) = rows.split_last().unwrap();
    if camera.len() != 3 || points.iter().any(|p| !(2..=3).contains(&p.len())) {
        return Err("Interior walk points need x,z and the camera yaw,pitch,distance.".into());
    }
    if !(0.5..=30.).contains(&camera[2]) {
        return Err("Interior camera distance out of range.".into());
    }
    let points: Vec<[f32; 3]> = points
        .iter()
        .map(|p| [p[0], p[1], p.get(2).copied().unwrap_or(CEILING)])
        .collect();
    if points.windows(2).any(|w| {
        let span = glam::Vec2::new(w[0][0], w[0][1]).distance(glam::Vec2::new(w[1][0], w[1][1]));
        !(0.5..=40.).contains(&span)
    }) {
        return Err("Interior walk legs must be 0.5..40 metres.".into());
    }
    Ok((
        points[0],
        points[1..].to_vec(),
        [camera[0], camera[1], camera[2]],
    ))
}

impl Check {
    /// Seed only the trusted start placement; everything after it is the
    /// ordinary Continue and walking input path.
    pub fn enable_interior(
        &mut self,
        choices: &[crate::world_menu::Choice],
        path: &Path,
    ) -> Result<(), String> {
        use world_host::{
            identity::{Appearance, CharacterEntry},
            Host,
        };
        let text = std::fs::read_to_string(path).map_err(|e| format!("Interior walk: {e}"))?;
        let (start, steps, camera) = parse_steps(&text)?;
        let waypoints: Vec<[f32; 3]> = steps
            .iter()
            .filter_map(|s| match s {
                Step::Walk(p) => Some(*p),
                _ => None,
            })
            .collect();
        let first = choices.first().ok_or("Interior walk needs a catalog")?;
        let bundle = asset_cache::bundle::ExplorationBundle::read(Path::new(&first.path))?;
        let root = self.output.join("profile");
        let mut entry = CharacterEntry::load(&root);
        let store = save::SaveStore::new(&root, bundle.zone);
        let authority = if let Some(paths) = first.area_paths() {
            crate::area_scene::Content::read(
                &paths,
                bundle.creature.as_ref(),
                Some(&bundle.character),
            )?
            .authority(&bundle.terrain, bundle.zone)?
        } else {
            crate::play::PlayState::build_authority(&bundle.terrain)?
        };
        let mut host = Host::new(authority, entry.gate(), store.clone());
        // re882: the walk's appearance (`Appearance::ALL` index).
        let appearance = match std::env::var("FFXI_VERIFY_INTERIOR_BODY") {
            Ok(i) => *i
                .parse::<usize>()
                .ok()
                .and_then(|i| Appearance::ALL.get(i))
                .ok_or("FFXI_VERIFY_INTERIOR_BODY is 0..8")?,
            Err(_) => Appearance::Default,
        };
        // The walk's nation and job (`FFXI_VERIFY_INTERIOR_NATION`: sandoria,
        // bastok or windurst; `FFXI_VERIFY_INTERIOR_JOB`: a job's name, such
        // as Monk), San d'Oria and Warrior by default.
        let nation = match std::env::var("FFXI_VERIFY_INTERIOR_NATION") {
            Ok(n) => world_core::campaign::Campaign::parse(&n)?,
            Err(_) => world_core::campaign::Campaign::SanDoria,
        };
        let job = match std::env::var("FFXI_VERIFY_INTERIOR_JOB") {
            Ok(name) => *world_core::jobs::Job::ALL
                .iter()
                .find(|j| format!("{j:?}").eq_ignore_ascii_case(name.trim()))
                .ok_or("FFXI_VERIFY_INTERIOR_JOB names a job (Warrior, Monk, ...)")?,
            Err(_) => world_core::jobs::Job::Warrior,
        };
        entry.enter_with_nation(
            "InteriorWalker".into(),
            appearance,
            appearance.implied_look(),
            Some(job),
            nation,
        )?;
        // The campaign character the play session itself would create.
        host.begin_campaign_character(&entry, Some(nation))?;
        let bag = &host.state().inventory;
        let worn: Vec<_> = world_core::loadout::Slot::ALL
            .iter()
            .filter_map(|s| bag.equipped(*s).map(|i| (*s, i)))
            .collect();
        let carried: Vec<_> = [
            Item::WhiteBelt,
            Item::SanDorianRing,
            Item::BastokanRing,
            Item::WindurstianRing,
        ]
        .into_iter()
        .map(|i| (i, bag.count(i)))
        .collect();
        self.note(format!(
            "interior_character={appearance:?} {job:?} of {nation:?}; worn {worn:?}; carried {carried:?}"
        ));
        let at = |[x, z, ceiling]: [f32; 3]| -> Result<Vec3, String> {
            let xz = [x, z];
            host.state()
                .collision
                .ground(glam::Vec2::from(xz), ceiling)
                .map(|g| Vec3::new(xz[0], g.height, xz[1]))
                .ok_or_else(|| format!("Interior walk point {xz:?} has no walkable ground"))
        };
        let start = at(start)?;
        let waypoints = waypoints
            .into_iter()
            .map(at)
            .collect::<Result<Vec<_>, _>>()?;
        let mut seeded = host.checkpoint();
        seeded.position = start;
        if let Some(seed) = std::env::var_os("FFXI_VERIFY_WARP_SEED") {
            seed_warps(&mut seeded, &seed.to_string_lossy())?;
            self.note(format!(
                "warp_seed=trusted saved {} (registrations {:?}, home {:?}, gil {})",
                seed.to_string_lossy(),
                seeded.warp_book,
                seeded.warp_book.home(),
                seeded.wallet.gil()
            ));
        }
        host.restore(seeded)?;
        host.save(
            &store,
            save::Camera {
                yaw: camera[0],
                pitch: camera[1],
                distance: camera[2],
            },
        )?;
        self.note(format!(
            "interior_seed=trusted saved placement {start:.2?}; runtime uses Continue and ordinary walking through {} waypoints to {:.2?}; sub-area cache {}",
            waypoints.len(),
            waypoints.last().unwrap(),
            if std::env::var_os("FFXI_EVENT_SUBAREAS").is_some() {
                "supplied (the slot follows the player)"
            } else {
                "not supplied (the zone mesh alone)"
            }
        ));
        self.interior = Some(Box::new(Interior {
            stage: 0,
            start,
            waypoints,
            steps,
            step: 0,
            next: 0,
            camera,
            frame: 0,
            began: None,
            event_seen: false,
            dice_total: 0,
        }));
        Ok(())
    }

    fn sub_area_note(app: &App) -> String {
        let slot = app
            .play_subareas
            .as_ref()
            .map_or("no follow".to_string(), |h| {
                format!(
                    "follow zone {:?} holds {:?} (loads: [{}])",
                    h.zone(),
                    h.current(),
                    h.follows.join(", ")
                )
            });
        let drawn = app
            .sub_area_scene
            .as_ref()
            .map_or("none".to_string(), |(a, _, e)| {
                format!("{a}{}", if e.is_some() { " under its ev10" } else { "" })
            });
        format!("{slot}; drawn sub-area model {drawn}")
    }

    /// The field doors' state (re735).
    /// Each lift's height and the drawn platform's offset.
    fn lift_note(app: &App) -> String {
        let Some(Mode::Play { state, .. }) = &app.mode else {
            return "no play".into();
        };
        let tick = state.clock.ticks();
        let lifts: Vec<String> = state
            .lifts
            .lifts()
            .iter()
            .map(|l| {
                format!(
                    "{} {:?} height {:.2}",
                    String::from_utf8_lossy(&l.tag),
                    l.place(tick),
                    l.height(tick)
                )
            })
            .collect();
        format!(
            "lifts [{}], drawn {}, motion {:?}",
            lifts.join(", "),
            app.play_lifts
                .as_ref()
                .map_or("none".into(), crate::play_lifts::PlayLifts::note),
            state.player.motion
        )
    }
    fn door_note(app: &App) -> String {
        let Some(Mode::Play { state, .. }) = &app.mode else {
            return "no play".into();
        };
        let open: Vec<String> = state
            .field_doors
            .doors()
            .iter()
            .filter(|d| state.field_doors.is_open(d.id))
            .map(|d| format!("{} ({})", d.name, String::from_utf8_lossy(&d.tag)))
            .collect();
        let last = state
            .battle
            .entries()
            .iter()
            .rev()
            .find(|e| matches!(e.kind, world_core::battle::Kind::PassageBlocked(_)))
            .map(|e| e.kind.line());
        // re907: the Seekers of Adoulin mission and status, the last owned
        // event the host named and the nearest residents (story walks).
        let p = state.player.position;
        let mut near: Vec<(f32, String)> = state
            .npcs
            .iter()
            .map(|n| {
                (
                    n.position.distance(p),
                    format!(
                        "{} {:#010x} ({} pages, y {:.2})",
                        n.name,
                        n.id,
                        n.pages.len(),
                        n.position.y
                    ),
                )
            })
            .filter(|(d, _)| *d < 8.)
            .collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        let near: Vec<String> = near
            .iter()
            .take(4)
            .map(|(d, n)| format!("{n} at {d:.1} m"))
            .collect();
        format!(
            "field doors {} in zone {:?}, open [{}], last blocked message {:?}; soa {}/{}, event {:?}; near [{}]",
            state.field_doors.doors().len(),
            state.field_doors.zone(),
            open.join(", "),
            last,
            state.soa.mission(),
            state.soa.status(),
            state.maw_event.map(|m| (m.0, m.1)),
            near.join(", ")
        )
    }

    /// re819: the field drop lines of the battle log (`Obtained: …`, the
    /// treasure pool's), the bag's fill and the pool, once a drop happened.
    fn drop_note(app: &App) -> String {
        let Some(Mode::Play { state, .. }) = &app.mode else {
            return String::new();
        };
        let lines: Vec<String> = state
            .battle
            .entries()
            .iter()
            .filter(|e| matches!(e.kind, world_core::battle::Kind::FieldDrop(_)))
            .map(|e| e.kind.line())
            .collect();
        if lines.is_empty() {
            return String::new();
        }
        format!(
            "; drops {lines:?}, bag {}/{}, treasure pool {:?}",
            state.inventory.used(),
            state.inventory.capacity(),
            state
                .treasure
                .held
                .iter()
                .map(|h| h.item.label())
                .collect::<Vec<_>>()
        )
    }

    fn set_camera(app: &mut App, camera: [f32; 3]) {
        if let Some(Mode::Play { state, .. }) = &mut app.mode {
            (state.yaw, state.pitch, state.distance) = (camera[0], camera[1], camera[2]);
        }
    }

    pub(super) fn advance_interior(
        &mut self,
        app: &mut App,
        i: &mut Interior,
    ) -> Result<(), String> {
        if self.capture.is_some() || !app.focused || !app.drawable || app.world_busy() {
            return Ok(());
        }
        let playing = matches!(&app.mode, Some(Mode::Play { session, .. }) if session.playing);
        match i.stage {
            0 => {
                if !playing {
                    Self::key(app, KeyCode::F9)?;
                }
                i.stage = 1;
                i.began = Some(Instant::now());
            }
            1 => {
                let Some(Mode::Play { state, session, .. }) = &app.mode else {
                    return Err("Interior walk lost play".into());
                };
                if !session.playing {
                    if i.began
                        .is_some_and(|t| t.elapsed() > Duration::from_secs(60))
                    {
                        return Err("Interior walk Continue did not enter play".into());
                    }
                    return Ok(());
                }
                if state.player.position.distance(i.start) > 0.05 {
                    return Err(format!(
                        "Continue did not restore the seeded placement: {:?}",
                        state.player.position
                    ));
                }
                Self::set_camera(app, i.camera);
                i.frame = self.frames;
                i.stage = 2;
            }
            2 if self.frames >= i.frame + 60 => {
                self.capture = Some("interior-approach.png");
                let note = Self::sub_area_note(app);
                self.note(format!("interior_approach=at the start; {note}"));
                i.stage = 3;
                i.began = Some(Instant::now());
            }
            3 if i
                .steps
                .get(i.step)
                .is_some_and(|s| !matches!(s, Step::Walk(_))) =>
            {
                let step = i.steps[i.step].clone();
                let at = match &app.mode {
                    Some(Mode::Play { state, .. }) => state.player.position,
                    _ => unreachable!(),
                };
                match step {
                    Step::Interact => {
                        app.press_key(Some(KeyCode::KeyE), false, None);
                        app.keys.remove(&KeyCode::KeyE);
                        self.note(format!(
                            "interior_interact at {at:.2?}; {}",
                            Self::door_note(app)
                        ));
                    }
                    Step::Tab => {
                        app.press_key(Some(KeyCode::Tab), false, None);
                        app.keys.remove(&KeyCode::Tab);
                        let target = match &app.mode {
                            Some(Mode::Play { state, .. }) => state.selected_target,
                            _ => None,
                        };
                        self.note(format!("interior_tab target {target:#010x?}"));
                    }
                    Step::Wait(n) => {
                        if i.frame == 0 {
                            i.frame = self.frames + n;
                        }
                        if self.frames < i.frame {
                            return Ok(());
                        }
                        i.frame = 0;
                    }
                    Step::Lift(lift, stop, n) => {
                        if i.frame == 0 {
                            i.frame = self.frames + n;
                        }
                        let place = match &app.mode {
                            Some(Mode::Play { state, .. }) => state
                                .lifts
                                .lifts()
                                .get(lift)
                                .map(|l| l.place(state.clock.ticks())),
                            _ => None,
                        };
                        let Some(place) = place else {
                            return Err(format!("Interior lift {lift}: the area has no such lift"));
                        };
                        let there = match place {
                            world_core::lifts::Place::At(s) => s == stop,
                            world_core::lifts::Place::Riding { .. } => stop == 2,
                        };
                        if !there {
                            if self.frames >= i.frame {
                                return Err(format!(
                                    "Interior lift {lift} did not reach stop {stop} in {n} frames"
                                ));
                            }
                            return Ok(());
                        }
                        i.frame = 0;
                        self.note(format!(
                            "interior_lift {lift} at stop {stop}; player at {at:.2?}; {}",
                            Self::lift_note(app)
                        ));
                    }
                    Step::Shot(name) => {
                        self.capture = Some(Box::leak(format!("{name}.png").into_boxed_str()));
                        // re757: the focused enemy's HP, when a fight runs.
                        let enemy = match &app.mode {
                            Some(Mode::Play { state, .. }) => state.practice.map(|r| {
                                // re774: whether the fight runs, who swings,
                                // the bodies beside the focus.
                                format!(
                                    "; enemy {:#010x} hp {}/{} (base max {}, scale {} %); fight {:?}, player hp {}, auto-attack {}, beside {:x?}",
                                    r.opponent.npc_id(),
                                    r.enemy_hp,
                                    r.max_hp(),
                                    r.base_max_hp(),
                                    r.hp_percent(),
                                    r.outcome,
                                    state.health.hp,
                                    state.auto_attack.is_some(),
                                    state
                                        .ambient
                                        .rounds()
                                        .iter()
                                        .flatten()
                                        .filter(|o| o.active())
                                        .map(|o| o.opponent.npc_id())
                                        .collect::<Vec<_>>()
                                )
                            }),
                            _ => None,
                        };
                        // re882: the fishing state and the rod drawn.
                        let fishing = match &app.mode {
                            Some(Mode::Play {
                                state, animation, ..
                            }) => {
                                let rod = animation.as_ref().map(|a| {
                                    (a.fishing_rod_key(), a.fishing_line_mesh().is_some())
                                });
                                format!(
                                    "; {} (rod drawn, line out) {rod:?}",
                                    state.verification_fish_note()
                                )
                            }
                            _ => String::new(),
                        };
                        self.note(format!(
                            "interior_shot={name} at {at:.2?}; {}; {}; {}{}{}{fishing}",
                            Self::lift_note(app),
                            Self::door_note(app),
                            Self::sub_area_note(app),
                            enemy.unwrap_or_default(),
                            Self::drop_note(app)
                        ));
                    }
                    Step::Camera(camera) => Self::set_camera(app, camera),
                    Step::Key(key) => {
                        // re900: Insert is pressed with Ctrl (the style
                        // switch's default key).
                        let ctrl = key == KeyCode::Insert;
                        if ctrl {
                            app.target_modifiers = winit::keyboard::ModifiersState::CONTROL;
                        }
                        app.press_key(Some(key), false, None);
                        if ctrl {
                            app.target_modifiers = winit::keyboard::ModifiersState::empty();
                        }
                        app.keys.remove(&key);
                        let menu = match &app.mode {
                            Some(Mode::Play { state, .. }) => state
                                .warp_menu()
                                .map(|m| format!("{} rows {}", m.title, m.entries.len())),
                            _ => None,
                        };
                        self.note(format!(
                            "interior_key {key:?} at {at:.2?}; warp menu {menu:?}"
                        ));
                    }
                    Step::Emote(kind) => {
                        let used = match &mut app.mode {
                            Some(Mode::Play { state, .. }) => state.verification_emote(kind),
                            _ => false,
                        };
                        self.note(format!("interior_emote {kind:?} at {at:.2?} used {used}"));
                    }
                    Step::Hold(keys, n) => {
                        if i.frame == 0 {
                            i.frame = self.frames + n;
                        }
                        if self.frames < i.frame {
                            app.keys.extend(keys.iter().copied());
                            return Ok(());
                        }
                        for key in &keys {
                            app.keys.remove(key);
                        }
                        i.frame = 0;
                        self.note(format!("interior_hold {keys:?} ended at {at:.2?}"));
                    }
                    Step::Push([x, z], n) => {
                        if i.frame == 0 {
                            i.frame = self.frames + n;
                        }
                        if self.frames < i.frame {
                            let y = match &app.mode {
                                Some(Mode::Play { state, .. }) => state.player.position.y,
                                _ => 0.,
                            };
                            Self::walk(app, Vec3::new(x, y, z), 0.3)?; // re880: stands at the point (0.05 swung about it)
                            return Ok(());
                        }
                        app.keys.remove(&KeyCode::KeyW);
                        i.frame = 0;
                        self.note(format!("interior_push ended at {at:.2?}"));
                    }
                    Step::Event(n) => {
                        // `i.frame` counts the frames this step has run
                        // (a world load pauses the walk, not the budget).
                        i.frame += 1;
                        if let Some(c) = &mut app.cutscene {
                            if !i.event_seen {
                                i.event_seen = true;
                                self.note(format!(
                                    "interior_event started {}/{} at {at:.2?}",
                                    c.request.zone, c.request.event
                                ));
                            }
                            if i.frame.is_multiple_of(30) {
                                c.key(KeyCode::Enter, false, false);
                            }
                            return Ok(());
                        }
                        if !i.event_seen && i.frame < n {
                            return Ok(());
                        }
                        self.note(format!(
                            "interior_event {} at {at:.2?} after {} frames",
                            if i.event_seen { "ended" } else { "none" },
                            i.frame
                        ));
                        i.frame = 0;
                        i.event_seen = false;
                    }
                    Step::Dice(n, stay_at) => {
                        i.frame += 1;
                        if let Some(c) = &mut app.cutscene {
                            if !i.event_seen {
                                i.event_seen = true;
                                i.dice_total = 0;
                                self.note(format!(
                                    "interior_dice started {}/{} at {at:.2?}",
                                    c.request.zone, c.request.event
                                ));
                            }
                            if let Some(d) = c.player.dialogue() {
                                if let Some(t) = dice_total(d.text) {
                                    i.dice_total = t;
                                }
                            }
                            if i.frame.is_multiple_of(30) {
                                let moves = c.player.choice().is_some_and(|ch| {
                                    ch.options.first().is_some_and(|o| o.starts_with("Shoot"))
                                });
                                if moves && i.dice_total >= stay_at {
                                    self.note(format!(
                                        "interior_dice stays on {} at {at:.2?}",
                                        i.dice_total
                                    ));
                                    c.key(KeyCode::ArrowDown, false, false);
                                    i.dice_total = 0;
                                } else if moves {
                                    self.note(format!(
                                        "interior_dice shoots on {} at {at:.2?}",
                                        i.dice_total
                                    ));
                                }
                                c.key(KeyCode::Enter, false, false);
                            }
                            return Ok(());
                        }
                        if !i.event_seen && i.frame < n {
                            return Ok(());
                        }
                        self.note(format!(
                            "interior_dice {} at {at:.2?} after {} frames",
                            if i.event_seen { "ended" } else { "none" },
                            i.frame
                        ));
                        i.frame = 0;
                        i.event_seen = false;
                    }
                    Step::Fish | Step::FishTry => {
                        let (cast, note) = match &mut app.mode {
                            Some(Mode::Play { state, .. }) => {
                                let cast = state.verification_fish_cast();
                                (cast, state.verification_fish_note())
                            }
                            _ => (false, String::new()),
                        };
                        self.note(format!("interior_fish cast {cast} at {at:.2?}; {note}"));
                        if !cast && step == Step::Fish {
                            return Err(format!("Interior fishing cast refused: {note}"));
                        }
                    }
                    Step::FishWait(n) | Step::FishPull(n) | Step::FishFight(n) => {
                        i.frame += 1;
                        let Some(Mode::Play { state, .. }) = &mut app.mode else {
                            return Err("Interior fishing lost play".into());
                        };
                        let (phase, arrow) = state.verification_fish_phase();
                        let waiting = match step {
                            Step::FishWait(_) => phase == "waiting",
                            Step::FishPull(_) => phase == "fight" && arrow == 0,
                            _ => {
                                state.verification_fish_answer();
                                phase == "fight"
                            }
                        };
                        if waiting && i.frame < n {
                            return Ok(());
                        }
                        let note = state.verification_fish_note();
                        self.note(format!(
                            "interior_{step:?} ended after {} frames; {note}",
                            i.frame
                        ));
                        i.frame = 0;
                    }
                    Step::Walk(_) => unreachable!(),
                }
                i.step += 1;
                i.began = Some(Instant::now());
                if i.step == i.steps.len() {
                    Self::set_camera(app, i.camera);
                    i.frame = self.frames;
                    i.stage = 4;
                }
            }
            3 => {
                if i.began
                    .is_some_and(|t| t.elapsed() > Duration::from_secs(30))
                {
                    return Err(format!("Interior walk stalled before waypoint {}", i.next));
                }
                // re775: a waypoint through a Mog House entrance ends there
                // (the host holds the player while the room is open).
                let inside =
                    matches!(&app.mode, Some(Mode::Play { state, .. }) if state.in_mog_house());
                if inside || Self::walk(app, i.waypoints[i.next], 0.4)? {
                    let at = match &app.mode {
                        Some(Mode::Play { state, .. }) => state.player.position,
                        _ => unreachable!(),
                    };
                    let note = Self::sub_area_note(app);
                    self.note(format!(
                        "interior_waypoint={} reached {at:.2?}; {note}",
                        i.next
                    ));
                    i.next += 1;
                    i.step += 1;
                    i.began = Some(Instant::now());
                    if i.step == i.steps.len() {
                        Self::set_camera(app, i.camera);
                        i.frame = self.frames;
                        i.stage = 4;
                    }
                }
            }
            4 if self.frames >= i.frame + 90 => {
                self.capture = Some("interior-inside.png");
                let note = Self::sub_area_note(app);
                self.note(format!("interior_inside=at the end of the walk; {note}"));
                i.stage = 5;
            }
            5 => {
                self.done = true;
                self.report("PASS")?;
            }
            _ => {}
        }
        Ok(())
    }
}

/// re751: seed registrations, gil and the main level (trusted setup).
fn seed_warps(cp: &mut world_core::authority::Checkpoint, seed: &str) -> Result<(), String> {
    use world_core::warp_network::{Key, Network};
    for item in seed.split(',').filter(|s| !s.is_empty()) {
        let (what, n) = item
            .split_once(':')
            .ok_or_else(|| format!("Warp seed {item:?} is what:number"))?;
        let n: u32 = n
            .parse()
            .map_err(|_| format!("Warp seed {item:?} is what:number"))?;
        let network = match what {
            "hp" => Some(Network::HomePoint),
            "sg" => Some(Network::SurvivalGuide),
            "op" => Some(Network::Outpost),
            _ => None,
        };
        if let Some(network) = network {
            let index = u8::try_from(n).map_err(|_| "Warp seed index")?;
            if !cp.warp_book.register(Key { network, index }) {
                return Err(format!("Warp seed {item:?} registers nothing"));
            }
            continue;
        }
        match what {
            // re882: `fish:<rod>` gives the rod and 99 Little Worms and
            // equips them (the fishing set's Range and Ammo).
            "fish" => {
                const LITTLE_WORM: u16 = 17396;
                let rod = u16::try_from(n).map_err(|_| "Fishing seed rod")?;
                for (id, count) in [(rod, 1), (LITTLE_WORM, 99)] {
                    let given = match world_core::fishing::item(id).map(|i| i.store) {
                        Some(world_core::fishing::Store::Craft) => cp.crafts.satchel.add(id, count),
                        Some(world_core::fishing::Store::Creel) => cp.fishing.creel.add(id, count),
                        _ => false,
                    };
                    if !given {
                        return Err(format!("Fishing seed cannot give item {id}"));
                    }
                }
                cp.fishing.rod = rod;
                cp.fishing.bait = LITTLE_WORM;
            }
            "gil" => {
                cp.wallet = cp.wallet.prepare();
                let mut bytes = cp.wallet.encode();
                bytes[16..20].copy_from_slice(&n.to_le_bytes());
                cp.wallet = world_core::currency::Wallet::decode(&bytes)?;
            }
            "level" => {
                // re811: above the cap-50 rules, the trusted earned-cap
                // fixture first (`mission_check`'s Gate N4 rule: 55-70; 75
                // needs Maat's fight, so a higher level stops at 70).
                let job = cp.career.main().ok_or("Warp seed level needs a job")?;
                if n > u32::from(world_core::job_content::rules_for(cp.career)?.level_cap()) {
                    let cap = [55u8, 60, 65, 70]
                        .into_iter()
                        .find(|c| u32::from(*c) >= n)
                        .unwrap_or(70);
                    let d = cp.data_mut();
                    world_core::limit_break::trusted_earned_cap(
                        &mut d.career,
                        &mut d.limit_break,
                        cap,
                    )?;
                }
                let rules = world_core::job_content::rules_for(cp.career)?;
                // re811: enough EXP for the earned caps (the 1,000 a step of
                // 200 steps stopped near 44).
                for _ in 0..4000 {
                    if cp.career.progress(job, rules)?.level >= n as u8 {
                        break;
                    }
                    cp.career.award(1000, rules)?;
                }
            }
            // re757: the session's Difficulty percent (enemy damage and
            // HP) for the run's authorities, as settings.toml sets it in
            // ordinary play (verification never reads settings). re809:
            // the seed keeps setting both HP rates to it too, as before.
            "difficulty" => {
                let n = u16::try_from(n).map_err(|_| "Warp seed difficulty")?;
                let aggression = viewer::scene_authority::session_rules().aggression();
                viewer::scene_authority::set_session_rules(
                    world_core::session_rules::Rules::new(100, 100, 100, n, 100, 100, 100)
                        .with_hp(n, n)
                        .with_aggression(aggression),
                );
            }
            // re774: `aggression:1` turns Monster aggression on for the
            // run's authorities, as settings.toml does in ordinary play.
            // re804: `past:1` grants the Pure White Feather (the [S] unlock),
            // so a walk can stand in a Shadowreign area instead of being
            // carried back to the present at Continue.
            "past" => {
                if n != 0 {
                    cp.key_items
                        .grant(world_core::key_items::KeyItem::PureWhiteFeather);
                }
            }
            // re807: `claws:N` / `wrath:N` seed the San d'Oria Crystal War
            // chain at Claws of the Griffon's (or Wrath of the Griffon's)
            // progress N, so a walk to its ??? calls the quest Orc.
            "claws" | "wrath" => {
                let quest = if what == "claws" {
                    world_core::crystal_war::CLAWS_OF_THE_GRIFFON
                } else {
                    world_core::crystal_war::WRATH_OF_THE_GRIFFON
                };
                let n = u8::try_from(n).map_err(|_| "Crystal War seed progress")?;
                *cp.wotg.quests_mut() = world_core::crystal_war::Log::verification_seed(quest, n)?;
            }
            // re813: `queen:N` seeds WotG mission 4 at status N (its gate
            // met), so a walk to the Lion Springs door plays its chain.
            "queen" => {
                let n = u8::try_from(n).map_err(|_| "Mission 4 seed status")?;
                cp.wotg = world_core::wotg::Progress::verification_seed(n)?;
            }
            // re814: `purple:N` seeds WotG mission 7 at status N, so a walk
            // to La Vaule [S]'s Reinforced Gateway plays 2 or enters the
            // battlefield against Galarhigg.
            "purple" => {
                let n = u8::try_from(n).map_err(|_| "Mission 7 seed status")?;
                cp.wotg = world_core::wotg::Progress::purple_seed(n)?;
            }
            // re816: `soa:N` seeds Seekers of Adoulin mission N current
            // (LandSandBoat's id: 3 Onward to Adoulin, 5 Heartwings and the
            // Kindhearted, 6 Pioneer Registration), so a walk plays its
            // event.
            "soa" => {
                let n = u8::try_from(n).map_err(|_| "Seekers of Adoulin seed mission")?;
                cp.soa = world_core::soa::Record::verification_seed(n)?;
            }
            // re835: `wings:MS` seeds WotG mission M (LandSandBoat's id
            // 7-13) at status S (`wings:92`: mission 10 at status 2) past
            // mission 8's gate; `adoulin:N` seeds Seekers of Adoulin mission
            // N (7 and later) past its imprimatur gates. Verification only:
            // no served chain reaches either gate.
            "wings" => {
                let n = u8::try_from(n).map_err(|_| "WotG seed mission")?;
                cp.wotg = world_core::wotg::Progress::wings_seed(n / 10, n % 10)?;
            }
            // re861: `wingstatus:N` (after `wings:M0`) sets the current
            // mission's status (mission 18's minigame bits). Verification
            // only.
            "wingstatus" => {
                let n = u8::try_from(n).map_err(|_| "WotG seed status")?;
                cp.wotg = cp.wotg.status_seed(n, &cp.key_items)?;
            }
            // re870: `wingmission:M` seeds WotG mission M (LandSandBoat's
            // id, 7-30) at status 0, as `wings:M0` for the missions past
            // 25; `wingstatus:N` then sets its status. Verification only.
            "wingmission" => {
                let n = u8::try_from(n).map_err(|_| "WotG seed mission")?;
                cp.wotg = world_core::wotg::Progress::wings_seed(n, 0)?;
            }
            // re906: `bastok:QP` (after a WotG seed) puts the Bastok route's
            // quest Q (0 Burden of Suspicion .. 6 What Price Loyalty) at
            // `Prog` P (9: available), `knot:P` Knot Quite There and
            // `beans:P` Beans Ahoy likewise (`Log::nation_seed`).
            // Verification only.
            "bastok" | "knot" | "beans" => {
                use world_core::crystal_war as cw;
                let n = u8::try_from(n).map_err(|_| "Nation quest seed")?;
                let (quest, prog) = match what {
                    "bastok" => (
                        *cw::BASTOK_ROUTE
                            .get(usize::from(n / 10))
                            .ok_or("Bastok route seed")?,
                        n % 10,
                    ),
                    "knot" => (cw::KNOT_QUITE_THERE, n),
                    _ => (cw::BEANS_AHOY, n),
                };
                let log = cp.wotg.quests().nation_seed(quest, prog)?;
                *cp.wotg.quests_mut() = log;
            }
            // re870: `petition:N` (after `wings:200`) holds N signatures of
            // mission 21's petition. Verification only.
            "petition" => {
                let n = u8::try_from(n).map_err(|_| "WotG petition seed")?;
                cp.wotg = cp.wotg.petition_seed(n, &cp.key_items)?;
            }
            // re842: `perils:N`, `haze:N`, `light:N` seed WotG mission 8
            // current (its gate not met) with Perils of the Griffon
            // accepted (1: the Orcish Warmachine Body held), In a Haze of
            // Glory at `Prog` N or Light in the Darkness at progress N, so a
            // walk plays the chain that opens the gate. Verification only.
            "perils" | "haze" | "light" => {
                use world_core::crystal_war as cw;
                let quest = match what {
                    "perils" => cw::PERILS_OF_THE_GRIFFON,
                    "haze" => cw::IN_A_HAZE_OF_GLORY,
                    _ => cw::LIGHT_IN_THE_DARKNESS,
                };
                let n = u8::try_from(n).map_err(|_| "Crystal War story seed")?;
                cp.wotg = world_core::wotg::Progress::story_seed(quest, n)?;
            }
            // re842: `hour:N` moves the world clock forward to the next
            // Vana'diel hour N (In a Haze of Glory's Rholont after 18:00).
            // re847: `valor:N` / `bonds:N` (after `haze:4`) seed The Price of
            // Valor or Bonds That Never Die (`Log::valor_seed`); `title:N`
            // earns title N (the title changers' menus). Verification only.
            "valor" | "bonds" => {
                use world_core::crystal_war as cw;
                let quest = if what == "valor" {
                    cw::THE_PRICE_OF_VALOR
                } else {
                    cw::BONDS_THAT_NEVER_DIE
                };
                let n = u8::try_from(n).map_err(|_| "Valor seed progress")?;
                let log = cp.wotg.quests().valor_seed(quest, n)?;
                *cp.wotg.quests_mut() = log;
            }
            "title" => {
                let n = u16::try_from(n).map_err(|_| "Title seed id")?;
                if !cp.titles.earn(n) {
                    return Err("Title seed earns nothing".into());
                }
            }
            "hour" => {
                use world_core::clock::{WorldClock, TICKS_PER_MINUTE};
                let minute = u64::from(cp.clock.calendar().game_minute);
                let want = u64::from(n.min(23)) * 60;
                let ahead = (want + 1440 - minute) % 1440;
                cp.clock = WorldClock::decode(cp.clock.ticks() + ahead * TICKS_PER_MINUTE)
                    .ok_or("Warp seed hour")?;
            }
            "adoulin" => {
                let n = u8::try_from(n).map_err(|_| "Seekers of Adoulin seed mission")?;
                cp.soa = world_core::soa::Record::adoulin_seed(n)?;
            }
            // re839: `coalition:N` seeds a registered pioneer at mission
            // 1-6 who has completed N coalition assignments (their
            // imprimaturs spent, the fame and bayld; the desk's stock
            // given, none held), so a walk can take and report the next
            // assignment and see the gate open. Verification only.
            "coalition" => {
                let n = u16::try_from(n).map_err(|_| "Coalition seed count")?;
                cp.soa = world_core::soa::Record::coalition_seed(n)?;
            }
            // re839: `assignment:N` (after `coalition:N`) holds coalition
            // assignment N, so a field walk meets its objective.
            // re839: `soastep:M` (after `coalition:N`) makes SoA mission M
            // current with the coalition's imprimaturs and fame kept.
            "soastep" => {
                let n = u8::try_from(n).map_err(|_| "Seekers of Adoulin step seed")?;
                cp.soa = cp.soa.mission_step_seed(n)?;
            }
            // re861: `soastatus:N` (after `soastep:M`) sets its status (2-7-1
            // at 1 or 2 with the crank). Verification only.
            "soastatus" => {
                let n = u8::try_from(n).map_err(|_| "Seekers of Adoulin status seed")?;
                cp.soa = cp.soa.mission_status_seed(n)?;
            }
            "assignment" => {
                let n = u8::try_from(n).map_err(|_| "Coalition assignment seed")?;
                cp.soa = cp.soa.assignment_seed(n)?;
            }
            // re835: `item:N` puts one of drop item N (its retail id) in
            // the bag, so a walk can hand a mission its item.
            "item" => {
                let d = world_core::inventory::drop_items::all()
                    .find(|d| u32::from(d.item as u16) == n)
                    .ok_or("Warp seed item is not an engine drop item")?;
                if !cp.inventory.add(d.item, 1) {
                    return Err("Warp seed item: no room".into());
                }
            }
            "aggression" => viewer::scene_authority::set_session_rules(
                viewer::scene_authority::session_rules().with_aggression(n != 0),
            ),
            // re819: `drops:N` sets the session's Item drop rate percent
            // (50-1000, Settings > Gameplay in ordinary play; verification
            // never reads settings), the other rates kept: at 1000 % every
            // roll of 10 % or more is certain, so a won fight's drop is
            // seen. Place it after `difficulty`, which resets the rates.
            "drops" => {
                let n = u16::try_from(n).map_err(|_| "Warp seed drops")?;
                let r = viewer::scene_authority::session_rules();
                let (shops, auction) = r.services();
                viewer::scene_authority::set_session_rules(
                    world_core::session_rules::Rules::new(
                        r.experience_percent(),
                        n,
                        r.gil_percent(),
                        r.enemy_damage_percent(),
                        r.movement_percent(),
                        r.respawn_percent(),
                        r.skill_up_percent(),
                    )
                    .with_hp(r.enemy_hp_percent(), r.nm_hp_percent())
                    .with_aggression(r.aggression())
                    .with_services(shops, auction),
                );
            }
            // re880: `movement:N` sets the session's movement speed percent
            // (50-200, Settings > Gameplay in ordinary play), the other
            // rates kept: the camera and locomotion measurements at speed.
            "movement" => {
                let n = u16::try_from(n).map_err(|_| "Warp seed movement")?;
                let r = viewer::scene_authority::session_rules();
                let (shops, auction) = r.services();
                viewer::scene_authority::set_session_rules(
                    world_core::session_rules::Rules::new(
                        r.experience_percent(),
                        r.drop_percent(),
                        r.gil_percent(),
                        r.enemy_damage_percent(),
                        n,
                        r.respawn_percent(),
                        r.skill_up_percent(),
                    )
                    .with_hp(r.enemy_hp_percent(), r.nm_hp_percent())
                    .with_aggression(r.aggression())
                    .with_services(shops, auction),
                );
            }
            // re819: `bagfree:N` fills the bag with one copy each of
            // distinct field drop items (none a West Ronfaure rabbit's)
            // until N slots stay free, so a won fight's second drop waits
            // in the treasure pool (trusted setup, as the position is).
            "bagfree" => {
                use world_core::inventory::Item;
                let free = usize::try_from(n).map_err(|_| "Warp seed bagfree")?;
                let target = cp
                    .inventory
                    .capacity()
                    .checked_sub(free)
                    .ok_or("Warp seed bagfree exceeds the bag")?;
                for d in world_core::inventory::drop_items::all() {
                    if cp.inventory.used() >= target {
                        break;
                    }
                    if matches!(d.item, Item::HareMeat | Item::RabbitHide)
                        || cp.inventory.count(d.item) > 0
                    {
                        continue;
                    }
                    cp.inventory.add(d.item, 1);
                }
                if cp.inventory.used() != target {
                    return Err(format!(
                        "Warp seed bagfree filled {} of {target} slots",
                        cp.inventory.used()
                    ));
                }
            }
            // re784: `ws:N` adopts the weapon-skill rules (and the melee
            // families they need), trains the equipped family to skill N
            // through the ordinary growth function and fills TP, so a
            // capture can use a retail weapon skill at once.
            "ws" => {
                let c = cp.career;
                let family = world_core::melee_skills::weapon(cp.inventory);
                if !cp.tactical.skills.extension_enabled() {
                    cp.tactical.skills.adopt_extension(c, true)?;
                }
                let level = world_core::melee_skills::career_level(c);
                for _ in 0..16384 {
                    if cp.tactical.skills.effective(c, family) >= n as u16 {
                        break;
                    }
                    cp.tactical.skills.train(c, family, level);
                }
                if !cp.weapon_skills.enabled() {
                    let (physical, skills) = (cp.party_battle.physical, cp.tactical.skills);
                    cp.weapon_skills.adopt(c, physical, skills, true)?;
                }
                for _ in 0..100 {
                    cp.tactical.normal_impact(true, 1, 240);
                }
                // The legacy studies follow the trained numeric skills.
                world_core::melee_skills::project_studies(cp);
            }
            _ => return Err(format!("Unknown warp seed {item:?}")),
        }
    }
    Ok(())
}

/// re907: the player's total a Boom or Bust page shows ("You shot a 4, for
/// a total of 9 on turn number 2.", "... and your total is now 7.").
fn dice_total(text: &str) -> Option<u32> {
    let at = ["for a total of ", "your total is now "]
        .iter()
        .filter_map(|k| text.rfind(k).map(|i| i + k.len()))
        .max()?;
    let digits: String = text[at..]
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    digits.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::parse;

    #[test]
    fn interior_walks_parse_and_refuse_bad_files() {
        let (s, w, c) = parse("FFXI_INTERIOR_WALK_V1\n-8,-74\n-8,-88\n-8,-90\n0,0.3,6\n").unwrap();
        assert_eq!((s, c), ([-8., -74., 30.], [0., 0.3, 6.]));
        assert_eq!(w, [[-8., -88., 30.], [-8., -90., 30.]]);
        let (_, w, _) = parse("FFXI_INTERIOR_WALK_V1\n-8,-74\n-8,-88,2.5\n0,0.3,6\n").unwrap();
        assert_eq!(w, [[-8., -88., 2.5]]);
        assert!(parse("FFXI_INTERIOR_WALK_V2\n-8,-74\n-8,-88\n0,0.3,6\n").is_err());
        assert!(parse("FFXI_INTERIOR_WALK_V1\n-8,-74\n-8,-74.1\n0,0.3,6\n").is_err());
        assert!(parse("FFXI_INTERIOR_WALK_V1\n-8,-74\n-8,-88\n0,0.3\n").is_err());
        assert!(parse("FFXI_INTERIOR_WALK_V1\n-8,-74\n0,0.3,6\n").is_err());
        assert!(parse("FFXI_INTERIOR_WALK_V1\n-8,-74\n-8,-88\n0,0.3,60\n").is_err());
    }

    #[test]
    fn door_walks_interleave_actions_with_their_points() {
        use super::{parse_steps, Step};
        let (s, steps, c) = parse_steps(
            "FFXI_INTERIOR_WALK_V1\n-8,-74\n-8,-80\ntab\ninteract\nwait,30\nshot,door-open\n-8,-88\n0,0.3,6\n",
        )
        .unwrap();
        assert_eq!((s, c), ([-8., -74., 30.], [0., 0.3, 6.]));
        assert_eq!(
            steps,
            [
                Step::Walk([-8., -80., 30.]),
                Step::Tab,
                Step::Interact,
                Step::Wait(30),
                Step::Shot("door-open".into()),
                Step::Walk([-8., -88., 30.]),
            ]
        );
        assert!(parse_steps("FFXI_INTERIOR_WALK_V1\n-8,-74\n-8,-80\nwait,0\n0,0.3,6\n").is_err());
        assert!(
            parse_steps("FFXI_INTERIOR_WALK_V1\n-8,-74\n-8,-80\nshot,../x\n0,0.3,6\n").is_err()
        );
        assert!(parse_steps("FFXI_INTERIOR_WALK_V1\ninteract\n-8,-74\n-8,-80\n0,0.3,6\n").is_err());
    }

    /// re819: the bag keys parse; an unknown key is refused.
    #[test]
    fn bag_keys_parse() {
        use super::{parse_steps, Step};
        use winit::keyboard::KeyCode;
        let (_, steps, _) =
            parse_steps("FFXI_INTERIOR_WALK_V1\n-8,-74\n-8,-80\nkey,I\nkey,O\n0,0.3,6\n").unwrap();
        assert_eq!(
            steps,
            [
                Step::Walk([-8., -80., 30.]),
                Step::Key(KeyCode::KeyI),
                Step::Key(KeyCode::KeyO),
            ]
        );
        assert!(parse_steps("FFXI_INTERIOR_WALK_V1\n-8,-74\n-8,-80\nkey,Q\n0,0.3,6\n").is_err());
    }

    #[test]
    fn held_keys_parse() {
        use super::{parse_steps, Step};
        use winit::keyboard::KeyCode;
        let (_, steps, _) = parse_steps(
            "FFXI_INTERIOR_WALK_V1\n-8,-74\n-8,-80\nhold,W+Left,90\nkey,/\nhold,D,30\n0,0.3,6\n",
        )
        .unwrap();
        assert_eq!(
            steps,
            [
                Step::Walk([-8., -80., 30.]),
                Step::Hold(vec![KeyCode::KeyW, KeyCode::ArrowLeft], 90),
                Step::Key(KeyCode::Slash),
                Step::Hold(vec![KeyCode::KeyD], 30),
            ]
        );
        for bad in ["hold,Q,30", "hold,W,0", "hold,W", "hold,W,4000"] {
            let walk = format!("FFXI_INTERIOR_WALK_V1\n-8,-74\n-8,-80\n{bad}\n0,0.3,6\n");
            assert!(parse_steps(&walk).is_err(), "{bad}");
        }
    }

    /// re907: Boom or Bust's totals read from its pages, and the `dice`
    /// step's syntax.
    #[test]
    fn dice_totals_are_read_from_the_pages() {
        use super::{dice_total, parse_steps, Step};
        assert_eq!(
            dice_total("You shot a 4, for a total of 9 on turn number 2."),
            Some(9)
        );
        assert_eq!(
            dice_total(
                "A rival makes you roll again. / Turn 1 is now a 2, and your total is now 4."
            ),
            Some(4)
        );
        assert_eq!(
            dice_total("You shot a 6, for a total of 13 on turn number 3."),
            Some(13)
        );
        assert_eq!(dice_total("Teodor: Bring it home!"), None);
        let (_, steps, _) =
            parse_steps("FFXI_INTERIOR_WALK_V1\n-8,-74\n-8,-80\ndice,30000,8\n0,0.3,6\n").unwrap();
        assert_eq!(steps, [Step::Walk([-8., -80., 30.]), Step::Dice(30000, 8)]);
        for bad in ["dice,70000,8", "dice,300", "dice,0,8"] {
            let walk = format!("FFXI_INTERIOR_WALK_V1\n-8,-74\n-8,-80\n{bad}\n0,0.3,6\n");
            assert!(parse_steps(&walk).is_err(), "{bad}");
        }
    }
}
