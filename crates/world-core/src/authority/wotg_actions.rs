//! re813: Wings of the Goddess missions 3-5 at their actors and arrivals
//! (`crate::wotg`): the Lion Springs door of Southern San d'Oria [S] (an
//! undrawn marker at its retail spot) and Turlough in Upper Jeuno (a
//! resident) play their owned events on the maw channel
//! (`State::maw_event`); a step that ends with retail's `setPos` into the
//! same zone leaves a same-area re-entry request (`crate::reentry`, taken
//! by the host).
//!
//! re814: missions 6 and 7 in La Vaule [S]: the Reinforced Gateway and
//! arena 1's gateway (undrawn markers), mission 7's battlefield
//! (`State::wings_field`, session only): its entry and exits are same-area
//! re-entries, Galarhigg is a quest monster called up while it is open
//! (`crate::quest_spawns`), its clock runs in [`tick_battlefield`].
use super::*;

/// The mission markers of `zone` where their spot stands on this collision
/// (the Lion Springs door; re814: La Vaule [S]'s two gateways).
pub(super) fn markers(collision: &CollisionWorld, zone: u16) -> Vec<Npc> {
    let spots: &[(u32, &str, [f32; 3], &str)] = match zone {
        crate::wotg::SOUTHERN_SAN_DORIA_S => &[(
            crate::wotg::LION_SPRINGS,
            "Door:\"Lion Springs\"",
            crate::wotg::LION_SPRINGS_AT,
            DOOR_SHUT,
        )],
        crate::wotg::LA_VAULE_S => &[
            (
                crate::wotg::REINFORCED_GATEWAY,
                "Reinforced Gateway",
                crate::wotg::REINFORCED_GATEWAY_AT,
                GATE_LOCKED,
            ),
            (
                crate::wotg::ARENA_GATEWAY,
                "Reinforced Gateway",
                crate::wotg::ARENA_GATEWAY_AT,
                GATE_LOCKED,
            ),
        ],
        // re835: missions 9, 10 and 13's markers.
        crate::wotg::JUGNER_FOREST_S => &[
            (
                crate::wotg::ELEGANT_FOOTPRINTS,
                "Elegant Footprints",
                crate::wotg::ELEGANT_FOOTPRINTS_AT,
                crate::wotg::text::FOOTPRINTS,
            ),
            (
                crate::wotg::HUMUS_PAST,
                "Humus-rich Earth",
                crate::wotg::HUMUS_AT,
                crate::wotg::text::HUMUS,
            ),
        ],
        crate::wotg::JUGNER_FOREST => &[(
            crate::wotg::HUMUS_PRESENT,
            "Humus-rich Earth",
            crate::wotg::HUMUS_AT,
            crate::wotg::text::HUMUS,
        )],
        crate::wotg::SAUROMUGUE_CHAMPAIGN_S => &[(
            crate::wotg::BULWARK_GATE,
            "Bulwark Gate",
            crate::wotg::BULWARK_GATE_AT,
            crate::wotg::text::BULWARK,
        )],
        // re861: missions 18 and 19's Regal Pawprints (re870: and 23's
        // eighth).
        crate::wotg::BEAUCEDINE_GLACIER_S => &PAWPRINT_SPOTS,
        // re870: missions 29 and 30's markers.
        crate::wotg::BATALLIA_DOWNS => &[(
            crate::wotg::WEATHERED_GRAVESTONE,
            "Weathered Gravestone",
            crate::wotg::GRAVESTONE_AT,
            crate::wotg::valor_text::GRAVESTONE,
        )],
        crate::wotg::XARCABARD_S => &[
            (
                crate::wotg::RALLY_POINT_RED,
                "Rally Point: Red",
                crate::wotg::RALLY_POINT_AT,
                crate::wotg::valor_text::RALLY_POINT,
            ),
            // re906: missions 31 and 32's rally points and snow.
            (
                crate::wotg::RALLY_POINT_GREEN,
                "Rally Point: Green",
                crate::wotg::RALLY_GREEN_AT,
                crate::wotg::storm_text::RALLY_GREEN,
            ),
            (
                crate::wotg::RALLY_POINT_BLUE,
                "Rally Point: Blue",
                crate::wotg::RALLY_BLUE_AT,
                crate::wotg::storm_text::RALLY_BLUE,
            ),
            (
                crate::wotg::SPELL_WORKED_SNOW,
                "Spell-worked Snow",
                crate::wotg::SPELL_WORKED_AT,
                crate::wotg::storm_text::SNOW,
            ),
            (
                crate::wotg::EXCAVATED_SNOW,
                "Excavated Snow",
                crate::wotg::EXCAVATED_AT,
                crate::wotg::storm_text::SNOW,
            ),
        ],
        // re906: mission 33's markers.
        crate::wotg::CASTLE_ZVAHL_BAILEYS_S => &[
            (
                crate::wotg::PECULIAR_GLINT,
                "Peculiar Glint",
                crate::wotg::PECULIAR_GLINT_AT,
                crate::wotg::storm_text::PECULIAR_GLINT,
            ),
            (
                crate::wotg::ORNATE_BLOCK,
                "Ornate Block",
                crate::wotg::ORNATE_BLOCK_AT,
                crate::wotg::storm_text::ORNATE_BLOCK,
            ),
        ],
        // Mission 37's door.
        crate::wotg::THRONE_ROOM_S => &[(
            crate::wotg::THRONE_DOOR,
            "Throne Room",
            crate::wotg::THRONE_DOOR_AT,
            crate::wotg::dusk_text::THRONE_DOOR,
        )],
        _ => &[],
    };
    spots
        .iter()
        .filter_map(|(id, name, at, page)| {
            let at = Vec3::from(*at);
            collision
                .ground(Vec2::new(at.x, at.z), at.y + 2.)
                .filter(|g| (g.height - at.y).abs() <= 2.)
                .map(|g| Npc {
                    id: *id,
                    name: (*name).into(),
                    position: Vec3::new(at.x, g.height, at.z),
                    pages: vec![(*page).into()],
                })
        })
        .collect()
}

