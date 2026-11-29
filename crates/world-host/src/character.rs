//! Host-owned character persistence coordination; callers cannot supply shared stats.
use crate::{
    identity::Profile,
    journal::{Journal, Restart, Store},
    save::{SaveStore, Snapshot},
};

enum Mode {
    Fresh(Restart),
    Legacy(Journal),
    Committed(Journal),
}
pub(crate) struct Character {
    profile: Profile,
    store: Store,
    mode: Mode,
    /// re875: held while this character plays, so another character's
    /// Party window never writes this character's save meanwhile
    /// (`alter_egos::playing_lock`; best effort: `None` when another
    /// holder has it).
    playing: Option<std::sync::Arc<crate::journal::Lock>>,
}
/// The session lock when the journal's lock file exists (a character that
/// has never committed has no journal another session could write, and
/// entering never creates a file).
fn playing(store: &Store) -> Option<std::sync::Arc<crate::journal::Lock>> {
    let file = store.path().with_extension("journeys.lock");
    if !file.exists() {
        return None;
    }
    match crate::alter_egos::playing_lock(store.path(), false) {
        Ok(lock) => Some(std::sync::Arc::new(lock)),
        Err(error) => {
            log::warn!("character session lock: {error}");
            None
        }
    }
}
impl Character {
    pub(crate) fn profile(&self) -> &Profile {
        &self.profile
    }
    fn store(legacy: &SaveStore, profile: &Profile) -> Result<Store, String> {
        Store::new(
            legacy
                .path
                .parent()
                .ok_or("World save has no character directory")?,
            profile,
        )
    }
    pub fn fresh(
        legacy: &SaveStore,
        profile: &Profile,
        windurst_available: bool,
        windurst_charge_available: bool,
    ) -> Result<Self, String> {
        let store = Self::store(legacy, profile)?;
        let ticket = store.begin_restart()?;
        // Check the exact captured bytes, not only an earlier preflight read.
        // Later writes remain guarded by the ticket's byte-exact CAS.
        if !windurst_available && ticket.requires_windurst_capability() {
            return Err("Captured Horutoto history requires its complete catalog before fresh entry; preserve save".into());
        }
        if !windurst_charge_available && ticket.requires_windurst_charge_capability() {
            return Err("Captured Windurst orb history requires its complete catalog before fresh entry; preserve save".into());
        }
        Ok(Self {
            profile: profile.clone(),
            playing: playing(&store),
            store,
            mode: Mode::Fresh(ticket),
        })
    }
    pub fn continued(
        legacy: &SaveStore,
        profile: &Profile,
        allow_legacy: bool,
    ) -> Result<(Self, Snapshot), String> {
        Self::load(
            legacy,
            profile,
            allow_legacy,
            world_core::WorldSelection::ordinary(legacy.zone),
        )
    }
    pub fn continued_selected(
        legacy: &SaveStore,
        profile: &Profile,
        allow_legacy: bool,
        expected: world_core::WorldSelection,
    ) -> Result<(Self, Snapshot), String> {
        if expected == world_core::WorldSelection::ordinary(legacy.zone) {
            return Self::continued(legacy, profile, allow_legacy);
        }
        Self::load(legacy, profile, allow_legacy, expected)
    }
    fn load(
        legacy: &SaveStore,
        profile: &Profile,
        allow_legacy: bool,
        expected: world_core::WorldSelection,
    ) -> Result<(Self, Snapshot), String> {
        Self::load_holding(legacy, profile, allow_legacy, expected, None)
    }
    fn load_holding(
        legacy: &SaveStore,
        profile: &Profile,
        allow_legacy: bool,
        expected: world_core::WorldSelection,
        held: Option<std::sync::Arc<crate::journal::Lock>>,
    ) -> Result<(Self, Snapshot), String> {
        expected.validate()?;
        let store = Self::store(legacy, profile)?;
        let mode = match store.load()? {
            Some(journal) => Mode::Committed(journal),
            None if allow_legacy => Mode::Legacy(Journal::new(profile, legacy.read()?)?),
            None => return Err("Committed character journal is missing; legacy records cannot replace this session.".into()),
        };
        let saved = match &mode {
            Mode::Committed(j) | Mode::Legacy(j) => j.active(),
            _ => unreachable!(),
        };
        if saved.world_selection()? != expected || saved.zone != legacy.zone {
            return Err(format!(
                "Saved character is in world {:016x}; select that world before continuing.",
                saved.zone
            ));
        }
        Ok((
            Self {
                profile: profile.clone(),
                playing: held.or_else(|| playing(&store)),
                store,
                mode,
            },
            saved,
        ))
    }
    pub fn reload(&self, legacy: &SaveStore) -> Result<(Self, Snapshot), String> {
        Self::load_holding(
            legacy,
            &self.profile,
            !matches!(self.mode, Mode::Committed(_)),
            world_core::WorldSelection::ordinary(legacy.zone),
            self.playing.clone(),
        )
    }
    pub fn reload_selected(
        &self,
        legacy: &SaveStore,
        expected: world_core::WorldSelection,
    ) -> Result<(Self, Snapshot), String> {
        if expected == world_core::WorldSelection::ordinary(legacy.zone) {
            return self.reload(legacy);
        }
        Self::load_holding(
            legacy,
            &self.profile,
            !matches!(self.mode, Mode::Committed(_)),
            expected,
            self.playing.clone(),
        )
    }
    pub fn prepare_objective(
        &mut self,
        definition: Option<&world_core::area_objective::Definition>,
        snapshot: Snapshot,
    ) -> Result<Snapshot, String> {
        if snapshot.puppetmaster_instance.active() && definition.is_some() {
            return Err(
                "Active instances cannot prepare ordinary objective/loot/shop sidecars".into(),
            );
        }
        let Some(definition) = definition else {
            return Ok(snapshot.clone());
        };
        match &mut self.mode {
            Mode::Committed(journal) | Mode::Legacy(journal) => {
                journal.prepare_objective(snapshot.zone, definition)?;
                Ok(journal.active())
            }
            Mode::Fresh(_) => Ok(snapshot.clone()),
        }
    }
    pub(crate) fn saved_camera(&self) -> Option<crate::save::Camera> {
        match &self.mode {
            Mode::Committed(journal) | Mode::Legacy(journal) => {
                Some(crate::saved_camera(&(journal.active())))
            }
            Mode::Fresh(_) => None,
        }
    }
    pub(crate) fn prepare_bard_adoption(
        &self,
        snapshot: Snapshot,
        areas: &[world_core::area::Definition],
    ) -> Result<Option<Journal>, String> {
        self.journal_for(snapshot.clone())?
            .adopt_bard_from(snapshot.clone(), areas)
    }
    pub(crate) fn prepare_bard_tempo_adoption(
        &self,
        snapshot: Snapshot,
        areas: &[world_core::area::Definition],
    ) -> Result<Option<Journal>, String> {
        self.journal_for(snapshot.clone())?
            .adopt_bard_tempo_from(snapshot.clone(), areas)
    }
    pub(crate) fn prepare_puppetmaster_gear_effects_adoption(
        &self,
        snapshot: Snapshot,
        areas: &[world_core::area::Definition],
    ) -> Result<Option<Journal>, String> {
        self.journal_for(snapshot.clone())?
            .adopt_puppetmaster_gear_effects_from(snapshot.clone(), areas)
    }
    pub(crate) fn prepare_puppetmaster_auxiliary_adoption(
        &self,
        snapshot: Snapshot,
        areas: &[world_core::area::Definition],
    ) -> Result<Option<Journal>, String> {
        self.journal_for(snapshot.clone())?
            .adopt_puppetmaster_auxiliary_from(snapshot.clone(), areas)
    }
    pub(crate) fn prepare_puppetmaster_stringing_adoption(
        &self,
        snapshot: Snapshot,
        areas: &[world_core::area::Definition],
    ) -> Result<Option<Journal>, String> {
        self.journal_for(snapshot.clone())?
            .adopt_puppetmaster_stringing_from(snapshot.clone(), areas)
    }
    pub(crate) fn prepare_puppetmaster_trial_runtime_adoption(
        &self,
        snapshot: Snapshot,
        areas: &[world_core::area::Definition],
    ) -> Result<Option<Journal>, String> {
        self.journal_for(snapshot.clone())?
            .adopt_puppetmaster_trial_runtime_from(snapshot.clone(), areas)
    }
    pub(crate) fn prepare_puppetmaster_trial_source_adoption(
        &self,
        snapshot: Snapshot,
        areas: &[world_core::area::Definition],
    ) -> Result<Option<Journal>, String> {
        snapshot.validate_profile(&self.profile)?;
        match &self.mode {
            Mode::Committed(journal) | Mode::Legacy(journal) => {
                journal.adopt_puppetmaster_trial_source_from(snapshot.clone(), areas)
            }
            Mode::Fresh(_) => Journal::new(&self.profile, snapshot.clone())?
                .adopt_puppetmaster_trial_source_from(snapshot.clone(), areas),
        }
    }
    pub(crate) fn prepare_puppetmaster_toolkit_adoption(
        &self,
        snapshot: Snapshot,
        areas: &[world_core::area::Definition],
    ) -> Result<Option<Journal>, String> {
        snapshot.validate_profile(&self.profile)?;
        match &self.mode {
            Mode::Committed(journal) | Mode::Legacy(journal) => {
                journal.adopt_puppetmaster_toolkit_from(snapshot.clone(), areas)
            }
            Mode::Fresh(_) => Journal::new(&self.profile, snapshot.clone())?
                .adopt_puppetmaster_toolkit_from(snapshot.clone(), areas),
        }
    }
    pub(crate) fn prepare_puppetmaster_damage_adoption(
        &self,
        snapshot: Snapshot,
        areas: &[world_core::area::Definition],
    ) -> Result<Option<Journal>, String> {
        snapshot.validate_profile(&self.profile)?;
        match &self.mode {
            Mode::Committed(journal) | Mode::Legacy(journal) => {
                journal.adopt_puppetmaster_damage_from(snapshot.clone(), areas)
            }
            Mode::Fresh(_) => Journal::new(&self.profile, snapshot.clone())?
                .adopt_puppetmaster_damage_from(snapshot.clone(), areas),
        }
    }
    pub(crate) fn prepare_puppetmaster_circuits_adoption(
        &self,
        snapshot: Snapshot,
        areas: &[world_core::area::Definition],
    ) -> Result<Option<Journal>, String> {
        snapshot.validate_profile(&self.profile)?;
        match &self.mode {
            Mode::Committed(journal) | Mode::Legacy(journal) => {
                journal.adopt_puppetmaster_circuits_from(snapshot.clone(), areas)
            }
            Mode::Fresh(_) => Journal::new(&self.profile, snapshot.clone())?
                .adopt_puppetmaster_circuits_from(snapshot.clone(), areas),
        }
    }
    pub(crate) fn prepare_puppetmaster_feedback_adoption(
        &self,
        snapshot: Snapshot,
        areas: &[world_core::area::Definition],
    ) -> Result<Option<Journal>, String> {
        snapshot.validate_profile(&self.profile)?;
        match &self.mode {
            Mode::Committed(journal) | Mode::Legacy(journal) => {
                journal.adopt_puppetmaster_feedback_from(snapshot.clone(), areas)
            }
            Mode::Fresh(_) => Journal::new(&self.profile, snapshot.clone())?
                .adopt_puppetmaster_feedback_from(snapshot.clone(), areas),
        }
    }
    pub(crate) fn prepare_puppetmaster_triggers_adoption(
        &self,
        snapshot: Snapshot,
        areas: &[world_core::area::Definition],
    ) -> Result<Option<Journal>, String> {
        snapshot.validate_profile(&self.profile)?;
        match &self.mode {
            Mode::Committed(journal) | Mode::Legacy(journal) => {
                journal.adopt_puppetmaster_triggers_from(snapshot.clone(), areas)
            }
            Mode::Fresh(_) => Journal::new(&self.profile, snapshot.clone())?
                .adopt_puppetmaster_triggers_from(snapshot.clone(), areas),
        }
    }
    pub(crate) fn prepare_puppetmaster_mechanics_adoption(
        &self,
        snapshot: Snapshot,
        areas: &[world_core::area::Definition],
    ) -> Result<Option<Journal>, String> {
        snapshot.validate_profile(&self.profile)?;
        match &self.mode {
            Mode::Committed(journal) | Mode::Legacy(journal) => {
                journal.adopt_puppetmaster_mechanics_from(snapshot.clone(), areas)
            }
            Mode::Fresh(_) => Journal::new(&self.profile, snapshot.clone())?
                .adopt_puppetmaster_mechanics_from(snapshot.clone(), areas),
        }
    }
    pub(crate) fn prepare_party_ability_adoption(
        &self,
        snapshot: Snapshot,
        areas: &[world_core::area::Definition],
        ready: bool,
    ) -> Result<Option<Journal>, String> {
        snapshot.validate_profile(&self.profile)?;
        match &self.mode {
            Mode::Committed(journal) | Mode::Legacy(journal) => {
                journal.adopt_party_abilities_from(snapshot.clone(), areas, ready)
            }
            Mode::Fresh(_) => Journal::new(&self.profile, snapshot.clone())?
                .adopt_party_abilities_from(snapshot.clone(), areas, ready),
        }
    }
    pub(crate) fn prepare_weapon_skill_adoption(
        &self,
        snapshot: Snapshot,
        areas: &[world_core::area::Definition],
        ready: bool,
    ) -> Result<Option<Journal>, String> {
        snapshot.validate_profile(&self.profile)?;
        match &self.mode {
            Mode::Committed(journal) | Mode::Legacy(journal) => {
                journal.adopt_weapon_skills_from(snapshot.clone(), areas, ready)
            }
            Mode::Fresh(_) => Journal::new(&self.profile, snapshot.clone())?
                .adopt_weapon_skills_from(snapshot.clone(), areas, ready),
        }
    }
    pub(crate) fn presentation_checkpoint(&self) -> Option<crate::presentation::Capsule> {
        match &self.mode {
            Mode::Committed(journal) | Mode::Legacy(journal) => {
                journal.active_presentation().cloned()
            }
            Mode::Fresh(_) => None,
        }
    }
    pub fn save(&mut self, snapshot: Snapshot) -> Result<(), String> {
        self.save_presented(snapshot, None)
    }
    pub(crate) fn save_presented(
        &mut self,
        snapshot: Snapshot,
        payload: Option<Vec<u8>>,
    ) -> Result<(), String> {
        let candidate = match &self.mode {
            Mode::Committed(journal) => journal.checkpoint(snapshot.clone())?,
            _ => Journal::new(&self.profile, snapshot.clone())?,
        };
        let candidate = if let Some(payload) = payload {
            candidate.with_presentation(payload)?
        } else {
            candidate
        };
        self.commit(candidate)
    }
    pub fn prepare_loot(
        &mut self,
        definition: Option<&world_core::area_loot::Definition>,
        snapshot: Snapshot,
    ) -> Result<Snapshot, String> {
        if snapshot.puppetmaster_instance.active() && definition.is_some() {
            return Err(
                "Active instances cannot prepare ordinary objective/loot/shop sidecars".into(),
            );
        }
        let Some(definition) = definition else {
            return Ok(snapshot.clone());
        };
        match &mut self.mode {
            Mode::Committed(journal) | Mode::Legacy(journal) => {
                journal.prepare_loot(snapshot.zone, definition)?;
                Ok(journal.active())
            }
            Mode::Fresh(_) => Ok(snapshot.clone()),
        }
    }
    pub fn prepare_shop(
        &mut self,
        definition: Option<&world_core::area_shop::Definition>,
        snapshot: Snapshot,
    ) -> Result<Snapshot, String> {
        if snapshot.puppetmaster_instance.active() && definition.is_some() {
            return Err(
                "Active instances cannot prepare ordinary objective/loot/shop sidecars".into(),
            );
        }
        let Some(definition) = definition else {
            return Ok(snapshot.clone());
        };
        match &mut self.mode {
            Mode::Committed(journal) | Mode::Legacy(journal) => {
                journal.prepare_shop(snapshot.zone, definition)?;
                Ok(journal.active())
            }
            Mode::Fresh(_) => Ok(snapshot.clone()),
        }
    }
    pub fn arrival_at(
        &self,
        outgoing: Snapshot,
        world: Snapshot,
        pose: Option<([f32; 3], f32, f32)>,
        definition: Option<&world_core::area_objective::Definition>,
        loot_definition: Option<&world_core::area_loot::Definition>,
        shop_definition: Option<&world_core::area_shop::Definition>,
    ) -> Result<(Journal, Snapshot), String> {
        self.arrival_at_then(
            outgoing,
            world,
            pose,
            definition,
            loot_definition,
            shop_definition,
            |_| Ok(()),
        )
    }
    /// [`Self::arrival_at`], with a final world-side adjustment of the
    /// projected arrival (before the travel transaction is formed, so the one
    /// durable commit holds it). The journal still checks every character
    /// component against the departure.
    #[allow(clippy::too_many_arguments)]
    pub fn arrival_at_then(
        &self,
        outgoing: Snapshot,
        world: Snapshot,
        pose: Option<([f32; 3], f32, f32)>,
        definition: Option<&world_core::area_objective::Definition>,
        loot_definition: Option<&world_core::area_loot::Definition>,
        shop_definition: Option<&world_core::area_shop::Definition>,
        adjust: impl FnOnce(&mut Snapshot) -> Result<(), String>,
    ) -> Result<(Journal, Snapshot), String> {
        let mut journal = match &self.mode {
            Mode::Committed(j) | Mode::Legacy(j) => j.clone(),
            Mode::Fresh(_) => Journal::new(&self.profile, outgoing.clone())?,
        };
        if let Some(definition) = definition {
            journal.prepare_objective(world.zone, definition)?;
        }
        if let Some(definition) = loot_definition {
            journal.prepare_loot(world.zone, definition)?;
        }
        if let Some(definition) = shop_definition {
            journal.prepare_shop(world.zone, definition)?;
        }
        let mut incoming = journal.arrive(outgoing.clone(), world)?;
        if let Some((position, heading, yaw)) = pose {
            incoming.position = position;
            incoming.motion = Default::default();
            incoming.heading = heading;
            incoming.yaw = yaw;
        }
        adjust(&mut incoming)?;
        Ok((journal.travel(outgoing, incoming.clone())?, incoming))
    }
    fn journal_for(&self, outgoing: Snapshot) -> Result<Journal, String> {
        outgoing.validate_profile(&self.profile)?;
        match &self.mode {
            Mode::Committed(j) | Mode::Legacy(j) => Ok(j.clone()),
            Mode::Fresh(_) => Journal::new(&self.profile, outgoing.clone()),
        }
    }
    pub(crate) fn fresh_instance_arrival(
        &self,
        outgoing: Snapshot,
        base: Snapshot,
    ) -> Result<Snapshot, String> {
        self.journal_for(outgoing.clone())?
            .fresh_instance_arrival(outgoing.clone(), base.clone())
    }
    pub(crate) fn prepare_instance_entry(
        &self,
        outgoing: Snapshot,
        inside: Snapshot,
    ) -> Result<Journal, String> {
        self.journal_for(outgoing.clone())?
            .enter_instance(outgoing.clone(), inside.clone())
    }
    pub(crate) fn instance_return_anchor(&self) -> Result<Snapshot, String> {
        match &self.mode {
            Mode::Committed(j) | Mode::Legacy(j) => j.instance_return_anchor(),
            Mode::Fresh(_) => Err("An instance requires a saved ordinary return anchor".into()),
        }
    }
    pub(crate) fn prepare_instance_return(
        &self,
        inside: Snapshot,
        base: Snapshot,
    ) -> Result<(Journal, Snapshot), String> {
        let journal = self.journal_for(inside.clone())?;
        let incoming = journal.instance_arrival(inside.clone(), base.clone())?;
        Ok((
            journal.leave_instance(inside.clone(), incoming.clone())?,
            incoming,
        ))
    }
    pub fn commit(&mut self, candidate: Journal) -> Result<(), String> {
        let committed = match &self.mode {
            Mode::Fresh(ticket) => self.store.restart(ticket, &candidate)?,
            Mode::Legacy(_) => {
                let candidate = candidate.first_commit();
                self.store.commit(None, &candidate)?;
                candidate
            }
            Mode::Committed(previous) => {
                self.store.commit(Some(previous.revision()), &candidate)?;
                candidate
            }
        };
        self.mode = Mode::Committed(committed);
        // re875: the first commit created the lock file.
        if self.playing.is_none() {
            self.playing = playing(&self.store);
        }
        Ok(())
    }
    pub fn path(&self) -> &std::path::Path {
        self.store.path()
    }
}
