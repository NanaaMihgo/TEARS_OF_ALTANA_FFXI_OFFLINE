//! A Crystalline Prophecy in play (`crate::acp`): the arrivals (Lower
//! Jeuno, Fei'Yin, the Hall of the Gods, Lower Delkfutt's Tower), the ???
//! of Qufim Island and of the three fields and the Seed Afterglows of
//! Fei'Yin (undrawn markers at their retail spots), the fields' Goblins and
//! their lures, the Seed Mandragoras' confrontation and Qu'Bia Arena's Seed
//! battlefield (staged as an orb battlefield, `bcnm_actions`).
use super::*;
use crate::acp::{self, Examined, Fight, Foe, Touched};
use crate::battle::Kind;

/// The line's ??? (and Seed Afterglows) of `zone` where their spot stands
/// on this collision.
pub(super) fn markers(collision: &CollisionWorld, zone: u16) -> Vec<Npc> {
    let mut spots: Vec<(u32, &str, [f32; 3])> = Vec::new();
    if zone == acp::QUFIM_ISLAND {
        spots.push((acp::QUFIM_QM, "???", acp::QUFIM_QM_AT));
    }
    if let Some(f) = acp::field(zone) {
        spots.push((f.qm, "???", f.qm_at));
    }
    if zone == acp::FEIYIN {
        for (id, at) in acp::AFTERGLOWS {
            spots.push((id, "Seed Afterglow", at));
        }
    }
    spots
        .into_iter()
        .filter_map(|(id, name, at)| {
            let at = Vec3::new(at[0], -at[1], at[2]);
            collision
                .ground(Vec2::new(at.x, at.z), at.y + 2.)
                .filter(|g| (g.height - at.y).abs() <= 2.)
                .map(|g| Npc {
                    id,
                    name: name.into(),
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

fn zone(state: &State) -> Option<u16> {
    state.area.as_ref().map(|a| a.binding().area_ordinal)
}

/// Arriving in an area from `from` (when known): the line's arrival
/// scenes. `true` when one played.
fn arrive_from(state: &mut State, from: Option<u16>) -> bool {
    let Some(zone) = zone(state) else {
        return false;
    };
    let level = crate::melee_skills::career_level(state.career);
    let Some(((zone, event), done)) = state.acp.arrive(zone, from, level) else {
        return false;
    };
    let serial = state.maw_event.map_or(1, |(_, _, s, _)| s + 1);
    state.maw_event = Some((zone, event, serial, None));
    line(state, acp::completed_line(done));
    true
}

/// Arriving in an area (any way in, a restore too): the session's fight
/// and glow end; Lower Jeuno's and Fei'Yin's scenes.
pub(super) fn arrive(state: &mut State) {
    state.acp_fight = None;
    state.acp_glow = Default::default();
    arrive_from(state, None);
}

/// Examine `actor`: one of the line's ???, a Seed Afterglow or the Burning
/// Circle. `true` when it answered.
pub(super) fn talk(state: &mut State, actor: u32) -> bool {
    let Some(zone) = zone(state) else {
        return false;
    };
    if !acp::actor(zone, actor) {
        return false;
    }
    if zone == acp::FEIYIN {
        return touch(state, actor);
    }
    // While a fight of the line is on, its ??? and circle wait.
    if state.acp_fight.is_some() {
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
        Examined::Confronts => {
            if super::bcnm_actions::busy(state) {
                line(state, acp::text::BUSY);
                return true;
            }
            state.acp_fight = Some(Fight::new(Foe::Mandragoras));
            line(state, acp::text::MANDRAGORAS);
            true
        }
        Examined::Enters => enter(state, record),
        Examined::Nothing => false,
    }
}

/// The Seed battlefield entered at the Burning Circle: the Mark is spent,
/// the character carried in beside the four Seed beastmen.
fn enter(state: &mut State, mut record: acp::Record) -> bool {
    if super::bcnm_actions::busy(state) {
        line(state, acp::text::BUSY);
        return true;
    }
    let spots: Vec<Vec3> = Foe::Beastmen
        .ids()
        .iter()
        .filter_map(|id| crate::quest_spawns::spawn(*id).map(|s| s.at))
        .collect();
    let Some((pose, centre)) =
        super::bcnm_actions::arena_pose_at(state, &spots, Foe::Beastmen.ids())
    else {
        line(state, acp::text::NO_FLOOR);
        return true;
    };
    if !record.enter() {
        return false;
    }
    state.acp = record;
    state.acp_fight = Some(Fight::new(Foe::Beastmen));
    state.move_battlefield_player(pose, centre);
    line(state, acp::text::ENTERED);
    true
}

/// Touch Seed Afterglow `actor` of Fei'Yin.
fn touch(state: &mut State, actor: u32) -> bool {
    let mut record = state.acp;
    let mut glow = state.acp_glow;
    let touched = record.touch(&mut glow, actor);
    state.acp = record;
    state.acp_glow = glow;
    match touched {
        Touched::Lit(1) => line(state, acp::text::FACET),
        Touched::Lit(_) => line(state, acp::text::FACETS),
        Touched::Marked => {
            super::quest_log_actions::play_with(state, acp::MARKED.0, actor, acp::MARKED.1, [0; 8]);
            line(state, acp::obtained_line(acp::MARK_OF_SEED));
        }
        Touched::Faded => line(state, acp::text::FADING),
        Touched::Shimmers => return false,
    }
    true
}

/// Whether the line's quest monster `id` is up: a called field Goblin
/// still wanted, or a monster of the open fight not yet defeated.
pub(super) fn up(state: &State, id: u32) -> bool {
    if Foe::of(id).is_some() {
        return state
            .acp_fight
            .is_some_and(|f| f.up(id) && state.acp.wants_fight(f.foe));
    }
    state.acp_called == Some(id) && state.acp.wants(id)
}

/// A defeated monster: one of the open fight's counts (the last wins it);
/// a field's Goblin gives its Seedspall; a Goblin of a field may drop the
/// field's lure.
pub(super) fn defeated(state: &mut State, id: u32) {
    if let Some(mut fight) = state.acp_fight.filter(|f| f.up(id)) {
        fight.defeat(id);
        state.acp_fight = Some(fight);
        if fight.won {
            let mut record = state.acp;
            let done = record.won(fight.foe);
            state.acp = record;
            match (fight.foe, done) {
                (Foe::Mandragoras, _) => line(state, acp::text::MANDRAGORAS_WON),
                (Foe::Beastmen, Some(mission)) => line(state, acp::completed_line(mission)),
                (Foe::Beastmen, None) => {}
            }
        }
        return;
    }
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

/// One host tick: the open fight's clock and the character's fall lose
/// it; the Mark of Seed's glow fades.
pub(super) fn tick(state: &mut State) {
    if let Some(mut fight) = state.acp_fight.filter(|f| !f.ended) {
        let fell = state.health.hp == 0;
        let timed_out = fight.tick();
        if fell || timed_out {
            fight.lose();
            line(
                state,
                match fight.foe {
                    Foe::Mandragoras => acp::text::MANDRAGORAS_LOST,
                    Foe::Beastmen => acp::text::BEASTMEN_LOST,
                },
            );
        }
        state.acp_fight = Some(fight);
    }
    if state.acp_glow.tick() {
        line(state, acp::text::FADED);
    }
}

impl Authority {
    /// The line's arrival scenes that ask which area was left (the Hall of
    /// the Gods from Ro'Maeve, Lower Delkfutt's Tower from Qufim Island).
    /// `true` when one played.
    pub fn acp_arrival(&mut self, from: Option<u16>) -> bool {
        arrive_from(self.state.as_mut(), from)
    }

    /// An ended fight of the line closes once nothing fights: its monsters
    /// leave (the area's quest monsters are dismissed) and, after the Seed
    /// battlefield, a standing character is carried back to the area's
    /// entrance.
    pub(super) fn settle_acp_fight(&mut self) {
        let state = self.state.as_ref();
        let Some(fight) = state.acp_fight else {
            return;
        };
        if !fight.ended || super::bcnm_actions::fighting(state) || state.conversation.is_open() {
            return;
        }
        if self.dismiss_quest_spawns().is_err() {
            return;
        }
        let state = self.state.as_mut();
        state.acp_fight = None;
        if fight.foe != Foe::Beastmen || state.health.hp == 0 {
            return;
        }
        if let Some(position) = state.battlefield_return_pose() {
            let face = state
                .area
                .as_ref()
                .and_then(|a| a.actor(acp::BURNING_CIRCLE))
                .map_or(position + Vec3::Z, |a| a.home);
            state.move_battlefield_player(position, face);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::authority::Authority;
    use crate::collision::CollisionWorld;
    use glam::{Vec2, Vec3};

    /// A host in `zone` whose floor is a square of half-width `half` at the
    /// height of each of `floors` (engine frame), the character at `spawn`.
    fn host_on(zone: u16, floors: &[Vec3], half: f32, spawn: Vec3) -> Authority {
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
                spawn,
            )
            .unwrap(),
        );
        let mut triangles = Vec::new();
        for f in floors {
            let (x, y, z, d) = (f.x, f.y, f.z, half);
            triangles.push([[x - d, y, z - d], [x + d, y, z + d], [x + d, y, z - d]]);
            triangles.push([[x - d, y, z - d], [x - d, y, z + d], [x + d, y, z + d]]);
        }
        Authority::new_area(
            CollisionWorld::new(triangles),
            Vec2::new(spawn.x, spawn.z),
            scene,
            area,
        )
        .unwrap()
    }

    /// A host in `zone` standing by its ??? (engine frame), on a floor at
    /// the ???'s height; Fei'Yin with a floor under each Seed Afterglow;
    /// Qu'Bia Arena on a floor at the Seed battlefield's height.
    fn host(zone: u16) -> Authority {
        let engine = |a: [f32; 3]| Vec3::new(a[0], -a[1], a[2]);
        if zone == acp::FEIYIN {
            let floors: Vec<Vec3> = acp::AFTERGLOWS.iter().map(|(_, a)| engine(*a)).collect();
            return host_on(zone, &floors, 4., floors[0] + Vec3::new(0., 0., 2.));
        }
        if zone == acp::QUBIA_ARENA {
            let at = Vec3::new(-400., 202.125, 380.);
            return host_on(zone, &[at], 200., at);
        }
        let qm = if zone == acp::QUFIM_ISLAND {
            Some(acp::QUFIM_QM_AT)
        } else {
            acp::field(zone).map(|f| f.qm_at)
        };
        let at = qm.map_or(Vec3::ZERO, engine);
        // The entry stands clear of the Seed Mandragoras beside the ???.
        host_on(zone, &[at], 200., at + Vec3::new(0., 0., -6.))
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

    fn shows(h: &Authority, event: (u16, u16)) {
        let cue = h.state.resident_talk.unwrap();
        assert_eq!(cue.zone, event.0);
        assert_eq!(
            cue.show,
            crate::lsb_talk::Show::Event {
                event: event.1,
                params: [0; 8]
            }
        );
    }

    /// A record walked to `mission` the way the line goes (no key item but
    /// the lures).
    fn at(mission: u8) -> acp::Record {
        let mut r = acp::Record::default();
        r.arrive(acp::LOWER_JEUNO, None, 10);
        r.examine(acp::QUFIM_ISLAND, acp::QUFIM_QM, true);
        for f in acp::FIELDS {
            r.goblin(f.zone, "Goblin Digger", 0);
            r.defeated(f.monster);
        }
        r.examine(acp::QUFIM_ISLAND, acp::QUFIM_QM, false);
        if mission > acp::GATHERER_OF_LIGHT_II {
            r.won(acp::Foe::Mandragoras);
            r.examine(acp::QUFIM_ISLAND, acp::QUFIM_QM, false);
            r.arrive(acp::FEIYIN, None, 50);
        }
        if mission > acp::THOSE_WHO_LURK_II {
            let mut glow = acp::Glow::default();
            for (id, _) in acp::AFTERGLOWS {
                r.touch(&mut glow, id);
            }
            r.examine(acp::QUBIA_ARENA, acp::BURNING_CIRCLE, false);
        }
        assert_eq!(r.mission(), mission);
        r
    }

    #[test]
    fn the_line_walks_from_lower_jeuno_to_banishing_the_echo() {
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
        assert_eq!(cue.actor, qm);
        shows(&qufim, acp::ECHO_AWAKENS);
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
        shows(&qufim, acp::GATHERER);
        assert_eq!(qufim.state.acp.mission(), acp::GATHERER_OF_LIGHT_II);
        assert!(!qufim.state.acp.has_key(acp::SEEDSPALL_ROSEUM));

        // Gatherer of Light (II): the ??? calls the five Seed Mandragoras
        // (once while they stand); their fall, then the ???, plays 34.
        let serial = qufim.state.resident_talk.unwrap().serial;
        assert!(talk(qufim.state.as_mut(), qm));
        assert_eq!(
            qufim.state.acp_fight,
            Some(acp::Fight::new(acp::Foe::Mandragoras))
        );
        assert!(!talk(qufim.state.as_mut(), qm));
        assert_eq!(qufim.state.resident_talk.unwrap().serial, serial);
        qufim.summon_quest_spawns().unwrap();
        for m in acp::MANDRAGORAS {
            assert!(qufim.state.quest_spawn_present(m), "{m:#010x}");
            assert!(up(&qufim.state, m));
        }
        for m in acp::MANDRAGORAS {
            assert!(!qufim.state.acp.mandragoras_defeated());
            defeated(qufim.state.as_mut(), m);
            assert!(!up(&qufim.state, m));
        }
        assert!(qufim.state.acp.mandragoras_defeated());
        assert!(qufim.state.acp_fight.is_some_and(|f| f.won));
        // The record keeps their fall.
        assert_eq!(qufim.checkpoint().acp, qufim.state.acp);
        qufim.settle_acp_fight();
        assert!(qufim.state.acp_fight.is_none());
        assert!(acp::MANDRAGORAS
            .iter()
            .all(|m| !qufim.state.quest_spawn_present(*m)));
        assert!(talk(qufim.state.as_mut(), qm));
        shows(&qufim, acp::CONFRONTED);
        let record = qufim.state.acp;
        assert_eq!(record.mission(), acp::THOSE_WHO_LURK_I);
        assert!(!talk(qufim.state.as_mut(), qm));

        // Those Who Lurk in Shadows (I): arriving in Fei'Yin plays 29.
        let mut feiyin = arrive_in(acp::FEIYIN, record, 50);
        assert_eq!(
            feiyin.state.maw_event.map(|e| (e.0, e.1)),
            Some(acp::LURKERS)
        );
        assert_eq!(feiyin.state.acp.mission(), acp::THOSE_WHO_LURK_II);

        // (II): the nine Seed Afterglows give the Mark of Seed (28).
        for (i, (id, _)) in acp::AFTERGLOWS.iter().enumerate() {
            assert!(feiyin.state.npcs.iter().any(|n| n.id == *id), "{id:#010x}");
            assert!(talk(feiyin.state.as_mut(), *id));
            if i < 8 {
                assert_eq!(feiyin.state.acp_glow.lit(), i as u32 + 1);
                // A lit Afterglow answers nothing more.
                assert!(!talk(feiyin.state.as_mut(), *id));
            }
        }
        shows(&feiyin, acp::MARKED);
        assert!(feiyin.state.acp.has_key(acp::MARK_OF_SEED));
        assert!(!talk(feiyin.state.as_mut(), acp::AFTERGLOWS[0].0));
        let record = feiyin.state.acp;

        // Qu'Bia Arena's Burning Circle plays 5 with the Mark...
        let mut qubia = arrive_in(acp::QUBIA_ARENA, record, 50);
        let start = qubia.state.player.position;
        assert!(talk(qubia.state.as_mut(), acp::BURNING_CIRCLE));
        shows(&qubia, acp::CIRCLE);
        assert_eq!(qubia.state.acp.mission(), acp::THOSE_WHO_LURK_III);
        assert!(qubia.state.acp.has_key(acp::MARK_OF_SEED));
        // ... (III): then spends it and carries the character in.
        assert!(talk(qubia.state.as_mut(), acp::BURNING_CIRCLE));
        assert!(!qubia.state.acp.has_key(acp::MARK_OF_SEED));
        assert_eq!(
            qubia.state.acp_fight,
            Some(acp::Fight::new(acp::Foe::Beastmen))
        );
        let centre = Vec3::new(-400., 202.125, 396.);
        assert!(qubia.state.player.position.distance(centre) < 14.);
        assert_ne!(qubia.state.player.position, start);
        // Nothing more answers while it is on; no orb fight opens.
        assert!(!talk(qubia.state.as_mut(), acp::BURNING_CIRCLE));
        assert!(super::super::bcnm_actions::busy(&qubia.state));
        qubia.summon_quest_spawns().unwrap();
        for m in acp::SEED_BEASTMEN {
            assert!(qubia.state.quest_spawn_present(m), "{m:#010x}");
        }
        for m in acp::SEED_BEASTMEN {
            assert_eq!(qubia.state.acp.mission(), acp::THOSE_WHO_LURK_III);
            defeated(qubia.state.as_mut(), m);
        }
        assert_eq!(qubia.state.acp.mission(), acp::REMEMBER_ME);
        // It closes and carries the character back to the entrance.
        qubia.settle_acp_fight();
        assert!(qubia.state.acp_fight.is_none());
        assert!(acp::SEED_BEASTMEN
            .iter()
            .all(|m| !qubia.state.quest_spawn_present(*m)));
        assert!(qubia.state.player.position.distance(start) < 3.);
        let record = qubia.state.acp;

        // Remember Me in Your Dreams: the Hall of the Gods, from Ro'Maeve.
        let mut hall = arrive_in(acp::HALL_OF_THE_GODS, record, 50);
        assert_eq!(hall.state.maw_event, None);
        assert!(!hall.acp_arrival(Some(acp::QUFIM_ISLAND)));
        assert!(hall.acp_arrival(Some(acp::RO_MAEVE)));
        assert_eq!(hall.state.maw_event.map(|e| (e.0, e.1)), Some(acp::DREAMS));
        let record = hall.state.acp;
        assert_eq!(record.mission(), acp::BORN_OF_HER_NIGHTMARES);

        // Born of Her Nightmares: Lower Delkfutt's Tower, from Qufim Island.
        let mut tower = arrive_in(acp::LOWER_DELKFUTTS_TOWER, record, 50);
        assert!(!tower.acp_arrival(Some(acp::RO_MAEVE)));
        assert!(tower.acp_arrival(Some(acp::QUFIM_ISLAND)));
        assert_eq!(
            tower.state.maw_event.map(|e| (e.0, e.1)),
            Some(acp::NIGHTMARES)
        );
        assert_eq!(tower.state.acp.mission(), acp::BANISHING_THE_ECHO);
        // The line stops there: nothing more plays.
        assert!(!tower.acp_arrival(Some(acp::QUFIM_ISLAND)));
        // The record rides the checkpoint.
        let checkpoint = tower.checkpoint();
        assert_eq!(checkpoint.acp, tower.state.acp);
    }

    /// The Seed Mandragoras' fight is lost when its 30 minutes run out (the
    /// ??? calls them again); the Seed battlefield's loss leaves the Mark
    /// spent and the mission where it was.
    #[test]
    fn a_lost_fight_is_fought_again() {
        let mut qufim = arrive_in(acp::QUFIM_ISLAND, at(acp::GATHERER_OF_LIGHT_II), 50);
        assert!(talk(qufim.state.as_mut(), acp::QUFIM_QM));
        qufim.summon_quest_spawns().unwrap();
        defeated(qufim.state.as_mut(), acp::MANDRAGORAS[0]);
        for _ in 0..acp::FIGHT_MINUTES * 3600 {
            tick(qufim.state.as_mut());
        }
        let fight = qufim.state.acp_fight.unwrap();
        assert!(fight.ended && !fight.won);
        assert!(!up(&qufim.state, acp::MANDRAGORAS[1]));
        defeated(qufim.state.as_mut(), acp::MANDRAGORAS[1]);
        assert!(!qufim.state.acp.mandragoras_defeated());
        qufim.settle_acp_fight();
        assert!(qufim.state.acp_fight.is_none());
        assert!(!qufim.state.quest_spawn_present(acp::MANDRAGORAS[1]));
        assert!(talk(qufim.state.as_mut(), acp::QUFIM_QM));
        assert!(qufim.state.acp_fight.is_some_and(|f| !f.ended));

        let mut qubia = arrive_in(acp::QUBIA_ARENA, at(acp::THOSE_WHO_LURK_III), 50);
        assert!(qubia.state.acp.has_key(acp::MARK_OF_SEED));
        let start = qubia.state.player.position;
        assert!(talk(qubia.state.as_mut(), acp::BURNING_CIRCLE));
        qubia.state.as_mut().health.hp = 0;
        tick(qubia.state.as_mut());
        assert!(qubia.state.acp_fight.is_some_and(|f| f.ended && !f.won));
        qubia.settle_acp_fight();
        assert!(qubia.state.acp_fight.is_none());
        // A fallen character takes its own way home.
        assert_ne!(qubia.state.player.position, start);
        assert_eq!(qubia.state.acp.mission(), acp::THOSE_WHO_LURK_III);
        assert!(!qubia.state.acp.has_key(acp::MARK_OF_SEED));
        qubia.state.as_mut().health.hp = 1;
        assert!(!talk(qubia.state.as_mut(), acp::BURNING_CIRCLE));
    }

    /// The Mark of Seed's glow fades 30 minutes after the first Afterglow:
    /// the facets are lost and nothing answers until the character comes
    /// back to Fei'Yin.
    #[test]
    fn the_afterglows_wait_for_a_new_arrival_once_the_glow_fades() {
        let mut feiyin = arrive_in(acp::FEIYIN, at(acp::THOSE_WHO_LURK_II), 50);
        let first = acp::AFTERGLOWS[0].0;
        assert!(talk(feiyin.state.as_mut(), first));
        for _ in 0..acp::GLOW_MINUTES * 3600 {
            tick(feiyin.state.as_mut());
        }
        assert!(feiyin.state.acp_glow.faded());
        assert!(talk(feiyin.state.as_mut(), acp::AFTERGLOWS[1].0));
        assert_eq!(feiyin.state.acp_glow.lit(), 0);
        let record = feiyin.state.acp;
        let mut back = arrive_in(acp::FEIYIN, record, 50);
        assert!(talk(back.state.as_mut(), first));
        assert_eq!(back.state.acp_glow.lit(), 1);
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
        record.arrive(acp::LOWER_JEUNO, None, 30);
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
