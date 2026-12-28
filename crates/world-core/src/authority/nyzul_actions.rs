//! Nyzul Isle Investigation in the authority (`crate::nyzul`): the
//! Sorrowful Sage's orders, the Alzadaal Runic Seal, the entry room's Rune
//! of Transfer (the Runic Disc and the starting floor), the floors'
//! monsters, lamps and Runes of Transfer, the clock and the tokens.
//!
//! The orders, map, disc and key are quest-log key items; mission 51 is the
//! Assault record's (`State::assault`, so Rytaal settles it); the disc's
//! floor and the tokens are `State::nyzul` (kept beside the save). The run
//! is session state (`State::nyzul_run`): the seal opens it, the host
//! carries it into Nyzul Isle (`Authority::with_session`), and
//! `Authority::settle_nyzul` replaces a floor's monsters as the character
//! goes up. A character found in the investigation's rooms without a run
//! is sent out.
use super::*;
use crate::nyzul::{self as nz, Event, Run};
use crate::temporary_items as tmp;
use crate::warp_network as wn;

fn zone_of(state: &State) -> Option<u16> {
    state.area.as_ref().map(|a| a.binding().area_ordinal)
}

fn log(state: &mut State, event: Event) {
    state
        .battle
        .push(state.clock.ticks(), crate::battle::Kind::Nyzul(event));
}

fn page(state: &mut State, actor: u32, line: impl Into<String>) {
    let line = line.into();
    if let Some(npc) = state.npcs.iter_mut().find(|n| n.id == actor) {
        npc.pages = vec![line];
    }
}

/// `at` (engine frame) on the floor under or above it within 3 m.
fn floor_at(collision: &CollisionWorld, at: Vec3) -> Option<Vec3> {
    let g = collision.ground(Vec2::new(at.x, at.z), at.y + 3.)?;
    ((g.height - at.y).abs() <= 3.).then(|| Vec3::new(at.x, g.height, at.z))
}

/// A supported spot near `at` (engine frame): `at` itself, else rings of
/// 2 to 8 m round it (ENGINE-AUTHORED, as a battlefield's placement).
fn stand(state: &State, at: Vec3) -> Option<Vec3> {
    let at = floor_at(&state.collision, at)?;
    state.supported_battlefield_pose(at).or_else(|| {
        [2f32, 4., 6., 8.].into_iter().find_map(|r| {
            (0..16).find_map(|b| {
                let a = b as f32 * std::f32::consts::TAU / 16.;
                state.supported_battlefield_pose(at + Vec3::new(a.cos(), 0., a.sin()) * r)
            })
        })
    })
}

/// The entry room's Rune of Transfer and Vending Box where their spots have
/// floor (the floors' runes and lamps stand only while a floor shows them).
pub(super) fn markers(collision: &CollisionWorld, zone: u16) -> Vec<Npc> {
    if zone != crate::landscapes::NYZUL_ISLE {
        return Vec::new();
    }
    let (id, at) = nz::tables().start;
    let (box_id, box_at) = tmp::tables().vending;
    [
        (id, "Rune of Transfer", at, nz::text::RUNE),
        (box_id, "Vending Box", box_at, VENDING_LINE),
    ]
    .into_iter()
    .filter_map(|(id, name, at, line)| {
        floor_at(collision, nz::engine(at)).map(|position| Npc {
            id,
            name: name.into(),
            position,
            pages: vec![line.into()],
        })
    })
    .collect()
}

/// ENGINE: the Vending Box's line outside a run.
const VENDING_LINE: &str = "A vending box. It takes tokens for temporary items.";
/// ENGINE: an Armoury Crate's line.
const CRATE_LINE: &str = "An armoury crate.";

/// Arriving in Nyzul Isle with a run that has not begun its first floor:
/// the investigator's starting temporary item (LandSandBoat's
/// `afterInstanceRegister`: the Undersea Ruins Fireflies).
pub(super) fn arrived(state: &mut State) {
    if zone_of(state) != Some(crate::landscapes::NYZUL_ISLE)
        || !state.nyzul_run.as_ref().is_some_and(|r| r.start == 0)
    {
        return;
    }
    let start = tmp::tables().rules.start;
    if !state.temporary.has(start) {
        super::temporary_actions::give(state, start);
    }
}

