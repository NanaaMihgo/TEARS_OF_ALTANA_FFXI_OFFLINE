//! Garrison in play (`crate::side_systems::garrison`): the overseer's rows,
//! the waves, the level cap (`bcnm_actions::settle_level_cap`) and the end.
use super::*;
use crate::quest_spawns::Caller;
use crate::side_systems::garrison as gn;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Act {
    Hold,
    GiveUp,
    Collect,
}

fn act(a: Act) -> super::Act {
    super::Act::Garrison(a)
}

/// The overseer `id` of the character's own nation at a garrison's outpost.
fn overseer(state: &State, id: u32) -> Option<&'static gn::Site> {
    let zone = zone_of(state)?;
    let wn::Role::Overseer(_, nation) = wn::site_for(zone, id)?.role else {
        return None;
    };
    let own = field_drop_actions::nation_rank(state).0;
    (nation as u8 == own).then_some(())?;
    gn::site(zone)
}

fn today(state: &State) -> u32 {
    crate::side_systems::day(state.clock.ticks())
}

pub(super) fn rows(state: &State, id: u32) -> Vec<Row> {
    let Some(site) = overseer(state, id) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let owed = state.side.garrison.owed;
    if owed != 0 {
        out.push(Row::new(
            format!("Garrison: receive {}", amount(owed, 1)),
            act(Act::Collect),
        ));
    }
    if state.side_run.garrison.is_some() {
        out.push(Row::new("Garrison: give the outpost up", act(Act::GiveUp)));
        return out;
    }
    let rank = field_drop_actions::nation_rank(state).1;
    let wait = state.side.garrison.wait(today(state));
    let blocker = if rank < gn::RANK {
        Some(format!("Needs rank {}", gn::RANK))
    } else if owed != 0 {
        Some("Receive your reward first".into())
    } else if wait > 0 {
        Some(format!("In {wait} Vana'diel days"))
    } else if super::super::bcnm_actions::busy(state) || state.career.level_cap().is_some() {
        Some("Not now".into())
    } else {
        lacking(state, &[(site.item, 1)])
    };
    let cap = match site.cap {
        99 => "no level cap".into(),
        c => format!("level cap {c}"),
    };
    out.push(
        Row::new(
            format!("Garrison: hand over {} ({cap})", amount(site.item, 1)),
            act(Act::Hold),
        )
        .unless(blocker),
    );
    out
}

pub(super) fn take(state: &mut State, id: u32, a: Act) -> bool {
    let Some(site) = overseer(state, id) else {
        return false;
    };
    match a {
        Act::Collect => {
            let owed = state.side.garrison.owed;
            if owed == 0 || !give(state, owed, 1) {
                return false;
            }
            state.side.garrison.owed = 0;
        }
        Act::GiveUp => end(state, false),
        Act::Hold => {
            if !state.fish_take(site.item, 1) {
                return false;
            }
            let now = state.clock.ticks();
            state.side.garrison.next = today(state) + gn::WEEK;
            state.side_run.garrison = Some(gn::Run::start(site.zone, now));
            log(
                state,
                Event::new(
                    "Garrison: the beastmen will be here in {0} seconds. Hold the outpost!",
                    [(gn::GROUP / 60) as i32, 0, 0, 0],
                ),
            );
        }
    }
    true
}

/// The one under way is over.
fn end(state: &mut State, won: bool) {
    let Some(run) = state.side_run.garrison.take() else {
        return;
    };
    let site = run.site();
    for m in &site.mobs {
        if state.round_for_actor(m.id).is_some_and(|r| r.active()) {
            super::super::aggro_actions::stop(state, m.id);
        }
    }
    if !won {
        log(
            state,
            Event::owned(&site.lost, "The garrison is over.", [0; 4]),
        );
        return;
    }
    log(
        state,
        Event::owned(&site.won, "The outpost is held!", [0; 4]),
    );
    if state.wallet.credit(site.gil()) {
        let gil = site.gil() as i32;
        log(state, Event::new("You obtain {0} gil.", [gil, 0, 0, 0]));
    }
    let draw = draws(state, site.mobs[0].id)();
    let trial = &*state;
    let item = site.reward(draw, |i| trial.clone().fish_give(i, 1));
    if item != 0 && !give(state, item, 1) {
        state.side.garrison.owed = item;
        log(state, Event::new("The overseer keeps it for you.", [0; 4]));
    }
}

