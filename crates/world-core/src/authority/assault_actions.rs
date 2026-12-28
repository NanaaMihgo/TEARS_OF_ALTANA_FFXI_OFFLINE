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
///
/// A Rune of Release another line also places (Periqia's: the chapter-five
/// stand-in's device, `crate::toau_chapter_five`) is left to that line here;
/// the mission under way moves it to its own place on arrival ([`arrive`]),
/// as LandSandBoat's instance scripts move the rune.
pub(super) fn markers(collision: &CollisionWorld, zone: u16) -> Vec<Npc> {
    asl::markers(zone)
        .filter(|(id, name, _)| {
            *name != "Rune of Release" || !crate::session_actors::registered(*id)
        })
        .filter_map(|(id, name, at)| marker(collision, id, name, at))
        .collect()
}

fn marker(collision: &CollisionWorld, id: u32, name: &str, at: Vec3) -> Option<Npc> {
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
}

/// Arriving in an area with a mission under way there: its Rune of Release
/// stands at the mission's place (moved there when another mission or line
/// placed it elsewhere), a helper's mission's helper and points stand, and
/// a mimic mission's closed chests.
pub(super) fn arrive(state: &mut State) {
    let Some(run) = state.assault_run else {
        return;
    };
    let Some(m) = run.definition().filter(|m| Some(m.zone) == zone_of(state)) else {
        return;
    };
    let helper = m.helper.as_ref().map(|h| {
        (
            h.id,
            h.name,
            Vec3::new(h.at[0], -h.at[1], h.at[2]),
            asl::text::HELPER,
        )
    });
    let veins = m.veins.iter().map(|v| {
        (
            v.id,
            "Mining Point",
            Vec3::new(v.at[0], -v.at[1], v.at[2]),
            asl::text::VEIN,
        )
    });
    let chests = m.mobs.iter().filter(|o| run.closed(o.id)).map(|o| {
        (
            o.id,
            o.name,
            Vec3::new(o.at[0], -o.at[1], o.at[2]),
            asl::text::CHEST,
        )
    });
    // A gate mission's gates still standing, and its hatches.
    let gates = m.gates.iter().filter(|g| run.gate_stands(g.id)).map(|g| {
        (
            g.id,
            g.name,
            Vec3::new(g.at[0], -g.at[1], g.at[2]),
            asl::text::GATE,
        )
    });
    let hatches = m.hatches.iter().map(|h| {
        (
            h.id,
            h.name,
            Vec3::new(h.at[0], -h.at[1], h.at[2]),
            asl::text::HATCH,
        )
    });
    // A find mission's captives and switches.
    let finds = m.finds.iter().map(|f| {
        (
            f.id,
            f.name,
            Vec3::new(f.at[0], -f.at[1], f.at[2]),
            find_page(run, f),
        )
    });
    let stands: Vec<_> = helper
        .into_iter()
        .chain(veins)
        .chain(chests)
        .chain(gates)
        .chain(hatches)
        .chain(finds)
        .collect();
    for (id, name, at, line) in stands {
        let Some(g) = state
            .collision
            .ground(Vec2::new(at.x, at.z), at.y + 2.)
            .filter(|g| (g.height - at.y).abs() <= 3.)
        else {
            continue;
        };
        let npc = Npc {
            id,
            name: name.into(),
            position: Vec3::new(at.x, g.height, at.z),
            pages: vec![line.into()],
        };
        match state.npcs.iter_mut().find(|n| n.id == id) {
            Some(n) => *n = npc,
            None => state.npcs.push(npc),
        }
    }
    // Its escort and allies stand (`crate::escort`).
    if m.escort.is_some() || !m.allies.is_empty() {
        let seed = state.clock.ticks().wrapping_mul(0x9e37_79b9_7f4a_7c15)
            ^ u64::from(state.progression.wins).rotate_left(31)
            ^ u64::from(m.id);
        super::escort_actions::arrive(state, m, seed);
    }
    let Some(npc) = marker(&state.collision, m.rune, "Rune of Release", m.rune_at) else {
        return;
    };
    match state.npcs.iter_mut().find(|n| n.id == m.rune) {
        Some(n) => {
            n.position = npc.position;
            n.pages = npc.pages;
        }
        None => state.npcs.push(npc),
    }
}