/// Actor `id` stands at `at` (engine frame; on the floor there when there
/// is one), added when absent.
fn place(state: &mut State, id: u32, name: &str, at: Vec3, line: &str) {
    let at = floor_at(&state.collision, at).unwrap_or(at);
    match state.npcs.iter_mut().find(|n| n.id == id) {
        Some(npc) => {
            npc.position = at;
            npc.pages = vec![line.into()];
        }
        None => state.npcs.push(Npc {
            id,
            name: name.into(),
            position: at,
            pages: vec![line.into()],
        }),
    }
}

/// The floor's Rune of Transfer and lamps stand; the others go.
fn set_floor_objects(state: &mut State) {
    let t = nz::tables();
    let floor = state.nyzul_run.as_ref().and_then(|r| r.floor.clone());
    // The last floor's Armoury Crates go with it.
    let crates = state.nyzul_crates.clear();
    let gone: Vec<u32> = t
        .runes
        .iter()
        .chain(&t.lamps)
        .copied()
        .chain(crates)
        .collect();
    state.npcs.retain(|n| !gone.contains(&n.id));
    let Some(floor) = floor else {
        return;
    };
    let line = floor.objective.line().unwrap_or(nz::text::RUNE);
    place(
        state,
        t.runes[0],
        "Rune of Transfer",
        nz::engine(floor.rune()),
        line,
    );
    for (lamp, id) in floor.lamps.iter().zip(t.lamps) {
        place(state, id, "Runic Lamp", nz::engine(lamp.at), nz::text::LAMP);
    }
}

/// Play owned event `event` of `zone` for `actor` on the resident channel;
/// its answer comes back to [`answer`].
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
            otherwise: crate::event_answer::Otherwise::Nyzul,
        });
    }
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

/// Examining `actor`: `true` when it is one of Nyzul Isle's and answered.
pub(super) fn talk(state: &mut State, actor: u32) -> bool {
    let Some(zone) = zone_of(state) else {
        return false;
    };
    let t = nz::tables();
    match zone {
        crate::landscapes::AHT_URHGAN_WHITEGATE if actor == t.sage => {
            sage(state, zone, actor);
            true
        }
        // The Alzadaal seal answers a holder of the orders (it is also the
        // Treasures of Aht Urhgan stand-in's speaker).
        crate::landscapes::ALZADAAL_UNDERSEA_RUINS
            if actor == t.seal
                && (state.quest_log.has_key(nz::ORDERS)
                    || state.assault.mission() == nz::MISSION) =>
        {
            seal(state);
            true
        }
        crate::landscapes::NYZUL_ISLE if actor == t.start.0 => {
            start(state, zone, actor);
            true
        }
        crate::landscapes::NYZUL_ISLE if t.runes.contains(&actor) => {
            rune(state, zone, actor);
            true
        }
        crate::landscapes::NYZUL_ISLE if actor == tmp::tables().vending.0 => {
            vending(state, zone, actor);
            true
        }
        crate::landscapes::NYZUL_ISLE
            if state.nyzul_crates.placed().iter().any(|p| p.id == actor) =>
        {
            armoury(state, zone, actor);
            true
        }
        crate::landscapes::NYZUL_ISLE => match t.lamps.iter().position(|l| *l == actor) {
            Some(i) => {
                lamp(state, actor, i);
                true
            }
            None => false,
        },
        _ => false,
    }
}

/// The Sorrowful Sage: with rank 1 or more, his menu (event 278: rank, the
/// tag held, the tokens, the mission taken); else event 284.
fn sage(state: &mut State, zone: u16, actor: u32) {
    let rank = crate::assault::rank(&state.key_items, &state.quest_log);
    if rank == 0 {
        play(state, zone, actor, nz::SAGE_CLOSED, [0; 8], false);
        return;
    }
    let tag = state.quest_log.has_key(crate::assault::ID_TAG);
    let tokens = i32::try_from(state.nyzul.tokens()).unwrap_or(i32::MAX);
    let params = [
        i32::from(rank),
        i32::from(tag),
        tokens,
        i32::from(state.assault.mission()),
        0,
        0,
        0,
        0,
    ];
    play(state, zone, actor, nz::SAGE_EVENT, params, true);
}

