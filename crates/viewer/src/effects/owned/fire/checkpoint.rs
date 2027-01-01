//! Bounded, candidate-only Fire CPU state. Actor-life, future pose and color/
//! voice restoration must be proved separately before publishing a candidate.
use super::*;
use asset_cache::action_effects::Cache;
use asset_cache::original_emote_particle::cast_checkpoint as cpu;
const MAGIC: &[u8; 8] = b"FIRECP01";
const MAX_BYTES: usize = 8 * 1024 * 1024;
const MAX_CLONES: usize = 256;
const MAX_CAPTURES: usize = 1024;

fn digest_ops(operations: &[vm::Operation]) -> Result<[u8; 32], String> {
    vm::canonical::identity(operations)
}
fn push_u32(out: &mut Vec<u8>, v: u32) {
    out.extend(v.to_le_bytes());
}
fn push_u64(out: &mut Vec<u8>, v: u64) {
    out.extend(v.to_le_bytes());
}
fn push_f32(out: &mut Vec<u8>, v: f32) {
    out.extend(v.to_bits().to_le_bytes());
}
fn put_life(out: &mut Vec<u8>, life: holds::ActorHandle) {
    push_u32(out, life.entity);
    push_u64(out, life.generation);
}
fn put_endpoint(out: &mut Vec<u8>, endpoint: vm::Endpoint) -> Result<(), String> {
    match endpoint {
        vm::Endpoint::Actor(Some(life)) => {
            out.push(0);
            put_life(out, life);
        }
        vm::Endpoint::Proxy {
            serial,
            actual: Some(life),
        } => {
            out.push(1);
            push_u32(out, serial);
            put_life(out, life);
        }
        _ => return Err("Fire checkpoint missing endpoint life".into()),
    }
    Ok(())
}
fn put_rig(out: &mut Vec<u8>, rig: semantic::RigIdentity) {
    match rig {
        semantic::RigIdentity::Pc(d) => {
            out.push(0);
            out.extend(d);
        }
        semantic::RigIdentity::Creature(id) => {
            out.push(1);
            push_u64(out, id);
        }
    }
}
struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}
impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        let end = self
            .at
            .checked_add(n)
            .ok_or("Fire checkpoint length overflow")?;
        let result = self
            .bytes
            .get(self.at..end)
            .ok_or("truncated Fire checkpoint")?;
        self.at = end;
        Ok(result)
    }
    fn byte(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }
    fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn u64(&mut self) -> Result<u64, String> {
        Ok(u64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }
    fn f32(&mut self) -> Result<f32, String> {
        let x = f32::from_bits(self.u32()?);
        if !x.is_finite() {
            return Err("nonfinite Fire checkpoint".into());
        }
        Ok(x)
    }
    fn life(&mut self) -> Result<holds::ActorHandle, String> {
        let v = holds::ActorHandle {
            entity: self.u32()?,
            generation: self.u64()?,
        };
        if v.generation == 0 {
            return Err("invalid Fire life".into());
        }
        Ok(v)
    }
    fn endpoint(&mut self) -> Result<vm::Endpoint, String> {
        match self.byte()? {
            0 => Ok(vm::Endpoint::Actor(Some(self.life()?))),
            1 => {
                let serial = self.u32()?;
                if serial == 0 {
                    return Err("invalid Fire proxy serial".into());
                }
                Ok(vm::Endpoint::Proxy {
                    serial,
                    actual: Some(self.life()?),
                })
            }
            _ => Err("invalid Fire endpoint tag".into()),
        }
    }
    fn rig(&mut self) -> Result<semantic::RigIdentity, String> {
        match self.byte()? {
            0 => Ok(semantic::RigIdentity::Pc(
                self.take(32)?.try_into().unwrap(),
            )),
            1 => Ok(semantic::RigIdentity::Creature(self.u64()?)),
            _ => Err("invalid Fire rig tag".into()),
        }
    }
}

