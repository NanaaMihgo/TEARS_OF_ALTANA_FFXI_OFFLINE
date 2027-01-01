//! Gate N1: the host side of the owned-event nation missions
//! (`crate::nation_events`). The engine is the server: talking to a mission
//! NPC names the owned event presentation plays (`battle::Kind::MissionCue`,
//! through the cutscene player); a step whose outcome the event decides (a
//! gate guard's accept or mission menu) waits for
//! `Command::MissionEventResult` with zone work 0x1001; any other step is
//! carried out at once. Arrivals and defeats carry out the objective steps.
//! Only the existing `other_nations` record changes (rank, stage, active).
use super::*;
use crate::nation_events::{self as ne, Outcome};

/// How many of the served rank's collection the character holds, each once,
/// with the stage it begins at.
fn parts(state: &State) -> Option<(crate::other_nations::Nation, u8, usize)> {
    let (line, p) = state.other_nations.line()?;
    let (first, items) = ne::collection(line.nation, line.rank, p.active(), p.stage())?;
    let held = items.iter().filter(|id| state.fish_held(**id) > 0).count();
    Some((line.nation, first, held))
}

/// The stage of a collection follows what the bag holds.
pub(super) fn settle_parts(state: &mut State) {
    let Some((nation, first, held)) = parts(state) else {
        return;
    };
    let stage = first + held as u8;
    if state.other_nations.progress(nation).stage() != stage {
        state.other_nations.collect(nation, stage);
        refresh_pages(state);
    }
}

/// Whether the served nation's step `step` hands over its collection now,
/// and the items.
fn hands_over(state: &State, step: usize) -> Option<&'static [u16]> {
    let (line, p) = state.other_nations.line()?;
    let (_, items) = ne::collection(line.nation, line.rank, p.active(), p.stage())?;
    (!matches!(line.step(step)?.trigger, ne::Trigger::Collect { .. })).then_some(items)
}

/// Carry out the served nation's next step, logging it and paying the rank's
/// reward when it completes the rank.
pub(super) fn perform(state: &mut State, nation: crate::other_nations::Nation) -> bool {
    let Some((line, p)) = state.other_nations.line() else {
        return false;
    };
    ne::next_step(line, p.active(), p.stage()).is_some_and(|step| perform_step(state, nation, step))
}

/// [`perform`] with the step chosen where the line forks.
fn perform_step(state: &mut State, nation: crate::other_nations::Nation, step: usize) -> bool {
    let Some((line, progress)) = state
        .other_nations
        .line()
        .filter(|(l, _)| l.nation == nation)
    else {
        return false;
    };
    // A saved stage past the line's end (a valid record from another table
    // revision) has no next step: nothing to carry out.
    let Some(done_step) = line.step(step) else {
        return false;
    };
    let choice = step;
    let step = step as u8;
    let rank = progress.rank() + 1;
    // The step after a collection hands its parts over.
    let handed = hands_over(state, choice).unwrap_or_default();
    if handed.iter().any(|id| state.fish_held(*id) == 0) {
        return false;
    }
    let mut next = state.other_nations;
    let Some(done) = next.perform_choice(nation, choice) else {
        return false;
    };
    // A generic arrival or report cannot bypass an adopted orb objective.
    // Prepare the legacy key delta before publishing any progress or reward;
    // the objective's own transaction must supply matching individual keys.
    let mut keys = state.key_items;
    for k in done_step.take {
        keys.take(*k);
    }
    for k in done_step.grant {
        keys.grant(*k);
    }
    if state.windurst_charge.validate_records(next, &keys).is_err() {
        return false;
    }
    if let crate::other_nations::Performed::Completed(row) = done {
        if !state.wallet.credit(row.gil) {
            return false;
        }
    }
    state.other_nations = next;
    if state.windurst_experiment_capability.is_some() {
        state.windurst_experiment.adopt(next);
    }
    // Gate N2: the key items the step hands over or takes back (a key the
    // character does not hold, e.g. a save from before N2, is skipped).
    state.key_items = keys;
    for id in handed {
        state.fish_take(*id, 1);
    }
    let roll = state.clock.ticks().wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 40;
    if let Some((item, count)) = ne::gifts(nation, rank, step, roll) {
        give(state, item, count);
    }
    state.battle.push(
        state.clock.ticks(),
        crate::battle::Kind::MissionStep { nation, rank, step },
    );
    if let crate::other_nations::Performed::Completed(row) = done {
        state.battle.push(
            state.clock.ticks(),
            crate::battle::Kind::RegionalReward {
                giver: ne::line(nation, rank)
                    .and_then(|l| l.steps.last())
                    .and_then(|s| match s.trigger {
                        ne::Trigger::Talk(t) => t.first().map(|t| t.npc.id),
                        _ => None,
                    })
                    .unwrap_or(0),
                gil: row.gil,
            },
        );
    }
    // Whoever the next step names answers at once, in this area too.
    refresh_pages(state);
    true
}

