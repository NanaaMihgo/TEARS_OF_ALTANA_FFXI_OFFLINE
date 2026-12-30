//! A mission's fight in an arena (`crate::arenas`), from the way in to the
//! way out: the character starts at the arena's own start, the fight begins
//! as they near its monsters, the scenes the owned install holds for its
//! entry and its win are named for the presentation, and the circle inside
//! the arena leads out. The orb battlefields (`bcnm_actions`) share the
//! start, the circle and the scenes.
use super::*;
use crate::arenas;
use crate::battle_group::Formation;

/// The wait before a mission's fight (`State::arena_wait`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Waiting {
    pub formation: u32,
    /// The fight begins within this many yalms of a monster.
    pub wake: f32,
}

/// The open formation's room as a tick settles it: what its end needs.
#[derive(Clone, Copy, Debug)]
pub(super) struct Room {
    formation: u32,
    seconds: i32,
    won: bool,
}

impl Room {
    pub(super) fn open(state: &State) -> Result<Option<Self>, String> {
        let group = state.battle_group;
        if !group.room_transport() {
            return Ok(None);
        }
        let won = state.health.hp > 0
            && state
                .formation_focus()?
                .is_some_and(|r| r.outcome == crate::practice::Outcome::Won);
        Ok(group.formation_id().map(|formation| Self {
            formation,
            seconds: (group.elapsed_ticks() / 60) as i32,
            won,
        }))
    }
    /// The win's scene, named as the fight closes.
    pub(super) fn win_scene(self, state: &mut State) {
        let Some(index) = arenas::mission_of(self.formation)
            .and_then(|m| m.win)
            .filter(|_| self.won)
        else {
            return;
        };
        win_scene(state, index, self.seconds);
    }
}

/// Name owned event `event` of the loaded area for the presentation.
fn scene(state: &mut State, event: u16, params: [i32; 8]) {
    if let Some(zone) = state.area.as_ref().map(|a| a.binding().area_ordinal) {
        let serial = state.maw_event.map_or(1, |(_, _, s, _)| s + 1);
        state.maw_event = Some((zone, event, serial, Some(params)));
    }
}

/// The win scene of fight `index`, won in `seconds` where the character is.
pub(super) fn win_scene(state: &mut State, index: i32, seconds: i32) {
    let Some(zone) = state.area.as_ref().map(|a| a.binding().area_ordinal) else {
        return;
    };
    let arena = arenas::arena(zone, state.player.position);
    let party = 1 + state.career.party().members().count() as i32;
    let params = arenas::win_params(zone, index, arena, seconds, party);
    scene(state, arenas::WIN, params);
}

/// The entry scene of fight `index`.
pub(super) fn enter_scene(state: &mut State, index: i32) {
    scene(state, arenas::ENTRY, arenas::entry_params(index));
}

/// The entry scene of a mission formation, if it has one.
pub(super) fn entry_scene(state: &mut State, formation: &Formation) {
    if let Some(index) = arenas::mission_of(formation.reference.id).and_then(|m| m.entry) {
        enter_scene(state, index);
    }
}

