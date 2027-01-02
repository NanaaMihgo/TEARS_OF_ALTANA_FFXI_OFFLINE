//! Gate N1: `viewer --verify-mission <NEW out> <catalog> bastok|windurst
//! [<highest rank>]` (no window, no GPU; `FFXI_EVENTS` names the event
//! cache). A headless walk-through of the nation's owned-event ranks
//! (`world_core::nation_events`; Gate N2: ranks 1 through the highest
//! given, default every owned rank) on the catalog's real areas and the
//! real authority:
//!
//! - a fresh campaign character of that nation is created in its start zone
//!   (it serves its own chain from creation);
//! - every step is carried out where the table puts it: the catalog area of
//!   the step's zone is loaded (its own population, collision and the
//!   mission NPCs the authority places), the character's mission record is
//!   carried there the way a crossing restores it, and the character stands
//!   beside the step's NPC;
//! - a talk is an ordinary `Interact`; the host's `MissionCue` names the
//!   owned event, which runs to its end on the engine's event player (pages
//!   confirmed, each choice answered with its first shown option, the actors
//!   at their area positions, the zone collision as the ground) and its
//!   outcome (zone work 0x1001) goes back as `MissionEventResult`;
//! - an arrival is entering the area; a defeat is real combat (target,
//!   engage, auto-attack) against the area's own hostile the step names,
//!   fought (Gate N2) by the character raised to the rank's authored level
//!   (`Line::level`, engine-authored experience on the trusted tool path)
//!   at full HP, wearing (Gate B1) the level's shop gear (`outfit`) and
//!   using a weapon skill at 100% TP; only when the fight is lost twice does the step's defeat
//!   hook run on that hostile through the trusted tool path
//!   (`Host::trusted_mission_defeat`), and the report marks it LOST;
//! - Gate N2: the key items a step grants or takes are carried between
//!   areas and checked against the table after every step;
//! - each rank must complete, pay its row once, and survive a save.
//!
//! Engine policy here: each area's host is a fresh session whose only
//! carried state is the mission record and wallet (the step's own area
//! decides the rest); positions are the authority's placements.
#[cfg(test)]
mod cop_fresh_route;
#[cfg(test)]
mod engagement_tests;
#[cfg(test)]
mod fenrir_graphical;
#[cfg(test)]
mod fresh_route;
#[cfg(test)]
mod healer_hud;
#[cfg(test)]
mod holla_retreat_owned;
#[cfg(test)]
mod horutoto_exports;
#[cfg(test)]
mod horutoto_graphical;
mod playthrough;
mod saved_battlefield;
#[cfg(test)]
mod windurst12;
#[cfg(test)]
mod windurst12_exports;
#[cfg(test)]
mod windurst12_graphical;
pub use playthrough::playthrough;
pub use saved_battlefield::verify_saved_battlefield;

use std::collections::HashMap;
use std::sync::Arc;

use glam::{Vec2, Vec3};
use world_core::authority::{Command, Request};
use world_core::nation_events::{self as ne, Outcome, Trigger};
use world_core::other_nations::Nation;
use world_host::{identity::Appearance, save::SaveStore, Host};

struct Zone {
    content: crate::area_scene::Content,
    terrain: engine::mesh::MeshData,
    scene: u64,
}

fn send(host: &mut Host, command: Command) -> Result<bool, String> {
    host.receive(
        &Request {
            sequence: host.next_sequence(),
            command,
        }
        .encode()?,
    )
}

/// The owned event `cue` names ended: tell the authority, as play does
/// before the mission result (SPEC-event-host-state §10.1). The authority
/// gates it to events it started (the pending cue), runs the event itself
/// and places the player at its kept end pose or keeps the pre-event pose.
/// Returns its fresh report line (none when the host made no report).
fn end_event(host: &mut Host, cue: &ne::Cue) -> Result<String, String> {
    let before = host.state().event_placement.map(|r| r.serial);
    send(
        host,
        Command::EndEvent {
            zone: cue.zone,
            event: cue.event,
        },
    )?;
    Ok(placement_line(
        host.state()
            .event_placement
            .filter(|r| Some(r.serial) != before),
    ))
}

/// The report line for an event-end placement report.
fn placement_line(report: Option<world_core::event_placement::Report>) -> String {
    report.map_or("no authority report".into(), |r| r.line())
}

/// The authority's event-end placement is the one player-pose change an
/// event's end makes: carry a placed pose (and the relocation's grounded
/// motion) from `after` into the `expected` comparison snapshot. Nothing
/// changes for a refusal or a return.
#[cfg(test)]
fn allow_placement(
    expected: &mut world_host::save::Snapshot,
    after: &world_host::save::Snapshot,
    report: Option<world_core::event_placement::Report>,
) {
    use world_core::event_placement::Outcome;
    if let Some(Outcome::Placed {
        position, heading, ..
    }) = report.map(|r| r.outcome)
    {
        if after.position == position.to_array() && after.heading == heading {
            expected.position = after.position;
            expected.heading = after.heading;
            expected.motion = after.motion;
        }
    }
}

const BATTLEFIELD_REFUSAL: &str = "Attack target beyond 10m";

/// A supported admission pose may be just outside the strict 3D Engage range
/// after grounding. Walk with ordinary input; never move a checkpoint, relax
/// the range, cross a boundary or work around any other readiness predicate.
fn approach_engagement(host: &mut Host, target: u32) -> Result<u32, String> {
    // A battlefield opponent is engaged within 10m; a field monster within
    // the engage limit.
    let (refusal, range) = match host.state().engage_blocker() {
        Some(BATTLEFIELD_REFUSAL) => (BATTLEFIELD_REFUSAL, 10.),
        Some(world_core::authority::ENGAGE_REFUSAL) => (
            world_core::authority::ENGAGE_REFUSAL,
            world_core::authority::ENGAGE_LIMIT,
        ),
        _ => return Ok(0),
    };
    let area = host.state().area.as_ref().map(|a| a.binding());
    let result = (|| {
        for ticks in 0..=180 {
            let state = host.state();
            if host.pending_exit().is_some()
                || state.area.as_ref().map(|a| a.binding()) != area
                || state.selected_target != Some(target)
                || state.health.hp == 0
                || state.player.motion != world_core::falling::Motion::Grounded
            {
                return Err("Bounded engagement approach left its live grounded actor/area context; no crossing or position fallback".into());
            }
            if let Some(reason) = state.engage_blocker() {
                if reason != refusal {
                    return Err(format!("Bounded engagement approach blocked: {reason}"));
                }
            }
            let delta = state
                .npcs
                .iter()
                .find(|n| n.id == target)
                .ok_or("Bounded engagement approach lost its target")?
                .position
                - state.player.position;
            if delta.length() <= range - 0.5 {
                return Ok(ticks);
            }
            if ticks == 180 {
                break;
            }
            if !send(
                host,
                Command::Input {
                    movement: Vec2::Y,
                    yaw: (-delta.x).atan2(-delta.z),
                },
            )? {
                return Err("Bounded engagement approach input refused".into());
            }
            host.advance(1. / 60.)?;
        }
        Err("Bounded engagement approach did not reach the engage limit within180 ordinary ticks; no position fallback".into())
    })();
    let stopped = send(
        host,
        Command::Input {
            movement: Vec2::ZERO,
            yaw: 0.,
        },
    );
    match result {
        Err(error) => Err(error),
        Ok(ticks) => {
            if !stopped? {
                return Err("Bounded engagement approach could not stop ordinary input".into());
            }
            Ok(ticks)
        }
    }
}

/// The catalog areas by zone (area ordinal), loaded on first use.
struct Areas {
    choices: Vec<viewer::catalog_choice::Choice>,
    by_zone: HashMap<u16, Zone>,
    graph: Arc<world_host::connections::Graph>,
    /// Gate B1: dress a fight host in the level's shop gear (`outfit`).
    outfit: bool,
}
impl Areas {
    /// A real cold Continue from the just-written private character journal.
    /// No carried checkpoint or raised/recruited fixture is applied here.
    fn continued(
        &mut self,
        root: &std::path::Path,
        zone: u16,
    ) -> Result<(Host, world_host::identity::CharacterEntry), String> {
        let graph = self.graph.clone();
        let z = self.zone(zone)?;
        let authority = z.content.authority(&z.terrain, z.scene)?;
        let mut entry = world_host::identity::CharacterEntry::load(root);
        let mut host = Host::with_connections(
            authority,
            entry.gate(),
            SaveStore::new(root, z.scene),
            graph,
        );
        host.continue_character(&mut entry)?;
        Ok((host, entry))
    }

    fn zone(&mut self, zone: u16) -> Result<&Zone, String> {
        if !self.by_zone.contains_key(&zone) {
            let choice = self
                .choices
                .iter()
                .find(|c| {
                    c.area_paths().is_some_and(|p| {
                        asset_cache::area::read(std::path::Path::new(&p.population))
                            .is_ok_and(|a| a.binding().area_ordinal == zone)
                    })
                })
                .ok_or(format!("zone {zone} is not in the catalog"))?;
            let paths = choice.area_paths().unwrap();
            let bundle =
                asset_cache::bundle::ExplorationBundle::read(std::path::Path::new(&paths.bundle))?;
            let content = crate::area_scene::Content::read(
                &paths,
                bundle.creature.as_ref(),
                Some(&bundle.character),
            )?;
            self.by_zone.insert(
                zone,
                Zone {
                    content,
                    terrain: bundle.terrain,
                    scene: bundle.zone,
                },
            );
        }
        Ok(&self.by_zone[&zone])
    }
    /// A fresh host in `zone` carrying `carried`'s mission record and gil,
    /// standing at `at` (or the area's spawn).
    fn host(
        &mut self,
        root: &std::path::Path,
        zone: u16,
        carried: &world_core::authority::Checkpoint,
        at: impl Fn(&world_core::authority::State) -> Vec<Vec3>,
    ) -> Result<(Host, world_host::identity::CharacterEntry), String> {
        let graph = self.graph.clone();
        let z = self.zone(zone)?;
        let authority = z.content.authority(&z.terrain, z.scene)?;
        let _ = std::fs::remove_dir_all(root);
        std::fs::create_dir_all(root).map_err(|e| e.to_string())?;
        let mut entry = world_host::identity::CharacterEntry::load(root);
        let store = SaveStore::new(root, z.scene);
        let mut host = Host::with_connections(authority, entry.gate(), store, graph);
        entry.enter_with_starting_job(
            "Mission".into(),
            Appearance::Default,
            Some(
                carried
                    .career
                    .main()
                    .unwrap_or(world_core::jobs::Job::Warrior),
            ),
        )?;
        host.begin_campaign_character(&entry, Some(world_core::campaign::Campaign::SanDoria))?;
        let mut cp = host.checkpoint();
        cp.other_nations = carried.other_nations;
        cp.wallet = carried.wallet;
        // Gate N2: the key items and the career (its level) travel too.
        cp.key_items = carried.key_items;
        // The Windurst 1-1 experiment's record travels with the mission
        // record and the cracked orb it explains.
        cp.windurst_experiment = carried.windurst_experiment;
        // So does the Windurst 1-2 orb record, with the orbs it explains.
        cp.windurst_charge = carried.windurst_charge;
        cp.career = carried.career;
        // Gate N4: the earned-cap record travels with the career it explains.
        cp.limit_break = carried.limit_break;
        // Gate N4: a party carried out of a battlefield travels with its
        // career (the companions' ability timers are part of the tactical record).
        if carried.career.party().members().next().is_some() {
            let mut party = carried.party_battle;
            party.cancel_actions();
            cp.party_battle = party;
        }
        cp.tactical = carried.tactical;
        // The legacy study records are projections of the numeric skills.
        world_core::melee_skills::project_studies(&mut cp);
        if self.outfit {
            let career = cp.career;
            outfit(&mut cp.inventory, career);
        }
        // The first candidate standing point the host accepts (floor
        // support, no obstacle overlap); else the area's own spawn.
        let mut placed = false;
        for p in at(host.state()) {
            let mut c = cp.clone();
            c.position = p;
            if host.restore_checkpoint(c).is_ok() {
                placed = true;
                break;
            }
        }
        if !placed {
            host.restore_checkpoint(cp)?;
        }
        // The entry keeps the session's gate open.
        Ok((host, entry))
    }
}

