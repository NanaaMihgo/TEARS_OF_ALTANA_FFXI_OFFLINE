//! Assault in the authority (`crate::assault`): Rytaal's tag menu and
//! settlement, the commanders' orders and Assault point shops (their owned
//! events, answered on the resident channel), the staging point's armband
//! giver and Runic Seal, the mission's clock, monsters and objective, the
//! Rune of Release and the ejection of a failed mission.
//!
//! The key items (the tag, orders, maps and armband) are the quest log's
//! (`crate::quest_log`); the mission, its flags, the points and the
//! missions done are `State::assault` (kept beside the save). The mission
//! under way is session state (`State::assault_run`): the seal starts it,
//! the host carries it into the instance area (`Authority::with_session`),
//! and a character found in an instance area without it is sent out.
use super::*;
use crate::assault::{self as asl, Event, Run};
use crate::warp_network as wn;

fn zone_of(state: &State) -> Option<u16> {
    state.area.as_ref().map(|a| a.binding().area_ordinal)
}

fn log(state: &mut State, event: Event) {
    state
        .battle
        .push(state.clock.ticks(), crate::battle::Kind::Assault(event));
}

fn page(state: &mut State, actor: u32, line: impl Into<String>) {
    let line = line.into();
    if let Some(npc) = state.npcs.iter_mut().find(|n| n.id == actor) {
        npc.pages = vec![line];
    }
}

/// The zone's Runic Seals, armband givers and Runes of Release where their
/// spot stands on this collision: on the floor within 3 m below it (the
/// Azouph Isle seal is a door whose spot stands 2.7 m above the floor
/// before it; ENGINE-AUTHORED placement on that floor).
pub(super) fn markers(collision: &CollisionWorld, zone: u16) -> Vec<Npc> {
    asl::markers(zone)
        .filter_map(|(id, name, at)| {
            let g = collision.ground(Vec2::new(at.x, at.z), at.y + 2.)?;
            (g.height <= at.y + 0.5 && at.y - g.height <= 3.).then(|| Npc {
                id,
                name: name.to_owned(),
                position: Vec3::new(at.x, g.height, at.z),
                pages: vec![match name {
                    "Runic Seal" => asl::text::SEAL.into(),
                    "Rune of Release" => asl::text::RUNE.into(),
                    _ => asl::text::ARMBAND_GIVER.into(),
                }],
            })
        })
        .collect()
}

/// Play owned event `event` of `zone` for `actor` on the resident channel;
/// with `answer`, its answer comes back to [`answer`].
fn play(state: &mut State, zone: u16, actor: u32, event: u16, params: [i32; 8], answer: bool) {
    let serial = state.resident_talk.map_or(1, |c| c.serial + 1);
    state.resident_talk = Some(crate::lsb_talk::Cue {
        zone,
        actor,
        show: crate::lsb_talk::Show::Event { event, params },
        serial,
    });
    if answer {
        state.event_answer = Some(crate::event_answer::Pending {
            zone,
            event,
            serial,
            actor,
            keeps: crate::event_answer::Keeps::IsNot(i32::MIN),
            otherwise: crate::event_answer::Otherwise::Assault,
        });
    }
}

/// Every orders key item (the five areas' and Nyzul Isle's).
fn orders() -> impl Iterator<Item = u16> {
    asl::tables()
        .areas
        .iter()
        .map(|a| a.orders)
        .chain([asl::NYZUL_ORDERS])
}

/// Every map key item (the five areas' and Nyzul Isle's).
fn maps() -> impl Iterator<Item = u16> {
    asl::tables()
        .areas
        .iter()
        .map(|a| a.map)
        .chain([asl::NYZUL_MAP])
}

fn holds_orders(state: &State) -> bool {
    orders().any(|k| state.quest_log.has_key(k))
}