/// Give `count` of `item`, telling the log; without room it says so.
fn give(state: &mut State, item: u16, count: u16) -> bool {
    use crate::battle::Kind;
    let given = state.fish_give(item, count);
    let kind = match crate::inventory::Item::decode(u32::from(item)) {
        Ok(item) if given => Kind::RewardObtained { item, count },
        _ if given => Kind::TreasureFound(item),
        _ => Kind::LimitBreakEvent("You have no room for what you were offered."),
    };
    state.battle.push(state.clock.ticks(), kind);
    given
}

fn say(state: &mut State, line: &'static str) {
    state.battle.push(
        state.clock.ticks(),
        crate::battle::Kind::LimitBreakEvent(line),
    );
}

const TELEPOINT_IDLE: &str = "The Telepoint would drink the light of a crystal traded to it.";

/// A crag's Telepoint empties one crystal into a Faded Crystal (LandSandBoat:
/// for anyone, at any time). A trade offers the crystal; ENGINE: while Cid
/// waits for the faded crystal, a talk with a crystal in the bag does too.
fn telepoint(state: &mut State, npc: u32) -> bool {
    if !ne::TELEPOINTS.iter().any(|t| t.id == npc) {
        return false;
    }
    const FADED: u16 = ne::FADED_CRYSTAL as u16;
    let wanted = state.other_nations.line().is_some_and(|(l, p)| {
        ne::collection(l.nation, l.rank, p.active(), p.stage())
            .is_some_and(|(_, items)| items == [FADED])
    }) && state.fish_held(FADED) == 0;
    let mut page = TELEPOINT_IDLE;
    if state.trade_offer.is_some() || wanted {
        let crystal = ne::CRYSTALS
            .into_iter()
            .find(|id| super::quest_log_actions::held(state, *id) > 0);
        if let Some(crystal) = crystal {
            // The room first: a crystal is never lost.
            page = if !state.fish_give(FADED, 1) {
                "Make room in your bag for a Faded Crystal."
            } else {
                state.fish_take(crystal, 1);
                if let Ok(item) = crate::inventory::Item::decode(u32::from(FADED)) {
                    state.battle.push(
                        state.clock.ticks(),
                        crate::battle::Kind::RewardObtained { item, count: 1 },
                    );
                }
                settle_parts(state);
                "The Telepoint empties your crystal, leaving a Faded Crystal."
            };
        }
    }
    if let Some(n) = state.npcs.iter_mut().find(|n| n.id == npc) {
        n.pages = vec![page.into()];
    }
    true
}

/// The Palborough Mines refinery for a mission that wants Mythril Sand
/// (Windurst 2-3): a Pickaxe at the Mythril Seam gives Mine Gravel, the
/// Refiner Lid takes it, and the two levers turn it into the sand.
/// ENGINE-AUTHORED as Journey Abroad's (`nation_mission::journey`): the
/// seam never fails, and what the machine holds is lost on leaving.
fn refinery(state: &mut State, npc: u32) -> bool {
    use crate::nation_mission::journey::{LID, LOWER_LEVER, SEAM, UPPER_LEVER};
    const PICKAXE: u16 = 605;
    const GRAVEL: u16 = 597;
    const SAND: u16 = 599;
    if ![SEAM, LID, UPPER_LEVER, LOWER_LEVER].contains(&npc)
        || !state.other_nations.line().is_some_and(|(l, p)| {
            ne::collection(l.nation, l.rank, p.active(), p.stage())
                .is_some_and(|(_, items)| items == [SAND])
        })
    {
        return false;
    }
    let offered = |state: &State, id| super::quest_log_actions::held(state, id) > 0;
    let line = if state.fish_held(SAND) > 0 {
        "You hold the Mythril Sand already."
    } else if npc == SEAM {
        if state.fish_held(GRAVEL) > 0 {
            "Put your Mine Gravel in the Refiner Lid first."
        } else if !offered(state, PICKAXE) {
            "You need a Pickaxe to dig here."
        } else if !state.fish_give(GRAVEL, 1) {
            "Make room in your bag for the Mine Gravel."
        } else {
            state.fish_take(PICKAXE, 1);
            "Your Pickaxe breaks loose some Mine Gravel."
        }
    } else if npc == LID {
        if state.refiner == 0 && offered(state, GRAVEL) && state.fish_take(GRAVEL, 1) {
            state.refiner = 1;
            "The gravel goes into the refiner. Pull the upper lever."
        } else {
            "The Refiner Lid takes Mine Gravel."
        }
    } else if npc == UPPER_LEVER {
        if state.refiner == 1 {
            state.refiner = 2;
            "The refiner grinds the gravel. Pull the lower lever."
        } else {
            "Nothing happens."
        }
    } else if state.refiner == 2 {
        if state.fish_give(SAND, 1) {
            state.refiner = 0;
            settle_parts(state);
            "Mythril Sand falls out of the machine."
        } else {
            "Make room in your bag for the Mythril Sand."
        }
    } else {
        "Nothing happens."
    };
    say(state, line);
    true
}

