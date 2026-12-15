//! re902: the selected character's model on the character select.
//!
//! The body is the field's own: [`avatar::Playback::lobby`] builds the
//! save's race, face, hair and size straight from the avatar registry the
//! viewer already holds (the character select runs before any world, so
//! there is no world body), dressed through the registry's wardrobe in the
//! save's equipped items ([`avatar::Playback::dress`]) and armed with its
//! main, sub and ranged items ([`avatar::Playback::set_equipment`], sheathed),
//! exactly as the field dresses the player; its real weapon and sidearm
//! models are drawn with it as the field draws them
//! ([`avatar::Playback::weapon_mesh`], [`avatar::Playback::sidearm_mesh`]).
//! It idles on its own clips at their own rates
//! ([`avatar::Playback::update`], seconds-based, so any frame rate reaches
//! the same phase).
//!
//! Fallbacks: a face the registry cannot present draws the race's own head;
//! gear the wardrobe cannot dress draws the race's default look (undressed);
//! a body the registry lacks draws nothing. A row with no character draws
//! nothing.
//!
//! Building a body (head swap, wardrobe composition, first pose and its
//! surface) runs on a worker thread; the previous model stays on the stage
//! until the new one is uploaded, so moving the cursor never stalls a frame.
//!
//! Staging (ENGINE): the title HUD leaves a stage rectangle
//! ([`ui::title::TitleHud::stage`]); the model stands in it, feet at
//! [`ui::title::STAGE_FLOOR`], under the creation preview's camera-relative
//! lights ([`LightRig::creation_preview`]) with the optional rim light, drawn
//! after the menus with its own camera and depth
//! ([`renderer::mesh::Stage`]). It sways slowly about its feet.
use crate::avatar;
use glam::{Mat4, Vec3};
use renderer::mesh::{LightRig, MeshRenderer, Stage};
use std::sync::{mpsc, Arc};
use viewer::frontend::{LobbyLook, Outfit};
use world_core::appearance::{Appearance, Look};

/// Which fallbacks a build took.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Fallbacks {
    /// The save's face was unavailable: the race's own head is drawn.
    pub plain_head: bool,
    /// The save's gear could not be dressed: the race's default look.
    pub undressed: bool,
}

/// The fallback policy over any body: present `look`'s appearance and head
/// (else the race's own head), then dress it in the outfit (else leave it
/// undressed). Only a body that cannot be presented at all fails.
pub fn resolve<B>(
    look: LobbyLook,
    present: impl Fn(Appearance, Look) -> Result<B, String>,
    dress: impl Fn(&mut B, Outfit) -> Result<(), String>,
) -> Result<(B, Fallbacks), String> {
    let body = look.appearance.body();
    let mut fallbacks = Fallbacks::default();
    let mut built = match present(body.appearance(look.look), look.look) {
        Ok(built) => built,
        Err(error) => {
            let plain = body.appearance(look.look).implied_look();
            let plain = Look::new(plain.face(), plain.hair(), look.look.size()).unwrap_or(plain);
            log::info!("character select: face unavailable ({error}); the race's own head");
            fallbacks.plain_head = true;
            present(body.appearance(plain), plain)?
        }
    };
    if look.outfit != [None; 8] {
        if let Err(error) = dress(&mut built, look.outfit) {
            log::info!("character select: gear unavailable ({error}); the race's default look");
            fallbacks.undressed = true;
        }
    }
    Ok((built, fallbacks))
}

/// One built body, ready to upload.
struct Built {
    key: LobbyLook,
    playback: avatar::Playback,
    mesh: engine::mesh::MeshData,
    surface: engine::surface::MeshSurface,
    /// The real weapon, then sidearm, meshes and surfaces.
    arms: Vec<(engine::mesh::MeshData, engine::surface::MeshSurface)>,
    /// Size scale, and the unscaled body's height and horizontal reach.
    scale: f32,
    height: f32,
    reach: f32,
    fallbacks: Fallbacks,
}

