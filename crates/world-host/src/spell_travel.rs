//! Paid spell transport commits departure and arrival in one character journal transaction.
use crate::{checkpoint, save, saved_camera, snapshot, snapshot_checkpoint, Host};
use world_core::authority::Authority;
impl Host {
    pub(crate) fn poll_spell_travel(&mut self) -> Result<bool, String> {
        let Some(spell) = self.state().real_magic.spell_travel() else {
            return Ok(false);
        };
        if self.state().paused {
            return Ok(false);
        }
        let area = self
            .state()
            .area
            .as_ref()
            .ok_or("Travel source missing")?
            .binding()
            .area_ordinal;
        let scene = world_core::spell_travel::destination(spell, area)
            .ok_or("Spell destination is unavailable")?;
        self.pending_service = Some(crate::ServicePermit::Spell(spell, scene));
        self.authority.suspend();
        Ok(true)
    }
    pub(crate) fn spell_arrive(
        &mut self,
        mut destination: Authority,
        store: save::SaveStore,
        camera: save::Camera,
        spell: world_core::spellbook::Spell,
        scene: u64,
    ) -> Result<save::Camera, String> {
        self.require_entry()?;
        self.configure_experiment_destination(&mut destination)?;
        if self.pending_service != Some(crate::ServicePermit::Spell(spell, scene))
            || self.state().real_magic.spell_travel() != Some(spell)
            || store.zone != scene
        {
            return Err(
                "Spell travel requires the host's completed activation and checked home".into(),
            );
        }
        destination.state().validate_area_scene(store.zone)?;
        let area = self
            .state()
            .area
            .as_ref()
            .ok_or("Missing travel source")?
            .binding()
            .area_ordinal;
        if world_core::spell_travel::destination(spell, area) != Some(scene)
            || destination.state().area.as_ref().is_none_or(|a| {
                Some(a.binding().area_ordinal)
                    != world_core::spell_travel::destination_area(spell, area)
            })
        {
            return Err("Spell destination differs from registered route".into());
        }
        let position = destination.state().spawn.to_array();
        let current = self
            .storage
            .as_ref()
            .ok_or("Warp requires character storage")?;
        if current.path.parent() != store.path.parent()
            || store
                .path
                .parent()
                .is_none_or(|p| save::SaveStore::new(p, store.zone).path != store.path)
        {
            return Err("Warp destination must belong to this character".into());
        }
        // Monsters an event, a ??? or a master called up stay behind: the
        // saved visit holds the area without them.
        self.authority.abandon_quest_spawns()?;
        let mut outgoing = snapshot_checkpoint(
            &(self.authority.spell_travel_checkpoint(spell)?),
            current.zone,
            camera,
        );
        if let Some(def) = destination.state().area_shop_def.as_ref() {
            outgoing.wallet = outgoing.wallet.prepare();
            outgoing.loot = def.prepare_pool(outgoing.loot, outgoing.progression.wins)?;
        }
        if let Some(def) = destination.state().area_loot_def.as_ref() {
            outgoing.loot = def.prepare_pool(outgoing.loot, outgoing.progression.wins)?;
        }
        let base = snapshot(
            destination.state(),
            store.zone,
            save::Camera {
                yaw: 0.,
                pitch: 0.35,
                distance: 6.,
            },
        );
        let character = self
            .character
            .as_mut()
            .ok_or("No shared character for spell travel")?;
        let incoming = if current.zone == store.zone {
            outgoing.position = position;
            outgoing.motion = Default::default();
            outgoing.heading = 0.;
            outgoing.yaw = 0.;
            destination.restore(checkpoint(&(outgoing.clone())))?;
            character.save(outgoing.clone())?;
            outgoing.clone()
        } else {
            let (candidate, incoming) = character.arrival_at(
                outgoing.clone(),
                base.clone(),
                Some((position, 0., 0.)),
                destination.state().area_objective_def.as_deref(),
                destination.state().area_loot_def.as_deref(),
                destination.state().area_shop_def.as_deref(),
            )?;
            destination.restore(checkpoint(&(incoming)))?;
            character.commit(candidate)?;
            incoming
        };
        self.authority = destination.with_session(self.authority.state());
        self.storage = Some(store);
        self.pending_service = None;
        self.pending_exit = None;
        self.pending_home = false;
        Ok(saved_camera(&(incoming)))
    }
}
