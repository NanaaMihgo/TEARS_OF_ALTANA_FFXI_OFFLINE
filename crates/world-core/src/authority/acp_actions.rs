//! A Crystalline Prophecy in play (`crate::acp`): the arrival in Lower
//! Jeuno, the ??? of Qufim Island and of the three fields (undrawn markers
//! at their retail spots), the fields' Goblins and their lures.
use super::*;
use crate::acp::{self, Examined};
use crate::battle::Kind;

/// The line's ??? of `zone` where their spot stands on this collision.
pub(super) fn markers(collision: &CollisionWorld, zone: u16) -> Vec<Npc> {
    let mut spots: Vec<(u32, [f32; 3])> = Vec::new();
    if zone == acp::QUFIM_ISLAND {
        spots.push((acp::QUFIM_QM, acp::QUFIM_QM_AT));
    }
    if let Some(f) = acp::field(zone) {
        spots.push((f.qm, f.qm_at));
    }
    spots
        .into_iter()
        .filter_map(|(id, at)| {
            let at = Vec3::new(at[0], -at[1], at[2]);
            collision
                .ground(Vec2::new(at.x, at.z), at.y + 2.)
                .filter(|g| (g.height - at.y).abs() <= 2.)
                .map(|g| Npc {
                    id,
                    name: "???".into(),
                    position: Vec3::new(at.x, g.height, at.z),
                    pages: vec!["Nothing out of the ordinary.".into()],
                })
        })
        .collect()
}

fn line(state: &mut State, text: &'static str) {
    state
        .battle
        .push(state.clock.ticks(), Kind::LimitBreakEvent(text));
}

/// Arriving in an area: the first mission's scene in Lower Jeuno.
pub(super) fn arrive(state: &mut State) {
    let Some(zone) = state.area.as_ref().map(|a| a.binding().area_ordinal) else {
        return;
    };
    let level = crate::melee_skills::career_level(state.career);
    if let Some((zone, event)) = state.acp.arrive(zone, level) {
        let serial = state.maw_event.map_or(1, |(_, _, s, _)| s + 1);
        state.maw_event = Some((zone, event, serial, None));
        line(state, acp::completed_line(acp::A_CRYSTALLINE_PROPHECY));
    }
}

/// Examine `actor`: one of the line's ???. `true` when it answered.
pub(super) fn talk(state: &mut State, actor: u32) -> bool {
    let Some(zone) = state.area.as_ref().map(|a| a.binding().area_ordinal) else {
        return false;
    };
    if !acp::actor(zone, actor) {
        return false;
    }
    let items = acp::SEEDSPALL_ITEMS
        .iter()
        .all(|item| state.fish_held(*item) > 0);
    let mut record = state.acp;
    match record.examine(zone, actor, items) {
        Examined::Completed { event, mission } => {
            // The Echo Awakens takes the three items (no trade window: they
            // are handed over as the ??? is examined).
            if mission == acp::THE_ECHO_AWAKENS {
                for item in acp::SEEDSPALL_ITEMS {
                    state.fish_take(item, 1);
                }
            }
            state.acp = record;
            super::quest_log_actions::play_with(state, event.0, actor, event.1, [0; 8]);
            line(state, acp::completed_line(mission));
            true
        }
        Examined::Calls(monster) => {
            if state.acp_called == Some(monster) {
                return false;
            }
            state.acp_called = Some(monster);
            line(state, "Something emerges from the shadows!");
            true
        }
        Examined::Nothing => false,
    }
}