/// Decode is pending-only: this is not authorization to attach to a new life.
pub(super) struct Candidate {
    pub action: Action,
    pub colors: color::Book,
}
impl Action {
    #[cfg(test)]
    pub(super) fn checkpoint(
        &self,
        cache: &Cache,
        entry: usize,
        instance: u64,
        frames: &BTreeMap<holds::ActorHandle, Frame>,
        colors: &color::Book,
    ) -> Result<Vec<u8>, String> {
        self.checkpoint_with_audio(cache, entry, instance, frames, colors, None, &[])
    }
    #[allow(clippy::too_many_arguments)] // Restore staging carries every independent owner.
    pub(super) fn checkpoint_with_audio(
        &self,
        cache: &Cache,
        entry: usize,
        instance: u64,
        frames: &BTreeMap<holds::ActorHandle, Frame>,
        colors: &color::Book,
        voices: Option<&crate::effects::voices::CapturedFireVoices>,
        callbacks: &[crate::effects::voices::Key],
    ) -> Result<Vec<u8>, String> {
        let age = self
            .last_age
            .ok_or("Fire checkpoint before first service")?;
        if self.clones.len() > MAX_CLONES
            || self.captures.len() > MAX_CAPTURES
            || self.cursor > self.operations.len()
            || self.operations[..self.cursor].iter().any(|op| op.at > age)
            || self.operations[self.cursor..].iter().any(|op| op.at <= age)
        {
            return Err("invalid Fire checkpoint service boundary".into());
        }
        let mut out = Vec::new();
        out.extend(MAGIC);
        out.extend(digest_ops(&self.operations)?);
        if instance == 0 {
            return Err("invalid Fire instance".into());
        }
        let lives = frames.keys().copied().collect::<Vec<_>>();
        color::checkpoint::validate_for(colors, instance, &lives)?;
        let color_bytes = color::checkpoint::encode(colors)?;
        push_u64(&mut out, instance);
        push_u64(&mut out, self.seed);
        push_u32(&mut out, self.cursor as u32);
        push_u32(&mut out, u32::from(age));
        push_u32(
            &mut out,
            u32::try_from(self.next_clone).map_err(|_| "Fire clone id overflow")?,
        );
        push_u32(&mut out, self.captures.len() as u32);
        for (&serial, captured) in &self.captures {
            if serial == 0 || !captured.size.is_finite() {
                return Err("invalid Fire capture".into());
            }
            let c = &captured.frame;
            let s = &c.snapshot;
            let current = frames
                .get(&s.actor)
                .ok_or("Fire capture life unavailable")?;
            if current.capture.rig_identity != c.rig_identity {
                return Err("Fire capture rig mismatch".into());
            }
            push_u32(&mut out, serial);
            put_life(&mut out, s.actor);
            put_rig(&mut out, c.rig_identity);
            push_u64(&mut out, c.pose_revision);
            out.push(match captured.mode {
                proxy::Mode::Frozen => 0,
                proxy::Mode::FollowTranslation => 1,
            });
            push_f32(&mut out, captured.size);
            for x in s
                .root
                .to_array()
                .into_iter()
                .chain(s.orientation.to_array())
                .chain(s.scale.to_array())
                .chain(s.points.iter().flat_map(|p| p.to_array()))
            {
                if !x.is_finite() {
                    return Err("invalid Fire capture values".into());
                }
                push_f32(&mut out, x);
            }
        }
        push_u32(&mut out, self.clones.len() as u32);
        for clone in &self.clones {
            if !clone.pending.is_empty() {
                return Err("Fire checkpoint has pending commands".into());
            }
            let source = self.resolve(clone.source, frames)?;
            self.resolve(clone.target, frames)?;
            let admission = cpu::FireAdmission {
                root: clone.generator,
                source_proxy: matches!(clone.source, vm::Endpoint::Proxy { .. }),
                target_proxy: matches!(clone.target, vm::Endpoint::Proxy { .. }),
            };
            for sound in clone
                .simulation
                .retained_sounds(&cache.entries[entry].particles)?
            {
                if !super::bridge::retained_audio_matches(
                    voices,
                    callbacks,
                    (instance, super::AUDIO_BASE + clone.id, sound.particle),
                    entry,
                    sound.wave,
                ) {
                    return Err("Fire retained sound lacks fenced audio owner".into());
                }
            }
            let bytes = if voices.is_some() || !callbacks.is_empty() {
                cpu::encode_fire_audio(&clone.simulation, cache, entry, &source.pose(), admission)?
            } else {
                cpu::encode_fire(&clone.simulation, cache, entry, &source.pose(), admission)?
            };
            let remaining = MAX_BYTES
                .checked_sub(out.len())
                .ok_or("Fire checkpoint exceeds aggregate bound")?;
            if bytes.len().checked_add(40).is_none_or(|n| n > remaining) {
                return Err("Fire checkpoint exceeds aggregate bound".into());
            }
            push_u32(
                &mut out,
                u32::try_from(clone.id).map_err(|_| "Fire clone id overflow")?,
            );
            push_u32(&mut out, u32::from(clone.generator));
            put_endpoint(&mut out, clone.source)?;
            put_endpoint(&mut out, clone.target)?;
            push_u32(&mut out, bytes.len() as u32);
            out.extend(bytes);
        }
        if out
            .len()
            .checked_add(color_bytes.len())
            .and_then(|n| n.checked_add(36))
            .is_none_or(|n| n > MAX_BYTES)
        {
            return Err("Fire checkpoint exceeds aggregate bound".into());
        }
        push_u32(&mut out, color_bytes.len() as u32);
        out.extend(color_bytes);
        if out.len() > MAX_BYTES - 32 {
            return Err("Fire checkpoint exceeds aggregate bound".into());
        }
        let hash = asset_cache::external_decode::sha256(&out);
        out.extend(hash);
        Ok(out)
    }
}

