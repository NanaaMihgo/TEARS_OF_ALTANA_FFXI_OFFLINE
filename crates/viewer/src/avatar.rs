//! Presentation-only locomotion playback. Timing is authored (30 sample frames
//! per second at playback speed 1); the retail timing field's unit is not yet
//! established.
//!
//! Stage G1: the original's locomotion rate. r = ground speed / animation
//! reference speed ([`REFERENCE_SPEED`]); r ≤ 0.5 plays the walk loop at 3r,
//! faster plays the run loop at r ([`gait`]). r is measured from the drawn
//! position and smoothed as the original does for actors it does not steer.
pub(crate) mod fire_controller;
pub(crate) mod fishing;
pub(crate) mod footsteps;
pub(crate) mod shows;
use asset_cache::{
    character::{AnimatedCharacter, CharacterError, HumeHead, LocalPose, Locomotion},
    original_armory::{Armament, Stance},
    original_states::{Act, Reaction},
};
use engine::mesh::MeshData;
pub use fishing::FishPose;
use world_core::appearance::{Appearance, Look, PresentationCapabilities};

#[derive(Clone)]
pub struct Playback {
    character: std::sync::Arc<AnimatedCharacter>,
    semantic_cache: std::cell::RefCell<SemanticCache>,
    canonical: std::sync::Arc<AnimatedCharacter>,
    registry: std::sync::Arc<asset_cache::avatar::Registry>,
    appearance: Appearance,
    head: HumeHead,
    state: Locomotion,
    frame: f32,
    pose: Option<LocalPose>,
    transition: Option<(LocalPose, f32)>,
    body: Option<Body>,
    snap_body: bool,
    gesture: Option<(asset_cache::character::Gesture, f32)>,
    dialogue: bool,
    snap_dialogue: bool,
    /// Measured locomotion rate; `None` keeps the run loop at speed 1.
    meter: Option<RateMeter>,
    /// re880: the actor's walk and run speed over the original's (the
    /// player's Gameplay movement rate; 1 for everyone else).
    stride_scale: f32,
    /// The body steps away from or beside a target it keeps facing (the
    /// player's lock-on and engaged movement): the back or side step loop
    /// plays. Never `Forward`.
    step_side: Option<world_core::collision::StepSide>,
    /// Weapon/engagement presentation of bodies with an original armory;
    /// `None` for every other body (their presentation is unchanged).
    armed: Option<Armed>,
    action_generation: u64,
    action_holds: u32,
    /// Creation face, hair and size. A look whose head is the appearance's
    /// own presents the body exactly as before; another head is swapped in
    /// from the registry's head cache.
    look: Look,
    /// Whether the registry's Hume male presentation is built over this
    /// world's canonical Hume male body (checked once per registry).
    hume_presented: bool,
    /// Stage S3n: the original layer stack of an original-clip body
    /// (SPEC-motion-blend §1). Authored-calibration bodies never create
    /// one; their 0.18 s transition is unchanged.
    layers: Option<asset_cache::original_blend::Stack<Layer>>,
    /// Original-clip Strike: ticks since the swing started (it plays its
    /// routine's D plus blend-out) and the world strike input it follows.
    strike: Option<f32>,
    strike_input: Option<u16>,
    /// A two-hand round's swings (ENGINE-AUTHORED, [`crate::fist_pair`]),
    /// in place of `strike`; the world's hands per round; and the routine
    /// tick of each bank swing's contact (its routine's result hand-off).
    pair: Option<crate::fist_pair::Pair>,
    strike_hands: u16,
    swing_contacts: [Option<f32>; 3],
    /// Op 0x75 weapon mesh visibility (main, sub, ranged).
    shown: asset_cache::original_blend::Shown,
    /// Explicitly admitted per-instance visibility; absent by default.
    weapon_visibility: Option<WeaponInstanceVisibility>,
    /// The newest layer's own pose while layers crossfade: the ranged item
    /// is posed by the routine playing, not by the crossfade (its bone
    /// scale is its visibility; a mix with an untracked bind placement
    /// would show it at the feet).
    newest_pose: Option<LocalPose>,
    /// Stage S3o: the body-state routine playing (rest, death, cast,
    /// release) on a body whose armory caches them; `None` otherwise.
    act: Option<ActClock>,
    /// Stage S3o: the world's casting state last given.
    cast: CastPhase,
    cast_host_age: Option<f32>,
    /// Stage S4b: the engine cast motion cache, the family the world's
    /// spell asks for, and the applied override (body address, family,
    /// this body's states with that family's cast and release routines).
    cast_motions: Option<std::sync::Arc<asset_cache::original_cast::CastMotions>>,
    cast_family: Option<asset_cache::original_cast::Family>,
    /// A companion's cast as last seen ([`Self::follow_cast`]).
    companion_cast: OtherCast,
    cast_states: Option<(
        usize,
        asset_cache::original_cast::Family,
        std::sync::Arc<asset_cache::original_states::States>,
    )>,
    /// re714: the action clip cache (`FFXI_ACTION_MOTIONS`), the op 0x05
    /// clip an owned action is playing on this body, and the clips of it and
    /// of the layers still retiring (by serial).
    action_motions: Option<std::sync::Arc<asset_cache::action_motions::ActionMotions>>,
    motion: Option<MotionClock>,
    motion_clips: Vec<(u64, [formats::motion::Motion; 2])>,
    motion_serial: u64,
    /// Stage S3o: the hit reaction overlay playing.
    reaction: Option<ReactionClock>,
    native_reaction: Option<NativeReactions>,
    action_tick: u64,
    action_scene: Option<u64>,
    /// Stage S3q: the emote whose routine sounds are being played and the
    /// first routine tick not yet fired.
    emote_cue: Option<(world_core::emote::Kind, u16)>,
    /// Stage S3q: emote waves fired since the last
    /// [`Playback::drain_emote_sounds`]; Stage S3s: with the ticks an op
    /// 0x1e lets the sound play before stopping it.
    emote_sounds: Vec<(u32, Option<u16>)>,
    /// Stage S3u: the routine emote shown (its world time), for its
    /// effects; `None` when none is shown.
    emote_shown: Option<world_core::emote::Active>,
    /// Stage S3v: the shown routine's particle simulation (advanced as its
    /// effects are shown) and the waves its sound particles fired.
    emote_particles: std::cell::RefCell<Option<EmoteParticles>>,
    /// Stage S4b: the level-change visual playing (up, ticks since it
    /// started): the particles of an owned job-emote routine
    /// ([`LEVEL_UP_EFFECT`] / [`LEVEL_DOWN_EFFECT`]) without its motion.
    level_fx: Option<(bool, f32)>,
    /// Gate S4a: the items the drawn character is dressed in through the
    /// registry's wardrobe, with the undressed character (`None`: the
    /// character is drawn as its registry presents it).
    dressed: Option<(Equipped, std::sync::Arc<AnimatedCharacter>)>,
    /// Items whose dressing failed (not retried until they change).
    dress_failed: Option<Equipped>,
    /// Gate E2: an event routine (ops 0x5B/0x66) playing over the pose,
    /// with its ticks since it started.
    event_controllers: asset_cache::original_emote::event_motion::BodyControllers,
    event_service: Option<(u64, f32)>,
    event_controls: Option<(u64, u32)>,
    /// An event plays a cast release on the body ([`Self::set_event_release`]).
    event_release: bool,
    event: Option<(
        std::sync::Arc<asset_cache::original_emote::EventRoutine>,
        f32,
    )>,
    /// re688: the field blink timers (seeded by the actor id) and their
    /// clock in ticks, the event clock's face motions while an event poses
    /// the body, and the face layers the last update applied.
    face_field: engine::face::Face,
    face_clock: f32,
    face_event: Option<engine::face::FaceFrame>,
    face_layers: Vec<([u8; 4], f32, f32)>,
    /// re699: the field face timers run this frame even though the body is
    /// held (a field conversation pauses bodies, not faces).
    face_awake: bool,
    /// re882: the fishing routine shown, the cache and the rod.
    fishing: fishing::FishingBody,
    footfalls: footsteps::Footfalls,
    /// The feet model worn (0: the body's own).
    feet_model: u16,
    /// The ground sit and the rider's clips (`asset_cache::body_shows`).
    shows: shows::ShowBody,
}

/// re689: the face clips a body draws: the registry's baked sidecar
/// (`face.clips` beside the avatar registry, the packaged source) when it
/// carries one, else the owned install's ([`face_bank`], development only).
fn face_source(
    registry: &asset_cache::avatar::Registry,
) -> Option<&asset_cache::original_face::FaceBank> {
    match registry.faces() {
        Some(baked) => Some(baked),
        None => face_bank(),
    }
}

/// re688: every race's face clips from the owned install
/// (`FFXI_DATA_DIR`), read once; `None` without it or when it fails.
/// re689: only a registry without baked face clips falls back to it.
fn face_bank() -> Option<&'static asset_cache::original_face::FaceBank> {
    static BANK: std::sync::OnceLock<Option<asset_cache::original_face::FaceBank>> =
        std::sync::OnceLock::new();
    BANK.get_or_init(|| {
        let root = std::env::var_os("FFXI_DATA_DIR")?;
        asset_cache::original_face::FaceBank::load(std::path::Path::new(&root))
            .map_err(|error| log::warn!("face clips: {error}"))
            .ok()
    })
    .as_ref()
}

type SemanticPoints = (
    [u8; 32],
    std::sync::Arc<Vec<asset_cache::original_emote_particle::Point>>,
);
#[derive(Clone, Default)]
struct SemanticCache {
    character: std::sync::Weak<AnimatedCharacter>,
    result: Option<SemanticPoints>,
}
impl SemanticCache {
    fn bind(
        &mut self,
        character: &std::sync::Arc<AnimatedCharacter>,
        find: impl FnOnce([u8; 32]) -> Option<std::sync::Arc<asset_cache::pc_semantics::Sidecar>>,
    ) -> Option<SemanticPoints> {
        if self
            .character
            .upgrade()
            .is_some_and(|prior| std::sync::Arc::ptr_eq(&prior, character))
        {
            return self.result.clone();
        }
        let identity = character.semantic_rig_identity();
        self.result = find(identity).and_then(|bank| {
            bank.points_for(character)
                .ok()
                .map(|points| (identity, std::sync::Arc::new(points.to_vec())))
        });
        self.character = std::sync::Arc::downgrade(character);
        self.result.clone()
    }
}

/// Equipped items in drawn-slot order (head, body, hands, legs, feet,
/// main, sub, ranged).
pub use asset_cache::original_outfit::Equipped;

/// Stage S4b: the engine-authored level-up visual: the Paladin job emote's
/// owned particle effects (glow billboards, the `dsc1` ring, the `kr01`
/// sparkle stream; SPEC-effects §10.1) played around the player without the
/// emote's motion or props, with the level-up jingle. No owned level-up
/// visual exists (SPEC-presentation-3 §3); this is the engine's choice.
pub const LEVEL_UP_EFFECT: world_core::emote::Kind = world_core::emote::Kind::JobPaladin;
/// Stage S4b: the level-down visual: the Dark Knight job emote's particles
/// (bat sprites, rising ground rings).
pub const LEVEL_DOWN_EFFECT: world_core::emote::Kind = world_core::emote::Kind::JobDarkKnight;
/// Stage S4b: the level visual's span when its routine gives no length.
const LEVEL_FX_TICKS: f32 = 300.;

/// Stage S3v: one routine emote's running particles.
#[derive(Clone, Debug)]
struct EmoteParticles {
    kind: world_core::emote::Kind,
    simulation: asset_cache::original_emote_particle::Simulation,
}

/// Stage S3u: what a routine emote's effects show at the current tick: the
/// actor's opacity (op 0x29) and every live prop (model index, placement in
/// the actor's engine frame, tint). Stage S3v: and every live particle,
/// its matrix the placement in the actor's engine frame (a camera-facing
/// particle keeps only its position from it).
#[derive(Clone, Debug, PartialEq)]
pub struct EmoteShow {
    pub alpha: f32,
    pub props: Vec<(usize, glam::Mat4, [f32; 4])>,
    pub particles: Vec<asset_cache::original_emote_particle::Draw>,
    /// The point lights of the emote's light particles with their
    /// generators' names, in the actor's engine frame (as the draws).
    pub lights: Vec<([u8; 4], asset_cache::original_emote_particle::ParticleLight)>,
}

/// Stage S3w: the zone around an actor playing a routine emote, for its
/// particles: the zone light (light colour + ambient, the brighter set;
/// [`asset_cache::original_emote_particle::zone_light`]) and a read-only
/// segment query of the zone collision in engine coordinates (first hit
/// point). Both `None` without a zone.
#[derive(Clone, Copy, Default)]
pub struct EmoteZone<'a> {
    pub light: Option<[f32; 3]>,
    pub ground: Option<&'a dyn Fn(glam::Vec3, glam::Vec3) -> Option<glam::Vec3>>,
    /// The frame's camera and day in the action source space (camera
    /// distances and day curves of the emote's particles).
    pub view: Option<asset_cache::original_emote_particle::ops_j::PathView>,
}

/// Stage S3o: the world's casting state as the presentation sees it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CastPhase {
    #[default]
    Idle,
    /// A spell is being cast.
    Casting,
    /// The last cast finished (resolved, hit, healed or fizzled).
    Released,
    /// The last cast was interrupted.
    Interrupted,
}

/// The songs, ninjutsu, Blue Magic and Geomancy, which the world casts apart
/// from the other spells: the last one seen, so that the body plays its release when it
/// completes (ENGINE: a cast seen within [`Self::DONE`] ticks of its end
/// completed, another was interrupted).
#[derive(Clone, Copy, Debug, Default)]
pub struct OtherCast {
    /// Its retail id, the ticks it had left and when that was seen.
    last: Option<(u16, u16, u64)>,
}
impl OtherCast {
    pub const DONE: u16 = 20;
    /// How long its outcome is told, in ticks.
    const TOLD: u64 = 120;
    /// The phase and retail id to show at tick `now`, with `cast` the
    /// (id, ticks left) of the cast under way; `None`: none of its own.
    pub fn show(&mut self, cast: Option<(u16, u16)>, now: u64) -> Option<(CastPhase, u16)> {
        if let Some((id, left)) = cast {
            self.last = Some((id, left, now));
            return Some((CastPhase::Casting, id));
        }
        let (id, left, seen) = self.last?;
        if now.saturating_sub(seen) > Self::TOLD {
            self.last = None;
            return None;
        }
        let phase = if left <= Self::DONE {
            CastPhase::Released
        } else {
            CastPhase::Interrupted
        };
        Some((phase, id))
    }
}

#[cfg(test)]
#[test]
fn a_song_is_cast_and_released() {
    let mut song = OtherCast::default();
    assert_eq!(song.show(None, 5), None);
    assert_eq!(
        song.show(Some((394, 240)), 10),
        Some((CastPhase::Casting, 394))
    );
    // Stopped halfway, or sung to its end.
    assert_eq!(song.show(None, 11), Some((CastPhase::Interrupted, 394)));
    song.show(Some((394, 2)), 20);
    assert_eq!(song.show(None, 23), Some((CastPhase::Released, 394)));
    assert_eq!(song.show(None, 141), None);
}

/// A body-state routine's clock: routine time in ticks and the step this
/// layer plays (a retiring layer keeps its own step).
#[derive(Clone, Copy, Debug, PartialEq)]
struct ActClock {
    act: Act,
    step: usize,
    ticks: f32,
}
impl ActClock {
    fn new(act: Act) -> Self {
        Self {
            act,
            step: 0,
            ticks: 0.,
        }
    }
}

/// re714: an owned action's op 0x05 clip on the body: its serial (a new
/// request is a new layer), its step (D, blend words, loops) and the ticks
/// since it started.
#[derive(Clone, Copy, Debug, PartialEq)]
struct MotionClock {
    serial: u64,
    step: asset_cache::original_states::Step,
    ticks: f32,
    /// The clip places a dual wielder's two weapons itself
    /// (`AnimatedCharacter::holds_off_hand`), a thrown one included.
    places: bool,
}
impl MotionClock {
    /// One-shots end once their loops have played (SPEC-motion-blend §1.4:
    /// the layer freezes on its last frame, then the body returns).
    fn finished(&self) -> bool {
        self.ticks >= f32::from(self.step.duration()) * f32::from(self.step.loops().max(1))
    }
    /// The fraction of the clip cycle at the clock (held at 1 once played).
    fn fraction(&self) -> f32 {
        let d = f32::from(self.step.duration().max(1));
        if self.finished() {
            1.
        } else {
            (self.ticks.max(0.) % d) / d
        }
    }
}

/// A hit reaction overlay's clock (ticks since it started).
#[derive(Clone, Copy, Debug, PartialEq)]
struct ReactionClock {
    reaction: Reaction,
    front: bool,
    ticks: f32,
}

/// Every layer captures the recipient's selected bank; equipment changes do
/// not rebind an older reaction. The full model remains owned by Playback.
#[derive(Clone)]
struct NativeBank {
    class: Option<u8>,
    // Keep the selected resource alive until its controller is serviced or
    // its actor/model retires; a bare pointer could otherwise be reused.
    model: Option<std::sync::Arc<AnimatedCharacter>>,
}
impl std::fmt::Debug for NativeBank {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NativeBank")
            .field("class", &self.class)
            .field("model", &self.model.as_ref().map(std::sync::Arc::as_ptr))
            .finish()
    }
}
impl PartialEq for NativeBank {
    fn eq(&self, other: &Self) -> bool {
        self.class == other.class
            && match (&self.model, &other.model) {
                (Some(a), Some(b)) => std::sync::Arc::ptr_eq(a, b),
                (None, None) => true,
                _ => false,
            }
    }
}
#[derive(Clone, Debug, PartialEq)]
struct NativeReactions {
    slot: asset_cache::action_effects::reactions::Slot<NativeBank>,
    at: u64,
}
impl NativeReactions {
    /// Explicit host reconstruction policy: one eligible update per saved
    ///60Hz tick, matching the existing fixed-phase adapter. This does not
    /// recover native variable-update or durable moving-bone history.
    fn advance_to(&mut self, tick: u64) -> Result<(), String> {
        let delta = tick
            .checked_sub(self.at)
            .ok_or("late native reaction history is unavailable")?;
        if delta > 8192 {
            return Err("native reaction fixed60 reconstruction bound exceeded".into());
        }
        let mut next = self.clone();
        for _ in 0..delta {
            next.slot.advance(1.)?;
        }
        next.at = tick;
        *self = next;
        Ok(())
    }
}

/// Sampling inputs of one original layer: each keeps its own clocks while
/// it retires (SPEC-motion-blend §1.1).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Layer {
    state: Locomotion,
    frame: f32,
    speed: f32,
    armed: Option<ArmedLayer>,
    act: Option<ActClock>,
    motion: Option<MotionClock>,
}
#[derive(Clone, Copy, Debug, PartialEq)]
struct ArmedLayer {
    armament: Armament,
    stance: Stance,
    battle: f32,
    shot: Option<ShotClock>,
}
impl Layer {
    /// Advance the layer's continuous clocks only (no stage changes).
    fn advance(&mut self, character: &AnimatedCharacter, ticks: f32) {
        if let Ok(end) = character.period(self.state) {
            self.frame = if self.state == Locomotion::Downed {
                (self.frame + ticks).min(end)
            } else {
                (self.frame + ticks * self.speed).rem_euclid(end)
            };
        }
        if let Some(a) = &mut self.armed {
            match &mut a.stance {
                Stance::Drawing(t) | Stance::Stowing(t) => *t += ticks,
                Stance::Engaged => {
                    if let Ok(period) = character.battle_ticks(a.armament) {
                        a.battle = (a.battle + ticks).rem_euclid(period);
                    }
                }
                Stance::Sheathed => (),
            }
            if let Some(shot) = &mut a.shot {
                shot.ticks += ticks;
            }
        }
        if let Some(a) = &mut self.act {
            a.ticks += ticks;
        }
        if let Some(m) = &mut self.motion {
            m.ticks += ticks;
        }
    }
}
fn locomotion(state: Locomotion) -> bool {
    matches!(
        state,
        Locomotion::Idle
            | Locomotion::Walk
            | Locomotion::Run
            | Locomotion::Back
            | Locomotion::Left
            | Locomotion::Right
    )
}

/// Selected weapon presentation and engagement stance of an armory body.
#[derive(Clone, Debug, PartialEq)]
struct Armed {
    /// Main, sub and ranged items.
    items: [Option<world_core::inventory::Item>; 3],
    armament: Armament,
    /// Real weapon models drawn for the main item; empty keeps the authored
    /// prop.
    models: Vec<(u8, u16)>,
    /// Real sub-hand (shield) and ranged models, drawn apart from the main.
    sidearms: Vec<(u8, u16)>,
    engaged: bool,
    stance: Stance,
    /// Battle stance clock in source ticks.
    battle: f32,
    /// Swing of the current strike and of the next one (rotating over the
    /// bank's swing routines).
    swing: u8,
    next_swing: u8,
    /// Stage S3l: the ranged routine playing (`None` when no shot is).
    shot: Option<ShotClock>,
    /// Hook sounds fired since the last [`Playback::drain_sounds`].
    sounds: Vec<((u8, u16), [u8; 4])>,
}

/// A ranged shot's routine clock: ticks since `lc##` (aim) or since the
/// finish (release; `ls##` starts [`RELEASE_DELAY`] ticks later), and the
/// ranged model playing it.
#[derive(Clone, Copy, Debug, PartialEq)]
struct ShotClock {
    model: (u8, u16),
    class: u8,
    phase: ShotPhase,
    ticks: f32,
}
use asset_cache::original_ranged::{Phase as ShotPhase, Shot, RELEASE_DELAY};
impl ShotClock {
    /// Routine time (release: since `ls##`).
    fn routine_ticks(&self) -> f32 {
        match self.phase {
            ShotPhase::Aim => self.ticks,
            ShotPhase::Release => (self.ticks - RELEASE_DELAY).max(0.),
        }
    }
    fn shot(&self) -> Shot {
        Shot {
            class: self.class,
            phase: self.phase,
            ticks: self.routine_ticks(),
        }
    }
}

/// Real original weapon models of an item, from the closed authored weapon
/// bindings only. Items without one keep their authored prop.
pub fn bound_models(item: world_core::inventory::Item) -> Vec<(u8, u16)> {
    asset_cache::original_weapon::artifact_weapon_models(item).map_or_else(Vec::new, |m| {
        std::iter::once((6, m.main))
            .chain(m.paired.map(|p| (7, p)))
            .collect()
    })
}

/// Development only (Gate S4c): armor outfits for `FFXI_DEBUG_WARDROBE`,
/// `;`-separated, each five comma-separated item IDs (head, body, hands,
/// legs, feet; `-` keeps the slot empty). The drawn armor cycles through
/// them; presentation only (the authority's inventory is unchanged). Every
/// item must fit its slot.
pub fn debug_armor(spec: &str) -> Result<Vec<[Option<world_core::inventory::Item>; 5]>, String> {
    use world_core::{inventory::Item, item_models::ARMOR, loadout};
    let mut outfits = Vec::new();
    for outfit in spec.split(';').filter(|o| !o.trim().is_empty()) {
        let cells: Vec<_> = outfit.split(',').map(str::trim).collect();
        let [_, _, _, _, _] = cells[..] else {
            return Err(format!("debug wardrobe outfit needs five cells: {outfit}"));
        };
        let mut items = [None; 5];
        for (i, cell) in cells.iter().enumerate() {
            if *cell == "-" {
                continue;
            }
            let item = cell
                .parse::<u32>()
                .ok()
                .and_then(|id| Item::decode(id).ok())
                .ok_or_else(|| format!("unknown debug wardrobe item {cell}"))?;
            if !loadout::supports_slot(ARMOR[i], item) {
                return Err(format!("{item:?} does not fit {:?}", ARMOR[i]));
            }
            items[i] = Some(item);
        }
        outfits.push(items);
    }
    if outfits.is_empty() || outfits.len() > 64 {
        return Err("debug wardrobe needs 1-64 outfits".into());
    }
    Ok(outfits)
}

/// Gate S4a: the main item's models from the engine's item table (a
/// hand-to-hand model on both hands); none for a fallback item.
pub fn table_models(
    item: world_core::inventory::Item,
    body: world_core::appearance::BodyKey,
) -> Vec<(u8, u16)> {
    use world_core::item_models::{self, Visual};
    let Visual::Model(main) = item_models::visual(item, world_core::loadout::Slot::Main, body)
    else {
        return Vec::new();
    };
    std::iter::once((6, main))
        .chain(item_models::paired(item, body).map(|m| (7, m)))
        .collect()
}

/// Gate S4a: the sub (unless a paired main holds that hand) and ranged
/// items' models from the engine's item table.
pub fn table_sidearms(
    main: Option<world_core::inventory::Item>,
    sub: Option<world_core::inventory::Item>,
    ranged: Option<world_core::inventory::Item>,
    body: world_core::appearance::BodyKey,
) -> Vec<(u8, u16)> {
    use world_core::{
        item_models::{self, Visual},
        loadout::Slot,
    };
    let paired = main.is_some_and(|m| item_models::paired(m, body).is_some());
    let mut out = Vec::new();
    if let (Some(item), false) = (sub, paired) {
        if let Visual::Model(m) = item_models::visual(item, Slot::Sub, body) {
            out.push((7, m));
        }
    }
    if let Some(item) = ranged {
        if let Visual::Model(m) = item_models::visual(item, Slot::Range, body) {
            out.push((8, m));
        }
    }
    out
}

/// Real original sub-hand and ranged models of the sub and ranged items,
/// from the closed authored bindings only: the authored ranged reward. No
/// shield or separate sub-hand weapon has a verified binding.
pub fn sidearm_models(
    _sub: Option<world_core::inventory::Item>,
    ranged: Option<world_core::inventory::Item>,
) -> Vec<(u8, u16)> {
    ranged
        .and_then(asset_cache::original_weapon::authored_ranged_model)
        .map(|m| (8, m))
        .into_iter()
        .collect()
}
/// Swing indices cycle with this period (a multiple of every bank's one to
/// three swings, so the rotation never skips).
const SWING_CYCLE: u8 = 6;

/// The original's default animation reference speed (units per second).
pub const REFERENCE_SPEED: f32 = 5.;
/// Below this rate the actor counts as standing.
pub const STILL_RATE: f32 = 0.0001;
/// At or below this rate the walk loop plays.
pub const WALK_RATE: f32 = 0.5;
/// Rates are held at or below this.
pub const MAX_RATE: f32 = 3.;
/// Each tick, a new measurement counts this much.
pub const RATE_SMOOTHING: f32 = 0.25;
/// Rate assumed when movement starts before any measurement: our authored
/// 4 units/s ground speed over the reference.
pub const START_RATE: f32 = 4. / REFERENCE_SPEED;
/// A frame displacement above this is a placement, not movement.
const TELEPORT: f32 = 5.;
/// re765: one measurement's bound (only the smoothed rate is held at
/// [`MAX_RATE`]).
const MAX_INSTANT: f32 = 4. * MAX_RATE;
/// re765: a drawn position unchanged this long (six host ticks) measures a
/// stop.
const HELD_SPAN: f32 = 0.1;

/// re880: a locomotion loop never plays faster than this. Up to it the
/// legs follow the ground exactly (playback = speed / the loop's natural
/// stride speed: the run's 5 units/s, the walk's third of that), which
/// covers the original's own speed-ups (+12 % and +25 % movement gear,
/// Bolter's Roll); beyond it the stride stretches (the feet glide a
/// little) instead of the legs blurring. 1.5 is the fastest the original
/// itself plays a locomotion loop (its walk band ends at 3r = 1.5 before
/// the run takes over) and about the cadence rise from a jog to a sprint,
/// past which a runner lengthens the stride rather than quickening it; at
/// the Gameplay page's 2x the legs cycle at 1.5x, not 2x.
pub const MAX_PLAYBACK: f32 = 1.5;

/// Loop and playback speed for locomotion rate `r` (spec rule): `None`
/// stands; up to 0.5 walks at 3r; faster runs at r; re880: each held at
/// [`MAX_PLAYBACK`].
pub fn gait(r: f32) -> Option<(Locomotion, f32)> {
    gait_at(r, 1.)
}

/// re880: [`gait`] for an actor whose walk and run are both `scale` times
/// the original's (the Gameplay page's movement speed): the walk/run split
/// moves with them, so a walk at 2x still plays the walk loop.
pub fn gait_at(r: f32, scale: f32) -> Option<(Locomotion, f32)> {
    let scale = if scale.is_finite() && scale > 0. {
        scale
    } else {
        1.
    };
    if !r.is_finite() || r <= STILL_RATE {
        None
    } else if r <= WALK_RATE * scale {
        Some((Locomotion::Walk, (3. * r).min(MAX_PLAYBACK)))
    } else {
        Some((Locomotion::Run, r.min(MAX_PLAYBACK)))
    }
}

/// The back step's loop and playback speed at locomotion rate `r`: the
/// back step clip when the body has it (`has_back`), playing at 1 at the
/// host's back-step speed; else (ENGINE-AUTHORED) the walk played
/// backwards at its own walk rate. Held at [`MAX_PLAYBACK`].
pub fn back_gait(r: f32, has_back: bool) -> (Locomotion, f32) {
    let r = if r.is_finite() { r.max(0.) } else { 0. };
    if has_back {
        let speed = r / world_core::collision::BACK_STEP_STRIDE;
        (Locomotion::Back, speed.min(MAX_PLAYBACK))
    } else {
        (Locomotion::Walk, -(3. * r).min(MAX_PLAYBACK))
    }
}

/// A side step's loop and playback speed at locomotion rate `r` (the
/// original client: the `mvl`/`mvr` loop takes the place of the walk or
/// run and plays at the speed the walk/run rule gives that rate, so 1 at the
/// run's speed and the side step's three quarters of it at 0.75). A body
/// without the side clips (`has_side` false: caches baked before them,
/// authored bodies) keeps the walk or run (ENGINE).
pub fn side_gait(r: f32, scale: f32, left: bool, has_side: bool) -> Option<(Locomotion, f32)> {
    let (state, speed) = gait_at(r, scale)?;
    Some(if has_side {
        (
            if left {
                Locomotion::Left
            } else {
                Locomotion::Right
            },
            speed,
        )
    } else {
        (state, speed)
    })
}

