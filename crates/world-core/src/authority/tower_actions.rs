//! Delkfutt's Tower: the elevator of the tenth floor and the Cermet Doors the
//! Delkfutt key opens (`nation_mission::appointment`), for every nation. The
//! Delkfutt Key carried is handed over at the first of them and becomes the key
//! item, as in the original since 2009.
use super::*;
use crate::battle::Kind;
use crate::nation_mission::appointment as tower;

/// Use the tower's way `actor` of `scene`: goes through it with the key, or
/// says that it is locked. `false` where `actor` is no such way; an
/// ambassador's door takes the key and is otherwise its mission's.
pub(super) fn pass(state: &mut State, scene: u64, actor: u32) -> bool {
    let mut bag = state.inventory;
    let mut mission = state.nation_mission;
    let handed = mission.exchange_delkfutt_key(scene, actor, &mut bag);
    let from = state.player.position;
    let Some((to, heading)) = tower::service_destination(scene, actor, from) else {
        if handed {
            (state.nation_mission, state.inventory) = (mission, bag);
        }
        return false;
    };
    let tick = state.clock.ticks();
    if !mission.delkfutt_access() {
        // Return to Delkfutt's Tower begins here, without the key.
        if crate::zilart_missions::due(state.zilart, scene, actor).is_some() {
            return false;
        }
        let zone = state.area.as_ref().map_or(0, |a| a.binding().area_ordinal);
        state.battle.push(tick, Kind::TowerLocked { zone });
        return true;
    }
    let Ok(at) = state.supported_local_destination(to) else {
        let why = "You cannot go through now. Finish what you are doing first.";
        state.battle.push(tick, Kind::PassageBlocked(why));
        return true;
    };
    (state.nation_mission, state.inventory) = (mission, bag);
    let walked = state.player.distance_walked;
    state.player = Player::new(at);
    state.player.heading = heading;
    state.player.distance_walked = walked;
    state.party_battle.arrive();
    state.selected_target = None;
    state.auto_attack = None;
    state.moving = false;
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::area::{Actor, Binding, Definition, Role};
    use crate::campaign::Campaign;
    use crate::inventory::Item;

    /// A character of `nation` beside the tower's way `actor`, on two floors.
    fn beside(
        nation: Campaign,
        (scene, zone): (u64, u16),
        actor: u32,
        at: Vec3,
        floors: [f32; 2],
    ) -> Authority {
        let (x, z) = (at.x, at.z);
        let floor = floors.into_iter().flat_map(|y| {
            let p = |a: f32, b: f32| [x + a, y, z + b];
            [
                [p(-30., -30.), p(30., 30.), p(30., -30.)],
                [p(-30., -30.), p(-30., 30.), p(30., 30.)],
            ]
        });
        let binding = Binding {
            scene,
            area_ordinal: zone,
            entity_slot: 6720 + u32::from(zone),
            entity_source: 91,
            area_source: 97,
        };
        let way = Actor {
            id: actor,
            source_row: 1,
            name: "Way".into(),
            home: at,
            radius: 0.3,
            height: 1.,
            role: Role::Interactable,
        };
        let area = Definition::new_with_spawn(binding, vec![way], at + Vec3::Z * 2.).unwrap();
        let world = CollisionWorld::new(floor);
        let area = std::sync::Arc::new(area);
        let mut h = Authority::new_area(world, Vec2::new(x, z), scene, area).unwrap();
        h.state.career =
            crate::jobs::Career::start_campaign_encounters(crate::jobs::Job::Warrior, nation)
                .unwrap();
        h.state.magic.clamp_to_cap(0);
        h.refresh_task_pages();
        h
    }
    fn examine(h: &mut Authority) -> bool {
        let sequence = h.next_sequence();
        let command = Command::Interact;
        h.receive(&Request { sequence, command }.encode().unwrap())
            .unwrap()
    }
    const NATIONS: [Campaign; 3] = [Campaign::SanDoria, Campaign::Bastok, Campaign::Windurst];

    #[test]
    fn the_elevator_goes_down_to_the_stairs_for_every_nation_and_the_save_stays_good() {
        for nation in NATIONS {
            let at = Vec3::new(-312., 143.6, 20.);
            let lift = || {
                beside(
                    nation,
                    (tower::UPPER, 158),
                    tower::ELEVATOR,
                    at,
                    [143.6, 116.13],
                )
            };
            let mut h = lift();
            let stood = h.state.player.position;
            assert!(examine(&mut h));
            let last = h.state.battle.entries().back().unwrap().kind;
            assert!(matches!(last, Kind::TowerLocked { zone: 158 }), "{last:?}");
            assert!(crate::activity_lines::original(&last).is_some());
            assert_eq!(h.state.player.position, stood, "locked");
            assert!(!h.state.conversation.is_open());

            assert!(h.state.inventory.add(Item::DelkfuttKey, 1));
            assert!(examine(&mut h));
            assert!(h.state.nation_mission.delkfutt_access());
            assert_eq!(h.state.inventory.count(Item::DelkfuttKey), 0);
            let down = h.state.player.position;
            assert!(
                down.distance(Vec3::new(-311.3, 116.13, 22.7)) < 0.2,
                "{down}"
            );
            // Saved and loaded: the key is no nation's mission.
            let saved = h.checkpoint();
            let mut again = lift();
            again.restore(saved.clone()).unwrap();
            assert_eq!(again.checkpoint(), saved);
        }
    }

    #[test]
    fn the_ground_floors_door_is_passed_from_either_side() {
        let at = Vec3::new(349.65, 0., 20.);
        let way = (tower::LOWER, 184);
        let mut h = beside(Campaign::Bastok, way, tower::SHORTCUT_DOOR, at, [0., -16.]);
        assert!(h.state.inventory.add(Item::DelkfuttKey, 1));
        for (from, to) in [(347.5, 354.), (351.5, 345.), (347.5, 354.)] {
            h.state.player.position = Vec3::new(from, 0., 20.);
            assert!(examine(&mut h));
            assert!((h.state.player.position.x - to).abs() < 0.2, "from {from}");
        }
    }

    /// A Bastok character meets a San d'Orian mission's person: an ordinary
    /// resident, who can still be talked to.
    #[test]
    fn san_dorias_missions_are_told_to_its_own_only() {
        use crate::nation_mission::journey;
        for nation in NATIONS {
            let chateau = (journey::CHATEAU, 233);
            let mut h = beside(nation, chateau, journey::HALVER, Vec3::ZERO, [0., -16.]);
            let told = h.state.npcs[0].pages.concat();
            assert_eq!(
                told.contains("Journey Abroad"),
                nation == Campaign::SanDoria,
                "{told}"
            );
            assert!(!told.is_empty());
            assert!(examine(&mut h));
            h.refresh_task_pages();
            assert_eq!(h.state.npcs[0].pages.concat(), told);
        }
    }

    #[test]
    fn jeunos_key_items_are_any_nations_too() {
        use crate::nation_mission::magicite as m;
        for nation in NATIONS {
            let at = Vec3::new(0., 0., 0.);
            let desk = || beside(nation, (m::UPPER_JEUNO, 244), m::BAUDIN, at, [0., -16.]);
            let mut h = desk();
            let mut bag = h.state.inventory;
            let mut wallet = h.state.wallet;
            let mission = &mut h.state.nation_mission;
            assert!(mission
                .visit_magicite(m::UPPER_JEUNO, m::BAUDIN, &mut bag, &mut wallet)
                .is_some());
            let saved = h.checkpoint();
            desk().restore(saved).unwrap();
        }
        // San d'Oria's own progress is still San d'Oria's only.
        let mut own = crate::nation_mission::Progress::default();
        assert!(own.accept(crate::nation_mission::Id::SmashTheOrcishScouts));
        let career = |c| {
            crate::jobs::Career::start_campaign_encounters(crate::jobs::Job::Warrior, c).unwrap()
        };
        assert!(own.validate_campaign(career(Campaign::SanDoria)).is_ok());
        assert!(own.validate_campaign(career(Campaign::Bastok)).is_err());
    }
}
