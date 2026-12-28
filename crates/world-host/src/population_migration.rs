//! Explicit additive population revisions; immutable existing actors and reward semantics.
//! No removal, relocation, respawn reset, content inference or caller-provided save.
use crate::save::Snapshot;
use glam::{Vec3, Vec3Swizzles};
use world_core::{
    area::{Definition, Role},
    collision::{BodyObstacle, CollisionWorld},
};

#[derive(Clone, Copy)]
pub enum Expansion<'a> {
    Loot {
        loot: &'a world_core::area_loot::Definition,
        shop: Option<&'a world_core::area_shop::Definition>,
    },
    /// Exact source-bound Boreal guardians; preserve existing rewards/services.
    MountainGuardians,
    CrestGuardians,
    Stars,
    RankSeven,
    KazhamKeyCamp,
    /// re749: the zone's engine-authored field spawns
    /// (`world_core::field_spawns`), additive hostiles without drops;
    /// existing actors, rewards and services stay exact.
    FieldSpawns,
    /// Exact regional packet from an empty, service-free predecessor. Towns
    /// have no objective/loot; combat camps use the common canonical helpers.
    Regional {
        objective: Option<&'a world_core::area_objective::Definition>,
        loot: Option<&'a world_core::area_loot::Definition>,
    },
}
pub struct Change<'a> {
    /// Absent preserves the strict add-npcs contract; present opts into new enemies.
    pub expansion: Option<Expansion<'a>>,
    pub before: &'a Definition,
    pub after: &'a Definition,
    pub collision: &'a CollisionWorld,
    /// Exact predecessor definitions are required for any enabled saved binding.
    pub objective: Option<&'a world_core::area_objective::Definition>,
    pub loot: Option<&'a world_core::area_loot::Definition>,
    pub shop: Option<&'a world_core::area_shop::Definition>,
}
impl Change<'_> {
    pub fn validate(&self) -> Result<(), String> {
        let zone = self.before.binding().scene;
        self.before.validate_scene(zone, self.collision)?;
        self.after.validate_scene(zone, self.collision)?;
        self.before.validate_extension(self.after)?;
        if self.expansion.is_none()
            && self
                .after
                .actors()
                .iter()
                .any(|a| self.before.actor(a.id).is_none() && a.role != Role::Interactable)
        {
            return Err(
                "NPC migration only permits new interactables; use explicit encounter expansion."
                    .into(),
            );
        }
        if let Some(def) = self.objective {
            def.validate_area(self.before)?;
            def.rebind(self.after)?;
        }
        if let Some(def) = self.loot {
            def.validate_area(self.before)?;
            def.rebind(self.after)?;
        }
        if let Some(def) = self.shop {
            def.validate_area(self.before)?;
            def.rebind(self.after)?;
        }
        if let Some(Expansion::MountainGuardians) = self.expansion {
            world_core::limit_break::mountains::validate_expansion(self.before, self.after)?;
        }
        if let Some(Expansion::CrestGuardians) = self.expansion {
            world_core::limit_break::crests::validate_expansion(self.before, self.after)?;
        }
        if let Some(Expansion::Stars) = self.expansion {
            world_core::limit_break::stars::validate_population_extension(self.before, self.after)?;
        }
        if let Some(Expansion::RankSeven) = self.expansion {
            world_core::nation_mission::rank_seven::validate_population_extension(
                self.before,
                self.after,
            )?;
        }
        if let Some(Expansion::FieldSpawns) = self.expansion {
            world_core::field_spawns::validate_expansion(self.before, self.after)?;
            world_core::regional_content::validate_area(self.after)?;
            world_core::enemies::builtin()?.validate_area(self.after)?;
        }
        if let Some(Expansion::KazhamKeyCamp) = self.expansion {
            world_core::kazham::validate_key_expansion(self.before, self.after)?;
        }
        if let Some(Expansion::Regional { objective, loot }) = self.expansion {
            use world_core::regional_content as regional;
            let region = regional::region(self.after.binding().area_ordinal)
                .ok_or("Unknown regional expansion")?;
            if region.role == regional::RegionRole::Transit
                || !self.before.actors().is_empty()
                || self.objective.is_some()
                || self.loot.is_some()
                || self.shop.is_some()
                || self.after.actors().len() != regional::actors(region.ordinal)?.len()
                || self
                    .after
                    .actors()
                    .iter()
                    .any(|a| self.after.actor_binding(a.id) != self.after.binding())
            {
                return Err("Regional expansion requires its exact empty service-free predecessor and complete packet".into());
            }
            regional::validate_area(self.after)?;
            if regional::objective(self.after)?.as_ref() != objective
                || regional::loot(self.after)?.as_ref() != loot
            {
                return Err("Regional objective/loot differs from the canonical packet".into());
            }
            world_core::enemies::builtin()?.validate_area(self.after)?;
        }
        if let Some(Expansion::Loot { loot, shop }) = self.expansion {
            world_core::enemies::builtin()?.validate_area(self.after)?;
            let before_loot = self.loot;
            loot.validate_area(self.after)?;
            if let Some(before) = before_loot {
                world_core::area_loot::Binding::new(before).extend(before, loot)?;
            } else if !self.before.actors().is_empty()
                || self.objective.is_some()
                || self.shop.is_some()
            {
                return Err(
                    "First encounters require an exact empty transit predecessor without services"
                        .into(),
                );
            }
            // Every new hostile has an explicit field or nation-mission reward. Existing actors cannot gain
            // retrospective drops through a population-only migration.
            let added: Vec<_> = self
                .after
                .actors()
                .iter()
                .filter(|a| self.before.actor(a.id).is_none() && a.role == Role::Hostile)
                .collect();
            if added.is_empty()
                || added.iter().any(|a| {
                    loot.offer(a.id).is_none()
                        && !(self.after.binding().scene == world_core::support_job::DUNES
                            && [
                                world_core::support_job::GHOUL,
                                world_core::support_job::SNIPPER,
                            ]
                            .contains(&a.id))
                        && !world_core::nation_mission::has_mission_drop(
                            self.after.binding().area_ordinal,
                            a.id,
                        )
                })
                || loot.offers().iter().any(|o| {
                    before_loot.is_none_or(|before| before.offer(o.actor).is_none())
                        && self.before.actor(o.actor).is_some()
                })
            {
                return Err("Encounter expansion needs new hostiles with drops and unchanged old actor rewards.".into());
            }
            match (self.shop, shop) {
                (Some(before), Some(after)) => {
                    after.validate_area(self.after)?;
                    world_core::area_shop::Binding::new(before).extend(before, after)?;
                    if after.offers().iter().any(|o| {
                        before.offer(o.item).is_none()
                            && (o.buy != 0
                                || o.sell == 0
                                || !added.iter().any(|a| {
                                    loot.offer(a.id)
                                        .is_some_and(|d| d.material.item() == o.item)
                                }))
                    }) {
                        return Err(
                            "Encounter expansion only adds sale offers for new enemy drops.".into(),
                        );
                    }
                }
                (None, Some(after)) if self.expansion.is_some() => {
                    after.validate_area(self.after)?;
                    if after.offers().iter().any(|offer| {
                        offer.buy != 0
                            || offer.sell == 0
                            || !added.iter().any(|actor| {
                                loot.offer(actor.id)
                                    .is_some_and(|drop| drop.material.item() == offer.item)
                            })
                    }) {
                        return Err(
                            "A newly introduced encounter shop may only sell its new enemy drops."
                                .into(),
                        );
                    }
                }
                (None, None) => (),
                _ => return Err("Encounter expansion cannot add or remove a shop service.".into()),
            }
        }
        Ok(())
    }
    pub(crate) fn validate_current(&self, record: Snapshot) -> Result<(), String> {
        record.validate()?;
        // A completed add-npcs step may since have activated services that had
        // no predecessor binding (e.g. the original empty town). Only an explicit
        // encounter expansion pins its full successor loot/shop contract.
        if record.area_identity != self.after.identity()
            || record.zone != self.after.binding().scene
        {
            return Err("Current population identity differs.".into());
        }
        if let Some(Expansion::Regional { objective, loot }) = self.expansion {
            match objective {
                Some(def) => record.area_objective.validate_definition(
                    def,
                    record.progression.wins,
                    record.career,
                )?,
                None if record.area_objective == Default::default() => (),
                None => return Err("Unexpected current regional town objective".into()),
            }
            let binding = loot
                .map(world_core::area_loot::Binding::new)
                .unwrap_or_default();
            if record.area_loot != binding
                || record.area_shop != Default::default()
                || loot.is_some_and(|_| !record.wallet.enabled())
            {
                return Err("Current regional economy/service bindings differ".into());
            }
            if let Some(def) = loot {
                if def.prepare_pool(record.loot, record.progression.wins)? != record.loot {
                    return Err("Current regional loot policy cannot carry its rewards".into());
                }
            }
        } else {
            if record.area_objective.enabled()
                && (self.objective.is_some()
                    || (self.expansion.is_some() && !self.before.actors().is_empty()))
            {
                record.area_objective.validate_definition(
                    &self
                        .objective
                        .ok_or("Missing current objective predecessor.")?
                        .rebind(self.after)?,
                    record.progression.wins,
                    record.career,
                )?;
            }
            if record.area_loot.enabled() && (self.expansion.is_some() || self.loot.is_some()) {
                let def = match self.expansion {
                    Some(Expansion::Loot { loot, .. }) => loot.clone(),
                    _ => self
                        .loot
                        .ok_or("Missing current loot predecessor.")?
                        .rebind(self.after)?,
                };
                if record.area_loot != world_core::area_loot::Binding::new(&def) {
                    return Err("Current loot differs from the requested expansion.".into());
                }
            }
            if record.area_shop.enabled() && (self.expansion.is_some() || self.shop.is_some()) {
                let def = match self.expansion {
                    Some(Expansion::Loot { shop, .. }) => {
                        shop.ok_or("Missing current expanded shop.")?.clone()
                    }
                    _ => self
                        .shop
                        .ok_or("Missing current shop predecessor.")?
                        .rebind(self.after)?,
                };
                if record.area_shop != world_core::area_shop::Binding::new(&def) {
                    return Err("Current shop differs from the requested expansion.".into());
                }
            }
        }
        record
            .area_combat
            .validate_definition(self.after, record.practice)?;
        let participants: Vec<_> = std::iter::once(record.practice)
            .chain(record.ambient.rounds())
            .collect();
        record.area_motion.validate_scene_participants(
            self.after,
            &record.area_combat,
            &participants,
            self.collision,
            Vec3::from(record.position),
        )
    }
    pub(crate) fn apply(&self, mut record: Snapshot) -> Result<Snapshot, String> {
        self.validate()?;
        record.validate()?;
        if !world_core::campaign::nation_play(record.career.campaign())
            || record.zone != self.before.binding().scene
            || record.area_identity != self.before.identity()
        {
            return Err(
                "Population migration requires an exact saved campaign population predecessor."
                    .into(),
            );
        }
        let field = matches!(self.expansion, Some(Expansion::FieldSpawns));
        if self.expansion.is_some() && !field && !record.career.encounters_enabled() {
            return Err("Adopt campaign encounter rules before expanding the population.".into());
        }
        if matches!(self.expansion, Some(Expansion::Regional { .. }))
            && (record.area_objective != Default::default()
                || record.area_loot != Default::default()
                || record.area_shop != Default::default())
        {
            return Err("Regional predecessor has unexpected saved services; preserve save".into());
        }
        let position = Vec3::from(record.position);
        if record.motion.airborne()
            || !self.collision.can_stand(position, 0.3)
            || self
                .collision
                .ground(position.xz(), position.y + 0.1)
                .is_none_or(|g| (g.height - position.y).abs() > 0.1)
            || self
                .after
                .actors()
                .iter()
                .filter(|a| a.role == Role::Interactable)
                .any(|a| {
                    BodyObstacle {
                        feet: a.home,
                        radius: a.radius,
                        height: a.height,
                    }
                    .blocks(position)
                })
        {
            return Err("Saved position would be blocked by the new population. Continue with the previous package, move clear, save and retry.".into());
        }
        record
            .area_combat
            .validate_definition(self.before, record.practice)?;
        // re774: parked bodies of the ordinary roster fight beside the focus.
        let others = record.ambient.rounds();
        let participants: Vec<_> = std::iter::once(record.practice)
            .chain(others.iter().copied())
            .collect();
        record.area_motion.validate_scene_participants(
            self.before,
            &record.area_combat,
            &participants,
            self.collision,
            position,
        )?;
        // Start from the entire saved character/world record; only explicit
        // bindings and added actor rows may change. Never replay rewards.
        let mut next = record.clone();
        next.fire_witness = next.fire_witness.without_admission();
        next.area_identity = self.after.identity();
        let old = record.area_identity;
        let data = next.data_mut();
        data.pets
            .rebind_population(record.zone, old, self.after.identity());
        data.beastmaster
            .rebind_population(record.zone, old, self.after.identity());
        // re770: a field spawn growth runs in place, also mid-fight. Every
        // saved actor keeps its id, row, home, timer and pose (checked by
        // `validate` and the `extend`s below), so the fight's own
        // scene/population-bound tables still name the same bodies: they
        // are relabelled, never cleared or granted. Any other bound record
        // keeps refusing through `next.validate()`.
        if field {
            let scene = self.before.binding().scene;
            next.enmity
                .rebind_population(scene, self.before.identity(), self.after.identity())?;
            next.weapon_skill_effects.rebind_population(
                scene,
                self.before.identity(),
                self.after.identity(),
            )?;
            // re774: the ordinary multi-enemy roster (linked and aggressive
            // field monsters park there) and its retained history.
            next.ambient
                .rebind_population(scene, self.before.identity(), self.after.identity())?;
        }
        if next.steal.enabled() {
            next.steal_claims = record.steal_claims.extend(self.before, self.after)?;
        }
        // A field-spawn record saved before encounters keeps its empty
        // encounter state (the authority starts the grown population).
        if self.expansion.is_some() && !(field && !record.area_combat.enabled()) {
            next.area_combat = {
                let portable_data = record.data_mut();
                portable_data
                    .area_combat
                    .extend(self.before, self.after, portable_data.practice)
            }?;
            next.area_motion = {
                let portable_data = record.data_mut();
                portable_data.area_motion.extend_participants(
                    self.before,
                    self.after,
                    &portable_data.area_combat,
                    portable_data.practice,
                    &others,
                )
            }?;
        }
        if record.area_objective.enabled() {
            let def = self
                .objective
                .ok_or("Missing saved objective predecessor definition.")?;
            next.area_objective = {
                let portable_data = record.data_mut();
                portable_data.area_objective.migrate_population(
                    def,
                    &def.rebind(self.after)?,
                    portable_data.progression.wins,
                    portable_data.career,
                )
            }?;
        }
        if record.area_loot.enabled() {
            let def = self
                .loot
                .ok_or("Missing saved loot predecessor definition.")?;
            next.area_loot = if let Some(Expansion::Loot { loot, .. }) = self.expansion {
                record.area_loot.extend(def, loot)?
            } else {
                record
                    .area_loot
                    .migrate_population(def, &def.rebind(self.after)?)?
            };
        }
        if record.area_shop.enabled() {
            let def = self
                .shop
                .ok_or("Missing saved shop predecessor definition.")?;
            next.area_shop = if let Some(Expansion::Loot { shop, .. }) = self.expansion {
                record
                    .area_shop
                    .extend(def, shop.ok_or("Missing expanded shop.")?)?
            } else {
                record
                    .area_shop
                    .migrate_population(def, &def.rebind(self.after)?)?
            };
        }
        if let Some(Expansion::Regional { objective, loot }) = self.expansion {
            next.area_objective = objective
                .map(world_core::area_objective::Progress::new)
                .unwrap_or_default();
            next.area_loot = loot
                .map(world_core::area_loot::Binding::new)
                .unwrap_or_default();
            // Policy adoption preserves every pending drop, owned item and gil.
            if let Some(def) = loot {
                next.loot = def.prepare_pool(next.loot, next.progression.wins)?;
                next.wallet = next.wallet.prepare();
            }
        }
        next.area_motion.validate_scene_participants(
            self.after,
            &next.area_combat,
            &participants,
            self.collision,
            position,
        )?;
        next.validate()?;
        Ok(next.clone())
    }
}
