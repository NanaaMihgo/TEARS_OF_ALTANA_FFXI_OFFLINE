//! Presentation controls and a save-before-title lifecycle. No gameplay bypasses.
use super::*;
use ui::game::{Hit, Modal, ServiceChoice};
use viewer::settings::{
    menu::{self as settings_menu, Outcome},
    Settings,
};

/// The Config row that opens the paged Settings window (re693).
const SETTINGS_ROW: u8 = 7;
/// re843: the Config rows that open the Interface quick page and the HUD
/// layout editor.
const QUICK_ROW: u8 = 8;
const LAYOUT_ROW: u8 = 9;
const LAST_ROW: u8 = LAYOUT_ROW;

/// re843: what the Interface page asks the window's owner to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayoutRequest {
    /// Enter the HUD layout editor.
    Edit,
    /// Forget the moved elements of the style in use.
    Reset,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConfigAction {
    ToggleMute,
    VolumeDown,
    VolumeUp,
    ToggleWalking,
}
#[derive(Default)]
pub(super) struct Preferences {
    selected: Option<u8>,
    title: bool,
    audio: String,
    audio_available: bool,
    walking: bool,
    actions: Vec<ConfigAction>,
    /// The settings in force (re693) and an unshown load notice.
    settings: Settings,
    notice: Option<String>,
    /// The open Settings window, over the Config panel.
    menu: Option<settings_menu::Menu>,
    /// re885: the save result on the window's status line and when it
    /// goes (it passes like a field notice).
    status_until: Option<(String, std::time::Instant)>,
    /// Settings the window changed, for the window owner to apply and save.
    change: Option<Settings>,
    /// re774: the rules last handed to the host (`None`: the ones it was
    /// built with).
    sent_rules: Option<world_core::session_rules::Rules>,
    /// re843: the Settings window was opened as the Interface quick page
    /// (Ctrl+I): Esc closes it rather than returning to Config.
    quick: bool,
    /// The Settings window was opened from the game menu's Settings row:
    /// Esc closes it for that menu rather than for Config.
    from_pause: bool,
    /// re843: layout requests for the window owner.
    layout: Vec<LayoutRequest>,
    /// re843: Return to title was asked from the game menu (cancelling it
    /// returns there).
    title_from_pause: bool,
    /// re851: the Return to Title save failed; the confirmation now offers
    /// the title without saving (asked again, never on its own).
    title_save_failed: bool,
    /// re851: the title was entered without a save.
    title_unsaved: bool,
}
impl Preferences {
    pub(super) fn open(&self) -> bool {
        self.selected.is_some() || self.title
    }
    pub(super) fn settings(&self) -> &Settings {
        &self.settings
    }
}
impl PlayState {
    /// The window owns the audio stream and movement preference; the panel
    /// reads their actual state and submits requests to that same owner.
    pub fn set_config_context(&mut self, audio: String, available: bool, walking: bool) {
        self.preferences.audio = audio;
        self.preferences.audio_available = available;
        self.preferences.walking = walking;
    }
    pub fn take_config_actions(&mut self) -> Vec<ConfigAction> {
        std::mem::take(&mut self.preferences.actions)
    }
    /// The settings in force (re693); `notice` (a load fallback) is shown
    /// once, the next time the Settings window opens.
    pub fn set_settings(&mut self, settings: &Settings, notice: Option<String>) {
        if self.preferences.settings != *settings {
            self.preferences.settings = settings.clone();
        }
        if notice.is_some() {
            self.preferences.notice = notice;
        }
    }
    /// re754: hand the host new gameplay rates (it clamps them and applies
    /// them from its next tick).
    pub fn set_session_rules(&mut self, rules: world_core::session_rules::Rules) {
        self.preferences.sent_rules = Some(rules);
        if let Err(error) = self.authority.set_session_rules(rules) {
            self.set_notice(Some(format!("Host: {error}")));
        }
    }
    /// re774: hand the host `rules` only when they differ from the last
    /// rules sent (or, before any, from `built`, the rules its authority
    /// was built with). The window calls this every frame to hold monster
    /// aggression off while a cutscene plays.
    pub fn sync_session_rules(
        &mut self,
        rules: world_core::session_rules::Rules,
        built: world_core::session_rules::Rules,
    ) {
        if self.preferences.sent_rules.unwrap_or(built) != rules {
            self.set_session_rules(rules);
        }
    }
    /// Settings the window changed since the last call.
    pub fn take_settings_change(&mut self) -> Option<Settings> {
        self.preferences.change.take()
    }
    /// The owner's result of applying and saving (the window's status line).
    pub fn set_settings_status(&mut self, status: Option<String>) {
        self.set_settings_status_at(status, std::time::Instant::now());
    }
    pub(super) fn set_settings_status_at(
        &mut self,
        status: Option<String>,
        now: std::time::Instant,
    ) {
        if let Some(menu) = &mut self.preferences.menu {
            self.preferences.status_until = status
                .clone()
                .map(|s| (s, now + super::notices::NOTICE_LIFE));
            menu.set_status(status);
        }
    }
    /// re885: the save result ("Saved.") leaves the Settings window's
    /// status line after its time; a line the window set since (a key
    /// prompt) is the window's own and stays.
    pub(super) fn settle_settings_status(&mut self, now: std::time::Instant) {
        let Some((text, until)) = &self.preferences.status_until else {
            return;
        };
        match &mut self.preferences.menu {
            Some(menu) if menu.status() == Some(text.as_str()) => {
                if now >= *until {
                    menu.set_status(None);
                    self.preferences.status_until = None;
                }
            }
            _ => self.preferences.status_until = None,
        }
    }
    /// The Config panel (or its Settings window) is open.
    pub fn config_open(&self) -> bool {
        self.preferences.selected.is_some()
    }
    /// The Settings window's own status message, if open and set.
    pub fn settings_status(&self) -> Option<&str> {
        self.preferences.menu.as_ref().and_then(|m| m.status())
    }
    fn settings_outcome(&mut self, outcome: Outcome) -> bool {
        let menu = self.preferences.menu.as_mut().unwrap();
        match outcome {
            Outcome::None => false,
            Outcome::Moved | Outcome::Refused => true,
            Outcome::Changed => {
                self.preferences.settings = menu.settings().clone();
                self.preferences.change = Some(menu.settings().clone());
                true
            }
            Outcome::Closed if self.preferences.quick || self.preferences.from_pause => {
                self.close_preferences();
                true
            }
            Outcome::Closed => {
                self.preferences.menu = None;
                true
            }
            Outcome::Request(settings_menu::Request::EditLayout) => {
                // The editor takes the field: the game menu under the
                // window closes with it.
                if self.preferences.from_pause {
                    self.close_pause_menu();
                }
                self.close_preferences();
                self.preferences.layout.push(LayoutRequest::Edit);
                true
            }
            Outcome::Request(settings_menu::Request::ResetLayout) => {
                self.preferences.layout.push(LayoutRequest::Reset);
                true
            }
            Outcome::Request(settings_menu::Request::ReturnTitle) => {
                self.close_preferences();
                self.open_return_title();
                true
            }
        }
    }
    /// re843: the layout requests since the last call.
    pub fn take_layout_requests(&mut self) -> Vec<LayoutRequest> {
        std::mem::take(&mut self.preferences.layout)
    }
    /// re843: open the Interface quick page (Ctrl+I, the Modern quick
    /// button, Config's row). Refused while another window, the game
    /// menu, chat or an event holds the field.
    pub fn open_interface_quick(&mut self) -> bool {
        if self.preferences.menu.is_some() {
            return false;
        }
        if self.preferences.open() || self.pause_menu_open() || self.chat.open() {
            return false;
        }
        if self.editing() || self.storage_pending() {
            return false;
        }
        self.preferences.selected = Some(QUICK_ROW);
        self.preferences.quick = true;
        self.preferences.menu = Some(settings_menu::Menu::quick(
            self.preferences.settings.clone(),
            self.preferences.notice.take(),
        ));
        true
    }
    /// re843: whether the Interface quick page is the window shown.
    #[cfg(test)]
    pub fn interface_quick_open(&self) -> bool {
        self.preferences.quick && self.preferences.menu.is_some()
    }
    pub fn title_presentation_failed(&mut self, message: String) {
        if let Some(menu) = &mut self.pause_menu {
            menu.message = Some(message);
        }
    }
    pub fn take_saved_title(&mut self) -> bool {
        std::mem::take(&mut self.saved_title)
    }
    /// re851: whether the title the last `take_saved_title` signalled was
    /// entered without a save (the player chose it after the save failed).
    pub fn title_unsaved(&self) -> bool {
        self.preferences.title_unsaved
    }
    /// re851: a Return to Title whose save failed: the session stays open
    /// and the confirmation offers the title without saving, which the
    /// player must ask for again (progress since the last save is lost
    /// only then, and the message says so).
    pub(super) fn title_save_failed(&mut self, error: &str) {
        self.preferences.title_save_failed = true;
        if let Some(menu) = &mut self.pause_menu {
            menu.message = Some(format!(
                "Save failed: {error}. Confirm again to return to the title WITHOUT saving \
                 (progress since your last save is lost), or Esc to stay in the game."
            ));
            menu.error_detail = Some(error.to_owned());
        }
    }
    pub(super) fn open_preferences(&mut self) {
        self.preferences.selected = Some(0);
    }
    /// The game menu's Settings row (the pause menu is open): the whole
    /// Settings window over it.
    pub(super) fn open_settings_from_pause(&mut self) {
        self.preferences.selected = Some(SETTINGS_ROW);
        self.preferences.from_pause = true;
        self.preferences.menu = Some(settings_menu::Menu::new(
            self.preferences.settings.clone(),
            settings_menu::Where::Game,
            self.preferences.notice.take(),
        ));
    }
    pub(super) fn open_return_title(&mut self) {
        self.open_pause_menu();
        self.preferences.title = true;
    }
    /// re843: the game menu's Return to Title row (the pause menu is open).
    pub(super) fn open_return_title_from_pause(&mut self) {
        self.preferences.title = true;
        self.preferences.title_from_pause = true;
    }
    fn return_title_blocker(&self) -> Option<&'static str> {
        if !self.online() {
            return Some("Connection stopped; reopen the saved journey.");
        }
        if self.kazham.busy() {
            return Some("Finish travel before returning to title.");
        }
        if self.magic.casting.is_some()
            || self.real_magic.cast().is_some()
            || self.dark_magic.cast().is_some()
            || self.paladin.reprisal_cast_ticks() > 0
            || self.ninja_runtime.pending().is_some()
            || self.blue_book.pending().is_some()
            || self.scholar_state.helix_pending().is_some()
            || self.summoner.summon().is_some()
            || self
                .bard_runtime
                .pending(world_core::bard_music::Source::Player)
                .is_some()
            || self.item_use.busy()
            || self.medicine.locked(0)
            || self.projectile.pending().is_some()
            || self.ranged_weapon_skill.pending().is_some()
            || self.dragoon.super_jumping()
        {
            return Some("Resume and finish or cancel the current action first.");
        }
        None
    }
    pub(super) fn preferences_modal(&self) -> Option<Modal> {
        if self.preferences.title {
            return Some(Modal::ReturnTitle {
                blocker: self.return_title_blocker().map(str::to_owned),
                busy: self.storage_pending(),
                message: self.pause_menu.as_ref().and_then(|m| m.message.clone()),
            });
        }
        let selected = self.preferences.selected?;
        if let Some(menu) = &self.preferences.menu {
            return Some(menu.modal());
        }
        let audio = (!self.preferences.audio_available).then(|| "Audio unavailable".to_owned());
        let rows = [
            "Toggle mute".into(),
            "Volume down (5%)".into(),
            "Volume up (5%)".into(),
            format!(
                "Movement: {} — toggle",
                if self.preferences.walking {
                    "Walk"
                } else {
                    "Run"
                }
            ),
            "Camera: zoom in".into(),
            "Camera: zoom out".into(),
            "Camera: recenter behind player".into(),
            "Settings: graphics, audio, controls, gameplay".into(),
            "Interface quick settings (Ctrl+I)".into(),
            "Edit HUD layout (Ctrl+L)".into(),
        ]
        .into_iter()
        .enumerate()
        .map(|(i, label)| ServiceChoice {
            item: None,
            id: i as u8,
            label,
            blocker: if i < 3 { audio.clone() } else { None },
        })
        .collect();
        Some(Modal::Config {
            selected,
            status: self.preferences.audio.clone(),
            rows,
        })
    }
    fn config_choose(&mut self, id: u8) -> bool {
        if id > LAST_ROW || (id < 3 && !self.preferences.audio_available) {
            return false;
        }
        if id == LAYOUT_ROW {
            self.close_preferences();
            self.preferences.layout.push(LayoutRequest::Edit);
            return true;
        }
        self.preferences.selected = Some(id);
        if id == QUICK_ROW {
            self.preferences.menu = Some(settings_menu::Menu::quick(
                self.preferences.settings.clone(),
                self.preferences.notice.take(),
            ));
            return true;
        }
        if id == SETTINGS_ROW {
            self.preferences.menu = Some(settings_menu::Menu::new(
                self.preferences.settings.clone(),
                settings_menu::Where::Game,
                self.preferences.notice.take(),
            ));
            return true;
        }
        match id {
            0 => self.preferences.actions.push(ConfigAction::ToggleMute),
            1 => self.preferences.actions.push(ConfigAction::VolumeDown),
            2 => self.preferences.actions.push(ConfigAction::VolumeUp),
            3 => self.preferences.actions.push(ConfigAction::ToggleWalking),
            4 => self.zoom(1.),
            5 => self.zoom(-1.),
            6 => self.recentre_camera(),
            _ => unreachable!(),
        }
        true
    }
    fn close_preferences(&mut self) {
        self.preferences.menu = None;
        self.preferences.selected = None;
        self.preferences.quick = false;
        self.preferences.from_pause = false;
        self.preferences.title_save_failed = false;
        if self.preferences.title {
            self.preferences.title = false;
            // re843: asked from the game menu: back to it.
            if !std::mem::take(&mut self.preferences.title_from_pause) {
                self.close_pause_menu();
            }
        }
    }
    pub(super) fn preferences_key(
        &mut self,
        key: KeyCode,
        store: Option<&crate::save::SaveStore>,
    ) -> KeyAction {
        if self.storage_pending() {
            return KeyAction::Handled;
        }
        if self.preferences.menu.is_some() {
            // Esc leaves the Settings window (or a key capture) for Config.
            let outcome = self
                .preferences
                .menu
                .as_mut()
                .unwrap()
                .input(settings_menu::input_for(key));
            self.settings_outcome(outcome);
            return KeyAction::Handled;
        }
        if key == KeyCode::Escape {
            self.close_preferences();
            return KeyAction::Handled;
        }
        if self.preferences.title {
            if matches!(key, KeyCode::Enter | KeyCode::NumpadEnter) {
                if let Some(reason) = self.return_title_blocker() {
                    self.pause_menu.as_mut().unwrap().message = Some(reason.into());
                } else if std::mem::take(&mut self.preferences.title_save_failed) {
                    // re851: asked again after the save failed: the title
                    // without saving (the journey keeps its last save).
                    log::warn!("Return to Title without saving: the save failed");
                    self.preferences.title_unsaved = true;
                    self.saved_title = true;
                    self.pause_menu.as_mut().unwrap().message =
                        Some("Returning to the title without saving…".into());
                } else {
                    self.preferences.title_unsaved = false;
                    let result = store
                        .ok_or_else(|| "No save storage available.".into())
                        .and_then(|store| self.begin_save(store, false, true));
                    match result {
                        Ok(()) => {
                            self.saving.as_mut().unwrap().title = true;
                            self.pause_menu.as_mut().unwrap().message =
                                Some("Saving journey… please wait.".into());
                        }
                        Err(error) => {
                            self.pause_menu.as_mut().unwrap().message =
                                Some(format!("Save failed; session remains open: {error}"))
                        }
                    }
                }
            }
        } else if let Some(selected) = self.preferences.selected {
            match key {
                KeyCode::ArrowUp => self.preferences.selected = Some(selected.saturating_sub(1)),
                KeyCode::ArrowDown => {
                    self.preferences.selected = Some((selected + 1).min(LAST_ROW))
                }
                KeyCode::Enter | KeyCode::NumpadEnter => {
                    self.config_choose(selected);
                }
                _ => (),
            }
        }
        KeyAction::Handled
    }
    pub(super) fn preferences_hit(
        &mut self,
        hit: Hit,
        store: Option<&crate::save::SaveStore>,
    ) -> bool {
        if self.preferences.menu.is_some() {
            return match hit {
                Hit::SettingsTab(_)
                | Hit::SettingsRow(_)
                | Hit::SettingsAdjust(..)
                | Hit::SettingsClose => {
                    let outcome = self.preferences.menu.as_mut().unwrap().hit(hit, true);
                    self.settings_outcome(outcome)
                }
                _ => false,
            };
        }
        match hit {
            Hit::ConfigChoice(id) if self.preferences.selected.is_some() => self.config_choose(id),
            Hit::ConfigClose if self.preferences.selected.is_some() => {
                self.close_preferences();
                true
            }
            Hit::ReturnTitleConfirm
                if self.preferences.title && self.return_title_blocker().is_none() =>
            {
                self.preferences_key(KeyCode::Enter, store);
                true
            }
            Hit::ReturnTitleCancel if self.preferences.title => {
                self.close_preferences();
                true
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use world_core::jobs::Job;
    #[test]
    fn native_config_submits_real_controls_and_rejects_stale_pointer_state() {
        let mut play = super::super::tests::menu_play(Job::Warrior);
        play.set_config_context("Audio 50%".into(), true, false);
        let before = play.snapshot(42);
        play.open_preferences();
        let shown = play.game_modal().unwrap();
        assert!(play.modal_input(&shown, Hit::ConfigChoice(3)));
        assert_eq!(play.take_config_actions(), [ConfigAction::ToggleWalking]);
        assert!(
            !play.modal_input(&shown, Hit::ConfigChoice(0)),
            "selection binds exact panel"
        );
        let shown = play.game_modal().unwrap();
        assert!(play.modal_input(&shown, Hit::ConfigChoice(0)));
        assert_eq!(play.take_config_actions(), [ConfigAction::ToggleMute]);
        assert_eq!(
            play.snapshot(42),
            before,
            "presentation choices spend nothing"
        );
        play.set_config_context("Audio unavailable".into(), false, true);
        let shown = play.game_modal().unwrap();
        assert!(!play.modal_input(&shown, Hit::ConfigChoice(1)));
        assert!(play.modal_input(&shown, Hit::ConfigChoice(6)));
        assert!(play.camera_rig.recentre.is_some());
        play.key(KeyCode::Escape, false);
        assert!(!play.editing());
    }
    #[test]
    fn config_opens_the_paged_settings_window_and_hands_changes_to_the_owner() {
        let mut play = super::super::tests::menu_play(Job::Warrior);
        play.set_config_context("Audio 100%".into(), true, false);
        play.set_settings(
            &Settings::default(),
            Some("settings.toml is version 9".into()),
        );
        let before = play.snapshot(42);
        play.open_preferences();
        // Down to the eighth row, Enter opens Settings on Graphics (re843:
        // the Interface page and the layout editor follow it).
        for _ in 0..7 {
            play.key(KeyCode::ArrowDown, false);
        }
        let shown = play.game_modal().unwrap();
        match &shown {
            Modal::Config { selected, rows, .. } => {
                assert_eq!(*selected, SETTINGS_ROW);
                assert_eq!(rows.len(), 10);
            }
            other => panic!("{other:?}"),
        }
        play.key(KeyCode::Enter, false);
        let Some(Modal::Settings {
            page, status, tabs, ..
        }) = play.game_modal()
        else {
            panic!("settings window")
        };
        assert_eq!((page, tabs.len()), (0, 5));
        assert!(status.contains("version 9"), "load notice shows once");
        // Navigation alone changes nothing; Tab reaches Audio.
        play.key(KeyCode::ArrowDown, false);
        play.key(KeyCode::Tab, false);
        assert_eq!(play.take_settings_change(), None);
        play.key(KeyCode::ArrowLeft, false);
        let change = play.take_settings_change().expect("master volume changed");
        assert_eq!(change.audio.master, 95);
        assert_eq!(play.take_settings_change(), None, "taken once");
        // A pointer on the exact shown panel steps music down.
        let shown = play.game_modal().unwrap();
        assert!(play.modal_input(&shown, Hit::SettingsAdjust(1, false)));
        assert_eq!(play.take_settings_change().unwrap().audio.music, 95);
        assert!(
            !play.modal_input(&shown, Hit::SettingsAdjust(1, false)),
            "stale panel"
        );
        // The owner's save result shows on the status line.
        play.set_settings_status(Some("Saved.".into()));
        assert!(matches!(
            play.game_modal(),
            Some(Modal::Settings { status, .. }) if status == "Saved."
        ));
        // Esc returns to Config, Esc again closes; nothing was spent.
        play.key(KeyCode::Escape, false);
        assert!(matches!(play.game_modal(), Some(Modal::Config { .. })));
        play.key(KeyCode::Escape, false);
        assert!(!play.editing());
        assert_eq!(play.snapshot(42), before, "settings spend nothing");
        // Reopened, the window starts from the settings in force.
        play.set_settings(&change, None);
        play.open_preferences();
        let shown = play.game_modal().unwrap();
        assert!(play.modal_input(&shown, Hit::ConfigChoice(SETTINGS_ROW)));
        play.key(KeyCode::Tab, false);
        match play.game_modal() {
            Some(Modal::Settings { rows, status, .. }) => {
                assert_eq!(rows[0].value, "95%");
                assert!(!status.contains("version 9"));
            }
            other => panic!("{other:?}"),
        }
    }
    /// re843: Ctrl+I's Interface quick page changes interface settings
    /// live, asks the owner for the layout editor and a reset, opens the
    /// full window, and Esc closes it at once; Config reaches it too.
    #[test]
    fn interface_quick_page_applies_live_and_hands_layout_requests_to_the_owner() {
        let mut play = super::super::tests::menu_play(Job::Warrior);
        play.set_settings(&Settings::default(), None);
        let before = play.snapshot(42);
        assert!(play.open_interface_quick());
        assert!(play.interface_quick_open() && play.config_open());
        assert!(!play.open_interface_quick(), "already open");
        match play.game_modal() {
            Some(Modal::Settings { tabs, rows, .. }) => {
                assert_eq!(tabs, ["Interface (quick)"]);
                assert_eq!(rows[0].label, "Interface style");
            }
            other => panic!("{other:?}"),
        }
        // Interface style: a live change for the owner to apply now.
        play.key(KeyCode::ArrowRight, false);
        let change = play.take_settings_change().expect("style changed");
        assert_eq!(
            change.gameplay.interface,
            viewer::settings::InterfaceStyle::Modern
        );
        // Reset HUD layout stays on the page; Edit HUD layout closes it.
        play.key(KeyCode::ArrowDown, false);
        play.key(KeyCode::ArrowDown, false);
        play.key(KeyCode::Enter, false);
        assert_eq!(play.take_layout_requests(), [LayoutRequest::Reset]);
        assert!(play.interface_quick_open());
        play.key(KeyCode::ArrowUp, false);
        play.key(KeyCode::Enter, false);
        assert_eq!(play.take_layout_requests(), [LayoutRequest::Edit]);
        assert!(!play.config_open() && !play.editing());
        // Esc closes the quick page outright (not back to Config).
        assert!(play.open_interface_quick());
        play.key(KeyCode::Escape, false);
        assert!(!play.config_open() && !play.editing());
        // Return to title from it asks the usual confirmation.
        assert!(play.open_interface_quick());
        for _ in 0..18 {
            play.key(KeyCode::ArrowDown, false);
        }
        play.key(KeyCode::Enter, false);
        assert!(matches!(play.game_modal(), Some(Modal::ReturnTitle { .. })));
        play.key(KeyCode::Escape, false);
        assert!(!play.editing() && !play.pause_menu_open());
        // Config: row 8 opens the quick page (Esc back to Config), row 9
        // asks for the editor.
        play.open_preferences();
        let shown = play.game_modal().unwrap();
        assert!(play.modal_input(&shown, Hit::ConfigChoice(QUICK_ROW)));
        assert!(matches!(play.game_modal(), Some(Modal::Settings { .. })));
        play.key(KeyCode::Escape, false);
        assert!(matches!(play.game_modal(), Some(Modal::Config { .. })));
        let shown = play.game_modal().unwrap();
        assert!(play.modal_input(&shown, Hit::ConfigChoice(LAYOUT_ROW)));
        assert_eq!(play.take_layout_requests(), [LayoutRequest::Edit]);
        assert!(!play.config_open());
        // The game menu blocks the quick page.
        play.open_pause_menu();
        assert!(!play.open_interface_quick());
        assert_eq!(play.snapshot(42), before, "interface choices spend nothing");
    }
    /// The game menu's Settings row opens the whole Settings window over
    /// the menu; Esc returns to the menu (still paused), by key or pointer.
    #[test]
    fn game_menu_settings_row_opens_settings_and_esc_returns_to_the_menu() {
        let root = std::env::temp_dir().join(format!("ffxi-menu-settings-{}", std::process::id()));
        let store = crate::save::SaveStore::new(&root, 42);
        let mut play = super::super::tests::menu_play(Job::WhiteMage);
        let before = play.snapshot(42);
        play.open_pause_menu();
        let row = ui::game::pause_settings_row(false);
        assert_eq!(ui::game::pause_labels(false)[row], "Settings");
        assert_eq!(row + 1, super::super::pause_title_row(false));
        for _ in 0..row {
            play.save_key(KeyCode::ArrowDown, false, &store);
        }
        play.save_key(KeyCode::Enter, false, &store);
        assert!(play.config_open());
        assert!(matches!(play.game_modal(), Some(Modal::Settings { .. })));
        play.save_key(KeyCode::Escape, false, &store);
        assert!(!play.config_open(), "Esc does not stop at Config");
        assert!(matches!(play.game_modal(), Some(Modal::Pause { .. })));
        let shown = play.game_modal().unwrap();
        assert!(play.modal_input_with_storage(&shown, Hit::PauseChoice(row as u8), Some(&store)));
        assert!(matches!(play.game_modal(), Some(Modal::Settings { .. })));
        play.save_key(KeyCode::Escape, false, &store);
        play.save_key(KeyCode::Escape, false, &store);
        assert!(play.game_modal().is_none());
        assert_eq!(play.snapshot(42), before, "settings spend nothing");
        let _ = std::fs::remove_dir_all(root);
    }
    /// re843: the game menu's last row, Return to Title, asks for the
    /// confirmation; cancelling returns to the game menu, confirming saves.
    #[test]
    fn game_menu_return_to_title_confirms_and_cancel_returns_to_the_menu() {
        let root = std::env::temp_dir().join(format!("ffxi-menu-title-{}", std::process::id()));
        let store = crate::save::SaveStore::new(&root, 42);
        let mut play = super::super::tests::menu_play(Job::WhiteMage);
        play.open_pause_menu();
        let row = super::super::pause_title_row(false);
        for _ in 0..row {
            play.save_key(KeyCode::ArrowDown, false, &store);
        }
        assert!(matches!(
            play.game_modal(),
            Some(Modal::Pause { selected, .. }) if usize::from(selected) == row
        ));
        play.save_key(KeyCode::Enter, false, &store);
        assert!(matches!(play.game_modal(), Some(Modal::ReturnTitle { .. })));
        play.save_key(KeyCode::Escape, false, &store);
        assert!(matches!(play.game_modal(), Some(Modal::Pause { .. })));
        // The pointer reaches it too; confirming saves, then signals.
        let shown = play.game_modal().unwrap();
        assert!(play.modal_input_with_storage(&shown, Hit::PauseChoice(row as u8), Some(&store)));
        let frozen = play.snapshot(42);
        let shown = play.game_modal().unwrap();
        assert!(play.modal_input_with_storage(&shown, Hit::ReturnTitleConfirm, Some(&store)));
        assert_eq!(play.wait_for_save(), KeyAction::Handled);
        assert_eq!(store.read().unwrap(), frozen);
        assert!(play.take_saved_title());
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn return_title_saves_before_signal_and_retries_without_dropping_session() {
        let root = std::env::temp_dir().join(format!("ffxi-return-title-{}", std::process::id()));
        let store = crate::save::SaveStore::new(&root, 42);
        let mut play = super::super::tests::menu_play(Job::WhiteMage);
        play.open_return_title();
        let frozen = play.snapshot(42);
        let shown = play.game_modal().unwrap();
        assert!(play.modal_input(&shown, Hit::ReturnTitleConfirm));
        assert!(
            !play.take_saved_title(),
            "missing storage cannot request title"
        );
        assert!(play.online() && play.paused);
        let shown = play.game_modal().unwrap();
        assert!(play.modal_input_with_storage(&shown, Hit::ReturnTitleConfirm, Some(&store)));
        assert!(!play.take_saved_title(), "submission is not save success");
        assert!(play.storage_pending());
        assert_eq!(play.wait_for_save(), KeyAction::Handled);
        assert_eq!(store.read().unwrap(), frozen);
        assert!(play.take_saved_title());
        assert!(!play.take_saved_title());
        assert!(!play.take_saved_exit());
        std::fs::remove_dir_all(root).unwrap();
    }
    /// re851: a Return to Title whose save fails never traps the player:
    /// the session stays open with the reason, and only a second, explicit
    /// confirmation returns to the title without saving (Esc keeps
    /// playing and forgets the offer).
    #[test]
    fn a_failed_return_title_save_offers_the_title_without_saving() {
        let root =
            std::env::temp_dir().join(format!("ffxi-return-title-failed-{}", std::process::id()));
        // A file where the save's folder should be: every write fails.
        std::fs::write(&root, b"not a folder").unwrap();
        let store = crate::save::SaveStore::new(&root, 42);
        let mut play = super::super::tests::menu_play(Job::WhiteMage);
        play.open_return_title();
        let frozen = play.snapshot(42);
        let shown = play.game_modal().unwrap();
        assert!(play.modal_input_with_storage(&shown, Hit::ReturnTitleConfirm, Some(&store)));
        assert_eq!(play.wait_for_save(), KeyAction::Handled);
        assert!(!play.take_saved_title(), "a failed save is no title");
        assert!(play.online() && play.paused);
        let message = |play: &PlayState| match play.game_modal() {
            Some(Modal::ReturnTitle { message, .. }) => message.unwrap_or_default(),
            other => panic!("{other:?}"),
        };
        assert!(
            message(&play).contains("WITHOUT saving"),
            "{}",
            message(&play)
        );
        // Esc stays in the game and forgets the offer.
        play.save_key(KeyCode::Escape, false, &store);
        play.open_return_title();
        let shown = play.game_modal().unwrap();
        assert!(play.modal_input_with_storage(&shown, Hit::ReturnTitleConfirm, Some(&store)));
        assert_eq!(play.wait_for_save(), KeyAction::Handled);
        assert!(!play.take_saved_title());
        // Confirmed again: the title, unsaved, the session untouched.
        let shown = play.game_modal().unwrap();
        assert!(play.modal_input_with_storage(&shown, Hit::ReturnTitleConfirm, Some(&store)));
        assert!(!play.storage_pending(), "no save is sent");
        assert!(play.take_saved_title());
        assert!(play.title_unsaved());
        assert_eq!(play.snapshot(42), frozen);
        assert!(!root.with_extension("save").exists());
        std::fs::remove_file(root).unwrap();
    }
    #[test]
    fn return_title_refuses_paid_cast_and_cancel_preserves_resources() {
        let mut play = super::super::tests::menu_play(Job::WhiteMage);
        let mut wounded = play.snapshot(42);
        wounded.health.hp -= 1;
        play.restore(wounded, 42).unwrap();
        assert!(play.command(Command::LearnRealScroll(
            world_core::spellbook::Scroll::Cure
        )));
        assert_eq!(
            play.real_spell_blocker(world_core::spellbook::Spell::Cure),
            None
        );
        assert!(play.command(Command::CastReal(world_core::spellbook::Spell::Cure)));
        assert!(play.real_magic.cast().is_some());
        play.open_return_title();
        let before = play.snapshot(42);
        let shown = play.game_modal().unwrap();
        assert!(matches!(
            &shown,
            Modal::ReturnTitle {
                blocker: Some(_),
                ..
            }
        ));
        assert!(!play.modal_input(&shown, Hit::ReturnTitleConfirm));
        assert_eq!(play.snapshot(42), before);
        assert!(play.modal_input(&shown, Hit::ReturnTitleCancel));
        assert!(!play.paused && !play.preferences.open());
        assert!(
            play.real_magic.cast().is_some(),
            "cancel resumes the paid action"
        );
        assert_eq!(play.magic.mana, before.magic.mana);
    }
}
