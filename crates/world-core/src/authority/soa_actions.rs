//! re816: Seekers of Adoulin in the authority (`crate::soa`): Darcia and
//! Lower Jeuno's Waypoint (missions 1-1 to 1-3), the Geomagnetic Founts,
//! the arrivals in Ceizak Battlegrounds and Western Adoulin (1-3, 1-4),
//! Brenton (1-5), Sylvie and the homeland Ergon Loci (Dances with Luopans),
//! Octavien and the Yahse Wildflower (Children of the Rune), and the
//! Waypoints of Adoulin and its frontier (warp sites of
//! `warp_network::Network::Waypoint`).
//!
//! Owned events play on the maw channel (`State::maw_event`) as the other
//! expansion lines'. Onward to Adoulin's passage is a warp request the host
//! carries out once 10120 and its dialogue close (as WotG mission 1's maw).
use super::*;
use crate::soa;
use crate::warp_network as wn;

/// The markers of `zone` where their spot stands on this collision.
pub(super) fn markers(collision: &CollisionWorld, zone: u16) -> Vec<Npc> {
    soa::markers()
        .iter()
        .filter(|m| m.zone == zone)
        .filter_map(|m| {
            collision
                .ground(Vec2::new(m.at.x, m.at.z), m.at.y + 2.)
                .filter(|g| (g.height - m.at.y).abs() <= 2.)
                .map(|g| Npc {
                    id: m.id,
                    name: m.name.into(),
                    position: Vec3::new(m.at.x, g.height, m.at.z),
                    pages: vec![page(m.kind)],
                })
        })
        .chain(undrawn_actors(collision, zone))
        .chain(gate_markers(collision, zone))
        .chain(later_actors(collision, zone))
        .chain(xarcabard_spots(collision, zone))
        .collect()
}

/// re905: Xarcabard [S]'s examinable spots (`crate::xarcabard_s`): undrawn
/// talk targets at their LandSandBoat spots with their one line.
fn xarcabard_spots(collision: &CollisionWorld, zone: u16) -> Vec<Npc> {
    crate::xarcabard_s::spots(zone)
        .filter_map(|s| {
            let position = examine_spot(collision, Vec3::new(s.at[0], -s.at[1], s.at[2]))?;
            Some(Npc {
                id: s.id,
                name: s.name.into(),
                position,
                pages: vec![s.page.into()],
            })
        })
        .collect()
}

/// re839: Seekers of Adoulin's actors in the new areas (Chalvava of Rala
/// Waterways, Yorcia Weald's Ergon Locus ??? and Pellucid Afflusion) and
/// Yahse Hunting Grounds' Harvesting Point: undrawn talk targets at their
/// LandSandBoat spots (server x, y, z), their owned rows.
pub(super) const LATER_ACTORS: [(u16, u32, &str, [f32; 3]); 8] = [
    (
        soa::RALA_WATERWAYS,
        soa::CHALVAVA,
        "Chalvava",
        [-318.0, -1.002, -318.0],
    ),
    (
        soa::YORCIA_WEALD,
        soa::YORCIA_LOCUS_QM,
        "Ergon Locus ???",
        [171.814, 0.172, 47.156],
    ),
    (
        soa::YORCIA_WEALD,
        soa::PELLUCID_AFFLUSION,
        "Pellucid Afflusion",
        [-175.1, 1.7, 387.7],
    ),
    (
        soa::YAHSE_HUNTING_GROUNDS,
        soa::HARVESTING_POINT,
        "Harvesting Point",
        [162.83, 0.0, -283.7],
    ),
    // re847: the library's History shelf (LandSandBoat's look has no rig).
    (
        soa::CELENNIA_MEMORIAL_LIBRARY,
        soa::HISTORY,
        "History",
        [-116.251, -3.650, -90.147],
    ),
    // re855: Rala Waterways' Sluice Gate #6 (2-5-2, 2-7; LandSandBoat's
    // standard look 52 has no rig).
    (
        soa::RALA_WATERWAYS,
        soa::SLUICE_GATE,
        "Sluice Gate",
        [-561.522, -7.500, 60.003],
    ),
    // re861: 2-7-1's Storage Container and Antiquated Sluice Gate
    // (LandSandBoat's spots; standard look 52, no rig).
    (
        soa::RALA_WATERWAYS,
        soa::STORAGE_CONTAINER,
        "Storage Container",
        [-150.198, -7.115, 28.964],
    ),
    (
        soa::RALA_WATERWAYS,
        soa::ANTIQUATED_SLUICE_GATE,
        "Antiquated Sluice Gate",
        [-529.361, -7.000, 59.989],
    ),
];

fn later_actors(collision: &CollisionWorld, zone: u16) -> Vec<Npc> {
    LATER_ACTORS
        .iter()
        // re871: chapter 3's undrawn actors (unless placed as residents).
        .chain(
            soa::chapter_three::ACTORS
                .iter()
                // re907: and 3-5-0's Signs of a Struggle.
                .chain(soa::chapter_three_late::ACTORS.iter())
                // And 4-1-1's Port Storage, 4-2's Alpine Trail and 4-2-4's
                // Darkened Crevice.
                .chain(soa::chapter_four::ACTORS.iter())
                .filter(|a| !crate::lsb_npcs::area_npcs(a.0).any(|r| r.id == a.1)),
        )
        .filter(|a| a.0 == zone)
        .filter_map(|(_, id, name, p)| {
            let at = Vec3::new(p[0], -p[1], p[2]);
            let position = examine_spot(collision, at)?;
            Some(Npc {
                id: *id,
                name: (*name).into(),
                position,
                pages: vec![
                    if *name == "Chalvava" || *name == "History" || *name == "Elmric" {
                        crate::lsb_talk::page(name)
                    } else if *id == soa::chapter_three::FONTIS_XANIRA {
                        soa::chapter_three::text::FONTIS.into()
                    } else if *id == soa::chapter_three::SUNRISE_BEACON {
                        soa::chapter_three::text::BEACON.into()
                    } else if *id == soa::chapter_three::BOARDING_HOUSE {
                        soa::chapter_three::text::DOOR.into()
                    } else if let Some(page) = soa::chapter_four::page(*id) {
                        page.into()
                    } else if *id == soa::chapter_three_late::SIGNS_OF_A_STRUGGLE {
                        soa::chapter_three_late::text::SIGNS.into()
                    } else if matches!(
                        *id,
                        soa::chapter_three_late::CRAWLING_CAVE
                            | soa::chapter_three_late::HOLLOWED_PATHWAY
                    ) {
                        // re911: LandSandBoat's `DefaultActions.lua` line of
                        // the Crawling Cave (ENGINE: the Hollowed Pathway,
                        // with no default action there, answers the same).
                        soa::text::NOTHING_OUT_OF_ORDINARY.into()
                    } else if matches!(
                        *id,
                        soa::SLUICE_GATE | soa::STORAGE_CONTAINER | soa::ANTIQUATED_SLUICE_GATE
                    ) {
                        soa::text::NOTHING_OUT_OF_ORDINARY.into()
                    } else {
                        soa::text::LOCUS.into()
                    },
                ],
            })
        })
        .collect()
}

