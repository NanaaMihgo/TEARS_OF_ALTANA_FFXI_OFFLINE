//! Harvesting, excavation, logging and mining points in play
//! (`crate::helm`): undrawn talk targets at their spots; examining one with
//! its tool held works it (an item, a broken tool, a point used up).
use super::State;
use crate::battle::Kind as Log;
use crate::helm::{self, Event};

/// Place `zone`'s points where their spots stand on this collision
/// (`helm::floor`).
pub(super) fn field(collision: &crate::collision::CollisionWorld, zone: u16) -> helm::Field {
    helm::Field::new(zone, |s| helm::floor(collision, s))
}

/// The field's points as talk targets.
pub(super) fn markers(field: &helm::Field) -> Vec<super::Npc> {
    field
        .points()
        .iter()
        .map(|p| super::Npc {
            id: p.id,
            name: p.kind.shown().to_owned(),
            position: p.at,
            pages: vec![p.kind.page()],
        })
        .collect()
}

/// Whether point `id` shows now (`None`: not a point of this zone).
pub(super) fn visible(state: &State, id: u32) -> Option<bool> {
    state.helm.visible(id, state.clock.ticks())
}

/// Examine `actor`: `true` when it is a showing point of this zone.
pub(super) fn examine(state: &mut State, actor: u32) -> bool {
    let now = state.clock.ticks();
    let zone = state.area.as_ref().map(|a| a.binding().area_ordinal);
    if zone != Some(state.helm.zone) || visible(state, actor) != Some(true) {
        return false;
    }
    let Some(kind) = state.helm.live(actor).map(|p| p.kind) else {
        return false;
    };
    let Some(area) = helm::area(state.helm.zone, kind) else {
        return false;
    };
    let tool = helm::tool(kind);
    if state.craft_held(tool.item) == 0 {
        state.battle.push(now, Log::Helm(Event::NoTool(kind)));
        return true;
    }
    // A Moogle Kupo d'Etat mission 4's key items (`crate::amk`).
    super::amk_actions::helm(state, kind);
    let seed = now.rotate_left(17) ^ u64::from(actor);
    let (found, pick, brk, spot) = (
        state.helm.draw(seed),
        state.helm.draw(seed),
        state.helm.draw(seed),
        state.helm.draw(seed),
    );
    let weekday = (now / (crate::clock::TICKS_PER_MINUTE * 1440) % 8) as u8;
    // The worn field gear, a tenth of its points in a hundred.
    use crate::gear_mods::Mod;
    let spared = match kind {
        helm::Kind::Harvesting => state.gear(Mod::Harvesting),
        helm::Kind::Logging => state.gear(Mod::Logging),
        helm::Kind::Mining => state.gear(Mod::Mining),
        _ => 0,
    };
    let broke = helm::breaks(kind, brk % 100 + spared.clamp(0, 990) as u64 / 10);
    match helm::pick(area, found, pick, weekday) {
        None => state.battle.push(now, Log::Helm(Event::Nothing(kind))),
        Some(item) if state.fish_give(item, 1) => {
            state.battle.push(now, Log::Helm(Event::Found(kind, item)));
            if let Some(at) = state.helm.used(actor, now, spot) {
                if let Some(npc) = state.npcs.iter_mut().find(|n| n.id == actor) {
                    npc.position = at;
                }
            }
        }
        Some(item) => state.battle.push(now, Log::Helm(Event::Full(item))),
    }
    if broke {
        state.craft_take(tool.item, 1);
        state.battle.push(now, Log::Helm(Event::Broke(tool.item)));
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::authority::Authority;
    use crate::collision::CollisionWorld;
    use glam::{Vec2, Vec3};

    /// An area of `zone` on a flat floor, its points placed on every spot.
    fn host(zone: u16) -> Authority {
        let scene = crate::landscapes::VERIFIED
            .iter()
            .find(|l| l.area == zone)
            .unwrap()
            .scene;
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
                Vec3::new(0., 0., 1.5),
            )
            .unwrap(),
        );
        let mut h = Authority::new_area(
            CollisionWorld::new([
                [[-200., 0., -200.], [200., 0., 200.], [200., 0., -200.]],
                [[-200., 0., -200.], [-200., 0., 200.], [200., 0., 200.]],
            ]),
            Vec2::new(0., 1.5),
            scene,
            area,
        )
        .unwrap();
        h.state.helm = helm::Field::new(zone, |s| Some(Vec3::new(s[0], -s[1], s[2])));
        h
    }

    fn lines(h: &Authority) -> Vec<Event> {
        h.state
            .battle
            .entries()
            .iter()
            .filter_map(|e| match e.kind {
                Log::Helm(event) => Some(event),
                _ => None,
            })
            .collect()
    }

    /// Every point of the area is a session object: the area's presentation
    /// sidecar binds only its population, so an unregistered point would
    /// stop the area from being drawn.
    #[test]
    fn every_point_is_a_session_object() {
        for zone in [172, 51] {
            let h = host(zone);
            assert!(!h.state.helm.points().is_empty(), "zone {zone}");
            for p in h.state.helm.points() {
                assert_eq!(
                    crate::session_actors::presentation_kind(h.state.area.as_deref(), p.id),
                    Some(crate::session_actors::SessionKind::Object),
                    "zone {zone} point {:#010x}",
                    p.id
                );
            }
        }
    }

    #[test]
    fn without_the_tool_a_point_only_says_so() {
        let mut h = host(172);
        let id = h.state.helm.points()[0].id;
        assert!(examine(&mut h.state, id));
        assert_eq!(lines(&h), vec![Event::NoTool(helm::Kind::Mining)]);
        assert_eq!(h.state.helm.visible(id, h.state.clock.ticks()), Some(true));
        // Not a point: no answer.
        assert!(!examine(&mut h.state, 0x0100_0001));
    }

    #[test]
    fn a_tool_finds_the_zones_items_breaks_and_uses_a_point_up() {
        let mut h = host(172);
        let area = helm::area(172, helm::Kind::Mining).unwrap();
        let tool = helm::tool(helm::Kind::Mining).item;
        // An empty bag: the pickaxes and what the point gives.
        h.state.inventory = crate::inventory::Bag::default();
        assert!(h.state.craft_give(tool, 60));
        let mut ids: Vec<u32> = h.state.helm.points().iter().map(|p| p.id).collect();
        let (mut found, mut broke, mut hidden) = (0, 0, 0);
        for _ in 0..60 {
            let Some(id) = ids.first().copied() else {
                break;
            };
            // A fresh log each use (the feed keeps only its last lines).
            h.state.battle = Default::default();
            let held = h.state.craft_held(tool);
            assert!(examine(&mut h.state, id));
            let new = lines(&h);
            for e in &new {
                match e {
                    Event::Found(helm::Kind::Mining, item) => {
                        assert!(area.drops.iter().any(|(_, i)| i == item), "{item}");
                        assert!(h.state.fish_held(*item) > 0);
                        found += 1;
                    }
                    Event::Broke(t) => {
                        assert_eq!(*t, tool);
                        assert_eq!(h.state.craft_held(tool), held - 1);
                        broke += 1;
                    }
                    Event::Nothing(helm::Kind::Mining) => {}
                    // A find with no room left is not given.
                    Event::Full(item) => {
                        assert!(area.drops.iter().any(|(_, i)| i == item), "{item}");
                        assert_eq!(h.state.fish_held(*item), 0);
                    }
                    other => panic!("{other:?}"),
                }
            }
            if !new.iter().any(|e| matches!(e, Event::Broke(_))) {
                assert_eq!(h.state.craft_held(tool), held);
            }
            if h.state.helm.visible(id, h.state.clock.ticks()) == Some(false) {
                // Used up: hidden, and examining it answers nothing.
                hidden += 1;
                assert!(!h.state.npc_visible(id));
                assert!(!examine(&mut h.state, id));
                ids.remove(0);
            }
        }
        assert!(found >= helm::USES as usize && broke > 0 && hidden > 0);
        assert_eq!(found / helm::USES as usize, hidden);
    }

    /// The Sickle rides in the crafting satchel; it breaks there too, and
    /// a hatchet does not harvest.
    #[test]
    fn a_sickle_harvests_from_the_satchel() {
        let mut h = host(51);
        let sickle = helm::tool(helm::Kind::Harvesting).item;
        assert!(crate::crafting::satchel_item(sickle));
        let id = h.state.helm.points()[0].id;
        assert!(h.state.craft_give(helm::tool(helm::Kind::Logging).item, 1));
        assert!(examine(&mut h.state, id));
        assert_eq!(lines(&h), vec![Event::NoTool(helm::Kind::Harvesting)]);
        assert!(h.state.craft_give(sickle, 3));
        while h.state.craft_held(sickle) > 0 {
            assert!(examine(&mut h.state, id));
        }
        let lines = lines(&h);
        assert_eq!(
            lines
                .iter()
                .filter(|e| matches!(e, Event::Broke(_)))
                .count(),
            3
        );
        assert!(lines.iter().all(|e| matches!(
            e,
            Event::NoTool(_)
                | Event::Nothing(helm::Kind::Harvesting)
                | Event::Found(helm::Kind::Harvesting, _)
                | Event::Full(_)
                | Event::Broke(1020)
        )));
    }

    #[test]
    fn a_used_up_point_comes_back_after_its_delay() {
        let mut h = host(172);
        let id = h.state.helm.points()[0].id;
        let now = h.state.clock.ticks();
        let moved = h
            .state
            .helm
            .used(id, now, 3)
            .or_else(|| h.state.helm.used(id, now, 3))
            .or_else(|| h.state.helm.used(id, now, 3))
            .or_else(|| h.state.helm.used(id, now, 3))
            .unwrap();
        assert_eq!(h.state.helm.live(id).unwrap().at, moved);
        assert!(!h.state.npc_visible(id));
        for _ in 0..helm::HIDDEN_TICKS {
            h.state.clock.tick();
        }
        assert!(h.state.npc_visible(id));
        assert!(h.state.craft_give(helm::tool(helm::Kind::Mining).item, 1));
        assert!(examine(&mut h.state, id));
    }
}
