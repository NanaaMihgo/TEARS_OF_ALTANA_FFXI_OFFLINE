//! Viewer-side ownership of the host's save/restore fences. A save starts only
//! after the final ordinary GPU submission; pending work allows frozen draws,
//! never another controller or emitter service. A typed audio census race may
//! reconcile real completion callbacks, then must submit a replacement frame.
use crate::{
    avatar, effects, fire_checkpoint, fire_restore, music, play, presentation_checkpoint, SceneNpc,
};
use world_host::transport::SaveTicket;

#[derive(Default)]
pub(crate) struct Runtime {
    save: Option<Save>,
    restore: Option<Restore>,
}

struct Restore {
    epoch: u64,
    retiring: bool,
    candidate: Option<fire_restore::reset::Reset>,
    fire: Option<Vec<u8>>,
    mammets: Vec<(u32, u32)>,
    stage: Option<fire_checkpoint::Stage>,
    attempted: bool,
    published: bool,
    worker: Option<u64>,
    ready: bool,
}

struct Save {
    ticket: SaveTicket,
    fence: Option<effects::voices::FireCapture>,
    // Retain the original lease independently of fallible aggregate encoding.
    voices: Option<effects::voices::CapturedFireVoices>,
    capture: Option<fire_checkpoint::Capture>,
    weather: Option<Vec<u8>>,
    mammets: Vec<(u32, u32)>,
    submitted: bool,
    retries: u8,
    // 0 = no retry, 1 = needs real callback reconciliation, 2 = needs GPU submit.
    retry_frame: u8,
}

impl Runtime {
    pub(crate) fn frozen(&self, state: &play::PlayState) -> bool {
        self.saving() || state.pending_presentation_restore().is_some()
    }
    pub(crate) fn ready_to_draw(&self, state: &play::PlayState) -> bool {
        state.pending_presentation_restore().is_none_or(|epoch| {
            self.restore
                .as_ref()
                .is_some_and(|r| r.epoch == epoch && r.ready)
        })
    }
    pub(crate) fn restore_submitted(
        &mut self,
        state: &mut play::PlayState,
        audio: Option<&music::Bgm>,
        active: bool,
    ) -> Result<(), String> {
        let Some(epoch) = state.pending_presentation_restore() else {
            return Ok(());
        };
        // One storage request at a time: a save asked for in this very frame
        // is answered first, and the world is released on a later frame.
        if state.storage_pending() {
            return Ok(());
        }
        let restored = self
            .restore
            .as_ref()
            .filter(|r| r.epoch == epoch && r.ready)
            .ok_or("restored frame submitted before presentation was ready")?;
        if let Some(stream) = restored.worker {
            let audio = audio.ok_or("restored Fire audio disappeared before publication")?;
            if !audio.fire_restore_committed(stream)? {
                return Err("restored Fire audio lost its commit acknowledgement".into());
            }
        }
        state.finish_presentation_restore(epoch)?;
        if let Some(stream) = restored.worker {
            let audio = audio.ok_or("restored Fire audio disappeared before publication")?;
            audio.active(active);
            if !audio.release_fire_restore(stream) {
                return Err("restored Fire worker could not be released".into());
            }
        }
        self.restore = None;
        Ok(())
    }
    #[cfg(test)]
    pub(crate) fn save_retry_count(&self) -> u8 {
        self.save.as_ref().map_or(0, |save| save.retries)
    }
    pub(crate) fn saving(&self) -> bool {
        self.save.is_some()
    }
    /// A completed/aborted Host transaction, not merely a submitted commit,
    /// releases the source audio fence. Hidden windows can poll this too.
    pub(crate) fn poll_save(
        &mut self,
        state: &mut play::PlayState,
        source: Option<&avatar::Playback>,
        npcs: &[SceneNpc],
        effects: &effects::Effects,
    ) {
        if !state.storage_pending() {
            if let Some(save) = self.save.take() {
                if let Some(voices) = save.voices {
                    voices.release_source();
                }
            }
            return;
        }
        let Some(save) = self.save.as_mut() else {
            return;
        };
        if save.submitted {
            return;
        }
        if state.weather_save_ticket() != Some(&save.ticket) {
            // The UI deadline may already have submitted an explicit omission.
            // Its source fence remains alive until the Host reports completion.
            save.submitted = true;
            return;
        }
        if save.retry_frame != 0 {
            return;
        }
        let result = (|| -> Result<(), String> {
            if let Some(fence) = &mut save.fence {
                let voices = match fence.try_take_classified() {
                    Ok(Some(voices)) => voices,
                    Ok(None) => return Ok(()),
                    Err(audio::playback::checkpoint::CaptureFailure::CensusChanged)
                        if save.retries < 4 =>
                    {
                        save.fence = None;
                        save.retries += 1;
                        save.retry_frame = 1;
                        return Ok(());
                    }
                    Err(error) => return Err(error.to_string()),
                };
                save.voices = Some(voices);
                save.fence = None;
            }
            let poses = crate::collect_action_poses(state, source, npcs);
            save.capture = fire_restore::capture(
                state,
                source,
                npcs,
                effects,
                &poses,
                save.voices
                    .as_ref()
                    .map(effects::voices::CapturedFireVoices::detached),
            )?;
            let payload = match &save.capture {
                Some(capture) => Some(presentation_checkpoint::encode_with_fire(
                    save.weather.as_deref(),
                    &save.mammets,
                    capture.bytes(),
                )?),
                None => presentation_checkpoint::encode(save.weather.as_deref(), &save.mammets)?,
            };
            // A missing optional payload still has to submit the Host commit.
            state.finish_weather_save(Ok(payload));
            save.submitted = true;
            Ok(())
        })();
        if let Err(error) = result {
            log::warn!("optional Fire capture unavailable: {error}");
            // Preserve independent weather/Mammet support when Fire refuses.
            state.finish_weather_save(presentation_checkpoint::encode(
                save.weather.as_deref(),
                &save.mammets,
            ));
            save.submitted = true;
        }
    }