/// re848: where an undrawn examine spot stands: on the walkable surface just
/// under its retail height (a door or shelf set in a wall has its frame or
/// top above it: the Celennia Memorial Library's "Door: Back to Town"),
/// else the first within 2 m above, as before; a spot with no floor under
/// it at all (History, inside its shelf) stands on the nearest floor
/// around it, up to 1.5 m away.
fn examine_spot(collision: &CollisionWorld, at: Vec3) -> Option<Vec3> {
    let near = |xz: Vec2, ceiling: f32| {
        collision
            .ground(xz, ceiling)
            .filter(|g| (g.height - at.y).abs() <= 2.)
            .map(|g| Vec3::new(xz.x, g.height, xz.y))
    };
    let xz = Vec2::new(at.x, at.z);
    near(xz, at.y + 0.5)
        .or_else(|| near(xz, at.y + 2.))
        .or_else(|| {
            [0.5f32, 1.0, 1.5].into_iter().find_map(|r| {
                (0..16).find_map(|k| {
                    let a = k as f32 * std::f32::consts::TAU / 16.;
                    near(xz + Vec2::new(a.cos(), a.sin()) * r, at.y + 0.5)
                })
            })
        })
}

/// re839: the gate passages' doors of `zone` (`gate_passages`), undrawn
/// talk targets where their spot stands on this collision.
fn gate_markers(collision: &CollisionWorld, zone: u16) -> Vec<Npc> {
    crate::gate_passages::passages()
        .into_iter()
        .filter(|p| p.zone == zone && p.marker)
        .filter_map(|p| {
            let at = Vec3::new(p.at[0], -p.at[1], p.at[2]);
            let position = examine_spot(collision, at)?;
            Some(Npc {
                id: p.id,
                name: p.name.into(),
                position,
                pages: vec![crate::gate_passages::text::LEADS.into()],
            })
        })
        .collect()
}

/// re839: examining a gate passage's door: with the Pure White Feather (the
/// [S] access) a warp request to the other side (the host carries it out
/// once the dialogue closes, as Onward to Adoulin's). `true` when `actor`
/// is one.
pub(super) fn gate_passage(state: &mut State, actor: u32) -> bool {
    let Some(zone) = state.area.as_ref().map(|a| a.binding().area_ordinal) else {
        return false;
    };
    let Some(p) = crate::gate_passages::passage(zone, actor).filter(|p| p.marker) else {
        return false;
    };
    // re847: the library's doors need no [S] access.
    let open = state.career.campaign().is_some()
        && (!p.feather
            || state
                .key_items
                .has(crate::key_items::KeyItem::PureWhiteFeather));
    let page = if !open {
        crate::gate_passages::text::SEALED.to_string()
    } else if let Some(reason) = state.warp_lifecycle_blocker() {
        reason.to_string()
    } else {
        let scene = state.area.as_ref().map_or(0, |a| a.binding().scene);
        state.warp_request = Some(wn::Request {
            key: wn::Key {
                network: wn::Network::Waypoint,
                index: p.index,
            },
            scene,
            site: actor,
            home: state.player.position,
            fee: 0,
        });
        state.moving = false;
        // re905: a door with its own owned event (Xarcabard [S]'s Zvahl
        // Portcullis, 29) plays it; its kept answer goes through once the
        // event ends, another withdraws the passage.
        if let Some((event, keeps)) = crate::gate_passages::event_of(zone, actor) {
            let serial = state.maw_event.map_or(1, |(_, _, s, _)| s + 1);
            state.maw_event = Some((zone, event, serial, Some([0; 8])));
            super::event_answer_actions::expect(
                state,
                actor,
                crate::event_answer::Keeps::Is(keeps),
                crate::event_answer::Otherwise::GatePassage,
            );
        }
        crate::gate_passages::text::LEADS.to_string()
    };
    if let Some(npc) = state.npcs.iter_mut().find(|n| n.id == actor) {
        npc.pages = vec![page];
    }
    true
}

/// re835: Flavors of Our Lives' Berghent and Dewalt have looks without an
/// owned rig the engine draws (LandSandBoat's standard models 2712 and
/// 111), so they are not placed as residents; they answer as undrawn talk
/// targets at their LandSandBoat spots instead (as the Lion Springs door).
fn undrawn_actors(collision: &CollisionWorld, zone: u16) -> Vec<Npc> {
    [soa::BERGHENT, soa::DEWALT]
        .into_iter()
        .filter(|id| !crate::lsb_npcs::area_npcs(zone).any(|r| r.id == *id))
        .filter_map(|id| {
            let r = crate::lsb_npcs::row(id).filter(|r| r.zone == zone)?;
            let at = r.position;
            let g = collision.ground(Vec2::new(at.x, at.z), at.y + 2.)?;
            ((g.height - at.y).abs() <= 2.).then(|| Npc {
                id,
                name: r.name.into(),
                position: Vec3::new(at.x, g.height, at.z),
                pages: vec![crate::lsb_talk::page(r.name)],
            })
        })
        .collect()
}

fn page(kind: soa::Kind) -> String {
    match kind {
        soa::Kind::Fount => soa::text::FOUNT_FAINT.into(),
        soa::Kind::Locus => soa::text::LOCUS.into(),
        soa::Kind::Wildflower => soa::text::WILDFLOWER.into(),
        soa::Kind::JeunoWaypoint => soa::say(soa::lines::WAYPOINT),
    }
}