/// The mission battlefield (`crate::bcnm` key) the served rank's next step
/// fights in the loaded area, and its entrance.
pub(super) fn mission_fight(state: &State) -> Option<(&'static str, u32)> {
    let (line, p) = state.other_nations.line()?;
    let zone = state.area.as_ref()?.binding().area_ordinal;
    ne::fight(line.nation, line.rank, p.active(), p.stage(), zone).map(|(k, n)| (k, n.id))
}

/// Mission battlefield `key` won: the step that asked for it is done.
pub(super) fn fight_won(state: &mut State, key: &str) -> bool {
    let nation = state.other_nations.nation();
    mission_fight(state).is_some_and(|(k, _)| k == key) && nation.is_some_and(|n| perform(state, n))
}

/// Talking to `npc`: the cue of the served rank, if the NPC has one now.
pub(super) fn talk(state: &mut State, npc: u32) -> bool {
    if telepoint(state, npc) || refinery(state, npc) {
        return true;
    }
    if let Some(result) = super::windurst_charge_actions::talk(state, npc) {
        return result;
    }
    if let Some(result) = super::windurst_experiment_actions::talk(state, npc) {
        return result;
    }
    settle_parts(state);
    let Some((line, progress)) = state.other_nations.line() else {
        return false;
    };
    let Some(cue) = ne::talk_cue(
        line.nation,
        line.rank,
        progress.active(),
        progress.stage(),
        npc,
    ) else {
        return false;
    };
    // A mission is offered once the rank points it needs are held.
    if cue.advances
        && ne::accepts(line, usize::from(cue.step))
        && super::rank_point_actions::held_back(state, npc)
    {
        return true;
    }
    // A trade must offer what the step takes.
    if cue.advances
        && state.trade_offer.is_some()
        && hands_over(state, usize::from(cue.step)).is_some_and(|items| {
            items
                .iter()
                .any(|id| super::quest_log_actions::held(state, *id) == 0)
        })
    {
        return false;
    }
    state.battle.push(
        state.clock.ticks(),
        crate::battle::Kind::MissionCue {
            nation: cue.nation,
            rank: cue.rank,
            step: cue.step,
            npc,
            advances: cue.advances,
        },
    );
    let Some(step) = line.step(usize::from(cue.step)) else {
        return false;
    };
    let page = if !cue.advances {
        step.journal.to_owned()
    } else if cue.outcome == Outcome::Always {
        perform_step(state, line.nation, usize::from(cue.step));
        step.log.to_owned()
    } else {
        state.mission_pending = Some(cue);
        format!("Mission {}: {}. {}", step.mission, step.title, step.journal)
    };
    if let Some(n) = state.npcs.iter_mut().find(|n| n.id == npc) {
        n.pages = vec![page];
    }
    true
}

/// The outcome of the pending event.
pub(super) fn result(state: &mut State, played: bool, work: i32) -> bool {
    if state.windurst_charge_pending.is_some() {
        return false;
    }
    if let Some(result) = super::windurst_experiment_actions::result(state, played) {
        return result;
    }
    let Some(cue) = state.mission_pending.take() else {
        return false;
    };
    // The pending cue must still be the served rank's next step.
    let still = state.other_nations.line().is_some_and(|(line, p)| {
        line.nation == cue.nation
            && line.rank == cue.rank
            && ne::choices(line, p.active(), p.stage()).any(|s| s == usize::from(cue.step))
    });
    if !still || (played && !cue.outcome.accepts(work)) {
        return false;
    }
    perform_step(state, cue.nation, usize::from(cue.step))
}