/// The Windurst 1-1 experiment as the host has it when the catalog links
/// East Sarutabaruta and the Inner Horutoto Ruins: the scene at the gate,
/// then the receptacles one by one until the broken orb is found. Each
/// scene is the owned event the host names, run to its end before its
/// result. Positions are trusted placements beside each actor, as the
/// walker's other steps are.
fn horutoto_experiment(
    areas: &mut Areas,
    root: &std::path::Path,
    carried: &world_core::authority::Checkpoint,
    events: &asset_cache::events::Events,
) -> Result<(String, world_core::authority::Checkpoint), String> {
    use world_core::windurst_experiment::{self as experiment, Phase};
    let actor_at = |s: &world_core::authority::State, id: u32| {
        s.npcs.iter().find(|n| n.id == id).map(|n| n.position)
    };
    let (mut host, _entry) = areas.host(root, 192, carried, |s| {
        actor_at(s, experiment::GATE).map_or_else(Vec::new, |p| beside(s, p, 0.8))
    })?;
    let mut scenes = Vec::new();
    let mut actors = vec![experiment::GATE];
    actors.extend((0..u32::from(experiment::GIZMOS)).map(|i| experiment::ANCIENT_BASE + i));
    for actor in actors {
        if host.state().windurst_experiment.phase() == Phase::OrbHeld {
            break;
        }
        let home = actor_at(host.state(), actor)
            .ok_or(format!("experiment actor {actor:#x} is not in zone 192"))?;
        if actor != experiment::GATE {
            // Stand beside the next receptacle.
            let cp = host.checkpoint();
            let placed = beside(host.state(), home, 0.8).into_iter().any(|p| {
                let mut c = cp.clone();
                c.position = p;
                host.restore_checkpoint(c).is_ok()
            });
            if !placed {
                return Err(format!("no standing point beside {actor:#x}"));
            }
        }
        for _ in 0..30 {
            host.advance(1. / 60.)?;
        }
        let from = host
            .state()
            .battle
            .entries()
            .back()
            .map_or(0, |e| e.sequence + 1);
        send(&mut host, Command::Interact)?;
        let cue = host
            .state()
            .battle
            .entries()
            .iter()
            .filter(|e| e.sequence >= from)
            .find_map(|e| match e.kind {
                world_core::battle::Kind::MissionCue { npc, advances, .. } if npc == actor => {
                    experiment::cue(npc, advances)
                }
                _ => None,
            })
            .ok_or(format!("examining {actor:#x} named no experiment scene"))?;
        let (work, seconds, _, _) = run_event(events, &cue, host.state())?;
        // As the viewer does: the event-end placement, then the result.
        end_event(&mut host, &cue)?;
        if !send(
            &mut host,
            Command::MissionEventResult { played: true, work },
        )? {
            return Err(format!("the host refused the scene of {actor:#x}"));
        }
        send(&mut host, Command::CloseDialogue)?;
        scenes.push(format!("{}/{} {seconds:.1} s", cue.zone, cue.event));
    }
    let done = host.checkpoint();
    if done.windurst_experiment.phase() != Phase::OrbHeld
        || !done
            .key_items
            .has(world_core::key_items::KeyItem::CrackedManaOrb)
    {
        return Err("the experiment did not yield the cracked Mana Orb".into());
    }
    Ok((
        format!(
            "the Horutoto experiment (zone 192): gate, then {} receptacle(s) to the broken orb; events {}",
            scenes.len() - 1,
            scenes.join(", ")
        ),
        done,
    ))
}

/// Windurst 1-2 with the orb route in the world (the catalog links East
/// Sarutabaruta and the Outer Horutoto Ruins): Pore-Ohre's laboratory access
/// in East Sarutabaruta, the six dark orbs into their receptacles, the
/// gate's charge, then each energized orb taken back. Each scene is the owned
/// event the host names, run to its end, then answered with its receipt.
fn horutoto_charge(
    areas: &mut Areas,
    root: &std::path::Path,
    carried: &world_core::authority::Checkpoint,
    events: &asset_cache::events::Events,
) -> Result<(String, world_core::authority::Checkpoint), String> {
    use world_core::windurst_charge::{self as orb, Phase};
    let actor_at = |s: &world_core::authority::State, id: u32| {
        s.npcs.iter().find(|n| n.id == id).map(|n| n.position)
    };
    let mut scenes = Vec::new();
    let mut scene = |host: &mut Host, actor: u32| -> Result<(), String> {
        let home = actor_at(host.state(), actor)
            .ok_or(format!("orb actor {actor:#x} is not in this area"))?;
        let cp = host.checkpoint();
        let placed = beside(host.state(), home, 0.8).into_iter().any(|p| {
            let mut c = cp.clone();
            c.position = p;
            host.restore_checkpoint(c).is_ok()
        });
        if !placed {
            return Err(format!("no standing point beside {actor:#x}"));
        }
        for _ in 0..30 {
            host.advance(1. / 60.)?;
        }
        send(host, Command::Interact)?;
        let cue = host
            .state()
            .mission_pending
            .ok_or(format!("examining {actor:#x} named no orb scene"))?;
        let receipt = host
            .state()
            .windurst_charge_receipt(cue)
            .ok_or(format!("the scene of {actor:#x} has no receipt"))?;
        let (_, seconds, _, _) = run_event(events, &cue, host.state())?;
        end_event(host, &cue)?;
        if !send(
            host,
            Command::MissionSceneResult {
                receipt,
                played: true,
            },
        )? {
            return Err(format!("the host refused the scene of {actor:#x}"));
        }
        send(host, Command::CloseDialogue)?;
        scenes.push(format!("{}/{} {seconds:.1} s", cue.zone, cue.event));
        Ok(())
    };
    let (mut host, _entry) = areas.host(root, 116, carried, |s| {
        actor_at(s, orb::PORE_OHRE).map_or_else(Vec::new, |p| beside(s, p, 0.8))
    })?;
    scene(&mut host, orb::PORE_OHRE)?;
    let east = host.checkpoint();
    drop(host);
    let (mut host, _entry) = areas.host(root, 194, &east, |_| Vec::new())?;
    let gizmos = || (0..6).map(|i| orb::GIZMO_BASE + i);
    for actor in gizmos() {
        scene(&mut host, actor)?;
    }
    scene(&mut host, orb::GATE)?;
    for actor in gizmos() {
        scene(&mut host, actor)?;
    }
    let done = host.checkpoint();
    if done.windurst_charge.phase() != Phase::Collected
        || orb::GLOW_ITEMS.iter().any(|k| !done.key_items.has(*k))
    {
        return Err("the orb route did not leave six energized orbs".into());
    }
    Ok((
        format!(
            "the orb route: Pore-Ohre (zone 116), six receptacles, the gate and six retrievals (zone 194); events {}",
            scenes.join(", ")
        ),
        done,
    ))
}

/// Grounded standing points near `at` (floor within 1 unit of its height),
/// nearest first: toward the spawn, then around it, at a few distances.
fn beside(s: &world_core::authority::State, at: Vec3, near: f32) -> Vec<Vec3> {
    let toward = (s.spawn - at).with_y(0.).normalize_or(Vec3::X);
    let mut out = Vec::new();
    for d in [near, near + 0.5, near + 1.0, 2.5] {
        for k in 0..12 {
            let dir = glam::Quat::from_rotation_y(k as f32 * std::f32::consts::TAU / 12.) * toward;
            let p = at + dir * d;
            if let Some(hit) = s.collision.ground(Vec2::new(p.x, p.z), at.y + 1.0) {
                if (hit.height - at.y).abs() < 1.0
                    && s.collision.segment_hit(at + Vec3::Y, p + Vec3::Y).is_none()
                {
                    out.push(Vec3::new(p.x, hit.height, p.z));
                }
            }
        }
    }
    out
}

