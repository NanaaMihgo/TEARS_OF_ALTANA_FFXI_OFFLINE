//! re751: the host side of the Home Point, Survival Guide and outpost warps
//! (`world_core::warp_network`).
//!
//! A warp the authority accepted leaves a session request; once the site's
//! dialogue has closed the host turns it into a service permit (one
//! departure, nothing else may act), the viewer prepares the destination
//! area and the host commits departure, fee and arrival in one character
//! journal transaction. The arrival is the table's point checked on the
//! destination's own collision (`warp_network::arrival`); a destination
//! whose point does not stand there is refused and nothing is spent.
use crate::{checkpoint, save, saved_camera, snapshot, snapshot_checkpoint, Host, ServicePermit};
use world_core::authority::Authority;
use world_core::warp_network as wn;

/// Where a home return or Item Warp lands: the set home point, else the
/// campaign home.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum HomeTarget {
    HomePoint(u8),
    Campaign(world_core::campaign::Start),
}
impl HomeTarget {
    pub(crate) fn scene(self) -> Option<u64> {
        match self {
            Self::HomePoint(hp) => wn::scene(
                wn::destination(wn::Key {
                    network: wn::Network::HomePoint,
                    index: hp,
                })?
                .arrival
                .zone,
            ),
            Self::Campaign(start) => Some(start.scene),
        }
    }
}