/// A Nyzul menu's answer: the Sage's, the entry room rune's, a Rune of
/// Transfer's, the Vending Box's or an Armoury Crate's. `true` when the menu
/// stays open for another answer (a Vending Box purchase: each confirmed
/// purchase is one answer, as a map vendor's).
pub(super) fn answer(state: &mut State, actor: u32, event: u16, option: i32) -> bool {
    let t = nz::tables();
    let rules = tmp::tables().rules;
    if actor == t.sage && event == nz::SAGE_EVENT {
        sage_answer(state, option);
    } else if actor == t.start.0 && event == nz::MENU_EVENT {
        choose(state, option);
    } else if t.runes.contains(&actor) && event == nz::RUNE_EVENT {
        transfer(state, actor, option);
    } else if actor == tmp::tables().vending.0 && event == rules.vending_event {
        return vend(state, option);
    } else if tmp::Crates::is_crate(actor) && event == rules.crate_event {
        take_from_crate(state, actor, option);
    }
    false
}

/// The Vending Box: its menu (owned event 202: the tokens, the temporary
/// items held, the three grades' costs) while a run is open.
fn vending(state: &mut State, zone: u16, actor: u32) {
    if state.nyzul_run.as_ref().is_none_or(|r| r.failed) {
        page(state, actor, VENDING_LINE);
        return;
    }
    let params = tmp::vending_params(state.nyzul.tokens(), state.temporary.vending_mask());
    play(
        state,
        zone,
        actor,
        tmp::tables().rules.vending_event,
        params,
        true,
    );
}

/// A Vending Box answer: the items it buys go to the temporary bag and
/// their tokens are spent. `true` when it was a purchase answer (the menu
/// stays open for the next).
fn vend(state: &mut State, option: i32) -> bool {
    if !tmp::vending_purchase(option) || state.nyzul_run.is_none() {
        return false;
    }
    let tokens = state.nyzul.tokens();
    let mut bag = state.temporary.clone();
    let (bought, left) = tmp::vend(&mut bag, tokens, option);
    if bought.is_empty() {
        if let Some(w) = tmp::vending_option(option) {
            let line = if bag.has(w.item) {
                tmp::Event::AlreadyHeld
            } else {
                tmp::Event::Tokens
            };
            state
                .battle
                .push(state.clock.ticks(), crate::battle::Kind::Temporary(line));
        }
        return true;
    }
    let mut record = state.nyzul;
    if !record.spend(tokens - left) {
        return true;
    }
    state.nyzul = record;
    for item in bought {
        super::temporary_actions::give(state, item);
    }
    true
}

/// An Armoury Crate examined: its contents drawn at the first look, then
/// its menu (owned event 2: each item as `id + count * 65536`).
fn armoury(state: &mut State, zone: u16, actor: u32) {
    let Some(contents) = state.nyzul_crates.open(actor).cloned() else {
        return;
    };
    let event = tmp::tables().rules.crate_event;
    play(
        state,
        zone,
        actor,
        event,
        tmp::crate_params(&contents),
        true,
    );
}

/// An Armoury Crate's answer 1-3: one of that item into the temporary bag
/// (refused when one is held); the crate goes when it is empty.
fn take_from_crate(state: &mut State, actor: u32, option: i32) {
    let Ok(slot) = usize::try_from(option) else {
        return;
    };
    let Some(item) = state.nyzul_crates.peek(actor, slot) else {
        return;
    };
    if state.temporary.has(item) {
        state.battle.push(
            state.clock.ticks(),
            crate::battle::Kind::Temporary(tmp::Event::AlreadyHeld),
        );
        return;
    }
    let Some((item, empty)) = state.nyzul_crates.take(actor, slot) else {
        return;
    };
    super::temporary_actions::give(state, item);
    if empty {
        state.npcs.retain(|n| n.id != actor);
    }
}

