//! re813: the host side of a same-area re-entry (`world_core::reentry`,
//! retail's `setPos` into the zone the character stands in).
//!
//! The authority leaves a session request when a step ends that way. Once
//! the dialogue that showed the step has closed the host turns it into a
//! service permit (one departure, nothing else may act); the viewer
//! prepares the same area again (a fresh load, as for any zone-in) and the
//! host commits departure and arrival in one character journal
//! transaction: the departing checkpoint (every round, battle and trial
//! ended as a warp ends them; a quest monster an event called up leaves
//! first) restored into the prepared area at the request's point, checked
//! on its own collision. The population is the departure's (retail keeps
//! the zone up), and the area's arrival hooks then run with the area
//! itself as the one left (WotG mission 4's 152 and 153; the Crystal War
//! hook too, which keeps a must-zone mark: LandSandBoat's `mustZone`
//! holds the zone it was set in, so only another zone clears it). re814:
//! WotG mission 7's open battlefield is carried across (its entry into the
//! arena is a re-entry), so its arrival calls Galarhigg up.
use crate::{checkpoint, save, saved_camera, snapshot_checkpoint, Host, ServicePermit};
use world_core::authority::Authority;
use world_core::reentry::Request;

impl Host {
    /// The live re-entry request, once the dialogue that took it has
    /// closed.
    pub(crate) fn poll_reentry(&mut self) -> bool {
        let Some(request) = self.state().reentry else {
            return false;
        };
        if self.state().paused || self.state().conversation.is_open() {
            return false;
        }
        self.pending_service = Some(ServicePermit::ReEntry(request));
        self.authority.suspend();
        true
    }
    pub(crate) fn reenter(
        &mut self,
        mut destination: Authority,
        store: save::SaveStore,
        camera: save::Camera,
        request: Request,
    ) -> Result<save::Camera, String> {
        self.require_entry()?;
        self.configure_experiment_destination(&mut destination)?;
        if self.pending_service != Some(ServicePermit::ReEntry(request))
            || self.state().reentry != Some(request)
        {
            return Err("Re-entry requires the host's live permit".into());
        }
        let current = self
            .storage
            .as_ref()
            .ok_or("Re-entry requires character storage")?;
        let zone = request.zone();
        if current.zone != store.zone
            || current.path != store.path
            || world_core::warp_network::scene(zone) != Some(store.zone)
            || destination
                .state()
                .area
                .as_ref()
                .is_none_or(|a| a.binding().area_ordinal != zone)
        {
            return Err("Re-entry must prepare the area the character stands in".into());
        }
        destination.state().validate_area_scene(store.zone)?;
        let position =
            world_core::warp_network::arrival(&destination.state().collision, request.at)
                .ok_or("The re-entry point does not stand on the area's floor")?;
        let heading = request.at.heading;
        let yaw = (heading + std::f32::consts::TAU).rem_euclid(std::f32::consts::TAU)
            - std::f32::consts::PI;
        // A quest monster an event called up leaves with the departure
        // (retail despawns it on zone-out).
        self.authority.dismiss_quest_spawns()?;
        let mut outgoing = snapshot_checkpoint(
            &(self.authority.reentry_checkpoint(request)?),
            current.zone,
            camera,
        );
        // Effects cannot cross a zone transaction (as a crossing retires
        // them); the paid clocks stay.
        outgoing.fire_witness.retire();
        outgoing.bard_runtime.depart_player();
        outgoing.bard_tempo.depart_player();
        outgoing.retire_ambient()?;
        outgoing.position = position.to_array();
        outgoing.motion = Default::default();
        outgoing.heading = heading;
        outgoing.yaw = yaw;
        let character = self
            .character
            .as_mut()
            .ok_or("No shared character for the re-entry")?;
        destination.restore(checkpoint(&(outgoing.clone())))?;
        character.save(outgoing.clone())?;
        // re814: WotG mission 7's battlefield stays open across its own
        // re-entries (its entry), before the arrival calls Galarhigg up.
        destination.carry_wings_field(self.authority.state().wings_field);
        // The zone-in: the area's arrival hooks, from the area itself.
        destination.wings_arrival(Some(zone));
        destination.crystal_war_arrival(Some(zone));
        destination.soa_arrival(Some(zone));
        destination.carry_abyssea(self.authority.state().abyssea_visit);
        self.publish_presentation(None);
        self.authority = destination.with_session(self.authority.state());
        self.storage = Some(store);
        self.pending_service = None;
        self.pending_exit = None;
        self.pending_line = None;
        self.pending_home = false;
        Ok(saved_camera(&(outgoing)))
    }
}
