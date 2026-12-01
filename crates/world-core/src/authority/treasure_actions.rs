//! Treasure chests and coffers in play (`crate::treasure`): examining one
//! while holding its key opens it.
use super::State;
use crate::battle::Kind;
use crate::treasure::{self as tr, Reward};

/// The containers of `zone` where one of their places has floor on this
/// collision: undrawn talk targets, as the quest points are.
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

/// Examine `actor`: `true` when it is a container of this area (opened or
/// not), so no other talk answers for it.
pub(super) fn open(state: &mut State, actor: u32) -> bool {
    let Some(zone) = state.area.as_ref().map(|a| a.binding().area_ordinal) else {
        return false;
    };
    let Some(c) = tr::container(zone, actor) else {
        return false;
    };
    let now = state.clock.ticks();
    state.treasure_empty.retain(|(_, until)| *until > now);
    if state.treasure_empty.iter().any(|(id, _)| *id == actor) {
        page(state, actor, c.empty_page());
        return true;
    }
    if state.fish_held(c.key) == 0 {
        page(state, actor, c.locked_page());
        return true;
    }
    let seed = now.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ u64::from(actor).rotate_left(17);
    let reward = c.reward(c.map.is_some_and(|m| state.quest_log.has_key(m)), seed);
    // The reward must fit before the key is used.
    if let Reward::Item(item) = reward {
        if !state.fish_give(item, 1) {
            state.battle.push(
                now,
                Kind::LimitBreakEvent("Make room in your bag before opening the chest."),
            );
            page(state, actor, c.locked_page());
            return true;
        }
    }
    state.fish_take(c.key, 1);
    match reward {
        Reward::Map(map) => {
            state.quest_log.buy_key(map);
            state.battle.push(
                now,
                Kind::LimitBreakEvent("You find a map in it (F4 lists your key items)."),
            );
        }
        Reward::Gil(amount) => {
            let received = state.wallet.credit(amount);
            state.battle.push(now, Kind::EnemyGil { amount, received });
        }
        Reward::Item(item) => state.battle.push(now, Kind::TreasureFound(item)),
    }
    state.treasure_empty.push((actor, now + tr::EMPTY_TICKS));
    page(
        state,
        actor,
        format!(
            "The key turns and the {} opens.",
            c.kind.name().to_lowercase()
        ),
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

        // After the empty time it opens again.
        for _ in 0..tr::EMPTY_TICKS {
            h.state.clock.tick();
        }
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
}