/// Whether `id` in `zone` is an actor this module answers for.
pub(super) fn actor(zone: u16, id: u32) -> bool {
    soa::marker(zone, id).is_some()
        || (zone, id) == (soa::LOWER_JEUNO, soa::DARCIA)
        || (zone, id) == (soa::WESTERN_ADOULIN, soa::BRENTON)
        || (zone, id) == (soa::WESTERN_ADOULIN, soa::SYLVIE)
        || (zone, id) == (soa::EASTERN_ADOULIN, soa::OCTAVIEN)
        // re835: missions 1-6 to 2-1-2, Flavors of Our Lives, the fame
        // checker.
        || matches!(
            (zone, id),
            (soa::WESTERN_ADOULIN, soa::LEVIL)
                | (soa::WESTERN_ADOULIN, soa::MASAD)
                | (soa::WESTERN_ADOULIN, soa::BERGHENT)
                | (soa::WESTERN_ADOULIN, soa::DEWALT)
                | (soa::EASTERN_ADOULIN, soa::IYVAH_HALOHM)
                | (soa::EASTERN_ADOULIN, soa::PLOH_TRISHBAHK)
        )
        // re839.
        || LATER_ACTORS.iter().any(|a| (a.0, a.1) == (zone, id))
        // re842: Yeggha Dolashi (a resident of Rala Waterways).
        || (zone, id) == (soa::RALA_WATERWAYS, soa::YEGGHA_DOLASHI)
        // re847: 2-5-1 in The Celennia Memorial Library.
        || (zone, id) == (soa::CELENNIA_MEMORIAL_LIBRARY, soa::YEFAFA)
        || (zone, id) == (soa::CELENNIA_MEMORIAL_LIBRARY, soa::HISTORY)
        // re871: chapter 3's.
        || matches!(
            (zone, id),
            (soa::EASTERN_ADOULIN, soa::chapter_three::ERMINOLD)
                | (soa::EASTERN_ADOULIN, soa::chapter_three::RIGOBERTINE)
                | (soa::EASTERN_ADOULIN, soa::chapter_three::BEHSA_ALEHGO)
        )
        || soa::chapter_three::ACTORS
            .iter()
            .chain(soa::chapter_three_late::ACTORS.iter())
            .chain(soa::chapter_four::ACTORS.iter())
            .any(|a| (a.0, a.1) == (zone, id))
        // 4-1 to 4-1-4's Kipligg (a resident of Western Adoulin).
        || (zone, id) == (soa::WESTERN_ADOULIN, soa::chapter_four::KIPLIGG)
}

/// re835: Eastern Adoulin's trigger area 1 (mission 2-1-2, The Heirloom):
/// entering it plays 1502 (LandSandBoat's `onTriggerAreaEnter`; the
/// engine checks the cube each tick and plays once on the way in).
pub(super) fn area_tick(state: &mut State) {
    let Some(zone) = state.area.as_ref().map(|a| a.binding().area_ordinal) else {
        return;
    };
    // re871: Foret de Hennetiel's trigger area 1 on 3-3-3 (the cylinder
    // round its Ergon Locus).
    if zone == soa::chapter_three::FORET_DE_HENNETIEL
        && state.soa.mission() == soa::chapter_three::THE_DISAPPEARANCE_OF_NYLINE
        && state.career.campaign().is_some()
        && !state.conversation.is_open()
    {
        let (x, z, r) = soa::chapter_three::FORET_AREA;
        let p = state.player.position;
        if Vec2::new(p.x - x, p.z - z).length() <= r {
            let mut record = state.soa;
            let mut events = Vec::new();
            if let Some(step) = record.foret_area(&mut events) {
                state.soa = record;
                play(state, zone, step);
                log(state, events);
            }
        }
        return;
    }
    // re861: Eastern Adoulin's trigger area 1 on 2-7-2 and 3-1-1, Western
    // Adoulin's trigger area 1 on 3-1-0. re871: and Eastern's on 3-1-3.
    // re907: and Eastern's on 3-5-1.
    if matches!(
        state.soa.mission(),
        soa::THE_LEAFKIN_MONARCH
            | soa::THE_MERCILESS_ONE
            | soa::RETURN_OF_THE_EXORCIST
            | soa::chapter_three::THE_PURGATION
            | soa::chapter_three_late::WILDCAT_WITH_A_GOLD_PELT
    ) && state.career.campaign().is_some()
        && !state.conversation.is_open()
    {
        let p = state.player.position;
        let inside = match zone {
            soa::EASTERN_ADOULIN => {
                let (c, half) = soa::HEIRLOOM_AREA;
                (p.x - c[0]).abs() <= half
                    && (p.y - c[1]).abs() <= half
                    && (p.z - c[2]).abs() <= half
            }
            soa::WESTERN_ADOULIN => {
                let (lo, hi) = soa::AIRSHIP_AREA;
                (lo[0]..=hi[0]).contains(&p.x) && (lo[1]..=hi[1]).contains(&p.z)
            }
            _ => false,
        };
        if inside {
            let mut record = state.soa;
            let mut events = Vec::new();
            let today = crate::crystal_war::vanadiel_day(state.clock);
            let step = if zone == soa::WESTERN_ADOULIN {
                record.airship_area(&mut events)
            } else {
                record.castle_gate_area(today, &mut events)
            };
            if let Some(step) = step {
                state.soa = record;
                play(state, zone, step);
                log(state, events);
            }
        }
        return;
    }
    // re907: Eastern Adoulin's trigger area 3 (3-5-3, Looking for Leads).
    if zone == soa::EASTERN_ADOULIN
        && state.soa.mission() == soa::chapter_three_late::LOOKING_FOR_LEADS
        && state.career.campaign().is_some()
        && !state.conversation.is_open()
    {
        let (c, half) = soa::chapter_three_late::LEADS_AREA;
        let p = state.player.position;
        if (p.x - c[0]).abs() <= half && (p.y - c[1]).abs() <= half && (p.z - c[2]).abs() <= half {
            let mut record = state.soa;
            let mut events = Vec::new();
            if let Some(step) = record.leads_area(&mut events) {
                state.soa = record;
                play(state, zone, step);
                log(state, events);
            }
        }
        return;
    }
    // re839: Cirdas Caverns' trigger area 1 (2-2, An Aimless Journey).
    if zone == soa::CIRDAS_CAVERNS
        && state.soa.mission() == soa::AN_AIMLESS_JOURNEY
        && state.career.campaign().is_some()
        && !state.conversation.is_open()
    {
        let (c, half) = soa::CIRDAS_AREA;
        let p = state.player.position;
        if (p.x - c[0]).abs() <= half && (p.y - c[1]).abs() <= half && (p.z - c[2]).abs() <= half {
            let mut record = state.soa;
            let mut events = Vec::new();
            if let Some(step) = record.cirdas_area(&mut events) {
                state.soa = record;
                play(state, zone, step);
                log(state, events);
            }
        }
        return;
    }
    // re842: Eastern Adoulin's trigger area 2 (2-3, The Twin World Trees).
    if zone == soa::EASTERN_ADOULIN
        && state.soa.mission() == soa::THE_TWIN_WORLD_TREES
        && state.career.campaign().is_some()
        && !state.conversation.is_open()
    {
        let (c, half) = soa::TWIN_TREES_AREA;
        let p = state.player.position;
        if (p.x - c[0]).abs() <= half && (p.y - c[1]).abs() <= half && (p.z - c[2]).abs() <= half {
            let mut record = state.soa;
            let mut events = Vec::new();
            let today = crate::crystal_war::vanadiel_day(state.clock);
            if let Some(step) = record.twin_trees_area(today, &mut events) {
                state.soa = record;
                play(state, zone, step);
                log(state, events);
            }
        }
        return;
    }
    if zone != soa::EASTERN_ADOULIN
        || state.soa.mission() != soa::THE_HEIRLOOM
        || state.career.campaign().is_none()
        || state.conversation.is_open()
    {
        return;
    }
    let (c, half) = soa::HEIRLOOM_AREA;
    let p = state.player.position;
    if (p.x - c[0]).abs() > half || (p.y - c[1]).abs() > half || (p.z - c[2]).abs() > half {
        return;
    }
    let mut record = state.soa;
    let mut events = Vec::new();
    if let Some(step) = record.heirloom_area(&mut events) {
        state.soa = record;
        play(state, zone, step);
        log(state, events);
    }
}

