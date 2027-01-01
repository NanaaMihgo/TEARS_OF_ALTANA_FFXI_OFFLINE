//! The bodies of the pets that are not automatons: a jug pet, wyvern,
//! avatar or spirit has its owned model from the pet model cache
//! (`FFXI_PETS`, `asset_cache::pet_models`), a charmed monster keeps the body
//! it stood with. The host owns the pet; this poses it from the host's
//! state: idle, run, strike with each blow, the clip of a Ready move, and
//! the death clip when it falls (`battle::Kind::PetFell`).
use asset_cache::{
    creature::{Creature, Motion},
    monster_skill_motions::ModelMotions,
    pet_models::Shelf,
};
use engine::mesh::MeshData;
use formats::motion::Motion as Clip;
use glam::{Mat4, Quat, Vec3};
use std::sync::Arc;
use world_core::{beastmaster::MoveId, pets};

/// The entity an owned effect finds pet `slot` by (0 the player's, 1 an
/// enemy's): zone 0, where no world actor is.
pub const fn entity(slot: u32) -> u32 {
    0x0100_0f00 | slot
}

/// ENGINE: ticks a change of motion takes, a clip takes to come in and give
/// way, the fallen body lies, and it fades.
const BLEND: u64 = 12;
const LIES: u64 = 180;
const FADES: u64 = 60;
/// Slower than this (metres a second) the pet stands.
const STANDS: f32 = 0.3;

fn shelf() -> Option<&'static Shelf> {
    static SHELF: std::sync::OnceLock<Option<Shelf>> = std::sync::OnceLock::new();
    SHELF
        .get_or_init(|| {
            let path = std::env::var_os("FFXI_PETS")?;
            match Shelf::open(std::path::Path::new(&path)) {
                Ok(shelf) => Some(shelf),
                Err(error) => {
                    log::warn!("pet models unavailable ({error}); pets are drawn as markers");
                    None
                }
            }
        })
        .as_ref()
}

/// What a pet is drawn with.
#[derive(Clone)]
struct Body {
    rig: Arc<Creature>,
    clips: Option<Arc<ModelMotions>>,
    /// It has no death clip.
    fades: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Source {
    Model(u16),
    Charmed(u32),
}
fn source(pet: pets::State) -> Option<Source> {
    match pet.source_actor().filter(|id| *id != 0) {
        Some(id) => Some(Source::Charmed(id)),
        None => world_core::pet_looks::model(pet.profile_reference()?.id).map(Source::Model),
    }
}

/// A clip played over the ordinary motion.
#[derive(Clone)]
struct Act {
    /// `None`: the body's own strike.
    clip: Option<Arc<Clip>>,
    started: u64,
    ticks: f32,
}
impl Act {
    /// The clip's fraction and weight at `tick`; `None` when it is over.
    fn at(&self, tick: u64) -> Option<(f32, f32)> {
        let t = tick.checked_sub(self.started)? as f32;
        let edge = (BLEND as f32 / 2.).min(self.ticks / 2.).max(1.);
        (t < self.ticks).then(|| {
            (
                t / self.ticks,
                (t / edge).min((self.ticks - t) / edge).clamp(0., 1.),
            )
        })
    }
}

/// One frame of a pet.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Pose {
    motion: Motion,
    frame: f32,
    /// The motion it leaves and this one's share.
    from: Option<(Motion, f32, f32)>,
}

/// The state the host gives for one frame.
#[derive(Clone, Copy)]
struct Now {
    pet: pets::State,
    position: Vec3,
    tick: u64,
    /// It fell since the last frame.
    fell: bool,
}

/// One pet slot's playback.
#[derive(Default)]
pub struct Presenter {
    life: Option<(u32, u64, Source)>,
    body: Option<Body>,
    act: Option<Act>,
    /// The paid action the act was started by (its start tick).
    acted: Option<u64>,
    pose: Option<Pose>,
    /// The tick the motion changed, and the motion before with its frame.
    changed: Option<(u64, Motion, f32)>,
    stride: f32,
    speed: f32,
    last: Option<(u64, Vec3)>,
    place: Mat4,
    fallen: Option<u64>,
    seen: Option<u64>,
    generation: u64,
}