/// re861: the Regal Pawprints of Beaucedine Glacier [S] (undrawn markers:
/// LandSandBoat's standard look 52 has no rig).
const PAWPRINT_SPOTS: [(u32, &str, [f32; 3], &str); 8] = [
    pawprint_spot(0),
    pawprint_spot(1),
    pawprint_spot(2),
    pawprint_spot(3),
    pawprint_spot(4),
    pawprint_spot(5),
    pawprint_spot(6),
    (
        crate::wotg::REGAL_PAWPRINTS_EIGHT.0,
        "Regal Pawprints",
        crate::wotg::REGAL_PAWPRINTS_EIGHT.1,
        crate::wotg::text::PAWPRINTS,
    ),
];
const fn pawprint_spot(i: usize) -> (u32, &'static str, [f32; 3], &'static str) {
    let (id, at) = crate::wotg::REGAL_PAWPRINTS[i];
    (id, "Regal Pawprints", at, crate::wotg::text::PAWPRINTS)
}

/// The door's page when no mission step answers (engine text).
const DOOR_SHUT: &str = "The door is firmly shut.";
/// re814: a gateway's page when no mission step answers (La Vaule [S]'s
/// `GATE_IS_LOCKED`).
const GATE_LOCKED: &str = "The gate is locked.";

/// Whether `id` in `zone` is a mission actor of this module.
pub(super) fn actor(zone: u16, id: u32) -> bool {
    (zone, id) == (crate::wotg::SOUTHERN_SAN_DORIA_S, crate::wotg::LION_SPRINGS)
        || (zone, id) == (crate::wotg::UPPER_JEUNO, crate::wotg::TURLOUGH)
        || (zone, id) == (crate::wotg::LA_VAULE_S, crate::wotg::REINFORCED_GATEWAY)
        || (zone, id) == (crate::wotg::LA_VAULE_S, crate::wotg::ARENA_GATEWAY)
        // re835: missions 8-14.
        || matches!(
            (zone, id),
            (crate::wotg::SOUTHERN_SAN_DORIA_S, crate::wotg::RAUSTIGNE)
                | (crate::wotg::JUGNER_FOREST_S, crate::wotg::ELEGANT_FOOTPRINTS)
                | (crate::wotg::JUGNER_FOREST_S, crate::wotg::HUMUS_PAST)
                | (crate::wotg::JUGNER_FOREST, crate::wotg::HUMUS_PRESENT)
                | (crate::wotg::SOUTHERN_SAN_DORIA, crate::wotg::AMAURA)
                | (crate::wotg::BASTOK_MARKETS_S, crate::wotg::RADFORD)
                | (crate::wotg::WINDURST_WATERS_S, crate::wotg::VELDA_GALDA)
                | (crate::wotg::SAUROMUGUE_CHAMPAIGN_S, crate::wotg::BULWARK_GATE)
                // re842: mission 14's Underpass Hatch (`gate_passages`
                // places it and carries the character on).
                | (crate::wotg::BATALLIA_DOWNS_S, crate::wotg::UNDERPASS_HATCH)
        )
        // re861: missions 18 and 19's Regal Pawprints.
        || (zone == crate::wotg::BEAUCEDINE_GLACIER_S
            && crate::wotg::Progress::pawprint_number(id).is_some())
        // re870: missions 21-30's knights, Halver and markers.
        || (zone == crate::wotg::SOUTHERN_SAN_DORIA_S
            && crate::wotg::Progress::petition_actor(id))
        || matches!(
            (zone, id),
            (crate::wotg::CHATEAU_DORAGUILLE, crate::wotg::HALVER)
                | (crate::wotg::BATALLIA_DOWNS, crate::wotg::WEATHERED_GRAVESTONE)
                | (crate::wotg::XARCABARD_S, crate::wotg::RALLY_POINT_RED)
                // re906.
                | (crate::wotg::XARCABARD_S, crate::wotg::RALLY_POINT_GREEN)
                | (crate::wotg::XARCABARD_S, crate::wotg::RALLY_POINT_BLUE)
                | (crate::wotg::XARCABARD_S, crate::wotg::SPELL_WORKED_SNOW)
                | (crate::wotg::XARCABARD_S, crate::wotg::EXCAVATED_SNOW)
                | (crate::wotg::CASTLE_ZVAHL_BAILEYS_S, crate::wotg::PECULIAR_GLINT)
                | (crate::wotg::CASTLE_ZVAHL_BAILEYS_S, crate::wotg::ORNATE_BLOCK)
                // Mission 37.
                | (crate::wotg::THRONE_ROOM_S, crate::wotg::THRONE_DOOR)
        )
}

