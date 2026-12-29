//! re802: the Windurst Crystal War quests at their actors
//! (`crate::crystal_war`): a talked-to resident or an examined marker plays
//! its owned event (the maw channel, `State::maw_event`) and shows its page;
//! the log in `State::wotg` moves on.
use super::*;

/// The markers of `zone` (the ???, the Sealed Entrances, the Acolyte
/// Hostel's lower door) where their spot stands on this collision.
pub(super) fn markers(collision: &CollisionWorld, zone: u16) -> Vec<Npc> {
    crate::crystal_war::markers(zone)
        .filter_map(|(row, at)| {
            let g = collision.ground(Vec2::new(at.x, at.z), at.y + 2.)?;
            ((g.height - at.y).abs() <= 2.).then(|| Npc {
                id: row.id,
                name: row.name.to_owned(),
                position: Vec3::new(at.x, g.height, at.z),
                pages: vec![crate::crystal_war::idle_page(row.actor).into()],
            })
        })
        .collect()
}

/// Whether field spawn `id` is a Crystal War quest monster that is up for
/// this log (re802: The Tigress Strikes' War Lynx, `quest:18`; re807: Claws
/// of the Griffon's Fingerfilcher Dradzad, a quest monster the ??? calls up,
/// `crate::quest_spawns`; re814: Galarhigg, called up while WotG mission
/// 7's battlefield is open).
pub(super) fn quest_spawn_up(state: &State, id: u32) -> bool {
    use crate::{crystal_war as cw, field_spawns::Condition, quest_spawns::Caller};
    // re842: an instance battle's monsters, while it is open.
    if let Some(up) = super::instance_actions::up(state, id) {
        return up;
    }
    // An orb battlefield's monsters, while its fight is open.
    if let Some(up) = super::bcnm_actions::up(state, id) {
        return up;
    }
    let log = state.wotg.quests();
    if let Some(s) = crate::quest_spawns::spawn(id) {
        return match s.caller {
            // re916: a monster fished up, until its defeat.
            Caller::Fished => state.fished.iter().any(|f| f.id == id),
            // A Moogle Kupo d'Etat's Cardians, while the confrontation wants
            // them.
            Caller::Moogle(_) => super::amk_actions::cardian_up(state, id),
            // A weapon-skill quest's monster, while its map is held.
            // A quest of several steps: while its defeat is the next step.
            // The Fanged One's old tiger, while the bones have called it.
            Caller::Quest(2, 31) => super::quest_log_actions::tiger_up(state),
            Caller::Quest(log, quest) => {
                state.quest_log.hunts(log, quest) || state.quest_log.chain_hunts(id).is_some()
            }
            // A Crystalline Prophecy's field Goblin, while its ??? has
            // called it and its Seedspall is wanted; a monster of its open
            // fight.
            Caller::Crystalline(_) => super::acp_actions::up(state, id),
            // A Shantotto Ascension's Cloister prime, while its
            // protocrystal has called it and its fall is wanted.
            Caller::Shantotto(_) => super::asa_actions::prime_up(state, id),
            // Rhapsodies of Vana'diel's Ophiotaurus, Siren or Cetus, while its ???
            // has called it and its fall is wanted.
            Caller::Rhapsodies(_) => super::rov_actions::up(state, id),
            // The Sky's notorious monsters, while called and standing.
            Caller::Sky => super::sky_actions::up(state, id),
            // The Sea's notorious monsters, while called and standing.
            Caller::Sea => super::sea_actions::up(state, id),
            // Abyssea's notorious monsters, while called and standing.
            Caller::Abyssea => super::abyssea_nm_actions::up(state, id),
            Caller::Field | Caller::Voidwalker => super::field_pop_actions::up(state, id),
            // An Assault mission's monsters, while it is under way.
            Caller::Assault(_) => super::assault_actions::up(state, id),
            // A Limbus sector's monsters, while its run is open.
            Caller::Limbus => super::limbus_actions::up(state, id),
            // A monster's pet, while its master's call holds.
            Caller::Pet => super::monster_pet_actions::up(state, id),
            // Dynamis's statues and called monsters, while the run stands
            // them.
            Caller::Dynamis => super::dynamis_actions::up(state, id),
            // Nyzul Isle's floor monsters, while the floor holds them.
            Caller::Nyzul => super::nyzul_actions::up(state, id),
            // The Pirate's Chart's three, until each has fallen.
            Caller::Chart => super::side_actions::chart_actions::up(state, id),
            // Garrison's attackers, once their group has come.
            Caller::Garrison => super::side_actions::garrison_actions::up(state, id),
            Caller::CrystalWar(cw::CLAWS_OF_THE_GRIFFON) => {
                id == cw::FINGERFILCHER_DRADZAD && log.dradzad_up()
            }
            Caller::CrystalWar(cw::WRATH_OF_THE_GRIFFON) => {
                id == cw::COBRACLAW_BUCHZVOTCH && log.cobraclaw_up()
            }
            // re870: Songbirds in a Snowstorm's Orcish Bloodletter, called
            // by the Compressed Snow's 27.
            Caller::CrystalWar(cw::SONGBIRDS_IN_A_SNOWSTORM) => {
                id == cw::ORCISH_BLOODLETTER && log.bloodletter_up()
            }
            // re847: The Price of Valor's Madthrasher Zradbodd, called by the
            // Underbrush's 205.
            Caller::CrystalWar(cw::THE_PRICE_OF_VALOR) => {
                id == cw::MADTHRASHER_ZRADBODD && log.madthrasher_up()
            }
            Caller::Wings(crate::wotg::PURPLE_THE_NEW_BLACK) => {
                id == crate::wotg::GALARHIGG
                    && state
                        .wotg
                        .galarhigg_up(&state.key_items, state.wings_field.is_some())
            }
            // re835: WotG mission 10's Cernunnos, while the Humus-rich
            // Earth's call holds (until his defeat).
            Caller::Wings(crate::wotg::DAUGHTER_OF_A_KNIGHT) => {
                id == crate::wotg::CERNUNNOS
                    && state.cernunnos == Some(false)
                    && state.wotg.cernunnos_wanted(&state.key_items)
            }
            // Seekers of Adoulin 4-3's.
            Caller::Adoulin(crate::soa::chapter_four::THE_GATES) => state.soa.gates_battle_wanted(),
            // WotG missions 46 and 51's battles in the Walk of Echoes.
            Caller::Wings(crate::wotg::WHEN_WILLS_COLLIDE | crate::wotg::MAIDEN_OF_THE_DUSK) => {
                state.wotg.epilogue_foe_up(id)
            }
            // re861: WotG mission 19's Count Halphas, while the second
            // pawprint's call holds (until his defeat).
            Caller::Wings(crate::wotg::BETRAYAL_AT_BEAUCEDINE) => {
                id == crate::wotg::COUNT_HALPHAS
                    && state.halphas == Some(false)
                    && state.wotg.halphas_wanted(&state.key_items)
            }
            _ => false,
        };
    }
    crate::field_spawns::spawn(id).is_some_and(|s| match s.condition {
        Condition::Quest(cw::THE_TIGRESS_STRIKES) => log.lynx_up(),
        _ => false,
    })
}