/// Whether Assault answers `actor` here rather than another line that uses
/// the same object (Periqia's Runic Seal and Rune of Release are also the
/// chapter-five stand-in's devices, `crate::toau_chapter_five`): the seal
/// while a mission of its staging point is taken, the rune while a mission
/// of this area is under way.
pub(super) fn claims(state: &State, actor: u32) -> bool {
    let Some(zone) = zone_of(state) else {
        return false;
    };
    let seal = asl::tables().staging.iter().any(|s| {
        s.zone == zone
            && s.seal == actor
            && asl::mission(state.assault.mission()).is_some_and(|m| m.area == s.area)
    });
    let rune = state
        .assault_run
        .and_then(|r| r.definition())
        .is_some_and(|m| m.zone == zone && m.rune == actor);
    seal || rune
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
        if actor == crate::toau_missions::NAJA_SALAHEEM {
            return promotion(state, actor);
        }
        return false;
    }
    // An object another line shares, while Assault has no business with it.
    if crate::session_actors::registered(actor) && !claims(state, actor) {
        return false;
    }
    // An area may hold two staging points (Caedarva Mire: Azouph and Dvucca
    // Isles).
    if let Some(s) = t.staging.iter().find(|s| s.zone == zone && s.seal == actor) {
        seal(state, s);
        return true;
    }
    if let Some(s) = t
        .staging
        .iter()
        .find(|s| s.zone == zone && s.giver == actor)
    {
        giver(state, s);
        return true;
    }
    // A helper's mission: its helper and its points.
    let current = state.assault_run.and_then(|r| r.definition());
    if let Some(m) = current.filter(|m| m.zone == zone) {
        if m.helper.as_ref().is_some_and(|h| h.id == actor) {
            helper(state, m);
            return true;
        }
        if let Some(i) = m.veins.iter().position(|v| v.id == actor) {
            vein(state, m, i);
            return true;
        }
        if m.mobs
            .iter()
            .any(|o| o.id == actor && o.role == asl::Role::Mimic)
        {
            return chest(state, actor);
        }
        if m.gates.iter().any(|g| g.id == actor) {
            page(state, actor, asl::text::GATE);
            return true;
        }
        if m.hatches.iter().any(|h| h.id == actor) {
            hatch(state, actor);
            return true;
        }
        if let Some(f) = m.finds.iter().find(|f| f.id == actor) {
            find(state, f);
            return true;
        }
    }
    // Missions of one area may share a rune: the one under way's first.
    if let Some(m) = current
        .filter(|m| m.zone == zone && m.rune == actor)
        .or_else(|| asl::in_zone(zone).find(|m| m.rune == actor))
    {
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

/// Naja Salaheem's Private First Class promotion test: a Private Second
/// Class whose promotion count is 25 or more is asked for an Imp Wing;
/// holding one, it is taken for the PFC Wildcat Badge and the count starts
/// again. `false` (her other talk) otherwise. ENGINE-AUTHORED: her lines
/// are battle log lines and pages, not her owned events 5000-5002; the
/// test needs no begun quest (asked and handed in at once when the wing is
/// held); the PSC Wildcat Badge is kept (it is Immortal Sentries' key item
/// of the mission line; the rank is the highest badge either way).
fn promotion(state: &mut State, actor: u32) -> bool {
    let rank = asl::rank(&state.key_items, &state.quest_log);
    if rank != 1 || state.assault.promotion() < asl::PROMOTION {
        return false;
    }
    if state.fish_held(asl::IMP_WING) == 0 || !state.fish_take(asl::IMP_WING, 1) {
        log(state, Event::PromotionTest);
        page(state, actor, asl::text::PROMOTION_TEST);
        return true;
    }
    state.quest_log.give_key(asl::BADGES[0]);
    let mut record = state.assault;
    record.promote();
    state.assault = record;
    log(state, Event::Promoted(2));
    page(state, actor, Event::Promoted(2).line());
    true
}

/// A commander: with rank 1 or more, the orders and shop menu (its area's
/// event); else its event + 6.
fn commander(state: &mut State, zone: u16, actor: u32, area: &asl::Area) {
    let rank = asl::rank(&state.key_items, &state.quest_log);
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
            // A mission the table holds back is refused as one not carried.
            let Some(mission) = asl::mission(id).filter(|m| !m.held) else {
                log(state, Event::NotCarried);
                return;
            };
            // The client's menu lists a mission from its rank; the engine
            // refuses one above the character's (BG-Wiki's ranks).
            if asl::rank(&state.key_items, &state.quest_log) < mission.rank {
                log(state, Event::Rank);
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
    let seed = state.clock.ticks().wrapping_mul(0x9e37_79b9_7f4a_7c15)
        ^ u64::from(state.progression.wins).rotate_left(23);
    state.assault_run = Some(Run::open_seeded(mission.id, seed));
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
    // A suspect mission's false accusations take from its base.
    let base = state
        .assault_run
        .map_or(mission.points, |r| r.base_points());
    let points = asl::completion_points(base, record.leader(), first);
    record.finish(mission.area, points);
    state.assault = record;
    log(state, Event::Points(points));
    pay(state, mission);
    state.assault_run = None;
    super::temporary_actions::clear(state);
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
    let mut loot = mission.roll(seed);
    if mission.loot.is_empty() {
        loot.extend(super::side_actions::appraisal_actions::lockbox(
            mission.id, seed,
        ));
    }
    for item in loot {
        if !crate::treasure::carried(item) {
            continue;
        }
        match crate::crafting::bag_item(item) {
            Some(bag) => {
                let events =
                    state
                        .treasure
                        .deliver(bag, &mut state.inventory, &state.mog_room.bags, now);
                for e in events {
                    state.battle.push(now, crate::battle::Kind::FieldDrop(e));
                }
            }
            _ => {
                if state.fish_give(item, 1) {
                    super::side_actions::appraisal_actions::found(state, item, mission.id);
                    state
                        .battle
                        .push(now, crate::battle::Kind::TreasureFound(item));
                }
            }
        }
    }
}

/// A helper's mission's helper: the item found, it is handed over and the
/// objective is met; without the tool, the temporary tool (again after one
/// broke); else its line.
fn helper(state: &mut State, m: &asl::Mission) {
    let Some(h) = m.helper.as_ref() else {
        return;
    };
    let Some(mut run) = state.assault_run.filter(|r| !r.failed) else {
        return;
    };
    let line = if run.done {
        asl::text::HELPER_DONE
    } else if state.temporary.has(h.item) {
        super::temporary_actions::spend(state, h.item);
        if run.deliver() {
            state.assault_run = Some(run);
            log(state, Event::Unlocked(m.id));
        }
        asl::text::HELPER_DONE
    } else if !state.temporary.has(h.tool) {
        super::temporary_actions::give(state, h.tool);
        asl::text::HELPER_TOOL
    } else {
        asl::text::HELPER
    };
    page(state, h.id, line);
}

/// A helper's mission's point worked with its temporary tool (the mining
/// rates of `crate::helm`: something found at 50 in 100, the tool broken at
/// 33 in 100): the point that holds the item gives it once (and the
/// mission's ambush stands); another gives the mission's common find.
fn vein(state: &mut State, m: &asl::Mission, index: usize) {
    let (Some(h), Some(mut run)) = (m.helper.as_ref(), state.assault_run) else {
        return;
    };
    let now = state.clock.ticks();
    let kind = crate::helm::Kind::Mining;
    if run.failed || !state.temporary.has(h.tool) {
        state.battle.push(
            now,
            crate::battle::Kind::Helm(crate::helm::Event::NoTool(kind)),
        );
        return;
    }
    let seed = now.rotate_left(17) ^ u64::from(m.veins[index].id) ^ u64::from(run.vein);
    let draw = |n: u64| {
        let mut z = seed.wrapping_add(n.wrapping_mul(0x9e37_79b9_7f4a_7c15));
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    };
    let tool = crate::helm::tool(kind);
    let found = draw(1) % 100 < u64::from(tool.rate);
    let broke = crate::helm::breaks(kind, draw(2));
    if found && index == usize::from(run.vein) && !run.found && !run.done {
        run.found = true;
        state.assault_run = Some(run);
        super::temporary_actions::give(state, h.item);
    } else if found && m.vein_item != 0 && state.fish_give(m.vein_item, 1) {
        state.battle.push(
            now,
            crate::battle::Kind::Helm(crate::helm::Event::Found(kind, m.vein_item)),
        );
    } else {
        state.battle.push(
            now,
            crate::battle::Kind::Helm(crate::helm::Event::Nothing(kind)),
        );
    }
    if broke {
        state.temporary.take(h.tool);
        state.battle.push(
            now,
            crate::battle::Kind::Helm(crate::helm::Event::Broke(h.tool)),
        );
    }
}

/// A mimic mission's chest examined: the drawn one meets the objective (it
/// stays, empty); any other wakes, leaves its object and stands as a hostile
/// guard (the quest monster joins the population as it is called). `false`
/// for a woken chest (a monster).
fn chest(state: &mut State, actor: u32) -> bool {
    let Some(mut run) = state.assault_run else {
        return false;
    };
    if !run.closed(actor) {
        return false;
    }
    match run.open_chest(actor) {
        Some(true) => {
            state.assault_run = Some(run);
            log(state, Event::Chest(true));
            log(state, Event::Unlocked(run.mission));
            page(state, actor, asl::text::CHEST_EMPTY);
        }
        Some(false) => {
            state.assault_run = Some(run);
            state.npcs.retain(|n| n.id != actor);
            log(state, Event::Chest(false));
        }
        None => page(state, actor, asl::text::CHEST_EMPTY),
    }
    true
}

/// A gate mission's hatch examined: shut while its gate stands; the drawn
/// one meets the objective; any other is empty.
fn hatch(state: &mut State, actor: u32) {
    let Some(mut run) = state.assault_run else {
        return;
    };
    let Some(found) = run.open_hatch(actor) else {
        return;
    };
    state.assault_run = Some(run);
    log(state, Event::Hatch(found));
    page(state, actor, Event::Hatch(found).line());
    if found == asl::Hatched::Found {
        log(state, Event::Unlocked(run.mission));
    }
}

/// A find's page: what it is, or that it was found.
fn find_page(run: asl::Run, f: &asl::Find) -> &'static str {
    match (f.kind, run.found_find(f.id)) {
        (asl::FindKind::Captive, false) => asl::text::CAPTIVE,
        (asl::FindKind::Captive, true) => asl::text::CAPTIVE_FREE,
        (asl::FindKind::Switch, false) => asl::text::SWITCH,
        (asl::FindKind::Switch, true) => asl::text::SWITCH_DONE,
        (asl::FindKind::Suspect, false) => asl::text::SUSPECT,
        (asl::FindKind::Suspect, true) => asl::text::SUSPECT_DONE,
        (asl::FindKind::Mine, false) => asl::text::MINE,
        (asl::FindKind::Mine, true) => asl::text::MINE_DONE,
        (asl::FindKind::Puppet, false) => asl::text::PUPPET,
        (asl::FindKind::Puppet, true) => asl::text::PUPPET_DONE,
        (asl::FindKind::Lever, false) => asl::text::LEVER,
        (asl::FindKind::Lever, true) => asl::text::LEVER_DONE,
        (asl::FindKind::Wreck, false) => asl::text::WRECK,
        (asl::FindKind::Wreck, true) => asl::text::WRECK_DONE,
        (asl::FindKind::Diver, false) => asl::text::DIVER,
        (asl::FindKind::Diver, true) => asl::text::DIVER_DONE,
        (asl::FindKind::Sheep, false) => asl::text::SHEEP,
        (asl::FindKind::Sheep, true) => asl::text::SHEEP_DONE,
        (asl::FindKind::Crate, false) => asl::text::CRATE,
        (asl::FindKind::Crate, true) => asl::text::CRATE_DONE,
        (asl::FindKind::Coffer, false) => asl::text::COFFER,
        (asl::FindKind::Coffer, true) => asl::text::COFFER_DONE,
        (asl::FindKind::Soldier, false) => asl::text::SOLDIER,
        (asl::FindKind::Soldier, true) => asl::text::SOLDIER_DONE,
        (asl::FindKind::Apkallu, false) => asl::text::APKALLU,
        (asl::FindKind::Apkallu, true) => asl::text::APKALLU_DONE,
        (asl::FindKind::Herd, false) => asl::text::HERD,
        (asl::FindKind::Herd, true) => asl::text::HERD_DONE,
        (asl::FindKind::Clue, false) => asl::text::CLUE,
        (asl::FindKind::Clue, true) => asl::text::CLUE_DONE,
        (asl::FindKind::Physician, _) if run.done => asl::text::PHYSICIAN_DONE,
        (asl::FindKind::Physician, _) => asl::text::PHYSICIAN,
    }
}

/// A find mission's captive or switch examined: found (the last of them
/// meets the objective), or already found.
fn find(state: &mut State, f: &asl::Find) {
    let Some(mut run) = state.assault_run else {
        return;
    };
    if f.kind == asl::FindKind::Physician {
        record(state, run, f);
        return;
    }
    match run.find(f.id) {
        Some(met) => {
            state.assault_run = Some(run);
            let event = match f.kind {
                asl::FindKind::Suspect | asl::FindKind::Clue => {
                    run.accused(f.id).unwrap_or(Event::Found(f.id))
                }
                _ => Event::Found(f.id),
            };
            log(state, event);
            page(state, f.id, event.line());
            if met {
                log(state, Event::Unlocked(run.mission));
            }
        }
        None => page(state, f.id, find_page(run, f)),
    }
}

/// The character shows physician `f` its negative statuses: the new ones
/// are recorded (ENGINE: every negative status the engine gives the
/// character counts, as the wiki's seven do), and the progress-th meets
/// the objective.
fn record(state: &mut State, mut run: asl::Run, f: &asl::Find) {
    let held = crate::monster_skills::Status::ALL
        .iter()
        .enumerate()
        .filter(|(_, s)| !s.on_user())
        .filter(|(_, s)| super::monster_skill_actions::holds(state, 0, **s))
        .fold(0u32, |bits, (i, _)| bits | 1 << i);
    let before = run.ailments();
    let Some((k, met)) = run.record(f.id, held) else {
        page(state, f.id, find_page(run, f));
        return;
    };
    state.assault_run = Some(run);
    let need = run.definition().map_or(0, |m| m.progress);
    let event = if run.ailments() == before {
        Event::NothingToRecord(f.id)
    } else {
        Event::Recorded(f.id, k, need)
    };
    log(state, event);
    page(state, f.id, event.line());
    if met {
        log(state, Event::Unlocked(run.mission));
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

/// Whether quest monster `id` joins the area unseen: a form of the mission
/// under way, in its area, not yet stood.
pub(super) fn reserve(state: &State, id: u32) -> bool {
    let zone = zone_of(state);
    state
        .assault_run
        .is_some_and(|r| r.reserve(id) && r.definition().is_some_and(|m| Some(m.zone) == zone))
}

/// Whether mission monster `id` joins at a place of its run's other than
/// its row: a monster with places to warp to, or a form.
pub(super) fn placed(state: &State, id: u32) -> bool {
    state
        .assault_run
        .and_then(|r| r.definition())
        .is_some_and(|m| m.posts.iter().any(|p| p.mob == id) || m.former_of(id).is_some())
}

/// Where mission monster `id` joins (engine frame): its place in the run
/// (a warped monster's new place, a form's former's row), else none.
pub(super) fn spot(state: &State, id: u32) -> Option<Vec3> {
    let at = state.assault_run?.place(id)?;
    Some(Vec3::new(at[0], -at[1], at[2]))
}

/// Monster `id`'s HP percent while it fights the character (its round
/// active), else `None`.
fn fighting_hp(state: &State, id: u32) -> Option<u8> {
    let r = state.round_for_actor(id).filter(|r| r.active())?;
    let max = u32::from(r.max_hp()).max(1);
    Some((u32::from(r.enemy_hp) * 100).div_ceil(max).min(100) as u8)
}

/// Mission monster `user` uses move `skill` (its LandSandBoat mob skill):
/// a gate mission's `strike` move used within reach of a gate standing
/// strikes it instead of its target, one time in two, and at its hits the
/// gate gives way (its object leaves). `true` when the move struck a gate.
pub(super) fn strike(state: &mut State, user: u32, skill: u16) -> bool {
    let Some(mut run) = state.assault_run else {
        return false;
    };
    if run
        .definition()
        .is_none_or(|m| Some(m.zone) != zone_of(state) || m.gates.is_empty())
    {
        return false;
    }
    let at = state.area_actor_position(user);
    if !at.is_finite() {
        return false;
    }
    let near = |g: [f32; 3]| Vec3::new(g[0], -g[1], g[2]).distance(at) <= asl::GATE_REACH;
    let mut draw = state.clock.ticks().wrapping_mul(0x9e37_79b9_7f4a_7c15)
        ^ u64::from(user).rotate_left(29)
        ^ u64::from(skill).rotate_left(47);
    draw = (draw ^ (draw >> 31)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    draw ^= draw >> 29;
    let Some((gate, broken)) = run.strike(user, skill, near, draw) else {
        return false;
    };
    state.assault_run = Some(run);
    log(state, Event::GateStruck(gate));
    if broken {
        log(state, Event::GateBroken(gate));
        state.npcs.retain(|n| n.id != gate);
    }
    true
}

/// The closed doorways of the gate mission under way in its area
/// (`asl::Gate::doorway`): one for each gate still standing, on the floor
/// its object stands on. Session state only: a gate's breaking (the run's)
/// opens its doorway.
pub(super) fn gate_doorways(state: &State) -> Vec<crate::field_doors::Door> {
    let Some(run) = state.assault_run else {
        return Vec::new();
    };
    let Some(m) = run.definition().filter(|m| Some(m.zone) == zone_of(state)) else {
        return Vec::new();
    };
    m.gates
        .iter()
        .filter(|g| run.gate_stands(g.id))
        .filter_map(|g| {
            let npc = state.npcs.iter().find(|n| n.id == g.id)?;
            Some(g.doorway(npc.position))
        })
        .collect()
}

/// [`gate_doorways`] near `feet` as body obstacles, as the closed field
/// doors are (`crate::field_doors::Runtime::obstacles`): a doorway the
/// body already stands in does not block it.
pub(super) fn gate_obstacles(state: &State, feet: Vec3) -> Vec<BodyObstacle> {
    gate_doorways(state)
        .iter()
        .filter(|d| d.centre.xz().distance(feet.xz()) < 12.)
        .filter(|d| !d.touches_body(feet, 0.))
        .flat_map(crate::field_doors::Door::obstacles)
        .collect()
}

/// Monster `id` stops fighting the character, if it fights (as a leash
/// stops it).
fn leave_fight(state: &mut State, id: u32) -> bool {
    let fights = state.round_for_actor(id).is_some_and(|r| r.active());
    if fights {
        super::aggro_actions::stop(state, id);
    }
    fights
}

/// The fight rules' acts: a warping monster leaves its fight (it stands at
/// its new place once the area's monsters join again,
/// `Authority::settle_assault`); a leaving one leaves its fight (its
/// defeat counted); a monster that becomes its form leaves, and the form
/// stands where it stood (within its roam leash of where it joined, else
/// there), set on the character when the former fought it.
fn act(state: &mut State, act: asl::Act) {
    match act {
        asl::Act::Warp(id) => {
            leave_fight(state, id);
            log(state, Event::Warped(id));
        }
        asl::Act::Leave(id, met) => {
            leave_fight(state, id);
            log(state, Event::Left(id));
            if met {
                log(
                    state,
                    Event::Unlocked(state.assault_run.map_or(0, |r| r.mission)),
                );
            }
        }
        asl::Act::Become(from, to) => {
            let at = state.area_actor_position(from);
            let fought = leave_fight(state, from);
            log(state, Event::Became(from, to));
            let home = state
                .area
                .as_ref()
                .and_then(|a| a.actor(to))
                .map(|a| a.home);
            if let (true, Some(home)) = (at.is_finite(), home) {
                if at.xz().distance(home.xz()) <= crate::area_motion::ROAM_LEASH
                    && state.area_motion.place_ready(to, at)
                {
                    if let Some(npc) = state.npcs.iter_mut().find(|n| n.id == to) {
                        npc.position = at;
                    }
                }
            }
            if fought && state.health.hp > 0 && state.quest_spawn_present(to) {
                super::aggro_actions::admit(state, to, 0);
            }
        }
    }
}

/// A won fight against `npc`, one of the mission's monsters: it counts
/// once; the defeat that meets the objective unlocks the rune.
pub(super) fn defeated(state: &mut State, npc: u32) -> bool {
    let Some(mut run) = state.assault_run else {
        return false;
    };
    // A race mission: the supply goes to the side whose blow felled it.
    if run.definition().is_some_and(|m| m.race.is_some()) {
        let theirs = state.escort.ally_felled == Some(npc);
        if theirs {
            state.escort.ally_felled = None;
        }
        let Some((supply, met)) = run.supply(npc, !theirs) else {
            return false;
        };
        state.assault_run = Some(run);
        log(state, supply);
        if met {
            log(state, Event::Unlocked(run.mission));
        } else if run.failed {
            log(state, Event::Failed);
        }
        return true;
    }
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
    // An area another line also enters (Periqia: the chapter-five
    // stand-in's Shades of Vengeance) keeps a character who came that way.
    let shared = state.toau_chapter_five
        && crate::toau_chapter_five::ZONES
            .iter()
            .any(|z| z.area == zone);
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
        if shared {
            return;
        }
        if let Some(index) = asl::way(here.id, true) {
            go(state, 0, index);
        }
        return;
    };
    // A woken chest that now stands is set on the character (LandSandBoat
    // claims it for the one who opened it).
    let rousing = run.take_rousing(|id| state.quest_spawn_present(id));
    for id in rousing {
        if state.health.hp > 0 && !state.round_for_actor(id).is_some_and(|r| r.active()) {
            super::aggro_actions::admit(state, id, 0);
        }
    }
    state.assault_run = Some(run);
    // A warped monster's next fight starts at the HP it warped with.
    if let Some(m) = run.definition() {
        for p in &m.posts {
            if fighting_hp(state, p.mob).is_some() {
                if let Some(hp) = run.take_kept(p.mob) {
                    super::reraise_actions::share_hp(state, p.mob, hp);
                }
            }
        }
    }
    // Its fight rules: monsters warp, leave or become their forms.
    let acts = run.fight(|id| fighting_hp(state, id));
    state.assault_run = Some(run);
    for a in acts {
        act(state, a);
    }
    run = state.assault_run.unwrap_or(run);
    // Its escort and allies walk and fight; an arrival meets the
    // objective, a loss fails the mission.
    if let Some(m) = run.definition().filter(|_| !run.failed) {
        super::escort_actions::tick(state, m, zone);
        run = state.assault_run.unwrap_or(run);
    }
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
        super::temporary_actions::clear(state);
        if let Some(index) = asl::way(m.id, true) {
            go(state, 0, index);
        }
    }
}

impl Authority {
    /// The mission under way's monsters join the area once nothing fights
    /// (on arrival, a form waiting unseen, again after a save dismissed
    /// them); once a monster warped, the area's monsters leave and join
    /// again, the warped one at its new place (as Nyzul Isle's floors).
    pub(super) fn settle_assault(&mut self) {
        let state = self.state.as_ref();
        let Some(run) = state.assault_run else {
            return;
        };
        let Some(m) = run.definition().filter(|m| Some(m.zone) == zone_of(state)) else {
            return;
        };
        if state.warp_request.is_some()
            || super::bcnm_actions::fighting(state)
            || state.conversation.is_open()
        {
            return;
        }
        if run.warping() {
            let present = m.mobs.iter().any(|o| state.quest_spawn_present(o.id));
            if present && self.dismiss_quest_spawns().is_err() {
                return;
            }
            if let Some(r) = self.state.as_mut().assault_run.as_mut() {
                r.rejoin();
            }
        }
        let state = self.state.as_ref();
        let Some(run) = state.assault_run else {
            return;
        };
        let missing = m
            .mobs
            .iter()
            .any(|o| (up(state, o.id) || reserve(state, o.id)) && !state.quest_spawn_present(o.id));
        // A call that fails (a spot that bears no body) is not tried again
        // until a monster warps.
        if missing && !run.stranded && self.summon_quest_spawns().is_err() {
            if let Some(r) = self.state.as_mut().assault_run.as_mut() {
                r.stranded = true;
            }
        }
    }
}

#[cfg(test)]
#[path = "assault_tests.rs"]
mod tests;