#[cfg(test)]
pub(super) fn decode_candidate(
    bytes: &[u8],
    cache: &Cache,
    entry: usize,
    instance: u64,
    operations: Vec<vm::Operation>,
    frames: &BTreeMap<holds::ActorHandle, Frame>,
) -> Result<Candidate, String> {
    decode_candidate_with_audio(bytes, cache, entry, instance, operations, frames, None, &[])
}
#[allow(clippy::too_many_arguments)] // Restore staging carries every independent owner.
pub(super) fn decode_candidate_with_audio(
    bytes: &[u8],
    cache: &Cache,
    entry: usize,
    instance: u64,
    operations: Vec<vm::Operation>,
    frames: &BTreeMap<holds::ActorHandle, Frame>,
    voices: Option<&crate::effects::voices::CapturedFireVoices>,
    callbacks: &[crate::effects::voices::Key],
) -> Result<Candidate, String> {
    if bytes.len() < 100 || bytes.len() > MAX_BYTES {
        return Err("invalid Fire checkpoint extent".into());
    }
    let body = bytes.len() - 32;
    if asset_cache::external_decode::sha256(&bytes[..body]) != bytes[body..] {
        return Err("Fire checkpoint checksum mismatch".into());
    }
    let mut r = Reader {
        bytes: &bytes[..body],
        at: 0,
    };
    if r.take(8)? != MAGIC || r.take(32)? != digest_ops(&operations)? {
        return Err("Fire checkpoint operation identity mismatch".into());
    }
    if instance == 0 || r.u64()? != instance {
        return Err("Fire instance identity mismatch".into());
    }
    let seed = r.u64()?;
    let cursor = r.u32()? as usize;
    let age = u16::try_from(r.u32()?).map_err(|_| "invalid Fire age")?;
    let next_clone = r.u32()? as usize;
    let selected = cache.entries.get(entry).ok_or("missing Fire cache entry")?;
    let mut action = Action::new(selected, operations, seed)?;
    if cursor > action.operations.len()
        || action.operations[..cursor].iter().any(|op| op.at > age)
        || action.operations[cursor..].iter().any(|op| op.at <= age)
    {
        return Err("Fire checkpoint operation cursor mismatch".into());
    }
    let count = r.u32()? as usize;
    if count > MAX_CAPTURES {
        return Err("too many Fire captures".into());
    }
    for _ in 0..count {
        let serial = r.u32()?;
        let actor = r.life()?;
        let rig = r.rig()?;
        let revision = r.u64()?;
        let mode = match r.byte()? {
            0 => proxy::Mode::Frozen,
            1 => proxy::Mode::FollowTranslation,
            _ => return Err("invalid Fire proxy mode".into()),
        };
        let size = r.f32()?;
        let mut xyz = || -> Result<Vec3, String> { Ok(Vec3::new(r.f32()?, r.f32()?, r.f32()?)) };
        let root = xyz()?;
        let q = [r.f32()?, r.f32()?, r.f32()?, r.f32()?];
        let orientation = glam::Quat::from_array(q);
        if (orientation.length_squared() - 1.).abs() > 0.001 {
            return Err("invalid Fire capture orientation".into());
        }
        let scale = Vec3::new(r.f32()?, r.f32()?, r.f32()?);
        let mut points = [Vec3::ZERO; 48];
        for point in &mut points {
            *point = Vec3::new(r.f32()?, r.f32()?, r.f32()?);
        }
        let published = frames.get(&actor).ok_or("Fire capture life unavailable")?;
        if serial == 0
            || published.capture.rig_identity != rig
            || revision > published.capture.pose_revision
            || !action.operations[..cursor].iter().any(|op| match op.kind {
                vm::OperationKind::Captured {
                    serial: s,
                    source,
                    follow,
                } if s == serial
                    && mode
                        == if follow {
                            proxy::Mode::FollowTranslation
                        } else {
                            proxy::Mode::Frozen
                        } =>
                {
                    let selected = if source { op.source } else { op.target };
                    actual(selected).ok() == Some(actor)
                }
                _ => false,
            })
        {
            return Err("Fire capture binding mismatch".into());
        }
        let frame = semantic::Capture {
            snapshot: proxy::Snapshot {
                actor,
                root,
                orientation,
                scale,
                points,
            },
            rig_identity: rig,
            pose_revision: revision,
        };
        if action
            .captures
            .insert(serial, Captured { frame, mode, size })
            .is_some()
        {
            return Err("duplicate Fire capture serial".into());
        }
    }
    if action.captures.len()
        != action.operations[..cursor]
            .iter()
            .filter(|op| matches!(op.kind, vm::OperationKind::Captured { .. }))
            .count()
    {
        return Err("Fire capture census mismatch".into());
    }
    let births: Vec<_> = action.operations[..cursor]
        .iter()
        .filter_map(|op| match &op.kind {
            vm::OperationKind::Command(c)
                if c.opcode == 2 && c.args.first().is_some_and(|v| !numeric(*v)) =>
            {
                Some((op, c))
            }
            _ => None,
        })
        .collect();
    if next_clone != births.len() {
        return Err("Fire clone cursor mismatch".into());
    }
    let clone_count = r.u32()? as usize;
    if clone_count > MAX_CLONES {
        return Err("too many Fire clones".into());
    }
    let mut ids = std::collections::BTreeSet::new();
    for _ in 0..clone_count {
        let id = r.u32()? as usize;
        let generator = u16::try_from(r.u32()?).map_err(|_| "Fire generator overflow")?;
        let source = r.endpoint()?;
        let target = r.endpoint()?;
        let n = r.u32()? as usize;
        if n == 0 || n > cpu::MAX_BYTES || n > r.bytes.len().saturating_sub(r.at) {
            return Err("invalid Fire simulation extent".into());
        }
        let data = r.take(n)?;
        let (op, command) = births.get(id).ok_or("Fire clone birth missing")?;
        if !ids.insert(id)
            || command.link != Some(u32::from(generator))
            || op.source != source
            || op.target != target
        {
            return Err("Fire clone provenance mismatch".into());
        }
        let resolved = action.resolve(source, frames)?;
        action.resolve(target, frames)?;
        let admission = cpu::FireAdmission {
            root: generator,
            source_proxy: matches!(source, vm::Endpoint::Proxy { .. }),
            target_proxy: matches!(target, vm::Endpoint::Proxy { .. }),
        };
        let restored = if voices.is_some() || !callbacks.is_empty() {
            cpu::decode_fire_audio(data, cache, entry, admission)?
        } else {
            cpu::decode_fire(data, cache, entry, admission)?
        };
        for sound in restored
            .simulation
            .retained_sounds(&cache.entries[entry].particles)?
        {
            if !super::bridge::retained_audio_matches(
                voices,
                callbacks,
                (instance, super::AUDIO_BASE + id, sound.particle),
                entry,
                sound.wave,
            ) {
                return Err("Fire retained sound lacks staged audio owner".into());
            }
        }
        let expected_scope = px::ActorScope {
            source: Some(actual(source)?.entity),
            target: Some(actual(target)?.entity),
            local: Some(0),
        };
        if restored.simulation.actor_scope() != Some(expected_scope)
            || restored.simulation.tick() != u32::from(age - op.at) + 1
            || restored.source.world.to_cols_array().map(f32::to_bits)
                != resolved.world.to_cols_array().map(f32::to_bits)
            || restored.source.size.to_bits() != resolved.size.to_bits()
            || restored.source.bones.len() != resolved.bones.len()
            || restored
                .source
                .bones
                .iter()
                .zip(resolved.bones.iter())
                .any(|(a, b)| {
                    a.to_cols_array().map(f32::to_bits) != b.to_cols_array().map(f32::to_bits)
                })
        {
            return Err("Fire simulation boundary mismatch".into());
        }
        let draws = restored.simulation.draws(&selected.particles);
        action.clones.push(Clone {
            id,
            generator,
            source,
            target,
            pending: Vec::new(),
            simulation: restored.simulation,
            pool: Default::default(),
            draws,
        });
    }
    let color_len = r.u32()? as usize;
    if color_len == 0 || color_len > r.bytes.len().saturating_sub(r.at) {
        return Err("invalid Fire color extent".into());
    }
    let colors = color::checkpoint::decode(r.take(color_len)?)?;
    color::checkpoint::validate_for(
        &colors,
        instance,
        &frames.keys().copied().collect::<Vec<_>>(),
    )?;
    if r.at != r.bytes.len() {
        return Err("trailing Fire checkpoint bytes".into());
    }
    action.cursor = cursor;
    action.last_age = Some(age);
    action.next_clone = next_clone;
    Ok(Candidate { action, colors })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::effects::{ActorId, ActorPose, SemanticBinding};
    use asset_cache::{
        action_effects,
        creature::{Creature, Motion},
        creature_semantics, pc_semantics,
    };
    use std::path::Path;
    #[test]
    fn owned_fire_candidate_preserves_moving_proxy_and_live_cpu_state() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = Path::new(&root);
        let Some(registry) = std::env::var_os("FFXI_ARMORY_TEST_REGISTRY") else {
            return;
        };
        let registry = asset_cache::avatar::Registry::read(Path::new(&registry)).unwrap();
        let body = registry
            .presentation(world_core::appearance::BodyKey::HumeMale)
            .unwrap();
        let source_bank =
            pc_semantics::Sidecar::bake(&body, &std::fs::read(root.join("ROM/27/82.DAT")).unwrap())
                .unwrap();
        let creature = Creature::load_owned_candidate(root, Path::new("ROM/6/87.DAT")).unwrap();
        let target_bank = creature_semantics::Sidecar::bake(
            &creature,
            &std::fs::read(root.join("ROM/6/87.DAT")).unwrap(),
        )
        .unwrap();
        let (entry, _) =
            action_effects::bake(root, formats::pc_tables::LookRace::HumeMale, 4, 144, 144)
                .unwrap();
        let source = holds::ActorHandle {
            entity: 0,
            generation: 1,
        };
        let target = holds::ActorHandle {
            entity: 7,
            generation: 2,
        };
        let actor = |life: holds::ActorHandle| vm::Actor {
            entity: life.entity,
            state: Some(life),
            ..Default::default()
        };
        let context = vm::Context {
            category: 4,
            source: actor(source),
            targets: vec![vm::Target {
                actor: actor(target),
                variables: [
                    (0x28, vm::Value::Unsigned(0)),
                    (0x2d, vm::Value::Unsigned(20)),
                    (0x2a, vm::Value::Signed(144)),
                ]
                .into_iter()
                .collect(),
            }],
            enabled_content: 1,
            seed: 144,
            ..Default::default()
        };
        let evaluated = entry
            .program
            .as_ref()
            .unwrap()
            .evaluate_operations(&context, entry.window);
        let operations = evaluated.operations;
        let cache = Cache {
            entries: vec![entry],
        };
        let entry = &cache.entries[0];
        let source_points = Arc::new(source_bank.points_for(&body).unwrap().to_vec());
        let target_points = Arc::new(target_bank.points_for(&creature).unwrap().to_vec());
        let frames = |age: u16| {
            let local = body
                .sample_locomotion(asset_cache::character::Locomotion::Idle, f32::from(age))
                .unwrap();
            let poses = [
                ActorPose {
                    semantics: Some(SemanticBinding {
                        rig: semantic::RigIdentity::Pc(body.semantic_rig_identity()),
                        points: source_points.clone(),
                    }),
                    body_points: None,
                    authored_stone_ordinary: false,
                    reaction_state: None,
                    reaction_control_holds: None,
                    head_model: None,
                    ranged: Default::default(),
                    id: ActorId::Player,
                    generation: 1,
                    race: 1,
                    world: Mat4::from_translation(Vec3::new(f32::from(age) * 0.01, 0., 0.)),
                    bones: body.original_bone_frames(&local, None, None).unwrap(),
                    size: body.original_parameters().unwrap().0,
                },
                ActorPose {
                    semantics: Some(SemanticBinding {
                        rig: semantic::RigIdentity::Creature(creature.identity().unwrap()),
                        points: target_points.clone(),
                    }),
                    body_points: None,
                    authored_stone_ordinary: false,
                    reaction_state: None,
                    reaction_control_holds: None,
                    head_model: None,
                    ranged: Default::default(),
                    id: ActorId::Npc(7),
                    generation: 2,
                    race: 0,
                    world: Mat4::from_rotation_translation(
                        glam::Quat::from_rotation_y(f32::from(age) * 0.03),
                        Vec3::new(3., 0., f32::from(age) * 0.01),
                    ),
                    bones: creature.bone_frames(Motion::Move, f32::from(age)).unwrap(),
                    size: 1.,
                },
            ];
            [
                (
                    source,
                    Frame::publish(&poses[0], source, u64::from(age)).unwrap(),
                ),
                (
                    target,
                    Frame::publish(&poses[1], target, u64::from(age)).unwrap(),
                ),
            ]
            .into_iter()
            .collect::<BTreeMap<_, _>>()
        };
        let drain_null = |a: &mut Action| {
            for clone in &mut a.clones {
                for e in clone.simulation.drain_sound_events() {
                    if let px::SoundEvent::Start { particle, .. } = e {
                        clone.simulation.finish_sound_particle(particle);
                    }
                }
            }
        };
        let mut action = Action::new(entry, operations.clone(), 144).unwrap();
        let mut colors = color::Book::default();
        for age in 0..=25 {
            action
                .service(age, 1, entry, &frames(age), &mut colors)
                .unwrap();
            drain_null(&mut action);
            colors.advance(1.).unwrap();
        }
        let live_clone = action.clones.first().expect("owned Fire has a live clone");
        let admission = cpu::FireAdmission {
            root: live_clone.generator,
            source_proxy: matches!(live_clone.source, vm::Endpoint::Proxy { .. }),
            target_proxy: matches!(live_clone.target, vm::Endpoint::Proxy { .. }),
        };
        let published = frames(25);
        let source_attachment = action.resolve(live_clone.source, &published).unwrap();
        assert!(
            cpu::encode(&live_clone.simulation, &cache, 0, &source_attachment.pose()).is_err(),
            "White-only codec must still refuse Fire"
        );
        let fire_cpu = cpu::encode_fire(
            &live_clone.simulation,
            &cache,
            0,
            &source_attachment.pose(),
            admission,
        )
        .unwrap();
        assert!(
            cpu::decode(&fire_cpu, &cache, 0).is_err(),
            "legacy White decoder cannot admit Fire bytes"
        );
        let mut wrong_admission = admission;
        wrong_admission.source_proxy = !wrong_admission.source_proxy;
        assert!(cpu::decode_fire(&fire_cpu, &cache, 0, wrong_admission).is_err());
        let fire_audio = cpu::encode_fire_audio(
            &live_clone.simulation,
            &cache,
            0,
            &source_attachment.pose(),
            admission,
        )
        .unwrap();
        assert!(cpu::decode_fire(&fire_audio, &cache, 0, admission).is_err());
        assert!(cpu::decode_fire_audio(&fire_cpu, &cache, 0, admission).is_err());
        let audio_roundtrip = cpu::decode_fire_audio(&fire_audio, &cache, 0, admission).unwrap();
        assert_eq!(
            audio_roundtrip.simulation.tick(),
            live_clone.simulation.tick()
        );
        assert!(cpu::decode_fire_audio(&fire_audio, &cache, 0, wrong_admission).is_err());
        let checkpoint = action
            .checkpoint(&cache, 0, 1, &frames(25), &colors)
            .expect("actual Fire CPU state should encode after null voice drainage");
        let restored =
            decode_candidate(&checkpoint, &cache, 0, 1, operations.clone(), &frames(25)).unwrap();
        let mut candidate = restored.action;
        let mut cold_colors = restored.colors;
        assert_eq!(
            candidate
                .checkpoint(&cache, 0, 1, &frames(25), &cold_colors)
                .unwrap(),
            checkpoint
        );
        let mut damaged = checkpoint.clone();
        damaged[40] ^= 1;
        assert!(decode_candidate(&damaged, &cache, 0, 1, operations.clone(), &frames(25)).is_err());
        let mut wrong = frames(25);
        wrong.remove(&target);
        assert!(decode_candidate(&checkpoint, &cache, 0, 1, operations.clone(), &wrong).is_err());
        assert!(
            decode_candidate(&checkpoint, &cache, 0, 2, operations.clone(), &frames(25)).is_err()
        );
        for age in 26..=35 {
            let published = frames(age);
            action
                .service(age, 1, entry, &published, &mut colors)
                .unwrap();
            candidate
                .service(age, 1, entry, &published, &mut cold_colors)
                .unwrap();
            drain_null(&mut action);
            drain_null(&mut candidate);
            colors.advance(1.).unwrap();
            cold_colors.advance(1.).unwrap();
            assert_eq!(
                action
                    .checkpoint(&cache, 0, 1, &published, &colors)
                    .unwrap(),
                candidate
                    .checkpoint(&cache, 0, 1, &published, &cold_colors)
                    .unwrap()
            );
        }
    }
}