/// A fallen floor monster that is neither a notorious monster nor a boss
/// may leave an Armoury Crate where it fell (LandSandBoat's 6 in 100, one
/// of four at a time).
fn leave_crate(state: &mut State, id: u32, kind: Option<nz::Kind>, roll: u64) {
    if matches!(kind, None | Some(nz::Kind::Nm { .. } | nz::Kind::Boss(_))) {
        return;
    }
    if !tmp::crate_left(roll) {
        return;
    }
    // Where the monster fell: its body's place, else its spot.
    let Some(at) = super::control_position(state, id).or_else(|| spot(state, id)) else {
        return;
    };
    if let Some(crate_id) = state.nyzul_crates.leave(at, roll) {
        place(state, crate_id, "Armoury Crate", at, CRATE_LINE);
    }
}

/// The Sage's answer `1 | 51 << 4`: the tag spent for the orders and map,
/// mission 51 taken.
fn sage_answer(state: &mut State, option: i32) {
    if option & 0xf != 1 || option >> 4 != i32::from(nz::MISSION) {
        return;
    }
    let held = [crate::assault::NYZUL_ORDERS]
        .into_iter()
        .chain(crate::assault::tables().areas.iter().map(|a| a.orders))
        .any(|k| state.quest_log.has_key(k));
    if !state.quest_log.has_key(crate::assault::ID_TAG) || state.assault.mission() != 0 || held {
        return;
    }
    state.quest_log.spend_key(crate::assault::ID_TAG);
    state.quest_log.give_key(nz::ORDERS);
    state.quest_log.give_key(nz::MAP);
    state.assault.take(nz::MISSION);
    log(state, Event::Orders);
}

/// Why the seal will not carry this character in now.
fn seal_reason(state: &State) -> Option<String> {
    let r = state.assault;
    if !state.quest_log.has_key(nz::ORDERS) || r.mission() != nz::MISSION {
        return Some(nz::text::SEAL.into());
    }
    if r.entered() || r.failed() || r.complete() {
        return Some("Nothing happens...".into());
    }
    let level = nz::tables().rules.level;
    if state.warp_level() < level {
        return Some(nz::text::LEVEL.replace("{n}", &level.to_string()));
    }
    if super::bcnm_actions::busy(state) {
        return Some(
            "You cannot enter at this time. Please wait a while before trying again.".into(),
        );
    }
    if !wn::carried(crate::landscapes::NYZUL_ISLE) {
        return Some("This build does not carry that area".into());
    }
    if let Some(reason) = state.warp_lifecycle_blocker() {
        return Some(reason.into());
    }
    state
        .warp_gate(crate::landscapes::NYZUL_ISLE)
        .map(Into::into)
}

/// The Runic Seal: into the entry room, the orders spent, the run opened.
fn seal(state: &mut State) {
    let seal = nz::tables().seal;
    if let Some(reason) = seal_reason(state) {
        page(state, seal, reason);
        return;
    }
    let seed = state.clock.ticks().wrapping_mul(0x9e37_79b9_7f4a_7c15)
        ^ u64::from(state.progression.wins).rotate_left(23)
        ^ u64::from(state.nyzul.tokens()).rotate_left(41);
    state.quest_log.spend_key(nz::ORDERS);
    state.assault.enter();
    state.nyzul_run = Some(Run::open(seed));
    go(state, seal, nz::WAY_IN);
    log(state, Event::Entered);
    page(state, seal, Event::Entered.line());
}

/// The entry room's rune: a new user's Runic Disc, else (a run waiting for
/// its floor) the floor menu (event 94: the disc, the tokens, 1, the
/// preferred items, 100, 200, 300, the floors the disc reaches).
fn start(state: &mut State, zone: u16, actor: u32) {
    if !state.quest_log.has_key(nz::DISC) {
        state.quest_log.give_key(nz::DISC);
        log(state, Event::Disc);
        page(state, actor, nz::text::NEW_USER);
        return;
    }
    if !state
        .nyzul_run
        .as_ref()
        .is_some_and(|r| r.start == 0 && !r.failed)
    {
        page(state, actor, nz::text::RUNE);
        return;
    }
    let tokens = i32::try_from(state.nyzul.tokens()).unwrap_or(i32::MAX);
    let mask = nz::menu_mask(state.nyzul.progress()) as i32;
    let params = [i32::from(nz::DISC), tokens, 1, 0, 100, 200, 300, mask];
    play(state, zone, actor, nz::MENU_EVENT, params, true);
}

