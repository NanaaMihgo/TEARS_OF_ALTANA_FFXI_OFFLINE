//! re882: the owned fishing presentation of the eight PC bodies: the
//! body's fishing routines and clips, and the fishing rod (its own model,
//! skeleton, routines and clips), from the files the client loads while
//! its PC fishes.
//!
//! - **Body.** The fishing clips are in the body's action bank
//!   (`MotionCategory::Action`, base 38603 for Hume male) at ordinal 1
//!   (Hume male `ROM/90/15.DAT`, file 38604): routines `fsh0`-`fsh9`, the
//!   clips `fh0?`-`fhd?` in parts 0 (legs) and 1 (upper body and weapon
//!   bones), the `hits`/`hitl` sweat launches and the float model. No other
//!   owned file holds an `fh` clip on a body skeleton (re882 scan).
//! - **Rod.** The fishing model table (`MotionCategory::Fishing`, the
//!   table re878 found: base 39307 for Hume male) plus the rod's model
//!   (LandSandBoat `item_equipment.MId`, `world_core::fishing::rod_model`)
//!   is the rod file: a `sao1` model (`sao ` 9-bone skeleton, one skinned
//!   mesh, its texture), the same `fsh0`-`fsh9` routines over the rod's own
//!   `fh?0` clips and `idl0`, and the rod's sounds. Model 12 (the Goldfish
//!   Basket) is a scoop (`hum_` skeleton, `dp` clips): not a rod, left out.
//!   The rod's skeleton shares the body's root convention (bone 0 the same
//!   -90 degree turn) and its clips place it in the hands per race (bone 1
//!   about 1.06 above the feet for Hume, 0.7 scale for Tarutaru, 1.3 for
//!   Galka), so the rod is drawn in the body's own actor space.
//! - **Routines** (the client's animation table at file offset 0x46c8 names
//!   them by PC animation: 38/57 `fsh7`, 39/58 `fsh2`, 40/59 `fsh3`, 41/60
//!   `fsh4`, 42/61 `fsh5`, 43/62 `fsh6`, 50/56 `fsh0`, 51-53 `fsh7`-`fsh9`):
//!   `fsh0` cast (`fh0` once, then the `fh1` line-out loop), `fsh1` the
//!   bite (`fh8` strike, then the `fh2` hold), `fsh2` caught (`fh3`, then
//!   `fh4`), `fsh3` rod breaks (`fh5`, then `fha`), `fsh4` line breaks
//!   (`fh6`, then `fh4`), `fsh5` a monster (`fh7`, then `fh4` at double
//!   speed), `fsh6` stop / give up / lost (`fh9`, then `fh4`), `fsh7`-`fsh9`
//!   the fight (`fhb`, `fhc`, `fhd`: each stops the other two). Each op
//!   0x05 keeps its start (the summed delays), stretch D, blend-in, loops
//!   and blend-out ([`original_states::Step`]).
//!
//! - re916 **Sounds.** Each rod file's `fsh0`-`fsh9` routines play its own
//!   type-0x3D `SeSep` chunks (flattened by
//!   `original_emote::routine_timeline`): the cast `6095` (wave 6095) and
//!   the line landing `8231`, the bite and every fight routine `8233`, the
//!   catch `8234`, the rod break `8236`, the line break `8232`, a monster
//!   `8235`; stop (`fsh6`) plays none. The same seven waves in every rod
//!   file of every body (owned scan, re916), at the body's own ticks. The
//!   cues ([`Rod::cues_between`]) are read from the cached rod files; the
//!   waves are `crate::fishing_sounds`'s cache. No float model is in these
//!   files: the body file's `po` model is the hook's sweat drop (its `ase`
//!   generators, launched by `hits` / `hitl`).
//!
//! The cache (`FFXIFISH`) holds the owned files unchanged (like the
//! wardrobe) and decodes them on read; it is private.
use crate::{
    character::{self, AnimatedCharacter, CharacterError},
    original_blend, original_body,
    original_states::{self, Routine, Step},
};
use engine::{mesh::MeshData, surface::MeshSurface, surface::RgbaImage};
use formats::{
    ftable::FileTables,
    motion::Motion,
    pc_tables::{self, LookRace, MotionCategory},
    skeleton::Skeleton,
    skinned::CharacterMesh,
};
use glam::{Mat4, Vec3};
use std::{collections::BTreeMap, io::Read, path::Path};
use world_core::area::fingerprint;

