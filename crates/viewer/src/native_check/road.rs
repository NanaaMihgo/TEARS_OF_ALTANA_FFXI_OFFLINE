//! Native full-road check: fresh character, ordinary movement and save/Continue.
//! The input is an authored cached-motor candidate, never a retail path table.
use super::*;
use std::{collections::VecDeque, io::Read};
use world_host::connections::{Exit, Graph};
struct Leg {
    source: u64,
    population: u64,
    destination: u64,
    points: Vec<Vec3>,
    length: f32,
    exit: Exit,
}
pub(super) struct Road {
    source: u64,
    population: u64,
    destination: u64,
    points: Vec<Vec3>,
    length: f32,
    exit: Exit,
    stage: u8,
    index: usize,
    milestones: u8,
    baseline: Option<save::Snapshot>,
    saved: Option<save::Snapshot>,
    disk: Vec<u8>,
    loading_seen: bool,
    last_progress: Instant,
    last_position: Vec3,
    began: Instant,
    leg_index: usize,
    total_legs: usize,
    following: VecDeque<Leg>,
}
fn parse(bytes: &[u8]) -> Result<(u64, u64, u64, Vec<Vec3>, f32), String> {
    parse_bounded(bytes, 1500.)
}
fn parse_bounded(bytes: &[u8], max_length: f32) -> Result<(u64, u64, u64, Vec<Vec3>, f32), String> {
    if bytes.len() > 64 * 1024 {
        return Err("Road trace exceeds 64 KiB.".into());
    }
    let text = std::str::from_utf8(bytes).map_err(|_| "Road trace must be UTF-8.")?;
    let mut lines = text.lines();
    if lines.next() != Some("FFXI_WALK_ROUTE_V1") {
        return Err("Expected FFXI_WALK_ROUTE_V1.".into());
    }
    let ids: Vec<_> = lines
        .next()
        .ok_or("Missing road identities.")?
        .split('\t')
        .collect();
    if ids.len() != 3 {
        return Err("Road needs scene, population and destination fingerprints.".into());
    }
    let id = |s: &str| -> Result<u64, String> {
        if s.len() != 16 || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err("Road identities need 16 hexadecimal digits.".into());
        }
        let n = u64::from_str_radix(s, 16).map_err(|e| e.to_string())?;
        if n == 0 {
            return Err("Road identity cannot be zero.".into());
        }
        Ok(n)
    };
    let (source, population, destination) = (id(ids[0])?, id(ids[1])?, id(ids[2])?);
    if source == destination {
        return Err("Road must lead to another area.".into());
    }
    let mut points = Vec::new();
    for line in lines {
        if points.len() == 512 {
            return Err("Road needs at most 512 points.".into());
        }
        let fields: Vec<_> = line.split(',').collect();
        if fields.len() != 3 {
            return Err("Road points need x,y,z.".into());
        }
        let fields = fields
            .iter()
            .map(|s| s.parse::<f32>().map_err(|e| e.to_string()))
            .collect::<Result<Vec<_>, _>>()?;
        let p = Vec3::new(fields[0], fields[1], fields[2]);
        if !p.is_finite() || p.abs().max_element() > 1_000_000. {
            return Err("Road points must be finite and bounded.".into());
        }
        points.push(p);
    }
    if points.len() < 2 {
        return Err("Road needs at least two points.".into());
    }
    let mut length = 0.;
    for pair in points.windows(2) {
        let span = pair[0].xz().distance(pair[1].xz());
        if !(0.05..=12.).contains(&span) || (pair[0].y - pair[1].y).abs() > 8. {
            return Err(
                "Road segments must be short and nonzero with bounded height changes.".into(),
            );
        }
        length += span;
    }
    if length > max_length {
        return Err(format!(
            "Native road candidate exceeds {max_length} metres."
        ));
    }
    Ok((source, population, destination, points, length))
}
fn journey_paths(bytes: &[u8], parent: &Path) -> Result<Vec<std::path::PathBuf>, String> {
    if bytes.len() > 32 * 1024 {
        return Err("Journey manifest exceeds 32 KiB.".into());
    }
    let text = std::str::from_utf8(bytes).map_err(|_| "Journey manifest must be UTF-8.")?;
    let mut lines = text.lines();
    if lines.next() != Some("FFXI_WALK_JOURNEY_V1") {
        return Err("Expected FFXI_WALK_JOURNEY_V1.".into());
    }
    let mut paths = Vec::new();
    for line in lines {
        if paths.len() == 8
            || line.is_empty()
            || line.len() > 4096
            || line.chars().any(char::is_control)
        {
            return Err("Journey needs 2–8 nonempty bounded road paths without controls.".into());
        }
        let path = Path::new(line);
        paths.push(if path.is_absolute() {
            path.to_path_buf()
        } else {
            parent.join(path)
        });
    }
    if paths.len() < 2 {
        return Err("Journey needs at least two connected roads.".into());
    }
    Ok(paths)
}
fn linked_exit(graph: &Graph, source: u64, destination: u64, end: Vec3) -> Result<Exit, String> {
    let links = graph
        .edges()
        .iter()
        .copied()
        .filter(|e| e.source() == source && e.destination() == destination)
        .filter(|e| {
            let (p, out) = e.map_hint();
            end.xz().distance(p.xz()) < 5. && e.crossed(end, p + out)
        })
        .collect::<Vec<_>>();
    match links.as_slice() {
        [exit] => Ok(*exit),
        _ => Err("Road endpoint needs one matching nearby configured exit.".into()),
    }
}
fn read_road(path: &Path, max_length: f32, graph: &Graph) -> Result<Leg, String> {
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .map_err(|e| e.to_string())?
        .take(64 * 1024 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    let (source, population, destination, points, length) = if max_length == 1500. {
        parse(&bytes)?
    } else {
        parse_bounded(&bytes, max_length)?
    };
    let exit = linked_exit(graph, source, destination, *points.last().unwrap())?;
    Ok(Leg {
        source,
        population,
        destination,
        points,
        length,
        exit,
    })
}
fn follows(previous: &Leg, next: &Leg) -> Result<(), String> {
    let arrival = previous.exit.arrival_hint().0;
    if next.source != previous.destination
        || next.points[0].xz().distance(arrival.xz()) > 0.02
        || (next.points[0].y - arrival.y).abs() > 1.
    {
        return Err(
            "Journey roads must continue from the prior configured arrival, without repositioning."
                .into(),
        );
    }
    Ok(())
}
fn road_milestone(index: usize, point_count: usize, milestones: u8) -> Option<(u8, &'static str)> {
    if index == point_count {
        Some((8, "road-exit.png"))
    } else if index >= point_count / 2 && milestones & 2 == 0 {
        Some((2, "road-half-saved.png"))
    } else if index >= point_count * 3 / 4 && milestones & 4 == 0 {
        Some((4, "road-three-quarter.png"))
    } else if index >= point_count / 4 && milestones & 1 == 0 {
        Some((1, "road-quarter.png"))
    } else {
        None
    }
}
impl Check {
    pub fn enable_journey(
        &mut self,
        choices: &[crate::world_menu::Choice],
        graph: &Graph,
        path: &Path,
    ) -> Result<(), String> {
        let mut bytes = Vec::new();
        std::fs::File::open(path)
            .map_err(|e| e.to_string())?
            .take(32 * 1024 + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
        let paths = journey_paths(&bytes, path.parent().unwrap_or(Path::new(".")))?;
        let legs = paths
            .iter()
            .map(|path| read_road(path, 3000., graph))
            .collect::<Result<Vec<_>, _>>()?;
        for pair in legs.windows(2) {
            follows(&pair[0], &pair[1])?;
        }
        let length = legs.iter().map(|leg| leg.length).sum::<f32>();
        if length > 6000. {
            return Err("Journey exceeds six kilometres.".into());
        }
        for leg in &legs {
            let choice = choices
                .iter()
                .find(|c| {
                    asset_cache::bundle::ExplorationBundle::zone_hint(Path::new(&c.path)).ok()
                        == Some(leg.source)
                })
                .ok_or("Journey source is absent from the catalog.")?;
            let paths = choice
                .area_paths()
                .ok_or("Journey requires actual-area content.")?;
            let area = asset_cache::area::read(Path::new(&paths.population))?;
            if area.binding().scene != leg.source || area.identity() != leg.population {
                return Err("Journey population differs from its catalog binding.".into());
            }
            if !choices.iter().any(|c| {
                asset_cache::bundle::ExplorationBundle::zone_hint(Path::new(&c.path)).ok()
                    == Some(leg.destination)
            }) {
                return Err("Journey destination is absent from the catalog.".into());
            }
        }
        // The first leg retains the ordinary normal-spawn/character-creation gate.
        self.enable_road_bounded(choices, graph, &paths[0], 3000.)?;
        let road = self.road.as_mut().unwrap();
        road.total_legs = legs.len();
        road.following = legs.into_iter().skip(1).collect();
        self.note(format!("journey_candidate=legs={} length={length:.3}m; one ordinary character, consecutive configured arrivals, no seeded save or repositioning", paths.len()));
        Ok(())
    }
    pub fn road_timeout_seconds(&self) -> u64 {
        if self.road.as_ref().is_some_and(|r| r.total_legs > 1) {
            1800
        } else {
            480
        }
    }
    pub fn road_capture_name(&self, name: &str) -> String {
        match &self.road {
            Some(road) if road.total_legs > 1 && name.starts_with("road-") => {
                format!("journey-leg{}-{name}", road.leg_index)
            }
            _ => name.to_owned(),
        }
    }
    pub fn enable_road(
        &mut self,
        choices: &[crate::world_menu::Choice],
        graph: &Graph,
        path: &Path,
    ) -> Result<(), String> {
        self.enable_road_bounded(choices, graph, path, 1500.)
    }
    fn enable_road_bounded(
        &mut self,
        choices: &[crate::world_menu::Choice],
        graph: &Graph,
        path: &Path,
        max_length: f32,
    ) -> Result<(), String> {
        let Leg {
            source,
            population,
            destination,
            points,
            length,
            exit,
        } = read_road(path, max_length, graph)?;
        let first = choices.first().ok_or("Road check needs a catalog.")?;
        let bundle = asset_cache::bundle::ExplorationBundle::read(Path::new(&first.path))?;
        let paths = first
            .area_paths()
            .ok_or("Road check needs actual-area content.")?;
        let authority = crate::area_scene::Content::read(
            &paths,
            bundle.creature.as_ref(),
            Some(&bundle.character),
        )?
        .authority(&bundle.terrain, bundle.zone)?;
        if bundle.zone != source
            || authority.state().area.as_ref().map(|a| a.identity()) != Some(population)
            || authority.state().player.position.distance(points[0]) > 0.02
        {
            return Err(
                "Road candidate does not start at the actual area's normal spawn/population."
                    .into(),
            );
        }
        if !choices.iter().any(|c| {
            asset_cache::bundle::ExplorationBundle::zone_hint(Path::new(&c.path)).ok()
                == Some(destination)
        }) {
            return Err("Road destination is absent from the catalog.".into());
        }
        self.road = Some(Road {
            source,
            population,
            destination,
            points,
            length,
            exit,
            stage: 0,
            index: 1,
            milestones: 0,
            baseline: None,
            saved: None,
            disk: Vec::new(),
            loading_seen: false,
            last_progress: Instant::now(),
            last_position: Vec3::ZERO,
            began: Instant::now(),
            leg_index: 1,
            total_legs: 1,
            following: VecDeque::new(),
        });
        self.note(format!("road_candidate=source={source:016x} population={population:016x} destination={destination:016x} length={length:.3}m; fresh ordinary character, no seed save/pose/resource injection"));
        Ok(())
    }
    pub(super) fn advance_road(&mut self, app: &mut App, road: &mut Road) -> Result<(), String> {
        if self.capture.is_some() || !app.focused || !app.drawable {
            return Ok(());
        }
        if road.stage == 35 && app.loading.is_some() && !road.loading_seen {
            if !matches!(
                app.travel_modal(),
                Some(ui::game::Modal::AreaLoading { failed: false, .. })
            ) {
                return Err("Home return skipped its loading screen".into());
            }
            road.loading_seen = true;
            self.capture = Some("home-loading.png");
            return Ok(());
        }
        if road.stage == 8 && app.loading.is_some() && !road.loading_seen {
            if !matches!(
                app.travel_modal(),
                Some(ui::game::Modal::AreaLoading { failed: false, .. })
            ) {
                return Err("Full road crossing did not show its loading screen.".into());
            }
            road.loading_seen = true;
            self.capture = Some("road-loading.png");
            self.note("road_loading=normal spawn-to-exit walking created the live permit and opaque area loading screen".into());
            return Ok(());
        }
        if app.world_busy() {
            return Ok(());
        }
        if app.worlds.as_ref().is_some_and(|m| m.error.is_some()) {
            return Err(format!(
                "Road crossing failed: {:?}",
                app.worlds.as_ref().unwrap().error
            ));
        }
        let Some(Mode::Play {
            state,
            session,
            save,
            local_map,
            ..
        }) = &app.mode
        else {
            return Err("Road check lost world mode.".into());
        };
        if session.pending() || state.storage_pending() {
            return Ok(());
        }
        if road.stage == 0 {
            app.press_key(None, false, Some("RoadWalker"));
            Self::key(app, KeyCode::Enter)?;
            road.stage = 1;
            return Ok(());
        }
        if !session.playing {
            return if road.stage == 1 {
                Ok(())
            } else {
                Err("Road character left play.".into())
            };
        }
        if road.stage >= 30 {
            return self.advance_home_return(app, road);
        }
        let now = state.snapshot(save.zone);
        if road.stage == 1 {
            if save.zone != road.source
                || state.player.position.distance(road.points[0]) > 0.02
                || (road.leg_index == 1 && now.walked != 0.)
                || state.area.as_ref().map(|a| a.identity()) != Some(road.population)
                || (road.leg_index == 1 && state.save_path().is_some_and(|p| p.exists()))
            {
                return Err(
                    "Fresh road character did not begin at its untouched normal spawn.".into(),
                );
            }
            let destination = app
                .worlds
                .as_ref()
                .unwrap()
                .choices
                .iter()
                .find(|c| {
                    asset_cache::bundle::ExplorationBundle::zone_hint(Path::new(&c.path)).ok()
                        == Some(road.destination)
                })
                .unwrap()
                .name
                .clone();
            if !local_map.exit_is_visible(&destination) {
                if road.began.elapsed() > Duration::from_secs(12) {
                    return Err(format!(
                        "Road exit bearing is not visible: {:?}",
                        local_map.legend_lines()
                    ));
                }
                if local_map.center().is_some()
                    && local_map
                        .legend_lines()
                        .join(" ")
                        .contains("Purple Area exits")
                {
                    Self::key(app, KeyCode::BracketRight)?;
                }
                return Ok(());
            }
            Self::boundary_area(app)?;
            if save.zone == world_host::home_point::SOUTHERN_SAN_DORIA && road.leg_index == 1 {
                Self::verify_home_camera(state)?;
            }
            road.baseline = Some(now.clone());
            road.last_position = state.player.position;
            road.last_progress = Instant::now();
            road.stage = 2;
            self.capture = Some("road-spawn.png");
            self.note(format!("road_spawn=leg{}/{} at {:?}; visible exit bearing to {destination}; original map frame/font",road.leg_index,road.total_legs,now.position));
            return Ok(());
        }
        if now.motion == world_core::falling::Motion::Recovering || now.health.hp == 0 {
            return Err(format!(
                "Road recovered or died at waypoint{} {:?}",
                road.index, now.position
            ));
        }
        Self::boundary_character(state, road.baseline.as_ref().unwrap())?;
        if self.last_report.elapsed() >= Duration::from_secs(5) {
            self.last_report = Instant::now();
            self.note(format!(
                "road_progress=stage{} waypoint{}/{} zone{:016x} position{:?} walked{:.3}m tick{}",
                road.stage,
                road.index,
                road.points.len(),
                save.zone,
                now.position,
                now.walked,
                state.clock.ticks()
            ));
            self.report("RUNNING")?;
        }
        if road.stage >= 20 {
            return self.advance_town_shop(app, road);
        }
        if road.stage == 2 {
            if save.zone != road.source {
                return Err("Road changed area before its endpoint.".into());
            }
            let position = state.player.position;
            if position.distance(road.last_position) > 0.2 {
                road.last_position = position;
                road.last_progress = Instant::now();
            }
            if road.last_progress.elapsed() > Duration::from_secs(15) {
                return Err(format!(
                    "Road walking blocked at waypoint{} target{:?} position{position:?}",
                    road.index, road.points[road.index]
                ));
            }
            let target = road.points[road.index];
            if position.xz().distance(target.xz()) < 0.12
                && !state.player.motion.airborne()
                && (position.y - target.y).abs() < 1.
            {
                app.keys.remove(&KeyCode::KeyW);
                road.index += 1;
                let Some((flag, capture)) =
                    road_milestone(road.index, road.points.len(), road.milestones)
                else {
                    return Ok(());
                };
                road.milestones |= flag;
                Self::key(app, KeyCode::KeyP)?;
                if flag == 2 {
                    Self::key(app, KeyCode::F5)?;
                    let Mode::Play { state, save, .. } = app.mode.as_ref().unwrap() else {
                        unreachable!()
                    };
                    road.saved = Some(state.saved_record(save)?);
                    road.disk =
                        std::fs::read(state.save_path().ok_or("Road midpoint save has no path.")?)
                            .map_err(|e| e.to_string())?;
                    road.stage = 3;
                    if road.total_legs > 1 {
                        self.retain_area_journal(
                            state,
                            &format!("journey-leg{}-midpoint.journeys", road.leg_index),
                        )?;
                    }
                    self.note(format!(
                        "road_midpoint_save=ordinary paused save at {:?}, walked{:.3}m",
                        state.player.position, state.player.distance_walked
                    ));
                } else {
                    road.stage = if flag == 8 { 7 } else { 6 };
                }
                self.capture = Some(capture);
            } else {
                let Mode::Play { state, .. } = app.mode.as_mut().unwrap() else {
                    unreachable!()
                };
                let delta = target - state.player.position;
                state.yaw = (-delta.x).atan2(-delta.z);
                Self::key(app, KeyCode::KeyW)?;
            }
        } else if road.stage == 3 {
            self.reconnect_entry(app)?;
            Self::key(app, KeyCode::F9)?;
            let Mode::Play { state, .. } = app.mode.as_ref().unwrap() else {
                unreachable!()
            };
            if state.snapshot(road.source) != road.saved.clone().unwrap()
                || std::fs::read(state.save_path().unwrap()).map_err(|e| e.to_string())?
                    != road.disk
            {
                return Err("Full-road midpoint Continue changed the checkpoint/disk.".into());
            }
            self.capture = Some("road-half-continued.png");
            road.stage = 6;
            self.note("road_midpoint_continue=exact saved checkpoint restored through fresh worker; journal bytes unchanged; Continue resumes live play".into());
        } else if road.stage == 6 {
            if state.editing() {
                return Err(format!(
                    "Road cannot resume: paused={} menu={} editing={}",
                    state.paused,
                    state.pause_menu_open(),
                    state.editing()
                ));
            }
            // Continue restores the durable checkpoint into live play. Pause is
            // a session control, not a saved field; only toggle when paused.
            if state.paused {
                Self::key(app, KeyCode::KeyP)?;
            }
            let Mode::Play { state, .. } = app.mode.as_ref().unwrap() else {
                unreachable!()
            };
            if state.paused {
                return Err(format!(
                    "Road resume input left host paused: menu={} editing={}",
                    state.pause_menu_open(),
                    state.editing()
                ));
            }
            self.note(format!(
                "road_resume=live host at waypoint{} tick{}",
                road.index,
                state.clock.ticks()
            ));
            road.last_progress = Instant::now();
            road.stage = 2;
        } else if road.stage == 7 {
            if now.walked - road.baseline.as_ref().unwrap().walked < road.length * 0.95 {
                return Err("Road route did not genuinely walk its full length.".into());
            }
            Self::key(app, KeyCode::KeyP)?;
            road.stage = 8;
            self.note(format!("road_endpoint=all{}waypoints reached through actual host walking; {:.3}m walked; next ordinary outward input crosses",road.points.len(),now.walked));
        } else if road.stage == 8 && save.zone == road.source {
            let (position, outward) = road.exit.map_hint();
            Self::walk(app, position + outward, 0.08)?;
        } else if road.stage == 8 && save.zone == road.destination {
            if !road.loading_seen
                || state.pending_exit().is_some()
                || !app.keys.is_empty()
                || app.autorun
            {
                return Err("Road arrival skipped loading or retained input/permit.".into());
            }
            let hint = road.exit.arrival_hint().0;
            if state.player.position.xz().distance(hint.xz()) > 0.01 {
                return Err("Full road loaded the wrong entrance.".into());
            }
            Self::boundary_area(app)?;
            road.saved = Some(state.saved_record(save)?);
            road.disk = std::fs::read(state.save_path().unwrap()).map_err(|e| e.to_string())?;
            self.capture = Some("road-arrival.png");
            road.stage = 9;
            if road.total_legs > 1 {
                self.retain_area_journal(
                    state,
                    &format!("journey-leg{}-arrival.journeys", road.leg_index),
                )?;
            }
            self.note(format!("road_arrival=full normal-spawn route entered configured destination at {:?}; actual population/render actors and shared resources intact",state.player.position));
        } else if road.stage == 9 {
            self.reconnect_entry(app)?;
            Self::key(app, KeyCode::F9)?;
            let Mode::Play { state, .. } = app.mode.as_ref().unwrap() else {
                unreachable!()
            };
            if state.snapshot(road.destination) != road.saved.clone().unwrap()
                || std::fs::read(state.save_path().unwrap()).map_err(|e| e.to_string())?
                    != road.disk
            {
                return Err("Full-road arrival Continue changed the saved state/disk.".into());
            }
            self.capture = Some("road-continued.png");
            road.stage = 10;
            self.note("road_continue=exact destination checkpoint and unchanged visited-world journal restored through fresh worker".into());
        } else if road.stage == 10 {
            self.note(format!(
                "journey_leg_complete={}/{} source={:016x} destination={:016x}",
                road.leg_index, road.total_legs, road.source, road.destination
            ));
            if road.leg_index == 1 && std::env::var("FFXI_VERIFY_HOME_RETURN").as_deref() == Ok("1")
            {
                road.stage = 30;
                road.index = 1;
                road.began = Instant::now();
                road.loading_seen = false;
                self.note("home_return=walk onward to camp, lose an ordinary encounter, save/Continue defeated, then request nation home".into());
                return Ok(());
            }
            if let Some(next) = road.following.pop_front() {
                road.source = next.source;
                road.population = next.population;
                road.destination = next.destination;
                road.points = next.points;
                road.length = next.length;
                road.exit = next.exit;
                road.stage = 1;
                road.index = 1;
                road.milestones = 0;
                road.baseline = None;
                road.saved = None;
                road.disk.clear();
                road.loading_seen = false;
                road.last_progress = Instant::now();
                road.last_position = Vec3::ZERO;
                road.began = Instant::now();
                road.leg_index += 1;
                if !app.show_map {
                    Self::key(app, KeyCode::F2)?;
                }
                self.note(format!("journey_next=leg{} source={:016x} population={:016x} destination={:016x} length={:.3}m; continue from the actual preceding arrival", road.leg_index, road.source, road.population, road.destination, road.length));
                return Ok(());
            }
            if std::env::var("FFXI_VERIFY_TOWN_SHOP").as_deref() == Ok("1") {
                road.stage = 20;
                road.began = Instant::now();
                self.note(
                    "town_shop=approach the explicit merchant after the completed walking journey"
                        .into(),
                );
            } else {
                self.done = true;
                self.phase = Phase::Done;
                self.report("PASS")?;
            }
        }
        Ok(())
    }
    fn verify_home_camera(state: &crate::play::PlayState) -> Result<(), String> {
        let (_, eye) = state.camera(16. / 9.);
        if eye.distance(state.player.position + Vec3::Y * 1.15) < 5.9 {
            return Err("Town entry camera is obstructed; expected checked six-metre orbit".into());
        }
        Ok(())
    }
    fn advance_home_return(&mut self, app: &mut App, road: &mut Road) -> Result<(), String> {
        if road.stage >= 44 {
            return self.advance_home_storage(app, road);
        }
        if road.began.elapsed() > Duration::from_secs(180) {
            return Err(format!("Home return stalled at stage{}", road.stage));
        }
        let Mode::Play { state, save, .. } = app.mode.as_ref().unwrap() else {
            return Err("Home return lost play".into());
        };
        match road.stage {
            30 => {
                let leg = road
                    .following
                    .front()
                    .ok_or("Home check needs the camp walking route")?;
                let camp = leg
                    .points
                    .iter()
                    .enumerate()
                    .min_by(|(_, a), (_, b)| {
                        a.distance_squared(state.spawn)
                            .total_cmp(&b.distance_squared(state.spawn))
                    })
                    .unwrap()
                    .0;
                if road.index > camp {
                    road.stage = 31;
                    return Ok(());
                }
                if Self::walk(app, leg.points[road.index], 0.15)? {
                    road.index += 1;
                }
            }
            31 => {
                let moving = state.moving;
                if Self::walk(app, Self::npc(app, 0x01064007)?, 1.6)? && !moving {
                    Self::area_target(app, 0x01064007)?;
                    Self::key(app, KeyCode::KeyC)?;
                    // Opening/closing the ordinary game menu cancels auto-attack.
                    // The encounter resumes with no player strikes, allowing defeat.
                    Self::key(app, KeyCode::Escape)?;
                    Self::key(app, KeyCode::Escape)?;
                    let Mode::Play { state, .. } = app.mode.as_ref().unwrap() else {
                        unreachable!()
                    };
                    if state.auto_attack.is_some()
                        || state.practice.is_none_or(|r| !r.active())
                        || state.paused
                    {
                        return Err(
                            "Home check did not resume a real encounter without auto-attack".into(),
                        );
                    }
                    self.capture = Some("home-encounter.png");
                    road.stage = 32;
                }
            }
            32 if state.health.hp == 0
                && matches!(&app.mode, Some(Mode::Play { animation: Some(a), .. }) if a.downed_settled()) =>
            {
                if state
                    .practice
                    .is_none_or(|r| r.outcome != world_core::practice::Outcome::Lost)
                {
                    return Err("Home check requires actual defeat".into());
                }
                Self::key(app, KeyCode::KeyP)?;
                Self::key(app, KeyCode::F5)?;
                let Mode::Play { state, save, .. } = app.mode.as_ref().unwrap() else {
                    unreachable!()
                };
                road.saved = Some(state.saved_record(save)?);
                road.disk = std::fs::read(state.save_path().unwrap()).map_err(|e| e.to_string())?;
                self.retain_area_journal(state, "home-defeated.journeys")?;
                self.capture = Some("home-defeated.png");
                road.stage = 33;
            }
            32 => {}
            33 => {
                self.reconnect_entry(app)?;
                Self::key(app, KeyCode::F9)?;
                let Mode::Play { state, save, .. } = app.mode.as_ref().unwrap() else {
                    unreachable!()
                };
                if state.snapshot(save.zone) != road.saved.clone().unwrap()
                    || std::fs::read(state.save_path().unwrap()).map_err(|e| e.to_string())?
                        != road.disk
                {
                    return Err("Defeated Continue changed checkpoint".into());
                }
                self.capture = Some("home-defeated-continued.png");
                road.stage = 34;
            }
            34 => {
                Self::key(app, KeyCode::KeyR)?;
                road.stage = 35;
            }
            35 if save.zone == world_host::home_point::SOUTHERN_SAN_DORIA => {
                let before = road.saved.clone().unwrap();
                let now = state.snapshot(save.zone);
                if !road.loading_seen
                    || now.health.hp != state.resource_caps().hp
                    || now.magic.mana != state.resource_caps().mp
                    || now.position != world_host::home_point::POSITION
                    || now.inventory != before.inventory
                    || now.wallet != before.wallet
                    || now.career != before.career
                    || now.progression != before.progression
                    || now.practice.is_some()
                    || state.pending_home().is_some()
                {
                    return Err(
                        "Home return changed earned state, missed recovery or skipped loading"
                            .into(),
                    );
                }
                Self::boundary_area(app)?;
                Self::verify_home_camera(state)?;
                road.saved = Some(state.saved_record(save)?);
                road.disk = std::fs::read(state.save_path().unwrap()).map_err(|e| e.to_string())?;
                self.retain_area_journal(state, "home-returned.journeys")?;
                self.capture = Some("home-returned.png");
                road.stage = 36;
            }
            35 => {}
            36 => {
                self.reconnect_entry(app)?;
                Self::key(app, KeyCode::F9)?;
                let Mode::Play { state, save, .. } = app.mode.as_ref().unwrap() else {
                    unreachable!()
                };
                if state.snapshot(save.zone) != road.saved.clone().unwrap()
                    || std::fs::read(state.save_path().unwrap()).map_err(|e| e.to_string())?
                        != road.disk
                {
                    return Err("Home Continue changed committed recovery".into());
                }
                self.capture = Some("home-continued.png");
                road.stage = 37;
            }
            37 if std::env::var("FFXI_VERIFY_HOME_JOBS").as_deref() == Ok("1") => {
                road.baseline = Some(state.snapshot(save.zone));
                road.index = 0;
                if state.paused {
                    Self::key(app, KeyCode::KeyP)?;
                }
                Self::key(app, KeyCode::KeyK)?;
                road.stage = 38;
            }
            38 => {
                Self::area_ui_hit(app, ui::game::Hit::ChooseJob(road.index as u8))?;
                road.stage = 39;
            }
            39 => {
                let job = world_core::jobs::Job::ALL[road.index];
                road.saved = Some(state.snapshot(save.zone));
                if state.career.main() != Some(job) {
                    Self::area_ui_hit(app, ui::game::Hit::ChangeJob(road.index as u8))?;
                }
                road.stage = 40;
            }
            40 => {
                let job = world_core::jobs::Job::ALL[road.index];
                let before = road.saved.clone().unwrap();
                let now = state.snapshot(save.zone);
                let rules = world_core::job_content::rules_for(now.career)?;
                if now.career.main() != Some(job)
                    || now.inventory.stacks != before.inventory.stacks
                    || now.wallet != before.wallet
                    || now.progression != before.progression
                    || now.health.hp != before.health.hp.min(state.resource_caps().hp)
                    || now.magic.mana != before.magic.mana.min(state.resource_caps().mp)
                {
                    return Err(
                        "Home job switch granted items/resources or lost earned state".into(),
                    );
                }
                for tracked in world_core::jobs::Job::ALL {
                    if now.career.progress(tracked, rules)?
                        != road
                            .baseline
                            .as_ref()
                            .unwrap()
                            .career
                            .progress(tracked, rules)?
                    {
                        return Err("Home job switch changed earned EXP".into());
                    }
                }
                self.capture = Some(
                    [
                        "home-jobs-warrior.png",
                        "home-jobs-monk.png",
                        "home-jobs-white-mage.png",
                        "home-jobs-black-mage.png",
                        "home-jobs-red-mage.png",
                        "home-jobs-thief.png",
                    ][road.index],
                );
                road.index += 1;
                road.stage = if road.index < 6 { 38 } else { 41 };
            }
            41 => {
                Self::key(app, KeyCode::Escape)?;
                Self::key(app, KeyCode::KeyP)?;
                Self::key(app, KeyCode::F5)?;
                let Mode::Play { state, save, .. } = app.mode.as_ref().unwrap() else {
                    unreachable!()
                };
                road.saved = Some(state.saved_record(save)?);
                road.disk = std::fs::read(state.save_path().unwrap()).map_err(|e| e.to_string())?;
                self.retain_area_journal(state, "home-jobs.journeys")?;
                road.stage = 42;
            }
            42 => {
                self.reconnect_entry(app)?;
                Self::key(app, KeyCode::F9)?;
                let Mode::Play { state, save, .. } = app.mode.as_ref().unwrap() else {
                    unreachable!()
                };
                if state.snapshot(save.zone) != road.saved.clone().unwrap()
                    || std::fs::read(state.save_path().unwrap()).map_err(|e| e.to_string())?
                        != road.disk
                {
                    return Err("Home job Continue changed saved state".into());
                }
                self.capture = Some("home-jobs-continued.png");
                road.stage = 43;
            }
            43 if std::env::var("FFXI_VERIFY_HOME_STORAGE").as_deref() == Ok("1") => {
                if state.paused {
                    Self::key(app, KeyCode::KeyP)?;
                }
                Self::key(app, KeyCode::KeyI)?;
                road.stage = 44;
            }
            43 => {
                self.note("home_jobs=all six jobs selected through painted controls; preserved earned EXP/bag/gil; clamped HP/MP without refills; exact saved Continue; no grants or injection".into());
                self.done = true;
                self.phase = Phase::Done;
                self.report("PASS")?;
            }
            37 => {
                self.note("home_return=ordinary camp walking/encounter/defeat; exact defeated save/Continue; R caused loading; full HP/MP in town; unchanged EXP/items/gil; exact committed Continue; no state injection".into());
                self.done = true;
                self.phase = Phase::Done;
                self.report("PASS")?;
            }
            _ => return Err("Unknown home return stage".into()),
        }
        Ok(())
    }
    fn advance_home_storage(&mut self, app: &mut App, road: &mut Road) -> Result<(), String> {
        use ui::game::Hit;
        use world_core::inventory::Item;
        let Mode::Play { state, save, .. } = app.mode.as_ref().unwrap() else {
            return Err("Storage check lost play".into());
        };
        if road.began.elapsed() > Duration::from_secs(180) {
            return Err("Home storage check timed out".into());
        }
        match road.stage {
            44 | 53 => {
                Self::area_ui_hit(app, Hit::InventoryStorage)?;
                road.stage += 1;
            }
            45 => {
                Self::area_ui_hit(app, Hit::StorageChoose(Item::OnionSword as u32))?;
                road.stage = 46;
            }
            46 | 49 | 56 | 58 => {
                Self::area_ui_hit(app, Hit::StorageTransfer)?;
                road.stage += 1;
            }
            47 => {
                let now = state.snapshot(save.zone);
                if now.storage.count(Item::OnionSword) != 1
                    || now.inventory.count(Item::OnionSword) != 0
                {
                    return Err("Weapon deposit lost/duplicated ownership".into());
                }
                self.capture = Some("home-storage-weapon.png");
                Self::area_ui_hit(app, Hit::StorageChoose(Item::TrainingSalve as u32))?;
                road.stage = 48;
            }
            48 => {
                Self::area_ui_hit(app, Hit::StorageQuantity(true))?;
                road.stage = 49;
            }
            50 => {
                let now = state.snapshot(save.zone);
                if now.storage.count(Item::TrainingSalve) != 2
                    || now.inventory.count(Item::TrainingSalve) != 1
                {
                    return Err("Quantity deposit did not conserve items".into());
                }
                self.capture = Some("home-storage-deposited.png");
                road.stage = 51;
            }
            51 | 60 => {
                Self::key(app, KeyCode::Escape)?;
                Self::key(app, KeyCode::KeyI)?;
                Self::key(app, KeyCode::KeyP)?;
                Self::key(app, KeyCode::F5)?;
                let Mode::Play { state, save, .. } = app.mode.as_ref().unwrap() else {
                    unreachable!()
                };
                road.saved = Some(state.saved_record(save)?);
                road.disk = std::fs::read(state.save_path().unwrap()).map_err(|e| e.to_string())?;
                if road.disk[8..12] != 26u32.to_le_bytes() {
                    return Err("Storage did not upgrade journal format".into());
                }
                self.retain_area_journal(
                    state,
                    if road.stage == 51 {
                        "home-storage-deposited.journeys"
                    } else {
                        "home-storage-withdrawn.journeys"
                    },
                )?;
                road.stage += 1;
            }
            52 | 61 => {
                self.reconnect_entry(app)?;
                Self::key(app, KeyCode::F9)?;
                let Mode::Play { state, save, .. } = app.mode.as_ref().unwrap() else {
                    unreachable!()
                };
                if state.snapshot(save.zone) != road.saved.clone().unwrap()
                    || std::fs::read(state.save_path().unwrap()).map_err(|e| e.to_string())?
                        != road.disk
                {
                    return Err("Storage Continue changed saved items".into());
                }
                if road.stage == 52 {
                    self.capture = Some("home-storage-continued.png");
                    if state.paused {
                        Self::key(app, KeyCode::KeyP)?;
                    }
                    Self::key(app, KeyCode::KeyI)?;
                    road.stage = 53;
                } else {
                    self.capture = Some("home-storage-withdrawn-continued.png");
                    road.stage = 62;
                }
            }
            54 => {
                Self::area_ui_hit(app, Hit::StorageTab(false))?;
                road.stage = 55;
            }
            55 => {
                Self::area_ui_hit(app, Hit::StorageChoose(Item::TrainingSalve as u32))?;
                road.stage = 56;
            }
            57 => {
                let now = state.snapshot(save.zone);
                if now.storage.count(Item::TrainingSalve) != 1
                    || now.inventory.count(Item::TrainingSalve) != 2
                {
                    return Err("Partial withdrawal did not conserve items".into());
                }
                Self::area_ui_hit(app, Hit::StorageChoose(Item::OnionSword as u32))?;
                road.stage = 58;
            }
            59 => {
                let now = state.snapshot(save.zone);
                if now.storage.count(Item::OnionSword) != 0
                    || now.inventory.count(Item::OnionSword) != 1
                {
                    return Err("Weapon withdrawal lost/duplicated ownership".into());
                }
                self.capture = Some("home-storage-withdrawn.png");
                road.stage = 60;
            }
            62 => {
                self.note("home_storage=normal home arrival; all six job controls; unequipped weapon and quantity deposit; saved format upgrade; exact Continue; partial and weapon withdrawal; exact Continue again; no grants/injection".into());
                self.done = true;
                self.phase = Phase::Done;
                self.report("PASS")?;
            }
            _ => return Err("Unknown home storage stage".into()),
        }
        Ok(())
    }
    fn advance_town_shop(&mut self, app: &mut App, road: &mut Road) -> Result<(), String> {
        use ui::game::{Hit, Modal};
        if road.began.elapsed() > Duration::from_secs(45) {
            return Err(format!(
                "Town merchant check stalled at stage{}",
                road.stage
            ));
        }
        let Some(Mode::Play {
            state, save, npcs, ..
        }) = &app.mode
        else {
            return Err("Town world unavailable".into());
        };
        let actor = state
            .area_shop_def
            .as_ref()
            .ok_or("Town has no shop")?
            .actor();
        if !npcs.iter().any(|n| {
            n.id == actor && matches!(n.animation, crate::npc_animation::Playback::BoundHume(_))
        }) {
            return Err("Town merchant did not render with its explicit cached appearance".into());
        }
        match road.stage {
            20 => {
                let moving = state.moving;
                let position = Self::npc(app, actor)?;
                if Self::walk(app, position, 1.3)? && !moving {
                    Self::area_target(app, actor)?;
                    Self::key(app, KeyCode::KeyE)?;
                    self.capture = Some("town-merchant.png");
                    road.stage = 21;
                }
            }
            21 => {
                if state.conversation.npc_id() != Some(actor) {
                    return Err("Town merchant dialogue did not open".into());
                }
                Self::area_ui_hit(app, Hit::OpenSupplies(actor))?;
                road.stage = 22;
            }
            22 => {
                if !matches!(state.game_ui_model("RoadWalker").modal, Some(Modal::Shop { actor: id, gil: 0, blocker: Some(_), .. }) if id == actor)
                {
                    return Err("Town shop must show an unaffordable starter purchase".into());
                }
                road.saved = Some(state.snapshot(save.zone));
                Self::area_ui_hit(
                    app,
                    Hit::ShopChoose(world_core::inventory::Item::BronzeSword as u32),
                )?;
                Self::key(app, KeyCode::Enter)?;
                road.stage = 23;
            }
            23 => {
                if state.snapshot(save.zone) != road.saved.clone().unwrap() {
                    return Err("Unaffordable town purchase changed character state".into());
                }
                self.capture = Some("town-shop.png");
                road.stage = 24;
            }
            24 => {
                Self::area_ui_hit(app, Hit::ShopClose)?;
                Self::key(app, KeyCode::KeyP)?;
                Self::key(app, KeyCode::F5)?;
                let Mode::Play { state, save, .. } = app.mode.as_ref().unwrap() else {
                    unreachable!()
                };
                road.saved = Some(state.saved_record(save)?);
                road.disk = std::fs::read(state.save_path().ok_or("Missing town save")?)
                    .map_err(|e| e.to_string())?;
                self.retain_area_journal(state, "town-merchant.journeys")?;
                road.stage = 25;
            }
            25 => {
                self.reconnect_entry(app)?;
                Self::key(app, KeyCode::F9)?;
                let Mode::Play { state, save, .. } = app.mode.as_ref().unwrap() else {
                    unreachable!()
                };
                if state.snapshot(save.zone) != road.saved.clone().unwrap()
                    || std::fs::read(state.save_path().unwrap()).map_err(|e| e.to_string())?
                        != road.disk
                {
                    return Err("Town merchant Continue changed saved state".into());
                }
                self.capture = Some("town-continued.png");
                road.stage = 26;
            }
            26 => {
                self.note("town_shop=explicit Hume renderer; ordinary approach/dialogue/shop; unaffordable purchase preserved all fields; exact Save/Continue and unchanged journal; no grants".into());
                self.done = true;
                self.phase = Phase::Done;
                self.report("PASS")?;
            }
            _ => return Err("Unknown town shop stage".into()),
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn short_return_leg_marks_its_exit_before_any_remaining_milestone() {
        let mut milestones = 0;
        assert_eq!(
            road_milestone(1, 3, milestones),
            Some((2, "road-half-saved.png"))
        );
        milestones |= 2;
        assert_eq!(
            road_milestone(2, 3, milestones),
            Some((4, "road-three-quarter.png"))
        );
        milestones |= 4;
        assert_eq!(road_milestone(3, 3, milestones), Some((8, "road-exit.png")));
    }
    #[test]
    fn journey_requires_bounded_connected_roads_from_the_actual_arrival() {
        let paths = journey_paths(
            b"FFXI_WALK_JOURNEY_V1\nfirst.road\n/other/second.road\n",
            Path::new("/private"),
        )
        .unwrap();
        assert_eq!(
            paths,
            [
                Path::new("/private/first.road"),
                Path::new("/other/second.road")
            ]
        );
        for bytes in [
            b"FFXI_WALK_JOURNEY_V1\nfirst.road\n".as_slice(),
            b"FFXI_WALK_JOURNEY_V1\nfirst.road\n\n",
            b"FFXI_WALK_JOURNEY_V1\nfirst.road\nsecond\t.road\n",
            b"not a journey",
        ] {
            assert!(journey_paths(bytes, Path::new("/private")).is_err());
        }
        assert!(journey_paths(
            format!("FFXI_WALK_JOURNEY_V1\n{}", "a.road\n".repeat(9)).as_bytes(),
            Path::new("/private")
        )
        .is_err());
        assert!(journey_paths(&vec![b'a'; 32 * 1024 + 1], Path::new("/private")).is_err());
        let graph = Graph::parse(b"FFXI_CONNECTIONS_V1\n0000000000000001\t0000000000000003\tZ\t10\t1\t-2\t2\t-1\t1\t20\t0\t30\t0\t0\n0000000000000003\t0000000000000005\tZ\t36\t1\t18\t22\t-1\t1\t50\t0\t60\t0\t0\n").unwrap();
        let previous = Leg {
            source: 1,
            population: 2,
            destination: 3,
            points: vec![Vec3::ZERO, Vec3::new(0., 0., 9.)],
            length: 9.,
            exit: linked_exit(&graph, 1, 3, Vec3::new(0., 0., 9.)).unwrap(),
        };
        let mut next = Leg {
            source: 3,
            population: 4,
            destination: 5,
            points: vec![Vec3::new(20., 0., 30.), Vec3::new(20., 0., 35.)],
            length: 5.,
            exit: linked_exit(&graph, 3, 5, Vec3::new(20., 0., 35.)).unwrap(),
        };
        assert!(follows(&previous, &next).is_ok());
        next.source = 2;
        assert!(follows(&previous, &next).is_err());
        next.source = 3;
        next.points[0].x += 1.;
        assert!(follows(&previous, &next).is_err());
        next.points[0].x -= 1.;
        next.points[0].y += 2.;
        assert!(follows(&previous, &next).is_err());
        assert!(linked_exit(&graph, 1, 5, Vec3::new(0., 0., 9.)).is_err());
        assert!(linked_exit(&graph, 1, 3, Vec3::ZERO).is_err());
    }
    #[test]
    fn longer_journey_legs_keep_short_steps_and_standalone_road_limits() {
        let trace = |count: usize| {
            format!(
                "FFXI_WALK_ROUTE_V1\n0000000000000001\t0000000000000002\t0000000000000003\n{}",
                (0..count)
                    .map(|i| format!("{},0,0\n", i * 8))
                    .collect::<String>()
            )
        };
        let long = trace(301);
        assert!(parse(long.as_bytes()).is_err());
        assert_eq!(parse_bounded(long.as_bytes(), 3000.).unwrap().4, 2400.);
        assert!(parse_bounded(trace(401).as_bytes(), 3000.).is_err());
    }
    #[test]
    fn road_candidate_is_bounded_identity_bound_and_does_not_accept_long_teleport_segments() {
        let good="FFXI_WALK_ROUTE_V1\n0000000000000001\t0000000000000002\t0000000000000003\n0,0,0\n4,0,0\n";
        assert_eq!(parse(good.as_bytes()).unwrap().4, 4.);
        for bad in [
            good.replace("4,0,0", "100,0,0"),
            good.replace("4,0,0", "0,0,0"),
            good.replace("4,0,0", "NaN,0,0"),
            good.replace("4,0,0", "4,9,0"),
            good.replace("0000000000000003", "0000000000000001"),
            good.replace("0000000000000002", "0000000000000000"),
        ] {
            assert!(parse(bad.as_bytes()).is_err());
        }
        assert!(parse(&vec![b'x'; 64 * 1024 + 1]).is_err());
    }
}
