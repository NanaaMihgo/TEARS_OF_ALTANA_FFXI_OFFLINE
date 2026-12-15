//! Bounded standalone CPU checkpoint for an explicitly selected action entry.
//! This is not a host save component: caller must separately prove actor-life,
//! action/scheduler cursors and future attachment providers before publishing.
use super::*;
use crate::weather::checkpoint::{Reader, Writer};
use std::collections::{BTreeMap, BTreeSet};
const MAGIC: &[u8; 8] = b"CASTCPU1";
const FIRE_MAGIC: &[u8; 8] = b"FIRECPU1";
const FIRE_AUDIO_MAGIC: &[u8; 8] = b"FIRECPU2";
const BLACK_MAGIC: &[u8; 8] = b"BLKCPU01";
pub const MAX_BYTES: usize = 8 * 1024 * 1024;
/// Captured current source context; future frames still require the caller's
/// independently validated actor/controller provider and scene collision.
#[derive(Clone, Debug)]
pub struct SourcePose {
    pub world: Mat4,
    pub bones: Vec<Mat4>,
    pub size: f32,
    pub light: Option<[f32; 3]>,
}
pub struct Candidate {
    pub simulation: Simulation,
    pub source: SourcePose,
}
/// Explicit outer-action proof for one Fire generator's raw endpoint pair.
/// This proves resource/CPU compatibility, not an actor-life or host restore.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FireAdmission {
    pub root: u16,
    pub source_proxy: bool,
    pub target_proxy: bool,
}
#[derive(Clone, Copy)]
enum Admission<'a> {
    White,
    Fire(FireAdmission),
    FireAudio(FireAdmission),
    Black(&'a [u16]),
}

