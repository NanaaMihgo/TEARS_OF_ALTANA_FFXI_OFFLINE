//! Host-owned save anchors. Presentation bytes never replace gameplay fields.
use super::*;
static EPOCH: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

impl Host {
    pub(crate) fn prepare_presentation_snapshot(
        &self,
        store: &save::SaveStore,
        camera: save::Camera,
    ) -> Result<save::Snapshot, String> {
        self.require_entry()?;
        if self.holla_retreat_pending() {
            return Err("Complete or cancel Holla withdrawal before saving".into());
        }
        if self.state().puppetmaster_instance.active() && self.character.is_none() {
            return Err("An active instance requires the shared character journal".into());
        }
        let store = self.store(store)?;
        let snapshot = snapshot(self.state(), store.zone, camera);
        snapshot.validate()?;
        Ok(snapshot)
    }
    pub(crate) fn commit_presentation_snapshot(
        &mut self,
        store: &save::SaveStore,
        frozen: save::Snapshot,
        payload: Option<Vec<u8>>,
    ) -> Result<(), String> {
        let camera = save::Camera {
            yaw: frozen.yaw,
            pitch: frozen.pitch,
            distance: frozen.distance,
        };
        if self.prepare_presentation_snapshot(store, camera)? != frozen {
            return Err("Prepared save no longer matches the frozen host".into());
        }
        if let Some(character) = &mut self.character {
            character.save_presented(frozen, payload)
        } else {
            let presentation = payload
                .map(|bytes| presentation::Capsule::new(&frozen, 0, bytes))
                .transpose()?;
            self.store(store)?.write_bundle(&presentation::SavedBundle {
                gameplay: frozen,
                presentation,
            })
        }
    }
    /// After a prepared save was written or given up.
    pub(crate) fn recall_after_save(&mut self) {
        if let Err(error) = self.authority.recall_quest_spawns() {
            log::warn!("after the save: {error}");
        }
    }
    pub(crate) fn publish_presentation(&mut self, capsule: Option<presentation::Capsule>) {
        self.presentation_epoch = EPOCH.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.restored_presentation=capsule.filter(|capsule| {
            let valid=self.world_selection()==Some(capsule.selection())
                && self.state().clock.ticks()==capsule.tick()
                && self.state().area.as_ref().map_or(0,|a|a.identity())==capsule.area_identity();
            if !valid { log::warn!("saved optional presentation differs from admitted world/tick; presentation will restart"); }
            valid
        });
    }
    pub fn presentation_epoch(&self) -> u64 {
        self.presentation_epoch
    }
    pub fn restored_presentation(&self) -> Option<&presentation::Capsule> {
        self.restored_presentation.as_ref()
    }
}
