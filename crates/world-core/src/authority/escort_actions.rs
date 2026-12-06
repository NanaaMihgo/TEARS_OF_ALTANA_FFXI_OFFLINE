//! Escorts and NPC allies in the authority (`crate::escort`): an Assault
//! mission's escort and allies stand on arrival, walk and fight each tick,
//! the monsters of the mission that are not fighting the character go for
//! them, and the escort's arrival meets the objective while its escape or
//! fall, or the lead ally's fall, fails the mission. Session state only
//! (`State::escort`).
use super::*;
use crate::assault::{self as asl, Event, Say};
use crate::escort::{self as esc, Body, Follower, Walker};

/// The floor under a spot (within a step's height above it).
fn floor(collision: &CollisionWorld) -> impl Fn(Vec3) -> Option<f32> + '_ {
    move |at: Vec3| {
        collision
            .ground(Vec2::new(at.x, at.z), at.y + esc::STEP_HEIGHT)
            .map(|g| g.height)
    }
}

/// `at` on the floor within 3 m of its height.
fn grounded(collision: &CollisionWorld, at: Vec3) -> Option<Vec3> {
    collision
        .ground(Vec2::new(at.x, at.z), at.y + 3.)
        .filter(|g| (g.height - at.y).abs() <= 3.)
        .map(|g| Vec3::new(at.x, g.height, at.z))
}

/// The HP and strike damage of an escort or ally of `level` (ENGINE: the
/// engine's field level profile, as the mission's rank and file).
fn profile(level: u8) -> (u16, u16) {
    crate::field_spawns::profile(level.clamp(1, 75))
}

/// ENGINE: an ally strikes every 3 seconds.
const ALLY_DELAY: u32 = 3 * esc::TICKS_PER_SECOND;

fn stand(state: &mut State, id: u32, name: &str, at: Vec3, line: &str) {
    let npc = Npc {
        id,
        name: name.into(),
        position: at,
        pages: vec![line.into()],
    };
    match state.npcs.iter_mut().find(|n| n.id == id) {
        Some(n) => *n = npc,
        None => state.npcs.push(npc),
    }
}

/// Arriving in mission `m`'s area with it under way: its escort and allies
/// stand at their spots (those whose spot has no floor are left out).
pub(super) fn arrive(state: &mut State, m: &'static asl::Mission, seed: u64) {
    let mut session = esc::Session {
        mission: m.id,
        ..Default::default()
    };
    if let Some(e) = m.escort.as_ref() {
        if let (Some(at), Some(route)) = (grounded(&state.collision, e.spot()), e.route(seed)) {
            let (hp, _) = profile(e.level);
            session.walker = Some(Walker::new(e.id, at, hp, e.react, e.speed, seed));
            session.route = Some(route);
            stand(state, e.id, e.name, at, asl::text::ESCORT);
        }
    }
    let n = m.allies.len() as u8;
    for (i, a) in m.allies.iter().enumerate() {
        let Some(at) = grounded(&state.collision, a.spot()) else {
            continue;
        };
        let (hp, damage) = profile(a.level);
        let mut f = Follower::new(a.id, at, Body::new(hp), (i as u8, n), damage, ALLY_DELAY);
        f.vital = a.lead;
        session.allies.push(f);
        stand(state, a.id, a.name, at, asl::text::ALLY);
    }
    state.escort = session;
}

/// The monsters going for an escort or ally (they do not roam meanwhile).
pub(super) fn chasers(state: &State) -> impl Iterator<Item = u32> + '_ {
    state.escort.chases.iter().map(|c| c.monster)
}

fn say(state: &mut State, zone: u16, actor: u32, message: Option<u32>) {
    let Some(message) = message else {
        return;
    };
    let serial = state.resident_talk.map_or(1, |c| c.serial + 1);
    state.resident_talk = Some(crate::lsb_talk::Cue {
        zone,
        actor,
        show: crate::lsb_talk::Show::Text { message },
        serial,
    });
}

fn log(state: &mut State, event: Event) {
    state
        .battle
        .push(state.clock.ticks(), crate::battle::Kind::Assault(event));
}

/// The mission fails now (its escort or lead lost).
fn fail(state: &mut State, why: Event) {
    log(state, why);
    if let Some(mut run) = state.assault_run {
        if run.fail() {
            state.assault_run = Some(run);
            log(state, Event::Failed);
        }
    }
}

/// A monster's hit of `damage` on escort or ally `prey`: a fallen ally
/// leaves; the escort's or the lead's fall fails the mission.
pub(super) fn hit(state: &mut State, m: &asl::Mission, prey: u32, damage: u16) {
    let Some(vital) = state.escort.hurt(prey, damage) else {
        return;
    };
    let walker = state.escort.walker.as_ref().is_some_and(|w| w.id == prey);
    if walker {
        fail(state, Event::EscortFell(m.id));
        return;
    }
    state.npcs.retain(|n| n.id != prey);
    if vital {
        fail(state, Event::AllyFell(prey));
    } else {
        log(state, Event::AllyFell(prey));
    }
}