#[cfg(test)]
thread_local! {
    /// For the tests that use a mission's formation as any linked group and
    /// need their character's whole level.
    pub(super) static UNCAPPED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The level cap of the mission's fight the character is in (0: none).
pub(super) fn level_cap(state: &State) -> u8 {
    #[cfg(test)]
    if UNCAPPED.get() {
        return 0;
    }
    state
        .arena_wait
        .map(|w| w.formation)
        .or_else(|| {
            state
                .battle_group
                .active()
                .then(|| state.battle_group.formation_id())
                .flatten()
        })
        .and_then(arenas::mission_of)
        .map_or(0, |m| m.cap)
}

/// The fight of an arena waits until the character is near one of its
/// monsters (and is not in the middle of something).
pub(super) fn tick(state: &mut State) -> Result<(), String> {
    place_borrowed(state);
    let Some(wait) = state.arena_wait else {
        return Ok(());
    };
    if state.health.hp == 0 {
        go_back(state);
        return Ok(());
    }
    let formation = crate::battle_group::builtin()?.current(wait.formation)?;
    let at = state.player.position;
    let near = state.area.as_ref().is_some_and(|area| {
        formation.members.iter().any(|id| {
            state.npc_visible(*id)
                && area
                    .actor(*id)
                    .is_some_and(|a| a.home.distance(at) <= wait.wake)
        })
    });
    if near && state.lifecycle_blocker(true).is_none() {
        begin(state)?;
    }
    Ok(())
}

/// The waiting fight begins where the character stands.
pub(super) fn begin(state: &mut State) -> Result<(), String> {
    let Some(wait) = state.arena_wait.take() else {
        return Ok(());
    };
    let formation = crate::battle_group::builtin()?.current(wait.formation)?;
    state.begin_formation(formation, false)
}

/// Back to the arena's entrance, whatever was open.
fn go_back(state: &mut State) {
    state.arena_wait = None;
    let Some(position) = state.battlefield_return_pose() else {
        return;
    };
    state.move_battlefield_player(position, position + Vec3::Z);
}

/// The way out the character stands at, open during a fight too.
pub(super) fn way_out(state: &State) -> Option<u32> {
    let at = state.player.position;
    state
        .npcs
        .iter()
        .filter(|npc| {
            leads_out(state, npc.id)
                && state.npc_visible(npc.id)
                && Conversation::near(&state.collision, at, npc)
        })
        .min_by(|a, b| {
            let far = |n: &Npc| n.position.distance_squared(at);
            far(a).total_cmp(&far(b))
        })
        .map(|npc| npc.id)
}

/// Whether the solo trial that borrows an arena's circle runs: it has its own
/// place for the circle and its own way out.
fn in_trial(state: &State) -> bool {
    state.stars.inside() || state.puppetmaster_instance.active()
}

/// The circle a solo trial borrows (`limit_break::stars::world`), if `id` is.
fn borrowed(state: &State, id: u32) -> bool {
    state
        .area
        .as_ref()
        .and_then(|a| crate::limit_break::stars::world::for_scene(a.binding().scene))
        .is_some_and(|a| a.exit == id)
}

/// A borrowed circle stands in its own arena while no trial runs.
fn place_borrowed(state: &mut State) {
    let trial = in_trial(state);
    let Some(area) = state.area.clone() else {
        return;
    };
    let zone = area.binding().area_ordinal;
    for (_, id, _, place) in arenas::EXITS.iter().filter(|e| e.0 == zone) {
        if !borrowed(state, *id) {
            continue;
        }
        let Some(actor) = area.actor(*id) else {
            continue;
        };
        let own = Vec3::from(*place);
        let floor = state.collision.ground(own.xz(), own.y + 2.);
        let at = match floor {
            Some(g) if !trial => Vec3::new(own.x, g.height, own.z),
            _ => area.standing(actor),
        };
        if let Some(npc) = state.npcs.iter_mut().find(|n| n.id == *id) {
            npc.position = at;
        }
    }
}

impl State {
    /// Whether a borrowed circle shows: in its trial, and in its own arena.
    pub(super) fn borrowed_circle_shows(&self, id: u32) -> bool {
        in_trial(self)
            || self.npcs.iter().any(|n| {
                n.id == id
                    && arenas::EXITS
                        .iter()
                        .any(|e| e.1 == id && Vec3::from(e.3).distance(n.position) < 3.)
            })
    }
}

fn leads_out(state: &State, actor: u32) -> bool {
    let Some(zone) = state.area.as_ref().map(|a| a.binding().area_ordinal) else {
        return false;
    };
    let open = state
        .arena_wait
        .map(|w| w.formation)
        .or_else(|| state.battle_group.formation_id())
        .and_then(|id| crate::battle_group::builtin().ok()?.current(id).ok())
        .is_some_and(|f| f.room_transport && f.trigger == actor);
    open || arenas::is_exit(zone, actor) && !(borrowed(state, actor) && in_trial(state))
}

/// Examine the circle inside an arena, or, in a fight in no arena of its own,
/// the way in: whether to run away (the owned event asks). `true` when
/// `actor` is one.
pub(super) fn talk(state: &mut State, actor: u32) -> bool {
    if !leads_out(state, actor) {
        return false;
    }
    scene(state, arenas::LEAVE, [0; 8]);
    super::event_answer_actions::expect(
        state,
        actor,
        crate::event_answer::Keeps::Is(arenas::RUN_AWAY),
        crate::event_answer::Otherwise::LeaveArena,
    );
    true
}

/// Run away: the open fight is lost and the character is at the entrance.
pub(super) fn leave(state: &mut State) {
    if state.battle_group.active() {
        // The tick settles it as every other loss, and carries them back.
        if let Some(round) = state.practice.as_mut() {
            round.finish(crate::practice::Outcome::Stopped);
            round.notice = "You ran away from the battlefield.";
        }
        state.auto_attack = None;
        state.magic.interrupt();
        state.real_magic.interrupt();
    } else if !bcnm_actions::run_away(state) {
        go_back(state);
    }
}

impl State {
    /// Whether monster `id` stands in the arena the character prepares in.
    pub(super) fn waits_in_arena(&self, id: u32) -> bool {
        self.arena_wait
            .and_then(|w| {
                crate::battle_group::builtin()
                    .ok()?
                    .current(w.formation)
                    .ok()
            })
            .is_some_and(|f| {
                f.members.contains(&id)
                    && f.second_phase != Some(id)
                    && !f
                        .reinforcements
                        .as_ref()
                        .is_some_and(|w| w.actors.contains(&id))
            })
    }

    /// The start of an arena fight with monsters at `spots`, and what the
    /// character faces there: `None` where the arena's start has no floor on
    /// this collision (or the fight is in no arena).
    pub(super) fn arena_start_at(&self, spots: &[Vec3]) -> Option<(Vec3, Vec3)> {
        let area = self.area.as_ref()?;
        let bodies = self.area_motion.bodies(area);
        arenas::place(&self.collision, area.binding().area_ordinal, spots, |p| {
            bodies.iter().any(|b| b.blocks(p))
        })
    }

    /// [`Self::arena_start_at`] for a mission formation, or a clear spot
    /// ([`arenas::ring`]).
    pub(super) fn arena_start(&self, formation: &Formation) -> Option<(Vec3, Vec3)> {
        if !formation.room_transport {
            return None;
        }
        self.battlefield_return_pose()?;
        let area = self.area.as_ref()?;
        let spots = formation
            .members
            .iter()
            .map(|id| area.actor(*id).map(|a| a.home))
            .collect::<Option<Vec<_>>>()?;
        self.arena_start_at(&spots).or_else(|| {
            let bodies = self.area_motion.bodies(area);
            arenas::ring(&self.collision, formation.area, &spots, |p| {
                bodies.iter().any(|b| b.blocks(p))
            })
        })
    }

    /// Set the character down at the arena's start; the fight waits.
    pub(super) fn wait_in_arena(
        &mut self,
        formation: &'static Formation,
        pose: Vec3,
        face: Vec3,
    ) -> Result<(), String> {
        self.prepare_formation(formation)?;
        let area = self.area.clone().ok_or("No arena is loaded")?;
        let nearest = formation
            .members
            .iter()
            .filter_map(|id| area.actor(*id))
            .map(|a| a.home.distance(pose))
            .fold(f32::MAX, f32::min);
        self.arena_wait = Some(Waiting {
            formation: formation.reference.id,
            wake: arenas::WAKE.min(nearest - 4.),
        });
        self.enter_arena(formation, pose, face);
        bcnm_actions::settle_level_cap(self);
        self.announce_battlefield();
        Ok(())
    }

    /// Set the character down in an arena. TP is lost, except in the missions
    /// whose own rules keep it.
    fn enter_arena(&mut self, formation: &Formation, pose: Vec3, face: Vec3) {
        let tactical = self.tactical;
        self.move_battlefield_player(pose, face);
        if formation.optional_fountain
            || formation.optional_lightbringer
            || formation.optional_rank_ten
        {
            self.tactical = tactical;
        }
    }

    /// The battle log's line on entering a mission's fight.
    fn announce_battlefield(&mut self) {
        let event = if let Some(mission) = self.finale.active() {
            crate::battle::Kind::FinaleEvent {
                mission,
                complete: false,
            }
        } else if let Some(mission) = self.rank_seven.active() {
            crate::battle::Kind::RankSevenEvent {
                mission,
                complete: false,
            }
        } else if let Some(mission) = self.royal_mission.active() {
            crate::battle::Kind::RoyalMissionEvent {
                mission,
                complete: false,
            }
        } else if let Some(mission) = self.nation_mission.active() {
            crate::battle::Kind::NationMissionInvestigated(mission)
        } else {
            // Gate N3: a Bastok or Windurst battlefield step.
            crate::battle::Kind::LimitBreakEvent(
                "Battlefield entered: defeat the mission's foe before time runs out.",
            )
        };
        self.battle.push(self.clock.ticks(), event);
    }

    /// The later nations' opponents stand up, whatever was left of them.
    fn prepare_formation(&mut self, formation: &'static Formation) -> Result<(), String> {
        if formation.optional_nations {
            let area = self.area.clone().expect("battlefield area checked");
            for id in &formation.members {
                let actor = area.actor(*id).expect("battlefield members checked");
                self.area_combat.prepare_trial_actor(*id)?;

                self.area_motion.prepare_trial_actor(actor)?;
                if let Some(npc) = self.npcs.iter_mut().find(|n| n.id == *id) {
                    npc.position = actor.home;
                }
            }
        }
        Ok(())
    }

    /// Begin a mission formation's fight. `place`: set the character down
    /// beside its monsters first (an arena without a start of its own, or a
    /// fight in the open), and say so.
    pub(super) fn begin_formation(
        &mut self,
        formation: &'static Formation,
        place: bool,
    ) -> Result<(), String> {
        self.prepare_formation(formation)?;
        let primary = crate::practice::Round::for_career(
            crate::practice::Opponent::Area(formation.members[0]),
            self.health.hp,
            self.career,
        )
        .expect("validated formation");
        let group = crate::battle_group::Group::begin(formation, primary, self.career)
            .expect("validated formation members");
        if place && formation.room_transport {
            let destination = self
                .battlefield_destination(formation)
                .expect("entry placement preflighted");
            let face = self
                .area
                .as_ref()
                .unwrap()
                .actor(formation.members[0])
                .unwrap()
                .home;
            self.enter_arena(formation, destination, face);
        }
        if formation.optional_nations {
            // Mission ownership and the current attempt were preflighted;
            // these encounters do not mutate San d'Oria's mission state.
        } else if formation.reference.id == 1 {
            self.nation_mission.enter_rescue();
        } else if formation.reference.id == crate::nation_mission::shadow_lord::FORMATION {
            self.nation_mission.enter_shadow_battle();
            self.battle.push(
                self.clock.ticks(),
                crate::battle::Kind::BossBarrier(primary.barrier()),
            );
        } else if formation.reference.id == crate::nation_mission::feiyin::FORMATION {
            self.nation_mission.enter_feiyin_battle();
        } else if matches!(
            formation.reference.id,
            crate::nation_mission::royal::ROSE_FORMATION
                | crate::nation_mission::royal::TOMB_FORMATION
        ) {
            assert!(self
                .royal_mission
                .enter_battle(formation.area, formation.trigger));
        } else if matches!(
            formation.reference.id,
            crate::nation_mission::rank_seven::MARAUDER_FORMATION
                | crate::nation_mission::rank_seven::SECRET_FORMATION
        ) {
            assert!(self
                .rank_seven
                .enter_battle(formation.area, formation.trigger));
            if formation.reference.id == crate::nation_mission::rank_seven::MARAUDER_FORMATION {
                assert!(self.marauder.begin(
                    self.rank_seven,
                    formation.scene,
                    formation.members[0]
                ));
            } else {
                assert!(self.secret_weapon.begin(self.rank_seven));
                self.battle.push(
                    self.clock.ticks(),
                    crate::battle::Kind::SecretWeapon(
                        crate::nation_mission::rank_seven::secret::Event::CallWyvern,
                    ),
                );
            }
        } else if formation.reference.id == crate::nation_mission::finale::fountain::FORMATION {
            assert!(self.finale.enter_battle(formation.area, formation.trigger));
            assert!(self.fountain.begin(self.finale, formation.scene));
        } else if formation.optional_lightbringer {
            assert!(self.finale.enter_battle(formation.area, formation.trigger));
            assert!(self.lightbringer.begin(self.finale, formation.scene));
        } else if formation.optional_rank_ten {
            assert!(self.finale.enter_battle(formation.area, formation.trigger));
        } else {
            self.nation_mission.enter_journey_battle();
        }
        self.area_motion.admit_room(
            formation,
            self.area.as_deref().expect("validated battlefield area"),
        )?;
        self.battle_magic = crate::battle_magic::State::begin(group, primary)?;
        self.battle_group = group;
        self.practice = Some(primary);
        self.conversation.close();
        self.health.resting = None;
        if place
            && !formation.optional_fountain
            && !formation.optional_lightbringer
            && !formation.optional_rank_ten
        {
            self.tactical.clear();
        }
        if place
            || self
                .selected_target
                .is_none_or(|t| !formation.members.contains(&t))
        {
            self.selected_target = Some(primary.opponent.npc_id());
        }
        self.auto_attack = None;
        // The monsters are in the fight from now on, also in a save.
        let rounds = self.battle_group.rounds(self.practice);
        self.area_motion
            .resolve_participants(self.area.as_deref(), &self.area_combat, &rounds);
        if place {
            self.announce_battlefield();
        }
        Ok(())
    }
}