/// The floor menu's answer: group `option` (1-20), its tokens spent, the
/// run begun on its floor and the character carried there.
fn choose(state: &mut State, option: i32) {
    let Some(&(floor, cost)) = usize::try_from(option)
        .ok()
        .and_then(|g| g.checked_sub(1))
        .and_then(|g| nz::tables().costs.get(g))
    else {
        return;
    };
    let Some(mut run) = state
        .nyzul_run
        .clone()
        .filter(|r| r.start == 0 && !r.failed)
    else {
        return;
    };
    if !nz::open_floor(state.nyzul.progress(), floor) {
        return;
    }
    let mut record = state.nyzul;
    if !record.spend(cost) {
        log(state, Event::Insufficient);
        return;
    }
    state.nyzul = record;
    let events = run.begin(floor);
    state.nyzul_run = Some(run);
    arrive(state, events);
}

/// The character stands at the floor's arrival, the floor's objects at
/// their spots, and the floor's lines are logged.
fn arrive(state: &mut State, events: Vec<Event>) {
    let Some(floor) = state.nyzul_run.as_ref().and_then(|r| r.floor.clone()) else {
        return;
    };
    set_floor_objects(state);
    let at = nz::engine(floor.rune());
    // The arrival: beside the rune, facing it.
    let pose = stand(state, at + Vec3::new(0., 0., 3.)).or_else(|| stand(state, at));
    if let Some(pose) = pose {
        state.move_battlefield_player(pose, at);
    }
    for e in events {
        log(state, e);
    }
}

/// A Rune of Transfer: before the objective, its line; after, its menu
/// (event 201: 7).
fn rune(state: &mut State, zone: u16, actor: u32) {
    let Some(run) = state.nyzul_run.as_ref().filter(|r| !r.failed) else {
        page(state, actor, nz::text::RUNE);
        return;
    };
    if !run.done {
        let line = run
            .floor
            .as_ref()
            .and_then(|f| f.objective.line())
            .unwrap_or(nz::text::RUNE);
        page(state, actor, line);
        return;
    }
    play(
        state,
        zone,
        actor,
        nz::RUNE_EVENT,
        [7, 0, 0, 0, 0, 0, 0, 0],
        true,
    );
}

/// The Rune of Transfer's answer: 1 leaves (the tokens paid, the disc
/// recorded), 2 or more goes up a floor (ENGINE-AUTHORED: the left/right
/// menu's pathos is not drawn).
fn transfer(state: &mut State, actor: u32, option: i32) {
    let Some(mut run) = state.nyzul_run.clone().filter(|r| r.done && !r.failed) else {
        return;
    };
    match option {
        1 => leave(state, actor, &run),
        2.. => {
            let events = run.advance();
            state.nyzul_run = Some(run);
            arrive(state, events);
        }
        _ => {}
    }
}

/// Out through a Rune of Transfer: the tokens, the disc's floor, the
/// mission completed (Rytaal settles it).
fn leave(state: &mut State, actor: u32, run: &Run) {
    let tokens = run.payout();
    let mut record = state.nyzul;
    record.credit(tokens);
    let recorded = if state.quest_log.has_key(nz::DISC) {
        record.record(run.start, run.relative())
    } else {
        None
    };
    state.nyzul = record;
    let mut assault = state.assault;
    assault.finish(nz::AREA, 0);
    state.assault = assault;
    if let Some(f) = recorded {
        log(state, Event::Recorded(f));
    }
    log(state, Event::Tokens(tokens));
    state.nyzul_run = None;
    set_floor_objects(state);
    super::temporary_actions::clear(state);
    go(state, actor, nz::WAY_OUT);
}

