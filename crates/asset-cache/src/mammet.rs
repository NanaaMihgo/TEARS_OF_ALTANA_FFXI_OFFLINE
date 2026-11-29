//! Owned Mammet body/companion presentation. Encounter-to-companion and form
//! requests are explicit engine-authored inputs, not inferred retail policy.

use crate::character::{AnimatedCharacter, CharacterError};
use glam::Mat4;
use std::path::Path;

/// Full set of cached body/companion clips. Four-slot legacy creature caches
/// remain unchanged; this is an additive, independently validated asset.
pub(crate) const TAGS: [[u8; 4]; 29] = [
    *b"idl0", *b"btl0", *b"wlk0", *b"run0", *b"at00", *b"at10", *b"ded5", *b"cor5", *b"sp05",
    *b"sp15", *b"sp25", *b"sp35", *b"sp45", *b"1dl0", *b"1tl0", *b"1lk0", *b"1un0", *b"at20",
    *b"at30", *b"2dl0", *b"2tl0", *b"2lk0", *b"2un0", *b"at40", *b"at50", *b"3dl0", *b"3tl0",
    *b"3lk0", *b"3un0",
];
// Staff strike clips are added separately below; this constant also makes
// missing/duplicate clips fail the bake rather than silently choosing a rig.
pub(crate) const EXTRA: [[u8; 4]; 2] = [*b"at60", *b"at70"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    Unarmed,
    Sword,
    Polearm,
    Staff,
}
impl Form {
    pub fn from_state(value: u8) -> Option<Self> {
        Some(match value & 7 {
            0 | 4 => Self::Unarmed,
            1 | 5 => Self::Sword,
            2 | 6 => Self::Polearm,
            3 | 7 => Self::Staff,
            _ => return None,
        })
    }
    fn index(self) -> usize {
        match self {
            Self::Unarmed => 0,
            Self::Sword => 1,
            Self::Polearm => 2,
            Self::Staff => 3,
        }
    }
    fn weapon(self) -> Option<usize> {
        self.index().checked_sub(1)
    }
    fn end(self) -> u32 {
        [247, 242, 266, 266][self.index()]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HideOwner {
    Transition,
    WeaponChild,
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct Hide {
    owner: HideOwner,
    weapon: usize,
    expires: u32,
}

/// One actor's presentation-only state. The host chooses form requests; no
/// damage, HP thresholds or gameplay changes are inferred from these visuals.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct State {
    now: u32,
    selectors: Form,
    requested: Form,
    transition: Option<(Form, Form, u32)>,
    visible: [bool; 3],
    hides: Vec<Hide>,
    child_launched: bool,
    source_holds: u8,
    local_control_holds: u8,
}

/// Engine-authored presentation schedule, anchored to the saved battlefield
/// countdown. This supplies missing server form choices without changing combat:
/// unarmed at entry, then a cyclic sword/polearm/staff/unarmed request every
/// 2400 host ticks after the first 900, staggered by actor id. It is not a
/// claim about the original encounter's form policy.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AuthoredPolicy {
    state: State,
    elapsed: Option<u32>,
    actor: u32,
}
impl AuthoredPolicy {
    pub fn state(&self) -> &State {
        &self.state
    }
    /// Host-clock input that produced this actor's retained presentation.
    /// This is presentation only; callers must validate the actor lifecycle.
    pub fn retained_elapsed(&self) -> Option<u32> {
        self.elapsed
    }
    pub fn sync(&mut self, actor: u32, elapsed: Option<u32>) -> bool {
        let Some(target) = elapsed else {
            let changed = self.elapsed.is_some() || self.state != State::default();
            *self = Self::default();
            return changed;
        };
        let old = self.clone();
        if self.actor != actor || self.elapsed.is_none_or(|last| target < last) {
            *self = Self {
                actor,
                elapsed: Some(0),
                state: State::default(),
            };
        }
        let mut at = self.elapsed.unwrap_or(0);
        let first = 900 + (actor % 3) * 180;
        let mut boundary = if at < first {
            first
        } else {
            first.saturating_add(((at - first) / 2400 + 1).saturating_mul(2400))
        };
        while boundary <= target {
            self.state.advance(boundary - at);
            let index = ((boundary - first) / 2400) % 4;
            match index {
                0 => {
                    let _ = self.state.request_state(1);
                }
                1 => {
                    let _ = self.state.request_state(2);
                }
                2 => {
                    let _ = self.state.request_state(3);
                }
                _ => self.state.return_unarmed(),
            }
            at = boundary;
            boundary = boundary.saturating_add(2400);
            if boundary == u32::MAX {
                break;
            }
        }
        self.state.advance(target - at);
        self.elapsed = Some(target);
        old != *self
    }
}
impl Default for State {
    fn default() -> Self {
        Self {
            now: 0,
            selectors: Form::Unarmed,
            requested: Form::Unarmed,
            transition: None,
            visible: [true; 3],
            hides: Vec::new(),
            child_launched: false,
            source_holds: 0,
            local_control_holds: 0,
        }
    }
}
impl State {
    pub fn selectors(&self) -> Form {
        self.selectors
    }
    pub fn requested(&self) -> Form {
        self.requested
    }
    pub fn transitioning(&self) -> bool {
        self.transition.is_some()
    }
    pub fn weapon_visible(&self, form: Form) -> bool {
        form.weapon().is_some_and(|i| self.visible[i])
    }
    pub fn holds(&self) -> (u8, u8) {
        (self.source_holds, self.local_control_holds)
    }
    /// State0 selects init; animated unarmed return is a separate authored
    /// request and must be requested explicitly with `return_unarmed`.
    pub fn request_state(&mut self, state: u8) -> Result<bool, &'static str> {
        if state > 7 {
            return Err("invalid Mammet presentation state");
        }
        let form = Form::from_state(state).unwrap();
        if form == self.requested {
            return Ok(false);
        }
        self.cancel();
        self.requested = form;
        if form == Form::Unarmed {
            return Ok(true);
        }
        self.start(form);
        Ok(true)
    }
    pub fn return_unarmed(&mut self) {
        self.cancel();
        self.requested = Form::Unarmed;
        self.start(Form::Unarmed);
    }
    fn start(&mut self, form: Form) {
        self.transition = Some((self.selectors, form, self.now));
        self.child_launched = false;
        self.source_holds = 2;
        self.local_control_holds = 1;
        if let Some(weapon) = form.weapon() {
            self.hide(HideOwner::Transition, weapon, 103);
        }
    }
    fn hide(&mut self, owner: HideOwner, weapon: usize, duration: u32) {
        if duration == 0 {
            self.visible[weapon] = true;
            return;
        }
        self.visible[weapon] = false;
        self.hides.push(Hide {
            owner,
            weapon,
            expires: self.now.saturating_add(duration),
        });
    }
    /// Direct mode0 behavior: hiding is not reference counted. An earlier
    /// expiry reveals even if another hide still exists.
    pub fn hide_weapon_mode0(&mut self, form: Form, duration: u32) -> Result<(), &'static str> {
        let weapon = form.weapon().ok_or("unarmed has no weapon tag")?;
        self.hide(HideOwner::Transition, weapon, duration);
        Ok(())
    }
    pub fn advance(&mut self, ticks: u32) {
        let target = self.now.saturating_add(ticks);
        while self.now < target {
            let mut next = target;
            let mut consider = |event: u32| {
                if event > self.now {
                    next = next.min(event);
                }
            };
            if let Some((_, to, start)) = self.transition {
                if !self.child_launched {
                    consider(start.saturating_add(43));
                }
                consider(start.saturating_add(180));
                consider(start.saturating_add(181));
                consider(start.saturating_add(to.end()));
            }
            for hide in &self.hides {
                consider(hide.expires.saturating_add(1));
            }
            self.now = next;
            if let Some((_, to, start)) = self.transition {
                let elapsed = self.now.saturating_sub(start);
                if elapsed >= 43 && !self.child_launched {
                    self.child_launched = true;
                    for weapon in 0..3 {
                        self.hide(HideOwner::WeaponChild, weapon, 60);
                    }
                }
                if elapsed >= 180 {
                    self.selectors = to;
                }
                if elapsed > 180 {
                    self.source_holds = 0;
                    self.local_control_holds = 0;
                }
                if elapsed >= to.end() {
                    self.transition = None;
                }
            }
            let mut n = 0;
            while n < self.hides.len() {
                if self.now > self.hides[n].expires {
                    let hide = self.hides.remove(n);
                    self.visible[hide.weapon] = true;
                } else {
                    n += 1;
                }
            }
        }
    }
    /// Destroy only the transition's tasks. The named `wph0` child is
    /// independent and may still reveal its tags at its own expiry.
    pub fn cancel(&mut self) {
        self.transition = None;
        self.source_holds = 0;
        self.local_control_holds = 0;
        let mut n = 0;
        while n < self.hides.len() {
            if self.hides[n].owner == HideOwner::Transition {
                let h = self.hides.remove(n);
                self.visible[h.weapon] = true;
            } else {
                n += 1;
            }
        }
    }
    pub fn attack_family(&self) -> u8 {
        self.requested.index() as u8
    }
}