/// Speaking to (or examining) `actor`: `true` when a mission step answered
/// (a resident's own talk then stays silent).
pub(super) fn talk(state: &mut State, actor: u32) -> bool {
    let Some(zone) = state.area.as_ref().map(|a| a.binding().area_ordinal) else {
        return false;
    };
    if epilogue_talk(state, actor) {
        return true;
    }
    if !self::actor(zone, actor) {
        return false;
    }
    let keys = state.key_items;
    let mut progress = state.wotg;
    let open = state.wings_field.is_some();
    let today = crate::crystal_war::vanadiel_day(state.clock);
    let bag = state.inventory;
    let carried = |item| bag.count(item) > 0;
    let bulb = carried(crate::inventory::Item::CernunnosBulb);
    let step = match actor {
        crate::wotg::LION_SPRINGS => progress.lion_springs(&keys),
        crate::wotg::TURLOUGH => progress.turlough(&keys),
        crate::wotg::REINFORCED_GATEWAY => progress.reinforced_gateway(&keys),
        // re835: missions 8-14.
        crate::wotg::RAUSTIGNE => progress.raustigne(&keys),
        crate::wotg::ELEGANT_FOOTPRINTS => {
            // LandSandBoat's `math.randomInt(1, 3)`, from the clock.
            let roll = 1 + (state.clock.ticks().wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 33) % 3;
            progress.elegant_footprints(&keys, carried, roll as u8)
        }
        crate::wotg::HUMUS_PAST => progress.humus_past(&keys, bulb),
        crate::wotg::HUMUS_PRESENT => progress.humus_present(
            &keys,
            state.cernunnos.is_some(),
            state.cernunnos == Some(true),
        ),
        crate::wotg::AMAURA => progress.amaura(&keys, bulb, today),
        crate::wotg::RADFORD => progress.radford(&keys),
        crate::wotg::VELDA_GALDA => progress.velda_galda(&keys),
        crate::wotg::BULWARK_GATE => progress.bulwark_gate(&keys),
        crate::wotg::UNDERPASS_HATCH => progress.underpass_hatch(&keys),
        // re870: missions 21-30.
        // re906: Eumielle's, Hauberliond's and Sabiliont's trades first.
        _ if crate::wotg::Progress::petition_actor(actor) => progress
            .petition_trade(
                &keys,
                actor,
                carried(crate::inventory::Item::AnglersCassoulet),
                state.craft_held(crate::wotg::CROSSBOW_BOLT),
                state.craft_held(crate::wotg::GYSAHL_GREENS),
            )
            .or_else(|| progress.petition_knight(&keys, actor, carried)),
        crate::wotg::HALVER => progress.halver(&keys),
        crate::wotg::WEATHERED_GRAVESTONE => {
            progress.gravestone(&keys, carried(crate::inventory::Item::Lilac))
        }
        // re906: and missions 31-33's rally points and snow.
        crate::wotg::RALLY_POINT_RED => progress
            .rally_point(&keys)
            .or_else(|| progress.storm_rally(&keys, actor)),
        crate::wotg::RALLY_POINT_GREEN
        | crate::wotg::RALLY_POINT_BLUE
        | crate::wotg::SPELL_WORKED_SNOW
        | crate::wotg::EXCAVATED_SNOW
        | crate::wotg::PECULIAR_GLINT
        | crate::wotg::ORNATE_BLOCK => progress.storm_rally(&keys, actor),
        // Mission 37's door into the arena.
        crate::wotg::THRONE_DOOR => progress.throne_door(&keys),
        // re861: missions 18 and 19's Regal Pawprints.
        _ if crate::wotg::Progress::pawprint_number(actor).is_some() => {
            let n = crate::wotg::Progress::pawprint_number(actor).unwrap_or(0);
            let halphas = crate::wotg::Halphas {
                up: state.halphas == Some(false)
                    && state.quest_spawn_present(crate::wotg::COUNT_HALPHAS),
                engaged: state.practice.as_ref().is_some_and(|r| r.active()),
            };
            progress.pawprints_on(&keys, n, halphas, today)
        }
        // re814: arena 1's gateway always leads out (a character is never
        // kept inside an arena without its battlefield).
        _ => Some(crate::wotg::arena_exit()),
    };
    let Some(step) = step else {
        return false;
    };
    if actor == crate::wotg::ARENA_GATEWAY {
        if open {
            stop_galarhigg(state);
        }
        state.battle.push(
            state.clock.ticks(),
            crate::battle::Kind::WingsBattlefieldLeft,
        );
    }
    state.wotg = progress;
    let page = step.page.clone();
    // re835: a trade's item, the key item lines and mission 10's call.
    if let Some(item) = step.take {
        state.inventory.remove(item, 1);
    }
    // re906: a trade's satchel items.
    if let Some((id, n)) = step.take_satchel {
        state.craft_take(id, n);
    }
    let call = step.call;
    let pawprint = step.pawprint;
    let answer = step.answer;
    apply(state, step);
    if let Some(npc) = state.npcs.iter_mut().find(|n| n.id == actor) {
        if !page.is_empty() {
            npc.pages = vec![page];
        }
    }
    // re861: mission 19's pawprint calls Count Halphas; mission 10's
    // Humus-rich Earth Cernunnos.
    if call && state.wotg.halphas_wanted(&keys) {
        state.halphas = Some(false);
    } else if call {
        state.cernunnos = Some(false);
    }
    // re861: a minigame's answer is read back (its win and its timer).
    if let Some(p) = pawprint {
        super::event_answer_actions::expect(
            state,
            actor,
            crate::event_answer::Keeps::Is(crate::wotg::PAWPRINT_WINS),
            crate::event_answer::Otherwise::Pawprint(p),
        );
    }
    // re870: mission 21's quizzes, RPS training, claw trade and petition.
    if let Some(a) = answer {
        super::event_answer_actions::expect(
            state,
            actor,
            crate::event_answer::Keeps::Is(1),
            crate::event_answer::Otherwise::Wings(a),
        );
    }
    true
}

/// What missions 38 to 54 ask of the character.
fn asks(state: &State) -> crate::wotg::Asks {
    use crate::loadout::Slot;
    let done = |id| state.quest_log.status(7, id) == crate::quest_log::Status::Completed;
    crate::wotg::Asks {
        armed: [Slot::Main, Slot::Sub]
            .into_iter()
            .any(|s| state.inventory.equipped(s).is_some()),
        gate: done(FACE_OF_THE_FUTURE) || done(BONDS_OF_MYTHRIL),
    }
}
/// Quests of the Crystal War log (LandSandBoat's ids).
const BONDS_OF_MYTHRIL: u16 = 59;
const FACE_OF_THE_FUTURE: u16 = 61;
const MALIGN_MALADIES: u16 = 72;
/// Her Memories' other three quests; the two Footfalls are one.
const MEMORIES: [&[u16]; 4] = [&[64], &[68], &[69, 70], &[MALIGN_MALADIES]];

/// Speaking to (or examining) `actor` on missions 38 to 54
/// (`crate::wotg::Progress::epilogue`): `true` when a step answered.
pub(super) fn epilogue_talk(state: &mut State, actor: u32) -> bool {
    let Some(zone) = state.area.as_ref().map(|a| a.binding().area_ordinal) else {
        return false;
    };
    let point = crate::quest_log::point(zone, actor);
    let target = match (zone, actor) {
        (crate::wotg::SOUTHERN_SAN_DORIA_S, crate::wotg::LION_SPRINGS) => "Lion_Springs",
        (crate::wotg::XARCABARD_S, crate::wotg::RALLY_POINT_RED) => "Rally_Point_Red",
        (crate::wotg::SAUROMUGUE_CHAMPAIGN_S, crate::wotg::BULWARK_GATE) => "Bulwark_Gate",
        (crate::landscapes::WALK_OF_ECHOES, crate::rov::ORNATE_DOOR) => "_521",
        _ if crate::shadowreign::maw_for(zone, actor).is_some() => "Cavernous_Maw",
        _ if crate::level99_areas::way(zone, actor).is_some() => "Veridical_Conflux",
        _ => match point {
            Some(p) => p.name.as_str(),
            None => return false,
        },
    };
    let (keys, asks, bag) = (state.key_items, asks(state), state.inventory);
    let mut progress = state.wotg;
    let Some(step) = progress.epilogue(&keys, zone, Some(target), asks, |i| bag.count(i) > 0)
    else {
        return false;
    };
    if !take_epilogue(state, progress, step, actor) {
        return true;
    }
    // The scene is the spot's whole answer.
    if let Some(npc) = state.npcs.iter_mut().find(|n| n.id == actor) {
        npc.pages.clear();
    }
    true
}

