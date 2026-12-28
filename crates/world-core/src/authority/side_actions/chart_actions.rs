//! The Brigand's Chart, the Pirate's Chart and Zaldon's fish in play
//! (`crate::side_systems::charts`).
use super::*;
use crate::quest_spawns::Caller;
use crate::side_systems::charts::{self as ch, lines, Run};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Act {
    /// Zaldon opens the fish of this row of the table.
    Fish(u8),
    /// The chart is given back to the sea.
    Give,
    Cast,
    OpenBox,
}

fn act(a: Act) -> super::Act {
    super::Act::Chart(a)
}

/// The ??? `id`: 0 the Brigand's, 1 the Pirate's.
fn spot(zone: u16, id: u32) -> Option<usize> {
    ch::SPOTS.iter().position(|s| (s.0, s.1) == (zone, id))
}

pub(super) fn is_actor(zone: u16, id: u32) -> bool {
    (zone, id) == ch::ZALDON || spot(zone, id).is_some()
}

pub(super) fn markers(
    collision: &crate::collision::CollisionWorld,
    zone: u16,
) -> Vec<super::super::Npc> {
    ch::SPOTS
        .iter()
        .filter(|s| s.0 == zone)
        .filter_map(|s| {
            Some(super::super::Npc {
                id: s.1,
                name: "???".into(),
                position: crate::helm::floor(collision, s.2)?,
                pages: vec![String::new()],
            })
        })
        .collect()
}

pub(super) fn words(state: &State, id: u32) -> String {
    if id == ch::ZALDON.1 {
        return "Bring me a fish, and I will see what it has swallowed.".into();
    }
    match state.side_run.chart {
        Some(Run::Brigand { .. }) => "The water shimmers.",
        Some(Run::Box { .. }) => "A barnacled box has been left here.",
        Some(_) => "There is a chill in the air.",
        None => "The sea is calm here.",
    }
    .into()
}

fn companions(state: &State) -> usize {
    crate::party::Member::ALL
        .into_iter()
        .filter(|m| state.career.party().is_active(*m))
        .count()
}

pub(super) fn page(state: &State, zone: u16, id: u32) -> Option<Page> {
    let mut out = Page::default();
    if (zone, id) == ch::ZALDON {
        let short = state.fishing_level() < ch::SKILL;
        for (i, f) in ch::table().fish.iter().enumerate() {
            if state.fish_held(f.item) == 0 {
                continue;
            }
            out.rows.push(
                Row::new(
                    format!("Give {} | {} gil", amount(f.item, 1), f.gil),
                    act(Act::Fish(i as u8)),
                )
                .unless(short.then(|| format!("Needs fishing skill {}", ch::SKILL))),
            );
        }
        return Some(out);
    }
    let which = spot(zone, id)?;
    match state.side_run.chart {
        Some(Run::Brigand { cast, .. }) => {
            let (rod, bait) = state.fishing_gear();
            let blocker = if rod.is_none() {
                Some("Needs a rod in your hands")
            } else if bait.is_none() {
                Some("Needs bait on the hook")
            } else {
                (state.clock.ticks() < cast).then_some("The line is still wet")
            };
            out.rows.push(
                Row::new("Fish in the shimmering water", act(Act::Cast))
                    .unless(blocker.map(Into::into)),
            );
        }
        Some(Run::Box { .. }) => out
            .rows
            .push(Row::new("Open the Barnacled Box", act(Act::OpenBox))),
        Some(_) => {}
        None => {
            let chart = [ch::BRIGAND, ch::PIRATE][which];
            let blocker = if which == 1 && companions(state) > ch::COMPANIONS {
                Some(format!("At most {} companions", ch::COMPANIONS))
            } else if super::super::bcnm_actions::busy(state) || state.career.level_cap().is_some()
            {
                Some("Not now".into())
            } else {
                lacking(state, &[(chart, 1)])
            };
            out.rows.push(
                Row::new(
                    format!(
                        "Give {} back to the sea (level cap {})",
                        amount(chart, 1),
                        ch::LEVEL_CAP
                    ),
                    act(Act::Give),
                )
                .unless(blocker),
            );
        }
    }
    Some(out)
}

/// What is found goes to the bag or the treasure pool, or to the satchel.
fn find(state: &mut State, item: u16, count: u16) {
    let Some(bag) = crate::crafting::bag_item(item) else {
        give(state, item, count);
        return;
    };
    let now = state.clock.ticks();
    for _ in 0..count {
        let events = state
            .treasure
            .deliver(bag, &mut state.inventory, &state.mog_room.bags, now);
        for e in events {
            state.battle.push(now, crate::battle::Kind::FieldDrop(e));
        }
    }
}