/// Run the owned event a cue names to its end. Returns zone work 0x1001,
/// the seconds, the pages and the speakers.
fn run_event(
    events: &asset_cache::events::Events,
    cue: &ne::Cue,
    state: &world_core::authority::State,
) -> Result<(i32, f32, usize, Vec<String>), String> {
    use engine::event::{Actor, CameraView, Player, Setup};
    let z = events
        .zone(cue.zone.into())
        .ok_or(format!("zone {} is not in the event cache", cue.zone))?;
    let player = state.player.position;
    let actors = z
        .data
        .participants(cue.event)
        .into_iter()
        .filter(|id| *id != formats::event::PLAYER_ACTOR)
        .map(|id| {
            let known = state.npcs.iter().find(|n| n.id == id);
            Actor {
                id,
                name: z
                    .names
                    .get(&id)
                    .cloned()
                    .or_else(|| known.map(|n| n.name.clone()))
                    .unwrap_or_default(),
                position: known.map_or(player, |n| n.position),
                heading: 0.,
                spawned: known.is_none(),
            }
        })
        .collect();
    let setup = Setup {
        player: Actor {
            id: formats::event::PLAYER_ACTOR,
            name: "Mission".into(),
            position: player,
            heading: state.player.heading,
            spawned: false,
        },
        female: false,
        actors,
        camera: CameraView {
            eye: player + Vec3::new(0., 2., -6.),
            target: player,
            fov: 0.9,
            roll: 0.,
        },
        params: cue.params,
    };
    let mut p = Player::start(z.data.clone(), cue.event, setup)?;
    let collision = state.collision.clone();
    let dt = 1. / 60.;
    let (mut frames, mut pages, mut last, mut speakers) = (0u32, 0, String::new(), Vec::new());
    let mut asked: Vec<String> = Vec::new();
    while !p.finished() {
        p.step(dt, &|at: Vec3| {
            collision
                .ground(Vec2::new(at.x, at.z), at.y + 2.)
                .map(|h| h.height)
        });
        frames += 1;
        if let Some(d) = p.dialogue() {
            let key = format!("{:?}|{}", d.speaker, d.text);
            if key != last {
                pages += 1;
                if let Some(s) = d.speaker {
                    if !speakers.iter().any(|x: &String| x == s) {
                        speakers.push(s.to_string());
                    }
                }
                last = key;
            }
            p.confirm();
        }
        // Gate N6: the first shown option not already picked in this event
        // (a question menu that re-asks with a growing list, e.g. 153/13,
        // walks its questions to the end); else the first shown option.
        if let Some((selected, target)) = p.choice().map(|c| {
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
            p.choice_move(target as i32 - selected as i32);
            p.choose(true);
        }
        if frames > 60 * 900 {
            return Err(format!("{}/{} did not end in 900 s", cue.zone, cue.event));
        }
    }
    if !p.completed() {
        return Err(format!(
            "{}/{} ended without completed execution",
            cue.zone, cue.event
        ));
    }
    Ok((p.zone_work(1), frames as f32 * dt, pages, speakers))
}

/// Gate N2: raise the carried character to `level` (engine-authored
/// experience, the trusted tool path) unless it is already there, with its
/// combat skills trained to that level's caps (what a character who levelled
/// by fighting would hold; `melee_skills::State::train` stops at the cap).
fn raise_to(cp: &mut world_core::authority::Checkpoint, level: u8) -> Result<u8, String> {
    use world_core::melee_skills::Skill;
    let job = cp.career.main().ok_or("no main job")?;
    // Gate N4: above the cap-50 rules, the trusted earned-cap fixture first
    // (the limit breaks a character of any nation earns from Maat).
    if level > world_core::job_content::rules_for(cp.career)?.level_cap() {
        let cap = [55, 60, 65, 70]
            .into_iter()
            .find(|c| *c >= level)
            .ok_or(format!("no earned-cap fixture for level {level}"))?;
        let d = cp.data_mut();
        world_core::limit_break::trusted_earned_cap(&mut d.career, &mut d.limit_break, cap)?;
    }
    let rules = world_core::job_content::rules_for(cp.career)?;
    let progression = world_core::campaign::progression()?;
    let have = cp.career.progress(job, rules)?;
    if have.level < level {
        let target = progression
            .threshold(level)
            .ok_or(format!("no EXP threshold for level {level}"))?;
        cp.career
            .award(target.saturating_sub(have.total_xp), rules)?;
    }
    let now = cp.career.progress(job, rules)?.level;
    let career = cp.career;
    for skill in [
        Skill::HandToHand,
        Skill::Dagger,
        Skill::Sword,
        Skill::GreatSword,
        Skill::Axe,
        Skill::GreatAxe,
        Skill::Scythe,
        Skill::Polearm,
        Skill::Katana,
        Skill::GreatKatana,
        Skill::Club,
        Skill::Staff,
        Skill::Archery,
        Skill::Marksmanship,
        Skill::Throwing,
        Skill::Guard,
        Skill::Evasion,
        Skill::Shield,
        Skill::Parry,
    ] {
        for _ in 0..4000 {
            cp.tactical.skills.train(career, skill, now);
        }
    }
    Ok(now)
}

/// Gate N3/N4 trusted fixture: the engine's five campaign companions join
/// (a battlefield is a party fight; Gate N5: so are rank 6's Defeat steps),
/// recruited as the host's own RecruitParty does, rested.
fn recruit_party(cp: &mut world_core::authority::Checkpoint) -> Result<(), String> {
    // They rise with the character.
    use world_core::party::Member;
    for m in [
        Member::SanDoriaHealer,
        Member::SanDoriaVanguard,
        Member::SanDoriaGuardian,
        Member::SanDoriaMage,
        Member::SanDoriaRanger,
    ] {
        cp.career.recruit_companion(m)?;
        cp.career.invite_companion(m)?;
    }
    // As the host's own RecruitParty: the prior battle packs carry over.
    let prior = cp.party_battle;
    let mut party = world_core::party_battle::State::adopt(cp.career)?;
    party.absorption = prior.absorption;
    party.enhancing = prior.enhancing;
    party.attributes = prior.attributes;
    party.race_attributes = prior.race_attributes;
    party.physical = prior.physical;
    if prior.tiered_magic() {
        party.adopt_tiered_magic()?;
    }
    if cp.real_magic.party_enabled() {
        party.adopt_shared_spells()?;
    }
    if cp.real_magic.additional_enabled() {
        party.adopt_additional()?;
    }
    // Gate N4: the party enters rested, as the character does (full HP):
    // adoption carries the roster's early healer pool
    // (party::HEALER_MP_CAP), which resting (`party_battle::State::recover`)
    // refills to each member's level cap.
    for m in cp.career.party().members() {
        party.refresh_member(cp.career.party(), m, u16::MAX);
    }
    cp.party_battle = party;
    Ok(())
}

/// Gate N5: from this rank on, `party=1` also brings the companions to the
/// line's Defeat steps (ranks 1-3 keep their solo B1 fights).
const PARTY_DEFEAT_RANK: u8 = 6;

/// A fresh host for a fight: the character at the line's level, at full HP,
/// standing beside the nearest hostile of `zone` whose name has `name`.
fn fight_host(
    areas: &mut Areas,
    root: &std::path::Path,
    zone: u16,
    name: &str,
    carried: &world_core::authority::Checkpoint,
) -> Result<(Host, world_host::identity::CharacterEntry), String> {
    let pick = |s: &world_core::authority::State| {
        let Some(area) = s.area.as_ref() else {
            return Vec::new();
        };
        s.npcs
            .iter()
            .filter(|n| {
                area.actor(n.id).is_some_and(|a| {
                    a.role == world_core::area::Role::Hostile && a.name.contains(name)
                })
            })
            .min_by(|a, b| {
                a.position
                    .distance(s.spawn)
                    .total_cmp(&b.position.distance(s.spawn))
            })
            .map_or_else(Vec::new, |n| beside(s, n.position, 1.5))
    };
    let (mut host, entry) = areas.host(root, zone, carried, pick)?;
    // Full HP for the raised level.
    let mut cp = host.checkpoint();
    cp.health.hp = host.state().resource_caps().hp;
    host.restore_checkpoint(cp)?;
    Ok((host, entry))
}

/// Gate N3: trusted-tool options of the walk-through. `from` starts at that
/// rank with the ranks below recorded complete (a fixture of the mission
/// record only, reported as such); `level` overrides every rank's fight
/// level (a probe, reported as such).
#[derive(Clone, Copy, Debug, Default)]
pub struct WalkOptions {
    pub from: Option<u8>,
    pub level: Option<u8>,
    /// Battlefields with the engine's five campaign companions.
    pub party: bool,
}

/// The key items of a step the walk stands in for.
fn hand_over(carried: &mut world_core::authority::Checkpoint, step: &ne::Step) {
    for k in step.grant {
        carried.key_items.grant(*k);
    }
}

pub fn verify_mission(
    output: std::path::PathBuf,
    catalog: std::path::PathBuf,
    graph: Arc<world_host::connections::Graph>,
    nation: Nation,
    highest: Option<u8>,
    options: WalkOptions,
) -> Result<(), String> {
    let events = crate::cutscene::load_events().ok_or("FFXI_EVENTS names no valid event cache")?;
    std::fs::create_dir(&output).map_err(|e| format!("{}: {e}", output.display()))?;
    let mut areas = Areas {
        choices: crate::area_catalog::read(&catalog)?,
        by_zone: HashMap::new(),
        graph: graph.clone(),
        outfit: false,
    };
    let campaign = match nation {
        Nation::Bastok => world_core::campaign::Campaign::Bastok,
        Nation::Windurst => world_core::campaign::Campaign::Windurst,
    };
    let owned = ne::LINES
        .iter()
        .filter(|l| l.nation == nation && ne::served(l))
        .map(|l| l.rank)
        .max()
        .ok_or("no owned-event rank")?;
    let highest = highest.unwrap_or(owned);
    if highest > owned {
        return Err(format!(
            "{} has owned-event ranks 1-{owned}, not {highest}",
            nation.label()
        ));
    }
    let first = options.from.unwrap_or(1).max(1);
    if first > highest {
        return Err(format!("from={first} is above the highest rank {highest}"));
    }
    let mut report = vec![format!(
        "Gate N3 mission walk-through: {} ranks {first}-{highest} on {}",
        nation.label(),
        catalog.display()
    )];
    if first > 1 {
        report.push(format!(
            "NOTE trusted fixture: the mission record starts with ranks 1-{} complete (from={first}); not a full walk",
            first - 1
        ));
    }
    if options.party {
        report.push(
            "NOTE party: battlefield steps are fought with the engine's five campaign companions (party=1, trusted fixture)".into(),
        );
    }
    if let Some(level) = options.level {
        report.push(format!(
            "NOTE probe: every fight at level {level} (level={level}), not the line's authored level"
        ));
    }
    let write =
        |report: &[String]| std::fs::write(output.join("report.txt"), report.join("\n")).ok();
    // A fresh campaign character of the nation, created in its start zone.
    let start = campaign.start();
    let mut carried = {
        let z = areas.zone(start.area_ordinal)?;
        let authority = z.content.authority(&z.terrain, z.scene)?;
        let root = output.join("profile-start");
        std::fs::create_dir_all(&root).map_err(|e| e.to_string())?;
        let mut entry = world_host::identity::CharacterEntry::load(&root);
        let store = SaveStore::new(&root, z.scene);
        let mut host = Host::with_connections(authority, entry.gate(), store, graph.clone());
        entry.create_with_nation(
            "Mission".into(),
            Appearance::Default,
            Appearance::Default.implied_look(),
            Some(world_core::jobs::Job::Warrior),
            campaign,
        )?;
        entry.enter(String::new())?;
        host.begin_campaign_character(&entry, Some(world_core::campaign::Campaign::SanDoria))?;
        if host.state().other_nations.nation() != Some(nation) {
            return Err("the new character does not serve its nation's chain".into());
        }
        report.push(format!(
            "PASS created a {} character in {} (zone {}): serves its own chain, rank {}",
            nation.label(),
            campaign.label(),
            start.area_ordinal,
            host.state().other_nations.progress(nation).rank()
        ));
        let mut cp = host.checkpoint();
        if first > 1 {
            // Trusted tool fixture: the served nation's record at rank
            // `first - 1`, no rank active (the record codec's own layout).
            let mut bytes = cp.other_nations.encode();
            let at = 20 + nation.index() * 4;
            bytes[at] = first - 1;
            bytes[at + 1] = 0;
            bytes[at + 2] = 0;
            cp.other_nations = world_core::other_nations::State::decode(&bytes)?;
        }
        cp
    };
    let (mut lost, mut steps_walked) = (0usize, 0usize);
    for rank in first..=highest {
        let line = ne::line(nation, rank).ok_or(format!("no owned-event rank {rank}"))?;
        let row = world_core::other_nations::mission(nation, rank)
            .ok_or(format!("no rank {rank} row"))?;
        // The reward is the last talk's payment (fights pay their own gil).
        let mut gil_before = carried.wallet.gil();
        report.push(format!(
            "-- rank {rank}: {} steps, fights at level {}",
            ne::routes::walk(line).len(),
            line.level
        ));
        let walk = ne::routes::walk(line);
        for &i in &walk {
            let step = line.step(i).expect("a walk names steps");
            let before = carried.other_nations.progress(nation);
            // A linked encounter atomically carries every old sequential kill
            // objective. Do not replay the rows its complete victory consumed.
            if ne::next_step(line, before.active(), before.stage()) != Some(i) {
                continue;
            }
            let encounter = match step.trigger {
                Trigger::Defeat { zone, .. } => {
                    ne::encounter(nation, rank, before.active(), before.stage(), zone)
                }
                _ => None,
            };
            let trigger = if let Some(e) = encounter {
                let f = world_core::battle_group::builtin()?.current(e.formation)?;
                Trigger::Battlefield {
                    zone: e.entrance.zone,
                    formation: e.formation,
                    entrance: e.entrance,
                    boss: *f.members.last().ok_or("empty admitted encounter")?,
                }
            } else {
                step.trigger
            };
            let keys_before = carried.key_items;
            if ne::routes::ends(line, i) {
                gil_before = carried.wallet.gil();
            }
            let root = output.join(format!("profile-r{rank}-{i:02}"));
            let line_text = match trigger {
                Trigger::Talk(talks) => {
                    // The start zone's NPC when the step offers one there.
                    let t = talks
                        .iter()
                        .find(|t| t.npc.zone == start.area_ordinal)
                        .unwrap_or(&talks[0]);
                    // The ambassadors' doors of 3-3 want Porphyrion's key.
                    let key = world_core::inventory::Item::DelkfuttKey;
                    if ne::DELKFUTT_DOORS.contains(&t.npc.id)
                        && !carried.nation_mission.delkfutt_access()
                        && carried.inventory.count(key) == 0
                        && !carried.inventory.add(key, 1)
                    {
                        return Err(format!("rank {rank} step {i}: no room for the key"));
                    }
                    let (mut host, _entry) = areas.host(&root, t.npc.zone, &carried, |s| {
                        s.npcs
                            .iter()
                            .find(|n| n.id == t.npc.id)
                            .map_or_else(Vec::new, |npc| beside(s, npc.position, 0.8))
                    })?;
                    if !host.state().npcs.iter().any(|n| n.id == t.npc.id) {
                        write(&report);
                        return Err(format!(
                            "rank {rank} step {i}: {} is not in zone {}",
                            t.npc.name, t.npc.zone
                        ));
                    }
                    // Settle on the floor before speaking.
                    for _ in 0..30 {
                        host.advance(1. / 60.)?;
                    }
                    let from = host
                        .state()
                        .battle
                        .entries()
                        .back()
                        .map_or(0, |e| e.sequence + 1);
                    let opened = send(&mut host, Command::Interact)?;
                    if !opened {
                        let st = host.state();
                        let npc = st
                            .npcs
                            .iter()
                            .find(|n| n.id == t.npc.id)
                            .map(|n| n.position);
                        eprintln!(
                            "  rank {rank} step {i}: Interact refused (airborne {}, moving {}, npc {:?}, visible {})",
                            st.player.motion.airborne(),
                            st.moving,
                            npc,
                            st.npc_visible(t.npc.id)
                        );
                    }
                    let cue = host
                        .state()
                        .battle
                        .entries()
                        .iter()
                        .filter(|e| e.sequence >= from)
                        .find_map(|e| match e.kind {
                            world_core::battle::Kind::MissionCue {
                                nation,
                                rank,
                                step,
                                npc,
                                advances,
                            } => ne::cue(nation, rank, step, npc, advances),
                            _ => None,
                        })
                        .ok_or_else(|| {
                            let s = host.state();
                            let near: Vec<String> = s
                                .npcs
                                .iter()
                                .filter(|n| n.position.distance(s.player.position) < 4.)
                                .map(|n| {
                                    format!(
                                        "{} {:.1} m pages {}",
                                        n.name,
                                        n.position.distance(s.player.position),
                                        n.pages.len()
                                    )
                                })
                                .collect();
                            format!(
                                "rank {rank} step {i}: talking to {} named no event (player {:.1?}; near: {})",
                                t.npc.name,
                                s.player.position,
                                near.join(", ")
                            )
                        });
                    let cue = match cue {
                        Ok(c) => c,
                        Err(e) => {
                            write(&report);
                            return Err(e);
                        }
                    };
                    let (work, seconds, pages, speakers) = run_event(&events, &cue, host.state())?;
                    // The Windurst 1-2 orb scenes are answered by their
                    // receipt, read while the scene is the pending one.
                    let receipt = host.state().windurst_charge_receipt(cue);
                    let placement = end_event(&mut host, &cue)?;
                    // A scene the host waits on (a conditional outcome, or
                    // the Windurst 1-1 experiment's briefing and report)
                    // advances on its result.
                    if let Some(receipt) = receipt {
                        send(
                            &mut host,
                            Command::MissionSceneResult {
                                receipt,
                                played: true,
                            },
                        )?;
                    } else if cue.outcome != Outcome::Always
                        || host.state().mission_pending.is_some()
                    {
                        send(
                            &mut host,
                            Command::MissionEventResult { played: true, work },
                        )?;
                    }
                    send(&mut host, Command::CloseDialogue)?;
                    let text = format!(
                        "talk {} (zone {}): event {}/{} ran {seconds:.1} s, {pages} pages, speakers [{}], 0x1001 = {work}; event-end placement {placement}",
                        t.npc.name,
                        t.npc.zone,
                        cue.zone,
                        cue.event,
                        speakers.join(", ")
                    );
                    if ne::routes::ends(line, i) {
                        let camera = world_host::save::Camera {
                            yaw: 0.,
                            pitch: 0.35,
                            distance: 6.,
                        };
                        let store = SaveStore::new(&root, areas.zone(t.npc.zone)?.scene);
                        host.save(&store, camera)?;
                        let saved = host.checkpoint();
                        if saved.other_nations.progress(nation).rank() != rank {
                            write(&report);
                            return Err(format!("the saved rank is not {rank}"));
                        }
                    }
                    carried = host.checkpoint();
                    text
                }
                Trigger::Scene(talks) => {
                    let t = &talks[0];
                    let zone = t.npc.zone;
                    let (host, _entry) = areas.host(&root, zone, &carried, |_| Vec::new())?;
                    if host.state().maw_event.map(|(z, e, _, _)| (z, e)) != Some((zone, t.event)) {
                        write(&report);
                        return Err(format!(
                            "rank {rank} step {i}: arriving in zone {zone} plays no event {}",
                            t.event
                        ));
                    }
                    let cue = ne::Cue {
                        nation,
                        rank,
                        step: i as u8,
                        advances: true,
                        zone,
                        event: t.event,
                        params: t.params.unwrap_or(step.params),
                        outcome: step.outcome,
                    };
                    let (_, seconds, pages, speakers) = run_event(&events, &cue, host.state())?;
                    carried = host.checkpoint();
                    format!(
                        "arrive in zone {zone}: event {zone}/{} ran {seconds:.1} s, {pages} pages, speakers [{}]",
                        t.event,
                        speakers.join(", ")
                    )
                }
                Trigger::Arrive(zone) => {
                    let (host, _entry) = areas.host(&root, zone, &carried, |_| Vec::new())?;
                    let arrived = host.checkpoint();
                    let stood_in = arrived.other_nations.progress(nation).stage() != before.stage();
                    if !stood_in
                        && !carried.windurst_charge.used()
                        && host.state().windurst_experiment_capability.is_some()
                    {
                        // Windurst 1-1 with the experiment in the world: the
                        // arrival carries nothing out; the gate and the six
                        // receptacles in the Inner Horutoto Ruins do.
                        drop(host);
                        let (text, cp) = horutoto_experiment(&mut areas, &root, &carried, &events)?;
                        carried = cp;
                        text
                    } else if !stood_in && carried.windurst_charge.used() {
                        // Windurst 1-2 with the orb route in the world: the
                        // arrival carries nothing out; Pore-Ohre's access and
                        // the receptacles in the Outer Horutoto Ruins do.
                        drop(host);
                        let (text, cp) = horutoto_charge(&mut areas, &root, &carried, &events)?;
                        carried = cp;
                        text
                    } else {
                        carried = arrived;
                        format!("arrive in zone {zone}")
                    }
                }
                Trigger::Battlefield {
                    zone,
                    formation,
                    entrance,
                    boss,
                } => {
                    let level = raise_to(&mut carried, options.level.unwrap_or(line.level))?;
                    let mut won = None;
                    for attempt in 1..=2 {
                        areas.outfit = true;
                        let hosted = areas.host(&root, zone, &carried, |s| {
                            s.npcs
                                .iter()
                                .find(|n| n.id == entrance.id)
                                .map_or_else(Vec::new, |npc| beside(s, npc.position, 0.8))
                        });
                        areas.outfit = false;
                        let (mut host, mut _entry) = hosted?;
                        let mut cp = host.checkpoint();
                        if options.party {
                            recruit_party(&mut cp)?;
                        }
                        host.restore_checkpoint(cp)?;
                        let mut cp = host.checkpoint();
                        cp.health.hp = host.state().resource_caps().hp;
                        host.restore_checkpoint(cp)?;
                        for _ in 0..30 {
                            host.advance(1. / 60.)?;
                        }
                        send(&mut host, Command::Interact)?;
                        if host.state().conversation.npc_id() != Some(entrance.id) {
                            write(&report);
                            return Err(format!(
                                "rank {rank} step {i}: {} did not open (conversation {:?})",
                                entrance.name,
                                host.state().conversation.npc_id()
                            ));
                        }
                        if let Some(cue) =
                            ne::talk_cue(nation, rank, before.active(), before.stage(), entrance.id)
                                .filter(|cue| !cue.advances)
                        {
                            let (_, seconds, pages, _) = run_event(&events, &cue, host.state())?;
                            let placement = end_event(&mut host, &cue)?;
                            if host.state().other_nations.progress(nation) != before {
                                return Err("battlefield briefing advanced the objective".into());
                            }
                            let note = format!(
                                "  briefing: {}/{} completed ({seconds:.1} s, {pages} pages), objective unchanged; event-end placement {placement}",
                                cue.zone, cue.event,
                            );
                            eprintln!("{note}");
                            report.push(note);
                        }
                        // Preserve the actual entrance journal before the
                        // later midfight save replaces this working copy.
                        // Level/party/outfit history remains a trusted fixture;
                        // the saved-character verifier must not call it earned.
                        let entrance_store = SaveStore::new(&root, areas.zone(zone)?.scene);
                        host.save(
                            &entrance_store,
                            world_host::save::Camera {
                                yaw: 0.,
                                pitch: 0.35,
                                distance: 6.,
                            },
                        )?;
                        let entrance_name = format!("entrance-r{rank}-s{i}-a{attempt}");
                        let entrance_root = output.join(&entrance_name);
                        saved_battlefield::copy_profile(&root, &entrance_root)?;
                        std::fs::write(entrance_root.join("PROVENANCE.txt"),
                            "TRUSTED MISSION WALKTHROUGH FIXTURE: level/cap/skills, gear, positioning and optional party were supplied by --verify-mission. Exported at the actual entrance before ordinary EnterBattlefield, with a normal host save. Not earned progression. Use --verify-saved-battlefield on a new private copy; original source remains read-only.\n")
                            .map_err(|error| error.to_string())?;
                        report.push(format!("  entrance snapshot: {entrance_name} (exclusive normal save before admission; trusted setup history, not earned)"));
                        if !send(&mut host, Command::EnterBattlefield)? {
                            write(&report);
                            return Err(format!(
                                "rank {rank} step {i}: formation {formation} refused: {}",
                                host.state()
                                    .battlefield_entry_blocker()
                                    .unwrap_or("(no blocker; movement or lifecycle)")
                            ));
                        }
                        if encounter.is_some() {
                            let target = host
                                .state()
                                .selected_target
                                .ok_or("admitted encounter has no selected opponent")?;
                            send(&mut host, Command::SelectTarget(Some(target)))?;
                            let approached = approach_engagement(&mut host, target)?;
                            if approached > 0 {
                                report.push(format!("  admission approach: {approached} ordinary grounded input ticks into strict Engage range; no position injection or boundary crossing"));
                            }
                            // Engage already enables auto-attack while the
                            // opponent approaches. The explicit strike toggle
                            // requires melee reach and can correctly refuse at
                            // an arena arrival six/eight units from the force.
                            if !send(&mut host, Command::Engage)?
                                || host.state().auto_attack.map(|r| r.npc_id()) != Some(target)
                            {
                                return Err(format!(
                                    "admitted encounter refused ordinary auto-attack: blocker={:?} target={target:#010x} player={:?} target_position={:?} selected={:?} auto_attack={:?}",
                                    host.state().engage_blocker(),
                                    host.state().player.position,
                                    host.state().npcs.iter().find(|npc| npc.id == target).map(|npc| npc.position),
                                    host.state().selected_target,
                                    host.state().auto_attack,
                                ));
                            }
                            let start_tick = host.state().clock.ticks();
                            for _ in 0..60 {
                                host.advance(1. / 60.)?;
                            }
                            if host.state().clock.ticks() != start_tick + 60 {
                                return Err(
                                    "midfight fixture did not advance sixty live ticks".into()
                                );
                            }
                            if !host.state().battle_group.active() || host.state().health.hp == 0 {
                                return Err(
                                    "encounter did not remain live for its midfight Continue check"
                                        .into(),
                                );
                            }
                            let checkpoint = host.checkpoint();
                            let store = SaveStore::new(&root, areas.zone(zone)?.scene);
                            host.save(
                                &store,
                                world_host::save::Camera {
                                    yaw: 0.,
                                    pitch: 0.35,
                                    distance: 6.,
                                },
                            )?;
                            drop(host);
                            drop(_entry);
                            (host, _entry) = areas.continued(&root, zone)?;
                            if host.checkpoint() != checkpoint {
                                return Err(format!(
                                    "rank {rank} step {i}: cold Continue changed the active battlefield checkpoint"
                                ));
                            }
                            let note = format!(
                                "  cold Continue: formation {formation} restored the exact midfight checkpoint from disk"
                            );
                            eprintln!("{note}");
                            report.push(note);
                        }
                        let boss_level = world_core::enemies::builtin()
                            .ok()
                            .and_then(|c| c.actor(boss).ok().map(|d| d.level));
                        let mut total = Fight {
                            hp: host.state().health.hp,
                            ..Fight::default()
                        };
                        // A formation may hold several forms (the Shadow
                        // Lord's second form follows the first): keep
                        // fighting the authority's selected opponent while
                        // the formation lasts.
                        while total.seconds < 1800.
                            && host.state().battle_group.active()
                            && host.state().health.hp > 0
                            && host.state().other_nations.progress(nation) == before
                        {
                            let Some(target) = host.state().selected_target.or_else(|| {
                                host.state()
                                    .battle_group
                                    .rounds(host.state().practice)
                                    .iter()
                                    .flatten()
                                    .find(|r| r.active())
                                    .map(|r| r.opponent.npc_id())
                            }) else {
                                break;
                            };
                            let f = fight(&mut host, target, 1800. - total.seconds, |s| {
                                s.other_nations.progress(nation) != before
                            })?;
                            total.seconds += f.seconds;
                            total.skills.0 += f.skills.0;
                            total.hits.0 += f.hits.0;
                            total.hits.1 += f.hits.1;
                            total.hits.2 += f.hits.2;
                            total.taken.0 += f.taken.0;
                            total.taken.1 += f.taken.1;
                            total.taken.2 += f.taken.2;
                            let start = total.seconds - f.seconds;
                            total.transcript.extend(f.transcript.iter().map(|l| {
                                let (t, rest) = l.split_at(7);
                                let t: f32 = t.trim().parse().unwrap_or(0.);
                                format!("{:7.2}{rest}", t + start)
                            }));
                            if f.seconds <= 0. {
                                break;
                            }
                        }
                        total.left = host.state().health.hp;
                        // Gate N4: the fight's whole battle log beside the report.
                        let _ = std::fs::write(
                            output.join(format!("fight-r{rank}-s{i}-a{attempt}.log")),
                            total.transcript.join("\n"),
                        );
                        if host.state().other_nations.progress(nation) != before {
                            carried = host.checkpoint();
                            won = Some(format!(
                                "battlefield formation {formation} in zone {zone}: boss {boss:#010x}{} WON at level {level} ({} HP, {} left, attempt {attempt}, {:.0} s, {} weapon skill(s))",
                                boss_level.map_or(String::new(), |l| format!(" (lv {l})")),
                                total.hp,
                                total.left,
                                total.seconds,
                                total.skills.0,
                            ));
                            break;
                        }
                        let foe = host
                            .state()
                            .practice
                            .map(|r| (r.opponent.npc_id(), r.enemy_hp, r.max_hp()));
                        let note = format!(
                            "  note: rank {rank} step {i} attempt {attempt}: level {level} ({} HP) did not win formation {formation}{} (hp now {}, {:.0} s; dealt {} hits {:.0}/hit, {} misses; took {} hits {:.0}/hit; opponent {:?})",
                            total.hp,
                            boss_level.map_or(String::new(), |l| format!(" boss lv {l}")),
                            host.state().health.hp,
                            total.seconds,
                            total.hits.0,
                            f64::from(total.hits.1) / f64::from(total.hits.0.max(1)),
                            total.hits.2,
                            total.taken.0,
                            f64::from(total.taken.1) / f64::from(total.taken.0.max(1)),
                            foe,
                        );
                        eprintln!("{note}");
                        for e in host.state().battle.entries().iter().rev().take(6) {
                            eprintln!("    log: {}", e.kind.line());
                        }
                        report.push(note);
                    }
                    match won {
                        Some(text) => text,
                        None => {
                            // Battlefields have no defeat hook: the walk fails.
                            write(&report);
                            return Err(format!(
                                "rank {rank} step {i}: formation {formation} was not won twice at level {level}"
                            ));
                        }
                    }
                }
                // The right one of several marks changes every day.
                Trigger::Examine(marks) => {
                    hand_over(&mut carried, step);
                    carried
                        .other_nations
                        .perform_step(nation)
                        .ok_or("the search does not advance")?;
                    format!("{} of zone {} searched", marks[0].name, marks[0].zone)
                }
                // The parts are given: their drops are chance.
                Trigger::Geyser(_) => {
                    carried
                        .other_nations
                        .perform_step(nation)
                        .ok_or("the reading does not advance")?;
                    "the reading taken on a geyser".into()
                }
                // (The battlefields' own walk fights them.)
                Trigger::Fight { key, .. } => {
                    hand_over(&mut carried, step);
                    carried
                        .other_nations
                        .perform_step(nation)
                        .ok_or("the battlefield does not advance")?;
                    format!("mission battlefield {key} taken as won")
                }
                Trigger::Collect { items, .. } => {
                    let have = items
                        .iter()
                        .filter_map(|i| world_core::inventory::Item::decode(u32::from(*i)).ok())
                        .find(|i| carried.inventory.count(*i) == 0)
                        .ok_or("every part is held")?;
                    if !carried.inventory.add(have, 1) {
                        return Err(format!("no room for {}", have.label()));
                    }
                    carried
                        .other_nations
                        .perform_step(nation)
                        .ok_or("the collection does not advance")?;
                    format!("{} put into the bag", have.label())
                }
                Trigger::Defeat { zone, name } => {
                    let level = raise_to(&mut carried, options.level.unwrap_or(line.level))?;
                    let mut won = None;
                    for attempt in 1..=2 {
                        // Gate B1: the fight wears the level's shop gear.
                        areas.outfit = true;
                        let hosted = fight_host(&mut areas, &root, zone, name, &carried);
                        areas.outfit = false;
                        let (mut host, _entry) = hosted?;
                        // Gate N5: rank 6's Defeat steps stand for owned
                        // battlefields (and a field notorious monster): with
                        // party=1 they are party fights, as battlefields are.
                        let party = options.party && line.rank >= PARTY_DEFEAT_RANK;
                        if party {
                            let mut cp = host.checkpoint();
                            recruit_party(&mut cp)?;
                            host.restore_checkpoint(cp)?;
                            let mut cp = host.checkpoint();
                            cp.health.hp = host.state().resource_caps().hp;
                            host.restore_checkpoint(cp)?;
                            for _ in 0..30 {
                                host.advance(1. / 60.)?;
                            }
                        }
                        let area = host.state().area.clone().ok_or("no area")?;
                        let target = nearest_hostile(&host, name)
                            .ok_or(format!("no {name:?} in zone {zone}"))?;
                        let target_level = world_core::enemies::builtin()
                            .ok()
                            .and_then(|c| c.actor(target).ok().map(|d| d.level));
                        let limit = if party { 900. } else { 240. };
                        let f = fight(&mut host, target, limit, |s| {
                            s.other_nations.progress(nation) != before
                        })?;
                        if party {
                            let _ = std::fs::write(
                                output.join(format!("fight-r{rank}-s{i}-a{attempt}.log")),
                                f.transcript.join("\n"),
                            );
                        }
                        if host.state().other_nations.progress(nation) != before {
                            carried = host.checkpoint();
                            won = Some(format!(
                                "defeat {} {target:#010x}{} in zone {zone}: WON at level {level}{} ({} HP, {} left, attempt {attempt}, {:.0} s, {} weapon skill(s))",
                                area.actor(target).map_or("?", |a| a.name.as_str()),
                                target_level.map_or(String::new(), |l| format!(" (lv {l})")),
                                if party { " with the five companions" } else { "" },
                                f.hp,
                                f.left,
                                f.seconds,
                                f.skills.0,
                            ));
                            break;
                        }
                        let note = format!(
                            "  note: rank {rank} step {i} attempt {attempt}: level {level} ({} HP) did not defeat {name:?}{} (hp now {})",
                            f.hp,
                            target_level.map_or(String::new(), |l| format!(" lv {l}")),
                            host.state().health.hp,
                        );
                        eprintln!("{note}");
                        for e in host.state().battle.entries().iter().rev().take(6) {
                            eprintln!("    log: {}", e.kind.line());
                        }
                        report.push(note);
                    }
                    match won {
                        Some(text) => text,
                        None => {
                            // Lost twice: the step's own defeat hook runs on
                            // the area's real hostile through the trusted
                            // tool path, and the report marks it.
                            lost += 1;
                            let (mut host, _entry) =
                                areas.host(&root, zone, &carried, |_| Vec::new())?;
                            let area = host.state().area.clone().ok_or("no area")?;
                            let target = area
                                .actors()
                                .iter()
                                .find(|a| {
                                    a.role == world_core::area::Role::Hostile
                                        && a.name.contains(name)
                                })
                                .map(|a| (a.id, a.name.clone()))
                                .ok_or(format!("no {name:?} in zone {zone}"))?;
                            if !host.trusted_mission_defeat(target.0) {
                                write(&report);
                                return Err(format!(
                                    "rank {rank} step {i}: the defeat hook refused {}",
                                    target.1
                                ));
                            }
                            carried = host.checkpoint();
                            format!(
                                "defeat {} {:#010x} in zone {zone}: LOST twice at level {level}, recorded through the defeat hook",
                                target.1, target.0
                            )
                        }
                    }
                }
            };
            let consumed = encounter.map_or(1, |e| usize::from(e.last_stage - before.stage()) + 1);
            steps_walked += consumed;
            let after = carried.other_nations.progress(nation);
            let advanced = if ne::routes::ends(line, i) {
                after.rank() == rank && !after.active()
            } else {
                after.active()
                    && Some(after.stage())
                        == match encounter.filter(|e| e.last_stage > e.first_stage) {
                            Some(e) => Some(e.last_stage + 1),
                            None if before.active() => {
                                ne::routes::stage_after(line, true, before.stage(), i)
                            }
                            None => Some(0),
                        }
            };
            // Gate N2: the step's key items, exactly.
            let done: Vec<_> = (i..i + consumed).filter_map(|i| line.step(i)).collect();
            let mut expected = keys_before;
            if let [one] = done[..] {
                for k in ne::routes::takes(line, before.active(), before.stage(), i) {
                    expected.take(k);
                }
                for k in one.grant {
                    expected.grant(*k);
                }
            } else {
                for completed in &done {
                    for k in completed.take {
                        expected.take(*k);
                    }
                    for k in completed.grant {
                        expected.grant(*k);
                    }
                }
            }
            // The Windurst 1-1 experiment hands over its own cracked orb at
            // the broken receptacle and takes it back at the report (the
            // host's policy, not a step's grant).
            {
                use world_core::{key_items::KeyItem, windurst_experiment::Phase};
                let orb = KeyItem::CrackedManaOrb;
                match (keys_before.has(orb), carried.windurst_experiment.phase()) {
                    (false, Phase::OrbHeld) => {
                        expected.grant(orb);
                    }
                    (true, Phase::Reported) => {
                        expected.take(orb);
                    }
                    _ => {}
                }
            }
            // The Windurst 1-2 orb route holds six orbs of each kind where
            // the steps name one aggregate item.
            if carried.windurst_charge.used() {
                use world_core::{key_items::KeyItem, windurst_charge as orb};
                for completed in &done {
                    for (aggregate, six) in [
                        (KeyItem::DarkManaOrbs, orb::DARK_ITEMS),
                        (KeyItem::GlowingManaOrbs, orb::GLOW_ITEMS),
                    ] {
                        if completed.take.contains(&aggregate) {
                            six.iter().for_each(|k| {
                                expected.take(*k);
                            });
                        }
                        if completed.grant.contains(&aggregate) {
                            expected.take(aggregate);
                            six.iter().for_each(|k| {
                                expected.grant(*k);
                            });
                        }
                    }
                }
            }
            let keys_ok = carried.key_items == expected;
            let held: Vec<&str> = carried.key_items.held().map(|k| k.label()).collect();
            eprintln!("rank {rank} step {i}: {line_text}");
            report.push(format!(
                "{} step {i:2} {} {}: {line_text} -> rank {} active {} stage {}{}",
                if advanced && keys_ok { "PASS" } else { "FAIL" },
                step.mission,
                step.title,
                after.rank(),
                after.active(),
                after.stage(),
                if step.grant.is_empty() && step.take.is_empty() {
                    String::new()
                } else {
                    format!("; key items [{}]", held.join(", "))
                }
            ));
            if !advanced || !keys_ok {
                write(&report);
                return Err(format!(
                    "rank {rank} step {i} did not {}",
                    if advanced {
                        "carry its key items"
                    } else {
                        "advance"
                    }
                ));
            }
        }
        let paid = carried.wallet.gil() - gil_before;
        if paid != row.gil {
            write(&report);
            return Err(format!("rank {rank} paid {paid} gil, not {}", row.gil));
        }
        // (The embassy's dispatch of 4-1 opens 5-1.)
        if rank != 4 && carried.key_items.nation_used() {
            write(&report);
            return Err(format!("rank {rank} ends holding nation key items"));
        }
        report.push(format!(
            "PASS {} rank {rank} complete: {} steps, {paid} gil paid once, saved at rank {rank}",
            nation.label(),
            walk.len(),
        ));
    }
    // Gate N6: the last rank of the record closes the chain (its citation).
    let progress = carried.other_nations.progress(nation);
    let after = if highest >= world_core::other_nations::MAX_RANK {
        if !progress.titled() || progress.rank() != world_core::other_nations::MAX_RANK {
            write(&report);
            return Err(format!(
                "rank {highest} complete but the chain is not titled"
            ));
        }
        "the chain is complete (titled, rank 10 of 10)".to_string()
    } else if ne::line(nation, highest + 1).is_some() {
        format!("rank {} is owned-event (not walked)", highest + 1)
    } else {
        format!("rank {} is the placeholder chain", highest + 1)
    };
    report.push(format!(
        "PASS {} ranks {first}-{highest}: {steps_walked} steps, {lost} fight(s) recorded through the defeat hook after losing; {after}",
        nation.label(),
    ));
    let text = report.join("\n");
    println!("{text}");
    std::fs::write(output.join("report.txt"), text).map_err(|e| e.to_string())?;
    Ok(())
}

/// Gate B1: dress `bag` in the best shop gear the career's main job may wear
/// at its level. The supply is the engine's shop catalogs (the starter and
/// progression armor of the area shops; the starter, midgame, progression and
/// family weapons of the Coumuna supply), never rewards or drops. The weapon
/// is the one with the best `(DMG + 2) * (50 + skill cap) / delay` (a rough
/// damage-per-second times accuracy score; unarmed counts for hand-to-hand);
/// each armor slot takes the highest DEF (then attribute sum). Returns the
/// labels of what was equipped.
pub(crate) fn outfit(
    bag: &mut world_core::inventory::Bag,
    career: world_core::jobs::Career,
) -> Vec<String> {
    use world_core::loadout::{self, Slot};
    use world_core::melee_skills;
    let Some(job) = career.main() else {
        return Vec::new();
    };
    let level = melee_skills::career_level(career);
    let score = |b: world_core::inventory::Bag| {
        let skill = melee_skills::cap(job, level, melee_skills::weapon(b));
        if skill == 0 {
            return 0.;
        }
        let (damage, _, _) = world_core::physical::weapon_damage(b, skill);
        f32::from(damage + 2) * f32::from(50 + skill)
            / f32::from(melee_skills::player_delay(career, b).max(1))
    };
    let mut best = (score(*bag), bag.weapon);
    let weapons = world_core::equipment::WEAPONS
        .iter()
        .chain(world_core::midgame::WEAPONS.iter())
        .chain(world_core::progression_weapons::weapons().unwrap_or(&[]))
        .chain(world_core::family_weapons::weapons().unwrap_or(&[]));
    let mut none = *bag;
    if none.equip(None, career) {
        best = best.max_by_score((score(none), None));
    }
    for w in weapons {
        let mut b = *bag;
        if b.count(w.item) == 0 && !b.add(w.item, 1) {
            continue;
        }
        if b.weapon == Some(w.item) || b.equip(Some(w.item), career) {
            best = best.max_by_score((score(b), Some(w.item)));
        }
    }
    let mut out = Vec::new();
    if best.1 != bag.weapon {
        if let Some(item) = best.1 {
            if bag.count(item) == 0 {
                bag.add(item, 1);
            }
        }
        bag.equip(best.1, career);
    }
    if let Some(w) = bag.weapon {
        out.push(format!("{w:?}"));
    }
    let armor: Vec<&loadout::Armor> = loadout::catalog()
        .unwrap_or(&[])
        .iter()
        .chain(world_core::progression_armor::catalog().unwrap_or(&[]))
        .collect();
    for slot in Slot::ALL.into_iter().skip(1) {
        if matches!(slot, Slot::Range | Slot::Ammo)
            || slot == Slot::Sub && loadout::two_handed(bag.weapon)
        {
            continue;
        }
        let pick = armor
            .iter()
            .filter(|a| loadout::allowed(career, slot, a.item))
            .max_by_key(|a| {
                (
                    a.defense,
                    a.modifiers.iter().map(|m| i32::from(*m)).sum::<i32>(),
                )
            });
        if let Some(a) = pick {
            bag.add(a.item, 1);
            if bag.equip_slot(slot, Some(a.item), career) {
                out.push(format!("{:?}", a.item));
            }
        }
    }
    out
}
trait ByScore {
    fn max_by_score(self, other: Self) -> Self;
}
impl ByScore for (f32, Option<world_core::inventory::Item>) {
    fn max_by_score(self, other: Self) -> Self {
        if other.0 > self.0 {
            other
        } else {
            self
        }
    }
}

/// Gate B1: what one fight did.
#[derive(Default)]
struct Fight {
    won: bool,
    /// Exact authoritative victory receipts, rather than mission mutations.
    defeated: Vec<u32>,
    lost: bool,
    seconds: f32,
    hp: u16,
    left: u16,
    /// Landed player strikes (auto-attacks), their damage, and misses.
    hits: (u32, u32, u32),
    /// Landed enemy strikes, their damage, and dodges.
    taken: (u32, u32, u32),
    /// Weapon skills used and their total damage.
    skills: (u32, u32),
    /// re717: monster TP moves taken (landed or missed) and their damage.
    monster_moves: (u32, u32),
    /// re721: critical hits dealt and taken, the creature's parries and the
    /// player's parries, guards and shield blocks.
    results: [u32; 6],
    /// re723: monster spells started, their damage to the player (landed
    /// spells, total), added effects dealt and taken, and counters.
    spells: (u32, u32, u32),
    added: [u32; 2],
    counters: u32,
    /// Gate N4: every battle-log line of the fight, with its time.
    transcript: Vec<String>,
}
/// The weapon skills any job may hold, in id order (scanned once).
fn weapon_skills() -> &'static [world_core::weapon_skills::Id] {
    static ALL: std::sync::OnceLock<Vec<world_core::weapon_skills::Id>> =
        std::sync::OnceLock::new();
    ALL.get_or_init(|| {
        // A few resolvable ids have no threshold row (their lookups panic);
        // those are skipped, quietly.
        let hook = std::panic::take_hook();
        std::panic::set_hook(Box::new(|_| {}));
        let ids = (0..=u16::MAX)
            .filter_map(|v| world_core::weapon_skills::Id::from_id(v).ok())
            .filter(|id| std::panic::catch_unwind(|| (id.required_skill(), id.family())).is_ok())
            .collect();
        std::panic::set_hook(hook);
        ids
    })
}
/// Gate B1: target, engage and auto-attack `target` until either side is
/// down or `limit` seconds pass; with 100% TP a weapon skill the character
/// may use goes off (the highest id, usually the latest learned; what a
/// player would do). `stop` ends the fight
/// early (the mission's progress moved).
fn fight(
    host: &mut Host,
    target: u32,
    limit: f32,
    stop: impl Fn(&world_core::authority::State) -> bool,
) -> Result<Fight, String> {
    use world_core::battle::{Kind, Source};
    let mut f = Fight {
        hp: host.state().health.hp,
        ..Fight::default()
    };
    let mut seen = host
        .state()
        .battle
        .entries()
        .back()
        .map_or(0, |e| e.sequence + 1);
    send(host, Command::SelectTarget(Some(target)))?;
    send(host, Command::Engage)?;
    send(host, Command::SetAutoAttack(true))?;
    let mut lost = false;
    let mut moving = false;
    while f.seconds < limit {
        if host.state().tactical.amount() >= 1000 {
            let st = host.state();
            // Some resolvable ids reach a table that has no row for them
            // (the lookup panics); those count as not usable.
            let hook = std::panic::take_hook();
            std::panic::set_hook(Box::new(|_| {}));
            let pick = weapon_skills()
                .iter()
                .rev()
                .find(|id| {
                    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        st.weapon_skill_blocker(**id).is_none()
                    }))
                    .unwrap_or(false)
                })
                .copied();
            std::panic::set_hook(hook);
            if let Some(id) = pick {
                send(host, Command::UseWeaponSkill(id))?;
            }
        }
        // Gate N4: keep in melee reach (the authority's 2.5) of a target
        // that moved (an enemy turning to a companion that provoked it), as
        // a player would; stop once within 2.
        let chase = {
            let st = host.state();
            let at = st.player.position;
            st.selected_target
                .and_then(|t| st.npcs.iter().find(|n| n.id == t))
                .map(|n| n.position - at)
                .filter(|d| d.x.hypot(d.z) > 2.0 && st.health.hp > 0)
        };
        match chase {
            Some(d) => {
                send(
                    host,
                    Command::Input {
                        movement: Vec2::new(0., 1.),
                        yaw: (-d.x).atan2(-d.z),
                    },
                )?;
                moving = true;
            }
            None if moving => {
                send(
                    host,
                    Command::Input {
                        movement: Vec2::ZERO,
                        yaw: 0.,
                    },
                )?;
                moving = false;
            }
            None => {}
        }
        host.advance(1. / 30.)?;
        f.seconds += 1. / 30.;
        // Gate N4: a status line every two seconds (diagnosis of long fights).
        if ((f.seconds * 30.).round() as u32).is_multiple_of(60) {
            let st = host.state();
            let foe = st
                .selected_target
                .and_then(|t| st.npcs.iter().find(|n| n.id == t));
            f.transcript.push(format!(
                "{:7.2} [status] hp {} mp {} tp {} asleep {} target {:?} auto {:?} dist {:.1} swing {:?} enemy_hp {:?}",
                f.seconds,
                st.health.hp,
                st.magic.mana,
                st.tactical.amount(),
                st.player_asleep(),
                st.selected_target.map(|t| format!("{t:#x}")),
                st.auto_attack.map(|o| format!("{:#x}", o.npc_id())),
                foe.map_or(-1., |n| n.position.distance(st.player.position)),
                st.practice.map(|r| r.player_swing),
                st.practice.map(|r| r.enemy_hp),
            ));
            for m in st.career.party().members() {
                let a = st.party_battle.actor(m);
                f.transcript.push(format!(
                    "{:7.2} [member] {} hp {} mp {} swing {} recast {} cast {} spell {} placed {} dist {:.1} foe {:.1} moving {} at {:.1?} order {:?} active {:?}",
                    f.seconds,
                    world_core::party_battle::label(m),
                    a.hp,
                    a.mp,
                    a.swing,
                    a.melee_recast,
                    a.cast,
                    a.spell,
                    a.placed,
                    a.position.distance(st.player.position),
                    foe.map_or(-1., |n| n.position.distance(a.position)),
                    a.moving,
                    a.position,
                    st.party_battle.order(),
                    st.practice.map(|r| (r.active(), format!("{:#x}", r.opponent.npc_id()))),
                ));
            }
        }
        // Gate N3: a formation's next form clears the auto-attack and
        // selects itself; follow it.
        if host.state().auto_attack.is_none()
            && host.state().health.hp > 0
            && host.state().selected_target.is_some_and(|t| t != target)
        {
            send(host, Command::Engage)?;
            send(host, Command::SetAutoAttack(true))?;
        }
        let from = seen;
        for e in host
            .state()
            .battle
            .entries()
            .iter()
            .filter(|e| e.sequence >= from)
        {
            f.transcript
                .push(format!("{:7.2} {}", f.seconds, e.kind.line()));
            match e.kind {
                Kind::Hit {
                    outgoing: true,
                    amount,
                    source,
                    ..
                } => match source {
                    Source::WeaponSkill(_) => {
                        f.skills.0 += 1;
                        f.skills.1 += u32::from(amount);
                    }
                    _ if amount == 0 => f.hits.2 += 1,
                    _ => {
                        f.hits.0 += 1;
                        f.hits.1 += u32::from(amount);
                    }
                },
                Kind::Hit {
                    outgoing: false,
                    amount,
                    source,
                    ..
                } => {
                    if let Source::MonsterSkill(_) = source {
                        f.monster_moves.0 += 1;
                        f.monster_moves.1 += u32::from(amount);
                    }
                    if let Source::Real(_) = source {
                        f.spells.1 += u32::from(amount > 0);
                        f.spells.2 += u32::from(amount);
                    }
                    if amount == 0 {
                        f.taken.2 += 1;
                    } else {
                        f.taken.0 += 1;
                        f.taken.1 += u32::from(amount);
                    }
                }
                Kind::Critical { outgoing, .. } => f.results[usize::from(!outgoing)] += 1,
                Kind::MonsterSpell {
                    event: world_core::battle::MonsterSpellEvent::Casting(_),
                    ..
                } => f.spells.0 += 1,
                Kind::AddedEffect { outgoing, .. } => f.added[usize::from(!outgoing)] += 1,
                Kind::Counter { .. } => f.counters += 1,
                Kind::Defended {
                    recipient, skill, ..
                } => {
                    use world_core::melee_skills::Skill;
                    let at = match (recipient, skill) {
                        (0, Skill::Parry) => Some(3),
                        (0, Skill::Guard) => Some(4),
                        (0, Skill::Shield) => Some(5),
                        (0, _) => None,
                        _ => Some(2),
                    };
                    if let Some(at) = at {
                        f.results[at] += 1;
                    }
                }
                Kind::Won { opponent, .. } => {
                    f.won = true;
                    f.defeated.push(opponent.npc_id());
                }
                Kind::Lost(_) => {
                    f.lost = true;
                    lost = true;
                }
                Kind::Stopped(_) => lost = true,
                _ => {}
            }
            seen = e.sequence + 1;
        }
        if f.won || lost || host.state().health.hp == 0 || stop(host.state()) {
            break;
        }
    }
    if moving {
        send(
            host,
            Command::Input {
                movement: Vec2::ZERO,
                yaw: 0.,
            },
        )?;
    }
    f.left = host.state().health.hp;
    Ok(f)
}
/// The nearest hostile of the host's area whose name has `name`.
fn nearest_hostile(host: &Host, name: &str) -> Option<u32> {
    let s = host.state();
    let area = s.area.as_ref()?;
    s.npcs
        .iter()
        .filter(|n| {
            area.actor(n.id)
                .is_some_and(|a| a.role == world_core::area::Role::Hostile && a.name.contains(name))
        })
        .min_by(|a, b| {
            a.position
                .distance(s.player.position)
                .total_cmp(&b.position.distance(s.player.position))
        })
        .map(|n| n.id)
}