/// What to draw.
pub struct Drawn {
    pub rig: Arc<Creature>,
    pub mesh: Result<MeshData, asset_cache::character::CharacterError>,
    pub model: Mat4,
    pub opacity: f32,
    /// A new body: upload it whole.
    pub generation: u64,
}

impl Presenter {
    /// The pet of `slot` this frame. `Ok(None)`: this module draws nothing;
    /// `Err(())`: there is a pet, and no body for it is known (the marker's).
    pub fn update(
        &mut self,
        state: &crate::play::PlayState,
        slot: u32,
        charmed: Option<&Arc<Creature>>,
    ) -> Result<Option<Drawn>, ()> {
        let pet = if slot == 0 {
            state.pets.player()
        } else {
            state.pets.hostile()
        };
        let newest = state.battle.entries().iter().map(|e| e.sequence).max();
        let fell = slot == 0
            && self.seen.is_some_and(|seen| {
                state.battle.entries().iter().any(|e| {
                    e.sequence > seen && matches!(e.kind, world_core::battle::Kind::PetFell { .. })
                })
            });
        self.seen = newest.or(self.seen).or(Some(0));
        let scene = state.area.as_ref().map_or(0, |a| a.binding().scene);
        if self.life.is_some_and(|(_, s, _)| s != scene) {
            self.clear();
        }
        let now = Now {
            pet,
            position: state.pet_drawn_position(slot, pet.position()),
            tick: state.clock.ticks(),
            fell,
        };
        self.follow(now, &|source| match source {
            Source::Model(model) => load(model),
            Source::Charmed(_) => charmed.map(|rig| Body {
                rig: rig.clone(),
                clips: rig.identity().ok().and_then(|id| {
                    let motions = crate::npc_body::monster_skill_motions()?;
                    motions.model(id).cloned().map(Arc::new)
                }),
                fades: false,
            }),
        })?;
        Ok(self.drawn(now.tick))
    }
    fn clear(&mut self) {
        *self = Self {
            seen: self.seen,
            ..Self::default()
        };
    }
    /// Step to this frame.
    fn follow(&mut self, now: Now, body: &dyn Fn(Source) -> Option<Body>) -> Result<(), ()> {
        let Now {
            pet, tick, fell, ..
        } = now;
        let standing = pet.present() && pet.alive() && pet.placed();
        if !standing {
            // A fallen pet lies a while; one sent away is gone at once.
            if fell && self.body.is_some() && self.fallen.is_none() {
                self.fallen = Some(tick);
                self.act = None;
                self.turn(Motion::Downed, tick);
            }
            match self.fallen {
                Some(at) if tick >= at && tick - at < LIES => self.down(tick - at),
                _ => self.clear(),
            }
            return Ok(());
        }
        let source = source(pet).ok_or(())?;
        let life = (pet.generation(), pet.scene(), source);
        if self.life != Some(life) {
            self.clear();
            self.life = Some(life);
            self.body = body(source);
            self.generation = crate::effects::fresh_actor_generation();
        }
        let Some(body) = self.body.clone() else {
            // The cache has no such body (or there is no cache).
            return if shelf().is_some() { Ok(()) } else { Err(()) };
        };
        self.place =
            Mat4::from_rotation_translation(Quat::from_rotation_y(pet.heading()), now.position);
        let (last, before) = self.last.unwrap_or((tick, now.position));
        if tick != last {
            let ticks = tick.checked_sub(last).unwrap_or(1) as f32;
            let moved = (now.position - before).with_y(0.).length();
            let speed = if moved > 5. { 0. } else { moved * 60. / ticks };
            self.speed += (speed - self.speed) * (1. - 0.75f32.powf(ticks.min(20.)));
            let rate = (self.speed / world_core::area_motion::SPEED)
                .min(crate::npc_animation::Pace::MAX_RATE);
            self.stride += rate * ticks;
        }
        if tick != last || self.last.is_none() {
            self.last = Some((tick, now.position));
        }
        let motion = if self.speed > STANDS {
            Motion::Move
        } else {
            Motion::Idle
        };
        self.turn(motion, tick);
        let steps = match motion {
            Motion::Move => self.stride,
            _ => tick as f32,
        };
        let (Ok(period), Ok(rate)) = (body.rig.period(motion), body.rig.frames_per_tick(motion))
        else {
            return Ok(());
        };
        self.set((f64::from(steps) * f64::from(rate) % f64::from(period)) as f32);
        self.begin(pet, tick, &body);
        Ok(())
    }
    /// The act a newly paid action starts.
    fn begin(&mut self, pet: pets::State, tick: u64, body: &Body) {
        let Some(paid) = pet.pending() else {
            return;
        };
        let started = tick.saturating_sub(u64::from(paid.windup.saturating_sub(paid.remaining)));
        if self.acted.is_some_and(|at| at.abs_diff(started) <= 1) {
            return;
        }
        self.acted = Some(started);
        let clip = MoveId::decode(paid.action)
            .ok()
            .filter(|_| matches!(pet.kind(), Some(pets::Kind::Jug | pets::Kind::Charmed)))
            .and_then(world_core::pet_looks::animation)
            .and_then(|a| {
                let file = asset_cache::pet_models::effect_file(a);
                let files = &body.clips.as_ref()?.files;
                files.iter().find(|(f, _)| *f == file)?.1.first()
            });
        self.act = match clip {
            Some(clip) if clip.timing.is_finite() && clip.timing > 0. => {
                let frames = f32::from(clip.frame_count.saturating_sub(1).max(1));
                Some(Act {
                    ticks: frames / (clip.timing * 0.5),
                    clip: Some(Arc::new(clip.clone())),
                    started,
                })
            }
            _ => body
                .rig
                .period(Motion::Strike)
                .and_then(|p| Ok(p / body.rig.frames_per_tick(Motion::Strike)?))
                .ok()
                .map(|ticks| Act {
                    clip: None,
                    started,
                    ticks,
                }),
        };
    }
    fn turn(&mut self, motion: Motion, tick: u64) {
        if let Some(p) = self.pose.filter(|p| p.motion != motion) {
            self.changed = Some((tick, p.motion, p.frame));
        }
        let from = self.changed.and_then(|(at, motion, frame)| {
            let share = tick.saturating_sub(at) as f32 / BLEND as f32;
            (share < 1.).then_some((motion, frame, share))
        });
        let frame = self
            .pose
            .filter(|p| p.motion == motion)
            .map_or(0., |p| p.frame);
        self.pose = Some(Pose {
            motion,
            frame,
            from,
        });
    }
    fn set(&mut self, frame: f32) {
        if let Some(p) = &mut self.pose {
            p.frame = frame;
        }
    }
    /// The fall, `age` ticks in.
    fn down(&mut self, age: u64) {
        let Some(body) = self.body.clone().filter(|b| !b.fades) else {
            return;
        };
        let (Ok(period), Ok(rate)) = (
            body.rig.period(Motion::Downed),
            body.rig.frames_per_tick(Motion::Downed),
        ) else {
            return;
        };
        let tick = self.fallen.unwrap_or(0) + age;
        self.turn(Motion::Downed, tick);
        self.set((age as f32 * rate).min(period));
    }
    fn opacity(&self, tick: u64) -> f32 {
        let fades = self.body.as_ref().is_some_and(|b| b.fades);
        match self.fallen.map(|at| tick.saturating_sub(at)) {
            None => 1.,
            Some(age) if fades => 1. - age as f32 / FADES as f32,
            Some(age) => (LIES.saturating_sub(age)) as f32 / FADES as f32,
        }
        .clamp(0., 1.)
    }
    fn mesh(&self, tick: u64) -> Option<Result<MeshData, asset_cache::character::CharacterError>> {
        let rig = &self.body.as_ref()?.rig;
        let pose = self.pose?;
        if let Some((act, (at, weight))) = self.act.as_ref().and_then(|a| Some((a, a.at(tick)?))) {
            return Some(match &act.clip {
                Some(clip) => {
                    let frame = at * f32::from(clip.frame_count.saturating_sub(1).max(1));
                    rig.action_mesh(pose.motion, pose.frame, &[(clip, frame)], weight)
                }
                None => rig.period(Motion::Strike).and_then(|period| {
                    rig.blended_mesh(
                        (pose.motion, pose.frame),
                        (Motion::Strike, at * period),
                        weight,
                    )
                }),
            });
        }
        Some(match pose.from {
            Some((motion, frame, share)) => {
                rig.blended_mesh((motion, frame), (pose.motion, pose.frame), share)
            }
            None => rig.mesh(pose.motion, pose.frame),
        })
    }
    fn drawn(&self, tick: u64) -> Option<Drawn> {
        let opacity = self.opacity(tick);
        if opacity <= 0. {
            return None;
        }
        Some(Drawn {
            rig: self.body.as_ref()?.rig.clone(),
            mesh: self.mesh(tick)?,
            model: self.place,
            opacity,
            generation: self.generation,
        })
    }
    /// The owned model of a called pet's body.
    pub fn model(&self) -> Option<u16> {
        self.body.as_ref()?;
        match self.life?.2 {
            Source::Model(model) => Some(model),
            Source::Charmed(_) => None,
        }
    }
    /// The pose owned effects attach to (a Ready move's), as
    /// `ActorId::Npc(entity(slot))`.
    pub fn action_pose(&self, slot: u32) -> Option<crate::effects::ActorPose> {
        let pose = self.pose?;
        let bones = self
            .body
            .as_ref()?
            .rig
            .bone_frames(pose.motion, pose.frame)
            .ok()?;
        Some(crate::effects::ActorPose {
            semantics: None,
            body_points: None,
            authored_stone_ordinary: false,
            reaction_state: None,
            reaction_control_holds: None,
            head_model: None,
            ranged: Default::default(),
            id: crate::effects::ActorId::Npc(entity(slot)),
            generation: self.generation,
            race: 0,
            world: self.place,
            bones,
            size: 1.,
        })
    }
}