pub(super) fn take(state: &mut State, id: u32, a: Act) -> bool {
    let now = state.clock.ticks();
    let mut draw = draws(state, id);
    match a {
        Act::Fish(i) => {
            let Some(f) = ch::table().fish.get(usize::from(i)) else {
                return false;
            };
            if id != ch::ZALDON.1 || !state.fish_take(f.item, 1) {
                return false;
            }
            if let Some((item, count)) = f.found(draw()) {
                find(state, item, count);
            } else {
                log(state, Event::new("There was nothing in it.", [0; 4]));
            }
            if state.wallet.credit(f.gil) {
                let gil = f.gil as i32;
                log(state, Event::new("You obtain {0} gil.", [gil, 0, 0, 0]));
            }
        }
        Act::Give => {
            let Some(which) = zone_of(state).and_then(|z| spot(z, id)) else {
                return false;
            };
            let chart = [ch::BRIGAND, ch::PIRATE][which];
            if !state.fish_take(chart, 1) {
                return false;
            }
            let line = [&lines::BRIGAND_RETURNED, &lines::PIRATE_RETURNED][which];
            let n = [i32::from(chart), 0, 0, 0];
            log(
                state,
                Event::owned(line, "You return the {item0} to the sea.", n),
            );
            state.side_run.chart = Some(if which == 0 {
                Run::Brigand {
                    until: now + ch::BRIGAND_TIME,
                    cast: now,
                    opened: 0,
                }
            } else {
                log(
                    state,
                    Event::owned(&lines::CHILL, "The air turns cold.", [0; 4]),
                );
                Run::Chill {
                    at: now + ch::CHILL,
                }
            });
        }
        Act::Cast => {
            let Some(Run::Brigand {
                until,
                cast,
                opened,
            }) = state.side_run.chart
            else {
                return false;
            };
            if now < cast {
                return false;
            }
            let mut run = Run::Brigand {
                until,
                cast: now + ch::CAST,
                opened,
            };
            if draw().is_multiple_of(4) {
                log(state, Event::new("You did not catch anything.", [0; 4]));
            } else {
                let (found, last) = ch::etui(opened, draw());
                log(state, Event::new("You fish up a Jade Etui.", [0; 4]));
                for (item, count) in found {
                    find(state, item, count);
                }
                if last {
                    end(state);
                    return true;
                }
                run = Run::Brigand {
                    until,
                    cast: now + ch::CAST,
                    opened: opened + 1,
                };
            }
            state.side_run.chart = Some(run);
        }
        Act::OpenBox => {
            if !matches!(state.side_run.chart, Some(Run::Box { .. })) {
                return false;
            }
            for item in ch::barnacled_box(draw) {
                find(state, item, 1);
            }
            state.side_run.chart = None;
        }
    }
    true
}

/// The one under way is over.
fn end(state: &mut State) {
    if state.side_run.chart.take().is_none() {
        return;
    }
    for m in &ch::table().mobs {
        if state.round_for_actor(m.id).is_some_and(|r| r.active()) {
            super::super::aggro_actions::stop(state, m.id);
        }
    }
    log(state, Event::new("The sea is calm again.", [0; 4]));
}

pub(crate) fn up(state: &State, id: u32) -> bool {
    state.side_run.chart.is_some_and(|r| r.up(id))
}

pub(crate) fn level_cap(state: &State) -> u8 {
    match state.side_run.chart {
        Some(r) if r.capped() => ch::LEVEL_CAP,
        _ => 0,
    }
}

pub(super) fn defeated(state: &mut State, id: u32) {
    let now = state.clock.ticks();
    if state
        .side_run
        .chart
        .as_mut()
        .is_some_and(|r| r.defeat(id, now))
    {
        log(
            state,
            Event::new("A Barnacled Box is washed up at the ???.", [0; 4]),
        );
    }
}

pub(super) fn tick(state: &mut State) {
    let Some(run) = state.side_run.chart else {
        return;
    };
    let now = state.clock.ticks();
    if state.health.hp == 0 {
        end(state);
        return;
    }
    match run {
        Run::Brigand { until, .. } | Run::Box { until } | Run::Fight { until, .. }
            if now >= until =>
        {
            end(state);
        }
        Run::Chill { at } => {
            let here = ch::SPOTS[1].2;
            let far = state
                .player
                .position
                .xz()
                .distance(Vec2::new(here[0], here[2]));
            if far > ch::REACH && now.is_multiple_of(300) {
                log(
                    state,
                    Event::owned(
                        &lines::STRAYED,
                        "You are too far from where you gave the chart back.",
                        [0; 4],
                    ),
                );
            }
            if now >= at {
                if far > ch::REACH {
                    end(state);
                } else {
                    state.side_run.chart = Some(Run::Fight {
                        until: now + ch::FIGHT,
                        fallen: 0,
                        joined: false,
                    });
                }
            }
        }
        Run::Fight { joined: true, .. } if now.is_multiple_of(30) => {
            for m in &ch::table().mobs {
                if run.up(m.id)
                    && state.quest_spawn_present(m.id)
                    && state.round_for_actor(m.id).is_none_or(|r| !r.active())
                {
                    super::super::aggro_actions::admit(state, m.id, 0);
                }
            }
        }
        _ => {}
    }
}

impl Authority {
    /// The Pirate's Chart's three join the area when they are due and leave
    /// it when it is over.
    pub(crate) fn settle_charts(&mut self) {
        let state = self.state.as_ref();
        if zone_of(state) != Some(ch::SPOTS[1].0) {
            return;
        }
        let run = state.side_run.chart;
        let there = |m: u32| state.quest_spawn_present(m);
        let wanted: Vec<u32> = ch::table()
            .mobs
            .iter()
            .map(|m| m.id)
            .filter(|m| run.is_some_and(|r| r.up(*m)))
            .collect();
        let settled = match run {
            Some(Run::Fight { joined, .. }) => joined && wanted.iter().all(|m| there(*m)),
            _ => !ch::table().mobs.iter().any(|m| there(m.id)),
        };
        if settled {
            return;
        }
        let Some(whole) = self.call_up(Caller::Chart, &wanted, false) else {
            return;
        };
        let state = self.state.as_mut();
        if !whole {
            // No owned floor bears them: the chart comes back.
            end(state);
            state.fish_give(ch::PIRATE, 1);
        } else if let Some(Run::Fight { joined, .. }) = state.side_run.chart.as_mut() {
            *joined = true;
        }
    }
}