type Result<T> = std::result::Result<T, String>;

const MAGIC: &[u8; 8] = b"FFXIFISH";
const VERSION: u32 = 1;
pub const MAX_BYTES: usize = 32 * 1024 * 1024;
/// One owned file at most.
const MAX_FILE: usize = 2 * 1024 * 1024;
/// The fishing body file's ordinal in the action bank.
pub const ACTION_ORDINAL: u16 = 1;
/// Routines `fsh0`-`fsh9`.
pub const ROUTINES: usize = 10;
/// The rod skeleton's bones (`sao `).
pub const ROD_BONES: usize = 9;
/// The rod's tip (the last bone, its line end).
pub const ROD_TIP: usize = 8;

fn rules() -> u64 {
    fingerprint(
        b"engine-fishing-motions-v1:action-bank-ordinal1-body:fishing-table-plus-rod-model:\
          routines-fsh0-fsh9:rod-in-body-actor-space",
    )
}

/// The ten fishing routines (`fsh0`-`fsh9`), by what they show.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Show {
    /// `fsh0`: the cast, then the line out.
    Cast = 0,
    /// `fsh1`: a bite (the strike, then the hold).
    Bite = 1,
    /// `fsh2`: the catch is landed.
    Caught = 2,
    /// `fsh3`: the rod breaks.
    RodBreaks = 3,
    /// `fsh4`: the line breaks.
    LineBreaks = 4,
    /// `fsh5`: a monster comes up.
    Monster = 5,
    /// `fsh6`: reel in (give up, lost, nothing caught).
    Stop = 6,
    /// `fsh7`: the fight.
    Fight = 7,
    /// `fsh8` (`fhc`): the fish pulls the rod to the angler's right (its
    /// tip swings to source -Z, the right hand's side).
    PullRight = 8,
    /// `fsh9` (`fhd`): the fish pulls the rod to the angler's left.
    PullLeft = 9,
}
impl Show {
    pub const ALL: [Self; ROUTINES] = [
        Self::Cast,
        Self::Bite,
        Self::Caught,
        Self::RodBreaks,
        Self::LineBreaks,
        Self::Monster,
        Self::Stop,
        Self::Fight,
        Self::PullRight,
        Self::PullLeft,
    ];
    pub fn routine(self) -> [u8; 4] {
        [b'f', b's', b'h', b'0' + self as u8]
    }
    /// A routine that ends (returns the body to its stance) rather than
    /// holding its last loop while the state lasts.
    pub fn ends(self) -> bool {
        matches!(
            self,
            Self::Caught | Self::RodBreaks | Self::LineBreaks | Self::Monster | Self::Stop
        )
    }
    /// Whether the line is out (drawn from the rod's tip).
    pub fn line(self) -> bool {
        matches!(
            self,
            Self::Cast | Self::Bite | Self::Fight | Self::PullLeft | Self::PullRight
        )
    }
}

/// A body's fishing routines and clips.
#[derive(Clone, Debug, PartialEq)]
pub struct Body {
    routines: Vec<Routine>,
    /// Parts 0 and 1 of every routine family (sorted by tag).
    clips: Vec<Motion>,
}

/// One rod model: its skeleton, mesh, textures, routines and clips.
#[derive(Clone, Debug, PartialEq)]
pub struct Rod {
    pub model: u16,
    skeleton: Skeleton,
    parts: Vec<CharacterMesh>,
    images: Vec<([u8; 16], RgbaImage)>,
    routines: Vec<Routine>,
    clips: Vec<Motion>,
    /// re916: per routine (`Show` order) its sounds: (routine tick, wave).
    cues: Vec<Vec<(u16, u32)>>,
}