impl State {
    /// A field spawn is not up (`field_spawns::dormant`), unless it is a
    /// quest monster the character's quest has called. re807: an
    /// event-called quest monster (`quest_spawns`) is up only while called.
    pub(super) fn field_dormant(&self, id: u32) -> bool {
        (crate::field_spawns::dormant(id, self.clock) || self.called_only(id))
            && !quest_spawn_up(self, id)
    }
    /// re807: a called monster (`quest_spawns`), up only while called.
    /// re916: a fishing monster's entity row in the released population
    /// itself (an area that lists the row) is that population's actor.
    fn called_only(&self, id: u32) -> bool {
        match crate::quest_spawns::spawn(id) {
            None => false,
            Some(s) if s.caller == crate::quest_spawns::Caller::Fished => self
                .quest_base
                .as_ref()
                .or(self.area.as_ref())
                .is_none_or(|base| base.actor(id).is_none()),
            Some(_) => true,
        }
    }
    /// re807: whether quest monster `id` stands in the live population.
    pub fn quest_spawn_present(&self, id: u32) -> bool {
        self.quest_base.is_some()
            && crate::quest_spawns::spawn(id).is_some()
            && self.area.as_ref().is_some_and(|a| a.actor(id).is_some())
    }
}

impl Authority {
    /// re807: the quest monsters of this area the log calls up join the live
    /// population (LandSandBoat's `SpawnMob` at the event's finish): its
    /// combat records, poses, enmity, claims and services grow in place the
    /// way a field spawn growth does (`world_host::population_migration`),
    /// never the released catalog population (`State::quest_base` keeps it).
    pub(super) fn summon_quest_spawns(&mut self) -> Result<(), String> {
        let state = self.state.as_ref();
        let Some(area) = state.area.clone() else {
            return Ok(());
        };
        let zone = area.binding().area_ordinal;
        let mut called: Vec<_> = crate::quest_spawns::zone_spawns(zone)
            // A Limbus reserve member joins unseen (dormant until called),
            // and a monster's pet beside its master.
            .filter(|s| {
                (quest_spawn_up(state, s.id)
                    || super::limbus_actions::reserve(state, s.id)
                    || super::assault_actions::reserve(state, s.id)
                    || super::bcnm_actions::reserve(state, s.id)
                    || super::side_actions::garrison_actions::reserve(state, s.id)
                    || super::monster_pet_actions::reserve(state, s.id))
                    && area.actor(s.id).is_none()
            })
            .collect();
        // A monster's pet joins with its master joining now, after it (a
        // master called and set on the character at once, as a Limbus
        // crate's, has its pets by it in its first fight).
        let joining: Vec<u32> = called.iter().map(|s| s.id).collect();
        called.extend(crate::quest_spawns::zone_spawns(zone).filter(|s| {
            s.caller == crate::quest_spawns::Caller::Pet
                && area.actor(s.id).is_none()
                && !joining.contains(&s.id)
                && super::monster_pet_actions::joins_with(state, s.id, &joining)
        }));
        if called.is_empty() || !state.area_combat.enabled() {
            return Ok(());
        }
        let mut added: Vec<crate::area::Actor> = Vec::new();
        // The Assault monsters joining at their rows: one joining at a
        // place of its run's stands clear of them too (a warped monster at
        // another's row).
        let rows: Vec<crate::area::Actor> = called
            .iter()
            .filter(|s| {
                matches!(s.caller, crate::quest_spawns::Caller::Assault(_))
                    && !super::assault_actions::placed(state, s.id)
            })
            .filter_map(|s| {
                let g = state
                    .collision
                    .ground(Vec2::new(s.at.x, s.at.z), s.at.y + 2.)?;
                Some(s.actor(Vec3::new(s.at.x, g.height, s.at.z)))
            })
            .collect();
        // The pets no floor beside their masters bears: left out of this
        // area (they would stop every other pet's join).
        let mut unplaced: Vec<u32> = Vec::new();
        for s in called {
            // re916: a fished monster stands on the nearest owned floor
            // that bears it near the spot before the angler.
            if s.caller == crate::quest_spawns::Caller::Fished {
                let at = state
                    .fished
                    .iter()
                    .find(|f| f.id == s.id)
                    .map_or(state.player.position, |f| f.at);
                let mut actor = s.actor(at);
                actor.home = stand_near(&state.collision, &actor, &added)
                    .or_else(|| {
                        actor.home = state.player.position;
                        stand_near(&state.collision, &actor, &added)
                    })
                    .ok_or("Fished monster spot has no owned floor")?;
                added.push(actor);
                continue;
            }
            // A monster a fall called stands where that fall puts it (the
            // Sea's Jailer of Temperance and dragoon Ix'aern, the Sky's
            // Steam Cleaner), else at its row.
            let at = match s.caller {
                crate::quest_spawns::Caller::Sea => super::sea_actions::spot(state, s.id),
                crate::quest_spawns::Caller::Sky => super::sky_actions::spot(state, s.id),
                // Abyssea's beside the ??? that called it.
                crate::quest_spawns::Caller::Abyssea => {
                    super::abyssea_nm_actions::spot(state, s.id)
                }
                // A field ???'s beside it, a Voidwalker where it lurked.
                crate::quest_spawns::Caller::Field | crate::quest_spawns::Caller::Voidwalker => {
                    super::field_pop_actions::spot(state, s.id)
                }
                // A Limbus sector's on the floor at its place.
                crate::quest_spawns::Caller::Limbus => super::limbus_actions::spot(state, s.id),
                // An Assault mission's at its place in the run (a warped
                // monster's new place, a form's former's).
                crate::quest_spawns::Caller::Assault(_) => {
                    super::assault_actions::spot(state, s.id)
                }
                // Dynamis's beside the ??? that called it, else at its spot.
                crate::quest_spawns::Caller::Dynamis => super::dynamis_actions::spot(state, s.id),
                // Nyzul Isle's at their drawn spot.
                crate::quest_spawns::Caller::Nyzul => super::nyzul_actions::spot(state, s.id),
                // A monster's pet beside its master (one joining with it:
                // where its master joins).
                crate::quest_spawns::Caller::Pet => super::monster_pet_actions::spot(state, s.id)
                    .or_else(|| {
                        let master = crate::monster_pets::master_of(s.id)?;
                        added.iter().find(|a| a.id == master).map(|a| a.home)
                    }),
                _ => None,
            }
            .unwrap_or(s.at);
            let pet = s.caller == crate::quest_spawns::Caller::Pet;
            let Some(g) = state.collision.ground(Vec2::new(at.x, at.z), at.y + 2.) else {
                if pet {
                    unplaced.push(s.id);
                    continue;
                }
                return Err("Quest monster spot has no owned floor".into());
            };
            let mut actor = s.actor(Vec3::new(at.x, g.height, at.z));
            // An Assault monster at a place of its run's (a warped
            // monster's, a form's at its former's) stands beside any body
            // there, as a Limbus monster.
            let placed = matches!(s.caller, crate::quest_spawns::Caller::Assault(_))
                && super::assault_actions::placed(state, s.id);
            // re842: an instance battle's monster on uneven owned floor
            // stands at the nearest spot that bears its body
            // (ENGINE-AUTHORED, as re835's Cernunnos stand), never on
            // another's; so does an Assault mission's (a row on a slope,
            // as Imperial Agent Rescue's Warder in the Training Grounds'
            // hub; a row that bears it stays where it is).
            if crate::instance_battles::Kind::of(s.id).is_some()
                || matches!(s.caller, crate::quest_spawns::Caller::Assault(_))
                || crate::bcnm::of(s.id).is_some()
                || crate::amk::cardian(s.id).is_some()
                || crate::acp::Foe::of(s.id).is_some()
                || crate::sky::CALLED.contains(&s.id)
                || crate::sea::CALLED.contains(&s.id)
                || s.caller == crate::quest_spawns::Caller::Abyssea
                || s.caller == crate::quest_spawns::Caller::Field
                || s.caller == crate::quest_spawns::Caller::Voidwalker
                || s.caller == crate::quest_spawns::Caller::Dynamis
                || s.caller == crate::quest_spawns::Caller::Nyzul
                || s.caller == crate::quest_spawns::Caller::Garrison
                || s.caller == crate::quest_spawns::Caller::Chart
                || s.caller == crate::quest_spawns::Caller::Limbus
                || s.caller == crate::quest_spawns::Caller::Pet
                // WotG missions 46 and 51 and Seekers of Adoulin 4-3.
                || crate::wotg::SPITEWARDENS.contains(&s.id)
                || crate::wotg::LILITH.contains(&s.id)
                || s.id == crate::soa::chapter_four::ADUMBRATION
                || placed
            {
                // A Limbus monster added where another fell stands beside
                // the fallen one's body, not on it; a pet beside its
                // master, not on it.
                let mut others: Vec<crate::area::Actor> = if matches!(
                    s.caller,
                    crate::quest_spawns::Caller::Limbus | crate::quest_spawns::Caller::Pet
                ) || placed
                {
                    let rows = if placed { rows.as_slice() } else { &[] };
                    area.actors()
                        .iter()
                        .chain(&added)
                        .chain(rows)
                        .cloned()
                        .collect()
                } else {
                    added.clone()
                };
                // A pet joins wherever its master stands: never on the
                // area's entry.
                if let (crate::quest_spawns::Caller::Pet, Some(entry)) = (s.caller, area.spawn()) {
                    others.push(crate::area::Actor {
                        home: entry,
                        radius: 0.3,
                        ..actor.clone()
                    });
                }
                match stand_near(&state.collision, &actor, &others) {
                    Some(home) => actor.home = home,
                    None if pet => {
                        unplaced.push(s.id);
                        continue;
                    }
                    None => return Err("Quest monster spot has no owned floor".into()),
                }
            }
            added.push(actor);
        }
        if !unplaced.is_empty() {
            let state = self.state.as_mut();
            for id in unplaced {
                state.monster_pets.unplace(id);
            }
            if added.is_empty() {
                return Ok(());
            }
        }
        let after = area.extend_actors(added.clone())?;
        self.regrow(&area, after)?;
        let state = self.state.as_mut();
        if state.quest_base.is_none() {
            state.quest_base = Some(area);
        }
        let grown = state.area.clone().unwrap();
        let static_bodies: Vec<_> = grown
            .actors()
            .iter()
            .filter(|a| a.role == crate::area::Role::Interactable)
            .map(|a| BodyObstacle {
                feet: a.home,
                radius: a.radius,
                height: a.height,
            })
            .collect();
        let scene = grown.binding().scene;
        for a in added {
            self.area_navigation.insert(
                a.id,
                crate::navigation::Navigator::with_radius(
                    state.collision.clone(),
                    a.home,
                    static_bodies.clone(),
                    crate::battle_group::builtin()?.navigation_radius(a.id, scene),
                ),
            );
            state.npcs.push(Npc {
                id: a.id,
                name: a.name.clone(),
                position: a.home,
                pages: Vec::new(),
            });
        }
        Ok(())
    }

