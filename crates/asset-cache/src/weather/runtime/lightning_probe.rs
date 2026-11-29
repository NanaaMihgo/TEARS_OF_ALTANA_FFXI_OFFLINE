//! Explicit probe: one atomic actual-Owners tick with supplied visibility.
//! No cache admission, historical-depth substitution or live integration.
use super::*;
use crate::original_emote_particle::weather::lightning_candidate::{
    Answer, Input, Pending, Progress, Replay, Request, MAX_QUERIES,
};
use std::sync::atomic::{AtomicU64, Ordering};

static NONCE: AtomicU64 = AtomicU64::new(1);

/// Construct a single explicit owned probe owner without adopting a cache.
/// The source token is derived from the exact decoded inputs, but is only a
/// consistency fingerprint, not authentication. No launcher uses this.
pub fn owned_wez4(root: &std::path::Path, start: u64) -> Result<Owners, String> {
    let (candidate, source) =
        crate::original_emote_particle::weather::lightning_candidate::Candidate::probe_owned_owner(
            root, start,
        )?;
    let selection = Selection {
        area: 26,
        tag: *b"thdr",
        source,
    };
    let simulation = candidate.into_probe_simulation();
    let set = simulation.probe_source();
    Ok(Owners {
        owners: vec![Owner {
            selection,
            start,
            total: 0,
            remaining: 0,
            set,
            simulation,
            audio: None,
            scheduler: Default::default(),
        }],
        tick: Some(start),
        events: Vec::new(),
    })
}

/// Holds the real owner set exclusively while a tick is unresolved. Each
/// answer replays the existing owner loop against a fresh whole-owner clone.
pub struct OwnerTick<'a> {
    owners: &'a mut Owners,
    host_tick: u64,
    target: usize,
    after_retirement: usize,
    pending: Pending,
    complete: bool,
}
impl<'a> OwnerTick<'a> {
    pub fn begin(
        owners: &'a mut Owners,
        target: usize,
        host_tick: u64,
        input: Input,
    ) -> Result<(Self, Progress), String> {
        let now = owners.tick.ok_or("owner clock not initialized")?;
        if now.checked_add(1) != Some(host_tick) {
            return Err("probe requires exactly one host tick".into());
        }
        let owner = owners.owners.get(target).ok_or("missing probe owner")?;
        let expected_local = u32::try_from(
            host_tick
                .checked_sub(owner.start)
                .ok_or("owner starts in future")?,
        )
        .map_err(|_| "owner local tick overflow")?;
        if input.tick != expected_local
            || input.tick
                != owner
                    .simulation
                    .tick()
                    .checked_add(1)
                    .ok_or("owner tick overflow")?
            || input.owner != owner.selection.identity()
            || input.owner_generation
                != owner
                    .start
                    .checked_add(1)
                    .ok_or("owner generation overflow")?
            || input.source_identity != owner.selection.source
            || input.scene_epoch == 0
            || input.owner == 0
            || input.owner_generation == 0
            || input.source_identity == 0
            || input.frame == 0
            || input.viewport[0] == 0
            || input.viewport[1] == 0
            || input.viewport[0] > 16384
            || input.viewport[1] > 16384
            || input.projection.iter().any(|v| !v.is_finite())
            || !glam::Mat4::from_cols_array(&input.projection)
                .determinant()
                .is_finite()
            || glam::Mat4::from_cols_array(&input.projection)
                .determinant()
                .abs()
                < 1e-8
            || !input.camera.view.is_finite()
            || !input.camera.view.determinant().is_finite()
            || input.camera.view.determinant().abs() <= 1e-6
            || !input.camera.distance.is_finite()
            || input.camera.distance <= 0.
            || !input.focal.is_finite()
            || input.focal <= 0.
            || !input.day_phase.is_finite()
            || !(0. ..=1.).contains(&input.day_phase)
            || input
                .light
                .is_some_and(|v| v.iter().any(|x| !x.is_finite()))
        {
            return Err("invalid or stale owner probe input".into());
        }
        let cut = owners
            .owners
            .iter()
            .enumerate()
            .rfind(|(i, o)| *i > 0 && o.remaining == 0)
            .map_or(0, |(i, _)| i);
        if target < cut {
            return Err("probe owner retires before requested tick".into());
        }
        if owners.owners.iter().enumerate().any(|(i, o)| {
            i != target
                && o.set
                    .generators
                    .iter()
                    .any(|g| g.ops[2].iter().any(|op| matches!(op.code, 0x53 | 0x60)))
        }) {
            return Err("multiple lightning owners are not supported by this probe".into());
        }
        let mut nonce = NONCE.load(Ordering::Relaxed);
        loop {
            let next = nonce.checked_add(1).ok_or("probe nonce exhausted")?;
            match NONCE.compare_exchange_weak(nonce, next, Ordering::Relaxed, Ordering::Relaxed) {
                Ok(_) => break,
                Err(current) => nonce = current,
            }
        }
        let pending = Pending {
            input,
            nonce,
            answers: Vec::new(),
            requested: None,
        };
        let mut tx = Self {
            owners,
            host_tick,
            target,
            after_retirement: target - cut,
            pending,
            complete: false,
        };
        let progress = tx.replay()?;
        Ok((tx, progress))
    }
    pub fn answer(&mut self, answer: Answer) -> Result<Progress, String> {
        if self.complete
            || self.pending.requested.as_ref() != Some(&answer.request)
            || !answer.sort.is_finite()
        {
            return Err("stale, duplicate or invalid owner probe answer".into());
        }
        if self.pending.answers.len() >= MAX_QUERIES {
            return Err("owner probe query cap reached".into());
        }
        self.pending.answers.push(answer);
        match self.replay() {
            Ok(progress) => Ok(progress),
            Err(error) => {
                self.pending.answers.pop();
                Err(error)
            }
        }
    }
    fn replay(&mut self) -> Result<Progress, String> {
        let mut next = self.owners.clone();
        next.owners[self.target]
            .simulation
            .set_probe_replay(Replay::new(&self.pending));
        next.advance_to_at(
            self.host_tick,
            self.pending.input.camera,
            self.pending.input.light,
            self.pending.input.day_phase,
        )?;
        let replay = next
            .owners
            .get_mut(self.after_retirement)
            .ok_or("probe owner unexpectedly retired")?
            .simulation
            .take_probe_replay()
            .ok_or("owner probe replay missing")?;
        if let Some(error) = replay.error {
            return Err(error);
        }
        if let Some(request) = replay.missing {
            self.pending.requested = Some(request.clone());
            return Ok(Progress::Need(request));
        }
        if replay.cursor != self.pending.answers.len() {
            return Err("unused owner probe answer".into());
        }
        *self.owners = next;
        self.pending.requested = None;
        self.complete = true;
        Ok(Progress::Committed {
            tick: self.pending.input.tick,
            rgba: replay.rgba,
        })
    }
    pub fn request(&self) -> Option<&Request> {
        self.pending.requested.as_ref()
    }
}