fn load(model: u16) -> Option<Body> {
    match shelf()?.get(model) {
        Ok(Some(b)) => Some(Body {
            rig: Arc::new(b.rig),
            clips: b.clips.map(Arc::new),
            fades: b.hidden_defeat,
        }),
        Ok(None) => {
            log::warn!("no body for pet model {model}");
            None
        }
        Err(error) => {
            log::warn!("{error}");
            None
        }
    }
}

/// One slot's renderer beside its playback.
pub struct SceneBody {
    slot: u32,
    pub playback: Presenter,
    pub renderer: Option<renderer::mesh::MeshRenderer>,
    uploaded: u64,
}
impl SceneBody {
    pub fn new(slot: u32) -> Self {
        Self {
            slot,
            playback: Presenter::default(),
            renderer: None,
            uploaded: 0,
        }
    }
    /// Pose and place the pet; `Ok(true)`: draw [`Self::renderer`],
    /// `Ok(false)`: draw nothing, `Err(())`: it has no body here.
    pub fn update(
        &mut self,
        gpu: (&wgpu::Device, &wgpu::Queue, wgpu::TextureFormat),
        state: &crate::play::PlayState,
        charmed: Option<&Arc<Creature>>,
    ) -> Result<bool, ()> {
        let Some(drawn) = self.playback.update(state, self.slot, charmed)? else {
            return Ok(false);
        };
        let shown = drawn.mesh.map_err(|e| e.to_string()).and_then(|mesh| {
            let (device, queue, format) = gpu;
            if self.uploaded != drawn.generation || self.renderer.is_none() {
                let mut r = renderer::mesh::MeshRenderer::new(device, format);
                r.upload_dynamic(device, queue, &mesh);
                let surface = drawn.rig.surface().map_err(|e| e.to_string())?;
                r.attach_surface(device, queue, &mesh, &surface)?;
                self.renderer = Some(r);
                self.uploaded = drawn.generation;
            }
            let r = self.renderer.as_mut().ok_or("no pet renderer")?;
            r.update_dynamic(queue, &mesh)?;
            r.set_model(drawn.model);
            r.set_layer_opacity(drawn.opacity);
            Ok(())
        });
        if let Err(error) = &shown {
            log::error!("Pet body: {error}");
        }
        Ok(shown.is_ok())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use world_core::pets::{Admission, Field, Owner, Target};

    fn hare(field: &mut Field) {
        let a = Admission::called(Owner::Player, 6, 23, 31, 41).unwrap();
        assert!(field.player_mut().admit(a).unwrap());
        assert!(field.player_mut().place(31, 41, Vec3::X, 0.));
    }
    fn now(field: &Field, tick: u64, fell: bool) -> Now {
        Now {
            pet: field.player(),
            position: field.player().position(),
            tick,
            fell,
        }
    }

    #[test]
    fn a_pet_has_its_profiles_model_and_an_automaton_none() {
        let mut field = Field::default();
        assert!(!field.player().present());
        hare(&mut field);
        assert_eq!(source(field.player()), Some(Source::Model(268)));
        let mut field = Field::default();
        let a = Admission::called(Owner::Player, 5, 30, 31, 41).unwrap();
        field.player_mut().admit(a).unwrap();
        assert_eq!(source(field.player()), None);
    }

    /// Owned: a jug pet runs, strikes, uses a Ready move and falls (run with
    /// FFXI_DATA_DIR).
    #[test]
    fn owned_jug_pet_acts_and_falls() {
        let Some(root) = owned_tests::install() else {
            return;
        };
        let models = world_core::pet_looks::models();
        let body = asset_cache::pet_models::bake(root.as_ref(), 268, &models[&268]).unwrap();
        let body = Body {
            rig: Arc::new(body.rig),
            clips: body.clips.map(Arc::new),
            fades: body.hidden_defeat,
        };
        let give = |_| Some(body.clone());
        let mut field = Field::default();
        hare(&mut field);
        let mut p = Presenter::default();
        let step = |p: &mut Presenter, field: &Field, tick, fell| {
            p.follow(now(field, tick, fell), &give).unwrap();
            p.drawn(tick).map(|d| (d.mesh.unwrap(), d.opacity))
        };
        assert!(step(&mut p, &field, 100, false).is_some());
        assert_eq!(p.pose.unwrap().motion, Motion::Idle);
        for i in 1..30 {
            let at = Vec3::new(1. + i as f32 * 0.08, 0., 0.);
            field.player_mut().set_position(at, 0.);
            step(&mut p, &field, 100 + i, false).unwrap();
        }
        assert_eq!(p.pose.unwrap().motion, Motion::Move);
        for (tick, action) in [(200, 1), (400, MoveId::FootKick as u16)] {
            assert!(field
                .player_mut()
                .begin_action(action, Target::Enemy(9), 30, 31, 0, 0));
            step(&mut p, &field, tick, false).unwrap();
            let act = p.act.clone().unwrap();
            assert_eq!(act.clip.is_some(), action != 1);
            assert_eq!(act.started, tick);
            field.player_mut().cancel_action();
            // It plays on after the host's action is through.
            step(&mut p, &field, tick + 8, false).unwrap();
            assert!(act.at(tick + 8).unwrap().1 > 0.);
            for _ in 0..40 {
                field.player_mut().tick();
            }
        }
        field.player_mut().retire();
        assert!(step(&mut p, &field, 600, true).is_some());
        assert_eq!(p.pose.unwrap().motion, Motion::Downed);
        assert!(step(&mut p, &field, 600 + LIES - 10, false).unwrap().1 < 1.);
        assert!(step(&mut p, &field, 600 + LIES, false).is_none());
        // One sent away does not fall.
        hare(&mut field);
        assert!(step(&mut p, &field, 900, false).is_some());
        field.player_mut().retire();
        assert!(step(&mut p, &field, 901, false).is_none());
    }
}