/// A defeated monster: a field's Goblin gives its Seedspall; a Goblin of a
/// field may drop the field's lure.
pub(super) fn defeated(state: &mut State, id: u32) {
    if let Some(key) = state.acp.defeated(id) {
        state.acp_called = None;
        line(state, acp::obtained_line(key));
        return;
    }
    let Some((zone, name)) = state.area.as_ref().and_then(|a| {
        a.actor(id)
            .map(|actor| (a.binding().area_ordinal, actor.name.clone()))
    }) else {
        return;
    };
    let roll = (state.clock.ticks().wrapping_mul(0x9e37_79b9_7f4a_7c15)
        ^ u64::from(state.progression.wins).rotate_left(17)
        ^ u64::from(id))
        % 100;
    if let Some(key) = state.acp.goblin(zone, &name, roll as u32) {
        line(state, acp::obtained_line(key));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::authority::Authority;
    use crate::collision::CollisionWorld;
    use glam::{Vec2, Vec3};

    /// A host in `zone` standing by its ??? (engine frame), on a floor at
    /// the ???'s height.
    fn host(zone: u16) -> Authority {
        let scene = crate::landscapes::VERIFIED
            .iter()
            .find(|l| l.area == zone)
            .unwrap()
            .scene;
        let qm = if zone == acp::QUFIM_ISLAND {
            Some(acp::QUFIM_QM_AT)
        } else {
            acp::field(zone).map(|f| f.qm_at)
        };
        let at = qm.map_or(Vec3::ZERO, |a| Vec3::new(a[0], -a[1], a[2]));
        let spawn = at + Vec3::new(0., 0., 3.);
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
                spawn,
            )
            .unwrap(),
        );
        let (x, y, z) = (at.x, at.y, at.z);
        Authority::new_area(
            CollisionWorld::new([
                [
                    [x - 200., y, z - 200.],
                    [x + 200., y, z + 200.],
                    [x + 200., y, z - 200.],
                ],
                [
                    [x - 200., y, z - 200.],
                    [x - 200., y, z + 200.],
                    [x + 200., y, z + 200.],
                ],
            ]),
            Vec2::new(spawn.x, spawn.z),
            scene,
            area,
        )
        .unwrap()
    }

    /// A Warrior at `level` (as the quest log's artifact tests build one).
    fn career(level: u8) -> crate::jobs::Career {
        use crate::jobs::{Career, Job};
        let mut c =
            Career::start_campaign_encounters(Job::Warrior, crate::campaign::Campaign::SanDoria)
                .unwrap();
        let curve = crate::campaign::progression().unwrap();
        let rules = crate::job_content::rules_for(c).unwrap();
        c.award(curve.threshold(level.min(15)).unwrap(), rules)
            .unwrap();
        if level > 15 {
            for unlock in [
                Career::unlock_first_limit_break,
                Career::unlock_mountains,
                Career::unlock_crests,
                Career::unlock_clouds,
                Career::unlock_stars,
            ] {
                unlock(&mut c).unwrap();
            }
            let rules = crate::job_content::rules_for(c).unwrap();
            c.award(
                curve
                    .threshold(level)
                    .unwrap()
                    .saturating_sub(c.xp_of(Job::Warrior)),
                rules,
            )
            .unwrap();
        }
        c
    }

    /// A host in `zone` carrying `record` (as an arrival would).
    fn arrive_in(zone: u16, record: acp::Record, level: u8) -> Authority {
        let mut h = host(zone);
        let state = h.state.as_mut();
        state.acp = record;
        state.career = career(level);
        arrive(state);
        h
    }

    #[test]
    fn the_line_walks_from_lower_jeuno_to_gatherer_of_light_two() {
        // The first mission at level 10 in Lower Jeuno: 245/10094, once.
        let low = arrive_in(acp::LOWER_JEUNO, Default::default(), 9);
        assert_eq!(low.state.maw_event, None);
        assert_eq!(low.state.acp.mission(), acp::A_CRYSTALLINE_PROPHECY);
        let jeuno = arrive_in(acp::LOWER_JEUNO, low.state.acp, 10);
        assert_eq!(
            jeuno.state.maw_event.map(|e| (e.0, e.1)),
            Some(acp::PROPHECY)
        );
        let record = jeuno.state.acp;
        assert_eq!(record.mission(), acp::THE_ECHO_AWAKENS);
        let again = arrive_in(acp::LOWER_JEUNO, record, 10);
        assert_eq!(again.state.maw_event, None);

        // The Echo Awakens: the ??? of Qufim Island with the three items.
        let mut qufim = arrive_in(acp::QUFIM_ISLAND, record, 10);
        let qm = acp::QUFIM_QM;
        assert!(qufim.state.npcs.iter().any(|n| n.id == qm));
        assert!(!talk(qufim.state.as_mut(), qm));
        for item in acp::SEEDSPALL_ITEMS {
            assert!(qufim.state.as_mut().fish_give(item, 1));
        }
        assert!(talk(qufim.state.as_mut(), qm));
        let cue = qufim.state.resident_talk.unwrap();
        assert_eq!((cue.zone, cue.actor), (acp::QUFIM_ISLAND, qm));
        assert_eq!(
            cue.show,
            crate::lsb_talk::Show::Event {
                event: acp::ECHO_AWAKENS.1,
                params: [0; 8]
            }
        );
        assert!(acp::SEEDSPALL_ITEMS
            .iter()
            .all(|i| qufim.state.fish_held(*i) == 0));
        let mut record = qufim.state.acp;
        assert_eq!(record.mission(), acp::GATHERER_OF_LIGHT_I);
        // Once only.
        assert!(!talk(qufim.state.as_mut(), qm));

        // Gatherer of Light (I): each field's Goblin, lured to its ???.
        for f in acp::FIELDS {
            let mut h = arrive_in(f.zone, record, 30);
            assert!(h.state.npcs.iter().any(|n| n.id == f.qm));
            // Without the lure the ??? does nothing.
            assert!(!talk(h.state.as_mut(), f.qm));
            let mut lured = h.state.acp;
            assert_eq!(lured.goblin(f.zone, "Goblin Pathfinder", 0), Some(f.lure));
            h.state.as_mut().acp = lured;
            assert!(talk(h.state.as_mut(), f.qm));
            assert_eq!(h.state.acp_called, Some(f.monster));
            h.summon_quest_spawns().unwrap();
            assert!(h.state.quest_spawn_present(f.monster));
            defeated(h.state.as_mut(), f.monster);
            assert!(h.state.acp.has_key(f.seedspall));
            assert_eq!(h.state.acp_called, None);
            // Not called again once its Seedspall is held.
            assert!(!talk(h.state.as_mut(), f.qm));
            record = h.state.acp;
        }
        let mut qufim = arrive_in(acp::QUFIM_ISLAND, record, 30);
        assert!(talk(qufim.state.as_mut(), qm));
        assert_eq!(
            qufim.state.resident_talk.unwrap().show,
            crate::lsb_talk::Show::Event {
                event: acp::GATHERER.1,
                params: [0; 8]
            }
        );
        assert_eq!(qufim.state.acp.mission(), acp::GATHERER_OF_LIGHT_II);
        assert!(!qufim.state.acp.has_key(acp::SEEDSPALL_ROSEUM));
        // The line stops there: the ??? answers nothing more.
        assert!(!talk(qufim.state.as_mut(), qm));
        // The record rides the checkpoint.
        let checkpoint = qufim.checkpoint();
        assert_eq!(checkpoint.acp, qufim.state.acp);
    }

    #[test]
    fn a_fields_goblins_drop_its_lure_from_the_echo_awakens_on() {
        let mut record = acp::Record::default();
        let mut h = arrive_in(acp::ROLANBERRY_FIELDS, record, 30);
        // Before the second mission no Goblin drops it.
        for _ in 0..200 {
            defeated(h.state.as_mut(), 1);
        }
        assert_eq!(h.state.acp, record);
        record.arrive(acp::LOWER_JEUNO, 30);
        // A Goblin of the field at the field's rate (rolls 0-14 in 100).
        let mut lured = record;
        assert_eq!(
            lured.goblin(acp::ROLANBERRY_FIELDS, "Goblin Leecher", 14),
            Some(acp::GREASY_GOBLIN_JUICE)
        );
        let mut missed = record;
        assert_eq!(
            missed.goblin(acp::ROLANBERRY_FIELDS, "Goblin Leecher", 15),
            None
        );
        // Not in a city, not a monster of another kind.
        assert_eq!(missed.goblin(acp::LOWER_JEUNO, "Goblin Leecher", 0), None);
        assert_eq!(missed.goblin(acp::ROLANBERRY_FIELDS, "Berry Grub", 0), None);
    }
}