/// Arriving in the loaded area carries out an arrival step.
pub(super) fn arrive(state: &mut State) -> bool {
    if super::windurst_experiment_actions::blocks_stand_in_arrival(state) {
        return false;
    }
    let (Some((line, progress)), Some(zone)) = (
        state.other_nations.line(),
        state.area.as_ref().map(|a| a.binding().area_ordinal),
    ) else {
        return false;
    };
    let Some(step) = ne::arrival(
        line.nation,
        line.rank,
        progress.active(),
        progress.stage(),
        zone,
    ) else {
        return false;
    };
    let scene = line
        .step(step)
        .and_then(|s| Some((s.trigger.events().first()?, s.params)));
    if !perform(state, line.nation) {
        return false;
    }
    if let Some((scene, params)) = scene {
        play(state, scene, params);
    }
    true
}

/// The arrival scene `scene` of the loaded area, for presentation.
fn play(state: &mut State, scene: &ne::Talk, params: [i32; 8]) {
    let serial = state.maw_event.map_or(1, |(_, _, s, _)| s + 1);
    let params = scene.params.unwrap_or(params);
    state.maw_event = Some((
        scene.npc.zone,
        scene.event,
        serial,
        (params != [0; 8]).then_some(params),
    ));
}

impl Authority {
    /// The character entered this area from area `from` (the host's travel):
    /// a mission's scene that only reminds.
    pub fn mission_arrival(&mut self, from: Option<u16>) -> bool {
        let state = self.state.as_mut();
        let (Some((line, p)), Some(from), Some(zone)) = (
            state.other_nations.line(),
            from,
            state.area.as_ref().map(|a| a.binding().area_ordinal),
        ) else {
            return false;
        };
        let scene = ne::arrival_reminder(line.nation, line.rank, p.active(), p.stage(), from, zone);
        if let Some(scene) = &scene {
            play(state, scene, [0; 8]);
        }
        scene.is_some()
    }
}

/// A geyser under the player's feet throws them up its ledge
/// (`crate::geysers`), and Cid's device takes its reading there.
pub(super) fn geyser(state: &mut State) {
    use crate::{falling::Motion, geysers};
    let zone = state.area.as_ref().map(|a| a.binding().area_ordinal);
    let Some(zone) = zone else {
        state.geyser = None;
        return;
    };
    if state.geyser.is_none() && !state.player.motion.airborne() {
        let feet = state.player.position;
        if let Some(i) = geysers::under(zone, feet) {
            state.geyser = Some(geysers::Flight::start(i, feet));
            let line = state.other_nations.line().map(|(line, p)| {
                (
                    line.nation,
                    ne::reading(line.nation, line.rank, p.active(), p.stage(), zone),
                )
            });
            if let Some((nation, true)) = line {
                perform(state, nation);
            }
        }
    }
    if let Some(mut flight) = state.geyser.take() {
        let (at, over) = flight.step();
        state.player.position = at;
        state.player.motion = Motion::Falling {
            origin: at,
            velocity: 0.,
            ticks: 0,
        };
        if !over {
            state.geyser = Some(flight);
        }
    }
}

/// Defeating area actor `npc` carries out a defeat step.
pub(super) fn defeat(state: &mut State, npc: u32) -> bool {
    let (Some((line, progress)), Some(area)) = (state.other_nations.line(), state.area.as_ref())
    else {
        return false;
    };
    let Some(name) = area.actor(npc).map(|a| a.name.clone()) else {
        return false;
    };
    let zone = area.binding().area_ordinal;
    // Admitted multi-enemy objectives are atomic: individual kills, including
    // trusted mission-walk notifications, cannot advance the saved stage.
    if ne::encounter(
        line.nation,
        line.rank,
        progress.active(),
        progress.stage(),
        zone,
    )
    .is_some()
    {
        return false;
    }
    // Gate N3: a battlefield step completes on its boss, inside its formation.
    let boss = state.battle_group.active()
        && ne::battlefield_victory(
            line.nation,
            line.rank,
            progress.active(),
            progress.stage(),
            zone,
            npc,
        )
        .is_some();
    (boss
        || ne::defeat(
            line.nation,
            line.rank,
            progress.active(),
            progress.stage(),
            zone,
            &name,
        )
        .is_some())
        && perform(state, line.nation)
}