/// Build `key`'s body (worker thread).
fn build(registry: Arc<asset_cache::avatar::Registry>, key: LobbyLook) -> Result<Built, String> {
    let (mut playback, fallbacks) = resolve(
        key,
        |appearance, look| avatar::Playback::lobby(registry.clone(), appearance, look),
        |p, outfit| {
            if !p.needs_dress(&outfit) {
                return Err("no wardrobe for this body".into());
            }
            p.dress(outfit).map(|_| ())
        },
    )?;
    let outfit = if fallbacks.undressed {
        [None; 8]
    } else {
        key.outfit
    };
    // Weapons as the field presents them, sheathed: the real models skinned
    // to the body's free weapon bones, drawn beside it (`arms`).
    playback.set_equipment([outfit[5], outfit[6], outfit[7]], false);
    playback.set_dialogue(false);
    let mesh = match playback.update(false, true, 1. / 60.) {
        Ok(Some(mesh)) => mesh,
        Ok(None) => playback.mesh().map_err(|e| e.to_string())?,
        Err(error) => return Err(error.to_string()),
    };
    let surface = playback.surface().map_err(|e| e.to_string())?;
    let arms = arm_meshes(&playback)
        .into_iter()
        .map(|(mesh, surface)| Ok((mesh?, surface?)))
        .collect::<Result<Vec<_>, asset_cache::character::CharacterError>>()
        .map_err(|e| e.to_string())?;
    let (height, reach) = extent(&mesh);
    if !(height.is_finite() && height > 0.1) {
        return Err("the body has no height".into());
    }
    let scale = playback.appearance().presented_scale(key.look.size());
    Ok(Built {
        key,
        playback,
        mesh,
        surface,
        arms,
        scale: if scale.is_finite() { scale } else { 1. },
        height,
        reach,
        fallbacks,
    })
}

type ArmMesh = Result<Option<engine::mesh::MeshData>, asset_cache::character::CharacterError>;

/// The body's real weapon and sidearm meshes in its pose, as the field
/// draws a dressed body's arms (none for a body without real weapons).
fn arm_poses(playback: &avatar::Playback) -> [Option<ArmMesh>; 2] {
    [
        (!playback.real_weapons().is_empty()).then(|| playback.weapon_mesh()),
        (!playback.sidearms().is_empty()).then(|| playback.sidearm_mesh()),
    ]
}

/// [`arm_poses`] with their surfaces, for the upload.
fn arm_meshes(
    playback: &avatar::Playback,
) -> Vec<(
    Result<engine::mesh::MeshData, asset_cache::character::CharacterError>,
    Result<engine::surface::MeshSurface, asset_cache::character::CharacterError>,
)> {
    let surfaces = [
        (!playback.real_weapons().is_empty()).then(|| playback.weapon_surface()),
        (!playback.sidearms().is_empty()).then(|| playback.sidearm_surface()),
    ];
    arm_poses(playback)
        .into_iter()
        .zip(surfaces)
        .filter_map(|(mesh, surface)| {
            let (mesh, surface) = (mesh?, surface?);
            let missing = || asset_cache::character::CharacterError::Invalid("missing real weapon");
            Some((
                mesh.and_then(|m| m.ok_or_else(missing)),
                surface.and_then(|s| s.ok_or_else(missing)),
            ))
        })
        .collect()
}

/// A mesh's height above its lowest point (the feet stand at y = 0 in the
/// body's frame, so its top) and its widest sideways reach from the axis
/// as the camera sees it anywhere in the [`sway`] (a Galka's tail behind
/// him counts only as far as the turn shows it).
fn extent(mesh: &engine::mesh::MeshData) -> (f32, f32) {
    let turns: Vec<(f32, f32)> = (0..=8)
        .map(|i| {
            let a = (SWAY_MID - SWAY + i as f32 * SWAY / 4.).to_radians();
            (a.cos(), a.sin())
        })
        .collect();
    let mut top = f32::MIN;
    let mut reach = 0f32;
    for v in &mesh.vertices {
        let [x, y, z] = v.position;
        top = top.max(y);
        for (c, s) in &turns {
            reach = reach.max((x * c + z * s).abs());
        }
    }
    (top.max(0.), reach)
}