/// Whether attacker `id` stands now.
pub(crate) fn up(state: &State, id: u32) -> bool {
    let now = state.clock.ticks();
    state.side_run.garrison.is_some_and(|r| r.up(id, now))
}

/// Whether attacker `id` joins its wave unseen, up later.
pub(crate) fn reserve(state: &State, id: u32) -> bool {
    state.side_run.garrison.is_some_and(|r| r.wants(id)) && !up(state, id)
}

/// The level cap of the one under way, 0 for none.
pub(crate) fn level_cap(state: &State) -> u8 {
    state
        .side_run
        .garrison
        .map(|r| r.site().cap)
        .filter(|c| *c < 99)
        .unwrap_or(0)
}

pub(super) fn defeated(state: &mut State, id: u32) {
    let now = state.clock.ticks();
    let Some(run) = state.side_run.garrison.as_mut() else {
        return;
    };
    let wave = run.wave;
    let fell = run.defeat(id, now);
    let next = run.wave;
    match fell {
        Some(true) => end(state, true),
        Some(false) if next != wave => log(
            state,
            Event::new(
                "Garrison: wave {0} of {1} is coming.",
                [i32::from(next) + 1, i32::from(gn::WAVES), 0, 0],
            ),
        ),
        _ => {}
    }
}

pub(super) fn tick(state: &mut State) {
    let Some(run) = state.side_run.garrison else {
        return;
    };
    let now = state.clock.ticks();
    if state.health.hp == 0 || now >= run.until {
        end(state, false);
        return;
    }
    // Whoever has come makes for the character.
    if run.joined && now.is_multiple_of(30) {
        for m in &run.site().mobs {
            if run.up(m.id, now)
                && state.quest_spawn_present(m.id)
                && state.round_for_actor(m.id).is_none_or(|r| !r.active())
            {
                super::super::aggro_actions::admit(state, m.id, 0);
            }
        }
    }
}

impl Authority {
    /// Monsters `wanted` of `caller` join the area once nothing fights, and
    /// those of theirs there before leave it first (`afresh`, or none is
    /// wanted). `None`: not now; `Some(false)`: no owned floor bears them.
    pub(super) fn call_up(&mut self, caller: Caller, wanted: &[u32], afresh: bool) -> Option<bool> {
        let state = self.state.as_ref();
        let zone = zone_of(state)?;
        if super::super::bcnm_actions::fighting(state) || state.conversation.is_open() {
            return None;
        }
        let there = crate::quest_spawns::zone_spawns(zone)
            .any(|s| s.caller == caller && state.quest_spawn_present(s.id));
        if there && (afresh || wanted.is_empty()) {
            self.dismiss_quest_spawns().ok()?;
        }
        if wanted.is_empty() {
            return Some(true);
        }
        let called = self.summon_quest_spawns().is_ok();
        let state = self.state.as_ref();
        Some(called && wanted.iter().all(|m| state.quest_spawn_present(*m)))
    }

    /// The wave under way joins the area, and the attackers of a former one
    /// or of an ended garrison leave it.
    pub(crate) fn settle_garrison(&mut self) {
        let state = self.state.as_ref();
        let Some(site) = zone_of(state).and_then(gn::site) else {
            return;
        };
        let run = state.side_run.garrison;
        let there = |m: u32| state.quest_spawn_present(m);
        let wanted: Vec<u32> = site
            .mobs
            .iter()
            .map(|m| m.id)
            .filter(|m| run.is_some_and(|r| r.wants(*m)))
            .collect();
        let joined = run.is_some_and(|r| r.joined);
        let settled = match run {
            None => !site.mobs.iter().any(|m| there(m.id)),
            Some(_) => joined && wanted.iter().all(|m| there(*m)),
        };
        if settled {
            return;
        }
        let Some(whole) = self.call_up(Caller::Garrison, &wanted, !joined) else {
            return;
        };
        let state = self.state.as_mut();
        if whole {
            if let Some(r) = state.side_run.garrison.as_mut() {
                r.joined = true;
            }
        } else if let Some(r) = state.side_run.garrison.take() {
            // No owned floor bears them: the outpost was never stormed.
            state.side.garrison.next = 0;
            state.fish_give(r.site().item, 1);
            log(
                state,
                Event::new("The beastmen do not come after all.", [0; 4]),
            );
        }
    }
}