/// Owns a private probe owner set across asynchronous event-loop turns. This
/// does not adopt it into Weather or make its source checkpoint-compatible.
pub struct SuspendedOwnerTick {
    owners: Owners,
    host_tick: u64,
    target: usize,
    after_retirement: usize,
    pending: Pending,
    complete: bool,
    invalidated: bool,
}
/// Bitwise identity for the complete bounded frame/tick input.
pub fn same_input(a: Input, b: Input) -> bool {
    let same = |a: f32, b: f32| a.to_bits() == b.to_bits();
    a.tick == b.tick
        && a.scene_epoch == b.scene_epoch
        && a.owner == b.owner
        && a.owner_generation == b.owner_generation
        && a.source_identity == b.source_identity
        && a.frame == b.frame
        && a.viewport == b.viewport
        && a.projection
            .iter()
            .zip(b.projection)
            .all(|(x, y)| same(*x, y))
        && a.camera
            .view
            .to_cols_array()
            .iter()
            .zip(b.camera.view.to_cols_array())
            .all(|(x, y)| same(*x, y))
        && same(a.camera.distance, b.camera.distance)
        && same(a.focal, b.focal)
        && match (a.light, b.light) {
            (Some(x), Some(y)) => x.into_iter().zip(y).all(|(x, y)| same(x, y)),
            (None, None) => true,
            _ => false,
        }
        && same(a.day_phase, b.day_phase)
        && a.base_rgba == b.base_rgba
}
impl SuspendedOwnerTick {
    /// Failure returns the original owner set, so validation cannot lose state.
    pub fn begin(
        mut owners: Owners,
        target: usize,
        host_tick: u64,
        input: Input,
    ) -> Result<(Self, Progress), (Owners, String)> {
        let begun =
            OwnerTick::begin(&mut owners, target, host_tick, input).map(|(tx, progress)| {
                (
                    tx.after_retirement,
                    tx.pending.clone(),
                    tx.complete,
                    progress,
                )
            });
        match begun {
            Ok((after_retirement, pending, complete, progress)) => Ok((
                Self {
                    owners,
                    host_tick,
                    target,
                    after_retirement,
                    pending,
                    complete,
                    invalidated: false,
                },
                progress,
            )),
            Err(error) => Err((owners, error)),
        }
    }
    /// A changed presentation input invalidates this transaction permanently;
    /// cancel it and start a new tick with a fresh nonce and depth snapshot.
    pub fn answer(&mut self, answer: Answer, current: Input) -> Result<Progress, String> {
        self.validate_context(current)?;
        let mut tx = OwnerTick {
            owners: &mut self.owners,
            host_tick: self.host_tick,
            target: self.target,
            after_retirement: self.after_retirement,
            pending: self.pending.clone(),
            complete: self.complete,
        };
        let result = tx.answer(answer);
        self.pending = tx.pending.clone();
        self.complete = tx.complete;
        result
    }
    /// Check freshness before polling an asynchronous producer, including
    /// while the GPU has not completed and no answer exists yet.
    pub fn validate_context(&mut self, current: Input) -> Result<(), String> {
        if self.invalidated {
            return Err("suspended owner tick was invalidated".into());
        }
        if self.complete {
            return Err("suspended owner tick already committed".into());
        }
        if !same_input(self.pending.input, current) {
            self.invalidated = true;
            return Err("suspended owner tick context changed".into());
        }
        Ok(())
    }
    pub fn request(&self) -> Option<&Request> {
        if self.invalidated {
            None
        } else {
            self.pending.requested.as_ref()
        }
    }
    /// Return the untouched owner set after cancellation or invalidation.
    pub fn cancel(self) -> Result<Owners, Box<Self>> {
        if self.complete {
            Err(Box::new(self))
        } else {
            Ok(self.owners)
        }
    }
    /// Retrieve the owner set only after its entire tick committed.
    pub fn finish(self) -> Result<Owners, Box<Self>> {
        if self.complete && !self.invalidated {
            Ok(self.owners)
        } else {
            Err(Box::new(self))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::original_emote_particle::weather::{
        lightning::Coverage, lightning_candidate::Candidate,
    };
    use glam::{Mat4, Vec3};

    fn fixture(root: &std::path::Path) -> (Owners, Input) {
        let cache = crate::weather::bake(root, &[251]).unwrap();
        let rain = &cache.effects[&251][b"rain"];
        let rain_source = Arc::new(rain.particles.clone());
        let selection = Selection {
            area: 26,
            tag: *b"thdr",
            source: 13,
        };
        let target_sim = Candidate::probe_owned_wez4(root, selection.identity() ^ 100)
            .unwrap()
            .into_probe_simulation();
        let target_source = target_sim.probe_source();
        // Probe-only synthetic same-area chain: timing and seeds obey normal
        // owner rules, but siblings deliberately borrow owned area251 rain
        // and the unsupported lightning graph is absent from live caches.
        let sibling = |tag| {
            let selection = Selection {
                area: 26,
                tag,
                source: rain.source,
            };
            Owner {
                selection,
                start: 100,
                total: 1000,
                remaining: 1000,
                set: rain_source.clone(),
                simulation: WeatherSimulation::new(
                    rain_source.clone(),
                    &rain.direct,
                    selection.identity() ^ 100,
                )
                .unwrap(),
                audio: None,
                scheduler: Default::default(),
            }
        };
        let owners = Owners {
            owners: vec![
                sibling(*b"rai1"),
                Owner {
                    selection,
                    start: 100,
                    total: 1000,
                    remaining: 1000,
                    set: target_source,
                    simulation: target_sim,
                    audio: None,
                    scheduler: Default::default(),
                },
                sibling(*b"rai2"),
            ],
            tick: Some(100),
            events: Vec::new(),
        };
        let input = Input {
            tick: 1,
            scene_epoch: 10,
            owner: selection.identity(),
            owner_generation: 101,
            source_identity: selection.source,
            frame: 10001,
            viewport: [640, 480],
            projection: Mat4::IDENTITY.to_cols_array(),
            camera: Camera {
                view: Mat4::from_translation(Vec3::new(0., 75., -100.)),
                distance: 150.,
            },
            focal: 1.,
            light: None,
            day_phase: 0.,
            base_rgba: [0, 0, 0, 128],
        };
        (owners, input)
    }

    #[test]
    fn actual_owners_replay_commits_all_siblings_counters_rng_and_audio_together() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let (mut owners, input) = fixture(std::path::Path::new(&root));
        assert!(OwnerTick::begin(&mut owners, 1, 102, input).is_err());
        let mut absent = input;
        absent.frame = 0;
        assert!(OwnerTick::begin(&mut owners, 1, 101, absent).is_err());
        let mut stale = input;
        stale.tick += 1;
        assert!(OwnerTick::begin(&mut owners, 1, 101, stale).is_err());
        let mut overflow = input;
        overflow.projection = Mat4::from_diagonal(glam::Vec4::splat(1e30)).to_cols_array();
        assert!(overflow.projection.iter().all(|v| v.is_finite()));
        assert!(
            OwnerTick::begin(&mut owners, 1, 101, overflow).is_err(),
            "finite matrix with overflowing determinant is invalid"
        );
        overflow.projection = [1e30; 16];
        assert!(!Mat4::from_cols_array(&overflow.projection)
            .determinant()
            .is_finite());
        assert!(OwnerTick::begin(&mut owners, 1, 101, overflow).is_err());
        let mut overflow_view = input;
        overflow_view.camera.view = Mat4::from_diagonal(glam::Vec4::splat(1e30));
        assert!(OwnerTick::begin(&mut owners, 1, 101, overflow_view).is_err());
        let before = format!("{owners:?}");
        let (mut tx, progress) = OwnerTick::begin(&mut owners, 1, 101, input).unwrap();
        let request = match progress {
            Progress::Need(q) => q,
            _ => panic!("owned 53 must pend"),
        };
        assert_eq!(
            format!("{:?}", tx.owners),
            before,
            "all siblings, clocks, RNG, and audio stay unchanged"
        );
        let mut wrong = request.clone();
        wrong.frame += 1;
        assert!(tx
            .answer(Answer {
                request: wrong,
                sort: 0.,
                coverage: Coverage::from_samples(64).unwrap()
            })
            .is_err());
        assert_eq!(format!("{:?}", tx.owners), before);
        let answer = Answer {
            request,
            sort: 0.,
            coverage: Coverage::from_samples(64).unwrap(),
        };
        assert!(matches!(
            tx.answer(answer.clone()).unwrap(),
            Progress::Committed { tick: 1, .. }
        ));
        assert!(tx.answer(answer).is_err(), "duplicate cannot commit twice");
        drop(tx);
        assert_eq!(owners.tick(), Some(101));
        assert_eq!(
            owners
                .counters()
                .iter()
                .map(|(_, _, _, remaining)| *remaining)
                .collect::<Vec<_>>(),
            [975, 975, 975]
        );
        assert!(owners.owners.iter().all(|o| o.simulation.tick() == 1));
        assert!(
            owners.owners[0].simulation.live_particles() > 0
                && owners.owners[2].simulation.live_particles() > 0
        );
        assert_eq!(owners.owners[1].simulation.drain_probe_sounds().len(), 2);
        assert!(owners.owners[1].simulation.drain_probe_sounds().is_empty());
    }

    #[test]
    fn actual_owner_retirement_is_rolled_back_until_pending_tick_commits() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let (mut owners, input) = fixture(std::path::Path::new(&root));
        // Inject the existing loop's retirement boundary deliberately; this
        // synthetic setup does not claim a checkpoint-valid prior history.
        owners.owners[1].remaining = 0;
        let before = format!("{owners:?}");
        let (mut tx, progress) = OwnerTick::begin(&mut owners, 1, 101, input).unwrap();
        let request = match progress {
            Progress::Need(q) => q,
            _ => panic!("owned 53 must pend"),
        };
        assert_eq!(format!("{:?}", tx.owners), before);
        assert!(matches!(
            tx.answer(Answer {
                request,
                sort: 0.,
                coverage: Coverage::from_samples(64).unwrap()
            })
            .unwrap(),
            Progress::Committed { .. }
        ));
        drop(tx);
        assert_eq!(owners.owner_count(), 2);
        assert_eq!(owners.owners[0].selection.tag, *b"thdr");
        assert_eq!(owners.owners[1].selection.tag, *b"rai2");
        assert_eq!(owners.tick(), Some(101));
    }