/// re842: a quest's experience points to the main job (as a victory's,
/// through the Settings experience rate; nothing without a job). A won
/// Promathia battlefield's comes the same way (`cop_actions`).
pub(super) fn award_exp(state: &mut State, amount: u32, line: &'static str) {
    let Ok(rules) = crate::job_content::rules_for(state.career) else {
        return;
    };
    if state.career.main().is_none() {
        return;
    }
    let amount = state.session_rules.experience(amount);
    if state.career.award(amount, rules).is_ok() {
        state.battle.push(
            state.clock.ticks(),
            crate::battle::Kind::LimitBreakEvent(line),
        );
    }
}
const EXP_LINE: &str = "Flavors of Our Lives: you gain experience points.";

/// re907: Masad's dice game answered: settle 3-4-0/3-4-1; a won match
/// plays 153 next (LandSandBoat's `startEvent(153)` from 134's finish).
pub(super) fn settle_boom_or_bust(state: &mut State, played: bool, option: i32) {
    let mut record = state.soa;
    let mut events = Vec::new();
    let settled = record.settle_boom_or_bust(played, option, &mut events);
    state.soa = record;
    if settled.won {
        play(
            state,
            soa::WESTERN_ADOULIN,
            soa::Step {
                event: soa::chapter_three_late::TEODOR_WON,
                ..soa::Step::default()
            },
        );
    }
    log(state, events);
}

fn play(state: &mut State, zone: u16, step: soa::Step) {
    let serial = state.maw_event.map_or(1, |(_, _, s, _)| s + 1);
    state.maw_event = Some((zone, step.event, serial, Some(step.params)));
}

fn log(state: &mut State, events: Vec<soa::Event>) {
    for e in events {
        state
            .battle
            .push(state.clock.ticks(), crate::battle::Kind::Adoulin(e));
    }
}

/// Children of the Rune's reward: the Sowilo Claymore, then the job and its
/// gesture. `false` when the bag has no room (the reward waits).
fn rune_reward(state: &mut State, events: &mut Vec<soa::Event>) -> bool {
    let item = crate::inventory::Item::SowiloClaymore;
    let mut bag = state.inventory;
    if !bag.add(item, 1) {
        events.push(soa::Event::NoRoom(item));
        return false;
    }
    let mut career = state.career;
    career.unlock_expansion_job(crate::jobs::Job::RuneFencer);
    state.inventory = bag;
    state.career = career;
    state.soa.rune_rewarded(events);
    events.push(soa::Event::JobUnlocked(crate::jobs::Job::RuneFencer));
    true
}

/// re817: Dances with Luopans' reward: the Plate of Indi-Poison and the
/// Matre Bell, then the job and its gesture. `false` when the bag has no
/// room (the reward waits for the next talk).
fn luopans_reward(state: &mut State, events: &mut Vec<soa::Event>) -> bool {
    use crate::inventory::Item;
    let mut bag = state.inventory;
    for item in [Item::IndiPoison, Item::MatreBell] {
        if !bag.add(item, 1) {
            events.push(soa::Event::NoRoom(item));
            return false;
        }
    }
    let mut career = state.career;
    career.unlock_expansion_job(crate::jobs::Job::Geomancer);
    state.inventory = bag;
    state.career = career;
    state.soa.luopans_rewarded(events);
    events.push(soa::Event::JobUnlocked(crate::jobs::Job::Geomancer));
    true
}