/// Examining `actor`: `true` when it is one of Assault's and answered.
pub(super) fn talk(state: &mut State, actor: u32) -> bool {
    let Some(zone) = zone_of(state) else {
        return false;
    };
    let t = asl::tables();
    if zone == crate::landscapes::AHT_URHGAN_WHITEGATE {
        if actor == t.rytaal.0 {
            rytaal(state, zone, actor);
            return true;
        }
        if let Some(area) = asl::commander(actor) {
            commander(state, zone, actor, area);
            return true;
        }
        return false;
    }
    if let Some(s) = t.staging.iter().find(|s| s.zone == zone) {
        if actor == s.seal {
            seal(state, s);
            return true;
        }
        if actor == s.giver {
            giver(state, s);
            return true;
        }
    }
    if let Some(m) = asl::in_zone(zone).find(|m| m.rune == actor) {
        rune(state, m);
        return true;
    }
    false
}

/// Rytaal: closed below level 50 or before Immortal Sentries is done;
/// back from a mission, its settlement; else his tag menu (event 268).
fn rytaal(state: &mut State, zone: u16, actor: u32) {
    let (_, event, closed) = asl::tables().rytaal;
    let open = state.warp_level() >= asl::LEVEL
        && crate::aht_urhgan_zones::portal_open(state.aht.completed());
    if !open {
        play(state, zone, actor, closed, [0; 8], false);
        return;
    }
    let r = state.assault;
    if r.mission() != 0 && (r.entered() || r.complete() || r.failed()) {
        let mut record = r;
        let done = record.settle();
        state.assault = record;
        for key in maps().chain(orders()) {
            state.quest_log.spend_key(key);
        }
        log(state, Event::Settled(done));
        page(
            state,
            actor,
            if done {
                asl::text::COMPLETE
            } else {
                asl::text::FAILED
            },
        );
        return;
    }
    // ENGINE-AUTHORED: the stock is shown full (no restock clock).
    let tag = state.quest_log.has_key(asl::ID_TAG);
    let params = [2, 3, i32::from(r.mission()), i32::from(tag), 0, 1, 0, 0];
    play(state, zone, actor, event, params, true);
}

/// A commander: with rank 1 or more, the orders and shop menu (its area's
/// event); else its event + 6.
fn commander(state: &mut State, zone: u16, actor: u32, area: &asl::Area) {
    let rank = asl::rank(&state.key_items);
    if rank == 0 {
        play(state, zone, actor, area.event + 6, [0; 8], false);
        return;
    }
    let tag = state.quest_log.has_key(asl::ID_TAG);
    let points = i32::try_from(state.assault.points(area.index)).unwrap_or(i32::MAX);
    let params = [
        i32::from(rank),
        i32::from(tag),
        points,
        i32::from(state.assault.mission()),
        0,
        0,
        0,
        0,
    ];
    play(state, zone, actor, area.event, params, true);
}

/// An Assault menu's answer: Rytaal's or a commander's (`option`, zone
/// work 0x1001 at the event's end).
pub(super) fn answer(state: &mut State, actor: u32, event: u16, option: i32) {
    let (rytaal, tags, _) = asl::tables().rytaal;
    if actor == rytaal && event == tags {
        rytaal_answer(state, option);
    } else if let Some(area) = asl::commander(actor).filter(|a| a.event == event) {
        commander_answer(state, area, option);
    }
}

/// Rytaal's answer: 1 a tag (none held, no mission); 2 a mission given up
/// (its orders held, no tag): the orders go, the tag comes back.
fn rytaal_answer(state: &mut State, option: i32) {
    let tag = state.quest_log.has_key(asl::ID_TAG);
    match option {
        1 if !tag && state.assault.mission() == 0 => {
            state.quest_log.give_key(asl::ID_TAG);
            log(state, Event::TagIssued);
        }
        2 if !tag && holds_orders(state) => {
            for key in orders() {
                state.quest_log.spend_key(key);
            }
            state.quest_log.give_key(asl::ID_TAG);
            state.assault.clear();
            log(state, Event::TagIssued);
        }
        _ => {}
    }
}