/// The stage camera: `stage` (x, y, w, h in physical pixels of `screen`)
/// shows a body `height` tall and `reach` wide about its feet at the origin,
/// feet at [`ui::title::STAGE_FLOOR`] of the stage and its head as far from
/// the top. Returns the view (for the lights), the view-projection mapped
/// into the stage, and the eye.
pub fn stage_camera(
    stage: (f32, f32, f32, f32),
    screen: (u32, u32),
    height: f32,
    reach: f32,
) -> (Mat4, Mat4, Vec3) {
    let (x, y, w, h) = stage;
    let (sw, sh) = (screen.0.max(1) as f32, screen.1.max(1) as f32);
    let fov = 24f32.to_radians();
    let tan = (fov / 2.).tan();
    let aspect = (w / h.max(1.)).max(0.05);
    // The body spans the stage between its floor and the same margin above.
    let fill = 2. * ui::title::STAGE_FLOOR - 1.;
    let distance = (height / 2. / (fill * tan))
        .max(reach / (0.92 * tan * aspect))
        .max(0.5);
    let target = Vec3::new(0., height / 2., 0.);
    // A little above the middle, looking slightly down at the body.
    let eye = target + Vec3::new(0., height * 0.04, distance);
    let view = Mat4::look_at_rh(eye, target, Vec3::Y);
    // A body framed by its width (smaller than the fill) still stands on
    // the floor: the picture moves down by the difference.
    let half = height / 2. / (distance * tan);
    let projection = Mat4::from_translation(Vec3::new(0., half - fill, 0.))
        * renderer::perspective(fov, aspect, distance * 0.2, distance * 4.);
    // NDC of the whole window onto the stage rectangle.
    let to_stage = Mat4::from_translation(Vec3::new(
        2. * (x + w / 2.) / sw - 1.,
        1. - 2. * (y + h / 2.) / sh,
        0.,
    )) * Mat4::from_scale(Vec3::new(w / sw, h / sh, 1.));
    (view, to_stage * projection * view, eye)
}

/// The height a body is framed at: its own, but never less than
/// [`MIN_FRAME`], so a Tarutaru stands visibly smaller than a Galka while
/// still filling most of the stage. Medium-size heights run from about 0.85
/// (Tarutaru) to 2.2 (Galka) units.
pub fn frame_height(height: f32) -> f32 {
    height.max(MIN_FRAME)
}
pub const MIN_FRAME: f32 = 1.3;

/// The slow sway (degrees) at `t` seconds: three-quarters facing the list
/// on its left, turning 20 degrees either way over 16 s.
pub fn sway(t: f32) -> f32 {
    SWAY_MID + SWAY * (t * std::f32::consts::TAU / 16.).sin()
}
const SWAY_MID: f32 = -18.;
const SWAY: f32 = 20.;
/// One Left or Right key press turns the model this far (degrees).
pub const TURN_STEP: f32 = 30.;
/// A turned model stays as the player left it this long (seconds) ...
pub const TURN_HOLD: f32 = 4.;
/// ... then eases back to the sway, covering this share a second.
const TURN_RETURN: f32 = 1.5;

