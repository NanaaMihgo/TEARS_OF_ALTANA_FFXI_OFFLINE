//! Saves across a rebuild from a patched install.
//!
//! An area's identity covers what the install gives it: the scene (the zone
//! file's fingerprint), the fingerprints of the whole entity-name and
//! area-name tables (`world_core::area::Binding`), and each actor's name and
//! source row. A client update that adds one NPC anywhere in a zone's name
//! table, or one new zone, changes the identity of every area that reads that
//! table, and saves record the identity of each area a character visited.
//!
//! A [`Change`] pairs an area of the previous build (`before`) with the same
//! area of the new build (`after`) and moves a saved record from one to the
//! other when they differ only in what the install gives:
//!
//! * accepted: other table fingerprints (`entity_source`, `area_source`,
//!   per-actor sources), other actor names and source rows (a renamed row, a
//!   row that moved), and actors the new build left out (`compat.tsv` `off`:
//!   their id or rig no longer resolves). A left-out actor's own per-actor
//!   state (its respawn timer, pose and steal claim) is dropped; nothing of
//!   the character (levels, items, gil, missions, rewards, position) changes.
//!   Also an actor whose home the new build moved (the same role and body,
//!   [`Change::relocated`]): its saved pose is dropped and it stands at its
//!   new home; its respawn timer and everything else of it is kept.
//! * refused, the save untouched: another scene (a changed zone file), another
//!   area ordinal, name-table slot or entry point; an actor of `after` that
//!   `before` does not hold or holds with another role or body (radius,
//!   height); an objective, loot or shop service the save uses that changed
//!   (a left-out actor was its target, giver or drop); a record saved during
//!   a fight or cast (finish it in the previous build first). A character who
//!   was resting stands up.
//!
//! `world_host::journal::Store::rebase_sources` applies every change to a
//! character's journal as one revision, after an exact backup of the
//! previous journal (`<journal>.before-migration-r<revision>-<hash>.bak`).
use crate::save::Snapshot;
use glam::Vec3;
use world_core::{
    area::Definition, area_loot, area_objective, area_shop, collision::CollisionWorld,
};

/// A service definition (objective, loot or shop) of both builds.
pub struct Pair<'a, T> {
    pub before: Option<&'a T>,
    pub after: Option<&'a T>,
}
impl<T> Default for Pair<'_, T> {
    fn default() -> Self {
        Self {
            before: None,
            after: None,
        }
    }
}

pub struct Change<'a> {
    pub before: &'a Definition,
    pub after: &'a Definition,
    /// The scene's collision (both builds share the scene).
    pub collision: &'a CollisionWorld,
    pub objective: Pair<'a, area_objective::Definition>,
    pub loot: Pair<'a, area_loot::Definition>,
    pub shop: Pair<'a, area_shop::Definition>,
}