    #[test]
    fn dropped_tick_nonce_and_multiple_query_replay_keep_every_owner_atomic() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let path = std::path::Path::new(&root);
        let (mut owners, input) = fixture(path);
        let sim =
            Candidate::probe_owned_two_queries(path, owners.owners[1].selection.identity() ^ 100)
                .unwrap()
                .into_probe_simulation();
        owners.owners[1].set = sim.probe_source();
        owners.owners[1].simulation = sim;
        let before = format!("{owners:?}");
        let (tx, progress) = OwnerTick::begin(&mut owners, 1, 101, input).unwrap();
        let old = match progress {
            Progress::Need(q) => q,
            _ => panic!("first query expected"),
        };
        drop(tx);
        assert_eq!(
            format!("{owners:?}"),
            before,
            "dropping pending work cancels without side effects"
        );
        let (mut tx, progress) = OwnerTick::begin(&mut owners, 1, 101, input).unwrap();
        let first = match progress {
            Progress::Need(q) => q,
            _ => panic!("first query expected"),
        };
        assert_ne!(old.nonce, first.nonce);
        let coverage = Coverage::from_samples(64).unwrap();
        assert!(
            tx.answer(Answer {
                request: old,
                sort: 0.,
                coverage
            })
            .is_err(),
            "old ticket nonce must not answer a retry"
        );
        let accepted = Answer {
            request: first,
            sort: 0.,
            coverage,
        };
        let second = match tx.answer(accepted.clone()).unwrap() {
            Progress::Need(q) => q,
            _ => panic!("second query expected"),
        };
        assert_ne!(accepted.request.particle, second.particle);
        assert_eq!(
            format!("{:?}", tx.owners),
            before,
            "an accepted first answer is still private"
        );
        assert!(
            tx.answer(accepted).is_err(),
            "first answer cannot answer a second request"
        );
        assert!(
            tx.answer(Answer {
                request: second.clone(),
                sort: f32::NAN,
                coverage
            })
            .is_err(),
            "failed answer must preserve pending replay"
        );
        assert_eq!(tx.request(), Some(&second));
        assert_eq!(format!("{:?}", tx.owners), before);
        // Deliberately corrupt the retained first answer to force a failure
        // *inside* replay after an answer had previously been accepted.
        tx.pending.answers[0].request.frame += 1;
        assert!(tx
            .answer(Answer {
                request: second.clone(),
                sort: 0.,
                coverage
            })
            .is_err());
        assert_eq!(
            tx.pending.answers.len(),
            1,
            "failed replay must discard only the attempted answer"
        );
        assert_eq!(tx.request(), Some(&second));
        assert_eq!(format!("{:?}", tx.owners), before);
        tx.pending.answers[0].request.frame -= 1;
        assert!(matches!(
            tx.answer(Answer {
                request: second,
                sort: 0.,
                coverage
            })
            .unwrap(),
            Progress::Committed { tick: 1, .. }
        ));
        drop(tx);
        assert_eq!(owners.tick(), Some(101));
        assert!(owners.owners.iter().all(|o| o.simulation.tick() == 1));
    }

    #[test]
    fn suspended_owner_tick_invalidates_changed_frame_and_returns_unchanged_state() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let (owners, input) = fixture(std::path::Path::new(&root));
        let before = format!("{owners:?}");
        let coverage = Coverage::from_samples(64).unwrap();
        for which in 0..8 {
            let (mut suspended, progress) =
                match SuspendedOwnerTick::begin(owners.clone(), 1, 101, input) {
                    Ok(v) => v,
                    Err(_) => panic!("probe must begin"),
                };
            let request = match progress {
                Progress::Need(q) => q,
                _ => panic!("owned query expected"),
            };
            let answer = Answer {
                request,
                sort: 0.,
                coverage,
            };
            let mut changed = input;
            match which {
                0 => changed.frame += 1,
                1 => changed.scene_epoch += 1,
                2 => changed.tick += 1,
                3 => changed.viewport[0] += 1,
                4 => changed.camera.view = Mat4::from_translation(Vec3::X) * changed.camera.view,
                5 => changed.projection[0] += 0.01,
                6 => changed.owner_generation += 1,
                _ => changed.day_phase = 0.5,
            }
            assert!(suspended.answer(answer.clone(), changed).is_err());
            assert!(suspended.request().is_none());
            assert!(
                suspended.answer(answer, input).is_err(),
                "stale frame stays invalid after context returns"
            );
            let restored = match suspended.cancel() {
                Ok(v) => v,
                Err(_) => panic!("pending owner must cancel"),
            };
            assert_eq!(format!("{restored:?}"), before);
        }
        let (suspended, progress) = match SuspendedOwnerTick::begin(owners, 1, 101, input) {
            Ok(v) => v,
            Err(_) => panic!("probe must begin"),
        };
        let old = match progress {
            Progress::Need(q) => q,
            _ => panic!("owned query expected"),
        };
        let owners = match suspended.cancel() {
            Ok(v) => v,
            Err(_) => panic!("cancel must return owners"),
        };
        let (mut retry, progress) = match SuspendedOwnerTick::begin(owners, 1, 101, input) {
            Ok(v) => v,
            Err(_) => panic!("retry must begin"),
        };
        let fresh = match progress {
            Progress::Need(q) => q,
            _ => panic!("fresh query expected"),
        };
        assert_ne!(old.nonce, fresh.nonce);
        assert!(retry
            .answer(
                Answer {
                    request: old,
                    sort: 0.,
                    coverage
                },
                input
            )
            .is_err());
        assert!(matches!(
            retry
                .answer(
                    Answer {
                        request: fresh,
                        sort: 0.,
                        coverage
                    },
                    input
                )
                .unwrap(),
            Progress::Committed { tick: 1, .. }
        ));
        let committed = match retry.finish() {
            Ok(v) => v,
            Err(_) => panic!("complete transaction must finish"),
        };
        assert_eq!(committed.tick(), Some(101));
    }

    #[test]
    fn probe_owner_is_rejected_by_existing_checkpoint_without_changing_normal_cache() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let root = std::path::Path::new(&root);
        let cache = crate::weather::bake(root, &[26]).unwrap();
        let before = cache.clone();
        let mut owners = owned_wez4(root, 0).unwrap();
        let selected = owners.selected().unwrap();
        let input = Input {
            tick: 1,
            scene_epoch: 10,
            owner: selected.identity(),
            owner_generation: 1,
            source_identity: selected.source,
            frame: 101,
            viewport: [64, 64],
            projection: Mat4::IDENTITY.to_cols_array(),
            camera: Camera {
                view: Mat4::from_translation(Vec3::new(0., 75., -100.)),
                distance: 150.,
            },
            focal: 1.,
            light: None,
            day_phase: 0.,
            base_rgba: [0, 0, 0, 128],
        };
        let mut rejected = crate::weather::checkpoint::Writer::default();
        let error = owners.encode_state(&mut rejected, &cache).unwrap_err();
        assert!(
            error.contains("particles differ from cache"),
            "unexpected probe checkpoint rejection: {error}"
        );
        let (mut tx, progress) = OwnerTick::begin(&mut owners, 0, 1, input).unwrap();
        let request = match progress {
            Progress::Need(q) => q,
            _ => panic!("owned query expected"),
        };
        assert!(matches!(
            tx.answer(Answer {
                request,
                sort: 0.,
                coverage: Coverage::from_samples(64).unwrap()
            })
            .unwrap(),
            Progress::Committed { tick: 1, .. }
        ));
        drop(tx);
        let mut rejected = crate::weather::checkpoint::Writer::default();
        assert!(owners
            .encode_state(&mut rejected, &cache)
            .unwrap_err()
            .contains("particles differ from cache"));

        let effect = &cache.effects[&26][b"thdr"];
        let selection = Selection {
            area: 26,
            tag: *b"thdr",
            source: effect.source,
        };
        let mut ordinary = Owners::default();
        ordinary
            .select_at(selection, Some(effect), 0, 0, input.camera, None, 0.)
            .unwrap();
        let mut accepted = crate::weather::checkpoint::Writer::default();
        ordinary.encode_state(&mut accepted, &cache).unwrap();
        assert_eq!(
            cache, before,
            "probe conversion and rejection must not alter the production cache"
        );
    }
}