/// The player's turn of the model (ENGINE-AUTHORED: the original's select
/// screen does not turn its character): degrees added to the sway.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Turn {
    degrees: f32,
    idle: f32,
}
impl Turn {
    /// Turn by `degrees` (positive: to the right as seen); kept within a
    /// half turn either way, so the way back is the short one.
    pub fn by(&mut self, degrees: f32) {
        if !degrees.is_finite() {
            return;
        }
        self.degrees = (self.degrees + degrees + 180.).rem_euclid(360.) - 180.;
        self.idle = 0.;
    }
    /// Advance `dt` seconds: held for [`TURN_HOLD`], then eased back.
    pub fn advance(&mut self, dt: f32) {
        if !dt.is_finite() || dt <= 0. {
            return;
        }
        self.idle += dt;
        if self.idle > TURN_HOLD {
            self.degrees *= (-TURN_RETURN * dt).exp();
            if self.degrees.abs() < 0.05 {
                self.degrees = 0.;
            }
        }
    }
    pub fn degrees(self) -> f32 {
        self.degrees
    }
}

struct Shown {
    key: LobbyLook,
    playback: avatar::Playback,
    renderer: MeshRenderer,
    /// The real weapon and sidearm renderers ([`arm_poses`] order).
    arms: Vec<MeshRenderer>,
    scale: f32,
    height: f32,
    reach: f32,
}

/// The character select's model (see the module documentation).
pub struct LobbyModel {
    shown: Option<Shown>,
    /// One worker thread builds every body (one heap arena for them all);
    /// it ends when the model is dropped.
    requests: mpsc::Sender<LobbyLook>,
    results: mpsc::Receiver<(LobbyLook, Result<Built, String>)>,
    /// The build in flight and when it was asked for.
    pending: Option<(LobbyLook, std::time::Instant)>,
    /// The last key that failed (not retried until the selection changes).
    failed: Option<LobbyLook>,
    /// Whether the selected row's model is on the stage this frame.
    visible: bool,
    clock: f32,
    /// The player's turn of the model (keys, a drag over the stage).
    turn: Turn,
    /// The stage root (depth, rim) and the root of a frame with no scenery.
    root: MeshRenderer,
    plain: MeshRenderer,
}

impl LobbyModel {
    /// `None` when the registry carries no original bodies (nothing to show).
    pub fn new(
        registry: Arc<asset_cache::avatar::Registry>,
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
    ) -> Option<Self> {
        if registry.presentation_bodies().is_empty() && registry.wardrobe_bodies().is_empty() {
            return None;
        }
        let mut plain = MeshRenderer::new(device, format);
        plain.set_backdrop(Some([0.; 3]));
        let (requests, asked) = mpsc::channel::<LobbyLook>();
        let (answer, results) = mpsc::channel();
        let spawned = std::thread::Builder::new()
            .name("lobby-model".into())
            .spawn(move || {
                for key in asked {
                    if answer.send((key, build(registry.clone(), key))).is_err() {
                        break;
                    }
                }
            });
        if let Err(error) = spawned {
            log::warn!("character select model thread: {error}");
            return None;
        }
        Some(Self {
            shown: None,
            requests,
            results,
            pending: None,
            failed: None,
            visible: false,
            clock: 0.,
            turn: Turn::default(),
            root: MeshRenderer::new(device, format),
            plain,
        })
    }

