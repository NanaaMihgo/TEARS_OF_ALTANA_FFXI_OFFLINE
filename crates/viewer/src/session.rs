//! Character-entry presentation backed by the embedded host session.
use crate::play::KeyAction;
#[cfg(test)]
use std::path::Path;
use winit::keyboard::KeyCode;
use world_host::{
    identity::{Appearance, EntryView, Look},
    transport::Client,
};

enum Pending {
    Selection(world_host::transport::PendingSelection),
    Creation(world_host::transport::PendingEntry),
    Entry(world_host::transport::PendingEntry),
    Continue(world_host::transport::PendingLoad),
}
pub struct Session {
    entry: Client,
    draft: String,
    creating: bool,
    draft_appearance: Appearance,
    /// Face, hair and size of the draft; follows `draft_appearance`'s own
    /// head unless the owned creation screens choose another.
    draft_look: Look,
    /// Bodies whose every creation head the loaded world can present.
    head_bodies: Vec<world_core::appearance::BodyKey>,
    draft_job: Option<world_core::jobs::Job>,
    /// The creation nation (front end S2); `None` lets the host choose.
    draft_nation: Option<world_core::campaign::Campaign>,
    /// Create the roster character only: its start zone is another world,
    /// which the viewer loads before the first entry.
    defer_entry: bool,
    /// A character created for another start world, awaiting that load.
    created_elsewhere: Option<String>,
    alternate_available: bool,
    continued_camera: Option<world_host::save::Camera>,
    load_error: Option<String>,
    pending: Option<Pending>,
    entered: bool,
    /// Gate E1: the pending entry follows a creation, and the last entry
    /// that completed was one (a new character's first entry).
    entry_from_creation: bool,
    created_entry: bool,
}
impl std::ops::Deref for Session {
    type Target = EntryView;
    fn deref(&self) -> &EntryView {
        self.entry.entry()
    }
}
impl Session {
    #[cfg(test)]
    pub fn load(root: &Path) -> Self {
        Self::connected(Client::profile(root.to_path_buf()).expect("test profile worker"))
    }
    pub fn connected(entry: Client) -> Self {
        log::info!(
            "host character entry ready ({})",
            if entry.entry().profile.is_some() {
                "saved character"
            } else {
                "create character"
            }
        );
        Self {
            entry,
            draft: String::new(),
            creating: false,
            draft_appearance: Appearance::Default,
            draft_look: Appearance::Default.implied_look(),
            head_bodies: Vec::new(),
            draft_job: Some(world_core::jobs::Job::Warrior),
            draft_nation: None,
            defer_entry: false,
            created_elsewhere: None,
            alternate_available: false,
            continued_camera: None,
            load_error: None,
            pending: None,
            entered: false,
            entry_from_creation: false,
            created_entry: false,
        }
    }
    pub fn selecting(&self) -> bool {
        matches!(self.pending, Some(Pending::Selection(_)))
    }
    pub fn pending(&self) -> bool {
        self.pending.is_some()
    }
    pub fn pending_label(&self) -> Option<&'static str> {
        self.pending.as_ref().map(|pending| match pending {
            Pending::Selection(_) => "Selecting character… please wait.",
            Pending::Creation(_) => "Creating character… please wait.",
            Pending::Entry(_) => "Entering world… please wait.",
            Pending::Continue(_) => "Continuing journey… please wait.",
        })
    }
    pub fn poll_entry(&mut self) {
        let Some(pending) = &mut self.pending else {
            return;
        };
        let result = match pending {
            Pending::Selection(request) => request.poll(&mut self.entry).map(|r| r.map(|()| None)),
            Pending::Creation(request) | Pending::Entry(request) => {
                request.poll(&mut self.entry).map(|r| r.map(|()| None))
            }
            Pending::Continue(request) => request.poll(&mut self.entry).map(|r| r.map(Some)),
        };
        let Some(result) = result else {
            return;
        };
        let previous = self.pending.take().unwrap();
        match result {
            Err(error) => {
                self.entry_from_creation = false;
                self.load_error = Some(format!("Character request failed: {error}"));
            }
            Ok(camera) => {
                if matches!(previous, Pending::Creation(_)) {
                    // Creation is durably confirmed. Never repeat it if the separate entry fails.
                    self.creating = false;
                    let name = std::mem::take(&mut self.draft);
                    if std::mem::take(&mut self.defer_entry) {
                        // The start zone is another world: the viewer loads it
                        // and enters this character there.
                        self.created_elsewhere = Some(name);
                        return;
                    }
                    match self
                        .entry
                        .begin_enter(String::new(), Appearance::Default, None)
                    {
                        Ok(request) => {
                            self.pending = Some(Pending::Entry(request));
                            self.entry_from_creation = true;
                        }
                        Err(error) => self.load_error = Some(format!("Entry failed: {error}")),
                    }
                } else if matches!(previous, Pending::Entry(_) | Pending::Continue(_)) {
                    self.continued_camera = camera;
                    self.entered = self.playing;
                    self.created_entry = self.playing
                        && matches!(previous, Pending::Entry(_))
                        && std::mem::take(&mut self.entry_from_creation);
                }
            }
        }
    }
    pub fn sync_presentation(
        &mut self,
        state: &mut crate::play::PlayState,
    ) -> Result<bool, String> {
        if !std::mem::take(&mut self.entered) {
            return Ok(false);
        }
        state.entered(&self.entry, self.continued_camera.take())?;
        Ok(true)
    }
    pub fn key_and_wait(
        &mut self,
        key: Option<KeyCode>,
        repeat: bool,
        text: Option<&str>,
    ) -> KeyAction {
        let action = self.key(key, repeat, text);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(61);
        while self.pending() {
            self.poll_entry();
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        action
    }
    /// Gate E1: true once after a newly created character's first entry
    /// completed (not for Continue or for entering an existing character).
    pub fn take_created_entry(&mut self) -> bool {
        std::mem::take(&mut self.created_entry)
    }
    pub fn name(&self) -> Option<&str> {
        self.entry.entry().profile.as_ref().map(|p| p.name.as_str())
    }
    pub fn creating(&self) -> bool {
        self.creating
    }
    /// Native regression fixture for pre-career saves. No creation key exposes this.
    pub(crate) fn diagnostic_training_start(&mut self) {
        self.draft_job = None;
    }
    pub fn configure_appearances(&mut self, alternate: bool) {
        self.alternate_available = alternate;
    }
    /// Bodies whose sixteen creation heads the loaded world can present.
    pub fn configure_heads(&mut self, bodies: Vec<world_core::appearance::BodyKey>) {
        self.head_bodies = bodies;
    }
    pub fn head_bodies(&self) -> &[world_core::appearance::BodyKey] {
        &self.head_bodies
    }
    fn look_available(&self, appearance: Appearance, look: Look) -> bool {
        look.same_head(appearance.implied_look()) || self.head_bodies.contains(&appearance.body())
    }
    pub fn presentation_capabilities(
        &self,
    ) -> Option<&world_core::appearance::PresentationCapabilities> {
        self.entry.presentation_capabilities()
    }
    fn appearance_choices(&self) -> Vec<Appearance> {
        Appearance::ALL
            .into_iter()
            .filter(|appearance| {
                if appearance.stat_race() != world_core::attributes::Race::Hume
                    && self.entry.race_readiness().is_none_or(|ready| {
                        self.presentation_capabilities().is_none_or(|caps| {
                            ready.require(caps.scene(), appearance.stat_race()).is_err()
                        })
                    })
                {
                    return false;
                }
                self.presentation_capabilities().map_or_else(
                    || {
                        *appearance == Appearance::Default
                            || (*appearance == Appearance::Alternate && self.alternate_available)
                    },
                    |caps| caps.supports(*appearance),
                )
            })
            .collect()
    }
    /// Front end S2f: the owned creation screens choose from these and set
    /// the draft directly; the name is still typed into the session.
    pub fn creation_choices(&self) -> Vec<Appearance> {
        self.appearance_choices()
    }
    pub fn draft_name(&self) -> &str {
        &self.draft
    }
    /// The draft name of a creation carried into another world (the start
    /// zone of the character's nation), where it was not typed.
    pub fn set_creation_name(&mut self, name: String) {
        self.draft = name;
    }
    /// The owned creation screens' complete draft: body, face, hair, size
    /// and job.
    pub fn set_creation_look(
        &mut self,
        appearance: Appearance,
        look: Look,
        job: world_core::jobs::Job,
    ) {
        self.draft_appearance = appearance.body().appearance(look);
        self.draft_look = look;
        self.draft_job = Some(job);
    }
    /// The owned creation screens' nation. `defer_entry` creates the roster
    /// character without entering when its start zone is another world.
    pub fn set_creation_nation(
        &mut self,
        nation: world_core::campaign::Campaign,
        defer_entry: bool,
    ) {
        self.draft_nation = Some(nation);
        self.defer_entry = defer_entry;
    }
    /// The character just created for another start world, once.
    pub fn take_created_elsewhere(&mut self) -> Option<String> {
        self.created_elsewhere.take()
    }
    /// The owned creation preview: show an offered appearance while the
    /// draft is still being chosen (a New Character from the roster, or a
    /// first character). Ignored once a character is playing.
    pub fn preview_creation(&mut self, appearance: Appearance, look: Look) {
        let appearance = appearance.body().appearance(look);
        if !self.playing
            && (self.creating || self.profile.is_none())
            && self.appearance_choices().contains(&appearance)
            && self.look_available(appearance, look)
        {
            self.draft_appearance = appearance;
            self.draft_look = look;
        }
    }
    pub fn creation_error(&self) -> Option<String> {
        self.load_error.clone().or_else(|| self.error.clone())
    }
    pub fn appearance(&self) -> Appearance {
        if self.creating {
            self.draft_appearance
        } else {
            self.profile
                .as_ref()
                .map_or(self.draft_appearance, |p| p.appearance)
        }
    }
    pub fn look(&self) -> Look {
        if self.creating {
            self.draft_look
        } else {
            self.profile.as_ref().map_or(self.draft_look, |p| p.look)
        }
    }
    pub fn validate_appearance(&self) -> Result<(), String> {
        if !self.appearance_choices().contains(&self.appearance())
            || !self.look_available(self.appearance(), self.look())
        {
            Err("This character's appearance is unavailable in this bundle.".into())
        } else {
            Ok(())
        }
    }
    pub fn head(&self) -> asset_cache::character::HumeHead {
        match self.appearance() {
            Appearance::Default
            | Appearance::HumeFemale
            | Appearance::ElvaanMale
            | Appearance::ElvaanFemale
            | Appearance::TarutaruMale
            | Appearance::TarutaruFemale
            | Appearance::Mithra
            | Appearance::Galka => asset_cache::character::HumeHead::Default,
            Appearance::Alternate => asset_cache::character::HumeHead::Alternate,
        }
    }
    pub fn lines(&self) -> Vec<String> {
        if let Some(label) = self.pending_label() {
            return vec![
                label.into(),
                if self.selecting() {
                    "Controls return after selection is confirmed.".into()
                } else {
                    "Controls return after confirmation.".into()
                },
            ];
        }
        let mut lines = if self.creating {
            vec![
                "Create Another Character".into(),
                format!("Name: {}_", self.draft),
                "Enter Create and Start Fresh | Esc Cancel".into(),
                "Type a name (1 to 24 letters) | Backspace Edit".into(),
            ]
        } else if let Some(profile) = &self.profile {
            let mut lines = vec![
                "Select Character".into(),
                format!("{} | {}", profile.name, profile.label()),
                "F9 Continue saved journey".into(),
                format!(
                    "Enter Fresh {} | N New | Esc Exit",
                    profile.starting_job.map_or("training", |job| job.label())
                ),
                "Up/Down Select | PgUp/PgDn More".into(),
            ];
            lines.extend(self.profiles.iter().map(|p| {
                format!(
                    "{} {} | {}",
                    if p == profile { ">" } else { " " },
                    p.name,
                    p.label()
                )
            }));
            lines
        } else {
            vec![
                "Create Character".into(),
                format!("Name: {}_", self.draft),
                "Enter Create and Enter World | Esc Exit".into(),
                "Type a name (1 to 24 letters) | Backspace Edit".into(),
            ]
        };
        if self.creating || self.profile.is_none() {
            lines.insert(
                2,
                format!(
                    "Starting job: {} | Up/Down change",
                    self.draft_job
                        .map_or("Legacy training fixture", |job| job.label())
                ),
            );
            lines.push("Cure/Stone scrolls included; K opens character and magic.".into());
            if self.draft_job.is_some() {
                lines.push(
                    "I opens inventory to inspect/equip your starter weapon; melee builds TP."
                        .into(),
                );
            }
            lines.insert(
                2,
                format!(
                    "Body: {}{}",
                    self.appearance().label(),
                    if self.appearance_choices().len() > 1 {
                        " | Left/Right change"
                    } else {
                        ""
                    }
                ),
            );
        }
        if let Err(error) = self.validate_appearance() {
            if self.load_error.as_ref() != Some(&error) {
                lines.push(error);
            }
        }
        if let Some(error) = &self.error {
            lines.push(error.clone());
        }
        if let Some(error) = &self.load_error {
            lines.push(error.clone());
        }
        if !self.entry.online() {
            lines.push("Host connection unavailable. Esc Exit".into());
        }
        lines
    }
    /// Front-end selection of any roster row through the host (the same
    /// admission-checked operation as Up/Down on the entry panel).
    pub fn begin_select(&mut self, index: usize) -> Result<(), String> {
        if self.pending() || self.playing || self.creating {
            return Err("Character entry is busy.".into());
        }
        let request = self.entry.begin_select_character(index)?;
        self.load_error = None;
        self.pending = Some(Pending::Selection(request));
        Ok(())
    }
    /// The latest entry failure, if any (front-end autopilot reporting).
    pub fn failure(&self) -> Option<String> {
        self.load_error
            .clone()
            .or_else(|| self.error.clone())
            .or_else(|| self.validate_appearance().err())
    }
    pub fn take_continued_camera(&mut self) -> Option<world_host::save::Camera> {
        self.continued_camera.take()
    }
    pub fn report_load_error(&mut self, error: String) {
        log::error!("the area did not load: {error}");
        self.load_error = Some(format!("Continue failed: {error}"));
    }
    /// Menu input is consumed before held movement, save or dialogue keys.
    pub fn key(&mut self, key: Option<KeyCode>, repeat: bool, text: Option<&str>) -> KeyAction {
        if self.pending() {
            return KeyAction::Handled;
        }
        if self.playing {
            return KeyAction::Ignored;
        }
        if !repeat {
            self.load_error = None;
        }
        if !repeat
            && !self.creating
            && matches!(key, Some(KeyCode::Enter | KeyCode::F9))
            && self.validate_appearance().is_err()
        {
            self.load_error =
                Some("This character's appearance is unavailable in this bundle.".into());
            return KeyAction::Handled;
        }
        match key {
            Some(KeyCode::Escape) if !repeat && self.creating => {
                self.creating = false;
                self.draft.clear();
                self.draft_appearance = Appearance::Default;
                self.draft_look = Appearance::Default.implied_look();
                self.draft_job = Some(world_core::jobs::Job::Warrior);
                let _ = self.entry.clear_error();
            }
            Some(KeyCode::Escape) if !repeat => return KeyAction::Exit,
            Some(KeyCode::KeyN) if !repeat && !self.creating && self.profile.is_some() => {
                self.creating = true;
                self.draft.clear();
                self.draft_appearance = Appearance::Default;
                self.draft_look = Appearance::Default.implied_look();
                self.draft_job = Some(world_core::jobs::Job::Warrior);
                let _ = self.entry.clear_error();
            }
            Some(KeyCode::ArrowLeft | KeyCode::ArrowRight)
                if self.creating || self.profile.is_none() =>
            {
                if !repeat {
                    let choices = self.appearance_choices();
                    if !choices.is_empty() {
                        let current = choices
                            .iter()
                            .position(|a| *a == self.draft_appearance)
                            .unwrap_or(0);
                        let next = if key == Some(KeyCode::ArrowLeft) {
                            (current + choices.len() - 1) % choices.len()
                        } else {
                            (current + 1) % choices.len()
                        };
                        self.draft_appearance = choices[next];
                        self.draft_look = choices[next].implied_look();
                    }
                }
            }
            Some(KeyCode::ArrowUp | KeyCode::ArrowDown)
                if self.creating || self.profile.is_none() =>
            {
                if !repeat {
                    let jobs = world_core::jobs::Job::ALL;
                    let index = self.draft_job.map_or(0, |job| job as usize - 1);
                    let next = if key == Some(KeyCode::ArrowUp) {
                        (index + jobs.len() - 1) % jobs.len()
                    } else {
                        (index + 1) % jobs.len()
                    };
                    self.draft_job = Some(jobs[next]);
                }
            }
            Some(KeyCode::ArrowUp | KeyCode::ArrowDown)
                if !repeat && !self.creating && self.profile.is_some() =>
            {
                let current = self
                    .profiles
                    .iter()
                    .position(|p| Some(p) == self.profile.as_ref())
                    .unwrap_or(0);
                let index = if key == Some(KeyCode::ArrowUp) {
                    current.saturating_sub(1)
                } else {
                    (current + 1).min(self.profiles.len().saturating_sub(1))
                };
                if index != current {
                    match self.entry.begin_select_character(index) {
                        Ok(request) => self.pending = Some(Pending::Selection(request)),
                        Err(error) => self.load_error = Some(format!("Selection failed: {error}")),
                    }
                }
            }
            Some(KeyCode::Enter) if !repeat => {
                if let Err(error) = self.validate_appearance() {
                    self.load_error = Some(error);
                    return KeyAction::Handled;
                }
                // A first character whose start zone is another world is
                // created on the roster only; the viewer enters it there.
                let result = if self.creating || (self.defer_entry && self.profile.is_none()) {
                    self.entry
                        .begin_create_character_with_nation(
                            self.draft.clone(),
                            self.draft_appearance,
                            self.draft_look,
                            self.draft_job,
                            self.draft_nation,
                        )
                        .map(Pending::Creation)
                } else {
                    self.entry
                        .begin_enter_with_nation(
                            self.draft.clone(),
                            self.draft_appearance,
                            self.draft_look,
                            self.draft_job,
                            self.draft_nation,
                        )
                        .map(Pending::Entry)
                };
                // Gate E1: entering without a profile creates the first
                // character, so that entry is a new character's too.
                let first_character = !self.creating && self.profile.is_none();
                match result {
                    Ok(request) => {
                        self.pending = Some(request);
                        self.entry_from_creation = first_character;
                    }
                    Err(error) => self.load_error = Some(format!("Entry failed: {error}")),
                }
            }
            Some(KeyCode::F9) if !repeat && !self.creating && self.profile.is_some() => {
                match self.entry.begin_continue() {
                    Ok(request) => self.pending = Some(Pending::Continue(request)),
                    Err(error) => self.load_error = Some(format!("Continue failed: {error}")),
                }
            }
            Some(KeyCode::Enter | KeyCode::Escape | KeyCode::F9) => {}
            Some(KeyCode::Backspace) if self.creating || self.profile.is_none() => {
                self.draft.pop();
                let _ = self.entry.clear_error();
            }
            _ if self.creating || self.profile.is_none() => {
                if let Some(text) = text {
                    let before = self.draft.len();
                    for c in text.chars().filter(|c| c.is_ascii_alphabetic()) {
                        if self.draft.len() < 24 {
                            self.draft.push(c);
                        }
                    }
                    if self.draft.len() != before {
                        let _ = self.entry.clear_error();
                    }
                }
            }
            _ => {}
        }
        KeyAction::Handled
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    fn root() -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "ffxi-profile-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&root).unwrap();
        root
    }
    #[test]
    fn elvaan_creation_choices_require_gameplay_readiness_in_addition_to_render_caps() {
        use world_core::appearance::{
            assembly_for, calibration_identity, AvatarDescriptor, PresentationCapabilities,
            REQUIRED_FEATURES,
        };
        let descriptors = Appearance::LEGACY_CALIBRATED
            .into_iter()
            .map(|appearance| {
                AvatarDescriptor::verified(
                    appearance,
                    assembly_for(appearance).unwrap_or(1),
                    calibration_identity(appearance),
                    REQUIRED_FEATURES,
                )
                .unwrap()
            })
            .collect();
        let caps = PresentationCapabilities::new(42, descriptors).unwrap();
        assert!(caps.supports(Appearance::ElvaanMale));
        assert!(caps.supports(Appearance::ElvaanFemale));
        let path = root();
        let mut session =
            Session::connected(Client::profile_presented(path.clone(), caps).unwrap());
        session.key_and_wait(Some(KeyCode::ArrowRight), false, None);
        assert_eq!(session.appearance(), Appearance::Alternate);
        session.key_and_wait(Some(KeyCode::ArrowRight), false, None);
        assert_eq!(session.appearance(), Appearance::HumeFemale);
        session.key_and_wait(Some(KeyCode::ArrowRight), false, None);
        assert_eq!(session.appearance(), Appearance::Default);
        assert_eq!(
            session.appearance_choices(),
            vec![
                Appearance::Default,
                Appearance::Alternate,
                Appearance::HumeFemale
            ]
        );
        std::fs::remove_dir_all(path).unwrap();
    }
    #[test]
    fn body_creation_cycles_checked_pairs_and_restart_cannot_override_or_fallback() {
        use world_core::appearance::{
            calibration_identity, AvatarDescriptor, PresentationCapabilities, HUME_FEMALE_ASSEMBLY,
            REQUIRED_FEATURES,
        };
        let descriptors = [
            Appearance::Default,
            Appearance::Alternate,
            Appearance::HumeFemale,
        ]
        .into_iter()
        .map(|appearance| {
            AvatarDescriptor::verified(
                appearance,
                if appearance.is_legacy() {
                    0x48aec8257a94ba47
                } else {
                    HUME_FEMALE_ASSEMBLY
                },
                calibration_identity(appearance),
                REQUIRED_FEATURES,
            )
            .unwrap()
        })
        .collect();
        let caps = PresentationCapabilities::new(42, descriptors).unwrap();
        let root = root();
        let mut menu =
            Session::connected(Client::profile_presented(root.clone(), caps.clone()).unwrap());
        menu.key_and_wait(Some(KeyCode::ArrowRight), false, None);
        assert_eq!(menu.appearance(), Appearance::Alternate);
        menu.key_and_wait(Some(KeyCode::ArrowRight), false, None);
        assert_eq!(menu.appearance(), Appearance::HumeFemale);
        menu.key_and_wait(Some(KeyCode::ArrowRight), true, None);
        assert_eq!(menu.appearance(), Appearance::HumeFemale);
        assert!(menu
            .lines()
            .iter()
            .any(|line| line.contains("Hume female / A")));
        menu.key_and_wait(None, false, Some("BodyKeeper"));
        menu.key_and_wait(Some(KeyCode::Enter), false, None);
        assert!(menu.playing);
        assert_eq!(
            menu.profile.as_ref().unwrap().appearance,
            Appearance::HumeFemale
        );
        let identity = menu.profile.as_ref().unwrap().identity();
        drop(menu);
        let original = std::fs::read(root.join("character.profile")).unwrap();
        assert_eq!(original.len(), 96);
        let mut unavailable = Session::load(&root);
        assert_eq!(unavailable.appearance(), Appearance::HumeFemale);
        assert!(unavailable.validate_appearance().is_err());
        for key in [KeyCode::Enter, KeyCode::F9] {
            unavailable.key_and_wait(Some(key), false, None);
            assert!(!unavailable.playing && !unavailable.pending());
            assert_eq!(
                std::fs::read(root.join("character.profile")).unwrap(),
                original
            );
        }
        drop(unavailable);
        let mut restarted =
            Session::connected(Client::profile_presented(root.clone(), caps).unwrap());
        assert_eq!(restarted.profile.as_ref().unwrap().identity(), identity);
        assert_eq!(restarted.draft_appearance, Appearance::Default);
        restarted.key_and_wait(Some(KeyCode::Enter), false, None);
        assert!(restarted.playing);
        assert_eq!(restarted.appearance(), Appearance::HumeFemale);
        assert_eq!(
            std::fs::read(root.join("character.profile")).unwrap(),
            original
        );
        drop(restarted);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn pending_creation_retains_editor_then_confirms_creation_before_separate_entry() {
        let root = root();
        let mut first = Session::load(&root);
        first.key_and_wait(None, false, Some("Explorer"));
        first.key_and_wait(Some(KeyCode::Enter), false, None);
        drop(first);
        let mut menu = Session::load(&root);
        menu.key(Some(KeyCode::KeyN), false, None);
        menu.key(None, false, Some("Adventurer"));
        menu.key(Some(KeyCode::Enter), false, None);
        assert!(menu.pending() && menu.creating() && !menu.playing);
        assert_eq!(menu.name(), Some("Explorer"));
        assert_eq!(menu.draft, "Adventurer");
        assert!(menu.lines()[0].contains("Creating character"));
        for key in [
            KeyCode::Enter,
            KeyCode::F9,
            KeyCode::Escape,
            KeyCode::KeyN,
            KeyCode::Backspace,
            KeyCode::ArrowDown,
        ] {
            assert_eq!(menu.key(Some(key), false, Some("leak")), KeyAction::Handled);
        }
        assert_eq!(menu.draft, "Adventurer");
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
        while matches!(menu.pending, Some(Pending::Creation(_))) {
            menu.poll_entry();
            assert!(std::time::Instant::now() < deadline);
            std::thread::yield_now();
        }
        assert!(matches!(menu.pending, Some(Pending::Entry(_))));
        assert!(!menu.creating() && menu.draft.is_empty() && !menu.playing);
        assert_eq!(menu.name(), Some("Adventurer"));
        assert!(menu.lines()[0].contains("Entering world"));
        assert_eq!(menu.profiles.len(), 2);
        menu.key_and_wait(Some(KeyCode::Enter), false, None);
        assert!(menu.playing && !menu.pending());
        drop(menu);
        let restarted = Session::load(&root);
        assert_eq!(restarted.name(), Some("Adventurer"));
        assert_eq!(restarted.profiles.len(), 2);
        drop(restarted);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn nation_in_another_start_world_is_created_on_the_roster_without_entry() {
        use world_core::campaign::Campaign;
        let root = root();
        let mut session = Session::load(&root);
        session.set_creation_nation(Campaign::Bastok, true);
        session.key_and_wait(None, false, Some("Miner"));
        session.key_and_wait(Some(KeyCode::Enter), false, None);
        assert!(!session.playing, "entered in the wrong world");
        assert_eq!(session.take_created_elsewhere().as_deref(), Some("Miner"));
        assert_eq!(session.take_created_elsewhere(), None);
        assert_eq!(
            session
                .profile
                .as_ref()
                .map(|p| (p.name.as_str(), p.nation)),
            Some(("Miner", Campaign::Bastok))
        );
        // A roster creation in its own start world enters as before.
        session.key_and_wait(Some(KeyCode::KeyN), false, None);
        session.set_creation_nation(Campaign::Windurst, false);
        session.key_and_wait(None, false, Some("Woods"));
        session.key_and_wait(Some(KeyCode::Enter), false, None);
        assert_eq!(session.take_created_elsewhere(), None);
        assert_eq!(
            session
                .profile
                .as_ref()
                .map(|p| (p.name.as_str(), p.nation)),
            Some(("Woods", Campaign::Windurst))
        );
        drop(session);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn creation_job_choice_wraps_ignores_repeats_and_survives_roster_restart() {
        use world_core::jobs::Job;
        let root = root();
        let mut session = Session::load(&root);
        assert_eq!(session.draft_job, Some(Job::Warrior));
        session.key_and_wait(Some(KeyCode::ArrowUp), false, None);
        assert_eq!(session.draft_job, Some(Job::Thief));
        session.key_and_wait(Some(KeyCode::ArrowDown), true, None);
        assert_eq!(session.draft_job, Some(Job::Thief));
        session.key_and_wait(Some(KeyCode::ArrowDown), false, None);
        assert_eq!(session.draft_job, Some(Job::Warrior));
        for _ in 0..2 {
            session.key_and_wait(Some(KeyCode::ArrowDown), false, None);
        }
        assert_eq!(session.draft_job, Some(Job::WhiteMage));
        assert!(session
            .lines()
            .iter()
            .take(5)
            .any(|line| line.contains("Starting job: White Mage")));
        session.key_and_wait(None, false, Some("Explorer"));
        session.key_and_wait(Some(KeyCode::Enter), false, None);
        assert_eq!(
            session.profile.as_ref().unwrap().starting_job,
            Some(Job::WhiteMage)
        );
        drop(session);
        let original = std::fs::read(root.join("character.profile")).unwrap();
        let mut session = Session::load(&root);
        session.key_and_wait(Some(KeyCode::KeyN), false, None);
        assert_eq!(session.draft_job, Some(Job::Warrior));
        session.key_and_wait(Some(KeyCode::ArrowDown), false, None);
        session.key_and_wait(Some(KeyCode::Escape), false, None);
        assert_eq!(
            session.profile.as_ref().unwrap().starting_job,
            Some(Job::WhiteMage)
        );
        session.key_and_wait(Some(KeyCode::KeyN), false, None);
        session.key_and_wait(Some(KeyCode::ArrowDown), false, None);
        session.key_and_wait(None, false, Some("Adventurer"));
        session.key_and_wait(Some(KeyCode::Enter), false, None);
        assert_eq!(
            session.profile.as_ref().unwrap().starting_job,
            Some(Job::Monk)
        );
        drop(session);
        let session = Session::load(&root);
        assert_eq!(
            session.profile.as_ref().unwrap().starting_job,
            Some(Job::Monk)
        );
        assert_eq!(session.profiles[0].starting_job, Some(Job::WhiteMage));
        assert_eq!(
            std::fs::read(root.join("character.profile")).unwrap(),
            original
        );
        drop(session);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn appearance_creation_repeat_cancel_and_restart_keep_immutable_choice() {
        let root = root();
        let mut session = Session::load(&root);
        session.configure_appearances(true);
        session.key_and_wait(Some(KeyCode::ArrowRight), true, None);
        assert_eq!(session.appearance(), Appearance::Default);
        session.key_and_wait(Some(KeyCode::ArrowRight), false, None);
        assert_eq!(session.appearance(), Appearance::Alternate);
        session.key_and_wait(Some(KeyCode::Enter), false, None);
        assert!(!session.playing);
        assert_eq!(session.appearance(), Appearance::Alternate);
        session.key_and_wait(None, false, Some("Explorer"));
        session.key_and_wait(Some(KeyCode::Enter), false, None);
        assert!(session.playing);
        assert_eq!(
            session.profile.as_ref().unwrap().appearance,
            Appearance::Alternate
        );
        drop(session);
        let original = std::fs::read(root.join("character.profile")).unwrap();
        let mut session = Session::load(&root);
        session.configure_appearances(true);
        session.key_and_wait(Some(KeyCode::ArrowLeft), false, None);
        assert_eq!(session.appearance(), Appearance::Alternate);
        session.key_and_wait(Some(KeyCode::KeyN), false, None);
        assert_eq!(session.appearance(), Appearance::Default);
        session.key_and_wait(Some(KeyCode::ArrowRight), false, None);
        session.key_and_wait(Some(KeyCode::Escape), false, None);
        assert_eq!(session.appearance(), Appearance::Alternate);
        session.key_and_wait(Some(KeyCode::KeyN), false, None);
        assert_eq!(session.appearance(), Appearance::Default);
        session.key_and_wait(Some(KeyCode::Escape), false, None);
        session.configure_appearances(false);
        session.key_and_wait(Some(KeyCode::Enter), false, None);
        assert!(!session.playing);
        session.configure_appearances(true);
        session.key_and_wait(Some(KeyCode::Enter), false, None);
        assert!(session.playing);
        assert_eq!(
            std::fs::read(root.join("character.profile")).unwrap(),
            original
        );
        drop(session);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn unavailable_saved_appearance_rejects_entry_without_changing_identity() {
        let root = root();
        let mut entry = world_host::identity::CharacterEntry::load(&root);
        entry
            .enter_with_appearance("Explorer".into(), Appearance::Alternate)
            .unwrap();
        drop(entry);
        let original = std::fs::read(root.join("character.profile")).unwrap();
        let mut session = Session::load(&root);
        for key in [KeyCode::Enter, KeyCode::F9] {
            session.key_and_wait(Some(key), false, None);
            assert!(!session.playing);
            assert_eq!(
                session.profile.as_ref().unwrap().appearance,
                Appearance::Alternate
            );
            assert!(session
                .lines()
                .iter()
                .any(|line| line.contains("appearance is unavailable")));
            assert_eq!(
                std::fs::read(root.join("character.profile")).unwrap(),
                original
            );
        }
        drop(session);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn entry_persists_identity_and_repeat_cannot_submit() {
        let root = root();
        let mut s = Session::load(&root);
        assert!(!s.playing);
        assert!(s.name().is_none());
        assert_eq!(
            s.key_and_wait(Some(KeyCode::Enter), false, None),
            KeyAction::Handled
        );
        assert!(!s.playing);
        s.key_and_wait(Some(KeyCode::KeyW), false, Some("Wanderer7\n"));
        assert_eq!(s.draft, "Wanderer");
        s.key_and_wait(Some(KeyCode::Backspace), true, None);
        assert_eq!(s.draft, "Wandere");
        s.key_and_wait(None, false, Some("r"));
        s.key_and_wait(Some(KeyCode::Enter), true, None);
        assert!(!s.playing);
        assert!(!root.join("character.profile").exists());
        s.key_and_wait(Some(KeyCode::Enter), false, None);
        assert!(s.playing);
        assert_eq!(s.name(), Some("Wanderer"));
        let original = std::fs::read(root.join("character.profile")).unwrap();
        let mut restarted = Session::load(&root);
        assert!(!restarted.playing);
        assert_eq!(restarted.name(), s.name());
        restarted.key_and_wait(Some(KeyCode::KeyF), false, Some("Other"));
        assert_eq!(restarted.name(), s.name());
        assert_eq!(
            restarted.key_and_wait(Some(KeyCode::Escape), false, None),
            KeyAction::Exit
        );
        restarted.key_and_wait(Some(KeyCode::Enter), false, None);
        assert!(restarted.playing);
        assert_eq!(
            std::fs::read(root.join("character.profile")).unwrap(),
            original
        );
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn corrupt_profile_is_retained_until_explicit_valid_creation() {
        let root = root();
        let path = root.join("character.profile");
        std::fs::write(&path, b"broken").unwrap();
        let mut s = Session::load(&root);
        assert!(s.lines().last().unwrap().contains("replace"));
        s.key_and_wait(Some(KeyCode::Enter), false, None);
        assert!(!s.playing);
        assert_eq!(std::fs::read(&path).unwrap(), b"broken");
        s.key_and_wait(None, false, Some("Explorer"));
        s.key_and_wait(Some(KeyCode::Enter), false, None);
        assert!(s.playing);
        assert_eq!(Session::load(&root).name(), Some("Explorer"));
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn new_character_editor_cancel_duplicate_repeat_and_restart_selection() {
        let root = root();
        let mut initial = Session::load(&root);
        initial.key_and_wait(None, false, Some("Explorer"));
        initial.key_and_wait(Some(KeyCode::Enter), false, None);
        drop(initial);
        let original = std::fs::read(root.join("character.profile")).unwrap();
        let mut menu = Session::load(&root);
        menu.key_and_wait(Some(KeyCode::KeyN), true, Some("n"));
        assert!(!menu.creating());
        menu.key_and_wait(Some(KeyCode::KeyN), false, Some("n"));
        assert!(menu.creating());
        assert!(menu.draft.is_empty());
        menu.key_and_wait(None, false, Some("Abandoned"));
        menu.key_and_wait(Some(KeyCode::F9), false, None);
        assert!(!menu.playing);
        assert_eq!(
            menu.key_and_wait(Some(KeyCode::Escape), false, None),
            KeyAction::Handled
        );
        assert!(!menu.creating());
        assert_eq!(menu.name(), Some("Explorer"));
        assert!(!root.join("characters.roster").exists());
        menu.key_and_wait(Some(KeyCode::KeyN), false, None);
        menu.key_and_wait(None, false, Some("explorer"));
        menu.key_and_wait(Some(KeyCode::Enter), false, None);
        assert!(menu.creating());
        assert!(!menu.playing);
        assert!(menu.error.is_some());
        for _ in 0..8 {
            menu.key_and_wait(Some(KeyCode::Backspace), false, None);
        }
        menu.key_and_wait(None, false, Some("Adventurer"));
        menu.key_and_wait(Some(KeyCode::Enter), true, None);
        assert!(!menu.playing);
        menu.key_and_wait(Some(KeyCode::Enter), false, None);
        assert!(menu.playing);
        assert_eq!(menu.name(), Some("Adventurer"));
        assert_eq!(
            std::fs::read(root.join("character.profile")).unwrap(),
            original
        );
        drop(menu);
        let mut restarted = Session::load(&root);
        assert_eq!(restarted.name(), Some("Adventurer"));
        assert!(restarted.lines().iter().any(|s| s.contains("> Adventurer")));
        restarted.key_and_wait(Some(KeyCode::ArrowUp), true, None);
        assert_eq!(restarted.name(), Some("Adventurer"));
        restarted.key(Some(KeyCode::ArrowUp), false, None);
        assert!(restarted.selecting());
        assert_eq!(restarted.name(), Some("Adventurer"));
        assert!(restarted.lines()[0].contains("Selecting character"));
        for key in [
            KeyCode::Enter,
            KeyCode::F9,
            KeyCode::Escape,
            KeyCode::ArrowDown,
        ] {
            assert_eq!(restarted.key(Some(key), false, None), KeyAction::Handled);
        }
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
        while restarted.selecting() {
            restarted.poll_entry();
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        assert_eq!(restarted.name(), Some("Explorer"));
        drop(restarted);
        assert_eq!(Session::load(&root).name(), Some("Explorer"));
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn roster_write_failure_keeps_original_selected_and_draft_retryable() {
        let root = root();
        let mut initial = Session::load(&root);
        initial.key_and_wait(None, false, Some("Explorer"));
        initial.key_and_wait(Some(KeyCode::Enter), false, None);
        drop(initial);
        let mut menu = Session::load(&root);
        let original = std::fs::read(root.join("character.profile")).unwrap();
        std::fs::create_dir(root.join("characters.roster")).unwrap();
        menu.key_and_wait(Some(KeyCode::KeyN), false, None);
        menu.key_and_wait(None, false, Some("Adventurer"));
        menu.key_and_wait(Some(KeyCode::Enter), false, None);
        assert!(menu.creating());
        assert!(!menu.playing);
        assert_eq!(menu.name(), Some("Explorer"));
        assert!(menu.error.is_some());
        assert_eq!(menu.draft, "Adventurer");
        assert_eq!(
            std::fs::read(root.join("character.profile")).unwrap(),
            original
        );
        std::fs::remove_dir(root.join("characters.roster")).unwrap();
        menu.key_and_wait(Some(KeyCode::Enter), false, None);
        assert!(menu.playing);
        assert_eq!(menu.name(), Some("Adventurer"));
        drop(menu);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn corrupt_roster_closes_entry_and_preserves_legacy_and_roster_bytes() {
        let root = root();
        let mut initial = Session::load(&root);
        initial.key_and_wait(None, false, Some("Explorer"));
        initial.key_and_wait(Some(KeyCode::Enter), false, None);
        drop(initial);
        let original = std::fs::read(root.join("character.profile")).unwrap();
        std::fs::write(root.join("characters.roster"), b"broken roster").unwrap();
        let mut menu = Session::load(&root);
        assert!(menu.name().is_none());
        menu.key_and_wait(None, false, Some("Replacement"));
        menu.key_and_wait(Some(KeyCode::Enter), false, None);
        assert!(!menu.playing);
        assert!(menu.error.is_some());
        assert_eq!(
            std::fs::read(root.join("characters.roster")).unwrap(),
            b"broken roster"
        );
        assert_eq!(
            std::fs::read(root.join("character.profile")).unwrap(),
            original
        );
        drop(menu);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn failed_write_does_not_enter_world_or_claim_a_profile() {
        let root = root();
        let blocker = root.join("not-a-directory");
        std::fs::write(&blocker, b"preserve").unwrap();
        let mut s = Session::load(&blocker);
        s.key_and_wait(None, false, Some("Explorer"));
        s.key_and_wait(Some(KeyCode::Enter), false, None);
        assert!(!s.playing);
        assert!(s.name().is_none());
        assert!(s.error.is_some());
        assert_eq!(std::fs::read(&blocker).unwrap(), b"preserve");
        std::fs::remove_dir_all(root).unwrap();
    }
}