/// Apply an epilogue step (its trade, reward, scene and way). `false`: its
/// reward does not fit in the bag, and nothing is taken.
fn take_epilogue(
    state: &mut State,
    progress: crate::wotg::Progress,
    step: crate::wotg::Step,
    actor: u32,
) -> bool {
    let mut bag = state.inventory;
    if let Some(item) = step.take {
        bag.remove(item, 1);
    }
    if step.give.is_some_and(|item| !bag.add(item, 1)) {
        state.battle.push(
            state.clock.ticks(),
            crate::battle::Kind::LimitBreakEvent("You cannot carry any more items."),
        );
        return false;
    }
    state.inventory = bag;
    state.wotg = progress;
    if let Some(item) = step.give {
        state.battle.push(
            state.clock.ticks(),
            crate::battle::Kind::RewardObtained { item, count: 1 },
        );
    }
    let answer = step.epilogue;
    apply(state, step);
    if let Some((row, keeps)) = answer {
        super::event_answer_actions::expect(
            state,
            actor,
            crate::event_answer::Keeps::Is(keeps),
            crate::event_answer::Otherwise::Epilogue(row),
        );
    }
    true
}

/// The answer to an epilogue scene (`Otherwise::Epilogue`).
pub(super) fn settle_epilogue(state: &mut State, row: u8, keep: bool) {
    let mut progress = state.wotg;
    if let Some(step) = progress.settle_epilogue(row, keep) {
        take_epilogue(state, progress, step, 0);
    }
}

/// Mission 41, Her Memories: over once its four quests are done.
pub(super) fn gather_memories(state: &mut State) {
    let done = MEMORIES.iter().all(|any| {
        any.iter()
            .any(|id| state.quest_log.status(7, *id) == crate::quest_log::Status::Completed)
    });
    let keys = state.key_items;
    let mut progress = state.wotg;
    if let Some(id) = done.then(|| progress.memories_gathered(&keys)).flatten() {
        state.wotg = progress;
        state
            .battle
            .push(state.clock.ticks(), crate::battle::Kind::WingsMission(id));
    }
}

/// A monster of missions 46 and 51's battles defeated; the last carries the
/// character back to the hall.
pub(super) fn epilogue_defeated(state: &mut State, id: u32) {
    let mut progress = state.wotg;
    let Some(won) = progress.epilogue_foe_fell(id) else {
        return;
    };
    state.wotg = progress;
    if won {
        state.battle.push(
            state.clock.ticks(),
            crate::battle::Kind::LimitBreakEvent(crate::wotg::epilogue_text::BATTLE_WON),
        );
        super::quest_log_actions::carry(state, 0, crate::level99_areas::scene_point("wings-hall"));
    }
}

/// re861: Count Halphas's defeat (mission 19 at status 1): status 2.
pub(super) fn halphas_defeated(state: &mut State) -> bool {
    let keys = state.key_items;
    if !state.wotg.halphas_defeated(&keys) {
        return false;
    }
    state.halphas = Some(true);
    true
}

/// Plays a step's owned event, logs a completed mission, opens or closes
/// mission 7's battlefield and leaves its re-entry request.
fn apply(state: &mut State, step: crate::wotg::Step) {
    // re835: the key item lines; re842: here, so an arrival's step shows
    // them too.
    for note in step.notes.iter().copied() {
        state.battle.push(
            state.clock.ticks(),
            crate::battle::Kind::LimitBreakEvent(note),
        );
    }
    // re870: lines with values (mission 21's signatures).
    for line in step.log.iter().copied() {
        state.battle.push(state.clock.ticks(), line);
    }
    if let Some(id) = step.completed {
        state
            .battle
            .push(state.clock.ticks(), crate::battle::Kind::WingsMission(id));
    }
    match step.field {
        Some(true) => {
            state.wings_field = Some(crate::wotg::Field::open());
            state.battle.push(
                state.clock.ticks(),
                crate::battle::Kind::WingsBattlefield(crate::battlefield::Event::Entered),
            );
        }
        Some(false) => state.wings_field = None,
        None => {}
    }
    // re814: the time-limit loss has no owned event (event 0).
    if step.event != 0 {
        let serial = state.maw_event.map_or(1, |(_, _, s, _)| s + 1);
        state.maw_event = Some((step.zone, step.event, serial, step.params));
    }
    // re906: a step through a gate passage (missions 31 and 32's snow):
    // the warp request the host carries out once the page closes.
    if let Some(p) = step
        .passage
        .and_then(crate::gate_passages::by_index)
        .filter(|_| state.warp_lifecycle_blocker().is_none())
    {
        let scene = state.area.as_ref().map_or(0, |a| a.binding().scene);
        state.warp_request = Some(crate::warp_network::Request {
            key: crate::warp_network::Key {
                network: crate::warp_network::Network::Waypoint,
                index: p.index,
            },
            scene,
            site: p.id,
            home: state.player.position,
            fee: 0,
        });
        state.moving = false;
    }
    match step.carry {
        Some((crate::warp_network::Network::Level99, index)) => {
            super::quest_log_actions::carry(state, 0, Some(index));
        }
        Some((network, index)) => {
            state.warp_request = Some(crate::warp_network::Request {
                key: crate::warp_network::Key { network, index },
                scene: state.area.as_ref().map_or(0, |a| a.binding().scene),
                site: 0,
                home: state.player.position,
                fee: 0,
            });
            state.moving = false;
        }
        None => {}
    }
    if let Some(to) = step.reenter {
        state.reentry = Some(crate::reentry::Request::new(
            step.zone,
            to.at,
            to.rot,
            state.reentry,
        ));
        state.moving = false;
    }
}

/// re814: a fight against Galarhigg ends (the battlefield closes): the
/// round is stopped as a battlefield's close stops it, and his ambient
/// round retires.
fn stop_galarhigg(state: &mut State) {
    state.ambient.retire(crate::wotg::GALARHIGG);
    let Some(round) = state.practice.as_mut().filter(|r| {
        r.active() && r.opponent == crate::practice::Opponent::Area(crate::wotg::GALARHIGG)
    }) else {
        return;
    };
    round.finish(if state.health.hp == 0 {
        crate::practice::Outcome::Lost
    } else {
        crate::practice::Outcome::Stopped
    });
    state.auto_attack = None;
    state.party_battle.cancel_actions();
    state.magic.interrupt();
    state.real_magic.interrupt();
    state.summoner.cancel_summon();
    state.dark_knight.clear_sealed_cast();
    state.brace.cancel();
    state.area_combat.resolve(state.practice);
    state
        .area_motion
        .resolve(state.area.as_deref(), &state.area_combat, state.practice);
    state.poison.reconcile(state.practice);
}