    /// Turn the model by `degrees` (the Left and Right keys, a drag).
    pub fn turn(&mut self, degrees: f32) {
        self.turn.by(degrees);
    }
    /// Follow the selected row (`None`: nothing on the stage), collect a
    /// finished build and advance the idle by `dt` seconds. True when a
    /// model was replaced (the caller hands the freed memory back).
    pub fn update(
        &mut self,
        wanted: Option<LobbyLook>,
        dt: f32,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
    ) -> bool {
        let mut swapped = false;
        if let Some((key, started)) = self.pending {
            match self.results.try_recv() {
                Ok((built_key, result)) => {
                    debug_assert_eq!(built_key, key);
                    self.pending = None;
                    match result {
                        Ok(built) => {
                            let fallbacks = built.fallbacks;
                            match upload(built, device, queue, format) {
                                Ok(shown) => {
                                    log::info!(
                                        "character select model {:?} ready in {} ms (fallbacks {fallbacks:?})",
                                        key.appearance,
                                        started.elapsed().as_millis()
                                    );
                                    swapped = self.shown.replace(shown).is_some();
                                }
                                Err(error) => {
                                    log::warn!("character select model upload: {error}");
                                    self.failed = Some(key);
                                }
                            }
                        }
                        Err(error) => {
                            log::warn!("character select model unavailable: {error}");
                            self.failed = Some(key);
                        }
                    }
                }
                Err(mpsc::TryRecvError::Empty) => {}
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.failed = Some(key);
                    self.pending = None;
                }
            }
        }
        self.visible = false;
        let Some(wanted) = wanted else {
            return swapped;
        };
        if self.failed.is_some_and(|f| f != wanted) {
            self.failed = None;
        }
        let shown = self.shown.as_ref().is_some_and(|s| s.key == wanted);
        // One build at a time: a row passed over while another builds is
        // asked for once that one is in (fast moves build only the last).
        if !shown && self.pending.is_none() && self.failed != Some(wanted) {
            match self.requests.send(wanted) {
                Ok(()) => self.pending = Some((wanted, std::time::Instant::now())),
                Err(_) => self.failed = Some(wanted),
            }
        }
        // The previous model stays until the new one is ready; a failed one
        // leaves the stage empty.
        if self.failed == Some(wanted) {
            return swapped;
        }
        self.clock += dt.clamp(0., 0.25);
        self.turn.advance(dt.clamp(0., 0.25));
        let Some(shown) = self.shown.as_mut() else {
            return swapped;
        };
        match shown.playback.update(false, true, dt) {
            Ok(Some(mesh)) => {
                if let Err(error) = shown.renderer.update_dynamic(queue, &mesh) {
                    log::warn!("character select model pose: {error}");
                }
                let poses = arm_poses(&shown.playback).into_iter().flatten();
                for (renderer, mesh) in shown.arms.iter_mut().zip(poses) {
                    if let Ok(Some(mesh)) = mesh {
                        if let Err(error) = renderer.update_dynamic(queue, &mesh) {
                            log::warn!("character select weapon pose: {error}");
                        }
                    }
                }
            }
            Ok(None) => {}
            Err(error) => log::warn!("character select model idle: {error}"),
        }
        self.visible = true;
        swapped
    }

    /// Pose the shown model for `stage` (physical pixels) of a `screen`:
    /// its sway, size and lights; the stage root takes the frame's rim-light
    /// choice. Returns the stage camera, `None` when nothing is shown.
    fn prepare(
        &mut self,
        stage: (f32, f32, f32, f32),
        screen: (u32, u32),
        graphics: renderer::graphics::GraphicsOptions,
    ) -> Option<(Mat4, Vec3)> {
        if !self.visible {
            return None;
        }
        let shown = self.shown.as_mut()?;
        let (view, view_proj, eye) =
            stage_camera(stage, screen, frame_height(shown.height), shown.reach);
        let model = Mat4::from_rotation_y((sway(self.clock) + self.turn.degrees()).to_radians())
            * Mat4::from_scale(Vec3::splat(shown.scale));
        for renderer in std::iter::once(&mut shown.renderer).chain(&mut shown.arms) {
            renderer.set_model(model);
            renderer
                .set_light_rig(Some(LightRig::creation_preview(view)))
                .ok()?;
        }
        self.root.set_graphics_options(graphics);
        Some((view_proj, eye))
    }

    /// The stage this frame draws over a scene, if a model is shown.
    pub fn stage(
        &mut self,
        stage: (f32, f32, f32, f32),
        screen: (u32, u32),
        graphics: renderer::graphics::GraphicsOptions,
    ) -> Option<Stage<'_>> {
        let camera = self.prepare(stage, screen, graphics)?;
        let Self { root, shown, .. } = self;
        let shown = shown.as_mut()?;
        Some(Stage {
            root,
            camera,
            actors: std::iter::once(&mut shown.renderer)
                .chain(&mut shown.arms)
                .collect(),
        })
    }

    /// A frame with no scenery: a black backdrop, `overlays`, then the
    /// model. False (nothing presented) when no model is shown.
    pub fn present_plain(
        &mut self,
        ctx: &renderer::GpuContext,
        stage: (f32, f32, f32, f32),
        graphics: renderer::graphics::GraphicsOptions,
        overlays: &[&renderer::overlay::OverlayRenderer],
    ) -> bool {
        let screen = (ctx.config.width, ctx.config.height);
        let Some(camera) = self.prepare(stage, screen, graphics) else {
            return false;
        };
        let Self {
            root, shown, plain, ..
        } = self;
        let Some(shown) = shown.as_mut() else {
            return false;
        };
        plain.render_with_actors_overlays_and_stage(
            ctx,
            (Mat4::IDENTITY, Vec3::ZERO),
            &mut [],
            overlays,
            Some(Stage {
                root,
                camera,
                actors: std::iter::once(&mut shown.renderer)
                    .chain(&mut shown.arms)
                    .collect(),
            }),
        );
        true
    }

    /// Whether a model is on the stage this frame.
    pub fn visible(&self) -> bool {
        self.visible
    }
}