impl Host {
    /// The home a defeat return or Item Warp carries this character to: the
    /// set home point when the engine carries its area and the area gate
    /// lets the character in, else the nation campaign home (whose rules
    /// are unchanged).
    pub(crate) fn home_target(&self) -> Option<HomeTarget> {
        let start = self.campaign_home()?;
        let state = self.state();
        Some(
            state
                .warp_book
                .home()
                .filter(|hp| {
                    wn::destination(wn::Key {
                        network: wn::Network::HomePoint,
                        index: *hp,
                    })
                    .is_some_and(|d| {
                        wn::carried(d.arrival.zone) && state.warp_gate(d.arrival.zone).is_none()
                    })
                })
                .map_or(HomeTarget::Campaign(start), HomeTarget::HomePoint),
        )
    }
    /// The checked arrival of a home target in a prepared destination.
    pub(crate) fn home_arrival(
        &self,
        destination: &Authority,
        target: HomeTarget,
    ) -> Result<([f32; 3], f32, f32), String> {
        match target {
            HomeTarget::Campaign(start) => {
                if destination.state().spawn.to_array() != start.home
                    || destination
                        .state()
                        .area
                        .as_ref()
                        .is_none_or(|a| a.binding().area_ordinal != start.area_ordinal)
                {
                    return Err(
                        "The campaign home location differs from its checked town entry.".into(),
                    );
                }
                let yaw = crate::home_point::camera_yaw(start.campaign);
                Ok((start.home, start.heading, yaw))
            }
            HomeTarget::HomePoint(hp) => {
                let d = wn::destination(wn::Key {
                    network: wn::Network::HomePoint,
                    index: hp,
                })
                .ok_or("Unknown home point")?;
                checked_arrival(destination, d)
            }
        }
    }
    /// The live warp request, once the dialogue that took it has closed.
    pub(crate) fn poll_warp_network(&mut self) -> bool {
        let Some(request) = self.state().warp_request else {
            return false;
        };
        if self.state().paused || self.state().conversation.is_open() {
            return false;
        }
        self.pending_service = Some(ServicePermit::Network(request.key));
        self.authority.suspend();
        true
    }
    /// A request lapses once the player leaves its site or its scene.
    pub(crate) fn lapse_warp_network(&mut self) {
        if let Some(r) = self.state().warp_request {
            let scene = self.state().area.as_ref().map(|a| a.binding().scene);
            if scene.is_none_or(|scene| !r.holds(scene, self.state().player.position)) {
                self.authority.clear_warp_request();
            }
        }
    }
    pub(crate) fn network_arrive(
        &mut self,
        mut destination: Authority,
        store: save::SaveStore,
        camera: save::Camera,
        key: wn::Key,
    ) -> Result<save::Camera, String> {
        self.require_entry()?;
        self.configure_experiment_destination(&mut destination)?;
        let request = self
            .state()
            .warp_request
            .filter(|r| r.key == key)
            .ok_or("The warp request is no longer live; nothing was spent")?;
        let d = wn::destination(key).ok_or("Unknown warp destination")?;
        if self.pending_service != Some(ServicePermit::Network(key))
            || wn::scene(d.arrival.zone) != Some(store.zone)
        {
            return Err("Warp arrival requires the host's live permit and checked route".into());
        }
        if let Some(reason) = self.state().warp_gate(d.arrival.zone) {
            return Err(reason.into());
        }
        destination.state().validate_area_scene(store.zone)?;
        let (position, heading, yaw) = checked_arrival(&destination, d)?;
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
            &(self.authority.paid_warp_network_checkpoint(request)?),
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
            .ok_or("No shared character for the warp")?;
        let incoming = if current.zone == store.zone {
            outgoing.position = position;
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
                Some((position, heading, yaw)),
                destination.state().area_objective_def.as_deref(),
                destination.state().area_loot_def.as_deref(),
                destination.state().area_shop_def.as_deref(),
            )?;
            destination.restore(checkpoint(&(incoming)))?;
            character.commit(candidate)?;
            incoming
        };
        // re803: a warp within one Abyssea area (a conflux, the searing
        // ward's return) keeps the visit's clock.
        destination.carry_abyssea(self.authority.state().abyssea_visit);
        // re816: Seekers of Adoulin's arrivals hold for a warp too (Onward
        // to Adoulin's passage into Ceizak Battlegrounds; a Home Point or
        // Waypoint into Western Adoulin), as retail's `onZoneIn`.
        let left = self
            .authority
            .state()
            .area
            .as_ref()
            .map(|a| a.binding().area_ordinal);
        let channels = |d: &Authority| {
            (
                d.state().maw_event.map(|m| m.2),
                d.state().sandoria_event.map(|c| c.serial),
            )
        };
        let quiet = channels(&destination);
        destination.soa_arrival(left);
        // re842: a story instance's passage (`gate_passages`) is a zone-in
        // for the quests and missions too (retail's `onZoneIn` and the
        // instance's entry): In a Haze of Glory's 33 back in Garlaige
        // Citadel [S], Light in the Darkness's 902, mission 14's Batallia
        // Downs [S] arrivals, and the instance battles on the way in.
        // So is the end of a scene that carries the character on, and the way
        // into the Walk of Echoes (`level99_areas`).
        if (key.network == wn::Network::Waypoint
            && world_core::gate_passages::by_index(key.index).is_some())
            || key.network == wn::Network::Level99
        {
            destination.wings_arrival(left);
            destination.crystal_war_arrival(left);
        }
        // Rhapsodies of Vana'diel's arrival scenes hold for a warp too (The
        // Beginning's passage into Norg, a Home Point into a nation town or
        // Port Jeuno), unless another line's scene plays.
        if channels(&destination) == quiet {
            destination.rov_arrival(left);
        }
        self.authority = destination.with_session(self.authority.state());
        self.storage = Some(store);
        self.pending_service = None;
        self.pending_exit = None;
        self.pending_home = false;
        Ok(saved_camera(&(incoming)))
    }
}

/// The destination's arrival on its own loaded collision, facing as the
/// table faces it.
fn checked_arrival(
    destination: &Authority,
    d: &wn::Destination,
) -> Result<([f32; 3], f32, f32), String> {
    let state = destination.state();
    if state
        .area
        .as_ref()
        .is_none_or(|a| a.binding().area_ordinal != d.arrival.zone)
    {
        return Err("Warp destination area differs from its table".into());
    }
    let p = wn::warp_arrival(&state.collision, d)
        .ok_or("The warp arrival does not stand on the destination floor; nothing was spent")?;
    let heading = d.arrival.heading;
    let yaw =
        (heading + std::f32::consts::TAU).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
    Ok((p.to_array(), heading, yaw))
}