/// re817: the Ergon Locus areas of Dances with Luopans: entering one with
/// the Luopan, the uncanny sensation; resting there, the arcane energies,
/// then (after LandSandBoat's random half minute to eight minutes of rest)
/// the mystical warmth. Session state: `State::locus`.
pub(super) fn locus_tick(state: &mut State) {
    let Some(zone) = state.area.as_ref().map(|a| a.binding().area_ordinal) else {
        return;
    };
    if !matches!(zone, soa::CEIZAK_BATTLEGROUNDS | soa::YAHSE_HUNTING_GROUNDS)
        || !state.soa.locus_wanted()
    {
        state.locus = None;
        return;
    }
    let p = state.player.position;
    let inside = soa::LOCUS_AREAS
        .iter()
        .any(|(z, x, zz, r)| *z == zone && Vec2::new(p.x - x, p.z - zz).length() <= *r);
    let now = state.clock.ticks();
    let resting = state.health.resting.is_some();
    let say = |state: &mut State, line: &'static str| {
        state
            .battle
            .push(now, crate::battle::Kind::LimitBreakEvent(line));
    };
    match (state.locus, inside) {
        (_, false) => state.locus = None,
        (None, true) => {
            say(state, soa::text::UNCANNY_SENSATION);
            state.locus = Some(None);
        }
        (Some(None), true) if resting => {
            say(state, soa::text::ENERGIES_COURSE);
            let (lo, hi) = soa::LOCUS_REST;
            let span = u64::from(hi - lo + 1);
            let wait = u64::from(lo) + (now.wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 33) % span;
            state.locus = Some(Some(now + wait * 60));
        }
        (Some(Some(_)), true) if !resting => state.locus = Some(None),
        (Some(Some(until)), true) if now >= until => {
            let mut record = state.soa;
            if record.warm() {
                state.soa = record;
                say(state, soa::text::MYSTICAL_WARMTH);
            }
            state.locus = None;
        }
        _ => {}
    }
}