fn upload(
    built: Built,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    format: wgpu::TextureFormat,
) -> Result<Shown, String> {
    let mut renderer = MeshRenderer::new(device, format);
    renderer.upload_dynamic(device, queue, &built.mesh);
    renderer.attach_surface(device, queue, &built.mesh, &built.surface)?;
    // Characters and what they hold take the optional rim light (an engine
    // enhancement).
    renderer.set_rim_lit(true);
    let mut arms = Vec::new();
    for (mesh, surface) in &built.arms {
        let mut arm = MeshRenderer::new(device, format);
        arm.upload_dynamic(device, queue, mesh);
        arm.attach_surface(device, queue, mesh, surface)?;
        arm.set_rim_lit(true);
        arms.push(arm);
    }
    Ok(Shown {
        key: built.key,
        playback: built.playback,
        renderer,
        arms,
        scale: built.scale,
        height: built.height,
        reach: built.reach,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use world_core::appearance::{Hair, Size};
    use world_core::inventory::Item;

    fn look(appearance: Appearance, face: u8, outfit: Outfit) -> LobbyLook {
        LobbyLook {
            appearance,
            look: Look::new(face, Hair::B, Size::Large).unwrap(),
            outfit,
        }
    }

    /// A stand-in body: the appearance and look it was presented with and
    /// the outfit it wears.
    #[derive(Debug, PartialEq)]
    struct Fake(Appearance, Look, Outfit);

    #[test]
    fn the_select_falls_back_to_the_race_head_and_its_default_look() {
        let gear = [
            Some(Item::TrailToken),
            None,
            None,
            None,
            None,
            Some(Item::LauanShield),
            None,
            None,
        ];
        let present = |faces: &'static [u8]| {
            move |a: Appearance, l: Look| {
                if faces.contains(&l.face()) {
                    Ok(Fake(a, l, [None; 8]))
                } else {
                    Err(format!("face {} unavailable", l.face()))
                }
            }
        };
        let dress_ok = |b: &mut Fake, o: Outfit| {
            b.2 = o;
            Ok(())
        };
        let dress_fails = |_: &mut Fake, _: Outfit| Err("no model".to_string());
        // Everything available: the save as it is.
        let save = look(Appearance::Mithra, 3, gear);
        let (body, fallbacks) = resolve(save, present(&[0, 3]), dress_ok).unwrap();
        assert_eq!(body, Fake(Appearance::Mithra, save.look, gear));
        assert_eq!(fallbacks, Fallbacks::default());
        // The gear's model unavailable: the race's default look, undressed.
        let (body, fallbacks) = resolve(save, present(&[0, 3]), dress_fails).unwrap();
        assert_eq!(body.2, [None; 8]);
        assert!(fallbacks.undressed && !fallbacks.plain_head);
        // The face unavailable: the race's own head, at the save's size.
        let (body, fallbacks) = resolve(save, present(&[0]), dress_ok).unwrap();
        assert_eq!(body.1.face(), Appearance::Mithra.implied_look().face());
        assert_eq!(body.1.size(), Size::Large);
        assert_eq!(body.2, gear);
        assert!(fallbacks.plain_head && !fallbacks.undressed);
        // A Hume male's plain head is its Default body.
        let hume = look(Appearance::Default, 2, [None; 8]);
        let (body, _) = resolve(hume, present(&[6]), dress_fails).unwrap();
        assert_eq!(body.0, Appearance::Default);
        // No gear: never dressed (and no fallback recorded).
        let (_, fallbacks) = resolve(hume, present(&[2, 6]), dress_fails).unwrap();
        assert_eq!(fallbacks, Fallbacks::default());
        // No body at all: nothing to draw.
        assert!(resolve(save, present(&[]), dress_ok).is_err());
    }

    #[test]
    fn an_empty_registry_draws_nothing() {
        let registry = Arc::new(asset_cache::avatar::Registry::default());
        assert!(build(registry.clone(), look(Appearance::Galka, 0, [None; 8])).is_err());
        assert!(avatar::Playback::lobby(
            registry,
            Appearance::Default,
            Appearance::Default.implied_look()
        )
        .is_err());
    }

    #[test]
    fn the_stage_camera_puts_the_feet_on_the_floor_and_the_head_inside() {
        let screen = (1280, 720);
        let stage = (940., 40., 300., 482.);
        for (height, reach) in [(1.0, 0.35), (1.9, 0.5), (2.2, 0.9)] {
            let (_, vp, _) = stage_camera(stage, screen, height, reach);
            let pixel = |p: Vec3| {
                let c = vp * p.extend(1.);
                let (x, y) = (c.x / c.w, c.y / c.w);
                ((x + 1.) / 2. * 1280., (1. - y) / 2. * 720.)
            };
            let (fx, fy) = pixel(Vec3::ZERO);
            let (_, hy) = pixel(Vec3::new(0., height, 0.));
            assert!((fx - 1090.).abs() < 1., "centred {fx}");
            // Feet near the floor line, head inside the stage.
            let floor = stage.1 + stage.3 * ui::title::STAGE_FLOOR;
            assert!(
                (fy - floor).abs() < stage.3 * 0.04,
                "{height}: feet {fy} vs {floor}"
            );
            assert!(hy > stage.1, "{height}: head {hy}");
            if reach < height / 3. {
                // Framed by height: the head as near the top as the feet
                // are to the bottom.
                assert!(hy < stage.1 + stage.3 * 0.12, "{height}: head {hy}");
            }
            // Widest reach stays inside the stage at any sway.
            for side in [-1., 1.] {
                let (x, _) = pixel(Vec3::new(side * reach, height / 2., 0.));
                assert!(x > stage.0 && x < stage.0 + stage.2, "{height}: reach {x}");
            }
        }
    }

    #[test]
    fn the_sway_is_slow_and_bounded() {
        for i in 0..1000 {
            let t = i as f32 * 0.05;
            assert!((-38.0..=2.0).contains(&sway(t)));
            assert!((sway(t + 1. / 60.) - sway(t)).abs() < 0.2);
        }
        // The player's turn: kept, wrapped the short way, then eased back.
        let mut turn = Turn::default();
        turn.by(TURN_STEP);
        turn.by(f32::NAN);
        assert_eq!(turn.degrees(), 30.);
        for _ in 0..6 {
            turn.by(TURN_STEP);
        }
        assert_eq!(turn.degrees(), -150., "seven steps right is five left");
        for _ in 0..(TURN_HOLD * 60.) as usize - 1 {
            turn.advance(1. / 60.);
        }
        assert_eq!(turn.degrees(), -150., "held while the player looks");
        let mut last = turn.degrees();
        for _ in 0..600 {
            turn.advance(1. / 60.);
            assert!(turn.degrees() >= last && turn.degrees() <= 0.);
            assert!(turn.degrees() - last < 4., "no jump back");
            last = turn.degrees();
        }
        assert_eq!(turn.degrees(), 0.);
        {}
    }
}

#[cfg(test)]
mod registry_tests {
    use super::*;
    use world_core::appearance::{BodyKey, Hair, Size};
    use world_core::inventory::Item;

    /// With a real registry (`FFXI_ARMORY_TEST_REGISTRY`, e.g. a package's
    /// `avatars/avatars.registry`): every race builds on its own head and on
    /// another face, a geared Hume male dresses and draws his weapon, and
    /// gear the wardrobe lacks falls back to the default look.
    #[test]
    fn every_race_and_a_geared_save_build_from_the_registry() {
        let Some(path) = std::env::var_os("FFXI_ARMORY_TEST_REGISTRY") else {
            return;
        };
        let registry =
            Arc::new(asset_cache::avatar::Registry::read(std::path::Path::new(&path)).unwrap());
        let bodies = [
            BodyKey::HumeMale,
            BodyKey::HumeFemale,
            BodyKey::ElvaanMale,
            BodyKey::ElvaanFemale,
            BodyKey::TarutaruMale,
            BodyKey::TarutaruFemale,
            BodyKey::Mithra,
            BodyKey::Galka,
        ];
        for body in bodies {
            for face in [0, 5] {
                let look = Look::new(face, Hair::B, Size::Small).unwrap();
                let key = LobbyLook {
                    appearance: body.appearance(look),
                    look,
                    outfit: [None; 8],
                };
                let built = build(registry.clone(), key).unwrap();
                assert_eq!(built.fallbacks, Fallbacks::default(), "{body:?} {face}");
                assert!(
                    built.height > 0.5 && built.height < 3.,
                    "{body:?} {}",
                    built.height
                );
                assert!(built.scale < 1., "small is smaller");
            }
        }
        let gear = [
            Some(Item::WoolHat),
            Some(Item::WoolRobe),
            Some(Item::LinenCuffs),
            Some(Item::LinenSlops),
            None,
            Some(Item::OnionSword),
            None,
            None,
        ];
        let look = Appearance::Default.implied_look();
        let plain = build(
            registry.clone(),
            LobbyLook {
                appearance: Appearance::Default,
                look,
                outfit: [None; 8],
            },
        )
        .unwrap();
        let geared = build(
            registry.clone(),
            LobbyLook {
                appearance: Appearance::Default,
                look,
                outfit: gear,
            },
        )
        .unwrap();
        assert_eq!(geared.fallbacks, Fallbacks::default());
        assert_ne!(geared.mesh.vertices.len(), plain.mesh.vertices.len());
        assert!(
            !geared.playback.real_weapons().is_empty(),
            "the sword is drawn"
        );
        assert_eq!(geared.arms.len(), 1, "the sword beside the body");
        assert!(plain.arms.is_empty());
        // Gear no wardrobe holds: the default look (the token is no armour).
        let odd = build(
            registry.clone(),
            LobbyLook {
                appearance: Appearance::Default,
                look,
                outfit: [
                    Some(Item::TrailToken),
                    None,
                    None,
                    None,
                    None,
                    None,
                    None,
                    None,
                ],
            },
        )
        .unwrap();
        assert_eq!(odd.mesh.vertices.len(), plain.mesh.vertices.len());
        eprintln!(
            "plain {} geared {} vertices; armament {:?} stance {:?}",
            plain.mesh.vertices.len(),
            geared.mesh.vertices.len(),
            geared.playback.armament(),
            geared.playback.stance()
        );
    }
}