/// A commander's answer: low bits 1, mission `option >> 4` (the tag spent
/// for the orders and map); low bits 2, shop row `option >> 14`.
fn commander_answer(state: &mut State, area: &asl::Area, option: i32) {
    match option & 0xf {
        1 => {
            let Ok(id) = u8::try_from(option >> 4) else {
                return;
            };
            if !(area.missions.0..=area.missions.1).contains(&id)
                || !state.quest_log.has_key(asl::ID_TAG)
                || state.assault.mission() != 0
                || holds_orders(state)
            {
                return;
            }
            if asl::mission(id).is_none() {
                log(state, Event::NotCarried);
                return;
            }
            state.quest_log.give_key(area.orders);
            state.quest_log.spend_key(asl::ID_TAG);
            state.quest_log.give_key(area.map);
            state.assault.take(id);
            log(state, Event::Orders(area.index));
        }
        2 => {
            let Some(ware) = u8::try_from(option >> 14)
                .ok()
                .and_then(|slot| asl::ware(area.index, slot))
            else {
                return;
            };
            if !crate::treasure::carried(ware.item) {
                log(state, Event::ShopNotCarried);
            } else if state.assault.points(area.index) < ware.price {
                log(state, Event::ShopPoints);
            } else if !state.fish_give(ware.item, 1) {
                log(state, Event::ShopRoom);
            } else {
                state.assault.spend(area.index, ware.price);
                state.battle.push(
                    state.clock.ticks(),
                    crate::battle::Kind::TreasureFound(ware.item),
                );
            }
        }
        _ => {}
    }
}

/// The armband giver: the Assault Armband to a holder of the area's orders
/// without one (ENGINE-AUTHORED: no Imperial Standing is asked).
fn giver(state: &mut State, s: &asl::Staging) {
    let orders = asl::tables().areas[usize::from(s.area)].orders;
    let line = if state.quest_log.has_key(orders) && !state.quest_log.has_key(asl::ARMBAND) {
        state.quest_log.give_key(asl::ARMBAND);
        log(state, Event::ArmbandIssued);
        asl::text::OBTAINED_ARMBAND
    } else {
        asl::text::ARMBAND_GIVER
    };
    page(state, s.giver, line);
}

/// Why the staging point's seal will not carry this character into
/// `mission` now.
fn seal_reason(state: &State, mission: &asl::Mission) -> Option<String> {
    let r = state.assault;
    let orders = asl::tables().areas[usize::from(mission.area)].orders;
    if !state.quest_log.has_key(orders) || r.mission() != mission.id {
        return Some(asl::text::SEAL.into());
    }
    if r.entered() || r.failed() || r.complete() {
        return Some("Nothing happens...".into());
    }
    if !state.quest_log.has_key(asl::ARMBAND) {
        return Some(asl::text::SEAL.into());
    }
    if state.warp_level() < mission.level {
        return Some(format!(
            "Players who have not reached level {} cannot undertake this mission.",
            mission.level
        ));
    }
    if super::bcnm_actions::busy(state) {
        return Some(
            "You cannot enter at this time. Please wait a while before trying again.".into(),
        );
    }
    if !wn::carried(mission.zone) {
        return Some("This build does not carry that area".into());
    }
    if let Some(reason) = state.warp_lifecycle_blocker() {
        return Some(reason.into());
    }
    state.warp_gate(mission.zone).map(Into::into)
}

/// A warp request of `Network::Assault` index `index` from site `actor`.
fn go(state: &mut State, actor: u32, index: u8) {
    let Some(scene) = state.area.as_ref().map(|a| a.binding().scene) else {
        return;
    };
    state.warp_request = Some(wn::Request {
        key: wn::Key {
            network: wn::Network::Assault,
            index,
        },
        scene,
        site: actor,
        home: state.player.position,
        fee: 0,
    });
    state.moving = false;
}

/// The Runic Seal: into the mission of the orders held, the armband spent.
fn seal(state: &mut State, s: &asl::Staging) {
    let Some(mission) = asl::mission(state.assault.mission()).filter(|m| m.area == s.area) else {
        page(state, s.seal, asl::text::SEAL);
        return;
    };
    if let Some(reason) = seal_reason(state, mission) {
        page(state, s.seal, reason);
        return;
    }
    let Some(index) = asl::way(mission.id, false) else {
        return;
    };
    state.quest_log.spend_key(asl::ARMBAND);
    state.assault.enter();
    state.assault_run = Some(Run::open(mission.id));
    go(state, s.seal, index);
    log(state, Event::Entered(mission.id));
    page(state, s.seal, Event::Entered(mission.id).line());
}