impl Change<'_> {
    /// The actors of `before` that `after` left out.
    pub fn left_out(&self) -> Vec<u32> {
        self.before
            .actors()
            .iter()
            .filter(|a| self.after.actor(a.id).is_none())
            .map(|a| a.id)
            .collect()
    }

    /// The actors both builds hold whose home the new build moved.
    pub fn relocated(&self) -> Vec<u32> {
        self.after
            .actors()
            .iter()
            .filter(|a| self.before.actor(a.id).is_some_and(|b| b.home != a.home))
            .map(|a| a.id)
            .collect()
    }

    pub fn validate(&self) -> Result<(), String> {
        let (before, after) = (self.before.binding(), self.after.binding());
        if self.before.identity() == self.after.identity() {
            return Err("The area did not change; nothing to rebase.".into());
        }
        if before.scene != after.scene {
            return Err(
                "The area's zone file changed; a save cannot move to another landscape here."
                    .into(),
            );
        }
        if before.area_ordinal != after.area_ordinal
            || before.entity_slot != after.entity_slot
            || self.before.spawn() != self.after.spawn()
        {
            return Err("The rebuilt area is another area or entry point.".into());
        }
        for a in self.after.actors() {
            let same = self
                .before
                .actor(a.id)
                .is_some_and(|b| a.role == b.role && a.radius == b.radius && a.height == b.height);
            if !same {
                return Err(format!(
                    "Actor {:#010x} is new or has another role or body in the rebuilt area.",
                    a.id
                ));
            }
        }
        self.before.validate_scene(before.scene, self.collision)?;
        self.after.validate_scene(after.scene, self.collision)?;
        if let Some(d) = self.objective.before {
            d.validate_area(self.before)?;
        }
        if let Some(d) = self.objective.after {
            d.validate_area(self.after)?;
        }
        if let Some(d) = self.loot.before {
            d.validate_area(self.before)?;
        }
        if let Some(d) = self.loot.after {
            d.validate_area(self.after)?;
        }
        if let Some(d) = self.shop.before {
            d.validate_area(self.before)?;
        }
        if let Some(d) = self.shop.after {
            d.validate_area(self.after)?;
        }
        Ok(())
    }

    /// Whether `record` is a save of `before` (the records this change moves).
    pub fn applies_to(&self, record: &Snapshot) -> bool {
        record.zone == self.before.binding().scene && record.area_identity == self.before.identity()
    }

    pub(crate) fn validate_current(&self, record: &Snapshot) -> Result<(), String> {
        record.validate()?;
        if record.zone != self.after.binding().scene
            || record.area_identity != self.after.identity()
        {
            return Err("The rebased record is not bound to the rebuilt area.".into());
        }
        if record.area_combat.enabled() {
            record
                .area_combat
                .validate_definition(self.after, record.practice)?;
        }
        Ok(())
    }

    /// The record moved to `after`. The caller has checked that the record
    /// was saved outside a fight or cast (`journal::safe_departure`) and has
    /// ended a rest.
    pub(crate) fn apply(&self, mut record: Snapshot) -> Result<Snapshot, String> {
        self.validate()?;
        record.validate()?;
        if !self.applies_to(&record) {
            return Err("The save is not of this area's previous build.".into());
        }
        let left_out = self.left_out();
        let scene = self.before.binding().scene;
        let (old, new) = (self.before.identity(), self.after.identity());
        let mut next = record.clone();
        next.fire_witness = next.fire_witness.without_admission();
        next.area_identity = new;
        let data = next.data_mut();
        data.pets.rebind_population(record.zone, old, new);
        data.beastmaster.rebind_population(record.zone, old, new);
        next.enmity.rebind_population(scene, old, new)?;
        next.weapon_skill_effects
            .rebind_population(scene, old, new)?;
        next.ambient.rebind_population(scene, old, new)?;
        if record.area_combat.enabled() {
            next.area_combat =
                record
                    .area_combat
                    .rebase(self.before, self.after, record.practice)?;
        }
        next.area_motion = record.area_motion.rebase(
            self.after,
            &next.area_combat,
            record.practice,
            &self.relocated(),
        )?;
        if record.steal.enabled() {
            next.steal_claims = record.steal_claims.rebase(self.before, self.after)?;
        }
        let changed = |what: &str| {
            format!(
                "Its {what} changed in this build{}; keep playing the previous build.",
                if left_out.is_empty() {
                    String::new()
                } else {
                    format!(" (it left out {} actor(s))", left_out.len())
                }
            )
        };
        if record.area_objective.enabled() {
            let (Some(before), Some(after)) = (self.objective.before, self.objective.after) else {
                return Err(changed("objective"));
            };
            next.area_objective = {
                let portable_data = record.data_mut();
                portable_data.area_objective.migrate_population(
                    before,
                    after,
                    portable_data.progression.wins,
                    portable_data.career,
                )
            }
            .map_err(|_| changed("objective"))?;
        }
        if record.area_loot.enabled() {
            let (Some(before), Some(after)) = (self.loot.before, self.loot.after) else {
                return Err(changed("loot"));
            };
            next.area_loot = record
                .area_loot
                .migrate_population(before, after)
                .map_err(|_| changed("loot"))?;
        }
        if record.area_shop.enabled() {
            let (Some(before), Some(after)) = (self.shop.before, self.shop.after) else {
                return Err(changed("shop"));
            };
            next.area_shop = record
                .area_shop
                .migrate_population(before, after)
                .map_err(|_| changed("shop"))?;
        }
        if next.area_motion.enabled() {
            let participants: Vec<_> = std::iter::once(record.practice)
                .chain(record.ambient.rounds())
                .collect();
            next.area_motion.validate_scene_participants(
                self.after,
                &next.area_combat,
                &participants,
                self.collision,
                Vec3::from(record.position),
            )?;
        }
        next.validate()?;
        self.validate_current(&next)?;
        Ok(next)
    }
}
