//! Original-PC controller records. Production callers stage a clone and bind
//! the result to an authority receipt in `fire_checkpoint` before publication.
use super::*;
use asset_cache::{
    original_blend::{self, Stack},
    original_playback::BlendSnapshot,
};
const MAGIC: &[u8; 8] = b"FPCC0001";
const MAX_BYTES: usize = 64 * 1024;
/// Digest exactly the semantic positions consumed by the 48-point Fire path.
/// Caller must independently bind this table to the selected actual rig.
pub(crate) fn semantic_digest(
    points: &[asset_cache::original_emote_particle::Point],
    bones: usize,
) -> Result<[u8; 32], String> {
    if points.len() != 128 {
        return Err("invalid semantic table extent".into());
    }
    let mut bytes = b"fire-controller-points-v1\0".to_vec();
    for (i, p) in points[..48].iter().enumerate() {
        let position = p.position(glam::Mat4::IDENTITY);
        if usize::from(p.index()) != i || usize::from(p.bone()) >= bones || !position.is_finite() {
            return Err("invalid semantic point".into());
        }
        bytes.push(p.index());
        bytes.extend(p.bone().to_le_bytes());
        for v in position.to_array() {
            bytes.extend(v.to_bits().to_le_bytes());
        }
    }
    Ok(asset_cache::external_decode::sha256(&bytes))
}
struct W(Vec<u8>);
impl W {
    fn b(&mut self, v: u8) {
        self.0.push(v)
    }
    fn u32(&mut self, v: u32) {
        self.0.extend(v.to_le_bytes())
    }
    fn f(&mut self, v: f32) {
        self.u32(v.to_bits())
    }
    fn optf(&mut self, v: Option<f32>) {
        match v {
            None => self.b(0),
            Some(x) => {
                self.b(1);
                self.f(x)
            }
        }
    }
}
struct R<'a> {
    b: &'a [u8],
    at: usize,
}
impl<'a> R<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        let end = self.at.checked_add(n).ok_or("controller overflow")?;
        let v = self.b.get(self.at..end).ok_or("truncated controller")?;
        self.at = end;
        Ok(v)
    }
    fn b(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }
    fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn f(&mut self) -> Result<f32, String> {
        let x = f32::from_bits(self.u32()?);
        if !x.is_finite() {
            return Err("nonfinite controller value".into());
        }
        Ok(x)
    }
    fn optf(&mut self) -> Result<Option<f32>, String> {
        match self.b()? {
            0 => Ok(None),
            1 => Ok(Some(self.f()?)),
            _ => Err("invalid controller option".into()),
        }
    }
}
fn state(v: Locomotion) -> u8 {
    match v {
        Locomotion::Idle => 0,
        Locomotion::Walk => 1,
        Locomotion::Run => 2,
        Locomotion::Rest => 3,
        Locomotion::Downed => 4,
        Locomotion::Back => 5,
        Locomotion::Left => 6,
        Locomotion::Right => 7,
    }
}
fn read_state(r: &mut R<'_>) -> Result<Locomotion, String> {
    match r.b()? {
        0 => Ok(Locomotion::Idle),
        1 => Ok(Locomotion::Walk),
        2 => Ok(Locomotion::Run),
        3 => Ok(Locomotion::Rest),
        4 => Ok(Locomotion::Downed),
        5 => Ok(Locomotion::Back),
        6 => Ok(Locomotion::Left),
        7 => Ok(Locomotion::Right),
        _ => Err("invalid locomotion".into()),
    }
}
fn act(w: &mut W, a: Option<ActClock>) -> Result<(), String> {
    match a {
        None => w.b(0),
        Some(a) => {
            w.b(1);
            w.b(match a.act {
                Act::Cast => 0,
                Act::Release => 1,
                _ => return Err("unsupported body routine".into()),
            });
            w.u32(u32::try_from(a.step).map_err(|_| "act step overflow")?);
            w.f(a.ticks);
        }
    }
    Ok(())
}
fn read_act(r: &mut R<'_>) -> Result<Option<ActClock>, String> {
    match r.b()? {
        0 => Ok(None),
        1 => {
            let act = match r.b()? {
                0 => Act::Cast,
                1 => Act::Release,
                _ => return Err("invalid act".into()),
            };
            let step = r.u32()? as usize;
            let ticks = r.f()?;
            if ticks < 0. || step > 255 {
                return Err("invalid act clock".into());
            }
            Ok(Some(ActClock { act, step, ticks }))
        }
        _ => Err("invalid act option".into()),
    }
}
fn pose(w: &mut W, p: &Option<LocalPose>) {
    match p {
        None => w.b(0),
        Some(p) => {
            w.b(1);
            let joints = p.checkpoint_joints();
            w.u32(joints.len() as u32);
            for (a, b, c) in joints {
                for x in a.into_iter().chain(b).chain(c) {
                    w.f(x);
                }
            }
        }
    }
}
fn read_pose(r: &mut R<'_>, bones: usize) -> Result<Option<LocalPose>, String> {
    match r.b()? {
        0 => Ok(None),
        1 => {
            let n = r.u32()? as usize;
            if n != bones || n > 256 {
                return Err("invalid pose count".into());
            }
            let mut joints = Vec::with_capacity(n);
            for _ in 0..n {
                let mut a = [0.; 3];
                let mut b = [0.; 4];
                let mut c = [0.; 3];
                for x in a.iter_mut().chain(&mut b).chain(&mut c) {
                    *x = r.f()?;
                }
                joints.push((a, b, c));
            }
            Ok(Some(
                LocalPose::from_checkpoint_joints(joints, bones).map_err(|e| e.to_string())?,
            ))
        }
        _ => Err("invalid pose option".into()),
    }
}
fn stance(w: &mut W, s: Stance) {
    match s {
        Stance::Sheathed => w.b(0),
        Stance::Drawing(t) => {
            w.b(1);
            w.f(t)
        }
        Stance::Engaged => w.b(2),
        Stance::Stowing(t) => {
            w.b(3);
            w.f(t)
        }
    }
}
fn read_stance(r: &mut R<'_>) -> Result<Stance, String> {
    let stance = match r.b()? {
        0 => Ok(Stance::Sheathed),
        1 => Ok(Stance::Drawing(r.f()?)),
        2 => Ok(Stance::Engaged),
        3 => Ok(Stance::Stowing(r.f()?)),
        _ => Err(String::from("invalid stance")),
    }?;
    if matches!(stance, Stance::Drawing(t) | Stance::Stowing(t) if t < 0. || t > 1e7) {
        return Err("invalid stance timer".into());
    }
    Ok(stance)
}
fn armament(w: &mut W, a: Armament) {
    w.b(a.class);
    w.b(a.variant);
    w.b(u8::from(a.shield));
    w.b(a.swing)
}
fn boolean(r: &mut R<'_>) -> Result<bool, String> {
    match r.b()? {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err("invalid bool".into()),
    }
}
fn read_armament(r: &mut R<'_>) -> Result<Armament, String> {
    Ok(Armament {
        class: r.b()?,
        variant: r.b()?,
        shield: boolean(r)?,
        swing: r.b()?,
    })
}
fn layer(w: &mut W, l: &Layer) -> Result<(), String> {
    if l.motion.is_some() {
        return Err("unsupported action clip layer".into());
    }
    w.b(state(l.state));
    w.f(l.frame);
    w.f(l.speed);
    match l.armed {
        None => w.b(0),
        Some(a) => {
            if a.shot.is_some() {
                return Err("unsupported ranged shot".into());
            }
            w.b(1);
            armament(w, a.armament);
            stance(w, a.stance);
            w.f(a.battle);
        }
    }
    act(w, l.act)
}
fn read_layer(r: &mut R<'_>) -> Result<Layer, String> {
    let state = read_state(r)?;
    let frame = r.f()?;
    let speed = r.f()?;
    if frame < 0. || frame > 1e7 || !(0. ..=16.).contains(&speed) {
        return Err("invalid layer timing".into());
    }
    let armed = match r.b()? {
        0 => None,
        1 => Some(ArmedLayer {
            armament: read_armament(r)?,
            stance: read_stance(r)?,
            battle: r.f()?,
            shot: None,
        }),
        _ => return Err("invalid armed layer".into()),
    };
    let act = read_act(r)?;
    Ok(Layer {
        state,
        frame,
        speed,
        armed,
        act,
        motion: None,
    })
}
fn static_armed(a: &Option<Armed>) -> [u8; 32] {
    let mut w = W(Vec::new());
    match a {
        None => w.b(0),
        Some(a) => {
            w.b(1);
            for item in a.items {
                w.u32(item.map_or(0, |i| i as u32));
            }
            for models in [&a.models, &a.sidearms] {
                w.u32(models.len() as u32);
                for &(slot, id) in models {
                    w.b(slot);
                    w.u32(u32::from(id));
                }
            }
        }
    }
    asset_cache::external_decode::sha256(&w.0)
}
fn cast_digest(p: &Playback) -> Result<[u8; 32], String> {
    let m = p
        .cast_motions
        .as_ref()
        .ok_or("missing Black cast motions")?;
    Ok(asset_cache::external_decode::sha256(&m.encode()?))
}
fn unsupported_overlay(p: &Playback) -> bool {
    p.transition.is_some()
        || p.motion.is_some()
        || p.reaction.is_some()
        || p.native_reaction.is_some()
        || p.gesture.is_some()
        || p.strike.is_some()
        || p.strike_input.is_some()
        || p.dialogue
        || p.snap_dialogue
        || p.has_event_bodies()
        || p.emote_cue.is_some()
        || !p.emote_sounds.is_empty()
        || p.emote_shown.is_some()
        || p.emote_particles.borrow().is_some()
        || p.level_fx.is_some()
        || p.weapon_visibility.is_some()
        || p.armed
            .as_ref()
            .is_some_and(|a| a.shot.is_some() || !a.sounds.is_empty())
}
fn supported_fire_body(p: &Playback) -> bool {
    matches!(
        (p.cast, p.act.map(|clock| clock.act)),
        (CastPhase::Casting, Some(Act::Cast))
            | (CastPhase::Interrupted, None)
            | (
                CastPhase::Released | CastPhase::Idle,
                Some(Act::Release) | None
            )
    )
}
impl Playback {
    /// Stage a new presentation lifetime while retaining the selected actual
    /// body, wardrobe, armory and cast resources. Only a host epoch replacement
    /// may use this reset; same-epoch save/restore still rejects event overlays.
    /// The caller reconstructs current authority inputs at dt=0 and prepares
    /// replacement GPU resources before publishing this detached value.
    pub(crate) fn stage_epoch_reset(&self) -> Result<Self, String> {
        let generation = crate::effects::allocate_actor_generation(&[self.action_generation])?;
        let mut next = self.clone();
        next.action_generation = generation;
        next.state = Locomotion::Idle;
        next.frame = 0.;
        next.pose = None;
        next.transition = None;
        next.body = None;
        // The first dt=0 service selects current authority locomotion/body
        // through the existing snap path without advancing the layer clock.
        next.snap_body = true;
        next.gesture = None;
        next.dialogue = false;
        next.snap_dialogue = false;
        next.meter = None;
        next.action_holds = 0;
        next.layers = None;
        next.strike = None;
        next.strike_input = None;
        next.shown = asset_cache::original_blend::Shown::after_locomotion();
        next.weapon_visibility = None;
        next.newest_pose = None;
        next.act = None;
        next.cast = CastPhase::Idle;
        next.cast_host_age = None;
        next.cast_family = None;
        next.cast_states = None;
        next.reaction = None;
        next.native_reaction = None;
        next.action_tick = 0;
        next.action_scene = None;
        next.emote_cue = None;
        next.emote_sounds.clear();
        next.emote_shown = None;
        next.emote_particles = Default::default();
        next.level_fx = None;
        next.event_controllers = Default::default();
        next.event_service = None;
        next.event = None;
        next.dress_failed = None;
        if let Some(armed) = &mut next.armed {
            armed.engaged = false;
            armed.stance = Stance::Sheathed;
            armed.battle = 0.;
            armed.swing = 0;
            armed.next_swing = 0;
            armed.shot = None;
            armed.sounds.clear();
        }
        Ok(next)
    }
    /// Sample a freshly reset controller at its actual authority inputs. The
    /// existing snap and cold-cast paths both run at dt=0; no past blend or
    /// unfinished event layer is invented. This is not a warm update API.
    pub(crate) fn sample_epoch_action(
        &mut self,
        moving: bool,
        emote: Option<world_core::emote::Active>,
        strike: Option<u16>,
    ) -> Result<(), String> {
        if self.layers.is_some()
            || self.pose.is_some()
            || self.act.is_some()
            || self.transition.is_some()
            || self.has_event_bodies()
            || self.action_holds != 0
        {
            return Err("epoch pose sampling requires a freshly reset controller".into());
        }
        self.snap_body = true;
        self.update_action(moving, false, 0., emote, strike)
            .map_err(|error| error.to_string())?;
        if self.character.is_original()
            && !self.dialogue
            && !matches!(self.state, Locomotion::Rest | Locomotion::Downed)
            && matches!(self.cast, CastPhase::Casting | CastPhase::Released)
            && self.cast_host_age.is_some()
        {
            // The snap above established ordinary locomotion. Its early return
            // intentionally precedes cold cast reconstruction in update_original.
            // Discard only that just-created stack, then run the existing
            // age-bound cold path without any clock advancement.
            self.layers = None;
            self.update_action(moving, false, 0., emote, strike)
                .map_err(|error| error.to_string())?;
        }
        Ok(())
    }
    pub(crate) fn validate_fire_host_phase(
        &self,
        phase: CastPhase,
        age: Option<f32>,
    ) -> Result<(), String> {
        if self.cast != phase || self.cast_host_age.map(f32::to_bits) != age.map(f32::to_bits) {
            return Err("Fire controller phase differs from current authority".into());
        }
        Ok(())
    }
    /// The production encoder obtains semantics from this selected body and
    /// requires that the controller was serviced at the frozen host clock.
    pub(crate) fn capture_fire_controller_at(
        &self,
        tick: u64,
        scene: u64,
    ) -> Result<Vec<u8>, String> {
        if self.action_generation == 0
            || self.action_tick != tick
            || self.action_scene != Some(scene)
            || self.character.bone_count() > 256
        {
            return Err("Fire player controller is not at the frozen host clock".into());
        }
        let (_, points) = self
            .action_semantics()
            .ok_or("Fire player semantics unavailable")?;
        self.fire_controller_checkpoint(&points)
    }
    /// Never mutates the destination. Renderer allocation identity is retained
    /// from the real cold actor; saved effect handles are a separate namespace.
    pub(crate) fn stage_fire_controller_at(
        &self,
        bytes: &[u8],
        tick: u64,
        scene: u64,
    ) -> Result<Self, String> {
        if self.action_generation == 0 || self.character.bone_count() > 256 {
            return Err("invalid Fire destination player".into());
        }
        let (_, points) = self
            .action_semantics()
            .ok_or("Fire player semantics unavailable")?;
        let mut next = self.clone();
        next.restore_fire_controller_checkpoint(bytes, &points)?;
        next.action_tick = tick;
        next.action_scene = Some(scene);
        next.action_effect_pose()
            .map_err(|error| error.to_string())?;
        Ok(next)
    }
    pub(super) fn fire_controller_checkpoint(
        &self,
        points: &[asset_cache::original_emote_particle::Point],
    ) -> Result<Vec<u8>, String> {
        if !self.character.is_original()
            || self.cast_family != Some(asset_cache::original_cast::Family::Black)
            || !supported_fire_body(self)
        {
            return Err("requires original Black cast, release or completed body tail".into());
        }
        if unsupported_overlay(self) {
            return Err("unsupported player presentation overlay".into());
        }
        let layers = self.layers.as_ref().ok_or("missing player layer stack")?;
        let all = layers.snapshot();
        if all.is_empty() || all.len() > 16 {
            return Err("invalid player layer extent".into());
        }
        let mut w = W(Vec::new());
        w.0.extend(MAGIC);
        w.0.extend(self.character.identity()?.to_le_bytes());
        w.0.extend(self.character.semantic_rig_identity());
        w.0.extend(semantic_digest(points, self.character.bone_count())?);
        w.0.extend(cast_digest(self)?);
        w.0.extend(static_armed(&self.armed));
        w.b(self.appearance as u8);
        w.b(match self.head {
            HumeHead::Default => 0,
            HumeHead::Alternate => 1,
        });
        w.b(self.look.face());
        w.b(self.look.hair() as u8);
        w.b(self.look.size() as u8);
        w.b(state(self.state));
        w.f(self.frame);
        pose(&mut w, &self.pose);
        pose(&mut w, &self.newest_pose);
        w.b(match self.body {
            None => 0,
            Some(Body::Ready) => 1,
            Some(Body::Rest) => 2,
            Some(Body::Downed) => 3,
        });
        w.b(u8::from(self.snap_body));
        w.u32(self.action_holds);
        match self.meter {
            None => w.b(0),
            Some(m) => {
                w.b(1);
                w.f(m.rate);
                match m.last {
                    None => w.b(0),
                    Some(p) => {
                        w.b(1);
                        for x in p.to_array() {
                            w.f(x)
                        }
                    }
                }
            }
        }
        w.b(match self.cast {
            CastPhase::Idle => 0,
            CastPhase::Casting => 1,
            CastPhase::Released => 2,
            CastPhase::Interrupted => 3,
        });
        w.optf(self.cast_host_age);
        act(&mut w, self.act)?;
        w.b(u8::from(self.cast_states.is_some()));
        let (shown, pending) = self.shown.snapshot();
        for b in shown {
            w.b(u8::from(b));
        }
        for p in pending {
            w.optf(p);
        }
        match &self.armed {
            None => w.b(0),
            Some(a) => {
                w.b(1);
                armament(&mut w, a.armament);
                stance(&mut w, a.stance);
                w.f(a.battle);
                w.b(a.swing);
                w.b(a.next_swing);
                w.b(u8::from(a.engaged));
            }
        }
        w.b(all.len() as u8);
        for (l, b) in all {
            layer(&mut w, l)?;
            w.b(b.state);
            for x in [b.weight, b.slope, b.change_left, b.life_left] {
                w.f(x);
            }
        }
        if w.0.len() > MAX_BYTES - 32 {
            return Err("player controller exceeds bound".into());
        }
        let digest = asset_cache::external_decode::sha256(&w.0);
        w.0.extend(digest);
        let mut checked = self.clone();
        checked.restore_fire_controller_checkpoint(&w.0, points)?;
        Ok(w.0)
    }
    pub(super) fn restore_fire_controller_checkpoint(
        &mut self,
        bytes: &[u8],
        points: &[asset_cache::original_emote_particle::Point],
    ) -> Result<(), String> {
        if unsupported_overlay(self) {
            return Err("unsupported destination presentation overlay".into());
        }
        if bytes.len() < 150 || bytes.len() > MAX_BYTES {
            return Err("invalid player controller extent".into());
        }
        let end = bytes.len() - 32;
        if asset_cache::external_decode::sha256(&bytes[..end]) != bytes[end..] {
            return Err("player controller checksum mismatch".into());
        }
        let mut r = R {
            b: &bytes[..end],
            at: 0,
        };
        if r.take(8)? != MAGIC {
            return Err("unsupported player controller".into());
        }
        let id = u64::from_le_bytes(r.take(8)?.try_into().unwrap());
        let rig: [u8; 32] = r.take(32)?.try_into().unwrap();
        let semantics: [u8; 32] = r.take(32)?.try_into().unwrap();
        let cast: [u8; 32] = r.take(32)?.try_into().unwrap();
        let armed: [u8; 32] = r.take(32)?.try_into().unwrap();
        if id != self.character.identity()?
            || rig != self.character.semantic_rig_identity()
            || semantics != semantic_digest(points, self.character.bone_count())?
            || cast != cast_digest(self)?
            || armed != static_armed(&self.armed)
        {
            return Err("player controller resource identity mismatch".into());
        }
        if r.b()? != self.appearance as u8
            || r.b()?
                != match self.head {
                    HumeHead::Default => 0,
                    HumeHead::Alternate => 1,
                }
            || r.b()? != self.look.face()
            || r.b()? != self.look.hair() as u8
            || r.b()? != self.look.size() as u8
        {
            return Err("player controller appearance mismatch".into());
        }
        let mut next = self.clone();
        next.state = read_state(&mut r)?;
        next.frame = r.f()?;
        next.pose = read_pose(&mut r, next.character.bone_count())?;
        next.newest_pose = read_pose(&mut r, next.character.bone_count())?;
        next.body = match r.b()? {
            0 => None,
            1 => Some(Body::Ready),
            2 => Some(Body::Rest),
            3 => Some(Body::Downed),
            _ => return Err("invalid body state".into()),
        };
        next.snap_body = boolean(&mut r)?;
        next.action_holds = r.u32()?;
        next.meter = match r.b()? {
            0 => None,
            1 => {
                let rate = r.f()?;
                if !(0. ..=MAX_RATE).contains(&rate) {
                    return Err("invalid locomotion rate".into());
                }
                let last = match r.b()? {
                    0 => None,
                    1 => Some(glam::Vec3::new(r.f()?, r.f()?, r.f()?)),
                    _ => return Err("invalid rate position".into()),
                };
                Some(RateMeter {
                    rate,
                    last,
                    held: 0.,
                })
            }
            _ => return Err("invalid rate option".into()),
        };
        next.cast = match r.b()? {
            0 => CastPhase::Idle,
            1 => CastPhase::Casting,
            2 => CastPhase::Released,
            3 => CastPhase::Interrupted,
            _ => return Err("invalid cast phase".into()),
        };
        next.cast_host_age = r.optf()?;
        if next.frame < 0.
            || next.frame > 1e7
            || next
                .cast_host_age
                .is_some_and(|v| !(0. ..=1e7).contains(&v))
        {
            return Err("invalid player controller clock".into());
        }
        next.act = read_act(&mut r)?;
        let cast_states = boolean(&mut r)?;
        let mut shown = [false; 3];
        for s in &mut shown {
            *s = boolean(&mut r)?;
        }
        let mut pending = [None; 3];
        for p in &mut pending {
            *p = r.optf()?;
        }
        next.shown = original_blend::Shown::from_snapshot(shown, pending).map_err(str::to_owned)?;
        match (r.b()?, next.armed.as_mut()) {
            (0, None) => {}
            (1, Some(a)) => {
                a.armament = read_armament(&mut r)?;
                a.stance = read_stance(&mut r)?;
                a.battle = r.f()?;
                a.swing = r.b()?;
                a.next_swing = r.b()?;
                a.engaged = boolean(&mut r)?;
                a.shot = None;
                a.sounds.clear();
            }
            _ => return Err("weapon selection mismatch".into()),
        }
        let n = usize::from(r.b()?);
        if n == 0 || n > 16 {
            return Err("invalid player layer count".into());
        }
        let mut list = Vec::with_capacity(n);
        for _ in 0..n {
            let l = read_layer(&mut r)?;
            let b = BlendSnapshot {
                state: r.b()?,
                weight: r.f()?,
                slope: r.f()?,
                change_left: r.f()?,
                life_left: r.f()?,
            };
            list.push((l, b));
        }
        if r.at != r.b.len() {
            return Err("trailing player controller bytes".into());
        }
        next.layers = Some(Stack::from_snapshot(list).map_err(str::to_owned)?);
        next.cast_family = Some(asset_cache::original_cast::Family::Black);
        next.apply_cast_family();
        if next.cast_states.is_some() != cast_states {
            return Err("Black cast resource mismatch".into());
        }
        if !supported_fire_body(&next)
            || next.gesture.is_some()
            || next.reaction.is_some()
            || next.native_reaction.is_some()
            || next.has_event_bodies()
            || next.weapon_visibility.is_some()
        {
            return Err("unsupported restored overlay".into());
        }
        let stack = next.layers.as_ref().unwrap();
        if stack.newest().state != next.state
            || stack.newest().frame.to_bits() != next.frame.to_bits()
            || stack.newest().act != next.act
        {
            return Err("player live layer does not match controller clocks".into());
        }
        let poses = stack
            .active()
            .into_iter()
            .map(|(l, w)| next.sample_layer(l).map(|p| (p, w)))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        let recomposed = original_blend::compose(poses).map_err(|e| e.to_string())?;
        if next.pose.as_ref() != Some(&recomposed) {
            return Err("player pose does not match saved layers".into());
        }
        let newest = if stack.settled() {
            None
        } else {
            Some(
                next.sample_layer(stack.newest())
                    .map_err(|e| e.to_string())?,
            )
        };
        if next.newest_pose != newest {
            return Err("player newest pose mismatch".into());
        }
        *self = next;
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::{path::Path, sync::Arc};
    #[test]
    fn owned_black_release_controller_roundtrip_keeps_active_blends() {
        let Some(path) = std::env::var_os("FFXI_ARMORY_TEST_REGISTRY") else {
            return;
        };
        let Some(motions) = std::env::var_os("FFXI_CAST_MOTIONS") else {
            return;
        };
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let registry = Arc::new(asset_cache::avatar::Registry::read(Path::new(&path)).unwrap());
        let body = registry
            .presentation(world_core::appearance::BodyKey::HumeMale)
            .unwrap_or_else(|| registry.character(Appearance::Default).unwrap());
        let table = asset_cache::pc_semantics::Sidecar::bake(
            &body,
            &std::fs::read(Path::new(&root).join("ROM/27/82.DAT")).unwrap(),
        )
        .unwrap();
        let points = table.points_for(&body).unwrap();
        let motions = Arc::new(asset_cache::original_cast::read(Path::new(&motions)).unwrap());
        let make = || {
            let mut p =
                Playback::owned_fixture(body.clone(), registry.clone(), Appearance::Default);
            p.install_cast_motions(Some(&motions));
            p.set_cast_family(Some(asset_cache::original_cast::Family::Black));
            p
        };
        let mut warm = make();
        warm.set_cast(CastPhase::Casting);
        for tick in 0..30 {
            warm.set_cast_host_age(Some(tick as f32));
            warm.update_action(false, true, 1. / 60., None, None)
                .unwrap();
        }
        // Pre-impact stores the real active cast layers, then both controllers
        // cross the same release boundary without replaying an earlier pose.
        let cast_bytes = warm.fire_controller_checkpoint(points).unwrap();
        // An absent/corrupt capsule must reconstruct the current ordinary pose,
        // not leave this prior epoch's paid cast and blend on the selected rig.
        let mut old_epoch = warm.clone();
        old_epoch.dialogue = true;
        old_epoch.action_holds = 3;
        old_epoch.reaction = Some(ReactionClock {
            reaction: Reaction::Damage,
            front: true,
            ticks: 4.,
        });
        let mut fallback = old_epoch.stage_epoch_reset().unwrap();
        assert_ne!(fallback.action_generation, old_epoch.action_generation);
        assert!(Arc::ptr_eq(&fallback.character, &old_epoch.character));
        assert!(Arc::ptr_eq(&fallback.registry, &old_epoch.registry));
        assert!(Arc::ptr_eq(
            fallback.cast_motions.as_ref().unwrap(),
            old_epoch.cast_motions.as_ref().unwrap()
        ));
        assert_eq!(
            static_armed(&fallback.armed),
            static_armed(&old_epoch.armed)
        );
        assert_eq!(fallback.look, old_epoch.look);
        assert!(!unsupported_overlay(&fallback));
        assert!(fallback.layers.is_none());
        assert!(fallback.act.is_none());
        assert_eq!(fallback.action_holds, 0);
        assert!(
            old_epoch.layers.is_some(),
            "staging leaves live state untouched"
        );
        assert!(old_epoch.fire_controller_checkpoint(points).is_err());
        assert!(fallback
            .restore_fire_controller_checkpoint(b"corrupt", points)
            .is_err());
        fallback
            .update_action(false, false, 0., None, None)
            .unwrap();
        let mut ordinary = make();
        ordinary.set_cast_family(None);
        ordinary
            .update_action(false, false, 0., None, None)
            .unwrap();
        assert_eq!(
            fallback.current_pose().unwrap(),
            ordinary.current_pose().unwrap()
        );
        assert_eq!(fallback.mesh().unwrap(), ordinary.mesh().unwrap());
        let mut moving_epoch = old_epoch.stage_epoch_reset().unwrap();
        moving_epoch.set_health(world_core::health::Health::default());
        moving_epoch.observe_position(glam::Vec3::ZERO, true, 0.);
        moving_epoch
            .update_action(true, false, 0., None, None)
            .unwrap();
        assert!(matches!(
            moving_epoch.locomotion(),
            Locomotion::Walk | Locomotion::Run
        ));
        assert_eq!(
            moving_epoch.frame, 0.,
            "epoch snap must not advance local time"
        );
        let mut reconstructed_cast = old_epoch.stage_epoch_reset().unwrap();
        reconstructed_cast.set_health(world_core::health::Health::default());
        reconstructed_cast.set_cast_family(Some(asset_cache::original_cast::Family::Black));
        reconstructed_cast.set_cast(CastPhase::Casting);
        reconstructed_cast.set_cast_host_age(Some(29.));
        reconstructed_cast
            .sample_epoch_action(false, None, None)
            .unwrap();
        assert_eq!(
            reconstructed_cast.act.map(|clock| (clock.act, clock.ticks)),
            Some((Act::Cast, 29.))
        );
        let frozen = reconstructed_cast
            .fire_controller_checkpoint(points)
            .unwrap();
        assert!(reconstructed_cast
            .sample_epoch_action(false, None, None)
            .is_err());
        assert_eq!(
            reconstructed_cast
                .fire_controller_checkpoint(points)
                .unwrap(),
            frozen
        );
        let mut restored_epoch = old_epoch.stage_epoch_reset().unwrap();
        restored_epoch
            .restore_fire_controller_checkpoint(&cast_bytes, points)
            .unwrap();
        assert_eq!(
            restored_epoch.fire_controller_checkpoint(points).unwrap(),
            cast_bytes
        );
        let mut restored_cast = make();
        restored_cast
            .restore_fire_controller_checkpoint(&cast_bytes, points)
            .unwrap();
        for _ in 0..8 {
            warm.update_action(false, false, 0.1, None, None).unwrap();
            restored_cast
                .update_action(false, false, 0.1, None, None)
                .unwrap();
            assert_eq!(warm.fire_controller_checkpoint(points).unwrap(), cast_bytes);
            assert_eq!(
                restored_cast.fire_controller_checkpoint(points).unwrap(),
                cast_bytes
            );
        }
        let mut uninitialized_cast = make();
        assert!(uninitialized_cast.layers.is_none());
        uninitialized_cast.set_cast(CastPhase::Casting);
        uninitialized_cast.set_cast_host_age(Some(29.));
        uninitialized_cast
            .update_action(false, false, 0., None, None)
            .unwrap();
        assert_eq!(
            uninitialized_cast.act.map(|clock| (clock.act, clock.ticks)),
            Some((Act::Cast, 29.))
        );
        assert!(uninitialized_cast.layers.is_some());
        for tick in 30..35 {
            warm.set_cast_host_age(Some(tick as f32));
            restored_cast.set_cast_host_age(Some(tick as f32));
            warm.update_action(false, true, 1. / 60., None, None)
                .unwrap();
            restored_cast
                .update_action(false, true, 1. / 60., None, None)
                .unwrap();
            assert_eq!(
                warm.action_effect_pose().unwrap(),
                restored_cast.action_effect_pose().unwrap()
            );
        }
        let mut interrupted = warm.clone();
        interrupted.set_cast(CastPhase::Interrupted);
        interrupted.set_cast_host_age(None);
        interrupted
            .update_action(false, true, 1. / 60., None, None)
            .unwrap();
        assert!(interrupted.act.is_none());
        assert!(interrupted.layers.as_ref().unwrap().len() > 1);
        let interrupted_bytes = interrupted.fire_controller_checkpoint(points).unwrap();
        let mut restored_interrupted = make();
        restored_interrupted
            .restore_fire_controller_checkpoint(&interrupted_bytes, points)
            .unwrap();
        for _ in 0..8 {
            interrupted
                .update_action(false, false, 0.1, None, None)
                .unwrap();
            restored_interrupted
                .update_action(false, false, 0.1, None, None)
                .unwrap();
            assert_eq!(
                interrupted.fire_controller_checkpoint(points).unwrap(),
                interrupted_bytes
            );
            assert_eq!(
                restored_interrupted
                    .fire_controller_checkpoint(points)
                    .unwrap(),
                interrupted_bytes
            );
        }
        for _ in 0..20 {
            interrupted
                .update_action(false, true, 1. / 60., None, None)
                .unwrap();
            restored_interrupted
                .update_action(false, true, 1. / 60., None, None)
                .unwrap();
            assert_eq!(
                interrupted.action_effect_pose().unwrap(),
                restored_interrupted.action_effect_pose().unwrap()
            );
        }
        warm.set_cast(CastPhase::Released);
        warm.set_cast_host_age(Some(0.));
        warm.update_action(false, true, 1. / 60., None, None)
            .unwrap();
        assert!(warm.act.is_some_and(|a| a.act == Act::Release));
        assert!(
            warm.layers.as_ref().is_some_and(|l| l.len() > 1),
            "fixture must capture active cast-to-release blend"
        );
        let bytes = warm.fire_controller_checkpoint(points).unwrap();
        if let Some(path) = std::env::var_os("FFXI_EVENTS") {
            let events = asset_cache::events::read(Path::new(&path)).unwrap();
            let program = asset_cache::original_emote::event_motion::Program::resolve(
                32712,
                events.motions.get(&32712).expect("owned Hume event bank"),
                *b"tlk0",
                &body,
            )
            .unwrap()
            .expect("actual Hume talk routine");
            let mut overlaid = make();
            overlaid
                .restore_fire_controller_checkpoint(&bytes, points)
                .unwrap();
            overlaid.install_event_body(&program, 0).unwrap();
            assert!(
                overlaid.event.is_none(),
                "new controller is distinct from old flattened overlay"
            );
            assert!(overlaid.has_event_bodies());
            assert!(
                overlaid.fire_controller_checkpoint(points).is_err(),
                "do not drop retained event controllers on capture"
            );
            assert!(
                overlaid
                    .restore_fire_controller_checkpoint(&bytes, points)
                    .is_err(),
                "restore must not overwrite retained event controllers"
            );
            // Only the explicit new-epoch adapter clears these actual event
            // bodies. It then admits a saved Fire body on the same static rig.
            let mut replacement = overlaid.stage_epoch_reset().unwrap();
            assert!(!replacement.has_event_bodies());
            assert!(overlaid.has_event_bodies());
            replacement
                .restore_fire_controller_checkpoint(&bytes, points)
                .unwrap();
            assert_eq!(
                replacement.current_pose().unwrap(),
                warm.current_pose().unwrap()
            );
        }
        let mut cold = make();
        cold.restore_fire_controller_checkpoint(&bytes, points)
            .unwrap();
        assert_eq!(warm.current_pose().unwrap(), cold.current_pose().unwrap());
        assert_eq!(
            warm.action_effect_pose().unwrap().1,
            cold.action_effect_pose().unwrap().1
        );
        for _ in 0..8 {
            warm.update_action(false, false, 0.1, None, None).unwrap();
            cold.update_action(false, false, 0.1, None, None).unwrap();
            assert_eq!(warm.fire_controller_checkpoint(points).unwrap(), bytes);
            assert_eq!(cold.fire_controller_checkpoint(points).unwrap(), bytes);
        }
        for tick in 1..=40 {
            warm.set_cast(CastPhase::Released);
            cold.set_cast(CastPhase::Released);
            warm.set_cast_host_age(Some(tick as f32));
            cold.set_cast_host_age(Some(tick as f32));
            warm.update_action(tick > 15, true, 1. / 60., None, None)
                .unwrap();
            cold.update_action(tick > 15, true, 1. / 60., None, None)
                .unwrap();
            assert_eq!(warm.current_pose().unwrap(), cold.current_pose().unwrap());
            assert_eq!(
                warm.action_effect_pose().unwrap().1,
                cold.action_effect_pose().unwrap().1
            );
        }
        // A completed release body can still own a later Fire effect tail.
        // Change locomotion at the end to retain a real unfinished blend.
        let tail_tick =
            u32::from(warm.cast_override().unwrap().routine(Act::Release).length()).max(40) + 1;
        for tick in 41..=tail_tick {
            warm.set_cast_host_age(Some(tick as f32));
            warm.update_action(tick != tail_tick, true, 1. / 60., None, None)
                .unwrap();
        }
        assert!(
            warm.act.is_none(),
            "fixture reaches the completed release body"
        );
        assert!(
            warm.layers.as_ref().unwrap().len() > 1,
            "tail fixture retains real locomotion blend"
        );
        let tail_bytes = warm.fire_controller_checkpoint(points).unwrap();
        let mut restored_tail = make();
        restored_tail
            .restore_fire_controller_checkpoint(&tail_bytes, points)
            .unwrap();
        assert_eq!(
            warm.action_effect_pose().unwrap(),
            restored_tail.action_effect_pose().unwrap()
        );
        for _ in 0..8 {
            warm.update_action(false, false, 0.1, None, None).unwrap();
            restored_tail
                .update_action(false, false, 0.1, None, None)
                .unwrap();
            assert_eq!(warm.fire_controller_checkpoint(points).unwrap(), tail_bytes);
            assert_eq!(
                restored_tail.fire_controller_checkpoint(points).unwrap(),
                tail_bytes
            );
            assert_eq!(
                warm.action_effect_pose().unwrap(),
                restored_tail.action_effect_pose().unwrap()
            );
        }
        let mut uninitialized_tail = make();
        assert!(uninitialized_tail.layers.is_none());
        uninitialized_tail.set_cast(CastPhase::Released);
        uninitialized_tail.set_cast_host_age(Some(tail_tick as f32));
        uninitialized_tail
            .update_action(false, false, 0., None, None)
            .unwrap();
        assert!(uninitialized_tail.layers.is_some());
        assert!(uninitialized_tail.act.is_none());
        assert!(uninitialized_tail.action_effect_pose().is_ok());
        for tick in tail_tick + 1..=tail_tick + 10 {
            warm.set_cast_host_age(Some(tick as f32));
            restored_tail.set_cast_host_age(Some(tick as f32));
            warm.update_action(true, true, 1. / 60., None, None)
                .unwrap();
            restored_tail
                .update_action(true, true, 1. / 60., None, None)
                .unwrap();
            assert_eq!(
                warm.action_effect_pose().unwrap(),
                restored_tail.action_effect_pose().unwrap()
            );
        }
        let before = cold.current_pose().unwrap();
        let mut broken = bytes.clone();
        broken[150..154].copy_from_slice(&f32::NAN.to_bits().to_le_bytes());
        let end = broken.len() - 32;
        let digest = asset_cache::external_decode::sha256(&broken[..end]);
        broken[end..].copy_from_slice(&digest);
        assert!(cold
            .restore_fire_controller_checkpoint(&broken, points)
            .is_err());
        assert_eq!(cold.current_pose().unwrap(), before);
        let altered_points = asset_cache::original_emote_particle::Point::root_table();
        assert_ne!(
            semantic_digest(points, body.bone_count()).unwrap(),
            semantic_digest(&altered_points, body.bone_count()).unwrap()
        );
        assert!(cold
            .restore_fire_controller_checkpoint(&bytes, &altered_points)
            .is_err());
        assert_eq!(cold.current_pose().unwrap(), before);
        let female = registry
            .presentation(world_core::appearance::BodyKey::HumeFemale)
            .unwrap_or_else(|| registry.character(Appearance::HumeFemale).unwrap());
        let mut wrong = Playback::owned_fixture(female, registry.clone(), Appearance::HumeFemale);
        wrong.install_cast_motions(Some(&motions));
        assert!(wrong
            .restore_fire_controller_checkpoint(&bytes, points)
            .is_err());
    }
}