/// Gate B1 (was N2's single-creature probe): `viewer --probe-fights <NEW out>
/// <catalog> <attempts> <gear> <jobs> <levels> <zone>:<name>...` (no window).
/// A matrix of job x player level x creature: a fresh Bastok campaign
/// character of each job (`WAR,MNK,WHM,BLM,THF,PLD`...), raised and trained to
/// each level as in the walk-through, at full HP, solo, fights the nearest
/// hostile of `zone` whose name has `name`, `attempts` times. `<gear>` is
/// `starter` (the creation kit) or `shop` (`outfit`: the level's best shop
/// weapon and armor). A level is absolute (`23`) or relative to the creature's
/// level (`r-5`, `r0`, `r+3`). Each row reports wins, the HP left on wins, the
/// fight length, damage per landed hit and hit rates both ways, and weapon
/// skills used.
pub fn probe_fights(
    output: std::path::PathBuf,
    catalog: std::path::PathBuf,
    graph: Arc<world_host::connections::Graph>,
    (attempts, gear, jobs, levels, creatures): (u32, &str, &str, &str, &[String]),
) -> Result<(), String> {
    use world_core::jobs::Job;
    std::fs::create_dir(&output).map_err(|e| format!("{}: {e}", output.display()))?;
    let shop = match gear {
        "shop" => true,
        "starter" => false,
        _ => return Err(format!("gear is starter or shop, not {gear:?}")),
    };
    let mut areas = Areas {
        choices: crate::area_catalog::read(&catalog)?,
        by_zone: HashMap::new(),
        graph: graph.clone(),
        outfit: shop,
    };
    let jobs = jobs
        .split(',')
        .map(|j| {
            Ok(match j {
                "WAR" => Job::Warrior,
                "MNK" => Job::Monk,
                "WHM" => Job::WhiteMage,
                "BLM" => Job::BlackMage,
                "RDM" => Job::RedMage,
                "THF" => Job::Thief,
                "PLD" => Job::Paladin,
                "DRK" => Job::DarkKnight,
                _ => return Err(format!("unknown job {j:?}")),
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    let levels: Vec<(bool, i16)> = levels
        .split(',')
        .map(|l| match l.strip_prefix('r') {
            Some(r) => r.parse::<i16>().map(|v| (true, v)),
            None => l.parse::<i16>().map(|v| (false, v)),
        })
        .collect::<Result<_, _>>()
        .map_err(|e| format!("levels: {e}"))?;
    let creatures: Vec<(u16, &str)> = creatures
        .iter()
        .map(|c| {
            let (z, n) = c.split_once(':').ok_or(format!("{c:?} is not zone:name"))?;
            Ok((z.parse::<u16>().map_err(|e| format!("{c}: {e}"))?, n))
        })
        .collect::<Result<_, String>>()?;
    let campaign = world_core::campaign::Campaign::Bastok;
    let start = campaign.start();
    let mut report = vec![format!(
        "Gate B1 fight matrix: {attempts} attempts per cell, {gear} gear, solo, full HP, skills at the level's caps, weapon skills at 100% TP"
    )];
    report.push(
        "job lv | creature (lv, HP, dmg) | won | HP left on wins | seconds | player dmg/hit, hit% | creature dmg/hit, hit% | WS used (avg dmg) | monster TP moves taken (avg dmg) | per fight: crits dealt/taken, parried by creature, player parry/guard/block | per fight: C monster casts started (avg spell dmg taken), A added effects dealt/taken, K counters | gear"
            .into(),
    );
    let defs = world_core::enemies::builtin()?;
    for &(zone, name) in &creatures {
        for &job in &jobs {
            let base = {
                let z = areas.zone(start.area_ordinal)?;
                let authority = z.content.authority(&z.terrain, z.scene)?;
                let root = output.join("profile-start");
                let _ = std::fs::remove_dir_all(&root);
                std::fs::create_dir_all(&root).map_err(|e| e.to_string())?;
                let mut entry = world_host::identity::CharacterEntry::load(&root);
                let store = SaveStore::new(&root, z.scene);
                let mut host =
                    Host::with_connections(authority, entry.gate(), store, graph.clone());
                entry.create_with_nation(
                    "Probe".into(),
                    Appearance::Default,
                    Appearance::Default.implied_look(),
                    Some(job),
                    campaign,
                )?;
                entry.enter(String::new())?;
                host.begin_campaign_character(
                    &entry,
                    Some(world_core::campaign::Campaign::SanDoria),
                )?;
                host.checkpoint()
            };
            for &(relative, l) in &levels {
                // The creature's level for relative rows.
                let (target_level, target_line) = {
                    let mut c = base.clone();
                    raise_to(&mut c, 1)?;
                    let root = output.join("profile-look");
                    let (host, _entry) = fight_host(&mut areas, &root, zone, name, &c)?;
                    let target = nearest_hostile(&host, name)
                        .ok_or(format!("no {name:?} in zone {zone}"))?;
                    let d = defs.actor(target)?;
                    let label = host
                        .state()
                        .area
                        .as_ref()
                        .and_then(|a| a.actor(target))
                        .map_or("?".to_string(), |a| a.name.clone());
                    (
                        d.level,
                        format!("{label} (lv {}, {} HP, {} dmg)", d.level, d.hp, d.damage),
                    )
                };
                let level = if relative {
                    (i16::from(target_level) + l).clamp(1, 75) as u8
                } else {
                    l.clamp(1, 75) as u8
                };
                let mut carried = base.clone();
                let reached = raise_to(&mut carried, level)?;
                let mut runs = Vec::new();
                let mut worn = Vec::new();
                for attempt in 0..attempts {
                    // Each attempt draws a new random stream (the skills' own).
                    for _ in 0..=attempt {
                        carried.tactical.skills.roll(50);
                    }
                    let root = output.join("profile-fight");
                    let (mut host, _entry) = fight_host(&mut areas, &root, zone, name, &carried)?;
                    if worn.is_empty() {
                        let b = host.state().inventory;
                        worn = b
                            .weapon
                            .iter()
                            .map(|w| format!("{w:?}"))
                            .chain(
                                world_core::loadout::Slot::ALL
                                    .into_iter()
                                    .skip(1)
                                    .filter_map(|s| b.loadout.get(s))
                                    .map(|i| format!("{i:?}")),
                            )
                            .collect();
                        worn.push(format!("DEF {}", b.loadout.defense()));
                    }
                    let target = nearest_hostile(&host, name)
                        .ok_or(format!("no {name:?} in zone {zone}"))?;
                    runs.push(fight(&mut host, target, 300., |_| false)?);
                }
                let wins: Vec<&Fight> = runs.iter().filter(|f| f.won).collect();
                let n = runs.len().max(1) as f32;
                let sum = |g: &dyn Fn(&Fight) -> u32| runs.iter().map(g).sum::<u32>() as f32;
                let per = |a: f32, b: f32| if b > 0. { a / b } else { 0. };
                let left = if wins.is_empty() {
                    "-".to_string()
                } else {
                    format!(
                        "{:.0}%",
                        wins.iter()
                            .map(|f| f32::from(f.left) / f32::from(f.hp.max(1)))
                            .sum::<f32>()
                            * 100.
                            / wins.len() as f32
                    )
                };
                let hp = runs.first().map_or(0, |f| f.hp);
                report.push(format!(
                    "{} {reached:2} ({hp} HP) | {target_line} | {}/{} | {left} | {:.0} | {:.1}, {:.0}% | {:.1}, {:.0}% | {:.1} ({:.0}) | {:.1} ({:.0}) | {} | C {:.1} ({:.0}) A {:.1}/{:.1} K {:.1} | {}",
                    job.label(),
                    wins.len(),
                    runs.len(),
                    runs.iter().map(|f| f.seconds).sum::<f32>() / n,
                    per(sum(&|f| f.hits.1), sum(&|f| f.hits.0)),
                    per(sum(&|f| f.hits.0) * 100., sum(&|f| f.hits.0 + f.hits.2)),
                    per(sum(&|f| f.taken.1), sum(&|f| f.taken.0)),
                    per(sum(&|f| f.taken.0) * 100., sum(&|f| f.taken.0 + f.taken.2)),
                    sum(&|f| f.skills.0) / n,
                    per(sum(&|f| f.skills.1), sum(&|f| f.skills.0)),
                    sum(&|f| f.monster_moves.0) / n,
                    per(sum(&|f| f.monster_moves.1), sum(&|f| f.monster_moves.0)),
                    (0..6)
                        .map(|i| format!("{:.1}", sum(&|f| f.results[i]) / n))
                        .collect::<Vec<_>>()
                        .join("/"),
                    sum(&|f| f.spells.0) / n,
                    per(sum(&|f| f.spells.2), sum(&|f| f.spells.1)),
                    sum(&|f| f.added[0]) / n,
                    sum(&|f| f.added[1]) / n,
                    sum(&|f| f.counters) / n,
                    worn.join(" "),
                ));
                eprintln!("{}", report.last().unwrap());
            }
        }
    }
    let text = report.join("\n");
    println!("{text}");
    std::fs::write(output.join("report.txt"), text).map_err(|e| e.to_string())
}

#[cfg(test)]
mod end_event_tests {
    //! The mission walk-through sends `EndEvent` as play does; the
    //! authority still places only events it started.
    use super::*;
    use world_core::{
        area::{Actor, Binding, Definition, Role},
        authority::Authority,
        collision::CollisionWorld,
        event_placement::{End, Run, Service},
    };

    struct Keeps;
    impl Service for Keeps {
        fn run(&self, _: &Run, _: &CollisionWorld) -> Result<End, String> {
            Ok(End {
                finished: true,
                mode: 0x2003,
                player: Some((Vec3::new(4.5, 0., -3.), 1.5)),
                grounded: false,
                in_other_area: false,
                npcs: Vec::new(),
            })
        }
    }

    fn cue(zone: u16, event: u16) -> ne::Cue {
        ne::Cue {
            nation: Nation::Windurst,
            rank: 1,
            step: 0,
            advances: true,
            zone,
            event,
            params: [0; 8],
            outcome: Outcome::Always,
        }
    }

    #[test]
    fn walk_through_event_end_is_placed_only_for_a_server_started_event() {
        let scene = world_core::campaign::SOUTHERN_SAN_DORIA;
        let authority = Authority::new_area(
            CollisionWorld::new([
                [[-60., 0., -60.], [60., 0., 60.], [60., 0., -60.]],
                [[-60., 0., -60.], [-60., 0., 60.], [60., 0., 60.]],
            ]),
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
                    vec![Actor {
                        id: 0x010e_6010,
                        source_row: 16,
                        name: "Guard".into(),
                        home: Vec3::new(10., 0., 10.),
                        radius: 0.3,
                        height: 1.8,
                        role: Role::Interactable,
                    }],
                    Vec3::ZERO,
                )
                .unwrap(),
            ),
        )
        .unwrap()
        .with_event_service(Arc::new(Keeps));
        let root =
            std::env::temp_dir().join(format!("ffxi-mission-end-event-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let store = SaveStore::new(&root, scene);
        let mut entry = world_host::identity::CharacterEntry::load(&root);
        let mut host = Host::new(authority, entry.gate(), store);
        entry.enter("Mission".into()).unwrap();
        host.begin_shared_character(&entry).unwrap();
        let before = host.state().player.position;
        // No server rule started 230/77: refused, the player stays.
        let line = end_event(&mut host, &cue(230, 77)).unwrap();
        assert!(
            line.ends_with(
                "refused NotStarted; pre-event pose kept; 0 NPC end positions committed"
            ),
            "{line}"
        );
        assert_eq!(host.state().player.position, before);
        // The area's opening is server-started: placed from the run.
        let line = end_event(&mut host, &cue(230, 503)).unwrap();
        assert!(line.contains("placed (stand band)"), "{line}");
        assert_eq!(host.state().player.position, Vec3::new(4.5, 0., -3.));
        assert_eq!(host.state().player.heading, 1.5);
        assert_eq!(placement_line(None), "no authority report");
        let _ = std::fs::remove_dir_all(&root);
    }
}
