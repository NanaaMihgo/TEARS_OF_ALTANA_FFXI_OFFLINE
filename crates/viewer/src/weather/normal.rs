//! Host-clock outdoor presentation. Distribution and duration are authored.
use super::*;
use asset_cache::weather::{
    normal::{Profile, Stamp, TRANSITION_RAW},
    runtime::Selection,
};
type Counter = (Selection, u64, u64, u64, [u8; 4]);
fn advance(counters: &mut Vec<Counter>, from: u64, to: u64) {
    let delta = to - from;
    if delta == 0 {
        return;
    }
    if let Some(cut) = counters
        .iter()
        .enumerate()
        .rfind(|(i, (_, _, _, remaining, _))| *i > 0 && delta > remaining.div_ceil(25))
        .map(|(i, _)| i)
    {
        counters.drain(..cut);
    }
    let amount = (u128::from(delta) * 25).min(u128::from(u64::MAX)) as u64;
    for (_, _, _, remaining, _) in counters {
        *remaining = remaining.saturating_sub(amount);
    }
}
fn weights(counters: &[Counter]) -> Vec<([u8; 4], f32)> {
    let mut remaining = 1.;
    let mut out = Vec::with_capacity(counters.len());
    for (i, (_, _, total, left, lighting)) in counters.iter().enumerate().rev() {
        let blend = if i == 0 || *total == 0 {
            1.
        } else {
            1. - *left as f32 / *total as f32
        };
        out.push((*lighting, remaining * blend));
        remaining *= 1. - blend;
    }
    out.reverse();
    out
}
/// re725: the zone weather schedule driving the normal target. `admitted`
/// holds, per area, the table weathers this cache can present (validated
/// lighting and, when the folder has generators, an accepted graph).
#[derive(Clone, Debug, Default)]
pub(super) struct ZoneSchedule {
    admitted: std::collections::BTreeMap<u16, Vec<u8>>,
    forced: Option<u8>,
}

fn admits(cache: &asset_cache::weather::Cache, area: u16, id: u8) -> bool {
    let Some(tag) = formats::weather::TAGS.get(usize::from(id)) else {
        return false;
    };
    let lit = cache
        .areas
        .get(&area)
        .and_then(|a| a.folders.get(tag))
        .is_some_and(|records| !records.is_empty() && records.iter().all(|r| r.sample().is_ok()));
    match cache.effects.get(&area).and_then(|e| e.get(tag)) {
        None => lit,
        Some(effect) => {
            effect.validate().is_ok()
                && asset_cache::original_emote_particle::weather::WeatherSimulation::new(
                    std::sync::Arc::new(effect.particles.clone()),
                    &effect.direct,
                    0,
                )
                .is_ok()
        }
    }
}