/// The Rune of Release: with the objective met, the points and the loot,
/// and out.
fn rune(state: &mut State, mission: &asl::Mission) {
    let ready = state
        .assault_run
        .is_some_and(|r| r.mission == mission.id && r.done && !r.failed);
    if !ready || state.warp_request.is_some() {
        page(state, mission.rune, asl::text::RUNE);
        return;
    }
    let Some(index) = asl::way(mission.id, true) else {
        return;
    };
    let mut record = state.assault;
    let first = !record.completed(mission.id);
    let points = asl::completion_points(mission.points, record.leader(), first);
    record.finish(mission.area, points);
    state.assault = record;
    log(state, Event::Points(points));
    pay(state, mission);
    state.assault_run = None;
    go(state, mission.rune, index);
    page(
        state,
        mission.rune,
        asl::text::POINTS.replace("{n}", &points.to_string()),
    );
}

/// A completion's loot (the Ancient Lockbox's, ENGINE-AUTHORED: paid as
/// the rune is used): a bag item to the bag (or the treasure pool), a
/// crafting item to the satchel; what the engine does not carry is left
/// out.
fn pay(state: &mut State, mission: &asl::Mission) {
    let now = state.clock.ticks();
    let seed = now.wrapping_mul(0x9e37_79b9_7f4a_7c15)
        ^ u64::from(state.progression.wins).rotate_left(29)
        ^ u64::from(mission.rune);
    for item in mission.roll(seed) {
        if !crate::treasure::carried(item) {
            continue;
        }
        match crate::inventory::Item::decode(u32::from(item)) {
            Ok(bag) if crate::crafting::item(item).is_none_or(|i| i.catalog) => {
                let events = state.treasure.deliver(bag, &mut state.inventory, now);
                for e in events {
                    state.battle.push(now, crate::battle::Kind::FieldDrop(e));
                }
            }
            _ => {
                if state.fish_give(item, 1) {
                    state
                        .battle
                        .push(now, crate::battle::Kind::TreasureFound(item));
                }
            }
        }
    }
}

/// Whether quest monster `id` stands: one of the mission under way's own,
/// in its area, not yet defeated.
pub(super) fn up(state: &State, id: u32) -> bool {
    let zone = zone_of(state);
    state
        .assault_run
        .is_some_and(|r| r.calls(id) && r.definition().is_some_and(|m| Some(m.zone) == zone))
}

/// A won fight against `npc`, one of the mission's monsters: it counts
/// once; the defeat that meets the objective unlocks the rune.
pub(super) fn defeated(state: &mut State, npc: u32) -> bool {
    let Some(mut run) = state.assault_run else {
        return false;
    };
    let Some(met) = run.defeat(npc) else {
        return false;
    };
    state.assault_run = Some(run);
    if met {
        log(state, Event::Unlocked(run.mission));
    }
    true
}

/// Each authority tick: in an instance area, the mission's clock and its
/// failure (100 points, and out); a character there without a mission is
/// sent out.
pub(super) fn tick(state: &mut State) {
    let Some(zone) = zone_of(state) else {
        return;
    };
    let Some(here) = asl::in_zone(zone).next() else {
        // An entry taken here waits for its passage.
        if state.warp_request.is_none() {
            state.assault_run = None;
        }
        return;
    };
    // A passage (or the ejection) under way holds the clock until it lands.
    if state.warp_request.is_some() || state.career.campaign().is_none() {
        return;
    }
    let Some(mut run) = state
        .assault_run
        .filter(|r| r.definition().is_some_and(|m| m.zone == zone))
    else {
        state.assault_run = None;
        if let Some(index) = asl::way(here.id, true) {
            go(state, 0, index);
        }
        return;
    };
    let events = run.tick(state.health.hp == 0);
    state.assault_run = Some(run);
    for e in events {
        log(state, e);
    }
    if run.failed {
        let Some(m) = run.definition() else {
            return;
        };
        state.assault.fail(m.area);
        log(state, Event::Points(asl::FAILURE_POINTS));
        state.assault_run = None;
        if let Some(index) = asl::way(m.id, true) {
            go(state, 0, index);
        }
    }
}

#[cfg(test)]
#[path = "assault_tests.rs"]
mod tests;