    /// Only real worker callbacks change here. The controller/particle clock
    /// and pending reaction/haptic events remain exactly at the saved Host tick.
    pub(crate) fn reconcile_save_frame(
        &mut self,
        state: &mut play::PlayState,
        effects: &mut effects::Effects,
        audio: Option<&music::Bgm>,
        eye: glam::Vec3,
    ) {
        let Some(save) = self
            .save
            .as_mut()
            .filter(|save| !save.submitted && save.retry_frame == 1)
        else {
            return;
        };
        let result = audio
            .ok_or_else(|| "Fire retry audio unavailable".to_string())
            .and_then(|audio| effects.reconcile_fire_capture_audio(state, eye, audio));
        match result {
            Ok(()) => save.retry_frame = 2,
            Err(error) => {
                log::warn!("Fire capture retry refused: {error}");
                state.finish_weather_save(presentation_checkpoint::encode(
                    save.weather.as_deref(),
                    &save.mammets,
                ));
                save.submitted = true;
            }
        }
    }

    /// Call only after a successful ordinary world submission, before any
    /// further effect/controller service, while the exact SaveTicket is held.
    pub(crate) fn capture_submitted(
        &mut self,
        state: &mut play::PlayState,
        source: Option<&avatar::Playback>,
        npcs: &[SceneNpc],
        effects: &effects::Effects,
        audio: Option<&music::Bgm>,
        weather: Option<&crate::weather::Weather>,
    ) {
        if let Some(save) = self.save.as_mut() {
            if save.submitted || save.retry_frame != 2 {
                return;
            }
            match audio
                .ok_or_else(|| "Fire retry audio unavailable".to_string())
                .and_then(|audio| effects.begin_owned_fire_voice_capture(audio))
            {
                Ok(fence) => {
                    save.fence = fence;
                    save.retry_frame = 0;
                    self.poll_save(state, source, npcs, effects);
                }
                Err(error) => {
                    log::warn!("Fire capture retry fence refused: {error}");
                    state.finish_weather_save(presentation_checkpoint::encode(
                        save.weather.as_deref(),
                        &save.mammets,
                    ));
                    save.submitted = true;
                }
            }
            return;
        }
        let Some(ticket) = state.weather_save_ticket().cloned() else {
            return;
        };
        if ticket.tick != state.clock.ticks() || state.event_pose.is_some() {
            state.finish_weather_save(Err("capture differs from frozen host frame".into()));
            self.save = Some(Save {
                ticket,
                fence: None,
                voices: None,
                capture: None,
                weather: None,
                mammets: Vec::new(),
                submitted: true,
                retries: 0,
                retry_frame: 0,
            });
            return;
        }
        let weather = weather.and_then(|weather| match weather.checkpoint_bytes() {
            Ok(bytes) => Some(bytes),
            Err(error) => {
                log::warn!("optional weather capture unavailable: {error}");
                None
            }
        });
        let mammets = npcs
            .iter()
            .filter_map(|npc| npc.animation.mammet_corpse_checkpoint(state, npc.id))
            .collect();
        let fence = if fire_checkpoint::target_id(state).is_some() {
            audio
                .map(|audio| effects.begin_owned_fire_voice_capture(audio))
                .transpose()
                .map(Option::flatten)
        } else {
            Ok(None)
        };
        match fence {
            Ok(fence) => {
                self.save = Some(Save {
                    ticket,
                    fence,
                    voices: None,
                    capture: None,
                    weather,
                    mammets,
                    submitted: false,
                    retries: 0,
                    retry_frame: 0,
                });
                self.poll_save(state, source, npcs, effects);
            }
            Err(error) => {
                log::warn!("Fire source fence unavailable: {error}");
                state.finish_weather_save(presentation_checkpoint::encode(
                    weather.as_deref(),
                    &mammets,
                ));
                // Keep CPU/controllers frozen through even this omitted commit.
                self.save = Some(Save {
                    ticket,
                    fence: None,
                    voices: None,
                    capture: None,
                    weather,
                    mammets,
                    submitted: true,
                    retries: 0,
                    retry_frame: 0,
                });
            }
        }
    }
}