impl Weather {
    /// re725: drive the normal target from the zone weather table
    /// (`viewer::zone_weather`): each slot's weather when this cache admits
    /// it for the area, else the area's baseline. Off restores the re-era
    /// alternation. The profile digests bind the table, so a stamp from the
    /// other policy never matches.
    pub fn set_zone_schedule(&mut self, enabled: bool) {
        self.normal_profiles.clear();
        self.normal_state = None;
        self.zone_schedule = enabled.then(|| ZoneSchedule {
            admitted: std::collections::BTreeMap::new(),
            forced: None,
        });
        let areas: Vec<u16> = self.cache.areas.keys().copied().collect();
        for area in areas {
            // re731: a lazily read area builds its profile when it loads.
            if self.cache.lazy_pending(area) {
                continue;
            }
            self.build_profile(area);
        }
    }
    /// The area's normal profile and (with the zone schedule) the weathers
    /// this cache admits for it, bound into the profile digest.
    pub(super) fn build_profile(&mut self, area: u16) {
        let Some(mut profile) = Profile::build(&self.cache, area) else {
            self.normal_profiles.remove(&area);
            return;
        };
        if self.zone_schedule.is_some() {
            let table = crate::zone_weather::table();
            let ids = table.weathers(area).map_or_else(Vec::new, |weathers| {
                weathers
                    .iter()
                    .map(|(id, _)| *id)
                    .filter(|id| {
                        *id == profile.baseline
                            || profile.precipitation.contains(id)
                            || admits(&self.cache, area, *id)
                    })
                    .collect()
            });
            let mut binding = Vec::from(b"engine-zone-weather-schedule-v1".as_slice());
            binding.extend(profile.digest.to_le_bytes());
            binding.extend(table.digest().to_le_bytes());
            for id in &ids {
                binding.push(*id);
            }
            profile.digest = world_core::area::fingerprint(&binding);
            if let Some(schedule) = &mut self.zone_schedule {
                schedule.admitted.insert(area, ids);
            }
        }
        self.normal_profiles.insert(area, profile);
    }
    /// re725: hold every area at one weather (`FFXI_WEATHER_FORCE`, for
    /// testing) when the area admits it; `None` follows the schedule.
    pub fn set_schedule_override(&mut self, forced: Option<u8>) {
        if let Some(schedule) = &mut self.zone_schedule {
            if schedule.forced != forced {
                schedule.forced = forced;
                self.normal_state = None;
            }
        }
    }
    /// The weathers the zone schedule can show in `area` with this cache.
    pub fn scheduled_weathers(&self, area: u16) -> Option<&[u8]> {
        self.zone_schedule
            .as_ref()?
            .admitted
            .get(&area)
            .map(Vec::as_slice)
    }
    /// The normal target at `tick`: the zone schedule's (re725) or the
    /// re-era alternation.
    pub(super) fn target(&self, profile: &Profile, tick: u64) -> u8 {
        let Some(schedule) = &self.zone_schedule else {
            return profile.target(tick);
        };
        let ok = |id: &u8| {
            schedule
                .admitted
                .get(&profile.area)
                .is_some_and(|ids| ids.contains(id))
        };
        if let Some(id) = schedule.forced.filter(ok) {
            return id;
        }
        crate::zone_weather::table()
            .id_at(profile.area, tick)
            .filter(ok)
            .unwrap_or(profile.baseline)
    }
    pub fn set_normal_mode(&mut self, enabled: bool) {
        if self.normal_enabled != enabled {
            self.normal_state = None;
            self.normal_enabled = enabled;
        }
    }
    fn normal_matches(&self, profile: &Profile, tick: u64) -> bool {
        self.normal_state
            .is_some_and(|s| s.area == profile.area && s.digest == profile.digest && s.tick <= tick)
            && self.owners.tick() == self.normal_state.map(|s| s.tick)
    }
    fn normal_handoff(&self, profile: &Profile, tick: u64) -> bool {
        self.normal_state.is_none()
            && self.owners.tick().is_some_and(|old| old <= tick)
            && self.owners.selected()
                == Some(profile.selection(&self.cache, self.target(profile, tick)))
    }
    fn preview_normal(&self, profile: &Profile, tick: u64) -> Vec<([u8; 4], f32)> {
        let matched = self.normal_matches(profile, tick);
        if !matched && !self.normal_handoff(profile, tick) {
            let selection = profile.selection(&self.cache, self.target(profile, tick));
            return vec![(self.normal_lighting(profile, selection.tag), 1.)];
        }
        let mut counters = self
            .owners
            .counters()
            .into_iter()
            .zip(&self.owner_lighting)
            .map(|((selection, start, total, remaining), (_, tag))| {
                (selection, start, total, remaining, *tag)
            })
            .collect::<Vec<_>>();
        let mut now = self.owners.tick().unwrap();
        // An event/legacy handoff advances its retained context directly. It
        // never invents normal-policy changes while the override owned time.
        if matched {
            for boundary in profile.boundaries(now, tick) {
                advance(&mut counters, now, boundary);
                let selected = profile.selection(&self.cache, self.target(profile, boundary));
                if counters.last().is_none_or(|(s, _, _, _, _)| *s != selected) {
                    counters.push((
                        selected,
                        boundary,
                        TRANSITION_RAW,
                        TRANSITION_RAW,
                        self.normal_lighting(profile, selected.tag),
                    ));
                }
                now = boundary;
            }
        }
        advance(&mut counters, now, tick);
        weights(&counters)
    }
    fn normal_lighting(&self, profile: &Profile, tag: [u8; 4]) -> [u8; 4] {
        let records = &self.cache.areas[&profile.area].folders;
        if records.contains_key(&tag) {
            tag
        } else if records.contains_key(b"suny") {
            *b"suny"
        } else {
            formats::weather::TAGS[usize::from(profile.baseline)]
        }
    }
    pub fn sample(&self, area: u16, phase: f32, forced: Option<u8>) -> Option<Sample> {
        self.sample_at(
            area,
            phase,
            forced,
            self.owners
                .tick()
                .unwrap_or_else(|| world_core::clock::WorldClock::default().ticks()),
        )
    }
    /// Counter-only preview aligns lighting to the same host tick as particles
    /// without cloning populations or requiring an early GPU/camera borrow.
    pub fn sample_at(
        &self,
        area: u16,
        phase: f32,
        forced: Option<u8>,
        tick: u64,
    ) -> Option<Sample> {
        if self.normal_enabled && forced.is_none() {
            if let Some(profile) = self.normal_profiles.get(&area) {
                let mut combined: Option<Sample> = None;
                let mut weight = 0.;
                for (tag, coefficient) in self
                    .preview_normal(profile, tick)
                    .into_iter()
                    .filter(|(_, w)| *w > 0.)
                {
                    let id = formats::weather::TAGS.iter().position(|t| *t == tag)? as u8;
                    let sample = self
                        .cache
                        .areas
                        .get(&area)?
                        .sample(id, false, phase * 1440.)
                        .ok()?;
                    let total = weight + coefficient;
                    combined =
                        Some(combined.map_or(sample, |old| old.mix(sample, coefficient / total)));
                    weight = total;
                }
                return combined;
            }
        }
        self.sample_explicit(area, phase, forced)
    }
    pub fn select(&mut self, context: Context) -> Result<(), String> {
        self.ensure_area(context.area);
        if self.normal_enabled && context.forced.is_none() {
            if let Some(profile) = self.normal_profiles.get(&context.area).cloned() {
                return self.select_normal(context, &profile);
            }
        }
        self.normal_state = None;
        self.select_explicit(context)
    }
    fn select_normal(&mut self, context: Context, profile: &Profile) -> Result<(), String> {
        let camera = source_camera(context.view_projection, context.eye)?;
        if self.normal_handoff(profile, context.tick) {
            // Compatible override/legacy owners keep their PRNG, birth frames
            // and transition chain. Event time ahead of host time cannot join.
            let target = self.target(profile, context.tick);
            self.select_explicit(Context {
                forced: Some(target),
                ..context
            })?;
            self.normal_state = Some(Stamp {
                area: profile.area,
                digest: profile.digest,
                tick: context.tick,
            });
            return Ok(());
        }
        if !self.normal_matches(profile, context.tick) {
            if self.normal_state.is_some() || self.owners.owner_count() > 0 {
                log::info!("normal weather initialized for current host time; previous event/legacy/policy context is not replayed");
            }
            self.reset();
            let target = self.target(profile, context.tick);
            self.lighting_fallback = Some((
                profile.area,
                formats::weather::TAGS[usize::from(profile.baseline)],
            ));
            self.select_explicit(Context {
                forced: Some(target),
                transition: 0,
                ..context
            })?;
            self.normal_state = Some(Stamp {
                area: profile.area,
                digest: profile.digest,
                tick: context.tick,
            });
            return Ok(());
        }
        let from = self.normal_state.unwrap().tick;
        for tick in from + 1..=context.tick {
            // Keep the existing owner-update order: simulate this tick under
            // the previous environment, then begin any boundary selection.
            let phase = world_core::clock::WorldClock::decode(tick - 1)
                .ok_or("normal weather host clock outside calendar")?
                .phase();
            // re731: FFXI_WEATHER_HOUR (testing) holds the presented hour.
            let phase = crate::modern_atmosphere::hour_override().map_or(phase, |(p, _)| p);
            let sample = self
                .sample_at(profile.area, phase, None, tick - 1)
                .ok_or("normal weather lighting unavailable")?;
            let light = asset_cache::original_emote_particle::zone_light(
                sample.lights[1].ambient,
                &[sample.lights[1].direct, sample.lights[1].secondary],
            );
            let day_phase = world_core::clock::WorldClock::decode(tick)
                .ok_or("normal weather host clock outside calendar")?
                .phase();
            let day_phase = crate::modern_atmosphere::hour_override().map_or(day_phase, |(p, _)| p);
            self.owners.advance_to_at(tick, camera, light, day_phase)?;
            // Retire matching lighting before a possible new owner is appended.
            let retired = self
                .owner_lighting
                .len()
                .saturating_sub(self.owners.owner_count());
            self.owner_lighting.drain(..retired).for_each(drop);
            if tick % asset_cache::weather::normal::SLOT_TICKS == 0 {
                let target = self.target(profile, tick);
                self.lighting_fallback = Some((
                    profile.area,
                    formats::weather::TAGS[usize::from(profile.baseline)],
                ));
                self.select_explicit(Context {
                    tick,
                    forced: Some(target),
                    transition: TRANSITION_RAW,
                    light,
                    ..context
                })?;
            }
            self.normal_state = Some(Stamp {
                area: profile.area,
                digest: profile.digest,
                tick,
            });
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use asset_cache::weather::normal::SLOT_TICKS;
    use std::collections::BTreeMap;
    fn context(tick: u64) -> Context {
        let eye = Vec3::Z * 4.;
        Context {
            area: 203,
            forced: None,
            tick,
            day_phase: world_core::clock::WorldClock::decode(tick).unwrap().phase(),
            view_projection: Mat4::perspective_rh(0.9, 1.6, 0.05, 2500.)
                * Mat4::look_at_rh(eye, Vec3::ZERO, Vec3::Y),
            eye,
            transition: 0,
            light: None,
        }
    }
    fn cache() -> asset_cache::weather::Cache {
        asset_cache::weather::Cache {
            areas: BTreeMap::from([(
                203,
                formats::weather::Area {
                    folders: [(*b"clod", 20), (*b"rain", 100), (*b"snow", 180)]
                        .into_iter()
                        .map(|(tag, tint)| {
                            let mut raw = [0; formats::weather::RECORD_BYTES];
                            for at in [0x1c, 0x3c] {
                                raw[at..at + 4].copy_from_slice(&100f32.to_le_bytes());
                            }
                            raw[0x4c..0x50].fill(tint);
                            (tag, vec![formats::weather::Record { minute: 720, raw }])
                        })
                        .collect(),
                },
            )]),
            effects: BTreeMap::new(),
            ..Default::default()
        }
    }
    // Inject only a scalar target plan for fast scheduler tests. Admission is
    // covered with actual decoded generator resources in asset-cache tests.
    fn scalar_weather() -> Weather {
        let mut w = Weather::from_cache(cache());
        w.normal_profiles.get_mut(&203).unwrap().precipitation = vec![6, 12];
        w
    }
    fn equal(a: &Weather, b: &Weather) {
        assert_eq!(a.owners.counters(), b.owners.counters());
        assert_eq!(a.owner_lighting, b.owner_lighting);
        assert_eq!(a.normal_state, b.normal_state);
    }
    #[test]
    fn zone_schedule_selects_the_table_weather_the_cache_admits() {
        // Area 102 (La Theine) lists clod fine mist rain suny wind; this
        // cache lights clod, rain and suny only.
        let mut c = cache();
        let folders = c.areas.remove(&203).unwrap();
        let mut folders = folders.folders;
        let suny = folders.get(b"clod").unwrap().clone();
        folders.insert(*b"suny", suny);
        folders.remove(b"snow");
        c.areas.insert(
            102,
            formats::weather::Area {
                folders: folders.clone(),
            },
        );
        let mut w = Weather::for_presentation(c.clone());
        assert!(w.presentation_only());
        let admitted = w.scheduled_weathers(102).unwrap().to_vec();
        let names: Vec<_> = admitted
            .iter()
            .map(|id| crate::zone_weather::name(*id))
            .collect();
        assert_eq!(names, ["clod", "rain", "suny"]);
        let table = crate::zone_weather::table();
        let profile = w.normal_profiles[&102].clone();
        let mut seen = std::collections::BTreeSet::new();
        for slot in 0..300u64 {
            let tick = slot * crate::zone_weather::SLOT_TICKS + 17;
            let id = w.target(&profile, tick);
            let scheduled = table.id_at(102, tick).unwrap();
            if admitted.contains(&scheduled) {
                assert_eq!(id, scheduled);
            } else {
                assert_eq!(id, profile.baseline, "an unlit weather keeps the baseline");
            }
            assert_eq!(w.weather_id(102, None, tick), Some(id));
            seen.insert(id);
        }
        assert!(seen.len() >= 2, "{seen:?}");
        // The override holds one admitted weather; an unlit one is ignored.
        w.set_schedule_override(Some(6));
        assert_eq!(w.weather_id(102, None, 5), Some(6));
        w.set_schedule_override(Some(12));
        assert_ne!(w.weather_id(102, None, 5), Some(12));
        // Off restores the re-era alternation; the digests differ.
        let plain = Weather::from_cache(c);
        assert_ne!(plain.normal_profiles[&102].digest, profile.digest);
        assert!(!plain.presentation_only());
        w.set_zone_schedule(false);
        assert_eq!(
            w.normal_profiles[&102].digest,
            plain.normal_profiles[&102].digest
        );
    }
    #[test]
    fn weather_normal_batched_boundaries_preview_and_native_retirement_match_steps() {
        let mut batched = scalar_weather();
        let mut stepped = scalar_weather();
        let start = SLOT_TICKS - 1;
        batched.select(context(start)).unwrap();
        stepped.select(context(start)).unwrap();
        for end in [
            SLOT_TICKS,
            SLOT_TICKS + 60,
            SLOT_TICKS + 120,
            SLOT_TICKS + 121,
            3 * SLOT_TICKS + 60,
        ] {
            let before = batched.sample_at(203, 0.5, None, end).unwrap();
            batched.select(context(end)).unwrap();
            for tick in stepped.owners.tick().unwrap() + 1..=end {
                stepped.select(context(tick)).unwrap();
            }
            equal(&batched, &stepped);
            assert_eq!(
                before,
                batched.sample_at(203, 0.5, None, end).unwrap(),
                "preview uses the future tick's weights"
            );
            if end == SLOT_TICKS + 60 {
                assert!((before.background[0] - 60. / 255.).abs() < 1e-6);
            }
            if end == SLOT_TICKS + 120 {
                assert_eq!(batched.owners.owner_count(), 2);
            }
            if end == SLOT_TICKS + 121 {
                assert_eq!(batched.owners.owner_count(), 1);
            }
        }
    }
    #[test]
    fn weather_normal_forced_event_precedence_and_same_tag_handoff_preserve_owners() {
        let mut w = scalar_weather();
        let tick = SLOT_TICKS + 10;
        w.select(Context {
            forced: Some(12),
            ..context(tick)
        })
        .unwrap();
        assert_eq!(w.owners.selected().unwrap().tag, *b"snow");
        assert!(w.normal_state.is_none());
        w.set_normal_mode(false);
        w.select(context(tick + 1)).unwrap();
        assert_eq!(
            w.owners.selected().unwrap().tag,
            *b"clod",
            "unforced event scope keeps explicit initial selection"
        );
        w.select(Context {
            forced: Some(6),
            ..context(tick + 2)
        })
        .unwrap();
        let birth = w.owners.counters()[0].1;
        w.set_normal_mode(true);
        w.select(context(tick + 3)).unwrap();
        assert_eq!(
            w.owners.counters()[0].1,
            birth,
            "compatible same-tag owner must not restart"
        );
        assert!(w.normal_state.is_some());
        w.set_normal_mode(false);
        w.select(Context {
            forced: Some(6),
            ..context(tick + 100)
        })
        .unwrap();
        w.set_normal_mode(true);
        w.select(context(tick + 4)).unwrap();
        assert_eq!(
            w.owners.counters()[0].1,
            tick + 4,
            "event clock ahead of host resets explicitly"
        );
        w.select(context(3 * SLOT_TICKS + 25)).unwrap();
        assert_eq!(w.owners.selected().unwrap().tag, *b"snow");
        let mut arrival = scalar_weather();
        arrival.select(context(3 * SLOT_TICKS + 25)).unwrap();
        assert_eq!(
            arrival.owners.counters()[0].1,
            3 * SLOT_TICKS + 25,
            "fresh arrival never invents historical camera births"
        );
    }
    #[test]
    fn weather_normal_same_tag_handoff_keeps_retained_generator_only_lighting() {
        let mut c = cache();
        c.areas.get_mut(&203).unwrap().folders.remove(b"rain");
        c.effects.insert(
            203,
            BTreeMap::from([(
                *b"rain",
                asset_cache::weather::Effects {
                    source: 1,
                    ..Default::default()
                },
            )]),
        );
        let mut w = Weather::from_cache(c);
        w.normal_profiles.get_mut(&203).unwrap().precipitation = vec![6];
        w.select(Context {
            forced: Some(12),
            ..context(SLOT_TICKS)
        })
        .unwrap();
        w.select(Context {
            forced: Some(6),
            ..context(SLOT_TICKS + 1)
        })
        .unwrap();
        let before = w.sample_at(203, 0.5, None, SLOT_TICKS + 2).unwrap();
        assert_eq!(before.background, [180. / 255.; 3]);
        w.select(context(SLOT_TICKS + 2)).unwrap();
        assert_eq!(w.sample_at(203, 0.5, None, SLOT_TICKS + 2).unwrap(), before);
        assert_eq!(w.owner_lighting[0].1, *b"snow");
    }
    #[test]
    fn weather_normal_v2_restore_pause_and_resource_mismatch_are_atomic() {
        let c = cache();
        let mut w = Weather::from_cache(c.clone());
        w.select(context(SLOT_TICKS + 60)).unwrap();
        let bytes = w.checkpoint_bytes().unwrap();
        assert_eq!(&bytes[8..12], &2u32.to_le_bytes());
        w.select(context(SLOT_TICKS + 60)).unwrap();
        assert_eq!(
            w.checkpoint_bytes().unwrap(),
            bytes,
            "paused host time is inert"
        );
        let mut restored = Weather::from_cache(c.clone());
        restored
            .restore_checkpoint_bytes_at(&bytes, SLOT_TICKS + 60)
            .unwrap();
        w.select(context(SLOT_TICKS + 61)).unwrap();
        restored.select(context(SLOT_TICKS + 61)).unwrap();
        assert_eq!(
            w.checkpoint_bytes().unwrap(),
            restored.checkpoint_bytes().unwrap()
        );
        let mut changed = c;
        changed
            .areas
            .get_mut(&203)
            .unwrap()
            .folders
            .get_mut(b"snow")
            .unwrap()[0]
            .raw[0x4c] ^= 1;
        let mut other = Weather::from_cache(changed);
        other.select(context(5)).unwrap();
        let untouched = other.checkpoint_bytes().unwrap();
        assert!(other.restore_checkpoint_bytes(&bytes).is_err());
        assert_eq!(other.checkpoint_bytes().unwrap(), untouched);
    }
    #[test]
    fn weather_normal_owned_cross_boundary_cold_restore_keeps_full_rng_and_birth_state() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let cache = asset_cache::weather::bake(std::path::Path::new(&root), &[109]).unwrap();
        let mut w = Weather::from_cache(cache.clone());
        assert!(w.normal_profiles[&109].precipitation.contains(&6));
        let ctx = |tick| Context {
            area: 109,
            ..context(tick)
        };
        w.select(ctx(SLOT_TICKS - 1)).unwrap();
        w.select(ctx(SLOT_TICKS + 60)).unwrap();
        let bytes = w.checkpoint_bytes().unwrap();
        let mut cold = Weather::from_cache(cache);
        cold.restore_checkpoint_bytes_at(&bytes, SLOT_TICKS + 60)
            .unwrap();
        assert_eq!(cold.checkpoint_bytes().unwrap(), bytes);
        w.select(ctx(SLOT_TICKS + 125)).unwrap();
        for tick in SLOT_TICKS + 61..=SLOT_TICKS + 125 {
            cold.select(ctx(tick)).unwrap();
        }
        assert_eq!(
            w.checkpoint_bytes().unwrap(),
            cold.checkpoint_bytes().unwrap()
        );
        let camera = source_camera(ctx(0).view_projection, ctx(0).eye).unwrap();
        let a = w.owners.frames(camera).unwrap();
        let b = cold.owners.frames(camera).unwrap();
        assert_eq!(a.len(), b.len());
        for (a, b) in a.iter().zip(b) {
            assert_eq!(a.draws, b.draws);
        }
        assert!(w.retained_quads() > 0);
    }
}
