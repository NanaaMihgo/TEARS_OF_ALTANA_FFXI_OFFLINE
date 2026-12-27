use super::*;
use std::time::{Duration, Instant};
use world_host::transport::{PendingPresentationSave, PendingSave, SaveTicket};

pub(super) enum SaveRequest {
    Pending(PendingSave),
    Preparing(PendingPresentationSave),
    Capture { ticket: SaveTicket, since: Instant },
}
impl PlayState {
    pub fn enroll_presentation_restore(&mut self) -> Result<(), String> {
        self.authority.require_presentation_restore_ack()
    }
    pub fn pending_presentation_restore(&self) -> Option<u64> {
        self.authority.snapshot().pending_presentation_restore
    }
    pub fn finish_presentation_restore(&mut self, epoch: u64) -> Result<(), String> {
        self.authority.finish_presentation_restore(epoch)
    }
    pub fn enable_weather_checkpoint(&mut self, enabled: bool) {
        self.weather_checkpoint_enabled = enabled;
    }
    pub fn weather_save_ticket(&self) -> Option<&SaveTicket> {
        self.saving.as_ref().and_then(|s| match &s.request {
            SaveRequest::Capture { ticket, .. } => Some(ticket),
            _ => None,
        })
    }
    pub fn presentation_epoch(&self) -> u64 {
        self.authority.snapshot().presentation_epoch
    }
    pub fn restored_weather(&self) -> Option<&world_host::presentation::Capsule> {
        self.authority.snapshot().restored_presentation.as_ref()
    }
    /// Missing optional presentation never replaces or supplies gameplay state.
    pub fn finish_weather_save(&mut self, payload: Result<Option<Vec<u8>>, String>) {
        let Some(ticket) = self.weather_save_ticket().cloned() else {
            return;
        };
        let payload = match payload {
            Ok(bytes) => bytes,
            Err(error) => {
                log::warn!("weather checkpoint unavailable; saving gameplay: {error}");
                None
            }
        };
        let omitted = payload.is_none();
        match self
            .authority
            .commit_presentation_save(ticket.clone(), payload)
        {
            Ok(request) => {
                let saving = self.saving.as_mut().unwrap();
                saving.request = SaveRequest::Pending(request);
                saving.weather_omitted = omitted;
            }
            Err(error) => {
                let _ = self.authority.abort_presentation_save(ticket);
                let saving = self.saving.take().unwrap();
                if saving.menu {
                    if let Some(menu) = &mut self.pause_menu {
                        menu.message = Some("Save failed; session remains open.".into());
                        menu.error_detail = Some(error);
                    }
                } else {
                    self.set_notice(Some(format!("Save failed: {error}")));
                }
            }
        }
    }
    pub(super) fn poll_save_request(&mut self) -> Option<Result<(), String>> {
        let saving = self.saving.as_mut()?;
        match &mut saving.request {
            SaveRequest::Pending(request) => request.poll(&mut self.authority),
            SaveRequest::Preparing(request) => match request.poll(&mut self.authority) {
                None => None,
                Some(Err(error)) => Some(Err(error)),
                Some(Ok(ticket)) => {
                    saving.request = SaveRequest::Capture {
                        ticket,
                        since: Instant::now(),
                    };
                    None
                }
            },
            SaveRequest::Capture { since, .. } if since.elapsed() >= Duration::from_secs(2) => {
                // Hidden/minimized windows need no GPU frame to release the host.
                self.finish_weather_save(Err(
                    "no render capture arrived before the save deadline".into()
                ));
                None
            }
            SaveRequest::Capture { .. } => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::{Mat4, Vec3};
    use std::{
        collections::BTreeMap,
        path::{Path, PathBuf},
    };
    fn root() -> PathBuf {
        std::env::temp_dir().join(format!(
            "ffxi-weather-ui-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ))
    }
    fn play(root: &Path, store: &crate::save::SaveStore, continued: bool) -> PlayState {
        let authority = Authority::new(
            CollisionWorld::new([
                [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
                [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
            ]),
            Vec2::ZERO,
        )
        .unwrap();
        let mut client =
            Client::fixture_shared(authority, root.to_path_buf(), store.clone()).unwrap();
        if continued {
            client.continue_saved().unwrap();
        } else {
            client.enter("Weatherexplorer".into()).unwrap();
        }
        PlayState::from_client(client, Some(store.clone()))
    }
    fn wait_capture(play: &mut PlayState) -> SaveTicket {
        let deadline = Instant::now() + Duration::from_secs(30);
        loop {
            play.poll_storage();
            if let Some(ticket) = play.weather_save_ticket() {
                return ticket.clone();
            }
            assert!(Instant::now() < deadline, "save never reached capture");
            std::thread::sleep(Duration::from_millis(1));
        }
    }
    fn wait_done(play: &mut PlayState) {
        let deadline = Instant::now() + Duration::from_secs(30);
        while play.storage_pending() {
            play.poll_storage();
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(1));
        }
    }
    fn weather(tick: u64) -> crate::weather::Weather {
        let mut raw = [0; formats::weather::RECORD_BYTES];
        for at in [0x1c, 0x3c] {
            raw[at..at + 4].copy_from_slice(&100f32.to_le_bytes());
        }
        let cache = asset_cache::weather::Cache {
            areas: BTreeMap::from([(
                42,
                formats::weather::Area {
                    folders: BTreeMap::from([(
                        *b"fine",
                        vec![formats::weather::Record { minute: 720, raw }],
                    )]),
                },
            )]),
            effects: BTreeMap::new(),
            ..Default::default()
        };
        let mut weather = crate::weather::Weather::from_cache(cache);
        let eye = Vec3::new(0., 2., 4.);
        weather
            .select(crate::weather::Context {
                area: 42,
                forced: None,
                tick,
                day_phase: world_core::clock::WorldClock::decode(tick).unwrap().phase(),
                view_projection: renderer::perspective(0.9, 1., 0.05, 1000.)
                    * Mat4::look_at_rh(eye, Vec3::ZERO, Vec3::Y),
                eye,
                transition: 0,
                light: None,
            })
            .unwrap();
        weather
    }
    #[test]
    fn weather_presentation_ui_f5_shared_journal_cold_continue_and_f9_restore() {
        let root = root();
        let store = crate::save::SaveStore::new(&root, 42);
        let mut original = play(&root, &store, false);
        original.enable_weather_checkpoint(true);
        assert_eq!(
            original.save_key(KeyCode::F5, false, &store),
            KeyAction::Handled
        );
        let ticket = wait_capture(&mut original);
        let presenter = weather(ticket.tick);
        let bytes = presenter.checkpoint_bytes().unwrap();
        original.finish_weather_save(Ok(Some(bytes.clone())));
        wait_done(&mut original);
        let profile = original.authority.entry().profile.as_ref().unwrap().clone();
        let journal = world_host::journal::Store::new(&root, &profile)
            .unwrap()
            .load()
            .unwrap()
            .unwrap();
        assert_eq!(journal.active_presentation().unwrap().payload(), bytes);
        let saved = journal.active();
        assert_eq!(saved, original.snapshot(42));
        drop(presenter);
        drop(original);
        let mut continued = play(&root, &store, true);
        let capsule = continued.restored_weather().unwrap();
        assert_eq!(capsule.payload(), bytes);
        let mut presenter = weather(capsule.tick());
        presenter
            .restore_checkpoint_bytes_at(capsule.payload(), capsule.tick())
            .unwrap();
        assert_eq!(presenter.checkpoint_bytes().unwrap(), bytes);
        assert_eq!(continued.snapshot(42), saved);
        let epoch = continued.presentation_epoch();
        continued.save_key(KeyCode::F9, false, &store);
        wait_done(&mut continued);
        assert_ne!(continued.presentation_epoch(), epoch);
        assert_eq!(continued.restored_weather().unwrap().payload(), bytes);
        drop(continued);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn weather_presentation_ui_save_exit_can_omit_unavailable_weather() {
        let root = root();
        let store = crate::save::SaveStore::new(&root, 42);
        let mut play = play(&root, &store, false);
        play.enable_weather_checkpoint(true);
        play.open_pause_menu();
        play.save_key(KeyCode::ArrowDown, false, &store);
        play.save_key(KeyCode::ArrowDown, false, &store);
        play.save_key(KeyCode::Enter, false, &store);
        wait_capture(&mut play);
        play.finish_weather_save(Err("optional cache unavailable".into()));
        wait_done(&mut play);
        assert!(play.take_saved_exit());
        assert!(play
            .pause_menu
            .as_ref()
            .unwrap()
            .message
            .as_ref()
            .unwrap()
            .contains("weather will restart"));
        let profile = play.authority.entry().profile.as_ref().unwrap();
        let journal = world_host::journal::Store::new(&root, profile)
            .unwrap()
            .load()
            .unwrap()
            .unwrap();
        assert!(journal.active_presentation().is_none());
        drop(play);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn weather_presentation_ui_failed_commit_retains_session_and_previous_journal() {
        let root = root();
        let store = crate::save::SaveStore::new(&root, 42);
        let mut play = play(&root, &store, false);
        play.save_key_and_wait(KeyCode::F5, false, &store);
        let path = play.save_path().unwrap().to_path_buf();
        let previous = std::fs::read(&path).unwrap();
        play.enable_weather_checkpoint(true);
        play.open_pause_menu();
        play.save_key(KeyCode::ArrowDown, false, &store);
        play.save_key(KeyCode::Enter, false, &store);
        let ticket = wait_capture(&mut play);
        let before = play.snapshot(42);
        let held = path.with_extension("held-test-journal");
        std::fs::rename(&path, &held).unwrap();
        std::fs::create_dir(&path).unwrap();
        play.finish_weather_save(Ok(Some(weather(ticket.tick).checkpoint_bytes().unwrap())));
        wait_done(&mut play);
        assert!(!play.take_saved_exit());
        assert!(play.pause_menu_open());
        assert!(play.pause_menu.as_ref().unwrap().error_detail.is_some());
        assert_eq!(play.snapshot(42), before);
        assert_eq!(std::fs::read(&held).unwrap(), previous);
        std::fs::remove_dir(&path).unwrap();
        std::fs::rename(&held, &path).unwrap();
        drop(play);
        std::fs::remove_dir_all(root).unwrap();
    }
}
