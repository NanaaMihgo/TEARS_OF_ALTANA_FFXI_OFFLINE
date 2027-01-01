//! Treasure chests and coffers in play (`crate::treasure`): examining one
//! while holding its key (or, as a Thief, a pick) opens it.
use super::State;
use crate::battle::Kind;
use crate::treasure::{self as tr, Outcome, Pick, Reward};

/// The containers of `zone` where one of their places has floor on this
/// collision, drawn with the chest's or coffer's own look
/// (`crate::lsb_npcs::site_model`).
pub(super) fn markers(collision: &crate::collision::CollisionWorld, zone: u16) -> Vec<super::Npc> {
    tr::zone(zone)
        .filter_map(|c| {
            c.stand(collision).map(|position| super::Npc {
                id: c.id,
                name: c.kind.name().into(),
                position,
                pages: vec![c.locked_page()],
            })
        })
        .collect()
}

fn page(state: &mut State, actor: u32, line: String) {
    if let Some(npc) = state.npcs.iter_mut().find(|n| n.id == actor) {
        npc.pages = vec![line];
    }
}

/// Whether the container is away: opened, and not yet back at a new place.
pub(super) fn hidden(state: &State, id: u32) -> bool {
    let now = state.clock.ticks();
    state.treasure_empty.iter().any(|(i, until)| {
        *i == id && now < *until && *until - now <= tr::EMPTY_TICKS - tr::FADE_TICKS
    })
}

/// A draw for `id` at this tick.
fn draw(state: &State, id: u32) -> u64 {
    tr::mix(state.clock.ticks().wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ u64::from(id).rotate_left(17))
}

/// Each authority tick: a container whose time away is over stands closed
/// at one of its places again.
pub(super) fn tick(state: &mut State) {
    let now = state.clock.ticks();
    if state.treasure_empty.iter().all(|(_, until)| now < *until) {
        return;
    }
    let back: Vec<u32> = state
        .treasure_empty
        .iter()
        .filter(|(_, until)| *until <= now)
        .map(|(id, _)| *id)
        .collect();
    state.treasure_empty.retain(|(_, until)| now < *until);
    let Some(zone) = state.area.as_ref().map(|a| a.binding().area_ordinal) else {
        return;
    };
    for id in back {
        let Some(c) = tr::container(zone, id) else {
            continue;
        };
        let places: Vec<_> = c.stands(&state.collision).collect();
        if places.is_empty() {
            continue;
        }
        let at = places[(draw(state, id) % places.len() as u64) as usize];
        if let Some(npc) = state.npcs.iter_mut().find(|n| n.id == id) {
            npc.position = at;
            npc.pages = vec![c.locked_page()];
        }
    }
}

fn say(state: &mut State, line: &'static str) {
    let now = state.clock.ticks();
    state.battle.push(now, Kind::LimitBreakEvent(line));
}