impl crate::App {
    pub(crate) fn presentation_frozen(&self) -> bool {
        matches!(&self.mode, Some(crate::Mode::Play { state, .. }) if self.presentation.frozen(state))
    }
    /// Poll before any cutscene, controller, effect, camera or sound service.
    /// Even missing capsules replace the previous epoch's presentation owners.
    pub(crate) fn sync_presentation(&mut self) -> Result<bool, String> {
        let Some(crate::Mode::Play {
            state,
            animation,
            npcs,
            effects,
            session,
            ..
        }) = &mut self.mode
        else {
            return Ok(false);
        };
        state.poll_storage();
        self.presentation
            .poll_save(state, animation.as_deref(), npcs, effects);
        if self.presentation.saving() {
            return Ok(true);
        }
        let Some(epoch) = state.pending_presentation_restore() else {
            return Ok(false);
        };
        if self
            .presentation
            .restore
            .as_ref()
            .is_none_or(|r| r.epoch != epoch)
        {
            if let Some(stream) = self.presentation.restore.as_ref().and_then(|r| r.worker) {
                if let Some(audio) = &self.bgm {
                    audio.retire_fire_stream(stream);
                }
            }
            self.cutscene = None;
            // The dropped event's set-aside residents return.
            crate::play::return_event_cast(state);
            for npc in self.parked_residents.drain(..) {
                if state.town_residents.contains(&npc.id) && !npcs.iter().any(|n| n.id == npc.id) {
                    npcs.push(npc);
                }
            }
            self.event_request = None;
            self.event_scene = None;
            self.event_scene_failed = None;
            if let Some(effects) = &mut self.area_effects {
                effects.retire(self.bgm.as_ref());
            }
            if let Some(audio) = &mut self.bgm {
                audio.set_event_track(None);
            }
            state.event_pose = None;
            self.last_hp = Some(state.shown_player_hp());
            self.last_target = state.selected_target;
            self.last_reaction = state.player_reactions(None, false).1;
            self.level_visual_seen = Some(state.shown_battle().back().map(|e| e.sequence));
            self.mission_cues = state.mission_cues(None).1;
            crate::clear_held_input(&mut self.keys, &mut self.autorun);
            self.orbit_drag = false;
            if let Some(weather) = &mut self.weather {
                weather.reset();
            }
            let mut fire = None;
            let mut mammets = Vec::new();
            if let Some(capsule) = state.restored_weather() {
                match presentation_checkpoint::decode(capsule.payload()) {
                    Ok(saved) => {
                        fire = saved.fire_candidate.map(<[u8]>::to_vec);
                        mammets = saved.mammets;
                        if let (Some(weather), Some(bytes)) = (&mut self.weather, saved.weather) {
                            if let Err(error) =
                                weather.restore_checkpoint_bytes_at(bytes, capsule.tick())
                            {
                                log::warn!("saved weather unavailable: {error}");
                                weather.reset();
                            }
                        }
                    }
                    Err(error) => log::warn!("saved optional presentation unavailable: {error}"),
                }
            }
            let retiring = matches!(
                effects.reset_owned_for_restore(self.bgm.as_ref()),
                effects::OwnedRestoreStatus::PendingAudioRetirement
            );
            self.presentation.restore = Some(Restore {
                epoch,
                retiring,
                candidate: None,
                fire,
                mammets,
                stage: None,
                attempted: false,
                published: false,
                worker: None,
                ready: false,
            });
        }
        let restored = self.presentation.restore.as_mut().unwrap();
        if restored.ready {
            return Ok(true);
        }
        if restored.retiring {
            if matches!(
                effects.poll_owned_restore(self.bgm.as_ref()),
                effects::OwnedRestoreStatus::PendingAudioRetirement
            ) {
                return Ok(true);
            }
            restored.retiring = false;
        }
        if restored.published {
            if let Some(stream) = restored.worker {
                let result = self
                    .bgm
                    .as_ref()
                    .ok_or_else(|| "restored audio stream unavailable".to_string())
                    .and_then(|audio| audio.fire_restore_committed(stream));
                match result {
                    Ok(false) => return Ok(true),
                    Ok(true) => (),
                    Err(error) => {
                        log::warn!(
                            "restored Fire audio failed; rebuilding ordinary presentation: {error}"
                        );
                        if let Some(audio) = &self.bgm {
                            audio.retire_fire_stream(stream);
                        }
                        restored.worker = None;
                        restored.fire = None;
                        restored.published = false;
                        restored.attempted = true;
                        restored.retiring = matches!(
                            effects.reset_owned_for_restore(self.bgm.as_ref()),
                            effects::OwnedRestoreStatus::PendingAudioRetirement
                        );
                        return Ok(true);
                    }
                }
            }
            restored.ready = true;
            return Ok(true);
        }
        let ctx = self.ctx.as_ref().ok_or("restore GPU unavailable")?;
        let gpu = || fire_restore::Gpu {
            device: &ctx.device,
            queue: &ctx.queue,
            format: ctx.config.format,
        };
        if restored.candidate.is_none() {
            if state.model_height_of() != Some(session.appearance())
                || state.model_height_look() != Some(session.look())
            {
                state.set_player_presentation(session.appearance(), session.look(), None);
            }
            restored.candidate = Some(fire_restore::reset::stage_reset(
                state,
                session,
                animation.as_deref(),
                npcs,
                &restored.mammets,
                self.cast_motions.as_ref(),
                gpu(),
            )?);
        }
        let candidate = restored.candidate.as_mut().unwrap();
        candidate.validate(state, session)?;
        let (appearance, look, height) = candidate.player_presentation();
        state.set_player_presentation(appearance, look, height);
        if !restored.attempted {
            restored.attempted = true;
            if let Some(bytes) = &restored.fire {
                match fire_restore::stage(
                    bytes,
                    state,
                    candidate.source.as_deref(),
                    &candidate.npcs,
                    effects,
                    self.bgm.as_ref(),
                ) {
                    Ok(stage) => restored.stage = Some(stage),
                    Err(error) => log::warn!(
                        "saved Fire unavailable; ordinary presentation restored: {error}"
                    ),
                }
            }
        }
        let mut worker_to_publish = None;
        if let Some(stage) = &mut restored.stage {
            match stage.try_take() {
                Ok(None) => return Ok(true),
                Ok(Some(pending)) => {
                    match candidate.overlay_fire(pending, state, session, effects, gpu()) {
                        Ok(worker) => {
                            if let Some(worker) = worker {
                                worker_to_publish = Some(worker);
                            }
                        }
                        Err(error) => log::warn!("saved Fire GPU publication refused: {error}"),
                    }
                }
                Err(error) => log::warn!("saved Fire staging failed: {error}"),
            }
            restored.stage = None;
        }
        let candidate = restored.candidate.take().unwrap();
        let Some(crate::Mode::Play {
            animation,
            npcs,
            actor,
            preview,
            weapon,
            weapon_item,
            sidearm,
            ..
        }) = &mut self.mode
        else {
            unreachable!()
        };
        candidate.publish(fire_restore::reset::Destination {
            source: animation,
            npcs,
            actor,
            preview,
            weapon,
            weapon_item,
            sidearm,
        });
        if let Some(worker) = worker_to_publish {
            // Staging requires this same immutably retained Bgm when voices exist.
            let audio = self.bgm.as_ref().expect("voice stage retained its Bgm");
            restored.worker = Some(worker.stream());
            audio.publish_fire_restore(worker);
        }
        restored.published = true;
        restored.ready = restored.worker.is_none();
        Ok(true)
    }
}