/// re814: mission 7's battlefield clock (60 Hz): knocked out, the
/// battlefield is lost where the character lies; at the time limit it is
/// lost and the character is put back out at the Reinforced Gateway.
/// `true` when it closed.
pub(super) fn tick_battlefield(state: &mut State) -> bool {
    let Some(mut field) = state.wings_field else {
        return false;
    };
    let event = if state.health.hp == 0 {
        crate::battlefield::Event::Fell
    } else if field.tick() {
        crate::battlefield::Event::TimedOut
    } else {
        state.wings_field = Some(field);
        return false;
    };
    stop_galarhigg(state);
    state.wings_field = None;
    state.battle.push(
        state.clock.ticks(),
        crate::battle::Kind::WingsBattlefield(event),
    );
    if event == crate::battlefield::Event::TimedOut {
        apply(state, crate::wotg::battlefield_lost());
    }
    true
}

/// re814: Galarhigg's defeat inside the open battlefield wins it: 32001
/// (status 2) and the way back out (LandSandBoat's `setPos`). `true` when
/// it counted.
pub(super) fn galarhigg_defeated(state: &mut State) -> bool {
    let Some(field) = state.wings_field else {
        return false;
    };
    let keys = state.key_items;
    let mut progress = state.wotg;
    let Some(step) = progress.battlefield_won(&keys, field) else {
        return false;
    };
    state.wotg = progress;
    state.battle.push(
        state.clock.ticks(),
        crate::battle::Kind::WingsBattlefield(crate::battlefield::Event::Won),
    );
    apply(state, step);
    true
}