/// Speaking to (or examining) `actor`: `true` when this module answered (a
/// resident's own talk then stays silent).
pub(super) fn talk(state: &mut State, actor: u32) -> bool {
    let Some(zone) = state.area.as_ref().map(|a| a.binding().area_ordinal) else {
        return false;
    };
    if !self::actor(zone, actor) || state.career.campaign().is_none() {
        return false;
    }
    let level = state.warp_level();
    let mut record = state.soa;
    let mut events = Vec::new();
    let mut page: Option<String> = None;
    let step = if let Some(m) = soa::marker(zone, actor) {
        match m.kind {
            soa::Kind::Fount => {
                page = Some(record.fount().into());
                None
            }
            soa::Kind::Locus => {
                let nation = wn::Nation::of(state.career.campaign());
                page = Some(if record.locus(zone, nation, &mut events) {
                    soa::Event::KeyItem(soa::Key::FistfulOfHomelandSoil).line()
                } else {
                    soa::text::LOCUS.into()
                });
                None
            }
            soa::Kind::Wildflower => {
                page = Some(if record.wildflower(&mut events) {
                    soa::Event::KeyItem(soa::Key::YahseWildflowerPetal).line()
                } else {
                    soa::text::WILDFLOWER.into()
                });
                None
            }
            soa::Kind::JeunoWaypoint => {
                if let Some(reason) = state
                    .warp_lifecycle_blocker()
                    .filter(|_| record.mission() == soa::ONWARD_TO_ADOULIN)
                {
                    page = Some(reason.into());
                    None
                } else {
                    page = Some(soa::say(soa::lines::WAYPOINT));
                    record.jeuno_waypoint()
                }
            }
        }
    } else {
        match actor {
            soa::DARCIA => record.darcia(&mut events),
            soa::BRENTON => record.brenton(&mut events),
            soa::SYLVIE => record.sylvie(
                level,
                state.inventory.count(crate::inventory::Item::PetrifiedLog) > 0,
                &mut events,
            ),
            // re835.
            // re842: and the later missions' Levil (on the day's `Timer`).
            soa::LEVIL => {
                record.levil_on(crate::crystal_war::vanadiel_day(state.clock), &mut events)
            }
            soa::MASAD => record.masad(crate::crystal_war::vanadiel_day(state.clock), &mut events),
            soa::BERGHENT => record.berghent(&mut events),
            soa::DEWALT => record.dewalt(),
            soa::IYVAH_HALOHM => Some(record.iyvah_halohm()),
            soa::PLOH_TRISHBAHK => {
                record.ploh_trishbahk(state.clock.calendar().game_minute / 60, &mut events)
            }
            // re839.
            soa::CHALVAVA => record.chalvava(&mut events),
            // re855: 2-5-2 and 2-7; re861: 2-7-1 (its page without the
            // crank).
            soa::SLUICE_GATE => {
                page = record.sluice_page().map(Into::into);
                if page.is_some() {
                    None
                } else {
                    record.sluice_gate(&mut events)
                }
            }
            // re861: 2-7-1's crank and the sluice battle's entry.
            soa::STORAGE_CONTAINER => {
                page = record.storage_container(&mut events).map(Into::into);
                None
            }
            soa::ANTIQUATED_SLUICE_GATE => record.antiquated_gate(&mut events),
            soa::PELLUCID_AFFLUSION => {
                record.pellucid(crate::crystal_war::vanadiel_day(state.clock), &mut events)
            }
            // re847: 2-5-1.
            soa::YEFAFA => record.yefafa(),
            soa::HISTORY => record.history(),
            // re842: 2-4-1.
            soa::YEGGHA_DOLASHI => {
                record.yeggha(crate::crystal_war::vanadiel_day(state.clock), &mut events)
            }
            soa::YORCIA_LOCUS_QM => {
                page = Some(record.yorcia_locus().unwrap_or(soa::text::LOCUS).into());
                None
            }
            soa::HARVESTING_POINT => {
                page = Some(
                    record
                        .harvest()
                        .unwrap_or("Plants and herbs grow here in abundance.")
                        .into(),
                );
                None
            }
            // re871: 3-1-2 to 3-3-4.
            soa::chapter_three::ERMINOLD => record.erminold(&mut events),
            soa::chapter_three::RIGOBERTINE => record.rigobertine(&mut events),
            soa::chapter_three::BEHSA_ALEHGO => record.behsa_alehgo(),
            soa::chapter_three::FONTIS_XANIRA | soa::chapter_three::SUNRISE_BEACON => {
                page = record
                    .frontier_relic(actor == soa::chapter_three::FONTIS_XANIRA, &mut events)
                    .map(Into::into);
                None
            }
            soa::chapter_three::BOARDING_HOUSE => {
                record.boarding_house(crate::crystal_war::vanadiel_day(state.clock), &mut events)
            }
            soa::chapter_three::ELMRIC => record.elmric(&mut events),
            // re907: 3-5-0.
            soa::chapter_three_late::SIGNS_OF_A_STRUGGLE => record.signs_of_a_struggle(&mut events),
            // re911: 3-6-1 and 3-6-2 in Kamihr Drifts; 3-6-4's 33 (its
            // answer read back).
            soa::chapter_three_late::CRAWLING_CAVE => record.crawling_cave().or_else(|| {
                record
                    .crawling_cave_four(crate::crystal_war::vanadiel_day(state.clock), &mut events)
            }),
            soa::chapter_three_late::HOLLOWED_PATHWAY => record.hollowed_pathway(),
            // 4-1 to 4-2-4.
            soa::chapter_four::KIPLIGG => record.kipligg(&mut events),
            soa::chapter_four::PORT_STORAGE => {
                let (item, _) = soa::chapter_four::HAIR_SET;
                match record.port_storage(state.inventory.count(item), &mut events) {
                    Ok(step) => step,
                    Err(text) => {
                        page = Some(text.into());
                        None
                    }
                }
            }
            soa::chapter_four::ALPINE_TRAIL => record.alpine_trail(),
            soa::chapter_four::DARKENED_CREVICE => record.darkened_crevice(&mut events),
            _ => Some(record.octavien(level, &mut events)),
        }
    };
    if step.is_none() && page.is_none() {
        return false;
    }
    state.soa = record;
    if let Some(step) = step {
        // re861: a step without an event (2-7-1's Antiquated Sluice Gate);
        // Yeggha Dolashi's scene is event number 0.
        if step.event != 0 || actor == soa::YEGGHA_DOLASHI {
            play(state, zone, step);
        } else if let Some(npc) = state.npcs.iter_mut().find(|n| n.id == actor) {
            // 3-6-3's Hollowed Pathway, 4-3's crevice or 2-7-1's gate.
            npc.pages = vec![match actor {
                soa::chapter_three_late::HOLLOWED_PATHWAY => {
                    soa::chapter_three_late::STONEWALL_PASSAGE
                }
                soa::chapter_four::DARKENED_CREVICE => soa::chapter_four::GATES_PASSAGE,
                _ => soa::text::SLUICE_OPENS,
            }
            .into()];
        }
        // re835: an offer whose answer is read back (re828); its lines
        // wait for the answer.
        if let Some(otherwise) = step.otherwise {
            super::event_answer_actions::expect(
                state,
                actor,
                crate::event_answer::Keeps::Is(step.keeps.unwrap_or(soa::ACCEPTS)),
                crate::event_answer::Otherwise::Adoulin {
                    record: Box::new(otherwise),
                    lines: std::mem::take(&mut events),
                },
            );
        }
        // re907: Masad's dice game: the answer settles 3-4-0/3-4-1.
        if step.boom_or_bust {
            super::event_answer_actions::expect(
                state,
                actor,
                crate::event_answer::Keeps::Is(soa::chapter_three_late::WON),
                crate::event_answer::Otherwise::BoomOrBust,
            );
        }
        // re871: 2-7-1's instance menu: the kept answer (8, entered)
        // carries the character into Rala Waterways [U] once the event
        // ends; another restores the crank and withdraws the passage.
        if let Some(before) = step.sluice_entry {
            let scene = state.area.as_ref().map_or(0, |a| a.binding().scene);
            state.warp_request = Some(wn::Request {
                key: wn::Key {
                    network: wn::Network::Waypoint,
                    index: crate::gate_passages::SLUICE_ENTRY_INDEX,
                },
                scene,
                site: actor,
                home: state.player.position,
                fee: 0,
            });
            state.moving = false;
            super::event_answer_actions::expect(
                state,
                actor,
                crate::event_answer::Keeps::Is(soa::SLUICE_ENTERED),
                crate::event_answer::Otherwise::SluiceEntry {
                    record: Box::new(before),
                    lines: std::mem::take(&mut events),
                },
            );
        }
        if step.rune_reward {
            rune_reward(state, &mut events);
        }
        // 4-1-2's trade.
        if let Some((item, n)) = step.take {
            state.inventory.remove(item, n);
        }
        // re817: Dances with Luopans' Petrified Log and reward.
        if step.take_log {
            state
                .inventory
                .remove(crate::inventory::Item::PetrifiedLog, 1);
        }
        if step.luopans_reward {
            luopans_reward(state, &mut events);
        }
        // re842: a quest's experience points (Flavors of Our Lives).
        if step.exp > 0 {
            award_exp(state, step.exp, step.exp_line.unwrap_or(EXP_LINE));
        }
        // re861: 2-7-1's sluice battle opens (its foes are called up after
        // the talk, `Authority::summon_quest_spawns`).
        if step.sluice_battle {
            super::instance_actions::open(state, crate::instance_battles::Kind::Sluices);
        }
        // re911: LandSandBoat's `setPos` after the event (3-6-1's Crawling
        // Cave; 3-6-2's Hollowed Pathway and 4-2's Alpine Trail on their
        // kept answer, another restores the record and withdraws the
        // passage).
        if let Some(to) = step.scene {
            let to = crate::level99_areas::scene_point(to);
            super::quest_log_actions::carry(state, actor, to);
        }
        if let Some(index) = step.carry {
            carry(state, index, actor);
            if let Some(before) = step.carry_unless {
                super::event_answer_actions::expect(
                    state,
                    actor,
                    crate::event_answer::Keeps::Is(step.keeps.unwrap_or(soa::ACCEPTS)),
                    crate::event_answer::Otherwise::SluiceEntry {
                        record: Box::new(before),
                        lines: std::mem::take(&mut events),
                    },
                );
            }
        }
        if step.onward {
            let scene = state.area.as_ref().map_or(0, |a| a.binding().scene);
            state.warp_request = Some(wn::Request {
                key: wn::Key {
                    network: wn::Network::Waypoint,
                    index: wn::ONWARD,
                },
                scene,
                site: actor,
                home: state.player.position,
                fee: 0,
            });
            state.moving = false;
        }
    }
    log(state, events);
    if let Some(page) = page {
        if let Some(npc) = state.npcs.iter_mut().find(|n| n.id == actor) {
            npc.pages = vec![page];
        }
    }
    true
}