fn put_option<T>(w: &mut Writer, v: Option<T>, f: impl FnOnce(&mut Writer, T)) {
    w.bool(v.is_some());
    if let Some(v) = v {
        f(w, v);
    }
}
fn get_option<'a, T>(
    r: &mut Reader<'a>,
    f: impl FnOnce(&mut Reader<'a>) -> Result<T, String>,
) -> Result<Option<T>, String> {
    if r.bool()? {
        Ok(Some(f(r)?))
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
fn put_points(w: &mut Writer, points: &[Point]) {
    w.u32(points.len() as u32);
    for p in points {
        w.u8(p.index);
        w.u16(p.bone);
        w.floats(&p.offset);
        w.floats(&p.rotation);
    }
}
fn get_points(r: &mut Reader<'_>) -> Result<Vec<Point>, String> {
    let n = r.count(128)?;
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        out.push(Point {
            index: r.u8()?,
            bone: r.u16()?,
            offset: r.floats()?,
            rotation: r.floats()?,
        });
    }
    Ok(out)
}
fn encode_sim(s: &Simulation, w: &mut Writer) {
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
}
fn decode_sim(r: &mut Reader<'_>) -> Result<Simulation, String> {
    let mut result = Simulation::new(0);
    let s = &mut result;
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
    Ok(result)
}
fn cache_entry<'a>(
    cache: &'a crate::action_effects::Cache,
    entry: usize,
    admission: Admission<'_>,
) -> Result<(&'a crate::action_effects::Entry, u64), String> {
    let selected = cache
        .entries
        .get(entry)
        .ok_or("cast checkpoint entry missing")?;
    match admission {
        Admission::White
            if selected.key.category == crate::action_effects::CAST_CATEGORY
                && selected.key.action == crate::action_effects::CastFamily::White as u16 => {}
        Admission::Fire(fire) | Admission::FireAudio(fire)
            if selected.key.category == 4
                && selected.key.action == 144
                && selected.animation == 144
                && selected.slot == 2944
                && selected.has_fire_provenance()
                && usize::from(fire.root) < selected.particles.generators.len()
                && (!(fire.source_proxy || fire.target_proxy)
                    || selected.particles.supports_position_only_endpoints(
                        usize::from(fire.root),
                        fire.source_proxy,
                        fire.target_proxy,
                    )) => {}
        Admission::Black(roots)
            if selected.key.category == crate::action_effects::CAST_CATEGORY
                && selected.key.action == crate::action_effects::CastFamily::Black as u16
                && selected.cast.is_some()
                && roots.len() <= 256
                && roots.windows(2).all(|pair| pair[0] < pair[1])
                && roots
                    .iter()
                    .all(|root| usize::from(*root) < selected.particles.generators.len()) => {}
        Admission::White => {
            return Err(
                "cast CPU checkpoint currently admits only the owned White casting family".into(),
            )
        }
        Admission::Fire(_) | Admission::FireAudio(_) => {
            return Err("Fire CPU checkpoint resource or proxy admission mismatch".into())
        }
        Admission::Black(_) => {
            return Err("Black cast CPU checkpoint resource or roots mismatch".into())
        }
    }
    let bytes = cache.encode()?;
    Ok((selected, world_core::area::fingerprint(&bytes)))
}
fn validate_fire_graph(
    sim: &Simulation,
    set: &Particles,
    admission: FireAdmission,
) -> Result<(), String> {
    validate_generator_roots(sim, set, &[admission.root])
}
fn validate_generator_roots(
    sim: &Simulation,
    set: &Particles,
    roots: &[u16],
) -> Result<(), String> {
    let mut states = vec![0u8; set.generators.len()];
    let mut pending: Vec<_> = roots
        .iter()
        .map(|root| (usize::from(*root), false))
        .collect();
    while let Some((index, exit)) = pending.pop() {
        if index >= states.len() {
            return Err("Fire generator outside cache".into());
        }
        if exit {
            states[index] = 2;
            continue;
        }
        if states[index] == 1 {
            return Err("cyclic Fire generator graph".into());
        }
        if states[index] == 2 {
            continue;
        }
        states[index] = 1;
        pending.push((index, true));
        let generator = &set.generators[index];
        for section in [
            Section::Emitter,
            Section::Init,
            Section::Update,
            Section::Death,
        ] {
            for op in &generator.ops[section as usize] {
                if reference(section, op.code) == Reference::Generator {
                    if let Some(child) = op.reference() {
                        if child >= states.len() || states[child] == 1 {
                            return Err("invalid Fire generator graph".into());
                        }
                        if states[child] == 0 {
                            pending.push((child, false));
                        }
                    }
                }
            }
        }
    }
    if sim
        .instances
        .iter()
        .flatten()
        .any(|i| states.get(i.generator) != Some(&2))
        || sim
            .particles
            .iter()
            .any(|p| states.get(p.generator) != Some(&2))
    {
        return Err("Fire simulation contains a foreign generator".into());
    }
    Ok(())
}
fn validate_black_self_pose(sim: &Simulation, source: &Pose<'_>) -> Result<(), String> {
    let scope = sim.actor_scope.ok_or("Black cast actor scope missing")?;
    let (world, bones, size) = sim
        .target_pose
        .as_ref()
        .ok_or("Black cast target pose missing")?;
    if scope.source != scope.target
        || sim.source_points != sim.target_points
        || world.to_cols_array().map(f32::to_bits) != source.world.to_cols_array().map(f32::to_bits)
        || size.to_bits() != source.size.to_bits()
        || bones.len() != source.bones.len()
        || bones.iter().zip(source.bones).any(|(a, b)| {
            a.to_cols_array().map(f32::to_bits) != b.to_cols_array().map(f32::to_bits)
        })
    {
        return Err("Black cast self pose mismatch".into());
    }
    Ok(())
}
fn validate_points(points: &[Point]) -> bool {
    points.len() <= 128
        && points.iter().enumerate().all(|(i, p)| {
            usize::from(p.index) == i
                && p.bone < 256
                && p.offset.iter().chain(&p.rotation).all(|v| v.is_finite())
        })
}
#[cfg(test)]
fn validate(s: &Simulation, set: &Particles) -> Result<(), String> {
    validate_with_sounds(s, set, false)
}
fn validate_with_sounds(
    s: &Simulation,
    set: &Particles,
    allow_sound_particles: bool,
) -> Result<(), String> {
    if s.instances.len() > MAX_INSTANCES
        || s.particles.len() > MAX_PARTICLES
        || s.next_id == u32::MAX
        || s.actor_scope.is_none()
        || s.scene_emission_camera.is_some()
        || s.scene_view_context.is_some()
        || !s.scene_history.is_empty()
        || (!allow_sound_particles && s.feedback_context.is_some())
        || s.feedback_context
            .is_some_and(|context| context.eye.iter().any(|value| !value.is_finite()))
        || s.weather_context.is_some()
        || !s.weather_factors.is_empty()
        || !s.weather_views.is_empty()
        || !s.haptic_requests.is_empty()
        || !s.sounds.is_empty()
        || !s.sound_events.is_empty()
        || (!allow_sound_particles && !s.sound_particles.is_empty())
        || s.sound_particles.len() > MAX_PARTICLES
        || !validate_points(&s.source_points)
        || !validate_points(&s.target_points)
    {
        return Err("unsupported cast simulation context or pending cues".into());
    }
    let scope = s.actor_scope.unwrap();
    if scope.source.is_none() || scope.target.is_none() {
        return Err("cast endpoint identities missing".into());
    }
    let (world, bones, size) = s
        .target_pose
        .as_ref()
        .ok_or("missing cast target palette")?;
    if !world.is_finite()
        || bones.len() > 256
        || bones.iter().any(|m| !m.is_finite())
        || !size.is_finite()
        || s.target_points
            .iter()
            .any(|p| usize::from(p.bone) >= bones.len())
    {
        return Err("invalid cast target palette".into());
    }
    let mut ids = BTreeSet::new();
    let mut by_id = BTreeMap::new();
    let mut live = vec![0u32; s.instances.len()];
    for p in &s.particles {
        let instance = s
            .instances
            .get(p.instance)
            .and_then(Option::as_ref)
            .ok_or("missing particle owner")?;
        let generator = set
            .generators
            .get(p.generator)
            .ok_or("missing particle generator")?;
        if !ids.insert(p.id)
            || p.id >= s.next_id
            || p.generator != instance.generator
            || p.frames == 0
            || p.frames > MAX_FRAMES
            || p.frame >= p.frames
            || p.frames
                != generator
                    .visual
                    .and_then(|v| set.visuals.get(usize::from(v)))
                    .map_or(1, Visual::frame_count)
            || [p.life, p.total, p.t, p.frame_time, p.frame_timer, p.sort]
                .iter()
                .any(|v| !v.is_finite())
            || p.total < f32::from(generator.create.life)
            || p.total
                > f32::from(generator.create.life)
                    + f32::from((generator.create.life_random - 1).max(0))
            || p.total.fract() != 0.
            || p.life > p.total
            || p.total > 0. && p.life < 1.
            || !(0. ..=1.).contains(&p.t)
            || p.frame_time != 0. && p.frame_time != p.total / p.frames as f32
            || p.frame_time == 0. && p.frame_timer != 0.
            || p.frame_time > 0. && (p.frame_timer <= 0. || p.frame_timer > p.frame_time)
            || !p.position.is_finite()
            || !p.rotation.is_finite()
            || !p.scale.is_finite()
            || !p.frame_scale.is_finite()
            || !p.particle_scale.is_finite()
            || p.colour.iter().any(|c| !(0..=255).contains(c))
            || p.uv
                .iter()
                .chain(&p.morph)
                .chain(&p.weights)
                .any(|v| !v.is_finite())
            || p.fixed.is_some_and(|m| !m.is_finite())
            || p.previous.is_some_and(|v| !v.is_finite())
            || p.heading.is_some_and(|v| !v.is_finite())
            || p.flags & (FLAG_WORLD | FLAG_BONE_COPY) != 0 && p.fixed.is_none()
        {
            return Err("invalid cast particle or reference".into());
        }
        if let Some(child) = p.child {
            let child = s
                .instances
                .get(child)
                .and_then(Option::as_ref)
                .ok_or("dangling cast child")?;
            if child.parent != Some(p.id) {
                return Err("cast child owner mismatch".into());
            }
        }
        live[p.instance] = live[p.instance]
            .checked_add(1)
            .ok_or("cast live-count overflow")?;
        by_id.insert(p.id, p.instance);
    }
    for sound in &s.sound_particles {
        let instance = s
            .instances
            .get(sound.instance)
            .and_then(Option::as_ref)
            .ok_or("missing cast sound owner")?;
        let generator = set
            .generators
            .get(instance.generator)
            .ok_or("missing cast sound generator")?;
        if !ids.insert(sound.id)
            || sound.id >= s.next_id
            || generator.create.kind != KIND_SOUND
            || generator.wave.is_none()
            || !sound.remaining.is_finite()
            || !sound.total.is_finite()
            || sound.total < f32::from(generator.create.life)
            || sound.total
                > f32::from(generator.create.life)
                    + f32::from((generator.create.life_random - 1).max(0))
            || sound.total.fract() != 0.
            || sound.remaining < 1.
            || sound.remaining > sound.total.max(1.)
        {
            return Err("invalid retained cast sound particle".into());
        }
        live[sound.instance] = live[sound.instance]
            .checked_add(1)
            .ok_or("cast live-count overflow")?;
    }
    for (index, slot) in s.instances.iter().enumerate() {
        let Some(i) = slot else {
            continue;
        };
        if i.generator >= set.generators.len()
            || i.live != live[index]
            || i.emitted > s.next_id
            || i.emitted == u32::MAX
            || !i.elapsed.is_finite()
            || !i.countdown.is_finite()
            || i.countdown < 0.
            || i.countdown
                > 1. + f32::from(set.generators[i.generator].interval[0])
                    + f32::from((set.generators[i.generator].interval[1] - 1).max(0))
            || !i.frame.is_finite()
            || !i.bone_rotation.is_finite()
            || !i.anchor_scale.is_finite()
            || !i.spawn.is_finite()
            || i.duration.is_some_and(|v| !v.is_finite())
            || i.handoff
                .is_some_and(|(a, b, c)| !a.is_finite() || !b.is_finite() || !c.is_finite())
        {
            return Err("invalid cast emitter".into());
        }
        let mut parent = i.parent;
        let mut seen = BTreeSet::new();
        seen.insert(index);
        while let Some(id) = parent {
            let parent_index = *by_id.get(&id).ok_or("dangling cast parent")?;
            if !seen.insert(parent_index) {
                return Err("cyclic cast attachment graph".into());
            }
            parent = s
                .instances
                .get(parent_index)
                .and_then(Option::as_ref)
                .ok_or("missing cast parent")?
                .parent;
        }
    }
    Ok(())
}
/// Encode exactly one simulation. Its source/target lifetime identities,
/// action cursors and future pose provider are deliberately NOT established by
/// this primitive; it must not be published as a complete host Continue.
pub fn encode(
    sim: &Simulation,
    cache: &crate::action_effects::Cache,
    entry: usize,
    source: &Pose<'_>,
) -> Result<Vec<u8>, String> {
    encode_with_admission(sim, cache, entry, source, Admission::White)
}
/// Candidate-only Fire codec, separately framed from legacy White bytes.
pub fn encode_fire(
    sim: &Simulation,
    cache: &crate::action_effects::Cache,
    entry: usize,
    source: &Pose<'_>,
    fire: FireAdmission,
) -> Result<Vec<u8>, String> {
    encode_with_admission(sim, cache, entry, source, Admission::Fire(fire))
}
/// Separately framed Fire CPU state retaining sound particles. The caller
/// must bind every retained sound to its fenced audio-worker owner.
pub fn encode_fire_audio(
    sim: &Simulation,
    cache: &crate::action_effects::Cache,
    entry: usize,
    source: &Pose<'_>,
    fire: FireAdmission,
) -> Result<Vec<u8>, String> {
    encode_with_admission(sim, cache, entry, source, Admission::FireAudio(fire))
}
/// Black-family cast track only. The caller supplies the exact sorted root
/// census derived from the bound start/stop/release schedule; it must also
/// authenticate the cast owner, track cursor and actor life separately.
pub fn encode_black_cast(
    sim: &Simulation,
    cache: &crate::action_effects::Cache,
    entry: usize,
    source: &Pose<'_>,
    roots: &[u16],
) -> Result<Vec<u8>, String> {
    encode_with_admission(sim, cache, entry, source, Admission::Black(roots))
}
fn encode_with_admission(
    sim: &Simulation,
    cache: &crate::action_effects::Cache,
    entry: usize,
    source: &Pose<'_>,
    admission: Admission<'_>,
) -> Result<Vec<u8>, String> {
    let (resource, digest) = cache_entry(cache, entry, admission)?;
    validate_with_sounds(
        sim,
        &resource.particles,
        matches!(admission, Admission::Black(_) | Admission::FireAudio(_)),
    )?;
    if let Admission::Fire(fire) | Admission::FireAudio(fire) = admission {
        validate_fire_graph(sim, &resource.particles, fire)?;
    }
    if let Admission::Black(roots) = admission {
        validate_generator_roots(sim, &resource.particles, roots)?;
        validate_black_self_pose(sim, source)?;
    }
    if !source.world.is_finite()
        || source.bones.len() > 256
        || source.bones.iter().any(|m| !m.is_finite())
        || !source.size.is_finite()
        || source
            .light
            .is_some_and(|v| v.iter().any(|x| !x.is_finite()))
        || sim
            .source_points
            .iter()
            .any(|p| usize::from(p.bone) >= source.bones.len())
    {
        return Err("invalid cast source palette".into());
    }
    let mut w = Writer::default();
    w.raw(match admission {
        Admission::White => MAGIC,
        Admission::Fire(_) => FIRE_MAGIC,
        Admission::FireAudio(_) => FIRE_AUDIO_MAGIC,
        Admission::Black(_) => BLACK_MAGIC,
    });
    w.u32(1);
    w.u64(digest);
    w.u32(u32::try_from(entry).map_err(|_| "entry overflow")?);
    if let Admission::Fire(fire) | Admission::FireAudio(fire) = admission {
        w.u16(fire.root);
        w.bool(fire.source_proxy);
        w.bool(fire.target_proxy);
    }
    if let Admission::Black(roots) = admission {
        w.u16(roots.len() as u16);
        for root in roots {
            w.u16(*root);
        }
    }
    let scope = sim.actor_scope.unwrap();
    for id in [scope.source, scope.target, scope.local] {
        put_option(&mut w, id, Writer::u32);
    }
    put_mat(&mut w, source.world);
    w.f32(source.size);
    w.u32(source.bones.len() as u32);
    for &m in source.bones {
        put_mat(&mut w, m);
    }
    put_option(&mut w, source.light, |w, v| w.floats(&v));
    let (world, bones, size) = sim.target_pose.as_ref().unwrap();
    put_mat(&mut w, *world);
    w.f32(*size);
    w.u32(bones.len() as u32);
    for &m in bones {
        put_mat(&mut w, m);
    }
    put_points(&mut w, &sim.source_points);
    put_points(&mut w, &sim.target_points);
    encode_sim(sim, &mut w);
    if matches!(admission, Admission::Black(_) | Admission::FireAudio(_)) {
        put_option(&mut w, sim.feedback_context, |w, context| {
            w.floats(&context.eye);
            w.bool(context.eligible);
        });
        w.u32(sim.sound_particles.len() as u32);
        for sound in &sim.sound_particles {
            w.u32(sound.id);
            w.u32(sound.instance as u32);
            w.f32(sound.remaining);
            w.f32(sound.total);
        }
    }
    if w.0.len() > MAX_BYTES - 8 {
        return Err("cast CPU state exceeds aggregate component bound".into());
    }
    let checksum = world_core::area::fingerprint(&w.0);
    w.u64(checksum);
    Ok(w.0)
}
/// Decode and fully validate a candidate without mutating a live simulation.
pub fn decode(
    bytes: &[u8],
    cache: &crate::action_effects::Cache,
    entry: usize,
) -> Result<Candidate, String> {
    decode_with_admission(bytes, cache, entry, Admission::White)
}
/// Decode only the explicitly admitted Fire generator and endpoint modes.
pub fn decode_fire(
    bytes: &[u8],
    cache: &crate::action_effects::Cache,
    entry: usize,
    fire: FireAdmission,
) -> Result<Candidate, String> {
    decode_with_admission(bytes, cache, entry, Admission::Fire(fire))
}
pub fn decode_fire_audio(
    bytes: &[u8],
    cache: &crate::action_effects::Cache,
    entry: usize,
    fire: FireAdmission,
) -> Result<Candidate, String> {
    decode_with_admission(bytes, cache, entry, Admission::FireAudio(fire))
}
pub fn decode_black_cast(
    bytes: &[u8],
    cache: &crate::action_effects::Cache,
    entry: usize,
    roots: &[u16],
) -> Result<Candidate, String> {
    decode_with_admission(bytes, cache, entry, Admission::Black(roots))
}
fn decode_with_admission(
    bytes: &[u8],
    cache: &crate::action_effects::Cache,
    entry: usize,
    admission: Admission<'_>,
) -> Result<Candidate, String> {
    if bytes.len() < 32 || bytes.len() > MAX_BYTES {
        return Err("invalid cast CPU checkpoint extent".into());
    }
    let body = bytes.len() - 8;
    if world_core::area::fingerprint(&bytes[..body])
        != u64::from_le_bytes(bytes[body..].try_into().unwrap())
    {
        return Err("cast CPU checkpoint checksum mismatch".into());
    }
    let (resource, digest) = cache_entry(cache, entry, admission)?;
    let mut r = Reader::new(&bytes[..body]);
    if r.take(8)?
        != match admission {
            Admission::White => MAGIC,
            Admission::Fire(_) => FIRE_MAGIC,
            Admission::FireAudio(_) => FIRE_AUDIO_MAGIC,
            Admission::Black(_) => BLACK_MAGIC,
        }
        || r.u32()? != 1
        || r.u64()? != digest
        || r.u32()? as usize != entry
    {
        return Err("cast CPU checkpoint cache/entry mismatch".into());
    }
    if let Admission::Fire(fire) | Admission::FireAudio(fire) = admission {
        if r.u16()? != fire.root || r.bool()? != fire.source_proxy || r.bool()? != fire.target_proxy
        {
            return Err("Fire CPU checkpoint admission mismatch".into());
        }
    }
    if let Admission::Black(roots) = admission {
        if usize::from(r.u16()?) != roots.len() {
            return Err("Black cast root count mismatch".into());
        }
        for root in roots {
            if r.u16()? != *root {
                return Err("Black cast root mismatch".into());
            }
        }
    }
    let scope = ActorScope {
        source: get_option(&mut r, Reader::u32)?,
        target: get_option(&mut r, Reader::u32)?,
        local: get_option(&mut r, Reader::u32)?,
    };
    let source_world = get_mat(&mut r)?;
    let source_size = r.f32()?;
    let source_n = r.count(256)?;
    let mut source_bones = Vec::with_capacity(source_n);
    for _ in 0..source_n {
        source_bones.push(get_mat(&mut r)?);
    }
    let source_light = get_option(&mut r, |r| r.floats())?;
    let world = get_mat(&mut r)?;
    let size = r.f32()?;
    let n = r.count(256)?;
    let mut bones = Vec::with_capacity(n);
    for _ in 0..n {
        bones.push(get_mat(&mut r)?);
    }
    let source_points = get_points(&mut r)?;
    let target_points = get_points(&mut r)?;
    let mut sim = decode_sim(&mut r)?;
    if matches!(admission, Admission::Black(_) | Admission::FireAudio(_)) {
        sim.feedback_context = get_option(&mut r, |r| {
            Ok(FeedbackContext {
                eye: r.floats()?,
                eligible: r.bool()?,
            })
        })?;
        let count = r.count(MAX_PARTICLES)?;
        for _ in 0..count {
            sim.sound_particles.push(SoundParticle {
                id: r.u32()?,
                instance: get_index(&mut r)?,
                remaining: r.f32()?,
                total: r.f32()?,
                // The cast paths do not read a sound's level (ops_g).
                state: Default::default(),
            });
        }
    }
    if !r.done() {
        return Err("cast CPU checkpoint trailing bytes".into());
    }
    sim.actor_scope = Some(scope);
    sim.target_pose = Some((world, bones, size));
    sim.source_points = source_points;
    sim.target_points = target_points;
    validate_with_sounds(
        &sim,
        &resource.particles,
        matches!(admission, Admission::Black(_) | Admission::FireAudio(_)),
    )?;
    if let Admission::Fire(fire) | Admission::FireAudio(fire) = admission {
        validate_fire_graph(&sim, &resource.particles, fire)?;
    }
    if let Admission::Black(roots) = admission {
        validate_generator_roots(&sim, &resource.particles, roots)?;
        validate_black_self_pose(
            &sim,
            &Pose {
                world: source_world,
                bones: &source_bones,
                size: source_size,
                light: source_light,
                ground: None,
            },
        )?;
    }
    if sim
        .source_points
        .iter()
        .any(|p| usize::from(p.bone) >= source_bones.len())
    {
        return Err("cast source point outside palette".into());
    }
    Ok(Candidate {
        simulation: sim,
        source: SourcePose {
            world: source_world,
            bones: source_bones,
            size: source_size,
            light: source_light,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scene_history_is_explicitly_foreign_to_legacy_cast_codec() {
        let set = sample_particles();
        let mut sim = Simulation::new(1);
        sim.actor_scope = Some(ActorScope {
            source: Some(1),
            target: Some(2),
            local: Some(1),
        });
        sim.target_pose = Some((Mat4::IDENTITY, vec![Mat4::IDENTITY; 256], 1.));
        validate(&sim, &set).unwrap();
        sim.scene_history.insert(
            0,
            SceneDistanceHistory {
                generator: 0,
                q: Vec3::ZERO,
                local: Mat4::IDENTITY,
                visibility: 1.,
            },
        );
        assert!(validate(&sim, &set).is_err());
        sim.scene_history.clear();
        sim.scene_view_context = Some(scene::ViewContext {
            view: Mat4::IDENTITY,
            models: Vec::new(),
        });
        assert!(validate(&sim, &set).is_err());
        sim.scene_view_context = None;
        sim.scene_emission_camera = Some(SceneEmissionCamera { eye: [0.; 3] });
        assert!(validate(&sim, &set).is_err());
    }
    #[test]
    fn owned_black_cast_cpu_checkpoint_binds_exact_visual_generator() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let (entry, _) = crate::action_effects::bake(
            std::path::Path::new(&root),
            formats::pc_tables::LookRace::HumeMale,
            crate::action_effects::CAST_CATEGORY,
            crate::action_effects::CastFamily::Black as u16,
            crate::action_effects::CastFamily::Black as u16,
        )
        .unwrap();
        let cache = crate::action_effects::Cache {
            entries: vec![entry],
        };
        let entry = &cache.entries[0];
        let bones = vec![Mat4::IDENTITY; 256];
        let pose = |tick: u32| Pose {
            world: Mat4::from_translation(Vec3::new(tick as f32 * 0.01, 0., 0.)),
            bones: &bones,
            size: 1.,
            light: None,
            ground: None,
        };
        for name in [*b"gn10", *b"gn11", *b"gn12", *b"gn13"] {
            let generator = entry
                .particles
                .generators
                .iter()
                .position(|g| g.name == name)
                .expect("owned Black visual generator") as u16;
            let schedule = Schedule {
                launches: vec![Launch {
                    at: 0,
                    duration: 120,
                    generator,
                }],
                stops: Vec::new(),
                handoffs: Vec::new(),
            };
            let mut warm = Simulation::new(0x1234);
            warm.set_actor_scope(Some(ActorScope {
                source: Some(0),
                target: Some(0),
                local: Some(0),
            }));
            for tick in 1..=45 {
                warm.advance_to_between_points(
                    &entry.particles,
                    &schedule,
                    tick,
                    &pose(tick),
                    &pose(tick),
                    &entry.points,
                    &entry.points,
                );
                warm.drain_sounds();
                warm.drain_haptic_requests();
            }
            assert!(warm.live_particles() > 0);
            let bytes = encode_black_cast(&warm, &cache, 0, &pose(45), &[generator]).unwrap();
            assert!(decode(&bytes, &cache, 0).is_err());
            assert!(decode_black_cast(
                &bytes,
                &cache,
                0,
                &[(generator + 1) % entry.particles.generators.len() as u16]
            )
            .is_err());
            let mut cold = decode_black_cast(&bytes, &cache, 0, &[generator])
                .unwrap()
                .simulation;
            for tick in 46..=85 {
                warm.advance_to_between_points(
                    &entry.particles,
                    &schedule,
                    tick,
                    &pose(tick),
                    &pose(tick),
                    &entry.points,
                    &entry.points,
                );
                cold.advance_to_between_points(
                    &entry.particles,
                    &schedule,
                    tick,
                    &pose(tick),
                    &pose(tick),
                    &entry.points,
                    &entry.points,
                );
                assert_eq!(warm.draws(&entry.particles), cold.draws(&entry.particles));
            }
        }
        let sound = entry
            .particles
            .generators
            .iter()
            .position(|g| g.name == *b"gn1s")
            .expect("owned Black sound generator") as u16;
        let schedule = Schedule {
            launches: vec![Launch {
                at: 0,
                duration: 0,
                generator: sound,
            }],
            stops: Vec::new(),
            handoffs: Vec::new(),
        };
        let mut warm = Simulation::new(17);
        warm.set_actor_scope(Some(ActorScope {
            source: Some(0),
            target: Some(0),
            local: Some(0),
        }));
        warm.advance_to_between_points(
            &entry.particles,
            &schedule,
            1,
            &pose(1),
            &pose(1),
            &entry.points,
            &entry.points,
        );
        let starts = warm.drain_sound_events();
        assert_eq!(starts.len(), 1);
        assert_eq!(warm.retained_sounds(&entry.particles).unwrap().len(), 1);
        let bytes = encode_black_cast(&warm, &cache, 0, &pose(1), &[sound]).unwrap();
        let mut cold = decode_black_cast(&bytes, &cache, 0, &[sound])
            .unwrap()
            .simulation;
        assert_eq!(
            warm.retained_sounds(&entry.particles).unwrap(),
            cold.retained_sounds(&entry.particles).unwrap()
        );
        for tick in 2..=20 {
            warm.advance_to_between_points(
                &entry.particles,
                &schedule,
                tick,
                &pose(tick),
                &pose(tick),
                &entry.points,
                &entry.points,
            );
            cold.advance_to_between_points(
                &entry.particles,
                &schedule,
                tick,
                &pose(tick),
                &pose(tick),
                &entry.points,
                &entry.points,
            );
            assert_eq!(
                warm.retained_sounds(&entry.particles).unwrap(),
                cold.retained_sounds(&entry.particles).unwrap()
            );
        }
        warm.cleanup_generator(usize::from(sound), true);
        cold.cleanup_generator(usize::from(sound), true);
        assert_eq!(warm.drain_sound_events(), cold.drain_sound_events());
    }
    #[test]
    fn owned_white_cast_cpu_checkpoint_preserves_births_rng_and_motion() {
        let Some(path) = std::env::var_os("FFXI_ACTION_EFFECTS") else {
            return;
        };
        let cache = crate::action_effects::Cache::read(std::path::Path::new(&path)).unwrap();
        let index = cache
            .entries
            .iter()
            .position(|e| {
                e.key.category == crate::action_effects::CAST_CATEGORY
                    && e.key.action == 0
                    && e.key.race == 1
            })
            .expect("owned White cast entry");
        let entry = &cache.entries[index];
        let bones = vec![Mat4::IDENTITY; 256];
        for name in [*b"gn20", *b"gn21", *b"ge43"] {
            let generator = entry
                .particles
                .generators
                .iter()
                .position(|g| g.name == name)
                .expect("owned White generator");
            let schedule = Schedule {
                launches: vec![Launch {
                    at: 0,
                    duration: 120,
                    generator: generator as u16,
                }],
                stops: Vec::new(),
                handoffs: Vec::new(),
            };
            let mut sim = Simulation::new(0x1234);
            sim.set_actor_scope(Some(ActorScope {
                source: Some(100),
                target: Some(101),
                local: Some(100),
            }));
            let frame = |tick: u32| Pose {
                world: Mat4::from_rotation_translation(
                    Quat::from_rotation_y(tick as f32 * 0.03),
                    Vec3::new(tick as f32 * 0.07, 0., 0.),
                ),
                bones: &bones,
                size: 1.,
                light: None,
                ground: None,
            };
            let target = Pose {
                world: Mat4::from_translation(Vec3::new(2., 0., 0.)),
                bones: &bones,
                size: 1.,
                light: None,
                ground: None,
            };
            for t in 1..=45 {
                sim.advance_to_between_points(
                    &entry.particles,
                    &schedule,
                    t,
                    &frame(t),
                    &target,
                    &entry.points,
                    &entry.points,
                );
                sim.drain_sounds();
                sim.drain_haptic_requests();
            }
            assert!(
                sim.live_particles() > 0,
                "owned generator {:?} emitted",
                name
            );
            if sim.particles.len() >= 2 {
                let mut invalid = sim.clone();
                invalid.particles[1].id = invalid.particles[0].id;
                assert!(
                    encode(&invalid, &cache, index, &frame(45)).is_err(),
                    "duplicate particle IDs rejected"
                );
            }
            let mut invalid = sim.clone();
            invalid.particles[0].position.x = f32::NAN;
            assert!(
                encode(&invalid, &cache, index, &frame(45)).is_err(),
                "nonfinite particle rejected"
            );
            let mut invalid = sim.clone();
            invalid.particles[0].frame_time = f32::MIN_POSITIVE;
            invalid.particles[0].frame_timer = f32::MIN_POSITIVE;
            assert!(
                encode(&invalid, &cache, index, &frame(45)).is_err(),
                "invalid frame clock rejected before it can cause an unbounded update"
            );
            let mut invalid = sim.clone();
            invalid.instances.resize_with(MAX_INSTANCES + 1, || None);
            assert!(
                encode(&invalid, &cache, index, &frame(45)).is_err(),
                "emitter capacity rejected"
            );
            let source = frame(45);
            let bytes = encode(&sim, &cache, index, &source).unwrap();
            // Recompute the checksum after replacing the serialized live state:
            // this tests semantic validation, not just corruption detection.
            let mut forged_sim = sim.clone();
            let emitter_index = forged_sim
                .instances
                .iter()
                .position(Option::is_some)
                .unwrap();
            forged_sim.instances[emitter_index]
                .as_mut()
                .unwrap()
                .countdown = -f32::MAX;
            assert!(encode(&forged_sim, &cache, index, &source).is_err());
            let mut serialized = Writer::default();
            encode_sim(&forged_sim, &mut serialized);
            let mut forged = bytes.clone();
            let end = forged.len() - 8;
            let start = end - serialized.0.len();
            forged[start..end].copy_from_slice(&serialized.0);
            let checksum = world_core::area::fingerprint(&forged[..end]);
            forged[end..].copy_from_slice(&checksum.to_le_bytes());
            assert!(
                decode(&forged, &cache, index).is_err(),
                "forged negative emitter countdown rejected before stepping"
            );
            forged_sim.emitter(&entry.particles, emitter_index, &source, None);
            assert!(
                forged_sim.instances[emitter_index]
                    .as_ref()
                    .unwrap()
                    .stopped,
                "a corrupt in-memory emitter must retire without entering the emission loop"
            );
            for colour in [i32::MIN, i32::MAX] {
                let mut forged_sim = sim.clone();
                forged_sim.particles[0].colour[0] = colour;
                assert!(encode(&forged_sim, &cache, index, &source).is_err());
                let mut serialized = Writer::default();
                encode_sim(&forged_sim, &mut serialized);
                let mut forged = bytes.clone();
                let end = forged.len() - 8;
                let start = end - serialized.0.len();
                forged[start..end].copy_from_slice(&serialized.0);
                let checksum = world_core::area::fingerprint(&forged[..end]);
                forged[end..].copy_from_slice(&checksum.to_le_bytes());
                assert!(
                    decode(&forged, &cache, index).is_err(),
                    "forged out-of-range colour rejected before arithmetic"
                );
            }
            for exhaust_id in [true, false] {
                let mut exhausted = sim.clone();
                if exhaust_id {
                    exhausted.next_id = u32::MAX;
                } else {
                    exhausted.instances[emitter_index].as_mut().unwrap().emitted = u32::MAX;
                }
                assert!(encode(&exhausted, &cache, index, &source).is_err());
                let mut serialized = Writer::default();
                encode_sim(&exhausted, &mut serialized);
                let mut forged = bytes.clone();
                let end = forged.len() - 8;
                let start = end - serialized.0.len();
                forged[start..end].copy_from_slice(&serialized.0);
                let checksum = world_core::area::fingerprint(&forged[..end]);
                forged[end..].copy_from_slice(&checksum.to_le_bytes());
                assert!(decode(&forged, &cache, index).is_err());
                let previous_count = exhausted.particles.len();
                exhausted.birth(&entry.particles, emitter_index, &source, None, None);
                assert_eq!(exhausted.particles.len(), previous_count);
                assert!(exhausted.instances[emitter_index].as_ref().unwrap().stopped);
            }
            let mut cold = decode(&bytes, &cache, index).unwrap();
            assert_eq!(cold.source.world, source.world);
            assert_eq!(cold.source.bones, bones);
            assert_eq!(
                sim.draws(&entry.particles),
                cold.simulation.draws(&entry.particles)
            );
            assert_eq!(
                bytes,
                encode(&cold.simulation, &cache, index, &source).unwrap()
            );
            if name == *b"gn21" {
                assert!(
                    cold.simulation
                        .instances
                        .iter()
                        .flatten()
                        .any(|i| i.parent.is_some()),
                    "riding child emitters survive checkpoint"
                );
            }
            if name == *b"ge43" {
                let fixed: Vec<_> = cold
                    .simulation
                    .particles
                    .iter()
                    .filter_map(|p| p.fixed)
                    .collect();
                assert!(
                    fixed.len() >= 2 && fixed.windows(2).any(|w| w[0] != w[1]),
                    "different birth frames retained"
                );
            }
            for t in 46..=55 {
                let source = frame(t);
                sim.advance_to_between_points(
                    &entry.particles,
                    &schedule,
                    t,
                    &source,
                    &target,
                    &entry.points,
                    &entry.points,
                );
                cold.simulation.advance_to_between_points(
                    &entry.particles,
                    &schedule,
                    t,
                    &source,
                    &target,
                    &entry.points,
                    &entry.points,
                );
                sim.drain_sounds();
                cold.simulation.drain_sounds();
                sim.drain_haptic_requests();
                cold.simulation.drain_haptic_requests();
                assert_eq!(
                    sim.draws(&entry.particles),
                    cold.simulation.draws(&entry.particles),
                    "continuous and cold diverged on tick {t}"
                );
            }
            let mut corrupt = bytes.clone();
            let last = corrupt.len() - 1;
            corrupt[last] ^= 1;
            assert!(decode(&corrupt, &cache, index).is_err());
            let mut wrong_cache = cache.clone();
            wrong_cache.entries[index].source ^= 1;
            assert!(
                decode(&bytes, &wrong_cache, index).is_err(),
                "different resource cache rejected"
            );
            if cache.entries.len() > 1 {
                assert!(decode(&bytes, &cache, (index + 1) % cache.entries.len()).is_err());
            }
            let mut unsupported = sim.clone();
            unsupported.actor_scope = None;
            assert!(encode(&unsupported, &cache, index, &frame(55)).is_err());
        }
    }
}