/// A floor lamp examined.
fn lamp(state: &mut State, actor: u32, index: usize) {
    let Some(mut run) = state.nyzul_run.clone() else {
        page(state, actor, nz::text::LAMP);
        return;
    };
    let events = run.lamp(index);
    state.nyzul_run = Some(run);
    if let Some(e) = events.first() {
        page(state, actor, e.line());
    }
    for e in events {
        log(state, e);
    }
}

/// Whether Nyzul monster `id` stands: one of the floor under way's, not
/// fallen, in Nyzul Isle.
pub(super) fn up(state: &State, id: u32) -> bool {
    zone_of(state) == Some(crate::landscapes::NYZUL_ISLE)
        && state.nyzul_run.as_ref().is_some_and(|r| r.up(id))
}

/// Where Nyzul monster `id` stands as it is called: its spot on the floor.
pub(super) fn spot(state: &State, id: u32) -> Option<Vec3> {
    let floor = state.nyzul_run.as_ref()?.floor.as_ref()?;
    let at = nz::engine(floor.mobs.iter().find(|m| m.id == id)?.at);
    floor_at(&state.collision, at).or(Some(at))
}

/// A Vigil weapon the engine carries to the bag (or the treasure pool).
fn drop_weapon(state: &mut State, item: u16) {
    if !crate::treasure::carried(item) {
        return;
    }
    let now = state.clock.ticks();
    if let Ok(bag) = crate::inventory::Item::decode(u32::from(item)) {
        for e in state
            .treasure
            .deliver(bag, &mut state.inventory, &state.mog_room.bags, now)
        {
            state.battle.push(now, crate::battle::Kind::FieldDrop(e));
        }
        log(state, Event::Vigil(item));
    }
}

/// A floor monster fell: it counts for the objective; floor 100's boss
/// gives the Runic Key and its two Vigil weapons; a notorious monster may
/// drop one (LandSandBoat's 20 in 100).
pub(super) fn defeated(state: &mut State, id: u32) -> bool {
    let Some(mut run) = state.nyzul_run.clone() else {
        return false;
    };
    let Some(events) = run.defeat(id) else {
        return false;
    };
    let floor = run.floor.clone();
    let start = run.start;
    state.nyzul_run = Some(run);
    for e in events {
        if let Event::Complete(_) = e {
            if let Some(rune) = state
                .npcs
                .iter_mut()
                .find(|n| n.id == nz::tables().runes[0])
            {
                rune.pages = vec![e.line()];
            }
        }
        log(state, e);
    }
    let Some(floor) = floor else {
        return true;
    };
    let roll = state.clock.ticks().wrapping_mul(0xd1b5_4a32_d192_ed03)
        ^ u64::from(id).rotate_left(37)
        ^ u64::from(state.progression.wins);
    let any = |r: u64| nz::weapon((r % 20) as u8 + 1).unwrap_or(0);
    leave_crate(state, id, nz::mob(id).map(|m| m.kind), roll.rotate_left(13));
    super::side_actions::appraisal_actions::nyzul(state, id);
    match nz::mob(id).map(|m| m.kind) {
        Some(nz::Kind::Boss(_)) if floor.number == nz::FLOORS => {
            if u16::from(state.nyzul.progress()) + 1 >= u16::from(start)
                && state.quest_log.has_key(nz::DISC)
                && state.quest_log.give_key(nz::KEY)
            {
                log(state, Event::Key);
            }
            let job = state.career.main().map_or(0, |j| j as u8);
            if let Some(w) = nz::weapon(job) {
                drop_weapon(state, w);
            }
            drop_weapon(state, any(roll));
        }
        Some(nz::Kind::Nm { .. } | nz::Kind::Leader | nz::Kind::Boss(_)) if roll % 100 < 20 => {
            drop_weapon(state, any(roll >> 8));
        }
        _ => {}
    }
    true
}

/// The monsters the aggression scan set on the character: a floor's
/// Archaic Gear that found the character (avoid discovery) takes its
/// penalty.
pub(super) fn aggro(state: &mut State, admitted: &[u32]) {
    let Some(mut run) = state.nyzul_run.clone() else {
        return;
    };
    let mut events = Vec::new();
    for id in admitted {
        events.extend(run.discovered(*id));
    }
    if events.is_empty() {
        return;
    }
    state.nyzul_run = Some(run);
    for e in events {
        log(state, e);
    }
}

