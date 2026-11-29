//! Explicit correction of a misidentified landscape. Character rewards are retained;
//! only world identity and supported positions change, with an exact journal backup.
use crate::save::Snapshot;
use world_core::{area::Definition, collision::CollisionWorld};

pub struct Change<'a> {
    pub before: &'a Definition,
    pub after: &'a Definition,
    pub collision: &'a CollisionWorld,
    pub objective: Option<&'a world_core::area_objective::Definition>,
    pub loot: Option<&'a world_core::area_loot::Definition>,
    pub shop: Option<&'a world_core::area_shop::Definition>,
}
impl Change<'_> {
    pub fn validate(&self) -> Result<(), String> {
        let (before, after) = (self.before.binding(), self.after.binding());
        if before.scene == after.scene
            || before.area_ordinal != after.area_ordinal
            || before.entity_slot != after.entity_slot
            || self.before.actors().len() != self.after.actors().len()
            || self.before.actors().iter().any(|a| {
                self.after.actor(a.id).is_none_or(|b| {
                    a.name != b.name
                        || a.source_row != b.source_row
                        || a.role != b.role
                        || a.radius != b.radius
                        || a.height != b.height
                })
            })
        {
            return Err(
                "Landscape correction must retain the area and every actor identity/body/role."
                    .into(),
            );
        }
        world_core::landscapes::validate(self.after)?;
        self.after.validate_scene(after.scene, self.collision)?;
        for result in [
            self.objective.map(|d| d.validate_area(self.before)),
            self.loot.map(|d| d.validate_area(self.before)),
            self.shop.map(|d| d.validate_area(self.before)),
        ]
        .into_iter()
        .flatten()
        {
            result?;
        }
        Ok(())
    }
    pub(crate) fn validate_current(&self, record: Snapshot) -> Result<(), String> {
        self.validate()?;
        record.validate()?;
        if record.zone != self.after.binding().scene
            || record.area_identity != self.after.identity()
        {
            return Err("Installed corrected landscape differs from the saved population.".into());
        }
        record
            .area_combat
            .validate_definition(self.after, record.practice)?;
        if record.area_objective.enabled() {
            record.area_objective.validate_definition(
                &self
                    .objective
                    .ok_or("Missing objective predecessor")?
                    .rebind(self.after)?,
                record.progression.wins,
                record.career,
            )?;
        }
        if record.area_loot.enabled()
            && record.area_loot
                != world_core::area_loot::Binding::new(
                    &self
                        .loot
                        .ok_or("Missing loot predecessor")?
                        .rebind(self.after)?,
                )
        {
            return Err("Corrected loot differs.".into());
        }
        if record.area_shop.enabled()
            && record.area_shop
                != world_core::area_shop::Binding::new(
                    &self
                        .shop
                        .ok_or("Missing shop predecessor")?
                        .rebind(self.after)?,
                )
        {
            return Err("Corrected shop differs.".into());
        }
        record.area_motion.validate_scene(
            self.after,
            &record.area_combat,
            record.practice,
            self.collision,
            record.position.into(),
        )?;
        Ok(())
    }
    pub(crate) fn apply(&self, mut record: Snapshot) -> Result<Snapshot, String> {
        self.validate()?;
        record.validate()?;
        if record.zone != self.before.binding().scene
            || record.area_identity != self.before.identity()
            || !world_core::campaign::nation_play(record.career.campaign())
            || record.battle_group != world_core::battle_group::Group::default()
        {
            return Err("Landscape correction requires the exact saved campaign predecessor and no battlefield.".into());
        }
        record
            .area_combat
            .validate_definition(self.before, record.practice)?;
        let mut next = record.clone();
        next.zone = self.after.binding().scene;
        next.fire_witness = next.fire_witness.without_admission();
        next.area_identity = self.after.identity();
        next.position = self
            .after
            .spawn()
            .ok_or("Corrected landscape requires a supported arrival")?
            .to_array();
        next.motion = world_core::falling::Motion::Grounded;
        next.area_motion = world_core::area_motion::Motion::from_population(
            self.after,
            &record.area_combat,
            record.practice,
        );
        if record.area_objective.enabled() {
            let d = self.objective.ok_or("Missing objective predecessor")?;
            next.area_objective = {
                let portable_data = record.data_mut();
                portable_data.area_objective.migrate_population(
                    d,
                    &d.rebind(self.after)?,
                    portable_data.progression.wins,
                    portable_data.career,
                )
            }?;
        }
        if record.area_loot.enabled() {
            let d = self.loot.ok_or("Missing loot predecessor")?;
            next.area_loot = record
                .area_loot
                .migrate_population(d, &d.rebind(self.after)?)?;
        }
        if record.area_shop.enabled() {
            let d = self.shop.ok_or("Missing shop predecessor")?;
            next.area_shop = record
                .area_shop
                .migrate_population(d, &d.rebind(self.after)?)?;
        }
        self.validate_current(next.clone())?;
        Ok(next.clone())
    }
}