/// Examine `actor`: `true` when it is a container of this area (opened or
/// not), so no other talk answers for it.
pub(super) fn open(state: &mut State, actor: u32) -> bool {
    let Some(zone) = state.area.as_ref().map(|a| a.binding().area_ordinal) else {
        return false;
    };
    let Some(c) = tr::container(zone, actor) else {
        return false;
    };
    tick(state);
    let now = state.clock.ticks();
    if state.treasure_empty.iter().any(|(id, _)| *id == actor) {
        page(state, actor, c.empty_page());
        return true;
    }
    let thief = state.career.main() == Some(crate::jobs::Job::Thief);
    let pick = if state.fish_held(c.key) > 0 {
        Some((Pick::Key, c.key))
    } else {
        Pick::THIEF
            .into_iter()
            .filter(|_| thief)
            .filter_map(|p| Some((p, p.item()?)))
            .find(|(_, item)| state.fish_held(*item) > 0)
    };
    let Some((pick, used)) = pick else {
        page(state, actor, c.locked_page());
        return true;
    };
    let word = c.kind.name().to_lowercase();
    if state.real_magic.revival_weakness() > 0 {
        page(
            state,
            actor,
            format!("You are too weak to open the {word}."),
        );
        return true;
    }
    state.treasure_illusion.retain(|(_, until)| *until > now);
    if state.treasure_illusion.iter().any(|(id, _)| *id == actor) {
        state.treasure_empty.push((actor, now + tr::EMPTY_TICKS));
        page(
            state,
            actor,
            format!("The {word} was only an illusion. Another will stand somewhere else later."),
        );
        return true;
    }
    let seed = draw(state, actor);
    let level = super::aggro_actions::player_level(state).unwrap_or(1);
    let roll = (tr::mix(seed ^ 0x10c4) % 100) as u32;
    match pick.outcome(c.kind, c.level, level, roll) {
        Outcome::Opens => {}
        Outcome::Fails => {
            state.fish_take(used, 1);
            page(state, actor, format!("You fail to open the {word}."));
            return true;
        }
        Outcome::Trapped => {
            state.fish_take(used, 1);
            state.real_magic.additional.weakness = tr::TRAP_TICKS;
            let caps = state.resource_caps();
            state.health.hp = state.health.hp.min(caps.hp);
            state.magic.mana = state.magic.mana.min(caps.mp);
            state.treasure_empty.push((actor, now + tr::EMPTY_TICKS));
            say(state, "It was trapped! You are weakened.");
            page(state, actor, format!("The {word} was trapped!"));
            return true;
        }
        Outcome::Mimic => {
            state.fish_take(used, 1);
            let at = state
                .npcs
                .iter()
                .find(|n| n.id == actor)
                .map_or(state.player.position, |n| n.position);
            if let Some(m) = tr::mimic(zone).filter(|m| !state.field_pops.up(*m)) {
                state.field_pops.call(m, 0, at);
            }
            // The mimic is the coffer: it is gone at once.
            state
                .treasure_empty
                .push((actor, now + tr::EMPTY_TICKS - tr::FADE_TICKS));
            say(state, "It was a mimic!");
            page(state, actor, format!("The {word} was a mimic!"));
            return true;
        }
    }
    let reward = c.reward(c.map.is_some_and(|m| state.quest_log.has_key(m)), seed);
    // The reward must fit before the key is used.
    if let Reward::Item(item) = reward {
        if !state.fish_give(item, 1) {
            say(state, "Make room in your bag before opening the chest.");
            page(state, actor, c.locked_page());
            return true;
        }
    }
    state.fish_take(used, 1);
    match reward {
        Reward::Map(map) => {
            state.quest_log.buy_key(map);
            say(
                state,
                "You find a map in it (Key Items in the main menu lists it).",
            );
        }
        Reward::Gil(amount) => {
            let received = state.wallet.credit(amount);
            state.battle.push(now, Kind::EnemyGil { amount, received });
        }
        Reward::Item(item) => state.battle.push(now, Kind::TreasureFound(item)),
    }
    // A map or a quest's reward leaves no illusion behind.
    if !matches!(reward, Reward::Map(_)) {
        state
            .treasure_illusion
            .push((actor, now + tr::illusion_ticks(tr::mix(seed ^ 0x111))));
    }
    state.treasure_empty.push((actor, now + tr::EMPTY_TICKS));
    page(
        state,
        actor,
        format!("The lock turns and the {word} opens."),
    );
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::authority::Authority;
    use crate::collision::CollisionWorld;
    use crate::inventory::Item;
    use glam::{Vec2, Vec3};

    /// An Authority in `zone` on a flat floor at the container's first
    /// place, so its marker stands.
    fn host(zone: u16) -> Authority {
        let scene = crate::landscapes::VERIFIED
            .iter()
            .find(|l| l.area == zone)
            .unwrap()
            .scene;
        let c = tr::zone(zone).next().unwrap();
        let y = -c.spots[0][1];
        let area = std::sync::Arc::new(
            crate::area::Definition::new_with_spawn(
                crate::area::Binding {
                    scene,
                    area_ordinal: zone,
                    entity_slot: 6964,
                    entity_source: 91,
                    area_source: 92,
                },
                Vec::new(),
                Vec3::new(0., y, 1.5),
            )
            .unwrap(),
        );
        let (x0, x1) = (-600., 600.);
        Authority::new_area(
            CollisionWorld::new([
                [[x0, y, x0], [x1, y, x1], [x1, y, x0]],
                [[x0, y, x0], [x0, y, x1], [x1, y, x1]],
            ]),
            Vec2::new(0., 1.5),
            scene,
            area,
        )
        .unwrap()
    }

    #[test]
    fn a_chest_opens_with_its_key_only_and_stays_empty_for_a_while() {
        let mut h = host(141);
        let c = tr::container(141, 0x0108_d104).unwrap();
        // It stands in the area as an examinable object.
        let npc = h.state.npcs.iter().find(|n| n.id == c.id).unwrap();
        assert_eq!(npc.name, "Treasure Chest");
        assert!(npc.pages[0].contains("Ghelsba"), "{:?}", npc.pages);
        // A character's wallet (the test area alone has none).
        h.state.wallet = h.state.wallet.prepare();
        let gil = h.state.wallet.gil();

        // Without the key nothing happens.
        assert!(open(&mut h.state, c.id));
        assert_eq!(h.state.wallet.gil(), gil);
        assert!(h.state.treasure_empty.is_empty());

        // With it the key is used and something is given.
        // A key is kept one at a time.
        assert!(h.state.inventory.add(Item::GhelsbaChestKey, 1));
        let held = |h: &Authority| h.state.inventory.count(Item::GhelsbaChestKey);
        let before = (h.state.wallet.gil(), h.state.battle.entries().len());
        assert!(open(&mut h.state, c.id));
        assert_eq!(held(&h), 0);
        assert!(h.state.battle.entries().len() > before.1);
        assert!(h.state.inventory.add(Item::GhelsbaChestKey, 1));
        assert!(
            h.state.wallet.gil() > before.0
                || h.state
                    .battle
                    .entries()
                    .iter()
                    .any(|e| matches!(e.kind, Kind::TreasureFound(_)))
        );

        // Empty now: the second key stays.
        assert!(open(&mut h.state, c.id));
        assert_eq!(held(&h), 1);
        let empty = h.state.npcs.iter().find(|n| n.id == c.id).unwrap();
        assert_eq!(empty.pages, vec![c.empty_page()]);

        // It fades, and is away until it stands closed at one of its places.
        assert!(!hidden(&h.state, c.id));
        for _ in 0..tr::FADE_TICKS {
            h.state.clock.tick();
        }
        assert!(hidden(&h.state, c.id));
        for _ in 0..tr::EMPTY_TICKS {
            h.state.clock.tick();
        }
        tick(&mut h.state);
        assert!(!hidden(&h.state, c.id) && h.state.treasure_empty.is_empty());
        let npc = h.state.npcs.iter().find(|n| n.id == c.id).unwrap();
        assert!(c.stands(&h.state.collision).any(|p| p == npc.position));
        assert_eq!(npc.pages, vec![c.locked_page()]);

        // Soon after its loot was taken it is an illusion; the key stays.
        assert!(open(&mut h.state, c.id));
        assert_eq!(held(&h), 1);
        // Later it opens again.
        h.state.treasure_illusion.clear();
        h.state.treasure_empty.clear();
        assert!(open(&mut h.state, c.id));
        assert_eq!(held(&h), 0);

        // Another zone's actor is not a container here.
        assert!(!open(&mut h.state, 0x0108_e0cc));
    }

    #[test]
    fn a_coffer_gives_its_map_first() {
        let mut h = host(174);
        let c = tr::container(174, 0x010a_e180).unwrap();
        assert!(h
            .state
            .npcs
            .iter()
            .any(|n| n.id == c.id && n.name == "Treasure Coffer"));
        let key = Item::decode(u32::from(c.key)).unwrap();
        assert!(h.state.inventory.add(key, 1));
        assert!(open(&mut h.state, c.id));
        assert!(h.state.quest_log.has_key(421));
        assert_eq!(h.state.inventory.count(key), 0);
    }

    /// A Thief's picks: used up whatever happens, with each of the four ends.
    #[test]
    fn a_thief_picks_a_coffer_and_meets_traps_and_mimics() {
        let mut h = host(174);
        let c = tr::container(174, 0x010a_e180).unwrap();
        let tools = Pick::ThiefsTools.item().unwrap();
        assert!(h.state.fish_give(tools, 1));
        // Another job's tools do nothing.
        h.state.career = crate::jobs::Career::start_campaign_encounters(
            crate::jobs::Job::Warrior,
            crate::campaign::Campaign::SanDoria,
        )
        .unwrap();
        assert!(open(&mut h.state, c.id));
        assert_eq!(h.state.fish_held(tools), 1);
        h.state.career = crate::jobs::Career::start_campaign_encounters(
            crate::jobs::Job::Thief,
            crate::campaign::Campaign::SanDoria,
        )
        .unwrap();
        let (mut fails, mut traps, mut mimics) = (0, 0, 0);
        for _ in 0..400 {
            h.state.clock.tick();
            h.state.treasure_empty.clear();
            h.state.treasure_illusion.clear();
            h.state.field_pops.arrive();
            h.state.real_magic.additional.weakness = 0;
            if h.state.fish_held(tools) == 0 {
                assert!(h.state.fish_give(tools, 1));
            }
            assert!(open(&mut h.state, c.id));
            assert_eq!(h.state.fish_held(tools), 0);
            let gone = !h.state.treasure_empty.is_empty();
            if h.state.real_magic.revival_weakness() > 0 {
                traps += 1;
                assert!(gone);
                // Weakened, nobody opens one.
                h.state.treasure_empty.clear();
                assert!(h.state.fish_give(tools, 1));
                assert!(open(&mut h.state, c.id));
                assert_eq!(h.state.fish_held(tools), 1);
            } else if h.state.field_pops.called().next().is_some() {
                mimics += 1;
                assert_eq!(h.state.field_pops.called().next(), tr::mimic(174));
                assert!(gone && hidden(&h.state, c.id));
            } else if !gone {
                fails += 1;
            }
        }
        // A level-1 Thief never opens a level-60 coffer: 80 fail in 100.
        assert_eq!(fails + traps + mimics, 400);
        assert!((280..360).contains(&fails), "{fails}");
        assert!(traps > 15 && mimics > 15, "{traps} {mimics}");
    }
}