    /// re807: the quest monsters an event called up leave (retail despawns
    /// a scripted spawn on logout and when its claimant leaves the zone):
    /// the released population comes back with every record of its own
    /// actors exact. A save and a departure call this first, so no
    /// checkpoint ever holds a quest monster. A finished round against one
    /// is dismissed (its rewards are credited); while one is still fighting
    /// the character, it stays and this refuses. Claws of the Griffon's ???
    /// can call a dismissed, undefeated Orc again.
    pub fn dismiss_quest_spawns(&mut self) -> Result<(), String> {
        self.release_quest_spawns(false)
    }
    /// [`Self::dismiss_quest_spawns`] for a departure that ends every fight
    /// (a defeat's return, Warp, a teleport, a Home Point, an airship): one
    /// that still fights the character stops with it.
    pub fn abandon_quest_spawns(&mut self) -> Result<(), String> {
        self.release_quest_spawns(true)
    }
    fn release_quest_spawns(&mut self, abandon: bool) -> Result<(), String> {
        let Some(base) = self.state.quest_base.clone() else {
            return Ok(());
        };
        let Some(area) = self.state.area.clone() else {
            return Ok(());
        };
        let ids: Vec<u32> = area
            .actors()
            .iter()
            .filter(|a| base.actor(a.id).is_none())
            .map(|a| a.id)
            .collect();
        let state = self.state.as_mut();
        for id in &ids {
            if abandon {
                if let Some(round) = state.practice.as_mut() {
                    if round.opponent == crate::practice::Opponent::Area(*id) && round.active() {
                        round.finish(crate::practice::Outcome::Stopped);
                    }
                }
                continue;
            }
            let name = &area.actor(*id).unwrap().name;
            if state
                .practice
                .is_some_and(|r| r.opponent == crate::practice::Opponent::Area(*id) && r.active())
                || state.ambient.enemy(*id).is_some_and(|r| r.active())
            {
                return Err(format!("{name} is still fighting you."));
            }
        }
        for id in &ids {
            if state
                .practice
                .is_some_and(|r| r.opponent == crate::practice::Opponent::Area(*id))
            {
                state.practice = None;
            }
            state.ambient.retire(*id);
            state.weapon_skill_effects.remove(*id);
        }
        let keep: Vec<u32> = base
            .actors()
            .iter()
            .filter(|a| a.role == crate::area::Role::Hostile)
            .map(|a| a.id)
            .collect();
        state.enmity.retain_targets(&keep);
        let round = state.practice;
        let combat = state.area_combat.retract(&area, &base, round)?;
        let motion = state.area_motion.retract(&area, &base, &combat, round)?;
        let scene = base.binding().scene;
        let (from, to) = (area.identity(), base.identity());
        state.enmity.rebind_population(scene, from, to)?;
        state
            .weapon_skill_effects
            .rebind_population(scene, from, to)?;
        state.ambient.rebind_population(scene, from, to)?;
        if state
            .pets
            .player()
            .source_actor()
            .is_some_and(|id| ids.contains(&id))
        {
            state.pets.player_mut().retire();
        }
        state.pets.rebind_population(scene, from, to);
        state.beastmaster.rebind_population(scene, from, to);
        if state.steal.enabled() {
            state.steal_claims = state.steal_claims.retract(&area, &base)?;
        }
        rebind_services(state, &base)?;
        state.area_combat = combat;
        state.area_motion = motion;
        state.fire_witness = state.fire_witness.without_admission();
        // re871: a battle's guest alter ego leaves with the quest monsters
        // (never saved); the others stay with the released population.
        super::trust_actions::release_guest(state);
        if state.trust.called() > 0 && state.trust.area == from {
            state.trust.area = to;
        }
        state.area = Some(base);
        state.quest_base = None;
        state.npcs.retain(|n| !ids.contains(&n.id));
        for id in &ids {
            self.area_navigation.remove(id);
        }
        // Claws and Wrath of the Griffon: an Orc that left undefeated is
        // called again.
        let log = self.state.wotg.quests_mut();
        log.dradzad_dismissed();
        log.cobraclaw_dismissed();
        // re847: and Madthrasher Zradbodd.
        log.madthrasher_dismissed();
        // re916: a fished monster that left undefeated may bite again.
        self.state.as_mut().fished.clear();
        Ok(())
    }

