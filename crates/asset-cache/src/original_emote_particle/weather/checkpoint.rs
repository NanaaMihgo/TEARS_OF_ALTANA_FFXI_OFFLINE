//! Exact retained CPU state; resource definitions are resolved by the caller.
use super::*;
use crate::weather::checkpoint::{Reader, Writer};
use std::collections::BTreeSet;

fn put_option<T>(w: &mut Writer, value: Option<T>, put: impl FnOnce(&mut Writer, T)) {
    w.bool(value.is_some());
    if let Some(v) = value {
        put(w, v);
    }
}
fn get_option<'a, T>(
    r: &mut Reader<'a>,
    get: impl FnOnce(&mut Reader<'a>) -> Result<T, String>,
) -> Result<Option<T>, String> {
    if r.bool()? {
        Ok(Some(get(r)?))
    } else {
        Ok(None)
    }
}
fn put_vec(w: &mut Writer, v: Vec3) {
    w.floats(&v.to_array());
}
fn get_vec(r: &mut Reader<'_>) -> Result<Vec3, String> {
    Ok(Vec3::from_array(r.floats()?))
}
fn put_mat(w: &mut Writer, v: Mat4) {
    w.floats(&v.to_cols_array());
}
fn get_mat(r: &mut Reader<'_>) -> Result<Mat4, String> {
    Ok(Mat4::from_cols_array(&r.floats()?))
}
fn get_index(r: &mut Reader<'_>) -> Result<usize, String> {
    Ok(r.u32()? as usize)
}