/// One body's fishing presentation.
#[derive(Clone, Debug, PartialEq)]
pub struct RaceFishing {
    pub race: u8,
    pub body_file: u32,
    pub rod_base: u32,
    pub body: Body,
    /// Sorted by model.
    pub rods: Vec<Rod>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct FishingMotions {
    pub races: Vec<RaceFishing>,
}

/// The playing step of `routine` at `ticks` since it started: its index,
/// the step and the ticks into it (the first step before its start).
pub fn step_at(routine: &Routine, ticks: f32) -> Option<(usize, Step, f32)> {
    let steps = routine.steps();
    let index = steps
        .iter()
        .rposition(|s| f32::from(s.start()) <= ticks)
        .unwrap_or(0);
    let step = *steps.get(index)?;
    Some((index, step, (ticks - f32::from(step.start())).max(0.)))
}

/// The fraction of a step's clip cycle `ticks` into it: each cycle spans D
/// ticks; a finite loop count holds the last frame once played, loop count
/// 0 wraps (as [`original_states::States::sample`]).
pub fn fraction(step: Step, ticks: f32) -> f32 {
    let d = f32::from(step.duration().max(1));
    if step.loops() != 0 && ticks >= f32::from(step.loops()) * d {
        1.
    } else {
        ticks.max(0.).rem_euclid(d) / d
    }
}

/// Whether a routine has played every step (a forever loop never ends).
pub fn finished(routine: &Routine, ticks: f32) -> bool {
    routine.steps().last().is_some_and(|s| {
        s.loops() != 0
            && ticks >= f32::from(s.start()) + f32::from(s.duration()) * f32::from(s.loops())
    })
}

/// A routine step (blend-in and blend-out 16, the fishing routines' most
/// common words), for callers' fixtures.
pub fn step(family: [u8; 3], start: u16, duration: u16, loops: u8) -> Step {
    Step {
        family,
        start,
        duration,
        blend_in: 16,
        blend_out: 16,
        loops,
    }
}

/// A step with another loop count (a held step on a clip slot).
pub fn with_loops(step: Step, loops: u8) -> Step {
    Step { loops, ..step }
}

/// Source space (X forward, Y down, Z left) to the engine's actor space (left
/// on -X; see `character::actor_frame`),
/// as the posed character meshes are drawn (`character::pose_mesh`).
pub fn to_engine(v: Vec3) -> Vec3 {
    Vec3::new(-v.z, -v.y, v.x)
}

fn find(clips: &[Motion], tag: [u8; 4]) -> Option<&Motion> {
    clips.iter().find(|c| c.tag == tag)
}

impl Body {
    pub fn routine(&self, show: Show) -> &Routine {
        &self.routines[show as usize]
    }
    /// The clip families a routine plays, in order.
    pub fn families(&self, show: Show) -> Vec<[u8; 3]> {
        self.routine(show)
            .steps()
            .iter()
            .map(Step::family)
            .collect()
    }
    /// Parts 0 and 1 of a family.
    pub fn parts(&self, family: [u8; 3]) -> Option<[&Motion; 2]> {
        let tag = |p| [family[0], family[1], family[2], p];
        Some([find(&self.clips, tag(b'0'))?, find(&self.clips, tag(b'1'))?])
    }
    pub fn clips(&self) -> &[Motion] {
        &self.clips
    }
}

impl Rod {
    pub fn routine(&self, show: Show) -> &Routine {
        &self.routines[show as usize]
    }
    /// re916: the waves routine `show` plays at ticks `from <= t < to`.
    pub fn cues_between(&self, show: Show, from: f32, to: f32) -> Vec<u32> {
        self.cues
            .get(show as usize)
            .into_iter()
            .flatten()
            .filter(|(t, _)| (from..to).contains(&f32::from(*t)))
            .map(|(_, w)| *w)
            .collect()
    }
    /// re916: every wave the rod's routines play (sorted, once each).
    pub fn waves(&self) -> Vec<u32> {
        let mut v: Vec<u32> = self.cues.iter().flatten().map(|(_, w)| *w).collect();
        v.sort_unstable();
        v.dedup();
        v
    }
    pub fn skeleton(&self) -> &Skeleton {
        &self.skeleton
    }
    /// The rod clip a routine plays at `ticks` and its cycle fraction. A
    /// family the rod file lacks (Tarutaru `fh8`) keeps the routine's
    /// previous clip held at its end, else the rod's `idl0`.
    pub fn clip_at(&self, show: Show, ticks: f32) -> Option<(&Motion, f32)> {
        let routine = self.routine(show);
        let (index, step, local) = step_at(routine, ticks)?;
        let tag = |s: Step| [s.family()[0], s.family()[1], s.family()[2], b'0'];
        if let Some(clip) = find(&self.clips, tag(step)) {
            return Some((clip, fraction(step, local)));
        }
        let earlier = routine.steps()[..index]
            .iter()
            .rev()
            .find_map(|s| find(&self.clips, tag(*s)));
        match earlier {
            Some(clip) => Some((clip, 1.)),
            None => find(&self.clips, *b"idl0").map(|c| (c, 0.)),
        }
    }
    /// The rod's bone frames (source space: Y down, `scale` the body's
    /// actor scale) `ticks` into a routine.
    pub fn pose(&self, show: Show, ticks: f32, scale: f32) -> Result<Vec<Mat4>> {
        let (clip, fraction) = self
            .clip_at(show, ticks)
            .ok_or("rod without a clip for the routine")?;
        self.pose_clip(clip, fraction, scale)
    }
    fn pose_clip(&self, clip: &Motion, fraction: f32, scale: f32) -> Result<Vec<Mat4>> {
        let err = |e: CharacterError| e.to_string();
        let bind = character::sample_original_locals(&self.skeleton, &[], 0.).map_err(err)?;
        let time = fraction.clamp(0., 1.) * original_blend::cycle_ticks(clip);
        let local =
            AnimatedCharacter::over(&self.skeleton, &bind, &[(clip, time, false)]).map_err(err)?;
        let scale = Mat4::from_scale(Vec3::splat(scale));
        Ok(character::original_global_pose(&self.skeleton, &local, &[])
            .map_err(err)?
            .into_iter()
            .map(|m| scale * m)
            .collect())
    }
    /// The rod's mesh in `pose` (white vertex colour, as the weapons).
    pub fn mesh(&self, pose: &[Mat4]) -> Result<MeshData> {
        let mut mesh = character::pose_mesh(&self.parts, pose).map_err(|e| e.to_string())?;
        for v in &mut mesh.vertices {
            v.color = [1.; 3];
        }
        Ok(mesh)
    }
    /// The rod's surface (its texture), in [`Self::mesh`]'s vertex order.
    pub fn surface(&self) -> Result<MeshSurface> {
        let mut surface =
            character::build_surface(&self.parts, &self.images, true).map_err(|e| e.to_string())?;
        let mut at = 0;
        for part in &self.parts {
            for mirrored in [false, true] {
                if mirrored && part.header_words[2] == 0 {
                    continue;
                }
                for face in &part.faces {
                    let cutoff = crate::original_gear::alpha_cutoff(face)?;
                    for v in surface.vertices.get_mut(at..at + 3).ok_or("rod surface")? {
                        v.alpha_cutoff = cutoff;
                    }
                    at += 3;
                }
            }
        }
        Ok(surface)
    }
    /// The rod tip (its line end) in a pose.
    pub fn tip(pose: &[Mat4]) -> Option<Vec3> {
        pose.get(ROD_TIP).map(|m| m.transform_point3(Vec3::ZERO))
    }
    /// The rod's grip (bone 1) in a pose.
    pub fn grip(pose: &[Mat4]) -> Option<Vec3> {
        pose.get(1).map(|m| m.transform_point3(Vec3::ZERO))
    }
}

impl RaceFishing {
    pub fn look_race(&self) -> Option<LookRace> {
        LookRace::ALL.into_iter().find(|r| *r as u8 == self.race)
    }
    pub fn rod(&self, model: u16) -> Option<&Rod> {
        self.rods.iter().find(|r| r.model == model)
    }
}

impl FishingMotions {
    pub fn race(&self, race: LookRace) -> Option<&RaceFishing> {
        self.races.iter().find(|r| r.race == race as u8)
    }
}

/// The routines `fsh0`-`fsh9` of an owned file, in order.
fn routines(bytes: &[u8]) -> Result<Vec<Routine>> {
    let records = formats::rom::walk_chunks(bytes).map_err(|e| e.to_string())?;
    let programs =
        formats::effect::collect_type7_programs(bytes, &records).map_err(|e| e.to_string())?;
    Show::ALL
        .into_iter()
        .map(|show| {
            let mut found = programs.iter().filter(|(_, n, _)| *n == show.routine());
            match (found.next(), found.next()) {
                (Some((_, _, program)), None) => original_states::parse(program),
                _ => Err(format!(
                    "fishing routine {} missing or repeated",
                    String::from_utf8_lossy(&show.routine())
                )),
            }
        })
        .collect()
}

fn clips(bytes: &[u8]) -> Result<Vec<Motion>> {
    let mut clips = formats::motion::collect(bytes).map_err(|e| e.to_string())?;
    for c in &mut clips {
        c.record_offset = 0;
        c.header_word = 0;
    }
    clips.sort_by_key(|c| c.tag);
    if clips.windows(2).any(|p| p[0].tag == p[1].tag) {
        return Err("repeated fishing clip".into());
    }
    Ok(clips)
}

fn decode_body(bytes: &[u8]) -> Result<Body> {
    let routines = routines(bytes)?;
    let all = clips(bytes)?;
    let mut wanted: Vec<[u8; 4]> = routines
        .iter()
        .flat_map(|r| r.steps())
        .flat_map(|s| b"01".map(|p| [s.family()[0], s.family()[1], s.family()[2], p]))
        .collect();
    wanted.sort_unstable();
    wanted.dedup();
    let clips = wanted
        .iter()
        .map(|t| {
            find(&all, *t)
                .cloned()
                .ok_or_else(|| format!("fishing clip {} missing", String::from_utf8_lossy(t)))
        })
        .collect::<Result<Vec<_>>>()?;
    let body = Body { routines, clips };
    body.validate()?;
    Ok(body)
}

impl Body {
    fn validate(&self) -> Result<()> {
        if self.routines.len() != ROUTINES {
            return Err("fishing body routines".into());
        }
        for r in &self.routines {
            if r.steps().is_empty()
                || r.steps()[0].start() != 0
                || r.steps().windows(2).any(|p| p[0].start() >= p[1].start())
                || r.steps().iter().any(|s| s.duration() == 0)
            {
                return Err("fishing body routine timing".into());
            }
            for s in r.steps() {
                if self.parts(s.family()).is_none() {
                    return Err("fishing body routine clip".into());
                }
            }
        }
        for c in &self.clips {
            if c.frame_count < 2 || !c.timing.is_finite() || c.timing <= 0. {
                return Err("fishing body clip".into());
            }
        }
        Ok(())
    }
    /// Every clip fits a skeleton of `bones` bones.
    pub fn fits(&self, bones: usize) -> bool {
        self.clips
            .iter()
            .all(|c| c.bones.iter().all(|b| (b.bone_index as usize) < bones))
    }
}

fn decode_rod(model: u16, bytes: &[u8]) -> Result<Rod> {
    let records = formats::rom::walk_chunks(bytes).map_err(|e| e.to_string())?;
    let skeletons: Vec<_> = records
        .iter()
        .filter(|r| r.declared & 0x7f == 0x29)
        .collect();
    let [record] = skeletons.as_slice() else {
        return Err("rod without exactly one skeleton".into());
    };
    if record.tag != *b"sao " {
        return Err("not a rod skeleton".into());
    }
    let skeleton = formats::skeleton::parse_record(bytes, record).map_err(|e| e.to_string())?;
    let parts = formats::skinned::collect(bytes)
        .map_err(|e| e.to_string())?
        .into_iter()
        .map(|p| CharacterMesh {
            record_offset: 0,
            trailing_bytes: 0,
            ..p
        })
        .collect();
    let mut images: Vec<([u8; 16], RgbaImage)> = Vec::new();
    for t in formats::texture::textures(bytes).map_err(|e| e.to_string())? {
        if !images.iter().any(|(n, _)| *n == t.name) {
            images.push((
                t.name,
                RgbaImage {
                    width: t.width,
                    height: t.height,
                    pixels: t.decode_rgba(),
                },
            ));
        }
    }
    let cues = Show::ALL
        .iter()
        .map(|s| {
            crate::original_emote::routine_timeline(bytes, s.routine())
                .map(|t| t.cues().iter().map(|c| (c.at(), c.wave())).collect())
                .unwrap_or_default()
        })
        .collect();
    let rod = Rod {
        model,
        skeleton,
        parts,
        images,
        routines: routines(bytes)?,
        clips: clips(bytes)?,
        cues,
    };
    rod.validate()?;
    Ok(rod)
}

impl Rod {
    fn validate(&self) -> Result<()> {
        if self.skeleton.bones.len() != ROD_BONES
            || self.parts.is_empty()
            || self.parts.iter().all(|p| p.faces.is_empty())
            || self.routines.len() != ROUTINES
            || find(&self.clips, *b"idl0").is_none()
        {
            return Err("invalid rod model".into());
        }
        for c in &self.clips {
            if c.frame_count < 2
                || !c.timing.is_finite()
                || c.timing <= 0.
                || c.bones.iter().any(|b| b.bone_index as usize >= ROD_BONES)
            {
                return Err("invalid rod clip".into());
            }
        }
        for part in &self.parts {
            if part.header_words[2] > 1 {
                return Err("unsupported rod symmetry".into());
            }
            for v in &part.vertices {
                for raw in v
                    .bindings
                    .iter()
                    .take(usize::from(v.influence_count.min(2)))
                {
                    let (bone, _) =
                        character::binding(part, *raw, false).map_err(|e| e.to_string())?;
                    if bone >= ROD_BONES {
                        return Err("rod influence outside its skeleton".into());
                    }
                }
            }
        }
        // Every routine has a clip to show (its own or a held one).
        for show in Show::ALL {
            if self.clip_at(show, 0.).is_none() {
                return Err("rod routine without a clip".into());
            }
        }
        self.surface()?;
        Ok(())
    }
}

/// The owned files of every body: (race, body file, rod base, rod models).
struct Plan {
    races: Vec<(LookRace, u32, u32)>,
}

fn plan(root: &Path) -> Result<Plan> {
    let dll = original_body::read_client(root).map(|(dll, _)| dll)?;
    let action = pc_tables::motion_bank(&dll, MotionCategory::Action).map_err(|e| e.to_string())?;
    let fishing =
        pc_tables::motion_table(&dll, MotionCategory::Fishing).map_err(|e| e.to_string())?;
    let mut races = Vec::new();
    for race in LookRace::ALL {
        let body = action
            .resources(race, ACTION_ORDINAL)
            .map_err(|e| e.to_string())?[0];
        let base = fishing.bases[race as usize - 1];
        races.push((race, u32::from(body), u32::from(base)));
    }
    Ok(Plan { races })
}

/// The rod models baked: every rod table model whose file is a rod.
fn models() -> Vec<u16> {
    world_core::fishing::rod_models()
        .into_iter()
        .filter(|m| *m != 12)
        .collect()
}

fn read_owned(root: &Path, files: &FileTables, id: u32) -> Result<Vec<u8>> {
    let path = files
        .resolve(id as usize)
        .ok_or_else(|| format!("unowned fishing file {id}"))?
        .relative_path();
    let mut bytes = Vec::new();
    std::fs::File::open(root.join(&path))
        .map_err(|e| format!("{path}: {e}"))?
        .take(MAX_FILE as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() > MAX_FILE {
        return Err(format!("{path} exceeds the fishing file bound"));
    }
    Ok(bytes)
}

/// The cache's content: the plan and the owned files by id.
#[derive(Clone, Debug, PartialEq)]
pub struct Sources {
    races: Vec<(u8, u32, u32)>,
    models: Vec<u16>,
    files: BTreeMap<u32, Vec<u8>>,
}

/// Read the owned files of every body's fishing presentation.
pub fn gather(root: &Path) -> Result<Sources> {
    let plan = plan(root)?;
    let files = FileTables::open(root).map_err(|e| e.to_string())?;
    let models = models();
    let mut out = BTreeMap::new();
    for (_, body, base) in &plan.races {
        for id in std::iter::once(*body).chain(models.iter().map(|m| base + u32::from(*m))) {
            if let std::collections::btree_map::Entry::Vacant(e) = out.entry(id) {
                e.insert(read_owned(root, &files, id)?);
            }
        }
    }
    Ok(Sources {
        races: plan
            .races
            .iter()
            .map(|(r, b, base)| (*r as u8, *b, *base))
            .collect(),
        models,
        files: out,
    })
}

impl Sources {
    pub fn decode(&self) -> Result<FishingMotions> {
        let file = |id: u32| {
            self.files
                .get(&id)
                .ok_or_else(|| format!("fishing cache lacks file {id}"))
        };
        let mut races = Vec::new();
        let mut bodies: BTreeMap<u32, Body> = BTreeMap::new();
        let mut rods: BTreeMap<u32, Rod> = BTreeMap::new();
        for &(race, body_file, rod_base) in &self.races {
            if let std::collections::btree_map::Entry::Vacant(e) = bodies.entry(body_file) {
                e.insert(decode_body(file(body_file)?)?);
            }
            let mut set = Vec::new();
            for &model in &self.models {
                let id = rod_base + u32::from(model);
                if let std::collections::btree_map::Entry::Vacant(e) = rods.entry(id) {
                    e.insert(decode_rod(model, file(id)?)?);
                }
                set.push(rods[&id].clone());
            }
            races.push(RaceFishing {
                race,
                body_file,
                rod_base,
                body: bodies[&body_file].clone(),
                rods: set,
            });
        }
        Ok(FishingMotions { races })
    }
    pub fn encode(&self) -> Result<Vec<u8>> {
        let mut b = MAGIC.to_vec();
        b.extend(VERSION.to_le_bytes());
        b.extend(rules().to_le_bytes());
        b.extend((self.races.len() as u32).to_le_bytes());
        for (race, body, base) in &self.races {
            b.push(*race);
            b.extend(body.to_le_bytes());
            b.extend(base.to_le_bytes());
        }
        b.extend((self.models.len() as u32).to_le_bytes());
        for m in &self.models {
            b.extend(m.to_le_bytes());
        }
        b.extend((self.files.len() as u32).to_le_bytes());
        for (id, bytes) in &self.files {
            b.extend(id.to_le_bytes());
            b.extend((bytes.len() as u32).to_le_bytes());
            b.extend(bytes);
        }
        let sum = fingerprint(&b);
        b.extend(sum.to_le_bytes());
        if b.len() > MAX_BYTES {
            return Err("fishing motion cache exceeds its bound".into());
        }
        Ok(b)
    }
    pub fn parse(b: &[u8]) -> Result<Self> {
        let bad = || "Invalid fishing motion cache header/rules/checksum.".to_string();
        if b.len() > MAX_BYTES || b.len() < 36 {
            return Err(bad());
        }
        let (body, sum) = b.split_at(b.len() - 8);
        if fingerprint(body).to_le_bytes() != sum {
            return Err(bad());
        }
        let mut at = 0usize;
        let mut take = |n: usize| -> Result<&[u8]> {
            let s = body.get(at..at + n).ok_or_else(bad)?;
            at += n;
            Ok(s)
        };
        if take(8)? != MAGIC {
            return Err(bad());
        }
        let u32_ = |s: &[u8]| u32::from_le_bytes(s.try_into().unwrap());
        if u32_(take(4)?) != VERSION || take(8)? != rules().to_le_bytes() {
            return Err(bad());
        }
        let n = u32_(take(4)?) as usize;
        if n != LookRace::ALL.len() {
            return Err(bad());
        }
        let mut races = Vec::with_capacity(n);
        for _ in 0..n {
            let race = take(1)?[0];
            let body_file = u32_(take(4)?);
            let base = u32_(take(4)?);
            races.push((race, body_file, base));
        }
        let n = u32_(take(4)?) as usize;
        if n > 32 {
            return Err(bad());
        }
        let mut models = Vec::with_capacity(n);
        for _ in 0..n {
            models.push(u16::from_le_bytes(take(2)?.try_into().unwrap()));
        }
        let n = u32_(take(4)?) as usize;
        if n > 1024 {
            return Err(bad());
        }
        let mut files = BTreeMap::new();
        let mut last = None;
        for _ in 0..n {
            let id = u32_(take(4)?);
            let len = u32_(take(4)?) as usize;
            if len > MAX_FILE || last.is_some_and(|l| l >= id) {
                return Err(bad());
            }
            last = Some(id);
            files.insert(id, take(len)?.to_vec());
        }
        if at != body.len()
            || models.windows(2).any(|p| p[0] >= p[1])
            || LookRace::ALL
                .iter()
                .zip(&races)
                .any(|(r, (race, _, _))| *r as u8 != *race)
        {
            return Err(bad());
        }
        Ok(Self {
            races,
            models,
            files,
        })
    }
}

/// Bake: gather the owned files and prove they decode.
pub fn bake(root: &Path) -> Result<(Sources, FishingMotions)> {
    let sources = gather(root)?;
    let motions = sources.decode()?;
    Ok((sources, motions))
}

pub fn read(path: &Path) -> Result<FishingMotions> {
    let mut b = Vec::new();
    std::fs::File::open(path)
        .map_err(|e| format!("Open fishing motion cache: {e}"))?
        .take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut b)
        .map_err(|e| e.to_string())?;
    Sources::parse(&b)?.decode()
}

pub fn write(path: &Path, sources: &Sources) -> Result<()> {
    crate::area::write_payload(path, &sources.encode()?)
}

#[cfg(test)]
#[path = "fishing_motions_tests.rs"]
mod tests;