    /// re807: the live population grows from `before` to `after` (a quest
    /// monster added): every population-bound record is relabelled or
    /// extended, never cleared or granted.
    fn regrow(
        &mut self,
        before: &std::sync::Arc<crate::area::Definition>,
        after: crate::area::Definition,
    ) -> Result<(), String> {
        let state = self.state.as_mut();
        after.validate_scene(before.binding().scene, &state.collision)?;
        let round = state.practice;
        let others = state.ambient.rounds();
        let combat = state.area_combat.extend(before, &after, round)?;
        let motion = if state.area_motion.enabled() {
            state.area_motion.extend_participants(
                before,
                &after,
                &state.area_combat,
                round,
                &others,
            )?
        } else {
            state.area_motion
        };
        let scene = before.binding().scene;
        let (from, to) = (before.identity(), after.identity());
        let mut enmity = state.enmity;
        enmity.rebind_population(scene, from, to)?;
        let mut effects = state.weapon_skill_effects;
        effects.rebind_population(scene, from, to)?;
        let mut ambient = state.ambient;
        ambient.rebind_population(scene, from, to)?;
        let claims = if state.steal.enabled() {
            state.steal_claims.extend(before, &after)?
        } else {
            state.steal_claims
        };
        rebind_services(state, &after)?;
        state.enmity = enmity;
        state.weapon_skill_effects = effects;
        state.ambient = ambient;
        state.pets.rebind_population(scene, from, to);
        state.beastmaster.rebind_population(scene, from, to);
        state.steal_claims = claims;
        state.area_combat = combat;
        state.area_motion = motion;
        state.fire_witness = state.fire_witness.without_admission();
        // re871: the alter egos called here stay with the grown population
        // (they leave only when the character changes areas).
        if state.trust.called() > 0 && state.trust.area == from {
            state.trust.area = to;
        }
        state.area = Some(std::sync::Arc::new(after));
        Ok(())
    }
}