/// Examining a Waypoint of Adoulin or its frontier attunes it and sets its
/// page; its menu ([`State::soa_menu`]) then offers the warps. `true` when
/// `actor` is one.
pub(super) fn examine_waypoint(state: &mut State, actor: u32) -> bool {
    let Some(zone) = state.area.as_ref().map(|a| a.binding().area_ordinal) else {
        return false;
    };
    let Some(site) = wn::site_for(zone, actor) else {
        return false;
    };
    let wn::Role::Waypoint(unlock) = site.role else {
        return false;
    };
    if state.career.campaign().is_none() {
        return true;
    }
    let mut events = Vec::new();
    let new = state.soa.attune(unlock, &mut events);
    let line = if new {
        events[0].line()
    } else {
        soa::say(soa::lines::WAYPOINT)
    };
    log(state, events);
    if let Some(npc) = state.npcs.iter_mut().find(|n| n.id == actor) {
        npc.pages = vec![line];
    }
    true
}

impl State {
    /// re816: the menu of an attuned Waypoint whose dialogue is open.
    pub fn soa_menu(&self, site: &wn::Site) -> Option<wn::Menu> {
        let wn::Role::Waypoint(unlock) = site.role else {
            return None;
        };
        if !self.soa.attuned(unlock) {
            return None;
        }
        let from = soa::waypoint(unlock)?;
        let mut entries = Vec::new();
        for to in soa::waypoints() {
            if to.unlock == unlock || !self.soa.attuned(to.unlock) {
                continue;
            }
            let Some(cost) = from.cost_to(to) else {
                continue;
            };
            let key = wn::Key {
                network: wn::Network::Waypoint,
                index: to.unlock,
            };
            let label = wn::destination(key).map_or(to.label.into(), |d| d.label.clone());
            entries.push(wn::Entry {
                choice: wn::Choice::Go(key),
                label: format!(
                    "{label} | {cost} kinetic unit{}",
                    if cost == 1 { "" } else { "s" }
                ),
                fee: 0,
                blocker: self.soa_blocker(site, wn::Choice::Go(key)),
            });
        }
        // re839: the Enigmatic Devices from a city Waypoint, from Seekers
        // of Adoulin mission 2-2 on.
        if from.city() && devices_open(self.soa) {
            for slot in [
                crate::gate_passages::CIRDAS_SLOT,
                crate::gate_passages::YORCIA_SLOT,
            ] {
                let key = wn::Key {
                    network: wn::Network::Waypoint,
                    index: slot,
                };
                entries.push(wn::Entry {
                    choice: wn::Choice::Go(key),
                    label: format!(
                        "{} | {} kinetic units",
                        wn::destination(key).map_or("Enigmatic Device".into(), |d| d.label.clone()),
                        crate::gate_passages::DEVICE_UNITS
                    ),
                    fee: 0,
                    blocker: self.soa_blocker(site, wn::Choice::Go(key)),
                });
            }
        }
        // re817: the crystal trade, while crystals are carried.
        let units = super::field_drop_actions::carried_units(self);
        if units > 0 {
            entries.insert(
                0,
                wn::Entry {
                    choice: wn::Choice::Kinetic,
                    label: soa::text::KINETIC_ROW.replace("{n}", &units.to_string()),
                    fee: 0,
                    blocker: self.soa_blocker(site, wn::Choice::Kinetic),
                },
            );
        }
        Some(wn::Menu {
            site: site.id,
            title: format!(
                "{} | Waypoint ({})",
                wn::area_name(site.at.zone).unwrap_or("Adoulin"),
                from.label
            ),
            lines: [
                soa::say(soa::lines::WAYPOINT),
                soa::say(soa::lines::KINETIC_TRADE),
                soa::text::STOCK.replace("{n}", &self.soa.kinetic().to_string()),
            ]
            .into_iter()
            // A line the install does not give is left out.
            .filter(|l| !l.is_empty())
            .collect(),
            entries,
        })
    }
    /// re816: why a Waypoint row cannot be taken now.
    pub fn soa_blocker(&self, site: &wn::Site, choice: wn::Choice) -> Option<String> {
        if let Some(reason) = self.warp_lifecycle_blocker() {
            return Some(reason.into());
        }
        // re817: the crystal trade at an attuned Waypoint.
        if let (wn::Role::Waypoint(unlock), wn::Choice::Kinetic) = (site.role, choice) {
            if !self.soa.attuned(unlock) {
                return Some("Not yet attuned".into());
            }
            if self.soa.kinetic() >= soa::KINETIC_CAP {
                return Some(soa::text::KINETIC_LIMIT.into());
            }
            if super::field_drop_actions::carried_units(self) == 0 {
                return Some(soa::text::NO_CRYSTALS.into());
            }
            return None;
        }
        let (wn::Role::Waypoint(unlock), wn::Choice::Go(key)) = (site.role, choice) else {
            return Some("This site does not offer that".into());
        };
        if key.network != wn::Network::Waypoint || !self.soa.attuned(unlock) {
            return Some("This site does not offer that warp".into());
        }
        // re839: an Enigmatic Device (one-way, from a city Waypoint).
        if is_device(key.index) {
            let city = soa::waypoint(unlock).is_some_and(|w| w.city());
            if !city || !devices_open(self.soa) {
                return Some("This site does not offer that warp".into());
            }
            let zone = wn::destination(key).map_or(0, |d| d.arrival.zone);
            if !wn::carried(zone) {
                return Some("This build does not carry that area".into());
            }
            return (self.soa.kinetic() < crate::gate_passages::DEVICE_UNITS)
                .then(|| soa::text::INSUFFICIENT_UNITS.into());
        }
        let (Some(from), Some(to)) = (soa::waypoint(unlock), soa::waypoint(key.index)) else {
            return Some("This site does not offer that warp".into());
        };
        if to.unlock == unlock {
            return Some("You are already here".into());
        }
        if !self.soa.attuned(to.unlock) {
            return Some("Not yet attuned".into());
        }
        let Some(cost) = from.cost_to(to) else {
            return Some("The frontier is reached from a city Waypoint".into());
        };
        if !wn::carried(to.zone) {
            return Some("This build does not carry that area".into());
        }
        if let Some(reason) = self.warp_gate(to.zone) {
            return Some(reason.into());
        }
        (self.soa.kinetic() < cost).then(|| soa::text::INSUFFICIENT_UNITS.into())
    }
}