impl Authority {
    /// re800: arriving in this area from area `from` (the area the character
    /// left; re813: the area itself after a same-area re-entry): the
    /// current WotG mission's owned arrival event plays and the mission
    /// moves on (mission 3's 67; mission 4's 152 and 153; mission 5's 7;
    /// re814: mission 6's 1 and mission 7's 6). `true` when one did.
    /// re814: an open battlefield calls Galarhigg up on the arrival in its
    /// arena.
    /// re846: the arrival, then the titles its completions earned
    /// (`authority::award_titles`).
    pub fn wings_arrival(&mut self, from: Option<u16>) -> bool {
        let before = crate::titles::implied(&super::titles_done(&self.state));
        let played = self.wings_arrival_step(from);
        super::award_titles(self.state.as_mut(), &before);
        played
    }
    fn wings_arrival_step(&mut self, from: Option<u16>) -> bool {
        let state = self.state.as_mut();
        let Some(zone) = state.area.as_ref().map(|a| a.binding().area_ordinal) else {
            return false;
        };
        let keys = state.key_items;
        // re835: an arrival clears missions 9 and 10's must-zone and
        // once-per-zone marks, and mission 10's call (a local variable).
        state.wotg.zoned();
        state.cernunnos = None;
        // re861: and mission 19's Count Halphas (despawned on leaving).
        state.halphas = None;
        let mut progress = state.wotg;
        let step = progress.arrive(&keys, from, zone).or_else(|| {
            progress.epilogue(&keys, zone, None, crate::wotg::Asks::default(), |_| false)
        });
        let mut played = step.is_some();
        if let Some(step) = step {
            // re846: a step that gives an item waits while the bag is full.
            let mut bag = state.inventory;
            if step.give.is_none_or(|item| bag.add(item, 1)) {
                state.inventory = bag;
                state.wotg = progress;
                apply(state, step);
            } else {
                state.battle.push(
                    state.clock.ticks(),
                    crate::battle::Kind::LimitBreakEvent("You cannot carry any more items."),
                );
                played = false;
            }
        }
        if self.state.wings_field.is_some() && self.summon_quest_spawns().is_err() {
            // The arena has no floor for him: the battlefield cannot be
            // fought here and closes (nothing else changes).
            self.state.as_mut().wings_field = None;
        }
        played
    }
    /// re814: after a save (which dismissed them), the quest monsters still
    /// called up come back (mission 7's Galarhigg while its battlefield is
    /// open; an Orc dismissed undefeated waits for its ??? again).
    pub fn recall_quest_spawns(&mut self) -> Result<(), String> {
        // re835: and mission 10's Cernunnos while his call holds.
        // re842: and an instance battle's monsters while it is open.
        if self.state.wings_field.is_some()
            || self.state.cernunnos == Some(false)
            || self.state.halphas == Some(false)
            // A Crystalline Prophecy's called Goblin.
            || self.state.acp_called.is_some()
            || self.state.acp_fight.is_some_and(|f| !f.ended)
            // A Shantotto Ascension's called prime.
            || self.state.asa_called.is_some()
            // Rhapsodies of Vana'diel's called monster.
            || self.state.rov_called.is_some()
            || self.state.instance_battle.is_some()
            || self.state.orb_battle.is_some_and(|b| b.open_fight())
            || self.state.amk_fight.is_some_and(|f| !f.ended)
        {
            self.summon_quest_spawns()?;
        }
        Ok(())
    }
    /// re814: a same-area re-entry keeps mission 7's open battlefield (its
    /// entry is one) when the character stays in La Vaule [S].
    pub fn carry_wings_field(&mut self, field: Option<crate::wotg::Field>) {
        let zone = self.state.area.as_ref().map(|a| a.binding().area_ordinal);
        self.state.as_mut().wings_field = field.filter(|_| zone == Some(crate::wotg::LA_VAULE_S));
    }
    /// re813: the departure of a live same-area re-entry: every
    /// world-local round, battle and trial ends as a warp's departure ends
    /// them (`settled_departure_checkpoint`); nothing is paid. Only the
    /// live request issues it.
    pub fn reentry_checkpoint(
        &self,
        request: crate::reentry::Request,
    ) -> Result<Checkpoint, String> {
        self.departing(|a| {
            if a.state.reentry != Some(request)
                || a.state.health.hp == 0
                || a.state.player.motion.airborne()
                || a.state
                    .area
                    .as_ref()
                    .is_none_or(|area| area.binding().area_ordinal != request.zone())
            {
                return Err("Re-entry requires the live request of a living character".into());
            }
            a.settled_departure_checkpoint()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wotg as w;

    /// La Vaule [S] on flat floors under the gateways, the arena's entry,
    /// Galarhigg's spot and the battlefield's exits.
    fn la_vaule() -> Authority {
        use crate::area::{Binding, Definition};
        let patch = |c: Vec3, r: f32| {
            [
                [
                    [c.x - r, c.y, c.z - r],
                    [c.x + r, c.y, c.z + r],
                    [c.x + r, c.y, c.z - r],
                ],
                [
                    [c.x - r, c.y, c.z - r],
                    [c.x - r, c.y, c.z + r],
                    [c.x + r, c.y, c.z + r],
                ],
            ]
        };
        let tris: Vec<_> = [
            (Vec3::new(-112., 0.832, -179.8), 6.),
            (Vec3::new(-317., 120.832, 380.2), 6.),
            (Vec3::new(-449.661, 116.5, 361.521), 6.),
            (Vec3::new(-260.44, -0.134, -156.652), 6.),
        ]
        .into_iter()
        .flat_map(|(c, r)| patch(c, r))
        .collect();
        let floor = CollisionWorld::new(tris);
        let scene = crate::warp_network::scene(w::LA_VAULE_S).unwrap();
        let base = std::sync::Arc::new(
            Definition::new_with_spawn(
                Binding {
                    scene,
                    area_ordinal: w::LA_VAULE_S,
                    entity_slot: 6805,
                    entity_source: 91,
                    area_source: 97,
                },
                vec![],
                Vec3::new(-111., 0.832, -179.8),
            )
            .unwrap(),
        );
        let mut a = Authority::new_area(floor, Vec2::ZERO, scene, base).unwrap();
        a.state
            .key_items
            .grant(crate::key_items::KeyItem::PureWhiteFeather);
        a
    }

    /// re814: mission 7's gateway, its battlefield (Galarhigg called up
    /// while it is open, his defeat the win), the time limit's loss and
    /// the arena gateway's way out.
    #[test]
    fn purple_the_new_black_opens_its_battlefield_and_galarhigg_wins_it() {
        let mut a = la_vaule();
        let ids: Vec<u32> = a.state.npcs.iter().map(|n| n.id).collect();
        assert!(ids.contains(&w::REINFORCED_GATEWAY) && ids.contains(&w::ARENA_GATEWAY));
        // Off mission 7 the gateway is locked.
        let state = a.state.as_mut();
        assert!(!talk(state, w::REINFORCED_GATEWAY));
        state.wotg = w::Progress::purple_seed(0).unwrap();
        assert!(talk(state, w::REINFORCED_GATEWAY));
        assert_eq!(
            state.maw_event.map(|(z, e, _, p)| (z, e, p)),
            Some((85, 2, Some(w::MISSION_SEVEN_GATEWAY_PARAMS)))
        );
        assert_eq!(state.wotg.status(), 1);
        assert!(state.reentry.is_none() && state.wings_field.is_none());
        // Not open: Galarhigg is not up.
        assert!(state.field_dormant(w::GALARHIGG));
        // The battlefield: 32000 and the entry into arena 1.
        assert!(talk(state, w::REINFORCED_GATEWAY));
        assert_eq!(
            state.maw_event.map(|(_, e, _, p)| (e, p)),
            Some((32000, Some(w::BATTLEFIELD_MENU_PARAMS)))
        );
        let entry = state.reentry.unwrap();
        assert_eq!(entry.zone(), 85);
        assert_eq!(entry.at.position, Vec3::new(-320., 120., 380.2));
        assert_eq!(state.wings_field, Some(w::Field::open()));
        assert!(!state.field_dormant(w::GALARHIGG));
        // The arrival (the host's re-entry) calls him up, a notorious
        // monster outside the released population.
        a.state.reentry = None;
        assert!(!a.wings_arrival(Some(85)));
        assert!(a.state.quest_spawn_present(w::GALARHIGG));
        let enemy = crate::enemies::builtin()
            .unwrap()
            .actor(w::GALARHIGG)
            .unwrap();
        assert_eq!(enemy.level, 65);
        // A save dismisses him; the session's battlefield calls him back.
        a.dismiss_quest_spawns().unwrap();
        assert!(!a.state.quest_spawn_present(w::GALARHIGG));
        a.recall_quest_spawns().unwrap();
        assert!(a.state.quest_spawn_present(w::GALARHIGG));
        // The clock runs; his defeat wins: 32001 with the time spent,
        // status 2, LandSandBoat's setPos back into the zone.
        for _ in 0..600 {
            assert!(!tick_battlefield(a.state.as_mut()));
        }
        let state = a.state.as_mut();
        assert!(crystal_war_actions::defeat(state, w::GALARHIGG));
        assert_eq!(
            state.maw_event.map(|(_, e, _, p)| (e, p)),
            Some((32001, Some([1, 10, 1, 10, 85, 1, 0, 0])))
        );
        assert_eq!(state.wotg.status(), 2);
        assert!(state.wings_field.is_none());
        let out = state.reentry.unwrap();
        assert_eq!(out.at.position, Vec3::new(-260.44, -0.134, -156.652));
        assert!(state.battle.entries().iter().any(|e| matches!(
            e.kind,
            crate::battle::Kind::WingsBattlefield(crate::battlefield::Event::Won)
        )));
        assert!(!crystal_war_actions::defeat(state, w::GALARHIGG));
        // The win's re-entry: 6 completes mission 7.
        state.reentry = None;
        a.dismiss_quest_spawns().unwrap();
        assert!(a.wings_arrival(Some(85)));
        assert_eq!(a.state.maw_event.unwrap().1, 6);
        assert_eq!(
            a.state.wotg.mission(&a.state.key_items),
            w::IN_THE_NAME_OF_THE_FATHER
        );
        assert!(a.state.battle.entries().iter().any(|e| matches!(
            e.kind,
            crate::battle::Kind::WingsMission(w::PURPLE_THE_NEW_BLACK)
        )));
        // Mission 8 current: the gateway is locked again.
        let state = a.state.as_mut();
        let serial = state.maw_event.unwrap().2;
        assert!(!talk(state, w::REINFORCED_GATEWAY));
        assert_eq!(state.maw_event.unwrap().2, serial);
    }

    #[test]
    fn the_battlefield_is_lost_at_its_time_limit_and_its_gateway_leads_out() {
        let mut a = la_vaule();
        a.state.wotg = w::Progress::purple_seed(1).unwrap();
        let state = a.state.as_mut();
        assert!(talk(state, w::REINFORCED_GATEWAY));
        assert!(state.wings_field.is_some());
        state.reentry = None;
        let serial = state.maw_event.unwrap().2;
        for _ in 0..(w::BATTLEFIELD_LIMIT - 1) {
            assert!(!tick_battlefield(state));
        }
        assert!(tick_battlefield(state));
        // No owned loss event; the way back out to the gateway.
        assert_eq!(state.maw_event.unwrap().2, serial);
        assert!(state.wings_field.is_none());
        assert_eq!(
            state.reentry.unwrap().at.position,
            Vec3::new(-110., 0., -179.8)
        );
        assert_eq!(state.wotg.status(), 1);
        assert!(state.field_dormant(w::GALARHIGG));
        // Knocked out inside: lost where the character lies.
        state.reentry = None;
        assert!(talk(state, w::REINFORCED_GATEWAY));
        state.reentry = None;
        state.health.hp = 0;
        assert!(tick_battlefield(state));
        assert!(state.wings_field.is_none() && state.reentry.is_none());
        assert!(state.battle.entries().iter().any(|e| matches!(
            e.kind,
            crate::battle::Kind::WingsBattlefield(crate::battlefield::Event::Fell)
        )));
        state.health.hp = 100;
        // The arena gateway leads out at any time, open or not.
        assert!(talk(state, w::REINFORCED_GATEWAY));
        state.reentry = None;
        assert!(talk(state, w::ARENA_GATEWAY));
        assert_eq!(state.maw_event.unwrap().1, 32003);
        assert!(state.wings_field.is_none());
        assert_eq!(
            state.reentry.unwrap().at.position,
            Vec3::new(-110., 0., -179.8)
        );
        state.reentry = None;
        a.state.wotg = w::Progress::default();
        let state = a.state.as_mut();
        assert!(talk(state, w::ARENA_GATEWAY));
        assert!(state.reentry.is_some());
    }

    /// re835: mission 10 in today's Jugner Forest: the Humus-rich Earth's
    /// 33, its call of Cernunnos (a notorious quest monster outside the
    /// released population), his defeat, then 34 and the Cernunnos Resin;
    /// a departure ends the call.
    #[test]
    fn daughter_of_a_knight_calls_cernunnos_at_the_humus_rich_earth() {
        use crate::area::{Binding, Definition};
        let patch = |c: Vec3, r: f32| {
            [
                [
                    [c.x - r, c.y, c.z - r],
                    [c.x + r, c.y, c.z + r],
                    [c.x + r, c.y, c.z - r],
                ],
                [
                    [c.x - r, c.y, c.z - r],
                    [c.x - r, c.y, c.z + r],
                    [c.x + r, c.y, c.z + r],
                ],
            ]
        };
        let earth = Vec3::from(w::HUMUS_AT);
        let floor = CollisionWorld::new(patch(earth, 8.).into_iter().collect::<Vec<_>>());
        let scene = crate::warp_network::scene(w::JUGNER_FOREST).unwrap();
        let base = std::sync::Arc::new(
            Definition::new_with_spawn(
                Binding {
                    scene,
                    area_ordinal: w::JUGNER_FOREST,
                    entity_slot: 6824,
                    entity_source: 91,
                    area_source: 97,
                },
                vec![],
                earth,
            )
            .unwrap(),
        );
        let mut a = Authority::new_area(floor, Vec2::ZERO, scene, base).unwrap();
        a.state
            .key_items
            .grant(crate::key_items::KeyItem::PureWhiteFeather);
        assert!(a.state.npcs.iter().any(|n| n.id == w::HUMUS_PRESENT));
        // Presentation draws it as an undrawn object (a session actor).
        assert_eq!(
            crate::session_actors::presentation_kind(a.state.area.as_deref(), w::HUMUS_PRESENT),
            Some(crate::session_actors::SessionKind::Object)
        );
        let state = a.state.as_mut();
        // Off mission 10 the earth has nothing.
        assert!(!talk(state, w::HUMUS_PRESENT));
        state.wotg = w::Progress::wings_seed(w::DAUGHTER_OF_A_KNIGHT, 3).unwrap();
        assert!(talk(state, w::HUMUS_PRESENT));
        assert_eq!(
            state.maw_event.map(|(z, e, _, _)| (z, e)),
            Some((104, w::HUMUS_SPROUT))
        );
        assert!(state.field_dormant(w::CERNUNNOS));
        // The call: he joins the live population.
        assert!(talk(state, w::HUMUS_PRESENT));
        assert_eq!(state.cernunnos, Some(false));
        a.summon_quest_spawns().unwrap();
        assert!(a.state.quest_spawn_present(w::CERNUNNOS));
        let enemy = crate::enemies::builtin()
            .unwrap()
            .actor(w::CERNUNNOS)
            .unwrap();
        assert_eq!(enemy.level, 75);
        // A save dismisses him; the call brings him back.
        a.dismiss_quest_spawns().unwrap();
        a.recall_quest_spawns().unwrap();
        assert!(a.state.quest_spawn_present(w::CERNUNNOS));
        let state = a.state.as_mut();
        let serial = state.maw_event.unwrap().2;
        assert!(talk(state, w::HUMUS_PRESENT));
        assert_eq!(
            state.maw_event.unwrap().2,
            serial,
            "no event while he stands"
        );
        assert!(crystal_war_actions::defeat(state, w::CERNUNNOS));
        assert_eq!(state.cernunnos, Some(true));
        assert!(talk(state, w::HUMUS_PRESENT));
        assert_eq!(state.maw_event.unwrap().1, w::HUMUS_RESIN);
        assert_eq!(state.wotg.status(), 5);
        assert!(state.battle.entries().iter().any(|e| matches!(
            e.kind,
            crate::battle::Kind::LimitBreakEvent("Obtained key item: Cernunnos Resin.")
        )));
        // An arrival ends the call.
        a.dismiss_quest_spawns().unwrap();
        a.wings_arrival(Some(82));
        assert_eq!(a.state.cernunnos, None);
    }

    /// re861: Beaucedine Glacier [S] on flat floors under the Regal
    /// Pawprints and Count Halphas's spot.
    fn beaucedine() -> Authority {
        use crate::area::{Binding, Definition};
        let patch = |c: Vec3, r: f32| {
            [
                [
                    [c.x - r, c.y, c.z - r],
                    [c.x + r, c.y, c.z + r],
                    [c.x + r, c.y, c.z - r],
                ],
                [
                    [c.x - r, c.y, c.z - r],
                    [c.x - r, c.y, c.z + r],
                    [c.x + r, c.y, c.z + r],
                ],
            ]
        };
        let tris: Vec<_> = w::REGAL_PAWPRINTS
            .iter()
            .map(|(_, at)| Vec3::from(*at))
            .chain([Vec3::new(-20.189, 41.394, -213.315)])
            .flat_map(|c| patch(c, 8.))
            .collect();
        let floor = CollisionWorld::new(tris);
        let scene = crate::warp_network::scene(w::BEAUCEDINE_GLACIER_S).unwrap();
        let start = Vec3::from(w::REGAL_PAWPRINTS[1].1) + Vec3::new(3., 0., 3.);
        let base = std::sync::Arc::new(
            Definition::new_with_spawn(
                Binding {
                    scene,
                    area_ordinal: w::BEAUCEDINE_GLACIER_S,
                    entity_slot: 6836,
                    entity_source: 91,
                    area_source: 97,
                },
                vec![],
                start,
            )
            .unwrap(),
        );
        let mut a = Authority::new_area(floor, Vec2::ZERO, scene, base).unwrap();
        a.state
            .key_items
            .grant(crate::key_items::KeyItem::PureWhiteFeather);
        a
    }

    fn answer(a: &mut Authority, event: u16, option: i32, frames: u32) -> bool {
        a.receive(
            &Request {
                sequence: a.next_sequence(),
                command: Command::EventAnswer {
                    zone: w::BEAUCEDINE_GLACIER_S,
                    event,
                    played: true,
                    option,
                    frames,
                },
            }
            .encode()
            .unwrap(),
        )
        .unwrap()
    }

    /// re861: mission 18's minigames are won by their answer and timer
    /// (read back from the event), the finale completes it; mission 19's
    /// second pawprint calls Count Halphas, his defeat lets 16 and its
    /// re-entry play, whose arrival plays 30.
    #[test]
    fn the_regal_pawprints_minigames_and_count_halphas_walk_missions_eighteen_and_nineteen() {
        let mut a = beaucedine();
        let ids: Vec<u32> = a.state.npcs.iter().map(|n| n.id).collect();
        for (id, _) in w::REGAL_PAWPRINTS {
            assert!(ids.contains(&id), "{id:#x} stands");
            // Presentation draws it as an undrawn object (a session actor).
            assert_eq!(
                crate::session_actors::presentation_kind(a.state.area.as_deref(), id),
                Some(crate::session_actors::SessionKind::Object)
            );
        }
        let paw = |n: usize| w::REGAL_PAWPRINTS[n - 1].0;
        let state = a.state.as_mut();
        // Off the missions: the pawprints' page only.
        assert!(!talk(state, paw(3)));
        state.wotg = w::Progress::wings_seed(w::TRAITOR_IN_THE_MIDST, 0).unwrap();
        assert!(talk(state, paw(3)));
        assert_eq!(state.maw_event.map(|(z, e, _, _)| (z, e)), Some((136, 8)));
        assert!(state.event_answer.is_some());
        // Won too quickly (LandSandBoat's 20 s): nothing.
        assert!(answer(&mut a, 8, 1, 19 * 60));
        assert_eq!(a.state.wotg.status(), 0);
        // Lost (another answer): nothing.
        assert!(talk(a.state.as_mut(), paw(3)));
        assert!(answer(&mut a, 8, 2, 50 * 60));
        assert_eq!(a.state.wotg.status(), 0);
        // Won after 20 s: its bit; the pawprint then has nothing more.
        assert!(talk(a.state.as_mut(), paw(3)));
        assert!(answer(&mut a, 8, 1, 21 * 60));
        assert_eq!(a.state.wotg.status(), 1);
        assert!(!talk(a.state.as_mut(), paw(3)));
        // Pawprint 6 needs no time.
        assert!(talk(a.state.as_mut(), paw(6)));
        assert!(answer(&mut a, 11, 1, 60));
        assert_eq!(a.state.wotg.status(), 1 | 8);
        let state = a.state.as_mut();
        let keys = state.key_items;
        for bit in [1, 2, 4] {
            assert!(state.wotg.win_pawprint(&keys, bit));
        }
        assert!(talk(state, paw(1)));
        assert_eq!(
            state.maw_event.map(|(_, e, _, p)| (e, p)),
            Some((w::PAWPRINTS_FINALE, Some(w::PAWPRINTS_FINALE_PARAMS)))
        );
        assert_eq!(state.wotg.mission(&keys), w::BETRAYAL_AT_BEAUCEDINE);
        // Mission 19: 15, then the call.
        assert!(talk(state, paw(2)));
        assert_eq!(
            state.maw_event.map(|(_, e, _, _)| e),
            Some(w::BETRAYAL_EVENT)
        );
        assert!(state.field_dormant(w::COUNT_HALPHAS));
        assert!(talk(state, paw(2)));
        assert_eq!(state.halphas, Some(false));
        a.summon_quest_spawns().unwrap();
        assert!(a.state.quest_spawn_present(w::COUNT_HALPHAS));
        let enemy = crate::enemies::builtin()
            .unwrap()
            .actor(w::COUNT_HALPHAS)
            .unwrap();
        assert_eq!(enemy.level, 75);
        // While he is up the pawprint senses him.
        let state = a.state.as_mut();
        assert!(talk(state, paw(2)));
        assert_eq!(
            state.npcs.iter().find(|n| n.id == paw(2)).unwrap().pages,
            vec![w::text::UNUSUAL_PRESENCE.to_string()]
        );
        // A save dismisses him; the call brings him back.
        a.dismiss_quest_spawns().unwrap();
        a.recall_quest_spawns().unwrap();
        assert!(a.state.quest_spawn_present(w::COUNT_HALPHAS));
        let state = a.state.as_mut();
        assert!(crystal_war_actions::defeat(state, w::COUNT_HALPHAS));
        assert_eq!(state.wotg.status(), 2);
        assert_eq!(state.halphas, Some(true));
        assert!(talk(state, paw(2)));
        assert_eq!(
            state.maw_event.map(|(_, e, _, p)| (e, p)),
            Some((w::BETRAYAL_AFTER, Some(w::BETRAYAL_AFTER_PARAMS)))
        );
        let back = state.reentry.unwrap();
        assert_eq!(back.zone(), w::BEAUCEDINE_GLACIER_S);
        // The re-entry's arrival: 30 completes it; the call is over.
        a.state.reentry = None;
        assert!(a.wings_arrival(Some(w::BEAUCEDINE_GLACIER_S)));
        assert_eq!(
            a.state.maw_event.map(|(_, e, _, _)| e),
            Some(w::BETRAYAL_DONE)
        );
        assert_eq!(a.state.wotg.mission(&keys), w::ON_THIN_ICE);
        assert_eq!(a.state.halphas, None);
    }
}