/// re842: the nearest spot (rings of half a metre out to six metres from
/// `actor`'s home) where its body stands as `area::Definition::validate_scene`
/// requires: supported feet, no terrain through the body, no other body of
/// `placed`.
pub(super) fn stand_near(
    world: &CollisionWorld,
    actor: &crate::area::Actor,
    placed: &[crate::area::Actor],
) -> Option<Vec3> {
    let bears = |home: Vec3| {
        let r = actor.radius;
        [
            Vec3::ZERO,
            Vec3::X * r,
            Vec3::NEG_X * r,
            Vec3::Z * r,
            Vec3::NEG_Z * r,
        ]
        .into_iter()
        .all(|o| {
            let feet = home + o;
            world
                .ground(Vec2::new(feet.x, feet.z), home.y + 0.1)
                .is_some_and(|hit| (hit.height - home.y).abs() <= 0.1)
        }) && world
            .swept_sphere_hit(
                home + Vec3::Y * (r + 0.11),
                home + Vec3::Y * (actor.height - r),
                r,
            )
            .is_none()
            && placed
                .iter()
                .all(|o| o.home.xz().distance_squared(home.xz()) >= (o.radius + r + 0.2).powi(2))
    };
    let at = actor.home;
    for ring in 0..=12u8 {
        let d = f32::from(ring) * 0.5;
        let steps = if ring == 0 { 1 } else { 8 * u32::from(ring) };
        for k in 0..steps {
            let a = std::f32::consts::TAU * k as f32 / steps as f32;
            let xz = Vec2::new(at.x + d * a.cos(), at.z + d * a.sin());
            let Some(g) = world.ground(xz, at.y + 2.) else {
                continue;
            };
            let home = Vec3::new(xz.x, g.height, xz.y);
            if (home.y - at.y).abs() <= 2. && bears(home) {
                return Some(home);
            }
        }
    }
    None
}

/// re807: the area's objective, loot and shop (and the session shops) bound
/// to population `area` instead (the same offers and progress).
fn rebind_services(state: &mut State, area: &crate::area::Definition) -> Result<(), String> {
    let wins = state.progression.wins;
    if let Some(def) = state.area_objective_def.clone() {
        let next = def.rebind(area)?;
        if state.area_objective.enabled() {
            state.area_objective =
                state
                    .area_objective
                    .migrate_population(&def, &next, wins, state.career)?;
        }
        state.area_objective_def = Some(std::sync::Arc::new(next));
    }
    if let Some(def) = state.area_loot_def.clone() {
        let next = def.rebind(area)?;
        if state.area_loot.enabled() {
            state.area_loot = state.area_loot.migrate_population(&def, &next)?;
        }
        state.area_loot_def = Some(std::sync::Arc::new(next));
    }
    if let Some(def) = state.area_shop_def.clone() {
        let next = def.rebind(area)?;
        if state.area_shop.enabled() {
            state.area_shop = state.area_shop.migrate_population(&def, &next)?;
        }
        state.area_shop_def = Some(std::sync::Arc::new(next));
    }
    for shop in &mut state.vendor_shops {
        *shop = std::sync::Arc::new(shop.rebind(area)?);
    }
    Ok(())
}

/// A won fight against area actor `npc`: the quest War Lynx (re806: or
/// Fingerfilcher Dradzad) counts once.
pub(super) fn defeat(state: &mut State, npc: u32) -> bool {
    if !quest_spawn_up(state, npc) {
        return false;
    }
    // re916: a fished monster.
    if crate::quest_spawns::spawn(npc)
        .is_some_and(|s| s.caller == crate::quest_spawns::Caller::Fished)
    {
        return super::fishing_actions::fished_defeated(state, npc);
    }
    // re842: an instance battle's monster counts for its battle.
    if crate::instance_battles::Kind::of(npc).is_some() {
        return super::instance_actions::defeated(state, npc);
    }
    // A Moogle Kupo d'Etat Cardian counts for its confrontation.
    if crate::amk::cardian(npc).is_some() {
        return super::amk_actions::cardian_defeated(state, npc);
    }
    // An orb battlefield's monster counts for its fight.
    if crate::bcnm::of(npc).is_some() {
        return super::bcnm_actions::defeated(state, npc);
    }
    // An Assault mission's monster counts for its objective.
    if crate::assault::of(npc).is_some() {
        return super::assault_actions::defeated(state, npc);
    }
    // A Nyzul Isle floor's monster counts for its objective.
    if crate::nyzul::mob(npc).is_some() {
        return super::nyzul_actions::defeated(state, npc);
    }
    // A Limbus sector's monster counts for its run.
    if crate::limbus_sectors::mob(npc).is_some() {
        return super::limbus_actions::sector_defeated(state, npc);
    }
    // re814: a battlefield's monster counts for its mission instead.
    if npc == crate::wotg::GALARHIGG {
        return super::wotg_actions::galarhigg_defeated(state);
    }
    // re835: Cernunnos's defeat is mission 10's (a session variable).
    if npc == crate::wotg::CERNUNNOS {
        state.cernunnos = Some(true);
        return true;
    }
    // re861: Count Halphas's is mission 19's.
    if npc == crate::wotg::COUNT_HALPHAS {
        return super::wotg_actions::halphas_defeated(state);
    }
    let log = state.wotg.quests_mut();
    if npc == crate::crystal_war::FINGERFILCHER_DRADZAD {
        log.dradzad_defeated()
    } else if npc == crate::crystal_war::COBRACLAW_BUCHZVOTCH {
        log.cobraclaw_defeated()
    } else if npc == crate::crystal_war::MADTHRASHER_ZRADBODD {
        log.madthrasher_defeated()
    } else if npc == crate::crystal_war::ORCISH_BLOODLETTER {
        // re870.
        log.bloodletter_defeated()
    } else {
        log.lynx_defeated()
    }
}

/// re806: what a Crystal War step reads besides the log.
fn held(state: &State) -> crate::crystal_war::Held {
    use crate::inventory::Item;
    crate::crystal_war::Held {
        plumes: state.inventory.count(Item::PlumeDor),
        gnole_claws: state.inventory.count(Item::GnoleClaw),
        day: crate::crystal_war::vanadiel_day(state.clock),
        dradzad_present: state.quest_spawn_present(crate::crystal_war::FINGERFILCHER_DRADZAD),
        cobraclaw_present: state.quest_spawn_present(crate::crystal_war::COBRACLAW_BUCHZVOTCH),
        mission_two_done: state.wotg.mission(&state.key_items) > crate::wotg::BACK_TO_THE_BEGINNING,
        hour: (state.clock.calendar().game_minute / 60 % 24) as u8,
        gil: state.wallet.gil(),
        mission_seven_done: state.wotg.mission(&state.key_items)
            > crate::wotg::PURPLE_THE_NEW_BLACK,
        madthrasher_present: state.quest_spawn_present(crate::crystal_war::MADTHRASHER_ZRADBODD),
        // re870.
        mission_twenty_five_done: state.wotg.mission(&state.key_items)
            > crate::wotg::THE_WILL_OF_THE_WORLD,
        goliath_worm: state.inventory.count(Item::GoliathWorm) > 0,
        flint_stone: state.inventory.count(Item::FlintStone) > 0,
        bloodletter_present: state.quest_spawn_present(crate::crystal_war::ORCISH_BLOODLETTER),
        // re906.
        nation: crate::crystal_war::NationHeld {
            mission: state.wotg.mission(&state.key_items),
            mission_two_done: state.wotg.mission(&state.key_items)
                > crate::wotg::BACK_TO_THE_BEGINNING,
            mess_tin: state.inventory.count(Item::GoblinMessTin) > 0,
            mushpot: state.craft_held(crate::crystal_war::GOBLIN_MUSHPOT) > 0,
            twinkle_powder: state.craft_held(crate::crystal_war::PINCH_OF_TWINKLE_POWDER) > 0,
            beeswax: state.craft_held(crate::crystal_war::LUMP_OF_BEESWAX) > 0,
            red_dye: state.craft_held(crate::crystal_war::JAR_OF_RED_TEXTILE_DYE) > 0,
            quipu: state.inventory.count(Item::Item108KnotQuipu) > 0,
            lufet_salt: state.inventory.count(Item::LufetSalt) > 0,
        },
    }
}