/// Take a Waypoint row (its blocker already asked). `Ok(false)` when it
/// cannot be taken now.
pub(super) fn choose(
    state: &mut State,
    site: &wn::Site,
    choice: wn::Choice,
) -> Result<bool, String> {
    if state.soa_blocker(site, choice).is_some() {
        return Ok(false);
    }
    // re817: trade the crystals carried for kinetic units.
    if choice == wn::Choice::Kinetic {
        let Some(page) = super::field_drop_actions::trade_crystals(state) else {
            return Ok(false);
        };
        if let Some(npc) = state.npcs.iter_mut().find(|n| n.id == site.id) {
            npc.pages = vec![page.clone()];
        }
        log(state, vec![soa::Event::Charged(state.soa.kinetic())]);
        return Ok(true);
    }
    let wn::Choice::Go(key) = choice else {
        return Ok(false);
    };
    let scene = state
        .area
        .as_ref()
        .ok_or("Warp source missing")?
        .binding()
        .scene;
    let home = state
        .npcs
        .iter()
        .find(|n| n.id == site.id)
        .ok_or("Missing warp site actor")?
        .position;
    state.warp_request = Some(wn::Request {
        key,
        scene,
        site: site.id,
        home,
        fee: 0,
    });
    state.moving = false;
    state.conversation.close();
    Ok(true)
}

/// The kinetic units a committed Waypoint warp spends (Onward to Adoulin's
/// passage: none).
pub(super) fn passage_units(state: &State, request: wn::Request) -> Option<u16> {
    if request.key.index == wn::ONWARD {
        return Some(0);
    }
    // re839: a gate passage's door costs nothing; an Enigmatic Device 150.
    if crate::gate_passages::by_index(request.key.index).is_some() {
        return Some(0);
    }
    // A chocobo stable's exit costs nothing (the rental paid).
    if crate::chocobo::is_exit(request.key.index) {
        return Some(0);
    }
    if is_device(request.key.index) {
        return Some(crate::gate_passages::DEVICE_UNITS);
    }
    let zone = state.area.as_ref()?.binding().area_ordinal;
    let wn::Role::Waypoint(from) = wn::site_for(zone, request.site)?.role else {
        return None;
    };
    soa::waypoint(from)?.cost_to(soa::waypoint(request.key.index)?)
}

impl Authority {
    /// re816: arriving in this area from area `from`: Onward to Adoulin's
    /// arrival in Ceizak Battlegrounds (3) and Heartwings and the
    /// Kindhearted's in Western Adoulin (2). `true` when one played.
    /// re846: the arrival, then the titles its completions earned
    /// (`authority::award_titles`).
    pub fn soa_arrival(&mut self, from: Option<u16>) -> bool {
        let before = crate::titles::implied(&super::titles_done(&self.state));
        let played = self.soa_arrival_step(from);
        super::award_titles(self.state.as_mut(), &before);
        played
    }
    fn soa_arrival_step(&mut self, from: Option<u16>) -> bool {
        let state = self.state.as_mut();
        let Some(zone) = state.area.as_ref().map(|a| a.binding().area_ordinal) else {
            return false;
        };
        if state.career.campaign().is_none() {
            return false;
        }
        let mut record = state.soa;
        let mut events = Vec::new();
        // re871: and chapter 3's zone-ins (from the area left, on today's
        // `Timer`).
        let today = crate::crystal_war::vanadiel_day(state.clock);
        let Some(step) = record.arrive_from(zone, from, today, &mut events) else {
            return false;
        };
        state.soa = record;
        // re911: an arrival that completes without an event (3-6-2 back in
        // Kamihr Drifts) plays nothing.
        if step.event != 0 {
            play(state, zone, step);
        }
        // re911: Ceizak Battlegrounds' 27 and Cirdas Caverns' 29 carry the
        // character back into Kamihr Drifts once they end.
        if let Some(index) = step.carry {
            carry(state, index, 0);
        }
        // re871: an arrival whose answer is read back (The Princess's
        // Dilemma); its lines wait for the answer.
        if let Some(otherwise) = step.otherwise {
            super::event_answer_actions::expect(
                state,
                0,
                crate::event_answer::Keeps::Is(step.keeps.unwrap_or(soa::ACCEPTS)),
                crate::event_answer::Otherwise::Adoulin {
                    record: Box::new(otherwise),
                    lines: std::mem::take(&mut events),
                },
            );
        }
        log(state, events);
        true
    }
}

/// 4-3's foe in Cirdas Caverns [U] defeated: back to Woh Gates.
pub(super) fn gates_defeated(state: &mut State, id: u32) {
    use soa::chapter_four as four;
    let mut record = state.soa;
    if id == four::ADUMBRATION && record.gates_battle_won() {
        state.soa = record;
        let to = crate::level99_areas::scene_point(four::GATES_OUT);
        super::quest_log_actions::carry(state, 0, to);
    }
}

/// re911: a mission step's passage (`gate_passages`, LandSandBoat's
/// `setPos`): the warp request the host carries out once the event ends,
/// unless one is already pending or the warp lifecycle refuses it.
fn carry(state: &mut State, index: u8, site: u32) {
    if state.warp_request.is_some() || state.warp_lifecycle_blocker().is_some() {
        return;
    }
    let Some(p) = crate::gate_passages::by_index(index) else {
        return;
    };
    let scene = state.area.as_ref().map_or(0, |a| a.binding().scene);
    state.warp_request = Some(wn::Request {
        key: wn::Key {
            network: wn::Network::Waypoint,
            index: p.index,
        },
        scene,
        site,
        home: state.player.position,
        fee: 0,
    });
    state.moving = false;
}

/// re839: whether `index` names an Enigmatic Device destination.
fn is_device(index: u8) -> bool {
    matches!(
        index,
        crate::gate_passages::CIRDAS_SLOT | crate::gate_passages::YORCIA_SLOT
    )
}

/// re839: the Enigmatic Devices open from Seekers of Adoulin mission 2-2
/// (An Aimless Journey) on (ENGINE-AUTHORED availability; LandSandBoat's
/// one-way rows at 150 kinetic units).
fn devices_open(r: soa::Record) -> bool {
    let order = |m| soa::MISSIONS.iter().position(|x| *x == m);
    order(r.mission()) >= order(soa::AN_AIMLESS_JOURNEY)
}