pub struct Mammet {
    pub(crate) actor: AnimatedCharacter,
    pub companion: u16,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Motion {
    Idle,
    Battle,
    Move,
    Strike,
    Downed,
}
impl Mammet {
    /// Load only the explicitly allowed owned companion variants. Their init
    /// selects body1004; the association to an encounter remains authored.
    pub fn load(root: &Path, companion: u16) -> Result<Self, CharacterError> {
        let relative = match companion {
            2305 => "ROM3/5/24.DAT",
            2306 => "ROM3/5/25.DAT",
            2307 => "ROM3/8/2.DAT",
            2308 => "ROM3/9/34.DAT",
            _ => return Err(CharacterError::Invalid("unsupported Mammet companion")),
        };
        let root = root.canonicalize()?;
        let path = root.join(relative).canonicalize()?;
        if !path.starts_with(&root)
            || !(64..=16 * 1024 * 1024).contains(&std::fs::metadata(&path)?.len())
        {
            return Err(CharacterError::Invalid("Mammet companion path or size"));
        }
        let bytes = std::fs::read(path)?;
        if !formats::skeleton::collect(&bytes)?.is_empty() {
            return Err(CharacterError::Invalid(
                "Mammet companion unexpectedly contains skeleton",
            ));
        }
        let mut actor =
            crate::creature::Creature::load_owned_mammet(&root, Path::new("ROM3/5/23.DAT"))?
                .character;
        let weapons = formats::skinned::collect(&bytes)?;
        for tag in [*b"wep3", *b"wep4", *b"wep5"] {
            let found: Vec<_> = weapons.iter().filter(|p| p.tag == tag).collect();
            if found.len() != 1 {
                return Err(CharacterError::Invalid(
                    "missing/duplicate Mammet weapon mesh",
                ));
            }
            actor.parts.push(found[0].clone());
        }
        for texture in formats::texture::textures(&bytes)? {
            let image = engine::surface::RgbaImage {
                width: texture.width,
                height: texture.height,
                pixels: texture.decode_rgba(),
            };
            if let Some((_, prior)) = actor.images.iter().find(|(name, _)| *name == texture.name) {
                if prior != &image {
                    return Err(CharacterError::Invalid("conflicting Mammet images"));
                }
            } else {
                actor.images.push((texture.name, image));
            }
        }
        let companion_clips = formats::motion::collect(&bytes)?;
        for tag in TAGS.into_iter().skip(8).chain(EXTRA) {
            let found: Vec<_> = companion_clips.iter().filter(|c| c.tag == tag).collect();
            if found.len() != 1 {
                return Err(CharacterError::Invalid(
                    "missing/duplicate Mammet companion clip",
                ));
            }
            actor.clips.retain(|c| c.tag != tag);
            actor.clips.push(found[0].clone());
        }
        let value = Self { actor, companion };
        value.validate()?;
        Ok(value)
    }
    fn clip(&self, tag: [u8; 4]) -> Result<&formats::motion::Motion, CharacterError> {
        let mut matches = self.actor.clips.iter().filter(|m| m.tag == tag);
        let clip = matches
            .next()
            .ok_or(CharacterError::Invalid("missing Mammet clip"))?;
        if matches.next().is_some() {
            return Err(CharacterError::Invalid("duplicate Mammet clip"));
        }
        Ok(clip)
    }
    pub(crate) fn validate(&self) -> Result<(), CharacterError> {
        if self.actor.skeleton.bones.len() != 94 || !(2305..=2308).contains(&self.companion) {
            return Err(CharacterError::Invalid("invalid Mammet assembly"));
        }
        for tag in TAGS.into_iter().chain(EXTRA) {
            let c = self.clip(tag)?;
            if c.bones.iter().any(|b| b.bone_index >= 94) {
                return Err(CharacterError::Invalid("Mammet motion outside skeleton"));
            }
        }
        self.surface()?;
        Ok(())
    }
    pub fn surface(&self) -> Result<engine::surface::MeshSurface, CharacterError> {
        let mut surface = self.actor.surface()?;
        for vertex in &mut surface.vertices {
            vertex.alpha_cutoff = 1. / 255.;
        }
        Ok(surface)
    }
    pub fn write(&self, path: &Path) -> Result<(), String> {
        crate::area::write_payload(path, &crate::bundle::encode_mammet(self)?)
    }
    pub fn read(path: &Path) -> Result<Self, String> {
        use std::io::Read;
        let mut bytes = Vec::new();
        std::fs::File::open(path)
            .map_err(|e| e.to_string())?
            .take(32 * 1024 * 1024 + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
        crate::bundle::decode_mammet(&bytes)
    }
    pub fn identity(&self) -> Result<u64, String> {
        crate::bundle::mammet_identity(self)
    }
    /// Fixed topology is maintained when a tagged weapon is hidden, so the
    /// existing dynamic GPU mesh and its material layout remain valid.
    pub fn mesh(
        &self,
        state: &State,
        moving: bool,
        frame: f32,
    ) -> Result<engine::mesh::MeshData, CharacterError> {
        self.mesh_for(
            state,
            if moving { Motion::Move } else { Motion::Idle },
            frame,
        )
    }
    pub fn bone_frames(
        &self,
        state: &State,
        motion: Motion,
        frame: f32,
    ) -> Result<Vec<Mat4>, CharacterError> {
        self.pose(state, motion, frame)
    }
    pub fn mesh_for(
        &self,
        state: &State,
        motion: Motion,
        frame: f32,
    ) -> Result<engine::mesh::MeshData, CharacterError> {
        let pose = self.pose(state, motion, frame)?;
        self.mesh_from_pose(state, &pose)
    }
    pub(crate) fn mesh_from_pose(
        &self,
        state: &State,
        pose: &[Mat4],
    ) -> Result<engine::mesh::MeshData, CharacterError> {
        let mut out = engine::mesh::MeshData::new();
        for part in &self.actor.parts {
            let mut mesh = crate::character::pose_mesh(std::slice::from_ref(part), pose)?;
            for vertex in &mut mesh.vertices {
                vertex.color = [1.; 3];
            }
            let hidden = [*b"wep3", *b"wep4", *b"wep5"]
                .iter()
                .position(|tag| *tag == part.tag)
                .is_some_and(|i| !state.visible[i]);
            if hidden {
                for vertex in &mut mesh.vertices {
                    vertex.position = [0.; 3];
                }
            }
            out.append(&mesh);
        }
        Ok(out)
    }
    fn pose(&self, state: &State, motion: Motion, frame: f32) -> Result<Vec<Mat4>, CharacterError> {
        let local = self.local_pose(state, motion, frame)?;
        crate::character::original_global_pose(&self.actor.skeleton, &local, &[])
    }
    pub(crate) fn local_pose(
        &self,
        state: &State,
        motion: Motion,
        frame: f32,
    ) -> Result<crate::character::LocalPose, CharacterError> {
        if !frame.is_finite() || frame < 0. {
            return Err(CharacterError::Invalid("invalid Mammet pose frame"));
        }
        let tags = |f: Form| match motion {
            Motion::Move => [*b"run0", *b"1un0", *b"2un0", *b"3un0"][f.index()],
            Motion::Battle | Motion::Strike | Motion::Downed => {
                [*b"btl0", *b"1tl0", *b"2tl0", *b"3tl0"][f.index()]
            }
            Motion::Idle => [*b"idl0", *b"1dl0", *b"2dl0", *b"3dl0"][f.index()],
        };
        let base = self.clip(tags(state.selectors))?;
        let skeleton = &self.actor.skeleton;
        let mut local = crate::character::sample_creature_locals(skeleton, &[base], frame, true)?;
        if motion == Motion::Downed {
            // The 91-track death/corpse clip omits all three weapon bones;
            // retain their previous stable pose instead of filling identity.
            let clip = self.clip(if frame < 148. { *b"ded5" } else { *b"cor5" })?;
            if base.timing <= 0. || clip.timing <= 0. {
                return Err(CharacterError::Invalid("invalid Mammet death timing"));
            }
            let death_frame = if frame < 148. {
                frame / 148. * f32::from(clip.frame_count.saturating_sub(1))
            } else {
                0.
            };
            local = crate::character::sample_original_underlaid(
                skeleton,
                &[(base, 0., true)],
                &[(clip, death_frame / (clip.timing * 0.5), false)],
            )?;
        } else if let Some((from, to, start)) = state.transition {
            let elapsed = state.now.saturating_sub(start) as f32;
            let previous = self.clip(tags(from))?;
            let old = crate::character::sample_creature_locals(skeleton, &[previous], frame, true)?;
            let (tag, at, duration) = if elapsed < 45. {
                (*b"sp05", elapsed, 45.)
            } else if elapsed < 167. {
                (
                    [*b"sp15", *b"sp25", *b"sp35", *b"sp45"][to.index()],
                    elapsed - 45.,
                    122.,
                )
            } else {
                (
                    [*b"btl0", *b"1tl0", *b"2tl0", *b"3tl0"][to.index()],
                    elapsed - 167.,
                    [80., 75., 99., 99.][to.index()],
                )
            };
            let clip = self.clip(tag)?;
            let sample =
                at.min(duration) / duration * f32::from(clip.frame_count.saturating_sub(1));
            let target =
                crate::character::sample_creature_locals(skeleton, &[clip], sample, false)?;
            local = if elapsed < 10. {
                old.mix_original(&target, elapsed / 10.)?
            } else {
                target
            };
            // sp05 intentionally omits weapon attachment tracks. Underlay
            // preserves them from the prior stable pose during the first45.
            if elapsed < 45. {
                if previous.timing <= 0. || clip.timing <= 0. {
                    return Err(CharacterError::Invalid("invalid Mammet clip timing"));
                }
                let layered = crate::character::sample_original_underlaid(
                    skeleton,
                    &[(previous, frame / (previous.timing * 0.5), true)],
                    &[(clip, sample / (clip.timing * 0.5), false)],
                )?;
                local = if elapsed < 10. {
                    old.mix_original(&layered, elapsed / 10.)?
                } else {
                    layered
                };
            }
        } else if motion == Motion::Strike {
            // Explicit reduced ordinary attack selection: the actual full
            // strike clip for the requested form, not the complete graph.
            let clip =
                self.clip([*b"at00", *b"at20", *b"at40", *b"at60"][state.requested.index()])?;
            let at = (frame / 30.).clamp(0., 1.) * f32::from(clip.frame_count.saturating_sub(1));
            local = crate::character::sample_creature_locals(skeleton, &[clip], at, false)?;
        }
        Ok(local)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mammet_transition_visibility_holds_and_selector_commit() {
        for form in [Form::Sword, Form::Polearm, Form::Staff] {
            let mut state = State::default();
            assert!(state.request_state(form.index() as u8).unwrap());
            assert!(!state.weapon_visible(form));
            assert_eq!(state.holds(), (2, 1));
            state.advance(43);
            for f in [Form::Sword, Form::Polearm, Form::Staff] {
                assert!(!state.weapon_visible(f));
            }
            state.advance(60);
            assert!(!state.weapon_visible(form), "strict-zero hide boundary");
            state.advance(1);
            for f in [Form::Sword, Form::Polearm, Form::Staff] {
                assert!(state.weapon_visible(f));
            }
            state.advance(63);
            assert_eq!(state.selectors(), Form::Unarmed);
            state.advance(13);
            assert_eq!(state.selectors(), form);
            assert_eq!(state.holds(), (2, 1));
            state.advance(1);
            assert_eq!(state.holds(), (0, 0));
            state.advance(form.end() - 182);
            assert!(state.transitioning());
            state.advance(1);
            assert!(!state.transitioning());
        }
    }
    #[test]
    fn mammet_cancel_and_overlapping_direct_hides_do_not_invent_reference_counts() {
        let mut state = State::default();
        state.request_state(1).unwrap();
        state.advance(43);
        state.cancel();
        assert_eq!(state.selectors(), Form::Unarmed);
        assert_eq!(state.holds(), (0, 0));
        assert!(
            state.weapon_visible(Form::Sword),
            "transition destructor reveals its direct bit"
        );
        assert!(
            !state.weapon_visible(Form::Polearm),
            "independent child still owns its task"
        );
        state.advance(61);
        assert!(state.weapon_visible(Form::Polearm));
        state.hide_weapon_mode0(Form::Sword, 0).unwrap();
        assert!(state.weapon_visible(Form::Sword));
        state.hide_weapon_mode0(Form::Sword, 10).unwrap();
        state.advance(5);
        state.hide_weapon_mode0(Form::Sword, 20).unwrap();
        state.advance(6);
        assert!(
            state.weapon_visible(Form::Sword),
            "first destructor writes direct visible bit"
        );
        state.request_state(2).unwrap();
        state.advance(180);
        state.cancel();
        assert_eq!(
            state.selectors(),
            Form::Polearm,
            "committed prefixes survive cancellation"
        );
        assert_eq!(state.attack_family(), 2);
        assert!(state.request_state(0).unwrap());
        assert_eq!(
            state.selectors(),
            Form::Polearm,
            "state0 init is not animated ini0"
        );
        state.return_unarmed();
        state.advance(180);
        assert_eq!(state.selectors(), Form::Unarmed);
    }
    #[test]
    fn mammet_authored_policy_reconstructs_from_saved_battlefield_age() {
        let actor = 0x0101_0002;
        let mut live = AuthoredPolicy::default();
        for age in 0..=6500 {
            live.sync(actor, Some(age));
        }
        let mut cold = AuthoredPolicy::default();
        cold.sync(actor, Some(6500));
        assert_eq!(live, cold);
        assert_eq!(live.state().selectors(), Form::Staff);
        live.sync(actor, Some(1000));
        let mut rewind = AuthoredPolicy::default();
        rewind.sync(actor, Some(1000));
        assert_eq!(live, rewind);
        live.sync(actor, None);
        assert_eq!(live, AuthoredPolicy::default());
        assert_ne!(AuthoredPolicy::default().state(), cold.state());
    }
    #[test]
    fn owned_mammet_companion_meshes_and_clips_roundtrip_and_pose() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let asset = Mammet::load(Path::new(&root), 2305).unwrap();
        let bytes = crate::bundle::encode_mammet(&asset).unwrap();
        let restored = crate::bundle::decode_mammet(&bytes).unwrap();
        assert_eq!(asset.identity().unwrap(), restored.identity().unwrap());
        let mut damaged = bytes;
        let n = damaged.len();
        damaged[n - 1] ^= 1;
        assert!(crate::bundle::decode_mammet(&damaged).is_err());
        let base = restored.mesh(&State::default(), false, 0.).unwrap();
        for form in [Form::Sword, Form::Polearm, Form::Staff] {
            let mut state = State::default();
            state.request_state(form.index() as u8).unwrap();
            for delta in [0, 43, 2, 58, 64, 13, 86] {
                state.advance(delta);
                let mesh = restored.mesh(&state, false, 0.).unwrap();
                assert_eq!(mesh.indices, base.indices);
                assert!(mesh
                    .vertices
                    .iter()
                    .flat_map(|v| v.position)
                    .all(f32::is_finite));
            }
            assert_eq!(state.selectors(), form);
            assert_ne!(
                restored.mesh(&state, false, 0.).unwrap().vertices,
                base.vertices
            );
            for (motion, at) in [
                (Motion::Battle, 3.),
                (Motion::Move, 4.),
                (Motion::Strike, 15.),
                (Motion::Downed, 80.),
                (Motion::Downed, 150.),
            ] {
                let mesh = restored.mesh_for(&state, motion, at).unwrap();
                assert_eq!(mesh.indices, base.indices);
                assert!(mesh
                    .vertices
                    .iter()
                    .flat_map(|v| v.position)
                    .all(f32::is_finite));
                assert_eq!(restored.bone_frames(&state, motion, at).unwrap().len(), 94);
            }
        }
    }
}