/// Settle a complete admitted encounter once, before Group retires its bodies.
/// Loss, timeout and partial kills leave the earned objective unchanged.
pub(super) fn finish_battlefield(state: &mut State) -> bool {
    let Some((line, progress)) = state.other_nations.line() else {
        return false;
    };
    let Some(zone) = state.area.as_ref().map(|a| a.binding().area_ordinal) else {
        return false;
    };
    let Some(e) = ne::encounter(
        line.nation,
        line.rank,
        progress.active(),
        progress.stage(),
        zone,
    ) else {
        return false;
    };
    if state.battle_group.formation_id() != Some(e.formation) {
        return false;
    }
    let Ok(primary) = state.formation_focus() else {
        return false;
    };
    let rounds = state.battle_group.rounds(primary);
    let Ok(f) = crate::battle_group::builtin().and_then(|c| c.current(e.formation)) else {
        return false;
    };
    if !f.members.iter().all(|id| {
        rounds
            .iter()
            .flatten()
            .any(|r| r.opponent.npc_id() == *id && r.outcome == crate::practice::Outcome::Won)
    }) {
        return false;
    }
    let mut changed = false;
    for _ in progress.stage()..=e.last_stage {
        if !perform(state, line.nation) {
            break;
        }
        changed = true;
    }
    changed
}

/// Gate N3: the battlefield formation the served rank's next step enters in
/// the loaded area, if it is one: (formation, entrance).
pub(super) fn battlefield(state: &State) -> Option<(u32, u32)> {
    let (line, progress) = state.other_nations.line()?;
    let zone = state.area.as_ref()?.binding().area_ordinal;
    ne::battlefield(
        line.nation,
        line.rank,
        progress.active(),
        progress.stage(),
        zone,
    )
    .map(|(formation, entrance, _)| (formation, entrance))
}

/// Gate N3: whether a saved battlefield formation belongs to the served
/// rank's battlefield step (a Bastok or Windurst character in the shared
/// San d'Oria battlefields).
pub(super) fn owns_formation(
    other_nations: crate::other_nations::State,
    zone: u16,
    formation: Option<u32>,
) -> bool {
    other_nations.line().is_some_and(|(line, progress)| {
        ne::battlefield(
            line.nation,
            line.rank,
            progress.active(),
            progress.stage(),
            zone,
        )
        .is_some_and(|(f, _, _)| Some(f) == formation)
    })
}

/// The talk pages of the owned mission NPCs in the loaded area: the next
/// step's line while the NPC has a cue for the served rank; a placed NPC
/// (not one of the area's population) without a cue has none, so it cannot
/// be talked to.
pub(super) fn refresh_pages(state: &mut State) {
    super::windurst_experiment_actions::refresh_pages(state);
    super::windurst_charge_actions::refresh_pages(state);
    let Some(area) = state.area.clone() else {
        return;
    };
    let line = state.other_nations.line();
    for n in ne::area_npcs(area.binding().area_ordinal) {
        let cue =
            line.and_then(|(l, p)| ne::talk_cue(l.nation, l.rank, p.active(), p.stage(), n.id));
        let mut page = cue.map(|c| {
            let step = line
                .and_then(|(l, _)| l.step(usize::from(c.step)))
                .expect("a cue names a step");
            if c.advances {
                format!("Mission {} {}: {}", step.mission, step.title, step.journal)
            } else {
                step.journal.to_owned()
            }
        });
        // Gate N3: a battlefield entrance names the step while it is next.
        if let Some((l, p)) = line {
            if ne::battlefield(
                l.nation,
                l.rank,
                p.active(),
                p.stage(),
                area.binding().area_ordinal,
            )
            .is_some_and(|(_, entrance, _)| entrance == n.id)
                || mission_fight(state).is_some_and(|(_, entrance)| entrance == n.id)
            {
                let step = ne::next_step(l, p.active(), p.stage())
                    .and_then(|i| l.step(i))
                    .expect("a battlefield is a step");
                page = Some(format!(
                    "Mission {} {}: {}",
                    step.mission, step.title, step.journal
                ));
            }
        }
        if n.name == "Telepoint" {
            page = Some(TELEPOINT_IDLE.into());
        }
        let placed = area.actor(n.id).is_none();
        if let Some(npc) = state.npcs.iter_mut().find(|x| x.id == n.id) {
            match page {
                Some(page) => npc.pages = vec![page],
                // re806: a mission NPC that is also a Crystal War quest
                // actor (Iron Eater, Fires of Discontent) still answers.
                None if placed
                    && crate::crystal_war::actor(area.binding().area_ordinal, n.id).is_some() =>
                {
                    if npc.pages.is_empty() {
                        npc.pages = vec![crate::lsb_talk::page(&npc.name)];
                    }
                }
                None if placed => npc.pages.clear(),
                None => {}
            }
        }
    }
}