impl WeatherSimulation {
    pub(crate) fn matches_owner(&self, source: &Particles, direct: &[u16], seed: u64) -> bool {
        self.source.as_ref() == source && self.direct == direct && self.seed == seed
    }
    pub(crate) fn encode_state(&self, w: &mut Writer) -> Result<(), String> {
        self.validate_state()?;
        w.u64(self.seed);
        w.bool(self.started);
        let s = &self.simulation;
        w.u64(s.rng.0);
        w.u32(s.tick);
        w.u32(s.next_id);
        w.u32(s.instances.len() as u32);
        for slot in &s.instances {
            w.bool(slot.is_some());
            let Some(i) = slot else { continue };
            w.u32(i.generator as u32);
            put_option(w, i.duration, Writer::f32);
            w.f32(i.elapsed);
            w.f32(i.countdown);
            put_mat(w, i.frame);
            w.floats(&i.bone_rotation.to_array());
            w.f32(i.anchor_scale);
            put_vec(w, i.spawn);
            w.u32(i.emitted);
            w.bool(i.stopped);
            put_option(w, i.parent, Writer::u32);
            w.bool(i.launched);
            w.bool(i.burst);
            w.u32(i.live);
            put_option(w, i.handoff, |w, (a, b, c)| {
                put_vec(w, a);
                put_vec(w, b);
                put_vec(w, c);
            });
        }
        w.u32(s.particles.len() as u32);
        for p in &s.particles {
            w.u32(p.id);
            w.u32(p.instance as u32);
            w.u32(p.generator as u32);
            w.f32(p.life);
            w.f32(p.total);
            w.f32(p.t);
            put_vec(w, p.position);
            put_vec(w, p.rotation);
            put_vec(w, p.scale);
            for c in p.colour {
                w.u32(c as u32);
            }
            w.floats(&p.uv);
            w.u32(p.frame as u32);
            w.u32(p.frames as u32);
            w.f32(p.frame_time);
            w.f32(p.frame_timer);
            w.u8(p.blend);
            w.f32(p.sort);
            w.floats(&p.morph);
            w.floats(&p.weights);
            put_vec(w, p.frame_scale);
            put_vec(w, p.particle_scale);
            for r in p.regs {
                w.u32(r);
            }
            put_option(w, p.fixed, put_mat);
            w.u32(p.flags);
            put_option(w, p.previous, put_vec);
            put_option(w, p.heading, put_vec);
            put_option(w, p.child, |w, i| w.u32(i as u32));
            w.bool(p.child_full);
        }
        if self.extended_state() {
            w.u32(s.weather_factors.len() as u32);
            for (id, factor) in &s.weather_factors {
                w.u32(*id);
                w.f32(*factor);
            }
        }
        if self.distance_state() {
            w.u32(s.weather_views.len() as u32);
            for (id, point) in &s.weather_views {
                w.u32(*id);
                w.floats(point);
            }
        }
        Ok(())
    }
    pub(crate) fn decode_state(
        r: &mut Reader<'_>,
        source: Arc<Particles>,
        direct: &[u16],
    ) -> Result<Self, String> {
        Self::decode_state_inner(r, source, direct, false)
    }
    /// Isolated owned-graph cold-state experiment; never used by production
    /// cache or checkpoint decoding, and requires separately verified inputs.
    #[cfg(test)]
    pub(crate) fn decode_probe_state(
        r: &mut Reader<'_>,
        source: Arc<Particles>,
        direct: &[u16],
    ) -> Result<Self, String> {
        Self::decode_state_inner(r, source, direct, true)
    }
    fn decode_state_inner(
        r: &mut Reader<'_>,
        source: Arc<Particles>,
        direct: &[u16],
        probe: bool,
    ) -> Result<Self, String> {
        let seed = r.u64()?;
        let mut out = if probe {
            Self::new_inner(source, direct, seed, true, true)?
        } else {
            Self::new(source, direct, seed)?
        };
        out.started = r.bool()?;
        let extended = out.extended_state();
        let distance = out.distance_state();
        let s = &mut out.simulation;
        s.rng = Rng(r.u64()?);
        s.tick = r.u32()?;
        s.next_id = r.u32()?;
        let count = r.count(MAX_INSTANCES)?;
        for _ in 0..count {
            if !r.bool()? {
                s.instances.push(None);
                continue;
            }
            s.instances.push(Some(Instance {
                generator: get_index(r)?,
                duration: get_option(r, Reader::f32)?,
                elapsed: r.f32()?,
                countdown: r.f32()?,
                frame: get_mat(r)?,
                bone_rotation: Quat::from_array(r.floats()?),
                anchor_scale: r.f32()?,
                spawn: get_vec(r)?,
                emitted: r.u32()?,
                stopped: r.bool()?,
                parent: get_option(r, Reader::u32)?,
                launched: r.bool()?,
                burst: r.bool()?,
                live: r.u32()?,
                handoff: get_option(r, |r| Ok((get_vec(r)?, get_vec(r)?, get_vec(r)?)))?,
                // Transient: a burst emits at once and then drops it.
                parent_raw: None,
            }));
        }
        let count = r.count(MAX_PARTICLES)?;
        for _ in 0..count {
            let id = r.u32()?;
            let instance = get_index(r)?;
            let generator = get_index(r)?;
            let life = r.f32()?;
            let total = r.f32()?;
            let t = r.f32()?;
            let position = get_vec(r)?;
            let rotation = get_vec(r)?;
            let scale = get_vec(r)?;
            let mut colour = [0; 4];
            for c in &mut colour {
                *c = r.u32()? as i32;
            }
            let uv = r.floats()?;
            let frame = get_index(r)?;
            let frames = get_index(r)?;
            let frame_time = r.f32()?;
            let frame_timer = r.f32()?;
            let blend = r.u8()?;
            let sort = r.f32()?;
            let morph = r.floats()?;
            let weights = r.floats()?;
            let frame_scale = get_vec(r)?;
            let particle_scale = get_vec(r)?;
            let mut regs = [0; REGISTERS];
            for reg in &mut regs {
                *reg = r.u32()?;
            }
            s.particles.push(Particle {
                id,
                instance,
                generator,
                life,
                total,
                t,
                position,
                rotation,
                scale,
                colour,
                uv,
                frame,
                frames,
                frame_time,
                frame_timer,
                blend,
                sort,
                morph,
                weights,
                frame_scale,
                particle_scale,
                regs,
                fixed: get_option(r, get_mat)?,
                flags: r.u32()?,
                previous: get_option(r, get_vec)?,
                heading: get_option(r, get_vec)?,
                child: get_option(r, get_index)?,
                child_full: r.bool()?,
                // Only 2D items read it; it stays zero in a set without a
                // 2D generator, and no retained cast/weather item is 2D.
                raw_origin: Vec3::ZERO,
                // The checkpoint keeps no point-light state (kind 0x47): a
                // restored light particle gives no light.
                light: None,
                layer: Default::default(),
            });
        }
        if extended {
            let count = r.count(MAX_PARTICLES)?;
            let mut previous = None;
            for _ in 0..count {
                let id = r.u32()?;
                let factor = r.f32()?;
                if previous.is_some_and(|old| old >= id) {
                    return Err("noncanonical weather visibility order".into());
                }
                previous = Some(id);
                s.weather_factors.insert(id, factor);
            }
        }
        if distance {
            let count = r.count(MAX_PARTICLES)?;
            let mut previous = None;
            for _ in 0..count {
                let id = r.u32()?;
                let point = r.floats()?;
                if previous.is_some_and(|old| old >= id) {
                    return Err("noncanonical weather view-cache order".into());
                }
                previous = Some(id);
                s.weather_views.insert(id, point);
            }
        }
        out.rebuild_clusters()?;
        out.validate_state()?;
        Ok(out)
    }
    fn rebuild_clusters(&mut self) -> Result<(), String> {
        let mut total = 0usize;
        for p in &self.simulation.particles {
            let parameters = *self
                .parameters
                .get(p.generator)
                .ok_or("weather particle generator is absent")?;
            let count = if parameters.is_some() {
                (self.source.generators[p.generator].flags & 0x1ff) as usize + 1
            } else {
                1
            };
            total = total
                .checked_add(count)
                .ok_or("weather quad count overflow")?;
            if total > MAX_WEATHER_QUADS {
                return Err("weather retained quad budget exceeded".into());
            }
        }
        for p in &self.simulation.particles {
            if let Some(parameters) = self.parameters[p.generator] {
                self.clusters.insert(
                    p.id,
                    Self::build_cluster(self.seed, p.id, p.generator, &self.source, parameters),
                );
            }
        }
        Ok(())
    }
    fn validate_state(&self) -> Result<(), String> {
        let s = &self.simulation;
        if (!self.distance_state() && !s.weather_views.is_empty())
            || self.distance_state()
                && s.weather_views.len()
                    != s.particles
                        .iter()
                        .filter(|p| {
                            self.source
                                .generators
                                .get(p.generator)
                                .is_some_and(|g| g.ops[2].iter().any(|o| o.code == 0x2e))
                        })
                        .count()
            || s.weather_views.iter().any(|(id, point)| {
                point.iter().any(|v| !v.is_finite()) || !s.particles.iter().any(|p| p.id == *id)
            })
        {
            return Err("weather checkpoint has invalid retained native view cache".into());
        }
        if (!self.extended_state() && !s.weather_factors.is_empty())
            || self.extended_state() && s.weather_factors.len() != s.particles.len()
            || s.weather_factors.iter().any(|(id, factor)| {
                !factor.is_finite() || *factor < 0. || !s.particles.iter().any(|p| p.id == *id)
            })
        {
            return Err("weather checkpoint has invalid retained visibility factors".into());
        }
        if s.instances.len() > MAX_INSTANCES
            || s.particles.len() > MAX_PARTICLES
            || s.target_pose.is_some()
            || s.weather_context.is_some()
            || s.scene_emission_camera.is_some()
            || s.scene_view_context.is_some()
            || !s.scene_history.is_empty()
            || s.actor_scope.is_some()
            || s.feedback_context.is_some()
            || !s.haptic_requests.is_empty()
            || !s.source_points.is_empty()
            || !s.target_points.is_empty()
            || !s.sounds.is_empty()
            || !s.sound_events.is_empty()
            || !s.sound_particles.is_empty()
            || !self.started
                && (s.tick != 0
                    || !s.instances.is_empty()
                    || !s.particles.is_empty()
                    || s.next_id != 0
                    || s.rng.0 != (self.seed ^ 0x5333_7600_0000_0000))
        {
            return Err("weather checkpoint contains foreign or unstarted simulation state".into());
        }
        let mut ids = BTreeSet::new();
        let mut live = vec![0u32; s.instances.len()];
        let mut quad_count = 0usize;
        for p in &s.particles {
            let g = self
                .source
                .generators
                .get(p.generator)
                .ok_or("weather particle generator is absent")?;
            let instance = s
                .instances
                .get(p.instance)
                .and_then(Option::as_ref)
                .ok_or("weather particle instance is absent")?;
            if !ids.insert(p.id)
                || instance.generator != p.generator
                || p.frames == 0
                || p.frames > MAX_FRAMES
                || p.frame >= p.frames
                || p.frames
                    != g.visual
                        .and_then(|v| self.source.visuals.get(usize::from(v)))
                        .map_or(1, Visual::frame_count)
                || [p.life, p.total, p.t, p.frame_time, p.frame_timer, p.sort]
                    .iter()
                    .any(|v| !v.is_finite())
                || p.total < f32::from(g.create.life)
                || p.total > f32::from(g.create.life) + f32::from((g.create.life_random - 1).max(0))
                || p.total.fract() != 0.
                || p.life > p.total
                || p.total > 0. && p.life < 1.
                || !(0. ..=1.).contains(&p.t)
                || p.colour.iter().any(|c| !(0..=255).contains(c))
                || p.frame_time != 0. && p.frame_time != p.total / p.frames as f32
                || p.frame_time == 0. && p.frame_timer != 0.
                || p.frame_time > 0. && (p.frame_timer <= 0. || p.frame_timer > p.frame_time)
                || !p.position.is_finite()
                || !p.rotation.is_finite()
                || !p.scale.is_finite()
                || !p.frame_scale.is_finite()
                || !p.particle_scale.is_finite()
                || p.uv
                    .iter()
                    .chain(&p.morph)
                    .chain(&p.weights)
                    .any(|v| !v.is_finite())
                || p.flags & (FLAG_WORLD | FLAG_BONE_COPY) != 0 && p.fixed.is_none()
                || p.fixed.is_some_and(|m| !m.is_finite())
                || p.previous.is_some_and(|v| !v.is_finite())
                || p.heading.is_some_and(|v| !v.is_finite())
                || p.child.is_some_and(|child| {
                    s.instances
                        .get(child)
                        .is_none_or(|slot| slot.as_ref().is_some_and(|i| i.parent != Some(p.id)))
                })
            {
                return Err("invalid retained weather particle/reference".into());
            }
            live[p.instance] += 1;
            let expected = self.parameters[p.generator].map(|parameters| {
                Self::build_cluster(self.seed, p.id, p.generator, &self.source, parameters)
            });
            if self.clusters.get(&p.id) != expected.as_ref() {
                return Err("weather cluster state differs from deterministic birth".into());
            }
            quad_count += expected.as_ref().map_or(1, Vec::len);
            if quad_count > MAX_WEATHER_QUADS {
                return Err("weather retained quad budget exceeded".into());
            }
        }
        if self.clusters.keys().any(|id| !ids.contains(id)) {
            return Err("orphan weather cluster".into());
        }
        for (slot, i) in s
            .instances
            .iter()
            .enumerate()
            .filter_map(|(slot, i)| i.as_ref().map(|i| (slot, i)))
        {
            if i.generator >= self.source.generators.len()
                || i.live != live[slot]
                || !i.elapsed.is_finite()
                || i.elapsed < 0.
                || !i.countdown.is_finite()
                || i.countdown < 0.
                || i.countdown
                    > 1. + f32::from(self.source.generators[i.generator].interval[0])
                        + f32::from((self.source.generators[i.generator].interval[1] - 1).max(0))
                || !i.anchor_scale.is_finite()
                || i.anchor_scale <= 0.
                || !i.spawn.is_finite()
                || !i.frame.is_finite()
                || !i.bone_rotation.is_finite()
                || i.duration.is_some_and(|d| !d.is_finite() || d <= 0.)
                || i.handoff
                    .is_some_and(|(a, b, c)| !a.is_finite() || !b.is_finite() || !c.is_finite())
                || i.parent.is_some_and(|p| !ids.contains(&p) && !i.stopped)
                || i.parent.is_none() && i.launched && !self.direct.contains(&(i.generator as u16))
            {
                return Err("invalid retained weather instance/reference".into());
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn restore(sim: &WeatherSimulation) -> WeatherSimulation {
        let mut w = Writer::default();
        sim.encode_state(&mut w).unwrap();
        let mut r = Reader::new(&w.0);
        let out = WeatherSimulation::decode_state(&mut r, sim.source.clone(), &sim.direct).unwrap();
        assert!(r.done());
        let mut again = Writer::default();
        out.encode_state(&mut again).unwrap();
        assert_eq!(w.0, again.0);
        out
    }
    #[test]
    fn weather_checkpoint_cpu_keeps_raw_registers_slot_holes_ids_and_camera_births() {
        let mut source = (*super::super::tests::rain()).clone();
        source.generators[0].create.flags = (1 << 26) | 1;
        source.generators[0].create.position = [0., 0., 10.];
        source.generators[0].create.life = 10;
        let mut sim = WeatherSimulation::new(Arc::new(source), &[0], 42).unwrap();
        let camera = Camera {
            view: Mat4::look_at_rh(Vec3::new(5., 2., 8.), Vec3::ZERO, Vec3::Y),
            distance: 100.,
        };
        sim.advance_to(1, camera, None).unwrap();
        sim.simulation.instances.push(None);
        sim.simulation.next_id = u32::MAX - 1;
        sim.simulation.particles[0].regs[63] = 0x7fc00001; // raw mixed-type bits, not a typed float
        let world_birth = sim.simulation.particles[0].position;
        let mut resumed = restore(&sim);
        assert_eq!(resumed.simulation.particles[0].regs[63], 0x7fc00001);
        assert_eq!(resumed.simulation.particles[0].position, world_birth);
        assert!(resumed.simulation.instances[1].is_none());
        let moved = Camera {
            view: Mat4::look_at_rh(Vec3::new(-8., 3., 12.), Vec3::ZERO, Vec3::Y),
            ..camera
        };
        assert_eq!(
            sim.draws(moved, 1.).unwrap(),
            resumed.draws(moved, 1.).unwrap()
        );
        for tick in 2..85 {
            sim.advance_to(tick, moved, None).unwrap();
            resumed.advance_to(tick, moved, None).unwrap();
            assert_eq!(
                sim.draws(camera, 1.).unwrap(),
                resumed.draws(camera, 1.).unwrap()
            );
        }
        assert!(sim.simulation.next_id < 10, "next ID legitimately wrapped");
        let mut a = Writer::default();
        let mut b = Writer::default();
        sim.encode_state(&mut a).unwrap();
        resumed.encode_state(&mut b).unwrap();
        assert_eq!(a.0, b.0);
    }
    #[test]
    fn weather_wrap_skips_live_ids_without_reusing_birth_frames() {
        let mut source = (*super::super::tests::rain()).clone();
        source.generators[0].interval = [0, 0];
        source.generators[0].create.flags = (1 << 26) | 1;
        let mut sim = WeatherSimulation::new(Arc::new(source), &[0], 42).unwrap();
        let camera = Camera {
            view: Mat4::IDENTITY,
            distance: 100.,
        };
        sim.advance_to(1, camera, None).unwrap();
        let first = sim.simulation.particles[0].id;
        assert_eq!(first, 0);
        let first_birth = sim.simulation.particles[0].fixed;
        sim.simulation.next_id = u32::MAX;
        let mut cold = restore(&sim);
        sim.advance_to(3, camera, None).unwrap();
        cold.advance_to(3, camera, None).unwrap();
        let ids: Vec<_> = sim.simulation.particles.iter().map(|p| p.id).collect();
        assert_eq!(ids, vec![0, u32::MAX, 1]);
        assert_eq!(sim.simulation.particles[0].fixed, first_birth);
        assert_eq!(
            sim.draws(camera, 1.).unwrap(),
            cold.draws(camera, 1.).unwrap()
        );
        let _ = restore(&sim);
    }
    #[test]
    fn weather_checkpoint_cpu_rejects_invalid_particle_instance_and_foreign_context() {
        let mut sim = WeatherSimulation::new(super::super::tests::rain(), &[0], 9).unwrap();
        sim.advance_to(
            21,
            Camera {
                view: Mat4::IDENTITY,
                distance: 100.,
            },
            None,
        )
        .unwrap();
        let check =
            |bad: WeatherSimulation| assert!(bad.encode_state(&mut Writer::default()).is_err());
        let mut bad = sim.clone();
        bad.simulation.particles[0].instance = MAX_INSTANCES;
        check(bad);
        let mut bad = sim.clone();
        bad.simulation.particles[0].position.x = f32::NAN;
        check(bad);
        let mut bad = sim.clone();
        bad.simulation.particles[1].id = bad.simulation.particles[0].id;
        check(bad);
        let mut bad = sim.clone();
        bad.simulation.instances[0].as_mut().unwrap().live += 1;
        check(bad);
        let mut bad = sim.clone();
        bad.simulation.instances[0].as_mut().unwrap().countdown = -f32::MAX;
        check(bad);
        let mut bad = sim.clone();
        bad.simulation.particles[0].frame_time = f32::MIN_POSITIVE;
        check(bad);
        let mut bad = sim.clone();
        bad.simulation.particles[0].colour[0] = i32::MAX;
        check(bad);
        let mut bad = sim.clone();
        bad.simulation.sounds.push(1);
        check(bad);
        let mut bad = sim.clone();
        bad.simulation.sound_events.push(SoundEvent::Stop {
            particle: 0,
            total: 1.,
            hard: true,
        });
        check(bad);
        let mut bad = sim.clone();
        bad.simulation.sound_particles.push(SoundParticle {
            id: 0,
            instance: 0,
            remaining: 1.,
            total: 1.,
            state: Default::default(),
        });
        check(bad);
        let mut bad = sim.clone();
        bad.simulation.target_pose = Some((Mat4::IDENTITY, vec![], 1.));
        check(bad);
        let mut bad = sim.clone();
        bad.simulation.actor_scope = Some(ActorScope::default());
        check(bad);
        let mut bad = sim.clone();
        bad.simulation.scene_emission_camera = Some(SceneEmissionCamera { eye: [0.; 3] });
        check(bad);
        let mut bad = sim.clone();
        bad.simulation.scene_view_context = Some(scene::ViewContext {
            view: Mat4::IDENTITY,
            models: Vec::new(),
        });
        check(bad);
        let mut bad = sim.clone();
        bad.simulation.scene_history.insert(
            0,
            SceneDistanceHistory {
                generator: 0,
                q: Vec3::ZERO,
                local: Mat4::IDENTITY,
                visibility: 1.,
            },
        );
        check(bad);
        let mut bad = sim.clone();
        bad.simulation.feedback_context = Some(FeedbackContext {
            eye: [0.; 3],
            eligible: false,
        });
        check(bad);
        let mut bad = sim.clone();
        bad.simulation.haptic_requests.push(HapticRequest {
            at: 0,
            particle: 0,
            descriptor: FeedbackDescriptor {
                curve: None,
                mode: 0,
                scale: 1.,
            },
            position: [0.; 3],
            actors: None,
            value: FeedbackValue {
                intensity: 0,
                camera_impulse: None,
            },
        });
        check(bad);
        let mut bad = sim.clone();
        bad.clusters.get_mut(&0).unwrap()[0].offset.x += 1.;
        check(bad);
        let mut w = Writer::default();
        sim.encode_state(&mut w).unwrap();
        w.0[8] = 2; // malformed started bool, independent of outer checksum
        assert!(WeatherSimulation::decode_state(
            &mut Reader::new(&w.0),
            sim.source.clone(),
            &sim.direct
        )
        .is_err());
        let mut w = Writer::default();
        sim.encode_state(&mut w).unwrap();
        // Seed(8), started(1), rng(8), tick(4), next_id(4), instance count(4).
        w.0[25..29].copy_from_slice(&((MAX_INSTANCES + 1) as u32).to_le_bytes());
        assert!(WeatherSimulation::decode_state(
            &mut Reader::new(&w.0),
            sim.source.clone(),
            &sim.direct
        )
        .is_err());
    }
}