/// One tick of mission `m`'s escort and allies (the mission under way in
/// this area, neither failed nor in passage).
pub(super) fn tick(state: &mut State, m: &'static asl::Mission, zone: u16) {
    if state.escort.mission != m.id || state.escort.is_empty() {
        return;
    }
    let character = state.player.position;
    let facing = state.player.heading;
    let Some(run) = state.assault_run else {
        return;
    };
    // The mission's monsters standing: (id, place, ready).
    let standing: Vec<(u32, Vec3, bool)> = m
        .mobs
        .iter()
        .filter(|o| run.calls(o.id))
        .filter_map(|o| state.area_motion.pose(o.id))
        .filter(|p| p.phase != crate::area_motion::Phase::Defeated)
        .map(|p| {
            (
                p.id,
                p.position,
                p.phase == crate::area_motion::Phase::Ready,
            )
        })
        .collect();
    let collision = state.collision.clone();
    let ground = floor(&collision);

    // The escort.
    let mut events = Vec::new();
    if let (Some(w), Some(route)) = (state.escort.walker.as_mut(), state.escort.route.as_ref()) {
        let seen = standing
            .iter()
            .any(|(_, at, _)| at.distance(w.position) <= esc::NOTICE);
        events = w.tick(route, character, seen, &ground);
    }
    if let Some(e) = m.escort.as_ref() {
        for ev in events {
            let cue = match ev {
                esc::Event::Started => Some(Say::Start),
                esc::Event::Crowded => Some(Say::Crowded),
                esc::Event::Fled(esc::Cause::Monster) => Some(Say::Monster),
                esc::Event::Fled(esc::Cause::Stray) => Some(Say::Stray),
                esc::Event::Tired => Some(Say::Tired),
                esc::Event::Caught => Some(Say::Caught),
                esc::Event::Arrived => Some(Say::Arrived),
                esc::Event::Escaped => Some(Say::Escaped),
                esc::Event::Fallen => None,
            };
            if let Some(cue) = cue {
                say(state, zone, e.id, e.says(cue));
            }
            match ev {
                esc::Event::Arrived => {
                    if let Some(mut r) = state.assault_run {
                        if r.meet() {
                            state.assault_run = Some(r);
                            log(state, Event::Unlocked(m.id));
                        }
                    }
                }
                esc::Event::Escaped => fail(state, Event::Escaped(m.id)),
                _ => {}
            }
        }
    }

    // The allies: beside the character, or at its enemy.
    let enemy = state
        .practice
        .filter(|r| r.active())
        .and_then(|r| state.area_motion.pose(r.opponent.npc_id()))
        .map(|p| p.position);
    let mut strikes = 0u32;
    for a in &mut state.escort.allies {
        if a.tick(character, facing, enemy, &ground) {
            strikes += u32::from(a.damage);
        }
    }
    if strikes > 0 {
        if let Some(r) = state.practice.as_mut() {
            let was = r.active();
            r.support_damage(strikes.min(u32::from(u16::MAX)) as u16);
            // The allies' blow ended the fight: the felled monster is
            // theirs (a race mission's supply).
            if was && !r.active() {
                state.escort.ally_felled = Some(r.opponent.npc_id());
            }
        }
    }

    // The lead ally brought to the mission's goal meets the objective.
    if let Some(goal) = m.goal {
        let goal = Vec3::new(goal[0], -goal[1], goal[2]);
        let there = state
            .escort
            .allies
            .iter()
            .any(|a| a.vital && a.position.distance(goal) <= asl::GOAL_REACH);
        if there {
            if let Some(mut r) = state.assault_run {
                if r.meet() {
                    state.assault_run = Some(r);
                    log(state, Event::Unlocked(m.id));
                }
            }
        }
    }

    // The monsters not fighting the character go for the nearest escort
    // or ally within reach of their aggro, and hit it.
    let prey = state.escort.prey();
    let speed = crate::area_motion::SPEED / esc::TICKS_PER_SECOND as f32;
    let mut chases = std::mem::take(&mut state.escort.chases);
    chases.retain(|c| {
        standing
            .iter()
            .any(|(id, _, ready)| *id == c.monster && *ready)
            && prey.iter().any(|(id, _)| *id == c.prey)
    });
    for (id, at, ready) in &standing {
        if !ready || chases.iter().any(|c| c.monster == *id) {
            continue;
        }
        if let Some((p, _)) = prey
            .iter()
            .filter(|(_, p)| p.distance(*at) <= esc::AGGRO)
            .min_by(|a, b| a.1.distance(*at).total_cmp(&b.1.distance(*at)))
        {
            chases.push(esc::Chase {
                monster: *id,
                prey: *p,
                timer: 0,
            });
        }
    }
    let mut hits = Vec::new();
    for c in &mut chases {
        let (Some((_, at, _)), Some((_, target))) = (
            standing.iter().find(|(id, _, _)| *id == c.monster),
            prey.iter().find(|(id, _)| *id == c.prey),
        ) else {
            continue;
        };
        let away = Vec2::new(at.x - target.x, at.z - target.z).length();
        if away > esc::REACH * 0.8 {
            let to = Vec3::new(target.x, at.y, target.z);
            if let Some(next) = esc::step(*at, to, speed.min(away - esc::REACH * 0.8), &ground) {
                let heading = esc::heading(*at, *target, 0.);
                state.area_motion.walk_ready(c.monster, next, heading);
            }
        }
        if away <= esc::REACH {
            c.timer += 1;
            if c.timer >= esc::HIT_SECONDS * esc::TICKS_PER_SECOND {
                c.timer = 0;
                let damage = crate::enemies::builtin()
                    .ok()
                    .and_then(|b| b.actor(c.monster).ok())
                    .map(|d| d.damage)
                    .unwrap_or(10);
                hits.push((c.prey, damage));
            }
        } else {
            c.timer = 0;
        }
    }
    state.escort.chases = chases;
    for (prey, damage) in hits {
        hit(state, m, prey, damage);
    }

    // Their bodies where they stand.
    for n in &mut state.npcs {
        if let Some((at, _)) = state.escort.pose(n.id) {
            n.position = at;
        }
    }
}
