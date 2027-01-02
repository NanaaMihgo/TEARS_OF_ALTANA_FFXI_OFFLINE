//! Embedded host sessions and own-format durable records, independent of rendering.
//! Bounded local character roster; remote login/transport/accounts remain open.
// The append-only save extent chain now exceeds rustc's default query depth.
#![recursion_limit = "256"]
/// re823: the saves folder's other characters as companions (read-only).
pub mod alter_egos;
mod character;
pub mod chat;
pub mod connections;
pub mod events_seen;
mod holla_retreat;
pub mod home_point;
pub mod identity;
pub mod journal;
mod kazham;
pub mod landscape_migration;
/// re833: offer answers kept beside a save (Steamed Rams' decline).
mod mission_progress;
pub mod source_rebase;
// re839: the coalition desk beside the save.
mod coalition_desk;
// re846: kept items and titles beside the save.
pub mod extras;
// re876: crafting skills, ranks and satchel beside a save.
pub mod crafts;
// re919: the crafting extras (guild key items, the added items' satchel).
pub mod craft_extras;
// re878: fishing gear and the creel beside a save.
pub mod fishing;
// re916: fishing attire and the day's catches beside a save.
pub mod account_bank;
/// A Crystalline Prophecy's record kept beside a save.
pub mod acp;
/// A Moogle Kupo d'Etat's record kept beside a save.
pub mod amk;
pub mod angling;
/// A Shantotto Ascension's record kept beside a save.
pub mod asa;
/// Assault progress beside the save (`world_core::assault`).
pub mod assault;
/// The conquest record kept beside a save.
pub mod conquest;
/// The level 76-99 abilities' recasts kept beside a save.
/// Dynamis progress beside the save (`world_core::dynamis`).
pub mod dynamis;
/// `world_core::item_uses` beside the save.
pub mod item_uses;
/// `world_core::job_kit` beside the save.
pub mod job_kit;
/// The magic skills kept beside the save (`world_core::magic_skills`).
pub mod magic_skills;
pub mod meals;
/// The Mog House room and the carried bags beside a save.
pub mod mog_room;
/// Nyzul Isle progress beside the save (`world_core::nyzul`).
pub mod nyzul;
pub mod openings;
pub mod population_migration;
pub mod post75_abilities;
pub mod presentation;
mod presentation_host;
mod quest_answers;
pub mod quest_log;
mod reentry;
/// Records of Eminence kept beside a save.
pub mod roe;
pub mod roster;
/// Rhapsodies of Vana'diel's record kept beside a save.
pub mod rov;
pub mod save;
/// The side systems beside the save (`world_core::side_systems`).
pub mod side_systems;
mod spell_travel;
pub mod stored;
pub mod transport;
mod trust_recasts;
mod warp_network;
/// The Vigil weapons' weapon skill points beside the save
/// (`world_core::weapon_points`).
pub mod weapon_points;
mod windurst_experiment;
use identity::Gate;
use world_core::authority::{Authority, Checkpoint, State};
use world_core::{
    puppetmaster_trial_travel::{EntryPermit, Request as TrialTravelRequest, ReturnPermit},
    WorldSelection, WorldVariant,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ServicePermit {
    Maat(world_core::jobs::Job),
    Warp(u32),
    Spell(world_core::spellbook::Spell, u64),
    Airship(world_core::kazham::Route, u32),
    PuppetmasterEntry(EntryPermit),
    PuppetmasterReturn(ReturnPermit),
    HollaRetreat(holla_retreat::Permit),
    /// re751: a Home Point, Survival Guide or outpost warp.
    Network(world_core::warp_network::Key),
    /// re813: a same-area re-entry (`world_core::reentry`).
    ReEntry(world_core::reentry::Request),
}
/// Host-owned authority with character-entry gating, not a remote authentication boundary.
pub struct Host {
    authority: Authority,
    gate: Option<Gate>,
    storage: Option<save::SaveStore>,
    character: Option<character::Character>,
    pending_exit: Option<connections::Exit>,
    /// The owned zone line the pending walking crossing took (re701).
    pending_line: Option<(connections::Exit, connections::zone_lines::ZoneLine)>,
    pending_home: bool,
    pending_service: Option<ServicePermit>,
    connections: std::sync::Arc<connections::Graph>,
    selection: Option<WorldSelection>,
    restored_presentation: Option<presentation::Capsule>,
    presentation_epoch: u64,
    content_configuration_error: Option<String>,
    /// re875: the companion journals this session already backed up before
    /// the Party window's first equipment change.
    companion_backups: Vec<std::path::PathBuf>,
}
/// A fresh checkpoint and restart ticket validated before identity publication.
pub(crate) struct PreparedInitial {
    profile: identity::Profile,
    scene: u64,
    character: character::Character,
    checkpoint: Option<Checkpoint>,
}
impl PreparedInitial {
    pub(crate) fn matches(&self, profile: &identity::Profile) -> bool {
        &self.profile == profile
    }
    pub(crate) fn admission(&self) -> identity::ProfileAdmission {
        identity::ProfileAdmission::new(&self.profile, self.scene)
    }
}
impl Host {
    pub fn new(authority: Authority, gate: Gate, storage: save::SaveStore) -> Self {
        Self::with_connections(
            authority,
            gate,
            storage,
            std::sync::Arc::new(connections::Graph::default()),
        )
    }
    pub fn with_connections(
        mut authority: Authority,
        gate: Gate,
        storage: save::SaveStore,
        connections: std::sync::Arc<connections::Graph>,
    ) -> Self {
        let content_configuration_error = connections
            .windurst_experiment_capability()
            .and_then(|capability| authority.configure_windurst_experiment(capability))
            .and_then(|()| connections.selected_windurst_charge_capability())
            .and_then(|capability| authority.configure_windurst_charge(capability))
            .err();
        Self {
            authority,
            gate: Some(gate),
            storage: Some(storage),
            character: None,
            pending_exit: None,
            pending_line: None,
            pending_home: false,
            pending_service: None,
            selection: None,
            connections,
            restored_presentation: None,
            presentation_epoch: 0,
            content_configuration_error,
            companion_backups: Vec::new(),
        }
    }
    /// Trusted diagnostic host for headless simulation tools; runtime uses `new`.
    #[cfg(test)]
    pub(crate) fn set_chase_range(&mut self, metres: f32) {
        self.authority.set_chase_range(metres);
    }
    pub fn diagnostic(authority: Authority) -> Self {
        Self {
            authority,
            gate: None,
            storage: None,
            character: None,
            pending_exit: None,
            pending_line: None,
            pending_home: false,
            pending_service: None,
            selection: None,
            connections: std::sync::Arc::new(connections::Graph::default()),
            restored_presentation: None,
            presentation_epoch: 0,
            content_configuration_error: None,
            companion_backups: Vec::new(),
        }
    }
    pub fn with_world_selection(mut self, selection: WorldSelection) -> Result<Self, String> {
        self.require_content_configuration()?;
        if self.character.is_some() || self.gate.as_ref().is_some_and(|g| g.entered()) {
            return Err("World selection must be pinned before character entry".into());
        }
        validate_world_selection(&self.authority, selection)?;
        if self
            .storage
            .as_ref()
            .is_some_and(|s| s.zone != selection.scene)
        {
            return Err("Selected world differs from pinned storage".into());
        }
        self.selection = Some(selection);
        Ok(self)
    }
    pub fn world_selection(&self) -> Option<WorldSelection> {
        let scene = self
            .storage
            .as_ref()
            .map(|s| s.zone)
            .or_else(|| self.state().area.as_ref().map(|a| a.binding().scene))?;
        if self.state().puppetmaster_instance.active() {
            WorldSelection::from_context(
                scene,
                self.state().puppetmaster_instance,
                self.state().puppetmaster_trial,
                self.state().puppetmaster_trial_runtime,
            )
            .ok()
        } else if self.character.is_none() && self.selection.is_some() {
            self.selection
        } else {
            Some(WorldSelection::ordinary(scene))
        }
    }
    pub fn pending_world_selection(&self) -> Option<WorldSelection> {
        self.pending_service.and_then(|p| match p {
            ServicePermit::PuppetmasterEntry(ticket) => Some(ticket.selection()),
            ServicePermit::PuppetmasterReturn(ticket) => Some(ticket.selection()),
            _ => None,
        })
    }
    fn require_entry(&self) -> Result<(), String> {
        self.require_content_configuration()?;
        if let Some(store) = &self.storage {
            self.state().validate_area_scene(store.zone)?;
        }
        if self.gate.as_ref().is_some_and(|gate| !gate.entered()) {
            Err("Enter a character before gameplay.".into())
        } else {
            Ok(())
        }
    }
    fn store<'a>(&'a self, supplied: &'a save::SaveStore) -> Result<&'a save::SaveStore, String> {
        self.state().validate_area_scene(supplied.zone)?;
        match &self.storage {
            Some(owned) if owned.zone != supplied.zone || owned.path != supplied.path => {
                Err("Storage does not belong to this host.".into())
            }
            Some(owned) => Ok(owned),
            None => Ok(supplied), // explicitly trusted diagnostic fixture
        }
    }
    pub fn state(&self) -> &State {
        self.authority.state()
    }
    /// Trusted host tools may inspect checkpoints; runtime clients receive
    /// immutable snapshots and cannot publish checkpoints back into the host.
    pub fn checkpoint(&self) -> Checkpoint {
        self.authority.checkpoint()
    }
    /// Gate N1: trusted host tools (the offline mission walk-through) restore
    /// a checkpoint they built from this host's own one, as the tests' travel
    /// carry does; runtime clients never call this.
    pub fn restore_checkpoint(&mut self, checkpoint: Checkpoint) -> Result<(), String> {
        self.require_content_configuration()?;
        self.authority.restore(checkpoint)
    }
    /// Gate N1: trusted host tools record a mission defeat
    /// (`Authority::trusted_mission_defeat`).
    pub fn trusted_mission_defeat(&mut self, npc: u32) -> bool {
        self.authority.trusted_mission_defeat(npc)
    }
    /// Trusted host tools only (`Authority::trusted_vigor`).
    pub fn trusted_vigor(&mut self) {
        self.authority.trusted_vigor();
    }
    /// Trusted host tools only (`Authority::trusted_gil`).
    pub fn trusted_gil(&mut self, gil: u32) -> bool {
        self.authority.trusted_gil(gil)
    }
    /// Trusted host tools only (`Authority::trusted_give`).
    pub fn trusted_give(&mut self, item: u16, count: u16) -> bool {
        self.authority.trusted_give(item, count)
    }
    pub fn next_sequence(&self) -> u64 {
        self.authority.next_sequence()
    }
    /// re823: read roster row `row`'s character (never the playing one)
    /// from the saves folder and stage it for the authority.
    fn stage_alter_ego(&mut self, row: u8) {
        let (Some(storage), Some(character)) = (self.storage.as_ref(), self.character.as_ref())
        else {
            return;
        };
        let Some(root) = storage.path.parent() else {
            return;
        };
        let current = character.profile().name.clone();
        match alter_egos::companion(root, &current, row).and_then(|c| c.ego) {
            Ok(ego) => self.authority.stage_alter_ego(row, ego),
            Err(error) => log::warn!("character companion {row}: {error}"),
        }
    }
    /// re875: the saves folder and the playing character's name.
    fn companion_root(&self) -> Option<(std::path::PathBuf, String)> {
        let (storage, character) = (self.storage.as_ref()?, self.character.as_ref()?);
        Some((
            storage.path.parent()?.to_path_buf(),
            character.profile().name.clone(),
        ))
    }
    /// re875: write character companion `row`'s equipment change into its
    /// own save (`alter_egos::equip`) and stage the outcome, and the gear it
    /// now wears, for the authority.
    fn equip_alter_ego(
        &mut self,
        row: u8,
        slot: world_core::loadout::Slot,
        item: Option<world_core::inventory::Item>,
    ) {
        let outcome = match (
            self.companion_root(),
            self.authority.state().trust_equip_blocker(),
        ) {
            (None, _) => Err("Character companions need a saves folder"),
            (_, Some(reason)) => Err(reason),
            (Some((root, current)), None) => alter_egos::equip(
                &root,
                &current,
                row,
                slot,
                item,
                &mut self.companion_backups,
            ),
        };
        let outcome = outcome.map(|c| {
            self.authority
                .stage_alter_ego_gear(&c.profile.name, c.gear.map(|g| g.1));
            c.profile.name
        });
        if let Err(reason) = outcome {
            log::warn!("character companion {row} equipment: {reason}");
        }
        self.authority.stage_alter_ego_equipped(outcome);
    }
    /// Write character companion `row`'s job change into its own save
    /// (`alter_egos::change_job`) and stage the outcome for the authority.
    fn rejob_alter_ego(&mut self, row: u8, support: bool, job: Option<world_core::jobs::Job>) {
        let outcome = match (
            self.companion_root(),
            self.authority.state().trust_equip_blocker(),
        ) {
            (None, _) => Err("Character companions need a saves folder"),
            (_, Some(reason)) => Err(reason),
            (Some((root, current)), None) => {
                let called = alter_egos::companion(&root, &current, row).is_ok_and(|c| {
                    let trust = &self.authority.state().trust;
                    trust.seat_of_alter_ego(&c.profile.name).is_some()
                });
                if called {
                    Err("Release this companion before it changes jobs")
                } else {
                    alter_egos::change_job(
                        &root,
                        &current,
                        row,
                        support,
                        job,
                        &mut self.companion_backups,
                    )
                }
            }
        };
        if let Err(reason) = outcome {
            log::warn!("character companion {row} job: {reason}");
        }
        self.authority
            .stage_alter_ego_rejobbed(outcome.map(|c| c.profile.name));
    }
    /// re875: read the gear of every seated character companion the
    /// authority has none staged for (once per session or restore).
    fn stage_seated_gear(&mut self) {
        let names: Vec<String> = self
            .state()
            .trust
            .seats
            .iter()
            .filter(|s| s.kind == world_core::trust::Kind::AlterEgo)
            .map(|s| s.name())
            .filter(|n| !self.authority.alter_ego_gear_staged(n))
            .collect();
        if names.is_empty() {
            return;
        }
        let Some((root, current)) = self.companion_root() else {
            return;
        };
        for name in names {
            let gear = alter_egos::named(&root, &current, &name).and_then(|c| c.gear);
            self.authority
                .stage_alter_ego_gear(&name, gear.map(|g| g.1));
        }
    }
    pub fn receive(&mut self, bytes: &[u8]) -> Result<bool, String> {
        self.require_entry()?;
        if self.pending_exit.is_some() || self.pending_home || self.pending_service.is_some() {
            return Ok(false);
        }
        let request = world_core::authority::Request::decode(bytes)?;
        let command = request.command;
        // The delivery box: what the other characters' saves hold for this
        // one, read as the player comes in.
        if let world_core::authority::Command::MogHouse(
            world_core::authority::MogHouseCommand::Enter(_)
            | world_core::authority::MogHouseCommand::Moogle,
        ) = command
        {
            if let Some((root, current)) = self.companion_root() {
                self.authority.set_post(mog_room::post(&root, &current));
            }
            self.open_bank();
        }
        // The account bank's file is written first; the authority then moves
        // what was written (`crate::account_bank`).
        if let world_core::authority::Command::MogHouse(
            world_core::authority::MogHouseCommand::Bank {
                key,
                count,
                expected,
                deposit,
            },
        ) = command
        {
            if request.sequence == self.authority.next_sequence() {
                self.write_bank(key, count, expected, deposit);
            }
        }
        // re875: a character companion's equipment is written into its own
        // save first; the authority then applies the staged outcome.
        if let world_core::authority::Command::Trust(
            world_core::authority::TrustIntent::EquipCharacter { row, slot, item },
        ) = command
        {
            if request.sequence == self.authority.next_sequence() {
                self.equip_alter_ego(row, slot, item);
            }
        }
        if let world_core::authority::Command::Trust(
            world_core::authority::TrustIntent::ChangeCharacterJob { row, support, job },
        ) = command
        {
            if request.sequence == self.authority.next_sequence() {
                self.rejob_alter_ego(row, support, job);
            }
        }
        // re823: a character companion is read (read-only) from its own save
        // and staged for the authority, which checks the summon rules.
        if let world_core::authority::Command::Trust(
            world_core::authority::TrustIntent::CallCharacter { row, .. },
        ) = command
        {
            self.stage_alter_ego(row);
        }
        if let world_core::authority::Command::RequestHollaRetreat { epoch, resume } = command {
            return self.request_holla_retreat(bytes, epoch, resume);
        }
        if command == world_core::authority::Command::AdoptBard && self.gate.is_some() {
            if request.sequence != self.authority.next_sequence()
                || self.authority.next_sequence() == u64::MAX
                || self.authority.bard_adoption_blocker().is_some()
            {
                return self.authority.receive(bytes);
            }
            let store = self
                .storage
                .as_ref()
                .ok_or("Bard adoption requires pinned character storage")?;
            let camera = self
                .character
                .as_ref()
                .and_then(|c| c.saved_camera())
                .unwrap_or(save::Camera {
                    yaw: 0.,
                    pitch: 0.35,
                    distance: 6.,
                });
            let saved = snapshot(self.state(), store.zone, camera);
            let candidate = self
                .character
                .as_ref()
                .ok_or("Bard adoption requires a shared character")?
                .prepare_bard_adoption(saved.clone(), self.connections.populations())?
                .ok_or("Bard policy already adopted")?;
            self.authority
                .preflight_restore(checkpoint(&(candidate.active())))?;
            self.character.as_mut().unwrap().commit(candidate)?;
            return self.authority.receive(bytes);
        }
        if command == world_core::authority::Command::AdoptBardTempo && self.gate.is_some() {
            if request.sequence != self.authority.next_sequence()
                || self.authority.next_sequence() == u64::MAX
                || self.authority.bard_tempo_adoption_blocker().is_some()
            {
                return self.authority.receive(bytes);
            }
            let store = self
                .storage
                .as_ref()
                .ok_or("Bard tempo adoption requires pinned character storage")?;
            let camera = self
                .character
                .as_ref()
                .and_then(|c| c.saved_camera())
                .unwrap_or(save::Camera {
                    yaw: 0.,
                    pitch: 0.35,
                    distance: 6.,
                });
            let saved = snapshot(self.state(), store.zone, camera);
            let candidate = self
                .character
                .as_ref()
                .ok_or("Bard tempo adoption requires a shared character")?
                .prepare_bard_tempo_adoption(saved.clone(), self.connections.populations())?
                .ok_or("Bard tempo policy already adopted")?;
            self.authority
                .preflight_restore(checkpoint(&(candidate.active())))?;
            self.character.as_mut().unwrap().commit(candidate)?;
            return self.authority.receive(bytes);
        }
        if command == world_core::authority::Command::AdoptPuppetmasterGearEffects
            && self.gate.is_some()
        {
            if request.sequence != self.authority.next_sequence()
                || self.authority.next_sequence() == u64::MAX
                || self
                    .authority
                    .puppetmaster_gear_effects_adoption_blocker()
                    .is_some()
            {
                return self.authority.receive(bytes);
            }
            let store = self
                .storage
                .as_ref()
                .ok_or("PUP gear effects adoption requires pinned character storage")?;
            let camera = self
                .character
                .as_ref()
                .and_then(|c| c.saved_camera())
                .unwrap_or(save::Camera {
                    yaw: 0.,
                    pitch: 0.35,
                    distance: 6.,
                });
            let saved = snapshot(self.state(), store.zone, camera);
            let candidate = self
                .character
                .as_ref()
                .ok_or("PUP gear effects adoption requires a shared character")?
                .prepare_puppetmaster_gear_effects_adoption(
                    saved.clone(),
                    self.connections.populations(),
                )?
                .ok_or("PUP gear effects already adopted")?;
            self.authority
                .preflight_restore(checkpoint(&(candidate.active())))?;
            self.character.as_mut().unwrap().commit(candidate)?;
            return self.authority.receive(bytes);
        }
        if command == world_core::authority::Command::AdoptPuppetmasterAuxiliary
            && self.gate.is_some()
        {
            if request.sequence != self.authority.next_sequence()
                || self.authority.next_sequence() == u64::MAX
                || self
                    .authority
                    .puppetmaster_auxiliary_adoption_blocker()
                    .is_some()
            {
                return self.authority.receive(bytes);
            }
            let store = self
                .storage
                .as_ref()
                .ok_or("PUP auxiliary adoption requires pinned character storage")?;
            let camera = self
                .character
                .as_ref()
                .and_then(|c| c.saved_camera())
                .unwrap_or(save::Camera {
                    yaw: 0.,
                    pitch: 0.35,
                    distance: 6.,
                });
            let saved = snapshot(self.state(), store.zone, camera);
            let candidate = self
                .character
                .as_ref()
                .ok_or("PUP auxiliary adoption requires a shared character")?
                .prepare_puppetmaster_auxiliary_adoption(
                    saved.clone(),
                    self.connections.populations(),
                )?
                .ok_or("PUP auxiliary already adopted")?;
            self.authority
                .preflight_restore(checkpoint(&(candidate.active())))?;
            self.character.as_mut().unwrap().commit(candidate)?;
            return self.authority.receive(bytes);
        }
        if command
            == world_core::authority::Command::PuppetmasterStringing(
                world_core::puppetmaster_stringing::Action::Adopt,
            )
            && self.gate.is_some()
        {
            if request.sequence != self.authority.next_sequence()
                || self.authority.next_sequence() == u64::MAX
                || self
                    .authority
                    .puppetmaster_stringing_adoption_blocker()
                    .is_some()
            {
                return self.authority.receive(bytes);
            }
            let store = self
                .storage
                .as_ref()
                .ok_or("Stringing adoption requires pinned character storage")?;
            let camera = self
                .character
                .as_ref()
                .and_then(|c| c.saved_camera())
                .unwrap_or(save::Camera {
                    yaw: 0.,
                    pitch: 0.35,
                    distance: 6.,
                });
            let saved = snapshot(self.state(), store.zone, camera);
            let candidate = self
                .character
                .as_ref()
                .ok_or("Stringing adoption requires a shared character")?
                .prepare_puppetmaster_stringing_adoption(
                    saved.clone(),
                    self.connections.populations(),
                )?
                .ok_or("Stringing already adopted")?;
            self.authority
                .preflight_restore(checkpoint(&(candidate.active())))?;
            self.character.as_mut().unwrap().commit(candidate)?;
            return self.authority.receive(bytes);
        }
        if command
            == world_core::authority::Command::PuppetmasterTrialTravel(
                world_core::puppetmaster_trial_travel::Action::AdoptRuntime,
            )
            && self.gate.is_some()
        {
            if request.sequence != self.authority.next_sequence()
                || self.authority.next_sequence() == u64::MAX
                || self
                    .state()
                    .puppetmaster_trial_travel_blocker(
                        world_core::puppetmaster_trial_travel::Action::AdoptRuntime,
                    )
                    .is_some()
            {
                return self.authority.receive(bytes);
            }
            let store = self
                .storage
                .as_ref()
                .ok_or("PUP runtime adoption requires pinned storage")?;
            let camera = self
                .character
                .as_ref()
                .and_then(|c| c.saved_camera())
                .unwrap_or(save::Camera {
                    yaw: 0.,
                    pitch: 0.35,
                    distance: 6.,
                });
            let saved = snapshot(self.state(), store.zone, camera);
            let candidate = self
                .character
                .as_ref()
                .ok_or("PUP runtime adoption requires a shared character")?
                .prepare_puppetmaster_trial_runtime_adoption(
                    saved.clone(),
                    self.connections.populations(),
                )?
                .ok_or("PUP runtime already adopted")?;
            self.authority
                .preflight_restore(checkpoint(&(candidate.active())))?;
            self.character.as_mut().unwrap().commit(candidate)?;
            return self.authority.receive(bytes);
        }
        if command
            == world_core::authority::Command::PuppetmasterTrialSource(
                world_core::puppetmaster_trial_witness::Action::Adopt,
            )
            && self.gate.is_some()
        {
            if request.sequence != self.authority.next_sequence()
                || self.authority.next_sequence() == u64::MAX
                || self
                    .authority
                    .puppetmaster_trial_source_adoption_blocker()
                    .is_some()
            {
                return self.authority.receive(bytes);
            }
            let store = self
                .storage
                .as_ref()
                .ok_or("Puppetmaster adoption requires pinned character storage")?;
            let camera = self
                .character
                .as_ref()
                .and_then(|c| c.saved_camera())
                .unwrap_or(save::Camera {
                    yaw: 0.,
                    pitch: 0.35,
                    distance: 6.,
                });
            let saved = snapshot(self.state(), store.zone, camera);
            let candidate = self
                .character
                .as_ref()
                .ok_or("Puppetmaster adoption requires a shared character")?
                .prepare_puppetmaster_trial_source_adoption(
                    saved.clone(),
                    self.connections.populations(),
                )?
                .ok_or("Puppetmaster proof source already adopted")?;
            self.authority
                .preflight_restore(checkpoint(&(candidate.active())))?;
            self.character.as_mut().unwrap().commit(candidate)?;
            return self.authority.receive(bytes);
        }
        if command == world_core::authority::Command::AdoptPuppetmasterToolkit
            && self.gate.is_some()
        {
            if request.sequence != self.authority.next_sequence()
                || self.authority.next_sequence() == u64::MAX
                || self
                    .authority
                    .puppetmaster_toolkit_adoption_blocker()
                    .is_some()
            {
                return self.authority.receive(bytes);
            }
            let store = self
                .storage
                .as_ref()
                .ok_or("Puppetmaster adoption requires pinned character storage")?;
            let camera = self
                .character
                .as_ref()
                .and_then(|c| c.saved_camera())
                .unwrap_or(save::Camera {
                    yaw: 0.,
                    pitch: 0.35,
                    distance: 6.,
                });
            let saved = snapshot(self.state(), store.zone, camera);
            let candidate = self
                .character
                .as_ref()
                .ok_or("Puppetmaster adoption requires a shared character")?
                .prepare_puppetmaster_toolkit_adoption(
                    saved.clone(),
                    self.connections.populations(),
                )?
                .ok_or("Puppetmaster feedback already adopted")?;
            self.authority
                .preflight_restore(checkpoint(&(candidate.active())))?;
            self.character.as_mut().unwrap().commit(candidate)?;
            return self.authority.receive(bytes);
        }
        if command == world_core::authority::Command::AdoptPuppetmasterDamage && self.gate.is_some()
        {
            if request.sequence != self.authority.next_sequence()
                || self.authority.next_sequence() == u64::MAX
                || self
                    .authority
                    .puppetmaster_damage_adoption_blocker()
                    .is_some()
            {
                return self.authority.receive(bytes);
            }
            let store = self
                .storage
                .as_ref()
                .ok_or("Puppetmaster adoption requires pinned character storage")?;
            let camera = self
                .character
                .as_ref()
                .and_then(|c| c.saved_camera())
                .unwrap_or(save::Camera {
                    yaw: 0.,
                    pitch: 0.35,
                    distance: 6.,
                });
            let saved = snapshot(self.state(), store.zone, camera);
            let candidate = self
                .character
                .as_ref()
                .ok_or("Puppetmaster adoption requires a shared character")?
                .prepare_puppetmaster_damage_adoption(
                    saved.clone(),
                    self.connections.populations(),
                )?
                .ok_or("Puppetmaster feedback already adopted")?;
            self.authority
                .preflight_restore(checkpoint(&(candidate.active())))?;
            self.character.as_mut().unwrap().commit(candidate)?;
            return self.authority.receive(bytes);
        }
        if command == world_core::authority::Command::AdoptPuppetmasterCircuits
            && self.gate.is_some()
        {
            if request.sequence != self.authority.next_sequence()
                || self.authority.next_sequence() == u64::MAX
                || self
                    .authority
                    .puppetmaster_circuits_adoption_blocker()
                    .is_some()
            {
                return self.authority.receive(bytes);
            }
            let store = self
                .storage
                .as_ref()
                .ok_or("Puppetmaster adoption requires pinned character storage")?;
            let camera = self
                .character
                .as_ref()
                .and_then(|c| c.saved_camera())
                .unwrap_or(save::Camera {
                    yaw: 0.,
                    pitch: 0.35,
                    distance: 6.,
                });
            let saved = snapshot(self.state(), store.zone, camera);
            let candidate = self
                .character
                .as_ref()
                .ok_or("Puppetmaster adoption requires a shared character")?
                .prepare_puppetmaster_circuits_adoption(
                    saved.clone(),
                    self.connections.populations(),
                )?
                .ok_or("Puppetmaster feedback already adopted")?;
            self.authority
                .preflight_restore(checkpoint(&(candidate.active())))?;
            self.character.as_mut().unwrap().commit(candidate)?;
            return self.authority.receive(bytes);
        }
        if command == world_core::authority::Command::AdoptPuppetmasterFeedback
            && self.gate.is_some()
        {
            if request.sequence != self.authority.next_sequence()
                || self.authority.next_sequence() == u64::MAX
                || self
                    .authority
                    .puppetmaster_feedback_adoption_blocker()
                    .is_some()
            {
                return self.authority.receive(bytes);
            }
            let store = self
                .storage
                .as_ref()
                .ok_or("Puppetmaster adoption requires pinned character storage")?;
            let camera = self
                .character
                .as_ref()
                .and_then(|c| c.saved_camera())
                .unwrap_or(save::Camera {
                    yaw: 0.,
                    pitch: 0.35,
                    distance: 6.,
                });
            let saved = snapshot(self.state(), store.zone, camera);
            let candidate = self
                .character
                .as_ref()
                .ok_or("Puppetmaster adoption requires a shared character")?
                .prepare_puppetmaster_feedback_adoption(
                    saved.clone(),
                    self.connections.populations(),
                )?
                .ok_or("Puppetmaster feedback already adopted")?;
            self.authority
                .preflight_restore(checkpoint(&(candidate.active())))?;
            self.character.as_mut().unwrap().commit(candidate)?;
            return self.authority.receive(bytes);
        }
        if command == world_core::authority::Command::AdoptPuppetmasterTriggers
            && self.gate.is_some()
        {
            if request.sequence != self.authority.next_sequence()
                || self.authority.next_sequence() == u64::MAX
                || self
                    .authority
                    .puppetmaster_triggers_adoption_blocker()
                    .is_some()
            {
                return self.authority.receive(bytes);
            }
            let store = self
                .storage
                .as_ref()
                .ok_or("Puppetmaster adoption requires pinned character storage")?;
            let camera = self
                .character
                .as_ref()
                .and_then(|c| c.saved_camera())
                .unwrap_or(save::Camera {
                    yaw: 0.,
                    pitch: 0.35,
                    distance: 6.,
                });
            let saved = snapshot(self.state(), store.zone, camera);
            let candidate = self
                .character
                .as_ref()
                .ok_or("Puppetmaster adoption requires a shared character")?
                .prepare_puppetmaster_triggers_adoption(
                    saved.clone(),
                    self.connections.populations(),
                )?
                .ok_or("Puppetmaster triggers already adopted")?;
            self.authority
                .preflight_restore(checkpoint(&(candidate.active())))?;
            self.character.as_mut().unwrap().commit(candidate)?;
            return self.authority.receive(bytes);
        }
        // Explicit diagnostic hosts have no identity or disk migration; runtime
        // hosts always retain their gate and require the complete CAS path.
        if command == world_core::authority::Command::AdoptPuppetmasterMechanics
            && self.gate.is_some()
        {
            if request.sequence != self.authority.next_sequence()
                || self.authority.next_sequence() == u64::MAX
                || self
                    .authority
                    .puppetmaster_mechanics_adoption_blocker()
                    .is_some()
            {
                return self.authority.receive(bytes);
            }
            let store = self
                .storage
                .as_ref()
                .ok_or("Puppetmaster adoption requires pinned character storage")?;
            let camera = self
                .character
                .as_ref()
                .and_then(|c| c.saved_camera())
                .unwrap_or(save::Camera {
                    yaw: 0.,
                    pitch: 0.35,
                    distance: 6.,
                });
            let saved = snapshot(self.state(), store.zone, camera);
            let candidate = self
                .character
                .as_ref()
                .ok_or("Puppetmaster adoption requires a shared character")?
                .prepare_puppetmaster_mechanics_adoption(
                    saved.clone(),
                    self.connections.populations(),
                )?
                .ok_or("Puppetmaster mechanics already adopted")?;
            self.authority
                .preflight_restore(checkpoint(&(candidate.active())))?;
            self.character.as_mut().unwrap().commit(candidate)?;
            return self.authority.receive(bytes);
        }
        // Explicit diagnostic hosts have no identity or disk migration; runtime
        // hosts always retain their gate and require the complete CAS path.
        if command == world_core::authority::Command::AdoptPartyAbilities && self.gate.is_some() {
            if request.sequence != self.authority.next_sequence()
                || self.authority.next_sequence() == u64::MAX
                || self.authority.party_ability_adoption_blocker().is_some()
            {
                return self.authority.receive(bytes);
            }
            let store = self
                .storage
                .as_ref()
                .ok_or("Party ability adoption requires pinned character storage")?;
            let camera = self
                .character
                .as_ref()
                .and_then(|c| c.saved_camera())
                .unwrap_or(save::Camera {
                    yaw: 0.,
                    pitch: 0.35,
                    distance: 6.,
                });
            let saved = snapshot(self.state(), store.zone, camera);
            let candidate = self
                .character
                .as_ref()
                .ok_or("Party ability adoption requires a shared character")?
                .prepare_party_ability_adoption(
                    saved.clone(),
                    self.connections.populations(),
                    true,
                )?
                .ok_or("Party ability policy is already adopted")?;
            self.authority
                .preflight_restore(checkpoint(&(candidate.active())))?;
            self.character.as_mut().unwrap().commit(candidate)?;
            // The worker is serialized and preflight is pure. This exact core
            // command changes only the already-validated policy and sequence.
            return self.authority.receive(bytes);
        }

        if command == world_core::authority::Command::AdoptWeaponSkills && self.gate.is_some() {
            if request.sequence != self.authority.next_sequence()
                || self.authority.next_sequence() == u64::MAX
                || self.authority.weapon_skill_adoption_blocker().is_some()
            {
                return self.authority.receive(bytes);
            }
            let store = self
                .storage
                .as_ref()
                .ok_or("Weapon skill adoption requires pinned character storage")?;
            let camera = self
                .character
                .as_ref()
                .and_then(|c| c.saved_camera())
                .unwrap_or(save::Camera {
                    yaw: 0.,
                    pitch: 0.35,
                    distance: 6.,
                });
            let saved = snapshot(self.state(), store.zone, camera);
            let candidate = self
                .character
                .as_ref()
                .ok_or("Weapon skill adoption requires a shared character")?
                .prepare_weapon_skill_adoption(saved.clone(), self.connections.populations(), true)?
                .ok_or("Weapon skill policy is already adopted")?;
            self.authority
                .preflight_restore(checkpoint(&(candidate.active())))?;
            self.character.as_mut().unwrap().commit(candidate)?;
            // The worker is serialized and preflight is pure. This exact core
            // command changes only the already-validated policy and sequence.
            return self.authority.receive(bytes);
        }

        let returning = self
            .state()
            .real_magic
            .complete_effects()
            .at(0, 4)
            .is_none()
            && command == world_core::authority::Command::Respawn
            && self.state().career.campaign().is_some();
        let accepted = self.authority.receive(bytes)?;
        if accepted {
            if let Some(request) = self.authority.take_puppetmaster_trial_request() {
                self.pending_service = Some(match request {
                    TrialTravelRequest::Entry(ticket) => ServicePermit::PuppetmasterEntry(ticket),
                    TrialTravelRequest::Return(ticket) => ServicePermit::PuppetmasterReturn(ticket),
                });
                self.authority.suspend();
            }
        }
        if returning && accepted {
            self.pending_home = true;
            self.authority.suspend();
        }
        if command == world_core::authority::Command::MaatTransport && accepted {
            self.pending_service = self.state().stars.job().map(ServicePermit::Maat);
            self.authority.suspend();
        }
        Ok(accepted)
    }
    pub fn suspend(&mut self) {
        self.authority.suspend();
    }
    /// The window lost the screen: see [`Authority::hold`].
    pub fn hold(&mut self) {
        self.authority.hold();
    }
    /// re754: adopt the player's gameplay rates (trusted session
    /// configuration; the authority clamps them). They are never saved with
    /// the character and every travel destination keeps them.
    pub fn set_session_rules(&mut self, rules: world_core::session_rules::Rules) {
        self.authority.set_session_rules(rules);
    }
    pub fn expire_movement(&mut self) {
        self.authority.expire_movement();
    }
    pub fn advance(&mut self, elapsed: f32) -> Result<(), String> {
        if self.require_entry().is_err()
            || self.pending_exit.is_some()
            || self.pending_home
            || self.pending_service.is_some()
        {
            return Ok(());
        }
        let before = self.state().player.position;
        if let Some((route, nonce)) = self.state().kazham.ready().filter(|_| !self.state().paused) {
            self.pending_service = Some(ServicePermit::Airship(route, nonce));
            self.authority.suspend();
            return Ok(());
        }
        if self.poll_spell_travel()? {
            return Ok(());
        }
        if let Some(nonce) = self.state().item_use.ready() {
            self.pending_service = Some(ServicePermit::Warp(nonce));
            self.authority.suspend();
            return Ok(());
        }
        if self.poll_warp_network() || self.poll_reentry() {
            return Ok(());
        }
        self.stage_seated_gear();
        self.tend_bank();
        self.authority.advance(elapsed)?;
        if let Some((route, nonce)) = self.state().kazham.ready().filter(|_| !self.state().paused) {
            self.pending_service = Some(ServicePermit::Airship(route, nonce));
            self.authority.suspend();
            return Ok(());
        }
        if self.poll_spell_travel()? {
            return Ok(());
        }
        if let Some(nonce) = self.state().item_use.ready() {
            self.pending_service = Some(ServicePermit::Warp(nonce));
            self.authority.suspend();
            return Ok(());
        }
        if self.poll_warp_network() || self.poll_reentry() {
            return Ok(());
        }
        // A warp request lapses once the player leaves its site (re751).
        self.lapse_warp_network();
        // A teleport request lapses once the player leaves its device (27N).
        if let Some(r) = self.state().teleport.as_ref() {
            let scene = self.state().area.as_ref().map(|a| a.binding().scene);
            if scene.is_none_or(|scene| !r.holds(scene, self.state().player.position)) {
                self.authority.clear_teleport();
            }
        }
        if self.boundary_eligible() {
            if let Some(exit) = self.zilart_battlefield_exit() {
                // An open arena battlefield carries the player through its
                // typed passage, exactly as a live walking crossing would.
                self.pending_exit = Some(exit);
                self.pending_line = None;
                self.authority.suspend();
                return Ok(());
            }
            if let Some(exit) = self.teleport_exit() {
                // An examined teleport device carries the player one way
                // through its typed passage to that row's arrival (27N).
                self.pending_exit = Some(exit);
                self.pending_line = None;
                self.authority.suspend();
                return Ok(());
            }
            if let Some(exit) = self.shadowreign_return_exit() {
                // re750: a character in a Shadowreign area without the
                // Cavernous Maw unlock (a save from before the lock) is
                // carried back through the area's own crossing to the
                // present-day side's arrival.
                self.pending_exit = Some(exit);
                self.pending_line = None;
                self.authority.suspend();
                return Ok(());
            }
            if let Some((exit, line)) = self.storage.as_ref().and_then(|store| {
                self.connections
                    .crossing_line(store.zone, before, self.state().player.position)
            }) {
                if let Some(reason) = self
                    .state()
                    .story_passage_blocker(exit.source(), exit.destination())
                    .or_else(|| {
                        world_core::limit_break::crests::passage_blocker(
                            exit.source(),
                            exit.destination(),
                            exit.arrival_hint().0,
                            self.state().limit_break.crests,
                        )
                    })
                    .or_else(|| {
                        world_core::zilart_zones::arena_passage_blocker(
                            exit.source(),
                            exit.destination(),
                            &self.state().battlefields,
                        )
                    })
                    .or_else(|| {
                        world_core::promathia_zones::arena_passage_blocker(
                            exit.source(),
                            exit.destination(),
                            &self.state().cop_battlefields,
                            self.state().cop.completed(),
                        )
                    })
                    .or_else(|| {
                        world_core::promathia_zones::linn_passage_blocker(
                            exit.source(),
                            exit.destination(),
                            &self.state().cop_battlefields,
                        )
                    })
                    .or_else(|| {
                        world_core::promathia_zones::maw_passage_blocker(
                            exit.source(),
                            exit.destination(),
                            &self.state().cop_battlefields,
                        )
                    })
                    .or_else(|| {
                        world_core::promathia_zones::savage_passage_blocker(
                            exit.source(),
                            exit.destination(),
                            &self.state().cop_battlefields,
                        )
                    })
                    .or_else(|| {
                        world_core::promathia_zones::vahzl_passage_blocker(
                            exit.source(),
                            exit.destination(),
                            &self.state().cop_battlefields,
                            self.state().cop.completed(),
                        )
                    })
                    .or_else(|| {
                        world_core::promathia_zones::shaft_passage_blocker(
                            exit.source(),
                            exit.destination(),
                            &self.state().cop_battlefields,
                        )
                    })
                    .or_else(|| {
                        // The client's other arena entrances (re706) keep
                        // their arena passage's gate.
                        world_core::zone_line_passages::blocker(
                            exit.source(),
                            exit.destination(),
                            &self.state().battlefields,
                            &self.state().cop_battlefields,
                        )
                    })
                    .or_else(|| {
                        world_core::promathia_zones::paradox_passage_blocker(
                            exit.source(),
                            exit.destination(),
                            &self.state().cop_battlefields,
                        )
                    })
                    .or_else(|| {
                        world_core::zilart_paradox::passage_blocker(
                            exit.source(),
                            exit.destination(),
                            &self.state().battlefields,
                        )
                    })
                    .or_else(|| {
                        world_core::promathia_zones::chapter_eight_teleport_blocker(
                            exit.source(),
                            exit.destination(),
                            self.state().cop_teleports,
                            self.state().sea_on_foot(),
                        )
                    })
                    .or_else(|| {
                        world_core::promathia_zones::chapter_eight_passage_blocker(
                            exit.source(),
                            exit.destination(),
                            self.state().sea_progress(),
                        )
                    })
                    .or_else(|| {
                        // The Mhaura ferry (28A) is taken only at its devices.
                        world_core::aht_urhgan_zones::ferry_blocker(
                            exit.source(),
                            exit.destination(),
                        )
                    })
                    .or_else(|| {
                        // The Runic Portals (28C) are taken only at their
                        // devices.
                        world_core::aht_urhgan_zones::portal_blocker(
                            exit.source(),
                            exit.destination(),
                        )
                    })
                    .or_else(|| {
                        // The Silver Sea ferry and the Undersea Scouting
                        // route (28D) are taken only at their devices.
                        world_core::toau_chapter_two::blocker(exit.source(), exit.destination())
                    })
                    .or_else(|| {
                        // The Periqia stand-in (28G) is taken only at its
                        // devices.
                        world_core::toau_chapter_five::blocker(exit.source(), exit.destination())
                    })
                    .or_else(|| {
                        // The Nyzul Isle stand-in (28H) is taken only at its
                        // devices.
                        world_core::toau_chapter_six::blocker(exit.source(), exit.destination())
                    })
                    .or_else(|| {
                        // re750: the Shadowreign areas open with the
                        // Cavernous Maw unlock.
                        world_core::shadowreign::passage_blocker(
                            exit.source(),
                            exit.destination(),
                            &self.state().key_items,
                        )
                    })
                {
                    self.authority.block_passage(before, reason)?;
                } else if exit.local_portal() {
                    if let Some(reason) =
                        world_core::nation_mission::shadow_lord::transport_blocker(
                            exit.source(),
                            self.state().clock,
                        )
                        .or_else(|| {
                            self.state()
                                .royal_mission
                                .passage_blocker(exit.source(), exit.arrival_hint().0)
                        })
                    {
                        self.authority.block_passage(before, reason)?;
                    } else {
                        let (position, heading, _) = exit.arrival_hint();
                        self.authority.travel_within_area(position, heading)?;
                    }
                } else {
                    self.pending_exit = Some(exit);
                    self.pending_line = line.map(|l| (exit, l));
                    self.authority.suspend();
                }
            }
        }
        Ok(())
    }
    /// The live exit permit an arena battlefield issues on its own: into the
    /// open battlefield's arena from its entrance zone, or back from an arena
    /// whose battlefield closed (`zilart_zones::battlefield_transfer`; for
    /// the Chains of Promathia Spires `promathia_zones::battlefield_transfer`,
    /// which leads on to Lufaise Meadows once 1-3 has completed). Only the
    /// typed passage this host's route graph carries is taken; a catalog
    /// without the arenas issues nothing.
    fn zilart_battlefield_exit(&self) -> Option<connections::Exit> {
        let state = self.state();
        let area = state.area.as_ref()?.binding().area_ordinal;
        let store = self.storage.as_ref()?;
        // A key item battlefield's arena (`world_core::enm`): in through the
        // story's gate, and no way out taken while it is fought there.
        if state.arena_keeps() {
            return None;
        }
        let way_in = state.cop_available.then(|| state.arena_way_in()).flatten();
        let zilart = state
            .zilart_available
            .then(|| world_core::zilart_zones::battlefield_transfer(area, &state.battlefields))
            .flatten()
            .map(|p| (p.source_scene(), p.row()));
        let cop = state
            .cop_available
            .then(|| {
                world_core::promathia_zones::battlefield_transfer(
                    area,
                    &state.cop_battlefields,
                    state.cop.completed(),
                )
            })
            .flatten()
            .map(|p| (p.source_scene(), p.row()));
        // Monarch Linn (27D): in for an open Ancient Vows, out otherwise.
        let linn = state
            .cop_available
            .then(|| world_core::promathia_zones::linn_transfer(area, &state.cop_battlefields))
            .flatten()
            .map(|p| (p.source_scene(), p.row()));
        // The Shrouded Maw (27E): in for an open Darkness Named, out otherwise.
        let maw = state
            .cop_available
            .then(|| world_core::promathia_zones::maw_transfer(area, &state.cop_battlefields))
            .flatten()
            .map(|p| (p.source_scene(), p.row()));
        // The Savage (27F): in from Misareaux for an open fight; out of the
        // Linn to Misareaux from 4-2 on (before Ancient Vows' way out).
        let savage = state
            .cop_available
            .then(|| {
                world_core::promathia_zones::savage_transfer(
                    area,
                    &state.cop_battlefields,
                    state.cop.completed(),
                )
            })
            .flatten()
            .map(|p| (p.source_scene(), p.row()));
        // The Spire of Vahzl (27G): in for an open Desires of Emptiness, out
        // to the Memory Flux otherwise.
        let vahzl = state
            .cop_available
            .then(|| world_core::promathia_zones::vahzl_transfer(area, &state.cop_battlefields))
            .flatten()
            .map(|p| (p.source_scene(), p.row()));
        // Mine Shaft #2716 (27H): in for an open A Century of Hardship, out
        // to the Rusty Lever otherwise.
        let shaft = state
            .cop_available
            .then(|| {
                world_core::promathia_zones::shaft_transfer(
                    area,
                    state.player.position,
                    &state.cop_battlefields,
                )
            })
            .flatten()
            .map(|p| (p.source_scene(), p.row()));
        // Empyreal Paradox (27Q): in from Ru'Hmet for an open Dawn fight,
        // out to the Cermet Portal otherwise.
        let paradox = state
            .cop_available
            .then(|| world_core::promathia_zones::paradox_transfer(area, &state.cop_battlefields))
            .flatten()
            .map(|p| (p.source_scene(), p.row()));
        // Zilart's Apocalypse Nigh (27R): in from Ru'Aun Gardens for an open
        // fight; out of the second arena to the Pincerstone otherwise. While
        // the fight is open in Empyreal Paradox no other passage is taken
        // (27Q's way back to Ru'Hmet included).
        let nigh = state.zilart_available && state.zilart_paradox;
        if nigh && world_core::zilart_paradox::holds(area, &state.battlefields) {
            return None;
        }
        let nigh = nigh
            .then(|| {
                world_core::zilart_paradox::transfer(
                    area,
                    state.player.position,
                    &state.battlefields,
                )
            })
            .flatten()
            .map(|p| (p.source_scene(), p.row()));
        let (source, row) = way_in
            .or(nigh)
            .or(zilart)
            .or(cop)
            .or(savage)
            .or(linn)
            .or(maw)
            .or(vahzl)
            .or(shaft)
            .or(paradox)?;
        if store.zone != source {
            return None;
        }
        self.connections.typed_edge(&row)
    }
    /// The live exit permit a teleport request issues (`world_core::teleport`,
    /// 27N): the exact typed passage row it names, from the scene its device
    /// stands in to its destination. Only a row this host's route graph
    /// carries is taken; a request naming any other row issues nothing.
    /// re750: the crossing that carries a character standing in a locked
    /// Shadowreign area back to its present-day zone (`None` when the area is
    /// not past, the unlock is held, or the catalog has no such crossing).
    fn shadowreign_return_exit(&self) -> Option<connections::Exit> {
        use world_core::shadowreign as sr;
        let scene = self.storage.as_ref()?.zone;
        let zone = sr::zone_of_scene(scene).filter(|z| sr::is_past(*z))?;
        if sr::unlocked(&self.state().key_items) {
            return None;
        }
        let present = sr::present_of(zone)?;
        let walk_to = |from: u64, to: u16| {
            self.connections.edges().iter().copied().find(move |e| {
                e.source() == from
                    && !e.local_portal()
                    && sr::zone_of_scene(e.destination()) == Some(to)
            })
        };
        // re797: an [S] area without its own crossing to the present
        // (Batallia Downs [S], Rolanberry Fields [S], Sauromugue
        // Champaign [S]) walks out through a neighbouring [S] area that has
        // one; the next load carries the character on from there.
        walk_to(scene, present).or_else(|| {
            self.connections.edges().iter().copied().find(|e| {
                e.source() == scene
                    && !e.local_portal()
                    && sr::zone_of_scene(e.destination()).is_some_and(|z| {
                        sr::is_past(z)
                            && sr::present_of(z)
                                .is_some_and(|p| walk_to(e.destination(), p).is_some())
                    })
            })
        })
    }
    fn teleport_exit(&self) -> Option<connections::Exit> {
        let r = self.state().teleport.as_ref()?;
        let store = self.storage.as_ref()?;
        if store.zone != r.scene {
            return None;
        }
        let exit = self.connections.typed_edge(&r.row)?;
        (exit.source() == r.scene && exit.destination() == r.destination).then_some(exit)
    }
    /// Explicit authored Holla encounter admission. The graph's directed
    /// walking row and historical arrival hint remain byte-compatible; only
    /// this earned typed battlefield transfer gets the interior candidate.
    /// Generic travel and Continue never correct an existing player position.
    fn cop_admission_arrival(
        &self,
        exit: Option<connections::Exit>,
        destination: &Authority,
        scene: u64,
    ) -> Option<(glam::Vec3, f32, f32)> {
        use world_core::promathia_zones::ArenaPassage;
        let passage = ArenaPassage::HollaToSpire;
        let expected = self.connections.typed_edge(&passage.row())?;
        if exit != Some(expected)
            || self.storage.as_ref()?.zone != passage.source_scene()
            || scene != passage.destination_scene()
            || !self.state().cop_available
            || !self.state().cop_spires
            || !destination.state().cop_available
            || !destination.state().cop_spires
        {
            return None;
        }
        let source = self.state().area.as_ref()?.binding();
        let target = destination.state().area.as_ref()?.binding();
        if (source.scene, source.area_ordinal) != (passage.source_scene(), passage.source_area())
            || (target.scene, target.area_ordinal)
                != (passage.destination_scene(), passage.destination_area())
        {
            return None;
        }
        passage.admission_arrival(&self.state().cop_battlefields, self.state().cop.completed())
    }
    fn boundary_eligible(&self) -> bool {
        let s = self.state();
        self.character.is_some()
            && !s.puppetmaster_instance.active()
            && !s.kazham.busy()
            && !s.player.motion.airborne()
            && !s.paused
            && s.health.hp > 0
            && s.health.resting.is_none()
            && !s.conversation.is_open()
            && s.emote.is_none()
            && s.magic.casting.is_none()
            && s.real_magic.cast().is_none()
            && s.brace.active == 0
            && !s.practice.is_some_and(|r| r.active())
    }
    pub fn pending_exit(&self) -> Option<connections::Exit> {
        self.pending_exit
    }
    pub fn pending_service(&self) -> Option<u64> {
        self.pending_service.map(|permit| match permit {
            ServicePermit::Maat(job) => world_core::limit_break::stars::world::for_job(job).scene,
            ServicePermit::Warp(_) => self
                .home_target()
                .and_then(warp_network::HomeTarget::scene)
                .unwrap_or(home_point::SOUTHERN_SAN_DORIA),
            ServicePermit::Network(key) => world_core::warp_network::destination(key)
                .and_then(|d| world_core::warp_network::scene(d.arrival.zone))
                .unwrap_or(0),
            ServicePermit::Spell(_, scene) => scene,
            ServicePermit::Airship(route, _) => route.destination_scene(),
            ServicePermit::PuppetmasterEntry(ticket) => ticket.selection().scene,
            ServicePermit::PuppetmasterReturn(ticket) => ticket.selection().scene,
            ServicePermit::HollaRetreat(_) => {
                world_core::promathia_zones::ArenaPassage::SpireToHolla.destination_scene()
            }
            ServicePermit::ReEntry(request) => {
                world_core::warp_network::scene(request.zone()).unwrap_or(0)
            }
        })
    }
    /// Live NPC/item intent is the only permit. Neither wire packets nor
    /// destination preparation can choose the scene, arrival, timing or cost.
    pub fn service_travel(
        &mut self,
        destination: Authority,
        store: save::SaveStore,
        camera: save::Camera,
    ) -> Result<save::Camera, String> {
        self.service_travel_selected(
            destination,
            store.clone(),
            camera,
            WorldSelection::ordinary(store.zone),
        )
    }
    pub fn service_travel_selected(
        &mut self,
        destination: Authority,
        store: save::SaveStore,
        camera: save::Camera,
        selection: WorldSelection,
    ) -> Result<save::Camera, String> {
        self.require_entry()?;
        validate_world_selection(&destination, selection)?;
        if selection.scene != store.zone
            || self
                .pending_world_selection()
                .or_else(|| self.pending_service().map(WorldSelection::ordinary))
                != Some(selection)
        {
            return Err("Prepared selection does not match the host's live passage permit".into());
        }
        match self.pending_service {
            Some(ServicePermit::HollaRetreat(permit)) => {
                return self.holla_retreat_arrive(destination, store, camera, selection, permit);
            }
            Some(ServicePermit::PuppetmasterEntry(ticket)) => {
                return self.enter_puppetmaster_instance(
                    destination,
                    store,
                    camera,
                    selection,
                    ticket,
                );
            }
            Some(ServicePermit::PuppetmasterReturn(ticket)) => {
                return self.return_puppetmaster_instance(
                    destination,
                    store,
                    camera,
                    selection,
                    ticket,
                );
            }
            _ => {}
        }
        if self.state().puppetmaster_instance.active()
            || selection.variant != WorldVariant::Ordinary
        {
            return Err("Ordinary passage cannot replace an active instance".into());
        }
        if let Some(ServicePermit::Spell(spell, scene)) = self.pending_service {
            return self.spell_arrive(destination, store, camera, spell, scene);
        }
        if let Some(ServicePermit::Airship(route, nonce)) = self.pending_service {
            return self.airship_arrive(destination, store, camera, route, nonce);
        }
        if let Some(ServicePermit::Warp(nonce)) = self.pending_service {
            return self.warp_home(destination, store, camera, nonce);
        }
        if let Some(ServicePermit::Network(key)) = self.pending_service {
            return self.network_arrive(destination, store, camera, key);
        }
        if let Some(ServicePermit::ReEntry(request)) = self.pending_service {
            return self.reenter(destination, store, camera, request);
        }
        let arena = world_core::limit_break::stars::transport::destination(
            self.state().stars,
            self.state().career,
            self.state().inventory,
        )
        .ok_or("Maat transport invitation is no longer valid")?;
        if self.pending_service != self.state().stars.job().map(ServicePermit::Maat)
            || self.pending_service.is_none()
            || !self.state().maat_transport_available
            || !destination.state().maat_transport_available
            || !destination.state().stars_available
            || self.state().health.hp == 0
            || self
                .storage
                .as_ref()
                .is_none_or(|s| s.zone != world_core::limit_break::RULUDE)
            || store.zone != arena.scene
        {
            return Err(
                "NPC transport requires the host's live Maat permit and assigned arena".into(),
            );
        }
        world_core::limit_break::stars::world::validate_area(
            destination
                .state()
                .area
                .as_deref()
                .ok_or("Missing assigned arena population")?,
        )?;
        self.arrive_world(
            destination,
            store,
            camera,
            None,
            Some((arena.lobby, arena.heading, arena.heading)),
        )
    }
    fn validate_selected_storage(
        &self,
        store: &save::SaveStore,
        selection: WorldSelection,
    ) -> Result<(), String> {
        let current = self
            .storage
            .as_ref()
            .ok_or("Selected passage requires pinned character storage")?;
        if store.zone != selection.scene
            || current.path.parent() != store.path.parent()
            || store
                .path
                .parent()
                .is_none_or(|p| save::SaveStore::new(p, store.zone).path != store.path)
        {
            return Err("Selected destination must belong to this character's storage root".into());
        }
        Ok(())
    }
    fn enter_puppetmaster_instance(
        &mut self,
        mut destination: Authority,
        store: save::SaveStore,
        camera: save::Camera,
        selection: WorldSelection,
        permit: EntryPermit,
    ) -> Result<save::Camera, String> {
        self.configure_experiment_destination(&mut destination)?;
        self.validate_selected_storage(&store, selection)?;
        if self.pending_service != Some(ServicePermit::PuppetmasterEntry(permit))
            || selection != permit.selection()
        {
            return Err("PUP admission requires the host's exact live entry intent".into());
        }
        let current = self
            .storage
            .as_ref()
            .ok_or("Missing entry source storage")?;
        let outgoing = snapshot(self.state(), current.zone, camera);
        let base = snapshot(destination.state(), store.zone, camera);
        let character = self
            .character
            .as_ref()
            .ok_or("PUP admission requires a shared character")?;
        let fresh = character.fresh_instance_arrival(outgoing.clone(), base.clone())?;
        let paid = self.authority.prepare_puppetmaster_trial_entry(
            &permit,
            &destination,
            &checkpoint(&(fresh)),
        )?;
        let incoming = snapshot_checkpoint(&paid, store.zone, saved_camera(&(fresh)));
        if incoming.world_selection()? != selection {
            return Err("Paid admission differs from selected attempt".into());
        }
        destination.restore(checkpoint(&(incoming.clone())))?;
        let candidate = character.prepare_instance_entry(outgoing.clone(), incoming.clone())?;
        if self.state().paused {
            destination.receive(
                &world_core::authority::Request {
                    sequence: destination.next_sequence(),
                    command: world_core::authority::Command::TogglePause,
                }
                .encode()?,
            )?;
        }
        self.character.as_mut().unwrap().commit(candidate)?;
        self.publish_presentation(None);
        self.authority = destination.with_session(self.authority.state());
        self.storage = Some(store);
        self.selection = Some(selection);
        self.pending_service = None;
        self.pending_exit = None;
        self.pending_home = false;
        Ok(saved_camera(&(incoming.clone())))
    }
    fn return_puppetmaster_instance(
        &mut self,
        mut destination: Authority,
        store: save::SaveStore,
        camera: save::Camera,
        selection: WorldSelection,
        permit: ReturnPermit,
    ) -> Result<save::Camera, String> {
        self.configure_experiment_destination(&mut destination)?;
        self.validate_selected_storage(&store, selection)?;
        if self.pending_service != Some(ServicePermit::PuppetmasterReturn(permit))
            || selection != permit.selection()
        {
            return Err("PUP return requires the host's exact checked exit intent".into());
        }
        let current = self.storage.as_ref().ok_or("Missing instance storage")?;
        // Exit intent already settled the runtime without refunds. Generic pet
        // departure is deliberately forbidden for an active instance.
        let inside = snapshot(self.state(), current.zone, camera);
        let base = snapshot(destination.state(), store.zone, camera);
        let character = self
            .character
            .as_ref()
            .ok_or("PUP return requires a shared character")?;
        let anchor = character.instance_return_anchor()?;
        if base.zone != anchor.zone || base.area_identity != anchor.area_identity {
            return Err(
                "Loaded ordinary return population differs from the frozen entry anchor".into(),
            );
        }
        let (candidate, incoming) =
            character.prepare_instance_return(inside.clone(), base.clone())?;
        if incoming.position != anchor.position
            || incoming.heading != anchor.heading
            || incoming.world_selection()? != selection
        {
            return Err("Checked return changed its saved ordinary anchor pose".into());
        }
        self.authority.validate_puppetmaster_trial_return(
            &permit,
            &destination,
            &checkpoint(&(incoming)),
        )?;
        destination.restore(checkpoint(&(incoming)))?;
        if self.state().paused {
            destination.receive(
                &world_core::authority::Request {
                    sequence: destination.next_sequence(),
                    command: world_core::authority::Command::TogglePause,
                }
                .encode()?,
            )?;
        }
        self.character.as_mut().unwrap().commit(candidate)?;
        self.publish_presentation(None);
        self.authority = destination.with_session(self.authority.state());
        self.storage = Some(store);
        self.selection = Some(selection);
        self.pending_service = None;
        self.pending_exit = None;
        self.pending_home = false;
        Ok(saved_camera(&(incoming)))
    }
    /// Cancel arrival permits without resuming input. Walking exits need a fresh
    /// crossing; home/NPC services require another explicit eligible request.
    pub fn cancel_exit(&mut self) {
        self.pending_exit = None;
        self.pending_home = false;
        if matches!(self.pending_service, Some(ServicePermit::Spell(..))) {
            self.authority.cancel_spell_travel();
        }
        if matches!(self.pending_service, Some(ServicePermit::Warp(_))) {
            self.authority.cancel_item_use();
        }
        if matches!(self.pending_service, Some(ServicePermit::Airship(..))) {
            self.authority.cancel_kazham_voyage();
        }
        if matches!(self.pending_service, Some(ServicePermit::Network(_))) {
            self.authority.clear_warp_request();
        }
        // re813: a refused re-entry lapses; its step can be taken again.
        if matches!(self.pending_service, Some(ServicePermit::ReEntry(_))) {
            self.authority.clear_reentry();
        }
        self.pending_service = None;
        self.authority.suspend();
    }
    /// Trusted host fixture/capture restore; not a client packet operation.
    pub fn restore(&mut self, checkpoint: Checkpoint) -> Result<(), String> {
        self.authority.restore(checkpoint.clone())?;
        self.pending_exit = None;
        self.pending_home = false;
        self.pending_service = None;
        Ok(())
    }
    pub fn save(&mut self, store: &save::SaveStore, camera: save::Camera) -> Result<(), String> {
        // re807: a quest monster an event called up leaves first (retail
        // despawns it on logout); no save holds one.
        self.authority.dismiss_quest_spawns()?;
        self.settle_departed_companions();
        let snapshot = self.prepare_presentation_snapshot(store, camera)?;
        self.commit_presentation_snapshot(store, snapshot, None)?;
        // re814: the session goes on: WotG mission 7's open battlefield
        // (never saved) calls its monster up again.
        self.authority.recall_quest_spawns()
    }
    /// re851: a save never refuses for a companion that has gone (see
    /// `Authority::settle_departed_companions`); logged when it repairs.
    pub(crate) fn settle_departed_companions(&mut self) {
        let settled = self.authority.settle_departed_companions();
        if settled > 0 {
            log::warn!("save: settled {settled} departed companion seat(s) before saving");
        }
    }
    /// The campaign a fresh character plays, from the host's configured
    /// creation campaign and the profile. Exposed for the viewer's routing.
    pub fn campaign_for(
        configured: Option<world_core::campaign::Campaign>,
        profile: &identity::Profile,
    ) -> Option<world_core::campaign::Campaign> {
        campaign_for_profile(configured, profile)
    }
    /// Trusted session setup. Runtime activation accompanies the travel UI integration.
    pub fn begin_shared_character(
        &mut self,
        entry: &identity::CharacterEntry,
    ) -> Result<(), String> {
        self.begin_campaign_character(entry, None)
    }
    /// Host-pinned creation policy. Continue restores saved rules independently.
    /// Tests of records older than kept items (re846): the character as
    /// such a record holds it, without the kept starter outfit.
    #[cfg(test)]
    pub(crate) fn without_kept_items(&mut self) {
        let mut cp = self.checkpoint();
        cp.inventory = cp.inventory.split_beside().0;
        self.restore(cp)
            .expect("a character without its kept items");
    }
    pub fn begin_campaign_character(
        &mut self,
        entry: &identity::CharacterEntry,
        campaign: Option<world_core::campaign::Campaign>,
    ) -> Result<(), String> {
        self.require_entry()?;
        self.require_session(entry)?;
        self.admit_entry_presentation(entry)?;
        let profile = entry
            .view()
            .profile
            .as_ref()
            .ok_or("Select a character first.")?;
        let prepared =
            self.prepare_initial_character(profile, campaign, entry.race_readiness().copied())?;
        self.publish_initial_character(entry, prepared)
    }
    pub(crate) fn admit_profile_world(
        &self,
        profile: &identity::Profile,
        readiness: Option<world_core::race_attributes::Readiness>,
    ) -> Result<identity::ProfileAdmission, String> {
        self.require_content_configuration()?;
        let store = self
            .storage
            .as_ref()
            .ok_or("Shared character requires pinned storage")?;
        self.state().validate_area_scene(store.zone)?;
        if profile.appearance.stat_race() != world_core::attributes::Race::Hume {
            readiness
                .ok_or("This appearance requires validated race policy readiness")?
                .require(store.zone, profile.appearance.stat_race())?;
            if !self.state().attributes_available
                || !self.state().race_attributes_available
                || self.state().race_attribute_revision.max(1)
                    < world_core::race_attributes::revision_for(profile.appearance.stat_race())
            {
                return Err("This world lacks the character race attribute policy".into());
            }
            // Selection is a durable roster operation too: reject any existing
            // foreign/mixed visited records before publishing this identity.
            let root = store
                .path
                .parent()
                .ok_or("World save has no character directory")?;
            journal::Store::new(root, profile)?.load()?;
        }
        Ok(identity::ProfileAdmission::new(profile, store.zone))
    }
    pub(crate) fn initial_content_preflight(
        &self,
        profile: &identity::Profile,
    ) -> Result<(), String> {
        if self.state().windurst_charge_capability.is_none() {
            let store = self
                .storage
                .as_ref()
                .ok_or("Shared character requires pinned storage")?;
            let root = store
                .path
                .parent()
                .ok_or("World save has no character directory")?;
            if journal::Store::new(root, profile)?
                .load()
                .ok()
                .flatten()
                .is_some_and(|j| j.windurst_charge_used())
            {
                return Err("Saved Windurst orb history requires its complete catalog before fresh entry; preserve save".into());
            }
        }
        if self.state().windurst_experiment_capability.is_none() {
            let store = self
                .storage
                .as_ref()
                .ok_or("Shared character requires pinned storage")?;
            let root = store
                .path
                .parent()
                .ok_or("World save has no character directory")?;
            if journal::Store::new(root, profile)?
                // This preliminary content check only inspects decoded
                // history. Explicit fresh reset may retain bounded corrupt
                // bytes until save; fresh's captured ticket still checks
                // IO/size, supported history and byte-exact replacement.
                .load()
                .ok()
                .flatten()
                .is_some_and(|j| j.active().windurst_experiment.used())
            {
                return Err("Saved Horutoto experiment requires its complete catalog before fresh entry; preserve save".into());
            }
        }
        if !self.state().party_abilities_available {
            let store = self
                .storage
                .as_ref()
                .ok_or("Shared character requires pinned storage")?;
            let root = store
                .path
                .parent()
                .ok_or("World save has no character directory")?;
            if journal::Store::new(root, profile)?
                .load()
                .ok()
                .flatten()
                .is_some_and(|j| j.active().party_abilities.enabled())
            {
                return Err(
                    "Saved party ability policy requires complete content before fresh entry"
                        .into(),
                );
            }
        }
        if !self.state().weapon_skills_available {
            let store = self
                .storage
                .as_ref()
                .ok_or("Shared character requires pinned storage")?;
            let root = store
                .path
                .parent()
                .ok_or("World save has no character directory")?;
            if journal::Store::new(root, profile)?
                .load()
                .ok()
                .flatten()
                .is_some_and(|j| j.active().weapon_skills.enabled())
            {
                return Err(
                    "Saved weapon skill policy requires complete content before fresh entry".into(),
                );
            }
        }
        Ok(())
    }
    pub(crate) fn prepare_initial_character(
        &mut self,
        profile: &identity::Profile,
        campaign: Option<world_core::campaign::Campaign>,
        readiness: Option<world_core::race_attributes::Readiness>,
    ) -> Result<PreparedInitial, String> {
        let campaign = campaign_for_profile(campaign, profile);
        if let Some(reason) = profile
            .starting_job
            .and_then(world_core::job_access::blocker)
        {
            return Err(reason.into());
        }
        if let Some(reason) = profile
            .starting_job
            .and_then(|job| self.state().job_catalog_blocker(job))
        {
            return Err(reason.into());
        }
        self.admit_profile_world(profile, readiness)?;
        if self.character.is_some() {
            return Err("Character session is already initialized.".into());
        }
        if profile.appearance.stat_race() != world_core::attributes::Race::Hume
            && (campaign.is_none() || profile.starting_job.is_none())
        {
            return Err("Elvaan creation requires a campaign and named starting job".into());
        }
        let store = self
            .storage
            .as_ref()
            .ok_or("Shared character requires pinned storage")?;
        // Bastok and Windurst characters begin in their own engine-authored
        // start zone. San d'Oria keeps its established catalog-first start.
        if let Some(nation) = campaign.filter(|c| *c != world_core::campaign::Campaign::SanDoria) {
            if store.zone != nation.start_scene() {
                return Err(format!(
                    "A new {} character begins in {}.",
                    nation.label(),
                    nation.start().zone
                ));
            }
        }
        if campaign.is_some() && (profile.starting_job.is_none() || self.state().area.is_none()) {
            return Err(
                "Campaign entry requires a named starting job and an area definition.".into(),
            );
        }
        self.initial_content_preflight(profile)?;
        if self
            .world_selection()
            .is_some_and(|s| s.variant != WorldVariant::Ordinary)
        {
            return Err("A new character cannot start inside an instance".into());
        }
        let character = character::Character::fresh(
            store,
            profile,
            self.state().windurst_experiment_capability.is_some(),
            self.state().windurst_charge_capability.is_some(),
        )?;
        let scene = store.zone;
        let mut candidate = None;
        // Build the entire fresh career/kit before publishing either. Continue
        // and travel never run this initializer; their saved main job is authoritative.
        if let Some(job) = profile.starting_job {
            let mut fresh = self.authority.checkpoint();
            if fresh.career.main().is_some() {
                return Err("Starting job requires a fresh world authority.".into());
            }
            fresh.career = match campaign {
                Some(campaign) => {
                    world_core::jobs::Career::start_campaign_encounters(job, campaign)?
                }
                None => world_core::jobs::Career::start_timed(job)?,
            };
            // A Bastok/Windurst campaign's own nation mission line is its
            // authored rank chain, served from creation (no consulate step).
            if let Some(nation) = campaign.and_then(world_core::campaign::Campaign::own_rank_chain)
            {
                fresh.other_nations.adopt(nation)?;
            }
            if campaign.is_some() {
                {
                    let portable_data = fresh.data_mut();
                    portable_data.real_magic.adopt(portable_data.career)
                }?;
                {
                    let portable_data = fresh.data_mut();
                    portable_data.real_magic.adopt_party(portable_data.career)
                }?;
                fresh.party_battle.adopt_tiered_magic()?;
                {
                    let portable_data = fresh.data_mut();
                    portable_data
                        .inventory
                        .enable_loadout(portable_data.career, portable_data.journey)
                }?;
            }
            // Keep the actual-game material policy already supplied by content.
            // Exploration can have no local loot/shop definition to re-adopt it.
            if campaign.is_some() && self.authority.state().attributes_available {
                {
                    let portable_data = fresh.data_mut();
                    portable_data.party_battle.attributes.adopt(
                        portable_data.career,
                        portable_data.inventory,
                        true,
                    )
                }?;
            }
            if !fresh.loot.materials_enabled() {
                fresh.loot = world_core::loot::Pool::start();
            }
            fresh.tactical = world_core::tactical::Tactical::start(fresh.career)?;
            fresh.sword_study =
                world_core::sword_study::Study::start(fresh.tactical, fresh.career)?;
            if world_core::dagger_study::Study::starting_job(job) {
                fresh.dagger_study =
                    world_core::dagger_study::Study::start(fresh.tactical, fresh.career)?;
            }
            if world_core::staff_study::Study::starting_job(job) {
                fresh.staff_study =
                    world_core::staff_study::Study::start(fresh.tactical, fresh.career)?;
            }
            if campaign.is_some() {
                {
                    let portable_data = fresh.data_mut();
                    portable_data
                        .tactical
                        .adopt_melee(portable_data.career, [0; 4])
                }?;
                world_core::melee_skills::project_studies(&mut fresh);
                {
                    let portable_data = fresh.data_mut();
                    portable_data.real_magic.adopt_support(portable_data.career)
                }?;
                {
                    let portable_data = fresh.data_mut();
                    portable_data
                        .tactical
                        .abilities
                        .adopt(portable_data.career, true)
                }?;
                if self.authority.state().control_available {
                    {
                        let portable_data = fresh.data_mut();
                        portable_data
                            .real_magic
                            .adopt_control(portable_data.career, true)
                    }?;
                }
                if self.authority.state().royal_available {
                    {
                        let portable_data = fresh.data_mut();
                        portable_data
                            .royal_mission
                            .adopt(portable_data.real_magic.control_enabled(), true)
                    }?;
                }
                if self.authority.state().steal_available {
                    {
                        let portable_data = fresh.data_mut();
                        portable_data
                            .steal
                            .adopt(portable_data.career, portable_data.royal_mission.enabled())
                    }?;
                    fresh.steal_claims = world_core::steal::Claims::for_population(
                        fresh.area_identity,
                        fresh.area_combat,
                    );
                }
                if self.authority.state().special_available {
                    {
                        let portable_data = fresh.data_mut();
                        portable_data
                            .special
                            .adopt(portable_data.career, portable_data.royal_mission.enabled())
                    }?;
                }
            }
            if self.authority.state().stars_available {
                {
                    let portable_data = fresh.data_mut();
                    portable_data.stars.adopt(
                        portable_data.career,
                        portable_data.royal_mission.enabled(),
                        true,
                    )
                }?;
            }
            if self.authority.state().item_use_available {
                {
                    let portable_data = fresh.data_mut();
                    portable_data
                        .item_use
                        .adopt(portable_data.career, portable_data.stars.enabled())
                }?;
            }
            if self.authority.state().rank_seven_available {
                {
                    let portable_data = fresh.data_mut();
                    portable_data
                        .rank_seven
                        .adopt(portable_data.royal_mission, true)
                }?;
            }
            if self.authority.state().additional_available {
                {
                    let portable_data = fresh.data_mut();
                    portable_data.afflictions.adopt(portable_data.career, true)
                }?;
                {
                    let portable_data = fresh.data_mut();
                    portable_data
                        .real_magic
                        .adopt_additional(portable_data.career, true)
                }?;
                fresh.party_battle.adopt_additional()?;
            }
            if self.authority.state().medicine_available {
                {
                    let portable_data = fresh.data_mut();
                    portable_data.medicine.adopt(
                        portable_data.career,
                        portable_data.real_magic.additional_enabled(),
                    )
                }?;
            }
            if self.authority.state().kazham_available {
                {
                    let portable_data = fresh.data_mut();
                    portable_data.kazham.adopt(portable_data.career, true)
                }?;
            }
            if self.authority.state().fountain_available {
                {
                    let portable_data = fresh.data_mut();
                    portable_data.afflictions.adopt(portable_data.career, true)
                }?;
                {
                    let portable_data = fresh.data_mut();
                    portable_data.finale.adopt(portable_data.rank_seven, true)
                }?;
            }
            if self.authority.state().lightbringer_available {
                {
                    let portable_data = fresh.data_mut();
                    portable_data.lightbringer.adopt(portable_data.finale, true)
                }?;
            }
            if campaign.is_some() && self.authority.state().physical_available {
                {
                    let portable_data = fresh.data_mut();
                    portable_data.party_battle.physical.adopt(
                        portable_data.career,
                        portable_data.party_battle.attributes,
                        portable_data.tactical.skills,
                        portable_data.afflictions.enabled(),
                    )
                }?;
            }
            if campaign.is_some() && self.authority.state().combat_families_available {
                {
                    let portable_data = fresh.data_mut();
                    portable_data
                        .tactical
                        .skills
                        .adopt_extension(portable_data.career, true)
                }?;
            }
            if campaign.is_some() && self.authority.state().defenses_available {
                {
                    let portable_data = fresh.data_mut();
                    portable_data
                        .tactical
                        .skills
                        .adopt_defense(portable_data.career, true)
                }?;
            }
            if campaign.is_some() && self.authority.state().ranged_available {
                {
                    let portable_data = fresh.data_mut();
                    portable_data
                        .tactical
                        .skills
                        .adopt_ranged(portable_data.career, true)
                }?;
            }
            if campaign.is_some() && self.authority.state().weapon_skills_available {
                {
                    let portable_data = fresh.data_mut();
                    portable_data.weapon_skills.adopt(
                        portable_data.career,
                        portable_data.party_battle.physical,
                        portable_data.tactical.skills,
                        true,
                    )
                }?;
            }
            if campaign.is_some() && self.authority.state().party_abilities_available {
                {
                    let portable_data = fresh.data_mut();
                    portable_data.party_abilities.adopt(
                        portable_data.career,
                        portable_data.party_battle.physical,
                        portable_data.tactical.abilities,
                        true,
                    )
                }?;
            }
            let starter_weapon = world_core::equipment::fresh_starter(job, campaign.is_some());
            if let Some(starter_weapon) = starter_weapon {
                if !fresh.inventory.add(starter_weapon, 1) {
                    return Err("Starting weapon exceeds inventory capacity.".into());
                }
                if campaign.is_some()
                    && !{
                        let portable_data = fresh.data_mut();
                        portable_data
                            .inventory
                            .equip(Some(starter_weapon), portable_data.career)
                    }
                {
                    return Err("Starting weapon is not legal for the selected job.".into());
                }
            }
            if let Some(nation) = campaign {
                give_starter_outfit(&mut fresh, profile.appearance, job, nation)?;
            }
            let caps = world_core::resources::caps(fresh.career);
            fresh.health.hp = caps.hp;
            fresh.magic.clamp_to_cap(caps.mp);
            for scroll in [
                world_core::spellbook::Scroll::Cure,
                world_core::spellbook::Scroll::Stone,
            ] {
                // A White or Black Mage's starting items hold one already.
                if fresh.inventory.count(scroll.item()) > 0 {
                    continue;
                }
                if !fresh.inventory.add(scroll.item(), 1) {
                    return Err("Starting career kit exceeds inventory capacity.".into());
                }
            }
            if fresh.inventory.weapon == Some(world_core::inventory::Item::TrainingBlade)
                && !world_core::job_content::blade_allowed(fresh.career)
            {
                fresh.inventory.weapon = None;
            }
            if profile.appearance.stat_race() != world_core::attributes::Race::Hume {
                {
                    let portable_data = fresh.data_mut();
                    portable_data
                        .party_battle
                        .race_attributes
                        .adopt_with_readiness(
                            portable_data.career,
                            portable_data.inventory,
                            portable_data.party_battle.attributes,
                            profile.appearance.stat_race(),
                            readiness.ok_or("Missing validated race policy")?,
                        )
                }?;
                // The race's own maximum: a new character starts whole.
                let caps = world_core::authority::checkpoint_resource_caps(&fresh);
                fresh.health.hp = caps.hp;
                fresh.magic.mana = caps.mp;
            }
            self.authority.preflight_restore(fresh.clone())?;
            candidate = Some(fresh.clone());
        }
        Ok(PreparedInitial {
            profile: profile.clone(),
            scene,
            character,
            checkpoint: candidate,
        })
    }
    pub(crate) fn publish_initial_character(
        &mut self,
        entry: &identity::CharacterEntry,
        prepared: PreparedInitial,
    ) -> Result<(), String> {
        self.require_entry()?;
        self.require_session(entry)?;
        self.admit_entry_presentation(entry)?;
        if self.character.is_some()
            || entry.view().profile.as_ref() != Some(&prepared.profile)
            || self
                .storage
                .as_ref()
                .is_none_or(|s| s.zone != prepared.scene)
        {
            return Err("Prepared character identity or world changed".into());
        }
        if let Some(checkpoint) = prepared.checkpoint {
            self.authority.restore(checkpoint)?;
        }
        self.publish_presentation(None);
        self.character = Some(prepared.character);
        if self.bank_owner().is_some() {
            self.authority.new_to_bank();
        }
        self.tend_bank();
        Ok(())
    }
    pub fn character_save_path(&self) -> Option<&std::path::Path> {
        self.character.as_ref().map(character::Character::path)
    }
    pub fn saved_record(&self, store: &save::SaveStore) -> Result<save::Snapshot, String> {
        self.require_entry()?;
        let store = self.store(store)?;
        if let Some(character) = &self.character {
            character
                .reload_selected(
                    store,
                    self.world_selection()
                        .ok_or("Missing current world selection")?,
                )
                .map(|(_, snapshot)| snapshot)
        } else {
            store.read()
        }
    }
    pub(crate) fn is_prepared(&self) -> bool {
        self.character.is_none() && self.gate.as_ref().is_some_and(|gate| !gate.entered())
    }
    pub(crate) fn into_prepared(self) -> Authority {
        self.authority
    }
    pub fn continue_character(
        &mut self,
        entry: &mut identity::CharacterEntry,
    ) -> Result<save::Camera, String> {
        if self.holla_retreat_pending() {
            return Err("Complete or cancel Holla withdrawal before Continue".into());
        }
        self.require_session(entry)?;
        self.admit_entry_presentation(entry)?;
        if entry.view().playing {
            return Err("Character is already entered.".into());
        }
        let profile = entry
            .view()
            .profile
            .as_ref()
            .ok_or("Select a saved character first.")?;
        let store = self
            .storage
            .as_ref()
            .ok_or("Shared character requires pinned storage")?;
        self.state().validate_area_scene(store.zone)?;
        let (mut character, snapshot) = character::Character::continued_selected(
            store,
            profile,
            entry.allows_legacy(),
            self.world_selection().ok_or("Missing selected world")?,
        )?;
        let snapshot =
            character.prepare_objective(self.state().area_objective_def.as_deref(), snapshot)?;
        let snapshot = character.prepare_loot(self.state().area_loot_def.as_deref(), snapshot)?;
        let snapshot = character.prepare_shop(self.state().area_shop_def.as_deref(), snapshot)?;
        let snapshot =
            windurst_experiment::prepare_character(&mut self.authority, &mut character, snapshot)?;
        let camera = self.apply_snapshot_for_profile(snapshot, Some(profile))?;
        self.authority.dismiss_alter_egos();
        // Existing profile entry is infallible after the preconditions above.
        entry.enter(String::new())?;
        let capsule = character.presentation_checkpoint();
        self.character = Some(character);
        self.publish_presentation(capsule);
        Ok(camera)
    }
    /// Swap only after destination support/actors and the complete journal validate.
    pub fn travel(
        &mut self,
        destination: Authority,
        store: save::SaveStore,
        camera: save::Camera,
    ) -> Result<save::Camera, String> {
        if self.pending_service.is_some() {
            return Err("Complete or cancel the pending NPC transport first".into());
        }
        self.arrive_world(destination, store, camera, None, None)
    }
    /// A live host movement crossing is the sole boundary permit. The client
    /// cannot choose an arrival pose or turn a menu travel into a boundary hop.
    pub fn cross_world(
        &mut self,
        exit: connections::Exit,
        destination: Authority,
        store: save::SaveStore,
        camera: save::Camera,
    ) -> Result<save::Camera, String> {
        if self.pending_exit != Some(exit)
            || self
                .storage
                .as_ref()
                .is_none_or(|s| s.zone != exit.source())
            || store.zone != exit.destination()
            || !self.boundary_eligible()
        {
            return Err(
                "World crossing requires the host's live exit permit and linked destination."
                    .into(),
            );
        }
        if let Some(reason) = self
            .state()
            .story_passage_blocker(exit.source(), exit.destination())
        {
            return Err(reason.into());
        }
        self.arrive_world(destination, store, camera, Some(exit), None)
    }
    fn arrive_world(
        &mut self,
        destination: Authority,
        store: save::SaveStore,
        camera: save::Camera,
        exit: Option<connections::Exit>,
        service_pose: Option<(glam::Vec3, f32, f32)>,
    ) -> Result<save::Camera, String> {
        self.arrive_world_with_departure(destination, store, camera, exit, service_pose, None)
    }
    fn arrive_world_with_departure(
        &mut self,
        mut destination: Authority,
        store: save::SaveStore,
        camera: save::Camera,
        exit: Option<connections::Exit>,
        service_pose: Option<(glam::Vec3, f32, f32)>,
        departure: Option<holla_retreat::Departure>,
    ) -> Result<save::Camera, String> {
        self.require_entry()?;
        // re807: a quest monster an event called up stays behind (retail
        // despawns it when its claimant leaves the zone).
        self.authority.dismiss_quest_spawns()?;
        self.configure_experiment_destination(&mut destination)?;
        if self.state().puppetmaster_instance.active() {
            return Err("Use checked instance return before ordinary travel".into());
        }
        validate_world_selection(&destination, WorldSelection::ordinary(store.zone))?;
        destination.state().validate_area_scene(store.zone)?;
        let current = self
            .storage
            .as_ref()
            .ok_or("Travel requires pinned storage")?;
        if current.zone == store.zone
            || current.path.parent() != store.path.parent()
            || store
                .path
                .parent()
                .is_none_or(|p| save::SaveStore::new(p, store.zone).path != store.path)
        {
            return Err("Travel destination must be another world of this character.".into());
        }
        // re800: the area the character leaves (WotG arrival events).
        let left = world_core::shadowreign::zone_of_scene(current.zone);
        if self.state().player.motion.airborne() {
            return Err("Land before travelling.".into());
        }
        if self.state().conversation.is_open()
            || self.state().emote.is_some()
            || self.state().shop.is_some()
        {
            return Err("Close dialogue or finish the emote before travelling.".into());
        }
        let paused = departure.as_ref().map_or(self.state().paused, |d| d.paused);
        // A Shantotto Ascension's arrival scenes ask whether the character
        // rode in.
        let riding = self.state().ride.is_some();
        let departing = match departure {
            Some(d) => d.checkpoint,
            None => self.authority.pet_departure_checkpoint()?,
        };
        let mut outgoing = snapshot_checkpoint(&departing, current.zone, camera);
        // Effects cannot cross a world/zone transaction. Preserve the checked
        // lineage counter, but never carry an accepted action into an arrival.
        outgoing.fire_witness.retire();
        // Stage the interruption with the travel transaction; a refused arrival
        // leaves the live source untouched and an accepted one keeps paid clocks.
        outgoing.bard_runtime.depart_player();
        outgoing.bard_tempo.depart_player();
        outgoing.retire_ambient()?;
        if let Some(def) = destination.state().area_shop_def.as_ref() {
            outgoing.wallet = outgoing.wallet.prepare();
            outgoing.loot = def.prepare_pool(outgoing.loot, outgoing.progression.wins)?;
        }
        // re705: a town shopkeeper's session shop needs the wallet too.
        if !destination.state().vendor_shops.is_empty() {
            outgoing.wallet = outgoing.wallet.prepare();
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
        let admission = self.cop_admission_arrival(exit, &destination, store.zone);
        // An owned zone line arrives at its marker (re701).
        let line_pose = exit.and_then(|e| {
            self.pending_line
                .filter(|(taken, _)| *taken == e)
                .map(|(_, line)| line.arrival_pose())
        });
        let character = self
            .character
            .as_mut()
            .ok_or("Shared character session is not initialized")?;
        let pose = if let Some((mut position, heading, yaw)) = admission
            .or(line_pose)
            .or_else(|| exit.map(|e| e.arrival()))
            .or(service_pose)
        {
            let collision = &destination.state().collision;
            let ground = collision
                .ground(glam::Vec2::new(position.x, position.z), position.y + 1.)
                .ok_or("Linked arrival has no supported ground")?;
            if (ground.height - position.y).abs() > 1. {
                return Err("Linked arrival ground exceeds its calibrated height band.".into());
            }
            position.y = ground.height;
            Some((position.to_array(), heading, yaw))
        } else {
            None
        };
        let arena = destination.state().area.clone();
        let (candidate, incoming) = character.arrival_at_then(
            outgoing.clone(),
            base.clone(),
            pose,
            destination.state().area_objective_def.as_deref(),
            destination.state().area_loot_def.as_deref(),
            destination.state().area_shop_def.as_deref(),
            |incoming| {
                // Arriving in the arena of an open battlefield wakes its
                // standing opponents, whatever its saved visit held.
                let fields = incoming.battlefields;
                let spires = incoming.cop_battlefields;
                let data = incoming.data_mut();
                world_core::battlefield::wake_arena(
                    arena.as_deref(),
                    &fields,
                    &mut data.area_combat,
                    &mut data.area_motion,
                )?;
                world_core::battlefield::wake_line_arena(
                    arena.as_deref(),
                    &spires,
                    &mut data.area_combat,
                    &mut data.area_motion,
                )
                .map(|_| ())
            },
        )?;
        destination.restore(checkpoint(&(incoming)))?;
        // What the event channels held before the arrival scenes: Rhapsodies
        // of Vana'diel's arrival waits while another line's plays.
        let channels = |d: &Authority| {
            (
                d.state().maw_event.map(|m| m.2),
                d.state().sandoria_event.map(|c| c.serial),
            )
        };
        let quiet = channels(&destination);
        // re800: WotG mission 3's arrival event (Southern San d'Oria [S]
        // from East Ronfaure [S]).
        destination.wings_arrival(left);
        // A nation mission's reminder on the way out (Bastok 3-1).
        destination.mission_arrival(left);
        // re806: the Crystal War quests' arrival (must-zone marks, Jugner
        // Forest [S] and North Gustaberg [S] arrival events).
        destination.crystal_war_arrival(left);
        // re816: Seekers of Adoulin's arrivals (Ceizak Battlegrounds on
        // Onward to Adoulin, Western Adoulin on Heartwings and the
        // Kindhearted).
        destination.soa_arrival(left);
        // A Shantotto Ascension's arrival scenes (Windurst Walls, the
        // Sarutabaruta fields), from the area left.
        destination.asa_arrival(left, riding);
        // A Crystalline Prophecy's arrival scenes that ask the area left
        // (the Hall of the Gods from Ro'Maeve, Lower Delkfutt's Tower from
        // Qufim Island).
        destination.acp_arrival(left);
        // Rhapsodies of Vana'diel's arrival scenes (the nation towns, Selbina
        // and Mhaura, Lower Delkfutt's Tower from Qufim Island, Port Jeuno,
        // Whitegate, Alzadaal, The Shrouded Maw, Southern San d'Oria [S]),
        // unless another line's scene plays.
        if channels(&destination) == quiet {
            destination.rov_arrival(left);
        }
        if paused {
            destination.receive(
                &world_core::authority::Request {
                    sequence: destination.next_sequence(),
                    command: world_core::authority::Command::TogglePause,
                }
                .encode()?,
            )?;
        }
        character.commit(candidate)?;
        self.publish_presentation(None);
        self.authority = destination.with_session(self.authority.state());
        self.storage = Some(store);
        self.pending_exit = None;
        self.pending_line = None;
        self.pending_home = false;
        self.pending_service = None;
        Ok(saved_camera(&(incoming)))
    }
    /// F9 across worlds restores the committed character without saving live progress.
    pub fn restore_world(
        &mut self,
        destination: Authority,
        store: save::SaveStore,
    ) -> Result<save::Camera, String> {
        self.restore_world_selected(
            destination,
            store.clone(),
            WorldSelection::ordinary(store.zone),
        )
    }
    pub fn restore_world_selected(
        &mut self,
        mut destination: Authority,
        store: save::SaveStore,
        selection: WorldSelection,
    ) -> Result<save::Camera, String> {
        if self.holla_retreat_pending() {
            return Err("Complete or cancel Holla withdrawal before loading".into());
        }
        self.require_entry()?;
        self.configure_experiment_destination(&mut destination)?;
        validate_world_selection(&destination, selection)?;
        destination.state().validate_area_scene(store.zone)?;
        let current = self
            .storage
            .as_ref()
            .ok_or("Load requires pinned storage")?;
        if self.world_selection() == Some(selection)
            || current.path.parent() != store.path.parent()
            || store
                .path
                .parent()
                .is_none_or(|p| save::SaveStore::new(p, store.zone).path != store.path)
        {
            return Err("Load destination must be another world of this character.".into());
        }
        let character = self
            .character
            .as_ref()
            .ok_or("Shared character session is not initialized")?;
        let (mut loaded, incoming) = character.reload_selected(&store, selection)?;
        let incoming = loaded
            .prepare_objective(destination.state().area_objective_def.as_deref(), incoming)?;
        let incoming =
            loaded.prepare_loot(destination.state().area_loot_def.as_deref(), incoming)?;
        let incoming =
            loaded.prepare_shop(destination.state().area_shop_def.as_deref(), incoming)?;
        let incoming =
            windurst_experiment::prepare_character(&mut destination, &mut loaded, incoming)?;
        destination.restore(checkpoint(&(incoming)))?;
        if self.state().paused {
            destination.receive(
                &world_core::authority::Request {
                    sequence: destination.next_sequence(),
                    command: world_core::authority::Command::TogglePause,
                }
                .encode()?,
            )?;
        }
        self.publish_presentation(None);
        self.authority = destination.with_session(self.authority.state());
        self.storage = Some(store);
        let capsule = loaded.presentation_checkpoint();
        self.character = Some(loaded);
        self.selection = Some(selection);
        self.publish_presentation(capsule);
        self.pending_exit = None;
        self.pending_home = false;
        self.pending_service = None;
        Ok(saved_camera(&(incoming)))
    }
    pub fn load(&mut self, store: &save::SaveStore) -> Result<save::Camera, String> {
        self.require_entry()?;
        self.load_record(store)
    }
    /// Menu continuation restores only the host-pinned record, before opening
    /// the character gate. A failed read/validation leaves authority untouched.
    pub(crate) fn continue_saved(
        &mut self,
        entry: &mut identity::CharacterEntry,
    ) -> Result<save::Camera, String> {
        self.require_session(entry)?;
        self.admit_entry_presentation(entry)?;
        if entry.view().playing || entry.view().profile.is_none() {
            return Err("Select a saved character before continuing a journey.".into());
        }
        let store = self
            .storage
            .clone()
            .ok_or("Host has no saved journey storage")?;
        if !entry.allows_legacy() {
            return Err("This character has no legacy journey to continue.".into());
        }
        let camera = self.load_record(&store)?;
        entry.enter(String::new())?;
        Ok(camera)
    }
    fn load_record(&mut self, store: &save::SaveStore) -> Result<save::Camera, String> {
        if self.holla_retreat_pending() {
            return Err("Complete or cancel Holla withdrawal before loading".into());
        }
        let pinned = self.store(store)?.clone();
        if let Some(character) = &self.character {
            let (mut loaded, snapshot) = character.reload_selected(
                &pinned,
                self.world_selection()
                    .ok_or("Missing current world selection")?,
            )?;
            let snapshot =
                loaded.prepare_objective(self.state().area_objective_def.as_deref(), snapshot)?;
            let snapshot = loaded.prepare_loot(self.state().area_loot_def.as_deref(), snapshot)?;
            let snapshot = loaded.prepare_shop(self.state().area_shop_def.as_deref(), snapshot)?;
            let snapshot =
                windurst_experiment::prepare_character(&mut self.authority, &mut loaded, snapshot)?;
            let camera = self.apply_snapshot(snapshot)?;
            let capsule = loaded.presentation_checkpoint();
            self.character = Some(loaded);
            self.publish_presentation(capsule);
            Ok(camera)
        } else {
            let bundle = pinned.read_bundle()?;
            let selection = self.world_selection();
            let allow_non_hume = self.gate.is_none();
            let bundle = windurst_experiment::prepare_legacy(
                &mut self.authority,
                &pinned,
                bundle,
                selection,
                allow_non_hume,
            )?;
            let camera = self.apply_snapshot(bundle.gameplay)?;
            self.publish_presentation(bundle.presentation);
            Ok(camera)
        }
    }
    fn apply_snapshot(&mut self, snapshot: save::Snapshot) -> Result<save::Camera, String> {
        let profile = self.character.as_ref().map(|c| c.profile().clone());
        self.apply_snapshot_for_profile(snapshot.clone(), profile.as_ref())
    }
    fn apply_snapshot_for_profile(
        &mut self,
        snapshot: save::Snapshot,
        profile: Option<&identity::Profile>,
    ) -> Result<save::Camera, String> {
        snapshot.validate()?;
        if self
            .world_selection()
            .is_some_and(|s| snapshot.world_selection().ok() != Some(s))
        {
            return Err("Saved character variant/attempt differs from selected content".into());
        }
        if let Some(profile) = profile {
            snapshot.validate_profile(profile)?;
        }

        // Unbound legacy loads remain Hume-only. A committed character uses its
        // immutable profile above; diagnostic hosts may exercise internal contexts.
        if self.gate.is_some()
            && profile.is_none()
            && snapshot
                .party_battle
                .race_attributes
                .race()
                .is_some_and(|race| race != world_core::attributes::Race::Hume)
        {
            return Err(
                "Saved race context differs from the supported character profile; preserve save"
                    .into(),
            );
        }
        self.authority.restore(checkpoint(&(snapshot.clone())))?;
        self.pending_exit = None;
        self.pending_home = false;
        self.pending_service = None;
        Ok(saved_camera(&(snapshot.clone())))
    }
    fn admit_entry_presentation(&self, entry: &identity::CharacterEntry) -> Result<(), String> {
        entry.admit_selected()?;
        if let Some(profile) = entry.view().profile.as_ref() {
            self.admit_profile_world(profile, entry.race_readiness().copied())?;
        }
        if let Some(caps) = entry.presentation_capabilities() {
            self.state().validate_area_scene(caps.scene())?;
            if self
                .storage
                .as_ref()
                .is_some_and(|store| store.zone != caps.scene())
            {
                return Err("Character presentation belongs to another world".into());
            }
        }
        Ok(())
    }
    fn require_session(&self, entry: &identity::CharacterEntry) -> Result<(), String> {
        self.require_content_configuration()?;
        if self
            .gate
            .as_ref()
            .is_some_and(|gate| gate.same_session(&entry.gate()))
        {
            Ok(())
        } else {
            Err("Character entry does not belong to this host session.".into())
        }
    }
}
pub(crate) fn validate_world_selection(
    authority: &Authority,
    selection: WorldSelection,
) -> Result<(), String> {
    selection.validate()?;
    authority.state().validate_area_scene(selection.scene)?;
    let state = authority.state();
    let derived = state.area.as_ref().is_some_and(|a| {
        a.identity() == world_core::puppetmaster_trial_instance::derived_population()
    });
    match selection.variant {
        WorldVariant::Ordinary if state.puppetmaster_instance.active() || derived => {
            return Err("Ordinary selection cannot load an instance population".into());
        }
        WorldVariant::PuppetmasterTrial(attempt) => {
            if !derived
                || !state.puppetmaster_trial_runtime_available
                || state.area_objective_def.is_some()
                || state.area_loot_def.is_some()
                || state.area_shop_def.is_some()
            {
                return Err("Selected instance requires exact derived runtime content without ordinary sidecars".into());
            }
            if state.puppetmaster_instance.active()
                && state.puppetmaster_trial.progress.attempt() != Some(attempt)
            {
                return Err("Prepared runtime belongs to another instance attempt".into());
            }
        }
        _ => {}
    }
    Ok(())
}

fn snapshot(state: &State, zone: u64, camera: save::Camera) -> save::Snapshot {
    let mut population = state.area_combat;
    let mut fire_witness = state.fire_witness.clone();
    fire_witness.observe_population(&mut population);
    if fire_witness
        .validate_bound(
            state.area.as_ref().map_or(0, |area| area.identity()),
            &population,
            state.clock.ticks(),
        )
        .is_err()
        || fire_witness.validate_cast(state.real_magic).is_err()
    {
        fire_witness = fire_witness.without_admission();
    }
    let mut record = save::Snapshot::new(save::SnapshotData {
        mixed: state.mixed.clone(),
        area_identity: state.area.as_ref().map_or(0, |a| a.identity()),
        area_combat: population,
        area_motion: state.area_motion,
        area_loot: state.area_loot,
        area_shop: state.area_shop,
        storage: state.storage,
        wallet: state.wallet,
        area_objective: state.area_objective,
        nation_mission: state.nation_mission,
        other_nations: state.other_nations,
        windurst_experiment: state.windurst_experiment,
        windurst_charge: state.windurst_charge,
        warp_book: state.warp_book,
        wotg: state.wotg,
        abyssea: state.abyssea,
        soa: state.soa,
        titles: state.titles,
        claimed: state.claimed,
        crafts: state.crafts,
        fishing: state.fishing,
        angling: state.angling,
        meal: state.meal,
        conquest: state.conquest,
        roe: state.roe,
        mog_room: state.mog_room.clone(),
        side: state.side.clone(),
        acp: state.acp,
        post75_abilities: state.post75_abilities,
        job_kit: state.job_kit.clone(),
        item_uses: state.item_uses.clone(),
        dynamis: state.dynamis,
        amk: state.amk,
        asa: state.asa,
        rov: state.rov,
        assault: state.assault,
        nyzul: state.nyzul,
        weapon_points: state.weapon_points,
        magic_skills: state.magic_skills,
        quest_log: state.quest_log,
        trust: state.trust_record(),
        mog_house: state.mog_house,
        fire_witness,
        paladin: state.paladin,
        paladin_rewards: state.paladin_rewards,
        dark_knight: state.dark_knight,
        dark_magic: state.dark_magic,
        dark_knight_rewards: state.dark_knight_rewards,
        ranger: state.ranger,
        ranger_rewards: state.ranger_rewards,
        samurai: state.samurai,
        samurai_rewards: state.samurai_rewards,
        pets: state.pets,
        beastmaster: state.beastmaster,
        beastmaster_rewards: state.beastmaster_rewards,
        dragoon: state.dragoon,
        dragoon_rewards: state.dragoon_rewards,
        summoner: state.summoner,
        summoner_rewards: state.summoner_rewards,
        bard_rewards: state.bard_rewards,
        ninja_shadows: state.ninja_shadows,
        ninja_runtime: state.ninja_runtime,
        blue_book: state.blue_book,
        corsair_roll: state.corsair_roll,
        dancer_state: state.dancer_state,
        key_items: state.key_items,
        zilart: state.zilart,
        battlefields: state.battlefields,
        cop: state.cop,
        cop_battlefields: state.cop_battlefields,
        aht: state.aht,
        aht_battlefields: state.aht_battlefields,
        scholar_state: state.scholar_state,
        summoner_wards: state.summoner_wards,
        puppetmaster: state.puppetmaster,
        puppetmaster_rewards: state.puppetmaster_rewards,
        puppetmaster_effects: state.puppetmaster_effects,
        puppetmaster_triggers: state.puppetmaster_triggers,
        puppetmaster_feedback: state.puppetmaster_feedback,
        puppetmaster_circuits: state.puppetmaster_circuits,
        puppetmaster_damage: state.puppetmaster_damage,
        puppetmaster_toolkit: state.puppetmaster_toolkit,
        puppetmaster_trial: state.puppetmaster_trial,
        puppetmaster_witness: state.puppetmaster_witness,
        puppetmaster_instance: state.puppetmaster_instance,
        puppetmaster_trial_effects: state.puppetmaster_trial_effects,
        puppetmaster_trial_runtime: state.puppetmaster_trial_runtime,
        puppetmaster_stringing: state.puppetmaster_stringing,
        puppetmaster_auxiliary: state.puppetmaster_auxiliary,
        puppetmaster_gear_effects: state.puppetmaster_gear_effects,
        bard_knowledge: state.bard_knowledge,
        bard_runtime: state.bard_runtime,
        bard_effects: state.bard_effects,
        bard_tempo: state.bard_tempo,
        ambient: state.ambient,
        pet_effects: state.pet_effects,
        royal_mission: state.royal_mission,
        stars: state.stars,
        qubia_challenge: state.qubia_challenge,
        horlais_challenge: state.horlais_challenge,
        castle_zvahl_challenge: state.castle_zvahl_challenge,
        steal: state.steal,
        steal_claims: state.steal_claims,
        special: state.special,
        maat: state.maat,
        item_use: state.item_use,
        medicine: state.medicine,
        kazham: state.kazham,
        rank_seven: state.rank_seven,
        marauder: state.marauder,
        secret_weapon: state.secret_weapon,
        afflictions: state.afflictions,
        field_magic: state.field_magic,
        finale: state.finale,
        fountain: state.fountain,
        lightbringer: state.lightbringer,
        quests: state.quests,
        limit_break: state.limit_break,
        battle_group: state.battle_group,
        battle_magic: state.battle_magic,
        party_battle: state.party_battle,
        zone,
        position: state.player.position.to_array(),
        motion: state.player.motion,
        heading: state.player.heading,
        walked: state.player.distance_walked,
        yaw: camera.yaw,
        pitch: camera.pitch,
        distance: camera.distance,
        journey: state.journey,
        clock: state.clock,
        inventory: state.inventory,
        progression: state.progression,
        career: state.career,
        magic: state.magic,
        real_magic: state.real_magic,
        tactical: state.tactical,
        thf: state.thf,
        support_abilities: state.support_abilities,
        mnk_toolkit: state.mnk_toolkit,
        skillchains: state.skillchains,
        merit_weapon_skills: state.merit_weapon_skills,
        merit_weapon_skill_book: state.merit_weapon_skill_book,
        merits: state.merits,
        general_merits: state.general_merits,
        group1_merits: state.group1_merits,
        artifacts: state.artifacts,
        weapon_skill_unlocks: state.weapon_skill_unlocks,
        projectile: state.projectile,
        ranged_weapon_skill: state.ranged_weapon_skill,
        party_abilities: state.party_abilities,
        enmity: state.enmity,
        weapon_skills: state.weapon_skills,
        weapon_skill_effects: state.weapon_skill_effects,
        sword_study: state.sword_study,
        staff_study: state.staff_study,
        dagger_study: state.dagger_study,
        hand_study: state.hand_study,
        poison: state.poison,
        loot: state
            .loot
            .for_holdings(&state.inventory, &state.storage, state.progression.wins),
        role: state.role,
        health: state.health,
        brace: state.brace,
        rival: state.rival.map(|r| r.record),
        practice: state.practice,
    });
    record.lower_mana();
    record
}
fn snapshot_checkpoint(state: &Checkpoint, zone: u64, camera: save::Camera) -> save::Snapshot {
    let mut population = state.area_combat;
    let mut fire_witness = state.fire_witness.clone();
    fire_witness.observe_population(&mut population);
    if fire_witness
        .validate_bound(state.area_identity, &population, state.clock.ticks())
        .is_err()
        || fire_witness.validate_cast(state.real_magic).is_err()
    {
        fire_witness = fire_witness.without_admission();
    }
    let mut record = save::Snapshot::new(save::SnapshotData {
        mixed: state.mixed.clone(),
        area_identity: state.area_identity,
        area_combat: population,
        area_motion: state.area_motion,
        area_loot: state.area_loot,
        area_shop: state.area_shop,
        storage: state.storage,
        wallet: state.wallet,
        area_objective: state.area_objective,
        nation_mission: state.nation_mission,
        other_nations: state.other_nations,
        windurst_experiment: state.windurst_experiment,
        windurst_charge: state.windurst_charge,
        warp_book: state.warp_book,
        wotg: state.wotg,
        abyssea: state.abyssea,
        soa: state.soa,
        titles: state.titles,
        claimed: state.claimed,
        crafts: state.crafts,
        fishing: state.fishing,
        angling: state.angling,
        meal: state.meal,
        conquest: state.conquest,
        roe: state.roe,
        mog_room: state.mog_room.clone(),
        side: state.side.clone(),
        acp: state.acp,
        post75_abilities: state.post75_abilities,
        job_kit: state.job_kit.clone(),
        item_uses: state.item_uses.clone(),
        dynamis: state.dynamis,
        amk: state.amk,
        asa: state.asa,
        rov: state.rov,
        assault: state.assault,
        nyzul: state.nyzul,
        weapon_points: state.weapon_points,
        magic_skills: state.magic_skills,
        quest_log: state.quest_log,
        trust: state.trust,
        mog_house: state.mog_house,
        fire_witness,
        paladin: state.paladin,
        paladin_rewards: state.paladin_rewards,
        dark_knight: state.dark_knight,
        dark_magic: state.dark_magic,
        dark_knight_rewards: state.dark_knight_rewards,
        ranger: state.ranger,
        ranger_rewards: state.ranger_rewards,
        samurai: state.samurai,
        samurai_rewards: state.samurai_rewards,
        pets: state.pets,
        beastmaster: state.beastmaster,
        beastmaster_rewards: state.beastmaster_rewards,
        dragoon: state.dragoon,
        dragoon_rewards: state.dragoon_rewards,
        summoner: state.summoner,
        summoner_rewards: state.summoner_rewards,
        bard_rewards: state.bard_rewards,
        ninja_shadows: state.ninja_shadows,
        ninja_runtime: state.ninja_runtime,
        blue_book: state.blue_book,
        corsair_roll: state.corsair_roll,
        dancer_state: state.dancer_state,
        key_items: state.key_items,
        zilart: state.zilart,
        battlefields: state.battlefields,
        cop: state.cop,
        cop_battlefields: state.cop_battlefields,
        aht: state.aht,
        aht_battlefields: state.aht_battlefields,
        scholar_state: state.scholar_state,
        summoner_wards: state.summoner_wards,
        puppetmaster: state.puppetmaster,
        puppetmaster_rewards: state.puppetmaster_rewards,
        puppetmaster_effects: state.puppetmaster_effects,
        puppetmaster_triggers: state.puppetmaster_triggers,
        puppetmaster_feedback: state.puppetmaster_feedback,
        puppetmaster_circuits: state.puppetmaster_circuits,
        puppetmaster_damage: state.puppetmaster_damage,
        puppetmaster_toolkit: state.puppetmaster_toolkit,
        puppetmaster_trial: state.puppetmaster_trial,
        puppetmaster_witness: state.puppetmaster_witness,
        puppetmaster_instance: state.puppetmaster_instance,
        puppetmaster_trial_effects: state.puppetmaster_trial_effects,
        puppetmaster_trial_runtime: state.puppetmaster_trial_runtime,
        puppetmaster_stringing: state.puppetmaster_stringing,
        puppetmaster_auxiliary: state.puppetmaster_auxiliary,
        puppetmaster_gear_effects: state.puppetmaster_gear_effects,
        bard_knowledge: state.bard_knowledge,
        bard_runtime: state.bard_runtime,
        bard_effects: state.bard_effects,
        bard_tempo: state.bard_tempo,
        ambient: state.ambient,
        pet_effects: state.pet_effects,
        royal_mission: state.royal_mission,
        stars: state.stars,
        qubia_challenge: state.qubia_challenge,
        horlais_challenge: state.horlais_challenge,
        castle_zvahl_challenge: state.castle_zvahl_challenge,
        steal: state.steal,
        steal_claims: state.steal_claims,
        special: state.special,
        maat: state.maat,
        item_use: state.item_use,
        medicine: state.medicine,
        kazham: state.kazham,
        rank_seven: state.rank_seven,
        marauder: state.marauder,
        secret_weapon: state.secret_weapon,
        afflictions: state.afflictions,
        field_magic: state.field_magic,
        finale: state.finale,
        fountain: state.fountain,
        lightbringer: state.lightbringer,
        quests: state.quests,
        limit_break: state.limit_break,
        battle_group: state.battle_group,
        battle_magic: state.battle_magic,
        party_battle: state.party_battle,
        zone,
        position: state.position.to_array(),
        motion: state.motion,
        heading: state.heading,
        walked: state.walked,
        yaw: camera.yaw,
        pitch: camera.pitch,
        distance: camera.distance,
        journey: state.journey,
        clock: state.clock,
        inventory: state.inventory,
        progression: state.progression,
        career: state.career,
        magic: state.magic,
        real_magic: state.real_magic,
        tactical: state.tactical,
        thf: state.thf,
        support_abilities: state.support_abilities,
        mnk_toolkit: state.mnk_toolkit,
        skillchains: state.skillchains,
        merit_weapon_skills: state.merit_weapon_skills,
        merit_weapon_skill_book: state.merit_weapon_skill_book,
        merits: state.merits,
        general_merits: state.general_merits,
        group1_merits: state.group1_merits,
        artifacts: state.artifacts,
        weapon_skill_unlocks: state.weapon_skill_unlocks,
        projectile: state.projectile,
        ranged_weapon_skill: state.ranged_weapon_skill,
        party_abilities: state.party_abilities,
        enmity: state.enmity,
        weapon_skills: state.weapon_skills,
        weapon_skill_effects: state.weapon_skill_effects,
        sword_study: state.sword_study,
        staff_study: state.staff_study,
        dagger_study: state.dagger_study,
        hand_study: state.hand_study,
        poison: state.poison,
        loot: state
            .loot
            .for_holdings(&state.inventory, &state.storage, state.progression.wins),
        role: state.role,
        health: state.health,
        brace: state.brace,
        rival: state.rival,
        practice: state.practice,
    });
    record.lower_mana();
    record
}
fn checkpoint(snapshot: &save::Snapshot) -> Checkpoint {
    checkpoint_ref(snapshot)
}
/// Borrow the large durable snapshot when only a validated checkpoint view is
/// needed. Keep the owned adapter for existing transfer call sites.
fn checkpoint_ref(snapshot: &save::Snapshot) -> Checkpoint {
    let mut population = snapshot.area_combat;
    let mut fire_witness = snapshot.fire_witness.clone();
    fire_witness.observe_population(&mut population);
    Checkpoint::new(world_core::authority::CheckpointData {
        mixed: snapshot.mixed.clone(),
        area_identity: snapshot.area_identity,
        area_combat: population,
        area_motion: snapshot.area_motion,
        area_loot: snapshot.area_loot,
        area_shop: snapshot.area_shop,
        storage: snapshot.storage,
        wallet: snapshot.wallet,
        area_objective: snapshot.area_objective,
        nation_mission: snapshot.nation_mission,
        other_nations: snapshot.other_nations,
        windurst_experiment: snapshot.windurst_experiment,
        windurst_charge: snapshot.windurst_charge,
        warp_book: snapshot.warp_book,
        wotg: snapshot.wotg,
        abyssea: snapshot.abyssea,
        soa: snapshot.soa,
        titles: snapshot.titles,
        claimed: snapshot.claimed,
        crafts: snapshot.crafts,
        fishing: snapshot.fishing,
        angling: snapshot.angling,
        meal: snapshot.meal,
        conquest: snapshot.conquest,
        roe: snapshot.roe,
        mog_room: snapshot.mog_room.clone(),
        side: snapshot.side.clone(),
        acp: snapshot.acp,
        post75_abilities: snapshot.post75_abilities,
        job_kit: snapshot.job_kit.clone(),
        item_uses: snapshot.item_uses.clone(),
        dynamis: snapshot.dynamis,
        amk: snapshot.amk,
        asa: snapshot.asa,
        rov: snapshot.rov,
        assault: snapshot.assault,
        nyzul: snapshot.nyzul,
        weapon_points: snapshot.weapon_points,
        magic_skills: snapshot.magic_skills,
        quest_log: snapshot.quest_log,
        trust: snapshot.trust,
        mog_house: snapshot.mog_house,
        fire_witness,
        paladin: snapshot.paladin,
        paladin_rewards: snapshot.paladin_rewards,
        dark_knight: snapshot.dark_knight,
        dark_magic: snapshot.dark_magic,
        dark_knight_rewards: snapshot.dark_knight_rewards,
        ranger: snapshot.ranger,
        ranger_rewards: snapshot.ranger_rewards,
        samurai: snapshot.samurai,
        samurai_rewards: snapshot.samurai_rewards,
        pets: snapshot.pets,
        beastmaster: snapshot.beastmaster,
        beastmaster_rewards: snapshot.beastmaster_rewards,
        dragoon: snapshot.dragoon,
        dragoon_rewards: snapshot.dragoon_rewards,
        summoner: snapshot.summoner,
        summoner_rewards: snapshot.summoner_rewards,
        bard_rewards: snapshot.bard_rewards,
        ninja_shadows: snapshot.ninja_shadows,
        ninja_runtime: snapshot.ninja_runtime,
        blue_book: snapshot.blue_book,
        corsair_roll: snapshot.corsair_roll,
        dancer_state: snapshot.dancer_state,
        key_items: snapshot.key_items,
        zilart: snapshot.zilart,
        battlefields: snapshot.battlefields,
        cop: snapshot.cop,
        cop_battlefields: snapshot.cop_battlefields,
        aht: snapshot.aht,
        aht_battlefields: snapshot.aht_battlefields,
        scholar_state: snapshot.scholar_state,
        summoner_wards: snapshot.summoner_wards,
        puppetmaster: snapshot.puppetmaster,
        puppetmaster_rewards: snapshot.puppetmaster_rewards,
        puppetmaster_effects: snapshot.puppetmaster_effects,
        puppetmaster_triggers: snapshot.puppetmaster_triggers,
        puppetmaster_feedback: snapshot.puppetmaster_feedback,
        puppetmaster_circuits: snapshot.puppetmaster_circuits,
        puppetmaster_damage: snapshot.puppetmaster_damage,
        puppetmaster_toolkit: snapshot.puppetmaster_toolkit,
        puppetmaster_trial: snapshot.puppetmaster_trial,
        puppetmaster_witness: snapshot.puppetmaster_witness,
        puppetmaster_instance: snapshot.puppetmaster_instance,
        puppetmaster_trial_effects: snapshot.puppetmaster_trial_effects,
        puppetmaster_trial_runtime: snapshot.puppetmaster_trial_runtime,
        puppetmaster_stringing: snapshot.puppetmaster_stringing,
        puppetmaster_auxiliary: snapshot.puppetmaster_auxiliary,
        puppetmaster_gear_effects: snapshot.puppetmaster_gear_effects,
        bard_knowledge: snapshot.bard_knowledge,
        bard_runtime: snapshot.bard_runtime,
        bard_effects: snapshot.bard_effects,
        bard_tempo: snapshot.bard_tempo,
        ambient: snapshot.ambient,
        pet_effects: snapshot.pet_effects,
        royal_mission: snapshot.royal_mission,
        stars: snapshot.stars,
        qubia_challenge: snapshot.qubia_challenge,
        horlais_challenge: snapshot.horlais_challenge,
        castle_zvahl_challenge: snapshot.castle_zvahl_challenge,
        steal: snapshot.steal,
        steal_claims: snapshot.steal_claims,
        special: snapshot.special,
        maat: snapshot.maat,
        item_use: snapshot.item_use,
        medicine: snapshot.medicine,
        kazham: snapshot.kazham,
        rank_seven: snapshot.rank_seven,
        marauder: snapshot.marauder,
        secret_weapon: snapshot.secret_weapon,
        afflictions: snapshot.afflictions,
        field_magic: snapshot.field_magic,
        finale: snapshot.finale,
        fountain: snapshot.fountain,
        lightbringer: snapshot.lightbringer,
        quests: snapshot.quests,
        limit_break: snapshot.limit_break,
        battle_group: snapshot.battle_group,
        battle_magic: snapshot.battle_magic,
        party_battle: snapshot.party_battle,
        position: snapshot.position.into(),
        motion: snapshot.motion,
        heading: snapshot.heading,
        walked: snapshot.walked,
        journey: snapshot.journey,
        clock: snapshot.clock,
        inventory: snapshot.inventory,
        progression: snapshot.progression,
        career: snapshot.career,
        magic: snapshot.magic,
        real_magic: snapshot.real_magic,
        tactical: snapshot.tactical,
        thf: snapshot.thf,
        support_abilities: snapshot.support_abilities,
        mnk_toolkit: snapshot.mnk_toolkit,
        skillchains: snapshot.skillchains,
        merit_weapon_skills: snapshot.merit_weapon_skills,
        merit_weapon_skill_book: snapshot.merit_weapon_skill_book,
        merits: snapshot.merits,
        general_merits: snapshot.general_merits,
        group1_merits: snapshot.group1_merits,
        artifacts: snapshot.artifacts,
        weapon_skill_unlocks: snapshot.weapon_skill_unlocks,
        projectile: snapshot.projectile,
        ranged_weapon_skill: snapshot.ranged_weapon_skill,
        party_abilities: snapshot.party_abilities,
        enmity: snapshot.enmity,
        weapon_skills: snapshot.weapon_skills,
        weapon_skill_effects: snapshot.weapon_skill_effects,
        sword_study: snapshot.sword_study,
        staff_study: snapshot.staff_study,
        dagger_study: snapshot.dagger_study,
        hand_study: snapshot.hand_study,
        poison: snapshot.poison,
        loot: snapshot.loot,
        role: snapshot.role,
        health: snapshot.health,
        brace: snapshot.brace,
        rival: snapshot.rival,
        practice: snapshot.practice,
    })
}
fn saved_camera(snapshot: &save::Snapshot) -> save::Camera {
    save::Camera {
        yaw: snapshot.yaw,
        pitch: snapshot.pitch,
        distance: snapshot.distance,
    }
}

/// A character's saved nation wins: a Bastok or Windurst profile always plays
/// its own campaign. A San d'Oria profile (every pre-nation profile decodes as
/// San d'Oria) follows the host's configured campaign (FFXI_CAMPAIGN), which
/// may be no campaign at all for the legacy training worlds.
/// The race's starter clothes (worn), the job's starting items not held
/// already and the home nation's ring (`world_core::starter_outfit`) for a
/// new campaign character.
fn give_starter_outfit(
    fresh: &mut world_core::authority::Checkpoint,
    appearance: identity::Appearance,
    job: world_core::jobs::Job,
    nation: world_core::campaign::Campaign,
) -> Result<(), String> {
    use world_core::starter_outfit;
    let clothes = starter_outfit::clothes(appearance.body());
    let held = fresh.inventory;
    // A control spell's scroll (the Red Mage's Dia) only where the world's
    // control magic is adopted: a bag may hold none before it.
    let control = fresh.real_magic.control_enabled();
    let carried = starter_outfit::job_items(job)
        .iter()
        .copied()
        .filter(|i| held.count(*i) == 0)
        .filter(|i| control || !i.real_scroll().is_some_and(|s| s.spell().control()))
        .chain(starter_outfit::ring(appearance.stat_race(), nation));
    for item in clothes.iter().map(|(_, i)| *i).chain(carried) {
        if !fresh.inventory.add(item, 1) {
            return Err("Starting outfit exceeds inventory capacity.".into());
        }
    }
    let career = fresh.career;
    for (slot, item) in clothes {
        if !fresh.inventory.equip_slot(slot, Some(item), career) {
            return Err(format!("Starting outfit cannot be worn: {item:?}."));
        }
    }
    Ok(())
}
pub(crate) fn campaign_for_profile(
    configured: Option<world_core::campaign::Campaign>,
    profile: &identity::Profile,
) -> Option<world_core::campaign::Campaign> {
    match profile.nation {
        world_core::campaign::Campaign::SanDoria => {
            configured.map(|_| world_core::campaign::Campaign::SanDoria)
        }
        nation => Some(nation),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec2;
    use std::{
        path::PathBuf,
        sync::atomic::{AtomicU64, Ordering},
    };
    use world_core::{
        authority::{Command, Request},
        collision::CollisionWorld,
    };
    static ID: AtomicU64 = AtomicU64::new(0);
    fn root() -> PathBuf {
        let p = std::env::temp_dir().join(format!(
            "ffxi-host-{}-{}",
            std::process::id(),
            ID.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir(&p).unwrap();
        p
    }

    #[test]
    fn complete_magic_warp_commits_once_preserves_payment_and_rejects_wrong_destination() {
        use world_core::{
            area::{Binding, Definition},
            campaign::Campaign,
            jobs::Job,
            spellbook::Spell,
        };
        let scene = home_point::SOUTHERN_SAN_DORIA;
        let make = |scene, ordinal| {
            Authority::new_area(
                CollisionWorld::new([
                    [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
                    [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
                ]),
                Vec2::ZERO,
                scene,
                std::sync::Arc::new(
                    Definition::new_with_spawn(
                        Binding {
                            scene,
                            area_ordinal: ordinal,
                            entity_slot: 6720 + u32::from(ordinal),
                            entity_source: 91,
                            area_source: 92,
                        },
                        vec![],
                        glam::Vec3::ZERO,
                    )
                    .unwrap(),
                ),
            )
            .unwrap()
            .with_control_content(true)
            .unwrap()
            .with_additional_content(true)
            .unwrap()
        };
        for (source_scene, source_area) in [(scene, 230), (42, 100)] {
            let root = root();
            let store = save::SaveStore::new(&root, source_scene);
            let destination_store = save::SaveStore::new(&root, scene);
            let mut entry = identity::CharacterEntry::load(&root);
            entry
                .enter_with_starting_job(
                    "SpellTraveler".into(),
                    identity::Appearance::Default,
                    Some(Job::BlackMage),
                )
                .unwrap();
            let mut host = Host::new(make(source_scene, source_area), entry.gate(), store.clone());
            host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
                .unwrap();
            let mut cp = host.authority.checkpoint();
            {
                let portable_data = cp.data_mut();
                portable_data.career.award(
                    world_core::campaign::progression()
                        .unwrap()
                        .threshold(20)
                        .unwrap(),
                    world_core::job_content::rules_for(portable_data.career).unwrap(),
                )
            }
            .unwrap();
            cp.magic.mana = world_core::resources::caps(cp.career).mp;
            cp.health.hp = world_core::resources::caps(cp.career).hp;
            {
                let portable_data = cp.data_mut();
                portable_data.real_magic.adopt_support(portable_data.career)
            }
            .unwrap();
            {
                let portable_data = cp.data_mut();
                portable_data
                    .real_magic
                    .adopt_control(portable_data.career, true)
            }
            .unwrap();
            {
                let portable_data = cp.data_mut();
                portable_data
                    .real_magic
                    .adopt_additional(portable_data.career, true)
            }
            .unwrap();
            cp.party_battle.adopt_tiered_magic().unwrap();
            cp.party_battle.adopt_additional().unwrap();
            let scroll = Spell::Warp.definition().scroll;
            cp.inventory.add(scroll.item(), 1);
            {
                let portable_data = cp.data_mut();
                portable_data.real_magic.learn_scroll(
                    &mut portable_data.career,
                    &mut portable_data.inventory,
                    scroll,
                    portable_data.journey,
                )
            }
            .unwrap();
            host.restore(cp.clone()).unwrap();
            host.save(&store, camera()).unwrap();
            let mp = host.state().magic.mana;
            assert!(command(&mut host, Command::CastReal(Spell::Warp)));
            assert_eq!(host.state().magic.mana, mp - Spell::Warp.definition().mp);
            for _ in 0..Spell::Warp.definition().casting_ticks {
                host.advance(1. / 60.).unwrap();
            }
            assert_eq!(host.pending_service(), Some(scene));
            host.save(&store, camera()).unwrap();
            let pending = host.authority.checkpoint();
            let path = host.character.as_ref().unwrap().path().to_owned();
            let bytes = std::fs::read(&path).unwrap();
            assert!(host
                .service_travel(make(99, 100), save::SaveStore::new(&root, 99), camera())
                .is_err());
            assert_eq!(host.authority.checkpoint(), pending.clone());
            assert_eq!(std::fs::read(&path).unwrap(), bytes);
            // Reload the pending request from the real on-disk character journal.
            drop(host);
            drop(entry);
            let mut entry = identity::CharacterEntry::load(&root);
            entry.select(0).unwrap();
            let mut host = Host::new(make(source_scene, source_area), entry.gate(), store.clone());
            host.continue_character(&mut entry).unwrap();
            host.advance(0.).unwrap();
            assert_eq!(host.pending_service(), Some(scene));
            host.service_travel(make(scene, 230), destination_store.clone(), camera())
                .unwrap();
            assert_eq!(host.state().magic.mana, pending.magic.mana);
            assert_eq!(host.state().inventory, pending.inventory);
            assert_eq!(host.state().real_magic.spell_travel(), None);
            assert_eq!(host.pending_service(), None);
            assert!(host
                .service_travel(make(scene, 230), destination_store, camera())
                .is_err());
            drop(host);
            drop(entry);
            std::fs::remove_dir_all(root).unwrap();
        }
    }
    fn authority() -> Authority {
        Authority::new(
            CollisionWorld::new([
                [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
                [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
            ]),
            Vec2::ZERO,
        )
        .unwrap()
    }
    fn authority_at(x: f32) -> Authority {
        Authority::new(
            CollisionWorld::new([
                [[x - 30., 0., -30.], [x + 30., 0., 30.], [x + 30., 0., -30.]],
                [[x - 30., 0., -30.], [x - 30., 0., 30.], [x + 30., 0., 30.]],
            ]),
            Vec2::new(x, 0.),
        )
        .unwrap()
    }
    fn command(host: &mut Host, command: world_core::authority::Command) -> bool {
        let packet = world_core::authority::Request {
            sequence: host.next_sequence(),
            command,
        }
        .encode()
        .unwrap();
        host.receive(&packet).unwrap()
    }
    fn road_authority(x: f32, y: f32, z: f32) -> Authority {
        Authority::new(
            CollisionWorld::new([
                [
                    [x - 50., y, z - 50.],
                    [x + 50., y, z + 50.],
                    [x + 50., y, z - 50.],
                ],
                [
                    [x - 50., y, z - 50.],
                    [x - 50., y, z + 50.],
                    [x + 50., y, z + 50.],
                ],
            ]),
            Vec2::new(x, z),
        )
        .unwrap()
    }
    fn falling_authority() -> Authority {
        Authority::new(
            CollisionWorld::new([
                [[-30., 0., -30.], [-30., 0., 30.], [0., 0., -30.]],
                [[0., 0., -30.], [-30., 0., 30.], [0., 0., 30.]],
                [[0., -4., -30.], [0., -4., 30.], [30., -4., -30.]],
                [[30., -4., -30.], [0., -4., 30.], [30., -4., 30.]],
            ]),
            Vec2::new(-12., 0.),
        )
        .unwrap()
    }
    #[test]
    fn live_fall_pause_save_fresh_continue_land_and_invalid_restore_are_atomic() {
        use glam::Vec3;
        use world_core::{falling::Motion, inventory::Item};
        let root = root();
        let source = save::SaveStore::new(&root, 80);
        let mut entry = identity::CharacterEntry::load(&root);
        let mut host = Host::new(falling_authority(), entry.gate(), source.clone());
        entry
            .enter_with_starting_job(
                "Faller".into(),
                identity::Appearance::Default,
                Some(world_core::jobs::Job::Warrior),
            )
            .unwrap();
        host.begin_shared_character(&entry).unwrap();
        let mut seed = host.checkpoint();
        seed.position = Vec3::new(-0.4, 0., 12.);
        seed.rival = None;
        seed.health.hp = 70;
        seed.inventory.remove(Item::TrainingSalve, 1);
        host.restore(seed.clone()).unwrap();
        command(
            &mut host,
            Command::Input {
                movement: Vec2::X,
                yaw: 0.,
            },
        );
        for _ in 0..8 {
            host.advance(1. / 60.).unwrap();
        }
        assert!(host.state().player.motion.airborne());
        let live_airborne = host.checkpoint();
        for action in [
            Command::Rest,
            Command::UseSalve,
            Command::Interact,
            Command::Emote(world_core::emote::Kind::Wave),
            Command::SelectJob(world_core::jobs::Job::WhiteMage),
        ] {
            assert!(!command(&mut host, action));
            assert_eq!(
                host.checkpoint(),
                live_airborne.clone(),
                "unpaused airborne action changed state"
            );
        }
        assert!(command(&mut host, Command::TogglePause));
        let suspended = host.checkpoint();
        for _ in 0..8 {
            host.advance(0.1).unwrap();
        }
        assert_eq!(host.checkpoint(), suspended.clone());
        for action in [
            Command::Rest,
            Command::UseSalve,
            Command::Emote(world_core::emote::Kind::Wave),
        ] {
            assert!(!command(&mut host, action));
            assert_eq!(host.checkpoint(), suspended.clone());
        }
        host.save(&source, camera()).unwrap();
        let path = host.character_save_path().unwrap().to_owned();
        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(&bytes[8..12], &12u32.to_le_bytes());
        assert_eq!(&bytes[56..60], &25u32.to_le_bytes());
        assert!(host
            .travel(authority(), save::SaveStore::new(&root, 81), camera())
            .is_err());
        assert_eq!(host.checkpoint(), suspended.clone());
        assert_eq!(std::fs::read(&path).unwrap(), bytes);

        let mut reentry = identity::CharacterEntry::load(&root);
        let mut fresh = Host::new(falling_authority(), reentry.gate(), source.clone());
        fresh.continue_character(&mut reentry).unwrap();
        assert_eq!(fresh.checkpoint(), suspended.clone());
        let before = fresh.checkpoint();
        for change in 0..3 {
            let mut bad = before.clone();
            match change {
                0 => bad.motion = Motion::Grounded,
                // Above its takeoff.
                1 => bad.position = Vec3::new(1., 1., 12.),
                _ => {
                    bad.motion = Motion::Falling {
                        origin: Vec3::new(1., 50., 12.),
                        velocity: -1.,
                        ticks: 1,
                    }
                }
            }
            assert!(fresh.restore(bad.clone()).is_err());
            assert_eq!(fresh.checkpoint(), before.clone());
        }
        // A fall saved wedged below the floor beside it (a steep hole) is
        // not refused: the character is back where the fall began.
        let Motion::Falling { origin, .. } = before.motion else {
            panic!("the saved journey is mid-fall");
        };
        let mut wedged = before.clone();
        wedged.position = Vec3::new(1., -4.1, 12.);
        fresh.restore(wedged).unwrap();
        assert_eq!(fresh.state().player.position, origin);
        assert_eq!(fresh.state().player.motion, Motion::Recovering);
        assert_eq!(fresh.state().health, seed.health);
        fresh.restore(before.clone()).unwrap();
        for _ in 0..120 {
            fresh.advance(1. / 60.).unwrap();
        }
        assert_eq!(fresh.state().player.motion, Motion::Grounded);
        assert_eq!(fresh.state().player.position.y, -4.);
        assert_eq!(fresh.state().health, seed.health);
        assert_eq!(fresh.state().inventory, seed.inventory);
        fresh.save(&source, camera()).unwrap();
        let landed = fresh.checkpoint();
        let mut last_entry = identity::CharacterEntry::load(&root);
        let mut again = Host::new(falling_authority(), last_entry.gate(), source.clone());
        again.continue_character(&mut last_entry).unwrap();
        assert_eq!(again.checkpoint(), landed.clone());
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn recovered_host_waits_for_explicit_neutral_after_expiry_pause_and_continue() {
        use glam::Vec3;
        use world_core::falling::Motion;
        let make = || {
            Authority::new(
                CollisionWorld::new([
                    [[-30., 0., -30.], [-30., 0., 30.], [0., 0., -30.]],
                    [[0., 0., -30.], [-30., 0., 30.], [0., 0., 30.]],
                ]),
                Vec2::new(-12., 0.),
            )
            .unwrap()
        };
        let root = root();
        let store = save::SaveStore::new(&root, 80);
        let mut entry = identity::CharacterEntry::load(&root);
        let mut host = Host::new(make(), entry.gate(), store.clone());
        entry.enter("VoidWalker".into()).unwrap();
        host.begin_shared_character(&entry).unwrap();
        let mut seed = host.checkpoint();
        // The player's body does not walk off an edge with nothing below
        // it, so the fall over the void starts from a saved takeoff.
        seed.position = Vec3::new(0.2, -0.1, 12.);
        seed.motion = Motion::Falling {
            origin: Vec3::new(-0.2, 0., 12.),
            velocity: -1.,
            ticks: 1,
        };
        seed.rival = None;
        seed.health.hp = 70;
        host.restore(seed.clone()).unwrap();
        let held = Command::Input {
            movement: Vec2::X,
            yaw: 0.,
        };
        assert!(command(&mut host, held));
        for _ in 0..600 {
            host.advance(1. / 60.).unwrap();
            if host.state().player.motion == Motion::Recovering {
                break;
            }
        }
        assert_eq!(host.state().player.motion, Motion::Recovering);
        let recovered = host.checkpoint();
        host.expire_movement();
        for _ in 0..60 {
            host.advance(1. / 60.).unwrap();
        }
        assert_eq!(
            host.state().player.motion,
            Motion::Recovering,
            "host silence falsely acknowledged neutral input"
        );
        assert_eq!(host.state().player.position, recovered.position);
        assert!(command(&mut host, held));
        for _ in 0..8 {
            host.advance(1. / 60.).unwrap();
        }
        assert_eq!(host.state().player.motion, Motion::Recovering);
        assert_eq!(host.state().player.position, recovered.position);
        assert!(command(&mut host, Command::TogglePause));
        assert!(command(
            &mut host,
            Command::Input {
                movement: Vec2::ZERO,
                yaw: 0.
            }
        ));
        assert_eq!(
            host.state().player.motion,
            Motion::Recovering,
            "paused input released recovery"
        );
        host.save(&store, camera()).unwrap();
        let saved = host.checkpoint();
        drop(host);
        drop(entry);
        let mut entry = identity::CharacterEntry::load(&root);
        let mut host = Host::new(make(), entry.gate(), store.clone());
        host.continue_character(&mut entry).unwrap();
        assert_eq!(host.checkpoint(), saved.clone());
        for _ in 0..8 {
            host.advance(1. / 60.).unwrap();
        }
        assert_eq!(host.state().player.motion, Motion::Recovering);
        assert_eq!(host.state().player.position, recovered.position);
        assert!(command(&mut host, held));
        host.advance(1. / 60.).unwrap();
        assert_eq!(host.state().player.motion, Motion::Recovering);
        assert!(command(
            &mut host,
            Command::Input {
                movement: Vec2::ZERO,
                yaw: 0.
            }
        ));
        host.advance(1. / 60.).unwrap();
        assert_eq!(host.state().player.motion, Motion::Grounded);
        assert!(command(
            &mut host,
            Command::Input {
                movement: -Vec2::X,
                yaw: 0.
            }
        ));
        host.advance(1. / 60.).unwrap();
        assert!(host.state().player.position.x < recovered.position.x);
        assert_eq!(host.state().health, seed.health);
        assert_eq!(host.state().inventory, seed.inventory);
        drop(host);
        drop(entry);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn live_boundary_permit_freezes_and_commits_safe_arrival_not_the_last_visit() {
        use connections::{Exit, PASHHOW, ROLANBERRY};
        let root = root();
        let source = save::SaveStore::new(&root, ROLANBERRY);
        let target = save::SaveStore::new(&root, PASHHOW);
        let mut entry = identity::CharacterEntry::load(&root);
        let mut host = Host::new(
            road_authority(-90., 1.2, -880.),
            entry.gate(),
            source.clone(),
        );
        entry
            .enter_with_starting_job(
                "Walker".into(),
                identity::Appearance::Default,
                Some(world_core::jobs::Job::Warrior),
            )
            .unwrap();
        host.begin_shared_character(&entry).unwrap();
        let mut earned = host.authority.checkpoint();
        earned.position = glam::Vec3::new(-90., 1.2, -911.9);
        {
            let portable_data = earned.data_mut();
            portable_data.career.award(
                100,
                world_core::job_content::rules_for(portable_data.career).unwrap(),
            )
        }
        .unwrap();
        assert!(earned
            .inventory
            .remove(world_core::inventory::Item::TrainingSalve, 1));
        earned.health.hp = 70;
        host.restore(earned.clone()).unwrap();
        host.save(&source, camera()).unwrap();
        let path = host.character_save_path().unwrap().to_owned();
        let original = std::fs::read(&path).unwrap();
        let before = host.authority.checkpoint();
        assert!(host
            .cross_world(
                Exit::RolanberryToPashhow,
                road_authority(548., -20.25, 660.),
                target.clone(),
                camera()
            )
            .is_err());
        assert_eq!(host.authority.checkpoint(), before.clone());
        assert!(command(&mut host, Command::TogglePause));
        command(
            &mut host,
            Command::Input {
                movement: Vec2::Y,
                yaw: 0.,
            },
        );
        host.advance(1.).unwrap();
        assert_eq!(host.pending_exit(), None);
        assert!(command(&mut host, Command::TogglePause));
        command(
            &mut host,
            Command::Input {
                movement: Vec2::Y,
                yaw: 0.,
            },
        );
        for _ in 0..3 {
            host.advance(1. / 60.).unwrap();
        }
        assert_eq!(host.pending_exit(), Some(Exit::RolanberryToPashhow));
        let pending = host.authority.checkpoint();
        assert!(!command(&mut host, Command::Respawn));
        host.advance(1.).unwrap();
        assert_eq!(
            host.authority.checkpoint(),
            pending.clone(),
            "loading freezes simulation"
        );
        host.cancel_exit();
        host.advance(1.).unwrap();
        assert_eq!(
            host.state().player.position,
            pending.position,
            "cancel clears held movement"
        );
        assert_eq!(host.state().inventory, pending.inventory);
        assert_eq!(host.state().health, pending.health);
        assert!(
            host.state().clock.ticks() > pending.clock.ticks(),
            "cancel resumes world simulation"
        );
        assert_eq!(host.pending_exit(), None);
        command(
            &mut host,
            Command::Input {
                movement: -Vec2::Y,
                yaw: 0.,
            },
        );
        for _ in 0..6 {
            host.advance(1. / 60.).unwrap();
        }
        assert_eq!(
            host.pending_exit(),
            None,
            "inward walking cannot grant a permit"
        );
        command(
            &mut host,
            Command::Input {
                movement: Vec2::Y,
                yaw: 0.,
            },
        );
        for _ in 0..6 {
            host.advance(1. / 60.).unwrap();
        }
        assert_eq!(host.pending_exit(), Some(Exit::RolanberryToPashhow));
        let pending = host.authority.checkpoint();
        assert!(host
            .cross_world(
                Exit::PashhowToRolanberry,
                authority(),
                source.clone(),
                camera()
            )
            .is_err());
        assert!(
            host.cross_world(
                Exit::RolanberryToPashhow,
                authority(),
                target.clone(),
                camera()
            )
            .is_err(),
            "arrival has no ground"
        );
        assert_eq!(host.authority.checkpoint(), pending.clone());
        assert_eq!(std::fs::read(&path).unwrap(), original);
        let arrival_camera = host
            .cross_world(
                Exit::RolanberryToPashhow,
                road_authority(548., -20.25, 660.),
                target.clone(),
                camera(),
            )
            .unwrap();
        assert_eq!(host.pending_exit(), None);
        assert_eq!(
            host.state().player.position,
            glam::Vec3::new(548., -20.25, 688.)
        );
        assert_eq!(host.state().player.heading, std::f32::consts::PI);
        assert_eq!(arrival_camera.yaw, 0.);
        assert_eq!(host.state().career, pending.career);
        assert_eq!(host.state().inventory, pending.inventory);
        assert_eq!(host.state().health, pending.health);
        assert_eq!(host.state().loot, pending.loot);
        host.advance(1.).unwrap();
        assert_eq!(
            host.pending_exit(),
            None,
            "arrival does not bounce or resume old input"
        );
        let mut move_to_exit = host.authority.checkpoint();
        move_to_exit.position = glam::Vec3::new(548., -20.25, 696.9);
        host.restore(move_to_exit.clone()).unwrap();
        command(
            &mut host,
            Command::Input {
                movement: Vec2::Y,
                yaw: std::f32::consts::PI,
            },
        );
        for _ in 0..3 {
            host.advance(1. / 60.).unwrap();
        }
        assert_eq!(host.pending_exit(), Some(Exit::PashhowToRolanberry));
        host.cross_world(
            Exit::PashhowToRolanberry,
            road_authority(-90., 1.2, -880.),
            source.clone(),
            camera(),
        )
        .unwrap();
        assert_eq!(
            host.state().player.position,
            glam::Vec3::new(-90., 1.2, -908.),
            "return uses linked entrance, not old departure"
        );
        let returned = host.authority.checkpoint();
        let committed = std::fs::read(&path).unwrap();
        drop(host);
        drop(entry);
        let mut entry = identity::CharacterEntry::load(&root);
        let mut fresh = Host::new(
            road_authority(-90., 1.2, -880.),
            entry.gate(),
            source.clone(),
        );
        fresh.continue_character(&mut entry).unwrap();
        assert_eq!(fresh.authority.checkpoint(), returned.clone());
        assert_eq!(fresh.pending_exit(), None);
        assert_eq!(std::fs::read(&path).unwrap(), committed);
        assert!(fresh
            .cross_world(
                Exit::RolanberryToPashhow,
                road_authority(548., -20.25, 660.),
                target,
                camera()
            )
            .is_err());
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn missing_crest_blocks_crossing_without_a_load_and_preserves_progress() {
        use world_core::{
            area::{Binding, Definition},
            nation_mission::{magicite, DAVOI_SCENE},
        };
        let root = root();
        let area = std::sync::Arc::new(
            Definition::new_with_spawn(
                Binding {
                    scene: DAVOI_SCENE,
                    area_ordinal: 149,
                    entity_slot: 6869,
                    entity_source: 91,
                    area_source: 92,
                },
                vec![],
                glam::Vec3::ZERO,
            )
            .unwrap(),
        );
        let initial = Authority::new_area(
            CollisionWorld::new([
                [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
                [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
            ]),
            Vec2::ZERO,
            DAVOI_SCENE,
            area,
        )
        .unwrap();
        let source = format!(
            "FFXI_CONNECTIONS_V2\n{DAVOI_SCENE:016x}\t{:016x}\tX\t1\t1\t-2\t2\t-1\t1\t20\t0\t10\t0\t0\n",
            magicite::MONASTIC
        );
        let graph = std::sync::Arc::new(connections::Graph::parse(source.as_bytes()).unwrap());
        let mut entry = identity::CharacterEntry::load(&root);
        let mut host = Host::with_connections(
            initial,
            entry.gate(),
            save::SaveStore::new(&root, DAVOI_SCENE),
            graph,
        );
        entry.enter("GateWalker".into()).unwrap();
        host.begin_shared_character(&entry).unwrap();
        let before = host.checkpoint();
        for _ in 0..60 {
            command(
                &mut host,
                Command::Input {
                    movement: Vec2::X,
                    yaw: 0.,
                },
            );
            host.advance(1. / 60.).unwrap();
        }
        let after = host.checkpoint();
        assert!(after.position.x < 1.);
        assert_eq!(host.pending_exit(), None);
        assert_eq!(after.career, before.career);
        assert_eq!(after.inventory, before.inventory);
        assert_eq!(after.nation_mission, before.nation_mission);
        assert_eq!(after.health, before.health);
        assert!(host
            .state()
            .battle
            .entries()
            .iter()
            .any(|e| matches!(e.kind, world_core::battle::Kind::PassageBlocked(_))));
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn same_area_portal_crossing_preserves_character_and_enemy_state_without_world_permit() {
        use world_core::area::{Binding, Definition};
        let root = root();
        let area = std::sync::Arc::new(
            Definition::new_with_spawn(
                Binding {
                    scene: 42,
                    area_ordinal: 100,
                    entity_slot: 6820,
                    entity_source: 91,
                    area_source: 92,
                },
                vec![],
                glam::Vec3::ZERO,
            )
            .unwrap(),
        );
        let initial = Authority::new_area(
            CollisionWorld::new([
                [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
                [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
            ]),
            Vec2::ZERO,
            42,
            area,
        )
        .unwrap();
        let graph=std::sync::Arc::new(connections::Graph::parse(b"FFXI_CONNECTIONS_V2\n000000000000002a\t000000000000002a\tX\t1\t1\t-2\t2\t-1\t1\t20\t0\t10\t0\t0\tlocal\n").unwrap());
        let mut entry = identity::CharacterEntry::load(&root);
        let mut host = Host::with_connections(
            initial,
            entry.gate(),
            save::SaveStore::new(&root, 42),
            graph,
        );
        entry.enter("PortalWalker".into()).unwrap();
        host.begin_shared_character(&entry).unwrap();
        let before = host.checkpoint();
        for _ in 0..60 {
            command(
                &mut host,
                Command::Input {
                    movement: Vec2::X,
                    yaw: 0.,
                },
            );
            host.advance(1. / 60.).unwrap();
            if host.state().player.position.x > 10. {
                break;
            }
        }
        let after = host.checkpoint();
        assert_eq!(after.position, glam::Vec3::new(20., 0., 10.));
        assert_eq!(host.pending_exit(), None);
        assert_eq!(after.inventory, before.inventory);
        assert_eq!(after.career, before.career);
        assert_eq!(after.health, before.health);
        assert_eq!(after.area_combat, before.area_combat);
        assert_eq!(after.nation_mission, before.nation_mission);
        host.save(&save::SaveStore::new(&root, 42), camera())
            .unwrap();
        let file = host.character_save_path().unwrap().to_owned();
        assert!(file.is_file());
        command(
            &mut host,
            Command::Input {
                movement: Vec2::ZERO,
                yaw: 0.,
            },
        );
        host.advance(1. / 60.).unwrap();
        assert_eq!(host.pending_exit(), None);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn configured_three_area_roads_keep_permits_and_graph_across_arrivals() {
        let root = root();
        let initial = authority();
        let p = initial.state().player.position;
        let text = format!(
            "FFXI_CONNECTIONS_V1\n000000000000002a\t000000000000002b\tX\t{}\t1\t{}\t{}\t-1\t1\t20\t0\t20\t0\t0\n000000000000002b\t000000000000002c\tZ\t21\t1\t18\t22\t-1\t1\t-20\t0\t-20\t0\t0\n",
            p.x + 1.,
            p.z - 3.,
            p.z + 3.
        );
        let graph = std::sync::Arc::new(connections::Graph::parse(text.as_bytes()).unwrap());
        let first = graph.edges()[0];
        let second = graph.edges()[1];
        let mut entry = identity::CharacterEntry::load(&root);
        let mut host = Host::with_connections(
            initial,
            entry.gate(),
            save::SaveStore::new(&root, 42),
            graph,
        );
        entry.enter("RoadWalker".into()).unwrap();
        host.begin_shared_character(&entry).unwrap();
        host.save(&save::SaveStore::new(&root, 42), camera())
            .unwrap();
        for _ in 0..60 {
            command(
                &mut host,
                Command::Input {
                    movement: Vec2::X,
                    yaw: 0.,
                },
            );
            host.advance(1. / 60.).unwrap();
            if host.pending_exit().is_some() {
                break;
            }
        }
        assert_eq!(host.pending_exit(), Some(first));
        let before = host.checkpoint();
        let file = host.character_save_path().unwrap().to_owned();
        let disk = std::fs::read(&file).unwrap();
        let forged =
            connections::Graph::parse(text.replace("\t20\t0\t20\t", "\t21\t0\t20\t").as_bytes())
                .unwrap()
                .edges()[0];
        assert!(host
            .cross_world(
                forged,
                authority(),
                save::SaveStore::new(&root, 43),
                camera()
            )
            .is_err());
        assert!(host
            .cross_world(
                first,
                authority_at(1000.),
                save::SaveStore::new(&root, 43),
                camera()
            )
            .is_err());
        assert_eq!(host.checkpoint(), before.clone());
        assert_eq!(std::fs::read(&file).unwrap(), disk);
        assert_eq!(host.pending_exit(), Some(first));
        host.cross_world(
            first,
            authority(),
            save::SaveStore::new(&root, 43),
            camera(),
        )
        .unwrap();
        assert_eq!(host.state().player.position, glam::Vec3::new(20., 0., 20.));
        for _ in 0..60 {
            command(
                &mut host,
                Command::Input {
                    movement: -Vec2::Y,
                    yaw: 0.,
                },
            );
            host.advance(1. / 60.).unwrap();
            if host.pending_exit().is_some() {
                break;
            }
        }
        assert_eq!(
            host.pending_exit(),
            Some(second),
            "The source host retains its configured graph after authority replacement."
        );
        host.cross_world(
            second,
            authority(),
            save::SaveStore::new(&root, 44),
            camera(),
        )
        .unwrap();
        assert_eq!(
            host.state().player.position,
            glam::Vec3::new(-20., 0., -20.)
        );
        assert_eq!(host.storage.as_ref().unwrap().zone, 44);
        let journal = journal::Store::new(&root, entry.view().profile.as_ref().unwrap())
            .unwrap()
            .load()
            .unwrap()
            .unwrap();
        assert_eq!(journal.active().zone, 44);
        drop(host);
        drop(entry);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn paid_fire_witness_shared_journal_survives_disk_continue() {
        use std::sync::Arc;
        use world_core::{
            area::{Actor, Binding, Definition, Role},
            campaign::Campaign,
            jobs::{Career, Job},
            spellbook::{Scroll, Spell},
        };
        fn field() -> Authority {
            let area = Arc::new(
                Definition::new(
                    Binding {
                        scene: 42,
                        area_ordinal: 100,
                        entity_slot: 6820,
                        entity_source: 91,
                        area_source: 92,
                    },
                    vec![Actor {
                        id: 0x01064006,
                        source_row: 6,
                        name: "Target".into(),
                        home: glam::Vec3::new(4., 0., 0.),
                        radius: 0.3,
                        height: 1.8,
                        role: Role::Hostile,
                    }],
                )
                .unwrap(),
            );
            Authority::new_area(
                CollisionWorld::new([
                    [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
                    [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
                ]),
                Vec2::ZERO,
                42,
                area,
            )
            .unwrap()
        }
        for interrupt in [false, true] {
            let root = root();
            let store = save::SaveStore::new(&root, 42);
            let mut entry = identity::CharacterEntry::load(&root);
            let mut host = Host::new(field(), entry.gate(), store.clone());
            entry
                .enter_with_starting_job(
                    "Explorer".into(),
                    identity::Appearance::Default,
                    Some(Job::BlackMage),
                )
                .unwrap();
            host.begin_shared_character(&entry).unwrap();
            let mut setup = host.authority.checkpoint();
            setup.career = Career::start_campaign(Job::BlackMage, Campaign::SanDoria).unwrap();
            let xp = world_core::campaign::progression()
                .unwrap()
                .threshold(13)
                .unwrap();
            {
                let data = setup.data_mut();
                data.career
                    .award(xp, world_core::job_content::rules_for(data.career).unwrap())
                    .unwrap();
                data.real_magic.adopt(data.career).unwrap();
                assert!(data.inventory.add(Scroll::Fire.item(), 1));
                assert!(data
                    .real_magic
                    .learn_scroll(
                        &mut data.career,
                        &mut data.inventory,
                        Scroll::Fire,
                        data.journey
                    )
                    .unwrap());
            }
            let caps = world_core::authority::checkpoint_resource_caps(&setup);
            setup.magic.mana = caps.mp;
            setup.health.hp = caps.hp;
            setup.position = glam::Vec3::new(4., 0., 9.);
            host.restore(setup).unwrap();
            assert!(command(&mut host, Command::SelectTarget(Some(0x01064006))));
            let before = host.state().magic.mana;
            assert!(command(&mut host, Command::CastReal(Spell::Fire)));
            let paid = host.state().fire_witness.receipt().unwrap();
            assert_eq!(paid.mp_paid, before - host.state().magic.mana);
            host.save(&store, camera()).unwrap();
            let saved = host.checkpoint();
            drop(host);
            drop(entry);
            let mut entry = identity::CharacterEntry::load(&root);
            let mut cold = Host::new(field(), entry.gate(), store.clone());
            cold.continue_character(&mut entry).unwrap();
            assert_eq!(cold.checkpoint(), saved);
            assert_eq!(cold.state().fire_witness.receipt(), Some(paid));
            if interrupt {
                let mana = cold.state().magic.mana;
                assert!(command(
                    &mut cold,
                    Command::Input {
                        movement: Vec2::X,
                        yaw: 0.
                    }
                ));
                assert!(command(
                    &mut cold,
                    Command::Input {
                        movement: Vec2::ZERO,
                        yaw: 0.
                    }
                ));
                let stopped = cold.state().fire_witness.receipt().unwrap();
                assert_eq!(stopped.action, paid.action);
                assert_eq!(stopped.mp_paid, paid.mp_paid);
                // The interrupted cast returned what it had paid.
                assert_eq!(cold.state().magic.mana, mana + paid.mp_paid);
                assert!(matches!(
                    stopped.phase,
                    world_core::fire_witness::Phase::Interrupted { .. }
                ));
                let frozen = cold
                    .prepare_presentation_snapshot(&store, camera())
                    .unwrap();
                // Opaque component payload proves capsule/journal binding only;
                // graphical/audio restoration has its own owned acceptance route.
                cold.commit_presentation_snapshot(&store, frozen, Some(vec![7, 1, 9]))
                    .unwrap();
                let interrupted = cold.checkpoint();
                drop(cold);
                drop(entry);
                let mut entry = identity::CharacterEntry::load(&root);
                let mut resumed = Host::new(field(), entry.gate(), store.clone());
                resumed.continue_character(&mut entry).unwrap();
                assert_eq!(resumed.checkpoint(), interrupted);
                assert_eq!(resumed.state().fire_witness.receipt(), Some(stopped));
                assert_eq!(
                    resumed.restored_presentation().unwrap().payload(),
                    [7, 1, 9]
                );
                for _ in 0..300 {
                    resumed.advance(1. / 60.).unwrap();
                }
                assert!(resumed.state().real_magic.cast().is_none());
                assert_eq!(resumed.state().fire_witness.receipt(), Some(stopped));
                drop(resumed);
                drop(entry);
                std::fs::remove_dir_all(root).unwrap();
                continue;
            }
            for _ in 0..600 {
                cold.advance(1. / 60.).unwrap();
                if cold.state().fire_witness.receipt().is_some_and(|r| {
                    matches!(r.phase, world_core::fire_witness::Phase::Result { .. })
                }) {
                    break;
                }
            }
            let result = cold.state().fire_witness.receipt().unwrap();
            assert_eq!(result.action, paid.action);
            assert!(matches!(
                result.phase,
                world_core::fire_witness::Phase::Result { .. }
            ));
            let after_hit = cold.state().practice.map(|round| round.enemy_hp);
            cold.advance(1. / 60.).unwrap();
            assert_eq!(cold.state().practice.map(|round| round.enemy_hp), after_hit);
            assert_eq!(cold.state().fire_witness.receipt(), Some(result));
            cold.save(&store, camera()).unwrap();
            assert_eq!(
                cold.saved_record(&store).unwrap().fire_witness.receipt(),
                Some(result)
            );
            drop(cold);
            drop(entry);
            std::fs::remove_dir_all(root).unwrap();
        }
    }
    #[test]
    fn real_free_stone_midcast_disk_continue_keeps_target_cost_and_hit_record() {
        use world_core::{
            jobs::Job,
            real_magic::Event,
            spellbook::{Scroll, Spell},
        };
        let root = root();
        let store = save::SaveStore::new(&root, 42);
        let mut entry = identity::CharacterEntry::load(&root);
        let mut host = Host::new(authority(), entry.gate(), store.clone());
        entry
            .enter_with_starting_job(
                "Explorer".into(),
                identity::Appearance::Default,
                Some(Job::BlackMage),
            )
            .unwrap();
        host.begin_shared_character(&entry).unwrap();
        let guide = host.state().npcs[0].position;
        let mut near = host.authority.checkpoint();
        near.position = guide + glam::Vec3::Z * 1.2;
        host.restore(near.clone()).unwrap();
        assert!(!command(&mut host, Command::AdoptRealSpells));
        assert!(command(&mut host, Command::LearnRealScroll(Scroll::Stone)));
        let scout = host.state().npcs[1].position;
        let mut spent = host.authority.checkpoint();
        spent.position = scout + glam::Vec3::Z * 1.2;
        spent.magic.mana = 0;
        host.restore(spent.clone()).unwrap();
        assert!(command(&mut host, Command::Practice));
        assert!(command(&mut host, Command::Manafont));
        assert!(command(&mut host, Command::CastReal(Spell::Stone)));
        for _ in 0..15 {
            host.advance(1. / 60.).unwrap();
        }
        host.save(&store, camera()).unwrap();
        let saved = snapshot(host.state(), store.zone, camera());
        assert!(saved.real_magic.cast().unwrap().free);
        assert_eq!(saved.magic.mana, 0);
        drop(host);
        drop(entry);
        let mut entry = identity::CharacterEntry::load(&root);
        let mut fresh = Host::new(authority(), entry.gate(), store.clone());
        fresh.continue_character(&mut entry).unwrap();
        assert_eq!(snapshot(fresh.state(), store.zone, camera()), saved.clone());
        for _ in 15..30 {
            fresh.advance(1. / 60.).unwrap();
        }
        assert_eq!(fresh.state().practice.unwrap().enemy_hp, 45);
        assert_eq!(fresh.state().magic.mana, 0);
        assert_eq!(fresh.state().real_magic.event(), Event::Hit);
        fresh.save(&store, camera()).unwrap();
        let hit = fresh.saved_record(&store).unwrap();
        assert_eq!(hit.real_magic, fresh.state().real_magic);
        assert!(hit.practice.unwrap().requires_real_cast_rules());
        fresh.advance(1. / 60.).unwrap();
        assert_eq!(fresh.state().practice.unwrap().enemy_hp, 45);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn real_cure_midcast_disk_continue_resolves_once_without_refunding_mp() {
        use world_core::{
            jobs::Job,
            real_magic::Event,
            spellbook::{Scroll, Spell},
        };
        let root = root();
        let store = save::SaveStore::new(&root, 42);
        let mut entry = identity::CharacterEntry::load(&root);
        let mut host = Host::new(authority(), entry.gate(), store.clone());
        entry
            .enter_with_starting_job(
                "Explorer".into(),
                identity::Appearance::Default,
                Some(Job::WhiteMage),
            )
            .unwrap();
        host.begin_shared_character(&entry).unwrap();
        let guide = host.state().npcs[0].position;
        let mut injured = host.authority.checkpoint();
        injured.position = guide + glam::Vec3::Z * 1.2;
        injured.health.hp = 70;
        host.restore(injured.clone()).unwrap();
        assert!(!command(&mut host, Command::AdoptRealSpells));
        assert!(command(&mut host, Command::LearnRealScroll(Scroll::Cure)));
        assert!(command(&mut host, Command::CastReal(Spell::Cure)));
        for _ in 0..37 {
            host.advance(1. / 60.).unwrap();
        }
        host.save(&store, camera()).unwrap();
        let saved = snapshot(host.state(), store.zone, camera());
        assert_eq!(saved.real_magic.cast().unwrap().elapsed, 37);
        assert_eq!(saved.magic.mana, 32);
        assert_eq!(saved.real_magic.remaining(Spell::Cure), 263);
        let path = host.character_save_path().unwrap().to_owned();
        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(&bytes[48 + 248..48 + 252], &12u32.to_le_bytes());
        drop(host);
        drop(entry);
        let mut entry = identity::CharacterEntry::load(&root);
        let mut fresh = Host::new(authority(), entry.gate(), store.clone());
        fresh.continue_character(&mut entry).unwrap();
        assert_eq!(snapshot(fresh.state(), store.zone, camera()), saved.clone());
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        assert!(fresh
            .travel(
                authority_at(100.),
                save::SaveStore::new(&root, 43),
                camera()
            )
            .is_err());
        assert_eq!(snapshot(fresh.state(), store.zone, camera()), saved.clone());
        for _ in 37..120 {
            fresh.advance(1. / 60.).unwrap();
        }
        assert_eq!(fresh.state().health.hp, 100);
        assert_eq!(fresh.state().magic.mana, 32);
        assert_eq!(fresh.state().real_magic.event(), Event::Healed);
        fresh.advance(1. / 60.).unwrap();
        assert_eq!(fresh.state().health.hp, 100);
        fresh.save(&store, camera()).unwrap();
        assert_eq!(
            fresh.saved_record(&store).unwrap().real_magic,
            fresh.state().real_magic
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn actual_enemy_overflow_survives_continue_travel_and_collection_without_replay() {
        use world_core::inventory::Item;
        let root = root();
        let store = save::SaveStore::new(&root, 42);
        let mut entry = identity::CharacterEntry::load(&root);
        let mut host = Host::new(authority(), entry.gate(), store.clone());
        entry.enter("LootPilot".into()).unwrap();
        host.begin_shared_character(&entry).unwrap();
        let mut cp = host.authority.checkpoint();
        cp.position = host.state().npcs[0].position + glam::Vec3::Z * 1.5;
        host.restore(cp.clone()).unwrap();
        assert!(command(&mut host, Command::EnableEnemyLoot));
        let mut cp = host.authority.checkpoint();
        cp.position = host.state().rival.unwrap().record.position + glam::Vec3::Z * 1.8;
        assert!(cp.inventory.add(Item::TrainingSalve, 96));
        host.restore(cp.clone()).unwrap();
        host.advance(1. / 60.).unwrap();
        for _ in 0..4 {
            assert!(command(&mut host, Command::Attack));
            for _ in 0..60 {
                host.advance(1. / 60.).unwrap();
            }
        }
        assert_eq!(host.state().loot.pending(), 1);
        assert_eq!(host.state().progression.wins, 1);
        host.save(&store, camera()).unwrap();
        let path = host.character_save_path().unwrap().to_owned();
        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(&bytes[8..12], &11u32.to_le_bytes());
        assert_eq!(&bytes[48 + 8..48 + 12], &24u32.to_le_bytes());
        drop(host);
        drop(entry);
        let mut entry = identity::CharacterEntry::load(&root);
        let mut host = Host::new(authority(), entry.gate(), store.clone());
        host.continue_character(&mut entry).unwrap();
        assert_eq!(host.state().loot.pending(), 1);
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        for _ in 0..60 {
            host.advance(1. / 60.).unwrap();
        }
        assert_eq!(host.state().loot.pending(), 1);
        let other = save::SaveStore::new(&root, 43);
        host.travel(authority_at(100.), other.clone(), camera())
            .unwrap();
        assert_eq!(host.state().loot.pending(), 1);
        host.travel(authority(), store.clone(), camera()).unwrap();
        assert_eq!(host.state().loot.pending(), 1);
        assert!(command(&mut host, Command::UseSalve));
        assert!(command(&mut host, Command::CollectLoot));
        assert_eq!(host.state().inventory.count(Item::TrainingSalve), 99);
        assert_eq!(host.state().loot.pending(), 0);
        assert!(!command(&mut host, Command::CollectLoot));
        host.travel(authority_at(100.), other, camera()).unwrap();
        host.travel(authority(), store.clone(), camera()).unwrap();
        assert_eq!(
            host.state().loot.pending(),
            0,
            "stale visited pool resurrected"
        );
        host.save(&store, camera()).unwrap();
        drop(host);
        drop(entry);
        let mut entry = identity::CharacterEntry::load(&root);
        let mut host = Host::new(authority(), entry.gate(), store);
        host.continue_character(&mut entry).unwrap();
        assert_eq!(host.state().loot.pending(), 0);
        assert_eq!(host.state().inventory.count(Item::TrainingSalve), 99);
        drop(host);
        drop(entry);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn explicit_real_learning_commands_survive_fresh_host_continue_and_travel() {
        use world_core::{
            job_content::StarterScroll,
            jobs::Job,
            spellbook::{Scroll, Spell},
        };
        let root = root();
        let store = save::SaveStore::new(&root, 42);
        let mut entry = identity::CharacterEntry::load(&root);
        let mut host = Host::new(authority(), entry.gate(), store.clone());
        entry
            .enter_with_starting_job(
                "Explorer".into(),
                identity::Appearance::Default,
                Some(Job::WhiteMage),
            )
            .unwrap();
        host.begin_shared_character(&entry).unwrap();
        let guide = host.state().npcs[0].position;
        let mut near = host.authority.checkpoint();
        // This regression deliberately models a saved pre-adoption career.
        near.career = world_core::jobs::Career::start(
            Job::WhiteMage,
            world_core::job_content::prototype().unwrap(),
        );
        assert!(near
            .inventory
            .remove(world_core::equipment::starter(Job::WhiteMage), 1));
        assert!(near.inventory.remove(Scroll::Cure.item(), 1));
        assert!(near.inventory.remove(Scroll::Stone.item(), 1));
        assert!(near.inventory.add(StarterScroll::Healing.item(), 1));
        near.position = guide + glam::Vec3::Z * 1.2;
        // Pre-equipment saves also predate TP and sword study.
        near.tactical = world_core::tactical::Tactical::default();
        near.sword_study = world_core::sword_study::Study::default();
        near.staff_study = Default::default();
        near.dagger_study = Default::default();
        near.poison = Default::default();
        near.loot = world_core::loot::Pool::default();
        host.restore(near.clone()).unwrap();
        assert!(command(
            &mut host,
            Command::LearnScroll(StarterScroll::Healing)
        ));
        assert!(command(&mut host, Command::AdoptRealSpells));
        assert!(command(&mut host, Command::LearnRealScroll(Scroll::Cure)));
        let mut spent = host.authority.checkpoint();
        spent.health.hp = 75;
        spent.magic.mana = 32;
        spent.real_magic.cooldowns.start(Spell::Cure);
        host.restore(spent.clone()).unwrap();
        host.save(&store, camera()).unwrap();
        let saved = snapshot(host.state(), store.zone, camera());
        let path = host.character_save_path().unwrap().to_owned();
        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(&bytes[8..12], &5u32.to_le_bytes());
        drop(host);
        drop(entry);
        let mut entry = identity::CharacterEntry::load(&root);
        let mut fresh = Host::new(authority(), entry.gate(), store.clone());
        fresh.continue_character(&mut entry).unwrap();
        assert_eq!(snapshot(fresh.state(), store.zone, camera()), saved.clone());
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        assert!(!command(&mut fresh, Command::AdoptRealSpells));
        assert!(!command(&mut fresh, Command::LearnRealScroll(Scroll::Cure)));
        fresh.advance(1. / 60.).unwrap();
        assert_eq!(fresh.state().real_magic.remaining(Spell::Cure), 299);
        let target = save::SaveStore::new(&root, 43);
        let before = fresh.authority.checkpoint();
        fresh.travel(authority_at(100.), target, camera()).unwrap();
        assert_eq!(fresh.state().career, before.career);
        assert_eq!(fresh.state().inventory, before.inventory);
        assert_eq!(fresh.state().real_magic, before.real_magic);
        assert_eq!(fresh.state().magic.mana, before.magic.mana);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn elevated_resources_continue_rest_phase_and_travel_through_real_journal() {
        use world_core::{inventory::Item, jobs::Job, resources::Caps};
        let root = root();
        let store = save::SaveStore::new(&root, 42);
        let mut entry = identity::CharacterEntry::load(&root);
        let mut host = Host::new(authority(), entry.gate(), store.clone());
        entry
            .enter_with_starting_job(
                "Explorer".into(),
                identity::Appearance::Default,
                Some(Job::WhiteMage),
            )
            .unwrap();
        host.begin_shared_character(&entry).unwrap();
        assert!(command(
            &mut host,
            Command::LearnRealScroll(world_core::spellbook::Scroll::Cure)
        ));
        let mut raised = host.authority.checkpoint();
        raised
            .career
            .award(100, world_core::job_content::real_spell_rules().unwrap())
            .unwrap();
        raised.health.hp = 103;
        raised.magic.mana = 42;
        host.restore(raised.clone()).unwrap();
        assert!(command(&mut host, Command::Rest));
        for _ in 0..17 {
            host.advance(1. / 60.).unwrap();
        }
        let saved = snapshot(host.state(), store.zone, camera());
        assert_eq!(saved.health.resting, Some(17));
        host.save(&store, camera()).unwrap();
        let path = host.character_save_path().unwrap().to_owned();
        let bytes = std::fs::read(&path).unwrap();
        drop(host);
        drop(entry);
        let mut entry = identity::CharacterEntry::load(&root);
        let mut host = Host::new(authority(), entry.gate(), store.clone());
        host.continue_character(&mut entry).unwrap();
        assert_eq!(snapshot(host.state(), store.zone, camera()), saved.clone());
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        assert_eq!(host.state().resource_caps(), Caps { hp: 104, mp: 43 });
        for _ in 17..1200 {
            host.advance(1. / 60.).unwrap();
        }
        assert_eq!(host.state().health.hp, 104);
        assert_eq!(host.state().magic.mana, 43);
        assert!(host.state().health.resting.is_none());
        assert_eq!(host.state().inventory.count(Item::CureScroll), 0);
        let healed = host.state().career;
        let target = save::SaveStore::new(&root, 43);
        host.travel(authority_at(100.), target, camera()).unwrap();
        assert_eq!(host.state().health.hp, 104);
        assert_eq!(host.state().magic.mana, 43);
        assert_eq!(host.state().career, healed);
        assert_eq!(host.state().inventory.count(Item::CureScroll), 0);
        drop(host);
        drop(entry);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn exploration_start_keeps_character_storage_across_serviced_area_and_continue() {
        use std::sync::Arc;
        use world_core::{
            area::{Actor, Binding, Definition, Role},
            area_shop::Offer,
            inventory::Item,
            jobs::Job,
        };
        fn field(zone: u64, shop: bool) -> Authority {
            let area = Arc::new(
                Definition::new(
                    Binding {
                        scene: zone,
                        area_ordinal: 108,
                        entity_slot: 6828,
                        entity_source: 91,
                        area_source: 92,
                    },
                    vec![Actor {
                        id: 0x106c249,
                        source_row: 575,
                        name: "Fixture manual".into(),
                        home: glam::Vec3::new(-8., 0., 0.),
                        radius: 0.3,
                        height: 1.2,
                        role: Role::Interactable,
                    }],
                )
                .unwrap(),
            );
            let authority = Authority::new_area(
                CollisionWorld::new([
                    [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
                    [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
                ]),
                Vec2::ZERO,
                zone,
                area.clone(),
            )
            .unwrap()
            .with_character_storage()
            .unwrap();
            if shop {
                authority
                    .with_area_shop(Arc::new(
                        world_core::area_shop::Definition::new(
                            &area,
                            0x106c249,
                            vec![Offer {
                                item: Item::BatWing,
                                buy: 0,
                                sell: 10,
                            }],
                        )
                        .unwrap(),
                    ))
                    .unwrap()
            } else {
                authority
            }
        }
        let root = root();
        let store = save::SaveStore::new(&root, 42);
        let destination = save::SaveStore::new(&root, 43);
        let mut entry = identity::CharacterEntry::load(&root);
        let mut host = Host::new(field(42, false), entry.gate(), store.clone());
        entry
            .enter_with_starting_job(
                "Explorer".into(),
                identity::Appearance::Default,
                Some(Job::Warrior),
            )
            .unwrap();
        host.begin_shared_character(&entry).unwrap();
        let before = host.checkpoint();
        assert!(before.wallet.enabled());
        assert_eq!(before.wallet.gil(), 0);
        assert!(before.loot.materials_enabled());
        assert_eq!(before.loot.pending(), 0);
        assert!(!before.area_shop.enabled());
        host.travel(field(43, true), destination.clone(), camera())
            .unwrap();
        let arrival = host.checkpoint();
        assert_eq!(arrival.wallet, before.wallet);
        assert_eq!(arrival.loot, before.loot);
        assert_eq!(arrival.inventory, before.inventory);
        assert_eq!(arrival.career, before.career);
        assert_eq!(arrival.progression, before.progression);
        assert_eq!(arrival.health, before.health);
        let path = host.character_save_path().unwrap().to_owned();
        let disk = std::fs::read(&path).unwrap();
        drop(host);
        drop(entry);
        let mut entry = identity::CharacterEntry::load(&root);
        let mut host = Host::new(field(43, true), entry.gate(), destination);
        host.continue_character(&mut entry).unwrap();
        assert_eq!(host.checkpoint(), arrival.clone());
        assert_eq!(std::fs::read(path).unwrap(), disk);
        host.travel(field(42, false), store, camera()).unwrap();
        assert_eq!(host.checkpoint(), before.clone());
        drop(host);
        drop(entry);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn starting_job_rejects_existing_career_without_committing_journey() {
        use world_core::jobs::{Career, Job};
        let root = root();
        let store = save::SaveStore::new(&root, 42);
        let mut entry = identity::CharacterEntry::load(&root);
        let mut authored = authority();
        let mut full = authored.checkpoint();
        full.career = Career::start_real_cast(Job::BlackMage).unwrap();
        authored.restore(full.clone()).unwrap();
        let mut host = Host::new(authored, entry.gate(), store);
        entry
            .enter_with_starting_job(
                "Explorer".into(),
                identity::Appearance::Default,
                Some(Job::WhiteMage),
            )
            .unwrap();
        assert!(host.begin_shared_character(&entry).is_err());
        assert_eq!(host.authority.checkpoint(), full.clone());
        assert!(host.character_save_path().is_none());
        drop(host);
        drop(entry);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn continue_preserves_prototype_job_while_explicit_fresh_uses_real_spells() {
        use world_core::{
            inventory::Item,
            jobs::{Career, Job},
        };
        let root = root();
        let store = save::SaveStore::new(&root, 42);
        let mut entry = identity::CharacterEntry::load(&root);
        let mut host = Host::new(authority(), entry.gate(), store.clone());
        entry
            .enter_with_starting_job(
                "Legacy".into(),
                identity::Appearance::Default,
                Some(Job::WhiteMage),
            )
            .unwrap();
        host.begin_shared_character(&entry).unwrap();
        let mut old = host.authority.checkpoint();
        old.career = Career::start(
            Job::WhiteMage,
            world_core::job_content::prototype().unwrap(),
        );
        assert!(old
            .inventory
            .remove(world_core::equipment::starter(Job::WhiteMage), 1));
        assert!(old.inventory.remove(Item::CureScroll, 1));
        assert!(old.inventory.remove(Item::StoneScroll, 1));
        assert!(old.inventory.add(Item::HealingPrimer, 1));
        // Pre-equipment saves also predate TP and sword study.
        old.tactical = world_core::tactical::Tactical::default();
        old.sword_study = world_core::sword_study::Study::default();
        old.staff_study = Default::default();
        old.dagger_study = Default::default();
        old.poison = Default::default();
        old.loot = world_core::loot::Pool::default();
        host.restore(old.clone()).unwrap();
        host.save(&store, camera()).unwrap();
        let path = host.character_save_path().unwrap().to_owned();
        let bytes = std::fs::read(&path).unwrap();
        drop(host);
        drop(entry);
        let mut entry = identity::CharacterEntry::load(&root);
        let mut host = Host::new(authority(), entry.gate(), store.clone());
        host.continue_character(&mut entry).unwrap();
        assert_eq!(host.state().career, old.career);
        assert_eq!(host.state().inventory, old.inventory);
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        drop(host);
        drop(entry);
        let mut entry = identity::CharacterEntry::load(&root);
        let mut host = Host::new(authority(), entry.gate(), store);
        entry.enter(String::new()).unwrap();
        host.begin_shared_character(&entry).unwrap();
        assert!(host.state().career.real_casts_enabled());
        assert_eq!(host.state().inventory.count(Item::CureScroll), 1);
        assert_eq!(host.state().inventory.count(Item::HealingPrimer), 0);
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        drop(host);
        drop(entry);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn hunt_weapon_claim_preserves_disk_until_save_and_survives_fresh_host_once() {
        use world_core::{authority::Command, inventory::Item, jobs::Job, journey::Journey};
        let root = root();
        let store = save::SaveStore::new(&root, 42);
        let mut entry = identity::CharacterEntry::load(&root);
        entry
            .enter_with_starting_job(
                "Rewarded".into(),
                identity::Appearance::Default,
                Some(Job::Monk),
            )
            .unwrap();
        let mut host = Host::new(authority(), entry.gate(), store.clone());
        host.begin_shared_character(&entry).unwrap();
        let mut completed = host.authority.checkpoint();
        completed.journey = Journey::ForestCleared;
        completed.progression.wins = 1;
        completed.position = host.state().npcs[0].position + glam::Vec3::Z * 1.2;
        host.restore(completed.clone()).unwrap();
        host.save(&store, camera()).unwrap();
        let path = host.character_save_path().unwrap().to_owned();
        let bytes = std::fs::read(&path).unwrap();
        let before = host.authority.checkpoint();
        assert!(command(&mut host, Command::ClaimHuntWeapon));
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        assert_eq!(host.state().health, before.health);
        assert_eq!(host.state().magic, before.magic);
        assert_eq!(host.state().real_magic, before.real_magic);
        assert_eq!(host.state().inventory.count(Item::OnionStaff), 1);
        assert_eq!(host.state().inventory.count(Item::AshStaff), 1);
        assert!(command(
            &mut host,
            Command::EquipWeapon(Some(Item::AshStaff))
        ));
        host.save(&store, camera()).unwrap();
        let saved = host.authority.checkpoint();
        drop(host);
        drop(entry);
        let mut entry = identity::CharacterEntry::load(&root);
        let mut fresh = Host::new(authority(), entry.gate(), store);
        fresh.continue_character(&mut entry).unwrap();
        assert_eq!(fresh.authority.checkpoint(), saved.clone());
        assert!(!command(&mut fresh, Command::ClaimHuntWeapon));
        assert_eq!(fresh.authority.checkpoint(), saved.clone());
        drop(fresh);
        drop(entry);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn legacy_equipment_adoption_preserves_real_state_and_disk_until_explicit_save() {
        use world_core::{
            authority::Command,
            inventory::Item,
            jobs::{Career, ChangeContext, Job},
            spellbook::{Scroll, Spell},
        };
        let root = root();
        let store = save::SaveStore::new(&root, 42);
        let mut entry = identity::CharacterEntry::load(&root);
        entry
            .enter_with_starting_job(
                "Veteran".into(),
                identity::Appearance::Default,
                Some(Job::RedMage),
            )
            .unwrap();
        let mut host = Host::new(authority(), entry.gate(), store.clone());
        host.begin_shared_character(&entry).unwrap();
        let mut old = host.authority.checkpoint();
        assert!(old.inventory.remove(Item::OnionSword, 1));
        old.career = Career::start_real_cast(Job::WhiteMage).unwrap();
        assert!(old.career.begin_benediction());
        let rules = world_core::job_content::real_spell_rules().unwrap();
        old.career
            .change_main(
                Job::RedMage,
                ChangeContext {
                    alive: true,
                    at_job_change_location: true,
                    ..Default::default()
                },
                rules,
            )
            .unwrap();
        old.career.award(500, rules).unwrap();
        old.health.hp = 75;
        old.magic.mana = 32;
        old.position = host.state().npcs[0].position + glam::Vec3::Z * 1.2;
        // Pre-equipment saves also predate TP and sword study.
        old.tactical = world_core::tactical::Tactical::default();
        old.sword_study = world_core::sword_study::Study::default();
        old.staff_study = Default::default();
        old.dagger_study = Default::default();
        old.poison = Default::default();
        old.loot = world_core::loot::Pool::default();
        host.restore(old.clone()).unwrap();
        assert!(command(&mut host, Command::LearnRealScroll(Scroll::Cure)));
        assert!(command(&mut host, Command::LearnRealScroll(Scroll::Stone)));
        assert!(command(&mut host, Command::CastReal(Spell::Cure)));
        assert!(!command(&mut host, Command::AdoptStarterEquipment));
        for _ in 0..120 {
            host.advance(1. / 60.).unwrap();
        }
        host.save(&store, camera()).unwrap();
        let before = host.authority.checkpoint();
        let path = host.character_save_path().unwrap().to_owned();
        let bytes = std::fs::read(&path).unwrap();
        assert!(!before.career.equipment_enabled());
        assert!(command(&mut host, Command::AdoptStarterEquipment));
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        assert_eq!(host.state().health, before.health);
        assert_eq!(host.state().magic, before.magic);
        assert_eq!(host.state().real_magic, before.real_magic);
        assert_eq!(
            host.state().career.benediction_cooldown(),
            before.career.benediction_cooldown()
        );
        for job in Job::ALL {
            assert_eq!(
                host.state().career.progress(job, rules).unwrap(),
                before.career.progress(job, rules).unwrap()
            );
        }
        assert!(host
            .state()
            .career
            .knows(world_core::jobs::SpellId::new(1).unwrap()));
        assert!(host
            .state()
            .career
            .knows(world_core::jobs::SpellId::new(159).unwrap()));
        let accepted = host.authority.checkpoint();
        assert!(!command(&mut host, Command::AdoptStarterEquipment));
        assert_eq!(host.authority.checkpoint(), accepted.clone());
        assert!(command(&mut host, Command::ToggleWeapon));
        assert_eq!(host.state().inventory.weapon, Some(Item::OnionSword));
        host.save(&store, camera()).unwrap();
        let saved = host.authority.checkpoint();
        drop(host);
        drop(entry);
        let mut entry = identity::CharacterEntry::load(&root);
        let mut host = Host::new(authority(), entry.gate(), store);
        host.continue_character(&mut entry).unwrap();
        assert_eq!(host.authority.checkpoint(), saved.clone());
        assert!(!command(&mut host, Command::AdoptStarterEquipment));
        assert_eq!(host.state().inventory.count(Item::OnionSword), 1);
        drop(host);
        drop(entry);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn starting_jobs_initialize_once_and_continue_saved_current_career() {
        use world_core::{
            inventory::Item,
            jobs::{Career, Job},
        };
        for job in Job::ALL {
            let root = root();
            let store = save::SaveStore::new(&root, 42);
            let mut entry = identity::CharacterEntry::load(&root);
            let mut host = Host::new(authority(), entry.gate(), store.clone());
            entry
                .enter_with_starting_job(
                    "Explorer".into(),
                    identity::Appearance::Alternate,
                    Some(job),
                )
                .unwrap();
            host.begin_shared_character(&entry).unwrap();
            let initial = host.authority.checkpoint();
            let rules = world_core::job_content::real_spell_rules().unwrap();
            assert_eq!(initial.career, Career::start_timed(job).unwrap());
            assert!(initial.loot.enabled());
            assert_eq!(initial.loot.pending(), 0);
            assert!(initial.tactical.enabled());
            assert_eq!(initial.tactical.amount(), 0);
            assert!(initial.sword_study.enabled());
            assert_eq!(initial.sword_study.proficiency(), 0);
            assert!(!initial.sword_study.learned());
            assert_eq!(
                initial.staff_study.enabled(),
                world_core::staff_study::Study::starting_job(job)
            );
            assert_eq!(initial.staff_study.proficiency(), 0);
            assert_eq!(
                initial.dagger_study.enabled(),
                world_core::dagger_study::Study::starting_job(job)
            );
            assert_eq!(initial.dagger_study.proficiency(), 0);
            assert!(initial.poison.effect().is_none());
            assert!(!initial.career.training_actions_allowed());
            assert!(initial.career.real_casts_enabled());
            assert_eq!(initial.inventory.count(Item::HealingPrimer), 0);
            assert_eq!(initial.inventory.count(Item::ElementalPrimer), 0);
            for scroll in [
                world_core::spellbook::Scroll::Cure,
                world_core::spellbook::Scroll::Stone,
            ] {
                assert_eq!(initial.inventory.count(scroll.item()), 1);
            }
            assert_eq!(initial.inventory.count(Item::TrainingSalve), 3);
            assert_eq!(
                initial.inventory.count(world_core::equipment::starter(job)),
                1
            );
            assert_eq!(initial.inventory.weapon, None);
            assert!(host.begin_shared_character(&entry).is_err());
            assert_eq!(host.authority.checkpoint(), initial.clone());
            // Persist a different current main job, actual progress and a spent
            // scroll. Continue must use that state rather than the starting choice.
            let next = Job::ALL[(job as usize) % Job::ALL.len()];
            let mut earned = initial.clone();
            earned
                .career
                .change_main(
                    next,
                    world_core::jobs::ChangeContext {
                        alive: true,
                        at_job_change_location: true,
                        ..Default::default()
                    },
                    rules,
                )
                .unwrap();
            earned.career.award(100, rules).unwrap();
            {
                let portable_data = earned.data_mut();
                portable_data
                    .magic
                    .clamp_to_cap(world_core::resources::caps(portable_data.career).mp)
            };
            assert!(earned.inventory.remove(Item::CureScroll, 1));
            // Model a pre-TP/study checkpoint. Continue must not run fresh setup.
            earned.tactical = world_core::tactical::Tactical::default();
            earned.sword_study = world_core::sword_study::Study::default();
            earned.staff_study = Default::default();
            earned.dagger_study = Default::default();
            earned.poison = Default::default();
            earned.loot = world_core::loot::Pool::default();
            host.restore(earned.clone()).unwrap();
            host.save(&store, camera()).unwrap();
            let path = host.character_save_path().unwrap().to_owned();
            let bytes = std::fs::read(&path).unwrap();
            drop(host);
            drop(entry);
            let mut entry = identity::CharacterEntry::load(&root);
            assert_eq!(
                entry.view().profile.as_ref().unwrap().starting_job,
                Some(job)
            );
            let mut host = Host::new(authority(), entry.gate(), store.clone());
            host.continue_character(&mut entry).unwrap();
            assert_eq!(host.state().career, earned.career);
            assert_eq!(host.state().tactical, earned.tactical);
            assert_eq!(host.state().sword_study, earned.sword_study);
            assert_eq!(host.state().inventory, earned.inventory);
            assert_eq!(std::fs::read(&path).unwrap(), bytes);
            drop(host);
            drop(entry);
            // An explicit fresh journey restores the immutable starting choice,
            // but does not overwrite the prior checkpoint until ordinary save.
            let mut entry = identity::CharacterEntry::load(&root);
            let mut host = Host::new(authority(), entry.gate(), store);
            entry.enter(String::new()).unwrap();
            host.begin_shared_character(&entry).unwrap();
            assert_eq!(host.state().career, initial.career);
            assert_eq!(host.state().tactical, initial.tactical);
            assert_eq!(host.state().sword_study, initial.sword_study);
            assert_eq!(host.state().inventory, initial.inventory);
            assert_eq!(std::fs::read(&path).unwrap(), bytes);
            drop(host);
            drop(entry);
            std::fs::remove_dir_all(root).unwrap();
        }
    }

    #[test]
    fn shared_host_travel_preserves_real_spending_wins_visits_and_rolls_back_failures() {
        use world_core::{authority::Command, inventory::Bag, journey::Journey, roles::Role};
        let root = root();
        let source = save::SaveStore::new(&root, 42);
        let target = save::SaveStore::new(&root, 43);
        let mut entry = identity::CharacterEntry::load(&root);
        let mut host = Host::new(authority(), entry.gate(), source.clone());
        entry.enter("Explorer".into()).unwrap();
        host.begin_shared_character(&entry).unwrap();
        let mut start = host.authority.checkpoint();
        start.journey = Journey::Complete;
        start.inventory = Bag::legacy(start.journey);
        assert!(start.inventory.exchange());
        assert!(start.inventory.toggle_weapon());
        start.progression.wins = 4;
        let rules = world_core::job_content::prototype().unwrap();
        let mut career = world_core::jobs::Career::start(world_core::jobs::Job::WhiteMage, rules);
        career.award(100, rules).unwrap();
        career
            .learn(
                world_core::jobs::SpellId::new(world_core::job_content::STARTER_HEALING).unwrap(),
                rules,
            )
            .unwrap();
        career
            .change_main(
                world_core::jobs::Job::Warrior,
                world_core::jobs::ChangeContext {
                    at_job_change_location: true,
                    alive: true,
                    ..Default::default()
                },
                rules,
            )
            .unwrap();
        career.award(250, rules).unwrap();
        start.career = career;
        start.role = Role::Guard;
        start.health.hp = 86;
        start.magic.mana = 0;
        start.brace.cooldown = 120;
        host.restore(start.clone()).unwrap();
        let before = snapshot(host.state(), source.zone, camera());
        // First travel commits both visits once, without creating/replacing a legacy save.
        let target_camera = host
            .travel(authority_at(100.), target.clone(), camera())
            .unwrap();
        assert_eq!(host.state().inventory, before.inventory);
        assert_eq!(host.state().progression, before.progression);
        assert_eq!(host.state().career, before.career);
        assert_eq!(host.state().health, before.health);
        assert_eq!(host.state().magic, before.magic);
        assert_eq!(host.state().brace, before.brace);
        assert_eq!(host.state().journey, before.journey);
        assert_eq!(host.state().role, before.role);
        assert!(!source.path.exists() && !target.path.exists());
        let journal_path = host.character_save_path().unwrap().to_owned();
        let store = journal::Store::new(&root, entry.view().profile.as_ref().unwrap()).unwrap();
        assert_eq!(store.load().unwrap().unwrap().revision(), 1);
        assert_eq!(store.load().unwrap().unwrap().world_count(), 2);
        assert!(command(&mut host, Command::UseSalve));
        let scout = host
            .state()
            .npcs
            .iter()
            .find(|n| n.id == world_core::journey::SCOUT)
            .unwrap()
            .position;
        let mut near = host.authority.checkpoint();
        near.position = scout + glam::Vec3::Z * 1.2;
        host.restore(near.clone()).unwrap();
        assert!(command(&mut host, Command::Practice));
        let fighting = host.authority.checkpoint();
        let bytes = std::fs::read(&journal_path).unwrap();
        assert!(host
            .travel(authority(), source.clone(), target_camera)
            .is_err());
        assert_eq!(host.authority.checkpoint(), fighting.clone());
        assert_eq!(std::fs::read(&journal_path).unwrap(), bytes);
        for _ in 0..200 {
            if !host.state().practice.unwrap().active() {
                break;
            }
            if host.state().practice.unwrap().cooldown == 0 {
                assert!(command(&mut host, Command::Attack));
            }
            host.advance(1. / 60.).unwrap();
        }
        assert_eq!(host.state().progression.wins, 5);
        assert_eq!(
            host.state()
                .career
                .progress(world_core::jobs::Job::Warrior, rules)
                .unwrap()
                .total_xp,
            300
        );
        assert_eq!(
            host.state()
                .career
                .progress(world_core::jobs::Job::WhiteMage, rules)
                .unwrap()
                .total_xp,
            100
        );
        let spent = host.state().inventory;
        assert_ne!(spent, before.inventory);
        assert!(command(&mut host, Command::TogglePause));
        let returned = host
            .travel(authority(), source.clone(), target_camera)
            .unwrap();
        assert_eq!(returned, camera());
        assert_eq!(host.state().player.position.to_array(), before.position);
        assert_eq!(host.state().inventory, spent);
        assert_eq!(host.state().progression.wins, 5);
        assert_eq!(
            host.state()
                .career
                .progress(world_core::jobs::Job::Warrior, rules)
                .unwrap()
                .total_xp,
            300
        );
        assert_eq!(
            host.state()
                .career
                .progress(world_core::jobs::Job::WhiteMage, rules)
                .unwrap()
                .total_xp,
            100
        );
        assert!(host.state().paused);
        assert!(host.state().practice.is_none());
        let original = host.authority.checkpoint();
        let bytes = std::fs::read(&journal_path).unwrap();
        // Same declared destination identity with incompatible terrain is rejected before IO.
        assert!(host
            .travel(authority_at(200.), target.clone(), returned)
            .is_err());
        assert_eq!(host.authority.checkpoint(), original.clone());
        assert_eq!(std::fs::read(&journal_path).unwrap(), bytes);
        let backup = journal_path.with_extension("test-backup");
        std::fs::rename(&journal_path, &backup).unwrap();
        std::fs::create_dir(&journal_path).unwrap();
        assert!(host
            .travel(authority_at(100.), target.clone(), returned)
            .is_err());
        assert_eq!(host.authority.checkpoint(), original.clone());
        assert_eq!(std::fs::read(&backup).unwrap(), bytes);
        std::fs::remove_dir(&journal_path).unwrap();
        std::fs::rename(&backup, &journal_path).unwrap();
        host.travel(authority_at(100.), target.clone(), returned)
            .unwrap();
        assert_eq!(host.state().player.position, near.position);
        assert_eq!(host.state().inventory, spent);
        host.save(&target, target_camera).unwrap();
        let saved = store.load().unwrap().unwrap().active();
        drop(host);
        drop(entry);
        let mut entry = identity::CharacterEntry::load(&root);
        let mut wrong = Host::new(authority(), entry.gate(), source.clone());
        assert!(wrong.continue_character(&mut entry).is_err());
        assert!(!entry.view().playing);
        let mut resumed = Host::new(authority_at(100.), entry.gate(), target);
        assert_eq!(
            resumed.continue_character(&mut entry).unwrap(),
            target_camera
        );
        assert_eq!(snapshot(resumed.state(), saved.zone, target_camera), saved);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn shared_continue_imports_legacy_without_writing_and_fresh_reset_is_explicit() {
        let root = root();
        let legacy = save::SaveStore::new(&root, 42);
        let mut entry = identity::CharacterEntry::load(&root);
        entry.enter("Explorer".into()).unwrap();
        let original = snapshot(authority().state(), legacy.zone, camera());
        legacy.write(original.clone()).unwrap();
        let bytes = std::fs::read(&legacy.path).unwrap();
        drop(entry);
        let mut entry = identity::CharacterEntry::load(&root);
        let mut host = Host::new(authority(), entry.gate(), legacy.clone());
        host.continue_character(&mut entry).unwrap();
        let store = journal::Store::new(&root, entry.view().profile.as_ref().unwrap()).unwrap();
        assert_eq!(store.load().unwrap(), None);
        host.save(&legacy, camera()).unwrap();
        assert_eq!(store.load().unwrap().unwrap().active(), original.clone());
        assert_eq!(std::fs::read(&legacy.path).unwrap(), bytes);
        drop(host);
        drop(entry);
        let mut entry = identity::CharacterEntry::load(&root);
        entry.enter(String::new()).unwrap();
        let mut first = Host::new(authority(), entry.gate(), legacy.clone());
        let mut second = Host::new(authority(), entry.gate(), legacy.clone());
        let previous = std::fs::read(store.path()).unwrap();
        first.begin_shared_character(&entry).unwrap();
        second.begin_shared_character(&entry).unwrap();
        assert_eq!(std::fs::read(store.path()).unwrap(), previous);
        first.save(&legacy, camera()).unwrap();
        assert_eq!(store.load().unwrap().unwrap().active().progression.wins, 0);
        assert_eq!(
            store.load().unwrap().unwrap().active().inventory,
            world_core::inventory::Bag::default()
        );
        let reset = std::fs::read(store.path()).unwrap();
        assert!(second.save(&legacy, camera()).is_err());
        assert_eq!(std::fs::read(store.path()).unwrap(), reset);
        second.load(&legacy).unwrap();
        second.save(&legacy, camera()).unwrap();
        assert_eq!(second.state().inventory, first.state().inventory);
        // A committed session must not resurrect retained legacy items if its journal disappears.
        let backup = store.path().with_extension("missing-test-backup");
        std::fs::rename(store.path(), &backup).unwrap();
        let live = second.authority.checkpoint();
        assert!(second.load(&legacy).is_err());
        assert_eq!(second.authority.checkpoint(), live.clone());
        std::fs::rename(&backup, store.path()).unwrap();
        // Explicit fresh entry can replace a bounded corrupt journal only on save.
        std::fs::write(store.path(), b"broken").unwrap();
        let mut fresh = Host::new(authority(), entry.gate(), legacy.clone());
        fresh.begin_shared_character(&entry).unwrap();
        assert_eq!(std::fs::read(store.path()).unwrap(), b"broken");
        fresh.save(&legacy, camera()).unwrap();
        assert_eq!(store.load().unwrap().unwrap().world_count(), 1);
        assert_eq!(std::fs::read(&legacy.path).unwrap(), bytes);
        std::fs::remove_dir_all(root).unwrap();
    }
    fn input(host: &Host) -> [u8; 32] {
        Request {
            sequence: host.next_sequence(),
            command: Command::Input {
                movement: Vec2::X,
                yaw: 0.,
            },
        }
        .encode()
        .unwrap()
    }
    fn camera() -> save::Camera {
        save::Camera {
            yaw: 0.5,
            pitch: 0.7,
            distance: 9.,
        }
    }
    /// A campaign start area at the nation's authored home.
    fn nation_start(campaign: world_core::campaign::Campaign, scene: u64) -> Authority {
        use world_core::area::{Binding, Definition};
        let start = campaign.start();
        let [x, y, z] = start.home;
        Authority::new_area(
            CollisionWorld::new([
                [
                    [x - 30., y, z - 30.],
                    [x + 30., y, z + 30.],
                    [x + 30., y, z - 30.],
                ],
                [
                    [x - 30., y, z - 30.],
                    [x - 30., y, z + 30.],
                    [x + 30., y, z + 30.],
                ],
            ]),
            Vec2::new(x, z),
            scene,
            std::sync::Arc::new(
                Definition::new_with_spawn(
                    Binding {
                        scene,
                        area_ordinal: start.area_ordinal,
                        entity_slot: 6720 + u32::from(start.area_ordinal),
                        entity_source: 91,
                        area_source: 92,
                    },
                    vec![],
                    glam::Vec3::from_array(start.home),
                )
                .unwrap(),
            ),
        )
        .unwrap()
    }
    #[test]
    fn saved_nation_chooses_campaign_start_zone_home_and_own_mission_line() {
        use identity::Appearance;
        use world_core::{campaign::Campaign, jobs::Job, other_nations::Nation};
        let profile = |nation| {
            identity::Profile::with_starting_job("Starter".into(), Appearance::Default, None)
                .unwrap()
                .with_nation(nation)
        };
        // The saved nation wins; San d'Oria follows the configured campaign.
        for configured in [None, Some(Campaign::SanDoria), Some(Campaign::Windurst)] {
            assert_eq!(
                campaign_for_profile(configured, &profile(Campaign::Bastok)),
                Some(Campaign::Bastok)
            );
            assert_eq!(
                campaign_for_profile(configured, &profile(Campaign::SanDoria)),
                configured.map(|_| Campaign::SanDoria)
            );
        }
        for (campaign, nation) in [
            (Campaign::Bastok, Nation::Bastok),
            (Campaign::Windurst, Nation::Windurst),
        ] {
            let start = campaign.start();
            // Wrong world: a Bastok/Windurst character never starts elsewhere.
            let dir = root();
            let mut entry = identity::CharacterEntry::load(&dir);
            entry
                .create_with_nation(
                    "Starter".into(),
                    Appearance::Default,
                    Appearance::Default.implied_look(),
                    Some(Job::Warrior),
                    campaign,
                )
                .unwrap();
            let wrong = world_core::campaign::SOUTHERN_SAN_DORIA;
            let mut host = Host::new(
                nation_start(Campaign::SanDoria, wrong),
                entry.gate(),
                save::SaveStore::new(&dir, wrong),
            );
            entry.enter("Starter".into()).unwrap();
            let error = host
                .begin_campaign_character(&entry, Some(Campaign::SanDoria))
                .unwrap_err();
            assert!(error.contains(start.zone), "{error}");
            drop(host);
            drop(entry);
            std::fs::remove_dir_all(dir).unwrap();

            let dir = root();
            let store = save::SaveStore::new(&dir, start.scene);
            let mut entry = identity::CharacterEntry::load(&dir);
            entry
                .create_with_nation(
                    "Starter".into(),
                    Appearance::Default,
                    Appearance::Default.implied_look(),
                    Some(Job::Warrior),
                    campaign,
                )
                .unwrap();
            let mut host = Host::new(
                nation_start(campaign, start.scene),
                entry.gate(),
                store.clone(),
            );
            entry.enter("Starter".into()).unwrap();
            // FFXI_CAMPAIGN may still say San d'Oria: the saved nation wins.
            host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
                .unwrap();
            let state = host.state();
            assert_eq!(state.career.campaign(), Some(campaign));
            assert_eq!(state.player.position.to_array(), start.home);
            assert_eq!(state.other_nations.nation(), Some(nation));
            assert_eq!(
                state.other_nations.available(nation).map(|m| m.rank),
                Some(1)
            );
            assert!(state.nation_mission.is_empty());
            assert_eq!(state.salute_nation(), Some(campaign as u8 - 1));
            assert_eq!(host.campaign_home(), Some(start));
            assert_eq!(state.job_selection_blocker(), None, "home job station");
            host.save(&store, camera()).unwrap();
            let saved = host.checkpoint();
            drop(host);
            drop(entry);
            let mut entry = identity::CharacterEntry::load(&dir);
            assert_eq!(
                entry.view().profile.as_ref().map(|p| p.nation),
                Some(campaign)
            );
            entry.select(0).unwrap();
            let mut fresh = Host::new(
                nation_start(campaign, start.scene),
                entry.gate(),
                store.clone(),
            );
            fresh.continue_character(&mut entry).unwrap();
            assert_eq!(fresh.checkpoint(), saved);
            assert_eq!(fresh.state().career.campaign(), Some(campaign));
            drop(fresh);
            drop(entry);
            std::fs::remove_dir_all(dir).unwrap();
        }
    }
    #[test]
    fn incoming_hit_cast_resolution_survives_real_journal_and_fresh_host() {
        use world_core::{
            authority::{Command, Request},
            job_content::StarterScroll as Scroll,
            jobs::{Career, Job},
            magic::Event,
            practice::{Opponent, Round},
        };
        for protected in [false, true] {
            let root = root();
            let store = save::SaveStore::new(&root, 42);
            let mut entry = identity::CharacterEntry::load(&root);
            let mut host = Host::new(authority(), entry.gate(), store.clone());
            entry.enter("Explorer".into()).unwrap();
            host.begin_shared_character(&entry).unwrap();
            let rules = world_core::job_content::prototype().unwrap();
            let mut start = host.authority.checkpoint();
            start.career = Career::start(Job::BlackMage, rules);
            assert!(start
                .career
                .learn(Scroll::Elemental.spell(), rules)
                .unwrap());
            if protected {
                start.magic.mana = 0;
                assert!(start.career.begin_manafont());
            }
            start.health.hp = 70;
            start.practice = Some(Round::for_opponent(Opponent::Scout, 70));
            for _ in 0..74 {
                start.practice.as_mut().unwrap().tick(true);
            }
            start.position = host.state().npcs[1].position + glam::Vec3::X * 1.2;
            host.restore(start.clone()).unwrap();
            let mana = host.state().magic.mana;
            let packet = Request {
                sequence: host.next_sequence(),
                command: Command::CastLearned(Scroll::Elemental),
            }
            .encode()
            .unwrap();
            assert!(host.receive(&packet).unwrap());
            host.save(&store, camera()).unwrap();
            let before = host.authority.checkpoint();
            let path = host.character_save_path().unwrap().to_owned();
            let bytes = std::fs::read(&path).unwrap();
            drop(host);
            drop(entry);
            let mut entry = identity::CharacterEntry::load(&root);
            let mut fresh = Host::new(authority(), entry.gate(), store.clone());
            fresh.continue_character(&mut entry).unwrap();
            assert_eq!(fresh.authority.checkpoint(), before.clone());
            fresh.advance(1. / 60.).unwrap();
            assert_eq!(fresh.state().health.hp, 58);
            // Manafont's cast was free; the interrupted one returned its MP.
            assert_eq!(fresh.state().magic.mana, mana);
            assert_eq!(
                fresh.state().magic.event,
                if protected {
                    Event::Casting
                } else {
                    Event::Interrupted
                }
            );
            assert_eq!(
                std::fs::read(&path).unwrap(),
                bytes,
                "live resolution rewrote disk without save"
            );
            if protected {
                for _ in 1..90 {
                    fresh.advance(1. / 60.).unwrap();
                }
                assert_eq!(fresh.state().magic.event, Event::Struck);
                assert_eq!(fresh.state().practice.unwrap().enemy_hp, 35);
                assert_eq!(fresh.state().magic.mana, 0);
            }
            fresh.save(&store, camera()).unwrap();
            assert_eq!(
                fresh.saved_record(&store).unwrap().magic,
                fresh.state().magic
            );
            std::fs::remove_dir_all(root).unwrap();
        }
    }

    #[test]
    fn manafont_free_cast_survives_disk_continue_and_rejects_forged_authorization() {
        use world_core::{
            authority::{Command, Request},
            job_content::StarterScroll as Scroll,
            jobs::{Career, Job},
        };
        let root = root();
        let store = save::SaveStore::new(&root, 42);
        let mut entry = identity::CharacterEntry::load(&root);
        let mut host = Host::new(authority(), entry.gate(), store.clone());
        entry.enter("Explorer".into()).unwrap();
        host.begin_shared_character(&entry).unwrap();
        let mut start = host.authority.checkpoint();
        start.career = Career::start(
            Job::BlackMage,
            world_core::job_content::prototype().unwrap(),
        );
        assert!(start
            .career
            .learn(
                Scroll::Elemental.spell(),
                world_core::job_content::prototype().unwrap()
            )
            .unwrap());
        start.magic.mana = 0;
        let scout = host.state().npcs[1].position;
        start.position = scout + glam::Vec3::X * 1.2;
        host.restore(start.clone()).unwrap();
        for command in [
            Command::Practice,
            Command::Manafont,
            Command::CastLearned(Scroll::Elemental),
        ] {
            let packet = Request {
                sequence: host.next_sequence(),
                command,
            }
            .encode()
            .unwrap();
            assert!(host.receive(&packet).unwrap());
        }
        for _ in 0..17 {
            host.advance(1. / 60.).unwrap();
        }
        host.save(&store, camera()).unwrap();
        let saved = host.authority.checkpoint();
        let path = host.character_save_path().unwrap().to_owned();
        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(&bytes[8..12], &4u32.to_le_bytes());
        drop(host);
        drop(entry);
        let mut entry = identity::CharacterEntry::load(&root);
        let mut fresh = Host::new(authority(), entry.gate(), store.clone());
        fresh.continue_character(&mut entry).unwrap();
        assert_eq!(fresh.authority.checkpoint(), saved.clone());
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        let mut unauthorized = saved.clone();
        let rules = world_core::job_content::prototype().unwrap();
        unauthorized.career = Career::start(Job::BlackMage, rules);
        unauthorized
            .career
            .learn(Scroll::Elemental.spell(), rules)
            .unwrap();
        assert!(fresh.restore(unauthorized.clone()).is_err());
        assert_eq!(fresh.authority.checkpoint(), saved.clone());
        let mut encoded = fresh.saved_record(&store).unwrap().encode();
        assert_eq!(encoded.len(), save::MANAFONT_SIZE);
        assert_eq!(&encoded[8..12], &17u32.to_le_bytes());
        encoded[248 + 176..248 + 180]
            .copy_from_slice(&world_core::job_content::MANAFONT_RECAST.to_le_bytes());
        encoded[248 + 180..248 + 182]
            .copy_from_slice(&world_core::job_content::MANAFONT_DURATION.to_le_bytes());
        let end = encoded.len() - 8;
        let sum = save::fingerprint(&encoded[..end]);
        encoded[end..].copy_from_slice(&sum.to_le_bytes());
        assert!(
            save::Snapshot::decode(&encoded).is_err(),
            "free cast elapsed before ability activation"
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn benediction_recast_survives_real_journal_and_fresh_host_continue() {
        let root = root();
        let store = save::SaveStore::new(&root, 42);
        let mut entry = identity::CharacterEntry::load(&root);
        let mut host = Host::new(authority(), entry.gate(), store.clone());
        entry.enter("Explorer".into()).unwrap();
        host.begin_shared_character(&entry).unwrap();
        let mut start = host.authority.checkpoint();
        start.career = world_core::jobs::Career::start(
            world_core::jobs::Job::WhiteMage,
            world_core::job_content::prototype().unwrap(),
        );
        start.health.hp = 50;
        start.magic.mana = 0;
        host.restore(start.clone()).unwrap();
        let packet = world_core::authority::Request {
            sequence: host.next_sequence(),
            command: world_core::authority::Command::Benediction,
        }
        .encode()
        .unwrap();
        assert!(host.receive(&packet).unwrap());
        for _ in 0..17 {
            host.advance(1. / 60.).unwrap();
        }
        host.save(&store, camera()).unwrap();
        let path = host.character_save_path().unwrap().to_owned();
        let bytes = std::fs::read(&path).unwrap();
        let saved = host.authority.checkpoint();
        drop(host);
        drop(entry);
        let mut entry = identity::CharacterEntry::load(&root);
        let mut fresh = Host::new(authority(), entry.gate(), store.clone());
        fresh.continue_character(&mut entry).unwrap();
        assert_eq!(fresh.authority.checkpoint(), saved.clone());
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        assert_eq!(fresh.state().health.hp, 100);
        fresh.advance(1. / 60.).unwrap();
        assert_eq!(
            fresh.state().career.benediction_cooldown(),
            saved.career.benediction_cooldown() - 1
        );
        assert!(!fresh
            .receive(
                &world_core::authority::Request {
                    sequence: fresh.next_sequence(),
                    command: world_core::authority::Command::Benediction
                }
                .encode()
                .unwrap()
            )
            .unwrap());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn hp_mp_rest_journal_continues_exactly_from_disk_in_fresh_host() {
        let root = root();
        let store = save::SaveStore::new(&root, 42);
        let mut entry = identity::CharacterEntry::load(&root);
        let mut host = Host::new(authority(), entry.gate(), store.clone());
        entry.enter("Explorer".into()).unwrap();
        host.begin_shared_character(&entry).unwrap();
        let mut start = host.authority.checkpoint();
        start.magic.mana = 37;
        host.restore(start.clone()).unwrap();
        let request = world_core::authority::Request {
            sequence: host.next_sequence(),
            command: world_core::authority::Command::Rest,
        }
        .encode()
        .unwrap();
        assert!(host.receive(&request).unwrap());
        for _ in 0..119 {
            host.advance(1. / 60.).unwrap();
        }
        host.save(&store, camera()).unwrap();
        let path = host.character_save_path().unwrap().to_owned();
        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(&bytes[8..12], &3u32.to_le_bytes());
        let saved = host.authority.checkpoint();
        drop(host);
        drop(entry);
        let mut entry = identity::CharacterEntry::load(&root);
        let mut restarted = Host::new(authority(), entry.gate(), store.clone());
        restarted.continue_character(&mut entry).unwrap();
        assert_eq!(restarted.authority.checkpoint(), saved.clone());
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        // The first MP comes back after twenty seconds.
        for _ in 119..1200 {
            restarted.advance(1. / 60.).unwrap();
        }
        assert_eq!(restarted.state().health.hp, 100);
        assert_eq!(restarted.state().magic.mana, 40);
        assert_eq!(restarted.state().health.resting, None);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn active_career_shared_save_and_fresh_host_continue_preserve_all_jobs_and_knowledge() {
        use world_core::jobs::{Career, ChangeContext, Job, SpellId};
        let rules = world_core::job_content::prototype().unwrap();
        let root = root();
        let store = save::SaveStore::new(&root, 42);
        let mut entry = identity::CharacterEntry::load(&root);
        let mut host = Host::new(authority(), entry.gate(), store.clone());
        entry.enter("Explorer".into()).unwrap();
        host.begin_shared_character(&entry).unwrap();
        let mut career = Career::start(Job::WhiteMage, rules);
        career.award(250, rules).unwrap();
        career
            .learn(
                SpellId::new(world_core::job_content::STARTER_HEALING).unwrap(),
                rules,
            )
            .unwrap();
        career
            .change_main(
                Job::BlackMage,
                ChangeContext {
                    at_job_change_location: true,
                    alive: true,
                    ..Default::default()
                },
                rules,
            )
            .unwrap();
        career.award(100, rules).unwrap();
        career
            .learn(
                SpellId::new(world_core::job_content::STARTER_ELEMENTAL).unwrap(),
                rules,
            )
            .unwrap();
        host.restore(Checkpoint::new(world_core::authority::CheckpointData {
            career,
            ..(host.authority.checkpoint()).data().clone()
        }))
        .unwrap();
        host.save(&store, camera()).unwrap();
        let path = host.character_save_path().unwrap().to_owned();
        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(&bytes[8..12], &4u32.to_le_bytes());
        assert_eq!(host.saved_record(&store).unwrap().career, career);
        drop(host);
        drop(entry);
        let mut entry = identity::CharacterEntry::load(&root);
        let mut restarted = Host::new(authority(), entry.gate(), store.clone());
        restarted.continue_character(&mut entry).unwrap();
        assert!(entry.view().playing);
        assert_eq!(restarted.state().career, career);
        assert_eq!(
            std::fs::read(&path).unwrap(),
            bytes,
            "continue rewrote the stored career"
        );
        let mut damaged = bytes.clone();
        damaged[48 + 248 + 8] ^= 255; // career rules identity
        let record_end = 48 + save::MANAFONT_SIZE - 8;
        let record_check = save::fingerprint(&damaged[48..record_end]);
        damaged[record_end..record_end + 8].copy_from_slice(&record_check.to_le_bytes());
        let end = damaged.len() - 8;
        let check = save::fingerprint(&damaged[..end]);
        damaged[end..].copy_from_slice(&check.to_le_bytes());
        std::fs::write(&path, damaged).unwrap();
        let live = restarted.authority.checkpoint();
        assert!(restarted.load(&store).is_err());
        assert_eq!(restarted.authority.checkpoint(), live.clone());
        std::fs::write(&path, bytes).unwrap();
        restarted.load(&store).unwrap();
        assert_eq!(restarted.state().career, career);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn entry_gate_host_generated_save_restart_and_logout() {
        let root = root();
        let store = save::SaveStore::new(&root, 42);
        let mut entry = identity::CharacterEntry::load(&root);
        let mut host = Host::new(authority(), entry.gate(), store.clone());
        let start = host.state().player.position;
        let time = host.state().clock;
        assert!(host.receive(&input(&host)).is_err());
        host.advance(0.1).unwrap();
        assert_eq!(host.state().player.position, start);
        assert_eq!(host.state().clock, time);
        assert_eq!(host.next_sequence(), 0);
        assert!(host.save(&store, camera()).is_err());
        assert!(!store.path.exists());
        assert!(!root.join("character.profile").exists());
        assert!(entry.enter("bad7".into()).is_err());
        assert!(!entry.view().playing);
        assert!(host.receive(&input(&host)).is_err());
        entry.enter("Explorer".into()).unwrap();
        assert!(entry.view().playing);
        let profile = std::fs::read(root.join("character.profile")).unwrap();
        host.receive(&input(&host)).unwrap();
        for _ in 0..60 {
            host.advance(1. / 60.).unwrap();
        }
        host.save(&store, camera()).unwrap();
        let saved = store.read().unwrap();
        assert_eq!(saved.position, host.state().player.position.to_array());
        assert_eq!(saved.clock, host.state().clock);
        assert!(saved.walked > 3.9);
        let bytes = std::fs::read(&store.path).unwrap();
        assert!(host
            .save(
                &store,
                save::Camera {
                    pitch: f32::NAN,
                    ..camera()
                }
            )
            .is_err());
        assert_eq!(std::fs::read(&store.path).unwrap(), bytes);
        let foreign = save::SaveStore::new(&root, 43);
        assert!(host.save(&foreign, camera()).is_err());
        assert!(host.load(&foreign).is_err());
        assert!(!foreign.path.exists());
        let moved = host.state().player.position;
        let time = host.state().clock;
        drop(entry);
        assert!(host.receive(&input(&host)).is_err());
        host.advance(0.1).unwrap();
        assert_eq!(host.state().player.position, moved);
        assert_eq!(host.state().clock, time);
        assert!(host.save(&store, camera()).is_err());
        let mut entry = identity::CharacterEntry::load(&root);
        let mut restarted = Host::new(authority(), entry.gate(), store.clone());
        assert_eq!(entry.name(), Some("Explorer"));
        assert!(!entry.view().playing);
        assert!(restarted.load(&store).is_err());
        assert_eq!(restarted.state().player.position, start);
        entry.enter("ignored-selection-draft".into()).unwrap();
        assert_eq!(
            std::fs::read(root.join("character.profile")).unwrap(),
            profile
        );
        assert_eq!(restarted.load(&store).unwrap(), camera());
        assert_eq!(restarted.state().player.position.to_array(), saved.position);
        assert_eq!(restarted.state().journey, saved.journey);
        assert_eq!(restarted.state().clock, saved.clock);
        let bad = save::Snapshot::new(save::SnapshotData {
            position: [saved.position[0], saved.position[1] + 1., saved.position[2]],
            ..(saved).data().clone()
        });
        store.write(bad.clone()).unwrap();
        assert!(restarted.load(&store).is_err());
        assert_eq!(restarted.state().player.position.to_array(), saved.position);
        assert_eq!(restarted.state().clock, saved.clock);
        assert_eq!(restarted.state().journey, saved.journey);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn corrupt_profile_and_failed_storage_never_grant_entry() {
        let root = root();
        let path = root.join("character.profile");
        std::fs::write(&path, b"broken").unwrap();
        let mut entry = identity::CharacterEntry::load(&root);
        let mut host = Host::new(authority(), entry.gate(), save::SaveStore::new(&root, 42));
        assert!(entry.view().error.as_ref().unwrap().contains("replace"));
        assert!(entry.enter("".into()).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), b"broken");
        assert!(host.receive(&input(&host)).is_err());
        entry.enter("Recovered".into()).unwrap();
        host.receive(&input(&host)).unwrap();
        assert_eq!(
            identity::CharacterEntry::load(&root).name(),
            Some("Recovered")
        );
        let blocker = root.join("blocker");
        std::fs::write(&blocker, b"keep").unwrap();
        let mut failed = identity::CharacterEntry::load(&blocker);
        let mut host = Host::new(
            authority(),
            failed.gate(),
            save::SaveStore::new(&blocker, 42),
        );
        assert!(failed.enter("Explorer".into()).is_err());
        assert!(!failed.view().playing);
        assert!(failed.name().is_none());
        assert!(host.receive(&input(&host)).is_err());
        host.advance(0.1).unwrap();
        assert_eq!(host.state().clock, world_core::clock::WorldClock::default());
        assert_eq!(std::fs::read(&blocker).unwrap(), b"keep");
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn physical_campaign_creation_and_disk_continue_without_grants() {
        checkpoint_creation_without_grants(true, false, false, false);
    }
    #[test]
    fn combat_families_campaign_creation_and_disk_continue_without_grants() {
        checkpoint_creation_without_grants(true, true, false, false);
    }
    #[test]
    fn full_checkpoint_creation_initializes_empty_stars_before_timed_items_without_grants() {
        checkpoint_creation_without_grants(false, false, false, false);
    }
    #[test]
    fn defenses_campaign_creation_and_disk_continue_without_grants() {
        checkpoint_creation_without_grants(true, true, true, false);
    }
    #[test]
    fn ranged_campaign_creation_and_disk_continue_without_grants() {
        checkpoint_creation_without_grants(true, true, true, true);
    }
    fn checkpoint_creation_without_grants(
        physical: bool,
        families: bool,
        defenses: bool,
        ranged: bool,
    ) {
        use world_core::{
            area::{Binding, Definition},
            authority::Command,
            campaign::Campaign,
            jobs::Job,
        };
        let make = || {
            let scene = world_core::campaign::SOUTHERN_SAN_DORIA;
            let spawn = glam::Vec3::from(world_core::campaign::INITIAL_HOME);
            let area = std::sync::Arc::new(
                Definition::new_with_spawn(
                    Binding {
                        scene,
                        area_ordinal: 230,
                        entity_slot: 6950,
                        entity_source: 91,
                        area_source: 92,
                    },
                    vec![],
                    spawn,
                )
                .unwrap(),
            );
            let w = CollisionWorld::new([
                [[-160., 0., -100.], [-60., 0., 0.], [-60., 0., -100.]],
                [[-160., 0., -100.], [-160., 0., 0.], [-60., 0., 0.]],
            ]);
            Authority::new_area(w, Vec2::ZERO, scene, area)
                .unwrap()
                .with_clouds_content(true)
                .unwrap()
                .with_control_content(true)
                .unwrap()
                .with_royal_content(true)
                .unwrap()
                .with_stars_content(true)
                .unwrap()
                .with_steal_content(true)
                .unwrap()
                .with_special_content(true)
                .unwrap()
                .with_item_use_content(true)
                .unwrap()
                .with_rank_seven_content(true)
                .unwrap()
                .with_additional_content(true)
                .unwrap()
                .with_medicine_content(true)
                .unwrap()
                .with_fountain_content(true)
                .unwrap()
                .with_lightbringer_content(true)
                .unwrap()
                .with_attribute_content(physical)
                .unwrap()
                .with_physical_content(physical)
                .unwrap()
                .with_progression_gear_content(families)
                .unwrap()
                .with_combat_family_content(families)
                .unwrap()
                .with_defense_content(defenses)
                .unwrap()
                .with_ranged_content(ranged)
                .unwrap()
        };
        let root = root();
        let store = save::SaveStore::new(&root, world_core::campaign::SOUTHERN_SAN_DORIA);
        let mut entry = identity::CharacterEntry::load(&root);
        let mut host = Host::new(make(), entry.gate(), store.clone());
        entry
            .enter_with_starting_job(
                "FreshCheckpoint".into(),
                identity::Appearance::Default,
                Some(Job::WhiteMage),
            )
            .unwrap();
        host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
            .unwrap();
        let s = host.state();
        assert!(s.lightbringer.enabled());
        assert_eq!(s.party_battle.physical.enabled(), physical);
        assert_eq!(s.party_battle.attributes.enabled(), physical);
        assert_eq!(s.tactical.skills.extension_enabled(), families);
        assert_eq!(s.tactical.skills.defense_enabled(), defenses);
        assert_eq!(s.tactical.skills.ranged_enabled(), ranged);
        assert_eq!(s.projectile, Default::default());
        assert!(!world_core::ranged_gear::owned(s.inventory, s.storage));
        assert!(!world_core::shield_gear::owned(s.inventory, s.storage));
        assert!(!world_core::family_weapons::owned(s.inventory, s.storage));
        for skill in world_core::melee_skills::Skill::EVERY {
            assert_eq!(s.tactical.skills.raw(skill), 0);
        }
        assert_eq!(
            s.inventory.count(world_core::inventory::Item::SaintlyRing),
            0
        );
        assert_eq!(world_core::melee_skills::career_level(s.career), 1);
        assert!(s.stars.enabled());
        assert!(!s.stars.accepted());
        assert!(!s.stars.completed());
        assert!(s.item_use.enabled());
        assert!(s.medicine.enabled());
        assert!(!s.kazham.enabled());
        assert_eq!(s.wallet.gil(), 0);
        assert_eq!(s.limit_break, Default::default());
        assert!(s.nation_mission.active().is_none());
        assert!(s.rank_seven.active().is_none());
        assert!(s.finale.active().is_none());
        assert!(world_core::kazham::KEYS
            .into_iter()
            .all(|k| s.inventory.count(k) == 0));
        assert!(!command(&mut host, Command::UseInstantWarp));
        host.save(&store, camera()).unwrap();
        let before = host.checkpoint();
        let path = host.character_save_path().unwrap().to_owned();
        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(
            bytes[8..12],
            if ranged {
                81u32
            } else if defenses {
                80u32
            } else if families {
                79u32
            } else if physical {
                78u32
            } else {
                68u32
            }
            .to_le_bytes()
        );
        drop(host);
        drop(entry);
        let mut entry = identity::CharacterEntry::load(&root);
        let mut resumed = Host::new(make(), entry.gate(), store);
        resumed.continue_character(&mut entry).unwrap();
        assert_eq!(resumed.checkpoint(), before.clone());
        assert_eq!(std::fs::read(path).unwrap(), bytes);
        std::fs::remove_dir_all(root).unwrap();
    }
}

/// re881: a process-wide serial for test temp directories. Shared helpers
/// used to name them by process id and wall-clock nanoseconds alone, so two
/// tests calling one helper in parallel could pick the same name under load
/// ("File exists").
#[cfg(test)]
pub(crate) fn test_dir_serial() -> u64 {
    static SERIAL: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    SERIAL.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

/// A file's bytes for a test's snapshot of a save folder. A lock file a
/// live host holds cannot be read on Windows, where file locks are
/// enforced on every reader; it holds no bytes, and is taken as empty.
#[cfg(test)]
pub(crate) fn snapshot_read(path: impl AsRef<std::path::Path>) -> Vec<u8> {
    let path = path.as_ref();
    match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(_) if cfg!(windows) && path.extension().is_some_and(|e| e == "lock") => Vec::new(),
        Err(e) => panic!("{}: {e}", path.display()),
    }
}
#[cfg(test)]
mod area_equipment_tests;

#[cfg(test)]
mod warp_network_host_tests;

#[cfg(test)]
mod event_placement_tests;

#[cfg(test)]
mod race_admission_tests;

#[cfg(test)]
mod ws_admission_tests;

#[cfg(test)]
mod job_momentum_tests;

#[cfg(test)]
mod job_trait_tests;

#[cfg(test)]
mod job_trait_extra_tests;

#[cfg(test)]
mod thf_toolkit_tests;

#[cfg(test)]
mod jab7_pack_tests;

#[cfg(test)]
mod jab8_pack_tests;

#[cfg(test)]
mod jab9_record_tests;

#[cfg(test)]
mod party_ability_admission_tests;

#[cfg(test)]
mod wave_b_record_tests;

#[cfg(test)]
mod dark_knight_record_tests;

#[cfg(test)]
mod ranger_record_tests;

#[cfg(test)]
mod beastmaster_record_tests;
#[cfg(test)]
mod dragoon_record_tests;
#[cfg(test)]
mod pet_record_tests;
#[cfg(test)]
mod samurai_record_tests;

#[cfg(test)]
mod summoner_record_tests;

#[cfg(test)]
mod puppetmaster_record_tests;

#[cfg(test)]
mod puppetmaster_effects_record_tests;

#[cfg(test)]
mod puppetmaster_triggers_record_tests;

#[cfg(test)]
mod puppetmaster_feedback_record_tests;

#[cfg(test)]
mod puppetmaster_circuits_record_tests;

#[cfg(test)]
mod puppetmaster_damage_record_tests;

#[cfg(test)]
mod puppetmaster_toolkit_record_tests;
#[cfg(test)]
mod puppetmaster_trial_source_record_tests;

#[cfg(test)]
mod puppetmaster_trial_instance_record_tests;

#[cfg(test)]
mod puppetmaster_trial_runtime_record_tests;

#[cfg(test)]
mod puppetmaster_trial_selected_travel_tests;

#[cfg(test)]
mod puppetmaster_trial_selected_retry_tests;

#[cfg(test)]
mod puppetmaster_master_actions_record_tests;

#[cfg(test)]
mod puppetmaster_stringing_record_tests;

#[cfg(test)]
mod puppetmaster_auxiliary_record_tests;

#[cfg(test)]
mod puppetmaster_gear_effects_record_tests;

#[cfg(test)]
mod ambient_record_tests;

#[cfg(test)]
mod bard_enfeebling_tests;
#[cfg(test)]
mod bard_hostile_tests;
#[cfg(test)]
mod bard_instance_tests;
#[cfg(test)]
mod bard_record_tests;
#[cfg(test)]
mod bard_sleep_tests;
#[cfg(test)]
mod mixed_native_record_tests;
#[cfg(test)]
mod native_recipient_record_tests;
#[cfg(test)]
mod portable_state_tests;

#[cfg(test)]
mod admitted_job_acceptance_tests;
#[cfg(test)]
mod puppetmaster_admission_acceptance_tests;
#[cfg(test)]
mod puppetmaster_attachment_phase_record_tests;
#[cfg(test)]
mod puppetmaster_band_record_tests;

#[cfg(test)]
mod zilart_arena_tests;
#[cfg(test)]
mod zilart_paradox_host_tests;
#[cfg(test)]
mod zone_line_passage_host_tests;

#[cfg(test)]
mod abyssea_host_tests;
#[cfg(test)]
mod account_bank_host_tests;
#[cfg(test)]
mod coalition_host_tests;
#[cfg(test)]
mod companion_gear_host_tests;
#[cfg(test)]
mod cop_bibiki_host_tests;
#[cfg(test)]
mod cop_chapter_eight_host_tests;
#[cfg(test)]
mod cop_chapter_five_host_tests;
#[cfg(test)]
mod cop_chapter_four_host_tests;
#[cfg(test)]
mod cop_chapter_three_host_tests;
#[cfg(test)]
mod cop_chapter_two_host_tests;
#[cfg(test)]
mod cop_chapters_six_seven_host_tests;
#[cfg(test)]
mod cop_head_wind_host_tests;
#[cfg(test)]
mod cop_host_tests;
#[cfg(test)]
mod cop_louverance_host_tests;
#[cfg(test)]
mod cop_paradox_host_tests;
#[cfg(test)]
mod cop_psoxja_host_tests;
#[cfg(test)]
mod cop_spire_host_tests;
#[cfg(test)]
mod cop_teleport_host_tests;
#[cfg(test)]
mod cop_three_paths_host_tests;
#[cfg(test)]
mod crafts_host_tests;
#[cfg(test)]
mod crystal_war_host_tests;
#[cfg(test)]
mod extras_host_tests;
#[cfg(test)]
mod fishing_host_tests;
#[cfg(test)]
mod maw_host_tests;
#[cfg(test)]
mod mission_progress_host_tests;
#[cfg(test)]
mod shadowreign_host_tests;
#[cfg(test)]
mod soa_host_tests;
#[cfg(test)]
mod story_host_tests;
#[cfg(test)]
mod toau_chapter_one_host_tests;
#[cfg(test)]
mod toau_chapter_two_host_tests;
#[cfg(test)]
mod toau_ferry_host_tests;
#[cfg(test)]
mod toau_finale_host_tests;
#[cfg(test)]
mod toau_mission_host_tests;
#[cfg(test)]
mod trust_host_tests;
#[cfg(test)]
mod trust_wipe_host_tests;
#[cfg(test)]
mod wings_la_vaule_host_tests;
#[cfg(test)]
mod wings_reentry_host_tests;
