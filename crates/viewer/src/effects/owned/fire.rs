//! Live, ordered Fire attachment service. The offline adapter publishes body
//! palettes before this service, admits uniform model scale and explicitly uses
//! zero extra root-vertical adjustment. These are engine presentation policies.
//! A cold result without its original capture is never reconstructed here.
// Candidate assembly is exercised against owned state, but not admitted to
// normal Save/Continue before host receipt/life and future-pose restoration.
pub(super) mod bridge;
mod checkpoint;
#[cfg(test)]
mod paid;
use super::{ActorPose, Life};
use asset_cache::{
    action_effects::{color, holds, proxy, scheduler as vm, semantic, Entry},
    original_emote_effect::presentation,
    original_emote_particle as px,
};
use glam::{Mat4, Vec3};
use std::{collections::BTreeMap, sync::Arc};
pub(super) const AUDIO_BASE: usize = 4096;

#[derive(Clone)]
pub(super) struct Frame {
    capture: semantic::Capture,
    attachment: Attachment,
}
#[derive(Clone)]
struct Attachment {
    world: Mat4,
    bones: Arc<Vec<Mat4>>,
    points: Arc<Vec<px::Point>>,
    size: f32,
}
impl Attachment {
    fn pose(&self) -> px::Pose<'_> {
        px::Pose {
            world: self.world,
            bones: &self.bones,
            size: self.size,
            light: None,
            ground: None,
        }
    }
}
impl Frame {
    fn publish(pose: &ActorPose, life: holds::ActorHandle, revision: u64) -> Result<Self, String> {
        let binding = pose
            .semantics
            .as_ref()
            .ok_or("Fire semantic table unavailable")?;
        let world = presentation().inverse() * pose.world * presentation();
        let (scale, orientation, _) = world.to_scale_rotation_translation();
        if !scale.is_finite()
            || scale.min_element() <= 0.
            || (scale.x - scale.y).abs() > 0.00001
            || (scale.x - scale.z).abs() > 0.00001
        {
            return Err("Fire requires an explicit uniform model scale".into());
        }
        let capture = semantic::capture(
            &binding.points,
            semantic::Context {
                actor: life,
                rig_identity: binding.rig,
                pose_revision: revision,
                pose: px::Pose {
                    world,
                    bones: &pose.bones,
                    size: pose.size,
                    light: None,
                    ground: None,
                },
                orientation,
                model_scale: Vec3::splat(scale.x * pose.size),
                zero_vertical: true,
            },
        )?;
        Ok(Self {
            capture,
            attachment: Attachment {
                world,
                bones: Arc::new(pose.bones.clone()),
                points: binding.points.clone(),
                size: pose.size,
            },
        })
    }
}
pub(super) fn publish(
    poses: &[ActorPose],
    lives: &[Life],
    revision: u64,
) -> BTreeMap<holds::ActorHandle, Frame> {
    poses
        .iter()
        .filter_map(|pose| {
            let life = lives
                .iter()
                .find(|l| l.id == pose.id && l.base == pose.generation)?;
            Frame::publish(pose, life.handle, revision)
                .ok()
                .map(|frame| (life.handle, frame))
        })
        .collect()
}
fn actual(endpoint: vm::Endpoint) -> Result<holds::ActorHandle, String> {
    match endpoint {
        vm::Endpoint::Actor(life) | vm::Endpoint::Proxy { actual: life, .. } => life,
    }
    .ok_or_else(|| "Fire endpoint has no retained actor life".into())
}
#[derive(Clone)]
struct Captured {
    frame: semantic::Capture,
    mode: proxy::Mode,
    size: f32,
}
impl Captured {
    fn attachment(&self) -> Attachment {
        let s = &self.frame.snapshot;
        let world = Mat4::from_rotation_translation(s.orientation, s.root);
        let inverse = world.inverse();
        // This transport is restricted to the certified Fire position/heading
        // consumers. It does not pretend to reconstruct proxy full-point frames.
        let points = px::Point::position_only_table();
        let bones = s
            .points
            .iter()
            .map(|p| Mat4::from_translation(inverse.transform_point3(*p)))
            .collect();
        Attachment {
            world,
            bones: Arc::new(bones),
            points: Arc::new(points),
            size: self.size,
        }
    }
}
pub(super) struct Clone {
    pub id: usize,
    pub generator: u16,
    source: vm::Endpoint,
    target: vm::Endpoint,
    pending: Vec<px::ActionOp>,
    pub simulation: px::Simulation,
    pub pool: crate::emote_effect::ParticlePool,
    pub draws: Vec<px::Draw>,
}
pub(super) struct Action {
    operations: Vec<vm::Operation>,
    cursor: usize,
    captures: BTreeMap<u32, Captured>,
    pub clones: Vec<Clone>,
    next_clone: usize,
    pub last_age: Option<u16>,
    seed: u64,
}
impl Action {
    pub fn new(entry: &Entry, operations: Vec<vm::Operation>, seed: u64) -> Result<Self, String> {
        if !entry.has_fire_provenance()
            || entry.key.category != 4
            || entry.key.action != 144
            || operations.is_empty()
            || operations.len() > 16384
            || operations
                .iter()
                .any(|op| matches!(op.kind, vm::OperationKind::Abort))
            || operations.windows(2).any(|w| w[0].at > w[1].at)
        {
            return Err("Fire requires a complete ordered owned operation stream".into());
        }
        for op in &operations {
            let vm::OperationKind::Command(command) = &op.kind else {
                continue;
            };
            if command.opcode == 2 && command.args.first().is_some_and(|v| !numeric(*v)) {
                let generator = command
                    .link
                    .and_then(|i| entry.particles.generators().get(i as usize))
                    .ok_or("Fire generator resource unavailable")?;
                let source_proxy = matches!(op.source, vm::Endpoint::Proxy { .. });
                let target_proxy = matches!(op.target, vm::Endpoint::Proxy { .. });
                if (source_proxy || target_proxy)
                    && !entry.particles.supports_position_only_endpoints(
                        command.link.unwrap() as usize,
                        source_proxy,
                        target_proxy,
                    )
                {
                    return Err(format!("Fire generator {} anchor{} has an unsupported proxy position/frame consumer",
                        String::from_utf8_lossy(&generator.name()), generator.anchor_type()));
                }
            }
        }
        Ok(Self {
            operations,
            cursor: 0,
            captures: BTreeMap::new(),
            clones: Vec::new(),
            next_clone: 0,
            last_age: None,
            seed,
        })
    }
    fn resolve(
        &self,
        endpoint: vm::Endpoint,
        frames: &BTreeMap<holds::ActorHandle, Frame>,
    ) -> Result<Attachment, String> {
        let life = actual(endpoint)?;
        let frame = frames
            .get(&life)
            .ok_or("Fire published actor pose unavailable")?;
        match endpoint {
            vm::Endpoint::Actor(_) => Ok(frame.attachment.clone()),
            vm::Endpoint::Proxy { serial, .. } => {
                let captured = self
                    .captures
                    .get(&serial)
                    .ok_or("Fire retained capture unavailable")?;
                if captured.frame.snapshot.actor != life {
                    return Err("Fire proxy actor life mismatch".into());
                }
                Ok(captured.attachment())
            }
        }
    }
    pub fn service(
        &mut self,
        age: u16,
        instance: u64,
        entry: &Entry,
        frames: &BTreeMap<holds::ActorHandle, Frame>,
        colors: &mut color::Book,
    ) -> Result<(), String> {
        if self.last_age == Some(age) {
            return Ok(());
        }
        if self
            .last_age
            .map_or(age != 0, |previous| previous.checked_add(1) != Some(age))
        {
            return Err("Fire service requires retained sequential pose history".into());
        }
        for captured in self.captures.values_mut() {
            let snapshot = &mut captured.frame.snapshot;
            if let Some(current) = frames.get(&snapshot.actor) {
                if captured.mode == proxy::Mode::FollowTranslation {
                    let delta = current.capture.snapshot.root - snapshot.root;
                    snapshot.root = current.capture.snapshot.root;
                    for p in &mut snapshot.points {
                        *p += delta;
                    }
                }
            }
        }
        // The exact source/target life must survive. A reused entity cannot
        // inherit a clone or its child particles from the previous generation.
        self.clones.retain(|clone| {
            [clone.source, clone.target]
                .iter()
                .all(|endpoint| actual(*endpoint).is_ok_and(|life| frames.contains_key(&life)))
        });
        while let Some(op) = self
            .operations
            .get(self.cursor)
            .filter(|op| op.at == age)
            .cloned()
        {
            self.cursor += 1;
            match op.kind {
                vm::OperationKind::Captured {
                    serial,
                    source,
                    follow,
                } => {
                    if self.captures.len() >= 1024 || self.captures.contains_key(&serial) {
                        return Err("Fire capture capacity or duplicate identity".into());
                    }
                    let endpoint = if source { op.source } else { op.target };
                    let frame = frames
                        .get(&actual(endpoint)?)
                        .ok_or("Fire capture pose unavailable")?;
                    self.captures.insert(
                        serial,
                        Captured {
                            frame: frame.capture,
                            mode: if follow {
                                proxy::Mode::FollowTranslation
                            } else {
                                proxy::Mode::Frozen
                            },
                            size: frame.attachment.size,
                        },
                    );
                }
                vm::OperationKind::Command(command) => match command.opcode {
                    2 if command.args.first().is_some_and(|v| !numeric(*v)) => {
                        self.resolve(op.source, frames)?;
                        self.resolve(op.target, frames)?;
                        if self.clones.len() >= 256 {
                            return Err("Fire live generator bound exceeded".into());
                        }
                        let generator =
                            u16::try_from(command.link.ok_or("Fire launch has no resource")?)
                                .map_err(|_| "Fire resource index overflow")?;
                        let id = self.next_clone;
                        self.next_clone += 1;
                        self.clones.push(Clone {
                            id,
                            generator,
                            source: op.source,
                            target: op.target,
                            pending: vec![px::ActionOp::Launch {
                                generator,
                                duration: command.duration,
                            }],
                            simulation: px::Simulation::new(self.seed ^ ((id as u64) << 32)),
                            pool: Default::default(),
                            draws: Vec::new(),
                        });
                    }
                    0x1e | 0x2d => {
                        if let Some(generator) = command.link {
                            for clone in &mut self.clones {
                                if u32::from(clone.generator) == generator
                                    && clone.source == op.source
                                    && clone.target == op.target
                                {
                                    clone.pending.push(if command.opcode == 0x1e {
                                        px::ActionOp::HardStop(clone.generator)
                                    } else {
                                        px::ActionOp::SoftStop(clone.generator)
                                    });
                                }
                            }
                        }
                    }
                    0x2a => {
                        if command.args.len() != 2
                            || command.args[1] != 0
                            || command.args[0] >> 24 != 128
                        {
                            return Err(
                                "Fire color mode outside admitted ordinary RGB contract".into()
                            );
                        }
                        let actor = actual(op.target)?;
                        if frames.contains_key(&actor) {
                            if colors.color(actor).is_none() {
                                colors.register(actor, 0x80808080)?;
                                // This engine has no other color-lock producer.
                                colors.set_locks(actor, Some(&[]))?;
                            }
                            colors.begin(
                                holds::Owner {
                                    instance,
                                    task: op.task,
                                },
                                actor,
                                command.args[0],
                                command.duration as i16,
                                op.scheduler_speed,
                            )?;
                        }
                    }
                    _ => {}
                },
                _ => {}
            }
        }
        let attachments = self
            .clones
            .iter()
            .map(|clone| {
                Ok((
                    self.resolve(clone.source, frames)?,
                    self.resolve(clone.target, frames)?,
                ))
            })
            .collect::<Result<Vec<_>, String>>()?;
        for (clone, (source, target)) in self.clones.iter_mut().zip(attachments) {
            clone.simulation.set_actor_scope(Some(px::ActorScope {
                source: Some(actual(clone.source)?.entity),
                target: Some(actual(clone.target)?.entity),
                local: Some(0),
            }));
            clone.simulation.advance_scene_tick_between_points(
                &entry.particles,
                &clone.pending,
                &source.pose(),
                &target.pose(),
                &source.points,
                &target.points,
            )?;
            clone.pending.clear();
            clone.draws = clone.simulation.draws(&entry.particles);
        }
        self.last_age = Some(age);
        Ok(())
    }
}
fn numeric(word: u32) -> bool {
    word.to_le_bytes().iter().all(u8::is_ascii_digit)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::effects::{ActorId, SemanticBinding};
    use asset_cache::{
        action_effects,
        creature::{Creature, Motion},
        creature_semantics,
    };
    use glam::Quat;
    use std::path::Path;

    #[test]
    fn owned_fire_live_operations_keep_capture_across_restore_and_moving_bones() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = Path::new(&root);
        let (entry, _) =
            action_effects::bake(root, formats::pc_tables::LookRace::HumeMale, 4, 144, 144)
                .unwrap();
        let creature = Creature::load_owned_candidate(root, Path::new("ROM/6/87.DAT")).unwrap();
        let sidecar = creature_semantics::Sidecar::bake(
            &creature,
            &std::fs::read(root.join("ROM/6/87.DAT")).unwrap(),
        )
        .unwrap();
        let binding = SemanticBinding {
            rig: semantic::RigIdentity::Creature(creature.identity().unwrap()),
            points: Arc::new(sidecar.points_for(&creature).unwrap().to_vec()),
        };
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
        let evaluation = entry
            .program
            .as_ref()
            .unwrap()
            .evaluate_operations(&context, entry.window);
        eprintln!("Fire operation diagnostics: {:?}", evaluation.diagnostics);
        let mut action = Action::new(&entry, evaluation.operations, 144).unwrap();
        let pose = |age: u16, life: holds::ActorHandle| {
            let offset = if life == source {
                -f32::from(age) * 0.01
            } else {
                2. + f32::from(age) * 0.01
            };
            ActorPose {
                semantics: Some(binding.clone()),
                body_points: None,
                authored_stone_ordinary: false,
                reaction_state: None,
                reaction_control_holds: None,
                head_model: None,
                ranged: Default::default(),
                id: if life == source {
                    ActorId::Player
                } else {
                    ActorId::Npc(life.entity)
                },
                generation: life.generation,
                race: 0,
                world: Mat4::from_rotation_translation(
                    Quat::from_rotation_y(
                        f32::from(age) * if life == source { -0.02 } else { 0.03 },
                    ),
                    Vec3::new(offset, 0., 0.),
                ),
                bones: creature.bone_frames(Motion::Move, f32::from(age)).unwrap(),
                size: 1.,
            }
        };
        let frames = |age| {
            [source, target]
                .into_iter()
                .map(|life| {
                    (
                        life,
                        Frame::publish(&pose(age, life), life, u64::from(age)).unwrap(),
                    )
                })
                .collect::<BTreeMap<_, _>>()
        };
        let mut colors = color::Book::default();
        let mut first = None;
        let mut first_source = None;
        let mut rendered_distortion = false;
        for age in 0..=200 {
            let published = frames(age);
            action
                .service(age, 1, &entry, &published, &mut colors)
                .unwrap();
            colors.advance(1.).unwrap();
            if age == 0 {
                first_source = Some(published[&source].capture);
                first = Some(
                    action
                        .captures
                        .values()
                        .find(|c| c.frame.snapshot.actor == target)
                        .unwrap()
                        .frame,
                );
            }
            if age == 24 {
                assert_eq!(colors.color(target), Some(0x804080bf));
            }
            if age == 39 {
                assert_eq!(colors.color(target), Some(0x800080ff));
            }
            if age == 148 {
                assert_eq!(colors.color(target), Some(0x80808080));
            }
            assert_eq!(colors.color(source), None);
            rendered_distortion |= action
                .clones
                .iter()
                .any(|c| c.draws.iter().any(|d| d.fire_distortion.is_some()));
            if age == 49 {
                let captured = &action
                    .captures
                    .values()
                    .find(|c| c.frame.snapshot.actor == target)
                    .unwrap()
                    .frame;
                let first = first.unwrap();
                assert_eq!(captured.pose_revision, 0);
                assert_eq!(captured.snapshot.orientation, first.snapshot.orientation);
                let expected = first.snapshot.points[1] + published[&target].capture.snapshot.root
                    - first.snapshot.root;
                assert!(captured.snapshot.points[1].distance(expected) < 0.00001);
                assert!(
                    captured.snapshot.points[1]
                        .distance(published[&target].capture.snapshot.points[1])
                        > 0.001
                );
                let named = |name| {
                    action
                        .clones
                        .iter()
                        .find(|c| {
                            entry.particles.generators()[usize::from(c.generator)].name() == name
                        })
                        .unwrap()
                };
                assert!(
                    matches!(named(*b"g005").target, vm::Endpoint::Proxy { actual: Some(life), .. } if life == target)
                );
                assert_eq!(named(*b"g004").target, vm::Endpoint::Actor(Some(target)));
                assert!(
                    matches!(named(*b"ge30").source, vm::Endpoint::Proxy { actual: Some(life), .. } if life == source)
                );
                let captured_source = action
                    .captures
                    .values()
                    .find(|c| c.frame.snapshot.actor == source)
                    .unwrap();
                let initial_source = first_source.unwrap();
                assert_eq!(captured_source.frame.pose_revision, 0);
                assert_eq!(
                    captured_source.frame.snapshot.orientation,
                    initial_source.snapshot.orientation
                );
                for index in [0, 23] {
                    let expected = initial_source.snapshot.points[index]
                        + published[&source].capture.snapshot.root
                        - initial_source.snapshot.root;
                    assert!(
                        captured_source.frame.snapshot.points[index].distance(expected) < 0.00001
                    );
                }
                let ticks: Vec<_> = action.clones.iter().map(|c| c.simulation.tick()).collect();
                action
                    .service(age, 1, &entry, &published, &mut colors)
                    .unwrap();
                assert_eq!(
                    ticks,
                    action
                        .clones
                        .iter()
                        .map(|c| c.simulation.tick())
                        .collect::<Vec<_>>()
                );
            }
        }
        assert!(
            rendered_distortion,
            "actual owned g005 must reach the live draw path"
        );
        assert!(
            !action.clones.is_empty(),
            "task end does not clear independent clones"
        );
        assert!(action
            .service(202, 1, &entry, &frames(202), &mut colors)
            .is_err());
        let mut replaced = frames(201);
        replaced.remove(&target);
        let replacement = holds::ActorHandle {
            generation: 3,
            ..target
        };
        replaced.insert(
            replacement,
            Frame::publish(&pose(201, replacement), replacement, 201).unwrap(),
        );
        action
            .service(201, 1, &entry, &replaced, &mut colors)
            .unwrap();
        assert!(action
            .clones
            .iter()
            .all(|c| actual(c.target).unwrap() != target));
    }
}