/// Whether `at` (engine frame) lies in the investigation's rooms: near the
/// entry or among a layout's spots.
fn in_rooms(at: Vec3) -> bool {
    let t = nz::tables();
    t.entry.position.distance(at) <= 30.
        || nz::engine(t.boss_spots.1).distance(at) <= 40.
        || t.points.iter().any(|layout| {
            let (lo, hi) = layout.iter().fold(
                (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
                |(lo, hi), p| {
                    let e = nz::engine(*p);
                    (lo.min(e), hi.max(e))
                },
            );
            let pad = Vec3::new(10., 10., 10.);
            at.cmpge(lo - pad).all() && at.cmple(hi + pad).all()
        })
}

/// Each authority tick in Nyzul Isle: the run's clock and warnings, the
/// free floor's wait, the character's fall and the failure (nothing paid,
/// and out). A character in the investigation's rooms without a run is sent
/// out (a game restored there).
pub(super) fn tick(state: &mut State) {
    let Some(zone) = zone_of(state) else {
        return;
    };
    if zone != crate::landscapes::NYZUL_ISLE {
        // An entry taken here waits for its passage.
        if state.warp_request.is_none() {
            state.nyzul_run = None;
        }
        return;
    }
    if state.warp_request.is_some() || state.career.campaign().is_none() {
        return;
    }
    let Some(mut run) = state.nyzul_run.clone() else {
        if state.health.hp > 0 && in_rooms(state.player.position) {
            go(state, 0, nz::WAY_OUT);
        }
        return;
    };
    let events = run.tick(state.health.hp == 0);
    let failed = run.failed;
    let completed = events.iter().any(|e| matches!(e, Event::Complete(_)));
    state.nyzul_run = Some(run);
    if completed {
        if let Some(rune) = state
            .npcs
            .iter_mut()
            .find(|n| n.id == nz::tables().runes[0])
        {
            rune.pages = vec![nz::text::RUNE.into()];
        }
    }
    for e in events {
        log(state, e);
    }
    if failed {
        let mut assault = state.assault;
        assault.fail(nz::AREA);
        state.assault = assault;
        state.nyzul_run = None;
        set_floor_objects(state);
        super::temporary_actions::clear(state);
        go(state, 0, nz::WAY_OUT);
    }
}

impl Authority {
    /// A run's floor monsters: after a floor change the last floor's leave
    /// (once nothing fights) and the new floor's join; after a save
    /// dismissed them they join again. An ended run's leave.
    pub(super) fn settle_nyzul(&mut self) {
        let state = self.state.as_ref();
        if zone_of(state) != Some(crate::landscapes::NYZUL_ISLE) {
            return;
        }
        if super::bcnm_actions::fighting(state) || state.conversation.is_open() {
            return;
        }
        let present = |id: u32| state.quest_spawn_present(id);
        let any_present = nz::tables().mobs.iter().any(|m| present(m.id));
        let Some(run) = state.nyzul_run.clone() else {
            if any_present {
                let _ = self.dismiss_quest_spawns();
            }
            return;
        };
        if run.moved {
            if any_present && self.dismiss_quest_spawns().is_err() {
                return;
            }
            if let Some(r) = self.state.as_mut().nyzul_run.as_mut() {
                r.moved = false;
            }
            // The floor's objects stand again (a dismissal keeps them).
            set_floor_objects(self.state.as_mut());
        }
        let state = self.state.as_ref();
        let missing = run.floor.as_ref().is_some_and(|f| {
            f.mobs
                .iter()
                .any(|m| run.up(m.id) && !state.quest_spawn_present(m.id))
        });
        if missing && !run.stranded && self.summon_quest_spawns().is_err() {
            if let Some(r) = self.state.as_mut().nyzul_run.as_mut() {
                r.stranded = true;
            }
        }
    }
}

#[cfg(test)]
#[path = "nyzul_tests.rs"]
mod tests;