/// re806: plays an answer's owned event in `zone` and applies its trade,
/// item and gil; `false` (nothing applied) when the item does not fit.
fn apply(state: &mut State, zone: u16, answer: &crate::crystal_war::Answer) -> bool {
    // re906: the satchel items a trade hands over are held, the satchel
    // item a step gives fits.
    if answer
        .take_satchel
        .iter()
        .any(|(id, n)| state.craft_held(*id) < *n)
        || answer
            .give_satchel
            .is_some_and(|(id, n)| !state.crafts.satchel.fits(id, n))
    {
        return false;
    }
    let mut bag = state.inventory;
    if let Some((item, n)) = answer.take {
        if !bag.remove(item, n) {
            return false;
        }
    }
    if let Some((item, n)) = answer.give {
        if !bag.add(item, n) {
            return false;
        }
    }
    // re813: a gil trade (Blatherix) is paid in full or not at all.
    if answer.cost > 0 {
        let mut wallet = state.wallet;
        if !wallet.debit(answer.cost) {
            return false;
        }
        state.wallet = wallet;
    }
    state.inventory = bag;
    for (id, n) in &answer.take_satchel {
        state.craft_take(*id, *n);
    }
    if let Some((id, n)) = answer.give_satchel {
        state.crafts.satchel.add(id, n);
    }
    if answer.gil > 0 {
        state.wallet = state.wallet.prepare();
        state.wallet.credit(answer.gil);
    }
    if let Some((event, params)) = answer.event {
        let serial = state.maw_event.map_or(1, |(_, _, s, _)| s + 1);
        state.maw_event = Some((zone, event, serial, params));
        // re906: the event the server starts as this one ends.
        if let Some((next, next_params)) = answer.follow {
            super::event_answer_actions::expect(
                state,
                0,
                crate::event_answer::Keeps::Is(0),
                crate::event_answer::Otherwise::FollowUp {
                    zone,
                    event: next,
                    params: next_params,
                },
            );
        }
    }
    // re847: a step through a gate passage (Bonds That Never Die's Mossy
    // Stump): the warp request the host carries out once the page closes.
    if let Some(p) = answer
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
    true
}

impl Authority {
    /// re806: the character entered this area from area `from` (the
    /// host's travel): the Crystal War quests' must-zone marks clear and
    /// an arrival event plays (Claws of the Griffon's 200 in Jugner Forest
    /// [S], Better Part of Valor's 1 in North Gustaberg [S]).
    /// re846: the arrival, then the titles its completions earned
    /// (`authority::award_titles`).
    pub fn crystal_war_arrival(&mut self, from: Option<u16>) -> bool {
        let before = crate::titles::implied(&super::titles_done(&self.state));
        let played = self.crystal_war_arrival_step(from);
        super::award_titles(self.state.as_mut(), &before);
        played
    }
    fn crystal_war_arrival_step(&mut self, from: Option<u16>) -> bool {
        let state = self.state.as_mut();
        let Some(zone) = state.area.as_ref().map(|a| a.binding().area_ordinal) else {
            return false;
        };
        if !state
            .key_items
            .has(crate::key_items::KeyItem::PureWhiteFeather)
        {
            // re871: Rala Waterways [U]'s battle needs no [S] access
            // (`instance_actions::arrive`; the others refuse there).
            return self.instance_arrival();
        }
        let mut log = state.wotg.quests();
        // re906: with the current WotG mission and the day.
        let mission = state.wotg.mission(&state.key_items);
        let today = crate::crystal_war::vanadiel_day(state.clock);
        let answer = crate::crystal_war::arrive_in(&mut log, from, zone, mission, today);
        *state.wotg.quests_mut() = log;
        let played = answer.is_some_and(|a| apply(state, zone, &a));
        // re842: an instance's battle opens on the arrival.
        let opened = self.instance_arrival();
        played || opened
    }
}

