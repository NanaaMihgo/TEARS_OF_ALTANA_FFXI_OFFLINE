//! Atomic, explicitly authored living withdrawal from Holla only.
use super::*;
use world_core::promathia_zones::ArenaPassage;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Permit {
    epoch: u64,
    tick: u64,
    population: u64,
    sequence: u64,
    remaining: u32,
    resume: bool,
}
pub(super) struct Departure {
    pub checkpoint: Checkpoint,
    pub paused: bool,
}

impl Host {
    fn holla_return_edge(&self) -> Result<connections::Exit, String> {
        let p = ArenaPassage::SpireToHolla;
        let edge = self
            .connections
            .typed_edge(&p.row())
            .ok_or("Holla withdrawal requires its existing typed return passage")?;
        if edge.source() != p.source_scene() || edge.destination() != p.destination_scene() {
            return Err("Holla withdrawal passage has wrong endpoints".into());
        }
        Ok(edge)
    }
    pub(super) fn request_holla_retreat(
        &mut self,
        bytes: &[u8],
        epoch: u64,
        resume: bool,
    ) -> Result<bool, String> {
        if epoch == 0
            || epoch != self.presentation_epoch
            || self.character.is_none()
            || self
                .selection
                .is_some_and(|s| s.variant != WorldVariant::Ordinary)
            || self.state().holla_retreat_blocker().is_some()
        {
            return Ok(false);
        }
        let edge = self.holla_return_edge()?;
        if self
            .storage
            .as_ref()
            .is_none_or(|s| s.zone != edge.source())
        {
            return Ok(false);
        }
        // Only an ordinary accepted intent consumes its sequence. The core
        // leaves all gameplay untouched; pending loading freezes host ticks.
        if !self.authority.receive(bytes)? {
            return Ok(false);
        }
        let state = self.state();
        let permit = Permit {
            epoch,
            tick: state.clock.ticks(),
            population: state.area.as_ref().unwrap().identity(),
            sequence: self.authority.next_sequence(),
            remaining: state.cop_battlefields.active().unwrap().1,
            resume,
        };
        self.pending_service = Some(ServicePermit::HollaRetreat(permit));
        self.authority.suspend();
        Ok(true)
    }
    pub(super) fn holla_retreat_arrive(
        &mut self,
        destination: Authority,
        store: save::SaveStore,
        camera: save::Camera,
        selection: WorldSelection,
        permit: Permit,
    ) -> Result<save::Camera, String> {
        let state = self.state();
        if self.pending_service != Some(ServicePermit::HollaRetreat(permit))
            || self.presentation_epoch != permit.epoch
            || state.clock.ticks() != permit.tick
            || self.authority.next_sequence() != permit.sequence
            || state
                .area
                .as_ref()
                .is_none_or(|a| a.identity() != permit.population)
            || state
                .cop_battlefields
                .active()
                .is_none_or(|(_, r)| r != permit.remaining)
            || state.holla_retreat_blocker().is_some()
        {
            return Err("Holla withdrawal permit no longer matches the active source".into());
        }
        let p = ArenaPassage::SpireToHolla;
        let edge = self.holla_return_edge()?;
        if selection != WorldSelection::ordinary(p.destination_scene())
            || store.zone != p.destination_scene()
            || !destination.state().cop_available
            || !destination.state().cop_spires
            || destination.state().area.as_ref().is_none_or(|a| {
                a.binding().scene != p.destination_scene()
                    || a.binding().area_ordinal != p.destination_area()
            })
        {
            return Err(
                "Holla withdrawal requires the ordinary linked Promyvion destination".into(),
            );
        }
        let departure = Departure {
            checkpoint: self.authority.holla_retreat_checkpoint()?,
            paused: self.state().paused && !permit.resume,
        };
        // Standard arrival validates ground, portable progress, both world
        // records, and journal CAS before publishing any changed authority.
        let camera = self.arrive_world_with_departure(
            destination,
            store,
            camera,
            Some(edge),
            None,
            Some(departure),
        )?;
        self.authority.holla_retreat_notice();
        Ok(camera)
    }
    pub(super) fn holla_retreat_pending(&self) -> bool {
        matches!(self.pending_service, Some(ServicePermit::HollaRetreat(_)))
    }
}
