//! Initial nation home for each nation campaign. The campaign identity in
//! the journal chooses this default across restarts. re751: a home point the
//! character sets at a Home Point crystal (`world_core::warp_network`)
//! replaces it for the defeat return and Item Warp (`Host::home_target`).
//! Positions are engine-authored and collision checked (see
//! `world_core::campaign::STARTS`), not retail coordinate claims.
use crate::{checkpoint, save, saved_camera, snapshot, snapshot_checkpoint, Host};
pub use world_core::campaign::SOUTHERN_SAN_DORIA;
use world_core::{
    authority::Authority,
    campaign::{Campaign, Start},
};
/// The San d'Oria home, kept for the existing San d'Oria checks.
pub const POSITION: [f32; 3] = world_core::campaign::INITIAL_HOME;
/// Face the checked open corridor instead of backing the camera into its wall.
pub const CAMERA_YAW: f32 = std::f32::consts::FRAC_PI_2;
/// Home-arrival camera yaw per nation. Only San d'Oria has a checked wall
/// behind its home; the other homes keep the default orbit (engine-authored).
pub fn camera_yaw(campaign: Campaign) -> f32 {
    match campaign {
        Campaign::SanDoria => CAMERA_YAW,
        Campaign::Bastok | Campaign::Windurst => 0.,
    }
}
/// The checked home of a nation campaign: its start zone, ordinal and spawn.
pub fn home(campaign: Option<Campaign>) -> Option<Start> {
    campaign.map(Campaign::start)
}
impl Host {
    /// The home of this character's nation campaign, if it plays one.
    pub fn campaign_home(&self) -> Option<Start> {
        home(self.state().career.campaign())
    }
    pub(crate) fn warp_home(
        &mut self,
        mut destination: Authority,
        store: save::SaveStore,
        camera: save::Camera,
        nonce: u32,
    ) -> Result<save::Camera, String> {
        self.require_entry()?;
        let target = self
            .home_target()
            .ok_or("Item Warp requires a nation campaign home")?;
        if self.pending_service != Some(crate::ServicePermit::Warp(nonce))
            || self.state().item_use.ready() != Some(nonce)
            || !self.state().item_use_available
            || !destination.state().item_use_available
            || Some(store.zone) != target.scene()
        {
            return Err(
                "Item Warp requires the host's completed activation and checked home".into(),
            );
        }
        destination.state().validate_area_scene(store.zone)?;
        let (home, heading, yaw) = self
            .home_arrival(&destination, target)
            .map_err(|_| "Warp home differs from its checked campaign location".to_string())?;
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
            &(self.authority.paid_warp_checkpoint(nonce)?),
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
                yaw,
                pitch: 0.35,
                distance: 6.,
            },
        );
        let character = self
            .character
            .as_mut()
            .ok_or("No shared character for item Warp")?;
        let incoming = if current.zone == store.zone {
            outgoing.position = home;
            outgoing.motion = Default::default();
            outgoing.heading = heading;
            outgoing.yaw = yaw;
            destination.restore(checkpoint(&(outgoing.clone())))?;
            character.save(outgoing.clone())?;
            outgoing.clone()
        } else {
            let (candidate, incoming) = character.arrival_at(
                outgoing.clone(),
                base.clone(),
                Some((home, heading, yaw)),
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
    /// The scene a pending defeat return goes to: the set home point's
    /// (re751), else the campaign home's.
    pub fn pending_home(&self) -> Option<u64> {
        self.home_target()
            .filter(|_| self.pending_home)
            .and_then(crate::warp_network::HomeTarget::scene)
    }
    /// Only a successful defeated-player return intent grants this permit.
    /// Failed preparation/storage leaves the live source and disk untouched.
    pub fn return_home(
        &mut self,
        mut destination: Authority,
        store: save::SaveStore,
        camera: save::Camera,
    ) -> Result<save::Camera, String> {
        self.require_entry()?;
        if self.pending_home() != Some(store.zone) || self.state().health.hp != 0 {
            return Err("Home return requires the host's defeated-character permit.".into());
        }
        destination.state().validate_area_scene(store.zone)?;
        let target = self
            .home_target()
            .ok_or("Home return requires a nation campaign home.")?;
        let (home, heading, yaw) = self.home_arrival(&destination, target)?;
        let current = self
            .storage
            .as_ref()
            .ok_or("Home return requires character storage")?;
        if current.path.parent() != store.path.parent()
            || store
                .path
                .parent()
                .is_none_or(|p| save::SaveStore::new(p, store.zone).path != store.path)
        {
            return Err("Home destination must belong to the same character directory.".into());
        }
        // Monsters an event, a ??? or a master called up stay behind: the
        // saved visit holds the area without them.
        self.authority.abandon_quest_spawns()?;
        let recovered = self.authority.recovered_checkpoint()?;
        let mut outgoing = snapshot_checkpoint(&(recovered), current.zone, camera);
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
                yaw,
                pitch: 0.35,
                distance: 6.,
            },
        );
        let character = self
            .character
            .as_mut()
            .ok_or("No shared character for home return")?;
        let incoming = if current.zone == store.zone {
            outgoing.position = home;
            outgoing.heading = heading;
            outgoing.yaw = yaw;
            destination.restore(checkpoint(&(outgoing.clone())))?;
            character.save(outgoing.clone())?;
            outgoing.clone()
        } else {
            let (candidate, incoming) = character.arrival_at(
                outgoing.clone(),
                base.clone(),
                Some((home, heading, yaw)),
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
        self.pending_home = false;
        self.pending_service = None;
        self.pending_exit = None;
        Ok(saved_camera(&(incoming)))
    }
}