/// Speaking to `actor`: `true` when a Crystal War quest answered (the
/// resident's own talk then stays silent).
pub(super) fn talk(state: &mut State, actor: u32) -> bool {
    let Some(zone) = state.area.as_ref().map(|a| a.binding().area_ordinal) else {
        return false;
    };
    // re906: and the Bulwark Gate (Knot Quite There).
    let Some(who) = crate::crystal_war::talk_actor(zone, actor) else {
        return false;
    };
    if !state
        .key_items
        .has(crate::key_items::KeyItem::PureWhiteFeather)
    {
        return false;
    }
    let mut log = state.wotg.quests();
    let Some(answer) = crate::crystal_war::talk_with(who, &mut log, held(state)) else {
        return false;
    };
    // re806: a step whose item does not fit changes nothing.
    let page = if apply(state, zone, &answer) {
        *state.wotg.quests_mut() = log;
        // re828: an offer's answer is read back when its event ends.
        if let (Some(offer), Some(_)) = (answer.offer, answer.event) {
            super::event_answer_actions::expect(
                state,
                actor,
                offer.keeps,
                crate::event_answer::Otherwise::CrystalWar(offer),
            );
        }
        answer.page
    } else {
        "You cannot carry any more items.".into()
    };
    if let Some(npc) = state.npcs.iter_mut().find(|n| n.id == actor) {
        npc.pages = vec![page];
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crystal_war::{self as cw, Actor};

    const LYNX: u32 = 0x0106_00d5;

    #[test]
    fn the_war_lynx_is_up_only_once_called_and_its_defeat_counts_once() {
        let floor = CollisionWorld::new([
            [[-10., 0., -10.], [10., 0., 10.], [10., 0., -10.]],
            [[-10., 0., -10.], [-10., 0., 10.], [10., 0., 10.]],
        ]);
        let mut host = Authority::new(floor, Vec2::ZERO).unwrap();
        let state = host.state.as_mut();
        assert!(crate::field_spawns::spawn(LYNX).is_some());
        assert!(state.field_dormant(LYNX));
        assert!(!defeat(state, LYNX));
        let mut log = cw::Log::with_completed(cw::THE_TIGRESS_STIRS);
        log.begin(cw::THE_TIGRESS_STRIKES);
        cw::talk(Actor::RotihMoalghett, &mut log).unwrap();
        cw::talk(Actor::LynxMarker, &mut log).unwrap();
        *state.wotg.quests_mut() = log;
        // Progress 2, not yet called by the ???: still not up.
        assert!(state.field_dormant(LYNX));
        let mut called = log;
        cw::talk(Actor::LynxMarker, &mut called).unwrap();
        *state.wotg.quests_mut() = called;
        assert!(!state.field_dormant(LYNX));
        assert!(defeat(state, LYNX) && !defeat(state, LYNX));
        assert!(state.wotg.quests().lynx_killed());
        assert!(state.field_dormant(LYNX));
        // Another monster's defeat counts for nothing.
        *state.wotg.quests_mut() = called;
        assert!(!defeat(state, 0x0106_00d4));
    }

    /// re807: Fingerfilcher Dradzad joins Jugner Forest [S]'s live
    /// population only while the ??? has called him, leaves before a save
    /// or a departure (refused while he fights), and the released
    /// population (identity, records) comes back exactly.
    #[test]
    fn fingerfilcher_dradzad_is_summoned_and_dismissed_outside_the_population() {
        use crate::area::{Binding, Definition};
        use crate::practice::{Opponent, Outcome, Round};
        const DRADZAD: u32 = cw::FINGERFILCHER_DRADZAD;
        let at = Vec3::new(68.011, 0.677, 323.781);
        let floor = CollisionWorld::new([
            [
                [at.x - 20., at.y, at.z - 20.],
                [at.x + 20., at.y, at.z + 20.],
                [at.x + 20., at.y, at.z - 20.],
            ],
            [
                [at.x - 20., at.y, at.z - 20.],
                [at.x - 20., at.y, at.z + 20.],
                [at.x + 20., at.y, at.z + 20.],
            ],
        ]);
        let scene = crate::warp_network::scene(82).unwrap();
        let base = std::sync::Arc::new(
            Definition::new_with_spawn(
                Binding {
                    scene,
                    area_ordinal: 82,
                    entity_slot: 6802,
                    entity_source: 91,
                    area_source: 97,
                },
                vec![],
                at + Vec3::new(1.5, 0., 0.),
            )
            .unwrap(),
        );
        let mut host = Authority::new_area(floor, Vec2::ZERO, scene, base.clone()).unwrap();
        // Claws of the Griffon at progress 3 (the ??? played 201).
        let mut log = cw::Log::with_completed(cw::GIFTS_OF_THE_GRIFFON);
        assert!(log.begin(cw::CLAWS_OF_THE_GRIFFON));
        let mut held = cw::Held::default();
        let arrive = |log: &mut cw::Log| {
            assert!(cw::talk(Actor::Rholont, log).is_some());
            assert_eq!(
                cw::arrive(log, Some(81), 82).unwrap().event,
                Some((200, None))
            );
        };
        arrive(&mut log);
        assert_eq!(log.claws_progress(), 2);
        cw::talk_with(Actor::JugnerMarker, &mut log, held).unwrap();
        assert_eq!(log.claws_progress(), 3);
        *host.state.wotg.quests_mut() = log;
        // Not called: nothing joins.
        host.summon_quest_spawns().unwrap();
        assert!(host.state.area.as_ref().unwrap().actor(DRADZAD).is_none());
        assert!(host.state.field_dormant(DRADZAD));
        // Event 202 calls him; he joins the live population, up and drawn.
        let a = cw::talk_with(Actor::JugnerMarker, &mut log, held).unwrap();
        assert_eq!(a.event, Some((202, None)));
        *host.state.wotg.quests_mut() = log;
        host.summon_quest_spawns().unwrap();
        let grown = host.state.area.clone().unwrap();
        assert!(grown.actor(DRADZAD).is_some());
        assert_ne!(grown.identity(), base.identity());
        assert_eq!(
            host.state.quest_base.as_ref().unwrap().identity(),
            base.identity()
        );
        assert!(host.state.quest_spawn_present(DRADZAD));
        assert!(!host.state.field_dormant(DRADZAD));
        assert!(host.state.npcs.iter().any(|n| n.id == DRADZAD));
        assert_eq!(host.state.area_combat.remaining(DRADZAD), Some(0));
        crate::enemies::builtin()
            .unwrap()
            .validate_area(&grown)
            .unwrap();
        // A second summon adds nothing; while he is up the ??? has nothing.
        host.summon_quest_spawns().unwrap();
        assert_eq!(
            host.state.area.as_ref().unwrap().identity(),
            grown.identity()
        );
        held.dradzad_present = true;
        let mut again = log;
        assert_eq!(
            cw::talk_with(Actor::JugnerMarker, &mut again, held)
                .unwrap()
                .event,
            None
        );
        // He is fought like any population hostile: targeted and engaged.
        let home = grown.actor(DRADZAD).unwrap().home;
        host.state.player.position = home + Vec3::new(2., 0., 0.);
        let mut send = |command| {
            let sequence = host.next_sequence();
            host.request(crate::authority::Request { sequence, command })
                .unwrap()
        };
        assert!(send(Command::SelectTarget(Some(DRADZAD))));
        assert!(send(Command::Engage));
        host.advance(1. / 60.).unwrap();
        assert!(host
            .state
            .practice
            .is_some_and(|r| r.active() && r.opponent == Opponent::Area(DRADZAD)));
        for _ in 0..120 {
            host.advance(1. / 60.).unwrap();
        }
        // Fighting: he stays and the dismissal refuses.
        host.state.practice = Some(Round::for_opponent(Opponent::Area(DRADZAD), 100));
        assert_eq!(
            host.dismiss_quest_spawns(),
            Err("Fingerfilcher Dradzad is still fighting you.".into())
        );
        assert!(host.state.quest_spawn_present(DRADZAD));
        // A finished round is dismissed with him; undefeated, he is called
        // again (the ??? plays 202).
        host.state.practice.as_mut().unwrap().outcome = Outcome::Stopped;
        host.dismiss_quest_spawns().unwrap();
        assert!(host.state.practice.is_none());
        assert_eq!(
            host.state.area.as_ref().unwrap().identity(),
            base.identity()
        );
        assert!(host.state.quest_base.is_none());
        assert!(!host.state.npcs.iter().any(|n| n.id == DRADZAD));
        assert!(!host.area_navigation.contains_key(&DRADZAD));
        assert!(host.state.area_combat.remaining(DRADZAD).is_none());
        let log = host.state.wotg.quests();
        assert!(!log.dradzad_up() && log.claws_progress() == 3);
        // The released population's checkpoint restores on the base area.
        let cp = host.checkpoint();
        assert_eq!(cp.area_identity, base.identity());
        // Called again, then defeated: progress 4, he is no longer up.
        let mut log = host.state.wotg.quests();
        held.dradzad_present = false;
        let a = cw::talk_with(Actor::JugnerMarker, &mut log, held).unwrap();
        assert_eq!(a.event, Some((202, None)));
        *host.state.wotg.quests_mut() = log;
        host.summon_quest_spawns().unwrap();
        assert!(host.state.quest_spawn_present(DRADZAD));
        assert!(defeat(&mut host.state, DRADZAD));
        assert_eq!(host.state.wotg.quests().claws_progress(), 4);
        assert!(host.state.field_dormant(DRADZAD));
        host.dismiss_quest_spawns().unwrap();
        assert_eq!(host.state.wotg.quests().claws_progress(), 4);
        assert_eq!(
            host.state.area.as_ref().unwrap().identity(),
            base.identity()
        );
        // Dismissing with nothing up changes nothing.
        let before = host.checkpoint();
        host.dismiss_quest_spawns().unwrap();
        assert_eq!(host.checkpoint(), before);
    }

    /// re809: a called quest monster is fought at the session's Notorious
    /// monster health rate, not the Enemy health rate.
    #[test]
    fn a_called_quest_monster_takes_the_notorious_monster_hp_rate() {
        use crate::area::{Binding, Definition};
        use crate::practice::Opponent;
        const DRADZAD: u32 = cw::FINGERFILCHER_DRADZAD;
        let fight = |rules: crate::session_rules::Rules| {
            let at = Vec3::new(68.011, 0.677, 323.781);
            let floor = CollisionWorld::new([
                [
                    [at.x - 20., at.y, at.z - 20.],
                    [at.x + 20., at.y, at.z + 20.],
                    [at.x + 20., at.y, at.z - 20.],
                ],
                [
                    [at.x - 20., at.y, at.z - 20.],
                    [at.x - 20., at.y, at.z + 20.],
                    [at.x + 20., at.y, at.z + 20.],
                ],
            ]);
            let scene = crate::warp_network::scene(82).unwrap();
            let base = std::sync::Arc::new(
                Definition::new_with_spawn(
                    Binding {
                        scene,
                        area_ordinal: 82,
                        entity_slot: 6802,
                        entity_source: 91,
                        area_source: 97,
                    },
                    vec![],
                    at + Vec3::new(1.5, 0., 0.),
                )
                .unwrap(),
            );
            let mut host = Authority::new_area(floor, Vec2::ZERO, scene, base)
                .unwrap()
                .with_session_rules(rules);
            let mut checkpoint = host.checkpoint();
            let career = crate::jobs::Career::start_campaign_encounters(
                crate::jobs::Job::Warrior,
                crate::campaign::Campaign::SanDoria,
            )
            .unwrap();
            let caps = crate::resources::caps(career);
            checkpoint.career = career;
            checkpoint.health.hp = caps.hp;
            checkpoint.magic.mana = caps.mp;
            host.restore(checkpoint).unwrap();
            let mut log = cw::Log::with_completed(cw::GIFTS_OF_THE_GRIFFON);
            assert!(log.begin(cw::CLAWS_OF_THE_GRIFFON));
            let held = cw::Held::default();
            cw::talk(Actor::Rholont, &mut log).unwrap();
            cw::arrive(&mut log, Some(81), 82).unwrap();
            cw::talk_with(Actor::JugnerMarker, &mut log, held).unwrap();
            cw::talk_with(Actor::JugnerMarker, &mut log, held).unwrap();
            *host.state.wotg.quests_mut() = log;
            host.summon_quest_spawns().unwrap();
            assert!(host.state.quest_spawn_present(DRADZAD));
            let home = host
                .state
                .area
                .as_ref()
                .unwrap()
                .actor(DRADZAD)
                .unwrap()
                .home;
            host.state.player.position = home + Vec3::new(2., 0., 0.);
            for command in [Command::SelectTarget(Some(DRADZAD)), Command::Engage] {
                let sequence = host.next_sequence();
                assert!(host
                    .request(crate::authority::Request { sequence, command })
                    .unwrap());
            }
            let r = host.state.practice.unwrap();
            assert_eq!(r.opponent, Opponent::Area(DRADZAD));
            r
        };
        let plain = fight(crate::session_rules::Rules::DEFAULT);
        assert!(plain.notorious());
        let base = plain.max_hp();
        assert_eq!(
            base,
            crate::field_spawns::nm_profile(65).0,
            "1x is the notorious profile"
        );
        let tough = fight(crate::session_rules::Rules::DEFAULT.with_hp(25, 200));
        assert_eq!((tough.hp_percent(), tough.max_hp()), (200, base * 2));
        assert_eq!(tough.enemy_hp, tough.max_hp());
        let enemy_only = fight(crate::session_rules::Rules::DEFAULT.with_hp(400, 100));
        assert_eq!((enemy_only.hp_percent(), enemy_only.max_hp()), (100, base));
    }
}