/// Measured locomotion rate from successive positions.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RateMeter {
    rate: f32,
    last: Option<glam::Vec3>,
    /// re765: seconds since the drawn position last changed. The host moves
    /// actors on its own 60 Hz ticks, so a frame may see no step or two; a
    /// measurement spans the frames since the last step.
    held: f32,
}
impl RateMeter {
    pub fn rate(&self) -> f32 {
        self.rate
    }
    /// Feed the actor's position after `dt` seconds. Horizontal distance
    /// over the reference distance for that time is the instant rate, which
    /// then counts 25 % per elapsed tick (frame-rate independent). A start
    /// from standing takes the measured or authored rate at once.
    pub fn observe(&mut self, position: glam::Vec3, moving: bool, dt: f32) {
        let last = self.last.replace(position);
        if !position.is_finite() {
            self.last = None;
            return;
        }
        if !moving {
            self.rate = 0.;
            self.held = 0.;
            return;
        }
        let Some(last) = last.filter(|l| l.is_finite()) else {
            self.rate = self.rate.max(START_RATE);
            self.held = 0.;
            return;
        };
        if !dt.is_finite() || dt <= 0. {
            return;
        }
        let moved = glam::Vec2::new(position.x - last.x, position.z - last.z).length();
        if moved > TELEPORT {
            self.held = 0.;
            return;
        }
        // re765: a frame between two host steps measures nothing; the next
        // step is measured over the whole span (a held position longer than
        // `HELD_SPAN` is a stop against a wall). One frame's figure is not
        // held at `MAX_RATE` (a 2x run stepping on alternate frames measures
        // 4, then 0): only the smoothed rate is.
        self.held += dt;
        if moved < STILL_RATE && self.held < HELD_SPAN {
            return;
        }
        let span = std::mem::take(&mut self.held);
        let instant = if moved < STILL_RATE {
            0.
        } else {
            (moved / (REFERENCE_SPEED * span)).min(MAX_INSTANT)
        };
        if self.rate <= STILL_RATE {
            self.rate = if instant > STILL_RATE {
                instant.min(MAX_RATE)
            } else {
                START_RATE
            };
            return;
        }
        let ticks = (span * 60.).min(20.);
        let k = 1. - (1. - RATE_SMOOTHING).powf(ticks);
        self.rate = (self.rate + (instant - self.rate) * k).min(MAX_RATE);
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Body {
    Ready,
    Rest,
    Downed,
}
#[derive(Clone)]
struct WeaponInstanceVisibility {
    manifest: asset_cache::original_armory::SelectedAssembly,
    assembly: asset_cache::action_effects::weapon_visibility::Assembly,
}
impl Playback {
    pub fn new(character: AnimatedCharacter) -> Self {
        Self::from_shared(std::sync::Arc::new(character))
    }
    /// Test-only setup for a registry's already admitted original body. All
    /// subsequent equipment, pose and event handling uses normal playback.
    #[cfg(test)]
    pub(crate) fn owned_fixture(
        character: std::sync::Arc<AnimatedCharacter>,
        registry: std::sync::Arc<asset_cache::avatar::Registry>,
        appearance: Appearance,
    ) -> Self {
        let mut playback = Self::from_shared(character);
        playback.registry = registry;
        playback.appearance = appearance;
        playback.look = appearance.implied_look();
        playback
    }
    /// re902: the character select's body for `appearance` wearing `look`'s
    /// head, straight from the registry (no world is loaded there, so no
    /// world body): the body's original-clip presentation when the registry
    /// carries one, else its registered original body, with the look's head
    /// swapped in from the head cache as the field does
    /// ([`Self::select_presentation`]). Dress and arm it with
    /// [`Self::dress`] and [`Self::set_equipment`] as the field does.
    pub fn lobby(
        registry: std::sync::Arc<asset_cache::avatar::Registry>,
        appearance: Appearance,
        look: Look,
    ) -> Result<Self, String> {
        let appearance = appearance.body().appearance(look);
        if !registry.supports_look(appearance, look) {
            return Err("This character's face is unavailable in this world.".into());
        }
        // The head the body is built on: Hume male on its Default head.
        let built = if appearance.is_legacy() {
            Appearance::Default
        } else {
            appearance
        };
        let base = match registry.presentation(appearance.body()) {
            Some(presented) => presented,
            None => registry.character(built)?,
        };
        let character = if look.same_head(built.implied_look()) {
            base
        } else {
            std::sync::Arc::new(registry.present(&base, appearance, look)?)
        };
        let mut playback = Self::from_shared(character);
        playback.registry = registry;
        playback.appearance = appearance;
        playback.look = look;
        Ok(playback)
    }
    fn from_shared(character: std::sync::Arc<AnimatedCharacter>) -> Self {
        Self {
            semantic_cache: Default::default(),
            canonical: character.clone(),
            character,
            registry: std::sync::Arc::new(asset_cache::avatar::Registry::default()),
            appearance: Appearance::Default,
            head: HumeHead::Default,
            state: Locomotion::Idle,
            frame: 0.,
            gesture: None,
            pose: None,
            transition: None,
            body: None,
            snap_body: false,
            dialogue: false,
            snap_dialogue: false,
            meter: None,
            stride_scale: 1.,
            step_side: None,
            armed: None,
            action_generation: crate::effects::fresh_actor_generation(),
            action_holds: 0,
            look: Appearance::Default.implied_look(),
            hume_presented: false,
            layers: None,
            strike: None,
            strike_input: None,
            pair: None,
            strike_hands: 1,
            swing_contacts: [None; 3],
            shown: asset_cache::original_blend::Shown::after_locomotion(),
            weapon_visibility: None,
            newest_pose: None,
            act: None,
            cast: CastPhase::Idle,
            cast_host_age: None,
            cast_motions: None,
            cast_family: None,
            cast_states: None,
            companion_cast: OtherCast::default(),
            action_motions: None,
            motion: None,
            motion_clips: Vec::new(),
            motion_serial: 0,
            reaction: None,
            native_reaction: None,
            action_tick: 0,
            action_scene: None,
            emote_cue: None,
            emote_sounds: Vec::new(),
            emote_shown: None,
            emote_particles: Default::default(),
            level_fx: None,
            dressed: None,
            dress_failed: None,
            event_controllers: Default::default(),
            event_service: None,
            event_controls: None,
            event_release: false,
            event: None,
            face_field: engine::face::Face::new(0),
            face_clock: 0.,
            face_event: None,
            face_layers: Vec::new(),
            face_awake: false,
            fishing: Default::default(),
            footfalls: Default::default(),
            feet_model: 0,
            shows: Default::default(),
        }
    }
    pub fn with_registry(
        character: AnimatedCharacter,
        registry: std::sync::Arc<asset_cache::avatar::Registry>,
    ) -> Result<Self, String> {
        registry.descriptors(&character)?;
        let mut playback = Self::new(character);
        playback.hume_presented = hume_presented(&registry, &playback.canonical);
        log_presentations(&registry, playback.hume_presented);
        playback.registry = registry;
        Ok(playback)
    }
    pub fn capabilities(&self, scene: u64) -> Result<PresentationCapabilities, String> {
        self.registry.capabilities(scene, &self.canonical)
    }
    pub fn install_registry(
        &mut self,
        registry: std::sync::Arc<asset_cache::avatar::Registry>,
    ) -> Result<(), String> {
        registry.descriptors(&self.canonical)?;
        self.hume_presented = hume_presented(&registry, &self.canonical);
        log_presentations(&registry, self.hume_presented);
        self.registry = registry;
        Ok(())
    }
    /// The original-clip presentation that draws `appearance`'s own head,
    /// when the registry carries one for its body; `None` keeps the frozen
    /// body's authored presentation (descriptors and receipts are the same
    /// either way). Hume male Alternate is its presentation wearing the
    /// Face 7 A head from the head cache.
    fn presentation(&self, appearance: Appearance) -> Option<std::sync::Arc<AnimatedCharacter>> {
        let body = appearance.body();
        if body == world_core::appearance::BodyKey::HumeMale && !self.hume_presented {
            return None;
        }
        let presented = self.registry.presentation(body)?;
        if appearance == Appearance::Alternate {
            let look = appearance.implied_look();
            return self
                .registry
                .present(&presented, appearance, look)
                .ok()
                .map(std::sync::Arc::new);
        }
        Some(presented)
    }
    /// The plain body of an appearance and the surface head it is drawn
    /// with: its presentation when available, else the frozen body.
    fn plain(
        &self,
        appearance: Appearance,
    ) -> Result<(std::sync::Arc<AnimatedCharacter>, HumeHead), String> {
        if let Some(presented) = self.presentation(appearance) {
            return Ok((presented, HumeHead::Default));
        }
        Ok(if appearance.is_legacy() {
            let head = if appearance == Appearance::Alternate {
                HumeHead::Alternate
            } else {
                HumeHead::Default
            };
            (self.canonical.clone(), head)
        } else {
            (self.registry.character(appearance)?, HumeHead::Default)
        })
    }
    /// The player race whose bone tree a creature stands on, if any (an
    /// alter ego's own model is built on its race's skeleton).
    pub fn race_of(
        &self,
        rig: &asset_cache::creature::Creature,
    ) -> Option<formats::pc_tables::LookRace> {
        world_core::appearance::BodyKey::ALL
            .into_iter()
            .find(|body| {
                let pair = world_core::appearance::AppearancePair {
                    body: *body,
                    head: world_core::appearance::HeadKey::Default,
                };
                let body = self
                    .registry
                    .presentation(*body)
                    .or_else(|| self.registry.character(pair.appearance().ok()?).ok());
                body.is_some_and(|b| rig.stands_on(&b))
            })
            .map(look_race)
    }
    /// The legs and upper-body clips `race` plays for an action's op 0x05
    /// request (the action's own file, then the race's movement files).
    pub fn race_action_clips(
        &self,
        race: formats::pc_tables::LookRace,
        file: u32,
        request: &asset_cache::action_effects::scheduler::MotionRequest,
    ) -> Option<[formats::motion::Motion; 2]> {
        let lookup = asset_cache::action_motions::Lookup {
            file,
            ..Default::default()
        };
        self.action_motions
            .as_ref()?
            .race(race)?
            .parts(lookup, request.family())
            .map(|parts| parts.map(Clone::clone))
    }
    /// Gate N1: an NPC body (presentation only, no player receipts) on its
    /// body's own head draws the registry's original-clip presentation of
    /// that body when the registry carries one, even where that
    /// presentation does not present this world's frozen body. Without this
    /// a Hume male on the frozen body's implied head (face 6 / hair B, or
    /// face 6 / hair A for Alternate) kept the frozen legacy body, which has
    /// no wardrobe: `select_presentation` returns early for the look the
    /// playback already has, and `presentation` is gated on the frozen body.
    /// Returns whether the drawn character changed.
    pub fn present_npc_head(&mut self) -> Result<bool, String> {
        if self.character.is_original() || !self.look.same_head(self.appearance.implied_look()) {
            return Ok(false);
        }
        let Some(presented) = self.registry.presentation(self.appearance.body()) else {
            return Ok(false);
        };
        let character = if self.appearance == Appearance::Alternate {
            std::sync::Arc::new(self.registry.present(
                &presented,
                self.appearance,
                self.appearance.implied_look(),
            )?)
        } else {
            presented
        };
        self.character = character;
        self.weapon_visibility = None;
        self.dressed = None;
        self.dress_failed = None;
        self.head = HumeHead::Default;
        self.armed = None;
        self.layers = None;
        self.newest_pose = None;
        Ok(true)
    }
    /// The body the registry's head cache swaps heads on (built on the
    /// appearance's own head; Hume male on its Default head).
    fn head_base(
        &self,
        appearance: Appearance,
    ) -> Result<std::sync::Arc<AnimatedCharacter>, String> {
        let built = if appearance.is_legacy() {
            Appearance::Default
        } else {
            appearance
        };
        Ok(self.plain(built)?.0)
    }
    /// Whether this player body is drawn through an original-clip
    /// presentation of a calibrated body.
    pub fn presented(&self) -> bool {
        self.character.is_original() && !self.appearance.requires_original_wardrobe()
    }
    pub fn appearance(&self) -> Appearance {
        self.appearance
    }
    /// The gesture presented (Stage S3p route checks).
    pub fn gesture(&self) -> Option<asset_cache::character::Gesture> {
        self.gesture.map(|g| g.0)
    }
    /// The locomotion state presented.
    pub fn locomotion(&self) -> Locomotion {
        self.state
    }
    /// Select a complete player rig while retaining the world's canonical NPC rig.
    /// Creation previews can reset pose; legacy head changes retain their pose.
    pub fn select_appearance(&mut self, appearance: Appearance) -> Result<bool, String> {
        if self.appearance == appearance {
            return Ok(false);
        }
        if !self
            .registry
            .descriptors(&self.canonical)?
            .iter()
            .any(|d| d.appearance() == appearance)
        {
            return Err("This character body is unavailable in this world.".into());
        }
        let presented = (
            self.presentation(self.appearance).is_some(),
            self.presentation(appearance).is_some(),
        );
        if self.appearance.is_legacy() && appearance.is_legacy() && presented == (true, true) {
            // Both Hume male heads presented: swap the drawn body in place,
            // keeping pose, gesture and stance as the legacy head swap does.
            let (character, head) = self.plain(appearance)?;
            self.character = character;
            self.weapon_visibility = None;
            self.dressed = None;
            self.head = head;
            self.appearance = appearance;
            self.look = appearance.implied_look().with_size(self.look.size());
        } else if self.appearance.is_legacy()
            && appearance.is_legacy()
            && presented == (false, false)
        {
            self.set_head(if appearance == Appearance::Alternate {
                HumeHead::Alternate
            } else {
                HumeHead::Default
            })
            .map_err(|e| e.to_string())?;
        } else {
            let (character, head) = self.plain(appearance)?;
            let mut next = Self::from_shared(character);
            next.canonical = self.canonical.clone();
            next.registry = self.registry.clone();
            next.hume_presented = self.hume_presented;
            next.appearance = appearance;
            next.look = appearance.implied_look();
            if head == HumeHead::Alternate {
                next.set_head(HumeHead::Alternate)
                    .map_err(|e| e.to_string())?;
            }
            *self = next;
        }
        self.weapon_visibility = None;
        Ok(true)
    }
    pub fn look(&self) -> Look {
        self.look
    }
    /// Bodies whose every creation head this world can present.
    pub fn head_bodies(&self) -> Vec<world_core::appearance::BodyKey> {
        self.registry.head_bodies()
    }
    /// Select a body and look. The pose, gesture and stance survive a head
    /// or size change on the same body; a body change behaves as
    /// [`Self::select_appearance`].
    pub fn select_presentation(
        &mut self,
        appearance: Appearance,
        look: Look,
    ) -> Result<bool, String> {
        let appearance = appearance.body().appearance(look);
        if !self.registry.supports_look(appearance, look) {
            return Err("This character's face is unavailable in this world.".into());
        }
        if (self.appearance, self.look) == (appearance, look) {
            return Ok(false);
        }
        let swapped = !self.look.same_head(self.appearance.implied_look());
        if swapped && self.appearance.body() == appearance.body() {
            // Back to the plain body first, keeping pose and stance.
            let (character, head) = self.plain(self.appearance)?;
            self.character = character;
            self.weapon_visibility = None;
            self.dressed = None;
            self.head = head;
            self.look = self.appearance.implied_look().with_size(self.look.size());
        } else if swapped {
            // A different body starts fresh from its own plain presentation.
            self.look = self.appearance.implied_look();
        }
        self.select_appearance(appearance)?;
        if !look.same_head(appearance.implied_look()) {
            let base = self.head_base(appearance)?;
            self.character = std::sync::Arc::new(self.registry.present(&base, appearance, look)?);
            self.weapon_visibility = None;
            self.dressed = None;
            self.head = HumeHead::Default;
        }
        self.look = look;
        self.weapon_visibility = None;
        Ok(true)
    }
    pub fn character(&self) -> &AnimatedCharacter {
        &self.character
    }
    /// Exact selected-body semantic table, rebound only when its Arc changes.
    /// A missing or mismatched private sidecar remains unavailable.
    pub fn action_semantics(&self) -> Option<SemanticPoints> {
        self.semantic_cache
            .borrow_mut()
            .bind(&self.character, crate::npc_body::pc_semantic_bank)
    }
    pub fn npc(&self, head: HumeHead) -> Result<Self, CharacterError> {
        let mut next = Self::from_shared(self.canonical.clone());
        next.set_head(head)?;
        Ok(next)
    }
    pub fn supports_npc_head(&self, head: HumeHead) -> bool {
        self.canonical.supports_head(head)
    }
    pub fn mesh(&self) -> Result<MeshData, CharacterError> {
        let mut pose = self.current_pose()?;
        if let Some((routine, ticks)) = &self.event {
            pose = self.character.event_local(routine, &pose, *ticks)?;
        }
        pose = self
            .character
            .event_controllers_local(&self.event_controllers, &pose)?;
        if !self.face_layers.is_empty() {
            let layers: Vec<_> = self
                .face_layers
                .iter()
                .filter_map(|&(tag, ticks, weight)| Some((self.face_motion(tag)?, ticks, weight)))
                .collect();
            pose = self.character.face_local(&pose, &layers)?;
        }
        if let Some(armed) = &self.armed {
            return self
                .character
                .armed_mesh_from_local(&pose, self.gesture, armed.posed());
        }
        self.character.mesh_from_local(&pose, self.gesture)
    }
    /// Gate E2: play an event routine `ticks` into its run over the
    /// current pose (`None` stops it). Only original-clip bodies show it.
    pub fn set_event_motion(
        &mut self,
        motion: Option<(
            std::sync::Arc<asset_cache::original_emote::EventRoutine>,
            f32,
        )>,
    ) {
        self.event = motion;
    }
    pub(crate) fn event_motion_set(&self) -> bool {
        self.event.is_some()
    }
    pub(crate) fn event_provider_key(
        &self,
    ) -> Result<asset_cache::original_emote::event_motion::ActorKey, String> {
        let mut weapons = vec![];
        if let Some(armed) = &self.armed {
            weapons.extend_from_slice(&armed.models);
            weapons.extend_from_slice(&armed.sidearms);
        }
        asset_cache::original_emote::event_motion::ActorKey::selected(
            &self.character,
            self.appearance.body(),
            self.look(),
            self.dressed_items(),
            &weapons,
        )
    }
    pub(crate) fn install_event_body(
        &mut self,
        program: &asset_cache::original_emote::event_motion::Program,
        step: usize,
    ) -> Result<(), String> {
        if program.rig != self.character.semantic_rig_identity() {
            return Err("Event body program belongs to another actual rig".into());
        }
        self.event_controllers.install(program, step)
    }
    pub(crate) fn ordinary_event_state(
        &self,
    ) -> asset_cache::original_emote::event_motion::OrdinaryState {
        use asset_cache::original_emote::event_motion::OrdinaryState;
        // Explicit host normal-state policy, not reconstruction of unseen
        // client flags. A moving body must supply its actual retained meter.
        if !self.character.is_original()
            || !locomotion(self.state)
            // Play sets `Ready` every frame; only a resting or downed body
            // is out of the ordinary state.
            || self.body.is_some_and(|body| body != Body::Ready)
            || self.cast != CastPhase::Idle
            || self.act.is_some()
            || self.armed.as_ref().is_some_and(|armed| armed.engaged)
        {
            return OrdinaryState::Unsupported;
        }
        match (self.state, self.meter) {
            (_, Some(meter)) => OrdinaryState::Normal {
                speed: meter.rate(),
            },
            (Locomotion::Idle, None) => OrdinaryState::Normal { speed: 0. },
            _ => OrdinaryState::Unsupported,
        }
    }
    pub(crate) fn install_event_ordinary(
        &mut self,
        family: &asset_cache::original_emote::event_motion::OrdinaryFamily,
        blend: f32,
    ) -> Result<(), String> {
        self.event_controllers.install_ordinary(family, blend)
    }
    pub(crate) fn service_event_body(&mut self, epoch: u64, tick: f32) -> Result<(), String> {
        if !tick.is_finite() || tick < 0. {
            return Err("Invalid event body clock".into());
        }
        let prior = self
            .event_service
            .filter(|(old, _)| *old == epoch)
            .map_or(tick, |(_, t)| t);
        let delta = tick - prior;
        if !(0. ..=4.).contains(&delta) {
            return Err("Event body clock skipped/regressed".into());
        }
        self.event_controllers.advance(delta)?;
        self.event_service = Some((epoch, tick));
        Ok(())
    }
    /// Named07/08 local-control ownership is separate from ordinary busy.
    pub(crate) fn set_event_controls(&mut self, epoch: u64, count: u32) {
        self.event_controls = Some((epoch, count));
    }
    pub(crate) fn event_controls(&self) -> Option<u32> {
        self.event_controls.map(|(_, count)| count)
    }
    pub(crate) fn clear_event_bodies(&mut self) {
        self.event = None;
        self.event_controllers = Default::default();
        self.event_service = None;
        self.event_controls = None;
        self.set_event_release(None, None);
    }
    pub(crate) fn has_event_bodies(&self) -> bool {
        self.event.is_some() || !self.event_controllers.is_empty()
    }
    /// Bones of the drawn skeleton.
    pub fn bone_count(&self) -> usize {
        self.character.bone_count()
    }
    /// The race of the selected body (also when it has no original skeleton).
    pub fn look_race(&self) -> formats::pc_tables::LookRace {
        look_race(self.appearance.body())
    }
    /// The source-space skeleton actually drawn by action-effect attachments.
    pub fn action_effect_pose(
        &self,
    ) -> Result<(formats::pc_tables::LookRace, Vec<glam::Mat4>, f32), CharacterError> {
        let bones = self.character.original_bone_frames(
            &self.current_pose()?,
            self.gesture,
            self.armed.as_ref().map(Armed::posed),
        )?;
        Ok((
            look_race(self.appearance.body()),
            bones,
            self.character
                .original_parameters()
                .map_or(1., |(scale, _, _)| scale),
        ))
    }
    /// Actual selected head and cached ranged metadata for actor hook dispatch.
    /// An absent equipped range model is not guessed to be a flute or singer.
    pub fn action_effect_resources(
        &self,
    ) -> (Option<u8>, asset_cache::action_effects::RangedEquipment) {
        use asset_cache::action_effects::RangedEquipment;
        let head = (self.character.is_original()
            && (self.look.same_head(self.appearance.implied_look())
                || self.registry.heads(self.appearance.body()).is_some()))
        .then_some(self.look.face_model() as u8);
        let ranged = match &self.armed {
            Some(a) if a.items[2].is_none() => RangedEquipment::Empty,
            Some(a) => a
                .sidearms
                .iter()
                .find_map(|m| self.character.armory()?.weapon(m.0, m.1)?.ranged_class())
                .map_or(RangedEquipment::Unknown, |c| {
                    RangedEquipment::Class(c as i8)
                }),
            None => RangedEquipment::Unknown,
        };
        (head, ranged)
    }
    pub fn action_range_item(&self) -> Option<Option<world_core::inventory::Item>> {
        self.armed.as_ref().map(|a| a.items[2])
    }
    pub fn action_generation(&self) -> u64 {
        self.action_generation
    }
    /// Gate normal stance replacement only. Pose clocks and world movement
    /// continue; explicit event/KO overrides remain a separate path.
    pub fn set_action_holds(&mut self, count: u32, forced: bool) {
        self.action_holds = if forced { 0 } else { count };
    }

    /// Main-hand item only (no sub or ranged item).
    #[cfg(test)]
    pub fn set_armament(&mut self, item: Option<world_core::inventory::Item>, engaged: bool) {
        self.set_equipment([item, None, None], engaged);
    }
    /// Select the presentation weapons (main, sub, ranged items) and
    /// engagement for a body with an original armory; other bodies ignore
    /// it. A main item with a bound real model plays its motion class; any
    /// other keeps the bare-handed bank (its authored prop follows the hand).
    /// A bound shield selects the shield movement; bound sub/ranged models
    /// are drawn as sidearms. Unbound sub/ranged items draw nothing.
    pub fn set_equipment(
        &mut self,
        items: [Option<world_core::inventory::Item>; 3],
        engaged: bool,
    ) {
        if self.armed.as_ref().is_some_and(|a| a.items != items) {
            // A replacement requires a new explicit assembly admission; never
            // carry a previous instance's hidden bytes into a new resource.
            self.weapon_visibility = None;
        }
        let Some(armory) = self.character.armory() else {
            self.armed = None;
            return;
        };
        let current = self.armed.get_or_insert(Armed {
            items: [None; 3],
            armament: Armament::UNARMED,
            models: Vec::new(),
            sidearms: Vec::new(),
            engaged: false,
            stance: Stance::Sheathed,
            battle: 0.,
            swing: 0,
            next_swing: 0,
            shot: None,
            sounds: Vec::new(),
        });
        current.engaged = engaged;
        if current.items == items {
            return;
        }
        current.items = items;
        // Gate S4a: with the body's wardrobe registered, the engine's item
        // table names the models (the wardrobe dressed them into the armory).
        let body = self.appearance.body();
        let table = self.registry.wardrobe(body).is_some();
        let models = match items[0] {
            Some(item) if table => table_models(item, body),
            Some(item) => bound_models(item),
            None => Vec::new(),
        };
        // A hand-to-hand weapon whose second hand the armory lacks shows its
        // first; a model the armory lacks shows nothing.
        let models = (0..=models.len())
            .rev()
            .map(|n| models[..n].to_vec())
            .find(|m| m.is_empty() || armory.armament(m).is_some())
            .unwrap_or_default();
        // Sidearms the armory lacks are dropped one by one.
        let sidearms = if table {
            table_sidearms(items[0], items[1], items[2], body)
        } else {
            sidearm_models(items[1], items[2])
        };
        let sidearms: Vec<_> = sidearms
            .into_iter()
            .filter(|m| armory.armament(&[*m]).is_some())
            .collect();
        let all: Vec<_> = models.iter().chain(&sidearms).copied().collect();
        let armament = armory.armament(&all).unwrap_or(Armament::UNARMED);
        if armament != current.armament && current.stance != Stance::Sheathed {
            // A changed weapon while drawn goes straight to its stance.
            current.stance = Stance::Engaged;
            current.battle = 0.;
        }
        current.armament = armament;
        current.models = models;
        current.sidearms = sidearms;
    }
    /// The engagement alone, keeping the presented weapons (an alter ego's
    /// or a dressed NPC's): an engaged body draws its weapon through its
    /// battle bank's `in N` and stows it through `outN` when it disengages,
    /// as the player's does ([`Self::advance_stance`]). Bodies without an
    /// armory ignore it. Returns whether the engagement changed.
    pub fn set_engaged(&mut self, engaged: bool) -> bool {
        match &mut self.armed {
            Some(a) if a.engaged != engaged => {
                a.engaged = engaged;
                true
            }
            _ => false,
        }
    }
    /// Whether the currently installed presentation was selected from exactly
    /// these host equipment inputs before this update.
    pub fn equipment_matches(&self, items: [Option<world_core::inventory::Item>; 3]) -> bool {
        self.armed
            .as_ref()
            .is_some_and(|armed| armed.items == items)
    }
    /// Gate S4a: the items the drawn character is dressed in (all `None`
    /// when undressed).
    pub fn dressed_items(&self) -> Equipped {
        self.dressed.as_ref().map_or([None; 8], |(items, _)| *items)
    }
    /// Whether dressing in `items` would change what this body draws: the
    /// registry has the body's wardrobe and the items differ.
    pub fn needs_dress(&self, items: &Equipped) -> bool {
        self.character.is_original()
            && self.registry.wardrobe(self.appearance.body()).is_some()
            && self.dressed_items() != *items
            && self.dress_failed != Some(*items)
    }
    /// Record that dressing in `items` failed; the drawn outfit is kept.
    pub fn dress_failed(&mut self, items: Equipped) {
        self.dress_failed = Some(items);
    }
    /// Gate S4a: dress the drawn body in `items` through the registry's
    /// wardrobe (armor composed onto the body, weapons joined to its
    /// armory). The pose, stance and clocks are kept. On error nothing
    /// changes (atomic swap). Returns whether the character changed.
    pub fn dress(&mut self, items: Equipped) -> Result<bool, String> {
        if !self.needs_dress(&items) {
            return Ok(false);
        }
        let body = self.appearance.body();
        let wardrobe = self
            .registry
            .wardrobe(body)
            .ok_or("This body has no wardrobe")?;
        let base = self
            .dressed
            .as_ref()
            .map_or_else(|| self.character.clone(), |(_, b)| b.clone());
        let outfit = asset_cache::original_outfit::outfit(body, &items);
        let next = if outfit.is_bare() {
            base.clone()
        } else {
            std::sync::Arc::new(wardrobe.dress(&base, &outfit)?)
        };
        self.character = next;
        self.feet_model = outfit.armor[4];
        self.weapon_visibility = None;
        self.dressed = (items != [None; 8]).then_some((items, base));
        if let Some(armed) = &mut self.armed {
            // Recompute the weapon models against the new armory.
            armed.items = [None; 3];
            armed.models.clear();
            armed.sidearms.clear();
            armed.armament = Armament::UNARMED;
            armed.shot = None;
            // A draw or stow in progress belongs to the old weapon.
            armed.stance = match armed.stance {
                Stance::Sheathed | Stance::Stowing(_) => Stance::Sheathed,
                Stance::Drawing(_) | Stance::Engaged => Stance::Engaged,
            };
            armed.battle = 0.;
        }
        // Retiring layers may name banks the new armory lacks: the layer
        // stack restarts from the live pose (no crossfade over an equip).
        self.layers = None;
        self.newest_pose = None;
        Ok(true)
    }
    /// re750: dress an NPC body in armor model ordinals (head, body, hands,
    /// legs, feet; 0 = the body's own) straight from the server's look,
    /// without the item table. A model this body's wardrobe does not hold
    /// keeps the body's own piece in that slot. re756: the look's weapon
    /// models (model slot 6/7/8, model) the wardrobe holds join the armory
    /// too (present them with [`Self::set_weapon_models`]). Returns how many
    /// slots were dressed. On error nothing changes.
    pub fn dress_models(
        &mut self,
        armor: [u16; 5],
        weapons: &[(u8, u16)],
    ) -> Result<usize, String> {
        if !self.character.is_original() {
            return Err("This body has no original parts".into());
        }
        let body = self.appearance.body();
        let wardrobe = self
            .registry
            .wardrobe(body)
            .ok_or("This body has no wardrobe")?;
        let held = wardrobe.models();
        let mut outfit = asset_cache::original_outfit::Outfit::default();
        let mut dressed = 0;
        for (k, model) in armor.into_iter().enumerate() {
            if model != 0 && held.contains(&(k as u8 + 1, model)) {
                outfit.armor[k] = model;
                dressed += 1;
            }
        }
        for weapon in weapons {
            if (6..=8).contains(&weapon.0) && held.contains(weapon) {
                outfit.weapons.push(*weapon);
                dressed += 1;
            }
        }
        if outfit.is_bare() {
            return Ok(0);
        }
        let base = self
            .dressed
            .as_ref()
            .map_or_else(|| self.character.clone(), |(_, b)| b.clone());
        self.character = std::sync::Arc::new(wardrobe.dress(&base, &outfit)?);
        self.feet_model = outfit.armor[4];
        self.weapon_visibility = None;
        self.dressed = None;
        self.layers = None;
        self.newest_pose = None;
        Ok(dressed)
    }
    /// re756: present an NPC's weapon models straight from the server's
    /// look (model slot 6 main, 7 sub, 8 ranged), sheathed, without the item
    /// table: a model the armory lacks (not dressed, see
    /// [`Self::dress_models`]) is dropped, and the main models select the
    /// armament as an item's would. Returns how many models are presented.
    pub fn set_weapon_models(&mut self, weapons: &[(u8, u16)]) -> usize {
        self.weapon_visibility = None;
        let Some(armory) = self.character.armory() else {
            self.armed = None;
            return 0;
        };
        let held = |m: &(u8, u16)| armory.armament(&[*m]).is_some();
        let models: Vec<_> = weapons
            .iter()
            .filter(|m| m.0 == 6 && held(m))
            .copied()
            .collect();
        let sidearms: Vec<_> = weapons
            .iter()
            .filter(|m| (7..=8).contains(&m.0) && held(m))
            .copied()
            .collect();
        let all: Vec<_> = models.iter().chain(&sidearms).copied().collect();
        let armament = armory.armament(&all).unwrap_or(Armament::UNARMED);
        let shown = all.len();
        self.armed = Some(Armed {
            items: [None; 3],
            armament,
            models,
            sidearms,
            engaged: false,
            stance: Stance::Sheathed,
            battle: 0.,
            swing: 0,
            next_swing: 0,
            shot: None,
            sounds: Vec::new(),
        });
        shown
    }
    /// Real weapon models currently presented (empty: authored prop or none).
    pub fn real_weapons(&self) -> &[(u8, u16)] {
        self.armed.as_ref().map_or(&[], |a| a.models.as_slice())
    }
    /// Real sub-hand (shield) and ranged models currently presented.
    pub fn sidearms(&self) -> &[(u8, u16)] {
        self.armed.as_ref().map_or(&[], |a| a.sidearms.as_slice())
    }
    /// Sidearm meshes in the same pose as the body, actor-local.
    pub fn sidearm_mesh(&self) -> Result<Option<MeshData>, CharacterError> {
        let Some(armed) = self.armed.as_ref().filter(|a| !a.sidearms.is_empty()) else {
            return Ok(None);
        };
        self.shown_weapons(armed, &armed.sidearms).map(Some)
    }
    /// Opt in a concrete current assembly for immediate75 presentation. This
    /// is an in-process binding only, not a persistent actor-life proof.
    pub fn bind_weapon_visibility(
        &mut self,
        actor: asset_cache::action_effects::holds::ActorHandle,
    ) -> Result<u64, String> {
        use asset_cache::action_effects::weapon_visibility::{Assembly, MeshId, MeshVisibility};
        if actor.generation != self.action_generation {
            return Err("weapon visibility actor generation mismatch".into());
        }
        let armed = self.armed.as_ref().ok_or("weapon assembly unavailable")?;
        let armory = self.character.armory().ok_or("weapon armory unavailable")?;
        let models: Vec<_> = armed
            .models
            .iter()
            .chain(&armed.sidearms)
            .copied()
            .collect();
        let manifest = armory.selected_assembly(self.character.identity()?, &models)?;
        if let Some(existing) = &self.weapon_visibility {
            if existing.assembly.actor == actor && existing.manifest == manifest {
                return Ok(manifest.identity);
            }
            return Err("weapon visibility assembly already bound differently".into());
        }
        let meshes = manifest
            .weapons
            .iter()
            .flat_map(|w| {
                w.tags
                    .iter()
                    .enumerate()
                    .map(move |(mesh, tag)| MeshVisibility {
                        id: MeshId {
                            resource: w.resource,
                            mesh: mesh as u32,
                            tag: *tag,
                        },
                        hidden: false,
                    })
            })
            .collect();
        let revision = manifest.identity;
        self.weapon_visibility = Some(WeaponInstanceVisibility {
            assembly: Assembly {
                actor,
                revision,
                meshes,
            },
            manifest,
        });
        Ok(revision)
    }
    /// Apply only an explicit, generation-bound immediate request. The caller
    /// supplies the native status and the revision returned by binding.
    pub fn apply_weapon_visibility(
        &mut self,
        request: asset_cache::action_effects::scheduler::VisibilityRequest,
        native_status: Option<i32>,
        actor: asset_cache::action_effects::holds::ActorHandle,
        revision: u64,
    ) -> Result<usize, String> {
        if actor.generation != self.action_generation {
            return Err("weapon visibility actor generation mismatch".into());
        }
        self.weapon_visibility
            .as_mut()
            .ok_or("weapon visibility assembly not bound")?
            .assembly
            .apply(request, native_status, actor, revision)
    }
    fn hidden_weapon_meshes(&self) -> std::collections::BTreeSet<(u8, u16, usize)> {
        let mut hidden = std::collections::BTreeSet::new();
        if let Some(binding) = &self.weapon_visibility {
            for weapon in &binding.manifest.weapons {
                for mesh in binding
                    .assembly
                    .meshes
                    .iter()
                    .filter(|m| m.id.resource == weapon.resource && m.hidden)
                {
                    hidden.insert((weapon.slot, weapon.model, mesh.id.mesh as usize));
                }
            }
        }
        hidden
    }
    /// Whether a weapon model slot is shown (op 0x75, Stage S3n). Every
    /// locomotion change hides the ranged slot. The bow routines carry no
    /// op 0x75 (owned data); while one plays, its clips' ranged-bone scale
    /// alone shows the bow (S3l). UNKNOWN which client path shows it.
    fn slot_shown(&self, armed: &Armed, slot: u8) -> bool {
        use asset_cache::original_blend::WeaponSlot;
        match slot {
            6 => self.shown.shown(WeaponSlot::Main),
            7 => self.shown.shown(WeaponSlot::Sub) && !self.off_hand_unposed(armed),
            8 => {
                self.shown.shown(WeaponSlot::Ranged)
                    || armed.shot.is_some_and(|shot| {
                        self.character
                            .armory()
                            .and_then(|a| a.routine(shot.class))
                            .is_some_and(|r| !r.sets_visibility())
                    })
            }
            _ => true,
        }
    }
    /// ENGINE-AUTHORED: whether a one-handed Sub weapon has no placement in
    /// the current stance (`Armory::off_hand_unposed`); it is then not drawn
    /// until the body stands down.
    fn off_hand_unposed(&self, armed: &Armed) -> bool {
        armed.stance != Stance::Sheathed
            && self
                .character
                .armory()
                .is_some_and(|a| a.off_hand_unposed(armed.armament, &armed.sidearms))
    }
    /// Weapon meshes in the body's pose; hidden models collapse to a point
    /// (the vertex layout stays the surface's).
    fn shown_weapons(
        &self,
        armed: &Armed,
        models: &[(u8, u16)],
    ) -> Result<MeshData, CharacterError> {
        let pose = self.current_pose()?;
        let ranged = |slot: u8| slot == 8 && self.newest_pose.is_some();
        let hidden = self.hidden_weapon_meshes();
        if models
            .iter()
            .all(|m| self.slot_shown(armed, m.0) && !ranged(m.0))
            && hidden.is_empty()
        {
            return self
                .character
                .armed_weapons(&pose, self.gesture, armed.posed(), models);
        }
        let mut mesh = MeshData::new();
        for model in models {
            let posed = match &self.newest_pose {
                Some(newest) if model.0 == 8 => newest,
                _ => &pose,
            };
            let mut next = self.character.armed_weapons_masked(
                posed,
                self.gesture,
                armed.posed(),
                &[*model],
                &hidden,
            )?;
            if !self.slot_shown(armed, model.0) {
                for vertex in &mut next.vertices {
                    vertex.position = [0.; 3];
                }
            }
            mesh.append(&next);
        }
        Ok(mesh)
    }
    pub fn sidearm_surface(&self) -> Result<Option<engine::surface::MeshSurface>, CharacterError> {
        let Some(armed) = self.armed.as_ref().filter(|a| !a.sidearms.is_empty()) else {
            return Ok(None);
        };
        self.character
            .armed_weapon_surface(&armed.sidearms)
            .map(Some)
    }
    pub fn stance(&self) -> Option<Stance> {
        self.armed.as_ref().map(|a| a.stance)
    }
    pub fn armament(&self) -> Option<Armament> {
        self.armed.as_ref().map(|a| a.armament)
    }
    /// Real weapon meshes in the same pose as the body, actor-local.
    pub fn weapon_mesh(&self) -> Result<Option<MeshData>, CharacterError> {
        let Some(armed) = self.armed.as_ref().filter(|a| !a.models.is_empty()) else {
            return Ok(None);
        };
        self.shown_weapons(armed, &armed.models).map(Some)
    }
    pub fn weapon_surface(&self) -> Result<Option<engine::surface::MeshSurface>, CharacterError> {
        let Some(armed) = self.armed.as_ref().filter(|a| !a.models.is_empty()) else {
            return Ok(None);
        };
        self.character.armed_weapon_surface(&armed.models).map(Some)
    }
    fn sample_target(&self) -> Result<LocalPose, CharacterError> {
        let base = self.sample_base()?;
        let pose = self.with_act(base, self.state, self.act)?;
        self.with_motion(pose, self.state, self.motion)
    }
    /// re714: an action's op 0x05 clip over `pose` (the clip's own parts;
    /// a layer whose clips have left keeps `pose`).
    fn with_motion(
        &self,
        pose: LocalPose,
        state: Locomotion,
        motion: Option<MotionClock>,
    ) -> Result<LocalPose, CharacterError> {
        let Some(m) = motion else {
            return Ok(pose);
        };
        match self.motion_clips.iter().find(|(s, _)| *s == m.serial) {
            Some((_, [legs, upper])) => {
                self.character
                    .sample_action_motion(&pose, state, [legs, upper], m.fraction())
            }
            None => Ok(pose),
        }
    }
    /// Stage S3o: a body-state routine over `base` (bodies without the
    /// cached routines ignore it).
    fn with_act(
        &self,
        base: LocalPose,
        state: Locomotion,
        act: Option<ActClock>,
    ) -> Result<LocalPose, CharacterError> {
        match act {
            Some(a) if matches!(a.act, Act::Cast | Act::Release) => match self.cast_override() {
                Some(states) => self
                    .character
                    .sample_act_with(&states, &base, state, a.act, a.step, a.ticks),
                None if self.character.states().is_some() => self
                    .character
                    .sample_act(&base, state, a.act, a.step, a.ticks),
                None => Ok(base),
            },
            Some(a) if self.character.states().is_some() => self
                .character
                .sample_act(&base, state, a.act, a.step, a.ticks),
            _ => Ok(base),
        }
    }
    fn sample_base(&self) -> Result<LocalPose, CharacterError> {
        match &self.armed {
            Some(a) => self.character.sample_armed_shot(
                self.state,
                self.frame,
                a.armament,
                a.stance,
                a.battle,
                a.shot.as_ref().map(ShotClock::shot),
            ),
            None => self.character.sample_locomotion(self.state, self.frame),
        }
    }
    /// Advance the engagement stance: draw on engage, battle stance while
    /// engaged, stow on disengage. Resting, downed or talking stows at once.
    /// Returns true when the stance stage changed.
    fn advance_stance(&mut self, ticks: f32) -> Result<bool, CharacterError> {
        let quiet = self.dialogue || matches!(self.body, Some(Body::Rest | Body::Downed));
        let Some(a) = &mut self.armed else {
            return Ok(false);
        };
        let c = &self.character;
        let want = a.engaged && !quiet;
        let draw = c.stance_ticks(a.armament, true);
        let stow = c.stance_ticks(a.armament, false);
        let before = std::mem::discriminant(&a.stance);
        a.stance = if self.action_holds > 0 && !quiet {
            match a.stance {
                Stance::Drawing(t) => Stance::Drawing(t + ticks),
                Stance::Stowing(t) => Stance::Stowing(t + ticks),
                other => other,
            }
        } else {
            match a.stance {
                Stance::Sheathed | Stance::Stowing(_) if want => {
                    draw.map_or(Stance::Engaged, |_| Stance::Drawing(0.))
                }
                Stance::Drawing(_) | Stance::Engaged if !want => {
                    if quiet {
                        Stance::Sheathed
                    } else {
                        stow.map_or(Stance::Sheathed, |_| Stance::Stowing(0.))
                    }
                }
                Stance::Drawing(t) => {
                    let t = t + ticks;
                    if draw.is_none_or(|end| t >= end) {
                        Stance::Engaged
                    } else {
                        Stance::Drawing(t)
                    }
                }
                Stance::Stowing(t) => {
                    let t = t + ticks;
                    if stow.is_none_or(|end| t >= end) {
                        Stance::Sheathed
                    } else {
                        Stance::Stowing(t)
                    }
                }
                other => other,
            }
        };
        let changed = std::mem::discriminant(&a.stance) != before;
        if a.stance == Stance::Engaged {
            let period = c.battle_ticks(a.armament)?;
            a.battle = if changed {
                0.
            } else {
                (a.battle + ticks).rem_euclid(period)
            };
        }
        Ok(changed)
    }
    pub fn preview_mesh(&self) -> Result<MeshData, CharacterError> {
        self.character.mesh(Locomotion::Idle, 0.)
    }
    pub fn hand_attachment(&self) -> Result<glam::Mat4, CharacterError> {
        if let Some(armed) = &self.armed {
            return self.character.armed_hand_from_local(
                &self.current_pose()?,
                self.gesture,
                armed.posed(),
            );
        }
        self.character
            .hand_from_local(&self.current_pose()?, self.gesture)
    }
    fn current_pose(&self) -> Result<LocalPose, CharacterError> {
        self.pose.clone().map_or_else(|| self.sample_target(), Ok)
    }
    pub fn set_health(&mut self, health: world_core::health::Health) {
        let body = if health.hp == 0 {
            Body::Downed
        } else if health.resting.is_some() {
            Body::Rest
        } else {
            Body::Ready
        };
        self.snap_body |= self.body.is_none() && body == Body::Downed;
        self.body = Some(body);
    }
    /// Conversation entry stops a walk at the idle stance at once, also while
    /// paused; the body then goes on idling through the talk.
    pub fn set_dialogue(&mut self, talking: bool) {
        if self.dialogue != talking {
            self.snap_dialogue = talking && self.state != Locomotion::Idle;
        }
        self.dialogue = talking;
    }
    pub fn supports_body_states(&self) -> bool {
        self.character.has_body_states()
    }
    pub fn pose_state(&self) -> Locomotion {
        self.state
    }
    pub fn downed_settled(&self) -> bool {
        // Stage S3o: the corpse loop step fully blended in.
        if let Some(states) = self.character.states() {
            return self.state == Locomotion::Downed
                && self.transition.is_none()
                && self.layers.as_ref().is_none_or(|l| l.settled())
                && self.act.is_some_and(|a| {
                    a.act == Act::Death && a.step + 1 == states.routine(Act::Death).steps().len()
                })
                && self.reaction.is_none()
                && self.native_reaction.is_none();
        }
        self.state == Locomotion::Downed
            && self.transition.is_none()
            && self.layers.as_ref().is_none_or(|l| l.settled())
            && self
                .character
                .period(self.state)
                .is_ok_and(|end| self.frame >= end)
    }
    pub fn transition_fraction(&self) -> Option<f32> {
        if let Some(layers) = self.layers.as_ref().filter(|l| !l.settled()) {
            return Some(layers.newest_weight());
        }
        self.transition.as_ref().map(|(_, elapsed)| *elapsed / 0.18)
    }
    pub fn surface(&self) -> Result<engine::surface::MeshSurface, CharacterError> {
        self.character.surface_for_head(self.head)
    }
    pub fn supports_head(&self, head: HumeHead) -> bool {
        self.character.supports_head(head)
    }
    /// The Hume male head this player shows (an original-clip presentation
    /// draws Alternate through the head cache on a single surface).
    pub fn head(&self) -> HumeHead {
        if self.appearance == Appearance::Alternate {
            HumeHead::Alternate
        } else {
            self.head
        }
    }
    /// Surface selection preserves pose, gesture, transition and attachment state.
    pub fn set_head(&mut self, head: HumeHead) -> Result<(), CharacterError> {
        if !self.supports_head(head) {
            return Err(CharacterError::Invalid("appearance unavailable"));
        }
        if self.head != head {
            self.weapon_visibility = None;
        }
        self.head = head;
        if self.appearance.is_legacy() {
            self.appearance = if head == HumeHead::Alternate {
                Appearance::Alternate
            } else {
                Appearance::Default
            };
        }
        Ok(())
    }
    #[cfg(test)]
    pub fn update_emote(
        &mut self,
        moving: bool,
        active: bool,
        dt: f32,
        emote: Option<world_core::emote::Active>,
    ) -> Result<Option<MeshData>, CharacterError> {
        self.update_action(moving, active, dt, emote, None)
    }
    /// re688: the body's face motion `tag`: its own clip, else its race's
    /// ([`face_source`]: re689, the registry's baked clips, else the owned
    /// install) when the skeleton is that race's.
    fn face_motion(&self, tag: [u8; 4]) -> Option<&formats::motion::Motion> {
        use formats::pc_tables::LookRace;
        if let Some(clip) = self.character.face_clip(tag) {
            return Some(clip);
        }
        let race = match self.appearance {
            Appearance::Default | Appearance::Alternate => LookRace::HumeMale,
            Appearance::HumeFemale => LookRace::HumeFemale,
            Appearance::ElvaanMale => LookRace::ElvaanMale,
            Appearance::ElvaanFemale => LookRace::ElvaanFemale,
            Appearance::TarutaruMale => LookRace::TarutaruMale,
            Appearance::TarutaruFemale => LookRace::TarutaruFemale,
            Appearance::Mithra => LookRace::Mithra,
            Appearance::Galka => LookRace::Galka,
        };
        face_source(&self.registry)?
            .race(race)
            .filter(|face| self.character.has_skeleton(&face.skeleton))?
            .clip(tag)
    }
    fn face_ticks(&self, tag: [u8; 4]) -> Option<f32> {
        asset_cache::character::face_clip_ticks(self.face_motion(tag)?)
    }
    /// re688: seed the field blink timers with the actor's id (a new id
    /// restarts them).
    pub fn set_face_seed(&mut self, seed: u32) {
        if self.face_field.seed() != seed {
            self.face_field = engine::face::Face::new(seed);
            self.face_clock = 0.;
        }
    }
    /// re688: the event clock's face motions while an event poses this
    /// body (`None` returns it to its field blink timers).
    pub fn set_event_face(&mut self, face: Option<engine::face::FaceFrame>) {
        if face.is_none() && self.face_event.is_some() {
            self.face_layers.clear();
        }
        self.face_event = face;
    }
    /// re688: the face layers applied (motion, ticks into it, weight).
    #[cfg(test)]
    pub fn face_layers(&self) -> &[([u8; 4], f32, f32)] {
        &self.face_layers
    }
    /// re699 (SPEC-event-actor-flags §6.6): this body speaks a field line
    /// on its field timers (a conversation page shown for it). The line
    /// replaces any queued movements; the first plays on the next update.
    pub fn speak(&mut self, text: &str) {
        self.face_field.speak(text);
    }
    /// re699: the field line is over (the conversation window closed or
    /// moved to another speaker): drop the queue and ease the mouth to rest.
    pub fn hush(&mut self) {
        self.face_field.hush(self.face_clock);
    }
    /// re699: keep the field face timers running while the body is held
    /// (`update_action`'s `active` false), as during a field conversation:
    /// the client's world does not stop for a message, so faces keep
    /// blinking and the speaker's mouth moves.
    pub fn set_face_awake(&mut self, awake: bool) {
        self.face_awake = awake;
    }
    /// re688 (SPEC-event-actor-flags §6): run the field blink timers (not
    /// while resting or downed, the client's non-standing states) unless an
    /// event supplies the face, then choose this frame's face layers. A
    /// face motion plays once: `eye3` cuts in over 1 tick, the talk shape
    /// over 8 and rests over 8 when lip flap is cleared; a finished motion
    /// leaves the face to the body pose. Returns whether the layers changed.
    fn refresh_face(&mut self, dt: f32, active: bool) -> bool {
        use engine::face;
        let running = active || self.face_awake;
        if self.face_event.is_none() && running && dt.is_finite() && dt > 0. {
            let ticks = dt * asset_cache::character::ORIGINAL_TICKS_PER_SECOND;
            self.face_clock += ticks;
            let eligible = !matches!(self.body, Some(Body::Rest | Body::Downed));
            self.face_field
                .advance(self.face_clock, ticks, eligible, true);
        }
        let frame = self
            .face_event
            .unwrap_or_else(|| self.face_field.pose().at(self.face_clock));
        let mut layers = Vec::new();
        if let (Some(t), Some(span)) = (frame.blink, self.face_ticks(face::BLINK_MOTION)) {
            let weight = (t / face::BLINK_BLEND).min(1.);
            if t <= span && weight > 0. {
                layers.push((face::BLINK_MOTION, t, weight));
            }
        }
        if let (Some(t), Some(span)) = (frame.mouth, self.face_ticks(face::MOUTH_MOTION)) {
            let rest = frame
                .mouth_rest
                .map_or(1., |r| (1. - r / face::MOUTH_REST).max(0.));
            let weight = (t / face::MOUTH_BLEND).min(1.) * rest;
            if t <= span && weight > 0. {
                layers.push((face::MOUTH_MOTION, t, weight));
            }
        }
        let changed = layers != self.face_layers;
        self.face_layers = layers;
        changed
    }
    /// The world's hands in the player's swing round (2 for a hand-to-hand
    /// pair); read when a strike starts.
    pub fn set_strike_hands(&mut self, hands: u16) {
        self.strike_hands = hands;
    }
    /// The routine tick of each swing routine's contact (`ati0..2`'s result
    /// hand-off) for this body and weapon, when the battle routines are
    /// loaded; a two-hand round times its swings by them.
    pub fn set_swing_contacts(&mut self, contacts: [Option<f32>; 3]) {
        self.swing_contacts = contacts;
    }
    /// The round ticks at which the player's round's hands visibly land on
    /// this body (`crate::result_hold`): a two-hand pair's presented
    /// contacts ([`crate::fist_pair`]); a one-hand swing's contact (its
    /// routine's result hand-off, the swing starting with the round), the
    /// second world hand no earlier than its impact; `None` for a body not
    /// swinging or whose contact is not known (an authored body, no battle
    /// routines).
    pub fn hand_landings(&self) -> [Option<f32>; 2] {
        use crate::fist_pair::{FIRST_CONTACT, SECOND_CONTACT, SECOND_HIT};
        if self.pair.is_some() {
            return [Some(FIRST_CONTACT), Some(SECOND_CONTACT)];
        }
        let contact = self
            .armed
            .as_ref()
            .filter(|_| self.strike.is_some())
            .and_then(|a| {
                let bank = self.character.armory()?.bank(a.armament.class)?;
                let count = bank.swings().len().max(1);
                self.swing_contacts
                    .get(usize::from(a.swing) % count)
                    .copied()
                    .flatten()
            });
        [contact, contact.map(|c| c.max(SECOND_HIT))]
    }
    /// A two-hand round's swings for the armed body, or `None` when it has
    /// no bank to play them from.
    fn fist_pair(&self) -> Option<crate::fist_pair::Pair> {
        let armed = self.armed.as_ref()?;
        let bank = self.character.armory()?.bank(armed.armament.class)?;
        let count = bank.swings().len().max(1);
        let fist = |swing: u8| {
            let timing = self
                .character
                .strike_timing(Some(armed.armament.with_swing(swing)))
                .ok()?;
            // Only the main-hand swing routines' contacts are loaded.
            let contact = (swing & Armament::OFF_HAND == 0)
                .then(|| self.swing_contacts.get(usize::from(swing) % count))
                .flatten()
                .copied()
                .flatten();
            Some(crate::fist_pair::Fist {
                swing,
                timing,
                contact,
            })
        };
        let [first, second] = crate::fist_pair::swings(!bank.off_swings().is_empty());
        let first = fist(first)?;
        let second = fist(second)?;
        let second = if second.swing & Armament::OFF_HAND != 0 {
            second.borrow(&first)
        } else {
            second
        };
        Some(crate::fist_pair::Pair::new([first, second]))
    }
    pub fn update_action(
        &mut self,
        moving: bool,
        active: bool,
        dt: f32,
        emote: Option<world_core::emote::Active>,
        strike: Option<u16>,
    ) -> Result<Option<MeshData>, CharacterError> {
        let face_changed = self.refresh_face(dt, active);
        match self.update_action_body(moving, active, dt, emote, strike)? {
            None if face_changed => Ok(Some(self.mesh()?)),
            mesh => Ok(mesh),
        }
    }
    fn update_action_body(
        &mut self,
        moving: bool,
        active: bool,
        dt: f32,
        emote: Option<world_core::emote::Active>,
        strike: Option<u16>,
    ) -> Result<Option<MeshData>, CharacterError> {
        self.advance_level_effect(dt);
        if self.character.is_original() {
            return self.update_original_action(moving, active, dt, emote, strike);
        }
        let next = emote.map(|emote| {
            (
                match emote.kind {
                    world_core::emote::Kind::Wave => asset_cache::character::Gesture::Wave,
                    world_core::emote::Kind::Bow => asset_cache::character::Gesture::Bow,
                    kind => asset_cache::character::Gesture::Emote(kind),
                },
                emote.phase(),
            )
        });
        let next = strike
            .map(|elapsed| {
                (
                    asset_cache::character::Gesture::Strike,
                    f32::from(elapsed) / 30.,
                )
            })
            .or(next);
        let next = if self.dialogue || matches!(self.body, Some(Body::Rest | Body::Downed)) {
            None
        } else {
            next
        };
        let changed = self.gesture != next;
        // A new strike (none before, or its window restarted) takes the next
        // swing of the rotation.
        use asset_cache::character::Gesture;
        if let (Some(a), Some((Gesture::Strike, phase))) = (&mut self.armed, next) {
            let restarted = match self.gesture {
                Some((Gesture::Strike, before)) => phase < before,
                _ => true,
            };
            if restarted {
                a.swing = a.next_swing;
                a.next_swing = (a.next_swing + 1) % SWING_CYCLE;
            }
        }
        self.gesture = next;
        let mesh = self.update(moving, active, dt)?;
        if mesh.is_none() && changed {
            Ok(Some(self.mesh()?))
        } else {
            Ok(mesh)
        }
    }
    /// Stage S3o: follow the world's casting state. A cast starts the
    /// generic `cast` routine (looping `mb0?` over its D); its release
    /// plays `ssbk` to its end; an interrupted cast stops and blends back
    /// over the cast's blend-out. Bodies without the cached routines keep
    /// their previous presentation.
    pub fn set_cast(&mut self, phase: CastPhase) {
        self.cast = phase;
        self.cast_host_age = None;
    }
    /// Durable producer age; bypass local dt for original casting/release layers.
    pub fn set_cast_host_age(&mut self, age: Option<f32>) {
        self.cast_host_age = age.filter(|t| t.is_finite() && *t >= 0.);
    }
    /// A release an event gives the body: the family's finish routine, `age`
    /// ticks into it, on the event's clock. `false` once it has played (or
    /// without the family's clips); the body is then its own again.
    pub(crate) fn set_event_release(
        &mut self,
        motions: Option<&std::sync::Arc<asset_cache::original_cast::CastMotions>>,
        cast: Option<(asset_cache::original_cast::Family, f32)>,
    ) -> bool {
        let race = look_race(self.appearance.body());
        let cast = cast.filter(|(family, age)| {
            self.character.states().is_some()
                && motions
                    .and_then(|m| m.get(race, *family))
                    .is_some_and(|m| *age < f32::from(m.release.length()))
        });
        let Some((family, age)) = cast else {
            if std::mem::take(&mut self.event_release) {
                self.set_cast(CastPhase::Idle);
                self.cast_family = None;
                self.act = None;
            }
            return false;
        };
        self.install_cast_motions(motions);
        self.set_cast_family(Some(family));
        self.set_cast(CastPhase::Released);
        self.set_cast_host_age(Some(age));
        self.event_release = true;
        true
    }
    /// Stage S4b: the engine cast motion cache (`FFXI_CAST_MOTIONS`).
    pub fn install_cast_motions(
        &mut self,
        motions: Option<&std::sync::Arc<asset_cache::original_cast::CastMotions>>,
    ) {
        let same = match (&self.cast_motions, motions) {
            (Some(a), Some(b)) => std::sync::Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        if !same {
            self.cast_motions = motions.cloned();
            self.cast_states = None;
        }
    }
    /// Stage S4b: the cast family of the world's spell (`None`: the
    /// generic `cast` routine). It applies when the next cast starts.
    pub fn set_cast_family(&mut self, family: Option<asset_cache::original_cast::Family>) {
        self.cast_family = family;
    }
    /// The cast kind of the world's spell (`None`: the generic `cast`):
    /// songs and geomancy take the family this body's ranged item selects
    /// (an empty ranged slot is class 0, the empty model's class on every
    /// race of the reference install; a body whose ranged item is not
    /// known keeps the generic cast).
    pub fn set_cast_kind(&mut self, kind: Option<asset_cache::original_cast::Kind>) {
        use asset_cache::action_effects::RangedEquipment;
        let ranged = match self.action_effect_resources().1 {
            RangedEquipment::Empty => Some(0),
            RangedEquipment::Class(c) => Some(c),
            RangedEquipment::Unknown => None,
        };
        self.cast_family = kind.and_then(|k| k.motion_with(ranged));
    }
    /// The casting motions of `race` for `family` (the installed cast motion
    /// cache), for an alter ego on that race's bones.
    pub fn race_cast(
        &self,
        race: formats::pc_tables::LookRace,
        family: asset_cache::original_cast::Family,
    ) -> Option<&asset_cache::original_cast::Motions> {
        self.cast_motions.as_ref()?.get(race, family)
    }
    /// A companion's body follows the spell or song it casts: `cast` its
    /// (id, ticks cast, casting time) at tick `now`. Whether the body has
    /// the casting routines for it.
    pub fn follow_cast(&mut self, cast: Option<(u16, u16, u16)>, now: u64) -> bool {
        let shown = self.companion_cast.show(
            cast.map(|(id, done, total)| (id, total.saturating_sub(done))),
            now,
        );
        self.set_cast(shown.map_or(CastPhase::Idle, |(phase, _)| phase));
        self.set_cast_kind(shown.map(|(_, id)| asset_cache::original_cast::kind(id)));
        self.character.states().is_some()
    }
    /// re714: the action clip cache (`FFXI_ACTION_MOTIONS`).
    pub fn install_action_motions(
        &mut self,
        motions: Option<&std::sync::Arc<asset_cache::action_motions::ActionMotions>>,
    ) {
        let same = match (&self.action_motions, motions) {
            (Some(a), Some(b)) => std::sync::Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        if !same {
            self.action_motions = motions.cloned();
        }
    }
    /// re714: an owned action's op 0x05 request on this body (its effect
    /// file `file` searched first, then the engaged battle bank, then the
    /// movement files; `action_motions::RaceMotions::parts`). The clip plays
    /// from its due tick over the request's blend-in and returns to the
    /// locomotion or battle stance over its blend-out once its loops have
    /// played. `Ok(false)`: not this body's generation, not yet due, or the
    /// body cannot take it now (no original clips, resting, downed,
    /// talking).
    pub fn play_action_motion(
        &mut self,
        request: &asset_cache::action_effects::scheduler::MotionRequest,
        file: u32,
        generation: u64,
        started: u64,
    ) -> Result<bool, String> {
        if generation != self.action_generation
            || started > self.action_tick
            || !self.character.is_original()
            || self.character.states().is_none()
            || self.dialogue
            || matches!(self.body, Some(Body::Rest | Body::Downed))
        {
            return Ok(false);
        }
        let motions = self
            .action_motions
            .as_ref()
            .ok_or("no action motion cache")?;
        let race = look_race(self.appearance.body());
        let race_motions = motions
            .race(race)
            .ok_or_else(|| format!("no action motions for {race:?}"))?;
        let step = asset_cache::action_motions::step(request)
            .filter(|s| s.loops() != 0)
            .ok_or("unsupported op05 clip mode (forever loop or half clip)")?;
        let lookup = asset_cache::action_motions::Lookup {
            file,
            // The weapon worn, drawn or not: a weapon skill may be used
            // without engaging.
            engaged_class: self.armed.as_ref().map(|a| {
                let armory = self.character.armory();
                armory.map_or(a.armament.class, |r| r.main_class(a.armament))
            }),
            shield: self.armed.as_ref().is_some_and(|a| a.armament.shield),
        };
        let family = request.family();
        let [legs, upper] = race_motions.parts(lookup, family).ok_or_else(|| {
            format!(
                "action clip {} absent from {race:?}'s files",
                String::from_utf8_lossy(&family)
            )
        })?;
        // A dual wielder's own bank holds both weapons in the ability clips.
        let upper = self
            .armed
            .as_ref()
            .filter(|a| a.armament.class == Armament::DUAL)
            .and_then(|_| self.character.armory())
            .and_then(|a| a.dual_clip([family[0], family[1], family[2], b'1']))
            .unwrap_or(upper);
        let bones = self.character.bone_count();
        if [legs, upper]
            .iter()
            .any(|c| c.bones.iter().any(|b| b.bone_index as usize >= bones))
        {
            return Err("action clip does not fit this body's skeleton".into());
        }
        let places = match (&self.armed, &self.pose) {
            (Some(a), Some(pose)) if a.armament.class == Armament::DUAL => self
                .character
                .sample_action_motion(pose, self.state, [legs, upper], 0.5)
                .and_then(|p| self.character.holds_off_hand(&p, a.armament))
                .map_err(|e| e.to_string())?,
            _ => false,
        };
        self.motion_serial = self.motion_serial.wrapping_add(1);
        let serial = self.motion_serial;
        // Only the clips of the playing and retiring layers are kept.
        let live: Vec<u64> = self
            .layers
            .iter()
            .flat_map(|l| l.active())
            .filter_map(|(layer, _)| layer.motion.map(|m| m.serial))
            .chain(self.motion.map(|m| m.serial))
            .collect();
        self.motion_clips.retain(|(s, _)| live.contains(s));
        self.motion_clips
            .push((serial, [legs.clone(), upper.clone()]));
        self.motion = Some(MotionClock {
            serial,
            step,
            ticks: self.action_tick.saturating_sub(started) as f32,
            places,
        });
        self.strike = None;
        self.pair = None;
        Ok(true)
    }
    /// re714: the action clip playing (family, ticks since it started).
    #[cfg(test)]
    pub fn action_motion(&self) -> Option<([u8; 3], f32)> {
        self.motion.map(|m| (m.step.family(), m.ticks))
    }
    /// re714: advance the action clip; it ends once played, and resting or
    /// falling stops it.
    fn advance_motion(&mut self, ticks: f32, next: Locomotion) {
        if matches!(next, Locomotion::Rest | Locomotion::Downed) {
            self.motion = None;
            return;
        }
        if let Some(m) = &mut self.motion {
            m.ticks += ticks;
            if m.finished() {
                self.motion = None;
            }
        }
    }
    /// Stage S4b: the applied cast family's states when they belong to
    /// this body (else routines play from the body's own states).
    fn cast_override(&self) -> Option<std::sync::Arc<asset_cache::original_states::States>> {
        self.character.states()?;
        match &self.cast_states {
            Some((body, _, states))
                if *body == std::sync::Arc::as_ptr(&self.character) as usize =>
            {
                Some(states.clone())
            }
            _ => None,
        }
    }
    /// Stage S4b: apply the wanted cast family to this body (once per body
    /// and family; a body without that family's clips keeps the generic).
    fn apply_cast_family(&mut self) {
        let body = std::sync::Arc::as_ptr(&self.character) as usize;
        let (Some(family), Some(motions), Some(own)) = (
            self.cast_family,
            self.cast_motions.as_ref(),
            self.character.states(),
        ) else {
            self.cast_states = None;
            return;
        };
        if self
            .cast_states
            .as_ref()
            .is_some_and(|(b, f, _)| *b == body && *f == family)
        {
            return;
        }
        let race = look_race(self.appearance.body());
        self.cast_states = motions
            .get(race, family)
            .and_then(|m| own.with_cast(m, self.character.bone_count()))
            .map(|states| (body, family, std::sync::Arc::new(states)));
        if self.cast_states.is_none() {
            log::warn!("no {family:?} cast motions for {race:?}; generic cast");
        }
    }
    /// Stage S3o: a hit reaction the world reported for this actor: the
    /// damage flinch (front or back by the attacker's side) or a guard /
    /// parry, as an overlay pose over the current one (SPEC-motion-blend
    /// §1.5, §2.3). Skipped while swinging (the attacker's own reaction
    /// suppression), resting, downed, talking, and on bodies without the
    /// cached reactions.
    pub fn react(&mut self, reaction: Reaction, front: bool) {
        if self
            .native_reaction
            .as_ref()
            .is_some_and(|r| !r.slot.is_empty())
            || self.character.states().is_none()
            || self.dialogue
            || self.strike.is_some()
            || self.pair.is_some()
            || matches!(self.body, Some(Body::Rest | Body::Downed))
        {
            return;
        }
        self.reaction = Some(ReactionClock {
            reaction,
            front,
            ticks: 0.,
        });
    }
    pub fn set_action_scene(&mut self, scene: Option<u64>) {
        if scene.is_none() || scene != self.action_scene {
            self.native_reaction = None;
        }
        self.action_scene = scene;
    }
    pub fn set_action_tick(&mut self, tick: u64) {
        if tick < self.action_tick {
            self.native_reaction = None;
        }
        self.action_tick = tick;
    }
    /// The caller has already resolved effectB and native actor predicates.
    /// Unlike legacy HP-feed gestures this never invents exclusions or timing.
    pub fn native_react(
        &mut self,
        request: &asset_cache::action_effects::scheduler::ResolvedReaction,
        generation: u64,
        started: u64,
    ) -> Result<bool, String> {
        if generation != self.action_generation || started > self.action_tick {
            return Ok(false);
        }
        use asset_cache::action_effects::reactions::{Owner, Slot};
        let command = asset_cache::action_effects::reactions::Playback::decode(request)?;
        let class = self.reaction_class();
        let Some(clip) = self.character.native_reaction_clip(command, class) else {
            return Err(
                "native reaction selector absent from recipient's selected PC motion bank".into(),
            );
        };
        let owner = Owner {
            generation: self.action_generation,
            model: std::sync::Arc::as_ptr(&self.character) as usize as u64,
        };
        if self
            .native_reaction
            .as_ref()
            .is_some_and(|r| r.slot.owner() != owner)
        {
            self.native_reaction = None;
        }
        let native = self.native_reaction.get_or_insert_with(|| NativeReactions {
            slot: Slot::new(owner),
            at: started,
        });
        if native.slot.is_empty() && started < native.at {
            native.at = started;
        }
        native.advance_to(started)?;
        native.slot.start(
            owner,
            clip,
            command,
            NativeBank {
                class,
                model: Some(self.character.clone()),
            },
        )?;
        self.reaction = None;
        Ok(true)
    }
    /// The reaction overlay playing and its weight, if any.
    #[cfg(test)]
    pub fn reaction_weight(&self) -> Option<(Reaction, f32)> {
        let r = self.reaction?;
        let w = self
            .character
            .states()?
            .reaction_weight(r.reaction, r.ticks)?;
        Some((r.reaction, w))
    }
    /// The body-state routine playing, its step and routine time.
    pub fn act(&self) -> Option<(Act, usize, f32)> {
        self.act.map(|a| (a.act, a.step, a.ticks))
    }
    /// Stage S3l: follow the player's ranged action. Aiming (re)starts the
    /// ranged model's `lc##` draw/hold; the shot's resolution (aftershot)
    /// starts `ls##`, which plays to its end; a cancelled aim stops the
    /// routine and blends back. Bodies without the routine, or without a
    /// bound ranged model, play nothing.
    pub fn set_ranged(&mut self, phase: world_core::ranged_combat::Phase) {
        use world_core::ranged_combat::Phase;
        let Some(a) = &mut self.armed else {
            return;
        };
        let routine = self.character.armory().and_then(|armory| {
            a.sidearms.iter().find_map(|&model| {
                let class = armory.weapon(model.0, model.1)?.ranged_class()?;
                armory.routine(class).map(|_| (model, class))
            })
        });
        let Some((model, class)) = routine else {
            a.shot = None;
            return;
        };
        let current = a.shot.filter(|s| s.model == model);
        let next = match (phase, current) {
            (Phase::Windup, Some(s)) if s.phase == ShotPhase::Aim => Some(s),
            (Phase::Windup, _) => Some(ShotClock {
                model,
                class,
                phase: ShotPhase::Aim,
                ticks: 0.,
            }),
            (Phase::Aftershot, Some(s)) if s.phase == ShotPhase::Aim => Some(ShotClock {
                phase: ShotPhase::Release,
                ticks: 0.,
                ..s
            }),
            (_, Some(s)) if s.phase == ShotPhase::Release => Some(s),
            _ => None,
        };
        // A cancelled aim blends back through the layer stack (Stage S3n).
        a.shot = next;
    }
    /// Advance the shot clock and collect the hook sounds it crosses.
    fn advance_shot(&mut self, ticks: f32) {
        let quiet = self.dialogue || matches!(self.body, Some(Body::Rest | Body::Downed));
        let Some(a) = &mut self.armed else {
            return;
        };
        let Some(mut shot) = a.shot else {
            return;
        };
        let Some(routine) = self
            .character
            .armory()
            .and_then(|armory| armory.routine(shot.class))
        else {
            a.shot = None;
            return;
        };
        if quiet {
            a.shot = None;
            return;
        }
        // Half-open spans: each hook fires once, time-0 hooks included.
        let from = shot.routine_ticks();
        shot.ticks += ticks;
        let to = shot.routine_ticks();
        for name in routine.hooks_between(shot.phase, from, to) {
            a.sounds.push((shot.model, name));
        }
        for op in routine.shown_between(shot.phase, from, to) {
            self.shown.apply(op, a.engaged);
        }
        a.shot = (!routine.finished(shot.phase, to)).then_some(shot);
    }
    /// Stage S3l: the ranged hook sounds fired since the last call, decoded
    /// from the armory's owned waves.
    pub fn drain_sounds(&mut self) -> Vec<formats::bgw::Music> {
        let Some(a) = &mut self.armed else {
            return Vec::new();
        };
        let fired = std::mem::take(&mut a.sounds);
        let Some(armory) = self.character.armory() else {
            return Vec::new();
        };
        fired
            .into_iter()
            .filter_map(|(model, name)| armory.sound(model, name)?.pcm().ok())
            .collect()
    }
    /// Stage S3q: the emote routine sounds fired since the last call,
    /// decoded from the armory's owned waves.
    pub fn drain_emote_sounds(&mut self) -> Vec<formats::bgw::Music> {
        let mut fired = std::mem::take(&mut self.emote_sounds);
        // Stage S3v: and the waves of the sound particles fired so far.
        if let Some(running) = self.emote_particles.get_mut() {
            fired.extend(
                running
                    .simulation
                    .drain_sounds()
                    .into_iter()
                    .map(|w| (w, None)),
            );
        }
        let Some(emotes) = self.character.armory().and_then(|a| a.emotes()) else {
            return Vec::new();
        };
        fired
            .into_iter()
            .filter_map(|(wave, span)| {
                let mut pcm = emotes.wave(wave)?.pcm().ok()?;
                // Stage S3s: a stereo wave plays mixed to mono; a stopped
                // one only up to its stop tick.
                if pcm.channels == 2 {
                    pcm.samples = pcm
                        .samples
                        .as_chunks::<2>()
                        .0
                        .iter()
                        .map(|p| ((i32::from(p[0]) + i32::from(p[1])) / 2) as i16)
                        .collect();
                    pcm.channels = 1;
                    pcm.loop_start = None;
                }
                if let Some(ticks) = span {
                    let n = (u64::from(pcm.rate) * u64::from(ticks) / 60) as usize;
                    pcm.samples.truncate(n);
                }
                (pcm.channels == 1 && !pcm.samples.is_empty()).then_some(pcm)
            })
            .collect()
    }
    /// Stage S3u: the shown routine emote's effects at its current tick;
    /// `None` when no shown routine has effects (every other presentation
    /// is unchanged).
    #[cfg(test)]
    pub fn emote_show(&self) -> Result<Option<EmoteShow>, CharacterError> {
        self.emote_show_in(glam::Mat4::IDENTITY, EmoteZone::default())
    }
    /// Stage S3u/S3v: the shown routine emote's effects for an actor drawn at `actor` (its
    /// engine world matrix): particles emitted in world space stay where
    /// they were born as the actor moves. Advances the shown routine's
    /// particle simulation to the emote's tick (from its start again when
    /// the emote restarts or changes). Stage S3w: under `zone`'s light and
    /// against its collision.
    pub fn emote_show_in(
        &self,
        actor: glam::Mat4,
        zone: EmoteZone<'_>,
    ) -> Result<Option<EmoteShow>, CharacterError> {
        use asset_cache::original_emote_effect::presentation;
        // Stage S4b: with no emote shown, a level visual plays its effect
        // routine's particles only.
        let only_particles = self.emote_shown.is_none();
        let Some(e) = self.emote_shown.or_else(|| self.level_show()) else {
            self.emote_particles.replace(None);
            return Ok(None);
        };
        let Some(routine) = self.character.original_emote_routine(e.kind) else {
            self.emote_particles.replace(None);
            return Ok(None);
        };
        let fx = routine.effects();
        if fx.is_empty() {
            self.emote_particles.replace(None);
            return Ok(None);
        }
        let ticks = f32::from(e.elapsed);
        let poses: Vec<_> = if only_particles {
            Vec::new()
        } else {
            fx.props().iter().filter_map(|p| p.pose(ticks)).collect()
        };
        let particles = self
            .character
            .armory()
            .and_then(|a| a.emotes())
            .and_then(|e| e.particles())
            .filter(|_| !fx.schedule().is_empty());
        // Props and particles follow their anchor point in the drawn pose.
        let bones = if poses.is_empty() && particles.is_none() {
            Vec::new()
        } else {
            self.character.original_bone_frames(
                &self.current_pose()?,
                self.gesture,
                self.armed.as_ref().map(Armed::posed),
            )?
        };
        let mut props = Vec::with_capacity(poses.len());
        for pose in poses {
            let bone = *bones
                .get(usize::from(pose.anchor.bone()))
                .ok_or(CharacterError::Invalid("emote prop bone outside pose"))?;
            let placed = presentation() * pose.anchor.frame(bone) * pose.local;
            if !placed.is_finite() {
                return Err(CharacterError::Invalid("invalid emote prop placement"));
            }
            props.push((pose.model, placed, pose.tint));
        }
        let mut drawn = Vec::new();
        let mut lights = Vec::new();
        if let Some(set) = particles {
            use asset_cache::original_emote_particle as px;
            let to_source = presentation().inverse();
            let world = to_source * actor * presentation();
            let mut running = self.emote_particles.borrow_mut();
            let target = u32::from(e.elapsed) + 1;
            if running
                .as_ref()
                .is_none_or(|r| r.kind != e.kind || r.simulation.tick() > target)
            {
                *running = Some(EmoteParticles {
                    kind: e.kind,
                    simulation: px::Simulation::new(px::seed(e.kind as u32)),
                });
            }
            let simulation = &mut running.as_mut().unwrap().simulation;
            // Stage S3w: the ground ray in source coordinates through the
            // zone's engine-space query.
            let ground = zone.ground.map(|query| {
                move |a: glam::Vec3, b: glam::Vec3| {
                    let from = presentation();
                    query(from.transform_point3(a), from.transform_point3(b))
                        .map(|hit| to_source.transform_point3(hit))
                }
            });
            let pose = px::Pose {
                world,
                bones: &bones,
                // Stage S3w: the body's size scale (1 at medium).
                size: self
                    .character
                    .original_parameters()
                    .map_or(1., |(scale, _, _)| scale),
                light: zone.light,
                ground: ground.as_ref().map(|g| g as px::GroundRay<'_>),
            };
            if let Err(error) = simulation.set_path_view(zone.view) {
                log::warn!("emote particle view: {error}");
            }
            simulation.advance_to(set, fx.schedule(), target, &pose);
            if only_particles {
                // The level visual is silent: its jingle plays instead.
                simulation.drain_sounds();
            }
            // Back to the actor's engine frame.
            let back = presentation() * world.inverse();
            for mut draw in simulation.draws(set) {
                draw.matrix = back * draw.matrix;
                if draw.matrix.is_finite() {
                    drawn.push(draw);
                }
            }
            for mut light in simulation.lights() {
                let Some(g) = set.generators().get(light.generator) else {
                    continue;
                };
                light.position = back
                    .transform_point3(glam::Vec3::from(light.position))
                    .to_array();
                lights.push((g.name(), light));
            }
        }
        Ok(Some(EmoteShow {
            alpha: if only_particles {
                1.
            } else {
                fx.actor_alpha(ticks)
            },
            props,
            particles: drawn,
            lights,
        }))
    }
    /// Stage S4b: start the level-change visual (up or down).
    pub fn play_level_effect(&mut self, up: bool) {
        self.level_fx = Some((up, 0.));
    }
    /// Stage S4b: the level visual as an emote time, while its routine has
    /// particle effects on this body.
    fn level_show(&self) -> Option<world_core::emote::Active> {
        let (up, ticks) = self.level_fx?;
        let kind = if up {
            LEVEL_UP_EFFECT
        } else {
            LEVEL_DOWN_EFFECT
        };
        let routine = self.character.original_emote_routine(kind)?;
        (!routine.effects().schedule().is_empty()).then_some(world_core::emote::Active {
            kind,
            elapsed: ticks as u16,
        })
    }
    /// Stage S4b: advance the level visual; it ends after its routine's
    /// length (or [`LEVEL_FX_TICKS`]).
    fn advance_level_effect(&mut self, dt: f32) {
        let Some((up, ticks)) = &mut self.level_fx else {
            return;
        };
        if dt.is_finite() && dt > 0. {
            *ticks += (dt * 60.).min(20.);
        }
        let kind = if *up {
            LEVEL_UP_EFFECT
        } else {
            LEVEL_DOWN_EFFECT
        };
        let span = self
            .character
            .original_emote_routine(kind)
            .map(|r| f32::from(r.length()))
            .filter(|l| *l > 0.)
            .unwrap_or(LEVEL_FX_TICKS);
        if *ticks > span {
            self.level_fx = None;
        }
    }
    /// The ranged routine phase playing, if any.
    #[cfg(test)]
    pub fn shot(&self) -> Option<(ShotPhase, f32)> {
        self.armed
            .as_ref()
            .and_then(|a| a.shot.map(|s| (s.phase, s.ticks)))
    }
    /// Feed the drawn position so locomotion follows the measured rate.
    pub fn observe_position(&mut self, position: glam::Vec3, moving: bool, dt: f32) {
        self.meter.get_or_insert_with(RateMeter::default).observe(
            position,
            moving && !self.dialogue,
            dt,
        );
    }
    /// re880: the locomotion loop and playback speed the meter asks for
    /// now (`None` while it measures standing), for the camera trace.
    /// The measured locomotion rate (speed over [`REFERENCE_SPEED`]), once
    /// measured.
    pub fn measured_rate(&self) -> Option<f32> {
        self.meter.map(|m| m.rate())
    }
    pub fn measured_gait(&self) -> Option<(Locomotion, f32)> {
        self.meter
            .and_then(|m| gait(m.rate()))
            .map(|_| self.moving_gait())
    }
    /// re880: the actor's walk and run speed over the original's (the
    /// player's Gameplay movement rate), so the walk/run split follows it.
    pub fn set_stride_scale(&mut self, scale: f32) {
        self.stride_scale = if scale.is_finite() && scale > 0. {
            scale
        } else {
            1.
        };
    }
    /// Which way the body steps against a target it keeps facing (`None`
    /// or `Forward`: it does not).
    pub fn set_step_side(&mut self, side: Option<world_core::collision::StepSide>) {
        use world_core::collision::StepSide;
        self.step_side = side.filter(|s| *s != StepSide::Forward);
    }
    /// The moving loop and its playback speed.
    fn moving_gait(&self) -> (Locomotion, f32) {
        use world_core::collision::StepSide;
        match self.step_side {
            Some(StepSide::Back) => return self.back_gait(),
            Some(side @ (StepSide::Left | StepSide::Right)) => {
                let left = side == StepSide::Left;
                let state = if left {
                    Locomotion::Left
                } else {
                    Locomotion::Right
                };
                let has_side = self.character.period(state).is_ok();
                let rate = self.meter.map_or(
                    world_core::collision::SIDE_STEP_SPEED / REFERENCE_SPEED,
                    |m| m.rate(),
                );
                if has_side {
                    if let Some(g) = side_gait(rate, self.stride_scale, left, true) {
                        return g;
                    }
                }
            }
            Some(StepSide::Forward) | None => (),
        }
        let Some(meter) = self.meter else {
            return (Locomotion::Run, 1.);
        };
        match gait_at(meter.rate(), self.stride_scale) {
            Some((Locomotion::Walk, _)) if self.character.period(Locomotion::Walk).is_err() => {
                (Locomotion::Run, meter.rate().min(MAX_PLAYBACK))
            }
            Some(g) => g,
            // Moving but not yet measured: the authored start rate.
            None => gait(START_RATE).unwrap(),
        }
    }
    /// The back step: the movement files' `mvb` loop, played at 1 at the
    /// host's back-step speed (`collision::BACK_STEP_STRIDE` of the run).
    /// ENGINE-AUTHORED: a body without the clips (caches baked before the
    /// back step, authored bodies) plays its walk backwards.
    fn back_gait(&self) -> (Locomotion, f32) {
        let rate = self
            .meter
            .map_or(START_RATE * world_core::collision::BACK_STEP_STRIDE, |m| {
                m.rate()
            });
        back_gait(rate, self.character.period(Locomotion::Back).is_ok())
    }
    /// Stage S3n: an original-clip body's action. Wave and Bow follow the
    /// world's emote window. A Strike starts when the world's strike input
    /// (re)starts and then plays its swing routine's D plus blend-out on
    /// its own clock (SPEC-motion-blend §1.6: swing 12/20 class tables),
    /// taking the next swing of the rotation.
    fn update_original_action(
        &mut self,
        moving: bool,
        active: bool,
        dt: f32,
        emote: Option<world_core::emote::Active>,
        strike: Option<u16>,
    ) -> Result<Option<MeshData>, CharacterError> {
        use asset_cache::character::Gesture;
        // Stage S3o: a cast plays its own routine, never the Strike its
        // casting phase drives for bodies without one.
        let casting = self.character.states().is_some()
            && (self.cast == CastPhase::Casting
                || self
                    .act
                    .is_some_and(|a| matches!(a.act, Act::Cast | Act::Release)));
        // re714: an action's own body clip replaces the swing while it plays.
        let quiet = self.dialogue
            || casting
            || self.motion.is_some()
            || matches!(self.body, Some(Body::Rest | Body::Downed));
        let restarted = match (strike, self.strike_input) {
            (Some(now), Some(before)) => now < before,
            (Some(_), None) => true,
            _ => false,
        };
        self.strike_input = strike;
        if quiet {
            self.strike = None;
            self.pair = None;
        } else if restarted {
            // ENGINE-AUTHORED: a two-hand round plays a fixed pair of
            // swings, one per hand (crate::fist_pair); the rotation is the
            // one-hand swings'.
            self.pair = (self.strike_hands >= 2).then(|| self.fist_pair()).flatten();
            if self.pair.is_some() {
                self.strike = None;
            } else {
                self.strike = Some(0.);
                if let Some(a) = &mut self.armed {
                    a.swing = a.next_swing;
                    a.next_swing = (a.next_swing + 1) % SWING_CYCLE;
                }
            }
        }
        if active && !self.dialogue && dt.is_finite() && dt > 0. {
            if let Some(t) = &mut self.strike {
                *t += dt.min(0.1) * 60.;
            }
            if let Some(pair) = &mut self.pair {
                pair.advance(dt.min(0.1) * 60.);
            }
        }
        if self.pair.is_some_and(|p| p.finished()) {
            self.pair = None;
        }
        // A body without the swing's bank keeps the viewer's 30-tick window.
        let window = self
            .character
            .strike_ticks(self.armed.as_ref().map(Armed::posed))
            .unwrap_or(30.);
        if self.strike.is_some_and(|t| t >= window) {
            self.strike = None;
        }
        let next = emote.map(|emote| {
            (
                match emote.kind {
                    world_core::emote::Kind::Wave => Gesture::Wave,
                    world_core::emote::Kind::Bow => Gesture::Bow,
                    // Stage S3p: the owned standing emote routines.
                    kind => Gesture::Emote(kind),
                },
                emote.phase(),
            )
        });
        let next = self
            .strike
            .map(|t| (Gesture::Strike, t / window))
            .or(next)
            .filter(|_| !quiet && self.pair.is_none());
        // Stage S3q: the shown emote's routine sounds fire once each as the
        // world's emote time reaches their routine tick.
        let shown = emote.filter(|_| !quiet && self.strike.is_none() && self.pair.is_none());
        self.emote_shown = shown;
        self.emote_cue = shown.map(|e| {
            let from = match self.emote_cue {
                Some((kind, next)) if kind == e.kind && e.elapsed.saturating_add(1) >= next => next,
                _ => 0,
            };
            let to = e.elapsed.saturating_add(1).max(from);
            if let Some(entry) = self.character.original_emote(e.kind) {
                self.emote_sounds
                    .extend(entry.cues_between(from, to).map(|c| (c.wave(), None)));
            }
            // Stage S3s: a routine emote's sounds (job emotes, /bell,
            // gathering) and its op 0x57 hooks, which the equipped ranged
            // model's own sound answers (/aim's `lgin`).
            if let Some(routine) = self.character.original_emote_routine(e.kind) {
                self.emote_sounds
                    .extend(routine.cues_between(from, to).map(|c| (c.wave(), c.span())));
                let hooks: Vec<_> = routine.hooks_between(from, to).collect();
                if let (Some(a), Some(armory)) = (&mut self.armed, self.character.armory()) {
                    for name in hooks {
                        if let Some(&model) = a
                            .sidearms
                            .iter()
                            .find(|m| armory.sound(**m, name).is_some())
                        {
                            a.sounds.push((model, name));
                        }
                    }
                }
            }
            (e.kind, to)
        });
        let changed = self.gesture != next;
        self.gesture = next;
        let mesh = self.update(moving, active, dt)?;
        if mesh.is_none() && changed {
            Ok(Some(self.mesh()?))
        } else {
            Ok(mesh)
        }
    }
    /// The live sampling inputs (the newest layer).
    fn live_layer(&self, speed: f32) -> Layer {
        Layer {
            state: self.state,
            frame: self.frame,
            speed,
            armed: self.armed.as_ref().map(|a| ArmedLayer {
                armament: a.armament,
                stance: a.stance,
                battle: a.battle,
                shot: a.shot,
            }),
            act: self.act,
            motion: self.motion,
        }
    }
    fn sample_layer(&self, layer: &Layer) -> Result<LocalPose, CharacterError> {
        let base = self.sample_layer_base(layer)?;
        let pose = self.with_act(base, layer.state, layer.act)?;
        self.with_motion(pose, layer.state, layer.motion)
    }
    fn sample_layer_base(&self, layer: &Layer) -> Result<LocalPose, CharacterError> {
        match &layer.armed {
            Some(a) => self.character.sample_armed_shot(
                layer.state,
                layer.frame,
                a.armament,
                a.stance,
                a.battle,
                a.shot.as_ref().map(ShotClock::shot),
            ),
            None => self.character.sample_locomotion(layer.state, layer.frame),
        }
    }
    /// The blend a change from `previous` to `live` starts, in ticks
    /// (SPEC-motion-blend §1.3/§1.6); `None` keeps the newest layer (a
    /// speed change alone does not restart it).
    fn change_blend(&self, previous: &Layer, live: &Layer) -> Option<u16> {
        use asset_cache::original_blend::{table, LOCOMOTION_BLEND};
        // re714: an action clip starts over its blend-in; its end returns
        // over its blend-out (SPEC-motion-blend §1.3, at least one tick).
        let serial = |m: Option<MotionClock>| m.map(|m| m.serial);
        if serial(previous.motion) != serial(live.motion) {
            return Some(match (previous.motion, live.motion) {
                (_, Some(l)) => l.step.blend_in(),
                (Some(p), None) => {
                    let out = p.step.blend_out();
                    asset_cache::original_blend::return_blend(Some(out), Some(out))
                }
                (None, None) => unreachable!(),
            });
        }
        let cast_states = self.cast_override();
        if let Some(states) = cast_states.as_deref().or_else(|| self.character.states()) {
            // Stage S3o: a routine step starts over its blend-in; leaving a
            // routine returns over its step's blend-out (death keeps the
            // S3n 20-tick stand, an unfinished rest the rest's 20).
            let key = |a: Option<ActClock>| a.map(|a| (a.act, a.step));
            let restarted = matches!(
                (previous.act, live.act),
                (Some(p), Some(l)) if p.act == l.act && l.ticks < p.ticks
            );
            if key(previous.act) != key(live.act) || restarted {
                return Some(match (previous.act, live.act) {
                    (_, Some(l)) => states.routine(l.act).steps()[l.step].blend_in(),
                    (Some(p), None) => match p.act {
                        Act::Death => table::STAND.1,
                        Act::RestStart => table::REST.1,
                        _ => {
                            let out = states.routine(p.act).steps()[p.step].blend_out();
                            asset_cache::original_blend::return_blend(Some(out), Some(out))
                        }
                    },
                    (None, None) => unreachable!(),
                });
            }
        }
        if previous.state != live.state {
            return Some(match (previous.state, live.state) {
                (_, Locomotion::Rest) => table::REST.0,
                (Locomotion::Rest, _) => table::REST.1,
                (_, Locomotion::Downed) => table::DEATH,
                (Locomotion::Downed, _) => table::STAND.1,
                _ => LOCOMOTION_BLEND,
            });
        }
        let (Some(before), Some(after)) = (&previous.armed, &live.armed) else {
            return (previous.armed.is_some() != live.armed.is_some()).then_some(LOCOMOTION_BLEND);
        };
        if before.armament != after.armament {
            return Some(LOCOMOTION_BLEND);
        }
        let c = &self.character;
        let command = |draw: bool| c.stance_command(after.armament, draw);
        if std::mem::discriminant(&before.stance) != std::mem::discriminant(&after.stance) {
            return Some(match (before.stance, after.stance) {
                (_, Stance::Drawing(_)) => command(true).map_or(table::DRAW.0, |c| c.blend_in),
                (Stance::Drawing(_), Stance::Engaged) => {
                    command(true).map_or(table::DRAW.1, |c| c.blend_out)
                }
                (_, Stance::Stowing(_)) => command(false).map_or(table::DRAW.0, |c| c.blend_in),
                (Stance::Stowing(_), Stance::Sheathed) => {
                    command(false).map_or(table::DRAW.1, |c| c.blend_out)
                }
                _ => LOCOMOTION_BLEND,
            });
        }
        let routine = |class: u8| c.armory().and_then(|a| a.routine(class));
        match (before.shot, after.shot) {
            (None, Some(s)) => routine(s.class).map(|r| r.step_at(s.phase, 0.).blend_in()),
            (Some(p), Some(s)) if p.phase != s.phase || p.model != s.model || s.ticks < p.ticks => {
                routine(s.class).map(|r| r.step_at(s.phase, 0.).blend_in())
            }
            // A finished or cancelled shot returns over the blend-out of
            // the step it ended in.
            (Some(p), None) => {
                routine(p.class).map(|r| r.step_at(p.phase, p.routine_ticks()).blend_out())
            }
            _ => None,
        }
    }
    pub fn update(
        &mut self,
        moving: bool,
        active: bool,
        dt: f32,
    ) -> Result<Option<MeshData>, CharacterError> {
        if self.character.is_original() {
            return self.update_original(moving, active, dt);
        }
        let special = self.body.is_some_and(|body| body != Body::Ready);
        let snap_dialogue = self.snap_dialogue && !special;
        self.snap_dialogue = false;
        let moving = moving && !self.dialogue;
        let (moving_loop, moving_speed) = self.moving_gait();
        let next = if self.character.has_body_states() {
            match self.body {
                Some(Body::Rest) => Locomotion::Rest,
                Some(Body::Downed) => Locomotion::Downed,
                _ if moving => moving_loop,
                _ => Locomotion::Idle,
            }
        } else if moving && !special {
            moving_loop
        } else {
            Locomotion::Idle
        };
        let speed = if next.moving() { moving_speed } else { 1. };
        if self.snap_body
            || snap_dialogue
            || (!active
                && next != self.state
                && (special || matches!(self.state, Locomotion::Rest | Locomotion::Downed)))
        {
            self.snap_body = false;
            self.state = next;
            self.frame = if next == Locomotion::Downed {
                self.character.period(next)?
            } else {
                0.
            };
            self.transition = None;
            if let Some(a) = &mut self.armed {
                if matches!(next, Locomotion::Rest | Locomotion::Downed) {
                    a.stance = Stance::Sheathed;
                }
            }
            self.pose = Some(self.sample_target()?);
            return Ok(Some(self.mesh()?));
        }
        if !active || !dt.is_finite() || dt <= 0. {
            return Ok(None);
        }
        if self.downed_settled() && next == self.state {
            return Ok(None);
        }
        let stance_changed = self.advance_stance(dt.min(0.1) * 60.)?;
        self.advance_shot(dt.min(0.1) * 60.);
        if next != self.state || stance_changed {
            self.transition = Some((self.current_pose()?, 0.));
        }
        if next != self.state {
            self.state = next;
            self.frame = 0.;
        }
        let end = self.character.period(self.state)?;
        // Legacy bodies: 30 authored frames/s. Original-clip bodies: source
        // ticks (60/s), each clip advancing at its own stored rate.
        let clock = self.character.clock_rate();
        self.frame = if self.state == Locomotion::Downed {
            (self.frame + dt.min(0.1) * clock).min(end)
        } else {
            (self.frame + dt.min(0.1) * clock * speed).rem_euclid(end)
        };
        let target = self.sample_target()?;
        self.pose = if let Some((source, elapsed)) = &mut self.transition {
            *elapsed = (*elapsed + dt.min(0.1)).min(0.18);
            let amount = *elapsed / 0.18;
            let amount = amount * amount * (3. - 2. * amount);
            Some(source.blend(&target, amount)?)
        } else {
            Some(target)
        };
        if self
            .transition
            .as_ref()
            .is_some_and(|(_, elapsed)| *elapsed >= 0.18)
        {
            self.transition = None;
        }
        Ok(Some(self.mesh()?))
    }
}

impl Playback {
    /// Stage S3n: original-clip locomotion, stance and shot presentation
    /// through the layer stack: locomotion changes blend over 16 ticks
    /// phase-matched, one-shots over their routine's blend words, rest and
    /// death over the spec table's (SPEC-motion-blend §1).
    fn update_original(
        &mut self,
        moving: bool,
        active: bool,
        dt: f32,
    ) -> Result<Option<MeshData>, CharacterError> {
        use asset_cache::original_blend::{self as blend, Stack, LOCOMOTION_BLEND};
        let special = self.body.is_some_and(|body| body != Body::Ready);
        let snap_dialogue = self.snap_dialogue && !special;
        self.snap_dialogue = false;
        let moving = moving && !self.dialogue;
        let (moving_loop, moving_speed) = self.moving_gait();
        let next = if self.character.has_body_states() {
            match self.body {
                Some(Body::Rest) => Locomotion::Rest,
                Some(Body::Downed) => Locomotion::Downed,
                _ if moving => moving_loop,
                _ => Locomotion::Idle,
            }
        } else if moving && !special {
            moving_loop
        } else {
            Locomotion::Idle
        };
        let speed = if next.moving() { moving_speed } else { 1. };
        if self.snap_body
            || snap_dialogue
            || (!active
                && next != self.state
                && (special || matches!(self.state, Locomotion::Rest | Locomotion::Downed)))
        {
            self.snap_body = false;
            self.state = next;
            self.frame = if next == Locomotion::Downed {
                self.character.period(next)?
            } else {
                0.
            };
            self.transition = None;
            if let Some(a) = &mut self.armed {
                if matches!(next, Locomotion::Rest | Locomotion::Downed) {
                    a.stance = Stance::Sheathed;
                    a.shot = None;
                }
            }
            self.act = self.snapped_act(next);
            self.motion = None;
            self.reaction = None;
            self.layers = Some(Stack::new(self.live_layer(speed)));
            self.newest_pose = None;
            self.pose = Some(self.sample_target()?);
            return Ok(Some(self.mesh()?));
        }
        // Cold paused presentation can have a saved cast age before any local
        // layer exists. Reconstruct once; warm paused layers keep their blend.
        if !active
            && self.layers.is_none()
            && !self.dialogue
            && !matches!(next, Locomotion::Rest | Locomotion::Downed)
        {
            let phase = match self.cast {
                CastPhase::Casting => Some(Act::Cast),
                CastPhase::Released => Some(Act::Release),
                _ => None,
            };
            if phase
                .zip(self.cast_host_age)
                .is_some_and(|(act, age)| self.act.is_none_or(|a| a.act != act || a.ticks != age))
            {
                self.advance_act(0., next);
                self.layers = Some(Stack::new(self.live_layer(speed)));
                self.pose = Some(self.sample_target()?);
                return Ok(Some(self.mesh()?));
            }
        }
        if !active || !dt.is_finite() || dt <= 0. {
            return Ok(None);
        }
        if self.downed_settled() && next == self.state {
            return Ok(None);
        }
        let ticks = dt.min(0.1) * 60.;
        if self.layers.is_none() {
            // The first presented update: the pose before any change.
            self.layers = Some(Stack::new(self.live_layer(speed)));
        }
        self.advance_stance(ticks)?;
        self.advance_shot(ticks);
        self.advance_act(ticks, next);
        self.advance_motion(ticks, next);
        if let Some(r) = &mut self.reaction {
            r.ticks += ticks;
        }
        if next != self.state {
            // Walk, run and idle keep their footfall phase (§1.2); body
            // states start from their first frame.
            self.frame = if locomotion(self.state) && locomotion(next) {
                self.character.phase_matched(
                    self.state,
                    self.frame,
                    next,
                    speed,
                    LOCOMOTION_BLEND,
                )?
            } else {
                0.
            };
            self.state = next;
            // Every locomotion change shows main and sub and hides ranged.
            self.shown.locomotion_change();
        }
        self.shown.advance(ticks);
        let end = self.character.period(self.state)?;
        self.frame = if self.state == Locomotion::Downed {
            (self.frame + ticks).min(end)
        } else {
            (self.frame + ticks * speed).rem_euclid(end)
        };
        let live = self.live_layer(speed);
        let mut layers = self.layers.take().unwrap_or_else(|| Stack::new(live));
        let previous = *layers.newest();
        for layer in layers.older_mut() {
            layer.advance(&self.character, ticks);
        }
        if let Some(b) = self.change_blend(&previous, &live) {
            let mut retiring = previous;
            retiring.advance(&self.character, ticks);
            *layers.newest_mut() = retiring;
            layers.start(live, b);
        } else {
            *layers.newest_mut() = live;
        }
        layers.advance(ticks);
        let poses = layers
            .active()
            .into_iter()
            .map(|(layer, weight)| Ok((self.sample_layer(layer)?, weight)))
            .collect::<Result<Vec<_>, CharacterError>>()?;
        self.newest_pose = if layers.settled() {
            None
        } else {
            Some(self.sample_layer(layers.newest())?)
        };
        self.layers = Some(layers);
        let mut pose = blend::compose(poses)?;
        // Stage S3o: a hit reaction leans the composed pose toward its
        // overlay pose by amplitude × weight (SPEC-motion-blend §1.5).
        if let Some(r) = self.reaction {
            let states = self.character.states();
            match states.and_then(|s| Some((s.reaction_weight(r.reaction, r.ticks)?, s))) {
                Some((w, states))
                    if self
                        .character
                        .has_reaction(r.reaction, r.front, self.reaction_class()) =>
                {
                    let amplitude = states.reaction(r.reaction).amplitude();
                    let class = self.reaction_class();
                    let target = self
                        .character
                        .reaction_target(&pose, r.reaction, r.front, class, r.ticks)?;
                    pose = pose.mix_original(&target, amplitude * w)?;
                }
                _ => self.reaction = None,
            }
        }
        if let Some(native) = self.native_reaction.as_mut() {
            let owner = native.slot.owner();
            if owner.model != std::sync::Arc::as_ptr(&self.character) as usize as u64
                || owner.generation != self.action_generation
            {
                self.native_reaction = None;
            } else {
                if native.advance_to(self.action_tick).is_err() {
                    self.native_reaction = None;
                    return Err(CharacterError::Invalid(
                        "native slot5 phase/history unavailable",
                    ));
                }
                if let Some(view) = native.slot.presentation() {
                    let lower = pose.clone();
                    let mut composed = lower.clone();
                    for sample in view.layers {
                        composed = self
                            .character
                            .native_reaction_frame(
                                &composed,
                                sample.command,
                                sample.binding.class,
                                sample.frame,
                                sample.pose_weight,
                            )?
                            .ok_or(CharacterError::Invalid(
                                "native slot5 captured bank disappeared",
                            ))?;
                    }
                    pose = lower.mix_original(&composed, view.amplitude)?;
                } else {
                    self.native_reaction = None;
                }
            }
        }
        // A two-hand round's swings over the composed pose (the newer over
        // the older, crate::fist_pair).
        if let (Some(pair), Some(a)) = (&self.pair, &self.armed) {
            pose = self
                .character
                .strike_layers(&pose, a.armament, &pair.layers())?;
        }
        // A dual wielder's drawn weapons stay in the hands through casts,
        // abilities and reactions (not in a shot, whose routine places them,
        // nor in a weapon skill's clip, which does: some throw the Main one).
        if let Some(a) = self.armed.as_ref().filter(|a| {
            a.stance == Stance::Engaged
                && a.shot.is_none()
                && !self.motion.is_some_and(|m| m.places)
                && !matches!(self.state, Locomotion::Rest | Locomotion::Downed)
        }) {
            pose = self.character.held(pose, a.armament)?;
        }
        self.pose = Some(pose);
        Ok(Some(self.mesh()?))
    }
    /// Stage S3o: the engaged battle class whose bank's overlay poses a
    /// reaction uses (sheathed bodies use movement + 3's).
    fn reaction_class(&self) -> Option<u8> {
        self.armed
            .as_ref()
            .filter(|a| matches!(a.stance, Stance::Engaged | Stance::Drawing(_)))
            .map(|a| a.armament.class)
    }
    /// Stage S3o: the routine a body snaps to (paused or first observed):
    /// the corpse loop or the rest loop, at their own step's start.
    fn snapped_act(&self, state: Locomotion) -> Option<ActClock> {
        let states = self.character.states()?;
        let act = match state {
            Locomotion::Downed => Act::Death,
            Locomotion::Rest => Act::RestStart,
            _ => return None,
        };
        let steps = states.routine(act).steps();
        Some(ActClock {
            act,
            step: steps.len() - 1,
            ticks: f32::from(steps[steps.len() - 1].start()),
        })
    }
    /// Stage S3o: advance the body-state routine and follow the world:
    /// downed plays `dead` (fall, then the corpse loop), resting `res0`
    /// (sit, then the rest loop), standing up from rest `res2` (a move cuts
    /// it short), and a cast its `cast` loop, then `ssbk` once it resolves;
    /// an interrupted cast stops. One-shots end at their nominal length.
    fn advance_act(&mut self, ticks: f32, next: Locomotion) {
        // Stage S4b: a new cast takes the family the world asks for; a
        // playing cast or release keeps its own.
        let in_cast = self
            .act
            .is_some_and(|a| matches!(a.act, Act::Cast | Act::Release));
        if !in_cast
            || (self.cast == CastPhase::Casting && self.act.is_some_and(|a| a.act != Act::Cast))
            || (self.cast == CastPhase::Casting
                && self.cast_host_age.is_some_and(|age| {
                    self.act
                        .is_some_and(|a| a.act == Act::Cast && age < a.ticks)
                }))
        {
            self.apply_cast_family();
        }
        let cast_states = self.cast_override();
        let character = self.character.clone();
        let Some(states) = cast_states.as_deref().or_else(|| character.states()) else {
            self.act = None;
            return;
        };
        if let Some(age) = self
            .cast_host_age
            .filter(|_| !matches!(next, Locomotion::Rest | Locomotion::Downed))
        {
            let act = match self.cast {
                CastPhase::Casting => Some(Act::Cast),
                CastPhase::Released => Some(Act::Release),
                _ => None,
            };
            if let Some(act) = act {
                self.act = (!states.finished(act, age)).then(|| ActClock {
                    act,
                    step: states.step_at(act, age).0,
                    ticks: age,
                });
                return;
            }
        }
        if let Some(a) = &mut self.act {
            a.ticks += ticks;
        }
        if self.act.is_some_and(|a| states.finished(a.act, a.ticks)) {
            self.act = None;
        }
        let moving = next.moving();
        let current = self.act.map(|a| a.act);
        self.act = match (self.state, next) {
            (_, Locomotion::Downed) if current == Some(Act::Death) => self.act,
            (_, Locomotion::Downed) => Some(ActClock::new(Act::Death)),
            (_, Locomotion::Rest) if current == Some(Act::RestStart) => self.act,
            (_, Locomotion::Rest) => Some(ActClock::new(Act::RestStart)),
            (Locomotion::Rest, _) if !moving => Some(ActClock::new(Act::RestEnd)),
            (Locomotion::Rest | Locomotion::Downed, _) => None,
            _ => match current {
                Some(Act::RestStart | Act::Death) => None,
                Some(Act::RestEnd) if moving => None,
                _ => self.act,
            },
        };
        if matches!(next, Locomotion::Rest | Locomotion::Downed) {
            self.reaction = None;
        } else {
            match (self.cast, self.act.map(|a| a.act)) {
                (CastPhase::Casting, Some(Act::Cast)) => (),
                (CastPhase::Casting, _) => self.act = Some(ActClock::new(Act::Cast)),
                (CastPhase::Released, Some(Act::Cast)) => {
                    self.act = Some(ActClock::new(Act::Release));
                }
                (CastPhase::Idle | CastPhase::Interrupted, Some(Act::Cast)) => self.act = None,
                _ => (),
            }
        }
        if let Some(a) = &mut self.act {
            a.step = states.step_at(a.act, a.ticks).0;
        }
    }
}

/// Stage S4b: the movement-file race of a body.
fn look_race(body: world_core::appearance::BodyKey) -> formats::pc_tables::LookRace {
    use formats::pc_tables::LookRace;
    use world_core::appearance::BodyKey;
    match body {
        BodyKey::HumeMale => LookRace::HumeMale,
        BodyKey::HumeFemale => LookRace::HumeFemale,
        BodyKey::ElvaanMale => LookRace::ElvaanMale,
        BodyKey::ElvaanFemale => LookRace::ElvaanFemale,
        BodyKey::TarutaruMale => LookRace::TarutaruMale,
        BodyKey::TarutaruFemale => LookRace::TarutaruFemale,
        BodyKey::Mithra => LookRace::Mithra,
        BodyKey::Galka => LookRace::Galka,
    }
}

/// Whether the registry's Hume male presentation is built over `canonical`
/// (the world's frozen Hume male): the same skeleton, bind mesh and Default
/// surface. A world whose Hume male differs keeps its authored presentation.
fn hume_presented(registry: &asset_cache::avatar::Registry, canonical: &AnimatedCharacter) -> bool {
    registry
        .presentation(world_core::appearance::BodyKey::HumeMale)
        .is_some_and(|presented| presented.presents_body_of(canonical))
}

fn log_presentations(registry: &asset_cache::avatar::Registry, hume: bool) {
    let bodies = registry.presentation_bodies();
    if !bodies.is_empty() {
        log::info!(
            "original-clip presentations {bodies:?}; Hume male over this world's body: {hume}"
        );
    }
}

impl Armed {
    /// The armament with the current strike's swing.
    fn posed(&self) -> Armament {
        self.armament.with_swing(self.swing)
    }
}

#[cfg(test)]
mod tests {
    /// A two-hand round on every owned body: the pair plays in place of
    /// the one-hand Strike and returns to the stance, and the first impact
    /// no longer cuts the first swing (0.141.0 restarted the pose there, a
    /// one-frame jump from mid-swing to the stance).
    #[test]
    fn owned_two_hand_round_hands_the_fists_over_without_a_jump() {
        for (name, character) in blend_bodies() {
            if character.armory().is_none() {
                continue;
            }
            // (round tick, largest joint step that frame) for the old cut
            // (one-hand restarts at the first impact) and the pair.
            let mut steps = Vec::new();
            for pair in [false, true] {
                let mut p = Playback::from_shared(character.clone());
                p.set_armament(None, true);
                for _ in 0..240 {
                    p.update(false, true, 1. / 60.).unwrap();
                }
                let frames = |p: &Playback| {
                    let armament = p.armed.as_ref().unwrap().posed();
                    p.character
                        .original_bone_frames(&p.current_pose().unwrap(), p.gesture, Some(armament))
                        .unwrap()
                };
                let mut last = frames(&p);
                let mut at_impact = 0f32;
                p.set_strike_hands(if pair { 2 } else { 1 });
                for tick in 0..400u16 {
                    let input = (tick < 30).then_some(tick);
                    let input = if pair {
                        input
                    } else {
                        input.map(|e| if e >= 15 { e - 15 } else { e })
                    };
                    p.update_action(false, true, 1. / 60., None, input).unwrap();
                    if pair && tick < 30 {
                        assert!(p.pair.is_some() && p.gesture.is_none(), "{name} {tick}");
                    }
                    let now = frames(&p);
                    if tick == 15 {
                        at_impact = now
                            .iter()
                            .zip(&last)
                            .map(|(a, b)| (a.w_axis - b.w_axis).length())
                            .fold(0., f32::max);
                    }
                    last = now;
                }
                assert!(p.pair.is_none() && p.strike.is_none(), "{name} {pair}");
                steps.push(at_impact);
            }
            assert!(steps[1] < steps[0], "{name}: {steps:?}");
            println!("{name}: joint step at the first impact {steps:?}");
        }
    }
    #[test]
    fn original_action_hold_defers_stance_replacement_without_stopping_clip_clocks() {
        use super::*;
        let axe = world_core::artifact_chains::tables()
            .iter()
            .find(|s| {
                s.piece == world_core::artifact_chains::Piece::Weapon
                    && s.chain == world_core::artifact_chains::Chain::Warrior
            })
            .unwrap()
            .item;
        for (name, character) in blend_bodies() {
            let mut p = Playback::from_shared(character.clone());
            let generation = p.action_generation();
            assert_eq!(
                p.clone().action_generation(),
                generation,
                "appearance transaction preserves actor allocation"
            );
            assert_ne!(
                p.npc(HumeHead::Default).unwrap().action_generation(),
                generation,
                "separate actor has a separate generation"
            );
            p.set_armament(Some(axe), true);
            p.advance_stance(1.).unwrap();
            let draw = character.stance_ticks(p.armament().unwrap(), true).unwrap();
            p.set_action_holds(2, false);
            for _ in 0..(draw.ceil() as usize + 10) {
                p.advance_stance(1.).unwrap();
            }
            assert!(
                matches!(p.stance(),Some(Stance::Drawing(t)) if t>draw),
                "{name}: held draw keeps animating past its endpoint without selecting stance"
            );
            p.set_action_holds(0, false);
            p.advance_stance(1.).unwrap();
            assert_eq!(p.stance(), Some(Stance::Engaged));
            p.set_armament(Some(axe), false);
            p.set_action_holds(1, false);
            let before = p.armed.as_ref().unwrap().battle;
            p.advance_stance(1.).unwrap();
            assert_eq!(p.stance(), Some(Stance::Engaged));
            assert_ne!(
                p.armed.as_ref().unwrap().battle,
                before,
                "current selected battle pose advances while status change waits"
            );
            p.set_action_holds(1, true);
            p.advance_stance(1.).unwrap();
            assert!(
                matches!(p.stance(), Some(Stance::Stowing(_))),
                "forced event/status path bypasses readiness independently"
            );
        }
    }
    /// An alter ego's body keeps its weapons and draws them through its
    /// bank's `in N` when the party engages, then stows them through `outN`
    /// ([`Playback::set_engaged`]).
    #[test]
    fn engagement_alone_draws_and_stows_the_presented_weapon() {
        use super::*;
        let axe = world_core::artifact_chains::tables()
            .iter()
            .find(|s| {
                s.piece == world_core::artifact_chains::Piece::Weapon
                    && s.chain == world_core::artifact_chains::Chain::Warrior
            })
            .unwrap()
            .item;
        for (name, character) in blend_bodies() {
            let mut p = Playback::from_shared(character.clone());
            p.set_equipment([Some(axe), None, None], false);
            let armament = p.armament().unwrap();
            assert_eq!(p.stance(), Some(Stance::Sheathed), "{name}");
            assert!(p.set_engaged(true), "{name}");
            assert!(!p.set_engaged(true), "{name}: no change twice");
            p.advance_stance(1.).unwrap();
            assert!(matches!(p.stance(), Some(Stance::Drawing(_))), "{name}");
            let draw = character.stance_ticks(armament, true).unwrap();
            for _ in 0..(draw.ceil() as usize + 2) {
                p.advance_stance(1.).unwrap();
            }
            assert_eq!(p.stance(), Some(Stance::Engaged), "{name}");
            // The weapons stayed the presented ones.
            assert!(p.equipment_matches([Some(axe), None, None]), "{name}");
            assert!(p.set_engaged(false), "{name}");
            p.advance_stance(1.).unwrap();
            assert!(matches!(p.stance(), Some(Stance::Stowing(_))), "{name}");
            let stow = character.stance_ticks(armament, false).unwrap();
            for _ in 0..(stow.ceil() as usize + 2) {
                p.advance_stance(1.).unwrap();
            }
            assert_eq!(p.stance(), Some(Stance::Sheathed), "{name}");
        }
    }
    #[test]
    fn owned_body_selection_preserves_canonical_npc_rigs_and_failed_selection() {
        use super::*;
        let (Some(root), Some(registry)) = (
            owned_tests::reference(),
            std::env::var_os("FFXI_AVATAR_TEST_REGISTRY"),
        ) else {
            return;
        };
        let canonical =
            AnimatedCharacter::load_hume_appearances(std::path::Path::new(&root)).unwrap();
        let registry = std::sync::Arc::new(
            asset_cache::avatar::Registry::read(std::path::Path::new(&registry)).unwrap(),
        );
        let mut player = Playback::with_registry(canonical, registry).unwrap();
        let legacy_identity = player.character().identity().unwrap();
        let npc = player.npc(HumeHead::Default).unwrap();
        let companion = player.npc(HumeHead::Alternate).unwrap();
        let npc_mesh = npc.mesh().unwrap();
        let companion_surface = companion.surface().unwrap();
        player.select_appearance(Appearance::HumeFemale).unwrap();
        assert_eq!(
            player.character().identity().unwrap(),
            world_core::appearance::HUME_FEMALE_ASSEMBLY
        );
        assert_ne!(player.character().identity().unwrap(), legacy_identity);
        assert!(player.supports_npc_head(HumeHead::Alternate));
        assert!(!player.supports_head(HumeHead::Alternate));
        assert_eq!(
            player.npc(HumeHead::Alternate).unwrap().surface().unwrap(),
            companion_surface
        );
        assert_eq!(npc.mesh().unwrap(), npc_mesh);
        assert_eq!(companion.surface().unwrap(), companion_surface);
        assert_eq!(npc.character().identity().unwrap(), legacy_identity);
        assert_eq!(companion.character().identity().unwrap(), legacy_identity);
        let newly_loaded_npc = player.npc(HumeHead::Default).unwrap();
        assert_eq!(
            newly_loaded_npc.character().identity().unwrap(),
            legacy_identity
        );
        assert_eq!(newly_loaded_npc.mesh().unwrap(), npc_mesh);
        let caps = player.capabilities(42).unwrap();
        assert!([
            Appearance::Default,
            Appearance::Alternate,
            Appearance::HumeFemale
        ]
        .into_iter()
        .all(|a| caps.supports(a)));
        for state in [
            Locomotion::Idle,
            Locomotion::Walk,
            Locomotion::Run,
            Locomotion::Rest,
            Locomotion::Downed,
        ] {
            let frame = npc.character().period(state).unwrap() * 0.5;
            let gesture = Some((asset_cache::character::Gesture::Strike, 0.5));
            assert_eq!(
                npc.character()
                    .mesh_with_gesture(state, frame, gesture)
                    .unwrap(),
                newly_loaded_npc
                    .character()
                    .mesh_with_gesture(state, frame, gesture)
                    .unwrap()
            );
            assert_eq!(
                npc.character()
                    .hand_attachment(state, frame, gesture)
                    .unwrap(),
                newly_loaded_npc
                    .character()
                    .hand_attachment(state, frame, gesture)
                    .unwrap()
            );
        }
        for appearance in [
            Appearance::HumeFemale,
            Appearance::ElvaanMale,
            Appearance::ElvaanFemale,
        ]
        .into_iter()
        .filter(|appearance| caps.supports(*appearance))
        {
            player.select_appearance(appearance).unwrap();
            assert_eq!(
                player.character().identity().unwrap(),
                world_core::appearance::assembly_for(appearance).unwrap()
            );
            // A registry presentation draws the same assembly through its
            // original clips; otherwise the authored calibration applies.
            assert_eq!(
                player.character().calibration_identity().unwrap(),
                if player.presented() {
                    world_core::appearance::presentation_identity(appearance.body())
                } else {
                    world_core::appearance::calibration_identity(appearance)
                }
            );
            assert!(!player.supports_head(HumeHead::Alternate));
            let normal = player.npc(HumeHead::Default).unwrap();
            let alternate = player.npc(HumeHead::Alternate).unwrap();
            assert_eq!(normal.character().identity().unwrap(), legacy_identity);
            assert_eq!(alternate.character().identity().unwrap(), legacy_identity);
            assert_eq!(normal.mesh().unwrap(), npc_mesh);
            assert_eq!(alternate.surface().unwrap(), companion_surface);
            for state in [
                Locomotion::Idle,
                Locomotion::Walk,
                Locomotion::Run,
                Locomotion::Rest,
                Locomotion::Downed,
            ] {
                let frame = npc.character().period(state).unwrap() * 0.37;
                let gesture = Some((asset_cache::character::Gesture::Strike, 0.5));
                assert_eq!(
                    npc.character()
                        .mesh_with_gesture(state, frame, gesture)
                        .unwrap(),
                    normal
                        .character()
                        .mesh_with_gesture(state, frame, gesture)
                        .unwrap()
                );
                assert_eq!(
                    npc.character()
                        .hand_attachment(state, frame, gesture)
                        .unwrap(),
                    alternate
                        .character()
                        .hand_attachment(state, frame, gesture)
                        .unwrap()
                );
            }
        }
        player.select_appearance(Appearance::Alternate).unwrap();
        assert_eq!(player.head(), HumeHead::Alternate);
        if !player.presented() {
            assert_eq!(player.character().identity().unwrap(), legacy_identity);
            assert_eq!(player.surface().unwrap(), companion_surface);
        }

        let canonical =
            AnimatedCharacter::load_hume_appearances(std::path::Path::new(&root)).unwrap();
        let mut unavailable = Playback::new(canonical);
        unavailable.set_head(HumeHead::Alternate).unwrap();
        let before = (
            unavailable.character().identity().unwrap(),
            unavailable.mesh().unwrap(),
            unavailable.surface().unwrap(),
            unavailable.hand_attachment().unwrap(),
            unavailable.appearance(),
        );
        for appearance in [
            Appearance::HumeFemale,
            Appearance::ElvaanMale,
            Appearance::ElvaanFemale,
        ] {
            assert!(unavailable.select_appearance(appearance).is_err());
            assert_eq!(
                before,
                (
                    unavailable.character().identity().unwrap(),
                    unavailable.mesh().unwrap(),
                    unavailable.surface().unwrap(),
                    unavailable.hand_attachment().unwrap(),
                    unavailable.appearance()
                )
            );
        }
    }
    use super::*;
    #[test]
    fn owned_appearance_switch_preserves_pose_and_other_actor_clone() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let mut player = Playback::new(
            AnimatedCharacter::load_hume_appearances(std::path::Path::new(&root)).unwrap(),
        );
        player.update_emote(true, true, 0.07, None).unwrap();
        let npc = player.clone();
        let mesh = player.mesh().unwrap();
        let hand = player.hand_attachment().unwrap();
        let transition = player.transition_fraction();
        let frame = player.frame;
        let default = player.surface().unwrap();
        player.set_head(HumeHead::Alternate).unwrap();
        assert_eq!(player.mesh().unwrap(), mesh);
        assert_eq!(player.hand_attachment().unwrap(), hand);
        assert_eq!(player.frame, frame);
        assert_eq!(player.transition_fraction(), transition);
        assert_ne!(player.surface().unwrap(), default);
        assert_eq!(npc.head(), HumeHead::Default);
        assert_eq!(npc.surface().unwrap(), default);
        player.set_head(HumeHead::Default).unwrap();
        assert_eq!(player.surface().unwrap(), default);
        let mut legacy =
            Playback::new(AnimatedCharacter::load_hume(std::path::Path::new(&root)).unwrap());
        assert!(legacy.set_head(HumeHead::Alternate).is_err());
        assert_eq!(legacy.head(), HumeHead::Default);
    }
    #[test]
    fn owned_dialogue_stance_cancels_run_blend_and_gesture_without_advancing_time() {
        let Ok(root) = owned_tests::reference_var() else {
            return;
        };
        let character = AnimatedCharacter::load_hume(std::path::Path::new(&root)).unwrap();
        let mut p = Playback::new(character);
        p.set_health(world_core::health::Health::default());
        p.update_action(true, true, 0.03, None, Some(12)).unwrap();
        assert_eq!(p.pose_state(), Locomotion::Run);
        assert!(p.transition_fraction().is_some());
        p.set_dialogue(true);
        assert!(p
            .update_action(true, false, 0., None, Some(12))
            .unwrap()
            .is_some());
        assert_eq!(p.pose_state(), Locomotion::Idle);
        assert_eq!(p.frame, 0.);
        assert!(p.transition_fraction().is_none());
        assert_eq!(
            p.mesh().unwrap(),
            p.character.mesh(Locomotion::Idle, 0.).unwrap()
        );
        let pose = p.mesh().unwrap();
        let hand = p.hand_attachment().unwrap();
        for _ in 0..4 {
            p.set_dialogue(true);
            assert!(p
                .update_action(true, false, 10., None, Some(12))
                .unwrap()
                .is_none());
            assert_eq!(p.mesh().unwrap(), pose);
            assert_eq!(p.hand_attachment().unwrap(), hand);
            assert_eq!(p.frame, 0.);
        }
        // Not paused, it idles on through the talk and does not walk.
        p.update_action(true, true, 0.02, None, None).unwrap();
        assert_eq!(p.pose_state(), Locomotion::Idle);
        assert!(p.frame > 0.);
        let pose = p.mesh().unwrap();
        p.set_dialogue(false);
        assert!(p
            .update_action(true, false, 10., None, None)
            .unwrap()
            .is_none());
        assert_eq!(p.mesh().unwrap(), pose);
        p.update_action(true, true, 0.02, None, None).unwrap();
        assert_eq!(p.pose_state(), Locomotion::Run);
        assert!(p.transition_fraction().is_some());
        p.set_health(world_core::health::Health {
            hp: 0,
            resting: None,
            rest_mode: world_core::health::RestMode::HpOnly,
        });
        p.set_dialogue(true);
        p.update_action(true, false, 0., None, None).unwrap();
        assert!(
            p.downed_settled(),
            "body health states outrank dialogue presentation"
        );
    }
    #[test]
    fn owned_health_pose_rests_falls_holds_freezes_and_recovers_on_paused_reset() {
        let Ok(root) = owned_tests::reference_var() else {
            return;
        };
        let character = AnimatedCharacter::load_hume(std::path::Path::new(&root)).unwrap();
        let mut player = Playback::new(character);
        player.set_health(world_core::health::Health::default());
        player.update_action(false, true, 0.02, None, None).unwrap();
        player.set_health(world_core::health::Health {
            hp: 70,
            resting: Some(0),
            rest_mode: world_core::health::RestMode::HpOnly,
        });
        for _ in 0..12 {
            player.update_action(false, true, 0.02, None, None).unwrap();
        }
        assert_eq!(player.pose_state(), Locomotion::Rest);
        assert!(player.mesh().unwrap().bounds().unwrap().max[1] < 1.0);
        let resting = player.mesh().unwrap();
        player.update_action(false, false, 10., None, None).unwrap();
        assert_eq!(player.mesh().unwrap(), resting);
        player.set_health(world_core::health::Health {
            hp: 0,
            resting: None,
            rest_mode: world_core::health::RestMode::HpOnly,
        });
        player.update_action(false, true, 0.02, None, None).unwrap();
        assert_eq!(player.pose_state(), Locomotion::Downed);
        assert!(!player.downed_settled());
        for _ in 0..60 {
            player.update_action(false, true, 0.02, None, None).unwrap();
        }
        assert!(player.downed_settled());
        let downed = player.mesh().unwrap();
        assert!(downed.bounds().unwrap().max[1] < 0.4);
        assert!(player
            .update_action(false, true, 1., None, None)
            .unwrap()
            .is_none());
        assert_eq!(player.mesh().unwrap(), downed);
        player.set_health(world_core::health::Health::default());
        assert!(player
            .update_action(false, false, 0., None, None)
            .unwrap()
            .is_some());
        assert_eq!(player.pose_state(), Locomotion::Idle);
        assert!(player.mesh().unwrap().bounds().unwrap().max[1] > 1.5);
        player.set_health(world_core::health::Health {
            hp: 0,
            resting: None,
            rest_mode: world_core::health::RestMode::HpOnly,
        });
        player.update_action(false, false, 0., None, None).unwrap();
        assert!(
            player.downed_settled(),
            "paused dead save must show terminal pose without restarting the fall"
        );
    }
    #[test]
    fn owned_transition_retargets_current_pose_freezes_and_reaches_exact_clip() {
        let Ok(root) = owned_tests::reference_var() else {
            return;
        };
        let mut p =
            Playback::new(AnimatedCharacter::load_hume(std::path::Path::new(&root)).unwrap());
        let initial = p.current_pose().unwrap();
        let initial_mesh = p.mesh().unwrap();
        p.update(true, true, 0.03).unwrap();
        let displacement = |a: &MeshData, b: &MeshData| {
            (a.vertices
                .iter()
                .zip(&b.vertices)
                .map(|(a, b)| {
                    glam::Vec3::from(a.position).distance_squared(glam::Vec3::from(b.position))
                })
                .sum::<f32>()
                / a.vertices.len() as f32)
                .sqrt()
        };
        let abrupt = p.character.mesh(Locomotion::Run, p.frame).unwrap();
        let abrupt_gap = displacement(&initial_mesh, &abrupt);
        assert!(abrupt_gap > 1e-4);
        assert!(displacement(&initial_mesh, &p.mesh().unwrap()) < abrupt_gap * 0.2);
        assert_eq!(p.transition.as_ref().unwrap().0, initial);
        let running_blend = p.current_pose().unwrap();
        assert_ne!(
            running_blend,
            p.character
                .sample_locomotion(Locomotion::Run, p.frame)
                .unwrap()
        );
        let hand = p.hand_attachment().unwrap();
        assert!(p.update(false, false, 10.).unwrap().is_none());
        assert_eq!(p.current_pose().unwrap(), running_blend);
        assert_eq!(p.hand_attachment().unwrap(), hand);
        p.update(false, true, 0.02).unwrap();
        assert_eq!(p.transition.as_ref().unwrap().0, running_blend);
        let stopping = p.current_pose().unwrap();
        p.update(true, true, 0.02).unwrap();
        assert_eq!(p.transition.as_ref().unwrap().0, stopping);
        for _ in 0..12 {
            p.update(true, true, 0.02).unwrap();
        }
        assert!(p.transition.is_none());
        assert_eq!(
            p.current_pose().unwrap(),
            p.character
                .sample_locomotion(Locomotion::Run, p.frame)
                .unwrap()
        );
        assert_eq!(
            p.mesh().unwrap(),
            p.character.mesh(Locomotion::Run, p.frame).unwrap()
        );
    }
    #[test]
    fn owned_playback_freezes_and_switches_on_actual_motion() {
        let Ok(root) = owned_tests::reference_var() else {
            return;
        };
        let mut p =
            Playback::new(AnimatedCharacter::load_hume(std::path::Path::new(&root)).unwrap());
        let initial = p.mesh().unwrap();
        let emote = world_core::emote::Active {
            kind: world_core::emote::Kind::Bow,
            elapsed: 60,
        };
        assert!(p
            .update_emote(false, true, 1. / 60., Some(emote))
            .unwrap()
            .is_some());
        let bow = p.mesh().unwrap();
        assert_ne!(bow, initial);
        assert!(p
            .update_emote(false, false, 1., Some(emote))
            .unwrap()
            .is_none());
        assert_eq!(p.mesh().unwrap(), bow);
        assert!(
            p.update_emote(false, false, 0., None).unwrap().is_some(),
            "paused respawn/load must clear the gesture pose"
        );
        assert_ne!(p.mesh().unwrap(), bow);
        let mut guide = p.clone();
        assert!(std::sync::Arc::ptr_eq(&p.character, &guide.character));
        let initial_guide = guide.mesh().unwrap();
        p.update(true, true, 1. / 60.).unwrap();
        assert_eq!(guide.state, Locomotion::Idle);
        assert_eq!(guide.mesh().unwrap(), initial_guide);
        guide.update(false, true, 0.1).unwrap();
        assert_eq!(guide.state, Locomotion::Idle);
        assert_ne!(guide.mesh().unwrap(), initial_guide);
        assert_eq!(p.state, Locomotion::Run);
        let pose = p.mesh().unwrap();
        assert!(p.update(false, false, 10.).unwrap().is_none());
        assert_eq!(p.mesh().unwrap(), pose);
        assert!(p.update(false, true, f32::NAN).unwrap().is_none());
        assert_eq!(p.mesh().unwrap(), pose);
        p.update(false, true, 1. / 60.).unwrap();
        assert_eq!(p.state, Locomotion::Idle);
        assert_ne!(p.mesh().unwrap(), pose);
        for _ in 0..1000 {
            p.update(true, true, 0.1).unwrap();
        }
        assert!(p.frame >= 0. && p.frame < 10.);
    }
    #[test]
    fn gait_follows_the_original_walk_run_rule() {
        assert_eq!(gait(0.), None);
        assert_eq!(gait(STILL_RATE), None);
        assert_eq!(gait(f32::NAN), None);
        let (walk, speed) = gait(0.2).unwrap();
        assert!(walk == Locomotion::Walk && (speed - 0.6).abs() < 1e-6);
        assert_eq!(gait(0.5), Some((Locomotion::Walk, 1.5)));
        assert_eq!(gait(0.51), Some((Locomotion::Run, 0.51)));
        // Our authored 4 units/s over the reference 5 runs at 0.8.
        assert_eq!(gait(START_RATE), Some((Locomotion::Run, 0.8)));
        // re880: held at the playback cap, the stride stretching beyond.
        assert_eq!(gait(9.), Some((Locomotion::Run, MAX_PLAYBACK)));
    }

    /// The back step plays its own loop at 1 at the host's back-step
    /// speed, or the walk backwards on bodies without it.
    #[test]
    fn back_step_gait_plays_the_back_loop_or_the_walk_reversed() {
        let back = world_core::collision::BACK_STEP_STRIDE;
        assert_eq!(back_gait(back, true), (Locomotion::Back, 1.));
        assert_eq!(back_gait(9., true), (Locomotion::Back, MAX_PLAYBACK));
        let (walk, speed) = back_gait(0.2, false);
        assert!(walk == Locomotion::Walk && (speed + 0.6).abs() < 1e-6);
        assert_eq!(back_gait(f32::NAN, true), (Locomotion::Back, 0.));
    }
    /// A side step takes the walk or run's place with the playback speed
    /// the walk/run rule gives its rate (the original client), or keeps the
    /// walk or run on bodies without the side clips.
    #[test]
    fn side_step_gait_plays_the_side_loop_at_the_walk_or_run_speed() {
        let side = world_core::collision::SIDE_STEP_SPEED / REFERENCE_SPEED;
        assert_eq!(
            side_gait(side, 1., false, true),
            Some((Locomotion::Right, side))
        );
        assert_eq!(
            side_gait(side, 1., true, true),
            Some((Locomotion::Left, side))
        );
        assert_eq!(side_gait(1., 1., true, true), Some((Locomotion::Left, 1.)));
        // Slow, it plays at three times the rate, as the walk would.
        let (slow, speed) = side_gait(0.2, 1., true, true).unwrap();
        assert!(slow == Locomotion::Left && (speed - 0.6).abs() < 1e-6);
        assert_eq!(
            side_gait(side, 1., true, false),
            Some((Locomotion::Run, side))
        );
        assert_eq!(
            side_gait(0.2, 1., false, false).unwrap().0,
            Locomotion::Walk
        );
        assert_eq!(side_gait(0., 1., true, true), None);
        assert_eq!(
            side_gait(9., 1., true, true),
            Some((Locomotion::Left, MAX_PLAYBACK))
        );
    }
    /// Reference: an owned body steps left and right with its own clips
    /// (and keeps facing), runs again without the side, and the side
    /// poses render offscreen (written as PNG files to the new folder
    /// `FFXI_SIDE_STEP_CAPTURE` when it is set; outside the repository).
    #[test]
    fn owned_side_steps_play_their_clips_and_render() {
        use world_core::collision::StepSide;
        let Ok(root) = owned_tests::reference_var() else {
            return;
        };
        let appearance = asset_cache::original_avatar::BODIES[0];
        let character = std::sync::Arc::new(
            asset_cache::original_avatar::load(std::path::Path::new(&root), appearance).unwrap(),
        );
        let mut p = Playback::from_shared(character.clone());
        let mut at = glam::Vec3::ZERO;
        let mut walk = |p: &mut Playback, side: Option<StepSide>| {
            p.set_step_side(side);
            for _ in 0..30 {
                at.x += world_core::collision::SIDE_STEP_SPEED / 60.;
                p.observe_position(at, true, 1. / 60.);
                p.update(true, true, 1. / 60.).unwrap();
            }
            p.pose_state()
        };
        assert_eq!(walk(&mut p, Some(StepSide::Right)), Locomotion::Right);
        assert_eq!(walk(&mut p, Some(StepSide::Left)), Locomotion::Left);
        assert_eq!(walk(&mut p, Some(StepSide::Back)), Locomotion::Back);
        assert_eq!(walk(&mut p, Some(StepSide::Forward)), Locomotion::Run);
        assert_eq!(walk(&mut p, None), Locomotion::Run);
        let frame = |state| character.period(state).unwrap() * 0.3;
        let meshes: Vec<_> = [Locomotion::Left, Locomotion::Right, Locomotion::Run]
            .into_iter()
            .map(|state| character.mesh(state, frame(state)).unwrap())
            .collect();
        assert_ne!(meshes[0], meshes[1]);
        assert_ne!(meshes[0], meshes[2]);
        let Some(gpu) = renderer::Headless::new() else {
            return;
        };
        let output = std::env::var_os("FFXI_SIDE_STEP_CAPTURE").map(std::path::PathBuf::from);
        if let Some(output) = &output {
            std::fs::create_dir(output).unwrap();
        }
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let surface = character.surface().unwrap();
        let eye = glam::Vec3::new(0., 1.5, 4.);
        let vp = renderer::perspective(0.7, 1., 0.05, 100.)
            * glam::Mat4::look_at_rh(eye, glam::Vec3::new(0., 0.85, 0.), glam::Vec3::Y);
        let mut scene = renderer::mesh::MeshRenderer::new(&gpu.device, format);
        let empty = scene.render_offscreen_with_actors(
            &gpu.device,
            &gpu.queue,
            (vp, eye),
            (256, 256),
            &mut [],
            None,
        );
        let mut frames = Vec::new();
        for (mesh, name) in meshes.iter().zip(["left", "right", "run"]) {
            let mut actor = renderer::mesh::MeshRenderer::new(&gpu.device, format);
            actor.upload_dynamic(&gpu.device, &gpu.queue, mesh);
            actor
                .attach_surface(&gpu.device, &gpu.queue, mesh, &surface)
                .unwrap();
            let frame = scene.render_offscreen_with_actors(
                &gpu.device,
                &gpu.queue,
                (vp, eye),
                (256, 256),
                &mut [&mut actor],
                None,
            );
            let drawn = frame
                .pixels
                .as_chunks::<4>()
                .0
                .iter()
                .zip(empty.pixels.as_chunks::<4>().0)
                .filter(|(a, b)| a != b)
                .count();
            assert!(drawn > 500, "{name}: {drawn} body pixels");
            if let Some(output) = &output {
                frame
                    .write_png(&output.join(format!("{name}.png")))
                    .unwrap();
            }
            frames.push(frame.pixels);
        }
        assert_ne!(frames[0], frames[1], "left and right differ on screen");
    }
    /// re880: playback = speed / the loop's natural stride speed up to
    /// the cap, at every Gameplay movement rate; walking stays the walk.
    #[test]
    fn locomotion_playback_follows_stride_speed_and_caps() {
        let at = |speed: f32, scale: f32| gait_at(speed / REFERENCE_SPEED, scale).unwrap();
        // 100 %: run 5 u/s plays at 1, walk 5/3 u/s at 1.
        assert_eq!(at(5., 1.), (Locomotion::Run, 1.));
        let (walk, speed) = at(5. / 3., 1.);
        assert!(walk == Locomotion::Walk && (speed - 1.).abs() < 1e-5);
        // Movement gear (+12 %, +25 %) is followed exactly.
        for boost in [1.12, 1.25] {
            assert!((at(5. * boost, 1.).1 - boost).abs() < 1e-5);
        }
        // 150 %, 200 % (the setting's maximum): the run and the walk play
        // at the cap, and walking stays on the walk loop.
        for scale in [1.5, 2.] {
            assert_eq!(at(5. * scale, scale), (Locomotion::Run, MAX_PLAYBACK));
            assert_eq!(at(5. / 3. * scale, scale), (Locomotion::Walk, MAX_PLAYBACK));
        }
        // 50 %: the run plays slowed (0.5), not as a walk.
        assert_eq!(at(2.5, 0.5), (Locomotion::Run, 0.5));
        let (walk, speed) = at(5. / 6., 0.5);
        assert!(walk == Locomotion::Walk && (speed - 0.5).abs() < 1e-5);
        // Bad scales are the original's.
        assert_eq!(gait_at(0.6, f32::NAN), gait(0.6));
        assert_eq!(gait_at(0.6, 0.), gait(0.6));
        // Never above the cap; the run rises with speed up to it.
        for i in 1..400 {
            let r = i as f32 * 0.01;
            let (kind, speed) = gait(r).unwrap();
            assert!(speed <= MAX_PLAYBACK);
            if kind == Locomotion::Run {
                assert_eq!(speed, r.min(MAX_PLAYBACK));
            }
        }
    }
    #[test]
    fn rate_meter_measures_smooths_and_is_frame_rate_independent() {
        let run = |hz: f32, speed: f32| {
            let mut m = RateMeter::default();
            let mut p = glam::Vec3::ZERO;
            m.observe(p, true, 1. / hz);
            assert_eq!(m.rate(), START_RATE);
            for _ in 0..hz as usize {
                p.x += speed / hz;
                m.observe(p, true, 1. / hz);
            }
            m.rate()
        };
        for hz in [30., 60., 144.] {
            assert!((run(hz, 4.) - 0.8).abs() < 1e-3, "{hz}");
            // A slowed actor (1.5 u/s → r 0.3) settles on the walk loop.
            assert!((run(hz, 1.5) - 0.3).abs() < 1e-3, "{hz}");
        }
        let mut m = RateMeter::default();
        m.observe(glam::Vec3::ZERO, true, 1. / 60.);
        // Teleports do not count; stopping zeroes the rate.
        m.observe(glam::Vec3::splat(50.), true, 1. / 60.);
        assert_eq!(m.rate(), START_RATE);
        m.observe(glam::Vec3::splat(50.), false, 1. / 60.);
        assert_eq!(m.rate(), 0.);
        // One smoothing tick moves a quarter of the way (from the start rate).
        let mut m = RateMeter::default();
        m.observe(glam::Vec3::ZERO, true, 1. / 60.);
        m.observe(glam::Vec3::new(2. / 60., 0., 0.), true, 1. / 60.);
        assert!((m.rate() - 0.7).abs() < 1e-4);
        // Two ticks in one frame count 1 − 0.75² of the gap.
        m.observe(glam::Vec3::new(2. / 60. + 4. / 30., 0., 0.), true, 1. / 30.);
        assert!((m.rate() - (0.7 + 0.4375 * 0.1)).abs() < 1e-4);
        // A start from standing takes the measurement at once.
        m.observe(glam::Vec3::ZERO, false, 1. / 60.);
        m.observe(glam::Vec3::new(1. / 60., 0., 0.), true, 1. / 60.);
        assert!((m.rate() - 0.2).abs() < 1e-4);
    }
    /// re765: the host steps the player on its own 60 Hz ticks, so at a
    /// frame rate other than 60 some frames see no step and some two. At
    /// the Gameplay page's 2x movement (10 u/s) the run loop must still play
    /// at twice its rate (feet do not slide): each step is measured over
    /// the frames since the previous one, and only the smoothed rate is held
    /// at MAX_RATE.
    #[test]
    fn rate_meter_follows_host_steps_at_any_frame_rate() {
        let run = |hz: f64, speed: f32| {
            let mut m = RateMeter::default();
            let mut p = glam::Vec3::ZERO;
            m.observe(p, true, 1. / hz as f32);
            let (mut ticks, mut sum, mut n) = (0u64, 0., 0);
            for frame in 1..=(hz as usize * 3) {
                // Host ticks due by this frame's time.
                let due = (frame as f64 * 60. / hz).floor() as u64;
                while ticks < due {
                    ticks += 1;
                    p.x += speed / 60.;
                }
                m.observe(p, true, 1. / hz as f32);
                if frame > hz as usize {
                    sum += m.rate();
                    n += 1;
                }
            }
            sum / n as f32
        };
        for hz in [30., 45., 60., 75., 144., 165.] {
            for (speed, rate) in [(5., 1.), (10., 2.), (2.5, 0.5), (4., 0.8)] {
                let got = run(hz, speed);
                assert!((got / rate - 1.).abs() < 0.03, "{hz} Hz {speed} u/s: {got}");
            }
        }
        // 2x walking (10/3 u/s) is a run at 0.667, not a slowed run.
        assert!((run(144., 10. / 3.) * 1.5 - 1.).abs() < 0.03);
        // A stop against a wall (no steps while moving) is measured once the
        // position has held for six ticks, not frame by frame.
        let mut m = RateMeter::default();
        m.observe(glam::Vec3::ZERO, true, 1. / 144.);
        m.observe(glam::Vec3::X * 0.1, true, 1. / 144.);
        let moving = m.rate();
        for _ in 0..13 {
            m.observe(glam::Vec3::X * 0.1, true, 1. / 144.);
        }
        assert_eq!(m.rate(), moving);
        for _ in 0..2 {
            m.observe(glam::Vec3::X * 0.1, true, 1. / 144.);
        }
        assert!(m.rate() < moving * 0.2, "{}", m.rate());
    }
    #[test]
    fn owned_slow_motion_walks_at_three_times_the_rate() {
        let Ok(root) = owned_tests::reference_var() else {
            return;
        };
        let mut p =
            Playback::new(AnimatedCharacter::load_hume(std::path::Path::new(&root)).unwrap());
        // Unobserved playback keeps the authored run loop at speed 1.
        p.update(true, true, 0.1).unwrap();
        assert_eq!(p.pose_state(), Locomotion::Run);
        let mut at = glam::Vec3::ZERO;
        p.observe_position(at, true, 0.1);
        for _ in 0..40 {
            at.x += 1.5 / 60.;
            p.observe_position(at, true, 1. / 60.);
        }
        let before = p.frame;
        p.update(true, true, 1. / 60.).unwrap();
        assert_eq!(p.pose_state(), Locomotion::Walk);
        let (_, speed) = gait(0.3).unwrap();
        // The switch restarts the loop, then it advances 30 × 3r per second.
        assert!(before >= 0.);
        let start = p.frame;
        p.update(true, true, 1. / 60.).unwrap();
        assert!(
            (p.frame - start - 0.5 * speed).abs() < 0.02,
            "{}",
            p.frame - start
        );
    }
    #[test]
    fn owned_faces_hair_and_sizes_swap_heads_on_shared_bodies() {
        use super::*;
        use world_core::appearance::{Hair, Size};
        // Private v4 registry with head caches, plus the owned install.
        let (Some(root), Some(path)) = (
            owned_tests::reference(),
            std::env::var_os("FFXI_HEADS_TEST_REGISTRY"),
        ) else {
            return;
        };
        let canonical =
            AnimatedCharacter::load_hume_appearances(std::path::Path::new(&root)).unwrap();
        let registry = std::sync::Arc::new(
            asset_cache::avatar::Registry::read(std::path::Path::new(&path)).unwrap(),
        );
        let mut player = Playback::with_registry(canonical, registry.clone()).unwrap();
        let legacy = player.character().identity().unwrap();
        let plain = player.mesh().unwrap();
        // The implied look is exactly the old presentation.
        assert!(!player
            .select_presentation(Appearance::Default, Appearance::Default.implied_look())
            .unwrap());
        // Hume male Face 1 hair A, small: another head on the same body.
        let small = Look::new(0, Hair::A, Size::Small).unwrap();
        player.update(true, true, 0.25).unwrap();
        let state = player.pose_state();
        assert!(player
            .select_presentation(Appearance::Default, small)
            .unwrap());
        assert_eq!(
            (player.appearance(), player.look()),
            (Appearance::Default, small)
        );
        assert_eq!(player.pose_state(), state, "pose survives the head swap");
        assert_ne!(player.character().identity().unwrap(), legacy);
        let mesh = player.mesh().unwrap();
        assert_eq!(
            mesh.vertices.len(),
            player.surface().unwrap().vertices.len()
        );
        assert_ne!(mesh.vertices.len(), plain.vertices.len());
        // Face 7 hair A returns to the frozen Alternate head.
        let alternate = Appearance::Alternate.implied_look();
        player
            .select_presentation(Appearance::Default, alternate)
            .unwrap();
        assert_eq!(player.appearance(), Appearance::Alternate);
        assert_eq!(player.head(), HumeHead::Alternate);
        if !player.presented() {
            assert_eq!(player.character().identity().unwrap(), legacy);
        }
        // Every race, face and hair presents; bodies keep their identity.
        for appearance in Appearance::ALL.into_iter().filter(|a| !a.is_legacy()) {
            let body = registry.character(appearance).unwrap().identity().unwrap();
            for face in 0..8 {
                for hair in [Hair::A, Hair::B] {
                    let look = Look::new(face, hair, Size::Large).unwrap();
                    player.select_presentation(appearance, look).unwrap();
                    assert_eq!(player.look(), look);
                    let mesh = player.mesh().unwrap();
                    assert_eq!(
                        mesh.vertices.len(),
                        player.surface().unwrap().vertices.len()
                    );
                }
            }
            player
                .select_presentation(appearance, appearance.implied_look())
                .unwrap();
            assert_eq!(player.character().identity().unwrap(), body);
        }
        // Without head caches only the implied heads are offered.
        let bare = std::sync::Arc::new(asset_cache::avatar::Registry::default());
        assert!(!bare.supports_look(
            Appearance::Galka,
            Look::new(3, Hair::B, Size::Small).unwrap()
        ));
        assert!(!bare.supports_look(Appearance::Default, small));
        assert!(bare.supports_look(
            Appearance::Galka,
            Appearance::Galka.implied_look().with_size(Size::Small)
        ));
    }
    #[test]
    fn sidearms_bind_only_the_authored_ranged_reward() {
        use world_core::inventory::Item;
        assert_eq!(
            sidearm_models(None, Some(Item::AuthoredRangedWeapon)),
            vec![(8, 33)]
        );
        assert!(sidearm_models(Some(Item::LauanShield), Some(Item::Shortbow)).is_empty());
        assert!(sidearm_models(None, None).is_empty());
    }
    #[test]
    fn item_table_names_weapon_models_per_body() {
        use world_core::{appearance::BodyKey, inventory::Item};
        assert_eq!(
            table_models(Item::OnionSword, BodyKey::Galka),
            vec![(6, 265)]
        );
        assert_eq!(
            table_models(Item::Cesti, BodyKey::Mithra),
            vec![(6, 126), (7, 126)]
        );
        // Gate S4c engine-authored models (no item keeps a fallback).
        assert_eq!(
            table_models(Item::PaperKnife, BodyKey::Galka),
            vec![(6, 395)]
        );
        assert_eq!(
            table_models(Item::InfernoClaws, BodyKey::Mithra),
            vec![(6, 121), (7, 121)]
        );
        assert!(table_models(Item::BronzeCap, BodyKey::Galka).is_empty());
        assert_eq!(
            table_sidearms(
                Some(Item::BronzeSword),
                Some(Item::MapleShield),
                Some(Item::Shortbow),
                BodyKey::HumeMale
            ),
            vec![(7, 36), (8, 50)]
        );
        // A paired hand-to-hand main holds the sub hand; explicit empty
        // ranged entries draw nothing.
        assert!(table_sidearms(
            Some(Item::Cesti),
            Some(Item::MapleShield),
            Some(Item::DeluxeCarbine),
            BodyKey::Galka
        )
        .is_empty());
    }
    #[test]
    fn debug_wardrobe_outfits_are_checked() {
        use world_core::inventory::Item;
        let outfits = debug_armor("40043,40044,40045,40046,40047; -,14578,-,-,-").unwrap();
        assert_eq!(outfits.len(), 2);
        assert_eq!(outfits[0][0], Some(Item::GallantCoronet));
        assert_eq!(
            outfits[1],
            [None, Some(Item::DancersCasaque), None, None, None]
        );
        for bad in [
            "",
            "40043",
            "40044,40043,-,-,-",
            "x,-,-,-,-",
            "40043,-,-,-,-,-",
        ] {
            assert!(debug_armor(bad).is_err(), "{bad}");
        }
    }
    /// re829 (private, opt-in): every body with a wardrobe dresses in each
    /// of the six Armor 2 sets (re801's GEO/RUN models: Geomancy 308,
    /// Bagua 310, Runeist 338, Futhark 339, Azimuth 341, Erilaz 371) with
    /// all five slots, among them the class-4 highlight block (Elvaan
    /// female Erilaz hands) and the NaN-normal vertex (Galka Azimuth head);
    /// the composed mesh is finite, and the two resident pieces re829
    /// admits. FFXI_ARMOR2_TEST_REGISTRY names a re829 (or later) registry;
    /// with FFXI_ARMOR2_PROOF_DIR (a NEW directory) each dressed body is
    /// also drawn offscreen front and back.
    #[test]
    fn armor2_sets_dress_every_wardrobe_body() {
        use world_core::appearance::Appearance;
        let Some(path) = std::env::var_os("FFXI_ARMOR2_TEST_REGISTRY") else {
            return;
        };
        let registry = std::sync::Arc::new(
            asset_cache::avatar::Registry::read(std::path::Path::new(&path)).unwrap(),
        );
        let dir = std::env::var_os("FFXI_ARMOR2_PROOF_DIR").map(std::path::PathBuf::from);
        if let Some(dir) = &dir {
            std::fs::create_dir(dir).expect("a NEW proof directory");
        }
        let gpu = dir
            .as_ref()
            .map(|_| renderer::Headless::new().expect("the proof needs a GPU"));
        let sets = [
            ("geomancy", 308),
            ("bagua", 310),
            ("runeist", 338),
            ("futhark", 339),
            ("azimuth", 341),
            ("erilaz", 371),
        ];
        let mut dressed = 0;
        let mut bodies = Vec::new();
        for appearance in Appearance::ALL {
            // The Hume and Elvaan bodies dress their original presentation.
            let Some(character) = registry
                .presentation(appearance.body())
                .or_else(|| registry.character(appearance).ok())
                .filter(|c| c.is_original())
            else {
                continue;
            };
            if bodies.contains(&appearance.body()) || registry.wardrobe(appearance.body()).is_none()
            {
                continue;
            }
            bodies.push(appearance.body());
            for (name, model) in sets {
                let mut p = Playback::from_shared(character.clone());
                p.registry = registry.clone();
                p.appearance = appearance;
                assert_eq!(
                    p.dress_models([model; 5], &[]).unwrap(),
                    5,
                    "{appearance:?} {name}"
                );
                let mesh = p.mesh().unwrap();
                assert!(mesh.vertices.iter().all(|v| v
                    .position
                    .iter()
                    .chain(&v.normal)
                    .all(|n| n.is_finite())));
                dressed += 1;
                let (Some(dir), Some(gpu)) = (&dir, &gpu) else {
                    continue;
                };
                let surface = p.surface().unwrap();
                let bounds = mesh.bounds().unwrap();
                let center = glam::Vec3::from(bounds.center());
                let radius = glam::Vec3::from(bounds.size()).length().max(0.1);
                for (view, z) in [("front", 1f32), ("back", -1.)] {
                    let eye = center + glam::Vec3::new(0.35, 0.15, z).normalize() * radius * 1.3;
                    let vp = renderer::perspective(
                        std::f32::consts::FRAC_PI_4,
                        1.,
                        radius * 0.01,
                        radius * 10.,
                    ) * glam::Mat4::look_at_rh(eye, center, glam::Vec3::Y);
                    let mut renderer = renderer::mesh::MeshRenderer::new(
                        &gpu.device,
                        wgpu::TextureFormat::Rgba8UnormSrgb,
                    );
                    renderer.upload_dynamic(&gpu.device, &gpu.queue, &mesh);
                    renderer
                        .attach_surface(&gpu.device, &gpu.queue, &mesh, &surface)
                        .unwrap();
                    let frame =
                        renderer.render_offscreen(&gpu.device, &gpu.queue, vp, eye, 384, 384);
                    assert!(frame.non_background_count() > 0);
                    std::fs::write(
                        dir.join(format!("{appearance:?}-{name}-{view}.png")),
                        frame.png_bytes(),
                    )
                    .unwrap();
                }
            }
        }
        assert_eq!(bodies.len(), 8, "every wardrobe body dresses: {bodies:?}");
        assert_eq!(dressed, 48);
        // The two resident pieces with class-4 blocks refused before re829:
        // Mithra body 22 and the Hume female main weapon 240.
        let mithra = registry.character(Appearance::Mithra).unwrap();
        let mut p = Playback::from_shared(mithra);
        p.registry = registry.clone();
        p.appearance = Appearance::Mithra;
        assert_eq!(p.dress_models([0, 22, 0, 0, 0], &[]).unwrap(), 1);
        let hume = registry
            .presentation(Appearance::HumeFemale.body())
            .unwrap();
        let mut p = Playback::from_shared(hume);
        p.registry = registry.clone();
        p.appearance = Appearance::HumeFemale;
        p.dress_models([0; 5], &[(6, 240)]).unwrap();
        assert_eq!(p.set_weapon_models(&[(6, 240)]), 1);
        assert!(p.weapon_mesh().unwrap().is_some());
    }
    /// re756: a resident's look dresses its armor and weapon models straight
    /// from the server's words; looks without new weapons share their
    /// body's armory, a weapon set's armory is built once.
    #[test]
    fn server_look_models_dress_armor_and_present_weapons() {
        use world_core::appearance::Appearance;
        let Some(path) = std::env::var_os("FFXI_WARDROBE_TEST_REGISTRY") else {
            return;
        };
        let registry = std::sync::Arc::new(
            asset_cache::avatar::Registry::read(std::path::Path::new(&path)).unwrap(),
        );
        let appearance = Appearance::Mithra;
        let character = registry.character(appearance).unwrap();
        let held = registry.wardrobe(appearance.body()).unwrap().models();
        let body = held.iter().find(|(s, m)| *s == 2 && *m != 0).unwrap().1;
        let legs = held.iter().find(|(s, m)| *s == 4 && *m != 0).unwrap().1;
        let fresh = || {
            let mut p = Playback::from_shared(character.clone());
            p.registry = registry.clone();
            p.appearance = appearance;
            p
        };
        let mut a = fresh();
        assert_eq!(a.dress_models([0, body, 0, 0, 0], &[]).unwrap(), 1);
        let mut b = fresh();
        assert_eq!(b.dress_models([0, body, 0, legs, 0], &[]).unwrap(), 2);
        let shared = |p: &Playback| p.character.armory().map(|x| x as *const _);
        assert_eq!(shared(&a), shared(&b));
        assert_eq!(shared(&a), character.armory().map(|x| x as *const _));
        let weapons = [(6, 265), (7, 36)];
        let mut c = fresh();
        assert_eq!(c.dress_models([0, body, 0, 0, 0], &weapons).unwrap(), 3);
        let mut d = fresh();
        assert_eq!(d.dress_models([0, 0, 0, legs, 0], &weapons).unwrap(), 3);
        assert_eq!(shared(&c), shared(&d));
        assert_eq!(c.set_weapon_models(&weapons), 2);
        assert_eq!(c.real_weapons(), &[(6, 265)]);
        assert_eq!(c.sidearms(), &[(7, 36)]);
        assert!(c.weapon_mesh().unwrap().is_some());
        assert!(c.sidearm_mesh().unwrap().is_some());
        // A model no armory holds is not presented.
        assert_eq!(a.set_weapon_models(&[(6, 4095)]), 0);
        assert!(a.real_weapons().is_empty());
    }
    #[test]
    fn wardrobe_dresses_equipped_items_and_undresses() {
        use world_core::{appearance::Appearance, inventory::Item};
        // Private version-6 registry with wardrobes (avatars-v19).
        let Some(path) = std::env::var_os("FFXI_WARDROBE_TEST_REGISTRY") else {
            return;
        };
        let registry = std::sync::Arc::new(
            asset_cache::avatar::Registry::read(std::path::Path::new(&path)).unwrap(),
        );
        for appearance in [Appearance::Mithra, Appearance::TarutaruFemale] {
            let character = registry.character(appearance).unwrap();
            let mut p = Playback::from_shared(character.clone());
            p.registry = registry.clone();
            p.appearance = appearance;
            p.set_equipment([None, None, None], false);
            let parts = character.parts_len();
            let items = [
                Some(Item::BronzeCap),
                Some(Item::BronzeHarness),
                Some(Item::BronzeMittens),
                Some(Item::BronzeSubligar),
                Some(Item::BronzeLeggings),
                Some(Item::OnionSword),
                Some(Item::MapleShield),
                None,
            ];
            assert!(p.needs_dress(&items));
            assert!(p.dress(items).unwrap());
            assert!(!p.needs_dress(&items));
            assert!(!std::sync::Arc::ptr_eq(&p.character, &character));
            assert_ne!(p.surface().unwrap(), character.surface().unwrap());
            p.set_equipment([items[5], items[6], None], true);
            assert_eq!(p.real_weapons(), &[(6, 265)]);
            assert_eq!(p.sidearms(), &[(7, 36)]);
            assert!(p.armament().unwrap().shield);
            for _ in 0..30 {
                p.update_action(false, true, 1. / 60., None, None).unwrap();
            }
            assert!(p.weapon_mesh().unwrap().is_some());
            assert!(p.sidearm_mesh().unwrap().is_some());
            // Gate S4c: swapping armor in place (Gallant -> Dancer's, the
            // gender-specific pair on these female bodies) and a katana with
            // its own bank; each swap is a new composition.
            let before = p.surface().unwrap();
            let gallant = [
                Some(Item::GallantCoronet),
                Some(Item::GallantSurcoat),
                Some(Item::GallantGauntlets),
                Some(Item::GallantBreeches),
                Some(Item::GallantLeggings),
                Some(Item::InitiateKatana),
                None,
                None,
            ];
            assert!(p.dress(gallant).unwrap());
            let gallant_surface = p.surface().unwrap();
            assert_ne!(gallant_surface, before);
            p.set_equipment([gallant[5], None, None], true);
            assert_eq!(p.real_weapons(), &[(6, 310)]);
            for _ in 0..30 {
                p.update_action(false, true, 1. / 60., None, None).unwrap();
            }
            assert!(p.weapon_mesh().unwrap().is_some());
            let mut dancer = gallant;
            dancer[..5].copy_from_slice(&[
                Some(Item::DancersTiara),
                Some(Item::DancersCasaque),
                Some(Item::DancersBangles),
                Some(Item::DancersTights),
                Some(Item::DancersToeShoes),
            ]);
            assert!(p.dress(dancer).unwrap());
            assert_ne!(p.surface().unwrap(), gallant_surface);
            assert_eq!(
                world_core::item_models::visual(
                    Item::DancersCasaque,
                    world_core::loadout::Slot::Body,
                    appearance.body()
                ),
                world_core::item_models::Visual::Model(211)
            );
            p.update_action(false, true, 1. / 60., None, None).unwrap();
            p.mesh().unwrap();
            // Unequipping everything restores the body exactly.
            assert!(p.dress([None; 8]).unwrap());
            p.set_equipment([None, None, None], false);
            assert!(std::sync::Arc::ptr_eq(&p.character, &character));
            assert_eq!(p.character.parts_len(), parts);
            assert!(p.real_weapons().is_empty());
            p.update_action(false, true, 1. / 60., None, None).unwrap();
            p.mesh().unwrap();
        }
    }
    #[test]
    fn ranged_shots_play_the_original_routine_show_the_bow_and_fire_its_sounds() {
        use world_core::{inventory::Item, ranged_combat::Phase};
        // Private cached registry with the ranged routines (avatars-v7).
        let Some(path) = std::env::var_os("FFXI_ARMORY_TEST_REGISTRY") else {
            return;
        };
        let registry = std::sync::Arc::new(
            asset_cache::avatar::Registry::read(std::path::Path::new(&path)).unwrap(),
        );
        let mut bodies: Vec<_> = asset_cache::original_avatar::BODIES
            .into_iter()
            .map(|a| registry.character(a).unwrap())
            .collect();
        bodies.extend(
            registry
                .presentation_bodies()
                .into_iter()
                .map(|b| registry.presentation(b).unwrap()),
        );
        let extent = |m: &MeshData| {
            let first = glam::Vec3::from(m.vertices[0].position);
            m.vertices
                .iter()
                .map(|v| glam::Vec3::from(v.position).distance(first))
                .fold(0., f32::max)
        };
        let mut checked = 0;
        for character in bodies {
            if character
                .armory()
                .and_then(|a| a.shot_routine(&[(8, 33)]))
                .is_none()
            {
                continue;
            }
            let mut p = Playback::from_shared(character.clone());
            p.set_equipment([None, None, Some(Item::AuthoredRangedWeapon)], false);
            let step = |p: &mut Playback, phase: Phase, frames: usize| {
                let mut sounds = 0;
                for _ in 0..frames {
                    p.set_ranged(phase);
                    p.update_action(false, true, 1. / 60., None, None).unwrap();
                    sounds += p.drain_sounds().len();
                }
                sounds
            };
            assert_eq!(step(&mut p, Phase::Idle, 2), 0);
            assert!(p.shot().is_none());
            assert!(extent(&p.sidearm_mesh().unwrap().unwrap()) < 1e-3);
            // Aim: the draw shows the bow (frames 6-7) and fires `lgin`.
            assert_eq!(step(&mut p, Phase::Windup, 60), 1);
            assert!(matches!(p.shot(), Some((ShotPhase::Aim, t)) if (t - 60.).abs() < 0.01));
            assert!(extent(&p.sidearm_mesh().unwrap().unwrap()) > 0.3);
            // Holding past the draw keeps it shown.
            assert_eq!(step(&mut p, Phase::Windup, 120), 0);
            assert!(extent(&p.sidearm_mesh().unwrap().unwrap()) > 0.3);
            // The resolution releases: `kalg`, then `lgot`, then the bow
            // collapses again when `ls06` ends.
            assert_eq!(step(&mut p, Phase::Aftershot, 30), 1);
            assert!(matches!(p.shot(), Some((ShotPhase::Release, _))));
            assert_eq!(step(&mut p, Phase::Aftershot, 70), 1);
            assert!(p.shot().is_none());
            assert_eq!(step(&mut p, Phase::Recovery, 20), 0);
            assert!(extent(&p.sidearm_mesh().unwrap().unwrap()) < 1e-3);
            // A cancelled aim stops at once; no release plays.
            step(&mut p, Phase::Idle, 1);
            step(&mut p, Phase::Windup, 30);
            assert_eq!(step(&mut p, Phase::Recovery, 1), 0);
            assert!(p.shot().is_none());
            // Without the bound ranged model nothing plays.
            p.set_equipment([None, None, None], false);
            step(&mut p, Phase::Windup, 5);
            assert!(p.shot().is_none());
            checked += 1;
        }
        assert!(checked >= 4, "registry lacks the ranged routines");
    }
    #[test]
    fn explicit_weapon75_preserves_instances_and_raw_shield_tags() {
        use asset_cache::action_effects::{holds::ActorHandle, scheduler::VisibilityRequest};
        let Some(path) = std::env::var_os("FFXI_ARMORY_TEST_REGISTRY") else {
            return;
        };
        let registry = asset_cache::avatar::Registry::read(std::path::Path::new(&path)).unwrap();
        let base = registry.character(Appearance::TarutaruMale).unwrap();
        // The normal registry's base armory omits shields. Compose its own
        // verified wardrobe model37 (wep3) into this test-only character.
        let wardrobe = registry
            .wardrobe(world_core::appearance::BodyKey::TarutaruMale)
            .unwrap();
        let character = std::sync::Arc::new(
            wardrobe
                .dress(
                    &base,
                    &asset_cache::original_outfit::Outfit {
                        armor: [0; 5],
                        weapons: vec![(7, 37)],
                    },
                )
                .unwrap(),
        );
        assert!(character
            .armory()
            .unwrap()
            .weapon(7, 37)
            .unwrap()
            .mesh_tags()
            .any(|(_, tag)| tag == *b"wep3"));
        let axe = world_core::artifact_chains::tables()
            .iter()
            .find(|s| {
                s.piece == world_core::artifact_chains::Piece::Weapon
                    && s.chain == world_core::artifact_chains::Chain::Warrior
            })
            .unwrap()
            .item;
        let mut p = Playback::from_shared(character.clone());
        let mut other = Playback::from_shared(character.clone());
        for actor in [&mut p, &mut other] {
            actor.set_armament(Some(axe), true);
            assert_eq!(actor.real_weapons(), &[(6, 79)]);
            assert!(character.armory().unwrap().weapon(7, 37).is_some());
            actor.armed.as_mut().unwrap().sidearms.push((7, 37));
            for _ in 0..240 {
                actor
                    .update_action(false, true, 1. / 60., None, None)
                    .unwrap();
            }
        }
        let before = p.weapon_mesh().unwrap().unwrap();
        let other_before = other.weapon_mesh().unwrap().unwrap();
        assert!(p.equipment_matches([Some(axe), None, None]));
        assert!(!p.equipment_matches([None, None, None]));
        let shield = p.sidearm_mesh().unwrap();
        assert_eq!(before, other_before);
        let actor = ActorHandle {
            entity: 0,
            generation: p.action_generation(),
        };
        let revision = p.bind_weapon_visibility(actor).unwrap();
        assert_eq!(p.bind_weapon_visibility(actor).unwrap(), revision);
        let mut request = VisibilityRequest {
            at: 0,
            source: 0,
            source_life: Some(actor),
            tag: 0,
            hide: true,
            status_filter: 1,
        };
        assert!(p
            .apply_weapon_visibility(request, None, actor, revision)
            .is_err());
        assert_eq!(p.weapon_mesh().unwrap().unwrap(), before);
        assert_eq!(
            p.apply_weapon_visibility(request, Some(0), actor, revision)
                .unwrap(),
            0
        );
        assert_eq!(p.weapon_mesh().unwrap().unwrap(), before);
        assert!(p
            .apply_weapon_visibility(request, Some(1), actor, revision + 1)
            .is_err());
        assert!(
            p.apply_weapon_visibility(request, Some(1), actor, revision)
                .unwrap()
                > 0
        );
        let hidden = p.weapon_mesh().unwrap().unwrap();
        assert_eq!(hidden.indices, before.indices);
        assert_eq!(hidden.vertices.len(), before.vertices.len());
        assert_ne!(hidden.vertices, before.vertices);
        assert_eq!(other.weapon_mesh().unwrap().unwrap(), other_before);
        if let Some(shield) = shield {
            request.tag = 1;
            assert_eq!(
                p.apply_weapon_visibility(request, Some(1), actor, revision)
                    .unwrap(),
                0
            );
            assert_eq!(
                p.sidearm_mesh().unwrap().unwrap(),
                shield,
                "wep3 shield stays unchanged"
            );
        }
        if let Some(dir) = std::env::var_os("FFXI_WEAPON75_PROOF_DIR") {
            let dir = std::path::PathBuf::from(dir);
            std::fs::create_dir(&dir).unwrap();
            let gpu = renderer::Headless::new().expect("weapon75 proof requires GPU");
            let surface = p.weapon_surface().unwrap().unwrap();
            let bounds = before.bounds().unwrap();
            let center = glam::Vec3::from(bounds.center());
            let radius = glam::Vec3::from(bounds.size()).length().max(0.1);
            let eye = center + glam::Vec3::new(0.7, 0.3, 1.).normalize() * radius * 3.;
            let vp =
                renderer::perspective(std::f32::consts::FRAC_PI_4, 1., radius * 0.01, radius * 10.)
                    * glam::Mat4::look_at_rh(eye, center, glam::Vec3::Y);
            let render = |mesh: &MeshData| {
                let mut renderer = renderer::mesh::MeshRenderer::new(
                    &gpu.device,
                    wgpu::TextureFormat::Rgba8UnormSrgb,
                );
                renderer.upload_dynamic(&gpu.device, &gpu.queue, mesh);
                renderer
                    .attach_surface(&gpu.device, &gpu.queue, mesh, &surface)
                    .unwrap();
                renderer.render_offscreen(&gpu.device, &gpu.queue, vp, eye, 384, 384)
            };
            let before_frame = render(&before);
            let after_frame = render(&hidden);
            assert!(before_frame.non_background_count() > after_frame.non_background_count());
            std::fs::write(dir.join("weapon-before.png"), before_frame.png_bytes()).unwrap();
            std::fs::write(dir.join("weapon-hidden.png"), after_frame.png_bytes()).unwrap();
            // Two actual posed actors, each with a body, main weapon and
            // shield. The left actor's explicit request hides only its wep0;
            // the right actor and both wep3 shields retain their meshes.
            let body = p.mesh().unwrap();
            let body_surface = p.surface().unwrap();
            let shield_mesh = p
                .sidearm_mesh()
                .unwrap()
                .expect("proof registry needs composed shield model37");
            let shield_surface = p.sidearm_surface().unwrap().unwrap();
            let body_bounds = body.bounds().unwrap();
            let body_center = glam::Vec3::from(body_bounds.center());
            let body_height = body_bounds.size()[1].max(0.5);
            let spacing = body_height * 0.72;
            let view_center = body_center;
            let eye = view_center + glam::Vec3::new(0., body_height * 0.15, body_height * 4.8);
            let vp = renderer::perspective(
                std::f32::consts::FRAC_PI_4,
                1.,
                body_height * 0.01,
                body_height * 20.,
            ) * glam::Mat4::look_at_rh(eye, view_center, glam::Vec3::Y);
            let scene_render = |left_weapon: &MeshData| {
                let format = wgpu::TextureFormat::Rgba8UnormSrgb;
                let mut scene = renderer::mesh::MeshRenderer::new(&gpu.device, format);
                let mut renderers = Vec::new();
                for (x, weapon) in [(-spacing, left_weapon), (spacing, &other_before)] {
                    for (mesh, material) in [
                        (&body, &body_surface),
                        (weapon, &surface),
                        (&shield_mesh, &shield_surface),
                    ] {
                        let mut renderer = renderer::mesh::MeshRenderer::new(&gpu.device, format);
                        renderer.upload_dynamic(&gpu.device, &gpu.queue, mesh);
                        renderer
                            .attach_surface(&gpu.device, &gpu.queue, mesh, material)
                            .unwrap();
                        renderer
                            .set_model(glam::Mat4::from_translation(glam::Vec3::new(x, 0., 0.)));
                        renderers.push(renderer);
                    }
                }
                let mut refs: Vec<_> = renderers.iter_mut().collect();
                scene.render_offscreen_with_actors(
                    &gpu.device,
                    &gpu.queue,
                    (vp, eye),
                    (512, 512),
                    &mut refs,
                    None,
                )
            };
            let pair_before = scene_render(&before);
            let pair_hidden = scene_render(&hidden);
            assert!(pair_before.non_background_count() > 1000);
            let mut left_changes = 0usize;
            let mut right_changes = 0usize;
            for y in 0..512usize {
                for x in 0..512usize {
                    let at = (y * 512 + x) * 4;
                    if pair_before.pixels[at..at + 4] != pair_hidden.pixels[at..at + 4] {
                        if x < 256 {
                            left_changes += 1;
                        } else {
                            right_changes += 1;
                        }
                    }
                }
            }
            assert!(
                left_changes > 5,
                "the left actor's weapon must be visibly removed"
            );
            assert_eq!(
                right_changes, 0,
                "the separate actor's rendered half must not change"
            );
            std::fs::write(dir.join("actors-before.png"), pair_before.png_bytes()).unwrap();
            std::fs::write(dir.join("actors-hidden.png"), pair_hidden.png_bytes()).unwrap();
            std::fs::write(dir.join("report.txt"), format!("PASS explicit current-generation status-bound wep0 hide; two posed Taru actors with main weapons and wep3 shields; left changed pixels={left_changes}, right changed pixels={right_changes}; no host status inference, world-route or cold restore\n")).unwrap();
        }
        // A successful presentation replacement invalidates the opt-in
        // concrete assembly rather than reusing hide state on a new look.
        p.registry = std::sync::Arc::new(registry);
        p.appearance = Appearance::TarutaruMale;
        p.look = Appearance::TarutaruMale.implied_look();
        assert!(p
            .select_presentation(
                Appearance::TarutaruMale,
                p.look.with_size(world_core::appearance::Size::Small),
            )
            .unwrap());
        assert!(p
            .apply_weapon_visibility(request, Some(1), actor, revision)
            .is_err());
        let revision = p.bind_weapon_visibility(actor).unwrap();
        p.set_equipment([None, None, None], false);
        assert!(p
            .apply_weapon_visibility(request, Some(1), actor, revision)
            .is_err());
    }
    #[test]
    fn armory_bodies_draw_engage_swing_and_stow_real_weapons() {
        use asset_cache::character::Gesture;
        use world_core::inventory::Item;
        // Private cached registry with original armories (cache version 3).
        let Some(path) = std::env::var_os("FFXI_ARMORY_TEST_REGISTRY") else {
            return;
        };
        let registry = std::sync::Arc::new(
            asset_cache::avatar::Registry::read(std::path::Path::new(&path)).unwrap(),
        );
        // The authored Warrior reward is the one bound axe model (79).
        let axe = world_core::artifact_chains::tables()
            .iter()
            .find(|s| {
                s.piece == world_core::artifact_chains::Piece::Weapon
                    && s.chain == world_core::artifact_chains::Chain::Warrior
            })
            .unwrap()
            .item;
        assert_eq!(bound_models(axe), vec![(6, 79)]);
        assert!(bound_models(Item::BronzeSword).is_empty());
        // The four original-clip bodies, plus the original-clip
        // presentations of the calibrated bodies a v5 registry carries.
        let mut bodies: Vec<(String, std::sync::Arc<AnimatedCharacter>)> = [
            Appearance::TarutaruMale,
            Appearance::TarutaruFemale,
            Appearance::Mithra,
            Appearance::Galka,
        ]
        .into_iter()
        .map(|a| (format!("{a:?}"), registry.character(a).unwrap()))
        .collect();
        for body in registry.presentation_bodies() {
            bodies.push((
                format!("presented {body:?}"),
                registry.presentation(body).unwrap(),
            ));
        }
        for (appearance, character) in bodies {
            let mut p = Playback::from_shared(character.clone());
            let bare = p.mesh().unwrap();
            // A prop item keeps the bare-handed bank and draws no real model.
            p.set_armament(Some(Item::BronzeSword), false);
            assert!(p.real_weapons().is_empty());
            assert_eq!(p.armament(), Some(Armament::UNARMED));
            assert_eq!(p.mesh().unwrap(), bare);
            assert!(p.weapon_mesh().unwrap().is_none());
            p.set_armament(Some(axe), false);
            assert_eq!(p.real_weapons(), &[(6, 79)]);
            let surface = p.weapon_surface().unwrap().unwrap();
            let sheathed = p.weapon_mesh().unwrap().unwrap();
            assert_eq!(sheathed.vertices.len(), surface.vertices.len());
            // Sheathed and bare-handed bodies share one pose.
            assert_eq!(p.mesh().unwrap(), bare);
            p.set_armament(Some(axe), true);
            p.update_action(false, true, 1. / 60., None, None).unwrap();
            assert!(matches!(p.stance(), Some(Stance::Drawing(_))));
            for _ in 0..240 {
                p.update_action(false, true, 1. / 60., None, None).unwrap();
            }
            assert_eq!(p.stance(), Some(Stance::Engaged));
            let engaged = p.weapon_mesh().unwrap().unwrap();
            assert_eq!(engaged.indices, sheathed.indices);
            assert_ne!(engaged.vertices, sheathed.vertices);
            // The drawn weapon sits at the weapon hand; sheathed it does not.
            let hand = p
                .hand_attachment()
                .unwrap()
                .transform_point3(glam::Vec3::ZERO);
            let near = |m: &MeshData| {
                m.vertices
                    .iter()
                    .map(|v| glam::Vec3::from(v.position).distance(hand))
                    .fold(f32::INFINITY, f32::min)
            };
            assert!(near(&engaged) < 0.2, "{appearance:?} {}", near(&engaged));
            // The class's own swing differs from the bare-handed strike.
            p.update_action(false, true, 1. / 60., None, Some(12))
                .unwrap();
            assert_eq!(p.gesture.map(|g| g.0), Some(Gesture::Strike));
            let armed_swing = p.mesh().unwrap();
            let mut unarmed = p.clone();
            unarmed.armed.as_mut().unwrap().armament = Armament::UNARMED;
            assert_ne!(armed_swing, unarmed.mesh().unwrap());
            // Each new strike takes the next swing routine of the bank; the
            // same phase of the next swing differs when the bank has more.
            let swings = character
                .armory()
                .unwrap()
                .bank(p.armament().unwrap().class)
                .unwrap()
                .swings()
                .len();
            assert_eq!(p.armed.as_ref().unwrap().swing, 0);
            p.update_action(false, true, 1. / 60., None, Some(20))
                .unwrap();
            assert_eq!(p.armed.as_ref().unwrap().swing, 0, "same strike");
            p.update_action(false, true, 1. / 60., None, Some(12))
                .unwrap();
            assert_eq!(p.armed.as_ref().unwrap().swing, 1, "restarted strike");
            // Same pose and phase: swing n and swing n + bank size coincide.
            let posed = |swing: u8| {
                let mut q = p.clone();
                q.armed.as_mut().unwrap().swing = swing;
                q.mesh().unwrap()
            };
            assert_eq!(posed(0), posed(swings as u8));
            if swings > 1 {
                assert_ne!(posed(0), posed(1), "{appearance:?}");
            }
            p.update_action(false, true, 1. / 60., None, None).unwrap();
            for _ in 0..4 {
                p.update_action(false, true, 1. / 60., None, Some(12))
                    .unwrap();
                p.update_action(false, true, 1. / 60., None, None).unwrap();
            }
            // Six strikes later the rotation is back at the first swing.
            p.update_action(false, true, 1. / 60., None, Some(12))
                .unwrap();
            assert_eq!(p.armed.as_ref().unwrap().swing, 0);
            // The authored ranged reward draws its real model as a sidearm
            // (registries baked with the second armory format); the ranged
            // bones are hidden by every selected clip, so it collapses.
            if character.armory().unwrap().weapon(8, 33).is_some() {
                let body = p.mesh().unwrap();
                p.set_equipment([Some(axe), None, Some(Item::AuthoredRangedWeapon)], true);
                assert_eq!(p.real_weapons(), &[(6, 79)]);
                assert_eq!(p.sidearms(), &[(8, 33)]);
                assert_eq!(p.mesh().unwrap(), body);
                let mesh = p.sidearm_mesh().unwrap().unwrap();
                let surface = p.sidearm_surface().unwrap().unwrap();
                assert_eq!(mesh.vertices.len(), surface.vertices.len());
                assert!(mesh.vertices.iter().all(|v| {
                    glam::Vec3::from(v.position)
                        .distance(glam::Vec3::from(mesh.vertices[0].position))
                        < 1e-4
                }));
                p.set_equipment([Some(axe), None, None], true);
                assert!(p.sidearms().is_empty());
                assert!(p.sidearm_mesh().unwrap().is_none());
            }
            p.set_armament(Some(axe), false);
            p.update_action(false, true, 1. / 60., None, None).unwrap();
            assert!(matches!(p.stance(), Some(Stance::Stowing(_))));
            for _ in 0..240 {
                p.update_action(false, true, 1. / 60., None, None).unwrap();
            }
            assert_eq!(p.stance(), Some(Stance::Sheathed));
            assert_eq!(p.weapon_mesh().unwrap().unwrap().indices, sheathed.indices);
        }
    }
    /// Stage S3n bodies of the private registry (avatars-v8).
    fn blend_bodies() -> Vec<(String, std::sync::Arc<AnimatedCharacter>)> {
        let Some(path) = std::env::var_os("FFXI_ARMORY_TEST_REGISTRY") else {
            return Vec::new();
        };
        let registry = asset_cache::avatar::Registry::read(std::path::Path::new(&path)).unwrap();
        let mut bodies: Vec<_> = asset_cache::original_avatar::BODIES
            .into_iter()
            .map(|a| (format!("{a:?}"), registry.character(a).unwrap()))
            .collect();
        for body in registry.presentation_bodies() {
            bodies.push((
                format!("presented {body:?}"),
                registry.presentation(body).unwrap(),
            ));
        }
        bodies
    }
    #[test]
    fn owned_action_slot5_host_phase_orders_overlaps_and_pause_runs_no_service() {
        use asset_cache::action_effects::reactions::{Owner, Playback as Reaction, Slot};
        let owner = Owner {
            generation: 7,
            model: 9,
        };
        let clip = formats::motion::Motion {
            tag: *b"dfi6",
            record_offset: 0,
            header_word: 0,
            frame_count: 2,
            timing: 1.,
            bones: Vec::new().into(),
        };
        let a = Reaction {
            family: *b"dfi?",
            amplitude: 0.2,
            rate: 1.,
            loops: 2,
            blend_in: 1.,
            blend_out: 36.,
        };
        let mut phase = NativeReactions {
            slot: Slot::new(owner),
            at: 100,
        };
        phase
            .slot
            .start(
                owner,
                &clip,
                a,
                NativeBank {
                    class: None,
                    model: None,
                },
            )
            .unwrap();
        phase.advance_to(130).unwrap();
        let mut b = a;
        b.amplitude = 0.8;
        b.blend_in = 4.;
        b.blend_out = 48.;
        phase
            .slot
            .start(
                owner,
                &clip,
                b,
                NativeBank {
                    class: Some(3),
                    model: None,
                },
            )
            .unwrap();
        phase.advance_to(131).unwrap();
        let view = phase.slot.presentation().unwrap();
        assert_eq!(
            view.layers.len(),
            2,
            "scheduled overlap must preserve both captured target banks"
        );
        assert_eq!(view.layers[0].binding.class, None);
        assert_eq!(view.layers[1].binding.class, Some(3));
        let frozen = phase.clone();
        phase.advance_to(131).unwrap();
        assert_eq!(
            phase, frozen,
            "same host phase is a pause, not a native dt0 service"
        );
        assert!(phase.advance_to(130).is_err());
        assert_eq!(
            phase, frozen,
            "late history cannot flatten or rewind a live slot"
        );
        phase.advance_to(200).unwrap();
        assert!(phase.slot.is_empty());
    }
    #[test]
    fn owned_action_slot5_appearance_swap_drops_retained_model_before_rebinding() {
        let bodies = blend_bodies();
        if bodies.len() < 2 {
            return;
        }
        let old = &bodies[0].1;
        let new = &bodies
            .iter()
            .find(|(_, c)| !std::sync::Arc::ptr_eq(c, old))
            .unwrap()
            .1;
        let mut p = Playback::from_shared(old.clone());
        p.update(false, true, 1. / 60.).unwrap();
        p.set_action_tick(100);
        let request = asset_cache::action_effects::scheduler::ResolvedReaction {
            family: *b"dfi?",
            slot: 5,
            authored_duration: 27,
            fields: vec![
                0.2f32.to_bits(),
                1f32.to_bits(),
                2,
                1f32.to_bits(),
                36f32.to_bits(),
                1,
                0,
            ],
        };
        assert!(p
            .native_react(&request, p.action_generation(), 100)
            .unwrap());
        {
            let view = p
                .native_reaction
                .as_ref()
                .unwrap()
                .slot
                .presentation()
                .unwrap();
            assert!(std::sync::Arc::ptr_eq(
                view.layers[0].binding.model.as_ref().unwrap(),
                old
            ));
        }
        // Simulate the resource replacement part of an appearance transaction;
        // no old blend pose may be reused across different skeletons.
        p.character = new.clone();
        p.layers = None;
        p.pose = None;
        p.newest_pose = None;
        let retained = std::sync::Arc::strong_count(old);
        p.set_action_tick(101);
        p.update(false, true, 1. / 60.).unwrap();
        assert!(
            p.native_reaction.is_none(),
            "new model must not inherit old slot5 resource bindings"
        );
        assert_eq!(
            std::sync::Arc::strong_count(old) + 1,
            retained,
            "old model's retained controller reference must release exactly once"
        );
        assert!(p
            .native_react(&request, p.action_generation(), 101)
            .unwrap());
        let view = p
            .native_reaction
            .as_ref()
            .unwrap()
            .slot
            .presentation()
            .unwrap();
        assert!(std::sync::Arc::ptr_eq(
            view.layers[0].binding.model.as_ref().unwrap(),
            new
        ));
    }
    #[test]
    fn owned_action_native_reaction_uses_recipient_bank_host_phase_and_generation() {
        use asset_cache::action_effects::scheduler::ResolvedReaction;
        for (name, character) in blend_bodies() {
            let mut p = Playback::from_shared(character.clone());
            p.update(false, true, 1. / 60.).unwrap();
            let request = ResolvedReaction {
                family: *b"dfi?",
                slot: 5,
                authored_duration: 27,
                fields: vec![
                    0.2f32.to_bits(),
                    1f32.to_bits(),
                    2,
                    1f32.to_bits(),
                    36f32.to_bits(),
                    1,
                    0,
                ],
            };
            p.set_action_tick(100);
            let generation = p.action_generation();
            assert!(!p
                .native_react(&request, generation.wrapping_add(1), 100)
                .unwrap());
            assert!(!p.native_react(&request, generation, 101).unwrap());
            assert!(p.native_react(&request, generation, 100).unwrap(), "{name}");
            assert_eq!(
                p.native_reaction
                    .as_ref()
                    .unwrap()
                    .slot
                    .samples()
                    .last()
                    .unwrap()
                    .binding
                    .class,
                None
            );
            let base = character.sample_locomotion(Locomotion::Idle, 0.).unwrap();
            let command = p
                .native_reaction
                .as_ref()
                .unwrap()
                .slot
                .samples()
                .last()
                .unwrap()
                .command;
            let at_zero = character
                .native_reaction(&base, command, None, 0.)
                .unwrap()
                .unwrap();
            let target_zero = character
                .reaction_target(&base, Reaction::Damage, true, None, 0.)
                .unwrap();
            assert_eq!(
                at_zero,
                base.mix_original(&target_zero, 0.2).unwrap(),
                "oldest native slot5 layer uses base weight; no extra generic rise multiplier"
            );
            let reacted = character
                .native_reaction(&base, command, None, 2.)
                .unwrap()
                .unwrap();
            assert_ne!(
                reacted, base,
                "{name}: native front overlay must change actual bones"
            );
            let mut back = request.clone();
            back.family = *b"dbi?";
            let back = asset_cache::action_effects::reactions::Playback::decode(&back).unwrap();
            assert_ne!(
                character
                    .native_reaction(&base, back, None, 2.)
                    .unwrap()
                    .unwrap(),
                reacted,
                "{name}: front/back must select separate owned clips"
            );
            // Repeating a frozen host phase changes no native clock, even if
            // renderer updates continue. A legacy HP gesture cannot duplicate slot5.
            p.set_action_tick(102);
            p.update(false, true, 1. / 60.).unwrap();
            let frozen_pose = p.pose.clone();
            let clock = p.native_reaction.clone().unwrap();
            p.react(Reaction::Damage, false);
            assert!(p.reaction.is_none());
            p.update(false, false, 1. / 60.).unwrap();
            assert_eq!(p.native_reaction, Some(clock));
            assert_eq!(
                p.pose, frozen_pose,
                "frozen host phase retains exact sampled bones"
            );
            assert!(
                p.native_react(&request, generation, 102).unwrap(),
                "overlap must use a new layer rather than flatten the predecessor"
            );
            assert!(
                p.native_reaction
                    .as_ref()
                    .unwrap()
                    .slot
                    .presentation()
                    .unwrap()
                    .layers
                    .len()
                    <= 3
            );
            p.native_reaction = None;
            let mut alternate = request.clone();
            alternate.family = *b"dfm?";
            assert!(
                p.native_react(&alternate, generation, 100).is_err(),
                "{name}: absent alternate bank must not fall back to dfi6"
            );
            let axe = world_core::artifact_chains::tables()
                .iter()
                .find(|s| {
                    s.piece == world_core::artifact_chains::Piece::Weapon
                        && s.chain == world_core::artifact_chains::Chain::Warrior
                })
                .unwrap()
                .item;
            p.set_armament(Some(axe), true);
            for _ in 0..200 {
                p.advance_stance(1.).unwrap();
            }
            let class = p.reaction_class().unwrap();
            assert!(p.native_react(&request, generation, 100).unwrap());
            assert_eq!(
                p.native_reaction
                    .as_ref()
                    .unwrap()
                    .slot
                    .samples()
                    .last()
                    .unwrap()
                    .binding
                    .class,
                Some(class)
            );
            p.set_armament(None, false);
            assert_eq!(
                p.native_reaction
                    .as_ref()
                    .unwrap()
                    .slot
                    .samples()
                    .last()
                    .unwrap()
                    .binding
                    .class,
                Some(class),
                "{name}: a running native clip retains the dispatch bank"
            );
            p.set_action_tick(1000);
            p.update(false, true, 1. / 60.).unwrap();
            assert!(
                p.native_reaction.is_none(),
                "host age retires finite native overlay"
            );
            p.set_action_tick(102);
            assert!(p.native_react(&request, generation, 100).unwrap());
            p.set_action_scene(Some(2));
            assert!(
                p.native_reaction.is_none(),
                "scene ownership change retires slot5"
            );
            assert!(p.native_react(&request, generation, 100).unwrap());
            p.set_action_tick(99);
            assert!(
                p.native_reaction.is_none(),
                "clock rewind retires old slot5 owner"
            );
        }
    }
    #[test]
    fn original_locomotion_crossfades_sixteen_ticks_phase_matched() {
        // SPEC-motion-blend §1.1-§1.3: idle → run rises linearly over 16
        // ticks, keeps the footfall phase; a speed change alone restarts
        // nothing; the old layer retires after the blend.
        for (name, character) in blend_bodies() {
            let mut p = Playback::from_shared(character.clone());
            let tick = 1. / 60.;
            for _ in 0..30 {
                p.update(false, true, tick).unwrap();
            }
            assert_eq!(p.transition_fraction(), None, "{name}");
            let idle_phase = p.frame / character.period(Locomotion::Idle).unwrap();
            let idle = p.mesh().unwrap();
            p.update(true, true, tick).unwrap();
            assert_eq!(p.pose_state(), Locomotion::Run);
            assert_eq!(p.transition_fraction(), Some(1. / 16.), "{name}");
            // Phase matched: the run starts near the idle's phase (plus the
            // advance predicted over the blend), not from frame 0.
            let run = character.period(Locomotion::Run).unwrap();
            let expected = character
                .phase_matched(
                    Locomotion::Idle,
                    idle_phase * character.period(Locomotion::Idle).unwrap(),
                    Locomotion::Run,
                    1.,
                    16,
                )
                .unwrap();
            // Unmeasured movement runs at speed 1.
            let advanced = (expected + 1.).rem_euclid(run);
            assert!(
                (p.frame - advanced).abs() < 1e-3,
                "{name} {} {advanced}",
                p.frame
            );
            let first = p.mesh().unwrap();
            assert_ne!(first, idle);
            for step in 2..=16 {
                p.update(true, true, tick).unwrap();
                if step < 16 {
                    let w = p.transition_fraction().unwrap();
                    assert!((w - step as f32 / 16.).abs() < 1e-5, "{name} {step} {w}");
                }
            }
            assert_eq!(p.transition_fraction(), None, "{name} settles at 16");
            // Speed only: the run keeps its layer.
            p.meter = Some(RateMeter {
                rate: 2.,
                last: None,
                held: 0.,
            });
            p.update(true, true, tick).unwrap();
            assert_eq!(p.transition_fraction(), None, "{name}");
            // Rest takes 10 ticks in, 20 back (spec table); death 16.
            if character.has_body_states() {
                p.body = Some(Body::Rest);
                p.update(false, true, tick).unwrap();
                assert_eq!(p.transition_fraction(), Some(0.1), "{name}");
                for _ in 0..10 {
                    p.update(false, true, tick).unwrap();
                }
                p.body = Some(Body::Ready);
                p.update(false, true, tick).unwrap();
                // Stage S3o: standing up plays `res2` (10 in); without the
                // cached routines rest returns over 20.
                let stand = if character.states().is_some() {
                    10.
                } else {
                    20.
                };
                assert_eq!(p.transition_fraction(), Some(1. / stand), "{name}");
                p.body = Some(Body::Downed);
                p.update(false, true, tick).unwrap();
                // The death clip's own blend-in (HumeM 16, Galka 0 = a cut).
                let death = character
                    .states()
                    .map_or(16, |s| s.routine(Act::Death).steps()[0].blend_in());
                // A cut is fully in after its one tick (older layers may
                // still be retiring).
                match death {
                    0 | 1 => assert!(matches!(p.transition_fraction(), None | Some(1.)), "{name}"),
                    b => assert_eq!(p.transition_fraction(), Some(1. / f32::from(b)), "{name}"),
                }
            }
        }
    }
    #[test]
    fn original_draw_swing_and_stow_follow_their_routine_commands() {
        use asset_cache::character::Gesture;
        let axe = world_core::artifact_chains::tables()
            .iter()
            .find(|s| {
                s.piece == world_core::artifact_chains::Piece::Weapon
                    && s.chain == world_core::artifact_chains::Chain::Warrior
            })
            .unwrap()
            .item;
        let tick = 1. / 60.;
        for (name, character) in blend_bodies() {
            let mut p = Playback::from_shared(character.clone());
            p.set_armament(Some(axe), true);
            let armament = p.armament().unwrap();
            let draw = character.stance_command(armament, true).unwrap();
            let stow = character.stance_command(armament, false).unwrap();
            assert!(draw.duration > 0 && draw.blend_in > 0, "{name} {draw:?}");
            // Draw: blends in over its blend-in, plays its D ticks.
            p.update(false, true, tick).unwrap();
            assert!(matches!(p.stance(), Some(Stance::Drawing(_))));
            assert_eq!(
                p.transition_fraction(),
                Some(1. / f32::from(draw.blend_in)),
                "{name}"
            );
            let mut ticks = 1;
            while matches!(p.stance(), Some(Stance::Drawing(_))) {
                p.update(false, true, tick).unwrap();
                ticks += 1;
            }
            // Entered at t = 0, so D ticks of draw take D + 1 updates.
            assert_eq!(ticks, usize::from(draw.duration) + 1, "{name} D");
            // Back to the battle stance over the draw's blend-out.
            assert_eq!(
                p.transition_fraction(),
                Some(1. / f32::from(draw.blend_out.max(1))),
                "{name}"
            );
            for _ in 0..30 {
                p.update(false, true, tick).unwrap();
            }
            // Swing: started by the world, played for D + blend-out.
            let window = character.strike_ticks(Some(p.armed.as_ref().unwrap().posed()));
            p.update_action(false, true, tick, None, Some(1)).unwrap();
            let window = window.unwrap();
            assert!(window > 60., "{name} {window}");
            // The swing blends in over its blend-in: its first update is a
            // partial pose of the swing.
            let before = {
                let mut q = p.clone();
                q.gesture = None;
                q.mesh().unwrap()
            };
            assert_ne!(p.mesh().unwrap(), before, "{name}");
            let mut frames = 1;
            while p.gesture.is_some() {
                assert_eq!(p.gesture.unwrap().0, Gesture::Strike);
                p.update_action(false, true, tick, None, None).unwrap();
                frames += 1;
                assert!(frames < 400);
            }
            assert!(
                (frames as f32 - window).abs() <= 1.,
                "{name} {frames} {window}"
            );
            // Stow: in over its blend-in, D ticks, back over its blend-out.
            p.set_armament(Some(axe), false);
            p.update(false, true, tick).unwrap();
            assert!(matches!(p.stance(), Some(Stance::Stowing(_))));
            assert_eq!(
                p.transition_fraction(),
                Some(1. / f32::from(stow.blend_in.max(1))),
                "{name}"
            );
            let mut ticks = 1;
            while matches!(p.stance(), Some(Stance::Stowing(_))) {
                p.update(false, true, tick).unwrap();
                ticks += 1;
            }
            assert_eq!(ticks, usize::from(stow.duration) + 1, "{name} stow D");
            assert_eq!(p.stance(), Some(Stance::Sheathed));
            assert_eq!(
                p.transition_fraction(),
                Some(1. / f32::from(stow.blend_out.max(1))),
                "{name}"
            );
        }
    }
    /// Stage S4b: a level change shows the owned Paladin (up) / Dark Knight
    /// (down) job-emote particles without their motion, props or sounds,
    /// then ends.
    #[test]
    fn level_changes_show_their_owned_particles_then_end() {
        let Some(path) = std::env::var_os("FFXI_ARMORY_TEST_REGISTRY") else {
            return;
        };
        let registry = asset_cache::avatar::Registry::read(std::path::Path::new(&path)).unwrap();
        let tick = 1. / 60.;
        let mut checked = 0;
        for appearance in asset_cache::original_avatar::BODIES {
            let character = registry.character(appearance).unwrap();
            if character.original_emote_routine(LEVEL_UP_EFFECT).is_none() {
                continue;
            }
            for up in [true, false] {
                let mut p = Playback::from_shared(character.clone());
                p.update_action(false, true, tick, None, None).unwrap();
                assert!(p.emote_show().unwrap().is_none());
                p.play_level_effect(up);
                let mut most = 0;
                let mut ticks = 0;
                while p.level_fx.is_some() {
                    p.update_action(false, true, tick, None, None).unwrap();
                    if let Some(show) = p.emote_show().unwrap() {
                        assert!(show.props.is_empty() && show.alpha == 1.);
                        most = most.max(show.particles.len());
                    }
                    ticks += 1;
                    assert!(ticks < 2000);
                }
                assert!(most > 0, "{appearance:?} up={up}: particles drawn");
                assert!(p.drain_emote_sounds().is_empty(), "silent");
                assert!(p.emote_show().unwrap().is_none(), "ended");
                checked += 1;
            }
        }
        assert!(checked >= 2, "{checked}");
    }
    /// Stage S4b: a spell's engine-authored family replaces the generic
    /// cast: white casts loop `mw0?` (D 93) and release `sswh`; a new cast
    /// takes a new family; without the cache the generic `cast` plays.
    #[test]
    fn spell_families_play_their_own_cast_and_release() {
        use asset_cache::original_cast::Family;
        let (Some(path), Some(root)) = (
            std::env::var_os("FFXI_ARMORY_TEST_REGISTRY"),
            owned_tests::reference(),
        ) else {
            return;
        };
        let registry = asset_cache::avatar::Registry::read(std::path::Path::new(&path)).unwrap();
        let motions = std::sync::Arc::new(
            asset_cache::original_cast::load_all(std::path::Path::new(&root)).unwrap(),
        );
        let tick = 1. / 60.;
        let mut checked = 0;
        for appearance in asset_cache::original_avatar::BODIES {
            let character = registry.character(appearance).unwrap();
            let Some(states) = character.states() else {
                continue;
            };
            let mut p = Playback::from_shared(character.clone());
            p.appearance = appearance;
            p.install_cast_motions(Some(&motions));
            for _ in 0..20 {
                p.update(false, true, tick).unwrap();
            }
            p.set_cast_family(Some(Family::White));
            p.set_cast(CastPhase::Casting);
            p.update_action(false, true, tick, None, Some(0)).unwrap();
            assert_eq!(p.act().map(|a| a.0), Some(Act::Cast), "{appearance:?}");
            let white = p.cast_override().expect("white family applied");
            assert_eq!(white.routine(Act::Cast).steps()[0].family(), *b"mw0");
            assert_eq!(white.routine(Act::Cast).steps()[0].duration(), 93);
            assert_eq!(p.transition_fraction(), Some(1. / 16.));
            for _ in 0..100 {
                p.update_action(false, true, tick, None, Some(3)).unwrap();
            }
            p.set_cast_family(Some(Family::Black));
            p.set_cast(CastPhase::Released);
            p.update(false, true, tick).unwrap();
            assert_eq!(p.act(), Some((Act::Release, 0, 0.)));
            assert_eq!(
                p.cast_override().unwrap().routine(Act::Release).steps()[0].family(),
                *b"mw1",
                "the release keeps the cast's family"
            );
            let length = white.routine(Act::Release).length();
            for _ in 0..length {
                p.update(false, true, tick).unwrap();
            }
            assert!(p.act().is_none(), "{appearance:?}");
            // The next cast takes the new family.
            p.set_cast(CastPhase::Casting);
            p.update_action(false, true, tick, None, Some(0)).unwrap();
            assert_eq!(
                p.cast_override().unwrap().routine(Act::Cast).steps()[0].family(),
                *b"mb0"
            );
            // Generic without a family.
            let mut q = Playback::from_shared(character.clone());
            q.set_cast(CastPhase::Casting);
            q.update_action(false, true, tick, None, Some(0)).unwrap();
            assert!(q.cast_override().is_none());
            assert_eq!(q.act().map(|a| a.0), Some(Act::Cast));
            assert_eq!(states.routine(Act::Cast).steps()[0].family(), *b"mb0");
            checked += 1;
        }
        assert!(checked >= 4, "{checked} original bodies");
    }
    /// A conquest guard's Signet: the white magic release an event gives a
    /// body plays on the event's clock, moves it, and leaves it its own.
    #[test]
    fn owned_event_release_plays_the_white_finish_and_returns() {
        use asset_cache::original_cast::Family;
        use asset_cache::original_states::Act;
        let Some(root) = owned_tests::install() else {
            return;
        };
        let root = std::path::Path::new(&root);
        let motions = std::sync::Arc::new(asset_cache::original_cast::load_all(root).unwrap());
        let tick = 1. / 60.;
        for appearance in [
            Appearance::Galka,
            Appearance::Mithra,
            Appearance::TarutaruMale,
        ] {
            let body = asset_cache::original_avatar::load(root, appearance).unwrap();
            let mut p = Playback::new(body);
            p.appearance = appearance;
            for _ in 0..20 {
                p.update(false, true, tick).unwrap();
            }
            let idle = p.pose.clone().unwrap().checkpoint_joints();
            assert!(!p.set_event_release(None, Some((Family::White, 0.))));
            let mut played = 0;
            while p.set_event_release(Some(&motions), Some((Family::White, played as f32))) {
                p.set_dialogue(false);
                p.update_action(false, true, tick, None, None).unwrap();
                assert_eq!(p.act().map(|a| a.0), Some(Act::Release), "{appearance:?}");
                let states = p.cast_override().unwrap();
                assert_eq!(states.routine(Act::Release).steps()[0].family(), *b"mw1");
                played += 1;
                if played == 30 {
                    assert_ne!(p.pose.clone().unwrap().checkpoint_joints(), idle);
                }
                assert!(played < 600);
            }
            // Two clips of a second each.
            assert!(played >= 100, "{appearance:?} {played}");
            assert!(p.act().is_none());
            p.update(false, true, tick).unwrap();
            assert!(p.act().is_none());
        }
    }
    /// re714: an owned action's op 0x05 clips play on every original body
    /// of the registry: Berserk's `cm0?` (the movement file's) cuts in over
    /// one tick and holds its D; `cm1?` follows and returns to the stance
    /// over its blend-out 20 once played; Fast Blade's `b10?` comes from its
    /// own bank. A stale generation or a request not yet due is not taken,
    /// and a swing is suppressed while a clip plays.
    #[test]
    fn owned_action_clips_play_on_every_registry_body_and_return() {
        let (Some(path), Some(root)) = (
            std::env::var_os("FFXI_ARMORY_TEST_REGISTRY"),
            owned_tests::reference(),
        ) else {
            return;
        };
        use asset_cache::action_effects::{self as fx, scheduler as vm};
        let root = std::path::Path::new(&root);
        let registry = asset_cache::avatar::Registry::read(std::path::Path::new(&path)).unwrap();
        let mut cache = fx::Cache::default();
        let mut files = std::collections::BTreeMap::new();
        for race in formats::pc_tables::LookRace::ALL {
            for (category, action, animation) in [(6, 31, 0), (3, 32, 32)] {
                let entry = fx::bake(root, race, category, action, animation).unwrap().0;
                files.insert((race as u8, category), entry.slot);
                cache.entries.push(entry);
            }
        }
        let (set, report) = asset_cache::action_motions::bake(root, &cache).unwrap();
        assert!(report.is_empty(), "{report:?}");
        let set = std::sync::Arc::new(set);
        let request = |tag: &[u8; 4], duration, blend_in, blend_out| vm::MotionRequest {
            at: 0,
            actor: 0,
            life: None,
            swapped: false,
            program: *b"main",
            resource: 0,
            tag: *tag,
            duration,
            blend_in,
            blend_out,
            loops: 1,
            half: 0,
        };
        let tick = 1. / 60.;
        let mut checked = 0;
        let mut races = std::collections::BTreeSet::new();
        for appearance in Appearance::ALL {
            // Hume and Elvaan play on the registry's original-clip
            // presentation of their body (as `select_presentation` does).
            let Some(character) = registry
                .presentation(appearance.body())
                .or_else(|| registry.character(appearance).ok())
            else {
                continue;
            };
            if !character.is_original() || character.states().is_none() {
                continue;
            }
            let race = look_race(appearance.body()) as u8;
            let mut p = Playback::from_shared(character.clone());
            p.appearance = appearance;
            p.set_action_tick(100);
            for _ in 0..20 {
                p.update(false, true, tick).unwrap();
            }
            let idle = p.pose.clone().unwrap().checkpoint_joints();
            let generation = p.action_generation();
            let file = files[&(race, 6)];
            let cm0 = request(b"cm0?", 60, 0, 0);
            assert_eq!(
                p.play_action_motion(&cm0, file, generation, 100),
                Err("no action motion cache".into())
            );
            p.install_action_motions(Some(&set));
            assert_eq!(
                p.play_action_motion(&cm0, file, generation + 1, 100),
                Ok(false)
            );
            assert_eq!(p.play_action_motion(&cm0, file, generation, 101), Ok(false));
            assert_eq!(p.play_action_motion(&cm0, file, generation, 100), Ok(true));
            p.update_action(false, true, tick, None, Some(0)).unwrap();
            assert!(
                p.strike.is_none(),
                "{appearance:?}: the clip replaces the swing"
            );
            assert_eq!(p.transition_fraction(), None, "blend-in 0 is one tick");
            for _ in 0..30 {
                p.update(false, true, tick).unwrap();
            }
            assert_eq!(p.action_motion().map(|m| m.0), Some(*b"cm0"));
            let posed = p.pose.clone().unwrap().checkpoint_joints();
            assert_ne!(posed, idle, "{appearance:?}: the body takes the clip");
            let cm1 = request(b"cm1?", 128, 0, 20);
            p.set_action_tick(160);
            assert_eq!(p.play_action_motion(&cm1, file, generation, 160), Ok(true));
            for _ in 0..128 {
                p.update(false, true, tick).unwrap();
            }
            assert!(p.action_motion().is_none(), "{appearance:?}: played once");
            assert_eq!(p.transition_fraction(), Some(1. / 20.), "returns over 20");
            for _ in 0..40 {
                p.update(false, true, tick).unwrap();
            }
            assert_eq!(
                p.pose.clone().unwrap().checkpoint_joints().len(),
                idle.len()
            );
            // The weapon skill's own bank.
            let b10 = request(b"b10?", 30, 10, 20);
            assert_eq!(
                p.play_action_motion(&b10, files[&(race, 3)], generation, 160),
                Ok(true),
                "{appearance:?}"
            );
            assert!(p
                .play_action_motion(&b10, files[&(race, 6)], generation, 160)
                .unwrap_err()
                .contains("absent"));
            races.insert(race);
            checked += 1;
        }
        // A packaged registry presents all eight races on original bodies.
        assert_eq!(races.len(), 8, "{races:?}");
        assert!(checked >= 8);
    }
    /// Stage S3o (SPEC-motion-blend §1.6): rest sits down (`rx0?` over its
    /// D, then the `rx1?` loop) and stands up (`rx2?` 56 ticks, back over
    /// 20); death falls then blends into the corpse loop and settles; a
    /// cast loops `mb0?`, its release plays `ssbk` to 180 and returns over
    /// 15; an interrupted cast stops over 10; hits flinch and guards lean
    /// toward their overlay pose and fade.
    #[test]
    fn original_rest_death_cast_and_reactions_follow_their_routines() {
        let tick = 1. / 60.;
        let axe = world_core::artifact_chains::tables()
            .iter()
            .find(|s| {
                s.piece == world_core::artifact_chains::Piece::Weapon
                    && s.chain == world_core::artifact_chains::Chain::Warrior
            })
            .unwrap()
            .item;
        let fraction = |b: u16| (b > 1).then(|| 1. / f32::from(b));
        let mut checked = 0;
        for (name, character) in blend_bodies() {
            let Some(states) = character.states() else {
                continue;
            };
            let mut p = Playback::from_shared(character.clone());
            for _ in 0..20 {
                p.update(false, true, tick).unwrap();
            }
            // Rest.
            let rest = states.routine(Act::RestStart).steps().to_vec();
            p.body = Some(Body::Rest);
            p.update(false, true, tick).unwrap();
            assert_eq!(p.act(), Some((Act::RestStart, 0, 0.)), "{name}");
            assert_eq!(p.transition_fraction(), fraction(rest[0].blend_in()));
            let mut t = 0;
            while p.act().unwrap().1 == 0 {
                p.update(false, true, tick).unwrap();
                t += 1;
            }
            assert_eq!(t, usize::from(rest[1].start()), "{name} rx0 D");
            assert_eq!(p.transition_fraction(), fraction(rest[1].blend_in()));
            for _ in 0..200 {
                p.update(false, true, tick).unwrap();
            }
            assert_eq!(p.act().unwrap().0, Act::RestStart);
            p.body = Some(Body::Ready);
            p.update(false, true, tick).unwrap();
            assert_eq!(p.act(), Some((Act::RestEnd, 0, 0.)), "{name}");
            assert_eq!(p.transition_fraction(), Some(0.1));
            let end = states.routine(Act::RestEnd).length();
            for i in 1..=end {
                p.update(false, true, tick).unwrap();
                assert_eq!(p.act().is_none(), i == end, "{name} {i}");
            }
            assert_eq!(p.transition_fraction(), Some(1. / 20.), "{name} 20 back");
            assert_eq!(p.pose_state(), Locomotion::Idle);
            for _ in 0..30 {
                p.update(false, true, tick).unwrap();
            }
            // Cast → release.
            p.set_cast(CastPhase::Casting);
            p.update_action(false, true, tick, None, Some(0)).unwrap();
            assert_eq!(p.act().map(|a| a.0), Some(Act::Cast), "{name}");
            assert_eq!(p.transition_fraction(), Some(1. / 16.), "{name}");
            // The casting phase never swings.
            assert!(p.gesture.is_none() && p.strike.is_none(), "{name}");
            let looped = p.clone();
            for _ in 0..33 {
                p.update_action(false, true, tick, None, Some(3)).unwrap();
            }
            assert_eq!(p.act().map(|a| a.0), Some(Act::Cast));
            assert!(p.gesture.is_none());
            p.set_cast(CastPhase::Released);
            p.update(false, true, tick).unwrap();
            assert_eq!(p.act(), Some((Act::Release, 0, 0.)), "{name}");
            assert_eq!(p.transition_fraction(), Some(0.1));
            let release = states.routine(Act::Release).length();
            for i in 1..=release {
                p.update(false, true, tick).unwrap();
                assert_eq!(p.act().is_none(), i == release, "{name} {i}");
            }
            assert_eq!(p.transition_fraction(), Some(1. / 15.), "{name}");
            // Interrupted: stops over the cast's blend-out.
            let mut q = looped;
            q.set_cast(CastPhase::Interrupted);
            q.update(false, true, tick).unwrap();
            assert!(q.act().is_none(), "{name}");
            assert_eq!(q.transition_fraction(), Some(0.1), "{name}");
            // Reactions: front and back flinch differ; they fade by
            // 1 + 2 cycles + 24 ticks.
            for _ in 0..40 {
                p.update(false, true, tick).unwrap();
            }
            let mut plain = p.clone();
            let mut back = p.clone();
            p.react(Reaction::Damage, true);
            back.react(Reaction::Damage, false);
            p.update(false, true, tick).unwrap();
            back.update(false, true, tick).unwrap();
            plain.update(false, true, tick).unwrap();
            assert_eq!(p.reaction_weight(), Some((Reaction::Damage, 1.)));
            assert_ne!(p.mesh().unwrap(), plain.mesh().unwrap(), "{name}");
            assert_ne!(p.mesh().unwrap(), back.mesh().unwrap(), "{name}");
            let mut n = 1;
            while p.reaction_weight().is_some() {
                p.update(false, true, tick).unwrap();
                n += 1;
            }
            assert_eq!(n, 28, "{name} flinch length");
            // A guard leans to `gdi6`; a sheathed parry has no pose.
            p.react(Reaction::Guard, true);
            p.update(false, true, tick).unwrap();
            assert_eq!(p.reaction_weight(), Some((Reaction::Guard, 1.)));
            for _ in 0..30 {
                p.update(false, true, tick).unwrap();
            }
            assert!(p.reaction_weight().is_none());
            p.react(Reaction::Parry, true);
            p.update(false, true, tick).unwrap();
            assert!(p.reaction_weight().is_none(), "{name}");
            // Swinging suppresses reactions.
            p.set_armament(Some(axe), true);
            for _ in 0..120 {
                p.update(false, true, tick).unwrap();
            }
            p.update_action(false, true, tick, None, Some(1)).unwrap();
            p.react(Reaction::Damage, true);
            assert!(p.reaction.is_none(), "{name}");
            for _ in 0..200 {
                p.update_action(false, true, tick, None, None).unwrap();
            }
            // Engaged: the bank's own poses (parry where the bank has one).
            p.react(Reaction::Parry, true);
            p.update(false, true, tick).unwrap();
            let class = p.armament().unwrap().class;
            assert_eq!(
                p.reaction_weight().is_some(),
                character.has_reaction(Reaction::Parry, true, Some(class)),
                "{name}"
            );
            // Death → corpse loop, settled; standing returns over 20.
            p.body = Some(Body::Downed);
            p.update(false, true, tick).unwrap();
            assert_eq!(p.act().map(|a| (a.0, a.1)), Some((Act::Death, 0)));
            let death = states.routine(Act::Death).steps().to_vec();
            let mut t = 0;
            while p.act().unwrap().1 == 0 {
                p.update(false, true, tick).unwrap();
                t += 1;
            }
            assert_eq!(t, usize::from(death[1].start()), "{name}");
            assert_eq!(p.transition_fraction(), fraction(death[1].blend_in()));
            for _ in 0..death[1].blend_in() {
                p.update(false, true, tick).unwrap();
            }
            assert!(p.downed_settled(), "{name}");
            assert!(p.update(false, true, tick).unwrap().is_none());
            p.body = Some(Body::Ready);
            p.update(false, true, tick).unwrap();
            assert!(p.act().is_none());
            assert_eq!(p.transition_fraction(), Some(1. / 20.), "{name}");
            checked += 1;
        }
        if std::env::var_os("FFXI_ARMORY_TEST_REGISTRY").is_some() {
            assert!(checked >= 2, "no staged body in the test registry");
        }
    }
    /// Stage S3o offscreen proof (private): rest (sit, loop, stand), death
    /// → corpse loop, cast → release, and a hit flinch (front, back) and a
    /// guard, on Galka and the presented Hume male. Each sampled frame
    /// records the routine, its step and time, the newest layer weight and
    /// the reaction weight.
    #[test]
    fn original_state_sequences_offscreen_proof() {
        let (Some(dir), Some(path)) = (
            std::env::var_os("FFXI_STATE_PROOF_DIR"),
            std::env::var_os("FFXI_ARMORY_TEST_REGISTRY"),
        ) else {
            return;
        };
        let dir = std::path::PathBuf::from(dir);
        assert!(dir.is_absolute(), "absolute proof directory");
        std::fs::create_dir(&dir).unwrap();
        let registry = asset_cache::avatar::Registry::read(std::path::Path::new(&path)).unwrap();
        let gpu = renderer::Headless::new().expect("state proof requires a GPU");
        let render = |p: &Playback, file: &str| -> usize {
            let format = wgpu::TextureFormat::Rgba8UnormSrgb;
            let body = p.mesh().unwrap();
            let mut scene = renderer::mesh::MeshRenderer::new(&gpu.device, format);
            let mut actor = renderer::mesh::MeshRenderer::new(&gpu.device, format);
            actor.upload_dynamic(&gpu.device, &gpu.queue, &body);
            actor
                .attach_surface(&gpu.device, &gpu.queue, &body, &p.surface().unwrap())
                .unwrap();
            let bounds = p.preview_mesh().unwrap().bounds().unwrap();
            let center = glam::Vec3::from(bounds.center());
            let radius = 0.8 * glam::Vec3::from(bounds.size()).length();
            let fov = std::f32::consts::FRAC_PI_4;
            let eye =
                center + glam::Vec3::new(1., 0.3, 0.6).normalize() * (radius / (fov * 0.5).sin());
            let vp = renderer::perspective(fov, 1., radius * 0.01, radius * 8.)
                * glam::Mat4::look_at_rh(eye, center, glam::Vec3::Y);
            let mut refs = vec![&mut actor];
            let frame = scene.render_offscreen_with_actors(
                &gpu.device,
                &gpu.queue,
                (vp, eye),
                (384, 384),
                &mut refs,
                None,
            );
            std::fs::write(dir.join(file), frame.png_bytes()).unwrap();
            frame.non_background_count()
        };
        let mut proof = String::from(
            "Stage S3o original body-state proof (SPEC-motion-blend §1.6, §2.3; SPEC-presentation-3 §1.6): sequence, tick, state, routine (act, step, routine ticks), newest layer weight, reaction weight\n",
        );
        let tick = 1. / 60.;
        let bodies = [
            ("galka", registry.character(Appearance::Galka).unwrap()),
            (
                "original-hume-male",
                registry
                    .presentation(world_core::appearance::BodyKey::HumeMale)
                    .unwrap(),
            ),
        ];
        let mut frames = 0;
        for (key, character) in bodies {
            let states = character.states().expect("staged registry body");
            let mut p = Playback::from_shared(character.clone());
            let mut line = |p: &Playback, label: &str, t: usize, proof: &mut String| {
                let pixels = render(p, &format!("{key}-{label}-{t:03}.png"));
                assert!(pixels > 500, "{key} {label} {t}");
                proof.push_str(&format!(
                    "{key}\t{label}\t{t}\t{:?}\t{:?}\t{:?}\t{:?}\tpixels={pixels}\n",
                    p.pose_state(),
                    p.act(),
                    p.transition_fraction(),
                    p.reaction_weight(),
                ));
                frames += 1;
            };
            for _ in 0..20 {
                p.update(false, true, tick).unwrap();
            }
            // Rest: sit (rx0 over D), the rx1 loop, stand (rx2, 20 back).
            line(&p, "rest", 0, &mut proof);
            p.body = Some(Body::Rest);
            let sit = states.routine(Act::RestStart).steps()[1].start() as usize;
            let mut meshes = Vec::new();
            for t in 1..=sit + 120 {
                p.update(false, true, tick).unwrap();
                if [
                    1,
                    5,
                    10,
                    26,
                    sit - 1,
                    sit,
                    sit + 4,
                    sit + 46,
                    sit + 93,
                    sit + 120,
                ]
                .contains(&t)
                {
                    line(&p, "rest", t, &mut proof);
                    meshes.push(p.mesh().unwrap());
                }
            }
            assert_ne!(meshes[0], meshes[3]);
            p.body = Some(Body::Ready);
            let stand = usize::from(states.routine(Act::RestEnd).length());
            for t in 1..=stand + 24 {
                p.update(false, true, tick).unwrap();
                if t % 8 == 1 || t == stand || t == stand + 10 || t == stand + 24 {
                    line(&p, "stand", t, &mut proof);
                }
            }
            assert!(p.act().is_none());
            // Cast: mb0 loop, then the ssbk release to its end.
            p.set_cast(CastPhase::Casting);
            for t in 0..=80 {
                p.update_action(false, true, tick, None, Some(t as u16 % 30))
                    .unwrap();
                if [0, 8, 16, 33, 50, 80].contains(&t) {
                    line(&p, "cast", t, &mut proof);
                }
            }
            p.set_cast(CastPhase::Released);
            for t in 0..=200 {
                p.update(false, true, tick).unwrap();
                if t % 20 == 0 || [5, 58, 63, 179, 180, 188].contains(&t) {
                    line(&p, "release", t, &mut proof);
                }
            }
            assert!(p.act().is_none());
            // Flinch (front, then back) and a guard.
            for (label, reaction, front) in [
                ("flinch-front", Reaction::Damage, true),
                ("flinch-back", Reaction::Damage, false),
                ("guard", Reaction::Guard, true),
            ] {
                for _ in 0..30 {
                    p.update(false, true, tick).unwrap();
                }
                p.react(reaction, front);
                for t in 1..=30 {
                    p.update(false, true, tick).unwrap();
                    if [1, 2, 4, 8, 16, 24, 30].contains(&t) {
                        line(&p, label, t, &mut proof);
                    }
                }
            }
            // Death: ded over D, the corpse loop at its start, settled.
            p.body = Some(Body::Downed);
            let corpse = states.routine(Act::Death).steps()[1].start() as usize;
            for t in 1..=corpse + 30 {
                if p.update(false, true, tick).unwrap().is_none() {
                    assert!(p.downed_settled());
                }
                if t % 12 == 1 || t == corpse || t == corpse + 10 || t == corpse + 30 {
                    line(&p, "death", t, &mut proof);
                }
            }
            assert!(p.downed_settled());
        }
        assert!(frames > 100);
        proof.push_str(&format!("frames={frames}\n"));
        std::fs::write(dir.join("proof.txt"), proof).unwrap();
    }
    #[test]
    fn emote_routine_sounds_fire_once_at_their_routine_tick() {
        // Stage S3q: private cached registry with the emote sounds
        // (avatars-v11); /clap fires its body's clap once at its tick.
        let Some(path) = std::env::var_os("FFXI_ARMORY_TEST_REGISTRY") else {
            return;
        };
        use world_core::emote::{Active, Kind};
        let registry = std::sync::Arc::new(
            asset_cache::avatar::Registry::read(std::path::Path::new(&path)).unwrap(),
        );
        let mut bodies: Vec<_> = asset_cache::original_avatar::BODIES
            .into_iter()
            .map(|a| registry.character(a).unwrap())
            .collect();
        bodies.extend(
            registry
                .presentation_bodies()
                .into_iter()
                .map(|b| registry.presentation(b).unwrap()),
        );
        let mut checked = 0;
        for character in bodies {
            if !character.armory().is_some_and(|a| a.voiced()) {
                continue;
            }
            let at = character.original_emote(Kind::Clap).unwrap().cues()[0].at();
            let mut p = Playback::from_shared(character.clone());
            let run = |p: &mut Playback, kind: Kind, ticks: std::ops::Range<u16>| {
                let mut fired = Vec::new();
                for elapsed in ticks {
                    let emote = Active { kind, elapsed };
                    p.update_action(false, true, 1. / 60., Some(emote), None)
                        .unwrap();
                    for pcm in p.drain_emote_sounds() {
                        assert_eq!(pcm.channels, 1);
                        fired.push(elapsed);
                    }
                }
                fired
            };
            assert_eq!(run(&mut p, Kind::Clap, 0..at), Vec::<u16>::new());
            assert_eq!(run(&mut p, Kind::Clap, at..at + 1), vec![at]);
            // A repeated tick (paused world) does not fire again, nor does
            // the rest of the window; a new emote starts over.
            assert!(run(&mut p, Kind::Clap, at..at + 1).is_empty());
            assert!(run(&mut p, Kind::Clap, at + 1..Kind::Clap.ticks()).is_empty());
            assert_eq!(run(&mut p, Kind::Clap, 0..at + 1), vec![at]);
            // A first observed time past the tick still fires once.
            p.update_action(false, true, 1. / 60., None, None).unwrap();
            assert_eq!(run(&mut p, Kind::Praise, at + 3..at + 5), vec![at + 3]);
            // A silent emote, and /clap in a conversation, play nothing.
            p.update_action(false, true, 1. / 60., None, None).unwrap();
            assert!(run(&mut p, Kind::Cheer, 0..Kind::Cheer.ticks()).is_empty());
            p.update_action(false, true, 1. / 60., None, None).unwrap();
            p.set_dialogue(true);
            assert!(run(&mut p, Kind::Clap, 0..Kind::Clap.ticks()).is_empty());
            checked += 1;
        }
        // A registry baked before S3q (sixth armory format) plays none.
        assert!(checked == 0 || checked == 8, "{checked}");
    }
    #[test]
    fn routine_emote_sounds_and_the_aim_hook_fire_at_their_ticks() {
        // Stage S3s: private cached registry with the routine sounds
        // (avatars-v13). The Warrior's three sounds fire at 47, 47 and 105;
        // the Paladin's at 0 over the idle body, cut at its stop (440); a
        // /bell note at 92; /aim with the bound bow fires the bow model's
        // own `lgin` at 14 through the ranged sounds.
        let Some(path) = std::env::var_os("FFXI_ARMORY_TEST_REGISTRY") else {
            return;
        };
        use world_core::emote::{Active, Kind};
        use world_core::inventory::Item;
        let registry = std::sync::Arc::new(
            asset_cache::avatar::Registry::read(std::path::Path::new(&path)).unwrap(),
        );
        let mut bodies: Vec<_> = asset_cache::original_avatar::BODIES
            .into_iter()
            .map(|a| registry.character(a).unwrap())
            .collect();
        bodies.extend(
            registry
                .presentation_bodies()
                .into_iter()
                .map(|b| registry.presentation(b).unwrap()),
        );
        let mut checked = 0;
        for character in bodies {
            if !character.armory().is_some_and(|a| a.sounded()) {
                continue;
            }
            let mut p = Playback::from_shared(character.clone());
            let run = |p: &mut Playback, kind: Kind| {
                let mut fired = Vec::new();
                let mut hooks = 0;
                p.update_action(false, true, 1. / 60., None, None).unwrap();
                for elapsed in 0..kind.ticks() {
                    let emote = Active { kind, elapsed };
                    p.update_action(false, true, 1. / 60., Some(emote), None)
                        .unwrap();
                    for pcm in p.drain_emote_sounds() {
                        assert_eq!(pcm.channels, 1);
                        fired.push((elapsed, pcm.samples.len(), pcm.rate));
                    }
                    hooks += p.drain_sounds().len();
                }
                (fired, hooks)
            };
            let (war, _) = run(&mut p, Kind::JobWarrior);
            assert_eq!(war.iter().map(|f| f.0).collect::<Vec<_>>(), [47, 47, 105]);
            let (pld, _) = run(&mut p, Kind::JobPaladin);
            assert_eq!(pld.len(), 1);
            let (at, samples, rate) = pld[0];
            assert_eq!(at, 0);
            assert!(samples <= rate as usize * 440 / 60);
            let (bell, _) = run(&mut p, Kind::bell(0).unwrap());
            assert_eq!(bell.iter().map(|f| f.0).collect::<Vec<_>>(), [92]);
            // Without a ranged model the hook plays nothing; with the bound
            // bow it plays the model's `lgin` once.
            assert_eq!(run(&mut p, Kind::AimBow).1, 0);
            p.set_equipment([None, None, Some(Item::AuthoredRangedWeapon)], false);
            assert_eq!(run(&mut p, Kind::AimBow).1, 1);
            checked += 1;
        }
        // A registry baked before S3s (eighth armory format) has none.
        assert!(checked == 0 || checked == 8, "{checked}");
    }
    #[test]
    fn routine_emotes_continue_seated_and_return_to_idle() {
        // Stage S3r: private cached registry with the routine emotes
        // (avatars-v12): sitting down ends on the chair hold's first pose,
        // the hold wraps seamlessly and standing up starts there and ends at
        // idle; every routine moves the body inside its window.
        let Some(path) = std::env::var_os("FFXI_ARMORY_TEST_REGISTRY") else {
            return;
        };
        use asset_cache::{
            character::{Gesture, Locomotion},
            original_armory::Armament,
        };
        use world_core::emote::Kind;
        let registry = std::sync::Arc::new(
            asset_cache::avatar::Registry::read(std::path::Path::new(&path)).unwrap(),
        );
        let mut bodies: Vec<_> = asset_cache::original_avatar::BODIES
            .into_iter()
            .map(|a| registry.character(a).unwrap())
            .collect();
        bodies.extend(
            registry
                .presentation_bodies()
                .into_iter()
                .map(|b| registry.presentation(b).unwrap()),
        );
        let near = |a: &MeshData, b: &MeshData| {
            a.vertices.len() == b.vertices.len()
                && a.vertices.iter().zip(&b.vertices).all(|(x, y)| {
                    x.position
                        .iter()
                        .zip(&y.position)
                        .all(|(p, q)| (p - q).abs() < 1e-3)
                })
        };
        let mut checked = 0;
        for c in bodies {
            if !c.armory().is_some_and(|a| a.routed()) {
                continue;
            }
            let base = c
                .sample_locomotion(Locomotion::Idle, c.period(Locomotion::Idle).unwrap() * 0.37)
                .unwrap();
            let mesh = |kind: Kind, ticks: f32| {
                let phase = ticks / f32::from(kind.ticks());
                c.armed_mesh_from_local(
                    &base,
                    Some((Gesture::Emote(kind), phase)),
                    Armament::UNARMED,
                )
                .unwrap()
            };
            let idle = c
                .armed_mesh_from_local(&base, None, Armament::UNARMED)
                .unwrap();
            let hold = Kind::ChairHold.ticks() as f32;
            assert!(near(
                &mesh(Kind::ChairSit, 142.),
                &mesh(Kind::ChairHold, 0.)
            ));
            assert!(near(
                &mesh(Kind::ChairHold, hold - 0.01),
                &mesh(Kind::ChairHold, 0.)
            ));
            assert!(near(
                &mesh(Kind::ChairStand, 0.),
                &mesh(Kind::ChairHold, 0.)
            ));
            assert!(!near(&mesh(Kind::ChairHold, 0.), &idle));
            assert!(near(
                &mesh(Kind::ChairStand, Kind::ChairStand.ticks() as f32),
                &idle
            ));
            for kind in asset_cache::original_emote::routine_kinds() {
                let t = f32::from(kind.ticks());
                // Stage S3s: a cache baked before S3s, or before the later
                // job emotes, has no such routine (it stands); an
                // effect-only job keeps the idle body.
                let Some(r) = c.original_emote_routine(kind) else {
                    assert!(kind.stage_s3s() || kind.later(), "{kind:?}");
                    assert!(near(&mesh(kind, 0.45 * t), &idle), "{kind:?}");
                    continue;
                };
                if kind.effect_only() {
                    assert!(r.steps().is_empty(), "{kind:?}");
                    assert!(near(&mesh(kind, 0.45 * t), &idle), "{kind:?}");
                    continue;
                }
                // Moving 45% into its steps (the Rune Fencer's window
                // outlasts its one step).
                let steps = r.window().map_or(t, |w| (w as f32).min(t));
                assert!(!near(&mesh(kind, 0.45 * steps), &idle), "{kind:?}");
                // A zero blend-out (the Ninja's) ends one tick after the
                // world window, which then shows idle itself.
                if !matches!(kind, Kind::ChairSit | Kind::ChairHold) && r.window() != r.end() {
                    assert!(near(&mesh(kind, t), &idle), "{kind:?}");
                }
                if !kind.continues() {
                    assert!(near(&mesh(kind, 0.), &idle), "{kind:?}");
                }
            }
            checked += 1;
        }
        // A registry baked before S3r (seventh armory format) has none.
        assert!(checked == 0 || checked == 8, "{checked}");
    }
    /// Stage S3n offscreen proof (private): blend sequences idle → run,
    /// engage (draw) → swing → stow, and Wave, on Galka and the presented
    /// Hume male, rendered with their real weapons. Each sampled frame
    /// records the layer weights; a mid-blend frame differs from both ends.
    #[test]
    fn original_blend_sequences_offscreen_proof() {
        use asset_cache::character::Gesture;
        let (Some(dir), Some(path)) = (
            std::env::var_os("FFXI_BLEND_PROOF_DIR"),
            std::env::var_os("FFXI_ARMORY_TEST_REGISTRY"),
        ) else {
            return;
        };
        let dir = std::path::PathBuf::from(dir);
        assert!(dir.is_absolute(), "absolute proof directory");
        std::fs::create_dir(&dir).unwrap();
        let registry = asset_cache::avatar::Registry::read(std::path::Path::new(&path)).unwrap();
        let gpu = renderer::Headless::new().expect("blend proof requires a GPU");
        let axe = world_core::artifact_chains::tables()
            .iter()
            .find(|s| {
                s.piece == world_core::artifact_chains::Piece::Weapon
                    && s.chain == world_core::artifact_chains::Chain::Warrior
            })
            .unwrap()
            .item;
        let render = |p: &Playback, file: &str| -> usize {
            let format = wgpu::TextureFormat::Rgba8UnormSrgb;
            let body = p.mesh().unwrap();
            let mut scene = renderer::mesh::MeshRenderer::new(&gpu.device, format);
            let mut actor = renderer::mesh::MeshRenderer::new(&gpu.device, format);
            actor.upload_dynamic(&gpu.device, &gpu.queue, &body);
            actor
                .attach_surface(&gpu.device, &gpu.queue, &body, &p.surface().unwrap())
                .unwrap();
            let mut actors = vec![actor];
            if let (Some(mesh), Some(surface)) =
                (p.weapon_mesh().unwrap(), p.weapon_surface().unwrap())
            {
                let mut weapon = renderer::mesh::MeshRenderer::new(&gpu.device, format);
                weapon.upload_dynamic(&gpu.device, &gpu.queue, &mesh);
                weapon
                    .attach_surface(&gpu.device, &gpu.queue, &mesh, &surface)
                    .unwrap();
                actors.push(weapon);
            }
            let bounds = p.preview_mesh().unwrap().bounds().unwrap();
            let center = glam::Vec3::from(bounds.center());
            let radius = 0.75 * glam::Vec3::from(bounds.size()).length();
            let fov = std::f32::consts::FRAC_PI_4;
            let eye =
                center + glam::Vec3::new(0.7, 0.25, 1.).normalize() * (radius / (fov * 0.5).sin());
            let vp = renderer::perspective(fov, 1., radius * 0.01, radius * 8.)
                * glam::Mat4::look_at_rh(eye, center, glam::Vec3::Y);
            let mut refs: Vec<&mut renderer::mesh::MeshRenderer> = actors.iter_mut().collect();
            let frame = scene.render_offscreen_with_actors(
                &gpu.device,
                &gpu.queue,
                (vp, eye),
                (384, 384),
                &mut refs,
                None,
            );
            std::fs::write(dir.join(file), frame.png_bytes()).unwrap();
            frame.non_background_count()
        };
        let mut proof = String::from(
            "Stage S3n original blend proof (SPEC-motion-blend §1): frame ticks, state, stance, gesture, newest layer weight\n",
        );
        let tick = 1. / 60.;
        let bodies = [
            ("galka", registry.character(Appearance::Galka).unwrap()),
            (
                "original-hume-male",
                registry
                    .presentation(world_core::appearance::BodyKey::HumeMale)
                    .unwrap(),
            ),
        ];
        let mut frames = 0;
        for (key, character) in bodies {
            let mut p = Playback::from_shared(character.clone());
            let mut line = |p: &Playback, label: &str, t: usize, proof: &mut String| {
                let pixels = render(p, &format!("{key}-{label}-{t:03}.png"));
                assert!(pixels > 500, "{key} {label} {t}");
                proof.push_str(&format!(
                    "{key}\t{label}\t{t}\t{:?}\t{:?}\t{:?}\t{:?}\tpixels={pixels}\n",
                    p.pose_state(),
                    p.stance(),
                    p.gesture.map(|g| (g.0, (g.1 * 1000.).round() / 1000.)),
                    p.transition_fraction()
                ));
                frames += 1;
            };
            // idle → run: 16-tick linear crossfade, phase-matched.
            for _ in 0..20 {
                p.update(false, true, tick).unwrap();
            }
            let idle = p.mesh().unwrap();
            line(&p, "idle-run", 0, &mut proof);
            let mut mid = None;
            for t in 1..=20 {
                p.update(true, true, tick).unwrap();
                if t == 8 {
                    mid = Some(p.mesh().unwrap());
                    assert_eq!(p.transition_fraction(), Some(0.5));
                }
                if [1, 4, 8, 12, 16, 20].contains(&t) {
                    line(&p, "idle-run", t, &mut proof);
                }
            }
            assert_ne!(mid.as_ref(), Some(&idle));
            assert_ne!(mid, Some(p.mesh().unwrap()));
            for _ in 0..20 {
                p.update(false, true, tick).unwrap();
            }
            // engage: draw (routine blend-in, D) → battle stance (blend-out)
            // → swing (12/20-class blends, D + out) → stow.
            p.set_armament(Some(axe), true);
            let draw = character
                .stance_command(p.armament().unwrap(), true)
                .unwrap();
            for t in 0..=usize::from(draw.duration) + 24 {
                p.update(false, true, tick).unwrap();
                if t % 12 == 0 || t == usize::from(draw.blend_in) {
                    line(&p, "draw", t, &mut proof);
                }
            }
            p.update_action(false, true, tick, None, Some(1)).unwrap();
            let window = character
                .strike_ticks(Some(p.armed.as_ref().unwrap().posed()))
                .unwrap() as usize;
            for t in 1..=window + 4 {
                p.update_action(false, true, tick, None, None).unwrap();
                if t % 12 == 0 || t + 1 >= window {
                    line(&p, "swing", t, &mut proof);
                }
            }
            assert!(p.gesture.is_none());
            p.set_armament(Some(axe), false);
            let stow = character
                .stance_command(p.armament().unwrap(), false)
                .unwrap();
            for t in 0..=usize::from(stow.duration) + usize::from(stow.blend_out) + 4 {
                p.update(false, true, tick).unwrap();
                if t % 12 == 0 {
                    line(&p, "stow", t, &mut proof);
                }
            }
            assert_eq!(p.stance(), Some(Stance::Sheathed));
            // Wave: 10 in, D = 148, 10 out, inside the world's 180 ticks.
            let kind = world_core::emote::Kind::Wave;
            for t in 0..kind.ticks() {
                let emote = world_core::emote::Active { kind, elapsed: t };
                p.update_emote(false, true, tick, Some(emote)).unwrap();
                if t % 15 == 0 || t == 5 || t == 10 {
                    line(&p, "wave", t as usize, &mut proof);
                }
                assert_eq!(p.gesture.map(|g| g.0), Some(Gesture::Wave));
            }
        }
        assert!(frames > 60);
        proof.push_str(&format!("frames={frames}\n"));
        std::fs::write(dir.join("proof.txt"), proof).unwrap();
    }
    #[test]
    fn routine_emote_effects_show_props_and_fades() {
        // Stage S3u: private cached registry with the routine effects
        // (avatars-v15). The Samurai's banner shows from tick 10, the Ninja
        // vanishes at 0 and reappears on the toad from 30, and the gathering
        // tools follow the hand; an effect-free routine shows nothing.
        let Some(path) = std::env::var_os("FFXI_ARMORY_TEST_REGISTRY") else {
            return;
        };
        use world_core::emote::{Active, Kind};
        let registry = asset_cache::avatar::Registry::read(std::path::Path::new(&path)).unwrap();
        let mut checked = 0;
        for appearance in asset_cache::original_avatar::BODIES {
            let character = registry.character(appearance).unwrap();
            if !character.armory().is_some_and(|a| a.effected()) {
                continue;
            }
            let mut p = Playback::from_shared(character.clone());
            let at = |p: &mut Playback, kind: Kind, elapsed: u16| {
                p.update_action(false, true, 1. / 60., Some(Active { kind, elapsed }), None)
                    .unwrap();
                p.emote_show().unwrap()
            };
            // Stage S3v: a particle registry draws the same props as
            // particles (and every other generator besides).
            let particled = character.armory().is_some_and(|a| a.particled());
            let shown = |s: &EmoteShow| s.props.len() + s.particles.len();
            if particled {
                assert!(shown(&at(&mut p, Kind::JobWarrior, 50).unwrap()) > 0);
            } else {
                assert_eq!(at(&mut p, Kind::JobWarrior, 50), None);
            }
            let samurai = at(&mut p, Kind::JobSamurai, 9).unwrap();
            assert!(samurai.props.is_empty());
            let banner = |s: &EmoteShow| {
                s.particles
                    .iter()
                    .filter(|d| {
                        d.depth_write
                            && d.blend == asset_cache::original_emote_particle::Blend::Alpha
                    })
                    .count()
            };
            if particled {
                assert_eq!(banner(&samurai), 0);
                assert_eq!(banner(&at(&mut p, Kind::JobSamurai, 11).unwrap()), 1);
            } else {
                assert_eq!(at(&mut p, Kind::JobSamurai, 11).unwrap().props.len(), 1);
            }
            let ninja = at(&mut p, Kind::JobNinja, 5).unwrap();
            assert_eq!(ninja.alpha, 0.);
            let ninja = at(&mut p, Kind::JobNinja, 100).unwrap();
            assert!(ninja.alpha > 0.99);
            assert!(shown(&ninja) >= 1);
            let tool = |p: &mut Playback, elapsed| {
                let s = at(p, Kind::GatherAxe, elapsed).unwrap();
                s.props
                    .first()
                    .map(|q| q.1)
                    .or_else(|| s.particles.first().map(|d| d.matrix))
                    .unwrap()
            };
            let (a, b) = (tool(&mut p, 40), tool(&mut p, 90));
            assert!(a.is_finite() && a != b, "the axe follows the hand");
            p.update_action(false, true, 1. / 60., None, None).unwrap();
            assert_eq!(p.emote_show().unwrap(), None);
            checked += 1;
        }
        // A registry baked before S3u has none.
        assert!(checked == 0 || checked == 4, "{checked}");
    }
    #[test]
    fn routine_emote_effects_offscreen_proof() {
        // Stage S3u: every job/gathering emote with effects on every body
        // of the private registry, front and back, through the viewer's own
        // prop renderers; each frame with a live prop draws more than the
        // body alone.
        let (Some(dir), Some(path)) = (
            std::env::var_os("FFXI_EMOTE_FX_PROOF_DIR"),
            std::env::var_os("FFXI_ARMORY_TEST_REGISTRY"),
        ) else {
            return;
        };
        use world_core::emote::Active;
        let dir = std::path::PathBuf::from(dir);
        assert!(dir.is_absolute(), "absolute proof directory");
        std::fs::create_dir(&dir).unwrap();
        let registry = asset_cache::avatar::Registry::read(std::path::Path::new(&path)).unwrap();
        let gpu = renderer::Headless::new().expect("effect proof requires a GPU");
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let mut bodies: Vec<(String, std::sync::Arc<AnimatedCharacter>)> =
            asset_cache::original_avatar::BODIES
                .into_iter()
                .map(|a| (format!("{a:?}"), registry.character(a).unwrap()))
                .collect();
        bodies.extend(registry.presentation_bodies().into_iter().map(|b| {
            (
                format!("presented-{b:?}"),
                registry.presentation(b).unwrap(),
            )
        }));
        let mut proof = String::from(
            "Stage S3u routine emote effects proof: body, kind, tick, view, actor alpha, body height range, props (all/visible), pixels body+props / body only\n",
        );
        let mut frames = 0;
        for (key, character) in bodies {
            let Some(emotes) = character.armory().and_then(|a| a.emotes()) else {
                continue;
            };
            if !emotes.effected() {
                continue;
            }
            let mut props = crate::emote_effect::EmoteProps::default();
            let mut p = Playback::from_shared(character.clone());
            for _ in 0..20 {
                p.update(false, true, 1. / 60.).unwrap();
            }
            let bounds = p.preview_mesh().unwrap().bounds().unwrap();
            let center = glam::Vec3::from(bounds.center()) + glam::Vec3::Y * 0.4;
            let radius = 1.2 * glam::Vec3::from(bounds.size()).length();
            for kind in asset_cache::original_emote::routine_kinds() {
                let Some(routine) = character.original_emote_routine(kind) else {
                    continue;
                };
                let fx = routine.effects();
                if fx.is_empty() {
                    continue;
                }
                let mut ticks: Vec<u16> = fx
                    .props()
                    .iter()
                    .flat_map(|q| {
                        let life = q.life().min(kind.ticks() - q.start());
                        [
                            q.start() + 2,
                            q.start() + life / 3,
                            q.start() + life * 4 / 5,
                        ]
                    })
                    .chain(fx.schedule().launches().iter().map(|l| l.at() + 6))
                    .chain(fx.fades().iter().map(|f| f.at() + f.ticks() + 2))
                    .filter(|t| *t < kind.ticks())
                    .collect();
                ticks.sort_unstable();
                ticks.dedup();
                for elapsed in 0..kind.ticks() {
                    p.update_action(false, true, 1. / 60., Some(Active { kind, elapsed }), None)
                        .unwrap();
                    if !ticks.contains(&elapsed) {
                        continue;
                    }
                    let show = p.emote_show().unwrap().unwrap();
                    for (view, direction) in [
                        ("front", glam::Vec3::new(0.7, 0.25, 1.)),
                        ("back", glam::Vec3::new(-0.7, 0.25, -1.)),
                    ] {
                        let fov = std::f32::consts::FRAC_PI_4;
                        let eye = center + direction.normalize() * (radius / (fov * 0.5).sin());
                        let vp = renderer::perspective(fov, 1., radius * 0.01, radius * 8.)
                            * glam::Mat4::look_at_rh(eye, center, glam::Vec3::Y);
                        let body = p.mesh().unwrap();
                        let mut draw = |with_props: bool| {
                            let mut scene = renderer::mesh::MeshRenderer::new(&gpu.device, format);
                            let mut actor = renderer::mesh::MeshRenderer::new(&gpu.device, format);
                            actor.upload_dynamic(&gpu.device, &gpu.queue, &body);
                            actor
                                .attach_surface(
                                    &gpu.device,
                                    &gpu.queue,
                                    &body,
                                    &p.surface().unwrap(),
                                )
                                .unwrap();
                            actor.set_layer_opacity(show.alpha);
                            let mut refs = vec![&mut actor];
                            if with_props {
                                refs.extend(
                                    props
                                        .update(
                                            &gpu.device,
                                            &gpu.queue,
                                            format,
                                            &character,
                                            &show,
                                            glam::Mat4::IDENTITY,
                                            eye,
                                        )
                                        .unwrap(),
                                );
                            }
                            scene.render_offscreen_with_actors(
                                &gpu.device,
                                &gpu.queue,
                                (vp, eye),
                                (384, 384),
                                &mut refs,
                                None,
                            )
                        };
                        let bare = draw(false).non_background_count();
                        let frame = draw(true);
                        let pixels = frame.non_background_count();
                        let label = format!("{key}-{kind:?}-{elapsed:03}-{view}.png");
                        std::fs::write(dir.join(&label), frame.png_bytes()).unwrap();
                        let live = show.props.iter().filter(|q| q.2[3] > 0.05).count();
                        proof.push_str(&format!(
                            "{key}\t{kind:?}\t{elapsed}\t{view}\talpha={:.3}\tbody_y={:.2}..{:.2}\tprops={}/{live}\tpixels={pixels}/{bare}\n",
                            show.alpha,
                            body.bounds().unwrap().min[1],
                            body.bounds().unwrap().max[1],
                            show.props.len()
                        ));
                        frames += 1;
                    }
                }
            }
        }
        assert!(frames > 100, "{frames}");
        proof.push_str(&format!("frames={frames}\n"));
        std::fs::write(dir.join("proof.txt"), proof).unwrap();
    }
    /// Stage S3v: every original-clip body of a registry (four bodies and
    /// four presentations), by key.
    fn registry_bodies(
        registry: &asset_cache::avatar::Registry,
    ) -> Vec<(String, std::sync::Arc<AnimatedCharacter>)> {
        let mut bodies: Vec<(String, std::sync::Arc<AnimatedCharacter>)> =
            asset_cache::original_avatar::BODIES
                .into_iter()
                .map(|a| (format!("{a:?}"), registry.character(a).unwrap()))
                .collect();
        bodies.extend(registry.presentation_bodies().into_iter().map(|b| {
            (
                format!("presented-{b:?}"),
                registry.presentation(b).unwrap(),
            )
        }));
        bodies
    }
    #[test]
    fn routine_emote_particles_cover_every_job_and_repeat() {
        // Stage S3v: private particle registry (avatars-v16). Every job
        // emote and gathering routine draws particles on every original-clip
        // body, the Ninja's toad and the Samurai's banner among them; the
        // same emote start draws the same particles; a camera-facing
        // particle keeps only its position.
        let Some(path) = std::env::var_os("FFXI_ARMORY_TEST_REGISTRY") else {
            return;
        };
        use world_core::emote::Active;
        let registry = asset_cache::avatar::Registry::read(std::path::Path::new(&path)).unwrap();
        let mut checked = 0;
        for (key, character) in registry_bodies(&registry) {
            if !character.armory().is_some_and(|a| a.particled()) {
                continue;
            }
            let mut p = Playback::from_shared(character.clone());
            for kind in asset_cache::original_emote::routine_kinds()
                .filter(|k| asset_cache::original_emote::effected_kind(*k))
                // A cache baked before the later job emotes lacks them.
                .filter(|k| !k.later() || character.original_emote_routine(*k).is_some())
            {
                let mut most = 0;
                let mut sounds = 0;
                let mut snapshot = None;
                for elapsed in 0..kind.ticks() {
                    p.update_action(false, true, 1. / 60., Some(Active { kind, elapsed }), None)
                        .unwrap();
                    let show = p.emote_show().unwrap().unwrap();
                    most = most.max(show.particles.len());
                    if elapsed == kind.ticks() / 3 {
                        snapshot = Some(show.particles.clone());
                    }
                    sounds += p.drain_emote_sounds().len();
                }
                assert!(most > 0, "{key} {kind:?} draws no particle");
                // Restart: the same particles at the same tick (two fresh
                // playbacks, so the idle clock is the same too).
                let run = || {
                    let mut again = Playback::from_shared(character.clone());
                    for elapsed in 0..=kind.ticks() / 3 {
                        again
                            .update_action(
                                false,
                                true,
                                1. / 60.,
                                Some(Active { kind, elapsed }),
                                None,
                            )
                            .unwrap();
                        again.emote_show().unwrap();
                    }
                    again.emote_show().unwrap().unwrap().particles
                };
                let replay = run();
                assert_eq!(replay, run(), "{key} {kind:?} repeats");
                assert!(
                    snapshot.is_some_and(|s| s.len() == replay.len()),
                    "{key} {kind:?}"
                );
                if kind == world_core::emote::Kind::JobDarkKnight {
                    assert!(sounds > 0, "{key}: the Dark Knight's sound particles play");
                }
                p.update_action(false, true, 1. / 60., None, None).unwrap();
                assert_eq!(p.emote_show().unwrap(), None);
            }
            checked += 1;
        }
        assert!(checked == 0 || checked == 8, "{checked}");
    }
    #[test]
    fn routine_emote_particles_offscreen_proof() {
        // Stage S3v: frame sequences of every job and gathering emote's
        // particles on two bodies (Mithra and the presented Hume male),
        // front view, seven ticks each, through the viewer's own pooled
        // particle renderers; each frame records its live particles and
        // pixels with and without the effects.
        let (Some(dir), Some(path)) = (
            std::env::var_os("FFXI_EMOTE_PARTICLE_PROOF_DIR"),
            std::env::var_os("FFXI_ARMORY_TEST_REGISTRY"),
        ) else {
            return;
        };
        use world_core::emote::Active;
        let dir = std::path::PathBuf::from(dir);
        assert!(dir.is_absolute(), "absolute proof directory");
        std::fs::create_dir(&dir).unwrap();
        let registry = asset_cache::avatar::Registry::read(std::path::Path::new(&path)).unwrap();
        let gpu = renderer::Headless::new().expect("particle proof requires a GPU");
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let mut proof = String::from(
            "Stage S3v/S3w routine emote particles proof (S3w: flat floor for the ground rays, no zone light): body, kind, tick, actor alpha, particles (additive/alpha/darken/subtractive), facing screen, pixels with effects / body only\n",
        );
        let mut frames = 0;
        for (key, character) in registry_bodies(&registry)
            .into_iter()
            .filter(|(k, _)| k == "Mithra" || k == "presented-HumeMale")
        {
            if !character.armory().is_some_and(|a| a.particled()) {
                continue;
            }
            let mut props = crate::emote_effect::EmoteProps::default();
            let mut p = Playback::from_shared(character.clone());
            for _ in 0..20 {
                p.update(false, true, 1. / 60.).unwrap();
            }
            let bounds = p.preview_mesh().unwrap().bounds().unwrap();
            let center = glam::Vec3::from(bounds.center()) + glam::Vec3::Y * 0.3;
            let radius = 0.8 * glam::Vec3::from(bounds.size()).length();
            let fov = std::f32::consts::FRAC_PI_4;
            let eye =
                center + glam::Vec3::new(0.7, 0.3, 1.).normalize() * (radius / (fov * 0.5).sin());
            let vp = renderer::perspective(fov, 1., radius * 0.01, radius * 8.)
                * glam::Mat4::look_at_rh(eye, center, glam::Vec3::Y);
            // Stage S3w: optionally only some kinds (debug names, comma
            // separated, e.g. JobBlackMage,JobCorsair).
            let only = std::env::var("FFXI_EMOTE_PARTICLE_PROOF_KINDS").ok();
            for kind in asset_cache::original_emote::routine_kinds()
                .filter(|k| asset_cache::original_emote::effected_kind(*k))
                .filter(|k| {
                    only.as_ref()
                        .is_none_or(|o| o.split(',').any(|n| n == format!("{k:?}")))
                })
            {
                let window = kind.ticks();
                let ticks: Vec<u16> = [0.04f32, 0.12, 0.25, 0.4, 0.55, 0.72, 0.9]
                    .iter()
                    .map(|f| (f * f32::from(window)) as u16)
                    .collect();
                for elapsed in 0..window {
                    p.update_action(false, true, 1. / 60., Some(Active { kind, elapsed }), None)
                        .unwrap();
                    if !ticks.contains(&elapsed) {
                        continue;
                    }
                    // Stage S3w: the body stands on a flat floor (y = 0)
                    // for the ground rays; no zone light.
                    let floor = |a: glam::Vec3, b: glam::Vec3| {
                        let t = a.y / (a.y - b.y);
                        (a.y >= 0. && b.y <= 0. && t.is_finite()).then(|| a + (b - a) * t)
                    };
                    let zone = EmoteZone {
                        light: None,
                        ground: Some(&floor),
                        view: None,
                    };
                    let show = p
                        .emote_show_in(glam::Mat4::IDENTITY, zone)
                        .unwrap()
                        .unwrap();
                    let body = p.mesh().unwrap();
                    let mut draw = |with_effects: bool| {
                        let mut scene = renderer::mesh::MeshRenderer::new(&gpu.device, format);
                        scene.set_backdrop(Some([0.08, 0.09, 0.12]));
                        let mut actor = renderer::mesh::MeshRenderer::new(&gpu.device, format);
                        actor.upload_dynamic(&gpu.device, &gpu.queue, &body);
                        actor
                            .attach_surface(&gpu.device, &gpu.queue, &body, &p.surface().unwrap())
                            .unwrap();
                        actor.set_layer_opacity(show.alpha);
                        let mut refs = vec![&mut actor];
                        if with_effects {
                            refs.extend(
                                props
                                    .update(
                                        &gpu.device,
                                        &gpu.queue,
                                        format,
                                        &character,
                                        &show,
                                        glam::Mat4::IDENTITY,
                                        eye,
                                    )
                                    .unwrap(),
                            );
                        }
                        scene.render_offscreen_with_actors(
                            &gpu.device,
                            &gpu.queue,
                            (vp, eye),
                            (384, 384),
                            &mut refs,
                            None,
                        )
                    };
                    let bare = draw(false).non_background_count();
                    let frame = draw(true);
                    let pixels = frame.non_background_count();
                    let label = format!("{key}-{kind:?}-{elapsed:03}.png");
                    std::fs::write(dir.join(&label), frame.png_bytes()).unwrap();
                    use asset_cache::original_emote_particle::{Blend, Facing};
                    let count = |b: Blend| show.particles.iter().filter(|d| d.blend == b).count();
                    let screen = show
                        .particles
                        .iter()
                        .filter(|d| matches!(d.facing, Facing::Screen { .. }))
                        .count();
                    proof.push_str(&format!(
                        "{key}\t{kind:?}\t{elapsed}\talpha={:.3}\tparticles={}/{}/{}/{}\tscreen={screen}\tpixels={pixels}/{bare}\n",
                        show.alpha,
                        count(Blend::Additive),
                        count(Blend::Alpha),
                        count(Blend::Darken),
                        count(Blend::Subtractive),
                    ));
                    frames += 1;
                }
            }
        }
        assert!(frames > 100 || std::env::var_os("FFXI_EMOTE_PARTICLE_PROOF_KINDS").is_some());
        proof.push_str(&format!("frames={frames}\n"));
        std::fs::write(dir.join("proof.txt"), proof).unwrap();
    }
    #[test]
    fn presented_calibrated_bodies_keep_admission_and_draw_original_clips() {
        use super::*;
        use world_core::appearance::BodyKey;
        // Private v5 registry (avatars-v6) plus the owned install.
        let (Some(root), Some(path)) = (
            owned_tests::reference(),
            std::env::var_os("FFXI_PRESENTATION_TEST_REGISTRY"),
        ) else {
            return;
        };
        let canonical =
            AnimatedCharacter::load_hume_appearances(std::path::Path::new(&root)).unwrap();
        let legacy = canonical.identity().unwrap();
        let registry = std::sync::Arc::new(
            asset_cache::avatar::Registry::read(std::path::Path::new(&path)).unwrap(),
        );
        assert_eq!(
            registry.presentation_bodies(),
            vec![
                BodyKey::HumeMale,
                BodyKey::HumeFemale,
                BodyKey::ElvaanMale,
                BodyKey::ElvaanFemale
            ]
        );
        let mut player = Playback::with_registry(canonical, registry.clone()).unwrap();
        assert!(player.hume_presented);
        // Admission is the frozen bodies': authored calibrations everywhere.
        let caps = player.capabilities(42).unwrap();
        for d in caps.descriptors() {
            assert_eq!(
                d.calibration(),
                world_core::appearance::motion_identity(d.appearance())
            );
        }
        let axe = world_core::artifact_chains::tables()
            .iter()
            .find(|s| {
                s.piece == world_core::artifact_chains::Piece::Weapon
                    && s.chain == world_core::artifact_chains::Chain::Warrior
            })
            .unwrap()
            .item;
        for appearance in [
            Appearance::HumeFemale,
            Appearance::Default,
            Appearance::Alternate,
            Appearance::ElvaanMale,
            Appearance::ElvaanFemale,
        ] {
            player
                .select_presentation(appearance, appearance.implied_look())
                .unwrap();
            assert_eq!(player.appearance(), appearance);
            assert!(player.presented(), "{appearance:?}");
            let body = appearance.body();
            assert_eq!(
                player.character().calibration_identity().unwrap(),
                world_core::appearance::presentation_identity(body)
            );
            if appearance != Appearance::Alternate {
                assert_eq!(
                    Some(player.character().identity().unwrap()),
                    world_core::appearance::presentation_assembly(body)
                );
            }
            assert_eq!(
                player.head(),
                if appearance == Appearance::Alternate {
                    HumeHead::Alternate
                } else {
                    HumeHead::Default
                }
            );
            assert_eq!(
                player.mesh().unwrap().vertices.len(),
                player.surface().unwrap().vertices.len()
            );
            // NPCs keep the world's frozen Hume male.
            assert_eq!(
                player
                    .npc(HumeHead::Alternate)
                    .unwrap()
                    .character()
                    .identity()
                    .unwrap(),
                legacy
            );
            // Engage draws the real weapon into the weapon hand; stow puts it away.
            let mut p = player.clone();
            p.set_armament(Some(axe), true);
            assert_eq!(p.real_weapons(), &[(6, 79)]);
            for _ in 0..240 {
                p.update_action(false, true, 1. / 60., None, None).unwrap();
            }
            assert_eq!(p.stance(), Some(Stance::Engaged));
            let hand = p
                .hand_attachment()
                .unwrap()
                .transform_point3(glam::Vec3::ZERO);
            let near = p
                .weapon_mesh()
                .unwrap()
                .unwrap()
                .vertices
                .iter()
                .map(|v| glam::Vec3::from(v.position).distance(hand))
                .fold(f32::INFINITY, f32::min);
            assert!(near < 0.2, "{appearance:?} {near}");
            p.update_action(false, true, 1. / 60., None, Some(12))
                .unwrap();
            p.set_armament(Some(axe), false);
            for _ in 0..240 {
                p.update_action(false, true, 1. / 60., None, None).unwrap();
            }
            assert_eq!(p.stance(), Some(Stance::Sheathed));
        }
        // Hume male heads swap in place, keeping the pose.
        player
            .select_presentation(Appearance::Default, Appearance::Default.implied_look())
            .unwrap();
        player.update(true, true, 0.25).unwrap();
        let state = player.pose_state();
        player.select_appearance(Appearance::Alternate).unwrap();
        assert_eq!(player.pose_state(), state);
        assert_eq!(player.head(), HumeHead::Alternate);
        // A world whose Hume male differs keeps its authored presentation.
        let canonical =
            AnimatedCharacter::load_hume_appearances(std::path::Path::new(&root)).unwrap();
        let presented = registry.presentation(BodyKey::HumeMale).unwrap();
        assert!(presented.presents_body_of(&canonical));
        assert!(!registry
            .character(Appearance::HumeFemale)
            .unwrap()
            .presents_body_of(&canonical));
        let mut differing = Playback::with_registry(canonical, registry).unwrap();
        differing.hume_presented = false;
        differing.select_appearance(Appearance::Alternate).unwrap();
        assert!(!differing.presented());
        assert_eq!(differing.character().identity().unwrap(), legacy);
    }
    #[test]
    fn original_cast_host_age_reconstructs_pause_and_new_family_without_local_clock() {
        let (Some(path), Some(root)) = (
            std::env::var_os("FFXI_ARMORY_TEST_REGISTRY"),
            owned_tests::reference(),
        ) else {
            return;
        };
        let registry = asset_cache::avatar::Registry::read(std::path::Path::new(&path)).unwrap();
        let motions = std::sync::Arc::new(
            asset_cache::original_cast::load_all(std::path::Path::new(&root)).unwrap(),
        );
        let mut checked = 0;
        for appearance in asset_cache::original_avatar::BODIES {
            let character = registry.character(appearance).unwrap();
            if character.states().is_none() {
                continue;
            }
            let mut p = Playback::from_shared(character);
            p.appearance = appearance;
            p.install_cast_motions(Some(&motions));
            p.set_cast_family(Some(asset_cache::original_cast::Family::White));
            p.set_cast(CastPhase::Casting);
            p.set_cast_host_age(Some(47.));
            p.update(false, false, 0.).unwrap();
            assert_eq!(p.act().map(|a| (a.0, a.2)), Some((Act::Cast, 47.)));
            let phase = p.act();
            for _ in 0..8 {
                p.update(false, false, 0.).unwrap();
            }
            assert_eq!(p.act(), phase);
            p.set_cast(CastPhase::Casting);
            p.set_cast_host_age(Some(48.));
            p.update(false, true, 1. / 60.).unwrap();
            assert_eq!(p.act().unwrap().2, 48.);
            p.set_cast_family(Some(asset_cache::original_cast::Family::Black));
            p.set_cast(CastPhase::Casting);
            p.set_cast_host_age(Some(0.));
            p.update(false, true, 1. / 60.).unwrap();
            assert_eq!(
                p.cast_override().unwrap().routine(Act::Cast).steps()[0].family(),
                *b"mb0"
            );
            assert_eq!(p.act().unwrap().2, 0.);
            p.set_cast(CastPhase::Released);
            p.set_cast_host_age(Some(9.));
            p.update(false, false, 0.).unwrap();
            assert_eq!(p.act().unwrap().0, Act::Release);
            assert_eq!(p.act().unwrap().2, 9.);
            checked += 1;
        }
        assert!(checked > 0);
    }
}

#[cfg(test)]
mod semantic_binding_tests {
    use super::*;
    use std::{cell::Cell, path::Path, sync::Arc};
    #[test]
    fn owned_pc_semantic_cache_rebinds_on_actual_body_change() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = Path::new(&root);
        let first = Arc::new(
            asset_cache::rig_probe::load_owned(root, asset_cache::rig_probe::Candidate::TaruRaw93)
                .unwrap(),
        );
        let alternate = Arc::new(
            asset_cache::rig_probe::load_owned(
                root,
                asset_cache::rig_probe::Candidate::TaruAlternateHeadRaw93,
            )
            .unwrap(),
        );
        let source = std::fs::read(root.join("ROM/46/93.DAT")).unwrap();
        let sidecar = Arc::new(asset_cache::pc_semantics::Sidecar::bake(&first, &source).unwrap());
        let calls = Cell::new(0);
        let find = |_: [u8; 32]| {
            calls.set(calls.get() + 1);
            Some(sidecar.clone())
        };
        let mut cache = SemanticCache::default();
        let original = cache.bind(&first, find).unwrap();
        let same = cache.bind(&first, find).unwrap();
        assert!(Arc::ptr_eq(&original.1, &same.1));
        assert_eq!(calls.get(), 1);
        let changed_head = cache.bind(&alternate, find).unwrap();
        assert_eq!(changed_head.0, original.0);
        assert_eq!(calls.get(), 2);
        let other = Arc::new(
            asset_cache::rig_probe::load_owned(root, asset_cache::rig_probe::Candidate::Em99)
                .unwrap(),
        );
        assert!(cache.bind(&other, find).is_none());
        assert!(cache.bind(&other, find).is_none());
        assert_eq!(calls.get(), 3);
    }
}

#[cfg(test)]
mod face_tests {
    use super::*;

    /// The field timers' layers over `frames` frames of 1/30 s.
    fn field_layers(p: &mut Playback, frames: usize) -> Vec<Vec<([u8; 4], f32, f32)>> {
        (0..frames)
            .map(|_| {
                p.update_action(false, true, 1. / 30., None, None).unwrap();
                p.face_layers().to_vec()
            })
            .collect()
    }

    /// re689: a registry carrying baked face clips is the only face source
    /// (packaged play, no install); only one without them falls back to the
    /// install, and then only when `FFXI_DATA_DIR` is set.
    #[test]
    fn registry_face_clips_are_authoritative_over_the_install() {
        let baked = asset_cache::original_face::FaceBank { races: vec![] };
        let registry = asset_cache::avatar::Registry::default().with_faces(Some(baked));
        let source = face_source(&registry).unwrap();
        assert!(std::ptr::eq(source, registry.faces().unwrap()));
        assert!(source.races.is_empty());
        let bare = asset_cache::avatar::Registry::default();
        assert_eq!(
            face_source(&bare).map(|b| b as *const _),
            face_bank().map(|b| b as *const _)
        );
        if std::env::var_os("FFXI_DATA_DIR").is_none() {
            assert!(face_source(&bare).is_none());
        }
        let dropped = registry.with_faces(None);
        assert!(dropped.faces().is_none());
    }

    #[test]
    fn owned_bodies_blink_and_flap_their_own_face_clips_deterministically() {
        let Ok(root) = owned_tests::reference_var() else {
            return;
        };
        let root = std::path::Path::new(&root);
        let mut bodies = vec![AnimatedCharacter::load_hume(root).unwrap()];
        for body in asset_cache::original_avatar::BODIES {
            bodies.push(asset_cache::original_avatar::load(root, body).unwrap());
        }
        for character in bodies {
            // Every race's skeleton file carries `eye3` and `mou4`.
            let blink = character.face_ticks(engine::face::BLINK_MOTION).unwrap();
            let mouth = character.face_ticks(engine::face::MOUTH_MOTION).unwrap();
            assert!(
                (4. ..=40.).contains(&blink) && mouth == 120.,
                "{blink} {mouth}"
            );
            let mut p = Playback::new(character);
            p.set_health(world_core::health::Health::default());
            p.update_action(false, true, 1. / 30., None, None).unwrap();
            let rest = p.mesh().unwrap();
            // Mid-blink and mid-speech the face differs, and only there.
            p.set_event_face(Some(engine::face::FaceFrame {
                blink: Some(blink / 2.),
                mouth: Some(30.),
                mouth_rest: None,
            }));
            let face = p.update_action(false, false, 0., None, None).unwrap();
            let face = face.expect("a new face redraws the body");
            assert_eq!(p.face_layers().len(), 2);
            let moved = rest
                .vertices
                .iter()
                .zip(&face.vertices)
                .filter(|(a, b)| a.position != b.position)
                .count();
            assert!(moved > 0 && moved * 4 < rest.vertices.len(), "{moved}");
            // Both finished: the body pose is back.
            p.set_event_face(Some(engine::face::FaceFrame {
                blink: Some(blink + 1.),
                mouth: Some(mouth + 1.),
                mouth_rest: None,
            }));
            let back = p.update_action(false, false, 0., None, None).unwrap();
            assert_eq!(back.unwrap().vertices, rest.vertices);
            p.set_event_face(None);
            // Field timers: the same id replays the same blinks.
            let mut a = p.clone();
            let mut b = p.clone();
            let mut c = p.clone();
            a.set_face_seed(0x0100_2001);
            b.set_face_seed(0x0100_2001);
            c.set_face_seed(0x0100_2002);
            let trace = field_layers(&mut a, 900);
            assert_eq!(trace, field_layers(&mut b, 900));
            assert_ne!(trace, field_layers(&mut c, 900));
            let first = trace.iter().position(|l| !l.is_empty()).unwrap();
            assert!(
                (60..=62).contains(&first),
                "the first blink is 120 ticks in: {first}"
            );
        }
    }

    /// re699: a field line moves the speaker's mouth on its field timers
    /// while a conversation holds the body (faces awake), and the close
    /// eases the mouth to rest over 8 ticks; a held body with sleeping
    /// faces does not move its mouth.
    #[test]
    fn owned_field_lines_move_the_mouth_while_the_body_is_held() {
        let Ok(root) = owned_tests::reference_var() else {
            return;
        };
        let root = std::path::Path::new(&root);
        let character =
            asset_cache::original_avatar::load(root, asset_cache::original_avatar::BODIES[0])
                .unwrap();
        let mut p = Playback::new(character);
        p.set_health(world_core::health::Health::default());
        p.set_face_seed(0x0100_2001);
        let mouth = |p: &Playback| {
            p.face_layers()
                .iter()
                .find(|l| l.0 == engine::face::MOUTH_MOTION)
                .map(|l| (l.1, l.2))
        };
        let held = |p: &mut Playback, frames: usize| {
            (0..frames)
                .map(|_| {
                    p.update_action(false, false, 1. / 30., None, None).unwrap();
                    mouth(p)
                })
                .collect::<Vec<_>>()
        };
        // Asleep (the old held behaviour): the line waits.
        let mut asleep = p.clone();
        asleep.speak(&"x".repeat(45));
        assert!(held(&mut asleep, 30).iter().all(Option::is_none));
        // Awake: the first movement starts on the next update, cuts in over
        // 8 ticks, and the next follows 142 ticks later.
        p.set_face_awake(true);
        p.speak(&"x".repeat(45));
        // 2 ticks a frame: the movement starts in frame 0 at weight 0.
        let trace = held(&mut p, 80);
        assert_eq!(trace[0], None);
        assert_eq!(trace[1], Some((2., 0.25)));
        assert_eq!(trace[4], Some((8., 1.)));
        assert_eq!(trace[60], Some((120., 1.)));
        assert_eq!(trace[61], None, "the 120-tick motion has ended");
        // The countdown of 142 runs out in frame 72.
        assert_eq!(trace[72], None);
        assert_eq!(trace[73], Some((2., 0.25)));
        assert_eq!(trace[79], Some((14., 1.)));
        // Hush mid-movement: the mouth eases out over 8 ticks.
        p.hush();
        let fade = held(&mut p, 6);
        let weights: Vec<_> = fade.iter().map(|m| m.map(|m| m.1)).collect();
        assert_eq!(
            weights,
            [Some(0.75), Some(0.5), Some(0.25), None, None, None]
        );
        // Nothing more is queued.
        assert!(held(&mut p, 200).iter().all(Option::is_none));
    }
}
