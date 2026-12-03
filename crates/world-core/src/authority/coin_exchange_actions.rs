//! Awaheen's Imperial coin exchange in play (`crate::coin_exchange`):
//! talking to him plays his owned offer and, with a gold piece held,
//! changes one into five mythril pieces.
use super::State;
use crate::battle::Kind;

/// Talking to `actor`: `true` when it is the exchange's resident.
pub(super) fn talk(state: &mut State, actor: u32) -> bool {
    let Some(ex) = crate::coin_exchange::of(actor) else {
        return false;
    };
    let now = state.clock.ticks();
    if state.craft_held(ex.given) > 0 {
        // The coins handed back must fit before the one is taken.
        if state.craft_give(ex.gives, ex.count) {
            state.craft_take(ex.given, 1);
            state.battle.push(
                now,
                Kind::LimitBreakEvent(
                    "Awaheen changes an Imperial Gold Piece into five Imperial Mythril Pieces.",
                ),
            );
        } else {
            state
                .battle
                .push(now, Kind::LimitBreakEvent("Make room for the coins first."));
        }
    }
    let mut params = [0; 8];
    params[2] = i32::from(ex.first_param);
    super::quest_log_actions::play_with(state, ex.zone, actor, ex.event, params);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::authority::Authority;
    use crate::collision::CollisionWorld;
    use glam::{Vec2, Vec3};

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
        Authority::new_area(
            CollisionWorld::new([
                [[-200., 0., -200.], [200., 0., 200.], [200., 0., -200.]],
                [[-200., 0., -200.], [-200., 0., 200.], [200., 0., 200.]],
            ]),
            Vec2::new(0., 1.5),
            scene,
            area,
        )
        .unwrap()
    }

    /// Talking to Awaheen plays his offer (event 240, the coins named from
    /// the bronze piece up); with a gold piece held, one becomes five
    /// mythril pieces, one per talk; without one nothing is changed.
    #[test]
    fn awaheen_changes_one_gold_piece_per_talk() {
        let mut h = host(53);
        let s: &mut State = &mut h.state;
        let awaheen = crate::lsb_npcs::rows()
            .iter()
            .find(|r| r.zone == 53 && r.name == "Awaheen")
            .unwrap()
            .id;
        assert!(!talk(s, awaheen + 1));
        assert!(talk(s, awaheen));
        assert_eq!((s.craft_held(2187), s.craft_held(2186)), (0, 0));
        let cue = s.resident_talk.unwrap();
        assert_eq!(cue.actor, awaheen);
        assert!(matches!(
            cue.show,
            crate::lsb_talk::Show::Event { event: 240, params } if params[2] == 2184
        ));
        assert!(s.craft_give(2187, 2));
        assert!(talk(s, awaheen));
        assert_eq!((s.craft_held(2187), s.craft_held(2186)), (1, 5));
        assert!(talk(s, awaheen));
        assert_eq!((s.craft_held(2187), s.craft_held(2186)), (0, 10));
        assert!(talk(s, awaheen));
        assert_eq!((s.craft_held(2187), s.craft_held(2186)), (0, 10));
    }
}
